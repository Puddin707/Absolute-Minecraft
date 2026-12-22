//! Grassier Grass 1:1 WGSL shader contract (`grass_blades.vsh`/`.fsh` & `grass_plant.vsh`/`.fsh`).
//!
//! Mirrors `GrassShaderUniforms.write()` std140 uniform block layout (`GrassInfo`) and exports
//! the WGSL shader source for wgpu render passes while keeping HDR light above paper white.

use bytemuck::{Pod, Zeroable};

/// WGSL source porting `core/grass_blades.{vsh,fsh}` and `core/grass_plant.{vsh,fsh}` 1:1.
pub const GRASS_BLADES_WGSL: &str = include_str!("grass_blades.wgsl");

/// One blade vertex in Java's `GrassRenderType.GRASS_FORMAT` (32 bytes):
/// `Position RGB32_FLOAT`, `Color RGBA8_UNORM`, `UV0 RG32_FLOAT`, `UV2 RG16_SINT`,
/// `Normal RGBA8_SNORM`. Colour alpha packs the side bit, height class and angle
/// bucket; normal xy are the world noise coordinates and z the blade height.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct GrassBladeVertex {
    pub position: [f32; 3],
    pub color: [u8; 4],
    pub uv0: [f32; 2],
    pub uv2: [i16; 2],
    pub normal: [i8; 4],
}

impl GrassBladeVertex {
    pub const STRIDE: u64 = std::mem::size_of::<Self>() as u64;
    /// The vertex attributes the ported WGSL declares at locations 0 to 4.
    pub const ATTRIBUTES: [wgpu::VertexAttribute; 5] = wgpu::vertex_attr_array![
        0 => Float32x3,
        1 => Unorm8x4,
        2 => Float32x2,
        3 => Sint16x2,
        4 => Snorm8x4
    ];
    pub fn layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: Self::STRIDE,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &Self::ATTRIBUTES,
        }
    }
    /// `Color.a` as Java's CPU bakes it: one side bit (`128`), two height-class bits
    /// (`* 32`) and five angle-bucket bits. The shader recovers them with
    /// [`Self::unpack_alpha`].
    pub fn pack_alpha(right_side: bool, height_class: u8, angle_bucket: u8) -> u8 {
        u8::from(right_side) * 128 + height_class.min(3) * 32 + angle_bucket.min(31)
    }

    /// The shader's decode of `Color.a` (`floor(a * 255 + 0.5)`): side, height class,
    /// angle bucket.
    pub fn unpack_alpha(color_alpha: f32) -> (bool, u8, u8) {
        let packed = (color_alpha * 255.0 + 0.5).floor() as i32;
        let right = packed >= 128;
        let rest = packed - i32::from(right) * 128;
        let height_class = rest / 32;
        let angle_bucket = rest - height_class * 32;
        (right, height_class as u8, angle_bucket as u8)
    }

    /// A `Snorm8` byte, as the GPU decodes it (`max(v / 127, -1)`).
    pub fn snorm8(value: f32) -> i8 {
        (value.clamp(-1.0, 1.0) * 127.0).round() as i8
    }

    /// `Normal.xy`: the world noise coordinate (`0..1`) as signed normalized bytes,
    /// which the shader turns back with `* 0.5 + 0.5`.
    pub fn noise_coord_bytes(coord: [f32; 2]) -> [i8; 2] {
        [
            Self::snorm8(coord[0] * 2.0 - 1.0),
            Self::snorm8(coord[1] * 2.0 - 1.0),
        ]
    }

    /// `UV2`: the lightmap coordinate, 16 per light level (0 to 240).
    pub fn light_uv(block: u8, sky: u8) -> [i16; 2] {
        [i16::from(block.min(15)) * 16, i16::from(sky.min(15)) * 16]
    }

    /// Pushes one blade quad (four vertices, counter-clockwise from the side it faces) with
    /// Java's attribute packing: per-corner tint, packed light, noise coordinate and
    /// height, and the blade identity in the colour's alpha.
    #[allow(clippy::too_many_arguments)]
    pub fn push_quad(
        out: &mut Vec<Self>,
        corners: [[f32; 3]; 4],
        uvs: [[f32; 2]; 4],
        tints: [[f32; 3]; 4],
        light: [u8; 2],
        noise_coord: [f32; 2],
        height: f32,
        right_side: bool,
        height_class: u8,
        angle_bucket: u8,
    ) {
        let alpha = Self::pack_alpha(right_side, height_class, angle_bucket);
        let noise = Self::noise_coord_bytes(noise_coord);
        let uv2 = Self::light_uv(light[0], light[1]);
        let normal = [
            noise[0],
            noise[1],
            Self::snorm8(height.clamp(0.0, 1.0) * 2.0 - 1.0),
            0,
        ];
        let color_byte = |c: f32| (c.clamp(0.0, 1.0) * 255.0).round() as u8;
        for i in 0..4 {
            out.push(Self {
                position: corners[i],
                color: [
                    color_byte(tints[i][0]),
                    color_byte(tints[i][1]),
                    color_byte(tints[i][2]),
                    alpha,
                ],
                uv0: uvs[i],
                uv2,
                normal,
            });
        }
    }

    /// Quad indices for a quad list: two triangles per four vertices.
    pub fn quad_indices(quads: u32) -> Vec<u32> {
        let mut indices = Vec::with_capacity(quads as usize * 6);
        for q in 0..quads {
            let o = q * 4;
            indices.extend([o, o + 1, o + 2, o, o + 2, o + 3]);
        }
        indices
    }
}

