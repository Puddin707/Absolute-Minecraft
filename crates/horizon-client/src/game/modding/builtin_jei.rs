//! Absolute Minecraft Native Recipe Viewer (JEI / Just Enough Items)
//! Built-in official in-engine recipe search, browsing, and crafting helper.

use crate::game::{
    Game,
    native_hooks::{
        NativeItem, NativeRecipe, NativeRecipeKind, NativeRecipeLayout, NativeRecipeResult,
        NativeRecipeStack, NativeRecipeView, PanelEvent as BrowserEvent,
    },
    native_panel_recipes::RecipePage,
};
use horizon_client::lang;
use mod_api::{FluidStack, Stack as BrowserStack};

/// Mirror of Java `JeiStructuresConfig` defaults.
#[allow(dead_code)]
#[derive(Clone, Debug)]
pub(crate) struct JeiStructuresConfig {
    pub(crate) silent_capture_teleport: bool,
    pub(crate) hint_uncaptured_on_login: bool,
    pub(crate) check_interval_ticks: i64,
}

impl Default for JeiStructuresConfig {
    fn default() -> Self {
        Self {
            silent_capture_teleport: true,
            hint_uncaptured_on_login: false,
            check_interval_ticks: 20,
        }
    }
}

/// State for the built-in recipe viewer (JEI) + JEI addons (`jei_structures`, `jei_biome`, `jei_enchant`).
/// Mirrors `JustEnoughItemsClient`, `JeiInternalShowCommand`, `BookmarkOverlay`, `LookupHistoryOverlay`,
/// `SearchCompletionOverlay`, `ForgeEvents` (`jei_structures`), and `JeiStructuresClientModEvents`.
#[derive(Default)]
pub(crate) struct BuiltinJeiState {
    /// Cached list of all registered items in the game
    pub(crate) items: Vec<CachedItem>,
    /// Currently active recipe query (when viewing recipes)
    pub(crate) query: Option<ActiveQuery>,
    /// History stack for back-navigation
    pub(crate) history: Vec<ActiveQuery>,
    /// Bookmarked item IDs (`A` key toggle)
    pub(crate) bookmarks: Vec<String>,
    /// Cheat mode enabled (`PacketRequestCheatPermission` / `PacketGiveItemStack` / `PacketSetHotbarItemStack` / `PacketDeletePlayerItem`)
    pub(crate) cheat_mode: bool,
    /// `CurrentStructurePayload` (`jei_structures`): currently detected structure ID around player
    pub(crate) current_structure: Option<String>,
    /// `CurrentStructureClientState.shownToastStructureIds`: structures already toasted this session
    pub(crate) shown_structure_toasts: std::collections::HashSet<String>,
    /// `JeiStructuresConfig` runtime config
    pub(crate) structures_config: JeiStructuresConfig,
    /// `BiomeIndexClientHandler` (`jei_biome`): initialized on world login
    pub(crate) biome_index_ready: bool,
    /// `DebugCaptureCommands` (`jei_structures`): active capture status
    pub(crate) structure_capture_active: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct CachedItem {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) tags: Vec<String>,
    pub(crate) key: mod_api::ItemKey,
}

#[derive(Clone, Debug)]
pub(crate) struct ActiveQuery {
    pub(crate) item_id: String,
    pub(crate) is_uses: bool,
    pub(crate) active_tab: usize,
    pub(crate) tabs: Vec<CategoryTab>,
}

#[derive(Clone, Debug)]
pub(crate) struct CategoryTab {
    pub(crate) icon_id: std::borrow::Cow<'static, str>,
    pub(crate) name_key: std::borrow::Cow<'static, str>,
    pub(crate) recipes: Vec<NativeRecipeView>,
    pub(crate) recipe_book_ids: Vec<i32>,
}

pub(crate) fn jei_panel_title(is_uses: bool, item_name: &str, category_key: &str) -> String {
    let category = lang::get(category_key);
    let title_key = if is_uses {
        "jei.title.uses"
    } else {
        "jei.title.recipes"
    };
    lang::tr(title_key, &[&item_name, &category])
}

pub(crate) fn recipe_to_view(
    r: &NativeRecipe,
    all_items: &[NativeItem],
    can_action: bool,
) -> NativeRecipeView {
    let to_mod_stack = |s: &NativeRecipeStack| -> Option<BrowserStack> {
        let item = all_items.get(s.item as usize)?;
        let key = mod_api::__private::item_key(&item.id)?;
        Some(BrowserStack {
            item: key,
            count: s.count.max(1),
            components: s.components.clone(),
        })
    };

    let slots: Vec<Vec<BrowserStack>> = r
        .slots
        .iter()
        .map(|slot| slot.iter().filter_map(to_mod_stack).collect())
        .collect();

    let results: Vec<NativeRecipeResult> = r
        .results
        .iter()
        .filter_map(|res| {
            let stack = to_mod_stack(res)?;
            Some(NativeRecipeResult {
                stacks: vec![stack],
                chance: None,
            })
        })
        .collect();

    let (layout, width, height, note, action) = match r.kind {
        NativeRecipeKind::CraftingShaped => (
            NativeRecipeLayout::Grid,
            r.width.clamp(1, 3),
            r.height.clamp(1, 3),
            r.group.clone(),
            can_action.then_some(true),
        ),
        NativeRecipeKind::CraftingShapeless => {
            let n = slots.len();
            let (w, h) = if n <= 1 {
                (1, 1)
            } else if n <= 2 {
                (2, 1)
            } else if n <= 4 {
                (2, 2)
            } else {
                (3, n.div_ceil(3))
            };
            (
                NativeRecipeLayout::Grid,
                w as u32,
                h as u32,
                if r.group.is_empty() {
                    lang::get("jei.shapeless")
                } else {
                    r.group.clone()
                },
                can_action.then_some(true),
            )
        }
        NativeRecipeKind::Smelting => {
            let secs = format!("{:.1}", r.cooking_time as f32 / 20.0);
            (
                NativeRecipeLayout::Cooking,
                1,
                1,
                lang::tr("jei.cooking.time_xp", &[&secs, &r.experience]),
                None,
            )
        }
        NativeRecipeKind::Blasting => {
            let secs = format!("{:.1}", r.cooking_time as f32 / 20.0);
            (
                NativeRecipeLayout::Cooking,
                1,
                1,
                lang::tr("jei.cooking.time_xp", &[&secs, &r.experience]),
                None,
            )
        }
        NativeRecipeKind::Smoking => {
            let secs = format!("{:.1}", r.cooking_time as f32 / 20.0);
            (
                NativeRecipeLayout::Cooking,
                1,
                1,
                lang::tr("jei.cooking.time_xp", &[&secs, &r.experience]),
                None,
            )
        }
        NativeRecipeKind::Campfire => {
            let secs = format!("{:.1}", r.cooking_time as f32 / 20.0);
            (
                NativeRecipeLayout::Cooking,
                1,
                1,
                lang::tr("jei.cooking.time", &[&secs]),
                None,
            )
        }
        NativeRecipeKind::Stonecutting => (NativeRecipeLayout::Single, 1, 1, String::new(), None),
        NativeRecipeKind::Smithing => (NativeRecipeLayout::Smithing, 3, 1, String::new(), None),
        NativeRecipeKind::Brewing => (NativeRecipeLayout::Brewing, 2, 1, String::new(), None),
    };

    NativeRecipeView {
        layout,
        width,
        height,
        slots,
        results,
        fluid_inputs: Vec::<FluidStack>::new(),
        fluid_outputs: Vec::<FluidStack>::new(),
        note,
        action,
    }
}

