//! Blocks mobs carry: block items in a hand (`ItemInHandLayer`) and the
//! block state an enderman holds (`CarriedBlockLayer`). Also the block
//! models mobs wear (`SnowGolemHeadLayer`, `MushroomCowMushroomLayer`).
use super::Game;
use horizon_client::{
    items::ItemStack,
    mesher::Vertex,
    mobs::{Mob, Species, render},
    particles::ELDER_GUARDIAN_LIFETIME,
};

// `FishingRodCast`: the main hand takes precedence when both hold rods.
fn fishing_cast_item(
    player_id: u32,
    hook_owners: impl Iterator<Item = u32>,
    main_hand_rod: bool,
    off_hand: bool,
) -> bool {
    hook_owners.into_iter().any(|owner| owner == player_id) && main_hand_rod != off_hand
}

/// `CarriedBlockLayer.submit`: block models use coordinates in [0, 1].
fn carried_block_matrix(base: glam::Mat4) -> glam::Mat4 {
    base * glam::Mat4::from_translation(glam::Vec3::new(0.0, 0.6875, -0.75))
        * glam::Mat4::from_rotation_x(20.0f32.to_radians())
        * glam::Mat4::from_rotation_y(45.0f32.to_radians())
        * glam::Mat4::from_translation(glam::Vec3::new(0.25, 0.1875, 0.25))
        * glam::Mat4::from_scale(glam::Vec3::new(-0.5, -0.5, 0.5))
        * glam::Mat4::from_rotation_y(90.0f32.to_radians())
}

/// Drops the quads of `out[first..]` that face away from the eye, which is the origin of
/// camera-relative vertices, as a pipeline that culls back faces does. A quad's front is
/// the side its winding faces, `(v1 - v0) x (v2 - v0)` (`FaceBakery.calculateFacing`), not
/// the baked `facing` in `Vertex::normal`: that is the nearest axis, 45 degrees off for a
/// cross model's planes, and would keep the wrong one of a coplanar pair from some angles.
fn cull_back_quads(out: &mut Vec<Vertex>, first: usize) {
    let mut kept = first;
    for quad in (first..out.len()).step_by(4) {
        let [a, b, c] = [0, 1, 2].map(|k| glam::Vec3::from_array(out[quad + k].pos));
        // The eye is at the origin: the front is seen when `front . (eye - a) > 0`.
        if (b - a).cross(c - a).dot(a) < 0.0 {
            out.copy_within(quad..quad + 4, kept);
            kept += 4;
        }
    }
    out.truncate(kept);
}

/// `CustomHeadLayer.translateToHead` and the banner's `head` display.
fn banner_matrix(head: glam::Mat4) -> glam::Mat4 {
    head * glam::Mat4::from_translation(glam::Vec3::new(0.0, -0.25, 0.0))
        * glam::Mat4::from_rotation_y(std::f32::consts::PI)
        * glam::Mat4::from_scale(glam::Vec3::new(0.625, -0.625, -0.625))
        * glam::Mat4::from_translation(glam::Vec3::new(0.0, 1.0, 7.0 / 16.0))
        * glam::Mat4::from_rotation_y(std::f32::consts::PI)
        * glam::Mat4::from_scale(glam::Vec3::splat(1.5))
        * glam::Mat4::from_translation(glam::Vec3::new(0.0, -0.5, 0.0))
        * glam::Mat4::from_scale(glam::Vec3::new(2.0 / 3.0, -2.0 / 3.0, -2.0 / 3.0))
}

/// `BlockDecorationLayer.submit` and `CopperGolemModel.applyBlockOnAntennaTransform`, then the
/// block model's own display transformation, which `BlockModelRenderState.submitModel` post-multiplies.
fn antenna_block_matrix(head: glam::Mat4, flowerbed_shift: bool) -> glam::Mat4 {
    // UNIT_CUBE_BOTTOM_CENTER_TO_ANTENNA_CENTER: translation(-0.5, 0, -0.5)
    // then rotateAround(Z 180, 0.5, 0.5, 0.5), which JOML post-multiplies.
    let unit = glam::Mat4::from_translation(glam::Vec3::new(-0.5, 0.0, -0.5))
        * glam::Mat4::from_translation(glam::Vec3::splat(0.5))
        * glam::Mat4::from_rotation_z(180.0f32.to_radians())
        * glam::Mat4::from_translation(glam::Vec3::splat(-0.5));
    let t = head * glam::Mat4::from_translation(glam::Vec3::new(0.0, -1.75, 0.0)) * unit;
    if flowerbed_shift {
        // `BuiltInBlockModels.createFlowerBedModel`'s Transformation(0.25, 0, 0.25).
        t * glam::Mat4::from_translation(glam::Vec3::new(0.25, 0.0, 0.25))
    } else {
        t
    }
}

