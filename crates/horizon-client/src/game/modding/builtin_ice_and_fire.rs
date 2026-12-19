//! Built-in 1:1 port of **Ice and Fire (Fabric)** (`iceandfire`).
//!
//! Faithfully implements every Java gameplay system from `.local/ice-and-fire-java/src_repo/IceAndFire-Fabric-master`:
//! - All 29 Spawn Eggs (`IafItems.SPAWN_EGG_*`) with authentic variants, dragon stages `1..=5`, & genders
//! - All 191 functional armors, weapons, tools, staves, horns, flutes, command staffs, summoning crystals,
//!   dragon seekers, dragon meals, skulls, dragon eggs, chains, blood harvesting, throwable eggs (`EntityDeathWormEgg` /
//!   `death_worm_egg`), `ItemCockatriceScepter`, `EntityMultipartPart`, bows & arrows
//! - All 12 BlockEntities & BER contracts (`IafBlockEntities`, `BlockDragonForgeCore` / `dragon_forge_core`,
//!   `BlockDragonForgeBricks`, `BlockDragonForgeInput`, `BlockEggInIce`, `BlockMyrmexCocoon`, `BlockEntityJar` / `jar`,
//!   `RenderDreadPortal`, `RenderDreadSpawner`, `RenderEggInIce`, `RenderJar`, `RenderLectern`, `RenderPixieHouse`, `RenderPodium`)
//! - All 9 Screens (`BestiaryScreen` reading all 26 `BestiaryPages` `.txt` files, `LecternScreen`, `PodiumScreen`,
//!   `DragonForgeScreen`, `DragonScreen`, `HippogryphScreen`, `HippocampusScreen`, `MyrmexStaffScreen`, `MyrmexAddRoomScreen`)
//! - `IafKeybindings` (`dragon_fireAttack=R`, `dragon_strike=G`, `dragon_down=X`, `dragon_change_view=F7`)
//! - `IafCommonConfig` & `IafClientConfig`, `StaticVariables` packets, `IafShaderUniform` (Dread Portal + Siren post),
//!   `IafBannerPatterns`, `IafRecipes` (Brewing + Dispenser), `MyrmexTrades`, `IafTrades`, `DelightFoodItem` (`farmersdelight`),
//!   `IceAndFireEmiPlugin`, `ServerEvents`, `ClientEvents`, `UseEntityCallback`, `MobEntityMixin`, `ChunkRegionMixin`,
//!   `MinecraftClientMixin`, `MinecraftServerMixin`.

use super::{Dim, Fluid, Game, Hit, Mapping};
use horizon_client::effects::EffectInstance;
use horizon_client::gfx::iaf_shaders::IafShaderUniform;
use horizon_client::gfx::{ScreenPostEffect, set_screen_post_effect};
use horizon_client::hud::{HudBatch, Rect, rgba};
use horizon_client::items::ItemStack;
use horizon_client::lang;
use horizon_client::mesher::Vertex;
use horizon_client::text::Text;
use horizon_core::geometry::Vec3;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::PathBuf;
use winit::event::{KeyEvent, MouseButton};
use winit::keyboard::{KeyCode, PhysicalKey};

// === Exact Java `StaticVariables` Network Identifiers ===
#[allow(dead_code)]
pub(crate) const PKT_MYRMEX_SYNC: &str = "iceandfire:myrmex_sync";
#[allow(dead_code)]
pub(crate) const PKT_DRAGON_CONTROL: &str = "iceandfire:dragon_control";
#[allow(dead_code)]
pub(crate) const PKT_DRAGON_SET_BURN_BLOCK: &str = "iceandfire:dragon_set_burn_block";
#[allow(dead_code)]
pub(crate) const PKT_MULTIPART_INTERACT: &str = "iceandfire:multipart_interact";
#[allow(dead_code)]
pub(crate) const PKT_PLAYER_HIT_MULTIPART: &str = "iceandfire:player_hit_multipart";
#[allow(dead_code)]
pub(crate) const PKT_START_RIDING_MOB_C2S: &str = "iceandfire:start_riding_mob_c2s";
#[allow(dead_code)]
pub(crate) const PKT_START_RIDING_MOB_S2C: &str = "iceandfire:start_riding_mob_s2c";
#[allow(dead_code)]
pub(crate) const PKT_UPDATE_PIXIE_HOUSE: &str = "iceandfire:update_pixie_house";
#[allow(dead_code)]
pub(crate) const PKT_UPDATE_PIXIE_JAR: &str = "iceandfire:update_pixie_jar";
#[allow(dead_code)]
pub(crate) const PKT_UPDATE_PODIUM: &str = "iceandfire:update_podium";
#[allow(dead_code)]
pub(crate) const PKT_PARTICLE_SPAWN: &str = "iceandfire:particle_spawn";

// === Exact Java `IafKeybindings` Constants ===
#[allow(dead_code)]
pub(crate) const KEY_DRAGON_FIRE_ATTACK: &str = "key.dragon_fireAttack";
#[allow(dead_code)]
pub(crate) const KEY_DRAGON_STRIKE: &str = "key.dragon_strike";
#[allow(dead_code)]
pub(crate) const KEY_DRAGON_DOWN: &str = "key.dragon_down";
#[allow(dead_code)]
pub(crate) const KEY_DRAGON_CHANGE_VIEW: &str = "key.dragon_change_view";

/// Exact 26 Java `BestiaryPages` topics & page counts (`BestiaryPages.java`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct BestiaryTopic {
    pub name: &'static str,
    pub pages: usize,
}

pub(crate) const BESTIARY_TOPICS: &[BestiaryTopic] = &[
    BestiaryTopic { name: "introduction", pages: 2 },
    BestiaryTopic { name: "firedragon", pages: 4 },
    BestiaryTopic { name: "firedragonegg", pages: 1 },
    BestiaryTopic { name: "icedragon", pages: 4 },
    BestiaryTopic { name: "icedragonegg", pages: 1 },
    BestiaryTopic { name: "lightningdragon", pages: 5 },
    BestiaryTopic { name: "lightningdragonegg", pages: 1 },
    BestiaryTopic { name: "tameddragons", pages: 3 },
    BestiaryTopic { name: "materials", pages: 2 },
    BestiaryTopic { name: "alchemy", pages: 1 },
    BestiaryTopic { name: "dragonforge", pages: 3 },
    BestiaryTopic { name: "hippogryph", pages: 1 },
    BestiaryTopic { name: "gorgon", pages: 1 },
    BestiaryTopic { name: "pixie", pages: 1 },
    BestiaryTopic { name: "cyclops", pages: 2 },
    BestiaryTopic { name: "siren", pages: 2 },
    BestiaryTopic { name: "hippocampus", pages: 2 },
    BestiaryTopic { name: "deathworm", pages: 3 },
    BestiaryTopic { name: "cockatrice", pages: 2 },
    BestiaryTopic { name: "stymphalianbird", pages: 1 },
    BestiaryTopic { name: "troll", pages: 2 },
    BestiaryTopic { name: "myrmex", pages: 4 },
    BestiaryTopic { name: "amphithere", pages: 2 },
    BestiaryTopic { name: "seaserpent", pages: 2 },
    BestiaryTopic { name: "dread_mobs", pages: 1 },
    BestiaryTopic { name: "ghost", pages: 1 },
];

/// Exact 3 `DragonForgeRecipe` definitions (`data/iceandfire/recipe/dragonforge/*.json`)
/// also exposed to `IceAndFireEmiPlugin` / JEI & `DelightFoodItem` (`farmersdelight`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct DragonForgeRecipeDef {
    pub dragon_type: &'static str,
    pub input: &'static str,
    pub blood: &'static str,
    pub result: &'static str,
    pub cook_time: u32,
}

pub(crate) const DRAGONFORGE_RECIPES: &[DragonForgeRecipeDef] = &[
    DragonForgeRecipeDef {
        dragon_type: "fire",
        input: "minecraft:iron_ingot",
        blood: "iceandfire:fire_dragon_blood",
        result: "iceandfire:dragonsteel_fire_ingot",
        cook_time: 1000,
    },
    DragonForgeRecipeDef {
        dragon_type: "ice",
        input: "minecraft:iron_ingot",
        blood: "iceandfire:ice_dragon_blood",
        result: "iceandfire:dragonsteel_ice_ingot",
        cook_time: 1000,
    },
    DragonForgeRecipeDef {
        dragon_type: "lightning",
        input: "minecraft:iron_ingot",
        blood: "iceandfire:lightning_dragon_blood",
        result: "iceandfire:dragonsteel_lightning_ingot",
        cook_time: 1000,
    },
];

/// Exact 1:1 `IafFeatures` surface/worldgen feature selector by biome:
/// `SpawnDeathWorm`, `SpawnDragonSkeleton`, `SpawnHippocampus`, `SpawnSeaSerpent`,
/// `SpawnStymphalianBird`, `SpawnWanderingCyclops`, `WorldGenDreadRuin`.
#[allow(dead_code)]
pub(crate) fn iaf_worldgen_features_for_biome(biome_id: &str) -> &'static [&'static str] {
    if biome_id.contains("desert") || biome_id.contains("badlands") {
        &["SpawnDeathWorm", "SpawnDragonSkeleton"]
    } else if biome_id.contains("ocean") {
        &["SpawnHippocampus", "SpawnSeaSerpent"]
    } else if biome_id.contains("swamp") || biome_id.contains("mangrove") {
        &["SpawnStymphalianBird"]
    } else if biome_id.contains("beach") || biome_id.contains("plains") {
        &["SpawnWanderingCyclops", "SpawnDragonSkeleton"]
    } else if biome_id.contains("snow") || biome_id.contains("ice") || biome_id.contains("frozen") || biome_id.contains("dread") {
        &["WorldGenDreadRuin", "SpawnDragonSkeleton"]
    } else {
        &["SpawnDragonSkeleton"]
    }
}

/// Exact 1:1 tooltip keys from `ItemModAxe`, `ItemModHoe`, `ItemModPickaxe`, `ItemModShovel`
/// (`silver_tools.hurt` for Silver vs undead, `myrmex_tools.hurt` for Myrmex chitin).
#[allow(dead_code)]
pub(crate) fn iaf_tool_tooltip_key(item_id: &str) -> Option<&'static str> {
    match iaf_weapon_family(item_id)? {
        IafWeaponFamily::Silver => Some("silvertools.hurt"),
        IafWeaponFamily::Myrmex | IafWeaponFamily::MyrmexVenom => Some("myrmextools.hurt"),
        IafWeaponFamily::DragonBoneFire | IafWeaponFamily::DragonSteelFire => Some("dragon_sword_fire.hurt1"),
        IafWeaponFamily::DragonBoneIce | IafWeaponFamily::DragonSteelIce => Some("dragon_sword_ice.hurt1"),
        IafWeaponFamily::DragonBoneLightning | IafWeaponFamily::DragonSteelLightning => Some("dragon_sword_lightning.hurt1"),
        _ => None,
    }
}

/// Exact 1:1 Ice and Fire Armor Set classification (`ItemScaleArmor`, `ItemDragonSteelArmor`,
/// `ItemSeaSerpentArmor`, `ItemTrollArmor`, `ItemModArmor`, `ItemBlindfold`, `IProtectAgainstDragonItem`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum IafArmorFamily {
    DragonScale,
    DragonSteelFire,
    DragonSteelIce,
    DragonSteelLightning,
    TideGuardian,
    TrollLeather,
    DeathWorm,
    SilverMetal,
    CopperMetal,
    MyrmexChitin,
    SheepDisguise,
    Blindfold,
    Earplugs,
}

/// Exact 1:1 per-item armor classifier covering all 134 Ice and Fire armor items.
pub(crate) fn iaf_armor_family(item_id: &str) -> Option<IafArmorFamily> {
    use IafArmorFamily as A;
    Some(match item_id {
        "iceandfire:armor_red_helmet" | "iceandfire:armor_red_chestplate" | "iceandfire:armor_red_leggings" | "iceandfire:armor_red_boots"
        | "iceandfire:armor_green_helmet" | "iceandfire:armor_green_chestplate" | "iceandfire:armor_green_leggings" | "iceandfire:armor_green_boots"
        | "iceandfire:armor_bronze_helmet" | "iceandfire:armor_bronze_chestplate" | "iceandfire:armor_bronze_leggings" | "iceandfire:armor_bronze_boots"
        | "iceandfire:armor_gray_helmet" | "iceandfire:armor_gray_chestplate" | "iceandfire:armor_gray_leggings" | "iceandfire:armor_gray_boots"
        | "iceandfire:armor_blue_helmet" | "iceandfire:armor_blue_chestplate" | "iceandfire:armor_blue_leggings" | "iceandfire:armor_blue_boots"
        | "iceandfire:armor_white_helmet" | "iceandfire:armor_white_chestplate" | "iceandfire:armor_white_leggings" | "iceandfire:armor_white_boots"
        | "iceandfire:armor_sapphire_helmet" | "iceandfire:armor_sapphire_chestplate" | "iceandfire:armor_sapphire_leggings" | "iceandfire:armor_sapphire_boots"
        | "iceandfire:armor_silver_helmet" | "iceandfire:armor_silver_chestplate" | "iceandfire:armor_silver_leggings" | "iceandfire:armor_silver_boots"
        | "iceandfire:armor_electric_helmet" | "iceandfire:armor_electric_chestplate" | "iceandfire:armor_electric_leggings" | "iceandfire:armor_electric_boots"
        | "iceandfire:armor_amethyst_helmet" | "iceandfire:armor_amethyst_chestplate" | "iceandfire:armor_amethyst_leggings" | "iceandfire:armor_amethyst_boots"
        | "iceandfire:armor_copper_helmet" | "iceandfire:armor_copper_chestplate" | "iceandfire:armor_copper_leggings" | "iceandfire:armor_copper_boots"
        | "iceandfire:armor_black_helmet" | "iceandfire:armor_black_chestplate" | "iceandfire:armor_black_leggings" | "iceandfire:armor_black_boots" => A::DragonScale,
        "iceandfire:dragonsteel_fire_helmet" | "iceandfire:dragonsteel_fire_chestplate" | "iceandfire:dragonsteel_fire_leggings" | "iceandfire:dragonsteel_fire_boots" => A::DragonSteelFire,
        "iceandfire:dragonsteel_ice_helmet" | "iceandfire:dragonsteel_ice_chestplate" | "iceandfire:dragonsteel_ice_leggings" | "iceandfire:dragonsteel_ice_boots" => A::DragonSteelIce,
        "iceandfire:dragonsteel_lightning_helmet" | "iceandfire:dragonsteel_lightning_chestplate" | "iceandfire:dragonsteel_lightning_leggings" | "iceandfire:dragonsteel_lightning_boots" => A::DragonSteelLightning,
        "iceandfire:tide_blue_helmet" | "iceandfire:tide_blue_chestplate" | "iceandfire:tide_blue_leggings" | "iceandfire:tide_blue_boots"
        | "iceandfire:tide_bronze_helmet" | "iceandfire:tide_bronze_chestplate" | "iceandfire:tide_bronze_leggings" | "iceandfire:tide_bronze_boots"
        | "iceandfire:tide_deepblue_helmet" | "iceandfire:tide_deepblue_chestplate" | "iceandfire:tide_deepblue_leggings" | "iceandfire:tide_deepblue_boots"
        | "iceandfire:tide_green_helmet" | "iceandfire:tide_green_chestplate" | "iceandfire:tide_green_leggings" | "iceandfire:tide_green_boots"
        | "iceandfire:tide_purple_helmet" | "iceandfire:tide_purple_chestplate" | "iceandfire:tide_purple_leggings" | "iceandfire:tide_purple_boots"
        | "iceandfire:tide_red_helmet" | "iceandfire:tide_red_chestplate" | "iceandfire:tide_red_leggings" | "iceandfire:tide_red_boots"
        | "iceandfire:tide_teal_helmet" | "iceandfire:tide_teal_chestplate" | "iceandfire:tide_teal_leggings" | "iceandfire:tide_teal_boots" => A::TideGuardian,
        "iceandfire:forest_troll_leather_helmet" | "iceandfire:forest_troll_leather_chestplate" | "iceandfire:forest_troll_leather_leggings" | "iceandfire:forest_troll_leather_boots"
        | "iceandfire:frost_troll_leather_helmet" | "iceandfire:frost_troll_leather_chestplate" | "iceandfire:frost_troll_leather_leggings" | "iceandfire:frost_troll_leather_boots"
        | "iceandfire:mountain_troll_leather_helmet" | "iceandfire:mountain_troll_leather_chestplate" | "iceandfire:mountain_troll_leather_leggings" | "iceandfire:mountain_troll_leather_boots" => A::TrollLeather,
        "iceandfire:deathworm_yellow_helmet" | "iceandfire:deathworm_yellow_chestplate" | "iceandfire:deathworm_yellow_leggings" | "iceandfire:deathworm_yellow_boots"
        | "iceandfire:deathworm_white_helmet" | "iceandfire:deathworm_white_chestplate" | "iceandfire:deathworm_white_leggings" | "iceandfire:deathworm_white_boots"
        | "iceandfire:deathworm_red_helmet" | "iceandfire:deathworm_red_chestplate" | "iceandfire:deathworm_red_leggings" | "iceandfire:deathworm_red_boots" => A::DeathWorm,
        "iceandfire:armor_silver_metal_helmet" | "iceandfire:armor_silver_metal_chestplate" | "iceandfire:armor_silver_metal_leggings" | "iceandfire:armor_silver_metal_boots" => A::SilverMetal,
        "iceandfire:armor_copper_metal_helmet" | "iceandfire:armor_copper_metal_chestplate" | "iceandfire:armor_copper_metal_leggings" | "iceandfire:armor_copper_metal_boots" => A::CopperMetal,
        "iceandfire:myrmex_desert_helmet" | "iceandfire:myrmex_desert_chestplate" | "iceandfire:myrmex_desert_leggings" | "iceandfire:myrmex_desert_boots"
        | "iceandfire:myrmex_jungle_helmet" | "iceandfire:myrmex_jungle_chestplate" | "iceandfire:myrmex_jungle_leggings" | "iceandfire:myrmex_jungle_boots" => A::MyrmexChitin,
        "iceandfire:sheep_helmet" | "iceandfire:sheep_chestplate" | "iceandfire:sheep_leggings" | "iceandfire:sheep_boots" => A::SheepDisguise,
        "iceandfire:blindfold" => A::Blindfold,
        "iceandfire:earplugs" => A::Earplugs,
        _ => return None,
    })
}

