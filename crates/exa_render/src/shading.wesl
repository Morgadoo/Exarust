// The original's lighting, shared by its surface programs (`exa.wesl` for
// models, the terrain shader): GGX specular with Schlick Fresnel and no 1/π
// (the normalisation is in the light colours), point lights falling off as
// (1 − d/range)⁴ (unranged ones not at all) with the original's cube-shadow filter, the sun, and the
// voxel GI ambient. Rules: docs/RENDERING.md.

import bevy_pbr::render::{
    mesh_view_bindings as view_bindings,
    mesh_view_types,
    clustered_forward as clustering,
    shadows,
    shadow_sampling,
};

// The level ambient scales the GI volume ×15 (passed ×16).
const GI_SCALE: f32 = 15.0;
// The environment cube's strength in reflections indoors (`Ambient.w`), and
// the cube's level standing in when a material has none.
const REFLECTION_STRENGTH: f32 = 8.0;
const ENVIRONMENT_FALLBACK: f32 = 0.02;
// The level ambient is passed ×16, as the original scales its cube lookup.
const AMBIENT_SCALE: f32 = 16.0;
// The sun's illuminance per unit of the original's intensity.
const SUN_LUX: f32 = 160.0;
const PI: f32 = 3.14159265;

fn schlick(f0: vec3<f32>, c: f32) -> vec3<f32> {
    return f0 + (vec3(1.0) - f0) * exp2((-5.55473 * c - 6.98316) * c);
}

struct Surface {
    n: vec3<f32>,
    v: vec3<f32>,
    ndv: f32,
    // 1 − glossiness: r2 = rough⁴.
    rough: f32,
    f0: vec3<f32>,
    // Legacy materials use the original's older program: no Fresnel per
    // light, specular tinted by the specular colour at the end.
    legacy: bool,
}

// Diffuse and specular from lights.
struct Lit {
    diffuse: vec3<f32>,
    specular: vec3<f32>,
}

// One light of colour `colour` from direction `l`.
fn light(s: Surface, l: vec3<f32>, colour: vec3<f32>) -> Lit {
    var out: Lit;
    let ndl = max(dot(s.n, l), 0.0);
    if ndl <= 0.0 {
        return out;
    }
    let h = normalize(l + s.v);
    let ndh = clamp(dot(s.n, h), 0.0, 1.0);
    let hdv = max(dot(h, s.v), 0.0);
    let r2 = pow(s.rough, 4.0);
    let k = (s.rough + 1.0) * (s.rough + 1.0) / 8.0;
    let denom = ndh * ndh * (r2 - 1.0) + 1.0;
    // A mirror (roughness 0, as the terrain's full gloss gives) has no
    // highlight but at N·H = 1, where the formula is 0/0; the floor keeps
    // that point at 0 instead of NaN and never touches another value (with
    // roughness 0.02 the divisor is at least 3e-15).
    let dg = r2 * ndl / max(denom * denom * (ndl * (1.0 - k) + k), 1e-30);
    let d = 0.25 / (s.ndv * (1.0 - k) + k);
    if s.legacy {
        out.specular = dg * d * colour;
        out.diffuse = ndl * colour;
        return out;
    }
    let fs = schlick(s.f0, hdv);
    out.specular = dg * d * fs * colour;
    out.diffuse = ndl * (vec3(1.0) - fs) * colour;
    return out;
}

// One light in the original's fast light loop (`lightsfst`), which its
// grass program (`shadegrs_f`) always uses and its PBR program under
// `Shd.FastLgt`: plain N·L diffuse with no
// Fresnel share, and a highlight r²/(N·H²(r² − 0.9) + 0.9)² × ¼/(N·V(1 − k)
// + k) × N·L with no light-side geometry term, its Fresnel 0.04 + 0.96 ×
// 2^(−8 V·H) (the loop's `dot(8·vwr, lhv)`, `vwr` pointing from the eye).
fn light_fast(s: Surface, l: vec3<f32>, colour: vec3<f32>) -> Lit {
    var out: Lit;
    let ndl = max(dot(s.n, l), 0.0);
    let h = normalize(l + s.v);
    let ndh = max(dot(s.n, h), 0.0);
    let r2 = pow(s.rough, 4.0);
    let k = (s.rough + 1.0) * (s.rough + 1.0) / 8.0;
    let d = 0.25 / (s.ndv * (1.0 - k) + k);
    let denom = ndh * ndh * (r2 - 0.9) + 0.9;
    let b = r2 / max(denom * denom, 1e-30) * d * (0.04 + 0.96 * exp2(-8.0 * dot(s.v, h)));
    let lit = colour * ndl;
    out.specular = lit * b;
    out.diffuse = lit;
    return out;
}

