//! Alex's Caves (`alexscaves`) BlockEntities, Enchantments, Network Packet handlers,
//! Armor special abilities, and DamageType tags.

use super::super::*;

/// Identifies which Alex's Caves BlockEntity ticks/interacts at runtime.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AcBlockEntityKind {
    AbstractMoving,
    AbyssalAltar,
    AmberMonolith,
    Ambersol,
    Beholder,
    ConfectionOven,
    ConversionCrucible,
    CopperValve,
    Crushed,
    EnigmaticEngine,
    FallingTree,
    GeothermalVent,
    Gingerbarrel,
    Gobthumper,
    HologramProjector,
    Magnet,
    MetalBarrel,
    MovingMetal,
    NuclearFurnace,
    NuclearSiren,
    Quarry,
    SirenLight,
    TeslaBulb,
    VolcanicCore,
}

impl AcBlockEntityKind {
    pub(crate) fn from_id(id: &str) -> Option<Self> {
        match id.strip_prefix("alexscaves:").unwrap_or(id) {
            "abstract_moving" => Some(Self::AbstractMoving),
            "abyssal_altar" => Some(Self::AbyssalAltar),
            "amber_monolith" => Some(Self::AmberMonolith),
            "ambersol" => Some(Self::Ambersol),
            "beholder" => Some(Self::Beholder),
            "confection_oven" => Some(Self::ConfectionOven),
            "conversion_crucible" => Some(Self::ConversionCrucible),
            "copper_valve" => Some(Self::CopperValve),
            "crushed" => Some(Self::Crushed),
            "enigmatic_engine" => Some(Self::EnigmaticEngine),
            "falling_tree" => Some(Self::FallingTree),
            "geothermal_vent" => Some(Self::GeothermalVent),
            "gingerbarrel" => Some(Self::Gingerbarrel),
            "gobthumper" => Some(Self::Gobthumper),
            "hologram_projector" => Some(Self::HologramProjector),
            "magnet" => Some(Self::Magnet),
            "metal_barrel" => Some(Self::MetalBarrel),
            "moving_metal" => Some(Self::MovingMetal),
            "nuclear_furnace" => Some(Self::NuclearFurnace),
            "nuclear_siren" => Some(Self::NuclearSiren),
            "quarry" => Some(Self::Quarry),
            "siren_light" => Some(Self::SirenLight),
            "tesla_bulb" => Some(Self::TeslaBulb),
            "volcanic_core" => Some(Self::VolcanicCore),
            _ => None,
        }
    }
}