/// The Grassier Grass pipeline: Java's `GRASS_PIPELINE`, which culls nothing, blends
/// translucently and depth-tests against the world.
/// Game-to-renderer Grassier data for this frame. Blade vertices are already section-local
/// positions shifted camera-relative; the shader's `model_offset` is zero. UVs sample the
/// packed HUD/block sprite atlas. The two RGBA textures are the height/clump noise and
/// world-locked trail field.
#[derive(Clone, Copy)]
pub struct GrassBladeFrameInput<'a> {
    pub vertices: &'a [GrassBladeVertex],
    pub uniform: GrassInfoUniform,
    pub noise_rgba: &'a [u8],
    pub noise_size: [u32; 2],
    pub trail_rgba: &'a [u8],
    pub shape_uv: [f32; 4],
}

pub struct GrassBladesPipeline {
    pub pipeline: wgpu::RenderPipeline,
    pub bind_group_layout: wgpu::BindGroupLayout,
}

impl GrassBladesPipeline {
    pub fn new(device: &wgpu::Device, color_format: wgpu::TextureFormat) -> Self {
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Grass blades bindings"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 6,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 7,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Grass blades shader"),
            source: wgpu::ShaderSource::Wgsl(GRASS_BLADES_WGSL.into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Grass blades layout"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            ..Default::default()
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Grass blades"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("grass_blades_vs"),
                compilation_options: Default::default(),
                buffers: &[Some(GrassBladeVertex::layout())],
            },
            primitive: wgpu::PrimitiveState {
                // Java builds GRASS_PIPELINE with `withCull(false)`.
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                // Horizon's world depth is reversed (`GreaterEqual`, far plane 0, near 1).
                // Translucent blades test against it but do not write it, like the vanilla
                // translucent terrain pass; otherwise early blade fragments hide later ones.
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("grass_blades_fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: color_format,
                    // Java: `BlendFunction.TRANSLUCENT`.
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        Self {
            pipeline,
            bind_group_layout,
        }
    }
}

/// The textures and sampler the blade shader reads: the style's shape sprite, the clump
/// noise, and the entity interaction trail.
pub struct GrassBladeTextures<'a> {
    pub shape: &'a wgpu::TextureView,
    pub noise: &'a wgpu::TextureView,
    pub trail: &'a wgpu::TextureView,
    /// The world's 16x16 lightmap, sampled at the vertices' `UV2`.
    pub lightmap: &'a wgpu::TextureView,
    pub sampler: &'a wgpu::Sampler,
}

