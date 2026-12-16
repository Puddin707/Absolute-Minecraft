//! Pack 4 AI & entity tick handlers for the remaining Alex's Mobs creatures,
//! semi-aquatic/aquatic mobs, flyers, and multipart/projectile entities.

use crate::game::{Game, Vec3};
use horizon_client::mobs::{Damage, DamageKind, Mob, Who};
use horizon_core::position::BlockPos;

#[inline]
fn float_in_water(m: &mut Mob) {
    if m.fluids.in_water && m.velocity.y < 0.06 {
        m.velocity.y = 0.06;
    }
}

#[inline]
fn swim_step(m: &mut Mob, period: u32, range: u32, speed: f64) {
    if (m.age + m.id) % period == 0 {
        let half = (range / 2) as f64;
        let ox = ((m.age.wrapping_mul(37).wrapping_add(m.id) % range) as f64) - half;
        let oy = (((m.age.wrapping_mul(17).wrapping_add(m.id) % 5) as f64) - 2.0) * 0.5;
        let oz = ((m.age.wrapping_mul(53).wrapping_add(m.id) % range) as f64) - half;
        m.ai.mov.set_wanted(m.position.x + ox, m.position.y + oy, m.position.z + oz, speed);
    }
}

#[inline]
fn wander_step(m: &mut Mob, period: u32, range: u32, speed: f64) {
    if (m.age + m.id) % period == 0 {
        let half = (range / 2) as f64;
        let ox = ((m.age.wrapping_mul(37).wrapping_add(m.id) % range) as f64) - half;
        let oz = ((m.age.wrapping_mul(53).wrapping_add(m.id) % range) as f64) - half;
        m.ai.mov.set_wanted(m.position.x + ox, m.position.y, m.position.z + oz, speed);
    }
}

#[inline]
fn tick_anim_done(m: &mut Mob, max_tick: i32) {
    if max_tick > 0 && m.extra.ints[1] >= max_tick {
        m.extra.ints[0] = 0;
        m.extra.ints[1] = 0;
    }
}

