#!/usr/bin/env python3
"""Universal 9-Pillar Mod Coverage Extractor & Auditor for Horizon Mod Port Studio v7.0.

Covers EVERY Minecraft mod subsystem beyond basic items/blocks/entities across Forge, NeoForge,
Fabric, Balm, Architectury, Citadel, AstemirLib, GeckoLib, and compiled bytecode mods:
  1. 3D Armor, Weapons, Attachables, Player Anims & Render Layers
  2. Worldgen, Structures, Natural Spawning (Biome/Structure Modifiers) & POI
  3. Loot Modifiers, Chest/Equipment Injections, Custom Recipes & Trades
  4. Enchantments, Potions/Brewing, Damage Types, Paintings, Banners, Music Discs & Advancements
  5. Block Entities, Containers/Menus, Custom Shaders & HUD Assets
  6. Abilities, Data Components, Attachments, Entity Attributes & Curios Slots
  7. Network Packets, Keybinds, Commands, Configs & Pickup/Interaction Rules
  8. Multi-Format Guidebooks & Cross-Namespace Assets
  9. Deep Per-Mob Entity Profiles (AI Goals, Food/Tame, Sounds, Variants, Multipart, Layers, Spawns)
"""

from __future__ import annotations

import json
import re
import zipfile
from pathlib import Path
from typing import Any

from .visuals import find_java_resource_roots


def _strip_comments(src: str) -> str:
    return re.sub(
        r'"(?:\\.|[^"\\])*"|//[^\n]*|/\*.*?\*/',
        lambda m: m.group(0) if m.group(0).startswith('"') else " ",
        src,
        flags=re.S,
    )


def _camel_to_snake(name: str) -> str:
    s = re.sub(r"^(?:Entity|Model|Layer|Item|Block|TileEntity|BlockEntity|Message|Packet|Goal|AI)", "", name)
    s = re.sub(r"(?:Entity|Model|Layer|Item|Block|TileEntity|BlockEntity|Message|Packet|Screen|Menu|Renderer|Goal)$", "", s)
    s = re.sub(r"(?<!^)(?=[A-Z])", "_", s).lower().strip("_")
    return re.sub(r"_+", "_", s)


def _iter_java_sources(java_root: Path) -> list[Path]:
    if not java_root or not java_root.is_dir():
        return []
    return sorted(
        p for p in java_root.rglob("*.java")
        if not any(part in ("build", "test", "generated", ".gradle", "out") for part in p.parts)
    )


def _iter_bytecode_classes(java_root: Path) -> list[Path]:
    if not java_root or not java_root.is_dir():
        return []
    return sorted(
        p for p in java_root.rglob("*.class")
        if "$" not in p.stem and not any(part in ("build", "test") for part in p.parts)
    )


def _collect_resource_files(root: Path | None) -> tuple[list[tuple[str, Path | None]], list[tuple[str, Path | None]]]:
    """Return `(assets_rel_list, data_rel_list)` across ALL namespaces (including cross-namespace assets!)."""
    assets_out: list[tuple[str, Path | None]] = []
    data_out: list[tuple[str, Path | None]] = []
    if not root or not root.exists():
        return assets_out, data_out
    if root.is_file() and root.suffix.lower() in (".jar", ".zip"):
        try:
            with zipfile.ZipFile(root, "r") as zf:
                for zn in sorted(zf.namelist()):
                    if zn.endswith("/"):
                        continue
                    if zn.startswith("assets/"):
                        assets_out.append((zn[len("assets/"):], None))
                    elif zn.startswith("data/"):
                        data_out.append((zn[len("data/"):], None))
        except Exception:
            pass
        return assets_out, data_out

    seen_a: set[str] = set()
    seen_d: set[str] = set()
    roots = find_java_resource_roots(root)
    if (root / "assets").is_dir() or (root / "data").is_dir():
        if root not in roots:
            roots.insert(0, root)
    for rr in roots:
        ad = rr / "assets"
        if ad.is_dir():
            for f in sorted(ad.rglob("*")):
                if f.is_file():
                    rel = f.relative_to(ad).as_posix()
                    if rel not in seen_a:
                        seen_a.add(rel)
                        assets_out.append((rel, f))
        dd = rr / "data"
        if dd.is_dir():
            for f in sorted(dd.rglob("*")):
                if f.is_file():
                    rel = f.relative_to(dd).as_posix()
                    if rel not in seen_d:
                        seen_d.add(rel)
                        data_out.append((rel, f))
    return assets_out, data_out


def _read_json_safe(root: Path, zip_prefix: str, rel: str, fpath: Path | None) -> Any:
    try:
        if fpath and fpath.is_file():
            return json.loads(fpath.read_text("utf-8-sig", errors="replace"))
        if root.is_file() and root.suffix.lower() in (".jar", ".zip"):
            with zipfile.ZipFile(root, "r") as zf:
                return json.loads(zf.read(f"{zip_prefix}/{rel}").decode("utf-8-sig", errors="replace"))
    except Exception:
        return None
    return None


