//! Citadel 3D models & exact keyframe/limb animations for Alex's Mobs Pack 1
//! (Rattlesnake, Fly, Raccoon, Bald Eagle, Jerboa, Cockroach, Blue Jay, Blobfish,
//! Crimson Mosquito, plus Frontier Cap & Cockroach Sombrero armor meshes).

use super::{
    BoxBuilder, ModelAnimator, Poses, State, add_box, anim_progress, bob, chain_swing, face_target,
    flap, lerp, progress_position_prev, progress_rotation_prev, rad, swing, walk,
};
use crate::mobs::{Mob, Part};
use std::f32::consts::{FRAC_PI_2, FRAC_PI_6, PI};
use std::sync::OnceLock;

pub fn is_pack1_citadel_type(id: &str) -> bool {
    matches!(
        id,
        "alexsmobs:rattlesnake"
            | "alexsmobs:fly"
            | "alexsmobs:raccoon"
            | "alexsmobs:bald_eagle"
            | "alexsmobs:jerboa"
            | "alexsmobs:cockroach"
            | "alexsmobs:blue_jay"
            | "alexsmobs:blobfish"
            | "alexsmobs:crimson_mosquito"
    )
}

pub fn override_dimensions_pack1(id: &str) -> Option<(f64, f64, f64)> {
    match id {
        "alexsmobs:rattlesnake" => Some((0.95, 0.35, 0.25)),
        "alexsmobs:fly" => Some((0.35, 0.35, 0.22)),
        "alexsmobs:raccoon" => Some((0.8, 0.9, 0.72)),
        "alexsmobs:bald_eagle" => Some((0.5, 0.95, 0.8)),
        "alexsmobs:jerboa" => Some((0.5, 0.5, 0.35)),
        "alexsmobs:cockroach" => Some((0.7, 0.3, 0.2)),
        "alexsmobs:blue_jay" => Some((0.5, 0.6, 0.45)),
        "alexsmobs:blobfish" => Some((0.7, 0.45, 0.3)),
        "alexsmobs:crimson_mosquito" => Some((1.25, 1.15, 0.85)),
        _ => None,
    }
}

pub fn model(id: &str) -> Option<std::sync::Arc<Part>> {
    static RATTLESNAKE: OnceLock<std::sync::Arc<Part>> = OnceLock::new();
    static FLY: OnceLock<std::sync::Arc<Part>> = OnceLock::new();
    static RACCOON: OnceLock<std::sync::Arc<Part>> = OnceLock::new();
    static BALD_EAGLE: OnceLock<std::sync::Arc<Part>> = OnceLock::new();
    static JERBOA: OnceLock<std::sync::Arc<Part>> = OnceLock::new();
    static COCKROACH: OnceLock<std::sync::Arc<Part>> = OnceLock::new();
    static BLUE_JAY: OnceLock<std::sync::Arc<Part>> = OnceLock::new();
    static BLOBFISH: OnceLock<std::sync::Arc<Part>> = OnceLock::new();
    static BLOBFISH_DEP: OnceLock<std::sync::Arc<Part>> = OnceLock::new();
    static CRIMSON_MOSQUITO: OnceLock<std::sync::Arc<Part>> = OnceLock::new();
    static SOMBRERO: OnceLock<std::sync::Arc<Part>> = OnceLock::new();

    match id {
        "alexsmobs:rattlesnake" => Some(
            RATTLESNAKE
                .get_or_init(|| build_rattlesnake_model().into())
                .clone(),
        ),
        "alexsmobs:fly" => Some(FLY.get_or_init(|| build_fly_model().into()).clone()),
        "alexsmobs:raccoon" => Some(RACCOON.get_or_init(|| build_raccoon_model().into()).clone()),
        "alexsmobs:bald_eagle" => Some(
            BALD_EAGLE
                .get_or_init(|| build_bald_eagle_model().into())
                .clone(),
        ),
        "alexsmobs:jerboa" => Some(JERBOA.get_or_init(|| build_jerboa_model().into()).clone()),
        "alexsmobs:cockroach" => Some(
            COCKROACH
                .get_or_init(|| build_cockroach_model().into())
                .clone(),
        ),
        "alexsmobs:blue_jay" => Some(
            BLUE_JAY
                .get_or_init(|| build_blue_jay_model().into())
                .clone(),
        ),
        "alexsmobs:blobfish" => Some(
            BLOBFISH
                .get_or_init(|| build_blobfish_model().into())
                .clone(),
        ),
        "alexsmobs:blobfish_depressurized" => Some(
            BLOBFISH_DEP
                .get_or_init(|| build_blobfish_depressurized_model().into())
                .clone(),
        ),
        "alexsmobs:crimson_mosquito" => Some(
            CRIMSON_MOSQUITO
                .get_or_init(|| build_crimson_mosquito_model().into())
                .clone(),
        ),
        "alexsmobs:sombrero" => Some(SOMBRERO.get_or_init(|| build_sombrero().into()).clone()),
        _ => None,
    }
}

pub fn body(m: &Mob) -> Option<(&'static str, &'static str)> {
    let st = anim_progress(m);
    match m.kind.id.as_str() {
        "alexsmobs:rattlesnake" => {
            Some(("alexsmobs:rattlesnake#main", "alexsmobs:entity/rattlesnake"))
        }
        "alexsmobs:fly" => Some(("alexsmobs:fly#main", "alexsmobs:entity/fly")),
        "alexsmobs:raccoon" => {
            let tex = if st.is_rigby {
                "alexsmobs:entity/raccoon_rigby"
            } else {
                "alexsmobs:entity/raccoon"
            };
            Some(("alexsmobs:raccoon#main", tex))
        }
        // `RenderBaldEagle.CapLayer`
        "alexsmobs:bald_eagle" => {
            Some(("alexsmobs:bald_eagle#main", "alexsmobs:entity/bald_eagle"))
        }
        "alexsmobs:jerboa" => {
            let tex = if st.sleep > 0.0 || m.extra.sitting {
                "alexsmobs:entity/jerboa_sleeping"
            } else {
                "alexsmobs:entity/jerboa"
            };
            Some(("alexsmobs:jerboa#main", tex))
        }
        "alexsmobs:cockroach" => Some(("alexsmobs:cockroach#main", "alexsmobs:entity/cockroach")),
        "alexsmobs:blue_jay" => {
            let tex = if st.is_shiny {
                "alexsmobs:entity/blue_jay_shiny"
            } else {
                "alexsmobs:entity/blue_jay"
            };
            Some(("alexsmobs:blue_jay#main", tex))
        }
        "alexsmobs:blobfish" => {
            if st.depressurized || !m.fluids.in_water {
                Some((
                    "alexsmobs:blobfish_depressurized#main",
                    "alexsmobs:entity/blobfish_depressurized",
                ))
            } else {
                Some(("alexsmobs:blobfish#main", "alexsmobs:entity/blobfish"))
            }
        }
        "alexsmobs:crimson_mosquito" => {
            let tex = match (st.sick, st.from_fly) {
                (true, true) => "alexsmobs:entity/crimson_mosquito_fly_blue",
                (true, false) => "alexsmobs:entity/crimson_mosquito_blue",
                (false, true) => "alexsmobs:entity/crimson_mosquito_fly",
                (false, false) => "alexsmobs:entity/crimson_mosquito",
            };
            Some(("alexsmobs:crimson_mosquito#main", tex))
        }
        _ => None,
    }
}

pub fn layers(m: &Mob) -> Vec<crate::mobs::render::Layer> {
    let mut out = Vec::new();
    let st = anim_progress(m);
    match m.kind.id.as_str() {
        // `RenderGrizzlyBear.LayerSnow` + `RenderGrizzlyBear.LayerFreddyEyes`
        "alexsmobs:grizzly_bear" if st.freddy => {
            out.push(crate::mobs::render::Layer {
                model: "alexsmobs:grizzly_bear#main".into(),
                texture: "alexsmobs:entity/grizzly_bear_freddy_eyes".into(),
                color: 0xFFFF_FFFF,
                full_bright: true,
                scroll: 0.0,
                bloom_pass: false,
                translucent_eyes: false,
            });
        }
        // `RenderRaccoon.BandanaLayer`
        "alexsmobs:raccoon" => {
            if st.carpet_color >= 0 {
                let rgb = if m.custom_name.as_deref() == Some("jeb_") {
                    crate::mobs::render::jeb_wool_rgb(m.age as f32)
                } else {
                    crate::mobs::render::sheep_wool_rgb(st.carpet_color.clamp(0, 15) as u8)
                };
                out.push(crate::mobs::render::Layer {
                    model: "alexsmobs:raccoon#main".into(),
                    texture: "alexsmobs:entity/raccoon_bandana".into(),
                    color: crate::mobs::render::abgr(rgb),
                    full_bright: false,
                    scroll: 0.0,
                    bloom_pass: false,
                    translucent_eyes: false,
                });
            }
            if st.dark_eyes && !st.is_rigby {
                out.push(crate::mobs::render::Layer {
                    model: "alexsmobs:raccoon#main".into(),
                    texture: "alexsmobs:entity/raccoon_eyes".into(),
                    color: 0xFFFF_FFFF,
                    full_bright: true,
                    scroll: 0.0,
                    bloom_pass: false,
                    translucent_eyes: false,
                });
            }
        }
        // `RenderBaldEagle.CapLayer`
        "alexsmobs:bald_eagle" => {
            if st.has_cap || m.extra.flag2 {
                out.push(crate::mobs::render::Layer {
                    model: "alexsmobs:bald_eagle#main".into(),
                    texture: "alexsmobs:entity/bald_eagle_hood".into(),
                    color: 0xFFFF_FFFF,
                    full_bright: false,
                    scroll: 0.0,
                    bloom_pass: false,
                    translucent_eyes: false,
                });
            }
        }
        "alexsmobs:crimson_mosquito" if st.blood_level > 0 => {
            let tex = if st.sick {
                "alexsmobs:entity/crimson_mosquito_blood_blue"
            } else {
                "alexsmobs:entity/crimson_mosquito_blood"
            };
            out.push(crate::mobs::render::Layer {
                model: "alexsmobs:crimson_mosquito#main".into(),
                texture: tex.into(),
                color: 0xFFFF_FFFF,
                full_bright: true,
                scroll: 0.0,
                bloom_pass: false,
                translucent_eyes: false,
            });
        }
        _ => {}
    }
    out
}

pub fn setup_anim(m: &Mob, s: &State, p: &mut Poses) -> bool {
    match m.kind.id.as_str() {
        "alexsmobs:rattlesnake" => anim_rattlesnake(m, s, p),
        "alexsmobs:fly" => anim_fly(m, s, p),
        "alexsmobs:raccoon" => anim_raccoon(m, s, p),
        "alexsmobs:bald_eagle" => anim_bald_eagle(m, s, p),
        "alexsmobs:jerboa" => anim_jerboa(m, s, p),
        "alexsmobs:cockroach" => anim_cockroach(m, s, p),
        "alexsmobs:blue_jay" => anim_blue_jay(m, s, p),
        "alexsmobs:blobfish" => anim_blobfish(m, s, p),
        "alexsmobs:crimson_mosquito" => anim_crimson_mosquito(m, s, p),
        _ => return false,
    }
    true
}

// ---------------------------------------------------------------------------
// Custom Gear Models: ModelFrontierCap (64x64) & ModelSombrero (128x128)
// ---------------------------------------------------------------------------

