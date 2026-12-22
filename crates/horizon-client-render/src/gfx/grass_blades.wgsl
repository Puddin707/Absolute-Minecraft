// 1:1 WGSL port of Grassier Grass (`grassiergrass` 1.4.5+mc26.3):
//   - `assets/grassiergrass/shaders/core/grass_blades.vsh` & `.fsh`
//   - `assets/grassiergrass/shaders/core/grass_plant.vsh` & `.fsh`
//
// Preserves every Java constant, cubic-Bezier spine equation, Voronoi clump coherence,
// entity interaction trail sampling, and HDR light headroom (docs/hdr-passes.md: never clips
// values above paper white).

struct GrassInfo {
    wind_params: vec4<f32>,         // xy = wind direction, z = flutter phase, w = plant bob phase
    wind_params2: vec4<f32>,        // xy = noise scroll offset, z = noise scale, w = blade width multiplier
    style_params: vec4<f32>,        // x = segmented style, y = wind intensity, z = blade visual height, w = brightness
    gradient_params: vec4<f32>,     // x = base mult, y = tip mult, z = curve, w = height variation scale
    trail_params2: vec4<f32>,       // xy = trail origin mod NOISE_TILE, zw = reserved
    entity_pushers: array<vec4<f32>, 8>, // [0] = trailParams (xy=origin, z=invWorldSize, w=strength)
    model_offset: vec4<f32>,
    color_modulator: vec4<f32>,
    proj_view: mat4x4<f32>,
    shape_uv: vec4<f32>, // u0, v0, u1, v1 in the shared atlas
    fog_color: vec4<f32>, // FogColor
    fog_distances: vec4<f32>, // environmental start/end, render start/end
};

@group(0) @binding(0) var<uniform> grass_info: GrassInfo;
@group(0) @binding(1) var shape_tex: texture_2d<f32>;
@group(0) @binding(2) var shape_sampler: sampler;
@group(0) @binding(3) var noise_tex: texture_2d<f32>;
@group(0) @binding(4) var trail_tex: texture_2d<f32>;
@group(0) @binding(5) var linear_sampler: sampler;
@group(0) @binding(6) var lightmap_tex: texture_2d<f32>;
@group(0) @binding(7) var lightmap_sampler: sampler;

const PI2: f32 = 6.2831853;
const MAX_WIND_INTENSITY: f32 = 5.0;
const MAX_ROTATION_RADIANS: f32 = 1.05;
const COLOR_WAVE_CONTRAST: f32 = 1.0;
const COLOR_WAVE_BIAS: f32 = 0.5;
const COLOR_WAVE_SOFTNESS: f32 = 0.0;

const BEND_MIN_HEIGHT_NOISE: f32 = 0.0;
const BEND_FULL_HEIGHT_NOISE: f32 = 0.1;
const BEND_AMOUNT: f32 = 0.1;
const BEND_LOWER_CONTROL_HEIGHT: f32 = 0.45;
const BEND_UPPER_CONTROL_HEIGHT: f32 = 0.82;
const BEND_LOWER_CONTROL_FRACTION: f32 = 0.0;
const BEND_UPPER_CONTROL_FRACTION: f32 = 0.22;
const BEND_TIP_FRACTION: f32 = 1.0;

const WIND_CURVE_ROTATION: f32 = 0.4;
const WIND_CURVE_PEAK_ROTATION: f32 = 0.52;
const WIND_CURVE_LOWER_ROTATION_FRACTION: f32 = 0.30;
const WIND_CURVE_UPPER_ROTATION_FRACTION: f32 = 0.72;

const REST_CURVE_ROTATION_MIN: f32 = -0.52;
const REST_CURVE_ROTATION_MAX: f32 = 0.52;
const REST_CURVE_FADE_END: f32 = 0.35;

const HEIGHT_NOISE_SCALE: f32 = 1.0;
const HEIGHT_NOISE_CONTRAST: f32 = 1.35;
const HEIGHT_NOISE_BIAS: f32 = 0.5;
const HEIGHT_NOISE_THIN_WIDTH: f32 = 1.0;
const HEIGHT_NOISE_SHORT_MULTIPLIER: f32 = 0.1;
const HEIGHT_NOISE_TALL_MULTIPLIER: f32 = 1.28;
const REGIONAL_LENGTH_FRACTION: f32 = 0.59;
const DEFAULT_ANIMATION_BLADE_LENGTH: f32 = 0.5075;
const TALL_PLANT_LENGTH_MULTIPLIER: f32 = 3.0;
const SEGMENT_MAX_COUNT: f32 = 4.0;
const SEGMENT_MIN_BAND_HEIGHT: f32 = 0.14;
const SEGMENT_BAND_VARIANTS: f32 = 8.0;
const GEO_MAX_SEGMENTS: f32 = 5.0;
const GEO_MIN_QUAD_HEIGHT: f32 = 0.115;

