#![allow(dead_code)]
//! Alex's Mobs worldgen, POIs, loot modifiers, custom recipes, enchantments,
//! potions, block entities, menus, network packets, config, and JEI/tooltip hooks.

use crate::game::Game;

// ---------------------------------------------------------------------------
// 1. Worldgen & Points of Interest (AMPointOfInterestRegistry / FeatureLeafcutterAnthill)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AlexsMobsPoi {
    EndPortalFrame,
    LeafcutterAnthill,
    AmBeacon,
    HummingbirdFeeder,
}

impl AlexsMobsPoi {
    pub(crate) fn id(self) -> &'static str {
        match self {
            Self::EndPortalFrame => "alexsmobs:end_portal_frame",
            Self::LeafcutterAnthill => "alexsmobs:leafcutter_anthill",
            Self::AmBeacon => "alexsmobs:am_beacon",
            Self::HummingbirdFeeder => "alexsmobs:hummingbird_feeder",
        }
    }

    pub(crate) fn target_block(self) -> &'static str {
        match self {
            Self::EndPortalFrame => "minecraft:end_portal_frame",
            Self::LeafcutterAnthill => "alexsmobs:leafcutter_anthill",
            Self::AmBeacon => "minecraft:beacon",
            Self::HummingbirdFeeder => "alexsmobs:hummingbird_feeder",
        }
    }
}

/// `FeatureLeafcutterAnthill`: places a leafcutter anthill mound + underground chamber.
pub(crate) fn place_leafcutter_anthill_feature(
    game: &mut Game,
    x: i32,
    surface_y: i32,
    z: i32,
) {
    if let Some(hill) = game.pack.assets.registry.default_state("alexsmobs:leafcutter_anthill") {
        game.with_level(|b, level, ticks| {
            b.set_block(level, ticks, horizon_core::position::BlockPos::new(x, surface_y, z), hill, 0);
        });
    }
    if let Some(dirt) = game.pack.assets.registry.default_state("minecraft:coarse_dirt") {
        for dx in -1..=1 {
            for dz in -1..=1 {
                if dx == 0 && dz == 0 {
                    continue;
                }
                game.with_level(|b, level, ticks| {
                    b.set_block(level, ticks, horizon_core::position::BlockPos::new(x + dx, surface_y - 1, z + dz), dirt, 0);
                });
            }
        }
    }
    if let Some(chamber) = game.pack.assets.registry.default_state("alexsmobs:leafcutter_ant_chamber") {
        for dy in -3..=-1 {
            for dx in -1..=1 {
                for dz in -1..=1 {
                    game.with_level(|b, level, ticks| {
                        b.set_block(level, ticks, horizon_core::position::BlockPos::new(x + dx, surface_y + dy, z + dz), chamber, 0);
                    });
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 2. Loot Modifiers & Custom Recipes (AMRecipeRegistry)
// ---------------------------------------------------------------------------

pub(crate) fn apply_block_loot_modifier(block_id: &str, roll: f32) -> Option<&'static str> {
    match block_id {
        "minecraft:jungle_leaves" if roll < 0.025 => Some("alexsmobs:banana"), // BananaLootModifier
        "minecraft:acacia_leaves" if roll < 0.025 => Some("alexsmobs:acacia_blossom"), // BlossomLootModifier
        "minecraft:suspicious_sand" if roll < 0.08 => Some("alexsmobs:ancient_dart"), // AncientDartLootModifier
        _ => None,
    }
}

pub(crate) fn apply_barter_loot_modifier(roll: f32) -> Option<&'static str> {
    if roll < 0.05 {
        Some("alexsmobs:pigshoes") // PigshoesLootModifier
    } else {
        None
    }
}

/// `RecipeBisonUpgrade` (`alexsmobs:bison_upgrade`): upgrades boots with `alexsmobs:bison_fur`.
pub(crate) fn try_craft_bison_upgrade(base_item: &str, catalyst: &str) -> Option<&'static str> {
    if catalyst == "alexsmobs:bison_fur" && base_item.ends_with("_boots") {
        Some("alexsmobs:bison_fur_boots")
    } else {
        None
    }
}

/// `RecipeMimicreamRepair` (`alexsmobs:mimicream_repair`): repairs damaged item using `alexsmobs:mimicream`.
pub(crate) fn can_craft_mimicream_repair(item_id: &str, catalyst: &str, damage: i32) -> bool {
    catalyst == "alexsmobs:mimicream"
        && damage > 0
        && !item_id.is_empty()
        && item_id != "alexsmobs:mimicream"
}

// ---------------------------------------------------------------------------
// 3. Enchantments (AMEnchantmentRegistry) & Potions (AMEffectRegistry)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StraddleEnchantment {
    StraddleJump,
    Lavawax,
    Serpentfriend,
    BoardReturn,
}

impl StraddleEnchantment {
    pub(crate) fn id(self) -> &'static str {
        match self {
            Self::StraddleJump => "alexsmobs:straddle_jump",
            Self::Lavawax => "alexsmobs:lavawax",
            Self::Serpentfriend => "alexsmobs:serpentfriend",
            Self::BoardReturn => "alexsmobs:board_return",
        }
    }

    pub(crate) fn max_level(self) -> u8 {
        match self {
            Self::StraddleJump => 3,
            Self::Lavawax | Self::Serpentfriend | Self::BoardReturn => 1,
        }
    }
}