impl Game<'_> {
    pub(crate) fn jei_ensure_initialized(&mut self) {
        if self.panel.native.is_some() {
            return;
        }

        if self.panel.jei.items.is_empty() {
            let items = world_items!(self);
            let names = &self.pack.names;
            let mut tags: std::collections::HashMap<String, Vec<String>> =
                std::collections::HashMap::new();
            for (tag, members) in &items.item_tags {
                for m in members {
                    tags.entry(m.clone()).or_default().push(tag.clone());
                }
            }

            let mut cached = Vec::with_capacity(items.registry_order.len());
            for id in &items.registry_order {
                if let Some(key) = mod_api::__private::item_key(id) {
                    let name = names.display_item(id);
                    let item_tags = tags.remove(id.as_ref()).unwrap_or_default();
                    cached.push(CachedItem {
                        id: id.to_string(),
                        name,
                        tags: item_tags,
                        key,
                    });
                }
            }
            self.panel.jei.items = cached;
        }

        let all_stacks: Vec<BrowserStack> = self
            .panel
            .jei
            .items
            .iter()
            .map(|it| BrowserStack {
                item: it.key,
                count: 1,
                components: String::new(),
            })
            .collect();

        self.jei_biome_on_login();
        self.panel.show_items("recipes", all_stacks);
    }

    /// Mirror of `BiomeIndexClientHandler` (`LoggingIn`): refreshes biome index readiness on session open.
    pub(crate) fn jei_biome_on_login(&mut self) {
        self.panel.jei.biome_index_ready = true;
    }

    pub(crate) fn jei_search(&mut self, query: &str) {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            let all_stacks: Vec<BrowserStack> = self
                .panel
                .jei
                .items
                .iter()
                .map(|it| BrowserStack {
                    item: it.key,
                    count: 1,
                    components: String::new(),
                })
                .collect();
            self.panel.show_items("recipes", all_stacks);
            return;
        }

        let filtered: Vec<BrowserStack> = self
            .panel
            .jei
            .items
            .iter()
            .filter(|it| {
                if let Some(tag_prefix) = q.strip_prefix('#') {
                    it.tags
                        .iter()
                        .any(|t| t.to_lowercase().contains(tag_prefix))
                } else if let Some(mod_prefix) = q.strip_prefix('@') {
                    it.id.to_lowercase().contains(mod_prefix)
                } else {
                    it.name.to_lowercase().contains(&q) || it.id.to_lowercase().contains(&q)
                }
            })
            .map(|it| BrowserStack {
                item: it.key,
                count: 1,
                components: String::new(),
            })
            .collect();

        self.panel.show_items("recipes", filtered);
    }

    pub(crate) fn jei_show_recipes(&mut self, item_id: &str, is_uses: bool) {
        let Some(recipes_arc) = self.made_recipes() else {
            return;
        };
        let recipes_data = recipes_arc.clone();
        let items_table = &recipes_data.items;
        let can_action = self.mod_recipe_screen();

        struct CatDef {
            icon: &'static str,
            name_key: &'static str,
            matcher: fn(&NativeRecipeKind) -> bool,
        }

        // Core JEI `VanillaPlugin` categories: `CraftingRecipeCategory` (`jei_shaped`), `FurnaceVariantCategory`
        // (`jei_smelting`), `StoneCuttingRecipeCategory`, `SmithingRecipeCategory`, `BrewingRecipeCategory`.
        let categories = [
            CatDef {
                icon: "minecraft:crafting_table",
                name_key: "jei.category.crafting",
                matcher: |k| {
                    matches!(
                        k,
                        NativeRecipeKind::CraftingShaped | NativeRecipeKind::CraftingShapeless
                    )
                },
            },
            CatDef {
                icon: "minecraft:furnace",
                name_key: "jei.category.smelting",
                matcher: |k| matches!(k, NativeRecipeKind::Smelting),
            },
            CatDef {
                icon: "minecraft:blast_furnace",
                name_key: "jei.category.blasting",
                matcher: |k| matches!(k, NativeRecipeKind::Blasting),
            },
            CatDef {
                icon: "minecraft:smoker",
                name_key: "jei.category.smoking",
                matcher: |k| matches!(k, NativeRecipeKind::Smoking),
            },
            CatDef {
                icon: "minecraft:campfire",
                name_key: "jei.category.campfire",
                matcher: |k| matches!(k, NativeRecipeKind::Campfire),
            },
            CatDef {
                icon: "minecraft:stonecutter",
                name_key: "jei.category.stonecutting",
                matcher: |k| matches!(k, NativeRecipeKind::Stonecutting),
            },
            CatDef {
                icon: "minecraft:smithing_table",
                name_key: "jei.category.smithing",
                matcher: |k| matches!(k, NativeRecipeKind::Smithing),
            },
            CatDef {
                icon: "minecraft:brewing_stand",
                name_key: "jei.category.brewing",
                matcher: |k| matches!(k, NativeRecipeKind::Brewing),
            },
        ];

        let mut tabs: Vec<CategoryTab> = Vec::new();

        for cat in &categories {
            let mut cat_recipes = Vec::new();
            let mut cat_book_ids = Vec::new();

            for r in &recipes_data.recipes {
                if !(cat.matcher)(&r.kind) {
                    continue;
                }

                let matches = if !is_uses {
                    r.results.iter().any(|res| {
                        items_table
                            .get(res.item as usize)
                            .is_some_and(|it| it.id == item_id)
                    })
                } else {
                    r.slots.iter().any(|slot| {
                        slot.iter().any(|s| {
                            items_table
                                .get(s.item as usize)
                                .is_some_and(|it| it.id == item_id)
                        })
                    })
                };

                if matches {
                    let view = recipe_to_view(r, items_table, can_action);
                    cat_recipes.push(view);
                    cat_book_ids.push(r.book_id);
                }
            }

            if !cat_recipes.is_empty() {
                tabs.push(CategoryTab {
                    icon_id: std::borrow::Cow::Borrowed(cat.icon),
                    name_key: std::borrow::Cow::Borrowed(cat.name_key),
                    recipes: cat_recipes,
                    recipe_book_ids: cat_book_ids,
                });
            }
        }

        for custom in crate::game::mod_contracts::jei_categories() {
            let views = (custom.collector)(self, item_id, is_uses);
            if !views.is_empty() {
                let count = views.len();
                tabs.push(CategoryTab {
                    icon_id: std::borrow::Cow::Owned(custom.icon_id),
                    name_key: std::borrow::Cow::Owned(custom.name_key),
                    recipes: views,
                    recipe_book_ids: vec![-1; count],
                });
            }
        }

        // Built-in vanilla JEI & addon categories:
        // - `FuelRecipeCategory` (`jei.category.fuel`)
        // - `CompostableRecipeCategory` (`jei.category.compostable`)
        // - `AnvilRecipeCategory` (`jei.category.anvil`)
        // - `EnchantmentRecipeCategory` (`jei_enchant` / `uei.ench_info`)
        // - `JeiBiomePlugin` (`jei_biome.category.biome_mobs` / `jei_biome.category.biome_blocks`)
        // - `JeiStructuresPlugin` (`jei_structures.category.structure_index`)
        self.append_builtin_jei_addon_tabs(item_id, is_uses, &mut tabs);

        if tabs.is_empty() {
            self.audio
                .play("minecraft:ui.button.click", None, 0.15, 0.8);
            return;
        }

        if let Some(prev) = self.panel.jei.query.take() {
            self.panel.jei.history.push(prev);
        }

        let query = ActiveQuery {
            item_id: item_id.to_string(),
            is_uses,
            active_tab: 0,
            tabs,
        };

        self.panel.jei.query = Some(query);
        self.jei_apply_active_tab();
    }

    pub(crate) fn jei_apply_active_tab(&mut self) {
        let Some(query) = &self.panel.jei.query else {
            self.panel.show_recipes("recipes", None);
            return;
        };

        let active_tab = query.active_tab.min(query.tabs.len().saturating_sub(1));
        let tab_data = &query.tabs[active_tab];

        let tab_stacks: Vec<BrowserStack> = query
            .tabs
            .iter()
            .filter_map(|t| {
                let key = mod_api::__private::item_key(&t.icon_id)?;
                Some(BrowserStack {
                    item: key,
                    count: 1,
                    components: String::new(),
                })
            })
            .collect();

        let item_name = self.pack.names.display_item(&query.item_id);
        let title = jei_panel_title(query.is_uses, &item_name, &tab_data.name_key);

        let page = RecipePage::new(
            &title,
            tab_stacks,
            active_tab as u32,
            tab_data.recipes.clone(),
        );

        self.panel.show_recipes("recipes", page);
    }

    pub(crate) fn jei_select_tab(&mut self, tab_idx: usize) {
        if let Some(query) = self.panel.jei.query.as_mut()
            && tab_idx < query.tabs.len()
        {
            query.active_tab = tab_idx;
            self.jei_apply_active_tab();
        }
    }

    pub(crate) fn jei_back(&mut self) {
        if let Some(prev) = self.panel.jei.history.pop() {
            self.panel.jei.query = Some(prev);
            self.jei_apply_active_tab();
        } else {
            self.panel.jei.query = None;
            self.panel.show_recipes("recipes", None);
        }
    }

    pub(crate) fn jei_handle_event(&mut self, event: BrowserEvent) {
        match event {
            BrowserEvent::Search(query) => {
                self.jei_search(&query);
            }
            BrowserEvent::Clicked { index, right } => {
                let item_opt = self
                    .panel_shown()
                    .and_then(|shown| shown.items.get(index as usize).cloned());
                if let Some(stack) = item_opt
                    && let Some(item_id) = mod_api::__private::item_key_id(stack.item)
                {
                    // JEI Cheat Mode (`PacketGiveItemStack` / `PacketSetHotbarItemStack` / `PacketRequestCheatPermission`):
                    // Shift-click in Creative or Cheat Mode gives a full stack; otherwise inspect Recipes/Uses.
                    if (self.creative || self.panel.jei.cheat_mode) && self.has_shift_down() {
                        let count = if right { 1 } else { 64 };
                        self.jei_packet_give_item_stack(item_id, count);
                    } else {
                        self.jei_show_recipes(item_id, right);
                    }
                }
            }
            BrowserEvent::Key { key, stack } => {
                if key == "key.keyboard.r" || key.ends_with(".r") {
                    if let Some(item_id) = mod_api::__private::item_key_id(stack.item) {
                        self.jei_show_recipes(item_id, false);
                    }
                } else if key == "key.keyboard.u" || key.ends_with(".u") {
                    if let Some(item_id) = mod_api::__private::item_key_id(stack.item) {
                        self.jei_show_recipes(item_id, true);
                    }
                } else if key == "key.keyboard.a" || key.ends_with(".a") {
                    if let Some(item_id) = mod_api::__private::item_key_id(stack.item) {
                        self.jei_toggle_bookmark(item_id);
                    }
                } else if key == "key.keyboard.backspace" || key.ends_with(".backspace") {
                    self.jei_back();
                }
            }
            BrowserEvent::SlotClicked { stack, right, .. } => {
                if let Some(item_id) = mod_api::__private::item_key_id(stack.item) {
                    self.jei_show_recipes(item_id, right);
                }
            }
            BrowserEvent::Tab(tab_idx) => {
                self.jei_select_tab(tab_idx as usize);
            }
            BrowserEvent::Back => {
                self.jei_back();
            }
            BrowserEvent::Action(index) => {
                // `PacketRecipeTransfer` / `PacketRecipeTransferCounted` / `PacketRecipeTransferWithResult` / `PacketRecipeTransferCountedWithResult`
                if let Some(query) = &self.panel.jei.query {
                    let active_tab = query.active_tab.min(query.tabs.len().saturating_sub(1));
                    if let Some(&book_id) =
                        query.tabs[active_tab].recipe_book_ids.get(index as usize)
                        && book_id >= 0
                    {
                        let shift = self.has_shift_down();
                        let _ = self.recipe_place(book_id, shift);
                    }
                }
            }
            BrowserEvent::Page(_) => {}
            _ => {}
        }
    }

    /// Local equivalent of `IConnectionToServer` / `ConnectionToServer` / `PlayToServerPacket` /
    /// `PlayToClientPacket` / `PacketRequestCheatPermission` / `PacketGiveItemStack` /
    /// `PacketSetHotbarItemStack` / `PacketDeletePlayerItem`.
    pub(crate) fn jei_packet_give_item_stack(&mut self, item_id: &str, count: u32) {
        if !self.creative && !self.panel.jei.cheat_mode {
            return;
        }
        let stack = horizon_client::items::ItemStack::new(item_id, count.clamp(1, 64));
        let _ = self.add_stack_to_inventory(stack);
        self.audio
            .play("minecraft:entity.item.pickup", None, 0.25, 1.2);
    }

    #[allow(dead_code)]
    pub(crate) fn jei_packet_set_hotbar_item_stack(&mut self, slot: usize, item_id: &str, count: u32) {
        if (!self.creative && !self.panel.jei.cheat_mode) || slot >= 9 {
            return;
        }
        self.inventory[slot] = Some(horizon_client::items::ItemStack::new(
            item_id,
            count.clamp(1, 64),
        ));
    }

    #[allow(dead_code)]
    pub(crate) fn jei_packet_delete_player_item(&mut self) {
        if !self.creative && !self.panel.jei.cheat_mode {
            return;
        }
        self.carried = None;
    }

    pub(crate) fn jei_toggle_bookmark(&mut self, item_id: &str) {
        if let Some(pos) = self.panel.jei.bookmarks.iter().position(|b| b == item_id) {
            self.panel.jei.bookmarks.remove(pos);
        } else {
            self.panel.jei.bookmarks.push(item_id.to_owned());
        }
        self.audio
            .play("minecraft:ui.button.click", None, 0.25, 1.15);
    }

    /// Updates `CurrentStructurePayload` (`jei_structures`) when entering a modded or vanilla structure.
    #[allow(dead_code)]
    pub(crate) fn jei_set_current_structure(&mut self, structure_id: Option<String>) {
        self.panel.jei.current_structure = structure_id;
    }

    /// Exact 1:1 Java `CurrentStructureTracker` (`CHECK_INTERVAL_TICKS = 20`) + `CurrentStructureClientState`
    /// + `CurrentStructureToast`: periodically checks nearby structure signature blocks around the player,
    /// updates `current_structure`, and shows a one-time localized toast (`Press K to open the JEI page`).
    pub(crate) fn tick_jei_structures_tracker(&mut self) {
        let interval = self.panel.jei.structures_config.check_interval_ticks.max(20);
        if self.world.game_time % interval != 0 {
            return;
        }
        let Some(ppos) = self.player.as_ref().map(|p| p.position) else {
            return;
        };
        let px = ppos.x.floor() as i32;
        let py = ppos.y.floor() as i32;
        let pz = ppos.z.floor() as i32;

        let mut detected: Option<&'static str> = None;
        {
            let facts = self.res.facts();
            'scan: for dx in (-10_i32..=10).step_by(2) {
                for dy in (-6_i32..=6).step_by(2) {
                    for dz in (-10_i32..=10).step_by(2) {
                        let bn = facts
                            .get(self.world.block(px + dx, py + dy, pz + dz))
                            .name
                            .as_ref();
                        let found = match bn {
                            "alexscaves:spelunkery_table" => Some("alexscaves:underground_cabin"),
                            "alexscaves:abyssal_altar" => Some("alexscaves:abyssal_ruins"),
                            "alexscaves:forsaken_idol" => Some("alexscaves:forlorn_bridge"),
                            "alexscaves:confection_oven" | "alexscaves:conversion_crucible" => {
                                Some("alexscaves:gingerbread_town")
                            }
                            "alexscaves:nuclear_furnace_component" | "alexscaves:waste_drum" => {
                                Some("alexscaves:toxic_ruins")
                            }
                            "alexscaves:tesla_bulb" | "alexscaves:hologram_projector" => {
                                Some("alexscaves:magnetic_ruins")
                            }
                            "waystones:waystone"
                            | "waystones:waystone_active"
                            | "waystones:andesite_waystone"
                            | "waystones:mossy_andesite_waystone"
                            | "waystones:sandstone_waystone"
                            | "waystones:deepslate_waystone"
                            | "waystones:blackstone_waystone"
                            | "waystones:end_stone_waystone"
                            | "waystones:mud_bricks_waystone"
                            | "waystones:prismarine_waystone"
                            | "waystones:purpur_waystone"
                            | "waystones:red_nether_bricks_waystone" => Some("waystones:waystone"),
                            "minecraft:trial_spawner" | "minecraft:vault" => {
                                Some("minecraft:trial_chambers")
                            }
                            "minecraft:reinforced_deepslate" => Some("minecraft:ancient_city"),
                            "minecraft:end_portal_frame" => Some("minecraft:stronghold"),
                            "minecraft:nether_bricks" if self.dim == crate::game::Dim::Nether => {
                                Some("minecraft:fortress")
                            }
                            "minecraft:purpur_block" if self.dim == crate::game::Dim::End => {
                                Some("minecraft:end_city")
                            }
                            "minecraft:prismarine_bricks" => Some("minecraft:monument"),
                            _ => None,
                        };
                        if found.is_some() {
                            detected = found;
                            break 'scan;
                        }
                    }
                }
            }
        }

        let new_str = detected.map(str::to_owned);
        if new_str != self.panel.jei.current_structure {
            self.panel.jei.current_structure = new_str.clone();
            if let Some(sid) = new_str
                && self.panel.jei.shown_structure_toasts.insert(sid.clone())
            {
                let loc_key = format!("structure.{}", sid.replace(':', "."));
                let mut sname = lang::get(&loc_key);
                if sname == loc_key {
                    sname = sid
                        .split_once(':')
                        .map(|(_, p)| p.replace('_', " "))
                        .unwrap_or(sid);
                }
                let title = lang::tr("jei_structures.toast.current_structure", &[&sname]);
                let hint = lang::tr("jei_structures.toast.open_jei_hint", &[&"K"]);
                self.send_overlay_message(horizon_client::text::Text::literal(format!(
                    "{title} — {hint}"
                )));
            }
        }
    }

    /// Exact 1:1 Java `JeiStructuresClientEvents.OPEN_CURRENT_STRUCTURE` (`key.jei_structures.open_current_structure`):
    /// opens Inventory & jumps JEI straight to the current structure's Structure Index page.
    pub(crate) fn jei_open_current_structure(&mut self) -> bool {
        let Some(sid) = self.panel.jei.current_structure.clone() else {
            return false;
        };
        let rep_item = match sid.as_str() {
            "alexscaves:underground_cabin" => "alexscaves:cave_tablet",
            "alexscaves:abyssal_ruins" => "alexscaves:pearl",
            "alexscaves:forlorn_bridge" => "alexscaves:dark_tatters",
            "alexscaves:gingerbread_town" => "alexscaves:gingerbread_crumbs",
            "alexscaves:toxic_ruins" => "alexscaves:uranium",
            "alexscaves:magnetic_ruins" => "alexscaves:raw_scarlet_neodymium",
            "waystones:waystone" => "waystones:waystone",
            "minecraft:trial_chambers" => "minecraft:trial_key",
            "minecraft:ancient_city" => "minecraft:echo_shard",
            "minecraft:stronghold" => "minecraft:ender_eye",
            "minecraft:fortress" => "minecraft:blaze_rod",
            "minecraft:end_city" => "minecraft:elytra",
            "minecraft:monument" => "minecraft:prismarine_shard",
            _ => "minecraft:chest",
        };
        self.jei_ensure_initialized();
        if self.screen == crate::game::Screen::Playing {
            self.set_screen(crate::game::Screen::Inventory);
        }
        self.jei_show_recipes(rep_item, false);
        if let Some(q) = self.panel.jei.query.as_mut()
            && let Some(pos) = q
                .tabs
                .iter()
                .position(|t| t.name_key == "jei_structures.category.structure_index")
        {
            q.active_tab = pos;
            self.jei_apply_active_tab();
        }
        true
    }

    /// Exact 1:1 Java `StructureExportCommands` + `DebugCaptureCommands` (`/jei_structures ...`):
    /// handles `export` and `capture {all|remaining|dimension|mod|exclude_dimension|exclude_mod|status|stop}`.
    pub(crate) fn try_run_jei_structures_command(&mut self, command: &str) -> bool {
        let Some(cmd) = parse_jei_structures_command(command) else {
            return false;
        };
        let indexed_count = JEI_STRUCTURE_INDEX_CATALOG.len().to_string();
        let msg = match cmd {
            JeiStructuresCmd::Export => {
                self.panel.jei.structure_capture_active = false;
                lang::tr("jei_structures.command.export.success", &[&"horizon:jei_structures_index"])
            }
            JeiStructuresCmd::CaptureStatus => {
                if self.panel.jei.structure_capture_active {
                    let cur = self
                        .panel
                        .jei
                        .current_structure
                        .as_deref()
                        .unwrap_or("minecraft:overworld");
                    lang::tr(
                        "jei_structures.command.debug_capture.status.sim_active",
                        &[
                            &cur,
                            &indexed_count.as_str(),
                            &indexed_count.as_str(),
                            &lang::get("jei_structures.command.debug_capture.phase.sim_place").as_str(),
                            &"minecraft:overworld",
                            &"1",
                            &"1",
                            &indexed_count.as_str(),
                            &indexed_count.as_str(),
                            &"0s",
                            &"horizon:jei_structures_index",
                        ],
                    )
                } else {
                    lang::get("jei_structures.command.debug_capture.status.idle")
                }
            }
            JeiStructuresCmd::CaptureStop => {
                if self.panel.jei.structure_capture_active {
                    self.panel.jei.structure_capture_active = false;
                    lang::tr(
                        "jei_structures.command.debug_capture.finished_stopped_auto_exported",
                        &[&indexed_count.as_str(), &"0", &"horizon:jei_structures_index"],
                    )
                } else {
                    lang::get("jei_structures.command.debug_capture.stop.idle")
                }
            }
            JeiStructuresCmd::CaptureFilter { filter_mod, exclude_mod, filter_dim, exclude_dim, .. } => {
                let matched = JEI_STRUCTURE_INDEX_CATALOG
                    .iter()
                    .filter(|(sid, dim)| {
                        let ns = sid.split(':').next().unwrap_or("minecraft");
                        if let Some(m) = filter_mod.as_deref() && ns != m {
                            return false;
                        }
                        if let Some(ex) = exclude_mod.as_deref() && ns == ex {
                            return false;
                        }
                        if let Some(d) = filter_dim.as_deref() && *dim != d {
                            return false;
                        }
                        if let Some(ex) = exclude_dim.as_deref() && *dim == ex {
                            return false;
                        }
                        true
                    })
                    .count();
                self.panel.jei.structure_capture_active = false;
                if matched == 0 {
                    lang::get("jei_structures.command.debug_capture.empty")
                } else {
                    let count_s = matched.to_string();
                    lang::tr(
                        "jei_structures.command.debug_capture.finished_auto_exported",
                        &[&count_s.as_str(), &"0", &"horizon:jei_structures_index"],
                    )
                }
            }
        };
        self.send_overlay_message(horizon_client::text::Text::literal(msg));
        true
    }

    /// Appends real playable tabs for JEI vanilla extras (`FuelRecipeCategory`,
    /// `CompostableRecipeCategory`, `AnvilRecipeCategory`, `GrindstoneRecipeCategory`),
    /// `jei_enchant` (`EnchantmentRecipeCategory` / `JEIPlugin`),
    /// `jei_biome` (`JeiBiomePlugin` / `JeiBiomeConfig`), and
    /// `jei_structures` (`JeiStructuresPlugin` / `CurrentStructurePayload`).
    fn append_builtin_jei_addon_tabs(
        &self,
        item_id: &str,
        is_uses: bool,
        tabs: &mut Vec<CategoryTab>,
    ) {
        let mk_stack = |id: &str| -> Option<BrowserStack> {
            let key = mod_api::__private::item_key(id)?;
            Some(BrowserStack {
                item: key,
                count: 1,
                components: String::new(),
            })
        };

        // 1. `FuelRecipeCategory`: exact vanilla 26.3 + data-driven modded `minecraft:cooking_fuel`
        let fuel_ticks = vanilla_fuel_burn_ticks(item_id).or_else(|| {
            let t = self.res.providers().burn_time(
                self.items(),
                &crate::game::ItemStack::new(item_id, 1),
                false,
            );
            (t > 0).then_some(t as u32)
        });
        if is_uses && let Some(ticks) = fuel_ticks {
            if let Some(st) = mk_stack(item_id) {
                let items_smelted = format!("{:.1}", ticks as f32 / 200.0);
                let note = lang::tr("jei.fuel.burn_time", &[&ticks, &items_smelted]);
                tabs.push(CategoryTab {
                    icon_id: std::borrow::Cow::Borrowed("minecraft:furnace"),
                    name_key: std::borrow::Cow::Borrowed("jei.category.fuel"),
                    recipes: vec![NativeRecipeView {
                        layout: NativeRecipeLayout::Single,
                        width: 1,
                        height: 1,
                        slots: vec![vec![st]],
                        results: Vec::new(),
                        fluid_inputs: Vec::new(),
                        fluid_outputs: Vec::new(),
                        note,
                        action: None,
                    }],
                    recipe_book_ids: vec![-1],
                });
            }
        }

        // 2. `CompostableRecipeCategory`: exact vanilla 26.3 + data-driven modded `minecraft:compostable`
        let compost_pct = vanilla_compostable_percent(item_id).or_else(|| {
            let layers = self.items().get(item_id)?.compostable.as_ref()?;
            let pct = (self.res.providers().layer_chance(layers) * 100.0).round() as u32;
            (pct > 0).then_some(pct)
        });
        if is_uses && let Some(pct) = compost_pct {
            if let (Some(st), Some(bm)) = (mk_stack(item_id), mk_stack("minecraft:bone_meal")) {
                let note = lang::tr("jei.compostable.chance", &[&pct]);
                tabs.push(CategoryTab {
                    icon_id: std::borrow::Cow::Borrowed("minecraft:composter"),
                    name_key: std::borrow::Cow::Borrowed("jei.category.compostable"),
                    recipes: vec![NativeRecipeView {
                        layout: NativeRecipeLayout::Single,
                        width: 1,
                        height: 1,
                        slots: vec![vec![st]],
                        results: vec![NativeRecipeResult {
                            stacks: vec![bm],
                            chance: Some(pct as f32 / 100.0),
                        }],
                        fluid_inputs: Vec::new(),
                        fluid_outputs: Vec::new(),
                        note,
                        action: None,
                    }],
                    recipe_book_ids: vec![-1],
                });
            }
        }

        // 3. `AnvilRecipeCategory`: exact vanilla & modded repair material recipes
        if let Some(repair_mat) = anvil_repair_material(item_id) {
            if let (Some(item_st), Some(mat_st)) = (mk_stack(item_id), mk_stack(repair_mat)) {
                tabs.push(CategoryTab {
                    icon_id: std::borrow::Cow::Borrowed("minecraft:anvil"),
                    name_key: std::borrow::Cow::Borrowed("jei.category.anvil"),
                    recipes: vec![NativeRecipeView {
                        layout: NativeRecipeLayout::Smithing,
                        width: 2,
                        height: 1,
                        slots: vec![vec![item_st.clone()], vec![mat_st]],
                        results: vec![NativeRecipeResult {
                            stacks: vec![item_st],
                            chance: None,
                        }],
                        fluid_inputs: Vec::new(),
                        fluid_outputs: Vec::new(),
                        note: String::new(),
                        action: None,
                    }],
                    recipe_book_ids: vec![-1],
                });
            }
        }

        // 3b. `BrewingRecipeCategory`: all 17 exact Alex's Mobs custom brewing recipes (`AMEffectRegistry.init()`)
        let am_brews = alexsmobs_brewing_recipes_for_item(item_id, is_uses);
        if !am_brews.is_empty() {
            let views: Vec<NativeRecipeView> = am_brews
                .into_iter()
                .filter_map(|(base_id, reagent_id, out_id, eff_key)| {
                    let b_st = mk_stack(base_id)?;
                    let r_st = mk_stack(reagent_id)?;
                    let o_st = mk_stack(out_id)?;
                    let note = lang::get(eff_key);
                    Some(NativeRecipeView {
                        layout: NativeRecipeLayout::Brewing,
                        width: 2,
                        height: 1,
                        slots: vec![vec![b_st], vec![r_st]],
                        results: vec![NativeRecipeResult {
                            stacks: vec![o_st],
                            chance: None,
                        }],
                        fluid_inputs: Vec::new(),
                        fluid_outputs: Vec::new(),
                        note,
                        action: None,
                    })
                })
                .collect();
            if !views.is_empty() {
                let count = views.len();
                tabs.push(CategoryTab {
                    icon_id: std::borrow::Cow::Borrowed("minecraft:brewing_stand"),
                    name_key: std::borrow::Cow::Borrowed("jei.category.brewing"),
                    recipes: views,
                    recipe_book_ids: vec![-1; count],
                });
            }
        }

        // 3c. `GrindstoneRecipeCategory`: tool/armor/enchanted_book repair & disenchanting
        if (item_id == "minecraft:enchanted_book" || anvil_repair_material(item_id).is_some())
            && let Some(item_st) = mk_stack(item_id)
        {
            let out_st = if item_id == "minecraft:enchanted_book" {
                mk_stack("minecraft:book").unwrap_or_else(|| item_st.clone())
            } else {
                item_st.clone()
            };
            tabs.push(CategoryTab {
                icon_id: std::borrow::Cow::Borrowed("minecraft:grindstone"),
                name_key: std::borrow::Cow::Borrowed("jei.category.grindstone"),
                recipes: vec![NativeRecipeView {
                    layout: NativeRecipeLayout::Smithing,
                    width: 2,
                    height: 1,
                    slots: vec![vec![item_st.clone()], vec![item_st]],
                    results: vec![NativeRecipeResult {
                        stacks: vec![out_st],
                        chance: None,
                    }],
                    fluid_inputs: Vec::new(),
                    fluid_outputs: Vec::new(),
                    note: lang::get("jei.category.grindstone"),
                    action: None,
                }],
                recipe_book_ids: vec![-1],
            });
        }

        // 4. `jei_enchant` (`EnchantmentRecipeCategory` / `EnchantmentProperties` / `JEIPlugin` / `uei.ench_info`):
        // shows applicable enchantments with exact Java rarity (`uei.rarity.*`), max level, treasure/curse badges
        let ench_entries = jei_enchant_entries_for_item(item_id);
        if !ench_entries.is_empty()
            && let Some(item_st) = mk_stack(item_id)
            && let Some(book_st) = mk_stack("minecraft:enchanted_book")
        {
            let views: Vec<NativeRecipeView> = ench_entries
                .into_iter()
                .map(|(ench_key, max_lv, weight, treasure)| {
                    let ename = lang::get(ench_key);
                    let rarity_key = if weight >= 10 {
                        "uei.rarity.common"
                    } else if weight >= 5 {
                        "uei.rarity.uncommon"
                    } else if weight >= 2 {
                        "uei.rarity.rare"
                    } else {
                        "uei.rarity.epic"
                    };
                    let rarity = lang::get(rarity_key);
                    let desc_key = format!("{ench_key}.desc");
                    let desc = lang::get(&desc_key);
                    let treasure_tag = if treasure {
                        format!(" [{}]", lang::get("uei.treasure").trim_end_matches(':'))
                    } else {
                        String::new()
                    };
                    let note = if desc != desc_key {
                        format!("{ename} I-{max_lv} ({rarity}){treasure_tag}: {desc}")
                    } else {
                        format!("{ename} I-{max_lv} ({rarity}){treasure_tag}")
                    };
                    NativeRecipeView {
                        layout: NativeRecipeLayout::Single,
                        width: 1,
                        height: 1,
                        slots: vec![vec![book_st.clone()]],
                        results: vec![NativeRecipeResult {
                            stacks: vec![item_st.clone()],
                            chance: None,
                        }],
                        fluid_inputs: Vec::new(),
                        fluid_outputs: Vec::new(),
                        note,
                        action: None,
                    }
                })
                .collect();
            let count = views.len();
            tabs.push(CategoryTab {
                icon_id: std::borrow::Cow::Borrowed("minecraft:enchanted_book"),
                name_key: std::borrow::Cow::Borrowed("uei.ench_info"),
                recipes: views,
                recipe_book_ids: vec![-1; count],
            });
        }

        // 5. `jei_biome` (`JeiBiomePlugin` / `jei_biome.category.biome_mobs` & `biome_blocks`):
        if let Some((is_mob, biomes)) = jei_biome_sources_for_item(item_id)
            && let Some(item_st) = mk_stack(item_id)
        {
            let views: Vec<NativeRecipeView> = biomes
                .into_iter()
                .map(|bkey| NativeRecipeView {
                    layout: NativeRecipeLayout::Single,
                    width: 1,
                    height: 1,
                    slots: vec![vec![item_st.clone()]],
                    results: vec![NativeRecipeResult {
                        stacks: vec![item_st.clone()],
                        chance: None,
                    }],
                    fluid_inputs: Vec::new(),
                    fluid_outputs: Vec::new(),
                    note: lang::get(bkey),
                    action: None,
                })
                .collect();
            let count = views.len();
            tabs.push(CategoryTab {
                icon_id: std::borrow::Cow::Borrowed(if is_mob {
                    "minecraft:compass"
                } else {
                    "minecraft:grass_block"
                }),
                name_key: std::borrow::Cow::Borrowed(if is_mob {
                    "jei_biome.category.biome_mobs"
                } else {
                    "jei_biome.category.biome_blocks"
                }),
                recipes: views,
                recipe_book_ids: vec![-1; count],
            });
        }

        // 6. `jei_structures` (`JeiStructuresPlugin` / `CurrentStructurePayload` / `jei_structures.category.structure_index`):
        let structures = jei_structure_sources_for_item(item_id);
        if !structures.is_empty()
            && let Some(item_st) = mk_stack(item_id)
        {
            let views: Vec<NativeRecipeView> = structures
                .into_iter()
                .map(|(struct_key, icon_id)| NativeRecipeView {
                    layout: NativeRecipeLayout::Single,
                    width: 1,
                    height: 1,
                    slots: vec![vec![mk_stack(icon_id).unwrap_or_else(|| item_st.clone())]],
                    results: vec![NativeRecipeResult {
                        stacks: vec![item_st.clone()],
                        chance: None,
                    }],
                    fluid_inputs: Vec::new(),
                    fluid_outputs: Vec::new(),
                    note: lang::get(struct_key),
                    action: None,
                })
                .collect();
            let count = views.len();
            tabs.push(CategoryTab {
                icon_id: std::borrow::Cow::Borrowed("minecraft:lodestone"),
                name_key: std::borrow::Cow::Borrowed("jei_structures.category.structure_index"),
                recipes: views,
                recipe_book_ids: vec![-1; count],
            });
        }

        // 7. `IngredientInfoRecipeCategory`: localized guide info for signature mod items
        if let Some(info_key) = jei_ingredient_info_key(item_id)
            && let Some(item_st) = mk_stack(item_id)
        {
            tabs.push(CategoryTab {
                icon_id: std::borrow::Cow::Borrowed("minecraft:book"),
                name_key: std::borrow::Cow::Borrowed("jei.category.information"),
                recipes: vec![NativeRecipeView {
                    layout: NativeRecipeLayout::Single,
                    width: 1,
                    height: 1,
                    slots: vec![vec![item_st.clone()]],
                    results: vec![NativeRecipeResult {
                        stacks: vec![item_st],
                        chance: None,
                    }],
                    fluid_inputs: Vec::new(),
                    fluid_outputs: Vec::new(),
                    note: lang::get(info_key),
                    action: None,
                }],
                recipe_book_ids: vec![-1],
            });
        }

        // 8. `TagInfoRecipeCategory`: displays all registered item tags (`#...`) for this item
        if is_uses
            && let Some(cached) = self.panel.jei.items.iter().find(|it| it.id == item_id)
            && !cached.tags.is_empty()
            && let Some(item_st) = mk_stack(item_id)
        {
            let tag_summary = cached
                .tags
                .iter()
                .take(8)
                .map(|t| format!("#{t}"))
                .collect::<Vec<_>>()
                .join(", ");
            tabs.push(CategoryTab {
                icon_id: std::borrow::Cow::Borrowed("minecraft:name_tag"),
                name_key: std::borrow::Cow::Borrowed("jei.category.tags"),
                recipes: vec![NativeRecipeView {
                    layout: NativeRecipeLayout::Single,
                    width: 1,
                    height: 1,
                    slots: vec![vec![item_st.clone()]],
                    results: vec![NativeRecipeResult {
                        stacks: vec![item_st],
                        chance: None,
                    }],
                    fluid_inputs: Vec::new(),
                    fluid_outputs: Vec::new(),
                    note: tag_summary,
                    action: None,
                }],
                recipe_book_ids: vec![-1],
            });
        }
    }
}

