//! 1:1 GPU uniform contract & WGSL shader module for **Ice and Fire** (`iceandfire`).
//!
//! Mirrors `IafRenderType` (`rendertype_dread_portal.{vsh,fsh}`) and `assets/iceandfire/shaders/post/siren.json`.

/// Embedded HDR-safe WGSL source for Ice and Fire Dread Portal & Siren Charm shaders.
pub const IAF_SHADERS_WGSL: &str = include_str!("iaf_shaders.wgsl");

/// `std140` uniform block matching `struct IafShaderUniform` in `iaf_shaders.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct IafShaderUniform {
    pub proj_view: [[f32; 4]; 4],
    /// `[game_time, end_portal_layers, siren_intensity, saturation]`
    pub params: [f32; 4],
    /// `siren.json` blit `ColorModulate`: `[1.0, 0.8, 0.8, 1.0]`
    pub color_modulate: [f32; 4],
    /// `siren.json` `RedMatrix`
    pub red_matrix: [f32; 4],
    /// `siren.json` `GreenMatrix`
    pub green_matrix: [f32; 4],
    /// `siren.json` `BlueMatrix`
    pub blue_matrix: [f32; 4],
}

impl Default for IafShaderUniform {
    fn default() -> Self {
        Self {
            proj_view: glam::Mat4::IDENTITY.to_cols_array_2d(),
            params: [0.0, 15.0, 0.0, 0.8],
            color_modulate: [1.0, 0.8, 0.8, 1.0],
            red_matrix: [1.0, 1.0, 1.0, 0.0],
            green_matrix: [0.4, 0.4, 0.4, 0.0],
            blue_matrix: [0.6, 0.6, 0.6, 0.0],
        }
    }
}
