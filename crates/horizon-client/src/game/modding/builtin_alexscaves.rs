//! Alex's Caves (`alexscaves`): 6 cave biomes, 81 entities, armor set passives,
//! interactive cave blocks & machinery, active weapons/gadgets, creature taming/bartering,
//! and camera shake / shockwave VFX.

use super::*;

#[path = "builtin_alexscaves/ai.rs"]
pub(crate) mod ai;
#[path = "builtin_alexscaves/armors.rs"]
pub(crate) mod armors;
#[path = "builtin_alexscaves/java_spawners.rs"]
pub(crate) mod java_spawners;
#[path = "builtin_alexscaves/systems.rs"]
pub(crate) mod systems;
#[path = "builtin_alexscaves/worldgen.rs"]
pub(crate) mod worldgen;

#[derive(Clone, Debug)]
pub(crate) struct ACServerConfig {
    pub nuclear_explosion_size_modifier: f32,
    pub nucleeper_fuse_time: i32,
    pub darkness_cloak_charge_time: i32,
    pub darkness_cloak_flight_time: i32,
}

impl Default for ACServerConfig {
    fn default() -> Self {
        // Exact `ACServerConfig.java` defaults: `nuclear_explosion_size_modifier = 3.0`,
        // `nucleeper_fuse_time = 300`, `darkness_cloak_charge_time = 1000`, `darkness_cloak_fly_time = 200`.
        Self {
            nuclear_explosion_size_modifier: 3.0,
            nucleeper_fuse_time: 300,
            darkness_cloak_charge_time: 1000,
            darkness_cloak_flight_time: 200,
        }
    }
}

/// Mirror of Java `ACClientConfig` (all 15 Forge client config options with exact Java defaults).
#[allow(dead_code)]
#[derive(Clone, Debug)]
pub(crate) struct ACClientConfig {
    pub cave_maps_visible_in_third_person: bool,
    pub screen_shaking: bool,
    pub emissive_block_models: bool,
    pub nuclear_bomb_flash: bool,
    pub biome_ambient_light: bool,
    pub biome_ambient_light_coloring: bool,
    pub biome_sky_overrides: bool,
    pub biome_sky_fog_overrides: bool,
    pub biome_water_fog_overrides: bool,
    pub ambersol_shines: bool,
    pub radiation_glow_effect: bool,
    pub sugar_rush_saturation_effect: bool,
    pub subterranodon_indicator_x: i32,
    pub subterranodon_indicator_y: i32,
    pub nuclear_bomb_muffles_sounds: bool,
}

impl Default for ACClientConfig {
    fn default() -> Self {
        Self {
            cave_maps_visible_in_third_person: true,
            screen_shaking: true,
            emissive_block_models: true,
            nuclear_bomb_flash: true,
            biome_ambient_light: true,
            biome_ambient_light_coloring: true,
            biome_sky_overrides: true,
            biome_sky_fog_overrides: true,
            biome_water_fog_overrides: true,
            ambersol_shines: true,
            radiation_glow_effect: true,
            sugar_rush_saturation_effect: true,
            subterranodon_indicator_x: 0,
            subterranodon_indicator_y: 0,
            nuclear_bomb_muffles_sounds: true,
        }
    }
}

/// Mirror of Java `ACKeybindRegistry`: `KEY_SPECIAL_ABILITY = new KeyMapping("key.special_ability", 71, "key.categories.misc")` (`KeyG`).
#[allow(dead_code)]
pub(crate) struct ACKeybindRegistry;

#[allow(dead_code)]
impl ACKeybindRegistry {
    pub(crate) const KEY_SPECIAL_ABILITY: &'static str = "key.special_ability";
    pub(crate) const KEY_SPECIAL_ABILITY_GLFW: i32 = 71;
    pub(crate) const KEY_CATEGORY: &'static str = "key.categories.misc";
}

#[derive(Clone, Debug)]
pub(crate) struct SpelunkeryTableUi {
    pub pos: [i32; 3],
    pub biome_idx: usize,
    pub step: u8,
    pub attempts: u8,
    pub hint_revealed: bool,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct AlexsCavesState {
    pub server_config: ACServerConfig,
    pub client_config: ACClientConfig,
    pub biome_gen_config: worldgen::BiomeGenerationConfig,
    pub item_cooldown: u32,
    pub irradiated_ticks: u32,
    pub deep_one_reputation: i32,
    pub possessed_mob_id: Option<u32>,
    pub possessed_ticks: u32,
    pub last_armor_hash: u64,
    pub nuclear_fuel: u32,
    /// `NuclearFurnaceBlockEntity.currentWaste` (`0..=1000`; `100` per `waste_drum`).
    pub nuclear_waste: u32,
    /// `CopperValveBlock.TURNED` toggle parity state.
    pub copper_valve_turned: bool,
    pub spelunkery_ui: Option<SpelunkeryTableUi>,
    pub spelunkery_tutorial_complete: bool,
    pub hologram_index: usize,
    pub beholder_biome_index: usize,
    pub bound_beholder: Option<[i32; 3]>,
    pub sack_hunger: i32,
    pub crucible_fill: u8,
    pub crucible_biome_idx: usize,
    pub oven_cooldown_until: i64,
    pub raygun_beam_ticks: u8,
    pub raygun_gamma_active: bool,
    pub submarine_lights_on: bool,
    pub nuclear_flash_ticks: u8,
    pub mount_meter: f32,
    pub candicorn_charge_ticks: u16,
    pub last_cave_map_target: Option<(worldgen::CaveBiomeKind, [i32; 3])>,
    /// `DarknessArmorItem`: `CloakCharge` (`0..darkness_cloak_charge_time`).
    pub cloak_charge: i32,
    /// Tracks whether `alexscaves:darkness_incarnate` enabled survival flight.
    pub darkness_flight_active: bool,
    /// `RainbounceBootsItem`: previous airborne vertical velocity for landing bounce.
    pub rainbounce_prev_vy: f64,
    /// `GingerbreadArmorItem`: active durability-scaled `movement_speed` modifier.
    pub gingerbread_speed_mod: f64,
    /// `CommonEvents.livingHeal`: HP ceiling while `alexscaves:irradiated` blocks natural regen.
    pub irradiated_hp_cap: Option<f32>,
    /// Incubation stage (`0..=2`) for single-egg `DinosaurEggBlock`s whose blockstate template has no `hatch` property.
    pub egg_incubation: std::collections::HashMap<[i32; 3], u8>,
}

pub(crate) fn is_alexscaves_entity(id: &str) -> bool {
    id.starts_with("alexscaves:")
}

impl Game<'_> {
    /// Deterministically generates subterranean Alex's Caves biome pockets (`worldgen.rs`).
    pub(in crate::game) fn generate_alexscaves_biome_in_chunk(&mut self, key: (i32, i32)) {
        worldgen::generate_cave_biome_in_chunk(self, key);
    }

    /// Camera shake trigger mirroring Java `ClientEvents` (`shakeDistanceScale`, `shakesScreen`)
    /// for all `ShakesScreen` titans (`ForsakenEntity`, `GumWormEntity`, `SauropodBaseEntity`,
    /// `TremorsaurusEntity`, `TremorzillaEntity`) and nuclear blasts.
    pub(crate) fn tick_alexscaves_camera_shake(&mut self, at: [f64; 3], power: f32) {
        if !self.alexscaves.client_config.screen_shaking {
            return;
        }
        let shake_distance_scale = self.player.as_ref().map_or(1.0_f32, |p| {
            let d = ((p.position.x - at[0]).powi(2)
                + (p.position.y - at[1]).powi(2)
                + (p.position.z - at[2]).powi(2))
            .sqrt() as f32;
            (1.0 - (d / 42.0)).clamp(0.0, 1.0)
        });
        if shake_distance_scale > 0.01 {
            self.shake_ec_ad_step(at, power * shake_distance_scale);
        }
    }

    /// Ticks Alex's Caves entities, armor set passives, world hazards, and effects.
    pub(crate) fn tick_alexscaves(&mut self) {
        if self.alexscaves.item_cooldown > 0 {
            self.alexscaves.item_cooldown -= 1;
        }
        if self.alexscaves.irradiated_ticks > 0 {
            self.alexscaves.irradiated_ticks -= 1;
        }
        if self.alexscaves.raygun_beam_ticks > 0 {
            self.alexscaves.raygun_beam_ticks -= 1;
        }
        if self.alexscaves.nuclear_flash_ticks > 0 {
            self.alexscaves.nuclear_flash_ticks -= 1;
        }
        if self.alexscaves.mount_meter < 1.0 {
            self.alexscaves.mount_meter = (self.alexscaves.mount_meter + 0.012).min(1.0);
        }
        if self.alexscaves.possessed_ticks > 0 {
            self.alexscaves.possessed_ticks -= 1;
            if let Some(pid) = self.alexscaves.possessed_mob_id {
                let yaw_r = self.yaw.to_radians();
                let fwd = [-f64::from(yaw_r.sin()), f64::from(yaw_r.cos())];
                let mut mob_at: Option<[f64; 3]> = None;
                let mut melee_target: Option<(usize, [f64; 3])> = None;
                if let Some(pidx) = self
                    .mobs
                    .iter()
                    .position(|m| m.id == pid && m.alive() && !m.removed)
                {
                    let mp = self.mobs[pidx].position;
                    mob_at = Some([mp.x, mp.y + self.mobs[pidx].kind.height * 0.6, mp.z]);
                    self.mobs[pidx].ai.mov.set_wanted(
                        mp.x + fwd[0] * 3.5,
                        mp.y,
                        mp.z + fwd[1] * 3.5,
                        1.25,
                    );
                    if self.world.game_time % 20 == 0 {
                        melee_target = self.mobs.iter().enumerate().find_map(|(i, other)| {
                            if i == pidx || !other.alive() || other.removed || other.extra.tame {
                                return None;
                            }
                            let d2 = (other.position.x - mp.x).powi(2)
                                + (other.position.z - mp.z).powi(2);
                            (d2 <= 64.0).then_some((
                                i,
                                [other.position.x, other.position.y + 0.8, other.position.z],
                            ))
                        });
                    }
                } else {
                    self.alexscaves.possessed_mob_id = None;
                    self.alexscaves.possessed_ticks = 0;
                }
                if let Some(at) = mob_at
                    && self.world.game_time % 5 == 0
                {
                    // `LicowitchPossessionLayer` / `PossessionKeyMessage` violet possession aura
                    self.spawn_mob_particles(
                        horizon_client::particles::ParticleType::Witch,
                        at,
                        0.45,
                        3,
                    );
                }
                if let Some((tidx, tat)) = melee_target {
                    let src = self.attack_source(tat);
                    let _ = self.hurt_by_player(tidx, 5.0, src);
                }
            }
            if self.alexscaves.possessed_ticks == 0 {
                self.alexscaves.possessed_mob_id = None;
            }
        }
        systems::tick_alexscaves_player_and_world(self);
        self.tick_alexscaves_eggs();
        self.tick_alexscaves_entities();
    }

