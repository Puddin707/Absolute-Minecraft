//! Alex's Caves (`alexscaves`) real armor set passives, status effect ticking,
//! and cave block/environmental hazard systems (Acid, Purple Soda, Geothermal Vents, Magnets).

use super::super::*;

pub(crate) fn wearing_hazmat_suit(game: &Game<'_>) -> bool {
    game.armor
        .iter()
        .filter(|slot| {
            slot.as_ref()
                .is_some_and(|s| s.item.starts_with("alexscaves:hazmat_"))
        })
        .count()
        >= 3
}

/// Evaluates Alex's Caves custom damage-type tags (`bypasses_cooldown`, `is_explosion`,
/// `is_fire`, `is_projectile`, `no_impact`) for runtime combat & hazard dispatch.
pub(crate) fn alexscaves_damage_tags(dtype: &str) -> (bool, bool, bool, bool, bool) {
    let bypasses_cooldown = matches!(
        dtype,
        "alexscaves:acid" | "alexscaves:radiation" | "alexscaves:raygun"
    );
    let is_explosion = matches!(dtype, "alexscaves:nuke" | "minecraft:explosion");
    let is_fire = matches!(
        dtype,
        "alexscaves:nuke" | "minecraft:on_fire" | "minecraft:lava"
    );
    let is_projectile = matches!(dtype, "alexscaves:raygun" | "alexscaves:desolate_dagger");
    let no_impact = matches!(dtype, "alexscaves:radiation" | "alexscaves:acid");
    (
        bypasses_cooldown,
        is_explosion,
        is_fire,
        is_projectile,
        no_impact,
    )
}