// One light in the original's translucent program (`shadetrl_f`), which
// takes the fast loop (`lightsfst`) with a signed N·L (`Shd.NegNdL`): the
// diffuse is N·L², so a leaf lit from behind still glows, and the fast
// highlight is weighted by max(N·L, 0) with Fresnel 0.04 + 0.96·2^(−8 V·H).
fn light_translucent(s: Surface, l: vec3<f32>, colour: vec3<f32>) -> Lit {
    var out: Lit;
    let ndl = dot(s.n, l);
    let h = normalize(l + s.v);
    let ndh = max(dot(s.n, h), 0.0);
    let r2 = pow(s.rough, 4.0);
    let k = (s.rough + 1.0) * (s.rough + 1.0) / 8.0;
    let d = 0.25 / (s.ndv * (1.0 - k) + k);
    let denom = ndh * ndh * (r2 - 0.9) + 0.9;
    let b = r2 / max(denom * denom, 1e-30) * d * max(ndl, 0.0) * (0.04 + 0.96 * exp2(-8.0 * dot(s.v, h)));
    out.specular = colour * b;
    out.diffuse = colour * (ndl * ndl);
    return out;
}

// Skin lit by one light, as the original's subsurface program lights it:
// plain N·L diffuse without the Fresnel share, GGX specular as `light`, and
// the light scattered under the skin (`scatter`), read against the blurred
// normal `sn`. The scatter wraps past the terminator: with b = sn·L and
// c = 0.5 + 0.05·blur, it is min(max(b + c, 0)²/2, ½) + max(b − 1 + c, 0),
// so it reaches 1.1 facing the light and fades out at b = −c.
struct LitSkin {
    diffuse: vec3<f32>,
    scatter: vec3<f32>,
    specular: vec3<f32>,
}

fn light_skin(s: Surface, sn: vec3<f32>, blur: f32, l: vec3<f32>, colour: vec3<f32>) -> LitSkin {
    var out: LitSkin;
    let b = dot(sn, l);
    let c = 0.5 + 0.05 * blur;
    let w = max(b + c, 0.0);
    out.scatter = (min(w * w * 0.5, 0.5) + max(b - 1.0 + c, 0.0)) * colour;
    let ndl = max(dot(s.n, l), 0.0);
    if ndl <= 0.0 {
        return out;
    }
    let lit = light(s, l, colour);
    out.specular = lit.specular;
    out.diffuse = ndl * colour;
    return out;
}