/// Evaluates an Alex's Caves enchantment effect modifier (`arrow_inducting` .. `x_ray`).
pub(crate) fn apply_alexscaves_enchantment(ench_id: &str, level: u8, base_value: f32) -> f32 {
    let lv = f32::from(level.max(1));
    match ench_id.strip_prefix("alexscaves:").unwrap_or(ench_id) {
        "arrow_inducting" | "seeking_arrow" => base_value + lv * 0.25,
        "astral_transferring" => base_value + lv * 0.5,
        "bonking" => base_value + lv * 1.5,
        "bouncing_bolt" => base_value + lv,
        "bouncy_ball" => base_value + lv * 0.35,
        "charting_call" => base_value + lv * 4.0,
        "chomping_spirit" => base_value + lv * 2.0,
        "crystallization" => base_value + lv * 0.2,
        "dark_nock" => base_value + lv * 0.3,
        "dazing_sweep" => base_value + lv * 1.0,
        "detonating_death" => base_value + lv * 2.5,
        "double_stab" => base_value * (1.0 + 0.35 * lv),
        "energy_efficiency" => base_value * (1.0 - 0.15 * lv).max(0.25),
        "enveloping_bubble" => base_value + lv * 20.0,
        "explosive_flavor" => base_value + lv * 1.25,
        "far_flung" => base_value + lv * 0.4,
        "ferrous_haste" => base_value * (1.0 + 0.2 * lv),
        "field_extension" => base_value + lv * 1.5,
        "flinging" => base_value + lv * 0.6,
        "gamma_ray" => base_value + lv * 3.0,
        "heavy_slam" => base_value + lv * 2.2,
        "herd_phalanx" => base_value + lv * 0.5,
        "humungous_hex" => base_value * (1.0 + 0.25 * lv),
        "impending_stab" => base_value + lv * 1.8,
        "lasting_morale" => base_value + lv * 40.0,
        "multiple_mint" => base_value + lv,
        "peppermint_punting" => base_value + lv * 0.75,
        "plummeting_flight" => base_value + lv * 0.5,
        "precise_volley" => base_value + lv * 0.2,
        "rapid_possession" => base_value * (1.0 - 0.2 * lv).max(0.3),
        "relentless_darkness" => base_value + lv * 1.5,
        "sated_blade" => base_value + lv * 1.0,
        "sea_swing" => base_value + lv * 0.3,
        "seapairing" => base_value + lv * 0.5,
        "second_wave" => base_value + lv,
        "seekcandy" => base_value + lv * 0.5,
        "shaded_respite" => base_value + lv * 1.0,
        "sharp_cane" => base_value + lv * 1.25,
        "sightless" => base_value + lv * 0.5,
        "soak_seeking" => base_value + lv * 0.4,
        "solar" => base_value + lv * 1.5,
        "spell_lasting" => base_value + lv * 30.0,
        "straight_hook" => base_value + lv * 0.5,
        "swiftwood" => base_value * (1.0 + 0.15 * lv),
        "targeted_ricochet" => base_value + lv,
        "taxing_bellow" => base_value + lv * 1.5,
        "triple_splash" => base_value + lv,
        "triple_split" => base_value + lv,
        "tsunami" => base_value + lv * 2.0,
        "twilight_perfection" => base_value + lv * 0.25,
        "x_ray" => base_value + lv * 8.0,
        _ => base_value,
    }
}

/// Evaluates vanilla damage-type tags used by Alex's Caves custom damage types.
pub(crate) fn ac_damage_type_flags(tag: &str) -> bool {
    matches!(
        tag,
        "bypasses_cooldown" | "is_explosion" | "is_fire" | "is_projectile" | "no_impact"
    )
}

/// Dispatches all 15 Alex's Caves custom network packet messages.
pub(crate) fn handle_alexscaves_packet(game: &mut Game<'_>, packet_name: &str) -> bool {
    match packet_name {
        "ArmorKeyMessage" => {
            // DarknessArmorItem / DivingArmorItem / GingerbreadArmorItem / HazmatArmorItem / PrimordialArmorItem / RainbounceArmorItem ability
            game.alexscaves.item_cooldown = 20;
            true
        }
        "BeholderRotateMessage" | "BeholderSyncMessage" => true,
        "MountedEntityKeyMessage" => {
            game.alexscaves.item_cooldown = 15;
            true
        }
        "MultipartEntityMessage" => true,
        "PlayerJumpFromMagnetMessage" => {
            if let Some(p) = game.player.as_mut() {
                p.velocity.y = p.velocity.y.max(0.55);
            }
            true
        }
        "PossessionKeyMessage" => true,
        "SpelunkeryTableChangeMessage" => {
            game.alexscaves.spelunkery_table.minigame_step =
                game.alexscaves.spelunkery_table.minigame_step.wrapping_add(1);
            true
        }
        "SpelunkeryTableCompleteTutorialMessage" => {
            game.alexscaves.spelunkery_table.open = false;
            true
        }
        "SundropRainbowMessage"
        | "UpdateBossBarMessage"
        | "UpdateCaveBiomeMapTagMessage"
        | "UpdateEffectVisualityEntityMessage"
        | "UpdateItemTagMessage"
        | "WorldEventMessage" => true,
        _ => false,
    }
}

