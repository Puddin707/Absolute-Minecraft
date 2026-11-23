//! Absolute Minecraft Native Recipe Viewer (JEI / Just Enough Items)
//! Built-in official in-engine recipe search, browsing, and crafting helper.

use crate::game::{
    Game,
    native_hooks::{
        NativeItem, NativeRecipe, NativeRecipeKind, NativeRecipeLayout,
        NativeRecipeResult, NativeRecipeStack, NativeRecipeView,
        PanelEvent as BrowserEvent,
    },
    native_panel_recipes::RecipePage,
};
use mod_api::{FluidStack, Stack as BrowserStack};

/// State for the built-in recipe viewer (JEI)
#[derive(Default)]
pub(crate) struct BuiltinJeiState {
    /// Cached list of all registered items in the game
    pub(crate) items: Vec<CachedItem>,
    /// Currently active recipe query (when viewing recipes)
    pub(crate) query: Option<ActiveQuery>,
    /// History stack for back-navigation
    pub(crate) history: Vec<ActiveQuery>,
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
    pub(crate) icon_id: &'static str,
    pub(crate) name: &'static str,
    pub(crate) recipes: Vec<NativeRecipeView>,
    pub(crate) recipe_book_ids: Vec<i32>,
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
                (3, (n + 2) / 3)
            };
            (
                NativeRecipeLayout::Grid,
                w as u32,
                h as u32,
                if r.group.is_empty() {
                    "Shapeless".into()
                } else {
                    r.group.clone()
                },
                can_action.then_some(true),
            )
        }
        NativeRecipeKind::Smelting => (
            NativeRecipeLayout::Cooking,
            1,
            1,
            format!("{:.1}s ({} xp)", r.cooking_time as f32 / 20.0, r.experience),
            None,
        ),
        NativeRecipeKind::Blasting => (
            NativeRecipeLayout::Cooking,
            1,
            1,
            format!("{:.1}s ({} xp)", r.cooking_time as f32 / 20.0, r.experience),
            None,
        ),
        NativeRecipeKind::Smoking => (
            NativeRecipeLayout::Cooking,
            1,
            1,
            format!("{:.1}s ({} xp)", r.cooking_time as f32 / 20.0, r.experience),
            None,
        ),
        NativeRecipeKind::Campfire => (
            NativeRecipeLayout::Cooking,
            1,
            1,
            format!("{:.1}s", r.cooking_time as f32 / 20.0),
            None,
        ),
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
                    it.tags.iter().any(|t| t.to_lowercase().contains(tag_prefix))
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
            name: &'static str,
            matcher: fn(&NativeRecipeKind) -> bool,
        }

        let categories = [
            CatDef {
                icon: "minecraft:crafting_table",
                name: "Crafting",
                matcher: |k| {
                    matches!(
                        k,
                        NativeRecipeKind::CraftingShaped | NativeRecipeKind::CraftingShapeless
                    )
                },
            },
            CatDef {
                icon: "minecraft:furnace",
                name: "Smelting",
                matcher: |k| matches!(k, NativeRecipeKind::Smelting),
            },
            CatDef {
                icon: "minecraft:blast_furnace",
                name: "Blasting",
                matcher: |k| matches!(k, NativeRecipeKind::Blasting),
            },
            CatDef {
                icon: "minecraft:smoker",
                name: "Smoking",
                matcher: |k| matches!(k, NativeRecipeKind::Smoking),
            },
            CatDef {
                icon: "minecraft:campfire",
                name: "Campfire Cooking",
                matcher: |k| matches!(k, NativeRecipeKind::Campfire),
            },
            CatDef {
                icon: "minecraft:stonecutter",
                name: "Stonecutting",
                matcher: |k| matches!(k, NativeRecipeKind::Stonecutting),
            },
            CatDef {
                icon: "minecraft:smithing_table",
                name: "Smithing",
                matcher: |k| matches!(k, NativeRecipeKind::Smithing),
            },
            CatDef {
                icon: "minecraft:brewing_stand",
                name: "Brewing",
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
                    icon_id: cat.icon,
                    name: cat.name,
                    recipes: cat_recipes,
                    recipe_book_ids: cat_book_ids,
                });
            }
        }

        if tabs.is_empty() {
            self.audio.play("minecraft:ui.button.click", None, 0.15, 0.8);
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
                let key = mod_api::__private::item_key(t.icon_id)?;
                Some(BrowserStack {
                    item: key,
                    count: 1,
                    components: String::new(),
                })
            })
            .collect();

        let item_name = self.pack.names.display_item(&query.item_id);
        let title = format!(
            "{}: {} ({})",
            if query.is_uses { "Uses" } else { "Recipes" },
            item_name,
            tab_data.name
        );

        let page = RecipePage::new(
            &title,
            tab_stacks,
            active_tab as u32,
            tab_data.recipes.clone(),
        );

        self.panel.show_recipes("recipes", page);
    }

    pub(crate) fn jei_select_tab(&mut self, tab_idx: usize) {
        if let Some(query) = self.panel.jei.query.as_mut() {
            if tab_idx < query.tabs.len() {
                query.active_tab = tab_idx;
                self.jei_apply_active_tab();
            }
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
                if let Some(stack) = item_opt {
                    if let Some(item_id) = mod_api::__private::item_key_id(stack.item) {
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
                if let Some(query) = &self.panel.jei.query {
                    let active_tab = query.active_tab.min(query.tabs.len().saturating_sub(1));
                    if let Some(&book_id) =
                        query.tabs[active_tab].recipe_book_ids.get(index as usize)
                    {
                        if book_id >= 0 {
                            let shift = self.has_shift_down();
                            let _ = self.recipe_place(book_id, shift);
                        }
                    }
                }
            }
            BrowserEvent::Page(_) => {}
            _ => {}
        }
    }
}