const LEAN_RESPONSE_MIN: f32 = 0.3;
const LEAN_RESPONSE_MAX: f32 = 0.58;
const TRAIL_WIND_SUPPRESSION: f32 = 0.95;
const TRAIL_CURVE_SUPPRESSION: f32 = 0.9;
const TRAIL_FLUTTER_SUPPRESSION: f32 = 1.0;
const FLUTTER_SPEED_STEPS: f32 = 64.0;
const FLUTTER_SPEED_MIN_STEP: f32 = 58.0;
const FLUTTER_SPEED_MAX_STEP: f32 = 70.0;
const MIN_BLADE_LENGTH: f32 = 0.02;

const PER_BLADE_HEIGHT_MIN: f32 = 0.88;
const PER_BLADE_HEIGHT_MAX: f32 = 1.14;
const PER_BLADE_WIDTH_COMPENSATION: f32 = 0.12;

const CLUMP_COORD_SCALE: f32 = 2.0;
const CLUMP_WIDTH_MIN: f32 = 0.92;
const CLUMP_WIDTH_MAX: f32 = 1.08;
const CLUMP_LEAN_COHESION: f32 = 0.42;
const CLUMP_REST_COHESION: f32 = 0.55;
const CLUMP_INWARD_ROTATION: f32 = 0.21;
const CLUMP_INWARD_DISTANCE_CURVE: f32 = 0.55;

const CAMERA_FACE_STRENGTH: f32 = 0.38;
const CAMERA_FACE_START_DISTANCE: f32 = 2.0;
const CAMERA_FACE_END_DISTANCE: f32 = 42.0;
const CAMERA_FACE_MIN_HEIGHT: f32 = 0.08;
const MAX_LIGHTMAP_SKY: f32 = 240.0;

const BAKED_BASE_WIDTH: f32 = 0.040;
const BAKED_MIDDLE_WIDTH: f32 = 0.050;
const BAKED_TIP_WIDTH: f32 = 0.013;
const BAKED_SPLIT_FRACTION: f32 = 2.0 / 3.0;
const BAKED_SEGMENTED_WIDTH: f32 = 0.050;
const TAPERED_WIDTH_SCALE: f32 = 0.8947368;

const WAVE_DARK_MULTIPLIER: f32 = 0.85;
const WAVE_BRIGHT_MULTIPLIER: f32 = 1.0;
const TAPERED_GRADIENT_BASE_SCALE: f32 = 0.75;

const PLANT_SWAY_STRENGTH: f32 = 0.32;
const PLANT_SWAY_BASE_LEAN: f32 = 0.4;
const PLANT_SWAY_GUST_RANGE: f32 = 0.8;
const PLANT_BOB_STRENGTH: f32 = 0.06;
const PLANT_IDLE_BOB_STRENGTH: f32 = 0.14;
const PLANT_WIND_FIELD_SCALE: f32 = 0.5;
const NOISE_TILE: f32 = 32.0;
const PLANT_TRAIL_PUSH: f32 = 1.2;

// Matches Java's 32-byte `GrassRenderType.GRASS_FORMAT`:
// Position RGB32_FLOAT, Color RGBA8_UNORM, UV0 RG32_FLOAT, UV2 RG16_SINT,
// Normal RGBA8_SNORM.
struct BladeVertexIn {
    @location(0) position: vec3<f32>,
    @location(1) color: vec4<f32>,
    @location(2) uv0: vec2<f32>,
    @location(3) uv2: vec2<i32>,
    @location(4) normal: vec4<f32>,
};

struct BladeVertexOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) vertex_color: vec4<f32>,
    @location(1) tex_coord0: vec2<f32>,
    @location(2) @interpolate(flat) noise_coord: vec2<f32>,
    @location(3) blade_height: f32,
    @location(4) @interpolate(flat) segment_count: f32,
    @location(5) @interpolate(flat) color_wave: f32,
    @location(6) spherical_distance: f32,
    @location(7) cylindrical_distance: f32,
};

