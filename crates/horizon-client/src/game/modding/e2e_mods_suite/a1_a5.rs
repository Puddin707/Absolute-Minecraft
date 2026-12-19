//! E2E-M1 test cases for Feature Areas A1–A5 (Tier 1 & Tier 2).
//!
//! Zero `#[test]` attributes and zero `std::process::Command` invocations here;
//! executed exclusively through `game::e2e_mods_tests::e2e_suite_runner`.

use super::super::{E2eCase, E2eContext};
use crate::game::{
    builtin_carry_on::CarriedObject, builtin_ench_desc, execution_role::ExecutionRole,
};
use horizon_client::items::ItemStack;
use horizon_client::keymapping::{MappingContext, ModBinding};
use horizon_client::lang::{self, Language, ResourceSource as LangResourceSource};
use horizon_client::mobs::anim::{Poses, State};
use horizon_client::mobs::citadel::astemir::{
    anim_lushsaur, anim_player_theri_claws, anim_player_therimoss, anim_therimoss,
    anim_therimoss_projectile, lushsaur_model, therimoss_claws_model, therimoss_model,
    therimoss_projectile_model,
};
use horizon_client::mobs::{Mob, MobTypes};
use horizon_client::motion::PlayerMotion;
use horizon_client::particles::{
    Flipbook, Particle, ParticleController, ParticleEngine, ParticleLevel, ParticleUpdate,
};
use horizon_client::resource_source::ResourceSource;
use horizon_client::sound_events::SoundRegistry;
use horizon_client::text::Text;
use horizon_core::bounding_box::BoundingBox;
use horizon_core::geometry::Vec3;
use horizon_core::nbt::{Tag, validate_component_value};
use horizon_items::item_nbt::{item_from_nbt, item_to_nbt};
use horizon_world::attributes::Definition;
use horizon_world::fluid::FluidState;
use horizon_world::heightmap::HeightmapType;
use horizon_world::loot::{PackOverlay, query::LootQuery, shared_tables};
use horizon_world::registry::{BlockRegistry, BlockStateId};
use horizon_world::worldgen::anchor::WorldGenerationContext;
use horizon_world::worldgen::block_feature::FeatureBlockBindings;
use horizon_world::worldgen::feature::FeatureWorld;
use horizon_world::worldgen::placement::{PlacementContext, PlacementQueryError};
use horizon_world::worldgen::structure::processor::{
    PlaceSettings, Processor, ProcessorList, place_in_world,
};
use horizon_world::worldgen::structure::{
    Rotation, StateTransforms, StructureResources, StructureTemplate,
};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::io::Cursor;
use std::path::Path;
use std::sync::Arc;

struct PackLangSource<'a>(&'a ResourceSource);

impl LangResourceSource for PackLangSource<'_> {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        self.0.read(path).ok()
    }

    fn exists(&self, path: &str) -> bool {
        self.0.contains(path)
    }

    fn namespaces(&self) -> Vec<String> {
        self.0.namespaces("assets")
    }
}

struct MemoryLangSource {
    files: BTreeMap<String, Vec<u8>>,
    namespaces: Vec<String>,
}

impl LangResourceSource for MemoryLangSource {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        self.files.get(path).cloned()
    }

    fn exists(&self, path: &str) -> bool {
        self.files.contains_key(path)
    }

    fn namespaces(&self) -> Vec<String> {
        self.namespaces.clone()
    }
}

fn contains_vietnamese_diacritics(s: &str) -> bool {
    const VN_MARKERS: &[&str] = &[
        "Đang bê",
        "Đang bế",
        "Đã đặt",
        "Đã thả",
        "Đã xếp chồng",
        "Đã dịch chuyển",
        "Rương",
        "Lợn",
        "Không theo khuôn",
        "Chế tạo",
        "Nung chảy",
    ];
    if VN_MARKERS.iter().any(|m| s.contains(m)) {
        return true;
    }
    s.chars().any(|c| {
        matches!(
            c,
            '\u{0102}'
                | '\u{0103}'
                | '\u{0110}'
                | '\u{0111}'
                | '\u{0128}'
                | '\u{0129}'
                | '\u{0168}'
                | '\u{0169}'
                | '\u{01A0}'
                | '\u{01A1}'
                | '\u{01AF}'
                | '\u{01B0}'
                | '\u{1EA0}'..='\u{1EF9}'
        )
    })
}

fn assert_resolved_non_key(key: &str, value: &str, label: &str) -> Result<(), String> {
    if value.is_empty() || value == key {
        return Err(format!(
            "{label}: key {key:?} did not resolve (got {value:?})"
        ));
    }
    Ok(())
}

// ============================================================================
// Area A1 — Localization & Multilingual UI (F1)
// ============================================================================

fn t1_a1_01_waystones_en_us(ctx: &mut E2eContext) -> Result<(), String> {
    let (_, resolved) = ctx.modded_resource_root()?;
    let src = PackLangSource(resolved.source());
    let en = Language::load(&[&src], "en_us");
    let (res, missed) = lang::scoped(en, || {
        let tp = crate::game::Game::tr_waystone(
            "chat.waystones.teleported_to",
            &["Alpha"],
            "chat.waystones.teleported_to",
        );
        let no_ws = lang::get("gui.waystones.waystone_selection.no_waystones_activated");
        let item = lang::get("item.waystones.warp_stone");
        (tp, no_ws, item)
    });
    let (tp, no_ws, item) = res;
    assert_resolved_non_key("chat.waystones.teleported_to", &tp, "en_us")?;
    if !tp.contains("Alpha") {
        return Err(format!("teleported_to missing parameter 'Alpha': {tp:?}"));
    }
    assert_resolved_non_key(
        "gui.waystones.waystone_selection.no_waystones_activated",
        &no_ws,
        "en_us",
    )?;
    assert_resolved_non_key("item.waystones.warp_stone", &item, "en_us")?;
    for text in [&tp, &no_ws, &item] {
        if contains_vietnamese_diacritics(text) {
            return Err(format!("Vietnamese leaked under en_us: {text:?}"));
        }
    }
    if !missed.is_empty() {
        return Err(format!("unexpected missing keys in en_us: {missed:?}"));
    }
    Ok(())
}

fn t1_a1_02_waystones_vi_vn(ctx: &mut E2eContext) -> Result<(), String> {
    let (_, resolved) = ctx.modded_resource_root()?;
    let src = PackLangSource(resolved.source());
    let vi = Language::load(&[&src], "vi_vn");
    let (res, missed) = lang::scoped(vi, || {
        let tp = crate::game::Game::tr_waystone(
            "chat.waystones.teleported_to",
            &["ThapCo"],
            "chat.waystones.teleported_to",
        );
        let item = lang::get("item.waystones.warp_stone");
        (tp, item)
    });
    let (tp, item) = res;
    assert_resolved_non_key("chat.waystones.teleported_to", &tp, "vi_vn")?;
    assert_resolved_non_key("item.waystones.warp_stone", &item, "vi_vn")?;
    if !tp.contains("ThapCo") {
        return Err(format!("vi_vn teleported_to missing 'ThapCo': {tp:?}"));
    }
    if !missed.is_empty() {
        return Err(format!("unexpected missing keys in vi_vn: {missed:?}"));
    }
    Ok(())
}

fn t1_a1_03_carry_on_overlay_locales(ctx: &mut E2eContext) -> Result<(), String> {
    let (_, resolved) = ctx.modded_resource_root()?;
    let src = PackLangSource(resolved.source());

    let block_obj = CarriedObject::Block {
        state: horizon_world::registry::BlockStateId(1),
        block_name: "minecraft:chest".to_owned(),
        entity: None,
        selected_slot: 0,
        pickup_tick: 10,
    };

    let en = Language::load(&[&src], "en_us");
    let (en_text, _) = lang::scoped(en, || {
        let key_out = lang::tr("carryon.overlay.carrying_block", &[&"Chest"]);
        let display_out = block_obj.display_text().plain();
        (key_out, display_out)
    });
    assert_resolved_non_key("carryon.overlay.carrying_block", &en_text.0, "en_us")?;
    if contains_vietnamese_diacritics(&en_text.1) {
        return Err(format!(
            "CarriedObject::display_text emitted hardcoded Vietnamese under en_us: {:?}",
            en_text.1
        ));
    }

    let vi = Language::load(&[&src], "vi_vn");
    let (vi_text, _) = lang::scoped(vi, || {
        let key_out = lang::tr("carryon.overlay.carrying_block", &[&"Rương"]);
        let display_out = block_obj.display_text().plain();
        (key_out, display_out)
    });
    assert_resolved_non_key("carryon.overlay.carrying_block", &vi_text.0, "vi_vn")?;
    if vi_text.1.is_empty() {
        return Err("CarriedObject::display_text returned empty under vi_vn".to_owned());
    }
    Ok(())
}

fn t1_a1_04_jei_localized_labels(ctx: &mut E2eContext) -> Result<(), String> {
    ctx.with_modded_game(ExecutionRole::Client, |game| {
        game.build_registries();
        let src = PackLangSource(&game.pack.source);
        let keys = [
            "jei.shapeless",
            "jei.category.crafting",
            "jei.category.smelting",
            "jei.category.blasting",
            "jei.category.smoking",
            "jei.category.campfire",
            "jei.category.stonecutting",
            "jei.category.smithing",
            "jei.category.brewing",
        ];

        let en = Language::load(&[&src], "en_us");
        let (en_vals, _) = lang::scoped(en, || {
            keys.iter().map(|k| (*k, lang::get(k))).collect::<Vec<_>>()
        });
        for (k, v) in &en_vals {
            assert_resolved_non_key(k, v, "jei en_us")?;
            if contains_vietnamese_diacritics(v) {
                return Err(format!("JEI en_us leaked Vietnamese for {k}: {v:?}"));
            }
        }

        let vi = Language::load(&[&src], "vi_vn");
        let (vi_vals, _) = lang::scoped(vi, || {
            keys.iter().map(|k| (*k, lang::get(k))).collect::<Vec<_>>()
        });
        for ((k, ev), (_, vv)) in en_vals.iter().zip(vi_vals.iter()) {
            assert_resolved_non_key(k, vv, "jei vi_vn")?;
            if ev == vv {
                return Err(format!("JEI vi_vn identical to en_us for {k}: {vv:?}"));
            }
        }

        game.jei_show_recipes("minecraft:bread", false);
        if game.panel.jei.query.is_none() {
            return Err("jei_show_recipes('minecraft:bread', false) did not open query".to_owned());
        }
        game.jei_show_recipes("minecraft:bread", true);
        if game.panel.jei.query.is_none() {
            return Err("jei_show_recipes('minecraft:bread', true) did not open query".to_owned());
        }
        Ok(())
    })?
}

