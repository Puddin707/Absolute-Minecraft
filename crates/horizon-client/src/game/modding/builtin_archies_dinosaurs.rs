use super::*;
use horizon_client::effects::EffectInstance;
use horizon_client::mobs::citadel::{self, AnimProgress};
use horizon_client::mobs::{Damage, DamageKind, Who};
use horizon_client::particles::ParticleType;
use std::collections::HashMap;

#[derive(Default)]
pub(crate) struct ArchiesDinosaursState {
    pub(crate) anim: HashMap<u32, AnimProgress>,
    pub(crate) roar_cooldown: HashMap<u32, u16>,
    pub(crate) theri_throw_cooldown: HashMap<u32, u16>,
    pub(crate) obsidi_charge_cooldown: HashMap<u32, u16>,
    pub(crate) sculkraptor_spit_cooldown: HashMap<u32, u16>,
    pub(crate) sculksaur_burst_cooldown: HashMap<u32, u16>,
    pub(crate) chorus_spit_cooldown: HashMap<u32, u16>,
    pub(crate) prev_sneak_held: bool,
    pub(crate) last_sneak_tap_tick: i64,
}

fn is_therimoss_food(item: &str) -> bool {
    matches!(
        item,
        "minecraft:melon_slice"
            | "minecraft:apple"
            | "minecraft:bamboo"
            | "minecraft:sweet_berries"
            | "minecraft:brown_mushroom"
            | "minecraft:red_mushroom"
            | "minecraft:melon"
            | "minecraft:pumpkin"
            | "minecraft:cake"
            | "minecraft:bamboo_block"
            | "minecraft:flowering_azalea_leaves"
            | "minecraft:brown_mushroom_block"
            | "minecraft:red_mushroom_block"
            | "minecraft:mushroom_stem"
    )
}

fn is_theri_claws(item: &str) -> bool {
    matches!(
        item,
        "ec_ad:theri_claw_copper"
            | "ec_ad:theri_claw_iron"
            | "ec_ad:theri_claw_gold"
            | "ec_ad:theri_claw_diamond"
            | "ec_ad:theri_claw_netherite"
    )
}

struct DinoEggBer {
    model: horizon_client_render::block_entity_render::AstemirBlockModel,
    sprite: &'static str,
    glow: Option<&'static str>,
}

impl horizon_client_render::block_entity_render::ModBlockEntityRenderer for DinoEggBer {
    fn render(
        &self,
        ctx: &mut horizon_client_render::block_entity_render::ModBerContext<'_, '_, '_>,
    ) {
        let t = ctx.scene.game_time as f32 + ctx.scene.partial;
        let wobble = (t * 0.12).sin() * 0.035;
        let _ = ctx.emit_astemir_model(
            &self.model,
            self.sprite,
            &|_name, pose| {
                pose[5] += wobble;
            },
            0xFFFF_FFFF,
            false,
            self.glow,
        );
    }
}

fn ensure_ec_ad_egg_renderers() {
    static INIT: std::sync::Once = std::sync::Once::new();
    INIT.call_once(|| {
        use horizon_client_render::block_entity_render::{
            AstemirBlockModel, ModBerMatcher, register_global_mod_renderer,
        };
        let specs: &[(&str, &[u8], &'static str, Option<&'static str>)] = &[
            (
                "ec_ad:therimoss_egg",
                include_bytes!(
                    "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/models/block/egg_model/therimoss_egg.json"
                ),
                "ec_ad:block/egg_model/therimoss_egg_0",
                None,
            ),
            (
                "ec_ad:lushsaur_egg",
                include_bytes!(
                    "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/models/block/egg_model/lushsaur_egg.json"
                ),
                "ec_ad:block/egg_model/lushsaur_egg_0",
                None,
            ),
            (
                "ec_ad:obsidiceratops_egg",
                include_bytes!(
                    "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/models/block/egg_model/obsidiceratops_egg.json"
                ),
                "ec_ad:block/egg_model/obsidiceratops_egg_0",
                Some("ec_ad:block/egg_model/emissive"),
            ),
            (
                "ec_ad:sculkraptor_egg",
                include_bytes!(
                    "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/models/block/egg_model/sculkraptor_egg.json"
                ),
                "ec_ad:block/egg_model/sculkraptor_egg_0",
                None,
            ),
            (
                "ec_ad:chorusoatl_egg",
                include_bytes!(
                    "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/models/block/egg_model/chorusoatl_egg.json"
                ),
                "ec_ad:block/egg_model/chorusoatl_egg_0",
                None,
            ),
        ];
        for &(block_id, json_bytes, sprite, glow) in specs {
            if let Ok(model) = AstemirBlockModel::from_json(json_bytes) {
                register_global_mod_renderer(
                    ModBerMatcher::BlockId(block_id.to_owned()),
                    std::sync::Arc::new(DinoEggBer {
                        model,
                        sprite,
                        glow,
                    }),
                );
            }
        }
    });
}

#[derive(Debug)]
struct EcAdStructureProcessor {
    id: &'static str,
}

impl horizon_world::worldgen::structure::custom_processor::CustomStructureProcessor
    for EcAdStructureProcessor
{
    fn type_id(&self) -> &str {
        self.id
    }

    fn process_block(
        &self,
        ctx: &mut horizon_world::worldgen::structure::custom_processor::ProcessorContext<'_>,
        _position: [i32; 3],
        _reference: [i32; 3],
        _relative: [i32; 3],
        _original: &horizon_world::worldgen::structure::BlockInfo,
        current: horizon_world::worldgen::structure::BlockInfo,
    ) -> std::result::Result<
        Option<horizon_world::worldgen::structure::BlockInfo>,
        horizon_world::worldgen::placement::PlacementQueryError,
    > {
        match self.id {
            "ec_ad:bone_processor" | "ec_ad:coral_processor" => {
                // Weather fossil/coral structure blocks organically (~15% air erosion).
                if ctx.random.float() < 0.15 {
                    return Ok(None);
                }
                Ok(Some(current))
            }
            "ec_ad:crater_processor" => {
                // Carve irregular crater rims (~10% drop).
                if ctx.random.float() < 0.10 {
                    return Ok(None);
                }
                Ok(Some(current))
            }
            _ => Ok(Some(current)),
        }
    }
}