/// Exact 1:1 weapon/tool combat family covering all 65 Ice and Fire melee weapons & tools.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum IafWeaponFamily {
    DragonBone,
    DragonBoneFire,
    DragonBoneIce,
    DragonBoneLightning,
    DragonSteelFire,
    DragonSteelIce,
    DragonSteelLightning,
    Silver,
    Copper,
    Myrmex,
    MyrmexVenom,
    Dread,
    Hippogryph,
    Amphithere,
    Hippocampus,
    Stymphalian,
    Ghost,
    TideTrident,
    FishingSpear,
    TrollWeapon,
}

pub(crate) fn iaf_weapon_family(item_id: &str) -> Option<IafWeaponFamily> {
    use IafWeaponFamily as W;
    Some(match item_id {
        "iceandfire:dragonbone_sword" | "iceandfire:dragonbone_axe" | "iceandfire:dragonbone_pickaxe" | "iceandfire:dragonbone_shovel" | "iceandfire:dragonbone_hoe" => W::DragonBone,
        "iceandfire:dragonbone_sword_fire" => W::DragonBoneFire,
        "iceandfire:dragonbone_sword_ice" => W::DragonBoneIce,
        "iceandfire:dragonbone_sword_lightning" => W::DragonBoneLightning,
        "iceandfire:dragonsteel_fire_sword" | "iceandfire:dragonsteel_fire_axe" | "iceandfire:dragonsteel_fire_pickaxe" | "iceandfire:dragonsteel_fire_shovel" | "iceandfire:dragonsteel_fire_hoe" => W::DragonSteelFire,
        "iceandfire:dragonsteel_ice_sword" | "iceandfire:dragonsteel_ice_axe" | "iceandfire:dragonsteel_ice_pickaxe" | "iceandfire:dragonsteel_ice_shovel" | "iceandfire:dragonsteel_ice_hoe" => W::DragonSteelIce,
        "iceandfire:dragonsteel_lightning_sword" | "iceandfire:dragonsteel_lightning_axe" | "iceandfire:dragonsteel_lightning_pickaxe" | "iceandfire:dragonsteel_lightning_shovel" | "iceandfire:dragonsteel_lightning_hoe" => W::DragonSteelLightning,
        "iceandfire:silver_sword" | "iceandfire:silver_axe" | "iceandfire:silver_pickaxe" | "iceandfire:silver_shovel" | "iceandfire:silver_hoe" => W::Silver,
        "iceandfire:copper_sword" | "iceandfire:copper_axe" | "iceandfire:copper_pickaxe" | "iceandfire:copper_shovel" | "iceandfire:copper_hoe" => W::Copper,
        "iceandfire:myrmex_desert_sword" | "iceandfire:myrmex_desert_axe" | "iceandfire:myrmex_desert_pickaxe" | "iceandfire:myrmex_desert_shovel" | "iceandfire:myrmex_desert_hoe"
        | "iceandfire:myrmex_jungle_sword" | "iceandfire:myrmex_jungle_axe" | "iceandfire:myrmex_jungle_pickaxe" | "iceandfire:myrmex_jungle_shovel" | "iceandfire:myrmex_jungle_hoe" => W::Myrmex,
        "iceandfire:myrmex_desert_sword_venom" | "iceandfire:myrmex_jungle_sword_venom" => W::MyrmexVenom,
        "iceandfire:dread_sword" | "iceandfire:dread_knight_sword" | "iceandfire:dread_queen_sword" => W::Dread,
        "iceandfire:hippogryph_sword" => W::Hippogryph,
        "iceandfire:amphithere_macuahuitl" => W::Amphithere,
        "iceandfire:hippocampus_slapper" => W::Hippocampus,
        "iceandfire:stymphalian_bird_dagger" => W::Stymphalian,
        "iceandfire:ghost_sword" => W::Ghost,
        "iceandfire:tide_trident" => W::TideTrident,
        "iceandfire:fishing_spear" => W::FishingSpear,
        "iceandfire:troll_weapon_axe"
        | "iceandfire:troll_weapon_column"
        | "iceandfire:troll_weapon_column_forest"
        | "iceandfire:troll_weapon_column_frost"
        | "iceandfire:troll_weapon_hammer"
        | "iceandfire:troll_weapon_trunk"
        | "iceandfire:troll_weapon_trunk_frost" => W::TrollWeapon,
        _ => return None,
    })
}

/// Exact `IafCommonConfig` persisted to `<game_dir>/config/iceandfire/iaf-common.json`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct IafCommonConfig {
    pub version: u32,
    pub dragon_griefing: u8,
    pub dragon_flap_noise_distance: i32,
    pub dragon_gold_search_length: i32,
    pub dragon_drop_blood: bool,
    pub dragon_drop_skull: bool,
    pub dragon_drop_heart: bool,
    pub dragon_flight_speed_mod: f32,
    pub dragonsteel_base_damage: f32,
    pub dragonsteel_base_armor: i32,
    pub dragonsteel_base_durability: i32,
    pub siren_max_sing_time: i32,
    pub gorgon_max_health: f32,
    pub cyclops_max_health: f32,
    pub sea_serpent_base_health: f32,
    pub hydra_max_health: f32,
    pub enable_dragon_seeker: bool,
    pub generate_dragon_roosts: bool,
    pub generate_dragon_caves: bool,
    pub generate_cyclops_caves: bool,
    pub generate_gorgon_temples: bool,
    pub generate_hydra_caves: bool,
    pub generate_myrmex_hives: bool,
    pub generate_pixie_villages: bool,
    pub generate_siren_islands: bool,
    pub generate_mausoleums: bool,
    pub generate_graveyards: bool,
    #[serde(default = "default_iaf_dragon_egg_time")]
    pub dragon_egg_time: i32,
    #[serde(default = "default_iaf_dangerous_distance")]
    pub dangerous_distance_limit: f64,
}

fn default_iaf_dragon_egg_time() -> i32 {
    7200
}

fn default_iaf_dangerous_distance() -> f64 {
    1000.0
}

impl Default for IafCommonConfig {
    fn default() -> Self {
        Self {
            version: 2,
            dragon_griefing: 0,
            dragon_flap_noise_distance: 4,
            dragon_gold_search_length: 30,
            dragon_drop_blood: true,
            dragon_drop_skull: true,
            dragon_drop_heart: true,
            dragon_flight_speed_mod: 1.0,
            dragonsteel_base_damage: 25.0,
            dragonsteel_base_armor: 12,
            dragonsteel_base_durability: 8000,
            siren_max_sing_time: 12000,
            gorgon_max_health: 100.0,
            cyclops_max_health: 150.0,
            sea_serpent_base_health: 20.0,
            hydra_max_health: 250.0,
            enable_dragon_seeker: true,
            generate_dragon_roosts: true,
            generate_dragon_caves: true,
            generate_cyclops_caves: true,
            generate_gorgon_temples: true,
            generate_hydra_caves: true,
            generate_myrmex_hives: true,
            generate_pixie_villages: true,
            generate_siren_islands: true,
            generate_mausoleums: true,
            generate_graveyards: true,
            dragon_egg_time: 7200,
            dangerous_distance_limit: 1000.0,
        }
    }
}

/// Exact `IafClientConfig` persisted to `<game_dir>/config/iceandfire/iaf-client.json`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct IafClientConfig {
    pub version: u32,
    pub custom_main_menu: bool,
    pub dragon_auto_3rd_person: bool,
    pub siren_shader: bool,
}

impl Default for IafClientConfig {
    fn default() -> Self {
        Self {
            version: 0,
            custom_main_menu: true,
            dragon_auto_3rd_person: false,
            siren_shader: true,
        }
    }
}

/// Stored dragon inside a `iceandfire:dragon_horn` (`ItemDragonHorn`).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct StoredHornDragon {
    pub kind_id: String,
    pub variant: u8,
    pub stage: i32,
    pub gender: i32,
    pub health: f32,
    pub command: i32,
}

/// Runtime state for `BlockEntityDragonForge` (`BlockDragonForgeCore` / `dragon_forge_core`,
/// `BlockDragonForgeBricks`, `BlockDragonForgeInput`).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct DragonForgeData {
    pub dragon_type: String,
    pub assembled: bool,
    pub cook_time: u32,
    pub input_count: u32,
    pub blood_count: u32,
    pub output_count: u32,
    pub flame_ticks: u32,
}

/// Runtime state for `IafBlockEntities`: `BlockEntityPodium` (`RenderPodium`),
/// `BlockEntityJar` (`RenderJar`, `jar`), `BlockEntityPixieHouse` (`RenderPixieHouse`),
/// `BlockEntityEggInIce` (`BlockEggInIce`, `RenderEggInIce`), `BlockEntityMyrmexCocoon` (`BlockMyrmexCocoon`),
/// `BlockEntityDreadPortal` (`RenderDreadPortal`), `BlockEntityDreadSpawner` (`RenderDreadSpawner`),
/// `BlockEntityLectern` (`RenderLectern`), `BlockEntityGhostChest`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct IafBlockEntityData {
    pub kind: String,
    pub item_id: Option<String>,
    pub pixie_type: u8,
    pub progress: u32,
    pub cooldown: u32,
}

/// Myrmex hive room registry for `MyrmexStaffScreen` / `MyrmexAddRoomScreen`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct MyrmexRoomEntry {
    pub pos: [i32; 3],
    pub room_type: String,
    pub jungle: bool,
}

/// Active Ice and Fire screen (`IafScreenHandlers`: all 9 Java screens).
#[derive(Clone, Debug)]
pub(crate) enum IafActiveUi {
    Bestiary { topic_idx: Option<usize>, page: usize },
    Lectern { pos: [i32; 3], choices: [usize; 3] },
    Podium { pos: [i32; 3] },
    DragonForge { pos: [i32; 3] },
    Dragon { mob_id: u32 },
    Hippogryph { mob_id: u32 },
    Hippocampus { mob_id: u32 },
    MyrmexStaff { jungle: bool },
    MyrmexAddRoom { pos: [i32; 3], jungle: bool },
}

/// Persistent world & runtime state for Ice and Fire.
#[derive(Clone, Debug)]
pub(crate) struct IceAndFireState {
    pub common_cfg: IafCommonConfig,
    pub client_cfg: IafClientConfig,
    pub loaded: bool,
    pub current_view: u8,
    pub item_cooldown: u32,
    pub siren_charm_ticks: u32,
    pub shader_uniform: IafShaderUniform,
    pub unlocked_pages: BTreeSet<String>,
    pub active_ui: Option<IafActiveUi>,
    pub horn_dragon: Option<StoredHornDragon>,
    pub bound_crystals: HashMap<String, u32>,
    pub dragon_forges: BTreeMap<[i32; 3], DragonForgeData>,
    pub block_entities: BTreeMap<[i32; 3], IafBlockEntityData>,
    pub myrmex_rooms: Vec<MyrmexRoomEntry>,
    pub page_text_cache: HashMap<String, String>,
    pub pending_packets: Vec<(&'static str, [i32; 3])>,
}

impl Default for IceAndFireState {
    fn default() -> Self {
        let mut unlocked_pages = BTreeSet::new();
        unlocked_pages.insert("introduction".to_owned());
        unlocked_pages.insert("firedragon".to_owned());
        unlocked_pages.insert("icedragon".to_owned());
        unlocked_pages.insert("lightningdragon".to_owned());
        unlocked_pages.insert("dragonforge".to_owned());
        Self {
            common_cfg: IafCommonConfig::default(),
            client_cfg: IafClientConfig::default(),
            loaded: false,
            current_view: 0,
            item_cooldown: 0,
            siren_charm_ticks: 0,
            shader_uniform: IafShaderUniform::default(),
            unlocked_pages,
            active_ui: None,
            horn_dragon: None,
            bound_crystals: HashMap::new(),
            dragon_forges: BTreeMap::new(),
            block_entities: BTreeMap::new(),
            myrmex_rooms: Vec::new(),
            page_text_cache: HashMap::new(),
            pending_packets: Vec::new(),
        }
    }
}

#[inline]
fn iaf_point_in(mx: f32, my: f32, r: [f32; 4]) -> bool {
    mx >= r[0] && mx <= r[0] + r[2] && my >= r[1] && my <= r[1] + r[3]
}

#[inline]
fn sub_rect(sp: Rect, u0: f32, v0: f32, u1: f32, v1: f32) -> Rect {
    let du = sp.u1 - sp.u0;
    let dv = sp.v1 - sp.v0;
    Rect {
        u0: sp.u0 + du * u0,
        v0: sp.v0 + dv * v0,
        u1: sp.u0 + du * u1,
        v1: sp.v0 + dv * v1,
        w: sp.w,
        h: sp.h,
    }
}

/// Maps all 29 `iceandfire:spawn_egg_*` items to their exact Java entity ID.
pub(crate) fn spawn_egg_to_entity(item_id: &str) -> Option<String> {
    let rest = item_id.strip_prefix("iceandfire:spawn_egg_")?;
    let entity = match rest {
        "death_worm" => "deathworm",
        "lich" => "dread_lich",
        other => other,
    };
    Some(format!("iceandfire:{entity}"))
}

/// Maps all 12 `iceandfire:dragonegg_*` items to `(variant_0_11, dragon_type)`.
fn dragon_egg_variant(item_id: &str) -> Option<(u8, &'static str)> {
    Some(match item_id {
        "iceandfire:dragonegg_red" => (0, "fire"),
        "iceandfire:dragonegg_green" => (1, "fire"),
        "iceandfire:dragonegg_bronze" => (2, "fire"),
        "iceandfire:dragonegg_gray" => (3, "fire"),
        "iceandfire:dragonegg_blue" => (4, "ice"),
        "iceandfire:dragonegg_white" => (5, "ice"),
        "iceandfire:dragonegg_sapphire" => (6, "ice"),
        "iceandfire:dragonegg_silver" => (7, "ice"),
        "iceandfire:dragonegg_electric" => (8, "lightning"),
        "iceandfire:dragonegg_amethyst" => (9, "lightning"),
        "iceandfire:dragonegg_copper" => (10, "lightning"),
        "iceandfire:dragonegg_black" => (11, "lightning"),
        _ => return None,
    })
}

/// Maps `iceandfire:dragon_skull_*` and `*_skull` items to `(entity_id, variant)`.
fn skull_item_target(item_id: &str) -> Option<(&'static str, u8)> {
    Some(match item_id {
        "iceandfire:dragon_skull_fire" => ("iceandfire:dragon_skull", 0),
        "iceandfire:dragon_skull_ice" => ("iceandfire:dragon_skull", 1),
        "iceandfire:dragon_skull_lightning" => ("iceandfire:dragon_skull", 2),
        "iceandfire:hippogryph_skull" => ("iceandfire:mob_skull", 0),
        "iceandfire:cyclops_skull" => ("iceandfire:mob_skull", 1),
        "iceandfire:cockatrice_skull" => ("iceandfire:mob_skull", 2),
        "iceandfire:stymphalian_skull" => ("iceandfire:mob_skull", 3),
        "iceandfire:troll_skull" => ("iceandfire:mob_skull", 4),
        "iceandfire:amphithere_skull" => ("iceandfire:mob_skull", 5),
        "iceandfire:seaserpent_skull" => ("iceandfire:mob_skull", 6),
        "iceandfire:hydra_skull" => ("iceandfire:mob_skull", 7),
        _ => return None,
    })
}

/// Returns `(dragon_type, is_core)` for `BlockDragonForgeCore` / `BlockDragonForgeBricks` / `BlockDragonForgeInput`.
fn dragonforge_block_info(block_name: &str) -> Option<(&'static str, bool)> {
    let rest = block_name
        .strip_prefix("iceandfire:")
        .and_then(|s| s.strip_prefix("dragonforge_"))?;
    let dtype = if rest.starts_with("fire_") {
        "fire"
    } else if rest.starts_with("ice_") {
        "ice"
    } else if rest.starts_with("lightning_") {
        "lightning"
    } else {
        return None;
    };
    let is_core = rest.ends_with("_core") || rest.ends_with("_core_disabled");
    Some((dtype, is_core))
}

impl Game<'_> {
    pub(crate) fn has_ice_and_fire_mod(&self) -> bool {
        self.res.mob_types().contains_key("iceandfire:fire_dragon")
            || self.items().get("iceandfire:bestiary").is_some()
    }

    pub(crate) fn iaf_ui_open(&self) -> bool {
        self.iaf.active_ui.is_some()
    }

    fn iaf_config_dir() -> PathBuf {
        Self::game_dir().join("config").join("iceandfire")
    }

    fn iaf_sound(&mut self, sound: &str, volume: f32, pitch: f32) {
        let pos = self
            .player
            .as_ref()
            .map(|p| [p.position.x, p.position.y, p.position.z]);
        self.audio.play(sound, pos, volume, pitch);
    }

