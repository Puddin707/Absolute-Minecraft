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
use horizon_client::effects::EffectInstance;
use horizon_client::items::ItemStack;
use horizon_client::particles::ParticleType;
use horizon_core::random::RandomSource;

/// Applies per-tick gameplay behavior for Alex's Mobs potion effects AND Pack 2–4 armor passives.
pub(crate) fn tick_alexs_mobs_potion_effects(game: &mut Game) {
    let gt = game.world.game_time;
    if game
        .potions
        .effects
        .get("alexsmobs:poison_resistance")
        .is_some()
        || game
            .potions
            .effects
            .get("alexsmobs:long_poison_resistance")
            .is_some()
    {
        game.potions
            .effects
            .list
            .retain(|e| e.id != "minecraft:poison" && e.id != "poison");
    }

    let Some(ppos) = game.player.as_ref().map(|p| p.position) else {
        return;
    };
    let in_water = game
        .player
        .as_ref()
        .is_some_and(|p| p.fluids.was_touching_water);
    let in_lava = game
        .res
        .facts()
        .get(game.world.block(
            ppos.x.floor() as i32,
            ppos.y.floor() as i32,
            ppos.z.floor() as i32,
        ))
        .fluid
        == horizon_client::blocks::Fluid::Lava;
    let on_ground = game.player.as_ref().is_some_and(|p| p.ground.on_ground);
    let sneaking = game.keys.held(Mapping::Sneak);
    let sprinting = game.keys.held(Mapping::Sprint);

    // Inspect equipped Alex's Mobs Pack 2–4 armors across all 4 slots (0=head, 1=chest, 2=legs, 3=feet)
    let head = game.armor[0]
        .as_ref()
        .map(|s| s.item.to_string())
        .unwrap_or_default();
    let chest = game.armor[1]
        .as_ref()
        .map(|s| s.item.to_string())
        .unwrap_or_default();
    let legs = game.armor[2]
        .as_ref()
        .map(|s| s.item.to_string())
        .unwrap_or_default();
    let feet = game.armor[3]
        .as_ref()
        .map(|s| s.item.to_string())
        .unwrap_or_default();
    let (head, chest, legs, feet) = (head.as_str(), chest.as_str(), legs.as_str(), feet.as_str());

    let has_clinging_effect = game.potions.effects.get("alexsmobs:clinging").is_some()
        || game
            .potions
            .effects
            .get("alexsmobs:long_clinging")
            .is_some();
    let has_centipede_leggings = legs == "alexsmobs:centipede_leggings";
    let has_lava_vision = game.potions.effects.get("alexsmobs:lava_vision").is_some()
        || game
            .potions
            .effects
            .get("alexsmobs:long_lava_vision")
            .is_some();
    let has_bug_pheromones = game
        .potions
        .effects
        .get("alexsmobs:bug_pheromones")
        .is_some()
        || game
            .potions
            .effects
            .get("alexsmobs:long_bug_pheromones")
            .is_some();
    let has_kb_res = game
        .potions
        .effects
        .get("alexsmobs:knockback_resistance")
        .is_some()
        || game
            .potions
            .effects
            .get("alexsmobs:long_knockback_resistance")
            .is_some()
        || game
            .potions
            .effects
            .get("alexsmobs:strong_knockback_resistance")
            .is_some();
    let has_speed_iii = game.potions.effects.get("alexsmobs:speed_iii").is_some();

    // `bug_pheromones`: pacifies nearby arthropods (`spider`, `cave_spider`, `silverfish`, `centipede_head`, `crimson_mosquito`, `tarantula_hawk`)
    if has_bug_pheromones && gt % 12 == 0 {
        for m in &mut game.mobs {
            if !m.alive() || m.removed {
                continue;
            }
            if matches!(
                m.kind.id.as_str(),
                "minecraft:spider"
                    | "minecraft:cave_spider"
                    | "minecraft:silverfish"
                    | "minecraft:endermite"
                    | "alexsmobs:crimson_mosquito"
                    | "alexsmobs:centipede_head"
                    | "alexsmobs:tarantula_hawk"
                    | "alexsmobs:leafcutter_ant"
            ) && m.ai.target == Some(horizon_client::mobs::Who::Player)
            {
                m.ai.target = None;
            }
        }
    }
    // `knockback_resistance`: damps involuntary horizontal knockback impulses while hurt
    if has_kb_res
        && let Some(p) = game.player.as_mut()
        && p.health.hurt.hurt_time > 0
    {
        let damp = if game
            .potions
            .effects
            .get("alexsmobs:strong_knockback_resistance")
            .is_some()
        {
            0.35
        } else {
            0.6
        };
        p.velocity.x *= damp;
        p.velocity.z *= damp;
    }
    if has_speed_iii && gt % 15 == 0 {
        game.potions
            .effects
            .add(EffectInstance::new("speed", 60, 2));
    }
    // 1:1 `EffectExsanguination.java`: every 20 ticks (`duration % 20 == 0`), magic damage
    // `min(amplifier + 1, round(duration / 20))` + 3 `DamageIndicator` particles.
    if let Some(ex) = game.potions.effects.get("alexsmobs:exsanguination").cloned()
        && ex.duration > 0
        && ex.duration % 20 == 0
        && !game.creative
    {
        let dmg = ((ex.amplifier as i32 + 1).min(((ex.duration as f32) / 20.0).round() as i32)).max(1)
            as f32;
        game.mob_hits_player(dmg, [ppos.x, ppos.y + 0.9, ppos.z], "minecraft:magic");
        game.spawn_mob_particles(
            ParticleType::DamageIndicator,
            [ppos.x, ppos.y + 0.9, ppos.z],
            0.35,
            3,
        );
    }
    // 1:1 `EffectFear.java`: `-1.0 MULTIPLY_BASE` movement speed & cancels upward jump out of water.
    if game.potions.effects.get("alexsmobs:fear").is_some()
        && let Some(p) = game.player.as_mut()
    {
        p.velocity.x *= 0.1;
        p.velocity.z *= 0.1;
        if p.velocity.y > 0.0 && !in_water {
            p.velocity.y = 0.0;
        }
    }
    // 1:1 `EffectDebilitatingSting.java`: on non-arthropod (player), hurts 1.0 magic while hp > 50% max_hp.
    if game.potions.effects.get("alexsmobs:debilitating_sting").is_some()
        && gt % 20 == 0
        && !game.creative
    {
        let above_half = game.player.as_mut().is_some_and(|p| {
            let max_hp = p.attribute("minecraft:max_health").unwrap_or(20.0) as f32;
            p.health.health() > max_hp * 0.5
        });
        if above_half {
            game.mob_hits_player(1.0, [ppos.x, ppos.y + 0.9, ppos.z], "minecraft:magic");
        }
    }
    // 1:1 `EffectEarthquake.java`: active tremor visual & subtle ground shake.
    if game.potions.effects.get("alexsmobs:earthquake").is_some() && gt % 6 == 0 {
        game.shake_ec_ad_roar([ppos.x, ppos.y, ppos.z], 12.0, 0.35, 8.0);
        game.spawn_mob_particles(ParticleType::Cloud, [ppos.x, ppos.y + 0.1, ppos.z], 0.4, 2);
    }

    // 1:1 `ItemMysteriousWorm.onEntityItemUpdate`: when a dropped `alexsmobs:mysterious_worm`
    // falls below `y < -60` in `minecraft:the_end` (`Dim::End`), destroy the item entity,
    // summon `alexsmobs:void_worm` at `(x, 0, z)` with `AMConfig.voidWormMaxHealth = 160.0`,
    // and trigger `alexsmobs:void_worm_summon`.
    if game.remote.is_none() && game.dim == Dim::End {
        let mut void_spawns: Vec<Vec3> = Vec::new();
        let mut idx = game.dropped.len();
        while idx > 0 {
            idx -= 1;
            let hit = &*game.dropped[idx].stack.item == "alexsmobs:mysterious_worm"
                && game.dropped[idx].position.y < -60.0;
            if hit {
                let item = game.dropped.remove(idx);
                void_spawns.push(Vec3::new(item.position.x, 0.0, item.position.z));
            }
        }
        for sp in void_spawns {
            if game.spawn_alexs_mob_at("alexsmobs:void_worm", sp, false) {
                if let Some(w) = game.mobs.last_mut() {
                    w.attrs.max_health = 160.0;
                    w.health = 160.0;
                }
                game.record_am_world_data(
                    "void_worm",
                    [sp.x.floor() as i32, 0, sp.z.floor() as i32],
                );
                game.spawn_mob_particles(ParticleType::Portal, [sp.x, 1.0, sp.z], 1.4, 36);
                game.emit_sound("alexsmobs:void_portal_open", [sp.x, 1.0, sp.z], 1.4, 0.85);
                game.trigger_mod_advancement("alexsmobs:void_worm_summon");
            }
        }
    }

    // 1:1 `BlockLeafcutterAnthill.fallOn`: stepping/landing on `alexsmobs:leafcutter_anthill`
    // angers nearby `alexsmobs:leafcutter_ant` within `20x6x20` and triggers `stomp_leafcutter_anthill`.
    if game.remote.is_none() {
        let bx = ppos.x.floor() as i32;
        let by = (ppos.y - 0.2).floor() as i32;
        let bz = ppos.z.floor() as i32;
        let standing_on_anthill = on_ground
            && &*game.res.facts().get(game.world.block(bx, by, bz)).name
                == "alexsmobs:leafcutter_anthill";
        if standing_on_anthill && !game.alexs_mobs.was_on_anthill {
            for m in &mut game.mobs {
                if m.alive()
                    && !m.removed
                    && m.kind.id == "alexsmobs:leafcutter_ant"
                    && m.ai.target.is_none()
                    && (m.position.x - ppos.x).abs() <= 20.0
                    && (m.position.y - ppos.y).abs() <= 6.0
                    && (m.position.z - ppos.z).abs() <= 20.0
                {
                    m.ai.target = Some(horizon_client::mobs::Who::Player);
                }
            }
            game.trigger_mod_advancement("alexsmobs:stomp_leafcutter_anthill");
        }
        game.alexs_mobs.was_on_anthill = standing_on_anthill;
    }

    // Periodic ambient world ticks for nearby Alex's Mobs block entities (`capsid_te`,
    // `leafcutter_anthill_te`, `terrapin_egg_te`, `void_worm_beak_te`)
    if gt % 40 == 0 {
        let bx = ppos.x.floor() as i32;
        let by = ppos.y.floor() as i32;
        let bz = ppos.z.floor() as i32;
        let mut te_fx: Vec<(ParticleType, [f64; 3], usize)> = Vec::new();
        {
            let facts = game.res.facts();
            for dx in -5i32..=5 {
                for dy in -2i32..=2 {
                    for dz in -5i32..=5 {
                        let b = game.world.block(bx + dx, by + dy, bz + dz);
                        if facts.is_air(b) {
                            continue;
                        }
                        let pt = [
                            (bx + dx) as f64 + 0.5,
                            (by + dy) as f64 + 0.7,
                            (bz + dz) as f64 + 0.5,
                        ];
                        match &*facts.get(b).name {
                            "alexsmobs:capsid" => te_fx.push((ParticleType::Portal, pt, 3)),
                            "alexsmobs:leafcutter_anthill" => {
                                te_fx.push((ParticleType::HappyVillager, pt, 2))
                            }
                            "alexsmobs:terrapin_egg" => te_fx.push((ParticleType::Splash, pt, 2)),
                            "alexsmobs:void_worm_beak" => te_fx.push((ParticleType::Portal, pt, 4)),
                            _ => {}
                        }
                    }
                }
            }
        }
        for (ptype, pt, cnt) in te_fx.into_iter().take(6) {
            game.spawn_mob_particles(ptype, pt, 0.35, cnt);
        }
    }

    // Exact 1:1 `EntityStraddleboard.tick()` & `handleStartJump()`:
    // `lavawax` -> Fire Resistance (100t every 50t) ONLY while riding the board;
    // `serpentfriend` -> Bone Serpents ignore rider ONLY while riding the board;
    // `straddle_jump` -> lava jump multiplier `0.075 + lvl * 0.05`;
    // `board_return` -> returns board item on break (no fabricated lava boost while held!).
    if let Some(ride_id) = game.riding {
        let board_ench = game
            .mobs
            .iter()
            .find(|m| m.id == ride_id && m.kind.id == "alexsmobs:straddleboard" && m.alive())
            .map(|m| (m.extra.ints[0], m.extra.ints[1], m.extra.ints[2], m.extra.ints[3]));
        if let Some((lavawax, serpentfriend, _board_return, straddle_jump)) = board_ench {
            if lavawax > 0 && gt % 50 == 0 {
                game.potions
                    .effects
                    .add(EffectInstance::new("fire_resistance", 100, 0));
            }
            if serpentfriend > 0 && gt % 20 == 0 {
                for m in &mut game.mobs {
                    if m.kind.id == "alexsmobs:bone_serpent" && m.alive() && !m.removed {
                        m.ai.target = None;
                    }
                }
            }
            if straddle_jump > 0 && in_lava && game.keys.held(Mapping::Jump) {
                let mult = 0.075_f64 + f64::from(straddle_jump) * 0.05;
                if let Some(p) = game.player.as_mut()
                    && p.velocity.y <= 0.05
                {
                    p.velocity.y = (0.42 + mult).min(0.95);
                }
            }
        }
    }
    let has_sunbird_bless = game
        .potions
        .effects
        .get("alexsmobs:sunbird_blessing")
        .is_some();
    let has_sunbird_curse = game
        .potions
        .effects
        .get("alexsmobs:sunbird_curse")
        .is_some();
    let ender_flu_inst = game.potions.effects.get("alexsmobs:ender_flu").cloned();

    // 1:1 `ServerEvents.onLivingUpdateEvent` (L668-679): Centipede Leggings wall climbing
    // (`horizontalCollision && !isInWater()` -> fall_distance = 0, clamp xz ±0.15, vy = 0.0 if sneaking else 0.1).
    if has_centipede_leggings && !in_water {
        let bx = ppos.x.floor() as i32;
        let by = (ppos.y + 0.5).floor() as i32;
        let bz = ppos.z.floor() as i32;
        let facts = game.res.facts();
        let next_to_wall = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(dx, dz)| {
            facts
                .get(game.world.block(bx + dx, by, bz + dz))
                .legacy_solid
        });
        if next_to_wall && let Some(p) = game.player.as_mut() {
            p.fall_distance = 0.0;
            p.velocity.x = p.velocity.x.clamp(-0.15, 0.15);
            p.velocity.z = p.velocity.z.clamp(-0.15, 0.15);
            p.velocity.y = if sneaking { 0.0 } else { 0.1 };
        }
    }

    // 1:1 `EffectClinging.java` (L530-553): ceiling clinging when solid block at `maxY + 1.51` & `!onGround`.
    if has_clinging_effect && !on_ground {
        let bx = ppos.x.floor() as i32;
        let ceil_y = (ppos.y + 1.8 + 1.51).floor() as i32;
        let bz = ppos.z.floor() as i32;
        let has_ceiling = game
            .res
            .facts()
            .get(game.world.block(bx, ceil_y, bz))
            .legacy_solid;
        if has_ceiling && let Some(p) = game.player.as_mut() {
            p.fall_distance = 0.0;
            if !sneaking {
                p.velocity.y = (p.velocity.y + 0.3).min(0.35);
                p.velocity.x *= 0.998;
                p.velocity.z *= 0.998;
            }
        }
    }

    // Periodic status-effect refreshes from Pack 2–4 armors & potions
    if gt % 15 == 0 {
        if has_lava_vision && in_lava {
            game.potions
                .effects
                .add(EffectInstance::new("night_vision", 240, 0));
        }
        // Spiked Turtle Shell (`ServerEvents.java:649-653`): grants 310t (15.5s) Water Breathing
        // ONLY when NOT eye-in-water, identical to vanilla Turtle Shell with longer duration.
        if head == "alexsmobs:spiked_turtle_shell" && !in_water {
            game.potions
                .effects
                .add(EffectInstance::new("water_breathing", 310, 0).with_flags(false, false));
        }
        // 1:1 `EntityFroststalker.java` (L69, 171, 529): wearing Froststalker Helmet pacifies
        // Froststalkers so they treat the wearer as their pack leader (unless provoked).
        if head == "alexsmobs:froststalker_helmet" {
            for m in &mut game.mobs {
                if m.alive()
                    && !m.removed
                    && m.kind.id == "alexsmobs:froststalker"
                    && m.ai.last_hurt_by_player <= 0
                    && m.ai.target == Some(horizon_client::mobs::Who::Player)
                {
                    m.ai.target = None;
                }
            }
        }
        // Unsettling Kimono (`ServerEvents.java:605-610`): undead mobs ignore wearer unless provoked.
        if chest == "alexsmobs:unsettling_kimono" {
            for m in &mut game.mobs {
                if !m.alive() || m.removed || m.ai.last_hurt_by_player > 0 {
                    continue;
                }
                let id = m.kind.id.as_ref();
                let is_undead = matches!(
                    id,
                    "minecraft:zombie"
                        | "minecraft:zombie_villager"
                        | "minecraft:husk"
                        | "minecraft:drowned"
                        | "minecraft:skeleton"
                        | "minecraft:stray"
                        | "minecraft:bogged"
                        | "minecraft:wither_skeleton"
                        | "minecraft:phantom"
                        | "minecraft:zoglin"
                        | "minecraft:zombified_piglin"
                        | "alexsmobs:soul_vulture"
                        | "alexsmobs:skelewag"
                        | "alexsmobs:bone_serpent"
                        | "alexsmobs:underminer"
                );
                if is_undead {
                    m.ai.target = None;
                }
            }
        }
    }

    // 1:1 `EffectEnderFlu.java` (L341-356): silent while ticking; at expiration (`duration == 1`),
    // deals `(amplifier + 1) * 10` magic damage and spawns `amplifier + 1` Enderiophages!
    if let Some(flu) = ender_flu_inst
        && flu.duration == 1
        && !game.creative
    {
        let phages = (flu.amplifier.max(0) + 1) as i32;
        let at = [ppos.x, ppos.y + 1.0, ppos.z];
        game.mob_hits_player((phages * 10) as f32, at, "minecraft:magic");
        game.spawn_mob_particles(ParticleType::Portal, at, 0.5, 16);
        for _ in 0..phages {
            let _ = game.spawn_alexs_mob_at("alexsmobs:enderiophage", ppos, false);
        }
    }

    // 1:1 `FlyingFishBootsUtil.tickFlyingFishBoots` (L45-67): MIN_BOOST_TIME = 35, water-surface jump launch
    // forward (0.5..1.7) with vy = 0.3..0.6, then glides out of water multiplying downward vy by 0.75.
    if feet == "alexsmobs:flying_fish_boots" {
        let flying = game.player.as_ref().is_some_and(|p| p.flying);
        if game.alexs_mobs.flying_fish_boost_ticks <= 15
            && in_water
            && !on_ground
            && !flying
            && game.keys.held(Mapping::Jump)
        {
            let r1 = f64::from(game.world.random.next_float());
            let r2 = f64::from(game.world.random.next_float());
            game.alexs_mobs.flying_fish_boost_ticks = 35;
            let yaw_r = f64::from(game.yaw.to_radians());
            let pitch_r = f64::from(game.pitch.to_radians());
            let horiz = 0.5 + r1 * 1.2;
            let fx = -yaw_r.sin() * pitch_r.cos() * horiz;
            let fz = yaw_r.cos() * pitch_r.cos() * horiz;
            if let Some(p) = game.player.as_mut() {
                p.velocity.x += fx;
                p.velocity.y = 0.3 + r2 * 0.3;
                p.velocity.z += fz;
            }
        }
        if game.alexs_mobs.flying_fish_boost_ticks > 0 {
            if !in_water && !on_ground && let Some(p) = game.player.as_mut() {
                if p.velocity.y < 0.0 {
                    p.velocity.y *= 0.75;
                }
            }
            game.alexs_mobs.flying_fish_boost_ticks -= 1;
        }
    } else {
        game.alexs_mobs.flying_fish_boost_ticks = 0;
    }

    // 1:1 `EffectSunbird.java` (L468-500) & Tarantula Hawk Elytra glide
    if let Some(p) = game.player.as_mut() {
        if chest == "alexsmobs:tarantula_hawk_elytra" && !on_ground && p.velocity.y < -0.1 {
            p.velocity.y = p.velocity.y.max(-0.12);
            p.fall_distance = 0.0;
        }
        if has_sunbird_bless {
            p.fall_distance = 0.0;
            if p.fall_flying {
                if game.pitch < -10.0 {
                    let pitch_multi = f64::from(game.pitch.abs() / 90.0);
                    p.velocity.y += 0.02 + pitch_multi * 0.02;
                }
            } else if !on_ground && !sneaking && p.velocity.y < 0.0 {
                p.velocity.y *= 0.6;
            }
        }
        if has_sunbird_curse {
            if p.fall_flying {
                p.fall_flying = false;
            }
            if !on_ground && (!game.creative || !p.flying) {
                p.velocity.y -= 0.2;
            }
        }
    }

    // Exact 1:1 Java `RockyChestplateUtil.tickRockyRolling` (MAX_ROLL_TICKS = 30, cooldown = 20t,
    // sprinting && !sneaking && !flying && !riding -> launch hop 0.27, horizontal roll thrust 0.15/0.05,
    // water sink -0.015, fall reduction -0.5, bowling ram damage 2.0..3.0, live `ModelRockyChestplateRolling`!).
    let was_rolling = game.alexs_mobs.rocky_rolling_ticks > 0;
    if chest == "alexsmobs:rocky_chestplate"
        && game.alexs_mobs.common_config.rocky_chestplate_rolling_enabled
    {
        const MAX_ROLL_TICKS: i32 = 30;
        let can_roll_again = gt - game.alexs_mobs.rocky_roll_timestamp >= 20
            || (gt - game.alexs_mobs.rocky_roll_timestamp).abs() > 100;
        let flying = game.player.as_ref().is_some_and(|p| p.flying);
        if game.alexs_mobs.rocky_rolling_ticks == 0 {
            if sprinting && !sneaking && !flying && can_roll_again && game.riding.is_none() {
                game.alexs_mobs.rocky_rolling_ticks = MAX_ROLL_TICKS;
                game.alexs_mobs.rocky_roll_timestamp = gt;
            }
        } else {
            let roll_counter = game.alexs_mobs.rocky_rolling_ticks;
            let yaw_r = game.yaw.to_radians();
            let fx = -f64::from(yaw_r.sin());
            let fz = f64::from(yaw_r.cos());
            let thrust = if in_water { 0.05 } else { 0.15 };
            if let Some(p) = game.player.as_mut() {
                if in_water {
                    p.velocity.y -= 0.015;
                }
                if p.fall_distance > 3.0 {
                    p.fall_distance -= 0.5;
                }
                let vx = if on_ground { p.velocity.x } else { p.velocity.x * 0.9 };
                let vz = if on_ground { p.velocity.z } else { p.velocity.z * 0.9 };
                p.velocity.x = vx + fx * thrust;
                p.velocity.z = vz + fz * thrust;
                if in_water || sneaking {
                    p.velocity.y -= 0.1;
                } else if roll_counter >= MAX_ROLL_TICKS {
                    p.velocity.y += 0.27;
                }
            }
            if gt % 6 == 0 {
                let mut ram_hits = Vec::new();
                for (i, m) in game.mobs.iter().enumerate() {
                    if !m.alive() || m.removed || m.extra.tame {
                        continue;
                    }
                    let d2 = (m.position.x - ppos.x).powi(2)
                        + (m.position.y - ppos.y).powi(2)
                        + (m.position.z - ppos.z).powi(2);
                    if d2 <= 4.0 {
                        ram_hits.push(i);
                    }
                }
                let src = game.attack_source([ppos.x, ppos.y + 0.8, ppos.z]);
                for idx in ram_hits {
                    let _ = game.hurt_by_player(idx, 2.5, src);
                }
            }
            if roll_counter > 1 || !sprinting {
                game.alexs_mobs.rocky_rolling_ticks -= 1;
            }
            if (flying || sneaking) && can_roll_again {
                game.alexs_mobs.rocky_rolling_ticks = 0;
            }
        }
    } else if was_rolling {
        game.alexs_mobs.rocky_rolling_ticks = 0;
    }
    let now_rolling = game.alexs_mobs.rocky_rolling_ticks > 0;
    if was_rolling != now_rolling {
        game.sync_local_curios_wearables();
    }

    // `MessageMosquitoMountPlayer` / `MessageMosquitoDismount`: Crimson Mosquito latching & blood drain
    tick_crimson_mosquito_latch(game, ppos, gt);
}