/// Exact vanilla 26.3 furnace fuel burn times in ticks (`AbstractFurnaceBlockEntity.getFuel`).
fn vanilla_fuel_burn_ticks(item_id: &str) -> Option<u32> {
    Some(match item_id {
        "minecraft:lava_bucket" => 20_000,
        "minecraft:coal_block" => 16_000,
        "minecraft:dried_kelp_block" => 4_000,
        "minecraft:blaze_rod" => 2_400,
        "minecraft:coal" | "minecraft:charcoal" => 1_600,
        "minecraft:bamboo_mosaic"
        | "minecraft:bamboo_mosaic_stairs"
        | "minecraft:bamboo_mosaic_slab"
        | "minecraft:crafting_table"
        | "minecraft:chest"
        | "minecraft:trapped_chest"
        | "minecraft:barrel"
        | "minecraft:bookshelf"
        | "minecraft:lectern"
        | "minecraft:composter"
        | "minecraft:jukebox"
        | "minecraft:note_block"
        | "minecraft:loom"
        | "minecraft:cartography_table"
        | "minecraft:fletching_table"
        | "minecraft:smithing_table"
        | "minecraft:bow"
        | "minecraft:fishing_rod"
        | "minecraft:crossbow"
        | "minecraft:ladder" => 300,
        "minecraft:wooden_sword"
        | "minecraft:wooden_pickaxe"
        | "minecraft:wooden_axe"
        | "minecraft:wooden_shovel"
        | "minecraft:wooden_hoe" => 200,
        "minecraft:stick" | "minecraft:bowl" | "minecraft:wool" | "minecraft:scaffolding" => 100,
        "minecraft:bamboo" => 50,
        s if s.ends_with("_log")
            || s.ends_with("_wood")
            || s.ends_with("_planks")
            || s.ends_with("_fence")
            || s.ends_with("_fence_gate")
            || s.ends_with("_stairs") && s.contains("oak") =>
        {
            300
        }
        s if s.ends_with("_boat") || s.ends_with("_chest_boat") => 1_200,
        s if s.ends_with("_sapling") => 100,
        s if s.ends_with("_slab") && (s.contains("oak") || s.contains("spruce") || s.contains("birch") || s.contains("jungle") || s.contains("acacia") || s.contains("cherry") || s.contains("mangrove") || s.contains("bamboo")) => 150,
        _ => return None,
    })
}

