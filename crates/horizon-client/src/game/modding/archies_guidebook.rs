//! Official PC `GuidebookScreen` (`GuideBookItem`) port for Archie's Dinosaurs (`ec_ad:dinosaur_guidebook`).
//!
//! Renders the mod's native 576×320 illustrated book directly from
//! `assets/ec_ad/guidebook/<lang>.xml` and `assets/ec_ad/textures/gui/guidebook/**`:
//! - `Viewport2D(576, 320, 0.75)` responsive scaling and centering
//! - Right-side 8 category tabs (`markers/{off,on}`) with hover slide
//! - Left-side per-category sub-page tabs (`categories/<id>/markers/{off,on}`)
//! - Bottom 3 bookmarks: Badges (`BadgesPage`), Config (`ec_ad.config.book`), Credits
//! - Interactive `BadgesPage` with all 27 advancement stamps (`badges/stamps/{on,off}`) and tooltips
//! - `<container hover-animation="scale" popup="...">`, `<image>`, rich `<label>` (`<b>`, `<u>`,
//!   `<color>`, `<keybind>`, `<br/>`, `<a>`)
//! - `PopupManager` scrim + animated scale + `RecipeViewer` (101×51 3×3 crafting grid + tooltips)
//! - `NavigationArrows` (`arrows/{off,on}`), keyboard navigation, and Android touch close support.

use super::Game;
use horizon_client::{
    crafting::Recipe,
    hud::{HudAtlas, HudBatch, Rect, rgba},
    items::ItemStack,
    text::{Style, Text},
    ui,
};
use std::collections::HashMap;
use std::path::Path;
use std::time::Instant;

pub(crate) const BOOK_W: f32 = 576.0;
pub(crate) const BOOK_H: f32 = 320.0;
const SCALE_FACTOR: f32 = 0.75;
const DEFAULT_TEXT_COLOR: u32 = 0x573D19;

const EMBEDDED_DE_DE_XML: &str =
    include_str!("../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/guidebook/de_de.xml");
const EMBEDDED_EN_US_XML: &str =
    include_str!("../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/guidebook/en_us.xml");
const EMBEDDED_ES_ES_XML: &str =
    include_str!("../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/guidebook/es_es.xml");
const EMBEDDED_ES_MX_XML: &str =
    include_str!("../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/guidebook/es_mx.xml");
const EMBEDDED_FR_FR_XML: &str =
    include_str!("../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/guidebook/fr_fr.xml");
const EMBEDDED_JA_JP_XML: &str =
    include_str!("../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/guidebook/ja_jp.xml");
const EMBEDDED_KO_KR_XML: &str =
    include_str!("../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/guidebook/ko_kr.xml");
const EMBEDDED_PL_PL_XML: &str =
    include_str!("../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/guidebook/pl_pl.xml");
const EMBEDDED_PT_BR_XML: &str =
    include_str!("../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/guidebook/pt_br.xml");
const EMBEDDED_PT_PT_XML: &str =
    include_str!("../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/guidebook/pt_pt.xml");
const EMBEDDED_RU_RU_XML: &str =
    include_str!("../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/guidebook/ru_ru.xml");
const EMBEDDED_UK_UA_XML: &str =
    include_str!("../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/guidebook/uk_ua.xml");
const EMBEDDED_VI_VN_XML: &str =
    include_str!("../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/guidebook/vi_vn.xml");
const EMBEDDED_ZH_CN_XML: &str =
    include_str!("../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/guidebook/zh_cn.xml");
const EMBEDDED_ZH_TW_XML: &str =
    include_str!("../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/guidebook/zh_tw.xml");

const PAGE_CURL_DURATION_SEC: f32 = 0.28;

#[derive(Clone, Debug)]
struct PageCurlAnim {
    /// `true` = turning forward (right-to-left sweep), `false` = turning backward (left-to-right).
    forward: bool,
    /// Normalized animation progress `0.0..=1.0`.
    progress: f32,
    /// Previous spread's category/badges background sprite for curling reveal.
    prev_bg: Option<String>,
    /// Previous spread's foreground page sprite for curling reveal.
    prev_page: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct GuidebookViewport {
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) scale: f32,
}

impl GuidebookViewport {
    /// Mirrors `Viewport2D(576, 320, 0.75)` from the official PC Java mod.
    pub(crate) fn compute(win_w: f32, win_h: f32) -> Self {
        let base_w = BOOK_W * SCALE_FACTOR; // 432.0
        let base_h = BOOK_H * SCALE_FACTOR; // 240.0
        let fit = if win_w < base_w || win_h < base_h {
            (win_w / base_w).min(win_h / base_h).max(0.25)
        } else {
            1.0
        };
        let scale = fit * SCALE_FACTOR;
        let x = ((win_w - BOOK_W * scale) * 0.5).floor();
        let y = ((win_h - BOOK_H * scale) * 0.5).floor();
        Self { x, y, scale }
    }

    pub(crate) fn to_book(&self, sx: f32, sy: f32) -> (f32, f32) {
        ((sx - self.x) / self.scale, (sy - self.y) / self.scale)
    }

    pub(crate) fn to_screen(&self, bx: f32, by: f32) -> (f32, f32) {
        (self.x + bx * self.scale, self.y + by * self.scale)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TextAlign {
    Left,
    Center,
    Right,
}

#[derive(Clone, Debug)]
pub(crate) enum InlineSegment {
    Text {
        text: String,
        color: Option<u32>,
        bold: bool,
        underline: bool,
        href: Option<String>,
    },
    Keybind {
        id: String,
        color: Option<u32>,
        bold: bool,
        underline: bool,
    },
    LineBreak,
}

#[derive(Clone, Debug)]
pub(crate) struct LabelNode {
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) w: Option<f32>,
    pub(crate) color: u32,
    pub(crate) align: TextAlign,
    pub(crate) scale: f32,
    pub(crate) segments: Vec<InlineSegment>,
}

#[derive(Clone, Debug)]
pub(crate) struct ImageNode {
    pub(crate) src: String,
    pub(crate) absolute: bool,
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) w: Option<f32>,
    pub(crate) h: Option<f32>,
    pub(crate) src_x: Option<f32>,
    pub(crate) src_y: Option<f32>,
    pub(crate) tex_w: f32,
    pub(crate) tex_h: f32,
}

#[derive(Clone, Debug)]
pub(crate) struct RecipeNode {
    pub(crate) item: String,
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) labels: Vec<LabelNode>,
}

#[derive(Clone, Debug)]
pub(crate) struct ContainerNode {
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) w: f32,
    pub(crate) h: f32,
    pub(crate) popup: Option<String>,
    pub(crate) hover_scale: bool,
    pub(crate) children: Vec<BookElement>,
    pub(crate) popup_content: Vec<BookElement>,
}

#[derive(Clone, Debug)]
pub(crate) enum BookElement {
    Container(ContainerNode),
    Image(ImageNode),
    Label(LabelNode),
    Recipe(RecipeNode),
}

#[derive(Clone, Debug)]
pub(crate) struct PageData {
    pub(crate) src: String,
    pub(crate) elements: Vec<BookElement>,
}

#[derive(Clone, Debug)]
pub(crate) struct CategoryData {
    pub(crate) id: String,
    pub(crate) no_markers: bool,
    pub(crate) pages: Vec<PageData>,
}

#[derive(Clone, Debug)]
pub(crate) struct GuidebookData {
    pub(crate) badges_src: String,
    pub(crate) categories: Vec<CategoryData>,
}

#[derive(Clone, Debug)]
pub(crate) struct OpenPopup {
    pub(crate) category_id: String,
    pub(crate) popup_src: String,
    pub(crate) content: Vec<BookElement>,
    pub(crate) opened_at: Instant,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct StampSpec {
    pub(crate) species: &'static str,
    pub(crate) kind: &'static str,
    pub(crate) x: f32,
    pub(crate) y: f32,
}

impl StampSpec {
    pub(crate) fn stamp_key(self) -> String {
        format!("{}_{}", self.kind, self.species)
    }

    pub(crate) fn title_key(self) -> String {
        format!("advancement.{}_{}.title", self.kind, self.species)
    }

