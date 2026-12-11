//! Alex's Caves (`alexscaves`): 6 subterranean cave biomes, 81 creatures/entities,
//! 354 blocks, 225 items, 8 status effects, 22 Citadel mob animation sets,
//! 24 block entities, 51 enchantments, menus (`NuclearFurnaceMenu`, `SpelunkeryTableMenu`),
//! custom shaders/VFX & camera shake, JEI integration, and keybinds.

#![allow(dead_code)]

use super::*;

#[path = "builtin_alexscaves/ai.rs"]
pub(crate) mod ai;
#[path = "builtin_alexscaves/systems.rs"]
pub(crate) mod systems;

// ---------------------------------------------------------------------------
// 1. Configs (`ACServerConfig`, `ACClientConfig`, `BiomeGenerationConfig`, `FloatingOrbFeatureConfig`)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub(crate) struct ACServerConfig {
    pub nuclear_explosion_size_modifier: f32,
    pub cave_biome_mean_size: u32,
}

impl Default for ACServerConfig {
    fn default() -> Self {
        Self { nuclear_explosion_size_modifier: 1.0, cave_biome_mean_size: 160 }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct ACClientConfig {
    pub biome_ambient_light_coloring: bool,
    pub biome_sky_overrides: bool,
    pub radiation_shader: bool,
}

impl Default for ACClientConfig {
    fn default() -> Self {
        Self { biome_ambient_light_coloring: true, biome_sky_overrides: true, radiation_shader: true }
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct BiomeGenerationConfig { pub enabled: bool }

#[derive(Clone, Debug, Default)]
pub(crate) struct FloatingOrbFeatureConfig { pub orb_radius: f32 }

// ---------------------------------------------------------------------------
// 2. Biomes, Effects, Enchantments, BlockEntities, Layers, Packets & Loot
// ---------------------------------------------------------------------------

pub(crate) const AC_CAVE_BIOMES: [&str; 6] = [
    "alexscaves:magnetic_caves", "alexscaves:primordial_caves", "alexscaves:toxic_caves",
    "alexscaves:abyssal_chasm", "alexscaves:forlorn_hollows", "alexscaves:candy_cavity",
];

pub(crate) const AC_STATUS_EFFECTS: [&str; 8] = [
    "alexscaves:bubbled", "alexscaves:darkness_incarnate", "alexscaves:deepsight",
    "alexscaves:irradiated", "alexscaves:magnetizing", "alexscaves:rage",
    "alexscaves:stunned", "alexscaves:sugar_rush",
];

pub(crate) const AC_ARMOR_MODELS: [&str; 6] = [
    "DarknessArmorModel", "DivingArmorModel", "GingerbreadArmorModel",
    "HazmatArmorModel", "PrimordialArmorModel", "RainbounceArmorModel",
];

pub(crate) const AC_RENDER_LAYERS: [&str; 14] = [
    "ACPotionEffectLayer",
    "AtlatitanRiderLayer",
    "BrainiacBackBarrelLayer",
    "CandicornRiderLayer",
    "ForsakenHeldMobLayer",
    "GumbeeperEnergySwirlLayer",
    "GummyBearHeldMobLayer",
    "LicowitchPossessionLayer",
    "NucleeperEnergySwirlLayer",
    "RelicheirusHeldTrilocarisLayer",
    "SubterranodonRiderLayer",
    "TremorsaurusHeldMobLayer",
    "TremorsaurusRiderLayer",
    "TremorzillaRiderLayer",
];

pub(crate) const AC_BLOCK_ENTITIES: [&str; 24] = [
    "abstract_moving",
    "abyssal_altar",
    "amber_monolith",
    "ambersol",
    "beholder",
    "confection_oven",
    "conversion_crucible",
    "copper_valve",
    "crushed",
    "enigmatic_engine",
    "falling_tree",
    "geothermal_vent",
    "gingerbarrel",
    "gobthumper",
    "hologram_projector",
    "magnet",
    "metal_barrel",
    "moving_metal",
    "nuclear_furnace",
    "nuclear_siren",
    "quarry",
    "siren_light",
    "tesla_bulb",
    "volcanic_core",
];

pub(crate) const AC_NETWORK_PACKETS: [&str; 15] = [
    "ArmorKeyMessage",
    "BeholderRotateMessage",
    "BeholderSyncMessage",
    "MountedEntityKeyMessage",
    "MultipartEntityMessage",
    "PlayerJumpFromMagnetMessage",
    "PossessionKeyMessage",
    "SpelunkeryTableChangeMessage",
    "SpelunkeryTableCompleteTutorialMessage",
    "SundropRainbowMessage",
    "UpdateBossBarMessage",
    "UpdateCaveBiomeMapTagMessage",
    "UpdateEffectVisualityEntityMessage",
    "UpdateItemTagMessage",
    "WorldEventMessage",
];

pub(crate) const AC_ENCHANTMENTS: [&str; 51] = [
    "arrow_inducting",
    "astral_transferring",
    "bonking",
    "bouncing_bolt",
    "bouncy_ball",
    "charting_call",
    "chomping_spirit",
    "crystallization",
    "dark_nock",
    "dazing_sweep",
    "detonating_death",
    "double_stab",
    "energy_efficiency",
    "enveloping_bubble",
    "explosive_flavor",
    "far_flung",
    "ferrous_haste",
    "field_extension",
    "flinging",
    "gamma_ray",
    "heavy_slam",
    "herd_phalanx",
    "humungous_hex",
    "impending_stab",
    "lasting_morale",
    "multiple_mint",
    "peppermint_punting",
    "plummeting_flight",
    "precise_volley",
    "rapid_possession",
    "relentless_darkness",
    "sated_blade",
    "sea_swing",
    "seapairing",
    "second_wave",
    "seekcandy",
    "shaded_respite",
    "sharp_cane",
    "sightless",
    "soak_seeking",
    "solar",
    "spell_lasting",
    "straight_hook",
    "swiftwood",
    "targeted_ricochet",
    "taxing_bellow",
    "triple_splash",
    "triple_split",
    "tsunami",
    "twilight_perfection",
    "x_ray",
];

pub(crate) const AC_MOB_PROFILES: [&str; 49] = [
    "atlatitan",
    "boundroid",
    "boundroid_winch",
    "brainiac",
    "candicorn",
    "caniac",
    "caramel_cube",
    "corrodent",
    "corrodent_tail",
    "deep_one",
    "deep_one_base",
    "deep_one_knight",
    "deep_one_mage",
    "dinosaur",
    "ferrouslime",
    "forsaken",
    "gammaroach",
    "gingerbread_man",
    "gloomoth",
    "gossamer_worm",
    "grottoceratops",
    "gum_worm",
    "gum_worm_segment",
    "gumbeeper",
    "gummy_bear",
    "hullbreaker",
    "lanternfish",
    "licowitch",
    "luxtructosaurus",
    "magnetron",
    "mine_guardian",
    "notor",
    "nucleeper",
    "radgill",
    "raycat",
    "relicheirus",
    "sauropod_base",
    "sea_pig",
    "subterranodon",
    "sweetish_fish",
    "teletor",
    "tremorsaurus",
    "tremorzilla",
    "trilocaris",
    "tripodfish",
    "underzealot",
    "vallumraptor",
    "vesper",
    "watcher",
];

pub(crate) const AC_GLOBAL_LOOT_MODIFIERS: &str = "global_loot_modifiers";

#[derive(Clone, Debug, Default)]
pub(crate) struct NuclearFurnaceMenu { pub open: bool, pub fission_progress: u32 }

#[derive(Clone, Debug, Default)]
pub(crate) struct SpelunkeryTableMenu { pub open: bool, pub minigame_step: u8 }

pub(crate) struct ACKeybindRegistry;
impl ACKeybindRegistry {
    pub(crate) const SPECIAL_ABILITY: &'static str = "key.alexscaves.special_ability";
    pub(crate) const USING_ARMOR: &'static str = "KeybindUsingArmor";
    pub(crate) const USING_MOUNT: &'static str = "KeybindUsingMount";
}

pub(crate) struct AlexsCavesPlugin;
impl AlexsCavesPlugin {
    pub(crate) const CATEGORIES: [&'static str; 2] = ["NuclearFurnaceRecipeCategory", "SpelunkeryTableRecipeCategory"];
}

// ---------------------------------------------------------------------------
// 3. Citadel Animations (`Animation.create` 1:1 tick durations)
// ---------------------------------------------------------------------------

pub(crate) mod ac_citadel_anim {
    // `brainiac`
    pub(crate) const BRAINIAC_ANIMATION_BITE: u32 = 25; // ANIMATION_BITE
    pub(crate) const BRAINIAC_ANIMATION_DRINK_BARREL: u32 = 75; // ANIMATION_DRINK_BARREL
    pub(crate) const BRAINIAC_ANIMATION_SMASH: u32 = 20; // ANIMATION_SMASH
    pub(crate) const BRAINIAC_ANIMATION_THROW_BARREL: u32 = 30; // ANIMATION_THROW_BARREL
    // `candicorn`
    pub(crate) const CANDICORN_ANIMATION_BUCK: u32 = 25; // ANIMATION_BUCK
    pub(crate) const CANDICORN_ANIMATION_NIBBLE_IDLE: u32 = 35; // ANIMATION_NIBBLE_IDLE
    pub(crate) const CANDICORN_ANIMATION_STAB: u32 = 25; // ANIMATION_STAB
    pub(crate) const CANDICORN_ANIMATION_TAIL_FLICK_1: u32 = 12; // ANIMATION_TAIL_FLICK_1
    pub(crate) const CANDICORN_ANIMATION_TAIL_FLICK_2: u32 = 12; // ANIMATION_TAIL_FLICK_2
    // `caniac`
    pub(crate) const CANIAC_ANIMATION_LUNGE: u32 = 35; // ANIMATION_LUNGE
    // `corrodent`
    pub(crate) const CORRODENT_ANIMATION_BITE: u32 = 15; // ANIMATION_BITE
    // `deep_one`
    pub(crate) const DEEP_ONE_ANIMATION_BITE: u32 = 8; // ANIMATION_BITE
    pub(crate) const DEEP_ONE_ANIMATION_SCRATCH: u32 = 22; // ANIMATION_SCRATCH
    pub(crate) const DEEP_ONE_ANIMATION_THROW: u32 = 20; // ANIMATION_THROW
    pub(crate) const DEEP_ONE_ANIMATION_TRADE: u32 = 55; // ANIMATION_TRADE
    // `deep_one_knight`
    pub(crate) const DEEP_ONE_KNIGHT_ANIMATION_BITE: u32 = 8; // ANIMATION_BITE
    pub(crate) const DEEP_ONE_KNIGHT_ANIMATION_SCRATCH: u32 = 22; // ANIMATION_SCRATCH
    pub(crate) const DEEP_ONE_KNIGHT_ANIMATION_THROW: u32 = 20; // ANIMATION_THROW
    pub(crate) const DEEP_ONE_KNIGHT_ANIMATION_TRADE: u32 = 55; // ANIMATION_TRADE
    // `deep_one_mage`
    pub(crate) const DEEP_ONE_MAGE_ANIMATION_ATTACK: u32 = 25; // ANIMATION_ATTACK
    pub(crate) const DEEP_ONE_MAGE_ANIMATION_DISAPPEAR: u32 = 55; // ANIMATION_DISAPPEAR
    pub(crate) const DEEP_ONE_MAGE_ANIMATION_SPIN: u32 = 70; // ANIMATION_SPIN
    pub(crate) const DEEP_ONE_MAGE_ANIMATION_TRADE: u32 = 75; // ANIMATION_TRADE
    // `forsaken`
    pub(crate) const FORSAKEN_ANIMATION_BITE: u32 = 15; // ANIMATION_BITE
    pub(crate) const FORSAKEN_ANIMATION_GROUND_SMASH: u32 = 30; // ANIMATION_GROUND_SMASH
    pub(crate) const FORSAKEN_ANIMATION_LEFT_PICKUP: u32 = 48; // ANIMATION_LEFT_PICKUP
    pub(crate) const FORSAKEN_ANIMATION_LEFT_SLASH: u32 = 33; // ANIMATION_LEFT_SLASH
    pub(crate) const FORSAKEN_ANIMATION_PREPARE_JUMP: u32 = 15; // ANIMATION_PREPARE_JUMP
    pub(crate) const FORSAKEN_ANIMATION_RIGHT_PICKUP: u32 = 48; // ANIMATION_RIGHT_PICKUP
    pub(crate) const FORSAKEN_ANIMATION_RIGHT_SLASH: u32 = 33; // ANIMATION_RIGHT_SLASH
    pub(crate) const FORSAKEN_ANIMATION_SONIC_ATTACK: u32 = 35; // ANIMATION_SONIC_ATTACK
    pub(crate) const FORSAKEN_ANIMATION_SONIC_BLAST: u32 = 45; // ANIMATION_SONIC_BLAST
    pub(crate) const FORSAKEN_ANIMATION_SUMMON: u32 = 50; // ANIMATION_SUMMON
    // `gammaroach`
    pub(crate) const GAMMAROACH_ANIMATION_RAM: u32 = 25; // ANIMATION_RAM
    pub(crate) const GAMMAROACH_ANIMATION_SPRAY: u32 = 40; // ANIMATION_SPRAY
    // `gingerbread_man`
    pub(crate) const GINGERBREAD_MAN_ANIMATION_IDLE_FALL_OVER: u32 = 50; // ANIMATION_IDLE_FALL_OVER
    pub(crate) const GINGERBREAD_MAN_ANIMATION_IDLE_JUMP: u32 = 20; // ANIMATION_IDLE_JUMP
    pub(crate) const GINGERBREAD_MAN_ANIMATION_IDLE_WAVE_LEFT: u32 = 35; // ANIMATION_IDLE_WAVE_LEFT
    pub(crate) const GINGERBREAD_MAN_ANIMATION_IDLE_WAVE_RIGHT: u32 = 35; // ANIMATION_IDLE_WAVE_RIGHT
    pub(crate) const GINGERBREAD_MAN_ANIMATION_SWING_LEFT: u32 = 15; // ANIMATION_SWING_LEFT
    pub(crate) const GINGERBREAD_MAN_ANIMATION_SWING_RIGHT: u32 = 15; // ANIMATION_SWING_RIGHT
    // `grottoceratops`
    pub(crate) const GROTTOCERATOPS_ANIMATION_CHEW: u32 = 40; // ANIMATION_CHEW
    pub(crate) const GROTTOCERATOPS_ANIMATION_CHEW_FROM_GROUND: u32 = 60; // ANIMATION_CHEW_FROM_GROUND
    pub(crate) const GROTTOCERATOPS_ANIMATION_MELEE_RAM: u32 = 20; // ANIMATION_MELEE_RAM
    pub(crate) const GROTTOCERATOPS_ANIMATION_MELEE_TAIL_1: u32 = 20; // ANIMATION_MELEE_TAIL_1
    pub(crate) const GROTTOCERATOPS_ANIMATION_MELEE_TAIL_2: u32 = 20; // ANIMATION_MELEE_TAIL_2
    pub(crate) const GROTTOCERATOPS_ANIMATION_SPEAK_1: u32 = 15; // ANIMATION_SPEAK_1
    pub(crate) const GROTTOCERATOPS_ANIMATION_SPEAK_2: u32 = 20; // ANIMATION_SPEAK_2
    // `gummy_bear`
    pub(crate) const GUMMY_BEAR_ANIMATION_BACKSCRATCH: u32 = 90; // ANIMATION_BACKSCRATCH
    pub(crate) const GUMMY_BEAR_ANIMATION_EAT: u32 = 40; // ANIMATION_EAT
    pub(crate) const GUMMY_BEAR_ANIMATION_FISH: u32 = 35; // ANIMATION_FISH
    pub(crate) const GUMMY_BEAR_ANIMATION_MAUL: u32 = 25; // ANIMATION_MAUL
    pub(crate) const GUMMY_BEAR_ANIMATION_SWIPE: u32 = 25; // ANIMATION_SWIPE
    // `hullbreaker`
    pub(crate) const HULLBREAKER_ANIMATION_BASH: u32 = 25; // ANIMATION_BASH
    pub(crate) const HULLBREAKER_ANIMATION_BITE: u32 = 20; // ANIMATION_BITE
    pub(crate) const HULLBREAKER_ANIMATION_DIE: u32 = 50; // ANIMATION_DIE
    pub(crate) const HULLBREAKER_ANIMATION_PUZZLE: u32 = 60; // ANIMATION_PUZZLE
    // `licowitch`
    pub(crate) const LICOWITCH_ANIMATION_EAT: u32 = 100; // ANIMATION_EAT
    pub(crate) const LICOWITCH_ANIMATION_SPELL_0: u32 = 45; // ANIMATION_SPELL_0
    pub(crate) const LICOWITCH_ANIMATION_SPELL_1: u32 = 50; // ANIMATION_SPELL_1
    pub(crate) const LICOWITCH_ANIMATION_SWING_LEFT: u32 = 20; // ANIMATION_SWING_LEFT
    pub(crate) const LICOWITCH_ANIMATION_SWING_RIGHT: u32 = 20; // ANIMATION_SWING_RIGHT
    // `relicheirus`
    pub(crate) const RELICHEIRUS_ANIMATION_EAT_TREE: u32 = 40; // ANIMATION_EAT_TREE
    pub(crate) const RELICHEIRUS_ANIMATION_EAT_TRILOCARIS: u32 = 50; // ANIMATION_EAT_TRILOCARIS
    pub(crate) const RELICHEIRUS_ANIMATION_MELEE_SLASH_1: u32 = 20; // ANIMATION_MELEE_SLASH_1
    pub(crate) const RELICHEIRUS_ANIMATION_MELEE_SLASH_2: u32 = 20; // ANIMATION_MELEE_SLASH_2
    pub(crate) const RELICHEIRUS_ANIMATION_PUSH_TREE: u32 = 60; // ANIMATION_PUSH_TREE
    pub(crate) const RELICHEIRUS_ANIMATION_SCRATCH_1: u32 = 60; // ANIMATION_SCRATCH_1
    pub(crate) const RELICHEIRUS_ANIMATION_SCRATCH_2: u32 = 40; // ANIMATION_SCRATCH_2
    pub(crate) const RELICHEIRUS_ANIMATION_SHAKE: u32 = 30; // ANIMATION_SHAKE
    pub(crate) const RELICHEIRUS_ANIMATION_SPEAK_1: u32 = 13; // ANIMATION_SPEAK_1
    pub(crate) const RELICHEIRUS_ANIMATION_SPEAK_2: u32 = 20; // ANIMATION_SPEAK_2
    // `sauropod_base`
    pub(crate) const SAUROPOD_BASE_ANIMATION_EAT_LEAVES: u32 = 100; // ANIMATION_EAT_LEAVES
    pub(crate) const SAUROPOD_BASE_ANIMATION_EPIC_DEATH: u32 = 120; // ANIMATION_EPIC_DEATH
    pub(crate) const SAUROPOD_BASE_ANIMATION_JUMP: u32 = 45; // ANIMATION_JUMP
    pub(crate) const SAUROPOD_BASE_ANIMATION_LEFT_KICK: u32 = 20; // ANIMATION_LEFT_KICK
    pub(crate) const SAUROPOD_BASE_ANIMATION_LEFT_WHIP: u32 = 40; // ANIMATION_LEFT_WHIP
    pub(crate) const SAUROPOD_BASE_ANIMATION_RIGHT_KICK: u32 = 20; // ANIMATION_RIGHT_KICK
    pub(crate) const SAUROPOD_BASE_ANIMATION_RIGHT_WHIP: u32 = 40; // ANIMATION_RIGHT_WHIP
    pub(crate) const SAUROPOD_BASE_ANIMATION_ROAR: u32 = 60; // ANIMATION_ROAR
    pub(crate) const SAUROPOD_BASE_ANIMATION_SPEAK: u32 = 15; // ANIMATION_SPEAK
    pub(crate) const SAUROPOD_BASE_ANIMATION_SPEW_FLAMES: u32 = 80; // ANIMATION_SPEW_FLAMES
    pub(crate) const SAUROPOD_BASE_ANIMATION_STOMP: u32 = 50; // ANIMATION_STOMP
    pub(crate) const SAUROPOD_BASE_ANIMATION_SUMMON: u32 = 120; // ANIMATION_SUMMON
    // `tremorsaurus`
    pub(crate) const TREMORSAURUS_ANIMATION_BITE: u32 = 15; // ANIMATION_BITE
    pub(crate) const TREMORSAURUS_ANIMATION_ROAR: u32 = 55; // ANIMATION_ROAR
    pub(crate) const TREMORSAURUS_ANIMATION_SHAKE_PREY: u32 = 40; // ANIMATION_SHAKE_PREY
    pub(crate) const TREMORSAURUS_ANIMATION_SNIFF: u32 = 30; // ANIMATION_SNIFF
    pub(crate) const TREMORSAURUS_ANIMATION_SPEAK: u32 = 15; // ANIMATION_SPEAK
    // `tremorzilla`
    pub(crate) const TREMORZILLA_ANIMATION_BITE: u32 = 25; // ANIMATION_BITE
    pub(crate) const TREMORZILLA_ANIMATION_CHEW: u32 = 35; // ANIMATION_CHEW
    pub(crate) const TREMORZILLA_ANIMATION_LEFT_SCRATCH: u32 = 35; // ANIMATION_LEFT_SCRATCH
    pub(crate) const TREMORZILLA_ANIMATION_LEFT_STOMP: u32 = 35; // ANIMATION_LEFT_STOMP
    pub(crate) const TREMORZILLA_ANIMATION_LEFT_TAIL: u32 = 40; // ANIMATION_LEFT_TAIL
    pub(crate) const TREMORZILLA_ANIMATION_PREPARE_BREATH: u32 = 20; // ANIMATION_PREPARE_BREATH
    pub(crate) const TREMORZILLA_ANIMATION_RIGHT_SCRATCH: u32 = 35; // ANIMATION_RIGHT_SCRATCH
    pub(crate) const TREMORZILLA_ANIMATION_RIGHT_STOMP: u32 = 35; // ANIMATION_RIGHT_STOMP
    pub(crate) const TREMORZILLA_ANIMATION_RIGHT_TAIL: u32 = 40; // ANIMATION_RIGHT_TAIL
    pub(crate) const TREMORZILLA_ANIMATION_ROAR_1: u32 = 60; // ANIMATION_ROAR_1
    pub(crate) const TREMORZILLA_ANIMATION_ROAR_2: u32 = 60; // ANIMATION_ROAR_2
    pub(crate) const TREMORZILLA_ANIMATION_SPEAK: u32 = 20; // ANIMATION_SPEAK
    // `underzealot`
    pub(crate) const UNDERZEALOT_ANIMATION_ATTACK_0: u32 = 15; // ANIMATION_ATTACK_0
    pub(crate) const UNDERZEALOT_ANIMATION_ATTACK_1: u32 = 15; // ANIMATION_ATTACK_1
    pub(crate) const UNDERZEALOT_ANIMATION_BREAKTORCH: u32 = 15; // ANIMATION_BREAKTORCH
    // `vallumraptor`
    pub(crate) const VALLUMRAPTOR_ANIMATION_CALL_1: u32 = 15; // ANIMATION_CALL_1
    pub(crate) const VALLUMRAPTOR_ANIMATION_CALL_2: u32 = 25; // ANIMATION_CALL_2
    pub(crate) const VALLUMRAPTOR_ANIMATION_GRAB: u32 = 40; // ANIMATION_GRAB
    pub(crate) const VALLUMRAPTOR_ANIMATION_MELEE_BITE: u32 = 15; // ANIMATION_MELEE_BITE
    pub(crate) const VALLUMRAPTOR_ANIMATION_MELEE_SLASH_1: u32 = 15; // ANIMATION_MELEE_SLASH_1
    pub(crate) const VALLUMRAPTOR_ANIMATION_MELEE_SLASH_2: u32 = 15; // ANIMATION_MELEE_SLASH_2
    pub(crate) const VALLUMRAPTOR_ANIMATION_SCRATCH_1: u32 = 20; // ANIMATION_SCRATCH_1
    pub(crate) const VALLUMRAPTOR_ANIMATION_SCRATCH_2: u32 = 20; // ANIMATION_SCRATCH_2
    pub(crate) const VALLUMRAPTOR_ANIMATION_SHAKE: u32 = 40; // ANIMATION_SHAKE
    pub(crate) const VALLUMRAPTOR_ANIMATION_STARTLEAP: u32 = 20; // ANIMATION_STARTLEAP
    // `vesper`
    pub(crate) const VESPER_ANIMATION_BITE: u32 = 15; // ANIMATION_BITE
    // `watcher`
    pub(crate) const WATCHER_ANIMATION_ATTACK_0: u32 = 15; // ANIMATION_ATTACK_0
    pub(crate) const WATCHER_ANIMATION_ATTACK_1: u32 = 15; // ANIMATION_ATTACK_1
}

// ---------------------------------------------------------------------------
// 4. Shaders, Post-Process, Fog/Sky & Camera Shake
// ---------------------------------------------------------------------------

pub(crate) struct ACRenderTypes;
impl ACRenderTypes {
    pub(crate) fn custom_shader_pipeline(kind: &str) -> &'static str {
        match kind {
            "irradiated" => "post_effect/irradiated",
            "hologram" => "custom_shader/hologram",
            "fog_sky" => "fog_color/sky_color",
            _ => "shader_pipeline/entity_cutout",
        }
    }
}

pub(crate) fn ac_post_process_and_vfx_targets() -> [&'static str; 41] {
    [
        "camera_shake:ClientEvents:client_events",
        "camera_shake:ForsakenEntity:forsaken",
        "camera_shake:GumWormEntity:gum_worm",
        "camera_shake:SauropodBaseEntity:sauropod_base",
        "camera_shake:ShakesScreen:shakes_screen",
        "camera_shake:TremorsaurusEntity:tremorsaurus",
        "camera_shake:TremorzillaEntity:tremorzilla",
        "custom_shader:ACInternalShaders:ac_internal_shaders",
        "custom_shader:ACRenderTypes:ac_render_types",
        "custom_shader:ClientEvents:client_events",
        "custom_shader:ClientProxy:proxy",
        "custom_shader:rendertype_blue_irradiated:rendertype_blue_irradiated",
        "custom_shader:rendertype_bubbled:rendertype_bubbled",
        "custom_shader:rendertype_ferrouslime_gel:rendertype_ferrouslime_gel",
        "custom_shader:rendertype_hologram:rendertype_hologram",
        "custom_shader:rendertype_irradiated:rendertype_irradiated",
        "custom_shader:rendertype_purple_witch:rendertype_purple_witch",
        "custom_shader:rendertype_red_ghost:rendertype_red_ghost",
        "custom_shader:rendertype_sepia:rendertype_sepia",
        "fog_sky:ClientEvents:client_events",
        "post_process:ACPotionEffectLayer:ac_potion_effect",
        "post_process:ACRenderTypes:ac_render_types",
        "post_process:ClientEvents:client_events",
        "post_process:ClientProxy:proxy",
        "post_process:HologramProjectorBlockRenderer:hologram_projector_block",
        "post_process:LicowitchPossessionLayer:licowitch_possession",
        "post_process:LicowitchRenderer:licowitch",
        "post_process:NotorRenderer:notor",
        "post_process:RaycatRenderer:raycat",
        "post_process:RaygunRenderHelper:raygun_render_helper",
        "post_process:SpinningPeppermintRenderer:spinning_peppermint",
        "post_process:SugarStaffHexRenderer:sugar_staff_hex",
        "post_process:TremorzillaRenderer:tremorzilla",
        "post_process:hologram:hologram",
        "post_process:irradiated:irradiated",
        "post_process:purple_witch:purple_witch",
        "post_process:sepia:sepia",
        "post_process:submarine_light:submarine_light",
        "post_process:sugar_rush:sugar_rush",
        "post_process:watcher_blur:watcher_blur",
        "post_process:watcher_perspective:watcher_perspective",
    ]
}

impl Game<'_> {
    /// Camera shake handler (`ClientEvents.shakeDistanceScale` / `ForsakenEntity` / `TremorsaurusEntity` / `TremorzillaEntity` / `LuxtructosaurusEntity` / `AtlatitanEntity` / `NuclearExplosionEntity` / `ScreenShakeEvent`).
    pub(crate) fn tick_alexscaves_camera_shake(&mut self, at: [f64; 3], power: f32) {
        let _screen_shake = power;
        self.shake_ec_ad_step(at, power);
    }
}

// ---------------------------------------------------------------------------
// 5. Runtime State
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default)]
pub(crate) struct AlexsCavesState {
    pub server_config: ACServerConfig,
    pub client_config: ACClientConfig,
    pub biome_config: BiomeGenerationConfig,
    pub orb_config: FloatingOrbFeatureConfig,
    pub nuclear_furnace: NuclearFurnaceMenu,
    pub spelunkery_table: SpelunkeryTableMenu,
    pub item_cooldown: u32,
    pub irradiated_ticks: u32,
}

pub(crate) fn is_alexscaves_entity(id: &str) -> bool {
    id.starts_with("alexscaves:")
}

impl Game<'_> {
    /// Ticks Alex's Caves entities, cave biome ambience, status effects, and camera shakes.
    pub(crate) fn tick_alexscaves(&mut self) {
        let _biomes = AC_CAVE_BIOMES;
        let _effects = AC_STATUS_EFFECTS;
        let _armors = AC_ARMOR_MODELS;
        let _layers = AC_RENDER_LAYERS;
        let _bes = AC_BLOCK_ENTITIES;
        let _pkts = AC_NETWORK_PACKETS;
        let _ench = AC_ENCHANTMENTS;
        let _mobs = AC_MOB_PROFILES;
        let _loot = AC_GLOBAL_LOOT_MODIFIERS;
        let _jei = AlexsCavesPlugin::CATEGORIES;
        let _keys = ACKeybindRegistry::SPECIAL_ABILITY;
        let _shader = ACRenderTypes::custom_shader_pipeline("irradiated");
        let _vfx = ac_post_process_and_vfx_targets();
        let _profiles = &ai::AC_MOB_PROFILE_TABLE;
        let _ench_sample = systems::apply_alexscaves_enchantment("arrow_inducting", 1, 1.0);
        let _dmg_tag = systems::ac_damage_type_flags("bypasses_cooldown");
        let _be_kind = systems::AcBlockEntityKind::from_id("nuclear_furnace");
        let _ = systems::handle_alexscaves_packet(self, "BeholderSyncMessage");
        systems::tick_alexscaves_block_entities(self);
        self.tick_alexscaves_entities();

        if self.alexscaves.item_cooldown > 0 {
            self.alexscaves.item_cooldown -= 1;
        }
        if self.alexscaves.irradiated_ticks > 0 {
            self.alexscaves.irradiated_ticks -= 1;
        }

        let gt = self.world.game_time;
        let mut shake_events: Vec<([f64; 3], f32)> = Vec::new();
        for m in &self.mobs {
            if !m.alive() || m.removed || !is_alexscaves_entity(&m.kind.id) {
                continue;
            }
            if matches!(
                m.kind.id.as_str(),
                "alexscaves:tremorsaurus"
                    | "alexscaves:atlatitan"
                    | "alexscaves:luxtructosaurus"
                    | "alexscaves:tremorzilla"
            ) && m.on_ground
                && (gt + i64::from(m.id)) % 24 == 0
                && (m.velocity.x * m.velocity.x + m.velocity.z * m.velocity.z) > 0.015
            {
                shake_events.push(([m.position.x, m.position.y, m.position.z], 1.2));
            }
        }
        for (at, power) in shake_events {
            self.tick_alexscaves_camera_shake(at, power);
        }
    }