// The original's cube-shadow filter: taps of a fixed disc around the light
// direction, turned per window pixel, over the light's filter radius
// (`PointLight::radius`: (softness + 1)·0.005), each a hardware 2 × 2
// comparison; a normal offset of 0.008·(1 − |N·L|)·d and a 0.5 % depth bias.
// The GI lookup takes the same taps. The pairs are the first two lanes of
// the engine's 32-entry `SdwSmp` table (three floats a tap), at their exact
// values; a frame reads as many as the shadow quality gives (`SdwSmps`,
// `exa_render::shader_program::shadow_samples`). The fast light loop
// (`lightsfst`) offsets its cube lookups by all three lanes, unturned.
const SHADOW_TAPS = array<vec3<f32>, 32>(
    vec3(0.27254149317741394, -0.5486504435539246, 0.354879766702652),
    vec3(-0.28799688816070557, 0.6185606122016907, 0.6539291143417358),
    vec3(0.36168748140335083, 0.18059517443180084, -0.43674570322036743),
    vec3(-0.5052395462989807, -0.23951339721679688, 0.7441217303276062),
    vec3(-0.3027792274951935, -0.6664453148841858, 0.8759880065917969),
    vec3(-0.8587824106216431, 0.47176772356033325, -0.9187391400337219),
    vec3(0.3960069417953491, 0.7947491407394409, -0.7790533304214478),
    vec3(0.7731252908706665, -0.3697291910648346, 0.2743443250656128),
    vec3(0.7132217288017273, 0.5139874219894409, 0.028150634840130806),
    vec3(0.6846739053726196, 0.08099449425935745, 0.05208289995789528),
    vec3(-0.788621723651886, -0.6034836769104004, 0.30332672595977783),
    vec3(-0.6179829239845276, 0.07486236840486526, 0.3462916612625122),
    vec3(0.08094444125890732, -0.9677389860153198, -0.5368980765342712),
    vec3(-0.02271728590130806, -0.16351211071014404, -0.5188438892364502),
    vec3(0.2765638828277588, 0.4919317662715912, 0.3802246153354645),
    vec3(-0.18876327574253082, 0.26903489232063293, 0.768364429473877),
    vec3(0.0855780765414238, -0.5979103446006775, -0.5614590644836426),
    vec3(0.47590988874435425, 0.02471969649195671, -0.19228462874889374),
    vec3(0.3221302926540375, -0.3652004599571228, 0.5240502953529358),
    vec3(-0.33975303173065186, -0.3964686989784241, -0.08744736015796661),
    vec3(-0.08811546117067337, 0.7870379686355591, -0.9363352060317993),
    vec3(-0.30145859718322754, 0.8972524404525757, 0.9131828546524048),
    vec3(-0.08669151365756989, -0.7477059960365295, -0.691841185092926),
    vec3(0.416592538356781, -0.16682052612304688, -0.49486756324768066),
    vec3(0.18134261667728424, -0.029851531609892845, 0.80250084400177),
    vec3(0.7127111554145813, -0.1435227245092392, 0.08433075249195099),
    vec3(-0.49292248487472534, 0.30522018671035767, -0.775285542011261),
    vec3(0.2458879053592682, -0.7415239214897156, 0.5359811186790466),
    vec3(-0.014365081675350666, 0.6146896481513977, -0.6123464107513428),
    vec3(-0.4767964482307434, -0.5696413516998291, -0.20842590928077698),
    vec3(-0.6737311482429504, -0.7491509318351746, 0.03071601875126362),
    vec3(-0.9734628796577454, -0.026627350598573685, 0.5582342743873596),
);
const SHADOW_DEPTH_SCALE: f32 = 0.995;
// A node's shadow-bias level v (0–7, the mesh tag's low bits) scales a
// receiver's distances by 1/k_r and a caster's by 1/k_c, with
// k_r = 1 − 0.005·v and k_c = k_r − 0.01 when v > 0 (terrain and floors 3,
// grid set pieces 1). Exarust applies only the receiver side, as the margin
// a surface keeps against itself: its distances are compared
// 0.995·k_c/k_r short (1.5 % instead of 0.5 %).
const SHADOW_BIAS_MASK: u32 = 7u;
const SHADOW_NORMAL_OFFSET: f32 = 0.008;
const FLIP_Z = vec3(1.0, 1.0, -1.0);

// The disc taps a fragment takes, and the disc's turn (sin, cos). `disc`
// is false when the original's `{?SdwSmps?}` is: one tap and no super-
// sampling, so every lookup is a single one along the plain direction (no
// normal offset, no disc, full GI openness). `gi_first` is where the GI's
// window starts: the original's ambient include indexes its taps with
// `PassIdx + j`, not `PassIdx·SdwSmps + j` as the light loops do.
struct Taps {
    first: i32,
    count: i32,
    gi_first: i32,
    disc: bool,
    turn: vec2<f32>,
}

// The taps one sub-frame takes (`SdwSmps`), carried in the top byte of the
// light records' first element (`exa_render::lights`); 8 when it holds none.
fn shadow_samples() -> i32 {
    let n = i32(exa_lights[0].x >> 24u);
    return select(8, n, n > 0);
}

// The fragment's `SdwSmps` taps; in a supersampled frame (`split`) the
// window of the fragment's sub-frame, as the original spreads the taps
// over its four sub-frames: each 2 × 2 block of the scene image is one
// window pixel and its four pixels are the sub-frames (`PassIdx`), so the
// resolve averages all of them.
fn taps(frag: vec2<f32>, split: bool) -> Taps {
    var t: Taps;
    var pixel = frag;
    let n = shadow_samples();
    t.first = 0;
    t.gi_first = 0;
    t.count = n;
    t.disc = n > 1 || split;
    if split {
        let cell = vec2<i32>(floor(frag));
        let sub = (cell.x & 1) + 2 * (cell.y & 1);
        t.first = n * sub;
        t.gi_first = sub;
        pixel = floor(frag * 0.5) + 0.5;
    }
    let turn = PI * fract(3.555713358 * pixel.x + 0.309269245 * pixel.y);
    t.turn = vec2(sin(turn), cos(turn));
    return t;
}

// Disc tap `j` turned by `t`.
fn tap(t: Taps, j: i32) -> vec2<f32> {
    if !t.disc {
        return vec2(0.0);
    }
    let k = SHADOW_TAPS[j & 31].xy;
    return vec2(k.x * t.turn.y - k.y * t.turn.x, k.x * t.turn.x + k.y * t.turn.y);
}

