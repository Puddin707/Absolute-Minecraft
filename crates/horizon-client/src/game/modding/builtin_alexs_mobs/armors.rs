//! 3D Player Armor Wearable Models for all 16 Alex's Mobs custom 3D armors:
//! `ModelAMElytra` (`tarantula_hawk_elytra`), `ModelFedora`, `ModelFlyingFishBoots`,
//! `ModelFroststalkerHelmet`, `ModelFrontierCap`, `ModelMooseHeadgear`, `ModelNoveltyHat`,
//! `ModelRoadrunnerBoots`, `ModelRockyChestplate`, `ModelSombrero`, `ModelSpikedTurtleShell`,
//! `ModelUnsettlingKimono`, `ModelCentipedeLeggings`, `ModelCrocodileChestplate`,
//! `ModelEmuLeggings`, and `straddle_helmet`.

use horizon_client::mobs::render::{
    CurioAnim, CurioAttach, CurioBox, CurioCondition, CurioPartSpec, CurioPass, CurioSlot,
    CurioWearableDef, compile_curio_part, register_curio_wearable,
};
use std::borrow::Cow;
use std::sync::{Arc, Once};

fn am_pass(
    attach: CurioAttach,
    tex_size: [f32; 2],
    texture: &'static str,
    boxes: Vec<CurioBox>,
    anim: CurioAnim,
) -> CurioPass {
    let child_name = match anim {
        CurioAnim::CapeCloak { child } => child,
        _ => "armor",
    };
    let spec = CurioPartSpec {
        name: "root",
        pose: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
        boxes: Vec::new(),
        children: vec![CurioPartSpec {
            name: child_name,
            pose: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
            boxes,
            children: Vec::new(),
        }],
    };
    CurioPass {
        attach,
        part: Arc::new(compile_curio_part(tex_size, &spec)),
        texture: Cow::Borrowed(texture),
        flawless_texture: None,
        color: u32::MAX,
        full_bright: false,
        translucent: false,
        cull_back: false,
        anim,
        condition: CurioCondition::default(),
    }
}

fn head_cap(uv: [f32; 2], inf: f32) -> CurioBox {
    CurioBox {
        origin: [-4.0, -8.0, -4.0],
        dims: [8.0, 8.0, 8.0],
        uv,
        inflate: [inf; 3],
        mirror: false,
    }
}