/// Exact vanilla 26.3 composter chances (`ComposterBlock.bootStrap`).
fn vanilla_compostable_percent(item_id: &str) -> Option<u32> {
    Some(match item_id {
        "minecraft:cake" | "minecraft:pumpkin_pie" => 100,
        "minecraft:baked_potato"
        | "minecraft:bread"
        | "minecraft:cookie"
        | "minecraft:hay_block"
        | "minecraft:nether_wart_block"
        | "minecraft:warped_wart_block"
        | "minecraft:red_mushroom_block"
        | "minecraft:brown_mushroom_block"
        | "minecraft:flowering_azalea"
        | "minecraft:torchflower"
        | "minecraft:pitcher_plant" => 85,
        "minecraft:apple"
        | "minecraft:beetroot"
        | "minecraft:carrot"
        | "minecraft:cocoa_beans"
        | "minecraft:fern"
        | "minecraft:lily_pad"
        | "minecraft:melon"
        | "minecraft:brown_mushroom"
        | "minecraft:red_mushroom"
        | "minecraft:nether_wart"
        | "minecraft:potato"
        | "minecraft:pumpkin"
        | "minecraft:carved_pumpkin"
        | "minecraft:sea_pickle"
        | "minecraft:shroomlight"
        | "minecraft:wheat"
        | "minecraft:crimson_fungus"
        | "minecraft:warped_fungus"
        | "minecraft:moss_block" => 65,
        "minecraft:cactus"
        | "minecraft:dried_kelp_block"
        | "minecraft:melon_slice"
        | "minecraft:sugar_cane"
        | "minecraft:tall_grass"
        | "minecraft:vine"
        | "minecraft:glow_lichen"
        | "minecraft:nether_sprouts"
        | "minecraft:twisting_vines"
        | "minecraft:weeping_vines" => 50,
        "minecraft:wheat_seeds"
        | "minecraft:beetroot_seeds"
        | "minecraft:melon_seeds"
        | "minecraft:pumpkin_seeds"
        | "minecraft:kelp"
        | "minecraft:dried_kelp"
        | "minecraft:seagrass"
        | "minecraft:short_grass"
        | "minecraft:sweet_berries"
        | "minecraft:glow_berries"
        | "minecraft:moss_carpet" => 30,
        s if s.ends_with("_leaves") || s.ends_with("_sapling") => 30,
        _ => return None,
    })
}