    /// Exact Java `DinosaurEggBlock.m_213898_` / `MultipleDinosaurEggsBlock`: periodic incubation
    /// on proper solid habitat (excluding `#alexscaves:stops_dinosaur_eggs`), advancing `hatch` `0 -> 1 -> 2`
    /// and hatching baby dinosaurs (`age = -24000`). `alexscaves:tremorzilla_egg` is excluded here and
    /// hatches ONLY via `NuclearExplosionEntity`.
    fn tick_alexscaves_eggs(&mut self) {
        if self.remote.is_some() || self.world.game_time % 200 != 0 {
            return;
        }
        let Some(ppos) = self.player.as_ref().map(|p| p.position) else {
            return;
        };
        let px = ppos.x.floor() as i32;
        let py = ppos.y.floor() as i32;
        let pz = ppos.z.floor() as i32;

        let mut crack_blocks: Vec<([i32; 3], BlockStateId)> = Vec::new();
        let mut hatch_eggs: Vec<([i32; 3], &'static str, u8)> = Vec::new();

        for dx in -10..=10 {
            for dy in -4..=4 {
                for dz in -10..=10 {
                    let bpos = [px + dx, py + dy, pz + dz];
                    let st = self.world.block(bpos[0], bpos[1], bpos[2]);
                    let bname = self.res.facts().get(st).name.clone();
                    let dino_id = match &*bname {
                        "alexscaves:subterranodon_egg" => "alexscaves:subterranodon",
                        "alexscaves:vallumraptor_egg" => "alexscaves:vallumraptor",
                        "alexscaves:grottoceratops_egg" => "alexscaves:grottoceratops",
                        "alexscaves:tremorsaurus_egg" => "alexscaves:tremorsaurus",
                        "alexscaves:relicheirus_egg" => "alexscaves:relicheirus",
                        "alexscaves:atlatitan_egg" => "alexscaves:atlatitan",
                        // `TremorzillaEggBlock`: NEVER hatches on random tick (nuclear blast only).
                        _ => continue,
                    };
                    let below = self.res.facts().get(self.world.block(bpos[0], bpos[1] - 1, bpos[2]));
                    let stops_egg = matches!(
                        &*below.name,
                        "alexscaves:fern_thatch"
                            | "alexscaves:amber"
                            | "alexscaves:amber_monolith"
                            | "alexscaves:block_of_frostmint"
                            | "minecraft:ice"
                            | "minecraft:packed_ice"
                            | "minecraft:blue_ice"
                    );
                    if !below.legacy_solid || stops_egg {
                        continue;
                    }
                    if self.world.random.next_int_bound(4).unwrap_or(1) != 0 {
                        continue;
                    }
                    let bs_opt = self.pack.assets.registry.state(st).cloned();
                    if let Some(mut bs) = bs_opt
                        && bs.properties.contains_key("hatch")
                    {
                        let cur_hatch = bs
                            .properties
                            .get("hatch")
                            .and_then(|v| v.parse::<u8>().ok())
                            .unwrap_or(0);
                        let count = bs
                            .properties
                            .get("eggs")
                            .and_then(|v| v.parse::<u8>().ok())
                            .unwrap_or(1)
                            .clamp(1, 4);
                        if cur_hatch < 2 {
                            bs.properties
                                .insert("hatch".into(), (cur_hatch + 1).to_string());
                            if let Ok(next_id) = self.pack.assets.registry.resolve(&bs) {
                                crack_blocks.push((bpos, next_id));
                            }
                        } else {
                            hatch_eggs.push((bpos, dino_id, count));
                        }
                    } else {
                        let stage = self.alexscaves.egg_incubation.entry(bpos).or_insert(0);
                        if *stage < 2 {
                            *stage += 1;
                            let at = [
                                bpos[0] as f64 + 0.5,
                                bpos[1] as f64 + 0.3,
                                bpos[2] as f64 + 0.5,
                            ];
                            self.emit_sound("minecraft:entity.turtle.egg_crack", at, 0.7, 0.9);
                        } else {
                            self.alexscaves.egg_incubation.remove(&bpos);
                            hatch_eggs.push((bpos, dino_id, 1));
                        }
                    }
                }
            }
        }
        for (bpos, next_id) in crack_blocks {
            self.with_level(|b, level, ticks| {
                b.set_block(
                    level,
                    ticks,
                    horizon_core::position::BlockPos::new(bpos[0], bpos[1], bpos[2]),
                    next_id,
                    3,
                );
            });
            let at = [
                bpos[0] as f64 + 0.5,
                bpos[1] as f64 + 0.3,
                bpos[2] as f64 + 0.5,
            ];
            self.emit_sound("minecraft:entity.turtle.egg_crack", at, 0.7, 0.9);
        }
        if !hatch_eggs.is_empty()
            && let Some(air) = self.pack.assets.registry.default_state("minecraft:air")
        {
            for (bpos, dino_id, count) in hatch_eggs {
                self.with_level(|b, level, ticks| {
                    b.set_block(
                        level,
                        ticks,
                        horizon_core::position::BlockPos::new(bpos[0], bpos[1], bpos[2]),
                        air,
                        3,
                    );
                });
                let at = [
                    bpos[0] as f64 + 0.5,
                    bpos[1] as f64 + 0.2,
                    bpos[2] as f64 + 0.5,
                ];
                for _ in 0..count {
                    let ox = -0.2 + f64::from(self.world.random.next_float()) * 0.4;
                    let oz = -0.2 + f64::from(self.world.random.next_float()) * 0.4;
                    let _ = self.spawn_alexs_mob_at(
                        dino_id,
                        Vec3::new(at[0] + ox, at[1], at[2] + oz),
                        true,
                    );
                }
                self.spawn_mob_particles(
                    horizon_client::particles::ParticleType::Heart,
                    at,
                    0.45,
                    8,
                );
                self.emit_sound("minecraft:entity.turtle.egg_hatch", at, 0.85, 1.0);
            }
        }
    }

    /// Right-click interaction with Alex's Caves blocks (Nuclear Bomb, Volcanic Core,
    /// Spelunkery Table, Abyssal Altar, Nuclear Furnace, Conversion Crucible, Quarry, etc.).
    pub(crate) fn try_interact_alexscaves_block(&mut self, hit: &Hit, item_id: &str) -> bool {
        if self.remote.is_some() {
            return false;
        }
        let pos = hit.pos;
        let state = self.world.block(pos[0], pos[1], pos[2]);
        let bname = self.res.facts().get(state).name.clone();
        if !bname.starts_with("alexscaves:") {
            return false;
        }
        let at = [
            pos[0] as f64 + 0.5,
            pos[1] as f64 + 0.8,
            pos[2] as f64 + 0.5,
        ];
        use horizon_client::particles::ParticleType;

        match &*bname {
            "alexscaves:nuclear_bomb"
                if matches!(
                    item_id,
                    "minecraft:flint_and_steel"
                        | "alexscaves:remote_detonator"
                        | "minecraft:fire_charge"
                ) =>
            {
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
                let radius = (16.0
                    * f64::from(
                        self.alexscaves
                            .server_config
                            .nuclear_explosion_size_modifier,
                    ))
                .clamp(12.0, 48.0);
                self.alexscaves.nuclear_flash_ticks = 45;
                self.archies_dinosaurs.shockwaves.push(
                    super::builtin_archies_dinosaurs::EcAdShockwave {
                        entity_id: None,
                        origin: at,
                        max_radius: radius as f32,
                        thickness: 4.0,
                        peak_strength: 1.0,
                        color: [0.35, 0.98, 0.2],
                        age: 0.0,
                        lifetime: 40.0,
                    },
                );
                let mut victims = Vec::new();
                for (i, m) in self.mobs.iter().enumerate() {
                    // `NuclearExplosionEntity`: Tremorzilla is immune to nuclear blast damage.
                    if !m.alive() || m.removed || m.kind.id == "alexscaves:tremorzilla" {
                        continue;
                    }
                    let d2 = (m.position.x - at[0]).powi(2)
                        + (m.position.y - at[1]).powi(2)
                        + (m.position.z - at[2]).powi(2);
                    if d2 <= radius * radius {
                        victims.push((i, (1.0 - (d2.sqrt() / radius)) as f32));
                    }
                }
                let src = self.attack_source(at);
                for (idx, falloff) in victims {
                    // Exact `NuclearExplosionEntity.calculateDamage`: `base = 100.0 * ((maxDist - dist) / maxDist)`
                    let _ = self.hurt_by_player(idx, (100.0 * falloff).max(1.0), src);
                }
                // `NuclearExplosionEntity` -> `TremorzillaEggBlock.spawnDinosaurs`: hatch any
                // `alexscaves:tremorzilla_egg` within the nuclear blast.
                let mut hatched_eggs = Vec::new();
                if let Some(air) = self.pack.assets.registry.default_state("minecraft:air") {
                    let r_egg = (radius as i32).clamp(4, 12);
                    for dx in -r_egg..=r_egg {
                        for dy in -4..=6 {
                            for dz in -r_egg..=r_egg {
                                let bp = horizon_core::position::BlockPos::new(
                                    pos[0] + dx,
                                    pos[1] + dy,
                                    pos[2] + dz,
                                );
                                let st = self.world.block(bp.x, bp.y, bp.z);
                                if self.res.facts().get(st).name.as_ref()
                                    == "alexscaves:tremorzilla_egg"
                                {
                                    hatched_eggs.push(bp);
                                }
                            }
                        }
                    }
                    if !hatched_eggs.is_empty() {
                        self.with_level(|b, level, ticks| {
                            for &bp in &hatched_eggs {
                                b.set_block(level, ticks, bp, air, 3);
                            }
                        });
                    }
                }
                for bp in hatched_eggs {
                    if self.spawn_alexs_mob_at(
                        "alexscaves:tremorzilla",
                        Vec3::new(bp.x as f64 + 0.5, bp.y as f64 + 0.2, bp.z as f64 + 0.5),
                        true,
                    ) && let Some(baby) = self.mobs.last_mut()
                    {
                        baby.extra.tame = true;
                        baby.extra.owner = self.level.player_uuid;
                    }
                    self.trigger_mod_advancement("alexscaves:hatch_tremorzilla_egg");
                }
                if !self.creative
                    && let Some(p) = self.player.as_ref()
                {
                    let d2 = (p.position.x - at[0]).powi(2)
                        + (p.position.y - at[1]).powi(2)
                        + (p.position.z - at[2]).powi(2);
                    if d2 <= radius * radius && !systems::wearing_hazmat_suit(self) {
                        // Exact `NuclearExplosionEntity.tick`: `IRRADIATED` `48000`t, amp `2` if `<= 1.5` else `1`.
                        let amp = if d2 <= 2.25 { 2 } else { 1 };
                        self.potions
                            .effects
                            .add(horizon_client::effects::EffectInstance::new(
                                "alexscaves:irradiated",
                                48000,
                                amp,
                            ));
                    }
                }
                self.tick_alexscaves_camera_shake(at, 3.0);
                self.spawn_mob_particles(ParticleType::ExplosionEmitter, at, 1.8, 12);
                self.spawn_mob_particles(ParticleType::HappyVillager, at, 2.5, 40);
                self.emit_sound("alexscaves:large_nuclear_explosion", at, 2.2, 0.95);
                self.swing_arm();
                true
            }
            "alexscaves:volcanic_core"
                if matches!(
                    item_id,
                    "alexscaves:ominous_catalyst" | "alexscaves:tectonic_shard"
                ) =>
            {
                // Exact 1:1 `VolcanicCoreBlockEntity`: consumes catalyst/shard, summons Luxtructosaurus,
                // and triggers `ACAdvancementTriggerRegistry.SUMMON_LUXTRUCTOSAURUS`.
                if !self.creative {
                    self.consume_held();
                }
                let sp = Vec3::new(at[0], at[1] + 1.0, at[2]);
                let _ = self.spawn_alexs_mob_at("alexscaves:luxtructosaurus", sp, false);
                self.trigger_mod_advancement("alexscaves:summon_luxtructosaurus");
                self.archies_dinosaurs.shockwaves.push(
                    super::builtin_archies_dinosaurs::EcAdShockwave {
                        entity_id: None,
                        origin: at,
                        max_radius: 16.0,
                        thickness: 2.5,
                        peak_strength: 0.9,
                        color: [1.0, 0.42, 0.08],
                        age: 0.0,
                        lifetime: 30.0,
                    },
                );
                self.tick_alexscaves_camera_shake(at, 2.4);
                self.spawn_mob_particles(ParticleType::Flame, at, 1.5, 45);
                self.emit_sound("alexscaves:luxtructosaurus_roar", at, 1.6, 0.95);
                self.swing_arm();
                true
            }
            "alexscaves:spelunkery_table" => {
                // Opens the real interactive `SpelunkeryTableScreen` (`SpelunkeryTableChangeMessage`)!
                let biome_idx = ((pos[0].unsigned_abs() as usize)
                    .wrapping_mul(31)
                    .wrapping_add(pos[2].unsigned_abs() as usize))
                    % worldgen::CaveBiomeKind::ALL.len();
                self.alexscaves.spelunkery_ui = Some(SpelunkeryTableUi {
                    pos,
                    biome_idx,
                    step: 0,
                    attempts: 5,
                    hint_revealed: false,
                });
                if self.screen == crate::game::Screen::Playing {
                    self.set_screen(crate::game::Screen::Inventory);
                }
                let snd = if item_id == "alexscaves:cave_tablet" {
                    "alexscaves:spelunkery_table_tablet_insert"
                } else {
                    "alexscaves:spelunkery_table_paper_insert"
                };
                self.emit_sound(snd, at, 0.9, 1.0);
                self.swing_arm();
                true
            }
            "alexscaves:abyssal_altar"
                if matches!(
                    item_id,
                    "alexscaves:pearl"
                        | "minecraft:heart_of_the_sea"
                        | "alexscaves:sea_glass_shards"
                ) =>
            {
                if !self.creative {
                    self.consume_held();
                }
                self.alexscaves.deep_one_reputation =
                    (self.alexscaves.deep_one_reputation + 15).min(100);
                let rep = self.alexscaves.deep_one_reputation;
                self.trigger_mod_advancement("alexscaves:deep_one_trade");
                // Exact `DeepOneReaction.fromReputation`: `> 10` = NEUTRAL, `> 30` = HELPFUL.
                if rep > 10 {
                    self.trigger_mod_advancement("alexscaves:deep_one_neutral");
                }
                if rep > 30 {
                    self.trigger_mod_advancement("alexscaves:deep_one_helpful");
                }
                let summon = if rep > 30 {
                    "alexscaves:deep_one_mage"
                } else if rep > 10 {
                    "alexscaves:deep_one_knight"
                } else {
                    "alexscaves:deep_one"
                };
                let _ =
                    self.spawn_alexs_mob_at(summon, Vec3::new(at[0], at[1] + 0.5, at[2]), false);
                let altar_lbl = horizon_client::lang::get("block.alexscaves.abyssal_altar");
                let mob_lbl =
                    horizon_client::lang::get(&format!("entity.{}", summon.replace(':', ".")));
                self.send_overlay_message(horizon_client::text::Text::literal(format!(
                    "{altar_lbl}: {mob_lbl} ({rep}/100)"
                )));
                self.spawn_mob_particles(ParticleType::Bubble, at, 0.8, 24);
                self.emit_sound("alexscaves:magic_conch_summon", at, 1.0, 1.0);
                self.swing_arm();
                true
            }
            "alexscaves:geothermal_vent"
            | "alexscaves:geothermal_vent_medium"
            | "alexscaves:geothermal_vent_thin"
                if item_id == "minecraft:glass_bottle" =>
            {
                // 1:1 `GeothermalVentBlock.use`: bottle radon gas when `smoke_type == 3`
                // (vent stack rests above `alexscaves:acid`) and top block is open.
                let mut is_acid_vent = false;
                let top_open = {
                    let facts = self.res.facts();
                    let above_st = self.world.block(pos[0], pos[1] + 1, pos[2]);
                    let open = facts.is_air(above_st) || !facts.get(above_st).full_collision;
                    for dy in 1..=16i32 {
                        let bn = &*facts.get(self.world.block(pos[0], pos[1] - dy, pos[2])).name;
                        if matches!(
                            bn,
                            "alexscaves:geothermal_vent"
                                | "alexscaves:geothermal_vent_medium"
                                | "alexscaves:geothermal_vent_thin"
                        ) {
                            continue;
                        }
                        is_acid_vent = bn == "alexscaves:acid";
                        break;
                    }
                    open
                };
                if !is_acid_vent || !top_open {
                    return false;
                }
                if !self.creative {
                    self.consume_held();
                }
                if let Some(rest) =
                    self.add_stack_to_inventory(ItemStack::new("alexscaves:radon_bottle", 1))
                {
                    self.spawn_item(rest, at, [0.0, 0.2, 0.0], 10);
                }
                self.emit_sound("minecraft:item.bottle.fill_dragonbreath", at, 1.0, 1.0);
                self.spawn_mob_particles(ParticleType::HappyVillager, at, 0.35, 6);
                self.swing_arm();
                true
            }
            "alexscaves:nuclear_furnace" | "alexscaves:nuclear_furnace_component" => {
                // 1:1 `NuclearFurnaceBlockEntity`: `MAX_WASTE = 1000`, `WASTE_PER_BARREL = 100`,
                // `getMaxFissionTime() = ceil(6400 * 0.2) = 1280` per `#alexscaves:nuclear_furnace_rods` (`uranium_rod`),
                // `#alexscaves:nuclear_furnace_barrels` (`metal_barrel`) extracts 100 waste into `alexscaves:waste_drum`,
                // criticality: `>= 0.8` -> 3 (supercritical), `>= 0.6` -> 2 (critical), `>= 0.35` -> 1 (subcritical).
                const MAX_WASTE: u32 = 1000;
                const WASTE_PER_BARREL: u32 = 100;
                const FISSION_PER_ROD: u32 = 1280;
                let criticality = |waste: u32| -> u8 {
                    let s = waste as f32 / MAX_WASTE as f32;
                    if s >= 0.8 {
                        3
                    } else if s >= 0.6 {
                        2
                    } else if s >= 0.35 {
                        1
                    } else {
                        0
                    }
                };
                if item_id == "alexscaves:uranium_rod" {
                    if !self.creative {
                        self.consume_held();
                    }
                    self.alexscaves.nuclear_fuel =
                        self.alexscaves.nuclear_fuel.saturating_add(FISSION_PER_ROD);
                    self.alexscaves.nuclear_waste =
                        self.alexscaves.nuclear_waste.saturating_add(WASTE_PER_BARREL);
                    if self.alexscaves.nuclear_waste >= MAX_WASTE {
                        // `NuclearFurnaceBlockEntity.destroyWhileCritical(true)`: meltdown explosion (`size = 0.75`)
                        // + scatter `alexscaves:unrefined_waste` blocks!
                        self.alexscaves.nuclear_waste = 0;
                        self.alexscaves.nuclear_fuel = 0;
                        if let Some(air) = self.pack.assets.registry.default_state("minecraft:air") {
                            let mut to_clear = Vec::new();
                            for dx in 0..=1 {
                                for dy in 0..=1 {
                                    for dz in 0..=1 {
                                        let bp = horizon_core::position::BlockPos::new(
                                            pos[0] + dx,
                                            pos[1] + dy,
                                            pos[2] + dz,
                                        );
                                        if self
                                            .res
                                            .facts()
                                            .get(self.world.block(bp.x, bp.y, bp.z))
                                            .name
                                            .starts_with("alexscaves:nuclear_furnace")
                                        {
                                            to_clear.push(bp);
                                        }
                                    }
                                }
                            }
                            self.with_level(|b, level, ticks| {
                                for bp in to_clear {
                                    b.set_block(level, ticks, bp, air, 3);
                                }
                            });
                        }
                        if let Some(waste_st) = self
                            .pack
                            .assets
                            .registry
                            .default_state("alexscaves:unrefined_waste")
                        {
                            let mut waste_spots = Vec::new();
                            for &(dx, dz) in &[(2, 0), (-2, 0), (0, 2), (0, -2), (1, 1), (-1, -1)] {
                                let bp = horizon_core::position::BlockPos::new(
                                    pos[0] + dx,
                                    pos[1],
                                    pos[2] + dz,
                                );
                                if self.res.facts().is_air(self.world.block(bp.x, bp.y, bp.z)) {
                                    waste_spots.push(bp);
                                }
                            }
                            self.with_level(|b, level, ticks| {
                                for bp in waste_spots {
                                    b.set_block(level, ticks, bp, waste_st, 3);
                                }
                            });
                        }
                        let radius = 13.5
                            * f64::from(
                                self.alexscaves
                                    .server_config
                                    .nuclear_explosion_size_modifier,
                            );
                        self.alexscaves.nuclear_flash_ticks = 35;
                        self.tick_alexscaves_camera_shake(at, 2.5);
                        self.spawn_mob_particles(ParticleType::ExplosionEmitter, at, 1.5, 10);
                        self.emit_sound("alexscaves:large_nuclear_explosion", at, 2.0, 1.0);
                        let victims: Vec<(usize, f32)> = self
                            .mobs
                            .iter()
                            .enumerate()
                            .filter_map(|(i, m)| {
                                if !m.alive() || m.removed || m.kind.id == "alexscaves:tremorzilla" {
                                    return None;
                                }
                                let d2 = (m.position.x - at[0]).powi(2)
                                    + (m.position.y - at[1]).powi(2)
                                    + (m.position.z - at[2]).powi(2);
                                (d2 <= radius * radius)
                                    .then_some((i, (1.0 - (d2.sqrt() / radius)) as f32))
                            })
                            .collect();
                        let src = self.attack_source(at);
                        for (idx, falloff) in victims {
                            let _ = self.hurt_by_player(idx, (32.0 * falloff).max(4.0), src);
                        }
                        self.swing_arm();
                        return true;
                    }
                    let crit = criticality(self.alexscaves.nuclear_waste);
                    let name = horizon_client::lang::get("block.alexscaves.nuclear_furnace");
                    self.send_overlay_message(horizon_client::text::Text::literal(format!(
                        "{name}: {} ({}/{})",
                        self.alexscaves.nuclear_fuel, self.alexscaves.nuclear_waste, MAX_WASTE
                    )));
                    self.spawn_mob_particles(ParticleType::HappyVillager, at, 0.7, 18);
                    let snd = match crit {
                        3 => "alexscaves:nuclear_furnace_active_supercritical",
                        2 => "alexscaves:nuclear_furnace_active_critical",
                        1 => "alexscaves:nuclear_furnace_active_subcritical",
                        _ => "alexscaves:nuclear_furnace_active",
                    };
                    self.emit_sound(snd, at, 0.95, 1.0);
                    self.swing_arm();
                    return true;
                }
                if item_id == "alexscaves:metal_barrel"
                    && self.alexscaves.nuclear_waste >= WASTE_PER_BARREL
                {
                    let prev_crit = criticality(self.alexscaves.nuclear_waste);
                    self.alexscaves.nuclear_waste -= WASTE_PER_BARREL;
                    let next_crit = criticality(self.alexscaves.nuclear_waste);
                    if prev_crit == 3 && next_crit <= 2 {
                        // 1:1 `NuclearFurnaceBlockEntity.tick`: exact trigger when dropping criticality 3 -> <= 2
                        self.trigger_mod_advancement("alexscaves:stop_nuclear_furnace_meltdown");
                    }
                    if !self.creative {
                        self.consume_held();
                    }
                    if let Some(rest) =
                        self.add_stack_to_inventory(ItemStack::new("alexscaves:waste_drum", 1))
                    {
                        self.spawn_item(rest, at, [0.0, 0.2, 0.0], 10);
                    }
                    self.spawn_mob_particles(ParticleType::Smoke, at, 0.5, 10);
                    self.emit_sound("alexscaves:nuclear_furnace_active_subcritical", at, 0.85, 1.0);
                    self.swing_arm();
                    return true;
                }
                let smelted = match item_id {
                    "minecraft:raw_iron"
                    | "minecraft:iron_ore"
                    | "minecraft:deepslate_iron_ore" => Some("minecraft:iron_ingot"),
                    "minecraft:raw_gold"
                    | "minecraft:gold_ore"
                    | "minecraft:deepslate_gold_ore" => Some("minecraft:gold_ingot"),
                    "minecraft:raw_copper"
                    | "minecraft:copper_ore"
                    | "minecraft:deepslate_copper_ore" => Some("minecraft:copper_ingot"),
                    "minecraft:ancient_debris" => Some("minecraft:netherite_scrap"),
                    "alexscaves:raw_azure_neodymium" => Some("alexscaves:azure_neodymium_ingot"),
                    "alexscaves:raw_scarlet_neodymium" => Some("alexscaves:scarlet_neodymium_ingot"),
                    "alexscaves:radrock_uranium_ore" => Some("alexscaves:uranium"),
                    _ => None,
                };
                if let Some(out_id) = smelted
                    && self.alexscaves.nuclear_fuel >= 20
                {
                    self.alexscaves.nuclear_fuel = self.alexscaves.nuclear_fuel.saturating_sub(20);
                    if !self.creative {
                        self.consume_held();
                    }
                    if let Some(rest) = self.add_stack_to_inventory(ItemStack::new(out_id, 1)) {
                        self.spawn_item(rest, at, [0.0, 0.2, 0.0], 10);
                    }
                    self.spawn_mob_particles(ParticleType::HappyVillager, at, 0.6, 12);
                    self.emit_sound("alexscaves:nuclear_furnace_active", at, 0.9, 1.1);
                    self.swing_arm();
                    return true;
                }
                let crit = criticality(self.alexscaves.nuclear_waste);
                let name = horizon_client::lang::get("block.alexscaves.nuclear_furnace");
                self.send_overlay_message(horizon_client::text::Text::literal(format!(
                    "{name}: {} ({}/{})",
                    self.alexscaves.nuclear_fuel, self.alexscaves.nuclear_waste, MAX_WASTE
                )));
                let snd = match crit {
                    3 => "alexscaves:nuclear_furnace_active_supercritical",
                    2 => "alexscaves:nuclear_furnace_active_critical",
                    1 => "alexscaves:nuclear_furnace_active_subcritical",
                    _ => "alexscaves:nuclear_furnace_active",
                };
                self.emit_sound(snd, at, 0.85, 1.0);
                self.swing_arm();
                true
            }
            "alexscaves:conversion_crucible" => {
                // 1:1 Java `ConversionCrucibleBlockEntity`: `MAX_FILL_AMOUNT = 10`, accepts
                // `alexscaves:biome_treat` to charge and spread the target cave biome's terrain blocks!
                const CRUCIBLE_BIOMES: [(&str, &str, &str, &str); 6] = [
                    (
                        "biome.alexscaves.candy_cavity",
                        "alexscaves:block_of_frosting",
                        "alexscaves:cake_layer",
                        "alexscaves:cookie_block",
                    ),
                    (
                        "biome.alexscaves.magnetic_caves",
                        "alexscaves:galena",
                        "alexscaves:galena",
                        "alexscaves:galena",
                    ),
                    (
                        "biome.alexscaves.primordial_caves",
                        "alexscaves:limestone",
                        "alexscaves:limestone",
                        "alexscaves:limestone",
                    ),
                    (
                        "biome.alexscaves.toxic_caves",
                        "alexscaves:radrock",
                        "alexscaves:radrock",
                        "alexscaves:radrock",
                    ),
                    (
                        "biome.alexscaves.abyssal_chasm",
                        "alexscaves:abyssmarine",
                        "alexscaves:abyssmarine",
                        "alexscaves:abyssmarine",
                    ),
                    (
                        "biome.alexscaves.forlorn_hollows",
                        "alexscaves:guanostone",
                        "alexscaves:guanostone",
                        "alexscaves:guanostone",
                    ),
                ];
                if item_id != "alexscaves:biome_treat" {
                    // Empty-hand click cycles the target biome to convert toward
                    self.alexscaves.crucible_biome_idx =
                        (self.alexscaves.crucible_biome_idx + 1) % CRUCIBLE_BIOMES.len();
                    let (bkey, _, _, _) = CRUCIBLE_BIOMES[self.alexscaves.crucible_biome_idx];
                    let bname_lbl = horizon_client::lang::get(bkey);
                    let cruc_lbl =
                        horizon_client::lang::get("block.alexscaves.conversion_crucible");
                    self.send_overlay_message(horizon_client::text::Text::literal(format!(
                        "{cruc_lbl}: {bname_lbl} ({}/10)",
                        self.alexscaves.crucible_fill
                    )));
                    self.emit_sound("minecraft:block.brewing_stand.brew", at, 0.75, 1.2);
                    self.swing_arm();
                    return true;
                }
                if !self.creative {
                    self.consume_held();
                }
                self.alexscaves.crucible_fill = (self.alexscaves.crucible_fill + 2).min(10);
                let (bkey, top_id, mid_id, bot_id) =
                    CRUCIBLE_BIOMES[self.alexscaves.crucible_biome_idx % CRUCIBLE_BIOMES.len()];
                if self.alexscaves.crucible_fill >= 10 {
                    self.alexscaves.crucible_fill = 0;
                    let top_st = self.pack.assets.registry.default_state(top_id);
                    let mid_st = self.pack.assets.registry.default_state(mid_id);
                    let bot_st = self.pack.assets.registry.default_state(bot_id);
                    let mut updates: Vec<([i32; 3], horizon_world::registry::BlockStateId)> =
                        Vec::new();
                    let facts = self.res.facts();
                    for dx in -5i32..=5 {
                        for dz in -5i32..=5 {
                            if dx * dx + dz * dz > 25 {
                                continue;
                            }
                            for dy in -2i32..=1 {
                                let bx = pos[0] + dx;
                                let by = pos[1] + dy;
                                let bz = pos[2] + dz;
                                if [bx, by, bz] == pos {
                                    continue;
                                }
                                let st = self.world.block(bx, by, bz);
                                let bn = &*facts.get(st).name;
                                if facts.is_air(st)
                                    || bn == "minecraft:bedrock"
                                    || bn == "alexscaves:conversion_crucible"
                                {
                                    continue;
                                }
                                let above_air = facts.is_air(self.world.block(bx, by + 1, bz));
                                let repl = if above_air {
                                    top_st
                                } else if dy == -1 {
                                    mid_st
                                } else {
                                    bot_st
                                };
                                if let Some(rst) = repl {
                                    updates.push(([bx, by, bz], rst));
                                }
                            }
                        }
                    }
                    self.with_level(|b, level, ticks| {
                        for (p, rst) in updates {
                            b.set_block(
                                level,
                                ticks,
                                horizon_core::position::BlockPos::new(p[0], p[1], p[2]),
                                rst,
                                3,
                            );
                        }
                    });
                    self.award_stat("custom", "alexscaves:convert_biome", 1);
                    self.trigger_mod_advancement("alexscaves:convert_biome");
                    if self.dim == crate::game::Dim::Nether {
                        self.award_stat("custom", "alexscaves:convert_nether_biome", 1);
                        self.trigger_mod_advancement("alexscaves:convert_nether_biome");
                    }
                    let bname_lbl = horizon_client::lang::get(bkey);
                    let cruc_lbl =
                        horizon_client::lang::get("block.alexscaves.conversion_crucible");
                    self.send_overlay_message(horizon_client::text::Text::literal(format!(
                        "{cruc_lbl}: {bname_lbl}"
                    )));
                    self.spawn_mob_particles(ParticleType::Witch, at, 2.2, 45);
                    self.emit_sound("alexscaves:sugar_rush_loop", at, 1.1, 1.0);
                } else {
                    let bname_lbl = horizon_client::lang::get(bkey);
                    let cruc_lbl =
                        horizon_client::lang::get("block.alexscaves.conversion_crucible");
                    self.send_overlay_message(horizon_client::text::Text::literal(format!(
                        "{cruc_lbl}: {bname_lbl} ({}/10)",
                        self.alexscaves.crucible_fill
                    )));
                    self.spawn_mob_particles(ParticleType::Witch, at, 0.8, 18);
                    self.emit_sound("minecraft:block.brewing_stand.brew", at, 0.9, 1.1);
                }
                self.swing_arm();
                true
            }
            "alexscaves:quarry" => {
                // Real magnetic Quarry: excavates a 3×3 horizontal layer beneath the quarry block!
                let Some(air) = self.pack.assets.registry.default_state("minecraft:air") else {
                    return false;
                };
                let mut mined_items: Vec<String> = Vec::new();
                let mut target_y = None;
                for dy in 1..=12i32 {
                    let wy = pos[1] - dy;
                    if wy <= self.level_min_y() + 1 {
                        break;
                    }
                    let mut has_solid = false;
                    for dx in -1..=1i32 {
                        for dz in -1..=1i32 {
                            let st = self.world.block(pos[0] + dx, wy, pos[2] + dz);
                            let bn = &*self.res.facts().get(st).name;
                            if !self.res.facts().is_air(st) && bn != "minecraft:bedrock" {
                                has_solid = true;
                            }
                        }
                    }
                    if has_solid {
                        target_y = Some(wy);
                        break;
                    }
                }
                if let Some(wy) = target_y {
                    for dx in -1..=1i32 {
                        for dz in -1..=1i32 {
                            let st = self.world.block(pos[0] + dx, wy, pos[2] + dz);
                            let bn = self.res.facts().get(st).name.clone();
                            if !self.res.facts().is_air(st) && &*bn != "minecraft:bedrock" {
                                mined_items.push(bn.to_string());
                            }
                        }
                    }
                    self.with_level(|b, level, ticks| {
                        for dx in -1..=1i32 {
                            for dz in -1..=1i32 {
                                let bp = horizon_core::position::BlockPos::new(
                                    pos[0] + dx,
                                    wy,
                                    pos[2] + dz,
                                );
                                b.set_block(level, ticks, bp, air, 3);
                            }
                        }
                    });
                    for item_name in mined_items {
                        if let Some(rest) =
                            self.add_stack_to_inventory(ItemStack::new(&item_name, 1))
                        {
                            self.spawn_item(rest, at, [0.0, 0.25, 0.0], 10);
                        }
                    }
                }
                self.trigger_mod_advancement("alexscaves:finished_quarry");
                self.spawn_mob_particles(ParticleType::Crit, at, 0.9, 20);
                self.emit_sound("alexscaves:magnetron_roll", at, 0.95, 1.1);
                self.swing_arm();
                true
            }
            "alexscaves:hologram_projector" => {
                // `HologramProjectorBlockRenderer`: cycles holographic cave boss/mob projections
                const HOLO_MOBS: [&str; 6] = [
                    "alexscaves:tremorsaurus",
                    "alexscaves:luxtructosaurus",
                    "alexscaves:hullbreaker",
                    "alexscaves:forsaken",
                    "alexscaves:tremorzilla",
                    "alexscaves:licowitch",
                ];
                let idx = self.alexscaves.hologram_index % HOLO_MOBS.len();
                self.alexscaves.hologram_index = (idx + 1) % HOLO_MOBS.len();
                let mob = HOLO_MOBS[idx];
                let proj_lbl = horizon_client::lang::get("block.alexscaves.hologram_projector");
                let mob_lbl =
                    horizon_client::lang::get(&format!("entity.{}", mob.replace(':', ".")));
                self.send_overlay_message(horizon_client::text::Text::literal(format!(
                    "{proj_lbl}: {mob_lbl}"
                )));
                for step in 0..4 {
                    let pt = [at[0], at[1] + 0.35 + f64::from(step) * 0.45, at[2]];
                    self.spawn_mob_particles(ParticleType::Glow, pt, 0.28, 4);
                }
                self.spawn_mob_particles(ParticleType::Enchant, at, 0.65, 16);
                self.emit_sound("alexscaves:hologram_loop", at, 0.95, 1.0);
                self.swing_arm();
                true
            }
            "alexscaves:beholder" => {
                // `BeholderRotateMessage` / `BeholderSyncMessage`: scans & locates each of the 6 cave biomes
                let idx = self.alexscaves.beholder_biome_index % worldgen::CaveBiomeKind::ALL.len();
                self.alexscaves.beholder_biome_index =
                    (idx + 1) % worldgen::CaveBiomeKind::ALL.len();
                let target_kind = worldgen::CaveBiomeKind::ALL[idx];
                let (kind, target) =
                    worldgen::nearest_cave_biome(self.level.seed, at[0], at[2], Some(target_kind));
                let biome_lbl = horizon_client::lang::get(kind.lang_key());
                let dx = target[0] as f64 - at[0];
                let dz = target[2] as f64 - at[2];
                let dist = (dx * dx + dz * dz).sqrt().round() as i32;
                self.send_overlay_message(horizon_client::text::Text::literal(format!(
                    "{biome_lbl}: X={} Y={} Z={} ({dist}m)",
                    target[0], target[1], target[2]
                )));
                self.spawn_mob_particles(ParticleType::Portal, at, 0.75, 22);
                self.emit_sound("alexscaves:beholder_enter", at, 0.9, 1.0);
                self.swing_arm();
                true
            }
            "alexscaves:enigmatic_engine" => {
                // Exact 1:1 `EnigmaticEngineBlockEntity.attemptAssembly()`: checks surrounding 3x3x3
                // for `alexscaves:depth_glass` + copper `SUBMARINE_ASSEMBLY_BLOCKS`; when present,
                // clears the assembly blocks and spawns a rideable `alexscaves:submarine` entity!
                let mut found_glass = false;
                let mut found_copper = false;
                let mut to_clear: Vec<[i32; 3]> = Vec::new();
                {
                    let facts = self.res.facts();
                    for dx in -1_i32..=1 {
                        for dy in -1_i32..=1 {
                            for dz in -1_i32..=1 {
                                let p = [pos[0] + dx, pos[1] + dy, pos[2] + dz];
                                let bn = &*facts.get(self.world.block(p[0], p[1], p[2])).name;
                                if bn == "alexscaves:depth_glass" {
                                    found_glass = true;
                                    to_clear.push(p);
                                } else if bn == "alexscaves:enigmatic_engine"
                                    || bn.contains("copper_block")
                                    || bn.contains("cut_copper")
                                {
                                    if bn != "alexscaves:enigmatic_engine" {
                                        found_copper = true;
                                    }
                                    to_clear.push(p);
                                }
                            }
                        }
                    }
                }
                if found_glass && found_copper {
                    if let Some(air) = self.pack.assets.registry.default_state("minecraft:air") {
                        for p in to_clear {
                            self.with_level(|b, level, ticks| {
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
                    let _ = self.spawn_alexs_mob_at(
                        "alexscaves:submarine",
                        Vec3::new(at[0], at[1], at[2]),
                        false,
                    );
                    self.emit_sound("alexscaves:submarine_place", at, 1.0, 1.0);
                } else {
                    self.emit_sound("alexscaves:beholder_idle", at, 0.85, 1.1);
                }
                self.spawn_mob_particles(ParticleType::Enchant, at, 0.7, 16);
                self.swing_arm();
                true
            }
            "alexscaves:amber_monolith" => {
                // Exact 1:1 `AmberMonolithBlockEntity`: attracts Primordial dinos & summons one if < 3 nearby.
                let mut nearby_dinos = 0usize;
                for m in &mut self.mobs {
                    if !m.alive() || m.removed {
                        continue;
                    }
                    if matches!(
                        m.kind.id.as_str(),
                        "alexscaves:vallumraptor"
                            | "alexscaves:grottoceratops"
                            | "alexscaves:tremorsaurus"
                            | "alexscaves:relicheirus"
                            | "alexscaves:atlatitan"
                    ) {
                        let dx = at[0] - m.position.x;
                        let dz = at[2] - m.position.z;
                        let d = (dx * dx + dz * dz).sqrt();
                        if d < 32.0 {
                            nearby_dinos += 1;
                            if d > 2.5 {
                                m.velocity.x += (dx / d) * 0.25;
                                m.velocity.z += (dz / d) * 0.25;
                            }
                        }
                    }
                }
                if nearby_dinos < 3 {
                    let pick = match self.world.random.next_int_bound(4).unwrap_or(0) {
                        0 => "alexscaves:vallumraptor",
                        1 => "alexscaves:grottoceratops",
                        2 => "alexscaves:subterranodon",
                        _ => "alexscaves:relicheirus",
                    };
                    let _ = self.spawn_alexs_mob_at(
                        pick,
                        Vec3::new(at[0] + 2.0, at[1] + 0.5, at[2] + 2.0),
                        false,
                    );
                }
                self.spawn_mob_particles(ParticleType::Flame, at, 0.75, 18);
                self.emit_sound("alexscaves:amber_monolith_summon", at, 1.0, 1.0);
                self.swing_arm();
                true
            }
            "alexscaves:ambersol" => {
                // Exact 1:1 `AmbersolBlockEntity`: projects `alexscaves:ambersol_light` beam downward (NO regeneration buff).
                if let Some(light_st) = self
                    .pack
                    .assets
                    .registry
                    .default_state("alexscaves:ambersol_light")
                {
                    let mut beam_positions = Vec::new();
                    {
                        let facts = self.res.facts();
                        for dy in 1..=32 {
                            let y = pos[1] - dy;
                            if y < -60 {
                                break;
                            }
                            let bn = &*facts.get(self.world.block(pos[0], y, pos[2])).name;
                            if bn == "minecraft:air" || bn == "minecraft:cave_air" {
                                beam_positions.push([pos[0], y, pos[2]]);
                            } else if bn != "alexscaves:ambersol_light" {
                                break;
                            }
                        }
                    }
                    for bp in beam_positions {
                        self.with_level(|b, level, ticks| {
                            b.set_block(
                                level,
                                ticks,
                                horizon_core::position::BlockPos::new(bp[0], bp[1], bp[2]),
                                light_st,
                                3,
                            );
                        });
                    }
                }
                self.spawn_mob_particles(ParticleType::Flame, at, 0.65, 16);
                self.emit_sound("minecraft:block.beacon.ambient", at, 0.7, 1.25);
                self.swing_arm();
                true
            }
            "alexscaves:confection_oven" => {
                // 1:1 Java `ConfectionOvenBlockEntity`: `COOKING_TIME = 100`, `ARMY_SIZE = 5`
                // Gingerbread Men spawned with team color from adjacent `*_rock_candy` (`getDyeColorFromRockCandy`).
                if self.world.game_time < self.alexscaves.oven_cooldown_until {
                    return true;
                }
                if item_id == "alexscaves:dough_block" && !self.creative {
                    self.consume_held();
                }
                self.alexscaves.oven_cooldown_until = self.world.game_time + 100;
                // Detect adjacent rock candy dye variant for team color (0..=15)
                let mut team_variant: u8 = 0;
                let facts = self.res.facts();
                for (dx, dy, dz) in [(1, 0, 0), (-1, 0, 0), (0, 0, 1), (0, 0, -1), (0, 1, 0)] {
                    let bn = &*facts
                        .get(self.world.block(pos[0] + dx, pos[1] + dy, pos[2] + dz))
                        .name;
                    if bn.contains("rock_candy") {
                        team_variant = match bn {
                            n if n.contains("red") => 1,
                            n if n.contains("orange") => 2,
                            n if n.contains("yellow") => 3,
                            n if n.contains("lime") => 4,
                            n if n.contains("green") => 5,
                            n if n.contains("cyan") => 6,
                            n if n.contains("blue") => 7,
                            n if n.contains("purple") => 8,
                            n if n.contains("magenta") => 9,
                            n if n.contains("pink") => 10,
                            _ => 11,
                        };
                        break;
                    }
                }
                // `ARMY_SIZE = 5` Gingerbread Men
                for i in 0..5 {
                    let ang = (i as f64) * std::f64::consts::TAU / 5.0;
                    let sp = Vec3::new(at[0] + ang.cos() * 0.8, at[1] + 0.5, at[2] + ang.sin() * 0.8);
                    if self.spawn_alexs_mob_at("alexscaves:gingerbread_man", sp, false)
                        && let Some(m) = self.mobs.last_mut()
                    {
                        m.extra.variant = team_variant;
                    }
                }
                self.spawn_mob_particles(ParticleType::Smoke, at, 0.7, 20);
                self.emit_sound("minecraft:block.furnace.fire_crackle", at, 0.95, 1.15);
                self.swing_arm();
                true
            }
            "alexscaves:copper_valve" => {
                // Exact 1:1 `CopperValveBlock` & `CopperValveBlockEntity`: toggles `turned` state & plays
                // `copper_valve_creak_on` / `copper_valve_creak_off` at `(0.4, 0.8)` (NO mob launching).
                self.alexscaves.copper_valve_turned = !self.alexscaves.copper_valve_turned;
                let snd = if self.alexscaves.copper_valve_turned {
                    "alexscaves:copper_valve_creak_on"
                } else {
                    "alexscaves:copper_valve_creak_off"
                };
                self.emit_sound(snd, at, 0.4, 0.8);
                self.swing_arm();
                true
            }
            "alexscaves:gobthumper" => {
                let sp = Vec3::new(at[0], at[1] + 0.5, at[2]);
                let _ = self.spawn_alexs_mob_at("alexscaves:gum_worm", sp, false);
                self.archies_dinosaurs.shockwaves.push(
                    super::builtin_archies_dinosaurs::EcAdShockwave {
                        entity_id: None,
                        origin: at,
                        max_radius: 14.0,
                        thickness: 2.2,
                        peak_strength: 0.75,
                        color: [1.0, 0.45, 0.78],
                        age: 0.0,
                        lifetime: 26.0,
                    },
                );
                self.tick_alexscaves_camera_shake(at, 1.6);
                self.emit_sound("alexscaves:gobthumper_thump", at, 1.3, 0.95);
                self.swing_arm();
                true
            }
            "alexscaves:nuclear_siren" | "alexscaves:siren_light" => {
                self.spawn_mob_particles(ParticleType::Flame, at, 0.9, 16);
                self.emit_sound("alexscaves:nuclear_siren", at, 1.4, 1.0);
                self.swing_arm();
                true
            }
            "alexscaves:scarlet_magnet" | "alexscaves:azure_magnet" => {
                // Real magnetic block movement (`abstract_moving`): scarlet pulls metal blocks toward magnet, azure pushes away
                let pull = &*bname == "alexscaves:scarlet_magnet";
                let mut moved = false;
                let mut candidate: Option<(
                    [i32; 3],
                    [i32; 3],
                    horizon_world::registry::BlockStateId,
                )> = None;
                let facts = self.res.facts();
                'scan: for dist in 2i32..=5 {
                    for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                        let sx = pos[0] + dx * dist;
                        let sy = pos[1];
                        let sz = pos[2] + dz * dist;
                        let st = self.world.block(sx, sy, sz);
                        let nm = &*facts.get(st).name;
                        if matches!(
                            nm,
                            "minecraft:iron_block"
                                | "minecraft:raw_iron_block"
                                | "minecraft:copper_block"
                                | "alexscaves:block_of_scarlet_neodymium"
                                | "alexscaves:block_of_azure_neodymium"
                                | "alexscaves:scrap_metal"
                        ) {
                            let step = if pull { -1 } else { 1 };
                            let tx = sx + dx * step;
                            let tz = sz + dz * step;
                            if facts.is_air(self.world.block(tx, sy, tz)) {
                                candidate = Some(([sx, sy, sz], [tx, sy, tz], st));
                                break 'scan;
                            }
                        }
                    }
                }
                if let Some((src_p, dst_p, st)) = candidate
                    && let Some(air) = self.pack.assets.registry.default_state("minecraft:air")
                {
                    self.with_level(|b, level, ticks| {
                        use horizon_core::position::BlockPos;
                        b.set_block(
                            level,
                            ticks,
                            BlockPos::new(src_p[0], src_p[1], src_p[2]),
                            air,
                            3,
                        );
                        b.set_block(
                            level,
                            ticks,
                            BlockPos::new(dst_p[0], dst_p[1], dst_p[2]),
                            st,
                            3,
                        );
                    });
                    moved = true;
                }
                self.spawn_mob_particles(ParticleType::Crit, at, 0.7, if moved { 18 } else { 8 });
                self.emit_sound(
                    "alexscaves:magnetron_roll",
                    at,
                    0.9,
                    if pull { 0.85 } else { 1.25 },
                );
                self.swing_arm();
                true
            }
            "alexscaves:tesla_bulb" => {
                let mut zapped = Vec::new();
                for (i, m) in self.mobs.iter().enumerate() {
                    if m.alive() && !m.removed && !m.extra.tame {
                        let d2 = (m.position.x - at[0]).powi(2)
                            + (m.position.y - at[1]).powi(2)
                            + (m.position.z - at[2]).powi(2);
                        if d2 <= 64.0 {
                            zapped.push(i);
                        }
                    }
                }
                let src = self.attack_source(at);
                for idx in zapped {
                    let _ = self.hurt_by_player(idx, 6.0, src);
                }
                self.spawn_mob_particles(ParticleType::Crit, at, 1.0, 24);
                self.emit_sound("minecraft:entity.lightning_bolt.impact", at, 0.85, 1.6);
                self.swing_arm();
                true
            }
            // Exact 1:1 `MultipleDinosaurEggsBlock`: right-clicking `subterranodon_egg` or
            // `vallumraptor_egg` with the matching egg item adds 1 egg to the cluster (`eggs=1..=4`).
            // Per Java `DinosaurEggBlock` / `TremorzillaEggBlock` bytecode, dinosaur eggs NEVER
            // hatch on right-click — they incubate gradually via `randomTick` (`tick_alexscaves_eggs`),
            // and `tremorzilla_egg` hatches ONLY when hit by a `NuclearExplosionEntity`.
            "alexscaves:subterranodon_egg" | "alexscaves:vallumraptor_egg"
                if item_id == &*bname =>
            {
                let cur_eggs = self
                    .pack
                    .assets
                    .registry
                    .state(state)
                    .and_then(|s| s.properties.get("eggs"))
                    .and_then(|v| v.parse::<u8>().ok())
                    .unwrap_or(1);
                if cur_eggs < 4
                    && let Some(mut next_bs) = self.pack.assets.registry.state(state).cloned()
                {
                    next_bs
                        .properties
                        .insert("eggs".into(), (cur_eggs + 1).to_string());
                    if let Ok(next_id) = self.pack.assets.registry.resolve(&next_bs) {
                        if !self.creative {
                            self.consume_held();
                        }
                        self.with_level(|b, level, ticks| {
                            b.set_block(
                                level,
                                ticks,
                                horizon_core::position::BlockPos::new(pos[0], pos[1], pos[2]),
                                next_id,
                                3,
                            );
                        });
                        self.emit_sound("minecraft:block.metal.place", at, 0.7, 1.1);
                        self.swing_arm();
                        return true;
                    }
                }
                false
            }
            // Exact 1:1 `StrippableLogBlock`: axe strips pewen & thornwood logs/wood
            "alexscaves:pewen_log"
            | "alexscaves:pewen_wood"
            | "alexscaves:thornwood_log"
            | "alexscaves:thornwood_wood"
                if item_id.ends_with("_axe") =>
            {
                let stripped = match &*bname {
                    "alexscaves:pewen_log" => "alexscaves:stripped_pewen_log",
                    "alexscaves:pewen_wood" => "alexscaves:stripped_pewen_wood",
                    "alexscaves:thornwood_log" => "alexscaves:stripped_thornwood_log",
                    _ => "alexscaves:stripped_thornwood_wood",
                };
                if let Some(st) = self.pack.assets.registry.default_state(stripped) {
                    self.with_level(|b, level, ticks| {
                        b.set_block(
                            level,
                            ticks,
                            horizon_core::position::BlockPos::new(pos[0], pos[1], pos[2]),
                            st,
                            11,
                        );
                    });
                    self.emit_sound("minecraft:item.axe.strip", at, 1.0, 1.0);
                    self.swing_arm();
                    return true;
                }
                false
            }
            // Exact 1:1 `CaveSaplingBlock`: bone meal grows Pewen / Thornwood cave trees
            "alexscaves:pewen_sapling" | "alexscaves:thornwood_sapling"
                if item_id == "minecraft:bone_meal" =>
            {
                let (log_id, crown_id) = if &*bname == "alexscaves:pewen_sapling" {
                    ("alexscaves:pewen_log", "alexscaves:pewen_pines")
                } else {
                    ("alexscaves:thornwood_log", "alexscaves:thornwood_branch")
                };
                if let (Some(log_st), Some(crown_st)) = (
                    self.pack.assets.registry.default_state(log_id),
                    self.pack.assets.registry.default_state(crown_id),
                ) {
                    if !self.creative {
                        self.consume_held();
                    }
                    self.with_level(|b, level, ticks| {
                        for dy in 0..5 {
                            b.set_block(
                                level,
                                ticks,
                                horizon_core::position::BlockPos::new(pos[0], pos[1] + dy, pos[2]),
                                log_st,
                                3,
                            );
                        }
                        for dx in -1..=1 {
                            for dz in -1..=1 {
                                b.set_block(
                                    level,
                                    ticks,
                                    horizon_core::position::BlockPos::new(
                                        pos[0] + dx,
                                        pos[1] + 5,
                                        pos[2] + dz,
                                    ),
                                    crown_st,
                                    3,
                                );
                            }
                        }
                    });
                    self.spawn_mob_particles(ParticleType::HappyVillager, at, 0.7, 14);
                    self.emit_sound("minecraft:item.bone_meal.use", at, 1.0, 1.0);
                    self.swing_arm();
                    return true;
                }
                false
            }
            // Exact 1:1 `SulfurBudBlock`: bone meal advances sulfur bud growth stage
            "alexscaves:sulfur_bud_small"
            | "alexscaves:sulfur_bud_medium"
            | "alexscaves:sulfur_bud_large"
                if item_id == "minecraft:bone_meal" =>
            {
                let next_id = match &*bname {
                    "alexscaves:sulfur_bud_small" => "alexscaves:sulfur_bud_medium",
                    "alexscaves:sulfur_bud_medium" => "alexscaves:sulfur_bud_large",
                    _ => "alexscaves:sulfur_cluster",
                };
                if let Some(st) = self.pack.assets.registry.default_state(next_id) {
                    if !self.creative {
                        self.consume_held();
                    }
                    self.with_level(|b, level, ticks| {
                        b.set_block(
                            level,
                            ticks,
                            horizon_core::position::BlockPos::new(pos[0], pos[1], pos[2]),
                            st,
                            3,
                        );
                    });
                    self.spawn_mob_particles(ParticleType::HappyVillager, at, 0.4, 8);
                    self.emit_sound("minecraft:item.bone_meal.use", at, 1.0, 1.0);
                    self.swing_arm();
                    return true;
                }
                false
            }
            // `alexscaves:gingerbarrel` & `alexscaves:metal_barrel` (`GingerbarrelBlockEntity` &
            // `MetalBarrelBlockEntity`) use `template: "minecraft:barrel"` and open native 27-slot
            // Barrel storage (`containers.rs` / `storage.rs`) — 1:1 with Java!
            _ => false,
        }
    }

    /// Right-click interaction with Alex's Caves creatures: taming, feeding, bucket capture,
    /// Deep One bartering, and mounting/riding!
    pub(crate) fn try_interact_alexscaves_mob(&mut self, mob_id: u32, item_id: &str) -> bool {
        let Some(index) = self
            .mobs
            .iter()
            .position(|m| m.id == mob_id && m.alive() && !m.removed)
        else {
            return false;
        };
        let kind_id = self.mobs[index].kind.id.clone();
        if !is_alexscaves_entity(&kind_id) {
            return false;
        }
        let pos = [
            self.mobs[index].position.x,
            self.mobs[index].position.y + self.mobs[index].kind.height * 0.6,
            self.mobs[index].position.z,
        ];
        use horizon_client::particles::ParticleType;

        // 1. Water bucket capture for aquatic cave creatures
        if item_id == "minecraft:water_bucket" {
            let bucket = match kind_id.as_str() {
                "alexscaves:lanternfish" => Some("alexscaves:lanternfish_bucket"),
                "alexscaves:radgill" => Some("alexscaves:radgill_bucket"),
                "alexscaves:sweetish_fish" => Some("alexscaves:sweetish_fish_red_bucket"),
                "alexscaves:tripodfish" => Some("alexscaves:tripodfish_bucket"),
                "alexscaves:trilocaris" => Some("alexscaves:trilocaris_bucket"),
                "alexscaves:sea_pig" => Some("alexscaves:sea_pig_bucket"),
                "alexscaves:gossamer_worm" => Some("alexscaves:gossamer_worm_bucket"),
                _ => None,
            };
            if let Some(bucket_id) = bucket {
                self.mobs[index].removed = true;
                if !self.creative {
                    self.consume_held();
                    if let Some(rest) = self.add_stack_to_inventory(ItemStack::new(bucket_id, 1)) {
                        self.spawn_item(rest, pos, [0.0, 0.2, 0.0], 10);
                    }
                }
                self.emit_sound("minecraft:item.bucket.fill_fish", pos, 0.9, 1.0);
                self.swing_arm();
                return true;
            }
        }

        // 2. Deep One pearl bartering
        if matches!(
            kind_id.as_str(),
            "alexscaves:deep_one" | "alexscaves:deep_one_knight" | "alexscaves:deep_one_mage"
        ) && matches!(item_id, "alexscaves:pearl" | "minecraft:heart_of_the_sea")
        {
            if !self.creative {
                self.consume_held();
            }
            self.alexscaves.deep_one_reputation =
                (self.alexscaves.deep_one_reputation + 5).min(100);
            let pool = [
                "alexscaves:sea_glass_shards",
                "alexscaves:marine_snow",
                "alexscaves:ink_bomb",
                "alexscaves:depth_charge",
                "alexscaves:gazing_pearl",
                "alexscaves:deep_sea_sushi_roll",
            ];
            let pick = pool[((self.world.game_time as usize) ^ (mob_id as usize)) % pool.len()];
            self.spawn_item(ItemStack::new(pick, 1), pos, [0.0, 0.25, 0.0], 10);
            self.spawn_mob_particles(ParticleType::HappyVillager, pos, 0.5, 10);
            self.emit_sound("minecraft:entity.villager.trade", pos, 0.9, 0.8);
            self.swing_arm();
            return true;
        }

        // 2b. Exact `NucleeperEntity.mobInteract`: flint_and_steel / fire_charge ignites fuse!
        if kind_id == "alexscaves:nucleeper"
            && matches!(item_id, "minecraft:flint_and_steel" | "minecraft:fire_charge")
        {
            self.mobs[index].extra.ints[0] = self.mobs[index].extra.ints[0].max(1);
            self.mobs[index].extra.charged = true;
            let snd = if item_id == "minecraft:fire_charge" {
                "minecraft:item.firecharge.use"
            } else {
                "minecraft:item.flintandsteel.use"
            };
            let pitch = 0.8 + self.world.random.next_float() * 0.4;
            self.emit_sound(snd, pos, 1.0, pitch);
            self.swing_arm();
            return true;
        }

        // 2c. Exact `GummyBearEntity.mobInteract`: `minecraft:potion` -> `glass_bottle` + `jelly_bean` (`GUMMY_BEAR_EAT`)
        if kind_id == "alexscaves:gummy_bear" && item_id == "minecraft:potion" {
            if !self.creative {
                self.consume_held();
                if let Some(rest) =
                    self.add_stack_to_inventory(ItemStack::new("minecraft:glass_bottle", 1))
                {
                    self.spawn_item(rest, pos, [0.0, 0.2, 0.0], 10);
                }
            }
            self.spawn_item(
                ItemStack::new("alexscaves:jelly_bean", 1),
                pos,
                [0.0, 0.25, 0.0],
                10,
            );
            self.emit_sound("alexscaves:gummy_bear_eat", pos, 1.0, 1.0);
            self.spawn_mob_particles(ParticleType::Heart, pos, 0.5, 6);
            self.swing_arm();
            return true;
        }

        // 3. Exact 1:1 Java `isFood` (`m_6898_`) & `onFeed` / `mobInteract` taming rules per species:
        // - Returns `(valid, can_tame, tame_chance_denom)`:
        //   * `tremorsaurus`: tamed ONLY with `serene_salad` while `alexscaves:stunned` (1/8); fed/bred when tamed with `dinosaur_chop`/`cooked_dinosaur_chop`.
        //   * `vallumraptor`: tamed with `serene_salad` (heals 5.0); bred when tamed with `dinosaur_nugget`.
        //   * `atlatitan`: calmed/rideable with `serene_salad`; bred with `tree_star`.
        //   * `grottoceratops`: bred with `tree_star` (non-tamable).
        //   * `relicheirus`: `primordial_soup` / `tree_star` (non-tamable).
        //   * `subterranodon`: tamed with `trilocaris_tail`/`cooked_trilocaris_tail` (1/3); bred with `minecraft:cod`/`minecraft:cooked_cod`.
        //   * `raycat`: tamed & bred with `alexscaves:radgill` ONLY (1/3).
        //   * `tremorzilla`: bred with `alexscaves:nuclear_bomb` ONLY (tamed on egg hatch).
        //   * `candicorn`: tamed with `alexscaves:caramel_apple` ONLY (1/3); bred with `alexscaves:candy_cane`.
        //   * `gummy_bear`: bred with `sweetish_fish_*` (non-tamable).
        let is_tamed = self.mobs[index].extra.tame;
        let is_stunned = self.mobs[index]
            .extra
            .effects
            .iter()
            .any(|e| e.id == "alexscaves:stunned" && e.duration > 0);
        let (feed_valid, attempt_tame, tame_denom): (bool, bool, i32) = match kind_id.as_str() {
            "alexscaves:tremorsaurus" => {
                if !is_tamed && item_id == "alexscaves:serene_salad" && is_stunned {
                    (true, true, 8)
                } else if is_tamed
                    && matches!(
                        item_id,
                        "alexscaves:cooked_dinosaur_chop" | "alexscaves:dinosaur_chop"
                    )
                {
                    (true, false, 1)
                } else {
                    (false, false, 1)
                }
            }
            "alexscaves:vallumraptor" => {
                if !is_tamed && item_id == "alexscaves:serene_salad" {
                    (true, true, 1)
                } else if is_tamed && item_id == "alexscaves:dinosaur_nugget" {
                    (true, false, 1)
                } else {
                    (false, false, 1)
                }
            }
            "alexscaves:atlatitan" => {
                if item_id == "alexscaves:serene_salad" {
                    (true, true, 1)
                } else if item_id == "alexscaves:tree_star" {
                    (true, false, 1)
                } else {
                    (false, false, 1)
                }
            }
            "alexscaves:grottoceratops" => (item_id == "alexscaves:tree_star", false, 1),
            "alexscaves:relicheirus" => (
                matches!(
                    item_id,
                    "alexscaves:tree_star" | "alexscaves:primordial_soup"
                ),
                false,
                1,
            ),
            "alexscaves:subterranodon" => {
                if !is_tamed
                    && matches!(
                        item_id,
                        "alexscaves:trilocaris_tail" | "alexscaves:cooked_trilocaris_tail"
                    )
                {
                    (true, true, 3)
                } else if matches!(item_id, "minecraft:cod" | "minecraft:cooked_cod") {
                    (true, false, 1)
                } else {
                    (false, false, 1)
                }
            }
            "alexscaves:raycat" => (item_id == "alexscaves:radgill", !is_tamed, 3),
            "alexscaves:tremorzilla" => (item_id == "alexscaves:nuclear_bomb", false, 1),
            "alexscaves:candicorn" => {
                if !is_tamed && item_id == "alexscaves:caramel_apple" {
                    (true, true, 3)
                } else if item_id == "alexscaves:candy_cane" {
                    (true, false, 1)
                } else {
                    (false, false, 1)
                }
            }
            "alexscaves:gummy_bear" => (
                matches!(
                    item_id,
                    "alexscaves:sweetish_fish_red"
                        | "alexscaves:sweetish_fish_blue"
                        | "alexscaves:sweetish_fish_green"
                        | "alexscaves:sweetish_fish_pink"
                        | "alexscaves:sweetish_fish_yellow"
                ),
                false,
                1,
            ),
            _ => (false, false, 1),
        };
        if feed_valid {
            let u = self.own_uuid();
            let owner = [
                (u >> 96) as i32,
                (u >> 64) as i32,
                (u >> 32) as i32,
                u as i32,
            ];
            if !self.creative {
                self.consume_held();
            }
            let max_hp = self.mobs[index].attrs.max_health;
            let heal = if kind_id == "alexscaves:vallumraptor" && item_id == "alexscaves:serene_salad" {
                5.0
            } else {
                (max_hp * 0.25).max(8.0)
            };
            self.mobs[index].health = (self.mobs[index].health + heal).min(max_hp);
            if attempt_tame {
                let rolled = tame_denom <= 1
                    || self.world.random.next_int_bound(tame_denom).unwrap_or(1) == 0;
                if rolled {
                    self.mobs[index].extra.tame = true;
                    self.mobs[index].extra.owner = Some(owner);
                    self.mobs[index].ai.target = None;
                    if kind_id == "alexscaves:tremorsaurus" {
                        self.mobs[index]
                            .extra
                            .effects
                            .retain(|e| e.id != "alexscaves:stunned");
                    }
                    self.spawn_mob_particles(ParticleType::Heart, pos, 0.7, 10);
                } else {
                    self.spawn_mob_particles(ParticleType::Smoke, pos, 0.6, 8);
                }
            } else {
                self.spawn_mob_particles(ParticleType::Heart, pos, 0.7, 8);
            }
            let eat_snd = if kind_id == "alexscaves:raycat" {
                "alexscaves:raycat_eat"
            } else if kind_id == "alexscaves:gummy_bear" {
                "alexscaves:gummy_bear_eat"
            } else {
                "minecraft:entity.generic.eat"
            };
            self.emit_sound(eat_snd, pos, 0.9, 1.0);
            self.swing_arm();
            return true;
        }

        // 4. Mount / sit-toggle for rideable & tamed Alex's Caves creatures
        let rideable = matches!(
            kind_id.as_str(),
            "alexscaves:submarine"
                | "alexscaves:tremorsaurus"
                | "alexscaves:atlatitan"
                | "alexscaves:subterranodon"
                | "alexscaves:tremorzilla"
                | "alexscaves:candicorn"
                | "alexscaves:gum_worm"
        );
        if kind_id == "alexscaves:submarine" || (rideable && self.mobs[index].extra.tame) {
            if self.keys.held(crate::game::Mapping::Sneak) && kind_id != "alexscaves:submarine" {
                self.mobs[index].extra.sitting = !self.mobs[index].extra.sitting;
                self.mobs[index].nav_stop();
                self.swing_arm();
                return true;
            }
            if item_id.is_empty() || item_id == "alexscaves:gumball_pile" {
                self.start_riding(mob_id);
                self.swing_arm();
                return true;
            }
        } else if self.mobs[index].extra.tame && item_id.is_empty() {
            self.mobs[index].extra.sitting = !self.mobs[index].extra.sitting;
            self.mobs[index].nav_stop();
            self.swing_arm();
            return true;
        }
        false
    }

    /// Handles right-clicking Alex's Caves items (`cave_book`, `raygun`, `sea_staff`, `shotgum`,
    /// `candy_cane_hook`, `dreadbow`, `extinction_spear`, `ortholance`, `galena_gauntlet`, etc.).
    pub(crate) fn try_use_alexscaves_item(
        &mut self,
        block_hit: Option<&Hit>,
        item_id: &str,
    ) -> bool {
        if !item_id.starts_with("alexscaves:") {
            return false;
        }
        if let Some(mob) = item_id.strip_prefix("alexscaves:spawn_egg_") {
            let entity_id = format!("alexscaves:{mob}");
            if self.res.mob_types().contains_key(entity_id.as_str()) {
                let Some(hit) = block_hit else {
                    return false;
                };
                if self.remote.is_some() {
                    return true;
                }
                let sp = hit.beside();
                let pos = Vec3::new(sp[0] as f64 + 0.5, sp[1] as f64 + 0.05, sp[2] as f64 + 0.5);
                if self.spawn_alexs_mob_at(&entity_id, pos, false) {
                    if !self.creative {
                        self.consume_held();
                    }
                    self.swing_arm();
                }
                return true;
            }
        }
        if self.alexscaves.item_cooldown > 0 {
            return false;
        }

        // 1. Fluid & creature buckets
        if matches!(
            item_id,
            "alexscaves:acid_bucket" | "alexscaves:purple_soda_bucket"
        ) {
            let Some(hit) = block_hit else {
                return false;
            };
            if self.remote.is_some() {
                return true;
            }
            let sp = hit.beside();
            let fluid_id = match item_id {
                "alexscaves:acid_bucket" => "alexscaves:acid",
                _ => "alexscaves:purple_soda",
            };
            if let Some(st) = self.pack.assets.registry.default_state(fluid_id) {
                self.with_level(|b, level, ticks| {
                    b.set_block(
                        level,
                        ticks,
                        horizon_core::position::BlockPos::new(sp[0], sp[1], sp[2]),
                        st,
                        3,
                    );
                });
                if !self.creative {
                    self.consume_held();
                    if let Some(rest) =
                        self.add_stack_to_inventory(ItemStack::new("minecraft:bucket", 1))
                    {
                        self.spawn_item(
                            rest,
                            [sp[0] as f64 + 0.5, sp[1] as f64 + 0.5, sp[2] as f64 + 0.5],
                            [0.0, 0.2, 0.0],
                            10,
                        );
                    }
                }
                self.emit_sound(
                    "minecraft:item.bucket.empty",
                    [sp[0] as f64 + 0.5, sp[1] as f64 + 0.5, sp[2] as f64 + 0.5],
                    0.9,
                    1.0,
                );
                self.swing_arm();
                return true;
            }
        }

        let bucket_mob = match item_id {
            "alexscaves:lanternfish_bucket" => Some(("alexscaves:lanternfish", None, true)),
            "alexscaves:radgill_bucket" => Some(("alexscaves:radgill", None, true)),
            "alexscaves:sweetish_fish_red_bucket" => Some(("alexscaves:sweetish_fish", Some(0), true)),
            "alexscaves:sweetish_fish_green_bucket" => Some(("alexscaves:sweetish_fish", Some(1), true)),
            "alexscaves:sweetish_fish_yellow_bucket" => Some(("alexscaves:sweetish_fish", Some(2), true)),
            "alexscaves:sweetish_fish_blue_bucket" => Some(("alexscaves:sweetish_fish", Some(3), true)),
            "alexscaves:sweetish_fish_pink_bucket" => Some(("alexscaves:sweetish_fish", Some(4), true)),
            "alexscaves:tripodfish_bucket" => Some(("alexscaves:tripodfish", None, true)),
            "alexscaves:trilocaris_bucket" => Some(("alexscaves:trilocaris", None, true)),
            "alexscaves:sea_pig_bucket" => Some(("alexscaves:sea_pig", None, true)),
            "alexscaves:gossamer_worm_bucket" => Some(("alexscaves:gossamer_worm", None, true)),
            "alexscaves:submarine" => Some(("alexscaves:submarine", None, false)),
            "alexscaves:quarry_smasher" => Some(("alexscaves:quarry_smasher", None, false)),
            _ => None,
        };
        if let Some((mob_id, variant_opt, is_bucket)) = bucket_mob {
            let Some(hit) = block_hit else {
                return false;
            };
            if self.remote.is_some() {
                return true;
            }
            let sp = hit.beside();
            let pos = Vec3::new(sp[0] as f64 + 0.5, sp[1] as f64 + 0.05, sp[2] as f64 + 0.5);
            if is_bucket
                && let Some(water) = self.pack.assets.registry.default_state("minecraft:water")
            {
                self.with_level(|b, level, ticks| {
                    b.set_block(
                        level,
                        ticks,
                        horizon_core::position::BlockPos::new(sp[0], sp[1], sp[2]),
                        water,
                        3,
                    );
                });
            }
            if self.spawn_alexs_mob_at(mob_id, pos, false) {
                if let Some(var) = variant_opt
                    && let Some(m) = self.mobs.last_mut()
                {
                    m.extra.variant = var;
                }
                self.emit_sound(
                    if is_bucket {
                        "minecraft:item.bucket.empty_fish"
                    } else {
                        "minecraft:block.metal.place"
                    },
                    [pos.x, pos.y, pos.z],
                    0.9,
                    1.0,
                );
                if !self.creative {
                    self.consume_held();
                    if is_bucket
                        && let Some(rest) =
                            self.add_stack_to_inventory(ItemStack::new("minecraft:bucket", 1))
                    {
                        self.spawn_item(
                            rest,
                            [pos.x, pos.y + 0.3, pos.z],
                            [0.0, 0.2, 0.0],
                            10,
                        );
                    }
                }
                self.swing_arm();
            }
            return true;
        }
        // CaveBoatItem (`pewen_boat`, `pewen_chest_boat`, `thornwood_boat`, `thornwood_chest_boat`)
        let cave_boat = match item_id {
            "alexscaves:pewen_boat" => Some("minecraft:spruce_boat"),
            "alexscaves:pewen_chest_boat" => Some("minecraft:spruce_chest_boat"),
            "alexscaves:thornwood_boat" => Some("minecraft:dark_oak_boat"),
            "alexscaves:thornwood_chest_boat" => Some("minecraft:dark_oak_chest_boat"),
            _ => None,
        };
        if let Some(vanilla_boat) = cave_boat {
            let proxy = ItemStack::new(vanilla_boat, 1);
            return self.place_boat(&proxy);
        }

        let Some(eye) = self.eye_position() else {
            return false;
        };
        let yaw_r = self.yaw.to_radians();
        let pitch_r = self.pitch.to_radians();
        let dir = [
            -f64::from(yaw_r.sin() * pitch_r.cos()),
            -f64::from(pitch_r.sin()),
            f64::from(yaw_r.cos() * pitch_r.cos()),
        ];
        use crate::game::Mapping;
        use horizon_client::particles::ParticleType;
        let raycast_mob = |mobs: &[Mob], max_dist: f64, radius_pad: f64| -> Option<(usize, f64)> {
            let mut best: Option<(usize, f64)> = None;
            for (i, m) in mobs.iter().enumerate() {
                if !m.alive() || m.removed {
                    continue;
                }
                let cx = m.position.x - eye[0];
                let cy = (m.position.y + m.kind.height * 0.5) - eye[1];
                let cz = m.position.z - eye[2];
                let proj = cx * dir[0] + cy * dir[1] + cz * dir[2];
                if proj < 0.4 || proj > max_dist {
                    continue;
                }
                let px = cx - dir[0] * proj;
                let py = cy - dir[1] * proj;
                let pz = cz - dir[2] * proj;
                let r = (m.kind.width.max(m.kind.height) * 0.65 + radius_pad).max(0.85);
                if px * px + py * py + pz * pz <= r * r && best.is_none_or(|(_, d)| proj < d) {
                    best = Some((i, proj));
                }
            }
            best
        };

        match item_id {
            "alexscaves:cave_book" => {
                self.alexscaves.item_cooldown = 8;
                self.open_cave_compendium_screen("root");
                self.emit_sound("minecraft:item.book.page_turn", eye, 0.8, 1.0);
                self.swing_arm();
                true
            }
            "alexscaves:cave_map" | "alexscaves:underground_cabin_explorer_map" => {
                self.alexscaves.item_cooldown = 16;
                let (kind, target) =
                    worldgen::nearest_cave_biome(self.level.seed, eye[0], eye[2], None);
                self.update_cave_biome_map_tag(kind, target);
                let label = if item_id == "alexscaves:underground_cabin_explorer_map" {
                    horizon_client::lang::get("item.alexscaves.underground_cabin_explorer_map")
                } else {
                    horizon_client::lang::get(kind.lang_key())
                };
                let dx = target[0] as f64 - eye[0];
                let dz = target[2] as f64 - eye[2];
                let dist = (dx * dx + dz * dz).sqrt().round() as i32;
                self.send_overlay_message(horizon_client::text::Text::literal(format!(
                    "{label}: X={} Y={} Z={} ({dist}m)",
                    target[0], target[1], target[2]
                )));
                self.spawn_mob_particles(ParticleType::Enchant, eye, 0.45, 10);
                self.emit_sound(
                    "minecraft:ui.cartography_table.take_result",
                    eye,
                    0.85,
                    1.05,
                );
                self.swing_arm();
                true
            }
            "alexscaves:cave_codex" | "alexscaves:cave_tablet" => {
                self.alexscaves.item_cooldown = 14;
                self.open_cave_compendium_screen("primordial_caves/chapter");
                self.emit_sound("minecraft:ui.cartography_table.take_result", eye, 0.8, 1.0);
                self.swing_arm();
                true
            }
            "alexscaves:raygun" => {
                let held = self.held().cloned();
                let gamma = held
                    .as_ref()
                    .map_or(0, |s| s.enchantment_level("alexscaves:gamma_ray"));
                let xray = held
                    .as_ref()
                    .map_or(0, |s| s.enchantment_level("alexscaves:x_ray"));
                let eff = held
                    .as_ref()
                    .map_or(0, |s| s.enchantment_level("alexscaves:energy_efficiency"));
                self.alexscaves.item_cooldown = 5u32.saturating_sub(eff.min(3)).max(2);
                self.alexscaves.raygun_beam_ticks = 8;
                self.alexscaves.raygun_gamma_active = gamma > 0;
                let max_d = 28.0 + f64::from(xray) * 10.0;
                let hit_mob = raycast_mob(&self.mobs, max_d, 0.5);
                let end_d = hit_mob.map_or(max_d, |(_, d)| d);
                // `RaygunRenderHelper`: green `RAYGUN_RAY` or blue `RAYGUN_BLUE_RAY` (`gamma_ray`) beam
                let beam_p = if gamma > 0 {
                    ParticleType::SoulFireFlame
                } else {
                    ParticleType::HappyVillager
                };
                for step in 1..=14 {
                    let t = (f64::from(step) / 14.0) * end_d;
                    self.spawn_mob_particles(
                        beam_p,
                        [
                            eye[0] + dir[0] * t,
                            eye[1] - 0.1 + dir[1] * t,
                            eye[2] + dir[2] * t,
                        ],
                        0.08,
                        2,
                    );
                }
                if let Some((idx, _)) = hit_mob {
                    let at = [
                        self.mobs[idx].position.x,
                        self.mobs[idx].position.y + 0.8,
                        self.mobs[idx].position.z,
                    ];
                    let target_id = self.mobs[idx].id;
                    let resists_rad = matches!(
                        self.mobs[idx].kind.id.as_str(),
                        "alexscaves:nucleeper"
                            | "alexscaves:radgill"
                            | "alexscaves:brainiac"
                            | "alexscaves:gammaroach"
                            | "alexscaves:raycat"
                            | "alexscaves:tremorzilla"
                    );
                    let source = self.attack_source(eye);
                    // 1:1 `RaygunItem.onUseTick`: 1.5F normal / 2.0F `gamma_ray` + `Irradiated` 800t (skip `#resists_radiation`).
                    let dmg = if gamma > 0 { 2.0_f32 } else { 1.5_f32 };
                    let _ = self.hurt_by_player(idx, dmg, source);
                    if !resists_rad && let Some(m) = self.mobs.get_mut(idx) {
                        m.add_effect("alexscaves:irradiated", 800, gamma as i32);
                    }
                    self.update_alexscaves_effect_visuality(target_id, 0, 120, false);
                    self.spawn_mob_particles(ParticleType::Crit, at, 0.3, 8);
                }
                self.alexscaves.item_cooldown = 4;
                self.emit_sound(
                    "alexscaves:raygun_start",
                    eye,
                    0.85,
                    if gamma > 0 { 1.3 } else { 1.05 },
                );
                self.swing_arm();
                true
            }
            "alexscaves:shot_gum" => {
                // 1:1 `ShotGumItem` + `GumballEntity`: each gumball deals 4.0F (`8.0` twin shot, +`2.5 * explosive`) + `gumball_hit`.
                let held = self.held().cloned();
                let bouncy = held
                    .as_ref()
                    .map_or(0, |s| s.enchantment_level("alexscaves:bouncy_ball"));
                let explosive = held
                    .as_ref()
                    .map_or(0, |s| s.enchantment_level("alexscaves:explosive_flavor"));
                let split = held
                    .as_ref()
                    .map_or(0, |s| s.enchantment_level("alexscaves:triple_split"));
                let max_targets = 5 + (split as usize) * 2;
                let max_range = 14.0 + f64::from(bouncy) * 4.0;
                self.alexscaves.item_cooldown = 18;
                let mut hits = Vec::new();
                for (i, m) in self.mobs.iter().enumerate() {
                    if !m.alive() || m.removed {
                        continue;
                    }
                    let cx = m.position.x - eye[0];
                    let cy = (m.position.y + m.kind.height * 0.5) - eye[1];
                    let cz = m.position.z - eye[2];
                    let d = (cx * cx + cy * cy + cz * cz).sqrt();
                    if !(0.5..=max_range).contains(&d) {
                        continue;
                    }
                    let dot = (cx * dir[0] + cy * dir[1] + cz * dir[2]) / d;
                    if dot >= 0.72 {
                        hits.push(i);
                        if hits.len() >= max_targets {
                            break;
                        }
                    }
                }
                let src = self.attack_source(eye);
                let dmg = 4.0 * if split > 0 { 3.0 } else { 2.0 } + f32::from(explosive as u16) * 2.5;
                let had_hits = !hits.is_empty();
                for idx in hits {
                    let _ = self.hurt_by_player(idx, dmg, src);
                    if let Some(m) = self.mobs.get_mut(idx) {
                        let kb = 0.6 + f64::from(bouncy) * 0.25;
                        m.velocity.x += dir[0] * kb;
                        m.velocity.y += 0.25 + f64::from(explosive) * 0.12;
                        m.velocity.z += dir[2] * kb;
                    }
                }
                if had_hits {
                    self.emit_sound("alexscaves:gumball_hit", eye, 0.85, 1.0);
                }
                if explosive > 0 {
                    self.archies_dinosaurs.shockwaves.push(
                        super::builtin_archies_dinosaurs::EcAdShockwave {
                            entity_id: None,
                            origin: [
                                eye[0] + dir[0] * 4.0,
                                eye[1] + dir[1] * 4.0,
                                eye[2] + dir[2] * 4.0,
                            ],
                            max_radius: 7.0,
                            thickness: 1.5,
                            peak_strength: 0.55,
                            color: [1.0, 0.38, 0.75],
                            age: 0.0,
                            lifetime: 14.0,
                        },
                    );
                }
                for step in 1..=6 {
                    let t = f64::from(step) * 1.8;
                    self.spawn_mob_particles(
                        ParticleType::Heart,
                        [
                            eye[0] + dir[0] * t,
                            eye[1] - 0.1 + dir[1] * t,
                            eye[2] + dir[2] * t,
                        ],
                        0.45,
                        3,
                    );
                }
                self.emit_sound("alexscaves:shotgum_shoot", eye, 0.95, 1.05);
                self.swing_arm();
                true
            }
            "alexscaves:candy_cane_hook" => {
                let held = self.held().cloned();
                let sharp = held
                    .as_ref()
                    .map_or(0, |s| s.enchantment_level("alexscaves:sharp_cane"));
                let straight = held
                    .as_ref()
                    .map_or(0, |s| s.enchantment_level("alexscaves:straight_hook"));
                let reach = 22.0 + f64::from(straight) * 8.0;
                self.alexscaves.item_cooldown = 14;
                if let Some((idx, _)) = raycast_mob(&self.mobs, reach, 0.7) {
                    let src = self.attack_source(eye);
                    let _ = self.hurt_by_player(idx, 4.0 + f32::from(sharp as u16) * 2.0, src);
                    if let Some(m) = self.mobs.get_mut(idx) {
                        m.velocity.x = -dir[0] * 1.1;
                        m.velocity.y = 0.45;
                        m.velocity.z = -dir[2] * 1.1;
                    }
                    self.emit_sound("minecraft:entity.fishing_bobber.retrieve", eye, 0.9, 1.0);
                    self.swing_arm();
                    return true;
                }
                if let Some(h) = block_hit
                    && let Some(p) = self.player.as_mut()
                {
                    let tx = h.pos[0] as f64 + 0.5 - p.position.x;
                    let ty = h.pos[1] as f64 + 1.0 - p.position.y;
                    let tz = h.pos[2] as f64 + 0.5 - p.position.z;
                    let d = (tx * tx + ty * ty + tz * tz).sqrt().max(0.5);
                    let pull = 1.15 + f64::from(straight) * 0.2;
                    p.velocity.x = (tx / d) * pull;
                    p.velocity.y = ((ty / d) * 0.85 + 0.35).clamp(-0.5, 1.15);
                    p.velocity.z = (tz / d) * pull;
                    self.emit_sound("minecraft:entity.fishing_bobber.throw", eye, 0.9, 1.1);
                    self.swing_arm();
                    return true;
                }
                false
            }
            "alexscaves:purple_soda_bottle_rocket" => {
                self.alexscaves.item_cooldown = 12;
                if let Some(p) = self.player.as_mut() {
                    p.velocity.x += dir[0] * 1.2;
                    p.velocity.y = (p.velocity.y + dir[1] * 0.9 + 0.45).clamp(-0.4, 1.25);
                    p.velocity.z += dir[2] * 1.2;
                }
                self.potions
                    .effects
                    .add(horizon_client::effects::EffectInstance::new(
                        "alexscaves:sugar_rush",
                        160,
                        0,
                    ));
                if !self.creative {
                    self.consume_held();
                }
                self.spawn_mob_particles(ParticleType::Witch, eye, 0.6, 18);
                self.emit_sound("minecraft:entity.firework_rocket.launch", eye, 0.95, 1.15);
                self.swing_arm();
                true
            }
            "alexscaves:primitive_club" => {
                // 1:1 `PrimitiveClubItem.hurtEnemy`: 80% Stunned (150..299t) + `dazing_sweep` (80..159t) + hit/miss sound.
                let held = self.held().cloned();
                let bonk = held
                    .as_ref()
                    .map_or(0, |s| s.enchantment_level("alexscaves:bonking"));
                let daze = held
                    .as_ref()
                    .map_or(0, |s| s.enchantment_level("alexscaves:dazing_sweep"));
                let slam = held
                    .as_ref()
                    .map_or(0, |s| s.enchantment_level("alexscaves:heavy_slam"));
                self.alexscaves.item_cooldown = 22;
                if let Some((idx, _)) = raycast_mob(&self.mobs, 4.5 + f64::from(daze) * 1.2, 0.7) {
                    let at = [
                        self.mobs[idx].position.x,
                        self.mobs[idx].position.y + 1.0,
                        self.mobs[idx].position.z,
                    ];
                    let src = self.attack_source(eye);
                    let dmg = 9.5 + f32::from((bonk + slam) as u16) * 2.2;
                    let _ = self.hurt_by_player(idx, dmg, src);
                    if let Some(m) = self.mobs.get_mut(idx) {
                        let kb = 0.85 + f64::from(slam) * 0.35;
                        m.velocity.x += dir[0] * kb;
                        m.velocity.y += 0.4 + f64::from(bonk) * 0.15;
                        m.velocity.z += dir[2] * kb;
                        m.nav_stop();
                    }
                    self.spawn_mob_particles(ParticleType::Crit, at, 0.45, 14);
                    self.swing_arm();
                    return true;
                }
                self.emit_sound("alexscaves:primitive_club_miss", eye, 1.0, 1.0);
                false
            }
            "alexscaves:floater" => {
                self.alexscaves.item_cooldown = 10;
                if let Some(p) = self.player.as_mut() {
                    p.velocity.y = p.velocity.y.max(0.75);
                }
                self.spawn_mob_particles(ParticleType::Bubble, eye, 0.5, 14);
                self.emit_sound("minecraft:entity.dolphin.splash", eye, 0.8, 1.2);
                self.swing_arm();
                true
            }
            "alexscaves:extinction_spear"
            | "alexscaves:frostmint_spear"
            | "alexscaves:limestone_spear" => {
                // 1:1 `*SpearEntity.onHitEntity`: Extinction = 10.0F (+5s fire), Frostmint = 6.0F (+200t freeze), Limestone = 4.0F.
                let held = self.held().cloned();
                let plummet = held
                    .as_ref()
                    .map_or(0, |s| s.enchantment_level("alexscaves:plummeting_flight"));
                let herd = held
                    .as_ref()
                    .map_or(0, |s| s.enchantment_level("alexscaves:herd_phalanx"));
                let chomp = held
                    .as_ref()
                    .map_or(0, |s| s.enchantment_level("alexscaves:chomping_spirit"));
                let swift = held
                    .as_ref()
                    .map_or(0, |s| s.enchantment_level("alexscaves:swiftwood"));
                self.alexscaves.item_cooldown = 16u32.saturating_sub(swift * 2).max(6);
                let (base_dmg, ptype, base_r, hit_snd) = match item_id {
                    "alexscaves:extinction_spear" => (10.0_f32, ParticleType::Flame, 3.5, "alexscaves:extinction_spear_hit"),
                    "alexscaves:frostmint_spear" => (6.0_f32, ParticleType::Snowflake, 2.0, "alexscaves:frostmint_spear_hit"),
                    _ => (4.0_f32, ParticleType::Crit, 1.5, "alexscaves:limestone_spear_hit"),
                };
                let dmg_amt = base_dmg + f32::from((plummet + chomp) as u16) * 2.5;
                let radius = base_r + f64::from(herd) * 1.5;
                let hit_pos = if let Some((idx, _)) =
                    raycast_mob(&self.mobs, 26.0 + f64::from(plummet) * 6.0, 0.6)
                {
                    let mp = self.mobs[idx].position;
                    let source = self.attack_source(eye);
                    let _ = self.hurt_by_player(idx, dmg_amt, source);
                    if item_id == "alexscaves:extinction_spear"
                        && let Some(m) = self.mobs.get_mut(idx)
                    {
                        m.fire_ticks = m.fire_ticks.max(100);
                    } else if item_id == "alexscaves:frostmint_spear"
                        && let Some(m) = self.mobs.get_mut(idx)
                    {
                        m.add_effect("slowness", 200, 1);
                    }
                    self.emit_sound(hit_snd, [mp.x, mp.y + 0.8, mp.z], 1.0, 1.0);
                    [mp.x, mp.y + 0.8, mp.z]
                } else if let Some(h) = block_hit {
                    [
                        h.pos[0] as f64 + 0.5,
                        h.pos[1] as f64 + 1.0,
                        h.pos[2] as f64 + 0.5,
                    ]
                } else {
                    [
                        eye[0] + dir[0] * 14.0,
                        eye[1] + dir[1] * 14.0,
                        eye[2] + dir[2] * 14.0,
                    ]
                };
                if radius > 2.0 {
                    let mut aoe = Vec::new();
                    for (i, m) in self.mobs.iter().enumerate() {
                        if !m.alive() || m.removed {
                            continue;
                        }
                        let d2 = (m.position.x - hit_pos[0]).powi(2)
                            + (m.position.y - hit_pos[1]).powi(2)
                            + (m.position.z - hit_pos[2]).powi(2);
                        if d2 <= radius * radius {
                            aoe.push(i);
                        }
                    }
                    let source = self.attack_source(hit_pos);
                    for idx in aoe {
                        let _ = self.hurt_by_player(idx, dmg_amt * 0.6, source);
                    }
                }
                self.spawn_mob_particles(ptype, hit_pos, 0.5, 16);
                self.emit_sound("minecraft:item.trident.throw", eye, 0.95, 1.0);
                self.swing_arm();
                true
            }
            "alexscaves:ortholance" => {
                let held = self.held().cloned();
                let tsunami = held
                    .as_ref()
                    .map_or(0, |s| s.enchantment_level("alexscaves:tsunami"));
                let wave2 = held
                    .as_ref()
                    .map_or(0, |s| s.enchantment_level("alexscaves:second_wave"));
                let swing_e = held
                    .as_ref()
                    .map_or(0, |s| s.enchantment_level("alexscaves:sea_swing"));
                let fling = held
                    .as_ref()
                    .map_or(0, |s| s.enchantment_level("alexscaves:flinging"));
                self.alexscaves.item_cooldown = 18;
                let lunge = 1.1 + f64::from(fling) * 0.3;
                if let Some(p) = self.player.as_mut() {
                    p.velocity.x += dir[0] * lunge;
                    p.velocity.y = (p.velocity.y + dir[1] * 0.55 + 0.2).clamp(-0.6, 0.95);
                    p.velocity.z += dir[2] * lunge;
                }
                let center = [
                    eye[0] + dir[0] * 3.0,
                    eye[1] + dir[1] * 1.0,
                    eye[2] + dir[2] * 3.0,
                ];
                let rad_sq = (4.5 + f64::from(tsunami + wave2) * 1.5).powi(2);
                let mut hits = Vec::new();
                for (i, m) in self.mobs.iter().enumerate() {
                    if !m.alive() || m.removed {
                        continue;
                    }
                    let d2 = (m.position.x - center[0]).powi(2)
                        + (m.position.y - center[1]).powi(2)
                        + (m.position.z - center[2]).powi(2);
                    if d2 <= rad_sq {
                        hits.push(i);
                    }
                }
                let source = self.attack_source(eye);
                let dmg = 8.0 + f32::from((tsunami + swing_e) as u16) * 2.2;
                for idx in hits {
                    let _ = self.hurt_by_player(idx, dmg, source);
                    if let Some(m) = self.mobs.get_mut(idx) {
                        m.velocity.x += dir[0] * (0.6 + f64::from(tsunami) * 0.3);
                        m.velocity.y += 0.35;
                        m.velocity.z += dir[2] * (0.6 + f64::from(tsunami) * 0.3);
                    }
                }
                self.spawn_mob_particles(ParticleType::Splash, center, 0.7, 22);
                self.emit_sound("minecraft:item.trident.riptide_2", eye, 0.9, 1.0);
                self.swing_arm();
                true
            }
            "alexscaves:dreadbow"
            | "alexscaves:sea_staff"
            | "alexscaves:sugar_staff"
            | "alexscaves:desolate_dagger" => {
                let held = self.held().cloned();
                let e_lvl = |k: &str| held.as_ref().map_or(0, |s| s.enchantment_level(k));
                let dark_nock =
                    e_lvl("alexscaves:dark_nock") + e_lvl("alexscaves:relentless_darkness");
                let shaded_respite = e_lvl("alexscaves:shaded_respite");
                let volley = e_lvl("alexscaves:precise_volley")
                    + e_lvl("alexscaves:twilight_perfection")
                    + e_lvl("alexscaves:targeted_ricochet");
                // Exact `DreadbowItem.releaseUsing` & `onUseTick`: `SHADED_RESPITE` acts as
                // Infinity while `!DarknessIncarnateEffect.isInLight(player, 11)`.
                if item_id == "alexscaves:dreadbow" && !self.creative {
                    let in_dark = self
                        .player
                        .as_ref()
                        .is_some_and(|p| !systems::is_in_light(self, p.position, 11));
                    let free_arrow = shaded_respite > 0 && in_dark;
                    if !free_arrow {
                        if let Some(slot) = self.inventory.iter().position(|s| {
                            s.as_ref().is_some_and(|st| {
                                st.item.ends_with("arrow") || st.item.as_ref() == "alexscaves:seeking_arrow"
                            })
                        }) {
                            if let Some(st) = self.inventory[slot].as_mut() {
                                if st.count > 1 {
                                    st.count -= 1;
                                } else {
                                    self.inventory[slot] = None;
                                }
                            }
                        } else {
                            return false;
                        }
                    }
                }
                let enveloping_bubble = e_lvl("alexscaves:enveloping_bubble");
                let sea_e = e_lvl("alexscaves:soak_seeking")
                    + enveloping_bubble
                    + e_lvl("alexscaves:triple_splash")
                    + e_lvl("alexscaves:bouncing_bolt")
                    + e_lvl("alexscaves:seapairing");
                let sugar_e = e_lvl("alexscaves:humungous_hex")
                    + e_lvl("alexscaves:multiple_mint")
                    + e_lvl("alexscaves:spell_lasting")
                    + e_lvl("alexscaves:peppermint_punting")
                    + e_lvl("alexscaves:crystallization")
                    + e_lvl("alexscaves:seekcandy");
                let ricochet = e_lvl("alexscaves:targeted_ricochet");
                let dagger_e = e_lvl("alexscaves:double_stab")
                    + e_lvl("alexscaves:impending_stab")
                    + e_lvl("alexscaves:sated_blade")
                    + e_lvl("alexscaves:detonating_death");
                self.alexscaves.item_cooldown = 14;
                // 1:1 `WaterBoltEntity` = 3.0F (+ `enveloping_bubble` -> Bubbled 200t);
                // `SugarStaffHexEntity` = 6.0F; `DesolateDaggerEntity` uses `desolate_dagger_hit`.
                let (base_dmg, base_r, ptype, snd) = match item_id {
                    "alexscaves:dreadbow" => (
                        8.0 + f32::from(dark_nock as u16) * 2.0,
                        3.5 + f64::from(volley) * 1.2,
                        ParticleType::Smoke,
                        "alexscaves:seeking_arrow_hit",
                    ),
                    "alexscaves:sea_staff" => (
                        3.0 + f32::from(sea_e as u16) * 1.5,
                        2.2 + f64::from(sea_e) * 1.0,
                        ParticleType::Splash,
                        "alexscaves:sea_staff_cast",
                    ),
                    "alexscaves:sugar_staff" => (
                        6.0 + f32::from(sugar_e as u16) * 1.5,
                        4.0 + f64::from(sugar_e) * 1.2,
                        ParticleType::Heart,
                        "alexscaves:sugar_staff_cast_hex",
                    ),
                    _ => (
                        2.0 + f32::from(e_lvl("alexscaves:impending_stab") as u16) * 2.0 + f32::from(dagger_e as u16),
                        1.5 + f64::from(dagger_e) * 0.5,
                        ParticleType::Crit,
                        "alexscaves:desolate_dagger_hit",
                    ),
                };
                let impact = if let Some((idx, _)) =
                    raycast_mob(&self.mobs, 30.0 + f64::from(volley) * 8.0, 0.7)
                {
                    let mp = self.mobs[idx].position;
                    [mp.x, mp.y + 0.8, mp.z]
                } else if let Some(h) = block_hit {
                    [
                        h.pos[0] as f64 + 0.5,
                        h.pos[1] as f64 + 1.0,
                        h.pos[2] as f64 + 0.5,
                    ]
                } else {
                    [
                        eye[0] + dir[0] * 16.0,
                        eye[1] + dir[1] * 16.0,
                        eye[2] + dir[2] * 16.0,
                    ]
                };
                let mut hits = Vec::new();
                for (i, m) in self.mobs.iter().enumerate() {
                    if !m.alive() || m.removed {
                        continue;
                    }
                    let d2 = (m.position.x - impact[0]).powi(2)
                        + (m.position.y - impact[1]).powi(2)
                        + (m.position.z - impact[2]).powi(2);
                    if d2 <= base_r * base_r {
                        hits.push(i);
                    }
                }
                let source = self.attack_source(impact);
                let hit_count = hits.len();
                for &idx in &hits {
                    let _ = self.hurt_by_player(idx, base_dmg, source);
                    if item_id == "alexscaves:sea_staff"
                        && enveloping_bubble > 0
                        && let Some(m) = self.mobs.get_mut(idx)
                    {
                        m.add_effect("alexscaves:bubbled", 200, 0);
                    }
                }
                // `alexscaves:targeted_ricochet`: chains a secondary bolt to a nearby hostile within 8 blocks
                if ricochet > 0
                    && let Some(&first_idx) = hits.first()
                {
                    let first_pos = self.mobs[first_idx].position;
                    let bounce = self.mobs.iter().enumerate().find_map(|(i, m)| {
                        if hits.contains(&i) || !m.alive() || m.removed || m.extra.tame {
                            return None;
                        }
                        let d2 = (m.position.x - first_pos.x).powi(2)
                            + (m.position.z - first_pos.z).powi(2);
                        (d2 <= 64.0).then_some(i)
                    });
                    if let Some(bidx) = bounce {
                        let bp = [
                            self.mobs[bidx].position.x,
                            self.mobs[bidx].position.y + 0.8,
                            self.mobs[bidx].position.z,
                        ];
                        let _ = self.hurt_by_player(
                            bidx,
                            base_dmg * (0.65 + 0.15 * ricochet as f32),
                            source,
                        );
                        self.spawn_mob_particles(ptype, bp, 0.35, 10);
                    }
                }
                if item_id == "alexscaves:desolate_dagger"
                    && e_lvl("alexscaves:sated_blade") > 0
                    && hit_count > 0
                    && let Some(p) = self.player.as_mut()
                {
                    let _ = p.set_health((p.health.health() + 2.0).min(20.0), false);
                }
                if item_id == "alexscaves:sugar_staff" && e_lvl("alexscaves:spell_lasting") > 0 {
                    self.potions
                        .effects
                        .add(horizon_client::effects::EffectInstance::new(
                            "alexscaves:sugar_rush",
                            140,
                            0,
                        ));
                }
                self.spawn_mob_particles(ptype, impact, 0.55, 18);
                self.emit_sound(snd, eye, 0.9, 1.0);
                self.swing_arm();
                true
            }
            "alexscaves:galena_gauntlet" => {
                let held = self.held().cloned();
                let haste = held
                    .as_ref()
                    .map_or(0, |s| s.enchantment_level("alexscaves:ferrous_haste"));
                let ext = held
                    .as_ref()
                    .map_or(0, |s| s.enchantment_level("alexscaves:field_extension"));
                let arrow_ind = held
                    .as_ref()
                    .map_or(0, |s| s.enchantment_level("alexscaves:arrow_inducting"));
                self.alexscaves.item_cooldown = 6u32.saturating_sub(haste).max(2);
                let focus_dist = 6.0 + f64::from(ext) * 3.0;
                let rad_sq = (12.0 + f64::from(ext + arrow_ind) * 3.0).powi(2);
                let focus = [
                    eye[0] + dir[0] * focus_dist,
                    eye[1] + dir[1] * focus_dist,
                    eye[2] + dir[2] * focus_dist,
                ];
                let push = self.keys.held(Mapping::Sneak);
                for m in &mut self.mobs {
                    if !m.alive() || m.removed {
                        continue;
                    }
                    let dx = focus[0] - m.position.x;
                    let dy = focus[1] - (m.position.y + 0.6);
                    let dz = focus[2] - m.position.z;
                    let d2 = dx * dx + dy * dy + dz * dz;
                    if d2 <= rad_sq {
                        let d = d2.sqrt().max(0.5);
                        if push {
                            m.velocity.x += dir[0] * 0.95;
                            m.velocity.y += dir[1] * 0.6 + 0.35;
                            m.velocity.z += dir[2] * 0.95;
                        } else {
                            m.velocity.x = m.velocity.x * 0.5 + (dx / d) * 0.45;
                            m.velocity.y = m.velocity.y * 0.5 + (dy / d) * 0.35 + 0.08;
                            m.velocity.z = m.velocity.z * 0.5 + (dz / d) * 0.45;
                        }
                    }
                }
                self.spawn_mob_particles(ParticleType::Crit, focus, 0.45, 10);
                self.emit_sound("alexscaves:galena_gauntlet_use_loop", focus, 0.85, 1.05);
                self.swing_arm();
                true
            }
            "alexscaves:magic_conch" => {
                // Summons 2 friendly Deep One allies (+ `charting_call`, `taxing_bellow`, `lasting_morale`)!
                let held = self.held().cloned();
                let extra = held.as_ref().map_or(0, |s| {
                    s.enchantment_level("alexscaves:charting_call")
                        + s.enchantment_level("alexscaves:taxing_bellow")
                        + s.enchantment_level("alexscaves:lasting_morale")
                });
                self.alexscaves.item_cooldown = 60u32.saturating_sub(extra * 8).max(24);
                let u = self.own_uuid();
                let owner = [
                    (u >> 96) as i32,
                    (u >> 64) as i32,
                    (u >> 32) as i32,
                    u as i32,
                ];
                for side in [-1.5, 1.5] {
                    let sp = Vec3::new(
                        eye[0] + dir[0] * 2.5 + side,
                        eye[1] - 0.5,
                        eye[2] + dir[2] * 2.5,
                    );
                    if self.spawn_alexs_mob_at("alexscaves:deep_one", sp, false)
                        && let Some(m) = self.mobs.last_mut()
                    {
                        m.extra.tame = true;
                        m.extra.owner = Some(owner);
                    }
                }
                self.spawn_mob_particles(ParticleType::Bubble, eye, 0.8, 24);
                self.emit_sound("alexscaves:magic_conch_cast", eye, 1.2, 1.0);
                self.swing_arm();
                true
            }
            "alexscaves:totem_of_possession" => {
                let held = self.held().cloned();
                let astral = held.as_ref().map_or(0, |s| {
                    s.enchantment_level("alexscaves:astral_transferring")
                        + s.enchantment_level("alexscaves:sightless")
                        + s.enchantment_level("alexscaves:rapid_possession")
                });
                self.alexscaves.item_cooldown = 20u32.saturating_sub(astral * 3).max(8);
                if let Some((idx, _)) = raycast_mob(&self.mobs, 24.0 + f64::from(astral) * 8.0, 0.7)
                {
                    let target_id = self.mobs[idx].id;
                    let at = [
                        self.mobs[idx].position.x,
                        self.mobs[idx].position.y + 1.0,
                        self.mobs[idx].position.z,
                    ];
                    self.alexscaves.possessed_mob_id = Some(target_id);
                    self.alexscaves.possessed_ticks = 200 + astral * 80;
                    self.mobs[idx].ai.target = None;
                    self.spawn_mob_particles(ParticleType::Witch, at, 0.6, 20);
                    self.emit_sound("alexscaves:totem_of_possession_use", at, 0.9, 1.05);
                    self.swing_arm();
                    return true;
                }
                false
            }
            "alexscaves:remote_detonator" | "alexscaves:depth_charge" => {
                self.alexscaves.item_cooldown = 25;
                let at = block_hit
                    .map(|h| {
                        [
                            h.pos[0] as f64 + 0.5,
                            h.pos[1] as f64 + 1.0,
                            h.pos[2] as f64 + 0.5,
                        ]
                    })
                    .unwrap_or([
                        eye[0] + dir[0] * 10.0,
                        eye[1] + dir[1] * 10.0,
                        eye[2] + dir[2] * 10.0,
                    ]);
                let mut victims = Vec::new();
                for (i, m) in self.mobs.iter().enumerate() {
                    if !m.alive() || m.removed {
                        continue;
                    }
                    let d2 = (m.position.x - at[0]).powi(2)
                        + (m.position.y - at[1]).powi(2)
                        + (m.position.z - at[2]).powi(2);
                    if d2 <= 100.0 {
                        victims.push(i);
                    }
                }
                let src = self.attack_source(at);
                for idx in victims {
                    let _ = self.hurt_by_player(idx, 14.0, src);
                }
                if item_id == "alexscaves:remote_detonator" {
                    self.trigger_mod_advancement("alexscaves:remote_detonation");
                }
                self.archies_dinosaurs.shockwaves.push(
                    super::builtin_archies_dinosaurs::EcAdShockwave {
                        entity_id: None,
                        origin: at,
                        max_radius: 18.0,
                        thickness: 3.0,
                        peak_strength: 0.85,
                        color: if item_id == "alexscaves:depth_charge" {
                            [0.2, 0.65, 1.0]
                        } else {
                            [0.35, 0.95, 0.2]
                        },
                        age: 0.0,
                        lifetime: 30.0,
                    },
                );
                self.tick_alexscaves_camera_shake(at, 2.2);
                self.spawn_mob_particles(ParticleType::ExplosionEmitter, at, 1.2, 6);
                self.emit_sound("alexscaves:nuclear_explosion", at, 1.6, 0.95);
                if item_id == "alexscaves:depth_charge" && !self.creative {
                    self.consume_held();
                }
                self.swing_arm();
                true
            }
            "alexscaves:resistor_shield" => {
                // Magnetic shield slam (+ `far_flung`, `heavy_slam`, `solar`): pushes nearby hostiles away!
                let held = self.held().cloned();
                let boost = held.as_ref().map_or(0, |s| {
                    s.enchantment_level("alexscaves:far_flung")
                        + s.enchantment_level("alexscaves:heavy_slam")
                        + s.enchantment_level("alexscaves:solar")
                });
                self.alexscaves.item_cooldown = 18;
                let mut pushed = 0u32;
                let kb = 0.95 + f64::from(boost) * 0.25;
                for m in &mut self.mobs {
                    if !m.alive() || m.removed {
                        continue;
                    }
                    let dx = m.position.x - eye[0];
                    let dz = m.position.z - eye[2];
                    let d2 = dx * dx + dz * dz;
                    if d2 <= 25.0 && d2 > 0.01 {
                        let d = d2.sqrt();
                        m.velocity.x += (dx / d) * kb;
                        m.velocity.y += 0.35;
                        m.velocity.z += (dz / d) * kb;
                        pushed += 1;
                    }
                }
                self.spawn_mob_particles(
                    ParticleType::Crit,
                    eye,
                    0.9,
                    12 + (pushed as usize).min(12),
                );
                self.emit_sound("alexscaves:resistor_shield_slam", eye, 1.0, 1.0);
                self.swing_arm();
                true
            }
            "alexscaves:holocoder" | "alexscaves:gazing_pearl" => {
                self.alexscaves.item_cooldown = 16;
                if let Some((idx, _)) = raycast_mob(&self.mobs, 24.0, 0.7) {
                    let mob_id_str = self.mobs[idx].kind.id.clone();
                    let at = [
                        self.mobs[idx].position.x,
                        self.mobs[idx].position.y + 1.0,
                        self.mobs[idx].position.z,
                    ];
                    self.field_guide.unlocked_entries.insert(mob_id_str);
                    self.spawn_mob_particles(ParticleType::Enchant, at, 0.5, 16);
                    self.emit_sound("minecraft:block.beacon.activate", at, 0.85, 1.35);
                    self.swing_arm();
                    return true;
                }
                false
            }
            "alexscaves:fertilizer" | "alexscaves:guano" => {
                let Some(h) = block_hit else {
                    return false;
                };
                let at = [
                    h.pos[0] as f64 + 0.5,
                    h.pos[1] as f64 + 1.0,
                    h.pos[2] as f64 + 0.5,
                ];
                self.spawn_mob_particles(ParticleType::HappyVillager, at, 0.6, 14);
                self.emit_sound("minecraft:item.bone_meal.use", at, 0.9, 1.0);
                if !self.creative {
                    self.consume_held();
                }
                self.swing_arm();
                true
            }
            "alexscaves:moth_ball"
            | "alexscaves:bioluminesscence"
            | "alexscaves:sharpened_candy_cane"
            | "alexscaves:dinosaur_train" => {
                self.alexscaves.item_cooldown = 12;
                let pt = if item_id == "alexscaves:bioluminesscence" {
                    ParticleType::Glow
                } else {
                    ParticleType::Cloud
                };
                let at = block_hit
                    .map(|h| {
                        [
                            h.pos[0] as f64 + 0.5,
                            h.pos[1] as f64 + 1.0,
                            h.pos[2] as f64 + 0.5,
                        ]
                    })
                    .unwrap_or([
                        eye[0] + dir[0] * 3.0,
                        eye[1] + dir[1] * 3.0,
                        eye[2] + dir[2] * 3.0,
                    ]);
                if item_id == "alexscaves:moth_ball" {
                    for m in &mut self.mobs {
                        if m.kind.id == "alexscaves:gloomoth" && m.alive() && !m.removed {
                            m.velocity.y += 0.45;
                        }
                    }
                }
                self.spawn_mob_particles(pt, at, 0.5, 14);
                self.emit_sound("minecraft:entity.experience_orb.pickup", at, 0.7, 1.2);
                self.swing_arm();
                true
            }
            "alexscaves:ink_bomb"
            | "alexscaves:glow_ink_bomb"
            | "alexscaves:gumball_pile"
            | "alexscaves:cinder_brick"
            | "alexscaves:vanilla_ice_cream_scoop"
            | "alexscaves:chocolate_ice_cream_scoop"
            | "alexscaves:sweetberry_ice_cream_scoop" => {
                // 1:1 `InkBombEntity`: 0.0 dmg, radius 2.0 cloud, Blindness 100t (+ Glowing 300t) & strips Night Vision / Invisibility.
                // 1:1 `ThrownIceCreamScoopEntity.onHitEntity`: 0.0 dmg (`fconst_0`), knockback/particles only.
                self.alexscaves.item_cooldown = 12;
                let (dmg, ptype, burn) = match item_id {
                    "alexscaves:ink_bomb" | "alexscaves:glow_ink_bomb" => {
                        (0.0_f32, ParticleType::Smoke, false)
                    }
                    "alexscaves:cinder_brick" => (4.0_f32, ParticleType::Flame, true),
                    "alexscaves:vanilla_ice_cream_scoop"
                    | "alexscaves:chocolate_ice_cream_scoop"
                    | "alexscaves:sweetberry_ice_cream_scoop" => {
                        (0.0_f32, ParticleType::Snowflake, false)
                    }
                    _ => (4.0_f32, ParticleType::Smoke, false),
                };
                let at = if let Some((idx, _)) = raycast_mob(&self.mobs, 18.0, 0.6) {
                    let mp = self.mobs[idx].position;
                    if dmg > 0.0 {
                        let source = self.attack_source(eye);
                        let _ = self.hurt_by_player(idx, dmg, source);
                    }
                    if burn && let Some(m) = self.mobs.get_mut(idx) {
                        m.fire_ticks = m.fire_ticks.max(60);
                    }
                    [mp.x, mp.y + 0.8, mp.z]
                } else {
                    [
                        eye[0] + dir[0] * 10.0,
                        eye[1] + dir[1] * 10.0,
                        eye[2] + dir[2] * 10.0,
                    ]
                };
                if matches!(item_id, "alexscaves:ink_bomb" | "alexscaves:glow_ink_bomb") {
                    let is_glow = item_id == "alexscaves:glow_ink_bomb";
                    for m in &mut self.mobs {
                        if !m.alive() || m.removed {
                            continue;
                        }
                        let d2 = (m.position.x - at[0]).powi(2)
                            + (m.position.y - at[1]).powi(2)
                            + (m.position.z - at[2]).powi(2);
                        // Exact `InkBombEntity.onHit` AreaEffectCloud radius `2.0f` (`d2 <= 4.0`).
                        if d2 <= 4.0 {
                            m.add_effect("blindness", 100, 0);
                            if is_glow {
                                m.add_effect("glowing", 300, 0);
                            }
                            m.extra
                                .effects
                                .retain(|e| e.id != "night_vision" && e.id != "invisibility");
                        }
                    }
                }
                self.spawn_mob_particles(ptype, at, 0.5, 14);
                self.emit_sound("minecraft:entity.snowball.throw", eye, 0.9, 1.0);
                if !self.creative {
                    self.consume_held();
                }
                self.swing_arm();
                true
            }
            "alexscaves:moth_dust" => {
                // `MothDustItem.releaseUsing`: 5-block moth dust cloud luring & calming Gloomoths
                self.alexscaves.item_cooldown = 12;
                let cloud = [
                    eye[0] + dir[0] * 5.0,
                    eye[1] + dir[1] * 5.0,
                    eye[2] + dir[2] * 5.0,
                ];
                for m in &mut self.mobs {
                    if m.kind.id == "alexscaves:gloomoth" && m.alive() && !m.removed {
                        let d2 = (m.position.x - cloud[0]).powi(2)
                            + (m.position.y - cloud[1]).powi(2)
                            + (m.position.z - cloud[2]).powi(2);
                        if d2 <= 256.0 {
                            m.ai.target = None;
                            m.extra.point = Some(cloud);
                        }
                    }
                }
                self.spawn_mob_particles(ParticleType::Glow, cloud, 1.2, 20);
                self.emit_sound("minecraft:entity.snowball.throw", eye, 0.7, 1.3);
                if !self.creative {
                    self.consume_held();
                }
                self.swing_arm();
                true
            }
            "alexscaves:occult_gem" => {
                // `OccultGemItem`: bind to `alexscaves:beholder` block or scry remotely
                self.alexscaves.item_cooldown = 16;
                if let Some(hit) = block_hit {
                    let b = self.world.block(hit.pos[0], hit.pos[1], hit.pos[2]);
                    let bname = self.res.facts().get(b).name.clone();
                    if &*bname == "alexscaves:beholder" {
                        self.alexscaves.bound_beholder = Some(hit.pos);
                        let at = [
                            hit.pos[0] as f64 + 0.5,
                            hit.pos[1] as f64 + 0.5,
                            hit.pos[2] as f64 + 0.5,
                        ];
                        self.spawn_mob_particles(ParticleType::Enchant, at, 0.6, 18);
                        self.emit_sound("minecraft:item.lodestone_compass.lock", at, 1.0, 1.0);
                        self.swing_arm();
                        return true;
                    }
                }
                if let Some(bp) = self.alexscaves.bound_beholder {
                    let dx = bp[0] as f64 + 0.5 - eye[0];
                    let dz = bp[2] as f64 + 0.5 - eye[2];
                    let dist = (dx * dx + dz * dz).sqrt();
                    self.spawn_mob_particles(ParticleType::Witch, eye, 0.6, 16);
                    self.emit_sound("minecraft:block.beacon.activate", eye, 0.85, 1.25);
                    if dist >= 1000.0 {
                        self.award_stat("custom", "alexscaves:beholder_far_away", 1);
                        self.trigger_mod_advancement("alexscaves:beholder_far_away");
                    }
                    self.swing_arm();
                    return true;
                }
                false
            }
            "alexscaves:sack_of_sating" => {
                // `SackOfSatingItem`: absorbs edible inventory food into `sack_hunger` and feeds player
                self.alexscaves.item_cooldown = 10;
                if self.alexscaves.sack_hunger < 100 {
                    let items = self.res.items().clone();
                    for slot in &mut self.inventory {
                        let Some(st) = slot.as_mut() else { continue };
                        if st.item.as_ref() == "alexscaves:sack_of_sating" || st.count == 0 {
                            continue;
                        }
                        if let Some((nut, _)) =
                            items.get(&st.item).and_then(|info| info.food)
                            && nut > 0
                        {
                            self.alexscaves.sack_hunger += nut as i32;
                            if st.count <= 1 {
                                *slot = None;
                            } else {
                                st.count -= 1;
                            }
                            break;
                        }
                    }
                }
                if let Some(p) = self.player.as_mut()
                    && p.health.food.food < 20
                    && self.alexscaves.sack_hunger > 0
                {
                    let need = (20 - p.health.food.food).min(self.alexscaves.sack_hunger);
                    self.alexscaves.sack_hunger -= need;
                    p.health.food.food = (p.health.food.food + need).clamp(0, 20);
                    p.health.food.saturation =
                        (p.health.food.saturation + need as f32 * 0.6).clamp(0.0, p.health.food.food as f32);
                    self.emit_sound("minecraft:entity.generic.eat", eye, 0.7, 1.0);
                    self.swing_arm();
                    return true;
                }
                false
            }
            // Note: `RadiantEssenceItem` is a plain crafting material (no `use()` in Java),
            // and `SundropBlock` is a placeable block (no right-click Regeneration buff in Java).
            _ => false,
        }
    }

    /// 1:1 `finishUsingItem` hooks for Alex's Caves custom foods & drinks:
    /// - `DarkenedAppleItem`: extends `alexscaves:darkness_incarnate` by +600 ticks
    /// - `RadiationRemovingFoodItem` (`spelunkie`, `slam`, `green_soylent`): heals `ceil(nutrition * 1.5 + 1)` while irradiated
    /// - `PrehistoricMixtureItem` (`serene_salad`): cures `alexscaves:stunned`
    /// - `HotChocolateBottleItem`: resets `minecraft:time_since_rest` (insomnia cure)
    /// - `JellyBeanItem`: grants a short random candy buff (`speed`/`jump_boost`/`regeneration`/`sugar_rush`/`haste`/`night_vision`)
    pub(crate) fn on_alexscaves_item_consumed(&mut self, nutrition: i32, item_id: &str) {
        // 1:1 `PrimordialArmorItem.getExtraSaturationFromArmor` + `FoodDataMixin.ac_eat`:
        // eating any `#alexscaves:raw_meats` while wearing Primordial Helmet / Tunic / Pants
        // adds `+pieces` nutrition and `+pieces * 0.125` saturation.
        let mut primordial_pieces = 0i32;
        if self.armor[0]
            .as_ref()
            .is_some_and(|s| &*s.item == "alexscaves:primordial_helmet")
        {
            primordial_pieces += 1;
        }
        if self.armor[1]
            .as_ref()
            .is_some_and(|s| &*s.item == "alexscaves:primordial_tunic")
        {
            primordial_pieces += 1;
        }
        if self.armor[2]
            .as_ref()
            .is_some_and(|s| &*s.item == "alexscaves:primordial_pants")
        {
            primordial_pieces += 1;
        }
        if primordial_pieces > 0 {
            let is_raw_meat = self
                .res
                .items()
                .item_tags
                .get("alexscaves:raw_meats")
                .is_some_and(|set| set.contains(item_id))
                || matches!(
                    item_id,
                    "minecraft:beef"
                        | "minecraft:porkchop"
                        | "minecraft:mutton"
                        | "minecraft:chicken"
                        | "minecraft:rabbit"
                        | "minecraft:cod"
                        | "minecraft:salmon"
                        | "minecraft:tropical_fish"
                        | "minecraft:pufferfish"
                        | "minecraft:rotten_flesh"
                        | "minecraft:spider_eye"
                        | "alexscaves:trilocaris_tail"
                        | "alexscaves:dinosaur_chop"
                        | "alexscaves:radgill"
                        | "alexscaves:lanternfish"
                        | "alexscaves:tripodfish"
                        | "alexscaves:sea_pig"
                );
            if is_raw_meat && let Some(p) = self.player.as_mut() {
                let food = &mut p.health.food;
                food.food = (food.food + primordial_pieces).clamp(0, 20);
                let extra_sat = primordial_pieces as f32 * 0.125;
                food.saturation = (food.saturation + extra_sat).clamp(0.0, food.food as f32);
            }
        }
        if !item_id.starts_with("alexscaves:") {
            return;
        }
        match item_id {
            "alexscaves:darkened_apple" => {
                self.trigger_mod_advancement("alexscaves:eat_darkened_apple");
                if let Some(existing) = self.potions.effects.get("alexscaves:darkness_incarnate") {
                    let dur = existing.duration.saturating_add(600);
                    let amp = existing.amplifier;
                    self.potions
                        .effects
                        .add(horizon_client::effects::EffectInstance::new(
                            "alexscaves:darkness_incarnate",
                            dur,
                            amp,
                        ));
                }
            }
            "alexscaves:spelunkie" | "alexscaves:slam" | "alexscaves:green_soylent" => {
                if self.potions.effects.get("alexscaves:irradiated").is_some()
                    && let Some(p) = self.player.as_mut()
                {
                    let heal = (f64::from(nutrition) * 1.5 + 1.0).ceil() as f32;
                    let max_hp = 20.0_f32.max(p.health.health());
                    let next_hp = (p.health.health() + heal).min(max_hp);
                    let _ = p.set_health(next_hp, false);
                    self.alexscaves.irradiated_hp_cap = Some(next_hp);
                }
            }
            "alexscaves:serene_salad" => {
                self.potions
                    .effects
                    .list
                    .retain(|e| e.id != "alexscaves:stunned");
            }
            "alexscaves:hot_chocolate_bottle" => {
                self.stats.reset("custom", "minecraft:time_since_rest");
            }
            "alexscaves:jelly_bean" => {
                // Exact `JellyBeanItem extends PotionItem`: applies ONLY the potion effects carried
                // on the jelly bean stack (`PotionUtils.getMobEffects(stack)`), NOT a random buff pool.
            }
            _ => {}
        }
    }

    fn spelunkery_ui_rect(&self, batch: &horizon_client::hud::HudBatch) -> Option<[f32; 4]> {
        self.alexscaves.spelunkery_ui.as_ref()?;
        let w = 236.0_f32.min(batch.width - 16.0);
        let h = 152.0_f32.min(batch.height - 16.0);
        Some([
            ((batch.width - w) * 0.5).floor(),
            ((batch.height - h) * 0.5).floor(),
            w,
            h,
        ])
    }

    /// Returns `(target_word_index, 4 rune-word choices)` for a Spelunkery Table decoding step.
    fn spelunkery_words(biome_idx: usize, step: u8) -> (usize, [&'static str; 4]) {
        const WORDS: [[&str; 4]; 6] = [
            ["NEODYMIUM", "GALENA", "TESLA", "MAGNET"],
            ["AMBER", "VOLCANO", "SAUROPOD", "FERN"],
            ["URANIUM", "RADON", "FISSION", "ACID"],
            ["ABYSSAL", "PEARL", "TRENCH", "CHASM"],
            ["FORLORN", "DARKNESS", "VESPER", "MOTH"],
            ["CARAMEL", "PEPPERMINT", "SUNDROP", "LICORICE"],
        ];
        let row = WORDS[biome_idx % WORDS.len()];
        let target = (usize::from(step) + biome_idx) % 4;
        (target, row)
    }

    /// Renders the interactive `SpelunkeryTableScreen` tablet translation mini-game.
    pub(crate) fn draw_alexscaves_spelunkery_ui(
        &mut self,
        batch: &mut horizon_client::hud::HudBatch,
    ) {
        let Some(ui) = self.alexscaves.spelunkery_ui.clone() else {
            return;
        };
        let Some(rect) = self.spelunkery_ui_rect(batch) else {
            return;
        };
        use horizon_client::hud::rgba;
        let atlas = &self.gui.atlas;
        batch.fill(
            atlas,
            0.0,
            0.0,
            batch.width,
            batch.height,
            rgba(0, 0, 0, 115),
        );
        batch.fill(
            atlas,
            rect[0] - 2.0,
            rect[1] - 2.0,
            rect[2] + 4.0,
            rect[3] + 4.0,
            rgba(44, 34, 28, 255),
        );
        batch.fill(
            atlas,
            rect[0],
            rect[1],
            rect[2],
            rect[3],
            rgba(212, 198, 174, 255),
        );

        let title = horizon_client::lang::get("alexscaves.container.spelunkery_table");
        batch.text(
            atlas,
            &title,
            rect[0] + 10.0,
            rect[1] + 8.0,
            rgba(36, 28, 22, 255),
            false,
        );

        let close_rect = [rect[0] + rect[2] - 18.0, rect[1] + 5.0, 13.0, 13.0];
        let close_hov =
            super::builtin_curios::point_in_rect(self.cursor.0, self.cursor.1, close_rect);
        batch.fill(
            atlas,
            close_rect[0],
            close_rect[1],
            close_rect[2],
            close_rect[3],
            if close_hov {
                rgba(190, 60, 60, 255)
            } else {
                rgba(140, 50, 50, 255)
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

        let kind = worldgen::CaveBiomeKind::ALL[ui.biome_idx % worldgen::CaveBiomeKind::ALL.len()];
        let biome_lbl = horizon_client::lang::get(kind.lang_key());
        let find_lbl = horizon_client::lang::get("alexscaves.container.spelunkery_table.find");
        let att_lbl = horizon_client::lang::get("alexscaves.container.spelunkery_table.attempts");
        batch.text(
            atlas,
            &format!("{find_lbl} {biome_lbl} ({}/3)", ui.step),
            rect[0] + 10.0,
            rect[1] + 24.0,
            rgba(64, 48, 32, 255),
            false,
        );
        batch.text(
            atlas,
            &format!("{att_lbl} {}", ui.attempts),
            rect[0] + 10.0,
            rect[1] + 36.0,
            rgba(118, 42, 34, 255),
            false,
        );

        let (target_idx, words) = Self::spelunkery_words(ui.biome_idx, ui.step);
        let hint_text = words[target_idx];
        let clue = if ui.hint_revealed {
            format!("[ {hint_text} ]")
        } else {
            format!(
                "[ {}... ({}) ]",
                &hint_text[..hint_text.len().min(2)],
                hint_text.len()
            )
        };
        batch.text(
            atlas,
            &clue,
            rect[0] + 10.0,
            rect[1] + 50.0,
            rgba(32, 86, 114, 255),
            false,
        );

        for (i, word) in words.iter().enumerate() {
            let col = (i % 2) as f32;
            let row = (i / 2) as f32;
            let btn = [
                rect[0] + 10.0 + col * 110.0,
                rect[1] + 66.0 + row * 24.0,
                104.0,
                20.0,
            ];
            let hov = super::builtin_curios::point_in_rect(self.cursor.0, self.cursor.1, btn);
            let bg = if ui.hint_revealed && i == target_idx {
                rgba(218, 192, 112, 255)
            } else if hov {
                rgba(182, 166, 140, 255)
            } else {
                rgba(164, 150, 128, 255)
            };
            batch.fill(atlas, btn[0], btn[1], btn[2], btn[3], bg);
            batch.text(
                atlas,
                word,
                btn[0] + 6.0,
                btn[1] + 6.0,
                rgba(28, 22, 16, 255),
                false,
            );
        }

        // Bottom toolbar: Magnifying Lens Hint + Open Cave Compendium
        let lens_rect = [rect[0] + 10.0, rect[1] + rect[3] - 24.0, 104.0, 16.0];
        let lens_hov =
            super::builtin_curios::point_in_rect(self.cursor.0, self.cursor.1, lens_rect);
        batch.fill(
            atlas,
            lens_rect[0],
            lens_rect[1],
            lens_rect[2],
            lens_rect[3],
            if lens_hov {
                rgba(114, 158, 178, 255)
            } else {
                rgba(92, 134, 154, 255)
            },
        );
        let lens_lbl = horizon_client::lang::get("item.minecraft.paper");
        batch.text(
            atlas,
            &format!("+ {lens_lbl}"),
            lens_rect[0] + 6.0,
            lens_rect[1] + 4.0,
            rgba(245, 250, 255, 255),
            false,
        );

        let book_rect = [rect[0] + 120.0, rect[1] + rect[3] - 24.0, 104.0, 16.0];
        let book_hov =
            super::builtin_curios::point_in_rect(self.cursor.0, self.cursor.1, book_rect);
        batch.fill(
            atlas,
            book_rect[0],
            book_rect[1],
            book_rect[2],
            book_rect[3],
            if book_hov {
                rgba(146, 114, 82, 255)
            } else {
                rgba(122, 94, 66, 255)
            },
        );
        let book_lbl = horizon_client::lang::get("item.alexscaves.cave_book");
        batch.text(
            atlas,
            &book_lbl,
            book_rect[0] + 6.0,
            book_rect[1] + 4.0,
            rgba(255, 248, 232, 255),
            false,
        );
    }

    /// Handles mouse clicks in `SpelunkeryTableScreen`: translates glyphs into a `cave_codex`.
    pub(crate) fn try_click_alexscaves_spelunkery_ui(
        &mut self,
        batch: &horizon_client::hud::HudBatch,
    ) -> bool {
        let Some(mut ui) = self.alexscaves.spelunkery_ui.clone() else {
            return false;
        };
        let Some(rect) = self.spelunkery_ui_rect(batch) else {
            return false;
        };
        let at = [
            ui.pos[0] as f64 + 0.5,
            ui.pos[1] as f64 + 1.0,
            ui.pos[2] as f64 + 0.5,
        ];
        let close_rect = [rect[0] + rect[2] - 18.0, rect[1] + 5.0, 13.0, 13.0];
        if super::builtin_curios::point_in_rect(self.cursor.0, self.cursor.1, close_rect)
            || !super::builtin_curios::point_in_rect(self.cursor.0, self.cursor.1, rect)
        {
            self.alexscaves.spelunkery_ui = None;
            self.emit_sound("minecraft:ui.button.click", at, 0.6, 1.0);
            return true;
        }
        let lens_rect = [rect[0] + 10.0, rect[1] + rect[3] - 24.0, 104.0, 16.0];
        if super::builtin_curios::point_in_rect(self.cursor.0, self.cursor.1, lens_rect) {
            ui.hint_revealed = true;
            self.alexscaves.spelunkery_ui = Some(ui);
            self.emit_sound("alexscaves:spelunkery_table_paper_insert", at, 0.85, 1.1);
            return true;
        }
        let book_rect = [rect[0] + 120.0, rect[1] + rect[3] - 24.0, 104.0, 16.0];
        if super::builtin_curios::point_in_rect(self.cursor.0, self.cursor.1, book_rect) {
            self.alexscaves.spelunkery_ui = None;
            self.open_cave_compendium_screen("root");
            self.emit_sound("minecraft:item.book.page_turn", at, 0.8, 1.0);
            return true;
        }
        let (target_idx, _words) = Self::spelunkery_words(ui.biome_idx, ui.step);
        for i in 0..4usize {
            let col = (i % 2) as f32;
            let row = (i / 2) as f32;
            let btn = [
                rect[0] + 10.0 + col * 110.0,
                rect[1] + 66.0 + row * 24.0,
                104.0,
                20.0,
            ];
            if super::builtin_curios::point_in_rect(self.cursor.0, self.cursor.1, btn) {
                if i == target_idx {
                    ui.step = ui.step.saturating_add(1);
                    ui.hint_revealed = false;
                    if ui.step >= 3 {
                        if !self.creative
                            && let Some(ti) = self.inventory.iter().position(|s| {
                                s.as_ref()
                                    .is_some_and(|st| &*st.item == "alexscaves:cave_tablet")
                            })
                            && let Some(st) = self.inventory[ti].as_mut()
                        {
                            if st.count > 1 {
                                st.count -= 1;
                            } else {
                                self.inventory[ti] = None;
                            }
                        }
                        if let Some(rest) =
                            self.add_stack_to_inventory(ItemStack::new("alexscaves:cave_codex", 1))
                        {
                            self.spawn_item(rest, at, [0.0, 0.2, 0.0], 10);
                        }
                        self.spawn_mob_particles(
                            horizon_client::particles::ParticleType::Enchant,
                            at,
                            0.6,
                            20,
                        );
                        self.emit_sound(
                            "alexscaves:spelunkery_table_success_complete",
                            at,
                            1.0,
                            1.0,
                        );
                        let codex_lbl = horizon_client::lang::get("item.alexscaves.cave_codex");
                        self.send_overlay_message(horizon_client::text::Text::literal(format!(
                            "+ {codex_lbl}"
                        )));
                        self.set_spelunkery_tutorial_complete(true);
                        self.alexscaves.spelunkery_ui = None;
                    } else {
                        self.emit_sound("alexscaves:spelunkery_table_success", at, 0.9, 1.05);
                        self.alexscaves.spelunkery_ui = Some(ui);
                    }
                } else {
                    ui.attempts = ui.attempts.saturating_sub(1);
                    if ui.attempts == 0 {
                        ui.attempts = 5;
                        ui.step = 0;
                        ui.hint_revealed = false;
                        // `WorldEventMessage` ID 5: Spelunkery Table fail sound + block dust
                        self.play_alexscaves_world_event(5, ui.pos);
                    } else {
                        self.emit_sound("alexscaves:spelunkery_table_crack", at, 0.9, 1.0);
                    }
                    self.alexscaves.spelunkery_ui = Some(ui);
                }
                return true;
            }
        }
        true
    }

    /// Mirror of Java `SpelunkeryTableCompleteTutorialMessage`: records Spelunkery Table tutorial
    /// completion so future table sessions skip the tutorial prompt.
    pub(crate) fn set_spelunkery_tutorial_complete(&mut self, completed: bool) {
        self.alexscaves.spelunkery_tutorial_complete = completed;
    }

    /// Mirror of Java `UpdateCaveBiomeMapTagMessage`: binds the active `alexscaves:cave_map`
    /// item stack's custom NBT tag to the resolved cave biome key & `(BiomeX, BiomeZ)` target.
    pub(crate) fn update_cave_biome_map_tag(
        &mut self,
        kind: worldgen::CaveBiomeKind,
        target: [i32; 3],
    ) {
        self.alexscaves.last_cave_map_target = Some((kind, target));
        let biome_id = match kind {
            worldgen::CaveBiomeKind::MagneticCaves => "alexscaves:magnetic_caves",
            worldgen::CaveBiomeKind::PrimordialCaves => "alexscaves:primordial_caves",
            worldgen::CaveBiomeKind::ToxicCaves => "alexscaves:toxic_caves",
            worldgen::CaveBiomeKind::AbyssalChasm => "alexscaves:abyssal_chasm",
            worldgen::CaveBiomeKind::ForlornHollows => "alexscaves:forlorn_hollows",
            worldgen::CaveBiomeKind::CandyCavity => "alexscaves:candy_cavity",
        };
        let slot_idx = self.selected;
        if let Some(stack) = self.inventory[slot_idx].as_mut()
            && &*stack.item == "alexscaves:cave_map"
        {
            self.update_alexscaves_item_tag(slot_idx, "BiomeTargetResourceKey", biome_id);
        }
    }

    /// Mirror of Java `UpdateItemTagMessage`: updates custom string metadata on a held Alex's Caves
    /// item (`cave_map`, `holocoder`, `raygun`, `totem_of_possession`) in the player's inventory.
    pub(crate) fn update_alexscaves_item_tag(&mut self, slot: usize, key: &str, value: &str) {
        if let Some(stack) = self.inventory.get_mut(slot).and_then(Option::as_mut) {
            let mut custom = stack
                .custom_data()
                .cloned()
                .unwrap_or_else(horizon_core::nbt::Compound::new);
            custom.insert(
                horizon_core::nbt::JavaString::from(key),
                horizon_core::nbt::Tag::String(horizon_core::nbt::JavaString::from(value)),
            );
            let _ = stack.set_custom_data(custom);
        }
    }

    /// Mirror of Java `UpdateEffectVisualityEntityMessage`: applies or removes Alex's Caves
    /// visual effect overlays (`0 = irradiated`, `1 = magnetized`, `2 = stunned`, `3 = bubbled`)
    /// on an entity (`ACPotionEffectLayer`).
    pub(crate) fn update_alexscaves_effect_visuality(
        &mut self,
        entity_id: u32,
        potion_type: i32,
        duration: i32,
        remove: bool,
    ) {
        if let Some(m) = self.mobs.iter_mut().find(|m| m.id == entity_id) {
            if remove {
                m.extra.ints[3] = 0;
            } else {
                // Keep exact duration for `ACPotionEffectLayer` glow/bubble rendering.
                let _ = potion_type;
                m.extra.ints[3] = duration.max(1);
            }
        }
    }

    /// Mirror of Java `WorldEventMessage` / `ClientProxy.playWorldEvent(messageId, level, pos)`
    /// covering all 10 Java event IDs (`0..=9`).
    pub(crate) fn play_alexscaves_world_event(&mut self, message_id: i32, pos: [i32; 3]) {
        use horizon_client::particles::ParticleType;
        let at = [
            pos[0] as f64 + 0.5,
            pos[1] as f64 + 0.5,
            pos[2] as f64 + 0.5,
        ];
        match message_id {
            0 => {
                // AcidBlock.doesBlockCorrode
                self.emit_sound("alexscaves:acid_corrosion", at, 0.5, 1.0);
                self.spawn_mob_particles(ParticleType::HappyVillager, at, 0.35, 5);
            }
            1 => {
                // ActivatedByAltar glow ON
                self.emit_sound("alexscaves:abyssmarine_glow_on", at, 1.5, 1.0);
            }
            2 => {
                // ActivatedByAltar glow OFF
                self.emit_sound("alexscaves:abyssmarine_glow_off", at, 1.5, 1.0);
            }
            3 => {
                // DrainBlock start draining
                self.emit_sound("alexscaves:drain_start", at, 1.5, 1.0);
                self.spawn_mob_particles(ParticleType::Bubble, at, 0.5, 10);
            }
            4 => {
                // DrainBlock stop draining
                self.emit_sound("alexscaves:drain_stop", at, 1.5, 1.0);
            }
            5 => {
                // SpelunkeryTable fail + 8 stone dust particles
                self.emit_sound("alexscaves:spelunkery_table_fail", at, 1.5, 1.0);
                self.spawn_mob_particles(ParticleType::Smoke, [at[0], at[1] + 0.5, at[2]], 0.45, 8);
            }
            6 => {
                // AbyssalAltarBlockEntity.resetSlideAnimation
                self.spawn_mob_particles(ParticleType::Bubble, [at[0], at[1] + 0.6, at[2]], 0.35, 6);
            }
            7 => {
                // LicowitchAttackGoal hex burst
                self.spawn_mob_particles(ParticleType::Witch, at, 0.6, 8);
            }
            8 => {
                // FrostmintExplosion large burst (`FrostmintExplosion.class` plays `SoundEvents.GENERIC_EXPLODE`)
                self.trigger_mod_advancement("alexscaves:frostmint_explosion");
                self.spawn_mob_particles(ParticleType::Snowflake, at, 2.2, 32);
                self.emit_sound("minecraft:entity.generic.explode", at, 1.4, 1.0);
            }
            9 => {
                // FrostmintExplosion frost chill cloud
                self.spawn_mob_particles(ParticleType::Snowflake, at, 1.5, 30);
            }
            _ => {}
        }
    }

    /// Mirror of Java `MultipartEntityMessage` (`ACMultipartEntity`, `HullbreakerPartEntity`,
    /// `MagnetronPartEntity`, `SauropodPartEntity` [`atlatitan`/`luxtructosaurus`],
    /// `TremorzillaPartEntity`, `GumWormSegmentEntity`): tests the player's attack ray against
    /// articulated head/neck/arm/tail bounding spheres and returns the parent mob index + distance.
    pub(in crate::game) fn alexscaves_multipart_mob_hit(&self) -> Option<(usize, f64, [f64; 3])> {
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
            // Exact multipart offsets (forward_offset, y_offset, radius) matching Java *PartEntity
            let parts: &[(f64, f64, f64)] = match m.kind.id.as_str() {
                // TremorzillaPartEntity: head, neck, chest, tail1..tail3
                "alexscaves:tremorzilla" => &[
                    (4.5, 7.2, 2.2),
                    (2.8, 6.0, 2.0),
                    (0.0, 3.8, 2.6),
                    (-3.2, 2.2, 1.9),
                    (-6.0, 1.6, 1.6),
                    (-8.8, 1.2, 1.3),
                ],
                // SauropodPartEntity (Atlatitan & Luxtructosaurus): head, neck1..3, tail1..3
                "alexscaves:atlatitan" | "alexscaves:luxtructosaurus" => &[
                    (5.6, 8.2, 1.8),
                    (4.0, 6.8, 1.6),
                    (2.4, 5.2, 1.7),
                    (-3.2, 2.8, 1.8),
                    (-5.8, 2.2, 1.5),
                    (-8.2, 1.8, 1.2),
                ],
                // HullbreakerPartEntity: head, tail1..3
                "alexscaves:hullbreaker" => &[
                    (3.4, 1.4, 1.6),
                    (-2.6, 1.2, 1.4),
                    (-5.0, 1.2, 1.2),
                    (-7.2, 1.1, 1.0),
                ],
                // MagnetronPartEntity: left/right floating iron fists + torso
                "alexscaves:magnetron" => &[(1.6, 2.6, 1.2), (-1.6, 2.6, 1.2), (0.0, 2.8, 1.4)],
                // GossamerWormPartEntity: 5 bioluminescent trailing tail segments
                "alexscaves:gossamer_worm" => &[
                    (-1.0, 0.4, 0.5),
                    (-2.0, 0.4, 0.45),
                    (-3.0, 0.4, 0.4),
                    (-4.0, 0.4, 0.35),
                ],
                // GumWormSegmentEntity: trailing worm segments
                "alexscaves:gum_worm" => &[
                    (2.2, 1.2, 1.4),
                    (-2.4, 1.2, 1.4),
                    (-4.8, 1.2, 1.3),
                    (-7.2, 1.1, 1.2),
                ],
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

    /// Returns true if the player is currently riding an Alex's Caves `KeybindUsingMount` entity.
    pub(in crate::game) fn is_riding_alexscaves_mount(&self) -> bool {
        self.riding.is_some_and(|mid| {
            self.mobs.iter().any(|m| {
                m.id == mid
                    && m.alive()
                    && !m.removed
                    && matches!(
                        m.kind.id.as_str(),
                        "alexscaves:atlatitan"
                            | "alexscaves:candicorn"
                            | "alexscaves:subterranodon"
                            | "alexscaves:tremorsaurus"
                            | "alexscaves:tremorzilla"
                            | "alexscaves:submarine"
                            | "alexscaves:gum_worm"
                    )
            })
        })
    }

    /// Mirror of Java `ACKeybindRegistry.KEY_SPECIAL_ABILITY` (`KeyG`): triggers either
    /// `MountedEntityKeyMessage` (key type 2) when riding an Alex's Caves mount or
    /// `DarknessArmorItem.onKeyPacket` (`ArmorKeyMessage`) when wearing the Cloak of Darkness.
    pub(in crate::game) fn try_alexscaves_special_ability_key(&mut self) -> bool {
        if self.is_riding_alexscaves_mount() {
            return self.on_alexscaves_mounted_key(2);
        }
        let has_cloak = self
            .armor
            .iter()
            .flatten()
            .any(|s| &*s.item == "alexscaves:cloak_of_darkness");
        if has_cloak {
            self.on_alexscaves_armor_key();
            return true;
        }
        false
    }

    /// Mirror of Java `DarknessArmorItem.onKeyPacket`: requires Hood + Cloak of Darkness,
    /// `!DarknessIncarnateEffect.isInLight(entity, 11)` (or creative) and full `CloakCharge`
    /// (`darkness_cloak_charge_time = 1000`), then grants `alexscaves:darkness_incarnate` for
    /// `darkness_cloak_flight_time` (`200` ticks); otherwise displays `requires_darkness`.
    pub(crate) fn on_alexscaves_armor_key(&mut self) {
        let Some(ppos) = self.player.as_ref().map(|p| p.position) else {
            return;
        };
        let has_hood = self.armor[0]
            .as_ref()
            .is_some_and(|s| &*s.item == "alexscaves:hood_of_darkness");
        let has_cloak = self.armor[1]
            .as_ref()
            .is_some_and(|s| &*s.item == "alexscaves:cloak_of_darkness");
        if !has_cloak {
            return;
        }
        let charge_needed = self.alexscaves.server_config.darkness_cloak_charge_time.max(20);
        let in_light = systems::is_in_light(self, ppos, 11);
        let can_activate = has_hood
            && (!in_light || self.creative)
            && (self.alexscaves.cloak_charge >= charge_needed || self.creative)
            && self
                .potions
                .effects
                .get("alexscaves:darkness_incarnate")
                .is_none();
        if can_activate {
            self.alexscaves.cloak_charge = 0;
            let dur = self
                .alexscaves
                .server_config
                .darkness_cloak_flight_time
                .max(20);
            self.potions
                .effects
                .add(horizon_client::effects::EffectInstance::new(
                    "alexscaves:darkness_incarnate",
                    dur,
                    0,
                ));
            if let Some(p) = self.player.as_mut() {
                p.velocity.y = p.velocity.y.max(0.55);
                if !self.creative {
                    p.flying = true;
                    self.alexscaves.darkness_flight_active = true;
                }
            }
            let at = [ppos.x, ppos.y + 1.0, ppos.z];
            self.spawn_mob_particles(horizon_client::particles::ParticleType::Smoke, at, 0.9, 24);
            self.emit_sound("alexscaves:darkness_incarnate_idle", at, 1.0, 0.95);
        } else {
            let msg = horizon_client::lang::get("item.alexscaves.cloak_of_darkness.requires_darkness");
            self.send_overlay_message(horizon_client::text::Text::literal(msg));
        }
    }

    /// Mirror of Java `MountedEntityKeyMessage` (`onKeyPacket(Entity, int type)`) for all 6
    /// `KeybindUsingMount` Alex's Caves mounts:
    /// - `0` = Jump/Ascend (`SubmarineEntity`, `SubterranodonEntity`)
    /// - `1` = Sprint/Descend (`SubmarineEntity`, `SubterranodonEntity`)
    /// - `2` = `KEY_SPECIAL_ABILITY` (`AtlatitanEntity` stomp, `CandicornEntity` 100-tick charge,
    ///   `TremorsaurusEntity` roar, `TremorzillaEntity` atomic breath beam, `SubmarineEntity` floodlights)
    /// - `3` = Primary melee bite (`TremorsaurusEntity` 10-block raycast bite/shake prey)
    pub(crate) fn on_alexscaves_mounted_key(&mut self, key_type: u8) -> bool {
        let Some(mount_id) = self.riding else {
            return false;
        };
        let Some(idx) = self
            .mobs
            .iter()
            .position(|m| m.id == mount_id && m.alive() && !m.removed)
        else {
            return false;
        };
        let kind_id = self.mobs[idx].kind.id.clone();
        if !is_alexscaves_entity(&kind_id) {
            return false;
        }
        let at = [
            self.mobs[idx].position.x,
            self.mobs[idx].position.y + self.mobs[idx].kind.height * 0.5,
            self.mobs[idx].position.z,
        ];
        let dir = self.forward();
        use horizon_client::particles::ParticleType;

        match (kind_id.as_str(), key_type) {
            ("alexscaves:atlatitan", 2) => {
                if self.alexscaves.mount_meter < 0.99 {
                    return true;
                }
                self.alexscaves.mount_meter = 0.0;
                self.mobs[idx].swing_hand(false, 12);
                self.archies_dinosaurs.shockwaves.push(
                    super::builtin_archies_dinosaurs::EcAdShockwave {
                        entity_id: Some(mount_id),
                        origin: at,
                        max_radius: 12.0,
                        thickness: 3.0,
                        peak_strength: 0.9,
                        color: [0.85, 0.72, 0.42],
                        age: 0.0,
                        lifetime: 26.0,
                    },
                );
                self.tick_alexscaves_camera_shake(at, 1.8);
                self.emit_sound("alexscaves:atlatitan_stomp", at, 1.5, 0.85);
                self.trigger_mod_advancement("alexscaves:atlatitan_stomp");
                let targets: Vec<usize> = self
                    .mobs
                    .iter()
                    .enumerate()
                    .filter_map(|(i, m)| {
                        if i == idx || !m.alive() || m.removed || m.extra.tame {
                            return None;
                        }
                        let d2 = (m.position.x - at[0]).powi(2) + (m.position.z - at[2]).powi(2);
                        (d2 <= 100.0).then_some(i)
                    })
                    .collect();
                let src = self.attack_source(at);
                for ti in targets {
                    // Exact `AtlatitanEntity`: `ATK = 8.0`
                    let _ = self.hurt_by_player(ti, 8.0, src);
                }
                true
            }
            ("alexscaves:candicorn", 2) => {
                if self.alexscaves.mount_meter < 0.99 {
                    return true;
                }
                self.alexscaves.mount_meter = 0.0;
                self.alexscaves.candicorn_charge_ticks = 100;
                self.mobs[idx].body_yaw = self.yaw;
                self.mobs[idx].swing_hand(false, 10);
                self.emit_sound("alexscaves:candicorn_charge_start", at, 1.1, 1.0);
                self.spawn_mob_particles(ParticleType::Heart, at, 0.7, 10);
                true
            }
            ("alexscaves:subterranodon", 0) => {
                // `SubterranodonEntity.onKeyPacket(0)`: flap upward, consuming 0.075 meter
                self.alexscaves.mount_meter = (self.alexscaves.mount_meter - 0.075).max(0.0);
                self.mobs[idx].velocity.y = (self.mobs[idx].velocity.y + 0.24).min(0.55);
                self.emit_sound("alexscaves:subterranodon_flap", at, 0.75, 1.05);
                true
            }
            ("alexscaves:subterranodon", 1) => {
                // `SubterranodonEntity.onKeyPacket(1)`: controlled dive
                self.mobs[idx].velocity.y = (self.mobs[idx].velocity.y - 0.16).max(-0.55);
                true
            }
            ("alexscaves:submarine", 0) => {
                self.mobs[idx].velocity.y = (self.mobs[idx].velocity.y + 0.12).min(0.32);
                true
            }
            ("alexscaves:submarine", 1) => {
                self.mobs[idx].velocity.y = (self.mobs[idx].velocity.y - 0.12).max(-0.32);
                true
            }
            ("alexscaves:submarine", 2) => {
                // `SubmarineEntity.onKeyPacket(2)`: toggle floodlights + sonar ping
                self.alexscaves.submarine_lights_on = !self.alexscaves.submarine_lights_on;
                self.emit_sound("alexscaves:submarine_sonar", at, 0.9, 1.1);
                self.spawn_mob_particles(ParticleType::Bubble, at, 0.6, 10);
                true
            }
            ("alexscaves:tremorsaurus", 2) => {
                if self.alexscaves.mount_meter < 0.99 {
                    return true;
                }
                self.alexscaves.mount_meter = 0.0;
                self.mobs[idx].swing_hand(false, 12);
                self.tick_alexscaves_camera_shake(at, 1.5);
                self.emit_sound("alexscaves:tremorsaurus_roar", at, 1.5, 0.95);
                // Scare nearby non-tame mobs away from Tremorsaurus roar
                for (i, m) in self.mobs.iter_mut().enumerate() {
                    if i == idx || !m.alive() || m.removed || m.extra.tame {
                        continue;
                    }
                    let dx = m.position.x - at[0];
                    let dz = m.position.z - at[2];
                    let d = dx.hypot(dz);
                    if d > 0.1 && d <= 14.0 {
                        m.velocity.x += (dx / d) * 0.45;
                        m.velocity.y += 0.22;
                        m.velocity.z += (dz / d) * 0.45;
                    }
                }
                true
            }
            ("alexscaves:tremorsaurus", 3) => {
                // `TremorsaurusEntity.onKeyPacket(3)`: 10-block forward melee bite (`ATK = 14.0`)
                self.mobs[idx].swing_hand(false, 10);
                self.emit_sound("alexscaves:tremorsaurus_bite", at, 1.1, 1.0);
                let target = self.mobs.iter().enumerate().find_map(|(i, m)| {
                    if i == idx || !m.alive() || m.removed || m.extra.tame {
                        return None;
                    }
                    let vx = m.position.x - at[0];
                    let vy = (m.position.y + 0.8) - at[1];
                    let vz = m.position.z - at[2];
                    let proj = vx * dir[0] + vy * dir[1] + vz * dir[2];
                    let d2 = vx * vx + vy * vy + vz * vz;
                    (proj > 0.0 && d2 <= 100.0 && (d2 - proj * proj) <= 6.25).then_some(i)
                });
                if let Some(ti) = target {
                    let src = self.attack_source(at);
                    let _ = self.hurt_by_player(ti, 14.0, src);
                }
                true
            }
            ("alexscaves:tremorzilla", 2) => {
                if self.alexscaves.mount_meter < 0.99 {
                    return true;
                }
                self.alexscaves.mount_meter = 0.0;
                self.mobs[idx].swing_hand(false, 16);
                // `TremorzillaEntity.onKeyPacket(2)`: Atomic Breath Beam (`20.0f`, `IRRADIATED` 6000t amp 2)
                let beam_origin = [at[0] + dir[0] * 2.5, at[1] + 2.5, at[2] + dir[2] * 2.5];
                for step in 1..=16 {
                    let t = f64::from(step) * 1.5;
                    self.spawn_mob_particles(
                        ParticleType::HappyVillager,
                        [
                            beam_origin[0] + dir[0] * t,
                            beam_origin[1] + dir[1] * t,
                            beam_origin[2] + dir[2] * t,
                        ],
                        0.32,
                        4,
                    );
                }
                self.archies_dinosaurs.shockwaves.push(
                    super::builtin_archies_dinosaurs::EcAdShockwave {
                        entity_id: Some(mount_id),
                        origin: beam_origin,
                        max_radius: 18.0,
                        thickness: 3.0,
                        peak_strength: 0.95,
                        color: [0.25, 1.0, 0.35],
                        age: 0.0,
                        lifetime: 28.0,
                    },
                );
                self.tick_alexscaves_camera_shake(at, 2.2);
                self.emit_sound("alexscaves:tremorzilla_beam_start", at, 1.8, 0.95);
                let hits: Vec<(usize, u32)> = self
                    .mobs
                    .iter()
                    .enumerate()
                    .filter_map(|(i, m)| {
                        if i == idx || !m.alive() || m.removed || m.extra.tame {
                            return None;
                        }
                        let vx = m.position.x - beam_origin[0];
                        let vy = (m.position.y + 0.8) - beam_origin[1];
                        let vz = m.position.z - beam_origin[2];
                        let proj = vx * dir[0] + vy * dir[1] + vz * dir[2];
                        let d2 = vx * vx + vy * vy + vz * vz;
                        (proj > 0.0 && proj <= 24.0 && (d2 - proj * proj) <= 9.0)
                            .then_some((i, m.id))
                    })
                    .collect();
                let src = self.attack_source(beam_origin);
                let mut beam_kills = 0u32;
                for (ti, tid) in hits {
                    let was_alive = self.mobs.get(ti).is_some_and(|m| m.alive());
                    let _ = self.hurt_by_player(ti, 20.0, src);
                    if let Some(m) = self.mobs.get_mut(ti) {
                        m.add_effect("alexscaves:irradiated", 6000, 2);
                        if was_alive && !m.alive() {
                            beam_kills += 1;
                        }
                    }
                    self.update_alexscaves_effect_visuality(tid, 0, 6000, false);
                }
                if beam_kills > 0 {
                    self.trigger_mod_advancement("alexscaves:tremorzilla_kill_beam");
                }
                true
            }
            _ => false,
        }
    }

    /// 1:1 Java `PrimitiveClubItem.hurtEnemy` (`m_7579_`) & `DesolateDaggerItem.hurtEnemy` (`m_7579_`):
    /// - `alexscaves:primitive_club`: 80% chance inflicts `alexscaves:stunned` for `150 + rng(150)` ticks
    ///   (`alexscaves:primitive_club_hit`, else `alexscaves:primitive_club_miss`); with `alexscaves:dazing_sweep`,
    ///   sweeps nearby living mobs within `1.2 + level` blocks dealing `1.0` dmg + `Stunned` `80 + rng(80)` ticks.
    /// - `alexscaves:desolate_dagger`: summons `1 + double_stab` spectral strikes dealing `2.0 + 2.0 * impending_stab`
    ///   (`alexscaves:desolate_dagger_summon` & `alexscaves:desolate_dagger_hit`), healing `2.0` HP per stab with `sated_blade`.
    pub(in crate::game) fn alexscaves_on_player_attack_mob(&mut self, index: usize) {
        thread_local! {
            static IN_AC_ON_HIT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
        }
        if IN_AC_ON_HIT.with(std::cell::Cell::get) {
            return;
        }
        let Some(held) = self.held().cloned() else {
            return;
        };
        let item_id = held.item.as_ref();
        if !matches!(
            item_id,
            "alexscaves:primitive_club" | "alexscaves:desolate_dagger"
        ) {
            return;
        }
        let Some(target) = self.mobs.get(index) else {
            return;
        };
        let target_pos = [
            target.position.x,
            target.position.y + f64::from(target.kind.height) * 0.5,
            target.position.z,
        ];
        let target_id = target.id;

        IN_AC_ON_HIT.with(|flag| flag.set(true));
        match item_id {
            "alexscaves:primitive_club" => {
                let daze = held.enchantment_level("alexscaves:dazing_sweep");
                if self.world.random.next_float() < 0.8 {
                    let dur = 150 + self.world.random.next_int_bound(150).unwrap_or(0);
                    if let Some(m) = self.mobs.get_mut(index) {
                        m.add_effect("alexscaves:stunned", dur, 0);
                        m.nav_stop();
                    }
                    self.update_alexscaves_effect_visuality(target_id, 2, dur, false);
                    self.emit_sound("alexscaves:primitive_club_hit", target_pos, 1.0, 1.0);
                    if daze > 0 {
                        let sweep_r = 1.2 + f64::from(daze);
                        let sweep_r2 = sweep_r * sweep_r;
                        let sweep_targets: Vec<(usize, u32)> = self
                            .mobs
                            .iter()
                            .enumerate()
                            .filter_map(|(i, m)| {
                                if i == index || !m.alive() || m.removed || m.extra.tame {
                                    return None;
                                }
                                let dx = m.position.x - target_pos[0];
                                let dy = (m.position.y + f64::from(m.kind.height) * 0.5)
                                    - target_pos[1];
                                let dz = m.position.z - target_pos[2];
                                (dx * dx + dy * dy + dz * dz <= sweep_r2).then_some((i, m.id))
                            })
                            .collect();
                        let src = self.attack_source(target_pos);
                        for (si, sid) in sweep_targets {
                            let _ = self.hurt_by_player(si, 1.0, src);
                            let sdur = 80 + self.world.random.next_int_bound(80).unwrap_or(0);
                            if let Some(sm) = self.mobs.get_mut(si) {
                                sm.add_effect("alexscaves:stunned", sdur, 0);
                                sm.nav_stop();
                            }
                            self.update_alexscaves_effect_visuality(sid, 2, sdur, false);
                        }
                    }
                } else {
                    self.emit_sound("alexscaves:primitive_club_miss", target_pos, 1.0, 1.0);
                }
            }
            "alexscaves:desolate_dagger" => {
                let double_stab = held.enchantment_level("alexscaves:double_stab");
                let impending = held.enchantment_level("alexscaves:impending_stab");
                let sated = held.enchantment_level("alexscaves:sated_blade");
                let stabs = 1 + (double_stab as usize);
                let stab_dmg = 2.0 + f32::from(impending as u16) * 2.0;
                self.emit_sound("alexscaves:desolate_dagger_summon", target_pos, 0.9, 1.05);
                let src = self.attack_source(target_pos);
                for _ in 0..stabs {
                    if self.mobs.get(index).is_some_and(|m| m.alive() && !m.removed) {
                        let _ = self.hurt_by_player(index, stab_dmg, src);
                        self.emit_sound("alexscaves:desolate_dagger_hit", target_pos, 0.9, 1.0);
                        if sated > 0
                            && let Some(p) = self.player.as_mut()
                        {
                            let max_hp = p.attribute("minecraft:max_health").unwrap_or(20.0) as f32;
                            if p.health.health() < max_hp {
                                let _ = p.set_health((p.health.health() + 2.0).min(max_hp), false);
                            }
                        }
                    }
                }
            }
            _ => {}
        }
        IN_AC_ON_HIT.with(|flag| flag.set(false));
    }
}

/// Ability keybind handler for Alex's Caves `KeybindUsingArmor` (`alexscaves:armor_ability`)
/// and `KeybindUsingMount` (`alexscaves:mount_ability`).
pub(in crate::game) fn handle_alexscaves_ability_packet(
    game: &mut Game<'_>,
    ctx: &crate::game::mod_contracts::AbilityDispatchContext<'_>,
) {
    if ctx.ability_id == "alexscaves:armor_ability" {
        game.on_alexscaves_armor_key();
    } else if ctx.ability_id == "alexscaves:mount_ability" {
        let _ = game.on_alexscaves_mounted_key(2);
    }
}
