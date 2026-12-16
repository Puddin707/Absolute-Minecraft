// 1:1 HDR-safe WGSL port of Vista (`vista` by MehVahdJukaar):
//   - `assets/vista/shaders/include/crt_effects.glsl`
//   - `assets/vista/shaders/core/camera_view.{vsh,fsh}` (`vista_camera_view`)
//   - `assets/vista/shaders/core/mirror_material.{vsh,fsh}` (`vista_mirror_material`)
//   - `assets/vista/shaders/core/projector.{vsh,fsh}` (`vista_projected_image`, `vista_projector_beam`)
//   - `assets/vista/shaders/core/static_noise.{vsh,fsh}` (`vista_noise`)
//   - `assets/vista/shaders/core/wave_gate.{vsh,fsh}`
//
// Preserves HDR headroom (docs/hdr-passes.md): never clamps world light output RGB to 1.0.

const PI: f32 = 3.14159265359;
const PHI: f32 = 1.6180339887498948;
const NOISE_SPEED: f32 = 1000.0;
const NOISE_SCALE: f32 = 10000.0;

const VHS_WOBBLE_WAVELENGTH: f32 = 1.2;
const VHS_WOBBLE_SINE_SPEED: f32 = -400.0;
const VHS_WOBBLE_SINE_THRESHOLD: f32 = 0.9;
const VHS_LINE_JITTER_AMPLITUDE: f32 = 0.016;
const VHS_FRAME_JITTER_AMPLITUDE: f32 = 0.008;
const VHS_WAVE_SPEED: f32 = 200.0;
const VHS_WAVE_SCALE: f32 = 0.15;

const MIRROR_EDGE_WEAR: f32 = 0.2;
const MIRROR_SCRATCH: f32 = 0.02;
const MIRROR_ROUGHNESS: f32 = 0.5;
const MIRROR_REFLECTIVITY: f32 = 0.9;
const MIRROR_SHADOW_BLEND: f32 = 0.2;
const MIRROR_SHADOW_COLOR: vec3<f32> = vec3<f32>(35.0 / 255.0, 44.0 / 255.0, 40.0 / 255.0);

struct VistaScreenUniform {
    proj_view: mat4x4<f32>,
    color_modulator: vec4<f32>,
    fog_color: vec4<f32>,
    // x = game_time, y = noise_intensity, z = fade_animation, w = vignette_intensity
    crt_params: vec4<f32>,
    // xy = sprite_dimensions, zw = triads_per_pixel
    sprite_triads: vec4<f32>,
    // x = smear, y = enable_energy_normalize, z = overlay_index, w = distortion
    screen_knobs: vec4<f32>,
    // xy = tiles (connected mirror/tv grid), z = mirror_fade, w = projector_intensity
    grid_params: vec4<f32>,
    // x = lens_near, y = lens_far, z = lens_focus, w = beam_strength
    projector_params: vec4<f32>,
    // x = fog_start, y = fog_end, zw = picture_scale
    fog_pic: vec4<f32>,
};

@group(0) @binding(0) var<uniform> vista_u: VistaScreenUniform;
@group(0) @binding(1) var sampler0_tex: texture_2d<f32>;
@group(0) @binding(2) var sampler1_tex: texture_2d<f32>;
@group(0) @binding(3) var sampler3_tex: texture_2d<f32>;
@group(0) @binding(4) var linear_samp: sampler;

struct VistaVertIn {
    @location(0) position: vec3<f32>,
    @location(1) color: vec4<f32>,
    @location(2) uv0: vec2<f32>,
    @location(3) light_color: vec4<f32>,
};

struct VistaVertOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) vertex_color: vec4<f32>,
    @location(1) light_color: vec4<f32>,
    @location(2) uv0: vec2<f32>,
    @location(3) vertex_dist: f32,
};

@vertex
fn vista_screen_vs(v: VistaVertIn) -> VistaVertOut {
    var out: VistaVertOut;
    out.clip_pos = vista_u.proj_view * vec4<f32>(v.position, 1.0);
    out.vertex_color = v.color;
    out.light_color = v.light_color;
    out.uv0 = v.uv0;
    out.vertex_dist = length(v.position);
    return out;
}

// === crt_effects.glsl 1:1 helpers ===

fn crt_vignette(tex_coord: vec2<f32>) -> f32 {
    let uv_local = clamp(tex_coord, vec2<f32>(0.0), vec2<f32>(1.0));
    let v = 44.0 * (uv_local.x * (1.0 - uv_local.x) * uv_local.y * (1.0 - uv_local.y));
    return 0.6 + 0.4 * v;
}

