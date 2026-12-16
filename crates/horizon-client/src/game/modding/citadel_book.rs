//! Native 1:1 port of Citadel's `GuiBasicBook`, `BookPage`, `BookPageButton`, and `EntityLinkButton`
//! (`AlexModGuy/Citadel`), rendering real `book/*.json` pages, localized `.txt` prose (`vi_vn` / `en_us`),
//! authentic Citadel book textures (`book_binding.png`, `book_pages.png`, `widgets.png`),
//! live crafting recipes, and real 3D Citadel mob previews directly inside Horizon's HUD renderer.

use crate::game::Game;
use glam::{Mat4, Vec3};
use horizon_client::crafting::Recipe;
use horizon_client::hud::{HudBatch, Rect, rgba};
use horizon_client::items::ItemStack;
use horizon_client::mesher::Vertex;
use horizon_client::mobs::Mob;
use horizon_core::geometry::Vec3 as Position;
use serde::Deserialize;
use std::collections::HashMap;
use std::path::PathBuf;

const X_SIZE: f32 = 390.0;
const Y_SIZE: f32 = 320.0;
const WIDGETS_TEX_W: f32 = 256.0;
const WIDGETS_TEX_H: f32 = 256.0;

#[derive(Clone, Debug, Default, Deserialize)]
pub(crate) struct BookPage {
    #[serde(default)]
    pub parent: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub linked_page_buttons: Vec<LinkData>,
    #[serde(default)]
    pub entity_buttons: Vec<EntityLinkData>,
    #[serde(default)]
    pub item_renders: Vec<ItemRenderData>,
    #[serde(default)]
    pub recipes: Vec<RecipeData>,
    #[serde(default)]
    pub entity_renders: Vec<EntityRenderData>,
    #[serde(default)]
    pub images: Vec<ImageData>,
    #[serde(default)]
    pub widgets: Vec<serde_json::Value>,
}