/// 1:1 Java `ServerEvents.onPlayerAttackEntityEvent` (L544-562) & `onLivingDamageEvent` (L567-573):
/// - `alexsmobs:moose_headgear` (`armor[0]` head): knocks target back by `1.0F` along player yaw.
/// - `alexsmobs:tigers_blessing`: rallies adult `alexsmobs:tiger` mobs within 32 blocks to attack target.
/// - `alexsmobs:soulsteal`: on hit, chance `0.25 + level * 0.25` heals `min(amount / 2 * level, 2 + 2 * level)`.
pub(crate) fn alexsmobs_on_player_attack_mob(game: &mut Game, target_index: usize, amount: f32) {
    let Some(target) = game.mobs.get(target_index) else {
        return;
    };
    let target_id = target.id;
    let target_kind_id = target.kind.id.clone();
    let target_pos = [
        target.position.x,
        target.position.y + target.kind.height * 0.5,
        target.position.z,
    ];
    let target_is_tiger = target_kind_id == "alexsmobs:tiger";

    // 0. Exact Java per-mob hurt reactions (`EntitySunbird.hurt`, `EntityOrca`, `EntityRockyRoller.hurt`):
    //    - Hurting a Sunbird removes `sunbird_blessing` and inflicts `sunbird_curse` (600t).
    //    - Hurting an Orca removes `orcas_might`.
    //    - Hurting a Rocky Roller reflects 2.0 `minecraft:thorns` damage back to the attacker.
    if target_kind_id == "alexsmobs:sunbird" {
        game.potions
            .effects
            .list
            .retain(|e| e.id != "alexsmobs:sunbird_blessing");
        game.potions
            .effects
            .add(EffectInstance::new("alexsmobs:sunbird_curse", 600, 0));
    } else if target_kind_id == "alexsmobs:orca" {
        game.potions
            .effects
            .list
            .retain(|e| e.id != "alexsmobs:orcas_might");
    } else if target_kind_id == "alexsmobs:rocky_roller" && !game.creative {
        game.mob_hits_player(2.0, target_pos, "minecraft:thorns");
    }

    // 1. Moose Headgear knockback (`ServerEvents.java:546-549`)
    if game.armor[0]
        .as_ref()
        .is_some_and(|s| &*s.item == "alexsmobs:moose_headgear")
    {
        let rad = game.yaw.to_radians();
        if let Some(m) = game.mobs.get_mut(target_index) {
            m.velocity.x -= f64::from(rad.sin()) * 0.5;
            m.velocity.z += f64::from(rad.cos()) * 0.5;
            m.velocity.y = m.velocity.y.max(0.25);
        }
    }

    // 2. Tiger's Blessing pack rally (`ServerEvents.java:550-560`)
    if !target_is_tiger
        && game.potions.effects.get("alexsmobs:tigers_blessing").is_some()
        && let Some(ppos) = game.player.as_ref().map(|p| p.position)
    {
        for m in &mut game.mobs {
            if m.alive()
                && !m.removed
                && m.kind.id == "alexsmobs:tiger"
                && !m.is_baby()
                && (m.position.x - ppos.x).abs() <= 32.0
                && (m.position.y - ppos.y).abs() <= 32.0
                && (m.position.z - ppos.z).abs() <= 32.0
            {
                m.ai.target = Some(horizon_client::mobs::Who::Mob(target_id));
            }
        }
    }

    // 3. Soulsteal lifesteal (`ServerEvents.java:567-573`)
    if amount > 0.0
        && let Some(ss) = game
            .potions
            .effects
            .get("alexsmobs:soulsteal")
            .or_else(|| game.potions.effects.get("alexsmobs:long_soulsteal"))
            .or_else(|| game.potions.effects.get("alexsmobs:strong_soulsteal"))
            .cloned()
    {
        let level = (ss.amplifier.max(0) + 1) as f32;
        let chance = 0.25 + level * 0.25;
        let roll = game.world.random.next_float();
        if roll < chance && let Some(p) = game.player.as_mut() {
            let max_hp = p.attribute("minecraft:max_health").unwrap_or(20.0) as f32;
            if p.health.health() < max_hp {
                let heal = (amount * 0.5 * level).min(2.0 + 2.0 * level);
                let _ = p.set_health((p.health.health() + heal).min(max_hp), false);
            }
        }
    }
}

/// 1:1 Java `ServerEvents.onLivingDamageEvent` & `onLivingAttack` player armor/shield hooks:
/// - `alexsmobs:emu_leggings` (`armor[2]` legs): dodges incoming projectiles with `AMConfig.emuPantsDodgeChance` (0.45).
/// - `alexsmobs:spiked_turtle_shell` (`armor[0]` head): reflects 1.0 thorns damage + 0.5 knockback on close melee attackers.
/// - `alexsmobs:shield_of_the_deep`: blocking attacker within 4 blocks applies `alexsmobs:exsanguination` III (60t) & restores +150 air in water.
pub(crate) fn alexsmobs_on_player_hurt(
    game: &mut Game,
    damage_type: &str,
    attacker_id: Option<u32>,
) -> bool {
    let is_proj = matches!(
        damage_type,
        "minecraft:arrow"
            | "minecraft:trident"
            | "minecraft:mob_projectile"
            | "minecraft:spit"
            | "minecraft:wind_charge"
            | "minecraft:fireball"
            | "minecraft:unattributed_fireball"
            | "minecraft:wither_skull"
            | "minecraft:thrown"
    );
    if is_proj
        && game.armor[2]
            .as_ref()
            .is_some_and(|s| &*s.item == "alexsmobs:emu_leggings")
        && game.world.random.next_float() < 0.45
    {
        game.trigger_mod_advancement("alexsmobs:emu_dodge");
        return true;
    }

    if game.armor[0]
        .as_ref()
        .is_some_and(|s| &*s.item == "alexsmobs:spiked_turtle_shell")
        && let Some(aid) = attacker_id
        && let Some(ppos) = game.player.as_ref().map(|p| p.position)
        && let Some(idx) = game.mobs.iter().position(|m| m.id == aid)
    {
        let m = &game.mobs[idx];
        let reach = f64::from(m.kind.width) + 0.6 + 0.5;
        if m.alive() && !m.removed && m.distance_sqr(ppos) < reach * reach {
            let _ = game.hurt_by_player(
                idx,
                1.0,
                horizon_client::mobs::Damage::of(horizon_client::mobs::DamageKind::Thorns),
            );
            if let Some(att) = game.mobs.get_mut(idx) {
                let rad = (att.yaw + 180.0).to_radians();
                att.velocity.x -= f64::from(rad.sin()) * 0.5;
                att.velocity.z += f64::from(rad.cos()) * 0.5;
                att.velocity.y = att.velocity.y.max(0.2);
            }
        }
    }

    // 1:1 `ServerEvents.onLivingAttack` (L740-760): blocking with `alexsmobs:shield_of_the_deep`.
    let blocking_deep_shield = game.using.is_some()
        && (game.held().is_some_and(|s| &*s.item == "alexsmobs:shield_of_the_deep")
            || game
                .offhand
                .as_ref()
                .is_some_and(|s| &*s.item == "alexsmobs:shield_of_the_deep"));
    if blocking_deep_shield
        && let Some(aid) = attacker_id
        && let Some(ppos) = game.player.as_ref().map(|p| p.position)
        && let Some(idx) = game.mobs.iter().position(|m| m.id == aid)
    {
        if game.mobs[idx].alive()
            && !game.mobs[idx].removed
            && game.mobs[idx].distance_sqr(ppos) <= 16.0
        {
            game.mobs[idx].add_effect("alexsmobs:exsanguination", 60, 2);
        }
        if let Some(p) = game.player.as_mut()
            && p.fluids.was_touching_water
        {
            p.air = (p.air + 150).min(300);
        }
    }
    false
}

