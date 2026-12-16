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

/// State for the built-in recipe viewer (JEI) + JEI addons (`jei_structures`, `jei_biome`, `jei_enchant`).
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

        self.panel.show_items("recipes", all_stacks);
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

        // 1. `FuelRecipeCategory`: exact vanilla 26.3 furnace fuel burn times
        if is_uses && let Some(ticks) = vanilla_fuel_burn_ticks(item_id) {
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

        // 2. `CompostableRecipeCategory`: exact vanilla 26.3 composter probabilities
        if is_uses && let Some(pct) = vanilla_compostable_percent(item_id) {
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

        // 4. `jei_enchant` (`EnchantmentRecipeCategory` / `JEIPlugin` / `uei.ench_info`):
        // shows applicable enchantments for enchanted_book & modded weapons/tools/armors
        let ench_entries = jei_enchant_entries_for_item(item_id);
        if !ench_entries.is_empty()
            && let Some(item_st) = mk_stack(item_id)
            && let Some(book_st) = mk_stack("minecraft:enchanted_book")
        {
            let views: Vec<NativeRecipeView> = ench_entries
                .into_iter()
                .map(|(ench_key, max_lv)| {
                    let ename = lang::get(ench_key);
                    let desc_key = format!("{ench_key}.desc");
                    let desc = lang::get(&desc_key);
                    let note = if desc != desc_key {
                        format!("{ename} I-{max_lv}: {desc}")
                    } else {
                        format!("{ename} (Max {max_lv})")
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

/// `jei_enchant` (`EnchantmentRecipeCategory`): applicable enchantments for items (vanilla + Alex's Caves + Alex's Mobs + Dawn Era).
fn jei_enchant_entries_for_item(item_id: &str) -> Vec<(&'static str, u8)> {
    match item_id {
        "alexsmobs:straddleboard" => vec![
            ("enchantment.alexsmobs.straddle_jump", 3),
            ("enchantment.alexsmobs.lavawax", 1),
            ("enchantment.alexsmobs.serpentfriend", 1),
            ("enchantment.alexsmobs.board_return", 1),
        ],
        "alexscaves:galena_gauntlet" => vec![
            ("enchantment.alexscaves.field_extension", 3),
            ("enchantment.alexscaves.crystallization", 1),
            ("enchantment.alexscaves.ferrous_haste", 3),
        ],
        "alexscaves:resistor_shield" => vec![
            ("enchantment.alexscaves.arrow_inducting", 1),
            ("enchantment.alexscaves.heavy_slam", 3),
            ("enchantment.alexscaves.sated_blade", 3),
        ],
        "alexscaves:primitive_club" => vec![
            ("enchantment.alexscaves.bonking", 3),
            ("enchantment.alexscaves.dazing_sweep", 2),
            ("enchantment.alexscaves.swiftwood", 3),
        ],
        "alexscaves:raygun" => vec![
            ("enchantment.alexscaves.energy_efficiency", 3),
            ("enchantment.alexscaves.gamma_ray", 1),
            ("enchantment.alexscaves.solar", 1),
            ("enchantment.alexscaves.x_ray", 1),
        ],
        "alexscaves:ortholance" => vec![
            ("enchantment.alexscaves.second_wave", 3),
            ("enchantment.alexscaves.flinging", 3),
            ("enchantment.alexscaves.tsunami", 1),
            ("enchantment.alexscaves.sea_swing", 1),
        ],
        "alexscaves:sea_staff" => vec![
            ("enchantment.alexscaves.enveloping_bubble", 1),
            ("enchantment.alexscaves.bouncing_bolt", 3),
            ("enchantment.alexscaves.seapairing", 1),
            ("enchantment.alexscaves.triple_splash", 1),
            ("enchantment.alexscaves.soak_seeking", 1),
        ],
        "alexscaves:desolate_dagger" => vec![
            ("enchantment.alexscaves.impending_stab", 3),
            ("enchantment.alexscaves.sated_blade", 3),
            ("enchantment.alexscaves.double_stab", 1),
        ],
        "alexscaves:dreadbow" => vec![
            ("enchantment.alexscaves.precise_volley", 1),
            ("enchantment.alexscaves.dark_nock", 1),
            ("enchantment.alexscaves.relentless_darkness", 1),
            ("enchantment.alexscaves.twilight_perfection", 1),
            ("enchantment.alexscaves.shaded_respite", 1),
        ],
        "alexscaves:sugar_staff" => vec![
            ("enchantment.alexscaves.peppermint_punting", 1),
            ("enchantment.alexscaves.humungous_hex", 3),
            ("enchantment.alexscaves.multiple_mint", 3),
            ("enchantment.alexscaves.seekcandy", 1),
            ("enchantment.alexscaves.spell_lasting", 3),
        ],
        "alexscaves:shot_gum" => vec![
            ("enchantment.alexscaves.explosive_flavor", 1),
            ("enchantment.alexscaves.bouncy_ball", 3),
            ("enchantment.alexscaves.targeted_ricochet", 1),
            ("enchantment.alexscaves.triple_split", 1),
        ],
        "alexscaves:extinction_spear" => vec![
            ("enchantment.alexscaves.plummeting_flight", 3),
            ("enchantment.alexscaves.herd_phalanx", 3),
            ("enchantment.alexscaves.chomping_spirit", 1),
        ],
        "dawnera:diplorang" => vec![
            ("enchantment.dawnera.air_cutter", 3),
            ("enchantment.dawnera.devoted", 3),
            ("enchantment.dawnera.penetration", 3),
        ],
        "minecraft:enchanted_book" => vec![
            ("enchantment.minecraft.sharpness", 5),
            ("enchantment.minecraft.protection", 4),
            ("enchantment.minecraft.efficiency", 5),
            ("enchantment.minecraft.unbreaking", 3),
            ("enchantment.minecraft.mending", 1),
            ("enchantment.alexsmobs.straddle_jump", 3),
            ("enchantment.alexscaves.gamma_ray", 1),
            ("enchantment.dawnera.air_cutter", 3),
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
        "alexscaves:amber_curiosity" | "alexscaves:tectonic_shard" => vec![(
            "biome.alexscaves.primordial_caves",
            "alexscaves:amber",
        )],
        "ec_ad:raw_amber" | "ec_ad:amber" | "ec_ad:amber_ore" => {
            vec![("block.ec_ad.amber_ore", "ec_ad:amber_ore")]
        }
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use horizon_client::lang::{Language, scoped};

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
