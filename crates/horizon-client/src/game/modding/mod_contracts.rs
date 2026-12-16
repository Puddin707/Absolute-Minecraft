// game-module-visibility: pub(crate)
//! Unified M1_6 modding runtime contracts for built-in and declarative mods.
//!
//! Covers:
//! - Pillar 1: Built-in per-`ItemStack` `DataComponent` registry, typed stack helpers,
//!   and the Curios client-server sync bridge.
//! - Pillar 2: Built-in active ability keybinds (`BuiltinAbilityKey`) and `AbilityHandler`
//!   dispatch over `horizon:mod_ability`.
//! - Pillar 3: Declarative/native mod hooks for Attributes, MobEffects, Potions,
//!   Enchantments (jump/mining/knockback/post_attack/tick), GlobalLootModifiers,
//!   Advancement triggers, CustomRecipeTypes & JEI categories (`ec_ad:archie_trade`,
//!   `alexsmobs:capsid_recipes`), and mod tick dispatch.

use crate::game::{
    Game,
    native_hooks::{NativeRecipeLayout, NativeRecipeResult, NativeRecipeView},
};
use horizon_client::{
    crafting::CustomRecipePayload,
    items::{ItemInfo, ItemStack},
    keymapping::{AbilityKeySpec, AbilityTriggerMode},
    lang,
    mobs::Who,
    mod_list::{KeyConflictContext as ListKeyConflictContext, KeyMapping},
};
use horizon_core::nbt::Tag;
use horizon_core::random::LegacyRandom;
use horizon_items::custom_components::{
    ComponentError, StackComponent, StackCooldown, StackFlags, StackPos, StackProgress,
};
use horizon_protocol::{
    curios_sync::{CuriosSyncServerbound, encode_serverbound},
    mod_abilities::{AbilityActionPacket, AbilityTriggerKind, encode as encode_ability},
    packets::{configuration::CustomPayload, play::Serverbound as S},
};
use serde_json::Value;
use std::collections::{BTreeSet, HashMap};
use std::sync::{LazyLock, Once, RwLock};

// ---------------------------------------------------------------------------
// Pillar 1: Built-in DataComponents & Per-Stack Helpers + Curios Sync Bridge
// ---------------------------------------------------------------------------

/// Sorted, deterministic list of built-in mod `DataComponent` type IDs registered
/// at startup before `content_identity` and `SyncData` freeze.
const BUILTIN_COMPONENT_TYPES: &[&str] = &[
    "artifacts:broken_components",
    "artifacts:disabled_by_toggle",
    "artifacts:disabled_consumable",
    "artifacts:indestructible",
    "artifacts:toggle_key",
    "curios:slot_data",
    "horizon:cooldown",
    "horizon:flags",
    "horizon:pos",
    "horizon:progress",
    "relics:charges",
    "relics:cooldown",
    "relics:data",
    "relics:mode_flags",
    "relics:stored_entries",
    "waystones:attunement",
    "waystones:bound_target",
    "waystones:feather_links",
    "waystones:return_target",
];

pub(in crate::game) fn builtin_component_types() -> &'static [&'static str] {
    BUILTIN_COMPONENT_TYPES
}

/// Reads per-stack leveling/ability state (`relics:data` / `horizon:progress`).
#[allow(dead_code)] // Consumed in M2-M5
pub(in crate::game) fn stack_progress(
    stack: &ItemStack,
    info: Option<&ItemInfo>,
) -> Option<StackProgress> {
    stack
        .custom_component("relics:data", info)
        .and_then(StackProgress::from_tag)
        .or_else(|| stack.get_typed_component::<StackProgress>(info))
}

/// Writes per-stack leveling/ability state under `relics:data`.
#[allow(dead_code)] // Consumed in M2-M5
pub(in crate::game) fn set_stack_progress(
    stack: &mut ItemStack,
    progress: &StackProgress,
    info: Option<&ItemInfo>,
) -> Result<(), ComponentError> {
    stack.set_custom_component("relics:data", progress.to_tag(), info)
}

/// Reads per-stack cooldown state (`relics:cooldown` / `horizon:cooldown`).
#[allow(dead_code)] // Consumed in M2-M5
pub(in crate::game) fn stack_cooldown(
    stack: &ItemStack,
    info: Option<&ItemInfo>,
) -> Option<StackCooldown> {
    stack
        .custom_component("relics:cooldown", info)
        .and_then(StackCooldown::from_tag)
        .or_else(|| stack.get_typed_component::<StackCooldown>(info))
}

/// Writes per-stack cooldown state under `relics:cooldown`.
#[allow(dead_code)] // Consumed in M2-M5
pub(in crate::game) fn set_stack_cooldown(
    stack: &mut ItemStack,
    cooldown: &StackCooldown,
    info: Option<&ItemInfo>,
) -> Result<(), ComponentError> {
    stack.set_custom_component("relics:cooldown", cooldown.to_tag(), info)
}

/// Reads per-stack mode/toggle flags (`relics:mode_flags` / `horizon:flags`).
#[allow(dead_code)] // Consumed in M2-M5
pub(in crate::game) fn stack_flags(
    stack: &ItemStack,
    info: Option<&ItemInfo>,
) -> Option<StackFlags> {
    stack
        .custom_component("relics:mode_flags", info)
        .and_then(StackFlags::from_tag)
        .or_else(|| stack.get_typed_component::<StackFlags>(info))
}

/// Updates a single boolean toggle flag on a stack under `relics:mode_flags`.
#[allow(dead_code)] // Consumed in M2-M5
pub(in crate::game) fn set_stack_flag(
    stack: &mut ItemStack,
    flag: &str,
    enabled: bool,
    info: Option<&ItemInfo>,
) -> Result<(), ComponentError> {
    let mut flags = stack_flags(stack, info).unwrap_or_default();
    flags.0.insert(flag.to_owned(), enabled);
    stack.set_custom_component("relics:mode_flags", flags.to_tag(), info)
}

/// Reads per-stack world position (`waystones:bound_target` / `horizon:pos`).
#[allow(dead_code)] // Consumed in M2-M5
pub(in crate::game) fn stack_pos(stack: &ItemStack, info: Option<&ItemInfo>) -> Option<StackPos> {
    stack
        .custom_component("waystones:bound_target", info)
        .and_then(StackPos::from_tag)
        .or_else(|| stack.get_typed_component::<StackPos>(info))
}

/// Writes per-stack world position under `waystones:bound_target`.
#[allow(dead_code)] // Consumed in M2-M5
pub(in crate::game) fn set_stack_pos(
    stack: &mut ItemStack,
    pos: &StackPos,
    info: Option<&ItemInfo>,
) -> Result<(), ComponentError> {
    stack.set_custom_component("waystones:bound_target", pos.to_tag(), info)
}

/// Callback invoked when Curios slots synchronize on the client (`entity_id`, `is_local`, `slots`).
pub(in crate::game) type CuriosSyncCallback =
    for<'r> fn(&mut Game<'r>, i32, bool, &[(u16, Option<ItemStack>)]);

#[allow(dead_code)] // Consumed in M2-M5
pub(in crate::game) fn register_curios_sync_callback(cb: CuriosSyncCallback) {
    ensure_builtin_contracts();
    let mut guard = CONTRACTS.write().unwrap_or_else(|e| e.into_inner());
    guard.curios_sync_callbacks.push(cb);
}

