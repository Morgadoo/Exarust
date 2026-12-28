// The original's hair program (`shadehar_f`): an anisotropic two-lobe
// highlight along the strands, a soft diffuse with a rim that wraps past the
// terminator, an ambient brightened toward the outline and a reflection bent
// along the strands. Plain WGSL (no imports) so the Rust tests can validate
// it; the formulas are mirrored and pinned in `hair_program.rs`. Rules:
// docs/RENDERING.md ("Hair program").

// The lobe's anisotropic distribution: 1/(π·rx·ry·d²) with
// d = cos² + sin²·((x·h/rx)² + (y·h/ry)²).
fn aniso_d2(ndh: f32, rx: f32, ry: f32, xdh: f32, ydh: f32) -> f32 {
    let cos2 = min(ndh * ndh, 1.0);
    let sin2 = 1.0 - cos2;
    let r_x = xdh / rx;
    let r_y = ydh / ry;
    let d = cos2 + sin2 * (r_x * r_x + r_y * r_y);
    return 1.0 / max(3.14159265359 * rx * ry * d * d, 1e-8);
}

// Cloth deformation and mirrored UV islands can collapse the interpolated
// tangent. Use a perpendicular direction instead of normalizing a zero.
fn strand_tangent(n: vec3<f32>, raw: vec3<f32>) -> vec3<f32> {
    let projected = raw - n * dot(n, raw);
    let axis = select(vec3(0.0, 1.0, 0.0), vec3(1.0, 0.0, 0.0), abs(n.y) > 0.95);
    return normalize(select(cross(axis, n), projected, dot(projected, projected) > 1e-8));
}

fn strand_alpha(a: f32, edge: f32) -> f32 {
    return clamp(1.0 - (1.0 - a) / max(edge, 1e-5), 0.0, 1.0);
}

// The rim colour: the diffuse colour's direction, lifted toward white.
fn hair_rim_colour(mat_dif: vec3<f32>) -> vec3<f32> {
    return mat_dif * inverseSqrt(max(dot(mat_dif, mat_dif), 1e-12)) * 0.6 + 0.4;
}

struct HairLit {
    diffuse: vec3<f32>,
    specular: vec3<f32>,
}

// Real-time approximation for textured bundles. The V axis runs along the
// strands. A single card samples many fibres, so use a mean chord instead
// of tracing individual intersections. See docs/RENDERING.md, Hair.
fn fibre_gaussian(x: f32, width: f32) -> f32 {
    let d = x / width;
    return 0.39894228 * exp(-0.5 * d * d) / width;
}

fn fibre_fresnel(cosine: f32) -> f32 {
    // Air to keratin, IOR 1.55. The cuticle reflects the illuminant.
    let x = 1.0 - clamp(cosine, 0.0, 1.0);
    return 0.04652 + 0.95348 * x*x*x*x*x;
}

fn fibre_light(n: vec3<f32>, v: vec3<f32>, axis: vec3<f32>, l: vec3<f32>,
               colour: vec3<f32>, rough: f32, pigment: vec4<f32>, albedo: vec3<f32>) -> HairLit {
    let si = clamp(dot(l, axis), -1.0, 1.0);
    let so = clamp(dot(v, axis), -1.0, 1.0);
    let ci = sqrt(max(0.0, 1.0 - si * si));
    let co = sqrt(max(0.0, 1.0 - so * so));
    let phi = clamp((dot(l, v) - si * so) / max(ci * co, 0.0001), -1.0, 1.0);
    let cos_half = sqrt(0.5 + 0.5 * phi);
    let sin_half = (si + so) * 0.5;
    let sin_diff = (si - so) * 0.5;
    let cos_diff = sqrt(max(0.0, 1.0 - sin_diff * sin_diff));
    let path = 1.6 * inverseSqrt(1.0 - sin_diff * sin_diff / (1.55 * 1.55));
    let trans = exp(-pigment.rgb * path);
    let tt_colour = mix(trans, vec3(1.0), pigment.a);
    let trt_colour = mix(trans * trans, vec3(1.0), pigment.a);
    let f = fibre_fresnel(cos_diff * cos_half);
    let ft = fibre_fresnel(cos_diff);
    let through = (1.0 - ft) * (1.0 - ft);
    let beta = clamp(0.085 + rough * rough * 0.32, 0.10, 0.36);
    let tilt = 0.04363; // 2.5 degree cuticle tilt
    let front = max(dot(n, l), 0.0);
    let back = max(-dot(n, l), 0.0);
    // R: neutral surface glint. TT: transmitted light across a bundle.
    // TRT: secondary glint, with two pigment traversals and an internal bounce.
    let r = f * fibre_gaussian(sin_half + 2.0 * tilt, beta) * 0.21 * cos_half * front;
    let tt = through * fibre_gaussian(sin_half - tilt, beta * 0.75) * exp(-4.0 * (1.0 + phi)) * back;
    let trt = through * ft * fibre_gaussian(sin_half - 4.0 * tilt, beta * 1.8) * exp(2.0 * (phi - 1.0));
    var out: HairLit;
    out.specular = colour * ci * (vec3(r) + trt_colour * trt * front * 0.32);
    // Broad return approximates light scattered between neighbouring fibres.
    out.diffuse = colour * ci * (albedo * (0.10 + 0.55 * front) + tt_colour * tt * 0.075);
    return out;
}

