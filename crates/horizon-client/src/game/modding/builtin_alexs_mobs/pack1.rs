//! Alex's Mobs Pack 1 + cross-linked pack features:
//! - Rattlesnake (`BreedGoal`), Fly (`BreedGoal`), Raccoon, Bald Eagle, Jerboa (`BreedGoal`), Cockroach (`BreedGoal`), Blue Jay (`BreedGoal`), Blobfish, Crimson Mosquito (`AvoidEntityGoal`), Crow (`BreedGoal`), Grizzly Bear (`PanicGoal`)
//! - Effects: `alexsmobs:frontier_cap` sneak boost, `alexsmobs:fleet_footed`, `alexsmobs:oiled`
//! - Items: `maraca`, `cockroach_ootheca`, `blood_sprayer`, `blobfish_bucket`, carpets, `falconry_hood`/`glove`

use super::falconry::player_glove_hand;
use super::LivePlayerInfo;
use crate::game::{Dim, Game, Hit, Mapping};
use horizon_client::blocks::Fluid;
use horizon_client::items::ItemStack;
use horizon_client::mobs::citadel::AnimProgress;
use horizon_client::mobs::{Mob, Who};
use horizon_client::particles::ParticleType;
use horizon_client::projectiles::{Projectile, ProjectileKind};
use horizon_client::text::Text;
use horizon_core::geometry::Vec3;
use horizon_core::position::BlockPos;
use horizon_core::random::RandomSource;
use std::collections::HashSet;

pub(super) const WOOL_CARPET_ITEMS: [&str; 16] = [
    "minecraft:white_carpet",
    "minecraft:orange_carpet",
    "minecraft:magenta_carpet",
    "minecraft:light_blue_carpet",
    "minecraft:yellow_carpet",
    "minecraft:lime_carpet",
    "minecraft:pink_carpet",
    "minecraft:gray_carpet",
    "minecraft:light_gray_carpet",
    "minecraft:cyan_carpet",
    "minecraft:purple_carpet",
    "minecraft:blue_carpet",
    "minecraft:brown_carpet",
    "minecraft:green_carpet",
    "minecraft:red_carpet",
    "minecraft:black_carpet",
];

fn carpet_color_from_item(item: &str) -> Option<u8> {
    WOOL_CARPET_ITEMS
        .iter()
        .position(|c| *c == item)
        .map(|i| (i + 1) as u8)
}

pub(crate) fn is_seed_item(item: &str) -> bool {
    matches!(
        item,
        "minecraft:wheat_seeds"
            | "minecraft:pumpkin_seeds"
            | "minecraft:melon_seeds"
            | "minecraft:beetroot_seeds"
            | "minecraft:torchflower_seeds"
            | "minecraft:pitcher_pod"
    )
}

pub(crate) fn is_insect_item(item: &str) -> bool {
    matches!(
        item,
        "alexsmobs:maggot" | "alexsmobs:mosquito_larva" | "alexsmobs:leafcutter_ant_pupa"
    )
}

pub(crate) fn is_snake_meat(item: &str) -> bool {
    matches!(
        item,
        "minecraft:beef"
            | "minecraft:cooked_beef"
            | "minecraft:porkchop"
            | "minecraft:cooked_porkchop"
            | "minecraft:chicken"
            | "minecraft:cooked_chicken"
            | "minecraft:mutton"
            | "minecraft:cooked_mutton"
            | "minecraft:rabbit"
            | "minecraft:cooked_rabbit"
    )
}

pub(crate) fn is_fish_item(item: &str) -> bool {
    matches!(
        item,
        "minecraft:cod"
            | "minecraft:salmon"
            | "minecraft:tropical_fish"
            | "minecraft:pufferfish"
            | "minecraft:cooked_cod"
            | "minecraft:cooked_salmon"
    )
}

pub(crate) fn is_raccoon_tameable(item: &str) -> bool {
    matches!(
        item,
        "minecraft:egg" | "minecraft:blue_egg" | "minecraft:brown_egg" | "minecraft:turtle_egg"
    )
}

pub(crate) fn is_raccoon_food(stack: &ItemStack, items: &horizon_client::items::Items) -> bool {
    is_raccoon_tameable(&stack.item)
        || matches!(
            &*stack.item,
            "minecraft:sugar" | "minecraft:glow_berries" | "minecraft:sweet_berries"
        )
        || items.get(&stack.item).is_some_and(|d| d.food.is_some())
        || horizon_client::item_sync::food(stack, None).is_some()
}

pub(crate) fn pack1_dictionary_entry(entity_id: Option<&str>) -> Option<&'static str> {
    Some(match entity_id {
        Some("alexsmobs:rattlesnake") => "rattlesnake",
        Some("alexsmobs:fly") => "fly",
        Some("alexsmobs:raccoon") => "raccoon",
        Some("alexsmobs:bald_eagle") => "bald_eagle",
        Some("alexsmobs:jerboa") => "jerboa",
        Some("alexsmobs:cockroach") => "cockroach",
        Some("alexsmobs:blue_jay") => "blue_jay",
        Some("alexsmobs:blobfish") => "blobfish",
        Some("alexsmobs:crimson_mosquito") => "crimson_mosquito",
        _ => return None,
    })
}

pub(crate) fn pack1_spawn_egg_entity(item: &str) -> Option<&'static str> {
    Some(match item {
        "alexsmobs:spawn_egg_rattlesnake" => "alexsmobs:rattlesnake",
        "alexsmobs:spawn_egg_fly" => "alexsmobs:fly",
        "alexsmobs:spawn_egg_raccoon" => "alexsmobs:raccoon",
        "alexsmobs:spawn_egg_bald_eagle" => "alexsmobs:bald_eagle",
        "alexsmobs:spawn_egg_jerboa" => "alexsmobs:jerboa",
        "alexsmobs:spawn_egg_cockroach" => "alexsmobs:cockroach",
        "alexsmobs:spawn_egg_blue_jay" => "alexsmobs:blue_jay",
        "alexsmobs:spawn_egg_blobfish" => "alexsmobs:blobfish",
        "alexsmobs:spawn_egg_crimson_mosquito" => "alexsmobs:crimson_mosquito",
        _ => return None,
    })
}

pub(crate) fn pack1_ambient_sound(entity_id: &str) -> &'static str {
    match entity_id {
        "alexsmobs:rattlesnake" => "alexsmobs:rattlesnake_loop",
        "alexsmobs:fly" => "alexsmobs:fly_idle",
        "alexsmobs:raccoon" => "alexsmobs:raccoon_idle",
        "alexsmobs:bald_eagle" => "alexsmobs:bald_eagle_idle",
        "alexsmobs:jerboa" => "alexsmobs:jerboa_idle",
        "alexsmobs:cockroach" => "alexsmobs:cockroach_hurt",
        "alexsmobs:blue_jay" => "alexsmobs:blue_jay_idle",
        "alexsmobs:blobfish" => "minecraft:entity.cod.flop",
        _ => "alexsmobs:mosquito_loop",
    }
}