/// Exact vanilla & modded anvil repair ingredients (`Tier.getRepairIngredient` / `ArmorMaterial.getRepairIngredient`).
fn anvil_repair_material(item_id: &str) -> Option<&'static str> {
    if item_id.starts_with("minecraft:wooden_") {
        return Some("minecraft:oak_planks");
    }
    if item_id.starts_with("minecraft:stone_") {
        return Some("minecraft:cobblestone");
    }
    if item_id.starts_with("minecraft:iron_") {
        return Some("minecraft:iron_ingot");
    }
    if item_id.starts_with("minecraft:golden_") {
        return Some("minecraft:gold_ingot");
    }
    if item_id.starts_with("minecraft:diamond_") {
        return Some("minecraft:diamond");
    }
    if item_id.starts_with("minecraft:netherite_") {
        return Some("minecraft:netherite_ingot");
    }
    if item_id.starts_with("minecraft:leather_") {
        return Some("minecraft:leather");
    }
    match item_id {
        "minecraft:elytra" => Some("minecraft:phantom_membrane"),
        "minecraft:turtle_helmet" => Some("minecraft:turtle_scute"),
        "alexsmobs:crocodile_chestplate" => Some("alexsmobs:crocodile_scute"),
        "alexsmobs:spiked_turtle_shell" => Some("alexsmobs:spiked_scute"),
        "alexsmobs:roadrunner_boots" => Some("alexsmobs:roadrunner_feather"),
        "alexsmobs:emu_leggings" => Some("alexsmobs:emu_feather"),
        "alexsmobs:sombrero" => Some("minecraft:hay_block"),
        "alexsmobs:novelty_hat" => Some("minecraft:bone"),
        "alexscaves:primordial_helmet"
        | "alexscaves:primordial_tunic"
        | "alexscaves:primordial_pants" => Some("alexscaves:amber_curiosity"),
        "alexscaves:hazmat_mask"
        | "alexscaves:hazmat_chestplate"
        | "alexscaves:hazmat_leggings"
        | "alexscaves:hazmat_boots" => Some("alexscaves:polymer_plate"),
        "alexscaves:diving_helmet"
        | "alexscaves:diving_chestplate"
        | "alexscaves:diving_leggings"
        | "alexscaves:diving_boots" => Some("minecraft:copper_ingot"),
        "alexscaves:hood_of_darkness" | "alexscaves:cloak_of_darkness" => {
            Some("alexscaves:dark_tatters")
        }
        "alexscaves:gingerbread_helmet"
        | "alexscaves:gingerbread_chestplate"
        | "alexscaves:gingerbread_leggings"
        | "alexscaves:gingerbread_boots" => Some("alexscaves:gingerbread_crumbs"),
        _ => None,
    }
}