/// `minecraft:sample_lightmap.glsl`: the 16x16 lightmap sampled at `uv / 256`, kept
/// half a texel inside its edge.
/// `minecraft:fog.glsl`: both the spherical and cylindrical distances are
/// camera-relative (`pos` already has the camera offset applied).
fn linear_fog(vertex_distance: f32, start: f32, end: f32) -> f32 {
    if (vertex_distance <= start) {
        return 0.0;
    }
    if (vertex_distance >= end) {
        return 1.0;
    }
    return (vertex_distance - start) / (end - start);
}

fn apply_fog(color: vec4<f32>, spherical: f32, cylindrical: f32) -> vec4<f32> {
    let value = max(
        linear_fog(spherical, grass_info.fog_distances.x, grass_info.fog_distances.y),
        linear_fog(cylindrical, grass_info.fog_distances.z, grass_info.fog_distances.w),
    );
    return vec4<f32>(
        mix(color.rgb, grass_info.fog_color.rgb, value * grass_info.fog_color.a),
        color.a,
    );
}

fn sample_lightmap(uv: vec2<f32>) -> vec4<f32> {
    let coord = clamp(
        uv / 256.0 + vec2<f32>(0.5 / 16.0),
        vec2<f32>(0.5 / 16.0),
        vec2<f32>(15.5 / 16.0),
    );
    return textureSampleLevel(lightmap_tex, lightmap_sampler, coord, 0.0);
}

fn mod_f(x: f32, y: f32) -> f32 {
    return x - y * floor(x / y);
}

fn mod_v2(x: vec2<f32>, y: vec2<f32>) -> vec2<f32> {
    return x - y * floor(x / y);
}

fn noise_pixel_center(pixel: vec2<f32>, tex_size: vec2<f32>) -> vec2<f32> {
    return (mod_v2(pixel, tex_size) + vec2<f32>(0.5)) / tex_size;
}

fn sample_manual_smooth_noise(uv: vec2<f32>) -> f32 {
    let tex_size = vec2<f32>(textureDimensions(noise_tex, 0));
    let pixel = fract(uv) * tex_size - vec2<f32>(0.5);
    let pf = floor(pixel);
    let blend = smoothstep(vec2<f32>(0.0), vec2<f32>(1.0), fract(pixel));
    let bl = textureSampleLevel(noise_tex, linear_sampler, noise_pixel_center(pf, tex_size), 0.0).r;
    let br = textureSampleLevel(noise_tex, linear_sampler, noise_pixel_center(pf + vec2<f32>(1.0, 0.0), tex_size), 0.0).r;
    let tl = textureSampleLevel(noise_tex, linear_sampler, noise_pixel_center(pf + vec2<f32>(0.0, 1.0), tex_size), 0.0).r;
    let tr = textureSampleLevel(noise_tex, linear_sampler, noise_pixel_center(pf + vec2<f32>(1.0, 1.0), tex_size), 0.0).r;
    return mix(mix(bl, br, blend.x), mix(tl, tr, blend.x), blend.y);
}

fn stationary_height_noise(coord: vec2<f32>) -> f32 {
    var n = sample_manual_smooth_noise(coord * HEIGHT_NOISE_SCALE);
    n = clamp((n - HEIGHT_NOISE_BIAS) * HEIGHT_NOISE_CONTRAST + HEIGHT_NOISE_BIAS, 0.0, 1.0);
    return smoothstep(0.0, 1.0, n);
}

fn blade_width(h: f32, tip_width: f32, regional_width: f32) -> f32 {
    if (grass_info.style_params.x > 0.5) {
        return BAKED_SEGMENTED_WIDTH * grass_info.wind_params2.w * regional_width;
    }
    let tw = grass_info.wind_params2.w * TAPERED_WIDTH_SCALE * regional_width;
    if (h <= BAKED_SPLIT_FRACTION) {
        return mix(BAKED_BASE_WIDTH, BAKED_MIDDLE_WIDTH, h / BAKED_SPLIT_FRACTION) * tw;
    }
    return mix(BAKED_MIDDLE_WIDTH, tip_width, (h - BAKED_SPLIT_FRACTION) / (1.0 - BAKED_SPLIT_FRACTION)) * tw;
}

fn hash2d(p: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p.x, p.y, p.x) * 0.1031);
    p3 += vec3<f32>(dot(p3, p3.yzx + vec3<f32>(33.33)));
    return fract((p3.x + p3.y) * p3.z);
}

