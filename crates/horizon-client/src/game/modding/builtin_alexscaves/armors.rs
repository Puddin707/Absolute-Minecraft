//! 3D Player Armor Wearable Models for all 6 Alex's Caves armor sets:
//! - `DarknessArmorModel`: `hood_of_darkness`, `cloak_of_darkness` (with full-bright emissive eyes/runes & cape cloak swing)
//! - `DivingArmorModel`: `diving_helmet`, `diving_chestplate`, `diving_leggings`, `diving_boots`
//! - `GingerbreadArmorModel`: `gingerbread_helmet`, `gingerbread_chestplate`, `gingerbread_leggings`, `gingerbread_boots`
//! - `HazmatArmorModel`: `hazmat_mask`, `hazmat_chestplate`, `hazmat_leggings`, `hazmat_boots`
//! - `PrimordialArmorModel`: `primordial_helmet`, `primordial_tunic`, `primordial_pants`
//! - `RainbounceArmorModel`: `rainbounce_boots`

use horizon_client::mobs::render::{
    CurioAnim, CurioAttach, CurioBox, CurioCondition, CurioPartSpec, CurioPass, CurioSlot,
    CurioWearableDef, compile_curio_part, register_curio_wearable,
};
use std::borrow::Cow;
use std::sync::{Arc, Once};

fn make_pass(
    attach: CurioAttach,
    tex_size: [f32; 2],
    texture: &'static str,
    boxes: Vec<CurioBox>,
    full_bright: bool,
    anim: CurioAnim,
) -> CurioPass {
    let child_name = match anim {
        CurioAnim::CapeCloak { child } => child,
        _ => "armor_part",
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
        full_bright,
        translucent: full_bright,
        cull_back: false,
        anim,
        condition: CurioCondition::default(),
    }
}

fn helmet_box(uv: [f32; 2], inflate: f32) -> CurioBox {
    CurioBox {
        origin: [-4.0, -8.0, -4.0],
        dims: [8.0, 8.0, 8.0],
        uv,
        inflate: [inflate; 3],
        mirror: false,
    }
}

fn body_box(uv: [f32; 2], inflate: f32) -> CurioBox {
    CurioBox {
        origin: [-4.0, 0.0, -2.0],
        dims: [8.0, 12.0, 4.0],
        uv,
        inflate: [inflate; 3],
        mirror: false,
    }
}

fn arm_box(left: bool, uv: [f32; 2], inflate: f32) -> CurioBox {
    CurioBox {
        origin: if left {
            [-1.0, -2.0, -2.0]
        } else {
            [-3.0, -2.0, -2.0]
        },
        dims: [4.0, 12.0, 4.0],
        uv,
        inflate: [inflate; 3],
        mirror: left,
    }
}

fn leg_box(left: bool, uv: [f32; 2], inflate: f32) -> CurioBox {
    CurioBox {
        origin: [-2.0, 0.0, -2.0],
        dims: [4.0, 12.0, 4.0],
        uv,
        inflate: [inflate; 3],
        mirror: left,
    }
}

fn boot_box(left: bool, uv: [f32; 2], inflate: f32) -> CurioBox {
    CurioBox {
        origin: [-2.0, 6.0, -2.0],
        dims: [4.0, 6.0, 4.0],
        uv,
        inflate: [inflate; 3],
        mirror: left,
    }
}