impl Game<'_> {
    /// Applies inbound `horizon:curios_sync` slots for the local player (`self.curios.slots`)
    /// or a remote player's wearable state (`remote.curios_by_entity`), then notifies registered observers.
    pub(in crate::game) fn on_curios_slots_synced(
        &mut self,
        entity_id: i32,
        replace: bool,
        slots: Vec<(u16, Option<ItemStack>)>,
    ) {
        let is_local = self
            .remote
            .as_ref()
            .is_some_and(|r| r.entity_id == entity_id);
        if is_local {
            if replace {
                for cell in &mut self.curios.slots {
                    *cell = None;
                }
            }
            for (slot, stack) in &slots {
                if let Some(cell) = self.curios.slots.get_mut(usize::from(*slot)) {
                    *cell = stack.clone();
                }
            }
            self.sync_local_curios_wearables();
        } else if let Some(r) = self.remote.as_mut() {
            let target = r.curios_by_entity.entry(entity_id).or_default();
            if replace {
                target.clear();
            }
            for (slot, stack) in &slots {
                let idx = usize::from(*slot);
                if target.len() <= idx {
                    target.resize(idx + 1, None);
                }
                target[idx] = stack.clone();
            }
            if entity_id >= 0 {
                let wearables = super::builtin_curios::build_render_curios(target, None);
                horizon_client::mobs::render::set_equipped_curios(entity_id as u32, wearables);
            }
        }
        let callbacks = {
            let guard = CONTRACTS.read().unwrap_or_else(|e| e.into_inner());
            guard.curios_sync_callbacks.clone()
        };
        for cb in callbacks {
            cb(self, entity_id, is_local, &slots);
        }
    }

    /// Sends a Curios slot click packet to the server when playing remotely.
    #[allow(dead_code)] // Consumed in M2-M5
    pub(in crate::game) fn curios_slot_click(
        &self,
        slot: u16,
        right_click: bool,
        shift: bool,
    ) -> bool {
        if self.remote.is_none() {
            return false;
        }
        let carried = self.hashed_stack(&self.carried);
        let Ok(data) = encode_serverbound(&CuriosSyncServerbound::ClickSlot {
            slot,
            right_click,
            shift,
            carried,
        }) else {
            return false;
        };
        self.send_play(S::CustomPayload(CustomPayload {
            channel: horizon_protocol::curios_sync::CHANNEL.to_owned(),
            data,
        }))
    }

    /// Sends a creative Curios slot set packet to the server when playing remotely.
    #[allow(dead_code)] // Consumed in M2-M5
    pub(in crate::game) fn curios_creative_set(&self, slot: u16, item: Option<&ItemStack>) -> bool {
        if self.remote.is_none() {
            return false;
        }
        let wire_item = self.to_network(&item.cloned());
        let Ok(data) = encode_serverbound(&CuriosSyncServerbound::SetCreativeCurioSlot {
            slot,
            item: wire_item,
        }) else {
            return false;
        };
        self.send_play(S::CustomPayload(CustomPayload {
            channel: horizon_protocol::curios_sync::CHANNEL.to_owned(),
            data,
        }))
    }

    /// Sends a Curios quick-equip packet for an inventory slot.
    #[allow(dead_code)] // Consumed in M2-M5
    pub(in crate::game) fn curios_quick_equip(&self, inventory_slot: u16) -> bool {
        if self.remote.is_none() {
            return false;
        }
        let Ok(data) = encode_serverbound(&CuriosSyncServerbound::QuickEquip { inventory_slot })
        else {
            return false;
        };
        self.send_play(S::CustomPayload(CustomPayload {
            channel: horizon_protocol::curios_sync::CHANNEL.to_owned(),
            data,
        }))
    }

    /// Reads synced Curios slots for a remote player entity (empty slice if unknown).
    #[allow(dead_code)] // Consumed in M2-M5
    pub(in crate::game) fn remote_curio_slots(&self, entity_id: i32) -> &[Option<ItemStack>] {
        self.remote
            .as_ref()
            .and_then(|r| r.curios_by_entity.get(&entity_id))
            .map_or(&[], Vec::as_slice)
    }
}

// ---------------------------------------------------------------------------
// Pillar 2: Active Ability Keybinds & Dispatch
// ---------------------------------------------------------------------------

/// Built-in mod active-ability keybind descriptor.
#[derive(Clone, Debug)]
pub(in crate::game) struct BuiltinAbilityKey {
    pub mod_id: &'static str,
    pub key_id: &'static str,
    pub ability_id: &'static str,
    pub label_key: &'static str,
    pub category_key: &'static str,
    pub default_key: &'static str,
    pub default_modifiers: u32,
    pub context: mod_api::KeyConflictContext,
    pub mode: AbilityTriggerMode,
}

/// Context handed to an [`AbilityHandler`] on the server/integrated host.
#[derive(Clone, Copy, Debug)]
#[allow(dead_code)] // Consumed in M2-M5
pub(in crate::game) struct AbilityDispatchContext<'a> {
    pub player_uuid: u128,
    pub mod_id: &'a str,
    pub ability_id: &'a str,
    pub item_id: Option<&'a str>,
    pub slot: Option<u16>,
    pub kind: AbilityTriggerKind,
}

pub(in crate::game) type AbilityHandler = for<'r> fn(&mut Game<'r>, &AbilityDispatchContext<'_>);

impl Game<'_> {
    /// Encodes and sends an active mod ability trigger/toggle packet over `horizon:mod_ability`.
    pub(in crate::game) fn send_mod_ability_action(&self, packet: &AbilityActionPacket) -> bool {
        if self.remote.is_none() {
            return false;
        }
        let Ok(data) = encode_ability(packet) else {
            return false;
        };
        self.send_play(S::CustomPayload(CustomPayload {
            channel: horizon_protocol::mod_abilities::CHANNEL.to_owned(),
            data,
        }))
    }

    /// Dispatches a received [`AbilityActionPacket`] to exact `(mod_id, ability_id)`
    /// or mod-wide `(mod_id, "*")` registered handlers.
    pub(in crate::game) fn dispatch_mod_ability(
        &mut self,
        player_uuid: u128,
        packet: &AbilityActionPacket,
    ) {
        ensure_builtin_contracts();
        let handler = {
            let guard = CONTRACTS.read().unwrap_or_else(|e| e.into_inner());
            guard
                .ability_handlers
                .get(&(packet.mod_id.clone(), packet.ability_id.clone()))
                .copied()
                .or_else(|| {
                    guard
                        .ability_handlers
                        .get(&(packet.mod_id.clone(), "*".to_owned()))
                        .copied()
                })
        };
        if let Some(handler) = handler {
            let ctx = AbilityDispatchContext {
                player_uuid,
                mod_id: &packet.mod_id,
                ability_id: &packet.ability_id,
                item_id: packet.item_id.as_deref(),
                slot: packet.slot,
                kind: packet.kind,
            };
            handler(self, &ctx);
        }
    }
}

// ---------------------------------------------------------------------------
// Pillar 3: Declarative & Native Mod Contracts Registry
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub(in crate::game) struct AttributeContract {
    pub id: String,
    pub default: f64,
    pub min: f64,
    pub max: f64,
    pub sync_to_client: bool,
    pub entity_targets: Vec<(String, f64)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::game) struct ModPotionSpec {
    pub id: String,
    pub name: String,
    pub effects: Vec<(String, i32, i32)>,
}

