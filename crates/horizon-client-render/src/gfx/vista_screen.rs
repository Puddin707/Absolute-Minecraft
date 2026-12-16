//! 1:1 GPU uniform contract & WGSL shader module for **Vista** (`vista`).
//!
//! Mirrors `VistaRenderTypes` (`vista_camera_view`, `vista_mirror_material`, `vista_noise`,
//! `vista_projected_image`, `vista_projector_beam`, `wave_gate`) and `crt_effects.glsl`.

/// Embedded WGSL source for all Vista screen, mirror, projector, static noise, and wave gate shaders.
pub const VISTA_SCREEN_WGSL: &str = include_str!("vista_screen.wgsl");

/// `std140` uniform block matching `struct VistaScreenUniform` in `vista_screen.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct VistaScreenUniform {
    pub proj_view: [[f32; 4]; 4],
    pub color_modulator: [f32; 4],
    pub fog_color: [f32; 4],
    /// `[game_time, noise_intensity, fade_animation, vignette_intensity]`
    pub crt_params: [f32; 4],
    /// `[sprite_dim_u, sprite_dim_v, triads_per_pixel_x, triads_per_pixel_y]`
    pub sprite_triads: [f32; 4],
    /// `[smear, enable_energy_normalize, overlay_index, distortion]`
    pub screen_knobs: [f32; 4],
    /// `[tiles_x, tiles_y, mirror_fade, projector_intensity]`
    pub grid_params: [f32; 4],
    /// `[lens_near, lens_far, lens_focus, beam_strength]`
    pub projector_params: [f32; 4],
    /// `[fog_start, fog_end, picture_scale_x, picture_scale_y]`
    pub fog_pic: [f32; 4],
}

impl Default for VistaScreenUniform {
    fn default() -> Self {
        Self {
            proj_view: glam::Mat4::IDENTITY.to_cols_array_2d(),
            color_modulator: [1.0, 1.0, 1.0, 1.0],
            fog_color: [0.75, 0.85, 1.0, 1.0],
            crt_params: [0.0, 0.0, 0.0, 1.0],
            sprite_triads: [1.0, 1.0, 1.37, 1.37],
            screen_knobs: [1.0, 1.0, 0.0, 0.08],
            grid_params: [1.0, 1.0, 1.0, 0.6],
            projector_params: [0.1, 28.0, 8.0, 0.08],
            fog_pic: [64.0, 192.0, 1.0, 1.0],
        }
    }
}
