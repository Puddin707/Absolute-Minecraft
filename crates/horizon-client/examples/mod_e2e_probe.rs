//! Layer A content & asset probe for the 4-tier E2E mod parity suite.
//!
//! cargo run --offline --profile fast -p horizon-client-lib --example mod_e2e_probe -- \
//!   --resources .local/horizon-client/26.3 --mods-dir horizon-mods --out out.json --work scratch
extern crate horizon_client_lib as horizon_client;

use horizon_client::{
    Result,
    assets::Assets,
    blocks::BlockFacts,
    crafting::Recipes,
    enchant::Enchantments,
    items::Items,
    lang::{Language, ResourceSource as LangResourceSource, read_lang_file},
    mod_content::{self, ContentMod},
    resource_source::ResourceSource,
    sound_events::SoundRegistry,
    stations::{Smithing, StationRecipes},
};
use horizon_world::{loot::PackOverlay, registry::BlockStateId};
use serde_json::{Map, Value, json};
use std::{
    collections::{BTreeSet, HashMap},
    fs,
    io::Cursor,
    path::{Path, PathBuf},
};

struct CliArgs {
    resources: PathBuf,
    mods_dir: PathBuf,
    mods_dir_explicit: bool,
    out: PathBuf,
    work: Option<PathBuf>,
    only_mods: BTreeSet<String>,
    require_local: bool,
}

fn parse_args() -> Result<CliArgs> {
    let mut resources = PathBuf::from(".local/horizon-client/26.3");
    let mut mods_dir = PathBuf::from("horizon-mods");
    let mut mods_dir_explicit = false;
    let mut out: Option<PathBuf> = None;
    let mut work: Option<PathBuf> = None;
    let mut only_mods = BTreeSet::new();
    let mut require_local = false;

    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--resources" => {
                let v = it.next().ok_or("missing value for --resources")?;
                resources = PathBuf::from(v);
            }
            "--mods-dir" => {
                let v = it.next().ok_or("missing value for --mods-dir")?;
                mods_dir = PathBuf::from(v);
                mods_dir_explicit = true;
            }
            "--out" => {
                let v = it.next().ok_or("missing value for --out")?;
                out = Some(PathBuf::from(v));
            }
            "--work" => {
                let v = it.next().ok_or("missing value for --work")?;
                work = Some(PathBuf::from(v));
            }
            "--mod" => {
                let v = it.next().ok_or("missing value for --mod")?;
                only_mods.insert(v);
            }
            "--require-local" => {
                require_local = true;
            }
            other => {
                return Err(format!("unknown argument: {other}").into());
            }
        }
    }

    let out = out.ok_or("usage: mod_e2e_probe --out <json_path> [--resources <path>] [--mods-dir <path>] [--work <scratch_dir>] [--mod <id>] [--require-local]")?;
    Ok(CliArgs {
        resources,
        mods_dir,
        mods_dir_explicit,
        out,
        work,
        only_mods,
        require_local,
    })
}

struct LangSourceAdapter<'a> {
    source: &'a ResourceSource,
}

impl LangResourceSource for LangSourceAdapter<'_> {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        self.source.read(path).ok()
    }

    fn exists(&self, path: &str) -> bool {
        self.source.contains(path)
    }

    fn namespaces(&self) -> Vec<String> {
        self.source.namespaces("assets")
    }
}

fn write_json(path: &Path, value: &Value) -> Result<()> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, serde_json::to_vec_pretty(value)?)?;
    Ok(())
}

fn server_load() -> horizon_world::native_load_context::LoadContext {
    use horizon_world::native_load_context::{DataLoadOrigin, LoadContext, LoadInputs};
    LoadContext::new(
        DataLoadOrigin::ServerDataLoad,
        std::sync::Arc::new(LoadInputs::new(Default::default(), Default::default())),
        [],
    )
}

fn is_astemir_model_json(bytes: &[u8]) -> bool {
    let Ok(val) = serde_json::from_slice::<Value>(bytes) else {
        return false;
    };
    val.get("bones").is_some_and(Value::is_array) && val.get("texture_width").is_some()
}

fn has_vorbis_id_header(bytes: &[u8]) -> bool {
    bytes.starts_with(b"OggS") && bytes.windows(7).any(|w| w == b"\x01vorbis")
}