/// `ModelFrontierCap.createArmorLayer`: adds `frontierhat` & animated `tail` onto helmet `head`.
pub fn build_frontier_cap(base: &Part) -> Part {
    fn attach_cap(part: &mut Part) {
        if part.name == "head" {
            let mut tail_poly = Vec::new();
            add_box(
                &mut tail_poly,
                [64.0, 64.0],
                [-1.5, -0.3, -1.5],
                [3.0, 13.0, 3.0],
                [36.0, 46.0],
                0.5,
                false,
            );
            let tail = Part {
                name: "frontierhat_tail".to_owned(),
                pose: [
                    4.4,
                    -7.5,
                    4.5,
                    0.195_651_41,
                    -0.039_095_376,
                    -0.117_286_12,
                    1.0,
                    1.0,
                    1.0,
                ],
                polygons: tail_poly,
                children: Vec::new(),
            };
            let mut hat_poly = Vec::new();
            add_box(
                &mut hat_poly,
                [64.0, 64.0],
                [-4.0, -10.5, -4.0],
                [8.0, 4.0, 8.0],
                [32.0, 32.0],
                0.5,
                false,
            );
            part.children.push(Part {
                name: "frontierhat".to_owned(),
                pose: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
                polygons: hat_poly,
                children: vec![tail],
            });
        }
        for child in &mut part.children {
            attach_cap(child);
        }
    }
    let mut cloned = base.clone();
    attach_cap(&mut cloned);
    cloned
}

/// Applies `ModelFrontierCap.withAnimations(entity)` tail swing onto `Poses` for any worn Frontier Cap.
pub fn pose_extra_armor_parts(
    extra: &[(&Part, [f32; 4], u32, u32, bool)],
    s: &State,
    p: &mut Poses,
) {
    fn has_part(part: &Part, target: &str) -> bool {
        part.name == target || part.children.iter().any(|c| has_part(c, target))
    }
    if extra
        .iter()
        .any(|(part, ..)| has_part(part, "frontierhat_tail"))
    {
        let limb_swing = s.pos + s.partial;
        let limb_swing_amount = s.speed;
        let tail = p.get("frontierhat_tail");
        tail[3] = 0.195_651_41
            + limb_swing_amount * rad(80.0)
            + (limb_swing * 0.3).cos() * 0.2 * limb_swing_amount;
        tail[4] = -0.039_095_376 + limb_swing_amount * rad(10.0)
            - (limb_swing * 0.4).cos() * 0.3 * limb_swing_amount;
        tail[5] = -0.117_286_12 + limb_swing_amount * rad(10.0);
    }
}

fn build_sombrero() -> Part {
    let b = BoxBuilder::new(128.0, 128.0);
    b.part(
        "root",
        [0.0, 0.0, 0.0],
        [0.0, 0.0, 0.0],
        &[
            (
                [-4.0, -11.0, -4.0],
                [8.0, 6.0, 8.0],
                [0.0, 64.0],
                0.0,
                false,
            ),
            (
                [-11.0, -8.0, -11.0],
                [22.0, 3.0, 22.0],
                [22.0, 73.0],
                0.0,
                false,
            ),
        ],
        vec![],
    )
}

// ---------------------------------------------------------------------------
// 1. ModelRattlesnake (64x64)
// ---------------------------------------------------------------------------

fn build_rattlesnake_model() -> Part {
    let b = BoxBuilder::new(64.0, 64.0);
    let tail2 = b.part(
        "tail2",
        [0.0, 0.45, 7.05],
        [0.0, 0.0, 0.0],
        &[([-1.0, -1.0, 0.0], [2.0, 2.0, 6.0], [15.0, 16.0], 0.0, false)],
        vec![],
    );
    let tail1 = b.part(
        "tail1",
        [0.0, -1.75, 2.95],
        [0.0, 0.0, 0.0],
        &[(
            [-1.5, -1.25, 0.05],
            [3.0, 3.0, 7.0],
            [0.0, 11.0],
            0.0,
            false,
        )],
        vec![tail2],
    );
    let tongue = b.part(
        "tongue",
        [0.0, 0.0, -3.8],
        [0.0, 0.0, 0.0],
        &[([-0.5, 0.0, -2.0], [1.0, 0.0, 2.0], [0.0, 0.0], 0.0, false)],
        vec![],
    );
    let head = b.part(
        "head",
        [0.0, 0.0, -5.0],
        [0.0, 0.0, 0.0],
        &[([-2.0, -1.0, -3.8], [4.0, 2.0, 4.0], [0.0, 22.0], 0.0, false)],
        vec![tongue],
    );
    let neck2 = b.part(
        "neck2",
        [0.0, 0.0, -4.9],
        [0.0, 0.0, 0.0],
        &[(
            [-1.0, -1.5, -5.1],
            [2.0, 3.0, 5.0],
            [12.0, 25.0],
            0.0,
            false,
        )],
        vec![head],
    );
    let neck1 = b.part(
        "neck1",
        [0.0, -1.5, -4.0],
        [0.0, 0.0, 0.0],
        &[([-1.5, -1.5, -5.0], [3.0, 3.0, 5.0], [18.0, 6.0], 0.0, false)],
        vec![neck2],
    );
    b.part(
        "body",
        [0.0, 24.0, 0.0],
        [0.0, 0.0, 0.0],
        &[([-2.0, -3.0, -4.0], [4.0, 3.0, 7.0], [0.0, 0.0], 0.0, false)],
        vec![tail1, neck1],
    )
}

fn anim_rattlesnake(m: &Mob, s: &State, p: &mut Poses) {
    let st = anim_progress(m);
    let limb_swing = s.pos;
    let limb_amount = s.speed;
    let curl_progress = lerp(st.prev_curl, st.curl, s.partial);

    if st.bite_tick > 0 {
        let mut a = ModelAnimator::new(p, st.bite_tick, s.partial);
        a.start_keyframe(7);
        a.move_part("body", 0.0, 0.0, 2.0);
        a.rotate("neck1", rad(-45.0), 0.0, 0.0);
        a.rotate("neck2", rad(15.0), 0.0, 0.0);
        a.rotate("tail1", 0.0, rad(15.0), 0.0);
        a.rotate("tail2", 0.0, rad(-15.0), 0.0);
        a.rotate("head", rad(20.0), 0.0, 0.0);
        a.end_keyframe();
        a.start_keyframe(5);
        a.move_part("body", 0.0, 0.0, -2.0);
        a.end_keyframe();
        a.reset_keyframe(3);
    }

    progress_position_prev(p, "body", curl_progress, 0.0, 0.0, 3.0, 5.0);
    progress_rotation_prev(p, "body", curl_progress, 0.0, rad(-90.0), 0.0, 5.0);
    progress_rotation_prev(p, "tail1", curl_progress, rad(-10.0), rad(-70.0), 0.0, 5.0);
    progress_rotation_prev(p, "neck1", curl_progress, rad(-20.0), rad(60.0), 0.0, 5.0);
    progress_rotation_prev(p, "neck2", curl_progress, rad(-20.0), rad(60.0), 0.0, 5.0);
    progress_rotation_prev(
        p,
        "head",
        curl_progress,
        rad(20.0),
        rad(-30.0),
        rad(10.0),
        5.0,
    );

    p.visible("tongue", st.tongue_ticks > 0);
    walk(p, "tongue", 1.0, 0.5, false, 1.0, 0.0, s.age, 1.0);

    if st.rattling || m.extra.flag2 {
        progress_rotation_prev(p, "tail2", curl_progress, rad(70.0), rad(-60.0), 0.0, 5.0);
        walk(p, "tail2", 18.0, 0.1, false, 1.0, 0.2, s.age, 1.0);
        swing(p, "tail2", 18.0, 0.1, false, 0.0, 0.0, s.age, 1.0);
    } else {
        progress_rotation_prev(p, "tail2", curl_progress, rad(10.0), rad(-90.0), 0.0, 5.0);
    }

    face_target(p, s.y_rot, s.x_rot, 2.0, &["neck2", "head"]);
    chain_swing(
        p,
        &["neck1", "neck2", "body", "tail1", "tail2"],
        1.0,
        0.4,
        -5.0,
        limb_swing,
        limb_amount,
    );

    if m.is_baby() {
        p.get("head")[6..9].copy_from_slice(&[1.75, 1.75, 1.75]);
        let body = p.get("body");
        body[6..9].copy_from_slice(&[0.35, 0.35, 0.35]);
        body[1] = 24.0;
    }
}

// ---------------------------------------------------------------------------
// 2. ModelFly (32x32)
// ---------------------------------------------------------------------------

fn build_fly_model() -> Part {
    let b = BoxBuilder::new(32.0, 32.0);
    let legs = b.part(
        "legs",
        [0.0, 2.0, -2.0],
        [0.0, 0.0, 0.0],
        &[([-1.5, 0.0, 0.0], [3.0, 1.0, 5.0], [0.0, 11.0], 0.0, false)],
        vec![],
    );
    let left_wing = b.part(
        "left_wing",
        [1.0, -2.0, -1.0],
        [0.0, 0.0, 0.0],
        &[([0.0, 0.0, -1.0], [4.0, 0.0, 3.0], [12.0, 11.0], 0.0, false)],
        vec![],
    );
    let right_wing = b.part(
        "right_wing",
        [-1.0, -2.0, -1.0],
        [0.0, 0.0, 0.0],
        &[([-4.0, 0.0, -1.0], [4.0, 0.0, 3.0], [12.0, 11.0], 0.0, true)],
        vec![],
    );
    let mouth = b.part(
        "mouth",
        [0.0, 0.0, -3.0],
        [0.0, 0.0, 0.0],
        &[([0.0, 0.0, -1.0], [0.0, 4.0, 2.0], [15.0, 16.0], 0.0, false)],
        vec![],
    );
    let body = b.part(
        "body",
        [0.0, -3.0, 0.0],
        [0.0, 0.0, 0.0],
        &[([-2.0, -2.0, -3.0], [4.0, 4.0, 6.0], [0.0, 0.0], 0.0, false)],
        vec![legs, left_wing, right_wing, mouth],
    );
    b.part("root", [0.0, 24.0, 0.0], [0.0, 0.0, 0.0], &[], vec![body])
}

fn anim_fly(m: &Mob, s: &State, p: &mut Poses) {
    let st = anim_progress(m);
    let fly_speed = 1.4;
    let fly_degree = 0.8;
    walk(
        p,
        "mouth",
        fly_speed * 0.2,
        fly_degree * 0.1,
        false,
        -1.0,
        0.2,
        s.age,
        1.0,
    );
    flap(
        p,
        "mouth",
        fly_speed * 0.2,
        fly_degree * 0.05,
        false,
        -2.0,
        0.0,
        s.age,
        1.0,
    );
    let grounded = m.on_ground && s.speed < 0.05;
    if grounded {
        p.get("left_wing")[5] += rad(-35.0);
        p.get("right_wing")[5] += rad(35.0);
        swing(
            p,
            "legs",
            fly_speed * 0.6,
            fly_degree * 0.2,
            false,
            1.0,
            0.0,
            s.pos,
            s.speed,
        );
    } else {
        flap(
            p,
            "left_wing",
            fly_speed * 1.3,
            fly_degree,
            true,
            0.0,
            0.2,
            s.age,
            1.0,
        );
        flap(
            p,
            "right_wing",
            fly_speed * 1.3,
            fly_degree,
            false,
            0.0,
            0.2,
            s.age,
            1.0,
        );
        walk(
            p,
            "legs",
            fly_speed * 0.2,
            fly_degree * 0.2,
            false,
            1.0,
            0.2,
            s.age,
            1.0,
        );
    }
    if st.in_nether {
        p.get("root")[4] += (s.age * 7.0).cos() * PI * 0.15;
    }
    if m.is_baby() {
        p.get("root")[6..9].copy_from_slice(&[0.65, 0.65, 0.65]);
    }
}

// ---------------------------------------------------------------------------
// 3. ModelRaccoon (64x64)
// ---------------------------------------------------------------------------