pub(crate) fn tick_alexscaves_player_and_world(game: &mut Game<'_>) {
    let gt = game.world.game_time;
    let Some(ppos) = game.player.as_ref().map(|p| p.position) else {
        return;
    };
    let in_water = game
        .player
        .as_ref()
        .is_some_and(|p| p.fluids.was_touching_water);
    let on_ground = game.player.as_ref().is_some_and(|p| p.ground.on_ground);
    let at = [ppos.x, ppos.y + 0.8, ppos.z];

    // 0. Auto-sync 3D custom mod armors (Alex's Caves + Alex's Mobs) whenever player armor slots change
    if gt % 5 == 0 {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        for slot in &game.armor {
            slot.as_ref().map(|s| &*s.item).hash(&mut hasher);
        }
        let sig = hasher.finish();
        if sig != game.alexscaves.last_armor_hash {
            game.alexscaves.last_armor_hash = sig;
            game.sync_local_curios_wearables();
        }
    }

    // 1. Real Armor Set Passives (checked every 10 ticks for effects, every tick for physics)
    let mut diving_pieces = 0u8;
    let mut darkness_pieces = 0u8;
    let mut primordial_pieces = 0u8;
    let mut gingerbread_pieces = 0u8;
    let mut has_rainbounce = false;
    let mut has_metal_armor = false;
    for slot in &game.armor {
        let Some(stack) = slot.as_ref() else { continue };
        let id = &*stack.item;
        if id.starts_with("alexscaves:diving_") {
            diving_pieces += 1;
        }
        if matches!(
            id,
            "alexscaves:hood_of_darkness" | "alexscaves:cloak_of_darkness"
        ) {
            darkness_pieces += 1;
        }
        if id.starts_with("alexscaves:primordial_") {
            primordial_pieces += 1;
        }
        if id.starts_with("alexscaves:gingerbread_") {
            gingerbread_pieces += 1;
        }
        if id == "alexscaves:rainbounce_boots" {
            has_rainbounce = true;
        }
        if id.contains("iron_") || id.contains("chainmail_") || id.contains("diving_") {
            has_metal_armor = true;
        }
    }

    if gt % 15 == 0 {
        if diving_pieces >= 1 && in_water {
            game.potions
                .effects
                .add(horizon_client::effects::EffectInstance::new(
                    "water_breathing",
                    100,
                    0,
                ));
            game.potions
                .effects
                .add(horizon_client::effects::EffectInstance::new(
                    "alexscaves:deepsight",
                    100,
                    0,
                ));
        }
        if darkness_pieces >= 2 {
            game.potions
                .effects
                .add(horizon_client::effects::EffectInstance::new(
                    "alexscaves:darkness_incarnate",
                    80,
                    0,
                ));
            game.potions
                .effects
                .add(horizon_client::effects::EffectInstance::new(
                    "night_vision",
                    240,
                    0,
                ));
            // `alexscaves:shaded_respite`: bonus regeneration + swiftness in dim caverns
            let shaded = game
                .armor
                .iter()
                .filter_map(|s| s.as_ref())
                .map(|s| s.enchantment_level("alexscaves:shaded_respite"))
                .sum::<u32>();
            if shaded > 0 {
                let lx = ppos.x.floor() as i32;
                let ly = ppos.y.floor() as i32;
                let lz = ppos.z.floor() as i32;
                let block_light = game.world.light(lx, ly, lz) & 0x0F;
                if block_light <= 7 {
                    game.potions
                        .effects
                        .add(horizon_client::effects::EffectInstance::new(
                            "regeneration",
                            80,
                            shaded.saturating_sub(1) as i32,
                        ));
                    game.potions
                        .effects
                        .add(horizon_client::effects::EffectInstance::new("speed", 80, 0));
                }
            }
        }
        if primordial_pieces >= 3 {
            game.potions
                .effects
                .add(horizon_client::effects::EffectInstance::new("haste", 80, 0));
        }
        if gingerbread_pieces >= 3 {
            game.potions
                .effects
                .add(horizon_client::effects::EffectInstance::new(
                    "alexscaves:sugar_rush",
                    80,
                    0,
                ));
        }
    }

    // Physics passives: Diving swim speed, Darkness cloak glide, Rainbounce bounce, Sugar Rush speed
    if let Some(p) = game.player.as_mut() {
        if diving_pieces >= 2 && in_water {
            p.velocity.x *= 1.06;
            p.velocity.z *= 1.06;
        }
        if darkness_pieces >= 2 && !on_ground && p.velocity.y < -0.12 {
            p.velocity.y = p.velocity.y.max(-0.14);
            p.fall_distance = 0.0;
        }
        if has_rainbounce {
            if p.velocity.y > 0.35 && !on_ground {
                p.velocity.y = p.velocity.y.max(0.62);
            }
            if p.fall_distance > 2.5 && on_ground {
                let bounce = (p.fall_distance * 0.14).clamp(0.45, 0.95);
                p.velocity.y = f64::from(bounce);
                p.fall_distance = 0.0;
            }
        }
    }

    // 2. Irradiated effect damage (unless Hazmat suit or Creative)
    if game.potions.effects.get("alexscaves:irradiated").is_some() {
        if wearing_hazmat_suit(game) {
            game.alexscaves.irradiated_ticks = 0;
        } else if gt % 40 == 0 && !game.creative {
            game.mob_hits_player(1.5, at, "alexscaves:radiation");
            game.spawn_mob_particles(
                horizon_client::particles::ParticleType::HappyVillager,
                at,
                0.4,
                5,
            );
        }
    }
    if game.potions.effects.get("alexscaves:sugar_rush").is_some() && gt % 15 == 0 {
        game.potions
            .effects
            .add(horizon_client::effects::EffectInstance::new("speed", 60, 1));
    }

    // 3. Environmental blocks around player: Acid, Purple Soda, Geothermal Vents, Magnets
    let bx = ppos.x.floor() as i32;
    let by = ppos.y.floor() as i32;
    let bz = ppos.z.floor() as i32;
    let feet_name = game
        .res
        .facts()
        .get(game.world.block(bx, by, bz))
        .name
        .clone();
    let below_name = game
        .res
        .facts()
        .get(game.world.block(bx, by - 1, bz))
        .name
        .clone();

    if &*feet_name == "alexscaves:acid" || &*below_name == "alexscaves:acid" {
        if !game.creative && !wearing_hazmat_suit(game) && gt % 15 == 0 {
            game.mob_hits_player(2.0, at, "alexscaves:acid");
            game.spawn_mob_particles(
                horizon_client::particles::ParticleType::HappyVillager,
                at,
                0.4,
                6,
            );
            game.emit_sound("alexscaves:acid_swim", at, 0.6, 1.1);
        }
    } else if &*feet_name == "alexscaves:purple_soda" || &*below_name == "alexscaves:purple_soda" {
        if let Some(p) = game.player.as_mut() {
            p.velocity.y = (p.velocity.y + 0.045).min(0.28);
        }
        if gt % 20 == 0 {
            game.potions
                .effects
                .add(horizon_client::effects::EffectInstance::new(
                    "alexscaves:sugar_rush",
                    120,
                    0,
                ));
            game.spawn_mob_particles(horizon_client::particles::ParticleType::Bubble, at, 0.4, 6);
            game.emit_sound("alexscaves:purple_soda_swim", at, 0.55, 1.0);
        }
    }

    // Geothermal vent steam column updraft (scans up to 6 blocks below player)
    for dy in 0..=6 {
        let b = game
            .res
            .facts()
            .get(game.world.block(bx, by - dy, bz))
            .name
            .clone();
        if matches!(
            &*b,
            "alexscaves:geothermal_vent" | "alexscaves:thin_geothermal_vent"
        ) {
            if let Some(p) = game.player.as_mut() {
                p.velocity.y = (p.velocity.y + 0.07).min(0.45);
                p.fall_distance = 0.0;
            }
            if gt % 6 == 0 {
                game.spawn_mob_particles(
                    horizon_client::particles::ParticleType::Cloud,
                    [bx as f64 + 0.5, (by - dy) as f64 + 1.1, bz as f64 + 0.5],
                    0.2,
                    2,
                );
            }
            break;
        }
    }

    // Nearby Scarlet (attract) / Azure (repel) Magnet physics when wearing metal armor
    if has_metal_armor && gt % 4 == 0 {
        for dx in -4..=4 {
            for dy in -2..=2 {
                for dz in -4..=4 {
                    let bn = &*game
                        .res
                        .facts()
                        .get(game.world.block(bx + dx, by + dy, bz + dz))
                        .name;
                    let sign = if bn == "alexscaves:scarlet_magnet" {
                        1.0
                    } else if bn == "alexscaves:azure_magnet" {
                        -1.0
                    } else {
                        0.0
                    };
                    if sign != 0.0
                        && let Some(p) = game.player.as_mut()
                    {
                        let vx = (bx + dx) as f64 + 0.5 - p.position.x;
                        let vy = (by + dy) as f64 + 0.5 - p.position.y;
                        let vz = (bz + dz) as f64 + 0.5 - p.position.z;
                        let d = (vx * vx + vy * vy + vz * vz).sqrt().max(0.8);
                        p.velocity.x += (vx / d) * 0.06 * sign;
                        p.velocity.y += (vy / d) * 0.04 * sign;
                        p.velocity.z += (vz / d) * 0.06 * sign;
                        // `PlayerJumpFromMagnetMessage`: jumping breaks free from magnetic pull with an upward boost
                        if sign > 0.0 && game.keys.held(crate::game::Mapping::Jump) {
                            p.velocity.y = p.velocity.y.max(0.62);
                        }
                    }
                }
            }
        }
    }

    // 3b. Luxtructosaurus Boss Encounter Theme (`alexscaves:luxtructosaurus_boss_music`)
    if gt % 420 == 0 {
        let near_lux = game.mobs.iter().any(|m| {
            m.alive()
                && !m.removed
                && m.kind.id == "alexscaves:luxtructosaurus"
                && (m.position.x - ppos.x).powi(2) + (m.position.z - ppos.z).powi(2) <= 2304.0
        });
        if near_lux {
            game.emit_sound("alexscaves:luxtructosaurus_boss_music", at, 0.75, 1.0);
        }
    }

    // 4. Subterranean Cave Biome Ambience & Atmospheric Particles across all 6 Alex's Caves biomes
    if game.dim == crate::game::Dim::Overworld
        && let Some((kind, blend)) = super::worldgen::cave_biome_at_pos(game.level.seed, at)
        && blend > 0.2
    {
        if gt % 180 == 0 {
            let amb = match kind {
                super::worldgen::CaveBiomeKind::MagneticCaves => {
                    "alexscaves:magnetic_caves_ambience_additions"
                }
                super::worldgen::CaveBiomeKind::PrimordialCaves => {
                    "alexscaves:primordial_caves_ambience_additions"
                }
                super::worldgen::CaveBiomeKind::ToxicCaves => {
                    "alexscaves:toxic_caves_ambience_additions"
                }
                super::worldgen::CaveBiomeKind::AbyssalChasm => {
                    "alexscaves:abyssal_chasm_ambience_additions"
                }
                super::worldgen::CaveBiomeKind::ForlornHollows => {
                    "alexscaves:forlorn_hollows_ambience_additions"
                }
                super::worldgen::CaveBiomeKind::CandyCavity => {
                    "alexscaves:candy_cavity_ambience_additions"
                }
            };
            game.emit_sound(amb, at, 0.55 * blend, 1.0);
        }
        if gt % 28 == 0 {
            use horizon_client::particles::ParticleType;
            let ptype = match kind {
                super::worldgen::CaveBiomeKind::MagneticCaves => ParticleType::Crit,
                super::worldgen::CaveBiomeKind::PrimordialCaves => ParticleType::Flame,
                super::worldgen::CaveBiomeKind::ToxicCaves => ParticleType::HappyVillager,
                super::worldgen::CaveBiomeKind::AbyssalChasm => ParticleType::Bubble,
                super::worldgen::CaveBiomeKind::ForlornHollows => ParticleType::Smoke,
                super::worldgen::CaveBiomeKind::CandyCavity => ParticleType::Heart,
            };
            game.spawn_mob_particles(ptype, [at[0], at[1] + 1.2, at[2]], 3.5, 3);
        }
    }

    // 5. Mounted controls (`SubmarineEntity`, `SubterranodonEntity` Jump/Sprint vertical flight;
    // `CandicornEntity` 100-tick `playerDrivenChargeTicks` horn charge)
    tick_alexscaves_mount_controls(game);

    // 6. Real-time Alex's Caves custom render/shader VFX (`HologramProjectorBlockRenderer`,
    // `NotorRenderer`, `RaygunRenderHelper`, `SpinningPeppermintRenderer`, `ClientEvents`)
    tick_alexscaves_vfx(game, ppos, gt);
}

