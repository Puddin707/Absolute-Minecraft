// 1:1 HDR-safe WGSL port of Ice and Fire (Fabric) shaders:
//   - `assets/iceandfire/shaders/core/rendertype_dread_portal.{vsh,fsh}` (`IafRenderType.dreadPortal`)
//   - `assets/iceandfire/shaders/post/siren.json` (`ClientProxy` Siren charm post-process pass)
//
// Preserves HDR headroom (docs/hdr-passes.md): never clamps world light output RGB to 1.0.

const DEG_TO_RAD: f32 = 0.017453292519943295;

struct IafShaderUniform {
    proj_view: mat4x4<f32>,
    /// x = game_time, y = end_portal_layers (default 15.0), z = siren_intensity (0..1), w = saturation (0.8)
    params: vec4<f32>,
    /// `siren.json` blit `ColorModulate`: [1.0, 0.8, 0.8, 1.0]
    color_modulate: vec4<f32>,
    /// `siren.json` `RedMatrix` [1.0, 1.0, 1.0, 0.0]
    red_matrix: vec4<f32>,
    /// `siren.json` `GreenMatrix` [0.4, 0.4, 0.4, 0.0]
    green_matrix: vec4<f32>,
    /// `siren.json` `BlueMatrix` [0.6, 0.6, 0.6, 0.0]
    blue_matrix: vec4<f32>,
};

@group(0) @binding(0) var<uniform> iaf_u: IafShaderUniform;
@group(0) @binding(1) var sampler0_tex: texture_2d<f32>;
@group(0) @binding(2) var sampler1_tex: texture_2d<f32>;
@group(0) @binding(3) var linear_samp: sampler;

struct DreadPortalVertIn {
    @location(0) position: vec3<f32>,
    @location(1) color: vec4<f32>,
};

struct DreadPortalVertOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) tex_proj0: vec4<f32>,
    @location(1) vertex_color: vec4<f32>,
};

fn projection_from_position(pos: vec4<f32>) -> vec4<f32> {
    var proj = pos * 0.5;
    proj = vec4<f32>(proj.x + proj.w, proj.y + proj.w, pos.z, pos.w);
    return proj;
}

@vertex
fn dread_portal_vs(v: DreadPortalVertIn) -> DreadPortalVertOut {
    var out: DreadPortalVertOut;
    let clip = iaf_u.proj_view * vec4<f32>(v.position, 1.0);
    out.clip_pos = clip;
    out.tex_proj0 = projection_from_position(clip);
    out.vertex_color = v.color;
    return out;
}

fn mat2_rotate_z(rad: f32) -> mat2x2<f32> {
    let s = sin(rad);
    let c = cos(rad);
    return mat2x2<f32>(vec2<f32>(c, s), vec2<f32>(-s, c));
}

fn dread_portal_layer_uv(tex_proj: vec4<f32>, layer: f32, game_time: f32) -> vec2<f32> {
    // 1:1 `rendertype_dread_portal.fsh`: SCALE_TRANSLATE + translate + rotate_z + scale
    let w = max(abs(tex_proj.w), 1e-5);
    let base = tex_proj.xy / w;
    let scaled = base * 0.5 + vec2<f32>(0.25, 0.25);
    let translated = scaled + vec2<f32>(17.0 / layer, (2.0 + layer / 1.5) * (game_time * 1.5));
    let angle = ((layer * layer * 4321.0 + layer * 9.0) * 2.0) * DEG_TO_RAD;
    let scale = (4.5 - layer / 4.0) * 2.0;
    let rot = mat2_rotate_z(angle);
    return fract((rot * translated) * scale);
}

@fragment
fn rendertype_dread_portal_fs(in: DreadPortalVertOut) -> @location(0) vec4<f32> {
    let w = max(abs(in.tex_proj0.w), 1e-5);
    let base_uv = fract(in.tex_proj0.xy / w);
    let game_time = iaf_u.params.x;
    let layers = clamp(i32(iaf_u.params.y), 1, 16);

    var color = textureSample(sampler0_tex, linear_samp, base_uv)
        * vec4<f32>(in.vertex_color.rgb, 0.5);
    for (var i = 0; i < layers; i++) {
        let layer = f32(i + 1);
        let luv = dread_portal_layer_uv(in.tex_proj0, layer, game_time);
        let sample_c = textureSample(sampler1_tex, linear_samp, luv);
        color += sample_c * vec4<f32>(in.vertex_color.rgb, 1.0 / layer);
    }
    // Preserve HDR headroom (docs/hdr-passes.md): never clamp output RGB to 1.0.
    return vec4<f32>(max(color.rgb, vec3<f32>(0.0)), clamp(color.a, 0.0, 1.0));
}

// === `assets/iceandfire/shaders/post/siren.json` (HDR-safe Siren Song Post-Process) ===

struct FullscreenOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn siren_post_vs(@builtin(vertex_index) vid: u32) -> FullscreenOut {
    var out: FullscreenOut;
    let x = f32((vid & 1u) * 2u) * 2.0 - 1.0;
    let y = f32((vid & 2u)) * 2.0 - 1.0;
    out.clip_pos = vec4<f32>(x, y, 0.0, 1.0);
    out.uv = vec2<f32>(x * 0.5 + 0.5, 0.5 - y * 0.5);
    return out;
}

@fragment
fn siren_post_fs(in: FullscreenOut) -> @location(0) vec4<f32> {
    let src = textureSample(sampler0_tex, linear_samp, in.uv);
    let intensity = clamp(iaf_u.params.z, 0.0, 1.0);
    if (intensity <= 0.001) {
        return src;
    }
    // Pass 1: `color_convolve` (`RedMatrix=[1,1,1]`, `GreenMatrix=[0.4,0.4,0.4]`, `BlueMatrix=[0.6,0.6,0.6]`, `Saturation=0.8`)
    let r = dot(src.rgb, iaf_u.red_matrix.rgb) * (1.0 / 3.0);
    let g = dot(src.rgb, iaf_u.green_matrix.rgb) * (1.0 / 3.0);
    let b = dot(src.rgb, iaf_u.blue_matrix.rgb) * (1.0 / 3.0);
    let convolved = vec3<f32>(r, g, b);
    let luma = dot(convolved, vec3<f32>(0.3, 0.59, 0.11));
    let sat = mix(vec3<f32>(luma), convolved, iaf_u.params.w);
    // Pass 2: `blit` `ColorModulate=[1.0, 0.8, 0.8, 1.0]`
    let modulated = sat * iaf_u.color_modulate.rgb;
    let out_rgb = max(mix(src.rgb, modulated, intensity), vec3<f32>(0.0));
    return vec4<f32>(out_rgb, src.a);
}