/// Per-frame GPU state of the Grassier pass: the uniform, the blade vertices, their quad
/// indices and the bindings they draw with. Buffers are sized once and uploaded into.
pub struct GrassBladesFrame {
    pub pipeline: GrassBladesPipeline,
    pub uniform: wgpu::Buffer,
    pub bind_group: wgpu::BindGroup,
    pub vertices: wgpu::Buffer,
    pub indices: wgpu::Buffer,
    pub index_count: u32,
    pub vertex_capacity: u32,
}

impl GrassBladesFrame {
    /// Room for 65536 blade quads (262144 vertices, 393216 indices, about 8 MiB).
    pub const MAX_QUADS: u32 = 65536;

    pub fn new(
        device: &wgpu::Device,
        color_format: wgpu::TextureFormat,
        textures: &GrassBladeTextures<'_>,
    ) -> Self {
        let pipeline = GrassBladesPipeline::new(device, color_format);
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Grass blades uniform"),
            size: std::mem::size_of::<GrassInfoUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Grass blades resources"),
            layout: &pipeline.bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(textures.shape),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(textures.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(textures.noise),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(textures.trail),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::Sampler(textures.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: wgpu::BindingResource::TextureView(textures.lightmap),
                },
                wgpu::BindGroupEntry {
                    binding: 7,
                    resource: wgpu::BindingResource::Sampler(textures.sampler),
                },
            ],
        });
        let vertices = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Grass blades vertices"),
            size: Self::MAX_QUADS as u64 * 4 * GrassBladeVertex::STRIDE,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        // Indices never change: every frame draws quads in the same order.
        let indices = wgpu::util::DeviceExt::create_buffer_init(
            device,
            &wgpu::util::BufferInitDescriptor {
                label: Some("Grass blades quad indices"),
                contents: bytemuck::cast_slice(&GrassBladeVertex::quad_indices(Self::MAX_QUADS)),
                usage: wgpu::BufferUsages::INDEX,
            },
        );
        Self {
            pipeline,
            uniform,
            bind_group,
            vertices,
            indices,
            index_count: 0,
            vertex_capacity: Self::MAX_QUADS * 4,
        }
    }

    /// Uploads this frame's uniform and blade vertices, returning how many quads draw.
    pub fn upload(
        &mut self,
        queue: &wgpu::Queue,
        uniform: &GrassInfoUniform,
        vertices: &[GrassBladeVertex],
    ) -> u32 {
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(uniform));
        let taken = vertices.len().min(self.vertex_capacity as usize);
        if taken > 0 {
            queue.write_buffer(&self.vertices, 0, bytemuck::cast_slice(&vertices[..taken]));
        }
        self.index_count = (taken / 4 * 6) as u32;
        self.index_count / 6
    }

    /// Rebinds frame-varying texture views while keeping the pipeline and large GPU buffers.
    pub fn rebind_textures(&mut self, device: &wgpu::Device, textures: &GrassBladeTextures<'_>) {
        self.bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Grass blades resources"),
            layout: &self.pipeline.bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(textures.shape),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(textures.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(textures.noise),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(textures.trail),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::Sampler(textures.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: wgpu::BindingResource::TextureView(textures.lightmap),
                },
                wgpu::BindGroupEntry {
                    binding: 7,
                    resource: wgpu::BindingResource::Sampler(textures.sampler),
                },
            ],
        });
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        if self.index_count == 0 {
            return;
        }
        pass.set_pipeline(&self.pipeline.pipeline);
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..self.index_count, 0, 0..1);
    }
}

