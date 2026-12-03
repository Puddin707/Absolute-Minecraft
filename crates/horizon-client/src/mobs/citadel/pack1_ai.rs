//! Dedicated AI goal registration and physics steps for Alex's Mobs Pack 1 creatures.

use super::CitadelSit;
use super::WildTempt;
use crate::mobs::goals::{Avoid, Cx, Goal, HurtByTarget};
use crate::mobs::{Mob, MobEvent, MobWorld, Species};

#[derive(Clone, Debug)]
struct AdultHurtByTarget(HurtByTarget);
impl Goal for AdultHurtByTarget {
    fn box_clone(&self) -> Box<dyn Goal> {
        Box::new(self.clone())
    }
    fn name(&self) -> &'static str {
        "AdultHurtByTarget"
    }
    fn flags(&self) -> u8 {
        self.0.flags()
    }
    fn can_use(&mut self, m: &mut Mob, cx: &mut Cx) -> bool {
        !m.is_baby() && self.0.can_use(m, cx)
    }
    fn can_continue(&mut self, m: &mut Mob, cx: &mut Cx) -> bool {
        !m.is_baby() && self.0.can_continue(m, cx)
    }
    fn start(&mut self, m: &mut Mob, cx: &mut Cx) {
        self.0.start(m, cx);
    }
    fn stop(&mut self, m: &mut Mob, cx: &mut Cx) {
        self.0.stop(m, cx);
    }
}

