// The original's surface shading (its `shadeopt` program) for models, on
// Bevy's lights; the lighting itself is shared (`shading.wesl`). Rules:
// docs/RENDERING.md.

import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_bindings::mesh,
    mesh_view_bindings as view_bindings,
    mesh_view_types,
    mesh_types::MESH_FLAGS_SHADOW_RECEIVER_BIT,
    clustered_forward as clustering,
};
import exa_render::shading::{
    Surface, Lit, Taps, taps, gi_mean, lit_by, light_shadow, light_shadow_fast, has_cached_shadow, fast_taps, sun_shadow, light, light_fast, light_translucent, light_skin, schlick, view_depth, vertical_shaping, falloff,
    gi_frame, gi_tap, gi_slot_tagged, gi_ambient, gi_ambient_outdoor, GI_NO_BLOCK,
    REFLECTION_STRENGTH, AMBIENT_W_OUTDOOR, ENVIRONMENT_FALLBACK, AMBIENT_SCALE, SUN_LUX,
};
import exa_render::hair::{
    light_hair, hair_rim_colour, hair_ambient_weight, hair_reflection_dir, hair_reflection_weight, strand_tangent, strand_alpha, fibre_light, fibre_fresnel,
};
import exa_render::shadesmk::{smoke_offset, smoke_alpha};

struct ExaParams {
    // Linear rgb (×1.5 for legacy materials); a = opacity.
    diffuse: vec4<f32>,
    // Linear rgb × level; w = glossiness.
    specular: vec4<f32>,
    // Linear rgb (×2 lit with an emissive map); a = unlit opacity.
    emissive: vec4<f32>,
    flags: u32,
    // The LOD bias on colour-texture samples (`ExaParams::texture_bias`).
    texture_bias: f32,
    // The second flag word (`material::flags2`).
    flags2: u32,
    // The camera's cut-away fade: the opacity that replaces the diffuse
    // alpha with `CUT_AWAY_BLEND` (`ExaParams::cut_away_opacity`).
    cut_away_opacity: f32,
    gi_origin: vec4<f32>,
    gi_extent: vec4<f32>,
    // Parallax scale per UV axis (xy), displacement-shadow step (z), bias (w).
    displacement: vec4<f32>,
    // Skin: the scattered share of the diffuse colour (rgb) and the blur (w).
    subsurface: vec4<f32>,
    // Opacity fall-off: alpha += 2^((x − N·V)·y)·z.
    opacity_falloff: vec4<f32>,
    // The per-object GI pick (`exa_render::gi::GiSlots`): the block grid's
    // low edge in cm (xy) and the mode (z); each slot's block-grid cell
    // (xy, z = 1 when bound) and sample origin.
    gi_grid: vec4<f32>,
    gi_cells: array<vec4<i32>, 9>,
    gi_origins: array<vec4<f32>, 9>,
    // The dirt modes' take 2 − amount (w; `DirtMode::take`).
    dirt: vec4<f32>,
}

const DIFFUSE_MAP: u32 = 1u;
const NORMAL_MAP: u32 = 2u;
const SPECULAR_MAP: u32 = 4u;
const EMISSIVE_MAP: u32 = 8u;
const OPACITY_MAP: u32 = 16u;
const LIT: u32 = 32u;
const PACKED_SPECULAR: u32 = 64u;
const TWO_SIDED: u32 = 128u;
const ENVIRONMENT: u32 = 256u;
const DIRT_MAP: u32 = 512u;
const GLOSS_MAP: u32 = 1024u;
const GI: u32 = 2048u;
const HEIGHT_MAP: u32 = 4096u;
const DISPLACEMENT_SHADOWS: u32 = 8192u;
const DEBUG_GI: u32 = 16384u;
const SPLIT_TAPS: u32 = 32768u;
const SUBSURFACE: u32 = 65536u;
const FADE_TO_BLACK: u32 = 131072u;
const TINT_AS_SRGB: u32 = 262144u;
// The horizontal distance from the origin (m) at which the fade to black
// reaches black (`exa_render::material::FADE_RADIUS`).
const FADE_RADIUS: f32 = 2.0;
// The mip level of the diffuse map the light scattered under the skin
// takes its colour from (the original's subsurface program).
const SCATTER_COLOUR_LOD: f32 = 1.5;
const ADDITIVE: u32 = 524288u;
const OPACITY_FALLOFF: u32 = 1048576u;
// Blood (the original's dirt mode 4) as its apparel and item, skin and hair
// programs show it (`exa_render::material::BloodProgram`).
const BLOOD: u32 = 2097152u;
const BLOOD_SKIN: u32 = 4194304u;
const BLOOD_HAIR: u32 = 8388608u;
// The diffuse map is a single-channel BC4 image (the original's luminance
// LATC upload): its red channel is the whole colour, with no sRGB decode.
const GREY_DIFFUSE: u32 = 16777216u;
// The diffuse map skips the LOD bias (a record with a secondary colour).
const SKIP_DIFFUSE_BIAS: u32 = 33554432u;
// The specular and emissive maps are single-channel BC4 images (the same
// luminance LATC upload): the shader repeats the red channel over rgb.
const GREY_SPECULAR: u32 = 67108864u;
const GREY_EMISSIVE: u32 = 134217728u;
// The hair program (`shadehar_f`, `hair.wesl`).
const HAIR: u32 = 268435456u;
// The material word lacks `MatSpc`: no specular sum at all.
const NO_SPECULAR: u32 = 536870912u;
// The level has an open sky: the GI takes the original's outdoor shading
// (`Env.Outdoor`, `exa_render::gi::GiOutdoor`).
const OUTDOOR: u32 = 1073741824u;
// Debug view: the direct lights only, or with DEBUG_GI the GI's share only
// (`EXA_GI_DEBUG=direct|ambient`).
const DEBUG_SPLIT: u32 = 2147483648u;
const BLOOD_TINT = vec3(0.6, 0.03, 0.0);
const HAIR_BLOOD_TINT = vec3(0.45, 0.03, 0.02);
const SKIN_ALPHA_FLOOR: f32 = 0.02;
const CLOTH_BLOOD_GAIN: f32 = 1.3;
const WET_ROUGHNESS: f32 = 0.2;
// Displacement-shadow taps toward each light: four per sub-sample over the
// original's four supersampling passes.
const SHADOW_STEPS: i32 = 16;
// The original's texture LOD bias at its top texture quality with 4×
// supersampling, −0.75 × (4 − 1)/3, on colour textures only (not normal,
// gloss or packed specular maps). Rules: docs/RENDERING.md (Textures).

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> material: ExaParams;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var diffuse_map: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var diffuse_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var normal_map: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var normal_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(105) var specular_map: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(106) var specular_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(107) var emissive_map: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(108) var emissive_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(109) var opacity_map: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(110) var opacity_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(111) var environment_map: texture_cube<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(112) var environment_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(113) var dirt_map: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(114) var dirt_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(115) var gloss_map: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(116) var gloss_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(117) var gi_volume: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(118) var gi_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(121) var gi_volume_1: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(122) var gi_volume_2: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(123) var gi_volume_3: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(124) var gi_volume_4: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(125) var gi_volume_5: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(126) var gi_volume_6: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(127) var gi_volume_7: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(128) var gi_volume_8: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(119) var height_map: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(120) var height_sampler: sampler;
// The original's `FrmBuf`: a field of the previous frame the post chain
// left, the quarter-size blurred bright pass (the low field,
// `exa_render::local_reflection`) or, for a sharp refraction, the half-size
// bright pass (the high field, `exa_render::refraction`).
@group(constants::MATERIAL_BIND_GROUP) @binding(133) var scene_field: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(134) var scene_field_sampler: sampler;

