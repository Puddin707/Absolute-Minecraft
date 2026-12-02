use super::*;
use crate::game::builtin_alexs_mobs::LivePlayerInfo;
use horizon_client::effects::EffectInstance;
use horizon_client::mobs::citadel::{self, AnimProgress};
use horizon_client::mobs::{Damage, DamageKind, Who};
use horizon_client::particles::ParticleType;
use std::collections::HashMap;

#[derive(Default)]
pub(crate) struct ArchiesDinosaursState {
    pub(crate) anim: HashMap<u32, AnimProgress>,
    pub(crate) last_spawn_tick: i64,
    pub(crate) roar_cooldown: HashMap<u32, u16>,
}

impl Game<'_> {
    /// Right-click item handling for Archie's Dinosaurs (`ec_ad:lushsaur_spawn_egg`, `ec_ad:lush_mace`).
    pub(crate) fn try_use_archies_dinosaurs_item(
        &mut self,
        block_hit: Option<&Hit>,
        stack: &ItemStack,
    ) -> crate::Result<bool> {
        if &*stack.item == "ec_ad:lush_mace" {
            if self.cooldowns.is_on_cooldown("ec_ad:lush_mace") {
                return Ok(true);
            }
            let Some(p) = self.player.as_ref() else {
                return Ok(false);
            };
            let ppos = p.position;
            let r = p.yaw.to_radians();
            let look = (-f64::from(r.sin()), f64::from(r.cos()));
            let pat = [ppos.x, ppos.y + 1.0, ppos.z];
            self.add_cooldown("ec_ad:lush_mace".into(), 600);
            self.emit_sound("ec_ad:item.lushsaur_mace.spin", pat, 3.0, 1.0);
            self.spawn_mob_particles(ParticleType::SweepAttack, pat, 1.8, 12);
            self.swing_arm();
            self.award_stat("used", "ec_ad:lush_mace", 1);

            if self.remote.is_none() {
                let owner = self
                    .collect_live_players()
                    .first()
                    .map(|lp| lp.uuid)
                    .or(self.level.player_uuid);
                let mut targets: Vec<(u32, f64, f64)> = Vec::new();
                for m in &self.mobs {
                    if !m.alive() || m.removed {
                        continue;
                    }
                    if m.extra.tame && m.extra.owner.is_some() && m.extra.owner == owner {
                        continue;
                    }
                    let dx = m.position.x - ppos.x;
                    let dy = m.position.y - ppos.y;
                    let dz = m.position.z - ppos.z;
                    if dx * dx + dy * dy + dz * dz <= 9.0 {
                        let horiz = (dx * dx + dz * dz).sqrt();
                        let (nx, nz) = if horiz > 1e-4 {
                            (dx / horiz, dz / horiz)
                        } else {
                            look
                        };
                        targets.push((m.id, nx, nz));
                    }
                }
                for (tid, nx, nz) in targets {
                    let hit = self.mob_hits_mob(
                        tid,
                        15.0,
                        Damage {
                            kind: DamageKind::MaceSmash,
                            attacker: Some(Who::Player),
                            from: Some([ppos.x, ppos.y, ppos.z]),
                            attacker_species: None,
                        },
                    );
                    if hit && let Some(t) = self.mobs.iter_mut().find(|m| m.id == tid) {
                        t.velocity.x += nx * 1.6;
                        t.velocity.y += 0.45;
                        t.velocity.z += nz * 1.6;
                    }
                }
            }
            return Ok(true);
        }

        if &*stack.item != "ec_ad:lushsaur_spawn_egg" {
            return Ok(false);
        }
        let Some(hit) = block_hit else {
            return Ok(false);
        };
        if self.remote.is_some() {
            return Ok(true);
        }
        let spawn_pos = hit.beside();
        let pos = Vec3::new(
            spawn_pos[0] as f64 + 0.5,
            spawn_pos[1] as f64 + 0.05,
            spawn_pos[2] as f64 + 0.5,
        );
        if self.spawn_alexs_mob_at("ec_ad:lushsaur", pos, false) {
            self.emit_sound("ec_ad:lushsaur.idle", [pos.x, pos.y, pos.z], 0.9, 1.0);
            self.consume_held();
            self.swing_arm();
        }
        Ok(true)
    }

    /// Right-click mob interaction for `ec_ad:lushsaur` (shear moss, tame/heal/breed with Glow Berries, sit, ride).
    pub(crate) fn interact_archies_dinosaurs_mob(&mut self, mob_id: u32) -> crate::Result<bool> {
        let Some(idx) = self.mobs.iter().position(|m| m.id == mob_id && m.alive()) else {
            return Ok(false);
        };
        if self.mobs[idx].kind.id != "ec_ad:lushsaur" {
            return Ok(false);
        }
        if self.remote.is_some() {
            return Ok(true);
        }

        let held_item = self.held().map(|s| s.item.to_string()).unwrap_or_default();
        let sneaking = self.keys.held(Mapping::Sneak);
        let at = [
            self.mobs[idx].position.x,
            self.mobs[idx].position.y + 1.0,
            self.mobs[idx].position.z,
        ];

        // Shearing moss off an unsheared adult Lushsaur.
        if held_item == "minecraft:shears" && !self.mobs[idx].is_baby() && !self.mobs[idx].extra.flag
        {
            self.mobs[idx].extra.flag = true;
            let count = 1 + self.world.random.next_int_bound(2).unwrap_or(0) as u32;
            self.spawn_item(
                ItemStack::new("minecraft:moss_block", count),
                at,
                [0.0, 0.2, 0.0],
                10,
            );
            if !self.creative {
                self.damage_held(1);
            }
            self.emit_sound("minecraft:entity.sheep.shear", at, 1.0, 1.0);
            self.swing_arm();
            return Ok(true);
        }

        if held_item == "minecraft:glow_berries" {
            if !self.mobs[idx].extra.tame {
                let owner = self
                    .collect_live_players()
                    .first()
                    .map(|p| p.uuid)
                    .or(self.level.player_uuid)
                    .unwrap_or([0, 0, 0, 1]);
                self.consume_held();
                if self.world.random.next_int_bound(3).unwrap_or(0) == 0 {
                    self.mobs[idx].extra.tame = true;
                    self.mobs[idx].extra.owner = Some(owner);
                    self.mobs[idx].extra.sitting = false;
                    self.mobs[idx].extra.sitting_pose = false;
                    self.spawn_mob_particles(ParticleType::Heart, at, 0.7, 7);
                    self.emit_sound("ec_ad:lushsaur.idle", at, 1.0, 1.15);
                } else {
                    self.spawn_mob_particles(ParticleType::Smoke, at, 0.5, 5);
                }
                self.swing_arm();
                return Ok(true);
            }

            let max_hp = self.mobs[idx].kind.max_health;
            if self.mobs[idx].health < max_hp {
                self.mobs[idx].health = (self.mobs[idx].health + 6.0).min(max_hp);
                self.mobs[idx].extra.ints[1] = 1200; // 60s riding speed boost
                self.consume_held();
                self.spawn_mob_particles(ParticleType::Heart, at, 0.6, 4);
                self.emit_sound("ec_ad:lushsaur.eat", at, 0.9, 1.0);
                self.swing_arm();
                return Ok(true);
            }

            if !self.mobs[idx].is_baby()
                && self.mobs[idx].extra.in_love <= 0
                && self.mobs[idx].extra.age == 0
            {
                self.mobs[idx].extra.in_love = 600;
                self.mobs[idx].extra.ints[1] = 1200;
                self.consume_held();
                self.spawn_mob_particles(ParticleType::Heart, at, 0.7, 7);
                self.emit_sound("ec_ad:lushsaur.eat", at, 0.9, 1.0);
                self.swing_arm();
                return Ok(true);
            }
        }

        if self.mobs[idx].extra.tame {
            if sneaking || self.mobs[idx].is_baby() {
                let sit = !self.mobs[idx].extra.sitting;
                self.mobs[idx].extra.sitting = sit;
                self.mobs[idx].extra.sitting_pose = sit;
                self.mobs[idx].nav_stop();
                self.emit_sound("ec_ad:lushsaur.rest", at, 0.85, if sit { 0.9 } else { 1.1 });
            } else {
                self.mobs[idx].extra.sitting = false;
                self.mobs[idx].extra.sitting_pose = false;
                self.start_riding(mob_id);
            }
            self.swing_arm();
            return Ok(true);
        }

        Ok(false)
    }

    /// Applies the full Lushsaur Armor set bonus: Resistance + sneaking camouflage.
    fn tick_lushsaur_armor_set(&mut self) {
        let full_set = self.armor[0]
            .as_ref()
            .is_some_and(|s| &*s.item == "ec_ad:lushsaur_helmet")
            && self.armor[1]
                .as_ref()
                .is_some_and(|s| &*s.item == "ec_ad:lushsaur_chestplate")
            && self.armor[2]
                .as_ref()
                .is_some_and(|s| &*s.item == "ec_ad:lushsaur_leggings")
            && self.armor[3]
                .as_ref()
                .is_some_and(|s| &*s.item == "ec_ad:lushsaur_boots");
        if !full_set {
            return;
        }

        self.potions.effects.add(EffectInstance {
            ambient: true,
            ..EffectInstance::new("resistance", 25, 0)
        });

        let sneaking = self.keys.held(Mapping::Sneak);
        if sneaking && let Some(p) = self.player.as_ref() {
            let moving = p.velocity.x * p.velocity.x + p.velocity.z * p.velocity.z > 0.0005;
            if !moving {
                self.potions
                    .effects
                    .add(EffectInstance::new("invisibility", 10, 0).with_flags(false, false));
            }
            if self.remote.is_none() {
                let ppos = p.position;
                let max_d2 = if moving { 64.0 } else { 4.0 };
                for m in &mut self.mobs {
                    if m.ai.target.is_some() && m.position.distance_squared(ppos) > max_d2 {
                        m.ai.target = None;
                    }
                }
            }
        }
    }

    /// Ticks Archie's Dinosaurs (`ec_ad:lushsaur`) spawning, riding, roar, breeding, drops, and animation.
    pub(crate) fn tick_archies_dinosaurs(&mut self) -> crate::Result<()> {
        self.tick_lushsaur_armor_set();

        let now = self.world.game_time;
        let live_players = self.collect_live_players();
        if self.remote.is_none() {
            self.try_spawn_lushsaurs(now, &live_players);
        }

        let rider_yaw = self.player.as_ref().map(|p| p.yaw).unwrap_or(0.0);
        let mut drops: Vec<(ItemStack, [f64; 3])> = Vec::new();
        let mut sounds: Vec<(&'static str, [f64; 3], f32, f32)> = Vec::new();
        let mut roar_impulses: Vec<(u32, Vec3)> = Vec::new();
        let mut dead_ids: Vec<u32> = Vec::new();
        let mut bred_babies: Vec<Vec3> = Vec::new();
        let mut love_pairs: Vec<(u32, Vec3)> = Vec::new();

        for m in &self.mobs {
            if m.kind.id == "ec_ad:lushsaur"
                && m.alive()
                && !m.removed
                && !m.is_baby()
                && m.extra.in_love > 0
            {
                love_pairs.push((m.id, m.position));
            }
        }

        let mut mated: Vec<u32> = Vec::new();
        for i in 0..love_pairs.len() {
            let (id_a, pos_a) = love_pairs[i];
            if mated.contains(&id_a) {
                continue;
            }
            for &(id_b, pos_b) in &love_pairs[i + 1..] {
                if !mated.contains(&id_b) && pos_a.distance_squared(pos_b) <= 12.25 {
                    mated.push(id_a);
                    mated.push(id_b);
                    bred_babies.push(Vec3::new(
                        (pos_a.x + pos_b.x) * 0.5,
                        pos_a.y.max(pos_b.y),
                        (pos_a.z + pos_b.z) * 0.5,
                    ));
                    break;
                }
            }
        }

        for m in &mut self.mobs {
            if m.kind.id != "ec_ad:lushsaur" {
                continue;
            }
            if !m.alive() || m.removed {
                if !m.removed {
                    let count = 1 + self.world.random.next_int_bound(3).unwrap_or(0) as u32;
                    drops.push((
                        ItemStack::new("ec_ad:lush_core", count),
                        [m.position.x, m.position.y + 0.5, m.position.z],
                    ));
                }
                dead_ids.push(m.id);
                continue;
            }

            if mated.contains(&m.id) {
                m.extra.in_love = 0;
                m.extra.age = 6000;
            } else if m.extra.in_love > 0 {
                m.extra.in_love -= 1;
            }

            if m.extra.ints[1] > 0 {
                m.extra.ints[1] -= 1;
            }

            // Rider WASD steering + jump when ridden by the player.
            if let Some(rider) = m.rider {
                m.extra.sitting = false;
                m.extra.sitting_pose = false;
                m.nav_stop();
                m.yaw = rider_yaw;
                m.body_yaw = rider_yaw;
                m.head_yaw = rider_yaw;
                let rad = f64::from(rider_yaw.to_radians());
                let fwd = f64::from(rider.forward);
                let strf = f64::from(rider.strafe);
                if fwd.abs() > 0.01 || strf.abs() > 0.01 {
                    let boost = if m.extra.ints[1] > 0 { 1.45 } else { 1.0 };
                    let speed = 0.23 * boost;
                    let fx = -rad.sin();
                    let fz = rad.cos();
                    let rx = rad.cos();
                    let rz = rad.sin();
                    let vx = (fx * fwd + rx * strf) * speed;
                    let vz = (fz * fwd + rz * strf) * speed;
                    m.velocity.x = vx;
                    m.velocity.z = vz;
                }
                if rider.jump > 0.0 && m.on_ground {
                    m.velocity.y = 0.52;
                }
            } else if m.extra.sitting {
                m.nav_stop();
            }

            let roar_cd = self.archies_dinosaurs.roar_cooldown.entry(m.id).or_insert(0);
            if *roar_cd > 0 {
                *roar_cd -= 1;
            }

            let st = self.archies_dinosaurs.anim.entry(m.id).or_default();
            st.begin_tick();
            if m.extra.sitting {
                st.sit = (st.sit + 1.0).min(10.0);
            } else {
                st.sit = (st.sit - 1.0).max(0.0);
            }
            if self.remote.is_none() && m.ai.target.is_some() && *roar_cd == 0 {
                *roar_cd = 160;
                st.attack = 10.0;
                sounds.push((
                    "ec_ad:lushsaur.roar",
                    [m.position.x, m.position.y + 1.5, m.position.z],
                    1.6,
                    1.0,
                ));
                sounds.push((
                    "ec_ad:lushsaur.ear_ringing",
                    [m.position.x, m.position.y + 1.5, m.position.z],
                    0.8,
                    1.0,
                ));
                roar_impulses.push((m.id, m.position));
            } else if m.hurt_time >= 8 {
                st.attack = 5.0;
            } else {
                st.attack = (st.attack - 1.0).max(0.0);
            }
            citadel::set_anim_progress(m.id, *st);
        }

        for (roarer_id, rpos) in roar_impulses {
            for m in &mut self.mobs {
                if m.id == roarer_id || !m.alive() || m.removed || m.extra.tame {
                    continue;
                }
                let dx = m.position.x - rpos.x;
                let dz = m.position.z - rpos.z;
                let d2 = dx * dx + dz * dz;
                if d2 > 0.001 && d2 <= 25.0 {
                    let d = d2.sqrt();
                    m.velocity.x += (dx / d) * 0.75;
                    m.velocity.y += 0.25;
                    m.velocity.z += (dz / d) * 0.75;
                }
            }
        }
        for pos in bred_babies {
            let _ = self.spawn_alexs_mob_at("ec_ad:lushsaur", pos, true);
            self.spawn_mob_particles(ParticleType::Heart, [pos.x, pos.y + 0.8, pos.z], 0.5, 6);
        }
        for id in dead_ids {
            self.archies_dinosaurs.anim.remove(&id);
            self.archies_dinosaurs.roar_cooldown.remove(&id);
            citadel::remove_anim_progress(id);
        }
        for (sound, at, vol, pitch) in sounds {
            self.emit_sound(sound, at, vol, pitch);
        }
        for (stack, at) in drops {
            self.spawn_item(stack, at, [0.0, 0.15, 0.0], 10);
        }
        Ok(())
    }

    /// Client-side animation progress & armor bonus tick for `ec_ad:lushsaur` on remote servers.
    pub(crate) fn tick_archies_dinosaurs_client(&mut self, running: bool) {
        if !running {
            return;
        }
        self.tick_lushsaur_armor_set();
        for m in &self.mobs {
            if m.kind.id != "ec_ad:lushsaur" || !m.alive() || m.removed {
                continue;
            }
            let st = self.archies_dinosaurs.anim.entry(m.id).or_default();
            st.begin_tick();
            if m.extra.sitting {
                st.sit = (st.sit + 1.0).min(10.0);
            } else {
                st.sit = (st.sit - 1.0).max(0.0);
            }
            citadel::set_anim_progress(m.id, *st);
        }
    }

    fn try_spawn_lushsaurs(&mut self, now: i64, live_players: &[LivePlayerInfo]) {
        if now - self.archies_dinosaurs.last_spawn_tick < 100 {
            return;
        }
        self.archies_dinosaurs.last_spawn_tick = now;
        if self.dim != Dim::Overworld || self.mobs.len() >= 250 {
            return;
        }
        let Some(p) = live_players.first() else {
            return;
        };
        let ppos = p.pos;
        let nearby = self
            .mobs
            .iter()
            .filter(|m| {
                m.alive()
                    && m.kind.id == "ec_ad:lushsaur"
                    && m.position.distance_squared(ppos) < 96.0 * 96.0
            })
            .count();
        if nearby >= 4 {
            return;
        }

        for _ in 0..4 {
            let angle = self.world.random.next_float() * std::f32::consts::TAU;
            let dist = 16.0 + self.world.random.next_float() * 28.0;
            let x = (ppos.x + f64::from(angle.cos() * dist)).floor() as i32;
            let z = (ppos.z + f64::from(angle.sin() * dist)).floor() as i32;
            let base_y = (ppos.y as i32).clamp(-56, 120);

            let mut spawn_y = None;
            for dy in (-24..=24).rev() {
                let y = base_y + dy;
                if !self.world.shape.contains_y(y) || !self.world.shape.contains_y(y + 3) {
                    continue;
                }
                let ground = self.world.block(x, y, z);
                let facts = self.res.facts();
                let fg = facts.get(ground);
                if !matches!(
                    &*fg.name,
                    "minecraft:moss_block"
                        | "minecraft:clay"
                        | "minecraft:stone"
                        | "minecraft:deepslate"
                        | "minecraft:dirt"
                        | "minecraft:grass_block"
                ) {
                    continue;
                }
                let open = (1..=3).all(|oy| {
                    let b = self.world.block(x, y + oy, z);
                    let fb = facts.get(b);
                    facts.is_air(b) || (fb.replaceable && fb.fluid == Fluid::None)
                });
                if open {
                    spawn_y = Some(y + 1);
                    break;
                }
            }
            let Some(sy) = spawn_y else {
                continue;
            };
            let pos = Vec3::new(x as f64 + 0.5, sy as f64, z as f64 + 0.5);
            if !self
                .biome_name_at(pos)
                .is_some_and(|b| b.contains("lush_caves"))
            {
                continue;
            }
            let baby = self.world.random.next_int_bound(6).unwrap_or(1) == 0;
            if self.spawn_alexs_mob_at("ec_ad:lushsaur", pos, baby) {
                break;
            }
        }
    }
}