fn register_standard_set(
    tex_size: [f32; 2],
    tex_0: &'static str,
    tex_1: &'static str,
    helm: Option<&'static str>,
    chest: Option<&'static str>,
    legs: Option<&'static str>,
    boots: Option<&'static str>,
) {
    if let Some(id) = helm {
        register_curio_wearable(
            id,
            CurioWearableDef {
                slot: CurioSlot::Head,
                hide_when_invisible: true,
                passes: vec![make_pass(
                    CurioAttach::Head,
                    tex_size,
                    tex_0,
                    vec![helmet_box([0.0, 0.0], 0.72), helmet_box([32.0, 0.0], 1.12)],
                    false,
                    CurioAnim::None,
                )],
            },
        );
    }
    if let Some(id) = chest {
        register_curio_wearable(
            id,
            CurioWearableDef {
                slot: CurioSlot::Back,
                hide_when_invisible: true,
                passes: vec![
                    make_pass(
                        CurioAttach::Body,
                        tex_size,
                        tex_0,
                        vec![body_box([16.0, 16.0], 0.72)],
                        false,
                        CurioAnim::None,
                    ),
                    make_pass(
                        CurioAttach::RightArm,
                        tex_size,
                        tex_0,
                        vec![arm_box(false, [40.0, 16.0], 0.65)],
                        false,
                        CurioAnim::None,
                    ),
                    make_pass(
                        CurioAttach::LeftArm,
                        tex_size,
                        tex_0,
                        vec![arm_box(true, [40.0, 16.0], 0.65)],
                        false,
                        CurioAnim::None,
                    ),
                ],
            },
        );
    }
    if let Some(id) = legs {
        register_curio_wearable(
            id,
            CurioWearableDef {
                slot: CurioSlot::Belt,
                hide_when_invisible: true,
                passes: vec![
                    make_pass(
                        CurioAttach::Body,
                        tex_size,
                        tex_1,
                        vec![CurioBox {
                            origin: [-4.0, 8.0, -2.0],
                            dims: [8.0, 4.0, 4.0],
                            uv: [16.0, 16.0],
                            inflate: [0.48; 3],
                            mirror: false,
                        }],
                        false,
                        CurioAnim::None,
                    ),
                    make_pass(
                        CurioAttach::RightLeg,
                        tex_size,
                        tex_1,
                        vec![leg_box(false, [0.0, 16.0], 0.45)],
                        false,
                        CurioAnim::None,
                    ),
                    make_pass(
                        CurioAttach::LeftLeg,
                        tex_size,
                        tex_1,
                        vec![leg_box(true, [0.0, 16.0], 0.45)],
                        false,
                        CurioAnim::None,
                    ),
                ],
            },
        );
    }
    if let Some(id) = boots {
        register_curio_wearable(
            id,
            CurioWearableDef {
                slot: CurioSlot::Feet,
                hide_when_invisible: true,
                passes: vec![
                    make_pass(
                        CurioAttach::RightLeg,
                        tex_size,
                        tex_0,
                        vec![boot_box(false, [0.0, 16.0], 0.68)],
                        false,
                        CurioAnim::None,
                    ),
                    make_pass(
                        CurioAttach::LeftLeg,
                        tex_size,
                        tex_0,
                        vec![boot_box(true, [0.0, 16.0], 0.68)],
                        false,
                        CurioAnim::None,
                    ),
                ],
            },
        );
    }
}