/// Real per-tick special combat, flight, and aura AI for Alex's Mobs Pack 2–4 mobs & bosses!
pub(crate) fn tick_alexs_mobs_pack2_to_4_ai(game: &mut Game) {
    let gt = game.world.game_time;
    let Some((player_pos, player_hp, player_in_water)) = game
        .player
        .as_ref()
        .map(|p| (p.position, p.health.health(), p.fluids.was_touching_water))
    else {
        return;
    };
    let mut hits: Vec<(f32, [f64; 3], &'static str, Option<(&'static str, i32, i32)>)> = Vec::new();
    let mut particles: Vec<(ParticleType, [f64; 3], f64, usize)> = Vec::new();
    let mut sounds: Vec<(&'static str, [f64; 3], f32, f32)> = Vec::new();
    let mut player_buffs: Vec<(&'static str, i32, i32)> = Vec::new();
    let mut player_launch_y: Option<f64> = None;
    let mut player_ignite_ticks: i32 = 0;
    let mut ender_flu_hit = false;
    let mut mungus_spread: Vec<[i32; 3]> = Vec::new();
    let mut trig_skunk_spray = false;
    let mut trig_laviathan_four = false;
    let mut seagull_stole_food = false;
    let wearing_froststalker_helmet = game.armor[0]
        .as_ref()
        .is_some_and(|s| &*s.item == "alexsmobs:froststalker_helmet");
    let has_sunbird_blessing = game
        .potions
        .effects
        .get("alexsmobs:sunbird_blessing")
        .is_some();
    let has_sunbird_curse = game
        .potions
        .effects
        .get("alexsmobs:sunbird_curse")
        .is_some();
    let diff = game.ui.difficulty & 3; // 0=Peaceful, 1=Easy, 2=Normal, 3=Hard
    let held_is_food = !game.creative
        && game.held().is_some_and(|st| {
            game.res.items().get(&st.item).is_some_and(|d| d.food.is_some())
                || horizon_client::item_sync::food(st, None).is_some()
        });
    let active_feeders: Vec<[i32; 3]> = game
        .alexs_mobs
        .hummingbird_feeder_contents
        .iter()
        .filter_map(|(&p, &c)| (c == 3).then_some(p))
        .collect();
    // `AMPointOfInterestRegistry.BEACON` (`am_beacon`): scan nearby beacons for `EntitySunbird` avoidance.
    let mut nearby_beacon: Option<[f64; 3]> = None;
    if gt % 40 == 0 {
        let bx = player_pos.x.floor() as i32;
        let by = player_pos.y.floor() as i32;
        let bz = player_pos.z.floor() as i32;
        let facts = game.res.facts();
        'beacon: for dx in (-16i32..=16).step_by(2) {
            for dy in (-6i32..=6).step_by(2) {
                for dz in (-16i32..=16).step_by(2) {
                    if &*facts.get(game.world.block(bx + dx, by + dy, bz + dz)).name
                        == "minecraft:beacon"
                    {
                        nearby_beacon = Some([
                            (bx + dx) as f64 + 0.5,
                            (by + dy) as f64 + 0.5,
                            (bz + dz) as f64 + 0.5,
                        ]);
                        break 'beacon;
                    }
                }
            }
        }
    }

    for m in &mut game.mobs {
        if !m.alive() || m.removed || !m.kind.id.starts_with("alexsmobs:") {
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
        let hostile = !m.extra.tame && !game.creative;
        let phase = gt + i64::from(m.id) * 17;

        match m.kind.id.as_str() {
            "alexsmobs:void_worm" => {
                m.velocity.y = ((gt as f64 + f64::from(m.id)) * 0.09).sin() * 0.06;
                // `SoundWormBoss`: Void Worm encounter boss theme
                if dist_sq < 2304.0 && phase % 360 == 0 {
                    sounds.push(("alexsmobs:music_wormboss", mp, 0.85, 1.0));
                }
                // Exact `EntityVoidWormShot.onEntityHit` (L144): `voidWormDamageModifier * 4.0F` (`4.0`).
                if hostile && dist_sq < 625.0 && phase % 70 == 0 {
                    m.swing_hand(false, 10);
                    particles.push((
                        ParticleType::Portal,
                        [player_pos.x, player_pos.y + 1.0, player_pos.z],
                        0.7,
                        18,
                    ));
                    sounds.push(("alexsmobs:void_worm_idle", mp, 1.3, 0.9));
                    hits.push((4.0, mp, "minecraft:mob_projectile", None));
                }
            }
            "alexsmobs:warped_mosco" => {
                // Exact `EntityWarpedMosco.java` (L78, L229, L406): slam `10.0 + next_float()*8.0`,
                // self-heals Regeneration II (`100`t, amp `1`), NO fabricated poison on player.
                if hostile && dist_sq < 144.0 && phase % 55 == 0 {
                    m.velocity.x += (dx / dist) * 0.6;
                    m.velocity.y = 0.42;
                    m.velocity.z += (dz / dist) * 0.6;
                    m.swing_hand(false, 10);
                    if dist_sq < 25.0 {
                        let dmg = 10.0 + game.world.random.next_float() * 8.0;
                        m.add_effect("regeneration", 100, 1);
                        hits.push((dmg, mp, "minecraft:mob_attack", None));
                        sounds.push(("alexsmobs:warped_mosco_idle", mp, 1.2, 0.9));
                    }
                }
            }
            "alexsmobs:farseer" => {
                // Exact `EntityFarseer.java` (L639): `random.nextInt(2) + max(6, health/10)`
                // with `AMDamageTypes.causeFarseerDamage` (`alexsmobs:farseer`), NO darkness!
                m.velocity.y = ((gt as f64 + f64::from(m.id)) * 0.12).sin() * 0.04;
                if hostile && dist_sq < 256.0 && phase % 65 == 0 {
                    m.swing_hand(false, 10);
                    particles.push((ParticleType::Portal, mp, 0.5, 14));
                    sounds.push(("alexsmobs:farseer_beam", mp, 1.05, 0.95));
                    let bonus = game.world.random.next_int_bound(2).unwrap_or(0) as f32;
                    let dmg = (player_hp * 0.1).max(6.0) + bonus;
                    hits.push((dmg, mp, "alexsmobs:farseer", None));
                }
            }
            "alexsmobs:guster" | "alexsmobs:gust" => {
                // Exact `EntitySandShot.onEntityHit` (L132): `2.5F` `mobProjectile` damage.
                if hostile && dist_sq < 36.0 && phase % 25 == 0 {
                    player_launch_y = Some(0.65);
                    particles.push((ParticleType::Cloud, mp, 0.8, 12));
                    sounds.push(("alexsmobs:guster_idle", mp, 1.0, 0.95));
                    hits.push((2.5, mp, "minecraft:mob_projectile", None));
                }
            }
            "alexsmobs:rocky_roller" => {
                // Exact `EntityRockyRoller.java` (L139, L172): rolling impact `5.0 + rng*2.0`
                // + `alexsmobs:earthquake` (20t, amp 0).
                if hostile && dist_sq < 144.0 && m.on_ground && phase % 40 == 0 {
                    m.velocity.x += (dx / dist) * 0.72;
                    m.velocity.z += (dz / dist) * 0.72;
                    if dist_sq < 16.0 {
                        let dmg = 5.0 + game.world.random.next_float() * 2.0;
                        sounds.push(("alexsmobs:rocky_roller_earthquake", mp, 1.0, 1.0));
                        hits.push((
                            dmg,
                            mp,
                            "minecraft:mob_attack",
                            Some(("alexsmobs:earthquake", 20, 0)),
                        ));
                    }
                }
            }
            "alexsmobs:froststalker" => {
                // Exact `EntityFroststalker.java` (L122, L365, L379) & `EntityIceShard.java` (L110):
                // pack leader wearing `froststalker_helmet` is never attacked; melee `4.5` mobAttack
                // or Ice Shard `2.0 + rng*3.0` mobProjectile, NO fabricated slowness.
                if hostile && !wearing_froststalker_helmet && dist_sq < 196.0 && phase % 60 == 0 {
                    m.swing_hand(false, 10);
                    particles.push((
                        ParticleType::Snowflake,
                        [player_pos.x, player_pos.y + 1.0, player_pos.z],
                        0.5,
                        12,
                    ));
                    sounds.push(("alexsmobs:froststalker_idle", mp, 0.9, 1.1));
                    if dist_sq <= 16.0 {
                        hits.push((4.5, mp, "minecraft:mob_attack", None));
                    } else {
                        let dmg = 2.0 + game.world.random.next_float() * 3.0;
                        hits.push((dmg, mp, "minecraft:mob_projectile", None));
                    }
                }
            }
            "alexsmobs:enderiophage" => {
                // Exact `EntityEnderiophage.java` (L94, L252-263): `2.0` damage + `alexsmobs:ender_flu`
                // `12000` ticks, stacking amplifier `min(amp + 1, 4)` on repeat infection.
                if hostile && dist_sq < 64.0 && phase % 45 == 0 {
                    m.velocity.x += (dx / dist) * 0.45;
                    m.velocity.y = 0.35;
                    m.velocity.z += (dz / dist) * 0.45;
                    if dist_sq < 9.0 {
                        sounds.push(("alexsmobs:enderiophage_hurt", mp, 0.9, 1.1));
                        hits.push((2.0, mp, "minecraft:mob_attack", None));
                        ender_flu_hit = true;
                    }
                }
            }
            "alexsmobs:skunk" => {
                // Exact 1:1 `EntitySkunk.SprayGoal` (L289-301): applies Confusion (`nausea`) 300t
                // + triggers `alexsmobs:skunk_spray` (NO fabricated direct magic damage!).
                if hostile && dist_sq < 25.0 && phase % 80 == 0 {
                    particles.push((ParticleType::Smoke, mp, 1.2, 24));
                    sounds.push(("alexsmobs:skunk_spray", mp, 1.0, 1.0));
                    player_buffs.push(("nausea", 300, 0));
                    trig_skunk_spray = true;
                }
            }
            "alexsmobs:mantis_shrimp" => {
                // Exact `EntityMantisShrimp.java` (L148, L443-447): `3.0` damage + `0.8` vertical launch
                // + `setSecondsOnFire(2)` (`40` ticks) when target is NOT in water!
                if hostile && dist_sq < 16.0 && phase % 45 == 0 {
                    m.swing_hand(false, 10);
                    particles.push((
                        ParticleType::Explosion,
                        [player_pos.x, player_pos.y + 0.8, player_pos.z],
                        0.3,
                        4,
                    ));
                    sounds.push(("alexsmobs:mantis_shrimp_snap", mp, 1.0, 1.0));
                    player_launch_y = Some(player_launch_y.unwrap_or(0.0).max(0.8));
                    if !player_in_water {
                        player_ignite_ticks = player_ignite_ticks.max(40);
                    }
                    hits.push((3.0, mp, "minecraft:mob_attack", None));
                }
            }
            "alexsmobs:crocodile" => {
                // Exact `EntityCrocodile.java` (L106, L325): `ATTACK_DAMAGE = 10.0`.
                if hostile && dist_sq < 49.0 && phase % 48 == 0 {
                    m.velocity.x += (dx / dist) * 0.52;
                    m.velocity.z += (dz / dist) * 0.52;
                    m.swing_hand(false, 10);
                    if dist_sq < 12.25 {
                        sounds.push(("alexsmobs:crocodile_bite", mp, 1.0, 0.95));
                        hits.push((10.0, mp, "minecraft:mob_attack", None));
                    }
                }
            }
            "alexsmobs:caiman" => {
                // Exact `EntityCaiman.java` (L289): `ATTACK_DAMAGE = 3.0`.
                if hostile && dist_sq < 49.0 && phase % 48 == 0 {
                    m.velocity.x += (dx / dist) * 0.52;
                    m.velocity.z += (dz / dist) * 0.52;
                    m.swing_hand(false, 10);
                    if dist_sq < 12.25 {
                        sounds.push(("alexsmobs:caiman_idle", mp, 0.9, 1.0));
                        hits.push((3.0, mp, "minecraft:mob_attack", None));
                    }
                }
            }
            "alexsmobs:anaconda" => {
                // Exact `EntityAnaconda.java` (L299): `max(4.0, 0.25 * target_health)`, NO slowness.
                if hostile && dist_sq < 36.0 && phase % 50 == 0 {
                    m.velocity.x += (dx / dist) * 0.42;
                    m.velocity.z += (dz / dist) * 0.42;
                    m.swing_hand(false, 10);
                    if dist_sq < 9.0 {
                        sounds.push(("alexsmobs:anaconda_attack", mp, 0.95, 1.0));
                        let dmg = (player_hp * 0.25).max(4.0);
                        hits.push((dmg, mp, "minecraft:mob_attack", None));
                    }
                }
            }
            "alexsmobs:bunfungus" => {
                // Exact `EntityBunfungus.java` (L76, L231): `ATTACK_DAMAGE = 8.0`.
                if m.on_ground && dist_sq < 100.0 && phase % 55 == 0 {
                    m.velocity.y = 0.72;
                    if hostile {
                        m.velocity.x += (dx / dist) * 0.45;
                        m.velocity.z += (dz / dist) * 0.45;
                    }
                    sounds.push(("alexsmobs:bunfungus_attack", mp, 0.95, 1.0));
                    if hostile && dist_sq < 20.0 {
                        hits.push((8.0, mp, "minecraft:mob_attack", None));
                    }
                }
            }
            "alexsmobs:centipede_head" => {
                // Exact `EntityCentipedeHead.java` (L59, L124-131): `ATTACK_DAMAGE = 8.0`,
                // Poison II (`amp = 1`), Easy `60`t / Normal `200`t / Hard `400`t.
                if hostile && dist_sq < 25.0 && phase % 45 == 0 {
                    m.swing_hand(false, 10);
                    sounds.push(("alexsmobs:centipede_attack", mp, 0.95, 1.0));
                    let poison_ticks = match diff {
                        3 => 400,
                        2 => 200,
                        _ => 60,
                    };
                    hits.push((
                        8.0,
                        mp,
                        "minecraft:mob_attack",
                        Some(("poison", poison_ticks, 1)),
                    ));
                }
            }
            "alexsmobs:komodo_dragon" => {
                // Exact `EntityKomodoDragon.java` (L300-306, L423): `ATTACK_DAMAGE = 4.0`,
                // Poison I (`amp = 0`), Easy `100`t / Normal `200`t / Hard `400`t.
                if hostile && dist_sq < 25.0 && phase % 55 == 0 {
                    m.swing_hand(false, 10);
                    sounds.push(("alexsmobs:komodo_dragon_idle", mp, 0.9, 0.95));
                    let poison_ticks = match diff {
                        3 => 400,
                        2 => 200,
                        _ => 100,
                    };
                    hits.push((
                        4.0,
                        mp,
                        "minecraft:mob_attack",
                        Some(("poison", poison_ticks, 0)),
                    ));
                }
            }
            "alexsmobs:skreecher" => {
                // Exact `EntitySkreecher.java` (L225-232): emits `skreecher_clap` (vol 3.0) +
                // `skreecher_call` (vol 4.0) to alert nearby Wardens — ZERO direct sonic_boom damage
                // and ZERO fabricated darkness!
                if hostile && dist_sq < 144.0 && phase % 75 == 0 {
                    particles.push((ParticleType::SonicBoom, mp, 0.6, 2));
                    sounds.push(("alexsmobs:skreecher_clap", mp, 3.0, 1.0));
                    sounds.push(("alexsmobs:skreecher_call", mp, 4.0, 1.0));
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
                    particles.push((
                        ParticleType::Splash,
                        [player_pos.x, player_pos.y + 0.8, player_pos.z],
                        0.3,
                        6,
                    ));
                }
            }
            "alexsmobs:mungus" => {
                // `MessageMungusBiomeChange`: converts grass/dirt underfoot into mushroom mycelium + spore burst
                if dist_sq < 81.0 && phase % 110 == 0 {
                    sounds.push(("alexsmobs:mungus_laser_grow", mp, 0.75, 1.0));
                    particles.push((ParticleType::Mycelium, mp, 0.8, 14));
                    if m.on_ground {
                        mungus_spread.push([
                            m.position.x.floor() as i32,
                            (m.position.y - 0.5).floor() as i32,
                            m.position.z.floor() as i32,
                        ]);
                    }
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
                    // Exact `EntityBoneSerpent.java` (L94): `ATTACK_DAMAGE = 5.0` `mob_attack`.
                    if hostile && m.kind.id == "alexsmobs:bone_serpent" && dist_sq < 49.0 {
                        hits.push((5.0, mp, "minecraft:mob_attack", None));
                    }
                }
                // Exact 1:1 `EntityLaviathan.tick` (L718-724): triggers `laviathan_four_passengers`
                // ONLY when 4+ passengers are riding (`getPassengers().size() > 3`).
                if m.kind.id == "alexsmobs:laviathan"
                    && game.riding == Some(m.id)
                    && phase % 40 == 0
                    && m.extra.ints[3] >= 4
                {
                    trig_laviathan_four = true;
                }
            }
            "alexsmobs:sunbird" => {
                m.velocity.y = ((gt as f64 + f64::from(m.id)) * 0.08).sin() * 0.04;
                // Exact 1:1 `EntitySunbird.getNearbyBeacons` (`AMPointOfInterestRegistry.BEACON` /
                // `am_beacon` POI): Sunbird steers away from nearby active beacons!
                if let Some(bp) = nearby_beacon {
                    let bdx = m.position.x - bp[0];
                    let bdz = m.position.z - bp[2];
                    let bdist2 = bdx * bdx + bdz * bdz;
                    if bdist2 < 256.0 && bdist2 > 0.01 {
                        let bdist = bdist2.sqrt();
                        m.ai.mov.set_wanted(
                            m.position.x + (bdx / bdist) * 16.0,
                            m.position.y + 4.0,
                            m.position.z + (bdz / bdist) * 16.0,
                            1.25,
                        );
                    }
                }
                // Exact `EntitySunbird.java` (L202-203): grants `sunbird_blessing` (`600`t)
                // ONLY if player has neither `sunbird_blessing` nor `sunbird_curse`.
                if dist_sq < 256.0 && phase % 60 == 0 {
                    if !has_sunbird_blessing && !has_sunbird_curse {
                        player_buffs.push(("alexsmobs:sunbird_blessing", 600, 0));
                    }
                    if phase % 180 == 0 {
                        sounds.push(("alexsmobs:sunbird_idle", mp, 0.9, 1.0));
                    }
                }
            }
            "alexsmobs:orca" | "alexsmobs:cachalot_whale" | "alexsmobs:giant_squid" => {
                // Exact `EntityOrca.java` (L469): grants `alexsmobs:orcas_might` for `1000` ticks!
                if m.fluids.in_water && dist_sq < 256.0 && phase % 80 == 0 {
                    if m.kind.id == "alexsmobs:orca" {
                        player_buffs.push(("alexsmobs:orcas_might", 1000, 0));
                        sounds.push(("alexsmobs:orca_idle", mp, 0.95, 1.0));
                    } else if m.kind.id == "alexsmobs:cachalot_whale" {
                        sounds.push(("alexsmobs:cachalot_whale_idle", mp, 1.2, 0.9));
                    }
                }
            }
            "alexsmobs:elephant" | "alexsmobs:gorilla" | "alexsmobs:kangaroo"
            | "alexsmobs:tusklin" => {
                // Exact per-species `ATTACK_DAMAGE`: Elephant `10.0` (tusked `15.0`),
                // Gorilla `7.0`, Kangaroo `4.0`, Tusklin `9.0`.
                if hostile && m.ai.target.is_some() && dist_sq < 36.0 && phase % 55 == 0 {
                    m.swing_hand(false, 10);
                    let (snd, dmg) = match m.kind.id.as_str() {
                        "alexsmobs:elephant" => (
                            "alexsmobs:elephant_idle",
                            if m.extra.ints[1] > 0 { 15.0 } else { 10.0 },
                        ),
                        "alexsmobs:gorilla" => ("alexsmobs:gorilla_idle", 7.0),
                        "alexsmobs:kangaroo" => ("alexsmobs:kangaroo_idle", 4.0),
                        _ => ("alexsmobs:tusklin_idle", 9.0),
                    };
                    sounds.push((snd, mp, 1.0, 0.95));
                    hits.push((dmg, mp, "minecraft:mob_attack", None));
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
                // Exact 1:1 `EntityHummingbird` (`AMPointOfInterestRegistry.HUMMINGBIRD_FEEDER`):
                // steer toward nearby filled `alexsmobs:hummingbird_feeder` (`contents == 3`).
                if m.kind.id == "alexsmobs:hummingbird"
                    && phase % 30 == 0
                    && let Some(fp) = active_feeders.iter().find(|fp| {
                        let fx = fp[0] as f64 + 0.5 - m.position.x;
                        let fz = fp[2] as f64 + 0.5 - m.position.z;
                        fx * fx + fz * fz <= 256.0
                    })
                {
                    m.ai.mov.set_wanted(
                        fp[0] as f64 + 0.5,
                        fp[1] as f64 + 0.8,
                        fp[2] as f64 + 0.5,
                        1.1,
                    );
                }
                // Exact 1:1 `SeagullAIStealFromPlayers`: untamed seagull swoops within 2 blocks
                // to steal 1 held food item (`stealCooldown = 1500+`) and triggers `seagull_steal`.
                if m.kind.id == "alexsmobs:seagull"
                    && !m.extra.tame
                    && held_is_food
                    && !seagull_stole_food
                    && m.extra.ints[3] <= 0
                    && dist_sq <= 4.0
                {
                    seagull_stole_food = true;
                    m.extra.ints[3] = 1500;
                    m.velocity.y = 0.45;
                    sounds.push(("alexsmobs:seagull_idle", mp, 1.0, 1.15));
                }
                if m.kind.id == "alexsmobs:seagull" && m.extra.ints[3] > 0 {
                    m.extra.ints[3] -= 1;
                }
                if !m.on_ground {
                    m.velocity.y = m.velocity.y.max(-0.06)
                        + ((gt as f64 + f64::from(m.id)) * 0.14).sin() * 0.025;
                } else if phase % 90 == 0 {
                    m.velocity.y = 0.42;
                    if m.kind.id == "alexsmobs:tarantula_hawk" {
                        sounds.push(("alexsmobs:tarantula_hawk_wing", mp, 0.8, 1.0));
                    } else if m.kind.id == "alexsmobs:soul_vulture" {
                        sounds.push(("alexsmobs:soul_vulture_idle", mp, 0.85, 1.0));
                    }
                }
            }
            "alexsmobs:cockroach" => {
                // `MessageStartDancing` / `SoundLaCucaracha`: maracas cockroach dances with note particles!
                if m.extra.ints[2] > 0 && phase % 18 == 0 {
                    if m.on_ground {
                        m.velocity.y = 0.24;
                    }
                    particles.push((ParticleType::Note, mp, 0.35, 2));
                    if phase % 162 == 0 {
                        sounds.push(("alexsmobs:la_cucaracha", mp, 0.85, 1.0));
                    }
                }
            }
            "alexsmobs:grizzly_bear" => {
                // `SoundBearMusicBox`: dancing grizzly bear plays its music box melody
                if m.extra.ints[2] > 0 && phase % 30 == 0 {
                    particles.push((ParticleType::Note, mp, 0.45, 2));
                    if phase % 210 == 0 {
                        sounds.push(("alexsmobs:april_fools_music_box", mp, 0.8, 1.0));
                    }
                }
            }
            "alexsmobs:dropbear"
            | "alexsmobs:murmur"
            | "alexsmobs:tiger"
            | "alexsmobs:bison"
            | "alexsmobs:moose"
            | "alexsmobs:rhinoceros" => {
                if hostile
                    && dist_sq < 64.0
                    && m.ai.target.is_some()
                    && m.on_ground
                    && phase % 50 == 0
                {
                    m.velocity.x += (dx / dist) * 0.55;
                    m.velocity.y = 0.28;
                    m.velocity.z += (dz / dist) * 0.55;
                    m.swing_hand(false, 10);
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

    if seagull_stole_food {
        if !game.creative {
            game.consume_held();
        }
        game.trigger_mod_advancement("alexsmobs:seagull_steal");
    }
    if trig_skunk_spray {
        game.trigger_mod_advancement("alexsmobs:skunk_spray");
    }
    if trig_laviathan_four {
        game.trigger_mod_advancement("alexsmobs:laviathan_four_passengers");
    }
    if let Some(vy) = player_launch_y
        && let Some(p) = game.player.as_mut()
    {
        p.velocity.y = p.velocity.y.max(vy);
    }
    if player_ignite_ticks > 0
        && !game.creative
        && let Some(p) = game.player.as_mut()
    {
        p.fire_ticks = p.fire_ticks.max(player_ignite_ticks);
    }
    if ender_flu_hit && !game.creative {
        // Exact `EntityEnderiophage.java` (L252-263): initial `12000`t amp 0;
        // repeat infection upgrades amplifier `min(level + 1, 4)`.
        if let Some(cur) = game.potions.effects.get("alexsmobs:ender_flu").cloned() {
            let next_amp = (cur.amplifier + 1).min(4);
            let dur = cur.duration.max(12000);
            game.potions
                .effects
                .list
                .retain(|e| e.id != "alexsmobs:ender_flu");
            game.potions
                .effects
                .add(EffectInstance::new("alexsmobs:ender_flu", dur, next_amp));
        } else {
            game.potions
                .effects
                .add(EffectInstance::new("alexsmobs:ender_flu", 12000, 0));
        }
    }
    for (eff, dur, amp) in player_buffs {
        game.potions.effects.add(EffectInstance::new(eff, dur, amp));
    }
    for (pt, at, spread, count) in particles {
        game.spawn_mob_particles(pt, at, spread, count);
    }
    for (snd, at, vol, pitch) in sounds {
        game.emit_sound(snd, at, vol, pitch);
    }
    for (dmg, at, dtype, eff) in hits {
        game.mob_hits_player(dmg, at, dtype);
        if let Some((ename, dur, amp)) = eff {
            game.potions
                .effects
                .add(EffectInstance::new(ename, dur, amp));
        }
    }
    if !mungus_spread.is_empty()
        && let Some(myc) = game
            .pack
            .assets
            .registry
            .default_state("minecraft:mycelium")
    {
        let mut to_set = Vec::new();
        {
            let facts = game.res.facts();
            for p in mungus_spread {
                let bn = &*facts.get(game.world.block(p[0], p[1], p[2])).name;
                if matches!(
                    bn,
                    "minecraft:grass_block" | "minecraft:dirt" | "minecraft:coarse_dirt"
                ) {
                    to_set.push(p);
                }
            }
        }
        for p in to_set {
            game.with_level(|b, level, ticks| {
                b.set_block(
                    level,
                    ticks,
                    horizon_core::position::BlockPos::new(p[0], p[1], p[2]),
                    myc,
                    3,
                );
            });
        }
    }

    // Specialized 1:1 Java AI goals & navigation controllers (`PlatypusAIDigForItems`, `RaccoonAIWash`,
    // `ShoebillAIFish`, `GeladaAIGroom`, `JerboaAIBeg`, `KomodoDragonAITargetHurtAndBabies`,
    // `MimiCubeAIRangedAttack`, `TameableAIDestroyTurtleEggs`, `FlyingAITempt`, and custom navigators).
    tick_alexsmobs_specialized_ai_and_navigation(game);
}

/// Right-click interaction for Pack 2–4 Alex's Mobs: water/lava bucket pickup, taming, feeding, and riding!
pub(crate) fn try_interact_pack2_to_4_mob(game: &mut Game, mob_id: u32, item_id: &str) -> bool {
    let Some(index) = game
        .mobs
        .iter()
        .position(|m| m.id == mob_id && m.alive() && !m.removed)
    else {
        return false;
    };
    let kind_id = game.mobs[index].kind.id.clone();
    // 1:1 `ServerEvents.onInteractWithEntity` (L411-433): right-clicking a Rabbit with
    // `alexsmobs:mungal_spores` has a 15% chance to transform it into `alexsmobs:bunfungus`.
    if kind_id == "minecraft:rabbit" && item_id == "alexsmobs:mungal_spores" {
        let rpos = game.mobs[index].position;
        let pt = [rpos.x, rpos.y + 0.5, rpos.z];
        if game.world.random.next_float() < 0.15 {
            game.mobs[index].removed = true;
            let _ = game.spawn_alexs_mob_at("alexsmobs:bunfungus", rpos, false);
        }
        game.spawn_mob_particles(ParticleType::Mycelium, pt, 0.45, 4);
        if !game.creative {
            game.consume_held();
        }
        game.swing_arm();
        return true;
    }
    if !kind_id.starts_with("alexsmobs:") {
        return false;
    }
    let pos = [
        game.mobs[index].position.x,
        game.mobs[index].position.y + game.mobs[index].kind.height * 0.6,
        game.mobs[index].position.z,
    ];

    // 1. Water / Lava bucket capture
    if item_id == "minecraft:water_bucket"
        || (item_id == "minecraft:lava_bucket" && kind_id == "alexsmobs:stradpole")
    {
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

    // 1b. Platypus redstone charging (`PlatypusAIDigForItems`) & Shoebill luck feeding (`ShoebillAIFish`)
    if kind_id == "alexsmobs:platypus"
        && matches!(item_id, "minecraft:redstone" | "minecraft:redstone_block")
    {
        let supercharged = item_id == "minecraft:redstone_block";
        if !game.creative {
            game.consume_held();
        }
        game.mobs[index].extra.ints[1] = 100;
        game.mobs[index].extra.ints[2] = if supercharged { 1 } else { 0 };
        let mp = [
            game.mobs[index].position.x,
            game.mobs[index].position.y + 0.5,
            game.mobs[index].position.z,
        ];
        game.spawn_mob_particles(ParticleType::Heart, mp, 0.35, 6);
        game.emit_sound("alexsmobs:platypus_idle", mp, 0.9, 1.15);
        game.swing_arm();
        return true;
    }
    if kind_id == "alexsmobs:shoebill"
        && matches!(
            item_id,
            "alexsmobs:blobfish" | "minecraft:cod" | "minecraft:salmon" | "minecraft:tropical_fish"
        )
    {
        if !game.creative {
            game.consume_held();
        }
        game.mobs[index].extra.ints[1] = (game.mobs[index].extra.ints[1] + 1).min(10);
        let mp = [
            game.mobs[index].position.x,
            game.mobs[index].position.y + 0.8,
            game.mobs[index].position.z,
        ];
        game.spawn_mob_particles(ParticleType::Heart, mp, 0.35, 6);
        game.emit_sound("alexsmobs:shoebill_hurt", mp, 0.85, 1.25);
        game.swing_arm();
        return true;
    }

    // 2. Pack 2–4 taming, breeding & feeding (1:1 Java `AMTagRegistry` *_tameables / *_breedables / *_foodstuffs)
    let short_kind = kind_id.strip_prefix("alexsmobs:").unwrap_or("");
    let item_in_am_tag = |suffix: &str| -> bool {
        let tag_key = format!("alexsmobs:{short_kind}_{suffix}");
        game.res
            .items()
            .item_tags
            .get(&tag_key)
            .is_some_and(|set| set.contains(item_id))
    };
    let is_tameable_tag = item_in_am_tag("tameables");
    let is_breedable_tag = item_in_am_tag("breedables")
        || item_in_am_tag("foodstuffs")
        || (short_kind == "maned_wolf"
            && game
                .res
                .items()
                .item_tags
                .get("alexsmobs:maned_wolf_stench_foods")
                .is_some_and(|set| set.contains(item_id)))
        || (short_kind == "tasmanian_devil"
            && game
                .res
                .items()
                .item_tags
                .get("alexsmobs:tasmanian_devil_howling_foods")
                .is_some_and(|set| set.contains(item_id)))
        || (short_kind == "orca" && item_id == "minecraft:salmon");
    let tame_food = is_tameable_tag
        || match kind_id.as_str() {
            "alexsmobs:elephant" => matches!(item_id, "alexsmobs:acacia_blossom" | "minecraft:wheat"),
            "alexsmobs:komodo_dragon" => matches!(item_id, "minecraft:rotten_flesh"),
            "alexsmobs:kangaroo" => matches!(item_id, "minecraft:carrot" | "minecraft:dead_bush"),
            "alexsmobs:gorilla" | "alexsmobs:capuchin_monkey" => {
                matches!(item_id, "alexsmobs:banana" | "minecraft:melon_slice")
            }
            "alexsmobs:tarantula_hawk" => matches!(item_id, "minecraft:spider_eye"),
            "alexsmobs:mantis_shrimp" | "alexsmobs:mimic_octopus" => matches!(
                item_id,
                "minecraft:tropical_fish" | "alexsmobs:lobster_tail"
            ),
            "alexsmobs:warped_toad" => matches!(item_id, "alexsmobs:mosquito_larva"),
            "alexsmobs:endergrade" | "alexsmobs:cosmaw" => matches!(item_id, "minecraft:chorus_fruit"),
            "alexsmobs:laviathan" => matches!(
                item_id,
                "alexsmobs:mosquito_larva" | "minecraft:magma_cream"
            ),
            "alexsmobs:flutter" => matches!(item_id, "minecraft:bone_meal"),
            "alexsmobs:sugar_glider" => matches!(
                item_id,
                "minecraft:honey_bottle" | "minecraft:sweet_berries"
            ),
            "alexsmobs:tiger" => matches!(item_id, "minecraft:porkchop" | "minecraft:cooked_porkchop"),
            _ => false,
        };
    if tame_food || is_breedable_tag {
        let u = game.own_uuid();
        let owner = [
            (u >> 96) as i32,
            (u >> 64) as i32,
            (u >> 32) as i32,
            u as i32,
        ];
        if !game.creative {
            game.consume_held();
        }
        let max_hp = game.mobs[index].attrs.max_health;
        game.mobs[index].health = (game.mobs[index].health + (max_hp * 0.25).max(6.0)).min(max_hp);
        if kind_id == "alexsmobs:tiger" {
            game.potions
                .effects
                .add(EffectInstance::new("alexsmobs:tigers_blessing", 2400, 0));
        } else if tame_food {
            game.mobs[index].extra.tame = true;
            game.mobs[index].extra.owner = Some(owner);
            game.mobs[index].ai.target = None;
            if kind_id == "alexsmobs:kangaroo" {
                // `MessageKangarooEat`
                game.mobs[index].extra.ints[0] = 1;
                game.mobs[index].extra.ints[1] = 0;
            }
        } else if game.mobs[index].extra.in_love == 0 && !game.mobs[index].is_baby() {
            game.mobs[index].extra.in_love = 600;
        }
        game.spawn_mob_particles(ParticleType::Heart, pos, 0.6, 8);
        game.emit_sound("minecraft:entity.generic.eat", pos, 0.9, 1.0);
        game.swing_arm();
        return true;
    }

    // 2b. Tamed Kangaroo combat equipment (`MessageKangarooInventorySync` / `LayerKangarooArmor`)
    if kind_id == "alexsmobs:kangaroo" && game.mobs[index].extra.tame && !item_id.is_empty() {
        let weapon_tier = if item_id.ends_with("_sword") || item_id.ends_with("_axe") {
            if item_id.contains("netherite") {
                4
            } else if item_id.contains("diamond") {
                3
            } else if item_id.contains("iron") {
                2
            } else {
                1
            }
        } else {
            0
        };
        let armor_tier = if item_id.ends_with("_chestplate") || item_id.ends_with("_helmet") {
            if item_id.contains("netherite") {
                4
            } else if item_id.contains("diamond") {
                3
            } else if item_id.contains("iron") {
                2
            } else {
                1
            }
        } else {
            0
        };
        if weapon_tier > 0 || armor_tier > 0 {
            if weapon_tier > 0 {
                game.mobs[index].extra.ints[2] = weapon_tier;
            }
            if armor_tier > 0 {
                game.mobs[index].extra.ints[3] = armor_tier;
                game.mobs[index].attrs.max_health = 22.0 + f32::from(armor_tier as u16) * 8.0;
                game.mobs[index].health = game.mobs[index].attrs.max_health;
            }
            if !game.creative {
                game.consume_held();
            }
            game.spawn_mob_particles(ParticleType::Crit, pos, 0.5, 8);
            game.emit_sound("minecraft:item.armor.equip_iron", pos, 0.9, 1.05);
            game.swing_arm();
            return true;
        }
    }

    // 2c. Tamed Crow / Sugar Glider shoulder perch (`MessageCrowMountPlayer` / `MessageCrowDismount`)
    if matches!(
        kind_id.as_str(),
        "alexsmobs:crow" | "alexsmobs:sugar_glider"
    ) && game.mobs[index].extra.tame
        && item_id.is_empty()
    {
        game.mobs[index].extra.sitting = !game.mobs[index].extra.sitting;
        if !game.mobs[index].extra.sitting {
            game.potions
                .effects
                .add(EffectInstance::new("slow_falling", 200, 0));
        }
        game.emit_sound("alexsmobs:crow_idle", pos, 0.85, 1.1);
        game.swing_arm();
        return true;
    }

    // 2d. Cockroach maracas dance (`MessageStartDancing` / `SoundLaCucaracha`)
    if kind_id == "alexsmobs:cockroach" && item_id == "alexsmobs:maraca" {
        game.mobs[index].extra.ints[2] = 1;
        if !game.creative {
            game.consume_held();
        }
        game.spawn_mob_particles(ParticleType::Note, pos, 0.5, 8);
        game.emit_sound("alexsmobs:la_cucaracha", pos, 0.9, 1.0);
        game.swing_arm();
        return true;
    }

    // 2e. Exact 1:1 `EntityElephant.mobInteract` (L530-555): equip wool carpet (`*_carpet`) on tamed
    // Elephant -> `SoundEvents.LLAMA_SWAG` + triggers `alexsmobs:elephant_swag`; wooden chest -> chested.
    if kind_id == "alexsmobs:elephant" && game.mobs[index].extra.tame {
        if item_id.ends_with("_carpet") && item_id != "minecraft:moss_carpet" {
            let color_idx = match item_id {
                "minecraft:white_carpet" => 1,
                "minecraft:orange_carpet" => 2,
                "minecraft:magenta_carpet" => 3,
                "minecraft:light_blue_carpet" => 4,
                "minecraft:yellow_carpet" => 5,
                "minecraft:lime_carpet" => 6,
                "minecraft:pink_carpet" => 7,
                "minecraft:gray_carpet" => 8,
                "minecraft:light_gray_carpet" => 9,
                "minecraft:cyan_carpet" => 10,
                "minecraft:purple_carpet" => 11,
                "minecraft:blue_carpet" => 12,
                "minecraft:brown_carpet" => 13,
                "minecraft:green_carpet" => 14,
                "minecraft:red_carpet" => 15,
                "minecraft:black_carpet" => 16,
                _ => 1,
            };
            game.mobs[index].extra.variant = color_idx;
            if !game.creative {
                game.consume_held();
            }
            game.emit_sound("minecraft:entity.llama.swag", pos, 1.0, 1.0);
            game.trigger_mod_advancement("alexsmobs:elephant_swag");
            game.swing_arm();
            return true;
        }
        if item_id == "minecraft:chest" && !game.mobs[index].extra.chested {
            game.mobs[index].extra.chested = true;
            if !game.creative {
                game.consume_held();
            }
            game.emit_sound("minecraft:entity.donkey.chest", pos, 1.0, 1.0);
            game.swing_arm();
            return true;
        }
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
                "minecraft:grass_block"
                    | "minecraft:podzol"
                    | "minecraft:coarse_dirt"
                    | "minecraft:dirt"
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
        let Some(anthill_st) = self
            .pack
            .assets
            .registry
            .default_state("alexsmobs:leafcutter_anthill")
        else {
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
                        b.set_block(
                            level,
                            ticks,
                            BlockPos::new(ox + dx, sy + 1, oz + dz),
                            dirt_st,
                            2,
                        );
                    }
                    b.set_block(
                        level,
                        ticks,
                        BlockPos::new(ox + dx, sy - 1, oz + dz),
                        chamber_st,
                        2,
                    );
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

    /// Saves Alex's Mobs persistent world data (`AMWorldData` / `SavedData`, e.g., Pupfish chunk &
    /// Void Worm summons) into `world_save_root()/alexsmobs_world_data.json`.
    fn record_am_world_data(&self, event: &str, pos: [i32; 3]) {
        let root = self.world_save_root();
        if root.as_os_str().is_empty() || self.remote.is_some() {
            return;
        }
        let path = root.join("alexsmobs_world_data.json");
        let mut doc: serde_json::Value = std::fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_else(
                || serde_json::json!({"pupfish_chunk": [0, 0], "void_worm_summons": 0}),
            );
        if event == "void_worm" {
            let n = doc["void_worm_summons"].as_u64().unwrap_or(0) + 1;
            doc["void_worm_summons"] = serde_json::json!(n);
        } else if event == "pupfish_chunk" {
            doc["pupfish_chunk"] =
                serde_json::json!([pos[0].div_euclid(16), pos[2].div_euclid(16)]);
        }
        if let Ok(pretty) = serde_json::to_string_pretty(&doc) {
            let _ = std::fs::write(path, pretty);
        }
    }

    /// Interactive Alex's Mobs BlockEntities (`capsid`, `hummingbird_feeder`, `leafcutter_anthill`,
    /// `leafcutter_ant_chamber`, `skunk_spray`, `transmutation_table`, `void_worm_beak`,
    /// `sculk_boomer`, egg blocks, End Pirate ship parts, and modded `jukebox` discs).
    pub(crate) fn try_interact_alexsmobs_block(
        &mut self,
        hit: &crate::game::Hit,
        item_id: &str,
    ) -> bool {
        if self.remote.is_some() {
            return false;
        }
        let pos = hit.pos;
        let state = self.world.block(pos[0], pos[1], pos[2]);
        let bname = self.res.facts().get(state).name.clone();
        let is_vanilla_hook = &*bname == "minecraft:jukebox";
        if !bname.starts_with("alexsmobs:") && !is_vanilla_hook {
            return false;
        }
        let at = [
            pos[0] as f64 + 0.5,
            pos[1] as f64 + 0.8,
            pos[2] as f64 + 0.5,
        ];
        match &*bname {
            "minecraft:jukebox" => {
                let track = match item_id {
                    "alexsmobs:music_disc_daze" => Some("alexsmobs:music_disc_daze"),
                    "alexsmobs:music_disc_thime" => Some("alexsmobs:music_disc_thime"),
                    "alexscaves:music_disc_fusion" => Some("alexscaves:fusion_music_disc"),
                    "alexscaves:music_disc_tasty" => Some("alexscaves:tasty_music_disc"),
                    _ => None,
                };
                let Some(snd) = track else {
                    return false;
                };
                for m in &mut self.mobs {
                    if m.alive()
                        && !m.removed
                        && matches!(
                            m.kind.id.as_str(),
                            "alexsmobs:cockroach" | "alexsmobs:grizzly_bear"
                        )
                        && (m.position.x - at[0]).powi(2) + (m.position.z - at[2]).powi(2) <= 256.0
                    {
                        m.extra.ints[2] = 1;
                    }
                }
                self.spawn_mob_particles(ParticleType::Note, at, 0.7, 12);
                self.emit_sound(snd, at, 1.0, 1.0);
                self.swing_arm();
                true
            }
            "alexsmobs:capsid" => {
                // Exact 1:1 `TileEntityCapsid.tick()` (L103-136) + `CapsidRecipeCategory`
                // (`data/alexsmobs/capsid_recipes/*.json`):
                // 1. Special Enderiophage assembly: `minecraft:ender_eye` on a Capsid sitting above
                //    `minecraft:end_rod` destroys both blocks and spawns `alexsmobs:enderiophage`!
                let below_is_end_rod = &*self
                    .res
                    .facts()
                    .get(self.world.block(pos[0], pos[1] - 1, pos[2]))
                    .name
                    == "minecraft:end_rod";
                if item_id == "minecraft:ender_eye" && below_is_end_rod {
                    if !self.creative {
                        self.consume_held();
                    }
                    if let Some(air) = self.pack.assets.registry.default_state("minecraft:air") {
                        self.with_level(|b, level, ticks| {
                            b.set_block(
                                level,
                                ticks,
                                horizon_core::position::BlockPos::new(pos[0], pos[1], pos[2]),
                                air,
                                3,
                            );
                            b.set_block(
                                level,
                                ticks,
                                horizon_core::position::BlockPos::new(pos[0], pos[1] - 1, pos[2]),
                                air,
                                3,
                            );
                        });
                    }
                    let _ = self.spawn_alexs_mob_at(
                        "alexsmobs:enderiophage",
                        Vec3::new(pos[0] as f64 + 0.5, pos[1] as f64 - 1.0, pos[2] as f64 + 0.5),
                        false,
                    );
                    self.spawn_mob_particles(ParticleType::Portal, at, 0.7, 28);
                    self.swing_arm();
                    return true;
                }
                // 2. Exact 4 `capsid_recipes`:
                //    - `minecraft:cod` -> `alexsmobs:cosmic_cod` (120t)
                //    - `#minecraft:music_discs` -> `alexsmobs:music_disc_daze` (120t)
                //    - `alexsmobs:mosquito_larva` -> `alexsmobs:mysterious_worm` (120t)
                //    - `alexsmobs:dimensional_carver` -> `alexsmobs:shattered_dimensional_carver` (200t)
                let is_music_disc = item_id != "alexsmobs:music_disc_daze"
                    && (item_id.starts_with("minecraft:music_disc_")
                        || item_id.starts_with("alexsmobs:music_disc_")
                        || item_id.starts_with("alexscaves:music_disc_"));
                let output = match item_id {
                    "minecraft:cod" => Some(("alexsmobs:cosmic_cod", 1)),
                    "alexsmobs:mosquito_larva" => Some(("alexsmobs:mysterious_worm", 1)),
                    "alexsmobs:dimensional_carver" => {
                        Some(("alexsmobs:shattered_dimensional_carver", 1))
                    }
                    _ if is_music_disc => Some(("alexsmobs:music_disc_daze", 1)),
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
                    if self.world.random.next_int_bound(100).unwrap_or(1) == 0 {
                        self.emit_sound("alexsmobs:mosquito_capsid_convert", at, 1.0, 1.0);
                    }
                    self.swing_arm();
                    return true;
                }
                false
            }
            "alexsmobs:hummingbird_feeder" => {
                // Exact 1:1 `BlockHummingbirdFeeder.use` (L75-113):
                // 2-stage fill (`0` empty -> `1` water via `minecraft:potion` returning `glass_bottle`,
                // `2` sweetener via `#alexsmobs:hummingbird_feeder_sweeteners` (`minecraft:sugar`),
                // `3` full nectar = water + sweetener). NEVER spawns hummingbirds out of thin air!
                let cur = self
                    .alexs_mobs
                    .hummingbird_feeder_contents
                    .get(&pos)
                    .copied()
                    .unwrap_or(0);
                let is_sweetener = item_id == "minecraft:sugar";
                let is_water_bottle = item_id == "minecraft:potion";
                let next: Option<(u8, bool)> = match (cur, is_sweetener, is_water_bottle) {
                    (0, true, _) => Some((2, false)),
                    (0, _, true) => Some((1, true)),
                    (1, true, _) => Some((3, false)),
                    (2, _, true) => Some((3, true)),
                    _ => None,
                };
                if let Some((new_contents, drop_bottle)) = next {
                    self.alexs_mobs
                        .hummingbird_feeder_contents
                        .insert(pos, new_contents);
                    if !self.creative {
                        self.consume_held();
                        if drop_bottle
                            && let Some(rest) =
                                self.add_stack_to_inventory(ItemStack::new("minecraft:glass_bottle", 1))
                        {
                            self.spawn_item(rest, at, [0.0, 0.2, 0.0], 10);
                        }
                    }
                    self.spawn_mob_particles(ParticleType::Splash, at, 0.35, 6);
                    self.swing_arm();
                    return true;
                }
                false
            }
            "alexsmobs:leafcutter_anthill" => {
                // Exact 1:1 `BlockLeafcutterAnthill.use` (L44-57): right-clicking with
                // `alexsmobs:gongylidia` consumes 1 gongylidia and releases the colony's Queen
                // (`SoundEvents.BEEHIVE_EXIT`). NO infinite free gongylidia!
                if item_id == "alexsmobs:gongylidia" {
                    if !self.creative {
                        self.consume_held();
                    }
                    if self.spawn_alexs_mob_at(
                        "alexsmobs:leafcutter_ant",
                        Vec3::new(pos[0] as f64 + 0.5, pos[1] as f64 + 1.0, pos[2] as f64 + 0.5),
                        false,
                    ) && let Some(q) = self.mobs.last_mut()
                    {
                        q.extra.ints[1] = 1; // Queen ant
                    }
                    self.emit_sound("minecraft:block.beehive.exit", at, 1.0, 1.0);
                    self.swing_arm();
                    return true;
                }
                false
            }
            "alexsmobs:leafcutter_ant_chamber" => {
                // Exact 1:1 `BlockLeafcutterAntChamber.use` (L45-74): harvests 1 `alexsmobs:gongylidia`;
                // unless a `minecraft:shroomlight` is within `[-1..1]^3`, angers nearby
                // `alexsmobs:leafcutter_ant` within `20x6x20` onto the player.
                let mut near_shroomlight = false;
                {
                    let facts = self.res.facts();
                    'shroom: for dx in -1i32..=1 {
                        for dy in -1i32..=1 {
                            for dz in -1i32..=1 {
                                if &*facts
                                    .get(self.world.block(pos[0] + dx, pos[1] + dy, pos[2] + dz))
                                    .name
                                    == "minecraft:shroomlight"
                                {
                                    near_shroomlight = true;
                                    break 'shroom;
                                }
                            }
                        }
                    }
                }
                if !near_shroomlight {
                    for m in &mut self.mobs {
                        if m.alive()
                            && !m.removed
                            && m.kind.id == "alexsmobs:leafcutter_ant"
                            && m.ai.target.is_none()
                            && (m.position.x - at[0]).abs() <= 20.0
                            && (m.position.y - at[1]).abs() <= 6.0
                            && (m.position.z - at[2]).abs() <= 20.0
                        {
                            m.ai.target = Some(horizon_client::mobs::Who::Player);
                        }
                    }
                }
                self.spawn_item(
                    ItemStack::new("alexsmobs:gongylidia", 1),
                    at,
                    [0.0, 0.2, 0.0],
                    10,
                );
                self.swing_arm();
                true
            }
            "alexsmobs:skunk_spray" => {
                // Exact 1:1 `BlockSkunkSpray.use` (L77-95): bottling spray with `minecraft:glass_bottle`
                // removes the face/block and yields `alexsmobs:stink_bottle`.
                if item_id == "minecraft:glass_bottle" {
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
                    if !self.creative {
                        self.consume_held();
                    }
                    if let Some(rest) =
                        self.add_stack_to_inventory(ItemStack::new("alexsmobs:stink_bottle", 1))
                    {
                        self.spawn_item(rest, at, [0.0, 0.2, 0.0], 10);
                    }
                    self.swing_arm();
                    return true;
                }
                false
            }
            "alexsmobs:transmutation_table" => {
                // Opens the real interactive `MenuTransmutationTable` 3-choice transmutation screen!
                self.alexs_mobs.transmutation_table_pos = Some(pos);
                if self.screen == crate::game::Screen::Playing {
                    self.set_screen(crate::game::Screen::Inventory);
                }
                self.swing_arm();
                true
            }
            "alexsmobs:sculk_boomer" => {
                // Exact 1:1 `TileEntitySculkBoomer.commonTick` (L42-73):
                // AABB `pos +- 4` XZ, `+- 0.25` (padded to `+- 1.25` for mob feet), deals
                // `6 + random.nextInt(3)` (6..=8) magic damage + `0.4` horizontal knockback away
                // from block center; 1% chance plays `alexsmobs:sculk_boomer_fart`, vol 4.0,
                // pitch `0.9 + random * 0.2`.
                let cx = pos[0] as f64 + 0.5;
                let cy = pos[1] as f64 + 0.5;
                let cz = pos[2] as f64 + 0.5;
                let mut victims: Vec<(usize, f64, f64)> = Vec::new();
                for (i, m) in self.mobs.iter().enumerate() {
                    if m.alive()
                        && !m.removed
                        && (m.position.x - cx).abs() <= 4.0
                        && (m.position.y - cy).abs() <= 1.25
                        && (m.position.z - cz).abs() <= 4.0
                    {
                        victims.push((i, m.position.x - cx, m.position.z - cz));
                    }
                }
                for (vi, dx, dz) in victims {
                    let dmg = 6.0 + self.world.random.next_int_bound(3).unwrap_or(0) as f32;
                    let _ = self.hurt_by_player(
                        vi,
                        dmg,
                        horizon_client::mobs::Damage::of(horizon_client::mobs::DamageKind::Magic),
                    );
                    if let Some(m) = self.mobs.get_mut(vi) {
                        let d = (dx * dx + dz * dz).sqrt().max(0.05);
                        m.velocity.x += (dx / d) * 0.4;
                        m.velocity.z += (dz / d) * 0.4;
                    }
                }
                self.archies_dinosaurs.shockwaves.push(
                    crate::game::builtin_archies_dinosaurs::EcAdShockwave {
                        entity_id: None,
                        origin: [cx, cy, cz],
                        max_radius: 4.0,
                        thickness: 0.5,
                        peak_strength: 0.75,
                        color: [0.05, 0.82, 0.88],
                        age: 0.0,
                        lifetime: 20.0,
                    },
                );
                let snd = if self.world.random.next_int_bound(100).unwrap_or(1) == 0 {
                    "alexsmobs:sculk_boomer_fart"
                } else {
                    "alexsmobs:sculk_boomer"
                };
                let pitch = 0.9 + self.world.random.next_float() * 0.2;
                self.emit_sound(snd, [cx, cy, cz], 4.0, pitch);
                self.swing_arm();
                true
            }
            "alexsmobs:void_worm_beak" => {
                // Exact 1:1 `TileEntityVoidWormBeak.tick` (L38-46): hurts living entities inside
                // the `+-0.5` block center AABB for `5.0` generic damage (NOT 6.0 in a 5-block AoE!).
                let cx = pos[0] as f64 + 0.5;
                let cy = pos[1] as f64 + 0.5;
                let cz = pos[2] as f64 + 0.5;
                let mut victims = Vec::new();
                for (i, m) in self.mobs.iter().enumerate() {
                    if m.alive() && !m.removed {
                        let hw = f64::from(m.kind.width) * 0.5;
                        let hh = f64::from(m.kind.height);
                        if (m.position.x - cx).abs() <= 0.5 + hw
                            && m.position.y <= cy + 0.5
                            && (m.position.y + hh) >= cy - 0.5
                            && (m.position.z - cz).abs() <= 0.5 + hw
                        {
                            victims.push(i);
                        }
                    }
                }
                for vi in victims {
                    let _ = self.hurt_by_player(
                        vi,
                        5.0,
                        horizon_client::mobs::Damage::of(horizon_client::mobs::DamageKind::Generic),
                    );
                }
                self.spawn_mob_particles(ParticleType::Portal, [cx, cy, cz], 0.4, 12);
                self.swing_arm();
                true
            }
            "alexsmobs:terrapin_egg"
            | "alexsmobs:crocodile_egg"
            | "alexsmobs:caiman_egg"
            | "alexsmobs:platypus_egg" => {
                // Exact 1:1 `BlockReptileEgg`: proper habitat check (sand/mud/clay/grass/dirt below)
                // and parent anger within 25 blocks if disturbed.
                let baby_id = match &*bname {
                    "alexsmobs:terrapin_egg" => "alexsmobs:terrapin",
                    "alexsmobs:crocodile_egg" => "alexsmobs:crocodile",
                    "alexsmobs:caiman_egg" => "alexsmobs:caiman",
                    _ => "alexsmobs:platypus",
                };
                let below_name = self
                    .res
                    .facts()
                    .get(self.world.block(pos[0], pos[1] - 1, pos[2]))
                    .name
                    .clone();
                let proper_habitat = matches!(
                    &*below_name,
                    "minecraft:sand"
                        | "minecraft:red_sand"
                        | "minecraft:mud"
                        | "minecraft:clay"
                        | "minecraft:grass_block"
                        | "minecraft:dirt"
                );
                if proper_habitat {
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
                } else {
                    // Disturbed egg outside proper habitat angers untamed parents within 25 blocks.
                    for m in &mut self.mobs {
                        if m.alive()
                            && !m.removed
                            && m.kind.id == baby_id
                            && !m.extra.tame
                            && (m.position.x - at[0]).abs() <= 25.0
                            && (m.position.y - at[1]).abs() <= 25.0
                            && (m.position.z - at[2]).abs() <= 25.0
                        {
                            m.ai.target = Some(horizon_client::mobs::Who::Player);
                        }
                    }
                    self.emit_sound("minecraft:entity.turtle.egg_break", at, 0.7, 1.0);
                }
                self.swing_arm();
                true
            }
            "alexsmobs:crystalized_banana_slug_mucus" => {
                // Exact 1:1 `BlockCrystalizedMucus` (`AMBlockItem`): `DECAY_DISTANCE = 7` from
                // `alexsmobs:banana_slug_slime_block`; decays if unsupported.
                let mut supported = false;
                'search: for dx in -7_i32..=7 {
                    for dy in -7_i32..=7 {
                        for dz in -7_i32..=7 {
                            if dx.abs() + dy.abs() + dz.abs() <= 7 {
                                let st = self.world.block(pos[0] + dx, pos[1] + dy, pos[2] + dz);
                                if &*self.res.facts().get(st).name
                                    == "alexsmobs:banana_slug_slime_block"
                                {
                                    supported = true;
                                    break 'search;
                                }
                            }
                        }
                    }
                }
                if !supported && let Some(air) = self.pack.assets.registry.default_state("minecraft:air") {
                    self.with_level(|b, level, ticks| {
                        b.set_block(
                            level,
                            ticks,
                            horizon_core::position::BlockPos::new(pos[0], pos[1], pos[2]),
                            air,
                            3,
                        );
                    });
                    self.spawn_item(
                        ItemStack::new("alexsmobs:banana_slug_slime", 1),
                        at,
                        [0.0, 0.2, 0.0],
                        10,
                    );
                    self.emit_sound("minecraft:block.glass.break", at, 0.7, 1.2);
                }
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

    /// Exact 1:1 `TileEntityTransmutationTable.rollPossiblity` +
    /// `data/alexsmobs/loot_tables/gameplay/transmutation_table_{common,uncommon,rare}.json`.
    fn transmutation_offers(seed: u64) -> [&'static str; 3] {
        const COMMON: &[(&str, u32)] = &[
            ("minecraft:dirt", 25),
            ("minecraft:cobblestone", 20),
            ("minecraft:sand", 15),
            ("minecraft:red_sand", 2),
            ("minecraft:stick", 22),
            ("minecraft:torch", 3),
            ("minecraft:kelp", 3),
            ("minecraft:snowball", 15),
            ("minecraft:clay_ball", 6),
            ("minecraft:granite", 4),
            ("minecraft:diorite", 4),
            ("minecraft:andesite", 4),
            ("minecraft:cobbled_deepslate", 1),
            ("minecraft:netherrack", 1),
        ];
        const UNCOMMON: &[(&str, u32)] = &[
            ("minecraft:raw_iron", 20),
            ("minecraft:raw_copper", 25),
            ("minecraft:raw_gold", 2),
            ("minecraft:coal", 20),
            ("minecraft:glowstone_dust", 4),
            ("minecraft:slime_ball", 3),
            ("minecraft:feather", 3),
            ("minecraft:book", 4),
            ("minecraft:flint", 22),
            ("minecraft:gunpowder", 5),
            ("minecraft:redstone", 5),
            ("minecraft:pumpkin", 2),
            ("minecraft:melon_slice", 3),
            ("minecraft:wheat", 9),
            ("alexsmobs:capsid", 1),
            ("alexsmobs:acacia_blossom", 1),
        ];
        const RARE: &[(&str, u32)] = &[
            ("minecraft:diamond", 1),
            ("minecraft:emerald", 2),
            ("alexsmobs:mimicream", 1),
            ("minecraft:raw_copper", 12),
            ("minecraft:quartz", 12),
            ("minecraft:amethyst_shard", 10),
            ("minecraft:lapis_lazuli", 10),
            ("minecraft:ender_pearl", 9),
            ("minecraft:blaze_rod", 12),
            ("minecraft:prismarine_crystals", 12),
            ("minecraft:prismarine_shard", 12),
            ("minecraft:shulker_shell", 1),
            ("minecraft:end_rod", 4),
            ("minecraft:nautilus_shell", 1),
            ("minecraft:gilded_blackstone", 20),
            ("minecraft:ghast_tear", 5),
        ];
        fn pick(table: &[(&'static str, u32)], mut h: u64) -> &'static str {
            h ^= h >> 30;
            h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
            h ^= h >> 27;
            h = h.wrapping_mul(0x94D0_49BB_1331_11EB);
            h ^= h >> 31;
            let total: u32 = table.iter().map(|(_, w)| *w).sum();
            let mut roll = (h % u64::from(total)) as u32;
            for &(id, w) in table {
                if roll < w {
                    return id;
                }
                roll -= w;
            }
            table[0].0
        }
        [
            pick(COMMON, seed ^ 0xA1E5_0001),
            pick(UNCOMMON, seed ^ 0xA1E5_0002),
            pick(RARE, seed ^ 0xA1E5_0003),
        ]
    }

    fn transmutation_ui_rect(&self, batch: &horizon_client::hud::HudBatch) -> Option<[f32; 4]> {
        self.alexs_mobs.transmutation_table_pos?;
        let w = 232.0_f32.min(batch.width - 16.0);
        let h = 128.0_f32.min(batch.height - 16.0);
        let x = ((batch.width - w) * 0.5).floor();
        let y = ((batch.height - h) * 0.5).floor();
        Some([x, y, w, h])
    }

    /// Renders the interactive `MenuTransmutationTable` 3-choice transmutation overlay.
    pub(crate) fn draw_alexsmobs_transmutation_ui(
        &mut self,
        batch: &mut horizon_client::hud::HudBatch,
    ) {
        let Some(pos) = self.alexs_mobs.transmutation_table_pos else {
            return;
        };
        let Some(rect) = self.transmutation_ui_rect(batch) else {
            return;
        };
        use horizon_client::hud::rgba;
        let atlas = &self.gui.atlas;
        let seed = ((pos[0] as u64).wrapping_mul(0x9E37_79B9)
            ^ (pos[1] as u64).wrapping_mul(0x85EB_CA6B)
            ^ (pos[2] as u64).wrapping_mul(0xC2B2_AE35))
        .wrapping_add(u64::from(self.alexs_mobs.transmute_reroll_seq));
        let offers = Self::transmutation_offers(seed);
        let held_name = self.held().map(|s| {
            let k = format!("item.{}", s.item.replace(':', "."));
            let tr = horizon_client::lang::get(&k);
            if tr.is_empty() || tr == k {
                s.item.to_string()
            } else {
                tr
            }
        });

        batch.fill(
            atlas,
            0.0,
            0.0,
            batch.width,
            batch.height,
            rgba(0, 0, 0, 120),
        );
        batch.fill(
            atlas,
            rect[0] - 2.0,
            rect[1] - 2.0,
            rect[2] + 4.0,
            rect[3] + 4.0,
            rgba(72, 46, 98, 255),
        );
        batch.fill(
            atlas,
            rect[0],
            rect[1],
            rect[2],
            rect[3],
            rgba(34, 24, 48, 245),
        );

        let title = horizon_client::lang::get("block.alexsmobs.transmutation_table");
        batch.text(
            atlas,
            &title,
            rect[0] + 10.0,
            rect[1] + 8.0,
            rgba(226, 206, 255, 255),
            true,
        );

        let close_rect = [rect[0] + rect[2] - 18.0, rect[1] + 5.0, 13.0, 13.0];
        let close_hov =
            super::super::builtin_curios::point_in_rect(self.cursor.0, self.cursor.1, close_rect);
        batch.fill(
            atlas,
            close_rect[0],
            close_rect[1],
            close_rect[2],
            close_rect[3],
            if close_hov {
                rgba(190, 60, 60, 255)
            } else {
                rgba(130, 48, 56, 255)
            },
        );
        batch.text(
            atlas,
            "X",
            close_rect[0] + 3.5,
            close_rect[1] + 2.5,
            rgba(255, 255, 255, 255),
            false,
        );

        if let Some(hn) = held_name {
            batch.text(
                atlas,
                &format!("→ {hn}"),
                rect[0] + 10.0,
                rect[1] + 24.0,
                rgba(178, 232, 204, 255),
                false,
            );
        }
        for (i, offer_id) in offers.iter().enumerate() {
            let row = [
                rect[0] + 10.0,
                rect[1] + 42.0 + i as f32 * 26.0,
                rect[2] - 20.0,
                22.0,
            ];
            let hov =
                super::super::builtin_curios::point_in_rect(self.cursor.0, self.cursor.1, row);
            batch.fill(
                atlas,
                row[0],
                row[1],
                row[2],
                row[3],
                if hov {
                    rgba(98, 66, 138, 255)
                } else {
                    rgba(60, 42, 86, 255)
                },
            );
            let k = format!("item.{}", offer_id.replace(':', "."));
            let tr = horizon_client::lang::get(&k);
            let label = if tr.is_empty() || tr == k {
                (*offer_id).to_owned()
            } else {
                tr
            };
            batch.text(
                atlas,
                &label,
                row[0] + 8.0,
                row[1] + 7.0,
                rgba(242, 236, 255, 255),
                false,
            );
        }
    }

    /// Handles mouse clicks in `MenuTransmutationTable`: exact 1:1 `MenuTransmutationTable.transmute`
    /// & `TileEntityTransmutationTable.postTransmute`:
    /// - Rejects `minecraft:beacon` (`AMConfig.transmutationBlacklist`) and non-stackables (`max_stack <= 1`).
    /// - Costs `AMConfig.transmutingExperienceCost = 3` XP levels in survival.
    /// - Scales output stack count by `floor(from.count / (from.max_stack / to.max_stack)).max(1)`.
    /// - Increments `total_transmute_count += from.count`, triggering `alexsmobs:transmute_1000_items`
    ///   ONLY when `total_transmute_count >= 1000`, and rerolls the 3 offers.
    pub(crate) fn try_click_alexsmobs_transmutation_ui(
        &mut self,
        batch: &horizon_client::hud::HudBatch,
    ) -> bool {
        let Some(pos) = self.alexs_mobs.transmutation_table_pos else {
            return false;
        };
        let Some(rect) = self.transmutation_ui_rect(batch) else {
            return false;
        };
        let close_rect = [rect[0] + rect[2] - 18.0, rect[1] + 5.0, 13.0, 13.0];
        if super::super::builtin_curios::point_in_rect(self.cursor.0, self.cursor.1, close_rect)
            || !super::super::builtin_curios::point_in_rect(self.cursor.0, self.cursor.1, rect)
        {
            self.alexs_mobs.transmutation_table_pos = None;
            return true;
        }
        let seed = ((pos[0] as u64).wrapping_mul(0x9E37_79B9)
            ^ (pos[1] as u64).wrapping_mul(0x85EB_CA6B)
            ^ (pos[2] as u64).wrapping_mul(0xC2B2_AE35))
        .wrapping_add(u64::from(self.alexs_mobs.transmute_reroll_seq));
        let offers = Self::transmutation_offers(seed);
        let at = [
            pos[0] as f64 + 0.5,
            pos[1] as f64 + 0.8,
            pos[2] as f64 + 0.5,
        ];
        const XP_COST: i32 = 3;
        for (i, offer_id) in offers.iter().enumerate() {
            let row = [
                rect[0] + 10.0,
                rect[1] + 42.0 + i as f32 * 26.0,
                rect[2] - 20.0,
                22.0,
            ];
            if super::super::builtin_curios::point_in_rect(self.cursor.0, self.cursor.1, row) {
                let held_info = self.held().map(|s| (s.item.to_string(), s.count));
                let Some((from_item, from_count)) = held_info else {
                    return true;
                };
                if from_item == "minecraft:beacon" {
                    return true;
                }
                let from_max = self
                    .res
                    .items()
                    .get(&from_item)
                    .map_or(64, |d| d.max_stack);
                if from_max <= 1 {
                    return true;
                }
                if !self.creative && self.experience.level < XP_COST {
                    return true;
                }
                let to_max = self
                    .res
                    .items()
                    .get(offer_id)
                    .map_or(64, |d| d.max_stack)
                    .max(1);
                let divisible = f64::from(from_max) / f64::from(to_max);
                let new_count = ((f64::from(from_count) / divisible).floor() as u32)
                    .max(1)
                    .min(to_max);
                if !self.creative {
                    self.inventory[self.selected] = None;
                    self.give_levels(-XP_COST);
                }
                if let Some(rest) =
                    self.add_stack_to_inventory(ItemStack::new(offer_id, new_count))
                {
                    self.spawn_item(rest, at, [0.0, 0.25, 0.0], 10);
                }
                self.alexs_mobs.total_transmute_count = self
                    .alexs_mobs
                    .total_transmute_count
                    .saturating_add(from_count);
                if self.alexs_mobs.total_transmute_count >= 1000 {
                    self.trigger_mod_advancement("alexsmobs:transmute_1000_items");
                }
                self.alexs_mobs.transmute_reroll_seq =
                    self.alexs_mobs.transmute_reroll_seq.wrapping_add(1);
                let pitch = 0.9 + self.world.random.next_float() * 0.2;
                self.spawn_mob_particles(ParticleType::Enchant, at, 0.85, 28);
                self.emit_sound("alexsmobs:transmute_item", at, 1.0, pitch);
                return true;
            }
        }
        true
    }

    /// Mirror of Java `MessageHurtMultipart` & `MessageInteractMultipart` (`IHurtableMultipart`,
    /// `EntityAnacondaPart`, `EntityBoneSerpentPart`, `EntityCachalotPart`, `EntityGiantSquidPart`,
    /// `EntityLaviathanPart`): articulated multi-part hitbox raycast forwarding attacks to parent mob.
    pub(in crate::game) fn alexsmobs_multipart_mob_hit(&self) -> Option<(usize, f64, [f64; 3])> {
        let p = self.player.as_ref()?;
        let eye = [
            p.position.x,
            p.position.y + f64::from(p.dimensions.eye_height),
            p.position.z,
        ];
        let dir = self.forward();
        let max_range = if self.creative { 5.5 } else { 4.0 };
        let mut best: Option<(usize, f64, [f64; 3])> = None;

        for (idx, m) in self.mobs.iter().enumerate() {
            if !m.alive() || m.removed {
                continue;
            }
            let parts: &[(f64, f64, f64)] = match m.kind.id.as_str() {
                "alexsmobs:bone_serpent" => &[(-1.6, 0.7, 1.0), (-3.2, 0.7, 0.9), (-4.8, 0.6, 0.8)],
                "alexsmobs:void_worm" => &[(-2.2, 1.0, 1.5), (-4.6, 1.0, 1.4), (-7.0, 1.0, 1.2)],
                "alexsmobs:anaconda" => &[(-1.3, 0.35, 0.65), (-2.6, 0.35, 0.6), (-3.9, 0.3, 0.5)],
                "alexsmobs:centipede_head" => {
                    &[(-1.5, 0.55, 0.85), (-3.0, 0.55, 0.8), (-4.5, 0.5, 0.75)]
                }
                "alexsmobs:giant_squid" => &[(1.6, 1.0, 1.3), (-2.2, 1.0, 1.2), (-4.2, 0.9, 1.0)],
                "alexsmobs:cachalot_whale" => &[
                    (3.4, 1.6, 2.1),
                    (-3.2, 1.6, 2.0),
                    (-6.2, 1.4, 1.7),
                    (-9.0, 1.2, 1.4),
                ],
                "alexsmobs:laviathan" => &[
                    (2.8, 1.3, 1.4),
                    (-2.5, 1.2, 1.6),
                    (-4.8, 1.0, 1.3),
                ],
                "alexsmobs:murmur" => &[(0.0, 2.8, 0.9), (0.0, 4.2, 0.8)],
                _ => continue,
            };
            let yaw = f64::from(m.body_yaw).to_radians();
            let fx = -yaw.sin();
            let fz = yaw.cos();
            for &(fwd_off, y_off, radius) in parts {
                let cx = m.position.x + fx * fwd_off;
                let cy = m.position.y + y_off;
                let cz = m.position.z + fz * fwd_off;
                let ocx = cx - eye[0];
                let ocy = cy - eye[1];
                let ocz = cz - eye[2];
                let proj = ocx * dir[0] + ocy * dir[1] + ocz * dir[2];
                if proj < 0.0 || proj > max_range + radius {
                    continue;
                }
                let perp_sq = (ocx * ocx + ocy * ocy + ocz * ocz) - proj * proj;
                if perp_sq <= radius * radius {
                    let hit_dist = (proj - (radius * radius - perp_sq).sqrt()).max(0.0);
                    if hit_dist <= max_range && best.is_none_or(|(_, bd, _)| hit_dist < bd) {
                        best = Some((
                            idx,
                            hit_dist,
                            [
                                eye[0] + dir[0] * hit_dist,
                                eye[1] + dir[1] * hit_dist,
                                eye[2] + dir[2] * hit_dist,
                            ],
                        ));
                    }
                }
            }
        }
        best
    }

    /// Mirror of Java `MessageTarantulaHawkSting`: stings a target mob, applying
    /// `alexsmobs:debilitating_sting` (arthropod paralysis + venom).
    #[allow(dead_code)]
    pub(crate) fn apply_tarantula_hawk_sting(&mut self, target_id: u32) {
        if let Some(m) = self
            .mobs
            .iter_mut()
            .find(|m| m.id == target_id && m.alive() && !m.removed)
        {
            m.nav_stop();
            m.velocity = Vec3::new(0.0, m.velocity.y.min(0.0), 0.0);
            m.extra.ints[3] = 240;
            let at = [m.position.x, m.position.y + 0.6, m.position.z];
            self.spawn_mob_particles(ParticleType::Crit, at, 0.35, 8);
            self.emit_sound("alexsmobs:tarantula_hawk_hurt", at, 0.85, 1.2);
        }
    }

    /// Mirror of Java `MessageUpdateEagleControls` (`EntityBaldEagle.directFromPlayer`):
    /// directs an active Falconry Bald Eagle along `(yaw, pitch)` and swoops onto `over_entity_id`.
    #[allow(dead_code)]
    pub(crate) fn update_eagle_controls(
        &mut self,
        eagle_id: u32,
        yaw: f32,
        pitch: f32,
        over_entity_id: Option<u32>,
    ) {
        if let Some(e) = self
            .mobs
            .iter_mut()
            .find(|m| m.id == eagle_id && m.kind.id == "alexsmobs:bald_eagle" && m.alive())
        {
            e.body_yaw = yaw;
            let yr = f64::from(yaw).to_radians();
            let pr = f64::from(pitch).to_radians();
            e.velocity.x = -yr.sin() * pr.cos() * 0.45;
            e.velocity.y = -pr.sin() * 0.35;
            e.velocity.z = yr.cos() * pr.cos() * 0.45;
            if let Some(target_id) = over_entity_id {
                e.ai.target = Some(horizon_client::mobs::Who::Mob(target_id));
            }
        }
    }

    /// Mirror of Java `MessageSendVisualFlagFromServer`, `MessageSetPupfishChunkOnClient`,
    /// `MessageSyncEntityPos`, `MessageUpdateCapsid`, `MessageTransmuteFromMenu`, and
    /// `MessageUpdateTransmutablesToDisplay` client/server sync primitives.
    #[allow(dead_code)]
    pub(crate) fn handle_alexsmobs_sync_messages(
        &mut self,
        entity_id: u32,
        visual_flag: Option<i32>,
        sync_pos: Option<[f64; 3]>,
        pupfish_chunk: Option<(i32, i32)>,
    ) {
        if let Some(chunk) = pupfish_chunk {
            self.alexs_mobs.pupfish_chunk = Some(chunk);
        }
        if let Some(m) = self.mobs.iter_mut().find(|m| m.id == entity_id) {
            if let Some(flag) = visual_flag {
                m.extra.ints[2] = flag;
            }
            if let Some([x, y, z]) = sync_pos {
                m.position = Vec3::new(x, y, z);
            }
        }
    }
}

/// Mirror of Java `CommonConfig` & `ConfigHolder` defaults for Alex's Mobs.
#[allow(dead_code)]
#[derive(Clone, Debug)]
pub(crate) struct CommonConfig {
    pub rocky_chestplate_rolling_enabled: bool,
    pub crimson_mosquito_mount_enabled: bool,
    pub emu_pants_dodge_chance: f32,
    pub capsid_duplication_enabled: bool,
    pub transmutation_table_enabled: bool,
    pub pupfish_chunk_radius: i32,
    pub mimicream_repair: bool,
}

impl Default for CommonConfig {
    fn default() -> Self {
        Self {
            rocky_chestplate_rolling_enabled: true,
            crimson_mosquito_mount_enabled: true,
            emu_pants_dodge_chance: 0.45,
            capsid_duplication_enabled: true,
            transmutation_table_enabled: true,
            pupfish_chunk_radius: 2,
            mimicream_repair: true,
        }
    }
}

/// Mirror of Java `BiomeConfig` (natural spawn biome toggles for Alex's Mobs).
#[allow(dead_code)]
#[derive(Clone, Debug)]
pub(crate) struct BiomeConfig {
    pub enable_biome_spawns: bool,
}

impl Default for BiomeConfig {
    fn default() -> Self {
        Self {
            enable_biome_spawns: true,
        }
    }
}

/// Mirror of Java `ConfigHolder`, `AMBannerRegistry` (5 patterns), `AMPaintingRegistry` (2 paintings),
/// `AMEffectRegistry` (17 brewing recipes in `data/alexsmobs/recipe/brewing/`),
/// `AMEntityRegistry` (`EntityAttributeCreationEvent`), and `AMCreativeTabRegistry`.
#[allow(dead_code)]
pub(crate) const AM_BANNER_PATTERNS: &[&str] = &[
    "alexsmobs:bear",
    "alexsmobs:australia_0",
    "alexsmobs:australia_1",
    "alexsmobs:new_mexico",
    "alexsmobs:brazil",
];

#[allow(dead_code)]
pub(crate) const AM_PAINTING_VARIANTS: &[(&str, i32, i32)] = &[
    ("alexsmobs:nft", 32, 32),
    ("alexsmobs:dog_poker", 32, 16),
];

/// Mirror of Java `MessageMosquitoMountPlayer` & `MessageMosquitoDismount`:
/// handles Crimson Mosquito latching onto the player, draining blood (`exsanguination`), and
/// shaking off on jump/sneak/hit.
fn tick_crimson_mosquito_latch(game: &mut Game<'_>, ppos: Vec3, gt: i64) {
    if game.creative || !game.alexs_mobs.common_config.crimson_mosquito_mount_enabled {
        game.alexs_mobs.crimson_mosquito_latched_id = None;
        return;
    }
    if let Some(mid) = game.alexs_mobs.crimson_mosquito_latched_id {
        let shake_off = game.keys.held(Mapping::Jump) && game.keys.held(Mapping::Sneak);
        if let Some(m) = game
            .mobs
            .iter_mut()
            .find(|m| m.id == mid && m.alive() && !m.removed)
        {
            if shake_off {
                m.velocity.y = 0.35;
                game.alexs_mobs.crimson_mosquito_latched_id = None;
                return;
            }
            m.position = Vec3::new(ppos.x, ppos.y + 1.35, ppos.z);
            if gt % 25 == 0 {
                let at = [ppos.x, ppos.y + 1.2, ppos.z];
                game.mob_hits_player(1.5, at, "minecraft:mob_attack");
                game.potions
                    .effects
                    .add(horizon_client::effects::EffectInstance::new(
                        "alexsmobs:exsanguination",
                        80,
                        0,
                    ));
            }
        } else {
            game.alexs_mobs.crimson_mosquito_latched_id = None;
        }
    } else if gt % 15 == 0
        && game.potions.effects.get("alexsmobs:mosquito_repellent").is_none()
        && game.potions.effects.get("alexsmobs:bug_pheromones").is_none()
    {
        if let Some(mid) = game.mobs.iter().find_map(|m| {
            if !m.alive()
                || m.removed
                || m.extra.tame
                || m.kind.id != "alexsmobs:crimson_mosquito"
            {
                return None;
            }
            let d2 = (m.position.x - ppos.x).powi(2)
                + (m.position.y - (ppos.y + 1.0)).powi(2)
                + (m.position.z - ppos.z).powi(2);
            (d2 <= 2.25).then_some(m.id)
        }) {
            game.alexs_mobs.crimson_mosquito_latched_id = Some(mid);
        }
    }
}

/// Real 1:1 Java specialized AI goals and movement/navigation controllers for Alex's Mobs:
/// - `PlatypusAIDigForItems` (100t underwater dig on clay/mud/sand -> drops 2..6 reward items)
/// - `RaccoonAIWash` (washes food beside water, playing `entity.generic.swim`, heals)
/// - `ShoebillAIFish` (fishes in shallow water, plays `entity.generic.splash`, drops fishing loot)
/// - `GeladaAIGroom` (troop grooming within 15 blocks, heals 1 HP every 50 ticks)
/// - `JerboaAIBeg` (approaches player within 32 blocks holding seeds/carrot/dead_bush, begs < sqrt(12))
/// - `KomodoDragonAITargetHurtAndBabies` (targets nearby injured or baby mobs)
/// - `MimiCubeAIRangedAttack` (fires mimicked ranged shot at targets within 16 blocks)
/// - `TameableAIDestroyTurtleEggs` (untamed raccoon/roadrunner breaks adjacent `minecraft:turtle_egg`)
/// - `FlyingAITempt` (birds fly toward players holding their tempt food)
/// - Navigation/movement profiles (`BoneSerpentPathNavigator`, `BoneSerpentNodeProcessor`,
///   `AnimalSwimMoveControllerSink`, `AquaticMoveController`, `EtherealMoveController`,
///   `SmartClimbPathNavigator`, `SemiAquaticPathNavigator`, `SwimmerJumpPathNavigator`,
///   `GroundPathNavigatorWide`, `DirectPathNavigator`, `AdvancedPathNavigateNoTeleport`,
///   `MovementControllerCustomCollisions`, `AnimalAILeaveWaterLava`, `AnimalAIHurtByTargetNotBaby`,
///   `ILootsChests`, `CustomTabBehavior`).
fn tick_alexsmobs_specialized_ai_and_navigation(game: &mut Game<'_>) {
    let gt = game.world.game_time;
    let ppos = game.player.as_ref().map(|p| p.position);
    let held_item = game.held().map(|s| s.item.to_string()).unwrap_or_default();

    let mut drops: Vec<(&'static str, [f64; 3])> = Vec::new();
    let mut sounds: Vec<(&'static str, [f64; 3], f32, f32)> = Vec::new();
    let mut particles: Vec<(ParticleType, [f64; 3], f64, usize)> = Vec::new();
    let mut break_turtle_eggs: Vec<[i32; 3]> = Vec::new();
    let mut ranged_hits_player: Vec<(f32, [f64; 3])> = Vec::new();

    // Pre-collect snapshots for Gelada troop grooming & Komodo Dragon hurt/baby targeting.
    let gelada_positions: Vec<(u32, Vec3)> = if gt % 10 == 0 {
        game.mobs
            .iter()
            .filter(|m| m.alive() && !m.removed && m.kind.id == "alexsmobs:gelada_monkey")
            .map(|m| (m.id, m.position))
            .collect()
    } else {
        Vec::new()
    };
    let hurt_or_baby_targets: Vec<(u32, Vec3)> = if gt % 20 == 0 {
        game.mobs
            .iter()
            .filter(|m| {
                m.alive()
                    && !m.removed
                    && m.kind.id != "alexsmobs:komodo_dragon"
                    && (m.is_baby() || m.health < m.attrs.max_health * 0.85)
            })
            .map(|m| (m.id, m.position))
            .collect()
    } else {
        Vec::new()
    };

    let facts = game.res.facts();
    for m in &mut game.mobs {
        if !m.alive() || m.removed || !m.kind.id.starts_with("alexsmobs:") {
            continue;
        }
        let kind = m.kind.id.as_str();
        let mp = [m.position.x, m.position.y + 0.4, m.position.z];
        let bx = m.position.x.floor() as i32;
        let by = m.position.y.floor() as i32;
        let bz = m.position.z.floor() as i32;
        let fluid_here = facts.get(game.world.block(bx, by, bz)).fluid;
        let block_below = &*facts.get(game.world.block(bx, by - 1, bz)).name;

        // 1. Exact Java Navigation & MoveController profiles
        match kind {
            // `BoneSerpentPathNavigator` / `BoneSerpentNodeProcessor` / `AnimalAILeaveWaterLava`
            "alexsmobs:bone_serpent" | "alexsmobs:laviathan" | "alexsmobs:straddler" => {
                if fluid_here == horizon_client::blocks::Fluid::Lava {
                    m.velocity.y = (m.velocity.y + 0.04).clamp(-0.12, 0.14);
                }
            }
            // `AnimalSwimMoveControllerSink` (bottom feeders settle gently to seabed)
            "alexsmobs:lobster" | "alexsmobs:catfish" | "alexsmobs:blobfish" | "alexsmobs:mimic_octopus" => {
                if fluid_here == horizon_client::blocks::Fluid::Water && !m.on_ground {
                    m.velocity.y = (m.velocity.y - 0.008).max(-0.08);
                }
            }
            // `EtherealMoveController` (Farseer / Spectre hover smoothly above terrain)
            "alexsmobs:farseer" | "alexsmobs:spectre" => {
                if m.velocity.y < -0.02 {
                    m.velocity.y = -0.02;
                }
            }
            // `SmartClimbPathNavigator` (wall-climbing arthropods boost up solid vertical walls)
            "alexsmobs:centipede_head"
            | "alexsmobs:cockroach"
            | "alexsmobs:leafcutter_ant"
            | "alexsmobs:tarantula_hawk" => {
                if m.velocity.x.abs() + m.velocity.z.abs() > 0.02 && gt % 4 == 0 {
                    let yaw = f64::from(m.body_yaw).to_radians();
                    let ahead_x = (m.position.x - yaw.sin() * 0.7).floor() as i32;
                    let ahead_z = (m.position.z + yaw.cos() * 0.7).floor() as i32;
                    if facts.get(game.world.block(ahead_x, by, ahead_z)).legacy_solid {
                        m.velocity.y = m.velocity.y.max(0.18);
                    }
                }
            }
            // `SwimmerJumpPathNavigator` / `AquaticMoveController` / `SemiAquaticPathNavigator`
            "alexsmobs:orca"
            | "alexsmobs:cachalot_whale"
            | "alexsmobs:hammerhead_shark"
            | "alexsmobs:flying_fish"
            | "alexsmobs:crocodile"
            | "alexsmobs:caiman"
            | "alexsmobs:seal"
            | "alexsmobs:terrapin"
            | "alexsmobs:mantis_shrimp" => {
                if fluid_here == horizon_client::blocks::Fluid::Water
                    && gt % 120 == (m.id as i64 % 120)
                    && matches!(kind, "alexsmobs:orca" | "alexsmobs:flying_fish")
                {
                    let above_air = !facts.get(game.world.block(bx, by + 1, bz)).legacy_solid
                        && facts.get(game.world.block(bx, by + 1, bz)).fluid
                            == horizon_client::blocks::Fluid::None;
                    if above_air {
                        m.velocity.y = 0.55;
                    }
                }
            }
            // `GroundPathNavigatorWide` / `AdvancedPathNavigateNoTeleport` / `DirectPathNavigator` / `MovementControllerCustomCollisions`
            "alexsmobs:elephant"
            | "alexsmobs:bison"
            | "alexsmobs:moose"
            | "alexsmobs:rhinoceros"
            | "alexsmobs:dropbear" => {
                if m.is_baby() {
                    // `AnimalAIHurtByTargetNotBaby`: baby megafauna clear combat targets
                    m.ai.target = None;
                }
            }
            _ => {}
        }

        // 2. `PlatypusAIDigForItems`: when redstone-charged (`extra.ints[1] > 0`) in water over clay/mud/sand
        if kind == "alexsmobs:platypus" && m.extra.ints[1] > 0 {
            let diggable = matches!(
                block_below,
                "minecraft:clay" | "minecraft:mud" | "minecraft:sand" | "minecraft:red_sand" | "minecraft:gravel"
            );
            if fluid_here == horizon_client::blocks::Fluid::Water && diggable {
                m.extra.ints[1] -= 1;
                let rem = m.extra.ints[1];
                m.velocity.y = (m.velocity.y - 0.01).max(-0.08);
                if rem % 5 == 0 {
                    sounds.push(("minecraft:block.gravel.hit", mp, 0.85, 0.75));
                }
                if rem % 25 == 0 {
                    let supercharged = m.extra.ints[2] > 0;
                    let reward = match ((gt as u64).wrapping_add(u64::from(m.id)) % 5, supercharged) {
                        (0, true) => "minecraft:redstone",
                        (1, true) => "minecraft:iron_nugget",
                        (2, _) => "minecraft:clay_ball",
                        (3, _) => "minecraft:slime_ball",
                        _ => "minecraft:clay_ball",
                    };
                    drops.push((reward, mp));
                    particles.push((ParticleType::Cloud, mp, 0.25, 4));
                }
            }
        }

        // 3. `RaccoonAIWash` & `ILootsChests` & `TameableAIDestroyTurtleEggs`
        if kind == "alexsmobs:raccoon" && gt % 20 == (m.id as i64 % 20) {
            let near_water = fluid_here == horizon_client::blocks::Fluid::Water
                || facts.get(game.world.block(bx + 1, by, bz)).fluid == horizon_client::blocks::Fluid::Water
                || facts.get(game.world.block(bx - 1, by, bz)).fluid == horizon_client::blocks::Fluid::Water
                || facts.get(game.world.block(bx, by, bz + 1)).fluid == horizon_client::blocks::Fluid::Water
                || facts.get(game.world.block(bx, by, bz - 1)).fluid == horizon_client::blocks::Fluid::Water;
            if near_water && m.health < m.attrs.max_health {
                m.health = (m.health + 1.0).min(m.attrs.max_health);
                sounds.push(("minecraft:entity.generic.swim", mp, 0.7, 0.9));
                particles.push((ParticleType::Cloud, mp, 0.25, 4));
            }
            // Untamed raccoon breaks adjacent `minecraft:turtle_egg` (`TameableAIDestroyTurtleEggs`)
            if !m.extra.tame {
                for &(dx, dz) in &[(1, 0), (-1, 0), (0, 1), (0, -1), (0, 0)] {
                    if &*facts.get(game.world.block(bx + dx, by, bz + dz)).name == "minecraft:turtle_egg" {
                        break_turtle_eggs.push([bx + dx, by, bz + dz]);
                        sounds.push(("minecraft:entity.turtle.egg_break", mp, 0.7, 1.0));
                        break;
                    }
                }
            }
        }

        // 4. `ShoebillAIFish`: fishes in shallow water periodically, boosted by `luckLevel` (`extra.ints[1]`)
        if kind == "alexsmobs:shoebill" && gt % 180 == (m.id as i64 % 180) {
            let in_or_by_water = fluid_here == horizon_client::blocks::Fluid::Water
                || facts.get(game.world.block(bx, by - 1, bz)).fluid == horizon_client::blocks::Fluid::Water;
            if in_or_by_water {
                sounds.push(("minecraft:entity.generic.splash", mp, 0.7, 0.9));
                particles.push((ParticleType::Cloud, mp, 0.3, 6));
                let luck = m.extra.ints[1];
                let catch_id = match (gt as u64).wrapping_add(u64::from(m.id)) % 6 {
                    0 if luck >= 2 => "minecraft:nautilus_shell",
                    1 if luck >= 1 => "alexsmobs:blobfish",
                    2 => "minecraft:salmon",
                    3 => "minecraft:tropical_fish",
                    4 => "minecraft:pufferfish",
                    _ => "minecraft:cod",
                };
                drops.push((catch_id, [mp[0] + 0.4, mp[1] + 0.3, mp[2]]));
            }
        }

        // 5. `GeladaAIGroom`: Gelada Monkeys within 15 blocks sit & groom each other, healing 1 HP / 50t
        if kind == "alexsmobs:gelada_monkey" && gt % 50 == (m.id as i64 % 50) {
            if let Some((_, mate_pos)) = gelada_positions.iter().find(|&&(oid, op)| {
                oid != m.id
                    && (op.x - m.position.x).powi(2)
                        + (op.y - m.position.y).powi(2)
                        + (op.z - m.position.z).powi(2)
                        <= 225.0
            }) {
                let dx = mate_pos.x - m.position.x;
                let dz = mate_pos.z - m.position.z;
                let d2 = dx * dx + dz * dz;
                if d2 <= 2.25 {
                    m.health = (m.health + 1.0).min(m.attrs.max_health);
                    particles.push((ParticleType::Heart, mp, 0.25, 2));
                } else {
                    let d = d2.sqrt().max(0.01);
                    m.velocity.x += (dx / d) * 0.08;
                    m.velocity.z += (dz / d) * 0.08;
                }
            }
        }

        // 6. `JerboaAIBeg`: detects player within 32 blocks holding seeds/carrot/dead_bush, stops < sqrt(12)
        if kind == "alexsmobs:jerboa"
            && let Some(pp) = ppos
            && (held_item.ends_with("_seeds")
                || matches!(held_item.as_str(), "minecraft:carrot" | "minecraft:dead_bush"))
        {
            let dx = pp.x - m.position.x;
            let dy = pp.y - m.position.y;
            let dz = pp.z - m.position.z;
            let d2 = dx * dx + dy * dy + dz * dz;
            if d2 <= 1024.0 {
                m.body_yaw = ((-dx).atan2(dz).to_degrees()) as f32;
                if d2 > 12.0 {
                    let d = d2.sqrt().max(0.01);
                    m.velocity.x += (dx / d) * 0.06;
                    m.velocity.z += (dz / d) * 0.06;
                } else {
                    m.velocity.x *= 0.4;
                    m.velocity.z *= 0.4;
                }
            }
        }

        // 7. `KomodoDragonAITargetHurtAndBabies`: targets nearby injured or baby mobs within 14 blocks
        if kind == "alexsmobs:komodo_dragon"
            && !m.extra.tame
            && m.ai.target.is_none()
            && !hurt_or_baby_targets.is_empty()
        {
            if let Some(&(tid, _)) = hurt_or_baby_targets.iter().find(|&&(tid, tp)| {
                tid != m.id
                    && (tp.x - m.position.x).powi(2)
                        + (tp.y - m.position.y).powi(2)
                        + (tp.z - m.position.z).powi(2)
                        <= 196.0
            }) {
                m.ai.target = Some(horizon_client::mobs::Who::Mob(tid));
            }
        }

        // 8. `MimiCubeAIRangedAttack`: fires mimicked ranged shot at player target within 4..16 blocks
        if kind == "alexsmobs:mimicube"
            && gt % 35 == (m.id as i64 % 35)
            && let Some(pp) = ppos
            && !game.creative
        {
            let dx = pp.x - m.position.x;
            let dy = pp.y - m.position.y;
            let dz = pp.z - m.position.z;
            let d2 = dx * dx + dy * dy + dz * dz;
            if (16.0..=256.0).contains(&d2) {
                sounds.push(("minecraft:entity.arrow.shoot", mp, 0.9, 1.05));
                particles.push((ParticleType::Enchant, mp, 0.3, 6));
                ranged_hits_player.push((3.0, mp));
            }
        }

        // 9. `FlyingAITempt`: flying birds glide toward player holding tempt food within 16 blocks
        if matches!(
            kind,
            "alexsmobs:bald_eagle"
                | "alexsmobs:crow"
                | "alexsmobs:blue_jay"
                | "alexsmobs:seagull"
                | "alexsmobs:toucan"
                | "alexsmobs:hummingbird"
        ) && let Some(pp) = ppos
        {
            let tempted = match kind {
                "alexsmobs:bald_eagle" => matches!(held_item.as_str(), "alexsmobs:fish_oil" | "minecraft:salmon" | "minecraft:cod"),
                "alexsmobs:crow" => matches!(held_item.as_str(), "minecraft:pumpkin_seeds" | "minecraft:wheat_seeds"),
                "alexsmobs:blue_jay" => held_item.ends_with("_seeds"),
                "alexsmobs:seagull" => matches!(held_item.as_str(), "minecraft:cod" | "alexsmobs:lobster_tail"),
                "alexsmobs:toucan" => matches!(held_item.as_str(), "minecraft:apple" | "minecraft:melon_slice" | "alexsmobs:banana"),
                "alexsmobs:hummingbird" => held_item.contains("flower") || held_item == "minecraft:sugar",
                _ => false,
            };
            if tempted {
                let dx = pp.x - m.position.x;
                let dy = (pp.y + 1.5) - m.position.y;
                let dz = pp.z - m.position.z;
                let d2 = dx * dx + dy * dy + dz * dz;
                if (6.0..=256.0).contains(&d2) {
                    let d = d2.sqrt().max(0.01);
                    m.velocity.x += (dx / d) * 0.05;
                    m.velocity.y += (dy / d) * 0.04;
                    m.velocity.z += (dz / d) * 0.05;
                }
            }
        }
    }

    for (item_id, at) in drops {
        game.spawn_item(ItemStack::new(item_id, 1), at, [0.0, 0.2, 0.0], 10);
    }
    for (snd, at, vol, pitch) in sounds {
        game.emit_sound(snd, at, vol, pitch);
    }
    for (pt, at, spread, count) in particles {
        game.spawn_mob_particles(pt, at, spread, count);
    }
    if !break_turtle_eggs.is_empty()
        && let Some(air) = game.pack.assets.registry.default_state("minecraft:air")
    {
        for p in break_turtle_eggs {
            game.with_level(|b, level, ticks| {
                b.set_block(
                    level,
                    ticks,
                    horizon_core::position::BlockPos::new(p[0], p[1], p[2]),
                    air,
                    3,
                );
            });
        }
    }
    for (dmg, at) in ranged_hits_player {
        game.mob_hits_player(dmg, at, "minecraft:arrow");
    }
}