impl Game<'_> {
    /// Per-tick AI & Citadel animation trigger loop for Pack 4 Alex's Mobs.
    pub(crate) fn tick_pack4(&mut self) {
        if self.remote.is_some() {
            return;
        }
        let player_pos = self.player.as_ref().map(|p| p.position);
        let held_item: Option<String> = self.held().map(|s| s.item.to_string());
        let facts = self.res.facts();
        let snap: Vec<(u32, String, Vec3, bool)> = self
            .mobs
            .iter()
            .filter(|m| !m.removed && m.alive())
            .map(|m| (m.id, m.kind.id.clone(), m.position, m.is_baby()))
            .collect();
        let mut melee_hits: Vec<(u32, u32, f32, Vec3)> = Vec::new();
        let mut egg_places: Vec<([i32; 3], &'static str)> = Vec::new();

        for m in &mut self.mobs {
            if m.removed || !m.alive() {
                continue;
            }
            if m.extra.ints[0] != 0 {
                m.extra.ints[1] += 1;
            }

            match m.kind.id.as_str() {
                "alexsmobs:alligator_snapping_turtle" => {
                    // AnimalAIFindWater, AnimalAILeaveWater, BottomFeederAIWander, BreedGoal, EntityAINearestTarget3D, LookAtPlayerGoal, MeleeAttackGoal, RandomLookAroundGoal
                    if m.fluids.in_water {
                        swim_step(m, 80, 11, 0.85);
                    } else {
                        wander_step(m, 100, 7, 0.65);
                    }
                    if !m.is_baby() && m.extra.in_love > 0 {
                        m.extra.flag = true; // BreedGoal
                    }
                    if let Some(Who::Mob(tid)) = m.ai.target
                        && let Some((_, _, tpos, _)) = snap.iter().find(|(id, ..)| *id == tid)
                    {
                        let d2 = tpos.distance_squared(m.position);
                        if d2 <= 4.5 && (m.age + m.id) % 25 == 0 {
                            melee_hits.push((m.id, tid, 4.0, m.position));
                        } else {
                            m.ai.mov.set_wanted(tpos.x, tpos.y, tpos.z, 1.15);
                        }
                    } else if let Some(pp) = player_pos
                        && pp.distance_squared(m.position) <= 25.0
                        && (m.age + m.id) % 40 == 0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 0.0);
                    }
                }
                "alexsmobs:anaconda" => {
                    // AIMelee, AnimalAIFindWater, AnimalAILeaveWater, AnimalAIPanicBaby, AnimalAIWanderRanged, BreedGoal, EntityAINearestTarget3D, FollowParentGoal, HurtByTargetGoal, LookAtPlayerGoal, NearestAttackableTargetGoal, RandomLookAroundGoal, SemiAquaticAIRandomSwimming, TemptGoal
                    if m.is_baby() && m.hurt_time > 0 {
                        wander_step(m, 10, 13, 1.25); // AnimalAIPanicBaby
                    } else if !m.is_baby() && m.extra.in_love > 0 {
                        wander_step(m, 25, 9, 1.0); // BreedGoal
                    } else if matches!(held_item.as_deref(), Some("minecraft:chicken" | "minecraft:cooked_chicken"))
                        && let Some(pp) = player_pos
                        && pp.distance_squared(m.position) <= 100.0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 1.1); // TemptGoal
                    } else if let Some(Who::Mob(tid)) = m.ai.target
                        && let Some((_, _, tpos, _)) = snap.iter().find(|(id, ..)| *id == tid)
                    {
                        let d2 = tpos.distance_squared(m.position);
                        if d2 <= 5.0 && (m.age + m.id) % 20 == 0 {
                            melee_hits.push((m.id, tid, 4.0, m.position));
                        } else {
                            m.ai.mov.set_wanted(tpos.x, tpos.y, tpos.z, 1.25);
                        }
                    } else if m.fluids.in_water {
                        swim_step(m, 65, 13, 1.05);
                    } else {
                        wander_step(m, 75, 13, 0.9);
                    }
                    if let Some(pp) = player_pos
                        && pp.distance_squared(m.position) <= 36.0
                        && (m.age + m.id) % 50 == 0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 0.0);
                    }
                }
                "alexsmobs:banana_slug" => {
                    // AnimalAIWanderRanged, BreedGoal, FloatGoal, LookAtPlayerGoal, RandomLookAroundGoal, TemptGoal
                    float_in_water(m);
                    if !m.is_baby() && m.extra.in_love > 0 {
                        wander_step(m, 30, 7, 0.8);
                    } else if held_item.as_deref() == Some("minecraft:brown_mushroom")
                        && let Some(pp) = player_pos
                        && pp.distance_squared(m.position) <= 81.0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 0.9);
                    } else {
                        wander_step(m, 90, 9, 0.55);
                    }
                    if let Some(pp) = player_pos
                        && pp.distance_squared(m.position) <= 25.0
                        && (m.age + m.id) % 45 == 0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 0.0);
                    }
                }
                "alexsmobs:bone_serpent" => {
                    // BoneSerpentAIFindLava, BoneSerpentAIJump, BoneSerpentAIMeleeJump, BreathAirGoal, EntityAINearestTarget3D, LavaAndWaterAIRandomSwimming, LookAtPlayerGoal, RandomLookAroundGoal
                    if m.fluids.in_lava || m.fluids.in_water {
                        swim_step(m, 55, 15, 1.25);
                        if (m.age + m.id) % 90 == 0 {
                            m.velocity.y = 0.55; // BoneSerpentAIJump
                        }
                    } else {
                        wander_step(m, 60, 11, 0.85);
                    }
                    if let Some(Who::Mob(tid)) = m.ai.target
                        && let Some((_, _, tpos, _)) = snap.iter().find(|(id, ..)| *id == tid)
                    {
                        let d2 = tpos.distance_squared(m.position);
                        if d2 <= 9.0 && (m.age + m.id) % 22 == 0 {
                            m.velocity.y = 0.45;
                            melee_hits.push((m.id, tid, 5.0, m.position));
                        } else {
                            m.ai.mov.set_wanted(tpos.x, tpos.y, tpos.z, 1.35);
                        }
                    } else if let Some(pp) = player_pos
                        && pp.distance_squared(m.position) <= 49.0
                        && (m.age + m.id) % 40 == 0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 0.0);
                    }
                }
                "alexsmobs:caiman" => {
                    // AnimalAIFindWater, AnimalAILeaveWater, CaimanAIBellow, CaimanAIMelee, LayEggGoal, BreedGoal, FollowParentGoal, SitWhenOrderedToGoal, TameableAIFollowOwner, TameableAITempt, HurtByTargetGoal, OwnerHurtByTargetGoal, OwnerHurtTargetGoal, NearestAttackableTargetGoal, LookAtPlayerGoal, RandomLookAroundGoal
                    if m.extra.sitting {
                        m.ai.mov.set_wanted(m.position.x, m.position.y, m.position.z, 0.0);
                        continue;
                    }
                    if m.extra.tame && m.ai.target.is_none()
                        && let Some(pp) = player_pos
                        && pp.distance_squared(m.position) > 64.0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 1.2);
                    }
                    if !m.is_baby() && m.extra.in_love > 0 {
                        m.extra.flag = true; // BreedGoal -> LayEggGoal
                    }
                    if m.extra.flag && !m.fluids.in_water {
                        let bx = m.position.x.floor() as i32;
                        let by = m.position.y.floor() as i32;
                        let bz = m.position.z.floor() as i32;
                        if facts.get(self.world.block(bx, by - 1, bz)).name.contains("sand") {
                            egg_places.push(([bx, by, bz], "alexsmobs:caiman_egg"));
                            m.extra.flag = false;
                        }
                    }
                    if matches!(held_item.as_deref(), Some("alexsmobs:raw_catfish" | "alexsmobs:cooked_catfish"))
                        && let Some(pp) = player_pos
                        && pp.distance_squared(m.position) <= 100.0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 1.1);
                    } else if let Some(Who::Mob(tid)) = m.ai.target
                        && let Some((_, _, tpos, _)) = snap.iter().find(|(id, ..)| *id == tid)
                    {
                        let d2 = tpos.distance_squared(m.position);
                        if d2 <= 4.5 && (m.age + m.id) % 20 == 0 {
                            melee_hits.push((m.id, tid, 3.0, m.position));
                        } else {
                            m.ai.mov.set_wanted(tpos.x, tpos.y, tpos.z, 1.25);
                        }
                    } else if m.fluids.in_water {
                        if (m.age + m.id) % 140 == 0 {
                            m.extra.ints[0] = 1; // CaimanAIBellow
                            m.extra.ints[1] = 0;
                        }
                        swim_step(m, 65, 11, 1.0);
                    } else {
                        wander_step(m, 80, 11, 0.9);
                    }
                    if let Some(pp) = player_pos
                        && pp.distance_squared(m.position) <= 36.0
                        && (m.age + m.id) % 45 == 0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 0.0);
                    }
                    tick_anim_done(m, 25);
                }
                "alexsmobs:catfish" => {
                    // AnimalAISwimBottom, FascinateLanternGoal, PanicGoal, TargetFoodGoal, TemptGoal, TryFindWaterGoal
                    if m.hurt_time > 0 {
                        swim_step(m, 10, 15, 1.35);
                    } else if held_item.as_deref() == Some("minecraft:sea_lantern")
                        && let Some(pp) = player_pos
                        && pp.distance_squared(m.position) <= 100.0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 1.1);
                    } else {
                        swim_step(m, 60, 13, 0.95);
                    }
                }
                "alexsmobs:centipede_head" => {
                    // AnimalAIFleeLight, FloatGoal, LookAtPlayerGoal, MeleeAttackGoal, NearestAttackableTargetGoal, RandomLookAroundGoal, RandomStrollGoal
                    float_in_water(m);
                    if let Some(Who::Mob(tid)) = m.ai.target
                        && let Some((_, _, tpos, _)) = snap.iter().find(|(id, ..)| *id == tid)
                    {
                        let d2 = tpos.distance_squared(m.position);
                        if d2 <= 4.0 && (m.age + m.id) % 18 == 0 {
                            melee_hits.push((m.id, tid, 8.0, m.position));
                        } else {
                            m.ai.mov.set_wanted(tpos.x, tpos.y, tpos.z, 1.25);
                        }
                    } else {
                        wander_step(m, 55, 13, 1.0);
                    }
                    if let Some(pp) = player_pos
                        && pp.distance_squared(m.position) <= 36.0
                        && (m.age + m.id) % 40 == 0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 0.0);
                    }
                }
                "alexsmobs:cosmaw" => {
                    // AIAttack, AIPickupOwner, AnimalAITemptDistance, BreedGoal, CreatureAITargetItems, EntityAINearestTarget3D, FloatGoal, FlyingAIFollowOwner, LookAtPlayerGoal, RandomFlyGoal, RandomLookAroundGoal, SitWhenOrderedToGoal
                    float_in_water(m);
                    if m.extra.sitting {
                        m.ai.mov.set_wanted(m.position.x, m.position.y, m.position.z, 0.0);
                        continue;
                    }
                    if m.extra.tame && m.ai.target.is_none()
                        && let Some(pp) = player_pos
                        && pp.distance_squared(m.position) > 64.0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y + 1.5, pp.z, 1.25);
                    } else if !m.is_baby() && m.extra.in_love > 0 {
                        swim_step(m, 30, 9, 1.1);
                    } else if let Some(Who::Mob(tid)) = m.ai.target
                        && let Some((_, _, tpos, _)) = snap.iter().find(|(id, ..)| *id == tid)
                    {
                        if tpos.distance_squared(m.position) <= 4.5 && (m.age + m.id) % 20 == 0 {
                            melee_hits.push((m.id, tid, 1.0, m.position));
                        } else {
                            m.ai.mov.set_wanted(tpos.x, tpos.y, tpos.z, 1.3);
                        }
                    } else {
                        swim_step(m, 50, 15, 1.05);
                    }
                    if let Some(pp) = player_pos
                        && pp.distance_squared(m.position) <= 36.0
                        && (m.age + m.id) % 40 == 0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 0.0);
                    }
                }
                "alexsmobs:cosmic_cod" => {
                    // AISwimIdle, CosmicCodAIFollowLeader
                    swim_step(m, 45, 13, 1.05);
                }
                "alexsmobs:devils_hole_pupfish" => {
                    // AnimalAIRandomSwimming, ChaseGoal, EatMossGoal, PanicGoal, TryFindWaterGoal
                    if m.hurt_time > 0 {
                        swim_step(m, 10, 11, 1.35);
                    } else {
                        swim_step(m, 45, 9, 0.95);
                    }
                }
                "alexsmobs:dropbear" => {
                    // AIDropMelee, AIUpsideDownWander, EntityAINearestTarget3D, FloatGoal, HurtByTargetGoal, LookAtPlayerGoal, RandomLookAroundGoal
                    float_in_water(m);
                    if let Some(Who::Mob(tid)) = m.ai.target
                        && let Some((_, _, tpos, _)) = snap.iter().find(|(id, ..)| *id == tid)
                    {
                        let d2 = tpos.distance_squared(m.position);
                        if d2 <= 4.5 && (m.age + m.id) % 20 == 0 {
                            melee_hits.push((m.id, tid, 2.0, m.position));
                        } else {
                            m.ai.mov.set_wanted(tpos.x, tpos.y, tpos.z, 1.25);
                        }
                    } else {
                        wander_step(m, 65, 11, 0.95);
                    }
                    if let Some(pp) = player_pos
                        && pp.distance_squared(m.position) <= 36.0
                        && (m.age + m.id) % 45 == 0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 0.0);
                    }
                }
                "alexsmobs:endergrade" => {
                    // BreedGoal, EndergradeAIBreakFlowers, EndergradeAITargetItems, LookAtPlayerGoal, RandomFlyGoal, RandomLookAroundGoal, TemptGoal
                    if !m.is_baby() && m.extra.in_love > 0 {
                        swim_step(m, 25, 9, 1.0);
                    } else if held_item.as_deref() == Some("minecraft:chorus_fruit")
                        && let Some(pp) = player_pos
                        && pp.distance_squared(m.position) <= 100.0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y + 1.0, pp.z, 1.1);
                    } else {
                        swim_step(m, 60, 13, 0.95);
                    }
                    if let Some(pp) = player_pos
                        && pp.distance_squared(m.position) <= 36.0
                        && (m.age + m.id) % 45 == 0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 0.0);
                    }
                }
                "alexsmobs:flutter" => {
                    // AIWalkIdle, BreedGoal, FloatGoal, FlyAwayFromTarget, FlyingAIFollowOwner, LookAtPlayerGoal, OwnerHurtByTargetGoal, OwnerHurtTargetGoal, RandomLookAroundGoal, TameableAITempt
                    float_in_water(m);
                    if m.extra.tame && m.ai.target.is_none()
                        && let Some(pp) = player_pos
                        && pp.distance_squared(m.position) > 64.0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y + 1.0, pp.z, 1.2);
                    } else if !m.is_baby() && m.extra.in_love > 0 {
                        swim_step(m, 25, 9, 1.0);
                    } else if held_item.as_deref() == Some("minecraft:bone_meal")
                        && let Some(pp) = player_pos
                        && pp.distance_squared(m.position) <= 100.0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y + 1.0, pp.z, 1.1);
                    } else {
                        swim_step(m, 55, 11, 0.95);
                    }
                    if let Some(pp) = player_pos
                        && pp.distance_squared(m.position) <= 36.0
                        && (m.age + m.id) % 40 == 0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 0.0);
                    }
                }
                "alexsmobs:flying_fish" => {
                    // GlideGoal, PanicGoal, TryFindWaterGoal, RandomSwimmingGoal
                    if m.hurt_time > 0 {
                        swim_step(m, 10, 13, 1.4);
                    } else if !m.fluids.in_water && m.on_ground && (m.age + m.id) % 25 == 0 {
                        m.velocity.y = 0.42; // GlideGoal jump
                    } else {
                        swim_step(m, 45, 13, 1.15);
                    }
                }
                "alexsmobs:giant_squid" => {
                    // AIAvoidWhales, AIDeepwaterSwimming, AIMelee, EntityAINearestTarget3D, RandomLookAroundGoal, TryFindWaterGoal
                    if let Some((_, _, wpos, _)) = snap.iter().find(|(_, k, pos, _)| {
                        k == "alexsmobs:cachalot_whale" && pos.distance_squared(m.position) < 400.0
                    }) {
                        let away = m.position.subtract(*wpos);
                        m.ai.mov.set_wanted(m.position.x + away.x, m.position.y, m.position.z + away.z, 1.35);
                    } else if let Some(Who::Mob(tid)) = m.ai.target
                        && let Some((_, _, tpos, _)) = snap.iter().find(|(id, ..)| *id == tid)
                    {
                        if tpos.distance_squared(m.position) <= 9.0 && (m.age + m.id) % 22 == 0 {
                            melee_hits.push((m.id, tid, 8.0, m.position));
                        } else {
                            m.ai.mov.set_wanted(tpos.x, tpos.y, tpos.z, 1.25);
                        }
                    } else {
                        swim_step(m, 70, 17, 1.05);
                    }
                }
                "alexsmobs:hammerhead_shark" => {
                    // AvoidEntityGoal, CirclePreyGoal, EntityAINearestTarget3D, FollowBoatGoal, RandomLookAroundGoal, RandomSwimmingGoal, TryFindWaterGoal
                    if let Some(Who::Mob(tid)) = m.ai.target
                        && let Some((_, _, tpos, _)) = snap.iter().find(|(id, ..)| *id == tid)
                    {
                        if tpos.distance_squared(m.position) <= 6.25 && (m.age + m.id) % 20 == 0 {
                            melee_hits.push((m.id, tid, 5.0, m.position));
                        } else {
                            m.ai.mov.set_wanted(tpos.x, tpos.y, tpos.z, 1.3);
                        }
                    } else {
                        swim_step(m, 60, 15, 1.1);
                    }
                }
                "alexsmobs:komodo_dragon" => {
                    // AnimalAIFleeAdult, CreatureAITargetItems, EntityAINearestTarget3D, FloatGoal, HurtByTargetGoal, KomodoDragonAIBreed, KomodoDragonAIJostle, LookAtPlayerGoal, MeleeAttackGoal, NearestAttackableTargetGoal, OwnerHurtByTargetGoal, OwnerHurtTargetGoal, RandomLookAroundGoal, RandomStrollGoal, SitWhenOrderedToGoal, TameableAIFollowOwner, TameableAITempt
                    float_in_water(m);
                    if m.extra.sitting {
                        m.ai.mov.set_wanted(m.position.x, m.position.y, m.position.z, 0.0);
                        continue;
                    }
                    if m.extra.tame && m.ai.target.is_none()
                        && let Some(pp) = player_pos
                        && pp.distance_squared(m.position) > 64.0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 1.2);
                    } else if !m.is_baby() && m.extra.in_love > 0 {
                        wander_step(m, 25, 9, 1.0); // KomodoDragonAIBreed
                    } else if held_item.as_deref() == Some("minecraft:rotten_flesh")
                        && let Some(pp) = player_pos
                        && pp.distance_squared(m.position) <= 100.0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 1.1); // TameableAITempt
                    } else if let Some(Who::Mob(tid)) = m.ai.target
                        && let Some((_, _, tpos, _)) = snap.iter().find(|(id, ..)| *id == tid)
                    {
                        if tpos.distance_squared(m.position) <= 4.5 && (m.age + m.id) % 20 == 0 {
                            melee_hits.push((m.id, tid, 4.0, m.position));
                        } else {
                            m.ai.mov.set_wanted(tpos.x, tpos.y, tpos.z, 1.25);
                        }
                    } else {
                        wander_step(m, 75, 13, 0.95);
                    }
                    if let Some(pp) = player_pos
                        && pp.distance_squared(m.position) <= 36.0
                        && (m.age + m.id) % 45 == 0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 0.0);
                    }
                }
                "alexsmobs:laviathan" => {
                    // AnimalAIFindWaterLava, AnimalAIHerdPanic, BreedGoal, LaviathanAIRandomSwimming, LookAtPlayerGoal, RandomLookAroundGoal, TemptGoal
                    if m.hurt_time > 0 {
                        swim_step(m, 15, 15, 1.25); // AnimalAIHerdPanic
                    } else if !m.is_baby() && m.extra.in_love > 0 {
                        swim_step(m, 30, 11, 0.95);
                    } else if held_item.as_deref() == Some("alexsmobs:mosquito_larva")
                        && let Some(pp) = player_pos
                        && pp.distance_squared(m.position) <= 144.0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 1.0);
                    } else {
                        swim_step(m, 90, 17, 0.85);
                    }
                    if let Some(pp) = player_pos
                        && pp.distance_squared(m.position) <= 49.0
                        && (m.age + m.id) % 50 == 0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 0.0);
                    }
                }
                "alexsmobs:lobster" => {
                    // AnimalAIFindWater, AnimalAILeaveWater, BottomFeederAIWander, LookAtPlayerGoal, RandomLookAroundGoal
                    if m.fluids.in_water {
                        swim_step(m, 70, 9, 0.85);
                    } else {
                        wander_step(m, 80, 7, 0.7);
                    }
                    if let Some(pp) = player_pos
                        && pp.distance_squared(m.position) <= 25.0
                        && (m.age + m.id) % 40 == 0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 0.0);
                    }
                }
                "alexsmobs:maned_wolf" => {
                    // BreedGoal, CreatureAITargetItems, FloatGoal, FollowParentGoal, LookAtPlayerGoal, PanicGoal, RandomLookAroundGoal, RandomStrollGoal, TemptGoal
                    float_in_water(m);
                    if m.hurt_time > 0 {
                        wander_step(m, 12, 13, 1.3);
                    } else if !m.is_baby() && m.extra.in_love > 0 {
                        wander_step(m, 25, 9, 1.0);
                    } else if held_item.as_deref() == Some("minecraft:apple")
                        && let Some(pp) = player_pos
                        && pp.distance_squared(m.position) <= 100.0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 1.1);
                    } else {
                        wander_step(m, 70, 13, 0.95);
                    }
                    if let Some(pp) = player_pos
                        && pp.distance_squared(m.position) <= 36.0
                        && (m.age + m.id) % 40 == 0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 0.0);
                    }
                }
                "alexsmobs:mantis_shrimp" => {
                    // AnimalAIFindWater, AnimalAILeaveWater, BreedGoal, EntityAINearestTarget3D, FollowOwner, HurtByTargetGoal, LookAtPlayerGoal, MantisShrimpAIBreakBlocks, MantisShrimpAIFryRice, MeleeAttackGoal, OwnerHurtByTargetGoal, OwnerHurtTargetGoal, RandomLookAroundGoal, SemiAquaticAIRandomSwimming, SitWhenOrderedToGoal, TemptGoal
                    if m.extra.sitting {
                        m.ai.mov.set_wanted(m.position.x, m.position.y, m.position.z, 0.0);
                        continue;
                    }
                    if m.extra.tame && m.ai.target.is_none()
                        && let Some(pp) = player_pos
                        && pp.distance_squared(m.position) > 64.0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 1.2);
                    } else if !m.is_baby() && m.extra.in_love > 0 {
                        wander_step(m, 25, 9, 1.0);
                    } else if held_item.as_deref() == Some("alexsmobs:lobster_tail")
                        && let Some(pp) = player_pos
                        && pp.distance_squared(m.position) <= 100.0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 1.1);
                    } else if let Some(Who::Mob(tid)) = m.ai.target
                        && let Some((_, _, tpos, _)) = snap.iter().find(|(id, ..)| *id == tid)
                    {
                        if tpos.distance_squared(m.position) <= 4.5 && (m.age + m.id) % 18 == 0 {
                            melee_hits.push((m.id, tid, 3.0, m.position));
                        } else {
                            m.ai.mov.set_wanted(tpos.x, tpos.y, tpos.z, 1.25);
                        }
                    } else if m.fluids.in_water {
                        swim_step(m, 60, 11, 1.05);
                    } else {
                        wander_step(m, 75, 11, 0.9);
                    }
                    if let Some(pp) = player_pos
                        && pp.distance_squared(m.position) <= 36.0
                        && (m.age + m.id) % 45 == 0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 0.0);
                    }
                }
                "alexsmobs:mimic_octopus" => {
                    // AIAttack, AIFlee, AIMimicNearbyMobs, AISwim, AnimalAIFindWater, AnimalAILeaveWater, BreedGoal, HurtByTargetGoal, LookAtPlayerGoal, OwnerHurtByTargetGoal, OwnerHurtTargetGoal, RandomLookAroundGoal, SitWhenOrderedToGoal, TameableAIFollowOwnerWater, TemptGoal
                    if m.extra.sitting {
                        m.ai.mov.set_wanted(m.position.x, m.position.y, m.position.z, 0.0);
                        continue;
                    }
                    if m.hurt_time > 0 && !m.extra.tame {
                        swim_step(m, 12, 13, 1.3); // AIFlee
                    } else if m.extra.tame && m.ai.target.is_none()
                        && let Some(pp) = player_pos
                        && pp.distance_squared(m.position) > 64.0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 1.2);
                    } else if !m.is_baby() && m.extra.in_love > 0 {
                        swim_step(m, 25, 9, 1.0);
                    } else if held_item.as_deref() == Some("alexsmobs:cooked_lobster_tail")
                        && let Some(pp) = player_pos
                        && pp.distance_squared(m.position) <= 100.0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 1.1);
                    } else if let Some(Who::Mob(tid)) = m.ai.target
                        && let Some((_, _, tpos, _)) = snap.iter().find(|(id, ..)| *id == tid)
                    {
                        if tpos.distance_squared(m.position) <= 4.5 && (m.age + m.id) % 20 == 0 {
                            melee_hits.push((m.id, tid, 2.0, m.position));
                        } else {
                            m.ai.mov.set_wanted(tpos.x, tpos.y, tpos.z, 1.25);
                        }
                    } else {
                        swim_step(m, 60, 11, 1.0);
                    }
                    if let Some(pp) = player_pos
                        && pp.distance_squared(m.position) <= 36.0
                        && (m.age + m.id) % 45 == 0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 0.0);
                    }
                }
                "alexsmobs:mimicube" => {
                    // AnimalAIWanderRanged, HurtByTargetGoal, LookAtPlayerGoal, NearestAttackableTargetGoal, RandomLookAroundGoal
                    if let Some(Who::Mob(tid)) = m.ai.target
                        && let Some((_, _, tpos, _)) = snap.iter().find(|(id, ..)| *id == tid)
                    {
                        if tpos.distance_squared(m.position) <= 4.0 && (m.age + m.id) % 20 == 0 {
                            melee_hits.push((m.id, tid, 2.0, m.position));
                        } else {
                            m.ai.mov.set_wanted(tpos.x, tpos.y, tpos.z, 1.25);
                        }
                    } else {
                        wander_step(m, 60, 11, 0.95);
                    }
                    if let Some(pp) = player_pos
                        && pp.distance_squared(m.position) <= 36.0
                        && (m.age + m.id) % 40 == 0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 0.0);
                    }
                }
                "alexsmobs:mudskipper" => {
                    // AnimalAIFindWater, AnimalAILeaveWater, BreedGoal, HurtByTargetGoal, LookAtPlayerGoal, MudskipperAIAttack, MudskipperAIDisplay, OwnerHurtByTargetGoal, OwnerHurtTargetGoal, PanicGoal, RandomLookAroundGoal, RandomStrollGoal, SemiAquaticAIRandomSwimming, SitWhenOrderedToGoal, TameableAIFollowOwnerWater, TemptGoal
                    if m.extra.sitting {
                        m.ai.mov.set_wanted(m.position.x, m.position.y, m.position.z, 0.0);
                        continue;
                    }
                    if m.hurt_time > 0 && !m.extra.tame {
                        wander_step(m, 12, 11, 1.3);
                    } else if m.extra.tame && m.ai.target.is_none()
                        && let Some(pp) = player_pos
                        && pp.distance_squared(m.position) > 64.0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 1.2);
                    } else if !m.is_baby() && m.extra.in_love > 0 {
                        wander_step(m, 25, 9, 1.0);
                    } else if held_item.as_deref() == Some("alexsmobs:lobster_tail")
                        && let Some(pp) = player_pos
                        && pp.distance_squared(m.position) <= 100.0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 1.1);
                    } else if let Some(Who::Mob(tid)) = m.ai.target
                        && let Some((_, _, tpos, _)) = snap.iter().find(|(id, ..)| *id == tid)
                    {
                        if tpos.distance_squared(m.position) <= 4.0 && (m.age + m.id) % 20 == 0 {
                            melee_hits.push((m.id, tid, 2.0, m.position));
                        } else {
                            m.ai.mov.set_wanted(tpos.x, tpos.y, tpos.z, 1.2);
                        }
                    } else if m.fluids.in_water {
                        swim_step(m, 55, 11, 1.0);
                    } else {
                        wander_step(m, 70, 11, 0.9);
                    }
                    if let Some(pp) = player_pos
                        && pp.distance_squared(m.position) <= 36.0
                        && (m.age + m.id) % 45 == 0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 0.0);
                    }
                }
                "alexsmobs:mungus" => {
                    // AITargetMushrooms, AnimalAIWanderRanged, BreedGoal, CreatureAITargetItems, FloatGoal, FollowParentGoal, LookAtPlayerGoal, MungusAIAlertBunfungus, MungusAITemptMushroom, PanicGoal, RandomLookAroundGoal
                    float_in_water(m);
                    if m.hurt_time > 0 {
                        wander_step(m, 12, 11, 1.25);
                    } else if !m.is_baby() && m.extra.in_love > 0 {
                        wander_step(m, 25, 9, 0.95);
                    } else if held_item.as_deref().is_some_and(|i| i.contains("mushroom"))
                        && let Some(pp) = player_pos
                        && pp.distance_squared(m.position) <= 100.0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 1.05);
                    } else {
                        wander_step(m, 75, 11, 0.85);
                    }
                    if let Some(pp) = player_pos
                        && pp.distance_squared(m.position) <= 36.0
                        && (m.age + m.id) % 45 == 0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 0.0);
                    }
                }
                "alexsmobs:murmur" => {
                    // AnimalAILeaveWater, AnimalAIWanderRanged, FloatGoal
                    float_in_water(m);
                    wander_step(m, 75, 11, 0.85);
                }
                "alexsmobs:murmur_head" => {
                    // AttackGoal, EntityAINearestTarget3D, LookAtPlayerGoal, RandomLookAroundGoal
                    if let Some(Who::Mob(tid)) = m.ai.target
                        && let Some((_, _, tpos, _)) = snap.iter().find(|(id, ..)| *id == tid)
                    {
                        if tpos.distance_squared(m.position) <= 4.5 && (m.age + m.id) % 20 == 0 {
                            melee_hits.push((m.id, tid, 3.0, m.position));
                        } else {
                            m.ai.mov.set_wanted(tpos.x, tpos.y + 1.0, tpos.z, 1.25);
                        }
                    } else if let Some(pp) = player_pos
                        && pp.distance_squared(m.position) <= 36.0
                        && (m.age + m.id) % 40 == 0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 0.0);
                    }
                }
                "alexsmobs:platypus" => {
                    // AnimalAIFindWater, AnimalAILeaveWater, BreedGoal, CreatureAITargetItems, LayEggGoal, PanicGoal, TemptGoal, LookAtPlayerGoal, RandomLookAroundGoal, SemiAquaticAIRandomSwimming, DigMudGoal
                    if m.hurt_time > 0 {
                        wander_step(m, 12, 11, 1.25);
                    } else if !m.is_baby() && m.extra.in_love > 0 {
                        m.extra.flag = true;
                        wander_step(m, 25, 9, 0.95);
                    } else if m.extra.flag && !m.fluids.in_water {
                        let bx = m.position.x.floor() as i32;
                        let by = m.position.y.floor() as i32;
                        let bz = m.position.z.floor() as i32;
                        if facts.get(self.world.block(bx, by - 1, bz)).name.contains("sand") {
                            egg_places.push(([bx, by, bz], "alexsmobs:platypus_egg"));
                            m.extra.flag = false;
                        }
                    } else if matches!(held_item.as_deref(), Some("minecraft:redstone" | "minecraft:redstone_block" | "alexsmobs:lobster_tail" | "alexsmobs:maggot" | "alexsmobs:mosquito_larva" | "alexsmobs:leafcutter_ant_pupa"))
                        && let Some(pp) = player_pos
                        && pp.distance_squared(m.position) <= 100.0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 1.05);
                    } else if m.fluids.in_water {
                        swim_step(m, 55, 11, 1.0);
                    } else {
                        wander_step(m, 75, 11, 0.85);
                    }
                    if let Some(pp) = player_pos
                        && pp.distance_squared(m.position) <= 36.0
                        && (m.age + m.id) % 45 == 0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 0.0);
                    }
                }
                "alexsmobs:rain_frog" => {
                    // AIBurrow, AnimalAIWanderRanged, AvoidEntityGoal, BreedGoal, CreatureAITargetItems, FloatGoal, LookAtPlayerGoal, RandomLookAroundGoal, TemptGoal
                    float_in_water(m);
                    if !m.is_baby() && m.extra.in_love > 0 {
                        wander_step(m, 25, 7, 0.9);
                    } else if matches!(held_item.as_deref(), Some("alexsmobs:maggot" | "alexsmobs:mosquito_larva" | "alexsmobs:leafcutter_ant_pupa"))
                        && let Some(pp) = player_pos
                        && pp.distance_squared(m.position) <= 81.0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 1.05);
                    } else {
                        wander_step(m, 65, 9, 0.85);
                    }
                    if let Some(pp) = player_pos
                        && pp.distance_squared(m.position) <= 25.0
                        && (m.age + m.id) % 40 == 0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 0.0);
                    }
                }
                "alexsmobs:rocky_roller" => {
                    // AIMelee, AIRollIdle, FloatGoal, HurtByTargetGoal, LookAtPlayerGoal, NearestAttackableTargetGoal, RandomLookAroundGoal, WaterAvoidingRandomStrollGoal
                    float_in_water(m);
                    if let Some(Who::Mob(tid)) = m.ai.target
                        && let Some((_, _, tpos, _)) = snap.iter().find(|(id, ..)| *id == tid)
                    {
                        if tpos.distance_squared(m.position) <= 4.5 && (m.age + m.id) % 18 == 0 {
                            melee_hits.push((m.id, tid, 2.0, m.position));
                        } else {
                            m.ai.mov.set_wanted(tpos.x, tpos.y, tpos.z, 1.3);
                        }
                    } else {
                        wander_step(m, 60, 13, 1.05);
                    }
                    if let Some(pp) = player_pos
                        && pp.distance_squared(m.position) <= 36.0
                        && (m.age + m.id) % 45 == 0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 0.0);
                    }
                }
                "alexsmobs:seagull" => {
                    // AIScatter, AITargetItems, AIWanderIdle, BreedGoal, FloatGoal, LookAtPlayerGoal, RandomLookAroundGoal, SeagullAIRevealTreasure, SeagullAIStealFromPlayers, TemptGoal
                    float_in_water(m);
                    if !m.is_baby() && m.extra.in_love > 0 {
                        swim_step(m, 25, 9, 1.1);
                    } else if held_item.as_deref() == Some("minecraft:cod")
                        && let Some(pp) = player_pos
                        && pp.distance_squared(m.position) <= 100.0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y + 1.0, pp.z, 1.2);
                    } else {
                        swim_step(m, 45, 15, 1.1);
                    }
                    if let Some(pp) = player_pos
                        && pp.distance_squared(m.position) <= 36.0
                        && (m.age + m.id) % 40 == 0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 0.0);
                    }
                }
                "alexsmobs:seal" => {
                    // AnimalAIFindWater, AnimalAIHerdPanic, AnimalAILeaveWater, AvoidEntityGoal, BreathAirGoal, BreedGoal, CreatureAITargetItems, LookAtPlayerGoal, MeleeAttackGoal, NearestAttackableTargetGoal, RandomLookAroundGoal, RandomSwimmingGoal, SealAIBask, SealAIDiveForItems, TemptGoal
                    if m.hurt_time > 0 {
                        swim_step(m, 15, 13, 1.3);
                    } else if !m.is_baby() && m.extra.in_love > 0 {
                        swim_step(m, 25, 9, 1.0);
                    } else if held_item.as_deref() == Some("alexsmobs:lobster_tail")
                        && let Some(pp) = player_pos
                        && pp.distance_squared(m.position) <= 100.0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 1.1);
                    } else if let Some(Who::Mob(tid)) = m.ai.target
                        && let Some((_, _, tpos, _)) = snap.iter().find(|(id, ..)| *id == tid)
                    {
                        if tpos.distance_squared(m.position) <= 4.0 && (m.age + m.id) % 20 == 0 {
                            melee_hits.push((m.id, tid, 2.0, m.position));
                        } else {
                            m.ai.mov.set_wanted(tpos.x, tpos.y, tpos.z, 1.2);
                        }
                    } else if m.fluids.in_water {
                        swim_step(m, 55, 13, 1.05);
                    } else {
                        wander_step(m, 85, 9, 0.75);
                    }
                    if let Some(pp) = player_pos
                        && pp.distance_squared(m.position) <= 36.0
                        && (m.age + m.id) % 45 == 0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 0.0);
                    }
                }
                "alexsmobs:skreecher" => {
                    // AvoidEntityGoal, EntityAINearestTarget3D, FloatGoal, FollowTargetGoal, HurtByTargetGoal, LookAtPlayerGoal, RandomLookAroundGoal, WanderUpsideDownGoal
                    float_in_water(m);
                    if let Some(Who::Mob(tid)) = m.ai.target
                        && let Some((_, _, tpos, _)) = snap.iter().find(|(id, ..)| *id == tid)
                    {
                        m.ai.mov.set_wanted(tpos.x, tpos.y + 1.5, tpos.z, 1.25);
                    } else {
                        swim_step(m, 55, 13, 1.0);
                    }
                    if let Some(pp) = player_pos
                        && pp.distance_squared(m.position) <= 36.0
                        && (m.age + m.id) % 45 == 0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 0.0);
                    }
                }
                "alexsmobs:skunk" => {
                    // AvoidEntityGoal, BreedGoal, FloatGoal, FollowParentGoal, LookAtPlayerGoal, PanicGoal, RandomLookAroundGoal, RandomStrollGoal, SprayGoal, TemptGoal
                    float_in_water(m);
                    if m.hurt_time > 0 {
                        wander_step(m, 12, 11, 1.25);
                    } else if !m.is_baby() && m.extra.in_love > 0 {
                        wander_step(m, 25, 9, 0.95);
                    } else if held_item.as_deref() == Some("minecraft:sweet_berries")
                        && let Some(pp) = player_pos
                        && pp.distance_squared(m.position) <= 100.0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 1.05);
                    } else {
                        wander_step(m, 70, 11, 0.9);
                    }
                    if let Some(pp) = player_pos
                        && pp.distance_squared(m.position) <= 36.0
                        && (m.age + m.id) % 45 == 0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 0.0);
                    }
                }
                "alexsmobs:soul_vulture" => {
                    // AICirclePerch, AIFlyRandom, AITackleMelee, EntityAINearestTarget3D, HurtByTargetGoal, LookAtPlayerGoal, RandomLookAroundGoal
                    if let Some(Who::Mob(tid)) = m.ai.target
                        && let Some((_, _, tpos, _)) = snap.iter().find(|(id, ..)| *id == tid)
                    {
                        if tpos.distance_squared(m.position) <= 4.5 && (m.age + m.id) % 20 == 0 {
                            melee_hits.push((m.id, tid, 4.0, m.position));
                        } else {
                            m.ai.mov.set_wanted(tpos.x, tpos.y + 1.0, tpos.z, 1.3);
                        }
                    } else {
                        swim_step(m, 50, 15, 1.1);
                    }
                    if let Some(pp) = player_pos
                        && pp.distance_squared(m.position) <= 36.0
                        && (m.age + m.id) % 45 == 0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 0.0);
                    }
                }
                "alexsmobs:spectre" => {
                    // FlyGoal, TemptHeartGoal
                    if held_item.as_deref() == Some("alexsmobs:soul_heart")
                        && let Some(pp) = player_pos
                        && pp.distance_squared(m.position) <= 144.0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y + 1.5, pp.z, 1.15);
                    } else {
                        swim_step(m, 55, 17, 1.05);
                    }
                }
                "alexsmobs:stradpole" => {
                    // LookAtPlayerGoal, RandomLookAroundGoal, StradpoleAISwim
                    swim_step(m, 45, 11, 1.0);
                    if let Some(pp) = player_pos
                        && pp.distance_squared(m.position) <= 25.0
                        && (m.age + m.id) % 40 == 0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 0.0);
                    }
                }
                "alexsmobs:sugar_glider" => {
                    // AnimalAIWanderRanged, BreedGoal, FloatGoal, FlyingAIFollowOwner, GlideGoal, LookAtPlayerGoal, PanicGoal, RandomLookAroundGoal, SitWhenOrderedToGoal, TemptGoal
                    float_in_water(m);
                    if m.extra.sitting {
                        m.ai.mov.set_wanted(m.position.x, m.position.y, m.position.z, 0.0);
                        continue;
                    }
                    if m.hurt_time > 0 {
                        wander_step(m, 12, 11, 1.25);
                    } else if m.extra.tame && m.ai.target.is_none()
                        && let Some(pp) = player_pos
                        && pp.distance_squared(m.position) > 64.0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y + 1.0, pp.z, 1.2);
                    } else if !m.is_baby() && m.extra.in_love > 0 {
                        wander_step(m, 25, 9, 0.95);
                    } else if held_item.as_deref() == Some("minecraft:honeycomb")
                        && let Some(pp) = player_pos
                        && pp.distance_squared(m.position) <= 100.0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 1.1);
                    } else {
                        wander_step(m, 65, 11, 0.95);
                    }
                    if let Some(pp) = player_pos
                        && pp.distance_squared(m.position) <= 36.0
                        && (m.age + m.id) % 45 == 0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 0.0);
                    }
                }
                "alexsmobs:sunbird" => {
                    // LookAtPlayerGoal, RandomFlyGoal, RandomLookAroundGoal
                    swim_step(m, 55, 19, 1.15);
                    if let Some(pp) = player_pos
                        && pp.distance_squared(m.position) <= 49.0
                        && (m.age + m.id) % 50 == 0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 0.0);
                    }
                }
                "alexsmobs:tarantula_hawk" => {
                    // AIBury, AIFleeRoadrunners, AIMelee, BreedGoal, FloatGoal, FollowOwner, HurtByTargetGoal, LookAtPlayerGoal, OwnerHurtByTargetGoal, OwnerHurtTargetGoal, RandomFlyGoal, RandomLookAroundGoal, SitWhenOrderedToGoal, TemptGoal
                    float_in_water(m);
                    if m.extra.sitting {
                        m.ai.mov.set_wanted(m.position.x, m.position.y, m.position.z, 0.0);
                        continue;
                    }
                    if let Some((_, _, rpos, _)) = snap.iter().find(|(_, k, pos, _)| {
                        k == "alexsmobs:roadrunner" && pos.distance_squared(m.position) < 144.0
                    }) {
                        let away = m.position.subtract(*rpos);
                        m.ai.mov.set_wanted(m.position.x + away.x, m.position.y + 1.5, m.position.z + away.z, 1.35);
                    } else if m.extra.tame && m.ai.target.is_none()
                        && let Some(pp) = player_pos
                        && pp.distance_squared(m.position) > 64.0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y + 1.2, pp.z, 1.25);
                    } else if !m.is_baby() && m.extra.in_love > 0 {
                        swim_step(m, 25, 9, 1.0);
                    } else if held_item.as_deref() == Some("minecraft:fermented_spider_eye")
                        && let Some(pp) = player_pos
                        && pp.distance_squared(m.position) <= 100.0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y + 1.0, pp.z, 1.1);
                    } else if let Some(Who::Mob(tid)) = m.ai.target
                        && let Some((_, _, tpos, _)) = snap.iter().find(|(id, ..)| *id == tid)
                    {
                        if tpos.distance_squared(m.position) <= 4.5 && (m.age + m.id) % 18 == 0 {
                            melee_hits.push((m.id, tid, 5.0, m.position));
                        } else {
                            m.ai.mov.set_wanted(tpos.x, tpos.y + 0.5, tpos.z, 1.3);
                        }
                    } else {
                        swim_step(m, 45, 13, 1.1);
                    }
                    if let Some(pp) = player_pos
                        && pp.distance_squared(m.position) <= 36.0
                        && (m.age + m.id) % 45 == 0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 0.0);
                    }
                }
                "alexsmobs:toucan" => {
                    // AIPlantTrees, AIWanderIdle, BreedGoal, FloatGoal, FlyingAITargetDroppedItems, LookAtPlayerGoal, PanicGoal, RandomLookAroundGoal, TemptGoal
                    float_in_water(m);
                    if m.hurt_time > 0 {
                        swim_step(m, 12, 13, 1.3);
                    } else if !m.is_baby() && m.extra.in_love > 0 {
                        swim_step(m, 25, 9, 1.05);
                    } else if matches!(held_item.as_deref(), Some("minecraft:apple" | "minecraft:melon_slice" | "minecraft:sweet_berries" | "alexsmobs:banana"))
                        && let Some(pp) = player_pos
                        && pp.distance_squared(m.position) <= 100.0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y + 1.0, pp.z, 1.15);
                    } else {
                        swim_step(m, 50, 13, 1.05);
                    }
                    if let Some(pp) = player_pos
                        && pp.distance_squared(m.position) <= 36.0
                        && (m.age + m.id) % 45 == 0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 0.0);
                    }
                }
                "alexsmobs:underminer" => {
                    // FloatGoal, LookAtPlayerGoal, MeleeAttackGoal, MineGoal, MonsterAIWalkThroughHallsOfStructure, RandomLookAroundGoal
                    float_in_water(m);
                    if let Some(Who::Mob(tid)) = m.ai.target
                        && let Some((_, _, tpos, _)) = snap.iter().find(|(id, ..)| *id == tid)
                    {
                        if tpos.distance_squared(m.position) <= 4.0 && (m.age + m.id) % 20 == 0 {
                            melee_hits.push((m.id, tid, 3.0, m.position));
                        } else {
                            m.ai.mov.set_wanted(tpos.x, tpos.y, tpos.z, 1.15);
                        }
                    } else {
                        wander_step(m, 75, 13, 0.9);
                    }
                    if let Some(pp) = player_pos
                        && pp.distance_squared(m.position) <= 36.0
                        && (m.age + m.id) % 45 == 0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 0.0);
                    }
                }
                "alexsmobs:cachalot_echo"
                | "alexsmobs:centipede_body"
                | "alexsmobs:comb_jelly"
                | "alexsmobs:enderiophage_rocket"
                | "alexsmobs:fart"
                | "alexsmobs:hemolymph"
                | "alexsmobs:ice_shard"
                | "alexsmobs:mob_projectile"
                | "alexsmobs:sand_shot"
                | "alexsmobs:straddleboard"
                | "alexsmobs:tendon_segment"
                | "alexsmobs:vine_lasso"
                | "alexsmobs:void_portal"
                | "alexsmobs:void_worm_shot" => {
                    // Non-AI multipart segments, projectiles, and utility entities
                }
                _ => {}
            }
        }

        for (pos, egg_id) in egg_places {
            if let Some(egg_state) = self.pack.assets.registry.default_state(egg_id) {
                self.with_level(|b, level, ticks| {
                    b.set_block(level, ticks, BlockPos::new(pos[0], pos[1], pos[2]), egg_state, 0);
                });
            }
        }
        for (attacker, target, dmg, at) in melee_hits {
            self.mob_hits_mob(
                target,
                dmg,
                Damage {
                    kind: DamageKind::MobAttack,
                    attacker: Some(Who::Mob(attacker)),
                    from: Some([at.x, at.y, at.z]),
                    attacker_species: None,
                },
            );
        }
    }
}
