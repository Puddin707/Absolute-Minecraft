// World-space emissive BloomPass and 3D spherical Shockwave distortion post-pass.
// Follows docs/hdr-passes.md: intermediate bloom targets are Rgba16Float, scene light
// above 1.0 is preserved without saturate/min(1.0) clipping, and outputs stay finite.

@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var source_sampler: sampler;

struct PostOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex fn vs_quad(@builtin(vertex_index) i: u32) -> PostOut {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    var out: PostOut;
    out.clip = vec4(p * 2.0 - 1.0, 0.0, 1.0);
    out.uv = vec2(p.x, 1.0 - p.y);
    return out;
}

fn tap(uv: vec2<f32>) -> vec4<f32> {
    return textureSampleLevel(source, source_sampler, clamp(uv, vec2(0.0), vec2(1.0)), 0.0);
}

// 4-tap bilinear downsample into the half-resolution Rgba16Float bloom buffer.
@fragment fn fs_bloom_down(in: PostOut) -> @location(0) vec4<f32> {
    let texel = 1.0 / vec2<f32>(textureDimensions(source));
    let c = (tap(in.uv + vec2(-0.5, -0.5) * texel).rgb
        + tap(in.uv + vec2(0.5, -0.5) * texel).rgb
        + tap(in.uv + vec2(-0.5, 0.5) * texel).rgb
        + tap(in.uv + vec2(0.5, 0.5) * texel).rgb) * 0.25;
    return vec4(max(c, vec3(0.0)), 1.0);
}

// Wide 9-tap separable Gaussian blur (5 bilinear fetches) for soft AstemirLib BloomPass halos.
fn gaussian_blur(uv: vec2<f32>, step: vec2<f32>) -> vec4<f32> {
    var acc = tap(uv).rgb * 0.22702703;
    acc += (tap(uv + step * 1.3846154).rgb + tap(uv - step * 1.3846154).rgb) * 0.31621622;
    acc += (tap(uv + step * 3.2307692).rgb + tap(uv - step * 3.2307692).rgb) * 0.07027027;
    return vec4(max(acc, vec3(0.0)), 1.0);
}

@fragment fn fs_bloom_blur_x(in: PostOut) -> @location(0) vec4<f32> {
    let step = vec2(1.5 / f32(max(textureDimensions(source).x, 1u)), 0.0);
    return gaussian_blur(in.uv, step);
}

@fragment fn fs_bloom_blur_y(in: PostOut) -> @location(0) vec4<f32> {
    let step = vec2(0.0, 1.5 / f32(max(textureDimensions(source).y, 1u)));
    return gaussian_blur(in.uv, step);
}

// Additive bloom composite onto the world frame before tonemapping (One + One blend).
@fragment fn fs_bloom_composite(in: PostOut) -> @location(0) vec4<f32> {
    let glow = max(tap(in.uv).rgb, vec3(0.0)) * 1.15;
    return vec4(glow, 1.0);
}

// ---------------------------------------------------------------------------
// 3D World-Space Shockwave Distortion (`SculksaurEffects.explosionFinalEvent`)
// ---------------------------------------------------------------------------

struct ShockwaveUniform {
    inv_view_proj: mat4x4<f32>,
    view_proj: mat4x4<f32>,
    // xyz: camera-relative origin, w: current radius (blocks)
    origins_radius: array<vec4<f32>, 4>,
    // x: thickness (blocks), y: strength (0..1), z: unused, w: active (>0.5)
    params: array<vec4<f32>, 4>,
    // rgb: shockwave wavefront rim color, w: unused
    colors: array<vec4<f32>, 4>,
    // x: wave count (0..4), y: has_depth (>0.5), z: aspect (w/h), w: unused
    info: vec4<f32>,
};

@group(0) @binding(2) var depth_tex: texture_2d<f32>;
@group(0) @binding(3) var<uniform> wave: ShockwaveUniform;