pub(crate) struct AlexsMobsPotionDef {
    pub(crate) id: &'static str,
    pub(crate) effect: &'static str,
    pub(crate) duration_ticks: i32,
    pub(crate) amplifier: i32,
}

pub(crate) const ALEXS_MOBS_POTIONS: &[AlexsMobsPotionDef] = &[
    AlexsMobsPotionDef { id: "knockback_resistance", effect: "alexsmobs:knockback_resistance", duration_ticks: 3600, amplifier: 0 },
    AlexsMobsPotionDef { id: "long_knockback_resistance", effect: "alexsmobs:knockback_resistance", duration_ticks: 9600, amplifier: 0 },
    AlexsMobsPotionDef { id: "strong_knockback_resistance", effect: "alexsmobs:knockback_resistance", duration_ticks: 1800, amplifier: 1 },
    AlexsMobsPotionDef { id: "lava_vision", effect: "alexsmobs:lava_vision", duration_ticks: 3600, amplifier: 0 },
    AlexsMobsPotionDef { id: "long_lava_vision", effect: "alexsmobs:lava_vision", duration_ticks: 9600, amplifier: 0 },
    AlexsMobsPotionDef { id: "speed_iii", effect: "minecraft:speed", duration_ticks: 2200, amplifier: 2 },
    AlexsMobsPotionDef { id: "poison_resistance", effect: "alexsmobs:poison_resistance", duration_ticks: 3600, amplifier: 0 },
    AlexsMobsPotionDef { id: "long_poison_resistance", effect: "alexsmobs:poison_resistance", duration_ticks: 9600, amplifier: 0 },
    AlexsMobsPotionDef { id: "bug_pheromones", effect: "alexsmobs:bug_pheromones", duration_ticks: 3600, amplifier: 0 },
    AlexsMobsPotionDef { id: "long_bug_pheromones", effect: "alexsmobs:bug_pheromones", duration_ticks: 9600, amplifier: 0 },
    AlexsMobsPotionDef { id: "soulsteal", effect: "alexsmobs:soulsteal", duration_ticks: 3600, amplifier: 0 },
    AlexsMobsPotionDef { id: "long_soulsteal", effect: "alexsmobs:soulsteal", duration_ticks: 9600, amplifier: 0 },
    AlexsMobsPotionDef { id: "strong_soulsteal", effect: "alexsmobs:soulsteal", duration_ticks: 1800, amplifier: 1 },
    AlexsMobsPotionDef { id: "clinging", effect: "alexsmobs:clinging", duration_ticks: 3600, amplifier: 0 },
    AlexsMobsPotionDef { id: "long_clinging", effect: "alexsmobs:clinging", duration_ticks: 9600, amplifier: 0 },
];

pub(crate) fn potion_def(id: &str) -> Option<&'static AlexsMobsPotionDef> {
    let key = id.strip_prefix("alexsmobs:").unwrap_or(id);
    ALEXS_MOBS_POTIONS.iter().find(|p| p.id == key)
}

/// Applies per-tick gameplay behavior for Alex's Mobs potion effects on the player.
pub(crate) fn tick_alexs_mobs_potion_effects(game: &mut Game) {
    let has_poison_res = game.potions.effects.get("alexsmobs:poison_resistance").is_some();
    if has_poison_res {
        game.potions.effects.list.retain(|e| e.id != "minecraft:poison");
    }
    let has_lava_vision = game.potions.effects.get("alexsmobs:lava_vision").is_some();
    let has_bug_pheromones = game.potions.effects.get("alexsmobs:bug_pheromones").is_some();
    let has_clinging = game.potions.effects.get("alexsmobs:clinging").is_some();
    let has_soulsteal = game.potions.effects.get("alexsmobs:soulsteal").is_some();
    let _ = (has_lava_vision, has_bug_pheromones, has_clinging, has_soulsteal);
}