pub fn register_goals_pack1(m: &mut Mob) {
    use crate::mobs::goals::{
        AvoidEntity, Float, FollowParent, LookAtPlayer, MeleeAttack, NearestTarget, Panic,
        RandomLookAround, Stroll,
    };
    let species = m.species();
    if matches!(
        species,
        Species::Fly | Species::BaldEagle | Species::BlueJay | Species::CrimsonMosquito
    ) {
        m.ai.mov.kind = crate::mobs::control::MoveKind::Ground;
        m.ai.nav.kind = crate::mobs::nav::NavKind::Ground;
        m.ai.nav.can_open_doors = false;
        m.ai.nav.can_float = true;
        m.no_gravity = false;
    }
    if species == Species::Raccoon {
        m.set_malus(crate::mobs::path::PathType::WaterBorder, 0.0);
    }
    if species == Species::CrimsonMosquito {
        m.set_malus(crate::mobs::path::PathType::Water, -1.0);
        m.set_malus(crate::mobs::path::PathType::Lava, 0.0);
        m.set_malus(crate::mobs::path::PathType::FireInNeighbor, 0.0);
        m.set_malus(crate::mobs::path::PathType::Fire, 0.0);
    }
    if matches!(species, Species::BlueJay | Species::BaldEagle) {
        m.set_malus(crate::mobs::path::PathType::FireInNeighbor, -1.0);
        m.set_malus(crate::mobs::path::PathType::Water, -1.0);
        m.set_malus(crate::mobs::path::PathType::Cocoa, -1.0);
        m.set_malus(crate::mobs::path::PathType::Fence, -1.0);
    }
    if species == Species::Blobfish {
        m.ai.mov.kind = crate::mobs::control::MoveKind::SmoothSwimming {
            max_turn_x: 85.0,
            max_turn_y: 10.0,
            in_water: 0.02,
            outside: 0.1,
            gravity: false,
        };
        m.ai.nav.kind = crate::mobs::nav::NavKind::Water { breach: false };
    }

    let g = &mut m.ai.goals;
    let t = &mut m.ai.targets;
    match species {
        Species::Rattlesnake => {
            g.add(0, Float);
            g.add(1, MeleeAttack::new(1.2, true).no_hit());
            g.add(4, FollowParent::new(1.1));
            g.add(5, Stroll::avoiding_water(1.0));
            g.add(6, LookAtPlayer::new(15.0));
            g.add(7, RandomLookAround::default());
            t.add(
                1,
                NearestTarget::species(&[Species::Rabbit, Species::Jerboa], true).interval(15),
            );
            t.add(3, AdultHurtByTarget(HurtByTarget::new()));
        }
        Species::Fly => {
            let tempt: std::sync::Arc<[String]> = ["minecraft:rotten_flesh", "minecraft:sugar"]
                .into_iter()
                .map(str::to_owned)
                .collect();
            g.add(
                2,
                WildTempt(crate::mobs::goals::Tempt::new(1.25, tempt, false)),
            );
            g.add(3, FollowParent::new(1.25));
            g.add(
                3,
                AvoidEntity::new(Avoid::Species(vec![Species::Spider]), 6.0, 1.0, 1.2),
            );
            g.add(4, LookAtPlayer::new(6.0));
            g.add(5, RandomLookAround::default());
        }
        Species::Raccoon => {
            g.add(0, CitadelSit);
            g.add(4, Float);
            g.add(6, MeleeAttack::new(1.1, true).no_hit());
            g.add(8, FollowParent::new(1.1));
            g.add(14, Stroll::avoiding_water(1.0));
            g.add(15, LookAtPlayer::new(15.0));
            g.add(15, RandomLookAround::default());
            t.add(1, AdultHurtByTarget(HurtByTarget::new()));
            t.add(3, crate::mobs::tame::OwnerHurtBy::default());
            t.add(4, crate::mobs::tame::OwnerHurt::default());
        }
        Species::BaldEagle => {
            let tempt: std::sync::Arc<[String]> = [
                "alexsmobs:fish_oil",
                "minecraft:rotten_flesh",
                "minecraft:cod",
                "minecraft:salmon",
                "minecraft:tropical_fish",
                "minecraft:pufferfish",
            ]
            .into_iter()
            .map(str::to_owned)
            .collect();
            g.add(0, Float);
            g.add(1, CitadelSit);
            g.add(3, MeleeAttack::new(1.2, true).no_hit());
            g.add(
                6,
                WildTempt(crate::mobs::goals::Tempt::new(1.1, tempt, false)),
            );
            g.add(8, LookAtPlayer::new(6.0));
            g.add(9, RandomLookAround::default());
            t.add(1, crate::mobs::tame::OwnerHurtBy::default());
            t.add(2, crate::mobs::tame::OwnerHurt::default());
            t.add(3, AdultHurtByTarget(HurtByTarget::new()));
            t.add(
                4,
                NearestTarget::species(
                    &[
                        Species::Rabbit,
                        Species::Salmon,
                        Species::Raccoon,
                        Species::Jerboa,
                    ],
                    true,
                )
                .interval(55)
                .when(|m, _| (m.extra.ints[0] & 2) == 0 && (m.extra.ints[1] & 3) == 0),
            );
        }
        Species::Jerboa => {
            let tempt: std::sync::Arc<[String]> = [
                "minecraft:wheat_seeds",
                "minecraft:pumpkin_seeds",
                "minecraft:melon_seeds",
                "minecraft:beetroot_seeds",
                "alexsmobs:maggot",
                "alexsmobs:mosquito_larva",
            ]
            .into_iter()
            .map(str::to_owned)
            .collect();
            g.add(0, Float);
            g.add(
                1,
                WildTempt(crate::mobs::goals::Tempt::new(1.0, tempt, false)),
            );
            g.add(
                4,
                AvoidEntity::new(Avoid::Species(vec![Species::Cat]), 9.0, 1.3, 1.0),
            );
            g.add(
                5,
                AvoidEntity::new(Avoid::Species(vec![Species::Ocelot]), 9.0, 1.3, 1.0),
            );
            g.add(
                6,
                AvoidEntity::new(Avoid::Species(vec![Species::Rattlesnake]), 9.0, 1.3, 1.0),
            );
            g.add(7, Panic::new(1.1));
            g.add(8, Stroll::avoiding_water(1.0));
            g.add(9, LookAtPlayer::new(10.0));
            g.add(10, RandomLookAround::default());
        }
        Species::Cockroach => {
            let tempt: std::sync::Arc<[String]> = ["minecraft:sugar", "minecraft:bread"]
                .into_iter()
                .map(str::to_owned)
                .collect();
            g.add(0, Float);
            g.add(1, Panic::new(1.1));
            g.add(
                3,
                WildTempt(crate::mobs::goals::Tempt::new(1.0, tempt, false)),
            );
            g.add(6, Stroll::avoiding_water(1.0));
            g.add(7, LookAtPlayer::new(6.0));
            g.add(8, RandomLookAround::default());
        }
        Species::BlueJay => {
            let tempt: std::sync::Arc<[String]> = [
                "minecraft:wheat_seeds",
                "minecraft:pumpkin_seeds",
                "minecraft:melon_seeds",
                "minecraft:beetroot_seeds",
                "minecraft:glow_berries",
                "alexsmobs:maggot",
                "alexsmobs:mosquito_larva",
            ]
            .into_iter()
            .map(str::to_owned)
            .collect();
            g.add(0, Float);
            g.add(2, MeleeAttack::new(1.1, true).no_hit());
            g.add(3, FollowParent::new(1.0));
            g.add(
                4,
                WildTempt(crate::mobs::goals::Tempt::new(1.0, tempt, false)),
            );
            g.add(8, LookAtPlayer::new(6.0));
            g.add(10, RandomLookAround::default());
            t.add(4, HurtByTarget::new().alert());
        }
        Species::Blobfish => {
            g.add(2, Panic::new(1.0));
            g.add(3, Stroll::swimming(1.0, 120));
        }
        Species::CrimsonMosquito => {
            g.add(2, MeleeAttack::new(1.1, true).no_hit());
            g.add(4, LookAtPlayer::new(32.0));
            g.add(5, RandomLookAround::default());
            t.add(1, HurtByTarget::new().alert());
            t.add(
                2,
                NearestTarget::species(
                    &[
                        Species::Piglin,
                        Species::PiglinBrute,
                        Species::Hoglin,
                        Species::Zoglin,
                        Species::Villager,
                    ],
                    false,
                )
                .interval(50)
                .when(|m, _| !m.extra.flag2 && m.extra.variant < 4),
            );
        }
        _ => {}
    }
}

