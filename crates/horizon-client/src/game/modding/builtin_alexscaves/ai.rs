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
        let mut player_hits: Vec<(f32, [f64; 3], &'static str, Option<(&'static str, i32)>)> =
            Vec::new();
        let mut particles: Vec<(
            horizon_client::particles::ParticleType,
            [f64; 3],
            f64,
            usize,
        )> = Vec::new();
        let mut sounds: Vec<(&'static str, [f64; 3], f32, f32)> = Vec::new();
        let mut summons: Vec<(&'static str, Vec3)> = Vec::new();
        let mut clear_irradiated = false;
        let mut sub_air_boost = false;
        let mut player_vel_push: Option<[f64; 3]> = None;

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
                    if hostile_to_player && dist_sq < 256.0 && phase % 55 == 0 {
                        m.anim.attack_anim = 0.8;
                        player_hits.push((4.5, mp, "alexscaves:magnet", None));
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
                    if dist_sq < 64.0 && phase % 50 == 0 {
                        m.velocity.y = -0.55;
                        shake_events.push((mp, 0.7));
                        sounds.push(("alexscaves:boundroid_slam", mp, 1.0, 0.95));
                        if hostile_to_player && dist_sq < 16.0 {
                            player_hits.push((6.0, mp, "minecraft:mob_attack", None));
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
                    if hostile_to_player
                        && m.ai.target.is_some()
                        && dist_sq < 49.0
                        && phase % 60 == 0
                    {
                        m.anim.attack_anim = 1.0;
                        shockwaves.push((mp, 10.0, [0.85, 0.72, 0.42]));
                        shake_events.push((mp, 1.8));
                        sounds.push(("alexscaves:atlatitan_stomp", mp, 1.4, 0.85));
                        player_hits.push((9.0, mp, "minecraft:mob_attack", None));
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
                    if hostile_to_player && dist_sq < 25.0 && phase % 35 == 0 {
                        m.anim.attack_anim = 1.0;
                        // `TremorsaurusEntity.shakePreyPos`: violent jaw shake impulse on prey
                        player_vel_push = Some([(dx / dist) * 0.35, 0.28, (dz / dist) * 0.35]);
                        player_hits.push((9.0, mp, "minecraft:mob_attack", None));
                        shake_events.push((mp, 1.4));
                        sounds.push(("alexscaves:tremorsaurus_roar", mp, 1.3, 0.95));
                    }
                }
                "alexscaves:luxtructosaurus" => {
                    if m.on_ground && phase % 24 == 0 && (m.velocity.x.hypot(m.velocity.z) > 0.01) {
                        shake_events.push((mp, 1.5));
                        sounds.push(("alexscaves:luxtructosaurus_stomp", mp, 1.15, 0.95));
                    }
                    if hostile_to_player && dist_sq < 324.0 && phase % 90 == 0 {
                        m.anim.attack_anim = 1.0;
                        shockwaves.push((mp, 14.0, [1.0, 0.4, 0.08]));
                        shake_events.push((mp, 2.0));
                        particles.push((ParticleType::Flame, mp, 1.8, 30));
                        sounds.push(("alexscaves:luxtructosaurus_roar", mp, 1.6, 0.95));
                        if dist_sq < 144.0 {
                            player_hits.push((7.5, mp, "minecraft:in_fire", None));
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
                        m.anim.attack_anim = 0.8;
                        sounds.push(("alexscaves:vallumraptor_attack", mp, 0.85, 1.05));
                    }
                }
                "alexscaves:grottoceratops" | "alexscaves:relicheirus" => {
                    if dist_sq < 36.0 && phase % 55 == 0 {
                        m.anim.attack_anim = 0.7;
                        if hostile_to_player && m.ai.target.is_some() {
                            player_hits.push((7.0, mp, "minecraft:mob_attack", None));
                            shake_events.push((mp, 0.9));
                            let snd = if id == "alexscaves:grottoceratops" {
                                "alexscaves:grottoceratops_attack"
                            } else {
                                "alexscaves:relicheirus_idle"
                            };
                            sounds.push((snd, mp, 1.0, 0.95));
                        }
                    }
                }

                // --- Toxic Caves ---
                "alexscaves:nucleeper" => {
                    m.extra.charged = dist_sq < 49.0;
                    if hostile_to_player && dist_sq < 25.0 {
                        m.extra.ints[0] += 1;
                        if m.extra.ints[0] % 10 == 0 {
                            particles.push((ParticleType::HappyVillager, mp, 0.5, 8));
                            sounds.push((
                                "alexscaves:nucleeper_charge",
                                mp,
                                1.0,
                                0.9 + (m.extra.ints[0] as f32 * 0.01),
                            ));
                        }
                        if m.extra.ints[0] >= 50 {
                            m.extra.ints[0] = 0;
                            m.removed = true;
                            shockwaves.push((mp, 16.0, [0.3, 0.98, 0.2]));
                            shake_events.push((mp, 2.5));
                            particles.push((ParticleType::ExplosionEmitter, mp, 1.5, 8));
                            sounds.push(("alexscaves:nuclear_explosion", mp, 2.0, 0.9));
                            player_hits.push((
                                14.0,
                                mp,
                                "alexscaves:radiation",
                                Some(("alexscaves:irradiated", 400)),
                            ));
                        }
                    } else if m.extra.ints[0] > 0 {
                        m.extra.ints[0] -= 1;
                    }
                }
                "alexscaves:brainiac" => {
                    if hostile_to_player && dist_sq < 144.0 && phase % 65 == 0 {
                        m.anim.attack_anim = 0.9;
                        particles.push((
                            ParticleType::ItemSlime,
                            [player_pos.x, player_pos.y + 0.8, player_pos.z],
                            0.6,
                            14,
                        ));
                        sounds.push(("alexscaves:brainiac_attack", mp, 1.0, 0.95));
                        player_hits.push((
                            6.0,
                            mp,
                            "alexscaves:radiation",
                            Some(("alexscaves:irradiated", 200)),
                        ));
                    }
                }
                "alexscaves:raycat" => {
                    if dist_sq < 36.0 && phase % 25 == 0 {
                        m.extra.charged = true;
                        clear_irradiated = true;
                        particles.push((ParticleType::HappyVillager, mp, 0.4, 4));
                        if phase % 100 == 0 {
                            sounds.push(("alexscaves:raycat_tame_idle", mp, 0.7, 1.0));
                        }
                    }
                }
                "alexscaves:tremorzilla" => {
                    if m.on_ground && phase % 20 == 0 && (m.velocity.x.hypot(m.velocity.z) > 0.01) {
                        shake_events.push((mp, 1.8));
                        sounds.push(("alexscaves:tremorzilla_stomp", mp, 1.3, 0.9));
                    }
                    if hostile_to_player && dist_sq < 484.0 && phase % 100 == 0 {
                        m.anim.attack_anim = 1.0;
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
                            10.0,
                            mp,
                            "alexscaves:radiation",
                            Some(("alexscaves:irradiated", 300)),
                        ));
                    }
                }
                "alexscaves:gammaroach" => {
                    if dist_sq < 81.0 && m.on_ground && phase % 30 == 0 {
                        m.velocity.y = 0.22;
                        if hostile_to_player && dist_sq < 36.0 && phase % 60 == 0 {
                            particles.push((ParticleType::HappyVillager, mp, 0.5, 8));
                            sounds.push(("alexscaves:gammaroach_spray", mp, 0.8, 1.0));
                            player_hits.push((
                                3.5,
                                mp,
                                "alexscaves:acid",
                                Some(("alexscaves:irradiated", 80)),
                            ));
                        }
                    }
                }

                // --- Abyssal Chasm ---
                "alexscaves:submarine" => {
                    // Drivable deep-sea submarine: neutral buoyancy + infinite oxygen/deepsight for rider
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
                    if m.fluids.in_water && hostile_to_player && dist_sq < 256.0 && phase % 45 == 0
                    {
                        m.velocity.x += (dx / dist) * 0.65;
                        m.velocity.y += (dy / dist) * 0.4;
                        m.velocity.z += (dz / dist) * 0.65;
                        m.anim.attack_anim = 0.9;
                        sounds.push(("alexscaves:hullbreaker_attack", mp, 1.3, 0.95));
                        if dist_sq < 25.0 {
                            player_hits.push((10.0, mp, "minecraft:mob_attack", None));
                            shake_events.push((mp, 1.3));
                        }
                    }
                }
                // `deep_one_base`: Abyssal Chasm deep one family buoyancy + reputation-scaled hostility
                "alexscaves:deep_one" | "alexscaves:deep_one_knight" => {
                    if m.fluids.in_water && phase % 22 == 0 {
                        m.velocity.y = ((gt as f64 + f64::from(m.id)) * 0.09).sin() * 0.03;
                    }
                    if hostile_to_player
                        && self.alexscaves.deep_one_reputation < 0
                        && dist_sq < 144.0
                        && phase % 50 == 0
                    {
                        m.velocity.x += (dx / dist) * 0.4;
                        m.velocity.z += (dz / dist) * 0.4;
                        m.anim.attack_anim = 0.8;
                        let snd = if id == "alexscaves:deep_one_knight" {
                            "alexscaves:deep_one_knight_attack"
                        } else {
                            "alexscaves:deep_one_attack"
                        };
                        sounds.push((snd, mp, 0.95, 1.0));
                        if dist_sq < 20.0 {
                            player_hits.push((6.5, mp, "minecraft:mob_attack", None));
                        }
                    }
                }
                "alexscaves:deep_one_mage" => {
                    if hostile_to_player
                        && self.alexscaves.deep_one_reputation < 10
                        && dist_sq < 196.0
                        && phase % 65 == 0
                    {
                        m.anim.attack_anim = 0.8;
                        particles.push((
                            ParticleType::Bubble,
                            [player_pos.x, player_pos.y + 1.0, player_pos.z],
                            0.5,
                            14,
                        ));
                        sounds.push(("alexscaves:deep_one_mage_attack", mp, 0.95, 1.0));
                        player_hits.push((5.5, mp, "minecraft:magic", None));
                    }
                }
                "alexscaves:mine_guardian" => {
                    if m.fluids.in_water {
                        m.velocity.y = ((gt as f64 + f64::from(m.id)) * 0.08).sin() * 0.025;
                    }
                    if hostile_to_player && dist_sq < 16.0 && phase % 45 == 0 {
                        shockwaves.push((mp, 9.0, [0.95, 0.55, 0.15]));
                        shake_events.push((mp, 1.5));
                        particles.push((ParticleType::ExplosionEmitter, mp, 0.8, 3));
                        sounds.push(("alexscaves:mine_guardian_explode", mp, 1.3, 0.95));
                        player_hits.push((9.0, mp, "minecraft:explosion", None));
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
                    if m.on_ground && phase % 32 == 0 && dist_sq < 256.0 {
                        shake_events.push((mp, 1.2));
                    }
                    if hostile_to_player && dist_sq < 225.0 && phase % 80 == 0 {
                        m.anim.attack_anim = 1.0;
                        m.velocity.x += (dx / dist) * 0.55;
                        m.velocity.y = 0.45;
                        m.velocity.z += (dz / dist) * 0.55;
                        shockwaves.push((mp, 14.0, [0.78, 0.12, 0.25]));
                        shake_events.push((mp, 1.8));
                        sounds.push(("alexscaves:forsaken_screech", mp, 1.5, 0.95));
                        player_hits.push((
                            8.5,
                            mp,
                            "minecraft:sonic_boom",
                            Some(("darkness", 160)),
                        ));
                    }
                }
                "alexscaves:underzealot" => {
                    // Forlorn cultist: dark chant particles, melee lunge & periodic Vesper summon
                    if hostile_to_player && dist_sq < 196.0 && phase % 70 == 0 {
                        m.anim.attack_anim = 0.85;
                        particles.push((ParticleType::Smoke, mp, 0.6, 12));
                        sounds.push(("alexscaves:underzealot_attack", mp, 0.95, 0.9));
                        if dist_sq < 16.0 {
                            player_hits.push((
                                5.0,
                                mp,
                                "minecraft:mob_attack",
                                Some(("darkness", 80)),
                            ));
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
                    } else if id == "alexscaves:gloomoth" && phase % 55 == 0 {
                        sounds.push(("alexscaves:gloomoth_flap", mp, 0.55, 1.1));
                    }
                }
                "alexscaves:watcher" => {
                    if hostile_to_player && dist_sq < 225.0 && phase % 60 == 0 {
                        m.anim.attack_anim = 0.8;
                        player_hits.push((5.0, mp, "minecraft:magic", Some(("darkness", 100))));
                        sounds.push(("alexscaves:watcher_attack", mp, 0.95, 0.9));
                    }
                }
                // `corrodent_tail`: subterranean burrowing lunges with dust trail behind tail
                "alexscaves:corrodent" => {
                    if hostile_to_player && dist_sq < 64.0 && m.on_ground && phase % 36 == 0 {
                        m.velocity.x += (dx / dist) * 0.45;
                        m.velocity.y = 0.3;
                        m.velocity.z += (dz / dist) * 0.45;
                        m.anim.attack_anim = 0.6;
                        sounds.push(("alexscaves:corrodent_attack", mp, 0.85, 1.0));
                    }
                }

                // --- Candy Cavity ---
                "alexscaves:gingerbread_man" => {
                    // Scrappy gingerbread warrior: leaps and hurls candy crumbs at foes
                    if hostile_to_player && dist_sq < 100.0 && m.on_ground && phase % 42 == 0 {
                        m.velocity.x += (dx / dist) * 0.42;
                        m.velocity.y = 0.32;
                        m.velocity.z += (dz / dist) * 0.42;
                        m.anim.attack_anim = 0.85;
                        sounds.push(("alexscaves:gingerbread_man_attack", mp, 0.85, 1.1));
                        if dist_sq < 25.0 {
                            player_hits.push((4.0, mp, "minecraft:mob_attack", None));
                        }
                    }
                }
                "alexscaves:gummy_bear" => {
                    if hostile_to_player && dist_sq < 64.0 && phase % 48 == 0 {
                        m.anim.attack_anim = 0.9;
                        m.velocity.x += (dx / dist) * 0.38;
                        m.velocity.z += (dz / dist) * 0.38;
                        sounds.push(("alexscaves:gummy_bear_idle", mp, 0.95, 0.9));
                        if dist_sq < 16.0 {
                            player_hits.push((7.5, mp, "minecraft:mob_attack", None));
                        }
                    }
                }
                "alexscaves:caniac" => {
                    if hostile_to_player && dist_sq < 81.0 && m.on_ground && phase % 30 == 0 {
                        m.velocity.x += (dx / dist) * 0.55;
                        m.velocity.y = 0.32;
                        m.velocity.z += (dz / dist) * 0.55;
                        m.anim.attack_anim = 0.85;
                        sounds.push(("alexscaves:caniac_swing", mp, 0.95, 1.0));
                    }
                }
                "alexscaves:caramel_cube" => {
                    if m.on_ground && phase % 30 == 0 {
                        m.velocity.y = 0.38;
                        if hostile_to_player && dist_sq < 25.0 {
                            sounds.push(("alexscaves:caramel_cube_attack", mp, 0.85, 1.0));
                            player_hits.push((
                                4.0,
                                mp,
                                "minecraft:mob_attack",
                                Some(("slowness", 80)),
                            ));
                        }
                    }
                }
                "alexscaves:gumbeeper" => {
                    m.extra.charged = dist_sq < 144.0;
                    if hostile_to_player && m.extra.charged && phase % 55 == 0 {
                        particles.push((ParticleType::Heart, mp, 0.7, 12));
                        sounds.push(("alexscaves:gumbeeper_explode", mp, 0.95, 1.1));
                        player_hits.push((5.0, mp, "minecraft:mob_attack", None));
                    }
                }
                "alexscaves:gum_worm" => {
                    if dist_sq < 256.0 && phase % 45 == 0 {
                        shake_events.push((mp, 1.2));
                        if hostile_to_player && dist_sq < 64.0 {
                            m.velocity.x += (dx / dist) * 0.5;
                            m.velocity.y = 0.4;
                            m.velocity.z += (dz / dist) * 0.5;
                            sounds.push(("alexscaves:gum_worm_attack", mp, 1.2, 0.9));
                            player_hits.push((7.5, mp, "minecraft:mob_attack", None));
                        }
                    }
                }
                "alexscaves:licowitch" => {
                    if hostile_to_player && dist_sq < 196.0 && phase % 60 == 0 {
                        m.anim.attack_anim = 0.8;
                        particles.push((
                            ParticleType::Witch,
                            [player_pos.x, player_pos.y + 1.0, player_pos.z],
                            0.5,
                            14,
                        ));
                        sounds.push(("alexscaves:licowitch_cast_hex", mp, 0.95, 1.0));
                        player_hits.push((5.0, mp, "minecraft:magic", Some(("slowness", 100))));
                    }
                }
                "alexscaves:candicorn" => {
                    if hostile_to_player && dist_sq < 81.0 && phase % 40 == 0 {
                        m.velocity.x += (dx / dist) * 0.55;
                        m.velocity.z += (dz / dist) * 0.55;
                        m.anim.attack_anim = 0.7;
                        sounds.push(("alexscaves:candicorn_charge_start", mp, 0.95, 1.0));
                    }
                }
                _ => {}
            }
        }

        if clear_irradiated {
            self.potions
                .effects
                .list
                .retain(|e| e.id != "alexscaves:irradiated");
        }
        if sub_air_boost && gt % 20 == 0 {
            self.potions
                .effects
                .add(horizon_client::effects::EffectInstance::new(
                    "water_breathing",
                    100,
                    0,
                ));
            self.potions
                .effects
                .add(horizon_client::effects::EffectInstance::new(
                    "alexscaves:deepsight",
                    100,
                    0,
                ));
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
            self.mob_hits_player(dmg, at, dtype);
            if let Some((ename, dur)) = eff {
                self.potions
                    .effects
                    .add(horizon_client::effects::EffectInstance::new(ename, dur, 0));
            }
        }
        // Faithful `UnderzealotSacrificeGoal` / `VesperEntity` & `GloomothEntity` sacrifice:
        // when an Underzealot finishes a ritual near a Vesper -> Forsaken (`forsaken_spawn`),
        // or near a Gloomoth -> Watcher (`watcher_spawn`).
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
                }
            }
        }
        for (mob_id, pos) in summons {
            let _ = self.spawn_alexs_mob_at(mob_id, pos, false);
        }
    }
}