pub(in crate::game) type PostAttackHookFn = for<'r> fn(&mut Game<'r>, &str, &Tag, u32, Who);
pub(in crate::game) type JumpBoostHookFn = for<'r> fn(&Game<'r>) -> f32;
pub(in crate::game) type MiningSpeedHookFn = for<'r> fn(&Game<'r>) -> f32;
pub(in crate::game) type KnockbackHookFn = for<'r> fn(&Game<'r>) -> f32;
pub(in crate::game) type EnchantTickHookFn = for<'r> fn(&mut Game<'r>);

#[derive(Clone, Copy)]
#[allow(dead_code)] // Consumed in M2-M5
pub(in crate::game) struct LootModifierContract {
    pub id: &'static str,
    pub priority: i32,
    pub apply: for<'r> fn(&Game<'r>, &str, &mut Vec<ItemStack>, &mut LegacyRandom),
}

pub(in crate::game) type AdvancementTriggerMatcher = for<'r> fn(&Game<'r>, &Value) -> bool;

#[derive(Clone, Debug, PartialEq, Eq)]
#[allow(dead_code)] // Consumed in M2-M5
pub(in crate::game) struct CustomRecipeTypeContract {
    pub id: String,
    pub category_key: String,
}

#[derive(Clone)]
pub(in crate::game) struct CustomJeiCategory {
    pub id: String,
    pub icon_id: String,
    pub name_key: String,
    pub collector: for<'r> fn(&Game<'r>, &str, bool) -> Vec<NativeRecipeView>,
}

pub(in crate::game) type ModTickHook = (
    &'static str,
    for<'r> fn(&mut Game<'r>) -> horizon_client::Result<()>,
);

#[derive(Default)]
pub(crate) struct ModContractsRegistry {
    pub(in crate::game) ability_keys: Vec<BuiltinAbilityKey>,
    pub(in crate::game) ability_handlers: HashMap<(String, String), AbilityHandler>,
    pub(in crate::game) curios_sync_callbacks: Vec<CuriosSyncCallback>,
    pub(in crate::game) attributes: Vec<AttributeContract>,
    pub(in crate::game) potions: Vec<ModPotionSpec>,
    pub(in crate::game) post_attack_hooks: HashMap<String, PostAttackHookFn>,
    pub(in crate::game) jump_boost_hooks: Vec<JumpBoostHookFn>,
    pub(in crate::game) mining_speed_hooks: Vec<MiningSpeedHookFn>,
    pub(in crate::game) knockback_hooks: Vec<KnockbackHookFn>,
    pub(in crate::game) enchant_tick_hooks: Vec<EnchantTickHookFn>,
    #[allow(dead_code)] // Consumed in M2-M5
    pub(in crate::game) loot_modifiers: Vec<LootModifierContract>,
    #[allow(dead_code)] // Consumed in M2-M5
    pub(in crate::game) advancement_triggers: HashMap<String, AdvancementTriggerMatcher>,
    pub(in crate::game) custom_recipe_types: Vec<CustomRecipeTypeContract>,
    pub(in crate::game) jei_categories: Vec<CustomJeiCategory>,
    #[allow(dead_code)] // Consumed in M2-M5
    pub(in crate::game) mod_tick_hooks: Vec<ModTickHook>,
}

impl ModContractsRegistry {
    pub(in crate::game) fn register_attribute(&mut self, contract: AttributeContract) {
        if !self.attributes.iter().any(|a| a.id == contract.id) {
            self.attributes.push(contract);
        }
    }

    #[allow(dead_code)] // Consumed in M2-M5
    pub(in crate::game) fn register_loot_modifier(&mut self, contract: LootModifierContract) {
        if !self.loot_modifiers.iter().any(|m| m.id == contract.id) {
            self.loot_modifiers.push(contract);
            self.loot_modifiers
                .sort_by(|a, b| b.priority.cmp(&a.priority).then_with(|| a.id.cmp(b.id)));
        }
    }

    pub(in crate::game) fn register_jei_category(&mut self, category: CustomJeiCategory) {
        if !self.jei_categories.iter().any(|c| c.id == category.id) {
            self.jei_categories.push(category);
        }
    }

    #[allow(dead_code)] // Consumed in M2-M5
    pub(in crate::game) fn register_advancement_trigger(
        &mut self,
        trigger_id: impl Into<String>,
        matcher: AdvancementTriggerMatcher,
    ) {
        self.advancement_triggers.insert(trigger_id.into(), matcher);
    }

    pub(in crate::game) fn register_custom_recipe_type(
        &mut self,
        contract: CustomRecipeTypeContract,
    ) {
        if !self.custom_recipe_types.iter().any(|c| c.id == contract.id) {
            self.custom_recipe_types.push(contract);
        }
    }
}

static CONTRACTS: LazyLock<RwLock<ModContractsRegistry>> =
    LazyLock::new(|| RwLock::new(ModContractsRegistry::default()));
static BUILTINS_INIT: Once = Once::new();

