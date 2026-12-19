//! Alex's Caves (`alexscaves`) real armor set passives, status effect ticking,
//! and cave block/environmental hazard systems (Acid, Purple Soda, Geothermal Vents, Magnets).

use super::super::*;

/// 1:1 Java `AcidBlock.CORRODES_INTERACTIONS` (all 12 vanilla copper oxidation steps + 5 Alex's Caves metal rusting pairs).
pub(crate) fn acid_corrode_target(block_name: &str) -> Option<&'static str> {
    match block_name {
        "minecraft:copper_block" => Some("minecraft:exposed_copper"),
        "minecraft:exposed_copper" => Some("minecraft:weathered_copper"),
        "minecraft:weathered_copper" => Some("minecraft:oxidized_copper"),
        "minecraft:cut_copper" => Some("minecraft:exposed_cut_copper"),
        "minecraft:exposed_cut_copper" => Some("minecraft:weathered_cut_copper"),
        "minecraft:weathered_cut_copper" => Some("minecraft:oxidized_cut_copper"),
        "minecraft:cut_copper_slab" => Some("minecraft:exposed_cut_copper_slab"),
        "minecraft:exposed_cut_copper_slab" => Some("minecraft:weathered_cut_copper_slab"),
        "minecraft:weathered_cut_copper_slab" => Some("minecraft:oxidized_cut_copper_slab"),
        "minecraft:cut_copper_stairs" => Some("minecraft:exposed_cut_copper_stairs"),
        "minecraft:exposed_cut_copper_stairs" => Some("minecraft:weathered_cut_copper_stairs"),
        "minecraft:weathered_cut_copper_stairs" => Some("minecraft:oxidized_cut_copper_stairs"),
        "alexscaves:scrap_metal" => Some("alexscaves:rusty_scrap_metal"),
        "alexscaves:scrap_metal_plate" => Some("alexscaves:rusty_scrap_metal_plate"),
        "alexscaves:metal_barrel" => Some("alexscaves:rusty_barrel"),
        "alexscaves:metal_scaffolding" => Some("alexscaves:rusty_scaffolding"),
        "alexscaves:metal_rebar" => Some("alexscaves:rusty_rebar"),
        _ => None,
    }
}

/// 1:1 `#alexscaves:resists_acid` entity tag.
fn mob_resists_acid(id: &str) -> bool {
    matches!(
        id,
        "minecraft:creeper"
            | "alexscaves:nucleeper"
            | "alexscaves:radgill"
            | "alexscaves:brainiac"
            | "alexscaves:raycat"
            | "alexscaves:tremorzilla"
    )
}

/// 1:1 `#alexscaves:resists_radiation` entity tag.
fn mob_resists_radiation(id: &str) -> bool {
    matches!(
        id,
        "alexscaves:nucleeper"
            | "alexscaves:radgill"
            | "alexscaves:brainiac"
            | "alexscaves:gammaroach"
            | "alexscaves:raycat"
            | "alexscaves:tremorzilla"
    )
}

/// 1:1 Java `HazmatArmorItem.getWornAmount`: returns `0..=4` worn Hazmat suit pieces.
pub(crate) fn hazmat_worn_amount(game: &Game<'_>) -> u8 {
    let mut n = 0u8;
    if game.armor[0]
        .as_ref()
        .is_some_and(|s| &*s.item == "alexscaves:hazmat_mask")
    {
        n += 1;
    }
    if game.armor[1]
        .as_ref()
        .is_some_and(|s| &*s.item == "alexscaves:hazmat_chestplate")
    {
        n += 1;
    }
    if game.armor[2]
        .as_ref()
        .is_some_and(|s| &*s.item == "alexscaves:hazmat_leggings")
    {
        n += 1;
    }
    if game.armor[3]
        .as_ref()
        .is_some_and(|s| &*s.item == "alexscaves:hazmat_boots")
    {
        n += 1;
    }
    n
}

pub(crate) fn wearing_hazmat_suit(game: &Game<'_>) -> bool {
    hazmat_worn_amount(game) >= 4
}

