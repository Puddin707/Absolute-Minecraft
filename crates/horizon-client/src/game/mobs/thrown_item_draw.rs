//! `ThrownItemRenderer`: a thrown potion, experience bottle or content mod's thrown type drawn as
//! its item, facing the camera; or, for a thrown type a mod registered a renderer for
//! (`register_entity_renderers` or `register_projectile_visual`), drawn by that renderer instead.
use super::Game;
use horizon_assets::item_model::DisplayContext;
use horizon_client::{
    fast_hash::FxHashMap,
    mesher::Vertex,
    projectiles::{Projectile, ProjectileKind},
};
use std::borrow::Cow;
use std::sync::{OnceLock, RwLock};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::game) enum ProjectileRotation {
    /// No entity yaw/pitch rotation (only Astemir `(-1, -1, 1)` scale); e.g. `ec_ad:sculkraptor_spit`.
    None,
    /// Interpolated `yaw` around Y (`CommonRootOperations.PROJECTILE_ROTATION` / `therimoss_projectile`).
    Yaw,
    /// Interpolated `yaw` around Y and `pitch` around X for directional 3D projectiles.
    #[allow(dead_code)]
    YawPitch,
}

#[derive(Clone, Debug)]
pub(in crate::game) enum ProjectileVisual {
    /// Particle-only projectile (`NoopRenderer` in Java, e.g. `ec_ad:chorusoatl_spit`);
    /// suppresses the fallback `drawn_item()` billboard with 0 vertices.
    Noop,
    /// 3D `.astemirmodel` / `.json` entity model with atlas sprite and optional animation clip.
    Astemir {
        model: Cow<'static, str>,
        texture: Cow<'static, str>,
        anim: Option<Cow<'static, str>>,
        rotation: ProjectileRotation,
        scale: [f32; 3],
        offset: [f32; 3],
    },
}

static PROJECTILE_VISUALS: OnceLock<RwLock<FxHashMap<String, ProjectileVisual>>> = OnceLock::new();

fn projectile_visuals() -> &'static RwLock<FxHashMap<String, ProjectileVisual>> {
    PROJECTILE_VISUALS.get_or_init(|| {
        let mut map = FxHashMap::default();
        map.insert(
            "ec_ad:therimoss_projectile".to_owned(),
            ProjectileVisual::Astemir {
                model: Cow::Borrowed("ec_ad:therimoss_projectile"),
                texture: Cow::Borrowed("ec_ad:entity/projectiles/therimoss_projectile"),
                anim: Some(Cow::Borrowed("thrown")),
                rotation: ProjectileRotation::Yaw,
                scale: [1.0, 1.0, 1.0],
                offset: [0.0, 0.0, 0.0],
            },
        );
        map.insert(
            "ec_ad:sculkraptor_spit".to_owned(),
            ProjectileVisual::Astemir {
                model: Cow::Borrowed("ec_ad:sculkraptor_projectile"),
                texture: Cow::Borrowed("ec_ad:entity/projectiles/sculkraptor_projectile"),
                anim: Some(Cow::Borrowed("idle")),
                rotation: ProjectileRotation::None,
                scale: [1.0, 1.0, 1.0],
                offset: [0.0, 0.0, 0.0],
            },
        );
        map.insert("ec_ad:chorusoatl_spit".to_owned(), ProjectileVisual::Noop);
        RwLock::new(map)
    })
}

/// Registers or replaces a projectile's 3D Astemir or Noop visual by entity ID.
#[allow(dead_code)]
pub(in crate::game) fn register_projectile_visual(
    entity_id: impl Into<String>,
    visual: ProjectileVisual,
) {
    let mut guard = projectile_visuals()
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    guard.insert(entity_id.into(), visual);
}

fn lookup_projectile_visual(entity_id: &str) -> Option<ProjectileVisual> {
    let guard = projectile_visuals()
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    guard.get(entity_id).cloned()
}

fn lerp_angle(prev: f32, curr: f32, alpha: f32) -> f32 {
    let diff = (curr - prev + 180.0).rem_euclid(360.0) - 180.0;
    prev + diff * alpha
}