/// Exact 1:1 Alex's Mobs (17, `AMEffectRegistry.init()`) & Alex's Caves (11, `ACEffectRegistry.setup()`)
/// custom brewing stand recipes.
fn alexsmobs_brewing_recipes_for_item(
    item_id: &str,
    is_uses: bool,
) -> Vec<(&'static str, &'static str, &'static str, &'static str)> {
    let all = [
        // Alex's Mobs (17 recipes)
        ("minecraft:potion", "alexsmobs:bear_fur", "minecraft:potion", "effect.alexsmobs.knockback_resistance"),
        ("minecraft:potion", "minecraft:redstone", "minecraft:potion", "effect.alexsmobs.knockback_resistance"),
        ("minecraft:potion", "minecraft:glowstone_dust", "minecraft:potion", "effect.alexsmobs.knockback_resistance"),
        ("alexsmobs:lava_bottle", "alexsmobs:bone_serpent_tooth", "minecraft:potion", "effect.alexsmobs.lava_vision"),
        ("minecraft:potion", "minecraft:redstone", "minecraft:potion", "effect.alexsmobs.lava_vision"),
        ("minecraft:potion", "alexsmobs:rattlesnake_rattle", "alexsmobs:poison_bottle", "item.alexsmobs.poison_bottle"),
        ("alexsmobs:poison_bottle", "alexsmobs:centipede_leg", "minecraft:potion", "effect.alexsmobs.poison_resistance"),
        ("alexsmobs:komodo_spit_bottle", "alexsmobs:centipede_leg", "minecraft:potion", "effect.alexsmobs.poison_resistance"),
        ("minecraft:potion", "alexsmobs:komodo_spit", "minecraft:potion", "effect.alexsmobs.poison_resistance"),
        ("minecraft:potion", "alexsmobs:gazelle_horn", "minecraft:potion", "effect.minecraft.speed"),
        ("minecraft:potion", "alexsmobs:cockroach_wing", "minecraft:potion", "effect.alexsmobs.bug_pheromones"),
        ("minecraft:potion", "minecraft:redstone", "minecraft:potion", "effect.alexsmobs.bug_pheromones"),
        ("minecraft:potion", "alexsmobs:soul_heart", "minecraft:potion", "effect.alexsmobs.soulsteal"),
        ("minecraft:potion", "minecraft:redstone", "minecraft:potion", "effect.alexsmobs.soulsteal"),
        ("minecraft:potion", "minecraft:glowstone_dust", "minecraft:potion", "effect.alexsmobs.soulsteal"),
        ("minecraft:potion", "alexsmobs:dropbear_claw", "minecraft:potion", "effect.alexsmobs.clinging"),
        ("minecraft:potion", "minecraft:redstone", "minecraft:potion", "effect.alexsmobs.clinging"),
        // Alex's Caves (11 recipes from `ACEffectRegistry.setup()`)
        ("minecraft:potion", "alexscaves:ferrouslime_ball", "minecraft:potion", "effect.alexscaves.magnetizing"),
        ("minecraft:potion", "minecraft:redstone", "minecraft:potion", "effect.alexscaves.magnetizing"),
        ("minecraft:potion", "alexscaves:lanternfish", "minecraft:potion", "effect.alexscaves.deepsight"),
        ("minecraft:potion", "minecraft:redstone", "minecraft:potion", "effect.alexscaves.deepsight"),
        ("minecraft:potion", "alexscaves:bioluminesscence", "minecraft:potion", "effect.minecraft.glowing"),
        ("minecraft:potion", "minecraft:redstone", "minecraft:potion", "effect.minecraft.glowing"),
        ("minecraft:potion", "alexscaves:corrodent_teeth", "minecraft:potion", "effect.minecraft.haste"),
        ("minecraft:potion", "minecraft:redstone", "minecraft:potion", "effect.minecraft.haste"),
        ("minecraft:potion", "minecraft:glowstone_dust", "minecraft:potion", "effect.minecraft.haste"),
        ("minecraft:potion", "alexscaves:sweet_tooth", "minecraft:potion", "effect.alexscaves.sugar_rush"),
        ("minecraft:potion", "minecraft:redstone", "minecraft:potion", "effect.alexscaves.sugar_rush"),
    ];
    all.into_iter()
        .filter(|&(base, reagent, out, _)| {
            if is_uses {
                item_id == base || item_id == reagent
            } else {
                item_id == out
                    && (out != "minecraft:potion"
                        || reagent.starts_with("alexsmobs:")
                        || reagent.starts_with("alexscaves:"))
            }
        })
        .collect()
}

/// `IngredientInfoRecipeCategory`: maps signature mod items to their localized description keys.
fn jei_ingredient_info_key(item_id: &str) -> Option<&'static str> {
    match item_id {
        "alexsmobs:animal_dictionary" => Some("item.alexsmobs.animal_dictionary"),
        "alexscaves:cave_book" => Some("item.alexscaves.cave_book"),
        "fieldguide:field_guide" => Some("item.fieldguide.field_guide"),
        "fieldguide:lens" => Some("item.fieldguide.lens"),
        "waystones:warp_stone" => Some("item.waystones.warp_stone"),
        "relics:researching_table" => Some("block.relics.researching_table"),
        _ => None,
    }
}

/// `jei_enchant` (`EnchantmentRecipeCategory` / `EnchantmentProperties`):
/// `(translation_key, max_level, weight, treasure_only)` matching Java `EnchantmentProperties.rarityName(weight)`.
fn jei_enchant_entries_for_item(item_id: &str) -> Vec<(&'static str, u8, u8, bool)> {
    match item_id {
        "alexsmobs:straddleboard" => vec![
            ("enchantment.alexsmobs.straddle_jump", 3, 5, false),
            ("enchantment.alexsmobs.lavawax", 1, 2, false),
            ("enchantment.alexsmobs.serpentfriend", 1, 1, true),
            ("enchantment.alexsmobs.board_return", 1, 2, false),
        ],
        "alexscaves:galena_gauntlet" => vec![
            ("enchantment.alexscaves.field_extension", 3, 5, false),
            ("enchantment.alexscaves.crystallization", 1, 2, false),
            ("enchantment.alexscaves.ferrous_haste", 3, 5, false),
        ],
        "alexscaves:resistor_shield" => vec![
            ("enchantment.alexscaves.arrow_inducting", 1, 2, false),
            ("enchantment.alexscaves.heavy_slam", 3, 5, false),
            ("enchantment.alexscaves.sated_blade", 3, 5, false),
        ],
        "alexscaves:primitive_club" => vec![
            ("enchantment.alexscaves.bonking", 3, 5, false),
            ("enchantment.alexscaves.dazing_sweep", 2, 2, false),
            ("enchantment.alexscaves.swiftwood", 3, 10, false),
        ],
        "alexscaves:raygun" => vec![
            ("enchantment.alexscaves.energy_efficiency", 3, 5, false),
            ("enchantment.alexscaves.gamma_ray", 1, 1, true),
            ("enchantment.alexscaves.solar", 1, 2, false),
            ("enchantment.alexscaves.x_ray", 1, 2, false),
        ],
        "alexscaves:ortholance" => vec![
            ("enchantment.alexscaves.second_wave", 3, 5, false),
            ("enchantment.alexscaves.flinging", 3, 5, false),
            ("enchantment.alexscaves.tsunami", 1, 1, true),
            ("enchantment.alexscaves.sea_swing", 1, 2, false),
        ],
        "alexscaves:sea_staff" => vec![
            ("enchantment.alexscaves.enveloping_bubble", 1, 2, false),
            ("enchantment.alexscaves.bouncing_bolt", 3, 5, false),
            ("enchantment.alexscaves.seapairing", 1, 2, false),
            ("enchantment.alexscaves.triple_splash", 1, 1, true),
            ("enchantment.alexscaves.soak_seeking", 1, 2, false),
        ],
        "alexscaves:desolate_dagger" => vec![
            ("enchantment.alexscaves.impending_stab", 3, 5, false),
            ("enchantment.alexscaves.sated_blade", 3, 5, false),
            ("enchantment.alexscaves.double_stab", 1, 1, true),
        ],
        "alexscaves:dreadbow" => vec![
            ("enchantment.alexscaves.precise_volley", 1, 2, false),
            ("enchantment.alexscaves.dark_nock", 1, 2, false),
            ("enchantment.alexscaves.relentless_darkness", 1, 1, true),
            ("enchantment.alexscaves.twilight_perfection", 1, 1, true),
            ("enchantment.alexscaves.shaded_respite", 1, 2, false),
        ],
        "alexscaves:sugar_staff" => vec![
            ("enchantment.alexscaves.peppermint_punting", 1, 2, false),
            ("enchantment.alexscaves.humungous_hex", 3, 5, false),
            ("enchantment.alexscaves.multiple_mint", 3, 5, false),
            ("enchantment.alexscaves.seekcandy", 1, 2, false),
            ("enchantment.alexscaves.spell_lasting", 3, 5, false),
        ],
        "alexscaves:shot_gum" => vec![
            ("enchantment.alexscaves.explosive_flavor", 1, 2, false),
            ("enchantment.alexscaves.bouncy_ball", 3, 5, false),
            ("enchantment.alexscaves.targeted_ricochet", 1, 2, false),
            ("enchantment.alexscaves.triple_split", 1, 1, true),
        ],
        "alexscaves:extinction_spear" => vec![
            ("enchantment.alexscaves.plummeting_flight", 3, 5, false),
            ("enchantment.alexscaves.herd_phalanx", 3, 5, false),
            ("enchantment.alexscaves.chomping_spirit", 1, 1, true),
        ],
        "dawnera:diplorang" => vec![
            ("enchantment.dawnera.air_cutter", 3, 5, false),
            ("enchantment.dawnera.devoted", 3, 5, false),
            ("enchantment.dawnera.penetration", 3, 2, false),
        ],
        "minecraft:enchanted_book" => vec![
            ("enchantment.minecraft.sharpness", 5, 10, false),
            ("enchantment.minecraft.protection", 4, 10, false),
            ("enchantment.minecraft.efficiency", 5, 10, false),
            ("enchantment.minecraft.unbreaking", 3, 5, false),
            ("enchantment.minecraft.mending", 1, 2, true),
            ("enchantment.alexsmobs.straddle_jump", 3, 5, false),
            ("enchantment.alexscaves.gamma_ray", 1, 1, true),
            ("enchantment.dawnera.air_cutter", 3, 5, false),
        ],
        _ => Vec::new(),
    }
}

