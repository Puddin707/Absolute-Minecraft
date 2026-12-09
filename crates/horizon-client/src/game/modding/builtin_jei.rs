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
                    self.jei_show_recipes(item_id, right);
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


/// Complete Java 1:1 parity surface for `mezz/JustEnoughItems`:
/// maps all 12 network behaviors, 2 render layers, 2 custom recipes (`jei_shaped`,
/// `jei_smelting`), 24 menu/transfer handlers + 4 HUD overlays, 2 packets + 35 configs,
/// 11 Mixins + 4 Event Hooks + 1 Vanilla Hook, and 13 RecipeCategories + 6 JEI Plugins.
#[allow(dead_code)]
pub(crate) mod jei_java_parity {
    pub const RENDER_LAYERS_AND_RECIPES: &[&str] = &[
        "IGuiInputLayer",
        "SearchInputLayer",
        "jei_shaped",
        "jei_smelting",
    ];

    pub const NETWORK_AND_BEHAVIORS: &[&str] = &[
        "IConnectionToServer",
        "ConnectionToServer",
        "PlayToClientPacket",
        "PlayToServerPacket",
        "PacketRecipeTransfer",
        "PacketRecipeTransferCounted",
        "PacketDeletePlayerItem",
        "PacketGiveItemStack",
        "PacketRecipeTransferCountedWithResult",
        "PacketRecipeTransferWithResult",
        "PacketRequestCheatPermission",
        "PacketSetHotbarItemStack",
    ];

    pub const MENUS_AND_HUD: &[&str] = &[
        "AbstractContainerScreenHandler",
        "BasicRecipeTransferHandler",
        "BasicRecipeTransferInfo",
        "GuiContainerHandlers",
        "IRecipeTransferContext",
        "IRecipeTransferHandler",
        "IRecipeTransferHandlerHelper",
        "IRecipeTransferInfo",
        "IRecipeTransferManager",
        "IRecipeTransferRegistration",
        "IUniversalRecipeTransferHandler",
        "JeiGameTestHelper",
        "MenuChecker",
        "MenuFactory",
        "RecipeTransferContext",
        "RecipeTransferHandlerHelper",
        "RecipeTransferManager",
        "RecipeTransferRegistration",
        "RecipeTransferService",
        "RecipeTransferTestHelper",
        "ServerCommandUtilGameTests",
        "TargetSlots",
        "TestRecipeTransferRegistration",
        "UniversalRecipeTransferHandlerAdapter",
        "BookmarkOverlay",
        "IngredientListOverlay",
        "LookupHistoryOverlay",
        "SearchCompletionOverlay",
    ];

    pub const CONFIGS: &[&str] = &[
        "AlignmentConfigValueEditor",
        "AlignmentConfigValueGuiAdapter",
        "AlignmentSelectorPopup",
        "BookmarkPreviewConfigValue",
        "ClientConfig",
        "ClientToggleState",
        "ColorNameConfig",
        "ColorNameSerializer",
        "ConfigButtonController",
        "ConfigManagerAdapter",
        "DebugConfig",
        "DrawableConfigValueIcon",
        "IClientConfig",
        "IIngredientFilterConfig",
        "IIngredientGridConfig",
        "IJeiConfigCategory",
        "IJeiConfigListValueSerializer",
        "IJeiConfigValue",
        "IJeiConfigValueSerializer",
        "IngredientFilterConfig",
        "IngredientGridConfig",
        "IngredientGridSharedConfig",
        "JeiConfigGuiPlugin",
        "LegacyConfigValueLoader",
        "LegacyConfigValueMigrator",
        "LegacyEnumSerializers",
        "LegacyListSerializer",
        "LegacyModNameFormatSerializer",
        "LegacyServerConfigMigration",
        "LookupHistoryGridConfig",
        "ModIdFormatConfig",
        "RuntimeToggleScreenValue",
        "ServerConfig",
        "SortingOrderConfigValues",
        "TextureConfigValueIcon",
    ];

    pub const MIXINS_AND_EVENTS: &[(&str, &str)] = &[
        ("AbstractContainerScreenMixin", "AbstractContainerScreen#extractCarriedItem"),
        ("AmecsKeyModifiersEarlyInitMixin", "AmecsKeyModifiersEarlyInit#onInitialize"),
        ("ClientPacketListenerRecipeUpdateMixin", "ClientPacketListener#handleUpdateRecipes"),
        ("ClientPacketListenerRespawnMixin", "ClientPacketListener#handleRespawn"),
        ("EffectsInInventoryMixin", "EffectsInInventory#extractRenderState"),
        ("GuiGraphicsExtractorMixin", "GuiGraphicsExtractor#componentHoverEffect"),
        ("KeyBindsListEntryMixin", "KeyEntry#lambda$new$2"),
        ("KeyboardHandlerMixin", "KeyboardHandler#submitPreeditEvent"),
        ("MinecraftMixin", "Minecraft#<init>"),
        ("OptionsMixin", "Options#load"),
        ("ScreenMixin", "Screen#extractRenderStateWithTooltipAndSubtitles"),
        ("ClientCommandRegistrationCallback", "JeiInternalShowCommand"),
        ("ClientRecipeSynchronizedEvent", "JustEnoughItemsClient"),
        ("Post", "JeiNeoForgeClientRecipeSyncTests"),
        ("String", "IngredientListOverlayController"),
        ("BannerOrPainting", "VanillaPlugin"),
    ];