impl Game<'_> {
    /// `ElderGuardianParticleGroup`: the ghostly elder guardian that swings
    /// up in front of the camera while the curse is laid, fading in and out.
    pub(super) fn elder_apparition_geometry(&self, alpha: f64, out: &mut Vec<Vertex>) {
        for &left in self.particles.elder_guardians() {
            self.elder_guardian_geometry(left, alpha, out);
        }
    }

    fn elder_guardian_geometry(&self, left: i32, alpha: f64, out: &mut Vec<Vertex>) {
        let Some(kind) = self.res.mob_types().get("minecraft:elder_guardian") else {
            return;
        };
        let Some(r) = self.gui.atlas.sprites.get("entity/guardian_elder").copied() else {
            return;
        };
        let age = (ELDER_GUARDIAN_LIFETIME - left) as f32 + alpha as f32;
        let t = age / ELDER_GUARDIAN_LIFETIME as f32;
        let fade = 0.05 + 0.5 * (t * std::f32::consts::PI).sin();
        let color = (((fade * 255.0) as u32) << 24) | 0x00FF_FFFF;
        let (yaw, pitch) = (self.yaw.to_radians(), self.pitch.to_radians());
        let forward = glam::Vec3::new(
            -yaw.sin() * pitch.cos(),
            -pitch.sin(),
            yaw.cos() * pitch.cos(),
        );
        let right = forward.cross(glam::Vec3::Y).normalize_or_zero();
        let up = right.cross(forward).normalize_or_zero();
        // The camera's rotation: local +x right, +y up, +z behind.
        let camera = glam::Mat4::from_cols(
            right.extend(0.0),
            up.extend(0.0),
            (-forward).extend(0.0),
            glam::Vec4::W,
        );
        let k = 0.425_531_92;
        let m = camera
            * glam::Mat4::from_rotation_x((60.0 - 150.0 * t).to_radians())
            * glam::Mat4::from_scale(glam::Vec3::new(k, -k, -k))
            * glam::Mat4::from_translation(glam::Vec3::new(0.0, -0.56, 3.5));
        let poses = horizon_client::mobs::anim::Poses::new(&kind.model);
        render::draw(
            &kind.model,
            m,
            &poses,
            [r.u0, r.v0, r.u1, r.v1],
            color,
            240 | 240 << 8,
            0,
            out,
        );
    }
    /// The ominous banner a raid captain wears on its head: the banner model
    /// with its eight pattern layers (`CustomHeadLayer`).
    fn captain_banner_geometry(
        &self,
        mob: &Mob,
        camera: glam::DVec3,
        alpha: f64,
        light: u32,
        out: &mut Vec<Vertex>,
    ) {
        use horizon_client::mobs::anim::Poses;
        if !horizon_client::mobs::raider::is_captain(mob) {
            return;
        }
        let Some((pole, flag)) = &self.entity_models.banner else {
            return;
        };
        let Some(head) =
            render::part_transform(mob, alpha as f32, camera, self.res.mob_data(), "head")
        else {
            return;
        };
        let m = banner_matrix(head);
        let atlas = &self.gui.atlas;
        let uv = |name: &str| atlas.sprites.get(name).map(|r| [r.u0, r.v0, r.u1, r.v1]);
        // BannerRenderer: the flag sways with a per-banner phase.
        let phase =
            (((u64::from(mob.id) * 7 + u64::from(mob.age)) % 100) as f32 + alpha as f32) / 100.0;
        let mut flag_poses = Poses::new(flag);
        flag_poses.xrot(
            "flag",
            (-0.0125 + 0.01 * (2.0 * std::f32::consts::PI * phase).cos()) * std::f32::consts::PI,
        );
        let still = Poses::new(pole);
        let white = 0xFFFF_FFFF;
        if let Some(r) = uv("entity/banner/banner_base") {
            render::draw(pole, m, &still, r, white, light, 0, out);
            render::draw(flag, m, &flag_poses, r, white, light, 0, out);
        }
        let layers =
            std::iter::once(("base", "white")).chain(horizon_client::item_data::OMINOUS_LAYERS);
        for (pattern, dye) in layers {
            let Some(r) = uv(&format!("entity/banner/{pattern}")) else {
                continue;
            };
            let index = render::DYE_NAMES
                .iter()
                .position(|n| *n == dye)
                .unwrap_or(0);
            let color = render::abgr(render::dye(index));
            render::draw(flag, m, &flag_poses, r, color, light, 0, out);
        }
    }
    /// `BlockModelRenderState.submit` of a block state's baked model, as every block layer of
    /// a mob draws it (`CarriedBlockLayer`, `MushroomCowMushroomLayer`, `SnowGolemHeadLayer`,
    /// `IronGolemFlowerLayer`, `BlockDecorationLayer`): lit, through
    /// `Sheets.cutoutBlockItemSheet` or `translucentBlockItemSheet`, whose `ITEM_CUTOUT` and
    /// `ITEM_TRANSLUCENT` pipelines cull back faces. Without the cull both coplanar sides of
    /// a cross model (a flower, a mushroom) are drawn and flicker as the mob moves. `CULL_BACK`
    /// would drop them too, but it turns off the normal lighting this model needs.
    pub(in crate::game) fn block_layer_vertices(
        &self,
        state: horizon_world::registry::BlockStateId,
        seed: i64,
        t: glam::Mat4,
        light: u32,
        out: &mut Vec<Vertex>,
    ) {
        let first = out.len();
        self.block_model_vertices(state, seed, t, light, true, out);
        cull_back_quads(out, first);
    }
    /// The blocks one mob holds or carries.
    pub(super) fn mob_block_geometry(
        &self,
        mob: &Mob,
        camera: glam::DVec3,
        alpha: f64,
        light: u32,
        skin: Option<&mut super::creatures::Skinned>,
        out: &mut Vec<Vertex>,
    ) {
        horizon_client::mobs::citadel::astemir::sync_resource_source(&self.pack.source);
        self.captain_banner_geometry(mob, camera, alpha, light, out);
        self.held_item_geometry(mob, camera, alpha, light, true, skin, out);
        self.worn_block_geometry(mob, camera, alpha, light, out);
        self.head_item_geometry(mob, camera, alpha, light, true, out);
        self.golem_flower_geometry(mob, camera, alpha, light, out);
        self.antenna_block_geometry(mob, camera, alpha, light, out);
        self.therimoss_held_boulder_geometry(mob, camera, alpha, light, out);
        if mob.species() == Species::Enderman
            && let Some(state) = mob.extra.carried
        {
            // CarriedBlockLayer: OverlayTexture.NO_OVERLAY, never the hurt tint;
            // the block's baked model (seed 42) on the unit cube, not centred.
            let base = render::base_transform(mob, alpha as f32, camera);
            let t = carried_block_matrix(base);
            // Preserve cross models (flowers, fungi) and state properties (facing).
            self.block_layer_vertices(state, 42, t, light, out);
        }
    }
    /// `BlockDecorationLayer.submit`: the block item in a copper golem's
    /// antenna slot (a flower, or any block item), drawn at the antenna by
    /// `CopperGolemModel.applyBlockOnAntennaTransform` with `NO_OVERLAY`. Only
    /// the block's default state with the item's `block_state` component
    /// applied (`BlockItemStateProperties.apply`).
    fn antenna_block_geometry(
        &self,
        mob: &Mob,
        camera: glam::DVec3,
        alpha: f64,
        light: u32,
        out: &mut Vec<Vertex>,
    ) {
        if mob.species() != Species::CopperGolem || mob.is_invisible() {
            return;
        }
        let Some(stack) = mob.saddle_item() else {
            return;
        };
        let Some(mut state) = self.pack.assets.registry.default_state(&stack.item) else {
            return;
        };
        // CopperGolemRenderer.extractRenderState: blockItemState.apply, one
        // property at a time; a property the block lacks or a value it
        // cannot take leaves the state as it was.
        if let Some(horizon_core::nbt::Tag::Compound(saved)) =
            stack.data().and_then(|d| d.other("minecraft:block_state"))
        {
            for (k, v) in saved.iter() {
                let horizon_core::nbt::Tag::String(v) = v else {
                    continue;
                };
                let (k, v) = (k.to_string_lossy(), v.to_string_lossy());
                let has = self
                    .pack
                    .assets
                    .registry
                    .state(state)
                    .is_some_and(|s| s.properties.contains_key(&*k));
                if has && let Some(next) = self.with_props(state, &[(&*k, &*v)]) {
                    state = next;
                }
            }
        }
        let Some(head) =
            render::part_transform(mob, alpha as f32, camera, self.res.mob_data(), "head")
        else {
            return;
        };
        // Only wildflowers and pink petals carry the flowerbed display shift.
        let flowerbeds = matches!(
            &*stack.item,
            "minecraft:wildflowers" | "minecraft:pink_petals"
        );
        let t = antenna_block_matrix(head, flowerbeds);
        self.block_layer_vertices(state, 42, t, light, out);
    }
    /// `IronGolemFlowerLayer`: the poppy in the right arm while the golem
    /// offers it (`getOfferFlowerTick() > 0`), drawn with `NO_OVERLAY`.
    fn golem_flower_geometry(
        &self,
        mob: &Mob,
        camera: glam::DVec3,
        alpha: f64,
        light: u32,
        out: &mut Vec<Vertex>,
    ) {
        use glam::{Mat4, Vec3};
        if mob.species() != Species::IronGolem || mob.extra.counter <= 0 || mob.is_invisible() {
            return;
        }
        let Some(state) = self.pack.assets.registry.default_state("minecraft:poppy") else {
            return;
        };
        let Some(arm) =
            render::part_transform(mob, alpha as f32, camera, self.res.mob_data(), "right_arm")
        else {
            return;
        };
        let t = arm
            * Mat4::from_translation(Vec3::new(-1.1875, 1.0625, -0.9375))
            * Mat4::from_translation(Vec3::splat(0.5))
            * Mat4::from_scale(Vec3::splat(0.5))
            * Mat4::from_rotation_x((-90.0f32).to_radians())
            * Mat4::from_translation(Vec3::splat(-0.5));
        self.block_layer_vertices(state, 42, t, light, out);
    }
    /// Archie's Dinosaurs `TherimossClient` + `LevelRendererMixin`: draws the boulder
    /// (`ec_ad:therimoss_projectile`) anchored to `Therimoss`'s `"rightItem"` bone with local
    /// offset `(0.0, 0.0, -0.5)` during throw wind-up (`THERI_ATTACK3`, ticks `12..34`).
    fn therimoss_held_boulder_geometry(
        &self,
        mob: &Mob,
        camera: glam::DVec3,
        alpha: f64,
        light: u32,
        out: &mut Vec<Vertex>,
    ) {
        use horizon_client::mobs::citadel::astemir::{self, ec_ad_anim};
        if mob.kind.id != "ec_ad:therimoss" || mob.is_invisible() {
            return;
        }
        let (action_id, tick, _, _) = ec_ad_anim::unpack_action(mob.extra.ints[3]);
        if action_id != ec_ad_anim::THERI_ATTACK3 || !(12..34).contains(&tick) {
            return;
        }
        let Some(r) = self
            .gui
            .atlas
            .sprites
            .get("ec_ad:entity/projectiles/therimoss_projectile")
            .copied()
        else {
            return;
        };
        let Some(hand) =
            render::part_transform(mob, alpha as f32, camera, self.res.mob_data(), "rightItem")
        else {
            return;
        };
        let part = astemir::model_by_key("ec_ad", "entity/therimoss_projectile")
            .unwrap_or_else(astemir::therimoss_projectile_model);
        let mut poses = horizon_client::mobs::anim::Poses::new(&part);
        astemir::apply_default_visibility("ec_ad", "entity/therimoss_projectile", &mut poses);
        let boulder_c = hand.transform_point3(glam::Vec3::new(0.0, 0.0, -0.5));
        let yaw_diff = (mob.body_yaw - mob.previous_body_yaw + 180.0).rem_euclid(360.0) - 180.0;
        let yaw = mob.previous_body_yaw + alpha as f32 * yaw_diff;
        let base = glam::Mat4::from_translation(boulder_c)
            * glam::Mat4::from_rotation_y((180.0 - yaw).to_radians())
            * glam::Mat4::from_scale(glam::Vec3::new(-1.0, -1.0, 1.0))
            * glam::Mat4::from_translation(glam::Vec3::new(0.0, -1.501, 0.0));
        let start = out.len();
        render::draw(
            &part,
            base,
            &poses,
            [r.u0, r.v0, r.u1, r.v1],
            0xFFFF_FFFF,
            light,
            0,
            out,
        );
        self.lit_entity(start..out.len());
    }
    /// `SnowGolemHeadLayer` and `MushroomCowMushroomLayer`: the carved pumpkin
    /// on a snow golem's head, and the mushrooms on an adult mooshroom's back
    /// and head, as baked block models.
    fn worn_block_geometry(
        &self,
        mob: &Mob,
        camera: glam::DVec3,
        alpha: f64,
        light: u32,
        out: &mut Vec<Vertex>,
    ) {
        use glam::{Mat4, Vec3};
        let species = mob.species();
        let on_head = match species {
            Species::SnowGolem => !mob.extra.sheared,
            Species::Mooshroom => !mob.is_baby(),
            _ => false,
        };
        // The layers draw nothing on an invisible mob (the glow outline is not drawn).
        if !on_head || mob.is_invisible() {
            return;
        }
        let registry = &self.pack.assets.registry;
        let block = match species {
            Species::SnowGolem => "minecraft:carved_pumpkin",
            _ if mob.extra.variant == 1 => "minecraft:brown_mushroom",
            _ => "minecraft:red_mushroom",
        };
        let Some(state) = registry.default_state(block) else {
            return;
        };
        let alpha = alpha as f32;
        let Some(head) = render::part_transform(mob, alpha, camera, self.res.mob_data(), "head")
        else {
            return;
        };
        let unit = Mat4::from_translation(Vec3::splat(-0.5));
        let flip = Mat4::from_scale(Vec3::new(-1.0, -1.0, 1.0));
        let at = |x: f32, y: f32, z: f32| Mat4::from_translation(Vec3::new(x, y, z));
        let spin = |degrees: f32| Mat4::from_rotation_y(degrees.to_radians());
        let transforms = if species == Species::SnowGolem {
            vec![
                head * at(0.0, -0.34375, 0.0)
                    * spin(180.0)
                    * Mat4::from_scale(Vec3::new(0.625, -0.625, -0.625))
                    * unit,
            ]
        } else {
            let base = render::base_transform(mob, alpha, camera);
            vec![
                base * at(0.2, -0.35, 0.5) * spin(-48.0) * flip * unit,
                base * at(0.2, -0.35, 0.5)
                    * spin(42.0)
                    * at(0.1, 0.0, -0.6)
                    * spin(-48.0)
                    * flip
                    * unit,
                head * at(0.0, -0.7, -0.2) * spin(-78.0) * flip * unit,
            ]
        };
        // The hurt tint reaches these blocks as it does the body.
        let overlay = horizon_client::overlay::living(0.0, mob.hurt_time > 0 || mob.death_time > 0);
        for t in transforms {
            let start = out.len();
            self.block_layer_vertices(state, 0, t, light, out);
            for vertex in &mut out[start..] {
                vertex.layer = overlay;
            }
        }
    }
    /// `ItemInHandLayer`: both hands through the item model pipeline; `lit`
    /// applies the level's diffuse lighting (off for GUI previews, which
    /// light the projected quads themselves).
    /// `skin`: the mob's GPU path draws, which a lit item joins when it can.
    pub(super) fn held_item_geometry(
        &self,
        mob: &Mob,
        camera: glam::DVec3,
        alpha: f64,
        light: u32,
        lit: bool,
        mut skin: Option<&mut super::creatures::Skinned>,
        out: &mut Vec<Vertex>,
    ) {
        horizon_client::mobs::citadel::astemir::sync_resource_source(&self.pack.source);
        let is_local_player = self
            .player_model
            .as_ref()
            .is_some_and(|p| p.id == mob.id && p.kind.id == mob.kind.id);
        if is_local_player
            && let Some(carried) = &self.carried_object
            && !mob.extra.swim.amount(alpha as f32).gt(&0.01)
            && !mob.extra.fall_flying
        {
            // World-space player frame at the player's feet: Y is UP (+Y) and -Z is forward.
            // Using `render::base_transform` here would apply MC's Y-down entity model flip
            // twice for `render_posed` (rendering carried mobs upside down) and invert carried blocks.
            let body = horizon_client::mobs::anim::body_rot(mob, alpha as f32);
            let p = glam::DVec3::new(
                mob.previous.x + (mob.position.x - mob.previous.x) * alpha,
                mob.previous.y + (mob.position.y - mob.previous.y) * alpha,
                mob.previous.z + (mob.position.z - mob.previous.z) * alpha,
            ) - camera;
            let world_base = glam::Mat4::from_translation(p.as_vec3())
                * glam::Mat4::from_rotation_y((180.0 - body).to_radians());
            let crouch_y = if mob.extra.crouching { -0.25 } else { 0.0 };
            let mut owner = super::item_draw::owner_at(
                [mob.position.x, mob.position.y, mob.position.z],
                mob.body_yaw,
                &mob.kind.id,
            );
            owner.main_arm_left = mob.main_arm_left();
            match carried {
                crate::game::builtin_carry_on::CarriedObject::Block {
                    state: block_state,
                    block_name,
                    ..
                } => {
                    let visual_id =
                        match crate::game::builtin_carry_on::carry_on_model_override(block_name) {
                            Some((_, id)) => id.to_owned(),
                            None => block_name.clone(),
                        };
                    let render_stack = ItemStack::new(&visual_id, 1);
                    let rot_y = if carried.is_chest() {
                        std::f32::consts::PI
                    } else {
                        0.0
                    };
                    let t = world_base
                        * glam::Mat4::from_translation(glam::Vec3::new(
                            0.0,
                            0.88 + crouch_y,
                            -0.52,
                        ))
                        * glam::Mat4::from_rotation_y(rot_y)
                        * glam::Mat4::from_scale(glam::Vec3::splat(0.58));
                    let state = self.resolve_item_in_hand(
                        &render_stack,
                        horizon_assets::item_model::DisplayContext::None,
                        Some(&owner),
                        mob.id as i32 + 2,
                        horizon_client::cit::Hand::Main,
                    );
                    let before_len = out.len();
                    if lit {
                        self.submit_item_world(&state, t, light, out);
                    } else {
                        self.submit_item_unlit(&state, t, light, out);
                    }
                    if out.len() == before_len && lit {
                        self.block_model_vertices(
                            *block_state,
                            42,
                            t * glam::Mat4::from_translation(glam::Vec3::splat(-0.5)),
                            light,
                            true,
                            out,
                        );
                    }
                }
                crate::game::builtin_carry_on::CarriedObject::Mob {
                    mob: carried_mob, ..
                } => {
                    let mut cmob = (**carried_mob).clone();
                    cmob.yaw = 0.0;
                    cmob.previous_yaw = 0.0;
                    cmob.body_yaw = 0.0;
                    cmob.previous_body_yaw = 0.0;
                    cmob.head_yaw = 0.0;
                    cmob.previous_head_yaw = 0.0;
                    cmob.head_pitch = 0.0;
                    cmob.previous_head_pitch = 0.0;
                    cmob.limb_speed = 0.0;
                    cmob.previous_limb_speed = 0.0;
                    cmob.hurt_time = 0;
                    let mw = (cmob.kind.width as f32 * cmob.model_scale()).max(0.35);
                    let mh = (cmob.kind.height as f32 * cmob.model_scale()).max(0.35);
                    let mult = (mw * mh).min(9.9);
                    let scale = ((10.0 - mult) * 0.075).clamp(0.28, 0.78);
                    let origin = world_base
                        * glam::Mat4::from_translation(glam::Vec3::new(
                            0.0,
                            0.62 + crouch_y,
                            -(mw * scale * 0.55 + 0.42),
                        ))
                        * glam::Mat4::from_rotation_y(std::f32::consts::PI)
                        * glam::Mat4::from_scale(glam::Vec3::splat(scale));
                    let atlas_sprites = &self.gui.atlas.sprites;
                    let lookup =
                        |name: &str| atlas_sprites.get(name).map(|r| [r.u0, r.v0, r.u1, r.v1]);
                    render::render_posed(
                        &cmob,
                        alpha as f32,
                        origin,
                        &lookup,
                        light,
                        self.res.mob_data(),
                        &Default::default(),
                        out,
                    );
                }
            }
            return;
        }
        // Alex's Mobs `LayerCockroachMaracas`: four maracas held in the front and mid legs.
        if mob.kind.id == "alexsmobs:cockroach" && mob.extra.flag {
            let st = horizon_client::mobs::citadel::get_anim_progress(mob);
            if let Some(model) = horizon_client::mobs::citadel::model("alexsmobs:cockroach") {
                let alpha32 = alpha as f32;
                let base = render::base_transform(mob, alpha32, camera);
                let s = horizon_client::mobs::anim::state(mob, alpha32);
                let mut poses = horizon_client::mobs::anim::Poses::new(&model);
                horizon_client::mobs::citadel::setup_anim(mob, &s, &mut poses);
                let maraca = ItemStack::new("alexsmobs:maraca", 1);
                let owner = super::item_draw::owner_at(
                    [mob.position.x, mob.position.y, mob.position.z],
                    mob.body_yaw,
                    &mob.kind.id,
                );
                let state = self.resolve_item_in_hand(
                    &maraca,
                    horizon_assets::item_model::DisplayContext::Ground,
                    Some(&owner),
                    mob.id as i32 + 17,
                    horizon_client::cit::Hand::Main,
                );
                let _ = st;
                let legs = [
                    ("right_leg_front", -0.25_f32, -90.0_f32, 60.0_f32),
                    ("left_leg_front", 0.25, 90.0, -120.0),
                    ("right_leg_mid", -0.35, -90.0, 60.0),
                    ("left_leg_mid", 0.35, 90.0, -120.0),
                ];
                for (part_name, tx, rx, rz) in legs {
                    if let Some(lm) = render::part_matrix(&model, base, &poses, part_name, 0.0) {
                        let t = lm
                            * glam::Mat4::from_translation(glam::Vec3::new(tx, 0.0, 0.0))
                            * glam::Mat4::from_scale(glam::Vec3::splat(1.4))
                            * glam::Mat4::from_rotation_x(rx.to_radians())
                            * glam::Mat4::from_rotation_z(rz.to_radians());
                        if lit
                            && let Some(skinned) = skin.as_deref_mut()
                            && self.skin_item_into(&state, t, light, skinned)
                        {
                            continue;
                        }
                        if lit {
                            self.submit_item_world(&state, t, light, out);
                        } else {
                            self.submit_item_unlit(&state, t, light, out);
                        }
                    }
                }
            }
        }
        // ItemInHandLayer submits with OverlayTexture.NO_OVERLAY: no hurt tint.
        let mut drawn_main_dual_id: Option<&'static str> = None;
        for (slot, off_hand) in [
            (horizon_items::equipment::MAINHAND, false),
            (horizon_items::equipment::OFFHAND, true),
        ] {
            let local_player = is_local_player;
            let item_held = mob.extra.slot_stack(slot).map(|s| s.item.clone());
            let Some(item) = &item_held else {
                continue;
            };
            let left = off_hand != mob.main_arm_left();
            if mob.kind.id == "minecraft:player"
                && let Some((spec, sprite_name)) =
                    horizon_client::mobs::citadel::astemir::lookup_attachable(item)
                && let Some(r) = self.gui.atlas.sprites.get(sprite_name).copied()
                && let Some(attach_model) =
                    horizon_client::mobs::citadel::astemir::attachable_model(&spec)
            {
                use horizon_client::mobs::citadel::astemir;
                let skip_dual_offhand = off_hand
                    && matches!(spec.mode, astemir::AttachableMode::DualHand { .. })
                    && drawn_main_dual_id == Some(spec.id);
                if skip_dual_offhand {
                    continue;
                }
                if !off_hand && matches!(spec.mode, astemir::AttachableMode::DualHand { .. }) {
                    drawn_main_dual_id = Some(spec.id);
                }
                let alpha32 = alpha as f32;
                let base = render::base_transform(mob, alpha32, camera);
                let (player_model, player_poses, _) =
                    render::posed_body(mob, alpha32, self.res.mob_data());
                let st = horizon_client::mobs::anim::state(mob, alpha32);
                let using_this = off_hand == mob.extra.using_off_hand && mob.extra.using_item > 0;
                let ctx = astemir::AttachableCtx {
                    item_id: item,
                    off_hand,
                    left_arm: left,
                    first_person: false,
                    age_sec: (mob.age as f32 + alpha32) / 20.0,
                    swing: st.swing,
                    swing_variant: 0,
                    using: using_this,
                    ticks_used: if using_this {
                        mob.extra.using_item as f32 + alpha32
                    } else {
                        0.0
                    },
                    use_duration: mob.extra.ints[5].max(1) as f32,
                    action_timer_sec: if mob.extra.ints[7] >= 100 {
                        ((mob.extra.ints[7] - 100) as f32 + alpha32) / 20.0
                    } else {
                        0.0
                    },
                    action_kind: astemir::AttachableActionKind::None,
                    sliding: mob.extra.ints[7] == 2,
                    sneaking: mob.extra.crouching,
                    head_pitch: st.x_rot,
                    head_yaw: st.y_rot,
                };
                let draw_arm =
                    |arm_left: bool, draw_off_arm_for_dual: bool, out: &mut Vec<Vertex>| {
                        let arm_name = if arm_left { "left_arm" } else { "right_arm" };
                        if let Some(arm_mat) =
                            render::part_matrix(&player_model, base, &player_poses, arm_name, 0.0)
                        {
                            let mut poses = horizon_client::mobs::anim::Poses::new(&attach_model);
                            astemir::pose_attachable_third_person(
                                &spec,
                                &ctx,
                                draw_off_arm_for_dual,
                                &mut poses,
                            );
                            let tp_sign = match spec.mode {
                                astemir::AttachableMode::SingleHand { mirror_left: true }
                                    if arm_left =>
                                {
                                    -1.0
                                }
                                _ => 1.0,
                            };
                            let attach_base = arm_mat
                                * glam::Mat4::from_translation(glam::Vec3::new(
                                    tp_sign * spec.tp_offset[0],
                                    spec.tp_offset[1],
                                    spec.tp_offset[2],
                                ))
                                * glam::Mat4::from_rotation_y(
                                    (tp_sign * spec.tp_rotation[1]).to_radians(),
                                )
                                * glam::Mat4::from_rotation_x(spec.tp_rotation[0].to_radians())
                                * glam::Mat4::from_rotation_z(
                                    (tp_sign * spec.tp_rotation[2]).to_radians(),
                                );
                            render::draw(
                                &attach_model,
                                attach_base,
                                &poses,
                                [r.u0, r.v0, r.u1, r.v1],
                                0xFFFF_FFFF,
                                light,
                                0,
                                out,
                            );
                            if let Some(emissive) = spec.emissive_sprite
                                && let Some(er) = self.gui.atlas.sprites.get(emissive).copied()
                            {
                                let bloom_start = out.len();
                                render::draw(
                                    &attach_model,
                                    attach_base,
                                    &poses,
                                    [er.u0, er.v0, er.u1, er.v1],
                                    0xFFFF_FFFF,
                                    render::FULL_BRIGHT,
                                    0,
                                    out,
                                );
                                // ScorchingHornAttachable: PostRenderType.MODEL_UNLIT + BloomPass.
                                let bloom_layer = (u32::from(horizon_client::mesher::BRIGHT) << 16)
                                    | if spec.bloom_pass {
                                        horizon_client::gfx::BLOOM_ENTITY
                                    } else {
                                        0
                                    };
                                for v in &mut out[bloom_start..] {
                                    v.normal = [0; 4];
                                    v.layer |= bloom_layer;
                                }
                            }
                        }
                    };
                match spec.mode {
                    astemir::AttachableMode::DualHand { .. } => {
                        draw_arm(left, left, out);
                        let off_has_other_attachable = !off_hand
                            && mob
                                .extra
                                .off_hand_id()
                                .and_then(astemir::lookup_attachable)
                                .is_some_and(|(os, _)| os.id != spec.id);
                        if !off_hand && !off_has_other_attachable {
                            draw_arm(!left, !left, out);
                        }
                    }
                    astemir::AttachableMode::SingleHand { .. } => {
                        draw_arm(left, false, out);
                    }
                }
                continue;
            }
            // PlayerItemInHandLayer.submitArmWithItem (avatars only): a spyglass
            // in use, with no swing in progress, is held to the eye (`heldOnHead`).
            let spyglass_to_eye = &**item == "minecraft:spyglass"
                && (&*mob.kind.id == "minecraft:player" || mob.species() == Species::Mannequin)
                && off_hand == mob.extra.using_off_hand
                && mob.extra.using_item > 0
                && horizon_client::mobs::anim::state(mob, alpha as f32).swing < 1.0e-5;
            let t = if spyglass_to_eye {
                render::held_to_eye_matrix(mob, alpha as f32, camera, self.res.mob_data(), left)
            } else {
                render::held_item_transform(mob, alpha as f32, camera, self.res.mob_data(), left)
            };
            let Some(t) = t else {
                continue;
            };
            let slot = if off_hand {
                horizon_client::mobs::gear::OFF
            } else {
                horizon_client::mobs::gear::MAIN
            };
            let mut stack = if local_player {
                let s = self
                    .stack_in(if off_hand {
                        super::shield::OFFHAND_SLOT
                    } else {
                        self.selected
                    })
                    .cloned();
                let Some(stack) = s else {
                    continue;
                };
                stack
            } else if mob.species() == Species::Witch
                && horizon_client::mobs::witch::holds_potion(item)
                && &**item != "minecraft:potion"
            {
                // A drinking witch's main hand holds the potion's type, drawn as a potion item.
                ItemStack::new("minecraft:potion", 1).with_potion(item)
            } else {
                // The stack the equipment packet (or the mob's own AI) left:
                // its components are what the item model reads, a loaded
                // crossbow's `charged_projectiles` included.
                let Some(stack) = render::held_item_stack(&mob.extra, off_hand) else {
                    continue;
                };
                stack
            };
            if !local_player && horizon_client::mobs::gear::enchanted(mob, slot) {
                // The gear's enchantments are not tracked, only that it has some.
                stack.enchant("minecraft:unbreaking", 1);
            }
            if &**item == "minecraft:crossbow" && mob.extra.flag2 {
                stack.data_mut().charged = vec![ItemStack::new("minecraft:arrow", 1)];
            }
            let mut owner = super::item_draw::owner_at(
                [mob.position.x, mob.position.y, mob.position.z],
                mob.body_yaw,
                &mob.kind.id,
            );
            owner.fishing_cast_with_this_item = if local_player {
                self.cast_rod().is_some() && self.main_hand_rod() != off_hand
            } else {
                let active = self.remote_hooks.iter().filter(|h| h.owner_fishing);
                fishing_cast_item(
                    mob.id,
                    active.map(|hook| hook.owner),
                    mob.extra.main_hand_id() == Some("minecraft:fishing_rod"),
                    off_hand,
                )
            };
            owner.main_arm_left = mob.main_arm_left();
            if off_hand == mob.extra.using_off_hand && mob.extra.using_item > 0 {
                owner.using_this_item = true;
                owner.use_duration = 72_000;
                owner.use_item_remaining_ticks = 72_000 - mob.extra.using_item;
                owner.crossbow_charge_duration = 25;
            }
            use horizon_assets::item_model::DisplayContext as Context;
            // PandaHoldsItemLayer, FoxHeldItemLayer, DolphinCarryingItemLayer, and Alex's Mobs
            // LayerCrowItem / LayerGrizzlyItem show the item in `GROUND` display context.
            let (context, ordinal) = match (mob.species(), left) {
                // The spyglass held to the eye is the HEAD display.
                _ if spyglass_to_eye => (Context::Head, 5),
                _ if matches!(
                    mob.kind.id.as_str(),
                    "alexsmobs:crow" | "alexsmobs:grizzly_bear" | "alexsmobs:raccoon"
                ) =>
                {
                    (Context::Ground, 7)
                }
                (Species::Panda | Species::Fox | Species::Witch | Species::Dolphin, _) => {
                    (Context::Ground, 7)
                }
                (_, true) => (Context::ThirdPersonLeftHand, 1),
                (_, false) => (Context::ThirdPersonRightHand, 2),
            };
            // `updateForLiving`: seeded by the entity id plus the context ordinal.
            let seed = mob.id as i32 + ordinal;
            let hand = if off_hand {
                horizon_client::cit::Hand::Off
            } else {
                horizon_client::cit::Hand::Main
            };
            let state = self.resolve_item_in_hand(&stack, context, Some(&owner), seed, hand);
            if lit
                && let Some(skinned) = skin.as_deref_mut()
                && self.skin_item_into(&state, t, light, skinned)
            {
                continue;
            }
            if lit {
                self.submit_item_world(&state, t, light, out);
            } else {
                self.submit_item_unlit(&state, t, light, out);
            }
        }
    }
    /// `CustomHeadLayer`: non-armour items worn in the head slot (carved
    /// pumpkins, mob skulls and player heads, or custom blocks) on players
    /// and mobs.
    pub(super) fn head_item_geometry(
        &self,
        mob: &Mob,
        camera: glam::DVec3,
        alpha: f64,
        light: u32,
        lit: bool,
        out: &mut Vec<Vertex>,
    ) {
        // The layer also draws on an invisible mob.
        let species = mob.species();
        if species == Species::SnowGolem
            || horizon_client::mobs::species::body_slot(species)
            || horizon_client::mobs::equine::is_equine(species)
            || horizon_client::mobs::raider::is_captain(mob)
        {
            return;
        }
        let local_player = self
            .player_model
            .as_ref()
            .is_some_and(|p| p.id == mob.id && p.kind.id == mob.kind.id);
        let mut stack = if local_player {
            let Some(stack) = &self.armor[0] else { return };
            stack.clone()
        } else if let Some(stack) = mob.extra.slot_stack(horizon_items::equipment::HEAD) {
            stack.clone()
        } else {
            return;
        };
        // Helmets are drawn by HumanoidArmorLayer, not CustomHeadLayer
        // (LivingEntityRenderer.extractRenderState: HumanoidArmorLayer.shouldRender).
        if horizon_client::item_sync::equippable(&stack, self.res.items())
            .is_some_and(|e| e.asset_id.is_some() && e.slot == "head")
        {
            return;
        }
        if !local_player
            && horizon_client::mobs::gear::enchanted(mob, horizon_client::mobs::gear::HEAD)
        {
            stack.enchant("minecraft:unbreaking", 1);
        }
        let Some(head) =
            render::part_transform(mob, alpha as f32, camera, self.res.mob_data(), "head")
        else {
            return;
        };
        if let Some(kind) = super::armor_stands::skull_kind(&stack.item) {
            // Only the renderers that add a `CustomHeadLayer` draw a skull:
            // the humanoid mobs, the illagers, the villagers, the copper golem
            // and the avatars.
            if !(&*mob.kind.id == "minecraft:player"
                || matches!(
                    species,
                    Species::Zombie
                        | Species::Husk
                        | Species::Drowned
                        | Species::ZombieVillager
                        | Species::Skeleton
                        | Species::Stray
                        | Species::Bogged
                        | Species::Parched
                        | Species::WitherSkeleton
                        | Species::Piglin
                        | Species::PiglinBrute
                        | Species::ZombifiedPiglin
                        | Species::Pillager
                        | Species::Vindicator
                        | Species::Evoker
                        | Species::Illusioner
                        | Species::Villager
                        | Species::WanderingTrader
                        | Species::CopperGolem
                        | Species::Mannequin
                ))
            {
                return;
            }
            // translateToHead, the renderer's `skullYOffset` (the villager's
            // `CUSTOM_HEAD_TRANSFORMS`), then the skull's SKULL_SCALE.
            let y_offset = if species == Species::Villager {
                -0.074_218_75
            } else {
                0.0
            };
            let pose = head
                * glam::Mat4::from_translation(glam::Vec3::new(0.0, y_offset, 0.0))
                * glam::Mat4::from_scale(glam::Vec3::splat(1.1875));
            let special = horizon_assets::item_model::SpecialModel {
                kind: if kind == "player" {
                    horizon_assets::item_model::SpecialKind::PlayerHead
                } else {
                    horizon_assets::item_model::SpecialKind::Head {
                        kind: kind.to_owned(),
                        texture: None,
                        animation: worn_head_animation(
                            mob,
                            // The local player's synthetic mob carries no `mount`.
                            mob.extra
                                .mount
                                .or(if local_player { self.riding } else { None }),
                            &self.mobs,
                            alpha as f32,
                        ),
                    }
                },
            };
            let mut sink = horizon_client::item_render::WorldSink {
                out,
                light,
                lights: if lit {
                    Some(horizon_client::block_entity_render::diffuse_lights(
                        self.nether_lighting(),
                    ))
                } else {
                    None
                },
                glint: self.glint(),
                tier: 0,
            };
            let profile = stack
                .extra
                .as_deref()
                .and_then(|d| d.other.iter().find(|(k, _)| k == "minecraft:profile"))
                .map(|(_, t)| horizon_client::scoreboard::tag_to_json(t))
                .unwrap_or(serde_json::Value::Null);
            let has_foil = stack.data().is_some_and(|d| !d.enchantments.is_empty());
            self.pack.item_renderer.submit_special(
                &special,
                &profile,
                has_foil,
                pose,
                &self.gui.atlas.sprites,
                &self.item_host(),
                &mut sink,
            );
            return;
        }
        use horizon_assets::item_model::DisplayContext;
        let pose = head
            * glam::Mat4::from_translation(glam::Vec3::new(0.0, -0.25, 0.0))
            * glam::Mat4::from_rotation_y(std::f32::consts::PI)
            * glam::Mat4::from_scale(glam::Vec3::new(0.625, -0.625, -0.625));
        let owner = super::item_draw::owner_at(
            [mob.position.x, mob.position.y, mob.position.z],
            mob.body_yaw,
            &mob.kind.id,
        );
        let seed = mob.id as i32 + 5;
        let state = self.resolve_item(&stack, DisplayContext::Head, Some(&owner), seed);
        if lit {
            self.submit_item_world(&state, pose, light, out);
        } else {
            self.submit_item_unlit(&state, pose, light, out);
        }
    }
}