def extract_universal_pillars(
    java_root: Path | None,
    namespaces: list[str],
    blueprint: dict[str, Any] | None = None,
) -> dict[str, Any]:
    """Extract all 9 universal Minecraft mod pillars from Java source/bytecode + resources."""
    ns_set = set(namespaces or [])
    out: dict[str, Any] = {
        # Pillar 1: 3D Armor, Weapons, Attachables, Player Anims & Render Layers
        "armor_models": [],
        "weapon_classes": [],
        "attachables": [],
        "player_anims": [],
        "render_layers": [],
        # Pillar 2: Worldgen, Structures, Natural Spawns & POI
        "biome_modifiers": [],
        "spawn_entities": [],
        "structure_modifiers": [],
        "worldgen_structures": [],
        "worldgen_features": [],
        "worldgen_pools": [],
        "poi_types": [],
        # Pillar 3: Loot Modifiers, Chest/Equipment Injects, Custom Recipes & Trades
        "loot_modifiers": [],
        "chest_inject_loots": [],
        "custom_recipes": [],
        "recipe_serializers": [],
        "trades": [],
        # Pillar 4: Enchantments, Potions, Damage Types, Paintings, Banners, Discs & Advancements
        "enchantments": [],
        "potions": [],
        "damage_types": [],
        "paintings": [],
        "banner_patterns": [],
        "music_discs": [],
        "advancements": [],
        "recipe_advancements": [],
        "criterion_triggers": [],
        # Pillar 5: Block Entities, Menus, Shaders & HUD
        "block_entities": [],
        "block_entity_renderers": [],
        "menus": [],
        "shaders": [],
        "hud_textures": [],
        # Pillar 6: Abilities, Data Components, Attachments, Attributes & Curios Slots
        "curios_slots": {},
        "curios_slot_tags": [],
        "abilities": [],
        "synergies": [],
        "data_components": [],
        "attachments": [],
        "attributes": [],
        # Pillar 7: Network Packets, Keybinds, Commands, Configs & Pickup Rules
        "network_packets": [],
        "keybinds": [],
        "commands": [],
        "config_classes": [],
        "config_keys_count": 0,
        "pickup_tags": [],
        # Pillar 8: Multi-Format Guidebooks & Cross-Namespace Assets
        "book_entries": [],
        "custom_assets_extra": [],
        "cross_namespace_assets": [],
        # Pillar 9: Deep Per-Mob Entity Profiles
        "mob_profiles": {},
        "spawn_details": {},
        # Pillar 10: Mixin Injection Map, Event Hooks & Vanilla Hooks (Brewing/Dispenser/Trades/Tabs)
        "mixin_map": [],
        "event_handlers": [],
        "vanilla_hooks": [],
        # Pillar 11: JEI / REI / EMI Recipe Categories, Mod Plugins & Tooltip Extensions
        "jei_categories": [],
        "mod_plugins": [],
        "tooltip_hooks": [],
        # Pillar 12: Tags, Data Maps, Curios Entities, Special Data & Config Keys
        "data_tags": [],
        "data_maps": [],
        "curios_entities": [],
        "special_data": [],
        "config_entries": [],
    }
    if not java_root or not java_root.exists():
        return out

    assets_list, data_list = _collect_resource_files(java_root)
    java_files = _iter_java_sources(java_root)
    class_files = [] if java_files else _iter_bytecode_classes(java_root)

    # -----------------------------------------------------------------------
    # A. Resource-driven extraction (works identically for source & bytecode!)
    # -----------------------------------------------------------------------
    spawn_ents_set: set[str] = set()
    for rel, fp in assets_list:
        parts = rel.split("/")
        ns = parts[0] if parts else ""
        low = rel.lower()
        # Cross-namespace assets (e.g. reliquified_artifacts shipping assets/relics/textures/gui/*.png!)
        if ns_set and ns not in ns_set and ns != "minecraft":
            out["cross_namespace_assets"].append(rel)
            continue

        if "/models/attachable/" in low and low.endswith((".json", ".astemirmodel")):
            out["attachables"].append(Path(rel).stem)
        elif "/animations/player/" in low and low.endswith((".json", ".astemiranim")):
            out["player_anims"].append(rel.split("/animations/player/", 1)[1])
        elif "/shaders/" in low:
            out["shaders"].append(rel.split("/shaders/", 1)[1])
        elif "/textures/hud/" in low and low.endswith(".png"):
            out["hud_textures"].append(rel.split("/textures/hud/", 1)[1])
        elif "/textures/abilities/" in low and low.endswith(".png"):
            out["abilities"].append(Path(rel).stem)
        elif "/textures/synergies/" in low and low.endswith(".png"):
            out["synergies"].append(Path(rel).stem)
        elif "/textures/painting/" in low and low.endswith(".png"):
            out["paintings"].append(Path(rel).stem)
        elif "/sounds/music_disc/" in low and low.endswith(".ogg"):
            out["music_discs"].append(Path(rel).stem)
        elif "/book/" in low and low.endswith(".json"):
            out["book_entries"].append(rel)
        elif "/guidebook/" in low and low.endswith(".json"):
            out["book_entries"].append(rel)
        elif "/waystone_runes/" in low or "/punchy_rules/" in low or "/trashslot/" in low or "/atlases/" in low or "/skate_model_mappings/" in low:
            out["custom_assets_extra"].append(rel)

    for rel, fp in data_list:
        parts = rel.split("/")
        ns = parts[0] if parts else ""
        low = rel.lower()

        # Curios slot definitions (`data/<ns>/curios/slots/*.json`), entity slots & item tags
        if "/curios/slots/" in low and low.endswith(".json"):
            sid = Path(rel).stem
            jdoc = _read_json_safe(java_root, "data", rel, fp)
            out["curios_slots"][sid] = {
                "size": jdoc.get("size", 1) if isinstance(jdoc, dict) else 1,
                "order": jdoc.get("order") if isinstance(jdoc, dict) else None,
                "icon": jdoc.get("icon", "") if isinstance(jdoc, dict) else "",
                "add_cosmetic": bool(jdoc.get("add_cosmetic", False)) if isinstance(jdoc, dict) else False,
                "render_toggle": bool(jdoc.get("render_toggle", True)) if isinstance(jdoc, dict) else True,
            }
        elif "/curios/entities/" in low and low.endswith(".json"):
            out["curios_entities"].append(Path(rel).stem)
        elif ns == "curios" and ("/tags/item/" in low or "/tags/items/" in low) and low.endswith(".json"):
            out["curios_slot_tags"].append(Path(rel).stem)

        # Skip unrelated test namespaces
        if ns.endswith("-test") or ns == "data":
            continue

        # Worldgen / Biome Modifiers / Structures (also capture exact per-mob spawn rules!)
        if "/biome_modifier/" in low and low.endswith(".json"):
            out["biome_modifiers"].append(Path(rel).stem)
            jdoc = _read_json_safe(java_root, "data", rel, fp)
            if isinstance(jdoc, dict):
                biomes_raw = jdoc.get("biomes", "")
                biomes_lbl = ", ".join(biomes_raw[:3]) if isinstance(biomes_raw, list) else str(biomes_raw)
                sp = jdoc.get("spawners")
                sp_list = sp if isinstance(sp, list) else ([sp] if isinstance(sp, dict) else [])
                for entry in sp_list:
                    if isinstance(entry, dict) and isinstance(entry.get("type"), str):
                        m_eid = entry["type"].split(":")[-1]
                        spawn_ents_set.add(m_eid)
                        out["spawn_details"].setdefault(m_eid, []).append({
                            "biomes": biomes_lbl[:80],
                            "weight": entry.get("weight", 0),
                            "min": entry.get("minCount", 1),
                            "max": entry.get("maxCount", 1),
                        })
        elif "/structure_modifier/" in low or "/worldgen_modifier/" in low:
            out["structure_modifiers"].append(Path(rel).stem)
        elif "/worldgen/structure/" in low or "/worldgen/structure_set/" in low or ("/structure/" in low and low.endswith(".nbt")):
            out["worldgen_structures"].append(rel)
        elif "/worldgen/configured_feature/" in low or "/worldgen/placed_feature/" in low or "/worldgen/feature/" in low:
            out["worldgen_features"].append(Path(rel).stem)
        elif "/worldgen/template_pool/" in low or "/rs_pool_additions/" in low or "/rs_pieces_spawn_counts/" in low:
            out["worldgen_pools"].append(Path(rel).stem)

        # Loot Modifiers & Chest / Equipment / Gameplay Injections
        elif "/loot_modifiers/" in low and low.endswith(".json"):
            out["loot_modifiers"].append(Path(rel).stem)
        elif ("/loot_table/" in low or "/loot_tables/" in low) and any(
            seg in low for seg in ("/chests/", "/inject/", "/entity_equipment/", "/gameplay/")
        ) and low.endswith(".json"):
            out["chest_inject_loots"].append(rel.split("/", 2)[-1])

        # Custom Recipes & Trades
        elif "/capsid_recipes/" in low and low.endswith(".json"):
            out["custom_recipes"].append(f"capsid:{Path(rel).stem}")
        elif "/recipe/archie_trade/" in low and low.endswith(".json"):
            out["trades"].append(Path(rel).stem)

        # Damage Types, Banner Patterns, Advancements
        elif "/damage_type/" in low and low.endswith(".json"):
            out["damage_types"].append(Path(rel).stem)
        elif "/tags/banner_pattern/" in low and low.endswith(".json"):
            out["banner_patterns"].append(Path(rel).stem)
        elif ("/advancement/" in low or "/advancements/" in low) and low.endswith(".json"):
            if "/recipes/" in low:
                out["recipe_advancements"].append(Path(rel).stem)
            else:
                out["advancements"].append(Path(rel).stem)
        elif "/data_maps/" in low and low.endswith(".json"):
            out["data_maps"].append(rel.split("/data_maps/", 1)[1])
        elif any(seg in low for seg in ("/structure_special_blocks/", "/structure_special_entities/", "/lithostitched/", "/unbreakables/", "/accessories/")) and low.endswith(".json"):
            out["special_data"].append(rel)
        elif "/tags/" in low and low.endswith(".json") and (not ns_set or ns in ns_set):
            t_rel = rel.split("/tags/", 1)[1]
            out["data_tags"].append(t_rel)
            if t_rel.startswith(("block/", "blocks/", "entity_type/", "entity_types/")):
                out["pickup_tags"].append("tags/" + t_rel)

    # -----------------------------------------------------------------------
    # B. Java Source Extraction (all 9 pillars + Deep Mob Profiles!)
    # -----------------------------------------------------------------------
    layer_to_mob: dict[str, list[str]] = {}
    config_keys = 0

    for jf in java_files:
        cls = jf.stem
        rel_j = jf.relative_to(java_root).as_posix()
        rel_low = rel_j.lower()
        try:
            raw_txt = jf.read_text("utf-8", errors="replace")
        except Exception:
            continue
        code = _strip_comments(raw_txt)

        # 1. Armor 3D Models, Weapons, Render Layers
        if not cls.endswith(("Registry", "Layers", "Locations")) and (
            "/model/layered/" in rel_low
            or "/models/items/" in rel_low
            or (cls.startswith("Model") and bool(re.search(r"(?:hat|cap$|helmet|boots|chestplate|elytra|sombrero|fedora|kimono|headgear|shell|armor)", cls.lower())))
            or (cls.endswith("Model") and ("/wearable/" in rel_low or "/curio/" in rel_low or "/armor/" in rel_low or "/items/" in rel_low))
        ):
            if "CubeListBuilder" in code or "AdvancedModelBox" in code or "HumanoidModel" in code:
                out["armor_models"].append(cls)

        if (
            cls.startswith("Layer")
            or cls.endswith("Layer")
            or "implements ICurioRenderer" in code
            or "extends RenderLayer" in code
        ) and not cls.endswith(("Registry", "Location")):
            out["render_layers"].append(cls)
            # Link Layer to entity ID heuristically (e.g. LayerGrizzlyHoney -> grizzly_bear, LayerElephantItem -> elephant)
            lk = _camel_to_snake(cls)
            if lk:
                layer_to_mob.setdefault(lk, []).append(cls)

        if (
            any(k in cls.lower() for k in ("sword", "whip", "sprayer", "ray", "carver", "mace", "claw", "scythe", "bow", "staff", "gun", "spear", "shield"))
            and ("extends Item" in code or "extends SwordItem" in code or "extends ShieldItem" in code or "extends ProjectileWeaponItem" in code)
        ):
            out["weapon_classes"].append(cls)

        # 2. Worldgen Features & POI & Spawns
        for rv in re.findall(r"(?:DeferredRegister|Register)<\s*PoiType(?:\s*<[^>]*>)?\s*>\s+(\w+)", code):
            for m in re.finditer(rf"\b{re.escape(rv)}\.register\s*\(\s*\"([a-z0-9_]+)\"", code):
                out["poi_types"].append(m.group(1))
        if "AMWorldRegistry" in cls or "BiomeModifier" in cls:
            for m in re.finditer(r'AMEntityRegistry\.([A-Z0-9_]+)\.get\(\)', code):
                spawn_ents_set.add(m.group(1).lower())
        if "extends Feature<" in code:
            out["worldgen_features"].append(cls)

        # 3. Custom Recipe Serializers & Loot Modifiers
        for rv in re.findall(r"(?:DeferredRegister|Register)<\s*RecipeSerializer(?:\s*<[^>]*>)?\s*>\s+(\w+)", code):
            for m in re.finditer(rf"\b{re.escape(rv)}\.register\s*\(\s*\"([a-z0-9_]+)\"", code):
                out["recipe_serializers"].append(m.group(1))
        if "IGlobalLootModifier" in code or "extends LootModifier" in code:
            if not cls.endswith("Registry"):
                out["loot_modifiers"].append(cls)

        # 4. Enchantments, Potions, Paintings, Banner Patterns, Criterion Triggers
        # Restrict `.register(...)` to the specific DeferredRegister/Register variable declared for that registry!
        for reg_type, dst_key in (
            ("Enchantment", "enchantments"),
            ("Potion", "potions"),
            ("PaintingVariant", "paintings"),
            ("BannerPattern", "banner_patterns"),
            ("Attribute", "attributes"),
            ("AttachmentType", "attachments"),
        ):
            r_vars = re.findall(rf"(?:DeferredRegister|Register)<\s*{reg_type}(?:\s*<[^>]*>)?\s*>\s+(\w+)", code)
            for rv in r_vars:
                for m in re.finditer(rf"\b{re.escape(rv)}\.register\s*\(\s*\"([a-z0-9_]+)\"", code):
                    out[dst_key].append(m.group(1))
        if "SimpleCriterionTrigger" in code or "implements CriterionTrigger" in code:
            out["criterion_triggers"].append(cls)

        # 5. Block Entities, Renderers & Menus
        be_vars = re.findall(r"(?:DeferredRegister|Register)<\s*BlockEntityType(?:\s*<[^>]*>)?\s*>\s+(\w+)", code)
        be_vars += re.findall(r"BalmBlockEntityRegistrar\s+(\w+)", code)
        for rv in be_vars:
            for m in re.finditer(rf"\b{re.escape(rv)}\.register(?:BlockEntity)?\s*\(\s*\"([a-z0-9_]+)\"", code):
                out["block_entities"].append(m.group(1))
        if not be_vars and "extends BlockEntity" in code and not cls.startswith("Abstract"):
            out["block_entities"].append(_camel_to_snake(cls) or cls)
        if "implements BlockEntityRenderer" in code or "extends BlockEntityRenderer" in code:
            out["block_entity_renderers"].append(cls)
        if "extends AbstractContainerMenu" in code:
            out["menus"].append(cls)
        for rv in re.findall(r"(?:DeferredRegister|Register)<\s*MenuType(?:\s*<[^>]*>)?\s*>\s+(\w+)", code):
            for m in re.finditer(rf"\b{re.escape(rv)}\.register\s*\(\s*\"([a-z0-9_]+)\"", code):
                out["menus"].append(m.group(1))

        # 6. Abilities & Data Components
        if "/component/ability/" in rel_low and not cls.startswith("Abstract"):
            out["abilities"].append(_camel_to_snake(cls) or cls)
        if "AbilityData.builder(" in code:
            for m in re.finditer(r'AbilityData\.builder\s*\(\s*"([a-z0-9_]+)"', code):
                out["abilities"].append(m.group(1))
        dc_vars = re.findall(r"(?:DeferredRegister\.DataComponents|(?:DeferredRegister|Register)<\s*DataComponentType(?:\s*<[^>]*>)?\s*>)\s+(\w+)", code)
        dc_vars += re.findall(r"BalmDataComponentRegistrar\s+(\w+)", code)
        for rv in dc_vars:
            for m in re.finditer(rf"\b{re.escape(rv)}\.register(?:Component|ComponentType)?\s*\(\s*\"([a-z0-9_]+)\"", code):
                out["data_components"].append(m.group(1))
        if "DataComponent" in cls and not dc_vars:
            for m in re.finditer(r'register(?:Component|ComponentType)?\s*\(\s*"([a-z0-9_]+)"', code):
                out["data_components"].append(m.group(1))

        # 7. Network Packets, Keybinds, Commands, Configs
        if (
            "implements CustomPacketPayload" in code
            or cls.startswith("Message")
            or cls.endswith(("Packet", "Payload", "Message"))
            or "/network/message/" in rel_low
            or "/network/payload/" in rel_low
            or "/network/client/" in rel_low
            or "/network/server/" in rel_low
        ) and not cls.endswith(("Handler", "Registry", "Helper", "Events")):
            out["network_packets"].append(cls)
        if "new KeyMapping" in code:
            for m in re.finditer(r'new\s+KeyMapping\s*\(\s*"([^"]+)"', code):
                out["keybinds"].append(m.group(1))
        if "Commands.literal(" in code:
            for m in re.finditer(r'Commands\.literal\s*\(\s*"([a-z0-9_-]+)"', code):
                if m.group(1) not in ("add", "remove", "set", "get", "list", "clear", "reset", "reload", "help"):
                    out["commands"].append(m.group(1))
        if ("Config" in cls or "/config/" in rel_low) and any(
            k in code for k in ("ModConfigSpec", "ForgeConfigSpec", "define(", "defineInRange(", "ConfigValue", "BalmConfig", "AutoConfig", "public static boolean", "public static int", "public static double")
        ):
            out["config_classes"].append(cls)
            for mc in re.finditer(r'\.define(?:InRange|List|Enum)?\s*\(\s*"([^"]+)"\s*,\s*([^,)\n]{1,36})', code):
                config_keys += 1
                if len(out["config_entries"]) < 80:
                    out["config_entries"].append({"class": cls, "key": mc.group(1), "default": mc.group(2).strip()})
            for ms in re.finditer(r"public\s+static\s+(?:boolean|int|double|float)\s+([a-zA-Z0-9_]+)\s*=\s*([^;\n]{1,28});", code):
                config_keys += 1
                if len(out["config_entries"]) < 80:
                    out["config_entries"].append({"class": cls, "key": ms.group(1), "default": ms.group(2).strip()})

        # 10. Mixin Injection Map, Event Hooks & Vanilla Hooks (Brewing/Dispenser/Trades/CreativeTabs)
        if "@Mixin" in code[:1200]:
            targets: list[str] = []
            m_mix = re.search(r"@Mixin\s*\(([^)]+)\)", code)
            if m_mix:
                raw_t = m_mix.group(1)
                targets.extend(re.findall(r"([A-Za-z0-9_$]+)\.class", raw_t))
                targets.extend(t.split(".")[-1] for t in re.findall(r'"([A-Za-z0-9_.$]+)"', raw_t))
            hooks = re.findall(
                r"@(?:Inject|Redirect|ModifyVariable|ModifyArg|ModifyArgs|ModifyReturnValue|ModifyExpressionValue|WrapOperation|WrapWithCondition|Overwrite)\s*\([^)]*?method\s*=\s*\{?\s*\"([^\"]+)\"",
                code,
                re.S,
            )
            hooks = [h.split("(")[0].strip() for h in hooks]
            accessors = re.findall(r"@(?:Accessor|Invoker)\s*(?:\(\s*\"([^\"]+)\"\s*\))?", code)
            accessors = [a for a in accessors if a]
            out["mixin_map"].append({
                "mixin": cls,
                "targets": sorted(set(targets))[:6],
                "hooks": sorted(set(hooks))[:10],
                "accessors": sorted(set(accessors))[:8],
                "file": rel_j,
            })

        if "@SubscribeEvent" in code:
            for me in re.finditer(r"@SubscribeEvent(?:\([^)]*\))?\s+(?:public\s+|private\s+|protected\s+)?(?:static\s+)?void\s+(\w+)\s*\(\s*(?:final\s+)?([A-Z][A-Za-z0-9_.$]*)", code):
                out["event_handlers"].append({
                    "class": cls,
                    "method": me.group(1),
                    "event": me.group(2).split(".")[-1],
                    "file": rel_j,
                })
        elif ".onEvent(" in code or ".register(" in code and "Callback" in code:
            for me in re.finditer(r"onEvent\s*\(\s*([A-Z][A-Za-z0-9_]*)\.class", code):
                out["event_handlers"].append({
                    "class": cls,
                    "method": "onEvent",
                    "event": me.group(1),
                    "file": rel_j,
                })

        if any(k in code for k in ("BrewingRecipeRegistry", "RegisterBrewingRecipesEvent", "PotionBrewing.Builder", "addMix(")):
            out["vanilla_hooks"].append(f"Brewing:{cls}")
        if "DispenserBlock.registerBehavior" in code or "registerDispenseBehavior" in code:
            out["vanilla_hooks"].append(f"Dispenser:{cls}")
        if "VillagerTradesEvent" in code or "WandererTradesEvent" in code:
            out["vanilla_hooks"].append(f"VillagerTrades:{cls}")
        if "CreativeModeTab" in code and ("register(" in code or "builder()" in code) and not cls.endswith("Mixin"):
            out["vanilla_hooks"].append(f"CreativeTab:{cls}")

        # 11. JEI / REI / EMI Recipe Categories, Mod Plugins & Tooltip Extensions
        if not any(t in cls for t in ("Test", "Tests", "Mock", "Helper", "Manager", "Lookup", "Builder", "Codec")):
            if re.search(r"\bclass\s+" + re.escape(cls) + r"\b[^{]*(?:implements[^{]*\bIRecipeCategory\b|extends\s+[A-Za-z0-9_]*RecipeCategory\b)", code):
                if not cls.startswith(("Abstract", "Base")):
                    out["jei_categories"].append(cls)
            if re.search(r"\b(?:implements|extends)\b[^{]*\b(?:IModPlugin|EmiPlugin|REIClientPlugin|REIServerPlugin)\b", code):
                out["mod_plugins"].append(cls)
        if any(k in code for k in ("appendHoverText(", "ItemTooltipEvent", "addToTooltip(")) and not cls.endswith("Tests"):
            out["tooltip_hooks"].append(cls)

        # 9. Deep Per-Mob Entity Profile (`Entity*.java` or `*Entity.java`)
        # Strip generic `<...>` parameters from class header so `BackLayer<T extends LivingEntity>` is NEVER misclassified as a mob!
        m_cls_hdr = re.search(r"\bclass\s+" + re.escape(cls) + r"\b[^{]{0,300}\{", code)
        cls_hdr = m_cls_hdr.group(0) if m_cls_hdr else ""
        for _ in range(3):
            cls_hdr = re.sub(r"<[^<>]*>", "", cls_hdr)
        is_mob_cls = bool(
            cls_hdr
            and not cls.endswith(("Mixin", "BlockEntity", "TileEntity", "Part", "PartEntity", "Layer", "Renderer", "Model", "Screen", "Menu", "Event", "Category"))
            and "@Mixin" not in code[:600]
            and re.search(
                r"\bextends\s+[A-Za-z0-9_]*(?:Entity|Monster|Animal|Mob|PathfinderMob|TamableAnimal|AbstractGolem|WaterAnimal|FlyingMob|SchoolingFish)\b",
                cls_hdr,
            )
            and not re.search(
                r"\bextends\s+[A-Za-z0-9_]*(?:BlockEntity|TileEntity|Goal|AI|Projectile|Arrow|Layer|Renderer|Model|Event)\b",
                cls_hdr,
            )
        )
        if is_mob_cls:
            eid = _camel_to_snake(cls) or cls.lower()
            goals_raw: list[str] = []
            # Standard GoalSelector / TargetSelector (`addGoal(prio, new GoalName(...))` & `new Outer.InnerGoal(...)`)
            for gm in re.finditer(r"(?:goalSelector|targetSelector)\.addGoal\s*\([^,]+,\s*new\s+(?:[A-Z]\w*\.)?([A-Z][A-Za-z0-9_]*)", code):
                goals_raw.append(gm.group(1))
            # Static factory / Brain / SmartBrainLib / Behavior goals (`addActivity`, `BrainActivityGroup`, `new *Behavior(...)`)
            if "Brain" in code or "Behavior" in code:
                for bm in re.finditer(r"\bnew\s+([A-Z][A-Za-z0-9_]*(?:Behavior|Task|Goal|Sensor))\s*\(", code):
                    goals_raw.append(bm.group(1))
            # Inner `*Goal` classes defined directly inside the entity class (e.g. `class FishMeleeAttackGoal extends Goal`)
            for im in re.finditer(r"\bclass\s+([A-Z][A-Za-z0-9_]*(?:Goal|AI|Behavior))\b", code):
                goals_raw.append(im.group(1))
            goals = sorted(set(goals_raw))
            # Food / Tame items referenced inside isFood(...) or mobInteract(...)
            foods: list[str] = []
            m_food = re.search(r"boolean\s+isFood\s*\([^)]*\)\s*\{([^}]{1,700})\}", code, re.S)
            if m_food:
                foods.extend(re.findall(r"[A-Za-z0-9_]*(?:Items|ItemRegistry|TagRegistry|Tags)\.([A-Z0-9_]+)", m_food.group(1)))
            # Ambient / Hurt / Death sounds
            sounds_map: dict[str, str] = {}
            for smeth, skey in (("getAmbientSound", "ambient"), ("getHurtSound", "hurt"), ("getDeathSound", "death")):
                m_snd = re.search(rf"{smeth}\s*\([^)]*\)\s*\{{([^}}]{{1,350}})\}}", code, re.S)
                if m_snd:
                    ms = re.search(r"[A-Za-z0-9_]*Sound[A-Za-z0-9_]*\.([A-Z0-9_]+)", m_snd.group(1))
                    if ms:
                        sounds_map[skey] = ms.group(1).lower()
            has_variant = bool(re.search(r"DATA_VARIANT|VARIANT|getVariant\s*\(|setVariant\s*\(", code))
            has_multipart = bool(re.search(r"isMultipartEntity|getParts\s*\(|PartEntity|SimplePart", code))
            has_interact = bool(re.search(r"\bmobInteract\s*\(", code))
            has_baby = bool(re.search(r"\bgetBreedOffspring\s*\(|\bisBaby\s*\(", code))
            has_tame = bool(re.search(r"TamableAnimal|setTame\(|isTame\(|setOrderedToSit", code))
            has_ride = bool(re.search(r"Saddleable|isSaddled\(|getControllingPassenger|startRiding", code))
            out["mob_profiles"][eid] = {
                "class": cls,
                "ai_goals": goals[:24],
                "ai_goal_count": len(goals),
                "food_items": sorted(set(f.lower() for f in foods))[:8],
                "sounds": sounds_map,
                "has_variants": has_variant,
                "multipart": has_multipart,
                "interact": has_interact,
                "baby": has_baby,
                "tameable": has_tame,
                "rideable": has_ride,
                "render_layers": [],
                "natural_spawn": eid in spawn_ents_set,
            }

    # -----------------------------------------------------------------------
    # C. Bytecode-only fallback (e.g. Archie's Dinosaurs extracted .class dir!)
    # -----------------------------------------------------------------------
    if class_files:
        for cf in class_files:
            cls = cf.stem
            rel_low = cf.relative_to(java_root).as_posix().lower()
            if "/model/armor/" in rel_low and not cls.startswith(("Abstract", "Base")):
                out["armor_models"].append(cls)
            elif "/items/armor/" in rel_low or "armor" in cls.lower() and "item" in cls.lower():
                out["weapon_classes"].append(cls)
            elif any(k in cls.lower() for k in ("claw", "mace", "scythe", "horn", "sword", "spear")) and cls.endswith("Item"):
                out["weapon_classes"].append(cls)
            elif "/networking/" in rel_low and cls.endswith(("Message", "Packet")) and not cls.startswith(("Abstract", "Base")):
                out["network_packets"].append(cls)
            elif (cls.endswith("Layer") or cls.startswith("Layer")) and not cls.startswith(("Abstract", "Base")) and "mixin" not in cls.lower():
                out["render_layers"].append(cls)
            elif (cls.endswith("KeyMappings") or "keymapping" in cls.lower()) and "mixin" not in cls.lower():
                out["keybinds"].append(cls)
            elif cls.endswith("Config") and "mixin" not in cls.lower():
                out["config_classes"].append(cls)
            elif cls.endswith("BlockEntity") and "mixin" not in rel_low:
                out["block_entities"].append(_camel_to_snake(cls) or cls)
            elif cls.endswith("Menu") and "mixin" not in rel_low:
                out["menus"].append(cls)
            elif cls.endswith("Command"):
                out["commands"].append(cls)
            elif "/entity/mob/" in rel_low and cls.endswith("Entity") and "part" not in cls.lower() and "$" not in cls:
                eid = _camel_to_snake(cls) or cls.lower()
                out["mob_profiles"].setdefault(eid, {
                    "class": cls,
                    "ai_goals": [],
                    "ai_goal_count": 0,
                    "food_items": [],
                    "sounds": {},
                    "has_variants": False,
                    "multipart": False,
                    "interact": True,
                    "baby": True,
                    "tameable": True,
                    "rideable": True,
                    "render_layers": [],
                    "natural_spawn": True,
                })
        # Extract per-mob AI goals from: (1) `/mob/<dino>/ai/*.class`, (2) inner `$*Goal.class`,
        # and (3) fast constant-pool scan of `<Mob>Entity.class` + `<Mob>AI.class`!
        cp_ai_re = re.compile(
            r"/([A-Z][A-Za-z0-9_$]*(?:Goal|Behavior|Sensor|CombatAttack|EnragedAttack|RangedAttack|MeleeAttack|SonicBoom|Emerging|Listening|Sniffing|Roar|Scream|Flee|HideFromEntities|DrinkLava|EatPile|FollowPack|TakeOffForTarget|FollowOwner|ProtectOwner|FollowFriend|GoAway|ListenToPlayer))(?![A-Za-z0-9_])"
        )
        for cf in class_files:
            rel_low = cf.relative_to(java_root).as_posix().lower()
            stem = cf.stem
            # (1) Dedicated /mob/<mob>/ai/*.class folder
            m_ai = re.search(r"/mob/([a-z0-9_]+)/ai/([^/]+)\.class$", rel_low)
            if m_ai and "$" not in stem and not stem.endswith(("State", "Navigation", "PathNavigation")):
                mid_e = m_ai.group(1)
                if mid_e in out["mob_profiles"] and stem.lower() != f"{mid_e}ai":
                    out["mob_profiles"][mid_e]["ai_goals"].append(stem)
            # (2) Inner `$*Goal.class` inside `/mob/<mob>/` (e.g. `CoralosaurEntity$FishMeleeAttackGoal.class`)
            m_mob = re.search(r"/mob/([a-z0-9_]+)/", rel_low)
            if m_mob:
                mid_e = m_mob.group(1)
                if mid_e in out["mob_profiles"]:
                    if "$" in stem and re.search(r"(?:Goal|Behavior|Sensor)$", stem):
                        out["mob_profiles"][mid_e]["ai_goals"].append(stem.split("$", 1)[1])
                    # (3) Constant-pool scan on `<Mob>Entity.class` or `<Mob>AI.class`
                    if "$" not in stem and (stem.endswith("Entity") or stem.endswith("AI")):
                        try:
                            raw_cp = cf.read_bytes().decode("latin1", errors="ignore")
                            for ref in cp_ai_re.findall(raw_cp):
                                clean_ref = ref.split("$")[-1] if "$" in ref else ref
                                if len(clean_ref) >= 5 and clean_ref not in ("Goal", "Behavior", "Sensor"):
                                    out["mob_profiles"][mid_e]["ai_goals"].append(clean_ref)
                        except Exception:
                            pass
            if "multipart" in rel_low:
                for eid in out["mob_profiles"]:
                    if eid in rel_low:
                        out["mob_profiles"][eid]["multipart"] = True
        for prof in out["mob_profiles"].values():
            prof["ai_goals"] = sorted(set(prof["ai_goals"]))[:24]
            prof["ai_goal_count"] = len(prof["ai_goals"])

    # Drop generic shared base armor-model wrappers (e.g. `ADArmorModel`, `ModArmorModel`) when concrete armor models exist
    if len(out["armor_models"]) > 1:
        out["armor_models"] = [
            am for am in out["armor_models"]
            if not re.match(r"^(?:[A-Z]{1,3}|Mod|Custom|Base|Abstract)ArmorModel$", am)
        ]

    # Link discovered RenderLayers, Natural Spawns & Spawn Details back onto mob_profiles
    for eid, prof in out["mob_profiles"].items():
        if eid in spawn_ents_set:
            prof["natural_spawn"] = True
        sp_det = out["spawn_details"].get(eid) or out["spawn_details"].get(eid.replace("_", "")) or []
        if sp_det:
            prof["spawns"] = sp_det[:6]
        e_compact = eid.replace("_", "")
        matched_layers: list[str] = []
        for lcls in out["render_layers"]:
            ll = lcls.lower()
            if eid in ll or e_compact in ll or (eid.split("_")[0] in ll and len(eid.split("_")[0]) >= 5):
                matched_layers.append(lcls)
        prof["render_layers"] = sorted(set(matched_layers))

    # Deduplicate & sort all string-list fields cleanly (preserve structured dict lists)
    for k, v in list(out.items()):
        if isinstance(v, list) and (not v or all(isinstance(x, str) for x in v)):
            out[k] = sorted(set(v))
    out["mixin_map"].sort(key=lambda x: x.get("mixin", ""))
    out["event_handlers"].sort(key=lambda x: (x.get("event", ""), x.get("class", ""), x.get("method", "")))
    out["spawn_entities"] = sorted(spawn_ents_set)
    out["config_keys_count"] = config_keys
    return out


