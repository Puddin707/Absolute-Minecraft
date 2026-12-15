//! Alex's Caves (`alexscaves`) real per-tick mob AI & boss special abilities across all 6 cave biomes.

use super::super::*;

impl Game<'_> {
    /// Per-tick special combat, flight, boss abilities, and environmental reactions for Alex's Caves mobs.
    pub(crate) fn tick_alexscaves_entities(&mut self) {
        let gt = self.world.game_time;
        let Some(player_pos) = self.player.as_ref().map(|p| p.position) else {
            return;
        };
        let mut shake_events: Vec<([f64; 3], f32)> = Vec::new();
        let mut shockwaves: Vec<([f64; 3], f32, [f32; 3])> = Vec::new();
        let mut player_hits: Vec<(f32, [f64; 3], &'static str, Option<(&'static str, i32)>)> = Vec::new();
        let mut particles: Vec<(horizon_client::particles::ParticleType, [f64; 3], f64, usize)> = Vec::new();
        let mut sounds: Vec<(&'static str, [f64; 3], f32, f32)> = Vec::new();
        let mut clear_irradiated = false;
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
            let mp = [m.position.x, m.position.y + m.kind.height * 0.5, m.position.z];
            let dx = player_pos.x - m.position.x;
            let dy = (player_pos.y + 0.9) - mp[1];
            let dz = player_pos.z - m.position.z;
            let dist_sq = dx * dx + dy * dy + dz * dz;
            let dist = dist_sq.sqrt().max(0.1);
            let hostile_to_player = !m.extra.tame && !self.creative;
            let phase = gt + i64::from(m.id) * 13;

            match id {
                // --- Magnetic Caves ---
                "alexscaves:teletor" => {
                    m.velocity.y = ((gt as f64 + f64::from(m.id)) * 0.12).sin() * 0.04;
                    if hostile_to_player && dist_sq < 256.0 && phase % 55 == 0 {
                        m.anim.attack_anim = 0.8;
                        player_hits.push((4.0, mp, "alexscaves:magnet", None));
                        particles.push((ParticleType::Crit, [player_pos.x, player_pos.y + 1.0, player_pos.z], 0.4, 8));
                        sounds.push(("minecraft:entity.iron_golem.attack", mp, 0.8, 1.3));
                    }
                }
                "alexscaves:magnetron" => {
                    if phase % 100 == 0 {
                        m.extra.variant = m.extra.variant.wrapping_add(1) % 2;
                    }
                    if hostile_to_player && dist_sq < 144.0 && phase % 20 == 0 {
                        let sign = if m.extra.variant % 2 == 0 { -0.22 } else { 0.22 };
                        player_vel_push = Some([(dx / dist) * sign, 0.08, (dz / dist) * sign]);
                        particles.push((ParticleType::Crit, mp, 0.6, 6));
                    }
                }
                "alexscaves:boundroid" => {
                    if dist_sq < 64.0 && phase % 50 == 0 {
                        m.velocity.y = -0.55;
                        shake_events.push((mp, 0.7));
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
                    if dist_sq < 144.0 && phase % 40 == 0 {
                        particles.push((ParticleType::Enchant, mp, 0.5, 6));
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
                "alexscaves:atlatitan" | "alexscaves:tremorsaurus" => {
                    if m.on_ground
                        && phase % 24 == 0
                        && (m.velocity.x * m.velocity.x + m.velocity.z * m.velocity.z) > 0.012
                    {
                        shake_events.push((mp, 1.2));
                    }
                    if id == "alexscaves:tremorsaurus" && hostile_to_player && dist_sq < 25.0 && phase % 35 == 0 {
                        m.anim.attack_anim = 1.0;
                        player_hits.push((9.0, mp, "minecraft:mob_attack", None));
                        shake_events.push((mp, 1.4));
                        sounds.push(("minecraft:entity.ravager.roar", mp, 1.3, 0.7));
                    }
                }
                "alexscaves:luxtructosaurus" => {
                    // Boss: Lava tephra eruption + flame shockwave stomp!
                    if m.on_ground && phase % 24 == 0 && (m.velocity.x.hypot(m.velocity.z) > 0.01) {
                        shake_events.push((mp, 1.5));
                    }
                    if hostile_to_player && dist_sq < 324.0 && phase % 90 == 0 {
                        m.anim.attack_anim = 1.0;
                        shockwaves.push((mp, 14.0, [1.0, 0.4, 0.08]));
                        shake_events.push((mp, 2.0));
                        particles.push((ParticleType::Flame, mp, 1.8, 30));
                        sounds.push(("minecraft:entity.ender_dragon.growl", mp, 1.5, 0.65));
                        if dist_sq < 144.0 {
                            player_hits.push((7.5, mp, "minecraft:in_fire", None));
                        }
                    }
                }
                "alexscaves:subterranodon" => {
                    // Soaring pterosaur flight
                    if !m.on_ground {
                        m.velocity.y = m.velocity.y.max(-0.06) + ((gt as f64) * 0.1).sin() * 0.015;
                    } else if phase % 80 == 0 {
                        m.velocity.y = 0.45;
                    }
                }
                "alexscaves:vallumraptor" => {
                    if hostile_to_player && dist_sq < 64.0 && m.on_ground && phase % 38 == 0 {
                        m.velocity.x += (dx / dist) * 0.48;
                        m.velocity.y = 0.32;
                        m.velocity.z += (dz / dist) * 0.48;
                        m.anim.attack_anim = 0.8;
                    }
                }
                "alexscaves:grottoceratops" | "alexscaves:relicheirus" => {
                    if dist_sq < 36.0 && phase % 55 == 0 {
                        m.anim.attack_anim = 0.7;
                        if hostile_to_player && m.ai.target.is_some() {
                            player_hits.push((7.0, mp, "minecraft:mob_attack", None));
                            shake_events.push((mp, 0.9));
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
                            sounds.push(("minecraft:entity.creeper.primed", mp, 1.0, 0.8 + (m.extra.ints[0] as f32 * 0.01)));
                        }
                        if m.extra.ints[0] >= 50 {
                            m.extra.ints[0] = 0;
                            m.removed = true;
                            shockwaves.push((mp, 16.0, [0.3, 0.98, 0.2]));
                            shake_events.push((mp, 2.5));
                            particles.push((ParticleType::ExplosionEmitter, mp, 1.5, 8));
                            sounds.push(("minecraft:entity.generic.explode", mp, 2.0, 0.65));
                            player_hits.push((14.0, mp, "alexscaves:radiation", Some(("alexscaves:irradiated", 400))));
                        }
                    } else if m.extra.ints[0] > 0 {
                        m.extra.ints[0] -= 1;
                    }
                }
                "alexscaves:brainiac" => {
                    if hostile_to_player && dist_sq < 144.0 && phase % 65 == 0 {
                        m.anim.attack_anim = 0.9;
                        particles.push((ParticleType::ItemSlime, [player_pos.x, player_pos.y + 0.8, player_pos.z], 0.6, 14));
                        sounds.push(("minecraft:entity.witch.throw", mp, 1.0, 0.7));
                        player_hits.push((6.0, mp, "alexscaves:radiation", Some(("alexscaves:irradiated", 200))));
                    }
                }
                "alexscaves:raycat" => {
                    // Raycat purrs and absorbs player Irradiated effect!
                    if dist_sq < 36.0 && phase % 25 == 0 {
                        m.extra.charged = true;
                        clear_irradiated = true;
                        particles.push((ParticleType::HappyVillager, mp, 0.4, 4));
                    }
                }
                "alexscaves:tremorzilla" => {
                    // Atomic kaiju: seismic footsteps + green atomic breath beam!
                    if m.on_ground && phase % 20 == 0 && (m.velocity.x.hypot(m.velocity.z) > 0.01) {
                        shake_events.push((mp, 1.8));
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
                        sounds.push(("minecraft:entity.warden.sonic_boom", mp, 1.8, 0.65));
                        player_hits.push((10.0, mp, "alexscaves:radiation", Some(("alexscaves:irradiated", 300))));
                    }
                }
                "alexscaves:gammaroach" => {
                    if dist_sq < 81.0 && m.on_ground && phase % 30 == 0 {
                        m.velocity.y = 0.22;
                    }
                }

                // --- Abyssal Chasm ---
                "alexscaves:hullbreaker" => {
                    if m.fluids.in_water && hostile_to_player && dist_sq < 256.0 && phase % 45 == 0 {
                        m.velocity.x += (dx / dist) * 0.65;
                        m.velocity.y += (dy / dist) * 0.4;
                        m.velocity.z += (dz / dist) * 0.65;
                        m.anim.attack_anim = 0.9;
                        if dist_sq < 25.0 {
                            player_hits.push((10.0, mp, "minecraft:mob_attack", None));
                            shake_events.push((mp, 1.3));
                        }
                    }
                }
                "alexscaves:deep_one_mage" => {
                    if hostile_to_player && self.alexscaves.deep_one_reputation < 10 && dist_sq < 196.0 && phase % 65 == 0 {
                        m.anim.attack_anim = 0.8;
                        particles.push((ParticleType::Bubble, [player_pos.x, player_pos.y + 1.0, player_pos.z], 0.5, 14));
                        sounds.push(("minecraft:entity.dolphin.splash", mp, 0.9, 1.1));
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
                        sounds.push(("minecraft:entity.generic.explode", mp, 1.3, 0.9));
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
                    // Apex Forlorn beast: sonic shockwave + darkness + leaping ambush!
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
                        sounds.push(("minecraft:entity.warden.sonic_boom", mp, 1.5, 0.7));
                        player_hits.push((8.5, mp, "minecraft:sonic_boom", Some(("darkness", 160))));
                    }
                }
                "alexscaves:gloomoth" | "alexscaves:vesper" => {
                    m.velocity.y = ((gt as f64 + f64::from(m.id)) * 0.18).sin() * 0.045;
                    if id == "alexscaves:vesper" && hostile_to_player && dist_sq < 144.0 && phase % 40 == 0 {
                        m.velocity.x += (dx / dist) * 0.35;
                        m.velocity.y += (dy / dist) * 0.25;
                        m.velocity.z += (dz / dist) * 0.35;
                    }
                }
                "alexscaves:watcher" => {
                    if hostile_to_player && dist_sq < 225.0 && phase % 60 == 0 {
                        m.anim.attack_anim = 0.8;
                        player_hits.push((5.0, mp, "minecraft:magic", Some(("darkness", 100))));
                        sounds.push(("minecraft:entity.enderman.stare", mp, 0.9, 0.7));
                    }
                }
                "alexscaves:corrodent" => {
                    if hostile_to_player && dist_sq < 64.0 && m.on_ground && phase % 36 == 0 {
                        m.velocity.x += (dx / dist) * 0.45;
                        m.velocity.y = 0.3;
                        m.velocity.z += (dz / dist) * 0.45;
                        m.anim.attack_anim = 0.6;
                    }
                }

                // --- Candy Cavity ---
                "alexscaves:caniac" => {
                    if hostile_to_player && dist_sq < 81.0 && m.on_ground && phase % 30 == 0 {
                        m.velocity.x += (dx / dist) * 0.55;
                        m.velocity.y = 0.32;
                        m.velocity.z += (dz / dist) * 0.55;
                        m.anim.attack_anim = 0.85;
                    }
                }
                "alexscaves:caramel_cube" => {
                    if m.on_ground && phase % 30 == 0 {
                        m.velocity.y = 0.38;
                    }
                }
                "alexscaves:gumbeeper" => {
                    m.extra.charged = dist_sq < 144.0;
                    if hostile_to_player && m.extra.charged && phase % 55 == 0 {
                        particles.push((ParticleType::Heart, mp, 0.7, 12));
                        sounds.push(("minecraft:entity.generic.explode", mp, 0.8, 1.5));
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
                            player_hits.push((7.5, mp, "minecraft:mob_attack", None));
                        }
                    }
                }
                "alexscaves:licowitch" => {
                    if hostile_to_player && dist_sq < 196.0 && phase % 60 == 0 {
                        m.anim.attack_anim = 0.8;
                        particles.push((ParticleType::Witch, [player_pos.x, player_pos.y + 1.0, player_pos.z], 0.5, 14));
                        sounds.push(("minecraft:entity.witch.throw", mp, 0.9, 1.1));
                        player_hits.push((5.0, mp, "minecraft:magic", Some(("slowness", 100))));
                    }
                }
                "alexscaves:candicorn" => {
                    if hostile_to_player && dist_sq < 81.0 && phase % 40 == 0 {
                        m.velocity.x += (dx / dist) * 0.55;
                        m.velocity.z += (dz / dist) * 0.55;
                        m.anim.attack_anim = 0.7;
                    }
                }
                _ => {}
            }
        }

        if clear_irradiated {
            self.potions.effects.list.retain(|e| e.id != "alexscaves:irradiated");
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
            self.archies_dinosaurs.shockwaves.push(super::builtin_archies_dinosaurs::EcAdShockwave {
                entity_id: None,
                origin,
                max_radius,
                thickness: 2.8,
                peak_strength: 0.85,
                color,
                age: 0.0,
                lifetime: 26.0,
            });
        }
        for (ptype, at, spread, count) in particles {
            self.spawn_mob_particles(ptype, at, spread, count);
        }
        for (snd, at, vol, pitch) in sounds {
            self.emit_sound(snd, at, vol, pitch);
        }
        for (dmg, at, dtype, eff) in player_hits {
            self.mob_hits_player(dmg, at, dtype);
            if let Some((ename, dur)) = eff {
                self.potions.effects.add(horizon_client::effects::EffectInstance::new(ename, dur, 0));
            }
        }
    }
}