@fragment fn fs_shockwave(in: PostOut) -> @location(0) vec4<f32> {
    let count = min(u32(wave.info.x + 0.5), 4u);
    let has_depth = wave.info.y > 0.5;
    let aspect = max(wave.info.z, 0.1);

    var d = 0.0;
    if has_depth {
        let dsize = vec2<i32>(textureDimensions(depth_tex));
        let p = clamp(vec2<i32>(in.uv * vec2<f32>(dsize)), vec2(0), max(dsize - 1, vec2(0)));
        d = textureLoad(depth_tex, p, 0).r;
    }

    // Reconstruct camera-relative 3D world position from reversed-Z depth (near=1, far=0).
    let has_world_pos = has_depth && d > 0.00001;
    var world_pos = vec3(0.0);
    if has_world_pos {
        let ndc = vec4(in.uv.x * 2.0 - 1.0, 1.0 - in.uv.y * 2.0, d, 1.0);
        let wp = wave.inv_view_proj * ndc;
        if abs(wp.w) > 0.00001 {
            world_pos = wp.xyz / wp.w;
        }
    }

    var total_offset = vec2(0.0);
    var shimmer = vec3(0.0);

    for (var i = 0u; i < count; i++) {
        let origin_rad = wave.origins_radius[i];
        let pr = wave.params[i];
        if pr.w < 0.5 || origin_rad.w <= 0.01 || pr.y <= 0.001 {
            continue;
        }
        let origin = origin_rad.xyz;
        let radius = origin_rad.w;
        let thickness = max(pr.x, 0.25);
        let strength = pr.y;
        let tint = wave.colors[i].rgb;

        // Project shockwave origin into screen UV for radial displacement direction.
        let clip_o = wave.view_proj * vec4(origin, 1.0);
        var center_uv = vec2(0.5, 0.5);
        let origin_in_front = clip_o.w > 0.05;
        if origin_in_front {
            center_uv = vec2(0.5, -0.5) * (clip_o.xy / clip_o.w) + 0.5;
        }
        var radial = in.uv - center_uv;
        radial.x *= aspect;
        let r_len = length(radial);
        let dir = select(vec2(1.0, 0.0), radial / max(r_len, 0.0005), r_len > 0.0005);
        let dir_uv = vec2(dir.x / aspect, dir.y);

        var shell = 0.0;
        var crest = 0.0;
        var secondary = 0.0;
        var phase = 0.0;

        if has_world_pos {
            let dist = length(world_pos - origin);
            let delta = (dist - radius) / thickness;
            if abs(delta) < 2.6 {
                shell = exp(-delta * delta * 2.0);
                crest = exp(-delta * delta * 10.0);
                secondary = max(sin(delta * 2.4 * 3.14159265), 0.0) * exp(-delta * delta * 1.6);
                phase = sin(clamp(delta, -1.0, 1.0) * 3.14159265);
            }
        } else if origin_in_front {
            // Sky / fallback radial ripple projected at approximate angular radius.
            let cam_dist = max(length(origin), 2.0);
            let screen_r = clamp(radius / (cam_dist * 1.35), 0.02, 1.5);
            let screen_t = max(thickness / (cam_dist * 1.35), 0.025);
            let delta = (r_len - screen_r) / screen_t;
            if abs(delta) < 2.4 {
                shell = exp(-delta * delta * 2.2) * 0.72;
                crest = exp(-delta * delta * 9.0) * 0.75;
                secondary = max(sin(delta * 2.4 * 3.14159265), 0.0) * exp(-delta * delta * 1.6) * 0.6;
                phase = sin(clamp(delta, -1.0, 1.0) * 3.14159265);
            }
        }

        total_offset += dir_uv * (phase * shell * strength * 0.065);
        shimmer += tint * (crest * strength * 1.15 + shell * strength * 0.28 + secondary * strength * 0.40);
    }

    // Chromatic radial refraction preserving full HDR light above 1.0.
    let disp_len = length(total_offset);
    var rgb: vec3<f32>;
    if disp_len > 0.0001 {
        let r = tap(in.uv + total_offset * 1.08).r;
        let g = tap(in.uv + total_offset).g;
        let b = tap(in.uv + total_offset * 0.92).b;
        rgb = vec3(r, g, b);
    } else {
        rgb = tap(in.uv).rgb;
    }
    let alpha = tap(in.uv).a;
    return vec4(max(rgb + shimmer, vec3(0.0)), alpha);
}