# ---------------------------------------------------------------------------
# Deep Per-Mob, Per-Goal Java <-> Rust AI Parity Engine (v8.5)
# ---------------------------------------------------------------------------

_JAVA_TO_RUST_GOAL_MAP: list[tuple[re.Pattern[str], tuple[str, ...]]] = [
    (re.compile(r"(?:^float|swim|findwater)", re.I), ("float", "randomswim", "smoothswimming", "swim")),
    (re.compile(r"(?:sitwhenordered|aisit|^sitgoal)", re.I), ("citadelsit", "sitwhenordered", "sitting", "ecadactionhold")),
    (re.compile(r"(?:melee|attackgoal|combatattack|enragedattack|actionmelee|chargemelee|flymelee|fishmelee)", re.I), ("meleeattack", "melee", "attack")),
    (re.compile(r"(?:tempt)", re.I), ("tempt", "wildtempt")),
    (re.compile(r"(?:followparent|rideparent)", re.I), ("followparent",)),
    (re.compile(r"(?:followowner|followfriend)", re.I), ("followowner", "follow_owner", "follow_friend")),
    (re.compile(r"(?:breed|mate)", re.I), ("breed", "mate")),
    (re.compile(r"(?:panic)", re.I), ("panic",)),
    (re.compile(r"(?:avoid|flee|goaway|hidefrom)", re.I), ("avoidentity", "flee", "avoid", "hide")),
    (re.compile(r"(?:stroll|wander|hopgoal|randomswim)", re.I), ("stroll", "randomswim", "wander")),
    (re.compile(r"(?:lookatplayer|listentoplayer|facerandom)", re.I), ("lookatplayer", "listening", "look_at")),
    (re.compile(r"(?:randomlookaround|lookaround)", re.I), ("randomlookaround",)),
    (re.compile(r"(?:hurtbytarget)", re.I), ("hurtbytarget", "adulthurtbytarget")),
    (re.compile(r"(?:ownerhurtby|friendhurtby)", re.I), ("ownerhurtby",)),
    (re.compile(r"(?:ownerhurttarget|friendhurttarget|protectowner)", re.I), ("ownerhurt", "protect_owner")),
    (re.compile(r"(?:nearestattackable|nearesttarget|nearestplayer|targetgoal|set\w*attacktarget)", re.I), ("nearesttarget", "target")),
    (re.compile(r"(?:leap|pounce|tackle)", re.I), ("leap", "tackle", "pounce")),
    (re.compile(r"(?:roar)", re.I), ("roar",)),
    (re.compile(r"(?:sonicboom)", re.I), ("sonic_boom", "sonicboom")),
    (re.compile(r"(?:emerging|emerge)", re.I), ("emerging", "emerge")),
    (re.compile(r"(?:sniff)", re.I), ("sniff",)),
    (re.compile(r"(?:scream)", re.I), ("scream",)),
    (re.compile(r"(?:drinklava)", re.I), ("drink_lava", "lava_charge", "lava")),
    (re.compile(r"(?:eatpile)", re.I), ("eat_pile", "food_block", "therimoss_food")),
    (re.compile(r"(?:landonglove|glove)", re.I), ("falconry", "glove")),
    (re.compile(r"(?:takeoff|fly|glide)", re.I), ("flying", "takeoff", "flight_move_controller", "fly")),
    (re.compile(r"(?:followpack|pack)", re.I), ("pack", "flock")),
    (re.compile(r"(?:ranged|shoot|spit)", re.I), ("ranged", "shoot", "projectile")),
    (re.compile(r"(?:sleep)", re.I), ("sleep",)),
    (re.compile(r"(?:beg)", re.I), ("beg",)),
    (re.compile(r"(?:breakdoor|opendoor)", re.I), ("door",)),
]