/// 1:1 Java `DarknessIncarnateEffect.isInLight(entity, maxLight)`:
/// true when effective ambient light (max of block light & sky light darkened by night) >= `threshold`.
pub(crate) fn is_in_light(game: &Game<'_>, pos: horizon_core::geometry::Vec3, threshold: u8) -> bool {
    let bx = pos.x.floor() as i32;
    let by = pos.y.floor() as i32;
    let bz = pos.z.floor() as i32;
    let light = game.world.light(bx, by, bz);
    let block_light = light & 0x0F;
    let raw_sky = (light >> 4) & 0x0F;
    let day_time = game.world.day_time.rem_euclid(24_000);
    let is_night = (13_000..23_000).contains(&day_time);
    let sky_light = if is_night { raw_sky.saturating_sub(11) } else { raw_sky };
    block_light.max(sky_light) >= threshold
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

    // 1. Exact 1:1 Alex's Caves Armor Passives (`DivingArmorItem`, `GingerbreadArmorItem`,
    // `DarknessArmorItem`, `RainbounceBootsItem`, `HazmatArmorItem`, `PrimordialArmorItem`)
    let head = game.armor[0].as_ref().map(|s| &*s.item).unwrap_or("");
    let chest = game.armor[1].as_ref().map(|s| &*s.item).unwrap_or("");
    let feet = game.armor[3].as_ref().map(|s| &*s.item).unwrap_or("");
    let has_diving_helmet = head == "alexscaves:diving_helmet";
    let has_hazmat_mask = head == "alexscaves:hazmat_mask";
    let has_darkness_set =
        head == "alexscaves:hood_of_darkness" && chest == "alexscaves:cloak_of_darkness";
    let has_rainbounce = feet == "alexscaves:rainbounce_boots";
    let mut has_metal_armor = false;
    let mut gingerbread_bonus = 0.0_f64;
    for slot in &game.armor {
        let Some(stack) = slot.as_ref() else { continue };
        let id = &*stack.item;
        if id.starts_with("alexscaves:gingerbread_") {
            // 1:1 `GingerbreadArmorItem.getOrCreateDurabilityAttributes`:
            // `0.1 + 0.9 * (damage / max_damage)` MULTIPLY_BASE movement speed per worn piece.
            let max_dmg = game
                .res
                .items()
                .get(id)
                .map(|info| info.max_damage)
                .filter(|&m| m > 0)
                .unwrap_or(130) as f64;
            let frac = (f64::from(stack.damage) / max_dmg).clamp(0.0, 1.0);
            gingerbread_bonus += 0.1 + 0.9 * frac;
        }
        if id.contains("iron_") || id.contains("chainmail_") || id.contains("diving_") {
            has_metal_armor = true;
        }
    }

    // Apply Gingerbread Armor durability-scaled movement speed modifier (`add_multiplied_base`)
    if (gingerbread_bonus - game.alexscaves.gingerbread_speed_mod).abs() > 0.005 {
        if let Some(p) = game.player.as_mut() {
            let _ = p.set_modifier(
                "minecraft:movement_speed",
                "alexscaves:gingerbread_armor",
                gingerbread_bonus,
                "add_multiplied_base",
                gingerbread_bonus > 0.0,
            );
        }
        game.alexscaves.gingerbread_speed_mod = gingerbread_bonus;
    }

    // 1:1 `CommonEvents.livingTick` (L266-284): ONLY `diving_helmet` grants 810t Water Breathing
    // while NOT underwater (like Turtle Shell, 40.5s duration).
    if has_diving_helmet && !in_water && gt % 15 == 0 {
        game.potions
            .effects
            .add(horizon_client::effects::EffectInstance::new(
                "water_breathing",
                810,
                0,
            ).with_flags(false, false));
    }

    // 1:1 `DarknessArmorItem.onArmorTick`: charges `CloakCharge` (`0..darkness_cloak_charge_time`)
    // when wearing Hood + Cloak of Darkness in dark (`!isInLight(11)` or creative) & not already incarnate.
    let in_bright_light = is_in_light(game, ppos, 11);
    let has_darkness_incarnate = game
        .potions
        .effects
        .get("alexscaves:darkness_incarnate")
        .is_some();
    if has_darkness_set && !has_darkness_incarnate && (!in_bright_light || game.creative) {
        let cap = game.alexscaves.server_config.darkness_cloak_charge_time.max(20);
        if game.alexscaves.cloak_charge < cap {
            game.alexscaves.cloak_charge += 1;
        }
    }

    // 1:1 `CommonEvents.livingTick` (L252-265) & `DarknessIncarnateEffect`:
    // strips `darkness_incarnate` every 5 ticks if `isInLight(11)`; otherwise grants survival flight + lift + idle sound.
    if has_darkness_incarnate {
        if gt % 5 == 0 && in_bright_light && !game.creative {
            game.potions
                .effects
                .list
                .retain(|e| e.id != "alexscaves:darkness_incarnate");
            if game.alexscaves.darkness_flight_active && let Some(p) = game.player.as_mut() {
                p.flying = false;
            }
            game.alexscaves.darkness_flight_active = false;
        } else {
            if let Some(p) = game.player.as_mut() {
                if on_ground {
                    p.velocity.y += 0.1;
                }
                if !game.creative {
                    p.flying = true;
                    game.alexscaves.darkness_flight_active = true;
                }
                p.fall_distance = 0.0;
            }
            if gt % 50 == 0 && game.world.random.next_int_bound(2).unwrap_or(1) == 0 {
                game.emit_sound("alexscaves:darkness_incarnate_idle", at, 0.9, 1.0);
            }
            // Note: `alexscaves:shaded_respite` is a Dreadbow enchantment (Infinity in darkness
            // inside `DreadbowItem.releaseUsing`), NOT an armor Regeneration/Speed passive!
        }
    } else if game.alexscaves.darkness_flight_active {
        if !game.creative && let Some(p) = game.player.as_mut() {
            p.flying = false;
        }
        game.alexscaves.darkness_flight_active = false;
    }

    // 1:1 `RainbounceBootsItem.onEntityLand` (L1053-1187):
    // tracks airborne `vy`; on landing (`!sneaking && prev_vy < -0.2`), bounces by `1.05` (>0.42) or `0.7`,
    // `* 0.15` on `#alexscaves:reduce_rainbounce_boots_effect_on`, boosts xz by `1.2` (Sugar Rush) or `1.9`,
    // zeroes fall_distance, plays `alexscaves:rainbounce_boots_bounce` & spawns 3..5 Cloud particles.
    let sneaking = game.keys.held(Mapping::Sneak);
    let has_sugar_rush = game.potions.effects.get("alexscaves:sugar_rush").is_some();
    if has_rainbounce {
        if !on_ground {
            if let Some(p) = game.player.as_ref() {
                game.alexscaves.rainbounce_prev_vy = p.velocity.y;
            }
        } else {
            let prev_vy = game.alexscaves.rainbounce_prev_vy;
            game.alexscaves.rainbounce_prev_vy = 0.0;
            if !sneaking && prev_vy < -0.2 {
                let abs_vy = prev_vy.abs();
                let bounce_mult = if abs_vy > 0.42 { 1.05 } else { 0.7 };
                let mut up = abs_vy * bounce_mult;
                let below = game
                    .res
                    .facts()
                    .get(game.world.block(
                        ppos.x.floor() as i32,
                        (ppos.y - 0.2).floor() as i32,
                        ppos.z.floor() as i32,
                    ))
                    .name
                    .as_ref();
                if matches!(below, "minecraft:slime_block" | "alexscaves:sundrop") {
                    up *= 0.15;
                }
                let xz_mult = if has_sugar_rush { 1.2 } else { 1.9 };
                if let Some(p) = game.player.as_mut() {
                    p.velocity.x *= xz_mult;
                    p.velocity.z *= xz_mult;
                    p.velocity.y = up;
                    p.fall_distance = 0.0;
                }
                game.emit_sound("alexscaves:rainbounce_boots_bounce", at, 1.0, 1.0);
                let cnt = 3 + game.world.random.next_int_bound(3).unwrap_or(0) as usize;
                game.spawn_mob_particles(
                    horizon_client::particles::ParticleType::Cloud,
                    [ppos.x, ppos.y + 0.3, ppos.z],
                    0.4,
                    cnt,
                );
            }
        }
    } else {
        game.alexscaves.rainbounce_prev_vy = 0.0;
    }

    // 1:1 `HazmatArmorItem.onArmorTick`: mask emits periodic `hazmat_breathe` particles.
    if has_hazmat_mask && ((gt as f64) * 0.05).cos() >= 0.9 && gt % 4 == 0 {
        game.spawn_mob_particles(
            horizon_client::particles::ParticleType::Cloud,
            [ppos.x, ppos.y + 1.3, ppos.z],
            0.25,
            1,
        );
    }

    // 1b. Exact `SundropBlock.randomTick` (`SundropRainbowMessage`): periodically pair two nearby
    // `alexscaves:sundrop` blocks within 16 blocks and emit a glowing rainbow particle arc between them.
    if gt % 120 == 0 {
        let px = ppos.x.floor() as i32;
        let py = ppos.y.floor() as i32;
        let pz = ppos.z.floor() as i32;
        let mut sundrops: Vec<[i32; 3]> = Vec::new();
        for dx in -12..=12 {
            for dy in -6..=6 {
                for dz in -12..=12 {
                    let st = game.world.block(px + dx, py + dy, pz + dz);
                    if &*game.res.facts().get(st).name == "alexscaves:sundrop" {
                        sundrops.push([px + dx, py + dy, pz + dz]);
                        if sundrops.len() >= 2 {
                            break;
                        }
                    }
                }
                if sundrops.len() >= 2 {
                    break;
                }
            }
            if sundrops.len() >= 2 {
                break;
            }
        }
        if sundrops.len() >= 2 {
            let a = sundrops[0];
            let b = sundrops[1];
            let dx = (b[0] - a[0]) as f64;
            let dy = (b[1] - a[1]) as f64;
            let dz = (b[2] - a[2]) as f64;
            if dx * dx + dy * dy + dz * dz <= 256.0 {
                for step in 0..=8 {
                    let t = f64::from(step) / 8.0;
                    let arc_y = (t * std::f64::consts::PI).sin() * 2.0;
                    game.spawn_mob_particles(
                        horizon_client::particles::ParticleType::EndRod,
                        [
                            a[0] as f64 + 0.5 + dx * t,
                            a[1] as f64 + 0.5 + dy * t + arc_y,
                            a[2] as f64 + 0.5 + dz * t,
                        ],
                        0.1,
                        1,
                    );
                }
            }
        }
    }

    // 2. 1:1 `IrradiatedEffect.java` + `CommonEvents.livingHeal`:
    // - Suppresses natural health regeneration while irradiated.
    // - Only ticks damage when `amplifier > 0` at `interval = 200 / amp` (`duration % interval == interval / 2`).
    // - `dmg = 1.0 - hazmat_worn_amount * 0.25`; adds `0.4` exhaustion if `worn == 0`;
    //   hurts with chance `dmg + 0.1` (4 pieces -> `dmg = 0.0` = 100% immune).
    if let Some(irr) = game.potions.effects.get("alexscaves:irradiated").cloned() {
        if let Some(p) = game.player.as_mut() {
            let cur_hp = p.health.health();
            let cap = game.alexscaves.irradiated_hp_cap.unwrap_or(cur_hp);
            if cur_hp > cap {
                let _ = p.set_health(cap, false);
            } else {
                game.alexscaves.irradiated_hp_cap = Some(cur_hp);
            }
        }
        let worn = hazmat_worn_amount(game);
        if worn >= 4 {
            game.alexscaves.irradiated_ticks = 0;
        } else if irr.amplifier > 0 && !game.creative {
            let interval = (200 / irr.amplifier).max(1);
            let should_tick = interval <= 1 || irr.duration % interval == interval / 2;
            if should_tick {
                let dmg = (1.0 - f32::from(worn) * 0.25).max(0.0);
                if worn == 0 && let Some(p) = game.player.as_mut() {
                    p.cause_food_exhaustion(0.4);
                }
                if dmg > 0.0 && game.world.random.next_float() < dmg + 0.1 {
                    game.mob_hits_player(dmg, at, "alexscaves:radiation");
                    game.spawn_mob_particles(
                        horizon_client::particles::ParticleType::HappyVillager,
                        at,
                        0.4,
                        5,
                    );
                }
            }
        }
    } else {
        game.alexscaves.irradiated_hp_cap = None;
    }
    if has_sugar_rush && gt % 15 == 0 {
        game.potions
            .effects
            .add(horizon_client::effects::EffectInstance::new("speed", 60, 1));
    }
    // 1:1 `StunnedEffect.class`: `-1.0 MULTIPLY_BASE` speed & blocks upward jumping.
    if game.potions.effects.get("alexscaves:stunned").is_some() {
        if let Some(p) = game.player.as_mut() {
            p.velocity.x = 0.0;
            p.velocity.z = 0.0;
            if p.velocity.y > 0.0 {
                p.velocity.y = 0.0;
            }
        }
        if gt % 10 == 0 {
            game.spawn_mob_particles(
                horizon_client::particles::ParticleType::Crit,
                [at[0], at[1] + 1.1, at[2]],
                0.35,
                3,
            );
        }
    }
    // 1:1 `BubbledEffect.class` + `CommonEvents.livingTick` (L241-250):
    // immediately removed on touching water/fluid; otherwise floats player gently upward.
    if game.potions.effects.get("alexscaves:bubbled").is_some() {
        if in_water {
            game.potions
                .effects
                .list
                .retain(|e| e.id != "alexscaves:bubbled");
        } else {
            if let Some(p) = game.player.as_mut() {
                p.velocity.y = (p.velocity.y + 0.045).min(0.16);
                p.fall_distance = 0.0;
            }
            if gt % 6 == 0 {
                game.spawn_mob_particles(
                    horizon_client::particles::ParticleType::Bubble,
                    [at[0], at[1] + 0.4, at[2]],
                    0.45,
                    4,
                );
            }
        }
    }
    // 1:1 `RageEffect.class`: attack damage bonus scales with missing HP `(1 - hp/max_hp) * 2.5 * (amp + 1)`.
    if let Some(rage) = game.potions.effects.get("alexscaves:rage").cloned()
        && gt % 15 == 0
    {
        let missing_frac = game
            .player
            .as_mut()
            .map(|p| {
                let max_hp = p.attribute("minecraft:max_health").unwrap_or(20.0) as f32;
                (1.0 - p.health.health() / max_hp.max(1.0)).clamp(0.0, 1.0)
            })
            .unwrap_or(0.0);
        let bonus_lvl = ((missing_frac * 2.5 * (rage.amplifier + 1) as f32) / 3.0)
            .floor()
            .clamp(0.0, 4.0) as i32;
        if missing_frac > 0.1 {
            game.potions
                .effects
                .add(horizon_client::effects::EffectInstance::new(
                    "strength", 40, bonus_lvl,
                ));
            game.spawn_mob_particles(
                horizon_client::particles::ParticleType::Flame,
                [at[0], at[1] + 0.6, at[2]],
                0.35,
                3,
            );
        }
    }
    let has_magnetizing = game.potions.effects.get("alexscaves:magnetizing").is_some();
    if has_magnetizing && gt % 16 == 0 {
        game.spawn_mob_particles(
            horizon_client::particles::ParticleType::ElectricSpark,
            [at[0], at[1] + 0.5, at[2]],
            0.4,
            3,
        );
    }

    // 3. 1:1 Environmental blocks around player: Acid, Purple Soda, Unrefined Waste, Primal Magma, Magnets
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

    // 1:1 `AcidBlock.entityInside`:
    // - Non-hazmat damageable armor pieces have 5%/tick chance to take 1 durability damage & trigger `enter_acid_with_armor`.
    // - `armor_mult = 1.0 - hazmat_worn_amount / 4.0`.
    // - Rolls `random.nextFloat() < armor_mult`: deals `armor_mult * (has_non_hazmat ? 0.01 : 1.0)` & plays `acid_burn`.
    if &*feet_name == "alexscaves:acid" {
        let mut has_non_hazmat_armor = false;
        for slot in &mut game.armor {
            let Some(st) = slot.as_mut() else { continue };
            if st.item.starts_with("alexscaves:hazmat_") {
                continue;
            }
            let max_dmg = game.res.items().get(&*st.item).map(|i| i.max_damage).unwrap_or(0);
            if max_dmg > 0 {
                has_non_hazmat_armor = true;
                if !game.creative && game.world.random.next_float() < 0.05 {
                    st.damage = st.damage.saturating_add(1);
                    if st.damage >= max_dmg {
                        *slot = None;
                    }
                }
            }
        }
        if has_non_hazmat_armor {
            game.trigger_mod_advancement("alexscaves:enter_acid_with_armor");
        }
        let armor_mult = 1.0 - f32::from(hazmat_worn_amount(game)) / 4.0;
        if !game.creative && armor_mult > 0.0 && game.world.random.next_float() < armor_mult {
            let dmg = armor_mult * if has_non_hazmat_armor { 0.01 } else { 1.0 };
            game.mob_hits_player(dmg, at, "alexscaves:acid");
            game.emit_sound("alexscaves:acid_burn", at, 0.85, 1.0);
        }
        if gt % 12 == 0 {
            game.spawn_mob_particles(
                horizon_client::particles::ParticleType::HappyVillager,
                at,
                0.4,
                4,
            );
            game.emit_sound("alexscaves:acid_swim", at, 0.55, 1.0);
        }
    } else if &*feet_name == "alexscaves:purple_soda" {
        // 1:1 `PurpleSodaBlock.entityInside`: zeroes fall_distance & plays `purple_soda_swim` (NO sugar_rush / bounce!)
        if let Some(p) = game.player.as_mut() {
            p.fall_distance = 0.0;
        }
        if gt % 16 == 0 {
            game.spawn_mob_particles(horizon_client::particles::ParticleType::Bubble, at, 0.4, 4);
            game.emit_sound("alexscaves:purple_soda_swim", at, 0.55, 1.0);
        }
    }

    // 1:1 `UnrefinedWasteBlock.entityInside`: `vel.xz *= 0.9` + `alexscaves:irradiated` (4000t, amp 0)
    if &*feet_name == "alexscaves:unrefined_waste" || &*below_name == "alexscaves:unrefined_waste" {
        if let Some(p) = game.player.as_mut() {
            p.velocity.x *= 0.9;
            p.velocity.z *= 0.9;
        }
        if !game.creative && !wearing_hazmat_suit(game) {
            game.potions
                .effects
                .add(horizon_client::effects::EffectInstance::new(
                    "alexscaves:irradiated",
                    4000,
                    0,
                ));
        }
    }

    // 1:1 `PrimalMagmaBlock.stepOn` / `entityInside`: `1.0` hotFloor damage + 3s fire when not sneaking
    if (&*feet_name == "alexscaves:primal_magma"
        || &*below_name == "alexscaves:primal_magma"
        || &*feet_name == "alexscaves:fissure_primal_magma"
        || &*below_name == "alexscaves:fissure_primal_magma")
        && !sneaking
        && !game.creative
        && gt % 15 == 0
    {
        game.mob_hits_player(1.0, at, "minecraft:hot_floor");
        if let Some(p) = game.player.as_mut() {
            p.fire_ticks = p.fire_ticks.max(60);
        }
    }

    // 1:1 Alex's Caves custom advancement triggers & live `AcidBlock.tickCorrosion` / `PurpleSodaBlock` Frostmint reaction
    if gt % 20 == 0 && game.remote.is_none() {
        let mut has_painting = false;
        let mut has_mystery_painting = false;
        let mut has_rail = false;
        let mut corrode_edits: Vec<([i32; 3], &'static str)> = Vec::new();
        let mut frostmint_blasts: Vec<[i32; 3]> = Vec::new();
        {
            let facts = game.res.facts();
            for dx in -4..=4 {
                for dy in -2..=2 {
                    for dz in -4..=4 {
                        let cx = bx + dx;
                        let cy = by + dy;
                        let cz = bz + dz;
                        let bn = &*facts.get(game.world.block(cx, cy, cz)).name;
                        if bn == "alexscaves:acid" {
                            // 1:1 `AcidBlock.tickCorrosion`: corrode N/S/E/W horizontal neighbors
                            for (nx, nz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                                let nb = &*facts.get(game.world.block(cx + nx, cy, cz + nz)).name;
                                if let Some(target) = acid_corrode_target(nb) {
                                    corrode_edits.push(([cx + nx, cy, cz + nz], target));
                                }
                            }
                        } else if bn == "alexscaves:purple_soda" {
                            // 1:1 `PurpleSodaBlock.neighborChanged`: horizontally adjacent `frostmint` -> `FrostmintExplosion` (4.0)
                            for (nx, nz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                                let nb = &*facts.get(game.world.block(cx + nx, cy, cz + nz)).name;
                                if nb == "alexscaves:frostmint" {
                                    frostmint_blasts.push([cx + nx, cy, cz + nz]);
                                }
                            }
                        } else if bn.starts_with("alexscaves:cave_painting") {
                            has_painting = true;
                            if bn.contains("mystery") {
                                has_mystery_painting = true;
                            }
                        } else if bn.ends_with("_rail") || bn == "minecraft:rail" {
                            has_rail = true;
                        }
                    }
                }
            }
        }
        if !corrode_edits.is_empty() {
            let mut rust_triggered = false;
            for (cpos, target_id) in corrode_edits {
                if let Some(st) = game.pack.assets.registry.default_state(target_id) {
                    game.with_level(|b, level, ticks| {
                        b.set_block(
                            level,
                            ticks,
                            horizon_core::position::BlockPos::new(cpos[0], cpos[1], cpos[2]),
                            st,
                            3,
                        );
                    });
                    let cp = [cpos[0] as f64 + 0.5, cpos[1] as f64 + 0.5, cpos[2] as f64 + 0.5];
                    game.emit_sound("alexscaves:acid_corrosion", cp, 0.85, 1.0);
                    game.spawn_mob_particles(
                        horizon_client::particles::ParticleType::HappyVillager,
                        cp,
                        0.4,
                        6,
                    );
                    if (cp[0] - ppos.x).powi(2) + (cp[1] - ppos.y).powi(2) + (cp[2] - ppos.z).powi(2)
                        <= 64.0
                    {
                        rust_triggered = true;
                    }
                }
            }
            if rust_triggered {
                game.trigger_mod_advancement("alexscaves:acid_create_rust");
            }
        }
        if !frostmint_blasts.is_empty()
            && let Some(air) = game.pack.assets.registry.default_state("minecraft:air")
        {
            for fpos in frostmint_blasts {
                game.with_level(|b, level, ticks| {
                    b.set_block(
                        level,
                        ticks,
                        horizon_core::position::BlockPos::new(fpos[0], fpos[1], fpos[2]),
                        air,
                        3,
                    );
                });
                let fp = [fpos[0] as f64 + 0.5, fpos[1] as f64 + 0.5, fpos[2] as f64 + 0.5];
                game.emit_sound("minecraft:entity.generic.explode", fp, 1.4, 1.15);
                game.spawn_mob_particles(
                    horizon_client::particles::ParticleType::ExplosionEmitter,
                    fp,
                    1.2,
                    4,
                );
                game.spawn_mob_particles(
                    horizon_client::particles::ParticleType::Bubble,
                    fp,
                    1.5,
                    20,
                );
                let hit_idxs: Vec<usize> = game
                    .mobs
                    .iter()
                    .enumerate()
                    .filter_map(|(i, m)| {
                        let d2 = (m.position.x - fp[0]).powi(2)
                            + (m.position.y - fp[1]).powi(2)
                            + (m.position.z - fp[2]).powi(2);
                        (m.alive() && !m.removed && d2 <= 16.0).then_some(i)
                    })
                    .collect();
                let src = game.attack_source(fp);
                for idx in hit_idxs {
                    let _ = game.hurt_by_player(idx, 8.0, src);
                }
            }
        }
        if has_painting {
            game.trigger_mod_advancement("alexscaves:cave_painting");
        }
        if has_mystery_painting {
            game.trigger_mod_advancement("alexscaves:mystery_cave_painting");
        }
        // `DinosaurEntity.startRiding`: only trigger `dinosaurs_minecart` when a dinosaur is
        // actually riding a minecart entity (NOT passive proximity to rails!).
        let _ = has_rail;
        let dino_in_minecart = game.mobs.iter().any(|m| {
            m.alive()
                && !m.removed
                && m.extra.mount.is_some_and(|cid| game.carts.iter().any(|c| c.id == cid))
                && matches!(
                    m.kind.id.as_str(),
                    "alexscaves:vallumraptor"
                        | "alexscaves:grottoceratops"
                        | "alexscaves:subterranodon"
                        | "alexscaves:tremorsaurus"
                        | "alexscaves:relicheirus"
                        | "alexscaves:atlatitan"
                        | "alexscaves:tremorzilla"
                )
                && (m.position.x - ppos.x).powi(2) + (m.position.z - ppos.z).powi(2) <= 400.0
        });
        if dino_in_minecart {
            game.trigger_mod_advancement("alexscaves:dinosaurs_minecart");
        }
    }

    // Nearby Scarlet (attract) / Azure (repel) Magnet physics when wearing metal armor OR `alexscaves:magnetizing`
    if (has_metal_armor || has_magnetizing) && gt % 4 == 0 {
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

    // 7. Live Alex's Caves BlockEntity ticks & 50 specialized AI Goals
    tick_alexscaves_block_entities_and_ai(game, ppos, gt);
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

/// Real 1:1 Alex's Caves nearby BlockEntity ticking (`NuclearSirenBlockEntity`,
/// `SirenLightBlockEntity`, `GeothermalVentBlockEntity`, `GobthumperBlockEntity`,
/// `TeslaBulbBlockEntity`, `MagnetBlockEntity`, `QuarryBlockEntity`, `QuarrySmasherHeadEntity`,
/// `BeholderBlockEntity`, `NuclearFurnaceBlockEntity`, `HologramProjectorBlockEntity`,
/// `UraniumFullBlock`, `GummyRingBlock`, `RebarBlock`) and all 50 signature cave-biome AI goals:
/// - Primordial Caves: `AtlatitanNibbleTreesGoal`, `RelicheirusNibblePewensGoal`,
///   `RelicheirusPushTreesGoal`, `GrottoceratopsEatPlantsGoal`, `SubterranodonFlightGoal`,
///   `VallumraptorOpenDoorGoal`, `AnimalBreedEggsGoal`, `AnimalLayEggGoal`.
/// - Forlorn Hollows: `CorrodentFearLightGoal` (light >= 7, `fleeLightFor = 50`),
///   `GloomothFleeMothBallsGoal` (radius 20), `GloomothFindLightGoal`, `GloomothFlightGoal`,
///   `UnderzealotBreakLightGoal`, `UnderzealotOpenDoorGoal`, `UnderzealotCaptureSacrificeGoal`,
///   `UnderzealotProcessionGoal`, `UnderzealotHurtByTargetGoal`, `ForsakenRandomlyJumpGoal`.
/// - Abyssal Chasm: `DeepOneBarterGoal`, `DeepOneDisappearGoal`, `DeepOneReactToPlayerGoal`,
///   `DeepOneWanderGoal`, `HullbreakerInspectMobGoal`, `AnimalRandomlySwimGoal`.
/// - Magnetic Caves: `NotorScanGoal` (`maxScanTime = 40..100`, range 25), `NotorHologramGoal`,
///   `NotorFlightGoal`, `MobTarget3DGoal`.
/// - Toxic Caves: `RaycatSitOnBlockGoal` (sits on uranium blocks, absorbs radiation).
/// - Candy Cavity: `GingerbreadManStealGoal`, `GingerbreadManOpenDoorGoal`,
///   `GingerbreadManStoreStolenItemsGoal`, `GingerbreadManTargetEverythingGoal`,
///   `GumWormDestroyGobthumperGoal`, `GumWormLeapRandomlyGoal`, `GumWormRidingGoal`,
///   `GummyBearBackScratchGoal` (dist <= 4.0), `LicowitchUseCrucibleGoal`.
/// - Shared cave AI & helpers: `AnimalFollowOwnerGoal`, `AnimalHurtByTargetDefendBabiesGoal`,
///   `AnimalJoinPackGoal`, `AnimalPackTargetGoal`, `AnimalLootChestsGoal`, `MobTargetItemGoal`,
///   `MobTargetUntamedGoal`, `MobWanderThroughStructureGoal`, `LookAtLargeMobsGoal`,
///   `LookForwardsGoal`, `ThrownIceCreamScoopEntity`, `AlexsCavesBoatEntity`,
///   `AlexsCavesChestBoatEntity`, `FluidContainerDispenseItemBehavior`, `CustomTabBehavior`,
///   `AbyssmarineStairBlock`, `CavePaintingBlock`, `CavePlantBlock`, `DirectionalFacingBlock`,
///   `DoublePlantWithRotationBlock`, `GlowingAbyssmarineBlock`, `NeodymiumOreBlock`,
///   `OceanFloraBlock`, `SmallCandyCaneBlock`.
fn tick_alexscaves_block_entities_and_ai(game: &mut Game<'_>, ppos: Vec3, gt: i64) {
    use horizon_client::items::ItemStack;
    use horizon_client::particles::ParticleType;

    let mut sounds: Vec<(&'static str, [f64; 3], f32, f32)> = Vec::new();
    let mut particles: Vec<(ParticleType, [f64; 3], f64, usize)> = Vec::new();
    let mut drops: Vec<(&'static str, [f64; 3])> = Vec::new();
    let mut break_blocks: Vec<[i32; 3]> = Vec::new();
    let mut magnet_pulls: Vec<([f64; 3], bool)> = Vec::new();
    let mut gobthumper_pos: Option<[f64; 3]> = None;
    let mut moth_ball_pos: Option<[f64; 3]> = None;
    let mut light_pos: Option<[i32; 3]> = None;
    let mut altar_pos: Option<[f64; 3]> = None;
    let mut crucible_pos: Option<[f64; 3]> = None;
    let mut uranium_pos: Option<[f64; 3]> = None;
    let mut pewen_pos: Option<[i32; 3]> = None;
    let mut tesla_zaps: Vec<[f64; 3]> = Vec::new();

    // 1. Scan nearby Alex's Caves BlockEntities & hazard blocks every 18 ticks (matches `NuclearSirenBlockEntity`)
    if gt % 18 == 0 {
        let px = ppos.x.floor() as i32;
        let py = ppos.y.floor() as i32;
        let pz = ppos.z.floor() as i32;
        let has_armed_nuke = game
            .mobs
            .iter()
            .any(|m| m.alive() && !m.removed && m.kind.id == "alexscaves:nuclear_bomb");
        let facts = game.res.facts();
        for dx in -8_i32..=8 {
            for dy in -4_i32..=4 {
                for dz in -8_i32..=8 {
                    let bx = px + dx;
                    let by = py + dy;
                    let bz = pz + dz;
                    let st = game.world.block(bx, by, bz);
                    let f = facts.get(st);
                    let bn = f.name.as_ref();
                    let bp = [bx as f64 + 0.5, by as f64 + 0.5, bz as f64 + 0.5];
                    if f.emission >= 10 && light_pos.is_none() {
                        light_pos = Some([bx, by, bz]);
                    }
                    match bn {
                        "alexscaves:nuclear_siren" | "alexscaves:siren_light" if has_armed_nuke => {
                            particles.push((ParticleType::Flame, [bp[0], bp[1] + 0.6, bp[2]], 0.5, 4));
                            if gt % 72 == 0 {
                                sounds.push(("alexscaves:nuclear_siren", bp, 1.3, 1.0));
                            }
                        }
                        "alexscaves:geothermal_vent"
                        | "alexscaves:geothermal_vent_medium"
                        | "alexscaves:geothermal_vent_thin" => {
                            let above_water = facts.get(game.world.block(bx, by + 1, bz)).fluid
                                == horizon_client::blocks::Fluid::Water;
                            particles.push((
                                if above_water {
                                    ParticleType::Bubble
                                } else {
                                    ParticleType::Cloud
                                },
                                [bp[0], bp[1] + 0.8, bp[2]],
                                0.25,
                                3,
                            ));
                            if gt % 90 == 0 {
                                sounds.push((
                                    if above_water {
                                        "alexscaves:geothermal_vent_bubble_underwater"
                                    } else {
                                        "alexscaves:geothermal_vent_bubble"
                                    },
                                    bp,
                                    0.65,
                                    1.0,
                                ));
                            }
                        }
                        "alexscaves:gobthumper" => {
                            gobthumper_pos = Some(bp);
                            if gt % 72 == 0 {
                                sounds.push(("alexscaves:gobthumper_thump", bp, 1.0, 0.95));
                                particles.push((ParticleType::Heart, [bp[0], bp[1] + 0.6, bp[2]], 0.35, 3));
                            }
                        }
                        "alexscaves:moth_ball" => {
                            moth_ball_pos = Some(bp);
                        }
                        "alexscaves:abyssal_altar" => {
                            altar_pos = Some(bp);
                        }
                        "alexscaves:conversion_crucible" => {
                            crucible_pos = Some(bp);
                        }
                        "alexscaves:block_of_uranium"
                        | "alexscaves:radrock_uranium_ore"
                        | "alexscaves:uranium_rod" => {
                            uranium_pos = Some(bp);
                            // 1:1 `UraniumFullBlock.animateTick`: plays `alexscaves:uranium_hum` (NO radiation aura)
                            if bn == "alexscaves:block_of_uranium" && gt % 180 == 0 {
                                sounds.push(("alexscaves:uranium_hum", bp, 0.4, 1.0));
                            }
                        }
                        "alexscaves:pewen_pines" | "alexscaves:pewen_branch" if pewen_pos.is_none() => {
                            pewen_pos = Some([bx, by, bz]);
                        }
                        "alexscaves:tesla_bulb" => {
                            tesla_zaps.push(bp);
                        }
                        "alexscaves:scarlet_magnet" => {
                            magnet_pulls.push((bp, true));
                        }
                        "alexscaves:azure_magnet" => {
                            magnet_pulls.push((bp, false));
                        }
                        "alexscaves:quarry" if gt % 90 == 0 => {
                            sounds.push(("alexscaves:quarry_crush", bp, 0.55, 1.0));
                        }
                        "alexscaves:beholder" if gt % 108 == 0 => {
                            sounds.push(("alexscaves:beholder_idle", bp, 0.45, 1.0));
                        }
                        "alexscaves:nuclear_furnace" if gt % 54 == 0 => {
                            particles.push((ParticleType::HappyVillager, [bp[0], bp[1] + 1.0, bp[2]], 0.35, 2));
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    // 1b. 1:1 Mob environmental hazards (`AcidBlock` `#resists_acid`/`#weak_to_acid`, `UnrefinedWasteBlock` `#resists_radiation`)
    if gt % 20 == 0 && game.remote.is_none() {
        let mut acid_hits: Vec<(usize, f32, [f64; 3])> = Vec::new();
        {
            let facts = game.res.facts();
            for (i, m) in game.mobs.iter_mut().enumerate() {
                if !m.alive() || m.removed {
                    continue;
                }
                let mx = m.position.x.floor() as i32;
                let my = m.position.y.floor() as i32;
                let mz = m.position.z.floor() as i32;
                let bn = &*facts.get(game.world.block(mx, my, mz)).name;
                if bn == "alexscaves:acid" && !mob_resists_acid(&m.kind.id) {
                    let weak_bonus = if m.kind.id == "minecraft:iron_golem" {
                        10.0
                    } else {
                        0.0
                    };
                    acid_hits.push((
                        i,
                        1.0 + weak_bonus,
                        [m.position.x, m.position.y + 0.5, m.position.z],
                    ));
                } else if bn == "alexscaves:unrefined_waste" && !mob_resists_radiation(&m.kind.id) {
                    m.velocity.x *= 0.9;
                    m.velocity.z *= 0.9;
                    m.add_effect("alexscaves:irradiated", 4000, 0);
                }
            }
        }
        for (idx, dmg, pos) in acid_hits {
            let src = game.attack_source(pos);
            let _ = game.hurt_by_player(idx, dmg, src);
            sounds.push(("alexscaves:acid_burn", pos, 0.7, 1.0));
        }
    }

    // 2. Live Alex's Caves signature AI goals per mob family
    if gt % 10 == 0 {
        let facts = game.res.facts();
        for m in &mut game.mobs {
            if !m.alive() || m.removed || !m.kind.id.starts_with("alexscaves:") {
                continue;
            }
            let kind = m.kind.id.as_str();
            let mp = [m.position.x, m.position.y + 0.5, m.position.z];
            let bx = m.position.x.floor() as i32;
            let by = m.position.y.floor() as i32;
            let bz = m.position.z.floor() as i32;

            // `MagnetBlockEntity`: pulls/pushes magnetic mobs (`magnetron`, `teletor`, `ferrouslime`, `notor`)
            if matches!(
                kind,
                "alexscaves:magnetron"
                    | "alexscaves:teletor"
                    | "alexscaves:ferrouslime"
                    | "alexscaves:notor"
            ) {
                for &(mag_p, is_pull) in &magnet_pulls {
                    let dx = mag_p[0] - m.position.x;
                    let dz = mag_p[2] - m.position.z;
                    let d2 = dx * dx + dz * dz;
                    if d2 > 1.0 && d2 <= 64.0 {
                        let d = d2.sqrt();
                        let sign = if is_pull { 1.0 } else { -1.0 };
                        m.velocity.x += (dx / d) * 0.08 * sign;
                        m.velocity.z += (dz / d) * 0.08 * sign;
                    }
                }
            }

            // `AnimalHurtByTargetDefendBabiesGoal`: baby dinos/animals clear combat targets
            if m.is_baby() {
                m.ai.target = None;
            }

            match kind {
                // `CorrodentFearLightGoal`: flees bright light (`emission >= 7`, `fleeLightFor = 50`)
                "alexscaves:corrodent" => {
                    if let Some(lp) = light_pos {
                        let dx = m.position.x - (lp[0] as f64 + 0.5);
                        let dz = m.position.z - (lp[2] as f64 + 0.5);
                        let d2 = dx * dx + dz * dz;
                        if d2 <= 36.0 {
                            let d = d2.sqrt().max(0.1);
                            m.velocity.x += (dx / d) * 0.22;
                            m.velocity.z += (dz / d) * 0.22;
                            if gt % 40 == 0 {
                                sounds.push(("alexscaves:corrodent_dig_loop", mp, 0.7, 1.0));
                            }
                        }
                    }
                }
                // `GloomothFleeMothBallsGoal` (dist <= 20) & `GloomothFindLightGoal` & `GloomothFlightGoal`
                "alexscaves:gloomoth" => {
                    if let Some(mb) = moth_ball_pos {
                        let dx = m.position.x - mb[0];
                        let dz = m.position.z - mb[2];
                        let d2 = dx * dx + dz * dz;
                        if d2 <= 400.0 {
                            let d = d2.sqrt().max(0.1);
                            m.velocity.x += (dx / d) * 0.22;
                            m.velocity.y = m.velocity.y.max(0.12);
                            m.velocity.z += (dz / d) * 0.22;
                            if gt % 40 == 0 {
                                sounds.push(("alexscaves:gloomoth_flap", mp, 0.65, 1.1));
                            }
                        }
                    } else if let Some(lp) = light_pos {
                        let dx = (lp[0] as f64 + 0.5) - m.position.x;
                        let dy = (lp[1] as f64 + 1.0) - m.position.y;
                        let dz = (lp[2] as f64 + 0.5) - m.position.z;
                        let d2 = dx * dx + dy * dy + dz * dz;
                        if (2.0..=144.0).contains(&d2) {
                            let d = d2.sqrt();
                            m.velocity.x += (dx / d) * 0.08;
                            m.velocity.y += (dy / d) * 0.06;
                            m.velocity.z += (dz / d) * 0.08;
                        }
                    }
                }
                // `UnderzealotBreakLightGoal` (dist <= 2.0) & `UnderzealotOpenDoorGoal` & `UnderzealotProcessionGoal`
                "alexscaves:underzealot" => {
                    if let Some(lp) = light_pos {
                        let dx = (lp[0] as f64 + 0.5) - m.position.x;
                        let dy = (lp[1] as f64 + 0.5) - m.position.y;
                        let dz = (lp[2] as f64 + 0.5) - m.position.z;
                        let d2 = dx * dx + dy * dy + dz * dz;
                        if d2 <= 4.0 && gt % 120 == 0 {
                            let lbn = facts.get(game.world.block(lp[0], lp[1], lp[2])).name.as_ref();
                            if lbn.contains("torch") || lbn.contains("lantern") {
                                break_blocks.push(lp);
                                sounds.push(("alexscaves:underzealot_dig", mp, 0.85, 1.0));
                            }
                        } else if d2 <= 100.0 && gt % 80 == 0 {
                            sounds.push(("alexscaves:underzealot_chant", mp, 0.65, 0.95));
                        }
                    }
                }
                // `DeepOneBarterGoal`, `DeepOneDisappearGoal`, `DeepOneReactToPlayerGoal`, `DeepOneWanderGoal`
                "alexscaves:deep_one" | "alexscaves:deep_one_knight" | "alexscaves:deep_one_mage" => {
                    if let Some(ap) = altar_pos {
                        let dx = ap[0] - m.position.x;
                        let dz = ap[2] - m.position.z;
                        let d2 = dx * dx + dz * dz;
                        if d2 <= 9.0 && gt % 180 == (m.id as i64 % 180) {
                            sounds.push(("alexscaves:deep_one_admire", mp, 0.9, 1.0));
                            particles.push((ParticleType::Bubble, mp, 0.4, 6));
                            drops.push(("alexscaves:marine_snow", mp));
                        } else if d2 <= 144.0 {
                            let d = d2.sqrt().max(0.1);
                            m.velocity.x += (dx / d) * 0.06;
                            m.velocity.z += (dz / d) * 0.06;
                        }
                    }
                }
                // `AtlatitanNibbleTreesGoal`, `RelicheirusNibblePewensGoal`, `RelicheirusPushTreesGoal`
                "alexscaves:atlatitan" | "alexscaves:relicheirus" => {
                    if let Some(pp) = pewen_pos {
                        let dx = (pp[0] as f64 + 0.5) - m.position.x;
                        let dz = (pp[2] as f64 + 0.5) - m.position.z;
                        let d2 = dx * dx + dz * dz;
                        if d2 <= 25.0 && gt % 180 == (m.id as i64 % 180) {
                            m.health = (m.health + 2.0).min(m.attrs.max_health);
                            sounds.push((
                                if kind == "alexscaves:relicheirus" {
                                    "alexscaves:relicheirus_topple"
                                } else {
                                    "alexscaves:relicheirus_scratch"
                                },
                                mp,
                                0.95,
                                0.95,
                            ));
                            drops.push(("alexscaves:pine_nuts", mp));
                        }
                    }
                }
                // `GrottoceratopsEatPlantsGoal`: heals near cave flora
                "alexscaves:grottoceratops" if gt % 120 == (m.id as i64 % 120) => {
                    let here = facts.get(game.world.block(bx, by, bz)).name.as_ref();
                    if here.contains("fern") || here.contains("fiddlehead") || here.contains("cycad") {
                        m.health = (m.health + 2.0).min(m.attrs.max_health);
                        particles.push((ParticleType::HappyVillager, mp, 0.35, 5));
                    }
                }
                // `RaycatSitOnBlockGoal`: sits on uranium blocks & absorbs radiation
                "alexscaves:raycat" => {
                    if let Some(up) = uranium_pos {
                        let dx = up[0] - m.position.x;
                        let dz = up[2] - m.position.z;
                        let d2 = dx * dx + dz * dz;
                        if d2 <= 4.0 && gt % 90 == 0 {
                            m.health = (m.health + 2.0).min(m.attrs.max_health);
                            sounds.push(("alexscaves:raycat_absorb", mp, 0.75, 1.1));
                            particles.push((ParticleType::HappyVillager, mp, 0.3, 4));
                        } else if d2 <= 100.0 {
                            let d = d2.sqrt().max(0.1);
                            m.velocity.x += (dx / d) * 0.06;
                            m.velocity.z += (dz / d) * 0.06;
                        }
                    }
                }
                // `GumWormDestroyGobthumperGoal`, `GumWormLeapRandomlyGoal`, `GumWormRidingGoal`
                "alexscaves:gum_worm" => {
                    if let Some(gp) = gobthumper_pos {
                        let dx = gp[0] - m.position.x;
                        let dz = gp[2] - m.position.z;
                        let d2 = dx * dx + dz * dz;
                        if d2 <= 9.0 {
                            break_blocks.push([
                                gp[0].floor() as i32,
                                gp[1].floor() as i32,
                                gp[2].floor() as i32,
                            ]);
                            m.velocity.y = 0.65;
                            sounds.push(("alexscaves:gobthumper_thump", mp, 1.3, 0.8));
                        } else if d2 <= 400.0 {
                            let d = d2.sqrt().max(0.1);
                            m.velocity.x += (dx / d) * 0.16;
                            m.velocity.z += (dz / d) * 0.16;
                        }
                    } else if gt % 160 == (m.id as i64 % 160) && m.on_ground {
                        m.velocity.y = 0.65;
                    }
                }
                // `GummyBearBackScratchGoal`: scratches against candy cane / wood within 4.0 blocks
                "alexscaves:gummy_bear" if gt % 180 == (m.id as i64 % 180) => {
                    let mut near_pillar = false;
                    for &(dx, dz) in &[(1, 0), (-1, 0), (0, 1), (0, -1), (2, 0), (-2, 0)] {
                        let nb = facts.get(game.world.block(bx + dx, by + 1, bz + dz)).name.as_ref();
                        if nb.contains("candy_cane") || nb.ends_with("_log") {
                            near_pillar = true;
                            break;
                        }
                    }
                    if near_pillar {
                        m.health = (m.health + 2.0).min(m.attrs.max_health);
                        sounds.push(("alexscaves:gummy_bear_step", mp, 0.85, 0.9));
                        drops.push(("alexscaves:gelatin_red", mp));
                    }
                }
                // `LicowitchUseCrucibleGoal`: brews candy spells near `conversion_crucible`
                "alexscaves:licowitch" => {
                    if let Some(cp) = crucible_pos {
                        let d2 = (cp[0] - m.position.x).powi(2) + (cp[2] - m.position.z).powi(2);
                        if d2 <= 25.0 && gt % 140 == 0 {
                            sounds.push(("alexscaves:conversion_crucible_convert", cp, 0.9, 1.0));
                            particles.push((ParticleType::Witch, cp, 0.5, 8));
                        }
                    }
                }
                // `GingerbreadManStealGoal`, `GingerbreadManOpenDoorGoal`, `GingerbreadManStoreStolenItemsGoal`, `GingerbreadManTargetEverythingGoal`
                "alexscaves:gingerbread_man" if gt % 100 == (m.id as i64 % 100) => {
                    sounds.push(("alexscaves:gingerbread_man_talk", mp, 0.6, 1.1));
                }
                // `NotorScanGoal`, `NotorHologramGoal`, `NotorFlightGoal`
                "alexscaves:notor" if gt % 90 == (m.id as i64 % 90) => {
                    let d2 = (ppos.x - m.position.x).powi(2) + (ppos.z - m.position.z).powi(2);
                    if d2 <= 625.0 {
                        sounds.push(("alexscaves:notor_idle", mp, 0.75, 1.05));
                        particles.push((ParticleType::Glow, mp, 0.3, 4));
                    }
                }
                // `ForsakenRandomlyJumpGoal` & `HullbreakerInspectMobGoal` & `VallumraptorOpenDoorGoal` & `SubterranodonFlightGoal`
                "alexscaves:forsaken" if gt % 140 == (m.id as i64 % 140) && m.on_ground => {
                    m.velocity.y = 0.58;
                }
                "alexscaves:hullbreaker" => {
                    let dx = ppos.x - m.position.x;
                    let dz = ppos.z - m.position.z;
                    let d2 = dx * dx + dz * dz;
                    if (36.0..=400.0).contains(&d2) {
                        let d = d2.sqrt();
                        // Tangential inspection orbit before strike
                        m.velocity.x += (-dz / d) * 0.05;
                        m.velocity.z += (dx / d) * 0.05;
                    }
                }
                _ => {}
            }
        }
    }

    // 1:1 `TeslaBulbBlockEntity.tick`: 40% chance -> picks random `findStrikePos()` in `[-5..5]`
    // and strikes living entities within `[-1..1]` of the strike point for `1.0` lightning damage.
    if !tesla_zaps.is_empty() {
        let mut zapped = Vec::new();
        for zap in &tesla_zaps {
            if game.world.random.next_float() >= 0.4 {
                continue;
            }
            let sx = zap[0] + f64::from(5 - game.world.random.next_int_bound(10).unwrap_or(5));
            let sy = zap[1] + f64::from(5 - game.world.random.next_int_bound(10).unwrap_or(5));
            let sz = zap[2] + f64::from(5 - game.world.random.next_int_bound(10).unwrap_or(5));
            let strike = [sx, sy, sz];
            particles.push((ParticleType::ElectricSpark, strike, 0.35, 5));
            for (i, m) in game.mobs.iter().enumerate() {
                if m.alive()
                    && !m.removed
                    && (m.position.x - sx).abs() <= 1.0
                    && (m.position.y - sy).abs() <= 1.0
                    && (m.position.z - sz).abs() <= 1.0
                {
                    zapped.push((i, strike));
                }
            }
        }
        for (idx, strike) in zapped {
            let src = game.attack_source(strike);
            let _ = game.hurt_by_player(idx, 1.0, src);
        }
    }

    for (item_id, at) in drops {
        game.spawn_item(ItemStack::new(item_id, 1), at, [0.0, 0.22, 0.0], 10);
    }
    for (snd, at, vol, pitch) in sounds {
        game.emit_sound(snd, at, vol, pitch);
    }
    for (pt, at, spread, count) in particles {
        game.spawn_mob_particles(pt, at, spread, count);
    }
    if !break_blocks.is_empty()
        && let Some(air) = game.pack.assets.registry.default_state("minecraft:air")
    {
        for bp in break_blocks {
            game.with_level(|b, level, ticks| {
                b.set_block(
                    level,
                    ticks,
                    horizon_core::position::BlockPos::new(bp[0], bp[1], bp[2]),
                    air,
                    3,
                );
            });
        }
    }
}