/// WGSL uniform block: the first five vec4s and eight pusher vec4s mirror Java's
/// `GrassInfo`; the remaining fields carry Minecraft's standard transforms/modulator and
/// Horizon's packed-atlas sprite crop for the same shader.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct GrassInfoUniform {
    /// `xy` = wind direction, `z` = flutter phase, `w` = plant bob phase.
    pub wind_params: [f32; 4],
    /// `xy` = noise scroll offset, `z` = noise scale (`0.8`), `w` = blade width multiplier.
    pub wind_params2: [f32; 4],
    /// `x` = segmented style (`1.0` / `0.0`), `y` = wind intensity, `z` = blade visual height, `w` = brightness.
    pub style_params: [f32; 4],
    /// `x` = gradient bottom, `y` = gradient top, `z` = gradient curve, `w` = height variation scale.
    pub gradient_params: [f32; 4],
    /// `xy` = trail-field origin reduced mod `NOISE_TILE` (`32.0`), `zw` = reserved.
    pub trail_params2: [f32; 4],
    /// `[0]` = `(trail_origin_x, trail_origin_z, trail_inv_world_size, trail_strength)`.
    pub entity_pushers: [[f32; 4]; 8],
    pub model_offset: [f32; 4],
    pub color_modulator: [f32; 4],
    pub proj_view: [[f32; 4]; 4],
    /// Shape sprite bounds `(u0, v0, u1, v1)` in the shared atlas. Grassier's
    /// Java pipeline binds the extracted sprite as a standalone texture; this field
    /// maps the same local shape UVs into Horizon's atlas.
    pub shape_uv: [f32; 4],
    /// `FogColor` (`x = rgb, w = alpha`) and the four fog distances
    /// (`FogEnvironmentalStart/End`, `FogRenderDistanceStart/End`).
    pub fog_color: [f32; 4],
    pub fog_distances: [f32; 4],
}

