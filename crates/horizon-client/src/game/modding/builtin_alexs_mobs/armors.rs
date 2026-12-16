//! Auto-generated 1:1 3D Player Armor Models for Alex's Mobs (15 items).
//! Parsed directly from Java `Model*.java + AMModelLayers.java` via `tools/studio/gen_armors.py`.
//! ZERO fabricated geometry — every cube, UV, pivot, rotation, deformation, and emissive layer
//! matches the original Java `LayerDefinition` and PNG texture 1:1.

use horizon_client::mobs::render::{
    CurioAnim, CurioAttach, CurioBox, CurioCondition, CurioPartSpec, CurioPass, CurioSlot,
    CurioWearableDef, compile_curio_part, register_curio_wearable,
};
use std::borrow::Cow;
use std::sync::{Arc, Once};

const ID_POSE: [f32; 9] = [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0];

#[allow(clippy::too_many_arguments)]
fn armor_pass(
    attach: CurioAttach,
    tex_size: [f32; 2],
    texture: &'static str,
    spec: CurioPartSpec,
    full_bright: bool,
    translucent: bool,
    anim: CurioAnim,
) -> CurioPass {
    CurioPass {
        attach,
        part: Arc::new(compile_curio_part(tex_size, &spec)),
        texture: Cow::Borrowed(texture),
        flawless_texture: None,
        color: u32::MAX,
        full_bright,
        translucent,
        cull_back: false,
        anim,
        condition: CurioCondition::default(),
    }
}