fn mix_direction(from_dir: vec2<f32>, to_dir: vec2<f32>, amount: f32) -> vec2<f32> {
    let angle = atan2(from_dir.x * to_dir.y - from_dir.y * to_dir.x, dot(from_dir, to_dir)) * clamp(amount, 0.0, 1.0);
    let s = sin(angle);
    let c = cos(angle);
    return vec2<f32>(from_dir.x * c - from_dir.y * s, from_dir.x * s + from_dir.y * c);
}

fn sample_clump(coord: vec2<f32>) -> vec3<f32> {
    let tex_size = vec2<f32>(textureDimensions(noise_tex, 0));
    let pixel = floor(fract(coord) * tex_size);
    return textureSampleLevel(noise_tex, linear_sampler, noise_pixel_center(pixel, tex_size), 0.0).gba;
}

fn clump_to_center_dir(coord: vec2<f32>) -> vec2<f32> {
    let tex_step = vec2<f32>(2.0) / vec2<f32>(textureDimensions(noise_tex, 0));
    let zxp = sample_clump(coord + vec2<f32>(tex_step.x, 0.0)).z;
    let zxn = sample_clump(coord - vec2<f32>(tex_step.x, 0.0)).z;
    let zyp = sample_clump(coord + vec2<f32>(0.0, tex_step.y)).z;
    let zyn = sample_clump(coord - vec2<f32>(0.0, tex_step.y)).z;
    let grad = vec2<f32>(zxp - zxn, zyp - zyn);
    let l = length(grad);
    if (l > 0.0001) {
        return -grad / l;
    }
    return vec2<f32>(0.0);
}

fn cubic_bezier(p0: vec3<f32>, p1: vec3<f32>, p2: vec3<f32>, p3: vec3<f32>, t: f32) -> vec3<f32> {
    let inv = 1.0 - t;
    return inv * inv * inv * p0
        + 3.0 * inv * inv * t * p1
        + 3.0 * inv * t * t * p2
        + t * t * t * p3;
}

fn rotated_spine_point(base_pt: vec3<f32>, dir: vec2<f32>, vis_len: f32, anim_len: f32, h: f32, rot: f32) -> vec3<f32> {
    var pt = base_pt;
    pt.x += dir.x * (sin(rot) * anim_len * h);
    pt.z += dir.y * (sin(rot) * anim_len * h);
    pt.y += cos(rot) * vis_len * h;
    return pt;
}

fn wind_curve_response(rot: f32) -> f32 {
    let rise = smoothstep(0.0, WIND_CURVE_PEAK_ROTATION, rot);
    let fall = 1.0 - smoothstep(WIND_CURVE_PEAK_ROTATION, MAX_ROTATION_RADIANS, rot);
    return rise * fall;
}

fn camera_facing_side_dir(center: vec3<f32>, orig_side: vec2<f32>, h: f32) -> vec2<f32> {
    let to_cam = -center.xz;
    let dist = length(to_cam);
    if (dist < 0.001 || h < CAMERA_FACE_MIN_HEIGHT) {
        return orig_side;
    }
    let dir = to_cam / dist;
    var cam_side = vec2<f32>(-dir.y, dir.x);
    if (dot(cam_side, orig_side) < 0.0) {
        cam_side = -cam_side;
    }
    let edge_on = 1.0 - abs(dot(orig_side, cam_side));
    let dist_fade = 1.0 - smoothstep(CAMERA_FACE_START_DISTANCE, CAMERA_FACE_END_DISTANCE, dist);
    let amt = CAMERA_FACE_STRENGTH * edge_on * dist_fade;
    return normalize(mix(orig_side, cam_side, amt));
}

fn blade_gradient(h: f32, bottom_mult: f32) -> f32 {
    let shaped = pow(clamp(h, 0.0, 1.0), max(grass_info.gradient_params.z, 0.001));
    return mix(grass_info.gradient_params.x * bottom_mult, grass_info.gradient_params.y, shaped);
}

