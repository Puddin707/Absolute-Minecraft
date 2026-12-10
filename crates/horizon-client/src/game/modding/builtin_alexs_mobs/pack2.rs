//! Alex's Mobs Pack 2 AI behaviors:
//! - `alexsmobs:anteater` (`AIMelee`, `AITargetAnts`, `AnimalAIRideParent`, `AnimalAIWanderRanged`, `AnteaterAIRaidNest`, `CreatureAITargetItems`, `LookAtPlayerGoal`, `RandomLookAroundGoal`, `TemptGoal`)
//! - `alexsmobs:bison` (`AIChargeFurthest`, `AnimalAIPanicBaby`, `AnimalAIWanderRanged`, `BreedGoal`, `FloatGoal`, `FollowParentGoal`, `LookAtPlayerGoal`, `TemptGoal`)
//! - `alexsmobs:bunfungus` (`AnimalAILeapRandomly`, `AnimalAIWanderRanged`, `BunfungusAIBeg`, `BunfungusAIMelee`, `FloatGoal`, `LookAtPlayerGoal`, `RandomLookAroundGoal`)
//! - `alexsmobs:cachalot_whale` (`AIBreathe`, `AnimalAIFollowParentRanged`, `AnimalAIRandomSwimming`, `BreedGoal`, `EntityAINearestTarget3D`, `FollowBoatGoal`, `LookAtPlayerGoal`)
//! - `alexsmobs:capuchin_monkey` (`BreedGoal`, `CapuchinAIMelee`, `CapuchinAIRangedAttack`, `CapuchinAITargetBalloons`, `CreatureAITargetItems`, `FloatGoal`, `LookAtPlayerGoal`, `SitWhenOrderedToGoal`, `TameableAIFollowOwner`, `TemptGoal`)

use crate::game::Game;
use horizon_client::mobs::{Damage, DamageKind, Who};
use horizon_core::geometry::Vec3;