// The receiver's distance scale for shadow-bias level `v`.
fn shadow_depth_scale(v: u32) -> f32 {
    if v == 0u {
        return SHADOW_DEPTH_SCALE;
    }
    let kr = 1.0 - 0.005 * f32(v);
    return SHADOW_DEPTH_SCALE * (kr - 0.01) / kr;
}

// The shadow-bias level carried in a mesh tag.
fn shadow_bias_level(tag: u32) -> u32 {
    return tag & SHADOW_BIAS_MASK;
}

// Two axes across direction `d` (unit), as the original builds its disc
// frame.
fn disc_frame(d: vec3<f32>) -> array<vec3<f32>, 2> {
    let ia = 1.0 / (1.00001 + d.z);
    let bb = -d.x * d.y * ia;
    return array<vec3<f32>, 2>(vec3(1.0 - d.x * d.x * ia, bb, -d.x), vec3(bb, 1.0 - d.y * d.y * ia, -d.y));
}

fn point_shadow(id: u32, p: vec3<f32>, nrm: vec3<f32>, t: Taps, depth_scale: f32) -> f32 {
    let lt = &view_bindings::clustered_lights.data[id];
    let l = (*lt).position_radius.xyz - p;
    let d = max(length(l), 1e-4);
    let ln = l / d;
    // Toward the light from the surface pushed out along the normal.
    let push = select(0.0, (1.0 - abs(dot(nrm, ln))) * d * SHADOW_NORMAL_OFFSET, t.disc);
    let s_vec = (l - nrm * push) / d;
    let axes = disc_frame(ln);
    let radius = (*lt).position_radius.w;
    var lit = 0.0;
    for (var j = t.first; j < t.first + t.count; j++) {
        let rs = tap(t, j);
        let dir = (axes[0] * rs.x + axes[1] * rs.y) * radius - s_vec;
        // The surface's distance along this tap, in Bevy's cube depth.
        let q = normalize(dir) * d * depth_scale;
        let major = max(abs(q.x), max(abs(q.y), abs(q.z)));
        let zw = -major * (*lt).light_custom_data.xy + (*lt).light_custom_data.zw;
        lit += cube_compare(dir * FLIP_Z, id, zw.x / zw.y);
    }
    return lit / f32(t.count);
}

// Exarust's cached cube shadow maps of static casters
// (`exa_render::cube_shadows`): the original's linear depth, distance /
// (R·k_c), compared against 0.995·d / (R·k_r) with the receiver's k_r.
@group(constants::MATERIAL_BIND_GROUP) @binding(131) var exa_cubes: texture_depth_cube_array;
@group(constants::MATERIAL_BIND_GROUP) @binding(132) var exa_cube_sampler: sampler_comparison;

// The receiver depth scale k_r of shadow-bias level `v`.
fn receiver_scale(v: u32) -> f32 {
    if v == 0u {
        return 1.0;
    }
    return 1.0 - 0.005 * f32(v);
}

// The cached cube's filter, with the same taps as the point-shadow filter.
fn cached_shadow(slot: u32, reach: f32, id: u32, p: vec3<f32>, nrm: vec3<f32>, t: Taps, level: u32) -> f32 {
    let lt = &view_bindings::clustered_lights.data[id];
    let l = (*lt).position_radius.xyz - p;
    let d = max(length(l), 1e-4);
    let ln = l / d;
    let push = select(0.0, (1.0 - abs(dot(nrm, ln))) * d * SHADOW_NORMAL_OFFSET, t.disc);
    let s_vec = (l - nrm * push) / d;
    let axes = disc_frame(ln);
    let radius = (*lt).position_radius.w;
    let reference = SHADOW_DEPTH_SCALE * d / (reach * receiver_scale(level));
    var lit = 0.0;
    for (var j = t.first; j < t.first + t.count; j++) {
        let rs = tap(t, j);
        let dir = (axes[0] * rs.x + axes[1] * rs.y) * radius - s_vec;
        lit += textureSampleCompareLevel(exa_cubes, exa_cube_sampler, dir * FLIP_Z, i32(slot), reference);
    }
    return lit / f32(t.count);
}

fn has_cached_shadow(id: u32) -> bool {
    return exa_lights[1u + light_id(id)].z > 0u;
}