impl Default for GrassInfoUniform {
    fn default() -> Self {
        Self {
            wind_params: [1.0, 0.0, 0.0, 0.0],
            wind_params2: [0.0, 0.0, 0.8, 0.95],
            style_params: [0.0, 0.8, 0.3, 1.0],
            gradient_params: [0.8, 1.0, 1.9, 1.35],
            trail_params2: [0.0; 4],
            // `GrassShaderUniforms.write`: pusher 0 is the trail field, the rest are
            // parked far away so no other pusher samples it.
            entity_pushers: {
                let mut pushers = [[0.0; 4]; 8];
                for pusher in &mut pushers[1..] {
                    *pusher = [0.0, -4096.0, 0.0, 0.0];
                }
                pushers
            },
            model_offset: [0.0; 4],
            color_modulator: [1.0; 4],
            proj_view: [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ],
            shape_uv: [0.0, 0.0, 1.0, 1.0],
            fog_color: [0.0, 0.0, 0.0, 1.0],
            fog_distances: [0.0, 0.0, 0.0, 0.0],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The ported shader must be a valid WGSL module before a pipeline can be built from it.
    #[test]
    fn grass_blades_wgsl_parses_and_validates() {
        let module = naga::front::wgsl::parse_str(GRASS_BLADES_WGSL).expect("WGSL parses");
        let mut validator = naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        );
        validator.validate(&module).expect("WGSL validates");
    }

    /// Uniform layout: five Java `GrassInfo` vec4s, eight pushers, standard transform
    /// vec4s/matrix, atlas crop and fog parameters (all 16-byte slots).
    #[test]
    fn grass_info_uniform_is_std140_sized() {
        use std::mem::size_of;
        assert_eq!(
            size_of::<GrassInfoUniform>(),
            5 * 16 + 8 * 16 + 16 + 16 + 64 + 16 + 16 + 16
        );
        assert_eq!(std::mem::align_of::<GrassInfoUniform>(), 4);
        // Pusher 0 is the trail field; the others are parked, as Java writes them.
        let default = GrassInfoUniform::default();
        assert_eq!(default.entity_pushers[0], [0.0; 4]);
        assert!(
            default.entity_pushers[1..]
                .iter()
                .all(|pusher| *pusher == [0.0, -4096.0, 0.0, 0.0])
        );
    }

    /// The vertex is Java's 32-byte `GRASS_FORMAT`, and each attribute starts where its
    /// packed field ends.
    #[test]
    fn grass_blade_vertex_matches_java_format() {
        use std::mem::{offset_of, size_of};
        assert_eq!(size_of::<GrassBladeVertex>(), 32);
        assert_eq!(GrassBladeVertex::STRIDE, 32);
        assert_eq!(offset_of!(GrassBladeVertex, position), 0);
        assert_eq!(offset_of!(GrassBladeVertex, color), 12);
        assert_eq!(offset_of!(GrassBladeVertex, uv0), 16);
        assert_eq!(offset_of!(GrassBladeVertex, uv2), 24);
        assert_eq!(offset_of!(GrassBladeVertex, normal), 28);
        let formats: Vec<_> = GrassBladeVertex::ATTRIBUTES
            .iter()
            .map(|a| (a.offset, a.format))
            .collect();
        assert_eq!(
            formats,
            vec![
                (0, wgpu::VertexFormat::Float32x3),
                (12, wgpu::VertexFormat::Unorm8x4),
                (16, wgpu::VertexFormat::Float32x2),
                (24, wgpu::VertexFormat::Sint16x2),
                (28, wgpu::VertexFormat::Snorm8x4),
            ]
        );
    }

    /// The baked blade identity round-trips through the shader's own decode.
    #[test]
    fn packed_blade_alpha_round_trips() {
        for right in [false, true] {
            for class in 0..=2u8 {
                for bucket in [0u8, 1, 17, 30, 31] {
                    let packed = GrassBladeVertex::pack_alpha(right, class, bucket);
                    let alpha = f32::from(packed) / 255.0;
                    assert_eq!(
                        GrassBladeVertex::unpack_alpha(alpha),
                        (right, class, bucket),
                        "packed {packed}"
                    );
                }
            }
        }
        // Out-of-range values clamp to the field's bit width.
        assert_eq!(GrassBladeVertex::pack_alpha(true, 9, 99), 128 + 3 * 32 + 31);
    }

    /// Noise coordinates survive the snorm8 round trip within one byte step, and the
    /// lightmap coordinate is 16 per level.
    #[test]
    fn vertex_attribute_packing_matches_the_shader_decode() {
        for (x, y) in [(0.0_f32, 1.0_f32), (0.25, 0.75), (0.5, 0.5)] {
            let packed = GrassBladeVertex::noise_coord_bytes([x, y]);
            let decode = |b: i8| (f32::from(b) / 127.0) * 0.5 + 0.5;
            assert!((decode(packed[0]) - x).abs() < 0.01);
            assert!((decode(packed[1]) - y).abs() < 0.01);
        }
        assert_eq!(GrassBladeVertex::snorm8(0.0), 0);
        assert_eq!(GrassBladeVertex::snorm8(1.0), 127);
        assert_eq!(GrassBladeVertex::snorm8(-1.0), -127);
        assert_eq!(GrassBladeVertex::light_uv(0, 15), [0, 240]);
        assert_eq!(GrassBladeVertex::light_uv(15, 0), [240, 0]);
        assert_eq!(GrassBladeVertex::light_uv(20, 20), [240, 240]);
    }

    /// One pushed quad carries every attribute the shader reads back.
    #[test]
    fn pushed_quad_packs_the_shader_inputs() {
        let mut out = Vec::new();
        GrassBladeVertex::push_quad(
            &mut out,
            [
                [-1.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [1.0, 1.0, 0.0],
                [-1.0, 1.0, 0.0],
            ],
            [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            [
                [1.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
                [0.0, 1.0, 0.0],
            ],
            [7, 15],
            [0.25, 0.75],
            0.5,
            true,
            2,
            9,
        );
        assert_eq!(out.len(), 4);
        let first = out[0];
        assert_eq!(first.position, [-1.0, 0.0, 0.0]);
        assert_eq!(
            first.color,
            [255, 0, 0, GrassBladeVertex::pack_alpha(true, 2, 9)]
        );
        assert_eq!(first.uv2, [112, 240]);
        assert_eq!(first.uv0, [0.0, 0.0]);
        let decode_alpha = f32::from(first.color[3]) / 255.0;
        assert_eq!(GrassBladeVertex::unpack_alpha(decode_alpha), (true, 2, 9));
        let decode_noise = |b: i8| (f32::from(b) / 127.0) * 0.5 + 0.5;
        assert!((decode_noise(first.normal[0]) - 0.25).abs() < 0.01);
        assert!((decode_noise(first.normal[1]) - 0.75).abs() < 0.01);
        let height = (f32::from(first.normal[2]) / 127.0) * 0.5 + 0.5;
        assert!((height - 0.5).abs() < 0.01);
        assert_eq!(
            out[2].color,
            [0, 255, 0, GrassBladeVertex::pack_alpha(true, 2, 9)]
        );
    }

    /// Quads become two triangles each in the same winding Java's QUADS topology uses.
    #[test]
    fn quad_indices_turn_quads_into_triangles() {
        assert_eq!(
            GrassBladeVertex::quad_indices(2),
            vec![0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7]
        );
        assert!(GrassBladeVertex::quad_indices(0).is_empty());
    }

    fn test_device() -> Option<(wgpu::Device, wgpu::Queue)> {
        let instance = wgpu::Instance::default();
        let adapter =
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
                .ok()?;
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).ok()
    }

    /// The ported pipeline builds on a real device, so its WGSL, bindings and vertex
    /// layout agree with the backend.
    #[test]
    fn grass_blades_pipeline_builds_on_a_device() {
        let Some((device, _queue)) = test_device() else {
            return;
        };
        let _pipeline = GrassBladesPipeline::new(&device, wgpu::TextureFormat::Rgba8UnormSrgb);
    }

    /// A frame uploads one quad and draws it indexed into a target without a validation
    /// error: the vertex layout, bind group and pipeline all agree at draw time.
    #[test]
    fn grass_blades_frame_draws_a_quad() {
        let Some((device, queue)) = test_device() else {
            return;
        };
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let texture = |format| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d {
                    width: 2,
                    height: 2,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            })
        };
        let shape = texture(format);
        let noise = texture(wgpu::TextureFormat::Rgba8Unorm);
        let trail = texture(wgpu::TextureFormat::Rgba8Unorm);
        let lightmap = texture(wgpu::TextureFormat::Rgba8Unorm);
        let target = texture(format);
        let depth = texture(wgpu::TextureFormat::Depth32Float);
        let shape = shape.create_view(&Default::default());
        let noise = noise.create_view(&Default::default());
        let trail = trail.create_view(&Default::default());
        let lightmap = lightmap.create_view(&Default::default());
        let target = target.create_view(&Default::default());
        let depth = depth.create_view(&Default::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let mut frame = GrassBladesFrame::new(
            &device,
            format,
            &GrassBladeTextures {
                shape: &shape,
                noise: &noise,
                trail: &trail,
                lightmap: &lightmap,
                sampler: &sampler,
            },
        );
        let vertex = GrassBladeVertex {
            position: [0.0, 0.0, 0.0],
            color: [255; 4],
            uv0: [0.0, 0.0],
            uv2: [0, 240],
            normal: [0; 4],
        };
        let quads = frame.upload(
            &queue,
            &GrassInfoUniform::default(),
            &[vertex, vertex, vertex, vertex],
        );
        assert_eq!(quads, 1);
        let errors = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &target,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            frame.draw(&mut pass);
        }
        queue.submit(Some(encoder.finish()));
        assert!(
            pollster::block_on(errors.pop()).is_none(),
            "the grass draw is valid"
        );
    }
}
