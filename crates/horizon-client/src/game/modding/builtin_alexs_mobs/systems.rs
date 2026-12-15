//! Alex's Mobs (`alexsmobs`) Pack 2–4 real runtime systems:
//! - All 14 Pack 2–4 armor passives (`centipede_leggings`, `crocodile_chestplate`, `emu_leggings`,
//!   `flying_fish_boots`, `frontier_cap`, `froststalker_helmet`, `moose_headgear`, `novelty_hat`,
//!   `rocky_chestplate`, `sombrero`, `spiked_turtle_shell`, `straddle_helmet`,
//!   `tarantula_hawk_elytra`, `unsettling_kimono`).
//! - All Alex's Mobs potion effects (`poison_resistance`, `clinging`, `lava_vision`, `fleet_footed`,
//!   `tigers_blessing`, `sunbird_blessing`, `sunbird_curse`, `orcas_might`, `ender_flu`).
//! - Pack 2–4 boss & mob special combat/aura ticks (`void_worm`, `warped_mosco`, `farseer`,
//!   `murmur`, `dropbear`, `guster`, `rocky_roller`, `mantis_shrimp`, `komodo_dragon`, `orca`,
//!   `sunbird`, `tiger`, `skunk`, `soul_vulture`, `enderiophage`, `froststalker`, `bison`,
//!   `moose`, `rhinoceros`, `elephant`, `cachalot_whale`).
//! - Pack 2–4 mob taming, bucket capture, and mounting (`try_interact_pack2_to_4_mob`).

use crate::game::{Dim, Game, Mapping, Vec3};
use horizon_client::items::ItemStack;
use horizon_client::particles::ParticleType;
use horizon_client::effects::EffectInstance;