fn build_raccoon_model() -> Part {
    let b = BoxBuilder::new(64.0, 64.0);
    let tail = b.part(
        "tail",
        [0.5, -1.0, 7.5],
        [0.0, 0.0, 0.0],
        &[([-3.0, -2.0, 0.0], [5.0, 5.0, 19.0], [0.0, 24.0], 0.0, false)],
        vec![],
    );
    let arm_left = b.part(
        "arm_left",
        [3.0, 4.0, -5.5],
        [0.0, 0.0, 0.0],
        &[([-1.0, 0.0, -1.0], [2.0, 7.0, 2.0], [0.0, 24.0], 0.0, false)],
        vec![],
    );
    let arm_right = b.part(
        "arm_right",
        [-3.0, 4.0, -5.5],
        [0.0, 0.0, 0.0],
        &[([-1.0, 0.0, -1.0], [2.0, 7.0, 2.0], [0.0, 24.0], 0.0, true)],
        vec![],
    );
    let leg_left = b.part(
        "leg_left",
        [3.0, 4.0, 6.5],
        [0.0, 0.0, 0.0],
        &[([-1.0, 0.0, -1.0], [2.0, 7.0, 2.0], [9.0, 32.0], 0.0, false)],
        vec![],
    );
    let leg_right = b.part(
        "leg_right",
        [-3.0, 4.0, 6.5],
        [0.0, 0.0, 0.0],
        &[([-1.0, 0.0, -1.0], [2.0, 7.0, 2.0], [9.0, 32.0], 0.0, true)],
        vec![],
    );
    let ear_left = b.part(
        "ear_left",
        [3.5, -4.0, -2.0],
        [0.0, 0.0, 0.0],
        &[([-1.0, -2.0, 0.0], [2.0, 2.0, 1.0], [9.0, 24.0], 0.0, false)],
        vec![],
    );
    let ear_right = b.part(
        "ear_right",
        [-3.5, -4.0, -2.0],
        [0.0, 0.0, 0.0],
        &[([-1.0, -2.0, 0.0], [2.0, 2.0, 1.0], [9.0, 24.0], 0.0, true)],
        vec![],
    );
    let snout = b.part(
        "snout",
        [0.0, 1.5, -5.0],
        [0.0, 0.0, 0.0],
        &[([-2.0, -1.5, -2.0], [4.0, 3.0, 3.0], [0.0, 0.0], 0.0, false)],
        vec![],
    );
    let head = b.part(
        "head",
        [0.0, 0.5, -8.5],
        [0.0, 0.0, 0.0],
        &[(
            [-4.5, -4.0, -4.0],
            [9.0, 7.0, 5.0],
            [30.0, 30.0],
            0.0,
            false,
        )],
        vec![ear_left, ear_right, snout],
    );
    let body = b.part(
        "body",
        [0.0, -11.0, 0.5],
        [0.0, 0.0, 0.0],
        &[(
            [-5.5, -4.0, -7.5],
            [11.0, 8.0, 15.0],
            [0.0, 0.0],
            0.0,
            false,
        )],
        vec![tail, arm_left, arm_right, leg_left, leg_right, head],
    );
    b.part("root", [0.0, 24.0, 0.0], [0.0, 0.0, 0.0], &[], vec![body])
}