fn flight_move_controller(m: &mut Mob, w: &MobWorld, drag: f64, speed_scale: f64) {
    m.ai.mov.kind = crate::mobs::control::MoveKind::Custom;
    m.ai.nav.kind = crate::mobs::nav::NavKind::Flying;
    m.no_gravity = true;
    m.extra.counter2 += 1;
    if !m.extra.sitting && m.ai.mov.has_wanted() {
        let dx = m.ai.mov.wanted[0] - m.position.x;
        let dy = m.ai.mov.wanted[1] - m.position.y;
        let dz = m.ai.mov.wanted[2] - m.position.z;
        let dist = (dx * dx + dy * dy + dz * dz).sqrt();
        let bb_size = ((m.kind.width * 2.0 + m.kind.height) / 3.0).max(0.25);
        if dist < bb_size {
            m.ai.mov.operation = crate::mobs::control::Operation::Wait;
            m.velocity.x *= drag;
            m.velocity.y *= drag;
            m.velocity.z *= drag;
        } else {
            let scale = m.ai.mov.speed_modifier * speed_scale / dist;
            m.velocity.x += dx * scale;
            m.velocity.y += dy * scale;
            m.velocity.z += dz * scale;
            let yaw = if let Some(t) = m.target_info(w) {
                let tx = t.position.x - m.position.x;
                let tz = t.position.z - m.position.z;
                (-tx.atan2(tz)).to_degrees() as f32
            } else {
                (-m.velocity.x.atan2(m.velocity.z)).to_degrees() as f32
            };
            m.yaw = yaw;
            m.body_yaw = yaw;
        }
    }
}