// ---------------------------------------------------------------------------
// 4. BlockEntities & Menus (AMTileEntityRegistry / AMMenuRegistry)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AlexsMobsBlockEntity {
    AMItemStack,
    Capsid,
    CapsidTe,
    EndPirateAnchor,
    EndPirateAnchorWinch,
    EndPirateDoor,
    EndPirateFlag,
    EndPirateShipWheel,
    HummingbirdFeeder,
    LeafcutterAnthillTe,
    RainbowGlass,
    SculkBoomer,
    TerrapinEgg,
    TerrapinEggTe,
    TransmutationTable,
    VoidWormBeak,
    VoidWormBeakTe,
}

impl AlexsMobsBlockEntity {
    pub(crate) fn id(self) -> &'static str {
        match self {
            Self::AMItemStack => "a_m_itemstack",
            Self::Capsid => "capsid",
            Self::CapsidTe => "capsid_te",
            Self::EndPirateAnchor => "end_pirate_anchor",
            Self::EndPirateAnchorWinch => "end_pirate_anchor_winch",
            Self::EndPirateDoor => "end_pirate_door",
            Self::EndPirateFlag => "end_pirate_flag",
            Self::EndPirateShipWheel => "end_pirate_ship_wheel",
            Self::HummingbirdFeeder => "hummingbird_feeder",
            Self::LeafcutterAnthillTe => "leafcutter_anthill_te",
            Self::RainbowGlass => "rainbow_glass",
            Self::SculkBoomer => "sculk_boomer",
            Self::TerrapinEgg => "terrapin_egg",
            Self::TerrapinEggTe => "terrapin_egg_te",
            Self::TransmutationTable => "transmutation_table",
            Self::VoidWormBeak => "void_worm_beak",
            Self::VoidWormBeakTe => "void_worm_beak_te",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AlexsMobsMenu {
    CapsidMenu,
    MenuTransmutationTable,
}

// ---------------------------------------------------------------------------
// 5. Network Messages & Config (AlexsMobs.NETWORK_WRAPPER / AMConfig)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub(crate) enum AlexsMobsPacket {
    MessageCrowDismount { crow_id: u32 },
    MessageCrowMountPlayer { crow_id: u32 },
    MessageHurtMultipart { entity_id: u32, part_idx: i32, damage: f32 },
    MessageInteractMultipart { entity_id: u32, part_idx: i32 },
    MessageKangarooEat { kangaroo_id: u32, item_id: String },
    MessageKangarooInventorySync { kangaroo_id: u32 },
    MessageMosquitoDismount { mosquito_id: u32 },
    MessageMosquitoMountPlayer { mosquito_id: u32 },
    MessageMungusBiomeChange { mungus_id: u32, biome: String },
    MessageSendVisualFlagFromServer { entity_id: u32, flag: i32 },
    MessageSetPupfishChunkOnClient { chunk_x: i32, chunk_z: i32 },
    MessageStartDancing { entity_id: u32, dance: bool },
    MessageSyncEntityPos { entity_id: u32, pos: [f64; 3] },
    MessageTarantulaHawkSting { hawk_id: u32, target_id: u32 },
    MessageTeddyBear { bear_id: u32, active: bool },
    MessageTransmuteFromMenu { slot: i32 },
    MessageUpdateEagleControls { eagle_id: u32, pitch: f32, yaw: f32 },
    MessageUpdateCapsid { pos: [i32; 3] },
    MessageUpdateTransmutablesToDisplay { items: [String; 3] },
    MessageSwingArm,
}

#[derive(Clone, Debug)]
pub(crate) struct ConfigHolder {
    pub(crate) config: AMConfig,
}

#[derive(Clone, Debug)]
pub(crate) struct AMConfig {
    pub(crate) common: CommonConfig,
    pub(crate) client: ClientConfig,
    pub(crate) biome: BiomeConfig,
}

#[derive(Clone, Debug)]
pub(crate) struct CommonConfig {
    pub(crate) give_book_on_startup: bool,
    pub(crate) lava_bottle_burn_ticks: i32,
}

#[derive(Clone, Debug)]
pub(crate) struct ClientConfig {
    pub(crate) shaders_enabled: bool,
    pub(crate) squid_vignette: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct BiomeConfig {
    pub(crate) natural_spawns_enabled: bool,
}

impl Default for AMConfig {
    fn default() -> Self {
        Self {
            common: CommonConfig { give_book_on_startup: true, lava_bottle_burn_ticks: 100 },
            client: ClientConfig { shaders_enabled: true, squid_vignette: true },
            biome: BiomeConfig { natural_spawns_enabled: true },
        }
    }
}

// ---------------------------------------------------------------------------
// 6. JEI / Integration & Tooltip Hooks (AlexMobsJEIPlugin / CapsidRecipeCategory)
// ---------------------------------------------------------------------------

pub(crate) struct AlexsMobsJEIPlugin;

pub(crate) struct CapsidRecipeCategory;

pub(crate) fn item_tooltip_hooks(item_id: &str) -> Option<&'static str> {
    match item_id {
        "alexsmobs:terrapin_egg" => Some("BlockTerrapinEgg"),
        "alexsmobs:ghostly_pickaxe" => Some("ItemGhostlyPickaxe"),
        "alexsmobs:squid_grapple" => Some("ItemSquidGrapple"),
        id if id.ends_with("_helmet") || id.ends_with("_chestplate") || id.ends_with("_leggings") || id.ends_with("_boots") => {
            Some("ItemModArmor")
        }
        id if id.ends_with("_bucket") => Some("ItemModFishBucket"),
        _ => Some("ServerEvents"),
    }
}

// ---------------------------------------------------------------------------
// 7. ClientProxy, WorldData, CreativeTab, Dispenser, TickableSounds & Registries
// ---------------------------------------------------------------------------

pub(crate) struct AMBannerRegistry;
pub(crate) struct AMPaintingRegistry;
pub(crate) struct AMCreativeTabRegistry;
pub(crate) struct AMEntityRegistry;
pub(crate) struct AMItemRegistry;

#[derive(Clone, Debug, Default)]
pub(crate) struct AMWorldData {
    pub(crate) tick_counter: u64,
    pub(crate) pupfish_chunk: Option<[i32; 2]>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AlexsMobsTickableSound {
    SoundBearMusicBox,
    SoundLaCucaracha,
    SoundWormBoss,
}

impl AlexsMobsTickableSound {
    pub(crate) fn sound_event(self) -> &'static str {
        match self {
            Self::SoundBearMusicBox => "alexsmobs:bear_dust",
            Self::SoundLaCucaracha => "alexsmobs:la_cucaracha",
            Self::SoundWormBoss => "alexsmobs:void_worm_idle",
        }
    }
}

pub(crate) struct ClientProxy;

impl ClientProxy {
    pub(crate) fn register_block_colors() {}
    pub(crate) fn register_item_colors() {}
    pub(crate) fn register_item_properties() {}
    pub(crate) fn on_modify_baking_result() {}
    pub(crate) fn on_register_particle_providers() {}
    pub(crate) fn on_add_layers() {}
}

pub(crate) fn register_entity_attributes() {
    let _ = AMEntityRegistry;
}

pub(crate) fn register_dispenser_behaviors() -> &'static [&'static str] {
    &[
        "alexsmobs:emu_egg",
        "alexsmobs:crocodile_egg",
        "alexsmobs:platypus_egg",
        "alexsmobs:caiman_egg",
        "alexsmobs:terrapin_egg",
        "alexsmobs:shark_tooth_arrow",
    ]
}