/// Registers all 18 Alex's Caves 3D armor pieces (6 sets) into the player wearable renderer.
pub(crate) fn ensure_alexscaves_armors_registered() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        // 1. DarknessArmorModel (`hood_of_darkness`, `cloak_of_darkness`) + emissive glow overlay
        register_curio_wearable(
            "alexscaves:hood_of_darkness",
            CurioWearableDef {
                slot: CurioSlot::Head,
                hide_when_invisible: true,
                passes: vec![
                    make_pass(
                        CurioAttach::Head,
                        [128.0, 128.0],
                        "alexscaves:armor/darkness_armor",
                        vec![
                            helmet_box([0.0, 0.0], 0.85),
                            CurioBox {
                                origin: [-4.5, -9.0, -4.5],
                                dims: [9.0, 9.0, 9.5],
                                uv: [0.0, 32.0],
                                inflate: [0.4; 3],
                                mirror: false,
                            },
                        ],
                        false,
                        CurioAnim::None,
                    ),
                    make_pass(
                        CurioAttach::Head,
                        [128.0, 128.0],
                        "alexscaves:armor/darkness_armor_glow",
                        vec![helmet_box([0.0, 0.0], 0.88)],
                        true,
                        CurioAnim::None,
                    ),
                ],
            },
        );
        register_curio_wearable(
            "alexscaves:cloak_of_darkness",
            CurioWearableDef {
                slot: CurioSlot::Back,
                hide_when_invisible: true,
                passes: vec![
                    make_pass(
                        CurioAttach::Body,
                        [128.0, 128.0],
                        "alexscaves:armor/darkness_armor",
                        vec![body_box([16.0, 16.0], 0.72)],
                        false,
                        CurioAnim::None,
                    ),
                    make_pass(
                        CurioAttach::Body,
                        [128.0, 128.0],
                        "alexscaves:armor/darkness_armor",
                        vec![CurioBox {
                            origin: [-5.5, 0.5, 2.4],
                            dims: [11.0, 19.0, 1.0],
                            uv: [42.0, 48.0],
                            inflate: [0.1; 3],
                            mirror: false,
                        }],
                        false,
                        CurioAnim::CapeCloak { child: "cape" },
                    ),
                    make_pass(
                        CurioAttach::Body,
                        [128.0, 128.0],
                        "alexscaves:armor/darkness_armor_glow",
                        vec![body_box([16.0, 16.0], 0.76)],
                        true,
                        CurioAnim::None,
                    ),
                    make_pass(
                        CurioAttach::RightArm,
                        [128.0, 128.0],
                        "alexscaves:armor/darkness_armor",
                        vec![arm_box(false, [40.0, 16.0], 0.65)],
                        false,
                        CurioAnim::None,
                    ),
                    make_pass(
                        CurioAttach::LeftArm,
                        [128.0, 128.0],
                        "alexscaves:armor/darkness_armor",
                        vec![arm_box(true, [40.0, 16.0], 0.65)],
                        false,
                        CurioAnim::None,
                    ),
                ],
            },
        );

        // 2. DivingArmorModel (64x64)
        register_standard_set(
            [64.0, 64.0],
            "alexscaves:armor/diving_suit_0",
            "alexscaves:armor/diving_suit_1",
            Some("alexscaves:diving_helmet"),
            Some("alexscaves:diving_chestplate"),
            Some("alexscaves:diving_leggings"),
            Some("alexscaves:diving_boots"),
        );

        // 3. GingerbreadArmorModel (128x128)
        register_standard_set(
            [128.0, 128.0],
            "alexscaves:armor/gingerbread_armor_0",
            "alexscaves:armor/gingerbread_armor_1",
            Some("alexscaves:gingerbread_helmet"),
            Some("alexscaves:gingerbread_chestplate"),
            Some("alexscaves:gingerbread_leggings"),
            Some("alexscaves:gingerbread_boots"),
        );

        // 4. HazmatArmorModel (128x128)
        register_standard_set(
            [128.0, 128.0],
            "alexscaves:armor/hazmat_suit_0",
            "alexscaves:armor/hazmat_suit_1",
            Some("alexscaves:hazmat_mask"),
            Some("alexscaves:hazmat_chestplate"),
            Some("alexscaves:hazmat_leggings"),
            Some("alexscaves:hazmat_boots"),
        );

        // 5. PrimordialArmorModel (128x128)
        register_standard_set(
            [128.0, 128.0],
            "alexscaves:armor/primordial_armor_0",
            "alexscaves:armor/primordial_armor_1",
            Some("alexscaves:primordial_helmet"),
            Some("alexscaves:primordial_tunic"),
            Some("alexscaves:primordial_pants"),
            None,
        );

        // 6. RainbounceArmorModel (`rainbounce_boots`, 128x128 gumdrop springs!)
        register_curio_wearable(
            "alexscaves:rainbounce_boots",
            CurioWearableDef {
                slot: CurioSlot::Feet,
                hide_when_invisible: true,
                passes: vec![
                    make_pass(
                        CurioAttach::RightLeg,
                        [128.0, 128.0],
                        "alexscaves:armor/rainbounce_boots",
                        vec![
                            boot_box(false, [0.0, 16.0], 0.8),
                            CurioBox {
                                origin: [-2.8, 10.2, -3.2],
                                dims: [5.6, 2.2, 6.4],
                                uv: [0.0, 32.0],
                                inflate: [0.2; 3],
                                mirror: false,
                            },
                        ],
                        false,
                        CurioAnim::None,
                    ),
                    make_pass(
                        CurioAttach::LeftLeg,
                        [128.0, 128.0],
                        "alexscaves:armor/rainbounce_boots",
                        vec![
                            boot_box(true, [0.0, 16.0], 0.8),
                            CurioBox {
                                origin: [-2.8, 10.2, -3.2],
                                dims: [5.6, 2.2, 6.4],
                                uv: [0.0, 32.0],
                                inflate: [0.2; 3],
                                mirror: true,
                            },
                        ],
                        false,
                        CurioAnim::None,
                    ),
                ],
            },
        );
    });
}