/// Registers all 15 1:1 Alex's Mobs 3D player armor wearables into `mobs::render`.
#[allow(clippy::too_many_lines)]
pub(crate) fn ensure_alexsmobs_armors_registered() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        // alexsmobs:sombrero (ModelSombrero, slot=head)
        register_curio_wearable(
            "alexsmobs:sombrero",
            CurioWearableDef {
                slot: CurioSlot::Head,
                hide_when_invisible: true,
                passes: vec![
                    armor_pass(
                        CurioAttach::Head,
                        [128.0, 128.0],
                        "alexsmobs:armor/sombrero",
                        CurioPartSpec {
                            name: "head",
                            pose: ID_POSE,
                            boxes: Vec::new(),
                            children: vec![
                                CurioPartSpec {
                                    name: "sombrero",
                                    pose: ID_POSE,
                                    boxes: vec![
                                        CurioBox { origin: [-4.0, -11.0, -4.0], dims: [8.0, 6.0, 8.0], uv: [0.0, 64.0], inflate: [0.5, 0.5, 0.5], mirror: false },
                                    ],
                                    children: Vec::new(),
                                },
                                CurioPartSpec {
                                    name: "sombrero2",
                                    pose: ID_POSE,
                                    boxes: vec![
                                        CurioBox { origin: [-11.0, -8.0, -11.0], dims: [22.0, 3.0, 22.0], uv: [22.0, 73.0], inflate: [0.5, 0.5, 0.5], mirror: false },
                                    ],
                                    children: Vec::new(),
                                },
                            ],
                        },
                        false,
                        false,
                        CurioAnim::None,
                    ),
                ],
            },
        );
        // alexsmobs:fedora (ModelFedora, slot=head)
        register_curio_wearable(
            "alexsmobs:fedora",
            CurioWearableDef {
                slot: CurioSlot::Head,
                hide_when_invisible: true,
                passes: vec![
                    armor_pass(
                        CurioAttach::Head,
                        [64.0, 64.0],
                        "alexsmobs:armor/fedora",
                        CurioPartSpec {
                            name: "head",
                            pose: ID_POSE,
                            boxes: Vec::new(),
                            children: vec![
                                CurioPartSpec {
                                    name: "fedora",
                                    pose: [0.0, -8.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
                                    boxes: vec![
                                        CurioBox { origin: [-3.0, -3.55, -3.0], dims: [6.0, 4.0, 6.0], uv: [0.0, 44.0], inflate: [0.5, 0.5, 0.5], mirror: false },
                                    ],
                                    children: Vec::new(),
                                },
                                CurioPartSpec {
                                    name: "fedora_shade",
                                    pose: [0.0, -8.05, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
                                    boxes: vec![
                                        CurioBox { origin: [-5.0, -0.5, -5.0], dims: [10.0, 1.0, 10.0], uv: [0.0, 32.0], inflate: [0.5, 0.5, 0.5], mirror: false },
                                    ],
                                    children: Vec::new(),
                                },
                            ],
                        },
                        false,
                        false,
                        CurioAnim::None,
                    ),
                ],
            },
        );
        // alexsmobs:frontier_cap (ModelFrontierCap, slot=head)
        register_curio_wearable(
            "alexsmobs:frontier_cap",
            CurioWearableDef {
                slot: CurioSlot::Head,
                hide_when_invisible: true,
                passes: vec![
                    armor_pass(
                        CurioAttach::Head,
                        [64.0, 64.0],
                        "alexsmobs:armor/frontier_cap",
                        CurioPartSpec {
                            name: "head",
                            pose: ID_POSE,
                            boxes: Vec::new(),
                            children: vec![
                                CurioPartSpec {
                                    name: "frontierhat",
                                    pose: ID_POSE,
                                    boxes: vec![
                                        CurioBox { origin: [-4.0, -10.5, -4.0], dims: [8.0, 4.0, 8.0], uv: [32.0, 32.0], inflate: [0.5, 0.5, 0.5], mirror: false },
                                    ],
                                    children: vec![
                                        CurioPartSpec {
                                            name: "tail",
                                            pose: [4.4, -7.5, 4.5, 0.195651, -0.039095, -0.117286, 1.0, 1.0, 1.0],
                                            boxes: vec![
                                                CurioBox { origin: [-1.5, -0.3, -1.5], dims: [3.0, 13.0, 3.0], uv: [36.0, 46.0], inflate: [0.5, 0.5, 0.5], mirror: false },
                                            ],
                                            children: Vec::new(),
                                        },
                                    ],
                                },
                            ],
                        },
                        false,
                        false,
                        CurioAnim::FrontierTail { child: "tail" },
                    ),
                ],
            },
        );
        // alexsmobs:novelty_hat (ModelNoveltyHat, slot=head)
        register_curio_wearable(
            "alexsmobs:novelty_hat",
            CurioWearableDef {
                slot: CurioSlot::Head,
                hide_when_invisible: true,
                passes: vec![
                    armor_pass(
                        CurioAttach::Head,
                        [64.0, 64.0],
                        "alexsmobs:armor/novelty_hat",
                        CurioPartSpec {
                            name: "head",
                            pose: ID_POSE,
                            boxes: Vec::new(),
                            children: vec![
                                CurioPartSpec {
                                    name: "hat",
                                    pose: [0.0, -6.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
                                    boxes: vec![
                                        CurioBox { origin: [-4.5, -5.0, -4.5], dims: [9.0, 6.0, 9.0], uv: [0.0, 30.0], inflate: [0.0, 0.0, 0.0], mirror: false },
                                        CurioBox { origin: [4.5, -2.0, -2.5], dims: [4.0, 5.0, 4.0], uv: [31.0, 55.0], inflate: [0.0, 0.0, 0.0], mirror: false },
                                        CurioBox { origin: [-8.5, -2.0, -2.5], dims: [4.0, 5.0, 4.0], uv: [31.0, 55.0], inflate: [0.0, 0.0, 0.0], mirror: true },
                                        CurioBox { origin: [-5.5, 1.0, -9.5], dims: [11.0, 0.0, 8.0], uv: [0.0, 46.0], inflate: [0.0, 0.0, 0.0], mirror: false },
                                    ],
                                    children: vec![
                                        CurioPartSpec {
                                            name: "pipes",
                                            pose: [0.0, 2.0, -0.5, -0.6545, 0.0, 0.0, 1.0, 1.0, 1.0],
                                            boxes: vec![
                                                CurioBox { origin: [-7.5, 0.0, 0.0], dims: [15.0, 9.0, 0.0], uv: [0.0, 55.0], inflate: [0.0, 0.0, 0.0], mirror: false },
                                            ],
                                            children: Vec::new(),
                                        },
                                    ],
                                },
                            ],
                        },
                        false,
                        false,
                        CurioAnim::None,
                    ),
                ],
            },
        );
        // alexsmobs:moose_headgear (ModelMooseHeadgear, slot=head)
        register_curio_wearable(
            "alexsmobs:moose_headgear",
            CurioWearableDef {
                slot: CurioSlot::Head,
                hide_when_invisible: true,
                passes: vec![
                    armor_pass(
                        CurioAttach::Head,
                        [64.0, 32.0],
                        "alexsmobs:armor/moose_headgear",
                        CurioPartSpec {
                            name: "head",
                            pose: ID_POSE,
                            boxes: Vec::new(),
                            children: vec![
                                CurioPartSpec {
                                    name: "hornL",
                                    pose: [5.0, -8.0, 1.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
                                    boxes: vec![
                                        CurioBox { origin: [0.0, -5.5, -4.0], dims: [10.0, 6.0, 8.0], uv: [3.0, 17.0], inflate: [0.5, 0.5, 0.5], mirror: false },
                                    ],
                                    children: Vec::new(),
                                },
                                CurioPartSpec {
                                    name: "hornR",
                                    pose: [-5.0, -8.0, 1.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
                                    boxes: vec![
                                        CurioBox { origin: [-10.0, -5.5, -4.0], dims: [10.0, 6.0, 8.0], uv: [3.0, 17.0], inflate: [0.5, 0.5, 0.5], mirror: true },
                                    ],
                                    children: Vec::new(),
                                },
                            ],
                        },
                        false,
                        false,
                        CurioAnim::None,
                    ),
                    armor_pass(
                        CurioAttach::Head,
                        [64.0, 32.0],
                        "alexsmobs:armor/moose_headgear",
                        CurioPartSpec {
                            name: "hat",
                            pose: ID_POSE,
                            boxes: vec![
                                CurioBox { origin: [-4.0, -8.0, -4.0], dims: [8.0, 8.0, 8.0], uv: [32.0, 0.0], inflate: [1.0, 1.0, 1.0], mirror: false },
                            ],
                            children: Vec::new(),
                        },
                        false,
                        false,
                        CurioAnim::None,
                    ),
                ],
            },
        );
        // alexsmobs:spiked_turtle_shell (ModelSpikedTurtleShell, slot=head)
        register_curio_wearable(
            "alexsmobs:spiked_turtle_shell",
            CurioWearableDef {
                slot: CurioSlot::Head,
                hide_when_invisible: true,
                passes: vec![
                    armor_pass(
                        CurioAttach::Head,
                        [64.0, 32.0],
                        "alexsmobs:armor/spiked_turtle_shell",
                        CurioPartSpec {
                            name: "head",
                            pose: ID_POSE,
                            boxes: vec![
                                CurioBox { origin: [-4.0, -8.0, -4.0], dims: [8.0, 8.0, 8.0], uv: [0.0, 0.0], inflate: [0.5, 0.5, 0.5], mirror: false },
                            ],
                            children: vec![
                                CurioPartSpec {
                                    name: "spikes1",
                                    pose: [0.0, 24.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
                                    boxes: vec![
                                        CurioBox { origin: [0.0, -33.0, -4.5], dims: [4.0, 1.0, 9.0], uv: [34.0, 15.0], inflate: [0.5, 0.5, 0.5], mirror: false },
                                    ],
                                    children: Vec::new(),
                                },
                                CurioPartSpec {
                                    name: "spikes2",
                                    pose: [0.0, 24.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
                                    boxes: vec![
                                        CurioBox { origin: [-4.0, -33.0, -4.5], dims: [4.0, 1.0, 9.0], uv: [34.0, 15.0], inflate: [0.5, 0.5, 0.5], mirror: false },
                                    ],
                                    children: Vec::new(),
                                },
                            ],
                        },
                        false,
                        false,
                        CurioAnim::None,
                    ),
                ],
            },
        );
        // alexsmobs:froststalker_helmet (ModelFroststalkerHelmet, slot=head)
        register_curio_wearable(
            "alexsmobs:froststalker_helmet",
            CurioWearableDef {
                slot: CurioSlot::Head,
                hide_when_invisible: true,
                passes: vec![
                    armor_pass(
                        CurioAttach::Head,
                        [64.0, 64.0],
                        "alexsmobs:armor/froststalker_helmet",
                        CurioPartSpec {
                            name: "head",
                            pose: ID_POSE,
                            boxes: vec![
                                CurioBox { origin: [-4.0, -8.0, -4.0], dims: [8.0, 8.0, 8.0], uv: [0.0, 0.0], inflate: [0.5, 0.5, 0.5], mirror: false },
                            ],
                            children: vec![
                                CurioPartSpec {
                                    name: "frost",
                                    pose: ID_POSE,
                                    boxes: vec![
                                        CurioBox { origin: [-3.0, -10.2, -2.8], dims: [6.0, 4.0, 9.0], uv: [0.0, 17.0], inflate: [0.5, 0.5, 0.5], mirror: false },
                                    ],
                                    children: Vec::new(),
                                },
                                CurioPartSpec {
                                    name: "horn",
                                    pose: [0.0, -6.0, -3.0, 1.0472, 0.0, 0.0, 1.0, 1.0, 1.0],
                                    boxes: vec![
                                        CurioBox { origin: [-1.0, -7.0, 2.0], dims: [2.0, 8.0, 2.0], uv: [29.0, 29.0], inflate: [0.2, 0.2, 0.2], mirror: false },
                                    ],
                                    children: Vec::new(),
                                },
                            ],
                        },
                        false,
                        false,
                        CurioAnim::None,
                    ),
                ],
            },
        );
        // alexsmobs:rocky_chestplate (ModelRockyChestplate, slot=chest)
        register_curio_wearable(
            "alexsmobs:rocky_chestplate",
            CurioWearableDef {
                slot: CurioSlot::Back,
                hide_when_invisible: true,
                passes: vec![
                    armor_pass(
                        CurioAttach::Body,
                        [64.0, 64.0],
                        "alexsmobs:armor/rocky_chestplate",
                        CurioPartSpec {
                            name: "body",
                            pose: ID_POSE,
                            boxes: vec![
                                CurioBox { origin: [-4.0, 0.0, -2.0], dims: [8.0, 12.0, 4.0], uv: [16.0, 16.0], inflate: [0.25, 0.25, 0.25], mirror: false },
                            ],
                            children: vec![
                                CurioPartSpec {
                                    name: "BodyRocky",
                                    pose: ID_POSE,
                                    boxes: vec![
                                        CurioBox { origin: [-5.0, -0.5, -2.0], dims: [10.0, 13.0, 9.0], uv: [0.0, 0.0], inflate: [0.7, 0.7, 0.7], mirror: false },
                                        CurioBox { origin: [-4.0, 0.5, 6.0], dims: [8.0, 11.0, 4.0], uv: [0.0, 23.0], inflate: [0.7, 0.7, 0.7], mirror: false },
                                        CurioBox { origin: [-2.0, -0.5, 6.0], dims: [4.0, 13.0, 4.0], uv: [25.0, 34.0], inflate: [0.7, 0.7, 0.7], mirror: false },
                                    ],
                                    children: Vec::new(),
                                },
                            ],
                        },
                        false,
                        false,
                        CurioAnim::None,
                    ),
                    armor_pass(
                        CurioAttach::RightArm,
                        [64.0, 64.0],
                        "alexsmobs:armor/rocky_chestplate",
                        CurioPartSpec {
                            name: "right_arm",
                            pose: ID_POSE,
                            boxes: vec![
                                CurioBox { origin: [-3.0, -2.0, -2.0], dims: [4.0, 12.0, 4.0], uv: [40.0, 16.0], inflate: [0.25, 0.25, 0.25], mirror: false },
                            ],
                            children: vec![
                                CurioPartSpec {
                                    name: "RightArmRocky",
                                    pose: [1.0, 2.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
                                    boxes: vec![
                                        CurioBox { origin: [-5.0, -5.0, -2.1], dims: [6.0, 4.0, 6.0], uv: [25.0, 23.0], inflate: [0.7, 0.7, 0.7], mirror: true },
                                        CurioBox { origin: [-7.0, -7.1, -1.1], dims: [7.0, 6.0, 4.0], uv: [0.0, 39.0], inflate: [0.7, 0.7, 0.7], mirror: true },
                                    ],
                                    children: Vec::new(),
                                },
                            ],
                        },
                        false,
                        false,
                        CurioAnim::None,
                    ),
                    armor_pass(
                        CurioAttach::LeftArm,
                        [64.0, 64.0],
                        "alexsmobs:armor/rocky_chestplate",
                        CurioPartSpec {
                            name: "left_arm",
                            pose: ID_POSE,
                            boxes: vec![
                                CurioBox { origin: [-1.0, -2.0, -2.0], dims: [4.0, 12.0, 4.0], uv: [40.0, 16.0], inflate: [0.25, 0.25, 0.25], mirror: true },
                            ],
                            children: vec![
                                CurioPartSpec {
                                    name: "LeftArmRocky",
                                    pose: [-1.0, 2.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
                                    boxes: vec![
                                        CurioBox { origin: [-1.0, -5.0, -2.1], dims: [6.0, 4.0, 6.0], uv: [25.0, 23.0], inflate: [0.7, 0.7, 0.7], mirror: false },
                                        CurioBox { origin: [0.0, -7.1, -1.1], dims: [7.0, 6.0, 4.0], uv: [0.0, 39.0], inflate: [0.7, 0.7, 0.7], mirror: false },
                                    ],
                                    children: Vec::new(),
                                },
                            ],
                        },
                        false,
                        false,
                        CurioAnim::None,
                    ),
                ],
            },
        );
        // alexsmobs:unsettling_kimono (ModelUnsettlingKimono, slot=chest)
        register_curio_wearable(
            "alexsmobs:unsettling_kimono",
            CurioWearableDef {
                slot: CurioSlot::Back,
                hide_when_invisible: true,
                passes: vec![
                    armor_pass(
                        CurioAttach::Body,
                        [64.0, 64.0],
                        "alexsmobs:armor/unsettling_kimono",
                        CurioPartSpec {
                            name: "body",
                            pose: ID_POSE,
                            boxes: vec![
                                CurioBox { origin: [-4.0, 0.0, -2.0], dims: [8.0, 12.0, 4.0], uv: [16.0, 16.0], inflate: [0.25, 0.25, 0.25], mirror: false },
                            ],
                            children: vec![
                                CurioPartSpec {
                                    name: "body",
                                    pose: ID_POSE,
                                    boxes: vec![
                                        CurioBox { origin: [-4.0, 0.0, -2.0], dims: [8.0, 17.0, 4.0], uv: [0.0, 0.0], inflate: [0.75, 0.75, 0.75], mirror: false },
                                    ],
                                    children: Vec::new(),
                                },
                            ],
                        },
                        false,
                        false,
                        CurioAnim::None,
                    ),
                    armor_pass(
                        CurioAttach::RightArm,
                        [64.0, 64.0],
                        "alexsmobs:armor/unsettling_kimono",
                        CurioPartSpec {
                            name: "right_arm",
                            pose: ID_POSE,
                            boxes: Vec::new(),
                            children: vec![
                                CurioPartSpec {
                                    name: "right_arm",
                                    pose: [0.5, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
                                    boxes: vec![
                                        CurioBox { origin: [-3.0, -2.0, -2.0], dims: [4.0, 16.0, 4.0], uv: [21.0, 18.0], inflate: [0.6, 0.6, 0.6], mirror: true },
                                    ],
                                    children: Vec::new(),
                                },
                            ],
                        },
                        false,
                        false,
                        CurioAnim::None,
                    ),
                    armor_pass(
                        CurioAttach::LeftArm,
                        [64.0, 64.0],
                        "alexsmobs:armor/unsettling_kimono",
                        CurioPartSpec {
                            name: "left_arm",
                            pose: ID_POSE,
                            boxes: Vec::new(),
                            children: vec![
                                CurioPartSpec {
                                    name: "left_arm",
                                    pose: [-0.5, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
                                    boxes: vec![
                                        CurioBox { origin: [-1.0, -2.0, -2.0], dims: [4.0, 16.0, 4.0], uv: [21.0, 18.0], inflate: [0.6, 0.6, 0.6], mirror: false },
                                    ],
                                    children: Vec::new(),
                                },
                            ],
                        },
                        false,
                        false,
                        CurioAnim::None,
                    ),
                ],
            },
        );
        // alexsmobs:tarantula_hawk_elytra (ModelAMElytra, slot=chest)
        register_curio_wearable(
            "alexsmobs:tarantula_hawk_elytra",
            CurioWearableDef {
                slot: CurioSlot::Back,
                hide_when_invisible: true,
                passes: vec![
                    armor_pass(
                        CurioAttach::Body,
                        [64.0, 64.0],
                        "alexsmobs:armor/tarantula_hawk_elytra",
                        CurioPartSpec {
                            name: "body",
                            pose: ID_POSE,
                            boxes: Vec::new(),
                            children: vec![
                                CurioPartSpec {
                                    name: "left_wing",
                                    pose: [5.0, 0.0, 0.0, 0.261799, 0.0, -0.261799, 1.0, 1.0, 1.0],
                                    boxes: vec![
                                        CurioBox { origin: [-10.0, 0.0, 0.0], dims: [10.0, 20.0, 2.0], uv: [32.0, 32.0], inflate: [1.0, 1.0, 1.0], mirror: false },
                                    ],
                                    children: Vec::new(),
                                },
                                CurioPartSpec {
                                    name: "right_wing",
                                    pose: [-5.0, 0.0, 0.0, 0.261799, 0.0, 0.261799, 1.0, 1.0, 1.0],
                                    boxes: vec![
                                        CurioBox { origin: [0.0, 0.0, 0.0], dims: [10.0, 20.0, 2.0], uv: [32.0, 32.0], inflate: [1.0, 1.0, 1.0], mirror: true },
                                    ],
                                    children: Vec::new(),
                                },
                            ],
                        },
                        false,
                        false,
                        CurioAnim::ElytraWings { left: "left_wing", right: "right_wing" },
                    ),
                ],
            },
        );
        // alexsmobs:roadrunner_boots (ModelRoadrunnerBoots, slot=feet)
        register_curio_wearable(
            "alexsmobs:roadrunner_boots",
            CurioWearableDef {
                slot: CurioSlot::Feet,
                hide_when_invisible: true,
                passes: vec![
                    armor_pass(
                        CurioAttach::RightLeg,
                        [64.0, 32.0],
                        "alexsmobs:armor/roadrunner_boots",
                        CurioPartSpec {
                            name: "right_leg",
                            pose: ID_POSE,
                            boxes: vec![
                                CurioBox { origin: [-2.0, 0.0, -2.0], dims: [4.0, 12.0, 4.0], uv: [0.0, 16.0], inflate: [0.5, 0.5, 0.5], mirror: false },
                            ],
                            children: vec![
                                CurioPartSpec {
                                    name: "featherr",
                                    pose: [-1.5, 9.5, 0.4, 0.0, 0.977384, -0.312763, 1.0, 1.0, 1.0],
                                    boxes: vec![
                                        CurioBox { origin: [-3.0, -7.5, 0.0], dims: [3.0, 8.0, 0.0], uv: [20.0, 22.0], inflate: [0.0, 0.0, 0.0], mirror: false },
                                    ],
                                    children: Vec::new(),
                                },
                            ],
                        },
                        false,
                        false,
                        CurioAnim::None,
                    ),
                    armor_pass(
                        CurioAttach::LeftLeg,
                        [64.0, 32.0],
                        "alexsmobs:armor/roadrunner_boots",
                        CurioPartSpec {
                            name: "left_leg",
                            pose: ID_POSE,
                            boxes: vec![
                                CurioBox { origin: [-2.0, 0.0, -2.0], dims: [4.0, 12.0, 4.0], uv: [0.0, 16.0], inflate: [0.5, 0.5, 0.5], mirror: true },
                            ],
                            children: vec![
                                CurioPartSpec {
                                    name: "featherl",
                                    pose: [1.5, 9.5, -0.4, 0.0, -0.977384, 0.312763, 1.0, 1.0, 1.0],
                                    boxes: vec![
                                        CurioBox { origin: [0.0, -7.4, 0.0], dims: [3.0, 8.0, 0.0], uv: [20.0, 22.0], inflate: [0.0, 0.0, 0.0], mirror: true },
                                    ],
                                    children: Vec::new(),
                                },
                            ],
                        },
                        false,
                        false,
                        CurioAnim::None,
                    ),
                ],
            },
        );
        // alexsmobs:flying_fish_boots (ModelFlyingFishBoots, slot=feet)
        register_curio_wearable(
            "alexsmobs:flying_fish_boots",
            CurioWearableDef {
                slot: CurioSlot::Feet,
                hide_when_invisible: true,
                passes: vec![
                    armor_pass(
                        CurioAttach::RightLeg,
                        [64.0, 64.0],
                        "alexsmobs:armor/flying_fish_boots",
                        CurioPartSpec {
                            name: "right_leg",
                            pose: ID_POSE,
                            boxes: Vec::new(),
                            children: vec![
                                CurioPartSpec {
                                    name: "RBoot",
                                    pose: [-0.1, 10.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
                                    boxes: vec![
                                        CurioBox { origin: [-1.9, -3.0, -2.0], dims: [4.0, 3.0, 4.0], uv: [18.0, 12.0], inflate: [0.3, 0.3, 0.3], mirror: true },
                                        CurioBox { origin: [-2.5, 0.0, -5.0], dims: [5.0, 2.0, 9.0], uv: [0.0, 0.0], inflate: [0.0, 0.0, 0.0], mirror: true },
                                    ],
                                    children: vec![
                                        CurioPartSpec {
                                            name: "RwingR",
                                            pose: [-2.5, 1.0, -3.0, 0.0, -0.5672, 0.0, 1.0, 1.0, 1.0],
                                            boxes: vec![
                                                CurioBox { origin: [0.0, -3.0, 0.0], dims: [0.0, 4.0, 8.0], uv: [9.0, 47.0], inflate: [0.0, 0.0, 0.0], mirror: true },
                                            ],
                                            children: Vec::new(),
                                        },
                                        CurioPartSpec {
                                            name: "RwingL",
                                            pose: [2.5, 1.0, -3.0, 0.0, 0.5672, 0.0, 1.0, 1.0, 1.0],
                                            boxes: vec![
                                                CurioBox { origin: [0.0, -3.0, 0.0], dims: [0.0, 4.0, 8.0], uv: [0.0, 42.0], inflate: [0.0, 0.0, 0.0], mirror: true },
                                            ],
                                            children: Vec::new(),
                                        },
                                    ],
                                },
                            ],
                        },
                        false,
                        false,
                        CurioAnim::FlyingFishFin { outer: "RwingR", inner: "RwingL", left: false },
                    ),
                    armor_pass(
                        CurioAttach::LeftLeg,
                        [64.0, 64.0],
                        "alexsmobs:armor/flying_fish_boots",
                        CurioPartSpec {
                            name: "left_leg",
                            pose: ID_POSE,
                            boxes: Vec::new(),
                            children: vec![
                                CurioPartSpec {
                                    name: "LBoot",
                                    pose: [0.1, 10.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
                                    boxes: vec![
                                        CurioBox { origin: [-2.1, -3.0, -2.0], dims: [4.0, 3.0, 4.0], uv: [18.0, 12.0], inflate: [0.3, 0.3, 0.3], mirror: false },
                                        CurioBox { origin: [-2.5, 0.0, -5.0], dims: [5.0, 2.0, 9.0], uv: [0.0, 0.0], inflate: [0.0, 0.0, 0.0], mirror: false },
                                    ],
                                    children: vec![
                                        CurioPartSpec {
                                            name: "LwingL",
                                            pose: [2.5, 1.0, -3.0, 0.0, 0.5672, 0.0, 1.0, 1.0, 1.0],
                                            boxes: vec![
                                                CurioBox { origin: [0.0, -3.0, 0.0], dims: [0.0, 4.0, 8.0], uv: [9.0, 47.0], inflate: [0.0, 0.0, 0.0], mirror: false },
                                            ],
                                            children: Vec::new(),
                                        },
                                        CurioPartSpec {
                                            name: "LwingR",
                                            pose: [-2.5, 1.0, -3.0, 0.0, -0.5672, 0.0, 1.0, 1.0, 1.0],
                                            boxes: vec![
                                                CurioBox { origin: [0.0, -3.0, 0.0], dims: [0.0, 4.0, 8.0], uv: [0.0, 42.0], inflate: [0.0, 0.0, 0.0], mirror: false },
                                            ],
                                            children: Vec::new(),
                                        },
                                    ],
                                },
                            ],
                        },
                        false,
                        false,
                        CurioAnim::FlyingFishFin { outer: "LwingL", inner: "LwingR", left: true },
                    ),
                ],
            },
        );
        // alexsmobs:crocodile_chestplate (HumanoidModel, slot=chest)
        register_curio_wearable(
            "alexsmobs:crocodile_chestplate",
            CurioWearableDef {
                slot: CurioSlot::Back,
                hide_when_invisible: true,
                passes: vec![
                    armor_pass(
                        CurioAttach::Body,
                        [64.0, 32.0],
                        "alexsmobs:armor/crocodile_chestplate",
                        CurioPartSpec {
                            name: "body",
                            pose: ID_POSE,
                            boxes: vec![
                                CurioBox { origin: [-4.0, 0.0, -2.0], dims: [8.0, 12.0, 4.0], uv: [16.0, 16.0], inflate: [1.0, 1.0, 1.0], mirror: false },
                            ],
                            children: Vec::new(),
                        },
                        false,
                        false,
                        CurioAnim::None,
                    ),
                    armor_pass(
                        CurioAttach::RightArm,
                        [64.0, 32.0],
                        "alexsmobs:armor/crocodile_chestplate",
                        CurioPartSpec {
                            name: "right_arm",
                            pose: ID_POSE,
                            boxes: vec![
                                CurioBox { origin: [-3.0, -2.0, -2.0], dims: [4.0, 12.0, 4.0], uv: [40.0, 16.0], inflate: [1.0, 1.0, 1.0], mirror: false },
                            ],
                            children: Vec::new(),
                        },
                        false,
                        false,
                        CurioAnim::None,
                    ),
                    armor_pass(
                        CurioAttach::LeftArm,
                        [64.0, 32.0],
                        "alexsmobs:armor/crocodile_chestplate",
                        CurioPartSpec {
                            name: "left_arm",
                            pose: ID_POSE,
                            boxes: vec![
                                CurioBox { origin: [-1.0, -2.0, -2.0], dims: [4.0, 12.0, 4.0], uv: [40.0, 16.0], inflate: [1.0, 1.0, 1.0], mirror: true },
                            ],
                            children: Vec::new(),
                        },
                        false,
                        false,
                        CurioAnim::None,
                    ),
                ],
            },
        );
        // alexsmobs:centipede_leggings (HumanoidModel, slot=legs)
        register_curio_wearable(
            "alexsmobs:centipede_leggings",
            CurioWearableDef {
                slot: CurioSlot::Belt,
                hide_when_invisible: true,
                passes: vec![
                    armor_pass(
                        CurioAttach::Body,
                        [64.0, 32.0],
                        "alexsmobs:armor/centipede_leggings",
                        CurioPartSpec {
                            name: "body",
                            pose: ID_POSE,
                            boxes: vec![
                                CurioBox { origin: [-4.0, 0.0, -2.0], dims: [8.0, 12.0, 4.0], uv: [16.0, 16.0], inflate: [0.5, 0.5, 0.5], mirror: false },
                            ],
                            children: Vec::new(),
                        },
                        false,
                        false,
                        CurioAnim::None,
                    ),
                    armor_pass(
                        CurioAttach::RightLeg,
                        [64.0, 32.0],
                        "alexsmobs:armor/centipede_leggings",
                        CurioPartSpec {
                            name: "right_leg",
                            pose: ID_POSE,
                            boxes: vec![
                                CurioBox { origin: [-2.0, 0.0, -2.0], dims: [4.0, 12.0, 4.0], uv: [0.0, 16.0], inflate: [0.5, 0.5, 0.5], mirror: false },
                            ],
                            children: Vec::new(),
                        },
                        false,
                        false,
                        CurioAnim::None,
                    ),
                    armor_pass(
                        CurioAttach::LeftLeg,
                        [64.0, 32.0],
                        "alexsmobs:armor/centipede_leggings",
                        CurioPartSpec {
                            name: "left_leg",
                            pose: ID_POSE,
                            boxes: vec![
                                CurioBox { origin: [-2.0, 0.0, -2.0], dims: [4.0, 12.0, 4.0], uv: [0.0, 16.0], inflate: [0.5, 0.5, 0.5], mirror: true },
                            ],
                            children: Vec::new(),
                        },
                        false,
                        false,
                        CurioAnim::None,
                    ),
                ],
            },
        );
        // alexsmobs:emu_leggings (HumanoidModel, slot=legs)
        register_curio_wearable(
            "alexsmobs:emu_leggings",
            CurioWearableDef {
                slot: CurioSlot::Belt,
                hide_when_invisible: true,
                passes: vec![
                    armor_pass(
                        CurioAttach::Body,
                        [64.0, 32.0],
                        "alexsmobs:armor/emu_leggings",
                        CurioPartSpec {
                            name: "body",
                            pose: ID_POSE,
                            boxes: vec![
                                CurioBox { origin: [-4.0, 0.0, -2.0], dims: [8.0, 12.0, 4.0], uv: [16.0, 16.0], inflate: [0.5, 0.5, 0.5], mirror: false },
                            ],
                            children: Vec::new(),
                        },
                        false,
                        false,
                        CurioAnim::None,
                    ),
                    armor_pass(
                        CurioAttach::RightLeg,
                        [64.0, 32.0],
                        "alexsmobs:armor/emu_leggings",
                        CurioPartSpec {
                            name: "right_leg",
                            pose: ID_POSE,
                            boxes: vec![
                                CurioBox { origin: [-2.0, 0.0, -2.0], dims: [4.0, 12.0, 4.0], uv: [0.0, 16.0], inflate: [0.5, 0.5, 0.5], mirror: false },
                            ],
                            children: Vec::new(),
                        },
                        false,
                        false,
                        CurioAnim::None,
                    ),
                    armor_pass(
                        CurioAttach::LeftLeg,
                        [64.0, 32.0],
                        "alexsmobs:armor/emu_leggings",
                        CurioPartSpec {
                            name: "left_leg",
                            pose: ID_POSE,
                            boxes: vec![
                                CurioBox { origin: [-2.0, 0.0, -2.0], dims: [4.0, 12.0, 4.0], uv: [0.0, 16.0], inflate: [0.5, 0.5, 0.5], mirror: true },
                            ],
                            children: Vec::new(),
                        },
                        false,
                        false,
                        CurioAnim::None,
                    ),
                ],
            },
        );
        // alexsmobs:rocky_chestplate_rolling (ModelRockyChestplateRolling, exact Java 1:1 rolling shell)
        // Parsed 1:1 from `ModelRockyChestplateRolling.java` (64x64, Body + LeftArm + RightArm, f = -6.5).
        register_curio_wearable(
            "alexsmobs:rocky_chestplate_rolling",
            CurioWearableDef {
                slot: CurioSlot::Back,
                hide_when_invisible: true,
                passes: vec![
                    armor_pass(
                        CurioAttach::Body,
                        [64.0, 64.0],
                        "alexsmobs:armor/rocky_chestplate",
                        CurioPartSpec {
                            name: "Body",
                            pose: [0.0, -6.5, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
                            boxes: vec![
                                CurioBox { origin: [-5.0, -0.5, -3.0], dims: [10.0, 13.0, 9.0], uv: [0.0, 0.0], inflate: [0.0, 0.0, 0.0], mirror: false },
                                CurioBox { origin: [-4.0, 0.5, 6.0], dims: [8.0, 11.0, 4.0], uv: [0.0, 23.0], inflate: [0.0, 0.0, 0.0], mirror: false },
                                CurioBox { origin: [-2.0, -0.5, 6.0], dims: [4.0, 13.0, 4.0], uv: [25.0, 34.0], inflate: [0.0, 0.0, 0.0], mirror: false },
                            ],
                            children: Vec::new(),
                        },
                        false,
                        false,
                        CurioAnim::None,
                    ),
                    armor_pass(
                        CurioAttach::Body,
                        [64.0, 64.0],
                        "alexsmobs:armor/rocky_chestplate",
                        CurioPartSpec {
                            name: "LeftArm",
                            pose: [6.0, -4.5, 1.0, 0.0, 0.0, 1.5708, 1.0, 1.0, 1.0],
                            boxes: vec![
                                CurioBox { origin: [-3.5, -1.0, -4.1], dims: [6.0, 4.0, 6.0], uv: [25.0, 23.0], inflate: [0.0, 0.0, 0.0], mirror: false },
                                CurioBox { origin: [-3.0, -3.0, -3.1], dims: [7.0, 6.0, 4.0], uv: [0.0, 39.0], inflate: [0.0, 0.0, 0.0], mirror: false },
                            ],
                            children: Vec::new(),
                        },
                        false,
                        false,
                        CurioAnim::None,
                    ),
                    armor_pass(
                        CurioAttach::Body,
                        [64.0, 64.0],
                        "alexsmobs:armor/rocky_chestplate",
                        CurioPartSpec {
                            name: "RightArm",
                            pose: [-6.0, -5.5, 1.0, 0.0, 0.0, -1.5708, 1.0, 1.0, 1.0],
                            boxes: vec![
                                CurioBox { origin: [-3.5, -1.0, -4.1], dims: [6.0, 4.0, 6.0], uv: [25.0, 23.0], inflate: [0.0, 0.0, 0.0], mirror: true },
                                CurioBox { origin: [-5.5, -3.0, -3.1], dims: [7.0, 6.0, 4.0], uv: [0.0, 39.0], inflate: [0.0, 0.0, 0.0], mirror: true },
                            ],
                            children: Vec::new(),
                        },
                        false,
                        false,
                        CurioAnim::None,
                    ),
                ],
            },
        );
    });
}
