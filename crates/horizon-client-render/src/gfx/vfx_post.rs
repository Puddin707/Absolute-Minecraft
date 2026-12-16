//! Modded emissive `BloomPass` (half-res `Rgba16Float` separable Gaussian blur) and
//! 3D world-space `Shockwave` distortion post-pass (e.g. AstemirLib `SculksaurEffects`).
//!
//! Follows `docs/hdr-passes.md`:
//! - Runs before `Hdr::tonemap` on the world picture (`overlay_format`), never sees the HUD.
//! - Uses `Rgba16Float` targets for bloom so light above 1.0 is never clipped.
//! - When no `BLOOM_ENTITY` quads and no active `Shockwave`s exist in the frame, frees all
//!   intermediate GPU targets and skips every pass (zero cost, byte-identical for vanilla).

use super::{BLOOM_ENTITY, Vertex};
use glam::{DVec3, Mat4};
use std::sync::{Mutex, OnceLock};

/// HDR float format for bloom pyramid (`docs/hdr-passes.md` Rule 1: keep light above 1.0).
const BLOOM_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// Maximum concurrent 3D shockwaves rendered per frame.
pub const MAX_SHOCKWAVES: usize = 4;

/// Active full-screen HDR post-processing intensities (`ACInternalShaders`, `ClientProxy` post
/// chains: `irradiated`, `sugar_rush`, `darkness_incarnate` / Watcher blur, `deepsight`, `sepia`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ScreenPostEffect {
    pub irradiated: f32,
    pub sugar_rush: f32,
    pub darkness_incarnate: f32,
    pub deepsight: f32,
    pub sepia: f32,
    pub fieldguide_scan: f32,
    pub time_sec: f32,
}

impl ScreenPostEffect {
    #[inline]
    pub fn is_active(&self) -> bool {
        self.irradiated > 0.005
            || self.sugar_rush > 0.005
            || self.darkness_incarnate > 0.005
            || self.deepsight > 0.005
            || self.sepia > 0.005
            || self.fieldguide_scan > 0.005
    }
}

static SCREEN_POST_EFFECT: OnceLock<Mutex<ScreenPostEffect>> = OnceLock::new();

pub fn set_screen_post_effect(fx: ScreenPostEffect) {
    let lock = SCREEN_POST_EFFECT.get_or_init(|| Mutex::new(ScreenPostEffect::default()));
    if let Ok(mut guard) = lock.lock() {
        *guard = fx;
    }
}

pub(super) fn current_screen_post_effect() -> ScreenPostEffect {
    SCREEN_POST_EFFECT
        .get()
        .and_then(|l| l.lock().ok().map(|g| *g))
        .unwrap_or_default()
}