impl Game<'_> {
    /// Per-tick AI & Citadel animation trigger loop for Pack 2 Alex's Mobs.
    pub(crate) fn tick_pack2(&mut self) {
        if self.remote.is_some() {
            return;
        }
        let player_pos = self.player.as_ref().map(|p| p.position);
        let held_item: Option<String> = self.held().map(|s| s.item.to_string());
        let facts = self.res.facts();
        let mut melee_hits: Vec<(u32, u32, f32, Vec3)> = Vec::new();

        // Snapshot positions for target/parent lookups without borrowing `self.mobs` twice.
        let snap: Vec<(u32, String, Vec3, bool)> = self
            .mobs
            .iter()
            .filter(|m| !m.removed && m.alive())
            .map(|m| (m.id, m.kind.id.clone(), m.position, m.is_baby()))
            .collect();

        for m in &mut self.mobs {
            if m.removed || !m.alive() {
                continue;
            }
            // Advance active Citadel animation tick if playing.
            if m.extra.ints[0] != 0 {
                m.extra.ints[1] += 1;
            }

            match m.kind.id.as_str() {
                "alexsmobs:anteater" => {
                    // FloatGoal + SitWhenOrderedToGoal + TameableAIFollowOwner
                    if m.fluids.in_water && m.velocity.y < 0.08 {
                        m.velocity.y += 0.04;
                    }
                    if m.extra.sitting {
                        m.ai.mov.set_wanted(m.position.x, m.position.y, m.position.z, 0.0);
                        continue;
                    }
                    if m.extra.tame
                        && m.ai.target.is_none()
                        && let Some(pp) = player_pos
                        && pp.distance_squared(m.position) > 36.0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 1.15);
                    }
                    // AnimalAIRideParent: baby anteaters follow/ride nearest adult anteater.
                    if m.is_baby()
                        && let Some((_, _, ppos, _)) = snap
                            .iter()
                            .find(|(id, k, _, baby)| *id != m.id && k == "alexsmobs:anteater" && !*baby)
                        && ppos.distance_squared(m.position) > 4.0
                    {
                        m.ai.mov.set_wanted(ppos.x, ppos.y, ppos.z, 1.0);
                    }
                    // AITargetAnts: target nearby leafcutter_ant.
                    if m.ai.target.is_none()
                        && let Some((tid, ..)) = snap.iter().find(|(id, k, pos, _)| {
                            *id != m.id
                                && k == "alexsmobs:leafcutter_ant"
                                && pos.distance_squared(m.position) <= 144.0
                        })
                    {
                        m.ai.target = Some(Who::Mob(*tid));
                    }
                    // AnteaterAIRaidNest: seek nearby anthill and play tongue animation.
                    if m.ai.target.is_none() && m.extra.ints[0] == 0 && (m.age + m.id) % 80 == 0 {
                        let cx = m.position.x.floor() as i32;
                        let cy = m.position.y.floor() as i32;
                        let cz = m.position.z.floor() as i32;
                        'nest: for dx in -4..=4 {
                            for dz in -4..=4 {
                                let b = self.world.block(cx + dx, cy, cz + dz);
                                let nm = facts.get(b).name.as_ref();
                                if nm == "alexsmobs:leafcutter_anthill" || nm == "alexsmobs:leafcutter_ant_chamber" {
                                    m.ai.mov.set_wanted(f64::from(cx + dx) + 0.5, f64::from(cy), f64::from(cz + dz) + 0.5, 1.0);
                                    m.extra.ints[0] = 2; // ANIMATION_TOUNGE_IDLE (10t)
                                    m.extra.ints[1] = 0;
                                    break 'nest;
                                }
                            }
                        }
                    }
                    if m.extra.ints[0] == 2 && m.extra.ints[1] >= 10 {
                        m.extra.ints[0] = 0;
                        m.extra.ints[1] = 0;
                    }
                    // AIMelee: alternate ANIMATION_SLASH_L (3) / ANIMATION_SLASH_R (1) (20t).
                    if let Some(Who::Mob(tid)) = m.ai.target
                        && let Some((_, _, tpos, _)) = snap.iter().find(|(id, ..)| *id == tid)
                    {
                        let d2 = tpos.distance_squared(m.position);
                        if d2 <= 4.84 && m.extra.ints[0] == 0 {
                            m.extra.ints[0] = if m.age % 2 == 0 { 1 } else { 3 };
                            m.extra.ints[1] = 0;
                        } else if d2 > 4.84 {
                            m.ai.mov.set_wanted(tpos.x, tpos.y, tpos.z, 1.15);
                        }
                        if (m.extra.ints[0] == 1 || m.extra.ints[0] == 3) && m.extra.ints[1] == 10 && d2 <= 6.25 {
                            melee_hits.push((m.id, tid, 4.0, m.position));
                        }
                    }
                    if (m.extra.ints[0] == 1 || m.extra.ints[0] == 3) && m.extra.ints[1] >= 20 {
                        m.extra.ints[0] = 0;
                        m.extra.ints[1] = 0;
                    }
                    // AnimalAIWanderRanged + CreatureAITargetItems + TemptGoal + LookAtPlayerGoal + RandomLookAroundGoal
                    if m.ai.target.is_none() && (m.age + m.id) % 90 == 0 {
                        if let Some(pp) = player_pos
                            && pp.distance_squared(m.position) <= 49.0
                        {
                            m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 0.9);
                        } else {
                            let ox = ((m.age.wrapping_mul(37) % 11) as f64) - 5.0;
                            let oz = ((m.age.wrapping_mul(53) % 11) as f64) - 5.0;
                            m.ai.mov.set_wanted(m.position.x + ox, m.position.y, m.position.z + oz, 0.8);
                        }
                    }
                }
                "alexsmobs:bison" => {
                    // FloatGoal + SitWhenOrderedToGoal + TameableAIFollowOwner
                    if m.fluids.in_water && m.velocity.y < 0.08 {
                        m.velocity.y += 0.04;
                    }
                    if m.extra.sitting {
                        m.ai.mov.set_wanted(m.position.x, m.position.y, m.position.z, 0.0);
                        continue;
                    }
                    if m.extra.tame
                        && m.ai.target.is_none()
                        && let Some(pp) = player_pos
                        && pp.distance_squared(m.position) > 36.0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 1.15);
                    }
                    // AnimalAIPanicBaby + FollowParentGoal
                    if m.is_baby()
                        && let Some((_, _, ppos, _)) = snap
                            .iter()
                            .find(|(id, k, _, baby)| *id != m.id && k == "alexsmobs:bison" && !*baby)
                        && ppos.distance_squared(m.position) > 9.0
                    {
                        m.ai.mov.set_wanted(ppos.x, ppos.y, ppos.z, 1.15);
                    }
                    // AIChargeFurthest: prepare (1, 40t) -> charge attack (3, 15t, hit at tick 8)
                    if let Some(Who::Mob(tid)) = m.ai.target
                        && let Some((_, _, tpos, _)) = snap.iter().find(|(id, ..)| *id == tid)
                    {
                        let d2 = tpos.distance_squared(m.position);
                        if d2 > 25.0 && m.extra.ints[0] == 0 {
                            m.extra.ints[0] = 1; // ANIMATION_PREPARE_CHARGE (40t)
                            m.extra.ints[1] = 0;
                        } else if d2 <= 9.0 && m.extra.ints[0] == 0 {
                            m.extra.ints[0] = 3; // ANIMATION_ATTACK (15t)
                            m.extra.ints[1] = 0;
                        } else {
                            m.ai.mov.set_wanted(tpos.x, tpos.y, tpos.z, 1.35);
                        }
                        if m.extra.ints[0] == 3 && m.extra.ints[1] == 8 && d2 <= 10.5 {
                            melee_hits.push((m.id, tid, 8.0, m.position));
                        }
                    } else if m.extra.ints[0] == 0 && (m.age + m.id) % 160 == 0 {
                        // BreedGoal / Eat grass (2, 35t, trigger 30)
                        m.extra.ints[0] = 2;
                        m.extra.ints[1] = 0;
                    }
                    let done_tick = match m.extra.ints[0] {
                        1 => 40,
                        2 => 35,
                        3 => 15,
                        _ => 0,
                    };
                    if done_tick > 0 && m.extra.ints[1] >= done_tick {
                        m.extra.ints[0] = 0;
                        m.extra.ints[1] = 0;
                    }
                    // TemptGoal (`BISON_BREEDABLES`) + AnimalAIWanderRanged + LookAtPlayerGoal
                    let tempted = held_item.as_deref() == Some("minecraft:wheat")
                        && player_pos.is_some_and(|pp| pp.distance_squared(m.position) <= 100.0);
                    if m.ai.target.is_none() && m.extra.ints[0] == 0 && tempted {
                        if let Some(pp) = player_pos
                            && pp.distance_squared(m.position) > 6.25
                        {
                            m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 1.0);
                        }
                    } else if m.ai.target.is_none() && m.extra.ints[0] == 0 && (m.age + m.id) % 100 == 0 {
                        if let Some(pp) = player_pos
                            && pp.distance_squared(m.position) <= 36.0
                        {
                            m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 0.0);
                        } else {
                            let ox = ((m.age.wrapping_mul(41) % 13) as f64) - 6.0;
                            let oz = ((m.age.wrapping_mul(59) % 13) as f64) - 6.0;
                            m.ai.mov.set_wanted(m.position.x + ox, m.position.y, m.position.z + oz, 0.85);
                        }
                    }
                }
                "alexsmobs:bunfungus" => {
                    // FloatGoal + SitWhenOrderedToGoal + TameableAIFollowOwner
                    if m.fluids.in_water && m.velocity.y < 0.08 {
                        m.velocity.y += 0.04;
                    }
                    if m.extra.sitting {
                        m.ai.mov.set_wanted(m.position.x, m.position.y, m.position.z, 0.0);
                        continue;
                    }
                    if m.extra.tame
                        && m.ai.target.is_none()
                        && let Some(pp) = player_pos
                        && pp.distance_squared(m.position) > 36.0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 1.15);
                    }
                    // BunfungusAIMelee: ANIMATION_SLAM (1, 20t, trigger 10)
                    if let Some(Who::Mob(tid)) = m.ai.target
                        && let Some((_, _, tpos, _)) = snap.iter().find(|(id, ..)| *id == tid)
                    {
                        let d2 = tpos.distance_squared(m.position);
                        if d2 <= 9.0 && m.extra.ints[0] == 0 {
                            m.extra.ints[0] = 1;
                            m.extra.ints[1] = 0;
                            if m.on_ground {
                                m.velocity.y = 0.42;
                            }
                        } else {
                            m.ai.mov.set_wanted(tpos.x, tpos.y, tpos.z, 1.2);
                        }
                        if m.extra.ints[0] == 1 && m.extra.ints[1] == 10 && d2 <= 12.25 {
                            melee_hits.push((m.id, tid, 7.0, m.position));
                        }
                    } else if m.ai.target.is_none() && (m.age + m.id) % 110 == 0 {
                        // AnimalAILeapRandomly / BunfungusAIBeg / AnimalAIWanderRanged / LookAtPlayerGoal / RandomLookAroundGoal
                        if let Some(pp) = player_pos
                            && pp.distance_squared(m.position) <= 49.0
                        {
                            m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 0.9);
                        } else if m.on_ground {
                            m.velocity.y = 0.45;
                            let ox = ((m.age.wrapping_mul(29) % 9) as f64) - 4.0;
                            let oz = ((m.age.wrapping_mul(47) % 9) as f64) - 4.0;
                            m.ai.mov.set_wanted(m.position.x + ox, m.position.y, m.position.z + oz, 1.0);
                        }
                    }
                    let done_tick = match m.extra.ints[0] {
                        1 | 3 => 20,
                        2 => 10,
                        _ => 0,
                    };
                    if done_tick > 0 && m.extra.ints[1] >= done_tick {
                        m.extra.ints[0] = 0;
                        m.extra.ints[1] = 0;
                    }
                }
                "alexsmobs:cachalot_whale" => {
                    // AIBreathe: surface periodically when submerged
                    if m.fluids.in_water && (m.age + m.id) % 120 < 25 {
                        m.velocity.y = m.velocity.y.max(0.06);
                    }
                    // BreedGoal + AnimalAIFollowParentRanged
                    if m.is_baby()
                        && let Some((_, _, ppos, _)) = snap
                            .iter()
                            .find(|(id, k, _, baby)| *id != m.id && k == "alexsmobs:cachalot_whale" && !*baby)
                        && ppos.distance_squared(m.position) > 36.0
                    {
                        m.ai.mov.set_wanted(ppos.x, ppos.y, ppos.z, 1.15);
                    }
                    // EntityAINearestTarget3D: hunt nearby squids/glow squids
                    if m.ai.target.is_none()
                        && let Some((tid, ..)) = snap.iter().find(|(id, k, pos, _)| {
                            *id != m.id
                                && (k == "minecraft:squid" || k == "minecraft:glow_squid")
                                && pos.distance_squared(m.position) <= 400.0
                        })
                    {
                        m.ai.target = Some(Who::Mob(*tid));
                    }
                    // AnimalAIRandomSwimming / FollowBoatGoal / LookAtPlayerGoal
                    if m.ai.target.is_none() && (m.age + m.id) % 90 == 0 {
                        let ox = ((m.age.wrapping_mul(31) % 21) as f64) - 10.0;
                        let oz = ((m.age.wrapping_mul(61) % 21) as f64) - 10.0;
                        m.ai.mov.set_wanted(m.position.x + ox, m.position.y, m.position.z + oz, 1.0);
                    }
                }
                "alexsmobs:capuchin_monkey" => {
                    // FloatGoal + SitWhenOrderedToGoal + TameableAIFollowOwner
                    if m.fluids.in_water && m.velocity.y < 0.08 {
                        m.velocity.y += 0.04;
                    }
                    if m.extra.sitting {
                        m.ai.mov.set_wanted(m.position.x, m.position.y, m.position.z, 0.0);
                        continue;
                    }
                    if m.extra.tame
                        && m.ai.target.is_none()
                        && let Some(pp) = player_pos
                        && pp.distance_squared(m.position) > 36.0
                    {
                        m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 1.15);
                    }
                    // CapuchinAIMelee (ANIMATION_SCRATCH=3, 20t, hit at tick 10) & CapuchinAIRangedAttack (ANIMATION_THROW=1, 12t, tick 5)
                    if let Some(Who::Mob(tid)) = m.ai.target
                        && let Some((_, _, tpos, _)) = snap.iter().find(|(id, ..)| *id == tid)
                    {
                        let d2 = tpos.distance_squared(m.position);
                        if d2 <= 4.0 && m.extra.ints[0] == 0 {
                            m.extra.ints[0] = 3; // ANIMATION_SCRATCH
                            m.extra.ints[1] = 0;
                        } else if d2 > 9.0 && d2 <= 100.0 && m.extra.ints[0] == 0 {
                            m.extra.ints[0] = 1; // ANIMATION_THROW
                            m.extra.ints[1] = 0;
                        } else {
                            m.ai.mov.set_wanted(tpos.x, tpos.y, tpos.z, 1.2);
                        }
                        if m.extra.ints[0] == 3 && m.extra.ints[1] == 10 && d2 <= 5.0 {
                            melee_hits.push((m.id, tid, 3.0, m.position));
                        }
                    } else if m.ai.target.is_none() && (m.age + m.id) % 90 == 0 {
                        // TemptGoal (`CAPUCHIN_MONKEY_TAMEABLES`: banana) / BreedGoal / CreatureAITargetItems / CapuchinAITargetBalloons / LookAtPlayerGoal
                        let tempted = held_item.as_deref() == Some("alexsmobs:banana")
                            && player_pos.is_some_and(|pp| pp.distance_squared(m.position) <= 100.0);
                        if tempted
                            && let Some(pp) = player_pos
                        {
                            if pp.distance_squared(m.position) > 6.25 {
                                m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 1.1);
                            }
                        } else if let Some(pp) = player_pos
                            && pp.distance_squared(m.position) <= 36.0
                        {
                            m.ai.mov.set_wanted(pp.x, pp.y, pp.z, 0.8);
                        } else {
                            let ox = ((m.age.wrapping_mul(23) % 11) as f64) - 5.0;
                            let oz = ((m.age.wrapping_mul(43) % 11) as f64) - 5.0;
                            m.ai.mov.set_wanted(m.position.x + ox, m.position.y, m.position.z + oz, 0.9);
                        }
                    }
                    let done_tick = match m.extra.ints[0] {
                        1 => 12,
                        2 => 15,
                        3 => 20,
                        _ => 0,
                    };
                    if done_tick > 0 && m.extra.ints[1] >= done_tick {
                        m.extra.ints[0] = 0;
                        m.extra.ints[1] = 0;
                    }
                }
                _ => {}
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