// `flags2`: the original's local reflection (`Shd.LocalRef`).
const LOCAL_REFLECTION: u32 = 1u;
// `EXA_LOCAL_REF_DEBUG`: such a surface shows its low-field read × 4.
const DEBUG_LOCAL_REFLECTION: u32 = 2u;
// `flags2`: the camera's cut-away fade, blended at `cut_away_opacity`.
const CUT_AWAY_BLEND: u32 = 4u;
// `flags2`: the cut-away fade settled under supersampling: drawn into half
// of each 2 × 2 block (`exa_render::material::flags2::CUT_AWAY_HALF`).
const CUT_AWAY_HALF: u32 = 8u;
// `flags2`: the original's dirt modes 1 (grime) and 2 (wear) in its PBR
// program (`exa_render::material::DirtMode`).
const DIRT_GRIME: u32 = 16u;
const DIRT_WORN: u32 = 32u;
// `flags2`: the dirt map is a single-channel BC4 image (red is the colour).
const GREY_DIRT: u32 = 64u;
// `flags2`: the original's grass program (`shadegrs_f`) for terrain plants
// (`exa_render::material::flags2::GRASS`).
const GRASS: u32 = 128u;
// `flags2`: the original's smoke and mist program (`shadesmk_f`), which
// every type-2 record draws with (`exa_render::material::flags2::SMOKE`).
const SMOKE: u32 = 256u;
// `flags2`: the PBR program's fast light loop (`Shd.FastLgt`) and the
// translucent program (`shadetrl_f`), `exa_render::material::flags2`.
const FAST_LIGHT: u32 = 512u;
const TRANSLUCENT: u32 = 1024u;
// `flags2`: the original's refraction (`Mat.Refract` in its PBR program,
// `exa_render::refraction`).
const REFRACTION: u32 = 2048u;
const HUMAN_SKIN: u32 = 8192u;
const WOVEN: u32 = 16384u;
const PIGMENT_HAIR: u32 = 65536u;

// The material's opacity (`MatDif.a`): the cut-away fade's own while the
// mesh fades, as the original's faded pass writes it for the draw.
fn material_alpha() -> f32 {
    if (material.flags2 & CUT_AWAY_BLEND) != 0u {
        return material.cut_away_opacity;
    }
    return material.diffuse.a;
}
const LOCAL_PUSH_BASE: f32 = 1.05;
const LOCAL_PUSH_SCALE: f32 = 0.05;
const LOCAL_READ_GAIN: f32 = 1.5;
const LOCAL_VIEW_PRJ_CM: f32 = 500.0;

// The original's `{$reflection}` program: the low field read just off the
// fragment's screen position, pushed along the view-space normal by
// n.xy·(1.05/(1.05 − n.z) − 1)·0.05·ViewPrj/w (w the clip depth in cm,
// `ViewPrj` the projection's scales × 500 cm), × 1.5.
fn local_reflection(n: vec3<f32>, p: vec3<f32>, frag: vec2<f32>) -> vec3<f32> {
    let view = view_bindings::view;
    let nv = (view.view_from_world * vec4(n, 0.0)).xyz;
    let w_cm = -(view.view_from_world * vec4(p, 1.0)).z * 100.0;
    let k = LOCAL_PUSH_BASE / (LOCAL_PUSH_BASE - nv.z) - 1.0;
    let prj = vec2(view.clip_from_view[0].x, view.clip_from_view[1].y) * LOCAL_VIEW_PRJ_CM;
    var o = nv.xy * (k * LOCAL_PUSH_SCALE) * prj / w_cm;
    // GL's texture y runs up the screen; the target's runs down.
    o.y = -o.y;
    let uv = frag / view.viewport.zw + o;
    return textureSampleLevel(scene_field, scene_field_sampler, uv, 0.0).rgb * LOCAL_READ_GAIN;
}

const REFRACT_PUSH_SCALE: f32 = 0.01;
const REFRACT_GI_PUSH_BASE: f32 = 1.5;
const REFRACT_TINT_GREY: f32 = 0.2;
const REFRACT_GAIN_GI: f32 = 8.0;
const REFRACT_GAIN: f32 = 12.0;

// The original's `{$refraction}`: the scene field read behind the surface,
// pushed along the view-space normal r by its strength s (`OpcFll.w`):
// inside the GI volume r·(1.5 − r.z) with xy × 0.01·s, else r·r.z·0.01·s;
// then × ViewPrj/w (w the clip depth in cm). The read is weighted by
// min(max(1 − |a + 0.9|·1.5, 0) + (1 + a)³·0.7, 1), a = (eye → surface)·n,
// tinted mix(dif, 0.2, −0.1 − 0.2a) and scaled 8 (GI) or 12.
fn refraction(n: vec3<f32>, v: vec3<f32>, p: vec3<f32>, frag: vec2<f32>, dif: vec3<f32>) -> vec3<f32> {
    let view = view_bindings::view;
    var r = (view.view_from_world * vec4(n, 0.0)).xyz;
    let strength = material.opacity_falloff.w;
    let gi = has(GI);
    if gi {
        r *= REFRACT_GI_PUSH_BASE - r.z;
        r = vec3(r.xy * (REFRACT_PUSH_SCALE * strength), r.z);
    } else {
        r *= r.z * REFRACT_PUSH_SCALE * strength;
    }
    let w_cm = -(view.view_from_world * vec4(p, 1.0)).z * 100.0;
    let prj = vec2(view.clip_from_view[0].x, view.clip_from_view[1].y) * LOCAL_VIEW_PRJ_CM;
    var o = r.xy * prj / w_cm;
    // GL's texture y runs up the screen; the target's runs down.
    o.y = -o.y;
    let uv = frag / view.viewport.zw + o;
    let read = textureSampleLevel(scene_field, scene_field_sampler, uv, 0.0).rgb;
    let a = dot(-v, n);
    let c = 1.0 + a;
    let w = min(max(1.0 - abs(a + 0.9) * 1.5, 0.0) + c * c * c * 0.7, 1.0);
    let tint = mix(dif, vec3(REFRACT_TINT_GREY), -0.1 - a * 0.2);
    return read * w * tint * select(REFRACT_GAIN, REFRACT_GAIN_GI, gi);
}

// Resident block `k`'s light at texture position `w`; with no block, the
// original's texture 0: no light and full openness.
fn gi_texel(k: u32, w: vec3<f32>) -> vec4<f32> {
    switch k {
        case 0u: { return textureSampleLevel(gi_volume, gi_sampler, w, 0.0); }
        case 1u: { return textureSampleLevel(gi_volume_1, gi_sampler, w, 0.0); }
        case 2u: { return textureSampleLevel(gi_volume_2, gi_sampler, w, 0.0); }
        case 3u: { return textureSampleLevel(gi_volume_3, gi_sampler, w, 0.0); }
        case 4u: { return textureSampleLevel(gi_volume_4, gi_sampler, w, 0.0); }
        case 5u: { return textureSampleLevel(gi_volume_5, gi_sampler, w, 0.0); }
        case 6u: { return textureSampleLevel(gi_volume_6, gi_sampler, w, 0.0); }
        case 7u: { return textureSampleLevel(gi_volume_7, gi_sampler, w, 0.0); }
        case 8u: { return textureSampleLevel(gi_volume_8, gi_sampler, w, 0.0); }
        default: { return vec4(0.0, 0.0, 0.0, 1.0); }
    }
}

