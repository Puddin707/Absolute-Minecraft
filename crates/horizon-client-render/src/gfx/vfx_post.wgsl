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
    // x: irradiated, y: sugar_rush, z: darkness_incarnate / watcher_blur, w: deepsight
    screen_fx: vec4<f32>,
    // x: sepia, y: time_sec, z/w: unused
    screen_fx2: vec4<f32>,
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
    // Screen-space derivatives in uniform control flow for 3D block-face contour lighting.
    let dpdx_w = dpdx(world_pos);
    let dpdy_w = dpdy(world_pos);
    let raw_n = cross(dpdx_w, dpdy_w);
    let n_len = length(raw_n);
    let surf_normal = select(vec3(0.0, 1.0, 0.0), raw_n / max(n_len, 0.00001), n_len > 0.00001);

    var total_offset = vec2(0.0);
    var shimmer = vec3(0.0);
    var surface_tint = vec3(0.0);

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

        if has_world_pos {
            // True 3D spherical energy wave sweeping across terrain blocks, walls, and entities.
            let rel = world_pos - origin;
            let dist = length(rel);
            let rel_dir = rel / max(dist, 0.001);
            let delta = (dist - radius) / thickness;
            if abs(delta) < 3.0 {
                // Sharp leading wavefront crest + glowing sweep band across block surfaces.
                let crest = exp(-delta * delta * 14.0);
                let shell = exp(-delta * delta * 2.2);
                let tail = exp(-max(-delta, 0.0) * 1.45) * step(delta, 0.25);
                let ripple = max(sin(delta * 2.8 * 3.14159265), 0.0) * exp(-delta * delta * 1.8);
                let phase = sin(clamp(delta, -1.0, 1.0) * 3.14159265);
                // Block-face angle highlights vertical walls and ground planes swept by the wave.
                let face_boost = 0.55 + 0.45 * abs(dot(surf_normal, rel_dir));
                let dist_fade = 1.0 / (1.0 + dist * 0.035);
                total_offset += dir_uv * (phase * shell * strength * 0.038);
                let energy = (crest * 1.65 + shell * 0.52 + ripple * 0.48 + tail * 0.26)
                    * strength
                    * face_boost
                    * dist_fade;
                shimmer += tint * energy;
                surface_tint += tint * (crest * 0.65 + shell * 0.28) * strength * dist_fade;
            }
        } else if !has_depth && origin_in_front {
            // Only if depth texture was genuinely unavailable (never for open sky pixels!).
            let cam_dist = max(length(origin), 2.0);
            let screen_r = clamp(radius / (cam_dist * 1.35), 0.02, 1.5);
            let screen_t = max(thickness / (cam_dist * 1.35), 0.025);
            let delta = (r_len - screen_r) / screen_t;
            if abs(delta) < 2.2 {
                let shell = exp(-delta * delta * 2.4) * 0.25;
                let phase = sin(clamp(delta, -1.0, 1.0) * 3.14159265);
                total_offset += dir_uv * (phase * shell * strength * 0.03);
                shimmer += tint * (shell * strength * 0.35);
            }
        }
    }

    // Chromatic radial refraction + 3D terrain light sweep preserving full HDR light above 1.0.
    let disp_len = length(total_offset);
    var rgb: vec3<f32>;
    if disp_len > 0.0001 {
        let r = tap(in.uv + total_offset * 1.06).r;
        let g = tap(in.uv + total_offset).g;
        let b = tap(in.uv + total_offset * 0.94).b;
        rgb = vec3(r, g, b);
    } else {
        rgb = tap(in.uv).rgb;
    }
    let alpha = tap(in.uv).a;
    // Illuminate block texture albedo by the sweeping wave light + additive glowing wavefront crest.
    var lit = rgb * (vec3(1.0) + surface_tint * 1.35) + shimmer;

    // -----------------------------------------------------------------------
    // HDR-preserving Screen Post-Process Effects (`ACInternalShaders` / `ClientProxy`):
    // irradiated, sugar_rush, darkness_incarnate / watcher_blur, deepsight, sepia
    // -----------------------------------------------------------------------
    let fx_irrad = wave.screen_fx.x;
    let fx_sugar = wave.screen_fx.y;
    let fx_dark = wave.screen_fx.z;
    let fx_deep = wave.screen_fx.w;
    let fx_sepia = wave.screen_fx2.x;
    let fx_time = wave.screen_fx2.y;
    let fx_scan = wave.screen_fx2.z;
    let centered = (in.uv - vec2(0.5, 0.5)) * vec2(aspect, 1.0);
    let edge = clamp(length(centered) * 1.35, 0.0, 1.5);
    let edge2 = edge * edge;

    if fx_irrad > 0.005 {
        let scan = 0.5 + 0.5 * sin(in.uv.y * 260.0 + fx_time * 18.0);
        let grain = fract(sin(dot(in.uv * 127.1 + vec2(fx_time * 3.7, fx_time * 1.9), vec2(12.9898, 78.233))) * 43758.5453);
        let rad_tint = vec3(0.86, 1.18, 0.78);
        lit = mix(lit, lit * rad_tint, fx_irrad * 0.45);
        lit += vec3(0.06, 0.34, 0.04) * fx_irrad * (edge2 * 0.65 + scan * 0.08 + grain * 0.06);
    }
    if fx_sugar > 0.005 {
        let luma = dot(lit, vec3(0.2126, 0.7152, 0.0722));
        let sat = mix(vec3(luma), lit, 1.0 + fx_sugar * 0.45);
        let pulse = 0.75 + 0.25 * sin(fx_time * 6.0 + edge * 5.0);
        lit = sat + vec3(0.30, 0.12, 0.28) * (fx_sugar * edge2 * 0.45 * pulse);
    }
    if fx_dark > 0.005 {
        let blur_r = fx_dark * edge2 * 0.012;
        let sample_a = tap(in.uv + vec2(blur_r, 0.0)).rgb;
        let sample_b = tap(in.uv - vec2(blur_r, 0.0)).rgb;
        lit = mix(lit, (sample_a + sample_b) * 0.5, fx_dark * clamp(edge, 0.0, 0.85));
        let tunnel = max(1.0 - edge2 * fx_dark * 0.62, 0.14);
        lit = lit * tunnel + vec3(0.16, 0.01, 0.05) * (fx_dark * edge2 * 0.45);
    }
    if fx_deep > 0.005 {
        let deep_tint = vec3(0.88, 1.12, 1.18);
        lit = mix(lit, lit * deep_tint + vec3(0.0, 0.05, 0.08), fx_deep * 0.45);
    }
    if fx_sepia > 0.005 {
        let sep = vec3(
            dot(lit, vec3(0.393, 0.769, 0.189)),
            dot(lit, vec3(0.349, 0.686, 0.168)),
            dot(lit, vec3(0.272, 0.534, 0.131)),
        );
        lit = mix(lit, sep, fx_sepia);
    }
    if fx_scan > 0.005 {
        // Field Guide HDR scanner reticle & sweep pulse (`fieldguide_scan_block` / `fieldguide_scan_entity`)
        let ring = exp(-pow((edge - (0.18 + fx_scan * 0.25)) * 18.0, 2.0));
        let sweep = 0.5 + 0.5 * sin(in.uv.y * 180.0 - fx_time * 14.0);
        lit += vec3(0.06, 0.26, 0.20) * fx_scan * (ring * 0.65 + edge2 * 0.14 + sweep * 0.03);
    }
    return vec4(max(lit, vec3(0.0)), alpha);
}