fn gold_noise(xy: vec2<f32>, seed: f32) -> f32 {
    return fract(tan(distance(xy * PHI, xy) * seed) * xy.x);
}

fn crt_noise(uv_in: vec2<f32>, time_seed_in: f32) -> vec4<f32> {
    let uv = uv_in * NOISE_SCALE;
    let ts = fract(time_seed_in * NOISE_SPEED);
    return vec4<f32>(
        gold_noise(uv, ts + 0.1),
        gold_noise(uv, ts + 0.2),
        gold_noise(uv, ts + 0.3),
        gold_noise(uv, ts + 0.4),
    );
}

fn animate_range(t: f32, start_t: f32, dur: f32) -> f32 {
    if (dur == 0.0) { return 1.0; }
    return clamp((t - start_t) / dur, 0.0, 1.0);
}

fn crt_turn_on(in_color: vec4<f32>, frag_px: vec2<f32>, res_px: vec2<f32>, t_in: f32) -> vec4<f32> {
    let t = 1.0 - t_in;
    let uv = ((floor(frag_px) + 0.5) / max(res_px, vec2<f32>(1.0))) - 0.5;
    let r_y = mix(0.25, 0.0035, animate_range(t, 0.1, 0.4));
    let r_x = mix(0.25, 0.0, animate_range(t, 0.38, 0.62));
    let r_in = max(vec2<f32>(r_x, r_y), vec2<f32>(1e-4));
    let r_out = r_in * 10.0;
    let d = length(uv / r_out);
    let inside = select(0.0, 1.0, length(uv / r_in) < 1.0);
    let ellipse = max(inside, smoothstep(1.0, r_in.x / r_out.x, d));
    var glow = vec4<f32>(vec3<f32>(ellipse), ellipse);
    let dot_t = animate_range(t, 0.49, 0.51);
    if (dot_t > 0.0) {
        let radius = 0.13 * sin(dot_t * PI);
        let dot_v = smoothstep(radius, 0.0, length(uv));
        glow = vec4<f32>(glow.rgb + vec3<f32>(dot_v), max(glow.a, dot_v));
    }
    let fade = animate_range(t, 0.0, 0.20);
    return mix(in_color, glow, fade);
}

fn vhs_rand(co: vec2<f32>) -> f32 {
    return fract(sin(dot(co, vec2<f32>(12.9898, 78.233))) * 43758.5453);
}

fn vhs_wave(local_uv: vec2<f32>, time: f32) -> f32 {
    let y = local_uv.y * VHS_WAVE_SCALE;
    let t = fract(time * VHS_WAVE_SPEED);
    var beat = 0.0;
    beat += 0.4 * sin(2.0 * PI * t + 10.0 * y);
    beat += 0.2 * sin(6.0 * PI * t + 70.0 * y);
    beat += 0.1 * sin(8.0 * PI * t + 133.0 * y);
    beat += 0.05 * sin(10.0 * PI * t + 98.0 * y);
    return beat * 0.5 + 0.5;
}

fn beam_falloff(d: f32) -> f32 {
    let exp_like = exp2(-d * d * 2.5 - 0.3);
    let soft_tail = 0.05 / (d * d * d * 0.45 + 0.055);
    return mix(exp_like, soft_tail, 0.65) * 0.99;
}

fn fast_gamma(x: vec3<f32>) -> vec3<f32> {
    return x * (1.0 + 0.18 * (1.0 - x));
}

fn linear_fog_rgb(color: vec4<f32>, dist: f32) -> vec4<f32> {
    let f = smoothstep(vista_u.fog_pic.x, max(vista_u.fog_pic.y, vista_u.fog_pic.x + 1.0), dist);
    return vec4<f32>(mix(color.rgb, vista_u.fog_color.rgb, f * vista_u.fog_color.a), color.a);
}

// === camera_view.fsh (CRT phosphor triads + VHS pause + static + turn-on) ===