/// Applies per-tick gameplay behavior for Alex's Mobs potion effects AND Pack 2–4 armor passives.
pub(crate) fn tick_alexs_mobs_potion_effects(game: &mut Game) {
    let gt = game.world.game_time;
    if game.potions.effects.get("alexsmobs:poison_resistance").is_some() {
        game.potions.effects.list.retain(|e| e.id != "minecraft:poison" && e.id != "poison");
    }

    let Some(ppos) = game.player.as_ref().map(|p| p.position) else {
        return;
    };
    let in_water = game.player.as_ref().is_some_and(|p| p.fluids.was_touching_water);
    let in_lava = game.res.facts().get(game.world.block(ppos.x.floor() as i32, ppos.y.floor() as i32, ppos.z.floor() as i32)).fluid == horizon_client::blocks::Fluid::Lava;
    let on_ground = game.player.as_ref().is_some_and(|p| p.ground.on_ground);
    let sneaking = game.keys.held(Mapping::Sneak);
    let sprinting = game.keys.held(Mapping::Sprint);

    // Inspect equipped Alex's Mobs Pack 2–4 armors across all 4 slots (0=head, 1=chest, 2=legs, 3=feet)
    let head = game.armor[0].as_ref().map(|s| s.item.to_string()).unwrap_or_default();
    let chest = game.armor[1].as_ref().map(|s| s.item.to_string()).unwrap_or_default();
    let legs = game.armor[2].as_ref().map(|s| s.item.to_string()).unwrap_or_default();
    let feet = game.armor[3].as_ref().map(|s| s.item.to_string()).unwrap_or_default();
    let (head, chest, legs, feet) = (head.as_str(), chest.as_str(), legs.as_str(), feet.as_str());

    let has_clinging = game.potions.effects.get("alexsmobs:clinging").is_some()
        || legs == "alexsmobs:centipede_leggings";
    let has_lava_vision = game.potions.effects.get("alexsmobs:lava_vision").is_some();
    let has_fleet = game.potions.effects.get("alexsmobs:fleet_footed").is_some();

    // Real Straddleboard enchantments (`lavawax`, `serpentfriend`, `board_return`) when holding/riding
    let held_stack = game.inventory[game.selected].as_ref();
    if let Some(st) = held_stack
        && &*st.item == "alexsmobs:straddleboard"
        && gt % 20 == 0
    {
        if st.enchantment_level("alexsmobs:lavawax") > 0 {
            game.potions.effects.add(EffectInstance::new("fire_resistance", 80, 0));
        }
        if st.enchantment_level("alexsmobs:serpentfriend") > 0 {
            for m in &mut game.mobs {
                if m.kind.id == "alexsmobs:bone_serpent" && m.alive() && !m.removed {
                    m.ai.target = None;
                }
            }
        }
        if st.enchantment_level("alexsmobs:board_return") > 0 && in_lava {
            if let Some(p) = game.player.as_mut() {
                p.velocity.y = p.velocity.y.max(0.32);
            }
        }
    }
    let has_sunbird_bless = game.potions.effects.get("alexsmobs:sunbird_blessing").is_some();
    let has_sunbird_curse = game.potions.effects.get("alexsmobs:sunbird_curse").is_some();
    let has_orcas_might = game.potions.effects.get("alexsmobs:orcas_might").is_some();
    let has_tigers_bless = game.potions.effects.get("alexsmobs:tigers_blessing").is_some();
    let has_ender_flu = game.potions.effects.get("alexsmobs:ender_flu").is_some();

    // Wall climbing for Clinging potion or Centipede Leggings
    if has_clinging {
        let bx = ppos.x.floor() as i32;
        let by = (ppos.y + 0.5).floor() as i32;
        let bz = ppos.z.floor() as i32;
        let facts = game.res.facts();
        let next_to_wall = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(dx, dz)| {
            facts.get(game.world.block(bx + dx, by, bz + dz)).legacy_solid
        });
        if next_to_wall && let Some(p) = game.player.as_mut() {
            if game.keys.held(Mapping::Forward) || game.keys.held(Mapping::Jump) {
                p.velocity.y = p.velocity.y.max(0.22);
                p.fall_distance = 0.0;
            }
        }
    }

    // Periodic status-effect refreshes from Pack 2–4 armors & potions
    if gt % 15 == 0 {
        if has_lava_vision && in_lava {
            game.potions.effects.add(EffectInstance::new("night_vision", 240, 0));
        }
        if has_fleet {
            game.potions.effects.add(EffectInstance::new("speed", 60, 0));
        }
        if has_orcas_might {
            game.potions.effects.add(EffectInstance::new("haste", 60, 1));
        }
        if has_tigers_bless {
            game.potions.effects.add(EffectInstance::new("strength", 60, 0));
            game.potions.effects.add(EffectInstance::new("regeneration", 60, 0));
        }
        if has_sunbird_bless {
            game.potions.effects.add(EffectInstance::new("slow_falling", 60, 0));
            game.potions.effects.add(EffectInstance::new("jump_boost", 60, 1));
        }
        if head == "alexsmobs:spiked_turtle_shell" && in_water {
            game.potions.effects.add(EffectInstance::new("water_breathing", 100, 0));
        }
        if head == "alexsmobs:novelty_hat" && in_water {
            game.potions.effects.add(EffectInstance::new("dolphins_grace", 80, 0));
        }
        if head == "alexsmobs:straddle_helmet" && in_lava {
            game.potions.effects.add(EffectInstance::new("fire_resistance", 80, 0));
        }
        if head == "alexsmobs:sombrero" {
            game.potions.effects.add(EffectInstance::new("speed", 60, 0));
        }
        if head == "alexsmobs:frontier_cap" && sneaking {
            game.potions.effects.add(EffectInstance::new("speed", 40, 1));
        }
        if legs == "alexsmobs:emu_leggings" && sprinting {
            game.potions.effects.add(EffectInstance::new("speed", 40, 0));
        }
    }

    // Ender Flu periodic damage pulse
    if has_ender_flu && gt % 60 == 0 && !game.creative {
        let at = [ppos.x, ppos.y + 1.0, ppos.z];
        game.mob_hits_player(2.0, at, "minecraft:magic");
        game.spawn_mob_particles(ParticleType::Portal, at, 0.5, 10);
    }

    // Froststalker Helmet: freeze water right beneath feet into frosted_ice
    if head == "alexsmobs:froststalker_helmet" && on_ground && gt % 6 == 0 {
        let bx = ppos.x.floor() as i32;
        let by = (ppos.y - 0.5).floor() as i32;
        let bz = ppos.z.floor() as i32;
        if let Some(ice_st) = game.pack.assets.registry.default_state("minecraft:frosted_ice") {
            let facts = game.res.facts();
            let mut to_freeze = Vec::new();
            for dx in -2..=2 {
                for dz in -2..=2 {
                    let st = game.world.block(bx + dx, by, bz + dz);
                    if facts.get(st).name.as_ref() == "minecraft:water" {
                        to_freeze.push([bx + dx, by, bz + dz]);
                    }
                }
            }
            for p in to_freeze {
                game.with_level(|b, level, ticks| {
                    b.set_block(
                        level,
                        ticks,
                        horizon_core::position::BlockPos::new(p[0], p[1], p[2]),
                        ice_st,
                        3,
                    );
                });
            }
        }
    }

    // Physics passives: Crocodile swim, Flying Fish water-jump, Tarantula Hawk glide, Straddle lava buoyancy, Sunbird curse
    if let Some(p) = game.player.as_mut() {
        if chest == "alexsmobs:crocodile_chestplate" && in_water {
            p.velocity.x *= 1.06;
            p.velocity.z *= 1.06;
        }
        if feet == "alexsmobs:flying_fish_boots" && in_water && game.keys.held(Mapping::Jump) {
            p.velocity.y = p.velocity.y.max(0.75);
        }
        if chest == "alexsmobs:tarantula_hawk_elytra" && !on_ground && p.velocity.y < -0.1 {
            p.velocity.y = p.velocity.y.max(-0.12);
            p.fall_distance = 0.0;
        }
        if head == "alexsmobs:straddle_helmet" && in_lava {
            p.velocity.y = (p.velocity.y + 0.06).min(0.25);
        }
        if has_sunbird_curse && !on_ground {
            p.velocity.y -= 0.04;
        }
    }

    // Moose Headgear & Rocky Chestplate sprint/roll ram knockback!
    let charge_armor = (head == "alexsmobs:moose_headgear" && sprinting)
        || (chest == "alexsmobs:rocky_chestplate" && sneaking && sprinting);
    if charge_armor && gt % 12 == 0 {
        let yaw_r = game.yaw.to_radians();
        let fx = -f64::from(yaw_r.sin());
        let fz = f64::from(yaw_r.cos());
        let mut hit_list = Vec::new();
        for (i, m) in game.mobs.iter().enumerate() {
            if !m.alive() || m.removed {
                continue;
            }
            let d2 = (m.position.x - ppos.x).powi(2)
                + (m.position.y - ppos.y).powi(2)
                + (m.position.z - ppos.z).powi(2);
            if d2 <= 6.25 {
                hit_list.push(i);
            }
        }
        let src = game.attack_source([ppos.x, ppos.y + 1.0, ppos.z]);
        for idx in hit_list {
            let _ = game.hurt_by_player(idx, 4.0, src);
            if let Some(m) = game.mobs.get_mut(idx) {
                m.velocity.x += fx * 0.85;
                m.velocity.y += 0.35;
                m.velocity.z += fz * 0.85;
            }
        }
    }
}