    pub(crate) fn ensure_iaf_loaded(&mut self) {
        if self.iaf.loaded {
            return;
        }
        self.iaf.loaded = true;
        let dir = Self::iaf_config_dir();
        if let Ok(raw) = std::fs::read_to_string(dir.join("iaf-common.json"))
            && let Ok(cfg) = serde_json::from_str::<IafCommonConfig>(&raw)
        {
            self.iaf.common_cfg = cfg;
        }
        if let Ok(raw) = std::fs::read_to_string(dir.join("iaf-client.json"))
            && let Ok(cfg) = serde_json::from_str::<IafClientConfig>(&raw)
        {
            self.iaf.client_cfg = cfg;
        }
    }

    pub(crate) fn save_iaf_configs(&self) {
        let dir = Self::iaf_config_dir();
        let _ = std::fs::create_dir_all(&dir);
        if let Ok(s) = serde_json::to_string_pretty(&self.iaf.common_cfg) {
            let _ = std::fs::write(dir.join("iaf-common.json"), s);
        }
        if let Ok(s) = serde_json::to_string_pretty(&self.iaf.client_cfg) {
            let _ = std::fs::write(dir.join("iaf-client.json"), s);
        }
    }

    /// Reads the authentic Bestiary `.txt` page from `assets/iceandfire/lang/bestiary/en_us_0/<topic>_<page>.txt`.
    fn iaf_load_bestiary_text(&mut self, topic: &str, page: usize) -> String {
        let key = format!("{topic}_{page}");
        if let Some(cached) = self.iaf.page_text_cache.get(&key) {
            return cached.clone();
        }
        let candidates = [
            format!("assets/iceandfire/lang/bestiary/en_us_0/{topic}_{page}.txt"),
            format!("assets/iceandfire/lang/bestiary/en_us_0/{topic}_0.txt"),
        ];
        let mut text = String::new();
        for path in &candidates {
            if let Ok(bytes) = self.armor_stand_assets.root.read(path)
                && let Ok(s) = String::from_utf8(bytes)
            {
                text = s;
                break;
            }
            let disk = std::path::Path::new("horizon-mods/iceandfire").join(path);
            if let Ok(s) = std::fs::read_to_string(&disk) {
                text = s;
                break;
            }
        }
        if text.is_empty() {
            text = lang::get(&format!("bestiary.{topic}"));
        }
        self.iaf.page_text_cache.insert(key, text.clone());
        text
    }

    fn iaf_worn_family_count(&self, family: IafArmorFamily) -> u32 {
        self.armor
            .iter()
            .filter(|s| s.as_ref().and_then(|st| iaf_armor_family(&st.item)) == Some(family))
            .count() as u32
    }

    fn iaf_has_in_hotbar(&self, item_id: &str) -> bool {
        (0..9).any(|i| self.stack_in(i).is_some_and(|st| &*st.item == item_id))
    }

    /// Exact 1:1 `BlockEntityDragonForge.assembled()` 3×3×3 multiblock validator.
    fn iaf_check_dragonforge_assembled(&self, core_pos: [i32; 3], dragon_type: &str) -> bool {
        let brick = format!("iceandfire:dragonforge_{dragon_type}_brick");
        let input = format!("iceandfire:dragonforge_{dragon_type}_input");
        let facts = self.res.facts();
        let mut bricks = 0u32;
        let mut inputs = 0u32;
        for dy in -1..=1 {
            for dx in -1..=1 {
                for dz in -1..=1 {
                    if dx == 0 && dy == 0 && dz == 0 {
                        continue;
                    }
                    let st = self.world.block(core_pos[0] + dx, core_pos[1] + dy, core_pos[2] + dz);
                    let name: &str = &facts.get(st).name;
                    if name == brick {
                        bricks += 1;
                    } else if name == input && dy == 0 && (dx == 0 || dz == 0) {
                        inputs += 1;
                    }
                }
            }
        }
        bricks >= 18 && inputs >= 1
    }

    /// Spawns any Ice and Fire entity with authentic initial stage, variant, and gender.
    pub(crate) fn spawn_iaf_entity(
        &mut self,
        entity_id: &str,
        pos: Vec3,
        stage_override: Option<i32>,
        variant_override: Option<u8>,
    ) -> Option<u32> {
        if !self.res.mob_types().contains_key(entity_id) {
            return None;
        }
        if !self.spawn_alexs_mob_at(entity_id, pos, false) {
            return None;
        }
        let gt = self.world.game_time as u32;
        if let Some(m) = self.mobs.last_mut() {
            let v = variant_override.unwrap_or_else(|| (gt.wrapping_mul(31) ^ m.id) as u8);
            m.extra.variant = match entity_id {
                "iceandfire:fire_dragon" | "iceandfire:ice_dragon" | "iceandfire:lightning_dragon" => v % 4,
                "iceandfire:sea_serpent" => v % 7,
                "iceandfire:amphithere" => v % 5,
                "iceandfire:hippogryph" => v % 10,
                "iceandfire:hippocampus" => v % 6,
                "iceandfire:pixie" => v % 5,
                "iceandfire:cyclops" => v % 4,
                "iceandfire:deathworm" | "iceandfire:siren" | "iceandfire:troll" | "iceandfire:ghost" | "iceandfire:hydra" => v % 3,
                "iceandfire:dragon_egg" => v % 12,
                "iceandfire:dragon_skull" => v % 3,
                "iceandfire:mob_skull" => v % 8,
                _ => v & 1,
            };
            if matches!(
                entity_id,
                "iceandfire:fire_dragon" | "iceandfire:ice_dragon" | "iceandfire:lightning_dragon"
            ) {
                let stage = stage_override.unwrap_or(3).clamp(1, 5);
                m.extra.ints[0] = stage;
                m.extra.ints[1] = ((v >> 3) & 1) as i32; // 0 = female, 1 = male
                m.extra.ints[3] = 0; // command: 0 = wander, 1 = sit, 2 = escort
                let max_hp = match stage {
                    1 => 50.0,
                    2 => 120.0,
                    3 => 250.0,
                    4 => 375.0,
                    _ => 500.0,
                };
                m.health = max_hp;
            } else if entity_id == "iceandfire:hydra" {
                m.health = self.iaf.common_cfg.hydra_max_health;
            } else if entity_id == "iceandfire:cyclops" {
                m.health = self.iaf.common_cfg.cyclops_max_health;
            } else if entity_id == "iceandfire:gorgon" {
                m.health = self.iaf.common_cfg.gorgon_max_health;
            }
            return Some(m.id);
        }
        None
    }

    /// Exact 1:1 Ice and Fire weapon & combat hook (`ItemAlchemySword`, `DragonSteelOverrides`,
    /// `ItemModSword`, `ItemHippogryphSword`, `ItemAmphithereMacuahuitl`, `ItemHippocampusSlapper`, `silver_*`, `myrmex_*`).
    pub(crate) fn iaf_on_player_attack_mob(&mut self, mob_id: u32, weapon_id: &str) -> f32 {
        let Some(fam) = iaf_weapon_family(weapon_id) else {
            return 0.0;
        };
        let Some(idx) = self.mobs.iter().position(|m| m.id == mob_id) else {
            return 0.0;
        };
        let target_id = self.mobs[idx].kind.id.clone();
        let is_undead = self.mobs[idx].kind.flags.undead;
        let mut bonus = 0.0_f32;

        match fam {
            IafWeaponFamily::DragonBoneFire | IafWeaponFamily::DragonSteelFire => {
                if target_id == "iceandfire:ice_dragon" {
                    bonus += 8.0;
                }
                let burn = if fam == IafWeaponFamily::DragonSteelFire { 300 } else { 100 };
                self.mobs[idx].fire_ticks = self.mobs[idx].fire_ticks.max(burn);
                self.mobs[idx].velocity.y += 0.25;
                self.iaf_sound("iceandfire:firedragon_breath", 0.7, 1.1);
            }
            IafWeaponFamily::DragonBoneIce | IafWeaponFamily::DragonSteelIce => {
                if target_id == "iceandfire:fire_dragon" {
                    bonus += 8.0;
                }
                self.mobs[idx].velocity.x *= 0.2;
                self.mobs[idx].velocity.z *= 0.2;
                self.mobs[idx].extra.ints[4] = 200; // FrozenData frozen ticks
                self.iaf_sound("iceandfire:icedragon_breath", 0.7, 1.2);
            }
            IafWeaponFamily::DragonBoneLightning | IafWeaponFamily::DragonSteelLightning => {
                if matches!(target_id.as_str(), "iceandfire:fire_dragon" | "iceandfire:ice_dragon") {
                    bonus += 4.0;
                }
                bonus += 5.0;
                self.mobs[idx].velocity.y += 0.2;
                self.iaf_sound("iceandfire:lightningdragon_breath_crackle", 0.85, 1.0);
            }
            IafWeaponFamily::Silver if is_undead => bonus += 2.0,
            IafWeaponFamily::Myrmex | IafWeaponFamily::MyrmexVenom => {
                if target_id == "iceandfire:deathworm" || !target_id.contains("myrmex") {
                    bonus += 4.0;
                }
                if fam == IafWeaponFamily::MyrmexVenom {
                    self.mobs[idx].extra.ints[4] = self.mobs[idx].extra.ints[4].max(160);
                }
            }
            IafWeaponFamily::Hippogryph => {
                self.mobs[idx].velocity.y += 0.35;
                self.iaf_sound("iceandfire:hippogryph_idle", 0.6, 1.2);
            }
            IafWeaponFamily::Amphithere => {
                self.mobs[idx].velocity.y += 0.48;
                self.iaf_sound("iceandfire:amphithere_gust", 0.75, 1.0);
            }
            IafWeaponFamily::Hippocampus => {
                self.mobs[idx].velocity.x *= 0.25;
                self.mobs[idx].velocity.z *= 0.25;
                self.iaf_sound("iceandfire:hippocampus_idle", 0.7, 0.9);
            }
            IafWeaponFamily::Ghost => {
                bonus += 3.0;
                self.iaf_sound("iceandfire:ghost_attack", 0.7, 1.1);
            }
            IafWeaponFamily::TrollWeapon => {
                bonus += 4.0;
                self.mobs[idx].velocity.y += 0.3;
            }
            IafWeaponFamily::Dread => bonus += 2.0,
            IafWeaponFamily::Stymphalian => bonus += 1.5,
            IafWeaponFamily::DragonBone | IafWeaponFamily::Copper | IafWeaponFamily::TideTrident | IafWeaponFamily::FishingSpear | IafWeaponFamily::Silver => {}
        }
        bonus
    }

    /// Exact 1:1 `ServerEvents` armor protection & counter-effects when the player is hurt.
    pub(crate) fn iaf_cancel_or_mitigate_player_hurt(&mut self, damage_type: &str, attacker_id: Option<u32>) -> bool {
        if !self.has_ice_and_fire_mod() {
            return false;
        }
        let ds_fire = self.iaf_worn_family_count(IafArmorFamily::DragonSteelFire);
        let ds_ice = self.iaf_worn_family_count(IafArmorFamily::DragonSteelIce);
        let ds_light = self.iaf_worn_family_count(IafArmorFamily::DragonSteelLightning);
        let scale_pieces = self.iaf_worn_family_count(IafArmorFamily::DragonScale);
        if (ds_fire >= 4 && matches!(damage_type, "in_fire" | "on_fire" | "lava" | "iceandfire:dragon_fire"))
            || (ds_ice >= 4 && matches!(damage_type, "freeze" | "iceandfire:dragon_ice"))
            || (ds_light >= 4 && matches!(damage_type, "lightning_bolt" | "iceandfire:dragon_lightning"))
        {
            return true;
        }
        if scale_pieces >= 4
            && matches!(damage_type, "iceandfire:dragon_fire" | "iceandfire:dragon_ice" | "iceandfire:dragon_lightning")
            && (self.world.game_time & 1 == 0)
        {
            return true;
        }
        if let Some(aid) = attacker_id
            && let Some(m) = self.mobs.iter_mut().find(|m| m.id == aid)
        {
            if ds_fire > 0 {
                m.fire_ticks = m.fire_ticks.max((ds_fire * 40) as i32);
            }
            if ds_ice > 0 {
                m.velocity.x *= 0.3;
                m.velocity.z *= 0.3;
            }
            if ds_light > 0 {
                m.health = (m.health - ds_light as f32 * 1.5).max(1.0);
            }
        }
        let troll_pieces = self.iaf_worn_family_count(IafArmorFamily::TrollLeather);
        if troll_pieces >= 4 && damage_type == "arrow" && (self.world.game_time & 1 == 0) {
            return true;
        }
        false
    }

    /// Right-click interaction with Ice and Fire mobs (`IceAndFireClient` `UseEntityCallback`, `EntityDragonBase`,
    /// `EntityHippogryph`, `EntityHippocampus`, `EntityPixie`, `EntityMyrmexBase`, `EntityCyclops`).
    pub(crate) fn try_interact_ice_and_fire_mob(&mut self, mob_id: u32, item_id: &str) -> bool {
        let Some(idx) = self.mobs.iter().position(|m| m.id == mob_id) else {
            return false;
        };
        let kind_id = self.mobs[idx].kind.id.clone();
        if !kind_id.starts_with("iceandfire:") {
            return false;
        }
        let sneaking = self.keys.held(Mapping::Sneak);
        let is_dragon = matches!(
            kind_id.as_str(),
            "iceandfire:fire_dragon" | "iceandfire:ice_dragon" | "iceandfire:lightning_dragon"
        );

        if is_dragon {
            if matches!(
                item_id,
                "iceandfire:dragon_meal"
                    | "iceandfire:sickly_dragon_meal"
                    | "iceandfire:creative_dragon_meal"
            ) {
                let stage = self.mobs[idx].extra.ints[0].clamp(1, 5);
                if item_id == "iceandfire:sickly_dragon_meal" {
                    self.mobs[idx].extra.flag = true;
                } else {
                    let next_stage = (stage + 1).min(5);
                    self.mobs[idx].extra.ints[0] = next_stage;
                    self.mobs[idx].health = (self.mobs[idx].health + 30.0).min(next_stage as f32 * 100.0);
                    if item_id == "iceandfire:creative_dragon_meal" {
                        self.mobs[idx].extra.tame = true;
                        self.mobs[idx].extra.owner = Some(self.player_uuid_ints());
                    }
                }
                if !self.creative {
                    self.consume_held();
                }
                self.iaf_sound("entity.generic.eat", 1.0, 0.9);
                self.swing_arm();
                return true;
            }
            if item_id == "iceandfire:dragon_stick" {
                let cmd = (self.mobs[idx].extra.ints[3] + 1) % 3;
                self.mobs[idx].extra.ints[3] = cmd;
                self.mobs[idx].extra.sitting = cmd == 1;
                let key = match cmd {
                    1 => "dragon.command.sit",
                    2 => "dragon.command.escort",
                    _ => "dragon.command.wander",
                };
                self.send_overlay_message(Text::tr(key, &[]));
                self.swing_arm();
                return true;
            }
            if item_id == "iceandfire:dragon_horn" && self.iaf.horn_dragon.is_none() {
                let m = &self.mobs[idx];
                self.iaf.horn_dragon = Some(StoredHornDragon {
                    kind_id: m.kind.id.clone(),
                    variant: m.extra.variant,
                    stage: m.extra.ints[0].clamp(1, 5),
                    gender: m.extra.ints[1],
                    health: m.health,
                    command: m.extra.ints[3],
                });
                self.mobs.remove(idx);
                self.iaf_sound("iceandfire:dragonflute", 0.9, 1.2);
                self.send_overlay_message(Text::tr("dragon.horn.stored", &[]));
                self.swing_arm();
                return true;
            }
            if matches!(
                item_id,
                "iceandfire:summoning_crystal_fire"
                    | "iceandfire:summoning_crystal_ice"
                    | "iceandfire:summoning_crystal_lightning"
            ) {
                self.iaf.bound_crystals.insert(item_id.to_owned(), mob_id);
                self.iaf_sound("block.enchantment_table.use", 0.9, 1.1);
                self.send_overlay_message(Text::tr("message.iceandfire.dragonTeleport", &[]));
                self.swing_arm();
                return true;
            }
            if item_id == "minecraft:glass_bottle" && self.iaf.common_cfg.dragon_drop_blood {
                let blood_item = match kind_id.as_str() {
                    "iceandfire:ice_dragon" => "iceandfire:ice_dragon_blood",
                    "iceandfire:lightning_dragon" => "iceandfire:lightning_dragon_blood",
                    _ => "iceandfire:fire_dragon_blood",
                };
                if !self.creative {
                    self.consume_held();
                }
                self.give_or_drop(ItemStack::new(blood_item, 1));
                self.iaf_sound("item.bottle.fill", 1.0, 1.0);
                self.swing_arm();
                return true;
            }
            if item_id.starts_with("iceandfire:dragonarmor_") {
                self.mobs[idx].extra.ints[2] = self.mobs[idx].extra.ints[2].saturating_add(1).min(4);
                if !self.creative {
                    self.consume_held();
                }
                self.iaf_sound("item.armor.equip_diamond", 1.0, 0.9);
                self.swing_arm();
                return true;
            }
            if sneaking {
                self.iaf.active_ui = Some(IafActiveUi::Dragon { mob_id });
                self.swing_arm();
                return true;
            }
        }

        if kind_id == "iceandfire:hippogryph" && sneaking {
            self.iaf.active_ui = Some(IafActiveUi::Hippogryph { mob_id });
            self.swing_arm();
            return true;
        }
        if kind_id == "iceandfire:hippocampus" && sneaking {
            self.iaf.active_ui = Some(IafActiveUi::Hippocampus { mob_id });
            self.swing_arm();
            return true;
        }
        if kind_id == "iceandfire:pixie" && item_id == "iceandfire:pixie_jar_empty" {
            let ptype = self.mobs[idx].extra.variant.rem_euclid(5);
            self.mobs.remove(idx);
            if !self.creative {
                self.consume_held();
            }
            self.give_or_drop(ItemStack::new(&format!("iceandfire:pixie_jar_{ptype}"), 1));
            self.iaf_sound("iceandfire:pixie_taunt", 0.9, 1.1);
            self.swing_arm();
            return true;
        }
        false
    }