fn default_builtin_ability_keys() -> Vec<BuiltinAbilityKey> {
    use mod_api::KeyConflictContext::{Gui, InGame};
    vec![
        BuiltinAbilityKey {
            mod_id: "relics",
            key_id: "active_ability",
            ability_id: "relics:active_ability",
            label_key: "key.relics.active_ability",
            category_key: "key.categories.relics",
            default_key: "key.keyboard.v",
            default_modifiers: 0,
            context: InGame,
            mode: AbilityTriggerMode::Cast { emit_ticks: true },
        },
        BuiltinAbilityKey {
            mod_id: "relics",
            key_id: "active_abilities_list",
            ability_id: "relics:active_abilities_list",
            label_key: "key.relics.active_abilities_list",
            category_key: "key.categories.relics",
            default_key: "key.keyboard.left.alt",
            default_modifiers: 0,
            context: InGame,
            mode: AbilityTriggerMode::Cast { emit_ticks: false },
        },
        BuiltinAbilityKey {
            mod_id: "relics",
            key_id: "research_relic",
            ability_id: "relics:research_relic",
            label_key: "key.relics.research_relic",
            category_key: "key.categories.relics",
            default_key: "key.keyboard.left.shift",
            default_modifiers: 0,
            context: Gui,
            mode: AbilityTriggerMode::Cast { emit_ticks: false },
        },
        BuiltinAbilityKey {
            mod_id: "artifacts",
            key_id: "toggle_charm_of_shrinking",
            ability_id: "artifacts:charm_of_shrinking",
            label_key: "artifacts.key.charm_of_shrinking.toggle",
            category_key: "key.categories.artifacts",
            default_key: "key.keyboard.unknown",
            default_modifiers: 0,
            context: InGame,
            mode: AbilityTriggerMode::Toggle,
        },
        BuiltinAbilityKey {
            mod_id: "artifacts",
            key_id: "toggle_charm_of_sinking",
            ability_id: "artifacts:charm_of_sinking",
            label_key: "artifacts.key.charm_of_sinking.toggle",
            category_key: "key.categories.artifacts",
            default_key: "key.keyboard.unknown",
            default_modifiers: 0,
            context: InGame,
            mode: AbilityTriggerMode::Toggle,
        },
        BuiltinAbilityKey {
            mod_id: "artifacts",
            key_id: "toggle_night_vision_goggles",
            ability_id: "artifacts:night_vision_goggles",
            label_key: "artifacts.key.night_vision_goggles.toggle",
            category_key: "key.categories.artifacts",
            default_key: "key.keyboard.unknown",
            default_modifiers: 0,
            context: InGame,
            mode: AbilityTriggerMode::Toggle,
        },
        BuiltinAbilityKey {
            mod_id: "artifacts",
            key_id: "toggle_scarf_of_invisibility",
            ability_id: "artifacts:scarf_of_invisibility",
            label_key: "artifacts.key.scarf_of_invisibility.toggle",
            category_key: "key.categories.artifacts",
            default_key: "key.keyboard.unknown",
            default_modifiers: 0,
            context: InGame,
            mode: AbilityTriggerMode::Toggle,
        },
        BuiltinAbilityKey {
            mod_id: "artifacts",
            key_id: "toggle_universal_attractor",
            ability_id: "artifacts:universal_attractor",
            label_key: "artifacts.key.universal_attractor.toggle",
            category_key: "key.categories.artifacts",
            default_key: "key.keyboard.unknown",
            default_modifiers: 0,
            context: InGame,
            mode: AbilityTriggerMode::Toggle,
        },
        BuiltinAbilityKey {
            mod_id: "artifacts",
            key_id: "activate_helium_flamingo",
            ability_id: "artifacts:helium_flamingo",
            label_key: "artifacts.key.helium_flamingo.activate",
            category_key: "key.categories.artifacts",
            default_key: "key.keyboard.unknown",
            default_modifiers: 0,
            context: InGame,
            mode: AbilityTriggerMode::Cast { emit_ticks: true },
        },
        BuiltinAbilityKey {
            mod_id: "artifacts",
            key_id: "activate_warp_drive",
            ability_id: "artifacts:warp_drive",
            label_key: "artifacts.key.warp_drive.activate",
            category_key: "key.categories.artifacts",
            default_key: "key.keyboard.unknown",
            default_modifiers: 0,
            context: InGame,
            mode: AbilityTriggerMode::Cast { emit_ticks: false },
        },
        BuiltinAbilityKey {
            mod_id: "curios",
            key_id: "open_curios",
            ability_id: "curios:open",
            label_key: "key.curios.open",
            category_key: "key.categories.curios",
            default_key: "key.keyboard.k",
            default_modifiers: 0,
            context: InGame,
            mode: AbilityTriggerMode::Toggle,
        },
        BuiltinAbilityKey {
            mod_id: "waystones",
            key_id: "warp_stone",
            ability_id: "waystones:warp_stone",
            label_key: "key.waystones.warp_stone",
            category_key: "key.categories.waystones",
            default_key: "key.keyboard.unknown",
            default_modifiers: 0,
            context: InGame,
            mode: AbilityTriggerMode::Cast { emit_ticks: false },
        },
        BuiltinAbilityKey {
            mod_id: "alexsmobs",
            key_id: "mount_ability",
            ability_id: "alexsmobs:mount_ability",
            label_key: "key.alexsmobs.mount_ability",
            category_key: "key.categories.alexsmobs",
            default_key: "key.keyboard.unknown",
            default_modifiers: 0,
            context: InGame,
            mode: AbilityTriggerMode::Cast { emit_ticks: true },
        },
        BuiltinAbilityKey {
            mod_id: "alexscaves",
            key_id: "KeybindUsingArmor",
            ability_id: "alexscaves:armor_ability",
            label_key: "key.alexscaves.special_ability",
            category_key: "key.categories.alexscaves",
            default_key: "key.keyboard.g",
            default_modifiers: 0,
            context: InGame,
            mode: AbilityTriggerMode::Cast { emit_ticks: false },
        },
        BuiltinAbilityKey {
            mod_id: "alexscaves",
            key_id: "KeybindUsingMount",
            ability_id: "alexscaves:mount_ability",
            label_key: "key.alexscaves.mount_ability",
            category_key: "key.categories.alexscaves",
            default_key: "key.keyboard.r",
            default_modifiers: 0,
            context: InGame,
            mode: AbilityTriggerMode::Cast { emit_ticks: false },
        },
        BuiltinAbilityKey {
            mod_id: "dawnera",
            key_id: "TDEKeybinds",
            ability_id: "dawnera:roar",
            label_key: "key.dawnera.roar",
            category_key: "key.categories.dawnera",
            default_key: "key.keyboard.r",
            default_modifiers: 0,
            context: InGame,
            mode: AbilityTriggerMode::Cast { emit_ticks: false },
        },
        BuiltinAbilityKey {
            mod_id: "fieldguide",
            key_id: "open",
            ability_id: "fieldguide:open",
            label_key: "key.fieldguide.open",
            category_key: "key.category.fieldguide.main",
            default_key: "key.keyboard.b",
            default_modifiers: 0,
            context: InGame,
            mode: AbilityTriggerMode::Cast { emit_ticks: false },
        },
        BuiltinAbilityKey {
            mod_id: "fieldguide",
            key_id: "scan",
            ability_id: "fieldguide:scan",
            label_key: "key.fieldguide.scan",
            category_key: "key.category.fieldguide.main",
            default_key: "key.keyboard.x",
            default_modifiers: 0,
            context: InGame,
            mode: AbilityTriggerMode::Cast { emit_ticks: false },
        },
    ]
}

fn artifacts_mining_speed_hook(game: &Game<'_>) -> f32 {
    if game.has_curio("artifacts:digging_claws") {
        1.0 + game
            .artifacts
            .config
            .items
            .digging_claws_block_break_speed_bonus as f32
    } else {
        1.0
    }
}

fn artifacts_knockback_hook(game: &Game<'_>) -> f32 {
    if game.has_curio("artifacts:pocket_piston") {
        game.artifacts
            .config
            .items
            .pocket_piston_attack_knockback_bonus as f32
    } else {
        0.0
    }
}

fn alexsmobs_straddle_jump_hook(game: &Game<'_>) -> f32 {
    let mut best = 0u32;
    for stack in game
        .armor
        .iter()
        .flatten()
        .chain(game.inventory[game.selected].iter())
        .chain(game.offhand.iter())
    {
        best = best.max(stack.enchantment_level("alexsmobs:straddle_jump"));
    }
    best as f32 * 0.15
}

fn browser_stack(item_id: &str, count: u32) -> Option<mod_api::Stack> {
    let key = mod_api::__private::item_key(item_id)?;
    Some(mod_api::Stack {
        item: key,
        count: count.max(1),
        components: String::new(),
    })
}

fn collect_archie_trade_jei(
    game: &Game<'_>,
    item_id: &str,
    is_uses: bool,
) -> Vec<NativeRecipeView> {
    if !game.res.rest_ready() && game.synced_recipes().is_none() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for entry in game.recipes().custom_recipes("ec_ad:archie_trade") {
        let CustomRecipePayload::ArchieTrade {
            input_item,
            input_min,
            outputs,
            reward_exp,
            ..
        } = &entry.payload
        else {
            continue;
        };
        let matches = if is_uses {
            input_item == item_id
        } else {
            outputs.iter().any(|o| o.item == item_id)
        };
        if !matches {
            continue;
        }
        let Some(input_stack) = browser_stack(input_item, *input_min) else {
            continue;
        };
        let results: Vec<NativeRecipeResult> = outputs
            .iter()
            .filter_map(|o| {
                Some(NativeRecipeResult {
                    stacks: vec![browser_stack(&o.item, o.min)?],
                    chance: None,
                })
            })
            .collect();
        if results.is_empty() {
            continue;
        }
        let note = if *reward_exp > 0 {
            lang::tr("jei.ec_ad.archie_trade.xp", &[reward_exp])
        } else {
            String::new()
        };
        out.push(NativeRecipeView {
            layout: NativeRecipeLayout::Single,
            width: 1,
            height: 1,
            slots: vec![vec![input_stack]],
            results,
            fluid_inputs: Vec::new(),
            fluid_outputs: Vec::new(),
            note,
            action: None,
        });
    }
    out
}