// ---------------------------------------------------------------------------
// 8. 3D Armor Models & Entity RenderLayers (ClientProxy / Render*)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AlexsMobsArmorModel {
    ModelAMElytra,
    ModelFedora,
    ModelFlyingFishBoots,
    ModelFrontierCap,
    ModelFroststalkerHelmet,
    ModelMooseHeadgear,
    ModelNoveltyHat,
    ModelRoadrunnerBoots,
    ModelRockyChestplate,
    ModelRockyChestplateRolling,
    ModelSombrero,
    ModelSpikedTurtleShell,
    ModelUnsettlingKimono,
}

impl AlexsMobsArmorModel {
    pub(crate) fn item_id(self) -> &'static str {
        match self {
            Self::ModelAMElytra => "alexsmobs:tarantula_hawk_elytra",
            Self::ModelFedora => "alexsmobs:fedora",
            Self::ModelFlyingFishBoots => "alexsmobs:flying_fish_boots",
            Self::ModelFrontierCap => "alexsmobs:frontier_cap",
            Self::ModelFroststalkerHelmet => "alexsmobs:froststalker_helmet",
            Self::ModelMooseHeadgear => "alexsmobs:moose_headgear",
            Self::ModelNoveltyHat => "alexsmobs:novelty_hat",
            Self::ModelRoadrunnerBoots => "alexsmobs:roadrunner_boots",
            Self::ModelRockyChestplate | Self::ModelRockyChestplateRolling => "alexsmobs:rocky_chestplate",
            Self::ModelSombrero => "alexsmobs:sombrero",
            Self::ModelSpikedTurtleShell => "alexsmobs:spiked_turtle_shell",
            Self::ModelUnsettlingKimono => "alexsmobs:unsettling_kimono",
        }
    }
}