@vertex
fn grass_blades_vs(v: BladeVertexIn) -> BladeVertexOut {
    let sky_resp = clamp(f32(v.uv2.y) / MAX_LIGHTMAP_SKY, 0.0, 1.0);
    let wind_intensity = max(grass_info.style_params.y, 0.0) * sky_resp;
    let wind_amount = clamp(wind_intensity, 0.0, 1.0);
    let noise_bias = clamp(wind_intensity / MAX_WIND_INTENSITY, 0.0, 1.0);
    let wind_dir_raw = grass_info.wind_params.xy;
    let wind_dir = select(vec2<f32>(1.0, 0.0), normalize(wind_dir_raw), length(wind_dir_raw) > 0.001);

    var pos = v.position + grass_info.model_offset.xyz;
    let height = clamp(v.normal.z, 0.0, 1.0);

    let packed = floor(v.color.a * 255.0 + 0.5);
    let right_side = step(128.0, packed);
    let side_sign = mix(-1.0, 1.0, right_side);
    let no_side = packed - right_side * 128.0;
    let height_class = floor(no_side / 32.0);
    let angle_bucket = no_side - height_class * 32.0;
    let side_angle = angle_bucket / 31.0 * PI2;
    let orig_side = vec2<f32>(cos(side_angle), sin(side_angle));
    let noise_coord = v.normal.xy * 0.5 + vec2<f32>(0.5);

    let height_noise = stationary_height_noise(noise_coord);
    let clump_coord = noise_coord * CLUMP_COORD_SCALE;
    let clump = sample_clump(clump_coord);
    let clump_inf = 0.6 + 0.4 * (1.0 - smoothstep(0.25, 0.85, clump.z));
    let clump_width_mult = mix(1.0, mix(CLUMP_WIDTH_MIN, CLUMP_WIDTH_MAX, smoothstep(0.0, 1.0, clump.y)), clump_inf);
    let height_mult = mix(HEIGHT_NOISE_SHORT_MULTIPLIER, HEIGHT_NOISE_TALL_MULTIPLIER, height_noise);
    let blade_len_mult = select(TALL_PLANT_LENGTH_MULTIPLIER, 1.0, height_class < 1.5);
    let base_blade_len = grass_info.style_params.z * blade_len_mult;

    let blade_h_rand = hash2d(noise_coord + vec2<f32>(angle_bucket * 0.071, height_class * 13.37));
    let shaped_rand = smoothstep(0.0, 1.0, blade_h_rand);
    let per_blade_h_mult = mix(PER_BLADE_HEIGHT_MIN, PER_BLADE_HEIGHT_MAX, shaped_rand);
    let per_blade_w_mult = mix(1.0 + PER_BLADE_WIDTH_COMPENSATION, 1.0 - PER_BLADE_WIDTH_COMPENSATION, shaped_rand);
    let regional_width = mix(HEIGHT_NOISE_THIN_WIDTH, 1.0, height_noise) * clump_width_mult * per_blade_w_mult;

    let reg_extra = base_blade_len * (height_mult - 1.0) * REGIONAL_LENGTH_FRACTION;
    let per_extra = base_blade_len * (per_blade_h_mult - 1.0);
    var total_extra = (reg_extra + per_extra) * grass_info.gradient_params.w;
    let blade_len = max(base_blade_len + total_extra, MIN_BLADE_LENGTH);
    total_extra = blade_len - base_blade_len;

    let geo_segs = clamp(floor(blade_len / GEO_MIN_QUAD_HEIGHT), 1.0, GEO_MAX_SEGMENTS);
    let geo_height = floor(height * geo_segs + 0.5) / geo_segs;
    pos.y += total_extra * height;

    let baked_w = blade_width(height, BAKED_TIP_WIDTH, 1.0);
    let drawn_w = select(
        BAKED_BASE_WIDTH * grass_info.wind_params2.w * TAPERED_WIDTH_SCALE,
        BAKED_SEGMENTED_WIDTH * grass_info.wind_params2.w,
        grass_info.style_params.x > 0.5,
    );
    let final_w = drawn_w * regional_width;
    var src_center = pos;
    src_center.x -= orig_side.x * side_sign * baked_w;
    src_center.z -= orig_side.y * side_sign * baked_w;

    let wind_noise = sample_manual_smooth_noise(noise_coord * grass_info.wind_params2.z + grass_info.wind_params2.xy);
    let shaped_wave = clamp((wind_noise - COLOR_WAVE_BIAS) * COLOR_WAVE_CONTRAST + COLOR_WAVE_BIAS, 0.0, 1.0);
    let color_wave = smoothstep(-COLOR_WAVE_SOFTNESS, 1.0 + COLOR_WAVE_SOFTNESS, shaped_wave);

    let local_wind = mix(wind_noise, 1.0, noise_bias);
    let lean_rand = mix(hash2d(noise_coord + vec2<f32>(43.17, 11.91)), clump.y, CLUMP_LEAN_COHESION * clump_inf);
    let lean_resp = mix(LEAN_RESPONSE_MIN, LEAN_RESPONSE_MAX, lean_rand);
    var resisted_wind = local_wind * wind_amount * lean_resp;
    var wind_rot = clamp(resisted_wind, 0.0, 1.0) * MAX_ROTATION_RADIANS;

    let trail_params = grass_info.entity_pushers[0];
    var trail_dir = wind_dir;
    var trail_eff: f32 = 0.0;
    if (trail_params.w > 0.0) {
        let trail_uv = (src_center.xz - trail_params.xy) * trail_params.z;
        let inside = step(vec2<f32>(0.0), trail_uv) * step(trail_uv, vec2<f32>(1.0));
        let ts = textureSampleLevel(trail_tex, linear_sampler, trail_uv, 0.0);
        let sdir = ts.rg * 2.0 - vec2<f32>(1.0);
        let slen = length(sdir);
        if (slen > 0.001) {
            trail_dir = sdir / slen;
        }
        trail_eff = clamp(ts.b * inside.x * inside.y * trail_params.w, 0.0, 1.0);
    }

    let tw_mult = 1.0 - trail_eff * TRAIL_WIND_SUPPRESSION;
    resisted_wind *= tw_mult;
    wind_rot *= tw_mult;
    let trail_rot = trail_eff * MAX_ROTATION_RADIANS;

    let to_clump = clump_to_center_dir(clump_coord);
    let curved_dist = pow(clamp(clump.z, 0.0, 1.0), CLUMP_INWARD_DISTANCE_CURVE);
    let inward_rot = curved_dist * CLUMP_INWARD_ROTATION * (1.0 - wind_amount);
    let lean_vec = wind_dir * wind_rot + trail_dir * trail_rot + to_clump * inward_rot;
    let rotation = clamp(length(lean_vec), 0.0, MAX_ROTATION_RADIANS);

    let active_rot = wind_rot + trail_rot;
    let active_dir = mix_direction(wind_dir, trail_dir, trail_rot / max(active_rot, 0.0001));
    let rest_dir = select(active_dir, to_clump / length(to_clump), length(to_clump) > 0.001);
    let lean_dir = mix_direction(rest_dir, active_dir, active_rot / max(inward_rot + active_rot, 0.0001));
    let cross_lean = vec2<f32>(-lean_dir.y, lean_dir.x);
    let wind_force_mag = clamp(max(resisted_wind, trail_eff), 0.0, 1.0);

    let seg_count = clamp(floor(blade_len / SEGMENT_MIN_BAND_HEIGHT), 1.0, SEGMENT_MAX_COUNT);
    let anim_len = max(blade_len, DEFAULT_ANIMATION_BLADE_LENGTH * blade_len_mult);
    var base_pt = src_center;
    base_pt.y -= blade_len * height;

    let bend_elig = max(smoothstep(BEND_MIN_HEIGHT_NOISE, BEND_FULL_HEIGHT_NOISE, height_noise), step(0.5, height_class));
    let wind_curve_rot = WIND_CURVE_ROTATION * wind_curve_response(rotation) * bend_elig * (1.0 - trail_eff * TRAIL_CURVE_SUPPRESSION);
    let rest_rand = mix(hash2d(noise_coord + vec2<f32>(7.13, 91.77)), clump.x, CLUMP_REST_COHESION * clump_inf);
    let rest_fade = 1.0 - smoothstep(0.0, REST_CURVE_FADE_END, wind_force_mag);
    let rest_rot = mix(REST_CURVE_ROTATION_MIN, REST_CURVE_ROTATION_MAX, rest_rand) * rest_fade * (bend_elig + 0.25) * (1.0 - trail_eff * TRAIL_CURVE_SUPPRESSION);

    let tip_rot = rotation + wind_curve_rot + rest_rot;
    var tip_pt = rotated_spine_point(base_pt, lean_dir, blade_len, anim_len, 1.0, tip_rot);

    let calmness = 1.0 - smoothstep(0.25, 0.85, wind_force_mag);
    let bend_phase = dot(noise_coord, vec2<f32>(97.0, 151.0));
    let spd_rand = hash2d(noise_coord + vec2<f32>(angle_bucket * 1.913 + 73.17, height_class * 11.71 + 29.43));
    let spd_step = floor(mix(FLUTTER_SPEED_MIN_STEP, FLUTTER_SPEED_MAX_STEP + 1.0, spd_rand));
    let bend = sin(grass_info.wind_params.z * (spd_step / FLUTTER_SPEED_STEPS) + bend_phase)
        * BEND_AMOUNT * anim_len * bend_elig * calmness * (1.0 - trail_eff * TRAIL_FLUTTER_SUPPRESSION);
    let bend_off = cross_lean * bend;

    var lo_ctrl = rotated_spine_point(base_pt, lean_dir, blade_len, anim_len, BEND_LOWER_CONTROL_HEIGHT,
        rotation + wind_curve_rot * WIND_CURVE_LOWER_ROTATION_FRACTION + rest_rot * WIND_CURVE_LOWER_ROTATION_FRACTION);
    lo_ctrl.x += bend_off.x * BEND_LOWER_CONTROL_FRACTION;
    lo_ctrl.z += bend_off.y * BEND_LOWER_CONTROL_FRACTION;

    var hi_ctrl = rotated_spine_point(base_pt, lean_dir, blade_len, anim_len, BEND_UPPER_CONTROL_HEIGHT,
        rotation + wind_curve_rot * WIND_CURVE_UPPER_ROTATION_FRACTION + rest_rot * WIND_CURVE_UPPER_ROTATION_FRACTION);
    hi_ctrl.x += bend_off.x * BEND_UPPER_CONTROL_FRACTION;
    hi_ctrl.z += bend_off.y * BEND_UPPER_CONTROL_FRACTION;

    tip_pt.x += bend_off.x * BEND_TIP_FRACTION;
    tip_pt.z += bend_off.y * BEND_TIP_FRACTION;

    var blade_center = cubic_bezier(base_pt, lo_ctrl, hi_ctrl, tip_pt, geo_height);
    let vis_side = camera_facing_side_dir(src_center, orig_side, height);
    blade_center.x += vis_side.x * side_sign * final_w;
    blade_center.z += vis_side.y * side_sign * final_w;

    var out: BladeVertexOut;
    out.clip_pos = grass_info.proj_view * vec4<f32>(blade_center, 1.0);
    out.vertex_color = vec4<f32>(v.color.rgb, 1.0) * sample_lightmap(vec2<f32>(v.uv2));
    out.tex_coord0 = v.uv0;
    out.noise_coord = noise_coord;
    out.blade_height = geo_height;
    out.segment_count = seg_count;
    out.color_wave = color_wave;
    out.spherical_distance = length(blade_center);
    out.cylindrical_distance = max(length(blade_center.xz), abs(blade_center.y));
    return out;
}