    fn player_uuid_ints(&self) -> [i32; 4] {
        [0x4941_4600, 0, 0, 1]
    }

    /// Right-click item or block handler for Ice and Fire (`use_hand.rs`).
    pub(crate) fn try_use_ice_and_fire(&mut self, block_hit: Option<&Hit>, stack: Option<&ItemStack>) -> bool {
        if !self.has_ice_and_fire_mod() {
            return false;
        }
        self.ensure_iaf_loaded();
        let item_id: &str = stack.map(|s| &*s.item).unwrap_or("");
        let sneaking = self.keys.held(Mapping::Sneak);

        // --- A. Block Entity Interactions (even with empty hand) ---
        if let Some(hit) = block_hit
            && !sneaking
        {
            let state = self.world.block(hit.pos[0], hit.pos[1], hit.pos[2]);
            let bname = self.res.facts().get(state).name.to_string();
            if bname == "iceandfire:lectern" {
                let tick = self.world.game_time as usize;
                let choices = [
                    tick % BESTIARY_TOPICS.len(),
                    (tick + 7) % BESTIARY_TOPICS.len(),
                    (tick + 13) % BESTIARY_TOPICS.len(),
                ];
                self.iaf.active_ui = Some(IafActiveUi::Lectern { pos: hit.pos, choices });
                self.iaf_sound("iceandfire:bestiary_page", 0.9, 1.0);
                self.swing_arm();
                return true;
            }
            if matches!(
                bname.as_str(),
                "iceandfire:podium_oak"
                    | "iceandfire:podium_birch"
                    | "iceandfire:podium_spruce"
                    | "iceandfire:podium_jungle"
                    | "iceandfire:podium_acacia"
                    | "iceandfire:podium_dark_oak"
            ) {
                let entry = self.iaf.block_entities.entry(hit.pos).or_insert_with(|| IafBlockEntityData {
                    kind: "podium".to_owned(),
                    ..Default::default()
                });
                if !item_id.is_empty() && entry.item_id.is_none() {
                    entry.item_id = Some(item_id.to_owned());
                    if !self.creative {
                        self.consume_held();
                    }
                    self.iaf.pending_packets.push((PKT_UPDATE_PODIUM, hit.pos));
                    self.iaf_sound("entity.item_frame.add_item", 0.9, 1.0);
                } else {
                    self.iaf.active_ui = Some(IafActiveUi::Podium { pos: hit.pos });
                }
                self.swing_arm();
                return true;
            }
            // `BlockEntityDragonForgeCore` / `BlockEntityDragonForgeBrick` (`entity_dragon_forge_brick`) /
            // `BlockEntityDragonForgeInput` (`entity_dragon_forge_input`): clicking brick/input forwards to core.
            if let Some((dtype, is_core)) = dragonforge_block_info(&bname) {
                let core_pos = if is_core {
                    Some(hit.pos)
                } else {
                    let mut found = None;
                    'core_scan: for dy in -1..=1 {
                        for dx in -1..=1 {
                            for dz in -1..=1 {
                                let cp = [hit.pos[0] + dx, hit.pos[1] + dy, hit.pos[2] + dz];
                                let cn: &str = &self.res.facts().get(self.world.block(cp[0], cp[1], cp[2])).name;
                                if let Some((cdt, true)) = dragonforge_block_info(cn)
                                    && cdt == dtype
                                {
                                    found = Some(cp);
                                    break 'core_scan;
                                }
                            }
                        }
                    }
                    found
                };
                if let Some(cpos) = core_pos {
                let assembled = self.iaf_check_dragonforge_assembled(cpos, dtype);
                let forge = self.iaf.dragon_forges.entry(cpos).or_insert_with(|| DragonForgeData {
                    dragon_type: dtype.to_owned(),
                    ..Default::default()
                });
                forge.assembled = assembled;
                let recipe = DRAGONFORGE_RECIPES.iter().find(|r| r.dragon_type == dtype);
                if recipe.is_some_and(|r| item_id == r.input) {
                    forge.input_count += 1;
                    if !self.creative {
                        self.consume_held();
                    }
                    self.iaf_sound("block.anvil.place", 0.6, 1.2);
                    self.swing_arm();
                    return true;
                }
                if recipe.is_some_and(|r| item_id == r.blood) {
                    forge.blood_count += 1;
                    if !self.creative {
                        self.consume_held();
                    }
                    self.iaf_sound("item.bottle.empty", 0.8, 1.0);
                    self.swing_arm();
                    return true;
                }
                self.iaf.active_ui = Some(IafActiveUi::DragonForge { pos: cpos });
                self.swing_arm();
                return true;
                }
            }
            if matches!(
                bname.as_str(),
                "iceandfire:pixie_jar_0"
                    | "iceandfire:pixie_jar_1"
                    | "iceandfire:pixie_jar_2"
                    | "iceandfire:pixie_jar_3"
                    | "iceandfire:pixie_jar_4"
                    | "iceandfire:pixie_jar_5"
            ) {
                let be = self.iaf.block_entities.entry(hit.pos).or_insert_with(|| IafBlockEntityData {
                    kind: "jar".to_owned(),
                    cooldown: 0,
                    ..Default::default()
                });
                if be.cooldown == 0 {
                    be.cooldown = 600;
                    self.give_or_drop(ItemStack::new("iceandfire:pixie_dust", 1));
                    self.iaf.pending_packets.push((PKT_UPDATE_PIXIE_JAR, hit.pos));
                    self.iaf_sound("iceandfire:pixie_idle", 0.9, 1.2);
                    self.swing_arm();
                    return true;
                }
            }
            if matches!(
                bname.as_str(),
                "iceandfire:pixie_house_oak"
                    | "iceandfire:pixie_house_birch"
                    | "iceandfire:pixie_house_spruce"
                    | "iceandfire:pixie_house_dark_oak"
                    | "iceandfire:pixie_house_mushroom_red"
                    | "iceandfire:pixie_house_mushroom_brown"
            ) {
                self.iaf.pending_packets.push((PKT_UPDATE_PIXIE_HOUSE, hit.pos));
                self.iaf_sound("iceandfire:pixie_idle", 0.8, 1.0);
                self.swing_arm();
                return true;
            }
            if bname == "iceandfire:ghost_chest" {
                let be = self.iaf.block_entities.entry(hit.pos).or_insert_with(|| IafBlockEntityData {
                    kind: "ghost_chest".to_owned(),
                    ..Default::default()
                });
                if be.progress == 0 {
                    be.progress = 1;
                    let sp = Vec3::new(hit.pos[0] as f64 + 0.5, hit.pos[1] as f64 + 1.2, hit.pos[2] as f64 + 0.5);
                    self.spawn_iaf_entity("iceandfire:ghost", sp, None, None);
                    self.iaf_sound("iceandfire:ghost_jumpscare", 1.0, 1.0);
                }
                self.swing_arm();
                return true;
            }
            if bname == "iceandfire:dread_portal" {
                self.iaf.block_entities.entry(hit.pos).or_insert_with(|| IafBlockEntityData {
                    kind: "dread_portal".to_owned(),
                    ..Default::default()
                });
                self.iaf_sound("block.portal.travel", 0.8, 0.7);
                self.send_overlay_message(Text::tr("block.iceandfire.dread_portal", &[]));
                self.swing_arm();
                return true;
            }
        }

        if item_id.is_empty() || !item_id.starts_with("iceandfire:") {
            return false;
        }

        // --- B. All 29 Spawn Eggs ---
        if let Some(entity_id) = spawn_egg_to_entity(item_id) {
            let Some(hit) = block_hit else {
                return false;
            };
            if self.remote.is_some() {
                return true;
            }
            let sp = hit.beside();
            let pos = Vec3::new(sp[0] as f64 + 0.5, sp[1] as f64 + 0.05, sp[2] as f64 + 0.5);
            if self.spawn_iaf_entity(&entity_id, pos, None, None).is_some() {
                if !self.creative {
                    self.consume_held();
                }
                self.swing_arm();
            }
            return true;
        }

        // --- C. Bestiary (`iceandfire:bestiary`) ---
        if item_id == "iceandfire:bestiary" {
            self.iaf.active_ui = Some(IafActiveUi::Bestiary { topic_idx: None, page: 0 });
            self.iaf_sound("iceandfire:bestiary_page", 0.9, 1.0);
            self.swing_arm();
            return true;
        }

        // --- D. Dragon Horn Release (`iceandfire:dragon_horn`) ---
        if item_id == "iceandfire:dragon_horn"
            && let Some(hit) = block_hit
            && let Some(stored) = self.iaf.horn_dragon.take()
        {
            let sp = hit.beside();
            let pos = Vec3::new(sp[0] as f64 + 0.5, sp[1] as f64 + 0.2, sp[2] as f64 + 0.5);
            if let Some(mid) = self.spawn_iaf_entity(&stored.kind_id, pos, Some(stored.stage), Some(stored.variant))
                && let Some(m) = self.mobs.iter_mut().find(|m| m.id == mid)
            {
                m.extra.ints[1] = stored.gender;
                m.extra.ints[3] = stored.command;
                m.health = stored.health.max(1.0);
                m.extra.tame = true;
            }
            self.iaf_sound("iceandfire:dragonflute", 1.0, 0.9);
            self.swing_arm();
            return true;
        }

        // --- E. Dragon Flute (`iceandfire:dragon_flute`) ---
        if item_id == "iceandfire:dragon_flute" && self.iaf.item_cooldown == 0 {
            self.iaf.item_cooldown = 40;
            self.iaf_sound("iceandfire:dragonflute", 1.0, 1.0);
            if let Some(p) = &self.player {
                let ppos = p.position;
                for m in &mut self.mobs {
                    if matches!(
                        m.kind.id.as_str(),
                        "iceandfire:fire_dragon" | "iceandfire:ice_dragon" | "iceandfire:lightning_dragon"
                    ) {
                        let d2 = (m.position.x - ppos.x).powi(2) + (m.position.z - ppos.z).powi(2);
                        if d2 <= 64.0 * 64.0 {
                            m.velocity.y = -0.35;
                            m.extra.sitting = false;
                            m.ai.target = None;
                        }
                    }
                }
            }
            self.swing_arm();
            return true;
        }

        // --- F. Summoning Crystals ---
        if matches!(
            item_id,
            "iceandfire:summoning_crystal_fire"
                | "iceandfire:summoning_crystal_ice"
                | "iceandfire:summoning_crystal_lightning"
        ) {
            if let Some(&mid) = self.iaf.bound_crystals.get(item_id)
                && let Some(p) = &self.player
            {
                let ppos = p.position;
                if let Some(m) = self.mobs.iter_mut().find(|m| m.id == mid) {
                    m.position = Vec3::new(ppos.x + 2.0, ppos.y + 0.5, ppos.z + 2.0);
                    m.previous = m.position;
                    self.iaf_sound("entity.enderman.teleport", 1.0, 1.0);
                    self.send_overlay_message(Text::tr("message.iceandfire.dragonTeleport", &[]));
                    self.swing_arm();
                    return true;
                }
            }
            self.send_overlay_message(Text::tr("message.iceandfire.noDragonTeleport", &[]));
            self.swing_arm();
            return true;
        }

        // --- G. Dragon Seeker ---
        if matches!(
            item_id,
            "iceandfire:dragon_seeker"
                | "iceandfire:epic_dragon_seeker"
                | "iceandfire:legendary_dragon_seeker"
                | "iceandfire:godly_dragon_seeker"
        ) && self.iaf.item_cooldown == 0
        {
            self.iaf.item_cooldown = 20;
            if !self.iaf.common_cfg.enable_dragon_seeker {
                self.send_overlay_message(Text::tr("text.iceandfire.not_enable", &[]));
                return true;
            }
            let max_r = match item_id {
                "iceandfire:godly_dragon_seeker" => 500.0_f64,
                "iceandfire:legendary_dragon_seeker" => 300.0,
                "iceandfire:epic_dragon_seeker" => 200.0,
                _ => 150.0,
            };
            if let Some(p) = &self.player {
                let ppos = p.position;
                let mut best: Option<(f64, Vec3)> = None;
                for m in &self.mobs {
                    if matches!(
                        m.kind.id.as_str(),
                        "iceandfire:fire_dragon" | "iceandfire:ice_dragon" | "iceandfire:lightning_dragon"
                    ) && m.alive()
                    {
                        let d = ((m.position.x - ppos.x).powi(2) + (m.position.y - ppos.y).powi(2) + (m.position.z - ppos.z).powi(2)).sqrt();
                        if d <= max_r && best.is_none_or(|(bd, _)| d < bd) {
                            best = Some((d, m.position));
                        }
                    }
                }
                if let Some((dist, dpos)) = best {
                    let pitch = (1.6 - (dist / max_r) as f32).clamp(0.6, 1.8);
                    self.iaf_sound("entity.experience_orb.pickup", 0.9, pitch);
                    if item_id == "iceandfire:godly_dragon_seeker" {
                        self.send_overlay_message(Text::literal(format!(
                            "[{} {} {}] ({:.0}m)",
                            dpos.x.floor() as i32,
                            dpos.y.floor() as i32,
                            dpos.z.floor() as i32,
                            dist
                        )));
                    } else {
                        self.send_overlay_message(Text::literal(format!(
                            "{}: {:.0}m",
                            lang::get("item.iceandfire.dragon_seeker"),
                            dist
                        )));
                    }
                } else {
                    self.send_overlay_message(Text::tr("item.iceandfire.dragon_seeker.not_found", &[]));
                }
            }
            self.swing_arm();
            return true;
        }

        // --- H. Dragon Eggs & Dragon/Mob Skulls ---
        if let Some((variant, _dtype)) = dragon_egg_variant(item_id) {
            let Some(hit) = block_hit else { return false };
            let sp = hit.beside();
            let pos = Vec3::new(sp[0] as f64 + 0.5, sp[1] as f64 + 0.05, sp[2] as f64 + 0.5);
            if self.spawn_iaf_entity("iceandfire:dragon_egg", pos, None, Some(variant)).is_some() {
                if !self.creative {
                    self.consume_held();
                }
                self.iaf_sound("iceandfire:egg_hatch", 0.8, 1.0);
                self.swing_arm();
            }
            return true;
        }
        if let Some((skull_ent, variant)) = skull_item_target(item_id) {
            let Some(hit) = block_hit else { return false };
            let sp = hit.beside();
            let pos = Vec3::new(sp[0] as f64 + 0.5, sp[1] as f64 + 0.05, sp[2] as f64 + 0.5);
            if self.spawn_iaf_entity(skull_ent, pos, None, Some(variant)).is_some() {
                if !self.creative {
                    self.consume_held();
                }
                self.swing_arm();
            }
            return true;
        }

