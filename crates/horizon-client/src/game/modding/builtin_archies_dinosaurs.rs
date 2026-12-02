use super::*;
use crate::game::builtin_alexs_mobs::LivePlayerInfo;
use horizon_client::particles::ParticleType;
use horizon_client::mobs::citadel::{self, AnimProgress};
use std::collections::HashMap;

#[derive(Default)]
pub(crate) struct ArchiesDinosaursState {
    pub(crate) anim: HashMap<u32, AnimProgress>,
    pub(crate) last_spawn_tick: i64,
}

impl Game<'_> {
    /// Right-click item handling for Archie's Dinosaurs (`ec_ad:lushsaur_spawn_egg`).
    pub(crate) fn try_use_archies_dinosaurs_item(
        &mut self,
        block_hit: Option<&Hit>,
        stack: &ItemStack,
    ) -> crate::Result<bool> {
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

    /// Right-click mob interaction for `ec_ad:lushsaur` (tame/heal/breed with Glow Berries, sit, ride).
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
                self.consume_held();
                self.spawn_mob_particles(ParticleType::Heart, at, 0.6, 4);
                self.emit_sound("ec_ad:lushsaur.idle", at, 0.9, 1.1);
                self.swing_arm();
                return Ok(true);
            }

            if !self.mobs[idx].is_baby()
                && self.mobs[idx].extra.in_love <= 0
                && self.mobs[idx].extra.age == 0
            {
                self.mobs[idx].extra.in_love = 600;
                self.consume_held();
                self.spawn_mob_particles(ParticleType::Heart, at, 0.7, 7);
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
                self.emit_sound("ec_ad:lushsaur.idle", at, 0.85, if sit { 0.85 } else { 1.05 });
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

    /// Ticks Archie's Dinosaurs (`ec_ad:lushsaur`) spawning, breeding, drops, and animation progress.
    pub(crate) fn tick_archies_dinosaurs(&mut self) -> crate::Result<()> {
        let now = self.world.game_time;
        let live_players = self.collect_live_players();
        if self.remote.is_none() {
            self.try_spawn_lushsaurs(now, &live_players);
        }

        let mut drops: Vec<(ItemStack, [f64; 3])> = Vec::new();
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

            if m.extra.sitting {
                m.nav_stop();
            }

            let st = self.archies_dinosaurs.anim.entry(m.id).or_default();
            st.begin_tick();
            if m.extra.sitting {
                st.sit = (st.sit + 1.0).min(10.0);
            } else {
                st.sit = (st.sit - 1.0).max(0.0);
            }
            if m.hurt_time >= 8 {
                st.attack = 5.0;
            } else {
                st.attack = (st.attack - 1.0).max(0.0);
            }
            citadel::set_anim_progress(m.id, *st);
        }

        for pos in bred_babies {
            let _ = self.spawn_alexs_mob_at("ec_ad:lushsaur", pos, true);
            self.spawn_mob_particles(ParticleType::Heart, [pos.x, pos.y + 0.8, pos.z], 0.5, 6);
        }
        for id in dead_ids {
            self.archies_dinosaurs.anim.remove(&id);
            citadel::remove_anim_progress(id);
        }
        for (stack, at) in drops {
            self.spawn_item(stack, at, [0.0, 0.15, 0.0], 10);
        }
        Ok(())
    }

    /// Client-side animation progress tick for `ec_ad:lushsaur` on remote servers.
    pub(crate) fn tick_archies_dinosaurs_client(&mut self, running: bool) {
        if !running {
            return;
        }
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