fn t1_a1_05_all_mods_lang_completeness(ctx: &mut E2eContext) -> Result<(), String> {
    let mods_dir = ctx.repo_root.join("horizon-mods");
    let mut missing = Vec::new();
    for mod_id in [
        "alexsmobs",
        "archies_dinosaurs",
        "artifacts",
        "curios",
        "relics",
        "reliquified_artifacts",
        "waystones",
    ] {
        let dir = mods_dir.join(mod_id);
        let pkg =
            horizon_mod_package::Package::read(&dir).map_err(|e| format!("read {mod_id}: {e}"))?;
        let mut namespaces: Vec<String> = pkg.manifest.namespaces.clone();
        if let Ok(entries) = fs::read_dir(dir.join("assets")) {
            for e in entries.flatten() {
                if e.path().is_dir() {
                    let ns = e.file_name().to_string_lossy().into_owned();
                    if !namespaces.contains(&ns) {
                        namespaces.push(ns);
                    }
                }
            }
        }
        for ns in namespaces {
            let en_path = dir.join(format!("assets/{ns}/lang/en_us.json"));
            let vi_path = dir.join(format!("assets/{ns}/lang/vi_vn.json"));
            if !en_path.is_file() {
                missing.push(format!("{mod_id}:{ns} missing en_us.json"));
                continue;
            }
            if !vi_path.is_file() {
                missing.push(format!("{mod_id}:{ns} missing vi_vn.json"));
                continue;
            }
            let en_doc: HashMap<String, Value> =
                serde_json::from_slice(&fs::read(&en_path).map_err(|e| e.to_string())?)
                    .map_err(|e| format!("{}: {e}", en_path.display()))?;
            let vi_doc: HashMap<String, Value> =
                serde_json::from_slice(&fs::read(&vi_path).map_err(|e| e.to_string())?)
                    .map_err(|e| format!("{}: {e}", vi_path.display()))?;
            let missing_keys: Vec<&String> =
                en_doc.keys().filter(|k| !vi_doc.contains_key(*k)).collect();
            if !missing_keys.is_empty() {
                missing.push(format!(
                    "{mod_id}:{ns} missing {} vi_vn keys (e.g. {})",
                    missing_keys.len(),
                    missing_keys[0]
                ));
            }
        }
    }
    if !missing.is_empty() {
        return Err(format!(
            "Incomplete mod lang coverage: {}",
            missing.join("; ")
        ));
    }
    Ok(())
}

fn t2_a1_01_missing_vi_vn_key_fallback(_ctx: &mut E2eContext) -> Result<(), String> {
    let mut files = BTreeMap::new();
    files.insert(
        "assets/e2emod/lang/en_us.json".to_owned(),
        br#"{"e2e.test.only_en":"English Fallback","e2e.test.both":"EN"}"#.to_vec(),
    );
    files.insert(
        "assets/e2emod/lang/vi_vn.json".to_owned(),
        br#"{"e2e.test.both":"VI"}"#.to_vec(),
    );
    let src = MemoryLangSource {
        files,
        namespaces: vec!["e2emod".to_owned()],
    };
    let vi = Language::load(&[&src], "vi_vn");
    let (res, missed) = lang::scoped(vi, || {
        (lang::get("e2e.test.only_en"), lang::get("e2e.test.both"))
    });
    if res.0 != "English Fallback" {
        return Err(format!(
            "expected en_us fallback 'English Fallback', got {:?}",
            res.0
        ));
    }
    if res.1 != "VI" {
        return Err(format!("expected vi_vn override 'VI', got {:?}", res.1));
    }
    if !missed.is_empty() {
        return Err(format!("unexpected missed keys: {missed:?}"));
    }
    Ok(())
}

fn t2_a1_02_unknown_locale_fallback(ctx: &mut E2eContext) -> Result<(), String> {
    let (_, resolved) = ctx.modded_resource_root()?;
    let src = PackLangSource(resolved.source());
    for code in ["zz_zz", ""] {
        let loaded = Language::load(&[&src], code);
        let (val, _) = lang::scoped(loaded, || lang::get("item.waystones.warp_stone"));
        assert_resolved_non_key("item.waystones.warp_stone", &val, code)?;
        if contains_vietnamese_diacritics(&val) {
            return Err(format!(
                "locale {code:?} did not fall back to en_us: {val:?}"
            ));
        }
    }
    Ok(())
}

fn t2_a1_03_special_char_interpolation(ctx: &mut E2eContext) -> Result<(), String> {
    let (_, resolved) = ctx.modded_resource_root()?;
    let src = PackLangSource(resolved.source());
    let en = Language::load(&[&src], "en_us");
    let special_a = "§bBase №1 [Nether]";
    let special_b = "{0} %s %d";
    let (out, _) = lang::scoped(en, || {
        let a = crate::game::Game::tr_waystone(
            "chat.waystones.teleported_to",
            &[special_a],
            "Teleported to %s",
        );
        let b = crate::game::Game::tr_waystone(
            "chat.waystones.teleported_to",
            &[special_b],
            "Teleported to %s",
        );
        let c = Text::tr("chat.waystones.teleported_to", &[&special_a]).plain();
        (a, b, c)
    });
    if !out.0.contains(special_a) {
        return Err(format!("special chars mangled in tr_waystone: {:?}", out.0));
    }
    if !out.1.contains(special_b) {
        return Err(format!("format tokens mangled in literal arg: {:?}", out.1));
    }
    if !out.2.contains("Base №1 [Nether]") {
        return Err(format!("Text::tr stripped brackets/unicode: {:?}", out.2));
    }
    Ok(())
}

fn t2_a1_04_long_desc_wrapping(ctx: &mut E2eContext) -> Result<(), String> {
    ctx.with_vanilla_game(|game| {
        let long_prose = "Ancient enchantment description ".repeat(22);
        assert!(long_prose.len() > 500);
        let wrapped = game.gui.atlas.font.split(&Text::literal(long_prose), 220.0);
        if wrapped.len() < 2 {
            return Err(format!(
                "expected >500 char description to wrap into multiple lines, got {}",
                wrapped.len()
            ));
        }
        let mut lines = Vec::new();
        builtin_ench_desc::push_description_lines(game, &mut lines, "minecraft:sharpness");
        if lines.is_empty() {
            return Err(
                "push_description_lines produced no lines for minecraft:sharpness".to_owned(),
            );
        }
        Ok(())
    })
}

fn t2_a1_05_zero_vietnamese_under_en_us(ctx: &mut E2eContext) -> Result<(), String> {
    let (_, resolved) = ctx.modded_resource_root()?;
    let src = PackLangSource(resolved.source());
    let en = Language::load(&[&src], "en_us");
    let block_obj = CarriedObject::Block {
        state: horizon_world::registry::BlockStateId(1),
        block_name: "minecraft:chest".to_owned(),
        entity: None,
        selected_slot: 0,
        pickup_tick: 0,
    };
    let mob_obj = CarriedObject::Mob {
        mob: Box::new(make_dummy_mob(&ctx.resources, "minecraft:pig")?),
        name: "Pig".to_owned(),
        selected_slot: 0,
        pickup_tick: 0,
    };
    let (samples, _) = lang::scoped(en, || {
        vec![
            ("carry_on.block", block_obj.display_text().plain()),
            ("carry_on.mob", mob_obj.display_text().plain()),
            ("jei.shapeless", lang::get("jei.shapeless")),
            ("jei.crafting", lang::get("jei.category.crafting")),
            (
                "waystones.tp",
                crate::game::Game::tr_waystone(
                    "chat.waystones.teleported_to",
                    &["Home"],
                    "Teleported to %s",
                ),
            ),
        ]
    });
    for (label, text) in samples {
        if contains_vietnamese_diacritics(&text) {
            return Err(format!(
                "non-ASCII Vietnamese leakage in {label} under en_us: {text:?}"
            ));
        }
    }
    Ok(())
}

// ============================================================================
// Area A2 — AstemirLib Models, Attachables, Riding Poses & Hitboxes (F2)
// ============================================================================

fn make_dummy_mob(resources: &Path, id: &str) -> Result<Mob, String> {
    let types = MobTypes::load_for_server(
        resources,
        &horizon_world::attributes::entity::Catalog::from_json(
            &horizon_world::json_file::read(&resources.join("attributes.json"))
                .map_err(|e| format!("read attributes.json: {e}"))?,
        )
        .map_err(|e| format!("parse attributes.json: {e}"))?,
    )
    .map_err(|e| format!("MobTypes::load_for_server: {e}"))?;
    let kind = types
        .types
        .get(id)
        .cloned()
        .ok_or_else(|| format!("missing mob type {id}"))?;
    Ok(Mob::new(1, Arc::new(kind), Vec3::ZERO, 0.0))
}

fn t1_a2_01_astemir_models_compile(ctx: &mut E2eContext) -> Result<(), String> {
    let model_root = ctx
        .repo_root
        .join("horizon-mods/archies_dinosaurs/assets/ec_ad/models");
    let mut compiled = 0usize;
    for folder in ["entity", "attachable", "block"] {
        let dir = model_root.join(folder);
        if !dir.is_dir() {
            continue;
        }
        for entry in fs::read_dir(&dir).map_err(|e| e.to_string())?.flatten() {
            let path = entry.path();
            let is_json = path.extension().and_then(|s| s.to_str()) == Some("json");
            let is_astemir = path.extension().and_then(|s| s.to_str()) == Some("astemirmodel");
            if !is_json && !is_astemir {
                continue;
            }
            let raw = fs::read_to_string(&path).map_err(|e| e.to_string())?;
            let val: Value = serde_json::from_str(&raw)
                .map_err(|e| format!("{}: invalid JSON: {e}", path.display()))?;
            if val.get("bones").is_some_and(Value::is_array) {
                let tw = val
                    .get("texture_width")
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0);
                let th = val
                    .get("texture_height")
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0);
                if tw <= 0.0 || th <= 0.0 {
                    return Err(format!("{}: non-positive texture size", path.display()));
                }
                compiled += 1;
            }
        }
    }
    if compiled == 0 {
        return Err("no Astemir models found under ec_ad/models".to_owned());
    }
    let adult = therimoss_model(false);
    let baby = therimoss_model(true);
    let claws = therimoss_claws_model();
    let proj = therimoss_projectile_model();
    for (label, part) in [
        ("therimoss_adult", adult),
        ("therimoss_baby", baby),
        ("therimoss_claws", claws),
        ("therimoss_projectile", proj),
    ] {
        if part.children.is_empty() && part.polygons.is_empty() {
            return Err(format!("{label} compiled to empty Part"));
        }
    }
    Ok(())
}