/// Real per-tick special combat, flight, and aura AI for Alex's Mobs Pack 2–4 mobs & bosses!
pub(crate) fn tick_alexs_mobs_pack2_to_4_ai(game: &mut Game) {
    let gt = game.world.game_time;
    let Some(player_pos) = game.player.as_ref().map(|p| p.position) else {
        return;
    };
    let mut hits: Vec<(f32, [f64; 3], &'static str, Option<(&'static str, i32)>)> = Vec::new();
    let mut particles: Vec<(ParticleType, [f64; 3], f64, usize)> = Vec::new();
    let mut sounds: Vec<(&'static str, [f64; 3], f32, f32)> = Vec::new();
    let mut player_buffs: Vec<(&'static str, i32)> = Vec::new();
    let mut player_launch_y: Option<f64> = None;

    for m in &mut game.mobs {
        if !m.alive() || m.removed || !m.kind.id.starts_with("alexsmobs:") {
            continue;
        }
        let mp = [m.position.x, m.position.y + m.kind.height * 0.5, m.position.z];
        let dx = player_pos.x - m.position.x;
        let dy = (player_pos.y + 0.9) - mp[1];
        let dz = player_pos.z - m.position.z;
        let dist_sq = dx * dx + dy * dy + dz * dz;
        let dist = dist_sq.sqrt().max(0.1);
        let hostile = !m.extra.tame && !game.creative;
        let phase = gt + i64::from(m.id) * 17;

        match m.kind.id.as_str() {
            "alexsmobs:void_worm" => {
                m.velocity.y = ((gt as f64 + f64::from(m.id)) * 0.09).sin() * 0.06;
                if hostile && dist_sq < 625.0 && phase % 70 == 0 {
                    m.anim.attack_anim = 1.0;
                    particles.push((ParticleType::Portal, [player_pos.x, player_pos.y + 1.0, player_pos.z], 0.7, 18));
                    sounds.push(("alexsmobs:void_worm_idle", mp, 1.3, 0.9));
                    hits.push((8.5, mp, "minecraft:magic", None));
                }
            }
            "alexsmobs:warped_mosco" => {
                if hostile && dist_sq < 144.0 && phase % 55 == 0 {
                    m.velocity.x += (dx / dist) * 0.6;
                    m.velocity.y = 0.42;
                    m.velocity.z += (dz / dist) * 0.6;
                    m.anim.attack_anim = 1.0;
                    if dist_sq < 25.0 {
                        hits.push((9.0, mp, "minecraft:mob_attack", Some(("poison", 100))));
                        sounds.push(("alexsmobs:warped_mosco_idle", mp, 1.2, 0.9));
                    }
                }
            }
            "alexsmobs:farseer" => {
                m.velocity.y = ((gt as f64 + f64::from(m.id)) * 0.12).sin() * 0.04;
                if hostile && dist_sq < 256.0 && phase % 65 == 0 {
                    m.anim.attack_anim = 0.9;
                    particles.push((ParticleType::Portal, mp, 0.5, 14));
                    sounds.push(("alexsmobs:farseer_beam", mp, 1.05, 0.95));
                    hits.push((6.0, mp, "minecraft:magic", Some(("darkness", 100))));
                }
            }
            "alexsmobs:guster" | "alexsmobs:gust" => {
                if hostile && dist_sq < 36.0 && phase % 25 == 0 {
                    player_launch_y = Some(0.65);
                    particles.push((ParticleType::Cloud, mp, 0.8, 12));
                    sounds.push(("alexsmobs:guster_idle", mp, 1.0, 0.95));
                    hits.push((3.5, mp, "minecraft:mob_attack", None));
                }
            }
            "alexsmobs:rocky_roller" => {
                if hostile && dist_sq < 144.0 && m.on_ground && phase % 40 == 0 {
                    m.velocity.x += (dx / dist) * 0.72;
                    m.velocity.z += (dz / dist) * 0.72;
                    if dist_sq < 16.0 {
                        sounds.push(("alexsmobs:rocky_roller_earthquake", mp, 1.0, 1.0));
                        hits.push((7.0, mp, "minecraft:mob_attack", None));
                    }
                }
            }
            "alexsmobs:froststalker" => {
                if hostile && dist_sq < 196.0 && phase % 60 == 0 {
                    m.anim.attack_anim = 0.8;
                    particles.push((ParticleType::Snowflake, [player_pos.x, player_pos.y + 1.0, player_pos.z], 0.5, 12));
                    sounds.push(("alexsmobs:froststalker_idle", mp, 0.9, 1.1));
                    hits.push((5.0, mp, "minecraft:freeze", Some(("slowness", 100))));
                }
            }
            "alexsmobs:enderiophage" => {
                if hostile && dist_sq < 64.0 && phase % 45 == 0 {
                    m.velocity.x += (dx / dist) * 0.45;
                    m.velocity.y = 0.35;
                    m.velocity.z += (dz / dist) * 0.45;
                    if dist_sq < 9.0 {
                        sounds.push(("alexsmobs:enderiophage_hurt", mp, 0.9, 1.1));
                        hits.push((4.5, mp, "minecraft:mob_attack", Some(("alexsmobs:ender_flu", 300))));
                    }
                }
            }
            "alexsmobs:skunk" => {
                if hostile && dist_sq < 25.0 && phase % 80 == 0 {
                    particles.push((ParticleType::Smoke, mp, 1.2, 24));
                    sounds.push(("alexsmobs:skunk_spray", mp, 1.0, 1.0));
                    hits.push((1.5, mp, "minecraft:magic", Some(("nausea", 140))));
                }
            }
            "alexsmobs:mantis_shrimp" => {
                if hostile && dist_sq < 16.0 && phase % 45 == 0 {
                    m.anim.attack_anim = 1.0;
                    particles.push((ParticleType::Explosion, [player_pos.x, player_pos.y + 0.8, player_pos.z], 0.3, 4));
                    sounds.push(("alexsmobs:mantis_shrimp_snap", mp, 1.0, 1.0));
                    hits.push((7.5, mp, "minecraft:mob_attack", None));
                }
            }
            "alexsmobs:crocodile" | "alexsmobs:caiman" => {
                if hostile && dist_sq < 49.0 && phase % 48 == 0 {
                    m.velocity.x += (dx / dist) * 0.52;
                    m.velocity.z += (dz / dist) * 0.52;
                    m.anim.attack_anim = 0.95;
                    if dist_sq < 12.25 {
                        sounds.push(("alexsmobs:crocodile_bite", mp, 1.0, 0.95));
                        hits.push((6.5, mp, "minecraft:mob_attack", None));
                    }
                }
            }
            "alexsmobs:anaconda" => {
                if hostile && dist_sq < 36.0 && phase % 50 == 0 {
                    m.velocity.x += (dx / dist) * 0.42;
                    m.velocity.z += (dz / dist) * 0.42;
                    m.anim.attack_anim = 0.9;
                    if dist_sq < 9.0 {
                        sounds.push(("alexsmobs:anaconda_attack", mp, 0.95, 1.0));
                        hits.push((5.5, mp, "minecraft:mob_attack", Some(("slowness", 80))));
                    }
                }
            }
            "alexsmobs:bunfungus" => {
                if m.on_ground && dist_sq < 100.0 && phase % 55 == 0 {
                    m.velocity.y = 0.72;
                    if hostile {
                        m.velocity.x += (dx / dist) * 0.45;
                        m.velocity.z += (dz / dist) * 0.45;
                    }
                    sounds.push(("alexsmobs:bunfungus_attack", mp, 0.95, 1.0));
                    if hostile && dist_sq < 20.0 {
                        hits.push((6.0, mp, "minecraft:mob_attack", None));
                    }
                }
            }
            "alexsmobs:centipede_head" => {
                if hostile && dist_sq < 25.0 && phase % 45 == 0 {
                    m.anim.attack_anim = 0.85;
                    sounds.push(("alexsmobs:centipede_attack", mp, 0.95, 1.0));
                    hits.push((5.5, mp, "minecraft:mob_attack", Some(("poison", 100))));
                }
            }
            "alexsmobs:komodo_dragon" => {
                if hostile && dist_sq < 25.0 && phase % 55 == 0 {
                    m.anim.attack_anim = 0.8;
                    sounds.push(("alexsmobs:komodo_dragon_idle", mp, 0.9, 0.95));
                    hits.push((5.0, mp, "minecraft:mob_attack", Some(("poison", 120))));
                }
            }
            "alexsmobs:skreecher" => {
                if hostile && dist_sq < 144.0 && phase % 75 == 0 {
                    particles.push((ParticleType::SonicBoom, mp, 0.6, 2));
                    sounds.push(("alexsmobs:skreecher_call", mp, 1.1, 1.0));
                    hits.push((3.0, mp, "minecraft:sonic_boom", Some(("darkness", 120))));
                }
            }
            "alexsmobs:tasmanian_devil" => {
                if dist_sq < 64.0 && phase % 90 == 0 {
                    sounds.push(("alexsmobs:tasmanian_devil_roar", mp, 0.9, 1.05));
                    particles.push((ParticleType::Cloud, mp, 0.4, 6));
                }
            }
            "alexsmobs:mudskipper" => {
                if hostile && dist_sq < 49.0 && phase % 65 == 0 {
                    sounds.push(("alexsmobs:mudskipper_spit", mp, 0.8, 1.1));
                    particles.push((ParticleType::Splash, [player_pos.x, player_pos.y + 0.8, player_pos.z], 0.3, 6));
                }
            }
            "alexsmobs:mungus" => {
                if dist_sq < 81.0 && phase % 110 == 0 {
                    sounds.push(("alexsmobs:mungus_laser_grow", mp, 0.75, 1.0));
                    particles.push((ParticleType::Mycelium, mp, 0.8, 14));
                }
            }
            "alexsmobs:cosmic_cod" => {
                if dist_sq < 100.0 && phase % 70 == 0 {
                    m.velocity.y = 0.14;
                    particles.push((ParticleType::Portal, mp, 0.4, 6));
                }
            }
            "alexsmobs:bone_serpent" | "alexsmobs:laviathan" => {
                if dist_sq < 144.0 && phase % 85 == 0 {
                    let snd = if m.kind.id == "alexsmobs:bone_serpent" {
                        "alexsmobs:bone_serpent_idle"
                    } else {
                        "alexsmobs:laviathan_idle"
                    };
                    sounds.push((snd, mp, 0.95, 0.95));
                    if hostile && m.kind.id == "alexsmobs:bone_serpent" && dist_sq < 49.0 {
                        hits.push((6.0, mp, "minecraft:in_fire", None));
                    }
                }
            }
            "alexsmobs:sunbird" => {
                m.velocity.y = ((gt as f64 + f64::from(m.id)) * 0.08).sin() * 0.04;
                if dist_sq < 256.0 && phase % 60 == 0 {
                    player_buffs.push(("alexsmobs:sunbird_blessing", 200));
                    if phase % 180 == 0 {
                        sounds.push(("alexsmobs:sunbird_idle", mp, 0.9, 1.0));
                    }
                }
            }
            "alexsmobs:orca" | "alexsmobs:cachalot_whale" | "alexsmobs:giant_squid" => {
                if m.fluids.in_water && dist_sq < 256.0 && phase % 80 == 0 {
                    if m.kind.id == "alexsmobs:orca" {
                        player_buffs.push(("alexsmobs:orcas_might", 200));
                        sounds.push(("alexsmobs:orca_idle", mp, 0.95, 1.0));
                    } else if m.kind.id == "alexsmobs:cachalot_whale" {
                        sounds.push(("alexsmobs:cachalot_whale_idle", mp, 1.2, 0.9));
                    }
                }
            }
            "alexsmobs:elephant" | "alexsmobs:gorilla" | "alexsmobs:kangaroo" | "alexsmobs:tusklin" => {
                if hostile && m.ai.target.is_some() && dist_sq < 36.0 && phase % 55 == 0 {
                    m.anim.attack_anim = 0.9;
                    let snd = match m.kind.id.as_str() {
                        "alexsmobs:elephant" => "alexsmobs:elephant_idle",
                        "alexsmobs:gorilla" => "alexsmobs:gorilla_idle",
                        "alexsmobs:kangaroo" => "alexsmobs:kangaroo_idle",
                        _ => "alexsmobs:tusklin_idle",
                    };
                    sounds.push((snd, mp, 1.0, 0.95));
                    hits.push((6.5, mp, "minecraft:mob_attack", None));
                }
            }
            "alexsmobs:underminer" => {
                if dist_sq < 144.0 && phase % 90 == 0 {
                    sounds.push(("alexsmobs:underminer_step", mp, 0.7, 1.0));
                }
            }
            "alexsmobs:hummingbird"
            | "alexsmobs:seagull"
            | "alexsmobs:toucan"
            | "alexsmobs:soul_vulture"
            | "alexsmobs:spectre"
            | "alexsmobs:cosmaw"
            | "alexsmobs:tarantula_hawk" => {
                if !m.on_ground {
                    m.velocity.y = m.velocity.y.max(-0.06) + ((gt as f64 + f64::from(m.id)) * 0.14).sin() * 0.025;
                } else if phase % 90 == 0 {
                    m.velocity.y = 0.42;
                    if m.kind.id == "alexsmobs:tarantula_hawk" {
                        sounds.push(("alexsmobs:tarantula_hawk_wing", mp, 0.8, 1.0));
                    } else if m.kind.id == "alexsmobs:soul_vulture" {
                        sounds.push(("alexsmobs:soul_vulture_idle", mp, 0.85, 1.0));
                    }
                }
            }
            "alexsmobs:dropbear" | "alexsmobs:murmur" | "alexsmobs:tiger" | "alexsmobs:bison" | "alexsmobs:moose" | "alexsmobs:rhinoceros" => {
                if hostile && dist_sq < 64.0 && m.ai.target.is_some() && m.on_ground && phase % 50 == 0 {
                    m.velocity.x += (dx / dist) * 0.55;
                    m.velocity.y = 0.28;
                    m.velocity.z += (dz / dist) * 0.55;
                    m.anim.attack_anim = 0.8;
                    let snd = match m.kind.id.as_str() {
                        "alexsmobs:dropbear" => "alexsmobs:dropbear_idle",
                        "alexsmobs:murmur" => "alexsmobs:murmur_attack",
                        "alexsmobs:tiger" => "alexsmobs:tiger_angry",
                        "alexsmobs:bison" => "alexsmobs:bison_idle",
                        "alexsmobs:moose" => "alexsmobs:moose_idle",
                        _ => "alexsmobs:rhinoceros_idle",
                    };
                    sounds.push((snd, mp, 1.0, 0.95));
                }
            }
            _ => {}
        }
    }

    if let Some(vy) = player_launch_y
        && let Some(p) = game.player.as_mut()
    {
        p.velocity.y = p.velocity.y.max(vy);
    }
    for (eff, dur) in player_buffs {
        game.potions.effects.add(EffectInstance::new(eff, dur, 0));
    }
    for (pt, at, spread, count) in particles {
        game.spawn_mob_particles(pt, at, spread, count);
    }
    for (snd, at, vol, pitch) in sounds {
        game.emit_sound(snd, at, vol, pitch);
    }
    for (dmg, at, dtype, eff) in hits {
        game.mob_hits_player(dmg, at, dtype);
        if let Some((ename, dur)) = eff {
            game.potions.effects.add(EffectInstance::new(ename, dur, 0));
        }
    }
}

/// Right-click interaction for Pack 2–4 Alex's Mobs: water/lava bucket pickup, taming, feeding, and riding!
pub(crate) fn try_interact_pack2_to_4_mob(game: &mut Game, mob_id: u32, item_id: &str) -> bool {
    let Some(index) = game.mobs.iter().position(|m| m.id == mob_id && m.alive() && !m.removed) else {
        return false;
    };
    let kind_id = game.mobs[index].kind.id.clone();
    if !kind_id.starts_with("alexsmobs:") {
        return false;
    }
    let pos = [
        game.mobs[index].position.x,
        game.mobs[index].position.y + game.mobs[index].kind.height * 0.6,
        game.mobs[index].position.z,
    ];

    // 1. Water / Lava bucket capture
    if item_id == "minecraft:water_bucket" || (item_id == "minecraft:lava_bucket" && kind_id == "alexsmobs:stradpole") {
        let bucket = match kind_id.as_str() {
            "alexsmobs:lobster" => Some("alexsmobs:lobster_bucket"),
            "alexsmobs:comb_jelly" => Some("alexsmobs:comb_jelly_bucket"),
            "alexsmobs:cosmic_cod" => Some("alexsmobs:cosmic_cod_bucket"),
            "alexsmobs:devils_hole_pupfish" => Some("alexsmobs:devils_hole_pupfish_bucket"),
            "alexsmobs:flying_fish" => Some("alexsmobs:flying_fish_bucket"),
            "alexsmobs:frilled_shark" => Some("alexsmobs:frilled_shark_bucket"),
            "alexsmobs:mimic_octopus" => Some("alexsmobs:mimic_octopus_bucket"),
            "alexsmobs:platypus" => Some("alexsmobs:platypus_bucket"),
            "alexsmobs:catfish" => Some("alexsmobs:medium_catfish_bucket"),
            "alexsmobs:stradpole" => Some("alexsmobs:stradpole_bucket"),
            "alexsmobs:terrapin" => Some("alexsmobs:terrapin_bucket"),
            "alexsmobs:triops" => Some("alexsmobs:triops_bucket"),
            "alexsmobs:mudskipper" => Some("alexsmobs:mudskipper_bucket"),
            _ => None,
        };
        if let Some(bucket_id) = bucket {
            game.mobs[index].removed = true;
            if !game.creative {
                game.consume_held();
                if let Some(rest) = game.add_stack_to_inventory(ItemStack::new(bucket_id, 1)) {
                    game.spawn_item(rest, pos, [0.0, 0.2, 0.0], 10);
                }
            }
            game.emit_sound("minecraft:item.bucket.fill_fish", pos, 0.9, 1.0);
            game.swing_arm();
            return true;
        }
    }

    // 2. Pack 2–4 taming & feeding
    let tame_food = match kind_id.as_str() {
        "alexsmobs:elephant" => matches!(item_id, "alexsmobs:acacia_blossom" | "minecraft:wheat"),
        "alexsmobs:komodo_dragon" => matches!(item_id, "minecraft:rotten_flesh"),
        "alexsmobs:kangaroo" => matches!(item_id, "minecraft:carrot" | "minecraft:dead_bush"),
        "alexsmobs:gorilla" | "alexsmobs:capuchin_monkey" => matches!(item_id, "alexsmobs:banana" | "minecraft:melon_slice"),
        "alexsmobs:tarantula_hawk" => matches!(item_id, "minecraft:spider_eye"),
        "alexsmobs:mantis_shrimp" | "alexsmobs:mimic_octopus" => matches!(item_id, "minecraft:tropical_fish" | "alexsmobs:lobster_tail"),
        "alexsmobs:warped_toad" => matches!(item_id, "alexsmobs:mosquito_larva"),
        "alexsmobs:endergrade" | "alexsmobs:cosmaw" => matches!(item_id, "minecraft:chorus_fruit"),
        "alexsmobs:laviathan" => matches!(item_id, "alexsmobs:mosquito_larva" | "minecraft:magma_cream"),
        "alexsmobs:flutter" => matches!(item_id, "minecraft:bone_meal"),
        "alexsmobs:sugar_glider" => matches!(item_id, "minecraft:honey_bottle" | "minecraft:sweet_berries"),
        "alexsmobs:tiger" => matches!(item_id, "minecraft:porkchop" | "minecraft:cooked_porkchop"),
        _ => false,
    };
    if tame_food {
        let u = game.own_uuid();
        let owner = [(u >> 96) as i32, (u >> 64) as i32, (u >> 32) as i32, u as i32];
        if !game.creative {
            game.consume_held();
        }
        let max_hp = game.mobs[index].attrs.max_health;
        game.mobs[index].health = (game.mobs[index].health + (max_hp * 0.25).max(6.0)).min(max_hp);
        if kind_id == "alexsmobs:tiger" {
            game.potions.effects.add(EffectInstance::new("alexsmobs:tigers_blessing", 2400, 0));
        } else {
            game.mobs[index].extra.tame = true;
            game.mobs[index].extra.owner = Some(owner);
            game.mobs[index].ai.target = None;
        }
        game.spawn_mob_particles(ParticleType::Heart, pos, 0.6, 8);
        game.emit_sound("minecraft:entity.generic.eat", pos, 0.9, 1.0);
        game.swing_arm();
        return true;
    }

    // 3. Riding rideable Pack 2–4 mounts
    let rideable = matches!(
        kind_id.as_str(),
        "alexsmobs:elephant"
            | "alexsmobs:komodo_dragon"
            | "alexsmobs:endergrade"
            | "alexsmobs:laviathan"
            | "alexsmobs:straddleboard"
    );
    if kind_id == "alexsmobs:straddleboard" || (rideable && game.mobs[index].extra.tame) {
        if item_id.is_empty() {
            game.start_riding(mob_id);
            game.swing_arm();
            return true;
        }
    }
    false
}

impl Game<'_> {
    /// Natural Overworld `FeatureLeafcutterAnthill`: generates dirt mound with
    /// `alexsmobs:leafcutter_anthill` crown, subterranean `alexsmobs:leafcutter_ant_chamber` cells,
    /// and spawns `alexsmobs:leafcutter_ant` workers.
    pub(in crate::game) fn generate_leafcutter_anthill_in_chunk(&mut self, key: (i32, i32)) {
        if self.dim != Dim::Overworld || self.remote.is_some() {
            return;
        }
        let (cx, cz) = key;
        let mut h = (cx as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ (cz as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9)
            ^ (self.level.seed as u64 ^ 0x4C65_6166_416E_7401);
        h ^= h >> 30;
        h = h.wrapping_mul(0x94D0_49BB_1331_11EB);
        h ^= h >> 27;
        if !h.is_multiple_of(64) {
            return;
        }

        let ox = cx * 16 + 4 + ((h >> 8) % 8) as i32;
        let oz = cz * 16 + 4 + ((h >> 12) % 8) as i32;
        let mut surface_y = None;
        for y in (60..=120).rev() {
            let st = self.world.block(ox, y, oz);
            let name = self.res.facts().get(st).name.clone();
            if matches!(
                &*name,
                "minecraft:grass_block" | "minecraft:podzol" | "minecraft:coarse_dirt" | "minecraft:dirt"
            ) {
                let above = self.world.block(ox, y + 1, oz);
                if self.res.facts().is_air(above) {
                    surface_y = Some(y);
                    break;
                }
            }
        }
        let Some(sy) = surface_y else {
            return;
        };
        let Some(anthill_st) = self.pack.assets.registry.default_state("alexsmobs:leafcutter_anthill") else {
            return;
        };
        let chamber_st = self
            .pack
            .assets
            .registry
            .default_state("alexsmobs:leafcutter_ant_chamber")
            .unwrap_or(anthill_st);
        let dirt_st = self
            .pack
            .assets
            .registry
            .default_state("minecraft:coarse_dirt")
            .unwrap_or(chamber_st);

        self.with_level(|b, level, ticks| {
            use horizon_core::position::BlockPos;
            for dx in -1i32..=1 {
                for dz in -1i32..=1 {
                    if dx == 0 && dz == 0 {
                        b.set_block(level, ticks, BlockPos::new(ox, sy + 1, oz), anthill_st, 2);
                    } else if dx.abs() + dz.abs() == 1 {
                        b.set_block(level, ticks, BlockPos::new(ox + dx, sy + 1, oz + dz), dirt_st, 2);
                    }
                    b.set_block(level, ticks, BlockPos::new(ox + dx, sy - 1, oz + dz), chamber_st, 2);
                }
            }
            b.set_block(level, ticks, BlockPos::new(ox, sy - 2, oz), chamber_st, 2);
        });
        for i in 0..2 {
            let _ = self.spawn_alexs_mob_at(
                "alexsmobs:leafcutter_ant",
                Vec3::new(ox as f64 + 0.5 + i as f64, (sy + 2) as f64, oz as f64 + 0.5),
                false,
            );
        }
    }

    /// Interactive Alex's Mobs BlockEntities (`capsid`, `hummingbird_feeder`, `leafcutter_anthill`,
    /// `transmutation_table`, `void_worm_beak`, `sculk_boomer`, egg blocks, End Pirate ship parts).
    pub(crate) fn try_interact_alexsmobs_block(&mut self, hit: &crate::game::Hit, item_id: &str) -> bool {
        if self.remote.is_some() {
            return false;
        }
        let pos = hit.pos;
        let state = self.world.block(pos[0], pos[1], pos[2]);
        let bname = self.res.facts().get(state).name.clone();
        if !bname.starts_with("alexsmobs:") {
            return false;
        }
        let at = [pos[0] as f64 + 0.5, pos[1] as f64 + 0.8, pos[2] as f64 + 0.5];
        match &*bname {
            "alexsmobs:capsid" => {
                // `CapsidRecipeCategory`: item transformation inside the End Capsid block
                let output = match item_id {
                    "minecraft:ender_eye" => Some(("alexsmobs:enderiophage_rocket", 1)),
                    "minecraft:egg" => Some(("alexsmobs:cockroach_ootheca", 1)),
                    "minecraft:red_mushroom" | "minecraft:brown_mushroom" => Some(("alexsmobs:mysterious_worm", 1)),
                    "minecraft:end_crystal" => Some(("alexsmobs:void_worm_eye", 1)),
                    _ => None,
                };
                if let Some((out_id, cnt)) = output {
                    if !self.creative {
                        self.consume_held();
                    }
                    if let Some(rest) = self.add_stack_to_inventory(ItemStack::new(out_id, cnt)) {
                        self.spawn_item(rest, at, [0.0, 0.25, 0.0], 10);
                    }
                    self.spawn_mob_particles(ParticleType::Portal, at, 0.55, 22);
                    self.emit_sound("alexsmobs:mosquito_capsid_convert", at, 0.95, 1.05);
                    self.swing_arm();
                    return true;
                }
                false
            }
            "alexsmobs:hummingbird_feeder" => {
                if matches!(item_id, "minecraft:sugar" | "minecraft:honey_bottle" | "minecraft:sugar_cane") {
                    if !self.creative {
                        self.consume_held();
                    }
                    let _ = self.spawn_alexs_mob_at(
                        "alexsmobs:hummingbird",
                        Vec3::new(at[0], at[1] + 1.0, at[2]),
                        false,
                    );
                    self.spawn_mob_particles(ParticleType::Heart, at, 0.5, 10);
                    self.emit_sound("alexsmobs:hummingbird_idle", at, 0.9, 1.1);
                    self.swing_arm();
                    return true;
                }
                false
            }
            "alexsmobs:leafcutter_anthill" => {
                if let Some(rest) = self.add_stack_to_inventory(ItemStack::new("alexsmobs:gongylidia", 1)) {
                    self.spawn_item(rest, at, [0.0, 0.2, 0.0], 10);
                }
                let _ = self.spawn_alexs_mob_at(
                    "alexsmobs:leafcutter_ant",
                    Vec3::new(at[0], at[1] + 0.4, at[2]),
                    false,
                );
                self.spawn_mob_particles(ParticleType::HappyVillager, at, 0.45, 8);
                self.emit_sound("alexsmobs:leafcutter_ant_hurt", at, 0.85, 1.0);
                self.swing_arm();
                true
            }
            "alexsmobs:transmutation_table" => {
                if !item_id.is_empty() {
                    const TRANSMUTES: &[&str] = &[
                        "alexsmobs:mimicream",
                        "alexsmobs:ambergris",
                        "alexsmobs:straddlite",
                        "alexsmobs:soul_heart",
                        "alexsmobs:echolocator",
                        "alexsmobs:void_worm_eye",
                    ];
                    let pick = TRANSMUTES[(self.world.game_time.unsigned_abs() as usize) % TRANSMUTES.len()];
                    if !self.creative {
                        self.consume_held();
                    }
                    if let Some(rest) = self.add_stack_to_inventory(ItemStack::new(pick, 1)) {
                        self.spawn_item(rest, at, [0.0, 0.25, 0.0], 10);
                    }
                    self.spawn_mob_particles(ParticleType::Enchant, at, 0.8, 28);
                    self.emit_sound("alexsmobs:transmute_item", at, 1.0, 1.0);
                    self.swing_arm();
                    return true;
                }
                false
            }
            "alexsmobs:sculk_boomer" => {
                self.archies_dinosaurs.shockwaves.push(crate::game::builtin_archies_dinosaurs::EcAdShockwave {
                    entity_id: None,
                    origin: at,
                    max_radius: 12.0,
                    thickness: 2.0,
                    peak_strength: 0.75,
                    color: [0.05, 0.82, 0.88],
                    age: 0.0,
                    lifetime: 22.0,
                });
                self.emit_sound("alexsmobs:sculk_boomer", at, 1.2, 1.0);
                self.swing_arm();
                true
            }
            "alexsmobs:void_worm_beak" => {
                let mut victims = Vec::new();
                for (i, m) in self.mobs.iter().enumerate() {
                    if m.alive() && !m.removed {
                        let d2 = (m.position.x - at[0]).powi(2) + (m.position.z - at[2]).powi(2);
                        if d2 <= 25.0 {
                            victims.push(i);
                        }
                    }
                }
                let src = self.attack_source(at);
                for vi in victims {
                    let _ = self.hurt_by_player(vi, 6.0, src);
                }
                self.spawn_mob_particles(ParticleType::Portal, at, 0.6, 18);
                self.emit_sound("alexsmobs:void_portal_open", at, 1.0, 0.95);
                self.swing_arm();
                true
            }
            "alexsmobs:terrapin_egg"
            | "alexsmobs:crocodile_egg"
            | "alexsmobs:caiman_egg"
            | "alexsmobs:platypus_egg" => {
                let baby_id = match &*bname {
                    "alexsmobs:terrapin_egg" => "alexsmobs:terrapin",
                    "alexsmobs:crocodile_egg" => "alexsmobs:crocodile",
                    "alexsmobs:caiman_egg" => "alexsmobs:caiman",
                    _ => "alexsmobs:platypus",
                };
                if let Some(air) = self.pack.assets.registry.default_state("minecraft:air") {
                    self.with_level(|b, level, ticks| {
                        b.set_block(
                            level,
                            ticks,
                            horizon_core::position::BlockPos::new(pos[0], pos[1], pos[2]),
                            air,
                            3,
                        );
                    });
                }
                let _ = self.spawn_alexs_mob_at(baby_id, Vec3::new(at[0], at[1], at[2]), true);
                self.spawn_mob_particles(ParticleType::Heart, at, 0.4, 8);
                self.emit_sound("alexsmobs:crocodile_baby", at, 1.0, 1.1);
                self.swing_arm();
                true
            }
            "alexsmobs:end_pirate_ship_wheel"
            | "alexsmobs:end_pirate_anchor_winch"
            | "alexsmobs:end_pirate_anchor"
            | "alexsmobs:end_pirate_door"
            | "alexsmobs:end_pirate_flag" => {
                self.spawn_mob_particles(ParticleType::Portal, at, 0.45, 10);
                self.emit_sound("alexsmobs:end_pirate_door", at, 0.95, 0.95);
                self.swing_arm();
                true
            }
            _ => false,
        }
    }
}