    pub(crate) fn desc_key(self) -> String {
        format!("advancement.{}_{}.desc", self.kind, self.species)
    }
}

/// All 27 interactive stamp positions from official PC `BadgesPage.java` (36×35 each, dx=38).
pub(crate) const BADGE_STAMPS: [StampSpec; 27] = [
    // Left page (x = 115)
    StampSpec {
        species: "lushsaur",
        kind: "spot",
        x: 115.0,
        y: 115.0,
    },
    StampSpec {
        species: "lushsaur",
        kind: "kill",
        x: 153.0,
        y: 115.0,
    },
    StampSpec {
        species: "lushsaur",
        kind: "tame",
        x: 191.0,
        y: 115.0,
    },
    StampSpec {
        species: "lushsaur",
        kind: "master",
        x: 229.0,
        y: 115.0,
    },
    StampSpec {
        species: "therimoss",
        kind: "spot",
        x: 115.0,
        y: 175.0,
    },
    StampSpec {
        species: "therimoss",
        kind: "kill",
        x: 153.0,
        y: 175.0,
    },
    StampSpec {
        species: "therimoss",
        kind: "tame",
        x: 191.0,
        y: 175.0,
    },
    StampSpec {
        species: "therimoss",
        kind: "master",
        x: 229.0,
        y: 175.0,
    },
    StampSpec {
        species: "coralosaur",
        kind: "spot",
        x: 115.0,
        y: 235.0,
    },
    StampSpec {
        species: "coralosaur",
        kind: "kill",
        x: 153.0,
        y: 235.0,
    },
    StampSpec {
        species: "coralosaur",
        kind: "tame",
        x: 191.0,
        y: 235.0,
    },
    StampSpec {
        species: "coralosaur",
        kind: "master",
        x: 229.0,
        y: 235.0,
    },
    // Right page (x = 367)
    StampSpec {
        species: "obsidiceratops",
        kind: "spot",
        x: 367.0,
        y: 55.0,
    },
    StampSpec {
        species: "obsidiceratops",
        kind: "kill",
        x: 405.0,
        y: 55.0,
    },
    StampSpec {
        species: "obsidiceratops",
        kind: "tame",
        x: 443.0,
        y: 55.0,
    },
    StampSpec {
        species: "obsidiceratops",
        kind: "master",
        x: 481.0,
        y: 55.0,
    },
    StampSpec {
        species: "sculkraptor",
        kind: "spot",
        x: 367.0,
        y: 115.0,
    },
    StampSpec {
        species: "sculkraptor",
        kind: "kill",
        x: 405.0,
        y: 115.0,
    },
    StampSpec {
        species: "sculkraptor",
        kind: "tame",
        x: 443.0,
        y: 115.0,
    },
    StampSpec {
        species: "sculkraptor",
        kind: "master",
        x: 481.0,
        y: 115.0,
    },
    StampSpec {
        species: "chorusoatl",
        kind: "spot",
        x: 367.0,
        y: 175.0,
    },
    StampSpec {
        species: "chorusoatl",
        kind: "kill",
        x: 405.0,
        y: 175.0,
    },
    StampSpec {
        species: "chorusoatl",
        kind: "tame",
        x: 443.0,
        y: 175.0,
    },
    StampSpec {
        species: "chorusoatl",
        kind: "master",
        x: 481.0,
        y: 175.0,
    },
    StampSpec {
        species: "sculksaur",
        kind: "spot",
        x: 367.0,
        y: 235.0,
    },
    StampSpec {
        species: "sculksaur",
        kind: "kill",
        x: 405.0,
        y: 235.0,
    },
    StampSpec {
        species: "sculksaur",
        kind: "master",
        x: 443.0,
        y: 235.0,
    },
];

pub(crate) struct ArchiesGuidebookState {
    pub(crate) data: GuidebookData,
    /// Flat spread index across all categories and pages.
    pub(crate) spread: usize,
    /// When true, displays `BadgesPage` (the stamps/achievements spread).
    pub(crate) on_badges: bool,
    /// Active popup overlay (from clicking a `<container popup="...">`).
    pub(crate) popup: Option<OpenPopup>,
    /// Selected stamp on touch devices so tapping shows its description.
    pub(crate) tapped_stamp: Option<usize>,
    /// Smooth hover animations (0.0..=1.0).
    cat_hover: [f32; 8],
    sub_hover: [f32; 6],
    container_hover: HashMap<usize, f32>,
    /// Active `PageCurlMesh`-style animated page-turn transition.
    curl: Option<PageCurlAnim>,
    last_frame: Instant,
}

impl ArchiesGuidebookState {
    pub(crate) fn open(resources: &Path, lang: &str, entry: &str) -> Self {
        let data = load_guidebook_data(resources, lang);
        let mut state = Self {
            data,
            spread: 0,
            on_badges: false,
            popup: None,
            tapped_stamp: None,
            cat_hover: [0.0; 8],
            sub_hover: [0.0; 6],
            container_hover: HashMap::new(),
            curl: None,
            last_frame: Instant::now(),
        };
        if entry == "badges" {
            state.on_badges = true;
        } else if !entry.is_empty() && entry != "root" && entry != "introduction" {
            state.jump_to_category(entry, 0);
            state.curl = None;
        }
        state
    }

    fn current_spread_sprites(&self) -> (Option<String>, Option<String>) {
        if self.on_badges {
            return (
                Some("ec_ad:gui/guidebook/badges/background".to_owned()),
                Some(format!(
                    "ec_ad:gui/guidebook/badges/{}",
                    self.data.badges_src
                )),
            );
        }
        if let Some((ci, pi)) = self.spread_location(self.spread)
            && let Some(cat) = self.data.categories.get(ci)
            && let Some(page) = cat.pages.get(pi)
        {
            return (
                Some(format!("ec_ad:gui/guidebook/categories/{}/background", cat.id)),
                Some(format!(
                    "ec_ad:gui/guidebook/categories/{}/{}",
                    cat.id, page.src
                )),
            );
        }
        (None, None)
    }

    fn trigger_page_curl(&mut self, forward: bool, prev_bg: Option<String>, prev_page: Option<String>) {
        self.curl = Some(PageCurlAnim {
            forward,
            progress: 0.0,
            prev_bg,
            prev_page,
        });
    }

    pub(crate) fn total_spreads(&self) -> usize {
        self.data.categories.iter().map(|c| c.pages.len()).sum()
    }

    /// Resolves flat `spread` into `(category_index, page_index)`.
    pub(crate) fn spread_location(&self, spread: usize) -> Option<(usize, usize)> {
        let mut rem = spread;
        for (ci, cat) in self.data.categories.iter().enumerate() {
            if rem < cat.pages.len() {
                return Some((ci, rem));
            }
            rem -= cat.pages.len();
        }
        None
    }

    pub(crate) fn current_category_id(&self) -> &str {
        if self.on_badges {
            return "badges";
        }
        self.spread_location(self.spread)
            .and_then(|(ci, _)| self.data.categories.get(ci))
            .map(|c| c.id.as_str())
            .unwrap_or("introduction")
    }

    pub(crate) fn jump_to_category(&mut self, cat_id: &str, page_idx: usize) -> bool {
        let mut offset = 0;
        for cat in &self.data.categories {
            if cat.id == cat_id {
                let target = offset + page_idx.min(cat.pages.len().saturating_sub(1));
                let changed = self.on_badges || self.spread != target;
                let (prev_bg, prev_page) = self.current_spread_sprites();
                let forward = self.on_badges || target >= self.spread;
                self.on_badges = false;
                self.popup = None;
                self.tapped_stamp = None;
                self.spread = target;
                self.container_hover.clear();
                if changed {
                    self.trigger_page_curl(forward, prev_bg, prev_page);
                }
                return changed;
            }
            offset += cat.pages.len();
        }
        false
    }

    pub(crate) fn jump_to_category_index(&mut self, cat_index: usize, page_idx: usize) -> bool {
        if let Some(cat) = self.data.categories.get(cat_index) {
            let id = cat.id.clone();
            return self.jump_to_category(&id, page_idx);
        }
        false
    }

    pub(crate) fn has_prev(&self) -> bool {
        !self.on_badges && self.spread > 0
    }

    pub(crate) fn has_next(&self) -> bool {
        self.on_badges || self.spread + 1 < self.total_spreads()
    }

    pub(crate) fn toggle_badges(&mut self) {
        let (prev_bg, prev_page) = self.current_spread_sprites();
        let forward = !self.on_badges;
        self.on_badges = !self.on_badges;
        self.tapped_stamp = None;
        self.popup = None;
        self.trigger_page_curl(forward, prev_bg, prev_page);
    }

    pub(crate) fn turn_page(&mut self, forward: bool) -> bool {
        let (prev_bg, prev_page) = self.current_spread_sprites();
        self.popup = None;
        self.tapped_stamp = None;
        if self.on_badges {
            if forward {
                self.on_badges = false;
                self.trigger_page_curl(true, prev_bg, prev_page);
                return true;
            }
            return false;
        }
        if forward {
            if self.spread + 1 < self.total_spreads() {
                self.spread += 1;
                self.container_hover.clear();
                self.trigger_page_curl(true, prev_bg, prev_page);
                return true;
            }
        } else if self.spread > 0 {
            self.spread -= 1;
            self.container_hover.clear();
            self.trigger_page_curl(false, prev_bg, prev_page);
            return true;
        }
        false
    }
}

fn embedded_guidebook_xml(code: &str) -> Option<&'static str> {
    match code {
        "de_de" => Some(EMBEDDED_DE_DE_XML),
        "en_us" => Some(EMBEDDED_EN_US_XML),
        "es_es" => Some(EMBEDDED_ES_ES_XML),
        "es_mx" => Some(EMBEDDED_ES_MX_XML),
        "fr_fr" => Some(EMBEDDED_FR_FR_XML),
        "ja_jp" => Some(EMBEDDED_JA_JP_XML),
        "ko_kr" => Some(EMBEDDED_KO_KR_XML),
        "pl_pl" => Some(EMBEDDED_PL_PL_XML),
        "pt_br" => Some(EMBEDDED_PT_BR_XML),
        "pt_pt" => Some(EMBEDDED_PT_PT_XML),
        "ru_ru" => Some(EMBEDDED_RU_RU_XML),
        "uk_ua" => Some(EMBEDDED_UK_UA_XML),
        "vi_vn" => Some(EMBEDDED_VI_VN_XML),
        "zh_cn" => Some(EMBEDDED_ZH_CN_XML),
        "zh_tw" => Some(EMBEDDED_ZH_TW_XML),
        _ => None,
    }
}

fn guidebook_lang_family_fallback(code: &str) -> Option<&'static str> {
    match code {
        "zh_hk" | "zh_mo" => Some("zh_tw"),
        c if c.starts_with("zh_") => Some("zh_cn"),
        c if c.starts_with("es_") => Some("es_es"),
        c if c.starts_with("pt_") => Some("pt_br"),
        c if c.starts_with("de_") => Some("de_de"),
        c if c.starts_with("fr_") => Some("fr_fr"),
        c if c.starts_with("ja_") => Some("ja_jp"),
        c if c.starts_with("ko_") => Some("ko_kr"),
        c if c.starts_with("pl_") => Some("pl_pl"),
        c if c.starts_with("ru_") => Some("ru_ru"),
        c if c.starts_with("uk_") => Some("uk_ua"),
        c if c.starts_with("vi_") => Some("vi_vn"),
        _ => None,
    }
}

pub(crate) fn load_guidebook_data(resources: &Path, lang: &str) -> GuidebookData {
    let norm = lang.trim().to_ascii_lowercase().replace('-', "_");
    let mut candidates: Vec<&str> = Vec::with_capacity(3);
    if !norm.is_empty() {
        candidates.push(norm.as_str());
    }
    if let Some(fam) = guidebook_lang_family_fallback(norm.as_str())
        && !candidates.contains(&fam)
    {
        candidates.push(fam);
    }
    if !candidates.contains(&"en_us") {
        candidates.push("en_us");
    }
    for code in candidates {
        let disk_path = resources.join(format!("assets/ec_ad/guidebook/{code}.xml"));
        if let Ok(xml) = std::fs::read_to_string(&disk_path) {
            let parsed = parse_guidebook_xml(&xml);
            if !parsed.categories.is_empty() {
                return parsed;
            }
        }
        if let Some(xml) = embedded_guidebook_xml(code) {
            let parsed = parse_guidebook_xml(xml);
            if !parsed.categories.is_empty() {
                return parsed;
            }
        }
    }
    parse_guidebook_xml(EMBEDDED_EN_US_XML)
}

// =============================================================================
// Lightweight XML Parser for Official `assets/ec_ad/guidebook/*.xml`
// =============================================================================