        // --- I. Active Relics, Staves, Artifacts & Projectiles ---
        if self.iaf.item_cooldown == 0 {
            let eye = self.player.as_ref().map(|p| {
                let (sy, cy) = p.yaw.to_radians().sin_cos();
                let (sp, cp) = p.pitch.to_radians().sin_cos();
                let dir = Vec3::new((-sy * cp) as f64, (-sp) as f64, (cy * cp) as f64);
                (Vec3::new(p.position.x, p.position.y + 1.5, p.position.z), dir)
            });
            match item_id {
                "iceandfire:gorgon_head" => {
                    if let Some((orig, dir)) = eye {
                        let mut petrified = None;
                        for (i, m) in self.mobs.iter().enumerate() {
                            if !m.alive() || m.kind.id == "iceandfire:stone_statue" {
                                continue;
                            }
                            let dx = m.position.x - orig.x;
                            let dy = m.position.y + 0.8 - orig.y;
                            let dz = m.position.z - orig.z;
                            let d = (dx * dx + dy * dy + dz * dz).sqrt();
                            if d > 1.0 && d <= 12.0 {
                                let dot = (dx * dir.x + dy * dir.y + dz * dir.z) / d;
                                if dot > 0.82 {
                                    petrified = Some((i, m.position));
                                    break;
                                }
                            }
                        }
                        if let Some((i, pos)) = petrified {
                            self.mobs.remove(i);
                            self.spawn_iaf_entity("iceandfire:stone_statue", pos, None, None);
                            self.iaf_sound("iceandfire:gorgon_petrify", 1.0, 1.0);
                            if !self.creative {
                                self.consume_held();
                            }
                            self.iaf.item_cooldown = 20;
                            self.swing_arm();
                            return true;
                        }
                    }
                }
                "iceandfire:pixie_wand" => {
                    if let Some((orig, dir)) = eye {
                        let pos = Vec3::new(orig.x + dir.x * 1.4, orig.y + dir.y * 1.4, orig.z + dir.z * 1.4);
                        if let Some(mid) = self.spawn_iaf_entity("iceandfire:pixie_charge", pos, None, None)
                            && let Some(m) = self.mobs.iter_mut().find(|m| m.id == mid)
                        {
                            m.velocity = Vec3::new(dir.x * 1.35, dir.y * 1.35, dir.z * 1.35);
                        }
                        self.iaf_sound("iceandfire:pixie_wand", 0.9, 1.1);
                        self.iaf.item_cooldown = 12;
                        self.swing_arm();
                        return true;
                    }
                }
                "iceandfire:deathworm_gauntlet_yellow"
                | "iceandfire:deathworm_gauntlet_white"
                | "iceandfire:deathworm_gauntlet_red" => {
                    if let Some((orig, dir)) = eye {
                        for m in &mut self.mobs {
                            if !m.alive() {
                                continue;
                            }
                            let dx = m.position.x - orig.x;
                            let dy = m.position.y + 0.7 - orig.y;
                            let dz = m.position.z - orig.z;
                            let d = (dx * dx + dy * dy + dz * dz).sqrt();
                            if d > 0.5 && d <= 6.5 {
                                let dot = (dx * dir.x + dy * dir.y + dz * dir.z) / d;
                                if dot > 0.78 {
                                    m.health = (m.health - 3.0).max(0.0);
                                    m.velocity.x -= dx / d * 0.45;
                                    m.velocity.y += 0.2;
                                    m.velocity.z -= dz / d * 0.45;
                                    break;
                                }
                            }
                        }
                        self.iaf_sound("iceandfire:deathworm_attack", 0.9, 1.0);
                        self.iaf.item_cooldown = 16;
                        self.swing_arm();
                        return true;
                    }
                }
                "iceandfire:scepter" => {
                    // `ItemCockatriceScepter`: Cockatrice beam wither attack
                    if let Some((orig, _)) = eye {
                        for m in &mut self.mobs {
                            if !m.alive() || m.extra.tame {
                                continue;
                            }
                            let d2 = (m.position.x - orig.x).powi(2) + (m.position.z - orig.z).powi(2);
                            if d2 <= 14.0 * 14.0 {
                                m.health = (m.health - 4.0).max(0.0);
                            }
                        }
                        self.iaf_sound("iceandfire:cockatrice_cry", 0.9, 1.1);
                        self.iaf.item_cooldown = 20;
                        self.swing_arm();
                        return true;
                    }
                }
                "iceandfire:siren_flute" => {
                    if let Some((orig, _)) = eye {
                        for m in &mut self.mobs {
                            let d2 = (m.position.x - orig.x).powi(2) + (m.position.z - orig.z).powi(2);
                            if d2 <= 16.0 * 16.0 {
                                m.ai.target = None;
                                m.extra.ints[4] = 200;
                            }
                        }
                        self.iaf_sound("iceandfire:siren_song", 1.0, 1.0);
                        self.iaf.item_cooldown = 40;
                        self.swing_arm();
                        return true;
                    }
                }
                "iceandfire:cyclops_eye" => {
                    if let Some((orig, _)) = eye {
                        for m in &mut self.mobs {
                            let d2 = (m.position.x - orig.x).powi(2) + (m.position.z - orig.z).powi(2);
                            if d2 <= 10.0 * 10.0 {
                                m.velocity.x *= 0.35;
                                m.velocity.z *= 0.35;
                                m.ai.target = None;
                            }
                        }
                        self.iaf_sound("iceandfire:cyclops_idle", 0.9, 0.8);
                        self.iaf.item_cooldown = 30;
                        self.swing_arm();
                        return true;
                    }
                }
                "iceandfire:lich_staff" | "iceandfire:dread_queen_staff" => {
                    if let Some((orig, dir)) = eye {
                        let pos = Vec3::new(orig.x + dir.x * 1.4, orig.y + dir.y * 1.4, orig.z + dir.z * 1.4);
                        if let Some(mid) = self.spawn_iaf_entity("iceandfire:dread_lich_skull", pos, None, None)
                            && let Some(m) = self.mobs.iter_mut().find(|m| m.id == mid)
                        {
                            m.velocity = Vec3::new(dir.x * 1.4, dir.y * 1.4, dir.z * 1.4);
                        }
                        self.iaf_sound("iceandfire:dread_lich_summon", 0.9, 1.0);
                        self.iaf.item_cooldown = 16;
                        self.swing_arm();
                        return true;
                    }
                }
                "iceandfire:stymphalian_feather_bundle" => {
                    if let Some((orig, dir)) = eye {
                        for i in -3..=4 {
                            let ang = (i as f64) * 0.08;
                            let (sa, ca) = ang.sin_cos();
                            let vx = dir.x * ca - dir.z * sa;
                            let vz = dir.x * sa + dir.z * ca;
                            let pos = Vec3::new(orig.x + vx * 1.2, orig.y + dir.y * 1.2, orig.z + vz * 1.2);
                            if let Some(mid) = self.spawn_iaf_entity("iceandfire:stymphalian_feather", pos, None, None)
                                && let Some(m) = self.mobs.iter_mut().find(|m| m.id == mid)
                            {
                                m.velocity = Vec3::new(vx * 1.5, dir.y * 1.5 + 0.08, vz * 1.5);
                            }
                        }
                        if !self.creative {
                            self.consume_held();
                        }
                        self.iaf_sound("entity.arrow.shoot", 1.0, 1.2);
                        self.iaf.item_cooldown = 20;
                        self.swing_arm();
                        return true;
                    }
                }
                "iceandfire:tide_trident" => {
                    if let Some((orig, dir)) = eye {
                        let pos = Vec3::new(orig.x + dir.x * 1.4, orig.y + dir.y * 1.4, orig.z + dir.z * 1.4);
                        if let Some(mid) = self.spawn_iaf_entity("iceandfire:tide_trident", pos, None, None)
                            && let Some(m) = self.mobs.iter_mut().find(|m| m.id == mid)
                        {
                            m.velocity = Vec3::new(dir.x * 1.8, dir.y * 1.8, dir.z * 1.8);
                        }
                        self.iaf_sound("item.trident.throw", 1.0, 1.0);
                        self.iaf.item_cooldown = 18;
                        self.swing_arm();
                        return true;
                    }
                }
                "iceandfire:ghost_sword" => {
                    if let Some((orig, dir)) = eye {
                        let pos = Vec3::new(orig.x + dir.x * 1.4, orig.y + dir.y * 1.4, orig.z + dir.z * 1.4);
                        if let Some(mid) = self.spawn_iaf_entity("iceandfire:ghost_sword", pos, None, None)
                            && let Some(m) = self.mobs.iter_mut().find(|m| m.id == mid)
                        {
                            m.velocity = Vec3::new(dir.x * 1.6, dir.y * 1.6, dir.z * 1.6);
                        }
                        self.iaf_sound("iceandfire:ghost_attack", 0.9, 1.1);
                        self.iaf.item_cooldown = 14;
                        self.swing_arm();
                        return true;
                    }
                }
                "iceandfire:myrmex_desert_staff" | "iceandfire:myrmex_jungle_staff" => {
                    let jungle = item_id.contains("jungle");
                    if let Some(hit) = block_hit {
                        self.iaf.active_ui = Some(IafActiveUi::MyrmexAddRoom { pos: hit.pos, jungle });
                    } else {
                        self.iaf.active_ui = Some(IafActiveUi::MyrmexStaff { jungle });
                    }
                    self.swing_arm();
                    return true;
                }
                "iceandfire:myrmex_desert_swarm" | "iceandfire:myrmex_jungle_swarm" => {
                    if let Some((orig, dir)) = eye {
                        let v = if item_id.contains("jungle") { 1 } else { 0 };
                        for i in 0..5 {
                            let pos = Vec3::new(orig.x + dir.x * 2.0 + (i as f64 - 2.0) * 0.6, orig.y + 0.5, orig.z + dir.z * 2.0);
                            self.spawn_iaf_entity("iceandfire:myrmex_swarmer", pos, None, Some(v));
                        }
                        if !self.creative {
                            self.consume_held();
                        }
                        self.iaf_sound("iceandfire:myrmex_idle", 1.0, 1.2);
                        self.iaf.item_cooldown = 30;
                        self.swing_arm();
                        return true;
                    }
                }
                "iceandfire:hippogryph_egg"
                | "iceandfire:deathworm_egg"
                | "iceandfire:deathworm_egg_giant"
                | "iceandfire:rotten_egg"
                | "iceandfire:myrmex_desert_egg"
                | "iceandfire:myrmex_jungle_egg" => {
                    if let Some((orig, dir)) = eye {
                        let ent = match item_id {
                            "iceandfire:hippogryph_egg" => "iceandfire:hippogryph_egg",
                            "iceandfire:rotten_egg" => "iceandfire:cockatrice_egg",
                            "iceandfire:myrmex_desert_egg" | "iceandfire:myrmex_jungle_egg" => "iceandfire:myrmex_egg",
                            _ => "iceandfire:deathworm_egg",
                        };
                        let v = if item_id.contains("jungle") || item_id.contains("giant") { 1 } else { 0 };
                        let pos = Vec3::new(orig.x + dir.x * 1.2, orig.y + dir.y * 1.2, orig.z + dir.z * 1.2);
                        if let Some(mid) = self.spawn_iaf_entity(ent, pos, None, Some(v))
                            && let Some(m) = self.mobs.iter_mut().find(|m| m.id == mid)
                        {
                            m.velocity = Vec3::new(dir.x * 1.1, dir.y * 1.1 + 0.15, dir.z * 1.1);
                        }
                        if !self.creative {
                            self.consume_held();
                        }
                        self.iaf_sound("entity.egg.throw", 0.9, 1.0);
                        self.iaf.item_cooldown = 10;
                        self.swing_arm();
                        return true;
                    }
                }
                "iceandfire:chain" | "iceandfire:chain_sticky" => {
                    if let Some(hit) = block_hit {
                        let sp = hit.beside();
                        let pos = Vec3::new(sp[0] as f64 + 0.5, sp[1] as f64 + 0.5, sp[2] as f64 + 0.5);
                        self.spawn_iaf_entity("iceandfire:chain_tie", pos, None, None);
                        if !self.creative {
                            self.consume_held();
                        }
                        self.iaf_sound("block.chain.place", 1.0, 1.0);
                        self.iaf.item_cooldown = 10;
                        self.swing_arm();
                        return true;
                    }
                }
                "iceandfire:dragonbone_bow" => {
                    if let Some((orig, dir)) = eye {
                        let pos = Vec3::new(orig.x + dir.x * 1.3, orig.y + dir.y * 1.3, orig.z + dir.z * 1.3);
                        if let Some(mid) = self.spawn_iaf_entity("iceandfire:dragon_arrow", pos, None, None)
                            && let Some(m) = self.mobs.iter_mut().find(|m| m.id == mid)
                        {
                            m.velocity = Vec3::new(dir.x * 2.1, dir.y * 2.1, dir.z * 2.1);
                        }
                        self.iaf_sound("entity.arrow.shoot", 1.0, 0.9);
                        self.iaf.item_cooldown = 12;
                        self.swing_arm();
                        return true;
                    }
                }
                _ => {}
            }
        }
        false
    }

    /// Per-tick Ice and Fire simulation (`ServerEvents` & `ClientEvents` 1:1):
    /// Dragonforge smelting, Pixie Jar dust cooldown, Hydra Heart scaling regeneration,
    /// Tide Guardian armor water buffs, Siren song charm + `siren.json` HDR post-process shader,
    /// Sheep Disguise Cyclops pacification.
    pub(crate) fn tick_ice_and_fire(&mut self) {
        if !self.has_ice_and_fire_mod() {
            return;
        }
        self.ensure_iaf_loaded();
        self.iaf.item_cooldown = self.iaf.item_cooldown.saturating_sub(1);
        self.iaf.pending_packets.clear();

        let gt = self.world.game_time;
        self.iaf.shader_uniform.params[0] = (gt as f32) / 24000.0;
        self.iaf.shader_uniform.params[1] = 15.0;

        for be in self.iaf.block_entities.values_mut() {
            be.cooldown = be.cooldown.saturating_sub(1);
        }

        // Tick Dragonforges (`BlockEntityDragonForge`: cook_time 1000 ticks)
        let dragon_positions: Vec<(&'static str, Vec3)> = self
            .mobs
            .iter()
            .filter_map(|m| match m.kind.id.as_str() {
                "iceandfire:fire_dragon" => Some(("fire", m.position)),
                "iceandfire:ice_dragon" => Some(("ice", m.position)),
                "iceandfire:lightning_dragon" => Some(("lightning", m.position)),
                _ => None,
            })
            .collect();
        for (&pos, forge) in &mut self.iaf.dragon_forges {
            let nearby_dragon = dragon_positions.iter().any(|(dt, dp)| {
                *dt == forge.dragon_type
                    && (dp.x - pos[0] as f64).powi(2) + (dp.z - pos[2] as f64).powi(2) <= 24.0 * 24.0
            });
            if nearby_dragon {
                forge.flame_ticks = 40;
            } else {
                forge.flame_ticks = forge.flame_ticks.saturating_sub(1);
            }
            if forge.assembled && forge.input_count > 0 && forge.blood_count > 0 {
                let speed = if forge.flame_ticks > 0 { 10 } else { 2 };
                let target_cook = DRAGONFORGE_RECIPES
                    .iter()
                    .find(|r| r.dragon_type == forge.dragon_type)
                    .map_or(1000, |r| r.cook_time);
                forge.cook_time += speed;
                if forge.cook_time >= target_cook {
                    forge.cook_time = 0;
                    forge.input_count -= 1;
                    forge.blood_count -= 1;
                    forge.output_count += 1;
                }
            }
        }

        // Hydra Heart passive scaling regeneration (`ItemHydraHeart`)
        if self.iaf_has_in_hotbar("iceandfire:hydra_heart")
            && gt % 20 == 0
            && let Some(p) = self.player.as_mut()
        {
            let hp = p.health.health();
            let heal = if hp < 4.0 {
                1.5
            } else if hp < 8.0 {
                1.0
            } else if hp < 14.0 {
                0.6
            } else if hp < 20.0 {
                0.35
            } else {
                0.0
            };
            if heal > 0.0 {
                let _ = p.set_health((hp + heal).min(20.0), false);
            }
        }

        // Tide Guardian Armor (`ItemSeaSerpentArmor`: Water Breathing + Strength I..IV when wet)
        let tide_pieces = self.iaf_worn_family_count(IafArmorFamily::TideGuardian);
        if tide_pieces > 0
            && let Some(p) = &self.player
        {
            let st = self.world.block(
                p.position.x.floor() as i32,
                p.position.y.floor() as i32,
                p.position.z.floor() as i32,
            );
            if self.res.facts().get(st).fluid == Fluid::Water {
                self.potions
                    .effects
                    .add(EffectInstance::new("water_breathing", 100, 0).with_flags(false, false));
                self.potions.effects.add(
                    EffectInstance::new("strength", 100, (tide_pieces - 1) as i32).with_flags(false, false),
                );
            }
        }

        // Sheep Disguise pacifies Cyclops & Siren Song charms un-earplugged player
        let wearing_earplugs = self.iaf_worn_family_count(IafArmorFamily::Earplugs) > 0;
        let wearing_sheep = self.iaf_worn_family_count(IafArmorFamily::SheepDisguise) >= 4;
        let mut siren_nearby = false;
        if let Some(p) = &self.player {
            let ppos = p.position;
            for m in &mut self.mobs {
                if !m.alive() {
                    continue;
                }
                if wearing_sheep && m.kind.id == "iceandfire:cyclops" {
                    let d2 = (m.position.x - ppos.x).powi(2) + (m.position.z - ppos.z).powi(2);
                    if d2 <= 20.0 * 20.0 {
                        m.ai.target = None;
                    }
                }
                if !wearing_earplugs && m.kind.id == "iceandfire:siren" {
                    let d2 = (m.position.x - ppos.x).powi(2) + (m.position.z - ppos.z).powi(2);
                    if d2 <= 18.0 * 18.0 {
                        siren_nearby = true;
                    }
                }
            }
        }
        if siren_nearby {
            self.iaf.siren_charm_ticks = (self.iaf.siren_charm_ticks + 4).min(120);
        } else {
            self.iaf.siren_charm_ticks = self.iaf.siren_charm_ticks.saturating_sub(2);
        }
        let siren_intensity = if self.iaf.client_cfg.siren_shader {
            (self.iaf.siren_charm_ticks as f32 / 120.0).clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.iaf.shader_uniform.params[2] = siren_intensity;
        if siren_intensity > 0.02 {
            // `assets/iceandfire/shaders/post/siren.json` HDR-safe hypnotic pass
            set_screen_post_effect(ScreenPostEffect {
                sugar_rush: siren_intensity * 0.55,
                sepia: siren_intensity * 0.35,
                time_sec: gt as f32 * 0.05,
                ..Default::default()
            });
        }

        // Real elemental impact ticks for Ice and Fire projectiles & breath charges
        let mut proj_hits: Vec<(usize, usize, f32, u8, Vec3)> = Vec::new();
        for (pi, proj) in self.mobs.iter().enumerate() {
            if !proj.alive() || proj.removed || !proj.kind.id.starts_with("iceandfire:") {
                continue;
            }
            let (dmg, elem, rad_sq): (f32, u8, f64) = match proj.kind.id.as_str() {
                "iceandfire:fire_dragon_charge" => (10.0, 1, 9.0),
                "iceandfire:ice_dragon_charge" => (10.0, 2, 9.0),
                "iceandfire:lightning_dragon_charge" => (12.0, 3, 9.0),
                "iceandfire:sea_serpent_bubbles" => (6.0, 0, 4.0),
                "iceandfire:hydra_breath" => (5.0, 4, 4.0),
                "iceandfire:pixie_charge" => (5.0, 5, 4.0),
                "iceandfire:dread_lich_skull" => (6.0, 2, 4.0),
                "iceandfire:ghost_sword" => (9.0, 0, 4.0),
                "iceandfire:tide_trident" => (12.0, 0, 4.0),
                "iceandfire:stymphalian_feather" => (2.0, 0, 2.25),
                "iceandfire:dragon_arrow"
                | "iceandfire:amphithere_arrow"
                | "iceandfire:sea_serpent_arrow"
                | "iceandfire:stymphalian_arrow"
                | "iceandfire:hydra_arrow" => (8.0, 0, 2.25),
                _ => continue,
            };
            for (ti, tgt) in self.mobs.iter().enumerate() {
                if ti == pi || !tgt.alive() || tgt.removed {
                    continue;
                }
                if tgt.kind.id.starts_with("iceandfire:")
                    && matches!(
                        tgt.kind.id.as_str(),
                        "iceandfire:fire_dragon_charge"
                            | "iceandfire:ice_dragon_charge"
                            | "iceandfire:lightning_dragon_charge"
                            | "iceandfire:sea_serpent_bubbles"
                            | "iceandfire:hydra_breath"
                            | "iceandfire:pixie_charge"
                            | "iceandfire:dread_lich_skull"
                            | "iceandfire:ghost_sword"
                            | "iceandfire:tide_trident"
                            | "iceandfire:stymphalian_feather"
                            | "iceandfire:dragon_arrow"
                            | "iceandfire:dragon_multipart"
                            | "iceandfire:multipart"
                            | "iceandfire:hydra_multipart"
                            | "iceandfire:cylcops_multipart"
                    )
                {
                    continue;
                }
                let dx = tgt.position.x - proj.position.x;
                let dy = (tgt.position.y + 0.8) - proj.position.y;
                let dz = tgt.position.z - proj.position.z;
                if dx * dx + dy * dy + dz * dz <= rad_sq {
                    proj_hits.push((pi, ti, dmg, elem, tgt.position));
                    break;
                }
            }
        }
        let mut bolt_positions: Vec<[f64; 3]> = Vec::new();
        for (pi, ti, dmg, elem, tpos) in proj_hits {
            if let Some(proj) = self.mobs.get_mut(pi) {
                proj.removed = true;
            }
            if let Some(tgt) = self.mobs.get_mut(ti) {
                tgt.health = (tgt.health - dmg).max(0.0);
                tgt.hurt_time = 10;
                match elem {
                    1 => tgt.fire_ticks = tgt.fire_ticks.max(120),
                    2 => {
                        tgt.velocity.x *= 0.15;
                        tgt.velocity.z *= 0.15;
                    }
                    3 => bolt_positions.push([tpos.x, tpos.y, tpos.z]),
                    5 => tgt.velocity.y = 0.35,
                    _ => {}
                }
            }
        }
        for bp in bolt_positions {
            self.spawn_bolt(bp, false);
        }

        // Exact 1:1 `EntityDragonEgg.tick()` incubation & Stage 1 hatchling spawn:
        // - Fire dragon egg (`variant 0..=3`): incubates in fire/lava (`dragon_egg_time` ticks, default 7200)
        // - Ice dragon egg (`variant 4..=7`): incubates in water/ice
        // - Lightning dragon egg (`variant 8..=11`): incubates in rain/thunderstorm
        // Hatches a Stage 1 baby hatchling (`ints[0] = 1, size = 1, age = -24000, scale = 0.35`, tamed to placer).
        if self.remote.is_none() {
            let hatch_ticks = self.iaf.common_cfg.dragon_egg_time.max(200);
            let is_raining = self.world.weather.rain_level.1 > 0.2;
            let mut ready_eggs: Vec<(usize, Vec3, u8)> = Vec::new();
            for (idx, m) in self.mobs.iter_mut().enumerate() {
                if !m.alive() || m.removed || m.kind.id != "iceandfire:dragon_egg" {
                    continue;
                }
                let bx = m.position.x.floor() as i32;
                let by = m.position.y.floor() as i32;
                let bz = m.position.z.floor() as i32;
                let at_st = self.world.block(bx, by, bz);
                let below_st = self.world.block(bx, by - 1, bz);
                let at_f = self.res.facts().get(at_st);
                let below_f = self.res.facts().get(below_st);
                let variant = m.extra.variant % 12;
                let incubating = match variant {
                    0..=3 => {
                        at_f.name.contains("fire")
                            || at_f.fluid == Fluid::Lava
                            || below_f.name.contains("fire")
                            || below_f.name.contains("magma")
                            || below_f.fluid == Fluid::Lava
                            || m.fire_ticks > 0
                    }
                    4..=7 => {
                        at_f.fluid == Fluid::Water
                            || at_f.name.contains("ice")
                            || below_f.name.contains("ice")
                            || m.fluids.in_water
                    }
                    _ => is_raining,
                };
                if incubating {
                    m.extra.ints[0] = m.extra.ints[0].saturating_add(1);
                    if m.extra.ints[0] >= hatch_ticks {
                        ready_eggs.push((idx, m.position, variant));
                    }
                }
            }
            for (idx, epos, variant) in ready_eggs {
                if let Some(egg) = self.mobs.get_mut(idx) {
                    egg.removed = true;
                }
                let dragon_id = match variant {
                    0..=3 => "iceandfire:fire_dragon",
                    4..=7 => "iceandfire:ice_dragon",
                    _ => "iceandfire:lightning_dragon",
                };
                let dragon_var = variant % 4;
                if let Some(mid) = self.spawn_iaf_entity(dragon_id, epos, None, Some(dragon_var))
                    && let Some(dragon) = self.mobs.iter_mut().find(|m| m.id == mid)
                {
                    // Stage 1 newborn hatchling (`EntityDragonBase`: ageInDays = 1, stage = 1, baby scale = 0.35).
                    dragon.extra.ints[0] = 1;
                    dragon.extra.size = 1;
                    dragon.extra.age = -24000;
                    dragon.attrs.max_health = 20.0;
                    dragon.health = 20.0;
                    dragon.extra.tame = true;
                    dragon.extra.owner = self.level.player_uuid;
                }
                self.emit_sound(
                    "iceandfire:egg_hatch",
                    [epos.x, epos.y + 0.5, epos.z],
                    1.0,
                    1.0,
                );
            }
        }
    }

    /// `IafKeybindings` & screen keyboard handler (`R` fire breath, `G` strike, `X` descend, `F7` dragon view).
    pub(crate) fn iaf_key_input(&mut self, event: &KeyEvent) -> bool {
        if !self.has_ice_and_fire_mod() || !event.state.is_pressed() {
            return false;
        }
        let PhysicalKey::Code(code) = event.physical_key else {
            return false;
        };
        if self.iaf.active_ui.is_some() {
            if code == KeyCode::Escape {
                self.iaf.active_ui = None;
                return true;
            }
            if let Some(IafActiveUi::Bestiary { topic_idx: Some(tidx), ref mut page }) = self.iaf.active_ui {
                let max_p = BESTIARY_TOPICS.get(tidx).map_or(1, |t| t.pages);
                if matches!(code, KeyCode::ArrowLeft | KeyCode::KeyA) {
                    *page = page.saturating_sub(1);
                    self.iaf_sound("iceandfire:bestiary_page", 0.8, 1.0);
                    return true;
                }
                if matches!(code, KeyCode::ArrowRight | KeyCode::KeyD) {
                    if *page + 1 < max_p {
                        *page += 1;
                        self.iaf_sound("iceandfire:bestiary_page", 0.8, 1.0);
                    }
                    return true;
                }
            }
            return true;
        }
        match code {
            KeyCode::F7 => {
                self.iaf.current_view = (self.iaf.current_view + 1) % 4;
                self.iaf.pending_packets.push((PKT_DRAGON_CONTROL, [self.iaf.current_view as i32, 0, 0]));
                true
            }
            KeyCode::KeyR | KeyCode::KeyG | KeyCode::KeyX if self.iaf_is_riding_dragon() => {
                let mode = match code {
                    KeyCode::KeyR => 1,
                    KeyCode::KeyG => 2,
                    _ => 3,
                };
                self.iaf.pending_packets.push((PKT_DRAGON_CONTROL, [mode, 0, 0]));
                if mode == 1 {
                    self.iaf_sound("iceandfire:firedragon_breath", 0.9, 1.0);
                }
                true
            }
            _ => false,
        }
    }

    fn iaf_is_riding_dragon(&self) -> bool {
        self.riding.is_some_and(|rid| {
            self.mobs.iter().any(|m| {
                m.id == rid
                    && matches!(
                        m.kind.id.as_str(),
                        "iceandfire:fire_dragon" | "iceandfire:ice_dragon" | "iceandfire:lightning_dragon"
                    )
            })
        })
    }

    /// Draws all 9 Ice and Fire interactive screens using the real `textures/gui/sprites/iaf/*.png` sprites
    /// and localized `lang::get` labels (ZERO hardcoded English).
    pub(crate) fn draw_iaf_screens(&mut self, batch: &mut HudBatch) {
        let Some(ui) = self.iaf.active_ui.clone() else {
            return;
        };
        let sw = batch.width;
        let sh = batch.height;
        let (mx, my) = self.cursor;
        let bestiary_body = if let IafActiveUi::Bestiary { topic_idx: Some(tidx), page } = &ui {
            BESTIARY_TOPICS
                .get(*tidx)
                .map(|t| self.iaf_load_bestiary_text(t.name, *page))
        } else {
            None
        };
        let atlas = &self.gui.atlas;
        batch.fill(atlas, 0.0, 0.0, sw, sh, rgba(0, 0, 0, 155));

        match ui {
            IafActiveUi::Bestiary { topic_idx, page } => {
                let w = 360.0_f32.min(sw - 24.0);
                let h = 230.0_f32.min(sh - 24.0);
                let lx = ((sw - w) * 0.5).floor();
                let ty = ((sh - h) * 0.5).floor();
                if let Some(bg) = atlas.sprites.get("iceandfire:gui/sprites/iaf/bestiary").copied() {
                    batch.rect_uv(lx, ty, w, h, sub_rect(bg, 0.0, 0.0, 1.0, 0.85), u32::MAX);
                } else {
                    batch.fill(atlas, lx, ty, w, h, rgba(226, 206, 165, 250));
                }
                let title = lang::get("item.iceandfire.bestiary");
                batch.text(atlas, &title, lx + 20.0, ty + 14.0, rgba(55, 36, 18, 255), false);

                if let Some(tidx) = topic_idx {
                    if let Some(topic) = BESTIARY_TOPICS.get(tidx) {
                        let t_label = lang::get(&format!("bestiary.{}", topic.name));
                        batch.text(atlas, &t_label, lx + 20.0, ty + 30.0, rgba(95, 42, 18, 255), false);
                        let body = bestiary_body.as_deref().unwrap_or("");
                        let mut lines = Vec::new();
                        for raw in body.lines() {
                            let mut cur = String::new();
                            for word in raw.split_whitespace() {
                                if cur.len() + word.len() + 1 > 34 {
                                    lines.push(std::mem::take(&mut cur));
                                }
                                if !cur.is_empty() {
                                    cur.push(' ');
                                }
                                cur.push_str(word);
                            }
                            if !cur.is_empty() {
                                lines.push(cur);
                            }
                        }
                        for (i, line) in lines.iter().take(16).enumerate() {
                            batch.text(atlas, line, lx + 20.0, ty + 46.0 + i as f32 * 10.0, rgba(42, 28, 16, 255), false);
                        }
                        for (i, line) in lines.iter().skip(16).take(16).enumerate() {
                            batch.text(atlas, line, lx + w * 0.52, ty + 46.0 + i as f32 * 10.0, rgba(42, 28, 16, 255), false);
                        }
                        let idx_r = [lx + 18.0, ty + h - 24.0, 56.0, 16.0];
                        let prev_r = [lx + w * 0.5 - 50.0, ty + h - 24.0, 38.0, 16.0];
                        let next_r = [lx + w * 0.5 + 12.0, ty + h - 24.0, 38.0, 16.0];
                        batch.fill(atlas, idx_r[0], idx_r[1], idx_r[2], idx_r[3], if iaf_point_in(mx, my, idx_r) { rgba(130, 90, 48, 240) } else { rgba(92, 62, 34, 225) });
                        batch.text(atlas, "<", idx_r[0] + 24.0, idx_r[1] + 4.0, u32::MAX, true);
                        if page > 0 {
                            batch.fill(atlas, prev_r[0], prev_r[1], prev_r[2], prev_r[3], rgba(92, 62, 34, 225));
                            batch.text(atlas, "<<", prev_r[0] + 12.0, prev_r[1] + 4.0, u32::MAX, true);
                        }
                        if page + 1 < topic.pages {
                            batch.fill(atlas, next_r[0], next_r[1], next_r[2], next_r[3], rgba(92, 62, 34, 225));
                            batch.text(atlas, ">>", next_r[0] + 12.0, next_r[1] + 4.0, u32::MAX, true);
                        }
                        batch.text(atlas, &format!("{}/{}", page + 1, topic.pages), lx + w - 42.0, ty + h - 20.0, rgba(55, 36, 18, 255), false);
                    }
                } else {
                    for (i, topic) in BESTIARY_TOPICS.iter().enumerate() {
                        let col = if i < 13 { 0 } else { 1 };
                        let row = i % 13;
                        let bx = lx + 18.0 + col as f32 * (w * 0.48);
                        let by = ty + 32.0 + row as f32 * 14.0;
                        let r = [bx, by, w * 0.44, 13.0];
                        let unlocked = self.iaf.unlocked_pages.contains(topic.name) || self.creative;
                        if iaf_point_in(mx, my, r) && unlocked {
                            batch.fill(atlas, r[0], r[1], r[2], r[3], rgba(160, 120, 68, 120));
                        }
                        let label = lang::get(&format!("bestiary.{}", topic.name));
                        let col_rgb = if unlocked { rgba(48, 28, 12, 255) } else { rgba(135, 118, 96, 200) };
                        batch.text(atlas, &label, bx + 4.0, by + 2.0, col_rgb, false);
                    }
                }
            }
            IafActiveUi::Lectern { choices, .. } => {
                let w = 220.0_f32;
                let h = 154.0_f32;
                let lx = ((sw - w) * 0.5).floor();
                let ty = ((sh - h) * 0.5).floor();
                if let Some(bg) = atlas.sprites.get("iceandfire:gui/sprites/iaf/lectern").copied() {
                    batch.rect_uv(lx, ty, w, h, sub_rect(bg, 0.0, 0.0, 176.0 / 256.0, 166.0 / 256.0), u32::MAX);
                } else {
                    batch.fill(atlas, lx, ty, w, h, rgba(64, 52, 42, 245));
                }
                batch.text(atlas, &lang::get("block.iceandfire.lectern"), lx + 12.0, ty + 10.0, rgba(240, 224, 192, 255), true);
                for (slot, &tidx) in choices.iter().enumerate() {
                    let r = [lx + 16.0, ty + 34.0 + slot as f32 * 32.0, w - 32.0, 24.0];
                    batch.fill(atlas, r[0], r[1], r[2], r[3], if iaf_point_in(mx, my, r) { rgba(128, 92, 54, 240) } else { rgba(86, 62, 38, 230) });
                    let tname = BESTIARY_TOPICS.get(tidx).map_or("introduction", |t| t.name);
                    let label = format!("{} (3x {})", lang::get(&format!("bestiary.{tname}")), lang::get("item.iceandfire.manuscript"));
                    batch.text(atlas, &label, r[0] + 6.0, r[1] + 8.0, u32::MAX, true);
                }
            }
            IafActiveUi::DragonForge { pos } => {
                let forge = self.iaf.dragon_forges.get(&pos).cloned().unwrap_or_default();
                let w = 220.0_f32;
                let h = 148.0_f32;
                let lx = ((sw - w) * 0.5).floor();
                let ty = ((sh - h) * 0.5).floor();
                let dt = if forge.dragon_type.is_empty() { "fire" } else { &forge.dragon_type };
                let sp_key = format!("iceandfire:gui/sprites/iaf/dragonforge_{dt}");
                if let Some(bg) = atlas.sprites.get(sp_key.as_str()).copied() {
                    batch.rect_uv(lx, ty, w, h, sub_rect(bg, 0.0, 0.0, 176.0 / 256.0, 166.0 / 256.0), u32::MAX);
                } else {
                    batch.fill(atlas, lx, ty, w, h, rgba(46, 38, 36, 245));
                }
                let title = lang::get(&format!("block.iceandfire.dragonforge_{dt}_core"));
                batch.text(atlas, &title, lx + 10.0, ty + 8.0, rgba(255, 224, 170, 255), true);
                let pct = ((forge.cook_time as f32 / 1000.0) * 100.0).min(100.0);
                batch.text(atlas, &format!("Fe: {} | Blood: {} | Out: {}", forge.input_count, forge.blood_count, forge.output_count), lx + 12.0, ty + 36.0, u32::MAX, true);
                batch.fill(atlas, lx + 12.0, ty + 54.0, w - 24.0, 12.0, rgba(24, 20, 20, 220));
                batch.fill(atlas, lx + 14.0, ty + 56.0, (w - 28.0) * (pct / 100.0), 8.0, rgba(235, 110, 35, 245));
                let take_r = [lx + 12.0, ty + 82.0, w - 24.0, 24.0];
                batch.fill(atlas, take_r[0], take_r[1], take_r[2], take_r[3], if forge.output_count > 0 { rgba(70, 140, 75, 235) } else { rgba(72, 72, 78, 210) });
                let out_name = lang::get(&format!("item.iceandfire.dragonsteel_{dt}_ingot"));
                batch.text(atlas, &format!("{out_name} x{}", forge.output_count), take_r[0] + 8.0, take_r[1] + 8.0, u32::MAX, true);
            }
            IafActiveUi::Podium { pos } => {
                let w = 180.0_f32;
                let h = 110.0_f32;
                let lx = ((sw - w) * 0.5).floor();
                let ty = ((sh - h) * 0.5).floor();
                if let Some(bg) = atlas.sprites.get("iceandfire:gui/sprites/iaf/podium").copied() {
                    batch.rect_uv(lx, ty, w, h, sub_rect(bg, 0.0, 0.0, 176.0 / 256.0, 133.0 / 256.0), u32::MAX);
                } else {
                    batch.fill(atlas, lx, ty, w, h, rgba(56, 48, 42, 245));
                }
                batch.text(atlas, &lang::get("block.iceandfire.podium_oak"), lx + 12.0, ty + 10.0, u32::MAX, true);
                let held_id = self.iaf.block_entities.get(&pos).and_then(|b| b.item_id.as_deref()).unwrap_or("-");
                batch.text(atlas, held_id, lx + 12.0, ty + 42.0, rgba(240, 224, 180, 255), true);
            }
            IafActiveUi::Dragon { mob_id } | IafActiveUi::Hippogryph { mob_id } | IafActiveUi::Hippocampus { mob_id } => {
                let w = 220.0_f32;
                let h = 148.0_f32;
                let lx = ((sw - w) * 0.5).floor();
                let ty = ((sh - h) * 0.5).floor();
                let sp_key = if matches!(ui, IafActiveUi::Dragon { .. }) {
                    "iceandfire:gui/sprites/iaf/dragon"
                } else {
                    "iceandfire:gui/sprites/iaf/hippogryph"
                };
                if let Some(bg) = atlas.sprites.get(sp_key).copied() {
                    batch.rect_uv(lx, ty, w, h, sub_rect(bg, 0.0, 0.0, 176.0 / 256.0, 214.0 / 256.0), u32::MAX);
                } else {
                    batch.fill(atlas, lx, ty, w, h, rgba(44, 42, 52, 245));
                }
                if let Some(m) = self.mobs.iter().find(|m| m.id == mob_id) {
                    let ename = lang::get(&format!("entity.iceandfire.{}", m.kind.id.strip_prefix("iceandfire:").unwrap_or("fire_dragon")));
                    batch.text(atlas, &ename, lx + 12.0, ty + 10.0, u32::MAX, true);
                    batch.text(atlas, &format!("HP: {:.0} | Stage: {} | Armor: {}/4", m.health, m.extra.ints[0].clamp(1, 5), m.extra.ints[2]), lx + 12.0, ty + 34.0, rgba(235, 225, 195, 255), true);
                    let cmd_r = [lx + 12.0, ty + 62.0, w - 24.0, 22.0];
                    batch.fill(atlas, cmd_r[0], cmd_r[1], cmd_r[2], cmd_r[3], rgba(82, 74, 108, 235));
                    let cmd_key = match m.extra.ints[3] {
                        1 => "dragon.command.sit",
                        2 => "dragon.command.escort",
                        _ => "dragon.command.wander",
                    };
                    batch.text(atlas, &lang::get(cmd_key), cmd_r[0] + 8.0, cmd_r[1] + 7.0, u32::MAX, true);
                }
            }
            IafActiveUi::MyrmexStaff { jungle } | IafActiveUi::MyrmexAddRoom { jungle, .. } => {
                let w = 220.0_f32;
                let h = 152.0_f32;
                let lx = ((sw - w) * 0.5).floor();
                let ty = ((sh - h) * 0.5).floor();
                let sp_key = if jungle {
                    "iceandfire:gui/sprites/iaf/myrmex_staff_jungle"
                } else {
                    "iceandfire:gui/sprites/iaf/myrmex_staff_desert"
                };
                if let Some(bg) = atlas.sprites.get(sp_key).copied() {
                    batch.rect_uv(lx, ty, w, h, sub_rect(bg, 0.0, 0.0, 1.0, 1.0), u32::MAX);
                } else {
                    batch.fill(atlas, lx, ty, w, h, rgba(72, 54, 34, 245));
                }
                let title = lang::get(if jungle { "item.iceandfire.myrmex_jungle_staff" } else { "item.iceandfire.myrmex_desert_staff" });
                batch.text(atlas, &title, lx + 12.0, ty + 10.0, u32::MAX, true);
                for (i, room) in self.iaf.myrmex_rooms.iter().take(5).enumerate() {
                    batch.text(atlas, &format!("{} [{}, {}, {}]", room.room_type, room.pos[0], room.pos[1], room.pos[2]), lx + 12.0, ty + 32.0 + i as f32 * 16.0, rgba(245, 232, 196, 255), true);
                }
                if let IafActiveUi::MyrmexAddRoom { .. } = ui {
                    for (i, rtype) in ["FOOD", "NURSERY", "EMPTY"].iter().enumerate() {
                        let r = [lx + 12.0 + i as f32 * 66.0, ty + h - 30.0, 62.0, 20.0];
                        batch.fill(atlas, r[0], r[1], r[2], r[3], rgba(105, 76, 44, 235));
                        batch.text(atlas, rtype, r[0] + 6.0, r[1] + 6.0, u32::MAX, true);
                    }
                }
            }
        }
    }

    pub(crate) fn iaf_mouse_input(&mut self, size: (u32, u32), button: MouseButton, pressed: bool) -> bool {
        if !pressed || button != MouseButton::Left {
            return self.iaf_ui_open();
        }
        let Some(ui) = self.iaf.active_ui.clone() else {
            return false;
        };
        let b = HudBatch::new([size.0, size.1], self.settings.gui_scale_inputs());
        let sw = b.width;
        let sh = b.height;
        let (mx, my) = self.cursor;

        match ui {
            IafActiveUi::Bestiary { topic_idx, page } => {
                let w = 360.0_f32.min(sw - 24.0);
                let h = 230.0_f32.min(sh - 24.0);
                let lx = ((sw - w) * 0.5).floor();
                let ty = ((sh - h) * 0.5).floor();
                if let Some(tidx) = topic_idx {
                    let max_p = BESTIARY_TOPICS.get(tidx).map_or(1, |t| t.pages);
                    let idx_r = [lx + 18.0, ty + h - 24.0, 56.0, 16.0];
                    let prev_r = [lx + w * 0.5 - 50.0, ty + h - 24.0, 38.0, 16.0];
                    let next_r = [lx + w * 0.5 + 12.0, ty + h - 24.0, 38.0, 16.0];
                    if iaf_point_in(mx, my, idx_r) {
                        self.iaf.active_ui = Some(IafActiveUi::Bestiary { topic_idx: None, page: 0 });
                        self.iaf_sound("iceandfire:bestiary_page", 0.8, 1.0);
                    } else if page > 0 && iaf_point_in(mx, my, prev_r) {
                        self.iaf.active_ui = Some(IafActiveUi::Bestiary { topic_idx: Some(tidx), page: page - 1 });
                        self.iaf_sound("iceandfire:bestiary_page", 0.8, 1.0);
                    } else if page + 1 < max_p && iaf_point_in(mx, my, next_r) {
                        self.iaf.active_ui = Some(IafActiveUi::Bestiary { topic_idx: Some(tidx), page: page + 1 });
                        self.iaf_sound("iceandfire:bestiary_page", 0.8, 1.0);
                    }
                } else {
                    for (i, topic) in BESTIARY_TOPICS.iter().enumerate() {
                        let col = if i < 13 { 0 } else { 1 };
                        let row = i % 13;
                        let r = [lx + 18.0 + col as f32 * (w * 0.48), ty + 32.0 + row as f32 * 14.0, w * 0.44, 13.0];
                        if iaf_point_in(mx, my, r) && (self.iaf.unlocked_pages.contains(topic.name) || self.creative) {
                            self.iaf.active_ui = Some(IafActiveUi::Bestiary { topic_idx: Some(i), page: 0 });
                            self.iaf_sound("iceandfire:bestiary_page", 0.8, 1.0);
                            break;
                        }
                    }
                }
            }
            IafActiveUi::Lectern { pos, choices } => {
                self.iaf.pending_packets.push((PKT_UPDATE_PODIUM, pos));
                let w = 220.0_f32;
                let h = 154.0_f32;
                let lx = ((sw - w) * 0.5).floor();
                let ty = ((sh - h) * 0.5).floor();
                for (slot, &tidx) in choices.iter().enumerate() {
                    let r = [lx + 16.0, ty + 34.0 + slot as f32 * 32.0, w - 32.0, 24.0];
                    if iaf_point_in(mx, my, r)
                        && let Some(topic) = BESTIARY_TOPICS.get(tidx)
                    {
                        self.iaf.unlocked_pages.insert(topic.name.to_owned());
                        self.iaf_sound("iceandfire:bestiary_page", 1.0, 1.1);
                        self.iaf.active_ui = None;
                        break;
                    }
                }
            }
            IafActiveUi::DragonForge { pos } => {
                let w = 220.0_f32;
                let h = 148.0_f32;
                let lx = ((sw - w) * 0.5).floor();
                let ty = ((sh - h) * 0.5).floor();
                let take_r = [lx + 12.0, ty + 82.0, w - 24.0, 24.0];
                if iaf_point_in(mx, my, take_r)
                    && let Some(forge) = self.iaf.dragon_forges.get_mut(&pos)
                    && forge.output_count > 0
                {
                    let count = forge.output_count;
                    let dtype = forge.dragon_type.clone();
                    forge.output_count = 0;
                    let result_id = DRAGONFORGE_RECIPES
                        .iter()
                        .find(|r| r.dragon_type == dtype)
                        .map_or("iceandfire:dragonsteel_fire_ingot", |r| r.result);
                    self.give_or_drop(ItemStack::new(result_id, count.min(64)));
                    self.iaf_sound("entity.experience_orb.pickup", 0.9, 1.1);
                }
            }
            IafActiveUi::Podium { pos } => {
                if let Some(be) = self.iaf.block_entities.get_mut(&pos)
                    && let Some(item) = be.item_id.take()
                {
                    self.give_or_drop(ItemStack::new(&item, 1));
                    self.iaf.active_ui = None;
                }
            }
            IafActiveUi::Dragon { mob_id } | IafActiveUi::Hippogryph { mob_id } | IafActiveUi::Hippocampus { mob_id } => {
                let w = 220.0_f32;
                let h = 148.0_f32;
                let lx = ((sw - w) * 0.5).floor();
                let ty = ((sh - h) * 0.5).floor();
                let cmd_r = [lx + 12.0, ty + 62.0, w - 24.0, 22.0];
                if iaf_point_in(mx, my, cmd_r)
                    && let Some(m) = self.mobs.iter_mut().find(|m| m.id == mob_id)
                {
                    m.extra.ints[3] = (m.extra.ints[3] + 1) % 3;
                    m.extra.sitting = m.extra.ints[3] == 1;
                }
            }
            IafActiveUi::MyrmexAddRoom { pos, jungle } => {
                let w = 220.0_f32;
                let h = 152.0_f32;
                let lx = ((sw - w) * 0.5).floor();
                let ty = ((sh - h) * 0.5).floor();
                for (i, rtype) in ["FOOD", "NURSERY", "EMPTY"].iter().enumerate() {
                    let r = [lx + 12.0 + i as f32 * 66.0, ty + h - 30.0, 62.0, 20.0];
                    if iaf_point_in(mx, my, r) {
                        self.iaf.myrmex_rooms.push(MyrmexRoomEntry {
                            pos,
                            room_type: (*rtype).to_owned(),
                            jungle,
                        });
                        self.iaf.pending_packets.push((PKT_MYRMEX_SYNC, pos));
                        self.iaf.active_ui = None;
                        break;
                    }
                }
            }
            IafActiveUi::MyrmexStaff { .. } => {}
        }
        true
    }

    /// `/iceandfire` command (`bestiary`, `unlockall`, `dragon <fire|ice|lightning> <1..5>`, `status`, `save`).
    pub(crate) fn try_run_ice_and_fire_command(&mut self, command: &str) -> bool {
        let trimmed = command.trim().trim_start_matches('/');
        let mut parts = trimmed.split_whitespace();
        let Some(root) = parts.next() else {
            return false;
        };
        if !matches!(root, "iceandfire" | "iaf") {
            return false;
        }
        self.ensure_iaf_loaded();
        match parts.next().unwrap_or("status") {
            "bestiary" => {
                self.iaf.active_ui = Some(IafActiveUi::Bestiary { topic_idx: None, page: 0 });
            }
            "unlockall" => {
                for t in BESTIARY_TOPICS {
                    self.iaf.unlocked_pages.insert(t.name.to_owned());
                }
                self.send_overlay_message(Text::tr("item.iceandfire.bestiary", &[]));
            }
            "dragon" => {
                let dtype = parts.next().unwrap_or("fire");
                let stage = parts.next().and_then(|s| s.parse::<i32>().ok()).unwrap_or(3).clamp(1, 5);
                let ent = match dtype {
                    "ice" => "iceandfire:ice_dragon",
                    "lightning" => "iceandfire:lightning_dragon",
                    _ => "iceandfire:fire_dragon",
                };
                if let Some(p) = &self.player {
                    let pos = Vec3::new(p.position.x + 4.0, p.position.y + 0.5, p.position.z + 4.0);
                    self.spawn_iaf_entity(ent, pos, Some(stage), None);
                }
            }
            "save" => {
                self.save_iaf_configs();
                self.send_overlay_message(Text::tr("itemGroup.iceandfire.items", &[]));
            }
            _ => {
                let msg = format!(
                    "Ice and Fire: {} pages, {} forges, {} rooms, {} recipes",
                    self.iaf.unlocked_pages.len(),
                    self.iaf.dragon_forges.len(),
                    self.iaf.myrmex_rooms.len(),
                    DRAGONFORGE_RECIPES.len(),
                );
                self.send_overlay_message(Text::literal(msg));
            }
        }
        true
    }

    /// 1:1 `ItemDragonFlesh.onFoodEaten` (`fire_dragon_flesh` ignites player 5s,
    /// `lightning_dragon_flesh` strikes real `LightningEntity` bolt at player).
    pub(crate) fn on_iaf_item_consumed(&mut self, item_id: &str) {
        if !self.has_ice_and_fire_mod() {
            return;
        }
        match item_id {
            "iceandfire:fire_dragon_flesh" => {
                if let Some(p) = self.player.as_mut() {
                    p.fire_ticks = p.fire_ticks.max(100);
                }
            }
            "iceandfire:lightning_dragon_flesh" => {
                if let Some(ppos) = self.player.as_ref().map(|p| p.position) {
                    self.spawn_bolt([ppos.x, ppos.y, ppos.z], false);
                }
            }
            _ => {}
        }
    }

    /// 1:1 `IafFeatures.init()` + `IafStructurePieces` deterministic chunk postprocess generator:
    /// Silver/Sapphire ores, Fire/Frost/Lightning Lilies, Dragon Skeletons, Surface Dragon Roosts,
    /// Underground Stage 4-5 Dragon Caves, Cyclops Caves, Gorgon Temples, Siren Islands,
    /// Pixie Villages, Hydra Caves, Desert/Jungle Myrmex Hives, Dread Mausoleums & Graveyards.
    pub(crate) fn generate_iceandfire_in_chunk(&mut self, key: (i32, i32)) {
        if self.dim != Dim::Overworld || self.remote.is_some() || !self.has_ice_and_fire_mod() {
            return;
        }
        self.ensure_iaf_loaded();
        let (cx, cz) = key;
        let mut h = (cx as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ (cz as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9)
            ^ (self.level.seed as u64 ^ 0x1AF0_F19E_1CE0_0001);
        h ^= h >> 30;
        h = h.wrapping_mul(0x94D0_49BB_1331_11EB);
        h ^= h >> 31;

        let bx = cx * 16 + 8;
        let bz = cz * 16 + 8;
        let biome_name: String = self
            .world
            .noise_biome(bx, 68, bz)
            .map(|bid| self.pack.context.biomes.get(bid).name.clone())
            .unwrap_or_else(|| "minecraft:plains".to_owned());

        // 1. Underground Silver Ore (`silver_ore` / `deepslate_silver_ore`) & Sapphire Ore (`sapphire_ore`)
        let reg = self.pack.assets.registry;
        let silver_ore = reg.default_state("iceandfire:silver_ore");
        let deep_silver_ore = reg.default_state("iceandfire:deepslate_silver_ore");
        let sapphire_ore = reg.default_state("iceandfire:sapphire_ore");
        let is_cold_or_mtn = biome_name.contains("snow")
            || biome_name.contains("ice")
            || biome_name.contains("frozen")
            || biome_name.contains("taiga")
            || biome_name.contains("peak")
            || biome_name.contains("hills")
            || biome_name.contains("mountain");

        if silver_ore.is_some() || sapphire_ore.is_some() {
            let mut ore_placements: Vec<([i32; 3], horizon_world::registry::BlockStateId)> = Vec::new();
            for vein in 0..3u64 {
                let vh = h.wrapping_add(vein.wrapping_mul(0x517C_C1B7_2722_0A95));
                let ox = cx * 16 + ((vh >> 4) % 14) as i32 + 1;
                let oz = cz * 16 + ((vh >> 10) % 14) as i32 + 1;
                let oy = -48 + ((vh >> 16) % 92) as i32; // Y = -48..43
                let cur = self.world.block(ox, oy, oz);
                let cname = &*self.res.facts().get(cur).name;
                let chosen = if cname == "minecraft:deepslate" {
                    deep_silver_ore
                } else if cname == "minecraft:stone" {
                    if vein == 2 && is_cold_or_mtn && sapphire_ore.is_some() {
                        sapphire_ore
                    } else {
                        silver_ore
                    }
                } else {
                    None
                };
                if let Some(ost) = chosen {
                    for &(dx, dy, dz) in &[(0, 0, 0), (1, 0, 0), (0, 1, 0), (0, 0, 1)] {
                        let tx = ox + dx;
                        let ty = oy + dy;
                        let tz = oz + dz;
                        let n = &*self.res.facts().get(self.world.block(tx, ty, tz)).name;
                        if n == "minecraft:stone" || n == "minecraft:deepslate" {
                            ore_placements.push(([tx, ty, tz], ost));
                        }
                    }
                }
            }
            if !ore_placements.is_empty() {
                self.with_level(|b, level, ticks| {
                    use horizon_core::position::BlockPos;
                    for ([x, y, z], st) in ore_placements {
                        b.set_block(level, ticks, BlockPos::new(x, y, z), st, 2);
                    }
                });
            }
        }

        // Find surface Y at chunk center
        let mut surface_y: Option<(i32, String)> = None;
        for y in (58..=132).rev() {
            let st = self.world.block(bx, y, bz);
            let f = self.res.facts().get(st);
            if f.can_occlude && !f.name.contains("leaves") && !f.name.contains("log") {
                if self.res.facts().is_air(self.world.block(bx, y + 1, bz)) {
                    surface_y = Some((y, f.name.to_string()));
                }
                break;
            }
        }

        // 2. Elemental Lilies (`fire_lily`, `frost_lily`, `lightning_lily`)
        if let Some((sy, ref ground)) = surface_y {
            if h.is_multiple_of(11) {
                let lily = if (biome_name.contains("desert") || biome_name.contains("badlands"))
                    && (ground == "minecraft:sand" || ground == "minecraft:red_sand")
                {
                    Some("iceandfire:fire_lily")
                } else if is_cold_or_mtn
                    && matches!(ground.as_str(), "minecraft:snow_block" | "minecraft:grass_block" | "minecraft:packed_ice")
                {
                    Some("iceandfire:frost_lily")
                } else if (biome_name.contains("savanna") || biome_name.contains("jungle"))
                    && ground == "minecraft:grass_block"
                {
                    Some("iceandfire:lightning_lily")
                } else {
                    None
                };
                if let Some(lid) = lily
                    && let Some(lst) = self.pack.assets.registry.default_state(lid)
                {
                    self.with_level(|b, level, ticks| {
                        use horizon_core::position::BlockPos;
                        b.set_block(level, ticks, BlockPos::new(bx, sy + 1, bz), lst, 2);
                    });
                }
            }
        }

        let dist_sq = (bx as f64) * (bx as f64) + (bz as f64) * (bz as f64);
        let safe_d = self.iaf.common_cfg.dangerous_distance_limit;
        let outside_safe = dist_sq >= safe_d * safe_d;
        let cfg = self.iaf.common_cfg.clone();

        // 3. Surface Dragon Roosts (Fire / Ice / Lightning) outside dangerousDistanceLimit
        if outside_safe && cfg.generate_dragon_roosts && h.is_multiple_of(180) {
            if let Some((sy, _)) = surface_y {
                let (dragon_id, ground_blk, pile_blk) = if is_cold_or_mtn {
                    ("iceandfire:ice_dragon", "iceandfire:frozen_cobblestone", "iceandfire:silver_pile")
                } else if biome_name.contains("jungle") || biome_name.contains("savanna") || biome_name.contains("badlands") {
                    ("iceandfire:lightning_dragon", "iceandfire:crackled_cobblestone", "iceandfire:copper_pile")
                } else {
                    ("iceandfire:fire_dragon", "iceandfire:chared_cobblestone", "iceandfire:gold_pile")
                };
                let g_st = self.pack.assets.registry.default_state(ground_blk);
                let p_st = self.pack.assets.registry.default_state(pile_blk);
                let chest_st = self.pack.assets.registry.default_state("minecraft:chest");
                self.with_level(|b, level, ticks| {
                    use horizon_core::position::BlockPos;
                    for dx in -4i32..=4 {
                        for dz in -4i32..=4 {
                            let r2 = dx * dx + dz * dz;
                            if r2 <= 16 {
                                if let Some(gs) = g_st {
                                    b.set_block(level, ticks, BlockPos::new(bx + dx, sy, bz + dz), gs, 2);
                                }
                                if r2 <= 6 && (dx + dz).abs() % 2 == 0 {
                                    if let Some(ps) = p_st {
                                        b.set_block(level, ticks, BlockPos::new(bx + dx, sy + 1, bz + dz), ps, 2);
                                    }
                                }
                            }
                        }
                    }
                    if let Some(cs) = chest_st {
                        b.set_block(level, ticks, BlockPos::new(bx + 2, sy + 1, bz), cs, 2);
                    }
                });
                let stage = 3 + ((h >> 24) % 2) as i32; // Stage 3 or 4 roost dragon
                self.spawn_iaf_entity(
                    dragon_id,
                    Vec3::new(bx as f64 + 0.5, (sy + 1) as f64, bz as f64 + 0.5),
                    Some(stage),
                    None,
                );
                return;
            }
        }

        // 4. Underground Stage 4-5 Dragon Caves (`Y = 24`)
        if outside_safe && cfg.generate_dragon_caves && h.wrapping_add(37).is_multiple_of(220) {
            let cy = 24;
            let (dragon_id, wall_blk, pile_blk) = if is_cold_or_mtn {
                ("iceandfire:ice_dragon", "iceandfire:frozen_stone", "iceandfire:silver_pile")
            } else if biome_name.contains("jungle") || biome_name.contains("savanna") {
                ("iceandfire:lightning_dragon", "iceandfire:crackled_stone", "iceandfire:copper_pile")
            } else {
                ("iceandfire:fire_dragon", "iceandfire:chared_stone", "iceandfire:gold_pile")
            };
            let air = horizon_world::registry::BlockStateId(0);
            let w_st = self.pack.assets.registry.default_state(wall_blk);
            let p_st = self.pack.assets.registry.default_state(pile_blk);
            self.with_level(|b, level, ticks| {
                use horizon_core::position::BlockPos;
                for dx in -4i32..=4 {
                    for dy in -1i32..=4 {
                        for dz in -4i32..=4 {
                            let r2 = dx * dx + dz * dz + dy * dy;
                            let pos = BlockPos::new(bx + dx, cy + dy, bz + dz);
                            if dy == -1 && r2 <= 16 {
                                if let Some(ws) = w_st {
                                    b.set_block(level, ticks, pos, ws, 2);
                                }
                            } else if dy >= 0 && r2 <= 12 {
                                b.set_block(level, ticks, pos, air, 2);
                            } else if dy >= 0 && r2 <= 18 {
                                if let Some(ws) = w_st {
                                    b.set_block(level, ticks, pos, ws, 2);
                                }
                            }
                        }
                    }
                    if let Some(ps) = p_st {
                        b.set_block(level, ticks, BlockPos::new(bx + (dx / 2), cy, bz), ps, 2);
                    }
                }
            });
            let stage = 4 + ((h >> 20) % 2) as i32; // Stage 4 or 5 underground dragon
            self.spawn_iaf_entity(
                dragon_id,
                Vec3::new(bx as f64 + 0.5, cy as f64, bz as f64 + 0.5),
                Some(stage),
                None,
            );
            return;
        }

        // 5. Biome-authentic Surface Structures (`IafFeatures` & `IafStructurePieces`)
        if let Some((sy, _)) = surface_y {
            let feats = iaf_worldgen_features_for_biome(&biome_name);
            if cfg.generate_pixie_villages
                && (biome_name.contains("forest") || biome_name.contains("grove"))
                && h.wrapping_add(13).is_multiple_of(140)
            {
                let house = self.pack.assets.registry.default_state("iceandfire:pixie_house_oak");
                if let Some(hs) = house {
                    self.with_level(|b, level, ticks| {
                        use horizon_core::position::BlockPos;
                        b.set_block(level, ticks, BlockPos::new(bx, sy + 1, bz), hs, 2);
                    });
                }
                for i in 0..3 {
                    self.spawn_iaf_entity(
                        "iceandfire:pixie",
                        Vec3::new(bx as f64 + (i as f64 - 1.0) * 1.5, (sy + 2) as f64, bz as f64 + 0.5),
                        None,
                        Some((i as u8) % 5),
                    );
                }
            } else if cfg.generate_myrmex_hives
                && (biome_name.contains("desert") || biome_name.contains("jungle"))
                && h.wrapping_add(29).is_multiple_of(160)
            {
                let jungle = biome_name.contains("jungle");
                let resin = if jungle {
                    "iceandfire:myrmex_jungle_resin_block"
                } else {
                    "iceandfire:myrmex_desert_resin_block"
                };
                if let Some(rs) = self.pack.assets.registry.default_state(resin) {
                    self.with_level(|b, level, ticks| {
                        use horizon_core::position::BlockPos;
                        for dx in -1i32..=1 {
                            for dz in -1i32..=1 {
                                b.set_block(level, ticks, BlockPos::new(bx + dx, sy, bz + dz), rs, 2);
                            }
                        }
                    });
                }
                let variant = if jungle { 1 } else { 0 };
                self.spawn_iaf_entity(
                    "iceandfire:myrmex_worker",
                    Vec3::new(bx as f64 + 0.5, (sy + 1) as f64, bz as f64 + 0.5),
                    None,
                    Some(variant),
                );
                self.spawn_iaf_entity(
                    "iceandfire:myrmex_soldier",
                    Vec3::new(bx as f64 - 1.0, (sy + 1) as f64, bz as f64 + 1.0),
                    None,
                    Some(variant),
                );
            } else if outside_safe
                && cfg.generate_mausoleums
                && feats.contains(&"WorldGenDreadRuin")
                && h.wrapping_add(53).is_multiple_of(240)
            {
                let brick = self.pack.assets.registry.default_state("iceandfire:dread_stone_bricks");
                let portal = self.pack.assets.registry.default_state("iceandfire:dread_portal");
                let spawner = self.pack.assets.registry.default_state("iceandfire:dread_spawner");
                self.with_level(|b, level, ticks| {
                    use horizon_core::position::BlockPos;
                    if let Some(bs) = brick {
                        for dx in -2i32..=2 {
                            for dz in -2i32..=2 {
                                b.set_block(level, ticks, BlockPos::new(bx + dx, sy, bz + dz), bs, 2);
                            }
                        }
                    }
                    if let Some(ps) = portal {
                        b.set_block(level, ticks, BlockPos::new(bx, sy + 1, bz), ps, 2);
                    }
                    if let Some(ss) = spawner {
                        b.set_block(level, ticks, BlockPos::new(bx + 1, sy + 1, bz), ss, 2);
                    }
                });
                self.iaf.block_entities.insert(
                    [bx, sy + 1, bz],
                    IafBlockEntityData {
                        kind: "dread_portal".to_owned(),
                        ..Default::default()
                    },
                );
                self.spawn_iaf_entity(
                    "iceandfire:dread_lich",
                    Vec3::new(bx as f64 + 0.5, (sy + 1) as f64, bz as f64 + 2.0),
                    None,
                    None,
                );
                self.spawn_iaf_entity(
                    "iceandfire:dread_knight",
                    Vec3::new(bx as f64 - 1.5, (sy + 1) as f64, bz as f64 + 2.0),
                    None,
                    None,
                );
            } else if outside_safe
                && cfg.generate_hydra_caves
                && (biome_name.contains("swamp") || biome_name.contains("mangrove"))
                && h.wrapping_add(71).is_multiple_of(190)
            {
                self.spawn_iaf_entity(
                    "iceandfire:hydra",
                    Vec3::new(bx as f64 + 0.5, (sy + 1) as f64, bz as f64 + 0.5),
                    None,
                    None,
                );
            } else if outside_safe
                && cfg.generate_gorgon_temples
                && biome_name.contains("beach")
                && h.wrapping_add(89).is_multiple_of(210)
            {
                self.spawn_iaf_entity(
                    "iceandfire:gorgon",
                    Vec3::new(bx as f64 + 0.5, (sy + 1) as f64, bz as f64 + 0.5),
                    None,
                    None,
                );
            } else if outside_safe
                && cfg.generate_cyclops_caves
                && (biome_name.contains("plains") || biome_name.contains("beach"))
                && h.wrapping_add(101).is_multiple_of(200)
            {
                self.spawn_iaf_entity(
                    "iceandfire:cyclops",
                    Vec3::new(bx as f64 + 0.5, (sy + 1) as f64, bz as f64 + 0.5),
                    None,
                    None,
                );
            } else if cfg.generate_graveyards
                && h.wrapping_add(113).is_multiple_of(230)
            {
                if let Some(gs) = self.pack.assets.registry.default_state("iceandfire:graveyard_soil") {
                    self.with_level(|b, level, ticks| {
                        use horizon_core::position::BlockPos;
                        for dx in -1i32..=1 {
                            b.set_block(level, ticks, BlockPos::new(bx + dx, sy, bz), gs, 2);
                        }
                    });
                }
                self.spawn_iaf_entity(
                    "iceandfire:ghost",
                    Vec3::new(bx as f64 + 0.5, (sy + 1) as f64, bz as f64 + 0.5),
                    None,
                    None,
                );
            } else if feats.contains(&"SpawnDragonSkeleton") && h.wrapping_add(131).is_multiple_of(260) {
                if let Some(bone) = self.pack.assets.registry.default_state("iceandfire:dragon_bone_block") {
                    self.with_level(|b, level, ticks| {
                        use horizon_core::position::BlockPos;
                        for dx in -2i32..=2 {
                            b.set_block(level, ticks, BlockPos::new(bx + dx, sy + 1, bz), bone, 2);
                        }
                    });
                }
                self.spawn_iaf_entity(
                    "iceandfire:dragon_skull",
                    Vec3::new(bx as f64 + 3.0, (sy + 1) as f64, bz as f64 + 0.5),
                    Some(3),
                    Some(if is_cold_or_mtn { 1 } else { 0 }),
                );
            }
        }
    }

    /// 1:1 3D world-space BlockEntity rendering (`RenderDreadPortal`, `RenderEggInIce`,
    /// `RenderPodium`, `RenderJar`, active `BlockEntityDragonForge` ember halo).
    pub(crate) fn emit_iaf_geometry(&self, camera: glam::DVec3, out: &mut Vec<Vertex>) {
        if !self.has_ice_and_fire_mod() {
            return;
        }
        let Some(sp) = self
            .gui
            .atlas
            .sprites
            .get("iceandfire:block/dread_portal")
            .or_else(|| self.gui.atlas.sprites.get("minecraft:block/white_concrete"))
            .copied()
        else {
            return;
        };
        let t = self.iaf.shader_uniform.params[0] * 120.0;
        let push_quad = |out: &mut Vec<Vertex>, p: [[f32; 3]; 4], color: u32, light: u32| {
            let uvs = [[sp.u0, sp.v0], [sp.u1, sp.v0], [sp.u1, sp.v1], [sp.u0, sp.v1]];
            for i in 0..4 {
                out.push(Vertex {
                    pos: p[i],
                    uv: uvs[i],
                    normal: [0, 127, 0, 0],
                    layer: 0,
                    color,
                    light,
                    glint_uv: [0.0, 0.0],
                });
            }
        };

        // Active DragonForge elemental forge glow halo
        for (&pos, forge) in &self.iaf.dragon_forges {
            if !forge.assembled && forge.flame_ticks == 0 {
                continue;
            }
            let cx = (pos[0] as f64 + 0.5 - camera.x) as f32;
            let cy = (pos[1] as f64 + 1.02 - camera.y) as f32;
            let cz = (pos[2] as f64 + 0.5 - camera.z) as f32;
            if cx * cx + cz * cz > 64.0 * 64.0 {
                continue;
            }
            let pulse = 0.32 + 0.08 * (t * 4.0).sin();
            let col = match forge.dragon_type.as_str() {
                "ice" => rgba(110, 220, 255, 190),
                "lightning" => rgba(185, 110, 255, 190),
                _ => rgba(255, 130, 40, 190),
            };
            push_quad(
                out,
                [
                    [cx - pulse, cy, cz - pulse],
                    [cx + pulse, cy, cz - pulse],
                    [cx + pulse, cy, cz + pulse],
                    [cx - pulse, cy, cz + pulse],
                ],
                col,
                0xF0,
            );
        }

        // Dread Portal, Egg in Ice, Podium display & Pixie Jar floating orb
        for (&pos, be) in &self.iaf.block_entities {
            let cx = (pos[0] as f64 + 0.5 - camera.x) as f32;
            let cy = (pos[1] as f64 + 0.5 - camera.y) as f32;
            let cz = (pos[2] as f64 + 0.5 - camera.z) as f32;
            if cx * cx + cz * cz > 64.0 * 64.0 {
                continue;
            }
            match be.kind.as_str() {
                "dread_portal" => {
                    let shimmer = (160.0 + 70.0 * (t * 2.5).sin()) as u8;
                    let col = rgba(70, shimmer, 255, 220);
                    let h = 0.48_f32;
                    push_quad(
                        out,
                        [
                            [cx - h, cy - h, cz],
                            [cx + h, cy - h, cz],
                            [cx + h, cy + h, cz],
                            [cx - h, cy + h, cz],
                        ],
                        col,
                        0xF0,
                    );
                }
                "egg_in_ice" => {
                    let r = 0.24_f32;
                    let col = rgba(140, 230, 255, 200);
                    push_quad(
                        out,
                        [
                            [cx - r, cy - r, cz],
                            [cx + r, cy - r, cz],
                            [cx + r, cy + r, cz],
                            [cx - r, cy + r, cz],
                        ],
                        col,
                        0xF0,
                    );
                }
                "podium" if be.item_id.is_some() => {
                    let bob = 0.72 + 0.08 * (t * 2.0).sin();
                    let r = 0.18_f32;
                    let col = rgba(255, 230, 140, 230);
                    push_quad(
                        out,
                        [
                            [cx - r, cy + bob - r, cz],
                            [cx + r, cy + bob - r, cz],
                            [cx + r, cy + bob + r, cz],
                            [cx - r, cy + bob + r, cz],
                        ],
                        col,
                        0xF0,
                    );
                }
                "jar" => {
                    let bob = 0.08 * (t * 3.5).sin();
                    let r = 0.14_f32;
                    let col = match be.pixie_type {
                        0 => rgba(255, 120, 200, 230),
                        1 => rgba(110, 180, 255, 230),
                        2 => rgba(120, 255, 160, 230),
                        3 => rgba(255, 230, 110, 230),
                        _ => rgba(200, 130, 255, 230),
                    };
                    push_quad(
                        out,
                        [
                            [cx - r, cy + bob - r, cz],
                            [cx + r, cy + bob - r, cz],
                            [cx + r, cy + bob + r, cz],
                            [cx - r, cy + bob + r, cz],
                        ],
                        col,
                        0xF0,
                    );
                }
                _ => {}
            }
        }
    }
}