impl Game<'_> {
    /// Initializes Pack 1 spawn defaults (`Blobfish` random scale, `BlueJay` 1/30 shiny, timers).
    pub(super) fn init_pack1_mob_spawn(&mut self, entity_id: &str, m: &mut Mob) {
        match entity_id {
            "alexsmobs:blobfish" => {
                let scale = 0.75 + 0.5 * self.world.random.next_float();
                m.extra.ints[0] = (scale * 1000.0) as i32;
                let dep = !m.fluids.in_water && !m.extra.flag2;
                m.extra.flag = dep;
            }
            "alexsmobs:blue_jay" => {
                if self.world.random.next_int_bound(30).unwrap_or(1) == 0 {
                    m.extra.variant = 1; // Shiny Blue Jay (1/30)
                }
            }
            "alexsmobs:bald_eagle" => {
                m.extra.ints[5] = 24000 + self.world.random.next_int_bound(24000).unwrap_or(12000);
            }
            "alexsmobs:cockroach" => {
                m.extra.ints[5] = 24000 + self.world.random.next_int_bound(24000).unwrap_or(12000);
            }
            "alexsmobs:crimson_mosquito" => {
                m.extra.ints[2] = 1000;
            }
            _ => {}
        }
    }

    /// Handles Pack 1 item right-click actions: `maraca`, `cockroach_ootheca`, `blood_sprayer`, `blobfish_bucket`.
    pub(super) fn try_use_pack1_item(
        &mut self,
        block_hit: Option<&Hit>,
        stack: &ItemStack,
    ) -> crate::Result<bool> {
        match &*stack.item {
            "alexsmobs:maraca" => {
                if self.cooldowns.is_on_cooldown("alexsmobs:maraca") {
                    return Ok(true);
                }
                if let Some(p) = self.player.as_ref() {
                    let at = [p.position.x, p.position.y + 1.2, p.position.z];
                    let pitch = self.world.random.next_float() * 0.4 + 0.8;
                    self.emit_sound("alexsmobs:maraca", at, 0.5, pitch);
                }
                self.add_cooldown(std::sync::Arc::from("alexsmobs:maraca"), 3);
                self.swing_arm();
                self.award_stat("used", "alexsmobs:maraca", 1);
                Ok(true)
            }
            "alexsmobs:cockroach_ootheca" => {
                let Some(eye) = self.eye_position() else {
                    return Ok(false);
                };
                let Some(p) = self.player.as_ref() else {
                    return Ok(false);
                };
                if let Some(thrown) =
                    horizon_client::projectiles::thrown_type("alexsmobs:cockroach_ootheca")
                {
                    let on_ground = p.ground.on_ground;
                    let velocity = self.known_player_movement();
                    let start = Vec3::new(eye[0], eye[1] - 0.1, eye[2]);
                    let mut proj =
                        Projectile::new(ProjectileKind::Thrown(thrown), start, Some(Who::Player));
                    proj.item = Some(ItemStack::new("alexsmobs:cockroach_ootheca", 1));
                    proj.shoot_from_rotation(
                        self.pitch,
                        self.yaw,
                        0.0,
                        1.5,
                        1.0,
                        velocity,
                        on_ground,
                    );
                    self.spawn_projectile(proj, stack);
                    let pitch = 0.4 / (self.world.random.next_float() * 0.4 + 0.8);
                    self.emit_sound("minecraft:entity.snowball.throw", eye, 0.5, pitch);
                    self.consume_held();
                    self.swing_arm();
                    self.award_stat("used", "alexsmobs:cockroach_ootheca", 1);
                    return Ok(true);
                }
                Ok(false)
            }
            "alexsmobs:blood_sprayer" => {
                if stack.damage >= 99 {
                    // Auto-reload from a `alexsmobs:blood_sac` in player inventory
                    if let Some(slot) = self.inventory_find("alexsmobs:blood_sac") {
                        self.inventory_consume_slot(slot, 1);
                        if let Some(held) = self.held_mut().as_mut() {
                            held.damage = 0;
                        }
                        if let Some(p) = self.player.as_ref() {
                            self.emit_sound(
                                "minecraft:item.bottle.fill",
                                [p.position.x, p.position.y + 1.0, p.position.z],
                                0.8,
                                1.2,
                            );
                        }
                        self.swing_arm();
                    }
                    return Ok(true);
                }
                self.start_using_item();
                Ok(true)
            }
            "alexsmobs:blobfish_bucket" => {
                let Some(hit) = block_hit else {
                    return Ok(false);
                };
                let place = hit.beside();
                if self.world.shape.contains_y(place[1]) {
                    let bstate = self.world.block(place[0], place[1], place[2]);
                    if self.res.facts().is_air(bstate)
                        && let Some(water) =
                            self.pack.assets.registry.default_state("minecraft:water")
                        {
                            let _ = self.level_set(place, water);
                        }
                    let pos = Vec3::new(
                        f64::from(place[0]) + 0.5,
                        f64::from(place[1]) + 0.2,
                        f64::from(place[2]) + 0.5,
                    );
                    let _ = self.spawn_alexs_mob_at("alexsmobs:blobfish", pos, false);
                    self.emit_sound(
                        "minecraft:item.bucket.empty_fish",
                        [pos.x, pos.y, pos.z],
                        1.0,
                        1.0,
                    );
                    if !self.creative
                        && let Some(held) = self.held_mut().as_mut() {
                            *held = ItemStack::new("minecraft:bucket", 1);
                        }
                    self.swing_arm();
                    return Ok(true);
                }
                Ok(false)
            }
            _ => Ok(false),
        }
    }

    pub(super) fn inventory_find(&self, item: &str) -> Option<usize> {
        self.inventory
            .iter()
            .position(|s| s.as_ref().is_some_and(|st| &*st.item == item && st.count > 0))
    }

    pub(super) fn inventory_consume_slot(&mut self, slot: usize, amount: u32) {
        if let Some(Some(st)) = self.inventory.get_mut(slot) {
            if st.count > amount {
                st.count -= amount;
            } else {
                self.inventory[slot] = None;
            }
        }
    }

    /// Fires Blood Sprayer `mosquito_spit` every 2 ticks while held down (`item_on_use_tick`).
    pub(crate) fn tick_blood_sprayer_use(&mut self, stack: &ItemStack, ticks_remaining: u32) -> bool {
        if &*stack.item != "alexsmobs:blood_sprayer" {
            return false;
        }
        if stack.damage >= 99 {
            self.using = None;
            return true;
        }
        let elapsed = 72_000_i32.saturating_sub(ticks_remaining as i32);
        if elapsed > 0 && elapsed % 2 == 0 {
            if let (Some(eye), Some(p)) = (self.eye_position(), self.player.as_ref()) {
                let on_ground = p.ground.on_ground;
                let velocity = self.known_player_movement();
                if let Some(spit) = horizon_client::projectiles::thrown_type("alexsmobs:mosquito_spit")
                {
                    let side_angle = (self.yaw + 60.0).to_radians() as f64;
                    let start = Vec3::new(
                        eye[0] - 0.35 * side_angle.sin(),
                        eye[1] - 0.15,
                        eye[2] + 0.35 * side_angle.cos(),
                    );
                    let mut proj =
                        Projectile::new(ProjectileKind::Thrown(spit), start, Some(Who::Player));
                    proj.item = Some(ItemStack::new("alexsmobs:blood_sac", 1));
                    proj.shoot_from_rotation(
                        self.pitch,
                        self.yaw,
                        0.0,
                        1.4,
                        2.5,
                        velocity,
                        on_ground,
                    );
                    self.spawn_projectile(proj, stack);
                    let pitch = 1.2 + (self.world.random.next_float() - self.world.random.next_float()) * 0.2;
                    self.emit_sound("minecraft:block.lava.pop", eye, 1.0, pitch);
                }
            }
            if !self.creative
                && let Some(held) = self.held_mut().as_mut() {
                    held.damage = (held.damage + 1).min(99);
                    if held.damage >= 99 {
                        self.using = None;
                    }
                }
        }
        true
    }

    /// Ticks Pack 1 player effects & gear modifiers (`frontier_cap`, `fleet_footed`, `oiled`).
    pub(super) fn tick_pack1_effects(&mut self) {
        let sneaking = self.keys.held(Mapping::Sneak);

        // 1. Frontier Cap stealth sneak boost (+0.1 movement speed when sneaking & worn in head slot)
        let cap_boost = sneaking
            && self.armor[0]
                .as_ref()
                .is_some_and(|s| &*s.item == "alexsmobs:frontier_cap");
        if cap_boost != self.alexs_mobs.frontier_cap_speed_active {
            if let Some(p) = self.player.as_mut() {
                let _ = p.set_modifier(
                    "minecraft:movement_speed",
                    "alexsmobs:frontier_cap_sneak",
                    0.1,
                    "add_value",
                    cap_boost,
                );
            }
            self.alexs_mobs.frontier_cap_speed_active = cap_boost;
        }

        // 2. Fleet-Footed (+0.2 speed while sprinting and jumping / within 5t coyote grace)
        let has_fleet = self.potions.effects.get("alexsmobs:fleet_footed").is_some();
        let fleet_boost = if has_fleet {
            if let Some(p) = self.player.as_ref() {
                if !p.ground.on_ground {
                    self.alexs_mobs.fleet_footed_coyote = 5;
                } else if self.alexs_mobs.fleet_footed_coyote > 0 {
                    self.alexs_mobs.fleet_footed_coyote -= 1;
                }
                p.sprinting && (!p.ground.on_ground || self.alexs_mobs.fleet_footed_coyote > 0)
            } else {
                false
            }
        } else {
            self.alexs_mobs.fleet_footed_coyote = 0;
            false
        };
        if fleet_boost != self.alexs_mobs.fleet_footed_speed_active {
            if let Some(p) = self.player.as_mut() {
                let _ = p.set_modifier(
                    "minecraft:movement_speed",
                    "alexsmobs:fleet_footed",
                    0.2,
                    "add_value",
                    fleet_boost,
                );
            }
            self.alexs_mobs.fleet_footed_speed_active = fleet_boost;
        }

        // 3. Oiled (`EffectOiled`: water/rain buoyancy lift +0.1 unless sneaking, fall_distance reset)
        if self.potions.effects.get("alexsmobs:oiled").is_some()
            && let Some(pos) = self.player.as_ref().map(|p| p.position)
        {
            let bp = BlockPos::new(pos.x.floor() as i32, pos.y.floor() as i32, pos.z.floor() as i32);
            let raining = self.world.weather.rain_level.1 > 0.2
                && (self.world.light(bp.x, bp.y + 1, bp.z) >> 4 == 15);
            if let Some(p) = self.player.as_mut()
                && (p.fluids.was_touching_water || raining) {
                    p.fall_distance = 0.0;
                    if !sneaking {
                        p.velocity.y += 0.1;
                    } else if !p.ground.on_ground {
                        p.velocity.y *= 0.9;
                    }
                }
        }
    }

    /// Handles right-click mob interactions for all 9 Pack 1 creatures.
    pub(super) fn try_interact_pack1_mob(
        &mut self,
        idx: usize,
        kind_id: &str,
        held_item: &str,
        at: [f64; 3],
    ) -> crate::Result<bool> {
        let sneaking = self.keys.held(Mapping::Sneak);
        let mob_id = self.mobs[idx].id;

        match kind_id {
            "alexsmobs:rattlesnake" => {
                if is_snake_meat(held_item)
                    && !self.mobs[idx].is_baby()
                    && self.mobs[idx].extra.in_love <= 0
                    && self.mobs[idx].extra.age == 0
                {
                    self.mobs[idx].extra.in_love = 600;
                    self.consume_held();
                    self.spawn_mob_particles(ParticleType::Heart, at, 0.35, 7);
                    self.emit_sound("alexsmobs:rattlesnake_loop", at, 0.8, 1.2);
                    self.swing_arm();
                }
                Ok(true)
            }
            "alexsmobs:fly" => {
                // Exact 1:1 `EntityFly`: `minecraft:sugar` (`FLY_FOODSTUFFS`) heals +2 & persists;
                // `minecraft:rotten_flesh` (`FLY_BREEDABLES`) breeds (`isFood`).
                if held_item == "minecraft:sugar" {
                    self.mobs[idx].health =
                        (self.mobs[idx].health + 2.0).min(self.mobs[idx].kind.max_health);
                    self.mobs[idx].persistent = true;
                    self.consume_held();
                    self.spawn_mob_particles(ParticleType::Heart, at, 0.25, 3);
                    self.swing_arm();
                } else if held_item == "minecraft:rotten_flesh"
                    && !self.mobs[idx].is_baby()
                    && self.mobs[idx].extra.in_love <= 0
                    && self.mobs[idx].extra.age == 0
                {
                    self.mobs[idx].extra.in_love = 600;
                    self.mobs[idx].persistent = true;
                    self.consume_held();
                    self.spawn_mob_particles(ParticleType::Heart, at, 0.3, 6);
                    self.swing_arm();
                }
                Ok(true)
            }
            "alexsmobs:raccoon" => {
                // 0. `RACCOON_TEAMING_FOODS` (`minecraft:glow_berries`): bond nearby Blue Jay with this Raccoon.
                if held_item == "minecraft:glow_berries" {
                    let rpos = self.mobs[idx].position;
                    let mut bonded = false;
                    for j in 0..self.mobs.len() {
                        if self.mobs[j].kind.id == "alexsmobs:blue_jay"
                            && self.mobs[j].alive()
                            && self.mobs[j].extra.ints[0] > 0
                            && self.mobs[j].position.distance_squared(rpos) <= 400.0
                        {
                            self.mobs[j].extra.ints[4] = mob_id as i32;
                            bonded = true;
                        }
                    }
                    if bonded {
                        self.consume_held();
                        self.spawn_mob_particles(ParticleType::Heart, at, 0.35, 6);
                        self.emit_sound("alexsmobs:raccoon_idle", at, 0.9, 1.15);
                        self.swing_arm();
                        return Ok(true);
                    }
                }
                // 1. Shears remove dyed carpet bandana
                if held_item == "minecraft:shears" && self.mobs[idx].extra.variant > 0 {
                    let prev_c = usize::from(self.mobs[idx].extra.variant - 1).min(15);
                    self.mobs[idx].extra.variant = 0;
                    if !self.creative {
                        self.damage_held(1);
                    }
                    self.spawn_item(
                        ItemStack::new(WOOL_CARPET_ITEMS[prev_c], 1),
                        at,
                        [0.0, 0.2, 0.0],
                        10,
                    );
                    self.emit_sound("minecraft:entity.sheep.shear", at, 1.0, 1.0);
                    self.swing_arm();
                    return Ok(true);
                }
                // 2. Equip 16-color carpet bandana (`SoundEvents.LLAMA_SWAG`)
                if let Some(c) = carpet_color_from_item(held_item)
                    && self.mobs[idx].extra.tame
                {
                    if self.mobs[idx].extra.variant > 0 {
                        let prev_c = usize::from(self.mobs[idx].extra.variant - 1).min(15);
                        self.spawn_item(
                            ItemStack::new(WOOL_CARPET_ITEMS[prev_c], 1),
                            at,
                            [0.0, 0.2, 0.0],
                            10,
                        );
                    }
                    self.mobs[idx].extra.variant = c;
                    self.consume_held();
                    self.emit_sound("minecraft:entity.llama.swag", at, 1.0, 1.0);
                    self.swing_arm();
                    return Ok(true);
                }
                // 3. Exact `EntityRaccoon`: `minecraft:bread` (`RACCOON_BREEDABLES`) breeds;
                //    other `isRaccoonFood` heals `5.0` (`this.heal(5)`).
                if held_item == "minecraft:bread"
                    && !self.mobs[idx].is_baby()
                    && self.mobs[idx].extra.in_love <= 0
                    && self.mobs[idx].extra.age == 0
                {
                    self.mobs[idx].extra.in_love = 600;
                    self.consume_held();
                    self.spawn_mob_particles(ParticleType::Heart, at, 0.4, 7);
                    self.swing_arm();
                    return Ok(true);
                }
                let stack_opt = self.held().cloned();
                let is_food = stack_opt
                    .as_ref()
                    .is_some_and(|s| is_raccoon_food(s, self.items()));
                if is_food
                    && held_item != "minecraft:bread"
                    && self.mobs[idx].extra.tame
                    && self.mobs[idx].health < self.mobs[idx].kind.max_health
                {
                    self.mobs[idx].health =
                        (self.mobs[idx].health + 5.0).min(self.mobs[idx].kind.max_health);
                    self.consume_held();
                    self.spawn_mob_particles(ParticleType::Heart, at, 0.35, 5);
                    self.emit_sound("alexsmobs:raccoon_idle", at, 0.85, 1.15);
                    self.swing_arm();
                    return Ok(true);
                }
                // 4. Take held item from tamed raccoon or cycle Follow / Sit / Wander command
                if self.mobs[idx].extra.tame {
                    if !sneaking
                        && let Some(item) = self.mobs[idx]
                            .extra
                            .slot_stack(horizon_items::equipment::MAINHAND)
                            .cloned()
                    {
                        self.mobs[idx]
                            .extra
                            .set_slot_stack(horizon_items::equipment::MAINHAND, None);
                        self.give_or_drop(item);
                        self.emit_sound("minecraft:entity.item.pickup", at, 0.6, 1.3);
                        self.swing_arm();
                        return Ok(true);
                    }
                    let cmd = (self.mobs[idx].extra.counter + 1).rem_euclid(3);
                    self.mobs[idx].extra.counter = cmd;
                    let sit = cmd == 2;
                    self.mobs[idx].extra.ints[4] = i32::from(sit);
                    self.mobs[idx].extra.sitting = sit;
                    self.mobs[idx].extra.sitting_pose = sit;
                    let name = self.mobs[idx]
                        .custom_name
                        .clone()
                        .unwrap_or_else(|| horizon_client::lang::get("entity.alexsmobs.raccoon"));
                    let msg = horizon_client::lang::tr(
                        &format!("entity.alexsmobs.all.command_{cmd}"),
                        &[&name],
                    );
                    self.send_overlay_message(Text::literal(msg));
                    self.swing_arm();
                    return Ok(true);
                }
                Ok(true)
            }
            "alexsmobs:bald_eagle" => {
                // 1. Taming with Fish Oil (`alexsmobs:fish_oil`, 50% chance, returns `glass_bottle` in survival)
                if held_item == "alexsmobs:fish_oil" && !self.mobs[idx].extra.tame {
                    self.consume_held();
                    if !self.creative {
                        self.give_or_drop(ItemStack::new("minecraft:glass_bottle", 1));
                    }
                    if self.world.random.next_int_bound(2).unwrap_or(1) == 0 {
                        self.mobs[idx].extra.tame = true;
                        self.mobs[idx].extra.owner = Some(self.acting_owner_uuid());
                        self.mobs[idx].extra.counter = 1;
                        self.mobs[idx].extra.sitting = false;
                        self.mobs[idx].extra.sitting_pose = false;
                        self.mobs[idx].ai.target = None;
                        self.spawn_mob_particles(ParticleType::Heart, at, 0.4, 7);
                    } else {
                        self.spawn_mob_particles(ParticleType::Smoke, at, 0.35, 5);
                    }
                    self.emit_sound("alexsmobs:bald_eagle_idle", at, 0.9, 1.1);
                    self.swing_arm();
                    return Ok(true);
                }
                // 2. Healing with Fish (`#minecraft:fishes`)
                if is_fish_item(held_item) && self.mobs[idx].health < self.mobs[idx].kind.max_health
                {
                    self.mobs[idx].health =
                        (self.mobs[idx].health + 10.0).min(self.mobs[idx].kind.max_health);
                    self.consume_held();
                    self.spawn_mob_particles(ParticleType::Heart, at, 0.35, 5);
                    self.emit_sound("alexsmobs:bald_eagle_idle", at, 0.8, 1.2);
                    self.swing_arm();
                    return Ok(true);
                }
                // 3. Breeding with Rotten Flesh
                if self.mobs[idx].extra.tame
                    && held_item == "minecraft:rotten_flesh"
                    && !self.mobs[idx].is_baby()
                    && self.mobs[idx].extra.in_love <= 0
                    && self.mobs[idx].extra.age == 0
                {
                    self.mobs[idx].extra.in_love = 600;
                    self.consume_held();
                    self.spawn_mob_particles(ParticleType::Heart, at, 0.4, 7);
                    self.swing_arm();
                    return Ok(true);
                }
                // 4. Equip Falconry Hood (`hasCap = flag2`) or remove with Shears
                if self.mobs[idx].extra.tame
                    && held_item == "alexsmobs:falconry_hood"
                    && !self.mobs[idx].extra.flag2
                {
                    self.mobs[idx].extra.flag2 = true;
                    self.consume_held();
                    self.emit_sound("minecraft:item.armor.equip_leather", at, 0.9, 1.1);
                    self.swing_arm();
                    return Ok(true);
                }
                if self.mobs[idx].extra.tame
                    && held_item == "minecraft:shears"
                    && self.mobs[idx].extra.flag2
                {
                    self.mobs[idx].extra.flag2 = false;
                    if !self.creative {
                        self.damage_held(1);
                    }
                    self.spawn_item(
                        ItemStack::new("alexsmobs:falconry_hood", 1),
                        at,
                        [0.0, 0.2, 0.0],
                        10,
                    );
                    self.emit_sound("minecraft:entity.sheep.shear", at, 0.9, 1.1);
                    self.swing_arm();
                    return Ok(true);
                }
                // 5. Falconry Glove perch on player arm (main or offhand) when not sneaking
                let glove = player_glove_hand(self.held(), self.offhand.as_ref());
                if self.mobs[idx].extra.tame
                    && !self.mobs[idx].is_baby()
                    && glove.is_some()
                    && !sneaking
                {
                    let owner = self.mobs[idx].extra.owner;
                    let already_perched = self.mobs.iter().any(|o| {
                        o.id != mob_id
                            && o.kind.id == "alexsmobs:bald_eagle"
                            && o.extra.passenger
                            && o.extra.owner == owner
                    });
                    if !already_perched {
                        self.mobs[idx].extra.passenger = true;
                        self.mobs[idx].extra.sitting = false;
                        self.mobs[idx].extra.sitting_pose = false;
                        self.mobs[idx].extra.flag = false;
                        self.mobs[idx].extra.ints[0] &= !3;
                        self.swing_arm();
                        return Ok(true);
                    }
                }
                // 6. Command cycle: 0 (Wander) / 1 (Follow) / 2 (Sit)
                if self.mobs[idx].extra.tame {
                    let cmd = (self.mobs[idx].extra.counter + 1).rem_euclid(3);
                    self.mobs[idx].extra.counter = cmd;
                    let sit = cmd == 2;
                    self.mobs[idx].extra.sitting = sit;
                    self.mobs[idx].extra.sitting_pose = sit;
                    let name = self.mobs[idx]
                        .custom_name
                        .clone()
                        .unwrap_or_else(|| horizon_client::lang::get("entity.alexsmobs.bald_eagle"));
                    let msg = horizon_client::lang::tr(
                        &format!("entity.alexsmobs.all.command_{cmd}"),
                        &[&name],
                    );
                    self.send_overlay_message(Text::literal(msg));
                    self.swing_arm();
                    return Ok(true);
                }
                Ok(true)
            }
            "alexsmobs:jerboa" => {
                // Exact 1:1 `EntityJerboa.mobInteract`:
                // 1) `(JERBOA_BEGS_FOR || JERBOA_BREEDABLES)` when `health < max || !befriended` -> heal `4.0` + befriend
                // 2) `JERBOA_BREEDABLES` (`#alexsmobs:insect_items`) -> breed
                // 3) `JERBOA_BEGS_FOR` (`#forge:seeds`) -> wake, `PARROT_EAT`, 30% `alexsmobs:fleet_footed` `12000`t
                let is_seed = is_seed_item(held_item);
                let is_insect = is_insect_item(held_item);
                if (is_seed || is_insect)
                    && (self.mobs[idx].health < self.mobs[idx].kind.max_health
                        || self.mobs[idx].extra.ints[1] == 0)
                {
                    self.mobs[idx].health =
                        (self.mobs[idx].health + 4.0).min(self.mobs[idx].kind.max_health);
                    self.mobs[idx].extra.ints[1] = 1; // befriended
                    self.consume_held();
                    self.spawn_mob_particles(ParticleType::Heart, at, 0.3, 4);
                    self.emit_sound("alexsmobs:jerboa_idle", at, 0.75, 1.3);
                    self.swing_arm();
                    return Ok(true);
                }
                if is_insect
                    && !self.mobs[idx].is_baby()
                    && self.mobs[idx].extra.in_love <= 0
                    && self.mobs[idx].extra.age == 0
                {
                    self.mobs[idx].extra.in_love = 600;
                    self.consume_held();
                    self.spawn_mob_particles(ParticleType::Heart, at, 0.3, 6);
                    self.swing_arm();
                    return Ok(true);
                }
                if is_seed {
                    self.mobs[idx].extra.sitting = false;
                    self.consume_held();
                    self.spawn_mob_particles(ParticleType::Heart, at, 0.3, 4);
                    self.emit_sound("minecraft:entity.parrot.eat", at, 1.0, 1.1);
                    if self.world.random.next_float() <= 0.3
                        && let Some(def) = horizon_client::brewing::effect("alexsmobs:fleet_footed")
                    {
                        let inst =
                            horizon_client::effects::EffectInstance::from_def(def, 12000, 0);
                        let _ = self.add_player_effect(inst);
                    }
                    self.swing_arm();
                    return Ok(true);
                }
                Ok(true)
            }
            "alexsmobs:cockroach" => {
                // Exact 1:1 `EntityCockroach.mobInteract`:
                // Maraca equips maracas; ANY non-maraca right-click when `hasMaracas()` removes & drops maraca!
                if held_item == "alexsmobs:maraca" && (self.mobs[idx].extra.variant & 1) == 0 {
                    self.mobs[idx].extra.variant |= 1;
                    self.consume_held();
                    self.emit_sound("alexsmobs:maraca", at, 0.8, 1.3);
                    self.swing_arm();
                    return Ok(true);
                }
                if held_item != "alexsmobs:maraca" && (self.mobs[idx].extra.variant & 1) != 0 {
                    self.mobs[idx].extra.variant &= !1;
                    self.mobs[idx].extra.flag = false; // stop dancing
                    self.spawn_item(
                        ItemStack::new("alexsmobs:maraca", 1),
                        at,
                        [0.0, 0.2, 0.0],
                        10,
                    );
                    self.swing_arm();
                    return Ok(true);
                }
                if held_item == "minecraft:bread" {
                    self.mobs[idx].extra.variant |= 2; // breaded
                    self.consume_held();
                    self.spawn_mob_particles(ParticleType::Heart, at, 0.25, 3);
                    self.swing_arm();
                    return Ok(true);
                }
                if held_item == "minecraft:sugar"
                    && !self.mobs[idx].is_baby()
                    && self.mobs[idx].extra.in_love <= 0
                    && self.mobs[idx].extra.age == 0
                {
                    self.mobs[idx].extra.in_love = 600;
                    self.mobs[idx].extra.variant |= 2;
                    self.consume_held();
                    self.spawn_mob_particles(ParticleType::Heart, at, 0.3, 6);
                    self.swing_arm();
                    return Ok(true);
                }
                Ok(true)
            }
            "alexsmobs:blue_jay" => {
                // Exact 1:1 `EntityBlueJay.mobInteract`:
                // - `BLUE_JAY_BREEDABLES` (`#alexsmobs:insect_items`): breed
                // - `BLUE_JAY_TEAMING_FOODS` (`minecraft:glow_berries`): `heal(3)`, `feedTime = 1200`, dismount raccoon, set `lastFeeder`
                // - `BLUE_JAY_ALERT_FOODS` (`#forge:seeds`): `heal(3)`, `singTime = 40`, plays `alexsmobs:blue_jay_song`
                if is_insect_item(held_item)
                    && !self.mobs[idx].is_baby()
                    && self.mobs[idx].extra.in_love <= 0
                    && self.mobs[idx].extra.age == 0
                {
                    self.mobs[idx].extra.in_love = 600;
                    self.consume_held();
                    self.spawn_mob_particles(ParticleType::Heart, at, 0.3, 6);
                    self.swing_arm();
                    return Ok(true);
                }
                if held_item == "minecraft:glow_berries" && self.mobs[idx].extra.ints[0] <= 0 {
                    self.consume_held();
                    self.mobs[idx].health =
                        (self.mobs[idx].health + 3.0).min(self.mobs[idx].kind.max_health);
                    self.mobs[idx].extra.ints[4] = 0; // clear raccoon bond
                    self.mobs[idx].extra.passenger = false;
                    self.mobs[idx].extra.ints[0] = 1200; // feedTime
                    self.mobs[idx].extra.owner = Some(self.acting_owner_uuid()); // lastFeeder
                    self.spawn_mob_particles(ParticleType::Heart, at, 0.3, 4);
                    self.emit_sound("alexsmobs:blue_jay_idle", at, 0.85, 1.2);
                    self.swing_arm();
                    return Ok(true);
                }
                if is_seed_item(held_item) && self.mobs[idx].extra.ints[2] <= 0 {
                    self.consume_held();
                    self.mobs[idx].health =
                        (self.mobs[idx].health + 3.0).min(self.mobs[idx].kind.max_health);
                    self.mobs[idx].extra.ints[2] = 40; // singTime -> triggers glowing alert highlight
                    self.mobs[idx].extra.flag2 = true;
                    self.spawn_mob_particles(ParticleType::Heart, at, 0.3, 4);
                    self.emit_sound("alexsmobs:blue_jay_song", at, 1.0, 1.0);
                    self.swing_arm();
                    return Ok(true);
                }
                Ok(true)
            }
            "alexsmobs:blobfish" => {
                if held_item == "minecraft:water_bucket" {
                    self.mobs[idx].removed = true;
                    self.emit_sound("minecraft:item.bucket.fill_fish", at, 1.0, 1.0);
                    if !self.creative
                        && let Some(held) = self.held_mut().as_mut()
                    {
                        *held = ItemStack::new("alexsmobs:blobfish_bucket", 1);
                    }
                    self.swing_arm();
                    return Ok(true);
                }
                if held_item == "minecraft:slime_ball" && !self.mobs[idx].extra.flag2 {
                    self.mobs[idx].extra.flag2 = true; // Slimed -> stays hydrated out of water!
                    self.consume_held();
                    self.spawn_mob_particles(ParticleType::ItemSlime, at, 0.3, 5);
                    self.emit_sound("minecraft:entity.slime.squish", at, 0.8, 1.2);
                    self.swing_arm();
                    return Ok(true);
                }
                Ok(true)
            }
            "alexsmobs:crimson_mosquito" => {
                if held_item == "alexsmobs:warped_mixture" && (self.mobs[idx].extra.ints[1] & 2) == 0
                {
                    self.mobs[idx].extra.ints[1] |= 2;
                    self.consume_held();
                    if !self.creative {
                        self.give_or_drop(ItemStack::new("minecraft:glass_bottle", 1));
                    }
                    self.swing_arm();
                }
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    /// Ticks one Pack 1 mob in `tick_alexs_mobs` (safe world & self-access without borrow clashes).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn tick_pack1_mob_server(
        &mut self,
        idx: usize,
        now: i64,
        live_players: &[LivePlayerInfo],
        mob_snap: &[(u32, String, Vec3, bool, i32, i32, f64, Option<[i32; 4]>)],
        drops: &mut Vec<(ItemStack, [f64; 3])>,
        particles_to_spawn: &mut Vec<(ParticleType, [f64; 3], [f64; 3])>,
        item_crumbs: &mut Vec<(ItemStack, [f64; 3], [f64; 3])>,
        sounds_to_play: &mut Vec<(&'static str, [f64; 3], f32, f32)>,
        consumed_dropped_indices: &mut Vec<usize>,
        mob_melee_hits: &mut Vec<(u32, u32, f32, Vec3, Option<[f64; 2]>)>,
        player_melee_hits: &mut Vec<(u32, f32, [f64; 3], Option<[f64; 2]>, Option<u32>)>,
        bred_babies: &mut Vec<(&'static str, Vec3)>,
        matched_love_pairs: &mut HashSet<u32>,
    ) {
        let kind = self.mobs[idx].kind.id.clone();
        let mid = self.mobs[idx].id;
        let mpos = self.mobs[idx].position;
        let is_baby = self.mobs[idx].is_baby();
        let mob_at = [mpos.x, mpos.y + 0.4, mpos.z];
        let mut st = horizon_client::mobs::citadel::get_anim_progress(&self.mobs[idx]);
        st.begin_tick();

        // Generic follow-parent & love breeding helper for Pack 1 animals
        if self.remote.is_none()
            && is_baby
            && matches!(
                kind.as_str(),
                "alexsmobs:rattlesnake" | "alexsmobs:fly" | "alexsmobs:raccoon" | "alexsmobs:blue_jay"
            )
            && let Some((_, _, ppos, ..)) = mob_snap.iter().find(|(id, k, pos, baby, ..)| {
                *id != mid && *k == kind && !baby && pos.distance_squared(mpos) < 256.0
            }) && ppos.distance_squared(mpos) > 6.25
            {
                self.mobs[idx].ai.mov.set_wanted(ppos.x, ppos.y, ppos.z, 1.1);
            }
        if self.remote.is_none()
            && !is_baby
            && self.mobs[idx].extra.in_love > 0
            && !matched_love_pairs.contains(&mid)
            && !matches!(kind.as_str(), "alexsmobs:blobfish" | "alexsmobs:crimson_mosquito")
            && let Some((pid, _, ppos, ..)) = mob_snap.iter().find(|(id, k, pos, baby, _, love, ..)| {
                *id != mid
                    && *k == kind
                    && !baby
                    && *love > 0
                    && !matched_love_pairs.contains(id)
                    && pos.distance_squared(mpos) < 64.0
            }) {
                if ppos.distance_squared(mpos) < 3.0 {
                    matched_love_pairs.insert(mid);
                    matched_love_pairs.insert(*pid);
                    self.mobs[idx].extra.in_love = 0;
                    bred_babies.push((
                        match kind.as_str() {
                            "alexsmobs:rattlesnake" => "alexsmobs:rattlesnake",
                            "alexsmobs:fly" => "alexsmobs:fly",
                            "alexsmobs:raccoon" => "alexsmobs:raccoon",
                            "alexsmobs:bald_eagle" => "alexsmobs:bald_eagle",
                            "alexsmobs:jerboa" => "alexsmobs:jerboa",
                            "alexsmobs:cockroach" => "alexsmobs:cockroach",
                            _ => "alexsmobs:blue_jay",
                        },
                        mpos,
                    ));
                    particles_to_spawn.push((ParticleType::Heart, mob_at, [0.0, 0.05, 0.0]));
                } else {
                    self.mobs[idx].ai.mov.set_wanted(ppos.x, ppos.y, ppos.z, 1.05);
                }
            }

        match kind.as_str() {
            "alexsmobs:rattlesnake" => {
                // `WarnPredatorsGoal`: check threats (non-creative players within 5.5b / wolves/cats/foxes)
                let threat = live_players
                    .iter()
                    .find(|p| p.survival && p.pos.distance_squared(mpos) < 30.25)
                    .map(|p| (Who::Player, p.pos, p.conn))
                    .or_else(|| {
                        mob_snap
                            .iter()
                            .find(|(id, k, pos, ..)| {
                                *id != mid
                                    && matches!(
                                        k.as_str(),
                                        "minecraft:wolf"
                                            | "minecraft:fox"
                                            | "minecraft:cat"
                                            | "minecraft:ocelot"
                                            | "alexsmobs:roadrunner"
                                    )
                                    && pos.distance_squared(mpos) < 30.25
                            })
                            .map(|(id, _, pos, ..)| (Who::Mob(*id), *pos, None))
                    });
                let mut rt = self
                    .alexs_mobs
                    .rattlesnake_runtime
                    .get(&mid)
                    .copied()
                    .unwrap_or_default();
                let biting = rt.bite_tick > 0;
                if self.mobs[idx].ai.target.is_none() && !biting
                    && let Some((twho, tpos, _)) = threat
                {
                    self.mobs[idx].extra.flag = true; // curled
                    self.mobs[idx].extra.flag2 = true; // rattling
                    rt.curl_time = 60;
                    // Face threat while curled
                    let dx = tpos.x - mpos.x;
                    let dz = tpos.z - mpos.z;
                    let yaw = (-dx.atan2(dz)).to_degrees() as f32;
                    self.mobs[idx].yaw = yaw;
                    self.mobs[idx].head_yaw = yaw;
                    self.mobs[idx].body_yaw = yaw;
                    if tpos.distance_squared(mpos) < 6.25 {
                        // Threatened too close -> lunge bite!
                        self.mobs[idx].ai.target = Some(twho);
                    }
                } else if rt.curl_time > 0 && self.mobs[idx].ai.target.is_none() {
                    rt.curl_time -= 1;
                    if rt.curl_time == 0 {
                        self.mobs[idx].extra.flag = false;
                        self.mobs[idx].extra.flag2 = false;
                    }
                }
                if self.mobs[idx].extra.flag2 {
                    if rt.loop_tick <= 0 {
                        sounds_to_play.push(("alexsmobs:rattlesnake_loop", mob_at, 1.0, 1.0));
                        rt.loop_tick = 50;
                    } else {
                        rt.loop_tick -= 1;
                    }
                }
                if self.mobs[idx].extra.flag && self.mobs[idx].ai.target.is_none() {
                    self.mobs[idx].nav_stop();
                    self.mobs[idx].velocity.x = 0.0;
                    self.mobs[idx].velocity.z = 0.0;
                }
                // `ANIMATION_BITE`: 15-tick animation, deals 2 dmg + Poison (300t amp 2, except Roadrunner 1.0 no poison) at tick 5
                if rt.bite_tick > 0 {
                    if rt.bite_tick == 5
                        && let Some(target) = self.mobs[idx].ai.target {
                            match target {
                                Who::Player => {
                                    if let Some(p) = live_players
                                        .iter()
                                        .find(|p| p.survival && p.pos.distance_squared(mpos) < 6.25)
                                    {
                                        player_melee_hits.push((mid, 2.0, mob_at, None, p.conn));
                                        if let Some(def) =
                                            horizon_client::brewing::effect("minecraft:poison")
                                        {
                                            let inst =
                                                horizon_client::effects::EffectInstance::from_def(
                                                    def, 300, 2,
                                                );
                                            match p.conn {
                                                Some(c) => {
                                                    let _ = self.as_guest(c, |g| {
                                                        g.add_player_effect(inst)
                                                    });
                                                }
                                                None => {
                                                    let _ = self.add_player_effect(inst);
                                                }
                                            }
                                        }
                                    }
                                }
                                Who::Mob(tid) => {
                                    if let Some((_, tk, tpos, ..)) =
                                        mob_snap.iter().find(|(id, ..)| *id == tid)
                                        && tpos.distance_squared(mpos) < 6.25
                                    {
                                        let is_rr = tk == "alexsmobs:roadrunner";
                                        let dmg = if is_rr { 1.0 } else { 2.0 };
                                        mob_melee_hits.push((mid, tid, dmg, mpos, None));
                                        if !is_rr
                                            && let Some(tm) =
                                                self.mobs.iter_mut().find(|m| m.id == tid)
                                        {
                                            tm.add_effect("minecraft:poison", 300, 2);
                                        }
                                    }
                                }
                            }
                        }
                    rt.bite_tick += 1;
                    if rt.bite_tick > 15 {
                        rt.bite_tick = 0;
                    }
                } else if let Some(target) = self.mobs[idx].ai.target {
                    let dist2 = match target {
                        Who::Player => live_players
                            .iter()
                            .find(|p| p.survival)
                            .map_or(99.0, |p| p.pos.distance_squared(mpos)),
                        Who::Mob(tid) => mob_snap
                            .iter()
                            .find(|(id, ..)| *id == tid)
                            .map_or(99.0, |(_, _, p, ..)| p.distance_squared(mpos)),
                    };
                    if dist2 < 4.5 {
                        self.mobs[idx].extra.flag = false;
                        self.mobs[idx].extra.flag2 = false;
                        rt.bite_tick = 1;
                        sounds_to_play.push(("alexsmobs:rattlesnake_attack", mob_at, 1.0, 1.0));
                    }
                }
                if rt.tongue_ticks <= 0 && self.world.random.next_int_bound(70).unwrap_or(1) == 0 {
                    rt.tongue_ticks = 20;
                } else if rt.tongue_ticks > 0 {
                    rt.tongue_ticks -= 1;
                }
                // BreedGoal: adult rattlesnakes in love seek a nearby partner to breed.
                if self.remote.is_none()
                    && !is_baby
                    && self.mobs[idx].extra.in_love > 0
                    && !matched_love_pairs.contains(&mid)
                    && let Some((pid, _, ppos, ..)) = mob_snap.iter().find(|(id, k, pos, baby, _, love, ..)| {
                        *id != mid && k == "alexsmobs:rattlesnake" && !baby && *love > 0 && !matched_love_pairs.contains(id) && pos.distance_squared(mpos) < 64.0
                    })
                {
                    if ppos.distance_squared(mpos) < 4.0 {
                        matched_love_pairs.insert(mid);
                        matched_love_pairs.insert(*pid);
                        self.mobs[idx].extra.in_love = 0;
                        bred_babies.push(("alexsmobs:rattlesnake", Vec3::new((mpos.x + ppos.x) * 0.5, mpos.y, (mpos.z + ppos.z) * 0.5)));
                        particles_to_spawn.push((ParticleType::Heart, mob_at, [0.0, 0.05, 0.0]));
                    } else {
                        self.mobs[idx].ai.mov.set_wanted(ppos.x, ppos.y, ppos.z, 1.0);
                    }
                }
                self.mobs[idx].extra.ints[1] = rt.bite_tick;
                self.mobs[idx].extra.ints[2] = rt.tongue_ticks;
                st.curl = if self.mobs[idx].extra.flag {
                    (st.curl + 1.0).min(5.0)
                } else {
                    (st.curl - 1.0).max(0.0)
                };
                st.rattling = self.mobs[idx].extra.flag2;
                st.bite_tick = rt.bite_tick;
                st.tongue_ticks = rt.tongue_ticks;
                self.alexs_mobs.rattlesnake_runtime.insert(mid, rt);
            }
            "alexsmobs:fly" => {
                // BreedGoal: adult flies in love seek a nearby partner to breed.
                if self.remote.is_none()
                    && !is_baby
                    && self.mobs[idx].extra.in_love > 0
                    && !matched_love_pairs.contains(&mid)
                    && let Some((pid, _, ppos, ..)) = mob_snap.iter().find(|(id, k, pos, baby, _, love, ..)| {
                        *id != mid && k == "alexsmobs:fly" && !baby && *love > 0 && !matched_love_pairs.contains(id) && pos.distance_squared(mpos) < 64.0
                    })
                {
                    if ppos.distance_squared(mpos) < 4.0 {
                        matched_love_pairs.insert(mid);
                        matched_love_pairs.insert(*pid);
                        self.mobs[idx].extra.in_love = 0;
                        bred_babies.push(("alexsmobs:fly", Vec3::new((mpos.x + ppos.x) * 0.5, mpos.y, (mpos.z + ppos.z) * 0.5)));
                        particles_to_spawn.push((ParticleType::Heart, mob_at, [0.0, 0.05, 0.0]));
                    } else {
                        self.mobs[idx].ai.mov.set_wanted(ppos.x, ppos.y, ppos.z, 1.0);
                    }
                }
                // `AnnoyZombieGoal`: hover above nearby Zombies & buzz annoyance
                if now % 20 == 0
                    && let Some((_, _, zpos, ..)) = mob_snap.iter().find(|(_, k, pos, ..)| {
                        matches!(
                            k.as_str(),
                            "minecraft:zombie"
                                | "minecraft:husk"
                                | "minecraft:drowned"
                                | "minecraft:zombie_villager"
                        ) && pos.distance_squared(mpos) < 100.0
                    })
                {
                    let angle = (now as f64) * 0.4 + f64::from(mid % 5);
                    self.mobs[idx].extra.flag = true;
                    self.mobs[idx].ai.mov.set_wanted(
                        zpos.x + angle.sin() * 1.2,
                        zpos.y + 2.3,
                        zpos.z + angle.cos() * 1.2,
                        1.1,
                    );
                } else if !self.mobs[idx].ai.mov.has_wanted()
                    && self.world.random.next_int_bound(15).unwrap_or(1) == 0
                {
                    let angle = self.world.random.next_float() * std::f32::consts::TAU;
                    let dist = 2.0 + self.world.random.next_float() * 4.0;
                    self.mobs[idx].extra.flag = true;
                    self.mobs[idx].ai.mov.set_wanted(
                        mpos.x + f64::from(angle.cos() * dist),
                        mpos.y + f64::from(self.world.random.next_int_bound(3).unwrap_or(1)) - 0.5,
                        mpos.z + f64::from(angle.sin() * dist),
                        1.0,
                    );
                }

                // Nether conversion (`conversionTime > 300 -> EntityCrimsonMosquito` with `from_fly = true`)
                let in_nether = self.dim == Dim::Nether;
                self.mobs[idx].extra.ints[2] = i32::from(in_nether);
                st.in_nether = in_nether;
                if in_nether && self.remote.is_none() {
                    let t = self.alexs_mobs.fly_nether_ticks.entry(mid).or_insert(0);
                    *t += 1;
                    if *t > 300 {
                        self.mobs[idx].removed = true;
                        let new_id = self.spawn_alexs_mob_at(
                            "alexsmobs:crimson_mosquito",
                            mpos,
                            false,
                        );
                        if new_id
                            && let Some(mosq) = self.mobs.last_mut()
                            && mosq.kind.id == "alexsmobs:crimson_mosquito"
                        {
                            mosq.extra.flag2 = true; // from_fly = true -> texture crimson_mosquito_fly
                            mosq.extra.ints[2] = 200; // starts at 0.2F scale and grows!
                        }
                        particles_to_spawn.push((ParticleType::Explosion, mob_at, [0.0, 0.1, 0.0]));
                        sounds_to_play.push((
                            "minecraft:entity.zombie_villager.converted",
                            mob_at,
                            1.0,
                            1.2,
                        ));
                    }
                } else {
                    self.alexs_mobs.fly_nether_ticks.remove(&mid);
                }
                st.fly = if self.mobs[idx].extra.flag {
                    (st.fly + 1.0).min(5.0)
                } else {
                    (st.fly - 1.0).max(0.0)
                };
            }
            "alexsmobs:raccoon" => {
                let is_rigby = self.mobs[idx]
                    .custom_name
                    .as_deref()
                    .is_some_and(|n| n.eq_ignore_ascii_case("rigby"));
                // Sync client animation state
                let mut rt = self
                    .alexs_mobs
                    .raccoon_runtime
                    .get(&mid)
                    .cloned()
                    .unwrap_or_default();
                if rt.steal_cooldown > 0 {
                    rt.steal_cooldown -= 1;
                }
                if rt.pickup_cooldown > 0 {
                    rt.pickup_cooldown -= 1;
                }

                // Clear carpet if not tamed? No, kept if tamed. Also hurt clears sitting & aggroes if untamed
                if self.mobs[idx].hurt_time >= 8 {
                    self.mobs[idx].extra.sitting = false;
                    self.mobs[idx].extra.sitting_pose = false;
                }

                let hand_empty = self.mobs[idx]
                    .extra
                    .slot_stack(horizon_items::equipment::MAINHAND)
                    .is_none();

                // 1. Held item washing in water / eating (EntityRaccoon.java:399-461)
                if !hand_empty {
                    let held = self.mobs[idx]
                        .extra
                        .slot_stack(horizon_items::equipment::MAINHAND)
                        .unwrap()
                        .clone();
                    if let Some(wp) = rt.wash_pos {
                        let wc = Vec3::new(
                            f64::from(wp[0]) + 0.5,
                            f64::from(wp[1]) + 0.5,
                            f64::from(wp[2]) + 0.5,
                        );
                        if wc.distance_squared(mpos) < 3.5 {
                            self.mobs[idx].nav_stop();
                            self.mobs[idx].extra.flag = true; // isWashing
                            rt.wash_ticks += 1;
                            // Splash particles!
                            for _ in 0..3 {
                                let ox = self.world.random.next_double();
                                let oz = self.world.random.next_double();
                                particles_to_spawn.push((
                                    ParticleType::Splash,
                                    [f64::from(wp[0]) + ox, f64::from(wp[1]) + 0.85, f64::from(wp[2]) + oz],
                                    [0.0, 0.1, 0.0],
                                ));
                            }
                            let max_wash = if &*held.item == "minecraft:sugar" { 20 } else { 100 };
                            if rt.wash_ticks >= max_wash {
                                rt.wash_ticks = 0;
                                rt.wash_pos = None;
                                self.mobs[idx].extra.flag = false;
                                rt.eat_water_timer = 0;
                                if &*held.item == "minecraft:sugar" {
                                    // Sugar dissolves cleanly while washing!
                                    self.mobs[idx]
                                        .extra
                                        .set_slot_stack(horizon_items::equipment::MAINHAND, None);
                                    particles_to_spawn.push((
                                        ParticleType::Bubble,
                                        mob_at,
                                        [0.0, 0.1, 0.0],
                                    ));
                                } else if is_raccoon_tameable(&held.item)
                                    && let Some(thrower) = rt.egg_thrower.take()
                                    && !self.mobs[idx].extra.tame
                                {
                                    // `postWashItem`: 30% tame chance after washing an egg!
                                    self.mobs[idx]
                                        .extra
                                        .set_slot_stack(horizon_items::equipment::MAINHAND, None);
                                    if self.world.random.next_float() < 0.3 {
                                        self.mobs[idx].extra.tame = true;
                                        self.mobs[idx].extra.owner = Some(thrower);
                                        self.mobs[idx].extra.counter = 1;
                                        particles_to_spawn.push((
                                            ParticleType::Heart,
                                            mob_at,
                                            [0.0, 0.1, 0.0],
                                        ));
                                    } else {
                                        particles_to_spawn.push((
                                            ParticleType::Smoke,
                                            mob_at,
                                            [0.0, 0.05, 0.0],
                                        ));
                                    }
                                    rt.pickup_cooldown = 40;
                                }
                            }
                        } else {
                            self.mobs[idx].extra.flag = false;
                            self.mobs[idx].ai.mov.set_wanted(wc.x, wc.y, wc.z, 1.15);
                            if rt.eat_water_timer > 0 {
                                rt.eat_water_timer -= 1;
                            }
                        }
                    } else if rt.eat_water_timer > 0 {
                        rt.eat_water_timer -= 1;
                        // Search within 10 blocks for water block
                        if now % 10 == 0 {
                            let cx = mpos.x.floor() as i32;
                            let cy = mpos.y.floor() as i32;
                            let cz = mpos.z.floor() as i32;
                            let facts = self.res.facts();
                            'wfind: for r in 1..=8 {
                                for dx in [-r, 0, r] {
                                    for dz in [-r, 0, r] {
                                        for dy in -2..=1 {
                                            let b = self.world.block(cx + dx, cy + dy, cz + dz);
                                            if facts.get(b).fluid == Fluid::Water {
                                                rt.wash_pos = Some([cx + dx, cy + dy, cz + dz]);
                                                break 'wfind;
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    } else {
                        // Eat item! Heal 10, item crumbs, eat sound
                        self.mobs[idx].extra.flag = false;
                        self.mobs[idx].health =
                            (self.mobs[idx].health + 10.0).min(self.mobs[idx].kind.max_health);
                        self.mobs[idx]
                            .extra
                            .set_slot_stack(horizon_items::equipment::MAINHAND, None);
                        for _ in 0..6 {
                            item_crumbs.push((
                                held.clone(),
                                mob_at,
                                [
                                    self.world.random.next_gaussian() * 0.04,
                                    0.08,
                                    self.world.random.next_gaussian() * 0.04,
                                ],
                            ));
                        }
                        sounds_to_play.push(("minecraft:entity.generic.eat", mob_at, 0.8, 1.1));
                    }
                } else {
                    self.mobs[idx].extra.flag = false;
                    // 2. Dropped food pickup + Blue Jay teaming (`glow_berries`) + Egg tamer tracking
                    if rt.pickup_cooldown == 0
                        && !self.mobs[idx].extra.sitting
                        && let Some((di, item_pos, d_stack, d_owner)) = self
                            .dropped
                            .iter()
                            .enumerate()
                            .filter(|(di, d)| {
                                !consumed_dropped_indices.contains(di)
                                    && is_raccoon_food(&d.stack, self.items())
                                    && d.position.distance_squared(mpos) < 100.0
                            })
                            .min_by_key(|(_, d)| (d.position.distance_squared(mpos) * 100.0) as i64)
                            .map(|(di, d)| (di, d.position, d.stack.clone(), d.thrower))
                    {
                        if item_pos.distance_squared(mpos) < 2.5 {
                            consumed_dropped_indices.push(di);
                            rt.eat_water_timer = 100;
                            rt.wash_ticks = 0;
                            let mut one = d_stack.clone();
                            one.count = 1;
                            // Check `glow_berries` + fed `BlueJay` bonding!
                            let mut bonded = false;
                            if &*one.item == "minecraft:glow_berries"
                                && let Some(thrower) = d_owner
                            {
                                for bj in &mut self.mobs {
                                    if bj.kind.id == "alexsmobs:blue_jay"
                                        && bj.extra.ints[0] > 0
                                        && bj.extra.owner == Some(thrower)
                                        && bj.position.distance_squared(mpos) < 48.0 * 48.0
                                    {
                                        bj.extra.ints[4] = mid as i32; // bond to this Raccoon!
                                        bj.extra.ints[0] = 0;
                                        bonded = true;
                                    }
                                }
                            }
                            if bonded {
                                particles_to_spawn.push((
                                    ParticleType::Heart,
                                    mob_at,
                                    [0.0, 0.1, 0.0],
                                ));
                                sounds_to_play.push((
                                    "minecraft:entity.generic.eat",
                                    mob_at,
                                    0.8,
                                    1.2,
                                ));
                            } else {
                                self.mobs[idx]
                                    .extra
                                    .set_slot_stack(horizon_items::equipment::MAINHAND, Some(one.clone()));
                                if is_raccoon_tameable(&one.item) {
                                    rt.egg_thrower = d_owner;
                                } else {
                                    rt.egg_thrower = None;
                                }
                            }
                        } else {
                            self.mobs[idx].ai.mov.set_wanted(item_pos.x, item_pos.y, item_pos.z, 1.15);
                        }
                    } else if !self.mobs[idx].extra.tame && !self.mobs[idx].extra.sitting {
                        // 3. `RaccoonAIBeg`: beg on hind legs when nearby player holds Raccoon food!
                        if let Some(p) = live_players.iter().find(|p| p.pos.distance_squared(mpos) < 64.0) {
                            let player_has_food = match p.conn {
                                None => self
                                    .held()
                                    .is_some_and(|s| is_raccoon_food(s, self.items())),
                                Some(c) => self.lan.as_ref().is_some_and(|h| {
                                    h.hub.guests.iter().find(|g| g.conn == c).is_some_and(|g| {
                                        g.inventory
                                            .get(g.selected)
                                            .and_then(Option::as_ref)
                                            .is_some_and(|s| is_raccoon_food(s, self.items()))
                                    })
                                }),
                            };
                            self.mobs[idx].extra.flag2 = player_has_food;
                            if player_has_food {
                                let dx = p.pos.x - mpos.x;
                                let dz = p.pos.z - mpos.z;
                                let yaw = (-dx.atan2(dz)).to_degrees() as f32;
                                self.mobs[idx].yaw = yaw;
                                self.mobs[idx].head_yaw = yaw;
                                self.mobs[idx].body_yaw = yaw;
                                self.mobs[idx].nav_stop();
                            }
                        } else {
                            self.mobs[idx].extra.flag2 = false;
                        }

                        // 4. `AnimalAILootChests`: steal food from unlocked nearby chest!
                        if !self.mobs[idx].extra.flag2 && rt.steal_cooldown == 0 {
                            if let Some(cp) = rt.chest_pos {
                                let cvec = Vec3::new(
                                    f64::from(cp[0]) + 0.5,
                                    f64::from(cp[1]) + 0.5,
                                    f64::from(cp[2]) + 0.5,
                                );
                                if cvec.distance_squared(mpos) < 6.25 {
                                    self.mobs[idx].nav_stop();
                                    if rt.chest_open_ticks == 0 {
                                        self.golem_chest_open(cp, true, mid);
                                    }
                                    rt.chest_open_ticks += 1;
                                    self.mobs[idx].extra.ints[0] = 1; // standing to reach chest!
                                    if rt.chest_open_ticks >= 25 {
                                        let taken = self.take_matching_item_from_container(
                                            (cp[0], cp[1], cp[2]),
                                            is_raccoon_food,
                                        );
                                        self.golem_chest_open(cp, false, mid);
                                        rt.chest_pos = None;
                                        rt.chest_open_ticks = 0;
                                        self.mobs[idx].extra.ints[0] = 0;
                                        if let Some(item) = taken {
                                            self.mobs[idx].extra.set_slot_stack(
                                                horizon_items::equipment::MAINHAND,
                                                Some(item),
                                            );
                                            rt.eat_water_timer = 100;
                                            rt.steal_cooldown = 400;
                                        }
                                    }
                                } else {
                                    self.mobs[idx].ai.mov.set_wanted(cvec.x, cvec.y, cvec.z, 1.1);
                                }
                            } else if now % 40 == 0 && !self.mobs[idx].ai.mov.has_wanted() {
                                let cx = mpos.x.floor() as i32;
                                let cy = mpos.y.floor() as i32;
                                let cz = mpos.z.floor() as i32;
                                let facts = self.res.facts();
                                'chests: for dx in -8..=8 {
                                    for dy in -2..=2 {
                                        for dz in -8..=8 {
                                            let b = self.world.block(cx + dx, cy + dy, cz + dz);
                                            if matches!(
                                                &*facts.get(b).name,
                                                "minecraft:chest" | "minecraft:barrel"
                                            ) {
                                                rt.chest_pos = Some([cx + dx, cy + dy, cz + dz]);
                                                rt.chest_open_ticks = 0;
                                                break 'chests;
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        // 5. `AIStealFromVillagers`: steal trade result from Villager if no IronGolem within 25 blocks!
                        if rt.steal_cooldown == 0
                            && rt.chest_pos.is_none()
                            && !self.mobs[idx].extra.flag2
                            && self.mobs[idx]
                                .extra
                                .slot_stack(horizon_items::equipment::MAINHAND)
                                .is_none()
                            && now % 30 == 0
                        {
                            let golem_near = mob_snap.iter().any(|(_, k, pos, ..)| {
                                k == "minecraft:iron_golem" && pos.distance_squared(mpos) < 625.0
                            });
                            if !golem_near
                                && let Some(v_idx) = self.mobs.iter().position(|o| {
                                    o.id != mid
                                        && o.alive()
                                        && o.kind.id == "minecraft:villager"
                                        && o.position.distance_squared(mpos) < 4.5
                                        && o.extra
                                            .trade
                                            .as_ref()
                                            .is_some_and(|t| !t.offers.is_empty())
                                })
                            {
                                let offers = &self.mobs[v_idx].extra.trade.as_ref().unwrap().offers;
                                let pick_idx = self
                                    .world
                                    .random
                                    .next_int_bound(offers.len() as i32)
                                    .unwrap_or(0) as usize;
                                let stolen = offers[pick_idx].result.clone();
                                let mut one = stolen;
                                one.count = 1;
                                self.mobs[idx]
                                    .extra
                                    .set_slot_stack(horizon_items::equipment::MAINHAND, Some(one));
                                self.mobs[idx].extra.ints[1] = 1; // attack animation
                                rt.eat_water_timer = 100;
                                rt.steal_cooldown = 1800 + self.world.random.next_int_bound(1200).unwrap_or(400);
                                sounds_to_play.push(("alexsmobs:raccoon_hurt", mob_at, 0.7, 1.3));
                            }
                        }
                    }
                }

                // Tamed Command 1: Follow owner
                if self.mobs[idx].extra.tame
                    && self.mobs[idx].extra.counter == 1
                    && !self.mobs[idx].extra.sitting
                    && !self.mobs[idx].extra.flag
                    && let Some(op) = self
                        .mobs[idx]
                        .extra
                        .owner
                        .and_then(|u| live_players.iter().find(|p| p.uuid == u))
                {
                    let d2 = op.pos.distance_squared(mpos);
                    if d2 > 400.0 {
                        self.mobs[idx].position = op.pos;
                        self.mobs[idx].previous = op.pos;
                    } else if d2 > 25.0 {
                        self.mobs[idx].ai.mov.set_wanted(op.pos.x, op.pos.y, op.pos.z, 1.15);
                    }
                }

                // Store runtime & sync AnimProgress
                self.alexs_mobs.raccoon_runtime.insert(mid, rt);
                if self.mobs[idx].extra.ints[1] > 0 {
                    st.bite_tick = st.bite_tick.saturating_add(1);
                    if st.bite_tick > 14 {
                        st.bite_tick = 0;
                        self.mobs[idx].extra.ints[1] = 0;
                    }
                } else {
                    st.bite_tick = 0;
                }
                st.sit = if self.mobs[idx].extra.sitting {
                    (st.sit + 1.0).min(5.0)
                } else {
                    (st.sit - 1.0).max(0.0)
                };
                st.wash = if self.mobs[idx].extra.flag {
                    (st.wash + 1.0).min(5.0)
                } else {
                    (st.wash - 1.0).max(0.0)
                };
                st.beg = if self.mobs[idx].extra.flag2 {
                    (st.beg + 1.0).min(5.0)
                } else {
                    (st.beg - 1.0).max(0.0)
                };
                st.stand = if self.mobs[idx].extra.ints[0] != 0 {
                    (st.stand + 1.0).min(5.0)
                } else {
                    (st.stand - 1.0).max(0.0)
                };
                st.carpet_color = if self.mobs[idx].extra.variant > 0 {
                    i32::from(self.mobs[idx].extra.variant - 1)
                } else {
                    -1
                };
                st.is_rigby = is_rigby;
                st.dark_eyes = true;
            }
            "alexsmobs:bald_eagle" => {
                self.tick_bald_eagle_server(
                    idx,
                    now,
                    live_players,
                    mob_snap,
                    mob_melee_hits,
                    sounds_to_play,
                    matched_love_pairs,
                    bred_babies,
                    particles_to_spawn,
                    drops,
                );
                let sit_flag = self.mobs[idx].extra.sitting || self.mobs[idx].extra.passenger;
                st.sit = if sit_flag {
                    (st.sit + 1.0).min(5.0)
                } else {
                    (st.sit - 1.0).max(0.0)
                };
                st.fly = if self.mobs[idx].extra.flag && !sit_flag {
                    (st.fly + 1.0).min(5.0)
                } else {
                    (st.fly - 1.0).max(0.0)
                };
                st.tackle = if (self.mobs[idx].extra.ints[0] & 1) != 0 {
                    (st.tackle + 1.0).min(5.0)
                } else {
                    (st.tackle - 1.0).max(0.0)
                };
                st.has_cap = self.mobs[idx].extra.flag2;
                st.bird_pitch = self.mobs[idx].extra.ints[2] as f32 / 100.0;
                st.flap = if self.mobs[idx].extra.flag && !sit_flag {
                    (st.flap + 0.2).min(1.0)
                } else {
                    (st.flap - 0.2).max(0.0)
                };
                st.attack = if self.mobs[idx].extra.ints[1] > 0 {
                    (st.attack + 1.0).min(5.0)
                } else {
                    (st.attack - 1.0).max(0.0)
                };
            }
            "alexsmobs:jerboa" => {
                // BreedGoal: adult jerboas in love seek a nearby partner to breed.
                if self.remote.is_none()
                    && !is_baby
                    && self.mobs[idx].extra.in_love > 0
                    && !matched_love_pairs.contains(&mid)
                    && let Some((pid, _, ppos, ..)) = mob_snap.iter().find(|(id, k, pos, baby, _, love, ..)| {
                        *id != mid && k == "alexsmobs:jerboa" && !baby && *love > 0 && !matched_love_pairs.contains(id) && pos.distance_squared(mpos) < 64.0
                    })
                {
                    if ppos.distance_squared(mpos) < 4.0 {
                        matched_love_pairs.insert(mid);
                        matched_love_pairs.insert(*pid);
                        self.mobs[idx].extra.in_love = 0;
                        bred_babies.push(("alexsmobs:jerboa", Vec3::new((mpos.x + ppos.x) * 0.5, mpos.y, (mpos.z + ppos.z) * 0.5)));
                        particles_to_spawn.push((ParticleType::Heart, mob_at, [0.0, 0.05, 0.0]));
                    } else {
                        self.mobs[idx].ai.mov.set_wanted(ppos.x, ppos.y, ppos.z, 1.0);
                    }
                }
                // Hurt strips `fleet_footed` from attacker!
                if self.mobs[idx].hurt_time >= 8 {
                    self.mobs[idx].extra.sitting = false;
                    if self.mobs[idx].ai.last_hurt_by == Some(Who::Player) {
                        self.potions.effects.list.retain(|e| e.id != "alexsmobs:fleet_footed");
                        self.apply_effect_status();
                    }
                }
                // Daytime sleeping (`nextInt(750) == 0` when daytime & grounded & not befriended/threatened)
                let day_time = self.world.day_time % 24000;
                let is_day = day_time < 12500;
                if self.mobs[idx].extra.sitting {
                    let near_danger = live_players
                        .iter()
                        .any(|p| p.survival && !p.crouching && p.pos.distance_squared(mpos) < 25.0);
                    if !is_day || near_danger {
                        self.mobs[idx].extra.sitting = false;
                    }
                } else if is_day
                    && self.mobs[idx].on_ground
                    && !self.mobs[idx].ai.mov.has_wanted()
                    && self.world.random.next_int_bound(750).unwrap_or(1) == 0
                {
                    self.mobs[idx].extra.sitting = true;
                }
                // Begging when nearby player holds seeds
                let begging = !self.mobs[idx].extra.sitting
                    && live_players.iter().any(|p| {
                        p.pos.distance_squared(mpos) < 49.0
                            && match p.conn {
                                None => self.held().is_some_and(|s| is_seed_item(&s.item)),
                                Some(c) => self.lan.as_ref().is_some_and(|h| {
                                    h.hub.guests.iter().find(|g| g.conn == c).is_some_and(|g| {
                                        g.inventory
                                            .get(g.selected)
                                            .and_then(Option::as_ref)
                                            .is_some_and(|s| is_seed_item(&s.item))
                                    })
                                }),
                            }
                    });
                self.mobs[idx].extra.flag = begging;
                if begging {
                    self.mobs[idx].nav_stop();
                }
                let jumping = !self.mobs[idx].on_ground && self.mobs[idx].velocity.y > 0.05;
                self.mobs[idx].extra.flag2 = jumping;
                st.sleep = if self.mobs[idx].extra.sitting {
                    (st.sleep + 1.0).min(5.0)
                } else {
                    (st.sleep - 1.0).max(0.0)
                };
                st.beg = if self.mobs[idx].extra.flag {
                    (st.beg + 1.0).min(5.0)
                } else {
                    (st.beg - 1.0).max(0.0)
                };
                if jumping {
                    st.jump = (st.jump + 1.0).min(5.0);
                    st.rebound = 0.0;
                } else {
                    if st.jump > 0.5 && self.mobs[idx].on_ground {
                        st.rebound = (st.rebound + 1.0).min(5.0);
                    } else {
                        st.rebound = (st.rebound - 1.0).max(0.0);
                    }
                    st.jump = (st.jump - 1.0).max(0.0);
                }
            }
            "alexsmobs:cockroach" => {
                // BreedGoal: adult cockroaches in love seek a nearby partner to breed.
                if self.remote.is_none()
                    && !is_baby
                    && self.mobs[idx].extra.in_love > 0
                    && !matched_love_pairs.contains(&mid)
                    && let Some((pid, _, ppos, ..)) = mob_snap.iter().find(|(id, k, pos, baby, _, love, ..)| {
                        *id != mid && k == "alexsmobs:cockroach" && !baby && *love > 0 && !matched_love_pairs.contains(id) && pos.distance_squared(mpos) < 64.0
                    })
                {
                    if ppos.distance_squared(mpos) < 4.0 {
                        matched_love_pairs.insert(mid);
                        matched_love_pairs.insert(*pid);
                        self.mobs[idx].extra.in_love = 0;
                        bred_babies.push(("alexsmobs:cockroach", Vec3::new((mpos.x + ppos.x) * 0.5, mpos.y, (mpos.z + ppos.z) * 0.5)));
                        particles_to_spawn.push((ParticleType::Heart, mob_at, [0.0, 0.05, 0.0]));
                    } else {
                        self.mobs[idx].ai.mov.set_wanted(ppos.x, ppos.y, ppos.z, 1.0);
                    }
                }
                let has_maracas = (self.mobs[idx].extra.variant & 1) != 0;
                let breaded = (self.mobs[idx].extra.variant & 2) != 0;
                // Headless survival! 1/3 chance at <= 1 HP (`EntityCockroach.tick`)
                if !self.mobs[idx].extra.flag2
                    && self.mobs[idx].health > 0.0
                    && self.mobs[idx].health <= 1.0
                    && self.world.random.next_int_bound(3).unwrap_or(1) == 0
                {
                    self.mobs[idx].extra.flag2 = true; // headless!
                }
                // Musician maracas / jukebox party propagation (`tellOthersImPlayingLaCucaracha`)
                if has_maracas {
                    self.mobs[idx].extra.flag = true; // always dances
                    self.mobs[idx].extra.ints[1] += 1;
                    if self.mobs[idx].extra.ints[1] % 20 == 0 {
                        // Signal nearby non-maraca cockroaches within 10 blocks to dance!
                        for other in &mut self.mobs {
                            if other.id != mid
                                && other.kind.id == "alexsmobs:cockroach"
                                && (other.extra.variant & 1) == 0
                                && other.position.distance_squared(mpos) <= 100.0
                            {
                                other.extra.flag = true;
                                other.extra.ints[2] = 60; // dance ttl from musician
                            }
                        }
                    }
                    if self.mobs[idx].extra.ints[1] % 18 == 1 {
                        sounds_to_play.push(("alexsmobs:la_cucaracha", mob_at, 0.7, 1.0));
                    }
                } else if self.mobs[idx].extra.ints[2] > 0 {
                    self.mobs[idx].extra.ints[2] -= 1;
                    self.mobs[idx].extra.flag = true;
                    if self.mobs[idx].extra.ints[2] == 0 {
                        self.mobs[idx].extra.flag = false;
                    }
                } else if now % 20 == 0 {
                    // Check jukebox within 4 blocks
                    let cx = mpos.x.floor() as i32;
                    let cy = mpos.y.floor() as i32;
                    let cz = mpos.z.floor() as i32;
                    let mut jukebox_near = false;
                    for dx in -3..=3 {
                        for dy in -1..=2 {
                            for dz in -3..=3 {
                                let b = self.world.block(cx + dx, cy + dy, cz + dz);
                                if &*self.res.facts().get(b).name == "minecraft:jukebox"
                                    && self
                                        .pack
                                        .assets
                                        .registry
                                        .state(b)
                                        .and_then(|s| s.properties.get("has_record"))
                                        .is_some_and(|v| v == "true")
                                {
                                    jukebox_near = true;
                                }
                            }
                        }
                    }
                    self.mobs[idx].extra.flag = jukebox_near;
                }

                // Flee bright light or players if not breaded & not dancing
                if !breaded
                    && !self.mobs[idx].extra.flag
                    && now % 15 == 0
                    && !self.mobs[idx].ai.mov.has_wanted()
                    && let Some(p) = live_players.iter().find(|p| p.pos.distance_squared(mpos) < 36.0)
                {
                    let away = mpos.subtract(p.pos);
                    let len = (away.x * away.x + away.z * away.z).sqrt().max(0.2);
                    self.mobs[idx].ai.mov.set_wanted(
                        mpos.x + (away.x / len) * 7.0,
                        mpos.y,
                        mpos.z + (away.z / len) * 7.0,
                        1.2,
                    );
                }

                // Egg laying (`timeUntilNextEgg` every 24000-48000 ticks)
                if !is_baby {
                    self.mobs[idx].extra.ints[5] -= 1;
                    if self.mobs[idx].extra.ints[5] <= 0 {
                        drops.push((ItemStack::new("alexsmobs:cockroach_ootheca", 1), mob_at));
                        self.mobs[idx].extra.ints[5] =
                            24000 + self.world.random.next_int_bound(24000).unwrap_or(12000);
                    }
                }
                st.has_maracas = has_maracas;
                st.headless = self.mobs[idx].extra.flag2;
                st.dance = if self.mobs[idx].extra.flag {
                    (st.dance + 1.0).min(5.0)
                } else {
                    (st.dance - 1.0).max(0.0)
                };
                if !self.mobs[idx].on_ground || self.world.random.next_int_bound(200).unwrap_or(1) == 0 {
                    st.wing_flap = 10;
                } else if st.wing_flap > 0 {
                    st.wing_flap -= 1;
                }
            }
            "alexsmobs:blue_jay" => {
                // BreedGoal: adult blue jays in love seek a nearby partner to breed.
                if self.remote.is_none()
                    && !is_baby
                    && self.mobs[idx].extra.in_love > 0
                    && !matched_love_pairs.contains(&mid)
                    && let Some((pid, _, ppos, ..)) = mob_snap.iter().find(|(id, k, pos, baby, _, love, ..)| {
                        *id != mid && k == "alexsmobs:blue_jay" && !baby && *love > 0 && !matched_love_pairs.contains(id) && pos.distance_squared(mpos) < 64.0
                    })
                {
                    if ppos.distance_squared(mpos) < 4.0 {
                        matched_love_pairs.insert(mid);
                        matched_love_pairs.insert(*pid);
                        self.mobs[idx].extra.in_love = 0;
                        bred_babies.push(("alexsmobs:blue_jay", Vec3::new((mpos.x + ppos.x) * 0.5, mpos.y, (mpos.z + ppos.z) * 0.5)));
                        particles_to_spawn.push((ParticleType::Heart, mob_at, [0.0, 0.05, 0.0]));
                    } else {
                        self.mobs[idx].ai.mov.set_wanted(ppos.x, ppos.y, ppos.z, 1.0);
                    }
                }
                if self.mobs[idx].extra.ints[0] > 0 {
                    self.mobs[idx].extra.ints[0] -= 1;
                }
                // Singing highlights all monsters within 64 blocks with `Glowing`!
                if self.mobs[idx].extra.ints[2] > 0 {
                    if self.mobs[idx].extra.ints[2] == 120 {
                        *self.alexs_mobs.blue_jay_blue_time.entry(mid).or_insert(0) = 1200;
                        for other in &mut self.mobs {
                            if other.id != mid
                                && other.alive()
                                && other.category() == "monster"
                                && other.position.distance_squared(mpos) <= 64.0 * 64.0
                            {
                                other.add_effect("minecraft:glowing", 1200, 0);
                            }
                        }
                    }
                    self.mobs[idx].extra.ints[2] -= 1;
                    if self.mobs[idx].extra.ints[2] % 15 == 0 {
                        sounds_to_play.push(("alexsmobs:blue_jay_song", mob_at, 1.0, 1.0));
                    }
                }
                if let Some(bt) = self.alexs_mobs.blue_jay_blue_time.get_mut(&mid) {
                    *bt -= 1;
                    self.mobs[idx].extra.flag2 = *bt > 0;
                    if *bt <= 0 {
                        self.alexs_mobs.blue_jay_blue_time.remove(&mid);
                    }
                }
                // Raccoon bonding & back riding (`ints[4] = bonded_raccoon_id`)
                let bond_id = self.mobs[idx].extra.ints[4] as u32;
                if bond_id != 0 {
                    if let Some((_, _, rpos, ..)) = mob_snap.iter().find(|(id, ..)| *id == bond_id) {
                        if rpos.distance_squared(mpos) < 4.0 && self.mobs[idx].ai.target.is_none() {
                            self.mobs[idx].extra.passenger = true;
                            self.mobs[idx].extra.flag = false;
                            let pos = Vec3::new(rpos.x, rpos.y + 0.58, rpos.z);
                            self.mobs[idx].position = pos;
                            self.mobs[idx].previous = pos;
                            self.mobs[idx].velocity = Vec3::ZERO;
                        } else if !self.mobs[idx].extra.passenger {
                            self.mobs[idx].extra.flag = true;
                            self.mobs[idx].ai.mov.set_wanted(rpos.x, rpos.y + 0.9, rpos.z, 1.15);
                        }
                    } else {
                        self.mobs[idx].extra.ints[4] = 0;
                        self.mobs[idx].extra.passenger = false;
                    }
                }
                if self.mobs[idx].extra.passenger && self.mobs[idx].ai.target.is_some() {
                    self.mobs[idx].extra.passenger = false;
                }
                // Attack tick
                if self.mobs[idx].extra.ints[1] > 0 {
                    if self.mobs[idx].extra.ints[1] == 2
                        && let Some(Who::Mob(tid)) = self.mobs[idx].ai.target
                        && let Some((_, _, tpos, ..)) = mob_snap.iter().find(|(id, ..)| *id == tid)
                        && tpos.distance_squared(mpos) < 2.5
                    {
                        mob_melee_hits.push((mid, tid, 1.0, mpos, None));
                    }
                    self.mobs[idx].extra.ints[1] -= 1;
                } else if let Some(Who::Mob(tid)) = self.mobs[idx].ai.target
                    && let Some((_, _, tpos, ..)) = mob_snap.iter().find(|(id, ..)| *id == tid)
                    && tpos.distance_squared(mpos) < 2.25
                {
                    self.mobs[idx].extra.ints[1] = 5;
                }
                // Gentle air wander
                if !self.mobs[idx].extra.passenger
                    && !self.mobs[idx].ai.mov.has_wanted()
                    && (self.mobs[idx].extra.flag
                        || self.world.random.next_int_bound(35).unwrap_or(1) == 0)
                {
                    let angle = self.world.random.next_float() * std::f32::consts::TAU;
                    let dist = 4.0 + self.world.random.next_float() * 6.0;
                    let ty = mpos.y + if self.mobs[idx].extra.counter2 > 80 { -1.5 } else { 1.5 };
                    self.mobs[idx].extra.flag = true;
                    self.mobs[idx].ai.mov.set_wanted(
                        mpos.x + f64::from(angle.cos() * dist),
                        ty,
                        mpos.z + f64::from(angle.sin() * dist),
                        1.0,
                    );
                }
                st.fly = if self.mobs[idx].extra.flag && !self.mobs[idx].extra.passenger {
                    (st.fly + 1.0).min(5.0)
                } else {
                    (st.fly - 1.0).max(0.0)
                };
                st.is_shiny = self.mobs[idx].extra.variant == 1;
                st.feed_time = self.mobs[idx].extra.ints[0];
                st.sing_time = self.mobs[idx].extra.ints[2];
                st.attack = if self.mobs[idx].extra.ints[1] > 0 {
                    (st.attack + 1.0).min(5.0)
                } else {
                    (st.attack - 1.0).max(0.0)
                };
                let flying = self.mobs[idx].extra.flag && !self.mobs[idx].extra.passenger;
                st.flap = if flying {
                    (st.flap + 0.2).min(1.0)
                } else {
                    (st.flap - 0.2).max(0.0)
                };
                st.bird_pitch = if flying {
                    ((-self.mobs[idx].velocity.y as f32) * 35.0).clamp(-45.0, 45.0)
                } else {
                    0.0
                };
                let target_crest = if self.mobs[idx].ai.target.is_some() {
                    1.0
                } else if bond_id != 0 {
                    0.5
                } else {
                    0.0
                };
                if st.crest < target_crest {
                    st.crest = (st.crest + 0.2).min(target_crest);
                } else if st.crest > target_crest {
                    st.crest = (st.crest - 0.2).max(target_crest);
                }
            }
            "alexsmobs:blobfish" => {
                // Check 10 water blocks overhead (`isDepressurized` check) unless slimed (`flag2`)
                if now % 20 == 0 {
                    let cx = mpos.x.floor() as i32;
                    let cy = (mpos.y + 0.5).floor() as i32;
                    let cz = mpos.z.floor() as i32;
                    let mut water_count = 0;
                    let facts = self.res.facts();
                    for dy in 1..=10 {
                        let b = self.world.block(cx, cy + dy, cz);
                        if facts.get(b).fluid == Fluid::Water {
                            water_count += 1;
                        } else {
                            break;
                        }
                    }
                    self.mobs[idx].extra.flag =
                        !self.mobs[idx].extra.flag2 && (!self.mobs[idx].fluids.in_water || water_count < 10);
                }
                st.depressurized = self.mobs[idx].extra.flag;
                let s_raw = self.mobs[idx].extra.ints[0];
                st.blobfish_scale = if s_raw > 0 { s_raw as f32 / 1000.0 } else { 1.0 };
                if !self.mobs[idx].on_ground && !self.mobs[idx].fluids.in_water {
                    st.squish = (st.squish + 0.2).min(1.0);
                } else {
                    st.squish = (st.squish - 0.1).max(0.0);
                }
            }
            "alexsmobs:crimson_mosquito" => {
                // AvoidEntityGoal: flee `alexsmobs:triops` within 16 blocks at 1.3 speed.
                if self.remote.is_none()
                    && !self.mobs[idx].extra.passenger
                    && let Some((_, _, tpos, ..)) = mob_snap.iter().find(|(_, k, pos, ..)| {
                        k == "alexsmobs:triops" && pos.distance_squared(mpos) < 256.0
                    })
                {
                    let away = mpos.subtract(*tpos);
                    let len = (away.x * away.x + away.z * away.z).sqrt().max(0.2);
                    self.mobs[idx].extra.flag = true;
                    self.mobs[idx].ai.mov.set_wanted(
                        mpos.x + (away.x / len) * 16.0,
                        mpos.y + 1.5,
                        mpos.z + (away.z / len) * 16.0,
                        1.3,
                    );
                }
                // Blood sucking latch (`passenger == true`): drain 2.0 blood damage every 20 ticks up to level 4!
                if self.mobs[idx].extra.passenger {
                    self.mobs[idx].extra.flag = false;
                    let drink_val = {
                        let drink = self.alexs_mobs.mosquito_drink_ticks.entry(mid).or_insert(0);
                        *drink += 1;
                        *drink
                    };
                    if let Some(target) = self.mobs[idx].ai.target {
                        let victim_pos = match target {
                            Who::Mob(tid) => mob_snap
                                .iter()
                                .find(|(id, ..)| *id == tid)
                                .map(|(_, _, p, ..)| (*p, None)),
                            Who::Player => live_players
                                .iter()
                                .find(|p| p.survival)
                                .map(|p| (p.pos, p.conn)),
                        };
                        if let Some((vpos, conn)) = victim_pos {
                            let attach = Vec3::new(vpos.x, vpos.y + 1.2, vpos.z);
                            self.mobs[idx].position = attach;
                            self.mobs[idx].previous = attach;
                            if drink_val % 20 == 0 {
                                match target {
                                    Who::Mob(tid) => {
                                        let is_mungus = mob_snap
                                            .iter()
                                            .find(|(id, ..)| *id == tid)
                                            .is_some_and(|(_, k, ..)| k == "alexsmobs:mungus");
                                        mob_melee_hits.push((
                                            mid,
                                            tid,
                                            if is_mungus { 7.0 } else { 2.0 },
                                            mpos,
                                            None,
                                        ));
                                        if is_mungus && self.mobs[idx].extra.ints[2] == 0 {
                                            self.mobs[idx].extra.ints[2] = 1;
                                            self.trigger_mod_advancement("alexsmobs:mosquito_sick");
                                        }
                                    }
                                    Who::Player => {
                                        player_melee_hits.push((mid, 2.0, mob_at, None, conn))
                                    }
                                }
                                self.mobs[idx].extra.variant =
                                    self.mobs[idx].extra.variant.saturating_add(1).min(4);
                                sounds_to_play.push((
                                    "minecraft:entity.generic.drink",
                                    mob_at,
                                    0.7,
                                    1.2,
                                ));
                            }
                            if self.mobs[idx].extra.variant >= 4 || drink_val > 81 {
                                self.mobs[idx].extra.passenger = false;
                                self.mobs[idx].ai.target = None;
                                self.alexs_mobs.mosquito_drink_ticks.remove(&mid);
                            }
                        } else {
                            self.mobs[idx].extra.passenger = false;
                            self.alexs_mobs.mosquito_drink_ticks.remove(&mid);
                        }
                    } else {
                        self.mobs[idx].extra.passenger = false;
                    }
                } else if let Some(target) = self.mobs[idx].ai.target {
                    let tpos_opt = match target {
                        Who::Mob(tid) => mob_snap
                            .iter()
                            .find(|(id, ..)| *id == tid)
                            .map(|(_, _, p, ..)| *p),
                        Who::Player => live_players
                            .iter()
                            .find(|p| p.survival)
                            .map(|p| p.pos),
                    };
                    if let Some(tpos) = tpos_opt {
                        self.mobs[idx].extra.flag = true;
                        let d2 = tpos.distance_squared(mpos);
                        if d2 < 2.25 && self.mobs[idx].extra.variant < 4 {
                            self.mobs[idx].extra.passenger = true;
                            self.alexs_mobs.mosquito_drink_ticks.insert(mid, 0);
                        } else {
                            self.mobs[idx].ai.mov.set_wanted(tpos.x, tpos.y + 1.0, tpos.z, 1.2);
                        }
                    }
                } else if !self.mobs[idx].ai.mov.has_wanted()
                    && (self.mobs[idx].extra.flag
                        || self.world.random.next_int_bound(25).unwrap_or(1) == 0)
                {
                    let angle = self.world.random.next_float() * std::f32::consts::TAU;
                    let dist = 4.0 + self.world.random.next_float() * 6.0;
                    self.mobs[idx].extra.flag = true;
                    self.mobs[idx].ai.mov.set_wanted(
                        mpos.x + f64::from(angle.cos() * dist),
                        mpos.y + f64::from(self.world.random.next_int_bound(4).unwrap_or(1)) - 1.0,
                        mpos.z + f64::from(angle.sin() * dist),
                        1.0,
                    );
                }

                // Grow scale from 0.2 -> 1.0 when converted from a Fly
                if self.mobs[idx].extra.ints[2] > 0 && self.mobs[idx].extra.ints[2] < 1000 {
                    self.mobs[idx].extra.ints[2] =
                        (self.mobs[idx].extra.ints[2] + 25).min(1000);
                }

                st.fly = if self.mobs[idx].extra.flag && !self.mobs[idx].extra.passenger {
                    (st.fly + 1.0).min(5.0)
                } else {
                    (st.fly - 1.0).max(0.0)
                };
                st.blood_level = i32::from(self.mobs[idx].extra.variant);
                st.from_fly = self.mobs[idx].extra.flag2;
                st.sick = (self.mobs[idx].extra.ints[1] & 2) != 0;
                st.shoot = if self.mobs[idx].extra.ints[0] != 0 {
                    (st.shoot + 1.0).min(5.0)
                } else {
                    (st.shoot - 1.0).max(0.0)
                };
            }
            _ => {}
        }

        horizon_client::mobs::citadel::set_anim_progress(mid, st);
    }

    /// Client-side animation mirror for Pack 1 mobs on remote LAN clients.
    pub(super) fn tick_pack1_mob_client(&self, m: &Mob, st: &mut AnimProgress) {
        match m.kind.id.as_str() {
            "alexsmobs:rattlesnake" => {
                st.curl = if m.extra.flag { (st.curl + 1.0).min(5.0) } else { (st.curl - 1.0).max(0.0) };
                st.rattling = m.extra.flag2;
                st.bite_tick = m.extra.ints[1];
                st.tongue_ticks = m.extra.ints[2];
            }
            "alexsmobs:fly" => {
                st.fly = if m.extra.flag { (st.fly + 1.0).min(5.0) } else { (st.fly - 1.0).max(0.0) };
                st.in_nether = m.extra.ints[2] != 0;
            }
            "alexsmobs:raccoon" => {
                st.sit = if m.extra.sitting { (st.sit + 1.0).min(5.0) } else { (st.sit - 1.0).max(0.0) };
                st.wash = if m.extra.flag { (st.wash + 1.0).min(5.0) } else { (st.wash - 1.0).max(0.0) };
                st.beg = if m.extra.flag2 { (st.beg + 1.0).min(5.0) } else { (st.beg - 1.0).max(0.0) };
                st.stand = if m.extra.ints[0] != 0 { (st.stand + 1.0).min(5.0) } else { (st.stand - 1.0).max(0.0) };
                st.bite_tick = m.extra.ints[1];
                st.carpet_color = if m.extra.variant > 0 { i32::from(m.extra.variant - 1) } else { -1 };
                st.is_rigby = m.custom_name.as_deref().is_some_and(|n| n.eq_ignore_ascii_case("rigby"));
                st.dark_eyes = true;
            }
            "alexsmobs:bald_eagle" => {
                let sit_flag = m.extra.sitting || m.extra.passenger;
                st.sit = if sit_flag { (st.sit + 1.0).min(5.0) } else { (st.sit - 1.0).max(0.0) };
                st.fly = if m.extra.flag && !sit_flag { (st.fly + 1.0).min(5.0) } else { (st.fly - 1.0).max(0.0) };
                st.tackle = if (m.extra.ints[0] & 1) != 0 { (st.tackle + 1.0).min(5.0) } else { (st.tackle - 1.0).max(0.0) };
                st.has_cap = m.extra.flag2;
                st.bird_pitch = m.extra.ints[2] as f32 / 100.0;
                st.flap = if m.extra.flag && !sit_flag {
                    (st.flap + 0.2).min(1.0)
                } else {
                    (st.flap - 0.2).max(0.0)
                };
                st.attack = if m.extra.ints[1] > 0 { (st.attack + 1.0).min(5.0) } else { (st.attack - 1.0).max(0.0) };
            }
            "alexsmobs:jerboa" => {
                st.sleep = if m.extra.sitting { (st.sleep + 1.0).min(5.0) } else { (st.sleep - 1.0).max(0.0) };
                st.beg = if m.extra.flag { (st.beg + 1.0).min(5.0) } else { (st.beg - 1.0).max(0.0) };
                if m.extra.flag2 {
                    st.jump = (st.jump + 1.0).min(5.0);
                    st.rebound = 0.0;
                } else {
                    if st.jump > 0.5 && m.on_ground {
                        st.rebound = (st.rebound + 1.0).min(5.0);
                    } else {
                        st.rebound = (st.rebound - 1.0).max(0.0);
                    }
                    st.jump = (st.jump - 1.0).max(0.0);
                }
            }
            "alexsmobs:cockroach" => {
                st.has_maracas = (m.extra.variant & 1) != 0;
                st.headless = m.extra.flag2;
                st.dance = if m.extra.flag { (st.dance + 1.0).min(5.0) } else { (st.dance - 1.0).max(0.0) };
                if !m.on_ground { st.wing_flap = 10; } else if st.wing_flap > 0 { st.wing_flap -= 1; }
            }
            "alexsmobs:blue_jay" => {
                let flying = m.extra.flag && !m.extra.passenger;
                st.fly = if flying { (st.fly + 1.0).min(5.0) } else { (st.fly - 1.0).max(0.0) };
                st.flap = if flying { (st.flap + 0.2).min(1.0) } else { (st.flap - 0.2).max(0.0) };
                st.bird_pitch = if flying { ((-m.velocity.y as f32) * 35.0).clamp(-45.0, 45.0) } else { 0.0 };
                let target_crest = if m.extra.ints[4] != 0 { 0.5 } else if m.extra.ints[1] > 0 { 1.0 } else { 0.0 };
                if st.crest < target_crest {
                    st.crest = (st.crest + 0.2).min(target_crest);
                } else if st.crest > target_crest {
                    st.crest = (st.crest - 0.2).max(target_crest);
                }
                st.is_shiny = m.extra.variant == 1;
                st.feed_time = m.extra.ints[0];
                st.sing_time = m.extra.ints[2];
                st.attack = if m.extra.ints[1] > 0 { (st.attack + 1.0).min(5.0) } else { (st.attack - 1.0).max(0.0) };
            }
            "alexsmobs:blobfish" => {
                st.depressurized = m.extra.flag;
                st.blobfish_scale = if m.extra.ints[0] > 0 { m.extra.ints[0] as f32 / 1000.0 } else { 1.0 };
                if !m.on_ground && !m.fluids.in_water {
                    st.squish = (st.squish + 0.2).min(1.0);
                } else {
                    st.squish = (st.squish - 0.1).max(0.0);
                }
            }
            "alexsmobs:crimson_mosquito" => {
                st.fly = if m.extra.flag && !m.extra.passenger { (st.fly + 1.0).min(5.0) } else { (st.fly - 1.0).max(0.0) };
                st.blood_level = i32::from(m.extra.variant);
                st.from_fly = m.extra.flag2;
                st.sick = (m.extra.ints[1] & 2) != 0;
                st.shoot = if m.extra.ints[0] != 0 { (st.shoot + 1.0).min(5.0) } else { (st.shoot - 1.0).max(0.0) };
            }
            _ => {}
        }
    }
}