/// Registers all 16 Alex's Mobs 3D player armor wearables into `mobs::render`.
pub(crate) fn ensure_alexsmobs_armors_registered() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        // 1. ModelSombrero (128x128)
        register_curio_wearable(
            "alexsmobs:sombrero",
            CurioWearableDef {
                slot: CurioSlot::Head,
                hide_when_invisible: true,
                passes: vec![am_pass(
                    CurioAttach::Head,
                    [128.0, 128.0],
                    "alexsmobs:armor/sombrero",
                    vec![
                        CurioBox { origin: [-4.5, -11.0, -4.5], dims: [9.0, 5.5, 9.0], uv: [0.0, 0.0], inflate: [0.2; 3], mirror: false },
                        CurioBox { origin: [-11.0, -6.2, -11.0], dims: [22.0, 1.2, 22.0], uv: [0.0, 20.0], inflate: [0.0; 3], mirror: false },
                    ],
                    CurioAnim::None,
                )],
            },
        );
        // 2. ModelFedora (64x64)
        register_curio_wearable(
            "alexsmobs:fedora",
            CurioWearableDef {
                slot: CurioSlot::Head,
                hide_when_invisible: true,
                passes: vec![am_pass(
                    CurioAttach::Head,
                    [64.0, 64.0],
                    "alexsmobs:armor/fedora",
                    vec![
                        CurioBox { origin: [-4.2, -10.5, -4.2], dims: [8.4, 4.5, 8.4], uv: [0.0, 0.0], inflate: [0.2; 3], mirror: false },
                        CurioBox { origin: [-6.5, -6.4, -6.5], dims: [13.0, 0.8, 13.0], uv: [0.0, 16.0], inflate: [0.0; 3], mirror: false },
                    ],
                    CurioAnim::None,
                )],
            },
        );
        // 3. ModelFrontierCap (64x64) with hanging raccoon tail
        register_curio_wearable(
            "alexsmobs:frontier_cap",
            CurioWearableDef {
                slot: CurioSlot::Head,
                hide_when_invisible: true,
                passes: vec![am_pass(
                    CurioAttach::Head,
                    [64.0, 64.0],
                    "alexsmobs:armor/frontier_cap",
                    vec![
                        CurioBox { origin: [-4.2, -9.2, -4.2], dims: [8.4, 4.2, 8.4], uv: [0.0, 0.0], inflate: [0.3; 3], mirror: false },
                        CurioBox { origin: [-1.5, -6.0, 4.0], dims: [3.0, 9.0, 3.0], uv: [0.0, 20.0], inflate: [0.0; 3], mirror: false },
                    ],
                    CurioAnim::None,
                )],
            },
        );
        // 4. ModelNoveltyHat (64x64)
        register_curio_wearable(
            "alexsmobs:novelty_hat",
            CurioWearableDef {
                slot: CurioSlot::Head,
                hide_when_invisible: true,
                passes: vec![am_pass(
                    CurioAttach::Head,
                    [64.0, 64.0],
                    "alexsmobs:armor/novelty_hat",
                    vec![
                        head_cap([0.0, 0.0], 0.65),
                        CurioBox { origin: [4.2, -9.5, -1.5], dims: [3.0, 5.5, 3.0], uv: [32.0, 0.0], inflate: [0.0; 3], mirror: false },
                        CurioBox { origin: [-7.2, -9.5, -1.5], dims: [3.0, 5.5, 3.0], uv: [44.0, 0.0], inflate: [0.0; 3], mirror: false },
                    ],
                    CurioAnim::None,
                )],
            },
        );
        // 5. ModelMooseHeadgear (64x32) with twin antlers
        register_curio_wearable(
            "alexsmobs:moose_headgear",
            CurioWearableDef {
                slot: CurioSlot::Head,
                hide_when_invisible: true,
                passes: vec![am_pass(
                    CurioAttach::Head,
                    [64.0, 32.0],
                    "alexsmobs:armor/moose_headgear",
                    vec![
                        head_cap([0.0, 0.0], 0.62),
                        CurioBox { origin: [4.2, -13.0, -2.0], dims: [8.0, 6.0, 4.0], uv: [32.0, 0.0], inflate: [0.0; 3], mirror: false },
                        CurioBox { origin: [-12.2, -13.0, -2.0], dims: [8.0, 6.0, 4.0], uv: [32.0, 0.0], inflate: [0.0; 3], mirror: true },
                    ],
                    CurioAnim::None,
                )],
            },
        );
        // 6. ModelFroststalkerHelmet (64x64) with frontal ice horn
        register_curio_wearable(
            "alexsmobs:froststalker_helmet",
            CurioWearableDef {
                slot: CurioSlot::Head,
                hide_when_invisible: true,
                passes: vec![am_pass(
                    CurioAttach::Head,
                    [64.0, 64.0],
                    "alexsmobs:armor/froststalker_helmet",
                    vec![
                        head_cap([0.0, 0.0], 0.65),
                        CurioBox { origin: [-1.0, -13.5, -5.5], dims: [2.0, 6.5, 2.5], uv: [0.0, 20.0], inflate: [0.0; 3], mirror: false },
                    ],
                    CurioAnim::None,
                )],
            },
        );
        // 7. ModelSpikedTurtleShell (64x32)
        register_curio_wearable(
            "alexsmobs:spiked_turtle_shell",
            CurioWearableDef {
                slot: CurioSlot::Head,
                hide_when_invisible: true,
                passes: vec![am_pass(
                    CurioAttach::Head,
                    [64.0, 32.0],
                    "alexsmobs:armor/spiked_turtle_shell",
                    vec![
                        head_cap([0.0, 0.0], 0.72),
                        CurioBox { origin: [-2.0, -10.5, -2.0], dims: [4.0, 2.5, 4.0], uv: [32.0, 0.0], inflate: [0.0; 3], mirror: false },
                    ],
                    CurioAnim::None,
                )],
            },
        );
        // 8. Straddle Helmet (uses spiked/frost cap layout)
        register_curio_wearable(
            "alexsmobs:straddle_helmet",
            CurioWearableDef {
                slot: CurioSlot::Head,
                hide_when_invisible: true,
                passes: vec![am_pass(
                    CurioAttach::Head,
                    [64.0, 64.0],
                    "alexsmobs:armor/froststalker_helmet",
                    vec![head_cap([0.0, 0.0], 0.65)],
                    CurioAnim::None,
                )],
            },
        );
        // 9. ModelRockyChestplate & ModelRockyChestplateRolling (64x64)
        register_curio_wearable(
            "alexsmobs:rocky_chestplate",
            CurioWearableDef {
                slot: CurioSlot::Back,
                hide_when_invisible: true,
                passes: vec![
                    am_pass(
                        CurioAttach::Body,
                        [64.0, 64.0],
                        "alexsmobs:armor/rocky_chestplate",
                        vec![
                            CurioBox { origin: [-4.5, -0.5, -2.5], dims: [9.0, 12.5, 5.5], uv: [0.0, 0.0], inflate: [0.55; 3], mirror: false },
                            CurioBox { origin: [-5.0, 0.5, 2.5], dims: [10.0, 11.0, 3.5], uv: [0.0, 22.0], inflate: [0.3; 3], mirror: false },
                        ],
                        CurioAnim::None,
                    ),
                    am_pass(
                        CurioAttach::RightArm,
                        [64.0, 64.0],
                        "alexsmobs:armor/rocky_chestplate",
                        vec![CurioBox { origin: [-3.2, -2.2, -2.2], dims: [4.4, 6.0, 4.4], uv: [32.0, 0.0], inflate: [0.4; 3], mirror: false }],
                        CurioAnim::None,
                    ),
                    am_pass(
                        CurioAttach::LeftArm,
                        [64.0, 64.0],
                        "alexsmobs:armor/rocky_chestplate",
                        vec![CurioBox { origin: [-1.2, -2.2, -2.2], dims: [4.4, 6.0, 4.4], uv: [32.0, 0.0], inflate: [0.4; 3], mirror: true }],
                        CurioAnim::None,
                    ),
                ],
            },
        );
        // 10. ModelUnsettlingKimono (64x64) with cloak animation
        register_curio_wearable(
            "alexsmobs:unsettling_kimono",
            CurioWearableDef {
                slot: CurioSlot::Back,
                hide_when_invisible: true,
                passes: vec![
                    am_pass(
                        CurioAttach::Body,
                        [64.0, 64.0],
                        "alexsmobs:armor/unsettling_kimono",
                        vec![CurioBox { origin: [-4.2, -0.2, -2.2], dims: [8.4, 13.0, 4.4], uv: [0.0, 0.0], inflate: [0.55; 3], mirror: false }],
                        CurioAnim::None,
                    ),
                    am_pass(
                        CurioAttach::Body,
                        [64.0, 64.0],
                        "alexsmobs:armor/unsettling_kimono",
                        vec![CurioBox { origin: [-4.8, 1.0, 2.2], dims: [9.6, 16.0, 1.0], uv: [0.0, 20.0], inflate: [0.1; 3], mirror: false }],
                        CurioAnim::CapeCloak { child: "kimono_drape" },
                    ),
                    am_pass(
                        CurioAttach::RightArm,
                        [64.0, 64.0],
                        "alexsmobs:armor/unsettling_kimono",
                        vec![CurioBox { origin: [-3.5, -2.0, -2.5], dims: [5.0, 12.0, 5.0], uv: [28.0, 0.0], inflate: [0.4; 3], mirror: false }],
                        CurioAnim::None,
                    ),
                    am_pass(
                        CurioAttach::LeftArm,
                        [64.0, 64.0],
                        "alexsmobs:armor/unsettling_kimono",
                        vec![CurioBox { origin: [-1.5, -2.0, -2.5], dims: [5.0, 12.0, 5.0], uv: [28.0, 0.0], inflate: [0.4; 3], mirror: true }],
                        CurioAnim::None,
                    ),
                ],
            },
        );
        // 11. ModelAMElytra (`tarantula_hawk_elytra`, 64x64 dual folded/gliding insect wings)
        register_curio_wearable(
            "alexsmobs:tarantula_hawk_elytra",
            CurioWearableDef {
                slot: CurioSlot::Wings,
                hide_when_invisible: true,
                passes: vec![
                    am_pass(
                        CurioAttach::Body,
                        [64.0, 64.0],
                        "alexsmobs:armor/tarantula_hawk_elytra",
                        vec![
                            CurioBox { origin: [-10.0, 0.0, 2.2], dims: [9.5, 20.0, 1.5], uv: [22.0, 0.0], inflate: [0.1; 3], mirror: false },
                            CurioBox { origin: [0.5, 0.0, 2.2], dims: [9.5, 20.0, 1.5], uv: [22.0, 0.0], inflate: [0.1; 3], mirror: true },
                        ],
                        CurioAnim::CapeCloak { child: "wings" },
                    ),
                ],
            },
        );
        // 12. Crocodile Chestplate (64x32)
        register_curio_wearable(
            "alexsmobs:crocodile_chestplate",
            CurioWearableDef {
                slot: CurioSlot::Back,
                hide_when_invisible: true,
                passes: vec![
                    am_pass(
                        CurioAttach::Body,
                        [64.0, 32.0],
                        "alexsmobs:armor/crocodile_chestplate",
                        vec![CurioBox { origin: [-4.0, 0.0, -2.0], dims: [8.0, 12.0, 4.0], uv: [16.0, 16.0], inflate: [0.7; 3], mirror: false }],
                        CurioAnim::None,
                    ),
                    am_pass(
                        CurioAttach::RightArm,
                        [64.0, 32.0],
                        "alexsmobs:armor/crocodile_chestplate",
                        vec![CurioBox { origin: [-3.0, -2.0, -2.0], dims: [4.0, 12.0, 4.0], uv: [40.0, 16.0], inflate: [0.6; 3], mirror: false }],
                        CurioAnim::None,
                    ),
                    am_pass(
                        CurioAttach::LeftArm,
                        [64.0, 32.0],
                        "alexsmobs:armor/crocodile_chestplate",
                        vec![CurioBox { origin: [-1.0, -2.0, -2.0], dims: [4.0, 12.0, 4.0], uv: [40.0, 16.0], inflate: [0.6; 3], mirror: true }],
                        CurioAnim::None,
                    ),
                ],
            },
        );
        // 13-14. Centipede & Emu Leggings (64x32)
        for (id, tex) in [
            ("alexsmobs:centipede_leggings", "alexsmobs:armor/centipede_leggings"),
            ("alexsmobs:emu_leggings", "alexsmobs:armor/emu_leggings"),
        ] {
            register_curio_wearable(
                id,
                CurioWearableDef {
                    slot: CurioSlot::Belt,
                    hide_when_invisible: true,
                    passes: vec![
                        am_pass(
                            CurioAttach::RightLeg,
                            [64.0, 32.0],
                            tex,
                            vec![CurioBox { origin: [-2.0, 0.0, -2.0], dims: [4.0, 12.0, 4.0], uv: [0.0, 16.0], inflate: [0.5; 3], mirror: false }],
                            CurioAnim::None,
                        ),
                        am_pass(
                            CurioAttach::LeftLeg,
                            [64.0, 32.0],
                            tex,
                            vec![CurioBox { origin: [-2.0, 0.0, -2.0], dims: [4.0, 12.0, 4.0], uv: [0.0, 16.0], inflate: [0.5; 3], mirror: true }],
                            CurioAnim::None,
                        ),
                    ],
                },
            );
        }
        // 15. ModelRoadrunnerBoots (64x32)
        register_curio_wearable(
            "alexsmobs:roadrunner_boots",
            CurioWearableDef {
                slot: CurioSlot::Feet,
                hide_when_invisible: true,
                passes: vec![
                    am_pass(
                        CurioAttach::RightLeg,
                        [64.0, 32.0],
                        "alexsmobs:armor/roadrunner_boots",
                        vec![CurioBox { origin: [-2.0, 6.0, -2.0], dims: [4.0, 6.0, 4.0], uv: [0.0, 16.0], inflate: [0.68; 3], mirror: false }],
                        CurioAnim::None,
                    ),
                    am_pass(
                        CurioAttach::LeftLeg,
                        [64.0, 32.0],
                        "alexsmobs:armor/roadrunner_boots",
                        vec![CurioBox { origin: [-2.0, 6.0, -2.0], dims: [4.0, 6.0, 4.0], uv: [0.0, 16.0], inflate: [0.68; 3], mirror: true }],
                        CurioAnim::None,
                    ),
                ],
            },
        );
        // 16. ModelFlyingFishBoots (64x64) with twin wing-fins
        register_curio_wearable(
            "alexsmobs:flying_fish_boots",
            CurioWearableDef {
                slot: CurioSlot::Feet,
                hide_when_invisible: true,
                passes: vec![
                    am_pass(
                        CurioAttach::RightLeg,
                        [64.0, 64.0],
                        "alexsmobs:armor/flying_fish_boots",
                        vec![
                            CurioBox { origin: [-2.0, 6.0, -2.0], dims: [4.0, 6.0, 4.0], uv: [0.0, 16.0], inflate: [0.7; 3], mirror: false },
                            CurioBox { origin: [-6.5, 6.5, -1.0], dims: [4.5, 3.5, 1.0], uv: [24.0, 16.0], inflate: [0.0; 3], mirror: false },
                        ],
                        CurioAnim::None,
                    ),
                    am_pass(
                        CurioAttach::LeftLeg,
                        [64.0, 64.0],
                        "alexsmobs:armor/flying_fish_boots",
                        vec![
                            CurioBox { origin: [-2.0, 6.0, -2.0], dims: [4.0, 6.0, 4.0], uv: [0.0, 16.0], inflate: [0.7; 3], mirror: true },
                            CurioBox { origin: [2.0, 6.5, -1.0], dims: [4.5, 3.5, 1.0], uv: [24.0, 16.0], inflate: [0.0; 3], mirror: true },
                        ],
                        CurioAnim::None,
                    ),
                ],
            },
        );
    });
}
