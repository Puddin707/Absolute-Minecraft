//! Structural validation of all built-in content mods under `horizon-mods/*/`
//! and the `src/game/modding/` discovery layout. Runs without `.local/` data.

use horizon_mod_package::{
    Content, Package,
    content::{self, Block, Content as ModContent},
    manifest::Manifest,
};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{BufReader, Read},
    path::{Path, PathBuf},
};

const EXPECTED_BUILTIN_MODS: [&str; 7] = [
    "alexsmobs",
    "archies_dinosaurs",
    "artifacts",
    "curios",
    "relics",
    "reliquified_artifacts",
    "waystones",
];

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn mod_dirs(root: &Path) -> Vec<PathBuf> {
    let mods_root = root.join("horizon-mods");
    let mut dirs: Vec<PathBuf> = fs::read_dir(&mods_root)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", mods_root.display()))
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            path.is_dir().then_some(path)
        })
        .collect();
    dirs.sort();
    let names: BTreeSet<String> = dirs
        .iter()
        .filter_map(|p| p.file_name().and_then(|n| n.to_str()).map(str::to_owned))
        .collect();
    for expected in EXPECTED_BUILTIN_MODS {
        assert!(
            names.contains(expected),
            "missing expected mod directory horizon-mods/{expected}"
        );
    }
    dirs
}

fn walk_files(dir: &Path, out: &mut Vec<PathBuf>) {
    if !dir.exists() {
        return;
    }
    let mut entries: Vec<PathBuf> = fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", dir.display()))
        .map(|entry| {
            entry
                .unwrap_or_else(|e| panic!("dir entry error in {}: {e}", dir.display()))
                .path()
        })
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            walk_files(&path, out);
        } else if path.is_file() {
            out.push(path);
        }
    }
}

fn rel_display(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

fn load_package_and_content(mod_dir: &Path) -> (Package, ModContent) {
    let pkg = Package::read(mod_dir).unwrap_or_else(|e| {
        panic!(
            "{}: invalid horizon-mod.toml/package: {e}",
            mod_dir.display()
        )
    });
    let content = Content::read(mod_dir, &pkg.manifest)
        .unwrap_or_else(|e| panic!("{}: invalid mod content: {e}", mod_dir.display()));
    (pkg, content)
}

fn owned_namespaces(manifest: &Manifest) -> BTreeSet<&str> {
    manifest.owned_namespaces().collect()
}

fn split_namespaced<'a>(id: &'a str, default_ns: &'a str) -> (&'a str, &'a str) {
    id.split_once(':').unwrap_or((default_ns, id))
}

fn collect_model_refs(value: &Value, keys: &[&str], out: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            for (k, v) in map {
                if keys.contains(&k.as_str())
                    && let Some(s) = v.as_str()
                {
                    out.push(s.to_owned());
                }
                collect_model_refs(v, keys, out);
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_model_refs(item, keys, out);
            }
        }
        _ => {}
    }
}

const ASTEMIR_MAGIC: &[u8] = b"ASTEMIR-MODEL-1";

fn extract_astemir_json(bytes: &[u8]) -> Result<&str, String> {
    if !bytes.starts_with(ASTEMIR_MAGIC) {
        return std::str::from_utf8(bytes).map_err(|e| format!("invalid UTF-8 JSON: {e}"));
    }
    let mut pos = ASTEMIR_MAGIC.len();
    let read_u32 = |data: &[u8], offset: &mut usize| -> Result<usize, String> {
        let end = offset
            .checked_add(4)
            .ok_or_else(|| "ASTEMIR-MODEL-1 offset overflow".to_owned())?;
        let slice = data
            .get(*offset..end)
            .ok_or_else(|| "truncated ASTEMIR-MODEL-1 header".to_owned())?;
        *offset = end;
        Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]) as usize)
    };
    let tex_count = read_u32(bytes, &mut pos)?;
    let min_bytes_needed = tex_count
        .checked_mul(8)
        .ok_or_else(|| "ASTEMIR-MODEL-1 texture count overflow".to_owned())?;
    if bytes.len().saturating_sub(pos) < min_bytes_needed + 4 {
        return Err("truncated ASTEMIR-MODEL-1 texture table".to_owned());
    }
    for _ in 0..tex_count {
        let name_len = read_u32(bytes, &mut pos)?;
        let name_end = pos
            .checked_add(name_len)
            .filter(|&end| end <= bytes.len())
            .ok_or_else(|| "truncated ASTEMIR-MODEL-1 texture name".to_owned())?;
        std::str::from_utf8(&bytes[pos..name_end])
            .map_err(|e| format!("invalid UTF-8 in ASTEMIR-MODEL-1 texture name: {e}"))?;
        pos = name_end;
        let data_len = read_u32(bytes, &mut pos)?;
        pos = pos
            .checked_add(data_len)
            .filter(|&end| end <= bytes.len())
            .ok_or_else(|| "truncated ASTEMIR-MODEL-1 texture data".to_owned())?;
    }
    let json_len = read_u32(bytes, &mut pos)?;
    let json_end = pos
        .checked_add(json_len)
        .filter(|&end| end <= bytes.len())
        .ok_or_else(|| "truncated ASTEMIR-MODEL-1 JSON payload".to_owned())?;
    if json_end != bytes.len() {
        return Err(format!(
            "unexpected {} trailing bytes after ASTEMIR-MODEL-1 JSON payload",
            bytes.len() - json_end
        ));
    }
    std::str::from_utf8(&bytes[pos..json_end])
        .map_err(|e| format!("invalid UTF-8 in ASTEMIR-MODEL-1 JSON: {e}"))
}