// The GI sample of resident block `k` (`gi_slot`): the disc taps around
// the surface point, light and openness averaged.
fn gi_block_sample(k: u32, p: vec3<f32>, n: vec3<f32>, t: Taps) -> vec4<f32> {
    if k >= GI_NO_BLOCK {
        return vec4(0.0, 0.0, 0.0, 1.0);
    }
    let extent = material.gi_extent.xyz;
    let origin = material.gi_origins[k].xyz;
    let f = gi_frame(n);
    var sum = vec4(0.0);
    for (var j = t.gi_first; j < t.gi_first + t.count; j++) {
        sum += gi_texel(k, gi_tap(f, origin, extent, p, n, t, j));
    }
    return gi_mean(sum, t);
}

fn height(uv: vec2<f32>) -> f32 {
    return textureSample(height_map, height_sampler, uv).r;
}

// The height map's shadow on one light (direction l): taps marched toward
// the light in the tangent plane; lit where the surface stands above them.
fn displacement_shadow(uv: vec2<f32>, l: vec3<f32>, ax: vec3<f32>, ay: vec3<f32>, n: vec3<f32>, h0: f32) -> f32 {
    // Tangent-space light; its y runs along +v.
    let t = vec3(dot(l, ax), -dot(l, ay), dot(l, n));
    let a = material.displacement.z * (2.0 - t.z);
    var lit = 0.0;
    for (var j = 1; j <= SHADOW_STEPS; j++) {
        let h = height(uv + t.xy * a * f32(j));
        lit += clamp((h0 + 0.1 * t.z - h) * 20.0, 0.0, 1.0);
    }
    return lit / f32(SHADOW_STEPS);
}

fn has(bit: u32) -> bool {
    return (material.flags & bit) != 0u;
}

// Approximate the spread of incident light under human skin at close
// range. Adjacent receivers lie on the local tangent plane; keep the
// centre sample for the sharp surface and move only the scattered share.
fn skin_irradiance(id: u32, p: vec3<f32>, n: vec3<f32>, l: vec3<f32>, disc: Taps,
                   tag: u32, visibility: f32, depth: f32) -> vec3<f32> {
    let axis = l - n * dot(n,l);
    let spread = axis * (0.004 / sqrt(max(dot(axis, axis), 0.0625)));
    let plus = light_shadow(id, p + spread, n, disc, tag, true);
    let minus = light_shadow(id, p - spread, n, disc, tag, true);
    let weight = vec3(0.48, 0.22, 0.09) * (1.0 - smoothstep(2.0, 5.0, depth));
    return mix(vec3(visibility), vec3((plus + minus) * 0.5), weight);
}

// The sRGB curve's decoding, per channel.
fn srgb_to_linear(c: vec3<f32>) -> vec3<f32> {
    let lo = c / 12.92;
    let hi = pow((c + 0.055) / 1.055, vec3(2.4));
    return select(hi, lo, c <= vec3(0.04045));
}

// The colour as drawn. Alpha is clamped to [0, 1] as the original's 8-bit
// target clamps a fragment before blending; the opacity fall-off takes it
// past 1 at a glass's outline, which on Exarust's float target would
// subtract what is behind. Additive surfaces (the original's SRC_ALPHA, ONE)
// go through Bevy's premultiplied blending (ONE, ONE_MINUS_SRC_ALPHA) as
// their colour, clamped to 1 likewise, times alpha with no alpha, which
// leaves what is behind them whole.
fn blended(rgb: vec3<f32>, alpha: f32) -> vec4<f32> {
    let a = clamp(alpha, 0.0, 1.0);
    if has(ADDITIVE) {
        return vec4(min(rgb, vec3(1.0)) * a, 0.0);
    }
    return vec4(rgb, a);
}

// The original's world fog (its `fog` snippet, fog mode 1, below the
// voxel-march quality): b = min(distance · FogColr.w, 1) with FogColr.w one
// over the stored span, and the surface mixed by b towards the fog colour
// (the frame's scratch colour) × (amb · 0.5 + 0.5). The span reaches the
// shader as the camera's linear `DistanceFog` (start 0, end the span, in
// metres, as `exa_world::environment` sets it; Bevy binds it only to a
// view with one); without it, or in any other mode, there is no fog.
fn fog_amount(p: vec3<f32>) -> f32 {
@if(DISTANCE_FOG) {
    let f = view_bindings::fog;
    if f.mode == mesh_view_types::FOG_MODE_LINEAR {
        return min(distance(p, view_bindings::view.world_position.xyz) / f.be.y, 1.0);
    }
}
    return 0.0;
}

fn fog_colour() -> vec3<f32> {
@if(DISTANCE_FOG) {
    return view_bindings::fog.base_color.rgb;
}
@else {
    return vec3(0.0);
}
}

fn fogged(colour: vec3<f32>, p: vec3<f32>, amb: vec3<f32>) -> vec3<f32> {
    let b = fog_amount(p);
    if b <= 0.0 {
        return colour;
    }
    return mix(colour, fog_colour() * (amb * 0.5 + 0.5), b);
}