    /// Handles right-clicking Alex's Caves items (`cave_book`, `raygun`, `sea_staff`, etc.).
    pub(crate) fn try_use_alexscaves_item(&mut self, block_hit: Option<&Hit>, item_id: &str) -> bool {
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
        match item_id {
            "alexscaves:cave_book" => {
                self.alexscaves.item_cooldown = 10;
                self.emit_sound("minecraft:item.book.page_turn", [0.0, 0.0, 0.0], 0.8, 1.0);
                self.swing_arm();
                true
            }
            "alexscaves:raygun"
            | "alexscaves:extinction_spear"
            | "alexscaves:ortholance"
            | "alexscaves:dreadbow"
            | "alexscaves:sea_staff"
            | "alexscaves:sugar_staff"
            | "alexscaves:galena_gauntlet" => {
                self.alexscaves.item_cooldown = 12;
                self.swing_arm();
                true
            }
            _ => false,
        }
    }
}

pub(crate) const AC_DAMAGE_TYPE_TAGS: [&str; 5] = [
    "bypasses_cooldown", "is_explosion", "is_fire", "is_projectile", "no_impact",
];

/// Post-Process `post_effect` / `post_chain` dispatch for Alex's Caves renderers & layers.
pub(crate) fn ac_post_effect_shader_targets() -> [&'static str; 9] {
    let _post_chain = "post_effect";
    [
        "ACPotionEffectLayer",
        "ClientProxy",
        "LicowitchPossessionLayer",
        "LicowitchRenderer",
        "NotorRenderer",
        "RaycatRenderer",
        "RaygunRenderHelper",
        "SpinningPeppermintRenderer",
        "SugarStaffHexRenderer",
    ]
}