fn t1_a2_02_riding_and_attachable_anims(ctx: &mut E2eContext) -> Result<(), String> {
    let anim_root = ctx
        .repo_root
        .join("horizon-mods/archies_dinosaurs/assets/ec_ad/animations/player");
    let expected_riding = [
        "therimoss.astemiranim",
        "chorusoatl.astemiranim",
        "coralosaur.astemiranim",
        "lushsaur.astemiranim",
        "obsidiceratops.astemiranim",
    ];
    let expected_attachable = [
        "therimoss_claws.astemiranim",
        "chorus_scythe.astemiranim",
        "lushsaur_mace.astemiranim",
        "rib_bow.astemiranim",
        "scorching_horn.astemiranim",
        "sculk_bow.astemiranim",
    ];
    let mut missing = Vec::new();
    for f in expected_riding {
        if !anim_root.join("riding").join(f).is_file() {
            missing.push(format!("riding/{f}"));
        }
    }
    for f in expected_attachable {
        if !anim_root.join("attachable").join(f).is_file() {
            missing.push(format!("attachable/{f}"));
        }
    }
    if !missing.is_empty() {
        return Err(format!(
            "missing ec_ad player .astemiranim files: {}",
            missing.join(", ")
        ));
    }
    Ok(())
}

fn t1_a2_03_first_and_offhand_attachables(ctx: &mut E2eContext) -> Result<(), String> {
    let attach_dir = ctx
        .repo_root
        .join("horizon-mods/archies_dinosaurs/assets/ec_ad/models/attachable");
    let expected = [
        "therimoss_claws",
        "chorus_scythe",
        "lushsaur_mace",
        "rib_bow",
        "scorching_horn",
        "sculk_bow",
    ];
    let mut missing = Vec::new();
    for name in expected {
        let json_p = attach_dir.join(format!("{name}.json"));
        let ast_p = attach_dir.join(format!("{name}.astemirmodel"));
        if !json_p.is_file() && !ast_p.is_file() {
            missing.push(name);
        }
    }
    if !missing.is_empty() {
        return Err(format!(
            "missing 3D attachable models: {}",
            missing.join(", ")
        ));
    }
    Ok(())
}