fn anim_raccoon(m: &Mob, s: &State, p: &mut Poses) {
    let st = anim_progress(m);
    let limb_swing = s.pos;
    let limb_amount = s.speed;
    let walk_speed = 1.0;
    let walk_degree = 0.8;
    let idle_speed = 0.1;
    let idle_degree = 0.2;
    let normal_progress = 5.0;
    let run_progress = 5.0 * limb_amount;
    let beg_progress = lerp(st.prev_beg, st.beg, s.partial);
    let stand_progress0 = lerp(st.prev_stand, st.stand, s.partial);
    let sit_progress = lerp(st.prev_sit, st.sit, s.partial);
    let stand_progress = (beg_progress.max(stand_progress0) - sit_progress).max(0.0);
    let wash_progress = lerp(st.prev_wash, st.wash, s.partial);

    if st.bite_tick > 0 {
        let mut a = ModelAnimator::new(p, st.bite_tick, s.partial);
        a.start_keyframe(3);
        a.rotate("head", rad(-20.0), 0.0, 0.0);
        a.rotate("arm_right", rad(-120.0), 0.0, rad(30.0));
        a.rotate("arm_left", rad(-40.0), 0.0, rad(-20.0));
        a.end_keyframe();
        a.start_keyframe(3);
        a.rotate("head", rad(-20.0), 0.0, 0.0);
        a.rotate("arm_right", rad(-40.0), 0.0, rad(20.0));
        a.rotate("arm_left", rad(-120.0), 0.0, rad(-30.0));
        a.end_keyframe();
        a.start_keyframe(3);
        a.rotate("head", rad(-20.0), 0.0, 0.0);
        a.rotate("arm_right", rad(-120.0), 0.0, rad(30.0));
        a.rotate("arm_left", rad(-40.0), 0.0, rad(-20.0));
        a.end_keyframe();
        a.reset_keyframe(3);
    }

    progress_rotation_prev(p, "body", stand_progress, rad(-70.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(p, "arm_left", stand_progress, rad(70.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(p, "arm_right", stand_progress, rad(70.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(p, "leg_left", stand_progress, rad(70.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(p, "leg_right", stand_progress, rad(70.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(p, "head", stand_progress, rad(70.0), 0.0, 0.0, 5.0);

    progress_rotation_prev(p, "body", sit_progress, rad(-10.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(p, "head", sit_progress, rad(10.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(p, "tail", sit_progress, rad(10.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(p, "arm_left", sit_progress, rad(-75.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(p, "arm_right", sit_progress, rad(-75.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(
        p,
        "leg_left",
        sit_progress,
        rad(-80.0),
        rad(-20.0),
        0.0,
        5.0,
    );
    progress_rotation_prev(
        p,
        "leg_right",
        sit_progress,
        rad(-80.0),
        rad(20.0),
        0.0,
        5.0,
    );
    progress_position_prev(p, "body", sit_progress, 0.0, 4.0, 0.0, 5.0);
    progress_position_prev(p, "leg_left", sit_progress, 1.5, 1.0, 0.0, 5.0);
    progress_position_prev(p, "leg_right", sit_progress, -1.5, 1.0, 0.0, 5.0);
    progress_position_prev(p, "arm_left", sit_progress, 0.0, 2.5, 1.0, 5.0);
    progress_position_prev(p, "arm_right", sit_progress, 0.0, 2.5, 1.0, 5.0);

    progress_position_prev(p, "head", stand_progress, 0.0, -2.0, 0.0, 5.0);
    progress_position_prev(p, "body", stand_progress, 0.0, -3.0, 0.0, 5.0);
    progress_position_prev(p, "leg_left", stand_progress, 0.0, -2.0, 0.0, 5.0);
    progress_position_prev(p, "leg_right", stand_progress, 0.0, -2.0, 0.0, 5.0);
    progress_position_prev(p, "arm_left", stand_progress, 0.0, 1.0, 0.0, 5.0);
    progress_position_prev(p, "arm_right", stand_progress, 0.0, 1.0, 0.0, 5.0);
    progress_rotation_prev(p, "tail", stand_progress, rad(80.0), 0.0, 0.0, 5.0);

    progress_rotation_prev(p, "body", normal_progress, rad(10.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(p, "head", normal_progress, rad(-10.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(p, "arm_left", normal_progress, rad(-10.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(p, "arm_right", normal_progress, rad(-10.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(p, "leg_left", normal_progress, rad(-10.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(p, "leg_right", normal_progress, rad(-10.0), 0.0, 0.0, 5.0);
    progress_position_prev(p, "body", normal_progress, 0.0, 1.0, 0.0, 5.0);
    progress_position_prev(p, "arm_left", normal_progress, 0.0, -1.9, 0.0, 5.0);
    progress_position_prev(p, "arm_right", normal_progress, 0.0, -1.9, 0.0, 5.0);
    progress_position_prev(p, "leg_left", normal_progress, 0.0, 0.0, -1.0, 5.0);
    progress_position_prev(p, "leg_right", normal_progress, 0.0, 0.0, -1.0, 5.0);

    progress_rotation_prev(p, "tail", 5.0 - run_progress, rad(-35.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(p, "tail", run_progress, rad(-10.0), 0.0, 0.0, 5.0);
    let ear_p = run_progress.max(beg_progress);
    progress_rotation_prev(p, "ear_left", ear_p, rad(-20.0), 0.0, rad(20.0), 5.0);
    progress_rotation_prev(p, "ear_right", ear_p, rad(-20.0), 0.0, rad(-20.0), 5.0);
    progress_rotation_prev(p, "arm_right", beg_progress, rad(-25.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(p, "arm_left", beg_progress, rad(-25.0), 0.0, 0.0, 5.0);

    if beg_progress > 0.0 {
        walk(
            p,
            "head",
            0.7,
            0.2,
            false,
            2.0,
            -0.2,
            s.age,
            beg_progress * 0.2,
        );
        walk(
            p,
            "arm_right",
            0.7,
            1.2,
            false,
            0.0,
            -1.0,
            s.age,
            beg_progress * 0.2,
        );
        flap(
            p,
            "arm_right",
            0.7,
            0.25,
            false,
            -1.0,
            0.2,
            s.age,
            beg_progress * 0.2,
        );
        walk(
            p,
            "arm_left",
            0.7,
            1.2,
            false,
            0.0,
            -1.0,
            s.age,
            beg_progress * 0.2,
        );
        flap(
            p,
            "arm_left",
            0.7,
            0.25,
            true,
            -1.0,
            0.2,
            s.age,
            beg_progress * 0.2,
        );
    }

    progress_rotation_prev(p, "body", wash_progress, rad(15.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(p, "arm_left", wash_progress, rad(-90.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(p, "arm_right", wash_progress, rad(-90.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(p, "leg_left", wash_progress, rad(-15.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(p, "leg_right", wash_progress, rad(-15.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(p, "tail", wash_progress, rad(-15.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(p, "head", wash_progress, rad(15.0), 0.0, 0.0, 5.0);
    progress_position_prev(p, "head", wash_progress, 0.0, -3.0, 0.4, 5.0);
    progress_position_prev(p, "body", wash_progress, 0.0, 1.5, -10.0, 5.0);
    progress_position_prev(p, "arm_left", wash_progress, 0.0, 1.0, -1.4, 5.0);
    progress_position_prev(p, "arm_right", wash_progress, 0.0, 1.0, -1.4, 5.0);
    if wash_progress > 0.0 {
        let wp = wash_progress * 0.2;
        p.get("arm_left")[1] += (s.age * 0.5).sin().abs() * wp;
        p.get("arm_left")[2] += (s.age * 0.25).sin().abs() * wp * 3.0;
        p.get("arm_right")[1] += (s.age * 0.5).sin().abs() * wp;
        p.get("arm_right")[2] += (s.age * 0.25).cos().abs() * wp * 3.0;
        swing(p, "arm_right", 0.5, 0.25, false, 2.0, -0.1, s.age, wp);
        swing(p, "arm_left", 0.5, 0.25, true, 2.0, -0.1, s.age, wp);
        let body_flap = (s.age * 0.5).sin() * wp * 0.15;
        p.get("body")[5] += body_flap;
        p.get("tail")[4] += body_flap;
        p.get("head")[5] -= body_flap;
        p.get("leg_left")[5] -= body_flap;
        p.get("leg_right")[5] -= body_flap;
    } else {
        face_target(p, s.y_rot, s.x_rot, 1.3, &["head"]);
    }

    if stand_progress <= 0.0 {
        walk(
            p,
            "arm_right",
            walk_speed,
            walk_degree * 1.1,
            true,
            0.0,
            0.0,
            limb_swing,
            limb_amount,
        );
        walk(
            p,
            "arm_left",
            walk_speed,
            walk_degree * 1.1,
            false,
            0.0,
            0.0,
            limb_swing,
            limb_amount,
        );
    }
    swing(
        p,
        "tail",
        idle_speed,
        idle_degree,
        false,
        2.0,
        0.0,
        s.age,
        1.0,
    );
    swing(
        p,
        "body",
        walk_speed,
        walk_degree * 0.3,
        false,
        3.0,
        0.0,
        limb_swing,
        limb_amount,
    );
    swing(
        p,
        "tail",
        walk_speed,
        walk_degree,
        false,
        4.0,
        0.0,
        limb_swing,
        limb_amount,
    );
    walk(
        p,
        "leg_right",
        walk_speed,
        walk_degree * 1.1,
        false,
        0.0,
        0.0,
        limb_swing,
        limb_amount,
    );
    walk(
        p,
        "leg_left",
        walk_speed,
        walk_degree * 1.1,
        true,
        0.0,
        0.0,
        limb_swing,
        limb_amount,
    );

    if m.is_baby() {
        p.get("head")[6..9].copy_from_slice(&[1.65, 1.65, 1.65]);
        p.get("root")[6..9].copy_from_slice(&[0.5, 0.5, 0.5]);
    }
}

// ---------------------------------------------------------------------------
// 4. ModelBaldEagle (64x32)
// ---------------------------------------------------------------------------

fn build_bald_eagle_model() -> Part {
    let b = BoxBuilder::new(64.0, 32.0);
    let foot_l = b.part(
        "footL",
        [0.0, 4.2, 0.5],
        [0.0, 0.1745, -0.1745],
        &[([-1.5, 0.0, -1.9], [3.0, 2.0, 4.0], [5.0, 25.0], 0.0, false)],
        vec![],
    );
    let leg_l = b.part(
        "legL",
        [-1.4, 5.5, -1.15],
        [-0.8727, 0.1745, 0.0],
        &[([-0.5, 0.2, -0.5], [1.0, 4.0, 1.0], [0.0, 26.0], 0.0, false)],
        vec![foot_l],
    );
    let foot_r = b.part(
        "footR",
        [0.0, 4.2, 0.5],
        [0.0, -0.1745, 0.1745],
        &[([-1.5, 0.0, -1.9], [3.0, 2.0, 4.0], [5.0, 25.0], 0.0, false)],
        vec![],
    );
    let leg_r = b.part(
        "legR",
        [1.4, 5.5, -1.15],
        [-0.8727, -0.1745, 0.0],
        &[([-0.5, 0.2, -0.5], [1.0, 4.0, 1.0], [0.0, 26.0], 0.0, false)],
        vec![foot_r],
    );
    let tail = b.part(
        "tail",
        [0.0, 8.07, 1.36],
        [0.392, 0.0, 0.0],
        &[([-1.5, -1.0, -1.0], [3.0, 7.0, 1.0], [24.0, 1.0], 0.0, false)],
        vec![],
    );
    let top_head = b.part(
        "topHead",
        [0.0, -4.9, -0.5],
        [0.0, 0.0, 0.0],
        &[([-1.5, -0.5, -1.5], [3.0, 1.0, 4.0], [10.0, 0.0], 0.0, false)],
        vec![],
    );
    let beak2 = b.part(
        "beak2",
        [0.0, -1.0, -2.54],
        [0.0, 0.0, 0.0],
        &[([-0.5, 0.01, -0.4], [1.0, 3.0, 1.0], [16.0, 9.0], 0.0, false)],
        vec![],
    );
    let beak1 = b.part(
        "beak1",
        [0.0, -3.5, -0.7],
        [-0.1745, 0.0, 0.0],
        &[(
            [-0.5, -1.0, -1.94],
            [1.0, 2.0, 2.0],
            [21.0, 9.0],
            0.0,
            false,
        )],
        vec![beak2],
    );
    let hood_tie = b.part(
        "hood_tie",
        [0.0, -3.65, 1.85],
        [-0.2215, 0.0, 0.0],
        &[([0.0, -4.0, -2.0], [0.0, 5.0, 4.0], [40.0, -4.0], 0.0, false)],
        vec![],
    );
    let mut hood = b.part(
        "hood",
        [0.0, -4.9, -0.5],
        [0.0, 0.0, 0.0],
        &[([-1.5, -0.5, -1.5], [3.0, 4.0, 4.0], [36.0, 7.0], 0.0, false)],
        vec![],
    );
    hood.pose[6..9].copy_from_slice(&[1.1, 1.1, 1.1]);
    let head = b.part(
        "head",
        [0.0, 0.0, 0.0],
        [0.0, 0.0, 0.0],
        &[([-1.5, -4.4, -1.0], [3.0, 6.0, 3.0], [1.0, 3.0], 0.0, false)],
        vec![top_head, beak1, hood_tie, hood],
    );
    let head_pivot = b.part(
        "headPivot",
        [0.0, -0.51, 0.64],
        [-0.576, 0.0, 0.0],
        &[],
        vec![head],
    );
    let feathers_r = b.part(
        "feathersR",
        [-0.5, 0.8, 1.6],
        [0.0, 0.0, 0.0],
        &[([0.5, -1.5, -3.1], [0.0, 16.0, 2.0], [52.0, 10.0], 0.0, true)],
        vec![],
    );
    let tip_r = b.part(
        "tipR",
        [-0.51, 11.8, 0.5],
        [0.0, 0.0, 0.0873],
        &[([0.5, -6.0, -6.0], [0.0, 13.0, 8.0], [36.0, 10.0], 0.0, true)],
        vec![],
    );
    let wing_r = b.part(
        "wingR",
        [-1.9, 0.0, 2.0],
        [0.576, 0.1571, 0.1396],
        &[(
            [-0.5, -1.0, -4.5],
            [1.0, 12.0, 5.0],
            [20.0, 14.0],
            0.0,
            true,
        )],
        vec![feathers_r, tip_r],
    );
    let feathers_l = b.part(
        "feathersL",
        [0.5, 0.8, 1.6],
        [0.0, 0.0, 0.0],
        &[(
            [-0.5, -1.5, -3.1],
            [0.0, 16.0, 2.0],
            [52.0, 10.0],
            0.0,
            false,
        )],
        vec![],
    );
    let tip_l = b.part(
        "tipL",
        [0.51, 11.8, 0.5],
        [0.0, 0.0, -0.0873],
        &[(
            [-0.5, -6.0, -6.0],
            [0.0, 13.0, 8.0],
            [36.0, 10.0],
            0.0,
            false,
        )],
        vec![],
    );
    let wing_l = b.part(
        "wingL",
        [1.9, 0.0, 2.0],
        [0.576, -0.1571, -0.1396],
        &[(
            [-0.5, -1.0, -4.5],
            [1.0, 12.0, 5.0],
            [20.0, 14.0],
            0.0,
            false,
        )],
        vec![feathers_l, tip_l],
    );
    let body = b.part(
        "body",
        [0.0, -9.3, -2.0],
        [0.8727, 0.0, 0.0],
        &[([-2.0, 0.0, -1.8], [4.0, 8.0, 5.0], [1.0, 12.0], 0.0, false)],
        vec![leg_l, leg_r, tail, head_pivot, wing_r, wing_l],
    );
    b.part("root", [0.0, 24.0, 0.0], [0.0, 0.0, 0.0], &[], vec![body])
}

pub fn setup_hand_bald_eagle(eagle: &Mob, s: &State, p: &mut Poses) {
    set_hand_eagle_poses(eagle, s, p, true);
}

fn anim_bald_eagle(m: &Mob, s: &State, p: &mut Poses) {
    set_hand_eagle_poses(m, s, p, false);
}

fn set_hand_eagle_poses(m: &Mob, s: &State, p: &mut Poses, hand_perch: bool) {
    let st = anim_progress(m);
    let (flap_speed, flap_degree) = (0.4, 0.2);
    let (walk_speed, walk_degree) = (0.5, 0.5);
    let (idle_speed, idle_degree) = (0.1, 0.1);
    let limb_swing = s.pos;
    let limb_amount = s.speed;

    let cap = st.has_cap || m.extra.flag2;
    p.visible("hood", cap);
    p.visible("hood_tie", cap);

    let fly_progress = if hand_perch {
        0.0
    } else {
        lerp(st.prev_fly, st.fly, s.partial)
    };
    let perch_progress = if hand_perch {
        5.0
    } else {
        lerp(st.prev_sit, st.sit, s.partial)
    };
    let tackle_progress = lerp(st.prev_tackle, st.tackle, s.partial).min(fly_progress);
    let swoop_progress = lerp(st.prev_swoop, st.swoop, s.partial).min(fly_progress);
    let fly_feet_progress = (fly_progress - tackle_progress).max(0.0);
    let bite_progress = lerp(st.prev_attack, st.attack, s.partial).max(s.swing * 2.5);
    let flap_amount =
        lerp(st.prev_flap, st.flap, s.partial) * fly_progress * 0.2 * (5.0 - swoop_progress) * 0.2;

    progress_rotation_prev(p, "body", fly_progress, rad(40.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(p, "tail", fly_progress, rad(-20.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(p, "legL", fly_feet_progress, rad(30.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(p, "legR", fly_feet_progress, rad(30.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(p, "footL", fly_feet_progress, rad(30.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(p, "footR", fly_feet_progress, rad(30.0), 0.0, 0.0, 5.0);
    progress_position_prev(p, "legL", fly_feet_progress, 0.0, -1.0, 0.0, 5.0);
    progress_position_prev(p, "legR", fly_feet_progress, 0.0, -1.0, 0.0, 5.0);
    progress_rotation_prev(p, "wingR", fly_progress, rad(-120.0), rad(90.0), 0.0, 5.0);
    progress_position_prev(p, "wingR", fly_progress, -1.0, 5.0, 0.0, 5.0);
    progress_rotation_prev(p, "wingL", fly_progress, rad(-120.0), rad(-90.0), 0.0, 5.0);
    progress_position_prev(p, "wingL", fly_progress, 1.0, 5.0, 0.0, 5.0);
    progress_rotation_prev(p, "head", fly_progress, rad(-30.0), 0.0, 0.0, 5.0);
    progress_position_prev(p, "head", fly_progress, 0.0, 0.0, -1.5, 5.0);
    progress_position_prev(p, "body", fly_progress, 0.0, 4.0, -1.5, 5.0);

    progress_rotation_prev(p, "body", perch_progress, rad(-20.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(p, "legL", perch_progress, rad(20.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(p, "legR", perch_progress, rad(20.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(p, "tail", perch_progress, rad(10.0), 0.0, 0.0, 5.0);
    progress_position_prev(p, "body", perch_progress, 0.0, -1.0, 0.0, 5.0);

    progress_rotation_prev(p, "body", tackle_progress, rad(-20.0), 0.0, 0.0, 5.0);
    progress_position_prev(p, "body", tackle_progress, 0.0, -1.0, 0.0, 5.0);
    progress_rotation_prev(p, "legL", tackle_progress, rad(-60.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(p, "legR", tackle_progress, rad(-60.0), 0.0, 0.0, 5.0);
    progress_position_prev(p, "legL", tackle_progress, 0.0, -1.0, 1.0, 5.0);
    progress_position_prev(p, "legR", tackle_progress, 0.0, -1.0, 1.0, 5.0);

    progress_rotation_prev(p, "wingL", swoop_progress, rad(60.0), rad(50.0), 0.0, 5.0);
    progress_position_prev(p, "wingL", swoop_progress, -2.0, -2.0, 0.0, 5.0);
    progress_rotation_prev(p, "wingR", swoop_progress, rad(60.0), rad(-50.0), 0.0, 5.0);
    progress_position_prev(p, "wingR", swoop_progress, 2.0, -2.0, 0.0, 5.0);
    progress_rotation_prev(p, "head", swoop_progress, rad(-10.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(p, "head", bite_progress, rad(70.0), 0.0, 0.0, 2.5);

    if fly_progress > 0.0 {
        bob(
            p,
            "body",
            flap_speed * 0.5,
            flap_degree * 4.0,
            true,
            s.age,
            1.0,
        );
        swing(
            p,
            "wingL",
            flap_speed,
            flap_degree * 3.0,
            true,
            0.0,
            0.0,
            s.age,
            flap_amount,
        );
        swing(
            p,
            "wingR",
            flap_speed,
            flap_degree * 3.0,
            false,
            0.0,
            0.0,
            s.age,
            flap_amount,
        );
        bob(
            p,
            "body",
            flap_speed * 0.5,
            flap_degree * 4.0,
            true,
            s.age,
            flap_amount,
        );
    } else if !hand_perch {
        let walk_p = limb_amount.min(1.0);
        progress_rotation_prev(p, "body", walk_p, rad(15.0), 0.0, 0.0, 1.0);
        progress_rotation_prev(p, "legL", walk_p, rad(-15.0), 0.0, 0.0, 1.0);
        progress_rotation_prev(p, "legR", walk_p, rad(-15.0), 0.0, 0.0, 1.0);
        progress_rotation_prev(p, "wingL", walk_p, rad(-15.0), 0.0, 0.0, 1.0);
        progress_rotation_prev(p, "wingR", walk_p, rad(-15.0), 0.0, 0.0, 1.0);
        progress_position_prev(p, "body", walk_p, 0.0, 1.0, 0.0, 1.0);
        bob(
            p,
            "body",
            walk_speed,
            walk_degree * 1.3,
            true,
            limb_swing,
            limb_amount,
        );
        walk(
            p,
            "legL",
            walk_speed,
            walk_degree * 1.85,
            false,
            0.0,
            0.2,
            limb_swing,
            limb_amount,
        );
        walk(
            p,
            "legR",
            walk_speed,
            walk_degree * 1.85,
            true,
            0.0,
            0.2,
            limb_swing,
            limb_amount,
        );
        walk(
            p,
            "footL",
            walk_speed,
            walk_degree * 0.4,
            true,
            2.0,
            0.2,
            limb_swing,
            limb_amount,
        );
        walk(
            p,
            "footR",
            walk_speed,
            walk_degree * 0.4,
            false,
            2.0,
            0.2,
            limb_swing,
            limb_amount,
        );
        walk(
            p,
            "head",
            walk_speed,
            walk_degree * 0.3,
            false,
            1.0,
            -0.2,
            limb_swing,
            limb_amount,
        );
        flap(
            p,
            "tail",
            walk_speed,
            walk_degree * 0.2,
            false,
            1.0,
            0.0,
            limb_swing,
            limb_amount,
        );
        flap(
            p,
            "body",
            walk_speed,
            walk_degree * 0.2,
            false,
            0.0,
            0.0,
            limb_swing,
            limb_amount,
        );
    }
    walk(
        p,
        "head",
        idle_speed * 0.7,
        idle_degree,
        false,
        -1.0,
        0.05,
        s.age,
        1.0,
    );
    walk(
        p,
        "tail",
        idle_speed * 0.7,
        idle_degree,
        false,
        1.0,
        0.05,
        s.age,
        1.0,
    );
    p.get("head")[4] += rad(s.y_rot);
    p.get("head")[5] += rad(s.x_rot);
    let pitch = lerp(st.prev_bird_pitch, st.bird_pitch, s.partial);
    p.get("body")[3] += rad(pitch * fly_progress * 0.2);

    if m.is_baby() {
        p.get("head")[6..9].copy_from_slice(&[1.35, 1.35, 1.35]);
        p.get("root")[6..9].copy_from_slice(&[0.5, 0.5, 0.5]);
    }
}

// ---------------------------------------------------------------------------
// 5. ModelJerboa (64x64)
// ---------------------------------------------------------------------------

fn build_jerboa_model() -> Part {
    let b = BoxBuilder::new(64.0, 64.0);
    let left_ear = b.part(
        "leftEar",
        [2.0, -1.0, -2.0],
        [-0.6981, -0.6545, 1.0036],
        &[([-2.0, -5.0, 0.0], [4.0, 5.0, 0.0], [0.0, 0.0], 0.0, false)],
        vec![],
    );
    let right_ear = b.part(
        "rightEar",
        [-2.0, -1.0, -2.0],
        [-0.6981, 0.6545, -1.0036],
        &[([-2.0, -5.0, 0.0], [4.0, 5.0, 0.0], [0.0, 0.0], 0.0, true)],
        vec![],
    );
    let left_arm = b.part(
        "leftArm",
        [1.0, 2.0, -2.0],
        [1.309, 0.0, 0.0],
        &[([-0.5, 0.0, 0.0], [1.0, 2.0, 0.0], [0.0, 6.0], 0.0, false)],
        vec![],
    );
    let right_arm = b.part(
        "rightArm",
        [-1.0, 2.0, -2.0],
        [1.309, 0.0, 0.0],
        &[([-0.5, 0.0, 0.0], [1.0, 2.0, 0.0], [0.0, 6.0], 0.0, true)],
        vec![],
    );
    let tail = b.part(
        "tail",
        [0.0, 1.0, 4.0],
        [-0.3491, 0.0, 0.0],
        &[([-1.5, -6.0, 0.0], [3.0, 6.0, 12.0], [0.0, 0.0], 0.0, false)],
        vec![],
    );
    let feet = b.part(
        "feet",
        [0.0, 3.0, -5.0],
        [-FRAC_PI_6, 0.0, 0.0],
        &[([-2.0, 0.0, -2.0], [4.0, 0.0, 2.0], [19.0, 9.0], 0.0, false)],
        vec![],
    );
    let legs = b.part(
        "legs",
        [0.0, 1.9, 2.8],
        [FRAC_PI_6, 0.0, 0.0],
        &[([-2.0, 0.0, -5.0], [4.0, 3.0, 5.0], [19.0, 0.0], 0.0, false)],
        vec![feet],
    );
    let body = b.part(
        "body",
        [0.0, -7.0, 0.0],
        [0.0, 0.0, 0.0],
        &[([-2.5, -2.0, -4.0], [5.0, 4.0, 8.0], [0.0, 19.0], 0.0, false)],
        vec![left_ear, right_ear, left_arm, right_arm, tail, legs],
    );
    b.part("root", [0.0, 24.0, 0.0], [0.0, 0.0, 0.0], &[], vec![body])
}

fn anim_jerboa(m: &Mob, s: &State, p: &mut Poses) {
    let st = anim_progress(m);
    let (idle_speed, idle_degree) = (0.1, 0.2);
    let sleep_progress = lerp(st.prev_sleep, st.sleep, s.partial);
    let rebound_progress = lerp(st.prev_rebound, st.rebound, s.partial);
    let jump_progress = (lerp(st.prev_jump, st.jump, s.partial) - rebound_progress).max(0.0);
    let beg_progress = lerp(st.prev_beg, st.beg, s.partial);

    walk(
        p,
        "leftArm",
        idle_speed,
        idle_degree,
        true,
        2.0,
        0.3,
        s.age,
        1.0,
    );
    walk(
        p,
        "rightArm",
        idle_speed,
        idle_degree,
        true,
        2.0,
        0.3,
        s.age,
        1.0,
    );
    walk(
        p,
        "tail",
        idle_speed,
        idle_degree * 0.5,
        true,
        1.0,
        -0.05,
        s.age,
        1.0,
    );
    walk(
        p,
        "leftEar",
        idle_speed,
        idle_degree * 0.5,
        false,
        0.0,
        0.0,
        s.age,
        1.0,
    );
    walk(
        p,
        "rightEar",
        idle_speed,
        idle_degree * 0.5,
        false,
        0.0,
        0.0,
        s.age,
        1.0,
    );

    progress_rotation_prev(p, "legs", jump_progress, rad(65.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(p, "body", jump_progress, rad(-5.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(p, "tail", jump_progress, rad(-20.0), 0.0, 0.0, 5.0);
    progress_position_prev(p, "body", jump_progress, 0.0, -2.0, 0.0, 5.0);

    progress_rotation_prev(p, "legs", rebound_progress, rad(-30.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(p, "body", rebound_progress, rad(20.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(p, "tail", rebound_progress, rad(35.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(p, "leftEar", rebound_progress, 0.0, rad(35.0), 0.0, 5.0);
    progress_rotation_prev(p, "rightEar", rebound_progress, 0.0, rad(-35.0), 0.0, 5.0);
    progress_position_prev(p, "body", rebound_progress, 0.0, -1.0, 0.0, 5.0);

    progress_position_prev(p, "body", sleep_progress, 0.0, 5.0, 0.0, 5.0);
    progress_position_prev(p, "legs", sleep_progress, 0.0, -2.2, 0.0, 5.0);
    progress_rotation_prev(p, "legs", sleep_progress, rad(-30.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(p, "tail", sleep_progress, rad(50.0), 0.0, rad(90.0), 5.0);
    progress_rotation_prev(p, "leftEar", sleep_progress, 0.0, rad(35.0), 0.0, 5.0);
    progress_rotation_prev(p, "rightEar", sleep_progress, 0.0, rad(-35.0), 0.0, 5.0);

    progress_rotation_prev(p, "leftArm", beg_progress, rad(-15.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(p, "rightArm", beg_progress, rad(-15.0), 0.0, 0.0, 5.0);
    if beg_progress > 0.0 {
        let bp = beg_progress * 0.2;
        let f0 = p.get("body")[3];
        walk(p, "body", 0.7, 0.1, false, 2.0, -0.7, s.age, bp);
        let f1 = p.get("body")[3] - f0;
        p.get("legs")[3] -= f1;
        p.get("tail")[3] -= f1;
        p.get("legs")[1] += f1 * 3.0;
        walk(p, "rightArm", 0.7, 1.2, false, 0.0, -1.0, s.age, bp);
        flap(p, "rightArm", 0.7, 0.25, false, -1.0, 0.2, s.age, bp);
        walk(p, "leftArm", 0.7, 1.2, false, 0.0, -1.0, s.age, bp);
        flap(p, "leftArm", 0.7, 0.25, true, -1.0, 0.2, s.age, bp);
    }

    if sleep_progress.max(beg_progress) == 0.0 {
        let head_y = rad(s.y_rot * 0.35);
        let head_z = rad(s.x_rot * 0.65);
        p.get("body")[4] += head_y;
        p.get("legs")[4] -= head_y * 0.6;
        p.get("body")[3] += head_z;
        p.get("legs")[3] -= head_z;
        p.get("tail")[3] -= head_z * 1.2;
        if s.x_rot > 0.0 {
            p.get("body")[1] += s.x_rot.abs() * 0.015;
            p.get("legs")[2] -= s.x_rot.abs() * 0.02;
        } else {
            p.get("legs")[1] -= s.x_rot.abs() * 0.0225;
            p.get("legs")[2] -= s.x_rot.abs() * 0.015;
        }
    }
    if m.is_baby() {
        p.get("root")[6..9].copy_from_slice(&[0.65, 0.65, 0.65]);
    }
}

// ---------------------------------------------------------------------------
// 6. ModelCockroach (64x64)
// ---------------------------------------------------------------------------

fn build_cockroach_model() -> Part {
    let b = BoxBuilder::new(64.0, 64.0);
    let l_leg_f = b.part(
        "left_leg_front",
        [1.5, 0.6, -2.0],
        [0.0, 0.0, 0.1309],
        &[([0.0, 0.0, 0.0], [7.0, 0.0, 3.0], [0.0, 24.0], 0.0, false)],
        vec![],
    );
    let r_leg_f = b.part(
        "right_leg_front",
        [-1.5, 0.6, -2.0],
        [0.0, 0.0, -0.1309],
        &[([-7.0, 0.0, 0.0], [7.0, 0.0, 3.0], [0.0, 24.0], 0.0, true)],
        vec![],
    );
    let l_leg_b = b.part(
        "left_leg_back",
        [1.5, 0.6, 3.0],
        [-0.0436, -FRAC_PI_6, 0.1745],
        &[([0.0, 0.0, 0.0], [7.0, 0.0, 5.0], [18.0, 12.0], 0.0, false)],
        vec![],
    );
    let r_leg_b = b.part(
        "right_leg_back",
        [-1.5, 0.6, 3.0],
        [-0.0436, FRAC_PI_6, -0.1745],
        &[([-7.0, 0.0, 0.0], [7.0, 0.0, 5.0], [18.0, 12.0], 0.0, true)],
        vec![],
    );
    let l_leg_m = b.part(
        "left_leg_mid",
        [1.5, 0.6, 0.0],
        [-0.0436, -0.2182, 0.1309],
        &[([0.0, 0.0, 0.0], [7.0, 0.0, 4.0], [23.0, 20.0], 0.0, false)],
        vec![],
    );
    let r_leg_m = b.part(
        "right_leg_mid",
        [-1.5, 0.6, 0.0],
        [-0.0436, 0.2182, -0.1309],
        &[([-7.0, 0.0, 0.0], [7.0, 0.0, 4.0], [23.0, 20.0], 0.0, true)],
        vec![],
    );
    let l_wing = b.part(
        "left_wing",
        [0.0, -1.4, -2.0],
        [0.0, 0.0, 0.0],
        &[([0.0, 0.0, 0.0], [3.0, 1.0, 10.0], [0.0, 0.0], 0.0, false)],
        vec![],
    );
    let r_wing = b.part(
        "right_wing",
        [0.0, -1.4, -2.0],
        [0.0, 0.0, 0.0],
        &[([-3.0, 0.0, 0.0], [3.0, 1.0, 10.0], [0.0, 0.0], 0.0, true)],
        vec![],
    );
    let l_ant = b.part(
        "left_antenna",
        [0.1, -1.0, -2.0],
        [-0.2182, -0.2618, 0.1309],
        &[([0.0, 0.0, -8.0], [5.0, 0.0, 8.0], [17.0, 0.0], 0.0, false)],
        vec![],
    );
    let r_ant = b.part(
        "right_antenna",
        [-0.1, -1.0, -2.0],
        [-0.2182, 0.2618, -0.1309],
        &[([-5.0, 0.0, -8.0], [5.0, 0.0, 8.0], [17.0, 0.0], 0.0, true)],
        vec![],
    );
    let head = b.part(
        "head",
        [0.0, -0.1, -2.0],
        [0.0, 0.0, 0.0],
        &[([-1.5, -1.0, -2.0], [3.0, 2.0, 2.0], [0.0, 28.0], 0.0, false)],
        vec![l_ant, r_ant],
    );
    let neck = b.part(
        "neck",
        [0.0, 0.0, -2.0],
        [0.0, 0.0, 0.0],
        &[(
            [-2.5, -1.6, -2.0],
            [5.0, 3.0, 2.0],
            [21.0, 25.0],
            0.0,
            false,
        )],
        vec![head],
    );
    let abdomen = b.part(
        "abdomen",
        [0.0, -1.6, -1.0],
        [0.0, 0.0, 0.0],
        &[([-2.0, -0.9, -2.0], [4.0, 2.0, 9.0], [0.0, 12.0], 0.0, false)],
        vec![
            l_leg_f, r_leg_f, l_leg_b, r_leg_b, l_leg_m, r_leg_m, l_wing, r_wing, neck,
        ],
    );
    b.part(
        "root",
        [0.0, 24.0, 0.0],
        [0.0, 0.0, 0.0],
        &[],
        vec![abdomen],
    )
}

fn anim_cockroach(m: &Mob, s: &State, p: &mut Poses) {
    let st = anim_progress(m);
    let (idle_speed, idle_degree) = (0.25, 0.25);
    let (fly_speed, fly_degree) = (0.5, 0.5);
    let (walk_speed, walk_degree) = (1.25, 0.5);
    let dance_progress = lerp(st.prev_dance, st.dance, s.partial);

    progress_rotation_prev(p, "abdomen", dance_progress, rad(-70.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(
        p,
        "left_leg_front",
        dance_progress,
        0.0,
        rad(-10.0),
        0.0,
        5.0,
    );
    progress_rotation_prev(
        p,
        "right_leg_front",
        dance_progress,
        0.0,
        rad(10.0),
        0.0,
        5.0,
    );
    progress_rotation_prev(p, "left_leg_mid", dance_progress, 0.0, rad(-10.0), 0.0, 5.0);
    progress_rotation_prev(p, "right_leg_mid", dance_progress, 0.0, rad(10.0), 0.0, 5.0);
    progress_position_prev(p, "abdomen", dance_progress, 0.0, -15.0, 2.0, 5.0);

    if dance_progress > 0.0 {
        walk(p, "left_antenna", 0.5, 0.5, false, -1.0, -0.05, s.age, 1.0);
        walk(p, "right_antenna", 0.5, 0.5, false, -1.0, -0.05, s.age, 1.0);
        if st.has_maracas {
            swing(p, "abdomen", 0.5, 0.15, false, 0.0, 0.0, s.age, 1.0);
            flap(p, "abdomen", 0.5, 0.15, false, 1.0, 0.0, s.age, 1.0);
            bob(p, "abdomen", 0.25, 10.0, true, s.age, 1.0);
            swing(
                p,
                "right_leg_front",
                0.5,
                0.5,
                false,
                0.0,
                -0.05,
                s.age,
                1.0,
            );
            swing(p, "left_leg_front", 0.5, 0.5, false, 0.0, -0.05, s.age, 1.0);
            swing(p, "right_leg_mid", 0.5, 0.5, false, 2.0, -0.05, s.age, 1.0);
            swing(p, "left_leg_mid", 0.5, 0.5, false, 2.0, -0.05, s.age, 1.0);
        } else {
            let spin_deg = ((s.age * 15.0) % 360.0 + 360.0) % 360.0 - 180.0;
            p.get("abdomen")[4] = rad(spin_deg) * dance_progress * 0.2;
            bob(p, "abdomen", 0.25, 10.0, true, s.age, 1.0);
        }
    }

    swing(
        p,
        "left_antenna",
        idle_speed,
        idle_degree,
        true,
        1.0,
        -0.1,
        s.age,
        1.0,
    );
    swing(
        p,
        "right_antenna",
        idle_speed,
        idle_degree,
        false,
        1.0,
        -0.1,
        s.age,
        1.0,
    );
    walk(
        p,
        "left_antenna",
        idle_speed,
        idle_degree * 0.25,
        false,
        -1.0,
        -0.05,
        s.age,
        1.0,
    );
    walk(
        p,
        "right_antenna",
        idle_speed,
        idle_degree * 0.25,
        false,
        -1.0,
        -0.05,
        s.age,
        1.0,
    );
    walk(
        p,
        "head",
        idle_speed * 0.5,
        idle_degree * 0.5,
        false,
        0.0,
        0.1,
        s.age,
        1.0,
    );

    if st.wing_flap > 0 {
        swing(
            p,
            "left_wing",
            fly_speed * 3.3,
            fly_degree * 0.6,
            true,
            0.0,
            -0.2,
            s.age,
            1.0,
        );
        swing(
            p,
            "right_wing",
            fly_speed * 3.3,
            fly_degree * 0.6,
            false,
            0.0,
            -0.2,
            s.age,
            1.0,
        );
    }
    swing(
        p,
        "right_leg_front",
        walk_speed,
        walk_degree,
        false,
        -1.0,
        0.0,
        s.pos,
        s.speed,
    );
    swing(
        p,
        "right_leg_back",
        walk_speed,
        walk_degree,
        false,
        1.0,
        0.0,
        s.pos,
        s.speed,
    );
    swing(
        p,
        "left_leg_mid",
        walk_speed,
        walk_degree,
        false,
        0.0,
        0.0,
        s.pos,
        s.speed,
    );
    bob(
        p,
        "abdomen",
        walk_speed,
        walk_degree * 2.5,
        true,
        s.pos,
        s.speed,
    );
    swing(
        p,
        "left_leg_front",
        walk_speed,
        walk_degree,
        true,
        1.0,
        0.0,
        s.pos,
        s.speed,
    );
    swing(
        p,
        "left_leg_back",
        walk_speed,
        walk_degree,
        true,
        -1.0,
        0.0,
        s.pos,
        s.speed,
    );
    swing(
        p,
        "right_leg_mid",
        walk_speed,
        walk_degree,
        true,
        0.0,
        0.0,
        s.pos,
        s.speed,
    );
    face_target(p, s.y_rot, s.x_rot, 1.0, &["head"]);

    p.visible("head", !st.headless);
    p.visible("left_antenna", !st.headless);
    p.visible("right_antenna", !st.headless);
    p.visible("left_wing", !m.is_baby());
    p.visible("right_wing", !m.is_baby());
    if m.is_baby() {
        p.get("head")[6..9].copy_from_slice(&[1.5, 1.5, 1.5]);
        p.get("root")[6..9].copy_from_slice(&[0.65, 0.65, 0.65]);
    }
}

// ---------------------------------------------------------------------------
// 7. ModelBlueJay (64x64)
// ---------------------------------------------------------------------------

fn build_blue_jay_model() -> Part {
    let b = BoxBuilder::new(64.0, 64.0);
    let left_leg = b.part(
        "leftLeg",
        [1.5, 0.0, 1.0],
        [0.1309, 0.0, 0.0],
        &[([-1.5, 0.0, -2.0], [3.0, 3.0, 2.0], [26.0, 10.0], 0.0, false)],
        vec![],
    );
    let right_leg = b.part(
        "rightLeg",
        [-1.5, 0.0, 1.0],
        [0.1309, 0.0, 0.0],
        &[([-1.5, 0.0, -2.0], [3.0, 3.0, 2.0], [26.0, 10.0], 0.0, true)],
        vec![],
    );
    let tail = b.part(
        "tail",
        [0.0, -3.0, 3.0],
        [0.0, 0.0, 0.0],
        &[([-1.5, 0.0, 0.0], [3.0, 1.0, 7.0], [0.0, 22.0], 0.0, false)],
        vec![],
    );
    let left_wing = b.part(
        "leftWing",
        [2.0, -3.0, -2.0],
        [0.0, 0.0, 0.0],
        &[([0.0, -1.0, -1.0], [1.0, 3.0, 8.0], [15.0, 14.0], 0.0, false)],
        vec![],
    );
    let right_wing = b.part(
        "rightWing",
        [-2.0, -3.0, -2.0],
        [0.0, 0.0, 0.0],
        &[([-1.0, -1.0, -1.0], [1.0, 3.0, 8.0], [15.0, 14.0], 0.0, true)],
        vec![],
    );
    let crest = b.part(
        "crest",
        [0.0, -2.0, -1.0],
        [0.3491, 0.0, 0.0],
        &[(
            [-2.5, -1.0, 0.0],
            [5.0, 3.0, 6.0],
            [0.0, 12.0],
            -0.01,
            false,
        )],
        vec![],
    );
    let head = b.part(
        "head",
        [0.0, -3.0, -4.0],
        [0.2182, 0.0, 0.0],
        &[
            ([-2.5, -3.0, -3.0], [5.0, 4.0, 5.0], [23.0, 0.0], 0.0, false),
            (
                [-1.0, -1.0, -6.0],
                [2.0, 2.0, 3.0],
                [26.0, 16.0],
                0.0,
                false,
            ),
        ],
        vec![crest],
    );
    let body = b.part(
        "body",
        [0.0, -3.2, 0.0],
        [-0.1309, 0.0, 0.0],
        &[([-2.0, -4.0, -4.0], [4.0, 4.0, 7.0], [0.0, 0.0], 0.0, false)],
        vec![left_leg, right_leg, tail, left_wing, right_wing, head],
    );
    b.part("root", [0.0, 24.0, 0.0], [0.0, 0.0, 0.0], &[], vec![body])
}

fn anim_blue_jay(m: &Mob, s: &State, p: &mut Poses) {
    let st = anim_progress(m);
    let (flap_speed, flap_degree) = (0.6, 0.2);
    let (walk_speed, walk_degree) = (0.95, 0.6);
    let (idle_speed, idle_degree) = (0.1, 0.1);
    let fly_progress = lerp(st.prev_fly, st.fly, s.partial);
    let flap_amount = fly_progress * 0.2 * lerp(st.prev_flap, st.flap, s.partial);
    let crest_amount = lerp(st.prev_crest, st.crest, s.partial);
    let bite_progress = lerp(st.prev_attack, st.attack, s.partial).max(s.swing * 5.0);
    let bird_pitch = lerp(st.prev_bird_pitch, st.bird_pitch, s.partial);

    progress_rotation_prev(
        p,
        "rightWing",
        fly_progress,
        rad(-20.0),
        0.0,
        rad(20.0),
        5.0,
    );
    progress_rotation_prev(
        p,
        "leftWing",
        fly_progress,
        rad(-20.0),
        0.0,
        rad(-20.0),
        5.0,
    );
    progress_rotation_prev(p, "body", fly_progress, rad(10.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(p, "leftLeg", fly_progress, rad(40.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(p, "rightLeg", fly_progress, rad(40.0), 0.0, 0.0, 5.0);
    progress_position_prev(p, "head", fly_progress, 0.0, 1.0, -1.0, 5.0);
    progress_position_prev(p, "body", fly_progress, 0.0, 1.0, 0.0, 5.0);
    progress_position_prev(p, "rightWing", fly_progress, 0.0, 1.0, 1.0, 5.0);
    progress_position_prev(p, "leftWing", fly_progress, 0.0, 1.0, 1.0, 5.0);
    progress_position_prev(p, "rightLeg", fly_progress, 0.0, -2.0, 0.0, 5.0);
    progress_position_prev(p, "leftLeg", fly_progress, 0.0, -2.0, 0.0, 5.0);

    progress_rotation_prev(p, "rightWing", flap_amount, rad(-70.0), 0.0, rad(70.0), 1.0);
    progress_rotation_prev(p, "leftWing", flap_amount, rad(-70.0), 0.0, rad(-70.0), 1.0);
    progress_rotation_prev(p, "crest", crest_amount, rad(20.0), 0.0, 0.0, 1.0);
    progress_rotation_prev(p, "head", bite_progress, rad(60.0), 0.0, 0.0, 5.0);

    let ws = 1.0 + fly_progress * 0.1;
    p.get("leftWing")[6..9].copy_from_slice(&[ws, ws, ws]);
    p.get("rightWing")[6..9].copy_from_slice(&[ws, ws, ws]);

    flap(
        p,
        "leftWing",
        flap_speed,
        flap_degree * 5.0,
        true,
        -1.0,
        0.0,
        s.age,
        flap_amount,
    );
    flap(
        p,
        "rightWing",
        flap_speed,
        flap_degree * 5.0,
        false,
        -1.0,
        0.0,
        s.age,
        flap_amount,
    );
    swing(
        p,
        "leftWing",
        flap_speed,
        flap_degree * 2.0,
        false,
        0.0,
        0.0,
        s.age,
        flap_amount,
    );
    swing(
        p,
        "rightWing",
        flap_speed,
        flap_degree * 2.0,
        false,
        0.0,
        0.0,
        s.age,
        flap_amount,
    );
    walk(
        p,
        "leftWing",
        flap_speed,
        flap_degree * 2.0,
        false,
        1.0,
        0.0,
        s.age,
        flap_amount,
    );
    walk(
        p,
        "rightWing",
        flap_speed,
        flap_degree * 2.0,
        false,
        1.0,
        0.0,
        s.age,
        flap_amount,
    );
    walk(
        p,
        "tail",
        flap_speed,
        flap_degree * 0.3,
        false,
        -3.0,
        -0.1,
        s.age,
        flap_amount,
    );
    bob(
        p,
        "body",
        flap_speed,
        flap_degree * 10.0,
        false,
        s.age,
        flap_amount,
    );
    bob(
        p,
        "head",
        flap_speed,
        flap_degree * -6.0,
        false,
        s.age,
        flap_amount,
    );

    if fly_progress <= 0.0 {
        bob(
            p,
            "body",
            walk_speed,
            walk_degree * 1.3,
            true,
            s.pos,
            s.speed,
        );
        walk(
            p,
            "rightLeg",
            walk_speed,
            walk_degree * 1.85,
            false,
            0.0,
            0.2,
            s.pos,
            s.speed,
        );
        walk(
            p,
            "leftLeg",
            walk_speed,
            walk_degree * 1.85,
            true,
            0.0,
            0.2,
            s.pos,
            s.speed,
        );
        walk(
            p,
            "head",
            walk_speed,
            walk_degree * 0.2,
            false,
            2.0,
            -0.01,
            s.pos,
            s.speed,
        );
        walk(
            p,
            "tail",
            walk_speed,
            walk_degree * 0.5,
            false,
            1.0,
            0.0,
            s.pos,
            s.speed,
        );
    }
    walk(
        p,
        "tail",
        idle_speed,
        idle_degree,
        false,
        1.0,
        0.0,
        s.age,
        1.0,
    );
    walk(
        p,
        "crest",
        idle_speed,
        idle_degree,
        false,
        2.0,
        0.0,
        s.age,
        1.0,
    );
    bob(p, "head", idle_speed, idle_degree * 1.5, true, s.age, 1.0);
    face_target(p, s.y_rot, s.x_rot, 1.3, &["head"]);
    p.get("body")[3] += rad(bird_pitch * fly_progress * 0.2);

    if st.feed_time > 0 {
        flap(p, "head", 0.4, 0.4, false, 1.0, 0.0, s.age, 1.0);
    }
    if st.sing_time > 0 {
        flap(p, "head", 0.4, 0.4, false, 1.0, 0.0, s.age, 1.0);
        walk(p, "crest", 0.4, 0.3, false, 1.0, 0.1, s.age, 1.0);
        swing(p, "head", 0.4, 0.4, false, 2.0, 0.0, s.age, 1.0);
        p.get("head")[2] += (s.age * -0.4 - 1.0).sin();
    }
    let scale = if m.is_baby() { 0.45 } else { 0.9 };
    p.get("root")[6..9].copy_from_slice(&[scale, scale, scale]);
    if m.is_baby() {
        p.get("head")[6..9].copy_from_slice(&[1.35, 1.35, 1.35]);
    }
}

// ---------------------------------------------------------------------------
// 8. ModelBlobfish & ModelBlobfishDepressurized
// ---------------------------------------------------------------------------

fn build_blobfish_model() -> Part {
    let b = BoxBuilder::new(32.0, 32.0);
    let nose = b.part(
        "nose",
        [0.0, -0.5, -8.0],
        [0.0, 0.0, 0.0],
        &[([-2.0, -1.0, -1.0], [4.0, 2.0, 1.0], [0.0, 19.0], 0.0, false)],
        vec![],
    );
    let tail_fin = b.part(
        "tail_fin",
        [0.0, -1.45, 0.0],
        [0.0, 0.0, 0.0],
        &[([0.0, -2.0, -1.0], [0.0, 6.0, 10.0], [0.0, 14.0], 0.0, false)],
        vec![],
    );
    let tail = b.part(
        "tail",
        [0.0, 0.25, 0.0],
        [0.0, 0.0, 0.0],
        &[(
            [-2.0, -2.25, 0.0],
            [4.0, 4.0, 4.0],
            [11.0, 14.0],
            0.0,
            false,
        )],
        vec![tail_fin],
    );
    let fin_left = b.part(
        "fin_left",
        [3.0, 1.0, -4.0],
        [0.0, -0.6109, 0.0],
        &[([0.0, -1.5, 0.0], [3.0, 3.0, 0.0], [0.0, 0.0], 0.0, false)],
        vec![],
    );
    let fin_right = b.part(
        "fin_right",
        [-3.0, 1.0, -4.0],
        [0.0, 0.6109, 0.0],
        &[([-3.0, -1.5, 0.0], [3.0, 3.0, 0.0], [0.0, 0.0], 0.0, true)],
        vec![],
    );
    let body = b.part(
        "body",
        [0.0, -2.5, 1.0],
        [0.0, 0.0, 0.0],
        &[([-3.0, -2.5, -8.0], [6.0, 5.0, 8.0], [0.0, 0.0], 0.0, false)],
        vec![nose, tail, fin_left, fin_right],
    );
    b.part("root", [0.0, 24.0, 0.0], [0.0, 0.0, 0.0], &[], vec![body])
}

fn build_blobfish_depressurized_model() -> Part {
    let b = BoxBuilder::new(64.0, 64.0);
    let nose = b.part(
        "nose",
        [0.0, -0.5, -9.0],
        [0.0, 0.0, 0.0],
        &[([-1.5, -1.0, -1.0], [3.0, 2.0, 1.0], [0.0, 0.0], 0.0, false)],
        vec![],
    );
    let tail_fin = b.part(
        "tail_fin",
        [0.0, -0.25, 4.0],
        [0.0, 0.0, 0.0],
        &[([0.0, -3.0, 0.0], [0.0, 5.0, 5.0], [16.0, 21.0], 0.0, false)],
        vec![],
    );
    let tail = b.part(
        "tail",
        [0.0, 0.75, 0.0],
        [0.0, 0.0, 0.0],
        &[([-3.0, -3.25, 0.0], [6.0, 5.0, 4.0], [0.0, 16.0], 0.0, false)],
        vec![tail_fin],
    );
    let fin_left = b.part(
        "fin_left",
        [4.0, 2.0, -4.0],
        [-FRAC_PI_2, 0.0, 0.0],
        &[([0.0, -1.5, 0.0], [3.0, 3.0, 0.0], [0.0, 4.0], 0.0, false)],
        vec![],
    );
    let fin_right = b.part(
        "fin_right",
        [-4.0, 2.0, -4.0],
        [-FRAC_PI_2, 0.0, 0.0],
        &[([-3.0, -1.5, 0.0], [3.0, 3.0, 0.0], [0.0, 4.0], 0.0, true)],
        vec![],
    );
    let body = b.part(
        "body",
        [0.0, -2.5, 1.0],
        [0.0, 0.0, 0.0],
        &[([-4.0, -3.5, -9.0], [8.0, 6.0, 9.0], [0.0, 0.0], 0.0, false)],
        vec![nose, tail, fin_left, fin_right],
    );
    b.part("root", [0.0, 24.0, 0.0], [0.0, 0.0, 0.0], &[], vec![body])
}

fn anim_blobfish(m: &Mob, s: &State, p: &mut Poses) {
    let st = anim_progress(m);
    let swim_speed = 1.5;
    let swim_degree = 0.85;
    let dep = st.depressurized || !m.fluids.in_water;
    if !dep || !m.on_ground {
        p.get("body")[3] += rad(s.x_rot);
    }
    if dep {
        swing(
            p,
            "tail",
            swim_speed,
            swim_degree * 0.5,
            false,
            0.0,
            0.0,
            s.pos,
            s.speed,
        );
        swing(
            p,
            "tail_fin",
            swim_speed,
            swim_degree * 0.5,
            false,
            0.0,
            0.0,
            s.pos,
            s.speed,
        );
        flap(
            p,
            "fin_left",
            swim_speed,
            swim_degree,
            false,
            3.0,
            -0.3,
            s.pos,
            s.speed,
        );
        flap(
            p,
            "fin_right",
            swim_speed,
            swim_degree,
            true,
            3.0,
            -0.3,
            s.pos,
            s.speed,
        );
        let squish = lerp(st.prev_squish, st.squish, s.partial);
        let sy = squish + 1.0;
        p.get("body")[6..9].copy_from_slice(&[1.0, sy, 1.0]);
        p.get("body")[1] += squish * -5.0;
    } else {
        swing(
            p,
            "tail",
            swim_speed,
            swim_degree,
            false,
            0.0,
            0.0,
            s.pos,
            s.speed,
        );
        swing(
            p,
            "tail_fin",
            swim_speed,
            swim_degree * 0.3,
            false,
            0.0,
            0.0,
            s.pos,
            s.speed,
        );
        swing(
            p,
            "fin_left",
            swim_speed,
            swim_degree,
            false,
            3.0,
            -0.3,
            s.pos,
            s.speed,
        );
        swing(
            p,
            "fin_right",
            swim_speed,
            swim_degree,
            true,
            3.0,
            -0.3,
            s.pos,
            s.speed,
        );
    }
    let scale = st.blobfish_scale.max(0.4);
    p.get("root")[6..9].copy_from_slice(&[scale, scale, scale]);
}

// ---------------------------------------------------------------------------
// 9. ModelCrimsonMosquito (128x128)
// ---------------------------------------------------------------------------

fn build_crimson_mosquito_model() -> Part {
    let b = BoxBuilder::new(128.0, 128.0);
    let wing_l = b.part(
        "wingL",
        [2.7, -3.2, -0.75],
        [0.0, 0.0, 0.0],
        &[([0.0, 0.0, -1.0], [18.0, 0.0, 5.0], [37.0, 59.0], 0.0, false)],
        vec![],
    );
    let wing_r = b.part(
        "wingR",
        [-2.7, -3.2, -0.75],
        [0.0, 0.0, 0.0],
        &[(
            [-18.0, 0.0, -1.0],
            [18.0, 0.0, 5.0],
            [37.0, 53.0],
            0.0,
            false,
        )],
        vec![],
    );
    let leg_l1 = b.part(
        "legL1",
        [0.0, 0.0, 0.0],
        [0.0, FRAC_PI_6, 0.0],
        &[([0.0, -8.0, 0.0], [18.0, 15.0, 0.0], [0.0, 51.0], 0.0, false)],
        vec![],
    );
    let leg_l2 = b.part(
        "legL2",
        [0.0, 0.0, 0.4],
        [0.0, 0.0, 0.0],
        &[(
            [0.0, -8.0, 0.0],
            [18.0, 15.0, 0.0],
            [37.0, 16.0],
            0.0,
            false,
        )],
        vec![],
    );
    let leg_l3 = b.part(
        "legL3",
        [0.0, 0.0, 0.9],
        [0.0, -0.8727, 0.0],
        &[([0.0, -8.0, 0.0], [18.0, 15.0, 0.0], [37.0, 0.0], 0.0, false)],
        vec![],
    );
    let legs_l = b.part(
        "legsL",
        [3.0, 2.5, -2.75],
        [0.0, 0.0, 0.0],
        &[],
        vec![leg_l1, leg_l2, leg_l3],
    );

    let leg_r1 = b.part(
        "legR1",
        [0.0, 0.0, 0.0],
        [0.0, -FRAC_PI_6, 0.0],
        &[(
            [-18.0, -8.0, 0.0],
            [18.0, 15.0, 0.0],
            [37.0, 37.0],
            0.0,
            false,
        )],
        vec![],
    );
    let leg_r2 = b.part(
        "legR2",
        [0.0, 0.0, 0.4],
        [0.0, 0.0, 0.0],
        &[(
            [-18.0, -8.0, 0.0],
            [18.0, 15.0, 0.0],
            [0.0, 35.0],
            0.0,
            false,
        )],
        vec![],
    );
    let leg_r3 = b.part(
        "legR3",
        [0.0, 0.0, 0.9],
        [0.0, 0.8727, 0.0],
        &[(
            [-18.0, -8.0, 0.0],
            [18.0, 15.0, 0.0],
            [0.0, 19.0],
            0.0,
            false,
        )],
        vec![],
    );
    let legs_r = b.part(
        "legsR",
        [-3.0, 2.5, -2.75],
        [0.0, 0.0, 0.0],
        &[],
        vec![leg_r1, leg_r2, leg_r3],
    );

    let tail = b.part(
        "tail",
        [0.0, -1.5, 2.25],
        [0.0, 0.0, 0.0],
        &[(
            [-2.0, -1.4, 0.0],
            [4.0, 4.0, 16.0],
            [48.0, 83.0],
            0.0,
            false,
        )],
        vec![],
    );
    let ant_l = b.part(
        "antennaL",
        [1.0, -0.1, -4.0],
        [1.2217, -0.48, 0.0436],
        &[([0.0, -8.0, 0.0], [0.0, 8.0, 2.0], [5.0, 0.0], 0.0, false)],
        vec![],
    );
    let ant_r = b.part(
        "antennaR",
        [-1.0, -0.1, -4.0],
        [1.2217, 0.48, -0.0436],
        &[([0.0, -8.0, 0.0], [0.0, 8.0, 2.0], [0.0, 0.0], 0.0, false)],
        vec![],
    );
    let mouth = b.part(
        "mouth",
        [0.0, 2.0, -3.5],
        [-1.0036, 0.0, 0.0],
        &[([-0.5, 0.0, -1.0], [1.0, 8.0, 1.0], [23.0, 0.0], 0.0, false)],
        vec![],
    );
    let head = b.part(
        "head",
        [0.0, 0.5, -3.75],
        [0.0, 0.0, 0.0],
        &[(
            [-2.0, -2.0, -4.0],
            [4.0, 4.0, 4.0],
            [56.0, 65.0],
            0.0,
            false,
        )],
        vec![ant_l, ant_r, mouth],
    );
    let body = b.part(
        "body",
        [0.0, -9.5, -0.25],
        [0.0, 0.0, 0.0],
        &[(
            [-3.0, -3.5, -3.75],
            [6.0, 6.0, 6.0],
            [31.0, 65.0],
            0.0,
            false,
        )],
        vec![wing_l, wing_r, legs_l, legs_r, tail, head],
    );
    b.part("root", [0.0, 24.0, 0.0], [0.0, 0.0, 0.0], &[], vec![body])
}

fn anim_crimson_mosquito(m: &Mob, s: &State, p: &mut Poses) {
    let st = anim_progress(m);
    let (fly_speed, fly_degree) = (0.5, 0.5);
    let fly_progress = lerp(st.prev_fly, st.fly, s.partial);
    let shoot_progress = lerp(st.prev_shoot, st.shoot, s.partial);

    walk(
        p,
        "antennaR",
        fly_speed,
        fly_degree * 0.15,
        false,
        0.0,
        0.1,
        s.age,
        1.0,
    );
    walk(
        p,
        "antennaL",
        fly_speed,
        fly_degree * 0.15,
        false,
        0.0,
        0.1,
        s.age,
        1.0,
    );
    progress_rotation_prev(p, "head", shoot_progress, rad(-10.0), 0.0, 0.0, 5.0);
    progress_rotation_prev(p, "mouth", shoot_progress, rad(-20.0), 0.0, 0.0, 5.0);

    if m.extra.passenger {
        progress_rotation_prev(p, "body", 5.0, rad(-90.0), rad(180.0), 0.0, 5.0);
        progress_rotation_prev(p, "head", 5.0, rad(40.0), 0.0, 0.0, 5.0);
        progress_rotation_prev(p, "mouth", 5.0, rad(10.0), 0.0, 0.0, 5.0);
        for leg in ["legR1", "legR2", "legR3"] {
            progress_rotation_prev(p, leg, 5.0, 0.0, 0.0, rad(-50.0), 5.0);
        }
        for leg in ["legL1", "legL2", "legL3"] {
            progress_rotation_prev(p, leg, 5.0, 0.0, 0.0, rad(50.0), 5.0);
        }
        p.get("mouth")[7] = 0.85 + s.age.sin() * 0.15;
    } else if shoot_progress > 0.0 {
        p.get("mouth")[6..9].copy_from_slice(&[
            1.0 + shoot_progress * 0.1,
            1.0 - shoot_progress * 0.1,
            1.0 + shoot_progress * 0.1,
        ]);
    }

    if fly_progress > 0.0 || st.wing_flap > 0 {
        flap(
            p,
            "wingL",
            fly_speed * 3.3,
            fly_degree,
            true,
            0.0,
            0.2,
            s.age,
            1.0,
        );
        flap(
            p,
            "wingR",
            fly_speed * 3.3,
            fly_degree,
            false,
            0.0,
            0.2,
            s.age,
            1.0,
        );
    } else {
        p.get("wingR")[3] += rad(30.0);
        p.get("wingR")[4] += rad(70.0);
        p.get("wingL")[3] += rad(30.0);
        p.get("wingL")[4] += rad(-70.0);
    }

    if fly_progress > 0.0 {
        progress_position_prev(p, "body", fly_progress, 0.0, -10.0, 0.0, 5.0);
        progress_rotation_prev(p, "legL1", fly_progress, 0.0, rad(-30.0), rad(60.0), 5.0);
        progress_rotation_prev(p, "legR1", fly_progress, 0.0, rad(30.0), rad(-60.0), 5.0);
        progress_rotation_prev(p, "legL2", fly_progress, 0.0, rad(-20.0), rad(60.0), 5.0);
        progress_rotation_prev(p, "legR2", fly_progress, 0.0, rad(20.0), rad(-60.0), 5.0);
        progress_rotation_prev(p, "legL3", fly_progress, 0.0, rad(-5.0), rad(60.0), 5.0);
        progress_rotation_prev(p, "legR3", fly_progress, 0.0, rad(5.0), rad(-60.0), 5.0);
        bob(
            p,
            "body",
            fly_speed * 0.5,
            fly_degree * 5.0,
            false,
            s.age,
            1.0,
        );
        flap(
            p,
            "legL1",
            fly_speed,
            fly_degree * 0.5,
            true,
            1.0,
            0.1,
            s.age,
            1.0,
        );
        flap(
            p,
            "legR1",
            fly_speed,
            fly_degree * 0.5,
            false,
            1.0,
            0.1,
            s.age,
            1.0,
        );
        flap(
            p,
            "legL2",
            fly_speed,
            fly_degree * 0.5,
            true,
            2.0,
            0.1,
            s.age,
            1.0,
        );
        flap(
            p,
            "legR2",
            fly_speed,
            fly_degree * 0.5,
            false,
            2.0,
            0.1,
            s.age,
            1.0,
        );
        flap(
            p,
            "legL3",
            fly_speed,
            fly_degree * 0.5,
            true,
            2.0,
            0.1,
            s.age,
            1.0,
        );
        flap(
            p,
            "legR3",
            fly_speed,
            fly_degree * 0.5,
            false,
            2.0,
            0.1,
            s.age,
            1.0,
        );
        walk(
            p,
            "tail",
            fly_speed,
            fly_degree * 0.15,
            false,
            0.0,
            -0.1,
            s.age,
            1.0,
        );
    }

    let blood = st.blood_level as f32;
    let bloat = 1.0 + blood * 0.1;
    p.get("tail")[3] -= blood * 0.05;
    p.get("tail")[6..9].copy_from_slice(&[bloat, bloat, bloat]);
    if st.sick {
        p.get("root")[4] += (s.age * 7.0).cos() * PI * 0.15;
    }
    let ms = m.model_scale().max(0.4) * 1.2;
    p.get("root")[6..9].copy_from_slice(&[ms, ms, ms]);
}