@fragment
fn vista_camera_view_fs(in: VistaVertOut) -> @location(0) vec4<f32> {
    let game_time = vista_u.crt_params.x;
    let noise_intensity = vista_u.crt_params.y;
    let fade_anim = vista_u.crt_params.z;
    let vig_intensity = vista_u.crt_params.w;
    let sprite_dim = max(vista_u.sprite_triads.xy, vec2<f32>(1e-4));
    let frame_origin = floor(in.uv0 / sprite_dim) * sprite_dim;
    var local_uv = (in.uv0 - frame_origin) / sprite_dim;

    var pause_add = 0.0;
    if (vista_u.screen_knobs.z > 0.5 && vista_u.screen_knobs.z < 1.5) {
        let phase = game_time * 2.0 * PI * VHS_WOBBLE_SINE_SPEED;
        let gate = step(VHS_WOBBLE_SINE_THRESHOLD, sin(local_uv.y * 2.0 * PI / VHS_WOBBLE_WAVELENGTH + phase));
        let line_n = vhs_rand(vec2<f32>(game_time * 100.0, floor(local_uv.y * 64.0)));
        let frame_n = vhs_rand(vec2<f32>(game_time * 100.0, 0.0));
        local_uv.x = clamp(local_uv.x + gate * (line_n - 0.5) * VHS_LINE_JITTER_AMPLITUDE, 0.0, 1.0);
        local_uv.y = clamp(local_uv.y + (frame_n - 0.5) * VHS_FRAME_JITTER_AMPLITUDE, 0.0, 1.0);
        pause_add = 0.02 * gate;
    }

    let sample_uv = frame_origin + local_uv * sprite_dim;
    var rgb = vec3<f32>(0.0);
    if (noise_intensity < 1.0) {
        let base_s = fast_gamma(textureSample(sampler0_tex, linear_samp, sample_uv).rgb) * 1.08;
        let ovl = textureSample(sampler1_tex, linear_samp, local_uv);
        rgb = base_s + ovl.rgb * ovl.a + vec3<f32>(pause_add);
    }

    var color = vec4<f32>(rgb, 1.0) * in.vertex_color;
    if (noise_intensity > 0.0) {
        let n = crt_noise(in.uv0, game_time);
        color = vec4<f32>(mix(color.rgb, n.rgb, noise_intensity), color.a);
    }
    let ac_beat = vhs_wave(local_uv, game_time);
    color = vec4<f32>(color.rgb + vec3<f32>((ac_beat - 0.5) * (0.03 + noise_intensity * 0.4)), color.a);

    let vignette = mix(1.0, crt_vignette(local_uv), clamp(vig_intensity, 0.0, 1.0));
    color = vec4<f32>(color.rgb * vignette, color.a);
    if (fade_anim != 0.0) {
        color = crt_turn_on(color, local_uv * 96.0, vec2<f32>(96.0), fade_anim);
    }
    // Preserve HDR headroom (docs/hdr-passes.md): never clamp RGB to 1.0.
    color = vec4<f32>(max((color * in.light_color).rgb, vec3<f32>(0.0)), color.a);
    return linear_fog_rgb(color, in.vertex_dist);
}

// === mirror_material.fsh ===

fn mirror_hash(p_in: vec2<f32>) -> f32 {
    var p = fract(p_in * vec2<f32>(123.34, 345.45));
    p += vec2<f32>(dot(p, p + vec2<f32>(34.345)));
    return fract(p.x * p.y);
}

fn mirror_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = mirror_hash(i);
    let b = mirror_hash(i + vec2<f32>(1.0, 0.0));
    let c = mirror_hash(i + vec2<f32>(0.0, 1.0));
    let d = mirror_hash(i + vec2<f32>(1.0, 1.0));
    return mix(a, b, u.x) + (c - a) * u.y * (1.0 - u.x) + (d - b) * u.x * u.y;
}

fn mirror_fbm(p_in: vec2<f32>) -> f32 {
    var p = p_in;
    var v = 0.0;
    var a = 0.5;
    for (var i = 0; i < 4; i++) {
        v += a * mirror_noise(p);
        p *= 2.0;
        a *= 0.5;
    }
    return v;
}