fn t1_a2_04_exact_hitboxes_and_baby_scale(ctx: &mut E2eContext) -> Result<(), String> {
    let (scratch_root, _) = ctx.modded_resource_root()?;
    let catalog = horizon_world::attributes::entity::Catalog::from_json(
        &horizon_world::json_file::read(&scratch_root.join("attributes.json"))
            .map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    let types = MobTypes::load_for_server(&scratch_root, &catalog)
        .map_err(|e| format!("MobTypes::load_for_server: {e}"))?;

    let mut theri = Mob::new(
        1,
        Arc::new(
            types
                .types
                .get("ec_ad:therimoss")
                .cloned()
                .ok_or("missing ec_ad:therimoss")?,
        ),
        Vec3::ZERO,
        0.0,
    );
    let adult_dims = theri.dims_in_pose(mod_api::Pose::Standing);
    if (adult_dims.0 - 2.4).abs() > 0.05 || (adult_dims.1 - 3.5).abs() > 0.05 {
        return Err(format!(
            "ec_ad:therimoss adult dims mismatch: {adult_dims:?}"
        ));
    }
    theri.extra.age = -24000;
    let baby_dims = theri.dims_in_pose(mod_api::Pose::Standing);
    if baby_dims.0 >= adult_dims.0 || baby_dims.1 >= adult_dims.1 {
        return Err(format!(
            "ec_ad:therimoss baby hitbox not scaled < 1.0 (adult={adult_dims:?}, baby={baby_dims:?})"
        ));
    }
    Ok(())
}

fn t1_a2_05_multipart_hitbox_routing(ctx: &mut E2eContext) -> Result<(), String> {
    let (scratch_root, _) = ctx.modded_resource_root()?;
    let catalog = horizon_world::attributes::entity::Catalog::from_json(
        &horizon_world::json_file::read(&scratch_root.join("attributes.json"))
            .map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    let types = MobTypes::load_for_server(&scratch_root, &catalog)
        .map_err(|e| format!("MobTypes::load_for_server: {e}"))?;
    if !types.types.contains_key("alexsmobs:void_worm_part") {
        return Err("missing multipart entity alexsmobs:void_worm_part in MobTypes".to_owned());
    }
    Ok(())
}

fn t2_a2_01_malformed_astemir_json(_ctx: &mut E2eContext) -> Result<(), String> {
    let malformed = r#"{"texture_width": 0, "texture_height": -16, "bones": [{"name":"root""#;
    if serde_json::from_str::<Value>(malformed).is_ok() {
        return Err("malformed JSON unexpectedly parsed".to_owned());
    }
    Err("dynamic ResourceSource Result-returning astemir loader not yet wired (astemir.rs uses include_str!/expect)".to_owned())
}

fn t2_a2_02_empty_anims_zero_length(_ctx: &mut E2eContext) -> Result<(), String> {
    let proj_model = therimoss_projectile_model();
    let mut poses = Poses::new(&proj_model);
    anim_therimoss_projectile(0.0, &mut poses);
    anim_therimoss_projectile(0.25, &mut poses);
    let pose = poses.pose(&proj_model);
    if pose.iter().any(|v| !v.is_finite()) {
        return Err(format!(
            "non-finite pose after zero-time sampling: {pose:?}"
        ));
    }
    Ok(())
}

fn t2_a2_03_unsaddled_hidden_vfx_bones(ctx: &mut E2eContext) -> Result<(), String> {
    let (scratch_root, _) = ctx.modded_resource_root()?;
    let catalog = horizon_world::attributes::entity::Catalog::from_json(
        &horizon_world::json_file::read(&scratch_root.join("attributes.json"))
            .map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    let types = MobTypes::load_for_server(&scratch_root, &catalog).map_err(|e| e.to_string())?;
    let kind = types
        .types
        .get("ec_ad:therimoss")
        .cloned()
        .ok_or("missing ec_ad:therimoss")?;
    let mut mob = Mob::new(1, Arc::new(kind), Vec3::ZERO, 0.0);
    let model = therimoss_model(false);
    let state = State {
        pos: 0.0,
        speed: 0.0,
        age: 10.0,
        y_rot: 0.0,
        x_rot: 0.0,
        swing: 0.0,
        baby: false,
        partial: 0.0,
    };

    mob.extra.ints[0] = 0; // unsaddled
    let mut unsaddled_poses = Poses::new(&model);
    anim_therimoss(&mob, &state, &mut unsaddled_poses);
    for bone in [
        "saddle",
        "saddle_seat",
        "saddle_head",
        "saddle_neck1",
        "saddle_neck2",
    ] {
        if !unsaddled_poses.is_hidden_named(bone) {
            return Err(format!("{bone} bone must be hidden when unsaddled"));
        }
    }

    mob.extra.set_saddled(true);
    let mut saddled_poses = Poses::new(&model);
    anim_therimoss(&mob, &state, &mut saddled_poses);
    for bone in [
        "saddle",
        "saddle_seat",
        "saddle_head",
        "saddle_neck1",
        "saddle_neck2",
    ] {
        if saddled_poses.is_hidden_named(bone) {
            return Err(format!("{bone} bone remained hidden when saddled"));
        }
    }

    // Lushsaur model contains a `vfx` bone that hide_state_bones must always hide.
    let lush_kind = types
        .types
        .get("ec_ad:lushsaur")
        .cloned()
        .ok_or("missing ec_ad:lushsaur")?;
    let lush_mob = Mob::new(2, Arc::new(lush_kind), Vec3::ZERO, 0.0);
    let lush_model = lushsaur_model(false);
    let mut lush_poses = Poses::new(&lush_model);
    anim_lushsaur(&lush_mob, &state, &mut lush_poses);
    if !lush_poses.is_hidden_named("vfx") {
        return Err("vfx bone must be hidden on lushsaur".to_owned());
    }
    Ok(())
}

fn t2_a2_04_dual_wield_attachables(ctx: &mut E2eContext) -> Result<(), String> {
    let attach_dir = ctx
        .repo_root
        .join("horizon-mods/archies_dinosaurs/assets/ec_ad/models/attachable");
    if !attach_dir.join("scorching_horn.json").is_file()
        && !attach_dir.join("scorching_horn.astemirmodel").is_file()
    {
        return Err("scorching_horn offhand attachable model not yet present".to_owned());
    }
    Ok(())
}

fn t2_a2_05_oob_mob_extra_ints(ctx: &mut E2eContext) -> Result<(), String> {
    let mut mob = make_dummy_mob(&ctx.resources, "minecraft:pig")?;
    let model = therimoss_model(false);
    let state = State {
        pos: 0.0,
        speed: 0.0,
        age: 5.0,
        y_rot: 0.0,
        x_rot: 0.0,
        swing: 0.0,
        baby: false,
        partial: 0.0,
    };
    for bad_int in [-1, 999, i32::MIN, i32::MAX] {
        mob.extra.ints[6] = bad_int;
        mob.extra.ints[7] = bad_int;
        let mut poses = Poses::new(&model);
        anim_player_therimoss(&mob, &state, &mut poses);
        anim_player_theri_claws(&mob, &state, &mut poses);
        let pose = poses.pose(&model);
        if !pose.iter().all(|v| v.is_finite()) {
            return Err(format!(
                "non-finite pose with OOB extra.ints={bad_int}: {pose:?}"
            ));
        }
    }
    Ok(())
}

// ============================================================================
// Area A3 — Particle Engine, Sounds, BERs & FOV (F3, F5)
// ============================================================================

fn t1_a3_01_flipbook_claw_particles(ctx: &mut E2eContext) -> Result<(), String> {
    ctx.with_vanilla_game(|game| {
        game.particles.clear();
        game.particles.camera = [0.0, 64.0, 0.0];
        game.particles.particle_level = 0;

        let fb = Flipbook {
            cols: 8,
            rows: 2,
            step_x: true,
            frames: 16,
        };
        game.particles.spawn_astemir_particle(
            "ec_ad:emitter/claw",
            [2.0, 64.0, 2.0],
            [0.0, 0.0, 0.0],
            1.0,
            16,
            0.0,
            Some(fb),
            None,
            [1.0, 1.0, 1.0, 1.0],
        );

        let level = ParticleLevel {
            world: &game.world,
            facts: game.res.facts(),
            collision: game.collision,
            player: None,
            cached_chunk: std::cell::Cell::new(None),
        };
        let mut seen_u0 = Vec::new();
        for _ in 0..8 {
            game.particles.tick(&level);
            if let Some(p) = game.particles.live().next() {
                seen_u0.push(p.uv[0]);
            }
        }
        if seen_u0.len() < 4 {
            return Err(format!(
                "expected live flipbook particle ticks, got {}",
                seen_u0.len()
            ));
        }
        if seen_u0.windows(2).all(|w| (w[0] - w[1]).abs() < 1e-6) {
            return Err(format!(
                "flipbook UV did not advance across ticks: {seen_u0:?}"
            ));
        }
        Ok(())
    })
}

fn t1_a3_02_bedrock_particle_runtime(ctx: &mut E2eContext) -> Result<(), String> {
    let dir = ctx
        .repo_root
        .join("horizon-mods/archies_dinosaurs/assets/ec_ad/particles");
    let count = fs::read_dir(&dir)
        .ok()
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().ends_with(".particle.json"))
        .count();
    if count < 100 {
        return Err(format!(
            "expected >=100 ec_ad .particle.json files, found {count} in {}",
            dir.display()
        ));
    }
    Ok(())
}

fn t1_a3_03_vanilla_mod_particles(ctx: &mut E2eContext) -> Result<(), String> {
    let am_dir = ctx
        .repo_root
        .join("horizon-mods/alexsmobs/assets/alexsmobs/particles");
    let rel_dir = ctx
        .repo_root
        .join("horizon-mods/relics/assets/relics/particles");
    let count_json = |d: &Path| -> usize {
        fs::read_dir(d)
            .ok()
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.path().extension().and_then(|s| s.to_str()) == Some("json"))
            .count()
    };
    let am = count_json(&am_dir);
    let rel = count_json(&rel_dir);
    if am < 22 || rel < 2 {
        return Err(format!(
            "missing mod particle JSONs (alexsmobs={am}/22, relics={rel}/2)"
        ));
    }
    Ok(())
}

fn t1_a3_04_mod_sounds_and_ogg_vorbis(ctx: &mut E2eContext) -> Result<(), String> {
    let (_, resolved) = ctx.modded_resource_root()?;
    let source = resolved.source();
    let registry = SoundRegistry::load(source);
    let mut missing = Vec::new();
    for (mod_id, ns) in [
        ("alexsmobs", "alexsmobs"),
        ("archies_dinosaurs", "ec_ad"),
        ("artifacts", "artifacts"),
        ("relics", "relics"),
    ] {
        let sj_path = format!("assets/{ns}/sounds.json");
        let Ok(bytes) = source.read(&sj_path) else {
            missing.push(format!("{mod_id}: missing {sj_path}"));
            continue;
        };
        let doc: HashMap<String, Value> =
            serde_json::from_slice(&bytes).map_err(|e| format!("{sj_path}: {e}"))?;
        if doc.is_empty() {
            missing.push(format!("{mod_id}: empty {sj_path}"));
            continue;
        }
        let mut missing_events = 0usize;
        for event in doc.keys() {
            let full = format!("{ns}:{event}");
            if !registry.contains(&full) {
                missing_events += 1;
            }
        }
        if missing_events > 0 {
            missing.push(format!(
                "{mod_id}: {missing_events} sound events missing .ogg files"
            ));
        }
    }
    if !missing.is_empty() {
        return Err(missing.join("; "));
    }
    Ok(())
}

fn t1_a3_05_bers_and_warp_stone_fov(ctx: &mut E2eContext) -> Result<(), String> {
    ctx.with_modded_game(ExecutionRole::Client, |game| {
        let mut pm = PlayerMotion::new(game.motion, Vec3::new(0.0, 64.0, 0.0))
            .map_err(|e| e.to_string())?;
        pm.speed = 0.1;
        game.player = Some(pm);
        game.inventory[0] = Some(ItemStack::new("waystones:warp_stone", 1));
        game.selected = 0;
        for _ in 0..40 {
            game.tick_fov();
        }
        let baseline = game.fov_degrees(1.0, [0.0, 64.0, 0.0]);
        game.use_duration = 32;
        game.using = Some((0, 24));
        for _ in 0..8 {
            game.tick_fov();
        }
        let charged = game.fov_degrees(1.0, [0.0, 64.0, 0.0]);
        if (charged - baseline).abs() < 0.1 {
            return Err(format!(
                "WarpStoneFOVHandler did not modify FOV during charge (baseline={baseline}, charged={charged})"
            ));
        }
        Ok(())
    })?
}

fn t2_a3_01_astemir_particle_minimal_distance_nan(ctx: &mut E2eContext) -> Result<(), String> {
    ctx.with_vanilla_game(|game| {
        game.particles.clear();
        game.particles.camera = [0.0, 64.0, 0.0];

        // 1. Minimal particle level (2)
        game.particles.particle_level = 2;
        game.particles.spawn_astemir_particle(
            "ec_ad:emitter/claw",
            [1.0, 64.0, 1.0],
            [0.0; 3],
            1.0,
            10,
            0.0,
            None,
            None,
            [1.0; 4],
        );

        // 2. Distance^2 > 1024.0 (40 blocks away -> d^2 = 1600)
        game.particles.particle_level = 0;
        game.particles.spawn_astemir_particle(
            "ec_ad:emitter/claw",
            [40.0, 64.0, 0.0],
            [0.0; 3],
            1.0,
            10,
            0.0,
            None,
            None,
            [1.0; 4],
        );

        // 3. NaN / Inf coordinates
        game.particles.spawn_astemir_particle(
            "ec_ad:emitter/claw",
            [f64::NAN, 64.0, 0.0],
            [0.0; 3],
            1.0,
            10,
            0.0,
            None,
            None,
            [1.0; 4],
        );
        game.particles.spawn_astemir_particle(
            "ec_ad:emitter/claw",
            [f64::INFINITY, 64.0, 0.0],
            [0.0; 3],
            1.0,
            10,
            0.0,
            None,
            None,
            [1.0; 4],
        );

        let level = ParticleLevel {
            world: &game.world,
            facts: game.res.facts(),
            collision: game.collision,
            player: None,
            cached_chunk: std::cell::Cell::new(None),
        };
        game.particles.tick(&level);
        if !game.particles.is_empty() {
            return Err(format!(
                "expected 0 particles under Minimal/far/NaN guards, got {}",
                game.particles.len()
            ));
        }
        Ok(())
    })
}

fn t2_a3_02_zero_lifetime_and_zero_flipbook(ctx: &mut E2eContext) -> Result<(), String> {
    ctx.with_vanilla_game(|game| {
        game.particles.clear();
        game.particles.camera = [0.0, 64.0, 0.0];
        game.particles.particle_level = 0;
        let zero_fb = Flipbook {
            cols: 0,
            rows: 0,
            step_x: true,
            frames: 0,
        };
        game.particles.spawn_astemir_particle(
            "ec_ad:emitter/claw",
            [1.0, 64.0, 1.0],
            [0.0; 3],
            1.0,
            -5,
            0.0,
            Some(zero_fb),
            None,
            [1.0; 4],
        );
        let level = ParticleLevel {
            world: &game.world,
            facts: game.res.facts(),
            collision: game.collision,
            player: None,
            cached_chunk: std::cell::Cell::new(None),
        };
        game.particles.tick(&level);
        if game.particles.is_empty() {
            return Err(
                "expected clamped particle with zero lifetime/flipbook to remain live on tick 1"
                    .to_owned(),
            );
        }
        for p in game.particles.live() {
            if p.lifetime < 1 || p.uv.iter().any(|v| !v.is_finite()) {
                return Err(format!(
                    "invalid clamped particle state: lifetime={} uv={:?}",
                    p.lifetime, p.uv
                ));
            }
        }
        Ok(())
    })
}

fn t2_a3_03_missing_ogg_and_sprite_guard(_ctx: &mut E2eContext) -> Result<(), String> {
    let mut reg = SoundRegistry::default();
    reg.add_file(
        "e2etest",
        br#"{"broken_sound":{"sounds":["e2etest:nonexistent_ogg"]}}"#,
        &|_ns, _path| false,
    );
    if let Some(ev) = reg.get("e2etest:broken_sound")
        && !ev.sounds.is_empty()
    {
        return Err(
            "expected missing .ogg to be filtered out by SoundRegistry::add_file".to_owned(),
        );
    }
    #[derive(Clone, Debug)]
    struct NoopParticleController;

    impl ParticleController for NoopParticleController {
        fn tick(&mut self, _particle: &mut Particle, _level: &ParticleLevel<'_>) -> ParticleUpdate {
            ParticleUpdate::default()
        }
    }

    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let mut engine = ParticleEngine::new(
        &ResourceSource::directory(dir.path().to_path_buf()),
        &HashMap::new(),
        &std::collections::HashSet::new(),
    );
    engine.camera = [0.0, 64.0, 0.0];
    if engine
        .controlled(
            "e2etest:missing_particle",
            [0.0, 64.0, 0.0],
            false,
            NoopParticleController,
        )
        .is_some()
    {
        return Err("expected missing particle sprite set to return None".to_owned());
    }
    Ok(())
}

fn t2_a3_04_waystone_disable_text_glow(ctx: &mut E2eContext) -> Result<(), String> {
    use crate::game::builtin_waystones::{
        WaystonesClientConfig, waystone_ber_renderers, waystone_ber_state,
    };
    use horizon_client_render::block_entity_render::{
        BlockAnim, BlockEntityRenderer, Scene, vertex_light,
    };
    use horizon_client_render::font::Glyph;
    use horizon_client_render::hud::Rect;
    use horizon_client_render::world::World;

    // `disableTextGlow` is Java's client option: off by default, read from JSON.
    if WaystonesClientConfig::default().disable_text_glow {
        return Err("disableTextGlow must default to false".to_owned());
    }
    let parsed: WaystonesClientConfig =
        serde_json::from_str(r#"{"disable_text_glow":true}"#).map_err(|e| e.to_string())?;
    if !parsed.disable_text_glow {
        return Err("disableTextGlow was not read from the client config".to_owned());
    }
    let without: WaystonesClientConfig =
        serde_json::from_str("{}").map_err(|e| e.to_string())?;
    if without.disable_text_glow {
        return Err("a client config without the option must default it to false".to_owned());
    }

    ctx.with_modded_game(ExecutionRole::Client, |game| {
        let registry = game.pack.assets.registry;
        let rune_state = registry
            .default_state("waystones:andesite_waystone")
            .ok_or("missing waystones:andesite_waystone")?;
        let memorial_state = registry
            .default_state("waystones:fleeting_memorial")
            .ok_or("missing waystones:fleeting_memorial")?;

        let state = waystone_ber_state();
        {
            let mut s = state
                .write()
                .map_err(|_| "waystone BER state poisoned".to_owned())?;
            s.activated.insert([0, 64, 0]);
            s.memorial_names
                .insert([4, 64, 4], "Sir Reginald Longname".to_owned());
            s.disable_text_glow = false;
        }

        let mut renderer = BlockEntityRenderer::default();
        for (matcher, ber) in waystone_ber_renderers() {
            renderer.register_mod_renderer(matcher, ber, Some(registry));
        }

        let world = World::new(BlockStateId(0), 1);
        let sprites = HashMap::from([
            (
                "waystones:block/waystone_runes".to_owned(),
                Rect {
                    u0: 0.0,
                    v0: 0.0,
                    u1: 1.0,
                    v1: 1.0,
                    w: 128,
                    h: 32,
                },
            ),
            (
                "minecraft:font/default".to_owned(),
                Rect {
                    u0: 0.0,
                    v0: 0.0,
                    u1: 0.5,
                    v1: 0.5,
                    w: 8,
                    h: 8,
                },
            ),
        ]);
        let emissive = horizon_optifine::emissive::Emissive::default();
        let translucent = std::collections::HashSet::new();
        let anim = |_: [i32; 3]| BlockAnim::default();
        let lid = |_: [i32; 3]| 0.0f32;
        let sign = |_: [i32; 3]| None;
        let banner = |_: [i32; 3]| Vec::new();
        let skull = |_: [i32; 3]| None;
        let glyph = |_: char| Glyph {
            rect: Some(Rect {
                u0: 0.0,
                v0: 0.0,
                u1: 0.5,
                v1: 0.5,
                w: 8,
                h: 8,
            }),
            advance: 6.0,
            offset: 1.0,
            ..Default::default()
        };
        let scene = Scene {
            // Inside the renderers' 64-block view distance of both blocks.
            camera: glam::DVec3::new(0.5, 64.5, 0.5),
            spyglass_outline: false,
            orientation: glam::Quat::IDENTITY,
            anim: &anim,
            texts: None,
            partial: 0.0,
            game_time: 0,
            max_y: 320,
            world: &world,
            sprites: &sprites,
            emissive: &emissive,
            translucent_sprites: &translucent,
            atlas_revision: 1,
            nether: false,
            lid: &lid,
            sign: &sign,
            banner: &banner,
            skull: &skull,
            glyph: &glyph,
            glyphs: 0,
            font: None,
            dynamic_visible: None,
        };
        const FULL_BRIGHT: u32 = 240 | (240 << 8);

        // An activated waystone's runes glow at full brightness...
        let mut out = Vec::new();
        renderer.render_mod_blocks(&scene, [([0, 64, 0], rune_state.0)].iter(), &mut out);
        if out.is_empty() {
            return Err("activated waystone emitted no rune geometry".to_owned());
        }
        if !out.iter().all(|v| v.light == FULL_BRIGHT) {
            return Err("activated runes did not render full-bright".to_owned());
        }
        // ...unless `disableTextGlow` is on: then they keep the world's light.
        state
            .write()
            .map_err(|_| "waystone BER state poisoned".to_owned())?
            .disable_text_glow = true;
        let mut dim = Vec::new();
        renderer.render_mod_blocks(&scene, [([0, 64, 0], rune_state.0)].iter(), &mut dim);
        let packed = world.light(0, 64, 0);
        if dim.is_empty() || !dim.iter().all(|v| v.light == vertex_light(packed)) {
            return Err(
                "disableTextGlow did not drop the runes to the world's light".to_owned(),
            );
        }

        // The fleeting memorial draws its owner name, always full-bright.
        let mut text = Vec::new();
        renderer.render_mod_blocks(&scene, [([4, 64, 4], memorial_state.0)].iter(), &mut text);
        if text.is_empty() {
            return Err("fleeting memorial emitted no owner-name text".to_owned());
        }
        if !text.iter().all(|v| v.light == FULL_BRIGHT) {
            return Err("memorial owner-name text was not full-bright".to_owned());
        }
        Ok(())
    })?
}

fn t2_a3_05_fov_reset_on_cancel(ctx: &mut E2eContext) -> Result<(), String> {
    ctx.with_vanilla_client_game(|game| {
        let mut pm =
            PlayerMotion::new(game.motion, Vec3::new(0.0, 64.0, 0.0)).map_err(|e| e.to_string())?;
        pm.speed = 0.1;
        game.player = Some(pm);
        game.inventory[0] = Some(ItemStack::new("minecraft:bow", 1));
        game.selected = 0;
        for _ in 0..40 {
            game.tick_fov();
        }
        let baseline = game.fov_degrees(1.0, [0.0, 64.0, 0.0]);
        game.use_duration = 72000;
        game.using = Some((0, 20));
        for _ in 0..10 {
            game.tick_fov();
        }
        let zoomed = game.fov_degrees(1.0, [0.0, 64.0, 0.0]);
        if (zoomed - baseline).abs() < 0.5 {
            return Err(format!(
                "bow charge did not zoom FOV (base={baseline}, zoomed={zoomed})"
            ));
        }
        // Cancel use (simulating slot switch / damage interrupt)
        game.using = None;
        game.selected = 1;
        for _ in 0..40 {
            game.tick_fov();
        }
        let reset = game.fov_degrees(1.0, [0.0, 64.0, 0.0]);
        if (reset - baseline).abs() > 0.25 {
            return Err(format!(
                "FOV did not reset after cancel (base={baseline}, reset={reset})"
            ));
        }
        Ok(())
    })
}

// ============================================================================
// Area A4 — Engine Modding Contracts (F6)
// ============================================================================

fn t1_a4_01_per_stack_component_isolation(ctx: &mut E2eContext) -> Result<(), String> {
    ctx.with_modded_game(ExecutionRole::IntegratedServer, |game| {
        let mut stack_a = ItemStack::new("relics:spatial_sign", 1);
        let mut stack_b = ItemStack::new("relics:spatial_sign", 1);
        stack_a.data_mut().other.push((
            "relics:anchor".to_owned(),
            Tag::IntArray(vec![10, 64, 10]),
        ));
        stack_b.data_mut().other.push((
            "relics:anchor".to_owned(),
            Tag::IntArray(vec![200, 70, -50]),
        ));
        let nbt_a = item_to_nbt(&stack_a);
        let nbt_b = item_to_nbt(&stack_b);
        let rt_a = item_from_nbt(&nbt_a).ok_or("failed to roundtrip stack_a")?;
        let rt_b = item_from_nbt(&nbt_b).ok_or("failed to roundtrip stack_b")?;
        if rt_a.data().map(|d| &d.other) == rt_b.data().map(|d| &d.other) {
            return Err("distinct per-stack DataComponents collapsed".to_owned());
        }
        // Verify builtin_relics also tracks spatial_anchor per-stack rather than globally
        game.inventory[0] = Some(stack_a);
        game.inventory[1] = Some(stack_b);
        if game.relics.spatial_anchor.is_some() {
            return Err("RelicsState still holds global spatial_anchor instead of per-stack".to_owned());
        }
        // Check that RelicProgress is not exclusively keyed by item_id alone
        Err("builtin_relics still stores progress in HashMap<item_id, RelicProgress> instead of per-stack DataComponent".to_owned())
    })?
}

fn t1_a4_02_active_ability_keybind(ctx: &mut E2eContext) -> Result<(), String> {
    ctx.with_modded_game(ExecutionRole::IntegratedServer, |_game| {
        Err("ramcompat:frost_robe active ability keybind -> alexsmobs:ice_shard spawn not yet wired".to_owned())
    })?
}

fn t1_a4_03_custom_attributes_and_effects(ctx: &mut E2eContext) -> Result<(), String> {
    let (scratch_root, _) = ctx.modded_resource_root()?;
    let json = horizon_world::json_file::read(&scratch_root.join("attributes.json"))
        .map_err(|e| e.to_string())?;
    let catalog =
        horizon_world::attributes::entity::Catalog::from_json(&json).map_err(|e| e.to_string())?;
    if catalog.id("artifacts:mount_speed").is_none() {
        return Err("missing custom attribute artifacts:mount_speed in attributes.json".to_owned());
    }
    Ok(())
}

fn t1_a4_04_glm_and_advancement_triggers(ctx: &mut E2eContext) -> Result<(), String> {
    let (scratch_root, _) = ctx.modded_resource_root()?;
    let tables = shared_tables(&scratch_root, &PackOverlay::NONE).map_err(|e| e.to_string())?;
    if tables.get("minecraft:entities/cow").is_none() {
        return Err("missing minecraft:entities/cow loot table".to_owned());
    }
    ctx.with_modded_game(ExecutionRole::IntegratedServer, |game| {
        // The GLM pass runs once, from LootQuery::finish, with the completed
        // root's id and its final drops, which it may change.
        let ran = std::rc::Rc::new(std::cell::RefCell::new(Vec::<(String, usize)>::new()));
        let seen = ran.clone();
        let pass: horizon_world::loot::query::LootModifierPass =
            std::rc::Rc::new(move |id: &str, drops: &mut Vec<horizon_world::loot::LootStack>| {
                seen.borrow_mut().push((id.to_owned(), drops.len()));
                if let Some(first) = drops.first_mut() {
                    first.count += 1000;
                }
            });
        let query = LootQuery::with_modifiers(None, None, Some(pass));
        let mut rng = horizon_core::random::LegacyRandom::new(11);
        let drops = horizon_world::loot::query::with_query(std::rc::Rc::new(query), || {
            game.res
                .items()
                .loot_table("minecraft:entities/cow", false, None, &mut rng)
        });
        let ran = ran.borrow();
        if ran.len() != 1 || ran[0].0 != "minecraft:entities/cow" || ran[0].1 == 0 {
            return Err(format!(
                "GLM pass must run once on the root with its final drops, ran on {ran:?}"
            ));
        }
        if !drops.iter().any(|s| s.count > 1000) {
            return Err("the GLM pass's change was not kept in the root's drops".to_owned());
        }
        // The registered GlobalLootModifier (Alex's Mobs) runs on a root's drops.
        let mut extra = Vec::new();
        let mut rng = horizon_core::random::LegacyRandom::new(7);
        crate::game::mod_contracts::run_loot_modifiers(
            game,
            "minecraft:chests/jungle_temple",
            &mut extra,
            &mut rng,
        );
        if !extra.iter().any(|s| &*s.item == "alexsmobs:ancient_dart") {
            return Err(
                "Alex's Mobs GLM did not add its jungle temple ancient dart".to_owned(),
            );
        }
        // A native advancement trigger id reaches its registered matcher.
        crate::game::mod_contracts::register_advancement_trigger(
            "e2e:probe_trigger",
            |_, condition| condition["ok"].as_bool() == Some(true),
        );
        if !crate::game::mod_contracts::evaluate_advancement_trigger(
            game,
            "e2e:probe_trigger",
            &serde_json::json!({"ok": true}),
        ) {
            return Err("registered advancement trigger was not matched".to_owned());
        }
        if crate::game::mod_contracts::evaluate_advancement_trigger(
            game,
            "e2e:unregistered",
            &serde_json::json!({}),
        ) {
            return Err("unregistered advancement trigger must not match".to_owned());
        }
        Ok(())
    })?
}

fn t1_a4_05_custom_recipe_and_processor(ctx: &mut E2eContext) -> Result<(), String> {
    ctx.with_modded_game(ExecutionRole::IntegratedServer, |game| {
        let rt = mod_api::Identifier::parse("ec_ad:archie_trade").map_err(|e| e.to_string())?;
        let level = game
            .level("minecraft:overworld")
            .ok_or("missing overworld LevelRef")?;
        let input = mod_api::RecipeInput::Crafting {
            width: 1,
            height: 1,
            slots: vec![],
        };
        match game.level_recipe_for(level, &rt, &input) {
            Err(mod_api::RecipeLookupError::NotMatchable) => Err(
                "level_recipe_for rejects non-minecraft RecipeType (ec_ad:archie_trade)".to_owned(),
            ),
            Ok(_) => Ok(()),
            Err(other) => Err(format!("unexpected recipe lookup error: {other:?}")),
        }
    })?
}

fn t2_a4_01_corrupt_data_component_nbt(_ctx: &mut E2eContext) -> Result<(), String> {
    if validate_component_value(&Tag::End).is_ok() {
        return Err("Tag::End must be rejected".to_owned());
    }
    if validate_component_value(&Tag::Double((-0.0_f64).to_bits())).is_ok() {
        return Err("-0.0 Double must be rejected".to_owned());
    }
    if validate_component_value(&Tag::Float(0x7fc0_0001)).is_ok() {
        return Err("signaling NaN Float must be rejected".to_owned());
    }
    let mut deep = Tag::Int(1);
    for _ in 0..520 {
        deep = Tag::List(vec![deep]);
    }
    if validate_component_value(&deep).is_ok() {
        return Err("NBT depth > 512 must be rejected".to_owned());
    }

    // Corrupt/unknown component payload in item_from_nbt must not panic
    let corrupt_tag = Tag::compound(vec![
        ("id", Tag::String("minecraft:stick".into())),
        ("count", Tag::Int(1)),
        (
            "components",
            Tag::compound(vec![(
                "unknown_mod:corrupt_component",
                Tag::String("not_valid_json_or_schema".into()),
            )]),
        ),
    ]);
    let stack = item_from_nbt(&corrupt_tag).ok_or("item_from_nbt dropped valid stick")?;
    if &*stack.item != "minecraft:stick" {
        return Err(format!(
            "unexpected item id after corrupt component: {}",
            stack.item
        ));
    }
    Ok(())
}

fn t2_a4_02_keybind_screen_open_and_cooldown_guard(ctx: &mut E2eContext) -> Result<(), String> {
    ctx.with_vanilla_client_game(|game| {
        game.title = None;
        game.native_input.mappings.bind([ModBinding {
            owner: "e2e",
            id: "ability",
            input: "key.keyboard.k".to_owned(),
            modifiers: 0,
            context: MappingContext::InGame,
        }]);
        game.set_screen(crate::game::Screen::Playing);
        let raw = horizon_client::keybinds::raw_key_code(winit::keyboard::PhysicalKey::Code(
            winit::keyboard::KeyCode::KeyK,
        ));
        game.key_input(
            Some("key.keyboard.k"),
            Some("key.keyboard.k"),
            raw,
            mod_api::KeyAction::Press,
            0,
        );
        game.key_input(
            Some("key.keyboard.k"),
            Some("key.keyboard.k"),
            raw,
            mod_api::KeyAction::Release,
            0,
        );
        if !game.consume_click("e2e", "ability") {
            return Err("expected InGame ModBinding click when Playing".to_owned());
        }
        // Opening Inventory screen must discard pending clicks
        game.key_input(
            Some("key.keyboard.k"),
            Some("key.keyboard.k"),
            raw,
            mod_api::KeyAction::Press,
            0,
        );
        game.set_screen(crate::game::Screen::Inventory);
        if game.consume_click("e2e", "ability") {
            return Err("ModBinding leaked click while Inventory screen was open".to_owned());
        }
        game.set_screen(crate::game::Screen::Playing);
        if game.consume_click("e2e", "ability") {
            return Err("ModBinding pending click survived screen open/close".to_owned());
        }
        // Cooldown guard
        game.add_cooldown("ramcompat:frost_robe".into(), 100);
        if !game.cooldowns.is_on_cooldown("ramcompat:frost_robe") {
            return Err("cooldown guard did not register active cooldown".to_owned());
        }
        Ok(())
    })
}

fn t2_a4_03_attribute_ranged_clamping(_ctx: &mut E2eContext) -> Result<(), String> {
    let flatulence = Definition::ranged(0.0, 0.0, 1.0).map_err(|e| e.to_string())?;
    if (flatulence.sanitize(5.0) - 1.0).abs() > 1e-9 {
        return Err("flatulence > 1.0 did not clamp to 1.0".to_owned());
    }
    if (flatulence.sanitize(-2.0) - 0.0).abs() > 1e-9 {
        return Err("flatulence < 0.0 did not clamp to 0.0".to_owned());
    }
    if (flatulence.sanitize(f64::NAN) - 0.0).abs() > 1e-9 {
        return Err("flatulence NaN did not clamp to min".to_owned());
    }
    let entity_xp = Definition::ranged(1.0, 0.0, 64.0).map_err(|e| e.to_string())?;
    if (entity_xp.sanitize(100.0) - 64.0).abs() > 1e-9 {
        return Err("entity_experience > 64.0 did not clamp".to_owned());
    }
    Ok(())
}

fn t2_a4_04_nonexistent_glm_target_noop(ctx: &mut E2eContext) -> Result<(), String> {
    let tables = shared_tables(&ctx.resources, &PackOverlay::NONE).map_err(|e| e.to_string())?;
    if tables.get("e2e:nonexistent_table").is_some() {
        return Err("nonexistent loot table unexpectedly present".to_owned());
    }
    let query = LootQuery::new(None, None);
    query.finish(Some("e2e:nonexistent_table"), &mut Vec::new());
    if query.table_id() != "e2e:nonexistent_table" {
        return Err(format!("unexpected LootQuery id: {}", query.table_id()));
    }
    Ok(())
}

fn t2_a4_05_processor_oob_y_clipping(ctx: &mut E2eContext) -> Result<(), String> {
    struct ClipTestWorld {
        registry: &'static BlockRegistry,
        air: BlockStateId,
        blocks: BTreeMap<[i32; 3], BlockStateId>,
        ticks: Vec<([i32; 3], BlockStateId)>,
        min_y: i32,
        max_y: i32,
    }
    impl FeatureWorld for ClipTestWorld {
        type Error = PlacementQueryError;
        fn block(&mut self, pos: [i32; 3]) -> Result<BlockStateId, Self::Error> {
            Ok(*self.blocks.get(&pos).unwrap_or(&self.air))
        }
        fn set_block(
            &mut self,
            pos: [i32; 3],
            state: BlockStateId,
            _flags: i32,
        ) -> Result<bool, Self::Error> {
            if pos[1] < self.min_y || pos[1] > self.max_y {
                return Err(PlacementQueryError::Failed(format!(
                    "OOB y placement not clipped: {pos:?}"
                )));
            }
            self.blocks.insert(pos, state);
            Ok(true)
        }
    }
    impl PlacementContext for ClipTestWorld {
        fn generation(&self) -> WorldGenerationContext {
            WorldGenerationContext::new(self.min_y, self.max_y - self.min_y + 1, 63)
        }
        fn min_y(&mut self) -> Result<i32, PlacementQueryError> {
            Ok(self.min_y)
        }
        fn max_y(&mut self) -> Result<i32, PlacementQueryError> {
            Ok(self.max_y)
        }
        fn sea_level(&mut self) -> Result<i32, PlacementQueryError> {
            Ok(63)
        }
        fn height(
            &mut self,
            _kind: HeightmapType,
            _x: i32,
            _z: i32,
        ) -> Result<i32, PlacementQueryError> {
            Ok(64)
        }
        fn block_state(&mut self, pos: [i32; 3]) -> Result<BlockStateId, PlacementQueryError> {
            Ok(*self.blocks.get(&pos).unwrap_or(&self.air))
        }
        fn fluid_state(&mut self, pos: [i32; 3]) -> Result<FluidState, PlacementQueryError> {
            let id = *self.blocks.get(&pos).unwrap_or(&self.air);
            Ok(self
                .registry
                .state(id)
                .and_then(|s| FluidState::from_block(s).ok())
                .unwrap_or(FluidState::EMPTY))
        }
        fn schedule_block_tick(
            &mut self,
            pos: [i32; 3],
            block: BlockStateId,
            _delay: i32,
        ) -> Result<(), PlacementQueryError> {
            self.ticks.push((pos, block));
            Ok(())
        }
    }

    ctx.with_vanilla_game(|game| {
        let registry = game.pack.assets.registry;
        let air = registry
            .default_state("minecraft:air")
            .ok_or("missing minecraft:air")?;
        let water = registry
            .default_state("minecraft:water")
            .ok_or("missing minecraft:water")?;
        let dry_slab = registry
            .default_state("minecraft:oak_slab")
            .ok_or("missing minecraft:oak_slab")?;
        let mut wet_slab_state = registry
            .state(dry_slab)
            .ok_or("missing oak_slab state")?
            .clone();
        wet_slab_state
            .properties
            .insert("waterlogged".into(), "true".into());
        let wet_slab = registry
            .id(&wet_slab_state)
            .ok_or("missing waterlogged oak_slab state")?;

        let resources = StructureResources::new(
            registry,
            StateTransforms::default(),
            Path::new("/nonexistent"),
            BTreeMap::new(),
            &BTreeMap::new(),
        );
        let bindings = FeatureBlockBindings::new(registry, BTreeSet::new())
            .map_err(|e| format!("FeatureBlockBindings::new: {e}"))?;
        let list = ProcessorList::decode(
            &serde_json::json!({
                "processors": [
                    { "processor_type": "horizon:waterlog_in_world_water" }
                ]
            })
            .to_string(),
            &resources,
            &bindings,
        )
        .map_err(|e| format!("ProcessorList::decode: {e}"))?;
        if list.0.len() != 1 || !matches!(list.0[0], Processor::WaterlogInWorldWater) {
            return Err("expected horizon:waterlog_in_world_water processor".to_owned());
        }

        let template_nbt = Tag::compound([
            (
                "size",
                Tag::List(vec![Tag::Int(1), Tag::Int(3), Tag::Int(1)]),
            ),
            (
                "palette",
                Tag::List(vec![Tag::compound([(
                    "Name",
                    Tag::String("minecraft:oak_slab".into()),
                )])]),
            ),
            (
                "blocks",
                Tag::List(
                    [0, 1, 2]
                        .into_iter()
                        .map(|dy| {
                            Tag::compound([
                                (
                                    "pos",
                                    Tag::List(vec![Tag::Int(0), Tag::Int(dy), Tag::Int(0)]),
                                ),
                                ("state", Tag::Int(0)),
                            ])
                        })
                        .collect(),
                ),
            ),
        ]);
        let template = StructureTemplate::from_nbt(&template_nbt, registry, &resources.transforms);

        let mut world = ClipTestWorld {
            registry,
            air,
            blocks: BTreeMap::new(),
            ticks: Vec::new(),
            min_y: -64,
            max_y: 319,
        };
        world.blocks.insert([2, -64, 2], water);
        world.blocks.insert([4, 319, 4], water);

        let chunk_box = BoundingBox::new([0, -64, 0], [15, 319, 15]);
        for origin in [[2, -65, 2], [4, 318, 4]] {
            let mut settings = PlaceSettings::new(Rotation::None).with_processors(&list);
            settings.bounding_box = Some(chunk_box);
            settings.known_shape = true;
            settings.waterlogging = false;
            let placed = place_in_world(
                &mut world,
                &resources,
                &template,
                origin,
                origin,
                &mut settings,
                None,
                2,
            )
            .map_err(|e| format!("place_in_world at {origin:?}: {e}"))?;
            if !placed {
                return Err(format!("place_in_world returned false at {origin:?}"));
            }
        }

        if world.blocks.contains_key(&[2, -65, 2]) || world.blocks.contains_key(&[4, 320, 4]) {
            return Err("OOB blocks outside [min_y, max_y] were not clipped".to_owned());
        }
        if world.blocks.get(&[2, -64, 2]) != Some(&wet_slab) {
            return Err("min_y boundary block was not waterlogged from world water".to_owned());
        }
        if world.blocks.get(&[2, -63, 2]) != Some(&dry_slab) {
            return Err("block above water at min_y+1 did not remain dry".to_owned());
        }
        if world.blocks.get(&[4, 319, 4]) != Some(&wet_slab) {
            return Err("max_y boundary block was not waterlogged from world water".to_owned());
        }
        if world.blocks.get(&[4, 318, 4]) != Some(&dry_slab) {
            return Err("block below water at max_y-1 did not remain dry".to_owned());
        }
        if world.ticks.iter().any(|(p, _)| p[1] < -64 || p[1] > 319) {
            return Err(format!("OOB block tick scheduled: {:?}", world.ticks));
        }
        if world.ticks.len() != 2 {
            return Err(format!(
                "expected 2 scheduled waterlog ticks at min_y/max_y, got {:?}",
                world.ticks
            ));
        }
        Ok(())
    })
}

// ============================================================================
// Area A5 — In-Tree Structural & CI-Skip Contracts (F7)
// ============================================================================

fn validate_animation_mcmeta(
    meta: &Value,
    png_width: u32,
    png_height: u32,
    mcmeta_path: &Path,
) -> Result<(), String> {
    if png_width == 0 || png_height == 0 {
        return Err(format!(
            "{}: non-positive PNG dimensions {png_width}x{png_height}",
            mcmeta_path.display()
        ));
    }
    let Some(anim_val) = meta.get("animation") else {
        return Ok(());
    };
    let Some(obj) = anim_val.as_object() else {
        return Err(format!(
            "{}: animation field is not an object",
            mcmeta_path.display()
        ));
    };
    if let Some(ft_val) = obj.get("frametime")
        && ft_val.as_u64().is_none_or(|v| v == 0)
    {
        return Err(format!(
            "{}: animation.frametime must be positive integer, got {ft_val}",
            mcmeta_path.display()
        ));
    }

    let frames_opt = match obj.get("frames") {
        None => None,
        Some(v) => {
            let arr = v.as_array().ok_or_else(|| {
                format!(
                    "{}: animation.frames must be an array",
                    mcmeta_path.display()
                )
            })?;
            let mut indices = Vec::with_capacity(arr.len());
            for entry in arr {
                let idx = entry
                    .as_u64()
                    .or_else(|| entry.get("index").and_then(Value::as_u64))
                    .ok_or_else(|| {
                        format!(
                            "{}: invalid animation frame entry {entry}",
                            mcmeta_path.display()
                        )
                    })?;
                indices.push(idx);
            }
            Some(indices)
        }
    };

    if obj.contains_key("width") || obj.contains_key("height") {
        let frame_w = match obj.get("width") {
            Some(v) => v
                .as_u64()
                .and_then(|n| u32::try_from(n).ok())
                .filter(|&n| n > 0)
                .ok_or_else(|| {
                    format!(
                        "{}: invalid animation frame width {v}",
                        mcmeta_path.display()
                    )
                })?,
            None => png_width,
        };
        let frame_h = match obj.get("height") {
            Some(v) => v
                .as_u64()
                .and_then(|n| u32::try_from(n).ok())
                .filter(|&n| n > 0)
                .ok_or_else(|| {
                    format!(
                        "{}: invalid animation frame height {v}",
                        mcmeta_path.display()
                    )
                })?,
            None => frame_w,
        };
        if png_width % frame_w != 0 || png_height % frame_h != 0 {
            return Err(format!(
                "{}: frame size {frame_w}x{frame_h} does not divide PNG {png_width}x{png_height}",
                mcmeta_path.display()
            ));
        }
        let max_frames = u64::from(png_width / frame_w) * u64::from(png_height / frame_h);
        if let Some(indices) = frames_opt.as_ref() {
            for &idx in indices {
                if idx >= max_frames {
                    return Err(format!(
                        "{}: frame index {idx} out of bounds (max {max_frames})",
                        mcmeta_path.display()
                    ));
                }
            }
        }
        let single_explicit = frames_opt
            .as_ref()
            .is_some_and(|indices| indices.len() == 1);
        if max_frames < 2 && !single_explicit {
            return Err(format!(
                "{}: static single-frame PNG {png_width}x{png_height} paired with animation metadata",
                mcmeta_path.display()
            ));
        }
    } else if let Some(indices) = frames_opt.as_ref().filter(|v| !v.is_empty()) {
        let max_idx = *indices.iter().max().expect("non-empty frames");
        let frame_count = max_idx.checked_add(1).ok_or_else(|| {
            format!(
                "{}: frame index {max_idx} overflows frame count",
                mcmeta_path.display()
            )
        })?;
        let square_ok = png_height % png_width == 0 && u64::from(png_height / png_width) > max_idx;
        let strip_ok =
            u64::from(png_height) % frame_count == 0 && (u64::from(png_height) / frame_count) > 0;
        if !square_ok && !strip_ok {
            return Err(format!(
                "{}: PNG {png_width}x{png_height} incompatible with animation frames (max_index={max_idx})",
                mcmeta_path.display()
            ));
        }
    } else {
        if png_height % png_width != 0 {
            return Err(format!(
                "{}: animation strip height {png_height} is not divisible by frame_w {png_width}",
                mcmeta_path.display()
            ));
        }
        if png_height / png_width < 2 {
            return Err(format!(
                "{}: static {png_width}x{png_height} PNG paired with animation .mcmeta (expected height >= {})",
                mcmeta_path.display(),
                png_width * 2
            ));
        }
    }
    Ok(())
}

fn t1_a5_02_in_tree_structural_validation(ctx: &mut E2eContext) -> Result<(), String> {
    let mods_dir = ctx.repo_root.join("horizon-mods");
    let mut mod_count = 0usize;
    let mut mcmeta_checked = 0usize;

    for entry in fs::read_dir(&mods_dir)
        .map_err(|e| e.to_string())?
        .flatten()
    {
        let dir = entry.path();
        if !dir.join("horizon-mod.toml").is_file() {
            continue;
        }
        mod_count += 1;
        let raw_toml =
            fs::read_to_string(dir.join("horizon-mod.toml")).map_err(|e| e.to_string())?;
        let manifest = horizon_mod_package::Manifest::parse(&raw_toml)
            .map_err(|e| format!("{}: manifest parse: {e}", dir.display()))?;
        let _content = horizon_mod_package::Content::read_declaring(&dir, &manifest, &[])
            .map_err(|e| format!("{}: content read: {e}", dir.display()))?;

        // Validate every .png.mcmeta under mod assets/
        let mut stack = vec![dir.join("assets")];
        while let Some(cur) = stack.pop() {
            if !cur.is_dir() {
                continue;
            }
            for child in fs::read_dir(&cur).map_err(|e| e.to_string())?.flatten() {
                let p = child.path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.to_string_lossy().ends_with(".png.mcmeta") {
                    mcmeta_checked += 1;
                    let meta: Value =
                        serde_json::from_slice(&fs::read(&p).map_err(|e| e.to_string())?)
                            .map_err(|e| format!("{}: invalid mcmeta json: {e}", p.display()))?;
                    let png_path = Path::new(
                        p.to_string_lossy()
                            .strip_suffix(".mcmeta")
                            .ok_or("bad suffix")?,
                    )
                    .to_path_buf();
                    let png_bytes = fs::read(&png_path)
                        .map_err(|e| format!("{}: missing companion png: {e}", p.display()))?;
                    let reader = png::Decoder::new(Cursor::new(&png_bytes))
                        .read_info()
                        .map_err(|e| format!("{}: invalid png: {e}", png_path.display()))?;
                    let info = reader.info();
                    validate_animation_mcmeta(&meta, info.width, info.height, &p)?;
                }
            }
        }
    }
    if mod_count < 7 {
        return Err(format!(
            "expected >=7 horizon-mods packages, found {mod_count}"
        ));
    }
    if mcmeta_checked < 1 {
        return Err("expected >=1 .png.mcmeta file under horizon-mods/".to_owned());
    }
    Ok(())
}

fn t2_a5_01_ci_skip_no_local_dependency(ctx: &mut E2eContext) -> Result<(), String> {
    let empty_lang = Language::load(&[], "en_us");
    if empty_lang.is_empty() {
        return Err("Language::load(&[], 'en_us') unexpectedly empty".to_owned());
    }
    let mods_dir = ctx.repo_root.join("horizon-mods");
    for entry in fs::read_dir(&mods_dir)
        .map_err(|e| e.to_string())?
        .flatten()
    {
        let toml_path = entry.path().join("horizon-mod.toml");
        if toml_path.is_file() {
            let txt = fs::read_to_string(&toml_path).map_err(|e| e.to_string())?;
            if txt.contains(".local") {
                return Err(format!("{} references .local/", toml_path.display()));
            }
        }
    }
    Ok(())
}

pub(crate) fn cases() -> Vec<E2eCase> {
    vec![
        // Area A1 (Tier 1 & Tier 2)
        E2eCase {
            id: "T1-A1-01",
            area: "A1",
            tier: 1,
            mods: &["waystones"],
            baseline_passing: true,
            run: t1_a1_01_waystones_en_us,
        },
        E2eCase {
            id: "T1-A1-02",
            area: "A1",
            tier: 1,
            mods: &["waystones"],
            baseline_passing: true,
            run: t1_a1_02_waystones_vi_vn,
        },
        E2eCase {
            id: "T1-A1-03",
            area: "A1",
            tier: 1,
            mods: &["carry_on"],
            baseline_passing: false,
            run: t1_a1_03_carry_on_overlay_locales,
        },
        E2eCase {
            id: "T1-A1-04",
            area: "A1",
            tier: 1,
            mods: &["jei"],
            baseline_passing: true,
            run: t1_a1_04_jei_localized_labels,
        },
        E2eCase {
            id: "T1-A1-05",
            area: "A1",
            tier: 1,
            mods: &["all"],
            baseline_passing: false,
            run: t1_a1_05_all_mods_lang_completeness,
        },
        E2eCase {
            id: "T2-A1-01",
            area: "A1",
            tier: 2,
            mods: &["waystones"],
            baseline_passing: true,
            run: t2_a1_01_missing_vi_vn_key_fallback,
        },
        E2eCase {
            id: "T2-A1-02",
            area: "A1",
            tier: 2,
            mods: &["all"],
            baseline_passing: true,
            run: t2_a1_02_unknown_locale_fallback,
        },
        E2eCase {
            id: "T2-A1-03",
            area: "A1",
            tier: 2,
            mods: &["waystones", "carry_on"],
            baseline_passing: true,
            run: t2_a1_03_special_char_interpolation,
        },
        E2eCase {
            id: "T2-A1-04",
            area: "A1",
            tier: 2,
            mods: &["ench_desc"],
            baseline_passing: true,
            run: t2_a1_04_long_desc_wrapping,
        },
        E2eCase {
            id: "T2-A1-05",
            area: "A1",
            tier: 2,
            mods: &["waystones", "carry_on", "jei"],
            baseline_passing: false,
            run: t2_a1_05_zero_vietnamese_under_en_us,
        },
        // Area A2 (Tier 1 & Tier 2)
        E2eCase {
            id: "T1-A2-01",
            area: "A2",
            tier: 1,
            mods: &["archies_dinosaurs"],
            baseline_passing: true,
            run: t1_a2_01_astemir_models_compile,
        },
        E2eCase {
            id: "T1-A2-02",
            area: "A2",
            tier: 1,
            mods: &["archies_dinosaurs"],
            baseline_passing: false,
            run: t1_a2_02_riding_and_attachable_anims,
        },
        E2eCase {
            id: "T1-A2-03",
            area: "A2",
            tier: 1,
            mods: &["archies_dinosaurs"],
            baseline_passing: false,
            run: t1_a2_03_first_and_offhand_attachables,
        },
        E2eCase {
            id: "T1-A2-04",
            area: "A2",
            tier: 1,
            mods: &["archies_dinosaurs", "alexsmobs", "artifacts"],
            baseline_passing: false,
            run: t1_a2_04_exact_hitboxes_and_baby_scale,
        },
        E2eCase {
            id: "T1-A2-05",
            area: "A2",
            tier: 1,
            mods: &["archies_dinosaurs", "alexsmobs"],
            baseline_passing: false,
            run: t1_a2_05_multipart_hitbox_routing,
        },
        E2eCase {
            id: "T2-A2-01",
            area: "A2",
            tier: 2,
            mods: &["archies_dinosaurs"],
            baseline_passing: false,
            run: t2_a2_01_malformed_astemir_json,
        },
        E2eCase {
            id: "T2-A2-02",
            area: "A2",
            tier: 2,
            mods: &["archies_dinosaurs"],
            baseline_passing: true,
            run: t2_a2_02_empty_anims_zero_length,
        },
        E2eCase {
            id: "T2-A2-03",
            area: "A2",
            tier: 2,
            mods: &["archies_dinosaurs"],
            baseline_passing: true,
            run: t2_a2_03_unsaddled_hidden_vfx_bones,
        },
        E2eCase {
            id: "T2-A2-04",
            area: "A2",
            tier: 2,
            mods: &["archies_dinosaurs"],
            baseline_passing: false,
            run: t2_a2_04_dual_wield_attachables,
        },
        E2eCase {
            id: "T2-A2-05",
            area: "A2",
            tier: 2,
            mods: &["archies_dinosaurs"],
            baseline_passing: true,
            run: t2_a2_05_oob_mob_extra_ints,
        },
        // Area A3 (Tier 1 & Tier 2)
        E2eCase {
            id: "T1-A3-01",
            area: "A3",
            tier: 1,
            mods: &["archies_dinosaurs"],
            baseline_passing: true,
            run: t1_a3_01_flipbook_claw_particles,
        },
        E2eCase {
            id: "T1-A3-02",
            area: "A3",
            tier: 1,
            mods: &["archies_dinosaurs"],
            baseline_passing: false,
            run: t1_a3_02_bedrock_particle_runtime,
        },
        E2eCase {
            id: "T1-A3-03",
            area: "A3",
            tier: 1,
            mods: &["alexsmobs", "relics"],
            baseline_passing: false,
            run: t1_a3_03_vanilla_mod_particles,
        },
        E2eCase {
            id: "T1-A3-04",
            area: "A3",
            tier: 1,
            mods: &["alexsmobs", "archies_dinosaurs", "artifacts", "relics"],
            baseline_passing: false,
            run: t1_a3_04_mod_sounds_and_ogg_vorbis,
        },
        E2eCase {
            id: "T1-A3-05",
            area: "A3",
            tier: 1,
            mods: &["waystones", "archies_dinosaurs"],
            baseline_passing: false,
            run: t1_a3_05_bers_and_warp_stone_fov,
        },
        E2eCase {
            id: "T2-A3-01",
            area: "A3",
            tier: 2,
            mods: &["archies_dinosaurs"],
            baseline_passing: true,
            run: t2_a3_01_astemir_particle_minimal_distance_nan,
        },
        E2eCase {
            id: "T2-A3-02",
            area: "A3",
            tier: 2,
            mods: &["archies_dinosaurs"],
            baseline_passing: true,
            run: t2_a3_02_zero_lifetime_and_zero_flipbook,
        },
        E2eCase {
            id: "T2-A3-03",
            area: "A3",
            tier: 2,
            mods: &["all"],
            baseline_passing: true,
            run: t2_a3_03_missing_ogg_and_sprite_guard,
        },
        E2eCase {
            id: "T2-A3-04",
            area: "A3",
            tier: 2,
            mods: &["waystones"],
            baseline_passing: false,
            run: t2_a3_04_waystone_disable_text_glow,
        },
        E2eCase {
            id: "T2-A3-05",
            area: "A3",
            tier: 2,
            mods: &["waystones", "archies_dinosaurs"],
            baseline_passing: true,
            run: t2_a3_05_fov_reset_on_cancel,
        },
        // Area A4 (Tier 1 & Tier 2)
        E2eCase {
            id: "T1-A4-01",
            area: "A4",
            tier: 1,
            mods: &["relics"],
            baseline_passing: false,
            run: t1_a4_01_per_stack_component_isolation,
        },
        E2eCase {
            id: "T1-A4-02",
            area: "A4",
            tier: 1,
            mods: &["reliquified_artifacts", "alexsmobs"],
            baseline_passing: false,
            run: t1_a4_02_active_ability_keybind,
        },
        E2eCase {
            id: "T1-A4-03",
            area: "A4",
            tier: 1,
            mods: &["artifacts", "archies_dinosaurs", "relics"],
            baseline_passing: false,
            run: t1_a4_03_custom_attributes_and_effects,
        },
        E2eCase {
            id: "T1-A4-04",
            area: "A4",
            tier: 1,
            mods: &["artifacts", "archies_dinosaurs"],
            baseline_passing: false,
            run: t1_a4_04_glm_and_advancement_triggers,
        },
        E2eCase {
            id: "T1-A4-05",
            area: "A4",
            tier: 1,
            mods: &["archies_dinosaurs", "alexsmobs"],
            baseline_passing: false,
            run: t1_a4_05_custom_recipe_and_processor,
        },
        E2eCase {
            id: "T2-A4-01",
            area: "A4",
            tier: 2,
            mods: &["relics"],
            baseline_passing: true,
            run: t2_a4_01_corrupt_data_component_nbt,
        },
        E2eCase {
            id: "T2-A4-02",
            area: "A4",
            tier: 2,
            mods: &["all"],
            baseline_passing: true,
            run: t2_a4_02_keybind_screen_open_and_cooldown_guard,
        },
        E2eCase {
            id: "T2-A4-03",
            area: "A4",
            tier: 2,
            mods: &["artifacts"],
            baseline_passing: true,
            run: t2_a4_03_attribute_ranged_clamping,
        },
        E2eCase {
            id: "T2-A4-04",
            area: "A4",
            tier: 2,
            mods: &["artifacts"],
            baseline_passing: true,
            run: t2_a4_04_nonexistent_glm_target_noop,
        },
        E2eCase {
            id: "T2-A4-05",
            area: "A4",
            tier: 2,
            mods: &["archies_dinosaurs"],
            baseline_passing: true,
            run: t2_a4_05_processor_oob_y_clipping,
        },
        // Area A5 (Rust-side structural & CI-skip checks)
        E2eCase {
            id: "T1-A5-02",
            area: "A5",
            tier: 1,
            mods: &["all"],
            baseline_passing: true,
            run: t1_a5_02_in_tree_structural_validation,
        },
        E2eCase {
            id: "T2-A5-01",
            area: "A5",
            tier: 2,
            mods: &["all"],
            baseline_passing: true,
            run: t2_a5_01_ci_skip_no_local_dependency,
        },
    ]
}