fn validate_animation_mcmeta(
    meta: &Value,
    png_width: u32,
    png_height: u32,
) -> std::result::Result<(), String> {
    if png_width == 0 || png_height == 0 {
        return Err(format!(
            "non-positive PNG dimensions {png_width}x{png_height}"
        ));
    }
    let Some(anim_val) = meta.get("animation") else {
        return Ok(());
    };
    let Some(obj) = anim_val.as_object() else {
        return Err("animation field is not an object".to_owned());
    };
    if let Some(ft_val) = obj.get("frametime")
        && ft_val.as_u64().is_none_or(|v| v == 0)
    {
        return Err(format!(
            "animation.frametime must be positive integer, got {ft_val}"
        ));
    }

    let frames_opt = match obj.get("frames") {
        None => None,
        Some(v) => {
            let arr = v
                .as_array()
                .ok_or_else(|| "animation.frames must be an array".to_owned())?;
            let mut indices = Vec::with_capacity(arr.len());
            for entry in arr {
                let idx = entry
                    .as_u64()
                    .or_else(|| entry.get("index").and_then(Value::as_u64))
                    .ok_or_else(|| format!("invalid animation frame entry {entry}"))?;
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
                .ok_or_else(|| format!("invalid animation frame width {v}"))?,
            None => png_width,
        };
        let frame_h = match obj.get("height") {
            Some(v) => v
                .as_u64()
                .and_then(|n| u32::try_from(n).ok())
                .filter(|&n| n > 0)
                .ok_or_else(|| format!("invalid animation frame height {v}"))?,
            None => frame_w,
        };
        if png_width % frame_w != 0 || png_height % frame_h != 0 {
            return Err(format!(
                "frame size {frame_w}x{frame_h} does not divide PNG {png_width}x{png_height}"
            ));
        }
        let max_frames = u64::from(png_width / frame_w) * u64::from(png_height / frame_h);
        if let Some(indices) = frames_opt.as_ref() {
            for &idx in indices {
                if idx >= max_frames {
                    return Err(format!(
                        "frame index {idx} out of bounds (max {max_frames})"
                    ));
                }
            }
        }
        let single_explicit = frames_opt
            .as_ref()
            .is_some_and(|indices| indices.len() == 1);
        if max_frames < 2 && !single_explicit {
            return Err(format!(
                "static single-frame PNG {png_width}x{png_height} paired with animation metadata"
            ));
        }
    } else if let Some(indices) = frames_opt.as_ref().filter(|v| !v.is_empty()) {
        let max_idx = *indices.iter().max().expect("non-empty frames");
        let frame_count = max_idx
            .checked_add(1)
            .ok_or_else(|| format!("frame index {max_idx} overflows frame count"))?;
        let square_ok = png_height % png_width == 0 && u64::from(png_height / png_width) > max_idx;
        let strip_ok =
            u64::from(png_height) % frame_count == 0 && (u64::from(png_height) / frame_count) > 0;
        if !square_ok && !strip_ok {
            return Err(format!(
                "PNG {png_width}x{png_height} incompatible with animation frames (max_index={max_idx})"
            ));
        }
    } else {
        if png_height % png_width != 0 {
            return Err(format!(
                "animation strip height {png_height} is not divisible by frame_w {png_width}"
            ));
        }
        if png_height / png_width < 2 {
            return Err(format!(
                "static {png_width}x{png_height} PNG paired with animation .mcmeta (expected height >= {})",
                png_width * 2
            ));
        }
    }
    Ok(())
}

fn validate_mcmeta(source: &ResourceSource, mcmeta_path: &str) -> Value {
    let png_path = mcmeta_path.strip_suffix(".mcmeta").unwrap_or(mcmeta_path);
    let mut png_width = 0u32;
    let mut png_height = 0u32;
    let mut valid_frame_divisibility = false;
    let mut error: Option<String> = None;

    let meta_bytes = match source.read(mcmeta_path) {
        Ok(b) => b,
        Err(e) => {
            return json!({
                "path": mcmeta_path,
                "png_width": 0,
                "png_height": 0,
                "valid_frame_divisibility": false,
                "error": format!("read mcmeta failed: {e}"),
            });
        }
    };
    let meta_json: Value = match serde_json::from_slice(&meta_bytes) {
        Ok(v) => v,
        Err(e) => {
            return json!({
                "path": mcmeta_path,
                "png_width": 0,
                "png_height": 0,
                "valid_frame_divisibility": false,
                "error": format!("invalid mcmeta JSON: {e}"),
            });
        }
    };

    match source.read(png_path) {
        Ok(png_bytes) => {
            let decoder = png::Decoder::new(Cursor::new(&png_bytes));
            match decoder.read_info() {
                Ok(reader) => {
                    let info = reader.info();
                    png_width = info.width;
                    png_height = info.height;
                    match validate_animation_mcmeta(&meta_json, png_width, png_height) {
                        Ok(()) => valid_frame_divisibility = true,
                        Err(msg) => error = Some(msg),
                    }
                }
                Err(e) => {
                    error = Some(format!("invalid PNG: {e}"));
                }
            }
        }
        Err(e) => {
            error = Some(format!("missing companion PNG {png_path}: {e}"));
        }
    }

    json!({
        "path": mcmeta_path,
        "png_width": png_width,
        "png_height": png_height,
        "valid_frame_divisibility": valid_frame_divisibility,
        "error": error,
    })
}

fn data_resource_id(path: &str, kind_segment: &str) -> Option<String> {
    let rest = path.strip_prefix("data/")?;
    let (ns, after_ns) = rest.split_once('/')?;
    let sub = after_ns.strip_prefix(kind_segment)?;
    let id_path = sub.strip_suffix(".json")?;
    Some(format!("{ns}:{id_path}"))
}

fn main() -> Result<()> {
    let args = parse_args()?;
    if args.mods_dir_explicit && !args.mods_dir.is_dir() {
        return Err(format!(
            "explicitly provided --mods-dir does not exist: {}",
            args.mods_dir.display()
        )
        .into());
    }
    if !args.resources.is_dir() || !args.resources.join("horizon-resources.json").is_file() {
        if args.require_local {
            return Err(
                format!("missing prepared resources at {}", args.resources.display()).into(),
            );
        }
        write_json(
            &args.out,
            &json!({
                "status": "skipped",
                "reason": "missing_resources",
            }),
        )?;
        return Ok(());
    }

    let auto_work;
    let work_dir = match &args.work {
        Some(w) => w.clone(),
        None => {
            auto_work = std::env::temp_dir().join(format!("mod_e2e_probe_{}", std::process::id()));
            auto_work.clone()
        }
    };
    let scratch_root = work_dir.join("horizon-root");
    let jar_store = work_dir.join("jars");
    let cache_dir = work_dir.join("cache");
    if scratch_root.is_dir() {
        let _ = fs::remove_dir_all(&scratch_root);
    }
    fs::create_dir_all(&scratch_root)?;
    fs::create_dir_all(&jar_store)?;
    fs::create_dir_all(&cache_dir)?;

    let mut mods = Vec::new();
    let mut inventory = Vec::new();
    let mut mod_meta = Vec::new();
    let mut mod_namespaces = BTreeSet::new();

    if args.mods_dir.is_dir() {
        let mut entries: Vec<_> = fs::read_dir(&args.mods_dir)?
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.join("horizon-mod.toml").is_file())
            .collect();
        entries.sort();

        for dir in entries {
            let pkg = horizon_mod_package::Package::read(&dir)?;
            let id = pkg.manifest.id.clone();
            if !args.only_mods.is_empty() && !args.only_mods.contains(&id) {
                continue;
            }
            let content = horizon_mod_package::Content::read_declaring(&dir, &pkg.manifest, &[])?;
            let mut namespaces: Vec<String> = content.namespaces.iter().cloned().collect();
            if namespaces.is_empty() {
                namespaces.push(id.clone());
            }
            if let Ok(assets_dir) = fs::read_dir(dir.join("assets")) {
                for ns_entry in assets_dir.flatten() {
                    if ns_entry.path().is_dir() {
                        let ns = ns_entry.file_name().to_string_lossy().into_owned();
                        if !namespaces.contains(&ns) {
                            namespaces.push(ns);
                        }
                    }
                }
            }
            namespaces.sort();
            namespaces.dedup();
            for ns in &namespaces {
                mod_namespaces.insert(ns.clone());
            }
            mod_meta.push(json!({
                "id": id,
                "namespaces": namespaces,
                "dir": dir.to_string_lossy(),
            }));
            inventory.push((pkg.manifest.id.clone(), pkg.manifest.side));
            mods.push(ContentMod {
                id: pkg.manifest.id.clone(),
                content,
                jars: pkg.manifest.jar,
            });
        }
    } else if !args.only_mods.is_empty() {
        return Err(format!(
            "--mod specified ({:?}), but mods directory does not exist: {}",
            args.only_mods,
            args.mods_dir.display()
        )
        .into());
    }

    if !args.only_mods.is_empty() && mods.is_empty() {
        return Err(format!("--mod filter matched 0 mods in {}", args.mods_dir.display()).into());
    }

    mods.sort_by(|a, b| a.id.cmp(&b.id));
    let _dropped = mod_content::drop_dangling_remainders(&mut mods);
    let enabled = horizon_mod_package::enabled::EnabledMods::new(inventory);

    mod_content::build(&args.resources, &jar_store, &mods, &scratch_root, &enabled)?;
    let root_res = mod_content::resolved_resources(
        &args.resources,
        scratch_root.clone(),
        &jar_store,
        &mods,
        cache_dir,
    )?;

    let assets = Assets::load(&scratch_root)?;
    let registry = assets.registry;
    let facts = BlockFacts::load(&scratch_root, registry)?;
    let defaults = horizon_world::item_defaults::read(&scratch_root)?;
    let items = Items::load(
        &scratch_root,
        registry,
        &facts,
        &PackOverlay::NONE,
        &defaults,
    )?;
    let enchantments = Enchantments::load(&scratch_root, &defaults)?;
    let load_ctx = server_load();
    let recipes = Recipes::load(&scratch_root, &items, &PackOverlay::NONE, &load_ctx)?;
    let stations = StationRecipes::load(&scratch_root, &items, &PackOverlay::NONE, &load_ctx);
    let loot = horizon_world::loot::shared_tables(&scratch_root, &PackOverlay::NONE)?;
    let adv_tree = horizon_client::advancements::Tree::load(&scratch_root.join("data"));

    // Registries
    let mut block_ids = BTreeSet::new();
    for i in 0..registry.len() {
        if let Some(state) = registry.state(BlockStateId(i as u32)) {
            block_ids.insert(state.name.clone());
        }
    }

    let item_ids: BTreeSet<String> = items.items.keys().map(|k| k.to_string()).collect();

    let mut entity_ids = BTreeSet::new();
    if let Ok(bytes) = fs::read(scratch_root.join("entity-types.json"))
        && let Ok(Value::Object(map)) = serde_json::from_slice::<Value>(&bytes)
    {
        for k in map.keys() {
            entity_ids.insert(k.clone());
        }
    }
    for et in mod_content::entity_types(&mods) {
        entity_ids.insert(et.id.clone());
    }

    let mut effect_ids = BTreeSet::new();
    if let Ok(bytes) = fs::read(scratch_root.join("horizon-effects.json"))
        && let Ok(val) = serde_json::from_slice::<Value>(&bytes)
    {
        if let Some(arr) = val.as_array() {
            for entry in arr {
                if let Some(id) = entry
                    .get("id")
                    .and_then(Value::as_str)
                    .or_else(|| entry.as_str())
                {
                    effect_ids.insert(id.to_owned());
                }
            }
        } else if let Some(obj) = val.as_object() {
            for k in obj.keys() {
                effect_ids.insert(k.clone());
            }
        }
    }
    for ef in mod_content::mob_effects(&mods) {
        effect_ids.insert(ef.id.clone());
    }

    let enchantment_ids: BTreeSet<String> =
        enchantments.list.iter().map(|e| e.id.to_string()).collect();

    let mut menu_type_ids = BTreeSet::new();
    for mt in mod_content::menu_types(&mods) {
        menu_type_ids.insert(mt.id.clone());
    }

    let mut fluid_ids = BTreeSet::new();
    for fl in mod_content::fluids(&mods) {
        fluid_ids.insert(fl.id.clone());
        if fl.world.is_some() {
            fluid_ids.insert(fl.flowing_id());
        }
    }

    // Recipes
    let mut crafting_recipes = BTreeSet::new();
    for (id, _) in &recipes.crafting {
        crafting_recipes.insert(id.clone());
    }
    for c in &recipes.cooking {
        crafting_recipes.insert(c.id.clone());
    }
    for (id, _) in &recipes.mod_read_only {
        crafting_recipes.insert(id.clone());
    }
    for path in root_res.data().list("data/") {
        if let Some(id) = data_resource_id(&path, "recipe/") {
            crafting_recipes.insert(id);
        }
    }

    let mut station_recipes = BTreeSet::new();
    for s in &stations.stonecutting {
        station_recipes.insert(s.id.clone());
    }
    for sm in &stations.smithing {
        match sm {
            Smithing::Transform { id, .. } | Smithing::Trim { id, .. } => {
                station_recipes.insert(id.clone());
            }
        }
    }

    // Loot tables & Worldgen & Advancements
    let mut loot_tables: BTreeSet<String> = loot.ids().map(str::to_owned).collect();
    let mut structures = BTreeSet::new();
    let mut structure_sets = BTreeSet::new();
    let mut template_pools = BTreeSet::new();
    let mut biome_modifiers = BTreeSet::new();
    let mut processor_lists = BTreeSet::new();
    let mut advancements: BTreeSet<String> = adv_tree.list.iter().map(|a| a.id.clone()).collect();

    for path in root_res.data().list("data/") {
        if let Some(id) = data_resource_id(&path, "loot_table/")
            .or_else(|| data_resource_id(&path, "loot_tables/"))
        {
            loot_tables.insert(id);
        }
        if let Some(id) = data_resource_id(&path, "worldgen/structure/") {
            structures.insert(id);
        }
        if let Some(id) = data_resource_id(&path, "worldgen/structure_set/") {
            structure_sets.insert(id);
        }
        if let Some(id) = data_resource_id(&path, "worldgen/template_pool/") {
            template_pools.insert(id);
        }
        if let Some(id) = data_resource_id(&path, "worldgen/processor_list/") {
            processor_lists.insert(id);
        }
        if let Some(id) = data_resource_id(&path, "neoforge/biome_modifier/")
            .or_else(|| data_resource_id(&path, "forge/biome_modifier/"))
        {
            biome_modifiers.insert(id);
        }
        if let Some(id) = data_resource_id(&path, "advancement/") {
            advancements.insert(id);
        }
    }

    // Assets (models, animations, mcmeta, particles, sounds)
    let source = root_res.source();
    let mut astemir_models = BTreeSet::new();
    let mut astemir_anims = BTreeSet::new();
    let mut mcmeta_entries = Vec::new();
    let mut bedrock_particles = BTreeSet::new();
    let mut vanilla_particles = BTreeSet::new();
    let mut ogg_files = BTreeSet::new();
    let mut missing_oggs = BTreeSet::new();

    for path in source.list("assets/") {
        let Some(ns) = path
            .strip_prefix("assets/")
            .and_then(|rest| rest.split_once('/'))
            .map(|(ns, _)| ns)
        else {
            continue;
        };
        if !mod_namespaces.contains(ns) {
            continue;
        }
        if path.ends_with(".astemirmodel") {
            astemir_models.insert(path);
            continue;
        }
        if path.ends_with(".astemiranim") {
            astemir_anims.insert(path);
            continue;
        }
        if path.ends_with(".json")
            && (path.contains("/models/entity/")
                || path.contains("/models/attachable/")
                || path.contains("/models/block/"))
            && let Ok(bytes) = source.read(&path)
            && is_astemir_model_json(&bytes)
        {
            astemir_models.insert(path);
            continue;
        }
        if path.ends_with(".png.mcmeta") {
            mcmeta_entries.push(validate_mcmeta(source, &path));
            continue;
        }
        if path.contains("/particles/") {
            if path.ends_with(".particle.json") {
                bedrock_particles.insert(path);
            } else if path.ends_with(".json") {
                vanilla_particles.insert(path);
            }
            continue;
        }
        if path.ends_with(".ogg") && path.contains("/sounds/") {
            ogg_files.insert(path);
        }
    }

    let sound_registry = SoundRegistry::load(source);
    let sounds_events: BTreeSet<String> = sound_registry.names().cloned().collect();

    for ns in &mod_namespaces {
        let sounds_json_path = format!("assets/{ns}/sounds.json");
        let Ok(bytes) = source.read(&sounds_json_path) else {
            continue;
        };
        let Ok(Value::Object(map)) = serde_json::from_slice::<Value>(&bytes) else {
            continue;
        };
        for (_event, def) in map {
            let Some(arr) = def.get("sounds").and_then(Value::as_array) else {
                continue;
            };
            for item in arr {
                let (name, is_event) = match item {
                    Value::String(s) => (Some(s.as_str()), false),
                    Value::Object(obj) => (
                        obj.get("name").and_then(Value::as_str),
                        obj.get("type").and_then(Value::as_str) == Some("event"),
                    ),
                    _ => (None, false),
                };
                if is_event {
                    continue;
                }
                let Some(sound_name) = name else {
                    continue;
                };
                if sound_name == "minecraft:empty" || sound_name == "minecraft:intentionally_empty"
                {
                    continue;
                }
                let (sns, spath) = sound_name.split_once(':').unwrap_or((ns, sound_name));
                let ogg_path = format!("assets/{sns}/sounds/{spath}.ogg");
                match source.read(&ogg_path) {
                    Ok(ogg_bytes) if has_vorbis_id_header(&ogg_bytes) => {}
                    _ => {
                        missing_oggs.insert(ogg_path);
                    }
                }
            }
        }
    }

    // Lang inventories
    let lang_adapter = LangSourceAdapter { source };
    let _en_loaded = Language::load(&[&lang_adapter], "en_us");
    let _vi_loaded = Language::load(&[&lang_adapter], "vi_vn");

    let mut en_us_keys = Map::new();
    let mut vi_vn_keys = Map::new();
    let mut missing_vi_vn_mods = BTreeSet::new();

    for ns in &mod_namespaces {
        let en_path = format!("assets/{ns}/lang/en_us.json");
        let vi_path = format!("assets/{ns}/lang/vi_vn.json");

        let mut en_map = HashMap::new();
        let has_en = if let Ok(bytes) = source.read(&en_path) {
            read_lang_file(&bytes, &mut en_map);
            true
        } else {
            false
        };
        let mut en_sorted: Vec<String> = en_map.keys().cloned().collect();
        en_sorted.sort();
        en_us_keys.insert(ns.clone(), json!(en_sorted));

        let mut vi_map = HashMap::new();
        let has_vi = if let Ok(bytes) = source.read(&vi_path) {
            read_lang_file(&bytes, &mut vi_map);
            true
        } else {
            false
        };
        let mut vi_sorted: Vec<String> = vi_map.keys().cloned().collect();
        vi_sorted.sort();
        vi_vn_keys.insert(ns.clone(), json!(vi_sorted));

        if has_en && !has_vi {
            missing_vi_vn_mods.insert(ns.clone());
        }
    }

    let report = json!({
        "status": "ok",
        "mods": mod_meta,
        "registries": {
            "blocks": block_ids,
            "items": item_ids,
            "entities": entity_ids,
            "effects": effect_ids,
            "enchantments": enchantment_ids,
            "menu_types": menu_type_ids,
            "fluids": fluid_ids,
        },
        "recipes": {
            "crafting": crafting_recipes,
            "stations": station_recipes,
        },
        "loot_tables": loot_tables,
        "worldgen": {
            "structures": structures,
            "structure_sets": structure_sets,
            "template_pools": template_pools,
            "biome_modifiers": biome_modifiers,
            "processor_lists": processor_lists,
        },
        "advancements": advancements,
        "assets": {
            "astemir_models": astemir_models,
            "astemir_anims": astemir_anims,
            "mcmeta": mcmeta_entries,
            "bedrock_particles": bedrock_particles,
            "vanilla_particles": vanilla_particles,
            "sounds_events": sounds_events,
            "ogg_files": ogg_files,
            "missing_oggs": missing_oggs,
        },
        "lang": {
            "en_us_keys": en_us_keys,
            "vi_vn_keys": vi_vn_keys,
            "missing_vi_vn_mods": missing_vi_vn_mods,
        },
    });

    write_json(&args.out, &report)?;
    println!(
        "mod_e2e_probe: status=ok mods={} blocks={} items={} entities={} effects={} enchantments={}",
        mod_meta.len(),
        block_ids.len(),
        item_ids.len(),
        entity_ids.len(),
        effect_ids.len(),
        enchantment_ids.len()
    );
    Ok(())
}