// The shadow of clustered light `id` on a receiver with mesh tag `tag`: the
// cached cube of its static casters times Bevy's cube of its skinned ones.
fn light_shadow(id: u32, p: vec3<f32>, nrm: vec3<f32>, t: Taps, tag: u32, receiver: bool) -> f32 {
    if !receiver {
        return 1.0;
    }
    var shadow = 1.0;
    let rec = exa_lights[1u + light_id(id)];
    if rec.z > 0u {
        shadow = cached_shadow(rec.z - 1u, bitcast<f32>(rec.w), id, p, nrm, t, shadow_bias_level(tag));
    }
    let lt = &view_bindings::clustered_lights.data[id];
    if ((*lt).flags & mesh_view_types::POINT_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u {
        shadow *= point_shadow(id, p, nrm, t, shadow_depth_scale(shadow_bias_level(tag)));
    }
    return shadow;
}

// The fast light loop's bias on a cube lookup (`lightsfst`): the depth
// compared is lowered by a²·0.008, a = 1 − max(N·L, 0) (the vertex normal's
// with a normal map).
const FAST_SHADOW_BIAS: f32 = 0.008;

// The fast loop's tap `j`: the table's three floats as they stand, unturned
// and with no disc frame around the light direction; none without a disc.
fn fast_tap(t: Taps, j: i32) -> vec3<f32> {
    if !t.disc {
        return vec3(0.0);
    }
    return SHADOW_TAPS[j & 31];
}

// The shadow of clustered light `id` in the original's fast light loop
// (`lightsfst`: the grass and translucent programs, `Shd.FastLgt`): each
// lookup is the tap's three floats × the filter radius minus the direction
// to the light (no normal offset), against the distance lowered by
// a²·0.008 (`a` from the caller); the cached cube of static casters times
// Bevy's cube of skinned ones, as `light_shadow`.
fn light_shadow_fast(id: u32, p: vec3<f32>, a: f32, t: Taps, tag: u32, receiver: bool) -> f32 {
    if !receiver {
        return 1.0;
    }
    let lt = &view_bindings::clustered_lights.data[id];
    let l = (*lt).position_radius.xyz - p;
    let d = max(length(l), 1e-4);
    let ln = l / d;
    let radius = (*lt).position_radius.w;
    let level = shadow_bias_level(tag);
    let bias = a * a * FAST_SHADOW_BIAS;
    let rec = exa_lights[1u + light_id(id)];
    let reach = bitcast<f32>(rec.w);
    var shadow = 1.0;
    if rec.z > 0u {
        let reference = SHADOW_DEPTH_SCALE * d / (reach * receiver_scale(level)) - bias;
        var lit = 0.0;
        for (var j = t.first; j < t.first + t.count; j++) {
            let dir = fast_tap(t, j) * radius - ln;
            lit += textureSampleCompareLevel(exa_cubes, exa_cube_sampler, dir * FLIP_Z, i32(rec.z - 1u), reference);
        }
        shadow = lit / f32(t.count);
    }
    if ((*lt).flags & mesh_view_types::POINT_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u {
        // Bevy's cube stores its own depth: the bias as a distance.
        let dist = max(d * shadow_depth_scale(level) - bias * reach * receiver_scale(level), 0.0);
        var lit = 0.0;
        for (var j = t.first; j < t.first + t.count; j++) {
            let dir = fast_tap(t, j) * radius - ln;
            let q = normalize(dir) * dist;
            let major = max(abs(q.x), max(abs(q.y), abs(q.z)));
            let zw = -major * (*lt).light_custom_data.xy + (*lt).light_custom_data.zw;
            lit += cube_compare(dir * FLIP_Z, id, zw.x / zw.y);
        }
        shadow *= lit / f32(t.count);
    }
    return shadow;
}

// The fast loop's taps for the sun: the same window, unturned.
fn fast_taps(t: Taps) -> Taps {
    var out = t;
    out.turn = vec2(0.0, 1.0);
    return out;
}

// The sun's shadow through the original's single map
// (`exa_render::sun_fit::SunShadowFilter`): the receiver's map position,
// unbiased (the casters carry the bias), and the fragment's disc taps
// around it at the light slot's radius (`0.0025 · softness` of the map),
// each a hardware 2 × 2 comparison, averaged. Outside the map the
// clamp-to-edge sampler repeats the border texels, as the original's does,
// and there is no far bound. Without the fitted map (a zero radius, or
// Bevy's own cascades) Bevy's filter stands in.
fn sun_shadow(i: u32, world_position: vec4<f32>, nrm: vec3<f32>, view_z: f32, frag: vec2<f32>, t: Taps) -> f32 {
    let sun = &view_bindings::lights.directional_lights[i];
    let radius = bitcast<f32>(exa_lights[0].y);
    if (*sun).num_cascades != 1u || !(radius > 0.0) {
        return shadows::fetch_directional_shadow(i, world_position, nrm, view_z, frag);
    }
    let clip = (*sun).cascades[0].clip_from_world * vec4(world_position.xyz, 1.0);
    // Bevy's map rows run down from the top: the original's texture v (and
    // its taps' y) point the other way.
    let uv = clip.xy * vec2(0.5, -0.5) + vec2(0.5);
    let depth = clamp(clip.z, 0.0, 1.0);
    let layer = i32((*sun).depth_texture_base_index);
    var lit = 0.0;
    for (var j = t.first; j < t.first + t.count; j++) {
        let rs = tap(t, j);
        lit += shadow_sampling::sample_shadow_map_hardware(uv + vec2(rs.x, -rs.y) * radius, depth, layer);
    }
    return lit / f32(t.count);
}

fn cube_compare(dir: vec3<f32>, id: u32, depth: f32) -> f32 {
    @if(NO_CUBE_ARRAY_TEXTURES_SUPPORT)
    return textureSampleCompare(
        view_bindings::point_shadow_textures,
        view_bindings::point_shadow_textures_comparison_sampler,
        dir,
        depth,
    );
    @else
    return textureSampleCompareLevel(
        view_bindings::point_shadow_textures,
        view_bindings::point_shadow_textures_comparison_sampler,
        dir,
        i32(id),
        depth,
    );
}

// Light records and mesh light lists (`exa_render::lights`), bound to every
// surface material: element 0 holds the first list's index (bits 0–23, with
// `SdwSmps` above), element 1 + id
// light `id`'s shaping (y, z), each list two elements (count, then ids).
@group(constants::MATERIAL_BIND_GROUP) @binding(130) var<storage, read> exa_lights: array<vec4<u32>>;

// A clustered light's id in the records, carried above Bevy's default point
// bias. The field itself must remain a valid shadow bias: skinned characters
// still cast through Bevy's shadow maps.
const LIGHT_ID_BIAS: f32 = 0.08;
const LIGHT_ID_STEP: f32 = 0.00001;

fn light_id(index: u32) -> u32 {
    let bias = view_bindings::clustered_lights.data[index].shadow_depth_bias;
    return u32(round((bias - LIGHT_ID_BIAS) / LIGHT_ID_STEP));
}

// Whether the mesh with tag `tag` is lit by clustered light `index`: a mesh
// with a light list (tag bits 3 and up) only by the lights on it, as the
// original lights an object by its strongest links; others by every light.
fn lit_by(tag: u32, index: u32) -> bool {
    let slot = (tag >> 3u) & LIGHT_SLOT_MASK;
    if slot == 0u {
        return true;
    }
    let base = (exa_lights[0].x & 0xFFFFFFu) + 2u * (slot - 1u);
    let a = exa_lights[base];
    let b = exa_lights[base + 1u];
    let id = light_id(index);
    let n = a.x;
    return (n > 0u && a.y == id) || (n > 1u && a.z == id) || (n > 2u && a.w == id)
        || (n > 3u && b.x == id) || (n > 4u && b.y == id) || (n > 5u && b.z == id);
}

// Bevy's range for a light without the original's range flag (metres); the
// original leaves its attenuation at 0, so it does not fall off at all.
// Matches `exa_render::lights::UNRANGED_RANGE`.
const UNRANGED_RANGE: f32 = 500.0;

// A point light's distance falloff: max(1 − d/range, 0)⁴ (Bevy's range is
// 1.25 radii, so 1 − 0.8·d/R), or 1 for an unranged light.
fn falloff(d: f32, range: f32) -> f32 {
    if range >= UNRANGED_RANGE {
        return 1.0;
    }
    return pow(max(1.0 - d / max(range, 1e-3), 0.0), 4.0);
}

// A level light's vertical shaping for the vertical part `ly` of the
// direction to it (1 straight below): max((2^(z·(ly + (1 − ly)·y)) − 1) /
// (2^z − 1), 0), with y and z from the light's record. Unshaped lights
// carry (1, 1): a factor of 1.
fn vertical_shaping(index: u32, ly: f32) -> f32 {
    let rec = exa_lights[1u + light_id(index)];
    let y = bitcast<f32>(rec.x);
    let z = bitcast<f32>(rec.y);
    let a = (ly + (1.0 - ly) * y) * z;
    return max((exp2(a) - 1.0) / max(exp2(z) - 1.0, 1e-4), 0.0);
}

// The fragment's view depth, for the light clusters and the sun's cascades.
fn view_depth(world_position: vec4<f32>) -> f32 {
    return dot(vec4<f32>(
        view_bindings::view.view_from_world[0].z,
        view_bindings::view.view_from_world[1].z,
        view_bindings::view.view_from_world[2].z,
        view_bindings::view.view_from_world[3].z,
    ), world_position);
}

// Every point light and the sun on surface `s` at `world_position`, with
// shadows when the mesh receives them (`nrm` offsets the shadow lookups,
// `t` are the fragment's disc taps, `tag` its mesh tag: shadow-bias level and
// light list).
fn direct(s: Surface, world_position: vec4<f32>, nrm: vec3<f32>, frag: vec2<f32>, t: Taps, receiver: bool, tag: u32) -> Lit {
    var out: Lit;
    let p = world_position.xyz;
    let view_z = view_depth(world_position);
    let ortho = view_bindings::view.clip_from_view[3].w == 1.0;
    let cluster = clustering::view_fragment_cluster_index(frag, view_z, ortho);
    let ranges = clustering::unpack_clusterable_object_index_ranges(cluster);
    for (var i = ranges.first_point_light_index_offset; i < ranges.first_spot_light_index_offset; i++) {
        let id = clustering::get_clusterable_object_id(i);
        if !lit_by(tag, id) {
            continue;
        }
        let lt = &view_bindings::clustered_lights.data[id];
        let to = (*lt).position_radius.xyz - p;
        let d = length(to);
        let atn = falloff(d, (*lt).range) * vertical_shaping(id, to.y / max(d, 1e-4));
        if atn <= 0.0 {
            continue;
        }
        let shadow = light_shadow(id, p, nrm, t, tag, receiver);
        let lit = light(s, to / max(d, 1e-4), (*lt).color_inverse_square_range.rgb * atn * shadow);
        out.diffuse += lit.diffuse;
        out.specular += lit.specular;
    }
    for (var i = 0u; i < view_bindings::lights.n_directional_lights; i++) {
        let sun = &view_bindings::lights.directional_lights[i];
        var shadow = 1.0;
        if receiver && ((*sun).flags & mesh_view_types::DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u {
            shadow = sun_shadow(i, world_position, nrm, view_z, frag, t);
        }
        let lit = light(s, (*sun).direction_to_light, (*sun).color.rgb / SUN_LUX * shadow);
        out.diffuse += lit.diffuse;
        out.specular += lit.specular;
    }
    return out;
}

// The GI taps' mean: light and openness averaged, the openness full when
// the original reads a single sample without its disc.
fn gi_mean(sum: vec4<f32>, t: Taps) -> vec4<f32> {
    let g = sum / f32(t.count);
    return vec4(g.rgb, select(1.0, g.a, t.disc));
}

// The original's frame across the normal for the GI taps, with its 0.1
// clamp that keeps the 1/(1 + n.z) term finite toward −Z.
struct GiFrame {
    ax: vec3<f32>,
    ay: vec3<f32>,
}

fn gi_frame(n: vec3<f32>) -> GiFrame {
    let a = 1.0 / max(1.0 + n.z, 0.1);
    let cross_xy = -n.x * n.y * a;
    return GiFrame(
        vec3(1.0 - n.x * n.x * a, cross_xy, -n.x),
        vec3(cross_xy, 1.0 - n.y * n.y * a, -n.y),
    );
}

// Where disc tap `j` reads the GI volume (texture axes X, Z, Y): spread half
// a unit across the normal and taken 20 cm out along it. `origin` and
// `extent` place the volume (metres).
fn gi_tap(f: GiFrame, origin: vec3<f32>, extent: vec3<f32>, p: vec3<f32>, n: vec3<f32>, t: Taps, j: i32) -> vec3<f32> {
    let rs = tap(t, j);
    let d = n + (f.ax * rs.x + f.ay * rs.y) * 0.5;
    let w = (p + d * 0.2 - origin) / extent;
    return w.xzy;
}

// The GI volume around a surface point: the fragment's disc taps (`t`),
// light and openness averaged.
fn gi_sample(
    volume: texture_3d<f32>,
    volume_sampler: sampler,
    origin: vec3<f32>,
    extent: vec3<f32>,
    p: vec3<f32>,
    n: vec3<f32>,
    t: Taps,
) -> vec4<f32> {
    let f = gi_frame(n);
    var sum = vec4(0.0);
    for (var j = t.gi_first; j < t.gi_first + t.count; j++) {
        sum += textureSampleLevel(volume, volume_sampler, gi_tap(f, origin, extent, p, n, t, j), 0.0);
    }
    return gi_mean(sum, t);
}

// The resident GI block an object samples, as the original's per-object
// lookup picks it from the object's origin `o` (world metres): its offset
// from the block grid's low edge (`grid.xy`, centimetres) times 1/4800,
// floored per axis, names a block-grid cell, and the slot whose block holds
// that cell (`cells[k].xy`, with `cells[k].z` 1 for a bound slot) is the
// one sampled. `GI_NO_BLOCK` when no resident block holds it: the original
// then binds texture 0, which reads (0, 0, 0, 1). With `grid.z` 0 (a level
// whose grid has no built cell) every object samples slot 0.
const GI_NO_BLOCK: u32 = 9u;
fn gi_slot(grid: vec4<f32>, cells: array<vec4<i32>, 9>, o: vec3<f32>) -> u32 {
    if grid.z == 0.0 {
        return 0u;
    }
    let cell = vec2<i32>(floor((o.xz * 100.0 - grid.xy) * 0.00020833334));
    return gi_slot_of_cell(cells, cell);
}

// The mesh tag's light-list slot (bits 3–19) and the GI cell above it
// (`exa_render::gi_tag`: bits 20–25 x + 1, 26–31 z + 1, 0 for none).
const LIGHT_SLOT_MASK: u32 = 131071u;
const GI_TAG_SHIFT: u32 = 20u;

// The resident block an object samples: the cell its bounds centre falls
// in, carried in its mesh tag (the original's per-object `VXGIPos` takes
// the node's world bounding-sphere centre); a mesh without one picks by its
// origin `o`.
fn gi_slot_tagged(grid: vec4<f32>, cells: array<vec4<i32>, 9>, o: vec3<f32>, tag: u32) -> u32 {
    let bits = tag >> GI_TAG_SHIFT;
    if grid.z == 0.0 || bits == 0u {
        return gi_slot(grid, cells, o);
    }
    let cell = vec2<i32>(i32(bits & 63u) - 1, i32((bits >> 6u) & 63u) - 1);
    return gi_slot_of_cell(cells, cell);
}

fn gi_slot_of_cell(cells: array<vec4<i32>, 9>, cell: vec2<i32>) -> u32 {
    for (var k = 0u; k < 9u; k++) {
        if cells[k].z != 0 && all(cells[k].xy == cell) {
            return k;
        }
    }
    return GI_NO_BLOCK;
}

// The original's `Ambient.xyz` with voxel GI: the level ambient (`level`,
// passed ×16) × 15.
fn gi_level(level: vec3<f32>) -> vec3<f32> {
    return level / AMBIENT_SCALE * GI_SCALE;
}

// The ambient from a GI sample `g` (light, openness) indoors: lifted where
// faint, (1 − a)²·0.03/(a + 0.016) + 0.47·a + 0.53 for a = |light|, × the
// level ambient × 15 × openness.
fn gi_ambient(g: vec4<f32>, level: vec3<f32>) -> vec3<f32> {
    let a = length(g.rgb);
    let b = (1.0 - a) * (1.0 - a) * 0.03 / (a + 0.016) + (a * 0.47 + 0.53);
    return g.rgb * (gi_level(level) * b * g.a);
}

// The GI's shading under an open sky (the original's `Env.Outdoor`).
struct GiOutdoor {
    // The ambient: `light` × the environment cube around the normal (mip 7)
    // × `Ambient.w`·5.
    ambient: vec3<f32>,
    // The volume's light shaded, before the cube: what the reflections and
    // the fog take for the ambient outdoors.
    light: vec3<f32>,
}

// `Ambient.w` under an open sky (8 indoors, `REFLECTION_STRENGTH`).
const AMBIENT_W_OUTDOOR: f32 = 3.0;

// The ambient from a GI sample `g` under an open sky, with `cube` the
// environment cube's colour around the normal at mip 7: the openness
// is raised to 1 − (1 − open)·a·32 where the light a = |light| is faint
// (never below it), the light is lifted by (1 − a)²·0.08/(a + 0.035) + a, × the level ambient
// × 15 × openness; the ambient is that × the cube × `Ambient.w`·5.
fn gi_ambient_outdoor(g: vec4<f32>, level: vec3<f32>, cube: vec3<f32>) -> GiOutdoor {
    let a = length(g.rgb);
    let occ = max(1.0 - (1.0 - g.a) * a * 32.0, g.a);
    let b0 = 1.0 - a;
    let b = (b0 * b0 * 0.08) / (a + 0.035) + a;
    let light = g.rgb * (gi_level(level) * b * occ);
    return GiOutdoor(light * (cube * (AMBIENT_W_OUTDOOR * 5.0)), light);
}