/// `LivingEntityRenderer.extractRenderState`'s `wornHeadAnimationPos`: the
/// walk position of the living mob `mount` carries the wearer on (a boat or
/// minecart is no mob, so it is not found), else the wearer's own.
fn worn_head_animation(wearer: &Mob, mount: Option<u32>, mobs: &[Mob], alpha: f32) -> f32 {
    mount
        .and_then(|id| mobs.iter().find(|m| m.id == id))
        .map_or_else(
            || horizon_client::mobs::anim::state(wearer, alpha).pos,
            |v| horizon_client::mobs::anim::walk_position(v, alpha),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{Mat4, Vec3};

    /// A mob of the prepared resources' type `kind` (None without them).
    fn mob(id: u32, kind: &str) -> Option<horizon_client::mobs::Mob> {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../.local/horizon-client")
            .join(horizon_core::VANILLA_VERSION);
        let types = horizon_client::mobs::MobTypes::load(&root).ok()?;
        let t = std::sync::Arc::new(types.types.get(kind)?.clone());
        Some(horizon_client::mobs::Mob::new(
            id,
            t,
            horizon_core::geometry::Vec3::new(0.0, 0.0, 0.0),
            0.0,
        ))
    }

    #[test]
    fn remote_fishing_rod_cast_follows_owner_and_holding_hand() {
        let owners = [7, 12];
        assert!(fishing_cast_item(7, owners.into_iter(), true, false));
        assert!(!fishing_cast_item(7, owners.into_iter(), true, true));
        assert!(fishing_cast_item(12, owners.into_iter(), false, true));
        assert!(!fishing_cast_item(12, owners.into_iter(), false, false));
        assert!(!fishing_cast_item(8, owners.into_iter(), true, false));
        assert!(!fishing_cast_item(7, [].into_iter(), true, false));
    }

    #[test]
    fn a_worn_head_follows_the_living_vehicle() {
        let (Some(mut wearer), Some(mut horse)) =
            (mob(1, "minecraft:zombie"), mob(2, "minecraft:horse"))
        else {
            return;
        };
        wearer.limb_position = 1.0;
        wearer.limb_speed = 0.5;
        horse.limb_position = 4.0;
        horse.limb_speed = 1.0;
        let mobs = [horse];
        // Walking on its own: its own position (1 - 0.5 * 0.5).
        assert_eq!(worn_head_animation(&wearer, None, &mobs, 0.5), 0.75);
        // A mount that is no mob (boat, minecart) or unknown: still its own.
        assert_eq!(worn_head_animation(&wearer, Some(99), &mobs, 0.5), 0.75);
        // Riding the horse (a passenger's own position is 0): the horse's.
        wearer.extra.passenger = true;
        assert_eq!(worn_head_animation(&wearer, None, &mobs, 0.5), 0.0);
        assert_eq!(worn_head_animation(&wearer, Some(2), &mobs, 0.5), 3.5);
        // Dead wearer, living vehicle: the vehicle's.
        wearer.health = 0.0;
        assert_eq!(worn_head_animation(&wearer, Some(2), &mobs, 0.5), 3.5);
    }

    /// One plane of a cross model, turned 45 degrees about Y, as its two baked faces. Face
    /// `a` is wound towards (1, 0, 1), face `b` the other way, but their baked `facing` is the
    /// nearest axis: south and north. The eye (the origin) looks at the plane from a side
    /// that is on `a`'s front yet north of the plane, or the mirror of that, so a cull by
    /// `facing` keeps the face a culling pipeline drops.
    #[test]
    fn cross_planes_keep_the_face_wound_towards_the_eye() {
        let vertex = |pos: Vec3, normal: [i8; 4]| Vertex {
            pos: pos.to_array(),
            uv: [0.0; 2],
            layer: 0,
            color: u32::MAX,
            light: 0,
            normal,
            glint_uv: [0.0; 2],
        };
        let along = Vec3::new(1.0, 0.0, -1.0);
        for (to_eye, a_seen) in [
            (Vec3::new(2.0, 0.0, -1.0), true),
            (Vec3::new(-2.0, 0.0, 1.0), false),
        ] {
            let corner = -to_eye - (along + Vec3::Y) * 0.5;
            let a = [
                corner,
                corner + along,
                corner + along + Vec3::Y,
                corner + Vec3::Y,
            ];
            let b = [
                corner,
                corner + Vec3::Y,
                corner + along + Vec3::Y,
                corner + along,
            ];
            let mut out: Vec<Vertex> = a.iter().map(|p| vertex(*p, [0, 0, 127, 127])).collect();
            out.extend(b.iter().map(|p| vertex(*p, [0, 0, -127, 127])));
            cull_back_quads(&mut out, 0);
            let kept: Vec<[f32; 3]> = out.iter().map(|v| v.pos).collect();
            let expected = if a_seen { a } else { b };
            assert_eq!(
                kept,
                expected.map(|p| p.to_array()),
                "eye on the {to_eye} side"
            );
        }
    }

    #[test]
    fn carried_block_vertices_match_vanilla_block_coordinates() {
        // Captured from 26.3 CarriedBlockLayer.submit with an identity PoseStack:
        // origin, three unit axes, opposite corner, and the block's center.
        let samples = [
            (Vec3::ZERO, Vec3::new(0.3535534, 0.8636924, -0.68587124)),
            (Vec3::X, Vec3::new(0.0, 0.9846148, -1.0181028)),
            (Vec3::Y, Vec3::new(0.3535534, 0.3938461, -0.8568813)),
            (Vec3::Z, Vec3::new(0.0, 0.74277, -0.35363975)),
            (Vec3::ONE, Vec3::new(-0.3535534, 0.3938461, -0.85688126)),
            (Vec3::splat(0.5), Vec3::new(0.0, 0.6287693, -0.77137625)),
        ];
        let bases = [
            Mat4::IDENTITY,
            Mat4::from_translation(Vec3::new(3.0, 2.0, -7.0))
                * Mat4::from_rotation_y(1.2)
                * Mat4::from_scale(Vec3::new(-1.0, -1.0, 1.0)),
        ];
        for base in bases {
            let block = carried_block_matrix(base);
            for (point, expected) in samples {
                let actual = block.transform_point3(point);
                let expected = base.transform_point3(expected);
                assert!(
                    actual.abs_diff_eq(expected, 1e-6),
                    "{actual:?} != {expected:?}"
                );
            }
        }
        // `antenna_block_matrix` with an identity head, from the 26.3 expressions:
        // `UNIT_CUBE_BOTTOM_CENTER_TO_ANTENNA_CENTER` (`translate(-0.5, 0, -0.5)`
        // then `rotateAround(Z 180, 0.5, 0.5, 0.5)`) sends (x, y, z) to
        // (0.5 - x, 1 - y, z - 0.5), the antenna drops it 1.75, and
        // `createFlowerBedModel`'s quarter block lands on (-0.25, 0, 0.25) because
        // the Z-180 turn flips it.
        let antenna = [
            (Vec3::ZERO, Vec3::new(0.5, -0.75, -0.5)),
            (Vec3::X, Vec3::new(-0.5, -0.75, -0.5)),
            (Vec3::Y, Vec3::new(0.5, -1.75, -0.5)),
            (Vec3::Z, Vec3::new(0.5, -0.75, 0.5)),
            (Vec3::ONE, Vec3::new(-0.5, -1.75, 0.5)),
            (Vec3::splat(0.5), Vec3::new(0.0, -1.25, 0.0)),
        ];
        for (shifted, shift) in [(false, Vec3::ZERO), (true, Vec3::new(-0.25, 0.0, 0.25))] {
            for base in bases {
                let m = antenna_block_matrix(base, shifted);
                for (point, expected) in antenna {
                    let actual = m.transform_point3(point);
                    let expected = base.transform_point3(expected + shift);
                    assert!(
                        actual.abs_diff_eq(expected, 1e-6),
                        "{actual:?} != {expected:?}"
                    );
                }
            }
        }
    }
}