/// One active 3D world-space shockwave distortion (`SculksaurEffects.explosionFinalEvent`).
#[derive(Clone, Copy, Debug)]
pub struct Shockwave {
    /// World-space center in blocks (converted to camera-relative before upload).
    pub origin: [f64; 3],
    /// Current outer sphere radius in blocks (`0.0..=20.0`).
    pub radius: f32,
    /// Shell thickness in blocks (`3.5` in Java `SculksaurEffects`).
    pub thickness: f32,
    /// Distortion and wavefront shimmer strength (`0.0..=1.0`, `0.8` peak in Java).
    pub strength: f32,
    /// Linear RGB tint of the shockwave rim shimmer (e.g. `[0.0, 0.78, 0.85]` for Sculk).
    pub color: [f32; 3],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct ShockwaveUniform {
    inv_view_proj: [[f32; 4]; 4],
    view_proj: [[f32; 4]; 4],
    origins_radius: [[f32; 4]; MAX_SHOCKWAVES],
    params: [[f32; 4]; MAX_SHOCKWAVES],
    colors: [[f32; 4]; MAX_SHOCKWAVES],
    info: [f32; 4],
    screen_fx: [f32; 4],
    screen_fx2: [f32; 4],
}

struct BloomTargets {
    size: [u32; 2],
    source: wgpu::TextureView,
    blur_a: wgpu::TextureView,
    blur_b: wgpu::TextureView,
    from_source: wgpu::BindGroup,
    from_blur_a: wgpu::BindGroup,
    from_blur_b: wgpu::BindGroup,
}

struct ShockwaveTarget {
    size: [u32; 2],
    format: wgpu::TextureFormat,
    texture: wgpu::Texture,
    view: wgpu::TextureView,
}

pub(super) struct VfxPost {
    bloom_emit_depth: wgpu::RenderPipeline,
    bloom_emit_no_depth: wgpu::RenderPipeline,
    bloom_down: wgpu::RenderPipeline,
    bloom_blur_x: wgpu::RenderPipeline,
    bloom_blur_y: wgpu::RenderPipeline,
    bloom_composite: wgpu::RenderPipeline,
    bloom_layout: wgpu::BindGroupLayout,
    shockwave_pipeline: wgpu::RenderPipeline,
    shockwave_layout: wgpu::BindGroupLayout,
    shockwave_uniform: wgpu::Buffer,
    dummy_depth_view: wgpu::TextureView,
    bilinear: wgpu::Sampler,
    vertices: wgpu::Buffer,
    capacity: u64,
    scratch: Vec<Vertex>,
    world_bloom_quads: u32,
    hand_bloom_quads: u32,
    bloom_targets: Option<BloomTargets>,
    bloom_no_room: Option<[u32; 2]>,
    shockwave_target: Option<ShockwaveTarget>,
    shockwave_no_room: Option<[u32; 2]>,
    has_active_shockwaves: bool,
}

impl VfxPost {
    pub(super) fn new(
        device: &wgpu::Device,
        entity: (
            &wgpu::ShaderModule,
            &wgpu::PipelineLayout,
            &[Option<wgpu::VertexBufferLayout>],
        ),
        overlay_format: wgpu::TextureFormat,
    ) -> Self {
        let (entity_shader, entity_layout, entity_vertex) = entity;
        let additive_bloom_target = wgpu::ColorTargetState {
            format: BLOOM_FORMAT,
            blend: Some(wgpu::BlendState {
                color: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::One,
                    dst_factor: wgpu::BlendFactor::One,
                    operation: wgpu::BlendOperation::Add,
                },
                alpha: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::One,
                    dst_factor: wgpu::BlendFactor::One,
                    operation: wgpu::BlendOperation::Add,
                },
            }),
            write_mask: wgpu::ColorWrites::ALL,
        };
        let make_emit = |label: &str, depth: bool| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(entity_layout),
                vertex: wgpu::VertexState {
                    module: entity_shader,
                    entry_point: Some("vs_entity"),
                    compilation_options: Default::default(),
                    buffers: entity_vertex,
                },
                primitive: Default::default(),
                depth_stencil: depth.then_some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: Some(false),
                    depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: entity_shader,
                    entry_point: Some("fs_bloom_emit"),
                    compilation_options: Default::default(),
                    targets: &[Some(additive_bloom_target.clone())],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let bloom_emit_depth = make_emit("VfxPost bloom emit (depth)", true);
        let bloom_emit_no_depth = make_emit("VfxPost bloom emit (no depth)", false);

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Horizon VfxPost"),
            source: wgpu::ShaderSource::Wgsl(include_str!("vfx_post.wgsl").into()),
        });
        let tex_entry = |binding, filterable| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let sampler_entry = wgpu::BindGroupLayoutEntry {
            binding: 1,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        };
        let bloom_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("VfxPost bloom bindings"),
            entries: &[tex_entry(0, true), sampler_entry],
        });
        let bloom_pipe_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("VfxPost bloom pipeline layout"),
            bind_group_layouts: &[Some(&bloom_layout)],
            ..Default::default()
        });
        let make_post = |label: &str, entry: &str, layout: &wgpu::PipelineLayout, target| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_quad"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(target)],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let composite_target = wgpu::ColorTargetState {
            format: overlay_format,
            blend: Some(wgpu::BlendState {
                color: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::One,
                    dst_factor: wgpu::BlendFactor::One,
                    operation: wgpu::BlendOperation::Add,
                },
                alpha: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::Zero,
                    dst_factor: wgpu::BlendFactor::One,
                    operation: wgpu::BlendOperation::Add,
                },
            }),
            write_mask: wgpu::ColorWrites::COLOR,
        };
        let bloom_down = make_post(
            "VfxPost bloom down",
            "fs_bloom_down",
            &bloom_pipe_layout,
            BLOOM_FORMAT.into(),
        );
        let bloom_blur_x = make_post(
            "VfxPost bloom blur X",
            "fs_bloom_blur_x",
            &bloom_pipe_layout,
            BLOOM_FORMAT.into(),
        );
        let bloom_blur_y = make_post(
            "VfxPost bloom blur Y",
            "fs_bloom_blur_y",
            &bloom_pipe_layout,
            BLOOM_FORMAT.into(),
        );
        let bloom_composite = make_post(
            "VfxPost bloom composite",
            "fs_bloom_composite",
            &bloom_pipe_layout,
            composite_target,
        );

        let shockwave_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("VfxPost shockwave bindings"),
            entries: &[
                tex_entry(0, true),
                sampler_entry,
                tex_entry(2, false),
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let shockwave_pipe_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("VfxPost shockwave pipeline layout"),
                bind_group_layouts: &[Some(&shockwave_layout)],
                ..Default::default()
            });
        let shockwave_pipeline = make_post(
            "VfxPost shockwave",
            "fs_shockwave",
            &shockwave_pipe_layout,
            overlay_format.into(),
        );
        let shockwave_uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("VfxPost shockwave uniform"),
            size: std::mem::size_of::<ShockwaveUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let dummy_depth_view = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("VfxPost fallback depth"),
                size: wgpu::Extent3d {
                    width: 1,
                    height: 1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::R32Float,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default());
        let bilinear = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("VfxPost bilinear"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        Self {
            bloom_emit_depth,
            bloom_emit_no_depth,
            bloom_down,
            bloom_blur_x,
            bloom_blur_y,
            bloom_composite,
            bloom_layout,
            shockwave_pipeline,
            shockwave_layout,
            shockwave_uniform,
            dummy_depth_view,
            bilinear,
            vertices: Self::vertex_buffer(device, 256),
            capacity: 256,
            scratch: Vec::new(),
            world_bloom_quads: 0,
            hand_bloom_quads: 0,
            bloom_targets: None,
            bloom_no_room: None,
            shockwave_target: None,
            shockwave_no_room: None,
            has_active_shockwaves: false,
        }
    }

    fn vertex_buffer(device: &wgpu::Device, capacity: u64) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("VfxPost bloom vertices"),
            size: capacity * std::mem::size_of::<Vertex>() as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    /// Whether world-space bloom or 3D shockwaves need the full world depth buffer intact
    /// (i.e. before the first-person hand pass clears depth).
    pub(super) fn needs_world_depth(&self) -> bool {
        self.world_bloom_quads > 0 || self.has_active_shockwaves
    }

    /// Scans `entities`, `additive`, and `hand` for `BLOOM_ENTITY` quads, uploads them, and
    /// prepares GPU targets only when bloom, shockwaves, or screen post effects are active.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn prepare(
        &mut self,
        device: &wgpu::Device,
        uploads: &mut super::upload::Uploads,
        encoder: &mut wgpu::CommandEncoder,
        entities: &[Vertex],
        additive: &[Vertex],
        hand: &[Vertex],
        shockwaves: &[Shockwave],
        screen_fx: ScreenPostEffect,
        size: [u32; 2],
        shockwave_size: [u32; 2],
        shockwave_format: wgpu::TextureFormat,
    ) {
        self.scratch.clear();
        for src in [entities, additive] {
            for quad in src.chunks_exact(4) {
                if quad[0].layer & BLOOM_ENTITY != 0 {
                    self.scratch.extend_from_slice(quad);
                }
            }
        }
        self.world_bloom_quads = (self.scratch.len() / 4) as u32;
        for quad in hand.chunks_exact(4) {
            if quad[0].layer & BLOOM_ENTITY != 0 {
                self.scratch.extend_from_slice(quad);
            }
        }
        self.hand_bloom_quads = (self.scratch.len() / 4) as u32 - self.world_bloom_quads;

        if self.scratch.is_empty() {
            self.bloom_targets = None;
            self.bloom_no_room = None;
        } else {
            let needed = self.scratch.len() as u64;
            if needed > self.capacity {
                let capacity = needed.next_power_of_two();
                match super::frame_targets::made(device, super::frame_targets::Kind::Outline, || {
                    Self::vertex_buffer(device, capacity)
                }) {
                    Some(buf) => {
                        self.capacity = capacity;
                        self.vertices = buf;
                    }
                    None => {
                        self.world_bloom_quads = 0;
                        self.hand_bloom_quads = 0;
                        self.bloom_targets = None;
                    }
                }
            }
            if self.world_bloom_quads > 0 || self.hand_bloom_quads > 0 {
                uploads.buffer(
                    encoder,
                    &self.vertices,
                    0,
                    bytemuck::cast_slice(&self.scratch),
                );
                if !self.bloom_targets.as_ref().is_some_and(|t| t.size == size)
                    && self.bloom_no_room != Some(size)
                {
                    self.bloom_targets = None;
                    self.bloom_targets = super::frame_targets::made(
                        device,
                        super::frame_targets::Kind::Outline,
                        || self.make_bloom_targets(device, size),
                    );
                    self.bloom_no_room = self.bloom_targets.is_none().then_some(size);
                }
            }
        }

        self.has_active_shockwaves = !shockwaves.is_empty();
        if shockwaves.is_empty() && !screen_fx.is_active() {
            self.shockwave_target = None;
            self.shockwave_no_room = None;
        } else if !self
            .shockwave_target
            .as_ref()
            .is_some_and(|t| t.size == shockwave_size && t.format == shockwave_format)
            && self.shockwave_no_room != Some(shockwave_size)
        {
            self.shockwave_target = None;
            self.shockwave_target = super::frame_targets::made(
                device,
                super::frame_targets::Kind::Outline,
                || self.make_shockwave_target(device, shockwave_size, shockwave_format),
            );
            self.shockwave_no_room = self.shockwave_target.is_none().then_some(shockwave_size);
        }
    }

    fn make_bloom_targets(&self, device: &wgpu::Device, size: [u32; 2]) -> BloomTargets {
        let half = [(size[0] / 2).max(1), (size[1] / 2).max(1)];
        let mk = |label, sz: [u32; 2]| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d {
                        width: sz[0],
                        height: sz[1],
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: BLOOM_FORMAT,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        };
        let bg = |label, view: &wgpu::TextureView| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
                layout: &self.bloom_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.bilinear),
                    },
                ],
            })
        };
        let source = mk("VfxPost bloom source", size);
        let blur_a = mk("VfxPost bloom blur A", half);
        let blur_b = mk("VfxPost bloom blur B", half);
        let from_source = bg("VfxPost from source", &source);
        let from_blur_a = bg("VfxPost from blur A", &blur_a);
        let from_blur_b = bg("VfxPost from blur B", &blur_b);
        BloomTargets {
            size,
            source,
            blur_a,
            blur_b,
            from_source,
            from_blur_a,
            from_blur_b,
        }
    }

    fn make_shockwave_target(
        &self,
        device: &wgpu::Device,
        size: [u32; 2],
        format: wgpu::TextureFormat,
    ) -> ShockwaveTarget {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("VfxPost shockwave scene copy"),
            size: wgpu::Extent3d {
                width: size[0].max(1),
                height: size[1].max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        ShockwaveTarget {
            size,
            format,
            texture,
            view,
        }
    }

    /// Runs world-space `BloomPass` and (unless already executed on an offscreen `world_post`
    /// target) 3D `Shockwave` distortion BEFORE the hand pass clears world depth and BEFORE `Hdr::tonemap`.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_world(
        &self,
        device: &wgpu::Device,
        uploads: &mut super::upload::Uploads,
        encoder: &mut wgpu::CommandEncoder,
        target_texture: &wgpu::Texture,
        view_target: &wgpu::TextureView,
        depth: Option<&wgpu::TextureView>,
        entity_group: &wgpu::BindGroup,
        indices: &wgpu::Buffer,
        camera: DVec3,
        world_view_proj: Mat4,
        shockwaves: &[Shockwave],
        screen_fx: ScreenPostEffect,
        size: [u32; 2],
        run_shockwave: bool,
    ) {
        // 1. World emissive BloomPass (Sculksaur, Obsidiceratops, DinoEgg, 3P ScorchingHorn).
        if self.world_bloom_quads > 0
            && let Some(targets) = &self.bloom_targets
        {
            self.run_bloom(
                encoder,
                view_target,
                depth,
                entity_group,
                indices,
                targets,
                0,
                self.world_bloom_quads,
            );
        }

        // 2. 3D world-space Shockwave distortion + HDR ScreenPostEffect (`ACInternalShaders` / `ClientProxy`).
        if run_shockwave {
            self.draw_shockwave(
                device,
                uploads,
                encoder,
                target_texture,
                view_target,
                depth,
                camera,
                world_view_proj,
                shockwaves,
                screen_fx,
                size,
            );
        }
    }

    /// Runs the 3D depth-reconstructed Shockwave distortion + HDR ScreenPostEffect pass on a
    /// `COPY_SRC` world target (`world_post` on OpenGL/GLES swapchains, or the main target directly).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_shockwave(
        &self,
        device: &wgpu::Device,
        uploads: &mut super::upload::Uploads,
        encoder: &mut wgpu::CommandEncoder,
        target_texture: &wgpu::Texture,
        view_target: &wgpu::TextureView,
        depth: Option<&wgpu::TextureView>,
        camera: DVec3,
        world_view_proj: Mat4,
        shockwaves: &[Shockwave],
        screen_fx: ScreenPostEffect,
        size: [u32; 2],
    ) {
        if (!shockwaves.is_empty() || screen_fx.is_active())
            && target_texture
                .usage()
                .contains(wgpu::TextureUsages::COPY_SRC)
            && let Some(copy) = &self.shockwave_target
            && copy.size == size
        {
            let mut origins_radius = [[0.0f32; 4]; MAX_SHOCKWAVES];
            let mut params = [[0.0f32; 4]; MAX_SHOCKWAVES];
            let mut colors = [[0.0f32; 4]; MAX_SHOCKWAVES];
            let count = shockwaves.len().min(MAX_SHOCKWAVES);
            for (i, w) in shockwaves.iter().take(count).enumerate() {
                let rel = (DVec3::from(w.origin) - camera).as_vec3();
                origins_radius[i] = [rel.x, rel.y, rel.z, w.radius];
                params[i] = [w.thickness, w.strength, 0.0, 1.0];
                colors[i] = [w.color[0], w.color[1], w.color[2], 1.0];
            }
            let uniform = ShockwaveUniform {
                inv_view_proj: world_view_proj.inverse().to_cols_array_2d(),
                view_proj: world_view_proj.to_cols_array_2d(),
                origins_radius,
                params,
                colors,
                info: [
                    count as f32,
                    if depth.is_some() { 1.0 } else { 0.0 },
                    size[0].max(1) as f32 / size[1].max(1) as f32,
                    0.0,
                ],
                screen_fx: [
                    screen_fx.irradiated.clamp(0.0, 1.0),
                    screen_fx.sugar_rush.clamp(0.0, 1.0),
                    screen_fx.darkness_incarnate.clamp(0.0, 1.0),
                    screen_fx.deepsight.clamp(0.0, 1.0),
                ],
                screen_fx2: [
                    screen_fx.sepia.clamp(0.0, 1.0),
                    screen_fx.time_sec,
                    screen_fx.fieldguide_scan.clamp(0.0, 1.0),
                    0.0,
                ],
            };
            uploads.buffer(encoder, &self.shockwave_uniform, 0, bytemuck::bytes_of(&uniform));
            encoder.copy_texture_to_texture(
                target_texture.as_image_copy(),
                copy.texture.as_image_copy(),
                wgpu::Extent3d {
                    width: copy.size[0],
                    height: copy.size[1],
                    depth_or_array_layers: 1,
                },
            );
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("VfxPost shockwave group"),
                layout: &self.shockwave_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&copy.view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.bilinear),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(
                            depth.unwrap_or(&self.dummy_depth_view),
                        ),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: self.shockwave_uniform.as_entire_binding(),
                    },
                ],
            });
            let attachments = [Some(wgpu::RenderPassColorAttachment {
                view: view_target,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })];
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("VfxPost 3D shockwave"),
                color_attachments: &attachments,
                ..Default::default()
            });
            pass.set_pipeline(&self.shockwave_pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..3, 0..1);
        }
    }

    /// Runs first-person hand `BloomPass` (`ScorchingHornAttachable`) after the hand pass and
    /// before `Hdr::tonemap`.
    pub(super) fn draw_hand_bloom(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        view_target: &wgpu::TextureView,
        hand_group: &wgpu::BindGroup,
        indices: &wgpu::Buffer,
    ) {
        if self.hand_bloom_quads > 0
            && let Some(targets) = &self.bloom_targets
        {
            self.run_bloom(
                encoder,
                view_target,
                None,
                hand_group,
                indices,
                targets,
                self.world_bloom_quads,
                self.hand_bloom_quads,
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn run_bloom(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        view_target: &wgpu::TextureView,
        depth: Option<&wgpu::TextureView>,
        bind_group: &wgpu::BindGroup,
        indices: &wgpu::Buffer,
        targets: &BloomTargets,
        first_quad: u32,
        quad_count: u32,
    ) {
        // 1. Render tagged BLOOM_ENTITY quads into Rgba16Float bloom source (depth-tested if world).
        {
            let attachments = [Some(wgpu::RenderPassColorAttachment {
                view: &targets.source,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })];
            let depth_attachment = depth.map(|view| wgpu::RenderPassDepthStencilAttachment {
                view,
                depth_ops: None,
                stencil_ops: None,
            });
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("VfxPost bloom source"),
                color_attachments: &attachments,
                depth_stencil_attachment: depth_attachment,
                ..Default::default()
            });
            pass.set_pipeline(if depth.is_some() {
                &self.bloom_emit_depth
            } else {
                &self.bloom_emit_no_depth
            });
            pass.set_bind_group(0, bind_group, &[]);
            pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.set_vertex_buffer(0, self.vertices.slice(..));
            pass.draw_indexed(0..quad_count * 6, (first_quad * 4) as i32, 0..1);
        }

        let run_quad = |encoder: &mut wgpu::CommandEncoder,
                        label: &str,
                        pipeline: &wgpu::RenderPipeline,
                        group: &wgpu::BindGroup,
                        dst: &wgpu::TextureView,
                        clear: bool| {
            let attachments = [Some(wgpu::RenderPassColorAttachment {
                view: dst,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: if clear {
                        wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT)
                    } else {
                        wgpu::LoadOp::Load
                    },
                    store: wgpu::StoreOp::Store,
                },
            })];
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some(label),
                color_attachments: &attachments,
                ..Default::default()
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
        };

        // 2. Half-res downsample + two-pass wide Gaussian blur (H + V twice for velvety halo).
        run_quad(
            encoder,
            "VfxPost bloom down",
            &self.bloom_down,
            &targets.from_source,
            &targets.blur_a,
            true,
        );
        for _ in 0..2 {
            run_quad(
                encoder,
                "VfxPost bloom blur X",
                &self.bloom_blur_x,
                &targets.from_blur_a,
                &targets.blur_b,
                true,
            );
            run_quad(
                encoder,
                "VfxPost bloom blur Y",
                &self.bloom_blur_y,
                &targets.from_blur_b,
                &targets.blur_a,
                true,
            );
        }

        // 3. Additive composite onto the world/overlay target before tonemapping.
        run_quad(
            encoder,
            "VfxPost bloom composite",
            &self.bloom_composite,
            &targets.from_blur_a,
            view_target,
            false,
        );
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn vfx_post_wgsl_translates_to_hlsl_and_glsl() {
        let src = include_str!("vfx_post.wgsl");
        let module = naga::front::wgsl::parse_str(src).expect("parse vfx_post.wgsl");
        let info = naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .expect("validate vfx_post.wgsl");
        for entry in &module.entry_points {
            let mut hlsl = String::new();
            naga::back::hlsl::Writer::new(
                &mut hlsl,
                &naga::back::hlsl::Options::default(),
                &naga::back::hlsl::PipelineOptions {
                    entry_point: Some((entry.stage, entry.name.clone())),
                },
            )
            .write(&module, &info, None)
            .unwrap_or_else(|e| panic!("HLSL {}: {e}", entry.name));
            assert!(!hlsl.is_empty());

            let mut glsl = String::new();
            naga::back::glsl::Writer::new(
                &mut glsl,
                &module,
                &info,
                &naga::back::glsl::Options {
                    version: naga::back::glsl::Version::Desktop(330),
                    ..Default::default()
                },
                &naga::back::glsl::PipelineOptions {
                    shader_stage: entry.stage,
                    entry_point: entry.name.clone(),
                    multiview: None,
                },
                Default::default(),
            )
            .and_then(|mut w| w.write())
            .unwrap_or_else(|e| panic!("GLSL 330 {}: {e}", entry.name));
            assert!(!glsl.is_empty());
        }
    }
}