fn validate_astemir_model_schema(doc: &Value, label: &str) {
    let obj = doc
        .as_object()
        .unwrap_or_else(|| panic!("{label}: Astemir model root must be a JSON object"));
    let tw = obj
        .get("texture_width")
        .and_then(Value::as_f64)
        .unwrap_or(0.0);
    let th = obj
        .get("texture_height")
        .and_then(Value::as_f64)
        .unwrap_or(0.0);
    assert!(
        tw.is_finite() && tw > 0.0 && th.is_finite() && th > 0.0,
        "{label}: Astemir model requires positive texture_width and texture_height"
    );
    let bones = obj
        .get("bones")
        .and_then(Value::as_array)
        .unwrap_or_else(|| panic!("{label}: Astemir model missing `bones` array"));
    assert!(
        !bones.is_empty(),
        "{label}: Astemir model `bones` array must not be empty"
    );
    for (i, bone) in bones.iter().enumerate() {
        let name = bone.get("name").and_then(Value::as_str).unwrap_or("");
        assert!(
            !name.is_empty(),
            "{label}: Astemir bone[{i}] missing non-empty string `name`"
        );
    }
    if let Some(anims) = obj.get("animations").filter(|v| !v.is_null()) {
        match anims {
            Value::Array(list) => {
                for (i, anim) in list.iter().enumerate() {
                    let name = anim.get("name").and_then(Value::as_str).unwrap_or("");
                    assert!(
                        !name.is_empty(),
                        "{label}: Astemir animations[{i}] missing non-empty string `name`"
                    );
                }
            }
            Value::Object(map) => {
                for (name, anim) in map {
                    assert!(
                        !name.is_empty() && anim.is_object(),
                        "{label}: Astemir animation {name:?} must be an object"
                    );
                }
            }
            other => panic!("{label}: Astemir `animations` must be array or object, got {other}"),
        }
    }
}

fn validate_astemir_anim_schema(doc: &Value, label: &str) {
    match doc {
        Value::Array(list) => {
            assert!(
                !list.is_empty(),
                "{label}: Astemir animations list must not be empty"
            );
            for (i, anim) in list.iter().enumerate() {
                let name = anim.get("name").and_then(Value::as_str).unwrap_or("");
                assert!(
                    !name.is_empty(),
                    "{label}: Astemir animations[{i}] missing non-empty string `name`"
                );
                assert!(
                    anim.get("bones").is_some_and(Value::is_object),
                    "{label}: Astemir animations[{i}] ({name}) missing `bones` object"
                );
            }
        }
        Value::Object(map) => {
            assert!(
                !map.is_empty(),
                "{label}: Astemir animations object must not be empty"
            );
            for (name, anim) in map {
                assert!(
                    !name.is_empty() && anim.get("bones").is_some_and(Value::is_object),
                    "{label}: Astemir animation {name:?} missing `bones` object"
                );
            }
        }
        other => panic!("{label}: Astemir animation root must be array or object, got {other}"),
    }
}

fn check_ogg_magic(path: &Path, root: &Path) {
    let mut file = fs::File::open(path)
        .unwrap_or_else(|e| panic!("failed to open {}: {e}", rel_display(root, path)));
    let mut buf = [0u8; 256];
    let n = file.read(&mut buf).unwrap_or_else(|e| {
        panic!(
            "failed to read OGG header in {}: {e}",
            rel_display(root, path)
        )
    });
    assert!(
        n >= 4 && &buf[..4] == b"OggS",
        "{} does not start with OggS capture pattern",
        rel_display(root, path)
    );
    assert!(
        buf[..n].windows(7).any(|w| w == b"\x01vorbis"),
        "{} is missing Vorbis identification header (\\x01vorbis)",
        rel_display(root, path)
    );
}