_GOAL_STOPWORDS = {
    "goal", "ai", "entity", "animal", "tameable", "custom", "action", "mob", "set",
    "from", "to", "for", "the", "of", "in", "on", "at", "by", "with", "not", "and",
    "random", "target", "nearest", "attackable", "entities", "player", "baby",
}


def _extract_brace_block(text: str, open_brace_pos: int, max_chars: int = 8000) -> str:
    depth = 1
    pos = open_brace_pos + 1
    end_cap = min(len(text), pos + max_chars)
    while pos < end_cap and depth > 0:
        ch = text[pos]
        if ch == "{":
            depth += 1
        elif ch == "}":
            depth -= 1
        pos += 1
    return text[open_brace_pos + 1:pos - 1]


def extract_rust_mob_ai(rust_text: str) -> dict[str, dict[str, Any]]:
    """Parse per-mob Rust AI goal registrations (`g.add`/`t.add`) and mob-scoped AI logic blocks."""
    out: dict[str, dict[str, Any]] = {}
    if not rust_text:
        return out

    def _entry(key: str) -> dict[str, Any]:
        return out.setdefault(key, {"goals": [], "has_register": False, "has_ai_step": False, "scope_text": ""})

    # 1. Match arms like `"ec_ad:chorusoatl" => { ... }` or `Species::BaldEagle => { ... }`
    arm_re = re.compile(
        r'(?:"[a-z0-9_]+:([a-z0-9_]+)"|Species::([A-Z][A-Za-z0-9_]*))\s*=>\s*\{',
    )
    goal_call_re = re.compile(
        r"\b(?:g|t|goals|targets)\.add\s*\(\s*\d+\s*,\s*(?:[a-zA-Z0-9_:]+\()?(?:[a-z0-9_]+::)*([A-Z][A-Za-z0-9_]*)",
    )
    for m in arm_re.finditer(rust_text):
        mob_id = m.group(1) or _camel_to_snake(m.group(2))
        if not mob_id:
            continue
        blk = _extract_brace_block(rust_text, m.end() - 1)
        ent = _entry(mob_id)
        ent["scope_text"] += "\n" + blk.lower()
        found_g = goal_call_re.findall(blk)
        if found_g:
            ent["has_register"] = True
            ent["goals"].extend(found_g)
        if any(tok in blk for tok in ("events.push", "start_action", "m.extra", "m.ai.", "m.velocity")):
            ent["has_ai_step"] = True

    # 2. Also scan `if m.kind.id == "ns:mob"` or `if species == Species::Mob` blocks
    if_re = re.compile(r'(?:kind\.id\s*==\s*"[a-z0-9_]+:([a-z0-9_]+)"|species\s*==\s*Species::([A-Z][A-Za-z0-9_]*))[^{]{0,120}\{')
    for m in if_re.finditer(rust_text):
        mob_id = m.group(1) or _camel_to_snake(m.group(2))
        if not mob_id:
            continue
        blk = _extract_brace_block(rust_text, m.end() - 1, max_chars=4000)
        ent = _entry(mob_id)
        ent["scope_text"] += "\n" + blk.lower()
        if any(tok in blk for tok in ("m.extra", "start_action", "events.push", "set_malus", "m.ai.")):
            ent["has_ai_step"] = True

    for ent in out.values():
        ent["goals"] = sorted(set(ent["goals"]))
    return out


