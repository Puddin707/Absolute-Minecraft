//! Auto-generated 1:1 3D Player Armor Models for Alex's Caves (18 items).
//! Parsed directly from Java `*ArmorModel.class + ACModelLayers.class` via `tools/studio/gen_armors.py`.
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

/// Registers all 18 1:1 Alex's Caves 3D player armor wearables into `mobs::render`.
#[allow(clippy::too_many_lines)]
pub(crate) fn ensure_alexscaves_armors_registered() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        // alexscaves:hood_of_darkness (DarknessArmorModel, slot=head)
        register_curio_wearable(
            "alexscaves:hood_of_darkness",
            CurioWearableDef {
                slot: CurioSlot::Head,
                hide_when_invisible: true,
                passes: vec![
                    armor_pass(
                        CurioAttach::Head,
                        [128.0, 128.0],
                        "alexscaves:armor/darkness_armor",
                        CurioPartSpec {
                            name: "head",
                            pose: ID_POSE,
                            boxes: vec![
                                CurioBox { origin: [-4.0, -8.0, -4.0], dims: [8.0, 8.0, 8.0], uv: [0.0, 0.0], inflate: [0.5, 0.5, 0.5], mirror: false },
                            ],
                            children: vec![
                                CurioPartSpec {
                                    name: "hood",
                                    pose: ID_POSE,
                                    boxes: vec![
                                        CurioBox { origin: [-6.0, -2.0, -5.5], dims: [12.0, 4.0, 12.0], uv: [68.0, 112.0], inflate: [0.0, 0.0, 0.0], mirror: false },
                                        CurioBox { origin: [-4.0, -8.0, -4.0], dims: [8.0, 8.0, 8.0], uv: [32.0, 0.0], inflate: [1.5, 1.5, 1.5], mirror: false },
                                    ],
                                    children: Vec::new(),
                                },
                                CurioPartSpec {
                                    name: "rtail1",
                                    pose: [4.5, -8.25, 2.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
                                    boxes: vec![
                                        CurioBox { origin: [-2.5, -2.75, -1.0], dims: [5.0, 5.0, 7.0], uv: [104.0, 105.0], inflate: [0.0, 0.0, 0.0], mirror: false },
                                    ],
                                    children: vec![
                                        CurioPartSpec {
                                            name: "rtail2",
                                            pose: [0.0, 0.25, 5.5, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
                                            boxes: vec![
                                                CurioBox { origin: [0.0, -2.0, -1.5], dims: [0.0, 4.0, 10.0], uv: [104.0, 108.0], inflate: [0.0, 0.0, 0.0], mirror: false },
                                            ],
                                            children: Vec::new(),
                                        },
                                    ],
                                },
                                CurioPartSpec {
                                    name: "ltail1",
                                    pose: [-4.5, -8.25, 2.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
                                    boxes: vec![
                                        CurioBox { origin: [-2.5, -2.75, -1.0], dims: [5.0, 5.0, 7.0], uv: [104.0, 105.0], inflate: [0.0, 0.0, 0.0], mirror: true },
                                    ],
                                    children: vec![
                                        CurioPartSpec {
                                            name: "ltail2",
                                            pose: [0.0, 0.25, 5.5, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
                                            boxes: vec![
                                                CurioBox { origin: [0.0, -2.0, -1.5], dims: [0.0, 4.0, 10.0], uv: [104.0, 108.0], inflate: [0.0, 0.0, 0.0], mirror: true },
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
                    armor_pass(
                        CurioAttach::Head,
                        [128.0, 128.0],
                        "alexscaves:armor/darkness_armor_glow",
                        CurioPartSpec {
                            name: "head",
                            pose: ID_POSE,
                            boxes: vec![
                                CurioBox { origin: [-4.0, -8.0, -4.0], dims: [8.0, 8.0, 8.0], uv: [0.0, 0.0], inflate: [0.5, 0.5, 0.5], mirror: false },
                            ],
                            children: Vec::new(),
                        },
                        true,
                        true,
                        CurioAnim::None,
                    ),
                    armor_pass(
                        CurioAttach::Head,
                        [128.0, 128.0],
                        "alexscaves:armor/darkness_armor",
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
        // alexscaves:cloak_of_darkness (DarknessArmorModel, slot=chest)
        register_curio_wearable(
            "alexscaves:cloak_of_darkness",
            CurioWearableDef {
                slot: CurioSlot::Back,
                hide_when_invisible: true,
                passes: vec![
                    armor_pass(
                        CurioAttach::Body,
                        [128.0, 128.0],
                        "alexscaves:armor/darkness_armor",
                        CurioPartSpec {
                            name: "body",
                            pose: ID_POSE,
                            boxes: vec![
                                CurioBox { origin: [-4.0, 0.0, -2.0], dims: [8.0, 12.0, 4.0], uv: [16.0, 16.0], inflate: [0.5, 0.5, 0.5], mirror: false },
                            ],
                            children: vec![
                                CurioPartSpec {
                                    name: "gem",
                                    pose: ID_POSE,
                                    boxes: vec![
                                        CurioBox { origin: [-1.5, 1.0, -3.5], dims: [3.0, 3.0, 2.0], uv: [57.0, 123.0], inflate: [0.0, 0.0, 0.0], mirror: false },
                                    ],
                                    children: Vec::new(),
                                },
                                CurioPartSpec {
                                    name: "cape",
                                    pose: [0.0, -1.0, 3.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
                                    boxes: vec![
                                        CurioBox { origin: [-7.0, 0.5, 1.0], dims: [14.0, 0.0, 11.0], uv: [30.0, 111.0], inflate: [0.0, 0.0, 0.0], mirror: false },
                                        CurioBox { origin: [-5.0, 0.0, 0.0], dims: [10.0, 1.0, 16.0], uv: [5.0, 111.0], inflate: [0.0, 0.0, 0.0], mirror: false },
                                    ],
                                    children: vec![
                                        CurioPartSpec {
                                            name: "capeTail",
                                            pose: [0.0, 0.5, 14.5, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
                                            boxes: vec![
                                                CurioBox { origin: [-7.0, 0.0, -1.5], dims: [14.0, 0.0, 17.0], uv: [-17.0, 94.0], inflate: [0.0, 0.0, 0.0], mirror: false },
                                            ],
                                            children: Vec::new(),
                                        },
                                    ],
                                },
                            ],
                        },
                        false,
                        false,
                        CurioAnim::CapeCloak { child: "cape" },
                    ),
                    armor_pass(
                        CurioAttach::Body,
                        [128.0, 128.0],
                        "alexscaves:armor/darkness_armor_glow",
                        CurioPartSpec {
                            name: "body",
                            pose: ID_POSE,
                            boxes: Vec::new(),
                            children: vec![
                                CurioPartSpec {
                                    name: "gem",
                                    pose: ID_POSE,
                                    boxes: vec![
                                        CurioBox { origin: [-1.5, 1.0, -3.5], dims: [3.0, 3.0, 2.0], uv: [57.0, 123.0], inflate: [0.0, 0.0, 0.0], mirror: false },
                                    ],
                                    children: Vec::new(),
                                },
                                CurioPartSpec {
                                    name: "cape",
                                    pose: [0.0, -1.0, 3.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
                                    boxes: vec![
                                        CurioBox { origin: [-5.0, 0.0, 0.0], dims: [10.0, 1.0, 16.0], uv: [5.0, 111.0], inflate: [0.0, 0.0, 0.0], mirror: false },
                                    ],
                                    children: Vec::new(),
                                },
                            ],
                        },
                        true,
                        true,
                        CurioAnim::CapeCloak { child: "cape" },
                    ),
                    armor_pass(
                        CurioAttach::RightArm,
                        [128.0, 128.0],
                        "alexscaves:armor/darkness_armor",
                        CurioPartSpec {
                            name: "right_arm",
                            pose: ID_POSE,
                            boxes: vec![
                                CurioBox { origin: [-3.0, -2.0, -2.0], dims: [4.0, 12.0, 4.0], uv: [40.0, 16.0], inflate: [0.5, 0.5, 0.5], mirror: false },
                            ],
                            children: Vec::new(),
                        },
                        false,
                        false,
                        CurioAnim::None,
                    ),
                    armor_pass(
                        CurioAttach::LeftArm,
                        [128.0, 128.0],
                        "alexscaves:armor/darkness_armor",
                        CurioPartSpec {
                            name: "left_arm",
                            pose: ID_POSE,
                            boxes: vec![
                                CurioBox { origin: [-1.0, -2.0, -2.0], dims: [4.0, 12.0, 4.0], uv: [40.0, 16.0], inflate: [0.5, 0.5, 0.5], mirror: true },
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
        // alexscaves:diving_helmet (DivingArmorModel, slot=head)
        register_curio_wearable(
            "alexscaves:diving_helmet",
            CurioWearableDef {
                slot: CurioSlot::Head,
                hide_when_invisible: true,
                passes: vec![
                    armor_pass(
                        CurioAttach::Head,
                        [64.0, 64.0],
                        "alexscaves:armor/diving_suit_0",
                        CurioPartSpec {
                            name: "head",
                            pose: ID_POSE,
                            boxes: vec![
                                CurioBox { origin: [-4.0, -8.0, -4.0], dims: [8.0, 8.0, 8.0], uv: [0.0, 0.0], inflate: [0.5, 0.5, 0.5], mirror: false },
                            ],
                            children: vec![
                                CurioPartSpec {
                                    name: "helmet",
                                    pose: ID_POSE,
                                    boxes: vec![
                                        CurioBox { origin: [4.0, -5.0, -3.0], dims: [2.0, 4.0, 4.0], uv: [0.0, 32.0], inflate: [0.5, 0.5, 0.5], mirror: false },
                                        CurioBox { origin: [-6.0, -5.0, -3.0], dims: [2.0, 4.0, 4.0], uv: [0.0, 32.0], inflate: [0.5, 0.5, 0.5], mirror: true },
                                        CurioBox { origin: [-3.0, -7.01, -5.0], dims: [6.0, 6.0, 2.0], uv: [24.0, 0.0], inflate: [0.5, 0.5, 0.5], mirror: false },
                                        CurioBox { origin: [-4.5, -1.0, -4.5], dims: [9.0, 2.0, 9.0], uv: [14.0, 37.0], inflate: [0.5, 0.5, 0.5], mirror: false },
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
        // alexscaves:diving_chestplate (DivingArmorModel, slot=chest)
        register_curio_wearable(
            "alexscaves:diving_chestplate",
            CurioWearableDef {
                slot: CurioSlot::Back,
                hide_when_invisible: true,
                passes: vec![
                    armor_pass(
                        CurioAttach::Body,
                        [64.0, 64.0],
                        "alexscaves:armor/diving_suit_0",
                        CurioPartSpec {
                            name: "body",
                            pose: ID_POSE,
                            boxes: vec![
                                CurioBox { origin: [-4.0, 0.0, -2.0], dims: [8.0, 12.0, 4.0], uv: [16.0, 16.0], inflate: [0.5, 0.5, 0.5], mirror: false },
                            ],
                            children: vec![
                                CurioPartSpec {
                                    name: "chestplate",
                                    pose: ID_POSE,
                                    boxes: vec![
                                        CurioBox { origin: [-2.0, 2.0, 2.0], dims: [4.0, 8.0, 4.0], uv: [40.0, 4.0], inflate: [0.5, 0.5, 0.5], mirror: false },
                                    ],
                                    children: Vec::new(),
                                },
                                CurioPartSpec {
                                    name: "jacket",
                                    pose: ID_POSE,
                                    boxes: vec![
                                        CurioBox { origin: [-4.0, 0.0, -2.0], dims: [8.0, 12.0, 4.0], uv: [0.0, 48.0], inflate: [0.85, 0.85, 0.85], mirror: false },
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
                        "alexscaves:armor/diving_suit_0",
                        CurioPartSpec {
                            name: "right_arm",
                            pose: ID_POSE,
                            boxes: vec![
                                CurioBox { origin: [-3.0, -2.0, -2.0], dims: [4.0, 12.0, 4.0], uv: [40.0, 16.0], inflate: [0.5, 0.5, 0.5], mirror: false },
                            ],
                            children: vec![
                                CurioPartSpec {
                                    name: "right_sleeve",
                                    pose: [-1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
                                    boxes: vec![
                                        CurioBox { origin: [-2.0, -2.0, -2.0], dims: [4.0, 12.0, 4.0], uv: [48.0, 48.0], inflate: [0.85, 0.85, 0.85], mirror: true },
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
                        "alexscaves:armor/diving_suit_0",
                        CurioPartSpec {
                            name: "left_arm",
                            pose: ID_POSE,
                            boxes: vec![
                                CurioBox { origin: [-1.0, -2.0, -2.0], dims: [4.0, 12.0, 4.0], uv: [40.0, 16.0], inflate: [0.5, 0.5, 0.5], mirror: true },
                            ],
                            children: vec![
                                CurioPartSpec {
                                    name: "left_sleeve",
                                    pose: [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
                                    boxes: vec![
                                        CurioBox { origin: [-2.0, -2.0, -2.0], dims: [4.0, 12.0, 4.0], uv: [48.0, 48.0], inflate: [0.85, 0.85, 0.85], mirror: false },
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
        // alexscaves:diving_leggings (DivingArmorModel, slot=legs)
        register_curio_wearable(
            "alexscaves:diving_leggings",
            CurioWearableDef {
                slot: CurioSlot::Belt,
                hide_when_invisible: true,
                passes: vec![
                    armor_pass(
                        CurioAttach::Body,
                        [64.0, 64.0],
                        "alexscaves:armor/diving_suit_1",
                        CurioPartSpec {
                            name: "body",
                            pose: ID_POSE,
                            boxes: vec![
                                CurioBox { origin: [-4.0, 0.0, -2.0], dims: [8.0, 12.0, 4.0], uv: [16.0, 16.0], inflate: [0.5, 0.5, 0.5], mirror: false },
                            ],
                            children: vec![
                                CurioPartSpec {
                                    name: "jacket",
                                    pose: ID_POSE,
                                    boxes: vec![
                                        CurioBox { origin: [-4.0, 0.0, -2.0], dims: [8.0, 12.0, 4.0], uv: [0.0, 48.0], inflate: [0.85, 0.85, 0.85], mirror: false },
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
                        CurioAttach::RightLeg,
                        [64.0, 64.0],
                        "alexscaves:armor/diving_suit_1",
                        CurioPartSpec {
                            name: "right_leg",
                            pose: ID_POSE,
                            boxes: vec![
                                CurioBox { origin: [-2.0, 0.0, -2.0], dims: [4.0, 12.0, 4.0], uv: [0.0, 16.0], inflate: [0.5, 0.5, 0.5], mirror: false },
                            ],
                            children: vec![
                                CurioPartSpec {
                                    name: "right_pants",
                                    pose: [0.0, 0.75, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
                                    boxes: vec![
                                        CurioBox { origin: [-2.0, 0.0, -2.0], dims: [4.0, 12.0, 4.0], uv: [32.0, 48.0], inflate: [0.85, 0.85, 0.85], mirror: true },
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
                        [64.0, 64.0],
                        "alexscaves:armor/diving_suit_1",
                        CurioPartSpec {
                            name: "left_leg",
                            pose: ID_POSE,
                            boxes: vec![
                                CurioBox { origin: [-2.0, 0.0, -2.0], dims: [4.0, 12.0, 4.0], uv: [0.0, 16.0], inflate: [0.5, 0.5, 0.5], mirror: true },
                            ],
                            children: vec![
                                CurioPartSpec {
                                    name: "left_pants",
                                    pose: [0.0, 0.75, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
                                    boxes: vec![
                                        CurioBox { origin: [-2.0, 0.0, -2.0], dims: [4.0, 12.0, 4.0], uv: [32.0, 48.0], inflate: [0.85, 0.85, 0.85], mirror: false },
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
        // alexscaves:diving_boots (DivingArmorModel, slot=feet)
        register_curio_wearable(
            "alexscaves:diving_boots",
            CurioWearableDef {
                slot: CurioSlot::Feet,
                hide_when_invisible: true,
                passes: vec![
                    armor_pass(
                        CurioAttach::RightLeg,
                        [64.0, 64.0],
                        "alexscaves:armor/diving_suit_0",
                        CurioPartSpec {
                            name: "right_leg",
                            pose: ID_POSE,
                            boxes: vec![
                                CurioBox { origin: [-2.0, 0.0, -2.0], dims: [4.0, 12.0, 4.0], uv: [0.0, 16.0], inflate: [0.5, 0.5, 0.5], mirror: false },
                            ],
                            children: vec![
                                CurioPartSpec {
                                    name: "right_pants",
                                    pose: [0.0, 0.75, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
                                    boxes: vec![
                                        CurioBox { origin: [-2.0, 0.0, -2.0], dims: [4.0, 12.0, 4.0], uv: [32.0, 48.0], inflate: [0.85, 0.85, 0.85], mirror: true },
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
                        [64.0, 64.0],
                        "alexscaves:armor/diving_suit_0",
                        CurioPartSpec {
                            name: "left_leg",
                            pose: ID_POSE,
                            boxes: vec![
                                CurioBox { origin: [-2.0, 0.0, -2.0], dims: [4.0, 12.0, 4.0], uv: [0.0, 16.0], inflate: [0.5, 0.5, 0.5], mirror: true },
                            ],
                            children: vec![
                                CurioPartSpec {
                                    name: "left_pants",
                                    pose: [0.0, 0.75, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
                                    boxes: vec![
                                        CurioBox { origin: [-2.0, 0.0, -2.0], dims: [4.0, 12.0, 4.0], uv: [32.0, 48.0], inflate: [0.85, 0.85, 0.85], mirror: false },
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
        // alexscaves:gingerbread_helmet (GingerbreadArmorModel, slot=head)
        register_curio_wearable(
            "alexscaves:gingerbread_helmet",
            CurioWearableDef {
                slot: CurioSlot::Head,
                hide_when_invisible: true,
                passes: vec![
                    armor_pass(
                        CurioAttach::Head,
                        [128.0, 128.0],
                        "alexscaves:armor/gingerbread_armor_0",
                        CurioPartSpec {
                            name: "head",
                            pose: ID_POSE,
                            boxes: Vec::new(),
                            children: vec![
                                CurioPartSpec {
                                    name: "helmet",
                                    pose: ID_POSE,
                                    boxes: vec![
                                        CurioBox { origin: [-4.0, -8.0, -4.0], dims: [8.0, 8.0, 8.0], uv: [0.0, 64.0], inflate: [1.27, 1.27, 1.27], mirror: false },
                                    ],
                                    children: Vec::new(),
                                },
                                CurioPartSpec {
                                    name: "cube_r1",
                                    pose: [-0.0855, -11.0, 4.4918, 0.0, -1.5708, 0.0, 1.0, 1.0, 1.0],
                                    boxes: vec![
                                        CurioBox { origin: [-1.5, -2.0, -2.0], dims: [3.0, 4.0, 4.0], uv: [27.0, 101.0], inflate: [0.52, 0.52, 0.52], mirror: false },
                                    ],
                                    children: Vec::new(),
                                },
                                CurioPartSpec {
                                    name: "cube_r2",
                                    pose: [-7.5468, -11.0, -6.4613, 0.0, 1.5708, 0.0, 1.0, 1.0, 1.0],
                                    boxes: vec![
                                        CurioBox { origin: [-2.4532, -2.0, 5.4613], dims: [3.0, 4.0, 4.0], uv: [27.0, 101.0], inflate: [0.52, 0.52, 0.52], mirror: false },
                                    ],
                                    children: Vec::new(),
                                },
                                CurioPartSpec {
                                    name: "cube_r3",
                                    pose: [0.0, -12.0, 0.0, 0.0, 0.0, -0.3927, 1.0, 1.0, 1.0],
                                    boxes: vec![
                                        CurioBox { origin: [-8.0, 0.0, -6.0], dims: [8.0, 3.0, 11.0], uv: [0.0, 98.0], inflate: [0.52, 0.52, 0.52], mirror: true },
                                    ],
                                    children: Vec::new(),
                                },
                                CurioPartSpec {
                                    name: "cube_r4",
                                    pose: [0.0, -12.0, 0.0, 0.0, 0.0, 0.3927, 1.0, 1.0, 1.0],
                                    boxes: vec![
                                        CurioBox { origin: [0.0, 0.0, -6.0], dims: [8.0, 3.0, 11.0], uv: [0.0, 98.0], inflate: [0.52, 0.52, 0.52], mirror: false },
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
        // alexscaves:gingerbread_chestplate (GingerbreadArmorModel, slot=chest)
        register_curio_wearable(
            "alexscaves:gingerbread_chestplate",
            CurioWearableDef {
                slot: CurioSlot::Back,
                hide_when_invisible: true,
                passes: vec![
                    armor_pass(
                        CurioAttach::Body,
                        [128.0, 128.0],
                        "alexscaves:armor/gingerbread_armor_0",
                        CurioPartSpec {
                            name: "body",
                            pose: ID_POSE,
                            boxes: Vec::new(),
                            children: vec![
                                CurioPartSpec {
                                    name: "shirt",
                                    pose: ID_POSE,
                                    boxes: vec![
                                        CurioBox { origin: [-4.0, 0.0, -2.0], dims: [8.0, 12.0, 4.0], uv: [104.0, 0.0], inflate: [1.1, 1.1, 1.1], mirror: false },
                                        CurioBox { origin: [-2.5, 2.0, -4.0], dims: [5.0, 5.0, 2.0], uv: [28.0, 93.0], inflate: [0.5, 0.5, 0.5], mirror: false },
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
                        [128.0, 128.0],
                        "alexscaves:armor/gingerbread_armor_0",
                        CurioPartSpec {
                            name: "right_arm",
                            pose: ID_POSE,
                            boxes: Vec::new(),
                            children: vec![
                                CurioPartSpec {
                                    name: "right_arm_gingerbread",
                                    pose: ID_POSE,
                                    boxes: vec![
                                        CurioBox { origin: [-5.0, -7.0, -4.0], dims: [4.0, 10.0, 8.0], uv: [32.0, 64.0], inflate: [0.5, 0.5, 0.5], mirror: true },
                                        CurioBox { origin: [-3.0, -2.0, -2.0], dims: [4.0, 12.0, 4.0], uv: [0.0, 80.0], inflate: [1.0, 1.0, 1.0], mirror: true },
                                        CurioBox { origin: [-6.0, -2.0, -2.0], dims: [3.0, 4.0, 4.0], uv: [27.0, 101.0], inflate: [0.5, 0.5, 0.5], mirror: true },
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
                        [128.0, 128.0],
                        "alexscaves:armor/gingerbread_armor_0",
                        CurioPartSpec {
                            name: "left_arm",
                            pose: ID_POSE,
                            boxes: Vec::new(),
                            children: vec![
                                CurioPartSpec {
                                    name: "left_arm_gingerbread",
                                    pose: ID_POSE,
                                    boxes: vec![
                                        CurioBox { origin: [-1.0, -2.0, -2.0], dims: [4.0, 12.0, 4.0], uv: [0.0, 80.0], inflate: [1.0, 1.0, 1.0], mirror: false },
                                        CurioBox { origin: [1.0, -7.0, -4.0], dims: [4.0, 10.0, 8.0], uv: [32.0, 64.0], inflate: [0.5, 0.5, 0.5], mirror: false },
                                        CurioBox { origin: [3.0, -2.0, -2.0], dims: [3.0, 4.0, 4.0], uv: [27.0, 101.0], inflate: [0.5, 0.5, 0.5], mirror: false },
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
        // alexscaves:gingerbread_leggings (GingerbreadArmorModel, slot=legs)
        register_curio_wearable(
            "alexscaves:gingerbread_leggings",
            CurioWearableDef {
                slot: CurioSlot::Belt,
                hide_when_invisible: true,
                passes: vec![
                    armor_pass(
                        CurioAttach::Body,
                        [128.0, 128.0],
                        "alexscaves:armor/gingerbread_armor_1",
                        CurioPartSpec {
                            name: "body",
                            pose: ID_POSE,
                            boxes: Vec::new(),
                            children: vec![
                                CurioPartSpec {
                                    name: "shirt",
                                    pose: ID_POSE,
                                    boxes: vec![
                                        CurioBox { origin: [-4.0, 0.0, -2.0], dims: [8.0, 12.0, 4.0], uv: [104.0, 0.0], inflate: [1.1, 1.1, 1.1], mirror: false },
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
                        CurioAttach::RightLeg,
                        [128.0, 128.0],
                        "alexscaves:armor/gingerbread_armor_1",
                        CurioPartSpec {
                            name: "right_leg",
                            pose: ID_POSE,
                            boxes: Vec::new(),
                            children: vec![
                                CurioPartSpec {
                                    name: "right_leg_gingerbread",
                                    pose: ID_POSE,
                                    boxes: vec![
                                        CurioBox { origin: [-2.0, 0.0, -2.0], dims: [4.0, 12.0, 4.0], uv: [35.0, 112.0], inflate: [0.9, 0.9, 0.9], mirror: true },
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
                        [128.0, 128.0],
                        "alexscaves:armor/gingerbread_armor_1",
                        CurioPartSpec {
                            name: "left_leg",
                            pose: ID_POSE,
                            boxes: Vec::new(),
                            children: vec![
                                CurioPartSpec {
                                    name: "left_leg_gingerbread",
                                    pose: ID_POSE,
                                    boxes: vec![
                                        CurioBox { origin: [-2.0, 0.0, -2.0], dims: [4.0, 12.0, 4.0], uv: [35.0, 112.0], inflate: [0.9, 0.9, 0.9], mirror: false },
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
        // alexscaves:gingerbread_boots (GingerbreadArmorModel, slot=feet)
        register_curio_wearable(
            "alexscaves:gingerbread_boots",
            CurioWearableDef {
                slot: CurioSlot::Feet,
                hide_when_invisible: true,
                passes: vec![
                    armor_pass(
                        CurioAttach::RightLeg,
                        [128.0, 128.0],
                        "alexscaves:armor/gingerbread_armor_0",
                        CurioPartSpec {
                            name: "right_leg",
                            pose: ID_POSE,
                            boxes: Vec::new(),
                            children: vec![
                                CurioPartSpec {
                                    name: "right_leg_gingerbread",
                                    pose: ID_POSE,
                                    boxes: vec![
                                        CurioBox { origin: [-2.5, 6.0, -2.5], dims: [5.0, 6.0, 5.0], uv: [0.0, 112.0], inflate: [0.65, 0.65, 0.65], mirror: true },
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
                        [128.0, 128.0],
                        "alexscaves:armor/gingerbread_armor_0",
                        CurioPartSpec {
                            name: "left_leg",
                            pose: ID_POSE,
                            boxes: Vec::new(),
                            children: vec![
                                CurioPartSpec {
                                    name: "left_leg_gingerbread",
                                    pose: ID_POSE,
                                    boxes: vec![
                                        CurioBox { origin: [-2.5, 6.0, -2.5], dims: [5.0, 6.0, 5.0], uv: [0.0, 112.0], inflate: [0.65, 0.65, 0.65], mirror: false },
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
        // alexscaves:hazmat_mask (HazmatArmorModel, slot=head)
        register_curio_wearable(
            "alexscaves:hazmat_mask",
            CurioWearableDef {
                slot: CurioSlot::Head,
                hide_when_invisible: true,
                passes: vec![
                    armor_pass(
                        CurioAttach::Head,
                        [128.0, 128.0],
                        "alexscaves:armor/hazmat_suit_0",
                        CurioPartSpec {
                            name: "head",
                            pose: ID_POSE,
                            boxes: vec![
                                CurioBox { origin: [-4.0, -8.0, -4.0], dims: [8.0, 8.0, 8.0], uv: [0.0, 0.0], inflate: [0.5, 0.5, 0.5], mirror: false },
                            ],
                            children: vec![
                                CurioPartSpec {
                                    name: "mask",
                                    pose: [0.0, -1.5, -4.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
                                    boxes: vec![
                                        CurioBox { origin: [-2.0, -1.5, -2.0], dims: [4.0, 5.0, 2.0], uv: [116.0, 100.0], inflate: [0.4, 0.4, 0.4], mirror: false },
                                    ],
                                    children: vec![
                                        CurioPartSpec {
                                            name: "breather1",
                                            pose: [2.5, 1.0, 1.0, 0.3927, -0.7854, 0.0, 1.0, 1.0, 1.0],
                                            boxes: vec![
                                                CurioBox { origin: [-1.5, -1.0, -4.0], dims: [3.0, 3.0, 5.0], uv: [78.0, 99.0], inflate: [0.4, 0.4, 0.4], mirror: true },
                                            ],
                                            children: Vec::new(),
                                        },
                                        CurioPartSpec {
                                            name: "breather2",
                                            pose: [-2.5, 1.0, 1.0, 0.3927, 0.7854, 0.0, 1.0, 1.0, 1.0],
                                            boxes: vec![
                                                CurioBox { origin: [-1.5, -1.0, -4.0], dims: [3.0, 3.0, 5.0], uv: [78.0, 99.0], inflate: [0.4, 0.4, 0.4], mirror: false },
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
        // alexscaves:hazmat_chestplate (HazmatArmorModel, slot=chest)
        register_curio_wearable(
            "alexscaves:hazmat_chestplate",
            CurioWearableDef {
                slot: CurioSlot::Back,
                hide_when_invisible: true,
                passes: vec![
                    armor_pass(
                        CurioAttach::Body,
                        [128.0, 128.0],
                        "alexscaves:armor/hazmat_suit_0",
                        CurioPartSpec {
                            name: "body",
                            pose: ID_POSE,
                            boxes: vec![
                                CurioBox { origin: [-4.0, 0.0, -2.0], dims: [8.0, 12.0, 4.0], uv: [16.0, 16.0], inflate: [0.5, 0.5, 0.5], mirror: false },
                            ],
                            children: vec![
                                CurioPartSpec {
                                    name: "jacket",
                                    pose: [0.0, 24.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
                                    boxes: vec![
                                        CurioBox { origin: [-4.0, -24.0, -2.0], dims: [8.0, 12.0, 4.0], uv: [16.0, 32.0], inflate: [0.75, 0.75, 0.75], mirror: false },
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
                        [128.0, 128.0],
                        "alexscaves:armor/hazmat_suit_0",
                        CurioPartSpec {
                            name: "right_arm",
                            pose: ID_POSE,
                            boxes: vec![
                                CurioBox { origin: [-3.0, -2.0, -2.0], dims: [4.0, 12.0, 4.0], uv: [40.0, 16.0], inflate: [0.5, 0.5, 0.5], mirror: false },
                            ],
                            children: vec![
                                CurioPartSpec {
                                    name: "right_sleeve",
                                    pose: ID_POSE,
                                    boxes: vec![
                                        CurioBox { origin: [-3.0, -2.0, -2.0], dims: [4.0, 12.0, 4.0], uv: [40.0, 32.0], inflate: [0.75, 0.75, 0.75], mirror: false },
                                    ],
                                    children: Vec::new(),
                                },
                                CurioPartSpec {
                                    name: "right_shoulder_guard",
                                    pose: ID_POSE,
                                    boxes: vec![
                                        CurioBox { origin: [-4.0, -4.0, -3.0], dims: [5.0, 6.0, 6.0], uv: [42.0, 116.0], inflate: [0.6, 0.6, 0.6], mirror: true },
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
                        [128.0, 128.0],
                        "alexscaves:armor/hazmat_suit_0",
                        CurioPartSpec {
                            name: "left_arm",
                            pose: ID_POSE,
                            boxes: vec![
                                CurioBox { origin: [-1.0, -2.0, -2.0], dims: [4.0, 12.0, 4.0], uv: [40.0, 16.0], inflate: [0.5, 0.5, 0.5], mirror: true },
                            ],
                            children: vec![
                                CurioPartSpec {
                                    name: "left_sleeve",
                                    pose: ID_POSE,
                                    boxes: vec![
                                        CurioBox { origin: [-1.0, -2.0, -2.0], dims: [4.0, 12.0, 4.0], uv: [48.0, 49.0], inflate: [0.75, 0.75, 0.75], mirror: false },
                                    ],
                                    children: Vec::new(),
                                },
                                CurioPartSpec {
                                    name: "left_shoulder_guard",
                                    pose: ID_POSE,
                                    boxes: vec![
                                        CurioBox { origin: [-1.0, -4.0, -3.0], dims: [5.0, 6.0, 6.0], uv: [42.0, 116.0], inflate: [0.6, 0.6, 0.6], mirror: false },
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
        // alexscaves:hazmat_leggings (HazmatArmorModel, slot=legs)
        register_curio_wearable(
            "alexscaves:hazmat_leggings",
            CurioWearableDef {
                slot: CurioSlot::Belt,
                hide_when_invisible: true,
                passes: vec![
                    armor_pass(
                        CurioAttach::Body,
                        [128.0, 128.0],
                        "alexscaves:armor/hazmat_suit_1",
                        CurioPartSpec {
                            name: "body",
                            pose: ID_POSE,
                            boxes: vec![
                                CurioBox { origin: [-4.0, 0.0, -2.0], dims: [8.0, 12.0, 4.0], uv: [16.0, 16.0], inflate: [0.5, 0.5, 0.5], mirror: false },
                            ],
                            children: vec![
                                CurioPartSpec {
                                    name: "jacket",
                                    pose: [0.0, 24.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
                                    boxes: vec![
                                        CurioBox { origin: [-4.0, -24.0, -2.0], dims: [8.0, 12.0, 4.0], uv: [16.0, 32.0], inflate: [0.75, 0.75, 0.75], mirror: false },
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
                        CurioAttach::RightLeg,
                        [128.0, 128.0],
                        "alexscaves:armor/hazmat_suit_1",
                        CurioPartSpec {
                            name: "right_leg",
                            pose: ID_POSE,
                            boxes: vec![
                                CurioBox { origin: [-2.0, 0.0, -2.0], dims: [4.0, 12.0, 4.0], uv: [0.0, 16.0], inflate: [0.5, 0.5, 0.5], mirror: false },
                            ],
                            children: vec![
                                CurioPartSpec {
                                    name: "right_pants",
                                    pose: ID_POSE,
                                    boxes: vec![
                                        CurioBox { origin: [-2.0, 0.0, -2.0], dims: [4.0, 12.0, 4.0], uv: [0.0, 32.0], inflate: [0.6, 0.6, 0.6], mirror: false },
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
                        [128.0, 128.0],
                        "alexscaves:armor/hazmat_suit_1",
                        CurioPartSpec {
                            name: "left_leg",
                            pose: ID_POSE,
                            boxes: vec![
                                CurioBox { origin: [-2.0, 0.0, -2.0], dims: [4.0, 12.0, 4.0], uv: [0.0, 16.0], inflate: [0.5, 0.5, 0.5], mirror: true },
                            ],
                            children: vec![
                                CurioPartSpec {
                                    name: "left_pants",
                                    pose: ID_POSE,
                                    boxes: vec![
                                        CurioBox { origin: [-2.0, 0.0, -2.0], dims: [4.0, 12.0, 4.0], uv: [0.0, 48.0], inflate: [0.6, 0.6, 0.6], mirror: false },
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
        // alexscaves:hazmat_boots (HazmatArmorModel, slot=feet)
        register_curio_wearable(
            "alexscaves:hazmat_boots",
            CurioWearableDef {
                slot: CurioSlot::Feet,
                hide_when_invisible: true,
                passes: vec![
                    armor_pass(
                        CurioAttach::RightLeg,
                        [128.0, 128.0],
                        "alexscaves:armor/hazmat_suit_0",
                        CurioPartSpec {
                            name: "right_leg",
                            pose: ID_POSE,
                            boxes: vec![
                                CurioBox { origin: [-2.0, 0.0, -2.0], dims: [4.0, 12.0, 4.0], uv: [0.0, 16.0], inflate: [0.5, 0.5, 0.5], mirror: false },
                            ],
                            children: vec![
                                CurioPartSpec {
                                    name: "right_pants",
                                    pose: ID_POSE,
                                    boxes: vec![
                                        CurioBox { origin: [-2.0, 0.0, -2.0], dims: [4.0, 12.0, 4.0], uv: [0.0, 32.0], inflate: [0.6, 0.6, 0.6], mirror: false },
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
                        [128.0, 128.0],
                        "alexscaves:armor/hazmat_suit_0",
                        CurioPartSpec {
                            name: "left_leg",
                            pose: ID_POSE,
                            boxes: vec![
                                CurioBox { origin: [-2.0, 0.0, -2.0], dims: [4.0, 12.0, 4.0], uv: [0.0, 16.0], inflate: [0.5, 0.5, 0.5], mirror: true },
                            ],
                            children: vec![
                                CurioPartSpec {
                                    name: "left_pants",
                                    pose: ID_POSE,
                                    boxes: vec![
                                        CurioBox { origin: [-2.0, 0.0, -2.0], dims: [4.0, 12.0, 4.0], uv: [0.0, 48.0], inflate: [0.6, 0.6, 0.6], mirror: false },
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
        // alexscaves:primordial_helmet (PrimordialArmorModel, slot=head)
        register_curio_wearable(
            "alexscaves:primordial_helmet",
            CurioWearableDef {
                slot: CurioSlot::Head,
                hide_when_invisible: true,
                passes: vec![
                    armor_pass(
                        CurioAttach::Head,
                        [128.0, 128.0],
                        "alexscaves:armor/primordial_armor_0",
                        CurioPartSpec {
                            name: "head",
                            pose: ID_POSE,
                            boxes: vec![
                                CurioBox { origin: [-4.0, -8.0, -4.0], dims: [8.0, 8.0, 8.0], uv: [0.0, 0.0], inflate: [0.5, 0.5, 0.5], mirror: false },
                            ],
                            children: vec![
                                CurioPartSpec {
                                    name: "helmet",
                                    pose: ID_POSE,
                                    boxes: vec![
                                        CurioBox { origin: [-6.0, -13.0, 2.0], dims: [12.0, 10.0, 2.0], uv: [100.0, 116.0], inflate: [0.52, 0.52, 0.52], mirror: false },
                                        CurioBox { origin: [-7.0, -14.0, 2.0], dims: [14.0, 11.0, 1.0], uv: [64.0, 116.0], inflate: [0.52, 0.52, 0.52], mirror: false },
                                        CurioBox { origin: [-2.0, -8.0, -7.0], dims: [4.0, 4.0, 3.0], uv: [114.0, 91.0], inflate: [0.52, 0.52, 0.52], mirror: false },
                                        CurioBox { origin: [-3.5, -13.0, -6.9], dims: [7.0, 5.0, 4.0], uv: [95.0, 85.0], inflate: [0.52, 0.52, 0.52], mirror: false },
                                        CurioBox { origin: [2.0, -10.0, -4.0], dims: [2.0, 2.0, 2.0], uv: [120.0, 108.0], inflate: [0.52, 0.52, 0.52], mirror: false },
                                        CurioBox { origin: [-4.0, -10.0, -4.0], dims: [2.0, 2.0, 2.0], uv: [120.0, 112.0], inflate: [0.52, 0.52, 0.52], mirror: true },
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
        // alexscaves:primordial_tunic (PrimordialArmorModel, slot=chest)
        register_curio_wearable(
            "alexscaves:primordial_tunic",
            CurioWearableDef {
                slot: CurioSlot::Back,
                hide_when_invisible: true,
                passes: vec![
                    armor_pass(
                        CurioAttach::Body,
                        [128.0, 128.0],
                        "alexscaves:armor/primordial_armor_0",
                        CurioPartSpec {
                            name: "body",
                            pose: ID_POSE,
                            boxes: Vec::new(),
                            children: vec![
                                CurioPartSpec {
                                    name: "tunic",
                                    pose: ID_POSE,
                                    boxes: vec![
                                        CurioBox { origin: [-4.0, 0.0, -2.0], dims: [8.0, 12.0, 4.0], uv: [16.0, 32.0], inflate: [0.75, 0.75, 0.75], mirror: false },
                                    ],
                                    children: Vec::new(),
                                },
                                CurioPartSpec {
                                    name: "frontFlap",
                                    pose: [0.0, 12.0, -2.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
                                    boxes: vec![
                                        CurioBox { origin: [-3.9, -1.0, 0.1], dims: [8.0, 7.0, 4.0], uv: [95.0, 104.0], inflate: [0.75, 0.75, 0.75], mirror: false },
                                    ],
                                    children: Vec::new(),
                                },
                                CurioPartSpec {
                                    name: "backFlap",
                                    pose: [0.0, 12.0, 2.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
                                    boxes: vec![
                                        CurioBox { origin: [-4.1, -1.0, -4.1], dims: [8.0, 7.0, 4.0], uv: [56.0, 104.0], inflate: [0.75, 0.75, 0.75], mirror: false },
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
                        [128.0, 128.0],
                        "alexscaves:armor/primordial_armor_0",
                        CurioPartSpec {
                            name: "right_arm",
                            pose: ID_POSE,
                            boxes: vec![
                                CurioBox { origin: [-3.0, -2.0, -2.0], dims: [4.0, 12.0, 4.0], uv: [40.0, 16.0], inflate: [0.5, 0.5, 0.5], mirror: false },
                            ],
                            children: vec![
                                CurioPartSpec {
                                    name: "rightBand",
                                    pose: ID_POSE,
                                    boxes: vec![
                                        CurioBox { origin: [-3.0, -2.0, -2.0], dims: [4.0, 12.0, 4.0], uv: [40.0, 32.0], inflate: [0.75, 0.75, 0.75], mirror: false },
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
                        [128.0, 128.0],
                        "alexscaves:armor/primordial_armor_0",
                        CurioPartSpec {
                            name: "left_arm",
                            pose: ID_POSE,
                            boxes: vec![
                                CurioBox { origin: [-1.0, -2.0, -2.0], dims: [4.0, 12.0, 4.0], uv: [40.0, 16.0], inflate: [0.5, 0.5, 0.5], mirror: true },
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
        // alexscaves:primordial_pants (PrimordialArmorModel, slot=legs)
        register_curio_wearable(
            "alexscaves:primordial_pants",
            CurioWearableDef {
                slot: CurioSlot::Belt,
                hide_when_invisible: true,
                passes: vec![
                    armor_pass(
                        CurioAttach::Body,
                        [128.0, 128.0],
                        "alexscaves:armor/primordial_armor_1",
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
                        [128.0, 128.0],
                        "alexscaves:armor/primordial_armor_1",
                        CurioPartSpec {
                            name: "right_leg",
                            pose: ID_POSE,
                            boxes: vec![
                                CurioBox { origin: [-2.0, 0.0, -2.0], dims: [4.0, 12.0, 4.0], uv: [0.0, 16.0], inflate: [0.5, 0.5, 0.5], mirror: false },
                            ],
                            children: vec![
                                CurioPartSpec {
                                    name: "rightLegSpines",
                                    pose: ID_POSE,
                                    boxes: vec![
                                        CurioBox { origin: [-2.0, 0.0, -2.0], dims: [4.0, 12.0, 4.0], uv: [0.0, 32.0], inflate: [0.6, 0.6, 0.6], mirror: false },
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
                        [128.0, 128.0],
                        "alexscaves:armor/primordial_armor_1",
                        CurioPartSpec {
                            name: "left_leg",
                            pose: ID_POSE,
                            boxes: vec![
                                CurioBox { origin: [-2.0, 0.0, -2.0], dims: [4.0, 12.0, 4.0], uv: [0.0, 16.0], inflate: [0.5, 0.5, 0.5], mirror: true },
                            ],
                            children: vec![
                                CurioPartSpec {
                                    name: "leftLegSpines",
                                    pose: ID_POSE,
                                    boxes: vec![
                                        CurioBox { origin: [-2.0, 0.0, -2.0], dims: [4.0, 12.0, 4.0], uv: [0.0, 48.0], inflate: [0.6, 0.6, 0.6], mirror: false },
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
        // alexscaves:rainbounce_boots (RainbounceArmorModel, slot=feet)
        register_curio_wearable(
            "alexscaves:rainbounce_boots",
            CurioWearableDef {
                slot: CurioSlot::Feet,
                hide_when_invisible: true,
                passes: vec![
                    armor_pass(
                        CurioAttach::RightLeg,
                        [128.0, 128.0],
                        "alexscaves:armor/rainbounce_boots",
                        CurioPartSpec {
                            name: "right_leg",
                            pose: ID_POSE,
                            boxes: vec![
                                CurioBox { origin: [-2.0, 0.0, -2.0], dims: [4.0, 12.0, 4.0], uv: [0.0, 16.0], inflate: [0.75, 0.75, 0.75], mirror: false },
                            ],
                            children: vec![
                                CurioPartSpec {
                                    name: "right_pants",
                                    pose: ID_POSE,
                                    boxes: vec![
                                        CurioBox { origin: [-2.0, 0.0, -2.0], dims: [4.0, 12.0, 4.0], uv: [0.0, 32.0], inflate: [0.85, 0.85, 0.85], mirror: false },
                                    ],
                                    children: Vec::new(),
                                },
                            ],
                        },
                        true,
                        true,
                        CurioAnim::None,
                    ),
                    armor_pass(
                        CurioAttach::LeftLeg,
                        [128.0, 128.0],
                        "alexscaves:armor/rainbounce_boots",
                        CurioPartSpec {
                            name: "left_leg",
                            pose: ID_POSE,
                            boxes: vec![
                                CurioBox { origin: [-2.0, 0.0, -2.0], dims: [4.0, 12.0, 4.0], uv: [0.0, 16.0], inflate: [0.75, 0.75, 0.75], mirror: true },
                            ],
                            children: vec![
                                CurioPartSpec {
                                    name: "left_pants",
                                    pose: ID_POSE,
                                    boxes: vec![
                                        CurioBox { origin: [-2.0, 0.0, -2.0], dims: [4.0, 12.0, 4.0], uv: [0.0, 48.0], inflate: [0.85, 0.85, 0.85], mirror: false },
                                    ],
                                    children: Vec::new(),
                                },
                            ],
                        },
                        true,
                        true,
                        CurioAnim::None,
                    ),
                ],
            },
        );
    });
}