@fragment
fn grass_blades_fs(in: BladeVertexOut) -> @location(0) vec4<f32> {
    var color = in.vertex_color * grass_info.color_modulator;
    let h = clamp(in.blade_height, 0.0, 1.0);
    let wind = clamp(in.color_wave, 0.0, 1.0);
    let snow_amt = clamp(in.tex_coord0.y, 0.0, 1.0);

    var shape: vec4<f32>;
    var grad_base: f32;
    if (grass_info.style_params.x > 0.5) {
        let band_v = min(h * in.segment_count / SEGMENT_MAX_COUNT, 0.999);
        let variant = fract(sin(dot(in.noise_coord, vec2<f32>(12.9898, 78.233))) * 43758.5453);
        let band_u = (floor(variant * SEGMENT_BAND_VARIANTS) + 0.5) / SEGMENT_BAND_VARIANTS;
        let shape_uv = vec2<f32>(
            mix(grass_info.shape_uv.x, grass_info.shape_uv.z, band_u),
            mix(grass_info.shape_uv.y, grass_info.shape_uv.w, band_v),
        );
        shape = textureSample(shape_tex, shape_sampler, shape_uv);
        grad_base = 1.0;
    } else {
        let shape_uv = vec2<f32>(
            mix(grass_info.shape_uv.x, grass_info.shape_uv.z, in.tex_coord0.x),
            mix(grass_info.shape_uv.w, grass_info.shape_uv.y, h),
        );
        shape = textureSample(shape_tex, shape_sampler, shape_uv);
        grad_base = TAPERED_GRADIENT_BASE_SCALE;
    }

    color.a *= shape.a;
    if (color.a < 0.1) {
        discard;
    }

    let grad = blade_gradient(h, grad_base);
    let wave_mult = mix(WAVE_DARK_MULTIPLIER, WAVE_BRIGHT_MULTIPLIER, wind);
    let deco = shape.rgb * grad * wave_mult;
    // Preserve HDR headroom (docs/hdr-passes.md): never clamp RGB to 1.0.
    color = vec4<f32>(max(color.rgb * mix(deco, vec3<f32>(1.0), snow_amt) * grass_info.style_params.w, vec3<f32>(0.0)), color.a);
    return apply_fog(color, in.spherical_distance, in.cylindrical_distance);
}