@fragment
fn vista_mirror_material_fs(in: VistaVertOut) -> @location(0) vec4<f32> {
    let uv = in.uv0;
    let tiles = max(vista_u.grid_params.xy, vec2<f32>(1.0));
    let fade = vista_u.grid_params.z;
    let distortion = vista_u.screen_knobs.w;
    let p = uv * tiles;
    let warp = vec2<f32>(mirror_fbm(p * 3.0), mirror_fbm(p * 3.0 + vec2<f32>(17.3)));
    let duv = uv + (warp - vec2<f32>(0.5)) * distortion * 0.05;

    var refl = vec3<f32>(0.0);
    for (var i = 0; i < 5; i++) {
        let a = f32(i) / 5.0 * 6.2831853;
        let off = vec2<f32>(cos(a), sin(a)) * MIRROR_ROUGHNESS * 0.002;
        refl += textureSample(sampler0_tex, linear_samp, duv + off).rgb;
    }
    refl *= 0.2;

    let tiled_uv = fract((1.0 + uv * (16.0 * tiles - 2.0)) / 16.0);
    let base = (textureSample(sampler1_tex, linear_samp, tiled_uv) * in.vertex_color).rgb;
    let d = abs(uv - vec2<f32>(0.5)) * 2.0;
    let edge = smoothstep(1.0 - MIRROR_EDGE_WEAR, 1.0, max(d.x, d.y));
    let scratch = smoothstep(0.52, 0.5, abs(sin(p.y * 312.0 + mirror_fbm(p * 200.0) * 3.0))) * MIRROR_SCRATCH;
    let refl_k = MIRROR_REFLECTIVITY * (1.0 - edge * MIRROR_EDGE_WEAR) * (1.0 - scratch * 0.6) * fade;
    var color = mix(mix(base, refl, refl_k), base, edge * MIRROR_EDGE_WEAR);
    var out_c = vec4<f32>(color, 1.0) * in.light_color * vista_u.color_modulator;
    let ovl = textureSample(sampler3_tex, linear_samp, tiled_uv);
    out_c = vec4<f32>(mix(out_c.rgb, ovl.rgb, ovl.a), out_c.a);

    let surf_px = 16.0 * tiles - 2.0;
    if (floor(uv.y * surf_px.y) > surf_px.y - 2.0 || floor(uv.x * surf_px.x) > surf_px.x - 2.0) {
        out_c = vec4<f32>(mix(out_c.rgb, MIRROR_SHADOW_COLOR, MIRROR_SHADOW_BLEND), out_c.a);
    }
    out_c = vec4<f32>(max(out_c.rgb, vec3<f32>(0.0)), out_c.a);
    return linear_fog_rgb(out_c, in.vertex_dist);
}

// === projector.fsh (defocused film projection + volumetric beam) ===

@fragment
fn vista_projector_fs(in: VistaVertOut) -> @location(0) vec4<f32> {
    let dist_from_lens = max(in.vertex_dist, 0.05);
    let lens_far = max(vista_u.projector_params.y, 1.0);
    let lens_focus = vista_u.projector_params.z;
    let intensity = vista_u.grid_params.w;
    let defocus = clamp(abs(dist_from_lens - lens_focus) / (1.5 + lens_focus * 3.05), 0.0, 1.0);
    let frame = floor(vista_u.crt_params.x * 1200.0 * 24.0);
    let wobble = (fract(sin(frame * 127.1) * 43758.5453) - 0.5) * 0.0015;
    let uv = clamp(in.uv0 + vec2<f32>(0.0, wobble), vec2<f32>(0.001), vec2<f32>(0.999));

    var col = textureSample(sampler0_tex, linear_samp, uv).rgb;
    let radius = 0.0015 + defocus * 0.02;
    for (var i = 0; i < 8; i++) {
        let a = 6.2831853 * f32(i) / 8.0;
        let dir = vec2<f32>(cos(a), sin(a));
        col += textureSample(sampler0_tex, linear_samp, clamp(uv + dir * radius, vec2<f32>(0.001), vec2<f32>(0.999))).rgb;
        col += textureSample(sampler0_tex, linear_samp, clamp(uv + dir * radius * 0.5, vec2<f32>(0.001), vec2<f32>(0.999))).rgb;
    }
    col /= 17.0;
    let edge_d = min(uv, vec2<f32>(1.0) - uv);
    let alpha = smoothstep(0.0, 0.012 + defocus * 0.04, min(edge_d.x, edge_d.y));
    let falloff = 1.0 - smoothstep(0.4, 1.0, dist_from_lens / lens_far);
    let hotspot = mix(0.6, 1.1, smoothstep(0.75, 0.0, length(uv - vec2<f32>(0.5))));
    let out_rgb = max(col * falloff * hotspot * intensity, vec3<f32>(0.0));
    return vec4<f32>(out_rgb, alpha);
}

// === static_noise.fsh & wave_gate.fsh ===

@fragment
fn vista_static_noise_fs(in: VistaVertOut) -> @location(0) vec4<f32> {
    let n = crt_noise(in.uv0, vista_u.crt_params.x);
    let tint = in.vertex_color * vista_u.color_modulator * in.light_color;
    var shaded = vista_u.crt_params.y * n * tint;
    let vignette = mix(1.0, crt_vignette(in.uv0), clamp(vista_u.crt_params.w, 0.0, 1.0));
    shaded = vec4<f32>(max(shaded.rgb * vignette, vec3<f32>(0.0)), shaded.a);
    return linear_fog_rgb(shaded, in.vertex_dist);
}

@fragment
fn vista_wave_gate_fs(in: VistaVertOut) -> @location(0) vec4<f32> {
    let color = textureSample(sampler0_tex, linear_samp, in.uv0) * in.vertex_color;
    if (color.a < 0.1) { discard; }
    let lit = color * vista_u.color_modulator;
    return vec4<f32>(max(lit.rgb, vec3<f32>(0.0)), lit.a);
}