pub fn ai_step_pack1(m: &mut Mob, w: &MobWorld, _events: &mut Vec<MobEvent>) -> bool {
    match m.species() {
        Species::Rattlesnake => {
            if m.on_ground && m.extra.flag {
                m.nav_stop();
                m.velocity.x = 0.0;
                m.velocity.z = 0.0;
            }
            true
        }
        Species::Fly => {
            m.extra.flag = true;
            flight_move_controller(m, w, 0.5, 0.045);
            true
        }
        Species::Raccoon => {
            let washing = (m.extra.ints[0] & 2) != 0;
            if (m.extra.sitting && !m.extra.passenger) || washing {
                m.nav_stop();
                m.velocity.x *= 0.2;
                m.velocity.z *= 0.2;
            }
            true
        }
        Species::BaldEagle => {
            crate::mobs::parrot::calculate_flapping(m);
            let launched = (m.extra.ints[0] & 2) != 0;
            let has_cap = m.extra.flag2;
            let should_return = (m.extra.ints[0] & 4) != 0;
            if m.extra.passenger
                || m.extra.sitting
                || (has_cap && m.extra.tame && !should_return && !launched)
            {
                m.nav_stop();
                m.velocity.x = 0.0;
                m.velocity.z = 0.0;
                if m.extra.passenger {
                    m.velocity.y = 0.0;
                    m.no_gravity = true;
                    m.extra.flag = false;
                } else {
                    m.no_gravity = false;
                }
                return true;
            }
            if !m.on_ground && !m.fluids.in_water && !m.is_baby() && m.velocity.y < -0.05 {
                m.extra.flag = true;
            }
            if m.extra.flag {
                flight_move_controller(m, w, 0.5, 0.04);
            } else {
                m.ai.mov.kind = crate::mobs::control::MoveKind::Ground;
                m.ai.nav.kind = crate::mobs::nav::NavKind::Ground;
                m.no_gravity = false;
                m.extra.counter2 = 0;
                if !m.on_ground && m.velocity.y < 0.0 {
                    m.velocity.y *= 0.65;
                }
            }
            true
        }
        Species::Jerboa => {
            if m.extra.sitting {
                m.nav_stop();
                m.velocity.x = 0.0;
                m.velocity.z = 0.0;
            }
            true
        }
        Species::Cockroach => {
            if m.extra.flag {
                m.nav_stop();
                m.velocity.x *= 0.4;
                m.velocity.z *= 0.4;
            }
            true
        }
        Species::BlueJay => {
            crate::mobs::parrot::calculate_flapping(m);
            if m.extra.passenger {
                m.extra.flag = false;
                m.no_gravity = true;
                m.velocity = horizon_core::geometry::Vec3::ZERO;
                return true;
            }
            if !m.on_ground && !m.fluids.in_water && !m.is_baby() && m.velocity.y < -0.05 {
                m.extra.flag = true;
            }
            if m.extra.flag {
                flight_move_controller(m, w, 0.5, 0.038);
            } else {
                m.ai.mov.kind = crate::mobs::control::MoveKind::Ground;
                m.ai.nav.kind = crate::mobs::nav::NavKind::Ground;
                m.no_gravity = false;
                m.extra.counter2 = 0;
            }
            true
        }
        Species::Blobfish => {
            if m.fluids.in_water {
                m.ai.mov.kind = crate::mobs::control::MoveKind::SmoothSwimming {
                    max_turn_x: 85.0,
                    max_turn_y: 10.0,
                    in_water: 0.02,
                    outside: 0.1,
                    gravity: false,
                };
                m.ai.nav.kind = crate::mobs::nav::NavKind::Water { breach: false };
                if m.ai.target.is_none() {
                    m.velocity.y -= 0.005;
                }
            }
            true
        }
        Species::CrimsonMosquito => {
            if m.extra.passenger {
                m.no_gravity = true;
                m.velocity = horizon_core::geometry::Vec3::ZERO;
                m.extra.flag = false;
                return true;
            }
            if m.extra.flag {
                flight_move_controller(m, w, 0.5, 0.05);
            } else {
                m.ai.mov.kind = crate::mobs::control::MoveKind::Ground;
                m.ai.nav.kind = crate::mobs::nav::NavKind::Ground;
                m.no_gravity = false;
            }
            true
        }
        _ => false,
    }
}