#[test]
fn horizon_mod_manifests_and_content_packages_are_valid() {
    let root = repo_root();
    let dirs = mod_dirs(&root);
    let mut loaded: Vec<(String, Vec<String>)> = Vec::new();

    for mod_dir in dirs {
        let dir_name = mod_dir
            .file_name()
            .and_then(|s| s.to_str())
            .expect("UTF-8 mod directory name");
        let (pkg, content) = load_package_and_content(&mod_dir);
        assert_eq!(
            pkg.manifest.id, dir_name,
            "horizon-mods/{dir_name}/horizon-mod.toml id {:?} does not match directory name",
            pkg.manifest.id
        );
        assert!(
            content.server_only_refusal(&pkg.manifest).is_none(),
            "horizon-mods/{dir_name}: {:?}",
            content.server_only_refusal(&pkg.manifest)
        );
        loaded.push((pkg.manifest.id.clone(), content.namespaces.clone()));
    }

    for (i, (id_a, ns_a)) in loaded.iter().enumerate() {
        for (id_b, ns_b) in loaded.iter().skip(i + 1) {
            if let Some(msg) = content::clash((id_a, ns_a), (id_b, ns_b)) {
                panic!("namespace clash between built-in mods: {msg}");
            }
        }
    }
}

#[test]
fn mod_json_astemir_and_mcmeta_files_parse_cleanly() {
    let root = repo_root();
    for mod_dir in mod_dirs(&root) {
        let mut files = Vec::new();
        walk_files(&mod_dir, &mut files);
        for path in files {
            let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
            let label = rel_display(&root, &path);
            if ext.eq_ignore_ascii_case("astemirmodel") {
                let bytes =
                    fs::read(&path).unwrap_or_else(|e| panic!("failed to read {label}: {e}"));
                let json_str = extract_astemir_json(&bytes)
                    .unwrap_or_else(|e| panic!("invalid Astemir model container in {label}: {e}"));
                let doc: Value = serde_json::from_str(json_str)
                    .unwrap_or_else(|e| panic!("invalid JSON in {label}: {e}"));
                validate_astemir_model_schema(&doc, &label);
            } else if ext.eq_ignore_ascii_case("astemiranim") {
                let bytes =
                    fs::read(&path).unwrap_or_else(|e| panic!("failed to read {label}: {e}"));
                let doc: Value = serde_json::from_slice(&bytes)
                    .unwrap_or_else(|e| panic!("invalid JSON in {label}: {e}"));
                validate_astemir_anim_schema(&doc, &label);
            } else if ext.eq_ignore_ascii_case("json") || ext.eq_ignore_ascii_case("mcmeta") {
                let bytes =
                    fs::read(&path).unwrap_or_else(|e| panic!("failed to read {label}: {e}"));
                serde_json::from_slice::<Value>(&bytes)
                    .unwrap_or_else(|e| panic!("invalid JSON in {label}: {e}"));
            }
            if ext.eq_ignore_ascii_case("mcmeta") {
                let file_name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .expect("UTF-8 mcmeta filename");
                if !file_name.eq_ignore_ascii_case("pack.mcmeta") {
                    let companion_name = file_name
                        .strip_suffix(".mcmeta")
                        .expect(".mcmeta extension");
                    let companion = path.with_file_name(companion_name);
                    assert!(
                        companion.is_file(),
                        "{label} has no companion asset {}",
                        rel_display(&root, &companion)
                    );
                }
            }
        }
    }
}