fn collect_capsid_jei(game: &Game<'_>, item_id: &str, is_uses: bool) -> Vec<NativeRecipeView> {
    if !game.res.rest_ready() && game.synced_recipes().is_none() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for entry in game.recipes().custom_recipes("alexsmobs:capsid_recipes") {
        let CustomRecipePayload::Capsid {
            ingredients,
            result,
            time,
        } = &entry.payload
        else {
            continue;
        };
        let Some(result_id) = result.item.as_deref() else {
            continue;
        };
        let matches = if is_uses {
            ingredients.iter().any(|ing| ing.items.contains(item_id))
        } else {
            result_id == item_id
        };
        if !matches {
            continue;
        }
        let slots: Vec<Vec<mod_api::Stack>> = ingredients
            .iter()
            .map(|ing| {
                let mut candidates: Vec<&str> = ing.order.iter().map(String::as_str).collect();
                if candidates.is_empty() {
                    candidates.extend(ing.items.iter().map(String::as_str));
                    candidates.sort_unstable();
                }
                candidates
                    .into_iter()
                    .filter_map(|id| browser_stack(id, 1))
                    .collect()
            })
            .collect();
        let Some(res_stack) = browser_stack(result_id, result.count) else {
            continue;
        };
        let secs = format!("{:.1}", *time as f32 / 20.0);
        let note = lang::tr("jei.cooking.time", &[&secs]);
        let (layout, width, height) = if slots.len() <= 1 {
            (NativeRecipeLayout::Single, 1, 1)
        } else {
            (NativeRecipeLayout::Grid, slots.len().clamp(1, 3) as u32, 1)
        };
        out.push(NativeRecipeView {
            layout,
            width,
            height,
            slots,
            results: vec![NativeRecipeResult {
                stacks: vec![res_stack],
                chance: None,
            }],
            fluid_inputs: Vec::new(),
            fluid_outputs: Vec::new(),
            note,
            action: None,
        });
    }
    out
}

/// `AlexsCavesPlugin` JEI category: `NuclearFurnaceRecipeCategory` (2x fission ore smelting).
fn collect_nuclear_furnace_jei(_game: &Game<'_>, item_id: &str, is_uses: bool) -> Vec<NativeRecipeView> {
    const NUCLEAR_PAIRS: &[(&str, &str, u8)] = &[
        ("minecraft:raw_iron", "minecraft:iron_ingot", 2),
        ("minecraft:raw_gold", "minecraft:gold_ingot", 2),
        ("minecraft:raw_copper", "minecraft:copper_ingot", 2),
        ("alexscaves:raw_azure_neodymium", "alexscaves:azure_neodymium_ingot", 2),
        ("alexscaves:raw_scarlet_neodymium", "alexscaves:scarlet_neodymium_ingot", 2),
        ("alexscaves:uranium_shard", "alexscaves:uranium", 1),
    ];
    let mut out = Vec::new();
    for &(input, output, count) in NUCLEAR_PAIRS {
        let matched = if is_uses { input == item_id } else { output == item_id };
        if !matched {
            continue;
        }
        if let (Some(in_s), Some(out_s)) = (browser_stack(input, 1), browser_stack(output, u32::from(count))) {
            out.push(NativeRecipeView {
                layout: NativeRecipeLayout::Single,
                width: 1,
                height: 1,
                slots: vec![vec![in_s]],
                results: vec![NativeRecipeResult {
                    stacks: vec![out_s],
                    chance: None,
                }],
                fluid_inputs: Vec::new(),
                fluid_outputs: Vec::new(),
                note: lang::tr("jei.cooking.time", &[&"2.0"]),
                action: None,
            });
        }
    }
    out
}

/// `AlexsCavesPlugin` JEI category: `SpelunkeryTableRecipeCategory` (cave tablet -> codex).
fn collect_spelunkery_table_jei(_game: &Game<'_>, item_id: &str, is_uses: bool) -> Vec<NativeRecipeView> {
    let matched = if is_uses {
        item_id == "alexscaves:cave_tablet"
    } else {
        item_id == "alexscaves:cave_codex"
    };
    if !matched {
        return Vec::new();
    }
    if let (Some(in_s), Some(out_s)) = (
        browser_stack("alexscaves:cave_tablet", 1),
        browser_stack("alexscaves:cave_codex", 1),
    ) {
        vec![NativeRecipeView {
            layout: NativeRecipeLayout::Single,
            width: 1,
            height: 1,
            slots: vec![vec![in_s]],
            results: vec![NativeRecipeResult {
                stacks: vec![out_s],
                chance: None,
            }],
            fluid_inputs: Vec::new(),
            fluid_outputs: Vec::new(),
            note: String::new(),
            action: None,
        }]
    } else {
        Vec::new()
    }
}

/// Exact 1:1 GlobalLootModifiers for Alex's Mobs (`BananaLootModifier`, `BlossomLootModifier`,
/// `AncientDartLootModifier`, `PigshoesLootModifier` + `AMConfig` defaults):
/// - `minecraft:blocks/jungle_leaves`: `bananaChance = 200` (`-20` per Fortune, skipped on Shears/Silk Touch)
/// - `minecraft:blocks/acacia_leaves`: `acaciaBlossomChance = 130` (`-13` per Fortune, skipped on Shears/Silk Touch)
/// - `minecraft:chests/jungle_temple` & `jungle_temple_dispenser`: guaranteed 1x `alexsmobs:ancient_dart`
/// - `minecraft:gameplay/piglin_bartering`: `tusklinShoesBarteringChance = 0.025` -> `alexsmobs:pigshoes`
fn apply_alexsmobs_loot_modifiers(
    game: &Game<'_>,
    loot_table_id: &str,
    drops: &mut Vec<ItemStack>,
    random: &mut LegacyRandom,
) {
    use horizon_core::random::RandomSource;
    let is_shears_or_silk = game.held().is_some_and(|tool| {
        &*tool.item == "minecraft:shears" || tool.enchantment_level("minecraft:silk_touch") > 0
    });
    let fortune = game
        .held()
        .map_or(0, |tool| tool.enchantment_level("minecraft:fortune") as i32);

    if loot_table_id.ends_with("blocks/jungle_leaves") {
        if !is_shears_or_silk {
            let rarity = 200 - fortune * 20;
            if rarity < 1 || random.next_int_bound(rarity) == Ok(0) {
                drops.push(ItemStack::new("alexsmobs:banana", 1));
            }
        }
    } else if loot_table_id.ends_with("blocks/acacia_leaves") {
        if !is_shears_or_silk {
            let rarity = 130 - fortune * 13;
            if rarity < 1 || random.next_int_bound(rarity) == Ok(0) {
                drops.push(ItemStack::new("alexsmobs:acacia_blossom", 1));
            }
        }
    } else if loot_table_id.ends_with("chests/jungle_temple")
        || loot_table_id.ends_with("chests/jungle_temple_dispenser")
    {
        drops.push(ItemStack::new("alexsmobs:ancient_dart", 1));
    } else if loot_table_id.contains("piglin_bartering") && random.next_float() <= 0.025 {
        drops.push(ItemStack::new("alexsmobs:pigshoes", 1));
    }
}