// One light on hair. `colour` is the light's colour times its attenuation
// and shadow (the original's `lCol·lDir.w`), `v` the direction to the eye,
// `t`/`b` the strand frame around the shaded normal `n`, `rough` the
// roughness (the original's `Gloss`), `ndv` = |v·n|.
fn light_hair(
    n: vec3<f32>, v: vec3<f32>, t: vec3<f32>, b: vec3<f32>, l: vec3<f32>, colour: vec3<f32>,
    rough: f32, ndv: f32, mat_dif: vec3<f32>, mat_spc: vec3<f32>, rim: vec3<f32>,
) -> HairLit {
    var out: HairLit;
    let ndl = max(dot(n, l), 0.0);
    let k = (rough + 1.0) * (rough + 1.0) * 0.125;
    let d = 0.25 / (ndv * (1.0 - k) + k);
    let a2 = rough * rough;
    let hv = l + v;
    let lhv = hv * inverseSqrt(max(dot(hv, hv), 1e-8));
    let hdv = max(dot(v, lhv), 0.0);
    let e = (-5.55473 * hdv - 6.98316) * hdv;
    let fs0 = 0.05 + 0.4 * exp2(e);
    let fd = 1.0 - fs0;
    let tdh = dot(lhv, t);
    let bdh = dot(lhv, b);
    let ndh = dot(n, lhv);
    let lobe = aniso_d2(ndh, 0.8, a2 * 0.4, tdh, bdh + 0.05) * 0.1;
    let tinted = aniso_d2(ndh, 0.8, a2 * 0.6, tdh, bdh - 0.05) * 0.3;
    let gh = ndl / (ndl * (1.0 - k) + k);
    let fs = fs0 * colour * (gh * d * 3.14159265359);
    out.specular = fs * lobe + fs * tinted * mat_spc;
    let fdc = fd * colour;
    var w = 1.15 - abs(dot(v, lhv));
    w = w * w * max(ndl + 0.75, 0.0);
    out.diffuse = fdc * ndl * mat_dif * 0.4 + fdc * rim * w * w;
    return out;
}

// The ambient's weight on hair: 1.5 − 0.75·(v·n), brighter toward the
// outline (the original's `1.5 + vwr·nrm·0.75`, vwr pointing at the surface).
fn hair_ambient_weight(v: vec3<f32>, n: vec3<f32>) -> f32 {
    return 1.5 - dot(v, n) * 0.75;
}

// The reflection's direction: the normal bent 70 % toward the plane across
// the strands, then mirrored about it.
fn hair_reflection_dir(v: vec3<f32>, n: vec3<f32>, b: vec3<f32>) -> vec3<f32> {
    let vwr = -v;
    let across = cross(vwr, b);
    let r = cross(across, b);
    let bent = mix(n, r, 0.7);
    let m = normalize(select(n, bent, dot(bent, bent) > 1e-8));
    return reflect(vwr, m);
}

// The reflection's Fresnel weight: 0.1 + 0.5·2^((−5.55473·ndv − 6.98316)·ndv).
fn hair_reflection_weight(ndv: f32) -> f32 {
    return 0.1 + 0.5 * exp2((-5.55473 * ndv - 6.98316) * ndv);
}