def enrich_mob_profiles_with_rust_ai(pillars: dict[str, Any], rust_text: str) -> dict[str, dict[str, Any]]:
    """Compute per-mob, per-goal Java <-> Rust AI parity and attach directly onto `pillars['mob_profiles']`."""
    mobs = pillars.get("mob_profiles") or {}
    if not mobs:
        return {}
    rust_ai = extract_rust_mob_ai(rust_text)
    rust_low = (rust_text or "").lower()

    for eid, prof in mobs.items():
        e_comp = eid.replace("_", "")
        rai = rust_ai.get(eid) or next((v for k, v in rust_ai.items() if k.replace("_", "") == e_comp), None)
        r_goals = (rai or {}).get("goals") or []
        r_goals_low = {g.lower(): g for g in r_goals}
        scope_low = (rai or {}).get("scope_text") or ""
        has_rust = bool(rai and (rai.get("has_register") or rai.get("has_ai_step") or r_goals))
        if not has_rust and (f":{eid}" in rust_low or f"species::{e_comp}" in rust_low.replace("_", "")):
            has_rust = True

        # Also collect global Rust helper functions mentioning this mob's distinctive stem (e.g. `therimoss`, `obsidi`, `eagle`)
        stem_tok = eid.split("_")[0]
        extra_scope = ""
        if has_rust and len(stem_tok) >= 4:
            for fm in re.finditer(rf"fn\s+[a-z0-9_]*{re.escape(stem_tok[:5])}[a-z0-9_]*\s*\([^{{]*\{{", rust_low):
                extra_scope += "\n" + _extract_brace_block(rust_low, fm.end() - 1, max_chars=2500)
        full_scope = scope_low + "\n" + extra_scope

        j_goals = prof.get("ai_goals") or []
        parity_rows: list[dict[str, Any]] = []
        ported_cnt = 0
        for jg in j_goals:
            matched_lbl = ""
            if has_rust:
                # 1. Semantic Java Goal -> Rust Goal / Behavior equivalence check
                for pat, rust_cands in _JAVA_TO_RUST_GOAL_MAP:
                    if pat.search(jg):
                        for rc in rust_cands:
                            if rc in r_goals_low:
                                matched_lbl = r_goals_low[rc]
                                break
                            if rc in full_scope:
                                matched_lbl = rc
                                break
                        if matched_lbl:
                            break
                # 2. Custom goal keyword check inside this mob's Rust scope
                if not matched_lbl:
                    snake_g = _camel_to_snake(jg)
                    mob_words = set(eid.split("_"))
                    kw_toks = [t for t in snake_g.split("_") if len(t) >= 4 and t not in _GOAL_STOPWORDS and t not in mob_words]
                    if kw_toks:
                        # Exact compound snake phrase or >=1 distinctive keyword in mob's own Rust scope
                        compound = "_".join(kw_toks)
                        if len(compound) >= 6 and (compound in full_scope or compound in rust_low):
                            matched_lbl = compound
                        elif any(kw in full_scope for kw in kw_toks):
                            matched_lbl = next(kw for kw in kw_toks if kw in full_scope)
            is_ok = bool(matched_lbl)
            if is_ok:
                ported_cnt += 1
            parity_rows.append({"goal": jg, "ported": is_ok, "match": matched_lbl})

        prof["rust_ai_goals"] = r_goals
        prof["has_rust_ai"] = has_rust
        prof["ai_parity"] = parity_rows
        prof["ai_ported_count"] = ported_cnt
        prof["ai_total_count"] = len(j_goals)
        prof["ai_pct"] = round(100.0 * ported_cnt / len(j_goals), 1) if j_goals else (100.0 if has_rust else 0.0)
    return mobs