struct EcAdProcessorFactory(&'static str);

impl horizon_world::worldgen::structure::custom_processor::CustomProcessorFactory
    for EcAdProcessorFactory
{
    fn decode(
        &self,
        _value: &serde_json::Value,
        _resources: &horizon_world::worldgen::structure::StructureResources,
        _bindings: &horizon_world::worldgen::block_feature::FeatureBlockBindings<'_>,
    ) -> std::result::Result<
        std::sync::Arc<
            dyn horizon_world::worldgen::structure::custom_processor::CustomStructureProcessor,
        >,
        horizon_world::worldgen::DecodeError,
    > {
        Ok(std::sync::Arc::new(EcAdStructureProcessor { id: self.0 }))
    }
}

fn ensure_ec_ad_structure_processors() {
    static INIT: std::sync::Once = std::sync::Once::new();
    INIT.call_once(|| {
        for id in [
            "ec_ad:bone_processor",
            "ec_ad:coral_processor",
            "ec_ad:crater_processor",
            "ec_ad:liquid_submerged_logger",
        ] {
            horizon_world::worldgen::structure::custom_processor::register_custom_processor(
                id,
                std::sync::Arc::new(EcAdProcessorFactory(id)),
            );
        }
    });
}

fn archie_merchant_offers() -> Vec<horizon_client::merchant::MerchantOffer> {
    use horizon_client::merchant::{ItemCost, MerchantOffer};
    let offer =
        |in_id: &str, in_n: u32, out_id: &str, out_n: u32, max_uses: i32, xp: i32| MerchantOffer {
            base_cost_a: ItemCost {
                stack: ItemStack::new(in_id, in_n),
            },
            cost_b: None,
            result: ItemStack::new(out_id, out_n),
            uses: 0,
            max_uses,
            reward_exp: xp > 0,
            special_price_diff: 0,
            demand: 0,
            price_multiplier: 0.05,
            xp,
        };
    vec![
        // Core Archie trades (from data/ec_ad/recipe/archie_trade/*.json)
        offer("minecraft:book", 1, "ec_ad:dinosaur_guidebook", 1, 1, 0),
        offer("ec_ad:amber", 1, "minecraft:emerald", 3, 16, 0),
        offer("minecraft:emerald", 4, "minecraft:compass", 1, 3, 5),
        offer("minecraft:emerald", 2, "minecraft:map", 1, 3, 5),
        offer("minecraft:emerald", 4, "minecraft:spyglass", 1, 3, 5),
        // Taming foods & utility trades
        offer("minecraft:emerald", 4, "minecraft:melon", 4, 12, 5),
        offer("minecraft:emerald", 4, "minecraft:glow_berries", 3, 12, 5),
        offer("minecraft:emerald", 4, "minecraft:magma_block", 3, 12, 5),
        offer("minecraft:emerald", 4, "ec_ad:coral_stew", 1, 12, 5),
        // Sell dino drops for emeralds
        offer("ec_ad:mossy_claw", 1, "minecraft:emerald", 8, 12, 5),
        offer("ec_ad:lush_core", 1, "minecraft:emerald", 10, 12, 5),
        offer("ec_ad:obsidian_horn", 1, "minecraft:emerald", 12, 12, 5),
        offer("ec_ad:coral_rib", 1, "minecraft:emerald", 12, 12, 5),
        offer("ec_ad:raptor_talon", 1, "minecraft:emerald", 6, 12, 5),
        offer("ec_ad:chorus_fossil", 1, "minecraft:emerald", 12, 12, 5),
        // Convert dino drops into biome resources
        offer("ec_ad:obsidian_horn", 1, "minecraft:obsidian", 4, 12, 5),
        offer("ec_ad:coral_rib", 1, "minecraft:tube_coral_block", 4, 12, 5),
        offer("ec_ad:raptor_talon", 1, "minecraft:echo_shard", 1, 12, 5),
        // Buy dino drops with emeralds
        offer("minecraft:emerald", 14, "ec_ad:mossy_claw", 1, 12, 5),
        offer("minecraft:emerald", 18, "ec_ad:lush_core", 1, 12, 5),
        offer("minecraft:emerald", 18, "ec_ad:obsidian_horn", 1, 12, 5),
        offer("minecraft:emerald", 18, "ec_ad:coral_rib", 1, 12, 5),
        offer("minecraft:emerald", 20, "ec_ad:chorus_fossil", 1, 12, 5),
        // Dino egg trades
        offer("minecraft:emerald", 32, "ec_ad:therimoss_egg", 1, 12, 5),
        offer("minecraft:emerald", 32, "ec_ad:lushsaur_egg", 1, 12, 5),
        offer(
            "minecraft:emerald",
            32,
            "ec_ad:obsidiceratops_egg",
            1,
            12,
            5,
        ),
        offer("minecraft:emerald", 32, "ec_ad:sculkraptor_egg", 1, 12, 5),
        offer("minecraft:emerald", 32, "ec_ad:chorusoatl_egg", 1, 12, 5),
        // Exchange spare eggs for dino drops
        offer("ec_ad:therimoss_egg", 1, "ec_ad:mossy_claw", 3, 12, 5),
        offer("ec_ad:lushsaur_egg", 1, "ec_ad:lush_core", 2, 12, 5),
        offer(
            "ec_ad:obsidiceratops_egg",
            1,
            "ec_ad:obsidian_horn",
            3,
            12,
            5,
        ),
        offer("ec_ad:sculkraptor_egg", 1, "ec_ad:raptor_talon", 3, 12, 5),
        offer("ec_ad:chorusoatl_egg", 1, "ec_ad:chorus_fossil", 3, 12, 5),
    ]
}

impl Game<'_> {
    /// Right-click item handling for Archie's Dinosaurs (`*_spawn_egg`, `lush_mace`, `obsidian_horn`).
    pub(crate) fn try_use_archies_dinosaurs_item(
        &mut self,
        block_hit: Option<&Hit>,
        stack: &ItemStack,
    ) -> crate::Result<bool> {
        if &*stack.item == "ec_ad:dinosaur_guidebook" {
            self.open_archies_guidebook_screen("root");
            self.swing_arm();
            self.award_stat("used", &stack.item, 1);
            return Ok(true);
        }
        if &*stack.item == "ec_ad:scorching_horn" {
            if self.cooldowns.is_on_cooldown("ec_ad:scorching_horn") {
                return Ok(true);
            }
            let Some(p) = self.player.as_ref() else {
                return Ok(false);
            };
            let ppos = p.position;
            let pat = [ppos.x, ppos.y + 1.0, ppos.z];
            self.add_cooldown("ec_ad:scorching_horn".into(), 100);
            self.emit_sound("ec_ad:item.scorching_horn", pat, 3.0, 1.0);
            self.swing_arm();
            self.award_stat("used", "ec_ad:scorching_horn", 1);

            if self.remote.is_none() {
                let owner = self
                    .collect_live_players()
                    .first()
                    .map(|lp| lp.uuid)
                    .or(self.level.player_uuid);
                let mut summoned: Vec<[f64; 3]> = Vec::new();
                let mut last_name: Option<String> = None;
                for m in &mut self.mobs {
                    if m.kind.id.starts_with("ec_ad:")
                        && m.alive()
                        && !m.removed
                        && m.extra.tame
                        && m.extra.owner == owner
                    {
                        let idx = summoned.len() as f64;
                        let angle = idx * 1.25;
                        m.position = Vec3::new(
                            ppos.x + angle.cos() * 1.6,
                            ppos.y,
                            ppos.z + angle.sin() * 1.6,
                        );
                        m.extra.sitting = false;
                        m.extra.sitting_pose = false;
                        last_name = Some(m.kind.id.trim_start_matches("ec_ad:").replace('_', " "));
                        summoned.push([m.position.x, m.position.y + 0.8, m.position.z]);
                    }
                }
                if let Some(pet_label) = last_name {
                    for at in summoned {
                        self.spawn_mob_particles(ParticleType::Flame, at, 0.6, 8);
                    }
                    self.send_overlay_message(horizon_client::text::Text::tr(
                        "message.ec_ad.pet_teleport_success",
                        &[&pet_label],
                    ));
                } else {
                    let mod_name = horizon_client::text::Text::tr("ec_ad", &[]).plain();
                    self.send_overlay_message(horizon_client::text::Text::tr(
                        "message.ec_ad.pet_not_found",
                        &[&mod_name],
                    ));
                }
            }
            return Ok(true);
        }

        if &*stack.item == "ec_ad:obsidian_horn" {
            if self.cooldowns.is_on_cooldown("ec_ad:obsidian_horn") {
                return Ok(true);
            }
            let Some(p) = self.player.as_ref() else {
                return Ok(false);
            };
            let ppos = p.position;
            let pat = [ppos.x, ppos.y + 1.0, ppos.z];
            self.add_cooldown("ec_ad:obsidian_horn".into(), 140);
            self.emit_sound("minecraft:item.goat_horn.sound.0", pat, 3.0, 0.75);
            self.swing_arm();
            self.award_stat("used", "ec_ad:obsidian_horn", 1);

            if self.remote.is_none() {
                let mut buffed: Vec<[f64; 3]> = Vec::new();
                for m in &mut self.mobs {
                    if m.kind.id == "ec_ad:obsidiceratops"
                        && m.alive()
                        && !m.removed
                        && m.position.distance_squared(ppos) <= 100.0
                    {
                        m.health = (m.health + 10.0).min(m.kind.max_health);
                        m.extra.ints[1] = 120; // Strength & Speed II boost (40-120 ticks)
                        buffed.push([m.position.x, m.position.y + 1.4, m.position.z]);
                    }
                }
                for at in buffed {
                    self.spawn_mob_particles(ParticleType::Flame, at, 0.6, 8);
                }
            }
            return Ok(true);
        }

        if &*stack.item == "ec_ad:chorus_scythe" {
            if self.cooldowns.is_on_cooldown("ec_ad:chorus_scythe") {
                return Ok(true);
            }
            let Some(p) = self.player.as_ref() else {
                return Ok(false);
            };
            let ppos = p.position;
            let r = p.yaw.to_radians();
            let look = (-f64::from(r.sin()), f64::from(r.cos()));
            let pat = [ppos.x, ppos.y + 1.0, ppos.z];
            self.add_cooldown("ec_ad:chorus_scythe".into(), 600);
            self.emit_sound("ec_ad:item.chorus_scythe.spin", pat, 3.0, 1.0);
            self.spawn_mob_particles(ParticleType::SweepAttack, pat, 2.5, 16);
            self.swing_arm();
            self.award_stat("used", "ec_ad:chorus_scythe", 1);

            if self.remote.is_none() {
                let owner = self
                    .collect_live_players()
                    .first()
                    .map(|lp| lp.uuid)
                    .or(self.level.player_uuid);
                let mut targets: Vec<(u32, f64, f64)> = Vec::new();
                for m in &self.mobs {
                    if !m.alive() || m.removed {
                        continue;
                    }
                    if m.extra.tame && m.extra.owner.is_some() && m.extra.owner == owner {
                        continue;
                    }
                    let dx = m.position.x - ppos.x;
                    let dy = m.position.y - ppos.y;
                    let dz = m.position.z - ppos.z;
                    if dx * dx + dy * dy + dz * dz <= 36.0 {
                        let horiz = (dx * dx + dz * dz).sqrt();
                        let (nx, nz) = if horiz > 1e-4 {
                            (dx / horiz, dz / horiz)
                        } else {
                            look
                        };
                        targets.push((m.id, nx, nz));
                    }
                }
                for (tid, nx, nz) in targets {
                    let hit = self.mob_hits_mob(
                        tid,
                        15.0,
                        Damage {
                            kind: DamageKind::MaceSmash,
                            attacker: Some(Who::Player),
                            from: Some([ppos.x, ppos.y, ppos.z]),
                            attacker_species: None,
                        },
                    );
                    if hit && let Some(t) = self.mobs.iter_mut().find(|m| m.id == tid) {
                        t.velocity.x += nx * 1.2;
                        t.velocity.y += 0.9;
                        t.velocity.z += nz * 1.2;
                    }
                }
            }
            return Ok(true);
        }

        if &*stack.item == "ec_ad:lush_mace" {
            if self.cooldowns.is_on_cooldown("ec_ad:lush_mace") {
                return Ok(true);
            }
            let Some(p) = self.player.as_ref() else {
                return Ok(false);
            };
            let ppos = p.position;
            let r = p.yaw.to_radians();
            let look = (-f64::from(r.sin()), f64::from(r.cos()));
            let pat = [ppos.x, ppos.y + 1.0, ppos.z];
            self.add_cooldown("ec_ad:lush_mace".into(), 600);
            self.emit_sound("ec_ad:item.lushsaur_mace.spin", pat, 3.0, 1.0);
            self.spawn_mob_particles(ParticleType::SweepAttack, pat, 1.8, 12);
            self.swing_arm();
            self.award_stat("used", "ec_ad:lush_mace", 1);

            if self.remote.is_none() {
                let owner = self
                    .collect_live_players()
                    .first()
                    .map(|lp| lp.uuid)
                    .or(self.level.player_uuid);
                let mut targets: Vec<(u32, f64, f64)> = Vec::new();
                for m in &self.mobs {
                    if !m.alive() || m.removed {
                        continue;
                    }
                    if m.extra.tame && m.extra.owner.is_some() && m.extra.owner == owner {
                        continue;
                    }
                    let dx = m.position.x - ppos.x;
                    let dy = m.position.y - ppos.y;
                    let dz = m.position.z - ppos.z;
                    if dx * dx + dy * dy + dz * dz <= 9.0 {
                        let horiz = (dx * dx + dz * dz).sqrt();
                        let (nx, nz) = if horiz > 1e-4 {
                            (dx / horiz, dz / horiz)
                        } else {
                            look
                        };
                        targets.push((m.id, nx, nz));
                    }
                }
                for (tid, nx, nz) in targets {
                    let hit = self.mob_hits_mob(
                        tid,
                        15.0,
                        Damage {
                            kind: DamageKind::MaceSmash,
                            attacker: Some(Who::Player),
                            from: Some([ppos.x, ppos.y, ppos.z]),
                            attacker_species: None,
                        },
                    );
                    if hit && let Some(t) = self.mobs.iter_mut().find(|m| m.id == tid) {
                        t.velocity.x += nx * 1.6;
                        t.velocity.y += 0.45;
                        t.velocity.z += nz * 1.6;
                    }
                }
            }
            return Ok(true);
        }

        let (entity_id, spawn_sound, is_egg) = match &*stack.item {
            "ec_ad:lushsaur_spawn_egg" => ("ec_ad:lushsaur", "ec_ad:mob.lushsaur.idle", false),
            "ec_ad:therimoss_spawn_egg" => ("ec_ad:therimoss", "ec_ad:mob.therimoss.idle", false),
            "ec_ad:obsidiceratops_spawn_egg" => (
                "ec_ad:obsidiceratops",
                "ec_ad:mob.obsidiceratops.idle",
                false,
            ),
            "ec_ad:sculkraptor_spawn_egg" => {
                ("ec_ad:sculkraptor", "ec_ad:mob.sculkraptor.idle", false)
            }
            "ec_ad:sculksaur_spawn_egg" => ("ec_ad:sculksaur", "ec_ad:mob.sculksaur.spawn", false),
            "ec_ad:coralosaur_spawn_egg" => {
                ("ec_ad:coralosaur", "ec_ad:mob.coralosaur.idle", false)
            }
            "ec_ad:chorusoatl_spawn_egg" => {
                ("ec_ad:chorusoatl", "ec_ad:mob.chorusoatl.idle", false)
            }
            "ec_ad:lushsaur_egg" if self.keys.held(Mapping::Sneak) => {
                ("ec_ad:lushsaur", "ec_ad:mob.dino.egg.hatches", true)
            }
            "ec_ad:therimoss_egg" if self.keys.held(Mapping::Sneak) => {
                ("ec_ad:therimoss", "ec_ad:mob.dino.egg.hatches", true)
            }
            "ec_ad:obsidiceratops_egg" if self.keys.held(Mapping::Sneak) => {
                ("ec_ad:obsidiceratops", "ec_ad:mob.dino.egg.hatches", true)
            }
            "ec_ad:sculkraptor_egg" if self.keys.held(Mapping::Sneak) => {
                ("ec_ad:sculkraptor", "ec_ad:mob.dino.egg.hatches", true)
            }
            "ec_ad:chorusoatl_egg" if self.keys.held(Mapping::Sneak) => {
                ("ec_ad:chorusoatl", "ec_ad:mob.dino.egg.hatches", true)
            }
            _ => {
                // Check right-clicking placed Totem blocks for passive blessing!
                if let Some(hit) = block_hit {
                    let bpos = hit.pos;
                    let bname = self
                        .res
                        .facts()
                        .get(self.world.block(bpos[0], bpos[1], bpos[2]))
                        .name
                        .clone();
                    let effect = match &*bname {
                        "ec_ad:lush_totem" => Some("regeneration"),
                        "ec_ad:tropic_totem" => Some("speed"),
                        "ec_ad:burning_totem" => Some("fire_resistance"),
                        "ec_ad:echo_totem" => Some("night_vision"),
                        "ec_ad:fearful_totem" => Some("strength"),
                        "ec_ad:tidal_totem" => Some("water_breathing"),
                        "ec_ad:soaring_totem" => Some("slow_falling"),
                        _ => None,
                    };
                    if let Some(eff) = effect {
                        self.potions.effects.add(EffectInstance::new(eff, 1200, 0));
                        let at = [
                            bpos[0] as f64 + 0.5,
                            bpos[1] as f64 + 1.0,
                            bpos[2] as f64 + 0.5,
                        ];
                        self.emit_sound("minecraft:block.amethyst_block.chime", at, 1.0, 1.0);
                        self.spawn_mob_particles(ParticleType::HappyVillager, at, 0.5, 8);
                        self.swing_arm();
                        return Ok(true);
                    }
                }
                return Ok(false);
            }
        };
        let Some(hit) = block_hit else {
            return Ok(false);
        };
        if self.remote.is_some() {
            return Ok(true);
        }
        let spawn_pos = hit.beside();
        let pos = Vec3::new(
            spawn_pos[0] as f64 + 0.5,
            spawn_pos[1] as f64 + 0.05,
            spawn_pos[2] as f64 + 0.5,
        );
        if self.spawn_alexs_mob_at(entity_id, pos, is_egg) {
            if is_egg {
                let owner = self
                    .collect_live_players()
                    .first()
                    .map(|lp| lp.uuid)
                    .or(self.level.player_uuid);
                if let Some(baby) = self.mobs.last_mut() {
                    baby.extra.tame = true;
                    baby.extra.owner = owner;
                }
                self.spawn_mob_particles(
                    ParticleType::HappyVillager,
                    [pos.x, pos.y + 0.6, pos.z],
                    0.5,
                    8,
                );
            }
            self.emit_sound(spawn_sound, [pos.x, pos.y, pos.z], 0.9, 1.0);
            self.consume_held();
            self.swing_arm();
        }
        Ok(true)
    }

    /// Right-click mob interaction for `ec_ad:lushsaur`, `ec_ad:therimoss`, and `ec_ad:obsidiceratops`.
    pub(crate) fn interact_archies_dinosaurs_mob(&mut self, mob_id: u32) -> crate::Result<bool> {
        let Some(idx) = self.mobs.iter().position(|m| m.id == mob_id && m.alive()) else {
            return Ok(false);
        };
        let kind_id = self.mobs[idx].kind.id.clone();
        if !matches!(
            kind_id.as_str(),
            "ec_ad:lushsaur"
                | "ec_ad:therimoss"
                | "ec_ad:obsidiceratops"
                | "ec_ad:sculkraptor"
                | "ec_ad:sculksaur"
                | "ec_ad:coralosaur"
                | "ec_ad:chorusoatl"
                | "ec_ad:archie"
                | "ec_ad:sculkraptor_nest"
        ) {
            return Ok(false);
        }
        if self.remote.is_some() {
            return Ok(true);
        }

        let held_item = self.held().map(|s| s.item.to_string()).unwrap_or_default();
        let sneaking = self.keys.held(Mapping::Sneak);
        let at = [
            self.mobs[idx].position.x,
            self.mobs[idx].position.y + 1.0,
            self.mobs[idx].position.z,
        ];

        // ec_ad:sculksaur boss: pop DATA_WARTS (max 3) to harvest sculk_toxin & enrage Sculksaur.
        if kind_id == "ec_ad:sculksaur" {
            if self.mobs[idx].extra.ints[2] < 3 {
                self.mobs[idx].extra.ints[2] += 1;
                let count = 1 + self.world.random.next_int_bound(2).unwrap_or(0) as u32;
                self.spawn_item(
                    ItemStack::new("ec_ad:sculk_toxin", count),
                    at,
                    [0.0, 0.25, 0.0],
                    10,
                );
                self.emit_sound("ec_ad:mob.sculksaur.wart_pop", at, 1.4, 1.0);
                self.spawn_mob_particles(ParticleType::SculkSoul, at, 0.8, 10);
                if held_item == "minecraft:shears" && !self.creative {
                    self.damage_held(1);
                }
                let _ = self.mob_hits_mob(
                    mob_id,
                    4.0,
                    Damage {
                        kind: DamageKind::MobAttack,
                        attacker: Some(Who::Player),
                        from: self
                            .player
                            .as_ref()
                            .map(|p| [p.position.x, p.position.y, p.position.z]),
                        attacker_species: None,
                    },
                );
                if !self.creative
                    && let Some(m) = self.mobs.iter_mut().find(|m| m.id == mob_id && m.alive())
                {
                    m.ai.target = Some(Who::Player);
                }
                self.swing_arm();
                return Ok(true);
            }
            return Ok(false);
        }

        // ec_ad:archie NPC: full Merchant Trading GUI + Shift+Right-click follow/stop toggle.
        if kind_id == "ec_ad:archie" {
            let owner = self
                .collect_live_players()
                .first()
                .map(|p| p.uuid)
                .or(self.level.player_uuid)
                .unwrap_or([0, 0, 0, 1]);
            let was_tame = self.mobs[idx].extra.tame;
            self.mobs[idx].extra.tame = true;
            self.mobs[idx].extra.owner = Some(owner);

            if sneaking && was_tame {
                let sit = !self.mobs[idx].extra.sitting;
                self.mobs[idx].extra.sitting = sit;
                self.mobs[idx].extra.sitting_pose = sit;
                if sit {
                    self.mobs[idx].nav_stop();
                }
                let (key, snd) = if sit {
                    ("gui.ec_ad.archie.on_stop", "ec_ad:mob.archie.deny")
                } else {
                    ("gui.ec_ad.archie.on_follow", "ec_ad:mob.archie.accept")
                };
                self.send_overlay_message(horizon_client::text::Text::tr(key, &[]));
                self.emit_sound(snd, at, 1.0, 1.0);
                self.swing_arm();
                return Ok(true);
            }

            self.mobs[idx].extra.sitting = false;
            self.mobs[idx].extra.sitting_pose = false;
            let (key, snd) = if !was_tame {
                ("gui.ec_ad.archie.intro", "ec_ad:mob.archie.intro")
            } else {
                ("gui.ec_ad.archie.on_trade", "ec_ad:mob.archie.friend")
            };
            self.send_overlay_message(horizon_client::text::Text::tr(key, &[]));
            self.emit_sound(snd, at, 1.0, 1.0);
            self.open_custom_merchant(
                archie_merchant_offers(),
                horizon_client::text::Text::tr("entity.ec_ad.archie", &[]),
            );
            self.swing_arm();
            return Ok(true);
        }

        // ec_ad:sculkraptor_nest: harvest Sculkraptor Egg & alert nearby Sculkraptors.
        if kind_id == "ec_ad:sculkraptor_nest" {
            if self.mobs[idx].extra.ints[0] == 0 {
                self.mobs[idx].extra.ints[0] = 1;
                let egg = ItemStack::new("ec_ad:sculkraptor_egg", 1);
                if let Some(rest) = self.add_stack_to_inventory(egg) {
                    self.spawn_item(rest, at, [0.0, 0.25, 0.0], 10);
                }
                self.emit_sound("ec_ad:mob.sculkraptor.nest.egg", at, 1.0, 1.0);
                self.spawn_mob_particles(ParticleType::SculkSoul, at, 0.5, 6);
                let nest_pos = self.mobs[idx].position;
                for m in &mut self.mobs {
                    if m.kind.id == "ec_ad:sculkraptor"
                        && m.alive()
                        && !m.extra.tame
                        && m.position.distance_squared(nest_pos) <= 400.0
                    {
                        m.ai.target = Some(Who::Player);
                    }
                }
                self.swing_arm();
                return Ok(true);
            }
            return Ok(false);
        }

        if kind_id == "ec_ad:lushsaur" {
            if held_item == "minecraft:shears"
                && !self.mobs[idx].is_baby()
                && !self.mobs[idx].extra.flag
            {
                self.mobs[idx].extra.flag = true;
                let count = 1 + self.world.random.next_int_bound(2).unwrap_or(0) as u32;
                self.spawn_item(
                    ItemStack::new("minecraft:moss_block", count),
                    at,
                    [0.0, 0.2, 0.0],
                    10,
                );
                if !self.creative {
                    self.damage_held(1);
                }
                self.emit_sound("ec_ad:mob.lushsaur.shear", at, 1.0, 1.0);
                self.swing_arm();
                return Ok(true);
            }

            if held_item == "minecraft:glow_berries" {
                if !self.mobs[idx].extra.tame {
                    let owner = self
                        .collect_live_players()
                        .first()
                        .map(|p| p.uuid)
                        .or(self.level.player_uuid)
                        .unwrap_or([0, 0, 0, 1]);
                    self.consume_held();
                    if self.world.random.next_int_bound(3).unwrap_or(0) == 0 {
                        self.mobs[idx].extra.tame = true;
                        self.mobs[idx].extra.owner = Some(owner);
                        self.mobs[idx].extra.sitting = false;
                        self.mobs[idx].extra.sitting_pose = false;
                        self.spawn_mob_particles(ParticleType::Heart, at, 0.7, 7);
                        self.emit_sound("ec_ad:mob.lushsaur.idle", at, 1.0, 1.15);
                    } else {
                        self.spawn_mob_particles(ParticleType::Smoke, at, 0.5, 5);
                    }
                    self.swing_arm();
                    return Ok(true);
                }

                let max_hp = self.mobs[idx].kind.max_health;
                if self.mobs[idx].health < max_hp {
                    self.mobs[idx].health = (self.mobs[idx].health + 6.0).min(max_hp);
                    self.mobs[idx].extra.ints[1] = 1200;
                    self.consume_held();
                    self.spawn_mob_particles(ParticleType::Heart, at, 0.6, 4);
                    self.emit_sound("ec_ad:mob.lushsaur.eat", at, 0.9, 1.0);
                    self.swing_arm();
                    return Ok(true);
                }

                if !self.mobs[idx].is_baby()
                    && self.mobs[idx].extra.in_love <= 0
                    && self.mobs[idx].extra.age == 0
                {
                    self.mobs[idx].extra.in_love = 600;
                    self.mobs[idx].extra.ints[1] = 1200;
                    self.consume_held();
                    self.spawn_mob_particles(ParticleType::Heart, at, 0.7, 7);
                    self.emit_sound("ec_ad:mob.lushsaur.eat", at, 0.9, 1.0);
                    self.swing_arm();
                    return Ok(true);
                }
            }

            if self.mobs[idx].extra.tame {
                if is_theri_claws(&held_item) {
                    let tier = match held_item.as_str() {
                        "ec_ad:theri_claw_copper" => 1,
                        "ec_ad:theri_claw_iron" => 2,
                        "ec_ad:theri_claw_gold" => 3,
                        "ec_ad:theri_claw_diamond" => 4,
                        "ec_ad:theri_claw_netherite" => 5,
                        _ => 0,
                    };
                    if tier > 0 && self.mobs[idx].extra.ints[2] != tier {
                        self.mobs[idx].extra.ints[2] = tier;
                        if !self.creative {
                            self.consume_held();
                        }
                        self.emit_sound("minecraft:item.armor.equip_iron", at, 0.9, 1.0);
                        self.spawn_mob_particles(ParticleType::Crit, at, 0.6, 8);
                        self.swing_arm();
                        return Ok(true);
                    }
                }
                if sneaking || self.mobs[idx].is_baby() {
                    let sit = !self.mobs[idx].extra.sitting;
                    self.mobs[idx].extra.sitting = sit;
                    self.mobs[idx].extra.sitting_pose = sit;
                    self.mobs[idx].nav_stop();
                    self.emit_sound(
                        "ec_ad:mob.lushsaur.rest",
                        at,
                        0.85,
                        if sit { 0.9 } else { 1.1 },
                    );
                } else {
                    self.mobs[idx].extra.sitting = false;
                    self.mobs[idx].extra.sitting_pose = false;
                    self.start_riding(mob_id);
                }
                self.swing_arm();
                return Ok(true);
            }
            return Ok(false);
        }

        if kind_id == "ec_ad:therimoss" {
            if is_therimoss_food(&held_item) {
                if !self.mobs[idx].extra.tame {
                    let owner = self
                        .collect_live_players()
                        .first()
                        .map(|p| p.uuid)
                        .or(self.level.player_uuid)
                        .unwrap_or([0, 0, 0, 1]);
                    self.consume_held();
                    if self.world.random.next_int_bound(3).unwrap_or(0) == 0 {
                        self.mobs[idx].extra.tame = true;
                        self.mobs[idx].extra.owner = Some(owner);
                        self.mobs[idx].extra.sitting = false;
                        self.mobs[idx].extra.sitting_pose = false;
                        self.spawn_mob_particles(ParticleType::Heart, at, 0.7, 7);
                        self.emit_sound("ec_ad:mob.therimoss.idle", at, 1.0, 1.15);
                    } else {
                        self.spawn_mob_particles(ParticleType::Smoke, at, 0.5, 5);
                        self.emit_sound("ec_ad:mob.therimoss.eat", at, 0.9, 1.0);
                    }
                    self.swing_arm();
                    return Ok(true);
                }

                let max_hp = self.mobs[idx].kind.max_health;
                if self.mobs[idx].health < max_hp {
                    self.mobs[idx].health = (self.mobs[idx].health + 6.0).min(max_hp);
                    self.consume_held();
                    self.spawn_mob_particles(ParticleType::Heart, at, 0.6, 4);
                    self.emit_sound("ec_ad:mob.therimoss.eat", at, 0.9, 1.0);
                    self.swing_arm();
                    return Ok(true);
                }

                if !self.mobs[idx].is_baby()
                    && self.mobs[idx].extra.in_love <= 0
                    && self.mobs[idx].extra.age == 0
                {
                    self.mobs[idx].extra.in_love = 600;
                    self.consume_held();
                    self.spawn_mob_particles(ParticleType::Heart, at, 0.7, 7);
                    self.emit_sound("ec_ad:mob.therimoss.eat", at, 0.9, 1.0);
                    self.swing_arm();
                    return Ok(true);
                }
            }

            if self.mobs[idx].extra.tame {
                if is_theri_claws(&held_item) {
                    let tier = match held_item.as_str() {
                        "ec_ad:theri_claw_copper" => 1,
                        "ec_ad:theri_claw_iron" => 2,
                        "ec_ad:theri_claw_gold" => 3,
                        "ec_ad:theri_claw_diamond" => 4,
                        "ec_ad:theri_claw_netherite" => 5,
                        _ => 0,
                    };
                    if tier > 0 && self.mobs[idx].extra.ints[2] != tier {
                        self.mobs[idx].extra.ints[2] = tier;
                        let claw_stack = self.held().cloned().map(|mut s| {
                            s.count = 1;
                            s
                        });
                        self.mobs[idx].extra.set_body_stack(claw_stack);
                        if !self.creative {
                            self.consume_held();
                        }
                        self.emit_sound("minecraft:item.armor.equip_iron", at, 0.9, 1.0);
                        self.spawn_mob_particles(ParticleType::Crit, at, 0.6, 8);
                        self.swing_arm();
                        return Ok(true);
                    }
                }
                if sneaking && !self.mobs[idx].is_baby() {
                    if held_item == "minecraft:stick" {
                        let sit = !self.mobs[idx].extra.sitting;
                        self.mobs[idx].extra.sitting = sit;
                        self.mobs[idx].extra.sitting_pose = sit;
                        self.mobs[idx].nav_stop();
                        self.emit_sound(
                            "ec_ad:mob.therimoss.idle",
                            at,
                            0.85,
                            if sit { 0.85 } else { 1.1 },
                        );
                    } else {
                        self.open_mount_menu(idx);
                    }
                } else if self.mobs[idx].is_baby() {
                    let sit = !self.mobs[idx].extra.sitting;
                    self.mobs[idx].extra.sitting = sit;
                    self.mobs[idx].extra.sitting_pose = sit;
                    self.mobs[idx].nav_stop();
                    self.emit_sound(
                        "ec_ad:mob.therimoss.idle",
                        at,
                        0.85,
                        if sit { 0.85 } else { 1.1 },
                    );
                } else {
                    self.mobs[idx].extra.sitting = false;
                    self.mobs[idx].extra.sitting_pose = false;
                    self.start_riding(mob_id);
                }
                self.swing_arm();
                return Ok(true);
            }
            return Ok(false);
        }

        if kind_id == "ec_ad:sculkraptor" {
            let is_food = matches!(
                held_item.as_str(),
                "minecraft:echo_shard" | "minecraft:sculk_vein" | "minecraft:rotten_flesh"
            );
            if is_food {
                if !self.mobs[idx].extra.tame {
                    let owner = self
                        .collect_live_players()
                        .first()
                        .map(|p| p.uuid)
                        .or(self.level.player_uuid)
                        .unwrap_or([0, 0, 0, 1]);
                    self.consume_held();
                    if self.world.random.next_int_bound(3).unwrap_or(0) == 0 {
                        self.mobs[idx].extra.tame = true;
                        self.mobs[idx].extra.owner = Some(owner);
                        self.mobs[idx].extra.sitting = false;
                        self.mobs[idx].extra.sitting_pose = false;
                        self.spawn_mob_particles(ParticleType::Heart, at, 0.6, 7);
                        self.emit_sound("ec_ad:mob.sculkraptor.idle", at, 1.0, 1.2);
                    } else {
                        self.spawn_mob_particles(ParticleType::Smoke, at, 0.5, 5);
                        self.emit_sound("ec_ad:mob.sculkraptor.sniff", at, 0.9, 1.0);
                    }
                    self.swing_arm();
                    return Ok(true);
                }

                let max_hp = self.mobs[idx].kind.max_health;
                if self.mobs[idx].health < max_hp {
                    self.mobs[idx].health = (self.mobs[idx].health + 6.0).min(max_hp);
                    self.consume_held();
                    self.spawn_mob_particles(ParticleType::Heart, at, 0.5, 4);
                    self.emit_sound("ec_ad:mob.sculkraptor.idle", at, 0.9, 1.15);
                    self.swing_arm();
                    return Ok(true);
                }

                if !self.mobs[idx].is_baby()
                    && self.mobs[idx].extra.in_love <= 0
                    && self.mobs[idx].extra.age == 0
                {
                    self.mobs[idx].extra.in_love = 600;
                    self.consume_held();
                    self.spawn_mob_particles(ParticleType::Heart, at, 0.6, 7);
                    self.swing_arm();
                    return Ok(true);
                }
            }

            if self.mobs[idx].extra.tame {
                let sit = !self.mobs[idx].extra.sitting;
                self.mobs[idx].extra.sitting = sit;
                self.mobs[idx].extra.sitting_pose = sit;
                self.mobs[idx].nav_stop();
                self.emit_sound(
                    "ec_ad:mob.sculkraptor.sniff",
                    at,
                    0.85,
                    if sit { 0.85 } else { 1.15 },
                );
                self.swing_arm();
                return Ok(true);
            }
            return Ok(false);
        }

        if kind_id == "ec_ad:chorusoatl" {
            if held_item == "minecraft:chorus_fruit" {
                if !self.mobs[idx].extra.tame {
                    let owner = self
                        .collect_live_players()
                        .first()
                        .map(|p| p.uuid)
                        .or(self.level.player_uuid)
                        .unwrap_or([0, 0, 0, 1]);
                    self.consume_held();
                    if self.world.random.next_int_bound(3).unwrap_or(0) == 0 {
                        self.mobs[idx].extra.tame = true;
                        self.mobs[idx].extra.owner = Some(owner);
                        self.mobs[idx].extra.sitting = false;
                        self.mobs[idx].extra.sitting_pose = false;
                        self.spawn_mob_particles(ParticleType::Heart, at, 0.7, 7);
                        self.emit_sound("ec_ad:mob.chorusoatl.tame", at, 1.0, 1.0);
                    } else {
                        self.spawn_mob_particles(ParticleType::Smoke, at, 0.5, 5);
                        self.emit_sound("ec_ad:mob.chorusoatl.idle", at, 0.9, 1.0);
                    }
                    self.swing_arm();
                    return Ok(true);
                }

                let max_hp = self.mobs[idx].kind.max_health;
                if self.mobs[idx].health < max_hp {
                    self.mobs[idx].health = (self.mobs[idx].health + 10.0).min(max_hp);
                    self.consume_held();
                    self.spawn_mob_particles(ParticleType::Heart, at, 0.6, 4);
                    self.emit_sound("ec_ad:mob.chorusoatl.idle", at, 0.9, 1.15);
                    self.swing_arm();
                    return Ok(true);
                }

                if !self.mobs[idx].is_baby()
                    && self.mobs[idx].extra.in_love <= 0
                    && self.mobs[idx].extra.age == 0
                {
                    self.mobs[idx].extra.in_love = 600;
                    self.consume_held();
                    self.spawn_mob_particles(ParticleType::Heart, at, 0.7, 7);
                    self.swing_arm();
                    return Ok(true);
                }
            }

            if self.mobs[idx].extra.tame {
                if is_theri_claws(&held_item) {
                    let tier = match held_item.as_str() {
                        "ec_ad:theri_claw_copper" => 1,
                        "ec_ad:theri_claw_iron" => 2,
                        "ec_ad:theri_claw_gold" => 3,
                        "ec_ad:theri_claw_diamond" => 4,
                        "ec_ad:theri_claw_netherite" => 5,
                        _ => 0,
                    };
                    if tier > 0 && self.mobs[idx].extra.ints[2] != tier {
                        self.mobs[idx].extra.ints[2] = tier;
                        if !self.creative {
                            self.consume_held();
                        }
                        self.emit_sound("minecraft:item.armor.equip_iron", at, 0.9, 1.0);
                        self.spawn_mob_particles(ParticleType::Crit, at, 0.6, 8);
                        self.swing_arm();
                        return Ok(true);
                    }
                }
                if sneaking || self.mobs[idx].is_baby() {
                    let sit = !self.mobs[idx].extra.sitting;
                    self.mobs[idx].extra.sitting = sit;
                    self.mobs[idx].extra.sitting_pose = sit;
                    self.mobs[idx].nav_stop();
                    self.emit_sound(
                        "ec_ad:mob.chorusoatl.idle",
                        at,
                        0.85,
                        if sit { 0.85 } else { 1.15 },
                    );
                } else {
                    self.mobs[idx].extra.sitting = false;
                    self.mobs[idx].extra.sitting_pose = false;
                    self.start_riding(mob_id);
                }
                self.swing_arm();
                return Ok(true);
            }
            return Ok(false);
        }

        if kind_id == "ec_ad:coralosaur" {
            if held_item == "ec_ad:coral_stew" {
                let mut fed = false;
                if !self.mobs[idx].extra.tame {
                    let owner = self
                        .collect_live_players()
                        .first()
                        .map(|p| p.uuid)
                        .or(self.level.player_uuid)
                        .unwrap_or([0, 0, 0, 1]);
                    if self.world.random.next_int_bound(3).unwrap_or(0) == 0 {
                        self.mobs[idx].extra.tame = true;
                        self.mobs[idx].extra.owner = Some(owner);
                        self.mobs[idx].extra.sitting = false;
                        self.mobs[idx].extra.sitting_pose = false;
                        self.spawn_mob_particles(ParticleType::Heart, at, 0.8, 7);
                        self.emit_sound("ec_ad:mob.coralosaur.wake", at, 1.0, 1.1);
                    } else {
                        self.spawn_mob_particles(ParticleType::Smoke, at, 0.6, 5);
                        self.emit_sound("ec_ad:mob.coralosaur.idle", at, 0.9, 1.0);
                    }
                    fed = true;
                } else {
                    let max_hp = self.mobs[idx].kind.max_health;
                    if self.mobs[idx].health < max_hp {
                        self.mobs[idx].health = (self.mobs[idx].health + 15.0).min(max_hp);
                        self.spawn_mob_particles(ParticleType::Heart, at, 0.7, 5);
                        self.emit_sound("ec_ad:mob.coralosaur.idle", at, 0.9, 1.15);
                        fed = true;
                    } else if !self.mobs[idx].is_baby()
                        && self.mobs[idx].extra.in_love <= 0
                        && self.mobs[idx].extra.age == 0
                    {
                        self.mobs[idx].extra.in_love = 600;
                        self.spawn_mob_particles(ParticleType::Heart, at, 0.8, 7);
                        self.emit_sound("ec_ad:mob.coralosaur.idle", at, 0.9, 1.1);
                        fed = true;
                    }
                }
                if fed {
                    if !self.creative {
                        *self.held_mut() = Some(ItemStack::new("minecraft:bowl", 1));
                    }
                    self.swing_arm();
                    return Ok(true);
                }
            }

            if self.mobs[idx].extra.tame {
                if is_theri_claws(&held_item) {
                    let tier = match held_item.as_str() {
                        "ec_ad:theri_claw_copper" => 1,
                        "ec_ad:theri_claw_iron" => 2,
                        "ec_ad:theri_claw_gold" => 3,
                        "ec_ad:theri_claw_diamond" => 4,
                        "ec_ad:theri_claw_netherite" => 5,
                        _ => 0,
                    };
                    if tier > 0 && self.mobs[idx].extra.ints[2] != tier {
                        self.mobs[idx].extra.ints[2] = tier;
                        if !self.creative {
                            self.consume_held();
                        }
                        self.emit_sound("minecraft:item.armor.equip_iron", at, 0.9, 1.0);
                        self.spawn_mob_particles(ParticleType::Crit, at, 0.6, 8);
                        self.swing_arm();
                        return Ok(true);
                    }
                }
                if sneaking && !self.mobs[idx].is_baby() && held_item != "minecraft:stick" {
                    self.open_mount_menu(idx);
                } else if sneaking || self.mobs[idx].is_baby() {
                    let sit = !self.mobs[idx].extra.sitting;
                    self.mobs[idx].extra.sitting = sit;
                    self.mobs[idx].extra.sitting_pose = sit;
                    self.mobs[idx].nav_stop();
                    self.emit_sound(
                        if sit {
                            "ec_ad:mob.coralosaur.sleep"
                        } else {
                            "ec_ad:mob.coralosaur.wake"
                        },
                        at,
                        0.9,
                        1.0,
                    );
                } else {
                    self.mobs[idx].extra.sitting = false;
                    self.mobs[idx].extra.sitting_pose = false;
                    self.start_riding(mob_id);
                }
                self.swing_arm();
                return Ok(true);
            }
            return Ok(false);
        }

        // ec_ad:obsidiceratops interaction:
        // 1. Lava bucket feeds & heals + speed boost, returning empty bucket and refilling glow layer.
        if held_item == "minecraft:lava_bucket" {
            let max_hp = self.mobs[idx].kind.max_health;
            self.mobs[idx].health = (self.mobs[idx].health + 15.0).min(max_hp);
            self.mobs[idx].extra.ints[1] = 600;
            self.mobs[idx].extra.ints[2] = 0; // full glowing lava
            self.mobs[idx].extra.flag = false; // refilled lava
            if !self.creative {
                *self.held_mut() = Some(ItemStack::new("minecraft:bucket", 1));
            }
            self.spawn_mob_particles(ParticleType::Flame, at, 0.6, 8);
            self.emit_sound("ec_ad:mob.obsidiceratops.feed_lava", at, 1.0, 1.0);
            self.swing_arm();
            return Ok(true);
        }

        // 2. Empty bucket harvests lava from an adult Obsidiceratops (0 -> 1 lava_low -> 2 lava_empty).
        if held_item == "minecraft:bucket"
            && !self.mobs[idx].is_baby()
            && self.mobs[idx].extra.ints[2] < 2
        {
            self.mobs[idx].extra.ints[2] = (self.mobs[idx].extra.ints[2] + 1).min(2);
            self.mobs[idx].extra.flag = self.mobs[idx].extra.ints[2] >= 2;
            if !self.creative {
                self.consume_held();
                let filled = ItemStack::new("minecraft:lava_bucket", 1);
                if let Some(rest) = self.add_stack_to_inventory(filled) {
                    self.spawn_item(rest, at, [0.0, 0.2, 0.0], 10);
                }
            }
            self.emit_sound("ec_ad:mob.obsidiceratops.harvest_lava", at, 1.0, 1.0);
            self.swing_arm();
            return Ok(true);
        }

        // 3. Magma block tames, heals, and breeds Obsidiceratops.
        if held_item == "minecraft:magma_block" {
            if !self.mobs[idx].extra.tame {
                let owner = self
                    .collect_live_players()
                    .first()
                    .map(|p| p.uuid)
                    .or(self.level.player_uuid)
                    .unwrap_or([0, 0, 0, 1]);
                self.consume_held();
                if self.world.random.next_int_bound(3).unwrap_or(0) == 0 {
                    self.mobs[idx].extra.tame = true;
                    self.mobs[idx].extra.owner = Some(owner);
                    self.mobs[idx].extra.sitting = false;
                    self.mobs[idx].extra.sitting_pose = false;
                    self.spawn_mob_particles(ParticleType::Heart, at, 0.8, 7);
                    self.emit_sound("ec_ad:mob.obsidiceratops.idle", at, 1.0, 1.1);
                } else {
                    self.spawn_mob_particles(ParticleType::Smoke, at, 0.6, 5);
                    self.emit_sound("ec_ad:mob.obsidiceratops.eat", at, 0.9, 1.0);
                }
                self.swing_arm();
                return Ok(true);
            }

            let max_hp = self.mobs[idx].kind.max_health;
            if self.mobs[idx].health < max_hp {
                self.mobs[idx].health = (self.mobs[idx].health + 10.0).min(max_hp);
                self.consume_held();
                self.spawn_mob_particles(ParticleType::Heart, at, 0.7, 5);
                self.emit_sound("ec_ad:mob.obsidiceratops.eat", at, 0.9, 1.0);
                self.swing_arm();
                return Ok(true);
            }

            if !self.mobs[idx].is_baby()
                && self.mobs[idx].extra.in_love <= 0
                && self.mobs[idx].extra.age == 0
            {
                self.mobs[idx].extra.in_love = 600;
                self.consume_held();
                self.spawn_mob_particles(ParticleType::Heart, at, 0.8, 7);
                self.emit_sound("ec_ad:mob.obsidiceratops.eat", at, 0.9, 1.0);
                self.swing_arm();
                return Ok(true);
            }
        }

        if self.mobs[idx].extra.tame {
            if sneaking || self.mobs[idx].is_baby() {
                let sit = !self.mobs[idx].extra.sitting;
                self.mobs[idx].extra.sitting = sit;
                self.mobs[idx].extra.sitting_pose = sit;
                self.mobs[idx].nav_stop();
                self.emit_sound(
                    "ec_ad:mob.obsidiceratops.idle",
                    at,
                    0.9,
                    if sit { 0.8 } else { 1.05 },
                );
            } else {
                self.mobs[idx].extra.sitting = false;
                self.mobs[idx].extra.sitting_pose = false;
                self.start_riding(mob_id);
            }
            self.swing_arm();
            return Ok(true);
        }

        Ok(false)
    }

    /// Applies Lushsaur, Therimoss, and Obsidiceratops armor set bonuses + Theri Claws wall sliding.
    fn tick_archies_gear_effects(&mut self) {
        // 0. Custom ec_ad status effects on the player:
        //    - ec_ad:fall_negation: cancels accumulated fall distance.
        //    - ec_ad:hunger_reduction: halves hunger exhaustion buildup.
        //    - ec_ad:dazed: applies brief slowness + camera stagger.
        //    - ec_ad:tracked: alerts nearby sculk predators every 20 ticks.
        if self.potions.effects.get("ec_ad:fall_negation").is_some()
            && let Some(p) = self.player.as_mut()
        {
            p.fall_distance = 0.0;
        }
        if self.potions.effects.get("ec_ad:hunger_reduction").is_some()
            && let Some(p) = self.player.as_mut()
        {
            p.health.food.exhaustion = (p.health.food.exhaustion * 0.5).min(0.4);
        }
        if self.potions.effects.get("ec_ad:dazed").is_some() {
            self.potions.effects.add(EffectInstance {
                ambient: true,
                visible: false,
                ..EffectInstance::new("slowness", 20, 2)
            });
            if let Some(p) = self.player.as_mut() {
                p.velocity.x *= 0.65;
                p.velocity.z *= 0.65;
            }
        }
        if self.remote.is_none()
            && self.world.game_time % 20 == 0
            && self.potions.effects.get("ec_ad:tracked").is_some()
            && let Some(ppos) = self.player.as_ref().map(|p| p.position)
        {
            let mut alerted = false;
            for m in &mut self.mobs {
                if matches!(
                    m.kind.id.as_str(),
                    "ec_ad:sculkraptor" | "ec_ad:sculksaur" | "minecraft:warden"
                ) && m.alive()
                    && !m.removed
                    && !m.extra.tame
                    && m.position.distance_squared(ppos) <= 2304.0
                {
                    m.ai.target = Some(Who::Player);
                    alerted = true;
                }
            }
            if alerted {
                self.emit_sound(
                    "ec_ad:mob.sculkraptor.sculk_tracker",
                    [ppos.x, ppos.y + 1.0, ppos.z],
                    0.9,
                    1.0,
                );
            }
        }

        // 1. Theri Claws wall-sliding when airborne against a solid block.
        let holding_claws = self.held().is_some_and(|s| is_theri_claws(&s.item))
            || self
                .offhand
                .as_ref()
                .is_some_and(|s| is_theri_claws(&s.item));
        if holding_claws
            && let Some(p) = self.player.as_mut()
            && !p.ground.on_ground
            && p.velocity.y < -0.12
        {
            let px = p.position.x;
            let py = (p.position.y + 0.9).floor() as i32;
            let pz = p.position.z;
            let facts = self.res.facts();
            let against_wall = [
                ((px + 0.55).floor() as i32, pz.floor() as i32),
                ((px - 0.55).floor() as i32, pz.floor() as i32),
                (px.floor() as i32, (pz + 0.55).floor() as i32),
                (px.floor() as i32, (pz - 0.55).floor() as i32),
            ]
            .into_iter()
            .any(|(bx, bz)| {
                let b = self.world.block(bx, py, bz);
                !facts.is_air(b) && facts.get(b).fluid == Fluid::None
            });
            if against_wall {
                p.velocity.y = -0.12;
                p.fall_distance = 0.0;
                self.potions.effects.add(EffectInstance {
                    ambient: true,
                    visible: false,
                    ..EffectInstance::new("ec_ad:fall_negation", 30, 0)
                });
            }
        }

        // 2. Lushsaur full armor set bonus.
        let full_lush = self.armor[0]
            .as_ref()
            .is_some_and(|s| &*s.item == "ec_ad:lushsaur_helmet")
            && self.armor[1]
                .as_ref()
                .is_some_and(|s| &*s.item == "ec_ad:lushsaur_chestplate")
            && self.armor[2]
                .as_ref()
                .is_some_and(|s| &*s.item == "ec_ad:lushsaur_leggings")
            && self.armor[3]
                .as_ref()
                .is_some_and(|s| &*s.item == "ec_ad:lushsaur_boots");
        if full_lush {
            self.potions.effects.add(EffectInstance {
                ambient: true,
                ..EffectInstance::new("resistance", 25, 0)
            });

            let sneaking = self.keys.held(Mapping::Sneak);
            if sneaking && let Some(p) = self.player.as_ref() {
                let moving = p.velocity.x * p.velocity.x + p.velocity.z * p.velocity.z > 0.0005;
                if !moving {
                    self.potions
                        .effects
                        .add(EffectInstance::new("invisibility", 10, 0).with_flags(false, false));
                }
                if self.remote.is_none() {
                    let ppos = p.position;
                    let max_d2 = if moving { 64.0 } else { 4.0 };
                    for m in &mut self.mobs {
                        if m.ai.target.is_some() && m.position.distance_squared(ppos) > max_d2 {
                            m.ai.target = None;
                        }
                    }
                }
            }
        }

        // 3. Therimoss full armor set bonus.
        let full_theri = self.armor[0]
            .as_ref()
            .is_some_and(|s| &*s.item == "ec_ad:therimoss_helmet")
            && self.armor[1]
                .as_ref()
                .is_some_and(|s| &*s.item == "ec_ad:therimoss_chestplate")
            && self.armor[2]
                .as_ref()
                .is_some_and(|s| &*s.item == "ec_ad:therimoss_leggings")
            && self.armor[3]
                .as_ref()
                .is_some_and(|s| &*s.item == "ec_ad:therimoss_boots");
        let sneak_held = self.keys.held(Mapping::Sneak);
        let sneak_edge = sneak_held && !self.archies_dinosaurs.prev_sneak_held;
        self.archies_dinosaurs.prev_sneak_held = sneak_held;

        if full_theri {
            self.potions.effects.add(EffectInstance {
                ambient: true,
                ..EffectInstance::new("ec_ad:hunger_reduction", 25, 0)
            });
            if let Some(p) = self.player.as_mut() {
                p.health.food.exhaustion = (p.health.food.exhaustion * 0.5).min(0.4);
            }
            if sneak_edge {
                let now = self.world.game_time;
                if now - self.archies_dinosaurs.last_sneak_tap_tick <= 8
                    && !self.cooldowns.is_on_cooldown("ec_ad:therimoss_armor")
                    && let Some(p) = self.player.as_mut()
                {
                    let yaw = p.yaw.to_radians();
                    let pitch = p.pitch.to_radians();
                    let dx = -f64::from(yaw.sin() * pitch.cos());
                    let dz = f64::from(yaw.cos() * pitch.cos());
                    p.velocity.x += dx * 1.35;
                    p.velocity.y = p.velocity.y.max(0.0) + 0.25;
                    p.velocity.z += dz * 1.35;
                    p.fall_distance = 0.0;
                    let pat = [p.position.x, p.position.y + 1.0, p.position.z];
                    self.add_cooldown("ec_ad:therimoss_armor".into(), 200);
                    self.potions.effects.add(EffectInstance {
                        ambient: true,
                        ..EffectInstance::new("speed", 300, 1)
                    });
                    self.potions.effects.add(EffectInstance {
                        ambient: true,
                        ..EffectInstance::new("ec_ad:fall_negation", 80, 0)
                    });
                    self.emit_sound("ec_ad:item.armor.equip_therimoss", pat, 1.2, 1.15);
                    self.particles.spawn_astemir_particle(
                        "ec_ad:emitter/leaves",
                        pat,
                        [dx * 0.15, 0.12, dz * 0.15],
                        0.18,
                        28,
                        0.3,
                        None,
                        Some([0.0, 0.0, 0.25, 1.0]),
                        [1.0; 4],
                    );
                }
                self.archies_dinosaurs.last_sneak_tap_tick = now;
            }
        }

        // 4. Obsidiceratops full armor set bonus: Fire Resistance + walk on lava surfaces.
        let full_obsidi = self.armor[0]
            .as_ref()
            .is_some_and(|s| &*s.item == "ec_ad:obsidiceratops_helmet")
            && self.armor[1]
                .as_ref()
                .is_some_and(|s| &*s.item == "ec_ad:obsidiceratops_chestplate")
            && self.armor[2]
                .as_ref()
                .is_some_and(|s| &*s.item == "ec_ad:obsidiceratops_leggings")
            && self.armor[3]
                .as_ref()
                .is_some_and(|s| &*s.item == "ec_ad:obsidiceratops_boots");
        if full_obsidi {
            self.potions.effects.add(EffectInstance {
                ambient: true,
                ..EffectInstance::new("fire_resistance", 25, 0)
            });
            if !sneak_held && let Some(p) = self.player.as_mut() {
                let bx = p.position.x.floor() as i32;
                let by = (p.position.y - 0.15).floor() as i32;
                let bz = p.position.z.floor() as i32;
                let facts = self.res.facts();
                if facts.get(self.world.block(bx, by, bz)).fluid == Fluid::Lava {
                    p.ground.on_ground = true;
                    p.fall_distance = 0.0;
                    if p.velocity.y < 0.0 {
                        p.velocity.y = 0.0;
                    }
                    let surface_y = (by as f64) + 0.9;
                    if p.position.y < surface_y {
                        p.position.y = surface_y;
                    }
                }
            }
        }
        // 5. Sculksaur full armor set bonus: quiet stealth + double-tap Sneak Sonic Explosion (16-block AOE, 20s CD).
        let full_sculksaur = self.armor[0]
            .as_ref()
            .is_some_and(|s| &*s.item == "ec_ad:sculksaur_helmet")
            && self.armor[1]
                .as_ref()
                .is_some_and(|s| &*s.item == "ec_ad:sculksaur_chestplate")
            && self.armor[2]
                .as_ref()
                .is_some_and(|s| &*s.item == "ec_ad:sculksaur_leggings")
            && self.armor[3]
                .as_ref()
                .is_some_and(|s| &*s.item == "ec_ad:sculksaur_boots");
        if full_sculksaur {
            if self.remote.is_none()
                && let Some(p) = self.player.as_ref()
            {
                let ppos = p.position;
                for m in &mut self.mobs {
                    if matches!(
                        m.kind.id.as_str(),
                        "minecraft:warden" | "ec_ad:sculkraptor" | "ec_ad:sculksaur"
                    ) && m.ai.target.is_some()
                        && m.position.distance_squared(ppos) > 36.0
                    {
                        m.ai.target = None;
                    }
                }
            }
            if sneak_edge {
                let now = self.world.game_time;
                if now - self.archies_dinosaurs.last_sneak_tap_tick <= 8
                    && !self.cooldowns.is_on_cooldown("ec_ad:sculksaur_armor")
                    && let Some(p) = self.player.as_ref()
                {
                    let ppos = p.position;
                    let pat = [ppos.x, ppos.y + 1.0, ppos.z];
                    self.add_cooldown("ec_ad:sculksaur_armor".into(), 400);
                    self.emit_sound("ec_ad:item.armor.explosion", pat, 2.5, 1.0);
                    self.spawn_mob_particles(ParticleType::SonicBoom, pat, 2.0, 5);
                    if self.remote.is_none() {
                        let mut blasted: Vec<(u32, f64, f64)> = Vec::new();
                        for m in &self.mobs {
                            if !m.alive() || m.removed || m.extra.tame {
                                continue;
                            }
                            let dx = m.position.x - ppos.x;
                            let dy = m.position.y - ppos.y;
                            let dz = m.position.z - ppos.z;
                            let d2 = dx * dx + dy * dy + dz * dz;
                            if d2 <= 256.0 {
                                let hd = (dx * dx + dz * dz).sqrt().max(1e-4);
                                blasted.push((m.id, dx / hd, dz / hd));
                            }
                        }
                        for (tid, nx, nz) in blasted {
                            let hit = self.mob_hits_mob(
                                tid,
                                10.0,
                                Damage {
                                    kind: DamageKind::SonicBoom,
                                    attacker: Some(Who::Player),
                                    from: Some(pat),
                                    attacker_species: None,
                                },
                            );
                            if hit && let Some(t) = self.mobs.iter_mut().find(|m| m.id == tid) {
                                t.velocity.x += nx * 1.4;
                                t.velocity.y += 0.45;
                                t.velocity.z += nz * 1.4;
                                t.add_effect("ec_ad:dazed", 80, 0);
                            }
                        }
                    }
                }
                self.archies_dinosaurs.last_sneak_tap_tick = now;
            }
        }

        // 6. Coralosaur full armor set bonus: Oceanic Adaptation + double-tap Sneak summons 2 allied Guardians (30s CD).
        let full_coral = self.armor[0]
            .as_ref()
            .is_some_and(|s| &*s.item == "ec_ad:coralosaur_helmet")
            && self.armor[1]
                .as_ref()
                .is_some_and(|s| &*s.item == "ec_ad:coralosaur_chestplate")
            && self.armor[2]
                .as_ref()
                .is_some_and(|s| &*s.item == "ec_ad:coralosaur_leggings")
            && self.armor[3]
                .as_ref()
                .is_some_and(|s| &*s.item == "ec_ad:coralosaur_boots");
        if full_coral {
            self.potions.effects.add(EffectInstance {
                ambient: true,
                ..EffectInstance::new("water_breathing", 25, 0)
            });
            self.potions.effects.add(EffectInstance {
                ambient: true,
                ..EffectInstance::new("conduit_power", 25, 0)
            });
            self.potions.effects.add(EffectInstance {
                ambient: true,
                ..EffectInstance::new("dolphins_grace", 25, 0)
            });
            if sneak_edge {
                let now = self.world.game_time;
                if now - self.archies_dinosaurs.last_sneak_tap_tick <= 8
                    && !self.cooldowns.is_on_cooldown("ec_ad:coralosaur_armor")
                    && let Some(p) = self.player.as_ref()
                {
                    if !p.fluids.was_touching_water {
                        self.send_overlay_message(horizon_client::text::Text::tr(
                            "message.ec_ad.armor.coralosaur.not_in_water",
                            &[],
                        ));
                    } else {
                        let ppos = p.position;
                        let pat = [ppos.x, ppos.y + 1.0, ppos.z];
                        self.add_cooldown("ec_ad:coralosaur_armor".into(), 600);
                        self.emit_sound("minecraft:entity.guardian.ambient", pat, 1.5, 1.1);
                        if self.remote.is_none() {
                            let owner = self
                                .collect_live_players()
                                .first()
                                .map(|lp| lp.uuid)
                                .or(self.level.player_uuid);
                            for ox in [-1.5, 1.5] {
                                let gpos = Vec3::new(ppos.x + ox, ppos.y + 0.5, ppos.z + 1.5);
                                if self.spawn_alexs_mob_at("minecraft:guardian", gpos, false)
                                    && let Some(g) = self.mobs.last_mut()
                                {
                                    g.extra.tame = true;
                                    g.extra.owner = owner;
                                }
                            }
                        }
                    }
                }
                self.archies_dinosaurs.last_sneak_tap_tick = now;
            }
        }

        // 7. Chorusoatl full armor set bonus: Slow Falling + double-tap Sneak teleports up to 45 blocks (15s CD).
        let full_chorus = self.armor[0]
            .as_ref()
            .is_some_and(|s| &*s.item == "ec_ad:chorusoatl_helmet")
            && self.armor[1]
                .as_ref()
                .is_some_and(|s| &*s.item == "ec_ad:chorusoatl_chestplate")
            && self.armor[2]
                .as_ref()
                .is_some_and(|s| &*s.item == "ec_ad:chorusoatl_leggings")
            && self.armor[3]
                .as_ref()
                .is_some_and(|s| &*s.item == "ec_ad:chorusoatl_boots");
        if full_chorus {
            self.potions.effects.add(EffectInstance {
                ambient: true,
                ..EffectInstance::new("slow_falling", 25, 0)
            });
        }
        if full_chorus && sneak_edge {
            let now = self.world.game_time;
            if now - self.archies_dinosaurs.last_sneak_tap_tick <= 8
                && !self.cooldowns.is_on_cooldown("ec_ad:chorusoatl_armor")
                && let Some(p) = self.player.as_mut()
            {
                let yaw = p.yaw.to_radians();
                let pitch = p.pitch.to_radians();
                let dir_x = -f64::from(yaw.sin() * pitch.cos());
                let dir_y = -f64::from(pitch.sin());
                let dir_z = f64::from(yaw.cos() * pitch.cos());
                let start = p.position;
                let mut best = start;
                let facts = self.res.facts();
                for step in 1..=45 {
                    let d = step as f64;
                    let nx = start.x + dir_x * d;
                    let ny = start.y + dir_y * d;
                    let nz = start.z + dir_z * d;
                    let bx = nx.floor() as i32;
                    let by = ny.floor() as i32;
                    let bz = nz.floor() as i32;
                    let feet = self.world.block(bx, by, bz);
                    let head = self.world.block(bx, by + 1, bz);
                    if !facts.is_air(feet) && facts.get(feet).fluid == Fluid::None {
                        break;
                    }
                    if !facts.is_air(head) && facts.get(head).fluid == Fluid::None {
                        break;
                    }
                    best = Vec3::new(nx, ny, nz);
                }
                p.position = best;
                p.fall_distance = 0.0;
                let pat = [best.x, best.y + 1.0, best.z];
                self.add_cooldown("ec_ad:chorusoatl_armor".into(), 300);
                self.emit_sound("ec_ad:item.armor.teleport", pat, 1.2, 1.0);
                self.spawn_mob_particles(ParticleType::Portal, pat, 1.0, 20);
            }
            self.archies_dinosaurs.last_sneak_tap_tick = now;
        }
    }

    fn is_mob_against_wall(&self, pos: Vec3) -> bool {
        let bx = pos.x.floor() as i32;
        let by = (pos.y + 0.6).floor() as i32;
        let bz = pos.z.floor() as i32;
        let facts = self.res.facts();
        [(1, 0), (-1, 0), (0, 1), (0, -1)]
            .into_iter()
            .any(|(dx, dz)| {
                let b = self.world.block(bx + dx, by, bz + dz);
                !facts.is_air(b) && facts.get(b).fluid == Fluid::None
            })
    }

    /// Ticks Archie's Dinosaurs (`lushsaur`, `therimoss`, `obsidiceratops`, `sculkraptor`, `sculksaur`, `coralosaur`, `chorusoatl`, `archie`, `sculkraptor_nest`).
    pub(crate) fn tick_archies_dinosaurs(&mut self) -> crate::Result<()> {
        ensure_ec_ad_egg_renderers();
        ensure_ec_ad_structure_processors();
        self.tick_archies_gear_effects();

        // Mounted active controls & ClimbController for Therimoss and rideable dinos.
        if self.remote.is_none()
            && let Some(mount_id) = self.riding
            && let Some(midx) = self.mobs.iter().position(|m| m.id == mount_id && m.alive())
        {
            let mkind = self.mobs[midx].kind.id.clone();
            let mpos = self.mobs[midx].position;
            let sneaking = self.keys.held(Mapping::Sneak);
            let jumping = self.keys.held(Mapping::Jump);
            let forward = self.keys.held(Mapping::Forward);
            let swinging = self.swing.swinging() && self.swing.old_animation == 0.0;
            let (pyaw, ppitch) = (self.yaw, self.pitch);

            if mkind == "ec_ad:therimoss" {
                let against_wall = self.is_mob_against_wall(mpos);
                if against_wall && (forward || jumping || sneaking || !self.mobs[midx].on_ground) {
                    self.mobs[midx].extra.flag2 = true;
                    if forward || jumping {
                        // ClimbController.tryFindLedgeAndMantle: detect solid ledge top ahead with 2 air blocks above it.
                        let rad = f64::from(pyaw.to_radians());
                        let fx = -rad.sin();
                        let fz = rad.cos();
                        let ahead_x = (mpos.x + fx * 1.1).floor() as i32;
                        let ahead_z = (mpos.z + fz * 1.1).floor() as i32;
                        let base_y = mpos.y.floor() as i32;
                        let facts = self.res.facts();
                        let ledge_solid = {
                            let b = self.world.block(ahead_x, base_y + 1, ahead_z);
                            !facts.is_air(b) && facts.get(b).fluid == Fluid::None
                        };
                        let above_clear =
                            facts.is_air(self.world.block(ahead_x, base_y + 2, ahead_z))
                                && facts.is_air(self.world.block(ahead_x, base_y + 3, ahead_z));
                        if ledge_solid && above_clear {
                            self.mobs[midx].position.y += 1.15;
                            self.mobs[midx].position.x += fx * 0.85;
                            self.mobs[midx].position.z += fz * 0.85;
                            self.mobs[midx].velocity.y = 0.25;
                            self.mobs[midx].extra.flag2 = false;
                            self.emit_sound(
                                "ec_ad:mob.therimoss.climb_up",
                                [mpos.x, mpos.y + 1.5, mpos.z],
                                0.95,
                                1.15,
                            );
                        } else {
                            self.mobs[midx].velocity.y = 0.28;
                            if self.world.game_time % 12 == 0 {
                                self.emit_sound(
                                    "ec_ad:mob.therimoss.climb_up",
                                    [mpos.x, mpos.y + 1.2, mpos.z],
                                    0.85,
                                    1.0,
                                );
                            }
                        }
                    } else if sneaking {
                        self.mobs[midx].velocity.y = -0.18;
                        if self.world.game_time % 12 == 0 {
                            self.emit_sound(
                                "ec_ad:mob.therimoss.climb_down",
                                [mpos.x, mpos.y + 1.2, mpos.z],
                                0.85,
                                1.0,
                            );
                        }
                    } else {
                        self.mobs[midx].velocity.y = 0.0;
                    }
                    self.mobs[midx].fall_distance = 0.0;
                } else {
                    self.mobs[midx].extra.flag2 = false;
                }

                if swinging && !self.cooldowns.is_on_cooldown("ec_ad:theri_mount_attack") {
                    self.add_cooldown("ec_ad:theri_mount_attack".into(), 18);
                    let claw_tier = self.mobs[midx].extra.ints[2];
                    let action = if sneaking { 2 } else { 1 }; // 2 = beak, 1 = melee claw
                    self.mobs[midx].extra.ints[1] = action;
                    let st = self.archies_dinosaurs.anim.entry(mount_id).or_default();
                    st.attack = 5.0;
                    citadel::set_anim_progress(mount_id, *st);
                    let dmg = if action == 2 {
                        10.0
                    } else {
                        8.0 + 1.5 * f32::from(claw_tier as i16)
                    };
                    let sound = if action == 2 {
                        "ec_ad:mob.therimoss.beak"
                    } else {
                        "ec_ad:mob.therimoss.melee"
                    };
                    let at = [mpos.x, mpos.y + 1.8, mpos.z];
                    self.emit_sound(sound, at, 1.1, 1.0);
                    if action == 2 {
                        self.particles.spawn_astemir_particle(
                            "ec_ad:emitter/smoke",
                            at,
                            [0.0, 0.03, 0.0],
                            0.6,
                            14,
                            0.0,
                            Some(horizon_client_render::particles::Flipbook {
                                cols: 10,
                                rows: 1,
                                step_x: true,
                                frames: 9,
                            }),
                            None,
                            [1.0; 4],
                        );
                    } else {
                        self.particles.spawn_astemir_particle(
                            "ec_ad:emitter/claw",
                            at,
                            [0.0, 0.02, 0.0],
                            1.5,
                            4,
                            0.0,
                            Some(horizon_client_render::particles::Flipbook {
                                cols: 8,
                                rows: 2,
                                step_x: true,
                                frames: 8,
                            }),
                            None,
                            [1.0; 4],
                        );
                    }
                    let targets: Vec<u32> = self
                        .mobs
                        .iter()
                        .filter(|o| {
                            o.id != mount_id
                                && o.alive()
                                && !o.removed
                                && !o.extra.tame
                                && o.position.distance_squared(mpos) <= 22.0
                        })
                        .map(|o| o.id)
                        .collect();
                    for tid in targets {
                        self.mob_hits_mob(
                            tid,
                            dmg,
                            Damage {
                                kind: DamageKind::MobAttack,
                                attacker: Some(Who::Mob(mount_id)),
                                from: Some([mpos.x, mpos.y, mpos.z]),
                                attacker_species: None,
                            },
                        );
                    }
                } else if sneaking
                    && jumping
                    && !self.cooldowns.is_on_cooldown("ec_ad:theri_mount_throw")
                {
                    self.add_cooldown("ec_ad:theri_mount_throw".into(), 50);
                    let claw_tier = self.mobs[midx].extra.ints[2];
                    self.mobs[midx].extra.ints[1] = 3; // attack3 = throw
                    let st = self.archies_dinosaurs.anim.entry(mount_id).or_default();
                    st.attack = 5.0;
                    citadel::set_anim_progress(mount_id, *st);
                    let yaw_r = pyaw.to_radians();
                    let pitch_r = ppitch.to_radians();
                    let dir = [
                        -f64::from(yaw_r.sin() * pitch_r.cos()),
                        -f64::from(pitch_r.sin()) + 0.12,
                        f64::from(yaw_r.cos() * pitch_r.cos()),
                    ];
                    let start = Vec3::new(mpos.x, mpos.y + 2.4, mpos.z);
                    let mut proj = horizon_client::projectiles::Projectile::new(
                        horizon_client::projectiles::ProjectileKind::Thrown(
                            horizon_client::projectiles::therimoss_projectile(claw_tier),
                        ),
                        start,
                        Some(Who::Mob(mount_id)),
                    );
                    proj.item = Some(ItemStack::new("ec_ad:mossy_claw", 1));
                    let mut rng = horizon_core::random::EntityRandom::own(
                        horizon_core::random::LegacyRandom::new(
                            self.world.game_time ^ i64::from(mount_id),
                        ),
                    );
                    proj.shoot(&mut rng, dir, 1.6, 0.5);
                    self.add_projectile(proj);
                    self.emit_sound(
                        "ec_ad:mob.therimoss.throw",
                        [start.x, start.y, start.z],
                        1.2,
                        1.0,
                    );
                    self.emit_sound(
                        "ec_ad:mob.therimoss.block.throw",
                        [start.x, start.y, start.z],
                        1.0,
                        1.0,
                    );
                }
            } else if mkind == "ec_ad:chorusoatl" {
                if jumping {
                    self.mobs[midx].velocity.y = 0.35;
                    self.mobs[midx].extra.flag = true;
                    self.mobs[midx].fall_distance = 0.0;
                } else if !self.mobs[midx].on_ground && self.mobs[midx].velocity.y < -0.12 {
                    self.mobs[midx].velocity.y = -0.12;
                    self.mobs[midx].fall_distance = 0.0;
                }
                if swinging && !self.cooldowns.is_on_cooldown("ec_ad:chorus_mount_spit") {
                    self.add_cooldown("ec_ad:chorus_mount_spit".into(), 30);
                    let yaw_r = pyaw.to_radians();
                    let pitch_r = ppitch.to_radians();
                    let dir = [
                        -f64::from(yaw_r.sin() * pitch_r.cos()),
                        -f64::from(pitch_r.sin()) + 0.08,
                        f64::from(yaw_r.cos() * pitch_r.cos()),
                    ];
                    let start = Vec3::new(mpos.x, mpos.y + 2.0, mpos.z);
                    let mut proj = horizon_client::projectiles::Projectile::new(
                        horizon_client::projectiles::ProjectileKind::Thrown(
                            horizon_client::projectiles::chorusoatl_spit_projectile(),
                        ),
                        start,
                        Some(Who::Mob(mount_id)),
                    );
                    let mut rng = horizon_core::random::EntityRandom::own(
                        horizon_core::random::LegacyRandom::new(
                            self.world.game_time ^ i64::from(mount_id),
                        ),
                    );
                    proj.shoot(&mut rng, dir, 1.6, 0.5);
                    self.add_projectile(proj);
                    self.emit_sound(
                        "ec_ad:mob.chorusoatl.spit",
                        [start.x, start.y, start.z],
                        1.2,
                        1.0,
                    );
                }
            } else if swinging
                && matches!(
                    mkind.as_str(),
                    "ec_ad:lushsaur" | "ec_ad:obsidiceratops" | "ec_ad:coralosaur"
                )
                && !self.cooldowns.is_on_cooldown("ec_ad:dino_mount_attack")
            {
                self.add_cooldown("ec_ad:dino_mount_attack".into(), 22);
                self.mobs[midx].extra.ints[1] = 1;
                let st = self.archies_dinosaurs.anim.entry(mount_id).or_default();
                st.attack = 5.0;
                citadel::set_anim_progress(mount_id, *st);
                let (dmg, snd) = match mkind.as_str() {
                    "ec_ad:lushsaur" => (12.0, "ec_ad:mob.lushsaur.stomp_explosion"),
                    "ec_ad:obsidiceratops" => (14.0, "ec_ad:mob.obsidiceratops.charge_attack"),
                    _ => (11.0, "ec_ad:mob.coralosaur.bite"),
                };
                self.emit_sound(snd, [mpos.x, mpos.y + 1.5, mpos.z], 1.2, 1.0);
                let targets: Vec<u32> = self
                    .mobs
                    .iter()
                    .filter(|o| {
                        o.id != mount_id
                            && o.alive()
                            && !o.removed
                            && !o.extra.tame
                            && o.position.distance_squared(mpos) <= 25.0
                    })
                    .map(|o| o.id)
                    .collect();
                for tid in targets {
                    self.mob_hits_mob(
                        tid,
                        dmg,
                        Damage {
                            kind: DamageKind::MobAttack,
                            attacker: Some(Who::Mob(mount_id)),
                            from: Some([mpos.x, mpos.y, mpos.z]),
                            attacker_species: None,
                        },
                    );
                }
            }
        }

        // Placed Dino Egg block cracking & hatching near the player.
        if self.remote.is_none()
            && self.world.game_time % 200 == 0
            && let Some(ppos) = self.player.as_ref().map(|p| p.position)
        {
            let px = ppos.x.floor() as i32;
            let py = ppos.y.floor() as i32;
            let pz = ppos.z.floor() as i32;
            let mut hatch_list: Vec<([i32; 3], &'static str)> = Vec::new();
            for dx in -8..=8 {
                for dy in -3..=3 {
                    for dz in -8..=8 {
                        let name = &*self
                            .res
                            .facts()
                            .get(self.world.block(px + dx, py + dy, pz + dz))
                            .name;
                        let baby_kind = match name {
                            "ec_ad:therimoss_egg" => Some("ec_ad:therimoss"),
                            "ec_ad:lushsaur_egg" => Some("ec_ad:lushsaur"),
                            "ec_ad:obsidiceratops_egg" => Some("ec_ad:obsidiceratops"),
                            "ec_ad:sculkraptor_egg" => Some("ec_ad:sculkraptor"),
                            "ec_ad:chorusoatl_egg" => Some("ec_ad:chorusoatl"),
                            _ => None,
                        };
                        if let Some(kind) = baby_kind {
                            let near_heat = kind == "ec_ad:obsidiceratops"
                                && [(0, -1, 0), (1, 0, 0), (-1, 0, 0), (0, 0, 1), (0, 0, -1)]
                                    .into_iter()
                                    .any(|(ox, oy, oz)| {
                                        let nb = self.res.facts().get(self.world.block(
                                            px + dx + ox,
                                            py + dy + oy,
                                            pz + dz + oz,
                                        ));
                                        nb.fluid == Fluid::Lava
                                            || &*nb.name == "minecraft:magma_block"
                                    });
                            let bound = if near_heat { 2 } else { 6 };
                            let roll = self.world.random.next_int_bound(bound).unwrap_or(1);
                            if roll == 0 {
                                hatch_list.push(([px + dx, py + dy, pz + dz], kind));
                            } else if roll == 1 {
                                let ep = [
                                    (px + dx) as f64 + 0.5,
                                    (py + dy) as f64 + 0.5,
                                    (pz + dz) as f64 + 0.5,
                                ];
                                self.emit_sound(
                                    if near_heat {
                                        "ec_ad:mob.obsidiceratops.egg.scorch"
                                    } else {
                                        "ec_ad:mob.dino.egg.cracks"
                                    },
                                    ep,
                                    0.8,
                                    1.0,
                                );
                            }
                        }
                    }
                }
            }
            if !hatch_list.is_empty()
                && let Some(air) = self.pack.assets.registry.default_state("minecraft:air")
            {
                let owner = self
                    .collect_live_players()
                    .first()
                    .map(|lp| lp.uuid)
                    .or(self.level.player_uuid);
                for (bpos, kind) in hatch_list {
                    self.with_level(|b, level, ticks| {
                        b.set_block(
                            level,
                            ticks,
                            BlockPos::new(bpos[0], bpos[1], bpos[2]),
                            air,
                            276,
                        );
                    });
                    let pos = Vec3::new(
                        bpos[0] as f64 + 0.5,
                        bpos[1] as f64 + 0.05,
                        bpos[2] as f64 + 0.5,
                    );
                    if self.spawn_alexs_mob_at(kind, pos, true)
                        && let Some(baby) = self.mobs.last_mut()
                    {
                        baby.extra.tame = true;
                        baby.extra.owner = owner;
                    }
                    self.emit_sound(
                        "ec_ad:mob.dino.egg.hatches",
                        [pos.x, pos.y + 0.5, pos.z],
                        1.0,
                        1.0,
                    );
                    self.spawn_mob_particles(
                        ParticleType::HappyVillager,
                        [pos.x, pos.y + 0.5, pos.z],
                        0.5,
                        8,
                    );
                }
            }
        }

        let rider_yaw = self.player.as_ref().map(|p| p.yaw).unwrap_or(0.0);
        let mut drops: Vec<(ItemStack, [f64; 3])> = Vec::new();
        let mut sounds: Vec<(&'static str, [f64; 3], f32, f32)> = Vec::new();
        let mut particles: Vec<(ParticleType, [f64; 3], f64, usize)> = Vec::new();
        let mut roar_impulses: Vec<(u32, Vec3)> = Vec::new();
        let mut theri_throws: Vec<(u32, u32, Vec3, u8)> = Vec::new();
        let mut obsidi_charges: Vec<(u32, u32, Vec3)> = Vec::new();
        let mut dead_ids: Vec<u32> = Vec::new();
        let mut bred_babies: Vec<(&'static str, Vec3)> = Vec::new();
        let mut love_pairs: Vec<(u32, String, Vec3)> = Vec::new();
        let mut wall_check: HashMap<u32, bool> = HashMap::new();
        let mut lava_check: HashMap<u32, Option<f64>> = HashMap::new();

        for m in &self.mobs {
            if matches!(
                m.kind.id.as_str(),
                "ec_ad:lushsaur"
                    | "ec_ad:therimoss"
                    | "ec_ad:obsidiceratops"
                    | "ec_ad:sculkraptor"
                    | "ec_ad:sculksaur"
                    | "ec_ad:coralosaur"
                    | "ec_ad:chorusoatl"
            ) && m.alive()
                && !m.removed
            {
                if m.kind.id == "ec_ad:therimoss" {
                    wall_check.insert(m.id, self.is_mob_against_wall(m.position));
                }
                if m.kind.id == "ec_ad:obsidiceratops" {
                    let bx = m.position.x.floor() as i32;
                    let by = (m.position.y - 0.15).floor() as i32;
                    let bz = m.position.z.floor() as i32;
                    let on_lava =
                        self.res.facts().get(self.world.block(bx, by, bz)).fluid == Fluid::Lava;
                    lava_check.insert(m.id, on_lava.then_some(by as f64 + 0.9));
                }
                if !m.is_baby() && m.extra.in_love > 0 {
                    love_pairs.push((m.id, m.kind.id.clone(), m.position));
                }
            }
        }

        let mut mated: Vec<u32> = Vec::new();
        for i in 0..love_pairs.len() {
            let (id_a, ref kind_a, pos_a) = love_pairs[i];
            if mated.contains(&id_a) {
                continue;
            }
            for (id_b, kind_b, pos_b) in &love_pairs[i + 1..] {
                if kind_a == kind_b
                    && !mated.contains(id_b)
                    && pos_a.distance_squared(*pos_b) <= 12.25
                {
                    mated.push(id_a);
                    mated.push(*id_b);
                    let baby_kind = match kind_a.as_str() {
                        "ec_ad:lushsaur" => "ec_ad:lushsaur",
                        "ec_ad:therimoss" => "ec_ad:therimoss",
                        "ec_ad:obsidiceratops" => "ec_ad:obsidiceratops",
                        "ec_ad:coralosaur" => "ec_ad:coralosaur",
                        "ec_ad:chorusoatl" => "ec_ad:chorusoatl",
                        _ => "ec_ad:sculkraptor",
                    };
                    bred_babies.push((
                        baby_kind,
                        Vec3::new(
                            (pos_a.x + pos_b.x) * 0.5,
                            pos_a.y.max(pos_b.y),
                            (pos_a.z + pos_b.z) * 0.5,
                        ),
                    ));
                    break;
                }
            }
        }

        // Tick ec_ad:dazed and ec_ad:tracked on all living mobs.
        let mut tracked_mobs: Vec<(u32, Vec3)> = Vec::new();
        if self.remote.is_none() {
            for m in &mut self.mobs {
                if !m.alive() || m.removed {
                    continue;
                }
                if m.has_effect("ec_ad:dazed") {
                    m.velocity.x *= 0.55;
                    m.velocity.z *= 0.55;
                    m.nav_stop();
                }
                if self.world.game_time % 20 == 0 && m.has_effect("ec_ad:tracked") {
                    tracked_mobs.push((m.id, m.position));
                }
            }
            for (tid, tpos) in tracked_mobs {
                let mut alerted = false;
                for m in &mut self.mobs {
                    if m.id != tid
                        && matches!(
                            m.kind.id.as_str(),
                            "ec_ad:sculkraptor" | "ec_ad:sculksaur" | "minecraft:warden"
                        )
                        && m.alive()
                        && !m.removed
                        && !m.extra.tame
                        && m.position.distance_squared(tpos) <= 2304.0
                    {
                        m.ai.target = Some(Who::Mob(tid));
                        alerted = true;
                    }
                }
                if alerted {
                    self.emit_sound(
                        "ec_ad:mob.sculkraptor.sculk_tracker",
                        [tpos.x, tpos.y + 1.0, tpos.z],
                        0.9,
                        1.0,
                    );
                }
            }
        }

        let player_pos_opt = self.player.as_ref().map(|p| p.position);
        let mut coral_grabs: Vec<(u32, Vec3, Who)> = Vec::new();
        let target_positions: HashMap<u32, Vec3> = self
            .mobs
            .iter()
            .filter(|m| m.alive() && !m.removed)
            .map(|m| (m.id, m.position))
            .collect();

        for m in &mut self.mobs {
            let is_lush = m.kind.id == "ec_ad:lushsaur";
            let is_theri = m.kind.id == "ec_ad:therimoss";
            let is_obsidi = m.kind.id == "ec_ad:obsidiceratops";
            let is_raptor = m.kind.id == "ec_ad:sculkraptor";
            let is_sculksaur = m.kind.id == "ec_ad:sculksaur";
            let is_coral = m.kind.id == "ec_ad:coralosaur";
            let is_chorus = m.kind.id == "ec_ad:chorusoatl";
            if !is_lush
                && !is_theri
                && !is_obsidi
                && !is_raptor
                && !is_sculksaur
                && !is_coral
                && !is_chorus
            {
                continue;
            }
            if !m.alive() || m.removed {
                if !m.removed {
                    let at = [m.position.x, m.position.y + 0.5, m.position.z];
                    if is_sculksaur {
                        let toxin = 5 + self.world.random.next_int_bound(2).unwrap_or(0) as u32;
                        let shards = 2 + self.world.random.next_int_bound(2).unwrap_or(0) as u32;
                        drops.push((ItemStack::new("ec_ad:sculk_toxin", toxin), at));
                        drops.push((ItemStack::new("minecraft:echo_shard", shards), at));
                        for _ in 0..2 {
                            let ore_roll = self.world.random.next_int_bound(15).unwrap_or(0);
                            if ore_roll < 2 {
                                let c = 1 + self.world.random.next_int_bound(2).unwrap_or(0) as u32;
                                drops.push((ItemStack::new("minecraft:netherite_scrap", c), at));
                            } else if ore_roll < 7 {
                                let c = 3 + self.world.random.next_int_bound(2).unwrap_or(0) as u32;
                                drops.push((ItemStack::new("minecraft:diamond", c), at));
                            } else {
                                let c = 5 + self.world.random.next_int_bound(5).unwrap_or(0) as u32;
                                drops.push((ItemStack::new("minecraft:gold_ingot", c), at));
                            }
                        }
                        let rare_roll = self.world.random.next_int_bound(39).unwrap_or(0);
                        if rare_roll == 0 {
                            drops.push((ItemStack::new("ec_ad:sculk_bow", 1), at));
                        } else if rare_roll <= 4 {
                            let xp = 20 + self.world.random.next_int_bound(13).unwrap_or(0) as u32;
                            drops.push((ItemStack::new("minecraft:experience_bottle", xp), at));
                        } else if rare_roll <= 8 {
                            drops.push((ItemStack::new("minecraft:enchanted_book", 1), at));
                        }
                        let bonus = match self.world.random.next_int_bound(4).unwrap_or(0) {
                            0 => "minecraft:disc_fragment_5",
                            1 => "minecraft:ender_pearl",
                            2 => "minecraft:saddle",
                            _ => "minecraft:name_tag",
                        };
                        drops.push((ItemStack::new(bonus, 1), at));
                    } else {
                        let count = 1 + self.world.random.next_int_bound(3).unwrap_or(0) as u32;
                        let drop_id = if is_lush {
                            "ec_ad:lush_core"
                        } else if is_theri {
                            "ec_ad:mossy_claw"
                        } else if is_obsidi {
                            "ec_ad:obsidian_horn"
                        } else if is_raptor {
                            "ec_ad:raptor_talon"
                        } else if is_coral {
                            "ec_ad:coral_rib"
                        } else {
                            "ec_ad:chorus_fossil"
                        };
                        drops.push((ItemStack::new(drop_id, count), at));
                    }
                }
                dead_ids.push(m.id);
                continue;
            }

            if mated.contains(&m.id) {
                m.extra.in_love = 0;
                m.extra.age = 6000;
            } else if m.extra.in_love > 0 {
                m.extra.in_love -= 1;
            }

            if m.extra.ints[1] > 0 {
                m.extra.ints[1] -= 1;
            }

            if is_obsidi && let Some(Some(surface_y)) = lava_check.get(&m.id).copied() {
                m.on_ground = true;
                m.fall_distance = 0.0;
                if m.velocity.y < 0.0 {
                    m.velocity.y = 0.0;
                }
                if m.position.y < surface_y {
                    m.position.y = surface_y;
                }
            }

            if is_theri {
                let against = wall_check.get(&m.id).copied().unwrap_or(false);
                let moving_or_riding = m.rider.is_some()
                    || m.ai.target.is_some()
                    || m.velocity.x * m.velocity.x + m.velocity.z * m.velocity.z > 0.002;
                m.extra.flag2 = against && moving_or_riding;
                if m.extra.flag2 {
                    m.velocity.y = if m.rider.is_some_and(|r| r.forward < -0.1) {
                        -0.18
                    } else {
                        0.22
                    };
                }
            }

            if let Some(rider) = m.rider {
                m.extra.sitting = false;
                m.extra.sitting_pose = false;
                m.nav_stop();
                m.yaw = rider_yaw;
                m.body_yaw = rider_yaw;
                m.head_yaw = rider_yaw;
                let rad = f64::from(rider_yaw.to_radians());
                let fwd = f64::from(rider.forward);
                let strf = f64::from(rider.strafe);
                if fwd.abs() > 0.01 || strf.abs() > 0.01 {
                    let base = if is_lush {
                        0.23
                    } else if is_theri {
                        0.27
                    } else if is_coral || is_chorus {
                        0.32
                    } else {
                        0.24
                    };
                    let boost = if (is_lush || is_obsidi) && m.extra.ints[1] > 0 {
                        1.45
                    } else {
                        1.0
                    };
                    let speed = base * boost;
                    let fx = -rad.sin();
                    let fz = rad.cos();
                    let rx = rad.cos();
                    let rz = rad.sin();
                    m.velocity.x = (fx * fwd + rx * strf) * speed;
                    m.velocity.z = (fz * fwd + rz * strf) * speed;
                }
                if rider.jump > 0.0
                    && (m.on_ground || is_coral || is_chorus || (is_theri && m.extra.flag2))
                {
                    m.velocity.y = if is_theri {
                        0.62
                    } else if is_coral || is_chorus {
                        0.32
                    } else {
                        0.52
                    };
                }
            } else if m.extra.sitting {
                m.nav_stop();
            }

            if is_lush {
                let roar_cd = self
                    .archies_dinosaurs
                    .roar_cooldown
                    .entry(m.id)
                    .or_insert(0);
                if *roar_cd > 0 {
                    *roar_cd -= 1;
                }
                let st = self.archies_dinosaurs.anim.entry(m.id).or_default();
                st.begin_tick();
                st.sit = if m.extra.sitting {
                    (st.sit + 1.0).min(10.0)
                } else {
                    (st.sit - 1.0).max(0.0)
                };
                if self.remote.is_none() && m.ai.target.is_some() && *roar_cd == 0 {
                    *roar_cd = 160;
                    st.attack = 10.0;
                    sounds.push((
                        "ec_ad:mob.lushsaur.roar",
                        [m.position.x, m.position.y + 1.5, m.position.z],
                        1.6,
                        1.0,
                    ));
                    sounds.push((
                        "ec_ad:mob.lushsaur.ear_ringing",
                        [m.position.x, m.position.y + 1.5, m.position.z],
                        0.8,
                        1.0,
                    ));
                    roar_impulses.push((m.id, m.position));
                } else if m.hurt_time >= 8 {
                    st.attack = 5.0;
                } else {
                    st.attack = (st.attack - 1.0).max(0.0);
                }
                citadel::set_anim_progress(m.id, *st);
            } else if is_theri {
                let throw_cd = self
                    .archies_dinosaurs
                    .theri_throw_cooldown
                    .entry(m.id)
                    .or_insert(0);
                if *throw_cd > 0 {
                    *throw_cd -= 1;
                }
                let st = self.archies_dinosaurs.anim.entry(m.id).or_default();
                st.begin_tick();
                st.sit = if m.extra.sitting {
                    (st.sit + 1.0).min(10.0)
                } else {
                    (st.sit - 1.0).max(0.0)
                };
                if self.remote.is_none()
                    && let Some(Who::Mob(tid)) = m.ai.target
                    && *throw_cd == 0
                    && let Some(&tpos) = target_positions.get(&tid)
                {
                    let d2 = m.position.distance_squared(tpos);
                    if (25.0..=256.0).contains(&d2) {
                        *throw_cd = 90;
                        st.attack = 5.0;
                        sounds.push((
                            "ec_ad:mob.therimoss.throw",
                            [m.position.x, m.position.y + 1.4, m.position.z],
                            1.2,
                            1.0,
                        ));
                        particles.push((
                            ParticleType::SweepAttack,
                            [m.position.x, m.position.y + 1.8, m.position.z],
                            0.8,
                            2,
                        ));
                        particles.push((
                            ParticleType::Composter,
                            [m.position.x, m.position.y + 1.8, m.position.z],
                            0.6,
                            8,
                        ));
                        theri_throws.push((m.id, tid, m.position, 0));
                    }
                } else if m.hurt_time >= 8 {
                    st.attack = 5.0;
                } else {
                    st.attack = (st.attack - 1.0).max(0.0);
                }
                if m.age % 25 == 0 && !m.fluids.in_water {
                    self.particles.spawn_astemir_particle(
                        "ec_ad:emitter/flies",
                        [m.position.x, m.position.y + 1.8, m.position.z],
                        [0.0, 0.02, 0.0],
                        0.1,
                        50,
                        -0.01,
                        Some(horizon_client_render::particles::Flipbook {
                            cols: 1,
                            rows: 3,
                            step_x: false,
                            frames: 3,
                        }),
                        None,
                        [1.0; 4],
                    );
                }
                citadel::set_anim_progress(m.id, *st);
            } else if is_obsidi {
                // Obsidiceratops charge attack
                let charge_cd = self
                    .archies_dinosaurs
                    .obsidi_charge_cooldown
                    .entry(m.id)
                    .or_insert(0);
                if *charge_cd > 0 {
                    *charge_cd -= 1;
                }
                let st = self.archies_dinosaurs.anim.entry(m.id).or_default();
                st.begin_tick();
                st.sit = if m.extra.sitting {
                    (st.sit + 1.0).min(10.0)
                } else {
                    (st.sit - 1.0).max(0.0)
                };
                if self.remote.is_none()
                    && let Some(Who::Mob(tid)) = m.ai.target
                    && *charge_cd == 0
                    && let Some(&tpos) = target_positions.get(&tid)
                {
                    let dx = tpos.x - m.position.x;
                    let dz = tpos.z - m.position.z;
                    let d2 = dx * dx + dz * dz;
                    if (9.0..=144.0).contains(&d2) {
                        *charge_cd = 120;
                        st.attack = 10.0;
                        let d = d2.sqrt();
                        m.velocity.x += (dx / d) * 1.1;
                        m.velocity.z += (dz / d) * 1.1;
                        sounds.push((
                            "ec_ad:mob.obsidiceratops.charge_attack",
                            [m.position.x, m.position.y + 1.2, m.position.z],
                            1.4,
                            1.0,
                        ));
                        obsidi_charges.push((m.id, tid, m.position));
                    }
                } else if m.hurt_time >= 8 {
                    st.attack = 5.0;
                } else {
                    st.attack = (st.attack - 1.0).max(0.0);
                }
                citadel::set_anim_progress(m.id, *st);
            } else if is_raptor {
                // Sculkraptor ranged sculk spit + sonic scream
                let spit_cd = self
                    .archies_dinosaurs
                    .sculkraptor_spit_cooldown
                    .entry(m.id)
                    .or_insert(0);
                if *spit_cd > 0 {
                    *spit_cd -= 1;
                }
                let st = self.archies_dinosaurs.anim.entry(m.id).or_default();
                st.begin_tick();
                st.sit = if m.extra.sitting {
                    (st.sit + 1.0).min(10.0)
                } else {
                    (st.sit - 1.0).max(0.0)
                };
                if self.remote.is_none()
                    && let Some(Who::Mob(tid)) = m.ai.target
                    && *spit_cd == 0
                    && let Some(&tpos) = target_positions.get(&tid)
                {
                    let d2 = m.position.distance_squared(tpos);
                    if (25.0..=256.0).contains(&d2) {
                        *spit_cd = 75;
                        st.attack = 5.0;
                        sounds.push((
                            "ec_ad:mob.sculkraptor.ranged_attack",
                            [m.position.x, m.position.y + 1.0, m.position.z],
                            1.2,
                            1.0,
                        ));
                        sounds.push((
                            "ec_ad:mob.sculkraptor.sculk_projectile",
                            [tpos.x, tpos.y + 0.8, tpos.z],
                            1.0,
                            1.0,
                        ));
                        particles.push((
                            ParticleType::SculkSoul,
                            [tpos.x, tpos.y + 0.8, tpos.z],
                            0.5,
                            8,
                        ));
                        theri_throws.push((m.id, tid, m.position, 1));
                    } else if d2 <= 25.0 {
                        *spit_cd = 100;
                        st.attack = 9.0;
                        sounds.push((
                            "ec_ad:mob.sculkraptor.scream",
                            [m.position.x, m.position.y + 1.0, m.position.z],
                            1.4,
                            1.0,
                        ));
                        particles.push((
                            ParticleType::SonicBoom,
                            [tpos.x, tpos.y + 0.8, tpos.z],
                            0.4,
                            2,
                        ));
                        obsidi_charges.push((m.id, tid, m.position));
                    }
                } else if m.hurt_time >= 8 {
                    st.attack = 3.0;
                } else {
                    st.attack = (st.attack - 1.0).max(0.0);
                }
                citadel::set_anim_progress(m.id, *st);
            } else if is_sculksaur {
                // Sculksaur boss sonic explosion + roar
                let burst_cd = self
                    .archies_dinosaurs
                    .sculksaur_burst_cooldown
                    .entry(m.id)
                    .or_insert(0);
                if *burst_cd > 0 {
                    *burst_cd -= 1;
                }
                let st = self.archies_dinosaurs.anim.entry(m.id).or_default();
                st.begin_tick();
                if self.remote.is_none() && m.ai.target.is_some() && *burst_cd == 0 {
                    *burst_cd = 160;
                    st.attack = 10.0;
                    sounds.push((
                        "ec_ad:mob.sculksaur.roar",
                        [m.position.x, m.position.y + 2.0, m.position.z],
                        2.2,
                        1.0,
                    ));
                    sounds.push((
                        "ec_ad:mob.sculksaur.explosion",
                        [m.position.x, m.position.y + 1.5, m.position.z],
                        2.0,
                        1.0,
                    ));
                    particles.push((
                        ParticleType::SonicBoom,
                        [m.position.x, m.position.y + 1.5, m.position.z],
                        1.6,
                        5,
                    ));
                    roar_impulses.push((m.id, m.position));
                } else if m.hurt_time >= 8 {
                    st.attack = 5.0;
                } else {
                    st.attack = (st.attack - 1.0).max(0.0);
                }
                citadel::set_anim_progress(m.id, *st);
            } else if is_coral {
                // Coralosaur animation progress + underwater DATA_VICTIM grab/drag-down
                let st = self.archies_dinosaurs.anim.entry(m.id).or_default();
                st.begin_tick();
                st.sit = if m.extra.sitting {
                    (st.sit + 1.0).min(10.0)
                } else {
                    (st.sit - 1.0).max(0.0)
                };
                if self.remote.is_none()
                    && m.fluids.in_water
                    && !m.extra.sitting
                    && self.world.game_time % 10 == 0
                    && let Some(target) = m.ai.target
                {
                    let near = match target {
                        Who::Player => player_pos_opt
                            .is_some_and(|pp| m.position.distance_squared(pp) <= 20.25),
                        Who::Mob(tid) => target_positions
                            .get(&tid)
                            .is_some_and(|tp| m.position.distance_squared(*tp) <= 20.25),
                    };
                    if near {
                        st.attack = 6.0;
                        coral_grabs.push((m.id, m.position, target));
                    }
                }
                if m.hurt_time >= 8 {
                    st.attack = 5.0;
                } else {
                    st.attack = (st.attack - 1.0).max(0.0);
                }
                citadel::set_anim_progress(m.id, *st);
            } else {
                // Chorusoatl ranged chorus spit + flight anim
                let spit_cd = self
                    .archies_dinosaurs
                    .chorus_spit_cooldown
                    .entry(m.id)
                    .or_insert(0);
                if *spit_cd > 0 {
                    *spit_cd -= 1;
                }
                let st = self.archies_dinosaurs.anim.entry(m.id).or_default();
                st.begin_tick();
                st.sit = if m.extra.sitting {
                    (st.sit + 1.0).min(10.0)
                } else {
                    (st.sit - 1.0).max(0.0)
                };
                if self.remote.is_none()
                    && let Some(Who::Mob(tid)) = m.ai.target
                    && *spit_cd == 0
                    && let Some(&tpos) = target_positions.get(&tid)
                {
                    let d2 = m.position.distance_squared(tpos);
                    if (16.0..=256.0).contains(&d2) {
                        *spit_cd = 80;
                        st.attack = 5.0;
                        sounds.push((
                            "ec_ad:mob.chorusoatl.spit",
                            [m.position.x, m.position.y + 1.2, m.position.z],
                            1.2,
                            1.0,
                        ));
                        particles.push((
                            ParticleType::Portal,
                            [tpos.x, tpos.y + 0.8, tpos.z],
                            0.6,
                            12,
                        ));
                        theri_throws.push((m.id, tid, m.position, 2));
                    }
                } else if m.hurt_time >= 8 {
                    st.attack = 5.0;
                } else {
                    st.attack = (st.attack - 1.0).max(0.0);
                }
                citadel::set_anim_progress(m.id, *st);
            }
        }

        for (roarer_id, rpos) in roar_impulses {
            let roarer_tame = self
                .mobs
                .iter()
                .find(|m| m.id == roarer_id)
                .is_some_and(|m| m.extra.tame);
            if !roarer_tame
                && let Some(ppos) = self.player.as_ref().map(|p| p.position)
                && ppos.distance_squared(rpos) <= 36.0
            {
                self.potions
                    .effects
                    .add(EffectInstance::new("ec_ad:dazed", 80, 0));
            }
            for m in &mut self.mobs {
                if m.id == roarer_id || !m.alive() || m.removed || m.extra.tame {
                    continue;
                }
                let dx = m.position.x - rpos.x;
                let dz = m.position.z - rpos.z;
                let d2 = dx * dx + dz * dz;
                if d2 > 0.001 && d2 <= 25.0 {
                    let d = d2.sqrt();
                    m.velocity.x += (dx / d) * 0.75;
                    m.velocity.y += 0.25;
                    m.velocity.z += (dz / d) * 0.75;
                    m.add_effect("ec_ad:dazed", 80, 0);
                }
            }
        }
        // Coralosaur DATA_VICTIM grab & underwater drag-down.
        for (_coral_id, cpos, victim) in coral_grabs {
            match victim {
                Who::Player => {
                    if let Some(p) = self.player.as_mut() {
                        let dx = cpos.x - p.position.x;
                        let dz = cpos.z - p.position.z;
                        p.velocity.x += dx * 0.08;
                        p.velocity.y = p.velocity.y.min(-0.45);
                        p.velocity.z += dz * 0.08;
                        let at = [p.position.x, p.position.y + 0.5, p.position.z];
                        sounds.push(("ec_ad:mob.coralosaur.bury", at, 1.1, 1.0));
                        particles.push((ParticleType::Bubble, at, 0.7, 10));
                    }
                    self.send_overlay_message(horizon_client::text::Text::tr(
                        "message.ec_ad.status.buried",
                        &[],
                    ));
                }
                Who::Mob(tid) => {
                    if let Some(t) = self.mobs.iter_mut().find(|m| m.id == tid && m.alive()) {
                        let dx = cpos.x - t.position.x;
                        let dz = cpos.z - t.position.z;
                        t.velocity.x += dx * 0.08;
                        t.velocity.y = t.velocity.y.min(-0.45);
                        t.velocity.z += dz * 0.08;
                        let at = [t.position.x, t.position.y + 0.5, t.position.z];
                        sounds.push(("ec_ad:mob.coralosaur.bury", at, 1.0, 1.0));
                        particles.push((ParticleType::Bubble, at, 0.7, 8));
                    }
                }
            }
        }
        let mut theri_eat_blocks: Vec<(usize, [i32; 3], Vec3)> = Vec::new();
        if self.remote.is_none() && self.world.game_time % 100 == 0 {
            for (idx, m) in self.mobs.iter().enumerate() {
                if m.kind.id == "ec_ad:therimoss"
                    && m.alive()
                    && !m.removed
                    && !m.extra.sitting
                    && m.health < m.kind.max_health
                {
                    let bx = m.position.x.floor() as i32;
                    let by = m.position.y.floor() as i32;
                    let bz = m.position.z.floor() as i32;
                    'scan: for dx in -3..=3 {
                        for dy in -1..=2 {
                            for dz in -3..=3 {
                                let name = &*self
                                    .res
                                    .facts()
                                    .get(self.world.block(bx + dx, by + dy, bz + dz))
                                    .name;
                                if matches!(
                                    name,
                                    "minecraft:melon"
                                        | "minecraft:pumpkin"
                                        | "minecraft:cake"
                                        | "minecraft:bamboo_block"
                                        | "minecraft:flowering_azalea_leaves"
                                        | "minecraft:brown_mushroom_block"
                                        | "minecraft:red_mushroom_block"
                                        | "minecraft:mushroom_stem"
                                ) {
                                    theri_eat_blocks.push((
                                        idx,
                                        [bx + dx, by + dy, bz + dz],
                                        m.position,
                                    ));
                                    break 'scan;
                                }
                            }
                        }
                    }
                }
            }
        }
        if !theri_eat_blocks.is_empty()
            && let Some(air) = self.pack.assets.registry.default_state("minecraft:air")
        {
            for (idx, bpos, mpos) in theri_eat_blocks {
                self.with_level(|b, level, ticks| {
                    b.set_block(
                        level,
                        ticks,
                        BlockPos::new(bpos[0], bpos[1], bpos[2]),
                        air,
                        276,
                    );
                });
                if let Some(m) = self.mobs.get_mut(idx) {
                    m.health = (m.health + 4.0).min(m.kind.max_health);
                }
                self.emit_sound(
                    "ec_ad:mob.therimoss.eat",
                    [mpos.x, mpos.y + 1.2, mpos.z],
                    0.9,
                    1.0,
                );
                self.spawn_mob_particles(
                    ParticleType::HappyVillager,
                    [
                        bpos[0] as f64 + 0.5,
                        bpos[1] as f64 + 0.5,
                        bpos[2] as f64 + 0.5,
                    ],
                    0.5,
                    4,
                );
                for i in 0..6 {
                    let u0 = f32::from((i % 4) as u8) * 0.25;
                    let a = f64::from(i) * 1.047;
                    self.particles.spawn_astemir_particle(
                        "ec_ad:emitter/leaves",
                        [
                            bpos[0] as f64 + 0.5,
                            bpos[1] as f64 + 0.6,
                            bpos[2] as f64 + 0.5,
                        ],
                        [a.cos() * 0.08, 0.12, a.sin() * 0.08],
                        0.15,
                        32,
                        0.35,
                        None,
                        Some([u0, 0.0, u0 + 0.25, 1.0]),
                        [1.0; 4],
                    );
                }
            }
        }

        for (attacker_id, tid, from, proj_kind) in theri_throws {
            let claw_tier = self
                .mobs
                .iter()
                .find(|m| m.id == attacker_id)
                .map_or(0, |m| m.extra.ints[2]);
            let Some(target_pos) = self
                .mobs
                .iter()
                .find(|m| m.id == tid && m.alive() && !m.removed)
                .map(|m| m.position)
            else {
                continue;
            };
            let start = Vec3::new(from.x, from.y + 2.0, from.z);
            let dx = target_pos.x - start.x;
            let dy = (target_pos.y + 0.8) - start.y;
            let dz = target_pos.z - start.z;
            let horiz = (dx * dx + dz * dz).sqrt();
            let thrown = match proj_kind {
                1 => horizon_client::projectiles::sculkraptor_spit_projectile(),
                2 => horizon_client::projectiles::chorusoatl_spit_projectile(),
                _ => horizon_client::projectiles::therimoss_projectile(claw_tier),
            };
            let mut proj = horizon_client::projectiles::Projectile::new(
                horizon_client::projectiles::ProjectileKind::Thrown(thrown),
                start,
                Some(Who::Mob(attacker_id)),
            );
            proj.item = Some(ItemStack::new(thrown.item, 1));
            let mut rng =
                horizon_core::random::EntityRandom::own(horizon_core::random::LegacyRandom::new(
                    self.world.game_time ^ i64::from(attacker_id),
                ));
            proj.shoot(&mut rng, [dx, dy + horiz * 0.2, dz], 1.5, 1.0);
            self.add_projectile(proj);
            if proj_kind == 0 {
                self.particles.spawn_astemir_particle(
                    "ec_ad:emitter/claw",
                    [from.x, from.y + 1.8, from.z],
                    [0.0, 0.02, 0.0],
                    1.5,
                    4,
                    0.0,
                    Some(horizon_client_render::particles::Flipbook {
                        cols: 8,
                        rows: 2,
                        step_x: true,
                        frames: 8,
                    }),
                    None,
                    [1.0; 4],
                );
            }
        }
        for (attacker_id, tid, from) in obsidi_charges {
            let hit = self.mob_hits_mob(
                tid,
                14.0,
                Damage {
                    kind: DamageKind::MobAttack,
                    attacker: Some(Who::Mob(attacker_id)),
                    from: Some([from.x, from.y, from.z]),
                    attacker_species: None,
                },
            );
            if hit && let Some(t) = self.mobs.iter_mut().find(|m| m.id == tid) {
                let dx = t.position.x - from.x;
                let dz = t.position.z - from.z;
                let d = (dx * dx + dz * dz).sqrt().max(1e-4);
                t.velocity.x += (dx / d) * 1.2;
                t.velocity.y += 0.4;
                t.velocity.z += (dz / d) * 1.2;
            }
        }
        for (kind, pos) in bred_babies {
            // GoalLayEgg: lay the corresponding placeable dino egg block on the ground when open;
            // fall back to spawning the baby directly if obstructed or for eggless species.
            let egg_block_id = match kind {
                "ec_ad:therimoss" => Some("ec_ad:therimoss_egg"),
                "ec_ad:lushsaur" => Some("ec_ad:lushsaur_egg"),
                "ec_ad:obsidiceratops" => Some("ec_ad:obsidiceratops_egg"),
                "ec_ad:sculkraptor" => Some("ec_ad:sculkraptor_egg"),
                "ec_ad:chorusoatl" => Some("ec_ad:chorusoatl_egg"),
                _ => None,
            };
            let bx = pos.x.floor() as i32;
            let by = pos.y.floor() as i32;
            let bz = pos.z.floor() as i32;
            let spot_open = self.res.facts().is_air(self.world.block(bx, by, bz));
            if let Some(egg_id) = egg_block_id
                && spot_open
                && let Some(egg_state) = self.pack.assets.registry.default_state(egg_id)
            {
                self.with_level(|b, level, ticks| {
                    b.set_block(level, ticks, BlockPos::new(bx, by, bz), egg_state, 276);
                });
                self.emit_sound(
                    "ec_ad:mob.dino.egg.lay",
                    [pos.x, pos.y + 0.5, pos.z],
                    1.0,
                    1.0,
                );
            } else {
                let _ = self.spawn_alexs_mob_at(kind, pos, true);
            }
            self.spawn_mob_particles(ParticleType::Heart, [pos.x, pos.y + 0.8, pos.z], 0.5, 6);
        }
        for id in dead_ids {
            self.archies_dinosaurs.anim.remove(&id);
            self.archies_dinosaurs.roar_cooldown.remove(&id);
            self.archies_dinosaurs.theri_throw_cooldown.remove(&id);
            self.archies_dinosaurs.obsidi_charge_cooldown.remove(&id);
            self.archies_dinosaurs.sculkraptor_spit_cooldown.remove(&id);
            self.archies_dinosaurs.sculksaur_burst_cooldown.remove(&id);
            self.archies_dinosaurs.chorus_spit_cooldown.remove(&id);
            citadel::remove_anim_progress(id);
        }
        for (kind, at, spread, count) in particles {
            self.spawn_mob_particles(kind, at, spread, count);
        }
        for (sound, at, vol, pitch) in sounds {
            self.emit_sound(sound, at, vol, pitch);
        }
        for (stack, at) in drops {
            self.spawn_item(stack, at, [0.0, 0.15, 0.0], 10);
        }
        Ok(())
    }

    /// Client-side animation progress & armor bonus tick on remote servers.
    pub(crate) fn tick_archies_dinosaurs_client(&mut self, running: bool) {
        if !running {
            return;
        }
        self.tick_archies_gear_effects();
        for m in &self.mobs {
            if !matches!(
                m.kind.id.as_str(),
                "ec_ad:lushsaur"
                    | "ec_ad:therimoss"
                    | "ec_ad:obsidiceratops"
                    | "ec_ad:sculkraptor"
                    | "ec_ad:sculksaur"
                    | "ec_ad:coralosaur"
                    | "ec_ad:chorusoatl"
            ) || !m.alive()
                || m.removed
            {
                continue;
            }
            let st = self.archies_dinosaurs.anim.entry(m.id).or_default();
            st.begin_tick();
            st.sit = if m.extra.sitting {
                (st.sit + 1.0).min(10.0)
            } else {
                (st.sit - 1.0).max(0.0)
            };
            citadel::set_anim_progress(m.id, *st);
        }
    }

    /// Deterministically scatters small `ec_ad:amber_ore` veins in newly generated Overworld chunks.
    pub(in crate::game) fn generate_amber_ore_in_chunk(&mut self, key: (i32, i32)) {
        if self.dim != Dim::Overworld {
            return;
        }
        let Some(ore_state) = self.pack.assets.registry.default_state("ec_ad:amber_ore") else {
            return;
        };
        let (cx, cz) = key;
        let mut h = (cx as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ (cz as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9)
            ^ (self.level.seed as u64);
        let mut next_u32 = || -> u32 {
            h ^= h >> 30;
            h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
            h ^= h >> 27;
            h = h.wrapping_mul(0x94D0_49BB_1331_11EB);
            h ^= h >> 31;
            (h >> 32) as u32
        };

        let veins = 3 + (next_u32() % 4) as usize;
        let mut placements: Vec<[i32; 3]> = Vec::new();
        for _ in 0..veins {
            let bx = cx * 16 + (next_u32() % 14) as i32 + 1;
            let by = -24 + (next_u32() % 72) as i32;
            let bz = cz * 16 + (next_u32() % 14) as i32 + 1;
            let size = 3 + (next_u32() % 4) as usize;
            for step in 0..size {
                let ox = ((step as u32).wrapping_add(next_u32()) % 3) as i32 - 1;
                let oy = ((next_u32()) % 2) as i32;
                let oz = ((next_u32()) % 3) as i32 - 1;
                let (px, py, pz) = (bx + ox, by + oy, bz + oz);
                let name = &*self.res.facts().get(self.world.block(px, py, pz)).name;
                if matches!(name, "minecraft:stone" | "minecraft:deepslate") {
                    placements.push([px, py, pz]);
                }
            }
        }
        if placements.is_empty() {
            return;
        }
        self.with_level(|b, level, ticks| {
            for [px, py, pz] in placements {
                b.set_block(level, ticks, BlockPos::new(px, py, pz), ore_state, 276);
            }
        });
    }
}