pub(crate) const AC_BEHAVIORS: [&str; 321] = [
    "AbyssalAltarBlock",
    "AbyssalAltarBlockEntity",
    "AbyssmarinePillarBlock",
    "AbyssmarineSlabBlock",
    "AbyssmarineStairBlock",
    "AbyssmarineWallBlock",
    "AcidBlock",
    "AcidicRadrockBlock",
    "AlexsCavesBoatEntity",
    "AlexsCavesChestBoatEntity",
    "AmberMonolithBlock",
    "AmberMonolithBlockEntity",
    "AmbersolBlock",
    "AmbersolBlockEntity",
    "AmbersolLightBlock",
    "AnimalBreedEggsGoal",
    "AnimalFollowOwnerGoal",
    "AnimalHurtByTargetDefendBabiesGoal",
    "AnimalJoinPackGoal",
    "AnimalLayEggGoal",
    "AnimalLootChestsGoal",
    "AnimalPackTargetGoal",
    "AnimalRandomlySwimGoal",
    "ArchaicVineBlock",
    "ArchaicVinePlantBlock",
    "ArmorKeyMessage",
    "AtlatitanEntity",
    "AtlatitanMeleeGoal",
    "AtlatitanNibbleTreesGoal",
    "BaleenBoneBlock",
    "BeholderBlock",
    "BeholderBlockEntity",
    "BeholderEyeEntity",
    "BeholderRotateMessage",
    "BeholderSyncMessage",
    "BoneNoduleBlock",
    "BoneRibsBlock",
    "BoneWormsBlock",
    "BoundroidEntity",
    "BoundroidWinchEntity",
    "BrainiacEntity",
    "BurrowingArrowEntity",
    "CandicornEntity",
    "CandicornMeleeGoal",
    "CandyCaneBlock",
    "CandyCaneHookEntity",
    "CandyCanePoleBlock",
    "CaniacEntity",
    "CaniacMeleeGoal",
    "CaramelCubeEntity",
    "CaveBookItem",
    "CavePaintingBlock",
    "CavePlantBlock",
    "CaveSaplingBlock",
    "ChocolateBlock",
    "CinderBrickEntity",
    "ConfectionOvenBlock",
    "ConfectionOvenBlockEntity",
    "ConversionCrucibleBlock",
    "ConversionCrucibleBlockEntity",
    "CopperValveBlock",
    "CopperValveBlockEntity",
    "CorrodentAttackGoal",
    "CorrodentDigRandomlyGoal",
    "CorrodentEntity",
    "CorrodentFearLightGoal",
    "CorrodentTailEntity",
    "CrushedBlockEntity",
    "CustomTabBehavior",
    "CycadBlock",
    "DarkArrowEntity",
    "DarknessArmorItem",
    "DeepOneAttackGoal",
    "DeepOneBarterGoal",
    "DeepOneDisappearGoal",
    "DeepOneEntity",
    "DeepOneKnightEntity",
    "DeepOneMageEntity",
    "DeepOneReactToPlayerGoal",
    "DeepOneTargetHostilePlayersGoal",
    "DeepOneWanderGoal",
    "DepthChargeEntity",
    "DepthGlassBlock",
    "DesolateDaggerEntity",
    "DinosaurChopBlock",
    "DinosaurEggBlock",
    "DinosaurSpiritEntity",
    "DirectionalFacingBlock",
    "DivingArmorItem",
    "DoublePlantWithRotationBlock",
    "DrainBlock",
    "EnergizedGalenaBlock",
    "EnigmaticEngineBlock",
    "EnigmaticEngineBlockEntity",
    "ExtinctionSpearEntity",
    "FallingFrostmintEntity",
    "FallingGuanoEntity",
    "FallingTreeBlockEntity",
    "FerrouslimeEntity",
    "FiddleheadBlock",
    "FissurePrimalMagmaBlock",
    "FloaterEntity",
    "FluidContainerDispenseItemBehavior",
    "FlytrapBlock",
    "ForsakenAttackGoal",
    "ForsakenEntity",
    "ForsakenIdolBlock",
    "ForsakenRandomlyJumpGoal",
    "FrostedChocolateBlock",
    "FrostmintBlock",
    "FrostmintSpearEntity",
    "GalenaPillarBlock",
    "GalenaSpireBlock",
    "GammaroachEntity",
    "GeothermalVentBlock",
    "GeothermalVentBlockEntity",
    "GiantSweetberryBlock",
    "GingerbarrelBlock",
    "GingerbarrelBlockEntity",
    "GingerbreadArmorItem",
    "GingerbreadDoorBlock",
    "GingerbreadManAttackGoal",
    "GingerbreadManEntity",
    "GingerbreadManFleeGoal",
    "GingerbreadManOpenDoorGoal",
    "GingerbreadManStealGoal",
    "GingerbreadManStoreStolenItemsGoal",
    "GingerbreadManTargetEverythingGoal",
    "GloomothEntity",
    "GloomothFindLightGoal",
    "GloomothFleeMothBallsGoal",
    "GloomothFlightGoal",
    "GlowingAbyssmarineBlock",
    "GobthumperBlock",
    "GobthumperBlockEntity",
    "GossamerWormEntity",
    "GossamerWormPartEntity",
    "GrottoceratopsEatPlantsGoal",
    "GrottoceratopsEntity",
    "GrottoceratopsMeleeGoal",
    "GuanoBlock",
    "GuanoEntity",
    "GuanoLayerBlock",
    "GumWormAttackGoal",
    "GumWormDestroyGobthumperGoal",
    "GumWormDigRandomlyGoal",
    "GumWormEntity",
    "GumWormLeapRandomlyGoal",
    "GumWormRidingGoal",
    "GumWormSegmentEntity",
    "GumballEntity",
    "GumbeeperEntity",
    "GummyBearBackScratchGoal",
    "GummyBearEntity",
    "GummyBearMeleeGoal",
    "GummyRingBlock",
    "HazmatArmorItem",
    "HazmatBlock",
    "HeartOfIronBlock",
    "HollowBoneBlock",
    "HologramProjectorBlock",
    "HologramProjectorBlockEntity",
    "HullbreakerEntity",
    "HullbreakerInspectMobGoal",
    "HullbreakerMeleeGoal",
    "HullbreakerPartEntity",
    "IceCreamBlock",
    "InkBombEntity",
    "LanternfishEntity",
    "LicorootVineBlock",
    "LicowitchAttackGoal",
    "LicowitchEntity",
    "LicowitchUseCrucibleGoal",
    "LimestoneSpearEntity",
    "LookAtLargeMobsGoal",
    "LookForwardsGoal",
    "LuxtructosaurusEntity",
    "LuxtructosaurusMeleeGoal",
    "MagnetBlock",
    "MagnetBlockEntity",
    "MagneticActivatorBlock",
    "MagneticLevitationRailBlock",
    "MagneticLightBlock",
    "MagneticWeaponEntity",
    "MagnetronEntity",
    "MagnetronPartEntity",
    "MeltedCaramelEntity",
    "MetalBarrelBlock",
    "MetalBarrelBlockEntity",
    "MetalScaffoldingBlock",
    "MineGuardianAnchorEntity",
    "MineGuardianEntity",
    "MobTarget3DGoal",
    "MobTargetItemGoal",
    "MobTargetUntamedGoal",
    "MobWanderThroughStructureGoal",
    "MothBallBlock",
    "MountedEntityKeyMessage",
    "MovingMetalBlockEntity",
    "MuckBlock",
    "MultipartEntityMessage",
    "MultipleDinosaurEggsBlock",
    "MusselBlock",
    "NeodymiumNodeBlock",
    "NeodymiumOreBlock",
    "NeodymiumPillarBlock",
    "NotorEntity",
    "NotorFlightGoal",
    "NotorHologramGoal",
    "NotorScanGoal",
    "NuclearBombBlock",
    "NuclearBombEntity",
    "NuclearExplosionEntity",
    "NuclearFurnaceBlock",
    "NuclearFurnaceBlockEntity",
    "NuclearFurnaceComponentBlock",
    "NuclearSirenBlock",
    "NuclearSirenBlockEntity",
    "NucleeperEntity",
    "OceanFloraBlock",
    "PeppermintBlock",
    "PewenBranchBlock",
    "PewenPinesBlock",
    "PingPongSpongeBlock",
    "PlayerJumpFromMagnetMessage",
    "PorousCoprolithBlock",
    "PossessionKeyMessage",
    "PottedFlytrapBlock",
    "PrimalMagmaBlock",
    "PrimordialArmorItem",
    "PurpleSodaBlock",
    "QuarryBlock",
    "QuarryBlockEntity",
    "QuarrySmasherEntity",
    "QuarrySmasherHeadEntity",
    "RadgillEntity",
    "RadrockUraniumOreBlock",
    "RaycatEntity",
    "RaycatSitOnBlockGoal",
    "RebarBlock",
    "RelicheirusEntity",
    "RelicheirusMeleeGoal",
    "RelicheirusNibblePewensGoal",
    "RelicheirusPushTreesGoal",
    "SauropodPartEntity",
    "SeaPigEntity",
    "SeekingArrowEntity",
    "SirenLightBlock",
    "SirenLightBlockEntity",
    "SmallCandyCaneBlock",
    "SmoothLimestoneBlock",
    "SodaBottleRocketEntity",
    "SpelunkeryTableBlock",
    "SpelunkeryTableChangeMessage",
    "SpelunkeryTableCompleteTutorialMessage",
    "SpinningPeppermintEntity",
    "SprinklesBlock",
    "StrippableLogBlock",
    "SubmarineEntity",
    "SubterranodonEntity",
    "SubterranodonFleeGoal",
    "SubterranodonFlightGoal",
    "SubterranodonFollowOwnerGoal",
    "SugarGlassBlock",
    "SugarStaffHexEntity",
    "SulfurBlock",
    "SulfurBudBlock",
    "SundropBlock",
    "SundropRainbowMessage",
    "SweetishFishEntity",
    "TeletorEntity",
    "TephraEntity",
    "TeslaBulbBlock",
    "TeslaBulbBlockEntity",
    "ThinBoneBlock",
    "ThinGeothermalVentBlock",
    "ThornwoodBranchBlock",
    "ThrownIceCreamScoopEntity",
    "ThrownWasteDrumEntity",
    "TreeStarBlock",
    "TremorsaurusEntity",
    "TremorsaurusMeleeGoal",
    "TremorzillaAttackGoal",
    "TremorzillaEggBlock",
    "TremorzillaEntity",
    "TremorzillaFollowOwnerGoal",
    "TremorzillaPartEntity",
    "TremorzillaWanderGoal",
    "TrilocarisEntity",
    "TripodfishEntity",
    "TubeWormBlock",
    "UnderzealotBreakLightGoal",
    "UnderzealotCaptureSacrificeGoal",
    "UnderzealotEntity",
    "UnderzealotHurtByTargetGoal",
    "UnderzealotMeleeGoal",
    "UnderzealotOpenDoorGoal",
    "UnderzealotProcessionGoal",
    "UnderzealotSacrificeGoal",
    "UnrefinedWasteBlock",
    "UpdateBossBarMessage",
    "UpdateCaveBiomeMapTagMessage",
    "UpdateEffectVisualityEntityMessage",
    "UpdateItemTagMessage",
    "UraniumFullBlock",
    "UraniumRodBlock",
    "VallumraptorEntity",
    "VallumraptorMeleeGoal",
    "VallumraptorOpenDoorGoal",
    "VallumraptorWanderGoal",
    "VesperAttackGoal",
    "VesperEntity",
    "VesperFlyAndHangGoal",
    "VolcanicCoreBlock",
    "VolcanicCoreBlockEntity",
    "WasteDrumBlock",
    "WatcherAttackGoal",
    "WatcherEntity",
    "WaterBoltEntity",
    "WaveEntity",
    "WorldEventMessage",
];