/// Ensures built-in ability keybinds, enchantment hooks, loot modifiers, and custom JEI categories are
/// registered once per process.
pub(in crate::game) fn ensure_builtin_contracts() {
    BUILTINS_INIT.call_once(|| {
        let mut guard = CONTRACTS.write().unwrap_or_else(|e| e.into_inner());
        for spec in default_builtin_ability_keys() {
            if !guard
                .ability_keys
                .iter()
                .any(|k| k.mod_id == spec.mod_id && k.key_id == spec.key_id)
            {
                guard.ability_keys.push(spec);
            }
        }
        guard.ability_handlers.insert(
            ("ec_ad".to_owned(), "*".to_owned()),
            crate::game::builtin_archies_dinosaurs::handle_ec_ad_ability_packet,
        );
        guard.ability_handlers.insert(
            ("alexscaves".to_owned(), "*".to_owned()),
            crate::game::builtin_alexscaves::handle_alexscaves_ability_packet,
        );
        guard.ability_handlers.insert(
            ("dawnera".to_owned(), "*".to_owned()),
            crate::game::builtin_dawnera::handle_dawnera_ability_packet,
        );
        guard.ability_handlers.insert(
            ("fieldguide".to_owned(), "*".to_owned()),
            crate::game::builtin_field_guide::handle_field_guide_ability_packet,
        );
        guard.ability_handlers.insert(
            ("relics".to_owned(), "*".to_owned()),
            crate::game::builtin_relics::handle_relics_ability_packet,
        );
        guard.ability_handlers.insert(
            ("ramcompat".to_owned(), "*".to_owned()),
            crate::game::builtin_relics::handle_relics_ability_packet,
        );
        guard.ability_handlers.insert(
            ("artifacts".to_owned(), "*".to_owned()),
            crate::game::builtin_artifacts::handle_artifacts_ability_packet,
        );
        guard.ability_handlers.insert(
            ("waystones".to_owned(), "*".to_owned()),
            crate::game::builtin_waystones::handle_waystones_ability_packet,
        );
        guard.mining_speed_hooks.push(artifacts_mining_speed_hook);
        guard.knockback_hooks.push(artifacts_knockback_hook);
        guard.jump_boost_hooks.push(alexsmobs_straddle_jump_hook);
        guard.register_loot_modifier(LootModifierContract {
            id: "alexsmobs:global_loot_modifiers",
            priority: 10,
            apply: apply_alexsmobs_loot_modifiers,
        });
        guard.register_custom_recipe_type(CustomRecipeTypeContract {
            id: "ec_ad:archie_trade".to_owned(),
            category_key: "jei.category.ec_ad.archie_trade".to_owned(),
        });
        guard.register_custom_recipe_type(CustomRecipeTypeContract {
            id: "alexsmobs:capsid_recipes".to_owned(),
            category_key: "jei.category.alexsmobs.capsid".to_owned(),
        });
        guard.register_custom_recipe_type(CustomRecipeTypeContract {
            id: "alexscaves:nuclear_furnace".to_owned(),
            category_key: "jei.category.alexscaves.nuclear_furnace".to_owned(),
        });
        guard.register_custom_recipe_type(CustomRecipeTypeContract {
            id: "alexscaves:spelunkery_table".to_owned(),
            category_key: "jei.category.alexscaves.spelunkery_table".to_owned(),
        });
        guard.register_jei_category(CustomJeiCategory {
            id: "ec_ad:archie_trade".to_owned(),
            icon_id: "ec_ad:archaeologist_hat".to_owned(),
            name_key: "jei.category.ec_ad.archie_trade".to_owned(),
            collector: collect_archie_trade_jei,
        });
        guard.register_jei_category(CustomJeiCategory {
            id: "alexsmobs:capsid_recipes".to_owned(),
            icon_id: "alexsmobs:capsid".to_owned(),
            name_key: "jei.category.alexsmobs.capsid".to_owned(),
            collector: collect_capsid_jei,
        });
        guard.register_jei_category(CustomJeiCategory {
            id: "alexscaves:nuclear_furnace".to_owned(),
            icon_id: "alexscaves:nuclear_furnace_component".to_owned(),
            name_key: "jei.category.alexscaves.nuclear_furnace".to_owned(),
            collector: collect_nuclear_furnace_jei,
        });
        guard.register_jei_category(CustomJeiCategory {
            id: "alexscaves:spelunkery_table".to_owned(),
            icon_id: "alexscaves:spelunkery_table".to_owned(),
            name_key: "jei.category.alexscaves.spelunkery_table".to_owned(),
            collector: collect_spelunkery_table_jei,
        });
    });
}

/// Registers built-in contracts for the enabled mod IDs (called during mod startup).
pub(in crate::game) fn register_builtin_contracts(_selected_ids: &[String]) {
    ensure_builtin_contracts();
}

/// Applies declarative mod contract declarations (attributes, potions, loot modifiers).
pub(in crate::game) fn init_declarative_contracts(
    attributes: Vec<AttributeContract>,
    potions: Vec<ModPotionSpec>,
) {
    ensure_builtin_contracts();
    let mut guard = CONTRACTS.write().unwrap_or_else(|e| e.into_inner());
    for attr in attributes {
        guard.register_attribute(attr);
    }
    for potion in potions {
        if !guard.potions.iter().any(|p| p.id == potion.id) {
            guard.potions.push(potion);
        }
    }
}

#[allow(dead_code)] // Consumed in M2-M5
pub(in crate::game) fn register_ability_key(spec: BuiltinAbilityKey) {
    ensure_builtin_contracts();
    let mut guard = CONTRACTS.write().unwrap_or_else(|e| e.into_inner());
    if !guard
        .ability_keys
        .iter()
        .any(|k| k.mod_id == spec.mod_id && k.key_id == spec.key_id)
    {
        guard.ability_keys.push(spec);
    }
}

#[allow(dead_code)] // Consumed in M2-M5
pub(in crate::game) fn register_ability_handler(
    mod_id: &str,
    ability_id: Option<&str>,
    handler: AbilityHandler,
) {
    ensure_builtin_contracts();
    let key = (mod_id.to_owned(), ability_id.unwrap_or("*").to_owned());
    let mut guard = CONTRACTS.write().unwrap_or_else(|e| e.into_inner());
    guard.ability_handlers.insert(key, handler);
}