@vertex
fn grass_plant_vs(v: BladeVertexIn) -> BladeVertexOut {
    let wind_strength = grass_info.style_params.y;
    let bob_strength = max(wind_strength, PLANT_IDLE_BOB_STRENGTH);
    let wind_dir_raw = grass_info.wind_params.xy;
    let wind_dir = select(vec2<f32>(1.0, 0.0), normalize(wind_dir_raw), length(wind_dir_raw) > 0.001);

    var pos = v.position + grass_info.model_offset.xyz;
    let h = clamp(v.normal.z, 0.0, 1.0);
    let noise_coord = v.normal.xy * 0.5 + vec2<f32>(0.5);

    let trail_params = grass_info.entity_pushers[0];
    let vtx_trail = pos.xz - trail_params.xy;
    let center_mod = mod_v2(NOISE_TILE * noise_coord - grass_info.trail_params2.xy, vec2<f32>(NOISE_TILE));
    let plant_center = vtx_trail + mod_v2(center_mod - vtx_trail + vec2<f32>(0.5 * NOISE_TILE), vec2<f32>(NOISE_TILE)) - vec2<f32>(0.5 * NOISE_TILE);

    var trail_dir = wind_dir;
    var trail_str: f32 = 0.0;
    var trail_wind_mult: f32 = 1.0;
    if (trail_params.w > 0.0) {
        let trail_uv = plant_center * trail_params.z;
        let inside = step(vec2<f32>(0.0), trail_uv) * step(trail_uv, vec2<f32>(1.0));
        let ts = textureSampleLevel(trail_tex, linear_sampler, trail_uv, 0.0);
        let sdir = ts.rg * 2.0 - vec2<f32>(1.0);
        if (length(sdir) > 0.001) {
            trail_dir = normalize(sdir);
        }
        trail_str = ts.b * inside.x * inside.y * trail_params.w;
        trail_wind_mult = 1.0 - clamp(trail_str, 0.0, 1.0) * TRAIL_WIND_SUPPRESSION;
    }

    let wind_field = sample_manual_smooth_noise(noise_coord * PLANT_WIND_FIELD_SCALE + grass_info.wind_params2.xy);
    let lean = PLANT_SWAY_BASE_LEAN + wind_field * PLANT_SWAY_GUST_RANGE;
    let sway = lean * wind_strength * trail_wind_mult * h * h * PLANT_SWAY_STRENGTH;
    pos.x += wind_dir.x * sway;
    pos.z += wind_dir.y * sway;

    let cross_wind = vec2<f32>(-wind_dir.y, wind_dir.x);
    let phase = dot(noise_coord, vec2<f32>(97.0, 151.0));
    let bob = sin(grass_info.wind_params.w + phase) * PLANT_BOB_STRENGTH * h * h;
    pos.x += cross_wind.x * (bob * bob_strength * trail_wind_mult);
    pos.z += cross_wind.y * (bob * bob_strength * trail_wind_mult);

    pos.x += trail_dir.x * (trail_str * h * h * PLANT_TRAIL_PUSH);
    pos.z += trail_dir.y * (trail_str * h * h * PLANT_TRAIL_PUSH);

    var out: BladeVertexOut;
    out.clip_pos = grass_info.proj_view * vec4<f32>(pos, 1.0);
    out.vertex_color = vec4<f32>(v.color.rgb, 1.0) * sample_lightmap(vec2<f32>(v.uv2));
    out.tex_coord0 = v.uv0;
    out.noise_coord = noise_coord;
    out.blade_height = h;
    out.segment_count = 1.0;
    out.color_wave = 1.0;
    out.spherical_distance = length(pos);
    out.cylindrical_distance = max(length(pos.xz), abs(pos.y));
    return out;
}

@fragment
fn grass_plant_fs(in: BladeVertexOut) -> @location(0) vec4<f32> {
    var color = textureSample(shape_tex, shape_sampler, in.tex_coord0) * in.vertex_color * grass_info.color_modulator;
    if (color.a < 0.1) {
        discard;
    }
    color = vec4<f32>(max(color.rgb * grass_info.style_params.w, vec3<f32>(0.0)), color.a);
    return apply_fog(color, in.spherical_distance, in.cylindrical_distance);
}