fn resolve_entity_model_key(model_id: &str) -> (&str, String) {
    let (ns, rest) = model_id.split_once(':').unwrap_or(("minecraft", model_id));
    let rel = rest.strip_prefix("models/").unwrap_or(rest);
    if rel.contains('/') {
        (ns, rel.to_owned())
    } else {
        (ns, format!("entity/{rel}"))
    }
}

fn try_draw_noop(visual: &ProjectileVisual, out: &mut Vec<Vertex>) -> bool {
    if matches!(visual, ProjectileVisual::Noop) {
        let _ = out;
        true
    } else {
        false
    }
}

impl Game<'_> {
    /// Draws the thrown item projectile `a` at `at` (the frame's position; `c` the same relative
    /// to the camera), lit by `packed` as the entity pass packs it: true when it was one and is
    /// drawn.
    pub(super) fn thrown_item_geometry(
        &self,
        a: &Projectile,
        alpha: f64,
        at: [f64; 3],
        c: glam::Vec3,
        packed: u32,
        out: &mut Vec<Vertex>,
    ) -> bool {
        horizon_client::mobs::citadel::astemir::sync_resource_source(&self.pack.source);
        if let ProjectileKind::Thrown(t) = &a.kind {
            if let Some(resolved) = super::native_entity_renderers::thrown_renderer(t) {
                let partial = alpha as f32;
                let entity: mod_api::EntityRenderState =
                    mod_api::__private::built::EntityRenderState {
                        id: a.id,
                        partial,
                        age: a.age as f32 + partial,
                        yaw: a.previous_yaw + partial * (a.yaw - a.previous_yaw),
                        pitch: a.previous_pitch + partial * (a.pitch - a.previous_pitch),
                        living: None,
                    }
                    .into();
                let block = at.map(|x| x.floor() as i32);
                if self.mod_entity_renderer_geometry(
                    &resolved,
                    &entity,
                    c.as_dvec3(),
                    block,
                    packed,
                    out,
                ) {
                    return true;
                }
            }
            if let Some(visual) = lookup_projectile_visual(t.id) {
                if try_draw_noop(&visual, out) {
                    return true;
                }
                if let ProjectileVisual::Astemir {
                    model,
                    texture,
                    anim,
                    rotation,
                    scale,
                    offset,
                } = visual
                {
                    use horizon_client::mobs::citadel::astemir;
                    let Some(r) = self.gui.atlas.sprites.get(texture.as_ref()).copied() else {
                        return false;
                    };
                    let (ns, rel) = resolve_entity_model_key(model.as_ref());
                    let part = astemir::model_by_key(ns, &rel).or_else(|| {
                        (ns == "ec_ad" && rel == "entity/therimoss_projectile")
                            .then(astemir::therimoss_projectile_model)
                    });
                    let Some(part) = part else {
                        return false;
                    };
                    let mut poses = horizon_client::mobs::anim::Poses::new(&part);
                    astemir::apply_default_visibility(ns, &rel, &mut poses);
                    let partial = alpha as f32;
                    let age_sec = (a.age as f32 + partial) / 20.0;
                    if let Some(clip) = anim {
                        let mctx = astemir::MolangContext {
                            anim_time: age_sec,
                            life_time: age_sec,
                            ..Default::default()
                        };
                        if !astemir::apply_model_anim(
                            ns,
                            &rel,
                            clip.as_ref(),
                            age_sec,
                            1.0,
                            &mctx,
                            &mut poses,
                        ) && ns == "ec_ad"
                            && rel == "entity/therimoss_projectile"
                            && clip.as_ref() == "thrown"
                        {
                            astemir::anim_therimoss_projectile(age_sec, &mut poses);
                        }
                    }
                    let yaw = lerp_angle(a.previous_yaw, a.yaw, partial);
                    let pitch = lerp_angle(a.previous_pitch, a.pitch, partial);
                    let rot_mat = match rotation {
                        ProjectileRotation::None => glam::Mat4::IDENTITY,
                        ProjectileRotation::Yaw => glam::Mat4::from_rotation_y(yaw.to_radians()),
                        ProjectileRotation::YawPitch => {
                            glam::Mat4::from_rotation_y(yaw.to_radians())
                                * glam::Mat4::from_rotation_x(pitch.to_radians())
                        }
                    };
                    let base = glam::Mat4::from_translation(c + glam::Vec3::from_array(offset))
                        * rot_mat
                        * glam::Mat4::from_scale(glam::Vec3::new(-scale[0], -scale[1], scale[2]))
                        * glam::Mat4::from_translation(glam::Vec3::new(0.0, -1.501, 0.0));
                    let start = out.len();
                    horizon_client::mobs::render::draw(
                        &part,
                        base,
                        &poses,
                        [r.u0, r.v0, r.u1, r.v1],
                        0xFFFF_FFFF,
                        packed,
                        0,
                        out,
                    );
                    self.lit_entity(start..out.len());
                    return true;
                }
            }
        }
        let Some(stack) = a.drawn_item() else {
            return false;
        };
        let owner = super::item_draw::owner_at(at, 0.0, a.kind.id());
        let state = self.resolve_item(&stack, DisplayContext::Ground, Some(&owner), 0);
        let pose =
            glam::Mat4::from_translation(c) * glam::Mat4::from_quat(self.camera_orientation());
        self.submit_item_world(&state, pose, packed, out);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_projectile_visuals_are_seeded() {
        match lookup_projectile_visual("ec_ad:therimoss_projectile").unwrap() {
            ProjectileVisual::Astemir {
                model,
                anim,
                rotation,
                ..
            } => {
                assert_eq!(model.as_ref(), "ec_ad:therimoss_projectile");
                assert_eq!(anim.as_deref(), Some("thrown"));
                assert_eq!(rotation, ProjectileRotation::Yaw);
            }
            ProjectileVisual::Noop => panic!("expected Astemir visual"),
        }
        match lookup_projectile_visual("ec_ad:sculkraptor_spit").unwrap() {
            ProjectileVisual::Astemir {
                model,
                anim,
                rotation,
                ..
            } => {
                assert_eq!(model.as_ref(), "ec_ad:sculkraptor_projectile");
                assert_eq!(anim.as_deref(), Some("idle"));
                assert_eq!(rotation, ProjectileRotation::None);
            }
            ProjectileVisual::Noop => panic!("expected Astemir visual"),
        }
        let chorus = lookup_projectile_visual("ec_ad:chorusoatl_spit").unwrap();
        let mut out = Vec::new();
        assert!(try_draw_noop(&chorus, &mut out));
        assert!(out.is_empty());
    }

    #[test]
    fn register_projectile_visual_adds_custom_entry() {
        register_projectile_visual(
            "testmod:custom_bolt",
            ProjectileVisual::Astemir {
                model: Cow::Borrowed("testmod:bolt"),
                texture: Cow::Borrowed("testmod:entity/bolt"),
                anim: None,
                rotation: ProjectileRotation::YawPitch,
                scale: [1.5, 1.5, 1.5],
                offset: [0.0, 0.1, 0.0],
            },
        );
        match lookup_projectile_visual("testmod:custom_bolt").unwrap() {
            ProjectileVisual::Astemir {
                model,
                rotation,
                scale,
                ..
            } => {
                assert_eq!(model.as_ref(), "testmod:bolt");
                assert_eq!(rotation, ProjectileRotation::YawPitch);
                assert_eq!(scale, [1.5, 1.5, 1.5]);
            }
            ProjectileVisual::Noop => panic!("expected Astemir visual"),
        }
    }

    #[test]
    fn lerp_angle_wraps_across_180_boundary() {
        let mid_pos = lerp_angle(170.0, -170.0, 0.5);
        assert!((mid_pos - 180.0).abs() < 1e-4, "got {mid_pos}");
        let mid_neg = lerp_angle(-170.0, 170.0, 0.5);
        assert!((mid_neg - (-180.0)).abs() < 1e-4, "got {mid_neg}");
        let unchanged = lerp_angle(45.0, 45.0, 0.25);
        assert!((unchanged - 45.0).abs() < 1e-4);
    }

    #[test]
    fn noop_visual_emits_zero_vertices_and_succeeds() {
        let chorus = lookup_projectile_visual("ec_ad:chorusoatl_spit").unwrap();
        let therimoss = lookup_projectile_visual("ec_ad:therimoss_projectile").unwrap();
        let mut out: Vec<Vertex> = Vec::new();
        assert!(try_draw_noop(&chorus, &mut out));
        assert!(out.is_empty());
        assert!(!try_draw_noop(&therimoss, &mut out));
        assert!(out.is_empty());
    }
}