#[allow(dead_code)]
#[derive(Clone, Debug, Default, Deserialize)]
pub(crate) struct LinkData {
    #[serde(default)]
    pub linked_page: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub x: f32,
    #[serde(default)]
    pub y: f32,
    #[serde(default)]
    pub page: usize,
    #[serde(default)]
    pub item: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub(crate) struct EntityLinkData {
    #[serde(default)]
    pub entity: String,
    #[serde(default)]
    pub x: f32,
    #[serde(default)]
    pub y: f32,
    #[serde(default = "one_f32")]
    pub scale: f32,
    #[serde(default = "one_f32")]
    pub entity_scale: f32,
    #[serde(default)]
    pub offset_x: f32,
    #[serde(default)]
    pub offset_y: f32,
    #[serde(default)]
    pub page: usize,
    #[serde(default)]
    pub linked_page: String,
    #[serde(default)]
    pub hover_text: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub(crate) struct ItemRenderData {
    #[serde(default)]
    pub item: String,
    #[serde(default)]
    pub x: f32,
    #[serde(default)]
    pub y: f32,
    #[serde(default = "one_f32")]
    pub scale: f32,
    #[serde(default)]
    pub page: usize,
}

#[allow(dead_code)]
#[derive(Clone, Debug, Default, Deserialize)]
pub(crate) struct RecipeData {
    #[serde(default)]
    pub recipe: String,
    #[serde(default)]
    pub shapeless: bool,
    #[serde(default)]
    pub x: f32,
    #[serde(default)]
    pub y: f32,
    #[serde(default = "one_f32")]
    pub scale: f32,
    #[serde(default)]
    pub page: usize,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub(crate) struct EntityRenderData {
    #[serde(default)]
    pub entity: String,
    #[serde(default)]
    pub x: f32,
    #[serde(default)]
    pub y: f32,
    #[serde(default = "one_f32")]
    pub scale: f32,
    #[serde(default)]
    pub page: usize,
    #[serde(default)]
    pub rot_x: f32,
    #[serde(default)]
    pub rot_y: f32,
    #[serde(default)]
    pub rot_z: f32,
    #[serde(default)]
    pub follow_cursor: bool,
}

#[allow(dead_code)]
#[derive(Clone, Debug, Default, Deserialize)]
pub(crate) struct ImageData {
    #[serde(default)]
    pub texture: String,
    #[serde(default)]
    pub x: f32,
    #[serde(default)]
    pub y: f32,
    #[serde(default)]
    pub page: usize,
    #[serde(default = "one_f32")]
    pub scale: f32,
    #[serde(default)]
    pub u: f32,
    #[serde(default)]
    pub v: f32,
    #[serde(default)]
    pub width: f32,
    #[serde(default)]
    pub height: f32,
    #[serde(default)]
    pub tex_w: f32,
    #[serde(default)]
    pub tex_h: f32,
}

fn one_f32() -> f32 {
    1.0
}

#[derive(Clone, Debug)]
struct Whitespace {
    page: usize,
    x: f32,
    y: f32,
    height: f32,
    down: bool,
}

#[derive(Clone, Debug)]
struct LineData {
    x: f32,
    y: i32,
    text: String,
    page: usize,
}

/// Live runtime state of an open Citadel `GuiBasicBook` (e.g. `GUIAnimalDictionary`).
#[derive(Clone, Debug)]
pub(crate) struct CitadelBookState {
    /// Mod namespace (e.g. `"alexsmobs"`).
    pub namespace: String,
    /// Book folder inside `assets/<ns>/` (e.g. `"book/animal_dictionary/"`).
    pub book_dir: String,
    /// Root JSON filename (e.g. `"root.json"`).
    pub root_page: String,
    /// Current JSON filename (e.g. `"root.json"`, `"grizzly_bear.json"`).
    pub current_json: String,
    /// Current 2-page spread index (`0..=max_pages`).
    pub page: usize,
    /// Preserved root spread index when navigating into a child entry.
    pub preserved_page: usize,
    /// Citadel book binding & widget accent color (RGB `0xRRGGBB`, e.g. `0x606B26`).
    pub binding_rgb: u32,
    /// Cache key (`"<json>|<lang>"`) to detect page/language changes.
    loaded_key: String,
    /// Deserialized JSON for `current_json`.
    page_data: Option<BookPage>,
    /// Active entity buttons (filtered to registered mob types).
    active_entity_links: Vec<EntityLinkData>,
    /// Paginated text lines matching Citadel's `readInPageText`.
    lines: Vec<LineData>,
    /// Highest spread index across text and widgets.
    pub max_pages: usize,
    /// Cached preview `Mob` instances by entity id (`renderedEntites` in Citadel).
    preview_mobs: HashMap<String, Mob>,
    /// Start time & direction of the 3D-shaded page-turn curl animation (`PageCurlMesh`).
    page_curl_start: Option<std::time::Instant>,
    page_curl_forward: bool,
}

impl CitadelBookState {
    pub(crate) fn animal_dictionary(entry: &str) -> Self {
        let json = if entry.ends_with(".json") {
            entry.to_owned()
        } else {
            format!("{entry}.json")
        };
        Self {
            namespace: "alexsmobs".to_owned(),
            book_dir: "book/animal_dictionary/".to_owned(),
            root_page: "root.json".to_owned(),
            current_json: json,
            page: 0,
            preserved_page: 0,
            binding_rgb: 0x606B26,
            loaded_key: String::new(),
            page_data: None,
            active_entity_links: Vec::new(),
            lines: Vec::new(),
            max_pages: 0,
            preview_mobs: HashMap::new(),
            page_curl_start: None,
            page_curl_forward: true,
        }
    }

    pub(crate) fn cave_compendium(entry: &str) -> Self {
        let json = if entry.ends_with(".json") {
            entry.to_owned()
        } else {
            format!("{entry}.json")
        };
        Self {
            namespace: "alexscaves".to_owned(),
            book_dir: "books/".to_owned(),
            root_page: "root.json".to_owned(),
            current_json: json,
            page: 0,
            preserved_page: 0,
            binding_rgb: 0x3E4A6B,
            loaded_key: String::new(),
            page_data: None,
            active_entity_links: Vec::new(),
            lines: Vec::new(),
            max_pages: 0,
            preview_mobs: HashMap::new(),
            page_curl_start: None,
            page_curl_forward: true,
        }
    }

    pub(crate) fn entry_name(&self) -> &str {
        self.current_json
            .strip_suffix(".json")
            .unwrap_or(&self.current_json)
    }

    pub(crate) fn page_count(&self) -> usize {
        self.max_pages + 1
    }

    pub(crate) fn turn_page(&mut self, forward: bool) -> bool {
        let turned = if forward {
            if self.page < self.max_pages {
                self.page += 1;
                true
            } else {
                false
            }
        } else if self.page > 0 {
            self.page -= 1;
            true
        } else if let Some(parent) = self
            .page_data
            .as_ref()
            .map(|p| p.parent.as_str())
            .filter(|p| !p.is_empty())
        {
            self.current_json = parent.to_owned();
            self.page = self.preserved_page;
            self.preserved_page = 0;
            self.loaded_key.clear();
            true
        } else {
            false
        };
        if turned {
            self.page_curl_start = Some(std::time::Instant::now());
            self.page_curl_forward = forward;
        }
        turned
    }

    fn navigate_to(&mut self, linked_page: &str) {
        self.preserved_page = self.page;
        self.current_json = linked_page.to_owned();
        self.page = 0;
        self.loaded_key.clear();
        self.page_curl_start = Some(std::time::Instant::now());
        self.page_curl_forward = true;
    }
}

const BOOK_VISIBLE_H: f32 = 206.0;

fn book_layout(w: f32, h: f32) -> (f32, f32, f32) {
    let scale = ((w - 12.0) / X_SIZE)
        .min((h - 12.0) / BOOK_VISIBLE_H)
        .clamp(0.45, 1.0);
    let k = ((w - X_SIZE * scale) / 2.0).floor();
    let l = ((h - BOOK_VISIBLE_H * scale) / 2.0).max(6.0).floor();
    (k, l, scale)
}

fn link_button_rect(
    atlas: &horizon_client::hud::HudAtlas,
    k: f32,
    l: f32,
    link: &LinkData,
) -> (f32, f32, f32, f32) {
    let label = horizon_client::lang::get(&link.text);
    let tw = HudBatch::text_width(atlas, &label);
    let bw = (tw + 16.0).clamp(84.0, 152.0);
    let bh = 18.0;
    let bx = (k + link.x).min(k + X_SIZE - bw - 12.0);
    let by = l + link.y;
    (bx, by, bw, bh)
}

fn rgb_abgr(rgb: u32) -> u32 {
    rgba(
        ((rgb >> 16) & 0xFF) as u8,
        ((rgb >> 8) & 0xFF) as u8,
        (rgb & 0xFF) as u8,
        255,
    )
}

fn blit_sub(
    batch: &mut HudBatch,
    sprite: Rect,
    tex_w: f32,
    tex_h: f32,
    dx: f32,
    dy: f32,
    dw: f32,
    dh: f32,
    u: f32,
    v: f32,
    uw: f32,
    vh: f32,
    color: u32,
) {
    let du = (sprite.u1 - sprite.u0) / tex_w;
    let dv = (sprite.v1 - sprite.v0) / tex_h;
    let sub = Rect {
        u0: sprite.u0 + u * du,
        v0: sprite.v0 + v * dv,
        u1: sprite.u0 + (u + uw) * du,
        v1: sprite.v0 + (v + vh) * dv,
        w: uw as u32,
        h: vh as u32,
    };
    batch.rect_uv(dx, dy, dw, dh, sub, color);
}

fn scale_vertices_around(batch: &mut HudBatch, start: usize, ox: f32, oy: f32, scale: f32) {
    if (scale - 1.0).abs() < 1e-4 {
        return;
    }
    for v in &mut batch.vertices[start..] {
        v.pos[0] = ox + (v.pos[0] - ox) * scale;
        v.pos[1] = oy + (v.pos[1] - oy) * scale;
    }
}

fn embedded_ec_ad_book_file(rel: &str) -> Option<&'static str> {
    match rel {
        "root.json" => Some(include_str!(
            "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/book/dinosaur_guidebook/root.json"
        )),
        "amber_and_totems.json" => Some(include_str!(
            "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/book/dinosaur_guidebook/amber_and_totems.json"
        )),
        "chorusoatl.json" => Some(include_str!(
            "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/book/dinosaur_guidebook/chorusoatl.json"
        )),
        "coralosaur.json" => Some(include_str!(
            "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/book/dinosaur_guidebook/coralosaur.json"
        )),
        "lushsaur.json" => Some(include_str!(
            "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/book/dinosaur_guidebook/lushsaur.json"
        )),
        "obsidiceratops.json" => Some(include_str!(
            "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/book/dinosaur_guidebook/obsidiceratops.json"
        )),
        "sculkraptor.json" => Some(include_str!(
            "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/book/dinosaur_guidebook/sculkraptor.json"
        )),
        "sculksaur.json" => Some(include_str!(
            "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/book/dinosaur_guidebook/sculksaur.json"
        )),
        "therimoss.json" => Some(include_str!(
            "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/book/dinosaur_guidebook/therimoss.json"
        )),
        "en_us/root.txt" => Some(include_str!(
            "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/book/dinosaur_guidebook/en_us/root.txt"
        )),
        "en_us/amber_and_totems.txt" => Some(include_str!(
            "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/book/dinosaur_guidebook/en_us/amber_and_totems.txt"
        )),
        "en_us/chorusoatl.txt" => Some(include_str!(
            "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/book/dinosaur_guidebook/en_us/chorusoatl.txt"
        )),
        "en_us/coralosaur.txt" => Some(include_str!(
            "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/book/dinosaur_guidebook/en_us/coralosaur.txt"
        )),
        "en_us/lushsaur.txt" => Some(include_str!(
            "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/book/dinosaur_guidebook/en_us/lushsaur.txt"
        )),
        "en_us/obsidiceratops.txt" => Some(include_str!(
            "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/book/dinosaur_guidebook/en_us/obsidiceratops.txt"
        )),
        "en_us/sculkraptor.txt" => Some(include_str!(
            "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/book/dinosaur_guidebook/en_us/sculkraptor.txt"
        )),
        "en_us/sculksaur.txt" => Some(include_str!(
            "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/book/dinosaur_guidebook/en_us/sculksaur.txt"
        )),
        "en_us/therimoss.txt" => Some(include_str!(
            "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/book/dinosaur_guidebook/en_us/therimoss.txt"
        )),
        "vi_vn/root.txt" => Some(include_str!(
            "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/book/dinosaur_guidebook/vi_vn/root.txt"
        )),
        "vi_vn/amber_and_totems.txt" => Some(include_str!(
            "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/book/dinosaur_guidebook/vi_vn/amber_and_totems.txt"
        )),
        "vi_vn/chorusoatl.txt" => Some(include_str!(
            "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/book/dinosaur_guidebook/vi_vn/chorusoatl.txt"
        )),
        "vi_vn/coralosaur.txt" => Some(include_str!(
            "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/book/dinosaur_guidebook/vi_vn/coralosaur.txt"
        )),
        "vi_vn/lushsaur.txt" => Some(include_str!(
            "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/book/dinosaur_guidebook/vi_vn/lushsaur.txt"
        )),
        "vi_vn/obsidiceratops.txt" => Some(include_str!(
            "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/book/dinosaur_guidebook/vi_vn/obsidiceratops.txt"
        )),
        "vi_vn/sculkraptor.txt" => Some(include_str!(
            "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/book/dinosaur_guidebook/vi_vn/sculkraptor.txt"
        )),
        "vi_vn/sculksaur.txt" => Some(include_str!(
            "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/book/dinosaur_guidebook/vi_vn/sculksaur.txt"
        )),
        "vi_vn/therimoss.txt" => Some(include_str!(
            "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/book/dinosaur_guidebook/vi_vn/therimoss.txt"
        )),
        _ => None,
    }
}

impl Game<'_> {
    /// Locates the mod asset directory containing `assets/<ns>/book/...`.
    fn citadel_asset_root(&self, ns: &str) -> Option<PathBuf> {
        for dev in &self.mods.dev {
            let p = dev.join("assets").join(ns);
            if p.is_dir() {
                return Some(p);
            }
        }
        for selected in self.mods.selected.iter() {
            let p = selected.path.join("assets").join(ns);
            if p.is_dir() {
                return Some(p);
            }
        }
        let folder = match ns {
            "ec_ad" => "archies_dinosaurs",
            other => other,
        };
        let private_builtin = horizon_client::logging::private_home()
            .join("builtin-mods")
            .join(folder)
            .join("assets")
            .join(ns);
        if private_builtin.is_dir() {
            return Some(private_builtin);
        }
        let mut bases = vec![PathBuf::from(".")];
        if let Ok(exe) = std::env::current_exe() {
            for anc in exe.ancestors().skip(1).take(4) {
                bases.push(anc.to_path_buf());
            }
        }
        for base in bases {
            let p = base
                .join("horizon-mods")
                .join(folder)
                .join("assets")
                .join(ns);
            if p.is_dir() {
                return Some(p);
            }
        }
        None
    }

    /// Loads `BookPage` JSON, localized `.txt`, widget spacing (`yIndexesToSkip`), and pagination.
    pub(crate) fn ensure_citadel_book_loaded(&self, state: &mut CitadelBookState) {
        let lang = horizon_client::lang::code().to_ascii_lowercase();
        let key = format!("{}|{}", state.current_json, lang);
        if state.loaded_key == key && state.page_data.is_some() {
            return;
        }
        state.loaded_key = key;
        state.lines.clear();
        state.active_entity_links.clear();
        state.max_pages = 0;

        let read_pack_text = |rel: &str| -> Option<String> {
            let asset_path = format!("assets/{}/{}{}", state.namespace, state.book_dir, rel);
            self.pack
                .source
                .read(&asset_path)
                .ok()
                .and_then(|bytes| String::from_utf8(bytes).ok())
        };
        let book_root = self
            .citadel_asset_root(&state.namespace)
            .map(|r| r.join(&state.book_dir));
        let raw_json = read_pack_text(&state.current_json)
            .or_else(|| {
                book_root
                    .as_ref()
                    .and_then(|br| std::fs::read_to_string(br.join(&state.current_json)).ok())
            })
            .or_else(|| {
                (state.namespace == "ec_ad")
                    .then(|| embedded_ec_ad_book_file(&state.current_json).map(str::to_owned))
                    .flatten()
            })
            .unwrap_or_default();
        if raw_json.is_empty() {
            state.page_data = Some(BookPage::default());
            return;
        }
        let mut page: BookPage = serde_json::from_str(&raw_json).unwrap_or_default();

        // Translate Alex's Caves `widgets` (`item`, `crafting_recipe`, `image`, `entity_box`) into standard Citadel slots.
        for w in &page.widgets {
            let wtype = w.get("type").and_then(|v| v.as_str()).unwrap_or("");
            let disp_page = w.get("display_page").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
            let spread = disp_page / 2;
            let x_off = if disp_page % 2 == 1 { 215.0 } else { 20.0 };
            let x = x_off + w.get("x").and_then(|v| v.as_f64()).unwrap_or(40.0) as f32;
            let y = w.get("y").and_then(|v| v.as_f64()).unwrap_or(30.0) as f32;
            let scale = w.get("scale").and_then(|v| v.as_f64()).unwrap_or(1.0) as f32;
            match wtype {
                "item" => {
                    if let Some(item) = w.get("item").and_then(|v| v.as_str()) {
                        let s = scale.clamp(0.5, 2.0);
                        page.item_renders.push(ItemRenderData {
                            item: item.to_owned(),
                            x: x / s,
                            y: y / s,
                            scale: s,
                            page: spread,
                        });
                    }
                }
                "crafting_recipe" => {
                    if let Some(rec) = w.get("recipe_id").and_then(|v| v.as_str()) {
                        page.recipes.push(RecipeData {
                            recipe: rec.to_owned(),
                            shapeless: false,
                            x,
                            y,
                            scale,
                            page: spread,
                        });
                    }
                }
                "image" => {
                    if let Some(img) = w.get("image").and_then(|v| v.as_str()) {
                        let u0 = w.get("u0").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                        let v0 = w.get("v0").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                        let tw = w.get("width").and_then(|v| v.as_f64()).unwrap_or(64.0) as f32;
                        let th = w.get("height").and_then(|v| v.as_f64()).unwrap_or(64.0) as f32;
                        let u1 = w.get("u1").and_then(|v| v.as_f64()).unwrap_or(f64::from(tw)) as f32;
                        let v1 = w.get("v1").and_then(|v| v.as_f64()).unwrap_or(f64::from(th)) as f32;
                        let cw = (u1 - u0).max(1.0);
                        let ch = (v1 - v0).max(1.0);
                        let s = scale.clamp(0.5, 2.5);
                        page.images.push(ImageData {
                            texture: img.to_owned(),
                            x: x - cw * s * 0.5,
                            y: y - ch * s * 0.5,
                            page: spread,
                            scale: s,
                            u: u0,
                            v: v0,
                            width: cw,
                            height: ch,
                            tex_w: tw,
                            tex_h: th,
                        });
                    }
                }
                "entity_box" => {
                    if let Some(ent_id) = w.get("entity_id").and_then(|v| v.as_str()) {
                        let ex_off = w.get("entity_x_offset").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                        let ey_off = w.get("entity_y_offset").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                        let rx = w.get("rot_x").and_then(|v| v.as_f64()).unwrap_or(15.0) as f32;
                        let ry = w.get("rot_y").and_then(|v| v.as_f64()).unwrap_or(225.0) as f32;
                        let rz = w.get("rot_z").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                        if let Some(bimg) = w.get("box_image").and_then(|v| v.as_str()) {
                            let bs = w.get("box_scale").and_then(|v| v.as_f64()).unwrap_or(2.0) as f32;
                            let bw = w.get("box_width").and_then(|v| v.as_f64()).unwrap_or(50.0) as f32;
                            let bh = w.get("box_height").and_then(|v| v.as_f64()).unwrap_or(35.0) as f32;
                            page.images.push(ImageData {
                                texture: bimg.to_owned(),
                                x: x - bw * bs * 0.5,
                                y: y - bh * bs * 0.5,
                                page: spread,
                                scale: bs,
                                u: 0.0,
                                v: 0.0,
                                width: bw,
                                height: bh,
                                tex_w: 0.0,
                                tex_h: 0.0,
                            });
                        }
                        page.entity_renders.push(EntityRenderData {
                            entity: ent_id.to_owned(),
                            x: x + ex_off,
                            y: y + ey_off + 18.0,
                            scale: scale.clamp(0.4, 2.0),
                            page: spread,
                            rot_x: rx,
                            rot_y: ry,
                            rot_z: rz,
                            follow_cursor: false,
                        });
                    }
                }
                _ => {}
            }
        }
        // Populate clickable Cave Compendium chapter navigation on Alex's Caves root/chapter pages.
        if state.namespace == "alexscaves" {
            if state.current_json == "root.json" && page.linked_page_buttons.is_empty() {
                let chapters = [
                    ("magnetic_caves/chapter.json", "book.alexscaves.magnetic_caves"),
                    ("primordial_caves/chapter.json", "book.alexscaves.primordial_caves"),
                    ("toxic_caves/chapter.json", "book.alexscaves.toxic_caves"),
                    ("abyssal_chasm/chapter.json", "book.alexscaves.abyssal_chasm"),
                    ("forlorn_hollows/chapter.json", "book.alexscaves.forlorn_hollows"),
                    ("candy_cavity/chapter.json", "book.alexscaves.candy_cavity"),
                ];
                for (i, (linked, title_key)) in chapters.iter().enumerate() {
                    page.linked_page_buttons.push(LinkData {
                        linked_page: (*linked).to_owned(),
                        text: (*title_key).to_owned(),
                        x: 222.0,
                        y: 18.0 + (i as f32) * 26.0,
                        page: 0,
                        item: String::new(),
                    });
                }
            } else if let Some(biome) = state.current_json.strip_suffix("/chapter.json")
                && page.entity_buttons.is_empty()
            {
                let mobs: &[&str] = match biome {
                    "magnetic_caves" => &["teletor", "magnetron", "boundroid", "ferrouslime", "notor"],
                    "primordial_caves" => &["subterranodon", "vallumraptor", "grottoceratops", "trilocaris", "tremorsaurus", "relicheirus", "atlatitan", "luxtructosaurus"],
                    "toxic_caves" => &["nucleeper", "radgill", "brainiac", "gammaroach", "raycat", "tremorzilla"],
                    "abyssal_chasm" => &["lanternfish", "sea_pig", "hullbreaker", "gossamer_worm", "tripodfish", "deep_one", "deep_one_knight", "deep_one_mage", "mine_guardian"],
                    "forlorn_hollows" => &["gloomoth", "underzealot", "watcher", "corrodent", "vesper", "forsaken"],
                    "candy_cavity" => &["sweetish_fish", "caniac", "gumbeeper", "candicorn", "gum_worm", "caramel_cube", "gummy_bear", "licowitch", "gingerbread_man"],
                    _ => &[],
                };
                for (i, mob) in mobs.iter().enumerate() {
                    let col = i % 3;
                    let row = i / 3;
                    page.entity_buttons.push(EntityLinkData {
                        entity: format!("alexscaves:{mob}"),
                        x: 226.0 + (col as f32) * 44.0,
                        y: 22.0 + (row as f32) * 42.0,
                        scale: 1.2,
                        entity_scale: 0.9,
                        offset_x: 0.0,
                        offset_y: -4.0,
                        page: 0,
                        linked_page: format!("{biome}/{mob}.json"),
                        hover_text: format!("entity.alexscaves.{mob}"),
                    });
                }
                if page.linked_page_buttons.is_empty() {
                    let sub_chapters = [
                        ("general.json", "book.alexscaves.general"),
                        ("resources.json", "book.alexscaves.resources"),
                        ("utilities.json", "book.alexscaves.utilities"),
                    ];
                    for (si, (sub_file, sub_title)) in sub_chapters.iter().enumerate() {
                        page.linked_page_buttons.push(LinkData {
                            linked_page: format!("{biome}/{sub_file}"),
                            text: (*sub_title).to_owned(),
                            x: 222.0,
                            y: 148.0 + (si as f32) * 18.0,
                            page: 0,
                            item: String::new(),
                        });
                    }
                }
            }
        }

        // Filter `entity_buttons` to creatures currently registered in the game.
        // If only a subset of the mod's creatures is loaded (e.g. Phase 0), compact them
        // cleanly onto Citadel's right-page 5-column grid (`x = 230 + col*30, y = 10 + row*30`)
        // so players never have to flip across empty pages to find registered creatures!
        let mob_types = self.res.mob_types();
        let total_declared = page.entity_buttons.len();
        let mut registered: Vec<EntityLinkData> = page
            .entity_buttons
            .iter()
            .filter(|b| mob_types.contains_key(&b.entity))
            .cloned()
            .collect();
        if total_declared > 0 && registered.len() < total_declared {
            for (idx, btn) in registered.iter_mut().enumerate() {
                let col = idx % 5;
                let row = idx / 5;
                btn.page = row / 6;
                let row_in_page = row % 6;
                btn.x = 230.0 + (col as f32) * 30.0;
                btn.y = 10.0 + (row_in_page as f32) * 30.0;
            }
        }
        for b in &registered {
            state.max_pages = state.max_pages.max(b.page);
        }
        for l in &page.linked_page_buttons {
            state.max_pages = state.max_pages.max(l.page);
        }
        for r in &page.recipes {
            state.max_pages = state.max_pages.max(r.page);
        }
        for e in &page.entity_renders {
            state.max_pages = state.max_pages.max(e.page);
        }
        for img in &page.images {
            state.max_pages = state.max_pages.max(img.page);
        }
        for it in &page.item_renders {
            state.max_pages = state.max_pages.max(it.page);
        }
        state.active_entity_links = registered;

        // Build Citadel's `yIndexesToSkip` whitespace zones.
        let mut skip: Vec<Whitespace> = Vec::new();
        for item in &page.item_renders {
            skip.push(Whitespace {
                page: item.page,
                x: item.x,
                y: item.y,
                height: item.scale * 15.0,
                down: false,
            });
        }
        for recipe in &page.recipes {
            skip.push(Whitespace {
                page: recipe.page,
                x: recipe.x,
                y: recipe.y - recipe.scale * 15.0,
                height: recipe.scale * 60.0,
                down: true,
            });
        }
        for img in &page.images {
            skip.push(Whitespace {
                page: img.page,
                x: img.x,
                y: img.y,
                height: img.scale * img.height * 0.8,
                down: false,
            });
        }
        if !page.title.is_empty() {
            skip.push(Whitespace {
                page: 0,
                x: 20.0,
                y: 5.0,
                height: 15.0,
                down: false,
            });
        }
        for link in &page.linked_page_buttons {
            skip.push(Whitespace {
                page: link.page,
                x: link.x - 50.0,
                y: link.y,
                height: 20.0,
                down: false,
            });
        }
        for ent_link in &state.active_entity_links {
            skip.push(Whitespace {
                page: ent_link.page,
                x: ent_link.x - 12.0,
                y: ent_link.y,
                height: 20.0,
                down: false,
            });
        }
        // Also keep prose clear of large 3D `entity_renders` on page 0 left column.
        for ent in &page.entity_renders {
            skip.push(Whitespace {
                page: ent.page,
                x: ent.x - 40.0,
                y: (ent.y - 68.0).max(0.0),
                height: 76.0,
                down: false,
            });
        }

        // Read localized `.txt`, falling back to `en_us/`.
        if !page.text.is_empty() {
            let loc_rel = format!("{lang}/{}", page.text);
            let en_rel = format!("en_us/{}", page.text);
            let raw_txt = read_pack_text(&loc_rel)
                .or_else(|| read_pack_text(&en_rel))
                .or_else(|| read_pack_text(&page.text))
                .or_else(|| {
                    book_root.as_ref().and_then(|br| {
                        std::fs::read_to_string(br.join(&lang).join(&page.text))
                            .or_else(|_| std::fs::read_to_string(br.join("en_us").join(&page.text)))
                            .or_else(|_| std::fs::read_to_string(br.join(&page.text)))
                            .ok()
                    })
                })
                .or_else(|| {
                    (state.namespace == "ec_ad")
                        .then(|| {
                            embedded_ec_ad_book_file(&loc_rel)
                                .or_else(|| embedded_ec_ad_book_file(&en_rel))
                                .map(str::to_owned)
                        })
                        .flatten()
                })
                .unwrap_or_default();
            let font = &self.gui.atlas.font;
            let mut words: Vec<&str> = Vec::new();
            for line in raw_txt.lines() {
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                for w in trimmed.split(' ') {
                    if !w.is_empty() {
                        words.push(w);
                    }
                }
            }

            let mut x_index: f32 = 0.0;
            let mut y_index: i32 = 0;
            let mut cur_page: usize = 0;
            let mut line_buf = String::new();

            let advance_skip = |cur_page: usize, x_index: f32, y_index: &mut i32| {
                for ws in &skip {
                    if ws.page != cur_page {
                        continue;
                    }
                    let same_col =
                        (ws.x < 90.0 && x_index < 90.0) || (ws.x >= 90.0 && x_index >= 90.0);
                    if !same_col {
                        continue;
                    }
                    let yf = *y_index as f32;
                    if ws.down {
                        if yf >= ws.y / 12.0 && yf <= (ws.y + ws.height) / 12.0 {
                            *y_index += 2;
                        }
                    } else if yf >= (ws.y - ws.height) / 12.0 && yf <= (ws.y + ws.height) / 12.0 {
                        *y_index += 1;
                    }
                }
            };

            let flush_line = |lines: &mut Vec<LineData>,
                              line_buf: &mut String,
                              cur_page: &mut usize,
                              x_index: &mut f32,
                              y_index: &mut i32| {
                if *y_index > 13 {
                    if *x_index > 0.0 {
                        *cur_page += 1;
                        *x_index = 0.0;
                        *y_index = 0;
                    } else {
                        *x_index = 200.0;
                        *y_index = 0;
                    }
                }
                if !line_buf.is_empty() {
                    lines.push(LineData {
                        x: *x_index,
                        y: *y_index,
                        text: std::mem::take(line_buf),
                        page: *cur_page,
                    });
                }
                *y_index += 1;
            };

            for (i, word) in words.iter().enumerate() {
                advance_skip(cur_page, x_index, &mut y_index);
                let is_newline = *word == "<NEWLINE>";
                // Hide the dummy trailing `.` Citadel uses in `root.txt` to force page height.
                if state.current_json == state.root_page && *word == "." && i + 1 == words.len() {
                    continue;
                }
                let max_px = if x_index > 100.0 { 166.0 } else { 172.0 };
                let candidate = if line_buf.is_empty() {
                    (*word).to_owned()
                } else {
                    format!("{line_buf} {word}")
                };
                if is_newline {
                    if !line_buf.is_empty() {
                        flush_line(
                            &mut state.lines,
                            &mut line_buf,
                            &mut cur_page,
                            &mut x_index,
                            &mut y_index,
                        );
                    } else {
                        y_index += 1;
                        if y_index > 13 {
                            if x_index > 0.0 {
                                cur_page += 1;
                                x_index = 0.0;
                                y_index = 0;
                            } else {
                                x_index = 200.0;
                                y_index = 0;
                            }
                        }
                    }
                } else if !line_buf.is_empty() && font.width(&candidate) > max_px {
                    flush_line(
                        &mut state.lines,
                        &mut line_buf,
                        &mut cur_page,
                        &mut x_index,
                        &mut y_index,
                    );
                    advance_skip(cur_page, x_index, &mut y_index);
                    line_buf.push_str(word);
                } else {
                    line_buf = candidate;
                }
            }
            if !line_buf.is_empty() {
                flush_line(
                    &mut state.lines,
                    &mut line_buf,
                    &mut cur_page,
                    &mut x_index,
                    &mut y_index,
                );
            }
            state.max_pages = state.max_pages.max(cur_page);
        }

        if state.page > state.max_pages {
            state.page = state.max_pages;
        }
        state.page_data = Some(page);
    }

    /// Draws the authentic Citadel `GuiBasicBook` screen (textures, prose, recipes, 3D mobs, tooltips).
    pub(crate) fn draw_citadel_book(&self, batch: &mut HudBatch, state: &mut CitadelBookState) {
        self.ensure_citadel_book_loaded(state);
        self.render_transparent_background("alexsmobs:animal_dictionary", batch);

        let (w, h) = (batch.width, batch.height);
        let (k, l, book_scale) = book_layout(w, h);
        let book_start = batch.vertices.len();
        let (cx, cy) = self.cursor;
        let mx = k + (cx - k) / book_scale;
        let my = l + (cy - l) / book_scale;
        let hover =
            |x: f32, y: f32, bw: f32, bh: f32| mx >= x && my >= y && mx < x + bw && my < y + bh;
        let accent = rgb_abgr(state.binding_rgb);
        let title_color = rgb_abgr(0xBAAC98);
        let text_color = rgb_abgr(0x303030);
        let cur_page = state.page;

        let binding_sprite = self
            .gui
            .atlas
            .sprites
            .get("alexsmobs:gui/book/book_binding")
            .copied();
        let pages_sprite = self
            .gui
            .atlas
            .sprites
            .get("alexsmobs:gui/book/book_pages")
            .copied();
        let widgets_sprite = self
            .gui
            .atlas
            .sprites
            .get("alexsmobs:gui/book/widgets")
            .copied();

        // 1. Book binding & parchment pages (use authentic Archie's Guidebook background when loaded).
        let ec_ad_bg = (state.namespace == "ec_ad")
            .then(|| {
                self.gui
                    .atlas
                    .sprites
                    .get("ec_ad:gui/guidebook/background")
                    .copied()
            })
            .flatten();
        if let Some(r) = ec_ad_bg {
            batch.rect_uv(k, l, X_SIZE, 206.0, r, u32::MAX);
        } else {
            if let Some(r) = binding_sprite {
                batch.rect_uv(k, l, X_SIZE, Y_SIZE, r, accent);
            } else {
                batch.fill(&self.gui.atlas, k, l, X_SIZE, 206.0, accent);
            }
            if let Some(r) = pages_sprite {
                batch.rect_uv(k, l, X_SIZE, Y_SIZE, r, u32::MAX);
            } else {
                batch.fill(
                    &self.gui.atlas,
                    k + 8.0,
                    l + 8.0,
                    X_SIZE - 16.0,
                    190.0,
                    rgba(0xFD, 0xF8, 0xED, 255),
                );
            }
        }

        // 2. Page title on spread 0 (exact Citadel scale & 0xBAAC98 color).
        if cur_page == 0
            && let Some(title_key) = state
                .page_data
                .as_ref()
                .map(|p| p.title.as_str())
                .filter(|t| !t.is_empty())
        {
            let title = horizon_client::lang::get(title_key);
            let tw = HudBatch::text_width(&self.gui.atlas, &title);
            let scale = if tw > 80.0 {
                2.0 - ((tw - 80.0) * 0.011).clamp(0.0, 1.15)
            } else {
                2.0
            };
            let start = batch.vertices.len();
            batch.text(
                &self.gui.atlas,
                &title,
                k + 10.0,
                l + 10.0,
                title_color,
                false,
            );
            scale_vertices_around(batch, start, k + 10.0, l + 10.0, scale);
        }

        // 3. Paginated body prose for current spread.
        for line in &state.lines {
            if line.page == cur_page {
                batch.text(
                    &self.gui.atlas,
                    &line.text,
                    k + 10.0 + line.x,
                    l + 10.0 + (line.y as f32) * 12.0,
                    text_color,
                    false,
                );
            }
        }

        // 4. BookPageButton arrows (`widgets.png` 18x12 at (0/23, 0/13)) + fallback arrows when
        // Alex's Mobs widgets sheet is absent, plus a clickable Close button for touch/mouse users.
        let has_parent = state
            .page_data
            .as_ref()
            .is_some_and(|p| !p.parent.is_empty());
        let show_prev = cur_page > 0 || has_parent;
        let show_next = cur_page < state.max_pages;
        if let Some(wr) = widgets_sprite {
            if show_prev {
                let px = k + 10.0;
                let py = l + 180.0;
                let hov = hover(px, py, 23.0, 13.0);
                blit_sub(
                    batch,
                    wr,
                    WIDGETS_TEX_W,
                    WIDGETS_TEX_H,
                    px,
                    py,
                    18.0,
                    12.0,
                    if hov { 23.0 } else { 0.0 },
                    13.0,
                    18.0,
                    12.0,
                    if hov { accent } else { u32::MAX },
                );
            }
            if show_next {
                let nx = k + 365.0;
                let ny = l + 180.0;
                let hov = hover(nx, ny, 23.0, 13.0);
                blit_sub(
                    batch,
                    wr,
                    WIDGETS_TEX_W,
                    WIDGETS_TEX_H,
                    nx,
                    ny,
                    18.0,
                    12.0,
                    if hov { 23.0 } else { 0.0 },
                    0.0,
                    18.0,
                    12.0,
                    if hov { accent } else { u32::MAX },
                );
            }
        } else {
            if show_prev {
                let px = k + 10.0;
                let py = l + 180.0;
                let hov = hover(px, py, 23.0, 13.0);
                let bg = if hov {
                    accent
                } else {
                    rgba(0x4A, 0x35, 0x1E, 220)
                };
                batch.fill(&self.gui.atlas, px, py, 23.0, 13.0, bg);
                batch.text(&self.gui.atlas, "<", px + 8.0, py + 2.0, u32::MAX, true);
            }
            if show_next {
                let nx = k + 365.0;
                let ny = l + 180.0;
                let hov = hover(nx, ny, 23.0, 13.0);
                let bg = if hov {
                    accent
                } else {
                    rgba(0x4A, 0x35, 0x1E, 220)
                };
                batch.fill(&self.gui.atlas, nx, ny, 23.0, 13.0, bg);
                batch.text(&self.gui.atlas, ">", nx + 8.0, ny + 2.0, u32::MAX, true);
            }
        }
        // Top-right Close (`X`) button so mobile/touch users can close the book easily.
        {
            let close_x = k + X_SIZE - 22.0;
            let close_y = l + 5.0;
            let hov = hover(close_x, close_y, 16.0, 16.0);
            let border = if hov {
                rgba(0xFF, 0xD8, 0x6B, 255)
            } else {
                rgba(0x5A, 0x42, 0x26, 230)
            };
            let bg = if hov {
                rgba(0x8C, 0x2B, 0x24, 240)
            } else {
                rgba(0x3B, 0x29, 0x18, 220)
            };
            batch.fill(&self.gui.atlas, close_x, close_y, 16.0, 16.0, border);
            batch.fill(
                &self.gui.atlas,
                close_x + 1.0,
                close_y + 1.0,
                14.0,
                14.0,
                bg,
            );
            batch.text(
                &self.gui.atlas,
                "X",
                close_x + 5.0,
                close_y + 4.0,
                u32::MAX,
                true,
            );
        }

        // 5. EntityLinkButtons (real 3D clipped Citadel entity buttons on root.json!).
        let mut tooltip: Option<String> = None;
        let entity_links: Vec<EntityLinkData> = state
            .active_entity_links
            .iter()
            .filter(|b| b.page == cur_page)
            .cloned()
            .collect();
        for link in &entity_links {
            let s = link.scale;
            let bx = k + link.x - 12.0;
            let by = l + link.y;
            let bw = 24.0 * s;
            let bh = 24.0 * s;
            let hov = hover(bx, by, bw, bh);
            if hov {
                tooltip = Some(horizon_client::lang::get(&link.hover_text));
            }
            // Background frame (`widgets.png` 0, 30, 24, 24) with clean fallback when absent.
            if let Some(wr) = widgets_sprite {
                blit_sub(
                    batch,
                    wr,
                    WIDGETS_TEX_W,
                    WIDGETS_TEX_H,
                    bx,
                    by,
                    bw,
                    bh,
                    0.0,
                    30.0,
                    24.0,
                    24.0,
                    u32::MAX,
                );
            } else {
                let border = if hov {
                    rgba(0xFF, 0xD8, 0x6B, 255)
                } else {
                    accent
                };
                batch.fill(&self.gui.atlas, bx, by, bw, bh, border);
                batch.fill(
                    &self.gui.atlas,
                    bx + 1.5,
                    by + 1.5,
                    bw - 3.0,
                    bh - 3.0,
                    rgba(0xE8, 0xD9, 0xB8, 245),
                );
            }
            // Live 3D entity preview centered and clipped inside the 22x22 button window.
            let render_scale = link.entity_scale * s;
            let ex = bx + 12.0 * s + link.offset_x * 0.45 * s;
            let ey = by + 21.0 * s + link.offset_y * 0.45 * s;
            let start = batch.vertices.len();
            self.draw_citadel_book_entity(
                batch,
                &mut state.preview_mobs,
                &link.entity,
                ex,
                ey,
                10.0 * render_scale,
                30.0,
                -130.0,
                0.0,
                false,
                [bx + 2.0 * s, by + 2.0 * s, bx + 22.0 * s, by + 22.0 * s],
            );
            batch.clip_since(
                start,
                bx + 2.0 * s,
                by + 2.0 * s,
                bx + 22.0 * s,
                by + 22.0 * s,
            );
            // Colored border overlay (`widgets.png` 24/48, 30, 24, 24).
            if let Some(wr) = widgets_sprite {
                blit_sub(
                    batch,
                    wr,
                    WIDGETS_TEX_W,
                    WIDGETS_TEX_H,
                    bx,
                    by,
                    bw,
                    bh,
                    if hov { 48.0 } else { 24.0 },
                    30.0,
                    24.0,
                    24.0,
                    if hov { u32::MAX } else { accent },
                );
            }
        }

        // 5b. LinkedPageButtons (chapter jump buttons like "Amber, Eggs & Totems").
        let page_links: Vec<LinkData> = state
            .page_data
            .as_ref()
            .map(|p| {
                p.linked_page_buttons
                    .iter()
                    .filter(|b| b.page == cur_page)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        for link in &page_links {
            let (bx, by, bw, bh) = link_button_rect(&self.gui.atlas, k, l, link);
            let hov = hover(bx, by, bw, bh);
            let border = if hov {
                rgba(0xFF, 0xD8, 0x6B, 255)
            } else {
                accent
            };
            let bg = if hov {
                rgba(0x52, 0x3A, 0x1F, 240)
            } else {
                rgba(0x36, 0x26, 0x15, 225)
            };
            batch.fill(&self.gui.atlas, bx, by, bw, bh, border);
            batch.fill(&self.gui.atlas, bx + 1.0, by + 1.0, bw - 2.0, bh - 2.0, bg);
            let label = horizon_client::lang::get(&link.text);
            let tw = HudBatch::text_width(&self.gui.atlas, &label);
            let tx = bx + ((bw - tw) * 0.5).max(4.0);
            batch.text(
                &self.gui.atlas,
                &label,
                tx,
                by + 5.0,
                if hov {
                    rgba(0xFF, 0xEB, 0x99, 255)
                } else {
                    u32::MAX
                },
                true,
            );
        }

        // 6. Recipes (`widgets.png` crafting frame 0, 88, 116, 53 + live recipe items).
        let recipes: Vec<RecipeData> = state
            .page_data
            .as_ref()
            .map(|p| {
                p.recipes
                    .iter()
                    .filter(|r| r.page == cur_page)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        for rec in &recipes {
            let rx = k + rec.x;
            let ry = l + rec.y;
            let s = rec.scale;
            if let Some(wr) = widgets_sprite {
                blit_sub(
                    batch,
                    wr,
                    WIDGETS_TEX_W,
                    WIDGETS_TEX_H,
                    rx,
                    ry,
                    116.0 * s,
                    53.0 * s,
                    0.0,
                    88.0,
                    116.0,
                    53.0,
                    u32::MAX,
                );
            }
            self.draw_citadel_recipe(batch, rec, k, l);
        }

        // 7. Standalone ItemRenders.
        let item_renders: Vec<ItemRenderData> = state
            .page_data
            .as_ref()
            .map(|p| {
                p.item_renders
                    .iter()
                    .filter(|r| r.page == cur_page)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        for item in &item_renders {
            let ix = k + item.x * item.scale;
            let iy = l + item.y * item.scale;
            let start = batch.vertices.len();
            self.draw_item_model(batch, &ItemStack::new(&item.item, 1), ix, iy);
            scale_vertices_around(batch, start, ix, iy, item.scale);
        }

        // 7b. Page Illustrations (`images` / Alex's Caves `image` & `entity_box` border widgets).
        let images: Vec<ImageData> = state
            .page_data
            .as_ref()
            .map(|p| {
                p.images
                    .iter()
                    .filter(|img| img.page == cur_page)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        for img in &images {
            let atlas_key = if let Some((ns, rest)) = img.texture.split_once(':') {
                let rel = rest
                    .strip_prefix("textures/")
                    .unwrap_or(rest)
                    .strip_suffix(".png")
                    .unwrap_or(rest);
                format!("{ns}:{rel}")
            } else {
                img.texture
                    .strip_prefix("textures/")
                    .unwrap_or(&img.texture)
                    .strip_suffix(".png")
                    .unwrap_or(&img.texture)
                    .to_owned()
            };
            if let Some(sr) = self.gui.atlas.sprites.get(&atlas_key).copied() {
                let dx = k + img.x;
                let dy = l + img.y;
                let dw = if img.width > 0.0 {
                    img.width * img.scale
                } else {
                    sr.w as f32 * img.scale
                };
                let dh = if img.height > 0.0 {
                    img.height * img.scale
                } else {
                    sr.h as f32 * img.scale
                };
                if img.tex_w > 0.0 && img.tex_h > 0.0 {
                    blit_sub(
                        batch,
                        sr,
                        img.tex_w,
                        img.tex_h,
                        dx,
                        dy,
                        dw,
                        dh,
                        img.u,
                        img.v,
                        img.width.max(1.0),
                        img.height.max(1.0),
                        u32::MAX,
                    );
                } else {
                    batch.rect_uv(dx, dy, dw, dh, sr, u32::MAX);
                }
            }
        }

        // 8. Large 3D EntityRenders (Grizzly Bear, Roadrunner, Crow on their chapter pages!).
        let entity_renders: Vec<EntityRenderData> = state
            .page_data
            .as_ref()
            .map(|p| {
                p.entity_renders
                    .iter()
                    .filter(|e| e.page == cur_page)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        for ent in &entity_renders {
            let ex = k + ent.x;
            let ey = l + ent.y;
            let half = 72.0 * ent.scale;
            self.draw_citadel_book_entity(
                batch,
                &mut state.preview_mobs,
                &ent.entity,
                ex,
                ey,
                30.0 * ent.scale,
                ent.rot_x,
                ent.rot_y,
                ent.rot_z,
                ent.follow_cursor,
                [ex - half, ey - half * 1.4, ex + half, ey + half * 0.6],
            );
        }

        // 8b. Archie's Dinosaurs live Stamps / Badges banner (root overview or per-species progress).
        if state.namespace == "ec_ad" {
            let entry = state.entry_name();
            let banner = if matches!(
                entry,
                "therimoss"
                    | "lushsaur"
                    | "obsidiceratops"
                    | "coralosaur"
                    | "chorusoatl"
                    | "sculkraptor"
                    | "sculksaur"
            ) {
                let req = if entry == "sculksaur" { 2 } else { 3 };
                let got = self.ec_ad_species_stamp_count(entry);
                let spot = if self.ec_ad_has_stamp(&format!("spot_{entry}")) {
                    "[x]"
                } else {
                    "[ ]"
                };
                let kill = if self.ec_ad_has_stamp(&format!("kill_{entry}")) {
                    "[x]"
                } else {
                    "[ ]"
                };
                if entry == "sculksaur" {
                    format!("Stamps {got}/{req}: {spot} Spot  {kill} Kill")
                } else {
                    let tame = if self.ec_ad_has_stamp(&format!("tame_{entry}")) {
                        "[x]"
                    } else {
                        "[ ]"
                    };
                    format!("Stamps {got}/{req}: {spot} Spot  {tame} Tame  {kill} Kill")
                }
            } else {
                let total: usize = [
                    "therimoss",
                    "lushsaur",
                    "obsidiceratops",
                    "coralosaur",
                    "chorusoatl",
                    "sculkraptor",
                    "sculksaur",
                ]
                .into_iter()
                .map(|sp| self.ec_ad_species_stamp_count(sp))
                .sum();
                format!("Dinosaur Stamps: {total}/20")
            };
            let bw = HudBatch::text_width(&self.gui.atlas, &banner);
            let bx = k + (X_SIZE - bw) * 0.5;
            let by = l + Y_SIZE - 26.0;
            batch.fill(
                &self.gui.atlas,
                bx - 6.0,
                by - 3.0,
                bw + 12.0,
                14.0,
                rgba(0x28, 0x1E, 0x12, 210),
            );
            batch.text(
                &self.gui.atlas,
                &banner,
                bx,
                by,
                rgba(0xFF, 0xD8, 0x6B, 255),
                true,
            );
        }

        // 8c. 3D-shaded animated page-turn curl mesh (`PageCurlMesh` parity).
        if let Some(start) = state.page_curl_start {
            let elapsed = start.elapsed().as_secs_f32();
            const CURL_DURATION: f32 = 0.32;
            if elapsed >= CURL_DURATION {
                state.page_curl_start = None;
            } else {
                let raw = (elapsed / CURL_DURATION).clamp(0.0, 1.0);
                // Smooth cubic ease-in-out sweep across the open spread.
                let t = raw * raw * (3.0 - 2.0 * raw);
                let progress = if state.page_curl_forward { 1.0 - t } else { t };
                let page_left = k + 12.0;
                let page_w = X_SIZE - 24.0;
                let page_top = l + 10.0;
                let page_h = 186.0;
                let fold_x = page_left + progress * page_w;
                let arc = (std::f32::consts::PI * progress).sin();
                let curl_w = (26.0 + 38.0 * arc).min(page_w * 0.45);
                // Soft drop shadow cast underneath the turning sheet.
                let shadow_w = 14.0 * arc;
                if shadow_w > 1.0 {
                    let sx = if state.page_curl_forward {
                        fold_x - shadow_w
                    } else {
                        fold_x
                    };
                    batch.fill(
                        &self.gui.atlas,
                        sx,
                        page_top,
                        shadow_w,
                        page_h,
                        rgba(0x18, 0x10, 0x08, (110.0 * arc) as u8),
                    );
                }
                // Multi-strip curved turning parchment sheet with cylindrical lighting.
                const STRIPS: usize = 10;
                for i in 0..STRIPS {
                    let u0 = i as f32 / STRIPS as f32;
                    let u1 = (i + 1) as f32 / STRIPS as f32;
                    let mid = (u0 + u1) * 0.5;
                    let angle = mid * std::f32::consts::PI;
                    let shade = 0.72 + 0.28 * angle.sin();
                    let lift = angle.sin() * 6.0 * arc;
                    let x0 = if state.page_curl_forward {
                        fold_x + u0 * curl_w
                    } else {
                        fold_x - u1 * curl_w
                    };
                    let sw = (u1 - u0) * curl_w;
                    let r = (248.0 * shade) as u8;
                    let g = (238.0 * shade) as u8;
                    let b = (214.0 * shade) as u8;
                    batch.fill(
                        &self.gui.atlas,
                        x0,
                        page_top - lift * 0.5,
                        sw + 0.5,
                        page_h + lift,
                        rgba(r, g, b, (225.0 * (0.4 + 0.6 * arc)) as u8),
                    );
                }
                // Crisp fold crease highlight along the curled edge.
                batch.fill(
                    &self.gui.atlas,
                    fold_x - 1.0,
                    page_top,
                    2.0,
                    page_h,
                    rgba(0xFF, 0xFA, 0xEE, (180.0 * arc) as u8),
                );
            }
        }

        // 9. Entity tooltip on hover (drawn last on top of everything).
        if let Some(tip) = tooltip {
            let tw = HudBatch::text_width(&self.gui.atlas, &tip);
            let tx = (mx + 10.0).min(k + X_SIZE - tw - 8.0).max(k + 4.0);
            let ty = (my - 14.0).max(l + 4.0);
            let bg = rgba(0x10, 0x00, 0x10, 240);
            let border = rgba(0x50, 0x00, 0xFF, 220);
            batch.fill(&self.gui.atlas, tx - 4.0, ty - 4.0, tw + 8.0, 16.0, border);
            batch.fill(&self.gui.atlas, tx - 3.0, ty - 3.0, tw + 6.0, 14.0, bg);
            batch.text(&self.gui.atlas, &tip, tx, ty, u32::MAX, true);
        }

        if (book_scale - 1.0).abs() > 1e-4 {
            scale_vertices_around(batch, book_start, k, l, book_scale);
        }
    }

    /// Handles clicks inside Citadel's `GuiBasicBook`.
    pub(crate) fn click_citadel_book(&mut self, size: [u32; 2]) {
        let b = HudBatch::new(size, self.settings.gui_scale_inputs());
        let (k, l, book_scale) = book_layout(b.width, b.height);
        let (cx, cy) = self.cursor;
        let mx = k + (cx - k) / book_scale;
        let my = l + (cy - l) / book_scale;
        let inside =
            |x: f32, y: f32, bw: f32, bh: f32| mx >= x && my >= y && mx < x + bw && my < y + bh;

        if inside(k + X_SIZE - 22.0, l + 5.0, 16.0, 16.0) {
            self.audio
                .play("minecraft:ui.button.click", None, 0.25, 1.0);
            self.close_book();
            return;
        }

        let mut action_turn: Option<bool> = None;
        let mut action_nav: Option<String> = None;

        if let Some(crate::game::books::BookScreen::AnimalDictionary(state)) = self.book.as_ref() {
            let has_parent = state
                .page_data
                .as_ref()
                .is_some_and(|p| !p.parent.is_empty());
            if (state.page > 0 || has_parent) && inside(k + 10.0, l + 180.0, 23.0, 13.0) {
                action_turn = Some(false);
            } else if state.page < state.max_pages && inside(k + 365.0, l + 180.0, 23.0, 13.0) {
                action_turn = Some(true);
            } else {
                for link in &state.active_entity_links {
                    if link.page != state.page {
                        continue;
                    }
                    let bx = k + link.x - 12.0;
                    let by = l + link.y;
                    let sz = 24.0 * link.scale;
                    if inside(bx, by, sz, sz) {
                        action_nav = Some(link.linked_page.clone());
                        break;
                    }
                }
                if action_nav.is_none()
                    && let Some(page_data) = state.page_data.as_ref()
                {
                    for link in &page_data.linked_page_buttons {
                        if link.page != state.page {
                            continue;
                        }
                        let (bx, by, bw, bh) = link_button_rect(&self.gui.atlas, k, l, link);
                        if inside(bx, by, bw, bh) {
                            action_nav = Some(link.linked_page.clone());
                            break;
                        }
                    }
                }
            }
        }

        if let Some(forward) = action_turn {
            if let Some(crate::game::books::BookScreen::AnimalDictionary(state)) =
                self.book.as_mut()
                && state.turn_page(forward)
            {
                self.audio
                    .play("minecraft:item.book.page_turn", None, 1.0, 1.0);
            }
        } else if let Some(target) = action_nav {
            if let Some(crate::game::books::BookScreen::AnimalDictionary(state)) =
                self.book.as_mut()
            {
                state.navigate_to(&target);
            }
            self.audio
                .play("minecraft:item.book.page_turn", None, 1.0, 1.0);
        }
    }

    /// Renders a live crafting recipe (`GuiBasicBook.renderRecipe`) from Horizon's recipe registry.
    fn draw_citadel_recipe(&self, batch: &mut HudBatch, data: &RecipeData, k: f32, l: f32) {
        let recipes = self.res.recipes();
        let needle = data.recipe.as_str();
        let short = needle.trim_start_matches("minecraft:");
        let found = recipes
            .crafting
            .iter()
            .find(|(id, _)| id == needle || id == short);

        let tick = (self.world.game_time.max(0) / 20) as usize;
        let mut grid: [Option<String>; 9] = Default::default();
        let mut result_id: Option<String> = None;

        if let Some((_, recipe)) = found {
            match recipe {
                Recipe::Shaped {
                    width,
                    height,
                    cells,
                    result,
                } => {
                    for r in 0..(*height).min(3) {
                        for c in 0..(*width).min(3) {
                            if let Some(Some(ing)) = cells.get(r * *width + c)
                                && !ing.items.is_empty()
                            {
                                let mut sorted: Vec<&str> =
                                    ing.items.iter().map(String::as_str).collect();
                                sorted.sort_unstable();
                                grid[r * 3 + c] = Some(sorted[tick % sorted.len()].to_owned());
                            }
                        }
                    }
                    result_id = result.item.as_ref().map(|s| s.to_string());
                }
                Recipe::Shapeless {
                    ingredients,
                    result,
                } => {
                    for (i, ing) in ingredients.iter().take(9).enumerate() {
                        if !ing.items.is_empty() {
                            let mut sorted: Vec<&str> =
                                ing.items.iter().map(String::as_str).collect();
                            sorted.sort_unstable();
                            grid[i] = Some(sorted[tick % sorted.len()].to_owned());
                        }
                    }
                    result_id = result.item.as_ref().map(|s| s.to_string());
                }
                Recipe::Special(_) | Recipe::Mod(_) => {}
            }
        } else if needle == "alexsmobs:roadrunner_boots" {
            let fallback: [Option<&str>; 9] = [
                Some("alexsmobs:roadrunner_feather"),
                None,
                Some("alexsmobs:roadrunner_feather"),
                Some("alexsmobs:roadrunner_feather"),
                Some("minecraft:leather_boots"),
                Some("alexsmobs:roadrunner_feather"),
                Some("minecraft:chiseled_sandstone"),
                None,
                Some("minecraft:chiseled_sandstone"),
            ];
            for (i, slot) in fallback.iter().enumerate() {
                grid[i] = slot.map(str::to_owned);
            }
            result_id = Some("alexsmobs:roadrunner_boots".to_owned());
        }

        let s = data.scale;
        for (i, slot) in grid.iter().enumerate() {
            if let Some(id) = slot {
                let ix = k + data.x + ((i % 3) as f32) * 20.0 * s;
                let iy = l + data.y + ((i / 3) as f32) * 20.0 * s;
                let start = batch.vertices.len();
                self.draw_item_model(batch, &ItemStack::new(id, 1), ix, iy);
                scale_vertices_around(batch, start, ix, iy, s);
            }
        }
        if let Some(out) = result_id {
            let fin_scale = s * 1.5;
            let ox = k + data.x + 70.0 * fin_scale;
            let oy = l + data.y + 10.0 * fin_scale;
            let start = batch.vertices.len();
            self.draw_item_model(batch, &ItemStack::new(&out, 1), ox, oy);
            scale_vertices_around(batch, start, ox, oy, fin_scale);
        }
    }

    /// Exact port of Citadel's `GuiBasicBook.drawEntityOnScreen` rendering a live 3D `Mob`
    /// onto the book page with Citadel's `(rot_x, rot_y, rot_z)` orientation and `ENTITY_IN_UI` lighting.
    #[allow(clippy::too_many_arguments)]
    fn draw_citadel_book_entity(
        &self,
        batch: &mut HudBatch,
        cache: &mut HashMap<String, Mob>,
        entity_id: &str,
        pos_x: f32,
        pos_y: f32,
        scale: f32,
        rot_x: f32,
        rot_y: f32,
        rot_z: f32,
        follow_cursor: bool,
        clip_rect: [f32; 4],
    ) {
        let types = self.res.mob_types();
        let Some(ty) = types.get(entity_id) else {
            return;
        };
        let mob = cache.entry(entity_id.to_owned()).or_insert_with(|| {
            // Use a dedicated high id so preview entities never collide with world mob AnimProgress.
            let mut m = Mob::new_remote(u32::MAX - 100, ty.clone(), Position::ZERO, 0.0);
            m.on_ground = true;
            m
        });
        mob.age = self.world.game_time.max(0) as u32;
        mob.previous = mob.position;
        mob.extra.model_scale = 0.0;

        let (f, f1) = if follow_cursor {
            let (mx, my) = self.cursor;
            (((pos_x - mx) / 40.0).atan(), ((pos_y - my) / 40.0).atan())
        } else {
            (0.0, 0.0)
        };
        let set_y = f * 20.0;
        let set_x = f1 * 20.0;
        mob.body_yaw = set_y;
        mob.previous_body_yaw = set_y;
        mob.head_yaw = set_y;
        mob.previous_head_yaw = set_y;
        mob.head_pitch = set_x;
        mob.previous_head_pitch = set_x;

        let mut verts: Vec<Vertex> = Vec::with_capacity(256);
        self.gui_entity_geometry(mob, &mut verts);
        if verts.is_empty() {
            return;
        }

        // Exact Citadel matrix order (`GuiBasicBook.java:152-164`):
        // T(posX, posY, 0) * S(scale, scale, -scale) * Rz(180°) * Rx(f1*20°) * Rx(-rot_x) * Ry(rot_y) * Rz(rot_z)
        let gui = Mat4::from_translation(Vec3::new(pos_x, pos_y, 0.0))
            * Mat4::from_scale(Vec3::new(scale, scale, -scale))
            * Mat4::from_rotation_z(std::f32::consts::PI)
            * Mat4::from_rotation_x((f1 * 20.0).to_radians())
            * Mat4::from_rotation_x((-rot_x).to_radians())
            * Mat4::from_rotation_y(rot_y.to_radians())
            * Mat4::from_rotation_z(rot_z.to_radians());

        let mut quads: Vec<(f32, [[f32; 3]; 4], [[f32; 2]; 4], u32, usize)> =
            Vec::with_capacity(verts.len() / 4);
        for (order, q) in verts.as_chunks::<4>().0.iter().enumerate() {
            let p: [Vec3; 4] =
                std::array::from_fn(|i| gui.transform_point3(Vec3::from_array(q[i].pos)));
            let n = (p[1] - p[0]).cross(p[2] - p[0]);
            let back = n.z >= 0.0;
            if back && horizon_client::mesher::culls_back(q[0].normal) {
                continue;
            }
            let outward = -n.normalize_or_zero();
            let two_sided = matches!(q[0].normal[3], -128 | -127);
            let shade = super::perspective::entity_in_ui_shade(if back && two_sided {
                -outward
            } else {
                outward
            });
            let c = q[0].color;
            let ch = |shift: u32| ((((c >> shift) & 255) as f32 * shade) as u32) << shift;
            let color = (c & 0xFF00_0000) | ch(0) | ch(8) | ch(16);
            let depth = p.iter().map(|v| v.z).sum::<f32>() / 4.0;
            quads.push((
                depth,
                p.map(|v| v.to_array()),
                std::array::from_fn(|i| q[i].uv),
                color,
                order,
            ));
        }
        quads.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.4.cmp(&b.4)));

        let start = batch.vertices.len();
        for &(_, p, uv, color, _) in &quads {
            batch.quad_3d(p, uv, color);
        }
        let end = batch.vertices.len();
        batch.depth_glint_since(start, end, clip_rect);
    }
}
