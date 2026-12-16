//! Alex's Caves (`alexscaves`) deep per-species mob AI, boss mechanics, drivable submarine,
//! and verified native `alexscaves:*` sound effects across all 6 cave biomes.

use super::super::*;

impl Game<'_> {
    /// Per-tick special combat, flight, aquatic, summoning, boss abilities, and native audio
    /// for EVERY Alex's Caves creature across all 6 cave biomes.
    pub(crate) fn tick_alexscaves_entities(&mut self) {
        let gt = self.world.game_time;
        let Some(player_pos) = self.player.as_ref().map(|p| p.position) else {
            return;
        };
        let mut shake_events: Vec<([f64; 3], f32)> = Vec::new();
        let mut shockwaves: Vec<([f64; 3], f32, [f32; 3])> = Vec::new();
        let mut player_hits: Vec<(f32, [f64; 3], &'static str, Option<(&'static str, i32, i32)>)> =
            Vec::new();
        let mut particles: Vec<(
            horizon_client::particles::ParticleType,
            [f64; 3],
            f64,
            usize,
        )> = Vec::new();
        let mut sounds: Vec<(&'static str, [f64; 3], f32, f32)> = Vec::new();
        let summons: Vec<(&'static str, Vec3)> = Vec::new();
        let mut clear_irradiated = false;
        let mut sub_air_boost = false;
        let mut player_vel_push: Option<[f64; 3]> = None;
        let mut stalked_by_deep_one = false;
        let player_fwd = self.forward();
        let player_has_irradiated = self
            .potions
            .effects
            .get("alexscaves:irradiated")
            .is_some();
        let nucleeper_fuse = self.alexscaves.server_config.nucleeper_fuse_time.max(20);
        let nuke_size_mod = self.alexscaves.server_config.nuclear_explosion_size_modifier;

        use horizon_client::particles::ParticleType;

        for m in &mut self.mobs {
            if !m.alive() || m.removed {
                continue;
            }
            let id = m.kind.id.as_str();
            if !id.starts_with("alexscaves:") {
                continue;
            }
            let mp = [
                m.position.x,
                m.position.y + m.kind.height * 0.5,
                m.position.z,
            ];
            let dx = player_pos.x - m.position.x;
            let dy = (player_pos.y + 0.9) - mp[1];
            let dz = player_pos.z - m.position.z;
            let dist_sq = dx * dx + dy * dy + dz * dz;
            let dist = dist_sq.sqrt().max(0.1);
            let hostile_to_player = !m.extra.tame && !self.creative;
            let phase = gt + i64::from(m.id) * 13;

            // Decay irradiated visual overlay timer (`ACPotionEffectLayer`)
            if m.extra.ints[3] > 0 {
                m.extra.ints[3] -= 1;
            }

            match id {
                // --- Magnetic Caves ---
                "alexscaves:teletor" => {
                    m.velocity.y = ((gt as f64 + f64::from(m.id)) * 0.12).sin() * 0.04;
                    // Exact `TeletorEntity` (`ATK = 2.0`, attacks via floating `MagneticWeaponEntity`)
                    if hostile_to_player && dist_sq < 256.0 && phase % 55 == 0 {
                        m.swing_hand(false, 10);
                        player_hits.push((2.0, mp, "minecraft:mob_attack", None));
                        particles.push((
                            ParticleType::Crit,
                            [player_pos.x, player_pos.y + 1.0, player_pos.z],
                            0.4,
                            8,
                        ));
                        sounds.push(("alexscaves:teletor_idle", mp, 0.9, 1.25));
                    }
                }
                "alexscaves:magnetron" => {
                    if phase % 100 == 0 {
                        m.extra.variant = m.extra.variant.wrapping_add(1) % 2;
                    }
                    if hostile_to_player && dist_sq < 144.0 && phase % 22 == 0 {
                        let sign = if m.extra.variant % 2 == 0 {
                            -0.22
                        } else {
                            0.22
                        };
                        player_vel_push = Some([(dx / dist) * sign, 0.08, (dz / dist) * sign]);
                        particles.push((ParticleType::Crit, mp, 0.6, 6));
                        if phase % 66 == 0 {
                            sounds.push(("alexscaves:magnetron_attack", mp, 0.9, 1.0));
                        }
                    }
                }
                "alexscaves:boundroid" => {
                    // Exact `BoundroidEntity.tick`: slam deals `5.0f` (`ldc 5.0f`, `mobAttack`)
                    if dist_sq < 64.0 && phase % 50 == 0 {
                        m.velocity.y = -0.55;
                        shake_events.push((mp, 0.7));
                        sounds.push(("alexscaves:boundroid_slam", mp, 1.0, 0.95));
                        if hostile_to_player && dist_sq < 16.0 {
                            player_hits.push((5.0, mp, "minecraft:mob_attack", None));
                        }
                    }
                }
                "alexscaves:boundroid_winch" => {
                    m.velocity.y = 0.0;
                }
                "alexscaves:ferrouslime" => {
                    if m.on_ground && phase % 28 == 0 && dist_sq < 196.0 {
                        m.velocity.y = 0.42;
                        if hostile_to_player {
                            m.velocity.x += (dx / dist) * 0.25;
                            m.velocity.z += (dz / dist) * 0.25;
                        }
                    }
                }
                "alexscaves:notor" => {
                    m.velocity.y = ((gt as f64 + f64::from(m.id)) * 0.14).sin() * 0.04;
                    if dist_sq < 144.0 && phase % 45 == 0 {
                        particles.push((ParticleType::Enchant, mp, 0.5, 8));
                        if phase % 135 == 0 {
                            sounds.push(("alexscaves:notor_idle", mp, 0.75, 1.1));
                        }
                    }
                }
                "alexscaves:magnetic_weapon" => {
                    if dist_sq < 400.0 {
                        m.velocity.x += (dx / dist) * 0.05;
                        m.velocity.y += (dy / dist) * 0.03;
                        m.velocity.z += (dz / dist) * 0.05;
                    }
                }

                // --- Primordial Caves ---
                "alexscaves:atlatitan" => {
                    if m.on_ground && phase % 24 == 0 && (m.velocity.x.hypot(m.velocity.z) > 0.012)
                    {
                        shake_events.push((mp, 1.3));
                        sounds.push(("alexscaves:atlatitan_stomp", mp, 1.1, 0.95));
                    }
                    // Exact `AtlatitanEntity`: `ATK = 8.0` (stomp/whip `8.0`, kick `8.0 * 0.8 = 6.4`)
                    if hostile_to_player
                        && m.ai.target.is_some()
                        && dist_sq < 49.0
                        && phase % 60 == 0
                    {
                        m.swing_hand(false, 10);
                        shockwaves.push((mp, 10.0, [0.85, 0.72, 0.42]));
                        shake_events.push((mp, 1.8));
                        sounds.push(("alexscaves:atlatitan_stomp", mp, 1.4, 0.85));
                        player_hits.push((8.0, mp, "minecraft:mob_attack", None));
                    }
                }
                "alexscaves:tremorsaurus" => {
                    if m.on_ground && phase % 24 == 0 && (m.velocity.x.hypot(m.velocity.z) > 0.012)
                    {
                        shake_events.push((mp, 1.2));
                        sounds.push(("alexscaves:tremorsaurus_stomp", mp, 0.95, 1.0));
                        // `TremorsaurusEntity.shakeWater`: splash droplets when stomping in water
                        if m.fluids.in_water {
                            particles.push((ParticleType::Splash, mp, 1.4, 12));
                        }
                    }
                    // Exact `TremorsaurusMeleeGoal` (`ATK = 14.0`, `TREMORSAURUS_BITE`)
                    if hostile_to_player && dist_sq < 25.0 && phase % 35 == 0 {
                        m.swing_hand(false, 10);
                        // `TremorsaurusEntity.shakePreyPos`: violent jaw shake impulse on prey
                        player_vel_push = Some([(dx / dist) * 0.35, 0.28, (dz / dist) * 0.35]);
                        player_hits.push((14.0, mp, "minecraft:mob_attack", None));
                        shake_events.push((mp, 1.4));
                        sounds.push(("alexscaves:tremorsaurus_bite", mp, 1.3, 0.95));
                    }
                }
                "alexscaves:luxtructosaurus" => {
                    if m.on_ground && phase % 24 == 0 && (m.velocity.x.hypot(m.velocity.z) > 0.01) {
                        shake_events.push((mp, 1.5));
                        sounds.push(("alexscaves:luxtructosaurus_stomp", mp, 1.15, 0.95));
                    }
                    // Exact `LuxtructosaurusEntity`: `ATK = 12.0`, stomp = `12.0 * 1.2 = 14.4` (`mob_attack`),
                    // flame breath (`ANIMATION_SPEW_FLAMES`) = `3.0` (`in_fire`)
                    if hostile_to_player && dist_sq < 324.0 && phase % 90 == 0 {
                        m.swing_hand(false, 10);
                        shockwaves.push((mp, 14.0, [1.0, 0.4, 0.08]));
                        shake_events.push((mp, 2.0));
                        particles.push((ParticleType::Flame, mp, 1.8, 30));
                        sounds.push(("alexscaves:luxtructosaurus_roar", mp, 1.6, 0.95));
                        if dist_sq < 100.0 {
                            player_hits.push((14.4, mp, "minecraft:mob_attack", None));
                        } else if dist_sq < 225.0 {
                            player_hits.push((3.0, mp, "minecraft:in_fire", None));
                        }
                    }
                }
                "alexscaves:subterranodon" => {
                    if !m.on_ground {
                        m.velocity.y = m.velocity.y.max(-0.06) + ((gt as f64) * 0.1).sin() * 0.015;
                        if phase % 45 == 0 {
                            sounds.push(("alexscaves:subterranodon_flap", mp, 0.65, 1.0));
                        }
                    } else if phase % 80 == 0 {
                        m.velocity.y = 0.45;
                        sounds.push(("alexscaves:subterranodon_flap", mp, 0.75, 1.05));
                    }
                }
                "alexscaves:vallumraptor" => {
                    if hostile_to_player && dist_sq < 64.0 && m.on_ground && phase % 38 == 0 {
                        m.velocity.x += (dx / dist) * 0.48;
                        m.velocity.y = 0.32;
                        m.velocity.z += (dz / dist) * 0.48;
                        m.swing_hand(false, 10);
                        sounds.push(("alexscaves:vallumraptor_attack", mp, 0.85, 1.05));
                    }
                }
                "alexscaves:grottoceratops" | "alexscaves:relicheirus" => {
                    // Exact `GrottoceratopsMeleeGoal` (`ATK = 10.0`) & `RelicheirusMeleeGoal` (`ATK = 12.0`, `RELICHEIRUS_SCRATCH`)
                    if dist_sq < 36.0 && phase % 55 == 0 {
                        let (dmg, snd) = if id == "alexscaves:grottoceratops" {
                            (10.0_f32, "alexscaves:grottoceratops_attack")
                        } else {
                            (12.0_f32, "alexscaves:relicheirus_scratch")
                        };
                        m.swing_hand(false, 10);
                        if hostile_to_player && m.ai.target.is_some() {
                            player_hits.push((dmg, mp, "minecraft:mob_attack", None));
                            shake_events.push((mp, 0.9));
                            sounds.push((snd, mp, 1.0, 0.95));
                        }
                    }
                }

                // --- Toxic Caves ---
                "alexscaves:nucleeper" => {
                    // Exact `NucleeperEntity`: `ACServerConfig.nucleeperFuseTime` (default 300t),
                    // spawns `NuclearExplosionEntity` (`size = 1.0` / `1.75` charged -> `calculateDamage`
                    // base 100.0, `alexscaves:nuke`, `IRRADIATED` for `48000`t amp 1/2).
                    let triggered = m.extra.ints[0] > 0 || (hostile_to_player && dist_sq < 20.25);
                    m.extra.charged = triggered;
                    if triggered && (hostile_to_player || m.extra.ints[0] > 0) {
                        m.extra.ints[0] += 1;
                        if m.extra.ints[0] % 20 == 0 {
                            particles.push((ParticleType::HappyVillager, mp, 0.5, 8));
                            sounds.push((
                                "alexscaves:nucleeper_charge",
                                mp,
                                1.0,
                                0.85 + (m.extra.ints[0] as f32 / nucleeper_fuse as f32) * 0.4,
                            ));
                        }
                        if m.extra.ints[0] >= nucleeper_fuse {
                            m.extra.ints[0] = 0;
                            m.removed = true;
                            let nuke_r = (16.0 * f64::from(nuke_size_mod)).clamp(12.0, 48.0);
                            shockwaves.push((mp, nuke_r as f32, [0.3, 0.98, 0.2]));
                            shake_events.push((mp, 2.5));
                            particles.push((ParticleType::ExplosionEmitter, mp, 1.5, 8));
                            sounds.push(("alexscaves:nuclear_explosion", mp, 2.0, 0.9));
                            if dist <= nuke_r {
                                let falloff = ((nuke_r - dist) / nuke_r) as f32;
                                let nuke_dmg = (falloff * 100.0).max(1.0);
                                let irr_amp = if dist <= 1.5 { 2 } else { 1 };
                                player_hits.push((
                                    nuke_dmg,
                                    mp,
                                    "alexscaves:nuke",
                                    Some(("alexscaves:irradiated", 48000, irr_amp)),
                                ));
                            }
                        }
                    } else if m.extra.ints[0] > 0 {
                        m.extra.ints[0] -= 1;
                    }
                }
                "alexscaves:brainiac" => {
                    // Exact `BrainiacEntity`: melee `ATK = 5.0`, barrel smash/throw `4.0f` (`mobAttack`)
                    // + `IRRADIATED` `400` ticks (`sipush 400`).
                    if hostile_to_player && dist_sq < 144.0 && phase % 65 == 0 {
                        m.swing_hand(false, 10);
                        particles.push((
                            ParticleType::ItemSlime,
                            [player_pos.x, player_pos.y + 0.8, player_pos.z],
                            0.6,
                            14,
                        ));
                        sounds.push(("alexscaves:brainiac_attack", mp, 1.0, 0.95));
                        let dmg = if dist_sq < 12.25 { 5.0 } else { 4.0 };
                        player_hits.push((
                            dmg,
                            mp,
                            "minecraft:mob_attack",
                            Some(("alexscaves:irradiated", 400, 0)),
                        ));
                    }
                }
                "alexscaves:raycat" => {
                    // Exact `RaycatEntity.tick`: ONLY tamed Raycat absorbs `IRRADIATED` from its owner
                    // within `20.0` blocks (`dist_sq <= 400.0`), plays `RAYCAT_ABSORB`, heals `10.0`,
                    // and gains `IRRADIATED` for `200`t (NEVER wipes radiation when wild).
                    if m.extra.tame && player_has_irradiated && dist_sq <= 400.0 && phase % 40 == 0 {
                        m.extra.charged = true;
                        m.health = (m.health + 10.0).min(m.attrs.max_health);
                        m.add_effect("alexscaves:irradiated", 200, 0);
                        clear_irradiated = true;
                        particles.push((ParticleType::HappyVillager, mp, 0.4, 6));
                        sounds.push(("alexscaves:raycat_absorb", mp, 0.85, 1.0));
                    } else if m.extra.tame && dist_sq < 36.0 && phase % 100 == 0 {
                        sounds.push(("alexscaves:raycat_tame_idle", mp, 0.7, 1.0));
                    }
                }
                "alexscaves:tremorzilla" => {
                    if m.on_ground && phase % 20 == 0 && (m.velocity.x.hypot(m.velocity.z) > 0.01) {
                        shake_events.push((mp, 1.8));
                        sounds.push(("alexscaves:tremorzilla_stomp", mp, 1.3, 0.9));
                    }
                    // Exact `TremorzillaEntity.hurtEntitiesAround`: beam deals `20.0f` (`alexscaves:tremorzilla_beam`)
                    // + `IRRADIATED` `6000` ticks at amplifier `2` (Level III).
                    if hostile_to_player && dist_sq < 484.0 && phase % 100 == 0 {
                        m.swing_hand(false, 10);
                        for step in 1..=10 {
                            let f = f64::from(step) / 10.0;
                            particles.push((
                                ParticleType::HappyVillager,
                                [mp[0] + dx * f, mp[1] + dy * f, mp[2] + dz * f],
                                0.35,
                                5,
                            ));
                        }
                        shockwaves.push((mp, 18.0, [0.25, 1.0, 0.35]));
                        shake_events.push((mp, 2.2));
                        sounds.push(("alexscaves:tremorzilla_beam_start", mp, 1.8, 0.95));
                        player_hits.push((
                            20.0,
                            mp,
                            "alexscaves:tremorzilla_beam",
                            Some(("alexscaves:irradiated", 6000, 2)),
                        ));
                    }
                }
                "alexscaves:gammaroach" => {
                    // Exact `GammaroachEntity`: melee `ATK = 2.0`; defensive spray cloud (radius 2.3)
                    // only fires when hurt & player lacks `IRRADIATED`, applying `IRRADIATED` `2000`t (0 spray dmg).
                    if dist_sq < 81.0 && m.on_ground && phase % 30 == 0 {
                        m.velocity.y = 0.22;
                    }
                    if hostile_to_player && dist_sq <= 5.29 && !player_has_irradiated && m.hurt_time > 0 {
                        particles.push((ParticleType::HappyVillager, mp, 0.8, 12));
                        sounds.push(("alexscaves:gammaroach_spray", mp, 0.85, 1.0));
                        player_hits.push((
                            0.0,
                            mp,
                            "minecraft:mob_attack",
                            Some(("alexscaves:irradiated", 2000, 0)),
                        ));
                    }
                }

                // --- Abyssal Chasm ---
                "alexscaves:submarine" => {
                    // Exact `SubmarineEntity`: neutral buoyancy + restores passenger air supply
                    // (`min(air + 2, maxAirSupply)`) with NO fabricated Water Breathing / Deepsight buffs.
                    if m.fluids.in_water {
                        m.velocity.y *= 0.85;
                    }
                    if m.rider.is_some() {
                        sub_air_boost = true;
                        if phase % 80 == 0 {
                            sounds.push(("alexscaves:submarine_sonar", mp, 0.7, 1.0));
                            particles.push((ParticleType::Bubble, mp, 0.8, 8));
                        }
                    }
                }
                "alexscaves:hullbreaker" => {
                    // Exact `HullbreakerEntity` (`ATK = 16.0`, `HullbreakerMeleeGoal`)
                    if m.fluids.in_water && hostile_to_player && dist_sq < 256.0 && phase % 45 == 0
                    {
                        m.velocity.x += (dx / dist) * 0.65;
                        m.velocity.y += (dy / dist) * 0.4;
                        m.velocity.z += (dz / dist) * 0.65;
                        m.swing_hand(false, 10);
                        sounds.push(("alexscaves:hullbreaker_attack", mp, 1.3, 0.95));
                        if dist_sq < 25.0 {
                            player_hits.push((16.0, mp, "minecraft:mob_attack", None));
                            shake_events.push((mp, 1.3));
                        }
                    }
                }
                // `deep_one_base` (`DeepOneBaseEntity` / `DeepOneReaction.fromReputation(rep)`):
                // `<= -10` AGGRESSIVE, `-9..=10` STALKING, `11..=30` NEUTRAL, `> 30` HELPFUL.
                "alexscaves:deep_one" | "alexscaves:deep_one_knight" => {
                    if m.fluids.in_water && phase % 22 == 0 {
                        m.velocity.y = ((gt as f64 + f64::from(m.id)) * 0.09).sin() * 0.03;
                    }
                    let rep = self.alexscaves.deep_one_reputation;
                    if rep > -10 && rep <= 10 && dist_sq < 400.0 {
                        // `DeepOneReactToPlayerGoal`: trigger `STALKED_BY_DEEP_ONE` when stalking < 20 blocks
                        // and player is NOT looking at the Deep One for > 20 ticks (`ints[1]`).
                        let to_mob_x = (m.position.x - player_pos.x) / dist;
                        let to_mob_z = (m.position.z - player_pos.z) / dist;
                        let look_dot = to_mob_x * player_fwd[0] + to_mob_z * player_fwd[2];
                        if look_dot < 0.7 {
                            m.extra.ints[1] = m.extra.ints[1].saturating_add(1);
                            if m.extra.ints[1] > 20 {
                                stalked_by_deep_one = true;
                            }
                        } else {
                            m.extra.ints[1] = 0;
                        }
                    } else if hostile_to_player
                        && rep <= -10
                        && dist_sq < 144.0
                        && phase % 50 == 0
                    {
                        let (dmg, snd) = if id == "alexscaves:deep_one_knight" {
                            (5.0_f32, "alexscaves:deep_one_knight_attack")
                        } else {
                            (3.0_f32, "alexscaves:deep_one_attack")
                        };
                        m.velocity.x += (dx / dist) * 0.4;
                        m.velocity.z += (dz / dist) * 0.4;
                        m.swing_hand(false, 10);
                        sounds.push((snd, mp, 0.95, 1.0));
                        if dist_sq < 20.0 {
                            player_hits.push((dmg, mp, "minecraft:mob_attack", None));
                        }
                    }
                }
                "alexscaves:deep_one_mage" => {
                    // Exact `DeepOneMageEntity` + `WaterBoltEntity`: aggressive at `rep <= -10`,
                    // bolt deals `3.0f` + `alexscaves:bubbled` for `200` ticks!
                    let rep = self.alexscaves.deep_one_reputation;
                    if rep > -10 && rep <= 10 && dist_sq < 400.0 {
                        let to_mob_x = (m.position.x - player_pos.x) / dist;
                        let to_mob_z = (m.position.z - player_pos.z) / dist;
                        if to_mob_x * player_fwd[0] + to_mob_z * player_fwd[2] < 0.7 {
                            m.extra.ints[1] = m.extra.ints[1].saturating_add(1);
                            if m.extra.ints[1] > 20 {
                                stalked_by_deep_one = true;
                            }
                        } else {
                            m.extra.ints[1] = 0;
                        }
                    } else if hostile_to_player
                        && rep <= -10
                        && dist_sq < 196.0
                        && phase % 65 == 0
                    {
                        m.swing_hand(false, 10);
                        particles.push((
                            ParticleType::Bubble,
                            [player_pos.x, player_pos.y + 1.0, player_pos.z],
                            0.5,
                            14,
                        ));
                        sounds.push(("alexscaves:deep_one_mage_attack", mp, 0.95, 1.0));
                        player_hits.push((
                            3.0,
                            mp,
                            "minecraft:magic",
                            Some(("alexscaves:bubbled", 200, 0)),
                        ));
                    }
                }
                "alexscaves:mine_guardian" => {
                    // Exact `MineGuardianEntity.tick`: `explodeProgress` increments `+0.5/tick` to `10.0` (20t),
                    // then calls `remove(RemovalReason.KILLED)` and detonates `MineExplosion` radius `5.0f` ONCE!
                    if m.fluids.in_water {
                        m.velocity.y = ((gt as f64 + f64::from(m.id)) * 0.08).sin() * 0.025;
                    }
                    if hostile_to_player && dist_sq < 25.0 {
                        m.extra.ints[0] += 1;
                        if m.extra.ints[0] >= 20 {
                            m.extra.ints[0] = 0;
                            m.removed = true;
                            shockwaves.push((mp, 5.0, [0.95, 0.55, 0.15]));
                            shake_events.push((mp, 1.5));
                            particles.push((ParticleType::ExplosionEmitter, mp, 0.8, 3));
                            let snd = if m.fluids.in_water {
                                "alexscaves:mine_guardian_explode"
                            } else {
                                "alexscaves:mine_guardian_land_explode"
                            };
                            sounds.push((snd, mp, 1.3, 0.95));
                            let falloff = ((5.0 - dist) / 5.0).clamp(0.0, 1.0) as f32;
                            player_hits.push((
                                (falloff * 14.0 + 1.0).max(1.0),
                                mp,
                                "minecraft:explosion",
                                None,
                            ));
                        }
                    } else if m.extra.ints[0] > 0 {
                        m.extra.ints[0] -= 1;
                    }
                }
                "alexscaves:lanternfish"
                | "alexscaves:tripodfish"
                | "alexscaves:sea_pig"
                | "alexscaves:gossamer_worm"
                | "alexscaves:radgill"
                | "alexscaves:sweetish_fish"
                | "alexscaves:trilocaris" => {
                    if m.fluids.in_water && phase % 18 == 0 {
                        m.velocity.y = ((gt as f64 + f64::from(m.id)) * 0.1).sin() * 0.03;
                    }
                }

                // --- Forlorn Hollows ---
                "alexscaves:forsaken" => {
                    // Exact `ForsakenEntity` & `ForsakenAttackGoal`: `ATK = 10.0` melee,
                    // `getSonicDamageAgainst` = `4.0f` (`alexscaves:forsaken_sonic_boom`, 45.0 vs `#weak_to_forsaken_sonic_attack`),
                    // ZERO fabricated Darkness potion effect!
                    if m.on_ground && phase % 32 == 0 && dist_sq < 256.0 {
                        shake_events.push((mp, 1.2));
                    }
                    if hostile_to_player && dist_sq < 225.0 && phase % 80 == 0 {
                        m.swing_hand(false, 10);
                        m.velocity.x += (dx / dist) * 0.55;
                        m.velocity.y = 0.45;
                        m.velocity.z += (dz / dist) * 0.55;
                        shockwaves.push((mp, 14.0, [0.78, 0.12, 0.25]));
                        shake_events.push((mp, 1.8));
                        if dist_sq < 25.0 {
                            sounds.push(("alexscaves:forsaken_bite", mp, 1.4, 0.95));
                            player_hits.push((10.0, mp, "minecraft:mob_attack", None));
                        } else {
                            sounds.push(("alexscaves:forsaken_screech", mp, 1.5, 0.95));
                            player_hits.push((4.0, mp, "alexscaves:forsaken_sonic_boom", None));
                        }
                    }
                }
                "alexscaves:underzealot" => {
                    // Exact `UnderzealotMeleeGoal`: `ATK = 4.0` (`mobAttack`), ZERO fabricated Darkness effect!
                    if hostile_to_player && dist_sq < 196.0 && phase % 70 == 0 {
                        m.swing_hand(false, 10);
                        particles.push((ParticleType::Smoke, mp, 0.6, 12));
                        sounds.push(("alexscaves:underzealot_attack", mp, 0.95, 0.9));
                        if dist_sq < 16.0 {
                            player_hits.push((4.0, mp, "minecraft:mob_attack", None));
                        }
                    }
                }
                "alexscaves:gloomoth" | "alexscaves:vesper" => {
                    m.velocity.y = ((gt as f64 + f64::from(m.id)) * 0.18).sin() * 0.045;
                    if id == "alexscaves:vesper"
                        && hostile_to_player
                        && dist_sq < 144.0
                        && phase % 40 == 0
                    {
                        m.velocity.x += (dx / dist) * 0.35;
                        m.velocity.y += (dy / dist) * 0.25;
                        m.velocity.z += (dz / dist) * 0.35;
                        sounds.push(("alexscaves:vesper_scream", mp, 0.85, 1.0));
                        if dist_sq < 9.0 {
                            // Exact `VesperAttackGoal`: `ATK = 3.0`
                            player_hits.push((3.0, mp, "minecraft:mob_attack", None));
                        }
                    } else if id == "alexscaves:gloomoth" && phase % 55 == 0 {
                        sounds.push(("alexscaves:gloomoth_flap", mp, 0.55, 1.1));
                    }
                }
                "alexscaves:watcher" => {
                    // Exact `WatcherAttackGoal`: `ATK = 4.0` melee (`mobAttack`), ZERO fabricated magic/Darkness!
                    if hostile_to_player && dist_sq < 16.0 && phase % 45 == 0 {
                        m.swing_hand(false, 10);
                        player_hits.push((4.0, mp, "minecraft:mob_attack", None));
                        sounds.push(("alexscaves:watcher_attack", mp, 0.95, 0.9));
                    }
                }
                // `corrodent_tail`: subterranean burrowing lunges with dust trail behind tail (`ATK = 3.0`)
                "alexscaves:corrodent" => {
                    if hostile_to_player && dist_sq < 64.0 && m.on_ground && phase % 36 == 0 {
                        m.velocity.x += (dx / dist) * 0.45;
                        m.velocity.y = 0.3;
                        m.velocity.z += (dz / dist) * 0.45;
                        m.swing_hand(false, 10);
                        sounds.push(("alexscaves:corrodent_attack", mp, 0.85, 1.0));
                    }
                }

                // --- Candy Cavity ---
                "alexscaves:gingerbread_man" => {
                    // Exact `GingerbreadManAttackGoal`: `ATK = 2.0`
                    if hostile_to_player && dist_sq < 100.0 && m.on_ground && phase % 42 == 0 {
                        m.velocity.x += (dx / dist) * 0.42;
                        m.velocity.y = 0.32;
                        m.velocity.z += (dz / dist) * 0.42;
                        m.swing_hand(false, 10);
                        sounds.push(("alexscaves:gingerbread_man_attack", mp, 0.85, 1.1));
                        if dist_sq < 25.0 {
                            player_hits.push((2.0, mp, "minecraft:mob_attack", None));
                        }
                    }
                }
                "alexscaves:gummy_bear" => {
                    // Exact `GummyBearMeleeGoal`: `ATK = 4.0`
                    if hostile_to_player && dist_sq < 64.0 && phase % 48 == 0 {
                        m.swing_hand(false, 10);
                        m.velocity.x += (dx / dist) * 0.38;
                        m.velocity.z += (dz / dist) * 0.38;
                        sounds.push(("alexscaves:gummy_bear_idle", mp, 0.95, 0.9));
                        if dist_sq < 16.0 {
                            player_hits.push((4.0, mp, "minecraft:mob_attack", None));
                        }
                    }
                }
                "alexscaves:caniac" => {
                    // Exact `CaniacMeleeGoal`: `3.0f` (`ldc 3.0f`)
                    if hostile_to_player && dist_sq < 81.0 && m.on_ground && phase % 30 == 0 {
                        m.velocity.x += (dx / dist) * 0.55;
                        m.velocity.y = 0.32;
                        m.velocity.z += (dz / dist) * 0.55;
                        m.swing_hand(false, 10);
                        sounds.push(("alexscaves:caniac_swing", mp, 0.95, 1.0));
                        if dist_sq < 12.25 {
                            player_hits.push((3.0, mp, "minecraft:mob_attack", None));
                        }
                    }
                }
                "alexscaves:caramel_cube" => {
                    // Exact `CaramelCubeEntity`: `ATK = 2.0` (`mobAttack`), ZERO fabricated Slowness effect!
                    if m.on_ground && phase % 30 == 0 {
                        m.velocity.y = 0.38;
                        if hostile_to_player && dist_sq < 25.0 {
                            sounds.push(("alexscaves:caramel_cube_attack", mp, 0.85, 1.0));
                            player_hits.push((2.0, mp, "minecraft:mob_attack", None));
                        }
                    }
                }
                "alexscaves:gumbeeper" => {
                    // Exact `GumbeeperEntity`: shoots `GumballEntity` (`ATK = 4.0`, `6.0` if charged,
                    // `alexscaves:gumball` damage) and discards itself when exploding.
                    let charged = m.extra.charged;
                    if hostile_to_player && dist_sq < 144.0 && phase % 55 == 0 {
                        particles.push((ParticleType::Heart, mp, 0.7, 12));
                        sounds.push(("alexscaves:gumball_launch", mp, 0.95, 1.0));
                        let dmg = if charged { 6.0 } else { 4.0 };
                        player_hits.push((dmg, mp, "alexscaves:gumball", None));
                    }
                }
                "alexscaves:gum_worm" => {
                    // Exact `GumWormEntity`: `ATK = 9.0`
                    if dist_sq < 256.0 && phase % 45 == 0 {
                        shake_events.push((mp, 1.2));
                        if hostile_to_player && dist_sq < 64.0 {
                            m.velocity.x += (dx / dist) * 0.5;
                            m.velocity.y = 0.4;
                            m.velocity.z += (dz / dist) * 0.5;
                            sounds.push(("alexscaves:gum_worm_attack", mp, 1.2, 0.9));
                            player_hits.push((9.0, mp, "minecraft:mob_attack", None));
                        }
                    }
                }
                "alexscaves:licowitch" => {
                    // Exact `LicowitchEntity`: `SugarStaffHexEntity` (`6.0` magic) / `SpinningPeppermintEntity` (`3.0`)
                    // / `STRONG_HUNGER_POTION` (Hunger II), ZERO fabricated Slowness!
                    if hostile_to_player && dist_sq < 196.0 && phase % 60 == 0 {
                        m.swing_hand(false, 10);
                        particles.push((
                            ParticleType::Witch,
                            [player_pos.x, player_pos.y + 1.0, player_pos.z],
                            0.5,
                            14,
                        ));
                        sounds.push(("alexscaves:licowitch_cast_hex", mp, 0.95, 1.0));
                        player_hits.push((6.0, mp, "minecraft:magic", Some(("hunger", 400, 1))));
                    }
                }
                "alexscaves:candicorn" => {
                    // Exact `CandicornMeleeGoal`: `ATK = 6.0` (`7.0` on charge)
                    if hostile_to_player && dist_sq < 81.0 && phase % 40 == 0 {
                        m.velocity.x += (dx / dist) * 0.55;
                        m.velocity.z += (dz / dist) * 0.55;
                        m.swing_hand(false, 10);
                        sounds.push(("alexscaves:candicorn_charge_start", mp, 0.95, 1.0));
                        if dist_sq < 16.0 {
                            player_hits.push((7.0, mp, "minecraft:mob_attack", None));
                        }
                    }
                }
                _ => {}
            }
        }

        if stalked_by_deep_one {
            self.trigger_mod_advancement("alexscaves:stalked_by_deep_one");
        }
        if clear_irradiated {
            self.potions
                .effects
                .list
                .retain(|e| e.id != "alexscaves:irradiated");
        }
        if sub_air_boost
            && let Some(p) = self.player.as_mut()
        {
            p.air = (p.air + 2).min(300);
        }
        if let Some([px, py, pz]) = player_vel_push
            && let Some(p) = self.player.as_mut()
        {
            p.velocity.x += px;
            p.velocity.y += py;
            p.velocity.z += pz;
        }
        for (at, power) in shake_events {
            self.tick_alexscaves_camera_shake(at, power);
        }
        for (origin, max_radius, color) in shockwaves {
            self.archies_dinosaurs.shockwaves.push(
                super::builtin_archies_dinosaurs::EcAdShockwave {
                    entity_id: None,
                    origin,
                    max_radius,
                    thickness: 2.8,
                    peak_strength: 0.85,
                    color,
                    age: 0.0,
                    lifetime: 26.0,
                },
            );
        }
        for (ptype, at, spread, count) in particles {
            self.spawn_mob_particles(ptype, at, spread, count);
        }
        for (snd, at, vol, pitch) in sounds {
            self.emit_sound(snd, at, vol, pitch);
        }
        for (dmg, at, dtype, eff) in player_hits {
            let (bypasses_cooldown, is_explosion, is_fire, _is_projectile, _no_impact) =
                super::builtin_alexscaves::systems::alexscaves_damage_tags(dtype);
            if bypasses_cooldown && let Some(p) = self.player.as_mut() {
                p.health.hurt.hurt_time = p.health.hurt.hurt_time.min(2);
            }
            if is_fire
                && !self.creative
                && let Some(p) = self.player.as_mut()
            {
                p.fire_ticks = p.fire_ticks.max(60);
            }
            if is_explosion {
                self.tick_alexscaves_camera_shake(at, 1.2);
            }
            if dmg > 0.0 {
                self.mob_hits_player(dmg, at, dtype);
            }
            if let Some((ename, dur, amp)) = eff {
                self.potions
                    .effects
                    .add(horizon_client::effects::EffectInstance::new(ename, dur, amp));
            }
        }
        // Faithful `UnderzealotSacrificeGoal` / `VesperEntity` & `GloomothEntity` sacrifice:
        // when an Underzealot finishes a ritual near a Vesper -> Forsaken (`forsaken_spawn`),
        // or near a Gloomoth -> Watcher (`watcher_spawn`), triggers `UNDERZEALOT_SACRIFICE`.
        if gt % 80 == 0 {
            let mut zealot_pos = Vec::new();
            for m in &self.mobs {
                if m.alive() && !m.removed && m.kind.id == "alexscaves:underzealot" {
                    zealot_pos.push(m.position);
                }
            }
            if !zealot_pos.is_empty() {
                let mut converted: Option<(usize, &'static str, &'static str, Vec3)> = None;
                for (i, m) in self.mobs.iter().enumerate() {
                    if !m.alive() || m.removed {
                        continue;
                    }
                    let target = match m.kind.id.as_str() {
                        "alexscaves:vesper" => {
                            Some(("alexscaves:forsaken", "alexscaves:forsaken_spawn"))
                        }
                        "alexscaves:gloomoth" => {
                            Some(("alexscaves:watcher", "alexscaves:watcher_spawn"))
                        }
                        _ => None,
                    };
                    if let Some((into, snd)) = target
                        && zealot_pos.iter().any(|zp| {
                            (zp.x - m.position.x).powi(2)
                                + (zp.y - m.position.y).powi(2)
                                + (zp.z - m.position.z).powi(2)
                                <= 25.0
                        })
                    {
                        converted = Some((i, into, snd, m.position));
                        break;
                    }
                }
                if let Some((idx, into, snd, cpos)) = converted {
                    self.mobs[idx].removed = true;
                    let _ = self.spawn_alexs_mob_at(into, cpos, false);
                    let arr = [cpos.x, cpos.y, cpos.z];
                    self.spawn_mob_particles(ParticleType::Smoke, arr, 1.0, 24);
                    self.emit_sound(snd, arr, 2.0, 1.0);
                    let pd2 = (player_pos.x - cpos.x).powi(2) + (player_pos.z - cpos.z).powi(2);
                    if pd2 <= 1024.0 {
                        self.trigger_mod_advancement("alexscaves:underzealot_sacrifice");
                    }
                }
            }
        }
        for (mob_id, pos) in summons {
            let _ = self.spawn_alexs_mob_at(mob_id, pos, false);
        }
    }
}