fn tick_alexscaves_mount_controls(game: &mut Game<'_>) {
    if let Some(mount_id) = game.riding {
        let mount_kind = game
            .mobs
            .iter()
            .find(|m| m.id == mount_id && m.alive() && !m.removed)
            .map(|m| m.kind.id.clone());
        if let Some(kind) = mount_kind {
            match kind.as_str() {
                "alexscaves:submarine" | "alexscaves:subterranodon" => {
                    if game.keys.held(crate::game::Mapping::Jump) {
                        let _ = game.on_alexscaves_mounted_key(0);
                    } else if game.keys.held(crate::game::Mapping::Sprint)
                        && !game.keys.held(crate::game::Mapping::Sneak)
                    {
                        let _ = game.on_alexscaves_mounted_key(1);
                    }
                    if kind == "alexscaves:submarine"
                        && game.alexscaves.submarine_lights_on
                        && game.world.game_time % 6 == 0
                        && let Some(m) = game.mobs.iter().find(|m| m.id == mount_id)
                    {
                        let dir = game.forward();
                        let beam = [
                            m.position.x + dir[0] * 3.5,
                            m.position.y + 1.2 + dir[1] * 2.0,
                            m.position.z + dir[2] * 3.5,
                        ];
                        game.spawn_mob_particles(
                            horizon_client::particles::ParticleType::Glow,
                            beam,
                            0.35,
                            3,
                        );
                    }
                }
                "alexscaves:candicorn" if game.alexscaves.candicorn_charge_ticks > 0 => {
                    game.alexscaves.candicorn_charge_ticks -= 1;
                    let dir = game.forward();
                    let mut charge_at = None;
                    if let Some(m) = game.mobs.iter_mut().find(|m| m.id == mount_id) {
                        m.velocity.x = dir[0] * 0.72;
                        m.velocity.z = dir[2] * 0.72;
                        charge_at = Some([m.position.x, m.position.y + 1.0, m.position.z]);
                    }
                    if let Some(at) = charge_at {
                        if game.world.game_time % 4 == 0 {
                            game.spawn_mob_particles(
                                horizon_client::particles::ParticleType::Heart,
                                at,
                                0.5,
                                3,
                            );
                        }
                        if game.world.game_time % 8 == 0 {
                            let hit_idxs: Vec<usize> = game
                                .mobs
                                .iter()
                                .enumerate()
                                .filter_map(|(i, m)| {
                                    if m.id == mount_id || !m.alive() || m.removed || m.extra.tame {
                                        return None;
                                    }
                                    let d2 = (m.position.x - at[0]).powi(2)
                                        + (m.position.z - at[2]).powi(2);
                                    (d2 <= 9.0).then_some(i)
                                })
                                .collect();
                            let src = game.attack_source(at);
                            for hi in hit_idxs {
                                let _ = game.hurt_by_player(hi, 9.0, src);
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    } else if game.alexscaves.candicorn_charge_ticks > 0 {
        game.alexscaves.candicorn_charge_ticks = 0;
    }
}

/// Real-time VFX and HDR `ScreenPostEffect` / `vfx_post` feedback for Alex's Caves custom
/// shader renderers (`ClientEvents`, `HologramProjectorBlockRenderer`, `NotorRenderer`,
/// `RaygunRenderHelper`, `SpinningPeppermintRenderer`).
fn tick_alexscaves_vfx(game: &mut Game<'_>, ppos: Vec3, gt: i64) {
    use horizon_client::particles::ParticleType;

    // 1. `HologramProjectorBlockRenderer`: cyan hologram projection cone above nearby projectors
    if gt % 10 == 0 && game.alexscaves.client_config.emissive_block_models {
        let px = ppos.x.floor() as i32;
        let py = ppos.y.floor() as i32;
        let pz = ppos.z.floor() as i32;
        let mut holo_spots = Vec::new();
        for dx in -6..=6 {
            for dy in -3..=3 {
                for dz in -6..=6 {
                    let st = game.world.block(px + dx, py + dy, pz + dz);
                    if game.res.facts().get(st).name.as_ref() == "alexscaves:hologram_projector" {
                        holo_spots.push([
                            (px + dx) as f64 + 0.5,
                            (py + dy) as f64 + 1.15,
                            (pz + dz) as f64 + 0.5,
                        ]);
                    }
                }
            }
        }
        for spot in holo_spots {
            game.spawn_mob_particles(ParticleType::Glow, spot, 0.25, 3);
            game.spawn_mob_particles(
                ParticleType::Enchant,
                [spot[0], spot[1] + 0.65, spot[2]],
                0.35,
                2,
            );
        }
    }

    // 2. `NotorRenderer`: holographic scan beam cone between active Notor drones and nearby targets
    if gt % 8 == 0 {
        let mut notor_beams = Vec::new();
        for m in &game.mobs {
            if !m.alive() || m.removed || m.kind.id != "alexscaves:notor" {
                continue;
            }
            let d2 = (m.position.x - ppos.x).powi(2) + (m.position.z - ppos.z).powi(2);
            if d2 <= 196.0 {
                notor_beams.push([m.position.x, m.position.y + 0.4, m.position.z]);
            }
        }
        for origin in notor_beams {
            for step in 1..=4 {
                let f = f64::from(step) / 4.0;
                game.spawn_mob_particles(
                    ParticleType::Glow,
                    [
                        origin[0] + (ppos.x - origin[0]) * f,
                        origin[1] + (ppos.y + 1.0 - origin[1]) * f,
                        origin[2] + (ppos.z - origin[2]) * f,
                    ],
                    0.08,
                    1,
                );
            }
        }
    }

    // 3. `RaygunRenderHelper`: sustained green (`RAYGUN_RAY`) / blue (`RAYGUN_BLUE_RAY`) beam trail
    if game.alexscaves.raygun_beam_ticks > 0 && gt % 2 == 0 {
        let dir = game.forward();
        let eye = [ppos.x, ppos.y + 1.45, ppos.z];
        let pt = if game.alexscaves.raygun_gamma_active {
            ParticleType::SoulFireFlame
        } else {
            ParticleType::HappyVillager
        };
        for step in 1..=6 {
            let t = f64::from(step) * 2.5;
            game.spawn_mob_particles(
                pt,
                [
                    eye[0] + dir[0] * t,
                    eye[1] + dir[1] * t,
                    eye[2] + dir[2] * t,
                ],
                0.05,
                1,
            );
        }
    }

    // 4. `SpinningPeppermintRenderer`: glowing candy swirl trail on active spinning peppermints
    if gt % 4 == 0 {
        let mut mint_spots = Vec::new();
        for m in &game.mobs {
            if m.alive() && !m.removed && m.kind.id == "alexscaves:spinning_peppermint" {
                mint_spots.push([m.position.x, m.position.y + 0.4, m.position.z]);
            }
        }
        for spot in mint_spots {
            game.spawn_mob_particles(ParticleType::Heart, spot, 0.25, 2);
            game.spawn_mob_particles(ParticleType::Snowflake, spot, 0.25, 2);
        }
    }
}