#[derive(Debug)]
enum XmlNode {
    Element {
        tag: String,
        attrs: Vec<(String, String)>,
        children: Vec<XmlNode>,
    },
    Text(String),
}

impl XmlNode {
    fn attr(&self, key: &str) -> Option<&str> {
        let XmlNode::Element { attrs, .. } = self else {
            return None;
        };
        attrs
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v.as_str())
    }
}

fn unescape_xml(s: &str) -> String {
    if !s.contains('&') {
        return s.to_owned();
    }
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
}

struct XmlCursor<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> XmlCursor<'a> {
    fn new(src: &'a str) -> Self {
        Self {
            bytes: src.as_bytes(),
            pos: 0,
        }
    }

    fn rest(&self) -> &'a str {
        std::str::from_utf8(&self.bytes[self.pos..]).unwrap_or("")
    }

    fn eof(&self) -> bool {
        self.pos >= self.bytes.len()
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn skip_ws(&mut self) {
        while let Some(b) = self.peek() {
            if b.is_ascii_whitespace() {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn parse_nodes(&mut self, closing_tag: Option<&str>) -> Vec<XmlNode> {
        let mut nodes = Vec::new();
        while !self.eof() {
            if self.rest().starts_with("<!--") {
                if let Some(end) = self.rest().find("-->") {
                    self.pos += end + 3;
                    continue;
                }
                break;
            }
            if self.rest().starts_with("<?") {
                if let Some(end) = self.rest().find("?>") {
                    self.pos += end + 2;
                    continue;
                }
                break;
            }
            if self.rest().starts_with("</") {
                let start = self.pos;
                self.pos += 2;
                let name = self.read_ident();
                self.skip_ws();
                if self.peek() == Some(b'>') {
                    self.pos += 1;
                }
                if closing_tag.is_none_or(|want| name.eq_ignore_ascii_case(want)) {
                    return nodes;
                }
                // Mismatched close tag — restore and stop.
                self.pos = start;
                return nodes;
            }
            if self.peek() == Some(b'<') {
                if let Some(elem) = self.parse_element() {
                    nodes.push(elem);
                } else {
                    self.pos += 1;
                }
            } else {
                let start = self.pos;
                while !self.eof() && self.peek() != Some(b'<') {
                    self.pos += 1;
                }
                if self.pos > start
                    && let Ok(text) = std::str::from_utf8(&self.bytes[start..self.pos])
                {
                    nodes.push(XmlNode::Text(unescape_xml(text)));
                }
            }
        }
        nodes
    }

    fn read_ident(&mut self) -> String {
        let start = self.pos;
        while let Some(b) = self.peek() {
            if b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b':' | b'.') {
                self.pos += 1;
            } else {
                break;
            }
        }
        std::str::from_utf8(&self.bytes[start..self.pos])
            .unwrap_or("")
            .to_owned()
    }

    fn parse_element(&mut self) -> Option<XmlNode> {
        if self.peek() != Some(b'<') {
            return None;
        }
        self.pos += 1;
        let tag = self.read_ident();
        if tag.is_empty() {
            return None;
        }
        let mut attrs = Vec::new();
        let mut self_closing = false;
        loop {
            self.skip_ws();
            if self.eof() {
                break;
            }
            if self.rest().starts_with("/>") {
                self.pos += 2;
                self_closing = true;
                break;
            }
            if self.peek() == Some(b'>') {
                self.pos += 1;
                break;
            }
            let key = self.read_ident();
            if key.is_empty() {
                self.pos += 1;
                continue;
            }
            self.skip_ws();
            let mut val = String::new();
            if self.peek() == Some(b'=') {
                self.pos += 1;
                self.skip_ws();
                if let Some(quote @ (b'"' | b'\'')) = self.peek() {
                    self.pos += 1;
                    let start = self.pos;
                    while !self.eof() && self.peek() != Some(quote) {
                        self.pos += 1;
                    }
                    if let Ok(raw) = std::str::from_utf8(&self.bytes[start..self.pos]) {
                        val = unescape_xml(raw);
                    }
                    if self.peek() == Some(quote) {
                        self.pos += 1;
                    }
                }
            }
            attrs.push((key, val));
        }
        let children = if self_closing {
            Vec::new()
        } else {
            self.parse_nodes(Some(&tag))
        };
        Some(XmlNode::Element {
            tag,
            attrs,
            children,
        })
    }
}

fn parse_hex_color(raw: &str) -> Option<u32> {
    let hex = raw.trim().trim_start_matches('#');
    u32::from_str_radix(hex, 16).ok().map(|v| v & 0x00FF_FFFF)
}

fn parse_f32(node: &XmlNode, key: &str) -> Option<f32> {
    node.attr(key).and_then(|s| s.trim().parse::<f32>().ok())
}

fn collapse_xml_ws(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut prev_ws = false;
    for ch in raw.chars() {
        if ch.is_whitespace() {
            if !prev_ws {
                out.push(' ');
                prev_ws = true;
            }
        } else {
            out.push(ch);
            prev_ws = false;
        }
    }
    out
}

fn collect_inline_segments(
    nodes: &[XmlNode],
    color: Option<u32>,
    bold: bool,
    underline: bool,
    href: Option<&str>,
    out: &mut Vec<InlineSegment>,
) {
    for node in nodes {
        match node {
            XmlNode::Text(raw) => {
                let text = collapse_xml_ws(raw);
                if !text.is_empty() {
                    out.push(InlineSegment::Text {
                        text,
                        color,
                        bold,
                        underline,
                        href: href.map(str::to_owned),
                    });
                }
            }
            XmlNode::Element { tag, children, .. } => match tag.to_ascii_lowercase().as_str() {
                "br" => out.push(InlineSegment::LineBreak),
                "b" => collect_inline_segments(children, color, true, underline, href, out),
                "u" => collect_inline_segments(children, color, bold, true, href, out),
                "color" => {
                    let next_color = node
                        .attr("hex")
                        .or_else(|| node.attr("color"))
                        .and_then(parse_hex_color)
                        .or(color);
                    collect_inline_segments(children, next_color, bold, underline, href, out);
                }
                "keybind" => {
                    if let Some(id) = node.attr("id") {
                        out.push(InlineSegment::Keybind {
                            id: id.to_owned(),
                            color,
                            bold,
                            underline,
                        });
                    }
                }
                "a" => {
                    let link = node.attr("href").or(href);
                    collect_inline_segments(children, color, bold, true, link, out);
                }
                _ => collect_inline_segments(children, color, bold, underline, href, out),
            },
        }
    }
}

fn trim_inline_segments(segs: &mut Vec<InlineSegment>) {
    // Trim leading spaces at start of label and right after LineBreak.
    let mut at_line_start = true;
    for seg in segs.iter_mut() {
        match seg {
            InlineSegment::LineBreak => at_line_start = true,
            InlineSegment::Text { text, .. } => {
                if at_line_start {
                    let trimmed = text.trim_start();
                    if trimmed.len() != text.len() {
                        *text = trimmed.to_owned();
                    }
                }
                if !text.is_empty() {
                    at_line_start = false;
                }
            }
            InlineSegment::Keybind { .. } => at_line_start = false,
        }
    }
    // Trim trailing spaces at end of label and right before LineBreak.
    let mut at_line_end = true;
    for seg in segs.iter_mut().rev() {
        match seg {
            InlineSegment::LineBreak => at_line_end = true,
            InlineSegment::Text { text, .. } => {
                if at_line_end {
                    let trimmed = text.trim_end();
                    if trimmed.len() != text.len() {
                        *text = trimmed.to_owned();
                    }
                }
                if !text.is_empty() {
                    at_line_end = false;
                }
            }
            InlineSegment::Keybind { .. } => at_line_end = false,
        }
    }
    segs.retain(|s| !matches!(s, InlineSegment::Text { text, .. } if text.is_empty()));
}

fn parse_label_node(node: &XmlNode) -> LabelNode {
    let XmlNode::Element { children, .. } = node else {
        return LabelNode {
            x: 0.0,
            y: 0.0,
            w: None,
            color: DEFAULT_TEXT_COLOR,
            align: TextAlign::Left,
            scale: 1.0,
            segments: Vec::new(),
        };
    };
    let color = node
        .attr("hex")
        .or_else(|| node.attr("color"))
        .and_then(parse_hex_color)
        .unwrap_or(DEFAULT_TEXT_COLOR);
    let align = match node.attr("align").map(str::to_ascii_lowercase).as_deref() {
        Some("center") => TextAlign::Center,
        Some("right") => TextAlign::Right,
        _ => TextAlign::Left,
    };
    let mut segments = Vec::new();
    collect_inline_segments(children, None, false, false, None, &mut segments);
    trim_inline_segments(&mut segments);
    LabelNode {
        x: parse_f32(node, "x").unwrap_or(0.0),
        y: parse_f32(node, "y").unwrap_or(0.0),
        w: parse_f32(node, "w"),
        color,
        align,
        scale: parse_f32(node, "scale").unwrap_or(1.0),
        segments,
    }
}

fn parse_elements(nodes: &[XmlNode]) -> Vec<BookElement> {
    let mut out = Vec::new();
    for node in nodes {
        let XmlNode::Element { tag, children, .. } = node else {
            continue;
        };
        match tag.to_ascii_lowercase().as_str() {
            "container" => {
                let mut child_elems = Vec::new();
                let mut popup_elems = Vec::new();
                for child in children {
                    if let XmlNode::Element {
                        tag: ctag,
                        children: pc,
                        ..
                    } = child
                        && ctag.eq_ignore_ascii_case("popup-content")
                    {
                        popup_elems.extend(parse_elements(pc));
                        continue;
                    }
                    child_elems.extend(parse_elements(std::slice::from_ref(child)));
                }
                out.push(BookElement::Container(ContainerNode {
                    x: parse_f32(node, "x").unwrap_or(0.0),
                    y: parse_f32(node, "y").unwrap_or(0.0),
                    w: parse_f32(node, "w").unwrap_or(0.0),
                    h: parse_f32(node, "h").unwrap_or(0.0),
                    popup: node.attr("popup").map(str::to_owned),
                    hover_scale: node
                        .attr("hover-animation")
                        .is_some_and(|v| v.eq_ignore_ascii_case("scale")),
                    children: child_elems,
                    popup_content: popup_elems,
                }));
            }
            "image" => {
                if let Some(src) = node.attr("src") {
                    out.push(BookElement::Image(ImageNode {
                        src: src.to_owned(),
                        absolute: node
                            .attr("absolute")
                            .is_some_and(|v| v.eq_ignore_ascii_case("true")),
                        x: parse_f32(node, "x").unwrap_or(0.0),
                        y: parse_f32(node, "y").unwrap_or(0.0),
                        w: parse_f32(node, "w"),
                        h: parse_f32(node, "h"),
                        src_x: parse_f32(node, "src-x"),
                        src_y: parse_f32(node, "src-y"),
                        tex_w: parse_f32(node, "texture-width").unwrap_or(BOOK_W),
                        tex_h: parse_f32(node, "texture-height").unwrap_or(BOOK_H),
                    }));
                }
            }
            "label" => {
                out.push(BookElement::Label(parse_label_node(node)));
            }
            "recipe" => {
                if let Some(item) = node.attr("item") {
                    let labels = children
                        .iter()
                        .filter(|c| matches!(c, XmlNode::Element { tag, .. } if tag.eq_ignore_ascii_case("label")))
                        .map(parse_label_node)
                        .collect();
                    out.push(BookElement::Recipe(RecipeNode {
                        item: item.to_owned(),
                        x: parse_f32(node, "x").unwrap_or(0.0),
                        y: parse_f32(node, "y").unwrap_or(0.0),
                        labels,
                    }));
                }
            }
            _ => {}
        }
    }
    out
}

pub(crate) fn parse_guidebook_xml(xml: &str) -> GuidebookData {
    let mut cursor = XmlCursor::new(xml);
    let nodes = cursor.parse_nodes(None);
    let root = nodes
        .iter()
        .find(|n| matches!(n, XmlNode::Element { tag, .. } if tag.eq_ignore_ascii_case("root")));
    let Some(XmlNode::Element { children, .. }) = root else {
        return GuidebookData {
            badges_src: "info".into(),
            categories: Vec::new(),
        };
    };
    let badges_src = root
        .and_then(|r| r.attr("badges"))
        .unwrap_or("info")
        .to_owned();
    let mut categories = Vec::new();
    for child in children {
        let XmlNode::Element {
            tag,
            children: cat_children,
            ..
        } = child
        else {
            continue;
        };
        if !tag.eq_ignore_ascii_case("category") {
            continue;
        }
        let Some(id) = child.attr("id") else {
            continue;
        };
        let no_markers = child
            .attr("no-markers")
            .is_some_and(|v| v.eq_ignore_ascii_case("true"));
        let mut pages = Vec::new();
        for pnode in cat_children {
            let XmlNode::Element {
                tag: ptag,
                children: page_children,
                ..
            } = pnode
            else {
                continue;
            };
            if !ptag.eq_ignore_ascii_case("page") {
                continue;
            }
            let src = pnode.attr("src").unwrap_or("infos/1").to_owned();
            let elements = parse_elements(page_children);
            pages.push(PageData { src, elements });
        }
        categories.push(CategoryData {
            id: id.to_owned(),
            no_markers,
            pages,
        });
    }
    GuidebookData {
        badges_src,
        categories,
    }
}

// =============================================================================
// Drawing Helpers (Logical 576×320 Book Space -> Screen Transform)
// =============================================================================

fn blit_subrect(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    sprite_name: &str,
    dst: [f32; 4],
    src: [f32; 4],
    tex_w: f32,
    tex_h: f32,
    color: u32,
) {
    let Some(sprite) = atlas.sprites.get(sprite_name).copied() else {
        return;
    };
    let du = (sprite.u1 - sprite.u0) / tex_w;
    let dv = (sprite.v1 - sprite.v0) / tex_h;
    let sub = Rect {
        u0: sprite.u0 + src[0] * du,
        v0: sprite.v0 + src[1] * dv,
        u1: sprite.u0 + (src[0] + src[2]) * du,
        v1: sprite.v0 + (src[1] + src[3]) * dv,
        w: src[2].round().max(1.0) as u32,
        h: src[3].round().max(1.0) as u32,
    };
    batch.rect_uv(dst[0], dst[1], dst[2], dst[3], sub, color);
}

fn blit_full(batch: &mut HudBatch, atlas: &HudAtlas, sprite_name: &str, color: u32) {
    if let Some(sprite) = atlas.sprites.get(sprite_name).copied() {
        batch.rect_uv(0.0, 0.0, BOOK_W, BOOK_H, sprite, color);
    }
}

fn scale_vertices_around(batch: &mut HudBatch, start: usize, cx: f32, cy: f32, scale: f32) {
    if (scale - 1.0).abs() < 1e-4 {
        return;
    }
    for v in &mut batch.vertices[start..] {
        v.pos[0] = cx + (v.pos[0] - cx) * scale;
        v.pos[1] = cy + (v.pos[1] - cy) * scale;
    }
}

fn transform_book_vertices(batch: &mut HudBatch, start: usize, vp: GuidebookViewport) {
    for v in &mut batch.vertices[start..] {
        v.pos[0] = vp.x + v.pos[0] * vp.scale;
        v.pos[1] = vp.y + v.pos[1] * vp.scale;
    }
}

fn hit_rect(px: f32, py: f32, x: f32, y: f32, w: f32, h: f32) -> bool {
    px >= x && px <= x + w && py >= y && py <= y + h
}

fn lang_or(key: &str, fallback: &str) -> String {
    let val = horizon_client::lang::get(key);
    if val == key { fallback.to_owned() } else { val }
}

fn format_bound_input(bound: &str, fallback: &str) -> String {
    let disp = horizon_client::keybinds::display_name(bound).plain();
    if !disp.is_empty() && disp != bound {
        return disp;
    }
    let tr = lang_or(bound, "");
    if !tr.is_empty() {
        return tr;
    }
    match bound {
        "key.mouse.left" => "Left Click".into(),
        "key.mouse.right" => "Right Click".into(),
        "key.mouse.middle" => "Middle Click".into(),
        "key.keyboard.space" => "Space".into(),
        "key.keyboard.left.shift" => "Left Shift".into(),
        "key.keyboard.left.control" => "Left Ctrl".into(),
        "key.keyboard.escape" => "ESC".into(),
        _ => fallback.to_owned(),
    }
}

pub(in crate::game) fn resolve_keybind_label(
    id: &str,
    keys: &horizon_client::keybinds::KeyBinds,
) -> String {
    match id {
        "key.keyboard.escape" => format_bound_input(id, "ESC"),
        other => {
            if other.starts_with("key.keyboard.") || other.starts_with("key.mouse.") {
                return format_bound_input(other, other);
            }
            let bound = keys.get(other);
            if !bound.is_empty() && bound != other {
                let fallback = match other {
                    "key.use" => "Right Click",
                    "key.attack" => "Left Click",
                    "key.jump" => "Space",
                    "key.sneak" => "Shift",
                    "key.sprint" => "Ctrl",
                    "ec_ad.armor" => "R",
                    "ec_ad.mount_primary_attack" => "G",
                    "ec_ad.mount_special_attack" => "V",
                    _ => bound,
                };
                return format_bound_input(bound, fallback);
            }
            lang_or(other, other)
        }
    }
}

fn build_label_paragraphs(
    label: &LabelNode,
    keys: &horizon_client::keybinds::KeyBinds,
) -> Vec<Text> {
    let mut paragraphs: Vec<Vec<Text>> = vec![Vec::new()];
    for seg in &label.segments {
        match seg {
            InlineSegment::LineBreak => paragraphs.push(Vec::new()),
            InlineSegment::Text {
                text,
                color,
                bold,
                underline,
                ..
            } => {
                let mut style = Style::color(color.unwrap_or(label.color));
                if *bold {
                    style.bold = Some(true);
                }
                if *underline {
                    style.underlined = Some(true);
                }
                paragraphs
                    .last_mut()
                    .expect("non-empty")
                    .push(Text::literal(text.clone()).with_style(&style));
            }
            InlineSegment::Keybind {
                id,
                color,
                bold,
                underline,
            } => {
                let mut style = Style::color(color.unwrap_or(label.color));
                if *bold {
                    style.bold = Some(true);
                }
                if *underline {
                    style.underlined = Some(true);
                }
                paragraphs
                    .last_mut()
                    .expect("non-empty")
                    .push(Text::literal(resolve_keybind_label(id, keys)).with_style(&style));
            }
        }
    }
    paragraphs
        .into_iter()
        .map(|parts| {
            let mut root = Text::empty();
            for part in parts {
                root.push(part);
            }
            root
        })
        .collect()
}

fn lookup_crafting_grid(
    recipes: &[(&str, &Recipe)],
    target_item: &str,
    tick_cycle: usize,
) -> ([Option<ItemStack>; 9], ItemStack) {
    let mut grid: [Option<ItemStack>; 9] = Default::default();
    let mut result = ItemStack::new(target_item, 1);
    let pick_item = |ing: &horizon_client::crafting::Ingredient| -> Option<ItemStack> {
        if let Some(shown) = &ing.shown
            && !shown.is_empty()
        {
            return Some(shown[tick_cycle % shown.len()].clone());
        }
        if !ing.order.is_empty() {
            return Some(ItemStack::new(
                ing.order[tick_cycle % ing.order.len()].as_str(),
                1,
            ));
        }
        ing.items
            .iter()
            .next()
            .map(|id| ItemStack::new(id.as_str(), 1))
    };

    for &(_, recipe) in recipes {
        match recipe {
            Recipe::Shaped {
                width,
                height,
                cells,
                result: res,
            } if res.item.as_deref() == Some(target_item) => {
                result = res.create();
                for row in 0..(*height).min(3) {
                    for col in 0..(*width).min(3) {
                        let idx = row * *width + col;
                        if let Some(Some(ing)) = cells.get(idx) {
                            grid[row * 3 + col] = pick_item(ing);
                        }
                    }
                }
                return (grid, result);
            }
            Recipe::Shapeless {
                ingredients,
                result: res,
            } if res.item.as_deref() == Some(target_item) => {
                result = res.create();
                for (i, ing) in ingredients.iter().take(9).enumerate() {
                    grid[i] = pick_item(ing);
                }
                return (grid, result);
            }
            _ => {}
        }
    }
    (grid, result)
}

fn draw_label_in_book(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    keys: &horizon_client::keybinds::KeyBinds,
    label: &LabelNode,
    ox: f32,
    oy: f32,
) {
    let scale = label.scale.clamp(0.4, 2.0);
    let max_w = label.w.map(|w| (w / scale).max(16.0)).unwrap_or(BOOK_W);
    let paragraphs = build_label_paragraphs(label, keys);
    let line_h = 10.0 * scale;
    let mut cy = oy + label.y;
    for para in &paragraphs {
        let lines = if label.w.is_some() {
            atlas.font.split(para, max_w)
        } else {
            vec![para.clone()]
        };
        if lines.is_empty() {
            cy += line_h;
            continue;
        }
        for line in &lines {
            let line_w = atlas.font.width_text(line) * scale;
            let draw_x = match label.align {
                TextAlign::Left => ox + label.x,
                TextAlign::Center => {
                    if let Some(w) = label.w {
                        ox + label.x + (w - line_w) * 0.5
                    } else {
                        ox + label.x - line_w * 0.5
                    }
                }
                TextAlign::Right => {
                    if let Some(w) = label.w {
                        ox + label.x + w - line_w
                    } else {
                        ox + label.x - line_w
                    }
                }
            };
            let v_start = batch.vertices.len();
            batch.text_styled(atlas, line, draw_x, cy, u32::MAX, false);
            scale_vertices_around(batch, v_start, draw_x, cy, scale);
            cy += line_h;
        }
    }
}

fn label_link_at(label: &LabelNode, ox: f32, oy: f32, bx: f32, by: f32) -> Option<String> {
    let href = label.segments.iter().find_map(|s| match s {
        InlineSegment::Text { href: Some(h), .. } => Some(h.clone()),
        _ => None,
    })?;
    let w = label.w.unwrap_or(140.0);
    let x0 = match label.align {
        TextAlign::Center if label.w.is_none() => ox + label.x - w * 0.5,
        _ => ox + label.x,
    };
    if hit_rect(bx, by, x0, oy + label.y, w, 24.0) {
        Some(href)
    } else {
        None
    }
}

fn close_button_rect() -> [f32; 4] {
    [BOOK_W - 22.0, 4.0, 18.0, 18.0]
}

// =============================================================================
// Game Integration: Draw & Click
// =============================================================================

impl Game<'_> {
    pub(crate) fn draw_archies_guidebook(
        &mut self,
        batch: &mut HudBatch,
        state: &mut ArchiesGuidebookState,
    ) {
        let now = Instant::now();
        let dt = now
            .duration_since(state.last_frame)
            .as_secs_f32()
            .clamp(0.0, 0.1);
        state.last_frame = now;
        let anim_step = (dt * 7.5).min(1.0);
        if let Some(curl) = state.curl.as_mut() {
            curl.progress += dt / PAGE_CURL_DURATION_SEC;
            if curl.progress >= 1.0 {
                state.curl = None;
            }
        }

        let (win_w, win_h) = (batch.width, batch.height);
        let vp = GuidebookViewport::compute(win_w, win_h);
        let (bx, by) = vp.to_book(self.cursor.0, self.cursor.1);
        let popup_open = state.popup.is_some();

        // Dark backdrop behind the book.
        batch.fill(&self.gui.atlas, 0.0, 0.0, win_w, win_h, rgba(0, 0, 0, 148));

        let book_v_start = batch.vertices.len();

        // Determine current category and page indices.
        let current_loc = state.spread_location(state.spread);
        let active_cat_idx = if state.on_badges {
            None
        } else {
            current_loc.map(|(ci, _)| ci)
        };

        // 1. Right-side 8 category tabs (`ec_ad:gui/guidebook/markers/{off,on}`).
        let cat_count = state.data.categories.len().min(8);
        for i in 0..cat_count {
            let y = 16.0 + i as f32 * 32.0;
            let hovered = !popup_open && hit_rect(bx, by, 526.0, y, 40.0, 32.0);
            let selected = active_cat_idx == Some(i);
            let target = if hovered || selected { 1.0 } else { 0.0 };
            state.cat_hover[i] += (target - state.cat_hover[i]) * anim_step;
            let slide = state.cat_hover[i] * 12.8;
            let sprite = if hovered || selected {
                "ec_ad:gui/guidebook/markers/on"
            } else {
                "ec_ad:gui/guidebook/markers/off"
            };
            blit_subrect(
                batch,
                &self.gui.atlas,
                sprite,
                [504.0 + slide, y, 56.0, 32.0],
                [520.0, y, 56.0, 32.0],
                BOOK_W,
                BOOK_H,
                u32::MAX,
            );
        }

        // 2. Left-side sub-page markers (for categories with markers enabled).
        if let Some((ci, pi)) = current_loc
            && !state.on_badges
            && let Some(cat) = state.data.categories.get(ci)
            && !cat.no_markers
        {
            let marker_off = format!("ec_ad:gui/guidebook/categories/{}/markers/off", cat.id);
            let marker_on = format!("ec_ad:gui/guidebook/categories/{}/markers/on", cat.id);
            for p in 0..cat.pages.len().min(6) {
                let y = 32.0 + p as f32 * 48.0;
                let hovered = !popup_open && hit_rect(bx, by, 0.0, y, 48.0, 32.0);
                let selected = pi == p;
                let target = if hovered || selected { 1.0 } else { 0.0 };
                state.sub_hover[p] += (target - state.sub_hover[p]) * anim_step;
                let slide = state.sub_hover[p] * 8.0;
                let sprite = if hovered || selected {
                    marker_on.as_str()
                } else {
                    marker_off.as_str()
                };
                blit_subrect(
                    batch,
                    &self.gui.atlas,
                    sprite,
                    [-slide, y, 64.0, 32.0],
                    [0.0, y, 64.0, 32.0],
                    BOOK_W,
                    BOOK_H,
                    u32::MAX,
                );
            }
        }

        // 3. Bottom 3 bookmarks: Badges (128), Config (176), Credits (224).
        let on_credits = active_cat_idx
            .and_then(|ci| state.data.categories.get(ci))
            .is_some_and(|c| c.id == "credits");
        for (mx, active) in [
            (128.0, state.on_badges),
            (176.0, false),
            (224.0, on_credits),
        ] {
            let hovered = !popup_open && hit_rect(bx, by, mx, 272.0, 32.0, 48.0);
            let sprite = if hovered || active {
                "ec_ad:gui/guidebook/markers/on"
            } else {
                "ec_ad:gui/guidebook/markers/off"
            };
            let dy = if hovered { 3.0 } else { 0.0 };
            blit_subrect(
                batch,
                &self.gui.atlas,
                sprite,
                [mx, 272.0 + dy, 32.0, 48.0],
                [mx, 272.0, 32.0, 48.0],
                BOOK_W,
                BOOK_H,
                u32::MAX,
            );
        }

        // 4. Base book cover & parchment background.
        blit_full(
            batch,
            &self.gui.atlas,
            "ec_ad:gui/guidebook/background",
            u32::MAX,
        );

        // Track tooltip to draw last in screen coordinates.
        let mut tooltip_lines: Option<Vec<Text>> = None;

        // 5. Active Spread: BadgesPage or Category/Page spread.
        if state.on_badges {
            blit_full(
                batch,
                &self.gui.atlas,
                "ec_ad:gui/guidebook/badges/background",
                u32::MAX,
            );
            let info_sprite = format!("ec_ad:gui/guidebook/badges/{}", state.data.badges_src);
            blit_full(batch, &self.gui.atlas, &info_sprite, u32::MAX);

            let mut hovered_stamp = None;
            for (idx, stamp) in BADGE_STAMPS.iter().enumerate() {
                let unlocked = self.ec_ad_has_stamp(&stamp.stamp_key());
                let hovered = !popup_open && hit_rect(bx, by, stamp.x, stamp.y, 36.0, 35.0);
                if hovered {
                    hovered_stamp = Some(idx);
                }
                let sprite = if unlocked {
                    "ec_ad:gui/guidebook/badges/stamps/on"
                } else {
                    "ec_ad:gui/guidebook/badges/stamps/off"
                };
                let s_start = batch.vertices.len();
                blit_subrect(
                    batch,
                    &self.gui.atlas,
                    sprite,
                    [stamp.x, stamp.y, 36.0, 35.0],
                    [stamp.x, stamp.y, 36.0, 35.0],
                    BOOK_W,
                    BOOK_H,
                    u32::MAX,
                );
                if hovered {
                    scale_vertices_around(batch, s_start, stamp.x + 18.0, stamp.y + 17.5, 1.08);
                }
            }
            if let Some(idx) = hovered_stamp.or(state.tapped_stamp)
                && let Some(stamp) = BADGE_STAMPS.get(idx)
            {
                let unlocked = self.ec_ad_has_stamp(&stamp.stamp_key());
                let title_color = if unlocked { 0x55FF55 } else { 0xFFFF55 };
                tooltip_lines = Some(vec![
                    Text::translate(&stamp.title_key(), &[]).with_style(&Style::color(title_color)),
                    Text::translate(&stamp.desc_key(), &[]).with_style(&Style::color(0xAAAAAA)),
                ]);
            }
        } else if let Some((ci, pi)) = current_loc
            && let Some(cat) = state.data.categories.get(ci)
            && let Some(page) = cat.pages.get(pi)
        {
            let cat_id = cat.id.clone();
            let cat_bg = format!("ec_ad:gui/guidebook/categories/{cat_id}/background");
            let page_bg = format!("ec_ad:gui/guidebook/categories/{cat_id}/{}", page.src);
            blit_full(batch, &self.gui.atlas, &cat_bg, u32::MAX);
            blit_full(batch, &self.gui.atlas, &page_bg, u32::MAX);

            let elements = page.elements.clone();
            let mut next_cid = 0usize;
            self.draw_guidebook_elements(
                batch,
                &cat_id,
                &elements,
                0.0,
                0.0,
                bx,
                by,
                popup_open,
                anim_step,
                &mut state.container_hover,
                &mut next_cid,
                &mut tooltip_lines,
            );
        }

        // 5b. `PageCurlMesh`-style animated curling page transition over the open spread.
        if let Some(curl) = state.curl.as_ref() {
            const PAGE_X0: f32 = 52.0;
            const PAGE_X1: f32 = 524.0;
            const PAGE_Y0: f32 = 24.0;
            const PAGE_H: f32 = 268.0;
            let t = curl.progress.clamp(0.0, 1.0);
            let ease = 0.5 - 0.5 * (t * std::f32::consts::PI).cos();
            let arc = (ease * std::f32::consts::PI).sin();
            let fold_x = if curl.forward {
                PAGE_X1 - (PAGE_X1 - PAGE_X0) * ease
            } else {
                PAGE_X0 + (PAGE_X1 - PAGE_X0) * ease
            };
            // Draw the remaining unturned portion of the outgoing spread on the far side of the fold.
            let (rem_x, rem_w) = if curl.forward {
                (PAGE_X0, (fold_x - PAGE_X0).max(0.0))
            } else {
                (fold_x, (PAGE_X1 - fold_x).max(0.0))
            };
            if rem_w > 1.0 {
                let fade = ((1.0 - t * 0.25) * 255.0).round() as u8;
                let tint = rgba(255, 255, 255, fade);
                if let Some(prev_bg) = curl.prev_bg.as_deref() {
                    blit_subrect(
                        batch,
                        &self.gui.atlas,
                        prev_bg,
                        [rem_x, PAGE_Y0, rem_w, PAGE_H],
                        [rem_x, PAGE_Y0, rem_w, PAGE_H],
                        BOOK_W,
                        BOOK_H,
                        tint,
                    );
                }
                if let Some(prev_page) = curl.prev_page.as_deref() {
                    blit_subrect(
                        batch,
                        &self.gui.atlas,
                        prev_page,
                        [rem_x, PAGE_Y0, rem_w, PAGE_H],
                        [rem_x, PAGE_Y0, rem_w, PAGE_H],
                        BOOK_W,
                        BOOK_H,
                        tint,
                    );
                }
            }
            // Cast shadow onto the newly revealed page + curling back-of-leaf parchment strip.
            let curl_w = (46.0 * arc).max(2.0);
            let shadow_w = (24.0 * arc).max(1.0);
            let shadow_alpha = (95.0 * arc).round() as u8;
            let (leaf_x, sh_x) = if curl.forward {
                (fold_x, (fold_x + curl_w).min(PAGE_X1 - shadow_w))
            } else {
                ((fold_x - curl_w).max(PAGE_X0), (fold_x - curl_w - shadow_w).max(PAGE_X0))
            };
            let leaf_w = curl_w.min(PAGE_X1 - leaf_x).max(0.0);
            if shadow_alpha > 1 {
                batch.fill(
                    &self.gui.atlas,
                    sh_x,
                    PAGE_Y0,
                    shadow_w,
                    PAGE_H,
                    rgba(32, 20, 8, shadow_alpha),
                );
            }
            if leaf_w > 1.0 {
                // Layered parchment shading strips simulating curved cylinder normal across the fold.
                let strips = 4usize;
                let sw = leaf_w / strips as f32;
                for s in 0..strips {
                    let frac = (s as f32 + 0.5) / strips as f32;
                    let shade = (frac * std::f32::consts::PI).sin();
                    let r = (205.0 + 36.0 * shade).round() as u8;
                    let g = (182.0 + 34.0 * shade).round() as u8;
                    let b = (138.0 + 28.0 * shade).round() as u8;
                    let a = (225.0 * (0.65 + 0.35 * arc)).round() as u8;
                    batch.fill(
                        &self.gui.atlas,
                        leaf_x + s as f32 * sw,
                        PAGE_Y0 - 2.0 * arc,
                        sw + 0.4,
                        PAGE_H + 4.0 * arc,
                        rgba(r, g, b, a),
                    );
                }
                // Crisp crease highlight along the leading fold edge.
                batch.fill(
                    &self.gui.atlas,
                    fold_x - 1.0,
                    PAGE_Y0 - 2.0 * arc,
                    2.0,
                    PAGE_H + 4.0 * arc,
                    rgba(120, 88, 52, (160.0 * arc).round() as u8),
                );
            }
        }

        // 6. Navigation Arrows (Prev at 64,280; Next at 480,280).
        if state.has_prev() {
            let hovered = !popup_open && hit_rect(bx, by, 64.0, 280.0, 32.0, 30.0);
            let sprite = if hovered {
                "ec_ad:gui/guidebook/arrows/on"
            } else {
                "ec_ad:gui/guidebook/arrows/off"
            };
            blit_subrect(
                batch,
                &self.gui.atlas,
                sprite,
                [64.0, 280.0, 32.0, 30.0],
                [64.0, 280.0, 32.0, 30.0],
                BOOK_W,
                BOOK_H,
                u32::MAX,
            );
        }
        if state.has_next() {
            let hovered = !popup_open && hit_rect(bx, by, 480.0, 280.0, 32.0, 30.0);
            let sprite = if hovered {
                "ec_ad:gui/guidebook/arrows/on"
            } else {
                "ec_ad:gui/guidebook/arrows/off"
            };
            blit_subrect(
                batch,
                &self.gui.atlas,
                sprite,
                [480.0, 280.0, 32.0, 30.0],
                [480.0, 280.0, 32.0, 30.0],
                BOOK_W,
                BOOK_H,
                u32::MAX,
            );
        }

        // Subtle close button (top-right corner) for easy Android touch exit.
        let [cx, cy, cw, ch] = close_button_rect();
        let close_hover = hit_rect(bx, by, cx, cy, cw, ch);
        let close_bg = if close_hover {
            rgba(130, 45, 35, 225)
        } else {
            rgba(65, 42, 22, 185)
        };
        batch.fill(&self.gui.atlas, cx, cy, cw, ch, rgba(210, 178, 126, 220));
        batch.fill(
            &self.gui.atlas,
            cx + 1.0,
            cy + 1.0,
            cw - 2.0,
            ch - 2.0,
            close_bg,
        );
        batch.text(&self.gui.atlas, "x", cx + 6.0, cy + 4.0, u32::MAX, false);

        // Transform book base layers into screen space.
        transform_book_vertices(batch, book_v_start, vp);

        // 7. PopupManager overlay (scrim + animated scale + RecipeViewer + tooltips).
        if let Some(popup) = state.popup.clone() {
            let elapsed = now.duration_since(popup.opened_at).as_secs_f32();
            let t = (elapsed / 0.16).clamp(0.0, 1.0);
            // Sine-out ease for crisp popup scale-in.
            let ease = (t * std::f32::consts::FRAC_PI_2).sin();
            let p_scale = 0.84 + 0.16 * ease;
            let scrim_alpha = (117.0 * ease).round() as u8;

            batch.fill(
                &self.gui.atlas,
                0.0,
                0.0,
                win_w,
                win_h,
                rgba(0, 0, 0, scrim_alpha),
            );

            let pop_v_start = batch.vertices.len();
            let pop_sprite = format!(
                "ec_ad:gui/guidebook/categories/{}/{}",
                popup.category_id, popup.popup_src
            );
            blit_full(batch, &self.gui.atlas, &pop_sprite, u32::MAX);

            let mut dummy_hover = HashMap::new();
            let mut dummy_cid = 0usize;
            self.draw_guidebook_elements(
                batch,
                &popup.category_id,
                &popup.content,
                0.0,
                0.0,
                bx,
                by,
                false,
                anim_step,
                &mut dummy_hover,
                &mut dummy_cid,
                &mut tooltip_lines,
            );
            scale_vertices_around(batch, pop_v_start, BOOK_W * 0.5, BOOK_H * 0.5, p_scale);
            transform_book_vertices(batch, pop_v_start, vp);
        }

        // 8. Tooltip (always rendered unscaled on top in screen coordinates).
        if let Some(lines) = tooltip_lines
            && !lines.is_empty()
        {
            let cursor = if state.on_badges && state.tapped_stamp.is_some() {
                if let Some(stamp) = state.tapped_stamp.and_then(|i| BADGE_STAMPS.get(i)) {
                    vp.to_screen(stamp.x + 18.0, stamp.y + 18.0)
                } else {
                    self.cursor
                }
            } else {
                self.cursor
            };
            ui::tooltip(batch, &self.gui.atlas, &lines, cursor);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_guidebook_elements(
        &self,
        batch: &mut HudBatch,
        cat_id: &str,
        elements: &[BookElement],
        ox: f32,
        oy: f32,
        bx: f32,
        by: f32,
        suppressed: bool,
        anim_step: f32,
        container_hover: &mut HashMap<usize, f32>,
        next_cid: &mut usize,
        tooltip_lines: &mut Option<Vec<Text>>,
    ) {
        let tick_cycle = ((self.world.game_time.max(0) as usize) / 20).max(0);
        for elem in elements {
            match elem {
                BookElement::Container(c) => {
                    let cid = *next_cid;
                    *next_cid += 1;
                    let cx0 = ox + c.x;
                    let cy0 = oy + c.y;
                    let hovered = !suppressed
                        && c.w > 0.0
                        && c.h > 0.0
                        && hit_rect(bx, by, cx0, cy0, c.w, c.h);
                    let entry = container_hover.entry(cid).or_insert(0.0);
                    let target = if hovered { 1.0 } else { 0.0 };
                    *entry += (target - *entry) * anim_step;
                    let h_t = *entry;

                    let c_start = batch.vertices.len();
                    self.draw_guidebook_elements(
                        batch,
                        cat_id,
                        &c.children,
                        cx0,
                        cy0,
                        bx,
                        by,
                        suppressed,
                        anim_step,
                        container_hover,
                        next_cid,
                        tooltip_lines,
                    );
                    if c.hover_scale && h_t > 0.005 {
                        let scale = 1.0 + 0.06 * h_t;
                        scale_vertices_around(
                            batch,
                            c_start,
                            cx0 + c.w * 0.5,
                            cy0 + c.h * 0.5,
                            scale,
                        );
                    }
                }
                BookElement::Image(img) => {
                    let sprite_name =
                        format!("ec_ad:gui/guidebook/categories/{cat_id}/{}", img.src);
                    if img.absolute {
                        let w = img.w.unwrap_or(BOOK_W);
                        let h = img.h.unwrap_or(BOOK_H);
                        if let Some(sprite) = self.gui.atlas.sprites.get(&sprite_name).copied() {
                            batch.rect_uv(img.x, img.y, w, h, sprite, u32::MAX);
                        }
                    } else if let (Some(sx), Some(sy)) = (img.src_x, img.src_y) {
                        // Cropped sub-region inside the 576×320 image sheet (e.g. weapon/armor icons).
                        let w = img.w.unwrap_or_else(|| {
                            // Inherit parent container size when omitted (official XML convention).
                            if (sx - 337.0).abs() < 1.0 && (sy - 260.0).abs() < 1.0 {
                                142.0
                            } else if (sx - 317.0).abs() < 1.0
                                && (sy - 102.0).abs() < 1.0
                                && cat_id == "therimoss"
                            {
                                180.0
                            } else {
                                34.0
                            }
                        });
                        let h = img.h.unwrap_or_else(|| {
                            if (sx - 337.0).abs() < 1.0 && (sy - 260.0).abs() < 1.0 {
                                43.0
                            } else if (sx - 317.0).abs() < 1.0
                                && (sy - 102.0).abs() < 1.0
                                && cat_id == "therimoss"
                            {
                                35.0
                            } else {
                                34.0
                            }
                        });
                        blit_subrect(
                            batch,
                            &self.gui.atlas,
                            &sprite_name,
                            [ox + img.x, oy + img.y, w, h],
                            [sx, sy, w, h],
                            img.tex_w,
                            img.tex_h,
                            u32::MAX,
                        );
                    } else {
                        let w = img.w.unwrap_or(BOOK_W);
                        let h = img.h.unwrap_or(BOOK_H);
                        if let Some(sprite) = self.gui.atlas.sprites.get(&sprite_name).copied() {
                            batch.rect_uv(ox + img.x, oy + img.y, w, h, sprite, u32::MAX);
                        }
                    }
                }
                BookElement::Label(lbl) => {
                    draw_label_in_book(batch, &self.gui.atlas, &self.settings.keys, lbl, ox, oy);
                }
                BookElement::Recipe(rec) => {
                    let rx = ox + rec.x;
                    let ry = oy + rec.y;
                    // Official PC RecipeViewer: UV (13, 7, 101, 51) inside 128×64 `recipe_viewer.png`.
                    blit_subrect(
                        batch,
                        &self.gui.atlas,
                        "ec_ad:gui/guidebook/recipe_viewer",
                        [rx, ry, 101.0, 51.0],
                        [13.0, 7.0, 101.0, 51.0],
                        128.0,
                        64.0,
                        u32::MAX,
                    );
                    let recipes_ref = self.recipes();
                    let pairs: Vec<(&str, &Recipe)> = recipes_ref
                        .crafting
                        .iter()
                        .map(|(k, r)| (k.as_str(), r))
                        .collect();
                    let (grid, result) = lookup_crafting_grid(&pairs, &rec.item, tick_cycle);
                    for row in 0..3 {
                        for col in 0..3 {
                            if let Some(stack) = &grid[row * 3 + col] {
                                let ix = rx + col as f32 * 17.0;
                                let iy = ry + row as f32 * 17.0;
                                self.draw_item_model(batch, stack, ix, iy);
                                if !suppressed && hit_rect(bx, by, ix, iy, 16.0, 16.0) {
                                    *tooltip_lines =
                                        Some(vec![self.item_display_name(&stack.item)]);
                                }
                            }
                        }
                    }
                    let res_x = rx + 84.0;
                    let res_y = ry + 17.0;
                    self.draw_item_model(batch, &result, res_x, res_y);
                    if result.count > 1 {
                        let cnt = result.count.to_string();
                        batch.text(
                            &self.gui.atlas,
                            &cnt,
                            res_x + 17.0 - self.gui.atlas.font.width(&cnt),
                            res_y + 9.0,
                            u32::MAX,
                            true,
                        );
                    }
                    if !suppressed && hit_rect(bx, by, res_x, res_y, 16.0, 16.0) {
                        *tooltip_lines = Some(vec![self.item_display_name(&result.item)]);
                    }
                    for lbl in &rec.labels {
                        draw_label_in_book(
                            batch,
                            &self.gui.atlas,
                            &self.settings.keys,
                            lbl,
                            rx,
                            ry - 11.0,
                        );
                    }
                }
            }
        }
    }

    pub(crate) fn click_archies_guidebook(&mut self, size: [u32; 2]) {
        let batch = HudBatch::new(size, self.settings.gui_scale_inputs());
        let vp = GuidebookViewport::compute(batch.width, batch.height);
        let (bx, by) = vp.to_book(self.cursor.0, self.cursor.1);

        let Some(crate::game::books::BookScreen::ArchiesGuidebook(mut state)) = self.book.take()
        else {
            return;
        };

        let mut close_book = false;
        let mut config_clicked = false;
        let mut copy_url: Option<String> = None;

        // 1. If a popup is open, any click closes it (matches PC PopupManager).
        if state.popup.is_some() {
            state.popup = None;
            self.audio
                .play("minecraft:item.book.page_turn", None, 0.9, 1.15);
            self.book = Some(crate::game::books::BookScreen::ArchiesGuidebook(state));
            return;
        }

        // 2. Close button or clicking well outside the book frame.
        let [cx, cy, cw, ch] = close_button_rect();
        if hit_rect(bx, by, cx, cy, cw, ch)
            || bx < -28.0
            || bx > BOOK_W + 28.0
            || by < -20.0
            || by > BOOK_H + 20.0
        {
            close_book = true;
        }

        // 3. Bottom 3 bookmarks: Badges (128), Config (176), Credits (224).
        if !close_book && hit_rect(bx, by, 128.0, 272.0, 32.0, 48.0) {
            state.toggle_badges();
            self.audio
                .play("minecraft:item.book.page_turn", None, 1.0, 1.4);
        } else if !close_book && hit_rect(bx, by, 176.0, 272.0, 32.0, 48.0) {
            close_book = true;
            config_clicked = true;
        } else if !close_book && hit_rect(bx, by, 224.0, 272.0, 32.0, 48.0) {
            if state.jump_to_category("credits", 0) {
                self.audio
                    .play("minecraft:item.book.page_turn", None, 1.0, 1.2);
            }
        }
        // 4. Navigation Arrows.
        else if !close_book && state.has_prev() && hit_rect(bx, by, 64.0, 280.0, 32.0, 30.0) {
            if state.turn_page(false) {
                self.audio
                    .play("minecraft:item.book.page_turn", None, 1.0, 1.0);
            }
        } else if !close_book && state.has_next() && hit_rect(bx, by, 480.0, 280.0, 32.0, 30.0) {
            if state.turn_page(true) {
                self.audio
                    .play("minecraft:item.book.page_turn", None, 1.0, 1.0);
            }
        }
        // 5. Right-side 8 Category tabs.
        else if !close_book {
            let mut handled = false;
            let cat_count = state.data.categories.len().min(8);
            for i in 0..cat_count {
                let y = 16.0 + i as f32 * 32.0;
                if hit_rect(bx, by, 526.0, y, 40.0, 32.0) {
                    if state.jump_to_category_index(i, 0) {
                        self.audio
                            .play("minecraft:item.book.page_turn", None, 1.0, 1.0);
                    }
                    handled = true;
                    break;
                }
            }

            // 6. Left-side Sub-page markers.
            if !handled
                && !state.on_badges
                && let Some((ci, _)) = state.spread_location(state.spread)
                && let Some(cat) = state.data.categories.get(ci)
                && !cat.no_markers
            {
                let cat_id = cat.id.clone();
                let n_pages = cat.pages.len().min(6);
                for p in 0..n_pages {
                    let y = 32.0 + p as f32 * 48.0;
                    if hit_rect(bx, by, 0.0, y, 48.0, 32.0) {
                        if state.jump_to_category(&cat_id, p) {
                            self.audio
                                .play("minecraft:item.book.page_turn", None, 1.0, 1.05);
                        }
                        handled = true;
                        break;
                    }
                }
            }

            // 7. Interactive Stamps on BadgesPage (touch-friendly tooltip reveal).
            if !handled && state.on_badges {
                state.tapped_stamp = BADGE_STAMPS
                    .iter()
                    .position(|s| hit_rect(bx, by, s.x, s.y, 36.0, 35.0));
                if state.tapped_stamp.is_some() {
                    self.audio.play("minecraft:ui.button.click", None, 0.3, 1.1);
                }
            }

            // 8. Interactive Popup Containers and Links on active spread.
            if !handled
                && !state.on_badges
                && let Some((ci, pi)) = state.spread_location(state.spread)
                && let Some(cat) = state.data.categories.get(ci)
                && let Some(page) = cat.pages.get(pi)
            {
                if let Some((pop_src, content)) =
                    find_clicked_popup(&page.elements, 0.0, 0.0, bx, by)
                {
                    state.popup = Some(OpenPopup {
                        category_id: cat.id.clone(),
                        popup_src: pop_src,
                        content,
                        opened_at: Instant::now(),
                    });
                    self.audio
                        .play("minecraft:item.book.page_turn", None, 0.9, 1.25);
                } else if let Some(url) = find_clicked_link(&page.elements, 0.0, 0.0, bx, by) {
                    copy_url = Some(url);
                }
            }
        }

        if let Some(url) = copy_url {
            use horizon_client::clipboard::Clipboard;
            self.clipboard.set(&url);
            self.send_overlay_message(Text::literal(url));
            self.audio.play("minecraft:ui.button.click", None, 0.3, 1.2);
        }

        if close_book {
            self.audio
                .play("minecraft:ui.button.click", None, 0.25, 1.0);
            self.close_book();
            if config_clicked {
                self.reload_ec_ad_server_config();
                self.send_overlay_message(Text::translate("ec_ad.config.book", &[]));
            }
        } else {
            self.book = Some(crate::game::books::BookScreen::ArchiesGuidebook(state));
        }
    }
}

fn find_clicked_popup(
    elements: &[BookElement],
    ox: f32,
    oy: f32,
    bx: f32,
    by: f32,
) -> Option<(String, Vec<BookElement>)> {
    for elem in elements {
        if let BookElement::Container(c) = elem {
            let cx0 = ox + c.x;
            let cy0 = oy + c.y;
            if let Some(pop) = &c.popup
                && c.w > 0.0
                && c.h > 0.0
                && hit_rect(bx, by, cx0, cy0, c.w, c.h)
            {
                return Some((pop.clone(), c.popup_content.clone()));
            }
            if let Some(found) = find_clicked_popup(&c.children, cx0, cy0, bx, by) {
                return Some(found);
            }
        }
    }
    None
}

fn find_clicked_link(
    elements: &[BookElement],
    ox: f32,
    oy: f32,
    bx: f32,
    by: f32,
) -> Option<String> {
    for elem in elements {
        match elem {
            BookElement::Label(lbl) => {
                if let Some(url) = label_link_at(lbl, ox, oy, bx, by) {
                    return Some(url);
                }
            }
            BookElement::Container(c) => {
                if let Some(url) = find_clicked_link(&c.children, ox + c.x, oy + c.y, bx, by) {
                    return Some(url);
                }
            }
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_official_en_us_and_vi_vn_guidebook_xmls_with_all_categories_and_popups() {
        for (lang, xml) in [("en_us", EMBEDDED_EN_US_XML), ("vi_vn", EMBEDDED_VI_VN_XML)] {
            let data = parse_guidebook_xml(xml);
            assert_eq!(data.badges_src, "info", "{lang}");
            let ids: Vec<&str> = data.categories.iter().map(|c| c.id.as_str()).collect();
            assert_eq!(
                ids,
                vec![
                    "introduction",
                    "lushsaur",
                    "therimoss",
                    "coralosaur",
                    "obsidiceratops",
                    "sculkraptor",
                    "chorusoatl",
                    "sculksaur",
                    "credits",
                ],
                "{lang} category order must match PC XML"
            );
            assert!(data.categories[0].no_markers, "{lang} introduction");
            assert!(!data.categories[1].no_markers, "{lang} lushsaur");
            assert!(data.categories[8].no_markers, "{lang} credits");
            let total_pages: usize = data.categories.iter().map(|c| c.pages.len()).sum();
            assert_eq!(total_pages, 23, "{lang} total spread count");

            // Lushsaur page 3 must have popup recipe containers for Lush Mace and Lushsaur armor.
            let lush_p3 = &data.categories[1].pages[2];
            let mace_popup = find_clicked_popup(&lush_p3.elements, 0.0, 0.0, 325.0, 115.0)
                .expect("lush_mace popup hitbox");
            assert_eq!(mace_popup.0, "popups/3");
            assert!(
                mace_popup
                    .1
                    .iter()
                    .any(|e| matches!(e, BookElement::Recipe(r) if r.item == "ec_ad:lush_mace")),
                "{lang} lush_mace recipe inside popup"
            );
            let armor_popup = find_clicked_popup(&lush_p3.elements, 0.0, 0.0, 400.0, 280.0)
                .expect("lushsaur armor popup hitbox");
            assert_eq!(armor_popup.0, "popups/4");
            assert_eq!(armor_popup.1.len(), 4, "{lang} 4 armor recipes");
        }
    }

    #[test]
    fn viewport_and_badges_stamps_match_pc_geometry() {
        let vp_large = GuidebookViewport::compute(960.0, 540.0);
        assert!((vp_large.scale - 0.75).abs() < 1e-4);
        assert_eq!(vp_large.x, 264.0);
        assert_eq!(vp_large.y, 150.0);

        let vp_small = GuidebookViewport::compute(320.0, 200.0);
        assert!(vp_small.scale < 0.75);
        assert!(vp_small.x >= 0.0);
        assert!(vp_small.y >= 0.0);

        // 6 tameable species * 4 stamps + 1 untameable sculksaur * 3 stamps = 27 stamps.
        assert_eq!(BADGE_STAMPS.len(), 27);
        assert!(
            !BADGE_STAMPS
                .iter()
                .any(|s| s.species == "sculksaur" && s.kind == "tame")
        );
    }

    #[test]
    fn archies_dinosaurs_mod_assets_and_data_integrity() {
        let mod_root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../horizon-mods/archies_dinosaurs");
        assert!(
            mod_root.is_dir(),
            "expected mod dir at {}",
            mod_root.display()
        );

        // 1. en_us.json & vi_vn.json key parity + clean UTF-8 (no mojibake).
        let en_raw =
            std::fs::read_to_string(mod_root.join("assets/ec_ad/lang/en_us.json")).unwrap();
        let vi_raw =
            std::fs::read_to_string(mod_root.join("assets/ec_ad/lang/vi_vn.json")).unwrap();
        assert!(
            !en_raw.starts_with('\u{feff}'),
            "en_us.json must not have BOM"
        );
        assert!(
            !vi_raw.starts_with('\u{feff}'),
            "vi_vn.json must not have BOM"
        );
        assert!(
            !en_raw.contains("Ã"),
            "en_us.json must not contain mojibake"
        );
        assert!(
            !vi_raw.contains("Ã"),
            "vi_vn.json must not contain mojibake"
        );
        let en: serde_json::Map<String, serde_json::Value> = serde_json::from_str(&en_raw).unwrap();
        let vi: serde_json::Map<String, serde_json::Value> = serde_json::from_str(&vi_raw).unwrap();
        let missing_in_vi: Vec<&String> = en.keys().filter(|k| !vi.contains_key(*k)).collect();
        assert!(
            missing_in_vi.is_empty(),
            "vi_vn.json missing keys: {missing_in_vi:?}"
        );

        // 2. All ec_ad advancements use 26.3 `recipes` key (no legacy `recipe` / `recipe_id`)
        //    and root uses `ec_ad:gui/back`.
        let root_adv: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(mod_root.join("data/ec_ad/advancement/root.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(
            root_adv["display"]["background"].as_str(),
            Some("ec_ad:gui/back")
        );
        fn check_adv_dir(dir: &std::path::Path) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let p = entry.unwrap().path();
                if p.is_dir() {
                    check_adv_dir(&p);
                } else if p.extension().and_then(|e| e.to_str()) == Some("json") {
                    let v: serde_json::Value =
                        serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
                    if let Some(criteria) = v["criteria"].as_object() {
                        for (cname, cval) in criteria {
                            if cval["trigger"].as_str() == Some("minecraft:recipe_unlocked")
                                || cval["trigger"].as_str() == Some("minecraft:recipe_crafted")
                            {
                                let conds = &cval["conditions"];
                                assert!(
                                    conds.get("recipe").is_none()
                                        && conds.get("recipe_id").is_none(),
                                    "{} criterion {cname} still uses legacy recipe key",
                                    p.display()
                                );
                                assert!(
                                    conds.get("recipes").is_some(),
                                    "{} criterion {cname} missing 26.3 `recipes` key",
                                    p.display()
                                );
                            }
                        }
                    }
                }
            }
        }
        check_adv_dir(&mod_root.join("data/ec_ad/advancement"));

        // 3. Amber lamp uses lantern template; all 7 totems use glazed_terracotta + powered + light 5.
        let lamp: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(mod_root.join("data/ec_ad/horizon/block/amber_lamp.json"))
                .unwrap(),
        )
        .unwrap();
        assert_eq!(lamp["template"].as_str(), Some("minecraft:lantern"));

        for totem in [
            "burning_totem",
            "echo_totem",
            "fearful_totem",
            "lush_totem",
            "soaring_totem",
            "tidal_totem",
            "tropic_totem",
        ] {
            let tv: serde_json::Value = serde_json::from_str(
                &std::fs::read_to_string(
                    mod_root.join(format!("data/ec_ad/horizon/block/{totem}.json")),
                )
                .unwrap(),
            )
            .unwrap();
            assert_eq!(
                tv["state_light"]["property"].as_str(),
                Some("powered"),
                "{totem} state_light.property"
            );
            assert_eq!(
                tv["state_light"]["values"]["true"].as_i64(),
                Some(5),
                "{totem} powered light level"
            );
        }

        // 4. All 5 dinosaur eggs have 3 3D crack models and particle-only BER variants for all hatch/waxed states.
        for egg in [
            "chorusoatl_egg",
            "lushsaur_egg",
            "obsidiceratops_egg",
            "sculkraptor_egg",
            "therimoss_egg",
        ] {
            let bs: serde_json::Value = serde_json::from_str(
                &std::fs::read_to_string(
                    mod_root.join(format!("assets/ec_ad/blockstates/{egg}.json")),
                )
                .unwrap(),
            )
            .unwrap();
            let variants = bs["variants"]
                .as_object()
                .unwrap_or_else(|| panic!("{egg} blockstate must define variants"));
            assert_eq!(
                variants.len(),
                10,
                "{egg} blockstate must cover hatch=0..4 x waxed=false/true"
            );
            assert_eq!(
                variants["hatch=0,waxed=false"]["model"].as_str(),
                Some(format!("ec_ad:block/{egg}_particle").as_str()),
                "{egg} blockstate must use particle-only model for animated BER"
            );
            for suffix in ["", "_crack_1", "_crack_2"] {
                let mp = mod_root.join(format!("assets/ec_ad/models/block/{egg}{suffix}.json"));
                let mv: serde_json::Value =
                    serde_json::from_str(&std::fs::read_to_string(&mp).unwrap()).unwrap();
                assert!(
                    mv["elements"].as_array().is_some_and(|a| !a.is_empty()),
                    "{} must contain 3D geometry elements",
                    mp.display()
                );
            }
        }

        // 5. Therimoss natural spawn biome modifier uses concrete jungle biome IDs.
        let spawn: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(
                mod_root.join("data/ec_ad/neoforge/biome_modifier/spawn_therimoss.json"),
            )
            .unwrap(),
        )
        .unwrap();
        assert!(
            spawn["biomes"]
                .as_array()
                .is_some_and(|a| a.iter().any(|b| b.as_str() == Some("minecraft:jungle"))),
            "spawn_therimoss.json must list concrete jungle biomes"
        );
    }

    #[test]
    fn guidebook_embeds_all_15_languages_resolves_real_keybinds_and_curls_pages() {
        let missing = std::path::Path::new("nonexistent-guidebook-dir");
        for lang in [
            "de_de", "en_us", "es_es", "es_mx", "fr_fr", "ja_jp", "ko_kr", "pl_pl", "pt_br",
            "pt_pt", "ru_ru", "uk_ua", "vi_vn", "zh_cn", "zh_tw",
        ] {
            let data = load_guidebook_data(missing, lang);
            assert!(
                !data.categories.is_empty(),
                "embedded guidebook XML for {lang} must parse categories"
            );
        }
        assert_eq!(guidebook_lang_family_fallback("es_ar"), Some("es_es"));
        assert_eq!(guidebook_lang_family_fallback("zh_hk"), Some("zh_tw"));

        let mut keys = horizon_client::keybinds::KeyBinds::default();
        keys.set("key.jump", "key.keyboard.k");
        assert_eq!(resolve_keybind_label("key.jump", &keys), "K");
        assert_eq!(resolve_keybind_label("ec_ad.armor", &keys), "R");
        keys.set("ec_ad.armor", "key.keyboard.i");
        assert_eq!(resolve_keybind_label("ec_ad.armor", &keys), "I");

        let mut state = ArchiesGuidebookState::open(missing, "en_us", "root");
        assert!(state.curl.is_none());
        assert!(state.turn_page(true));
        assert!(state.curl.as_ref().is_some_and(|c| c.forward));
        assert!(state.turn_page(false));
        assert!(state.curl.as_ref().is_some_and(|c| !c.forward));
    }
}