def audit_universal_pillars(
    mod_cfg: dict[str, Any],
    repo_root: Path,
    pillars: dict[str, Any],
    rust_text: str,
) -> tuple[list[dict[str, Any]], list[dict[str, Any]]]:
    """Compare all 9 extracted pillars against Horizon mod files & Rust code.

    Returns `(pillar_summary_rows, checks_to_append)`.
    """
    hdir_s = mod_cfg.get("horizon_mod_dir")
    hdir = (repo_root / hdir_s) if hdir_s else None
    h_assets_list, h_data_list = _collect_resource_files(hdir)
    h_assets_set = {r.lower() for r, _ in h_assets_list}
    h_data_set = {r.lower() for r, _ in h_data_list}
    rust_low = (rust_text or "").lower()

    def _has_in_rust(token: str) -> bool:
        t = token.lower()
        t_snake = _camel_to_snake(token)
        t_clean = re.sub(r"^(?:am_|ad_|curios_|waystones_|relics_|artifacts_|carryon_)", "", t)
        cands = {t, t_snake, t_clean, t.replace("_", "")}
        return any(len(c) >= 4 and c in rust_low for c in cands)

    def _count_matched_rust(items: list[str]) -> tuple[int, list[str]]:
        have = 0
        miss: list[str] = []
        for it in items:
            if _has_in_rust(it):
                have += 1
            else:
                miss.append(it)
        return have, miss

    def _count_matched_files(items: list[str], target_set: set[str], folder_hint: str = "") -> tuple[int, list[str]]:
        have = 0
        miss: list[str] = []
        for it in items:
            il = it.lower()
            stem = Path(il).stem
            found = any(
                (il in f or (folder_hint in f and (f.endswith(f"/{stem}.json") or f.endswith(f"/{stem}.png") or f.endswith(f"/{stem}.nbt") or f.endswith(f"/{stem}.ogg"))))
                for f in target_set
            )
            if found or _has_in_rust(stem):
                have += 1
            else:
                miss.append(it)
        return have, miss

    summary_rows: list[dict[str, Any]] = []
    checks: list[dict[str, Any]] = []

    def _add_pillar(
        pid: str,
        icon: str,
        title: str,
        have: int,
        total: int,
        missing: list[str],
        detail_bits: list[str],
        category: str,
        severity_if_missing: str = "warn",
    ) -> None:
        if total <= 0:
            return
        pct = round(100.0 * have / total, 1)
        status = "pass" if have >= total else (severity_if_missing if have == 0 or pct < 50 else "warn")
        summary_rows.append({
            "id": pid,
            "icon": icon,
            "title": title,
            "have": have,
            "total": total,
            "pct": pct,
            "status": status,
            "missing": missing[:15],
            "detail": " · ".join(detail_bits),
        })
        if status == "pass":
            checks.append({
                "id": f"pillar:{pid}",
                "category": category,
                "status": "pass",
                "title": f"[9-Pillar] {title}: {have}/{total} ({pct}%)",
                "java_val": f"{total} mục Java",
                "rust_val": f"{have}/{total} đã đối chiếu Horizon",
                "detail": " · ".join(detail_bits),
                "suggestion": "",
            })
        else:
            checks.append({
                "id": f"pillar:{pid}",
                "category": category,
                "status": status,
                "title": f"[9-Pillar] {title}: mới có {have}/{total} ({pct}%)",
                "java_val": f"{total} mục ({' · '.join(detail_bits)})",
                "rust_val": f"Còn thiếu {len(missing)} mục",
                "detail": "Thiếu: " + ", ".join(missing[:14]) + (f" ... (+{len(missing)-14})" if len(missing) > 14 else ""),
                "suggestion": f"Mở tab 🧠 Logic & Code hoặc bấm 🤖 Gửi AI sửa để port nhóm {title}.",
            })

    # Pillar 1: 3D Armor, Weapons, Attachables, Player Anims & Render Layers
    p1_items = (
        [f"armor:{x}" for x in pillars["armor_models"]]
        + [f"attachable:{x}" for x in pillars["attachables"]]
        + [f"layer:{x}" for x in pillars["render_layers"]]
    )
    if p1_items:
        h_arm, m_arm = _count_matched_rust(pillars["armor_models"])
        h_att, m_att = _count_matched_files(pillars["attachables"], h_assets_set, "/attachable/")
        h_lay, m_lay = _count_matched_rust(pillars["render_layers"])
        h1 = h_arm + h_att + h_lay
        m1 = [f"Armor:{x}" for x in m_arm] + [f"Attach:{x}" for x in m_att] + [f"Layer:{x}" for x in m_lay]
        bits = []
        if pillars["armor_models"]: bits.append(f"{len(pillars['armor_models'])} Giáp 3D")
        if pillars["attachables"]: bits.append(f"{len(pillars['attachables'])} Attachable")
        if pillars["player_anims"]: bits.append(f"{len(pillars['player_anims'])} Player Anim")
        if pillars["render_layers"]: bits.append(f"{len(pillars['render_layers'])} RenderLayer")
        _add_pillar("gear_layers", "🛡️", "Giáp 3D, Attachable & Render Layers", h1, len(p1_items), m1, bits, "render_bones", "warn")

    # Pillar 2: Worldgen, Structures, Natural Spawns & POI
    p2_total = len(pillars["biome_modifiers"]) + len(pillars["worldgen_structures"]) + len(pillars["worldgen_features"]) + len(pillars["poi_types"])
    if p2_total:
        h_bm, m_bm = _count_matched_files(pillars["biome_modifiers"], h_data_set, "biome_modifier")
        h_st, m_st = _count_matched_files(pillars["worldgen_structures"], h_data_set, "structure")
        h_ft, m_ft = _count_matched_files(pillars["worldgen_features"], h_data_set, "worldgen")
        h_poi, m_poi = _count_matched_rust(pillars["poi_types"])
        bits = []
        if pillars["biome_modifiers"]: bits.append(f"{len(pillars['biome_modifiers'])} BiomeSpawn ({len(pillars['spawn_entities'])} mob)")
        if pillars["worldgen_structures"]: bits.append(f"{len(pillars['worldgen_structures'])} Structure")
        if pillars["worldgen_features"]: bits.append(f"{len(pillars['worldgen_features'])} Feature")
        if pillars["poi_types"]: bits.append(f"{len(pillars['poi_types'])} POI")
        _add_pillar("worldgen_spawns", "🌍", "Worldgen, Công trình & Spawn tự nhiên", h_bm + h_st + h_ft + h_poi, p2_total, m_bm + m_st + m_ft + m_poi, bits, "data_refs", "warn")

    # Pillar 3: Loot Modifiers, Chest/Equipment Injects, Custom Recipes & Trades
    p3_total = len(pillars["loot_modifiers"]) + len(pillars["chest_inject_loots"]) + len(pillars["custom_recipes"]) + len(pillars["recipe_serializers"]) + len(pillars["trades"])
    if p3_total:
        h_lm, m_lm = _count_matched_files(pillars["loot_modifiers"], h_data_set, "loot_modifier")
        h_ci, m_ci = _count_matched_files(pillars["chest_inject_loots"], h_data_set, "loot_table")
        h_cr, m_cr = _count_matched_files([x.split(":")[-1] for x in pillars["custom_recipes"]], h_data_set, "recipe")
        h_rs, m_rs = _count_matched_rust(pillars["recipe_serializers"])
        h_tr, m_tr = _count_matched_files(pillars["trades"], h_data_set, "trade")
        bits = []
        if pillars["loot_modifiers"]: bits.append(f"{len(pillars['loot_modifiers'])} LootModifier")
        if pillars["chest_inject_loots"]: bits.append(f"{len(pillars['chest_inject_loots'])} Chest/Inject Loot")
        if pillars["custom_recipes"] or pillars["recipe_serializers"]:
            bits.append(f"{len(pillars['custom_recipes']) + len(pillars['recipe_serializers'])} Custom Recipe")
        if pillars["trades"]: bits.append(f"{len(pillars['trades'])} Giao dịch Trade")
        _add_pillar("loot_recipes", "🎁", "Loot Modifiers, Rương & Giao dịch", h_lm + h_ci + h_cr + h_rs + h_tr, p3_total, m_lm + m_ci + m_cr + m_rs + m_tr, bits, "data_refs", "warn")

    # Pillar 4: Enchantments, Potions, Damage Types, Paintings, Banners, Discs & Advancements
    p4_total = (
        len(pillars["enchantments"]) + len(pillars["potions"]) + len(pillars["damage_types"])
        + len(pillars["paintings"]) + len(pillars["banner_patterns"]) + len(pillars["music_discs"])
        + len(pillars["advancements"])
    )
    if p4_total:
        h_en, m_en = _count_matched_rust(pillars["enchantments"])
        h_po, m_po = _count_matched_rust(pillars["potions"])
        h_dt, m_dt = _count_matched_files(pillars["damage_types"], h_data_set, "damage_type")
        h_pa, m_pa = _count_matched_files(pillars["paintings"], h_assets_set, "painting")
        h_ba, m_ba = _count_matched_files(pillars["banner_patterns"], h_data_set, "banner_pattern")
        h_md, m_md = _count_matched_files(pillars["music_discs"], h_assets_set, "music_disc")
        h_ad, m_ad = _count_matched_files(pillars["advancements"], h_data_set, "advancement")
        bits = []
        if pillars["enchantments"]: bits.append(f"{len(pillars['enchantments'])} Enchantment")
        if pillars["potions"]: bits.append(f"{len(pillars['potions'])} Potion")
        if pillars["damage_types"]: bits.append(f"{len(pillars['damage_types'])} DamageType")
        if pillars["paintings"]: bits.append(f"{len(pillars['paintings'])} Tranh")
        if pillars["banner_patterns"]: bits.append(f"{len(pillars['banner_patterns'])} Cờ")
        if pillars["music_discs"]: bits.append(f"{len(pillars['music_discs'])} Đĩa nhạc")
        if pillars["advancements"]: bits.append(f"{len(pillars['advancements'])} Thành tựu")
        _add_pillar(
            "registry_extras", "✨", "Phù phép, Thuốc, Thành tựu & Mở rộng",
            h_en + h_po + h_dt + h_pa + h_ba + h_md + h_ad, p4_total,
            m_en + m_po + m_dt + m_pa + m_ba + m_md + m_ad, bits, "data_refs", "warn",
        )

    # Pillar 5: Block Entities, Menus, Shaders & HUD
    p5_total = len(pillars["block_entities"]) + len(pillars["menus"]) + len(pillars["shaders"]) + len(pillars["hud_textures"])
    if p5_total:
        h_be, m_be = _count_matched_rust(pillars["block_entities"])
        h_mn, m_mn = _count_matched_rust(pillars["menus"])
        h_sh, m_sh = _count_matched_files(pillars["shaders"], h_assets_set, "shaders")
        h_hu, m_hu = _count_matched_files(pillars["hud_textures"], h_assets_set, "hud")
        bits = []
        if pillars["block_entities"]: bits.append(f"{len(pillars['block_entities'])} BlockEntity")
        if pillars["menus"]: bits.append(f"{len(pillars['menus'])} Menu")
        if pillars["shaders"]: bits.append(f"{len(pillars['shaders'])} Shader")
        if pillars["hud_textures"]: bits.append(f"{len(pillars['hud_textures'])} HUD")
        _add_pillar("block_entities_ui", "🏭", "BlockEntity, Menu, Shader & HUD", h_be + h_mn + h_sh + h_hu, p5_total, m_be + m_mn + m_sh + m_hu, bits, "blocks", "warn")

    # Pillar 6: Abilities, Data Components, Attachments, Attributes & Curios Slots
    slot_ids = sorted(pillars["curios_slots"].keys())
    p6_total = len(slot_ids) + len(pillars["abilities"]) + len(pillars["data_components"]) + len(pillars["attachments"]) + len(pillars["attributes"])
    if p6_total:
        h_sl, m_sl = _count_matched_files(slot_ids, h_data_set, "curios")
        h_ab, m_ab = _count_matched_rust(pillars["abilities"])
        h_dc, m_dc = _count_matched_rust(pillars["data_components"])
        h_at, m_at = _count_matched_rust(pillars["attachments"])
        h_ar, m_ar = _count_matched_rust(pillars["attributes"])
        bits = []
        if slot_ids: bits.append(f"{len(slot_ids)} Curios Slot")
        if pillars["abilities"]: bits.append(f"{len(pillars['abilities'])} Ability")
        if pillars["synergies"]: bits.append(f"{len(pillars['synergies'])} Synergy")
        if pillars["data_components"]: bits.append(f"{len(pillars['data_components'])} DataComponent")
        if pillars["attachments"]: bits.append(f"{len(pillars['attachments'])} Attachment")
        if pillars["attributes"]: bits.append(f"{len(pillars['attributes'])} Attribute")
        _add_pillar("abilities_slots", "💍", "Kỹ năng (Abilities), Slot & Components", h_sl + h_ab + h_dc + h_at + h_ar, p6_total, m_sl + m_ab + m_dc + m_at + m_ar, bits, "behaviors", "warn")

    # Pillar 7: Network Packets, Keybinds, Commands, Configs & Pickup Rules
    p7_total = len(pillars["network_packets"]) + len(pillars["keybinds"]) + len(pillars["commands"]) + len(pillars["config_classes"])
    if p7_total:
        h_np, m_np = _count_matched_rust(pillars["network_packets"])
        h_kb, m_kb = _count_matched_rust(pillars["keybinds"])
        h_cm, m_cm = _count_matched_rust(pillars["commands"])
        h_cf, m_cf = _count_matched_rust(pillars["config_classes"])
        bits = []
        if pillars["network_packets"]: bits.append(f"{len(pillars['network_packets'])} Packet mạng")
        if pillars["keybinds"]: bits.append(f"{len(pillars['keybinds'])} Phím tắt")
        if pillars["commands"]: bits.append(f"{len(pillars['commands'])} Lệnh /cmd")
        if pillars["config_classes"]: bits.append(f"{len(pillars['config_classes'])} Config ({pillars['config_keys_count']} biến)")
        _add_pillar("systems_io", "📡", "Mạng, Phím tắt, Lệnh & Config", h_np + h_kb + h_cm + h_cf, p7_total, m_np + m_kb + m_cm + m_cf, bits, "behaviors", "warn")

    # Pillar 8: Multi-Format Guidebooks & Cross-Namespace Assets
    p8_total = len(pillars["book_entries"]) + len(pillars["cross_namespace_assets"]) + len(pillars["custom_assets_extra"])
    if p8_total:
        h_bk, m_bk = _count_matched_files(pillars["book_entries"], h_assets_set, "book")
        h_cn, m_cn = _count_matched_files(pillars["cross_namespace_assets"], h_assets_set, "")
        h_ex, m_ex = _count_matched_files(pillars["custom_assets_extra"], h_assets_set, "")
        bits = []
        if pillars["book_entries"]: bits.append(f"{len(pillars['book_entries'])} Trang sách")
        if pillars["cross_namespace_assets"]: bits.append(f"{len(pillars['cross_namespace_assets'])} Cross-NS Asset")
        if pillars["custom_assets_extra"]: bits.append(f"{len(pillars['custom_assets_extra'])} Custom Asset")
        _add_pillar("books_cross", "📖", "Sách hướng dẫn & Asset đặc thù", h_bk + h_cn + h_ex, p8_total, m_bk + m_cn + m_ex, bits, "files", "warn")

    # Pillar 9: Deep Per-Mob Entity Profiles
    mobs = pillars.get("mob_profiles") or {}
    if mobs:
        mob_ids = sorted(mobs.keys())
        h_m, m_m = _count_matched_rust(mob_ids)
        tot_goals = sum(p.get("ai_goal_count", 0) for p in mobs.values())
        tot_layers = sum(len(p.get("render_layers") or []) for p in mobs.values())
        tot_mp = sum(1 for p in mobs.values() if p.get("multipart"))
        bits = [f"{len(mob_ids)} Mob", f"{tot_goals} AI Goals", f"{tot_layers} RenderLayers"]
        if tot_mp:
            bits.append(f"{tot_mp} Multipart")
        _add_pillar("mob_profiles", "🧬", "Hồ sơ chi tiết Mob (AI/Food/Sound/Layers)", h_m, len(mob_ids), m_m, bits, "entities", "warn")

    # Pillar 10: Mixin Injection Map, Event Hooks & Vanilla Hooks (Brewing/Dispenser/Trades/CreativeTab)
    mix_list = pillars.get("mixin_map") or []
    ev_list = pillars.get("event_handlers") or []
    vh_list = pillars.get("vanilla_hooks") or []
    # Deduplicate event handlers by (class, event) so huge mods stay concise
    ev_unique = sorted({f"{e['event']}@{e['class']}" for e in ev_list})
    p10_total = len(mix_list) + len(ev_unique) + len(vh_list)
    if p10_total:
        h_mx = 0
        m_mx: list[str] = []
        for mx in mix_list:
            tgts = mx.get("targets") or []
            hks = mx.get("hooks") or []
            lbl = f"{mx['mixin']}→{','.join(tgts[:1])}" + (f"#{hks[0]}" if hks else "")
            if any(_has_in_rust(tok) for tok in [mx["mixin"], *hks]):
                h_mx += 1
            else:
                m_mx.append(lbl)
        h_ev, m_ev = _count_matched_rust([e.split("@", 1)[1] for e in ev_unique])
        m_ev_lbl = [e for e in ev_unique if not _has_in_rust(e.split("@", 1)[1])]
        h_vh, m_vh = _count_matched_rust([v.split(":", 1)[-1] for v in vh_list])
        m_vh_lbl = [v for v in vh_list if not _has_in_rust(v.split(":", 1)[-1])]
        bits = []
        if mix_list: bits.append(f"{len(mix_list)} Mixin")
        if ev_unique: bits.append(f"{len(ev_unique)} Event Hook")
        if vh_list: bits.append(f"{len(vh_list)} Vanilla Hook")
        _add_pillar("hooks_mixins", "⚡", "Mixin Vanilla, Event Hooks & Tương tác", h_mx + h_ev + h_vh, p10_total, m_mx + m_ev_lbl + m_vh_lbl, bits, "mixins", "warn")

    # Pillar 11: JEI / REI / EMI Recipe Categories, Mod Plugins & Tooltip Extensions
    jc_list = pillars.get("jei_categories") or []
    mp_list = pillars.get("mod_plugins") or []
    th_list = pillars.get("tooltip_hooks") or []
    p11_total = len(jc_list) + len(mp_list) + len(th_list)
    if p11_total:
        h_jc, m_jc = _count_matched_rust(jc_list)
        h_mp, m_mp = _count_matched_rust(mp_list)
        h_th, m_th = _count_matched_rust(th_list)
        bits = []
        if jc_list: bits.append(f"{len(jc_list)} RecipeCategory")
        if mp_list: bits.append(f"{len(mp_list)} Plugin JEI/EMI/REI")
        if th_list: bits.append(f"{len(th_list)} Tooltip Hook")
        _add_pillar("plugins_tooltips", "🔌", "JEI / Plugin tích hợp & Tooltip", h_jc + h_mp + h_th, p11_total, m_jc + m_mp + m_th, bits, "behaviors", "warn")

    # Pillar 12: Tags, Data Maps, Curios Entities & Special Data
    dt_list = pillars.get("data_tags") or []
    dm_list = pillars.get("data_maps") or []
    ce_list = pillars.get("curios_entities") or []
    sd_list = pillars.get("special_data") or []
    p12_total = len(dt_list) + len(dm_list) + len(ce_list) + len(sd_list)
    if p12_total:
        h_dt, m_dt = _count_matched_files(dt_list, h_data_set, "tags")
        h_dm, m_dm = _count_matched_files(dm_list, h_data_set, "data_maps")
        h_ce, m_ce = _count_matched_files(ce_list, h_data_set, "curios")
        h_sd, m_sd = _count_matched_files(sd_list, h_data_set, "")
        bits = []
        if dt_list: bits.append(f"{len(dt_list)} Tag JSON")
        if dm_list: bits.append(f"{len(dm_list)} DataMap")
        if ce_list: bits.append(f"{len(ce_list)} Curios Entity")
        if sd_list: bits.append(f"{len(sd_list)} Special Data")
        _add_pillar("tags_datamaps", "🏷️", "Tags, Data Maps & Dữ liệu mở rộng", h_dt + h_dm + h_ce + h_sd, p12_total, m_dt + m_dm + m_ce + m_sd, bits, "data_refs", "warn")

    # Pillar 13: Deep Per-Mob, Per-Goal AI Parity (Java Goals/Brain <-> Rust `register_goals`/`ai_step`)
    mobs_ai = enrich_mob_profiles_with_rust_ai(pillars, rust_text)
    ai_mobs_with_goals = [(eid, p) for eid, p in sorted(mobs_ai.items()) if (p.get("ai_total_count") or 0) > 0]
    if ai_mobs_with_goals:
        tot_j_goals = sum(p["ai_total_count"] for _, p in ai_mobs_with_goals)
        tot_r_goals = sum(p["ai_ported_count"] for _, p in ai_mobs_with_goals)
        ported_mobs_ai = [(eid, p) for eid, p in ai_mobs_with_goals if p.get("has_rust_ai")]
        miss_ai_labels: list[str] = []
        for eid, p in ported_mobs_ai:
            miss_g = [row["goal"] for row in (p.get("ai_parity") or []) if not row["ported"]]
            if miss_g:
                miss_ai_labels.append(f"{eid}: {', '.join(miss_g[:3])}" + (f" (+{len(miss_g)-3})" if len(miss_g) > 3 else ""))
                if len(miss_g) >= 2:
                    checks.append({
                        "id": f"ai:goals:{eid}",
                        "category": "behaviors",
                        "status": "warn",
                        "title": f"[AI Parity] Mob `{eid}`: đã khớp {p['ai_ported_count']}/{p['ai_total_count']} AI Goals ({p['ai_pct']}%)",
                        "java_val": f"{p['ai_total_count']} Java AI Goals ({', '.join(p['ai_goals'][:5])})",
                        "rust_val": f"Thiếu {len(miss_g)} Goal: {', '.join(miss_g[:5])}",
                        "detail": "Rust Goals hiện có: " + (", ".join(p.get("rust_ai_goals") or []) or "(chỉ có ai_step/logic riêng)"),
                        "suggestion": f"Mở `🔎 Hồ sơ` của `{eid}` và bấm `🤖 Copy AI Parity Brief` để port nốt các AI Goal còn thiếu!",
                    })
        for eid, p in ai_mobs_with_goals:
            if not p.get("has_rust_ai") and len(miss_ai_labels) < 15:
                miss_ai_labels.append(f"{eid} (0/{p['ai_total_count']})")
        bits = [
            f"{len(ported_mobs_ai)}/{len(ai_mobs_with_goals)} Mob có AI Rust",
            f"{tot_r_goals}/{tot_j_goals} AI Goals khớp",
        ]
        _add_pillar("mob_ai_parity", "🤖", "Đối chiếu AI Goals chi tiết (Java ↔ Rust)", tot_r_goals, tot_j_goals, miss_ai_labels, bits, "behaviors", "warn")

    return summary_rows, checks
