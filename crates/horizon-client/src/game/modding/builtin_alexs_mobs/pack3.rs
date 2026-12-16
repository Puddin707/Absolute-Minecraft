//! Alex's Mobs Pack 3 AI behaviors (28 remaining Citadel mobs):
//! Crocodile, Elephant, Emu, Enderiophage, Farseer, Frilled Shark, Froststalker,
//! Gazelle, Gelada Monkey, Gorilla, Guster, Kangaroo, Leafcutter Ant, Moose, Orca,
//! Potoo, Raccoon extras, Rhinoceros, Sea Bear, Shoebill, Skelewag, Snow Leopard,
//! Straddler, Tasmanian Devil, Tiger, Tusklin, Void Worm, Warped Mosco.

use crate::game::Game;
use horizon_client::mobs::{Damage, DamageKind, Mob, Who};
use horizon_core::geometry::Vec3;

#[inline]
fn float_in_water(m: &mut Mob) {
    if m.fluids.in_water && m.velocity.y < 0.08 {
        m.velocity.y += 0.04;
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
    /// Per-tick AI & Citadel animation trigger loop for Pack 3 Alex's Mobs.
    pub(crate) fn tick_pack3(&mut self) {
        if self.remote.is_some() {
            return;
        }
        let player_pos = self.player.as_ref().map(|p| p.position);
        let held_item: Option<String> = self.held().map(|s| s.item.to_string());
        let facts = self.res.facts();
        let mut egg_places: Vec<([i32; 3], &'static str)> = Vec::new();
        let snap: Vec<(u32, String, Vec3, bool)> = self
            .mobs
            .iter()
            .filter(|m| !m.removed && m.alive())
            .map(|m| (m.id, m.kind.id.clone(), m.position, m.is_baby()))
            .collect();
        let mut melee_hits: Vec<(u32, u32, f32, Vec3)> = Vec::new();

        for m in &mut self.mobs {
            if m.removed || !m.alive() {
                continue;
            }
            if m.extra.ints[0] != 0 {
                m.extra.ints[1] += 1;
            }

            match m.kind.id.as_str() {
                "alexsmobs:crocodile" => {
                    // BreathAirGoal, TryFindWaterGoal, AnimalAIFindWater, AnimalAILeaveWater, SitWhenOrderedToGoal,
                    // CrocodileAIRandomSwimming, CrocodileAIMelee, LayEggGoal, LookAtPlayerGoal, RandomLookAroundGoal
                    if m.extra.sitting {
                        m.ai.mov.set_wanted(m.position.x, m.position.y, m.position.z, 0.0);
                        continue;
                    }
                    if m.fluids.in_water && (m.age + m.id) % 100 < 20 {
                        m.velocity.y = m.velocity.y.max(0.05);
                    }
                    // LayEggGoal: when pregnant (`extra.flag`), seek nearby sand and lay `alexsmobs:crocodile_egg`.
                    if m.extra.flag && m.ai.target.is_none() {
                        let bx = m.position.x.floor() as i32;
                        let by = m.position.y.floor() as i32;
                        let bz = m.position.z.floor() as i32;
                        let on_sand = facts.get(self.world.block(bx, by - 1, bz)).name.contains("sand");
                        if on_sand && facts.is_air(self.world.block(bx, by, bz)) {
                            egg_places.push(([bx, by, bz], "alexsmobs:crocodile_egg"));
                            m.extra.flag = false;
                        } else if (m.age + m.id) % 40 == 0 {
                            wander_step(m, 40, 9, 1.0);
                        }
                    }
                    if let Some(Who::Mob(tid)) = m.ai.target
                        && let Some((_, _, tpos, _)) = snap.iter().find(|(id, ..)| *id == tid)
                    {
                        let d2 = tpos.distance_squared(m.position);
                        if d2 <= 6.25 && m.extra.ints[0] == 0 {
                            m.extra.ints[0] = if m.fluids.in_water { 2 } else { 1 }; // DEATHROLL / LUNGE
                            m.extra.ints[1] = 0;
                        } else {
                            m.ai.mov.set_wanted(tpos.x, tpos.y, tpos.z, 1.25);
                        }
                        if m.extra.ints[0] != 0 && m.extra.ints[1] == 10 && d2 <= 7.5 {
                            melee_hits.push((m.id, tid, 10.0, m.position));
                        }
                    } else if m.ai.target.is_none() {
                        wander_step(m, 95, 13, 0.9);
                    }
                    tick_anim_done(m, match m.extra.ints[0] { 1 => 23, 2 => 40, _ => 0 });
                }
                "alexsmobs:elephant" => {
                    // FloatGoal, BreedGoal, FollowParentGoal, PanicGoal, AvoidEntityGoal, CreatureAITargetItems,
                    // ElephantAIFollowCaravan, ElephantAIForageLeaves, ElephantAIVillagerRide, SitWhenOrderedToGoal, TemptGoal
                    float_in_water(m);
                    if m.extra.sitting {
                        m.ai.mov.set_wanted(m.position.x, m.position.y, m.position.z, 0.0);
                        continue;
                    }
                    if m.is_baby()
                        && let Some((_, _, ppos, _)) = snap.iter().find(|(id, k, _, b)| *id != m.id && k == "alexsmobs:elephant" && !*b)
                        && ppos.distance_squared(m.position) > 16.0
                    {
                        m.ai.mov.set_wanted(ppos.x, ppos.y, ppos.z, 1.1);
                    }
                    if let Some(Who::Mob(tid)) = m.ai.target
                        && let Some((_, _, tpos, _)) = snap.iter().find(|(id, ..)| *id == tid)
                    {
                        let d2 = tpos.distance_squared(m.position);
                        if d2 <= 12.25 && m.extra.ints[0] == 0 {
                            m.extra.ints[0] = 4; // ANIMATION_STOMP (20t, trigger 17)
                            m.extra.ints[1] = 0;
                        } else {
                            m.ai.mov.set_wanted(tpos.x, tpos.y, tpos.z, 1.2);
                        }
                        if m.extra.ints[0] == 4 && m.extra.ints[1] == 17 && d2 <= 14.0 {
                            melee_hits.push((m.id, tid, 10.0, m.position));
                        }
                    } else {
                        wander_step(m, 110, 15, 0.85);
                    }
                    tick_anim_done(m, match m.extra.ints[0] { 1 | 4 | 7 => 20, 2 | 6 => 30, 3 | 5 => 25, _ => 0 });
                }
                "alexsmobs:emu" => {
                    // FloatGoal, BreedGoal, FollowParentGoal, AnimalAIHerdPanic, AnimalAIWanderRanged, LookAtPlayerGoal, RandomLookAroundGoal, TemptGoal
                    float_in_water(m);
                    if m.is_baby()
                        && let Some((_, _, ppos, _)) = snap.iter().find(|(id, k, _, b)| *id != m.id && k == "alexsmobs:emu" && !*b)
                        && ppos.distance_squared(m.position) > 9.0
                    {
                        m.ai.mov.set_wanted(ppos.x, ppos.y, ppos.z, 1.2);
                    }
                    if let Some(Who::Mob(tid)) = m.ai.target
                        && let Some((_, _, tpos, _)) = snap.iter().find(|(id, ..)| *id == tid)
                    {
                        let d2 = tpos.distance_squared(m.position);
                        if d2 <= 5.0 && m.extra.ints[0] == 0 {
                            m.extra.ints[0] = 4; // ANIMATION_SCRATCH (20t, trigger 8)
                            m.extra.ints[1] = 0;
                        } else {
                            m.ai.mov.set_wanted(tpos.x, tpos.y, tpos.z, 1.25);
                        }
                        if m.extra.ints[0] == 4 && m.extra.ints[1] == 8 && d2 <= 6.25 {
                            melee_hits.push((m.id, tid, 3.0, m.position));
                        }
                    } else {
                        wander_step(m, 80, 15, 0.95);
                    }
                    tick_anim_done(m, match m.extra.ints[0] { 1 | 2 => 10, 3 => 25, 4 => 20, 5 => 30, _ => 0 });
                }
                "alexsmobs:enderiophage" => {
                    // FloatGoal, HurtByTargetGoal, EntityAINearestTarget3D, FlyTowardsTarget
                    float_in_water(m);
                    if let Some(Who::Mob(tid)) = m.ai.target
                        && let Some((_, _, tpos, _)) = snap.iter().find(|(id, ..)| *id == tid)
                    {
                        m.ai.mov.set_wanted(tpos.x, tpos.y + 0.5, tpos.z, 1.3);
                        if tpos.distance_squared(m.position) <= 2.25 && (m.age + m.id) % 20 == 0 {
                            melee_hits.push((m.id, tid, 2.0, m.position));
                        }
                    } else {
                        wander_step(m, 70, 13, 1.0);
                    }
                }
                "alexsmobs:farseer" => {
                    // FloatGoal, HurtByTargetGoal, LookAtPlayerGoal, RandomFlyGoal, RandomLookAroundGoal
                    float_in_water(m);
                    if let Some(Who::Mob(tid)) = m.ai.target
                        && let Some((_, _, tpos, _)) = snap.iter().find(|(id, ..)| *id == tid)
                    {
                        m.ai.mov.set_wanted(tpos.x, tpos.y + 1.0, tpos.z, 1.25);
                        if tpos.distance_squared(m.position) <= 9.0 && (m.age + m.id) % 25 == 0 {
                            melee_hits.push((m.id, tid, 4.5, m.position));
                        }
                    } else {
                        wander_step(m, 75, 17, 1.0);
                    }
                    tick_anim_done(m, if m.extra.ints[0] == 1 { 50 } else { 0 });
                }
                "alexsmobs:frilled_shark" => {
                    // TryFindWaterGoal, AnimalAISwimBottom, FollowBoatGoal, RandomLookAroundGoal
                    if let Some(Who::Mob(tid)) = m.ai.target
                        && let Some((_, _, tpos, _)) = snap.iter().find(|(id, ..)| *id == tid)
                    {
                        let d2 = tpos.distance_squared(m.position);
                        if d2 <= 4.0 && m.extra.ints[0] == 0 {
                            m.extra.ints[0] = 1; // ANIMATION_ATTACK (17t, trigger 12)
                            m.extra.ints[1] = 0;
                        } else {
                            m.ai.mov.set_wanted(tpos.x, tpos.y, tpos.z, 1.2);
                        }
                        if m.extra.ints[0] == 1 && m.extra.ints[1] == 12 && d2 <= 5.0 {
                            melee_hits.push((m.id, tid, 3.0, m.position));
                        }
                    } else {
                        wander_step(m, 80, 15, 0.9);
                    }
                    tick_anim_done(m, if m.extra.ints[0] == 1 { 17 } else { 0 });
                }
                "alexsmobs:froststalker" => {
                    // FloatGoal, AIAvoidFire, AnimalAIFindWater, AnimalAILeaveWater, AnimalAIWanderRanged, FroststalkerAIFollowLeader, FroststalkerAIMelee, LookAtPlayerGoal, RandomLookAroundGoal
                    float_in_water(m);
                    if let Some(Who::Mob(tid)) = m.ai.target
                        && let Some((_, _, tpos, _)) = snap.iter().find(|(id, ..)| *id == tid)
                    {
                        let d2 = tpos.distance_squared(m.position);
                        if d2 <= 4.84 && m.extra.ints[0] == 0 {
                            m.extra.ints[0] = 1 + ((m.age as i32) % 4);
                            m.extra.ints[1] = 0;
                        } else {
                            m.ai.mov.set_wanted(tpos.x, tpos.y, tpos.z, 1.3);
                        }
                        if m.extra.ints[0] != 0 && m.extra.ints[1] == 7 && d2 <= 6.25 {
                            melee_hits.push((m.id, tid, 4.5, m.position));
                        }
                    } else {
                        wander_step(m, 75, 15, 1.0);
                    }
                    tick_anim_done(m, match m.extra.ints[0] { 1 => 13, 2 => 11, 3..=5 => 12, _ => 0 });
                }
                "alexsmobs:gazelle" => {
                    // FloatGoal, BreedGoal, FollowParentGoal, AnimalAIHerdPanic, AnimalAIWanderRanged, LookAtPlayerGoal, RandomLookAroundGoal, TemptGoal
                    float_in_water(m);
                    if m.is_baby()
                        && let Some((_, _, ppos, _)) = snap.iter().find(|(id, k, _, b)| *id != m.id && k == "alexsmobs:gazelle" && !*b)
                        && ppos.distance_squared(m.position) > 9.0
                    {
                        m.ai.mov.set_wanted(ppos.x, ppos.y, ppos.z, 1.25);
                    }
                    wander_step(m, 70, 15, 1.05);
                    tick_anim_done(m, match m.extra.ints[0] { 1 => 20, 2 => 14, 3 => 30, _ => 0 });
                }
                "alexsmobs:gelada_monkey" => {
                    // FloatGoal, BreedGoal, FollowParentGoal, AIClearGrass, AnimalAIHerdPanic, LookAtPlayerGoal, RandomLookAroundGoal, TemptGoal
                    float_in_water(m);
                    if let Some(Who::Mob(tid)) = m.ai.target
                        && let Some((_, _, tpos, _)) = snap.iter().find(|(id, ..)| *id == tid)
                    {
                        let d2 = tpos.distance_squared(m.position);
                        if d2 <= 4.0 && m.extra.ints[0] == 0 {
                            m.extra.ints[0] = 2; // ANIMATION_SWIPE_L (13t, trigger 7)
                            m.extra.ints[1] = 0;
                        } else {
                            m.ai.mov.set_wanted(tpos.x, tpos.y, tpos.z, 1.2);
                        }
                        if m.extra.ints[0] == 2 && m.extra.ints[1] == 7 && d2 <= 5.0 {
                            melee_hits.push((m.id, tid, 4.0, m.position));
                        }
                    } else {
                        wander_step(m, 85, 13, 0.9);
                    }
                    tick_anim_done(m, match m.extra.ints[0] { 1 | 2 => 13, 3 | 4 => 35, _ => 0 });
                }
                "alexsmobs:gorilla" => {
                    // FloatGoal, AnimalAIRideParent, CreatureAITargetItems, GorillaAIChargeLooker, GorillaAIFollowCaravan, GorillaAIForageLeaves, SitWhenOrderedToGoal, TameableAITempt
                    float_in_water(m);
                    if m.extra.sitting {
                        m.ai.mov.set_wanted(m.position.x, m.position.y, m.position.z, 0.0);
                        continue;
                    }
                    if let Some(Who::Mob(tid)) = m.ai.target
                        && let Some((_, _, tpos, _)) = snap.iter().find(|(id, ..)| *id == tid)
                    {
                        let d2 = tpos.distance_squared(m.position);
                        if d2 <= 6.25 && m.extra.ints[0] == 0 {
                            m.extra.ints[0] = 4; // ANIMATION_ATTACK (20t, trigger 10)
                            m.extra.ints[1] = 0;
                        } else {
                            m.ai.mov.set_wanted(tpos.x, tpos.y, tpos.z, 1.2);
                        }
                        if m.extra.ints[0] == 4 && m.extra.ints[1] == 10 && d2 <= 7.5 {
                            melee_hits.push((m.id, tid, 7.0, m.position));
                        }
                    } else {
                        wander_step(m, 95, 13, 0.9);
                    }
                    tick_anim_done(m, match m.extra.ints[0] { 1 | 2 | 4 => 20, 3 => 40, _ => 0 });
                }
                "alexsmobs:guster" => {
                    // AnimalAIWanderRanged, HurtByTargetGoal, LookAtPlayerGoal, MeleeGoal, NearestAttackableTargetGoal
                    if let Some(Who::Mob(tid)) = m.ai.target
                        && let Some((_, _, tpos, _)) = snap.iter().find(|(id, ..)| *id == tid)
                    {
                        m.ai.mov.set_wanted(tpos.x, tpos.y, tpos.z, 1.2);
                        if tpos.distance_squared(m.position) <= 4.0 && (m.age + m.id) % 20 == 0 {
                            melee_hits.push((m.id, tid, 1.0, m.position));
                        }
                    } else {
                        wander_step(m, 65, 17, 1.0);
                    }
                }
                "alexsmobs:kangaroo" => {
                    // FloatGoal, AnimalAIRideParent, AnimalAIWanderRanged, KangarooAIMelee, LookAtPlayerGoal, RandomLookAroundGoal, SitWhenOrderedToGoal, TameableAIFollowOwner, TemptGoal
                    float_in_water(m);
                    if m.extra.sitting {
                        m.ai.mov.set_wanted(m.position.x, m.position.y, m.position.z, 0.0);
                        continue;
                    }
                    if m.extra.tame && m.ai.target.is_none() && let Some(pp) = player_pos && pp.distance_squared(m.position) > 36.0 {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 1.15);
                    }
                    if let Some(Who::Mob(tid)) = m.ai.target
                        && let Some((_, _, tpos, _)) = snap.iter().find(|(id, ..)| *id == tid)
                    {
                        let d2 = tpos.distance_squared(m.position);
                        if d2 <= 5.0 && m.extra.ints[0] == 0 {
                            m.extra.ints[0] = 2; // ANIMATION_KICK (15t, trigger 8)
                            m.extra.ints[1] = 0;
                        } else {
                            m.ai.mov.set_wanted(tpos.x, tpos.y, tpos.z, 1.25);
                        }
                        if m.extra.ints[0] == 2 && m.extra.ints[1] == 8 && d2 <= 6.25 {
                            let bonus = f32::from(m.extra.ints[2].clamp(0, 4) as u16) * 2.5;
                            melee_hits.push((m.id, tid, 4.0 + bonus, m.position));
                        }
                    } else {
                        wander_step(m, 80, 15, 1.0);
                    }
                    tick_anim_done(m, match m.extra.ints[0] { 1 => 30, 2 => 15, 3 | 4 => 13, _ => 0 });
                }
                "alexsmobs:leafcutter_ant" => {
                    // FloatGoal, AngerGoal, AnimalAIWanderRanged, LeafcutterAntAIFollowCaravan, LeafcutterAntAIForageLeaves, ReturnToHiveGoal, LookAtPlayerGoal, RandomLookAroundGoal, TameableAITempt
                    float_in_water(m);
                    if let Some(Who::Mob(tid)) = m.ai.target
                        && let Some((_, _, tpos, _)) = snap.iter().find(|(id, ..)| *id == tid)
                    {
                        m.ai.mov.set_wanted(tpos.x, tpos.y, tpos.z, 1.25);
                        if tpos.distance_squared(m.position) <= 2.25 && (m.age + m.id) % 15 == 0 {
                            melee_hits.push((m.id, tid, 2.0, m.position));
                        }
                    } else {
                        wander_step(m, 60, 11, 0.95);
                    }
                }
                "alexsmobs:moose" => {
                    // FloatGoal, AnimalAIPanicBaby, AnimalAIWanderRanged, FollowParentGoal, LookAtPlayerGoal, MooseAIJostle, TemptGoal
                    float_in_water(m);
                    if let Some(Who::Mob(tid)) = m.ai.target
                        && let Some((_, _, tpos, _)) = snap.iter().find(|(id, ..)| *id == tid)
                    {
                        let d2 = tpos.distance_squared(m.position);
                        if d2 <= 6.25 && m.extra.ints[0] == 0 {
                            m.extra.ints[0] = 2; // ANIMATION_ATTACK (15t, trigger 8)
                            m.extra.ints[1] = 0;
                        } else {
                            m.ai.mov.set_wanted(tpos.x, tpos.y, tpos.z, 1.2);
                        }
                        if m.extra.ints[0] == 2 && m.extra.ints[1] == 8 && d2 <= 7.5 {
                            melee_hits.push((m.id, tid, 7.5, m.position));
                        }
                    } else {
                        wander_step(m, 100, 15, 0.9);
                    }
                    tick_anim_done(m, match m.extra.ints[0] { 1 => 30, 2 => 15, _ => 0 });
                }
                "alexsmobs:orca" => {
                    // FollowBoatGoal, LookAtPlayerGoal, OrcaAIJump, OrcaAIMelee, OrcaAIMeleeJump, SwimWithPlayerGoal
                    if let Some(Who::Mob(tid)) = m.ai.target
                        && let Some((_, _, tpos, _)) = snap.iter().find(|(id, ..)| *id == tid)
                    {
                        let d2 = tpos.distance_squared(m.position);
                        if d2 <= 7.5 && m.extra.ints[0] == 0 {
                            m.extra.ints[0] = 1; // ANIMATION_BITE (8t, trigger 4)
                            m.extra.ints[1] = 0;
                        } else {
                            m.ai.mov.set_wanted(tpos.x, tpos.y, tpos.z, 1.35);
                        }
                        if m.extra.ints[0] == 1 && m.extra.ints[1] == 4 && d2 <= 9.0 {
                            melee_hits.push((m.id, tid, 10.0, m.position));
                        }
                    } else {
                        wander_step(m, 85, 19, 1.0);
                    }
                    tick_anim_done(m, match m.extra.ints[0] { 1 => 8, 2 => 20, _ => 0 });
                }
                "alexsmobs:potoo" => {
                    // FloatGoal, BreedGoal, AIFlyIdle, AIMelee, AIPerch, PanicGoal, TemptGoal
                    float_in_water(m);
                    wander_step(m, 90, 13, 0.85);
                }
                "alexsmobs:raccoon" => {
                    // AnimalAILootChests, AnimalAIPanicBaby
                    if m.is_baby()
                        && let Some((_, _, ppos, _)) = snap.iter().find(|(id, k, _, b)| *id != m.id && k == "alexsmobs:raccoon" && !*b)
                        && ppos.distance_squared(m.position) > 9.0
                    {
                        m.ai.mov.set_wanted(ppos.x, ppos.y, ppos.z, 1.15);
                    }
                }
                "alexsmobs:rhinoceros" => {
                    // FloatGoal, AnimalAIPanicBaby, AnimalAIWanderRanged, DefendTrustedTargetGoal, FollowParentGoal, LookAtPlayerGoal, RandomLookAroundGoal, TemptGoal
                    float_in_water(m);
                    if let Some(Who::Mob(tid)) = m.ai.target
                        && let Some((_, _, tpos, _)) = snap.iter().find(|(id, ..)| *id == tid)
                    {
                        let d2 = tpos.distance_squared(m.position);
                        if d2 <= 6.25 && m.extra.ints[0] == 0 {
                            m.extra.ints[0] = 4; // ANIMATION_SLASH (30t, trigger 9)
                            m.extra.ints[1] = 0;
                        } else {
                            m.ai.mov.set_wanted(tpos.x, tpos.y, tpos.z, 1.3);
                        }
                        if m.extra.ints[0] == 4 && m.extra.ints[1] == 9 && d2 <= 7.5 {
                            melee_hits.push((m.id, tid, 8.0, m.position));
                        }
                    } else {
                        wander_step(m, 100, 15, 0.85);
                    }
                    tick_anim_done(m, match m.extra.ints[0] { 1 => 20, 2 => 35, 3 => 15, 4 => 30, _ => 0 });
                }
                "alexsmobs:sea_bear" => {
                    // AnimalAISwimBottom, AvoidCircleAI, NearestAttackableTargetGoal, TryFindWaterGoal
                    if let Some(Who::Mob(tid)) = m.ai.target
                        && let Some((_, _, tpos, _)) = snap.iter().find(|(id, ..)| *id == tid)
                    {
                        m.ai.mov.set_wanted(tpos.x, tpos.y, tpos.z, 1.25);
                        if tpos.distance_squared(m.position) <= 4.0 && (m.age + m.id) % 20 == 0 {
                            melee_hits.push((m.id, tid, 8.0, m.position));
                        }
                    } else {
                        wander_step(m, 85, 13, 0.9);
                    }
                    tick_anim_done(m, match m.extra.ints[0] { 1 => 17, 2 => 25, _ => 0 });
                }
                "alexsmobs:shoebill" => {
                    // AnimalAIWadeSwimming, CreatureAITargetItems, LookAtPlayerGoal, NearestAttackableTargetGoal, RandomLookAroundGoal, ShoebillAIFlightFlee, TemptGoal
                    float_in_water(m);
                    if let Some(Who::Mob(tid)) = m.ai.target
                        && let Some((_, _, tpos, _)) = snap.iter().find(|(id, ..)| *id == tid)
                    {
                        let d2 = tpos.distance_squared(m.position);
                        if d2 <= 4.0 && m.extra.ints[0] == 0 {
                            m.extra.ints[0] = 3; // ANIMATION_ATTACK (20t, trigger 9)
                            m.extra.ints[1] = 0;
                        } else {
                            m.ai.mov.set_wanted(tpos.x, tpos.y, tpos.z, 1.15);
                        }
                        if m.extra.ints[0] == 3 && m.extra.ints[1] == 9 && d2 <= 5.0 {
                            melee_hits.push((m.id, tid, 4.0, m.position));
                        }
                    } else {
                        wander_step(m, 95, 13, 0.85);
                    }
                    tick_anim_done(m, match m.extra.ints[0] { 1 => 40, 2 | 3 => 20, _ => 0 });
                }
                "alexsmobs:skelewag" => {
                    // HurtByTargetGoal, TryFindWaterGoal
                    if let Some(Who::Mob(tid)) = m.ai.target
                        && let Some((_, _, tpos, _)) = snap.iter().find(|(id, ..)| *id == tid)
                    {
                        let d2 = tpos.distance_squared(m.position);
                        if d2 <= 4.5 && m.extra.ints[0] == 0 {
                            m.extra.ints[0] = 1; // ANIMATION_STAB (10t, trigger 7)
                            m.extra.ints[1] = 0;
                        } else {
                            m.ai.mov.set_wanted(tpos.x, tpos.y, tpos.z, 1.25);
                        }
                        if m.extra.ints[0] == 1 && m.extra.ints[1] == 7 && d2 <= 5.5 {
                            melee_hits.push((m.id, tid, 3.0, m.position));
                        }
                    } else {
                        wander_step(m, 80, 15, 0.95);
                    }
                    tick_anim_done(m, match m.extra.ints[0] { 1 => 10, 2 => 25, _ => 0 });
                }
                "alexsmobs:snow_leopard" => {
                    // FloatGoal, AnimalAIPanicBaby, CreatureAITargetItems, FollowParentGoal, LookAtPlayerGoal
                    float_in_water(m);
                    if let Some(Who::Mob(tid)) = m.ai.target
                        && let Some((_, _, tpos, _)) = snap.iter().find(|(id, ..)| *id == tid)
                    {
                        let d2 = tpos.distance_squared(m.position);
                        if d2 <= 4.5 && m.extra.ints[0] == 0 {
                            m.extra.ints[0] = 1; // ANIMATION_ATTACK_R (13t, trigger 7)
                            m.extra.ints[1] = 0;
                        } else {
                            m.ai.mov.set_wanted(tpos.x, tpos.y, tpos.z, 1.3);
                        }
                        if m.extra.ints[0] != 0 && m.extra.ints[1] == 7 && d2 <= 5.5 {
                            melee_hits.push((m.id, tid, 6.0, m.position));
                        }
                    } else {
                        wander_step(m, 85, 15, 0.95);
                    }
                    tick_anim_done(m, if m.extra.ints[0] != 0 { 13 } else { 0 });
                }
                "alexsmobs:straddler" => {
                    // HurtByTargetGoal, LookAtPlayerGoal, NearestAttackableTargetGoal, RandomLookAroundGoal, StraddlerAIShoot
                    if let Some(Who::Mob(tid)) = m.ai.target
                        && let Some((_, _, tpos, _)) = snap.iter().find(|(id, ..)| *id == tid)
                    {
                        let d2 = tpos.distance_squared(m.position);
                        if d2 <= 144.0 && m.extra.ints[0] == 0 {
                            m.extra.ints[0] = 1; // ANIMATION_LAUNCH (30t, trigger 20)
                            m.extra.ints[1] = 0;
                        } else {
                            m.ai.mov.set_wanted(tpos.x, tpos.y, tpos.z, 1.0);
                        }
                    } else {
                        wander_step(m, 95, 13, 0.85);
                    }
                    tick_anim_done(m, if m.extra.ints[0] == 1 { 30 } else { 0 });
                }
                "alexsmobs:tasmanian_devil" => {
                    // FloatGoal, CreatureAITargetItems, LookAtPlayerGoal, NearestAttackableTargetGoal, RandomLookAroundGoal
                    float_in_water(m);
                    if let Some(Who::Mob(tid)) = m.ai.target
                        && let Some((_, _, tpos, _)) = snap.iter().find(|(id, ..)| *id == tid)
                    {
                        let d2 = tpos.distance_squared(m.position);
                        if d2 <= 3.5 && m.extra.ints[0] == 0 {
                            m.extra.ints[0] = 2; // ANIMATION_ATTACK (8t, trigger 5)
                            m.extra.ints[1] = 0;
                        } else {
                            m.ai.mov.set_wanted(tpos.x, tpos.y, tpos.z, 1.25);
                        }
                        if m.extra.ints[0] == 2 && m.extra.ints[1] == 5 && d2 <= 4.5 {
                            melee_hits.push((m.id, tid, 2.0, m.position));
                        }
                    } else {
                        // TemptGoal (`TASMANIAN_DEVIL_HOWLING_FOODS`): follow nearby player holding raw meat/rotten flesh
                        let tempted = held_item.as_deref().is_some_and(|item| {
                            matches!(
                                item,
                                "minecraft:rotten_flesh" | "minecraft:beef" | "minecraft:porkchop" | "minecraft:mutton" | "minecraft:chicken"
                            )
                        });
                        if tempted
                            && let Some(pp) = player_pos
                            && pp.distance_squared(m.position) <= 100.0
                            && pp.distance_squared(m.position) > 6.25
                        {
                            m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 1.1);
                        } else {
                            wander_step(m, 75, 13, 0.95);
                        }
                    }
                    tick_anim_done(m, match m.extra.ints[0] { 1 => 40, 2 => 8, _ => 0 });
                }
                "alexsmobs:tiger" => {
                    // FloatGoal, AIMelee, AngerGoal, AnimalAIPanicBaby, AnimalAIWanderRanged, CreatureAITargetItems, FollowParentGoal, LookAtPlayerGoal, RandomLookAroundGoal
                    float_in_water(m);
                    if let Some(Who::Mob(tid)) = m.ai.target
                        && let Some((_, _, tpos, _)) = snap.iter().find(|(id, ..)| *id == tid)
                    {
                        let d2 = tpos.distance_squared(m.position);
                        if d2 <= 5.5 && m.extra.ints[0] == 0 {
                            m.extra.ints[0] = 2; // ANIMATION_PAW_L (15t, trigger 8)
                            m.extra.ints[1] = 0;
                        } else {
                            m.ai.mov.set_wanted(tpos.x, tpos.y, tpos.z, 1.35);
                        }
                        if (m.extra.ints[0] == 1 || m.extra.ints[0] == 2) && m.extra.ints[1] == 8 && d2 <= 6.5 {
                            melee_hits.push((m.id, tid, 12.0, m.position));
                        }
                    } else {
                        wander_step(m, 90, 15, 0.95);
                    }
                    tick_anim_done(m, match m.extra.ints[0] { 1 | 2 => 15, 3 => 45, 4 => 20, _ => 0 });
                }
                "alexsmobs:tusklin" => {
                    // FloatGoal, AnimalAIMeleeNearby, AnimalAIPanicBaby, AnimalAIWanderRanged, FollowParentGoal, LookAtPlayerGoal, RandomLookAroundGoal, TameableAIRide
                    float_in_water(m);
                    if let Some(Who::Mob(tid)) = m.ai.target
                        && let Some((_, _, tpos, _)) = snap.iter().find(|(id, ..)| *id == tid)
                    {
                        let d2 = tpos.distance_squared(m.position);
                        if d2 <= 5.5 && m.extra.ints[0] == 0 {
                            m.extra.ints[0] = 2; // ANIMATION_GORE_L (25t, trigger 6)
                            m.extra.ints[1] = 0;
                        } else {
                            m.ai.mov.set_wanted(tpos.x, tpos.y, tpos.z, 1.25);
                        }
                        if m.extra.ints[0] != 0 && m.extra.ints[1] == 6 && d2 <= 6.5 {
                            melee_hits.push((m.id, tid, 9.0, m.position));
                        }
                    } else {
                        wander_step(m, 85, 13, 0.9);
                    }
                    tick_anim_done(m, match m.extra.ints[0] { 1 => 26, 2 | 3 => 25, 4 | 5 => 15, _ => 0 });
                }
                "alexsmobs:triops" => {
                    // AnimalAISwimBottom, BreedGoal, CreatureAITargetItems, LayEggGoal, PanicGoal
                    if m.fluids.in_water && (m.age + m.id) % 50 == 0 {
                        wander_step(m, 50, 7, 1.0);
                    }
                    if m.hurt_time > 0 {
                        let ox = ((m.age.wrapping_mul(29) % 11) as f64) - 5.0;
                        let oz = ((m.age.wrapping_mul(41) % 11) as f64) - 5.0;
                        m.ai.mov.set_wanted(m.position.x + ox, m.position.y, m.position.z + oz, 1.3);
                    }
                    if !m.is_baby() && m.extra.in_love > 0 && (m.age + m.id) % 20 == 0 {
                        // BreedGoal / LayEggGoal: seek partner or lay triops eggs
                        m.extra.flag = true;
                    }
                    if m.extra.flag && m.fluids.in_water {
                        let bx = m.position.x.floor() as i32;
                        let by = m.position.y.floor() as i32;
                        let bz = m.position.z.floor() as i32;
                        if facts.get(self.world.block(bx, by - 1, bz)).name.contains("sand") {
                            egg_places.push(([bx, by, bz], "alexsmobs:triops_eggs"));
                            m.extra.flag = false;
                        }
                    }
                }
                "alexsmobs:hummingbird" => {
                    // FloatGoal, BreedGoal, FollowParentGoal, HummingbirdAIPollinate, TemptGoal
                    float_in_water(m);
                    let tempted = held_item.as_deref().is_some_and(|id| {
                        id.contains("flower") || id == "minecraft:sugar"
                    });
                    if tempted
                        && let Some(pp) = player_pos
                        && pp.distance_squared(m.position) <= 100.0
                        && pp.distance_squared(m.position) > 4.0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y + 1.2, pp.z, 1.2);
                    } else if !m.is_baby() && m.extra.in_love > 0 {
                        // BreedGoal / HummingbirdAIPollinate
                        wander_step(m, 30, 7, 1.1);
                    } else if (m.age + m.id) % 35 == 0 {
                        // Pollinate / hover near flowers or feeder
                        let ox = ((m.age.wrapping_mul(19) % 9) as f64) - 4.0;
                        let oz = ((m.age.wrapping_mul(31) % 9) as f64) - 4.0;
                        m.ai.mov.set_wanted(m.position.x + ox, m.position.y + 0.5, m.position.z + oz, 1.15);
                    }
                }
                "alexsmobs:terrapin" => {
                    // AnimalAIFindWater, AnimalAILeaveWater, LayEggGoal, LookAtPlayerGoal, MateGoal (BreedGoal), PanicGoal, TemptGoal
                    if m.hurt_time > 0 {
                        let ox = ((m.age.wrapping_mul(37) % 13) as f64) - 6.0;
                        let oz = ((m.age.wrapping_mul(53) % 13) as f64) - 6.0;
                        m.ai.mov.set_wanted(m.position.x + ox, m.position.y, m.position.z + oz, 1.25);
                    }
                    if !m.fluids.in_water && (m.age + m.id) % 80 == 0 {
                        wander_step(m, 80, 9, 0.85);
                    } else if m.fluids.in_water && (m.age + m.id) % 60 == 0 {
                        wander_step(m, 60, 11, 1.0);
                    }
                    if !m.is_baby() && m.extra.in_love > 0 {
                        // MateGoal / BreedGoal
                        m.extra.flag = true;
                    }
                    if m.extra.flag && !m.fluids.in_water {
                        let bx = m.position.x.floor() as i32;
                        let by = m.position.y.floor() as i32;
                        let bz = m.position.z.floor() as i32;
                        if facts.get(self.world.block(bx, by - 1, bz)).name.contains("sand") {
                            egg_places.push(([bx, by, bz], "alexsmobs:terrapin_egg"));
                            m.extra.flag = false;
                        }
                    }
                    if let Some(pp) = player_pos
                        && pp.distance_squared(m.position) <= 36.0
                        && (m.age + m.id) % 40 == 0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 0.0);
                    }
                }
                "alexsmobs:void_worm" => {
                    // AIEnterPortal, AIFlyIdle
                    if let Some(Who::Mob(tid)) = m.ai.target
                        && let Some((_, _, tpos, _)) = snap.iter().find(|(id, ..)| *id == tid)
                    {
                        m.ai.mov.set_wanted(tpos.x, tpos.y, tpos.z, 1.4);
                        if tpos.distance_squared(m.position) <= 12.25 && (m.age + m.id) % 20 == 0 {
                            melee_hits.push((m.id, tid, 5.0, m.position));
                        }
                    } else if let Some(pp) = player_pos
                        && pp.distance_squared(m.position) <= 1024.0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y + 4.0, pp.z, 1.2);
                    } else {
                        wander_step(m, 70, 25, 1.1);
                    }
                }
                "alexsmobs:warped_toad" => {
                    // FloatGoal, AnimalAIFindWater, AnimalAILeapRandomly, AnimalAILeaveWater, AnimalAIWanderRanged,
                    // BreedGoal, CreatureAITargetItems, FollowParentGoal, HurtByTargetGoal, LookAtPlayerGoal,
                    // RandomLookAroundGoal, SitWhenOrderedToGoal, TameableAIFollowOwner, TemptGoal, TongueAttack
                    float_in_water(m);
                    if m.extra.sitting {
                        m.ai.mov.set_wanted(m.position.x, m.position.y, m.position.z, 0.0);
                        continue;
                    }
                    if m.extra.tame && m.ai.target.is_none() && let Some(pp) = player_pos && pp.distance_squared(m.position) > 36.0 {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 1.15);
                    }
                    if let Some(Who::Mob(tid)) = m.ai.target
                        && let Some((_, _, tpos, _)) = snap.iter().find(|(id, ..)| *id == tid)
                    {
                        m.ai.mov.set_wanted(tpos.x, tpos.y, tpos.z, 1.25);
                        if tpos.distance_squared(m.position) <= 9.0 && (m.age + m.id) % 25 == 0 {
                            melee_hits.push((m.id, tid, 2.0, m.position));
                        }
                    } else if m.on_ground && (m.age + m.id) % 85 == 0 {
                        m.velocity.y = 0.42;
                        wander_step(m, 85, 13, 0.95);
                    }
                }
                "alexsmobs:warped_mosco" => {
                    // FloatGoal, HurtByTargetGoal, LookAtPlayerGoal, RandomLookAroundGoal
                    float_in_water(m);
                    if let Some(Who::Mob(tid)) = m.ai.target
                        && let Some((_, _, tpos, _)) = snap.iter().find(|(id, ..)| *id == tid)
                    {
                        let d2 = tpos.distance_squared(m.position);
                        if d2 <= 6.25 && m.extra.ints[0] == 0 {
                            m.extra.ints[0] = 1; // ANIMATION_PUNCH_R (25t, trigger 13)
                            m.extra.ints[1] = 0;
                        } else {
                            m.ai.mov.set_wanted(tpos.x, tpos.y, tpos.z, 1.3);
                        }
                        if m.extra.ints[0] == 1 && m.extra.ints[1] == 13 && d2 <= 7.5 {
                            melee_hits.push((m.id, tid, 10.0, m.position));
                        }
                    } else {
                        wander_step(m, 80, 15, 0.95);
                    }
                    tick_anim_done(m, match m.extra.ints[0] { 1 | 2 => 25, 3 => 35, 4 | 5 => 60, _ => 0 });
                }
                _ => {}
            }
        }

        for (pos, egg_id) in egg_places {
            if let Some(egg_state) = self.pack.assets.registry.default_state(egg_id) {
                self.with_level(|b, level, ticks| {
                    b.set_block(level, ticks, horizon_core::position::BlockPos::new(pos[0], pos[1], pos[2]), egg_state, 0);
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