pub(in crate::game) fn builtin_key_registrations() -> Vec<(&'static str, mod_api::KeyRegistration)>
{
    ensure_builtin_contracts();
    let guard = CONTRACTS.read().unwrap_or_else(|e| e.into_inner());
    guard
        .ability_keys
        .iter()
        .map(|k| {
            let reg = mod_api::KeyRegistration::new(k.key_id, k.default_key)
                .label(k.label_key)
                .category(k.category_key)
                .context(k.context)
                .modifiers(mod_api::ClientModifiers::new(k.default_modifiers));
            (k.mod_id, reg)
        })
        .collect()
}

pub(in crate::game) fn builtin_mod_key_mappings(mod_id: &str) -> Vec<KeyMapping> {
    ensure_builtin_contracts();
    let guard = CONTRACTS.read().unwrap_or_else(|e| e.into_inner());
    guard
        .ability_keys
        .iter()
        .filter(|k| k.mod_id == mod_id)
        .map(|k| KeyMapping {
            id: k.key_id.to_owned(),
            label: k.label_key.to_owned(),
            key: k.default_key.to_owned(),
            modifiers: k.default_modifiers,
            context: match k.context {
                mod_api::KeyConflictContext::InGame => ListKeyConflictContext::InGame,
                mod_api::KeyConflictContext::Gui => ListKeyConflictContext::Gui,
                _ => ListKeyConflictContext::Universal,
            },
            category: k.category_key.to_owned(),
        })
        .collect()
}

pub(in crate::game) fn ability_key_specs() -> Vec<AbilityKeySpec> {
    ensure_builtin_contracts();
    let guard = CONTRACTS.read().unwrap_or_else(|e| e.into_inner());
    guard
        .ability_keys
        .iter()
        .map(|k| AbilityKeySpec {
            owner: k.mod_id,
            key_id: k.key_id,
            ability_id: k.ability_id,
            mode: k.mode,
        })
        .collect()
}

#[allow(dead_code)] // Consumed in M2-M5
pub(in crate::game) fn register_jump_boost_hook(hook: JumpBoostHookFn) {
    ensure_builtin_contracts();
    let mut guard = CONTRACTS.write().unwrap_or_else(|e| e.into_inner());
    guard.jump_boost_hooks.push(hook);
}

#[allow(dead_code)] // Consumed in M2-M5
pub(in crate::game) fn register_mining_speed_hook(hook: MiningSpeedHookFn) {
    ensure_builtin_contracts();
    let mut guard = CONTRACTS.write().unwrap_or_else(|e| e.into_inner());
    guard.mining_speed_hooks.push(hook);
}

#[allow(dead_code)] // Consumed in M2-M5
pub(in crate::game) fn register_knockback_hook(hook: KnockbackHookFn) {
    ensure_builtin_contracts();
    let mut guard = CONTRACTS.write().unwrap_or_else(|e| e.into_inner());
    guard.knockback_hooks.push(hook);
}

#[allow(dead_code)] // Consumed in M2-M5
pub(in crate::game) fn register_post_attack_hook(
    effect_type: impl Into<String>,
    hook: PostAttackHookFn,
) {
    ensure_builtin_contracts();
    let mut guard = CONTRACTS.write().unwrap_or_else(|e| e.into_inner());
    guard.post_attack_hooks.insert(effect_type.into(), hook);
}

#[allow(dead_code)] // Consumed in M2-M5
pub(in crate::game) fn register_enchant_tick_hook(hook: EnchantTickHookFn) {
    ensure_builtin_contracts();
    let mut guard = CONTRACTS.write().unwrap_or_else(|e| e.into_inner());
    guard.enchant_tick_hooks.push(hook);
}

#[allow(dead_code)] // Consumed in M2-M5
pub(in crate::game) fn register_loot_modifier(contract: LootModifierContract) {
    ensure_builtin_contracts();
    let mut guard = CONTRACTS.write().unwrap_or_else(|e| e.into_inner());
    guard.register_loot_modifier(contract);
}

#[allow(dead_code)] // Consumed in M2-M5
pub(in crate::game) fn register_advancement_trigger(
    trigger_id: impl Into<String>,
    matcher: AdvancementTriggerMatcher,
) {
    ensure_builtin_contracts();
    let mut guard = CONTRACTS.write().unwrap_or_else(|e| e.into_inner());
    guard.register_advancement_trigger(trigger_id, matcher);
}

#[allow(dead_code)] // Consumed in M2-M5
pub(in crate::game) fn register_jei_category(category: CustomJeiCategory) {
    ensure_builtin_contracts();
    let mut guard = CONTRACTS.write().unwrap_or_else(|e| e.into_inner());
    guard.register_jei_category(category);
}

#[allow(dead_code)] // Consumed in M2-M5
pub(in crate::game) fn register_mod_tick_hook(
    mod_id: &'static str,
    hook: for<'r> fn(&mut Game<'r>) -> horizon_client::Result<()>,
) {
    ensure_builtin_contracts();
    let mut guard = CONTRACTS.write().unwrap_or_else(|e| e.into_inner());
    if !guard.mod_tick_hooks.iter().any(|(id, _)| *id == mod_id) {
        guard.mod_tick_hooks.push((mod_id, hook));
    }
}

pub(in crate::game) fn mining_speed_multiplier(game: &Game<'_>) -> f32 {
    ensure_builtin_contracts();
    let hooks = {
        let guard = CONTRACTS.read().unwrap_or_else(|e| e.into_inner());
        guard.mining_speed_hooks.clone()
    };
    hooks.into_iter().fold(1.0f32, |acc, hook| acc * hook(game))
}

pub(in crate::game) fn extra_knockback_bonus(game: &Game<'_>) -> f32 {
    ensure_builtin_contracts();
    let hooks = {
        let guard = CONTRACTS.read().unwrap_or_else(|e| e.into_inner());
        guard.knockback_hooks.clone()
    };
    hooks.into_iter().map(|hook| hook(game)).sum()
}

pub(in crate::game) fn enchant_jump_boost(game: &Game<'_>) -> f32 {
    ensure_builtin_contracts();
    let hooks = {
        let guard = CONTRACTS.read().unwrap_or_else(|e| e.into_inner());
        guard.jump_boost_hooks.clone()
    };
    hooks.into_iter().map(|hook| hook(game)).sum()
}

pub(in crate::game) fn dispatch_post_attack_hook(
    game: &mut Game<'_>,
    effect_type: &str,
    data: &Tag,
    level: u32,
    victim: Who,
) {
    ensure_builtin_contracts();
    let hook = {
        let guard = CONTRACTS.read().unwrap_or_else(|e| e.into_inner());
        guard.post_attack_hooks.get(effect_type).copied()
    };
    if let Some(hook) = hook {
        hook(game, effect_type, data, level, victim);
    }
}

pub(in crate::game) fn run_enchant_tick_hooks(game: &mut Game<'_>) {
    ensure_builtin_contracts();
    let hooks = {
        let guard = CONTRACTS.read().unwrap_or_else(|e| e.into_inner());
        guard.enchant_tick_hooks.clone()
    };
    for hook in hooks {
        hook(game);
    }
}

pub(in crate::game) fn run_loot_modifiers(
    game: &Game<'_>,
    loot_table_id: &str,
    drops: &mut Vec<ItemStack>,
    random: &mut LegacyRandom,
) {
    ensure_builtin_contracts();
    let modifiers = {
        let guard = CONTRACTS.read().unwrap_or_else(|e| e.into_inner());
        guard.loot_modifiers.clone()
    };
    for m in modifiers {
        (m.apply)(game, loot_table_id, drops, random);
    }
}

#[allow(dead_code)] // Consumed in M2-M5
pub(in crate::game) fn evaluate_advancement_trigger(
    game: &Game<'_>,
    trigger_id: &str,
    condition: &Value,
) -> bool {
    ensure_builtin_contracts();
    let matcher = {
        let guard = CONTRACTS.read().unwrap_or_else(|e| e.into_inner());
        guard.advancement_triggers.get(trigger_id).copied()
    };
    matcher.is_some_and(|m| m(game, condition))
}

pub(in crate::game) fn jei_categories() -> Vec<CustomJeiCategory> {
    ensure_builtin_contracts();
    let guard = CONTRACTS.read().unwrap_or_else(|e| e.into_inner());
    guard.jei_categories.clone()
}

#[allow(dead_code)] // Consumed in M2-M5
pub(in crate::game) fn attribute_contracts() -> Vec<AttributeContract> {
    ensure_builtin_contracts();
    let guard = CONTRACTS.read().unwrap_or_else(|e| e.into_inner());
    guard.attributes.clone()
}

#[allow(dead_code)] // Consumed in M2-M5
pub(in crate::game) fn run_mod_tick_hooks(game: &mut Game<'_>) -> horizon_client::Result<()> {
    ensure_builtin_contracts();
    let hooks = {
        let guard = CONTRACTS.read().unwrap_or_else(|e| e.into_inner());
        guard.mod_tick_hooks.clone()
    };
    for (_, hook) in hooks {
        hook(game)?;
    }
    Ok(())
}

