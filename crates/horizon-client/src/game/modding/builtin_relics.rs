//! Native in-engine implementation of Relics mod for Absolute Minecraft.
//! Hooks into Curios (30 slots) for all 28 Relics items, Spatial Sign warp,
//! Infinity Ham, Relic Experience Bottle, and passive/active relic effects.

use super::*;
use crate::game::{Dim, Fluid, Game, Hit};
use horizon_client::effects::EffectInstance;
use horizon_client::items::ItemStack;
use horizon_client::particles::ParticleType;

use std::collections::HashMap;

#[derive(Default)]
pub(crate) struct RelicsState {
    pub spatial_anchor: Option<[f64; 3]>,
    pub progress: HashMap<String, super::builtin_relics_ui::RelicProgress>,
    pub ui: super::builtin_relics_ui::RelicUiState,
    pub roller_skate_ticks: i32,
}

impl Game<'_> {
    pub(crate) fn try_use_relics_item(
        &mut self,
        _block_hit: Option<&Hit>,
        stack: &ItemStack,
    ) -> crate::Result<bool> {
        // Sneak + Use on any Relic/Artifact opens the Relics 1.21+ Description & Research UI!
        if self.keys.held(Mapping::Sneak)
            && (stack.item.starts_with("relics:")
                || stack.item.starts_with("artifacts:")
                || stack.item.starts_with("ramcompat:"))
            && !matches!(
                &*stack.item,
                "relics:relic_experience_bottle"
                    | "relics:spatial_sign"
                    | "relics:clot_of_time"
                    | "artifacts:mimic_spawn_egg"
            )
        {
            self.ensure_curios_loaded();
            self.curios.open = true;
            self.open_relic_ui(&stack.item);
            self.screen = crate::game::Screen::Inventory;
            return Ok(true);
        }
        if &*stack.item == "relics:infinity_ham" {
            if self.cooldowns.is_on_cooldown("relics:infinity_ham") {
                return Ok(true);
            }
            let mut pat = None;
            if let Some(p) = self.player.as_mut() {
                p.health.food.food = (p.health.food.food + 8).min(20);
                p.health.food.saturation =
                    (p.health.food.saturation + 12.8).min(p.health.food.food as f32);
                pat = Some([p.position.x, p.position.y + 1.0, p.position.z]);
            }
            self.add_cooldown("relics:infinity_ham".into(), 240);
            if let Some(at) = pat {
                self.emit_sound("minecraft:entity.player.burp", at, 0.7, 1.0);
            }
            self.swing_arm();
            return Ok(true);
        }

        if &*stack.item == "relics:relic_experience_bottle" {
            if let Some(p) = self.player.as_ref() {
                let at = [p.position.x, p.position.y + 0.8, p.position.z];
                self.spawn_orbs(at, 45);
                self.emit_sound("minecraft:entity.experience_orb.pickup", at, 0.9, 1.0);
            }
            let equipped: Vec<String> = self
                .curios
                .slots
                .iter()
                .filter_map(|s| s.as_ref().map(|st| st.item.to_string()))
                .filter(|id| id.starts_with("artifacts:") || id.starts_with("relics:"))
                .collect();
            for id in equipped {
                self.add_relic_xp(&id, 150);
            }
            if !self.creative {
                self.consume_held();
            }
            self.swing_arm();
            return Ok(true);
        }

        if matches!(&*stack.item, "relics:spatial_sign" | "relics:clot_of_time") {
            if self.cooldowns.is_on_cooldown("relics:spatial_sign") {
                return Ok(true);
            }
            let sneaking = self.keys.held(Mapping::Sneak);
            if sneaking || self.relics.spatial_anchor.is_none() {
                if let Some(p) = self.player.as_ref() {
                    let at = [p.position.x, p.position.y, p.position.z];
                    self.relics.spatial_anchor = Some(at);
                    self.emit_sound("minecraft:block.respawn_anchor.set_spawn", at, 0.9, 1.1);
                    self.spawn_mob_particles(ParticleType::Portal, at, 0.5, 16);
                }
            } else if let Some([ax, ay, az]) = self.relics.spatial_anchor {
                if let Some(p) = self.player.as_mut() {
                    p.position = Vec3::new(ax, ay, az);
                    p.velocity = Vec3::ZERO;
                }
                self.emit_sound("minecraft:entity.enderman.teleport", [ax, ay, az], 1.0, 1.0);
                self.spawn_mob_particles(ParticleType::Portal, [ax, ay + 1.0, az], 0.7, 24);
                self.add_cooldown("relics:spatial_sign".into(), 100);
            }
            self.swing_arm();
            return Ok(true);
        }

        if &*stack.item == "relics:chorus_staff" {
            if self.cooldowns.is_on_cooldown("relics:chorus_staff") {
                return Ok(true);
            }
            let mult = self
                .relic_ability_multiplier("relics:chorus_staff", "blink")
                .max(1.0);
            if let Some(p) = self.player.as_mut() {
                let yaw = p.yaw.to_radians();
                let pitch = p.pitch.to_radians();
                let dist = 12.0 * f64::from(mult);
                let dx = f64::from(-yaw.sin() * pitch.cos()) * dist;
                let dy = f64::from(-pitch.sin()) * dist;
                let dz = f64::from(yaw.cos() * pitch.cos()) * dist;
                let target = Vec3::new(
                    p.position.x + dx,
                    (p.position.y + dy).max(-60.0),
                    p.position.z + dz,
                );
                p.position = target;
                p.velocity = Vec3::ZERO;
                let at = [target.x, target.y + 1.0, target.z];
                self.emit_sound("minecraft:item.chorus_fruit.teleport", at, 1.0, 1.0);
                self.spawn_mob_particles(ParticleType::Portal, at, 0.8, 24);
            }
            self.add_cooldown("relics:chorus_staff".into(), 60);
            self.grant_relic_xp_full("relics:chorus_staff", 15);
            self.swing_arm();
            return Ok(true);
        }

        if &*stack.item == "relics:rider_flute" {
            if self.cooldowns.is_on_cooldown("relics:rider_flute") {
                return Ok(true);
            }
            if let Some(p) = self.player.as_ref() {
                let ppos = p.position;
                let mut summoned = false;
                for m in &mut self.mobs {
                    if m.alive()
                        && !m.removed
                        && m.extra.tame
                        && matches!(
                            m.kind.id.as_str(),
                            "minecraft:horse" | "minecraft:donkey" | "minecraft:mule"
                        )
                    {
                        m.position = Vec3::new(ppos.x + 1.2, ppos.y, ppos.z + 1.2);
                        summoned = true;
                        break;
                    }
                }
                if !summoned {
                    let _ = self.spawn_alexs_mob_at(
                        "minecraft:horse",
                        Vec3::new(ppos.x + 1.2, ppos.y, ppos.z + 1.2),
                        false,
                    );
                }
                self.emit_sound(
                    "minecraft:item.goat_horn.sound.0",
                    [ppos.x, ppos.y + 1.0, ppos.z],
                    1.0,
                    1.2,
                );
            }
            self.add_cooldown("relics:rider_flute".into(), 120);
            self.grant_relic_xp_full("relics:rider_flute", 15);
            self.swing_arm();
            return Ok(true);
        }

        if &*stack.item == "relics:sphere_of_self_sacrifice" {
            if self
                .cooldowns
                .is_on_cooldown("relics:sphere_of_self_sacrifice")
            {
                return Ok(true);
            }
            self.potions
                .effects
                .add(EffectInstance::new("absorption", 200, 1).with_flags(false, false));
            self.potions
                .effects
                .add(EffectInstance::new("resistance", 160, 1).with_flags(false, false));
            self.add_cooldown("relics:sphere_of_self_sacrifice".into(), 240);
            self.grant_relic_xp_full("relics:sphere_of_self_sacrifice", 15);
            self.swing_arm();
            return Ok(true);
        }

        // Quick-equip any wearable Relic into an empty Curios slot on right-click
        if (stack.item.starts_with("relics:") || stack.item.starts_with("ramcompat:"))
            && !matches!(
                &*stack.item,
                "relics:golden_tooth"
                    | "relics:pet_bone"
                    | "relics:raw_meatball"
                    | "relics:cooked_meatball"
            )
        {
            self.ensure_curios_loaded();
            if let Some(empty_idx) = self.curios.slots.iter().position(|s| s.is_none()) {
                let mut eq = stack.clone();
                eq.count = 1;
                self.curios.slots[empty_idx] = Some(eq);
                self.save_curios_to_disk();
                if !self.creative {
                    self.consume_held();
                }
                if let Some(p) = self.player.as_ref() {
                    let at = [p.position.x, p.position.y + 1.0, p.position.z];
                    self.emit_sound("minecraft:item.armor.equip_generic", at, 0.8, 1.15);
                }
                self.swing_arm();
                return Ok(true);
            }
        }

        Ok(false)
    }

    pub(crate) fn tick_relics(&mut self) -> crate::Result<()> {
        let Some(p) = self.player.as_ref() else {
            return Ok(());
        };
        let ppos = p.position;
        let on_ground = p.ground.on_ground;
        let cur_hp = p.health.health();
        let sneaking = self.keys.held(Mapping::Sneak);
        let jumping = self.keys.held(Mapping::Jump);
        let sprinting = self.keys.held(Mapping::Sprint);

        let bx = ppos.x.floor() as i32;
        let by = ppos.y.floor() as i32;
        let bz = ppos.z.floor() as i32;
        let feet_fluid = self.res.facts().get(self.world.block(bx, by, bz)).fluid;
        let below_fluid = self
            .res
            .facts()
            .get(self.world.block(bx, (ppos.y - 0.2).floor() as i32, bz))
            .fluid;
        let below_name = self
            .res
            .facts()
            .get(self.world.block(bx, (ppos.y - 0.2).floor() as i32, bz))
            .name
            .clone();
        let in_water = feet_fluid == Fluid::Water;

        if self.has_curio("relics:amphibian_boot") {
            self.potions
                .effects
                .add(EffectInstance::new("water_breathing", 25, 0).with_flags(false, false));
            if in_water {
                self.potions
                    .effects
                    .add(EffectInstance::new("dolphins_grace", 25, 0).with_flags(false, false));
            }
        }
        if self.has_curio("relics:drowned_belt") && in_water {
            self.potions
                .effects
                .add(EffectInstance::new("conduit_power", 25, 0).with_flags(false, false));
            self.potions
                .effects
                .add(EffectInstance::new("dolphins_grace", 25, 0).with_flags(false, false));
        }
        if self.has_curio("relics:aqua_walker")
            && sprinting
            && !sneaking
            && below_fluid == Fluid::Water
        {
            if let Some(pl) = self.player.as_mut() {
                if pl.velocity.y < 0.0 {
                    pl.velocity.y = 0.0;
                }
                pl.ground.on_ground = true;
            }
        }
        if self.has_curio("relics:magma_walker") && below_fluid == Fluid::Lava {
            self.potions
                .effects
                .add(EffectInstance::new("fire_resistance", 40, 0).with_flags(false, false));
            if let Some(pl) = self.player.as_mut() {
                if pl.velocity.y < 0.0 {
                    pl.velocity.y = 0.0;
                }
                pl.ground.on_ground = true;
            }
        }
        if self.has_curio("relics:bastion_ring") && self.dim == Dim::Nether {
            self.potions
                .effects
                .add(EffectInstance::new("fire_resistance", 40, 0).with_flags(false, false));
            self.potions
                .effects
                .add(EffectInstance::new("strength", 40, 0).with_flags(false, false));
        }
        if self.has_curio("relics:blazing_flask") {
            self.potions
                .effects
                .add(EffectInstance::new("fire_resistance", 25, 0).with_flags(false, false));
        }
        if self.has_curio("relics:chorus_inhibitor") && !on_ground {
            self.potions
                .effects
                .add(EffectInstance::new("slow_falling", 15, 0).with_flags(false, false));
        }
        if self.has_curio("relics:elytra_booster") && !on_ground && sneaking && jumping {
            if let Some(pl) = self.player.as_mut() {
                let yaw = pl.yaw.to_radians();
                pl.velocity.x += f64::from(-yaw.sin()) * 0.08;
                pl.velocity.z += f64::from(yaw.cos()) * 0.08;
                pl.velocity.y = (pl.velocity.y + 0.06).min(0.45);
            }
            self.spawn_mob_particles(ParticleType::Flame, [ppos.x, ppos.y, ppos.z], 0.25, 3);
        }
        if self.has_curio("relics:enders_hand") {
            for item in &mut self.dropped {
                let dx = ppos.x - item.position.x;
                let dy = (ppos.y + 0.75) - item.position.y;
                let dz = ppos.z - item.position.z;
                let d2 = dx * dx + dy * dy + dz * dz;
                if d2 > 0.25 && d2 < 100.0 {
                    let inv = 0.14 / d2.sqrt();
                    item.velocity.x += dx * inv;
                    item.velocity.y += dy * inv;
                    item.velocity.z += dz * inv;
                }
            }
        }
        if self.has_curio("relics:holy_locket") && (self.world.game_time % 60 == 0) {
            self.potions
                .effects
                .add(EffectInstance::new("regeneration", 40, 0).with_flags(false, false));
        }
        if self.has_curio("relics:hunter_belt") {
            self.potions
                .effects
                .add(EffectInstance::new("strength", 25, 0).with_flags(false, false));
            self.potions
                .effects
                .add(EffectInstance::new("luck", 25, 0).with_flags(false, false));
        }
        if (self.has_curio("relics:ice_skates") || self.has_curio("relics:ice_breaker"))
            && (below_name.contains("ice") || below_name.contains("snow"))
        {
            self.potions
                .effects
                .add(EffectInstance::new("speed", 25, 2).with_flags(false, false));
        }
        if self.has_curio("relics:jellyfish_necklace") {
            self.potions
                .effects
                .add(EffectInstance::new("health_boost", 25, 0).with_flags(false, false));
            if in_water && (self.world.game_time % 40 == 0) {
                if let Some(pl) = self.player.as_mut() {
                    let max_hp = pl.attribute("minecraft:max_health").unwrap_or(20.0) as f32;
                    let next = (pl.health.health() + 1.0).min(max_hp);
                    let _ = pl.set_health(next, false);
                }
            }
        }
        if self.has_curio("relics:midnight_robe") || self.has_curio("relics:midnight_mantle") {
            let tod = self.world.day_time % 24000;
            if tod >= 13000 {
                if self.relic_ability_multiplier("relics:midnight_mantle", "invisibility") > 0.0
                    || self.has_curio("relics:midnight_robe")
                {
                    self.potions
                        .effects
                        .add(EffectInstance::new("invisibility", 25, 0).with_flags(false, false));
                    self.potions
                        .effects
                        .add(EffectInstance::new("speed", 25, 0).with_flags(false, false));
                }
            }
        }
        if self.has_curio("relics:leafy_mantle") {
            if self.relic_ability_multiplier("relics:leafy_mantle", "camouflage") > 0.0 && sneaking
            {
                self.potions
                    .effects
                    .add(EffectInstance::new("invisibility", 25, 0).with_flags(false, false));
            }
            if self.relic_ability_multiplier("relics:leafy_mantle", "revival") > 0.0
                && (self.world.game_time % 80 == 0)
            {
                self.potions
                    .effects
                    .add(EffectInstance::new("regeneration", 40, 0).with_flags(false, false));
            }
        }
        if self.has_curio("relics:ghostly_mantle")
            && self.relic_ability_multiplier("relics:ghostly_mantle", "fog") > 0.0
        {
            self.potions
                .effects
                .add(EffectInstance::new("night_vision", 240, 0).with_flags(false, false));
            if sneaking {
                self.potions
                    .effects
                    .add(EffectInstance::new("invisibility", 25, 0).with_flags(false, false));
            }
        }
        if self.has_curio("relics:glitchy_mantle")
            && self.relic_ability_multiplier("relics:glitchy_mantle", "distortion") > 0.0
        {
            self.potions
                .effects
                .add(EffectInstance::new("speed", 25, 0).with_flags(false, false));
        }
        if self.has_curio("relics:kinetic_belt") && !on_ground && sneaking && jumping {
            let mult = self
                .relic_ability_multiplier("relics:kinetic_belt", "gliding")
                .max(0.8);
            if let Some(pl) = self.player.as_mut() {
                let yaw = pl.yaw.to_radians();
                pl.velocity.x += f64::from(-yaw.sin()) * 0.07 * f64::from(mult);
                pl.velocity.z += f64::from(yaw.cos()) * 0.07 * f64::from(mult);
                pl.velocity.y = (pl.velocity.y + 0.05).min(0.45);
            }
        }
        if self.has_curio("relics:piglin_mask") {
            for m in &mut self.mobs {
                if m.alive()
                    && !m.removed
                    && m.kind.id == "minecraft:piglin"
                    && m.distance_sqr(ppos) < 256.0
                {
                    m.ai.target = None;
                }
            }
        }
        if self.has_curio("relics:chef_hat") {
            self.potions
                .effects
                .add(EffectInstance::new("saturation", 25, 0).with_flags(false, false));
        }
        if self.has_curio("relics:experience_disperser") && (self.world.game_time % 40 == 0) {
            let equipped: Vec<String> = self
                .curios
                .slots
                .iter()
                .filter_map(|s| s.as_ref().map(|st| st.item.to_string()))
                .filter(|id| id.starts_with("relics:") || id.starts_with("artifacts:"))
                .collect();
            for id in equipped {
                self.grant_relic_xp_full(&id, 2);
            }
        }
        if self.has_curio("relics:shield_of_retaliation") {
            self.potions
                .effects
                .add(EffectInstance::new("resistance", 25, 0).with_flags(false, false));
        }
        if self.has_curio("relics:astral_satchel") {
            for item in &mut self.dropped {
                let dx = ppos.x - item.position.x;
                let dy = (ppos.y + 0.75) - item.position.y;
                let dz = ppos.z - item.position.z;
                let d2 = dx * dx + dy * dy + dz * dz;
                if d2 > 0.25 && d2 < 100.0 {
                    let inv = 0.14 / d2.sqrt();
                    item.velocity.x += dx * inv;
                    item.velocity.y += dy * inv;
                    item.velocity.z += dz * inv;
                }
            }
        }
        if self.has_curio("relics:rage_glove") && cur_hp < 12.0 {
            self.potions
                .effects
                .add(EffectInstance::new("strength", 25, 1).with_flags(false, false));
        }
        if self.has_curio("relics:reflection_necklace")
            || self.has_curio("relics:reflective_necklace")
        {
            self.potions
                .effects
                .add(EffectInstance::new("resistance", 25, 0).with_flags(false, false));
        }
        if self.has_curio("relics:roller_skates") || self.has_curio("relics:roller_skate") {
            if sprinting && on_ground && !in_water {
                self.relics.roller_skate_ticks = (self.relics.roller_skate_ticks + 1).min(100);
                let amp = if self.relics.roller_skate_ticks >= 60 {
                    1
                } else {
                    0
                };
                self.potions
                    .effects
                    .add(EffectInstance::new("speed", 15, amp).with_flags(false, false));
                if self.world.game_time % 20 == 0 {
                    self.grant_relic_xp_full("relics:roller_skate", 1);
                }
            } else {
                self.relics.roller_skate_ticks = (self.relics.roller_skate_ticks - 2).max(0);
            }
        } else {
            self.relics.roller_skate_ticks = 0;
        }
        if self.has_curio("relics:cut_glass_boot")
            && (below_name.contains("ice") || below_name.contains("snow"))
        {
            self.potions
                .effects
                .add(EffectInstance::new("speed", 25, 2).with_flags(false, false));
        }
        if self.has_curio("relics:hunting_belt") || self.has_curio("relics:hunter_belt") {
            let pets = self
                .mobs
                .iter()
                .filter(|m| m.alive() && !m.removed && m.extra.tame && m.distance_sqr(ppos) <= 25.0)
                .count();
            if pets > 0 {
                let amp = (pets as i32 - 1).min(2);
                self.potions
                    .effects
                    .add(EffectInstance::new("resistance", 25, amp).with_flags(false, false));
            }
        }
        if self.has_curio("relics:shadow_glaive") {
            self.potions
                .effects
                .add(EffectInstance::new("night_vision", 240, 0).with_flags(false, false));
        }
        if self.has_curio("relics:springy_boot") {
            let fall = self.player.as_ref().map_or(0.0, |pl| pl.fall_distance);
            if on_ground && fall >= 3.0 && !sneaking {
                let bounce_y = (fall * 0.14).clamp(0.42, 0.95);
                if let Some(pl) = self.player.as_mut() {
                    pl.velocity.y = bounce_y;
                    pl.fall_distance = 0.0;
                }
                self.spawn_mob_particles(ParticleType::Cloud, [ppos.x, ppos.y, ppos.z], 0.5, 12);
                self.emit_sound(
                    "minecraft:entity.slime.jump",
                    [ppos.x, ppos.y, ppos.z],
                    0.8,
                    1.2,
                );
            }
        }
        if self.has_curio("relics:wool_mitten") {
            self.potions
                .effects
                .add(EffectInstance::new("haste", 25, 0).with_flags(false, false));
        }
        if self.has_curio("relics:leather_belt") {
            self.potions
                .effects
                .add(EffectInstance::new("speed", 25, 0).with_flags(false, false));
        }
        if self.has_curio("ramcompat:frost_robe") {
            if let Some(pl) = self.player.as_mut() {
                pl.ticks_frozen = 0;
            }
        }
        if self.has_curio("ramcompat:tendon_lump") {
            let mult = self
                .relic_ability_multiplier("ramcompat:tendon_lump", "tendon")
                .max(1.0);
            let cd = (240.0 / mult).round().clamp(100.0, 300.0) as i64;
            if self.world.game_time % cd == 0 {
                let range2 = (4.0 * f64::from(mult)).powi(2).min(64.0);
                let target_idx = self
                    .mobs
                    .iter()
                    .enumerate()
                    .find(|(_, m)| {
                        m.alive()
                            && !m.removed
                            && m.kind.category == "monster"
                            && m.distance_sqr(ppos) <= range2
                    })
                    .map(|(i, _)| i);
                if let Some(idx) = target_idx {
                    let pos = self.mobs[idx].position;
                    let dmg = 3.0 * mult.min(2.0);
                    let source = horizon_client::mobs::Damage::of(
                        horizon_client::mobs::DamageKind::MobAttack,
                    );
                    let _ = self.hurt_by_player(idx, dmg, source);
                    self.spawn_mob_particles(
                        ParticleType::Crit,
                        [pos.x, pos.y + 1.0, pos.z],
                        0.4,
                        10,
                    );
                    self.grant_relic_xp_full("ramcompat:tendon_lump", 5);
                }
            }
        }

        Ok(())
    }

    /// Relics outgoing melee damage modifiers (`RingOfTheSevenDeadlySins`: Pride & Envy).
    pub(in crate::game) fn relics_melee_damage_bonus(&self, mob_index: usize, base: f32) -> f32 {
        if mob_index >= self.mobs.len() || !self.has_curio("relics:ring_of_the_seven_deadly_sins") {
            return 0.0;
        }
        let Some(p) = self.player.as_ref() else {
            return 0.0;
        };
        let m = &self.mobs[mob_index];
        let mut bonus = 0.0;
        // Pride: height advantage
        let dy = (p.position.y - m.position.y).max(0.0) as f32;
        if dy > 0.5 {
            let mult = 0.05
                * self
                    .relic_ability_multiplier("relics:ring_of_the_seven_deadly_sins", "pride")
                    .max(1.0);
            bonus += base * (dy * mult).min(0.50);
        }
        // Envy: target has more HP than player
        let p_hp = p.health.health();
        if m.health > p_hp {
            let gap = (m.health - p_hp).min(40.0);
            bonus += base * (gap * 0.015);
        }
        bonus
    }

    /// Relics pre-damage checks (`SpringyBoot` fall negation).
    pub(in crate::game) fn relics_cancel_player_hurt(&self, damage_type: &str) -> bool {
        damage_type == "minecraft:fall" && self.has_curio("relics:springy_boot")
    }

    /// Relics post-hurt hooks (`ReflectiveNecklace`, `JellyfishNecklace` shockwave).
    pub(in crate::game) fn on_relics_player_hurt(&mut self, attacker_id: Option<u32>, dealt: f32) {
        if dealt < 1.0 {
            return;
        }
        if (self.has_curio("relics:reflective_necklace")
            || self.has_curio("relics:reflection_necklace"))
            && let Some(aid) = attacker_id
            && let Some(idx) = self.mobs.iter().position(|m| m.id == aid)
        {
            let chance = 0.25_f32.min(
                0.15 * self
                    .relic_ability_multiplier("relics:reflective_necklace", "reflection")
                    .max(1.0),
            );
            if self.world.random.next_float() < chance {
                let orb_dmg = (dealt * 0.40).max(1.0);
                let pos = self.mobs[idx].position;
                let source =
                    horizon_client::mobs::Damage::of(horizon_client::mobs::DamageKind::Magic);
                let _ = self.hurt_by_player(idx, orb_dmg, source);
                self.mobs[idx].add_effect("minecraft:slowness", 10, 4);
                self.spawn_mob_particles(
                    ParticleType::Portal,
                    [pos.x, pos.y + 1.0, pos.z],
                    0.4,
                    12,
                );
                self.grant_relic_xp_full("relics:reflective_necklace", 5);
            }
        }

        if self.has_curio("relics:jellyfish_necklace")
            && !self.cooldowns.is_on_cooldown("relics:jellyfish_necklace")
            && let Some(p) = self.player.as_ref()
        {
            let ppos = p.position;
            let targets: Vec<usize> = self
                .mobs
                .iter()
                .enumerate()
                .filter(|(_, m)| m.alive() && !m.removed && m.distance_sqr(ppos) <= 12.25)
                .map(|(i, _)| i)
                .collect();
            if !targets.is_empty() {
                for idx in targets {
                    let source =
                        horizon_client::mobs::Damage::of(horizon_client::mobs::DamageKind::Magic);
                    let _ = self.hurt_by_player(idx, 3.0, source);
                }
                self.spawn_mob_particles(
                    ParticleType::ElectricSpark,
                    [ppos.x, ppos.y + 0.8, ppos.z],
                    1.5,
                    20,
                );
                self.add_cooldown("relics:jellyfish_necklace".into(), 60 * 20);
                self.grant_relic_xp_full("relics:jellyfish_necklace", 5);
            }
        }
        if self.has_curio("ramcompat:frost_robe")
            && let Some(aid) = attacker_id
            && let Some(idx) = self.mobs.iter().position(|m| m.id == aid)
        {
            let freeze_chance = 0.15_f32
                * self
                    .relic_ability_multiplier("ramcompat:frost_robe", "freeze")
                    .max(1.0);
            if self.world.random.next_float() < freeze_chance.min(0.5) {
                self.mobs[idx].add_effect("minecraft:slowness", 20, 2);
                let pos = self.mobs[idx].position;
                self.spawn_mob_particles(
                    ParticleType::Snowflake,
                    [pos.x, pos.y + 1.0, pos.z],
                    0.4,
                    12,
                );
                self.grant_relic_xp_full("ramcompat:frost_robe", 5);
            }
        }

        if self.has_curio("ramcompat:stink_gland")
            && !self.cooldowns.is_on_cooldown("ramcompat:stink_gland")
            && let Some(p) = self.player.as_ref()
        {
            let ppos = p.position;
            let mult = self
                .relic_ability_multiplier("ramcompat:stink_gland", "defense")
                .max(1.0);
            let r2 = (2.5 * f64::from(mult)).powi(2).min(36.0);
            let mut hit_any = false;
            for m in &mut self.mobs {
                if m.alive() && !m.removed && m.distance_sqr(ppos) <= r2 {
                    m.ai.target = None;
                    m.add_effect("minecraft:poison", 60, 0);
                    hit_any = true;
                }
            }
            if hit_any {
                self.spawn_mob_particles(
                    ParticleType::Cloud,
                    [ppos.x, ppos.y + 0.6, ppos.z],
                    1.2,
                    16,
                );
                self.emit_sound(
                    "minecraft:entity.puffer_fish.blow_up",
                    [ppos.x, ppos.y, ppos.z],
                    0.8,
                    0.7,
                );
                self.add_cooldown("ramcompat:stink_gland".into(), 15 * 20);
                self.grant_relic_xp_full("ramcompat:stink_gland", 5);
            }
        }
    }
}