// The original's smoke and mist program (`shadesmk_f`): black, with the
// alpha of `exa_render::shadesmk` from the facing ratio, the opacity
// texture's alpha read at the scrolled `UVOfst` and again shifted by its
// xy (0.25 without the texture), and the vertex alpha (1 without a colour
// stream, as GL's default attribute). Under the level's distance fog (fog
// mode 1) the shipped program reads `amb` and `b`, which it never declares,
// so it does not build and the original skips the draw.
fn smoke(in: VertexOutput, uv: vec2<f32>) -> vec4<f32> {
@if(DISTANCE_FOG) {
    discard;
}
    let nrm = normalize(in.world_normal);
    let vwr = normalize(in.world_position.xyz - view_bindings::view.world_position.xyz);
    let ndv = abs(dot(vwr, nrm));
    var t = 0.25;
    if has(OPACITY_MAP) {
        let ofs = smoke_offset(view_bindings::globals.time);
        var tc = uv;
        tc.y = tc.y + ofs.z;
        t = textureSampleBias(opacity_map, opacity_sampler, tc, material.texture_bias).a;
        tc = tc + ofs.xy;
        t = t * textureSampleBias(opacity_map, opacity_sampler, tc, material.texture_bias).a;
    }
    var colour_alpha = 1.0;
@if(VERTEX_COLORS) {
    colour_alpha = in.color.a;
}
    return blended(vec3(0.0), smoke_alpha(ndv, t, colour_alpha));
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var out: FragmentOutput;
    // A settled cut-away under supersampling keeps one diagonal of each
    // 2 × 2 block: half of the four sub-frames the block resolves.
    if (material.flags2 & CUT_AWAY_HALF) != 0u {
        let cell = vec2<u32>(in.position.xy);
        if ((cell.x ^ cell.y) & 1u) != 0u {
            discard;
        }
    }
    var uv = vec2(0.0);
@if(VERTEX_UVS_A) {
    uv = in.uv;
}
    if (material.flags2 & SMOKE) != 0u {
        out.color = smoke(in, uv);
        return out;
    }
    let p = in.world_position.xyz;
    // On an orthographic sheet the view rays are parallel across all pairs.
    let ortho = view_bindings::view.clip_from_view[3].w == 1.0;
    let v = select(normalize(view_bindings::view.world_position.xyz - p), view_bindings::view.world_from_view[2].xyz, ortho);
    // Parallax: the view in tangent space shifts the texture coordinates
    // by the height map, in four accumulating steps; every map then reads
    // at the shifted coordinates.
    var displaced = false;
    var dsp_val = 0.0;
    var ax = vec3(1.0, 0.0, 0.0);
    var ay = vec3(0.0, 0.0, 1.0);
    let ns = normalize(in.world_normal);
@if(VERTEX_TANGENTS) {
    if has(HEIGHT_MAP) {
        let tg = normalize(in.world_tangent.xyz);
        let btng = normalize(cross(tg, ns) * in.world_tangent.w);
        let eye = -v;
        let vt = vec3(dot(eye, tg), dot(eye, btng), dot(eye, ns));
        let dsp = vt.xy * material.displacement.xy * (4.0 + 3.0 * vt.z);
        for (var k = 0; k < 4; k++) {
            dsp_val = height(uv) - 0.5;
            uv -= dsp * dsp_val;
        }
        ax = normalize(in.world_tangent.xyz - ns * dot(in.world_tangent.xyz, ns));
        ay = cross(ns, ax) * in.world_tangent.w;
        displaced = true;
    }
}
    var dif_tex = vec4(1.0);
    if has(DIFFUSE_MAP) {
        let dif_bias = select(material.texture_bias, 0.0, has(SKIP_DIFFUSE_BIAS));
        dif_tex = textureSampleBias(diffuse_map, diffuse_sampler, uv, dif_bias);
        if has(GREY_DIFFUSE) {
            // A BC4 diffuse is the original's single-channel luminance
            // format: one grey channel, never sRGB-decoded by the hardware.
            dif_tex = vec4(dif_tex.rrr, dif_tex.a);
        }
    }
    // The programs' cuts on the diffuse map, compiled in only for the
    // alpha-tested records (the terrain plants among them), so that every
    // other surface keeps its early depth test. The grass program always
    // drops a texel whose alpha is below 0.1 (`shadegrs_f`); an alpha-tested
    // record (`Shd.AlphaTst`) drops one below 1/2: of the map's alpha in the
    // PBR and translucent programs, of MatDif.a times it in the skin
    // program, of (a - 1 + MatEmi.a)/MatEmi.a in the hair program without a
    // specular map. Only with a diffuse map; the opacity-map branches never
    // cut.
@if(EXA_ALPHA_TEST) {
    if has(DIFFUSE_MAP) {
        var cut = dif_tex.a;
        var edge = 0.5;
        if (material.flags2 & GRASS) != 0u {
            edge = 0.1;
        } else if has(SUBSURFACE) {
            cut = material.diffuse.a * dif_tex.a;
        } else if has(HAIR) && !has(SPECULAR_MAP) {
            cut = strand_alpha(dif_tex.a, material.emissive.a);
        }
        if cut < edge {
            discard;
        }
    }
}
    var alpha = material_alpha() * dif_tex.a;
    var opacity = 1.0;
    if has(OPACITY_MAP) {
        opacity = textureSampleBias(opacity_map, opacity_sampler, uv, material.texture_bias).a;
        // The lit programs read the opacity map, squared, only without a
        // diffuse map (`Mat.TexOpc` in the `Mat.TexDif` else branch): with
        // both (one image, the shared colour slot) the alpha is the diffuse
        // map's, MatDif.a·a.
        if !has(DIFFUSE_MAP) {
            alpha = material_alpha() * opacity * opacity;
        }
    }

    // Unlit: emissive only. An emissive map's glow uses its alpha unless the
    // fall-off sets the alpha; a bare opacity map scales it. The original
    // never combines the two maps on an unlit surface.
    if !has(LIT) {
        var e = material.emissive.rgb;
        var a = material.emissive.a;
        if has(EMISSIVE_MAP) {
            var em = textureSampleBias(emissive_map, emissive_sampler, uv, material.texture_bias);
            if has(GREY_EMISSIVE) {
                em = vec4(em.rrr, em.a);
            }
            e *= em.rgb;
            if has(OPACITY_FALLOFF) {
                // The opacity fall-off with the view angle: a salve's glow is
                // strong where it faces the eye and fades toward its outline.
                let f = material.opacity_falloff;
                a += exp2((f.x - abs(dot(v, ns))) * f.y) * f.z;
            } else {
                a *= em.a;
            }
        } else if has(OPACITY_MAP) {
            // The fog fades a bare opacity map's surface out: its alpha
            // × (1 − b).
            a *= textureSampleBias(opacity_map, opacity_sampler, uv, material.texture_bias).a
                * (1.0 - fog_amount(p));
        }
        out.color = blended(e, a);
        return out;
    }

    // Skin: the light scattered under it reads a blurred normal.
    let skin = has(SUBSURFACE);
    let human = skin && (material.flags2 & HUMAN_SKIN) != 0u;
    let hair = has(HAIR);
    let fibres = hair && (material.flags2 & PIGMENT_HAIR) != 0u;
    let blur = material.subsurface.w;
    let geom = ns;
    // The grass program builds its normal itself and never flips it on a
    // back face, two-sided or not.
    let grass = (material.flags2 & GRASS) != 0u;
    // The translucent program builds its normal itself too (below).
    let translucent = (material.flags2 & TRANSLUCENT) != 0u;
    let fast = grass || (material.flags2 & FAST_LIGHT) != 0u;
    let back_face = has(TWO_SIDED) && !is_front && !grass && !translucent;
    var n = geom;
    var sn = geom;
@if(VERTEX_TANGENTS) {
    if has(NORMAL_MAP) && !hair {
        let t = normalize(in.world_tangent.xyz - geom * dot(in.world_tangent.xyz, geom));
        let b = cross(geom, t) * in.world_tangent.w;
        // The original's bitangent runs along −v of the stored UVs, as
        // Bevy's (its MikkTSpace sign is flipped), so green maps as stored.
        // On the human torso the two sides of the relief meet at u=.5.
        // Ease the opposing horizontal slopes through zero at the centre
        // of the sternum and abdomen. Keep the vertical detail and albedo.
        let midline = select(0.0, (1.0 - smoothstep(0.0, 0.008, abs(uv.x - 0.5)))
            * smoothstep(0.445, 0.465, uv.y) * (1.0 - smoothstep(0.61, 0.635, uv.y)), human);
        let slope = vec2(1.0 - midline, 1.0);
        let xy = (textureSample(normal_map, normal_sampler, uv).rg * 2.0 - 1.0) * slope;
        let z = sqrt(max(1.0 - dot(xy, xy), 0.0));
        // A two-sided back face flips only the map's z, not the tangent
        // frame, as the original's normal include does.
        n = normalize(t * xy.x + b * xy.y + geom * select(z, -z, back_face));
        if skin {
            let bxy = (textureSampleLevel(normal_map, normal_sampler, uv, blur).rg * 2.0 - 1.0) * slope;
            let bz = sqrt(max(1.0 - dot(bxy, bxy), 0.0));
            sn = normalize(t * bxy.x + b * bxy.y + geom * select(bz, -bz, back_face));
        } else {
            sn = n;
        }
    } else if back_face {
        n = -geom;
        sn = n;
    }
}
@else {
    if back_face {
        n = -geom;
        sn = n;
    }
}
    // The hair program builds its own frame: the tangent and bitangent from
    // the unflipped vertex normal, the vertex normal flipped on every back
    // face. Restore a unit strand frame even for compressed normals
    // outside the unit disc or an interpolated tangent sign near zero.
    var strand_t = vec3(1.0, 0.0, 0.0);
    var strand_b = vec3(0.0, 1.0, 0.0);
@if(VERTEX_TANGENTS) {
    if hair {
        let wt = in.world_tangent;
        let t0 = strand_tangent(geom, wt.xyz);
        let handedness = select(-1.0, 1.0, wt.w >= 0.0);
        let b0 = cross(geom, t0) * handedness;
        let s_nrm = select(-geom, geom, is_front);
        var xyz = vec3(0.0, 0.0, 1.0);
        if has(NORMAL_MAP) {
            let xy = textureSample(normal_map, normal_sampler, uv).rg * 2.0 - 1.0;
            xyz = vec3(xy, sqrt(1.0 - min(dot(xy, xy), 1.0)));
        }
        n = normalize(t0 * xyz.x + b0 * xyz.y + s_nrm * xyz.z);
        sn = n;
        strand_t = strand_tangent(n, t0);
        strand_b = cross(n, strand_t) * handedness;
    }
}
@else {
    if hair {
        // [guess] A mesh without tangents (the program reads them): the
        // flipped vertex normal, strands across the world's up axis.
        n = select(-geom, geom, is_front);
        sn = n;
        let up = select(vec3(0.0, 1.0, 0.0), vec3(1.0, 0.0, 0.0), abs(n.y) > 0.99);
        strand_t = normalize(cross(up, n));
        strand_b = cross(n, strand_t);
    }
}
    // The grass program's normal: with its normal map, the map's xy along
    // the vertex tangent as it comes (not made perpendicular) and
    // cross(normal, tangent)·w, z = √(1 − min(x² + y², 1)) along the vertex
    // normal, normalised; without, the vertex normal.
@if(VERTEX_TANGENTS) {
    if grass && has(NORMAL_MAP) {
        let wt = in.world_tangent;
        let gy = cross(in.world_normal, wt.xyz) * wt.w;
        let xy = textureSample(normal_map, normal_sampler, uv).rg * 2.0 - 1.0;
        let z = sqrt(1.0 - min(dot(xy, xy), 1.0));
        n = normalize(wt.xyz * xy.x + gy * xy.y + in.world_normal * z);
        sn = n;
    }
}
    // The translucent program's normal: with its normal map, the map's xy
    // along the vertex tangent as it comes and cross(normal, tangent)·w,
    // z = √(1 − min(x² + y², 1)) along the vertex normal, the whole map
    // normal negated on a two-sided back face, normalised; without, the
    // vertex normal, never flipped.
    if translucent {
        n = geom;
@if(VERTEX_TANGENTS) {
        if has(NORMAL_MAP) {
            let wt = in.world_tangent;
            let ty = cross(in.world_normal, wt.xyz) * wt.w;
            let xy = textureSample(normal_map, normal_sampler, uv).rg * 2.0 - 1.0;
            var m = vec3(xy, sqrt(1.0 - min(dot(xy, xy), 1.0)));
            if has(TWO_SIDED) && !is_front {
                m = -m;
            }
            n = normalize(wt.xyz * m.x + ty * m.y + in.world_normal * m.z);
        }
}
        sn = n;
    }
    let shadow_normal = select(geom, -geom, back_face);
    var s: Surface;
    s.n = n;
    s.v = v;
    s.ndv = abs(dot(v, n));
    var dif_col = material.diffuse.rgb * dif_tex.rgb;
    // The colour the light scattered under the skin takes: the diffuse map
    // blurred.
    var scatter_col = material.diffuse.rgb;
    if skin && has(DIFFUSE_MAP) {
        let blurred = textureSampleLevel(diffuse_map, diffuse_sampler, uv, SCATTER_COLOUR_LOD);
        var scattered = select(blurred.rgb, blurred.rrr, has(GREY_DIFFUSE));
        if human {
            // A second diffusion radius for the longer travel of red light.
            // Limit the broad term to reduce colour bleeding across UV islands.
            let wide = textureSampleLevel(diffuse_map, diffuse_sampler, uv, SCATTER_COLOUR_LOD + 1.0).rgb;
            scattered = mix(scattered, wide, vec3(0.45, 0.14, 0.04));
        }
        scatter_col *= scattered;
    }
    // A map tinted in sRGB space (a character's skin, which the original
    // bakes from undecoded texels and reads back as sRGB): decode the
    // product.
    if has(TINT_AS_SRGB) {
        dif_col = srgb_to_linear(dif_col);
        scatter_col = srgb_to_linear(scatter_col);
    }
    var cavity = 1.0;
    s.rough = 1.0 - material.specular.w;
    s.f0 = material.specular.rgb;
    s.legacy = !has(PACKED_SPECULAR);
    if has(SPECULAR_MAP) {
        let bias = select(material.texture_bias, 0.0, has(PACKED_SPECULAR));
        var rgm = textureSampleBias(specular_map, specular_sampler, uv, bias);
        if has(GREY_SPECULAR) {
            rgm = vec4(rgm.rrr, rgm.a);
        }
        if has(PACKED_SPECULAR) {
            let metal = rgm.b;
            if has(DIFFUSE_MAP) {
                s.f0 = mix(vec3(0.04), dif_tex.rgb * material.specular.rgb, metal);
            } else {
                // Without a diffuse map the original mixes the other way:
                // the specular colour scaled by the metal amount, toward
                // 0.04.
                s.f0 = mix(material.diffuse.rgb * material.specular.rgb, vec3(0.04), metal);
            }
            dif_col *= 1.0 - metal;
            scatter_col *= 1.0 - metal;
            s.rough = 1.0 - material.specular.w * rgm.g;
            cavity = rgm.r;
        } else {
            s.f0 = material.specular.rgb * rgm.rgb;
        }
    }
    if has(GLOSS_MAP) && !has(SPECULAR_MAP) {
        s.rough = 1.0 - material.specular.w * textureSample(gloss_map, gloss_sampler, uv).r;
    }
    if (material.flags2 & WOVEN) != 0u {
        // Keep the source folds, seams and button relief. Replace the dye
        // and fade the diagonal twill as a thread falls below a pixel.
        let phase = dot(uv, vec2(256.0, -128.0));
        let detail = 1.0 - smoothstep(0.15, 0.5, fwidth(phase));
        let weave = 1.0 + detail * 0.065 * cos(6.2831853 * phase);
        let grain = dot(dif_tex.rgb, vec3(0.2126, 0.7152, 0.0722));
        dif_col = material.diffuse.rgb * (0.32 + min(sqrt(max(grain, 0.0)) * 1.9, 0.95)) * weave;
        s.rough = max(0.73, s.rough);
        s.f0 = vec3(0.035);
    }
    // The grass program's roughness comes from the diffuse map's colour:
    // a = clamp(1 − 3·(g − 0.8·r), 0.01, 0.99), roughness a² (its `Gloss`),
    // with the constant Fresnel 0.04 of its light loop and reflection.
    if grass {
        let a = clamp(1.0 - (dif_tex.g - dif_tex.r * 0.8) * 3.0, 0.01, 0.99);
        s.rough = a * a;
        s.f0 = vec3(0.04);
        s.legacy = false;
    }
    // The hair program's diffuse colour (`difCol`), which only its blood
    // applies: MatDif·map·(1 − metal) with a specular map, the map's colour
    // alone with a diffuse map (no MatDif), else MatDif.
    var hair_dif = material.diffuse.rgb;
    if has(SPECULAR_MAP) {
        hair_dif = dif_col;
    } else if has(DIFFUSE_MAP) {
        hair_dif = dif_tex.rgb;
    }
    var blood_mul = vec3(1.0);
    // Blood: wounds lower the mesh's vertex alpha (1 clean); where it falls
    // below the tiling speckle (the dirt map, read at UV×2, at UV×1 for
    // hair) the amount da = clamp((a − α)/a·k, 0, 1) darkens the diffuse
    // colour toward dark red and wets the surface. Meshes without a colour
    // stream have never been wounded.
@if(VERTEX_COLORS) {
    if has(BLOOD) || has(BLOOD_SKIN) || has(BLOOD_HAIR) {
        let hair = has(BLOOD_HAIR);
        let a = textureSample(dirt_map, dirt_sampler, uv * select(2.0, 1.0, hair)).r;
        var va = in.color.a;
        var gain = 1.0;
        if has(BLOOD_SKIN) {
            va = max(va, SKIN_ALPHA_FLOOR);
        } else if !hair {
            gain = CLOTH_BLOOD_GAIN;
        }
        let da = clamp((a - va) / max(a, 1e-5) * gain, 0.0, 1.0);
        let dark = 1.0 - 0.3 * da;
        var bld: vec3<f32>;
        if has(BLOOD_SKIN) {
            s.rough = max(s.rough - da * (0.1 + 0.6 * a), 0.1);
            bld = BLOOD_TINT * (1.0 - da * da * 0.5) * dark;
        } else if hair {
            s.rough = mix(s.rough, WET_ROUGHNESS, da * da * (0.7 * a + 0.3));
            bld = HAIR_BLOOD_TINT * dark;
        } else {
            s.rough = mix(s.rough, WET_ROUGHNESS, da * da * (0.5 * a + 0.5));
            bld = BLOOD_TINT * dark;
        }
        bld = clamp(bld + vec3(1.0 - da), vec3(0.0), vec3(1.0));
        blood_mul = bld;
        // Both the plain and the scattered share of the skin.
        dif_col *= bld;
        scatter_col *= bld;
    }
    // Dirt: the mesh's vertex alpha (1 clean) shows the record's dirt map,
    // as the original's PBR program's modes 1 and 2 do.
    if (material.flags2 & DIRT_GRIME) != 0u {
        var tex = textureSampleBias(dirt_map, dirt_sampler, uv, material.texture_bias).rgb;
        if (material.flags2 & GREY_DIRT) != 0u {
            tex = tex.rrr;
        }
        let d = mix(tex, vec3(0.5), min(in.color.a * material.dirt.w, 1.0));
        s.rough = 1.0 - (1.0 - s.rough) * (1.0 - abs(0.5 - d.g) * 2.0);
        dif_col *= d * 2.0;
    } else if (material.flags2 & DIRT_WORN) != 0u {
        let va = in.color.a;
        // `DrtUVs`: the diffuse map's aspect, (w/h, 1) or (1, h/w).
        let size = vec2<f32>(textureDimensions(diffuse_map));
        let f = size.x / size.y;
        let scale = select(vec2(1.0, 1.0 / f), vec2(f, 1.0), f >= 1.0);
        var tex = textureSampleBias(dirt_map, dirt_sampler, uv * scale, material.texture_bias).rgb;
        if (material.flags2 & GREY_DIRT) != 0u {
            tex = tex.rrr;
        }
        let w = clamp(va * (abs(0.4 - tex.r) * 3.0), 0.0, 1.0);
        s.rough = 1.0 - (1.0 - s.rough) * w;
        s.f0 = mix(vec3(0.04), s.f0, w);
        dif_col = mix(tex * va * 0.75, dif_col, va) * va;
    }
}
    s.rough = clamp(s.rough, 0.02, 1.0);
    if hair {
        // Broaden sub-pixel highlights as the strand direction changes
        // across a pixel. Both lobes keep their own shift and tint.
        let spread = fwidth(strand_b);
        let variance = min(0.055, dot(spread, spread) * 0.08);
        s.rough = min(1.0, sqrt(s.rough * s.rough + variance));
    }
    // The skin program sets the fragment's alpha to the material opacity at
    // the end, ignoring the diffuse map's alpha.
    if skin {
        alpha = material_alpha();
    }
    // The hair program's alpha: 1 with a specular map, (a − 1 + MatEmi.a)/
    // MatEmi.a of the diffuse map's alpha, MatDif.a × the opacity map (not
    // squared), else MatDif.a; then × MatDif.a once more.
    if hair {
        if has(SPECULAR_MAP) {
            alpha = 1.0;
        } else if has(DIFFUSE_MAP) {
            alpha = strand_alpha(dif_tex.a, material.emissive.a);
        } else if has(OPACITY_MAP) {
            alpha = material_alpha() * opacity;
        } else {
            alpha = material_alpha();
        }
        alpha *= material_alpha();
    }
    var pigment = material.subsurface;
    var fibre_albedo = material.diffuse.rgb;
    var fibre_detail = 1.0;
    if fibres {
        // The card's greyscale detail varies across locks, with mip filtering
        // at distance. Keep coverage independent of absorption and roughness.
        let grain = clamp(dot(dif_tex.rgb, vec3(0.2126, 0.7152, 0.0722)) * 3.5, 0.0, 1.0);
        fibre_detail = 0.54 + 0.62 * grain;
        pigment = vec4(pigment.rgb * (1.17 - 0.29 * grain), pigment.a);
        fibre_albedo = mix(exp(-pigment.rgb * 3.65), vec3(1.0), pigment.a) * 0.24 * fibre_detail;
        s.rough = clamp(s.rough * (1.08 - 0.16 * grain), 0.21, 0.9);
    }
    var rim = vec3(0.0);
    if hair {
        rim = hair_rim_colour(material.diffuse.rgb);
    }

    var diffuse = vec3(0.0);
    var scatter = vec3(0.0);
    var specular = vec3(0.0);
    let self_shadowed = displaced && has(DISPLACEMENT_SHADOWS);
    let h0 = dsp_val + material.displacement.w + 0.5;
    let receiver = (mesh[in.instance_index].flags & MESH_FLAGS_SHADOW_RECEIVER_BIT) != 0u;

    let disc = taps(in.position.xy, has(SPLIT_TAPS));
    // The programs on the fast light loop (`lightsfst`) and the vertex
    // normal its shadow bias reads: as it comes in the grass and translucent
    // programs, normalised in the PBR one.
    let fast_loop = fast || translucent;
    let fast_normal = select(geom, in.world_normal, grass || translucent);
    // The fast loop's sun taps stand unturned.
    var sun_taps = disc;
    if fast_loop {
        sun_taps = fast_taps(disc);
    }
    let tag = mesh[in.instance_index].tag;
    // Point lights in this fragment's cluster.
    let view_z = view_depth(in.world_position);
    let cluster = clustering::view_fragment_cluster_index(in.position.xy, view_z, ortho);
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
        let l = to / max(d, 1e-4);
        var shadow: f32;
        if fast_loop {
            // The fast loop's bias term: 1 − N·L, on the vertex normal with
            // a normal map, signed in the translucent program without one.
            var ndl = dot(n, l);
            if has(NORMAL_MAP) {
                ndl = max(dot(fast_normal, l), 0.0);
            } else if !translucent {
                ndl = max(ndl, 0.0);
            }
            shadow = light_shadow_fast(id, p, 1.0 - ndl, disc, tag, receiver);
        } else {
            // Pore and strand normals should not displace a shadow receiver.
            let bias_n = select(n, shadow_normal, human || hair);
            shadow = light_shadow(id, p, bias_n, disc, tag, receiver);
        }
        if self_shadowed {
            shadow *= displacement_shadow(uv, l, ax, ay, shadow_normal, h0);
        }
        let colour = (*lt).color_inverse_square_range.rgb * atn * shadow;
        if fibres {
            let lit = fibre_light(n, v, strand_b, l, colour, s.rough, pigment, fibre_albedo);
            diffuse += lit.diffuse;
            specular += lit.specular;
            continue;
        }
        if hair {
            let lit = light_hair(n, v, strand_t, strand_b, l, colour, s.rough, s.ndv, material.diffuse.rgb, material.specular.rgb, rim);
            diffuse += lit.diffuse;
            specular += lit.specular;
            continue;
        }
        if skin {
            let incoming = (*lt).color_inverse_square_range.rgb * atn;
            let lit = light_skin(s, sn, blur, l, incoming);
            var visibility = vec3(shadow);
            if human && receiver && !self_shadowed && dot(sn, l) > -0.6 &&
                abs(view_z) < 5.0 && has_cached_shadow(id) {
                visibility = skin_irradiance(id, p, shadow_normal, l, disc, tag, shadow, abs(view_z));
            }
            diffuse += lit.diffuse * shadow;
            scatter += lit.scatter * visibility;
            specular += lit.specular * shadow;
            continue;
        }
        if translucent {
            let lit = light_translucent(s, l, colour);
            diffuse += lit.diffuse;
            specular += lit.specular;
            continue;
        }
        if fast {
            let lit = light_fast(s, l, colour);
            diffuse += lit.diffuse;
            specular += lit.specular;
            continue;
        }
        let lit = light(s, l, colour);
        diffuse += lit.diffuse;
        specular += lit.specular;
    }
    // The sun.
    for (var i = 0u; i < view_bindings::lights.n_directional_lights; i++) {
        let sun = &view_bindings::lights.directional_lights[i];
        var shadow = 1.0;
        if receiver && ((*sun).flags & mesh_view_types::DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u {
            shadow = sun_shadow(i, in.world_position, in.world_normal, view_z, in.position.xy, sun_taps);
        }
        if self_shadowed {
            shadow *= displacement_shadow(uv, (*sun).direction_to_light, ax, ay, shadow_normal, h0);
        }
        let colour = (*sun).color.rgb / SUN_LUX * shadow;
        if fibres {
            let lit = fibre_light(n, v, strand_b, (*sun).direction_to_light, colour, s.rough, pigment, fibre_albedo);
            diffuse += lit.diffuse;
            specular += lit.specular;
            continue;
        }
        if hair {
            let lit = light_hair(n, v, strand_t, strand_b, (*sun).direction_to_light, colour, s.rough, s.ndv, material.diffuse.rgb, material.specular.rgb, rim);
            diffuse += lit.diffuse;
            specular += lit.specular;
            continue;
        }
        if skin {
            let lit = light_skin(s, sn, blur, (*sun).direction_to_light, colour);
            diffuse += lit.diffuse;
            scatter += lit.scatter;
            specular += lit.specular;
            continue;
        }
        if translucent {
            let lit = light_translucent(s, (*sun).direction_to_light, colour);
            diffuse += lit.diffuse;
            specular += lit.specular;
            continue;
        }
        if fast {
            let lit = light_fast(s, (*sun).direction_to_light, colour);
            diffuse += lit.diffuse;
            specular += lit.specular;
            continue;
        }
        let lit = light(s, (*sun).direction_to_light, colour);
        diffuse += lit.diffuse;
        specular += lit.specular;
    }

    // Ambient: the environment cube's blurred colour around the normal ×
    // the level's ambient × 16; reflections sample it by gloss.
    let level = view_bindings::lights.ambient_color.rgb;
    var ambient = level * ENVIRONMENT_FALLBACK;
    var mirrored = vec3(ENVIRONMENT_FALLBACK);
    let r = reflect(-v, n);
    let k = (s.rough + 1.0) * (s.rough + 1.0) / 8.0;
    let gv = s.ndv / (s.ndv * (1.0 - k) + k);
    var reflected: vec3<f32>;
    // The GI's light before the outdoor cube factor (the original's `vgi`
    // outdoors), `Ambient.w` (8, 3 under an open sky), and the hair
    // reflection's share: the ambient and one half except under a sky.
    var gi_light = vec3(0.0);
    let ambient_w = select(REFLECTION_STRENGTH, AMBIENT_W_OUTDOOR, has(OUTDOOR));
    var hair_share = 0.5;
    if has(GI) {
        // Voxel GI: the light of the resident block the object's bounds
        // centre falls in (the original's per-object `VXGIPos`, from the
        // mesh tag's cell; no block reads black), lifted where faint, × the level ambient × 15 × openness
        // (outdoors with its own lift, then × the environment cube at mip 7
        // × `Ambient.w`·5); reflections take the cube × the light before
        // that factor.
        let world_from_local = mesh[in.instance_index].world_from_local;
        let o = vec3(world_from_local[0].w, world_from_local[1].w, world_from_local[2].w);
        let slot = gi_slot_tagged(material.gi_grid, material.gi_cells, o, tag);
        let g = gi_block_sample(slot, p, n, disc);
        if has(DEBUG_GI) && !has(DEBUG_SPLIT) {
            out.color = vec4(g.rgb * 10.0, 1.0);
            return out;
        }
        if has(OUTDOOR) {
            let cube = textureSampleLevel(environment_map, environment_sampler, n, 7.0).rgb;
            let sky = gi_ambient_outdoor(g, level, cube);
            ambient = sky.ambient;
            gi_light = sky.light;
            hair_share = 0.25;
        } else {
            ambient = gi_ambient(g, level);
            gi_light = ambient;
        }
        if has(ENVIRONMENT) {
            mirrored = textureSampleLevel(environment_map, environment_sampler, r, max(s.rough - 0.05, 0.0) * 8.0).rgb;
            reflected = mirrored * (gi_light * ambient_w * 2.0);
            // Local reflection: toward the low field's read on glossy
            // surfaces seen edge on, min(2·gloss, 1)²·(1 − N·V).
            if (material.flags2 & LOCAL_REFLECTION) != 0u {
                let local = local_reflection(n, p, in.position.xy);
                if (material.flags2 & DEBUG_LOCAL_REFLECTION) != 0u {
                    out.color = vec4(local * 4.0, 1.0);
                    return out;
                }
                let a = min((1.0 - s.rough) * 2.0, 1.0);
                reflected = mix(reflected, local, a * a * (1.0 - s.ndv));
            }
            reflected *= gv;
        } else {
            // Without a reflection layer (`Mat.TexRef`) the specular GI is a
            // quarter of the ambient, not a cube sample.
            reflected = ambient * 0.25 * gv;
        }
    } else {
        // Without voxel GI the cube lights and reflects every surface, with
        // or without a reflection layer of its own.
        ambient = textureSampleLevel(environment_map, environment_sampler, n, 5.0).rgb * level;
        mirrored = textureSampleLevel(environment_map, environment_sampler, r, max(s.rough - 0.1, 0.0) * 8.0).rgb;
        reflected = (mirrored + mirrored * mirrored) * level / AMBIENT_SCALE * ambient_w * gv;
        gi_light = ambient;
    }
    // The debug split (`EXA_GI_DEBUG=direct|ambient`).
    if has(DEBUG_SPLIT) {
        if has(DEBUG_GI) {
            diffuse = vec3(0.0);
            scatter = vec3(0.0);
            specular = vec3(0.0);
        } else {
            ambient = vec3(0.0);
            reflected = vec3(0.0);
        }
    }
    // The hair program: the ambient × (1.5 − 0.75·v·n) × MatDif, the map's
    // colour only under blood, the reflection about the normal bent across
    // the strands, the emissive as is.
    if hair {
        var c = diffuse + ambient * hair_ambient_weight(v, n) * fibre_albedo;
        if has(BLOOD_HAIR) {
            c *= blood_mul * hair_dif;
        }
        if !has(NO_SPECULAR) {
            var spc = specular;
            // [guess] Without a reflection layer the original's program does
            // not compile (its reflection is undeclared); Exarust draws it
            // without the reflection.
            if has(ENVIRONMENT) {
                let rd = hair_reflection_dir(v, n, strand_b);
                let m = textureSampleLevel(environment_map, environment_sampler, rd, max(s.rough - 0.05, 0.0) * 8.0).rgb;
                let weight = select((vec3(1.0) + material.specular.rgb) * hair_reflection_weight(s.ndv),
                    vec3(fibre_fresnel(s.ndv) * 0.35), fibres);
                spc += m * gi_light * ambient_w * hair_share * weight;
            }
            if has(SPECULAR_MAP) {
                spc *= cavity;
            }
            // Unresolved cuticle reflections under the diffuse sky keep
            // strongly absorbing bundles legible outside the direct glint.
            if fibres {
                spc += ambient * fibre_fresnel(s.ndv) * 0.45;
            }
            c += spc * fibre_detail;
        }
        var he = material.emissive.rgb;
        if has(EMISSIVE_MAP) {
            var em = textureSampleBias(emissive_map, emissive_sampler, uv, material.texture_bias).rgb;
            if has(GREY_EMISSIVE) {
                em = em.rrr;
            }
            he *= em;
        }
        c += he;
        c = fogged(c, p, gi_light);
        if has(FADE_TO_BLACK) {
            let a = min(length(p.xz) / FADE_RADIUS, 1.0);
            c *= 1.0 - a * (2.0 - a);
        }
        out.color = blended(c, alpha);
        return out;
    }
    // Parallax darkens the PBR program's ambient in hollows, with or without
    // the displacement shadows (`Mat.TexDsp`, independent of `Shd.DispSdw`;
    // the older program adds its ambient as it is).
    if displaced && !s.legacy && !skin {
        ambient *= min(dsp_val + 1.2, 1.0);
    }
    var colour = (diffuse + ambient) * dif_col;
    if skin {
        // The scattered share takes its own light; ambient reaches both
        // shares, so it weighs 1 in all.
        let sss = material.subsurface.rgb;
        var plain = (vec3(1.0) - sss) * dif_col;
        if !has(DIFFUSE_MAP) && !has(SPECULAR_MAP) {
            // Without a diffuse or specular map the subsurface program's
            // colour is MatDif itself, and it multiplies the lit sum by
            // MatDif once more: the plain share takes its square.
            plain *= (vec3(1.0) - sss) * material.diffuse.rgb;
        }
        colour = (diffuse + ambient) * plain + (scatter + ambient) * sss * scatter_col;
    }
    // The translucent program lifts the red of its lit colour (before the
    // specular): 0.8·r + 1.5·r².
    if translucent {
        colour.r = colour.r * 0.8 + colour.r * colour.r * 1.5;
    }
    // Refraction (in place of the dirt and blood colour): the lit colour
    // weighted by the alpha after the fall-off, the field behind it by one
    // less that (unclamped, as the original's), then opaque.
    let refract = (material.flags2 & REFRACTION) != 0u;
    if refract {
        if has(OPACITY_FALLOFF) {
            let f = material.opacity_falloff;
            alpha += exp2((f.x - s.ndv) * f.y) * f.z;
        }
        colour = colour * alpha + refraction(n, v, p, in.position.xy, dif_col) * (1.0 - alpha);
        alpha = 1.0;
    }
    if s.legacy {
        // Older program: (lights + reflection) × specular colour × a soft
        // Fresnel between 0.5 and 1.
        let spf = 0.5 + 0.5 * exp2((-5.55473 * s.ndv - 6.98316) * s.ndv);
        if !has(NO_SPECULAR) {
            colour += (specular + reflected) * s.f0 * spf;
        }
    } else if !has(NO_SPECULAR) {
        // Every program adds its specular sum only for a record with
        // `MatSpc`.
        specular += reflected * schlick(s.f0, s.ndv);
        // The grass program adds three quarters of its specular sum.
        colour += specular * cavity * select(1.0, 0.75, grass);
    }

    // The opacity fall-off, as on unlit surfaces but with the shaded normal,
    // and an emissive map's glow dimmed toward the outline by the fall-off's
    // amount, N·V²·z + 1 − z (1 without a fall-off). Only the PBR program
    // does either; the older one's lit path has neither.
    var fall = material.opacity_falloff;
    if s.legacy {
        fall = vec4(0.0);
    }
    if has(OPACITY_FALLOFF) && !s.legacy && !refract && !skin {
        alpha += exp2((fall.x - s.ndv) * fall.y) * fall.z;
    }
    var e = material.emissive.rgb;
    if has(EMISSIVE_MAP) {
        var em = textureSampleBias(emissive_map, emissive_sampler, uv, material.texture_bias).rgb;
        if has(GREY_EMISSIVE) {
            em = em.rrr;
        }
        e *= em * (s.ndv * s.ndv * fall.z + 1.0 - fall.z);
    }
    colour += e;
    // The lit programs' fog. Outdoors the original takes the voxel GI's
    // light for `amb` before the environment cube's factor, indoors its
    // ambient.
    colour = fogged(colour, p, gi_light);
    // The character screen's fade: black by FADE_RADIUS from the origin.
    if has(FADE_TO_BLACK) {
        let a = min(length(p.xz) / FADE_RADIUS, 1.0);
        colour *= 1.0 - a * (2.0 - a);
    }
    out.color = blended(colour, alpha);
    return out;
}