#[test]
fn mod_sound_events_resolve_to_valid_oggs() {
    let root = repo_root();
    for mod_dir in mod_dirs(&root) {
        let (pkg, _) = load_package_and_content(&mod_dir);
        let owned = owned_namespaces(&pkg.manifest);
        let assets_dir = mod_dir.join("assets");
        if !assets_dir.is_dir() {
            continue;
        }
        let mut files = Vec::new();
        walk_files(&assets_dir, &mut files);

        for path in &files {
            if path.extension().and_then(|e| e.to_str()) == Some("ogg") {
                check_ogg_magic(path, &root);
            }
        }

        let mut defined_events: BTreeSet<(String, String)> = BTreeSet::new();
        let mut parsed_sounds: Vec<(&str, PathBuf, serde_json::Map<String, Value>)> = Vec::new();
        for &ns in &owned {
            let sounds_json = assets_dir.join(ns).join("sounds.json");
            if !sounds_json.is_file() {
                continue;
            }
            let bytes = fs::read(&sounds_json).unwrap_or_else(|e| {
                panic!("failed to read {}: {e}", rel_display(&root, &sounds_json))
            });
            let doc: Value = serde_json::from_slice(&bytes).unwrap_or_else(|e| {
                panic!("invalid JSON in {}: {e}", rel_display(&root, &sounds_json))
            });
            let events = doc.as_object().unwrap_or_else(|| {
                panic!("{} must be a JSON object", rel_display(&root, &sounds_json))
            });
            for event_name in events.keys() {
                defined_events.insert((ns.to_owned(), event_name.clone()));
            }
            parsed_sounds.push((ns, sounds_json, events.clone()));
        }

        for (ns, sounds_json, events) in &parsed_sounds {
            let sounds_label = rel_display(&root, sounds_json);
            for (event_name, entry) in events {
                let entry_obj = entry.as_object().unwrap_or_else(|| {
                    panic!("{sounds_label} event {event_name}: entry must be a JSON object")
                });
                let Some(sounds) = entry_obj.get("sounds") else {
                    continue;
                };
                let arr = sounds.as_array().unwrap_or_else(|| {
                    panic!("{sounds_label} event {event_name}: `sounds` must be an array")
                });
                for item in arr {
                    let (raw_name, kind) = match item {
                        Value::String(s) => (s.as_str(), "file"),
                        Value::Object(obj) => {
                            let name = obj.get("name").and_then(Value::as_str).unwrap_or_else(|| {
                                panic!("{sounds_label} event {event_name}: sound object missing string `name`")
                            });
                            let kind = obj.get("type").and_then(Value::as_str).unwrap_or("file");
                            assert!(
                                matches!(kind, "file" | "event"),
                                "{sounds_label} event {event_name}: unsupported sound type {kind:?}"
                            );
                            (name, kind)
                        }
                        other => panic!(
                            "{sounds_label} event {event_name}: unexpected sound entry {other}"
                        ),
                    };
                    if raw_name == "minecraft:empty" || raw_name == "minecraft:intentionally_empty"
                    {
                        continue;
                    }
                    if kind == "event" {
                        let (tns, tpath) = split_namespaced(raw_name, "minecraft");
                        if owned.contains(tns) {
                            assert!(
                                defined_events.contains(&(tns.to_owned(), tpath.to_owned())),
                                "{sounds_label} event {event_name} references missing owned event {tns}:{tpath}"
                            );
                        } else {
                            assert!(
                                tns == "minecraft",
                                "{sounds_label} event {event_name} references unknown namespace {tns:?} in event {raw_name:?}"
                            );
                        }
                        continue;
                    }
                    let (sns, spath) = split_namespaced(raw_name, ns);
                    if owned.contains(sns) {
                        let ogg = assets_dir
                            .join(sns)
                            .join("sounds")
                            .join(format!("{spath}.ogg"));
                        assert!(
                            ogg.is_file(),
                            "{sounds_label} event {event_name} references missing sound {}",
                            rel_display(&root, &ogg)
                        );
                        check_ogg_magic(&ogg, &root);
                    } else {
                        assert!(
                            sns == "minecraft",
                            "{sounds_label} event {event_name} references unknown namespace {sns:?} in sound {raw_name:?}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn mod_textures_models_and_lang_files_are_structurally_valid() {
    let root = repo_root();
    for mod_dir in mod_dirs(&root) {
        let (pkg, content) = load_package_and_content(&mod_dir);
        let owned = owned_namespaces(&pkg.manifest);
        let assets_dir = mod_dir.join("assets");

        // 1. Every declared block/item has matching client definition files.
        let block_items: BTreeMap<&str, &Block> = content
            .blocks
            .iter()
            .filter_map(|b| b.id.split_once(':').map(|_| (b.id.as_str(), b)))
            .collect();
        for (id, block) in &block_items {
            let (ns, path) = id.split_once(':').expect("namespaced block id");
            let blockstate = assets_dir
                .join(ns)
                .join("blockstates")
                .join(format!("{path}.json"));
            assert!(
                blockstate.is_file(),
                "block {id} missing blockstate {}",
                rel_display(&root, &blockstate)
            );
            if block.item {
                let item_def = assets_dir
                    .join(ns)
                    .join("items")
                    .join(format!("{path}.json"));
                assert!(
                    item_def.is_file(),
                    "block item {id} missing item definition {}",
                    rel_display(&root, &item_def)
                );
            }
        }
        for item in &content.items {
            let (ns, path) = item.id.split_once(':').expect("namespaced item id");
            let item_def = assets_dir
                .join(ns)
                .join("items")
                .join(format!("{path}.json"));
            assert!(
                item_def.is_file(),
                "item {} missing item definition {}",
                item.id,
                rel_display(&root, &item_def)
            );
        }

        // 2. At least one owned namespace provides non-empty `en_us.json`, and all lang files are flat string maps.
        let mut has_en_us = false;
        if assets_dir.is_dir() {
            for ns in &owned {
                let lang_dir = assets_dir.join(ns).join("lang");
                if !lang_dir.is_dir() {
                    continue;
                }
                let mut lang_files = Vec::new();
                walk_files(&lang_dir, &mut lang_files);
                for path in lang_files {
                    if path.extension().and_then(|e| e.to_str()) != Some("json") {
                        continue;
                    }
                    let bytes = fs::read(&path).unwrap_or_else(|e| {
                        panic!("failed to read {}: {e}", rel_display(&root, &path))
                    });
                    let doc: Value = serde_json::from_slice(&bytes).unwrap_or_else(|e| {
                        panic!("invalid JSON in {}: {e}", rel_display(&root, &path))
                    });
                    let obj = doc.as_object().unwrap_or_else(|| {
                        panic!("{} must be a JSON object", rel_display(&root, &path))
                    });
                    if path.file_name().and_then(|n| n.to_str()) == Some("en_us.json") {
                        assert!(
                            !obj.is_empty(),
                            "{} must not be empty",
                            rel_display(&root, &path)
                        );
                        has_en_us = true;
                    }
                    for (k, v) in obj {
                        assert!(
                            !k.is_empty(),
                            "{} contains an empty translation key",
                            rel_display(&root, &path)
                        );
                        assert!(
                            v.is_string(),
                            "{} key {k:?} must map to a string, got {v}",
                            rel_display(&root, &path)
                        );
                    }
                }
            }
        }
        assert!(
            has_en_us,
            "horizon-mods/{} is missing non-empty en_us.json in its owned namespaces",
            pkg.manifest.id
        );

        if !assets_dir.is_dir() {
            continue;
        }

        // 3. Validate full PNG decoding + item/blockstate/model/particle references across owned namespaces.
        let mut asset_files = Vec::new();
        walk_files(&assets_dir, &mut asset_files);
        for path in asset_files {
            let rel_assets = path.strip_prefix(&assets_dir).expect("under assets/");
            let mut comps = rel_assets.components();
            comps.next();
            let category = comps
                .next()
                .and_then(|c| c.as_os_str().to_str())
                .unwrap_or("");
            let subcat = comps
                .next()
                .and_then(|c| c.as_os_str().to_str())
                .unwrap_or("");
            let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
            let label = rel_display(&root, &path);

            if ext.eq_ignore_ascii_case("png") {
                let file =
                    fs::File::open(&path).unwrap_or_else(|e| panic!("failed to open {label}: {e}"));
                let decoder = png::Decoder::new(BufReader::new(file));
                let mut reader = decoder
                    .read_info()
                    .unwrap_or_else(|e| panic!("invalid PNG {label}: {e}"));
                let (width, height) = (reader.info().width, reader.info().height);
                assert!(width > 0 && height > 0, "zero-dimension PNG {label}");
                let buf_size = reader
                    .output_buffer_size()
                    .unwrap_or_else(|| panic!("PNG {label} output buffer size overflow"));
                let mut buf = vec![0u8; buf_size];
                let frames = reader
                    .info()
                    .animation_control
                    .as_ref()
                    .map_or(1, |animation| {
                        u64::from(animation.num_frames)
                            + u64::from(reader.info().frame_control.is_none())
                    });
                for frame_idx in 0..frames {
                    reader.next_frame(&mut buf).unwrap_or_else(|e| {
                        panic!("invalid PNG frame {frame_idx} in {label}: {e}")
                    });
                }
                reader
                    .finish()
                    .unwrap_or_else(|e| panic!("truncated or trailing-corrupt PNG {label}: {e}"));
            } else if ext == "json" && (category == "items" || category == "blockstates") {
                let bytes =
                    fs::read(&path).unwrap_or_else(|e| panic!("failed to read {label}: {e}"));
                let doc: Value = serde_json::from_slice(&bytes)
                    .unwrap_or_else(|e| panic!("invalid JSON in {label}: {e}"));
                let mut refs = Vec::new();
                collect_model_refs(&doc, &["model", "base"], &mut refs);
                for model_ref in refs {
                    let (mns, mpath) = split_namespaced(&model_ref, "minecraft");
                    if owned.contains(mns) {
                        let target = assets_dir
                            .join(mns)
                            .join("models")
                            .join(format!("{mpath}.json"));
                        assert!(
                            target.is_file(),
                            "{label} references missing model {model_ref:?} ({})",
                            rel_display(&root, &target)
                        );
                    }
                }
            } else if ext == "json" && category == "models" {
                let bytes =
                    fs::read(&path).unwrap_or_else(|e| panic!("failed to read {label}: {e}"));
                let doc: Value = serde_json::from_slice(&bytes)
                    .unwrap_or_else(|e| panic!("invalid JSON in {label}: {e}"));
                let is_astemir_json = matches!(subcat, "entity" | "attachable")
                    || (doc.get("bones").is_some_and(Value::is_array)
                        && doc.get("texture_width").is_some());
                if is_astemir_json {
                    validate_astemir_model_schema(&doc, &label);
                } else {
                    if let Some(parent) = doc.get("parent").and_then(Value::as_str) {
                        let (pns, ppath) = split_namespaced(parent, "minecraft");
                        if owned.contains(pns) {
                            let target = assets_dir
                                .join(pns)
                                .join("models")
                                .join(format!("{ppath}.json"));
                            assert!(
                                target.is_file(),
                                "{label} references missing parent model {parent:?} ({})",
                                rel_display(&root, &target)
                            );
                        }
                    }
                    if let Some(textures) = doc.get("textures").and_then(Value::as_object) {
                        for (slot, val) in textures {
                            let Some(tex) = val.as_str() else { continue };
                            if tex.starts_with('#') {
                                continue;
                            }
                            let (tns, tpath) = split_namespaced(tex, "minecraft");
                            if owned.contains(tns) {
                                let target = assets_dir
                                    .join(tns)
                                    .join("textures")
                                    .join(format!("{tpath}.png"));
                                assert!(
                                    target.is_file(),
                                    "{label} texture slot {slot:?} references missing PNG {tex:?} ({})",
                                    rel_display(&root, &target)
                                );
                            }
                        }
                    }
                    if let Some(overrides_val) = doc.get("overrides") {
                        let overrides = overrides_val
                            .as_array()
                            .unwrap_or_else(|| panic!("{label}: `overrides` must be a JSON array"));
                        for (idx, ov) in overrides.iter().enumerate() {
                            let model_ref = ov
                                .get("model")
                                .and_then(Value::as_str)
                                .filter(|s| !s.is_empty())
                                .unwrap_or_else(|| {
                                    panic!(
                                        "{label}: overrides[{idx}] missing non-empty string `model`"
                                    )
                                });
                            let (mns, mpath) = split_namespaced(model_ref, "minecraft");
                            if owned.contains(mns) {
                                let target = assets_dir
                                    .join(mns)
                                    .join("models")
                                    .join(format!("{mpath}.json"));
                                assert!(
                                    target.is_file(),
                                    "{label} overrides[{idx}] references missing model {model_ref:?} ({})",
                                    rel_display(&root, &target)
                                );
                            }
                        }
                    }
                }
            } else if ext == "json" && category == "particles" {
                let bytes =
                    fs::read(&path).unwrap_or_else(|e| panic!("failed to read {label}: {e}"));
                let doc: Value = serde_json::from_slice(&bytes)
                    .unwrap_or_else(|e| panic!("invalid JSON in {label}: {e}"));
                assert!(
                    doc.is_object(),
                    "{label}: particle definition must be a JSON object"
                );
                let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if file_name.ends_with(".particle.json") {
                    let effect = doc
                        .get("particle_effect")
                        .and_then(Value::as_object)
                        .unwrap_or_else(|| panic!("{label}: missing `particle_effect` object"));
                    let desc = effect
                        .get("description")
                        .and_then(Value::as_object)
                        .unwrap_or_else(|| {
                            panic!("{label}: missing `particle_effect.description` object")
                        });
                    let ident = desc.get("identifier").and_then(Value::as_str).unwrap_or("");
                    assert!(
                        !ident.is_empty(),
                        "{label}: missing non-empty `particle_effect.description.identifier`"
                    );
                    assert!(
                        effect.get("components").is_some_and(Value::is_object),
                        "{label}: missing `particle_effect.components` object"
                    );
                    if let Some(tex) = desc
                        .get("basic_render_parameters")
                        .and_then(|b| b.get("texture"))
                        .and_then(Value::as_str)
                        && !tex.is_empty()
                        && !matches!(
                            tex,
                            "atlas.terrain"
                                | "astemirlib_re:textures/emitter/particles"
                                | "textures/eternal/archies-dinos/particle/smoke"
                        )
                    {
                        let clean = tex.strip_suffix(".png").unwrap_or(tex);
                        let (tns, tpath) = split_namespaced(clean, "minecraft");
                        let rel_tex = tpath.strip_prefix("textures/").unwrap_or(tpath);
                        if owned.contains(tns) {
                            let target = assets_dir
                                .join(tns)
                                .join("textures")
                                .join(format!("{rel_tex}.png"));
                            assert!(
                                target.is_file(),
                                "{label} references missing particle texture {tex:?} ({})",
                                rel_display(&root, &target)
                            );
                        }
                    }
                } else if let Some(textures_val) = doc.get("textures") {
                    let textures = textures_val.as_array().unwrap_or_else(|| {
                        panic!("{label}: particle `textures` must be a JSON array")
                    });
                    for (idx, item) in textures.iter().enumerate() {
                        let tex = item.as_str().filter(|s| !s.is_empty()).unwrap_or_else(|| {
                            panic!("{label}: particle textures[{idx}] must be a non-empty string")
                        });
                        let (tns, tpath) = split_namespaced(tex, "minecraft");
                        if owned.contains(tns) {
                            let target = assets_dir
                                .join(tns)
                                .join("textures")
                                .join("particle")
                                .join(format!("{tpath}.png"));
                            assert!(
                                target.is_file(),
                                "{label} references missing particle sprite {tex:?} ({})",
                                rel_display(&root, &target)
                            );
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn builtin_modding_area_layout_and_discovery_contract() {
    let root = repo_root();
    let modding_dir = root.join("crates/horizon-client/src/game/modding");
    assert!(
        modding_dir.join(".game-area").is_file(),
        "missing .game-area marker in {}",
        rel_display(&root, &modding_dir)
    );

    let mut builtin_count = 0usize;
    for entry in fs::read_dir(&modding_dir)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", modding_dir.display()))
    {
        let path = entry.expect("dir entry").path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if path.is_file() && name.starts_with("builtin_") && name.ends_with(".rs") {
            let stem = name.strip_suffix(".rs").expect(".rs suffix");
            assert!(
                !stem.is_empty()
                    && stem.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                    && !stem.as_bytes()[0].is_ascii_digit(),
                "{} is not a valid Rust module identifier for horizon-game-discovery",
                rel_display(&root, &path)
            );
            builtin_count += 1;
        }
    }
    assert!(
        builtin_count >= 11,
        "expected at least 11 builtin_*.rs modules in {}, found {builtin_count}",
        rel_display(&root, &modding_dir)
    );
}

#[test]
fn prepared_game_files_overlay_builds_cleanly_for_all_mods() {
    let root = repo_root();
    let base = root.join(".local/horizon-client/26.3");
    if !base.join("entity-types.json").is_file() {
        return;
    }
    let mut mods = Vec::new();
    let mut enabled_pairs = Vec::new();
    for dir in mod_dirs(&root) {
        let (pkg, content) = load_package_and_content(&dir);
        enabled_pairs.push((pkg.manifest.id.clone(), mod_api::Side::Both));
        mods.push(horizon_client::mod_content::ContentMod {
            id: pkg.manifest.id,
            content,
            jars: pkg.manifest.jar,
        });
    }
    let dropped = horizon_client::mod_content::drop_dangling_remainders(&mut mods);
    assert!(
        dropped.is_empty(),
        "dangling crafting_remainder dropped mods: {dropped:?}"
    );
    let inventory = horizon_mod_package::enabled::EnabledMods::new(enabled_pairs);
    let out =
        std::env::temp_dir().join(format!("horizon_mod_parity_overlay_{}", std::process::id()));
    let _ = fs::remove_dir_all(&out);
    fs::create_dir_all(&out).expect("create temp overlay dir");
    let jar_store = out.join("jars");
    let cache_dir = out.join("cache");
    fs::create_dir_all(&jar_store).expect("create temp jar store");
    fs::create_dir_all(&cache_dir).expect("create temp cache dir");

    let prepared = horizon_client::mod_content::resource_root(
        &base, &jar_store, &mods, &cache_dir, &inventory,
    )
    .unwrap_or_else(|e| {
        let _ = fs::remove_dir_all(&out);
        panic!("prepared game files failed to build with all built-in mods: {e}")
    });

    // Exercise the real world-creation / world-entry loaders on the merged overlay!
    let resolved = horizon_client::mod_content::resolved_resources(
        &base,
        prepared.clone(),
        &jar_store,
        &mods,
        cache_dir.join("resolved"),
    )
    .unwrap_or_else(|e| {
        let _ = fs::remove_dir_all(&out);
        panic!("resolved_resources failed: {e}")
    });
    let assets = horizon_client::assets::Assets::load(&prepared).unwrap_or_else(|e| {
        let _ = fs::remove_dir_all(&out);
        panic!("Assets::load failed: {e}")
    });
    let biomes = horizon_client::biome::Biomes::load(&resolved).unwrap_or_else(|e| {
        let _ = fs::remove_dir_all(&out);
        panic!("Biomes::load failed: {e}")
    });
    let _mobs = horizon_client::mobs::MobTypes::load(&prepared).unwrap_or_else(|e| {
        let _ = fs::remove_dir_all(&out);
        panic!("MobTypes::load failed: {e}")
    });
    let facts = horizon_client::blocks::BlockFacts::load(&prepared, assets.registry)
        .unwrap_or_else(|e| {
            let _ = fs::remove_dir_all(&out);
            panic!("BlockFacts::load failed: {e}")
        });
    let mod_id_list: Vec<&str> = mods.iter().map(|m| m.id.as_str()).collect();
    let inputs = horizon_world::native_load_context::LoadInputs::new(
        BTreeMap::new(),
        prepared.join("settings"),
    );
    let load_ctx = horizon_world::native_load_context::LoadContext::new(
        horizon_world::native_load_context::DataLoadOrigin::ServerDataLoad,
        std::sync::Arc::new(inputs),
        mod_id_list,
    );
    let item_data = std::sync::Arc::new(
        horizon_world::item_defaults::ItemData::load(&prepared, load_ctx.clone()).unwrap_or_else(
            |e| {
                let _ = fs::remove_dir_all(&out);
                panic!("ItemData::load failed: {e}")
            },
        ),
    );
    let items = horizon_client::items::Items::load(
        &prepared,
        assets.registry,
        &facts,
        &horizon_world::loot::PackOverlay::NONE,
        item_data.defaults(),
    )
    .unwrap_or_else(|e| {
        let _ = fs::remove_dir_all(&out);
        panic!("Items::load failed: {e}")
    });
    let _loot = horizon_client::structure_blocks::loot_data(
        &prepared,
        &horizon_world::loot::PackOverlay::NONE,
        item_data.defaults(),
    );
    let _recipes = horizon_client::crafting::Recipes::load(
        &prepared,
        &items,
        &horizon_world::loot::PackOverlay::NONE,
        &load_ctx,
    )
    .unwrap_or_else(|e| {
        let _ = fs::remove_dir_all(&out);
        panic!("Recipes::load failed: {e}")
    });
    let _data = horizon_client::vanillagen::shared_data_from(
        &prepared.join("worldgen"),
        &horizon_world::worldgen::overrides::WorldgenOverrides::default(),
        assets.registry,
        resolved.data(),
    )
    .unwrap_or_else(|e| {
        let _ = fs::remove_dir_all(&out);
        panic!("vanillagen::shared_data_from failed: {e}")
    });
    for dim in [
        "minecraft:overworld",
        "minecraft:the_nether",
        "minecraft:the_end",
    ] {
        let terrain = horizon_client::vanillagen::VanillaTerrain::for_dimension(
            horizon_client::vanillagen::TerrainResources {
                data: Some(resolved.data()),
                dir: &prepared.join("worldgen"),
                registry: assets.registry,
                biomes: &biomes,
                item_data: &item_data,
            },
            12345,
            dim,
        )
        .unwrap_or_else(|e| {
            let _ = fs::remove_dir_all(&out);
            panic!("VanillaTerrain::for_dimension({dim}) failed: {e}")
        });
        // Actually generate a chunk at (0, 0) in Overworld!
        if dim == "minecraft:overworld" {
            use horizon_client::streaming::ChunkGenerator;
            let mut worker = terrain.worker();
            let _proto = terrain.proto(&mut worker, 0, 0);
        }
    }
    let _adv = horizon_client::lan::ServerAdvancements::load(
        &prepared,
        &horizon_world::loot::PackOverlay::NONE,
        BTreeMap::new(),
        std::collections::HashMap::new(),
    );
    // Verify every mod advancement uses 26.3 predicate `type` (not 1.21.1 `condition`).
    for dir in mod_dirs(&root) {
        let mut data_files = Vec::new();
        walk_files(&dir.join("data"), &mut data_files);
        for file in data_files {
            let rel = rel_display(&root, &file);
            if !rel.contains("/advancement/")
                || file.extension().and_then(|e| e.to_str()) != Some("json")
            {
                continue;
            }
            let text = fs::read_to_string(&file).expect("read advancement json");
            let val: Value = serde_json::from_str(&text).expect("parse advancement json");
            if let Some(criteria) = val.get("criteria").and_then(Value::as_object) {
                for (cname, crit) in criteria {
                    let Some(conds) = crit.get("conditions").and_then(Value::as_object) else {
                        continue;
                    };
                    for field in ["entity", "player", "location"] {
                        if let Some(pred) = conds.get(field) {
                            assert!(
                                pred.get("type").and_then(Value::as_str).is_some(),
                                "{rel}: criteria[{cname}].conditions.{field} must be a 26.3 predicate object with `type`, got {pred}"
                            );
                        }
                    }
                }
            }
        }
    }
    let _ = fs::remove_dir_all(&out);
    eprintln!(
        "Full world-creation overlay pipeline succeeded for {} mods",
        mods.len()
    );
}
