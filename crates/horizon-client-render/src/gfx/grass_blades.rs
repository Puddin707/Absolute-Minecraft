//! Grassier Grass 1:1 WGSL shader contract (`grass_blades.vsh`/`.fsh` & `grass_plant.vsh`/`.fsh`).
//!
//! Mirrors `GrassShaderUniforms.write()` std140 uniform block layout (`GrassInfo`) and exports
//! the WGSL shader source for wgpu render passes while keeping HDR light above paper white.

use bytemuck::{Pod, Zeroable};

/// WGSL source porting `core/grass_blades.{vsh,fsh}` and `core/grass_plant.{vsh,fsh}` 1:1.
pub const GRASS_BLADES_WGSL: &str = include_str!("grass_blades.wgsl");

/// Exact `std140` uniform block matching Java `GrassShaderUniforms.write()` (`GrassInfo`).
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
}

impl Default for GrassInfoUniform {
    fn default() -> Self {
        Self {
            wind_params: [1.0, 0.0, 0.0, 0.0],
            wind_params2: [0.0, 0.0, 0.8, 0.95],
            style_params: [0.0, 0.8, 0.3, 1.0],
            gradient_params: [0.8, 1.0, 1.9, 1.35],
            trail_params2: [0.0; 4],
            entity_pushers: [[0.0; 4]; 8],
            model_offset: [0.0; 4],
            color_modulator: [1.0; 4],
            proj_view: [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ],
        }
    }
}