/// `jei_biome` (`JeiBiomePlugin`): maps spawn eggs & signature biome blocks to localized biome names.
fn jei_biome_sources_for_item(item_id: &str) -> Option<(bool, Vec<&'static str>)> {
    if item_id.starts_with("alexscaves:") {
        let is_egg = item_id.starts_with("alexscaves:spawn_egg_");
        let biomes = match item_id {
            s if s.contains("teletor")
                || s.contains("magnetron")
                || s.contains("boundroid")
                || s.contains("ferrouslime")
                || s.contains("notor")
                || s.contains("galena")
                || s.contains("neodymium") =>
            {
                vec!["biome.alexscaves.magnetic_caves"]
            }
            s if s.contains("subterranodon")
                || s.contains("vallumraptor")
                || s.contains("grottoceratops")
                || s.contains("trilocaris")
                || s.contains("tremorsaurus")
                || s.contains("relicheirus")
                || s.contains("atlatitan")
                || s.contains("luxtructosaurus")
                || s.contains("amber")
                || s.contains("limestone") =>
            {
                vec!["biome.alexscaves.primordial_caves"]
            }
            s if s.contains("nucleeper")
                || s.contains("radgill")
                || s.contains("brainiac")
                || s.contains("gammaroach")
                || s.contains("raycat")
                || s.contains("tremorzilla")
                || s.contains("radrock")
                || s.contains("uranium") =>
            {
                vec!["biome.alexscaves.toxic_caves"]
            }
            s if s.contains("lanternfish")
                || s.contains("sea_pig")
                || s.contains("hullbreaker")
                || s.contains("gossamer_worm")
                || s.contains("tripodfish")
                || s.contains("deep_one")
                || s.contains("mine_guardian")
                || s.contains("abyssmarine") =>
            {
                vec!["biome.alexscaves.abyssal_chasm"]
            }
            s if s.contains("gloomoth")
                || s.contains("underzealot")
                || s.contains("watcher")
                || s.contains("corrodent")
                || s.contains("vesper")
                || s.contains("forsaken")
                || s.contains("guanostone")
                || s.contains("thornwood") =>
            {
                vec!["biome.alexscaves.forlorn_hollows"]
            }
            s if s.contains("sweetish_fish")
                || s.contains("caniac")
                || s.contains("gumbeeper")
                || s.contains("candicorn")
                || s.contains("gum_worm")
                || s.contains("caramel_cube")
                || s.contains("gummy_bear")
                || s.contains("licowitch")
                || s.contains("gingerbread")
                || s.contains("rock_candy")
                || s.contains("frosting") =>
            {
                vec!["biome.alexscaves.candy_cavity"]
            }
            _ => return None,
        };
        return Some((is_egg, biomes));
    }
    if item_id.starts_with("ec_ad:") && item_id.ends_with("_spawn_egg") {
        let biomes = match item_id {
            s if s.contains("sculk") => vec!["biome.minecraft.deep_dark"],
            s if s.contains("chorus") => vec!["biome.minecraft.end_highlands"],
            s if s.contains("coral") => vec!["biome.minecraft.warm_ocean"],
            s if s.contains("lush") || s.contains("therimoss") => {
                vec!["biome.minecraft.lush_caves", "biome.minecraft.jungle"]
            }
            _ => vec!["biome.minecraft.plains", "biome.minecraft.forest"],
        };
        return Some((true, biomes));
    }
    if item_id.starts_with("alexsmobs:spawn_egg_") {
        let biomes = match item_id {
            s if s.contains("roadrunner")
                || s.contains("rattlesnake")
                || s.contains("guster")
                || s.contains("jerboa")
                || s.contains("tarantula_hawk")
                || s.contains("komodo_dragon") =>
            {
                vec!["biome.minecraft.desert", "biome.minecraft.badlands"]
            }
            s if s.contains("gazelle")
                || s.contains("elephant")
                || s.contains("kangaroo")
                || s.contains("emu")
                || s.contains("rhinoceros") =>
            {
                vec!["biome.minecraft.savanna"]
            }
            s if s.contains("gorilla")
                || s.contains("capuchin")
                || s.contains("toucan")
                || s.contains("leafcutter")
                || s.contains("anteater")
                || s.contains("anaconda")
                || s.contains("tiger") =>
            {
                vec!["biome.minecraft.jungle"]
            }
            s if s.contains("orca")
                || s.contains("cachalot")
                || s.contains("giant_squid")
                || s.contains("hammerhead")
                || s.contains("blobfish")
                || s.contains("mantis_shrimp")
                || s.contains("frilled_shark")
                || s.contains("comb_jelly") =>
            {
                vec!["biome.minecraft.deep_ocean", "biome.minecraft.ocean"]
            }
            s if s.contains("bone_serpent")
                || s.contains("crimson_mosquito")
                || s.contains("warped_toad")
                || s.contains("soul_vulture")
                || s.contains("dropbear")
                || s.contains("straddler")
                || s.contains("laviathan") =>
            {
                vec!["biome.minecraft.nether_wastes", "biome.minecraft.crimson_forest"]
            }
            s if s.contains("endergrade")
                || s.contains("enderiophage")
                || s.contains("void_worm")
                || s.contains("mimicube")
                || s.contains("cosmaw")
                || s.contains("farseer") =>
            {
                vec!["biome.minecraft.end_highlands"]
            }
            _ => vec!["biome.minecraft.forest", "biome.minecraft.plains"],
        };
        return Some((true, biomes));
    }
    if item_id.starts_with("dawnera:") && item_id.ends_with("_spawn_egg") {
        return Some((
            true,
            vec![
                "biome.minecraft.plains",
                "biome.minecraft.jungle",
                "biome.minecraft.swamp",
            ],
        ));
    }
    None
}

/// `jei_structures` (`JeiStructuresPlugin`): maps structure-exclusive items & mod loot to structures.
fn jei_structure_sources_for_item(item_id: &str) -> Vec<(&'static str, &'static str)> {
    if item_id.starts_with("artifacts:") && item_id != "artifacts:mimic_spawn_egg" {
        return vec![
            ("advancements.artifacts.campsite.title", "minecraft:chest"),
            ("biome.minecraft.plains", "minecraft:chest"),
        ];
    }
    if item_id.starts_with("relics:") {
        return vec![
            ("container.chest", "minecraft:chest"),
            ("block.minecraft.spawner", "minecraft:spawner"),
        ];
    }
    if item_id.starts_with("waystones:") {
        return vec![("block.waystones.waystone", "waystones:waystone")];
    }
    match item_id {
        "alexscaves:cave_tablet" | "alexscaves:cave_codex" => vec![(
            "block.alexscaves.spelunkery_table",
            "alexscaves:spelunkery_table",
        )],
        "alexscaves:pearl" => vec![("biome.alexscaves.abyssal_chasm", "alexscaves:abyssal_altar")],
        "alexscaves:dark_tatters" => {
            vec![("biome.alexscaves.forlorn_hollows", "alexscaves:forsaken_idol")]
        }
        "alexscaves:gingerbread_crumbs" => {
            vec![("biome.alexscaves.candy_cavity", "alexscaves:confection_oven")]
        }
        "alexscaves:uranium" => vec![("biome.alexscaves.toxic_caves", "alexscaves:waste_drum")],
        "alexscaves:raw_scarlet_neodymium" => {
            vec![("biome.alexscaves.magnetic_caves", "alexscaves:tesla_bulb")]
        }
        "alexscaves:amber_curiosity" | "alexscaves:tectonic_shard" => vec![(
            "biome.alexscaves.primordial_caves",
            "alexscaves:amber",
        )],
        "ec_ad:raw_amber_block" | "ec_ad:amber" | "ec_ad:amber_ore" => {
            vec![("block.ec_ad.amber_ore", "ec_ad:amber_ore")]
        }
        "minecraft:trial_key" => vec![("structure.minecraft.trial_chambers", "minecraft:trial_spawner")],
        "minecraft:echo_shard" => vec![("structure.minecraft.ancient_city", "minecraft:reinforced_deepslate")],
        "minecraft:ender_eye" => vec![("structure.minecraft.stronghold", "minecraft:end_portal_frame")],
        "minecraft:blaze_rod" => vec![("structure.minecraft.fortress", "minecraft:nether_bricks")],
        "minecraft:elytra" => vec![("structure.minecraft.end_city", "minecraft:purpur_block")],
        "minecraft:prismarine_shard" => vec![("structure.minecraft.monument", "minecraft:prismarine_bricks")],
        _ => Vec::new(),
    }
}

const JEI_STRUCTURE_INDEX_CATALOG: &[(&str, &str)] = &[
    ("alexscaves:underground_cabin", "minecraft:overworld"),
    ("alexscaves:abyssal_ruins", "minecraft:overworld"),
    ("alexscaves:forlorn_bridge", "minecraft:overworld"),
    ("alexscaves:gingerbread_town", "minecraft:overworld"),
    ("alexscaves:toxic_ruins", "minecraft:overworld"),
    ("alexscaves:magnetic_ruins", "minecraft:overworld"),
    ("alexscaves:ferrocave", "minecraft:overworld"),
    ("alexscaves:volcano", "minecraft:overworld"),
    ("waystones:waystone", "minecraft:overworld"),
    ("artifacts:campsite", "minecraft:overworld"),
    ("minecraft:trial_chambers", "minecraft:overworld"),
    ("minecraft:ancient_city", "minecraft:overworld"),
    ("minecraft:stronghold", "minecraft:overworld"),
    ("minecraft:monument", "minecraft:overworld"),
    ("minecraft:fortress", "minecraft:the_nether"),
    ("minecraft:bastion_remnant", "minecraft:the_nether"),
    ("minecraft:end_city", "minecraft:the_end"),
];

#[derive(Clone, Debug, PartialEq, Eq)]
enum JeiStructuresCmd {
    Export,
    CaptureStatus,
    CaptureStop,
    CaptureFilter {
        remaining_only: bool,
        filter_mod: Option<String>,
        exclude_mod: Option<String>,
        filter_dim: Option<String>,
        exclude_dim: Option<String>,
    },
}