/// Validates that no two built-in key registrations collide on `(owner, id)`.
#[allow(dead_code)]
pub(in crate::game) fn unique_owner_key_pairs() -> bool {
    let regs = builtin_key_registrations();
    let mut seen = BTreeSet::new();
    regs.into_iter()
        .all(|(owner, reg)| seen.insert((owner, reg.id)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use horizon_items::custom_components::StackAbilityState;
    use std::collections::BTreeMap;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn builtin_component_types_are_sorted_unique_and_non_minecraft() {
        let types = builtin_component_types();
        assert!(!types.is_empty());
        assert!(types.windows(2).all(|w| w[0] < w[1]));
        for id in types {
            let parsed = horizon_core::identifier::Identifier::parse_namespaced(id).unwrap();
            assert_ne!(parsed.namespace(), "minecraft");
        }
    }

    #[test]
    fn per_stack_helpers_store_and_read_progress_cooldown_flags_and_pos() {
        let mut stack = ItemStack::new("relics:chorus_staff", 1);
        let mut abilities = BTreeMap::new();
        abilities.insert(
            "blink".to_owned(),
            StackAbilityState {
                researched: true,
                level: 2,
                enabled: true,
            },
        );
        let progress = StackProgress {
            xp: 120,
            level: 3,
            points: 1,
            quality: 5,
            abilities,
        };
        set_stack_progress(&mut stack, &progress, None).unwrap();
        assert_eq!(stack_progress(&stack, None), Some(progress));

        let cd = StackCooldown {
            remaining_ticks: 30,
            total_ticks: 80,
        };
        set_stack_cooldown(&mut stack, &cd, None).unwrap();
        assert_eq!(stack_cooldown(&stack, None), Some(cd));

        set_stack_flag(&mut stack, "active", true, None).unwrap();
        assert_eq!(
            stack_flags(&stack, None).and_then(|f| f.0.get("active").copied()),
            Some(true)
        );

        let pos = StackPos {
            dimension: Some("minecraft:the_nether".to_owned()),
            x: 1.0,
            y: 64.0,
            z: -2.0,
            block_pos: Some([1, 64, -2]),
            waystone_id: Some(77),
            label: Some("Nether Hub".to_owned()),
        };
        set_stack_pos(&mut stack, &pos, None).unwrap();
        assert_eq!(stack_pos(&stack, None), Some(pos));
    }

    #[test]
    fn builtin_key_registrations_expose_unique_owner_key_pairs() {
        assert!(unique_owner_key_pairs());
        let regs = builtin_key_registrations();
        assert!(
            regs.iter()
                .any(|(owner, r)| *owner == "relics" && r.id == "active_ability")
        );
        assert!(
            regs.iter()
                .any(|(owner, r)| *owner == "curios" && r.id == "open_curios")
        );
        assert!(!builtin_mod_key_mappings("artifacts").is_empty());
        assert!(!ability_key_specs().is_empty());
    }

    #[test]
    fn registered_ability_handler_dispatches_exact_and_mod_fallback() {
        static EXACT_HITS: AtomicUsize = AtomicUsize::new(0);
        static FALLBACK_HITS: AtomicUsize = AtomicUsize::new(0);

        fn exact_handler(_game: &mut Game<'_>, ctx: &AbilityDispatchContext<'_>) {
            assert_eq!(ctx.mod_id, "test_mod_dispatch");
            assert_eq!(ctx.ability_id, "test_mod_dispatch:exact");
            assert_eq!(ctx.kind, AbilityTriggerKind::CastStart);
            EXACT_HITS.fetch_add(1, Ordering::SeqCst);
        }
        fn fallback_handler(_game: &mut Game<'_>, ctx: &AbilityDispatchContext<'_>) {
            assert_eq!(ctx.mod_id, "test_mod_dispatch");
            assert_eq!(ctx.kind, AbilityTriggerKind::Toggle);
            FALLBACK_HITS.fetch_add(1, Ordering::SeqCst);
        }

        register_ability_handler(
            "test_mod_dispatch",
            Some("test_mod_dispatch:exact"),
            exact_handler,
        );
        register_ability_handler("test_mod_dispatch", None, fallback_handler);

        crate::game::native_entity_refs::tests::with_game(|game| {
            game.dispatch_mod_ability(
                123,
                &AbilityActionPacket {
                    mod_id: "test_mod_dispatch".into(),
                    ability_id: "test_mod_dispatch:exact".into(),
                    item_id: None,
                    slot: None,
                    kind: AbilityTriggerKind::CastStart,
                },
            );
            game.dispatch_mod_ability(
                123,
                &AbilityActionPacket {
                    mod_id: "test_mod_dispatch".into(),
                    ability_id: "test_mod_dispatch:other".into(),
                    item_id: Some("test_mod_dispatch:wand".into()),
                    slot: Some(2),
                    kind: AbilityTriggerKind::Toggle,
                },
            );
        });
        assert_eq!(EXACT_HITS.load(Ordering::SeqCst), 1);
        assert_eq!(FALLBACK_HITS.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn registry_registers_and_queries_attribute_ability_and_jei_contracts() {
        let mut reg = ModContractsRegistry::default();
        reg.register_attribute(AttributeContract {
            id: "artifacts:entity.swim_speed".to_owned(),
            default: 1.0,
            min: 0.0,
            max: 16.0,
            sync_to_client: true,
            entity_targets: vec![("minecraft:player".to_owned(), 1.0)],
        });
        assert_eq!(reg.attributes.len(), 1);
        assert_eq!(reg.attributes[0].id, "artifacts:entity.swim_speed");

        let cats = jei_categories();
        assert!(cats.iter().any(|c| c.id == "ec_ad:archie_trade"));
        assert!(cats.iter().any(|c| c.id == "alexsmobs:capsid_recipes"));
    }

    #[test]
    fn loot_modifier_contracts_execute_in_priority_order() {
        let mut reg = ModContractsRegistry::default();
        fn low_prio(_: &Game<'_>, _: &str, drops: &mut Vec<ItemStack>, _: &mut LegacyRandom) {
            drops.push(ItemStack::new("minecraft:iron_nugget", 1));
        }
        fn high_prio(_: &Game<'_>, _: &str, drops: &mut Vec<ItemStack>, _: &mut LegacyRandom) {
            drops.push(ItemStack::new("minecraft:diamond", 1));
        }
        reg.register_loot_modifier(LootModifierContract {
            id: "test:low",
            priority: 1,
            apply: low_prio,
        });
        reg.register_loot_modifier(LootModifierContract {
            id: "test:high",
            priority: 10,
            apply: high_prio,
        });
        assert_eq!(
            reg.loot_modifiers.iter().map(|m| m.id).collect::<Vec<_>>(),
            ["test:high", "test:low"]
        );

        crate::game::native_entity_refs::tests::with_game(|game| {
            let mut drops = Vec::new();
            let mut rng = LegacyRandom::new(7);
            for m in &reg.loot_modifiers {
                (m.apply)(
                    game,
                    "minecraft:chests/simple_dungeon",
                    &mut drops,
                    &mut rng,
                );
            }
            assert_eq!(
                drops.iter().map(|s| &*s.item).collect::<Vec<_>>(),
                ["minecraft:diamond", "minecraft:iron_nugget"]
            );
        });
    }
}