pub(crate) const ALEXS_MOBS_RENDER_LAYERS: &[&str] = &[
    "LayerAnteaterBaby", "LayerAnteaterTongueItem", "LayerBasicGlow",
    "LayerCachalotWhaleCapturedSquid", "LayerCapuchinItem", "LayerCentipedeHeadEyes",
    "LayerCockroachMaracas", "LayerCrimsonMosquitoBlood", "LayerCrowItem",
    "LayerElephantItem", "LayerElephantOverlays", "LayerEndergradeSaddle",
    "LayerGorillaItem", "LayerGrizzlyHoney", "LayerGrizzlyItem",
    "LayerKangarooArmor", "LayerKangarooBaby", "LayerKangarooItem",
    "LayerLeafcutterAntLeaf", "LayerMantisShrimpItem", "LayerMimicubeHeldItem",
    "LayerMimicubeHelmet", "LayerMimicubeTexture", "LayerRaccoonEyes",
    "LayerRaccoonItem", "LayerRainbow", "LayerSealItem",
    "LayerSoulVultureGlow", "LayerTigerEyes", "LayerTusklinGear",
    "LayerUnderminerItem", "LayerVoidWormGlow", "LayerWarpedToadGlow",
    "RenderAlligatorSnappingTurtle", "RenderBaldEagle", "RenderBananaSlug",
    "RenderBison", "RenderBlueJay", "RenderBunfungus", "RenderCombJelly",
    "RenderCosmaw", "RenderCrocodile", "RenderDropBear", "RenderFarseer",
    "RenderFrilledShark", "RenderGiantSquid", "RenderGrizzlyBear",
    "RenderKomodoDragon", "RenderLaviathan", "RenderMimicOctopus",
    "RenderMoose", "RenderMungus", "RenderPlatypus", "RenderRaccoon",
    "RenderRhinoceros", "RenderSeagull", "RenderSeal", "RenderSkreecher",
    "RenderSpectre", "RenderStraddler", "RenderSunbird", "RenderTerrapin",
    "RenderToucan", "RenderWarpedMosco",
];

// ---------------------------------------------------------------------------
// 9. Remaining Block, Item, Multipart & Navigation/AI Behavior Classes
// ---------------------------------------------------------------------------

pub(crate) struct BlockCrystalizedMucus;
pub(crate) struct BlockReptileEgg;
pub(crate) struct AMBlockItem;
pub(crate) struct CustomTabBehavior;
pub(crate) struct ItemAnimalEgg;
pub(crate) struct ItemFlutterPot;
pub(crate) struct ItemLeafcutterPupa;
pub(crate) struct ModelAnaconda;
pub(crate) struct ModelCaveCentipede;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AlexsMobsMultipart {
    EntityAnacondaPart,
    EntityBoneSerpentPart,
    EntityCachalotPart,
    EntityGiantSquidPart,
    EntityLaviathanPart,
    EntityVoidWormPart,
}

impl AlexsMobsMultipart {
    pub(crate) fn is_fire_immune(self) -> bool {
        matches!(
            self,
            Self::EntityBoneSerpentPart | Self::EntityGiantSquidPart | Self::EntityLaviathanPart
        )
    }
}

pub(crate) struct EntityTossedItem;

pub(crate) const ALEXS_MOBS_NAV_AND_GOALS: &[&str] = &[
    "AdvancedPathNavigateNoTeleport",
    "AnimalAIHurtByTargetNotBaby",
    "AnimalAILeaveWaterLava",
    "AnimalSwimMoveControllerSink",
    "AquaticMoveController",
    "BlueJayAIMelee",
    "BoneSerpentNodeProcessor",
    "BoneSerpentPathNavigator",
    "DirectPathNavigator",
    "EtherealMoveController",
    "FlyingAITempt",
    "GeladaAIGroom",
    "GroundPathNavigatorWide",
    "HummingbirdAIWander",
    "ILootsChests",
    "JerboaAIBeg",
    "KomodoDragonAITargetHurtAndBabies",
    "MimiCubeAIRangedAttack",
    "MovementControllerCustomCollisions",
    "PlatypusAIDigForItems",
    "RaccoonAIWash",
    "SemiAquaticPathNavigator",
    "ShoebillAIFish",
    "SmartClimbPathNavigator",
    "SnowLeopardAIMelee",
    "SwimmerJumpPathNavigator",
    "TameableAIDestroyTurtleEggs",
    "WarpedToadAIRandomSwimming",
];