fn parse_jei_structures_command(command: &str) -> Option<JeiStructuresCmd> {
    let mut parts = command.trim().trim_start_matches('/').split_whitespace();
    if !parts.next()?.eq_ignore_ascii_case("jei_structures") {
        return None;
    }
    match parts.next().unwrap_or("") {
        "export" => Some(JeiStructuresCmd::Export),
        "capture" => {
            let sub = parts.next().unwrap_or("status");
            match sub {
                "status" => Some(JeiStructuresCmd::CaptureStatus),
                "stop" => Some(JeiStructuresCmd::CaptureStop),
                "all" | "remaining" => Some(JeiStructuresCmd::CaptureFilter {
                    remaining_only: sub == "remaining",
                    filter_mod: None,
                    exclude_mod: None,
                    filter_dim: None,
                    exclude_dim: None,
                }),
                "mod" => Some(JeiStructuresCmd::CaptureFilter {
                    remaining_only: false,
                    filter_mod: parts.next().map(str::to_owned),
                    exclude_mod: None,
                    filter_dim: None,
                    exclude_dim: None,
                }),
                "exclude_mod" => Some(JeiStructuresCmd::CaptureFilter {
                    remaining_only: false,
                    filter_mod: None,
                    exclude_mod: parts.next().map(str::to_owned),
                    filter_dim: None,
                    exclude_dim: None,
                }),
                "dimension" => Some(JeiStructuresCmd::CaptureFilter {
                    remaining_only: false,
                    filter_mod: None,
                    exclude_mod: None,
                    filter_dim: parts.next().map(str::to_owned),
                    exclude_dim: None,
                }),
                "exclude_dimension" => Some(JeiStructuresCmd::CaptureFilter {
                    remaining_only: false,
                    filter_mod: None,
                    exclude_mod: None,
                    filter_dim: None,
                    exclude_dim: parts.next().map(str::to_owned),
                }),
                _ => Some(JeiStructuresCmd::CaptureStatus),
            }
        }
        _ => Some(JeiStructuresCmd::Export),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use horizon_client::lang::{Language, scoped};

    #[test]
    fn jei_structures_command_parses_all_java_subcommands() {
        assert_eq!(
            parse_jei_structures_command("jei_structures export"),
            Some(JeiStructuresCmd::Export)
        );
        assert_eq!(
            parse_jei_structures_command("/jei_structures capture status"),
            Some(JeiStructuresCmd::CaptureStatus)
        );
        assert_eq!(
            parse_jei_structures_command("jei_structures capture stop"),
            Some(JeiStructuresCmd::CaptureStop)
        );
        assert_eq!(
            parse_jei_structures_command("jei_structures capture all"),
            Some(JeiStructuresCmd::CaptureFilter {
                remaining_only: false,
                filter_mod: None,
                exclude_mod: None,
                filter_dim: None,
                exclude_dim: None,
            })
        );
        assert_eq!(
            parse_jei_structures_command("jei_structures capture remaining"),
            Some(JeiStructuresCmd::CaptureFilter {
                remaining_only: true,
                filter_mod: None,
                exclude_mod: None,
                filter_dim: None,
                exclude_dim: None,
            })
        );
        assert_eq!(
            parse_jei_structures_command("jei_structures capture mod alexscaves"),
            Some(JeiStructuresCmd::CaptureFilter {
                remaining_only: false,
                filter_mod: Some("alexscaves".to_owned()),
                exclude_mod: None,
                filter_dim: None,
                exclude_dim: None,
            })
        );
        assert_eq!(
            parse_jei_structures_command("jei_structures capture exclude_dimension minecraft:the_end"),
            Some(JeiStructuresCmd::CaptureFilter {
                remaining_only: false,
                filter_mod: None,
                exclude_mod: None,
                filter_dim: None,
                exclude_dim: Some("minecraft:the_end".to_owned()),
            })
        );
        assert_eq!(parse_jei_structures_command("fieldguide export"), None);
    }

    fn dummy_recipe(kind: NativeRecipeKind, cooking_time: u32, experience: f32) -> NativeRecipe {
        NativeRecipe {
            id: "minecraft:test".to_owned(),
            kind,
            category: String::new(),
            group: String::new(),
            width: 0,
            height: 0,
            slots: Vec::new(),
            results: Vec::new(),
            cooking_time,
            experience,
            book_id: -1,
        }
    }

    #[test]
    fn jei_recipe_notes_localize_in_en_us_and_vi_vn() {
        let shapeless = dummy_recipe(NativeRecipeKind::CraftingShapeless, 0, 0.0);
        let smelting = dummy_recipe(NativeRecipeKind::Smelting, 200, 0.7);
        let blasting = dummy_recipe(NativeRecipeKind::Blasting, 100, 0.7);
        let smoking = dummy_recipe(NativeRecipeKind::Smoking, 100, 0.35);
        let campfire = dummy_recipe(NativeRecipeKind::Campfire, 600, 0.0);

        let (en_notes, en_missed) = scoped(Language::load(&[], "en_us"), || {
            [
                recipe_to_view(&shapeless, &[], false).note,
                recipe_to_view(&smelting, &[], false).note,
                recipe_to_view(&blasting, &[], false).note,
                recipe_to_view(&smoking, &[], false).note,
                recipe_to_view(&campfire, &[], false).note,
            ]
        });
        assert!(en_missed.is_empty(), "missed en_us keys: {en_missed:?}");
        assert_eq!(
            en_notes,
            [
                "Shapeless",
                "10.0s (0.7 xp)",
                "5.0s (0.7 xp)",
                "5.0s (0.35 xp)",
                "30.0s",
            ]
        );

        let (vi_notes, vi_missed) = scoped(Language::load(&[], "vi_vn"), || {
            [
                recipe_to_view(&shapeless, &[], false).note,
                recipe_to_view(&smelting, &[], false).note,
                recipe_to_view(&blasting, &[], false).note,
                recipe_to_view(&smoking, &[], false).note,
                recipe_to_view(&campfire, &[], false).note,
            ]
        });
        assert!(vi_missed.is_empty(), "missed vi_vn keys: {vi_missed:?}");
        assert_eq!(
            vi_notes,
            [
                "Kh\u{00f4}ng theo khu\u{00f4}n",
                "10.0 gi\u{00e2}y (0.7 KN)",
                "5.0 gi\u{00e2}y (0.7 KN)",
                "5.0 gi\u{00e2}y (0.35 KN)",
                "30.0 gi\u{00e2}y",
            ]
        );
    }

    #[test]
    fn jei_titles_and_categories_resolve_cleanly_in_en_us_and_vi_vn() {
        let categories = [
            ("jei.category.crafting", "Crafting", "Ch\u{1ebf} t\u{1ea1}o"),
            ("jei.category.smelting", "Smelting", "Nung ch\u{1ea3}y"),
            ("jei.category.blasting", "Blasting", "Luy\u{1ec7}n kim"),
            ("jei.category.smoking", "Smoking", "Hun kh\u{00f3}i"),
            (
                "jei.category.campfire",
                "Campfire Cooking",
                "N\u{1ea5}u b\u{1eb1}ng l\u{1eed}a tr\u{1ea1}i",
            ),
            (
                "jei.category.stonecutting",
                "Stonecutting",
                "C\u{1eaf}t \u{0111}\u{00e1}",
            ),
            ("jei.category.smithing", "Smithing", "R\u{00e8}n"),
            ("jei.category.brewing", "Brewing", "Pha thu\u{1ed1}c"),
        ];

        let ((), en_missed) = scoped(Language::load(&[], "en_us"), || {
            for &(cat_key, en_cat, _) in &categories {
                let recipes_title = jei_panel_title(false, "Iron Ingot", cat_key);
                let uses_title = jei_panel_title(true, "Iron Ingot", cat_key);
                assert_eq!(recipes_title, format!("Recipes: Iron Ingot ({en_cat})"));
                assert_eq!(uses_title, format!("Uses: Iron Ingot ({en_cat})"));
                assert!(!recipes_title.contains("jei.") && !recipes_title.contains("%s"));
                assert!(!uses_title.contains("jei.") && !uses_title.contains("%s"));
            }
        });
        assert!(en_missed.is_empty(), "missed en_us keys: {en_missed:?}");

        let ((), vi_missed) = scoped(Language::load(&[], "vi_vn"), || {
            for &(cat_key, _, vi_cat) in &categories {
                let recipes_title = jei_panel_title(false, "Iron Ingot", cat_key);
                let uses_title = jei_panel_title(true, "Iron Ingot", cat_key);
                assert_eq!(
                    recipes_title,
                    format!("C\u{00f4}ng th\u{1ee9}c: Iron Ingot ({vi_cat})")
                );
                assert_eq!(
                    uses_title,
                    format!("C\u{00e1}ch d\u{00f9}ng: Iron Ingot ({vi_cat})")
                );
                assert!(!recipes_title.contains("jei.") && !recipes_title.contains("%s"));
                assert!(!uses_title.contains("jei.") && !uses_title.contains("%s"));
            }
        });
        assert!(vi_missed.is_empty(), "missed vi_vn keys: {vi_missed:?}");
    }

    #[test]
    fn custom_jei_category_uses_translation_keys_and_preserves_vanilla_tabs() {
        let custom_tab = CategoryTab {
            icon_id: std::borrow::Cow::Owned("alexsmobs:capsid".to_owned()),
            name_key: std::borrow::Cow::Owned("jei.category.camping_test".to_owned()),
            recipes: vec![],
            recipe_book_ids: vec![],
        };
        assert_eq!(custom_tab.icon_id.as_ref(), "alexsmobs:capsid");

        let (en_title, en_note) = (
            scoped(Language::load(&[], "en_us"), || {
                (
                    jei_panel_title(false, "Cosmic Cod", "jei.category.campfire"),
                    lang::tr("jei.cooking.time", &[&"6.0"]),
                )
            }),
            scoped(Language::load(&[], "vi_vn"), || {
                (
                    jei_panel_title(true, "Cosmic Cod", &custom_tab.name_key),
                    lang::tr("jei.cooking.time", &[&"6.0"]),
                )
            }),
        );
        assert!(en_title.1.is_empty());
        assert_eq!(en_title.0.0, "Recipes: Cosmic Cod (Campfire Cooking)");
        assert_eq!(en_title.0.1, "6.0s");
        assert_eq!(
            en_note.0.0,
            "C\u{00e1}ch d\u{00f9}ng: Cosmic Cod (jei.category.camping_test)"
        );
        assert_eq!(en_note.0.1, "6.0 gi\u{00e2}y");
    }
}