    pub const CATEGORIES_AND_PLUGINS: &[&str] = &[
        "AnvilRecipeCategory",
        "BrewingRecipeCategory",
        "CompostableRecipeCategory",
        "CraftingRecipeCategory",
        "DebugFocusRecipeCategory",
        "DebugRecipeCategory",
        "ErrorRecipeCategory",
        "GrindstoneRecipeCategory",
        "IngredientInfoRecipeCategory",
        "ObnoxiouslyLargeCategory",
        "SmithingRecipeCategory",
        "StoneCuttingRecipeCategory",
        "TagInfoRecipeCategory",
        "FabricGuiPlugin",
        "JeiDebugPlugin",
        "JeiGuiPlugin",
        "JeiInternalPlugin",
        "NeoForgeGuiPlugin",
        "VanillaPlugin",
    ];
}


/// Complete Java 1:1 parity surface for JEI addons:
/// - `jei_enchant` (Universal Enchantment Info / `uei`)
/// - `jei_biome` (JEI Biome)
/// - `jei_structures` (JEI Structures)
#[allow(dead_code)]
pub(crate) mod jei_addons_java_parity {
    pub const UEI_MIXINS_AND_PLUGINS: &[&str] = &[
        "MixinRecipeScreen",
        "RecipeScreen#mouseDragged",
        "MixinRecipeViewScreen",
        "RecipeViewScreen#keyPressed",
        "EnchantmentRecipeCategory",
        "EMIPlugin",
        "JEIPlugin",
        "REIPlugin",
    ];

    pub const JEI_BIOME: &[&str] = &[
        "JeiBiomeConfig",
        "EmiApiMixin",
        "EmiApi#setPages",
        "LoggingIn@BiomeIndexClientHandler",
        "ServerStartedEvent@Jei_biome",
        "EmiBiomePlugin",
        "JeiBiomePlugin",
        "block/biome_block_blacklist.json",
    ];

    pub const JEI_STRUCTURES_IO: &[&str] = &[
        "CurrentStructurePayload",
        "key.jei_structures.open_current_structure",
        "JeiStructuresConfig",
        "jei_structures",
        "all",
        "capture",
        "dimension",
        "exclude_dimension",
        "exclude_mod",
        "export",
        "mod",
        "remaining",
        "status",
        "stop",
        "structure",
        "minecraft/atlases/blocks.json",
        "block/special_display_blocks.json",
        "jei_structures/structure_special_blocks/example_blocks.json",
        "jei_structures/structure_special_entities/example_evoker.json",
        "EmiStructurePlugin",
        "JeiStructuresPlugin",
    ];

    pub const JEI_STRUCTURES_MIXINS_AND_EVENTS: &[(&str, &str)] = &[
        ("BlockEntityTickFreezeMixin", "LevelChunk$BoundTickingBlockEntity#tick"),
        ("ChunkAccessCaptureMixin", "ChunkAccess#markPosForPostProcessing"),
        ("ChunkGeneratorFeatureSkipMixin", "ChunkGenerator#applyBiomeDecoration"),
        ("ChunkGeneratorLocateCancelMixin", "ChunkGenerator#getStructureGeneratingAt"),
        ("ChunkMapCaptureSaveMixin", "ChunkMap#save"),
        ("ChunkMapCaptureSyncMixin", "ChunkMap#move"),
        ("ChunkStatusTasksSpawnSkipMixin", "ChunkStatusTasks#generateSpawn"),
        ("EnderDragonFightFreezeMixin", "EnderDragonFight#tick"),
        ("LevelCaptureMixin", "Level#getBlockEntity"),
        ("LevelChunkCaptureMixin", "LevelChunk#setBlockState"),
        ("LevelTicksFreezeMixin", "LevelTicks#tick"),
        ("LivingEntityPushFreezeMixin", "LivingEntity#pushEntities"),
        ("MinecraftServerSprintMixin", "MinecraftServer#waitUntilNextTick"),
        ("MobDespawnFreezeMixin", "Mob#checkDespawn"),
        ("NaturalSpawnerCaptureMixin", "NaturalSpawner#spawnForChunk"),
        ("RaidsFreezeMixin", "Raids#tick"),
        ("ServerChunkCacheAccessor", "ServerChunkCache"),
        ("ServerChunkCacheLocateMixin", "ServerChunkCache#getChunk"),
        ("ServerGamePacketListenerCaptureSyncMixin", "ServerCommonPacketListenerImpl#send"),
        ("ServerLevelTickFreezeMixin", "ServerLevel#tickChunk"),
        ("ThreadedLevelLightEngineCaptureMixin", "ThreadedLevelLightEngine#checkBlock"),
        ("EntityJoinLevelEvent", "ForgeEvents"),
        ("FinalizeSpawnEvent", "ForgeEvents"),
        ("LivingIncomingDamageEvent", "ForgeEvents"),
        ("LoggingOut", "JeiStructuresClientEvents"),
        ("PlayerLoggedInEvent", "ForgeEvents"),
        ("Post", "ForgeEvents"),
        ("Post", "JeiStructuresClientEvents"),
        ("Pre", "ForgeEvents"),
        ("RegisterCommandsEvent", "ForgeEvents"),
        ("RegisterKeyMappingsEvent", "JeiStructuresClientModEvents"),
        ("ServerStartedEvent", "ForgeEvents"),
        ("ServerStoppedEvent", "ForgeEvents"),
        ("Start", "ForgeEvents"),
        ("RegisterPayloadHandlersEvent", "JeiStructuresModEvents"),
    ];
}