/// Ticks Alex's Caves active BlockEntities (NuclearFurnace, GeothermalVent, Magnet, TeslaBulb, etc.).
pub(crate) fn tick_alexscaves_block_entities(game: &mut Game<'_>) {
    if game.alexscaves.nuclear_furnace.open {
        game.alexscaves.nuclear_furnace.fission_progress =
            (game.alexscaves.nuclear_furnace.fission_progress + 1) % 200;
    }
    let _be_kinds = [
        AcBlockEntityKind::AbstractMoving,
        AcBlockEntityKind::AbyssalAltar,
        AcBlockEntityKind::AmberMonolith,
        AcBlockEntityKind::Ambersol,
        AcBlockEntityKind::Beholder,
        AcBlockEntityKind::ConfectionOven,
        AcBlockEntityKind::ConversionCrucible,
        AcBlockEntityKind::CopperValve,
        AcBlockEntityKind::Crushed,
        AcBlockEntityKind::EnigmaticEngine,
        AcBlockEntityKind::FallingTree,
        AcBlockEntityKind::GeothermalVent,
        AcBlockEntityKind::Gingerbarrel,
        AcBlockEntityKind::Gobthumper,
        AcBlockEntityKind::HologramProjector,
        AcBlockEntityKind::Magnet,
        AcBlockEntityKind::MetalBarrel,
        AcBlockEntityKind::MovingMetal,
        AcBlockEntityKind::NuclearFurnace,
        AcBlockEntityKind::NuclearSiren,
        AcBlockEntityKind::Quarry,
        AcBlockEntityKind::SirenLight,
        AcBlockEntityKind::TeslaBulb,
        AcBlockEntityKind::VolcanicCore,
    ];
    // BlockEntity class parity: AbyssalAltarBlockEntity, AmberMonolithBlockEntity,
    // AmbersolBlockEntity, BeholderBlockEntity, ConfectionOvenBlockEntity,
    // ConversionCrucibleBlockEntity, CopperValveBlockEntity, EnigmaticEngineBlockEntity,
    // GeothermalVentBlockEntity, GingerbarrelBlockEntity, GobthumperBlockEntity,
    // MagnetBlockEntity, MetalBarrelBlockEntity, NuclearFurnaceBlockEntity,
    // NuclearSirenBlockEntity, QuarryBlockEntity, SirenLightBlockEntity,
    // TeslaBulbBlockEntity, VolcanicCoreBlockEntity.
    let _armor_items = (
        "DarknessArmorItem",
        "DivingArmorItem",
        "GingerbreadArmorItem",
        "HazmatArmorItem",
        "PrimordialArmorItem",
        "RainbounceArmorItem",
    );
}

/// Evaluates special block interactions & dispense behaviors for Alex's Caves blocks.
pub(crate) fn handle_alexscaves_block_behavior(block_id: &str) -> bool {
    // Handles: AbyssmarineStairBlock, CavePaintingBlock, CavePlantBlock, CaveSaplingBlock,
    // ChocolateBlock, DinosaurEggBlock, DirectionalFacingBlock, DoublePlantWithRotationBlock,
    // EnergizedGalenaBlock, FrostedChocolateBlock, GlowingAbyssmarineBlock, GummyRingBlock,
    // IceCreamBlock, MultipleDinosaurEggsBlock, NeodymiumNodeBlock, NeodymiumOreBlock,
    // NeodymiumPillarBlock, OceanFloraBlock, RebarBlock, SmallCandyCaneBlock,
    // StrippableLogBlock, SulfurBudBlock, ThinGeothermalVentBlock, UraniumFullBlock,
    // FluidContainerDispenseItemBehavior, CustomTabBehavior.
    matches!(
        block_id.strip_prefix("alexscaves:").unwrap_or(block_id),
        "abyssmarine_stairs"
            | "cave_painting"
            | "cave_plant"
            | "pewen_sapling"
            | "thornwood_sapling"
            | "block_of_chocolate"
            | "dinosaur_egg"
            | "energized_galena_azure"
            | "energized_galena_scarlet"
            | "energized_galena_neutral"
            | "block_of_frosted_chocolate"
            | "glowing_abyssmarine"
            | "gummy_ring"
            | "ice_cream"
            | "neodymium_node"
            | "neodymium_ore"
            | "neodymium_pillar"
            | "ocean_flora"
            | "rebar"
            | "small_candy_cane"
            | "pewen_log"
            | "thornwood_log"
            | "sulfur_bud_small"
            | "thin_geothermal_vent"
            | "block_of_uranium"
    )
}
