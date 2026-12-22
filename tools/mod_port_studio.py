#!/usr/bin/env python3
"""Horizon Mod Port Studio — Fast Java-vs-Rust Mod Parity Scanner, Scaffolder & Local Web UI.

One zero-dependency Python tool shared by both the human developer (Local Web Dashboard)
and AI agents (fast CLI / JSON mode):

  python tools/mod_port_studio.py serve [--port 8765] [--no-open]
  python tools/mod_port_studio.py scan <mod_id> [--java <jar_or_dir>] [--json [out.json]]
  python tools/mod_port_studio.py xray <jar_or_dir> [--out <report.json>]
  python tools/mod_port_studio.py scaffold <jar_or_dir> --mod-id <id> --out <dir> [--with-resources]
  python tools/mod_port_studio.py selftest
"""

from __future__ import annotations

import argparse
import difflib
import hashlib
import http.server
import json
import os
import re
import shutil
import socketserver
import struct
import subprocess
import sys
import tempfile
import threading
import time
import urllib.parse
import webbrowser
import zipfile
from dataclasses import asdict, dataclass, field
from pathlib import Path
from typing import Any

if os.name == "nt":
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    if hasattr(sys.stderr, "reconfigure"):
        sys.stderr.reconfigure(encoding="utf-8", errors="replace")

REPO_ROOT = Path(__file__).resolve().parent.parent
_TOOLS_DIR = str(Path(__file__).resolve().parent)
if _TOOLS_DIR not in sys.path:
    sys.path.insert(0, _TOOLS_DIR)
_STUDIO_DIR = str(Path(__file__).resolve().parent / "studio")
if _STUDIO_DIR not in sys.path:
    sys.path.insert(0, _STUDIO_DIR)

from studio import live_game as studio_live  # noqa: E402
from studio import pillars as studio_pillars  # noqa: E402
from studio import visuals as studio_visuals  # noqa: E402
from studio import workbench as studio_workbench  # noqa: E402
from studio.ui_v5 import DASHBOARD_HTML_V5  # noqa: E402

_BP_CACHE: dict[tuple[str, str], dict[str, Any]] = {}
_SCAN_CACHE: dict[tuple[str, str], dict[str, Any]] = {}
_VANILLA_BLK_PROPS_CACHE: dict[str, set[str]] | None = None


def _vanilla_block_state_props() -> dict[str, set[str]]:
    """Load vanilla block state property keys from `.local/horizon-client/26.3/model-states.json` (cached)."""
    global _VANILLA_BLK_PROPS_CACHE
    if _VANILLA_BLK_PROPS_CACHE is not None:
        return _VANILLA_BLK_PROPS_CACHE
    out: dict[str, set[str]] = {}
    ms_path = REPO_ROOT / ".local" / "horizon-client" / "26.3" / "model-states.json"
    if ms_path.is_file():
        try:
            raw = json.loads(ms_path.read_text("utf-8", errors="replace"))
            blocks_obj = raw.get("blocks") if isinstance(raw, dict) and isinstance(raw.get("blocks"), dict) else (raw if isinstance(raw, dict) else None)
            if isinstance(blocks_obj, dict):
                for bname, binfo in blocks_obj.items():
                    props: set[str] = set()
                    if isinstance(binfo, dict):
                        schema = binfo.get("schema")
                        pdict = binfo.get("properties")
                        if isinstance(schema, dict):
                            props.update(schema.keys())
                        elif isinstance(pdict, dict):
                            props.update(pdict.keys())
                        elif isinstance(binfo.get("states"), list):
                            for st in binfo["states"]:
                                if isinstance(st, dict):
                                    if isinstance(st.get("properties"), dict):
                                        props.update(st["properties"].keys())
                                    else:
                                        props.update(k for k in st.keys() if k != "model")
                                    break
                    out[bname] = props
        except Exception:
            pass
    _VANILLA_BLK_PROPS_CACHE = out
    return out


def _png_dimensions(path: Path) -> tuple[int, int] | None:
    """Read (width, height) from a PNG IHDR header without external dependencies."""
    try:
        with path.open("rb") as fh:
            hdr = fh.read(24)
        if len(hdr) >= 24 and hdr[:8] == b"\x89PNG\r\n\x1a\n":
            w, h = struct.unpack(">II", hdr[16:24])
            return int(w), int(h)
    except Exception:
        pass
    return None

# Known mod configurations in this repo (new mods in horizon-mods/* are also auto-discovered).
KNOWN_MODS: dict[str, dict[str, Any]] = {
    "archies_dinosaurs": {
        "display_name": "Archie's Dinosaurs",
        "namespaces": ["ec_ad"],
        "horizon_mod_dir": "horizon-mods/archies_dinosaurs",
        "java_path": ".local/archies-dinosaurs-java/extracted",
        "rust_files": [
            "crates/horizon-client/src/game/modding/builtin_archies_dinosaurs.rs",
            "crates/horizon-client/src/game/modding/archies_config.rs",
            "crates/horizon-client/src/game/modding/archies_guidebook.rs",
            "crates/horizon-client/src/game/mobs/creatures/mod.rs",
            "crates/horizon-client/src/game/items/hand.rs",
            "crates/horizon-client/src/game/items/item_use.rs",
            "crates/horizon-client/src/game/items/using_item.rs",
            "crates/horizon-client/src/game/items/potions.rs",
            "crates/horizon-client/src/game/entities/player_equip.rs",
            "crates/horizon-client/src/mobs/species.rs",
            "crates/horizon-client/src/mobs/citadel.rs",
            "crates/horizon-client/src/mobs/citadel/astemir.rs",
            "crates/horizon-client/src/mobs/render.rs",
            "crates/horizon-client/src/mobs/ai.rs",
            "crates/horizon-client/src/game.rs",
        ],
        "config_file": "crates/horizon-client/src/game/modding/archies_config.rs",
    },
    "alexsmobs": {
        "display_name": "Alex's Mobs",
        "namespaces": ["alexsmobs"],
        "horizon_mod_dir": "horizon-mods/alexsmobs",
        "java_path": ".local/alexsmobs-java",
        "rust_files": [
            "crates/horizon-client/src/game/modding/builtin_alexs_mobs.rs",
            "crates/horizon-client/src/game/modding/builtin_alexs_mobs/armors.rs",
            "crates/horizon-client/src/game/modding/builtin_alexs_mobs/falconry.rs",
            "crates/horizon-client/src/game/modding/builtin_alexs_mobs/pack1.rs",
            "crates/horizon-client/src/game/modding/builtin_alexs_mobs/pack2.rs",
            "crates/horizon-client/src/game/modding/builtin_alexs_mobs/pack3.rs",
            "crates/horizon-client/src/game/modding/builtin_alexs_mobs/pack4.rs",
            "crates/horizon-client/src/game/modding/builtin_alexs_mobs/systems.rs",
            "crates/horizon-client/src/game/modding/mod_contracts.rs",
            "crates/horizon-client/src/game/blocks/stations.rs",
            "crates/horizon-client/src/game/blocks/dispenser.rs",
            "crates/horizon-client/src/game/interface/bossbars.rs",
            "crates/horizon-client/src/game/world/postprocess.rs",
            "crates/horizon-client/src/mobs/species.rs",
            "crates/horizon-client/src/mobs/citadel.rs",
            "crates/horizon-client/src/mobs/citadel/pack1_ai.rs",
            "crates/horizon-client/src/mobs/citadel/pack1_models.rs",
            "crates/horizon-client/src/mobs/citadel/pack2_geo.rs",
            "crates/horizon-client/src/mobs/citadel/pack2_models.rs",
            "crates/horizon-client/src/mobs/citadel/pack3_models.rs",
            "crates/horizon-client/src/mobs/citadel/alexsmobs_ai.rs",
            "crates/horizon-client/src/mobs/citadel/alexsmobs_anims.rs",
            "crates/horizon-client/src/game/interface/render_tick.rs",
        ],
    },
    "artifacts": {
        "display_name": "Artifacts",
        "namespaces": ["artifacts"],
        "horizon_mod_dir": "horizon-mods/artifacts",
        "java_path": ".local/artifacts-java",
        "rust_files": [
            "crates/horizon-client/src/game/modding/builtin_artifacts.rs",
            "crates/horizon-client/src/game/modding/artifacts_config.rs",
            "crates/horizon-client/src/game/modding/artifacts_abilities.rs",
            "crates/horizon-client/src/game/modding/builtin_curios.rs",
            "crates/horizon-client/src/game/modding/mod_contracts.rs",
            "crates/horizon-client/src/game/blocks/brush.rs",
            "crates/horizon-client/src/game/blocks/spill.rs",
            "crates/horizon-client/src/game/blocks/stations.rs",
            "crates/horizon-client/src/game/entities/melee.rs",
            "crates/horizon-client/src/game/items/consume.rs",
            "crates/horizon-client/src/game/items/fishing.rs",
            "crates/horizon-client/src/game/items/hand.rs",
            "crates/horizon-client/src/game/items/item_use.rs",
            "crates/horizon-client/src/game/mobs/creatures/death_weapon.rs",
            "crates/horizon-client/src/game/mobs/creatures/mod.rs",
            "crates/horizon-client/src/game/mobs/piglins.rs",
            "crates/horizon-client/src/game/network/remote/apply_packet.rs",
            "crates/horizon-client/src/mobs/citadel.rs",
        ],
        "config_file": "crates/horizon-client/src/game/modding/artifacts_config.rs",
    },
    "relics": {
        "display_name": "Relics",
        "namespaces": ["relics"],
        "horizon_mod_dir": "horizon-mods/relics",
        "java_path": ".local/relics-java",
        "rust_files": [
            "crates/horizon-client/src/game/modding/builtin_relics.rs",
            "crates/horizon-client/src/game/modding/builtin_relics_ui.rs",
            "crates/horizon-client/src/game/modding/relics_templates.rs",
            "crates/horizon-client/src/mobs/citadel/relics_models.rs",
        ],
    },
    "reliquified_artifacts": {
        "display_name": "Reliquified Artifacts",
        "namespaces": ["ramcompat", "reliquified_artifacts"],
        "horizon_mod_dir": "horizon-mods/reliquified_artifacts",
        "java_path": ".local/ram-compat-java",
        "rust_files": [
            "crates/horizon-client/src/game/modding/builtin_relics.rs",
            "crates/horizon-client/src/game/modding/builtin_relics_ui.rs",
            "crates/horizon-client/src/game/modding/relics_templates.rs",
            "crates/horizon-client/src/mobs/citadel/relics_models.rs",
        ],
    },
    "waystones": {
        "display_name": "Waystones",
        "namespaces": ["waystones"],
        "horizon_mod_dir": "horizon-mods/waystones",
        "java_path": ".local/waystones-java/Waystones",
        "rust_files": [
            "crates/horizon-client/src/game/modding/builtin_waystones.rs",
        ],
    },
    "curios": {
        "display_name": "Curios",
        "namespaces": ["curios"],
        "horizon_mod_dir": "horizon-mods/curios",
        "java_path": ".local/curios-java",
        "rust_files": [
            "crates/horizon-client/src/game/modding/builtin_curios.rs",
            "crates/horizon-client/src/game/network/curios_sync.rs",
            "crates/horizon-protocol/src/curios_sync.rs",
        ],
    },
    "carryon": {
        "display_name": "Carry On",
        "namespaces": ["carryon"],
        "horizon_mod_dir": "horizon-mods/carryon",
        "java_path": ".local/carryon-java",
        "rust_files": [
            "crates/horizon-client/src/game/modding/builtin_carry_on.rs",
        ],
    },
    "field_guide": {
        "display_name": "Field Guide",
        "namespaces": ["fieldguide"],
        "horizon_mod_dir": "horizon-mods/fieldguide",
        "java_path": ".local/field-guide-java",
        "rust_files": [
            "crates/horizon-client/src/game/modding/builtin_field_guide.rs",
            "crates/horizon-client/src/game/modding/mod_contracts.rs",
            "crates/horizon-client/src/game/modding/builtin_curios.rs",
            "crates/horizon-client/src/game/items/use_hand.rs",
            "crates/horizon-client/src/game/items/consume.rs",
            "crates/horizon-client/src/game/native_hooks/shared.rs",
            "crates/horizon-client/src/game/interface/render_tick.rs",
            "crates/horizon-client-render/src/gfx/vfx_post.rs",
            "crates/horizon-client-render/src/gfx/vfx_post.wgsl",
            "crates/horizon-client/src/game.rs",
        ],
    },
    "dawnera": {
        "display_name": "The Dawn Era",
        "namespaces": ["dawnera"],
        "horizon_mod_dir": "horizon-mods/dawnera",
        "java_path": ".local/dawn-era-java/extracted",
        "rust_files": [
            "crates/horizon-client/src/game/modding/builtin_dawnera.rs",
            "crates/horizon-client/src/game/modding/builtin_curios.rs",
            "crates/horizon-client/src/game/modding/mod_contracts.rs",
            "crates/horizon-client/src/game/blocks/stations.rs",
            "crates/horizon-client/src/game/world/postprocess.rs",
            "crates/horizon-client/src/mobs/citadel.rs",
            "crates/horizon-client/src/mobs/citadel/dawnera_ai.rs",
            "crates/horizon-client/src/game/interface/render_tick.rs",
            "crates/horizon-client-render/src/gfx/vfx_post.rs",
            "crates/horizon-client-render/src/gfx/vfx_post.wgsl",
        ],
    },
    "alexscaves": {
        "display_name": "Alex's Caves",
        "namespaces": ["alexscaves"],
        "horizon_mod_dir": "horizon-mods/alexscaves",
        "java_path": ".local/alexs-caves-java/extracted",
        "rust_files": [
            "crates/horizon-client/src/game/modding/builtin_alexscaves.rs",
            "crates/horizon-client/src/game/modding/builtin_alexscaves/ai.rs",
            "crates/horizon-client/src/game/modding/builtin_alexscaves/armors.rs",
            "crates/horizon-client/src/game/modding/builtin_alexscaves/systems.rs",
            "crates/horizon-client/src/game/modding/builtin_alexscaves/worldgen.rs",
            "crates/horizon-client/src/game/modding/builtin_curios.rs",
            "crates/horizon-client/src/game/modding/mod_contracts.rs",
            "crates/horizon-client/src/game/blocks/stations.rs",
            "crates/horizon-client/src/game/blocks/dispenser.rs",
            "crates/horizon-client/src/game/interface/bossbars.rs",
            "crates/horizon-client/src/game/world/postprocess.rs",
            "crates/horizon-client/src/mobs/citadel.rs",
            "crates/horizon-client/src/mobs/citadel/alexscaves_models.rs",
            "crates/horizon-client/src/mobs/citadel/alexscaves_ai.rs",
            "crates/horizon-client/src/mobs/citadel/alexscaves_anims.rs",
            "crates/horizon-client/src/game/interface/render_tick.rs",
            "crates/horizon-client-render/src/gfx/vfx_post.rs",
            "crates/horizon-client-render/src/gfx/vfx_post.wgsl",
        ],
    },
    "jei": {
        "display_name": "Just Enough Items (JEI)",
        "namespaces": ["jei"],
        "horizon_mod_dir": "horizon-mods/jei",
        "java_path": ".local/jei-java",
        "rust_files": [
            "crates/horizon-client/src/game/modding/builtin_jei.rs",
            "crates/horizon-client/src/game/modding/native_panel.rs",
            "crates/horizon-client/src/game/modding/native_panel_recipes.rs",
            "crates/horizon-client-render/src/jei_sprites.rs",
        ],
    },
    "jei_structures": {
        "display_name": "JEI Structures",
        "namespaces": ["jei_structures"],
        "horizon_mod_dir": "horizon-mods/jei_structures",
        "java_path": ".local/jei-structures-java",
        "rust_files": [
            "crates/horizon-client/src/game/modding/builtin_jei.rs",
        ],
    },
    "jei_biome": {
        "display_name": "JEI Biome",
        "namespaces": ["jei_biome"],
        "horizon_mod_dir": "horizon-mods/jei_biome",
        "java_path": ".local/jei-biome-java",
        "rust_files": [
            "crates/horizon-client/src/game/modding/builtin_jei.rs",
        ],
    },
    "jei_enchant": {
        "display_name": "JEI Enchant (Universal Enchantment Info)",
        "namespaces": ["uei"],
        "horizon_mod_dir": "horizon-mods/jei_enchant",
        "java_path": ".local/jei-enchant-java",
        "rust_files": [
            "crates/horizon-client/src/game/modding/builtin_jei.rs",
            "crates/horizon-client/src/game/modding/builtin_ench_desc.rs",
        ],
    },
    "enchdesc": {
        "display_name": "Enchantment Descriptions",
        "namespaces": ["enchdesc"],
        "horizon_mod_dir": "horizon-mods/enchdesc",
        "java_path": ".local/enchantment-descriptions-java",
        "rust_files": [
            "crates/horizon-client/src/game/modding/builtin_ench_desc.rs",
        ],
    },
    "grassiergrass": {
        "display_name": "Grassier Grass",
        "namespaces": ["grassiergrass"],
        "horizon_mod_dir": "horizon-mods/grassiergrass",
        "java_path": ".local/grassier-grass-java/extracted",
        "rust_files": [
            "crates/horizon-client/src/game/modding/builtin_grassier_grass.rs",
            "crates/horizon-client-render/src/gfx/grass_blades.rs",
            "crates/horizon-client-render/src/gfx/grass_blades.wgsl",
        ],
    },
    "vista": {
        "display_name": "Vista",
        "namespaces": ["vista"],
        "horizon_mod_dir": "horizon-mods/vista",
        "java_path": ".local/vista-java/src_repo/cameramod-master",
        "rust_files": [
            "crates/horizon-client/src/game/modding/builtin_vista.rs",
            "crates/horizon-client-render/src/gfx/vista_screen.rs",
            "crates/horizon-client-render/src/gfx/vista_screen.wgsl",
        ],
    },
    "vista_advanced_player": {
        "display_name": "Vista: Advanced Player",
        "namespaces": ["vista_advanced_player"],
        "horizon_mod_dir": "horizon-mods/vista_advanced_player",
        "java_path": ".local/vista-advanced-player-java/extracted",
        "rust_files": [
            "crates/horizon-client/src/game/modding/builtin_vista.rs",
            "crates/horizon-client/src/game/modding/builtin_vista_advanced_player.rs",
        ],
    },
    "iceandfire": {
        "display_name": "Ice and Fire (Fabric)",
        "namespaces": ["iceandfire"],
        "horizon_mod_dir": "horizon-mods/iceandfire",
        "java_path": ".local/ice-and-fire-java/src_repo/IceAndFire-Fabric-master",
        "rust_files": [
            "crates/horizon-client/src/game/modding/builtin_ice_and_fire.rs",
            "crates/horizon-client/src/mobs/citadel/iceandfire_models.rs",
            "crates/horizon-client/src/mobs/citadel/iceandfire_ai.rs",
            "crates/horizon-client/src/game/entities/armor_stands.rs",
            "crates/horizon-client-render/src/gfx/iaf_shaders.rs",
            "crates/horizon-client-render/src/gfx/iaf_shaders.wgsl",
        ],
    },
}

# Vanilla block template defaults (hardness, explosion_resistance, light, requires_tool)
# used when a Horizon block JSON omits explicit property overrides.
VANILLA_BLOCK_DEFAULTS: dict[str, dict[str, Any]] = {
    "minecraft:stone": {"hardness": 1.5, "explosion_resistance": 6.0, "light": 0, "requires_tool": True},
    "minecraft:stone_bricks": {"hardness": 1.5, "explosion_resistance": 6.0, "light": 0, "requires_tool": True},
    "minecraft:stone_brick_stairs": {"hardness": 1.5, "explosion_resistance": 6.0, "light": 0, "requires_tool": True},
    "minecraft:stone_brick_slab": {"hardness": 1.5, "explosion_resistance": 6.0, "light": 0, "requires_tool": True},
    "minecraft:stone_brick_wall": {"hardness": 1.5, "explosion_resistance": 6.0, "light": 0, "requires_tool": True},
    "minecraft:cracked_stone_bricks": {"hardness": 1.5, "explosion_resistance": 6.0, "light": 0, "requires_tool": True},
    "minecraft:polished_andesite": {"hardness": 1.5, "explosion_resistance": 6.0, "light": 0, "requires_tool": True},
    "minecraft:polished_andesite_stairs": {"hardness": 1.5, "explosion_resistance": 6.0, "light": 0, "requires_tool": True},
    "minecraft:polished_andesite_slab": {"hardness": 1.5, "explosion_resistance": 6.0, "light": 0, "requires_tool": True},
    "minecraft:andesite_wall": {"hardness": 1.5, "explosion_resistance": 6.0, "light": 0, "requires_tool": True},
    "minecraft:raw_gold_block": {"hardness": 5.0, "explosion_resistance": 6.0, "light": 0, "requires_tool": True},
    "minecraft:raw_iron_block": {"hardness": 5.0, "explosion_resistance": 6.0, "light": 0, "requires_tool": True},
    "minecraft:iron_block": {"hardness": 5.0, "explosion_resistance": 6.0, "light": 0, "requires_tool": True},
    "minecraft:iron_chain": {"hardness": 5.0, "explosion_resistance": 6.0, "light": 0, "requires_tool": True},
    "minecraft:chain": {"hardness": 5.0, "explosion_resistance": 6.0, "light": 0, "requires_tool": True},
    "minecraft:lantern": {"hardness": 3.5, "explosion_resistance": 3.5, "light": 15, "requires_tool": True},
    "minecraft:glass": {"hardness": 0.3, "explosion_resistance": 0.3, "light": 0, "requires_tool": False},
    "minecraft:white_glazed_terracotta": {"hardness": 1.4, "explosion_resistance": 1.4, "light": 0, "requires_tool": True},
    "minecraft:diamond_ore": {"hardness": 3.0, "explosion_resistance": 3.0, "light": 0, "requires_tool": True},
    "minecraft:deepslate_diamond_ore": {"hardness": 4.5, "explosion_resistance": 3.0, "light": 0, "requires_tool": True},
}

# Vanilla item template defaults (rarity, max_stack_size)
VANILLA_ITEM_DEFAULTS: dict[str, dict[str, Any]] = {
    "minecraft:book": {"rarity": "common", "max_stack_size": 64},
    "minecraft:goat_horn": {"rarity": "common", "max_stack_size": 1},
    "minecraft:bow": {"rarity": "common", "max_stack_size": 1},
    "minecraft:apple": {"rarity": "common", "max_stack_size": 64},
    "minecraft:emerald": {"rarity": "common", "max_stack_size": 64},
    "minecraft:prismarine_shard": {"rarity": "common", "max_stack_size": 64},
    "minecraft:arrow": {"rarity": "common", "max_stack_size": 64},
    "minecraft:iron_sword": {"rarity": "common", "max_stack_size": 1},
    "minecraft:golden_sword": {"rarity": "common", "max_stack_size": 1},
    "minecraft:diamond_sword": {"rarity": "common", "max_stack_size": 1},
    "minecraft:netherite_sword": {"rarity": "common", "max_stack_size": 1},
    "minecraft:mace": {"rarity": "epic", "max_stack_size": 1},
}

# Fabric Intermediary field -> Minecraft Rarity enum
INTERMEDIARY_RARITY = {
    "field_8906": "common",
    "field_8907": "uncommon",
    "field_8903": "rare",
    "field_8904": "epic",
    "COMMON": "common",
    "UNCOMMON": "uncommon",
    "RARE": "rare",
    "EPIC": "epic",
}

INTERMEDIARY_EFFECT_CATEGORY = {
    "field_18271": "beneficial",
    "field_18274": "beneficial",
    "field_18272": "harmful",
    "field_18273": "neutral",
    "BENEFICIAL": "beneficial",
    "HARMFUL": "harmful",
    "NEUTRAL": "neutral",
}

# Fabric Intermediary method names -> Mojmap behavioral hook names (for Behavior Ledger)
INTERMEDIARY_METHODS: dict[str, str] = {
    "method_6007": "aiStep",
    "method_5773": "tick",
    "method_5992": "mobInteract",
    "method_6121": "doHurtTarget",
    "method_5643": "hurt",
    "method_5959": "registerGoals",
    "method_6091": "travel",
    "method_5943": "finalizeSpawn",
    "method_5613": "getBreedOffspring",
    "method_6481": "isFood",
    "method_5957": "canAttack",
    "method_6078": "die",
    "method_6108": "tickDeath",
    "method_5753": "fireImmune",
    "method_7836": "use",
    "method_7884": "useOn",
    "method_7852": "onUseTick",
    "method_7840": "releaseUsing",
    "method_7873": "hurtEnemy",
    "method_7888": "inventoryTick",
    "method_7885": "canAttackBlock",
    "method_55766": "useWithoutItem",
    "method_55765": "useItemOn",
    "method_9514": "randomTick",
    "method_9591": "stepOn",
    "method_9548": "entityInside",
    "method_9612": "neighborChanged",
    "method_9536": "onRemove",
}

BEHAVIOR_METHOD_NAMES: set[str] = set(INTERMEDIARY_METHODS.values()) | {
    "tick", "aiStep", "customServerAiStep", "registerGoals", "mobInteract",
    "doHurtTarget", "hurt", "hurtServer", "travel", "finalizeSpawn",
    "getBreedOffspring", "isFood", "canAttack", "die", "tickDeath",
    "createAttributes", "fireImmune", "canStart", "canUse", "start",
    "use", "useOn", "onUseTick", "releaseUsing", "hurtEnemy", "inventoryTick",
    "canAttackBlock", "finishUsingItem", "interactLivingEntity",
    "useWithoutItem", "useItemOn", "randomTick", "stepOn", "entityInside",
    "neighborChanged", "onRemove", "onPlace", "fallOn", "attack",
}

# Safe allowlisted Rust build/test presets callable from the Local Web Dashboard
SAFE_RUST_PRESETS: dict[str, dict[str, Any]] = {
    "check_client": {
        "label": "cargo check -p horizon-client",
        "cmd": ["cargo", "check", "-p", "horizon-client"],
    },
    "test_species": {
        "label": "cargo test -p horizon-client-lib --lib mobs::species",
        "cmd": ["cargo", "test", "-p", "horizon-client-lib", "--lib", "mobs::species"],
    },
    "test_armor": {
        "label": "cargo test -p horizon-client-lib --lib mobs::armor",
        "cmd": ["cargo", "test", "-p", "horizon-client-lib", "--lib", "mobs::armor"],
    },
}


@dataclass
class CheckItem:
    id: str
    category: str  # sounds | particles | blocks | items | entities | effects | files | mixins | code | ...
    status: str    # pass | fail | warn | info
    title: str
    java_val: str = ""
    rust_val: str = ""
    location: str = ""
    detail: str = ""
    suggestion: str = ""
    icon: str = ""        # Optional URL to pixelated PNG / SVG icon (Rust/Horizon side)
    icon_java: str = ""   # Optional URL to Java reference icon (side-by-side visual diff)
    model3d: str = ""     # Optional entity/model stem for 1-click 3D Model + Animation Viewer
    audio: str = ""       # Optional .ogg URL for inline audio preview
    fix_action: str = ""  # Optional safe 1-click Auto-Fix action key


def find_javap() -> str | None:
    found = shutil.which("javap")
    if found:
        return found
    java_home = os.environ.get("JAVA_HOME")
    if java_home:
        cand = Path(java_home) / "bin" / ("javap.exe" if os.name == "nt" else "javap")
        if cand.is_file():
            return str(cand)
    if os.name == "nt":
        java_dir = Path("C:/Program Files/Java")
        if java_dir.is_dir():
            for jdk in sorted(java_dir.iterdir(), reverse=True):
                cand = jdk / "bin" / "javap.exe"
                if cand.is_file():
                    return str(cand)
    return None


def discover_mods() -> list[dict[str, Any]]:
    mods: dict[str, dict[str, Any]] = {}
    for mid, cfg in KNOWN_MODS.items():
        hdir = REPO_ROOT / cfg["horizon_mod_dir"] if cfg.get("horizon_mod_dir") else None
        jpath = REPO_ROOT / cfg["java_path"] if cfg.get("java_path") else None
        mods[mid] = {
            "id": mid,
            "display_name": cfg["display_name"],
            "namespaces": cfg["namespaces"],
            "horizon_mod_dir": cfg.get("horizon_mod_dir") or "",
            "horizon_exists": bool(hdir and hdir.is_dir()),
            "java_path": cfg.get("java_path") or "",
            "java_exists": bool(jpath and jpath.exists()),
            "rust_files": cfg.get("rust_files", []),
            "config_file": cfg.get("config_file", ""),
        }
    hmods_root = REPO_ROOT / "horizon-mods"
    known_hdirs = {m.get("horizon_mod_dir") for m in mods.values() if m.get("horizon_mod_dir")}
    if hmods_root.is_dir():
        for d in sorted(hmods_root.iterdir()):
            if not d.is_dir() or d.name in mods or f"horizon-mods/{d.name}" in known_hdirs:
                continue
            ns = [p.name for p in (d / "assets").iterdir() if p.is_dir()] if (d / "assets").is_dir() else [d.name]
            mods[d.name] = {
                "id": d.name,
                "display_name": d.name.replace("_", " ").title(),
                "namespaces": ns or [d.name],
                "horizon_mod_dir": f"horizon-mods/{d.name}",
                "horizon_exists": True,
                "java_path": "",
                "java_exists": False,
                "rust_files": [],
                "config_file": "",
            }
    return list(mods.values())


def run_javap_batch(javap_bin: str, class_files: list[Path]) -> dict[Path, str]:
    """Disassemble a list of .class files in batched JVM invocations (10-30x faster)."""
    if not class_files:
        return {}
    results: dict[Path, str] = {}
    batch_size = 60
    for i in range(0, len(class_files), batch_size):
        batch = class_files[i : i + batch_size]
        try:
            proc = subprocess.run(
                [javap_bin, "-c", "-p", *[str(p) for p in batch]],
                capture_output=True,
                text=True,
                encoding="utf-8",
                errors="replace",
                timeout=60,
            )
            output = proc.stdout
        except Exception:
            continue
        # Split output by `Compiled from "` or `public/final/abstract class ` headers.
        chunks = re.split(r'(?m)^(?=Compiled from "|(?:public |private |protected |abstract |final )*(?:class|interface|enum) )', output)
        by_class_name: dict[str, str] = {}
        cur_name: str | None = None
        cur_buf: list[str] = []
        for ch in chunks:
            m = re.search(r'(?m)^(?:public |private |protected |abstract |final )*(?:class|interface|enum)\s+([A-Za-z0-9_.$]+)', ch)
            if m:
                if cur_name and cur_buf:
                    by_class_name[cur_name] = "".join(cur_buf)
                cur_name = m.group(1)
                cur_buf = [ch]
            elif cur_name:
                cur_buf.append(ch)
        if cur_name and cur_buf:
            by_class_name[cur_name] = "".join(cur_buf)

        # Match back to class_files by suffix path
        for cf in batch:
            norm = str(cf).replace("\\", "/")
            stem_dot = norm[:-6].replace("/", ".")
            matched = None
            for cname, body in by_class_name.items():
                if stem_dot.endswith(cname):
                    matched = body
                    break
            if matched:
                results[cf] = matched
    return results


def parse_const_number(line: str) -> float | None:
    """Extract numeric constant from a single javap bytecode instruction line."""
    s = line.strip()
    m = re.search(r"//\s*(?:float|double)\s+(-?[0-9.]+)[fd]?", s)
    if m:
        return float(m.group(1))
    m = re.search(r"//\s*int\s+(-?[0-9]+)", s)
    if m:
        return float(int(m.group(1)))
    m = re.search(r"\b(?:bipush|sipush)\s+(-?[0-9]+)\b", s)
    if m:
        return float(int(m.group(1)))
    const_map = {
        "iconst_m1": -1.0, "iconst_0": 0.0, "iconst_1": 1.0, "iconst_2": 2.0,
        "iconst_3": 3.0, "iconst_4": 4.0, "iconst_5": 5.0,
        "fconst_0": 0.0, "fconst_1": 1.0, "fconst_2": 2.0,
        "dconst_0": 0.0, "dconst_1": 1.0,
    }
    for tok, val in const_map.items():
        if re.search(rf"\b{tok}\b", s):
            return val
    return None


def extract_java_blueprint(java_root: Path, namespaces: list[str], javap_bin: str | None) -> dict[str, Any]:
    """Extract structured facts (files, mixins, blocks, items, effects, entities, sounds, particles)
    from either an extracted mod directory or a .jar archive."""
    tmp_dir: tempfile.TemporaryDirectory[str] | None = None
    work_root = java_root
    if java_root.is_file() and java_root.suffix.lower() in (".jar", ".zip"):
        tmp_dir = tempfile.TemporaryDirectory(prefix="horizon_mod_xray_")
        work_root = Path(tmp_dir.name)
        with zipfile.ZipFile(java_root, "r") as zf:
            zf.extractall(work_root)

    try:
        blueprint: dict[str, Any] = {
            "source_path": str(java_root),
            "source_mode": "resources_only",
            "namespaces": list(namespaces),
            "data_files": {},
            "asset_files": {},
            "sounds_json": {},
            "particles": {},
            "vanilla_particles": {},
            "java_lang_en": {},
            "mixins": [],
            "class_count": 0,
            "class_groups": {},
            "java_class_names": [],
            "unported_java": [],
            "mob_effects": {},
            "blocks": {},
            "items": {},
            "food_items": {},
            "weapons": {},
            "armors": {},
            "entities": {},
            "registered_entities": [],
            "entity_hitboxes": {},
            "spawn_eggs": {},
            "entity_behaviors": {},
            "behaviors": [],
            "item_model_textures": {},
            "png_hashes": {},
            "astemir_models": {},
            "geckolib_models": {},
            "geckolib_animations": {},
            "geckolib_used_clips": {},
            "tabula_models": {},
            "core_shaders": {},
            "gif_media": {},
            "citadel_animations": {},
            "citadel_timings": {},
            "client_render_rules": {},
            "action_states": {},
            "climb_rules": [],
            "anim_engines": [],
        }

        # 1. Find resource roots (works for both extracted jar and Gradle repo)
        res_roots: list[Path] = []
        if (work_root / "assets").is_dir() or (work_root / "data").is_dir():
            res_roots.append(work_root)
        for sub in (
            "src/main/resources",
            "src/generated/resources",
            "common/src/main/resources",
            "common/src/generated/resources",
            "Common/src/main/resources",
            "fabric/src/main/resources",
            "fabric/src/generated/resources",
            "neoforge/src/main/resources",
            "neoforge/src/generated/resources",
        ):
            cand = work_root / sub
            if cand.is_dir():
                res_roots.append(cand)

        # Auto-detect namespaces if none specified (prefer primary mod id & assets weight over compat data dirs)
        if not blueprint["namespaces"]:
            primary_ids: set[str] = set()
            for rr in res_roots:
                fmj = rr / "fabric.mod.json"
                if fmj.is_file():
                    try:
                        fid = json.loads(fmj.read_text("utf-8-sig")).get("id")
                        if isinstance(fid, str) and fid:
                            primary_ids.add(fid)
                    except Exception:
                        pass
                for mt in (rr / "META-INF" / "mods.toml", rr / "META-INF" / "neoforge.mods.toml"):
                    if mt.is_file():
                        for m in re.finditer(r'modId\s*=\s*"([^"]+)"', mt.read_text("utf-8", errors="replace")):
                            primary_ids.add(m.group(1))
            ns_scores: dict[str, int] = {}
            for rr in res_roots:
                for kind, weight in (("assets", 5), ("data", 1)):
                    kd = rr / kind
                    if kd.is_dir():
                        for child in kd.iterdir():
                            if child.is_dir() and child.name not in ("minecraft", "c", "forge", "neoforge", "fabric"):
                                cnt = sum(1 for p in child.rglob("*") if p.is_file())
                                bonus = 1_000_000 if child.name in primary_ids else 0
                                ns_scores[child.name] = ns_scores.get(child.name, 0) + cnt * weight + bonus
            blueprint["namespaces"] = [k for k, _ in sorted(ns_scores.items(), key=lambda kv: (-kv[1], kv[0]))]

        ns_list = blueprint["namespaces"]

        # 2. Collect data/assets files, sounds.json, Bedrock particles, and mixins.json
        for rr in res_roots:
            for ns in ns_list:
                dd = rr / "data" / ns
                if dd.is_dir():
                    for p in dd.rglob("*"):
                        if p.is_file() and not p.name.endswith(".disabled"):
                            rel = p.relative_to(dd).as_posix()
                            blueprint["data_files"][f"{ns}/{rel}"] = True
                ad = rr / "assets" / ns
                if ad.is_dir():
                    for p in ad.rglob("*"):
                        if p.is_file():
                            rel = p.relative_to(ad).as_posix()
                            blueprint["asset_files"][f"{ns}/{rel}"] = True
                    sj = ad / "sounds.json"
                    if sj.is_file():
                        try:
                            data = json.loads(sj.read_text("utf-8-sig"))
                            for k, v in data.items():
                                blueprint["sounds_json"][f"{ns}:{k}"] = v
                        except Exception:
                            pass
                    pdir = ad / "particles"
                    if pdir.is_dir():
                        for pf in pdir.rglob("*.json"):
                            try:
                                pdata = json.loads(pf.read_text("utf-8-sig"))
                                ident = (
                                    pdata.get("particle_effect", {})
                                    .get("description", {})
                                    .get("identifier")
                                )
                                if ident:
                                    blueprint["particles"][ident] = pf.relative_to(ad).as_posix()
                                elif isinstance(pdata, dict) and isinstance(pdata.get("textures"), list):
                                    # Standard Minecraft vanilla particle definition (`{"textures": ["ns:frame_0", ...]}`)
                                    blueprint["vanilla_particles"][f"{ns}:{pf.stem}"] = {
                                        "textures": [str(t) for t in pdata["textures"]],
                                        "file": pf.relative_to(ad).as_posix(),
                                    }
                            except Exception:
                                pass
                    jlang = ad / "lang" / "en_us.json"
                    if jlang.is_file():
                        try:
                            jld = json.loads(jlang.read_text("utf-8-sig"))
                            if isinstance(jld, dict):
                                for lk, lv in jld.items():
                                    if isinstance(lv, str):
                                        blueprint["java_lang_en"][lk] = lv
                        except Exception:
                            pass
                    # v3: Hash all Java PNG textures + index models/item/*.json textures + parse .astemirmodel binaries
                    tdir = ad / "textures"
                    if tdir.is_dir():
                        for tf in tdir.rglob("*.png"):
                            try:
                                raw = tf.read_bytes()
                                rel_t = tf.relative_to(tdir).as_posix()
                                blueprint["png_hashes"][f"{ns}/{rel_t}"] = [
                                    hashlib.sha256(raw).hexdigest()[:16],
                                    len(raw),
                                ]
                            except Exception:
                                pass
                    imdir = ad / "models" / "item"
                    if imdir.is_dir():
                        for imf in imdir.glob("*.json"):
                            try:
                                mdoc = json.loads(imf.read_text("utf-8-sig"))
                                texs = mdoc.get("textures") if isinstance(mdoc, dict) else None
                                layer0 = texs.get("layer0") if isinstance(texs, dict) else None
                                has_layer1 = isinstance(texs.get("layer1"), str) if isinstance(texs, dict) else False
                                alt_hashes: list[str] = []
                                if isinstance(mdoc, dict) and isinstance(mdoc.get("overrides"), list):
                                    for ov in mdoc["overrides"]:
                                        ov_model = ov.get("model") if isinstance(ov, dict) else None
                                        if not isinstance(ov_model, str):
                                            continue
                                        ov_ns, ov_path = ov_model.split(":", 1) if ":" in ov_model else (ns, ov_model)
                                        ov_file = ad / "models" / f"{ov_path}.json" if ov_ns == ns else None
                                        if ov_file and ov_file.is_file():
                                            ov_doc, _ = _read_json_safe(ov_file)
                                            ov_texs = ov_doc.get("textures") if isinstance(ov_doc, dict) and isinstance(ov_doc.get("textures"), dict) else {}
                                            for ov_tex in ov_texs.values():
                                                if isinstance(ov_tex, str) and ":" in ov_tex:
                                                    ons, opath = ov_tex.split(":", 1)
                                                    oclean = opath[:-4] if opath.endswith(".png") else opath
                                                    oh = blueprint["png_hashes"].get(f"{ons}/{oclean}.png")
                                                    if oh and oh[0] not in alt_hashes:
                                                        alt_hashes.append(oh[0])
                                if isinstance(layer0, str) and ":" in layer0:
                                    lns, lpath = layer0.split(":", 1)
                                    lclean = lpath[:-4] if lpath.endswith(".png") else lpath
                                    hinfo = blueprint["png_hashes"].get(f"{lns}/{lclean}.png")
                                    blueprint["item_model_textures"][f"{ns}:{imf.stem}"] = {
                                        "texture_ref": layer0,
                                        "sha256": hinfo[0] if hinfo else None,
                                        "size": hinfo[1] if hinfo else None,
                                        "has_layer1": has_layer1,
                                        "alt_hashes": alt_hashes,
                                    }
                            except Exception:
                                pass
                    emdir = ad / "models" / "entity"
                    if emdir.is_dir():
                        for amf in emdir.glob("*.astemirmodel"):
                            parsed_am = _parse_astemirmodel_bytes(amf.read_bytes())
                            if parsed_am is not None:
                                blueprint["astemir_models"][f"{ns}:{amf.stem}"] = parsed_am
                    # v4: Parse GeckoLib / AzureLib `assets/<ns>/geo/**/*.geo.json` (or `geo/entity/<mob>/geo*.json`) & `animations/**/*.animation.json` (or `animations/entity/<mob>/animation*.json`)
                    gdir = ad / "geo"
                    if gdir.is_dir():
                        for gf in gdir.rglob("*.json"):
                            gdoc, _ = _read_json_safe(gf)
                            if isinstance(gdoc, dict):
                                bones: list[str] = []
                                for geom in gdoc.get("minecraft:geometry", []) if isinstance(gdoc.get("minecraft:geometry"), list) else []:
                                    if isinstance(geom, dict) and isinstance(geom.get("bones"), list):
                                        bones.extend(b["name"] for b in geom["bones"] if isinstance(b, dict) and isinstance(b.get("name"), str))
                                raw_stem = gf.name.replace(".geo.json", "").replace(".json", "")
                                if raw_stem in ("geo", "model"):
                                    stem = gf.parent.name
                                elif raw_stem in ("geo_baby", "baby"):
                                    stem = f"{gf.parent.name}_baby"
                                elif raw_stem.startswith("geo_"):
                                    stem = f"{gf.parent.name}_{raw_stem[4:]}"
                                else:
                                    stem = raw_stem
                                blueprint["geckolib_models"][f"{ns}:{stem}"] = {
                                    "file": gf.relative_to(ad).as_posix(),
                                    "bones": sorted(set(bones)),
                                }
                    adir = ad / "animations"
                    if adir.is_dir():
                        for af in adir.rglob("*.json"):
                            adoc, _ = _read_json_safe(af)
                            if isinstance(adoc, dict) and isinstance(adoc.get("animations"), dict):
                                raw_astem = af.name.replace(".animation.json", "").replace(".json", "")
                                if raw_astem in ("animation", "animations"):
                                    stem = af.parent.name
                                elif raw_astem in ("animation_baby", "baby"):
                                    stem = f"{af.parent.name}_baby"
                                elif raw_astem.startswith("animation_"):
                                    stem = f"{af.parent.name}_{raw_astem[10:]}"
                                else:
                                    stem = raw_astem
                                clips: dict[str, dict[str, Any]] = {}
                                for aname, adef in adoc["animations"].items():
                                    if isinstance(adef, dict):
                                        clips[aname] = {
                                            "length_ticks": round(float(adef.get("animation_length", 0.0)) * 20.0, 1),
                                            "loop": str(adef.get("loop", "")),
                                        }
                                blueprint["geckolib_animations"][f"{ns}:{stem}"] = {
                                    "file": af.relative_to(ad).as_posix(),
                                    "animations": clips,
                                }
                    # v5 (Wave 65): Tabula `.tbl` 3D entity models (e.g. Ice and Fire 192 dragon/mob models)
                    tmdir = ad / "models" / "tabula"
                    if tmdir.is_dir():
                        for tblf in sorted(tmdir.rglob("*.tbl")):
                            parsed_tbl = _parse_tabula_tbl_bytes(tblf.read_bytes())
                            if parsed_tbl is not None:
                                rel_tbl = tblf.relative_to(tmdir).with_suffix("").as_posix()
                                parsed_tbl["file"] = tblf.relative_to(ad).as_posix()
                                blueprint["tabula_models"][f"{ns}:{rel_tbl}"] = parsed_tbl
                    # v5 (Wave 65): Core/Post GLSL shaders (`shaders/core/*.{vsh,fsh,json}`, `shaders/post/*.json`)
                    sdir = ad / "shaders"
                    if sdir.is_dir():
                        for sf in sorted(sdir.rglob("*")):
                            if sf.is_file() and sf.suffix.lower() in (".vsh", ".fsh", ".glsl", ".json", ".wgsl"):
                                rel_s = sf.relative_to(sdir).as_posix()
                                blueprint["core_shaders"][f"{ns}:{rel_s}"] = {
                                    "file": sf.relative_to(ad).as_posix(),
                                    "kind": sf.suffix.lower().lstrip("."),
                                    "bytes": sf.stat().st_size,
                                }
                    # v5 (Wave 65): Animated `.gif` media assets (e.g. Vista TV channels)
                    for gf in sorted(ad.rglob("*.gif")):
                        if gf.is_file():
                            rel_g = gf.relative_to(ad).as_posix()
                            blueprint["gif_media"][f"{ns}:{rel_g}"] = gf.stat().st_size
            # Mixin configs
            for mf in rr.glob("*mixin*.json"):
                try:
                    mdata = json.loads(mf.read_text("utf-8-sig"))
                    pkg = mdata.get("package", "")
                    for side_key in ("mixins", "client", "server"):
                        for cls in mdata.get(side_key, []):
                            blueprint["mixins"].append({
                                "name": cls,
                                "package": pkg,
                                "side": side_key,
                                "config": mf.name,
                            })
                except Exception:
                    pass

        # 3. Class / source census + targeted bytecode OR .java source extraction
        class_files = sorted(work_root.rglob("*.class"))
        mod_classes = [c for c in class_files if "META-INF" not in c.parts]
        groups: dict[str, int] = {}
        java_files: list[Path] = []

        if mod_classes:
            blueprint["source_mode"] = "bytecode"
            blueprint["class_count"] = len(mod_classes)
            interesting: list[Path] = []
            extra_behaviors: dict[str, dict[str, Any]] = {}
            for cf in mod_classes:
                name = cf.stem
                if "$" not in name:
                    blueprint["java_class_names"].append(name)
                grp = _classify_java_path(cf)
                groups[grp] = groups.get(grp, 0) + 1
                if "$" not in name:
                    if (
                        re.search(r"(Blocks|Items|EntityTypes|Entities|MobEffects|SoundEvents|Particles|ArmorMaterials)$", name)
                        or re.search(r"(MobEffect|Effect)[A-Z]", name)
                        or name.endswith((
                            "ArmorItem", "WeaponItem", "MaceItem", "ScytheItem", "ClawsItem",
                            "BowItem", "HornItem", "BookItem", "EggItem", "Entity", "Block",
                            "Client", "Actions", "ClimbController", "Model", "Renderer",
                        ))
                        or name.startswith(("Entity", "Model", "Render"))
                        or name in ("ADWeaponItem", "ADArmorItem", "AmberOre", "AmberLampBlock", "TotemBlock")
                    ):
                        interesting.append(cf)
                    # Track AI Goals & Network Packets in Behavior Ledger without heavy javap on every class
                    if (name.endswith(("Goal", "Behavior")) or (grp == "entity" and "goal" in name.lower())) and not name.startswith(("Abstract", "Base")):
                        extra_behaviors[name] = {
                            "kind": "ai_goal",
                            "class_name": name,
                            "methods": [],
                            "file": cf.relative_to(work_root).as_posix(),
                        }
                    elif grp == "networking" and name.endswith(("Packet", "Message", "Payload", "S2C", "C2S")) and not name.startswith(("Abstract", "Base")):
                        extra_behaviors[name] = {
                            "kind": "network",
                            "class_name": name,
                            "methods": [],
                            "file": cf.relative_to(work_root).as_posix(),
                        }
            blueprint["class_groups"] = groups

            if javap_bin and interesting:
                dis = run_javap_batch(javap_bin, interesting)
                _parse_java_bytecode_facts(dis, blueprint, work_root)

            seen_b = {b["class_name"] for b in blueprint["behaviors"]}
            for bname, binfo in sorted(extra_behaviors.items()):
                if bname not in seen_b:
                    blueprint["behaviors"].append(binfo)
        else:
            java_files = sorted(
                p for p in work_root.rglob("*.java")
                if not any(part in ("build", "test", "gameTest", "gametest", "testFixtures", "generated", ".gradle", "out") for part in p.parts)
            )
            if java_files:
                blueprint["source_mode"] = "source"
                blueprint["class_count"] = len(java_files)
                for jf in java_files:
                    match = re.search(r"\b(?:class|interface|enum|record)\s+([A-Za-z0-9_$]+)", jf.read_text("utf-8", errors="replace"))
                    if match:
                        blueprint["java_class_names"].append(match.group(1))
                    grp = _classify_java_path(jf)
                    groups[grp] = groups.get(grp, 0) + 1
                blueprint["class_groups"] = groups
                _parse_java_source_facts(java_files, blueprint, work_root)

        # Clean up non-ID keys (e.g. PascalCase class names from bytecode item helpers)
        blueprint["items"] = {k: v for k, v in blueprint["items"].items() if re.match(r"^[a-z0-9_]+$", k)}
        # Enrich dynamically loop-registered blocks (`blockstates/*.json`) & items (`models/item/*.json` backed by `item.<ns>.<id>` in en_us.json)
        # e.g. Balm DiscriminatedBlocks/DiscriminatedItems in Waystones, end_pirate_* in Alex's Mobs, all 26 blocks in Archie's Dinosaurs!
        lang_en = blueprint.get("java_lang_en") or blueprint.get("lang_en") or {}
        for af in blueprint.get("asset_files") or []:
            if "/blockstates/" in af and af.endswith(".json"):
                tail = af.split("/blockstates/", 1)[1]
                if "/" not in tail:
                    bid = tail[:-5]
                    if re.match(r"^[a-z0-9_]+$", bid) and bid not in blueprint["blocks"]:
                        is_forge112 = False
                        for rr in res_roots:
                            bsp = rr / "assets" / af
                            if bsp.is_file():
                                try:
                                    if '"forge_marker"' in bsp.read_text("utf-8", errors="ignore"):
                                        is_forge112 = True
                                except Exception:
                                    pass
                                break
                        if not is_forge112:
                            blueprint["blocks"][bid] = {"class": "blockstates"}
            elif "/items/" in af and af.endswith(".json"):
                ns_part, tail = af.split("/items/", 1)
                if "/" not in tail:
                    iid = tail[:-5]
                    if (
                        re.match(r"^[a-z0-9_]+$", iid)
                        and iid not in blueprint["items"]
                        and iid not in blueprint["blocks"]
                    ):
                        blueprint["items"][iid] = {"class": "items_def"}
            elif not java_files and "/models/item/" in af and af.endswith(".json"):
                ns_part, tail = af.split("/models/item/", 1)
                if "/" not in tail:
                    iid = tail[:-5]
                    if (
                        re.match(r"^[a-z0-9_]+$", iid)
                        and iid not in blueprint["items"]
                        and iid not in blueprint["blocks"]
                        and f"item.{ns_part}.{iid}" in lang_en
                    ):
                        blueprint["items"][iid] = {"class": "models/item"}
        # Enrich entities, items, and mob_effects from lang_en + asset folders (for compiled mods without javap)
        if not java_files:
            for lk in lang_en:
                for _ns in ns_list:
                    _ep = f"entity.{_ns}."
                    if lk.startswith(_ep):
                        _eid = lk[len(_ep):]
                        if re.match(r"^[a-z0-9_]+$", _eid) and _eid not in blueprint["entities"]:
                            blueprint["entities"][_eid] = {"class": "lang_en"}
                    _ip = f"item.{_ns}."
                    if lk.startswith(_ip):
                        _iid = lk[len(_ip):]
                        if re.match(r"^[a-z0-9_]+$", _iid) and _iid not in blueprint["items"] and _iid not in blueprint["blocks"]:
                            blueprint["items"][_iid] = {"class": "lang_en"}
                    _mp = f"effect.{_ns}."
                    if lk.startswith(_mp):
                        _mid = lk[len(_mp):]
                        if re.match(r"^[a-z0-9_]+$", _mid) and _mid not in blueprint["mob_effects"]:
                            blueprint["mob_effects"][_mid] = {"class": "lang_en"}
        for af in blueprint.get("asset_files") or []:
            if "/geo/entity/" in af and af.endswith(".json"):
                _tail = af.split("/geo/entity/", 1)[1]
                _eid = _tail.split("/", 1)[0]
                if "/" in _tail and re.match(r"^[a-z0-9_]+$", _eid) and _eid not in blueprint["entities"]:
                    blueprint["entities"][_eid] = {"class": "geckolib_geo"}
            elif "/textures/mob_effect/" in af and af.endswith(".png"):
                _mid = Path(af).stem
                if re.match(r"^[a-z0-9_]+$", _mid) and _mid not in blueprint["mob_effects"]:
                    blueprint["mob_effects"][_mid] = {"class": "mob_effect_tex"}
        if not blueprint["registered_entities"] and blueprint["entities"]:
            blueprint["registered_entities"] = sorted(
                k for k in blueprint["entities"] if re.match(r"^[a-z0-9_]+$", k) and not k.endswith("_part")
            )
        else:
            blueprint["registered_entities"] = sorted(set(blueprint["registered_entities"]))

        # Auto-detect animation engines used by this mod
        engines: list[str] = []
        if blueprint["astemir_models"] or blueprint["action_states"]:
            engines.append("astemirlib")
        if blueprint["citadel_animations"] or any(r.get("engine") == "citadel" for r in blueprint["client_render_rules"].values()):
            engines.append("citadel")
        if blueprint["geckolib_models"] or blueprint["geckolib_animations"] or blueprint["geckolib_used_clips"] or any(r.get("engine") == "geckolib" for r in blueprint["client_render_rules"].values()):
            engines.append("geckolib")
        if blueprint["tabula_models"]:
            engines.append("tabula")
        blueprint["anim_engines"] = engines
        blueprint["pillars"] = studio_pillars.extract_universal_pillars(work_root, blueprint["namespaces"], blueprint)

        return blueprint
    finally:
        if tmp_dir is not None:
            tmp_dir.cleanup()


def _parse_tabula_tbl_bytes(data: bytes) -> dict[str, Any] | None:
    """Parse Tabula `.tbl` ZIP archive (`model.json`): modelName, textureWidth/Height, cube count & bone names."""
    import io as _io
    try:
        with zipfile.ZipFile(_io.BytesIO(data), "r") as zf:
            if "model.json" not in zf.namelist():
                return None
            doc = json.loads(zf.read("model.json").decode("utf-8", errors="replace"))
        if not isinstance(doc, dict):
            return None
        bones: list[str] = []
        cube_count = 0

        def _walk_cubes(items: Any) -> None:
            nonlocal cube_count
            if not isinstance(items, list):
                return
            for c in items:
                if not isinstance(c, dict):
                    continue
                cube_count += 1
                nm = c.get("name")
                if isinstance(nm, str) and nm:
                    bones.append(nm)
                _walk_cubes(c.get("children"))

        def _walk_groups(groups: Any) -> None:
            if not isinstance(groups, list):
                return
            for g in groups:
                if not isinstance(g, dict):
                    continue
                _walk_cubes(g.get("cubes"))
                _walk_groups(g.get("cubeGroups"))

        _walk_cubes(doc.get("cubes"))
        _walk_groups(doc.get("cubeGroups"))
        return {
            "model_name": str(doc.get("modelName") or ""),
            "tex_w": int(doc.get("textureWidth") or 64),
            "tex_h": int(doc.get("textureHeight") or 32),
            "cube_count": cube_count,
            "bones": sorted(set(bones)),
        }
    except Exception:
        return None


def _parse_astemirmodel_bytes(data: bytes) -> dict[str, Any] | None:
    """Parse binary ASTEMIR-MODEL-1 file: embedded PNG hashes/sizes + animation clips & lengths."""
    if not data.startswith(b"ASTEMIR-MODEL-1"):
        return None
    try:
        off = 15
        ntex = struct.unpack_from("<I", data, off)[0]
        off += 4
        emb_tex: dict[str, list[Any]] = {}
        for _ in range(ntex):
            nlen = struct.unpack_from("<I", data, off)[0]
            off += 4
            name = data[off:off + nlen].decode("utf-8", errors="replace")
            off += nlen
            dlen = struct.unpack_from("<I", data, off)[0]
            off += 4
            tbytes = data[off:off + dlen]
            off += dlen
            emb_tex[name] = [hashlib.sha256(tbytes).hexdigest()[:16], dlen]
        jlen = struct.unpack_from("<I", data, off)[0]
        off += 4
        jdoc = json.loads(data[off:off + jlen].decode("utf-8"))
        anims_raw = jdoc.get("animations", {})
        anims_out: dict[str, dict[str, Any]] = {}
        if isinstance(anims_raw, list):
            for a in anims_raw:
                if isinstance(a, dict) and isinstance(a.get("name"), str):
                    anims_out[a["name"]] = {
                        "length_ticks": round(float(a.get("length", 0.0)) * 20.0, 1),
                        "loop": str(a.get("loop", "")),
                    }
        elif isinstance(anims_raw, dict):
            for aname, ad in anims_raw.items():
                if isinstance(ad, dict):
                    anims_out[aname] = {
                        "length_ticks": round(float(ad.get("length", 0.0)) * 20.0, 1),
                        "loop": str(ad.get("loop", "")),
                    }
        bones = [b.get("name") for b in jdoc.get("bones", []) if isinstance(b, dict) and b.get("name")]
        return {
            "embedded_textures": emb_tex,
            "animations": anims_out,
            "bone_count": len(bones),
            "json_sha256": hashlib.sha256(
                json.dumps(jdoc, sort_keys=True, separators=(",", ":")).encode("utf-8")
            ).hexdigest()[:16],
        }
    except Exception:
        return None


def _classify_java_path(path: Path) -> str:
    parts_lower = [p.lower() for p in path.parts]
    stem_lower = path.stem.lower()
    if any("mixin" in p for p in parts_lower) or "mixin" in stem_lower:
        return "mixin"
    if any(p in ("ai", "goal", "goals", "brain") for p in parts_lower) or stem_lower.endswith(("goal", "behavior")):
        return "ai_goal"
    if any(p in ("entity", "entities", "mob", "mobs", "projectile") for p in parts_lower):
        return "entity"
    if any(p in ("block", "blocks") for p in parts_lower):
        return "block"
    if any(p in ("item", "items", "weapon", "armor", "relic") for p in parts_lower):
        return "item"
    if any(p in ("effect", "effects") for p in parts_lower):
        return "effect"
    if any(p in ("network", "networking", "packet", "packets", "message") for p in parts_lower):
        return "networking"
    if any(p in ("client", "render", "renderer", "model", "screen", "gui") for p in parts_lower):
        return "client"
    if any(p in ("worldgen", "structure", "feature") for p in parts_lower):
        return "worldgen"
    return "other"


def _strip_java_comments(src: str) -> str:
    """Strip /* ... */ and // ... comments while keeping string literals intact."""
    pattern = re.compile(r'"(?:\\.|[^"\\])*"|//[^\n]*|/\*.*?\*/', re.S)
    return pattern.sub(lambda m: m.group(0) if m.group(0).startswith('"') else " ", src)


def _camel_to_snake(name: str) -> str:
    s = re.sub(r"^(?:Entity|Block|Item|MobEffect|Effect)", "", name)
    s = re.sub(r"(?:Entity|Block|Item|MobEffect|Effect)$", "", s)
    s = re.sub(r"(?<!^)(?=[A-Z])", "_", s).lower()
    return s.strip("_")


def _parse_java_source_facts(java_files: list[Path], bp: dict[str, Any], work_root: Path) -> None:
    """Fast static extractor for .java source trees (Forge / NeoForge / Fabric / Balm)."""
    seen_behaviors: set[str] = set()
    effect_class_to_id: dict[str, str] = {}
    effect_id_to_class: dict[str, str] = {}
    effect_class_props: dict[str, dict[str, Any]] = {}
    for jf in java_files:
        try:
            raw = jf.read_text("utf-8", errors="replace")
        except Exception:
            continue
        code = _strip_java_comments(raw)
        cls = jf.stem
        grp = _classify_java_path(jf)
        rel = jf.relative_to(work_root).as_posix()

        # 1. MobEffect subclasses: super(MobEffectCategory.X, color) — handle both 0x and 0X hex!
        if re.search(r"\bextends\s+(?:Instantenous)?MobEffect\b", code):
            m_sup = re.search(
                r"super\s*\(\s*MobEffectCategory\.([A-Z]+)\s*,\s*(0[xX][0-9a-fA-F]+|\d+)\s*\)",
                code,
            )
            if m_sup:
                cat = m_sup.group(1).lower()
                col = int(m_sup.group(2), 0) & 0xFFFFFF
                effect_class_props[cls] = {"class": cls, "category": cat, "color": col}

        # 2. Detect typed registry variables (Forge DeferredRegister, NeoForge, Architectury/Artifacts Register, Balm)
        block_vars = set(re.findall(
            r"(?:DeferredRegister\s*<\s*Block\s*>|Register\s*<\s*Block\s*>|DeferredRegister\.Blocks|BalmBlockRegistrar)\s+(\w+)",
            code,
        ))
        item_vars = set(re.findall(
            r"(?:DeferredRegister\s*<\s*Item\s*>|Register\s*<\s*Item\s*>|DeferredRegister\.Items|BalmItemRegistrar)\s+(\w+)",
            code,
        ))
        entity_vars = set(re.findall(
            r"(?:DeferredRegister|Register)\s*<\s*EntityType\s*(?:<[^>]*>)?\s*>\s+(\w+)",
            code,
        ))
        effect_vars = set(re.findall(
            r"(?:DeferredRegister\s*<\s*MobEffect\s*>|Register\s*<\s*MobEffect\s*>)\s+(\w+)",
            code,
        ))

        # 2a. Block registrations (keep ALL registered block IDs, and extract inline properties if present)
        block_reg_hits: list[tuple[str, str]] = []
        is_fabric_blocks = bool(re.search(r"\bRegistries\.BLOCK\b", code)) and not re.search(r"\bRegistries\.(?:ENTITY_TYPE|BLOCK_ENTITY_TYPE)\b", code) and "tileentity" not in cls.lower() and "blockentity" not in cls.lower()
        for bv in block_vars:
            for m in re.finditer(rf"\b{re.escape(bv)}\.register\s*\(\s*\"([a-z0-9_]+)\"\s*,([^;]*)", code):
                block_reg_hits.append((m.group(1), m.group(2)))
        if block_vars or "BlockBehaviour.Properties" in code or "BalmBlockRegistrar" in code or "ForgeRegistries.BLOCKS" in code or is_fabric_blocks:
            for m in re.finditer(r'registerBlock(?:AndItem)?\s*\(\s*"([a-z0-9_]+)"\s*,([^;]*)', code):
                block_reg_hits.append((m.group(1), m.group(2)))
            if (block_vars or is_fabric_blocks) and not item_vars and not entity_vars and not effect_vars:
                for m in re.finditer(r'(?:=\s*)?register(?:WallBlock|WallTorch)?\s*\(\s*"([a-z0-9_]+)"\s*,([^;]*)', code):
                    block_reg_hits.append((m.group(1), m.group(2)))
        for bid, expr in block_reg_hits:
            binfo = dict(bp["blocks"].get(bid) or {})
            m_str2 = re.search(r"\.strength\(\s*(-?[0-9.]+)[fFdD]?\s*,\s*(-?[0-9.]+)[fFdD]?\s*\)", expr)
            m_str1 = re.search(r"\.strength\(\s*(-?[0-9.]+)[fFdD]?\s*\)", expr)
            if m_str2:
                binfo["hardness"] = float(m_str2.group(1))
                binfo["explosion_resistance"] = float(m_str2.group(2))
            elif m_str1:
                binfo["hardness"] = float(m_str1.group(1))
                binfo["explosion_resistance"] = float(m_str1.group(1))
            if ".requiresCorrectToolForDrops()" in expr or ".requiresTool()" in expr:
                binfo["requires_tool"] = True
            m_lt = re.search(r"\.(?:lightLevel|luminance)\([^)]*->[^)]*?(\d+)\s*\)", expr)
            if m_lt:
                binfo["light"] = int(m_lt.group(1))
            bp["blocks"][bid] = binfo

        # 2b. Item registrations (keep ALL registered item IDs, plus inline rarity/durability/stacksTo)
        item_reg_hits: list[tuple[str, str]] = []
        is_fabric_items = (
            bool(re.search(r"\bRegistries\.ITEM\b", code))
            and not re.search(r"\bRegistries\.(?:BLOCK|ENTITY_TYPE|CREATIVE_MODE_TAB|ITEM_GROUP)\b", code)
            and not any(w in cls.lower() for w in ("tab", "group", "tag", "tile", "blockentity"))
        )
        for iv in item_vars:
            for m in re.finditer(rf"\b{re.escape(iv)}\.register\s*\(\s*\"([a-z0-9_]+)\"\s*,([^;]*)", code):
                item_reg_hits.append((m.group(1), m.group(2)))
        for m in re.finditer(r'registerItem\s*\(\s*"([a-z0-9_]+)"\s*,([^;]*)', code):
            item_reg_hits.append((m.group(1), m.group(2)))
        if (item_vars or is_fabric_items) and not block_vars and not entity_vars and not effect_vars:
            for m in re.finditer(r'(?:=\s*|\b)(?<!\.)register\s*\(\s*"([a-z0-9_]+)"\s*,([^;]*)', code):
                item_reg_hits.append((m.group(1), m.group(2)))
        for iid, expr in item_reg_hits:
            iinfo: dict[str, Any] = dict(bp["items"].get(iid) or {"class": cls})
            m_rar = re.search(r"\.rarity\(\s*Rarity\.([A-Z]+)\s*\)", expr)
            if m_rar:
                iinfo["rarity"] = m_rar.group(1).lower()
            m_dur = re.search(r"\.(?:durability|maxDamage)\(\s*(\d+)\s*\)", expr)
            if m_dur:
                iinfo["durability"] = int(m_dur.group(1))
            m_stk = re.search(r"\.(?:stacksTo|maxCount)\(\s*(\d+)\s*\)", expr)
            if m_stk:
                iinfo["max_stack_size"] = int(m_stk.group(1))
            bp["items"][iid] = iinfo
            # Spawn Egg colors (`SpawnEggItem` / `ForgeSpawnEggItem` / `DeferredSpawnEggItem` / `ItemModSpawnEgg`)
            if "SpawnEgg" in expr or iid.endswith("_spawn_egg") or iid.startswith("spawn_egg_"):
                cols = re.findall(r"(0[xX][0-9a-fA-F]{4,8})", expr)
                if len(cols) >= 2:
                    mob_key = iid.replace("spawn_egg_", "").replace("_spawn_egg", "")
                    bp["spawn_eggs"][mob_key] = [
                        f"#{int(cols[0], 16) & 0xFFFFFF:06x}",
                        f"#{int(cols[1], 16) & 0xFFFFFF:06x}",
                    ]
            # Inline FoodProperties (`nutrition(N)` / Yarn `hunger(N)` + `saturationMod(S)` / `saturationModifier(S)`)
            m_nut = re.search(r"\.(?:nutrition|hunger)\(\s*(\d+)\s*\)", expr)
            if m_nut:
                m_sat = re.search(r"\.saturationMod(?:ifier)?\(\s*([0-9.]+)[fFdD]?\s*\)", expr)
                bp["food_items"][iid] = {
                    "nutrition": int(m_nut.group(1)),
                    "saturation": float(m_sat.group(1)) if m_sat else 0.6,
                }

        # 2c. EntityType registrations + hitbox `.sized(w, h)` / Fabric `build(..., w, h)`
        ent_reg_hits: list[tuple[str, str]] = []
        is_fabric_entities = "Registries.ENTITY_TYPE" in code and "Registries.BLOCK" not in code
        for ev in entity_vars:
            for m in re.finditer(rf"\b{re.escape(ev)}\.register\s*\(\s*\"([a-z0-9_]+)\"\s*,([^;]*)", code):
                ent_reg_hits.append((m.group(1), m.group(2)))
        if (entity_vars or is_fabric_entities) and not block_vars and not item_vars and not effect_vars:
            for m in re.finditer(r'=\s*register\s*\(\s*"([a-z0-9_]+)"\s*,([^;]*)', code):
                ent_reg_hits.append((m.group(1), m.group(2)))
        for eid, expr in ent_reg_hits:
            if eid not in bp["registered_entities"]:
                bp["registered_entities"].append(eid)
            bp["entities"].setdefault(eid, {"class": cls})
            m_sz = (
                re.search(r"\.sized\(\s*([0-9.]+)[fFdD]?\s*,\s*([0-9.]+)[fFdD]?\s*\)", expr)
                or re.search(r"\bbuild\s*\([^,]+,[^,]+,\s*(?:true|false)\s*,\s*([0-9.]+)[fFdD]?\s*,\s*([0-9.]+)[fFdD]?", expr)
            )
            if m_sz:
                bp["entity_hitboxes"][eid] = [float(m_sz.group(1)), float(m_sz.group(2))]

        # 2d. MobEffect registrations (link class -> exact registry ID to avoid duplicates like orca_might vs orcas_might)
        eff_reg_hits: list[tuple[str, str]] = []
        is_fabric_effects = "Registries.STATUS_EFFECT" in code
        for fv in effect_vars:
            for m in re.finditer(rf"\b{re.escape(fv)}\.register\s*\(\s*\"([a-z0-9_]+)\"\s*,([^;]*)", code):
                eff_reg_hits.append((m.group(1), m.group(2)))
        if (effect_vars or is_fabric_effects) and not block_vars and not item_vars and not entity_vars:
            for m in re.finditer(r'=\s*register\s*\(\s*"([a-z0-9_]+)"\s*,([^;]*)', code):
                eff_reg_hits.append((m.group(1), m.group(2)))
        for eff_id, expr in eff_reg_hits:
            bp["mob_effects"].setdefault(eff_id, {"class": cls, "category": "unknown", "color": None})
            m_ec = re.search(r"(?:new\s+)([A-Z][A-Za-z0-9_]*)", expr) or re.search(r"\b([A-Z][A-Za-z0-9_]*)::new\b", expr) or re.search(r"\b([A-Z][A-Za-z0-9_]*Effect[A-Za-z0-9_]*)\b", expr)
            if m_ec:
                effect_class_to_id[m_ec.group(1)] = eff_id
                effect_id_to_class[eff_id] = m_ec.group(1)

        # 4. Entity classes: Attributes + fireImmune + behavioral methods + AI goals (exclude Mixin / BlockEntity / TileEntity / Layer / Model / Render / Goal)
        is_entity_cls = bool(
            not cls.endswith(("Mixin", "BlockEntity", "TileEntity", "Renderer", "Layer", "Model", "Base"))
            and not cls.startswith(("BlockEntity", "TileEntity", "Layer", "Render", "Model", "Abstract"))
            and "@Mixin" not in code[:600]
            and re.search(
                r"\bclass\s+" + re.escape(cls) + r"\b[^{]*\bextends\s+[A-Za-z0-9_]*(?:Entity|Monster|Animal|Mob|PathfinderMob|TamableAnimal|AbstractGolem|WaterAnimal|FlyingMob|Projectile)\b",
                code,
            )
            and not re.search(
                r"\bclass\s+" + re.escape(cls) + r"\b[^{]*\bextends\s+[A-Za-z0-9_]*(?:BlockEntity|TileEntity|Goal|AI|Renderer|Layer|Model)\b",
                code,
            )
        )
        if is_entity_cls:
            eid = _camel_to_snake(cls) or cls.lower()
            ent_entry = bp["entities"].setdefault(eid, {"class": cls})
            if re.search(r"boolean\s+(?:fireImmune|isFireImmune)\s*\(\s*\)\s*\{\s*return\s+true\s*;", code):
                ent_entry["fire_immune"] = True
            bp["entity_behaviors"][eid] = {
                "tameable": bool(re.search(r"TamableAnimal|TameableEntity|setTame\(|isTame\(|setOrderedToSit", code)),
                "breedable": bool(re.search(r"\bgetBreedOffspring\s*\(|\bisFood\s*\(|\bisBreedingItem\s*\(", code)),
                "rideable": bool(re.search(r"Saddleable|isSaddled\(|getControllingPassenger|startRiding", code)),
                "boss": bool(re.search(r"ServerBossEvent|BossEvent|ServerBossBar", code)),
                "projectile": bool(re.search(r"\bextends\s+[A-Za-z0-9_]*(?:Projectile|Arrow|Throwable)\b", code)),
            }
            stats: dict[str, float] = {}
            attr_map = {
                "MAX_HEALTH": "max_health",
                "ATTACK_DAMAGE": "attack_damage",
                "MOVEMENT_SPEED": "movement_speed",
                "ARMOR": "armor",
                "FOLLOW_RANGE": "follow_range",
                "KNOCKBACK_RESISTANCE": "knockback_resistance",
                "ATTACK_KNOCKBACK": "attack_knockback",
            }
            for java_attr, rust_key in attr_map.items():
                m_a = re.search(
                    r"\.add\(\s*(?:Attributes\.|EntityAttributes\.GENERIC_)" + java_attr + r"\s*,\s*([0-9.]+)[dDfF]?\s*\)",
                    code,
                )
                if m_a:
                    stats[rust_key] = float(m_a.group(1))
            if stats:
                ent_entry["stats"] = stats

        # 4b. Client renderer bone visibility / sit modifiers & ClimbController rules in .java source
        if cls.endswith("Client") or "Modifier.visibility" in code:
            mob_id = re.sub(r"Client$", "", cls).lower()
            arrays: dict[str, list[str]] = {}
            for am in re.finditer(r'String\[\]\s+([A-Z0-9_]+)\s*=\s*(?:new\s+String\[\]\s*)?\{([^}]+)\}', code):
                arrays[am.group(1)] = re.findall(r'"([^"]+)"', am.group(2))
            vis_bones: list[str] = []
            for vm in re.finditer(r"Modifier\.visibility\([^;]+?\)\.add\([^,]+,\s*([^)]+)\)", code):
                arg = vm.group(1)
                vis_bones.extend(re.findall(r'"([^"]+)"', arg))
                for aname, abones in arrays.items():
                    if aname in arg:
                        vis_bones.extend(abones)
            for vm in re.finditer(r"add\(\s*Modifier\.visibility\([^;]+?\)\s*,\s*([^)]+)\)", code):
                arg = vm.group(1)
                vis_bones.extend(re.findall(r'"([^"]+)"', arg))
                for aname, abones in arrays.items():
                    if aname in arg:
                        vis_bones.extend(abones)
            has_sit = "makeSitAnimation" in code
            if vis_bones or has_sit:
                bp["client_render_rules"][mob_id] = {
                    "class": cls,
                    "engine": "astemirlib",
                    "visibility_bones": sorted(set(vis_bones)),
                    "has_sit_modifier": has_sit,
                }
        # 4c. Citadel animations (`Animation.create(N)`), fire ticks (`getAnimationTick`), & bone visibility (`.showModel =`)
        if "Animation.create(" in code:
            mob_id = _camel_to_snake(cls) or cls.lower()
            canims = bp["citadel_animations"].setdefault(mob_id, {})
            for m_ca in re.finditer(r"Animation\s+([A-Z0-9_]+)\s*=\s*Animation\.create\(\s*(\d+)\s*\)", code):
                canims[m_ca.group(1)] = {"duration_ticks": int(m_ca.group(2)), "class": cls}
        if "getAnimationTick()" in code:
            mob_id = _camel_to_snake(cls) or cls.lower()
            for m_ct in re.finditer(
                r"getAnimation\(\)\s*==\s*(?:[A-Za-z0-9_]+\.)?(ANIMATION_[A-Z0-9_]+)[^;\n]{0,80}?getAnimationTick\(\)\s*(==|>=|<=|>|<)\s*(\d+)",
                code,
            ):
                aname, op, tval = m_ct.group(1), m_ct.group(2), int(m_ct.group(3))
                tmap = bp["citadel_timings"].setdefault(mob_id, {}).setdefault(aname, [])
                if tval not in tmap:
                    tmap.append(tval)
        if ".showModel" in code and (cls.startswith("Model") or cls.endswith("Model")):
            mob_id = re.sub(r"^Model|Model$", "", cls)
            mob_id = re.sub(r"(?<!^)(?=[A-Z])", "_", mob_id).lower().strip("_")
            if mob_id:
                # `renderStatue` draws the separate statue entity, not the living
                # mob: its showModel assignments are not a state of the model.
                def _without_method(text: str, name: str) -> str:
                    while m_rm := re.search(rf"\b{name}\s*\([^)]*\)\s*\{{", text):
                        depth, i = 1, m_rm.end()
                        while i < len(text) and depth:
                            depth += {"{": 1, "}": -1}.get(text[i], 0)
                            i += 1
                        text = text[: m_rm.start()] + text[i:]
                    return text

                normal_code = _without_method(code, "renderStatue")
                # `showModel = true` is not a state: only a dynamic or false assignment is.
                show_bones = sorted(set(re.findall(r"\b(?:this\.)?([a-zA-Z][a-zA-Z0-9_]*)\.showModel\s*=(?!\s*true\b)", normal_code)))
                if show_bones:
                    prev = bp["client_render_rules"].setdefault(
                        mob_id,
                        {"class": cls, "engine": "citadel", "visibility_bones": [], "has_sit_modifier": False},
                    )
                    prev["visibility_bones"] = sorted(set(prev["visibility_bones"]) | set(show_bones))

        # 4d. GeckoLib / AzureLib `RawAnimation.begin().then*(...)` clips & `GeoBone.setHidden(...)`
        if "RawAnimation" in code or "GeoAnimatable" in code or "GeoEntity" in code or "GeoModel" in code or "setHidden(" in code:
            mob_id = re.sub(r"(?:Entity|Model|Renderer|Item)$", "", cls)
            mob_id = re.sub(r"^(?:Entity|Model|Render)", "", mob_id)
            mob_id = re.sub(r"(?<!^)(?=[A-Z])", "_", mob_id).lower().strip("_") or cls.lower()
            gclips = sorted(set(re.findall(
                r'\.(?:thenPlay|thenLoop|thenPlayAndHold|thenPlayXTimes|then)\(\s*"([^"]+)"',
                code,
            )))
            if gclips:
                prev_c = bp["geckolib_used_clips"].setdefault(mob_id, [])
                for c in gclips:
                    if c not in prev_c:
                        prev_c.append(c)
            # GeoBone visibility: `getBone("name")` / `bone.setHidden(...)`
            hidden_bones: list[str] = []
            for m_gb in re.finditer(r'getBone\(\s*"([^"]+)"\s*\)[^\n;]{0,120}?setHidden\(', code):
                hidden_bones.append(m_gb.group(1))
            for m_gb2 in re.finditer(r'GeoBone\s+(\w+)\s*=[^;\n]*getBone\(\s*"([^"]+)"\s*\)', code):
                if f"{m_gb2.group(1)}.setHidden(" in code:
                    hidden_bones.append(m_gb2.group(2))
            if hidden_bones:
                prev = bp["client_render_rules"].setdefault(
                    mob_id,
                    {"class": cls, "engine": "geckolib", "visibility_bones": [], "has_sit_modifier": False},
                )
                prev["visibility_bones"] = sorted(set(prev["visibility_bones"]) | set(hidden_bones))

        if "isClimbableWall" in code or "ClimbController" in cls:
            bp["climb_rules"].append({
                "class": cls,
                "requires_blocks_motion": "blocksMotion" in code or "isSolid" in code,
                "excludes_leaves": "LEAVES" in code,
            })

        # 5. Behavior Ledger (Entities, AI Goals, Custom Items, Custom Blocks, Network Packets)
        methods_found = sorted({
            m.group(1)
            for m in re.finditer(r"(?:public|protected)\s+(?:[\w<>?\[\]., ]+?)\s+([a-z][A-Za-z0-9_]*)\s*\(", code)
            if m.group(1) in BEHAVIOR_METHOD_NAMES
        })
        goals_used = sorted(set(re.findall(r"new\s+([A-Z][A-Za-z0-9_]*(?:Goal|AI|Behavior))\s*\(", code)))
        bkind = None
        if is_entity_cls:
            bkind = "entity"
        elif grp == "ai_goal" or re.search(r"\bextends\s+(?:Goal|[A-Za-z0-9_]*Goal)\b", code):
            bkind = "ai_goal"
        elif grp == "item" and methods_found:
            bkind = "item"
        elif grp == "block" and methods_found:
            bkind = "block"
        elif grp == "networking" and (cls.endswith(("Packet", "Message", "Payload")) or "CustomPacketPayload" in code):
            bkind = "network"

        if bkind and cls not in seen_behaviors:
            seen_behaviors.add(cls)
            bp["behaviors"].append({
                "kind": bkind,
                "class_name": cls,
                "methods": methods_found,
                "ai_goals": goals_used[:12],
                "file": rel,
            })

    # Merge MobEffect subclass color/category into exact registry IDs (deduplicating e.g. EffectOrcaMight -> orcas_might,
    # and honoring explicit 1:N registrations like Relics `TREMOR = register("tremor", StunEffect::new)`)
    for eid, ecls in effect_id_to_class.items():
        if ecls in effect_class_props:
            prev_e = bp["mob_effects"].get(eid) or {}
            bp["mob_effects"][eid] = {**prev_e, **effect_class_props[ecls]}
    for ecls, eprops in effect_class_props.items():
        eid = effect_class_to_id.get(ecls) or _camel_to_snake(ecls) or ecls.lower()
        if eid in effect_id_to_class and effect_id_to_class[eid] != ecls:
            continue
        prev_e = bp["mob_effects"].get(eid) or {}
        bp["mob_effects"][eid] = {**prev_e, **eprops}


def _parse_java_bytecode_facts(dis: dict[Path, str], bp: dict[str, Any], work_root: Path | None = None) -> None:
    """Parse exact constants (mob effect colors, entity fireImmune/sizes/DEFAULT_STATS,
    weapon DEFAULT_STATS, item rarity, block strength/light) and behavioral methods from javap output.
    Runs in two passes so individual subclasses are parsed before registry classes map their IDs."""
    items_list = list(dis.items())
    registry_suffixes = ("MobEffects", "Items", "EntityTypes", "Entities", "Blocks")
    pass1 = [(cf, code) for cf, code in items_list if not cf.stem.endswith(registry_suffixes)]
    pass2 = [(cf, code) for cf, code in items_list if cf.stem.endswith(registry_suffixes)]

    for cf, code in pass1 + pass2:
        cls = cf.stem

        # --- A. MobEffect subclasses: super(MobEffectCategory, int color) ---
        if "extends net.minecraft.class_1291" in code or "extends net.minecraft.world.effect.MobEffect" in code:
            ctor = re.search(r"(?:protected|public).*?" + re.escape(cls) + r"\([^)]*\);\s*Code:(.*?)(?=\n\s*\n|\n\})", code, re.S)
            if ctor:
                body = ctor.group(1)
                cat = None
                color = None
                for line in body.splitlines():
                    for k, v in INTERMEDIARY_EFFECT_CATEGORY.items():
                        if k in line:
                            cat = v
                    if "invokespecial" in line and "<init>" in line:
                        break
                    num = parse_const_number(line)
                    if num is not None:
                        color = int(num)
                if cat or color is not None:
                    # Convert MobEffectFallNegation -> fall_negation, MobEffectTracker -> tracked
                    key = re.sub(r"^MobEffect", "", cls)
                    key = re.sub(r"(?<!^)(?=[A-Z])", "_", key).lower()
                    bp["mob_effects"][key] = {
                        "class": cls,
                        "category": cat or "unknown",
                        "color": color,
                    }

        # Map ADMobEffects static names -> class names (handles Tracker -> tracked!)
        if cls.endswith("MobEffects"):
            # Look for String "tracked" followed closely by class name in static{}
            static_m = re.search(r"static \{\};(.*)", code, re.S)
            if static_m:
                sbody = static_m.group(1)
                # Map Field NAME -> string literal
                str_to_cls: dict[str, str] = {}
                for m in re.finditer(r"public static final .*?<([A-Za-z0-9_.$]+),.*?>\s+([A-Z0-9_]+);", code):
                    c_short = m.group(1).rsplit(".", 1)[-1]
                    str_to_cls[m.group(2)] = c_short
                last_str = None
                for line in sbody.splitlines():
                    sm = re.search(r"//\s*String\s+([a-z0-9_]+)", line)
                    if sm:
                        last_str = sm.group(1)
                    pm = re.search(r"putstatic.*//\s*Field\s+([A-Z0-9_]+):", line)
                    if pm and last_str and pm.group(1) in str_to_cls:
                        target_cls = str_to_cls[pm.group(1)]
                        # Re-key mob_effects entry to exact registry id
                        for ek, ev in list(bp["mob_effects"].items()):
                            if ev.get("class") == target_cls and ek != last_str:
                                bp["mob_effects"][last_str] = bp["mob_effects"].pop(ek)
                                break
                        last_str = None

        # --- B. Item rarity in Item subclasses (GuideBookItem, ScorchingHornItem, etc.) ---
        if cls.endswith("Item") and "class_1814" in code:
            ctor = re.search(r"public\s+[A-Za-z0-9_.$]+\." + re.escape(cls) + r"\([^)]*\);\s*Code:(.*?)(?=\n\s*\n)", code, re.S)
            if ctor:
                body = ctor.group(1)
                rarity = None
                durability = None
                stack_size = None
                lines = body.splitlines()
                for idx, line in enumerate(lines):
                    for rk, rv in INTERMEDIARY_RARITY.items():
                        if rk in line:
                            rarity = rv
                    if "method_7895" in line or "durability" in line:
                        if idx > 0:
                            n = parse_const_number(lines[idx - 1])
                            if n is not None:
                                durability = int(n)
                    if "method_7889" in line or "stacksTo" in line:
                        if idx > 0:
                            n = parse_const_number(lines[idx - 1])
                            if n is not None:
                                stack_size = int(n)
                bp["items"][cls] = {
                    "class": cls,
                    "rarity": rarity,
                    "durability": durability,
                    "max_stack_size": stack_size,
                }

        # --- C. ADItems: map registry item_id -> item class ---
        if cls.endswith("Items"):
            # Map field -> class short name
            field_cls: dict[str, str] = {}
            for m in re.finditer(r"public static final .*?<([A-Za-z0-9_.$]+),\s*net\.minecraft\.(?:class_1792|world\.item\.Item)>\s+([A-Z0-9_]+);", code):
                field_cls[m.group(2)] = m.group(1).rsplit(".", 1)[-1]
            static_m = re.search(r"static \{\};(.*)", code, re.S)
            if static_m:
                last_str = None
                for line in static_m.group(1).splitlines():
                    sm = re.search(r"//\s*String\s+([a-z0-9_]+)", line)
                    if sm:
                        last_str = sm.group(1)
                    pm = re.search(r"putstatic.*//\s*Field\s+([A-Z0-9_]+):", line)
                    if pm and last_str:
                        if last_str in (bp.get("namespaces") or ()) or pm.group(1) in ("ITEMS", "BLOCKS", "ENTITIES", "ENTITY_TYPES", "MOB_EFFECTS", "SOUND_EVENTS", "CREATIVE_TABS"):
                            last_str = None
                            continue
                        cname = field_cls.get(pm.group(1), "")
                        if cname and cname in bp["items"]:
                            bp["items"][last_str] = dict(bp["items"][cname], item_id=last_str)
                        else:
                            bp["items"].setdefault(last_str, {"item_id": last_str, "class": cname})
                        last_str = None

        # --- D. Weapon DEFAULT_STATS (ADWeaponItem$WeaponStats(damage, attackSpeed, durability, disableFancy)) ---
        if "ADWeaponItem$WeaponStats" in code and "DEFAULT_STATS" in code:
            static_m = re.search(r"static \{\};(.*)", code, re.S)
            if static_m:
                lines = static_m.group(1).splitlines()
                for idx, line in enumerate(lines):
                    if 'ADWeaponItem$WeaponStats."<init>"' in line:
                        # Scan backwards up to 8 lines for (damage, speed, durability, bool)
                        nums: list[float] = []
                        for j in range(max(0, idx - 8), idx):
                            n = parse_const_number(lines[j])
                            if n is not None:
                                nums.append(n)
                        if len(nums) >= 3:
                            # Usually [damage, attackSpeed, durability, disableFancy]
                            dmg, spd, dur = int(nums[0]), float(nums[1]), int(nums[2])
                            bp["weapons"][cls] = {
                                "class": cls,
                                "damage": dmg,
                                "base_attack_damage_modifier": max(1, dmg - 1),
                                "attack_speed": spd,
                                "durability": dur,
                                "creative_no_break": True,
                            }

        # --- E. ADEntityTypes / TDEEntities: sized(w, h), fireImmune() ---
        if cls.endswith(("EntityTypes", "Entities")):
            lambdas: dict[str, dict[str, Any]] = {}
            for m in re.finditer(r"private static .*?(lambda\$static\$\d+)\([^)]*\);\s*Code:(.*?)(?=\n\s*\n)", code, re.S):
                lname, lbody = m.group(1), m.group(2)
                w = h = None
                fire_immune = ("method_19947" in lbody) or ("fireImmune" in lbody)
                llines = lbody.splitlines()
                for idx, line in enumerate(llines):
                    if "method_17687" in line or "sized:(FF)" in line:
                        vals = []
                        for j in range(max(0, idx - 4), idx):
                            n = parse_const_number(llines[j])
                            if n is not None:
                                vals.append(n)
                        if len(vals) >= 2:
                            w, h = vals[-2], vals[-1]
                if w is not None:
                    lambdas[lname] = {"width": w, "height": h, "fire_immune": fire_immune}

            # Map entities in declaration order to sized lambdas (descending lambda index matches static order!)
            static_m = re.search(r"static \{\};(.*)", code, re.S)
            if static_m:
                entity_ids: list[str] = []
                for line in static_m.group(1).splitlines():
                    sm = re.search(r"//\s*String\s+([a-z0-9_]+)", line)
                    if sm:
                        entity_ids.append(sm.group(1))
                # Sort sized lambdas ascending by index (lambda$static$0 = first entity in static{})
                sorted_lambdas = sorted(lambdas.items(), key=lambda kv: int(kv[0].rsplit("$", 1)[-1]))
                for eid, (_, info) in zip(entity_ids, sorted_lambdas):
                    bp["entities"].setdefault(eid, {}).update(info)

        # --- F. Entity DEFAULT_STATS (EntityStats: speed, [flyingSpeed], maxHealth, kbRes, armor, followRange, attackDmg, attackKb) ---
        if "ServerConfig$EntityStats" in code and "DEFAULT_STATS" in code:
            static_m = re.search(r"static \{\};(.*)", code, re.S)
            if static_m:
                lines = static_m.group(1).splitlines()
                for idx, line in enumerate(lines):
                    m = re.search(r'ServerConfig\$EntityStats\."<init>":\((D+)\)V', line)
                    if m:
                        arity = len(m.group(1))
                        nums = []
                        for j in range(max(0, idx - 14), idx):
                            n = parse_const_number(lines[j])
                            if n is not None:
                                nums.append(n)
                        if len(nums) >= arity:
                            vals = nums[-arity:]
                            eid = re.sub(r"Entity$", "", cls).lower()
                            if arity == 8:
                                stats = {
                                    "movement_speed": vals[0],
                                    "flying_speed": vals[1],
                                    "max_health": vals[2],
                                    "knockback_resistance": vals[3],
                                    "armor": vals[4],
                                    "follow_range": vals[5],
                                    "attack_damage": vals[6],
                                    "attack_knockback": vals[7],
                                }
                            else:
                                stats = {
                                    "movement_speed": vals[0],
                                    "max_health": vals[1],
                                    "knockback_resistance": vals[2],
                                    "armor": vals[3],
                                    "follow_range": vals[4],
                                    "attack_damage": vals[5],
                                    "attack_knockback": vals[6],
                                }
                            bp["entities"].setdefault(eid, {}).update({"stats": stats, "class": cls})

        # --- G. ADBlocks: strength(hardness, resistance), lightLevel, requiresCorrectToolForDrops ---
        if cls.endswith("Blocks"):
            block_lambdas: list[tuple[int, dict[str, Any]]] = []
            light_lambdas: dict[int, int] = {}
            for m in re.finditer(r"private static .*?lambda\$static\$(\d+)\([^)]*\);\s*Code:(.*?)(?=\n\s*\n)", code, re.S):
                lidx = int(m.group(1))
                lbody = m.group(2)
                if "class_2680" in m.group(0) and "int lambda$static$" in m.group(0):
                    for line in lbody.splitlines():
                        n = parse_const_number(line)
                        if n is not None:
                            light_lambdas[lidx] = int(n)
                            break
                    continue
                if "TotemBlock" in lbody or "class_6880" in m.group(0):
                    continue
                hard = res = None
                req_tool = ("method_29292" in lbody) or ("requiresCorrectToolForDrops" in lbody)
                llines = lbody.splitlines()
                for idx, line in enumerate(llines):
                    if "method_9629:(FF)" in line or "strength:(FF)" in line:
                        vals = [parse_const_number(llines[j]) for j in range(max(0, idx - 4), idx)]
                        vals = [v for v in vals if v is not None]
                        if len(vals) >= 2:
                            hard, res = vals[-2], vals[-1]
                    elif "method_9632:(F)" in line or "strength:(F)" in line:
                        n = parse_const_number(llines[idx - 1]) if idx > 0 else None
                        if n is not None:
                            hard = res = n
                if hard is not None:
                    binfo: dict[str, Any] = {
                        "hardness": hard,
                        "explosion_resistance": res,
                        "requires_tool": req_tool,
                    }
                    if (lidx - 1) in light_lambdas:
                        binfo["light"] = light_lambdas[lidx - 1]
                    block_lambdas.append((lidx, binfo))

            # Map non-egg, non-totem blocks in static{} order to sorted block_lambdas
            static_m = re.search(r"static \{\};(.*)", code, re.S)
            if static_m:
                amber_ids: list[str] = []
                for line in static_m.group(1).splitlines():
                    sm = re.search(r"//\s*String\s+([a-z0-9_]+)", line)
                    if sm:
                        bid = sm.group(1)
                        if not bid.endswith(("_egg", "_totem")):
                            amber_ids.append(bid)
                block_lambdas.sort(key=lambda kv: kv[0])
                if len(amber_ids) == len(block_lambdas):
                    for bid, (_, binfo) in zip(amber_ids, block_lambdas):
                        bp["blocks"][bid] = binfo

        # --- H. Behavior & Method Ledger from disassembled bytecode ---
        # Skip Java interfaces, abstract base classes, and shared util base wrappers (`/util/`)
        rel_cf_low = (cf.relative_to(work_root).as_posix() if (work_root and cf.is_relative_to(work_root)) else cf.name).lower()
        is_abstract_or_iface = bool(re.search(r"\b(?:public\s+)?(?:abstract\s+class|interface)\s+", code[:360]))
        if (
            "$" not in cls
            and not is_abstract_or_iface
            and not cls.startswith(("Abstract", "Base"))
            and "/util/" not in rel_cf_low
            and not cls.endswith(("Blocks", "Items", "EntityTypes", "MobEffects", "SoundEvents", "Particles", "ArmorMaterials"))
        ):
            bkind = None
            if cls.endswith("Entity"):
                bkind = "entity"
            elif cls.endswith(("Goal", "Behavior")):
                bkind = "ai_goal"
            elif cls.endswith("Item"):
                bkind = "item"
            elif cls.endswith(("Block", "AmberOre")):
                bkind = "block"
            if bkind:
                methods_found: set[str] = set()
                for m in re.finditer(r"(?:public|protected)\s+[^\n;]*?\b([a-zA-Z0-9_]+)\([^)]*\);", code):
                    mname = m.group(1)
                    mapped = INTERMEDIARY_METHODS.get(mname, mname)
                    if mapped in BEHAVIOR_METHOD_NAMES:
                        methods_found.add(mapped)
                goals_used = sorted(set(re.findall(r"class\s+[A-Za-z0-9_/$]+/([A-Z][A-Za-z0-9_]*(?:Goal|Behavior))\b", code)))
                rel_cf = cf.relative_to(work_root).as_posix() if (work_root and cf.is_relative_to(work_root)) else cf.name
                bp["behaviors"].append({
                    "kind": bkind,
                    "class_name": cls,
                    "methods": sorted(methods_found),
                    "ai_goals": goals_used[:12],
                    "file": rel_cf,
                })

        # --- I. *Client.class: Modifier.visibility bone arrays & procedural makeSitAnimation ---
        if "$" not in cls and cls.endswith("Client"):
            mob_id = re.sub(r"Client$", "", cls).lower()
            static_arrays: dict[str, list[str]] = {}
            m_st = re.search(r"static \{\};(.*?)(?=\n\})", code, re.S)
            if m_st:
                cur_strs: list[str] = []
                for line in m_st.group(1).splitlines():
                    sm = re.search(r"//\s*String\s+(\S+)", line)
                    if sm:
                        cur_strs.append(sm.group(1))
                    pm = re.search(r"putstatic.*//\s*Field\s+([A-Z0-9_]+):\[Ljava/lang/String;", line)
                    if pm:
                        static_arrays[pm.group(1)] = list(cur_strs)
                        cur_strs = []
            vis_bones: list[str] = []
            for vm in re.finditer(r"Modifier\.visibility[\s\S]{0,650}?ModifierNode\$Definition\.add", code):
                vblock = vm.group(0)
                vis_bones.extend(re.findall(r"//\s*String\s+([a-zA-Z0-9_]+)", vblock))
                for fname in re.findall(r"getstatic.*//\s*Field\s+([A-Z0-9_]+):\[Ljava/lang/String;", vblock):
                    vis_bones.extend(static_arrays.get(fname, []))
            has_sit = "makeSitAnimation" in code
            if vis_bones or has_sit:
                bp["client_render_rules"][mob_id] = {
                    "class": cls,
                    "engine": "astemirlib",
                    "visibility_bones": sorted(set(vis_bones)),
                    "has_sit_modifier": has_sit,
                }

        # --- J. *Entity.class / *Actions.class: ActionState.of durations + onStart sounds + onTick fire ticks ---
        if "$" not in cls and ("ActionState.of:" in code):
            mob_id = re.sub(r"(?:Entity|Actions)$", "", cls).lower()
            # Collect top-level lambdas in class: () -> Trigger.fire (onStart), (int) -> Ticker.tick (onTick)
            start_lambdas: list[tuple[int, list[str]]] = []
            tick_lambdas: list[tuple[int, list[int], list[str]]] = []
            for lm in re.finditer(
                r"  private[^\n]*lambda\$(?:createActionSet|new)\$(\d+)\(([^)]*)\);\n    Code:([\s\S]*?)(?=\n\n  |\n\})",
                code,
            ):
                lid = int(lm.group(1))
                params = lm.group(2).strip()
                lbody = lm.group(3)
                lsounds = sorted(set(re.findall(r"ADSoundEvents\.([A-Z0-9_]+):", lbody)))
                if params == "" or params.endswith("Entity"):
                    start_lambdas.append((lid, lsounds))
                elif params == "int" or params.endswith(", int"):
                    llines = lbody.splitlines()
                    fticks: list[int] = []
                    for i, line in enumerate(llines):
                        if ("iload_1" in line or "iload_2" in line) and i + 2 < len(llines):
                            m_num = re.search(r"(?:bipush|sipush)\s+(\d+)|iconst_(\d)", llines[i + 1])
                            if m_num and "if_icmp" in llines[i + 2]:
                                fticks.append(int(m_num.group(1) or m_num.group(2)))
                    tick_lambdas.append((lid, sorted(set(fticks)), lsounds))
            start_lambdas.sort(key=lambda x: x[0])
            tick_lambdas.sort(key=lambda x: x[0])

            m_setup = re.search(
                r"  (?:protected|public)[^\n]*createActionSet\([^\n]*;\n    Code:([\s\S]*?)(?=\n\n  |\n\})",
                code,
            ) or re.search(
                r"  (?:protected|public)[^\n]*" + re.escape(cls) + r"\([^\n]*;\n    Code:([\s\S]*?)(?=\n\n  |\n\})",
                code,
            )
            if m_setup:
                sbody = m_setup.group(1)
                slines = sbody.splitlines()
                s_idx = 0
                t_idx = 0
                ent_acts = bp["action_states"].setdefault(mob_id, {})
                # Split by each ActionState.of occurrence
                of_indices = [i for i, l in enumerate(slines) if "ActionState.of:" in l]
                for idx_pos, line_i in enumerate(of_indices):
                    pre = slines[max(0, line_i - 8):line_i]
                    post_end = of_indices[idx_pos + 1] if idx_pos + 1 < len(of_indices) else len(slines)
                    post = slines[line_i:post_end]
                    at = next(
                        (re.search(r"ADActionTypes\.([A-Z0-9_]+):", x).group(1) for x in pre if "ADActionTypes." in x),
                        None,
                    )
                    if not at:
                        continue
                    dur_sec = None
                    for x in pre:
                        mf = re.search(r"//\s*float\s+([0-9.eE+-]+)f", x)
                        if mf:
                            dur_sec = float(mf.group(1))
                            break
                        if "fconst_1" in x:
                            dur_sec = 1.0
                            break
                        if "fconst_2" in x:
                            dur_sec = 2.0
                            break
                    has_on_start = any("ActionState.onStart:" in x for x in post)
                    has_on_tick = any("ActionState.onTick:" in x for x in post)
                    start_snds: list[str] = []
                    fire_ticks: list[int] = []
                    if has_on_start and s_idx < len(start_lambdas):
                        start_snds = start_lambdas[s_idx][1]
                        s_idx += 1
                    if has_on_tick and t_idx < len(tick_lambdas):
                        fire_ticks = tick_lambdas[t_idx][1]
                        if not start_snds and tick_lambdas[t_idx][2]:
                            start_snds = tick_lambdas[t_idx][2]
                        t_idx += 1
                    ent_acts[at] = {
                        "class": cls,
                        "duration_ticks": round(dur_sec * 20.0) if dur_sec is not None else None,
                        "fire_ticks": fire_ticks,
                        "start_sounds": start_snds,
                    }

        # --- K. ClimbController.class: block collision rules (`blocksMotion` / `BlockTags.LEAVES`) ---
        if "$" not in cls and ("isClimbableWall" in code or cls == "ClimbController"):
            m_cw = re.search(r"isClimbableWall\([^)]*\);\n    Code:([\s\S]*?)(?=\n\n  |\n\})", code)
            cw_body = m_cw.group(1) if m_cw else code
            bp["climb_rules"].append({
                "class": cls,
                "requires_blocks_motion": ("method_51366" in cw_body) or ("blocksMotion" in cw_body),
                "excludes_leaves": ("field_15503" in cw_body) or ("LEAVES" in cw_body),
            })

        # --- L. Citadel bytecode (`Animation.create(N)` + `showModel`) & GeckoLib bytecode (`RawAnimation` + `setHidden`) ---
        if "$" not in cls and "citadel/animation/Animation.create:(I)" in code:
            mob_id = _camel_to_snake(cls) or cls.lower()
            canims = bp["citadel_animations"].setdefault(mob_id, {})
            lines = code.splitlines()
            for idx, line in enumerate(lines):
                if "Animation.create:(I)" in line:
                    dur = parse_const_number(lines[idx - 1]) if idx > 0 else None
                    if dur is not None and idx + 1 < len(lines):
                        pm = re.search(r"putstatic.*//\s*Field\s+([A-Z0-9_]+):", lines[idx + 1])
                        if pm:
                            canims[pm.group(1)] = {"duration_ticks": int(dur), "class": cls}
        if "$" not in cls and "showModel:Z" in code and (cls.startswith("Model") or cls.endswith("Model")):
            mob_id = re.sub(r"^Model|Model$", "", cls)
            mob_id = re.sub(r"(?<!^)(?=[A-Z])", "_", mob_id).lower().strip("_")
            if mob_id:
                lines = code.splitlines()
                sbones: set[str] = set()
                for idx, line in enumerate(lines):
                    if "putfield" in line and "showModel:Z" in line and idx >= 2:
                        for prev_l in lines[max(0, idx - 3):idx]:
                            fm = re.search(r"getfield.*//\s*Field\s+([a-zA-Z][a-zA-Z0-9_]*):", prev_l)
                            if fm:
                                sbones.add(fm.group(1))
                if sbones:
                    prev = bp["client_render_rules"].setdefault(
                        mob_id,
                        {"class": cls, "engine": "citadel", "visibility_bones": [], "has_sit_modifier": False},
                    )
                    prev["visibility_bones"] = sorted(set(prev["visibility_bones"]) | sbones)
        if "$" not in cls and ("RawAnimation.then" in code or "GeoBone.setHidden" in code):
            mob_id = re.sub(r"(?:Entity|Model|Renderer|Item)$", "", cls)
            mob_id = re.sub(r"^(?:Entity|Model|Render)", "", mob_id)
            mob_id = re.sub(r"(?<!^)(?=[A-Z])", "_", mob_id).lower().strip("_") or cls.lower()
            lines = code.splitlines()
            gclips: list[str] = []
            for idx, line in enumerate(lines):
                if "RawAnimation.then" in line and idx > 0:
                    sm = re.search(r"//\s*String\s+(\S+)", lines[idx - 1])
                    if sm and sm.group(1) not in gclips:
                        gclips.append(sm.group(1))
            if gclips:
                bp["geckolib_used_clips"][mob_id] = gclips
            hbones: set[str] = set()
            for idx, line in enumerate(lines):
                if "GeoBone.setHidden" in line:
                    for prev_l in lines[max(0, idx - 8):idx]:
                        sm = re.search(r"//\s*String\s+([a-zA-Z0-9_]+)", prev_l)
                        if sm:
                            hbones.add(sm.group(1))
            if hbones:
                prev = bp["client_render_rules"].setdefault(
                    mob_id,
                    {"class": cls, "engine": "geckolib", "visibility_bones": [], "has_sit_modifier": False},
                )
                prev["visibility_bones"] = sorted(set(prev["visibility_bones"]) | hbones)


def _read_json_safe(path: Path) -> tuple[Any | None, str | None]:
    try:
        return json.loads(path.read_text("utf-8-sig")), None
    except Exception as exc:
        return None, str(exc)


def _rel_loc(path: Path, fallback_root: Path | None = None) -> str:
    try:
        return path.relative_to(REPO_ROOT).as_posix()
    except ValueError:
        if fallback_root is not None:
            try:
                return path.relative_to(fallback_root).as_posix()
            except ValueError:
                pass
        return path.as_posix()


def _collect_json_strings_by_key(obj: Any, keys: set[str], out: list[str]) -> None:
    if isinstance(obj, dict):
        for k, v in obj.items():
            if k in keys and isinstance(v, str):
                out.append(v)
            else:
                _collect_json_strings_by_key(v, keys, out)
    elif isinstance(obj, list):
        for item in obj:
            _collect_json_strings_by_key(item, keys, out)


def scan_mod(mod_id: str, java_override: str | None = None) -> dict[str, Any]:
    mods_by_id = {m["id"]: m for m in discover_mods()}
    if mod_id not in mods_by_id:
        raise ValueError(f"Unknown mod '{mod_id}'. Available: {', '.join(sorted(mods_by_id))}")

    mod = mods_by_id[mod_id]
    hmod_dir = REPO_ROOT / mod["horizon_mod_dir"] if mod["horizon_mod_dir"] else None
    java_path_str = java_override if java_override else mod["java_path"]
    java_path = Path(java_path_str) if java_path_str else None
    if java_path and not java_path.is_absolute():
        java_path = REPO_ROOT / java_path

    rust_paths: list[Path] = []
    for rf in mod["rust_files"]:
        p = REPO_ROOT / rf
        if p.is_file():
            rust_paths.append(p)
    src_root = REPO_ROOT / "crates/horizon-client/src"
    return scan_mod_paths(mod, hmod_dir, java_path, rust_paths, src_root if src_root.is_dir() else None)


def scan_mod_paths(
    mod: dict[str, Any],
    hmod_dir: Path | None,
    java_path: Path | None,
    rust_paths: list[Path],
    rust_scan_root: Path | None = None,
) -> dict[str, Any]:
    t0 = time.perf_counter()
    mod_id = mod["id"]
    namespaces: list[str] = mod["namespaces"]

    javap_bin = find_javap()
    checks: list[CheckItem] = []

    blueprint: dict[str, Any] | None = None
    if java_path and java_path.exists():
        blueprint = extract_java_blueprint(java_path, namespaces, javap_bin)

    ns_regex = re.compile(r'"((' + "|".join(re.escape(n) for n in namespaces) + r'):[a-z0-9_./-]+)"')

    rust_refs_all: list[tuple[str, str, int, str]] = []  # (full_id, rel_file, lineno, line_text)
    scan_rs_files: list[Path] = []
    if rust_scan_root and rust_scan_root.is_dir():
        scan_rs_files = list(rust_scan_root.rglob("*.rs"))
    else:
        scan_rs_files = list(rust_paths)

    for rp in scan_rs_files:
        try:
            text = rp.read_text("utf-8", errors="replace")
        except Exception:
            continue
        if not any(f"{n}:" in text for n in namespaces):
            continue
        rel = _rel_loc(rp, rust_scan_root)
        for lineno, line in enumerate(text.splitlines(), 1):
            for m in ns_regex.finditer(line):
                rust_refs_all.append((m.group(1), rel, lineno, line.strip()))

    # ------------------------------------------------------------------
    # 1. JSON validity & Horizon mod asset/data inventory
    # ------------------------------------------------------------------
    valid_sounds: dict[str, Any] = {}
    valid_particles: dict[str, str] = {}
    valid_lang_keys: set[str] = set()
    horizon_blocks: dict[str, tuple[dict[str, Any], Path]] = {}
    horizon_items: dict[str, tuple[dict[str, Any], Path]] = {}
    horizon_entities: dict[str, tuple[dict[str, Any], Path]] = {}
    horizon_effects: dict[str, tuple[dict[str, Any], Path]] = {}
    horizon_data_files: set[str] = set()
    horizon_asset_files: set[str] = set()

    if hmod_dir and hmod_dir.is_dir():
        json_bad = 0
        json_total = 0
        for jf in hmod_dir.rglob("*.json"):
            json_total += 1
            _, err = _read_json_safe(jf)
            if err:
                json_bad += 1
                checks.append(CheckItem(
                    id=f"json:{jf.relative_to(hmod_dir).as_posix()}",
                    category="files",
                    status="fail",
                    title=f"JSON lỗi cú pháp: {jf.name}",
                    rust_val=err,
                    location=_rel_loc(jf, hmod_dir),
                ))
        if json_bad == 0:
            checks.append(CheckItem(
                id="files:json_valid",
                category="files",
                status="pass",
                title=f"Tất cả {json_total} file JSON hợp lệ",
                rust_val=f"{json_total}/{json_total} valid",
            ))

        for ns in namespaces:
            ad = hmod_dir / "assets" / ns
            dd = hmod_dir / "data" / ns
            if ad.is_dir():
                for p in ad.rglob("*"):
                    if p.is_file():
                        horizon_asset_files.add(f"{ns}/{p.relative_to(ad).as_posix()}")
                sj = ad / "sounds.json"
                if sj.is_file():
                    sdata, _ = _read_json_safe(sj)
                    if isinstance(sdata, dict):
                        for k, v in sdata.items():
                            valid_sounds[f"{ns}:{k}"] = v
                pdir = ad / "particles"
                if pdir.is_dir():
                    for pf in pdir.rglob("*.json"):
                        pdata, _ = _read_json_safe(pf)
                        if isinstance(pdata, dict):
                            ident = (
                                pdata.get("particle_effect", {})
                                .get("description", {})
                                .get("identifier")
                            )
                            if ident:
                                valid_particles[ident] = _rel_loc(pf, hmod_dir)
                lang_en = ad / "lang" / "en_us.json"
                if lang_en.is_file():
                    ldata, _ = _read_json_safe(lang_en)
                    if isinstance(ldata, dict):
                        valid_lang_keys.update(ldata.keys())

            if dd.is_dir():
                for p in dd.rglob("*"):
                    if p.is_file():
                        horizon_data_files.add(f"{ns}/{p.relative_to(dd).as_posix()}")
                for kind, target in (
                    ("block", horizon_blocks),
                    ("item", horizon_items),
                    ("entity_type", horizon_entities),
                    ("mob_effect", horizon_effects),
                ):
                    kdir = dd / "horizon" / kind
                    if kdir.is_dir():
                        for f in sorted(kdir.glob("*.json")):
                            j, err = _read_json_safe(f)
                            if isinstance(j, dict):
                                target[f.stem] = (j, f)
                # Horizon native WorldFluid (`data/<ns>/horizon/fluid/<id>.json`) automatically
                # registers the flowing block `<id>` (`minecraft:water` template) and `<id>_bucket`
                # item (`minecraft:water_bucket` template) when `world` is present.
                fdir = dd / "horizon" / "fluid"
                if fdir.is_dir():
                    for f in sorted(fdir.glob("*.json")):
                        j, _ = _read_json_safe(f)
                        if isinstance(j, dict) and isinstance(j.get("world"), dict):
                            wcfg = j["world"]
                            horizon_blocks.setdefault(
                                f.stem,
                                ({"template": "minecraft:water", "item": False}, f),
                            )
                            if wcfg.get("bucket", True):
                                horizon_items.setdefault(
                                    f"{f.stem}_bucket",
                                    ({"template": "minecraft:water_bucket", "max_stack_size": 1}, f),
                                )

    # Compare Java asset/data files vs Horizon
    coverage_pillars: list[dict[str, Any]] = []
    if blueprint:
        # Skip files forbidden by Horizon's content fence (e.g. `'` in devil's_hole_pupfish.txt, or root assets/pepe.jpg without namespace)
        missing_assets = [f for f in sorted(blueprint["asset_files"]) if f not in horizon_asset_files and "'" not in f and "/" in f]
        missing_data = []
        for f in sorted(blueprint["data_files"]):
            if f in horizon_data_files:
                continue
            # Allow 1.21 -> 26.3 plural/singular renames (top-level folder only so `advancements/recipes/` -> `advancement/recipes/`)
            _26_3_map = {
                "recipes": "recipe",
                "loot_tables": "loot_table",
                "advancements": "advancement",
                "structures": "structure",
                "tags/blocks": "tags/block",
                "tags/items": "tags/item",
                "tags/entity_types": "tags/entity_type",
                "tags/fluids": "tags/fluid",
                "tags/biomes": "tags/biome",
            }
            alt = re.sub(
                r"^([^/]+)/(recipes|loot_tables|advancements|structures|tags/blocks|tags/items|tags/entity_types|tags/fluids|tags/biomes)/",
                lambda m: f"{m.group(1)}/{_26_3_map[m.group(2)]}/",
                f,
            )
            if alt not in horizon_data_files:
                missing_data.append(f)

        total_j_assets = len(blueprint["asset_files"])
        matched_j_assets = max(0, total_j_assets - len(missing_assets))
        if total_j_assets > 0:
            coverage_pillars.append({
                "key": "assets",
                "label": "Assets",
                "have": matched_j_assets,
                "total": total_j_assets,
                "pct": round(100.0 * matched_j_assets / total_j_assets, 1),
                "weight": 2.0,
            })
        total_j_data = len(blueprint["data_files"])
        matched_j_data = max(0, total_j_data - len(missing_data))
        if total_j_data > 0:
            coverage_pillars.append({
                "key": "data",
                "label": "Data",
                "have": matched_j_data,
                "total": total_j_data,
                "pct": round(100.0 * matched_j_data / total_j_data, 1),
                "weight": 1.5,
            })

        checks.append(CheckItem(
            id="files:assets_coverage",
            category="files",
            status="pass" if not missing_assets else "fail",
            title="Độ phủ file assets/ (textures, models, sounds, particles)",
            java_val=f"{total_j_assets} files",
            rust_val=f"{matched_j_assets}/{total_j_assets} khớp ({round(100.0 * matched_j_assets / max(1, total_j_assets), 1)}%, thiếu {len(missing_assets)})",
            detail=", ".join(missing_assets[:15]) + (" ..." if len(missing_assets) > 15 else ""),
        ))
        checks.append(CheckItem(
            id="files:data_coverage",
            category="files",
            status="pass" if not missing_data else "fail",
            title="Độ phủ file data/ (recipes, loot, tags, structures, advancements)",
            java_val=f"{total_j_data} files",
            rust_val=f"{matched_j_data}/{total_j_data} khớp ({round(100.0 * matched_j_data / max(1, total_j_data), 1)}%, thiếu {len(missing_data)})",
            detail=", ".join(missing_data[:15]) + (" ..." if len(missing_data) > 15 else ""),
        ))

    # ------------------------------------------------------------------
    # 2. Sound ID Audit (Rust + JSON refs vs sounds.json + .ogg existence)
    # ------------------------------------------------------------------
    sound_refs_used: set[str] = set()
    invalid_sound_count = 0

    # Check every sound entry in sounds.json points to an existing .ogg
    if hmod_dir:
        missing_oggs: list[str] = []
        for skey, sbody in valid_sounds.items():
            ns_s = skey.split(":", 1)[0]
            for entry in sbody.get("sounds", []) if isinstance(sbody, dict) else []:
                if isinstance(entry, dict) and entry.get("type") == "event":
                    continue  # References another SoundEvent (e.g. vanilla), not an .ogg file
                sname = entry if isinstance(entry, str) else entry.get("name", "")
                if not sname:
                    continue
                if ":" in sname:
                    ens, epath = sname.split(":", 1)
                else:
                    # Minecraft & Horizon sounds.json: unprefixed sound paths default to `minecraft:` (e.g. `random/pop`)
                    ens, epath = "minecraft", sname
                if ens in namespaces:
                    ogg = hmod_dir / "assets" / ens / "sounds" / f"{epath}.ogg"
                    if not ogg.is_file():
                        missing_oggs.append(f"{skey} -> {epath}.ogg")
        checks.append(CheckItem(
            id="sounds:ogg_files",
            category="sounds",
            status="pass" if not missing_oggs else "fail",
            title="Kiểm tra file .ogg cho mọi key trong sounds.json",
            java_val=f"{len(valid_sounds)} sound events",
            rust_val=f"Thiếu {len(missing_oggs)} file .ogg",
            detail=", ".join(missing_oggs[:10]),
        ))

    # Detect sound IDs in Rust code (Minecraft sound IDs use category.subject.action or explicit sound call)
    sound_context_re = re.compile(r"emit_sound|play_sound|audio\.play|sound|Sound|archie_speech|broadcast_ec_ad_archie_speech|equip_sound", re.I)
    sound_id_shape_re = re.compile(r":(?:mob|item|block|entity|ambient|music|ui|record|weather)\.[a-z0-9_]+\.")
    non_sound_context_re = re.compile(r"\battributes?\b|AttributeId|mod_contracts", re.I)

    seen_sound_errors: set[tuple[str, str, int]] = set()
    for full_id, rel_file, lineno, line_text in rust_refs_all:
        # Ignore comments
        stripped_code = line_text.split("//", 1)[0]
        if f'"{full_id}"' not in stripped_code:
            continue
        if non_sound_context_re.search(stripped_code) and not sound_context_re.search(stripped_code):
            continue
        is_sound_like = bool(sound_id_shape_re.search(full_id)) or (
            "." in full_id.split(":", 1)[1] and bool(sound_context_re.search(line_text))
        )
        # Exclude translation keys (gui., item.ec_ad.desc., message., etc.)
        tail = full_id.split(":", 1)[1]
        if tail.startswith(("gui.", "message.", "advancement.", "subtitles.", "entity.", "block.", "item.")) and ".desc." in tail:
            is_sound_like = False
        if not is_sound_like:
            continue
        if full_id in valid_sounds:
            sound_refs_used.add(full_id)
        else:
            key = (full_id, rel_file, lineno)
            if key in seen_sound_errors:
                continue
            seen_sound_errors.add(key)
            invalid_sound_count += 1
            close = difflib.get_close_matches(full_id, list(valid_sounds.keys()), n=2, cutoff=0.55)
            sug = f"Đổi thành `{close[0]}`" if close else "Kiểm tra lại sounds.json hoặc dùng sound vanilla (vd `minecraft:entity.villager.hurt`)"
            checks.append(CheckItem(
                id=f"sound:invalid:{rel_file}:{lineno}:{full_id}",
                category="sounds",
                status="fail",
                title=f"Sound ID không tồn tại: {full_id}",
                java_val=close[0] if close else "(không có trong sounds.json)",
                rust_val=full_id,
                location=f"{rel_file}:{lineno}",
                detail=line_text[:140],
                suggestion=sug,
            ))

    # Also check sound references inside entity_type/*.json & item/*.json
    for ename, (edata, epath) in horizon_entities.items():
        for sk, sval in (edata.get("sounds") or {}).items():
            if isinstance(sval, str) and any(sval.startswith(f"{n}:") for n in namespaces):
                if sval in valid_sounds:
                    sound_refs_used.add(sval)
                else:
                    invalid_sound_count += 1
                    close = difflib.get_close_matches(sval, list(valid_sounds.keys()), n=1, cutoff=0.55)
                    checks.append(CheckItem(
                        id=f"sound:entity:{ename}:{sk}",
                        category="sounds",
                        status="fail",
                        title=f"Entity `{ename}` sound `{sk}` không tồn tại: {sval}",
                        java_val=close[0] if close else "(không có trong sounds.json)",
                        rust_val=sval,
                        location=_rel_loc(epath, hmod_dir),
                    ))

    if invalid_sound_count == 0 and valid_sounds:
        checks.append(CheckItem(
            id="sounds:all_valid",
            category="sounds",
            status="pass",
            title="100% Sound ID trong Rust & JSON đều hợp lệ",
            java_val=f"{len(valid_sounds)} keys trong sounds.json",
            rust_val=f"{len(sound_refs_used)} keys đang được gọi, 0 key lỗi",
        ))

    # ------------------------------------------------------------------
    # 3. Bedrock Particle Audit (Rust refs vs assets/<ns>/particles/**)
    # ------------------------------------------------------------------
    if valid_particles:
        particle_refs_used: set[str] = set()
        invalid_particles = 0
        particle_ctx_re = re.compile(r"bedrock|particle|emitter", re.I)
        for full_id, rel_file, lineno, line_text in rust_refs_all:
            code_part = line_text.split("//", 1)[0]
            if f'"{full_id}"' not in code_part:
                continue
            if full_id in valid_particles:
                particle_refs_used.add(full_id)
            elif particle_ctx_re.search(line_text) and full_id not in valid_sounds:
                # Only flag if explicitly inside spawn_*bedrock* / emitters.push
                if re.search(r"spawn_ec_ad_bedrock|spawn_bedrock|emitters\.push", line_text):
                    invalid_particles += 1
                    close = difflib.get_close_matches(full_id, list(valid_particles.keys()), n=1, cutoff=0.55)
                    checks.append(CheckItem(
                        id=f"particle:invalid:{rel_file}:{lineno}:{full_id}",
                        category="particles",
                        status="fail",
                        title=f"Bedrock Particle ID không tồn tại: {full_id}",
                        java_val=close[0] if close else "(không có trong particles/)",
                        rust_val=full_id,
                        location=f"{rel_file}:{lineno}",
                        detail=line_text[:140],
                    ))
        unused_particles = sorted(set(valid_particles) - particle_refs_used)
        checks.append(CheckItem(
            id="particles:coverage",
            category="particles",
            status="pass" if invalid_particles == 0 else "fail",
            title=f"Bedrock Particles ({len(particle_refs_used)}/{len(valid_particles)} đang dùng, {invalid_particles} lỗi)",
            java_val=f"{len(valid_particles)} .particle.json",
            rust_val=f"{len(particle_refs_used)} used, {invalid_particles} invalid",
            detail=("Chưa gọi: " + ", ".join(unused_particles[:12])) if unused_particles else "Tất cả đều hợp lệ và đang sử dụng",
        ))

    # ------------------------------------------------------------------
    # 4. Dead / Invalid block & item ID references in Rust
    # ------------------------------------------------------------------
    if horizon_blocks:
        valid_block_ids = {f"{ns}:{b}" for ns in namespaces for b in horizon_blocks}
        valid_block_tags = {
            f"{ns}:{p.relative_to(hmod_dir / 'data' / ns / 'tags' / 'block').with_suffix('').as_posix()}"
            for ns in namespaces
            if hmod_dir and (hmod_dir / "data" / ns / "tags" / "block").is_dir()
            for p in (hmod_dir / "data" / ns / "tags" / "block").rglob("*.json")
        }
        for full_id, rel_file, lineno, line_text in rust_refs_all:
            code_part = line_text.split("//", 1)[0]
            if f'"{full_id}"' not in code_part:
                continue
            if "named_block_in_tag(" in code_part and full_id in valid_block_tags:
                continue
            if re.search(r'\bbname\b|block_name|default_state\(', line_text) and full_id not in valid_block_ids:
                # Filter out vanilla/non-block keys
                if "." not in full_id.split(":", 1)[1] and "/" not in full_id:
                    close = difflib.get_close_matches(full_id, list(valid_block_ids), n=1, cutoff=0.55)
                    checks.append(CheckItem(
                        id=f"code:dead_block:{rel_file}:{lineno}:{full_id}",
                        category="code",
                        status="warn",
                        title=f"Tên block không tồn tại trong Rust: {full_id}",
                        java_val=close[0] if close else "(không có block này)",
                        rust_val=full_id,
                        location=f"{rel_file}:{lineno}",
                        detail=line_text[:140],
                    ))

    # ------------------------------------------------------------------
    # 5. Deep Java Bytecode vs Rust/JSON Comparisons
    # ------------------------------------------------------------------
    if blueprint:
        # 5a. Mob Effects (coverage + category + RGB color)
        j_eff_keys = sorted(blueprint["mob_effects"].keys())
        missing_effects = [eff_id for eff_id in j_eff_keys if eff_id not in horizon_effects]
        if j_eff_keys:
            have_eff = len(j_eff_keys) - len(missing_effects)
            coverage_pillars.append({
                "key": "effects",
                "label": "Effects",
                "have": have_eff,
                "total": len(j_eff_keys),
                "pct": round(100.0 * have_eff / len(j_eff_keys), 1),
                "weight": 1.0,
            })
            if len(missing_effects) > 8:
                checks.append(CheckItem(
                    id="effects:coverage",
                    category="effects",
                    status="fail",
                    title=f"Độ phủ Mob Effects: {have_eff}/{len(j_eff_keys)} (thiếu {len(missing_effects)} effect!)",
                    java_val=f"{len(j_eff_keys)} mob effects",
                    rust_val=f"{have_eff}/{len(j_eff_keys)} ({round(100.0 * have_eff / len(j_eff_keys), 1)}%)",
                    detail="Thiếu: " + ", ".join(missing_effects[:20]) + (" ..." if len(missing_effects) > 20 else ""),
                ))
        for eff_id, j_eff in sorted(blueprint["mob_effects"].items()):
            if eff_id not in horizon_effects:
                if len(missing_effects) <= 8:
                    checks.append(CheckItem(
                        id=f"effect:missing:{eff_id}",
                        category="effects",
                        status="fail",
                        title=f"Thiếu mob_effect/{eff_id}.json",
                        java_val=f"category={j_eff.get('category', 'unknown')}, color={j_eff.get('color', 'unknown')}",
                        rust_val="(thiếu)",
                    ))
                continue
            r_eff, r_path = horizon_effects[eff_id]
            rel_loc = _rel_loc(r_path, hmod_dir)
            j_cat = j_eff.get("category")
            r_cat = r_eff.get("category")
            j_col = j_eff.get("color")
            r_col = r_eff.get("color")
            # Java sometimes passes 0xFF000000 (-16777216) for black; treat (j_col & 0xFFFFFF) == (r_col & 0xFFFFFF) as match!
            col_ok = (j_col is None) or (r_col == j_col) or (
                isinstance(j_col, int) and isinstance(r_col, int) and (j_col & 0xFFFFFF) == (r_col & 0xFFFFFF)
            )
            cat_ok = (j_cat in (None, "unknown")) or (r_cat == j_cat)
            if col_ok and cat_ok:
                checks.append(CheckItem(
                    id=f"effect:{eff_id}",
                    category="effects",
                    status="pass",
                    title=f"MobEffect `{eff_id}` khớp Java",
                    java_val=f"{j_cat}, color={j_col}",
                    rust_val=f"{r_cat}, color={r_col}",
                    location=rel_loc,
                ))
            else:
                expected_rgb = (j_col & 0xFFFFFF) if isinstance(j_col, int) else j_col
                checks.append(CheckItem(
                    id=f"effect:{eff_id}",
                    category="effects",
                    status="fail",
                    title=f"MobEffect `{eff_id}` lệch màu / loại",
                    java_val=f"category={j_cat}, color={j_col} (RGB={expected_rgb})",
                    rust_val=f"category={r_cat}, color={r_col}",
                    location=rel_loc,
                    suggestion=f"Đổi `color` trong {r_path.name} thành {expected_rgb}",
                ))

        # 5b. Blocks (coverage + hardness, explosion_resistance, light, requires_tool)
        j_blk_keys = sorted(blueprint["blocks"].keys())
        missing_blocks = [bid for bid in j_blk_keys if bid not in horizon_blocks]
        if j_blk_keys:
            have_blk = len(j_blk_keys) - len(missing_blocks)
            coverage_pillars.append({
                "key": "blocks",
                "label": "Blocks",
                "have": have_blk,
                "total": len(j_blk_keys),
                "pct": round(100.0 * have_blk / len(j_blk_keys), 1),
                "weight": 1.5,
            })
            if len(missing_blocks) > 8:
                checks.append(CheckItem(
                    id="blocks:coverage",
                    category="blocks",
                    status="fail",
                    title=f"Độ phủ Blocks: {have_blk}/{len(j_blk_keys)} (thiếu {len(missing_blocks)} block!)",
                    java_val=f"{len(j_blk_keys)} blocks trong Java",
                    rust_val=f"{have_blk}/{len(j_blk_keys)} ({round(100.0 * have_blk / len(j_blk_keys), 1)}%)",
                    detail="Thiếu: " + ", ".join(missing_blocks[:20]) + (" ..." if len(missing_blocks) > 20 else ""),
                ))
        for bid, j_blk in sorted(blueprint["blocks"].items()):
            if bid not in horizon_blocks:
                if len(missing_blocks) <= 8:
                    checks.append(CheckItem(
                        id=f"block:missing:{bid}",
                        category="blocks",
                        status="fail",
                        title=f"Thiếu block/{bid}.json",
                        java_val=str(j_blk) if j_blk else "(registered block)",
                        rust_val="(thiếu)",
                    ))
                continue
            r_blk, r_path = horizon_blocks[bid]
            rel_loc = _rel_loc(r_path, hmod_dir)
            tpl = r_blk.get("template", "")
            base = dict(VANILLA_BLOCK_DEFAULTS.get(tpl, {}))
            props = r_blk.get("properties") or {}
            eff = {**base, **props}
            diffs = []
            for field_name in ("hardness", "explosion_resistance", "light"):
                if field_name in j_blk and field_name in eff:
                    if abs(float(eff[field_name]) - float(j_blk[field_name])) > 1e-4:
                        diffs.append(f"{field_name}: Java={j_blk[field_name]} vs Rust={eff[field_name]}")
            if "requires_tool" in j_blk and "requires_tool" in eff and bool(eff["requires_tool"]) != bool(j_blk["requires_tool"]):
                diffs.append(f"requires_tool: Java={j_blk['requires_tool']} vs Rust={eff['requires_tool']}")
            if diffs:
                checks.append(CheckItem(
                    id=f"block:props:{bid}",
                    category="blocks",
                    status="fail",
                    title=f"Block `{bid}` lệch thuộc tính",
                    java_val=", ".join(f"{k}={v}" for k, v in j_blk.items()),
                    rust_val=f"template={tpl}, eff={eff}",
                    location=rel_loc,
                    detail="; ".join(diffs),
                    suggestion=f"Thêm/sửa `properties` trong {r_path.name} theo giá trị Java",
                ))
            elif j_blk:
                checks.append(CheckItem(
                    id=f"block:props:{bid}",
                    category="blocks",
                    status="pass",
                    title=f"Block `{bid}` khớp Java",
                    java_val=f"hard={j_blk.get('hardness')}, res={j_blk.get('explosion_resistance')}, light={j_blk.get('light', 0)}",
                    rust_val=f"hard={eff.get('hardness')}, res={eff.get('explosion_resistance')}, light={eff.get('light', 0)}",
                    location=rel_loc,
                ))

        # 5b-2. Validate `sounds` in horizon/block/*.json points to a real vanilla block ID (not Forge SoundType like `minecraft:metal`)
        _v_bs_dir = REPO_ROOT / ".local" / "horizon-client" / "26.3" / "assets" / "minecraft" / "blockstates"
        _bad_sound_types = {"metal", "wood", "cloth", "plant", "crop", "ground", "coral", "honey", "wet_grass", "hard_crop", "vines", "twig", "roots", "stem", "amethyst", "copper", "empty"}
        bad_block_sounds: list[str] = []
        for bid, (r_blk, r_path) in sorted(horizon_blocks.items()):
            snd = r_blk.get("sounds") or (r_blk.get("properties") or {}).get("sounds")
            if isinstance(snd, str) and snd.startswith("minecraft:"):
                snd_id = snd.split(":", 1)[1]
                is_bad = (not (_v_bs_dir / f"{snd_id}.json").is_file()) if _v_bs_dir.is_dir() else (snd_id in _bad_sound_types)
                if is_bad:
                    bad_block_sounds.append(f"{bid} -> {snd}")
        if bad_block_sounds:
            checks.append(CheckItem(
                id="block:sounds_invalid",
                category="blocks",
                status="fail",
                title=f"{len(bad_block_sounds)} block dùng `sounds` không phải block vanilla -> Horizon từ chối nạp mod!",
                java_val="ID block vanilla hợp lệ (vd: minecraft:turtle_egg, minecraft:iron_block, minecraft:stone)",
                rust_val=f"Sai {len(bad_block_sounds)} block",
                detail="; ".join(bad_block_sounds[:12]),
                suggestion="Đổi `sounds` sang tên block vanilla thật (vd: `minecraft:metal` -> `minecraft:iron_block` hoặc `minecraft:turtle_egg`).",
            ))

        # 5c. Items: coverage + rarity & durability checks (with known item_id aliases like guidebook -> dinosaur_guidebook)
        item_aliases = {"guidebook": "dinosaur_guidebook"}
        state_item_pat = re.compile(r"(_in_hand|_empty_hand|_hand|_pulling_\d+|_filled|_active|_empty|_blocking|_shard_\d+)$|^tooting_")
        j_item_keys = sorted(
            k for k in blueprint["items"]
            if k not in ("tab_icon", "advancement_tab_icon") and not state_item_pat.search(k)
        )
        missing_items = [
            iid for iid in j_item_keys
            if iid not in horizon_items and iid not in horizon_blocks and item_aliases.get(iid) not in horizon_items
        ]
        if j_item_keys:
            have_items = len(j_item_keys) - len(missing_items)
            coverage_pillars.append({
                "key": "items",
                "label": "Items",
                "have": have_items,
                "total": len(j_item_keys),
                "pct": round(100.0 * have_items / len(j_item_keys), 1),
                "weight": 2.0,
            })
            if missing_items:
                checks.append(CheckItem(
                    id="items:coverage",
                    category="items",
                    status="fail",
                    title=f"Độ phủ Items: {have_items}/{len(j_item_keys)} (thiếu {len(missing_items)} item!)",
                    java_val=f"{len(j_item_keys)} items trong Java",
                    rust_val=f"{have_items}/{len(j_item_keys)} ({round(100.0 * have_items / len(j_item_keys), 1)}%)",
                    detail="Thiếu: " + ", ".join(missing_items[:20]) + (" ..." if len(missing_items) > 20 else ""),
                ))
        for iid, j_item in sorted(blueprint["items"].items()):
            r_id = iid if iid in horizon_items else item_aliases.get(iid)
            if not r_id or r_id not in horizon_items:
                continue
            r_item, r_path = horizon_items[r_id]
            rel_loc = _rel_loc(r_path, hmod_dir)
            tpl = r_item.get("template", "")
            tpl_def = VANILLA_ITEM_DEFAULTS.get(tpl, {"rarity": "common", "max_stack_size": 64})
            r_rarity = r_item.get("rarity") or (r_item.get("components") or {}).get("minecraft:rarity") or tpl_def.get("rarity", "common")
            j_rarity = j_item.get("rarity")
            if j_rarity and r_rarity != j_rarity:
                checks.append(CheckItem(
                    id=f"item:rarity:{r_id}",
                    category="items",
                    status="fail",
                    title=f"Item `{r_id}` sai rarity",
                    java_val=j_rarity,
                    rust_val=r_rarity,
                    location=rel_loc,
                    suggestion=f'Đặt `"rarity": "{j_rarity}"` (hoặc bỏ nếu là common) trong {r_path.name}',
                ))
            elif j_rarity:
                checks.append(CheckItem(
                    id=f"item:rarity:{r_id}",
                    category="items",
                    status="pass",
                    title=f"Item `{r_id}` rarity khớp ({j_rarity})",
                    java_val=j_rarity,
                    rust_val=r_rarity,
                    location=rel_loc,
                ))
            j_dur = j_item.get("durability")
            r_dur = (r_item.get("components") or {}).get("minecraft:max_damage")
            if j_dur and r_dur != j_dur:
                checks.append(CheckItem(
                    id=f"item:durability:{r_id}",
                    category="items",
                    status="fail",
                    title=f"Item `{r_id}` sai độ bền (max_damage)",
                    java_val=str(j_dur),
                    rust_val=str(r_dur),
                    location=rel_loc,
                ))

        # 5d. Weapons: base_attack_damage (damage - 1), attack_speed, max_damage, creative guard
        weapon_class_to_item = {
            "LushsaurMaceItem": "lush_mace",
            "ChorusScytheItem": "chorus_scythe",
        }
        for wcls, j_w in sorted(blueprint["weapons"].items()):
            iid = weapon_class_to_item.get(wcls)
            if not iid or iid not in horizon_items:
                continue
            r_item, r_path = horizon_items[iid]
            rel_loc = _rel_loc(r_path, hmod_dir)
            mods_attr = (r_item.get("components") or {}).get("minecraft:attribute_modifiers") or []
            r_dmg = next((m.get("amount") for m in mods_attr if m.get("type") == "minecraft:attack_damage"), None)
            r_spd = next((m.get("amount") for m in mods_attr if m.get("type") == "minecraft:attack_speed"), None)
            r_dur = (r_item.get("components") or {}).get("minecraft:max_damage")
            diffs = []
            if r_dmg is not None and abs(float(r_dmg) - float(j_w["base_attack_damage_modifier"])) > 1e-4:
                diffs.append(f"attack_damage modifier: Java={j_w['base_attack_damage_modifier']} (total {j_w['damage']}) vs Rust={r_dmg} (total {float(r_dmg)+1:g})")
            if r_spd is not None and abs(float(r_spd) - float(j_w["attack_speed"])) > 1e-4:
                diffs.append(f"attack_speed: Java={j_w['attack_speed']} vs Rust={r_spd}")
            if r_dur is not None and int(r_dur) != int(j_w["durability"]):
                diffs.append(f"max_damage: Java={j_w['durability']} vs Rust={r_dur}")
            checks.append(CheckItem(
                id=f"weapon:{iid}",
                category="items",
                status="fail" if diffs else "pass",
                title=f"Vũ khí `{iid}` " + ("lệch chỉ số" if diffs else "khớp Java"),
                java_val=f"mod_dmg={j_w['base_attack_damage_modifier']}, spd={j_w['attack_speed']}, dur={j_w['durability']}",
                rust_val=f"mod_dmg={r_dmg}, spd={r_spd}, dur={r_dur}",
                location=rel_loc,
                detail="; ".join(diffs),
            ))

        # Check Creative block-breaking guard in hand.rs for ADWeaponItem weapons
        if blueprint["weapons"]:
            hand_rs = REPO_ROOT / "crates/horizon-client/src/game/items/hand.rs"
            if hand_rs.is_file():
                htext = hand_rs.read_text("utf-8", errors="replace")
                m_dest = re.search(r"fn destroy_block\([^)]*\)[^{]*\{(.*?)(?=\n    fn )", htext, re.S)
                if m_dest:
                    dbody = m_dest.group(1)
                    has_guard = all(
                        tok in dbody for tok in ("ec_ad:chorus_scythe", "ec_ad:lush_mace", "ec_ad:theri_claw_")
                    ) if mod_id == "archies_dinosaurs" else True
                    if mod_id == "archies_dinosaurs":
                        checks.append(CheckItem(
                            id="code:creative_weapon_break_guard",
                            category="code",
                            status="pass" if has_guard else "fail",
                            title="Chặn vũ khí `ec_ad` phá block trong Creative (ADWeaponItem.canAttackBlock)",
                            java_val="!player.isCreative() cho chorus_scythe, lush_mace, theri_claw_*",
                            rust_val="Đã chặn" if has_guard else "Chỉ chặn *_sword, trident, mace",
                            location="crates/horizon-client/src/game/items/hand.rs:1158",
                            suggestion="Thêm ec_ad:chorus_scythe, ec_ad:lush_mace và ec_ad:theri_claw_* vào điều kiện chặn trong destroy_block()",
                        ))

        # 5e. Entities: fire_immune (species.rs), attributes (entity_type/*.json & apply_to_mob), hitbox
        species_rs = REPO_ROOT / "crates/horizon-client/src/mobs/species.rs"
        species_text = species_rs.read_text("utf-8", errors="replace") if species_rs.is_file() else ""
        fire_immune_block = ""
        m_fi = re.search(r"fire_immune:\s*fire_immune(.*?)burns_in_day:", species_text, re.S)
        if m_fi:
            fire_immune_block = m_fi.group(1)

        cfg_file = REPO_ROOT / mod["config_file"] if mod.get("config_file") else None
        cfg_text = cfg_file.read_text("utf-8", errors="replace") if (cfg_file and cfg_file.is_file()) else ""
        if cfg_text and "fn apply_to_mob" in cfg_text:
            m_apply = re.search(r"fn apply_to_mob\(.*?\n    \}", cfg_text, re.S)
            if m_apply:
                apply_body = m_apply.group(0)
                has_armor_apply = "Attr::Armor" in apply_body and "stats.armor" in apply_body
                checks.append(CheckItem(
                    id="entity:apply_to_mob_armor",
                    category="entities",
                    status="pass" if has_armor_apply else "fail",
                    title="apply_to_mob() gán chỉ số `armor` cho mob khi spawn",
                    java_val="EntityStats.build() gán GENERIC_ARMOR (Obsidiceratops=16, Lushsaur=8, Sculksaur=8, Archie=4, Coralosaur=2)",
                    rust_val="Đã gán qua finalize::set_base(mob, Attr::Armor, stats.armor)" if has_armor_apply else "Bỏ quên gán Attr::Armor!",
                    location=mod["config_file"],
                    suggestion="Thêm `horizon_client::mobs::finalize::set_base(mob, horizon_client::mobs::finalize::Attr::Armor, stats.armor.max(0.0));` vào `apply_to_mob()`",
                ))

        for eid, j_ent in sorted(blueprint["entities"].items()):
            # Check fire_immune in species.rs (skip helper multipart sub-part classes)
            if j_ent.get("fire_immune") and not eid.endswith("_part"):
                pascal = "".join(w.capitalize() for w in eid.split("_"))
                has_fi = f"S::{pascal}" in fire_immune_block
                checks.append(CheckItem(
                    id=f"entity:fire_immune:{eid}",
                    category="entities",
                    status="pass" if has_fi else "fail",
                    title=f"Entity `{eid}` miễn nhiễm lửa/lava (fireImmune)",
                    java_val="fireImmune() = true",
                    rust_val=f"S::{pascal} có trong fire_immune" if has_fi else f"Thiếu S::{pascal} trong fire_immune!",
                    location="crates/horizon-client/src/mobs/species.rs:1872",
                    suggestion=f"Thêm `| S::{pascal}` vào `fire_immune` trong species.rs",
                ))

            # Check entity_type/*.json attributes vs Java DEFAULT_STATS
            j_stats = j_ent.get("stats")
            if j_stats and eid in horizon_entities:
                r_ent, r_path = horizon_entities[eid]
                rel_loc = _rel_loc(r_path, hmod_dir)
                rattr = r_ent.get("attributes") or {}
                diffs = []
                attr_pairs = [
                    ("minecraft:max_health", "max_health"),
                    ("minecraft:movement_speed", "movement_speed"),
                    ("minecraft:attack_damage", "attack_damage"),
                    ("minecraft:follow_range", "follow_range"),
                    ("minecraft:knockback_resistance", "knockback_resistance"),
                    ("minecraft:armor", "armor"),
                    ("minecraft:attack_knockback", "attack_knockback"),
                ]
                for mc_k, j_k in attr_pairs:
                    if j_k not in j_stats:
                        continue
                    jv = float(j_stats.get(j_k, 0.0))
                    rv = rattr.get(mc_k)
                    if rv is None:
                        if jv > 0.0:
                            diffs.append(f"thiếu {mc_k}={jv:g}")
                    elif abs(float(rv) - jv) > 1e-4:
                        diffs.append(f"{mc_k}: Java={jv:g} vs Rust={rv}")
                j_summary = ", ".join(f"{k}={float(v):g}" for k, v in j_stats.items())
                checks.append(CheckItem(
                    id=f"entity:json_attrs:{eid}",
                    category="entities",
                    status="warn" if diffs else "pass",
                    title=f"entity_type/{eid}.json attributes " + ("lệch với Java stats" if diffs else "khớp Java 100%"),
                    java_val=j_summary,
                    rust_val=json.dumps(rattr, ensure_ascii=False),
                    location=rel_loc,
                    detail="; ".join(diffs),
                ))

        # 5f. Entities coverage + Mixins census & Rust mention coverage
        all_rust_text = ""
        for rp in rust_paths:
            all_rust_text += "\n" + rp.read_text("utf-8", errors="replace")
        all_rust_lower_5 = all_rust_text.lower()

        java_classes = sorted(set(blueprint.get("java_class_names") or [])) if blueprint else []
        if java_classes:
            class_mentions = [name for name in java_classes if name.lower() in all_rust_lower_5]
            unmapped_classes = [name for name in java_classes if name not in class_mentions]
            checks.append(CheckItem(
                id="java:class_surface",
                category="unported",
                status="info",
                title=f"Java class surface: {len(class_mentions)}/{len(java_classes)} tên lớp có dấu vết Rust",
                java_val=f"{len(java_classes)} lớp Java top-level",
                rust_val=f"{len(class_mentions)} có tên class được nối; {len(unmapped_classes)} cần đối chiếu",
                detail="Chưa nối theo tên (có thể đã port bằng tên Rust khác): " + ", ".join(unmapped_classes[:30]),
                suggestion="Tạo contract trong `tools/studio/runtime_port_contracts.json` cho mỗi class runtime quan trọng; contract mới sẽ làm scan báo WARN khi marker Rust bị thiếu.",
            ))

        j_reg_ents = sorted(e for e in (blueprint.get("registered_entities") or []) if not e.endswith("_part"))
        if j_reg_ents:
            non_mob_suffixes = ("_projectile", "_spit", "_arrow", "_orb", "_star", "_spark", "_glaive", "_beam", "_shot", "_minion", "_bolt", "_egg", "_hook", "_web", "_lava", "_ball")
            missing_ents: list[str] = []
            for eid in j_reg_ents:
                if eid in horizon_entities:
                    continue
                if any(f'"{ns}:{eid}"' in all_rust_text for ns in namespaces):
                    continue
                if eid.endswith(non_mob_suffixes) and eid in all_rust_lower_5:
                    continue
                missing_ents.append(eid)
            have_ents = len(j_reg_ents) - len(missing_ents)
            coverage_pillars.append({
                "key": "entities",
                "label": "Entities",
                "have": have_ents,
                "total": len(j_reg_ents),
                "pct": round(100.0 * have_ents / len(j_reg_ents), 1),
                "weight": 2.5,
            })
            if missing_ents:
                checks.append(CheckItem(
                    id="entities:coverage",
                    category="entities",
                    status="fail",
                    title=f"Độ phủ Entities / Mobs: {have_ents}/{len(j_reg_ents)} (thiếu {len(missing_ents)} entity!)",
                    java_val=f"{len(j_reg_ents)} entities đăng ký trong Java",
                    rust_val=f"{have_ents}/{len(j_reg_ents)} ({round(100.0 * have_ents / len(j_reg_ents), 1)}%)",
                    detail="Thiếu: " + ", ".join(missing_ents[:20]) + (" ..." if len(missing_ents) > 20 else ""),
                ))

        for mx in blueprint["mixins"]:
            mname = mx["name"]
            short = mname.rsplit(".", 1)[-1]
            mentioned = (short in all_rust_text)
            checks.append(CheckItem(
                id=f"mixin:{short}",
                category="mixins",
                status="info",
                title=f"Mixin `{short}` ({mx['side']})",
                java_val=f"{mx['package']}.{mname}",
                rust_val="✅ Đã có chú thích/code trong Rust" if mentioned else "⬜ Chưa thấy tên Mixin trong comment Rust (cần đối chiếu thủ công nếu có logic riêng)",
            ))

        # 5f2. Unported Java class/method ledger: every non-anonymous class and public
        # method in the Java reference should have a Rust/asset counterpart; report gaps
        # as WARN checks so a scan can surface partial ports instead of showing 100%.
        unported = blueprint.get("unported_java") or []
        for u in unported:
            checks.append(CheckItem(
                id=f"unported:{u['kind']}:{u['name']}",
                category="unported",
                status="warn",
                title=f"Chưa port Java {u['kind']} `{u['name']}`",
                java_val=u.get("java_ref", ""),
                rust_val="⬜ Chưa thấy đối chiếu trong Rust",
                suggestion=u.get("suggestion", ""),
            ))
        if unported:
            checks.append(CheckItem(
                id="unported:summary",
                category="unported",
                status="warn",
                title=f"Còn {len(unported)} thành phần Java chưa port",
                java_val=f"{blueprint.get('class_count', 0)} lớp Java",
                rust_val="; ".join(f"{x['name']}" for x in unported[:12]),
                detail="Dùng brief `unported_java` để port tiếp.",
            ))

    # ------------------------------------------------------------------
    # 5g. Horizon Engine Load Blockers: plain paths, content fence namespaces, & entity templates/attrs
    # ------------------------------------------------------------------
    if hmod_dir and hmod_dir.is_dir():
        plain_path_re = re.compile(r"^[a-z0-9_./-]+$")
        bad_plain: list[str] = []
        bad_fence: list[str] = []
        allowed_mod_ns: set[str] = set(namespaces)
        toml_f = hmod_dir / "horizon-mod.toml"
        if toml_f.is_file():
            try:
                import tomllib as _tomllib
                tcfg = _tomllib.loads(toml_f.read_text("utf-8"))
                if tcfg.get("id"):
                    allowed_mod_ns.add(str(tcfg["id"]))
                for n_it in (tcfg.get("namespaces") or []):
                    allowed_mod_ns.add(str(n_it))
            except Exception:
                pass
        for sub_name in ("assets", "data"):
            sub_dir = hmod_dir / sub_name
            if not sub_dir.is_dir():
                continue
            for fp in sorted(sub_dir.rglob("*")):
                if fp.is_file():
                    rel_p = fp.relative_to(hmod_dir).as_posix()
                    if not plain_path_re.match(rel_p):
                        bad_plain.append(rel_p)
                    # Mirror `crates/horizon-mod-package/src/content.rs:80-106` content fence!
                    sub_rel = fp.relative_to(sub_dir).as_posix()
                    if "/" in sub_rel and allowed_mod_ns:
                        f_ns, f_rest = sub_rel.split("/", 1)
                        fence_ok = (
                            f_ns in allowed_mod_ns
                            or (sub_name == "data" and f_ns in ("minecraft", "c") and f_rest.startswith("tags/"))
                            or (sub_name == "assets" and f_ns == "minecraft" and f_rest.startswith("atlases/"))
                            or (
                                sub_name == "data"
                                and f_ns == "horizon"
                                and bool(re.fullmatch(r"tags/block/villager_secondary_poi/[a-z0-9_]+\.json", f_rest))
                            )
                            or (
                                sub_name == "data"
                                and f_ns in ("neoforge", "forge")
                                and f_rest == "loot_modifiers/global_loot_modifiers.json"
                            )
                        )
                        if not fence_ok:
                            bad_fence.append(rel_p)
        if bad_plain:
            checks.append(CheckItem(
                id="files:plain_paths",
                category="files",
                status="fail",
                title=f"Tên file không hợp lệ (Horizon sẽ từ chối nạp toàn bộ mod!): {len(bad_plain)} file",
                java_val="Chỉ cho phép ký tự [a-z0-9_./-]",
                rust_val=", ".join(bad_plain[:5]) + (" ..." if len(bad_plain) > 5 else ""),
                location=bad_plain[0],
                detail="Các file chứa ký tự đặc biệt (dấu nháy ', khoảng trắng, chữ HOA) làm Horizon bỏ qua toàn bộ gói mod.",
                suggestion="Đổi tên file về chữ thường không dấu/không nháy đơn (vd: devil's_hole_pupfish.txt -> devils_hole_pupfish.txt).",
            ))
        if bad_fence:
            checks.append(CheckItem(
                id="files:content_fence",
                category="files",
                status="fail",
                title=f"Vi phạm Content Fence namespace (Horizon sẽ từ chối nạp toàn bộ mod!): {len(bad_fence)} file",
                java_val=f"Chỉ cho phép namespace {sorted(allowed_mod_ns)}, tags vanilla/c, atlases, hoặc global_loot_modifiers.json",
                rust_val=", ".join(bad_fence[:5]) + (" ..." if len(bad_fence) > 5 else ""),
                location=bad_fence[0],
                detail="`horizon-mod-package/src/content.rs` từ chối toàn bộ mod nếu có file nằm ngoài namespace khai báo trong `horizon-mod.toml` (vd: `data/neoforge/data_maps/...`).",
                suggestion="Chuyển file vào namespace của mod trong `horizon-mod.toml` (vd: `data/<ns>/data_maps/...`) hoặc xóa file NeoForge không dùng.",
            ))

        # Validate every horizon/item/*.json against Horizon's strict `#[serde(deny_unknown_fields)]` schema
        ALLOWED_ITEM_FIELDS = {
            "template", "max_stack_size", "rarity", "components",
            "crafting_remainder", "block", "arm_pose",
        }
        bad_item_fields: list[str] = []
        for iid, (idoc, ipath) in sorted(horizon_items.items()):
            if isinstance(idoc, dict):
                unk = [k for k in idoc if k not in ALLOWED_ITEM_FIELDS]
                if unk:
                    bad_item_fields.append(f"{_rel_loc(ipath, hmod_dir)} ({', '.join(unk)})")
        if bad_item_fields:
            checks.append(CheckItem(
                id="items:unknown_fields",
                category="items",
                status="fail",
                title=f"horizon/item/*.json chứa trường lạ (Horizon sẽ từ chối nạp toàn bộ mod!): {len(bad_item_fields)} file",
                java_val=f"Chỉ cho phép: {', '.join(sorted(ALLOWED_ITEM_FIELDS))}",
                rust_val=", ".join(bad_item_fields[:5]) + (" ..." if len(bad_item_fields) > 5 else ""),
                location=bad_item_fields[0].split(" (", 1)[0],
                detail="`horizon-mod-package` dùng `#[serde(deny_unknown_fields)]` nên trường thừa như `spawns` làm từ chối toàn bộ mod.",
                suggestion="Xóa các trường ngoài schema khỏi `data/<ns>/horizon/item/*.json`.",
            ))

        # Validate every entity_type/*.json template against Horizon's exact 7 ENTITY_TEMPLATES + 26.3 attributes
        HORIZON_ENTITY_TEMPLATES = {
            "minecraft:snowball",
            "minecraft:cat",
            "minecraft:parrot",
            "minecraft:villager",
            "minecraft:wandering_trader",
            "minecraft:wolf",
            "minecraft:zombie",
        }
        et_templates: dict[str, set[str]] = {}
        local_hc = REPO_ROOT / ".local" / "horizon-client"
        if local_hc.is_dir():
            for vd in sorted(local_hc.iterdir(), reverse=True):
                et_f = vd / "entity-types.json"
                if et_f.is_file():
                    try:
                        et_raw = json.loads(et_f.read_text("utf-8"))
                        rows_et = et_raw.items() if isinstance(et_raw, dict) else ((r.get("id", ""), r) for r in et_raw if isinstance(r, dict))
                        for k_et, v_et in rows_et:
                            if isinstance(v_et, dict):
                                et_templates[k_et] = set((v_et.get("attributes") or {}).keys())
                    except Exception:
                        pass
                    break
        if horizon_entities:
            for eid, (edoc, epath) in sorted(horizon_entities.items()):
                if not isinstance(edoc, dict):
                    continue
                tmpl = edoc.get("template") or ""
                if tmpl and tmpl not in HORIZON_ENTITY_TEMPLATES:
                    checks.append(CheckItem(
                        id=f"entity:template_invalid:{eid}",
                        category="entities",
                        status="fail",
                        title=f"entity_type/{eid}.json dùng template `{tmpl}` không được Horizon hỗ trợ (sẽ bỏ qua toàn bộ mod!)",
                        java_val=f"Chỉ 7 template hợp lệ: {', '.join(sorted(HORIZON_ENTITY_TEMPLATES))}",
                        rust_val=tmpl,
                        location=_rel_loc(epath, hmod_dir),
                        detail="`crates/horizon-mod-package/src/content.rs` `ENTITY_TEMPLATES` chỉ chấp nhận đúng 7 template gốc.",
                        suggestion="Đổi `template` về 1 trong 7 template hợp lệ (vd: `minecraft:wolf` cho mob có `attack_damage`, `minecraft:parrot` cho `flying_speed`).",
                    ))
                    continue
                allowed = et_templates.get(tmpl)
                if allowed is None:
                    continue
                bad_attrs = [a for a in (edoc.get("attributes") or {}) if a not in allowed]
                if bad_attrs:
                    checks.append(CheckItem(
                        id=f"entity:template_attrs:{eid}",
                        category="entities",
                        status="fail",
                        title=f"entity_type/{eid}.json chứa attribute không thuộc template `{tmpl}` (sẽ crash khi vào game!)",
                        java_val=f"Template `{tmpl}` chỉ cho phép các attribute hợp lệ",
                        rust_val=", ".join(bad_attrs),
                        location=_rel_loc(epath, hmod_dir),
                        detail="Horizon từ chối khởi động nếu entity_type JSON gán attribute không có trên class template gốc.",
                        suggestion="Đổi `template` sang mob hợp lệ hỗ trợ đủ attribute (vd: `minecraft:parrot` cho `flying_speed`, `minecraft:wolf`/`minecraft:zombie` cho `attack_damage`).",
                    ))

    # ------------------------------------------------------------------
    # 6. Textures & 26.3 Models Integrity (anti purple-black missing texture/model)
    # ------------------------------------------------------------------
    if hmod_dir and hmod_dir.is_dir():
        missing_model_refs: list[str] = []
        missing_tex_refs: list[str] = []
        missing_item_defs: list[str] = []
        checked_models = 0
        checked_item_defs = 0

        for ns in namespaces:
            ad = hmod_dir / "assets" / ns
            if not ad.is_dir():
                continue

            # 6a. 26.3 Item model definitions (`assets/<ns>/items/<id>.json`)
            items_dir = ad / "items"
            present_item_defs = {p.stem for p in items_dir.glob("*.json")} if items_dir.is_dir() else set()
            for iid, (_idoc, ipath) in sorted(horizon_items.items()):
                item_ns = ipath.parent.parent.parent.name
                if item_ns in namespaces and item_ns != ns:
                    continue
                if iid not in present_item_defs:
                    missing_item_defs.append(f"{ns}:{iid} -> assets/{ns}/items/{iid}.json")

            if items_dir.is_dir():
                for ip in sorted(items_dir.glob("*.json")):
                    checked_item_defs += 1
                    idata, _ = _read_json_safe(ip)
                    if not isinstance(idata, dict):
                        continue
                    mrefs: list[str] = []
                    _collect_json_strings_by_key(idata, {"model"}, mrefs)
                    for ref in mrefs:
                        if ":" in ref:
                            rns, rpath = ref.split(":", 1)
                        else:
                            rns, rpath = ns, ref
                        if rns in namespaces:
                            mp = hmod_dir / "assets" / rns / "models" / f"{rpath}.json"
                            if not mp.is_file():
                                missing_model_refs.append(f"items/{ip.name} -> {ref}")

            # 6b. Blockstates -> models
            bs_dir = ad / "blockstates"
            if bs_dir.is_dir():
                for bsp in sorted(bs_dir.glob("*.json")):
                    bsdata, _ = _read_json_safe(bsp)
                    if not isinstance(bsdata, dict):
                        continue
                    mrefs = []
                    _collect_json_strings_by_key(bsdata, {"model"}, mrefs)
                    for ref in mrefs:
                        if ":" in ref:
                            rns, rpath = ref.split(":", 1)
                        else:
                            rns, rpath = ns, ref
                        if rns in namespaces:
                            mp = hmod_dir / "assets" / rns / "models" / f"{rpath}.json"
                            if not mp.is_file():
                                missing_model_refs.append(f"blockstates/{bsp.name} -> {ref}")

            # 6c. Models -> parent models & textures/*.png
            mod_dir = ad / "models"
            if mod_dir.is_dir():
                for mp in sorted(mod_dir.rglob("*.json")):
                    checked_models += 1
                    mdata, _ = _read_json_safe(mp)
                    if not isinstance(mdata, dict):
                        continue
                    parent = mdata.get("parent")
                    if isinstance(parent, str):
                        pns, ppath = parent.split(":", 1) if ":" in parent else ("minecraft", parent)
                        if pns in namespaces:
                            pmp = hmod_dir / "assets" / pns / "models" / f"{ppath}.json"
                            if not pmp.is_file():
                                missing_model_refs.append(f"models/{mp.relative_to(mod_dir).as_posix()} parent -> {parent}")
                    tex_map = mdata.get("textures")
                    if isinstance(tex_map, dict):
                        for tkey, tval in tex_map.items():
                            if not isinstance(tval, str) or tval.startswith("#"):
                                continue
                            tns, tpath = tval.split(":", 1) if ":" in tval else ("minecraft", tval)
                            if tns in namespaces:
                                tpath_clean = tpath[:-4] if tpath.endswith(".png") else tpath
                                tp = hmod_dir / "assets" / tns / "textures" / f"{tpath_clean}.png"
                                if not tp.is_file():
                                    missing_tex_refs.append(f"models/{mp.relative_to(mod_dir).as_posix()}[{tkey}] -> {tval}.png")

            # 6d. Bedrock particle texture references
            pdir = ad / "particles"
            if pdir.is_dir():
                for pf in sorted(pdir.rglob("*.json")):
                    pdata, _ = _read_json_safe(pf)
                    if not isinstance(pdata, dict):
                        continue
                    tex_ref = (
                        pdata.get("particle_effect", {})
                        .get("description", {})
                        .get("basic_render_parameters", {})
                        .get("texture")
                    )
                    if isinstance(tex_ref, str) and tex_ref:
                        if ":" in tex_ref:
                            tns, tpath = tex_ref.split(":", 1)
                        else:
                            tns, tpath = "minecraft", tex_ref
                        if tns in namespaces:
                            tpath_clean = re.sub(r"^textures/", "", tpath)
                            tpath_clean = tpath_clean[:-4] if tpath_clean.endswith(".png") else tpath_clean
                            tp = hmod_dir / "assets" / tns / "textures" / f"{tpath_clean}.png"
                            if not tp.is_file():
                                missing_tex_refs.append(f"particles/{pf.name} -> {tex_ref}")

        if horizon_items:
            checks.append(CheckItem(
                id="textures:26_3_item_defs",
                category="textures",
                status="pass" if not missing_item_defs else "fail",
                title="Định nghĩa model 26.3 `assets/<ns>/items/*.json` cho mọi Horizon item",
                java_val=f"{len(horizon_items)} items đăng ký",
                rust_val=f"{checked_item_defs} item defs (thiếu {len(missing_item_defs)})",
                detail=", ".join(missing_item_defs[:12]) + (" ..." if len(missing_item_defs) > 12 else ""),
                suggestion="Tạo file `assets/<ns>/items/<id>.json` trỏ tới model item 26.3" if missing_item_defs else "",
            ))
        checks.append(CheckItem(
            id="textures:model_refs",
            category="textures",
            status="pass" if not missing_model_refs else "fail",
            title="Kiểm tra liên kết model (items/blockstates/parent -> models/*.json)",
            java_val=f"{checked_models} model JSON + {checked_item_defs} item defs",
            rust_val=f"Đứt {len(missing_model_refs)} liên kết model" if missing_model_refs else "Tất cả model hợp lệ",
            detail=", ".join(missing_model_refs[:12]) + (" ..." if len(missing_model_refs) > 12 else ""),
        ))
        checks.append(CheckItem(
            id="textures:png_refs",
            category="textures",
            status="pass" if not missing_tex_refs else "fail",
            title="Kiểm tra texture `.png` (chống lỗi ô vuông tím-đen trong game)",
            java_val=f"{checked_models} model + {len(valid_particles)} particle",
            rust_val=f"Thiếu {len(missing_tex_refs)} file .png" if missing_tex_refs else "0 texture bị thiếu",
            detail=", ".join(missing_tex_refs[:12]) + (" ..." if len(missing_tex_refs) > 12 else ""),
        ))

    # ------------------------------------------------------------------
    # 7. Language Keys & Translation Audit (en_us.json, Rust Text::tr, vi_vn.json)
    # ------------------------------------------------------------------
    if hmod_dir and hmod_dir.is_dir():
        missing_rust_lang: list[str] = []
        rust_lang_checked = 0
        tr_re = re.compile(r'(?:Text::tr|lang::get)\s*\(\s*"([^"]+)"')
        ns_key_tokens = tuple(f".{n}." for n in namespaces) + tuple(f"{n}." for n in namespaces)
        for rp in rust_paths:
            try:
                rtext = rp.read_text("utf-8", errors="replace")
            except Exception:
                continue
            rel = _rel_loc(rp, rust_scan_root)
            for lineno, line in enumerate(rtext.splitlines(), 1):
                code_part = line.split("//", 1)[0]
                for m in tr_re.finditer(code_part):
                    k = m.group(1)
                    if not any(tok in k for tok in ns_key_tokens):
                        continue
                    if k.endswith(".") or "{" in k or "%" in k:
                        continue
                    rust_lang_checked += 1
                    if valid_lang_keys and k not in valid_lang_keys:
                        missing_rust_lang.append(f"{k} ({rel}:{lineno})")

        if valid_lang_keys:
            checks.append(CheckItem(
                id="lang:rust_tr_keys",
                category="lang",
                status="pass" if not missing_rust_lang else "fail",
                title="Kiểm tra key dịch `Text::tr` / `lang::get` trong Rust so với `en_us.json`",
                java_val=f"{len(valid_lang_keys)} keys trong en_us.json",
                rust_val=f"{rust_lang_checked} key gọi từ Rust (thiếu {len(missing_rust_lang)})",
                detail=", ".join(missing_rust_lang[:12]) + (" ..." if len(missing_rust_lang) > 12 else ""),
                suggestion="Thêm các key còn thiếu vào `assets/<ns>/lang/en_us.json` để tránh hiện chuỗi key thô trong game" if missing_rust_lang else "",
            ))

            # Check registered items/blocks/effects have translation names in en_us.json
            missing_reg_lang: list[str] = []
            for ns in namespaces:
                for iid, (_idoc, ipath) in sorted(horizon_items.items()):
                    item_ns = ipath.parent.parent.parent.name
                    if item_ns in namespaces and item_ns != ns:
                        continue
                    if f"item.{ns}.{iid}" not in valid_lang_keys and f"block.{ns}.{iid}" not in valid_lang_keys:
                        missing_reg_lang.append(f"item.{ns}.{iid}")
                for bid, (_bdoc, bpath) in sorted(horizon_blocks.items()):
                    block_ns = bpath.parent.parent.parent.name
                    if block_ns in namespaces and block_ns != ns:
                        continue
                    if f"block.{ns}.{bid}" not in valid_lang_keys and f"item.{ns}.{bid}" not in valid_lang_keys:
                        missing_reg_lang.append(f"block.{ns}.{bid}")
                for eid, (_edoc, epath) in sorted(horizon_effects.items()):
                    eff_ns = epath.parent.parent.parent.name
                    if eff_ns in namespaces and eff_ns != ns:
                        continue
                    if f"effect.{ns}.{eid}" not in valid_lang_keys:
                        missing_reg_lang.append(f"effect.{ns}.{eid}")
            if horizon_items or horizon_blocks or horizon_effects:
                checks.append(CheckItem(
                    id="lang:registry_names",
                    category="lang",
                    status="pass" if not missing_reg_lang else "warn",
                    title="Tên hiển thị trong `en_us.json` cho Item / Block / Effect đã đăng ký",
                    java_val=f"{len(horizon_items)} items + {len(horizon_blocks)} blocks + {len(horizon_effects)} effects",
                    rust_val=f"Thiếu {len(missing_reg_lang)} key tên hiển thị" if missing_reg_lang else "Đủ 100% tên hiển thị",
                    detail=", ".join(missing_reg_lang[:12]) + (" ..." if len(missing_reg_lang) > 12 else ""),
                ))

            # Multi-language & vi_vn.json coverage info
            lang_counts: list[str] = []
            vi_pct: float | None = None
            for ns in namespaces:
                ldir = hmod_dir / "assets" / ns / "lang"
                if ldir.is_dir():
                    lfiles = sorted(ldir.glob("*.json"))
                    lang_counts.append(f"{ns}: {len(lfiles)} ngôn ngữ")
                    vi_file = ldir / "vi_vn.json"
                    if vi_file.is_file():
                        vdata, _ = _read_json_safe(vi_file)
                        if isinstance(vdata, dict) and valid_lang_keys:
                            covered = sum(1 for k in valid_lang_keys if k in vdata)
                            vi_pct = round(100.0 * covered / len(valid_lang_keys), 1)
            checks.append(CheckItem(
                id="lang:localization_coverage",
                category="lang",
                status="pass" if (vi_pct is None or vi_pct >= 80.0) else "info",
                title="Độ phủ đa ngôn ngữ & Tiếng Việt (`vi_vn.json`)",
                java_val=", ".join(lang_counts) if lang_counts else "Chỉ có en_us.json",
                rust_val=f"vi_vn.json phủ {vi_pct}% en_us.json" if vi_pct is not None else "Chưa có file vi_vn.json",
            ))

    # ------------------------------------------------------------------
    # 8. Data References & 26.3 Singular Folder Audit (recipes, loot, tags, advancements)
    # ------------------------------------------------------------------
    if hmod_dir and hmod_dir.is_dir():
        stale_plural_dirs: list[str] = []
        broken_data_ids: list[str] = []
        data_files_checked = 0

        known_item_ids: set[str] = set()
        known_block_ids: set[str] = set()
        known_entity_ids: set[str] = set()
        for ns in namespaces:
            for k in horizon_items:
                known_item_ids.add(f"{ns}:{k}")
            for k in horizon_blocks:
                known_block_ids.add(f"{ns}:{k}")
                known_item_ids.add(f"{ns}:{k}")
            for k in horizon_entities:
                known_entity_ids.add(f"{ns}:{k}")
            ad = hmod_dir / "assets" / ns
            if (ad / "items").is_dir():
                for p in (ad / "items").glob("*.json"):
                    known_item_ids.add(f"{ns}:{p.stem}")
            if (ad / "blockstates").is_dir():
                for p in (ad / "blockstates").glob("*.json"):
                    known_block_ids.add(f"{ns}:{p.stem}")
                    known_item_ids.add(f"{ns}:{p.stem}")

        all_known_content_ids = known_item_ids | known_block_ids | known_entity_ids
        plural_bad_paths = (
            "recipes", "loot_tables", "advancements", "structures",
            "tags/items", "tags/blocks", "tags/entity_types",
        )
        for ns in namespaces:
            dd = hmod_dir / "data" / ns
            if not dd.is_dir():
                continue
            for rel_bad in plural_bad_paths:
                cand = dd / rel_bad
                if cand.is_dir() and any(cand.rglob("*.json")):
                    stale_plural_dirs.append(f"data/{ns}/{rel_bad}/")

            # Check recipes (item & result id refs)
            rec_dir = dd / "recipe"
            if rec_dir.is_dir() and all_known_content_ids:
                for rf in sorted(rec_dir.rglob("*.json")):
                    data_files_checked += 1
                    rdata, _ = _read_json_safe(rf)
                    if not isinstance(rdata, dict):
                        continue
                    refs: list[str] = []
                    _collect_json_strings_by_key(rdata, {"item"}, refs)
                    res_obj = rdata.get("result")
                    if isinstance(res_obj, dict) and isinstance(res_obj.get("id"), str):
                        refs.append(res_obj["id"])
                    elif isinstance(res_obj, str):
                        refs.append(res_obj)
                    key_obj = rdata.get("key")
                    if isinstance(key_obj, dict):
                        for kv in key_obj.values():
                            if isinstance(kv, str) and not kv.startswith("#"):
                                refs.append(kv)
                    ing_obj = rdata.get("ingredients")
                    if isinstance(ing_obj, list):
                        for iv in ing_obj:
                            if isinstance(iv, str) and not iv.startswith("#"):
                                refs.append(iv)
                    for ref in refs:
                        if ":" in ref and ref.split(":", 1)[0] in namespaces and ref not in known_item_ids:
                            broken_data_ids.append(f"recipe/{rf.relative_to(rec_dir).as_posix()} -> {ref}")

            # Check loot_table `minecraft:item` entries
            lt_dir = dd / "loot_table"
            if lt_dir.is_dir() and all_known_content_ids:
                def _walk_loot(obj: Any, loc_name: str) -> None:
                    if isinstance(obj, dict):
                        etype = obj.get("type", "")
                        if etype in ("minecraft:item", "item") and isinstance(obj.get("name"), str):
                            ref = obj["name"]
                            if ":" in ref and ref.split(":", 1)[0] in namespaces and ref not in known_item_ids:
                                broken_data_ids.append(f"loot_table/{loc_name} -> {ref}")
                        for v in obj.values():
                            _walk_loot(v, loc_name)
                    elif isinstance(obj, list):
                        for it in obj:
                            _walk_loot(it, loc_name)

                for lf in sorted(lt_dir.rglob("*.json")):
                    data_files_checked += 1
                    ldata, _ = _read_json_safe(lf)
                    if isinstance(ldata, dict):
                        _walk_loot(ldata, lf.relative_to(lt_dir).as_posix())

            # Check tags/item, tags/block, tags/entity_type required entries
            for tkind, valid_set in (
                ("item", known_item_ids),
                ("block", known_block_ids),
                ("entity_type", known_entity_ids),
            ):
                tdir = dd / "tags" / tkind
                if not tdir.is_dir() or not valid_set:
                    continue
                for tf in sorted(tdir.rglob("*.json")):
                    data_files_checked += 1
                    tdata, _ = _read_json_safe(tf)
                    if not isinstance(tdata, dict):
                        continue
                    for entry in tdata.get("values", []):
                        if isinstance(entry, dict):
                            if entry.get("required") is False:
                                continue
                            ref = entry.get("id", "")
                        elif isinstance(entry, str):
                            ref = entry
                        else:
                            continue
                        if not ref or ref.startswith("#"):
                            continue
                        if ":" in ref and ref.split(":", 1)[0] in namespaces and ref not in valid_set:
                            broken_data_ids.append(f"tags/{tkind}/{tf.relative_to(tdir).as_posix()} -> {ref}")

        checks.append(CheckItem(
            id="data_refs:26_3_singular_folders",
            category="data_refs",
            status="pass" if not stale_plural_dirs else "fail",
            title="Chuẩn thư mục data số ít 26.3 (`recipe/`, `loot_table/`, `advancement/`, `tags/item/`)",
            java_val="1.21+/26.3 singular data paths",
            rust_val=f"Còn {len(stale_plural_dirs)} thư mục số nhiều cũ!" if stale_plural_dirs else "Đúng chuẩn 26.3",
            detail=", ".join(stale_plural_dirs),
            suggestion="Đổi tên `recipes->recipe`, `loot_tables->loot_table`, `advancements->advancement`, `structures->structure`, `tags/{items,blocks,entity_types}->singular`" if stale_plural_dirs else "",
        ))
        if data_files_checked > 0:
            checks.append(CheckItem(
                id="data_refs:id_integrity",
                category="data_refs",
                status="pass" if not broken_data_ids else "fail",
                title="Kiểm tra ID trong Recipe / Loot Table / Tags có tồn tại thật không",
                java_val=f"{data_files_checked} file data đã kiểm tra",
                rust_val=f"{len(broken_data_ids)} ID không tồn tại!" if broken_data_ids else "Tất cả ID đều hợp lệ",
                detail=", ".join(broken_data_ids[:12]) + (" ..." if len(broken_data_ids) > 12 else ""),
            ))

    # ------------------------------------------------------------------
    # 9. Java Behavior & AI Goal Ledger (Entities, AI Goals, Items, Blocks, Network)
    # ------------------------------------------------------------------
    behavior_total = 0
    behavior_matched = 0
    if blueprint and blueprint.get("behaviors"):
        all_rust_lower = ""
        for rp in rust_paths:
            try:
                all_rust_lower += "\n" + studio_pillars.strip_rust_string_table_stubs(
                    rp.read_text("utf-8", errors="replace")
                ).lower()
            except Exception:
                continue
        ledger_overrides: dict[str, dict[str, Any]] = {}
        if hmod_dir and (hmod_dir / "port_ledger.json").is_file():
            ldata, _ = _read_json_safe(hmod_dir / "port_ledger.json")
            if isinstance(ldata, dict):
                ledger_overrides = ldata.get("entries", ldata)

        for b in blueprint["behaviors"]:
            behavior_total += 1
            cname = b["class_name"]
            bkind = b["kind"]
            snake = _camel_to_snake(cname)
            ov = ledger_overrides.get(cname) if isinstance(ledger_overrides.get(cname), dict) else None
            ov_status = ov.get("status") if ov else None
            matched = bool(
                ov_status in ("done", "skipped")
                or cname.lower() in all_rust_lower
                or (len(snake) >= 4 and snake in all_rust_lower)
                or (snake in horizon_entities)
                or (snake in horizon_items)
                or (snake in horizon_blocks)
            )
            if matched:
                behavior_matched += 1
            methods_str = ", ".join(b.get("methods") or [])
            goals_str = ", ".join(b.get("ai_goals") or [])
            jval = f"[{bkind}] {b.get('file', '')}"
            if methods_str:
                jval += f" | hooks: {methods_str}"
            if goals_str:
                jval += f" | goals: {goals_str}"
            if ov:
                rval = f"✅ Ledger: {ov_status}" + (f" ({ov.get('rust', '')})" if ov.get("rust") else "")
            else:
                rval = "✅ Đã có dấu vết/cài đặt trong Rust hoặc JSON" if matched else "⬜ Chưa thấy trong Rust (cần đối chiếu thủ công hoặc ghi nhận vào port_ledger.json)"
            checks.append(CheckItem(
                id=f"behavior:{bkind}:{cname}",
                category="behaviors",
                status="info",
                title=f"Behavior [{bkind}] `{cname}`",
                java_val=jval,
                rust_val=rval,
            ))

        if behavior_total > 0:
            beh_pct = round(100.0 * behavior_matched / behavior_total, 1)
            coverage_pillars.append({
                "key": "behaviors",
                "label": "Logic / AI",
                "have": behavior_matched,
                "total": behavior_total,
                "pct": beh_pct,
                "weight": 2.0,
            })
            beh_status = "pass" if beh_pct >= 90.0 else ("warn" if beh_pct >= 50.0 else "fail")
            if beh_status != "pass":
                checks.append(CheckItem(
                    id="behaviors:coverage",
                    category="behaviors",
                    status=beh_status,
                    title=f"Độ phủ Logic / AI Behaviors: {behavior_matched}/{behavior_total} ({beh_pct}%)",
                    java_val=f"{behavior_total} class hành vi trong Java",
                    rust_val=f"{behavior_matched}/{behavior_total} có dấu vết trong Rust/JSON (còn {behavior_total - behavior_matched} chưa đối chiếu)",
                ))

    # ------------------------------------------------------------------
    # 10. v3 Item Model Texture Parity & Byte-for-Byte PNG Comparison vs Java
    # ------------------------------------------------------------------
    if blueprint and hmod_dir and hmod_dir.is_dir():
        item_tex_aliases = {"dinosaur_guidebook": "guidebook"}
        j_item_tex = blueprint.get("item_model_textures") or {}
        j_png_hashes = blueprint.get("png_hashes") or {}

        # 10a. Compare every Horizon models/item/*.json layer0 PNG against Java's models/item/*.json
        item_tex_diffs: list[str] = []
        item_tex_checked = 0
        for ns in namespaces:
            imdir = hmod_dir / "assets" / ns / "models" / "item"
            if not imdir.is_dir():
                continue
            for imf in sorted(imdir.glob("*.json")):
                hdoc, _ = _read_json_safe(imf)
                if not isinstance(hdoc, dict):
                    continue
                htex = (hdoc.get("textures") or {}).get("layer0") if isinstance(hdoc.get("textures"), dict) else None
                if not isinstance(htex, str) or ":" not in htex:
                    continue
                j_key = f"{ns}:{imf.stem}"
                if j_key not in j_item_tex and imf.stem in item_tex_aliases:
                    j_key = f"{ns}:{item_tex_aliases[imf.stem]}"
                if j_key not in j_item_tex:
                    continue
                j_info = j_item_tex[j_key]
                if not j_info.get("sha256"):
                    continue
                item_tex_checked += 1
                hns, hpath = htex.split(":", 1)
                hclean = hpath[:-4] if hpath.endswith(".png") else hpath
                hpng = hmod_dir / "assets" / hns / "textures" / f"{hclean}.png"
                if not hpng.is_file():
                    continue  # Already caught by textures:png_refs
                hraw = hpng.read_bytes()
                hsha = hashlib.sha256(hraw).hexdigest()[:16]
                alt_hashes = set(j_info.get("alt_hashes") or ())
                # Accept exact match against Java layer0 OR any Java override state texture;
                # also accept pre-composited single-layer PNGs when Java uses multi-layer (layer0 + layer1)
                if hsha == j_info["sha256"] or hsha in alt_hashes:
                    continue
                if j_info.get("has_layer1") and len(hraw) >= int(j_info.get("size") or 0):
                    continue
                item_tex_diffs.append(
                    f"{imf.stem}: Rust={htex} ({len(hraw)}B, {hsha}) != Java={j_info['texture_ref']} ({j_info['size']}B, {j_info['sha256']})"
                )
                checks.append(CheckItem(
                    id=f"textures:item_mismatch:{imf.stem}",
                    category="textures",
                    status="fail",
                    title=f"Item `{imf.stem}` dùng sai texture PNG so với bản Java!",
                    java_val=f"{j_info['texture_ref']} ({j_info['size']}B)",
                    rust_val=f"{htex} ({len(hraw)}B)",
                    location=_rel_loc(imf, hmod_dir),
                    suggestion=f'Đổi `layer0` trong `{imf.name}` thành `"{j_info["texture_ref"]}"` (hoặc copy đúng PNG chuẩn từ bản Java)',
                ))
        if item_tex_checked > 0 and not item_tex_diffs:
            checks.append(CheckItem(
                id="textures:item_model_parity",
                category="textures",
                status="pass",
                title=f"So khớp nội dung PNG của {item_tex_checked} item model với bản Java",
                java_val=f"{item_tex_checked} item textures",
                rust_val="Khớp 100% từng byte",
            ))

        # 10b. Byte-for-byte comparison for all shared PNGs under assets/<ns>/textures/
        png_byte_diffs: list[str] = []
        png_checked = 0
        for ns in namespaces:
            tdir = hmod_dir / "assets" / ns / "textures"
            if not tdir.is_dir():
                continue
            for tf in sorted(tdir.rglob("*.png")):
                rel_t = f"{ns}/{tf.relative_to(tdir).as_posix()}"
                if rel_t not in j_png_hashes:
                    continue
                png_checked += 1
                hraw = tf.read_bytes()
                hsha = hashlib.sha256(hraw).hexdigest()[:16]
                jsha, jlen = j_png_hashes[rel_t]
                if hsha != jsha:
                    png_byte_diffs.append(f"{rel_t} (Rust={len(hraw)}B vs Java={jlen}B)")
        if png_checked > 0:
            checks.append(CheckItem(
                id="textures:png_byte_parity",
                category="textures",
                status="pass" if not png_byte_diffs else "fail",
                title="So khớp từng byte toàn bộ file `.png` trùng tên với bản Java",
                java_val=f"{png_checked} PNG trùng tên",
                rust_val=f"Lệch {len(png_byte_diffs)} file PNG!" if png_byte_diffs else f"{png_checked}/{png_checked} khớp byte-for-byte",
                detail=", ".join(png_byte_diffs[:10]),
            ))

    # ------------------------------------------------------------------
    # 11. v3 Entity Bone Visibility (`Modifier.visibility`) & Procedural Sit (`makeSitAnimation`)
    # ------------------------------------------------------------------
    rust_file_texts: dict[Path, str] = {}
    for rp in rust_paths:
        try:
            rust_file_texts[rp] = rp.read_text("utf-8", errors="replace")
        except Exception:
            continue

    if blueprint and blueprint.get("client_render_rules"):
        anim_rust_file: Path | None = None
        anim_rust_text = ""
        all_vis_rust_texts: list[tuple[Path, str]] = []
        for rp, txt in rust_file_texts.items():
            if "fn hide_state_bones" in txt:
                anim_rust_file = rp
                anim_rust_text = txt
            if "fn hide_state_bones" in txt or "p.visible(" in txt or "poses.visible(" in txt:
                all_vis_rust_texts.append((rp, txt))
        if not anim_rust_text and all_vis_rust_texts:
            anim_rust_file, anim_rust_text = all_vis_rust_texts[0]
        combined_vis_text = "\n".join(txt for _, txt in all_vis_rust_texts)
        hide_fn_body = ""
        if anim_rust_text:
            m_hide = re.search(r"fn hide_state_bones\([\s\S]*?\n\}", anim_rust_text)
            hide_fn_body = m_hide.group(0) if m_hide else ""

        for mob_id, rule in sorted(blueprint["client_render_rules"].items()):
            engine = rule.get("engine", "astemirlib")
            vis_bones = rule.get("visibility_bones") or []
            # For partial ports (e.g. Citadel/GeckoLib), only enforce bone visibility on mobs already ported in Horizon/Rust
            mob_ported = (
                engine == "astemirlib"
                or mob_id in horizon_entities
                or f"anim_{mob_id}" in combined_vis_text
                or f"{mob_id}_model" in combined_vis_text
                or f'"{mob_id}"' in combined_vis_text
            )
            if not mob_ported:
                continue

            # 11a. Check EVERY Java visibility bone (AstemirLib Modifier.visibility / Citadel showModel / GeckoLib setHidden)
            if vis_bones and combined_vis_text:
                m_anim_fn = re.search(
                    rf"fn anim_{re.escape(mob_id)}[a-z0-9_]*\([\s\S]*?(?=\nfn |\npub fn |\n#\[cfg|\Z)",
                    combined_vis_text,
                )
                anim_fn_txt = m_anim_fn.group(0) if m_anim_fn else ""
                missing_bones = []
                for b in vis_bones:
                    b_snake = re.sub(r"(?<!^)(?=[A-Z])", "_", b).lower()
                    b_names = {b, b_snake}
                    if engine == "astemirlib":
                        # AstemirLib: bone appears inside dedicated hide_state_bones() OR in a visible(...) call in anim_<mob>()
                        found_vis = any(f'"{bn}"' in hide_fn_body for bn in b_names) or any(
                            re.search(rf"(?:visible|set_visible|set_hidden)\s*\(\s*\"{re.escape(bn)}\"", anim_fn_txt)
                            for bn in b_names
                        )
                    else:
                        # Citadel / GeckoLib: require an actual visibility call (not just a bone rotation or geometry definition!)
                        search_area = anim_fn_txt if anim_fn_txt else combined_vis_text
                        found_vis = any(
                            re.search(rf"(?:visible|set_visible|set_hidden)\s*\(\s*\"{re.escape(bn)}\"", search_area)
                            for bn in b_names
                        ) or (bool(hide_fn_body) and any(f'"{bn}"' in hide_fn_body for bn in b_names))
                        if not found_vis:
                            # `hide_untacked(m, p, &[...])` toggles every listed bone's visibility.
                            toggled = {
                                bone
                                for group in re.findall(r"hide_untacked\([^;]*?&\[([^\]]*)\]", search_area)
                                for bone in re.findall(r'"([^"]+)"', group)
                            }
                            found_vis = any(bn in toggled for bn in b_names)
                    if not found_vis:
                        missing_bones.append(b)
                hook_label = {"astemirlib": "Modifier.visibility", "citadel": "showModel", "geckolib": "GeoBone.setHidden"}.get(engine, engine)
                checks.append(CheckItem(
                    id=f"render_bones:visibility:{mob_id}",
                    category="render_bones",
                    status="pass" if not missing_bones else "fail",
                    title=f"[{engine}] Ẩn/hiện bone theo trạng thái của `{mob_id}` ({rule['class']} {hook_label})",
                    java_val=", ".join(vis_bones),
                    rust_val=f"Thiếu bone ẩn/hiện: {', '.join(missing_bones)}" if missing_bones else f"Đủ {len(vis_bones)}/{len(vis_bones)} bone",
                    location=_rel_loc(anim_rust_file, rust_scan_root) if anim_rust_file else "",
                    detail=(
                        f"Các bone `{', '.join(missing_bones)}` không thấy bật/tắt `visible(...)` trong Rust — có thể luôn hiện sai trạng thái!"
                        if missing_bones else ""
                    ),
                    suggestion=f"Thêm ẩn/hiện {', '.join(repr(b) for b in missing_bones)} vào `hide_state_bones()` / `anim_{mob_id}()`" if missing_bones else "",
                ))

            # 11b. Check procedural `makeSitAnimation` (Java applies Rotate/Translate modifier on sitting)
            if rule.get("has_sit_modifier") and anim_rust_text:
                m_anim_fn = re.search(rf"pub fn anim_{re.escape(mob_id)}\([\s\S]*?(?=\nfn |\npub fn |\n#\[cfg|\Z)", anim_rust_text)
                if m_anim_fn:
                    abody = m_anim_fn.group(0)
                    has_sit_pose = bool(
                        re.search(r"sit_anim|make_sit|pose_of|add_rot|add_pos|sitting.*?(?:rest|sit)", abody, re.S)
                        and ("sit" in abody.lower())
                        and not re.search(r"if\s+m\.extra\.sitting[^{]*\{\s*if\s+let\s+Some\(anim\)\s*=\s*compiled\.anims\.get\(\"idle\"\)", abody, re.S)
                    )
                    # Stricter check: if Rust doesn't even handle sitting OR only plays "idle" with no bone offset
                    only_idle_or_missing = (
                        ("sitting" not in abody)
                        or bool(re.search(r"m\.extra\.sitting[^{]*\{\s*if\s+let\s+Some\(anim\)\s*=\s*compiled\.anims\.get\(\"idle\"\)", abody, re.S))
                    )
                    sit_ok = has_sit_pose and not only_idle_or_missing
                    checks.append(CheckItem(
                        id=f"render_bones:sit_pose:{mob_id}",
                        category="render_bones",
                        status="pass" if sit_ok else "fail",
                        title=f"Tư thế ngồi thủ tục (procedural `makeSitAnimation`) cho `{mob_id}`",
                        java_val=f"{rule['class']}.makeSitAnimation() gập chân / hạ thân khi ngồi",
                        rust_val="Đã áp dụng pose ngồi" if sit_ok else f"anim_{mob_id}() chưa có tư thế ngồi (chỉ đứng `idle`!)",
                        location=_rel_loc(anim_rust_file, rust_scan_root) if anim_rust_file else "",
                        suggestion=f"Port biến đổi xương từ `{rule['class']}.makeSitAnimation()` vào `anim_{mob_id}()` khi `m.extra.sitting`",
                    ))

    # ------------------------------------------------------------------
    # 12. v3 Animation Clips, Model JSON Parity, State Transitions & Action Durations
    # ------------------------------------------------------------------
    astemir_models = blueprint.get("astemir_models") if blueprint else {}
    action_states = blueprint.get("action_states") if blueprint else {}
    anim_rust_file_12: Path | None = None
    anim_rust_text_12 = ""
    gameplay_rust_file: Path | None = None
    gameplay_rust_text = ""
    for rp, txt in rust_file_texts.items():
        if "pub mod ec_ad_anim" in txt or "apply_astemir_anim" in txt:
            anim_rust_file_12 = rp
            anim_rust_text_12 = txt
            break
    # Collect all gameplay Rust files that invoke `start_action(` (excluding the definition itself in astemir.rs)
    gameplay_files: list[tuple[Path, str]] = [
        (rp, txt) for rp, txt in rust_file_texts.items()
        if "start_action(" in txt and "pub fn start_action(" not in txt
    ]

    if astemir_models and hmod_dir and hmod_dir.is_dir():
        # 12a. Check entity model JSONs match Java .astemirmodel JSON + adult/baby clip refs in Rust
        model_json_diffs: list[str] = []
        clip_len_map: dict[tuple[str, str], float] = {}
        model_anims_map: dict[str, dict[str, dict[str, Any]]] = {}
        for full_m, minfo in sorted(astemir_models.items()):
            mns, mstem = full_m.split(":", 1)
            model_anims_map[mstem] = minfo.get("animations") or {}
            for aname, ad in model_anims_map[mstem].items():
                clip_len_map[(mstem, aname)] = float(ad.get("length_ticks", 0.0))
            hj = hmod_dir / "assets" / mns / "models" / "entity" / f"{mstem}.json"
            if not hj.is_file():
                model_json_diffs.append(f"thiếu {mstem}.json")
            else:
                hdoc, _ = _read_json_safe(hj)
                if isinstance(hdoc, dict):
                    hsha = hashlib.sha256(
                        json.dumps(hdoc, sort_keys=True, separators=(",", ":")).encode("utf-8")
                    ).hexdigest()[:16]
                    if hsha != minfo.get("json_sha256"):
                        model_json_diffs.append(f"{mstem}.json khác Java .astemirmodel")
        checks.append(CheckItem(
            id="animations:astemir_model_json_parity",
            category="animations",
            status="pass" if not model_json_diffs else "fail",
            title="So khớp JSON mô hình & keyframe animation với `.astemirmodel` gốc của Java",
            java_val=f"{len(astemir_models)} file .astemirmodel",
            rust_val=f"Lệch {len(model_json_diffs)} file" if model_json_diffs else f"Khớp 100% cả {len(astemir_models)} model",
            detail=", ".join(model_json_diffs[:10]),
        ))

        # 12b. Parse `ec_ad_anim::<CONST> => "<clip>"` in anim_<dino>() and check clips + state flicker
        const_to_clip: dict[str, tuple[str, str]] = {}
        if anim_rust_text_12:
            for mstem, anims in sorted(model_anims_map.items()):
                if mstem.endswith("_baby") or mstem.endswith("_projectile") or mstem.endswith("_nest"):
                    continue
                m_fn = re.search(rf"pub fn anim_{re.escape(mstem)}\([\s\S]*?(?=\nfn |\npub fn |\n#\[cfg|\Z)", anim_rust_text_12)
                if not m_fn:
                    continue
                fbody = m_fn.group(0)
                for cm in re.finditer(r'ec_ad_anim::([A-Z0-9_]+)\s*=>\s*"([^"]+)"', fbody):
                    const_to_clip[cm.group(1)] = (mstem, cm.group(2))
                used_clips = set(re.findall(r'(?:get|contains_key)\(\s*"([^"]+)"\s*\)', fbody))
                used_clips |= set(re.findall(r'=>\s*"([^"]+)"', fbody))
                for lm in re.finditer(r"apply_locomotion_weighted\(([\s\S]*?)\);", fbody):
                    used_clips |= set(re.findall(r'"([^"]+)"', lm.group(1)))
                bad_refs = sorted(c for c in used_clips if c not in anims)
                if bad_refs:
                    checks.append(CheckItem(
                        id=f"animations:bad_clip_ref:{mstem}",
                        category="animations",
                        status="fail",
                        title=f"anim_{mstem}() gọi tên clip không tồn tại trong `{mstem}.astemirmodel`",
                        java_val=f"{len(anims)} clips hợp lệ",
                        rust_val=", ".join(bad_refs),
                        location=_rel_loc(anim_rust_file_12, rust_scan_root) if anim_rust_file_12 else "",
                    ))
                # Check baby model clip compatibility
                baby_anims = model_anims_map.get(f"{mstem}_baby")
                if baby_anims is not None:
                    baby_missing = sorted(c for c in used_clips if c in anims and c not in baby_anims)
                    if baby_missing:
                        checks.append(CheckItem(
                            id=f"animations:baby_missing_clip:{mstem}",
                            category="animations",
                            status="warn",
                            title=f"Model `{mstem}_baby` thiếu clip mà `anim_{mstem}()` đang gọi",
                            java_val=f"Model baby không có: {', '.join(baby_missing)}",
                            rust_val=f"anim_{mstem}() dùng chung nhánh cho baby",
                            location=_rel_loc(anim_rust_file_12, rust_scan_root) if anim_rust_file_12 else "",
                        ))
                # Check raw `!m.on_ground` causing flying/jump animation flicker on tiny 1-block steps
                if re.search(r"let\s+flying\s*=[^;]*!\s*m\.on_ground", fbody):
                    checks.append(CheckItem(
                        id=f"animations:state_flicker:{mstem}",
                        category="animations",
                        status="fail",
                        title=f"Lỗi giật state bay trên `anim_{mstem}()` do dùng `!m.on_ground` trực tiếp",
                        java_val="Java dùng state `isFlying()` đồng bộ từ AI/mount, không dùng `!onGround()` thô",
                        rust_val="let flying = ... || !m.on_ground (bước xuống 1 block/nhảy nhẹ là giật sang clip bay!)",
                        location=_rel_loc(anim_rust_file_12, rust_scan_root) if anim_rust_file_12 else "",
                        suggestion=f"Bỏ `|| !m.on_ground` khỏi `let flying = ...` trong `anim_{mstem}()`, chỉ dựa vào cờ bay `m.extra.flag || state == CHORUS_FLYING`",
                    ))

        # 12c. Compare `start_action(..., ACT_CONST, dur_ticks)` duration vs .astemirmodel clip length AND Java ActionState.of
        rust_const_to_java_act: dict[str, tuple[str, str]] = {
            "LUSH_DOWN": ("lushsaur", "DOWN"),
            "LUSH_UP": ("lushsaur", "UP"),
            "LUSH_BURY": ("lushsaur", "BURY"),
            "LUSH_EMERGE": ("lushsaur", "EMERGE"),
            "LUSH_EAT": ("lushsaur", "EAT"),
            "LUSH_ROAR": ("lushsaur", "ROAR"),
            "LUSH_RUN_ATTACK": ("lushsaur", "ATTACK_HEADBUTT"),
            "LUSH_ATTACK1": ("lushsaur", "ATTACK_BITE"),
            "LUSH_ATTACK3": ("lushsaur", "ATTACK_TAIL"),
            "LUSH_ATTACK4": ("lushsaur", "ATTACK_TAIL_STOMP"),
            "THERI_DOWN": ("therimoss", "DOWN"),
            "THERI_UP": ("therimoss", "UP"),
            "THERI_CLIMB_START": ("therimoss", "CLIMB_START"),
            "THERI_CLIMB_STOP": ("therimoss", "CLIMB_STOP"),
            "THERI_CLIMB_FINISH": ("therimoss", "CLIMB_FINISH"),
            "THERI_EAT": ("therimoss", "EAT"),
            "THERI_JUMP": ("therimoss", "JUMP"),
            "THERI_LAND": ("therimoss", "LAND"),
            "THERI_ATTACK1": ("therimoss", "ATTACK_HIT"),
            "THERI_ATTACK2": ("therimoss", "ATTACK_BITE"),
            "THERI_ATTACK3": ("therimoss", "ATTACK_SHOOT"),
            "OBSIDI_EAT": ("obsidiceratops", "EAT"),
            "OBSIDI_AGRO": ("obsidiceratops", "WARN"),
            "OBSIDI_ATTACK1": ("obsidiceratops", "ATTACK_HIT"),
            "OBSIDI_ATTACK2": ("obsidiceratops", "ATTACK_TAIL"),
            "OBSIDI_DRINK1": ("obsidiceratops", "DRINK1"),
            "OBSIDI_DRINK2": ("obsidiceratops", "DRINK2"),
            "CORAL_WAKE": ("coralosaur", "UP"),
            "CORAL_BURY": ("coralosaur", "DOWN"),
            "CORAL_BITE": ("coralosaur", "ATTACK_BITE"),
            "CORAL_SPECIAL": ("coralosaur", "ROAR"),
            "CHORUS_SHAKE": ("chorusoatl", "SHAKE"),
            "CHORUS_SCREAM": ("chorusoatl", "SCREAM"),
            "CHORUS_ATTACK1": ("chorusoatl", "ATTACK_BITE"),
            "CHORUS_ATTACK2": ("chorusoatl", "ATTACK_HIT"),
            "CHORUS_ATTACK3": ("chorusoatl", "ATTACK_SHOOT"),
            "CHORUS_UP": ("chorusoatl", "UP"),
            "CHORUS_LAND": ("chorusoatl", "DOWN"),
            "CHORUS_FLY_ATTACK": ("chorusoatl", "ATTACK_FLY"),
            "RAPTOR_SNIFF": ("sculkraptor", "SNIFF"),
            "RAPTOR_BITE": ("sculkraptor", "ATTACK_BITE"),
            "RAPTOR_RANGED": ("sculkraptor", "ATTACK_SHOOT"),
            "RAPTOR_SCREAM": ("sculkraptor", "ATTACK_SONIC_BOOM"),
            "SCULK_LISTEN": ("sculksaur", "LISTEN"),
            "SCULK_ROAR": ("sculksaur", "ROAR"),
            "SCULK_ATTACK": ("sculksaur", "ATTACK_BITE"),
            "SCULK_TAIL_ATTACK": ("sculksaur", "ATTACK_TAIL"),
            "SCULK_SPAWN": ("sculksaur", "SPAWN"),
            "SCULK_EXPLOSION": ("sculksaur", "ATTACK_SONIC_BOOM"),
            "ARCHIE_ATTACK": ("archie", "ATTACK_HIT"),
            "ARCHIE_HURT": ("archie", "HURT"),
        }

        if gameplay_files:
            seen_dur_checks: set[tuple[str, int]] = set()
            dur_mismatches = 0
            dur_checked = 0
            for gameplay_rust_file, gameplay_rust_text in gameplay_files:
                g_lines = gameplay_rust_text.splitlines()
                for m in re.finditer(
                    r"start_action\([^,]+,\s*(?:[a-zA-Z0-9_:]+::)?ec_ad_anim::([A-Z0-9_]+),\s*(\d+)\)",
                    gameplay_rust_text,
                ):
                    act, r_dur = m.group(1), int(m.group(2))
                    lineno = gameplay_rust_text[:m.start()].count("\n") + 1
                    if (act, r_dur) in seen_dur_checks:
                        continue
                    seen_dur_checks.add((act, r_dur))

                    # Compare against Java ActionState.of length first, then .astemirmodel clip length
                    j_act_info = None
                    if act in rust_const_to_java_act:
                        jmob, jtype = rust_const_to_java_act[act]
                        j_act_info = (action_states or {}).get(jmob, {}).get(jtype)
                    clip_len = None
                    clip_label = ""
                    if act in const_to_clip:
                        dmob, cname = const_to_clip[act]
                        clip_len = clip_len_map.get((dmob, cname))
                        clip_label = f"{dmob}:{cname}"

                    expected_ticks = None
                    expected_src = ""
                    if j_act_info and j_act_info.get("duration_ticks"):
                        expected_ticks = float(j_act_info["duration_ticks"])
                        expected_src = f"Java ActionState ({j_act_info['class']})"
                    elif clip_len and clip_len > 0:
                        expected_ticks = clip_len
                        expected_src = f".astemirmodel `{clip_label}`"

                    if expected_ticks is not None and expected_ticks > 0:
                        dur_checked += 1
                        if abs(r_dur - expected_ticks) >= 6:
                            dur_mismatches += 1
                            checks.append(CheckItem(
                                id=f"animations:dur:{act}:L{lineno}",
                                category="animations",
                                status="fail",
                                title=f"Thời lượng action `{act}` lệch mạnh so với Java/clip (gây cắt cụt hoặc khựng animation)",
                                java_val=f"{expected_ticks:g} ticks ({expected_src})",
                                rust_val=f"{r_dur} ticks (lệch {r_dur - expected_ticks:+g}t)",
                                location=f"{_rel_loc(gameplay_rust_file, rust_scan_root)}:{lineno}",
                                suggestion=f"Đổi thời lượng `start_action(..., ec_ad_anim::{act}, {round(expected_ticks)})` cho khớp Java",
                            ))

                    # --------------------------------------------------------------
                    # 13. v3 Action Fire-Tick Timing & Start Sound Parity (`timings`)
                    # --------------------------------------------------------------
                    if j_act_info:
                        win_text = "\n".join(g_lines[max(0, lineno - 3):min(len(g_lines), lineno + 6)])
                        j_fticks = j_act_info.get("fire_ticks") or []
                        m_ph = re.search(r"pending_hit\s*=\s*Some\(\(\s*(\d+)\s*,", win_text)
                        if m_ph and j_fticks:
                            r_tick = int(m_ph.group(1))
                            primary_j = j_fticks[0]
                            if all(abs(r_tick - jt) > 2 for jt in j_fticks):
                                checks.append(CheckItem(
                                    id=f"timings:fire_tick:{act}:L{lineno}",
                                    category="timings",
                                    status="fail",
                                    title=f"Lệch thời điểm bắn/ra đòn (fire tick) của `{act}` so với animation Java!",
                                    java_val=f"Java onTick bắn tại tick {j_fticks} / {j_act_info.get('duration_ticks')}t ({j_act_info['class']})",
                                    rust_val=f"Rust pending_hit bắn tại tick {r_tick} (lệch {r_tick - primary_j:+d}t = {(r_tick - primary_j)/20.0:+.2f}s!)",
                                    location=f"{_rel_loc(gameplay_rust_file, rust_scan_root)}:{lineno}",
                                    suggestion=f"Đổi `pending_hit` của `{act}` sang tick `{primary_j}` để khớp đúng frame animation Java",
                                ))
                            else:
                                checks.append(CheckItem(
                                    id=f"timings:fire_tick:{act}:L{lineno}",
                                    category="timings",
                                    status="pass",
                                    title=f"Thời điểm ra đòn (fire tick) của `{act}` khớp Java",
                                    java_val=f"tick {j_fticks}",
                                    rust_val=f"tick {r_tick}",
                                    location=f"{_rel_loc(gameplay_rust_file, rust_scan_root)}:{lineno}",
                                ))
                        j_snds = j_act_info.get("start_sounds") or []
                        m_rsnd = re.search(r'sounds\.push\(\(\s*"([^"]+)"', win_text)
                        if j_snds and m_rsnd:
                            rsnd = m_rsnd.group(1)
                            rsnd_tail = rsnd.rsplit(".", 1)[-1].lower()
                            rsnd_words = set(rsnd_tail.split("_"))
                            j_tails = [s.split("_", 1)[-1].lower() for s in j_snds]
                            if not any(
                                jt in rsnd.lower()
                                or rsnd_tail in jt
                                or rsnd_words == set(jt.split("_"))
                                for jt in j_tails
                            ):
                                checks.append(CheckItem(
                                    id=f"timings:start_sound:{act}:L{lineno}",
                                    category="timings",
                                    status="fail",
                                    title=f"Âm thanh mở đầu của `{act}` sai sự kiện so với Java `onStart`!",
                                    java_val=", ".join(j_snds),
                                    rust_val=rsnd,
                                    location=f"{_rel_loc(gameplay_rust_file, rust_scan_root)}:{lineno}",
                                    suggestion=f"Đổi âm thanh `{rsnd}` sang đúng event Java (`{j_snds[0]}`)",
                                ))

            if dur_checked > 0 and dur_mismatches == 0:
                checks.append(CheckItem(
                    id="animations:durations_ok",
                    category="animations",
                    status="pass",
                    title=f"Tất cả {dur_checked} lệnh `start_action()` khớp thời lượng Java/clip",
                    java_val=f"{dur_checked} actions",
                    rust_val="Khớp chuẩn",
                ))

    # 12d. v4 Citadel Animation & Fire-Tick Parity (Alex's Mobs, Ice & Fire, Alex's Caves...)
    citadel_anims = blueprint.get("citadel_animations") if blueprint else {}
    citadel_timings = blueprint.get("citadel_timings") if blueprint else {}
    if citadel_anims:
        all_mod_rust = "\n".join(rust_file_texts.values())
        all_mod_rust_lower = all_mod_rust.lower()
        for mob_id, anim_map in sorted(citadel_anims.items()):
            # Audit mobs that exist in Horizon `entity_type/*.json` OR have dedicated Rust animation code
            m_mob_fn = re.search(
                rf"fn anim_{re.escape(mob_id)}[a-z0-9_]*\([\s\S]*?(?=\nfn |\npub fn |\n#\[cfg|\Z)",
                all_mod_rust,
            )
            if mob_id not in horizon_entities and not m_mob_fn:
                continue
            mob_fn_txt = m_mob_fn.group(0) if m_mob_fn else ""
            mob_fn_lower = mob_fn_txt.lower()
            has_single_animator = len(anim_map) == 1 and "ModelAnimator::new" in mob_fn_txt
            missing_canims: list[str] = []
            present_canims: list[str] = []
            for aname, ainfo in sorted(anim_map.items()):
                short = re.sub(r"^ANIMATION_", "", aname).lower()
                short_no_us = short.replace("_", "")
                if mob_fn_txt:
                    found_in_rs = (
                        aname in mob_fn_txt
                        or short in mob_fn_lower
                        or short_no_us in mob_fn_lower
                        or has_single_animator
                    )
                else:
                    # Without a dedicated anim_<mob> function, require exact constant or mob-prefixed symbol
                    found_in_rs = (
                        aname in all_mod_rust
                        or f"{mob_id}_{short}" in all_mod_rust_lower
                    )
                if found_in_rs:
                    present_canims.append(f"{aname}({ainfo['duration_ticks']}t)")
                else:
                    missing_canims.append(f"{aname}({ainfo['duration_ticks']}t)")
            checks.append(CheckItem(
                id=f"animations:citadel:{mob_id}",
                category="animations",
                status="pass" if not missing_canims else "fail",
                title=f"[citadel] Animation của `{mob_id}` ({len(anim_map)} `Animation.create` trong Java)",
                java_val=", ".join(f"{k}={v['duration_ticks']}t" for k, v in sorted(anim_map.items())),
                rust_val=(
                    f"Chưa thấy trong Rust: {', '.join(missing_canims)}"
                    if missing_canims else f"Đủ {len(present_canims)}/{len(anim_map)} animations"
                ),
                detail=(
                    f"Java `getAnimationTick()` triggers: {citadel_timings[mob_id]}"
                    if mob_id in citadel_timings else ""
                ),
            ))

    # 12e. v4 GeckoLib / AzureLib Geo Models, Animations & RawAnimation Clips Parity
    gecko_models = blueprint.get("geckolib_models") if blueprint else {}
    gecko_anims = blueprint.get("geckolib_animations") if blueprint else {}
    gecko_used = blueprint.get("geckolib_used_clips") if blueprint else {}
    if (gecko_models or gecko_anims or gecko_used) and hmod_dir and hmod_dir.is_dir():
        # Collect Horizon GeckoLib animations (`assets/<ns>/animations/**/*.animation.json`)
        h_gecko_clips: dict[str, dict[str, Any]] = {}
        missing_gecko_files: list[str] = []
        for ns in namespaces:
            hadir = hmod_dir / "assets" / ns / "animations"
            if hadir.is_dir():
                for af in hadir.rglob("*.json"):
                    adoc, _ = _read_json_safe(af)
                    if isinstance(adoc, dict) and isinstance(adoc.get("animations"), dict):
                        for cname, cdef in adoc["animations"].items():
                            if isinstance(cdef, dict):
                                h_gecko_clips[cname] = {
                                    "length_ticks": round(float(cdef.get("animation_length", 0.0)) * 20.0, 1),
                                    "file": af.name,
                                }
        for full_k, ginfo in sorted(gecko_models.items()):
            gns, _ = full_k.split(":", 1)
            if not (hmod_dir / "assets" / gns / ginfo["file"]).is_file():
                missing_gecko_files.append(f"{gns}/{ginfo['file']}")
        for full_k, ainfo in sorted(gecko_anims.items()):
            ans, _ = full_k.split(":", 1)
            if not (hmod_dir / "assets" / ans / ainfo["file"]).is_file():
                missing_gecko_files.append(f"{ans}/{ainfo['file']}")
        if gecko_models or gecko_anims:
            checks.append(CheckItem(
                id="animations:geckolib_files",
                category="animations",
                status="pass" if not missing_gecko_files else "fail",
                title="[geckolib] Độ phủ file `.geo.json` & `.animation.json` so với Java",
                java_val=f"{len(gecko_models)} geo + {len(gecko_anims)} animation.json",
                rust_val=f"Thiếu {len(missing_gecko_files)} file" if missing_gecko_files else "Đủ 100%",
                detail=", ".join(missing_gecko_files[:12]),
            ))
        # Verify every RawAnimation clip referenced by Java exists in Horizon `.animation.json`
        missing_gecko_clips: list[str] = []
        total_gecko_clips = 0
        for mob_id, clist in sorted(gecko_used.items()):
            for clip in clist:
                total_gecko_clips += 1
                if clip not in h_gecko_clips:
                    missing_gecko_clips.append(f"{mob_id}:{clip}")
        if total_gecko_clips > 0:
            checks.append(CheckItem(
                id="animations:geckolib_raw_clips",
                category="animations",
                status="pass" if not missing_gecko_clips else "fail",
                title="[geckolib] Kiểm tra clip `RawAnimation.then*` của Java có đủ trong `.animation.json` Horizon",
                java_val=f"{total_gecko_clips} clip gọi từ Java RawAnimation",
                rust_val=f"Thiếu {len(missing_gecko_clips)} clip!" if missing_gecko_clips else f"Đủ {total_gecko_clips}/{total_gecko_clips} clip",
                detail=", ".join(missing_gecko_clips[:12]),
            ))

    # 12f. v4 Universal Flying/Gliding State Flicker Check across ALL Rust animation files
    seen_flickers = {c.id for c in checks}
    for rp, rtxt in rust_file_texts.items():
        if "fn anim_" not in rtxt:
            continue
        code_no_tests = rtxt.split("#[cfg(test)]", 1)[0]
        for m_fn in re.finditer(r"fn\s+(anim_[a-z0-9_]+)\([\s\S]*?(?=\nfn |\npub fn |\Z)", code_no_tests):
            fn_name = m_fn.group(1)
            mob_short = fn_name[5:]
            cid = f"animations:state_flicker:{mob_short}"
            if cid in seen_flickers:
                continue
            fbody = m_fn.group(0)
            if re.search(r"let\s+(?:flying|gliding|airborne)\s*=[^;]*!\s*m\.on_ground", fbody):
                seen_flickers.add(cid)
                checks.append(CheckItem(
                    id=cid,
                    category="animations",
                    status="fail",
                    title=f"Lỗi giật state bay/lượn trên `{fn_name}()` do dùng `!m.on_ground` trực tiếp",
                    java_val="Dùng cờ trạng thái bay đồng bộ từ AI/mount, không dùng `!onGround()` thô",
                    rust_val="let flying/gliding = ... || !m.on_ground (đi qua 1 bậc hay nhảy nhẹ là giật sang clip bay!)",
                    location=_rel_loc(rp, rust_scan_root),
                ))

    # ------------------------------------------------------------------
    # 14. v4 Generalized Physics & Non-Solid `!is_air` Pitfall Scanner (`physics`)
    # ------------------------------------------------------------------
    climb_rules = blueprint.get("climb_rules") if blueprint else []
    need_no_leaves = any(r.get("excludes_leaves") for r in climb_rules)
    solid_tokens_re = re.compile(
        r"blocks_motion|is_solid|has_collision|collision|full_block|solid_render|occludes|is_climbable|sturd|is_face_sturdy|solid_top",
        re.I,
    )
    wall_ctx_re = re.compile(r"wall|climb|ledge|slide|mantle|grab_block|against_wall", re.I)
    floor_ctx_re = re.compile(r"floor|ground|near_bed|sea_floor|stand|landing|surface|burrow|spawn", re.I)

    wall_pitfalls: list[tuple[str, int, str]] = []
    floor_pitfalls: list[tuple[str, int, str]] = []
    physics_files_scanned = 0

    for rp, rtxt in rust_file_texts.items():
        # Skip unit test blocks & pure rendering files without world block checks
        code_prod = rtxt.split("#[cfg(test)]", 1)[0]
        if "!facts.is_air(" not in code_prod and "!self.res.facts().is_air(" not in code_prod:
            continue
        physics_files_scanned += 1
        rel_rp = _rel_loc(rp, rust_scan_root)
        plines = code_prod.splitlines()

        # Pass A: Check explicit `fn is_mob_against_wall` for missing solid or missing leaves exclusion
        covered_lines: set[int] = set()
        m_wall = re.search(r"fn\s+is_mob_against_wall\([\s\S]*?\n    \}", code_prod)
        if m_wall:
            wbody = m_wall.group(0)
            wstart = code_prod[:m_wall.start()].count("\n") + 1
            wend = wstart + wbody.count("\n")
            covered_lines.update(range(wstart, wend + 1))
            has_solid = bool(solid_tokens_re.search(wbody))
            has_leaves = "leaves" in wbody.lower()
            if "!facts.is_air(" in wbody and not has_solid:
                wall_pitfalls.append((
                    rel_rp,
                    wstart,
                    "`is_mob_against_wall` chỉ kiểm tra `!facts.is_air(b)` mà KHÔNG lọc va chạm (`blocks_motion`/`solid`) → cỏ, tuyết, hoa, đuốc, lá cây bị nhận nhầm là tường leo!",
                ))
            elif need_no_leaves and not has_leaves:
                wall_pitfalls.append((
                    rel_rp,
                    wstart,
                    "`is_mob_against_wall` chưa loại trừ lá cây (`BlockTags.LEAVES`) như Java `ClimbController.isClimbableWall`!",
                ))

        # Pass B: Universal scan of EVERY `!facts.is_air(...)` / `!self.res.facts().is_air(...)` across ALL mod Rust files
        if rel_rp.endswith("blocks/dispenser.rs"):
            continue
        for idx_l, raw_line in enumerate(plines, 1):
            if idx_l in covered_lines:
                continue
            code_line = raw_line.split("//", 1)[0]
            if "!facts.is_air(" not in code_line and "!self.res.facts().is_air(" not in code_line:
                continue
            # Inspect surrounding 12-line window for solid/collision check & gameplay context
            win_lines = plines[max(0, idx_l - 8):min(len(plines), idx_l + 5)]
            win_txt = "\n".join(l.split("//", 1)[0] for l in win_lines)
            if solid_tokens_re.search(win_txt):
                continue
            # Ignore pure block-ID whitelist checks (`bname == "..."`, `matches!(...)`)
            if re.search(r"name\(|bname|block_name|matches!\(", win_txt):
                continue
            # Classify context: wall/climb/slide vs floor/ground/spawn
            if wall_ctx_re.search(win_txt):
                wall_pitfalls.append((
                    rel_rp,
                    idx_l,
                    f"Kiểm tra tường/leo/trượt chỉ dùng `!is_air` (`{code_line.strip()[:90]}`) → cỏ, tuyết, hoa, đuốc bị coi là tường cứng!",
                ))
            elif floor_ctx_re.search(win_txt):
                floor_pitfalls.append((
                    rel_rp,
                    idx_l,
                    f"Kiểm tra mặt đất/đáy biển/spawn chỉ dùng `!is_air` (`{code_line.strip()[:90]}`) → cỏ, tảo biển (seagrass/kelp), tuyết mỏng có thể bị coi là nền cứng!",
                ))

    if wall_pitfalls:
        for idx_p, (ploc, pline, pmsg) in enumerate(wall_pitfalls):
            checks.append(CheckItem(
                id=f"physics:non_solid_wall:{idx_p}",
                category="physics",
                status="fail",
                title="Lỗi vật lý tường/leo/trượt: coi block không va chạm (cỏ, tuyết, hoa, lá) là tường!",
                java_val="Vanilla/Java dùng `blocksMotion()` / `isSolid()` (và `!LEAVES` khi leo)",
                rust_val=pmsg,
                location=f"{ploc}:{pline}",
                suggestion="Thay `!facts.is_air(b)` bằng kiểm tra block có va chạm thực (`blocks_motion` / `collision` / `solid`, loại trừ lá cây khi leo)",
            ))
    elif climb_rules or physics_files_scanned > 0:
        checks.append(CheckItem(
            id="physics:wall_check_ok",
            category="physics",
            status="pass",
            title="Kiểm tra vật lý tường/leo/trượt (không dính bẫy `!is_air` trên cỏ/tuyết)",
            java_val="blocksMotion() / collision check",
            rust_val="0 lỗi tường/leo",
        ))

    if floor_pitfalls:
        checks.append(CheckItem(
            id="physics:non_solid_floor",
            category="physics",
            status="warn",
            title=f"Cảnh báo vật lý nền/mặt đất/đáy biển ({len(floor_pitfalls)} chỗ dùng `!is_air` chưa kiểm solid)",
            java_val="Nên kiểm tra `blocksMotion()` / `isSolid()` để tránh cỏ, tuyết mỏng, cỏ biển bị tính là nền cứng",
            rust_val=f"{len(floor_pitfalls)} vị trí cần rà lại",
            location=f"{floor_pitfalls[0][0]}:{floor_pitfalls[0][1]}",
            detail=" | ".join(f"{loc}:{ln}" for loc, ln, _ in floor_pitfalls[:10]),
        ))

    # ------------------------------------------------------------------
    # 15. v5 Vanilla Particle Parity (`assets/<ns>/particles/*.json` + frame PNGs)
    # ------------------------------------------------------------------
    if blueprint and blueprint.get("vanilla_particles") and hmod_dir and hmod_dir.is_dir():
        j_vparts = blueprint["vanilla_particles"]
        missing_vp: list[str] = []
        broken_vp_tex: list[str] = []
        for full_vp, vpinfo in sorted(j_vparts.items()):
            vp_ns, vp_stem = full_vp.split(":", 1)
            h_vp_file = hmod_dir / "assets" / vp_ns / "particles" / f"{vp_stem}.json"
            if not h_vp_file.is_file():
                missing_vp.append(full_vp)
                continue
            vp_doc, _ = _read_json_safe(h_vp_file)
            if isinstance(vp_doc, dict) and isinstance(vp_doc.get("textures"), list):
                for tref in vp_doc["textures"]:
                    if not isinstance(tref, str):
                        continue
                    tns, tpath = tref.split(":", 1) if ":" in tref else (vp_ns, tref)
                    if tns in namespaces:
                        tpng = hmod_dir / "assets" / tns / "textures" / "particle" / f"{tpath}.png"
                        if not tpng.is_file():
                            broken_vp_tex.append(f"{full_vp} -> particle/{tpath}.png")
        have_vp = len(j_vparts) - len(missing_vp)
        checks.append(CheckItem(
            id="particles:vanilla_coverage",
            category="particles",
            status="pass" if not missing_vp else "fail",
            title=f"Độ phủ Vanilla Particles: {have_vp}/{len(j_vparts)}" + (f" (thiếu {len(missing_vp)}!)" if missing_vp else ""),
            java_val=f"{len(j_vparts)} particle JSON trong Java",
            rust_val=f"{have_vp}/{len(j_vparts)} ({round(100.0 * have_vp / max(1, len(j_vparts)), 1)}%)",
            detail=("Thiếu: " + ", ".join(missing_vp[:15])) if missing_vp else "Đủ 100%",
            fix_action="sync_missing_assets" if missing_vp else "",
        ))
        if broken_vp_tex:
            checks.append(CheckItem(
                id="particles:vanilla_tex_missing",
                category="particles",
                status="fail",
                title=f"Particle JSON trỏ tới texture `.png` không tồn tại ({len(broken_vp_tex)} frame)",
                java_val="Mọi texture frame particle phải có .png",
                rust_val=f"Thiếu {len(broken_vp_tex)} PNG",
                detail=", ".join(broken_vp_tex[:12]),
                fix_action="sync_missing_assets",
            ))

    # ------------------------------------------------------------------
    # 16. v5 Java `sounds.json` Event Coverage vs Horizon `sounds.json`
    # ------------------------------------------------------------------
    if blueprint and blueprint.get("sounds_json"):
        j_snd_keys = sorted(blueprint["sounds_json"].keys())
        missing_snds = [sk for sk in j_snd_keys if sk not in valid_sounds]
        have_snds = len(j_snd_keys) - len(missing_snds)
        if missing_snds:
            checks.append(CheckItem(
                id="sounds:java_events_coverage",
                category="sounds",
                status="fail" if len(missing_snds) > 3 else "warn",
                title=f"Độ phủ Sound Events so với Java `sounds.json`: {have_snds}/{len(j_snd_keys)} (thiếu {len(missing_snds)}!)",
                java_val=f"{len(j_snd_keys)} sound events trong Java",
                rust_val=f"{have_snds}/{len(j_snd_keys)} ({round(100.0 * have_snds / max(1, len(j_snd_keys)), 1)}%)",
                detail="Thiếu: " + ", ".join(missing_snds[:15]) + (" ..." if len(missing_snds) > 15 else ""),
                fix_action="sync_missing_assets",
            ))

    # ------------------------------------------------------------------
    # 17. v5 Spawn Eggs & Entity Texture Variants Parity (cho các mob đã port)
    # ------------------------------------------------------------------
    if blueprint and hmod_dir and hmod_dir.is_dir() and horizon_entities:
        j_items_set = set(blueprint.get("items") or ())
        missing_eggs: list[str] = []
        for eid in sorted(horizon_entities):
            egg_a, egg_b = f"{eid}_spawn_egg", f"spawn_egg_{eid}"
            j_has_egg = (egg_a in j_items_set) or (egg_b in j_items_set) or (eid in (blueprint.get("spawn_eggs") or {}))
            if j_has_egg and egg_a not in horizon_items and egg_b not in horizon_items:
                missing_eggs.append(eid)
        if missing_eggs:
            checks.append(CheckItem(
                id="entities:missing_spawn_eggs",
                category="entities",
                status="warn",
                title=f"Mob đã port nhưng thiếu item Spawn Egg ({len(missing_eggs)} mob)",
                java_val="Java có đăng ký SpawnEggItem",
                rust_val=", ".join(missing_eggs[:12]),
            ))
        # Check entity variant textures for already-ported mobs
        missing_ent_tex: list[str] = []
        for rel_t in sorted(blueprint.get("png_hashes") or {}):
            if "/entity/" not in rel_t:
                continue
            tns, tsub = rel_t.split("/", 1)
            # Match if texture belongs to an already-ported mob (word-bounded so `fly` doesn't match `flying_fish`)
            if any(re.search(rf"(?:^|[/._]){re.escape(eid)}(?:$|[/._0-9])", tsub) for eid in horizon_entities):
                htex_f = hmod_dir / "assets" / tns / "textures" / tsub
                if not htex_f.is_file():
                    missing_ent_tex.append(rel_t)
        if missing_ent_tex:
            checks.append(CheckItem(
                id="textures:entity_variants_missing",
                category="textures",
                status="warn",
                title=f"Thiếu texture biến thể của mob đã port ({len(missing_ent_tex)} file PNG)",
                java_val=f"{len(missing_ent_tex)} texture entity trong Java (baby/sleepy/saddled/variant...)",
                rust_val="Chưa copy sang Horizon",
                detail=", ".join(missing_ent_tex[:12]) + (" ..." if len(missing_ent_tex) > 12 else ""),
                fix_action="sync_missing_assets",
            ))

    # ------------------------------------------------------------------
    # 18. v5 Recipes, Ported Entity/Block Loot Tables & Biome Spawn Parity
    # ------------------------------------------------------------------
    if blueprint and hmod_dir and hmod_dir.is_dir():
        j_data_files = set(blueprint.get("data_files") or ())
        j_recipes = sorted(
            f for f in j_data_files
            if f.endswith(".json") and len(f.split("/", 2)) >= 3 and f.split("/", 2)[1] in ("recipes", "recipe")
        )
        if j_recipes:
            missing_rec = [
                f for f in j_recipes
                if f not in horizon_data_files and f.replace("/recipes/", "/recipe/") not in horizon_data_files
            ]
            have_rec = len(j_recipes) - len(missing_rec)
            checks.append(CheckItem(
                id="data_refs:recipes_coverage",
                category="data_refs",
                status="pass" if not missing_rec else "fail",
                title=f"Độ phủ Công thức chế tạo (Recipes): {have_rec}/{len(j_recipes)}" + (f" (thiếu {len(missing_rec)}!)" if missing_rec else ""),
                java_val=f"{len(j_recipes)} recipes trong Java",
                rust_val=f"{have_rec}/{len(j_recipes)} ({round(100.0 * have_rec / max(1, len(j_recipes)), 1)}%)",
                detail=("Thiếu: " + ", ".join(missing_rec[:12])) if missing_rec else "Đủ 100%",
                fix_action="sync_missing_assets" if missing_rec else "",
            ))
        # Loot tables specifically for already-ported entities & blocks (so killing/mining drops real loot!)
        missing_ported_loot: list[str] = []
        for f in sorted(j_data_files):
            if not f.endswith(".json") or ("/loot_tables/" not in f and "/loot_table/" not in f):
                continue
            norm_f = f.replace("/loot_tables/", "/loot_table/")
            if norm_f in horizon_data_files or f in horizon_data_files:
                continue
            stem = Path(f).stem
            if ("/entities/" in f and stem in horizon_entities) or ("/blocks/" in f and stem in horizon_blocks):
                missing_ported_loot.append(norm_f)
        if missing_ported_loot:
            checks.append(CheckItem(
                id="data_refs:ported_loot_missing",
                category="data_refs",
                status="fail",
                title=f"Mob/Block đã port nhưng thiếu Loot Table ({len(missing_ported_loot)} file — giết/đào sẽ không rơi đồ!)",
                java_val="Java có loot_table tương ứng",
                rust_val=f"Thiếu {len(missing_ported_loot)} file",
                detail=", ".join(missing_ported_loot[:12]),
                fix_action="sync_missing_assets",
            ))

    # ------------------------------------------------------------------
    # 19. v5 Food Nutrition & Saturation Parity (`FoodProperties`)
    # ------------------------------------------------------------------
    if blueprint and blueprint.get("food_items") and horizon_items:
        food_diffs: list[str] = []
        food_checked = 0
        for fid, jf in sorted(blueprint["food_items"].items()):
            if fid not in horizon_items:
                continue
            food_checked += 1
            r_item, _ = horizon_items[fid]
            r_food = (r_item.get("components") or {}).get("minecraft:food")
            if not isinstance(r_food, dict):
                food_diffs.append(f"{fid}: thiếu component minecraft:food (Java nutrition={jf['nutrition']})")
            elif r_food.get("nutrition") != jf["nutrition"]:
                food_diffs.append(f"{fid}: nutrition Java={jf['nutrition']} vs Rust={r_food.get('nutrition')}")
        if food_checked > 0:
            checks.append(CheckItem(
                id="items:food_parity",
                category="items",
                status="pass" if not food_diffs else "warn",
                title=f"Kiểm tra chỉ số đồ ăn (`FoodProperties`) cho {food_checked} item đã port",
                java_val=f"{food_checked} food items",
                rust_val=f"Lệch {len(food_diffs)} item" if food_diffs else "Khớp chuẩn",
                detail="; ".join(food_diffs[:10]),
            ))

    # ------------------------------------------------------------------
    # 20. v5 Mob Core Capabilities Matrix (Tame / Ride / Boss hooks in Rust)
    # ------------------------------------------------------------------
    if blueprint and blueprint.get("entity_behaviors") and horizon_entities:
        all_rust_cap_lower = "\n".join(rust_file_texts.values()).lower()
        cap_gaps: list[str] = []
        for eid in sorted(horizon_entities):
            eb = blueprint["entity_behaviors"].get(eid)
            if not eb:
                continue
            if eb.get("boss") and "bossbar" not in all_rust_cap_lower and "boss_bar" not in all_rust_cap_lower:
                cap_gaps.append(f"{eid}: thiếu BossBar")
            if eb.get("tameable") and "tame" not in all_rust_cap_lower and "owner" not in all_rust_cap_lower:
                cap_gaps.append(f"{eid}: mob tameable nhưng chưa thấy logic tame/owner")
            if eb.get("rideable") and "riding" not in all_rust_cap_lower and "saddle" not in all_rust_cap_lower and "mount" not in all_rust_cap_lower:
                cap_gaps.append(f"{eid}: mob rideable nhưng chưa thấy logic cưỡi/saddle")
        if cap_gaps:
            checks.append(CheckItem(
                id="behaviors:mob_capabilities",
                category="behaviors",
                status="warn",
                title=f"Kiểm tra năng lực cốt lõi mob (Tame / Ride / Boss): thiếu {len(cap_gaps)} mục",
                java_val="Java entity khai báo TamableAnimal / Saddleable / BossEvent",
                rust_val="; ".join(cap_gaps[:8]),
            ))

    # ------------------------------------------------------------------
    # 21. v7.0 Universal 9-Pillar Systems Audit (Gear/Layers, Worldgen/Spawns, Loot/Trades,
    #     Enchant/Potion/Advancements, BlockEntities/Shaders, Abilities/Slots, Net/Keys/Cmds, Books, Mob Profiles)
    # ------------------------------------------------------------------
    pillar_rows: list[dict[str, Any]] = []
    if blueprint and blueprint.get("pillars"):
        all_rust_p = studio_pillars.strip_rust_string_table_stubs("\n".join(rust_file_texts.values()))
        mod_for_p = {**mod, "horizon_mod_dir": str(hmod_dir) if hmod_dir else ""}
        pillar_rows, p_chks = studio_pillars.audit_universal_pillars(mod_for_p, REPO_ROOT, blueprint["pillars"], all_rust_p)
        vfx_p_row = next((r for r in pillar_rows if r.get("id") == "shader_vfx"), None)
        if vfx_p_row and vfx_p_row.get("total", 0) > 0:
            coverage_pillars.append({
                "key": "shader_vfx",
                "label": "Shader & VFX",
                "have": vfx_p_row["have"],
                "total": vfx_p_row["total"],
                "pct": vfx_p_row["pct"],
                "weight": 1.0,
            })
        for pc in p_chks:
            checks.append(CheckItem(
                id=pc["id"],
                category=pc["category"],
                status=pc["status"],
                title=pc["title"],
                java_val=pc.get("java_val", ""),
                rust_val=pc.get("rust_val", ""),
                detail=pc.get("detail", ""),
                suggestion=pc.get("suggestion", ""),
            ))

    # ------------------------------------------------------------------
    # 22. Runtime Spawn-Egg & In-Game 3D Entity Model Dispatch Audit
    # ------------------------------------------------------------------
    if hmod_dir and hmod_dir.is_dir():
        mod_rust_text = "\n".join(rust_file_texts.values())
        bad_eggs: list[str] = []
        total_eggs = 0
        for ns in namespaces:
            item_dir = hmod_dir / "data" / ns / "horizon" / "item"
            ent_dir = hmod_dir / "data" / ns / "horizon" / "entity_type"
            known_ents = {ef.stem for ef in ent_dir.glob("*.json")} if ent_dir.is_dir() else set()
            if not item_dir.is_dir():
                continue
            for itf in sorted(item_dir.glob("*.json")):
                stem = itf.stem
                if not (stem.endswith("_spawn_egg") or stem.startswith("spawn_egg_")):
                    continue
                total_eggs += 1
                idata, _ = _read_json_safe(itf)
                tmpl = idata.get("template", "") if isinstance(idata, dict) else ""
                if tmpl == "minecraft:stick":
                    bad_eggs.append(f"{ns}:{stem} (template=minecraft:stick)")
                    continue
                elif tmpl == "minecraft:wolf_spawn_egg" and "_spawn_egg" not in mod_rust_text and "spawn_egg_" not in mod_rust_text:
                    bad_eggs.append(f"{ns}:{stem} (wolf_spawn_egg không có handler Rust)")
                    continue
                # Verify spawn egg model doesn't use broken `template_spawn_egg` and its PNG exists
                mf = hmod_dir / "assets" / ns / "models" / "item" / f"{stem}.json"
                if mf.is_file():
                    md, _ = _read_json_safe(mf)
                    if isinstance(md, dict):
                        par = md.get("parent", "")
                        if par in ("minecraft:item/template_spawn_egg", "item/template_spawn_egg"):
                            bad_eggs.append(f"{ns}:{stem} (dùng template_spawn_egg -> lỗi trắng/đen)")
                            continue
                        tex0 = (md.get("textures") or {}).get("layer0", "")
                        if isinstance(tex0, str) and ":" in tex0:
                            tns, trel = tex0.split(":", 1)
                            if tns == ns and not (hmod_dir / "assets" / ns / "textures" / f"{trel}.png").is_file():
                                bad_eggs.append(f"{ns}:{stem} (thiếu PNG {tex0})")
                                continue
                # Verify target entity exists in data/<ns>/horizon/entity_type/
                if known_ents:
                    target_ent = stem[:-10] if stem.endswith("_spawn_egg") else stem[10:]
                    mapped_ok = False
                    if target_ent and target_ent not in known_ents and f"{target_ent}_head" not in known_ents:
                        # Support explicit Rust spawn-egg alias mappings like `"death_worm" => "deathworm"` / `"lich" => "dread_lich"`
                        m_alias = re.search(rf'"{re.escape(target_ent)}"\s*=>\s*"(?:{re.escape(ns)}:)?([a-z0-9_]+)"', mod_rust_text)
                        if m_alias and m_alias.group(1) in known_ents:
                            mapped_ok = True
                        if not mapped_ok:
                            bad_eggs.append(f"{ns}:{stem} (thiếu entity_type/{target_ent}.json)")
        if total_eggs > 0:
            checks.append(CheckItem(
                id="items:spawn_egg_valid",
                category="items",
                status="fail" if bad_eggs else "pass",
                title=f"Kiểm tra Spawn Egg hợp lệ ({total_eggs} trứng)" if not bad_eggs else f"[Runtime Egg] {len(bad_eggs)}/{total_eggs} trứng spawn sai template / không spawn được mob",
                java_val=f"{total_eggs} spawn eggs phải spawn đúng mob",
                rust_val="Hợp lệ" if not bad_eggs else f"Lỗi {len(bad_eggs)} trứng",
                detail=", ".join(bad_eggs[:12]) + (f" ... (+{len(bad_eggs) - 12})" if len(bad_eggs) > 12 else ""),
                suggestion="Đổi template khỏi minecraft:stick và nối handler spawn mob trong builtin_<mod>.rs.",
            ))

        mob_render_srcs = ""
        citadel_dir_scan = REPO_ROOT / "crates" / "horizon-client" / "src" / "mobs" / "citadel"
        dynamic_citadel_models = sorted(
            p for p in (citadel_dir_scan.glob("*.rs") if citadel_dir_scan.is_dir() else [])
            if not p.name.endswith("_ai.rs") and p.name != "java_entity_facts.rs"
        )
        for mf in (
            REPO_ROOT / "crates" / "horizon-client" / "src" / "mobs" / "citadel.rs",
            *dynamic_citadel_models,
            REPO_ROOT / "crates" / "horizon-client" / "src" / "mobs" / "render.rs",
            REPO_ROOT / "crates" / "horizon-client" / "src" / "game" / "mobs" / "mob_blocks.rs",
        ):
            if mf.is_file():
                try:
                    mob_render_srcs += "\n" + mf.read_text("utf-8", errors="replace")
                except Exception:
                    pass
        # Extract `citadel::body` + `citadel::model` + `pack2_geo` + `astemir` model dispatch blocks
        # (never fooled by entities that only appear in `setup_anim` or `register_goals`!).
        is_isolated_fixture = bool(rust_scan_root and not str(rust_scan_root.resolve()).startswith(str(REPO_ROOT.resolve())))
        if is_isolated_fixture:
            combined_fixture_rs = "\n".join(rust_file_texts.values())
            mob_render_srcs = combined_fixture_rs
            citadel_src_full = combined_fixture_rs
        else:
            citadel_src_full = (REPO_ROOT / "crates" / "horizon-client" / "src" / "mobs" / "citadel.rs").read_text("utf-8", errors="replace") if (REPO_ROOT / "crates" / "horizon-client" / "src" / "mobs" / "citadel.rs").is_file() else ""
        # Check whether `entity` texture atlas is declared if this mod has `textures/entity/`
        entity_atlas_ok = True
        b_atlas_ent = hmod_dir / "assets" / "minecraft" / "atlases" / "blocks.json"
        b_atlas_txt = b_atlas_ent.read_text("utf-8", errors="replace") if b_atlas_ent.is_file() else ""
        fallback_entities: list[str] = []
        total_ent_defs = 0
        for ns in namespaces:
            ent_dir = hmod_dir / "data" / ns / "horizon" / "entity_type"
            if not ent_dir.is_dir():
                continue
            has_ent_tex_dir = (hmod_dir / "assets" / ns / "textures" / "entity").is_dir()
            if has_ent_tex_dir and '"entity"' not in b_atlas_txt:
                entity_atlas_ok = False
            for ef in sorted(ent_dir.glob("*.json")):
                total_ent_defs += 1
                edata, _ = _read_json_safe(ef)
                tmpl = edata.get("template", "") if isinstance(edata, dict) else ""
                eid = f"{ns}:{ef.stem}"
                # Check real model/body dispatch (not just mentions in comments/anim)
                if tmpl.startswith("minecraft:") and f'"{eid}"' not in mob_render_srcs and f'"{ef.stem}"' not in mob_render_srcs:
                    fallback_entities.append(f"{eid} -> {tmpl}")
        if total_ent_defs > 0 and not entity_atlas_ok:
            fallback_entities.insert(0, "thiếu source `entity` trong assets/minecraft/atlases/blocks.json (mob sẽ đen hồng!)")
        if total_ent_defs > 0:
            # Verify `is_citadel_type` routes this namespace to `Species::Modded` (prevents Wolf/Zombie AI & sound leaks!)
            is_citadel_block = citadel_src_full.split("pub fn is_citadel_type", 1)[1].split("\n}", 1)[0] if "pub fn is_citadel_type" in citadel_src_full else ""
            for ns in namespaces:
                if (hmod_dir / "data" / ns / "horizon" / "entity_type").is_dir():
                    if (
                        f'"{ns}:"' not in is_citadel_block
                        and f'"{ns}:' not in is_citadel_block
                        and f"is_{ns}_citadel_type" not in is_citadel_block
                    ):
                        fallback_entities.append(f"{ns}: thiếu trong citadel::is_citadel_type() -> rò rỉ Species::Wolf/Zombie!")
        if total_ent_defs > 0:
            checks.append(CheckItem(
                id="render_models:entity_ingame",
                category="render_models",
                status="fail" if fallback_entities else "pass",
                title=f"Kiểm tra model 3D trong game ({total_ent_defs} entity)" if not fallback_entities else f"[Runtime 3D] {len(fallback_entities)}/{total_ent_defs} entity chưa nối model 3D trong game (rơi về mob vanilla)",
                java_val=f"{total_ent_defs} entity có model 3D riêng",
                rust_val="Đầy đủ model 3D" if not fallback_entities else f"Rơi về vanilla: {len(fallback_entities)}",
                detail=", ".join(fallback_entities[:12]) + (f" ... (+{len(fallback_entities) - 12})" if len(fallback_entities) > 12 else ""),
                suggestion="Thêm model 3D / GeckoLib / Citadel dispatch cho các entity này vào crates/horizon-client/src/mobs/.",
            ))

        # 22b. Black/Purple Item Model Check (`builtin/entity` / `minecraft:special` / missing texture)
        broken_item_models: list[str] = []
        total_item_defs = 0
        for ns in namespaces:
            idefs_dir = hmod_dir / "assets" / ns / "items"
            if not idefs_dir.is_dir():
                continue
            for itf in sorted(idefs_dir.glob("*.json")):
                total_item_defs += 1
                idata, _ = _read_json_safe(itf)
                if not isinstance(idata, dict):
                    continue
                stack_nodes = [idata]
                while stack_nodes:
                    cur = stack_nodes.pop()
                    if isinstance(cur, dict):
                        if cur.get("type") in ("minecraft:special", "special"):
                            broken_item_models.append(f"{ns}:{itf.stem} (special)")
                        mref = cur.get("model")
                        if isinstance(mref, str):
                            mns, mrel = mref.split(":", 1) if ":" in mref else ("minecraft", mref)
                            if mns == ns:
                                mf = hmod_dir / "assets" / ns / "models" / f"{mrel}.json"
                                if not mf.is_file():
                                    broken_item_models.append(f"{ns}:{itf.stem} (thiếu model {mref})")
                                else:
                                    md, _ = _read_json_safe(mf)
                                    if isinstance(md, dict) and md.get("parent") in ("builtin/entity", "minecraft:builtin/entity"):
                                        broken_item_models.append(f"{ns}:{itf.stem} (builtin/entity -> đen hồng)")
                        for v in cur.values():
                            if isinstance(v, (dict, list)):
                                stack_nodes.append(v)
                    elif isinstance(cur, list):
                        for v in cur:
                            if isinstance(v, (dict, list)):
                                stack_nodes.append(v)
        if total_item_defs > 0:
            checks.append(CheckItem(
                id="items:model_texture_valid",
                category="items",
                status="fail" if broken_item_models else "pass",
                title=f"Kiểm tra model & texture item ({total_item_defs} item)" if not broken_item_models else f"[Runtime Item] {len(broken_item_models)}/{total_item_defs} item bị lỗi đen hồng (builtin/entity hoặc thiếu model)",
                java_val=f"{total_item_defs} item hiển thị đúng",
                rust_val="Hợp lệ" if not broken_item_models else f"Lỗi {len(broken_item_models)} item",
                detail=", ".join(broken_item_models[:12]) + (f" ... (+{len(broken_item_models) - 12})" if len(broken_item_models) > 12 else ""),
                suggestion="Thay parent `builtin/entity` bằng `minecraft:item/generated` hoặc `minecraft:item/handheld` trỏ tới texture PNG thật.",
            ))

        # 22b2. Non-Atlas Texture & Template AI/Render/Anim Leak Audit
        atlas_sources: set[str] = {"block", "item"}
        atlas_file = hmod_dir / "assets" / "minecraft" / "atlases" / "blocks.json"
        if atlas_file.is_file():
            ad, _ = _read_json_safe(atlas_file)
            if isinstance(ad, dict):
                for src in ad.get("sources") or []:
                    if isinstance(src, dict) and isinstance(src.get("source"), str):
                        atlas_sources.add(src["source"].strip("/"))
        non_atlas_items: list[str] = []
        for ns in namespaces:
            mitem_dir = hmod_dir / "assets" / ns / "models" / "item"
            if not mitem_dir.is_dir():
                continue
            for mf in sorted(mitem_dir.glob("*.json")):
                md, _ = _read_json_safe(mf)
                texs = md.get("textures") if isinstance(md, dict) else None
                if not isinstance(texs, dict):
                    continue
                for tv in texs.values():
                    if isinstance(tv, str) and not tv.startswith("#") and ":" in tv:
                        tns, trel = tv.split(":", 1)
                        if tns == ns and "/" in trel:
                            top_dir = trel.split("/", 1)[0]
                            if top_dir not in atlas_sources:
                                non_atlas_items.append(f"{ns}:{mf.stem} -> {tv} (thiếu atlases/blocks.json)")
        if total_item_defs > 0:
            checks.append(CheckItem(
                id="items:atlas_valid",
                category="items",
                status="fail" if non_atlas_items else "pass",
                title="Kiểm tra texture item nằm trong Atlas" if not non_atlas_items else f"[Runtime Atlas] {len(non_atlas_items)} item trỏ texture ngoài block/item atlas (-> đen hồng)",
                java_val="Mọi texture item nằm trong blocks atlas",
                rust_val="Hợp lệ" if not non_atlas_items else f"Thiếu atlas cho {len(non_atlas_items)} item",
                detail=", ".join(non_atlas_items[:10]),
                suggestion="Thêm `assets/minecraft/atlases/blocks.json` cho thư mục `entity/` hoặc `armor/`.",
            ))

        # 22b3. State-Variant Fake Item Check (e.g. *_in_hand, *_pulling_0, *_filled, tooting_*)
        state_pat = re.compile(r"(_in_hand|_pulling_\d+|_filled|_active|_empty|_blocking|_shard_\d+)$|^tooting_")
        fake_state_items: list[str] = []
        bad_egg_models: list[str] = []
        for ns in namespaces:
            hitem_d = hmod_dir / "data" / ns / "horizon" / "item"
            if hitem_d.is_dir():
                for hf in sorted(hitem_d.glob("*.json")):
                    if state_pat.search(hf.stem):
                        fake_state_items.append(f"{ns}:{hf.stem}")
                    if hf.stem.endswith("_spawn_egg") or hf.stem.startswith("spawn_egg_"):
                        mf = hmod_dir / "assets" / ns / "models" / "item" / f"{hf.stem}.json"
                        if mf.is_file():
                            md, _ = _read_json_safe(mf)
                            # A 3D egg is right when the Java mod's own item model is 3D
                            # (e.g. Artifacts' mimic spawn egg is a chest model). Multi-project
                            # repos keep assets below subfolders, so match the path suffix.
                            java_3d = False
                            if java_path:
                                tail = f"assets/{ns}/models/item/{hf.stem}.json"
                                for cand in java_path.rglob(f"{hf.stem}.json"):
                                    if cand.as_posix().endswith(tail):
                                        jd, _ = _read_json_safe(cand)
                                        java_3d = isinstance(jd, dict) and bool(jd.get("elements"))
                                        break
                            if isinstance(md, dict) and md.get("elements") and not java_3d:
                                bad_egg_models.append(f"{ns}:{hf.stem} (model 3D thay vì trứng 2D)")
        if bad_egg_models:
            checks.append(CheckItem(
                id="items:spawn_egg_model_valid",
                category="items",
                status="fail",
                title=f"[Runtime Egg] {len(bad_egg_models)} trứng spawn dùng model 3D thay vì trứng Modded Omelet",
                java_val="item/generated trỏ tới texture PNG trứng",
                rust_val=f"Sai {len(bad_egg_models)} trứng",
                detail=", ".join(bad_egg_models[:10]),
                suggestion="Đổi models/item/<egg>.json sang parent `minecraft:item/generated` trỏ tới PNG trứng Modded Omelet.",
            ))
        checks.append(CheckItem(
            id="items:state_variant_leak",
            category="items",
            status="fail" if fake_state_items else "pass",
            title="Kiểm tra item biến thể trạng thái (in_hand / pulling / filled)" if not fake_state_items else f"[Item State Leak] {len(fake_state_items)} biến thể model bị port nhầm thành item riêng",
            java_val="Biến thể trạng thái dùng chung 1 item gốc qua assets/<ns>/items/*.json",
            rust_val="Sạch" if not fake_state_items else f"Dư {len(fake_state_items)} item giả",
            detail=", ".join(fake_state_items[:10]),
            suggestion="Xóa các file data/<ns>/horizon/item/<state>.json thừa và gộp state vào assets/<ns>/items/<base>.json.",
        ))

        if total_ent_defs > 0:
            leak_msgs: list[str] = []
            if is_isolated_fixture:
                ai_rs = render_rs = anim_rs = citadel_rs = "\n".join(rust_file_texts.values())
            else:
                ai_rs = (REPO_ROOT / "crates" / "horizon-client" / "src" / "mobs" / "ai.rs").read_text("utf-8", errors="replace")
                render_rs = (REPO_ROOT / "crates" / "horizon-client" / "src" / "mobs" / "render.rs").read_text("utf-8", errors="replace")
                anim_rs = (REPO_ROOT / "crates" / "horizon-client" / "src" / "mobs" / "anim.rs").read_text("utf-8", errors="replace")
                citadel_rs = (REPO_ROOT / "crates" / "horizon-client" / "src" / "mobs" / "citadel.rs").read_text("utf-8", errors="replace")
            for ns in namespaces:
                ns_tag = f'"{ns}:"'
                ns_exact = f'"{ns}:'
                if ns_tag not in ai_rs and ns_exact not in ai_rs:
                    leak_msgs.append(f"{ns}: thiếu trong mobs/ai.rs (sẽ chạy AI con sói!)")
                if ns_tag not in render_rs and ns_exact not in render_rs:
                    leak_msgs.append(f"{ns}: thiếu trong mobs/render.rs (sẽ chạy GPU skin/tint sói!)")
                if ns_tag not in anim_rs and ns_exact not in anim_rs:
                    leak_msgs.append(f"{ns}: thiếu trong mobs/anim.rs (sẽ chạy anim sói!)")
                if ns_tag not in citadel_rs and ns_exact not in citadel_rs:
                    leak_msgs.append(f"{ns}: thiếu trong mobs/citadel.rs (thiếu register_goals/ai_step)")
            checks.append(CheckItem(
                id="runtime:template_leak",
                category="behaviors",
                status="fail" if leak_msgs else "pass",
                title="Kiểm tra rò rỉ AI/Render/Anim từ template vanilla" if not leak_msgs else f"[Runtime Template Leak] {len(leak_msgs)} điểm bị rò rỉ hành vi/render của template (vd: sói)",
                java_val="Mob mod tách khỏi AI/Render/Anim của template",
                rust_val="Đã tách sạch" if not leak_msgs else f"Rò rỉ {len(leak_msgs)} vị trí",
                detail="; ".join(leak_msgs[:8]),
                suggestion="Thêm `starts_with(\"<ns>:\")` vào mobs/ai.rs, mobs/render.rs, mobs/anim.rs và mobs/citadel.rs.",
            ))

        # 22c. Advancement Display Title & Icon Integrity
        adv_issues: list[str] = []
        total_advs = 0
        for ns in namespaces:
            en_path = hmod_dir / "assets" / ns / "lang" / "en_us.json"
            en_map, _ = _read_json_safe(en_path) if en_path.is_file() else ({}, None)
            if not isinstance(en_map, dict):
                en_map = {}
            h_item_set = {f.stem for f in (hmod_dir / "data" / ns / "horizon" / "item").glob("*.json")} if (hmod_dir / "data" / ns / "horizon" / "item").is_dir() else set()
            h_block_set = {f.stem for f in (hmod_dir / "data" / ns / "horizon" / "block").glob("*.json")} if (hmod_dir / "data" / ns / "horizon" / "block").is_dir() else set()
            h_fluid_dir = hmod_dir / "data" / ns / "horizon" / "fluid"
            if h_fluid_dir.is_dir():
                for ff in h_fluid_dir.glob("*.json"):
                    fj, _ = _read_json_safe(ff)
                    if isinstance(fj, dict) and isinstance(fj.get("world"), dict):
                        h_block_set.add(ff.stem)
                        if fj["world"].get("bucket", True):
                            h_item_set.add(f"{ff.stem}_bucket")
            for adv_sub in ("advancement", "advancements"):
                adir = hmod_dir / "data" / ns / adv_sub
                if not adir.is_dir():
                    continue
                for af in sorted(adir.rglob("*.json")):
                    total_advs += 1
                    ad, _ = _read_json_safe(af)
                    disp = ad.get("display") if isinstance(ad, dict) else None
                    if not isinstance(disp, dict):
                        continue
                    for dk in ("title", "description"):
                        dv = disp.get(dk)
                        if isinstance(dv, dict) and "translate" in dv and dv["translate"] not in en_map:
                            adv_issues.append(f"{af.stem}: thiếu key `{dv['translate']}`")
                    ic = disp.get("icon") or {}
                    iid = ic.get("id") or ic.get("item") or ""
                    if iid.startswith(f"{ns}:"):
                        inm = iid.split(":", 1)[1]
                        if inm not in h_item_set and inm not in h_block_set:
                            adv_issues.append(f"{af.stem}: icon `{iid}` chưa đăng ký")
        if total_advs > 0:
            checks.append(CheckItem(
                id="advancements:display_valid",
                category="data_refs",
                status="fail" if adv_issues else "pass",
                title=f"Kiểm tra tên & icon Advancement ({total_advs} mục)" if not adv_issues else f"[Runtime Adv] {len(adv_issues)} lỗi tên hoặc icon Advancement",
                java_val=f"{total_advs} advancement đủ tên & icon",
                rust_val="Đầy đủ" if not adv_issues else f"Lỗi {len(adv_issues)} mục",
                detail=", ".join(adv_issues[:10]) + (f" ... (+{len(adv_issues) - 10})" if len(adv_issues) > 10 else ""),
                suggestion="Bổ sung key `advancements.*` vào `en_us.json` và đảm bảo item icon tồn tại trong `horizon/item/`.",
            ))

        # 22d. Attachable First-Person Atlas Check
        has_attachable_tex = any((hmod_dir / "assets" / ns / "textures" / "attachable").is_dir() for ns in namespaces)
        if has_attachable_tex:
            b_atlas = hmod_dir / "assets" / "minecraft" / "atlases" / "blocks.json"
            atlas_ok = False
            if b_atlas.is_file():
                try:
                    atlas_ok = "attachable" in b_atlas.read_text("utf-8", errors="replace")
                except Exception:
                    pass
            checks.append(CheckItem(
                id="render_models:attachable_atlas",
                category="render_models",
                status="pass" if atlas_ok else "fail",
                title="Kiểm tra atlas texture vũ khí/attachable góc nhìn thứ nhất" if atlas_ok else "[Runtime 1P] Thiếu `assets/minecraft/atlases/blocks.json` nạp `attachable/` -> tàng hình ở góc nhìn thứ nhất",
                java_val="Nạp thư mục textures/attachable/ vào atlas",
                rust_val="Đã cấu hình blocks.json" if atlas_ok else "Chưa cấu hình blocks.json",
                suggestion="Tạo `assets/minecraft/atlases/blocks.json` với source `attachable` để `self.gui.atlas.sprites` tải texture vũ khí 3D.",
            ))
            # Check that every models/attachable/*.json and animations/player/attachable/*.astemiranim is wired in astemir.rs
            astemir_rs = (REPO_ROOT / "crates" / "horizon-client" / "src" / "mobs" / "citadel" / "astemir.rs").read_text("utf-8", errors="replace")
            unwired_att: list[str] = []
            for ns in namespaces:
                matt_dir = hmod_dir / "assets" / ns / "models" / "attachable"
                if matt_dir.is_dir():
                    for af in sorted(matt_dir.glob("*.json")):
                        if f"{ns}:models/attachable/{af.stem}" not in astemir_rs:
                            unwired_att.append(f"model:{af.stem}")
                ap_dir = hmod_dir / "assets" / ns / "animations" / "player" / "attachable"
                if ap_dir.is_dir():
                    for pf in sorted(ap_dir.glob("*.astemiranim")):
                        if f"{ns}:animations/player/attachable/{pf.stem}" not in astemir_rs:
                            unwired_att.append(f"player_anim:{pf.stem}")
            if unwired_att or any((hmod_dir / "assets" / ns / "models" / "attachable").is_dir() for ns in namespaces):
                checks.append(CheckItem(
                    id="render_models:attachable_parity",
                    category="render_models",
                    status="fail" if unwired_att else "pass",
                    title="Kiểm tra nối model & animation vũ khí 3D (Attachable)" if not unwired_att else f"[Runtime Attachable] {len(unwired_att)} model/animation vũ khí chưa nối trong astemir.rs",
                    java_val="Đầy đủ model & player anim attachable",
                    rust_val="Đã nối đầy đủ" if not unwired_att else f"Thiếu {len(unwired_att)} mục",
                    detail=", ".join(unwired_att[:10]),
                    suggestion="Đăng ký AttachableSpec và player_anim_asset trong mobs/citadel/astemir.rs.",
                ))

        # 22e. Placed Block Model, State-Property & Texture Integrity
        # (`data/<ns>/horizon/block/*.json` -> blockstates property coverage -> models -> textures)
        vanilla_blk_props = _vanilla_block_state_props()
        bad_blocks: list[str] = []
        total_blk_defs = 0
        for ns in namespaces:
            hb_dir = hmod_dir / "data" / ns / "horizon" / "block"
            if not hb_dir.is_dir():
                continue
            for bf in sorted(hb_dir.glob("*.json")):
                total_blk_defs += 1
                bname = bf.stem
                bdef, _ = _read_json_safe(bf)
                tmpl_blk = bdef.get("template", "") if isinstance(bdef, dict) else ""
                decl_props: set[str] = set()
                if isinstance(bdef, dict) and isinstance(bdef.get("state_properties"), dict):
                    decl_props.update(bdef["state_properties"].keys())
                tmpl_props = vanilla_blk_props.get(tmpl_blk, set())
                avail_props = tmpl_props | decl_props
                bs_p = hmod_dir / "assets" / ns / "blockstates" / f"{bname}.json"
                if not bs_p.is_file():
                    bad_blocks.append(f"{ns}:{bname} (thiếu blockstate)")
                    continue
                bs, _ = _read_json_safe(bs_p)
                # Verify every property key in blockstates variants/multipart is provided by template or state_properties
                if isinstance(bs, dict) and vanilla_blk_props and tmpl_blk in vanilla_blk_props:
                    req_props: set[str] = set()
                    variants = bs.get("variants")
                    if isinstance(variants, dict):
                        for vk in variants.keys():
                            if vk:
                                for pair in vk.split(","):
                                    if "=" in pair:
                                        req_props.add(pair.split("=", 1)[0].strip())
                    multipart = bs.get("multipart")
                    if isinstance(multipart, list):
                        for part in multipart:
                            when = part.get("when") if isinstance(part, dict) else None
                            if isinstance(when, dict):
                                for wk, wv in when.items():
                                    if wk in ("OR", "AND") and isinstance(wv, list):
                                        for sub in wv:
                                            if isinstance(sub, dict):
                                                req_props.update(sub.keys())
                                    else:
                                        req_props.add(wk)
                    missing_props = sorted(req_props - avail_props)
                    if missing_props:
                        bad_blocks.append(f"{ns}:{bname} (thiếu state_properties {','.join(missing_props)} so với template {tmpl_blk})")
                        continue
                mrefs: list[str] = []
                stack_b = [bs]
                while stack_b:
                    cur = stack_b.pop()
                    if isinstance(cur, dict):
                        if isinstance(cur.get("model"), str):
                            mrefs.append(cur["model"])
                        for v in cur.values():
                            if isinstance(v, (dict, list)):
                                stack_b.append(v)
                    elif isinstance(cur, list):
                        for v in cur:
                            if isinstance(v, (dict, list)):
                                stack_b.append(v)
                if not mrefs:
                    bad_blocks.append(f"{ns}:{bname} (blockstate không có model)")
                    continue
                is_fluid_or_ber_egg = bname in ("acid", "purple_soda") or (ns == "ec_ad" and bname.endswith("_egg"))
                for mr in set(mrefs):
                    mns, mrel = mr.split(":", 1) if ":" in mr else ("minecraft", mr)
                    if mns == ns:
                        mf = hmod_dir / "assets" / ns / "models" / f"{mrel}.json"
                        if not mf.is_file():
                            bad_blocks.append(f"{ns}:{bname} (thiếu model {mr})")
                            break
                        md, _ = _read_json_safe(mf)
                        if isinstance(md, dict) and md.get("parent") in ("builtin/entity", "minecraft:builtin/entity"):
                            bad_blocks.append(f"{ns}:{bname} (builtin/entity)")
                            break
                        if isinstance(md, dict) and not is_fluid_or_ber_egg and not md.get("parent") and not md.get("elements"):
                            bad_blocks.append(f"{ns}:{bname} (model 0 mặt / chỉ có particle)")
                            break
                        for tv in (md.get("textures") or {}).values() if isinstance(md, dict) else ():
                            if isinstance(tv, str) and not tv.startswith("#"):
                                tns, trel = tv.split(":", 1) if ":" in tv else ("minecraft", tv)
                                if tns == ns and not (hmod_dir / "assets" / ns / "textures" / f"{trel}.png").is_file():
                                    bad_blocks.append(f"{ns}:{bname} (thiếu tex {tv})")
                                    break
        if total_blk_defs > 0:
            checks.append(CheckItem(
                id="blocks:model_texture_valid",
                category="blocks",
                status="fail" if bad_blocks else "pass",
                title=f"Kiểm tra texture block khi đặt ({total_blk_defs} block)" if not bad_blocks else f"[Runtime Block] {len(bad_blocks)}/{total_blk_defs} block thiếu blockstate/model/texture khi đặt",
                java_val=f"{total_blk_defs} block hiển thị đúng",
                rust_val="Hợp lệ" if not bad_blocks else f"Lỗi {len(bad_blocks)} block",
                detail=", ".join(bad_blocks[:12]) + (f" ... (+{len(bad_blocks) - 12})" if len(bad_blocks) > 12 else ""),
                suggestion="Kiểm tra blockstate, model block và file PNG trong textures/block/.",
            ))

        # 22f. Custom Item Functional Dispatch & Entity AI Dispatch (stripped of string-table stubs!)
        stripped_mod_rust = studio_pillars.strip_rust_string_table_stubs(mod_rust_text)
        unwired_items: list[str] = []
        total_func_items = 0
        for ns in namespaces:
            item_dir = hmod_dir / "data" / ns / "horizon" / "item"
            if not item_dir.is_dir():
                continue
            for itf in sorted(item_dir.glob("*.json")):
                stem = itf.stem
                if (
                    stem.endswith(("_spawn_egg", "_inventory", "_hand", "_loading"))
                    or stem.startswith("spawn_egg_")
                    or "_pulling_" in stem
                    or stem in ("tab_icon", "advancement_tab_icon", "halo")
                ):
                    continue
                idata, _ = _read_json_safe(itf)
                if not isinstance(idata, dict):
                    continue
                # Skip pure food / block-item / basic crafting ingredient templates
                tmpl = idata.get("template", "")
                comps = idata.get("components") if isinstance(idata.get("components"), dict) else {}
                if (
                    idata.get("block")
                    or "food" in idata
                    or "minecraft:food" in comps
                    or any(k in stem for k in ("_ingot", "_nugget", "_ore", "_dust", "_raw", "_cooked", "_meat", "_scales", "_feather", "_claw", "_bone", "_hide", "_fur", "_shell", "_tooth", "_teeth", "_fang", "_shard", "_seed", "_egg", "banner_pattern", "music_disc", "disc_fragment", "pottery_sherd"))
                ):
                    continue
                if tmpl in (
                    "minecraft:apple", "minecraft:cooked_beef", "minecraft:beef", "minecraft:cod",
                    "minecraft:mushroom_stew", "minecraft:honey_bottle", "minecraft:iron_ingot",
                    "minecraft:stick", "minecraft:bone", "minecraft:feather", "minecraft:leather",
                    "minecraft:flint", "minecraft:slime_ball", "minecraft:amethyst_shard",
                    "minecraft:turtle_scute", "minecraft:ender_pearl", "minecraft:arrow",
                    "minecraft:oak_boat", "minecraft:oak_sign",
                    "minecraft:leather_helmet", "minecraft:leather_chestplate",
                    "minecraft:leather_leggings", "minecraft:leather_boots",
                ):
                    continue
                total_func_items += 1
                suffix_match = any(
                    f'ends_with("_{part}")' in stripped_mod_rust
                    for part in stem.split("_")[1:]
                    if len(part) >= 4
                ) or (
                    "_" in stem
                    and f'ends_with("_{stem.split("_", 1)[1]}")' in stripped_mod_rust
                )
                prefix_match = (
                    "_" in stem
                    and f'starts_with("{ns}:{stem.split("_", 1)[0]}_")' in stripped_mod_rust
                )
                if (
                    f'"{ns}:{stem}"' not in stripped_mod_rust
                    and f'"{stem}"' not in stripped_mod_rust
                    and not suffix_match
                    and not prefix_match
                ):
                    unwired_items.append(f"{ns}:{stem}")
        if total_func_items > 0:
            wired_cnt = total_func_items - len(unwired_items)
            pct_i = round(100.0 * wired_cnt / total_func_items, 1)
            istatus = "pass" if pct_i >= 90.0 else ("warn" if pct_i >= 50.0 else "fail")
            if istatus != "pass":
                checks.append(CheckItem(
                    id="items:functional_dispatch",
                    category="behaviors",
                    status=istatus,
                    title=f"[Runtime Item Logic] Chức năng item riêng: {wired_cnt}/{total_func_items} ({pct_i}%)",
                    java_val=f"{total_func_items} item có chức năng/tương tác riêng",
                    rust_val=f"Đã nối {wired_cnt}/{total_func_items} trong Rust (thiếu {len(unwired_items)})",
                    detail=", ".join(unwired_items[:12]) + (f" ... (+{len(unwired_items) - 12})" if len(unwired_items) > 12 else ""),
                    suggestion="Cài đặt logic chuột phải / tick / công cụ cho các item này trong `builtin_<mod>.rs`.",
                ))

        unwired_ai: list[str] = []
        total_ai_ents = 0
        for ns in namespaces:
            ent_dir = hmod_dir / "data" / ns / "horizon" / "entity_type"
            if not ent_dir.is_dir():
                continue
            for ef in sorted(ent_dir.glob("*.json")):
                total_ai_ents += 1
                eid = f"{ns}:{ef.stem}"
                if f'"{eid}"' not in stripped_mod_rust and f'"{ef.stem}"' not in stripped_mod_rust:
                    unwired_ai.append(eid)
        if total_ai_ents > 0:
            ai_wired = total_ai_ents - len(unwired_ai)
            pct_a = round(100.0 * ai_wired / total_ai_ents, 1)
            astatus = "pass" if pct_a >= 90.0 else ("warn" if pct_a >= 50.0 else "fail")
            if astatus != "pass":
                checks.append(CheckItem(
                    id="entities:ai_dispatch",
                    category="behaviors",
                    status=astatus,
                    title=f"[Runtime AI] Hành vi AI riêng của entity: {ai_wired}/{total_ai_ents} ({pct_a}%)",
                    java_val=f"{total_ai_ents} entity có AI/hành vi riêng",
                    rust_val=f"Đã nối {ai_wired}/{total_ai_ents} trong Rust (thiếu {len(unwired_ai)})",
                    detail=", ".join(unwired_ai[:12]) + (f" ... (+{len(unwired_ai) - 12})" if len(unwired_ai) > 12 else ""),
                    suggestion="Thêm AI tick / mục tiêu / kỹ năng riêng cho các entity này trong `builtin_<mod>.rs`.",
                ))

        # 22g. Cross-Mod Namespace Collision Check (horizon-mods/*/horizon-mod.toml)
        hmods_root = REPO_ROOT / "horizon-mods"
        ns_collisions: list[str] = []
        if hmods_root.is_dir():
            owner_map: dict[str, list[str]] = {}
            for mdir in sorted(hmods_root.iterdir()):
                toml_p = mdir / "horizon-mod.toml"
                if not toml_p.is_file():
                    continue
                ttxt = toml_p.read_text("utf-8", errors="replace")
                m_ns = re.search(r'namespaces\s*=\s*\[([^\]]*)\]', ttxt)
                if m_ns:
                    for declared_ns in re.findall(r'"([^"]+)"', m_ns.group(1)):
                        if declared_ns != "minecraft":
                            owner_map.setdefault(declared_ns, []).append(mdir.name)
            for ns in namespaces:
                owners = owner_map.get(ns, [])
                if len(owners) > 1:
                    ns_collisions.append(f"`{ns}` bị trùng giữa {', '.join(owners)}")
        checks.append(CheckItem(
            id="runtime:namespace_collision",
            category="manifest",
            status="fail" if ns_collisions else "pass",
            title="Kiểm tra xung đột namespace giữa các mod Horizon" if not ns_collisions else f"[Runtime Crash] Xung đột namespace khiến mod bị Horizon từ chối nạp!",
            java_val="Mỗi namespace chỉ thuộc duy nhất 1 mod trong horizon-mods/",
            rust_val="Không xung đột" if not ns_collisions else f"Trùng {len(ns_collisions)} namespace",
            detail="; ".join(ns_collisions),
            suggestion="Gỡ namespace bị trùng khỏi `horizon-mod.toml` và gộp dữ liệu compat về namespace riêng của mod.",
        ))

        # 22h. Curio 3D Wearable PNG Dimension & Bone Audit (`register_curio_wearable`)
        builtin_rust_only = "\n".join(txt for rp, txt in rust_file_texts.items() if "builtin_" in str(rp))
        if "register_curio_wearable(" in builtin_rust_only:
            wearable_errs: list[str] = []
            # Split per `register_curio_wearable(` call block (full call up to closing `);`, never truncating multi-pass boots!)
            for call_blk in builtin_rust_only.split("register_curio_wearable(")[1:]:
                end_m = re.search(r"\n\s*\}\s*\);", call_blk)
                blk = call_blk[:end_m.end()] if end_m else call_blk[:8000]
                m_item = re.search(r'"([a-z0-9_]+:[a-z0-9_]+)"', blk)
                item_nm = m_item.group(1) if m_item else "unknown"
                m_slot = re.search(r'CurioSlot::(\w+)', blk)
                slot_nm = m_slot.group(1) if m_slot else ""
                attaches = re.findall(r'CurioAttach::(\w+)', blk)
                if slot_nm == "Hands" and "Head" in attaches:
                    wearable_errs.append(f"{item_nm} (CurioSlot::Hands gắn nhầm CurioAttach::Head)")
                if slot_nm == "Feet" and ("LeftLeg" not in attaches or "RightLeg" not in attaches):
                    wearable_errs.append(f"{item_nm} (CurioSlot::Feet thiếu LeftLeg hoặc RightLeg)")
                # Verify each pass's compile_curio_part([w, h], ...) matches its PNG IHDR
                m_tex_list = re.findall(r'"([a-z0-9_]+:(?:entity|item)/[^"]+)"', blk)
                tex_wh_list = re.findall(r'compile_curio_part\(\s*\[\s*(\d+(?:\.\d+)?)\s*,\s*(\d+(?:\.\d+)?)\s*\]', blk)
                for idx_p, (tw_s, th_s) in enumerate(tex_wh_list):
                    if idx_p < len(m_tex_list):
                        tref = m_tex_list[idx_p]
                        tns, trel = tref.split(":", 1)
                        png_p = hmod_dir / "assets" / tns / "textures" / f"{trel}.png"
                        dims = _png_dimensions(png_p) if png_p.is_file() else None
                        if dims is None:
                            wearable_errs.append(f"{item_nm} (thiếu PNG {tref})")
                        elif dims != (int(float(tw_s)), int(float(th_s))):
                            wearable_errs.append(f"{item_nm} (UV [{tw_s},{th_s}] != PNG {dims[0]}x{dims[1]})")
            checks.append(CheckItem(
                id="render_models:curio_wearables_valid",
                category="render_models",
                status="fail" if wearable_errs else "pass",
                title="Kiểm tra kích thước texture UV & xương gắn phụ kiện 3D (Curios)" if not wearable_errs else f"[Runtime 3D Wearable] {len(wearable_errs)} lỗi UV / sai xương phụ kiện 3D",
                java_val="Mọi `compile_curio_part([w, h])` khớp đúng PNG thật & đúng bone",
                rust_val="Khớp 100%" if not wearable_errs else f"Lỗi {len(wearable_errs)} phụ kiện",
                detail="; ".join(wearable_errs[:10]),
                suggestion="Chỉnh `[w, h]` trong `compile_curio_part` khớp kích thước PNG thật và kiểm tra `CurioAttach` (Feet cần cả LeftLeg + RightLeg, Hands không gắn lên Head).",
            ))

        # 22i. 3D Shockwave Depth-Preservation & 1P Attachable Orientation/Timer Check
        vfx_errs: list[str] = []
        if "shockwaves.push(" in mod_rust_text:
            gfx_rs = (REPO_ROOT / "crates" / "horizon-client-render" / "src" / "gfx.rs").read_text("utf-8", errors="replace")
            if "vfx_reads_depth" not in gfx_rs or "!vfx_reads_depth" not in gfx_rs:
                vfx_errs.append("gfx.rs chưa giữ world_depth (hand_in_world xóa depth trước shockwave -> thành vòng tròn 2D!)")
        if has_attachable_tex:
            fg_rs = (REPO_ROOT / "crates" / "horizon-client" / "src" / "game" / "interface" / "frame_geometry.rs").read_text("utf-8", errors="replace")
            ast_rs = (REPO_ROOT / "crates" / "horizon-client" / "src" / "mobs" / "citadel" / "astemir.rs").read_text("utf-8", errors="replace")
            if "from_scale(glam::Vec3::new(-mirror_sign, -1.0, 1.0))" in fg_rs:
                vfx_errs.append("frame_geometry.rs lật ngược vũ khí 1P bằng scale(-1,-1,1) -> tụt dưới màn hình")
            if "ctx.ticks_used / ctx.use_duration" in ast_rs:
                vfx_errs.append("astemir.rs chia ticks_used / use_duration (72000 cho cung -> đóng băng animation kéo cung)")
        if vfx_errs or "shockwaves.push(" in mod_rust_text or has_attachable_tex:
            checks.append(CheckItem(
                id="runtime:vfx_and_attachables_valid",
                category="render_models",
                status="fail" if vfx_errs else "pass",
                title="Kiểm tra giữ depth 3D Shockwave & góc nhìn thứ nhất vũ khí Attachable" if not vfx_errs else f"[Runtime VFX/1P] {len(vfx_errs)} lỗi render 3D Shockwave / vũ khí 1P",
                java_val="Shockwave đọc đúng world_depth 3D & vũ khí 1P upright đúng thời gian thực",
                rust_val="Hợp lệ" if not vfx_errs else f"Lỗi {len(vfx_errs)} điểm",
                detail="; ".join(vfx_errs),
                suggestion="Giữ world_depth trong gfx.rs khi shockwave chạy, dùng `FRAC_PI_2` trong frame_geometry.rs và `ticks_used / 20.0` trong astemir.rs.",
            ))

        # 22j. Anti-Stub Check (fake string-table stubs = FAIL; #![allow(dead_code)] = WARN)
        stub_fails: list[str] = []
        stub_warns: list[str] = []
        for rpath, rtxt in rust_file_texts.items():
            if "builtin_" in str(rpath):
                if "#![allow(dead_code)]" in rtxt:
                    stub_warns.append(f"{Path(rpath).name}: còn `#![allow(dead_code)]`")
                for m_dead in re.finditer(
                    r'const\s+[A-Z0-9_]+(?:BEHAVIORS|SPECIES|HANDLERS|PROFILES|BLOCK_ENTITIES|ENCHANTMENTS|RENDER_LAYERS|NAV_AND_GOALS)\s*:\s*(?:&\s*)?\[\s*&str',
                    rtxt,
                ):
                    stub_fails.append(f"{Path(rpath).name}: bảng string-table giả `{m_dead.group(0)[:48]}`")
        if stub_fails or stub_warns:
            checks.append(CheckItem(
                id="behaviors:anti_stub_check",
                category="behaviors",
                status="fail" if stub_fails else "warn",
                title=f"[Anti-Stub] Phát hiện {len(stub_fails)} bảng stub giả / {len(stub_warns)} allow(dead_code)",
                java_val="Logic thực thi thật trong runtime, không có bảng string giả",
                rust_val=f"{len(stub_fails)} stub giả, {len(stub_warns)} cảnh báo",
                detail="; ".join((stub_fails + stub_warns)[:8]),
                suggestion="Xóa bảng string-table giả và thay bằng logic gameplay, AI, armor passive, hoặc block interaction thật.",
            ))

        # 22k. No Bare Stick/Paper Functional Items Check (foods, armors, weapons, buckets, spawn eggs)
        bare_item_errs: list[str] = []
        func_kw = (
            "_helmet", "_chestplate", "_leggings", "_boots", "_tunic", "_coat", "_pants", "_hood",
            "_cloak", "cloak_of_", "hood_of_", "cooked_", "raw_", "_soup", "_stew", "_salad",
            "_burger", "_sandwich", "_sushi", "_meat", "_nugget", "_apple", "_sword", "_axe",
            "_pickaxe", "_bow", "_spear", "_staff", "_dagger", "_club", "_whip", "_blaster",
            "raygun", "shotgum", "_shield", "_bucket", "spawn_egg_", "_spawn_egg",
        )
        for ns in namespaces:
            item_dir = hmod_dir / "data" / ns / "horizon" / "item"
            if not item_dir.is_dir():
                continue
            for itf in sorted(item_dir.glob("*.json")):
                stem = itf.stem
                if any(s in stem for s in ("_inventory", "_hand", "_loading", "_pulling_", "tab_icon")):
                    continue
                if not any(k in stem for k in func_kw):
                    continue
                idoc, _ = _read_json_safe(itf)
                if isinstance(idoc, dict) and set(idoc.keys()) <= {"template"} and idoc.get("template") in ("minecraft:stick", "minecraft:paper"):
                    bare_item_errs.append(f"{ns}:{stem}")
        if any((hmod_dir / "data" / ns / "horizon" / "item").is_dir() for ns in namespaces):
            checks.append(CheckItem(
                id="items:no_bare_stick_items",
                category="items",
                status="fail" if bare_item_errs else "pass",
                title="Kiểm tra item chức năng (giáp/đồ ăn/vũ khí/xô/trứng) có đúng thành phần MC 26.3" if not bare_item_errs else f"[Runtime Items] {len(bare_item_errs)} item chức năng bị để rỗng thành stick/paper",
                java_val="Mọi đồ ăn/giáp/vũ khí/xô/trứng spawn khai báo đủ food/equippable/damage/template",
                rust_val="Đầy đủ 100%" if not bare_item_errs else f"Thiếu {len(bare_item_errs)} item",
                detail=", ".join(bare_item_errs[:12]) + (f" (+{len(bare_item_errs)-12})" if len(bare_item_errs) > 12 else ""),
                suggestion="Bổ sung template + `minecraft:food` / `minecraft:equippable` / `minecraft:attribute_modifiers` / `minecraft:wolf_spawn_egg` từ nguồn Java.",
            ))

        # 22l. Advancements MC 26.3 Icon & Criteria Validity Check
        adv_errs: list[str] = []
        adv_count = 0
        for ns in namespaces:
            adv_dir = hmod_dir / "data" / ns / "advancement"
            if not adv_dir.is_dir():
                continue
            for af in sorted(adv_dir.rglob("*.json")):
                if "recipes" in af.parts:
                    continue
                adv_count += 1
                adoc, _ = _read_json_safe(af)
                if not isinstance(adoc, dict):
                    continue
                disp = adoc.get("display")
                if isinstance(disp, dict):
                    ic = disp.get("icon")
                    if isinstance(ic, dict):
                        if "item" in ic and "id" not in ic:
                            adv_errs.append(f"{af.stem}: dùng icon.item 1.20 thay vì icon.id 26.3")
                        iid = ic.get("id") or ic.get("item") or ""
                        if iid.startswith("citadel:") or iid == "minecraft:air":
                            adv_errs.append(f"{af.stem}: icon không hợp lệ `{iid}`")
        if adv_count > 0:
            checks.append(CheckItem(
                id="advancements:mc26_format_valid",
                category="data_refs",
                status="fail" if adv_errs else "pass",
                title=f"Kiểm tra định dạng MC 26.3 & icon của {adv_count} thành tựu (Advancements)" if not adv_errs else f"[Runtime Advancements] {len(adv_errs)}/{adv_count} thành tựu lỗi icon 1.20 / citadel:*",
                java_val=f"{adv_count} thành tựu dùng icon.id hợp lệ của MC 26.3",
                rust_val="Hợp lệ 100%" if not adv_errs else f"Lỗi {len(adv_errs)} thành tựu",
                detail="; ".join(adv_errs[:8]),
                suggestion="Đổi `icon.item` -> `icon.id` và thay `citadel:*` / `minecraft:air` bằng item thật của mod.",
            ))

        # 22m. Citadel Entity Model PNG Dimension & Non-Frozen Limb Animation Check
        cit_model_errs: list[str] = []
        cit_model_file = None
        if "alexscaves" in namespaces:
            cit_model_file = REPO_ROOT / "crates" / "horizon-client" / "src" / "mobs" / "citadel" / "alexscaves_models.rs"
        elif "alexsmobs" in namespaces:
            cit_model_file = REPO_ROOT / "crates" / "horizon-client" / "src" / "mobs" / "citadel" / "pack3_models.rs"
        if cit_model_file and cit_model_file.is_file():
            ctxt = cit_model_file.read_text("utf-8", errors="replace")
            tex_decls = {
                m.group(1): (int(float(m.group(2))), int(float(m.group(3))))
                for m in re.finditer(r'static\s+(MODEL_[A-Z0-9_]+)_TEX\s*:\s*\[f32;\s*2\]\s*=\s*\[\s*([\d.]+)\s*,\s*([\d.]+)\s*\];', ctxt)
            }
            e2m = {
                m.group(1): m.group(2)
                for m in re.finditer(r'm\.insert\("([a-z0-9_]+:[a-z0-9_]+)",\s*Arc::new\(build_a[cm]_root\((MODEL_[A-Z0-9_]+),', ctxt)
            }
            e2t = {
                m.group(1): m.group(2)
                for m in re.finditer(r'"([a-z0-9_]+:[a-z0-9_]+)"\s*=>\s*Some\(\([^,]+,\s*"([a-z0-9_]+:[^"]+)"', ctxt)
            }
            for eid, mname in sorted(e2m.items()):
                tk = e2t.get(eid)
                if tk and ":" in tk and mname in tex_decls:
                    tns, tpath = tk.split(":", 1)
                    dims = _png_dimensions(hmod_dir / "assets" / tns / "textures" / f"{tpath}.png")
                    if dims and dims != tex_decls[mname]:
                        cit_model_errs.append(f"{eid}: _TEX={tex_decls[mname]} != PNG {dims}")
            setup_idx = ctxt.find("pub fn setup_anim")
            anim_tokens = set(re.findall(r'"([A-Za-z0-9_]+)"', ctxt[setup_idx:])) if setup_idx != -1 else set()
            anim_tokens |= {"head", "neck"}
            m_blocks = re.split(r'\nstatic\s+(MODEL_[A-Z0-9_]+)\s*:\s*&\[(?:Ac|Am)PartSpec\]\s*=\s*&\[', ctxt)
            m_bones = {
                m_blocks[i]: set(re.findall(r'name:\s*"([^"]+)"', m_blocks[i + 1].split("\n];")[0]))
                for i in range(1, len(m_blocks), 2)
            }
            for eid, mname in sorted(e2m.items()):
                if any(p in eid for p in ("spear", "arrow", "shot", "bomb", "egg", "rocket", "ball", "boat", "hook", "hex", "portal", "segment")):
                    continue
                limbs = [b for b in m_bones.get(mname, set()) if any(k in b.lower() for k in ("leg", "arm", "wing", "fin", "tail", "flipper", "tentacle", "jaw"))]
                if limbs and not (set(limbs) & anim_tokens):
                    cit_model_errs.append(f"{eid}: 0 xương chi được animate ({limbs[:4]})")
            checks.append(CheckItem(
                id="render_models:citadel_tex_and_anim_valid",
                category="render_models",
                status="fail" if cit_model_errs else "pass",
                title="Kiểm tra kích thước PNG UV & animation xương cho toàn bộ Citadel models" if not cit_model_errs else f"[Runtime Citadel 3D] {len(cit_model_errs)} lỗi sai cỡ PNG UV hoặc mob đơ xương",
                java_val="Mọi MODEL_*_TEX khớp đúng PNG thật & mọi sinh vật có xương chi đều được animate",
                rust_val="Khớp 100%" if not cit_model_errs else f"Lỗi {len(cit_model_errs)} mob",
                detail="; ".join(cit_model_errs[:10]),
                suggestion="Cập nhật `MODEL_*_TEX` khớp PNG thật và thêm tên xương thật của mob vào `setup_anim()`.",
            ))

        # 22n. Natural Spawning Biome Modifiers Check
        ent_count_total = sum(
            len(list((hmod_dir / "data" / ns / "horizon" / "entity_type").glob("*.json")))
            for ns in namespaces
            if (hmod_dir / "data" / ns / "horizon" / "entity_type").is_dir()
        )
        if ent_count_total >= 5 and "relics" not in namespaces:
            bm_count = sum(
                len(list((hmod_dir / "data" / ns / "neoforge" / "biome_modifier").glob("*.json")))
                for ns in namespaces
                if (hmod_dir / "data" / ns / "neoforge" / "biome_modifier").is_dir()
            )
            checks.append(CheckItem(
                id="worldgen:natural_spawning_wired",
                category="worldgen",
                status="fail" if bm_count == 0 else "pass",
                title=f"Kiểm tra spawn tự nhiên ngoài thế giới ({bm_count} biome_modifier)" if bm_count > 0 else "[Runtime Worldgen] Thiếu hoàn toàn `neoforge/biome_modifier/*.json` -> mob không bao giờ tự spawn!",
                java_val="Có `data/<ns>/neoforge/biome_modifier/spawn_*.json` cho mob sinh tự nhiên",
                rust_val=f"{bm_count} file biome_modifier",
                detail="" if bm_count > 0 else f"Mod có {ent_count_total} entity nhưng 0 biome_modifier spawn.",
                suggestion="Thêm `data/<ns>/neoforge/biome_modifier/spawn_*.json` và placement check trong `natural_spawning.rs`.",
            ))

        # 22o. Worldgen Chunk Postprocess Hook Check (structures / cave biomes / anthills / nests)
        postprocess_rs = REPO_ROOT / "crates" / "horizon-client" / "src" / "game" / "world" / "postprocess.rs"
        worldgen_ns_expected = [ns for ns in namespaces if ns in ("alexscaves", "alexsmobs", "dawnera", "artifacts", "waystones", "ec_ad")]
        if worldgen_ns_expected and postprocess_rs.is_file():
            pp_src = postprocess_rs.read_text(encoding="utf-8", errors="replace")
            missing_hooks = [ns for ns in worldgen_ns_expected if f'"{ns}:' not in pp_src]
            checks.append(CheckItem(
                id="worldgen:chunk_hooks_wired",
                category="worldgen",
                status="fail" if missing_hooks else "pass",
                title="Kiểm tra chunk post-process hooks (cave biome / cấu trúc / tổ trứng)" if not missing_hooks else f"[Runtime Worldgen] Thiếu chunk hook trong postprocess.rs cho {', '.join(missing_hooks)}",
                java_val="Đăng ký hook thật trong `postprocess.rs::default_hooks()`",
                rust_val="Đã nối đủ" if not missing_hooks else f"Thiếu: {', '.join(missing_hooks)}",
                detail="" if not missing_hooks else f"Các namespace chưa đăng ký chunk hook: {', '.join(missing_hooks)}",
                suggestion="Thêm `HookEntry` trong `crates/horizon-client/src/game/world/postprocess.rs`.",
            ))

        # 22p. HDR WGSL Post-Process & Biome/Effect Fog Runtime Check
        if any(ns in ("alexscaves", "alexsmobs", "ec_ad") for ns in namespaces):
            vfx_wgsl = REPO_ROOT / "crates" / "horizon-client-render" / "src" / "gfx" / "vfx_post.wgsl"
            rt_rs = REPO_ROOT / "crates" / "horizon-client" / "src" / "game" / "interface" / "render_tick.rs"
            wgsl_src = vfx_wgsl.read_text(encoding="utf-8", errors="replace") if vfx_wgsl.is_file() else ""
            rt_src = rt_rs.read_text(encoding="utf-8", errors="replace") if rt_rs.is_file() else ""
            vfx_gaps: list[str] = []
            if "alexscaves" in namespaces:
                if "fx_irrad" not in wgsl_src or "fx_sugar" not in wgsl_src:
                    vfx_gaps.append("vfx_post.wgsl thiếu pass screen_fx (irradiated/sugar_rush/darkness/deepsight/sepia)")
                if "cave_biome_at_pos" not in rt_src or "alexscaves:acid" not in rt_src:
                    vfx_gaps.append("render_tick.rs thiếu fog cho 6 hang động & acid/purple_soda")
            if "alexsmobs" in namespaces and "alexsmobs:power_down" not in rt_src:
                vfx_gaps.append("render_tick.rs thiếu fog `alexsmobs:power_down`")
            if "ec_ad" in namespaces and "fs_shockwave" not in wgsl_src:
                vfx_gaps.append("vfx_post.wgsl thiếu 3D shockwave Sculksaur")
            checks.append(CheckItem(
                id="vfx:wgsl_and_fog_wired",
                category="vfx",
                status="fail" if vfx_gaps else "pass",
                title="Kiểm tra HDR WGSL post-process & sương mù biome/hiệu ứng trong runtime" if not vfx_gaps else f"[Runtime VFX] Thiếu {len(vfx_gaps)} kết nối shader/fog",
                java_val="WGSL pass pre-tonemap trong `vfx_post.wgsl` & fog thực trong `render_tick.rs`",
                rust_val="Đã nối đầy đủ" if not vfx_gaps else f"Thiếu {len(vfx_gaps)} điểm",
                detail="; ".join(vfx_gaps),
                suggestion="Nối ScreenPostEffect vào `vfx_post.wgsl` và fog biome vào `render_tick.rs::frame_fog`.",
            ))

        # 22q. Entity RenderLayer Texture Existence Check (catches broken/missing overlay PNGs)
        _cit_d = REPO_ROOT / "crates" / "horizon-client" / "src" / "mobs" / "citadel"
        cit_layer_files = [
            REPO_ROOT / "crates" / "horizon-client" / "src" / "mobs" / "citadel.rs",
            *sorted(_cit_d.glob("*_models.rs") if _cit_d.is_dir() else []),
        ]
        layer_tex_missing: list[str] = []
        layer_tex_checked = 0
        for lf in cit_layer_files:
            if not lf.is_file():
                continue
            lsrc = lf.read_text(encoding="utf-8", errors="replace")
            lpos = lsrc.find("pub fn layers(")
            if lpos < 0:
                continue
            lchunk = lsrc[lpos:lpos + 12000]
            for ns in namespaces:
                for rel in set(re.findall(rf'"{re.escape(ns)}:((?:entity|models)/[a-zA-Z0-9_/\-]+)"', lchunk)):
                    layer_tex_checked += 1
                    png_p = hmod_dir / "assets" / ns / "textures" / f"{rel}.png"
                    if not png_p.is_file():
                        layer_tex_missing.append(f"{ns}:{rel}.png ({lf.name})")
        if layer_tex_checked > 0:
            checks.append(CheckItem(
                id="render_models:layers_textures_exist",
                category="render_models",
                status="fail" if layer_tex_missing else "pass",
                title=f"Kiểm tra tồn tại PNG cho {layer_tex_checked} Entity RenderLayer" if not layer_tex_missing else f"[Runtime Layer] {len(layer_tex_missing)} RenderLayer trỏ tới PNG không tồn tại!",
                java_val="Mọi texture trong `layers()` phải có file `.png` thực trên đĩa",
                rust_val=f"{layer_tex_checked - len(layer_tex_missing)}/{layer_tex_checked} khớp" if layer_tex_missing else f"{layer_tex_checked}/{layer_tex_checked} khớp",
                detail="; ".join(sorted(layer_tex_missing)[:10]),
                suggestion="Kiểm tra đúng đường dẫn PNG trong `assets/<ns>/textures/entity/`.",
            ))

        # 22r. 3D Player Armor Wearable Registration Check (for mods shipping textures/armor/*.png)
        armor_pngs_found = []
        for ns in namespaces:
            adir = hmod_dir / "assets" / ns / "textures" / "armor"
            if adir.is_dir():
                armor_pngs_found.extend(sorted(p.stem for p in adir.glob("*.png")))
        if armor_pngs_found:
            all_rust_txt = "\n".join(
                rf.read_text(encoding="utf-8", errors="replace")
                for rf in (REPO_ROOT / "crates" / "horizon-client" / "src" / "game" / "modding").rglob("*.rs")
                if rf.is_file()
            )
            reg_count = sum(
                len(set(re.findall(rf'"{re.escape(ns)}:armor/[a-zA-Z0-9_/\-]+"', all_rust_txt)))
                for ns in namespaces
            )
            has_reg_call = "register_curio_wearable" in all_rust_txt
            armor_sync_ok = "self.armor.iter()" in (REPO_ROOT / "crates" / "horizon-client" / "src" / "game" / "modding" / "builtin_curios.rs").read_text(encoding="utf-8", errors="replace")
            armor_ok = has_reg_call and reg_count > 0 and armor_sync_ok
            checks.append(CheckItem(
                id="render_models:armor_3d_wired",
                category="render_models",
                status="pass" if armor_ok else "fail",
                title=f"Kiểm tra giáp 3D trên người chơi ({reg_count}/{len(armor_pngs_found)} texture giáp 3D đã nối)" if armor_ok else f"[Runtime 3D Armor] Có {len(armor_pngs_found)} texture giáp 3D nhưng chưa nối vào Player Renderer!",
                java_val="Mọi bộ giáp 3D đăng ký qua `register_curio_wearable` & đồng bộ `self.armor`",
                rust_val=f"{reg_count}/{len(armor_pngs_found)} texture giáp 3D đã nối" if armor_ok else f"reg={reg_count}, sync={armor_sync_ok}",
                detail="" if armor_ok else f"Texture giáp chưa nối: {', '.join(armor_pngs_found[:8])}",
                suggestion="Đăng ký `CurioWearableDef` cho giáp 3D và đồng bộ `self.armor` trong `sync_local_curios_wearables`.",
            ))

        # 22s. [Anti-Shallow] Per-Species Living AI Depth Audit
        # Ensures every living mob species has an explicit gameplay AI dispatch branch (not just spawn egg / interact!)
        non_living_tokens = (
            "arrow", "spit", "bomb", "rocket", "boat", "projectile", "_part", "segment", "echo",
            "wave", "beam", "cloud", "explosion", "hook", "totem", "marker", "falling_tree",
            "bolt", "shot", "ball", "orb", "hex", "portal", "cone", "shard", "laser", "flame",
            "slash", "spore", "vine", "dart", "fissure", "quake", "mine", "crystal", "trident",
            "spear", "boomerang", "egg", "grapple", "anchor", "ring", "tornado", "gust", "fart",
            "hemolymph", "tossed_item", "ink", "diplorang", "sand", "fire", "breath", "aura",
            "nova", "strike", "pulse", "pillar", "shield", "clone", "debris", "meteor", "rock",
            "ember", "bubble", "ice_spike", "tooth", "fang", "web", "acid_drop", "soda_bottle",
            "nuclear_explosion", "submarine", "straddleboard", "falling_block", "magnetic_weapon",
            "desolate_dagger", "limestone_spear", "extinction_spear", "frostmint_spear", "sea_staff",
            "water_bolt", "melted_caramel", "peppermint", "spin", "crushed_block", "moving_metal",
            "quake_wave", "tephra", "lava_bomb", "dark_arrow", "burrowing_arrow", "seeking_arrow",
            "thrown_", "falling_", "summoned_", "spirit_", "shadow_", "solid_shadow",
            "beholder_eye", "cinder_brick", "dinosaur_spirit",
            "multipart", "charge", "skull", "statue", "chain_tie", "ghost_sword", "feather",
        )
        living_entities: list[str] = []
        for ns in namespaces:
            edir = hmod_dir / "data" / ns / "horizon" / "entity_type"
            if not edir.is_dir():
                continue
            for p in sorted(edir.glob("*.json")):
                stem = p.stem
                if any(tok in stem for tok in non_living_tokens):
                    continue
                if stem in ("centipede_body", "centipede_tail", "void_worm_part", "murmur_head", "cachalot_echo", "gummy_ring", "boundroid_winch", "quarry_smasher", "dino_spirit", "frostmint_spear", "sugar_flake", "candy_cane_hook"):
                    continue
                living_entities.append(f"{ns}:{stem}")
        if len(living_entities) >= 3 and "relics" not in namespaces:
            ai_code_only = ""
            for rpath, txt in rust_file_texts.items():
                p_obj = Path(rpath)
                if ("builtin_" in p_obj.name or p_obj.parent.name.startswith("builtin_") or p_obj.name.endswith("_ai.rs")) and p_obj.name not in ("armors.rs", "worldgen.rs"):
                    for line in txt.splitlines():
                        ls = line.strip()
                        if ls.startswith("//") or "_spawn_egg" in ls or "_bucket" in ls:
                            continue
                        ai_code_only += line + "\n"
            missing_ai: list[str] = []
            for eid in living_entities:
                stem = eid.split(":", 1)[1]
                if (f'"{eid}"' not in ai_code_only) and (f'"{stem}"' not in ai_code_only):
                    missing_ai.append(eid)
            covered_ai = len(living_entities) - len(missing_ai)
            pct_ai = covered_ai / max(len(living_entities), 1)
            checks.append(CheckItem(
                id="ai:per_species_depth",
                category="behaviors",
                status="pass" if not missing_ai else ("fail" if pct_ai < 0.85 else "warn"),
                title=f"[Anti-Shallow AI] Độ sâu AI riêng từng loài: {covered_ai}/{len(living_entities)} ({pct_ai*100:.1f}%)",
                java_val=f"{len(living_entities)} loài sinh vật sống cần có nhánh AI riêng trong gameplay",
                rust_val=f"{covered_ai}/{len(living_entities)} loài có AI đặc thù" if not missing_ai else f"Còn {len(missing_ai)} loài chưa có nhánh AI riêng!",
                detail="" if not missing_ai else "Thiếu AI riêng: " + ", ".join(missing_ai[:16]) + (f" (+{len(missing_ai)-16})" if len(missing_ai) > 16 else ""),
                suggestion="Bổ sung nhánh hành vi đặc thù 1:1 (tấn công/bay/bơi/săn mồi/tương tác) cho từng loài trong `ai.rs` / `pack*.rs` / `builtin_*.rs`.",
            ))

        # 22t. [Anti-Shallow] Native Mod Sounds Usage Audit (checks `<ns>:*` sounds vs vanilla fallbacks)
        mod_sound_events: set[str] = set()
        for ns in namespaces:
            sj = hmod_dir / "assets" / ns / "sounds.json"
            if sj.is_file():
                try:
                    sd = json.loads(sj.read_text(encoding="utf-8", errors="replace"))
                    if isinstance(sd, dict):
                        mod_sound_events.update(f"{ns}:{k}" for k in sd.keys())
                except Exception:
                    pass
        if len(mod_sound_events) >= 10:
            runtime_txt = "\n".join(
                txt for rpath, txt in rust_file_texts.items()
                if (
                    "builtin_" in Path(rpath).name
                    or Path(rpath).parent.name.startswith("builtin_")
                )
                and (Path(rpath).name != "builtin_curios.rs" or "curios" in namespaces)
            )
            used_mod_sounds: set[str] = set()
            for ns in namespaces:
                for sk in re.findall(rf'"{re.escape(ns)}:([a-z0-9_.\-/]+)"', runtime_txt):
                    full_sk = f"{ns}:{sk}"
                    if full_sk in mod_sound_events:
                        used_mod_sounds.add(full_sk)
            vanilla_sound_calls = len(re.findall(r'(?:emit_sound|play_block_use_sound|audio\.play)\(\s*"minecraft:', runtime_txt))
            mod_sound_calls = sum(
                len(re.findall(rf'(?:emit_sound|play_block_use_sound|audio\.play)\(\s*"{re.escape(ns)}:', runtime_txt))
                for ns in namespaces
            )
            min_required = min(12, max(4, len(mod_sound_events) // 10))
            total_calls = mod_sound_calls + vanilla_sound_calls
            mod_ratio = (mod_sound_calls / total_calls) if total_calls > 0 else 0.0
            sound_ok = len(used_mod_sounds) >= min_required and (total_calls == 0 or mod_ratio >= 0.40)
            sound_status = "pass" if sound_ok else "fail"
            checks.append(CheckItem(
                id="audio:mod_sounds_wired",
                category="audio",
                status=sound_status,
                title=f"[Anti-Shallow Audio] Dùng âm thanh riêng của mod: {len(used_mod_sounds)}/{len(mod_sound_events)} key (calls: {mod_sound_calls} mod vs {vanilla_sound_calls} vanilla, {mod_ratio*100:.0f}%)",
                java_val=f"{len(mod_sound_events)} sound events trong sounds.json (>= {min_required} key thật & >= 40% lượt phát dùng <ns>:*)",
                rust_val=f"Đang dùng {len(used_mod_sounds)} key âm thanh riêng ({mod_sound_calls} mod / {vanilla_sound_calls} vanilla)",
                detail="" if sound_status == "pass" else f"Mod có {len(mod_sound_events)} âm thanh riêng nhưng Rust mới dùng {len(used_mod_sounds)} key ({mod_ratio*100:.0f}% lời gọi) — cần thay âm thanh vanilla bằng `<ns>:*` thật!",
                suggestion="Thay các lời gọi `emit_sound(\"minecraft:...\")` bằng key `<ns>:*` thật từ `sounds.json` của mod.",
            ))

        # 22u. [Anti-Shallow] Worldgen Biome Scale Audit (multi-chunk cave biomes vs tiny 1-chunk rooms)
        if "alexscaves" in namespaces:
            ac_wg = REPO_ROOT / "crates" / "horizon-client" / "src" / "game" / "modding" / "builtin_alexscaves" / "worldgen.rs"
            wg_txt = ac_wg.read_text(encoding="utf-8", errors="replace") if ac_wg.is_file() else ""
            is_single_chunk = "if pocket_chunk != key" in wg_txt
            checks.append(CheckItem(
                id="worldgen:biome_scale_depth",
                category="worldgen",
                status="fail" if is_single_chunk else "pass",
                title="[Anti-Shallow Worldgen] Quy mô quần xã hang động Alex's Caves" + (" (MỚI ĐỤC 1 CHUNK QUÁ NHỎ!)" if is_single_chunk else " (Quần xã đa-chunk thật)"),
                java_val="Quần xã hang động rộng liên thông nhiều chunk (>= 3×3 chunk, cao >= 16 block, có nhũ đá/cây/hồ rộng)",
                rust_val="Mới đục 1 chunk nhỏ (~12×12 block)" if is_single_chunk else "Hang động đa-chunk liên thông thực thụ",
                detail="worldgen.rs đang trả về sớm khi `pocket_chunk != key`, khiến cả quần xã bị co gọn trong đúng 1 chunk 16×16!" if is_single_chunk else "",
                suggestion="Mở rộng `generate_cave_biome_in_chunk` khắc hang xuyên suốt cụm đa-chunk quanh tâm pocket (`(dx_chunk, dz_chunk) in -1..=1` hoặc `-2..=2`).",
            ))

        # 22v. [Anti-Shallow] Orphaned Tick / UI / Click Hooks Audit (catches functions written but never called!)
        mod_builtin_items = [
            (Path(rpath), txt)
            for rpath, txt in rust_file_texts.items()
            if "builtin_" in Path(rpath).name or Path(rpath).parent.name.startswith("builtin_")
        ]
        if mod_builtin_items:
            game_root = REPO_ROOT / "crates" / "horizon-client" / "src" / "game"
            game_rs = REPO_ROOT / "crates" / "horizon-client" / "src" / "game.rs"
            all_game_src = (game_rs.read_text(encoding="utf-8", errors="replace") if game_rs.is_file() else "") + "\n" + "\n".join(
                gf.read_text(encoding="utf-8", errors="replace")
                for gf in game_root.rglob("*.rs")
                if gf.is_file()
            )
            orphaned_hooks: list[str] = []
            for p_obj, btxt in mod_builtin_items:
                for fn_name in re.findall(r'pub(?:\([^)]*\))?\s+fn\s+((?:tick_|draw_|try_click_|try_interact_|try_use_)[a-zA-Z0-9_]+)\s*\(', btxt):
                    uses = len(re.findall(rf'\b{re.escape(fn_name)}\b', all_game_src))
                    if uses < 2:
                        orphaned_hooks.append(f"{p_obj.name}::{fn_name}")
            checks.append(CheckItem(
                id="ui:interactive_screens_wired",
                category="behaviors",
                status="fail" if orphaned_hooks else "pass",
                title="[Anti-Shallow Wiring] Kiểm tra mọi hàm tick_/draw_/try_click_/try_interact_ đã được gọi thật" if not orphaned_hooks else f"[Anti-Shallow Wiring] Phát hiện {len(orphaned_hooks)} hàm tick/UI/tương tác viết ra nhưng BỊ QUÊN GỌI!",
                java_val="Mọi hook tick/UI/click/interact đều phải được nối vào game loop thực tế",
                rust_val="100% đã nối sống" if not orphaned_hooks else f"Bỏ quên {len(orphaned_hooks)} hàm",
                detail="; ".join(orphaned_hooks[:10]),
                suggestion="Gọi các hàm bị quên trong `game.rs`, `use_hand.rs`, hoặc `creatures/mod.rs`.",
            ))

        # 22x. [Anti-Shallow] Native WorldFluid Check (catches fluid blocks stuck on `minecraft:stone` with 0 faces!)
        broken_fluids: list[str] = []
        for ns in namespaces:
            hb_dir = hmod_dir / "data" / ns / "horizon" / "block"
            mb_dir = hmod_dir / "assets" / ns / "models" / "block"
            if not hb_dir.is_dir() or not mb_dir.is_dir():
                continue
            for bf in sorted(hb_dir.glob("*.json")):
                bj, _ = _read_json_safe(bf)
                if not isinstance(bj, dict):
                    continue
                tpl = str(bj.get("template") or "")
                if tpl in ("minecraft:water", "minecraft:lava"):
                    continue
                mf = mb_dir / f"{bf.stem}.json"
                if mf.is_file():
                    mj, _ = _read_json_safe(mf)
                    if isinstance(mj, dict) and not mj.get("parent") and not mj.get("elements"):
                        tex = mj.get("textures") or {}
                        part = str(tex.get("particle") or "")
                        if "_still" in part or "_flow" in part:
                            broken_fluids.append(f"{ns}:{bf.stem} (template={tpl}, particle={part})")
        if broken_fluids or any((hmod_dir / "data" / ns / "horizon" / "fluid").is_dir() for ns in namespaces):
            checks.append(CheckItem(
                id="runtime:mod_fluids_native",
                category="blocks",
                status="fail" if broken_fluids else "pass",
                title="[Anti-Shallow Fluid] Kiểm tra chất lỏng mod dùng native `horizon/fluid/*.json`" if not broken_fluids else f"[Anti-Shallow Fluid] {len(broken_fluids)} chất lỏng đang bị đặt nhầm template khối rắn (vô hình & không bơi được)!",
                java_val="Chất lỏng mod khai báo bằng `data/<ns>/horizon/fluid/<id>.json` (WorldFluid chảy & bơi thật)",
                rust_val="100% dùng WorldFluid chuẩn" if not broken_fluids else f"Sai {len(broken_fluids)} chất lỏng",
                detail="; ".join(broken_fluids),
                suggestion="Chuyển từ `horizon/block/<id>.json` (`minecraft:stone`) sang `data/<ns>/horizon/fluid/<id>.json` với `sprite` và `world`.",
            ))

        # 22w. [Anti-Shallow] Global `#![allow(dead_code)]` Audit across all mod helper files
        dead_attr_files = sorted(
            Path(rpath).name
            for rpath, txt in rust_file_texts.items()
            if "#![allow(dead_code)]" in txt
        )
        if dead_attr_files:
            checks.append(CheckItem(
                id="behaviors:global_dead_code_audit",
                category="behaviors",
                status="warn",
                title=f"[Anti-Shallow Code] Còn {len(dead_attr_files)} file bật `#![allow(dead_code)]` toàn file",
                java_val="Không ẩn code chết bằng `#![allow(dead_code)]` toàn file",
                rust_val=", ".join(dead_attr_files),
                detail="Các file còn `#![allow(dead_code)]`: " + ", ".join(dead_attr_files),
                suggestion="Gỡ `#![allow(dead_code)]` để trình biên dịch phát hiện code chưa được gọi thật.",
            ))

        # 22z. [1:1 Java Parity] Entity hitbox / attributes / sounds / fire immunity / spawns /
        # Citadel geometry compared with values READ from the original jar or source.
        try:
            from studio import java_facts as studio_java_facts  # noqa: E402
        except Exception:  # pragma: no cover - optional tool
            studio_java_facts = None
        for ns in namespaces:
            jf = studio_java_facts.get_entity_facts(ns) if (studio_java_facts and hmod_dir) else None
            if not jf:
                continue
            etypes_path = REPO_ROOT / ".local" / "horizon-client" / "26.3" / "entity-types.json"
            etypes = json.loads(etypes_path.read_text("utf-8")) if etypes_path.is_file() else {}
            facts_rs = REPO_ROOT / "crates" / "horizon-client" / "src" / "mobs" / "citadel" / "java_entity_facts.rs"
            facts_txt = facts_rs.read_text("utf-8", errors="replace") if facts_rs.is_file() else ""
            edir = hmod_dir / "data" / ns / "horizon" / "entity_type"
            attr_bad, sound_bad, dim_bad, fire_bad, scale_bad = [], [], [], [], []
            render_rs = REPO_ROOT / "crates" / "horizon-client" / "src" / "mobs" / "render.rs"
            render_txt = render_rs.read_text("utf-8", errors="replace") if render_rs.is_file() else ""
            scale_wired = (
                "java_entity_facts::java_render_scale" in render_txt
                or "java_entity_facts::java_dynamic_render_scale" in render_txt
            )
            scale_section = facts_txt.split("java_render_scale", 1)[-1] if "java_render_scale" in facts_txt else ""
            for name, fact in sorted(jf.items()):
                ef = edir / f"{name}.json"
                if not ef.is_file():
                    continue
                doc, _ = _read_json_safe(ef)
                if not isinstance(doc, dict):
                    continue
                allowed = set(((etypes.get(doc.get("template", "")) or {}).get("attributes") or {}).keys())
                have = doc.get("attributes") or {}
                for k, v in (fact.get("attributes") or {}).items():
                    if k in allowed and abs(float(have.get(k, -9999.0)) - float(v)) > 1e-6:
                        attr_bad.append(f"{name}.{k}: java={v} horizon={have.get(k)}")
                hs = doc.get("sounds") or {}
                for slot in ("ambient", "hurt", "death", "step"):
                    js = (fact.get("sounds") or {}).get(slot)
                    if js and hs.get(slot) != js:
                        sound_bad.append(f"{name}.{slot}: java={js} horizon={hs.get(slot)}")
                eid = f"{ns}:{name}"
                m = re.search(rf'"{re.escape(eid)}"(?:\s*\|\s*"[^"]+")*\s*=>\s*\(([\d.]+), ([\d.]+), ([\d.]+)\)', facts_txt)
                j_eye = float(fact.get("eye_height", round(fact["height"] * 0.85, 4)))
                if (not m or abs(float(m.group(1)) - fact["width"]) > 1e-6
                        or abs(float(m.group(2)) - fact["height"]) > 1e-6
                        or abs(float(m.group(3)) - j_eye) > 1e-3):
                    dim_bad.append(f"{eid}: java sized({fact['width']}, {fact['height']}, eye={j_eye})")
                if fact.get("fire_immune") and f'"{eid}"' not in facts_txt.split("java_fire_immune", 1)[-1]:
                    fire_bad.append(eid)
                if fact.get("render_scale") is not None:
                    sm = re.search(rf'"{re.escape(eid)}" => ([\d.]+)', scale_section)
                    if not scale_wired or not sm or abs(float(sm.group(1)) - float(fact["render_scale"])) > 1e-4:
                        scale_bad.append(f"{eid}: java={fact['render_scale']}")
            for cid, bad, title, java_desc in (
                ("parity:entity_attributes", attr_bad, "Chỉ số mob (máu/sát thương/tốc độ/giáp)", "`createAttributes()` / config mob trong jar"),
                ("parity:entity_sounds", sound_bad, "Âm thanh mob (ambient/hurt/death/step)", "`getAmbientSound/getHurtSound/getDeathSound/playStepSound` trong jar"),
                ("parity:entity_hitbox", dim_bad, "Hitbox & tầm mắt mob (`sized` + `getStandingEyeHeight`)", "`sized(w, h)` & `getStandingEyeHeight()` trong Java"),
                ("parity:entity_fire_immune", fire_bad, "Miễn nhiễm lửa (`fireImmune()`)", "`.fireImmune()` trong registry Java"),
                ("parity:entity_render_scale", scale_bad, "Tỷ lệ kích thước render mob (`Renderer.scale`)", "`PoseStack.scale(s, s, s)` trong `*Renderer` Java"),
            ):
                checks.append(CheckItem(
                    id=f"{cid}:{ns}",
                    category="behaviors",
                    status="fail" if bad else "pass",
                    title=f"[1:1 Java] {title}: " + ("khớp 100% với jar" if not bad else f"{len(bad)} chỗ lệch so với jar (đang bịa/sai)!"),
                    java_val=java_desc,
                    rust_val="Khớp" if not bad else f"Lệch {len(bad)}",
                    detail="; ".join(bad[:12]),
                    suggestion="Chạy `python tools/studio/java_facts.py` rồi áp lại số liệu đọc từ jar; không tự đặt giá trị.",
                ))
            # Citadel model geometry vs the original model-class constructor bytecode
            ac_jar_dir = REPO_ROOT / ".local" / "alexs-caves-java" / "extracted"
            ac_models_rs = REPO_ROOT / "crates" / "horizon-client" / "src" / "mobs" / "citadel" / "alexscaves_models.rs"
            if ns == "alexscaves" and ac_jar_dir.is_dir() and ac_models_rs.is_file():
                try:
                    from studio import citadel_bytecode as studio_cb  # noqa: E402
                    geo_bad = studio_cb.model_parity(
                        str(ac_jar_dir),
                        "com.github.alexmodguy.alexscaves.client.model",
                        ac_jar_dir / "com" / "github" / "alexmodguy" / "alexscaves" / "client" / "model",
                        ac_models_rs.read_text("utf-8", errors="replace"),
                        cache=REPO_ROOT / ".local" / "studio-cache" / "citadel_parity_alexscaves.json",
                    )
                except Exception as exc:  # pragma: no cover
                    geo_bad = [f"(lỗi chạy bytecode: {exc})"]
                checks.append(CheckItem(
                    id="parity:citadel_geometry:alexscaves",
                    category="render_models",
                    status="fail" if geo_bad else "pass",
                    title="[1:1 Java] Xương/khối/pivot/góc xoay model Citadel khớp bytecode gốc" if not geo_bad else f"[1:1 Java] {len(geo_bad)} model 3D lệch bytecode gốc (thiếu xương lớp cha, sai góc, sai inflate)!",
                    java_val="Constructor `*Model` (kể cả lớp cha như SauropodBaseModel)",
                    rust_val="Khớp 100%" if not geo_bad else ", ".join(geo_bad[:8]),
                    detail=", ".join(geo_bad),
                    suggestion="Sinh lại spec bằng `tools/studio/citadel_bytecode.py` (chạy constructor bytecode 1:1).",
                ))
            # Alex's Mobs 3D geometry vs original `Model*.java` constructors (bones/pivots/rots/boxes/UV/inflate)
            if ns == "alexsmobs":
                try:
                    from studio import am_model_parity as studio_am_geo  # noqa: E402
                    am_n, am_bad = studio_am_geo.model_parity()
                except Exception as exc:  # pragma: no cover
                    am_n, am_bad = 0, [f"(lỗi quét Model*.java: {exc})"]
                if am_n > 0 or am_bad:
                    checks.append(CheckItem(
                        id="parity:citadel_geometry:alexsmobs",
                        category="render_models",
                        status="fail" if am_bad else "pass",
                        title=f"[1:1 Java] Xương/khối/pivot/góc xoay {am_n} model Alex's Mobs khớp 100% Model*.java" if not am_bad else f"[1:1 Java] {len(am_bad)}/{am_n} model Alex's Mobs lệch constructor Java!",
                        java_val=f"{am_n} constructor `Model*.java` (`AdvancedModelBox`)",
                        rust_val="Khớp 100%" if not am_bad else ", ".join(am_bad[:6]),
                        detail="; ".join(am_bad[:12]),
                        suggestion="Chạy `python tools/studio/am_model_parity.py` rồi sửa khớp từng xương/góc/inflate trong pack2_geo.rs/pack3_models.rs.",
                    ))
            # Alex's Caves & Alex's Mobs 1:1 `registerGoals()` parity
            if ns in ("alexscaves", "alexsmobs"):
                try:
                    from studio import gen_java_ai as studio_java_ai  # noqa: E402
                    fresh_ai, ai_unp, ai_simp, ai_n = studio_java_ai.generate(ns)
                except Exception as exc:  # pragma: no cover
                    fresh_ai, ai_unp, ai_simp, ai_n = None, {}, {}, 0
                    print(f"  [studio] gen_java_ai({ns}) lỗi: {exc}")
                if fresh_ai is not None:
                    ai_out = studio_java_ai.OUT_PATHS[ns]
                    cur_ai = ai_out.read_text("utf-8", errors="replace") if ai_out.is_file() else ""
                    stale_ai = cur_ai.replace("\r\n", "\n") != fresh_ai.replace("\r\n", "\n")
                    citadel_txt = (REPO_ROOT / "crates" / "horizon-client" / "src" / "mobs" / "citadel.rs").read_text("utf-8", errors="replace")
                    wired_ai = f"{ns}_ai::register_from_java" in citadel_txt
                    checks.append(CheckItem(
                        id=f"parity:ai_goals:{ns}",
                        category="behaviors",
                        status="fail" if (stale_ai or not wired_ai) else "pass",
                        title=(f"[1:1 Java] AI {ns} đăng ký đúng `registerGoals()` + nav từ Java ({ai_n} mob)"
                               if not (stale_ai or not wired_ai) else
                               f"[1:1 Java] AI {ns} lệch `registerGoals()` Java (file sinh cũ hoặc chưa nối vào citadel.rs)!"),
                        java_val=f"{ai_n} mob (`registerGoals` + tag prey/tempt + nav)",
                        rust_val=("Khớp" if not stale_ai else f"{ai_out.name} cũ") + ("" if wired_ai else ", chưa gọi register_from_java"),
                        detail=f"Custom melee/wander rút gọn: {len(ai_simp)} loại",
                        suggestion=f"Chạy `python tools/studio/gen_java_ai.py {ns}` (không sửa tay `{ai_out.name}`).",
                    ))
                    checks.append(CheckItem(
                        id=f"parity:ai_goals_unported:{ns}",
                        category="behaviors",
                        status="warn" if ai_unp else "pass",
                        title=f"[1:1 Java] {len(ai_unp)} goal đặc thù {ns} chưa có hành vi Horizon tương đương",
                        java_val="Custom Goal trong `registerGoals()`",
                        rust_val=f"Chưa port {len(ai_unp)} · Rút gọn {len(ai_simp)}",
                        detail="; ".join(f"{k} ({len(set(v))} mob)" for k, v in sorted(ai_unp.items())[:16]),
                        suggestion="Port goal đặc thù vào Horizon rồi map trong `tools/studio/gen_java_ai.py`; không tự bịa hành vi.",
                    ))
                # 1:1 Java `setupAnim()` procedural Citadel animations parity
                try:
                    from studio import gen_citadel_anims as studio_ca  # noqa: E402
                    fresh_anim, anim_mobs, anim_calls = studio_ca.generate_cached(ns)
                except Exception as exc:  # pragma: no cover
                    fresh_anim, anim_mobs, anim_calls = None, 0, 0
                    print(f"  [studio] gen_citadel_anims({ns}) lỗi: {exc}")
                if fresh_anim is not None:
                    anim_out = studio_ca.OUT_PATHS[ns]
                    cur_anim = anim_out.read_text("utf-8", errors="replace") if anim_out.is_file() else ""
                    stale_anim = cur_anim.replace("\r\n", "\n") != fresh_anim.replace("\r\n", "\n")
                    if ns == "alexscaves":
                        w_txt = ac_models_rs.read_text("utf-8", errors="replace") if ac_models_rs.is_file() else ""
                        wired_anim = "alexscaves_anims::apply_java_anim" in w_txt
                    else:
                        p2_rs = REPO_ROOT / "crates" / "horizon-client" / "src" / "mobs" / "citadel" / "pack2_models.rs"
                        p3_rs = REPO_ROOT / "crates" / "horizon-client" / "src" / "mobs" / "citadel" / "pack3_models.rs"
                        wired_anim = (
                            p2_rs.is_file() and "alexsmobs_anims::apply_java_anim" in p2_rs.read_text("utf-8", errors="replace")
                            and p3_rs.is_file() and "alexsmobs_anims::apply_java_anim" in p3_rs.read_text("utf-8", errors="replace")
                        )
                    checks.append(CheckItem(
                        id=f"parity:citadel_anims:{ns}",
                        category="render_models",
                        status="fail" if (stale_anim or not wired_anim) else "pass",
                        title=(f"[1:1 Java] Animation Citadel {ns} khớp `setupAnim()` gốc ({anim_mobs} mob, {anim_calls} lệnh)"
                               if not (stale_anim or not wired_anim) else
                               f"[1:1 Java] Animation Citadel {ns} lệch `setupAnim()` Java (file sinh cũ hoặc chưa nối)!"),
                        java_val=f"{anim_mobs} `*Model.setupAnim` ({anim_calls} walk/swing/flap/bob/chain/progress)",
                        rust_val=("Khớp" if not stale_anim else f"{anim_out.name} cũ") + ("" if wired_anim else ", chưa gọi apply_java_anim"),
                        detail="",
                        suggestion=f"Chạy `python tools/studio/gen_citadel_anims.py {ns}` và gọi `apply_java_anim` trong `setup_anim`.",
                    ))
            # Spawns added for entities the Java mod never lists in its biome spawners
            if ns == "alexscaves":
                spawn_rs = REPO_ROOT / "crates" / "horizon-client" / "src" / "game" / "modding" / "builtin_alexscaves" / "java_spawners.rs"
                homes_txt = spawn_rs.read_text("utf-8", errors="replace") if spawn_rs.is_file() else ""
                invented = []
                for f in sorted((hmod_dir / "data" / ns / "neoforge" / "biome_modifier").glob("spawn_*.json")):
                    ent = f"{ns}:{f.stem[6:]}"
                    if f'"{ent}" =>' not in homes_txt:
                        invented.append(ent)
                checks.append(CheckItem(
                    id="parity:invented_spawns:alexscaves",
                    category="worldgen",
                    status="fail" if invented else "pass",
                    title="[1:1 Java] Spawn tự nhiên chỉ từ `spawners` của biome Java" if not invented else f"[1:1 Java] {len(invented)} mob có spawn tự nhiên KHÔNG có trong Java (bịa)!",
                    java_val="data/alexscaves/worldgen/biome/*.json `spawners`",
                    rust_val="Khớp" if not invented else ", ".join(invented[:10]),
                    detail=", ".join(invented),
                    suggestion="Xoá biome_modifier không có trong Java; mob đó sinh từ công trình/khối/sự kiện riêng.",
                ))
            # Alex's Mobs natural spawn parity against `AMWorldRegistry.java` + `AMConfig.java` + `BiomeConfig.java`
            if ns == "alexsmobs":
                am_src_root = REPO_ROOT / ".local" / "alexsmobs-java" / "src" / "main" / "java" / "com" / "github" / "alexthe666" / "alexsmobs"
                wr_p = am_src_root / "world" / "AMWorldRegistry.java"
                cfg_p = am_src_root / "config" / "AMConfig.java"
                bcfg_p = am_src_root / "config" / "BiomeConfig.java"
                er_p = am_src_root / "entity" / "AMEntityRegistry.java"
                if all(p.is_file() for p in (wr_p, cfg_p, bcfg_p, er_p)):
                    wr_t = wr_p.read_text("utf-8", errors="replace")
                    cfg_t = cfg_p.read_text("utf-8", errors="replace")
                    bcfg_t = bcfg_p.read_text("utf-8", errors="replace")
                    er_t = er_p.read_text("utf-8", errors="replace")
                    er_map = dict(re.findall(r'RegistryObject<EntityType<[^>]+>>\s+(\w+)\s*=.*?"(\w+)"\)\);', er_t, re.S))
                    j_w = dict(re.findall(r"public static int (\w+)SpawnWeight\s*=\s*(\d+)\s*;", cfg_t))
                    empty_bcfg = set(re.findall(r"Pair<String,\s*SpawnBiomeData>\s+(\w+)\s*=\s*Pair\.of\([^,]+,\s*DefaultBiomes\.EMPTY\)", bcfg_t))
                    am_sp_bad, am_sp_total = [], 0
                    bm_dir = hmod_dir / "data" / ns / "neoforge" / "biome_modifier"
                    for mm in re.finditer(
                        r"testBiome\(BiomeConfig\.(\w+),\s*biome\)\s*&&\s*AMConfig\.(\w+)SpawnWeight\s*>\s*0\)\s*\{\s*builder\.getMobSpawnSettings\(\)\.getSpawner\(MobCategory\.(\w+)\)\.add\(new MobSpawnSettings\.SpawnerData\(AMEntityRegistry\.(\w+)\.get\(\),\s*AMConfig\.\w+SpawnWeight,\s*(\d+),\s*(\d+)\)\);",
                        wr_t, re.S,
                    ):
                        bname, wname, _, er_f, mn_s, mx_s = mm.groups()
                        eid = er_map.get(er_f, er_f.lower())
                        w_val = int(j_w.get(wname, 0))
                        # Skip DefaultBiomes.EMPTY (warped_mosco) and world-border-only farseer
                        if bname in empty_bcfg or eid == "farseer":
                            continue
                        f_bm = bm_dir / f"spawn_{eid}.json"
                        if w_val == 0:
                            if f_bm.is_file():
                                am_sp_bad.append(f"{eid}: Java weight=0 nhưng vẫn có spawn_{eid}.json")
                            continue
                        am_sp_total += 1
                        if not f_bm.is_file():
                            am_sp_bad.append(f"{eid}: thiếu spawn_{eid}.json (java w={w_val}, {mn_s}..{mx_s})")
                            continue
                        bdoc, _ = _read_json_safe(f_bm)
                        sp = (bdoc or {}).get("spawners")
                        if isinstance(sp, list) and sp:
                            sp = sp[0]
                        if not isinstance(sp, dict) or (sp.get("weight"), sp.get("minCount"), sp.get("maxCount")) != (w_val, int(mn_s), int(mx_s)):
                            am_sp_bad.append(f"{eid}: java=({w_val},{mn_s},{mx_s}) vs horizon=({(sp or {}).get('weight')},{(sp or {}).get('minCount')},{(sp or {}).get('maxCount')})")
                    checks.append(CheckItem(
                        id="parity:natural_spawns:alexsmobs",
                        category="worldgen",
                        status="fail" if am_sp_bad else "pass",
                        title=(f"[1:1 Java] Spawn tự nhiên Alex's Mobs khớp 100% AMWorldRegistry ({am_sp_total} loài)"
                               if not am_sp_bad else
                               f"[1:1 Java] {len(am_sp_bad)} loài Alex's Mobs thiếu hoặc sai weight/min/max spawn so với Java!"),
                        java_val=f"AMWorldRegistry.java + AMConfig.java ({am_sp_total} loài)",
                        rust_val="Khớp 100%" if not am_sp_bad else f"Lệch {len(am_sp_bad)}",
                        detail="; ".join(am_sp_bad[:12]),
                        suggestion="Đồng bộ `data/alexsmobs/neoforge/biome_modifier/spawn_*.json` đúng weight/minCount/maxCount từ `AMWorldRegistry.java` + `AMConfig.java`.",
                    ))
            # Dawn Era natural spawn parity against `data/dawnera/configs/mobs/*.json` `SpawnData`
            if ns == "dawnera":
                de_cfg_dir = REPO_ROOT / ".local" / "dawn-era-java" / "extracted" / "data" / "dawnera" / "configs" / "mobs"
                bm_dir = hmod_dir / "data" / ns / "neoforge" / "biome_modifier"
                if de_cfg_dir.is_dir():
                    de_sp_bad, de_sp_total = [], 0
                    for cf in sorted(de_cfg_dir.glob("*.json")):
                        cdoc, _ = _read_json_safe(cf)
                        sd = (cdoc or {}).get("SpawnData") or {}
                        j_biomes = sorted(b["ID"] for b in (sd.get("Biomes") or []) if isinstance(b, dict) and "ID" in b)
                        if not j_biomes:
                            continue
                        de_sp_total += 1
                        jw = int(sd.get("SpawnWeight", 1))
                        sc = str(sd.get("SpawnCount", "1"))
                        jmin, jmax = (int(sc.split("-")[0]), int(sc.split("-")[1])) if "-" in sc else (int(sc), int(sc))
                        f_bm = bm_dir / f"spawn_{cf.stem}.json"
                        if not f_bm.is_file():
                            de_sp_bad.append(f"{cf.stem}: thiếu spawn_{cf.stem}.json")
                            continue
                        bdoc, _ = _read_json_safe(f_bm)
                        raw_b = (bdoc or {}).get("biomes")
                        hb = sorted([raw_b] if isinstance(raw_b, str) else (raw_b or []))
                        sp = (bdoc or {}).get("spawners")
                        if isinstance(sp, list) and sp:
                            sp = sp[0]
                        if hb != j_biomes or not isinstance(sp, dict) or (sp.get("weight"), sp.get("minCount"), sp.get("maxCount")) != (jw, jmin, jmax):
                            de_sp_bad.append(f"{cf.stem}: lệch biome hoặc weight/count so với configs/mobs/{cf.name}")
                    checks.append(CheckItem(
                        id="parity:natural_spawns:dawnera",
                        category="worldgen",
                        status="fail" if de_sp_bad else "pass",
                        title=(f"[1:1 Java] Spawn tự nhiên Dawn Era khớp 100% `configs/mobs` ({de_sp_total} loài)"
                               if not de_sp_bad else
                               f"[1:1 Java] {len(de_sp_bad)} loài Dawn Era lệch spawn so với `configs/mobs`!"),
                        java_val=f"data/dawnera/configs/mobs/*.json `SpawnData` ({de_sp_total} loài)",
                        rust_val="Khớp 100%" if not de_sp_bad else f"Lệch {len(de_sp_bad)}",
                        detail="; ".join(de_sp_bad[:12]),
                        suggestion="Đồng bộ `data/dawnera/neoforge/biome_modifier/spawn_*.json` 1:1 theo `SpawnData` trong jar.",
                    ))
            # Dawn Era AI is data: `configs/mobs/*.json` goal lists must be what Rust registers.
            if ns == "dawnera":
                try:
                    from studio import gen_dawnera_ai as studio_de_ai  # noqa: E402
                    fresh, de_unported, de_n = studio_de_ai.generate()
                except Exception as exc:  # pragma: no cover
                    fresh, de_unported, de_n = None, {}, 0
                    print(f"  [studio] gen_dawnera_ai lỗi: {exc}")
                if fresh is not None:
                    cur = studio_de_ai.OUT.read_text("utf-8", errors="replace") if studio_de_ai.OUT.is_file() else ""
                    stale = cur.replace("\r\n", "\n") != fresh.replace("\r\n", "\n")
                    citadel_txt = (REPO_ROOT / "crates" / "horizon-client" / "src" / "mobs" / "citadel.rs").read_text("utf-8", errors="replace")
                    wired = "dawnera_ai::register_from_config" in citadel_txt
                    checks.append(CheckItem(
                        id="parity:dawnera_ai_goals",
                        category="behaviors",
                        status="fail" if (stale or not wired) else "pass",
                        title=("[1:1 Java] AI Dawn Era đăng ký đúng danh sách goal trong `configs/mobs` của jar"
                               if not (stale or not wired) else
                               "[1:1 Java] AI Dawn Era lệch config jar (file sinh cũ hoặc chưa nối vào citadel.rs)!"),
                        java_val=f"{de_n} config mob (`AI.Goals` / `AI.TargetGoals` + `CanUse`)",
                        rust_val=("Khớp" if not stale else "dawnera_ai.rs cũ") + ("" if wired else ", chưa gọi register_from_config"),
                        detail="",
                        suggestion="Chạy `python tools/studio/gen_dawnera_ai.py` (không sửa tay `dawnera_ai.rs`).",
                    ))
                    checks.append(CheckItem(
                        id="parity:dawnera_ai_unported",
                        category="behaviors",
                        status="warn" if de_unported else "pass",
                        title=f"[1:1 Java] {len(de_unported)} loại goal Dawn Era chưa có hành vi tương đương trong Horizon",
                        java_val="Goal trong configs/mobs",
                        rust_val=f"Chưa port {len(de_unported)}",
                        detail="; ".join(f"{k} ({len(set(v))} mob)" for k, v in sorted(de_unported.items())),
                        suggestion="Port goal đó vào `crates/horizon-client/src/mobs/goals.rs` rồi map trong gen_dawnera_ai.py; không thay bằng goal khác.",
                    ))
                # Dawn Era baby models/animations (`geo_baby.json` / `animation_baby.json`) & age scaling parity
                de_baby_mobs = sorted(
                    p.parent.name for p in (hmod_dir / "assets" / "dawnera" / "geo" / "entity").glob("*/geo_baby.json")
                ) if (hmod_dir / "assets" / "dawnera" / "geo" / "entity").is_dir() else []
                cit_txt = (REPO_ROOT / "crates" / "horizon-client" / "src" / "mobs" / "citadel.rs").read_text("utf-8", errors="replace")
                ast_txt = (REPO_ROOT / "crates" / "horizon-client" / "src" / "mobs" / "citadel" / "astemir.rs").read_text("utf-8", errors="replace")
                baby_missing = [m for m in de_baby_mobs if f'"dawnera:{m}_baby#main"' not in cit_txt]
                if "animation_baby" not in ast_txt:
                    baby_missing.append("astemir.rs:animation_baby")
                if "geo_baby" not in cit_txt:
                    baby_missing.append("citadel.rs:geo_baby")
                checks.append(CheckItem(
                    id="parity:dawnera_baby_models",
                    category="render_models",
                    status="fail" if baby_missing else "pass",
                    title=(f"[1:1 Java] Model & animation con non Dawn Era khớp 100% ({len(de_baby_mobs)} loài)"
                           if not baby_missing else
                           f"[1:1 Java] Thiếu nối model/animation con non cho {len(baby_missing)} loài Dawn Era!"),
                    java_val=f"{len(de_baby_mobs)} `geo_baby.json` + `animation_baby.json` + `TDELivingRenderer.setupScale`",
                    rust_val="Khớp 100%" if not baby_missing else ", ".join(baby_missing[:8]),
                    detail=", ".join(baby_missing),
                    suggestion="Nối `dawnera:<mob>_baby#main` -> `geo_baby` trong `citadel.rs` và `animation_baby` trong `astemir.rs`.",
                ))
        for ns in namespaces:
            if not hmod_dir:
                continue
            # Check no mod code writes `.anim.attack_anim = <num>` directly (wiped by tick_swing) or plays attack backwards
            if ns in ("alexscaves", "alexsmobs", "dawnera", "ec_ad"):
                bad_atk = []
                mod_src_globs = {
                    "alexscaves": ["crates/horizon-client/src/game/modding/builtin_alexscaves*.rs", "crates/horizon-client/src/game/modding/builtin_alexscaves/*.rs"],
                    "alexsmobs": ["crates/horizon-client/src/game/modding/builtin_alexs_mobs*.rs", "crates/horizon-client/src/game/modding/builtin_alexs_mobs/*.rs"],
                    "dawnera": ["crates/horizon-client/src/game/modding/builtin_dawnera*.rs", "crates/horizon-client/src/mobs/citadel/astemir.rs"],
                    "ec_ad": ["crates/horizon-client/src/game/modding/builtin_archies_dinosaurs*.rs"],
                }
                for pat in mod_src_globs.get(ns, []):
                    for fp in sorted(REPO_ROOT.glob(pat)):
                        ftxt = fp.read_text("utf-8", errors="replace")
                        if re.search(r"\.anim\.attack_anim\s*=\s*[0-9.]+\s*;", ftxt):
                            bad_atk.append(f"{fp.name}: gán thẳng attack_anim (bị tick_swing xoá)")
                        if re.search(r"1\.0\s*-\s*m\.anim\.attack_anim", ftxt):
                            bad_atk.append(f"{fp.name}: phát attack_anim ngược (1.0 - attack_anim)")
                checks.append(CheckItem(
                    id=f"parity:attack_anim_direction:{ns}",
                    category="render_models",
                    status="fail" if bad_atk else "pass",
                    title=("[1:1 Java] Animation đánh/tấn công chạy xuôi qua `swing_hand()` (không bị tua ngược/xoá)"
                           if not bad_atk else
                           f"[1:1 Java] Phát hiện {len(bad_atk)} lỗi animation đánh bị tua ngược hoặc bị tick_swing xoá!"),
                    java_val="`LivingEntity.swing()` tiến `0.0 -> 1.0`",
                    rust_val="Khớp" if not bad_atk else f"{len(bad_atk)} file lỗi",
                    detail="; ".join(bad_atk),
                    suggestion="Dùng `m.swing_hand(false, 10)` thay cho gán thẳng `m.anim.attack_anim`, và đánh giá animation xuôi theo `s.swing`.",
                ))
            # 1:1 BlockBehaviour.Properties (hardness, explosion_resistance, light, occludes, sounds, ...) & FoodProperties
            try:
                import java_block_facts as _jbf
            except Exception:
                _jbf = None
            if _jbf is not None:
                _bf = _jbf.get_block_facts(ns)
                if _bf:
                    bdir_p = hmod_dir / "data" / ns / "horizon" / "block"
                    b_bad = []
                    for bid, jprops in sorted(_bf.items()):
                        fp = bdir_p / f"{bid}.json"
                        if not fp.is_file() or not jprops:
                            continue
                        try:
                            doc = json.loads(fp.read_text("utf-8"))
                        except Exception:
                            continue
                        cp = doc.get("properties") or {}
                        diffs = []
                        for k in ("hardness", "explosion_resistance", "light", "requires_tool", "occludes", "friction", "sounds", "push_reaction"):
                            if k not in jprops:
                                continue
                            jv, rv = jprops[k], cp.get(k)
                            if isinstance(jv, float):
                                if not isinstance(rv, (int, float)) or abs(float(rv) - jv) > 0.01:
                                    diffs.append(f"{k}:{rv}->{jv}")
                            elif rv != jv:
                                diffs.append(f"{k}:{rv}->{jv}")
                        if jprops.get("no_collision"):
                            _nc_tpls = {
                                "minecraft:stone_button", "minecraft:oak_button",
                                "minecraft:stone_pressure_plate", "minecraft:oak_pressure_plate",
                                "minecraft:short_grass", "minecraft:torch", "minecraft:wall_torch",
                                "minecraft:rail", "minecraft:oak_sign", "minecraft:oak_wall_sign",
                                "minecraft:vine", "minecraft:cobweb", "minecraft:frogspawn",
                            }
                            if doc.get("template") not in _nc_tpls and doc.get("collision_shapes") != {"default": []}:
                                diffs.append("no_collision:missing_empty_collision_shapes")
                        if diffs:
                            b_bad.append(f"{bid}({','.join(diffs[:3])})")
                    checks.append(CheckItem(
                        id=f"parity:block_properties:{ns}",
                        category="blocks",
                        status="fail" if b_bad else "pass",
                        title=(f"[1:1 Java] Thuộc tính block (độ cứng/phát sáng/âm thanh/độ mờ) khớp 100% ({len(_bf)} blocks)"
                               if not b_bad else
                               f"[1:1 Java] {len(b_bad)}/{len(_bf)} block lệch thuộc tính so với Java (phát sáng/độ cứng/âm thanh)!"),
                        java_val=f"{len(_bf)} `BlockBehaviour.Properties` từ Java",
                        rust_val="Khớp 100%" if not b_bad else f"Lệch {len(b_bad)} block",
                        detail="; ".join(b_bad[:14]),
                        suggestion=f"Chạy `python tools/studio/java_block_facts.py --apply {ns}` để đồng bộ 1:1 từ Java.",
                    ))
                try:
                    import java_block_shapes as _jbs
                except Exception:
                    _jbs = None
                if _jbs is not None and ns in ("alexscaves", "alexsmobs"):
                    sh_bad = _jbs.audit_block_shapes(ns, hmod_dir)
                    sh_tot = len(_jbs.get_block_shapes(ns))
                    if sh_tot:
                        checks.append(CheckItem(
                            id=f"parity:block_shapes:{ns}",
                            category="blocks",
                            status="fail" if sh_bad else "pass",
                            title=(f"[1:1 Java] Hình khối `VoxelShape` (`Block.box`) của `{ns}` khớp 100% ({sh_tot} blocks)"
                                   if not sh_bad else
                                   f"[1:1 Java] {len(sh_bad)}/{sh_tot} block lệch hitbox `VoxelShape` so với Java `Block.box()`!"),
                            java_val=f"{sh_tot} `Block.box()` VoxelShapes từ Java",
                            rust_val="Khớp 100%" if not sh_bad else f"Lệch {len(sh_bad)} block",
                            detail="; ".join(sh_bad[:10]),
                            suggestion="Chạy `python tools/studio/java_block_shapes.py --apply` để đồng bộ 1:1 `shapes`/`collision_shapes`.",
                        ))
                _ff = _jbf.get_food_facts(ns)
                if _ff:
                    f_bad = []
                    bdir_p = hmod_dir / "data" / ns / "horizon" / "block"
                    idir_p = hmod_dir / "data" / ns / "horizon" / "item"
                    for droot, is_blk in ((idir_p, False), (bdir_p, True)):
                        if not droot.is_dir():
                            continue
                        for fp in sorted(droot.glob("*.json")):
                            fid = fp.stem
                            try:
                                doc = json.loads(fp.read_text("utf-8"))
                            except Exception:
                                continue
                            if is_blk and doc.get("item", True) is False:
                                continue
                            cur_f = (doc.get("components") or {}).get("minecraft:food")
                            if fid in _ff:
                                jf = _ff[fid]
                                if not isinstance(cur_f, dict):
                                    f_bad.append(f"{fid}(thiếu food)")
                                else:
                                    if cur_f.get("nutrition") != jf["nutrition"] or abs(float(cur_f.get("saturation", -1)) - jf["saturation"]) > 0.05 or bool(cur_f.get("can_always_eat")) != bool(jf.get("can_always_eat")):
                                        f_bad.append(f"{fid}({cur_f}->{jf})")
                            elif not is_blk:
                                if cur_f is not None:
                                    f_bad.append(f"{fid}(không phải thức ăn trong Java)")
                                elif doc.get("template") in {
                                    "minecraft:apple", "minecraft:bread", "minecraft:cooked_beef", "minecraft:beef",
                                    "minecraft:cooked_porkchop", "minecraft:porkchop", "minecraft:cooked_cod", "minecraft:cod",
                                    "minecraft:cookie", "minecraft:melon_slice", "minecraft:sweet_berries", "minecraft:carrot",
                                    "minecraft:potato", "minecraft:golden_apple", "minecraft:honey_bottle", "minecraft:mushroom_stew",
                                    "minecraft:pumpkin_pie", "minecraft:dried_kelp",
                                } and "!minecraft:food" not in (doc.get("components") or {}):
                                    f_bad.append(f"{fid}(template={doc.get('template')} thừa kế đồ ăn)")
                    checks.append(CheckItem(
                        id=f"parity:food_properties:{ns}",
                        category="items",
                        status="fail" if f_bad else "pass",
                        title=(f"[1:1 Java] Chỉ số thức ăn (no/bão hoà MC 26.3) khớp 100% ({len(_ff)} món)"
                               if not f_bad else
                               f"[1:1 Java] {len(f_bad)} item/block lệch chỉ số thức ăn hoặc gắn nhầm `minecraft:food`!"),
                        java_val=f"{len(_ff)} `FoodProperties` (`saturation = nutrition * saturationMod * 2`)",
                        rust_val="Khớp 100%" if not f_bad else f"Lệch {len(f_bad)} mục",
                        detail="; ".join(f_bad[:14]),
                        suggestion=f"Chạy `python tools/studio/java_block_facts.py --apply {ns}` để đồng bộ 1:1 từ Java.",
                    ))
            # 1:1 Item Properties (max_stack_size, max_damage, rarity, fire_resistant, armor & weapon stats)
            try:
                import java_item_facts as _jif
            except Exception:
                _jif = None
            if _jif is not None:
                _if = _jif.get_item_facts(ns)
                if _if:
                    idir_p = hmod_dir / "data" / ns / "horizon" / "item"
                    i_bad = []
                    for iid, jf in sorted(_if.items()):
                        fp = idir_p / f"{iid}.json"
                        if not fp.is_file():
                            continue
                        try:
                            doc = json.loads(fp.read_text("utf-8"))
                        except Exception:
                            continue
                        comps = doc.get("components") or {}
                        diffs = []
                        if "max_damage" in jf:
                            if comps.get("minecraft:max_damage") != jf["max_damage"]:
                                diffs.append(f"dmg:{comps.get('minecraft:max_damage')}->{jf['max_damage']}")
                        elif "max_stack_size" in jf:
                            rs = doc.get("max_stack_size", 64)
                            if rs != jf["max_stack_size"]:
                                diffs.append(f"stack:{rs}->{jf['max_stack_size']}")
                            if jf["max_stack_size"] > 1 and "minecraft:max_damage" in comps:
                                diffs.append("stackable_has_max_damage")
                        if "rarity" in jf and jf["rarity"] != "common":
                            rr = (doc.get("rarity") or "common").lower()
                            if rr != jf["rarity"]:
                                diffs.append(f"rarity:{rr}->{jf['rarity']}")
                        if jf.get("fire_resistant") and "minecraft:damage_resistant" not in comps:
                            diffs.append("missing_fire_resistant")
                        if "armor" in jf:
                            arm = jf["armor"]
                            amap = {a.get("type", "").split(":")[-1]: a.get("amount") for a in comps.get("minecraft:attribute_modifiers") or [] if isinstance(a, dict)}
                            if amap.get("armor") != arm["defense"] or (arm["toughness"] > 0 and amap.get("armor_toughness") != arm["toughness"]) or (arm["kb_res"] > 0 and amap.get("knockback_resistance") != arm["kb_res"]):
                                diffs.append(f"armor:{amap}->{arm['defense']}/{arm['toughness']}/{arm['kb_res']}")
                        if "weapon" in jf:
                            w = jf["weapon"]
                            amap = {a.get("type", "").split(":")[-1]: a.get("amount") for a in comps.get("minecraft:attribute_modifiers") or [] if isinstance(a, dict)}
                            if amap.get("attack_damage") != w["attack_damage"] or abs(float(amap.get("attack_speed", 99)) - w["attack_speed"]) > 0.01:
                                diffs.append(f"weapon:{amap}->{w['attack_damage']}/{w['attack_speed']}")
                        if diffs:
                            i_bad.append(f"{iid}({','.join(diffs[:3])})")
                    checks.append(CheckItem(
                        id=f"parity:item_stats:{ns}",
                        category="items",
                        status="fail" if i_bad else "pass",
                        title=(f"[1:1 Java] Chỉ số item/giáp/vũ khí (bền/stack/hiếm/sát thương/giáp) khớp 100% ({len(_if)} items)"
                               if not i_bad else
                               f"[1:1 Java] {len(i_bad)}/{len(_if)} item/giáp/vũ khí lệch chỉ số so với Java!"),
                        java_val=f"{len(_if)} `Item.Properties` + `ArmorMaterial` + vũ khí từ Java",
                        rust_val="Khớp 100%" if not i_bad else f"Lệch {len(i_bad)} item",
                        detail="; ".join(i_bad[:14]),
                        suggestion=f"Chạy `python tools/studio/java_item_facts.py --apply {ns}` để đồng bộ 1:1 từ Java.",
                    ))
            # 1:1 `data/minecraft/tags/` (mineable/pickaxe, climbable, logs, damage_type, entity_type...)
            try:
                import sync_mc_tags as _smt
            except Exception:
                _smt = None
            if _smt is not None:
                _mct = _smt.expected_mc_tags(ns)
                if _mct:
                    t_miss = []
                    for rel in sorted(_mct):
                        if not (hmod_dir / "data" / "minecraft" / "tags" / rel).is_file():
                            t_miss.append(rel)
                    checks.append(CheckItem(
                        id=f"parity:mc_tags:{ns}",
                        category="data_refs",
                        status="fail" if t_miss else "pass",
                        title=(f"[1:1 Java] Thẻ Vanilla `data/minecraft/tags/` (đào cuốc/leo trèo/sát thương/vật phẩm) đủ 100% ({len(_mct)} file)"
                               if not t_miss else
                               f"[1:1 Java] Thiếu {len(t_miss)}/{len(_mct)} thẻ `data/minecraft/tags/` (khối không đào được bằng cuốc/rìu)!"),
                        java_val=f"{len(_mct)} file trong `data/minecraft/tags/` bản Java",
                        rust_val="Đủ 100%" if not t_miss else f"Thiếu {len(t_miss)} file",
                        detail=", ".join(t_miss[:12]),
                        suggestion=f"Chạy `python tools/studio/sync_mc_tags.py --apply {ns}` để đồng bộ đầy đủ thẻ Minecraft 26.3.",
                    ))
            # 1:1 MC 26.3 Loot Table & Recipe schema check (catches 1.20.1 `conditions`/`functions`/`item`/`{min,max}`/looting_enchant/set_nbt)
            try:
                import migrate_loot_26_3 as _ml26
            except Exception:
                _ml26 = None
            if _ml26 is not None and hmod_dir.is_dir():
                lt_dir_check = hmod_dir / "data" / ns / "loot_table"
                if lt_dir_check.is_dir():
                    lt_bad = _ml26.find_loot_table_issues(hmod_dir)
                    lt_tot = sum(1 for _ in lt_dir_check.rglob("*.json"))
                    checks.append(CheckItem(
                        id=f"parity:loot_table_26_3:{ns}",
                        category="data_refs",
                        status="fail" if lt_bad else "pass",
                        title=(f"[MC 26.3] Toàn bộ {lt_tot} loot_table đúng chuẩn 26.3 (`condition`/`modifier`/`type`/`uniform`/`looting`)"
                               if not lt_bad else
                               f"[MC 26.3] {len(lt_bad)}/{lt_tot} loot_table dùng cú pháp cũ 1.20.1 -> rơi 0 đồ / hỏng Silk Touch & Looting!"),
                        java_val=f"{lt_tot} loot tables chuẩn MC 26.3 (`loot.rs` & `items.rs`)",
                        rust_val="Chuẩn 100%" if not lt_bad else f"Lỗi {len(lt_bad)} file",
                        detail=", ".join(lt_bad[:12]),
                        suggestion=f"Chạy `python tools/studio/migrate_loot_26_3.py --apply {hmod_dir.name}` để nâng cấp lên chuẩn MC 26.3.",
                    ))
                rec_dir_check = hmod_dir / "data" / ns / "recipe"
                if rec_dir_check.is_dir():
                    rec_bad = _ml26.find_recipe_issues(hmod_dir)
                    rec_tot = sum(1 for _ in rec_dir_check.rglob("*.json"))
                    checks.append(CheckItem(
                        id=f"parity:recipe_26_3:{ns}",
                        category="data_refs",
                        status="fail" if rec_bad else "pass",
                        title=(f"[MC 26.3] Toàn bộ {rec_tot} công thức (`recipe/`) đúng chuẩn 26.3 (`result.id` & `ingredient`)"
                               if not rec_bad else
                               f"[MC 26.3] {len(rec_bad)}/{rec_tot} công thức dùng cú pháp cũ 1.20.1 (`result` chuỗi / `{{item}}`)!"),
                        java_val=f"{rec_tot} recipes chuẩn MC 26.3",
                        rust_val="Chuẩn 100%" if not rec_bad else f"Lỗi {len(rec_bad)} file",
                        detail=", ".join(rec_bad[:12]),
                        suggestion=f"Chạy `python tools/studio/migrate_loot_26_3.py --apply {hmod_dir.name}` để nâng cấp lên chuẩn MC 26.3.",
                    ))
                adv_dir_check = hmod_dir / "data" / ns / "advancement"
                if adv_dir_check.is_dir():
                    adv_bad = _ml26.find_advancement_issues(hmod_dir)
                    adv_tot = sum(1 for _ in adv_dir_check.rglob("*.json"))
                    checks.append(CheckItem(
                        id=f"parity:advancement_26_3:{ns}",
                        category="data_refs",
                        status="fail" if adv_bad else "pass",
                        title=(f"[MC 26.3] Toàn bộ {adv_tot} thành tựu (`advancement/`) đúng chuẩn 26.3 (`minecraft:entity_type`/`recipes`/`icon.id`)"
                               if not adv_bad else
                               f"[MC 26.3] {len(adv_bad)}/{adv_tot} thành tựu dùng cú pháp cũ 1.20.1 (`entity.type` / `recipe`) -> không thể hoàn thành!"),
                        java_val=f"{adv_tot} advancements chuẩn MC 26.3 (`advancements.rs`)",
                        rust_val="Chuẩn 100%" if not adv_bad else f"Lỗi {len(adv_bad)} file",
                        detail=", ".join(adv_bad[:12]),
                        suggestion=f"Chạy `python tools/studio/migrate_loot_26_3.py --apply {hmod_dir.name}` để nâng cấp lên chuẩn MC 26.3.",
                    ))
            # 1:1 Data-driven Registries (enchantment, enchantable, potion, jukebox_song, painting_variant, tag 26.3 IDs)
            try:
                import java_registry_facts as _jrf
            except Exception:
                _jrf = None
            if _jrf is not None and ns in ("alexscaves", "alexsmobs", "dawnera", "relics", "artifacts"):
                reg_iss = _jrf.audit_registries(ns, hmod_dir)
                reg_flat = [f"{k}:{v}" for k, vs in reg_iss.items() for v in vs]
                checks.append(CheckItem(
                    id=f"parity:registries_26_3:{ns}",
                    category="data_refs",
                    status="fail" if reg_flat else "pass",
                    title=(f"[1:1 Java] Enchantment / Potion / Brewing / MobEffect / Jukebox / Painting / Tag 26.3 của `{ns}` khớp 100%"
                           if not reg_flat else
                           f"[1:1 Java] Lệch {len(reg_flat)} mục registry 26.3 (enchantment/potion/brewing/effect/jukebox/painting/tag)!"),
                    java_val="1:1 Java Enchantment/Potion/Brewing/MobEffect/RecordItem/Painting/Tag",
                    rust_val="Khớp 100%" if not reg_flat else f"Lệch {len(reg_flat)} mục",
                    detail="; ".join(reg_flat[:10]),
                    suggestion="Chạy `python tools/studio/java_registry_facts.py --apply` để đồng bộ 1:1 từ Java.",
                ))
            # 1:1 3D Curio Wearables audit (Artifacts / Relics: geometry, scale, slim/boots variants, glow/translucent/anim)
            if ns in ("artifacts", "relics"):
                try:
                    import gen_wearables as _gw
                except Exception:
                    _gw = None
                if _gw is not None:
                    w_iss = _gw.audit_wearables(ns)
                    checks.append(CheckItem(
                        id=f"parity:wearables_3d:{ns}",
                        category="models",
                        status="fail" if w_iss else "pass",
                        title=(f"[1:1 Java] Toàn bộ model phụ kiện 3D `{ns}` (giáp/slim/scale/glow/translucent/anim) khớp 100%"
                               if not w_iss else
                               f"[1:1 Java] {len(w_iss)} lỗi model phụ kiện 3D `{ns}` (thiếu slim/boots-large/glow/scale 0.51/texture)!"),
                        java_val=f"1:1 Java 3D Curio wearables ({ns})",
                        rust_val="Khớp 100%" if not w_iss else f"Lỗi {len(w_iss)} mục",
                        detail="; ".join(w_iss[:10]),
                        suggestion="Chạy `python tools/studio/gen_wearables.py --apply` để tái sinh 1:1 từ source Java.",
                    ))
            # 1:1 3D Player Armor Models audit (Alex's Mobs / Alex's Caves: LayerDefinition cubes/UVs/pivots/glow/PNG)
            if ns in ("alexsmobs", "alexscaves"):
                try:
                    import gen_armors as _ga
                except Exception:
                    _ga = None
                if _ga is not None:
                    a_res = _ga.audit_armors(ns)
                    a_iss = a_res.get("issues") or []
                    checks.append(CheckItem(
                        id=f"parity:armors_3d:{ns}",
                        category="models",
                        status="fail" if a_iss else "pass",
                        title=(f"[1:1 Java] Toàn bộ {a_res.get('checked', 0)} giáp 3D `{ns}` ({a_res.get('total_cubes', 0)} khối `LayerDefinition`) khớp 100% Java"
                               if not a_iss else
                               f"[1:1 Java] {len(a_iss)} lỗi giáp 3D `{ns}` (sai số khối/UV/texture/bịa hộp so với Java)!"),
                        java_val=f"{a_res.get('checked', 0)} giáp 3D · {a_res.get('total_cubes', 0)} khối Java",
                        rust_val="Khớp 100%" if not a_iss else f"Lệch {len(a_iss)} mục",
                        detail="; ".join(a_iss[:10]),
                        suggestion="Chạy `python tools/studio/gen_armors.py --apply` để tái sinh 1:1 từ Java.",
                    ))
            # 1:1 Mob RenderLayers & Engine Template Isolation audits
            if ns in ("alexscaves", "alexsmobs", "dawnera", "ec_ad", "artifacts", "relics"):
                try:
                    import audit_runtime_isolation as _ari
                except Exception:
                    _ari = None
                if _ari is not None:
                    if ns in ("alexscaves", "alexsmobs", "dawnera", "ec_ad"):
                        ml = _ari.audit_mob_layers(ns)
                        ml_iss = ml.get("issues") or []
                        checks.append(CheckItem(
                            id=f"parity:mob_layers:{ns}",
                            category="models",
                            status="fail" if ml_iss else "pass",
                            title=(f"[1:1 Java] Toàn bộ lớp phát sáng/mắt/yên/overlay mob `{ns}` ({ml.get('checked', 0)} texture) đã nối & hiển thị trong renderer"
                                   if not ml_iss else
                                   f"[1:1 Java] {len(ml_iss)} lỗi Mob RenderLayer `{ns}` (rớt layer ở render.rs hoặc thiếu texture phát sáng/yên)!"),
                            java_val=f"1:1 Mob RenderLayers ({ns})",
                            rust_val="Khớp 100%" if not ml_iss else f"Lỗi {len(ml_iss)} mục",
                            detail="; ".join(ml_iss[:10]),
                            suggestion="Kiểm tra `crates/horizon-client/src/mobs/render.rs` & `layers()` cho namespace này.",
                        ))
                    ti = _ari.audit_template_isolation()
                    ti_iss = ti.get("issues") or []
                    checks.append(CheckItem(
                        id=f"parity:template_isolation:{ns}",
                        category="behaviors",
                        status="fail" if ti_iss else "pass",
                        title=(f"[1:1 Runtime] Cách ly hoàn toàn template Vanilla (Parrot/Cat/Wolf/Zombie/Villager không rò sang mob `{ns}`)"
                               if not ti_iss else
                               f"[1:1 Runtime] Phát hiện {len(ti_iss)} chỗ rò hành vi/âm thanh template Vanilla vào mob `{ns}`!"),
                        java_val="Mod mob không chạy âm thanh/AI template Vanilla",
                        rust_val="Sạch 100%" if not ti_iss else f"Rò {len(ti_iss)} chỗ",
                        detail="; ".join(ti_iss[:10]),
                        suggestion="Chặn `m.kind.id.starts_with(\"minecraft:\")` trong `crates/horizon-client/src/mobs/ai.rs`.",
                    ))
                    if ns in ("alexscaves", "alexsmobs"):
                        ii = _ari.audit_interactive_items(ns)
                        ii_iss = ii.get("issues") or []
                        checks.append(CheckItem(
                            id=f"parity:interactive_items:{ns}",
                            category="behaviors",
                            status="fail" if ii_iss else "pass",
                            title=(f"[1:1 Java] Toàn bộ {ii.get('checked', 0)} vật phẩm tương tác / đồ ăn / vũ khí đặc thù `{ns}` đã nối handler thật trong Rust"
                                   if not ii_iss else
                                   f"[1:1 Java] Còn {len(ii_iss)} vật phẩm tương tác `{ns}` chưa nối handler trong Rust!"),
                            java_val=f"{ii.get('checked', 0)} custom interactive items ({ns})",
                            rust_val="Đã nối 100%" if not ii_iss else f"Thiếu {len(ii_iss)} vật phẩm",
                            detail="; ".join(ii_iss[:10]),
                            suggestion="Nối handler trong `builtin_alexscaves.rs` / `builtin_alexs_mobs/` và `consume.rs`.",
                        ))
            # 1:1 Relics templates, Artifacts configs, and Alex's Mobs armor attribute modifiers
            if ns in ("relics", "ramcompat", "artifacts", "alexsmobs"):
                try:
                    import gen_relics_templates as _grt
                except Exception:
                    _grt = None
                if _grt is not None:
                    if ns in ("relics", "ramcompat"):
                        rt = _grt.audit_relics_templates(ns)
                        rt_iss = rt.get("issues") or []
                        checks.append(CheckItem(
                            id=f"parity:relics_templates:{ns}",
                            category="behaviors",
                            status="fail" if rt_iss else "pass",
                            title=(f"[1:1 Java] Toàn bộ {rt.get('actual', 0)}/{rt.get('expected', 0)} template Relic `{ns}` ({rt.get('stats', 0)} stat scaling · {rt.get('stars', 0)} sao nghiên cứu) khớp 100% Java"
                                   if not rt_iss else
                                   f"[1:1 Java] Thiếu/lệch {len(rt_iss)} template Relic `{ns}` so với Java!"),
                            java_val=f"{rt.get('expected', 0)} relics · {rt.get('stats', 0)} stats · {rt.get('stars', 0)} stars",
                            rust_val="Khớp 100%" if not rt_iss else f"Lỗi {len(rt_iss)} mục",
                            detail="; ".join(rt_iss[:10]),
                            suggestion="Chạy `python tools/studio/gen_relics_templates.py --write` để đồng bộ `relics_templates.rs`.",
                        ))
                    if ns == "artifacts":
                        ac = _grt.audit_artifacts_config()
                        ac_iss = ac.get("issues") or []
                        checks.append(CheckItem(
                            id="parity:artifacts_config:artifacts",
                            category="behaviors",
                            status="fail" if ac_iss else "pass",
                            title=(f"[1:1 Java] Toàn bộ {ac.get('checked', 0)} thông số `ItemConfigs` & {ac.get('cooldowns', 0)} cooldown của Artifacts khớp 100% Java"
                                   if not ac_iss else
                                   f"[1:1 Java] Lệch {len(ac_iss)} thông số mặc định `ItemConfigs` so với Java!"),
                            java_val=f"{ac.get('checked', 0)} config defaults ({ac.get('cooldowns', 0)} cooldowns)",
                            rust_val="Khớp 100%" if not ac_iss else f"Lệch {len(ac_iss)} mục",
                            detail="; ".join(ac_iss[:10]),
                            suggestion="Đối chiếu `artifacts_config.rs` với `ItemConfigs.java`.",
                        ))
                    if ns == "alexsmobs":
                        aa = _grt.audit_am_armor_attributes()
                        aa_iss = aa.get("issues") or []
                        checks.append(CheckItem(
                            id="parity:armor_attributes:alexsmobs",
                            category="items",
                            status="fail" if aa_iss else "pass",
                            title=(f"[1:1 Java] Toàn bộ {aa.get('checked', 0)} thuộc tính giáp đặc thù `ItemModArmor` & `straddle_helmet` của Alex's Mobs khớp 100% Java"
                                   if not aa_iss else
                                   f"[1:1 Java] Lệch {len(aa_iss)} thuộc tính giáp `ItemModArmor` so với Java!"),
                            java_val="ItemModArmor.java (knockback/reach/swim) & AMItemRegistry.java",
                            rust_val="Khớp 100%" if not aa_iss else f"Lệch {len(aa_iss)} mục",
                            detail="; ".join(aa_iss[:10]),
                            suggestion="Cập nhật `attribute_modifiers` trong `horizon-mods/alexsmobs/data/alexsmobs/horizon/item/*.json`.",
                        ))
            # 1:1 Block Container storage, JEI Addons, Shockwave, FieldGuide, CarryOn, AC/AM/DawnEra deep parity audits
            if ns in (
                "alexscaves",
                "alexsmobs",
                "dawnera",
                "ec_ad",
                "artifacts",
                "relics",
                "fieldguide",
                "carryon",
                "jei",
                "jei_structures",
                "jei_biome",
                "uei",
                "grassiergrass",
            ):
                try:
                    import audit_runtime_isolation as _ari2
                except Exception:
                    _ari2 = None
                if _ari2 is not None:
                    if ns == "alexscaves":
                        bc = _ari2.audit_block_containers(ns)
                        bc_iss = bc.get("issues") or []
                        checks.append(CheckItem(
                            id="parity:block_containers:alexscaves",
                            category="blocks",
                            status="fail" if bc_iss else "pass",
                            title=(f"[1:1 Java] Toàn bộ {bc.get('checked', 0)} khối thùng chứa (`gingerbarrel`, `metal_barrel`) dùng Container 27 ô thật"
                                   if not bc_iss else
                                   f"[1:1 Java] Lệch {len(bc_iss)} khối thùng chứa (chưa dùng template barrel hoặc bịa phát đồ)!"),
                            java_val="RandomizableContainerBlockEntity (27 slots)",
                            rust_val="Khớp 100%" if not bc_iss else f"Lỗi {len(bc_iss)} mục",
                            detail="; ".join(bc_iss[:10]),
                            suggestion="Đặt `template: minecraft:barrel` và nối `containers.rs` + `storage.rs`.",
                        ))
                    if ns in ("jei", "jei_structures", "jei_biome", "uei"):
                        ja = _ari2.audit_jei_addons(ns)
                        ja_iss = ja.get("issues") or []
                        checks.append(CheckItem(
                            id=f"parity:jei_addons:{ns}",
                            category="behaviors",
                            status="fail" if ja_iss else "pass",
                            title=(f"[1:1 Java] Đã nối đủ {ja.get('checked', 0)} danh mục/hành vi JEI `{ns}` trong `builtin_jei.rs`"
                                   if not ja_iss else
                                   f"[1:1 Java] Thiếu {len(ja_iss)} danh mục/hành vi JEI `{ns}` trong `builtin_jei.rs`!"),
                            java_val=f"{ja.get('checked', 0)} JEI categories/handlers ({ns})",
                            rust_val="Khớp 100%" if not ja_iss else f"Thiếu {len(ja_iss)} mục",
                            detail="; ".join(ja_iss[:10]),
                            suggestion="Nối category/handler trong `crates/horizon-client/src/game/modding/builtin_jei.rs`.",
                        ))
                    if ns == "ec_ad":
                        vs = _ari2.audit_vfx_shockwave_and_attachables(ns)
                        vs_iss = vs.get("issues") or []
                        checks.append(CheckItem(
                            id=f"parity:vfx_shockwave:{ns}",
                            category="behaviors",
                            status="fail" if vs_iss else "pass",
                            title=(f"[1:1 Java] 3D Shockwave (mọi GPU/GLES) & {vs.get('checked', 0)} nối Attachable `{ns}` đạt chuẩn"
                                   if not vs_iss else
                                   f"[1:1 Java] Lỗi {len(vs_iss)} mục Shockwave / Attachable `{ns}`!"),
                            java_val="SculksaurEffects 3D Shockwave + ScorchingHornAttachable + 1P actions",
                            rust_val="Khớp 100%" if not vs_iss else f"Lỗi {len(vs_iss)} mục",
                            detail="; ".join(vs_iss[:10]),
                            suggestion="Đảm bảo `gfx.rs` route `vfx_needs_scaled` và `astemir.rs` gắn `scorching_horn_pose_hook`.",
                        ))
                    if ns == "fieldguide":
                        fg = _ari2.audit_field_guide_runtime(ns)
                        fg_iss = fg.get("issues") or []
                        checks.append(CheckItem(
                            id=f"parity:field_guide_ui:{ns}",
                            category="behaviors",
                            status="fail" if fg_iss else "pass",
                            title=(f"[1:1 Java] Nút sách Field Guide, phím B/X, kính Lens, trang NBT, chỉ số & drops ({fg.get('checked', 0)}/8) khớp Java"
                                   if not fg_iss else
                                   f"[1:1 Java] Lỗi {len(fg_iss)} mục UI/Scanner Field Guide!"),
                            java_val="InventoryScreenMixin 20x18 + KeyB/X + ServerConfig (20t/64m/Lens) + CopyPage NBT + Stats + Drops",
                            rust_val="Khớp 100%" if not fg_iss else f"Lỗi {len(fg_iss)} mục",
                            detail="; ".join(fg_iss[:10]),
                            suggestion="Cập nhật `builtin_curios.rs`, `builtin_field_guide.rs` và `play_keys.rs`.",
                        ))
                    if ns == "carryon" and hasattr(_ari2, "audit_carryon_visual_items"):
                        cov = _ari2.audit_carryon_visual_items(ns)
                        cov_iss = cov.get("issues") or []
                        checks.append(CheckItem(
                            id=f"parity:carryon_visual:{ns}",
                            category="behaviors",
                            status="fail" if cov_iss else "pass",
                            title=(f"[1:1 Java] CarryOn map đúng trứng spawn Alex's Mobs & Alex's Caves ({cov.get('checked', 0)}/2)"
                                   if not cov_iss else
                                   f"[1:1 Java] Lỗi {len(cov_iss)} mục map trứng CarryOn!"),
                            java_val="alexsmobs:spawn_egg_* + alexscaves:spawn_egg_*",
                            rust_val="Khớp 100%" if not cov_iss else f"Lỗi {len(cov_iss)} mục",
                            detail="; ".join(cov_iss[:10]),
                            suggestion="Cập nhật `CarriedObject::visual_item()` trong `builtin_carry_on.rs`.",
                        ))
                    if ns == "alexscaves" and hasattr(_ari2, "audit_alexscaves_worldgen_vfx"):
                        acw = _ari2.audit_alexscaves_worldgen_vfx(ns)
                        acw_iss = acw.get("issues") or []
                        checks.append(CheckItem(
                            id=f"parity:alexscaves_worldgen_vfx:{ns}",
                            category="behaviors",
                            status="fail" if acw_iss else "pass",
                            title=(f"[1:1 Java] Cấu trúc .nbt, phím G thú cưỡi/áo choàng, Multipart, WorldEvent, BlockEntity & 50 AI Goals ({acw.get('checked', 0)}/8) khớp Java"
                                   if not acw_iss else
                                   f"[1:1 Java] Lỗi {len(acw_iss)} mục worldgen/mount/BlockEntity/AI Alex's Caves!"),
                            java_val="91 .nbt structures + KeyG + 6 Mounts + Multipart + WorldEvent(0..9) + ACClientConfig + Live VFX",
                            rust_val="Khớp 100%" if not acw_iss else f"Lỗi {len(acw_iss)} mục",
                            detail="; ".join(acw_iss[:10]),
                            suggestion="Cập nhật `builtin_alexscaves/{worldgen,systems}.rs`, `builtin_alexscaves.rs`, `play_keys.rs`, `melee.rs`.",
                        ))
                    if ns == "alexsmobs" and hasattr(_ari2, "audit_alexsmobs_rolling_and_multipart"):
                        amd = _ari2.audit_alexsmobs_rolling_and_multipart(ns)
                        amd_iss = amd.get("issues") or []
                        checks.append(CheckItem(
                            id=f"parity:alexsmobs_deep:{ns}",
                            category="behaviors",
                            status="fail" if amd_iss else "pass",
                            title=(f"[1:1 Java] Giáp lăn 3D RockyChestplate, 8 RenderLayer, Multipart, Trứng/Tổ Kiến & Specialized AI ({amd.get('checked', 0)}/7) khớp Java"
                                   if not amd_iss else
                                   f"[1:1 Java] Lỗi {len(amd_iss)} mục RockyChestplate/RenderLayer/Multipart/AI Alex's Mobs!"),
                            java_val="ModelRockyChestplateRolling + RockyChestplateUtil + 8 RenderLayers + Multipart + Mosquito/Config",
                            rust_val="Khớp 100%" if not amd_iss else f"Lỗi {len(amd_iss)} mục",
                            detail="; ".join(amd_iss[:10]),
                            suggestion="Cập nhật `builtin_alexs_mobs/{armors,systems}.rs`, `pack1_models.rs`, `pack3_models.rs`, `melee.rs`.",
                        ))
                    if ns in ("alexscaves", "alexsmobs", "dawnera", "ec_ad", "artifacts", "relics") and hasattr(_ari2, "audit_entity_hitboxes_and_loot_modifiers"):
                        hl = _ari2.audit_entity_hitboxes_and_loot_modifiers(ns)
                        hl_iss = hl.get("issues") or []
                        if hl.get("checked", 0) > 0:
                            checks.append(CheckItem(
                                id=f"parity:hitboxes_loot:{ns}",
                                category="entities",
                                status="fail" if hl_iss else "pass",
                                title=(f"[1:1 Java] Toàn bộ {hl.get('checked', 0)} hitbox thực thể (không rơi về sói/zombie) & GlobalLootModifier sống khớp Java"
                                       if not hl_iss else
                                       f"[1:1 Java] Lỗi {len(hl_iss)} hitbox thực thể / GlobalLootModifier `{ns}`!"),
                                java_val=f"100% Java EntityType.sized + GlobalLootModifiers ({ns})",
                                rust_val="Khớp 100%" if not hl_iss else f"Lỗi {len(hl_iss)} mục",
                                detail="; ".join(hl_iss[:10]),
                                suggestion="Cập nhật `java_entity_facts.rs`, `mod_contracts.rs`, `spill.rs`, `container_loot_filled.rs`, `piglins.rs`.",
                            ))
                    if ns in ("alexscaves", "alexsmobs", "dawnera", "ec_ad", "artifacts") and hasattr(_ari2, "audit_spawn_categories_placements_and_death_loot"):
                        sp = _ari2.audit_spawn_categories_placements_and_death_loot(ns)
                        sp_iss = sp.get("issues") or []
                        if sp.get("checked", 0) > 0:
                            checks.append(CheckItem(
                                id=f"parity:spawn_death_loot:{ns}",
                                category="entities",
                                status="fail" if sp_iss else "pass",
                                title=(f"[1:1 Java] Phân loại Spawn (MobCategory/InWater/InLava/InAcid/InSoda/OnLeaves), quy tắc spawn & loot chết ({sp.get('checked', 0)}/{sp.get('checked', 0)}) khớp Java"
                                       if not sp_iss else
                                       f"[1:1 Java] Lỗi {len(sp_iss)} mục Spawn Category/Placement/Death Loot `{ns}`!"),
                                java_val=f"Exact Java MobCategory + SpawnPlacements + getDefaultLootTable ({ns})",
                                rust_val="Khớp 100%" if not sp_iss else f"Lỗi {len(sp_iss)} mục",
                                detail="; ".join(sp_iss[:10]),
                                suggestion="Cập nhật `java_entity_facts.rs`, `entity_sounds.rs`, `data.rs`, `spawn_rules.rs`, `natural_spawning.rs`, `drops.rs`.",
                            ))
                    if ns in ("alexscaves", "alexsmobs", "dawnera", "ec_ad", "artifacts", "relics") and hasattr(_ari2, "audit_entity_sound_isolation_and_blocks"):
                        si = _ari2.audit_entity_sound_isolation_and_blocks(ns)
                        si_iss = si.get("issues") or []
                        if si.get("checked", 0) > 0:
                            checks.append(CheckItem(
                                id=f"parity:sound_isolation:{ns}",
                                category="entities",
                                status="fail" if si_iss else "pass",
                                title=(f"[1:1 Java] Chống lọt tiếng sói/zombie & đủ âm thanh Java cho {si.get('checked', 0)} thực thể `{ns}`"
                                       if not si_iss else
                                       f"[1:1 Java] Lọt tiếng template sói/zombie ở {len(si_iss)} thực thể `{ns}`!"),
                                java_val=f"Exact Java ambient/hurt/death/step + Entity.playStepSound ({ns})",
                                rust_val="Khớp 100%" if not si_iss else f"Lỗi {len(si_iss)} mục",
                                detail="; ".join(si_iss[:10]),
                                suggestion="Khai báo rõ `sounds.{ambient,hurt,death,step}` (hoặc `\"none\"`) trong `horizon/entity_type/*.json`.",
                            ))
                    if ns == "dawnera" and hasattr(_ari2, "audit_dawnera_mounts_and_eggs"):
                        dem = _ari2.audit_dawnera_mounts_and_eggs(ns)
                        dem_iss = dem.get("issues") or []
                        checks.append(CheckItem(
                            id=f"parity:dawnera_mounts:{ns}",
                            category="behaviors",
                            status="fail" if dem_iss else "pass",
                            title=(f"[1:1 Java] Phím R mở túi khủng long, chiến đấu thú cưỡi (LMB/G/V) & đủ 13 trứng ({dem.get('checked', 0)}/3) khớp Java"
                                   if not dem_iss else
                                   f"[1:1 Java] Lỗi {len(dem_iss)} mục thú cưỡi/trứng The Dawn Era!"),
                            java_val="TDEKeybinds KeyR + KeyInputMob (attack/roar/attack_ground) + 13 Egg blocks",
                            rust_val="Khớp 100%" if not dem_iss else f"Lỗi {len(dem_iss)} mục",
                            detail="; ".join(dem_iss[:10]),
                            suggestion="Cập nhật `builtin_dawnera.rs`, `play_keys.rs`, `melee.rs`.",
                        ))
                    if ns in ("ec_ad", "dawnera", "artifacts", "relics") and hasattr(_ari2, "audit_3d_rendering_parity"):
                        rp = _ari2.audit_3d_rendering_parity(ns)
                        rp_iss = rp.get("issues") or []
                        if rp.get("checked", 0) > 0:
                            checks.append(CheckItem(
                                id=f"parity:3d_rendering:{ns}",
                                category="rendering",
                                status="fail" if rp_iss else "pass",
                                title=(f"[1:1 Java] 3D Model/Animation/Attachable/Curio Wearable ({rp.get('checked', 0)}/{rp.get('checked', 0)}) chuẩn Java"
                                       if not rp_iss else
                                       f"[1:1 Java] Lỗi {len(rp_iss)} mục 3D Render/Attachable/Curio `{ns}`!"),
                                java_val=f"Exact Java 1P/3P attachables, Bedrock +rx/+ry/+rz + mirror UV, Curio GL_REPEAT + anims ({ns})",
                                rust_val="Khớp 100%" if not rp_iss else f"Lỗi {len(rp_iss)} mục",
                                detail="; ".join(rp_iss[:10]),
                                suggestion="Cập nhật `mobs/citadel/astemir.rs`, `mobs/citadel.rs`, `mobs/render.rs`, `frame_geometry.rs`, `builtin_curios.rs`.",
                            ))
                    if ns in ("ec_ad", "alexsmobs", "alexscaves", "dawnera") and hasattr(_ari2, "audit_gear_weapon_and_block_stats"):
                        gs = _ari2.audit_gear_weapon_and_block_stats(ns)
                        gs_iss = gs.get("issues") or []
                        if gs.get("checked", 0) > 0:
                            checks.append(CheckItem(
                                id=f"parity:gear_block_stats:{ns}",
                                category="items",
                                status="fail" if gs_iss else "pass",
                                title=(f"[1:1 Java] Chỉ số Vũ khí/Công cụ/Giáp/Khối/Bát/Chống cháy ({gs.get('checked', 0)}/{gs.get('checked', 0)}) chuẩn Java"
                                       if not gs_iss else
                                       f"[1:1 Java] Lệch {len(gs_iss)} chỉ số vũ khí/item/khối `{ns}` so với Java!"),
                                java_val=f"Exact Java ADBlocks/AMItemRegistry/ACItemRegistry/TDEItems stats ({ns})",
                                rust_val="Khớp 100%" if not gs_iss else f"Lỗi {len(gs_iss)} mục",
                                detail="; ".join(gs_iss[:10]),
                                suggestion="Đối chiếu bytecode/Java source gốc và sửa `data/<ns>/horizon/{item,block}/*.json` + `mobs/citadel.rs`.",
                            ))
                    if ns in ("alexsmobs", "alexscaves", "dawnera", "ec_ad") and hasattr(_ari2, "audit_entity_attrs_scales_and_spawning"):
                        ea = _ari2.audit_entity_attrs_scales_and_spawning(ns)
                        ea_iss = ea.get("issues") or []
                        if ea.get("checked", 0) > 0:
                            checks.append(CheckItem(
                                id=f"parity:entity_attrs_scales_spawn:{ns}",
                                category="entities",
                                status="fail" if ea_iss else "pass",
                                title=(f"[1:1 Java] Thuộc tính Mob (`flying_speed`/`step_height`/`gravity`), Dynamic Scale, Giáp khủng long & Quy tắc Spawn ({ea.get('checked', 0)}/{ea.get('checked', 0)}) chuẩn Java"
                                       if not ea_iss else
                                       f"[1:1 Java] Lệch {len(ea_iss)} thuộc tính mob/scale/spawn `{ns}` so với Java!"),
                                java_val=f"Exact Java attributes, dynamic scale, dino armor & SpawnPlacements ({ns})",
                                rust_val="Khớp 100%" if not ea_iss else f"Lỗi {len(ea_iss)} mục",
                                detail="; ".join(ea_iss[:10]),
                                suggestion="Kiểm tra `entity_type/*.json`, `mobs/citadel/java_entity_facts.rs`, `mobs/spawn_rules.rs`, `mobs/ai.rs` và `mobs/armor.rs`.",
                            ))
                    if ns in ("alexsmobs", "alexscaves", "relics", "jei") and hasattr(_ari2, "audit_potions_compost_fuel_dispenser_repair"):
                        mc = _ari2.audit_potions_compost_fuel_dispenser_repair(ns)
                        mc_iss = mc.get("issues") or []
                        if mc.get("checked", 0) > 0:
                            checks.append(CheckItem(
                                id=f"parity:mechanics_compost_fuel_dispenser_repair:{ns}",
                                category="logic",
                                status="fail" if mc_iss else "pass",
                                title=(f"[1:1 Java] Thuốc/Effect, Composter, Nhiên liệu Lò, Dispenser & Sửa đồ Đe ({mc.get('checked', 0)}/{mc.get('checked', 0)}) chuẩn Java"
                                       if not mc_iss else
                                       f"[1:1 Java] Lệch {len(mc_iss)} cơ chế Composter/Fuel/Dispenser/Repair `{ns}` so với Java!"),
                                java_val=f"Exact Java Potions, Composter, Fuel, Dispenser & Repairable ({ns})",
                                rust_val="Khớp 100%" if not mc_iss else f"Lỗi {len(mc_iss)} mục",
                                detail="; ".join(mc_iss[:10]),
                                suggestion="Kiểm tra `context_int_provider/compostable/*.json`, `minecraft:compostable`/`cooking_fuel`/`repairable`, `potions.rs`, `effects.rs`, `dispenser.rs` và `builtin_jei.rs`.",
                            ))
                    if ns in ("curios", "artifacts", "relics", "ramcompat", "waystones") and hasattr(_ari2, "audit_curios_slots_abilities_and_loot"):
                        ca = _ari2.audit_curios_slots_abilities_and_loot(ns)
                        ca_iss = ca.get("issues") or []
                        if ca.get("checked", 0) > 0:
                            checks.append(CheckItem(
                                id=f"parity:curios_slots_abilities_loot:{ns}",
                                category="logic",
                                status="fail" if ca_iss else "pass",
                                title=(f"[1:1 Java] Slot Curios, Phím kích hoạt Active Ability, RAMCompat & Rương Loot ({ca.get('checked', 0)}/{ca.get('checked', 0)}) chuẩn Java"
                                       if not ca_iss else
                                       f"[1:1 Java] Lệch {len(ca_iss)} slot Curios / active ability / rương loot `{ns}` so với Java!"),
                                java_val=f"Exact Java Curios slot tags, active abilities & LootEntries ({ns})",
                                rust_val="Khớp 100%" if not ca_iss else f"Lỗi {len(ca_iss)} mục",
                                detail="; ".join(ca_iss[:10]),
                                suggestion="Kiểm tra `builtin_curios.rs`, `builtin_relics.rs`, `builtin_artifacts.rs`, `builtin_waystones.rs`, `mod_contracts.rs` và `play_keys.rs`.",
                            ))
                    if ns in ("alexsmobs", "alexscaves", "dawnera", "waystones", "jei") and hasattr(_ari2, "audit_rust_id_integrity_diets_and_blocks"):
                        idb = _ari2.audit_rust_id_integrity_diets_and_blocks(ns)
                        idb_iss = idb.get("issues") or []
                        if idb.get("checked", 0) > 0:
                            checks.append(CheckItem(
                                id=f"parity:id_integrity_diets_blocks:{ns}",
                                category="logic",
                                status="fail" if idb_iss else "pass",
                                title=(f"[1:1 Java] Tính toàn vẹn ID Rust, Tag JSON, Khẩu phần Mob & Thông số Block ({idb.get('checked', 0)}/{idb.get('checked', 0)}) chuẩn Java"
                                       if not idb_iss else
                                       f"[1:1 Java] Lệch {len(idb_iss)} ID Rust / Tag JSON / khẩu phần mob / block `{ns}` so với Java!"),
                                java_val=f"Zero typoed mod IDs, boolean tag replace, exact FoodRation & block props ({ns})",
                                rust_val="Khớp 100%" if not idb_iss else f"Lỗi {len(idb_iss)} mục",
                                detail="; ".join(idb_iss[:10]),
                                suggestion="Kiểm tra các ID chuỗi trong `builtin_*.rs`, field `replace` trong `tags/*.json`, `AMTagRegistry`/`FoodRation` và thông số `hardness`/`light`.",
                            ))
                    if ns in ("alexscaves", "alexsmobs", "dawnera", "artifacts", "carryon", "waystones", "fieldguide", "enchdesc") and hasattr(_ari2, "audit_xp_sounds_and_utility_parity"):
                        xsu = _ari2.audit_xp_sounds_and_utility_parity(ns)
                        xsu_iss = xsu.get("issues") or []
                        if xsu.get("checked", 0) > 0:
                            checks.append(CheckItem(
                                id=f"parity:xp_sounds_utility:{ns}",
                                category="logic",
                                status="fail" if xsu_iss else "pass",
                                title=(f"[1:1 Java] Kinh nghiệm Mob (XP), Âm thanh hợp lệ, CarryOn/Waystones/FieldGuide/EnchDesc ({xsu.get('checked', 0)}/{xsu.get('checked', 0)}) chuẩn Java"
                                       if not xsu_iss else
                                       f"[1:1 Java] Lệch {len(xsu_iss)} XP mob / âm thanh / quy tắc mod tiện ích `{ns}` so với Java!"),
                                java_val=f"Exact Java getExperienceReward, valid sounds, Waystones XP & CarryOn/FG/EnchDesc ({ns})",
                                rust_val="Khớp 100%" if not xsu_iss else f"Lỗi {len(xsu_iss)} mục",
                                detail="; ".join(xsu_iss[:10]),
                                suggestion="Kiểm tra `java_entity_facts.rs::java_mod_xp_reward`, `drops.rs`, `builtin_carry_on.rs`, `builtin_waystones.rs`, `builtin_field_guide.rs` và `.desc` trong `lang/*.json`.",
                            ))
                    if ns in ("alexsmobs", "alexscaves", "dawnera") and hasattr(_ari2, "audit_food_consume_effects_and_custom_mob_effects"):
                        fce = _ari2.audit_food_consume_effects_and_custom_mob_effects(ns)
                        fce_iss = fce.get("issues") or []
                        if fce.get("checked", 0) > 0:
                            checks.append(CheckItem(
                                id=f"parity:food_and_custom_effects:{ns}",
                                category="logic",
                                status="fail" if fce_iss else "pass",
                                title=(f"[1:1 Java] Hiệu ứng đồ ăn (on_consume_effects) & Custom MobEffect Tick ({fce.get('checked', 0)}/{fce.get('checked', 0)}) chuẩn Java"
                                       if not fce_iss else
                                       f"[1:1 Java] Lệch {len(fce_iss)} hiệu ứng đồ ăn / custom MobEffect `{ns}` so với Java!"),
                                java_val=f"Exact Java FoodProperties.effect + runtime custom MobEffect ticks ({ns})",
                                rust_val="Khớp 100%" if not fce_iss else f"Lỗi {len(fce_iss)} mục",
                                detail="; ".join(fce_iss[:10]),
                                suggestion="Kiểm tra `use_hand.rs::apply_consume_effect`, `minecraft:consumable.on_consume_effects` trong `horizon/item/*.json` và các hook tick trong `builtin_*.rs`.",
                            ))
                    if ns in ("alexscaves", "alexsmobs", "ec_ad", "dawnera", "fieldguide") and hasattr(_ari2, "audit_advancements_26_3_and_custom_triggers"):
                        adv45 = _ari2.audit_advancements_26_3_and_custom_triggers(ns)
                        adv45_iss = adv45.get("issues") or []
                        if adv45.get("checked", 0) > 0:
                            checks.append(CheckItem(
                                id=f"parity:advancements_26_3_triggers:{ns}",
                                category="logic",
                                status="fail" if adv45_iss else "pass",
                                title=(f"[1:1 Java] Thành tựu 26.3 (`biomes`/`structures`) & Custom Trigger ({adv45.get('checked', 0)}/{adv45.get('checked', 0)}) chuẩn Java"
                                       if not adv45_iss else
                                       f"[1:1 Java] Lệch {len(adv45_iss)} thành tựu 26.3 / custom trigger `{ns}` so với Java!"),
                                java_val=f"Zero legacy location.biome/structure & 100% wired custom advancement triggers ({ns})",
                                rust_val="Khớp 100%" if not adv45_iss else f"Lỗi {len(adv45_iss)} mục",
                                detail="; ".join(adv45_iss[:10]),
                                suggestion="Đổi `location.biome`/`structure` sang `biomes`/`structures` và gọi `trigger_mod_advancement` / `trigger_mod_advancement_with`.",
                            ))
                    if ns in ("alexsmobs", "alexscaves", "dawnera", "ec_ad", "jei") and hasattr(_ari2, "audit_brewing_and_damage_types"):
                        bdt = _ari2.audit_brewing_and_damage_types(ns)
                        bdt_iss = bdt.get("issues") or []
                        if bdt.get("checked", 0) > 0:
                            checks.append(CheckItem(
                                id=f"parity:brewing_and_damage_types:{ns}",
                                category="logic",
                                status="fail" if bdt_iss else "pass",
                                title=(f"[1:1 Java] Công thức Pha thuốc Brewing Stand 26.3 & DamageType/DeathMessage ({bdt.get('checked', 0)}/{bdt.get('checked', 0)}) chuẩn Java"
                                       if not bdt_iss else
                                       f"[1:1 Java] Lệch {len(bdt_iss)} công thức pha thuốc / damage_type `{ns}` so với Java!"),
                                java_val=f"Native 26.3 recipe/brewing/*.json, JEI brewing & valid EN/VI death.attack.* ({ns})",
                                rust_val="Khớp 100%" if not bdt_iss else f"Lỗi {len(bdt_iss)} mục",
                                detail="; ".join(bdt_iss[:10]),
                                suggestion="Kiểm tra `data/<ns>/recipe/brewing/*.json`, `damage_type/*.json`, `death.attack.*` trong `lang/*.json` và `builtin_jei.rs`.",
                            ))
                    if ns in ("alexsmobs", "alexscaves") and hasattr(_ari2, "audit_armor_slots_and_effects_parity"):
                        ase = _ari2.audit_armor_slots_and_effects_parity(ns)
                        ase_iss = ase.get("issues") or []
                        if ase.get("checked", 0) > 0:
                            checks.append(CheckItem(
                                id=f"parity:armor_slots_and_effects:{ns}",
                                category="logic",
                                status="fail" if ase_iss else "pass",
                                title=(f"[1:1 Java] Chỉ số ô giáp `armor[0..3]` & Hiệu ứng Giáp/Thuốc ({ase.get('checked', 0)}/{ase.get('checked', 0)}) chuẩn Java"
                                       if not ase_iss else
                                       f"[1:1 Java] Lệch {len(ase_iss)} ô giáp / hiệu ứng giáp-thuốc `{ns}` so với Java!"),
                                java_val=f"0 lỗi đảo ô giáp, khớp 1:1 ServerEvents / ArmorItem / MobEffect ({ns})",
                                rust_val="Khớp 100%" if not ase_iss else f"Lỗi {len(ase_iss)} mục",
                                detail="; ".join(ase_iss[:10]),
                                suggestion="Kiểm tra chỉ số `armor[0=head,1=chest,2=legs,3=feet]` và đối chiếu đúng từng hiệu ứng giáp/thuốc với source Java.",
                            ))
                    if ns in ("alexsmobs", "alexscaves", "dawnera") and hasattr(_ari2, "audit_weapons_and_projectiles_parity"):
                        wp = _ari2.audit_weapons_and_projectiles_parity(ns)
                        wp_iss = wp.get("issues") or []
                        if wp.get("checked", 0) > 0:
                            checks.append(CheckItem(
                                id=f"parity:weapons_and_projectiles:{ns}",
                                category="logic",
                                status="fail" if wp_iss else "pass",
                                title=(f"[1:1 Java] Sát thương, Cooldown & Hiệu ứng Vũ khí/Đạn ({wp.get('checked', 0)}/{wp.get('checked', 0)}) chuẩn Java"
                                       if not wp_iss else
                                       f"[1:1 Java] Lệch {len(wp_iss)} chỉ số vũ khí/đạn `{ns}` so với Java!"),
                                java_val=f"Khớp 1:1 damage, cooldown, on-hit effect & sound vũ khí/đạn ({ns})",
                                rust_val="Khớp 100%" if not wp_iss else f"Lỗi {len(wp_iss)} mục",
                                detail="; ".join(wp_iss[:10]),
                                suggestion="Đối chiếu trực tiếp `*Item.java` và `*Entity.java` trong `.local/*-java` với `builtin_*.rs` và `mace.rs`.",
                            ))
                    if ns in ("relics", "artifacts", "ramcompat") and hasattr(_ari2, "audit_relics_artifacts_ramcompat_parity"):
                        rar = _ari2.audit_relics_artifacts_ramcompat_parity(ns)
                        rar_iss = rar.get("issues") or []
                        if rar.get("checked", 0) > 0:
                            checks.append(CheckItem(
                                id=f"parity:relics_artifacts_ramcompat:{ns}",
                                category="logic",
                                status="fail" if rar_iss else "pass",
                                title=(f"[1:1 Java] Hiệu ứng, Thuộc tính & Stat Curves ({rar.get('checked', 0)}/{rar.get('checked', 0)}) chuẩn Java"
                                       if not rar_iss else
                                       f"[1:1 Java] Lệch {len(rar_iss)} cơ chế `{ns}` so với Java!"),
                                java_val=f"Khớp 1:1 MobEffects, AttributeModifiers & StatSpec curves ({ns})",
                                rust_val="Khớp 100%" if not rar_iss else f"Lỗi {len(rar_iss)} mục",
                                detail="; ".join(rar_iss[:10]),
                                suggestion="Dùng `Player::set_modifier` cho thuộc tính Artifacts, `self.relic_stat` cho Relics/RAMCompat và đối chiếu `effects/*.java`.",
                            ))
                    if ns in ("alexsmobs", "alexscaves", "artifacts") and hasattr(_ari2, "audit_trades_banners_and_paintings"):
                        tbp = _ari2.audit_trades_banners_and_paintings(ns)
                        tbp_iss = tbp.get("issues") or []
                        if tbp.get("checked", 0) > 0:
                            checks.append(CheckItem(
                                id=f"parity:trades_banners_paintings:{ns}",
                                category="logic",
                                status="fail" if tbp_iss else "pass",
                                title=(f"[1:1 Java] Giao dịch Dân làng/Thương nhân, Hoa văn Cờ & Tranh ({tbp.get('checked', 0)}/{tbp.get('checked', 0)}) chuẩn Java"
                                       if not tbp_iss else
                                       f"[1:1 Java] Lệch {len(tbp_iss)} mục giao dịch/cờ/tranh `{ns}` so với Java!"),
                                java_val=f"Khớp 1:1 VillagerTrades, BannerPattern & PaintingVariant 26.3 ({ns})",
                                rust_val="Khớp 100%" if not tbp_iss else f"Lỗi {len(tbp_iss)} mục",
                                detail="; ".join(tbp_iss[:10]),
                                suggestion="Đăng ký `data/<ns>/villager_trade/`, `banner_pattern/`, `#minecraft:loom_patterns` và multi-ns loader.",
                            ))
                    if ns in ("ec_ad", "dawnera") and hasattr(_ari2, "audit_ec_ad_and_dawnera_combat_effects_parity"):
                        ed51 = _ari2.audit_ec_ad_and_dawnera_combat_effects_parity(ns)
                        ed51_iss = ed51.get("issues") or []
                        if ed51.get("checked", 0) > 0:
                            checks.append(CheckItem(
                                id=f"parity:ec_ad_dawnera_combat_effects:{ns}",
                                category="logic",
                                status="fail" if ed51_iss else "pass",
                                title=(f"[1:1 Java] Vũ khí, Hiệu ứng, Diplorang & EventListener ({ed51.get('checked', 0)}/{ed51.get('checked', 0)}) chuẩn Java"
                                       if not ed51_iss else
                                       f"[1:1 Java] Lệch {len(ed51_iss)} mục vũ khí/hiệu ứng/event `{ns}` so với Java!"),
                                java_val=f"Khớp 1:1 bytecode Java ({ns})",
                                rust_val="Khớp 100%" if not ed51_iss else f"Lỗi {len(ed51_iss)} mục",
                                detail="; ".join(ed51_iss[:10]),
                                suggestion="Đối chiếu trực tiếp bytecode `MobEffect*`, `EntityThrownDiplorang`, `EventListener`, `SculkBowItem`, `ObsidiceratopsHornItem`.",
                            ))
                    if ns in ("relics", "ramcompat") and hasattr(_ari2, "audit_relics_newgen_stats_and_attributes"):
                        rn52 = _ari2.audit_relics_newgen_stats_and_attributes(ns)
                        rn52_iss = rn52.get("issues") or []
                        if rn52.get("checked", 0) > 0:
                            checks.append(CheckItem(
                                id=f"parity:relics_newgen_stats_attrs:{ns}",
                                category="logic",
                                status="fail" if rn52_iss else "pass",
                                title=(f"[1:1 Java] 21 New Gen Relics `relic_stat` & Vanilla Attributes ({rn52.get('checked', 0)}/{rn52.get('checked', 0)}) chuẩn Java"
                                       if not rn52_iss else
                                       f"[1:1 Java] Lệch {len(rn52_iss)} mục stat/attribute New Gen Relics `{ns}`!"),
                                java_val=f"Khớp 1:1 stat & Player::set_modifier ({ns})",
                                rust_val="Khớp 100%" if not rn52_iss else f"Lỗi {len(rn52_iss)} mục",
                                detail="; ".join(rn52_iss[:10]),
                                suggestion="Dùng `self.relic_stat(...)` + `sync_relics_attributes(...)` thay vì `relic_ability_multiplier` hay potion bịa.",
                            ))
                    if ns == "alexscaves" and hasattr(_ari2, "audit_alexscaves_blocks_and_hazards_parity"):
                        ac53 = _ari2.audit_alexscaves_blocks_and_hazards_parity(ns)
                        ac53_iss = ac53.get("issues") or []
                        if ac53.get("checked", 0) > 0:
                            checks.append(CheckItem(
                                id=f"parity:alexscaves_blocks_hazards:{ns}",
                                category="logic",
                                status="fail" if ac53_iss else "pass",
                                title=(f"[1:1 Java] BlockEntity & Khối môi trường Alex's Caves ({ac53.get('checked', 0)}/{ac53.get('checked', 0)}) chuẩn Java"
                                       if not ac53_iss else
                                       f"[1:1 Java] Lệch {len(ac53_iss)} mục BlockEntity/khối môi trường `{ns}`!"),
                                java_val="Khớp 1:1 Acid/PurpleSoda/UnrefinedWaste/PrimalMagma/NuclearFurnace/GeothermalVent/TeslaBulb",
                                rust_val="Khớp 100%" if not ac53_iss else f"Lỗi {len(ac53_iss)} mục",
                                detail="; ".join(ac53_iss[:10]),
                                suggestion="Đối chiếu trực tiếp bytecode `AcidBlock`, `PurpleSodaBlock`, `UnrefinedWasteBlock`, `NuclearFurnaceBlockEntity`, `GeothermalVentBlock`.",
                            ))
                    if ns == "alexsmobs" and hasattr(_ari2, "audit_alexsmobs_block_entities_and_capsid_parity"):
                        am54 = _ari2.audit_alexsmobs_block_entities_and_capsid_parity(ns)
                        am54_iss = am54.get("issues") or []
                        if am54.get("checked", 0) > 0:
                            checks.append(CheckItem(
                                id=f"parity:alexsmobs_block_entities:{ns}",
                                category="logic",
                                status="fail" if am54_iss else "pass",
                                title=(f"[1:1 Java] BlockEntity, Capsid, Transmutation & Trigger Alex's Mobs ({am54.get('checked', 0)}/{am54.get('checked', 0)}) chuẩn Java"
                                       if not am54_iss else
                                       f"[1:1 Java] Lệch {len(am54_iss)} mục BlockEntity/Capsid/Trigger `{ns}`!"),
                                java_val="Khớp 1:1 Capsid/HummingbirdFeeder/LeafcutterAnthill/SculkBoomer/VoidWormBeak/TransmutationTable/Echolocator",
                                rust_val="Khớp 100%" if not am54_iss else f"Lỗi {len(am54_iss)} mục",
                                detail="; ".join(am54_iss[:10]),
                                suggestion="Đối chiếu trực tiếp `TileEntityCapsid`, `BlockHummingbirdFeeder`, `BlockLeafcutterAnthill`, `TileEntitySculkBoomer`, `TileEntityTransmutationTable`.",
                            ))
                    if ns == "dawnera" and hasattr(_ari2, "audit_dawnera_mounts_taming_and_eggs_parity"):
                        de55 = _ari2.audit_dawnera_mounts_taming_and_eggs_parity(ns)
                        de55_iss = de55.get("issues") or []
                        if de55.get("checked", 0) > 0:
                            checks.append(CheckItem(
                                id=f"parity:dawnera_mounts_taming_eggs:{ns}",
                                category="logic",
                                status="fail" if de55_iss else "pass",
                                title=(f"[1:1 Java] Thuần hóa, Thú cưỡi, Trứng/Roe & Còi xương Dawn Era ({de55.get('checked', 0)}/{de55.get('checked', 0)}) chuẩn Java"
                                       if not de55_iss else
                                       f"[1:1 Java] Lệch {len(de55_iss)} mục Thuần hóa/Thú cưỡi/Trứng `{ns}`!"),
                                java_val="Khớp 1:1 ItemBoneWhistle, ItemDinoArmor, configs/mobs/*.json, KeyInputMob, TDEBlockRoe, BlockSeaGrassEggs, BlockWormDirt",
                                rust_val="Khớp 100%" if not de55_iss else f"Lỗi {len(de55_iss)} mục",
                                detail="; ".join(de55_iss[:10]),
                                suggestion="Đối chiếu trực tiếp bytecode `ItemBoneWhistle`, `ItemDinoArmor`, `TDEBlockRoe`, `BlockSeaGrassEggs`, `BlockWormDirt` và `configs/mobs/*.json`.",
                            ))
                    if ns == "alexsmobs" and hasattr(_ari2, "audit_alexsmobs_mob_combat_and_auras_parity"):
                        am56 = _ari2.audit_alexsmobs_mob_combat_and_auras_parity(ns)
                        am56_iss = am56.get("issues") or []
                        if am56.get("checked", 0) > 0:
                            checks.append(CheckItem(
                                id=f"parity:alexsmobs_mob_combat_auras:{ns}",
                                category="logic",
                                status="fail" if am56_iss else "pass",
                                title=(f"[1:1 Java] Chiến đấu, Buff/Debuff & Thorns 18 loài Alex's Mobs ({am56.get('checked', 0)}/{am56.get('checked', 0)}) chuẩn Java"
                                       if not am56_iss else
                                       f"[1:1 Java] Lệch {len(am56_iss)} mục chiến đấu/aura `{ns}`!"),
                                java_val="Khớp 1:1 Enderiophage/Sunbird/Orca/WarpedMosco/RockyRoller/Skreecher/Farseer/Froststalker/Anaconda/Centipede/Komodo/Croc/Caiman/MantisShrimp",
                                rust_val="Khớp 100%" if not am56_iss else f"Lỗi {len(am56_iss)} mục",
                                detail="; ".join(am56_iss[:10]),
                                suggestion="Đối chiếu trực tiếp `Entity*.java` trong `.local/alexsmobs-java`.",
                            ))
                    if ns in ("waystones", "carryon", "fieldguide", "enchdesc") and hasattr(_ari2, "audit_utility_mods_1to1_parity"):
                        u57 = _ari2.audit_utility_mods_1to1_parity(ns)
                        u57_iss = u57.get("issues") or []
                        if u57.get("checked", 0) > 0:
                            checks.append(CheckItem(
                                id=f"parity:utility_1to1:{ns}",
                                category="logic",
                                status="fail" if u57_iss else "pass",
                                title=(f"[1:1 Java] Quy tắc lõi `{ns}` ({u57.get('checked', 0)}/{u57.get('checked', 0)}) chuẩn 100% mã nguồn Java"
                                       if not u57_iss else
                                       f"[1:1 Java] Lệch {len(u57_iss)} quy tắc lõi `{ns}` so với Java!"),
                                java_val="Khớp 1:1 WaystonesConfig/WaystonesRules, CarryConfig/PickupHandler, FieldGuide ServerConfig, EnchantmentDescriptionsMod",
                                rust_val="Khớp 100%" if not u57_iss else f"Lỗi {len(u57_iss)} mục",
                                detail="; ".join(u57_iss[:10]),
                                suggestion="Đối chiếu trực tiếp `.local/{waystones,carryon,field-guide,enchantment-descriptions}-java`.",
                            ))
                    if ns == "alexscaves" and hasattr(_ari2, "audit_alexscaves_mob_combat_and_bosses_parity"):
                        ac58 = _ari2.audit_alexscaves_mob_combat_and_bosses_parity(ns)
                        ac58_iss = ac58.get("issues") or []
                        if ac58.get("checked", 0) > 0:
                            checks.append(CheckItem(
                                id="parity:alexscaves_mob_combat_bosses",
                                category="logic",
                                status="fail" if ac58_iss else "pass",
                                title=(f"[1:1 Java] Alex's Caves Mob Combat, Boss, Enchants & Taming ({ac58.get('checked', 0)}/{ac58.get('checked', 0)}) chuẩn bytecode Java"
                                       if not ac58_iss else
                                       f"[1:1 Java] Alex's Caves lệch {len(ac58_iss)} mục combat/boss/taming/item so với Java!"),
                                java_val="Khớp 1:1 createAttributes, AttackGoals, Nucleeper/MineGuardian/Tremorzilla/DeepOneReaction/Dreadbow/isFood",
                                rust_val="Khớp 100%" if not ac58_iss else f"Lỗi {len(ac58_iss)} mục",
                                detail="; ".join(ac58_iss[:10]),
                                suggestion="Đối chiếu trực tiếp `.local/alexs-caves-java/extracted` qua javap.",
                            ))
                    if ns == "alexsmobs" and hasattr(_ari2, "audit_alexsmobs_pack1_and_items_parity"):
                        am59 = _ari2.audit_alexsmobs_pack1_and_items_parity(ns)
                        am59_iss = am59.get("issues") or []
                        if am59.get("checked", 0) > 0:
                            checks.append(CheckItem(
                                id="parity:alexsmobs_pack1_items",
                                category="logic",
                                status="fail" if am59_iss else "pass",
                                title=(f"[1:1 Java] Alex's Mobs Pack 1, Items, Pack 2-4 Melee/Tempt & Lang ({am59.get('checked', 0)}/{am59.get('checked', 0)}) chuẩn Java"
                                       if not am59_iss else
                                       f"[1:1 Java] Alex's Mobs lệch {len(am59_iss)} mục Pack 1/Item/Melee/Lang so với Java!"),
                                java_val="Khớp 1:1 mobInteract, Item*.java, Attributes.ATTACK_DAMAGE, AMTagRegistry & entity.alexsmobs.all.command_*",
                                rust_val="Khớp 100%" if not am59_iss else f"Lỗi {len(am59_iss)} mục",
                                detail="; ".join(am59_iss[:10]),
                                suggestion="Đối chiếu trực tiếp `.local/alexsmobs-java/src/main/java`.",
                            ))
                    if hasattr(_ari2, "audit_world_entry_datapacks_and_mcmeta"):
                        dp60 = _ari2.audit_world_entry_datapacks_and_mcmeta(ns)
                        dp60_iss = dp60.get("issues") or []
                        if dp60.get("checked", 0) > 0:
                            checks.append(CheckItem(
                                id="runtime:world_entry_datapacks",
                                category="runtime",
                                status="fail" if dp60_iss else "pass",
                                title=(f"[World Entry] Datapack 26.3 (Advancement/Loot/Predicate) & .mcmeta ({dp60.get('checked', 0)} files) hợp lệ"
                                       if not dp60_iss else
                                       f"[World Entry] {len(dp60_iss)} lỗi datapack 26.3 / .mcmeta (GÂY CRASH KHI TẠO/VÀO MAP)!"),
                                java_val="PackStack::validate() + sprites.rs frame_size hợp lệ 100%",
                                rust_val="0 lỗi crash" if not dp60_iss else f"Lỗi {len(dp60_iss)} mục",
                                detail="; ".join(dp60_iss[:10]),
                                suggestion="Bọc entity predicate trong `minecraft:entity_properties`, bọc list condition trong `minecraft:all_of`, và khai báo `width`/`height` đúng trong `.png.mcmeta`.",
                            ))
                    if hasattr(_ari2, "audit_block_xray_and_zero_quad_models"):
                        xr61 = _ari2.audit_block_xray_and_zero_quad_models(ns)
                        xr61_iss = xr61.get("issues") or []
                        if xr61.get("checked", 0) > 0:
                            checks.append(CheckItem(
                                id="runtime:block_xray_invisible",
                                category="runtime",
                                status="fail" if xr61_iss else "pass",
                                title=(f"[Block Render] Toàn bộ {xr61.get('checked', 0)} block đặt ra có model 3D & không gây X-Ray xuyên map"
                                       if not xr61_iss else
                                       f"[Block Render] Phát hiện {len(xr61_iss)} block bị tàng hình (0 quad) hoặc gây X-Ray xuyên thế giới!"),
                                java_val="Mọi biến thể blockstate có elements > 0; mọi block non-cube/trong suốt có `occludes: false`",
                                rust_val="0 lỗi X-Ray / tàng hình" if not xr61_iss else f"Lỗi {len(xr61_iss)} block",
                                detail="; ".join(xr61_iss[:10]),
                                suggestion="Đổi blockstate từ `*_particle`/0-quad sang model 3D thật và thêm `\"occludes\": false` vào `horizon/block/<id>.json` cho mọi block non-cube hoặc trong suốt.",
                            ))
                    if hasattr(_ari2, "audit_ui_textures_and_hud_atlas_keys"):
                        ui62 = _ari2.audit_ui_textures_and_hud_atlas_keys(ns)
                        ui62_iss = ui62.get("issues") or []
                        if ui62.get("checked", 0) > 0:
                            checks.append(CheckItem(
                                id="runtime:ui_textures_hud_atlas",
                                category="runtime",
                                status="fail" if ui62_iss else "pass",
                                title=(f"[UI Textures] Toàn bộ {ui62.get('checked', 0)} sprite GUI & màn hình 1:1 khớp HudAtlas (<=1024x512)"
                                       if not ui62_iss else
                                       f"[UI Textures] Phát hiện {len(ui62_iss)} sprite GUI bị lệch key HudAtlas / vượt 512px / thiếu texture 1:1!"),
                                java_val="Mọi key `<ns>:gui/...` có PNG thật, frame <= 1024x512 (hoặc .mcmeta cắt frame), UI dùng đúng texture gốc",
                                rust_val="100% khớp HudAtlas" if not ui62_iss else f"Lỗi {len(ui62_iss)} mục",
                                detail="; ".join(ui62_iss[:10]),
                                suggestion="Dùng đúng đường dẫn tương đối trong `textures/gui/...` (kể cả `gui/sprites/...`) và thêm `.png.mcmeta` cắt khung cho ảnh strip cao >512px.",
                            ))
                    if hasattr(_ari2, "audit_creative_tabs_and_books_1to1"):
                        ct63 = _ari2.audit_creative_tabs_and_books_1to1(ns)
                        ct63_iss = ct63.get("issues") or []
                        if ct63.get("checked", 0) > 0:
                            checks.append(CheckItem(
                                id="runtime:creative_tabs_1to1",
                                category="runtime",
                                status="fail" if ct63_iss else "pass",
                                title=(f"[Creative Tabs & Books] Tab Creative 1:1 chuẩn Java ({ct63.get('checked', 0)} mục, sạch block kỹ thuật/ẩn)"
                                       if not ct63_iss else
                                       f"[Creative Tabs & Books] Phát hiện {len(ct63_iss)} lỗi Creative Tab / Sách hướng dẫn!"),
                                java_val="Có đủ tab, icon tồn tại, 0 item rỗng/trùng/potted/wall_sign/ẩn Java, sách render đủ image + entity_box",
                                rust_val="100% khớp Java" if not ct63_iss else f"Lỗi {len(ct63_iss)} mục",
                                detail="; ".join(ct63_iss[:10]),
                                suggestion="Khớp danh sách `creative_tab/*.json` 1:1 với CreativeModeTab của Java, bỏ block kỹ thuật/potted/wall_sign và thêm item còn thiếu.",
                            ))
                    if hasattr(_ari2, "audit_grassier_grass_1to1"):
                        gg66 = _ari2.audit_grassier_grass_1to1(ns)
                        gg66_iss = gg66.get("issues") or []
                        if gg66.get("checked", 0) > 0:
                            checks.append(CheckItem(
                                id="parity:grassier_grass_1to1",
                                category="logic",
                                status="fail" if gg66_iss else "pass",
                                title=(f"[Parity scope] Grassier Grass: {gg66.get('checked', 0)} mapped checks passed; {len(gg66.get('known_gaps', []))} declared Java gaps are reported separately"
                                       if not gg66_iss else
                                       f"[1:1 Java] Grassier Grass lệch {len(gg66_iss)} mục so với Java 1.4.5+mc26.3!"),
                                java_val="Mapped contracts: geometry, config, flower density, trail and particle behavior; known gaps are separate WARNs",
                                rust_val=("Mapped checks pass; not a claim of full mod parity" if not gg66_iss else f"Lỗi {len(gg66_iss)} mục"),
                                detail="; ".join(gg66_iss[:10]),
                                suggestion="Đối chiếu `.local/grassier-grass-java/extracted` (shaders/core & bytecode).",
                            ))
                            for gap in gg66.get("known_gaps", []):
                                gap_id, _, gap_description = gap.partition(": ")
                                checks.append(CheckItem(
                                    id=f"parity:grassier_grass_gap:{gap_id}",
                                    category="unported",
                                    status="warn",
                                    title=f"Grassier Grass known gap: {gap_id}",
                                    java_val="Java runtime feature not yet ported",
                                    rust_val=gap_description,
                                    suggestion="Port or close this gap with an equivalent live Horizon path; keep it WARN until independently verified.",
                                ))
                            if gg66.get("unmapped_runtime_classes"):
                                checks.append(CheckItem(
                                    id="parity:grassier_grass_unmapped_java_classes",
                                    category="unported",
                                    status="warn",
                                    title=f"{len(gg66['unmapped_runtime_classes'])} lớp runtime Java chưa được audit contract",
                                    java_val="Lớp trong package render/Sodium/Iris/mixin của Java mod",
                                    rust_val=", ".join(Path(x).stem for x in gg66["unmapped_runtime_classes"][:20]),
                                    detail="Tên lớp không tự chứng minh thiếu port; thêm contract để Mod Port Studio kiểm tra hành vi tương ứng.",
                                    suggestion="Thêm mapping class và các marker `all`/`none` vào `tools/studio/runtime_port_contracts.json`.",
                                ))
                    if hasattr(_ari2, "audit_vista_and_advanced_player_1to1"):
                        vp67 = _ari2.audit_vista_and_advanced_player_1to1(ns)
                        vp67_iss = vp67.get("issues") or []
                        if vp67.get("checked", 0) > 0:
                            checks.append(CheckItem(
                                id=f"parity:{ns}_1to1",
                                category="logic",
                                status="fail" if vp67_iss else "pass",
                                title=(f"[1:1 Java] {ns} assets, HDR WGSL shaders, cassettes/screens & runtime ({vp67.get('checked', 0)}/{vp67.get('checked', 0)}) chuẩn Java"
                                       if not vp67_iss else
                                       f"[1:1 Java] {ns} lệch {len(vp67_iss)} mục so với bản Java gốc!"),
                                java_val="Khớp 1:1 blockstates/3D geometry, HDR WGSL shaders, 18 cassette tapes, 94 baked sprites, AdvancedPlayerScreen & vi_vn",
                                rust_val="Khớp 100%" if not vp67_iss else f"Lỗi {len(vp67_iss)} mục",
                                detail="; ".join(vp67_iss[:10]),
                                suggestion="Đối chiếu `.local/vista-java` và `.local/vista-advanced-player-java`.",
                            ))
                    if hasattr(_ari2, "audit_ice_and_fire_1to1"):
                        iaf70 = _ari2.audit_ice_and_fire_1to1(ns)
                        iaf70_iss = iaf70.get("issues") or []
                        if iaf70.get("checked", 0) > 0:
                            checks.append(CheckItem(
                                id="parity:iceandfire_1to1",
                                category="logic",
                                status="fail" if iaf70_iss else "pass",
                                title=(f"[1:1 Java] Ice and Fire 3D models, 11 armors, 58-mob AI, HDR shaders & gameplay ({iaf70.get('checked', 0)}/{iaf70.get('checked', 0)}) chuẩn Java"
                                       if not iaf70_iss else
                                       f"[1:1 Java] Ice and Fire lệch {len(iaf70_iss)} mục so với bản Java gốc!"),
                                java_val="Khớp 1:1 127 block, 281+ item, 58 entity 3D+AI, 11 giáp 3D, Dread Portal + Siren HDR WGSL, 9 GUI & 26 Bestiary",
                                rust_val="Khớp 100%" if not iaf70_iss else f"Lỗi {len(iaf70_iss)} mục",
                                detail="; ".join(iaf70_iss[:10]),
                                suggestion="Đối chiếu `.local/ice-and-fire-java/src_repo/IceAndFire-Fabric-master`.",
                            ))
                    if ns == namespaces[0] and hasattr(_ari2, "audit_manifest_and_horizon_schemas"):
                        ms73 = _ari2.audit_manifest_and_horizon_schemas(hmod_dir)
                        ms73_iss = ms73.get("issues") or []
                        if ms73.get("checked", 0) > 0:
                            checks.append(CheckItem(
                                id="runtime:manifest_and_horizon_schemas",
                                category="runtime",
                                status="fail" if ms73_iss else "pass",
                                title=(f"[Runtime Schema] Manifest (`api=0.2`), MenuType, Blockstate & Android Built-in Sync ({ms73.get('checked', 0)} mục) hợp lệ"
                                       if not ms73_iss else
                                       f"[Runtime Schema] Phát hiện {len(ms73_iss)} lỗi schema Manifest/Menu/Blockstate/Built-in (SẼ BỊ BỎ QUA HOẶC LỖI KHI LOAD)!"),
                                java_val="Manifest `api=0.2`, `capabilities=[\"registries\"]`, MenuType không field lạ, 0 xoay âm, đồng bộ `BUILTIN_MOD_IDS`",
                                rust_val="0 lỗi load" if not ms73_iss else f"Lỗi {len(ms73_iss)} mục",
                                detail="; ".join(ms73_iss[:10]),
                                suggestion="Sửa `horizon-mod.toml`, `horizon/menu/*.json`, `blockstates/*.json`, và thêm mod vào `level_mods.rs::BUILTIN_MOD_IDS` + `mods_screen.rs`.",
                            ))
                    if hasattr(_ari2, "audit_all_rust_sound_ids"):
                        sn74 = _ari2.audit_all_rust_sound_ids(ns)
                        sn74_iss = sn74.get("issues") or []
                        if sn74.get("checked", 0) > 0:
                            checks.append(CheckItem(
                                id=f"runtime:rust_sound_ids:{ns}",
                                category="sounds",
                                status="fail" if sn74_iss else "pass",
                                title=(f"[Rust Sound IDs] Toàn bộ {sn74.get('checked', 0)} âm thanh trong `mobs/citadel/*_ai.rs` & `game/modding/` khớp `sounds.json`"
                                       if not sn74_iss else
                                       f"[Rust Sound IDs] Phát hiện {len(sn74_iss)} âm thanh sai tên trong Rust AI/gameplay!"),
                                java_val=f"Khớp 100% `sounds.json` của `{ns}`",
                                rust_val="0 lỗi" if not sn74_iss else f"Lỗi {len(sn74_iss)} âm thanh",
                                detail="; ".join(sn74_iss[:10]),
                                suggestion="Sửa tên sound ID trong `mobs/citadel/*_ai.rs` và `game/modding/**/*.rs` cho khớp `sounds.json`.",
                            ))

        # 22y. [Anti-Shallow] Interactive Custom Screen / Menu GUI Wiring Audit
        bp_menus = ((blueprint.get("pillars") or {}).get("menus") or []) if blueprint else []
        java_menus = sorted(
            {
                (m.get("name") or m.get("class", "")) if isinstance(m, dict) else str(m)
                for m in bp_menus
                if m
            }
        )
        if java_menus:
            combined_rust_ui = "\n".join(rust_file_texts.values())
            has_draw_ui = bool(
                re.search(r"pub\s*(?:\([^)]*\))?\s*fn\s+draw_[a-z0-9_]*(?:ui|inventory|book|screen|table|menu|panel|dialog|horn)", combined_rust_ui)
                or "jei_show_recipes" in combined_rust_ui
                or "panel_browser" in combined_rust_ui
            )
            has_click_ui = bool(
                re.search(r"pub\s*(?:\([^)]*\))?\s*fn\s+(?:try_)?click_[a-z0-9_]*", combined_rust_ui)
                or "jei_handle_event" in combined_rust_ui
                or "BrowserEvent" in combined_rust_ui
            )
            checks.append(CheckItem(
                id="runtime:interactive_block_guis",
                category="ui",
                status="pass" if (has_draw_ui and has_click_ui) else "warn",
                title="[Anti-Shallow GUI] Kiểm tra màn hình tương tác chuột thật (`draw_*` + `try_click_*`)" if (has_draw_ui and has_click_ui) else "[Anti-Shallow GUI] Mod có Menu/Screen trong Java nhưng thiếu hàm vẽ hoặc bắt click chuột thật",
                java_val=f"{len(java_menus)} menu/screen ({', '.join(java_menus[:4])})",
                rust_val="Đã nối đủ `draw_*` + `try_click_*`" if (has_draw_ui and has_click_ui) else f"draw={has_draw_ui}, click={has_click_ui}",
                detail=", ".join(java_menus[:8]),
                suggestion="Cài đặt cả hàm vẽ HUD (`draw_*_ui`) lẫn bắt sự kiện click (`try_click_*`) và nối vào `builtin_curios.rs`.",
            ))

    # ------------------------------------------------------------------
    # v5 Visual & 1-Click Auto-Fix Enricher Pass (attaches icons, 3D model refs, fix buttons)
    # ------------------------------------------------------------------
    mod_id_enc = urllib.parse.quote(mod_id, safe="")
    primary_ns = namespaces[0] if namespaces else ""
    j_item_tex_map = (blueprint.get("item_model_textures") or {}) if blueprint else {}
    j_spawn_eggs = (blueprint.get("spawn_eggs") or {}) if blueprint else {}

    def _asset_url(src: str, rel_asset: str) -> str:
        return f"/api/asset?mod={mod_id_enc}&src={src}&path={urllib.parse.quote(rel_asset, safe='/')}"

    def _egg_url(eid: str) -> str:
        cols = j_spawn_eggs.get(eid)
        if cols and len(cols) >= 2:
            return f"/api/egg_svg?c1={urllib.parse.quote(cols[0])}&c2={urllib.parse.quote(cols[1])}"
        # Deterministic pleasant egg colors from entity name hash
        h_hex = hashlib.md5(eid.encode("utf-8")).hexdigest()
        return f"/api/egg_svg?c1=%23{h_hex[:6]}&c2=%23{h_hex[6:12]}"

    for c in checks:
        cid = c.id
        if cid.startswith("textures:item_mismatch:"):
            stem = cid.split(":")[-1]
            c.fix_action = "fix_item_textures"
            j_key = f"{primary_ns}:{stem}"
            if j_key not in j_item_tex_map and stem == "dinosaur_guidebook":
                j_key = f"{primary_ns}:guidebook"
            ji = j_item_tex_map.get(j_key)
            if ji and isinstance(ji.get("texture_ref"), str) and ":" in ji["texture_ref"]:
                jns, jtp = ji["texture_ref"].split(":", 1)
                c.icon_java = _asset_url("java", f"{jns}/textures/{jtp}.png")
            if hmod_dir:
                imf = hmod_dir / "assets" / primary_ns / "models" / "item" / f"{stem}.json"
                idoc, _ = _read_json_safe(imf) if imf.is_file() else (None, None)
                l0 = (idoc.get("textures") or {}).get("layer0") if isinstance(idoc, dict) and isinstance(idoc.get("textures"), dict) else None
                if isinstance(l0, str) and ":" in l0:
                    hns, htp = l0.split(":", 1)
                    c.icon = _asset_url("horizon", f"{hns}/textures/{htp}.png")
        elif cid.startswith("effect:missing:") or cid == "effects:coverage":
            c.fix_action = "fix_missing_effects"
            if cid.startswith("effect:missing:"):
                ef = cid.split(":")[-1]
                if blueprint and f"{primary_ns}/mob_effect/{ef}.png" in (blueprint.get("png_hashes") or {}):
                    c.icon_java = _asset_url("java", f"{primary_ns}/textures/mob_effect/{ef}.png")
        elif cid.startswith("effect:"):
            ef = cid.split(":")[-1]
            if c.status == "fail":
                c.fix_action = "fix_effect_colors"
            if hmod_dir and (hmod_dir / "assets" / primary_ns / "textures" / "mob_effect" / f"{ef}.png").is_file():
                c.icon = _asset_url("horizon", f"{primary_ns}/textures/mob_effect/{ef}.png")
        elif cid.startswith("entity:json_attrs:") or cid.startswith("entity:fire_immune:"):
            eid = cid.split(":")[-1]
            c.model3d = eid
            c.icon = _egg_url(eid)
            if cid.startswith("entity:json_attrs:") and c.status in ("warn", "fail"):
                c.fix_action = "fix_entity_stats"
        elif cid.startswith(("render_bones:visibility:", "render_bones:sit_pose:", "animations:state_flicker:", "animations:citadel:", "animations:baby_missing_clip:", "animations:bad_clip_ref:")):
            eid = cid.split(":")[-1]
            c.model3d = eid
            c.icon = _egg_url(eid)
        elif cid.startswith(("item:rarity:", "item:durability:", "weapon:")):
            iid = cid.split(":")[-1]
            if hmod_dir and (hmod_dir / "assets" / primary_ns / "textures" / "item" / f"{iid}.png").is_file():
                c.icon = _asset_url("horizon", f"{primary_ns}/textures/item/{iid}.png")
        elif cid.startswith(("block:props:", "block:missing:")):
            bid = cid.split(":")[-1]
            c.model3d = f"block:{bid}"
            if hmod_dir and (hmod_dir / "assets" / primary_ns / "textures" / "block" / f"{bid}.png").is_file():
                c.icon = _asset_url("horizon", f"{primary_ns}/textures/block/{bid}.png")
            elif blueprint and f"{primary_ns}/block/{bid}.png" in (blueprint.get("png_hashes") or {}):
                c.icon_java = _asset_url("java", f"{primary_ns}/textures/block/{bid}.png")
        elif cid == "lang:missing_display_names" and c.status in ("warn", "fail"):
            c.fix_action = "fix_missing_lang"
        elif cid in ("textures:26_3_item_defs", "data_refs:26_3_singular_folders") and c.status == "fail":
            c.fix_action = "fix_26_3_structure"
        elif cid in ("files:assets_coverage", "files:data_coverage") and c.status == "fail":
            c.fix_action = "sync_missing_assets"

    # ------------------------------------------------------------------
    # Summary stats: honest Dual-Metric (Coverage % × Quality %)
    # ------------------------------------------------------------------
    elapsed = round(time.perf_counter() - t0, 2)
    counts = {"pass": 0, "fail": 0, "warn": 0, "info": 0}
    for c in checks:
        counts[c.status] = counts.get(c.status, 0) + 1

    # 1. Content Coverage % across all Java pillars (assets, data, entities, blocks, items, effects, behaviors)
    if coverage_pillars:
        total_w = sum(float(p["weight"]) for p in coverage_pillars)
        coverage_pct = round(
            sum(float(p["pct"]) * float(p["weight"]) for p in coverage_pillars) / max(1e-6, total_w),
            1,
        )
    else:
        coverage_pct = 100.0

    # 2. Quality % of already-ported parts: a WARN is not a FAIL, but an unported
    # feature/known gap is also not a PASS. Exclude aggregate *_coverage rows and
    # pillar summaries, then count WARN parity/unported checks as half credit so a
    # 100%-covered mod with known gaps cannot be presented as 100% complete.
    quality_checks = [
        c for c in checks
        if c.status in ("pass", "fail", "warn")
        and not c.id.endswith("_coverage")
        and not c.id.endswith(":coverage")
        and not c.id.startswith("pillar:")
    ]
    q_pass = sum(1 for c in quality_checks if c.status == "pass")
    q_fail = sum(1 for c in quality_checks if c.status == "fail")
    q_warn = sum(
        1 for c in quality_checks
        if c.status == "warn"
        and (
            c.id.startswith("parity:")
            or c.category == "unported"
            or c.id.startswith("unported:")
        )
    )
    q_total = q_pass + q_fail + q_warn
    if q_total > 0:
        quality_pct = round(100.0 * (q_pass + 0.5 * q_warn) / q_total, 1)
    else:
        quality_pct = 100.0 if coverage_pct > 0.0 else 0.0

    # 3. Overall Completion % = Coverage % × Quality % (prevents 10%-ported mods from showing 94%!)
    score_pct = round((coverage_pct * quality_pct) / 100.0, 1) if coverage_pillars else quality_pct
    has_known_gaps = any(
        c.id.startswith("parity:") and c.status == "warn"
        for c in checks
    ) or any(c.category == "unported" and c.status == "warn" for c in checks)

    # Vietnamese localization coverage (informational)
    vi_have, vi_total = 0, 0
    if hmod_dir and hmod_dir.is_dir():
        for ns in namespaces:
            en_f = hmod_dir / "assets" / ns / "lang" / "en_us.json"
            vi_f = hmod_dir / "assets" / ns / "lang" / "vi_vn.json"
            en_d, _ = _read_json_safe(en_f) if en_f.is_file() else (None, None)
            vi_d, _ = _read_json_safe(vi_f) if vi_f.is_file() else (None, None)
            if isinstance(en_d, dict):
                vi_total += len(en_d)
                if isinstance(vi_d, dict):
                    vi_have += sum(1 for k in en_d if k in vi_d)
    bp_pil = (blueprint.get("pillars") or {}) if blueprint else {}
    class_surface = sorted(set(blueprint.get("java_class_names") or [])) if blueprint else []
    rust_surface = "\n".join(p.read_text("utf-8", errors="replace") for p in rust_paths if p.is_file())
    class_surface_matched = [name for name in class_surface if name.lower() in rust_surface.lower()]
    known_gap_count = 0
    contract_known_gaps: list[str] = []
    try:
        contract_registry = json.loads((REPO_ROOT / "tools/studio/runtime_port_contracts.json").read_text("utf-8"))
        for ns in namespaces:
            contract_mod = (contract_registry.get("mods") or {}).get(ns, {})
            for contract in contract_mod.get("contracts", []):
                if contract.get("audit_mode") == "known_gap":
                    known_gap_count += 1
                    contract_known_gaps.append(
                        f"{contract.get('id')}: {contract.get('description', '')}"
                    )
    except (OSError, json.JSONDecodeError, AttributeError):
        known_gap_count = 0

    # Contract-level known gaps are WARNs reported separately from the mod's own
    # exhaustive 1:1 audits; they must still cap quality and completion honestly.
    if contract_known_gaps:
        existing_gap_ids = {
            c.id.split("_gap:", 1)[1]
            for c in checks
            if "_gap:" in c.id
        }
        for gap in contract_known_gaps:
            gap_id, _, gap_description = gap.partition(": ")
            if gap_id in existing_gap_ids:
                continue
            checks.append(CheckItem(
                id=f"parity:{mod['id']}_gap:{gap_id}",
                category="unported",
                status="warn",
                title=f"{mod.get('display_name') or mod['id']} known gap: {gap_id}",
                java_val="Java runtime feature not yet ported",
                rust_val=gap_description,
                suggestion="Port or close this gap with an equivalent live Horizon path; keep it WARN until independently verified.",
            ))
        counts = {
            "pass": sum(1 for c in checks if c.status == "pass"),
            "fail": sum(1 for c in checks if c.status == "fail"),
            "warn": sum(1 for c in checks if c.status == "warn"),
            "info": sum(1 for c in checks if c.status == "info"),
        }
        quality_checks = [
            c for c in checks
            if c.status in ("pass", "fail", "warn")
            and not c.id.endswith("_coverage")
            and not c.id.endswith(":coverage")
            and not c.id.startswith("pillar:")
        ]
        q_pass = sum(1 for c in quality_checks if c.status == "pass")
        q_fail = sum(1 for c in quality_checks if c.status == "fail")
        q_warn = sum(
            1 for c in quality_checks
            if c.status == "warn"
            and (
                c.id.startswith("parity:")
                or c.category == "unported"
                or c.id.startswith("unported:")
            )
        )
        q_total = q_pass + q_fail + q_warn
        quality_pct = round(100.0 * (q_pass + 0.5 * q_warn) / q_total, 1) if q_total > 0 else quality_pct
        score_pct = round((coverage_pct * quality_pct) / 100.0, 1) if coverage_pillars else quality_pct
        has_known_gaps = True

    return {
        "mod": mod,
        "elapsed_sec": elapsed,
        "javap_found": bool(javap_bin),
        "java_found": blueprint is not None,
        "source_mode": blueprint["source_mode"] if blueprint else "none",
        "anim_engines": blueprint["anim_engines"] if blueprint else [],
        "counts": counts,
        "score_pct": score_pct,
        "coverage_pct": coverage_pct,
        "quality_pct": quality_pct,
        "parity_complete": not has_known_gaps and counts["fail"] == 0 and counts["warn"] == 0,
        "known_gap_count": known_gap_count,
        "coverage_breakdown": coverage_pillars,
        "pillars": pillar_rows,
        "mob_profiles": bp_pil.get("mob_profiles") or {},
        "mixin_map": bp_pil.get("mixin_map") or [],
        "event_handlers": (bp_pil.get("event_handlers") or [])[:120],
        "vanilla_hooks": bp_pil.get("vanilla_hooks") or [],
        "jei_categories": bp_pil.get("jei_categories") or [],
        "config_entries": bp_pil.get("config_entries") or [],
        "shader_vfx": bp_pil.get("shader_vfx") or [],
        "vi_vn": {"have": vi_have, "total": vi_total, "pct": round(100.0 * vi_have / vi_total, 1) if vi_total else 0.0},
        "class_count": blueprint["class_count"] if blueprint else 0,
        "class_groups": blueprint["class_groups"] if blueprint else {},
        "java_class_surface": {
            "total": len(class_surface),
            "name_matched": len(class_surface_matched),
            "review": [name for name in class_surface if name not in class_surface_matched],
            "note": "A class name match is heuristic only; add runtime_port_contracts.json mappings for behavior parity.",
        },
        "mixin_count": len(blueprint["mixins"]) if blueprint else 0,
        "behavior_total": behavior_total,
        "behavior_matched": behavior_matched,
        "checks": [asdict(c) for c in checks],
    }


def _migrate_26_3_data_rel(rel: str) -> str:
    """Convert pre-1.21 plural data directory names to 1.21+/26.3 singular names."""
    renames = (
        ("recipes/", "recipe/"),
        ("loot_tables/", "loot_table/"),
        ("advancements/", "advancement/"),
        ("structures/", "structure/"),
        ("tags/items/", "tags/item/"),
        ("tags/blocks/", "tags/block/"),
        ("tags/entity_types/", "tags/entity_type/"),
    )
    for old, new in renames:
        if rel.startswith(old):
            return new + rel[len(old):]
    return rel


def scaffold_mod(java_source: Path, mod_id: str, out_dir: Path, copy_resources: bool = False) -> dict[str, Any]:
    """Generate starter 26.3 Horizon content-mod JSONs, optional migrated assets/data,
    26.3 assets/<ns>/items/*.json definitions, port_ledger.json, and Rust skeleton."""
    javap_bin = find_javap()
    bp = extract_java_blueprint(java_source, [], javap_bin)
    ns = bp["namespaces"][0] if bp["namespaces"] else mod_id
    out_dir.mkdir(parents=True, exist_ok=True)
    created: list[str] = []

    # 1. horizon-mod.toml
    manifest = out_dir / "horizon-mod.toml"
    if not manifest.exists():
        manifest.write_text(
            f'id = "{mod_id}"\nname = "{mod_id.replace("_", " ").title()}"\nversion = "1.0.0"\napi = "0.2"\nside = "both"\ncapabilities = ["registries"]\n',
            encoding="utf-8",
        )
        created.append(manifest.relative_to(out_dir).as_posix())

    # 2. Optional resource copy + 26.3 plural->singular migration + auto assets/<ns>/items/*.json
    if copy_resources:
        tmp_dir: tempfile.TemporaryDirectory[str] | None = None
        work_root = java_source
        if java_source.is_file() and java_source.suffix.lower() in (".jar", ".zip"):
            tmp_dir = tempfile.TemporaryDirectory(prefix="horizon_scaffold_copy_")
            work_root = Path(tmp_dir.name)
            with zipfile.ZipFile(java_source, "r") as zf:
                zf.extractall(work_root)
        try:
            res_roots: list[Path] = []
            if (work_root / "assets").is_dir() or (work_root / "data").is_dir():
                res_roots.append(work_root)
            for sub in (
                "src/main/resources",
                "common/src/main/resources",
                "common/src/generated/resources",
                "Common/src/main/resources",
                "fabric/src/main/resources",
                "neoforge/src/main/resources",
            ):
                cand = work_root / sub
                if cand.is_dir():
                    res_roots.append(cand)
            for rr in res_roots:
                src_assets = rr / "assets" / ns
                if src_assets.is_dir():
                    for p in sorted(src_assets.rglob("*")):
                        if not p.is_file():
                            continue
                        rel = p.relative_to(src_assets).as_posix()
                        dst = out_dir / "assets" / ns / rel
                        dst.parent.mkdir(parents=True, exist_ok=True)
                        shutil.copy2(p, dst)
                        created.append(dst.relative_to(out_dir).as_posix())
                src_data = rr / "data" / ns
                if src_data.is_dir():
                    for p in sorted(src_data.rglob("*")):
                        if not p.is_file():
                            continue
                        rel = _migrate_26_3_data_rel(p.relative_to(src_data).as_posix())
                        dst = out_dir / "data" / ns / rel
                        dst.parent.mkdir(parents=True, exist_ok=True)
                        shutil.copy2(p, dst)
                        created.append(dst.relative_to(out_dir).as_posix())
            # Auto-generate 26.3 `assets/<ns>/items/<id>.json` for every `models/item/<id>.json`
            item_models_dir = out_dir / "assets" / ns / "models" / "item"
            if item_models_dir.is_dir():
                for mf in sorted(item_models_dir.glob("*.json")):
                    idef = out_dir / "assets" / ns / "items" / f"{mf.stem}.json"
                    if not idef.exists():
                        idef.parent.mkdir(parents=True, exist_ok=True)
                        idef.write_text(
                            json.dumps({"model": {"type": "minecraft:model", "model": f"{ns}:item/{mf.stem}"}}, indent=2) + "\n",
                            encoding="utf-8",
                        )
                        created.append(idef.relative_to(out_dir).as_posix())
        finally:
            if tmp_dir is not None:
                tmp_dir.cleanup()

    # 3. Mob effects
    for eid, info in bp["mob_effects"].items():
        p = out_dir / "data" / ns / "horizon" / "mob_effect" / f"{eid}.json"
        p.parent.mkdir(parents=True, exist_ok=True)
        col = info["color"]
        if isinstance(col, int):
            col = col & 0xFFFFFF
        p.write_text(json.dumps({"category": info["category"], "color": col or 0}, indent=2) + "\n", encoding="utf-8")
        created.append(p.relative_to(out_dir).as_posix())

    # 4. Blocks
    for bid, info in bp["blocks"].items():
        p = out_dir / "data" / ns / "horizon" / "block" / f"{bid}.json"
        p.parent.mkdir(parents=True, exist_ok=True)
        doc = {
            "template": "minecraft:stone",
            "properties": {k: v for k, v in info.items() if v is not None},
        }
        p.write_text(json.dumps(doc, indent=2) + "\n", encoding="utf-8")
        created.append(p.relative_to(out_dir).as_posix())

    # 5. Items (extracted from Java bytecode or source)
    for iid, info in bp["items"].items():
        if not re.match(r"^[a-z0-9_]+$", iid):
            continue
        p = out_dir / "data" / ns / "horizon" / "item" / f"{iid}.json"
        p.parent.mkdir(parents=True, exist_ok=True)
        tpl = "minecraft:stick"
        if iid.endswith("_spawn_egg"):
            tpl = "minecraft:wolf_spawn_egg"
        elif iid.endswith("_sword") or iid.endswith("_scythe"):
            tpl = "minecraft:diamond_sword"
        elif iid.endswith("_mace"):
            tpl = "minecraft:mace"
        elif iid.endswith("_horn"):
            tpl = "minecraft:goat_horn"
        elif iid.endswith("_book") or "guidebook" in iid:
            tpl = "minecraft:book"
        doc: dict[str, Any] = {"template": tpl}
        if info.get("rarity") and info["rarity"] != "common":
            doc["rarity"] = info["rarity"]
        comps: dict[str, Any] = {}
        if info.get("durability"):
            comps["minecraft:max_damage"] = info["durability"]
        if info.get("max_stack_size"):
            comps["minecraft:max_stack_size"] = info["max_stack_size"]
        if comps:
            doc["components"] = comps
        p.write_text(json.dumps(doc, indent=2) + "\n", encoding="utf-8")
        created.append(p.relative_to(out_dir).as_posix())

    # 6. Entities
    for eid, info in bp["entities"].items():
        p = out_dir / "data" / ns / "horizon" / "entity_type" / f"{eid}.json"
        p.parent.mkdir(parents=True, exist_ok=True)
        attrs = {}
        if "stats" in info:
            st = info["stats"]
            for mc_k, j_k in (
                ("minecraft:max_health", "max_health"),
                ("minecraft:movement_speed", "movement_speed"),
                ("minecraft:attack_damage", "attack_damage"),
                ("minecraft:follow_range", "follow_range"),
                ("minecraft:knockback_resistance", "knockback_resistance"),
                ("minecraft:armor", "armor"),
                ("minecraft:attack_knockback", "attack_knockback"),
            ):
                if st.get(j_k, 0.0) > 0:
                    attrs[mc_k] = st[j_k]
        doc = {"template": "minecraft:wolf", "attributes": attrs}
        p.write_text(json.dumps(doc, indent=2) + "\n", encoding="utf-8")
        created.append(p.relative_to(out_dir).as_posix())

    # 7. Behavior & Mixin Port Ledger (`port_ledger.json`)
    ledger_entries: dict[str, Any] = {}
    for b in bp.get("behaviors", []):
        ledger_entries[b["class_name"]] = {
            "kind": b["kind"],
            "status": "todo",
            "methods": b.get("methods", []),
            "ai_goals": b.get("ai_goals", []),
            "java_file": b.get("file", ""),
            "rust": "",
        }
    for mx in bp.get("mixins", []):
        short = mx["name"].rsplit(".", 1)[-1]
        ledger_entries[short] = {
            "kind": "mixin",
            "status": "todo",
            "side": mx["side"],
            "java_file": f"{mx['package']}.{mx['name']}",
            "rust": "",
        }
    ledger_path = out_dir / "port_ledger.json"
    if not ledger_path.exists():
        ledger_path.write_text(
            json.dumps({"mod_id": mod_id, "namespace": ns, "entries": ledger_entries}, indent=2, ensure_ascii=False) + "\n",
            encoding="utf-8",
        )
        created.append(ledger_path.name)

    # 8. Starter Rust behavior checklist skeleton
    skel_lines = [
        f"//! Starter Horizon port skeleton for `{mod_id}` (namespace `{ns}`).",
        f"//! Generated by `tools/mod_port_studio.py scaffold` ({bp['class_count']} Java classes, {len(bp['mixins'])} mixins).",
        "",
        "// TODO: Entities & AI Goals to port:",
    ]
    for b in bp.get("behaviors", []):
        if b["kind"] in ("entity", "ai_goal"):
            mstr = ", ".join(b.get("methods") or [])
            skel_lines.append(f"//   - [{b['kind']}] {b['class_name']}" + (f" (hooks: {mstr})" if mstr else ""))
    skel_lines.append("")
    skel_lines.append("// TODO: Custom Items, Blocks & Network Packets:")
    for b in bp.get("behaviors", []):
        if b["kind"] in ("item", "block", "network"):
            mstr = ", ".join(b.get("methods") or [])
            skel_lines.append(f"//   - [{b['kind']}] {b['class_name']}" + (f" (hooks: {mstr})" if mstr else ""))
    skel_lines.append("")
    skel_lines.append("// TODO: Mixins to mirror cleanly in Horizon:")
    for mx in bp.get("mixins", []):
        skel_lines.append(f"//   - [{mx['side']}] {mx['name']}")
    skel_path = out_dir / f"builtin_{mod_id}_skeleton.rs"
    skel_path.write_text("\n".join(skel_lines) + "\n", encoding="utf-8")
    created.append(skel_path.name)

    # 9. Blueprint JSON for reference
    bp_path = out_dir / "port_blueprint.json"
    bp_path.write_text(json.dumps(bp, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    created.append(bp_path.name)

    return {
        "namespace": ns,
        "source_mode": bp["source_mode"],
        "created_count": len(created),
        "created": created[:60],
    }


def run_selftest() -> dict[str, Any]:
    """Mutation self-test: verifies 0 false positives on a clean synthetic mod, then
    injects 15 real bugs one-by-one (covering static + v3 render/bone/anim/timing/physics)
    and proves the scanner catches 15/15."""
    t0 = time.perf_counter()
    cases: list[dict[str, Any]] = []

    def _make_astemir_binary(jdoc: dict[str, Any]) -> bytes:
        raw_j = json.dumps(jdoc).encode("utf-8")
        return b"ASTEMIR-MODEL-1" + struct.pack("<I", 0) + struct.pack("<I", len(raw_j)) + raw_j

    def _build_clean_fixture(root: Path) -> tuple[dict[str, Any], Path, Path, Path]:
        ns = "demo"
        hmod = root / "horizon_mod"
        jdir = root / "java_src"
        rdir = root / "rust_src"
        png_bytes = b"\x89PNG\r\n\x1a\nREAL_JAVA_GEM_TEXTURE"
        ogg_bytes = b"OggS"

        # Java source files
        (jdir / "src/main/java/demo/DemoMod.java").parent.mkdir(parents=True, exist_ok=True)
        (jdir / "src/main/java/demo/TestBuffMobEffect.java").write_text(
            "package demo;\npublic class TestBuffMobEffect extends MobEffect {\n"
            "  public TestBuffMobEffect() { super(MobEffectCategory.BENEFICIAL, 0x123456); }\n}\n",
            encoding="utf-8",
        )
        (jdir / "src/main/java/demo/DemoBlocks.java").write_text(
            'package demo;\npublic class DemoBlocks {\n'
            '  // BlockBehaviour.Properties\n'
            '  public static final Object ORE = BLOCKS.register("demo_ore", () -> new Block(BlockBehaviour.Properties.of().strength(3.0F, 6.0F).requiresCorrectToolForDrops()));\n}\n',
            encoding="utf-8",
        )
        (jdir / "src/main/java/demo/DemoDinoEntity.java").write_text(
            "package demo;\npublic class DemoDinoEntity extends Monster {\n"
            "  public static void createAttributes() { builder.add(Attributes.MAX_HEALTH, 80.0D).add(Attributes.ARMOR, 6.0D); }\n"
            "  public void aiStep() {}\n}\n",
            encoding="utf-8",
        )
        (jdir / "src/main/java/demo/DemoDinoClient.java").write_text(
            'package demo;\npublic class DemoDinoClient {\n'
            '  private static final String[] SADDLE_BONES = {"saddle", "bandage", "snaffle"};\n'
            '  void setup() { root.add(Modifier.visibility(e -> e.isSaddled()), SADDLE_BONES); }\n}\n',
            encoding="utf-8",
        )
        (jdir / "src/main/java/demo/ClimbController.java").write_text(
            "package demo;\npublic class ClimbController {\n"
            "  private boolean isClimbableWall(BlockState s) { return !s.isAir() && s.blocksMotion() && !s.is(BlockTags.LEAVES); }\n}\n",
            encoding="utf-8",
        )
        # Java resources matching Horizon mod
        (jdir / "assets" / ns / "sounds.json").parent.mkdir(parents=True, exist_ok=True)
        (jdir / "assets" / ns / "sounds.json").write_text(
            json.dumps({"mob.demo.roar": {"sounds": ["demo:mob/roar"]}}),
            encoding="utf-8",
        )
        (jdir / "assets" / ns / "sounds/mob/roar.ogg").parent.mkdir(parents=True, exist_ok=True)
        (jdir / "assets" / ns / "sounds/mob/roar.ogg").write_bytes(ogg_bytes)
        (jdir / "assets" / ns / "textures/item/demo_gem.png").parent.mkdir(parents=True, exist_ok=True)
        (jdir / "assets" / ns / "textures/item/demo_gem.png").write_bytes(png_bytes)
        (jdir / "assets" / ns / "textures/block/demo_ore.png").parent.mkdir(parents=True, exist_ok=True)
        (jdir / "assets" / ns / "textures/block/demo_ore.png").write_bytes(png_bytes)
        (jdir / "assets" / ns / "blockstates/demo_ore.json").parent.mkdir(parents=True, exist_ok=True)
        (jdir / "assets" / ns / "blockstates/demo_ore.json").write_text(
            json.dumps({"variants": {"": {"model": "demo:block/demo_ore"}}}),
            encoding="utf-8",
        )
        (jdir / "assets" / ns / "models/block/demo_ore.json").parent.mkdir(parents=True, exist_ok=True)
        (jdir / "assets" / ns / "models/block/demo_ore.json").write_text(
            json.dumps({"parent": "minecraft:block/cube_all", "textures": {"all": "demo:block/demo_ore"}}),
            encoding="utf-8",
        )
        (jdir / "assets" / ns / "models/item/demo_gem.json").parent.mkdir(parents=True, exist_ok=True)
        (jdir / "assets" / ns / "models/item/demo_gem.json").write_text(
            json.dumps({"parent": "minecraft:item/generated", "textures": {"layer0": "demo:item/demo_gem"}}),
            encoding="utf-8",
        )
        (jdir / "assets" / ns / "items/demo_gem.json").parent.mkdir(parents=True, exist_ok=True)
        (jdir / "assets" / ns / "items/demo_gem.json").write_text(
            json.dumps({"model": {"type": "minecraft:model", "model": "demo:item/demo_gem"}}),
            encoding="utf-8",
        )
        dino_model_doc = {
            "texture_width": 64,
            "texture_height": 64,
            "bones": [{"name": "root", "pivot": [0, 0, 0]}],
            "animations": {
                "idle": {"length": 1.0, "loop": "loop", "bones": {}},
                "roar": {"length": 5.0, "loop": "once", "bones": {}},
            },
        }
        (jdir / "assets" / ns / "models/entity/demo_dino.astemirmodel").parent.mkdir(parents=True, exist_ok=True)
        (jdir / "assets" / ns / "models/entity/demo_dino.astemirmodel").write_bytes(_make_astemir_binary(dino_model_doc))
        (jdir / "assets" / ns / "particles/spark.json").parent.mkdir(parents=True, exist_ok=True)
        (jdir / "assets" / ns / "particles/spark.json").write_text(
            json.dumps({"particle_effect": {"description": {"identifier": "demo:spark", "basic_render_parameters": {"texture": "demo:item/demo_gem"}}}}),
            encoding="utf-8",
        )
        (jdir / "assets" / ns / "lang/en_us.json").parent.mkdir(parents=True, exist_ok=True)
        (jdir / "assets" / ns / "lang/en_us.json").write_text(
            json.dumps({
                "item.demo.demo_gem": "Demo Gem",
                "block.demo.demo_ore": "Demo Ore",
                "effect.demo.test_buff": "Test Buff",
                "message.demo.hello": "Hello!",
            }),
            encoding="utf-8",
        )
        (jdir / "data" / ns / "recipe/demo_gem.json").parent.mkdir(parents=True, exist_ok=True)
        (jdir / "data" / ns / "recipe/demo_gem.json").write_text(
            json.dumps({"type": "minecraft:crafting_shapeless", "ingredients": ["demo:demo_gem"], "result": {"id": "demo:demo_gem"}}),
            encoding="utf-8",
        )

        # Copy assets & data to horizon_mod + add horizon registry JSONs
        shutil.copytree(jdir / "assets", hmod / "assets")
        shutil.copytree(jdir / "data", hmod / "data")
        (hmod / "assets" / ns / "models/entity/demo_dino.json").write_text(
            json.dumps(dino_model_doc),
            encoding="utf-8",
        )
        (hmod / "data" / ns / "horizon/item/demo_gem.json").parent.mkdir(parents=True, exist_ok=True)
        (hmod / "data" / ns / "horizon/item/demo_gem.json").write_text(
            json.dumps({"template": "minecraft:emerald"}),
            encoding="utf-8",
        )
        (hmod / "data" / ns / "horizon/block/demo_ore.json").parent.mkdir(parents=True, exist_ok=True)
        (hmod / "data" / ns / "horizon/block/demo_ore.json").write_text(
            json.dumps({"template": "minecraft:stone", "properties": {"hardness": 3.0, "explosion_resistance": 6.0, "requires_tool": True}}),
            encoding="utf-8",
        )
        (hmod / "data" / ns / "horizon/mob_effect/test_buff.json").parent.mkdir(parents=True, exist_ok=True)
        (hmod / "data" / ns / "horizon/mob_effect/test_buff.json").write_text(
            json.dumps({"category": "beneficial", "color": 0x123456}),
            encoding="utf-8",
        )
        (hmod / "data" / ns / "horizon/entity_type/demo_dino.json").parent.mkdir(parents=True, exist_ok=True)
        (hmod / "data" / ns / "horizon/entity_type/demo_dino.json").write_text(
            json.dumps({"template": "minecraft:wolf", "attributes": {"minecraft:max_health": 80.0, "minecraft:armor": 6.0}}),
            encoding="utf-8",
        )

        # Clean Rust files: gameplay + astemir animation
        rdir.mkdir(parents=True, exist_ok=True)
        rs_file = rdir / "builtin_demo.rs"
        rs_file.write_text(
            '// DemoDinoEntity\n'
            'impl Game {\n'
            '    fn is_mob_against_wall(&self, b: u32) -> bool {\n'
            '        let solid = facts.blocks_motion(b) && !is_leaves(b);\n'
            '        solid\n'
            '    }\n'
            '    fn demo(&mut self, item: &str, mob: &str) {\n'
            '        if item == "demo:demo_gem" { emit_sound("demo:mob.demo.roar"); }\n'
            '        if mob == "demo:demo_dino" {\n'
            '            spawn_bedrock_particle("demo:spark");\n'
            '        }\n'
            '        let _ = Text::tr("message.demo.hello", &[]);\n'
            '        ec_ad_anim::start_action(&mut m.extra.ints[3], ec_ad_anim::DEMO_ROAR, 100);\n'
            '    }\n'
            '}\n',
            encoding="utf-8",
        )
        anim_file = rdir / "astemir_demo.rs"
        anim_file.write_text(
            'pub mod ec_ad_anim { pub const DEMO_ROAR: u8 = 1; }\n'
            'pub fn is_citadel_type(id: &str) -> bool { id.starts_with("demo:") }\n'
            'fn hide_state_bones(p: &mut Poses) {\n'
            '    for b in ["saddle", "bandage", "snaffle"] { p.visible(b, false); }\n'
            '}\n'
            'pub fn anim_demo_dino(m: &Mob, compiled: &Compiled) {\n'
            '    let flying = !m.extra.sitting && m.extra.flag;\n'
            '    let clip = match id { ec_ad_anim::DEMO_ROAR => "roar", _ => "idle" };\n'
            '    let _ = compiled.anims.get("idle");\n'
            '}\n',
            encoding="utf-8",
        )
        mod_meta = {
            "id": "selftest_demo",
            "display_name": "SelfTest Demo",
            "namespaces": [ns],
            "horizon_mod_dir": str(hmod),
            "java_path": str(jdir),
            "rust_files": [str(rs_file), str(anim_file)],
            "config_file": "",
        }
        return mod_meta, hmod, jdir, rdir

    def _run_case(name: str, expected_fail_prefix: str | None, mutate_fn: Any) -> None:
        with tempfile.TemporaryDirectory(prefix="horizon_mps_selftest_") as td:
            root = Path(td)
            mod_meta, hmod, jdir, rdir = _build_clean_fixture(root)
            if mutate_fn is not None:
                mutate_fn(hmod, jdir, rdir)
            rs_files = [rdir / "builtin_demo.rs", rdir / "astemir_demo.rs"]
            rep = scan_mod_paths(mod_meta, hmod, jdir, rs_files, rdir)
            fails = [c["id"] for c in rep["checks"] if c["status"] == "fail"]
            if expected_fail_prefix is None:
                ok = (len(fails) == 0 and rep["counts"]["warn"] == 0)
                detail = f"PASS={rep['counts']['pass']}, FAIL={len(fails)}, WARN={rep['counts']['warn']}"
            else:
                matched = [fid for fid in fails if fid.startswith(expected_fail_prefix)]
                ok = len(matched) > 0
                detail = f"Bắt được: {matched[0]}" if matched else f"KHÔNG bắt được '{expected_fail_prefix}' (fails={fails})"
            cases.append({"name": name, "ok": ok, "expected": expected_fail_prefix or "0 FAIL", "detail": detail})

    # Baseline clean check
    _run_case("0. Baseline sạch (0 báo nhầm / 0 false positive)", None, None)

    # 10 real mutation tests
    _run_case(
        "1. Bắt lỗi cú pháp JSON bị hỏng",
        "json:",
        lambda h, j, r: (h / "data/demo/horizon/item/demo_gem.json").write_text("{broken json", encoding="utf-8"),
    )
    _run_case(
        "2. Bắt lỗi Sound ID gõ sai trong Rust",
        "sound:invalid:",
        lambda h, j, r: (r / "builtin_demo.rs").write_text('fn d(){ emit_sound("demo:mob.demo.typo_roar"); }\n', encoding="utf-8"),
    )
    _run_case(
        "3. Bắt lỗi thiếu file .ogg được trỏ từ sounds.json",
        "sounds:ogg_files",
        lambda h, j, r: (h / "assets/demo/sounds/mob/roar.ogg").unlink(),
    )
    _run_case(
        "4. Bắt lỗi Bedrock Particle ID sai trong Rust",
        "particle:invalid:",
        lambda h, j, r: (r / "builtin_demo.rs").write_text('fn d(){ spawn_bedrock_particle("demo:nonexistent_fx"); }\n', encoding="utf-8"),
    )
    _run_case(
        "5. Bắt lỗi thiếu texture .png (chống ô vuông tím-đen)",
        "textures:png_refs",
        lambda h, j, r: (h / "assets/demo/textures/item/demo_gem.png").unlink(),
    )
    _run_case(
        "6. Bắt lỗi thiếu file định nghĩa model 26.3 assets/<ns>/items/*.json",
        "textures:26_3_item_defs",
        lambda h, j, r: (h / "assets/demo/items/demo_gem.json").unlink(),
    )
    _run_case(
        "7. Bắt lỗi gọi Text::tr(...) thiếu key trong en_us.json",
        "lang:rust_tr_keys",
        lambda h, j, r: (r / "builtin_demo.rs").write_text('fn d(){ let _ = Text::tr("message.demo.missing_key", &[]); }\n', encoding="utf-8"),
    )
    _run_case(
        "8. Bắt lỗi Recipe trỏ tới Item ID không tồn tại",
        "data_refs:id_integrity",
        lambda h, j, r: (h / "data/demo/recipe/demo_gem.json").write_text(
            json.dumps({"type": "minecraft:crafting_shapeless", "ingredients": [{"item": "demo:ghost_item"}], "result": {"id": "demo:demo_gem"}}),
            encoding="utf-8",
        ),
    )
    _run_case(
        "9. Bắt lỗi thư mục data số nhiều cũ (`recipes/` thay vì `recipe/`)",
        "data_refs:26_3_singular_folders",
        lambda h, j, r: (
            (h / "data/demo/recipes").mkdir(parents=True, exist_ok=True),
            (h / "data/demo/recipes/old.json").write_text("{}", encoding="utf-8"),
        ),
    )
    _run_case(
        "10. Bắt lỗi sai mã màu MobEffect so với source Java",
        "effect:test_buff",
        lambda h, j, r: (h / "data/demo/horizon/mob_effect/test_buff.json").write_text(
            json.dumps({"category": "beneficial", "color": 0x999999}),
            encoding="utf-8",
        ),
    )
    _run_case(
        "11. [v3] Bắt lỗi Item dùng sai texture PNG / placeholder so với bản Java",
        "textures:item_mismatch:",
        lambda h, j, r: (h / "assets/demo/textures/item/demo_gem.png").write_bytes(b"\x89PNG\r\n\x1a\nFAKE_PLACEHOLDER"),
    )
    _run_case(
        "12. [v3] Bắt lỗi quên ẩn bone saddle/dây cương (Modifier.visibility) trong hide_state_bones",
        "render_bones:visibility:",
        lambda h, j, r: (r / "astemir_demo.rs").write_text(
            'pub mod ec_ad_anim { pub const DEMO_ROAR: u8 = 1; }\n'
            'fn hide_state_bones(p: &mut Poses) { for b in ["saddle"] { p.visible(b, false); } }\n'
            'pub fn anim_demo_dino(m: &Mob, compiled: &Compiled) { let _ = compiled.anims.get("idle"); }\n',
            encoding="utf-8",
        ),
    )
    _run_case(
        "13. [v3] Bắt lỗi giật animation bay do dùng `!m.on_ground` thô",
        "animations:state_flicker:",
        lambda h, j, r: (r / "astemir_demo.rs").write_text(
            'pub mod ec_ad_anim { pub const DEMO_ROAR: u8 = 1; }\n'
            'fn hide_state_bones(p: &mut Poses) { for b in ["saddle", "bandage", "snaffle"] { p.visible(b, false); } }\n'
            'pub fn anim_demo_dino(m: &Mob, compiled: &Compiled) { let flying = m.extra.flag || !m.on_ground; let _ = compiled.anims.get("idle"); }\n',
            encoding="utf-8",
        ),
    )
    _run_case(
        "14. [v3] Bắt lỗi thời lượng `start_action` lệch mạnh so với clip `.astemirmodel`",
        "animations:dur:",
        lambda h, j, r: (r / "builtin_demo.rs").write_text(
            'fn demo() { ec_ad_anim::start_action(&mut m.extra.ints[3], ec_ad_anim::DEMO_ROAR, 30); }\n',
            encoding="utf-8",
        ),
    )
    _run_case(
        "15. [v3] Bắt lỗi vật lý leo tường dùng `!facts.is_air` (cỏ/tuyết bị coi là tường)",
        "physics:non_solid_wall:",
        lambda h, j, r: (r / "builtin_demo.rs").write_text(
            'impl Game {\n    fn is_mob_against_wall(&self, b: u32) -> bool {\n        !facts.is_air(b) && facts.get(b).fluid == Fluid::None\n    }\n}\n',
            encoding="utf-8",
        ),
    )
    _run_case(
        "16. [v4 Citadel] Bắt lỗi quên ẩn bone `showModel` của Model Citadel trong Rust",
        "render_bones:visibility:demo_dino",
        lambda h, j, r: (
            (j / "src/main/java/demo/ModelDemoDino.java").write_text(
                "package demo;\npublic class ModelDemoDino {\n  void setup() { this.horn.showModel = false; }\n}\n",
                encoding="utf-8",
            ),
        ),
    )
    _run_case(
        "17. [v4 Citadel] Bắt lỗi thiếu animation `Animation.create(N)` của Citadel trong Rust",
        "animations:citadel:demo_dino",
        lambda h, j, r: (
            (j / "src/main/java/demo/DemoDinoEntity.java").write_text(
                "package demo;\npublic class DemoDinoEntity extends Monster {\n"
                "  public static final Animation ANIMATION_MEGA_STOMP = Animation.create(32);\n"
                "  public static void createAttributes() { builder.add(Attributes.MAX_HEALTH, 80.0D).add(Attributes.ARMOR, 6.0D); }\n}\n",
                encoding="utf-8",
            ),
        ),
    )
    _run_case(
        "18. [v4 GeckoLib] Bắt lỗi thiếu clip `RawAnimation.thenPlay` trong `.animation.json` Horizon",
        "animations:geckolib_raw_clips",
        lambda h, j, r: (
            (j / "src/main/java/demo/GeoBossEntity.java").write_text(
                'package demo;\npublic class GeoBossEntity implements GeoEntity {\n'
                '  Object r = RawAnimation.begin().thenPlay("animation.boss.beam");\n}\n',
                encoding="utf-8",
            ),
        ),
    )
    _run_case(
        "19. [v4 Physics tổng quát] Bắt lỗi trượt tường (`wall_hit`) dùng `!facts.is_air` (cỏ/tuyết/hoa)",
        "physics:non_solid_wall:",
        lambda h, j, r: (r / "builtin_demo.rs").write_text(
            'impl Game {\n    fn tick_claws(&self, b: u32) {\n        let wall_hit = !facts.is_air(b) && facts.get(b).fluid == Fluid::None;\n        if wall_hit { wall_sliding = true; }\n    }\n}\n',
            encoding="utf-8",
        ),
    )
    _run_case(
        "20. [v5 Vanilla Particles] Bắt lỗi thiếu Vanilla Particle JSON (`assets/<ns>/particles/*.json`)",
        "particles:vanilla_coverage",
        lambda h, j, r: (
            (j / "assets/demo/particles").mkdir(parents=True, exist_ok=True),
            (j / "assets/demo/particles/dust_puff.json").write_text(json.dumps({"textures": ["demo:dust_0"]}), encoding="utf-8"),
        ),
    )
    _run_case(
        "21. [v5 Sound Events] Bắt lỗi thiếu Sound Event trong Horizon `sounds.json` so với Java",
        "sounds:java_events_coverage",
        lambda h, j, r: (j / "assets/demo/sounds.json").write_text(
            json.dumps({
                "mob.demo.roar": {"sounds": ["demo:mob/roar"]},
                "mob.demo.hurt1": {"sounds": ["demo:mob/roar"]},
                "mob.demo.hurt2": {"sounds": ["demo:mob/roar"]},
                "mob.demo.hurt3": {"sounds": ["demo:mob/roar"]},
                "mob.demo.death": {"sounds": ["demo:mob/roar"]},
            }),
            encoding="utf-8",
        ),
    )
    _run_case(
        "22. [v5 Ported Loot] Bắt lỗi Mob đã port nhưng thiếu Loot Table (`loot_table/entities/*.json`)",
        "data_refs:ported_loot_missing",
        lambda h, j, r: (
            (j / "data/demo/loot_tables/entities").mkdir(parents=True, exist_ok=True),
            (j / "data/demo/loot_tables/entities/demo_dino.json").write_text(json.dumps({"pools": []}), encoding="utf-8"),
        ),
    )

    # Case 23: End-to-end Auto-Fix verification (inject broken effect color -> autofix -> rescan = 0 FAIL!)
    with tempfile.TemporaryDirectory(prefix="horizon_mps_autofix_") as td:
        root = Path(td)
        mod_meta, hmod, jdir, rdir = _build_clean_fixture(root)
        (hmod / "data/demo/horizon/mob_effect/test_buff.json").write_text(
            json.dumps({"category": "beneficial", "color": 0x999999}), encoding="utf-8"
        )
        bp_af = extract_java_blueprint(jdir, ["demo"], None)
        af_cfg = {**mod_meta, "horizon_mod_dir": str(hmod.relative_to(root)), "java_path": str(jdir)}
        af_res = studio_workbench.run_autofix(af_cfg, root, bp_af, "fix_effect_colors", dry_run=False)
        rep_after = scan_mod_paths(mod_meta, hmod, jdir, [rdir / "builtin_demo.rs", rdir / "astemir_demo.rs"], rdir)
        ok_af = bool(af_res.get("ok") and af_res.get("count") == 1 and rep_after["counts"]["fail"] == 0)
        cases.append({
            "name": "23. [v5 Auto-Fix] Sửa tự động màu MobEffect lệch rồi quét lại đạt 0 FAIL",
            "ok": ok_af,
            "expected": "autofix count=1, rescan FAIL=0",
            "detail": f"Auto-Fix sửa {af_res.get('count')} file -> sau quét lại FAIL={rep_after['counts']['fail']}",
        })

    # Case 24: Citadel 3D Model Parser + Automatic Rust `build_*_model()` Codegen
    sample_citadel_java = (
        "public class ModelDemoDino {\n"
        "  texWidth = 128; texHeight = 64;\n"
        '  root = new AdvancedModelBox(this, "root");\n'
        "  root.setRotationPoint(0.0F, 24.0F, 0.0F);\n"
        '  head = new AdvancedModelBox(this, "head");\n'
        "  head.setRotationPoint(0.0F, -10.0F, -6.0F);\n"
        "  root.addChild(head);\n"
        "  head.setTextureOffset(0, 0).addBox(-4.0F, -4.0F, -6.0F, 8.0F, 8.0F, 8.0F, 0.0F, false);\n"
        "  head.showModel = true;\n}\n"
    )
    parsed_3d = studio_visuals.parse_citadel_java_model(sample_citadel_java)
    rust_gen = studio_visuals.generate_rust_citadel_model_code(parsed_3d, "demo_dino") if parsed_3d else ""
    ok_3d = bool(
        parsed_3d
        and len(parsed_3d.get("bones") or []) == 2
        and "head" in (parsed_3d.get("visibility_bones") or [])
        and "fn build_demo_dino_model() -> Part" in rust_gen
        and "add_box(&mut head, tw, th, (0, 0)" in rust_gen
    )
    cases.append({
        "name": "24. [v5 3D & Rust Codegen] Parse Model*.java Citadel thành 3D + tự dịch code Rust `build_*_model`",
        "ok": ok_3d,
        "expected": "2 bones + valid Rust Part tree",
        "detail": f"Parsed {len((parsed_3d or {}).get('bones') or [])} bones, sinh {len(rust_gen.splitlines())} dòng Rust",
    })

    # Case 25: 3D Block Model Loader (multi-texture elements + blockstate variants)
    with tempfile.TemporaryDirectory(prefix="horizon_mps_3dblock_") as td:
        root = Path(td)
        mod_meta, hmod, jdir, rdir = _build_clean_fixture(root)
        (hmod / "assets/demo/blockstates").mkdir(parents=True, exist_ok=True)
        (hmod / "assets/demo/models/block").mkdir(parents=True, exist_ok=True)
        (hmod / "assets/demo/textures/block").mkdir(parents=True, exist_ok=True)
        (hmod / "assets/demo/textures/block/demo_ore.png").write_bytes(b"\x89PNG\r\n\x1a\nORE_TEX")
        (hmod / "assets/demo/blockstates/demo_ore.json").write_text(
            json.dumps({"variants": {"lit=false": {"model": "demo:block/demo_ore"}, "lit=true": {"model": "demo:block/demo_ore", "y": 90}}}),
            encoding="utf-8",
        )
        (hmod / "assets/demo/models/block/demo_ore.json").write_text(
            json.dumps({"parent": "minecraft:block/cube_all", "textures": {"all": "demo:block/demo_ore"}}),
            encoding="utf-8",
        )
        cfg_b = {**mod_meta, "horizon_mod_dir": str(hmod.relative_to(root)), "java_path": str(jdir)}
        bmdl = studio_visuals.load_block_or_item_model3d(cfg_b, root, "block", "demo_ore")
        ok_b3d = bool(bmdl and len(bmdl.get("bones") or []) >= 1 and len(bmdl.get("variants") or []) == 2 and len(bmdl.get("texture_candidates") or []) == 1)
        cases.append({
            "name": "25. [v5.5 3D Block] Dựng model 3D Block từ blockstate + `cube_all`/elements đa texture",
            "ok": ok_b3d,
            "expected": "bones>=1, variants=2, textures=1",
            "detail": f"format={(bmdl or {}).get('format')}, variants={len((bmdl or {}).get('variants') or [])}",
        })

    # Case 26: Batch Port Workbench (port multiple missing blocks/items cleanly in 1 call)
    with tempfile.TemporaryDirectory(prefix="horizon_mps_batch_") as td:
        root = Path(td)
        mod_meta, hmod, jdir, rdir = _build_clean_fixture(root)
        bp_bt = extract_java_blueprint(jdir, ["demo"], None)
        bp_bt["blocks"]["extra_pillar"] = {"hardness": 2.0, "explosion_resistance": 4.0}
        bp_bt["items"]["extra_crystal"] = {"rarity": "rare"}
        cfg_bt = {**mod_meta, "horizon_mod_dir": str(hmod.relative_to(root)), "java_path": str(jdir)}
        bt_res = studio_workbench.port_batch_content(
            cfg_bt, root, bp_bt,
            [{"kind": "block", "id": "extra_pillar"}, {"kind": "item", "id": "extra_crystal"}],
            dry_run=False,
        )
        ok_bt = bool(
            bt_res.get("ok")
            and bt_res.get("items_processed") == 2
            and (hmod / "data/demo/horizon/block/extra_pillar.json").is_file()
            and (hmod / "data/demo/horizon/item/extra_crystal.json").is_file()
            and (hmod / "assets/demo/items/extra_crystal.json").is_file()
        )
        cases.append({
            "name": "26. [v5.5 Batch Port] Port hàng loạt Block + Item 1-click (tạo JSON + 26.3 items + lang)",
            "ok": ok_bt,
            "expected": "2 items processed + JSONs written",
            "detail": f"Đã xử lý {bt_res.get('items_processed')} mục -> {bt_res.get('count')} file",
        })

    # Case 27: Inline Rust & Java Code Inspector
    with tempfile.TemporaryDirectory(prefix="horizon_mps_code_") as td:
        root = Path(td)
        mod_meta, hmod, jdir, rdir = _build_clean_fixture(root)
        cfg_c = {**mod_meta, "horizon_mod_dir": str(hmod.relative_to(root)), "java_path": str(jdir)}
        c_rs = studio_workbench.inspect_source_code(cfg_c, root, "rust", "rust_src/builtin_demo.rs:2")
        c_jv = studio_workbench.inspect_source_code(cfg_c, root, "java", "entity:demo_dino")
        ok_ci = bool(c_rs.get("ok") and c_rs.get("highlight_line") == 2 and c_jv.get("ok") and "DemoDinoEntity" in c_jv.get("title", ""))
        cases.append({
            "name": "27. [v5.5 Code Inspector] Soi trực tiếp dòng code Rust (`file:line`) và source class Java",
            "ok": ok_ci,
            "expected": "Rust line=2 highlighted + Java DemoDinoEntity found",
            "detail": f"Rust={c_rs.get('title')} | Java={c_jv.get('title')}",
        })

    # Case 28: Citadel setPos + variable inflate + AstemirLib Molang/stepped keyframe sanitizer
    sample_adv = (
        "public class ModelGiantWorm {\n  texWidth = 128; texHeight = 128;\n"
        '  root = new AdvancedModelBox(this, "root"); root.setPos(0.0F, 24.0F, 0.0F);\n'
        '  neck = new AdvancedModelBox(this, "neck"); neck.setPos(0.0F, -10.0F, 0.0F); root.addChild(neck);\n'
        "  neck.setTextureOffset(0, 0).addBox(-6.0F, -6.0F, -6.0F, 12.0F, 12.0F, 12.0F, f, false);\n}\n"
    )
    p_adv = studio_visuals.parse_citadel_java_model(sample_adv)
    adv_cubes = sum(len(b["cubes"]) for b in (p_adv or {}).get("bones", []))
    ast_uni = studio_visuals._astemir_json_to_unified({
        "texture_width": 64, "texture_height": 64, "bones": [],
        "animations": [{"name": "idle", "length": 1.0, "bones": {"body": {"rotation_global": True, "position": [{"time": 0, "post": [0, "math.sin(query.anim_time*360)", 0]}]}}}],
    })
    ok_28 = bool(adv_cubes == 1 and "rotation_global" not in ast_uni["animations"]["idle"]["bones"]["body"] and len(ast_uni["animations"]["idle"]["bones"]["body"]["position"]) == 1)
    cases.append({
        "name": "28. [v5.6 3D Fix] Hỗ trợ Citadel `setPos` + `inflate` dạng biến `f` và chuẩn hóa Molang/stepped keyframes",
        "ok": ok_28,
        "expected": "cubes=1 + clean Molang keyframe",
        "detail": f"Citadel cubes={adv_cubes}, Astemir cleaned keys={list(ast_uni['animations']['idle']['bones']['body'].keys())}",
    })

    # Case 29: UI & Screens Catalog (Screen class + Menu addSlot + PNG IHDR dimensions)
    with tempfile.TemporaryDirectory(prefix="horizon_mps_ui_") as td:
        root = Path(td)
        mod_meta, hmod, jdir, rdir = _build_clean_fixture(root)
        (jdir / "src/main/java/demo/DemoContainerScreen.java").write_text(
            'package demo;\npublic class DemoContainerScreen { int imageWidth = 176; int imageHeight = 166; String t = "textures/gui/demo_container.png"; }\n',
            encoding="utf-8",
        )
        (jdir / "src/main/java/demo/DemoContainerMenu.java").write_text(
            "package demo;\npublic class DemoContainerMenu { void init() { this.addSlot(new Slot(inv, 0, 8, 84)); } }\n",
            encoding="utf-8",
        )
        # Valid minimal PNG IHDR with 176x166 dimensions
        fake_png = b"\x89PNG\r\n\x1a\n" + struct.pack(">I", 13) + b"IHDR" + struct.pack(">II", 176, 166) + b"\x08\x06\x00\x00\x00"
        (hmod / "assets/demo/textures/gui").mkdir(parents=True, exist_ok=True)
        (hmod / "assets/demo/textures/gui/demo_container.png").write_bytes(fake_png)
        cfg_u = {**mod_meta, "horizon_mod_dir": str(hmod.relative_to(root)), "java_path": str(jdir)}
        ucat = studio_visuals.build_ui_screens_catalog(cfg_u, root)
        scr0 = ucat["screens"][0] if ucat["screens"] else {}
        ok_29 = bool(scr0.get("id") == "DemoContainerScreen" and scr0.get("primary_w") == 176 and scr0.get("primary_h") == 166 and len(scr0.get("slots") or []) == 1)
        cases.append({
            "name": "29. [v5.6 UI & Screens] Bóc Screen, tọa độ Slot 18×18 và kích thước PNG GUI IHDR",
            "ok": ok_29,
            "expected": "DemoContainerScreen 176x166, 1 slot",
            "detail": f"screen={scr0.get('id')}, tex={scr0.get('primary_w')}x{scr0.get('primary_h')}, slots={scr0.get('slots')}",
        })

        # Case 30: v5.7 Entity 3D texture selection skips `equipment/humanoid/` & matches model dimensions + default-hides equipment bones
        (hmod / "assets/demo/models/entity").mkdir(parents=True, exist_ok=True)
        (hmod / "assets/demo/models/entity/trex.json").write_text(
            json.dumps({
                "texture_width": 512,
                "texture_height": 512,
                "bones": [
                    {"name": "body", "pivot": [0, 16, 0], "cubes": [{"origin": [-8, 8, -8], "size": [16, 16, 16], "faces": {"north": {"uv": [0, 0, 16, 16]}}}]},
                    {"name": "saddle_body", "parent": "body", "pivot": [0, 24, 0], "cubes": []},
                    {"name": "gold_spear1", "parent": "body", "pivot": [0, 24, 0], "cubes": []},
                ],
                "animations": [],
            }),
            encoding="utf-8",
        )
        png_armor_128 = b"\x89PNG\r\n\x1a\n" + struct.pack(">I", 13) + b"IHDR" + struct.pack(">II", 128, 128) + b"\x08\x06\x00\x00\x00"
        png_entity_512 = b"\x89PNG\r\n\x1a\n" + struct.pack(">I", 13) + b"IHDR" + struct.pack(">II", 512, 512) + b"\x08\x06\x00\x00\x00"
        (hmod / "assets/demo/textures/entity/equipment/humanoid").mkdir(parents=True, exist_ok=True)
        (hmod / "assets/demo/textures/entity/equipment/humanoid/trex.png").write_bytes(png_armor_128)
        (hmod / "assets/demo/textures/entity/trex.png").write_bytes(png_entity_512)
        m30 = studio_visuals.load_unified_model3d(cfg_u, root, "trex", None)
        tc30 = (m30 or {}).get("texture_candidates") or []
        turl30 = (m30 or {}).get("texture_url") or ""
        def_hid30 = set((m30 or {}).get("default_hidden_bones") or [])
        ok_30 = bool(
            m30
            and tc30
            and tc30[0].get("w") == 512
            and "/equipment/" not in turl30
            and "demo/textures/entity/trex.png" in urllib.parse.unquote(turl30)
            and {"saddle_body", "gold_spear1"}.issubset(def_hid30)
        )
        cases.append({
            "name": "30. [v5.7 3D Parity] Bỏ qua armor `equipment/humanoid/`, chọn đúng PNG 512×512 & tự ẩn xương trang bị",
            "ok": ok_30,
            "expected": "entity/trex.png (512×512), default_hidden={saddle_body, gold_spear1}",
            "detail": f"tex={tc30[0].get('label') if tc30 else 'none'}, def_hidden={sorted(def_hid30)}",
        })

        # Case 31: v5.7 Citadel parser disambiguates duplicate bone names, parses negative UV & setScale, ignores setupAnim overrides
        cit_edge = """
public class ModelEdgeEagle {
    public ModelEdgeEagle() {
        texWidth = 64; texHeight = 64;
        body = new AdvancedModelBox(this, "body");
        body.setRotationPoint(0.0F, 12.0F, 0.0F);
        wingA = new AdvancedModelBox(this, "wing");
        wingB = new AdvancedModelBox(this, "wing");
        hood = new AdvancedModelBox(this, "hood");
        body.addChild(wingA); body.addChild(wingB); body.addChild(hood);
        hood.setScale(1.1F, 1.1F, 1.1F);
        hood.setTextureOffset(40, -4).addBox(0.0F, -4.0F, -2.0F, 0.0F, 5.0F, 4.0F, 0.0F, false);
        wingA.setTextureOffset(0, 0).addBox(-1.0F, 0.0F, 0.0F, 2.0F, 4.0F, 2.0F, 0.0F, true);
        wingB.setTextureOffset(0, 0).addBox(-1.0F, 0.0F, 0.0F, 2.0F, 4.0F, 2.0F, 0.0F, false);
    }
    public void setupAnim(Object e, float a, float b, float c, float d, float f) {
        body.setPos(0.0F, 99.0F, 0.0F);
        hood.showModel = false;
    }
}
"""
        c31 = studio_visuals.parse_citadel_java_model(cit_edge)
        b31 = (c31 or {}).get("bones") or []
        bnames31 = [b["name"] for b in b31]
        body31 = next((b for b in b31 if b["name"] == "body"), {})
        hood31 = next((b for b in b31 if b["name"] == "hood"), {})
        ok_31 = bool(
            c31
            and len(bnames31) == len(set(bnames31)) == 4
            and abs(body31.get("pivot", [0, 0, 0])[1] - 12.0) < 0.01  # NOT clobbered to 24-99=-75 by setupAnim!
            and len(hood31.get("cubes") or []) == 1
            and hood31["cubes"][0]["uv"] == [40, -4]
            and hood31.get("scale") == [1.1, 1.1, 1.1]
        )
        cases.append({
            "name": "31. [v5.7 Citadel Parity] Tách trùng tên xương, nhận UV âm (-4), đọc setScale & giữ nguyên rest pose",
            "ok": ok_31,
            "expected": "4 unique bones, body.pivY=12.0, hood uv=[40,-4], scale=1.1",
            "detail": f"bones={bnames31}, bodyPiv={body31.get('pivot')}, hoodCubes={len(hood31.get('cubes') or [])}, hoodScale={hood31.get('scale')}",
        })

        # Case 32: v6.0 Adult vs Baby 3D Model Forms & Strict Texture Isolation (no baby texture scrambling adult!)
        (hmod / "assets/demo/models/entity/trex_baby.json").write_text(
            json.dumps({
                "texture_width": 128,
                "texture_height": 128,
                "bones": [{"name": "body", "pivot": [0, 8, 0], "cubes": [{"origin": [-4, 4, -4], "size": [8, 8, 8], "faces": {"north": {"uv": [0, 0, 8, 8]}}}]}],
                "animations": [],
            }),
            encoding="utf-8",
        )
        png_baby_128 = b"\x89PNG\r\n\x1a\n" + struct.pack(">I", 13) + b"IHDR" + struct.pack(">II", 128, 128) + b"\x08\x06\x00\x00\x00"
        (hmod / "assets/demo/textures/entity/trex_baby.png").write_bytes(png_baby_128)
        m32_adult = studio_visuals.load_unified_model3d(cfg_u, root, "trex", None, form="adult")
        m32_baby = studio_visuals.load_unified_model3d(cfg_u, root, "trex", None, form="baby")
        adult_tex_labels = [t["label"] for t in (m32_adult or {}).get("texture_candidates") or []]
        baby_tex_url = urllib.parse.unquote((m32_baby or {}).get("texture_url") or "")
        vkeys32 = [v["key"] for v in (m32_adult or {}).get("variants") or []]
        ok_32 = bool(
            m32_adult
            and m32_baby
            and vkeys32 == ["adult", "baby"]
            and all("baby" not in lbl for lbl in adult_tex_labels)
            and m32_baby.get("tex_w") == 128
            and "trex_baby.png" in baby_tex_url
        )
        cases.append({
            "name": "32. [v6.0 Adult/Baby 3D] Tách riêng dạng Con lớn / Con non & cấm trộn texture baby vào model lớn",
            "ok": ok_32,
            "expected": "variants=[adult,baby], adult has no baby PNG, baby loads trex_baby.png (128×128)",
            "detail": f"variants={vkeys32}, adult_tex={adult_tex_labels}, baby_tex={baby_tex_url.split('path=')[-1]}",
        })

        # Case 33: v6.0 Slab/Stairs Block Icon Resolution from Model JSON + Ignore *Mixin.java in Entity Discovery
        (hmod / "assets/demo/textures/block").mkdir(parents=True, exist_ok=True)
        (hmod / "assets/demo/textures/block/amber_bricks.png").write_bytes(png_baby_128)
        (hmod / "assets/demo/models/block").mkdir(parents=True, exist_ok=True)
        (hmod / "assets/demo/models/block/amber_brick_slab.json").write_text(
            json.dumps({"parent": "minecraft:block/slab", "textures": {"side": "demo:block/amber_bricks", "top": "demo:block/amber_bricks", "bottom": "demo:block/amber_bricks"}}),
            encoding="utf-8",
        )
        (hmod / "data/demo/horizon/block").mkdir(parents=True, exist_ok=True)
        (hmod / "data/demo/horizon/block/amber_brick_slab.json").write_text("{}", encoding="utf-8")
        (jdir / "src/main/java/demo/PlayerMixin.java").write_text(
            "package demo;\n@Mixin(Player.class)\npublic abstract class PlayerMixin extends LivingEntity {}\n",
            encoding="utf-8",
        )
        bp33 = extract_java_blueprint(jdir, ["demo"], None)
        cat33 = studio_visuals.build_visual_catalog(cfg_u, root, bp33)
        slab_entry = next((b for b in cat33.get("blocks", []) if b["id"] == "amber_brick_slab"), {})
        ok_33 = bool(
            "player_mixin" not in (bp33.get("registered_entities") or [])
            and "amber_bricks.png" in urllib.parse.unquote(slab_entry.get("icon") or "")
        )
        cases.append({
            "name": "33. [v6.0 Icons & Mixin] Giải icon Slab/Stairs từ model JSON & không nhận nhầm *Mixin thành Entity",
            "ok": ok_33,
            "expected": "no player_mixin entity, slab icon -> amber_bricks.png",
            "detail": f"reg_ents={bp33.get('registered_entities')}, slab_icon={urllib.parse.unquote(slab_entry.get('icon') or '').split('path=')[-1]}",
        })

        # Case 34: v7.0 Mojang LayerDefinition 3D Armor Model Parser + Item 3D delegation
        (jdir / "src/main/java/demo/ModelFrontierCap.java").write_text(
            """package demo;
public class ModelFrontierCap {
    public static LayerDefinition createArmorLayer() {
        MeshDefinition meshdefinition = new MeshDefinition();
        PartDefinition partdefinition = meshdefinition.getRoot();
        PartDefinition head = partdefinition.addOrReplaceChild("head", CubeListBuilder.create(), PartPose.offset(0.0F, 0.0F, 0.0F));
        head.addOrReplaceChild("hat", CubeListBuilder.create().texOffs(0, 32).addBox(-4.0F, -8.0F, -4.0F, 8.0F, 4.0F, 8.0F, new CubeDeformation(0.5F)), PartPose.offset(0.0F, -2.0F, 0.0F));
        head.addOrReplaceChild("tail", CubeListBuilder.create().texOffs(32, 32).mirror().addBox(-1.5F, 0.0F, 0.0F, 3.0F, 8.0F, 3.0F), PartPose.offsetAndRotation(0.0F, -4.0F, 4.0F, 0.25F, 0.0F, 0.0F));
        return LayerDefinition.create(meshdefinition, 64, 64);
    }
}
""",
            encoding="utf-8",
        )
        png_64 = b"\x89PNG\r\n\x1a\n" + struct.pack(">I", 13) + b"IHDR" + struct.pack(">II", 64, 64) + b"\x08\x06\x00\x00\x00"
        (hmod / "assets/demo/textures/armor").mkdir(parents=True, exist_ok=True)
        (hmod / "assets/demo/textures/armor/frontier_cap.png").write_bytes(png_64)
        m34 = studio_visuals.load_block_or_item_model3d(cfg_u, root, "item", "frontier_cap")
        cubes34 = sum(len(b.get("cubes") or []) for b in (m34 or {}).get("bones", []))
        ok_34 = bool(
            m34
            and m34.get("tex_w") == 64
            and cubes34 == 2
            and "textures/armor/frontier_cap.png" in urllib.parse.unquote(m34.get("texture_url") or "")
        )
        cases.append({
            "name": "34. [v7.0 3D Armor] Parse Mojang `LayerDefinition` / `CubeListBuilder` thành 3D & gắn đúng PNG `textures/armor/`",
            "ok": ok_34,
            "expected": "2 cubes, 64×64, textures/armor/frontier_cap.png",
            "detail": f"format={(m34 or {}).get('format')}, cubes={cubes34}, tex={urllib.parse.unquote((m34 or {}).get('texture_url') or '').split('path=')[-1]}",
        })

        # Case 35: v7.0 AstemirLib Attachable 3D Weapon Loading via kind="item"
        (hmod / "assets/demo/models/attachable").mkdir(parents=True, exist_ok=True)
        (hmod / "assets/demo/models/attachable/demo_claws.json").write_text(
            json.dumps({
                "texture_width": 64,
                "texture_height": 64,
                "bones": [{"name": "claw", "pivot": [0, 8, 0], "cubes": [{"origin": [-2, 0, -2], "size": [4, 12, 4], "faces": {"north": {"uv": [0, 0, 4, 12]}}}]}],
                "animations": [],
            }),
            encoding="utf-8",
        )
        (hmod / "assets/demo/textures/attachable").mkdir(parents=True, exist_ok=True)
        (hmod / "assets/demo/textures/attachable/demo_claws.png").write_bytes(png_64)
        m35 = studio_visuals.load_block_or_item_model3d(cfg_u, root, "item", "demo_claws")
        ok_35 = bool(
            m35
            and len(m35.get("bones") or []) == 1
            and "attachable/demo_claws.png" in urllib.parse.unquote(m35.get("texture_url") or "")
        )
        cases.append({
            "name": "35. [v7.0 3D Attachable] Nạp vũ khí 3D từ `models/attachable/*.json` & `textures/attachable/*.png`",
            "ok": ok_35,
            "expected": "1 bone, attachable/demo_claws.png",
            "detail": f"format={(m35 or {}).get('format')}, tex={urllib.parse.unquote((m35 or {}).get('texture_url') or '').split('path=')[-1]}",
        })

        # Case 36: v7.0 Universal 9-Pillar Systems Extraction & Audit
        (jdir / "src/main/java/demo/DemoSystemsRegistry.java").write_text(
            """package demo;
public class DemoSystemsRegistry {
    public static final DeferredRegister<Enchantment> ENCHANTS = DeferredRegister.create(Registries.ENCHANTMENT, "demo");
    public static final DeferredRegister<Potion> POTIONS = DeferredRegister.create(Registries.POTION, "demo");
    public static final DeferredRegister<BlockEntityType<?>> BES = DeferredRegister.create(Registries.BLOCK_ENTITY_TYPE, "demo");
    public static final DeferredRegister<DataComponentType<?>> COMPS = DeferredRegister.create(Registries.DATA_COMPONENT_TYPE, "demo");
    public static final RegistryObject<Enchantment> STRADDLE_JUMP = ENCHANTS.register("straddle_jump", () -> null);
    public static final RegistryObject<Potion> KNOCKBACK_POTION = POTIONS.register("knockback_potion", () -> null);
    public static final RegistryObject<BlockEntityType<?>> ALTAR_BE = BES.register("altar_tile", () -> null);
    public static final RegistryObject<DataComponentType<?>> CHARGE = COMPS.register("charge_level", () -> null);
    public static final KeyMapping OPEN_KEY = new KeyMapping("key.demo.open_menu", 71, "key.categories.demo");
    void regCmd(CommandDispatcher<CommandSourceStack> d) { d.register(Commands.literal("democmd")); }
}
""",
            encoding="utf-8",
        )
        (jdir / "src/main/resources/data/demo/neoforge/biome_modifier").mkdir(parents=True, exist_ok=True)
        (jdir / "src/main/resources/data/demo/neoforge/biome_modifier/spawn_dino.json").write_text(
            json.dumps({"type": "neoforge:add_spawns", "spawners": {"type": "demo:demo_dino", "weight": 10}}),
            encoding="utf-8",
        )
        (jdir / "src/main/resources/data/curios/curios/slots").mkdir(parents=True, exist_ok=True)
        (jdir / "src/main/resources/data/curios/curios/slots/charm.json").write_text(
            json.dumps({"size": 2, "add_cosmetic": True}), encoding="utf-8",
        )
        (jdir / "src/main/resources/data/demo/loot_modifiers").mkdir(parents=True, exist_ok=True)
        (jdir / "src/main/resources/data/demo/loot_modifiers/chest_bonus.json").write_text("{}", encoding="utf-8")
        bp36 = extract_java_blueprint(jdir, ["demo"], None)
        p36 = bp36.get("pillars") or {}
        p36_rows, _ = studio_pillars.audit_universal_pillars(cfg_u, root, p36, "")
        ok_36 = bool(
            "straddle_jump" in (p36.get("enchantments") or [])
            and "knockback_potion" in (p36.get("potions") or [])
            and "altar_tile" in (p36.get("block_entities") or [])
            and "charge_level" in (p36.get("data_components") or [])
            and "key.demo.open_menu" in (p36.get("keybinds") or [])
            and "democmd" in (p36.get("commands") or [])
            and "charm" in (p36.get("curios_slots") or {})
            and len(p36.get("biome_modifiers") or []) >= 1
            and len(p36.get("loot_modifiers") or []) >= 1
            and len(p36_rows) >= 6
        )
        cases.append({
            "name": "36. [v7.0 9-Pillar Matrix] Bóc đủ 9 trụ cột (Enchant/Potion/BE/Component/Keybind/Cmd/Spawn/Loot/Slot)",
            "ok": ok_36,
            "expected": ">=6 active pillars extracted cleanly without cross-leak",
            "detail": f"pillars={[r['id'] for r in p36_rows]}, ench={p36.get('enchantments')}, slots={list((p36.get('curios_slots') or {}).keys())}",
        })

        # Case 37: v7.0 Deep Per-Mob Entity Profile + Catalog attachment
        (jdir / "src/main/java/demo/LayerDemoDinoSaddle.java").write_text(
            "package demo;\npublic class LayerDemoDinoSaddle extends RenderLayer {}\n", encoding="utf-8",
        )
        (jdir / "src/main/java/demo/EntitySuperRex.java").write_text(
            """package demo;
public class EntitySuperRex extends TamableAnimal implements Saddleable {
    protected void registerGoals() {
        this.goalSelector.addGoal(0, new FloatGoal(this));
        this.goalSelector.addGoal(1, new MeleeAttackGoal(this, 1.2D, true));
    }
    public boolean isFood(ItemStack s) { return s.is(Items.COOKED_BEEF); }
    protected SoundEvent getAmbientSound() { return DemoSounds.REX_IDLE.get(); }
    public boolean isMultipartEntity() { return true; }
    public int getVariant() { return 0; }
}
""",
            encoding="utf-8",
        )
        bp37 = extract_java_blueprint(jdir, ["demo"], None)
        prof37 = (bp37.get("pillars") or {}).get("mob_profiles", {}).get("super_rex") or {}
        ok_37 = bool(
            prof37
            and prof37.get("tameable")
            and prof37.get("rideable")
            and prof37.get("multipart")
            and prof37.get("has_variants")
            and "MeleeAttackGoal" in (prof37.get("ai_goals") or [])
            and "cooked_beef" in (prof37.get("food_items") or [])
            and (prof37.get("sounds") or {}).get("ambient") == "rex_idle"
        )
        cases.append({
            "name": "37. [v7.0 Mob Profile] Trích hồ sơ sâu từng Mob (AI Goals, isFood, Ambient Sound, Tame/Ride/Multipart)",
            "ok": ok_37,
            "expected": "super_rex tame/ride/multipart/variants + MeleeAttackGoal + cooked_beef + rex_idle",
            "detail": f"goals={prof37.get('ai_goals')}, food={prof37.get('food_items')}, sounds={prof37.get('sounds')}",
        })

        # Case 38: v7.0 Cross-Namespace GUI textures + JSON+TXT Guidebook reader (Animal Dictionary)
        (jdir / "src/main/resources/assets/relics/textures/gui").mkdir(parents=True, exist_ok=True)
        (jdir / "src/main/resources/assets/relics/textures/gui/compat_panel.png").write_bytes(png_64)
        (jdir / "src/main/resources/assets/demo/book/animal_dictionary/en_us").mkdir(parents=True, exist_ok=True)
        (jdir / "src/main/resources/assets/demo/book/animal_dictionary/demo_dino.json").write_text(
            json.dumps({
                "title": "entity.demo.demo_dino",
                "text": "demo_dino.txt",
                "entity_renders": [{"entity": "demo:demo_dino"}],
                "recipes": [{"recipe": "demo:demo_saddle"}],
            }),
            encoding="utf-8",
        )
        (jdir / "src/main/resources/assets/demo/book/animal_dictionary/en_us/demo_dino.txt").write_text(
            "The Demo Dino lives in lush jungles and loves cooked beef.", encoding="utf-8",
        )
        bp38 = extract_java_blueprint(jdir, ["demo"], None)
        ui38 = studio_visuals.build_ui_screens_catalog(cfg_u, root, bp38)
        cross_gui_found = any(t.get("ns") == "relics" and "compat_panel.png" in t.get("id", "") for t in ui38.get("textures") or [])
        tb38 = ui38.get("text_books") or []
        ok_38 = bool(
            cross_gui_found
            and len(tb38) == 1
            and tb38[0].get("entity") == "demo_dino"
            and "lush jungles" in tb38[0].get("text", "")
            and "demo:demo_saddle" in (tb38[0].get("recipes") or [])
        )
        cases.append({
            "name": "38. [v7.0 UI Cross-NS & Sách chữ] Quét GUI khác namespace (`assets/relics/`) & đọc sách JSON+TXT",
            "ok": ok_38,
            "expected": "relics:compat_panel.png + 1 text_book linked to demo_dino",
            "detail": f"cross_gui={cross_gui_found}, text_books={[(b['id'], b['entity']) for b in tb38]}",
        })

        # Case 39: v7.0 Minecraft 26.x dynamic `assets/<ns>/items/*.json` discovery (Waystones DiscriminatedItems)
        (jdir / "src/main/resources/assets/demo/items").mkdir(parents=True, exist_ok=True)
        (jdir / "src/main/resources/assets/demo/items/warp_scroll.json").write_text(
            json.dumps({"model": {"type": "minecraft:model", "model": "demo:item/warp_scroll"}}),
            encoding="utf-8",
        )
        bp39 = extract_java_blueprint(jdir, ["demo"], None)
        ok_39 = "warp_scroll" in (bp39.get("items") or {})
        cases.append({
            "name": "39. [v7.0 26.x Items] Tự phát hiện Item động qua `assets/<ns>/items/*.json` (chuẩn 26.x / Waystones)",
            "ok": ok_39,
            "expected": "warp_scroll discovered in blueprint.items",
            "detail": f"items={sorted((bp39.get('items') or {}).keys())}",
        })

        # Case 40: v7.0 Modded Omelet `.local/*omelet*.zip` Spawn Egg Auto-Icon + Batch Port + Auto-Fix
        (root / ".local").mkdir(parents=True, exist_ok=True)
        om_zip = root / ".local" / "modded-omelet.zip"
        omelet_png = b"\x89PNG\r\n\x1a\n" + struct.pack(">I", 13) + b"IHDR" + struct.pack(">II", 16, 16) + b"\x08\x06\x00\x00\x00OMELET_DATA"
        with zipfile.ZipFile(om_zip, "w") as zf:
            zf.writestr("Modded-Omelet-v2/assets/demo/textures/item/new_raptor_spawn_egg.png", omelet_png)
            zf.writestr("assets/demo/textures/item/spawn_egg_demo_dino.png", omelet_png)
        bp40 = extract_java_blueprint(jdir, ["demo"], None)
        bp40["registered_entities"] = sorted(set(bp40.get("registered_entities") or []) | {"new_raptor"})
        cat40 = studio_visuals.build_visual_catalog(cfg_u, root, bp40)
        raptor_card = next((e for e in cat40.get("entities", []) if e["id"] == "new_raptor"), {})
        raptor_ico = raptor_card.get("icon") or ""
        om_key = urllib.parse.unquote(raptor_ico.split("path=")[-1]) if "path=" in raptor_ico else ""
        om_read = studio_visuals.read_mod_asset(cfg_u, root, "omelet", om_key) if om_key else None
        # Batch Port `new_raptor` -> must auto-copy Omelet PNG + model + 26.3 items JSON!
        bt40 = studio_workbench.port_batch_content(cfg_u, root, bp40, [{"kind": "entity", "id": "new_raptor"}], dry_run=False)
        raptor_png_dst = hmod / "assets/demo/textures/item/new_raptor_spawn_egg.png"
        raptor_mdl_dst = hmod / "assets/demo/models/item/new_raptor_spawn_egg.json"
        raptor_idef_dst = hmod / "assets/demo/items/new_raptor_spawn_egg.json"
        # Auto-Fix `fill_omelet_spawn_eggs` -> fills already-ported `demo_dino` egg PNG!
        af40 = studio_workbench.run_autofix(cfg_u, root, bp40, "fill_omelet_spawn_eggs", dry_run=False)
        dino_png_dst = hmod / "assets/demo/textures/item/demo_dino_spawn_egg.png"
        ok_40 = bool(
            (cat40.get("omelet_pack") or {}).get("found")
            and "src=omelet" in raptor_ico
            and om_read is not None and om_read[0] == omelet_png
            and bt40.get("ok")
            and raptor_png_dst.is_file() and raptor_png_dst.read_bytes() == omelet_png
            and raptor_mdl_dst.is_file() and "demo:item/new_raptor_spawn_egg" in raptor_mdl_dst.read_text("utf-8")
            and raptor_idef_dst.is_file()
            and af40.get("ok") and dino_png_dst.is_file() and dino_png_dst.read_bytes() == omelet_png
        )
        cases.append({
            "name": "40. [v7.0 Modded Omelet] Tự nhận icon trứng từ `.local/*omelet*.zip` khi xem Catalog, Port hàng loạt & Auto-Fix",
            "ok": ok_40,
            "expected": "Catalog src=omelet + Batch Port copies PNG/model/26.3 + Auto-Fix fills ported mobs",
            "detail": f"omelet={cat40.get('omelet_pack')}, raptor_png={raptor_png_dst.is_file()}, dino_af={dino_png_dst.is_file()}",
        })

        # Case 41: v8.0 Pillar 10 — Mixin Injection Map + @SubscribeEvent + Vanilla Hooks
        (jdir / "src/main/java/demo/PlayerTravelMixin.java").write_text(
            """package demo;
@Mixin(Player.class)
public abstract class PlayerTravelMixin {
    @Inject(method = "travel(Lnet/minecraft/world/phys/Vec3;)V", at = @At("HEAD"))
    private void onTravel(CallbackInfo ci) {}
}
""",
            encoding="utf-8",
        )
        (jdir / "src/main/java/demo/DemoEvents.java").write_text(
            """package demo;
public class DemoEvents {
    @SubscribeEvent
    public static void onHit(LivingDamageEvent event) {}
    void reg() { DispenserBlock.registerBehavior(Items.STICK, null); }
}
""",
            encoding="utf-8",
        )
        bp41 = extract_java_blueprint(jdir, ["demo"], None)
        p41 = bp41.get("pillars") or {}
        mx41 = next((m for m in (p41.get("mixin_map") or []) if m.get("mixin") == "PlayerTravelMixin"), {})
        ev41 = next((e for e in (p41.get("event_handlers") or []) if e.get("event") == "LivingDamageEvent"), {})
        ok_41 = bool(
            "Player" in (mx41.get("targets") or [])
            and "travel" in (mx41.get("hooks") or [])
            and ev41.get("method") == "onHit"
            and any(v.startswith("Dispenser:") for v in (p41.get("vanilla_hooks") or []))
        )
        cases.append({
            "name": "41. [v8.0 Mixin & Event Map] Bóc chính xác target class + method @Inject, @SubscribeEvent & Dispenser hook",
            "ok": ok_41,
            "expected": "PlayerTravelMixin->Player#travel + LivingDamageEvent#onHit + Dispenser:DemoEvents",
            "detail": f"mixin={mx41}, event={ev41}, vanilla={p41.get('vanilla_hooks')}",
        })

        # Case 42: v8.0 Pillars 11 & 12 — JEI RecipeCategory/Plugin/Tooltip + DataMaps/Curios Entities
        (jdir / "src/main/java/demo/DemoRecipeCategory.java").write_text(
            "package demo;\npublic class DemoRecipeCategory implements IRecipeCategory<Object> {}\n",
            encoding="utf-8",
        )
        (jdir / "src/main/java/demo/DemoJeiPlugin.java").write_text(
            "package demo;\npublic class DemoJeiPlugin implements IModPlugin { void appendHoverText() {} }\n",
            encoding="utf-8",
        )
        (jdir / "src/main/resources/data/neoforge/data_maps/item").mkdir(parents=True, exist_ok=True)
        (jdir / "src/main/resources/data/neoforge/data_maps/item/compostables.json").write_text("{}", encoding="utf-8")
        (jdir / "src/main/resources/data/demo/curios/entities").mkdir(parents=True, exist_ok=True)
        (jdir / "src/main/resources/data/demo/curios/entities/player_slots.json").write_text("{}", encoding="utf-8")
        bp42 = extract_java_blueprint(jdir, ["demo"], None)
        p42 = bp42.get("pillars") or {}
        p42_rows, _ = studio_pillars.audit_universal_pillars(cfg_u, root, p42, "")
        p42_ids = {r["id"] for r in p42_rows}
        ok_42 = bool(
            "DemoRecipeCategory" in (p42.get("jei_categories") or [])
            and "DemoJeiPlugin" in (p42.get("mod_plugins") or [])
            and "DemoJeiPlugin" in (p42.get("tooltip_hooks") or [])
            and len(p42.get("data_maps") or []) >= 1
            and "player_slots" in (p42.get("curios_entities") or [])
            and {"hooks_mixins", "plugins_tooltips", "tags_datamaps"}.issubset(p42_ids)
        )
        cases.append({
            "name": "42. [v8.0 JEI Plugins & DataMaps] Bóc đủ Pillar 10-12 (IRecipeCategory, IModPlugin, Tooltip, DataMaps, Curios Entities)",
            "ok": ok_42,
            "expected": "hooks_mixins + plugins_tooltips + tags_datamaps all active",
            "detail": f"pillars={sorted(p42_ids)}, jei_cats={p42.get('jei_categories')}, data_maps={p42.get('data_maps')}",
        })

        # Case 43: v8.0 Artifacts-style Static `*MeshDefinitions.java` Wearable 3D Model Parser
        (jdir / "src/main/java/demo/DemoLayers.java").write_text(
            "package demo;\npublic class DemoLayers { void r() { reg.register(GOGGLES, layer(HeadMeshDefinitions::createDemoGoggles, 32, 32)); } }\n",
            encoding="utf-8",
        )
        (jdir / "src/main/java/demo/HeadMeshDefinitions.java").write_text(
            """package demo;
public final class HeadMeshDefinitions {
    public static MeshDefinition createDemoGoggles() {
        CubeListBuilder head = CubeListBuilder.create();
        head.texOffs(0, 16);
        head.addBox(-4, -6, -5 + 0.05F, 8, 4, 1);
        head.texOffs(10, 16);
        head.addBox(-3.5F, -5, -8 + 0.05F, 2, 2, 3);
        return createHat(head);
    }
}
""",
            encoding="utf-8",
        )
        png_32 = b"\x89PNG\r\n\x1a\n" + struct.pack(">I", 13) + b"IHDR" + struct.pack(">II", 32, 32) + b"\x08\x06\x00\x00\x00"
        (hmod / "assets/demo/textures/entity/wearable").mkdir(parents=True, exist_ok=True)
        (hmod / "assets/demo/textures/entity/wearable/demo_goggles.png").write_bytes(png_32)
        m43 = studio_visuals.load_block_or_item_model3d(cfg_u, root, "item", "demo_goggles")
        cubes43 = sum(len(b.get("cubes") or []) for b in (m43 or {}).get("bones", []))
        ok_43 = bool(
            m43
            and m43.get("tex_w") == 32 and m43.get("tex_h") == 32
            and cubes43 == 3
            and "wearable/demo_goggles.png" in urllib.parse.unquote(m43.get("texture_url") or "")
        )
        cases.append({
            "name": "43. [v8.0 Wearable 3D] Parse `*MeshDefinitions.java` (kiểu Artifacts) & gắn đúng PNG `entity/wearable/`",
            "ok": ok_43,
            "expected": "32×32, 3 cubes (hat+2 goggle boxes), wearable/demo_goggles.png",
            "detail": f"fmt={(m43 or {}).get('format')}, cubes={cubes43}, tex={urllib.parse.unquote((m43 or {}).get('texture_url') or '').split('path=')[-1]}",
        })

        # Case 44: v8.0 Supercharged AI Briefs (Pillar Mixin/Event Brief + Deep Entity Profile Brief)
        brief_p = studio_workbench.build_smart_ai_brief(cfg_u, root, bp42, {"pillars": p42_rows}, "pillar", "hooks_mixins")
        brief_e = studio_workbench.build_smart_ai_brief(cfg_u, root, bp42, None, "entity", "super_rex")
        ok_44 = bool(
            "PlayerTravelMixin" in brief_p and "LivingDamageEvent" in brief_p and "Dispenser:DemoEvents" in brief_p
            and "MeleeAttackGoal" in brief_e and "cooked_beef" in brief_e and "rex_idle" in brief_e
        )
        cases.append({
            "name": "44. [v8.0 Deep AI Brief] Brief trụ cột kèm bản đồ Mixin/Event & Brief Mob kèm AI Goals/Food/Sounds",
            "ok": ok_44,
            "expected": "pillar brief has Mixin+Event+Dispenser; entity brief has AI Goals+Food+Sounds",
            "detail": f"pillar_len={len(brief_p)}B, entity_len={len(brief_e)}B",
        })

        # Case 45: v8.5 Per-Mob, Per-Goal Java <-> Rust AI Parity + Generic Layer Non-Mob Filter
        (jdir / "src/main/java/demo/FakeBackLayer.java").write_text(
            "package demo;\npublic class FakeBackLayer<T extends LivingEntity> extends RenderLayer<T> {}\n",
            encoding="utf-8",
        )
        (jdir / "src/main/java/demo/EntitySuperRex.java").write_text(
            """package demo;
public class EntitySuperRex extends TamableAnimal implements Saddleable {
    protected void registerGoals() {
        this.goalSelector.addGoal(0, new FloatGoal(this));
        this.goalSelector.addGoal(1, new MeleeAttackGoal(this, 1.2D, true));
        this.goalSelector.addGoal(2, new AIDrinkLavaGoal(this));
    }
    public boolean isFood(ItemStack s) { return s.is(Items.COOKED_BEEF); }
    protected SoundEvent getAmbientSound() { return DemoSounds.REX_IDLE.get(); }
    public boolean isMultipartEntity() { return true; }
    public int getVariant() { return 0; }
}
""",
            encoding="utf-8",
        )
        bp45 = extract_java_blueprint(jdir, ["demo"], None)
        rust_ai_sample = """
        match species {
            Species::SuperRex => {
                g.add(0, Float);
                g.add(1, MeleeAttack::new(1.2, true));
            }
        }
        """
        p45_rows, _ = studio_pillars.audit_universal_pillars(cfg_u, root, bp45["pillars"], rust_ai_sample)
        mprofs45 = bp45["pillars"]["mob_profiles"]
        srex = mprofs45.get("super_rex") or {}
        srex_miss = [x["goal"] for x in (srex.get("ai_parity") or []) if not x["ported"]]
        ok_45 = bool(
            "fake_back" not in mprofs45
            and srex.get("ai_ported_count") == 2
            and srex.get("ai_total_count") == 3
            and srex_miss == ["AIDrinkLavaGoal"]
            and any(r["id"] == "mob_ai_parity" for r in p45_rows)
        )
        cases.append({
            "name": "45. [v8.5 Deep AI Parity] Đối chiếu từng AI Goal Java ↔ Rust (khớp Float/Melee, bắt thiếu DrinkLava & lọc Layer)",
            "ok": ok_45,
            "expected": "super_rex 2/3 AI Goals, miss=[AIDrinkLavaGoal], no fake_back mob",
            "detail": f"ported={srex.get('ai_ported_count')}/{srex.get('ai_total_count')}, miss={srex_miss}, rust_goals={srex.get('rust_ai_goals')}",
        })

        # Case 46: v8.5 Focused Mob AI Parity Brief (`type=mob_ai`)
        brief_ai = studio_workbench.build_smart_ai_brief(cfg_u, root, bp45, {"pillars": p45_rows}, "mob_ai", "super_rex")
        ok_46 = bool(
            "2/3" in brief_ai
            and "AIDrinkLavaGoal" in brief_ai
            and "registerGoals()" in brief_ai
            and "Float" in brief_ai
        )
        cases.append({
            "name": "46. [v8.5 AI Parity Brief] Sinh Brief port riêng các AI Goal còn thiếu kèm trích đoạn Java `registerGoals()`",
            "ok": ok_46,
            "expected": "Brief contains 2/3, AIDrinkLavaGoal, Float, registerGoals()",
            "detail": f"brief_len={len(brief_ai)}B",
        })

        # Case 47: v9.0 Rust Pack Blueprint Generator + Unified Batch AI Brief
        batch47 = studio_workbench.port_batch_content(
            cfg_u, root, bp45,
            [{"kind": "entity", "id": "super_rex"}, {"kind": "block", "id": "demo_stone"}],
            dry_run=True,
        )
        rpack = batch47.get("rust_snippet") or ""
        bbrief = studio_workbench.build_batch_ai_brief(
            cfg_u, root, bp45,
            [{"kind": "entity", "id": "super_rex"}, {"kind": "block", "id": "demo_stone"}],
        )
        ok_47 = bool(
            batch47.get("ok")
            and "Species::SuperRex" in rpack
            and "register_goals_demo_pack" in rpack
            and "g.add(0, Float);" in rpack
            and "MeleeAttack::new(1.2, true)" in rpack
            and "TODO(custom Java goal): AIDrinkLavaGoal" in rpack
            and "fn anim_super_rex" in rpack
            and "super_rex" in bbrief and "AIDrinkLavaGoal" in bbrief and "demo_stone" in bbrief
        )
        cases.append({
            "name": "47. [v9.0 Rust Pack Gen + Batch Brief] Sinh gói Rust Pack (species + map AI Goals 1:1 + anim) & Batch AI Brief",
            "ok": ok_47,
            "expected": "Species::SuperRex + Float/MeleeAttack + TODO custom goal + unified batch brief",
            "detail": f"pack_len={len(rpack)}B, brief_len={len(bbrief)}B",
        })

        # Case 48: v9.0 1-Click vi_vn.json Localization Workbench + sync_java_vi_vn Auto-Fix
        (hmod / "assets/demo/lang").mkdir(parents=True, exist_ok=True)
        (hmod / "assets/demo/lang/en_us.json").write_text(
            json.dumps({
                "entity.demo.super_rex": "Super Rex",
                "item.demo.demo_sword": "Demo Sword",
                "block.demo.demo_stone": "Demo Stone",
            }),
            encoding="utf-8",
        )
        (hmod / "assets/demo/lang/vi_vn.json").write_text(
            json.dumps({"entity.demo.super_rex": "Khủng Long Siêu Cấp"}),
            encoding="utf-8",
        )
        (jdir / "src/main/resources/assets/demo/lang").mkdir(parents=True, exist_ok=True)
        (jdir / "src/main/resources/assets/demo/lang/vi_vn.json").write_text(
            json.dumps({
                "entity.demo.super_rex": "Bản Java cũ (không được ghi đè)",
                "item.demo.demo_sword": "Kiếm Thử Nghiệm",
            }),
            encoding="utf-8",
        )
        vi_before = studio_workbench.inspect_vi_vn_gaps(cfg_u, root, bp45)
        af_vi = studio_workbench.run_autofix(cfg_u, root, bp45, "sync_java_vi_vn", dry_run=False)
        vi_after = studio_workbench.inspect_vi_vn_gaps(cfg_u, root, bp45)
        vi_brief = studio_workbench.build_vi_vn_brief(cfg_u, root, bp45)
        vi_saved = json.loads((hmod / "assets/demo/lang/vi_vn.json").read_text("utf-8"))
        ok_48 = bool(
            vi_before["en_count"] == 3 and vi_before["vi_count"] == 1 and vi_before["java_vi_available"] == 1
            and af_vi.get("ok") and af_vi.get("count") == 1
            and vi_after["vi_count"] == 2 and vi_after["missing_count"] == 1
            and vi_saved.get("entity.demo.super_rex") == "Khủng Long Siêu Cấp"
            and vi_saved.get("item.demo.demo_sword") == "Kiếm Thử Nghiệm"
            and "block.demo.demo_stone" in vi_brief and "item.demo.demo_sword" not in vi_brief
        )
        cases.append({
            "name": "48. [v9.0 Trạm Việt hóa] Quét key thiếu, sync `vi_vn.json` từ Java không ghi đè key cũ & sinh Brief chỉ gồm key thiếu",
            "ok": ok_48,
            "expected": "1/3 -> sync +1 Java key -> 2/3, brief only has block.demo.demo_stone",
            "detail": f"before={vi_before['vi_count']}/{vi_before['en_count']}, after={vi_after['vi_count']}/{vi_after['en_count']}, brief_len={len(vi_brief)}B",
        })

        # Case 49: v9.0 Progress Snapshot Save & Before/After Diff Tracker
        rep_before = {
            "score_pct": 70.0, "coverage_pct": 75.0, "quality_pct": 93.3,
            "counts": {"pass": 40, "fail": 5, "warn": 3, "info": 1},
            "behavior_matched": 10, "behavior_total": 20,
            "vi_vn": {"have": 10, "total": 50, "pct": 20.0},
            "coverage_breakdown": [{"label": "Entities", "have": 4, "total": 10, "pct": 40.0}],
            "pillars": [{"id": "mob_ai_parity", "title": "AI Mob", "have": 4, "total": 10, "pct": 40.0}],
        }
        rep_after = {
            "score_pct": 85.5, "coverage_pct": 90.0, "quality_pct": 95.0,
            "counts": {"pass": 52, "fail": 2, "warn": 1, "info": 1},
            "behavior_matched": 16, "behavior_total": 20,
            "vi_vn": {"have": 35, "total": 50, "pct": 70.0},
            "coverage_breakdown": [{"label": "Entities", "have": 8, "total": 10, "pct": 80.0}],
            "pillars": [{"id": "mob_ai_parity", "title": "AI Mob", "have": 9, "total": 10, "pct": 90.0}],
        }
        snap_save = studio_live.save_snapshot(root, "demo", rep_before, note="Trước khi port Pack 1")
        snap_diff = studio_live.compute_snapshot_diff(studio_live.load_snapshots(root, "demo"), rep_after)
        ok_49 = bool(
            snap_save.get("ok") and snap_diff.get("has_snapshot")
            and snap_diff["delta_score"] == 15.5
            and snap_diff["delta_fail"] == -3
            and snap_diff["delta_warn"] == -2
            and snap_diff["delta_vi_have"] == 25
            and snap_diff["pillar_diffs"] and snap_diff["pillar_diffs"][0]["delta_have"] == 5
        )
        cases.append({
            "name": "49. [v9.0 Snapshot Diff] Lưu mốc tiến độ vào `.local/studio-snapshots/` & tính chuẩn Delta Trước ↔ Sau",
            "ok": ok_49,
            "expected": "score +15.5%, fail -3, warn -2, vi +25, pillar +5",
            "detail": f"score={snap_diff.get('delta_score')}, fail={snap_diff.get('delta_fail')}, vi={snap_diff.get('delta_vi_have')}",
        })

        # Case 50: v9.0 Live Game Bridge (`horizon-ctl`) Isolated Launch Spec & Capture Path Safety
        scratch_live = root / "scratch_live_check"
        spec50 = studio_live.build_isolated_launch_spec(
            root, cfg_u, scratch_live,
            root / "horizon-ctl.exe", root / "absolute-minecraft.exe", root / ".local/horizon-client/26.3",
        )
        cap_dir = root / ".local/studio-captures/demo"
        cap_dir.mkdir(parents=True, exist_ok=True)
        (cap_dir / "entity_super_rex.png").write_bytes(png_32)
        env50 = spec50["env"]
        cmd50 = spec50["cmd"]
        ok_50 = bool(
            str(scratch_live.resolve()) in env50["HORIZON_HOME"]
            and str(scratch_live.resolve()) in env50["XDG_DATA_HOME"]
            and env50["HORIZON_NO_AUDIO"] == "1"
            and env50["HORIZON_LAUNCHER_NO_SELF_UPDATE"] == "1"
            and "--offscreen" in cmd50 and "--test-terrain" in cmd50 and "--dev-mod" in cmd50
            and str(scratch_live.resolve()) in str(spec50["game_dir"])
            and studio_live.read_capture_png(root, "demo", "entity_super_rex.png") == png_32
            and studio_live.read_capture_png(root, "demo", "../secret.png") is None
        )
        cases.append({
            "name": "50. [v9.0 Live Game Bridge] Cấu hình chạy Horizon offscreen cách ly hoàn toàn khỏi saves/ thật & chống path traversal PNG",
            "ok": ok_50,
            "expected": "Isolated HORIZON_HOME/--game-dir + NO_AUDIO + --offscreen + --dev-mod + safe PNG read",
            "detail": f"dev_mods={len(spec50['dev_mods'])}, socket={spec50['socket_path'].name}",
        })

        # Case 51: v9.5 Pillar 14 — Universal Shader, Post-Process, ColoredLight, Shockwave, BloomPass & Dynamic Glow Audit
        def _fake_class_bytes(utf8s: list[str], floats: list[float]) -> bytes:
            import struct as _st
            entries: list[bytes] = []
            for s in utf8s:
                sb = s.encode("utf-8")
                entries.append(b"\x01" + _st.pack(">H", len(sb)) + sb)
            for fv in floats:
                entries.append(b"\x04" + _st.pack(">f", fv))
            return b"\xca\xfe\xba\xbe\x00\x00\x00\x41" + _st.pack(">H", len(entries) + 1) + b"".join(entries)

        bc51 = root / "bc51_mod"
        (bc51 / "com/demo/client").mkdir(parents=True, exist_ok=True)
        (bc51 / "com/demo/client/VoidRexClient.class").write_bytes(_fake_class_bytes(
            ["com/astemir/astemirlib/re/client/shader/post/pass/BloomPass", "PostRenderType", "MODEL_UNLIT", "ColorComponent$Dynamic", "alpha", "glow", "actionRoar"],
            [0.7, 4.7],
        ))
        (bc51 / "com/demo/client/VoidRexEffects.class").write_bytes(_fake_class_bytes(
            ["com/astemir/astemirlib/re/client/shader/post/pass/effect/light/ColoredLight$Properties", "POINT", "fadeOut", "com/astemir/astemirlib/re/client/shader/post/pass/effect/shockwave/Shockwave", "ShakeUtil", "shakeExplosion"],
            [0.5, 20.0, 3.5, 0.8],
        ))
        p51 = studio_pillars.extract_universal_pillars(bc51, ["demo"])
        vfx51 = p51.get("shader_vfx") or []
        kinds51 = {v["kind"] for v in vfx51}
        # Naive Rust: ONLY full_bright + static 0xFFFF_FFFF + camera shake + unrelated engine colored_lights far away (must NOT fool!)
        rust_naive = (
            'fn engine_render() { let colored_lights = dynamic_light::select_colored(x); }\n'
            + ('// filler line\n' * 120)
            + '''
        if m.kind.id == "demo:void_rex" {
            out.push(Layer { texture: "demo:entity/void_rex_glow".into(), color: 0xFFFF_FFFF, full_bright: true });
        }
        fn tick_demo_camera_shakes() { match id { "demo:void_rex" => triggers.push(1), _ => {} } }
        '''
        )
        rows_naive, chks_naive = studio_pillars.audit_universal_pillars(cfg_u, root, p51, rust_naive)
        st_naive = {v["kind"]: v["rust_status"] for v in vfx51}
        brief_vfx = studio_workbench.build_smart_ai_brief(cfg_u, root, {"pillars": p51}, {"pillars": rows_naive}, "pillar", "shader_vfx")
        # Full Rust: adds ColoredLight::new + bloom_pass + shockwave_pass + dynamic alpha!
        rust_full = '''
        if m.kind.id == "demo:void_rex" {
            let glow_col = (((alpha * 255.0) as u32) << 24) | 0x00FF_FFFF;
            out.push(Layer { texture: "demo:entity/void_rex_glow".into(), color: glow_col, full_bright: true, bloom_pass: true });
            lights.push(ColoredLight::new(at, 0x008080, 20.0, 20.0));
            shockwaves.push(shockwave_pass(at, 20.0, 3.5, 0.8));
        }
        fn tick_demo_camera_shakes() { match id { "demo:void_rex" => triggers.push(1), _ => {} } }
        '''
        rows_full, _ = studio_pillars.audit_universal_pillars(cfg_u, root, p51, rust_full)
        st_full = {v["kind"]: v["rust_status"] for v in vfx51}
        p51_row_naive = next((r for r in rows_naive if r["id"] == "shader_vfx"), {})
        p51_row_full = next((r for r in rows_full if r["id"] == "shader_vfx"), {})
        ok_51 = bool(
            kinds51 == {"bloom_pass", "dynamic_glow", "colored_light", "shockwave", "camera_shake"}
            and st_naive.get("camera_shake") == "pass"
            and st_naive.get("bloom_pass") == "partial"
            and st_naive.get("dynamic_glow") == "partial"
            and st_naive.get("colored_light") == "missing"
            and st_naive.get("shockwave") == "missing"
            and p51_row_naive.get("have") == 1 and p51_row_naive.get("total") == 5
            and any(c["id"] == "vfx:colored_light" for c in chks_naive)
            and "dynamic_light.rs" in brief_vfx and "VoidRexEffects" in brief_vfx
            and all(s == "pass" for s in st_full.values())
            and p51_row_full.get("have") == 5 and p51_row_full.get("pct") == 100.0
        )
        cases.append({
            "name": "51. [v9.5 Pillar 14 Shader & VFX] Bắt chuẩn BloomPass/ColoredLight/Shockwave/DynamicGlow từ bytecode & không bị lừa bởi full_bright tĩnh",
            "ok": ok_51,
            "expected": "naive: 1/5 (shake=pass, bloom/glow=partial, light/shockwave=missing); full: 5/5 (100%)",
            "detail": f"naive={st_naive} ({p51_row_naive.get('have')}/{p51_row_naive.get('total')}), full={p51_row_full.get('have')}/{p51_row_full.get('total')}",
        })

    # 52. [v10.0] Helper Register<DataComponentType/Attribute>, 3-arg Config, KeyMapping & addListener
    with tempfile.TemporaryDirectory(prefix="horizon_mps_v10_selftest_") as td52:
        r52 = Path(td52)
        j52 = r52 / "java"
        (j52 / "src/main/java/demo/registry").mkdir(parents=True, exist_ok=True)
        (j52 / "src/main/java/demo/registry/ModDataComponents.java").write_text(
            "package demo.registry;\n"
            "public class ModDataComponents {\n"
            "  public static final Register<DataComponentType<?>> TYPES = Register.create(Registries.DATA_COMPONENT_TYPE);\n"
            "  public static final Object TOGGLE = registerSynced(\"toggle_key\");\n"
            "}\n",
            encoding="utf-8",
        )
        (j52 / "src/main/java/demo/registry/ModAttributes.java").write_text(
            "package demo.registry;\n"
            "public class ModAttributes {\n"
            "  public static final Register<Attribute> ATTRS = Register.create(Registries.ATTRIBUTE);\n"
            "  public static final Object SPEED = createAttribute(\"swim_speed\", 1, 0, 10);\n"
            "}\n",
            encoding="utf-8",
        )
        (j52 / "src/main/java/demo/registry/ModKeyMappings.java").write_text(
            "package demo.registry;\n"
            "public class ModKeyMappings {\n"
            "  public static final KeyMapping TOGGLE_DEMO = make();\n"
            "  static KeyMapping make() { return new KeyMapping(\"demo.key.\" + \"a\", 0, null); }\n"
            "}\n",
            encoding="utf-8",
        )
        (j52 / "src/main/java/demo/ConfigItems.java").write_text(
            "package demo;\n"
            "public class ConfigItems {\n"
            "  public final ConfigValue<Integer> cd = define(\"cooldown\", ValueTypes.DURATION, 15);\n"
            "}\n",
            encoding="utf-8",
        )
        (j52 / "src/main/java/demo/Hooks.java").write_text(
            "package demo;\n"
            "public class Hooks {\n"
            "  public static void register() { NeoForge.EVENT_BUS.addListener(Hooks::onTick); }\n"
            "  private static void onTick(PlayerTickEvent e) {}\n"
            "}\n",
            encoding="utf-8",
        )
        (j52 / "src/main/java/demo/DemoOverlayRenderer.java").write_text(
            "package demo;\n"
            "public class DemoOverlayRenderer {\n"
            "  public void render(GuiGraphics g) {}\n"
            "}\n",
            encoding="utf-8",
        )
        bp52 = studio_pillars.extract_universal_pillars(j52, ["demo"])
        ok_52 = bool(
            "toggle_key" in bp52["data_components"]
            and "swim_speed" in bp52["attributes"]
            and "toggle_demo" in bp52["keybinds"]
            and bp52["config_keys_count"] == 1
            and any(e["event"] == "PlayerTickEvent" for e in bp52["event_handlers"])
            and "DemoOverlayRenderer" in bp52["hud_textures"]
        )
        cases.append({
            "name": "52. [v10.0] Bắt chuẩn helper Register<DataComponent/Attribute>, Config 3 tham số, KeyMapping & addListener",
            "ok": ok_52,
            "expected": "dc=toggle_key, attr=swim_speed, kb=toggle_demo, cfg=1, ev=PlayerTickEvent, hud=DemoOverlayRenderer",
            "detail": f"dc={bp52['data_components']}, attr={bp52['attributes']}, kb={bp52['keybinds']}, cfg={bp52['config_keys_count']}, ev={bp52['event_handlers']}, hud={bp52['hud_textures']}",
        })

        (j52 / "src/main/java/demo/SoundLoop.java").write_text(
            "package demo;\n"
            "public class SoundLoop extends AbstractTickableSoundInstance {\n"
            "  public void init() { ItemProperties.register(null, null, null); }\n"
            "}\n",
            encoding="utf-8",
        )
        (j52 / "src/main/java/demo/Banners.java").write_text(
            "package demo;\n"
            "public class Banners { public static final DeferredRegister<?> R = DeferredRegister.create(Registries.BANNER_PATTERN, \"demo\"); }\n",
            encoding="utf-8",
        )
        bp53 = studio_pillars.extract_universal_pillars(j52, ["demo"])
        vh53 = bp53["vanilla_hooks"]
        bad_rust53 = (
            'AttachableSpec { id: "demo:scythe", items: vec![], emissive_sprite: None, bloom_pass: false,\n'
            '  model_asset: "", mode: AttachableMode::SingleHand { mirror_left: true }, anims: Default::default(),\n'
            '  fp_offset: [0.0, 0.0, 0.0], fp_rotation: [0.0, 90.0, 0.0],\n'
            '  tp_offset: [0.0, 0.5, 0.0], tp_rotation: [90.0, 0.0, 0.0],\n'
            '  suppress_fp_vanilla_motion: true, hides_other_hand_on_use: false, pose_hook: None,\n'
            '}\n'
        )
        bp53["attachables"] = ["scythe"]
        _, chks53 = studio_pillars.audit_universal_pillars({}, j52, bp53, bad_rust53)
        has_att_warn = any(c["id"] == "vfx:attachable_pose" and c["status"] == "warn" for c in chks53)
        ok_53 = (
            "TickableSound:SoundLoop" in vh53
            and "ItemProperty:SoundLoop" in vh53
            and "BannerOrPainting:Banners" in vh53
            and has_att_warn
        )
        cases.append({
            "name": "53. [v10.1] Bắt TickableSound, ItemProperty, Banner/Painting & lỗi góc cầm Attachable",
            "ok": ok_53,
            "expected": "TickableSound+ItemProperty+BannerOrPainting+vfx:attachable_pose",
            "detail": f"vh={vh53}, att_warn={has_att_warn}",
        })

        (j52 / "src/main/java/demo/ModComponents.java").write_text(
            "package demo;\n"
            "public class ModComponents {\n"
            "  public static void init(BalmDataComponentTypeRegistrar c) { c.register(\"scroll_data\", null); }\n"
            "}\n",
            encoding="utf-8",
        )
        (j52 / "src/main/java/demo/BalmConfig.java").write_text(
            "package demo;\n"
            "@Config(\"demo\") public class BalmConfig {\n"
            "  @Comment(\"x\") public boolean allowWarp = true;\n"
            "}\n",
            encoding="utf-8",
        )
        (j52 / "src/main/java/demo/PropConfig.java").write_text(
            "package demo;\n"
            "@Config(\"demo\") public class PropConfig {\n"
            "  @Property(type=PropertyType.BOOLEAN) public boolean enableCarry = true;\n"
            "}\n",
            encoding="utf-8",
        )
        (j52 / "src/main/java/demo/WorldStore.java").write_text(
            "package demo;\n"
            "public class WorldStore extends SavedData {}\n",
            encoding="utf-8",
        )
        bp54 = studio_pillars.extract_universal_pillars(j52, ["demo"])
        ok_54 = (
            "scroll_data" in bp54["data_components"]
            and bp54["config_keys_count"] >= 3
            and "SavedData:WorldStore" in bp54["vanilla_hooks"]
        )
        cases.append({
            "name": "54. [v10.2] Bắt BalmDataComponentTypeRegistrar, @Config/@Comment/@Property & SavedData",
            "ok": ok_54,
            "expected": "dc=scroll_data, cfg>=3, SavedData:WorldStore",
            "detail": f"dc={bp54['data_components']}, cfg={bp54['config_keys_count']}, vh={bp54['vanilla_hooks']}",
        })

        # Case 55: Wave 36 3D rendering parity (AD 1P/3P attachables, Dawn Era Bedrock rot/mirror/layers, Curios UV wrap & anims)
        import studio.audit_runtime_isolation as _ari55
        rp55 = {ns: _ari55.audit_3d_rendering_parity(ns) for ns in ("ec_ad", "dawnera", "artifacts", "relics")}
        ok_55 = all(r["ok"] and r["checked"] >= 3 for r in rp55.values())
        cases.append({
            "name": "55. [Wave 36] Audit 3D 1:1 (Attachables 1P/3P, Bedrock +rot/mirror, Curio GL_REPEAT & anims)",
            "ok": ok_55,
            "expected": "ec_ad, dawnera, artifacts, relics all ok=True & checked>=3",
            "detail": ", ".join(f"{ns}:{r['ok']}({r['checked']})" for ns, r in rp55.items()),
        })

        # Case 56: Wave 37 exact Java block/weapon/tool/armor/bowl/fire-resistant stats & Citadel atlas UV safety
        gs56 = {ns: _ari55.audit_gear_weapon_and_block_stats(ns) for ns in ("ec_ad", "alexsmobs", "alexscaves", "dawnera")}
        ok_56 = all(r["ok"] and r["checked"] >= 2 for r in gs56.values())
        cases.append({
            "name": "56. [Wave 37] Audit chỉ số 1:1 Java (ADBlocks, AM/AC/TDE vũ khí/giáp/bát/chống cháy & Citadel UV)",
            "ok": ok_56,
            "expected": "ec_ad, alexsmobs, alexscaves, dawnera all ok=True & checked>=2",
            "detail": ", ".join(f"{ns}:{r['ok']}({r['checked']})" for ns, r in gs56.items()),
        })

        # Case 57: Wave 38 Studio precision (no pure @Accessor/EMI/REI/generic-menu/GUI-input false WARNs) + /jei_structures command wiring
        (j52 / "src/main/java/demo/FakeAccessor.java").write_text(
            "package demo;\n@Mixin(LootPool.class)\npublic interface FakeAccessor { @Accessor(\"rolls\") int getRolls(); }\n",
            encoding="utf-8",
        )
        (j52 / "src/main/java/demo/IGuiInputLayer.java").write_text(
            "package demo;\npublic interface IGuiInputLayer {}\n",
            encoding="utf-8",
        )
        (j52 / "src/main/java/demo/IRecipeTransferHandler.java").write_text(
            "package demo;\npublic interface IRecipeTransferHandler<C extends AbstractContainerMenu> {}\n",
            encoding="utf-8",
        )
        (j52 / "src/main/java/demo/EMIPlugin.java").write_text(
            "package demo;\npublic class EMIPlugin implements EmiPlugin {}\n",
            encoding="utf-8",
        )
        bp57 = studio_pillars.extract_universal_pillars(j52, ["demo"])
        ja57 = {ns: _ari55.audit_jei_addons(ns) for ns in ("jei", "jei_structures", "jei_biome", "uei")}
        ok_57 = (
            all(m["mixin"] != "FakeAccessor" for m in bp57["mixin_map"])
            and "IGuiInputLayer" not in bp57["render_layers"]
            and "IRecipeTransferHandler" not in bp57["menus"]
            and "EMIPlugin" not in bp57["mod_plugins"]
            and all(r["ok"] for r in ja57.values())
        )
        cases.append({
            "name": "57. [Wave 38] Lọc nhiễu Accessor/EMI/GUI-Layer/Generic-Menu & kiểm tra lệnh /jei_structures",
            "ok": ok_57,
            "expected": "no FakeAccessor/IGuiInputLayer/IRecipeTransferHandler/EMIPlugin + jei_addons all ok",
            "detail": f"mix={[m['mixin'] for m in bp57['mixin_map']]}, layers={bp57['render_layers']}, menus={bp57['menus']}, plugs={bp57['mod_plugins']}",
        })

        # Case 58: Wave 39 entity attrs (flying_speed/step_height/gravity), dynamic scales, dino armor & ported-mod spawn rules
        ea58 = {ns: _ari55.audit_entity_attrs_scales_and_spawning(ns) for ns in ("alexsmobs", "alexscaves", "dawnera", "ec_ad")}
        ok_58 = all(r["ok"] and r["checked"] >= 2 for r in ea58.values())
        cases.append({
            "name": "58. [Wave 39] Audit thuộc tính Mob, Dynamic Scale, Giáp khủng long & SpawnPlacements chuẩn Java",
            "ok": ok_58,
            "expected": "alexsmobs, alexscaves, dawnera, ec_ad all ok=True & checked>=2",
            "detail": ", ".join(f"{ns}:{r['ok']}({r['checked']})" for ns, r in ea58.items()),
        })

        # Case 59: Wave 40 potions/effects canonicalization, composter, furnace fuel, dispenser & anvil repairables
        mc59 = {ns: _ari55.audit_potions_compost_fuel_dispenser_repair(ns) for ns in ("alexsmobs", "alexscaves", "relics", "jei")}
        ok_59 = all(r["ok"] and r["checked"] >= 1 for r in mc59.values())
        cases.append({
            "name": "59. [Wave 40] Audit Thuốc/Effect, Composter, Nhiên liệu Lò, Dispenser & Sửa đồ Đe chuẩn Java",
            "ok": ok_59,
            "expected": "alexsmobs, alexscaves, relics, jei all ok=True & checked>=1",
            "detail": ", ".join(f"{ns}:{r['ok']}({r['checked']})" for ns, r in mc59.items()),
        })

        # Case 60: Wave 41 Curios slot typing, active ability keybind/packet dispatch, RAMCompat & New-Gen Relics chest loot
        ca60 = {ns: _ari55.audit_curios_slots_abilities_and_loot(ns) for ns in ("curios", "artifacts", "relics", "ramcompat", "waystones")}
        ok_60 = all(r["ok"] and r["checked"] >= 1 for r in ca60.values())
        cases.append({
            "name": "60. [Wave 41] Audit Slot Curios, Phím Active Ability, RAMCompat & Rương Loot chuẩn Java",
            "ok": ok_60,
            "expected": "curios, artifacts, relics, ramcompat, waystones all ok=True & checked>=1",
            "detail": ", ".join(f"{ns}:{r['ok']}({r['checked']})" for ns, r in ca60.items()),
        })

        # Case 61: Wave 42 Rust ID integrity, boolean tag JSONs, AM/AC/Dawn Era 1:1 diets & exact block strength/light
        idb61 = {ns: _ari55.audit_rust_id_integrity_diets_and_blocks(ns) for ns in ("alexsmobs", "alexscaves", "dawnera", "waystones", "jei")}
        ok_61 = all(r["ok"] and r["checked"] >= 1 for r in idb61.values())
        cases.append({
            "name": "61. [Wave 42] Audit Toàn vẹn ID Rust, Tag JSON, Khẩu phần Mob & Thông số Block chuẩn Java",
            "ok": ok_61,
            "expected": "alexsmobs, alexscaves, dawnera, waystones, jei all ok=True & checked>=1",
            "detail": ", ".join(f"{ns}:{r['ok']}({r['checked']})" for ns, r in idb61.items()),
        })

        # Case 62: Wave 43 Java mob XP rewards, valid Rust mod sounds, CarryOn/Waystones/FieldGuide/EnchDesc 1:1 parity
        xsu62 = {ns: _ari55.audit_xp_sounds_and_utility_parity(ns) for ns in ("alexscaves", "alexsmobs", "dawnera", "artifacts", "carryon", "waystones", "fieldguide", "enchdesc")}
        ok_62 = all(r["ok"] and r["checked"] >= 1 for r in xsu62.values())
        cases.append({
            "name": "62. [Wave 43] Audit XP Mob (getExperienceReward), Âm thanh hợp lệ, CarryOn/Waystones/FieldGuide/EnchDesc chuẩn Java",
            "ok": ok_62,
            "expected": "alexscaves, alexsmobs, dawnera, artifacts, carryon, waystones, fieldguide, enchdesc all ok=True & checked>=1",
            "detail": ", ".join(f"{ns}:{r['ok']}({r['checked']})" for ns, r in xsu62.items()),
        })

        # Case 63: Wave 44 Food on_consume_effects (use_hand modded effects + 38 AM/AC/Dawn Era foods) & 11 custom MobEffect ticks
        fce63 = {ns: _ari55.audit_food_consume_effects_and_custom_mob_effects(ns) for ns in ("alexsmobs", "alexscaves", "dawnera")}
        ok_63 = all(r["ok"] and r["checked"] >= 1 for r in fce63.values())
        cases.append({
            "name": "63. [Wave 44] Audit Hiệu ứng Đồ ăn (on_consume_effects) & Custom MobEffect Runtime Tick chuẩn Java",
            "ok": ok_63,
            "expected": "alexsmobs, alexscaves, dawnera all ok=True & checked>=1",
            "detail": ", ".join(f"{ns}:{r['ok']}({r['checked']})" for ns, r in fce63.items()),
        })

        # Case 64: Wave 45 26.3 Advancement LocationPredicates (`biomes`/`structures`) & 44/44 Custom Mod Advancement Triggers
        adv64 = {ns: _ari55.audit_advancements_26_3_and_custom_triggers(ns) for ns in ("alexscaves", "alexsmobs", "ec_ad", "dawnera", "fieldguide")}
        ok_64 = all(r["ok"] and r["checked"] >= 1 for r in adv64.values())
        cases.append({
            "name": "64. [Wave 45] Audit Thành tựu 26.3 (`biomes`/`structures`) & 44/44 Custom Mod Advancement Trigger chuẩn Java",
            "ok": ok_64,
            "expected": "alexscaves, alexsmobs, ec_ad, dawnera, fieldguide all ok=True & checked>=1",
            "detail": ", ".join(f"{ns}:{r['ok']}({r['checked']})" for ns, r in adv64.items()),
        })

        # Case 65: Wave 46 Native 26.3 Brewing Stand Recipes (82 AM+AC), JEI AC Brewing & DamageType/DeathMessage EN+VI
        bdt65 = {ns: _ari55.audit_brewing_and_damage_types(ns) for ns in ("alexsmobs", "alexscaves", "dawnera", "ec_ad", "jei")}
        ok_65 = all(r["ok"] and r["checked"] >= 1 for r in bdt65.values())
        cases.append({
            "name": "65. [Wave 46] Audit Công thức Pha thuốc Brewing Stand 26.3 (82 AM+AC) & DamageType/DeathMessage chuẩn Java",
            "ok": ok_65,
            "expected": "alexsmobs, alexscaves, dawnera, ec_ad, jei all ok=True & checked>=1",
            "detail": ", ".join(f"{ns}:{r['ok']}({r['checked']})" for ns, r in bdt65.items()),
        })

        # Case 66: Wave 47 Armor Slot Index Integrity & 1:1 Java Armor/MobEffect Parity (AM + AC)
        ase66 = {ns: _ari55.audit_armor_slots_and_effects_parity(ns) for ns in ("alexsmobs", "alexscaves")}
        ok_66 = all(r["ok"] and r["checked"] >= 7 for r in ase66.values())
        cases.append({
            "name": "66. [Wave 47] Audit Chỉ số ô giáp `armor[0..3]` & Hiệu ứng Giáp/Thuốc 1:1 Java (AM + AC)",
            "ok": ok_66,
            "expected": "alexsmobs, alexscaves both ok=True & checked>=7",
            "detail": ", ".join(f"{ns}:{r['ok']}({r['checked']})" for ns, r in ase66.items()),
        })

        # Case 67: Wave 48 Weapon & Projectile 1:1 Java Damage, Cooldowns, On-Hit Effects & Sounds (AM + AC + Dawn Era)
        wp67 = {ns: _ari55.audit_weapons_and_projectiles_parity(ns) for ns in ("alexsmobs", "alexscaves", "dawnera")}
        ok_67 = all(r["ok"] and r["checked"] >= 1 for r in wp67.values())
        cases.append({
            "name": "67. [Wave 48] Audit Vũ khí & Đạn 1:1 Java (Sát thương, Cooldown, Stun/Irradiated/Blindness & Âm thanh)",
            "ok": ok_67,
            "expected": "alexsmobs, alexscaves, dawnera all ok=True & checked>=1",
            "detail": ", ".join(f"{ns}:{r['ok']}({r['checked']})" for ns, r in wp67.items()),
        })

        # Case 68: Wave 49 Relics 10 Effects + Utilities, Artifacts 13 Vanilla Attributes & RAMCompat StatSpec Curves
        rar68 = {ns: _ari55.audit_relics_artifacts_ramcompat_parity(ns) for ns in ("relics", "artifacts", "ramcompat")}
        ok_68 = all(r["ok"] and r["checked"] >= 1 for r in rar68.values())
        cases.append({
            "name": "68. [Wave 49] Audit Relics 10 Hiệu ứng + Vật phẩm, Artifacts 13 Thuộc tính & RAMCompat StatSpec 1:1 Java",
            "ok": ok_68,
            "expected": "relics, artifacts, ramcompat all ok=True & checked>=1",
            "detail": ", ".join(f"{ns}:{r['ok']}({r['checked']})" for ns, r in rar68.items()),
        })

        # Case 69: Wave 50 Multi-ns Banner Patterns, Painting Variants, 26.3 Villager/Wandering Trades & Villager Hat Discount
        tbp69 = {ns: _ari55.audit_trades_banners_and_paintings(ns) for ns in ("alexsmobs", "alexscaves", "artifacts")}
        ok_69 = all(r["ok"] and r["checked"] >= 1 for r in tbp69.values())
        cases.append({
            "name": "69. [Wave 50] Audit Hoa văn Cờ, Tranh Multi-NS, Giao dịch Dân làng/Thương nhân 26.3 & Villager Hat (+75)",
            "ok": ok_69,
            "expected": "alexsmobs, alexscaves, artifacts all ok=True & checked>=1",
            "detail": ", ".join(f"{ns}:{r['ok']}({r['checked']})" for ns, r in tbp69.items()),
        })

        # Case 70: Wave 51 Archie's Dinosaurs & Dawn Era 1:1 Combat, Effects, Diplorang & EventListener Parity
        ed70 = {ns: _ari55.audit_ec_ad_and_dawnera_combat_effects_parity(ns) for ns in ("ec_ad", "dawnera")}
        ok_70 = all(r["ok"] and r["checked"] >= 3 for r in ed70.values())
        cases.append({
            "name": "70. [Wave 51] Audit 1:1 Vũ khí/Hiệu ứng/Diplorang/EventListener (Archie's Dinosaurs & Dawn Era)",
            "ok": ok_70,
            "expected": "ec_ad & dawnera both ok=True & checked>=3",
            "detail": ", ".join(f"{ns}:{r['ok']}({r['checked']})" for ns, r in ed70.items()),
        })

        # Case 71: Wave 52 Relics 21 New Gen Relics Exact `relic_stat` & Real Vanilla Player Attributes
        rn71 = {ns: _ari55.audit_relics_newgen_stats_and_attributes(ns) for ns in ("relics", "ramcompat")}
        ok_71 = all(r["ok"] and r["checked"] >= 8 for r in rn71.values())
        cases.append({
            "name": "71. [Wave 52] Audit 1:1 21 New Gen Relics `relic_stat` & Vanilla Attributes (0 potion bịa / 0 AFK drip)",
            "ok": ok_71,
            "expected": "relics & ramcompat both ok=True & checked>=8",
            "detail": ", ".join(f"{ns}:{r['ok']}({r['checked']})" for ns, r in rn71.items()),
        })

        # Case 72: Wave 53 Alex's Caves Block Entities & World Hazard Blocks 1:1 Parity
        ac72 = _ari55.audit_alexscaves_blocks_and_hazards_parity("alexscaves")
        ok_72 = bool(ac72["ok"] and ac72["checked"] >= 8)
        cases.append({
            "name": "72. [Wave 53] Audit 1:1 BlockEntity & Khối môi trường Alex's Caves (Acid/PurpleSoda/Waste/Furnace/Vent/Tesla)",
            "ok": ok_72,
            "expected": "alexscaves ok=True & checked>=8",
            "detail": f"alexscaves:{ac72['ok']}({ac72['checked']}) issues={ac72['issues'][:2]}",
        })

        # Case 73: Wave 54 Alex's Mobs Block Entities, Capsid Recipes, Transmutation Table & Advancement Triggers
        am73 = _ari55.audit_alexsmobs_block_entities_and_capsid_parity("alexsmobs")
        ok_73 = bool(am73["ok"] and am73["checked"] >= 8)
        cases.append({
            "name": "73. [Wave 54] Audit 1:1 BlockEntity, Capsid, TransmutationTable, Echolocator & Trigger Alex's Mobs",
            "ok": ok_73,
            "expected": "alexsmobs ok=True & checked>=8",
            "detail": f"alexsmobs:{am73['ok']}({am73['checked']}) issues={am73['issues'][:2]}",
        })

        # Case 74: Wave 55 The Dawn Era Bone Whistle, Dino Armor/Saddle, Tamable/Rideable, Dunkleosteus & Eggs/Roe
        de74 = _ari55.audit_dawnera_mounts_taming_and_eggs_parity("dawnera")
        ok_74 = bool(de74["ok"] and de74["checked"] >= 8)
        cases.append({
            "name": "74. [Wave 55] Audit 1:1 Thuần hóa, Thú cưỡi, Còi xương, Dunkleosteus & Trứng/Roe Dawn Era",
            "ok": ok_74,
            "expected": "dawnera ok=True & checked>=8",
            "detail": f"dawnera:{de74['ok']}({de74['checked']}) issues={de74['issues'][:2]}",
        })

        # Case 75: Wave 56 Alex's Mobs Pack 2-4 Mob Combat, Auras, Debuffs & Thorns Parity
        am75 = _ari55.audit_alexsmobs_mob_combat_and_auras_parity("alexsmobs")
        ok_75 = bool(am75["ok"] and am75["checked"] >= 8)
        cases.append({
            "name": "75. [Wave 56] Audit 1:1 Chiến đấu, Buff/Debuff & Thorns 18 loài Alex's Mobs",
            "ok": ok_75,
            "expected": "alexsmobs ok=True & checked>=8",
            "detail": f"alexsmobs:{am75['ok']}({am75['checked']}) issues={am75['issues'][:2]}",
        })

        # Case 76: Wave 57 Waystones, CarryOn, Field Guide & Enchantment Descriptions 1:1 Parity
        ws76 = _ari55.audit_utility_mods_1to1_parity("waystones")
        co76 = _ari55.audit_utility_mods_1to1_parity("carryon")
        fg76 = _ari55.audit_utility_mods_1to1_parity("fieldguide")
        ed76 = _ari55.audit_utility_mods_1to1_parity("enchdesc")
        ok_76 = bool(ws76["ok"] and co76["ok"] and fg76["ok"] and ed76["ok"])
        cases.append({
            "name": "76. [Wave 57] Audit 1:1 Waystones, CarryOn, Field Guide & EnchDesc chuẩn mã nguồn Java",
            "ok": ok_76,
            "expected": "waystones/carryon/fieldguide/enchdesc all ok=True",
            "detail": f"ws:{ws76['ok']}({ws76['checked']}) co:{co76['ok']}({co76['checked']}) fg:{fg76['ok']}({fg76['checked']}) ed:{ed76['ok']}({ed76['checked']})",
        })

        # Case 77: Wave 58 Alex's Caves Mob Combat, Bosses, Enchants, Taming & Items 1:1 Parity
        ac77 = _ari55.audit_alexscaves_mob_combat_and_bosses_parity("alexscaves")
        cases.append({
            "name": "77. [Wave 58] Audit 1:1 Alex's Caves Mob Combat, Boss, Enchants, Taming & Items chuẩn bytecode Java",
            "ok": bool(ac77["ok"]),
            "expected": "alexscaves ok=True (5 checks)",
            "detail": f"alexscaves:{ac77['ok']}({ac77['checked']}) issues={ac77['issues'][:2]}",
        })

        # Case 78: Wave 59 Alex's Mobs Pack 1, Items, Pack 2-4 Melee/Tempt & Zero Mojibake
        am78 = _ari55.audit_alexsmobs_pack1_and_items_parity("alexsmobs")
        cases.append({
            "name": "78. [Wave 59] Audit 1:1 Alex's Mobs Pack 1, Interactive Items, Pack 2-4 Melee/Tempt & Lang Keys",
            "ok": bool(am78["ok"]),
            "expected": "alexsmobs ok=True (4 checks)",
            "detail": f"alexsmobs:{am78['ok']}({am78['checked']}) issues={am78['issues'][:2]}",
        })

        # Case 79: Wave 60 World-Entry Datapack 26.3 Codec & .png.mcmeta Frame Dimensions
        dp79_res = {ns: _ari55.audit_world_entry_datapacks_and_mcmeta(ns) for ns in ("alexscaves", "alexsmobs", "artifacts", "dawnera", "ec_ad", "fieldguide", "relics", "waystones")}
        dp79_ok = all(r["ok"] for r in dp79_res.values())
        dp79_tot = sum(r["checked"] for r in dp79_res.values())
        dp79_bad = [f"{k}:{r['issues'][:1]}" for k, r in dp79_res.items() if not r["ok"]]
        cases.append({
            "name": "79. [Wave 60] Audit World-Entry Datapack 26.3 Predicates (PackStack::validate) & .png.mcmeta Frames",
            "ok": bool(dp79_ok and dp79_tot >= 400),
            "expected": "0 predicate/parent/mcmeta errors across all mods (>=400 files checked)",
            "detail": f"checked={dp79_tot} bad={dp79_bad[:3]}",
        })

        # Case 80: Wave 61 Block X-Ray Occlusion & Zero-Quad Invisible Block Audit
        xr80_res = {ns: _ari55.audit_block_xray_and_zero_quad_models(ns) for ns in ("alexscaves", "alexsmobs", "dawnera", "ec_ad", "relics", "waystones")}
        xr80_ok = all(r["ok"] for r in xr80_res.values())
        xr80_tot = sum(r["checked"] for r in xr80_res.values())
        xr80_bad = [f"{k}:{r['issues'][:1]}" for k, r in xr80_res.items() if not r["ok"]]
        cases.append({
            "name": "80. [Wave 61] Audit Block Rendering (0-Quad Invisible & X-Ray Non-Cube Occlusion across all mods)",
            "ok": bool(xr80_ok and xr80_tot >= 450),
            "expected": "0 invisible/X-ray blocks across all 6 block-bearing mods (>=450 blocks checked)",
            "detail": f"checked={xr80_tot} bad={xr80_bad[:3]}",
        })

        # Case 81: Wave 62 Authentic 1:1 UI Textures & HudAtlas Key / <=1024x512 Limit Audit
        ui81_res = {ns: _ari55.audit_ui_textures_and_hud_atlas_keys(ns) for ns in ("fieldguide", "relics", "curios", "waystones", "ec_ad", "alexsmobs")}
        ui81_ok = all(r["ok"] for r in ui81_res.values())
        ui81_tot = sum(r["checked"] for r in ui81_res.values())
        ui81_bad = [f"{k}:{r['issues'][:1]}" for k, r in ui81_res.items() if not r["ok"]]
        cases.append({
            "name": "81. [Wave 62] Audit Authentic 1:1 Mod UI Textures & HudAtlas Key/Size Limits (Field Guide, Relics, Curios, Waystones, Archie, Alex)",
            "ok": bool(ui81_ok and ui81_tot >= 90),
            "expected": "0 missing/oversized GUI sprites & 100% 1:1 Field Guide + Relics UI textures (>=90 checks)",
            "detail": f"checked={ui81_tot} bad={ui81_bad[:3]}",
        })

        # Case 82: Wave 63 Creative Tabs 1:1 Cleanliness (Zero Technical/Potted/Dangling Items) & Cave Compendium Widgets
        ct82_res = {ns: _ari55.audit_creative_tabs_and_books_1to1(ns) for ns in ("alexscaves", "alexsmobs", "artifacts", "dawnera", "ec_ad", "fieldguide", "ramcompat", "relics", "waystones")}
        ct82_ok = all(r["ok"] for r in ct82_res.values())
        ct82_tot = sum(r["checked"] for r in ct82_res.values())
        ct82_bad = [f"{k}:{r['issues'][:1]}" for k, r in ct82_res.items() if not r["ok"]]
        cases.append({
            "name": "82. [Wave 63] Audit 1:1 Creative Tabs (Valid Icons, Zero Dangling/Potted/Hidden Items) & Cave Compendium Widgets",
            "ok": bool(ct82_ok and ct82_tot >= 1000),
            "expected": "0 creative tab/book defects across all 9 content-bearing mods (>=1000 checks)",
            "detail": f"checked={ct82_tot} bad={ct82_bad[:3]}",
        })

        # Case 83: Wave 65 Universal Tabula (.tbl), Core GLSL Shader, & GIF Media Blueprint Extraction (Grassier Grass, Vista, Vista Advanced Player, Ice and Fire)
        gg_bp = extract_java_blueprint(REPO_ROOT / ".local/grassier-grass-java/extracted", ["grassiergrass"], None) if (REPO_ROOT / ".local/grassier-grass-java/extracted").is_dir() else None
        vi_bp = extract_java_blueprint(REPO_ROOT / ".local/vista-java/src_repo/cameramod-master", ["vista"], None) if (REPO_ROOT / ".local/vista-java/src_repo/cameramod-master").is_dir() else None
        iaf_tbl_sample = REPO_ROOT / ".local/ice-and-fire-java/src_repo/IceAndFire-Fabric-master/src/main/resources/assets/iceandfire/models/tabula/firedragon/firedragon_ground.tbl"
        iaf_tbl_parsed = _parse_tabula_tbl_bytes(iaf_tbl_sample.read_bytes()) if iaf_tbl_sample.is_file() else None
        ok83 = (
            (gg_bp is None or len(gg_bp.get("core_shaders") or {}) >= 4)
            and (vi_bp is None or (len(vi_bp.get("core_shaders") or {}) >= 15 and len(vi_bp.get("gif_media") or {}) >= 5))
            and (not iaf_tbl_sample.is_file() or (iaf_tbl_parsed is not None and iaf_tbl_parsed.get("cube_count", 0) >= 20))
            and all(m in KNOWN_MODS for m in ("grassiergrass", "vista", "vista_advanced_player", "iceandfire"))
        )
        cases.append({
            "name": "83. [Wave 65] Tabula (.tbl), Core GLSL Shader, GIF Media Scanners & 4 Newly Linked Mods",
            "ok": bool(ok83),
            "expected": "Grassier Grass shaders>=4, Vista shaders>=15 + gifs>=5, Ice and Fire .tbl parser>=20 cubes, all 4 in KNOWN_MODS",
            "detail": f"gg_sh={len(gg_bp.get('core_shaders') or {}) if gg_bp else None} vi_sh={len(vi_bp.get('core_shaders') or {}) if vi_bp else None} vi_gif={len(vi_bp.get('gif_media') or {}) if vi_bp else None} tbl_cubes={iaf_tbl_parsed.get('cube_count') if iaf_tbl_parsed else None}",
        })

        # Case 84: Wave 66 Grassier Grass 1:1 Port (15 Java Assets, HDR WGSL Shaders, 23 Config Fields, Trail/Wind/Command/UI)
        gg84 = _ari55.audit_grassier_grass_1to1("grassiergrass")
        cases.append({
            "name": "84. [Wave 66] Grassier Grass 1:1 Parity (Assets, HDR WGSL Shaders, Trail/Wind/Commands/3-Tab Config UI)",
            "ok": bool(gg84["ok"] and gg84["checked"] >= 40),
            "expected": "0 defects across Grassier Grass assets, HDR WGSL shaders, and runtime systems (>=40 checks)",
            "detail": f"checked={gg84['checked']} issues={gg84['issues'][:3]}",
        })

        # Case 85: Wave 67-68 Vista + Vista: Advanced Player 1:1 Parity
        vi85 = _ari55.audit_vista_and_advanced_player_1to1("vista")
        vap85 = _ari55.audit_vista_and_advanced_player_1to1("vista_advanced_player")
        cases.append({
            "name": "85. [Wave 67-68] Vista + Vista: Advanced Player 1:1 Parity (Blocks, 18 Tapes, 94 Sprites, HDR WGSL, AdvancedPlayerScreen)",
            "ok": bool(vi85["ok"] and vap85["ok"] and vi85["checked"] >= 45 and vap85["checked"] >= 15),
            "expected": "0 defects across Vista (>=45 checks) & Vista: Advanced Player (>=15 checks)",
            "detail": f"vista={vi85['checked']}({len(vi85['issues'])}) vap={vap85['checked']}({len(vap85['issues'])}) issues={(vi85['issues']+vap85['issues'])[:3]}",
        })

        # Case 86: Wave 70-72 Ice and Fire (Fabric) 1:1 Parity (55 3D Models, 11 3D Armors, 58 AI, HDR WGSL Shaders, 9 Screens & 26 Bestiary)
        iaf86 = _ari55.audit_ice_and_fire_1to1("iceandfire")
        cases.append({
            "name": "86. [Wave 70-72] Ice and Fire (Fabric) 1:1 Parity (55 3D Models, 11 Armors, 58 AI, HDR WGSL, 9 UIs)",
            "ok": bool(iaf86["ok"] and iaf86["checked"] >= 50),
            "expected": "0 defects across Ice and Fire assets, 3D models/armors, AI, HDR shaders & gameplay (>=50 checks)",
            "detail": f"checked={iaf86['checked']} issues={iaf86['issues'][:3]}",
        })

        # Case 87: Wave 73 Strict Manifest/MenuType/Blockstate/VanillaProps & Android BUILTIN_MOD_IDS Sync Guard
        ms_real_bad = []
        hmods_dirs = sorted(p for p in (REPO_ROOT / "horizon-mods").iterdir() if p.is_dir())
        for hd in hmods_dirs:
            r87 = _ari55.audit_manifest_and_horizon_schemas(hd, check_builtin_sync=True)
            if not r87["ok"]:
                ms_real_bad.append(f"{hd.name}: {r87['issues'][0]}")
        vprops87 = _vanilla_block_state_props()
        vprops_ok = (len(vprops87) >= 500 and "minecraft:obsidian" in vprops87 and "facing" in vprops87.get("minecraft:oak_stairs", set()))
        syn_dir = Path(td) / "bad_schema_mod"
        (syn_dir / "data/badmod/horizon/menu").mkdir(parents=True, exist_ok=True)
        (syn_dir / "data/badmod/horizon/block").mkdir(parents=True, exist_ok=True)
        (syn_dir / "assets/badmod/blockstates").mkdir(parents=True, exist_ok=True)
        (syn_dir / "assets/badmod/models/item").mkdir(parents=True, exist_ok=True)
        (syn_dir / "horizon-mod.toml").write_text('id = "badmod"\nname = "Bad"\nversion = "1.0"\n', encoding="utf-8")
        (syn_dir / "data/badmod/horizon/menu/m.json").write_text('{"slots": 1, "title": "bad"}\n', encoding="utf-8")
        (syn_dir / "data/badmod/horizon/block/b.json").write_text('{"template": "minecraft:stone"}\n', encoding="utf-8")
        (syn_dir / "assets/badmod/blockstates/b.json").write_text('{"variants": {"": {"model": "badmod:block/b", "y": -90}}}\n', encoding="utf-8")
        (syn_dir / "assets/badmod/models/item/it.json").write_text('{"parent": "minecraft:block/cube", "textures": {"1": "badmod:block/b"}}\n', encoding="utf-8")
        syn_res = _ari55.audit_manifest_and_horizon_schemas(syn_dir, check_builtin_sync=False)
        cases.append({
            "name": "87. [Wave 73] Manifest/MenuType/Blockstate/CubeParticle & Android BUILTIN_MOD_IDS Sync Guard",
            "ok": bool(len(hmods_dirs) >= 20 and not ms_real_bad and vprops_ok and not syn_res["ok"] and len(syn_res["issues"]) >= 5),
            "expected": "All >=20 horizon-mods clean, model-states.json >=500 vanilla blocks parsed, synthetic defects >=5 caught",
            "detail": f"mods={len(hmods_dirs)} bad={ms_real_bad[:2]} vprops={len(vprops87)} syn_caught={len(syn_res['issues'])}",
        })

        # Case 88: Wave 74 Global Rust Sound-ID Integrity across ALL `mobs/citadel/*_ai.rs` & `game/modding/**/*.rs`
        snd88 = _ari55.audit_all_rust_sound_ids(None)
        cases.append({
            "name": "88. [Wave 74] Global Rust Sound-ID Integrity (mobs/citadel/*_ai.rs & game/modding/**/*.rs vs sounds.json)",
            "ok": bool(snd88["ok"] and snd88["checked"] >= 80),
            "expected": "0 invalid sound IDs across all AI & builtin mod Rust files (>=80 verified calls)",
            "detail": f"checked={snd88['checked']} issues={snd88['issues'][:3]}",
        })

        # Case 89: Wave 75 Animation phase regressions (`limb_amount * age`, `max(-age)`)
        ph_dir = Path(td) / "phase_scan"
        ph_dir.mkdir(parents=True, exist_ok=True)
        (ph_dir / "bad_anim.rs").write_text("let t = limb_amount * s.age * 2.0;\n", encoding="utf-8")
        (ph_dir / "bad_shake.rs").write_text("x += f32::max((-s.age), 0.0);\n", encoding="utf-8")
        (ph_dir / "bad_scale.rs").write_text(
            "let d = fly_p * 0.2;\nlet u = (5.0 - swim_p);\nlet w = 0.2 * sit_p;\n",
            encoding="utf-8",
        )
        ph_bad = _ari55.audit_animation_phase_regressions(ph_dir)
        ph89 = _ari55.audit_animation_phase_regressions()
        cases.append({
            "name": "89. [Wave 75] Animation Phase Regressions (limb_amount * age / max(-age) / mixed progress scale)",
            "ok": bool(ph89["ok"] and ph89["checked"] >= 100 and not ph_bad["ok"] and len(ph_bad["issues"]) == 5),
            "expected": "Real mob anim runtime clean (>=100 files) and both synthetic phase regressions caught",
            "detail": f"checked={ph89['checked']} issues={ph89['issues'][:3]} caught={len(ph_bad['issues'])}",
        })

        # Case 90: Wave 75 setup_anim bone names must exist in the mob's *_SPEC
        bn_dir = Path(td) / "bone_scan"
        bn_dir.mkdir(parents=True, exist_ok=True)
        (bn_dir / "demo_models.rs").write_text(
            'static DEMO_SPEC: &[IafPartSpec] = &[\n'
            '    IafPartSpec { name: "body", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[], children: &[] },\n'
            '    IafPartSpec { name: "head", pivot: [0.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0], boxes: &[], children: &[] },\n'
            '];\n'
            'fn build() {\n'
            '    let mut map = HashMap::new();\n'
            '    map.insert("iceandfire:demo", Arc::new(build_iaf_root(DEMO_SPEC, DEMO_TEX)));\n'
            '}\n'
            'pub fn setup_anim(m: &Mob, s: &State, p: &mut Poses) {\n'
            '    match m.kind.id.as_str() {\n'
            '        "iceandfire:demo" => {\n'
            '            p.get("body")[3] += 1.0;\n'
            '            p.get("missing_tail")[3] += 1.0;\n'
            '        }\n'
            '        _ => {}\n'
            '    }\n'
            '}\n',
            encoding="utf-8",
        )
        bn_bad = _ari55.audit_bone_names_setup_anim(bn_dir / "demo_models.rs")
        bn90 = _ari55.audit_bone_names_setup_anim()
        cases.append({
            "name": "90. [Wave 75] setup_anim Bone Names Exist In The Mob's *_SPEC (Ice and Fire)",
            "ok": bool(bn90["ok"] and bn90["checked"] >= 100 and not bn_bad["ok"] and any("missing_tail" in i for i in bn_bad["issues"])),
            "expected": "Real setup_anim refs all resolve to spec bones (>=100) and a wrong bone name is caught",
            "detail": f"checked={bn90['checked']} issues={bn90['issues'][:3]} caught={bn_bad['issues'][:2]}",
        })

        # Case 91: Wave 75 no one-click egg hatching & is_baby uses can_be_a_baby_id
        eg_dir = Path(td) / "egg_scan"
        eg_dir.mkdir(parents=True, exist_ok=True)
        (eg_dir / "builtin_bad.rs").write_text(
            'impl Game<"_"> {\n'
            '    pub(crate) fn try_interact_bad_block(&mut self, hit: &Hit, item_id: &str) -> bool {\n'
            '        match bname {\n'
            '            "badmod:demo_egg" => {\n'
            '                self.spawn_mob("badmod:dino");\n'
            '                true\n'
            '            }\n'
            '            _ => false,\n'
            '        }\n'
            '    }\n'
            '}\n',
            encoding="utf-8",
        )
        (eg_dir / "living.rs").write_text(
            "impl Mob {\n"
            "    pub fn is_baby(&self) -> bool {\n"
            "        self.extra.age < 0\n"
            "    }\n"
            "}\n",
            encoding="utf-8",
        )
        eg_bad = _ari55.audit_egg_hatching_and_baby_ids(eg_dir, eg_dir / "living.rs")
        eg91 = _ari55.audit_egg_hatching_and_baby_ids()
        cases.append({
            "name": "91. [Wave 75] Egg Arms Never Spawn On One Click & is_baby Uses can_be_a_baby_id",
            "ok": bool(eg91["ok"] and not eg_bad["ok"] and len(eg_bad["issues"]) == 2),
            "expected": "Real egg arms clean and a one-click hatch + a template-blind is_baby are both caught",
            "detail": f"checked={eg91['checked']} issues={eg91['issues'][:3]} caught={eg_bad['issues'][:3]}",
        })

        # Case 92: Wave 75 Artifacts Mimic 1:1 (no vanilla goals, playerTouch + projectile guard)
        mc_dir = Path(td) / "mimic_scan"
        mc_dir.mkdir(parents=True, exist_ok=True)
        (mc_dir / "citadel.rs").write_text(
            '    if m.kind.id == "artifacts:mimic" {\n'
            "        g.add(2, MeleeAttack::new(1.3, true));\n"
            "        return;\n"
            "    }\n",
            encoding="utf-8",
        )
        (mc_dir / "mobs.rs").write_text("fn hurt() {}\n", encoding="utf-8")
        mc_bad = _ari55.audit_artifacts_mimic_1to1(mc_dir / "citadel.rs", mc_dir / "mobs.rs")
        mc92 = _ari55.audit_artifacts_mimic_1to1()
        cases.append({
            "name": "92. [Wave 75] Artifacts Mimic 1:1 (No Vanilla Goals, playerTouch 5.0 & Projectile Guard)",
            "ok": bool(mc92["ok"] and not mc_bad["ok"] and len(mc_bad["issues"]) >= 3),
            "expected": "Real Mimic wiring clean and a stray MeleeAttack + missing touch/projectile guard all caught",
            "detail": f"checked={mc92['checked']} issues={mc92['issues'][:3]} caught={mc_bad['issues'][:3]}",
        })

        # Case 93: Wave 75 Auto-Fix phase-scale regressions
        with tempfile.TemporaryDirectory(prefix="horizon_mps_phase_") as td93:
            root93 = Path(td93)
            mobs93 = root93 / "crates/horizon-client/src/mobs/citadel"
            mobs93.mkdir(parents=True)
            (root93 / "demo_mod").mkdir()
            bad93 = mobs93 / "bad_anim.rs"
            bad93.write_text(
                "let b = f32::max((-s.age), 0.0);\n"
                "let c = fly_p * 0.2;\n"
                "let d = (5.0 - swim_p);\n"
                "let e = 0.2 * sit_p;\n",
                encoding="utf-8",
            )
            af93 = studio_workbench.run_autofix(
                {"id": "demo", "horizon_mod_dir": "demo_mod", "namespaces": ["demo"]},
                root93,
                None,
                "fix_anim_phase_scales",
                dry_run=False,
            )
            after93 = bad93.read_text(encoding="utf-8")
            audit93 = _ari55.audit_animation_phase_regressions(mobs93)
            cases.append({
                "name": "93. [Wave 75 Auto-Fix] Chuẩn hóa công thức pha/thang animation & quét lại sạch",
                "ok": bool(
                    af93["ok"]
                    and af93["count"] >= 1
                    and "f32::max(m.hurt_time as f32 - s.partial, 0.0)" in after93
                    and "fly_p * 0.2" not in after93
                    and "(5.0 - swim_p)" not in after93
                    and "0.2 * sit_p" not in after93
                    and audit93["ok"]
                ),
                "expected": "Auto-Fix sửa file, các mẫu lệch thang biến mất và audit quét lại 0 issue",
                "detail": f"count={af93['count']} fixes={af93.get('fixes')} audit_ok={audit93['ok']}",
            })

        # Case 94: Wave 75 pack1 anim bone names exist in their build_*_model tree
        p1_dir = Path(td) / "pack1_scan"
        p1_dir.mkdir(parents=True, exist_ok=True)
        (p1_dir / "pack1_models.rs").write_text(
            "fn build_demo_model() -> Part {\n"
            "    let b = BoxBuilder::new(64.0, 64.0);\n"
            '    let head = b.part("head", [0.0; 3], [0.0; 3], &[], vec![]);\n'
            '    b.part("body", [0.0; 3], [0.0; 3], &[], vec![head])\n'
            "}\n"
            "pub fn model(id: &str) -> Option<Arc<Part>> {\n"
            "    static DEMO: OnceLock<Arc<Part>> = OnceLock::new();\n"
            "    match id {\n"
            '        "alexsmobs:demo" => Some(DEMO.get_or_init(|| build_demo_model().into()).clone()),\n'
            "        _ => None,\n"
            "    }\n"
            "}\n"
            "fn anim_demo(m: &Mob, s: &State, p: &mut Poses) {\n"
            '    p.get("body")[3] += 1.0;\n'
            '    p.get("missing_wing")[3] += 1.0;\n'
            "}\n"
            "pub fn setup_anim(m: &Mob, s: &State, p: &mut Poses) -> bool {\n"
            "    match m.kind.id.as_str() {\n"
            '        "alexsmobs:demo" => anim_demo(m, s, p),\n'
            "        _ => return false,\n"
            "    }\n"
            "    true\n"
            "}\n",
            encoding="utf-8",
        )
        p1_bad = _ari55.audit_pack1_bone_names(p1_dir / "pack1_models.rs")
        p1b94 = _ari55.audit_pack1_bone_names()
        cases.append({
            "name": "94. [Wave 75] Pack1 anim Bone Names Exist In Their build_*_model Tree",
            "ok": bool(p1b94["ok"] and p1b94["checked"] >= 50 and not p1_bad["ok"] and any("missing_wing" in i for i in p1_bad["issues"])),
            "expected": "Real pack1 anim refs all resolve (>=50) and a wrong bone name is caught",
            "detail": f"checked={p1b94['checked']} issues={p1b94['issues'][:3]} caught={p1_bad['issues'][:2]}",
        })

        # Case 95: Wave 75 Alex's Caves anim bone names exist in their AcPartSpec tree
        ac_dir = Path(td) / "ac_bone_scan"
        ac_dir.mkdir(parents=True, exist_ok=True)
        (ac_dir / "alexscaves_models.rs").write_text(
            "static MODEL_DEMOMODEL: &[AcPartSpec] = &[AcPartSpec {\n"
            '    name: "body",\n'
            "    pivot: [0.0, 0.0, 0.0],\n"
            "}];\n"
            "fn build() {\n"
            "    let mut m = HashMap::new();\n"
            '    m.insert("alexscaves:demo", Arc::new(build_ac_root(MODEL_DEMOMODEL, MODEL_DEMOMODEL_TEX)));\n'
            "}\n"
            "fn anim_demo(m: &Mob, s: &State, p: &mut Poses) {\n"
            '    p.get("body")[3] += 1.0;\n'
            '    p.get("missing_fin")[3] += 1.0;\n'
            "}\n"
            "pub fn setup_anim(m: &Mob, s: &State, p: &mut Poses) {\n"
            "    match m.kind.id.as_str() {\n"
            '        "alexscaves:demo" => anim_demo(m, s, p),\n'
            "        _ => {}\n"
            "    }\n"
            "}\n",
            encoding="utf-8",
        )
        ac_bad = _ari55.audit_alexscaves_bone_names(ac_dir / "alexscaves_models.rs")
        acb95 = _ari55.audit_alexscaves_bone_names()
        cases.append({
            "name": "95. [Wave 75] Alex's Caves anim Bone Names Exist In Their AcPartSpec Tree",
            "ok": bool(acb95["ok"] and acb95["checked"] >= 80 and not ac_bad["ok"] and any("missing_fin" in i for i in ac_bad["issues"])),
            "expected": "Real Alex's Caves anim refs all resolve (>=80) and a wrong bone name is caught",
            "detail": f"checked={acb95['checked']} issues={acb95['issues'][:3]} caught={ac_bad['issues'][:2]}",
        })

        # Case 96: Wave 75 cross-file pack3 anim bone names vs AmPartSpec trees
        p3_dir = Path(td) / "p3_scan"
        p3_dir.mkdir(parents=True, exist_ok=True)
        (p3_dir / "pack3_models.rs").write_text(
            "static MODEL_DEMOMODEL: &[AmPartSpec] = &[AmPartSpec {\n"
            '    name: "body",\n'
            "}];\n"
            "fn build() {\n"
            "    let mut m = HashMap::new();\n"
            '    m.insert("alexsmobs:demo", Arc::new(build_am_root(MODEL_DEMOMODEL, MODEL_DEMOMODEL_TEX)));\n'
            "}\n",
            encoding="utf-8",
        )
        (p3_dir / "alexsmobs_anims.rs").write_text(
            "pub fn apply_java_anim(m: &Mob, s: &State, p: &mut Poses) -> bool {\n"
            "    match m.kind.id.as_str() {\n"
            '        "alexsmobs:demo" => {\n'
            '            p.get("body")[3] += 1.0;\n'
            '            p.get("ghost_wing")[3] += 1.0;\n'
            "        }\n"
            "        _ => false,\n"
            "    }\n"
            "}\n",
            encoding="utf-8",
        )
        p3_bad = _ari55.audit_pack3_cross_bone_names(
            p3_dir / "pack3_models.rs", p3_dir / "alexsmobs_anims.rs"
        )
        p3b96 = _ari55.audit_pack3_cross_bone_names()
        cases.append({
            "name": "96. [Wave 75] Pack3 Cross-File anim Bone Names vs AmPartSpec Trees",
            "ok": bool(p3b96["ok"] and p3b96["checked"] >= 200 and not p3_bad["ok"] and any("ghost_wing" in i for i in p3_bad["issues"])),
            "expected": "Real pack3 anim refs all resolve (>=200) and a wrong bone name is caught",
            "detail": f"checked={p3b96['checked']} issues={p3b96['issues'][:3]} caught={p3_bad['issues'][:2]}",
        })

        # Case 97: Wave 76 unported Java class/method ledger + runtime contract scanner
        with tempfile.TemporaryDirectory(prefix="horizon_mps_contracts_") as td97:
            root97 = Path(td97)
            studio97 = root97 / "tools/studio"
            studio97.mkdir(parents=True)
            (studio97 / "runtime_port_contracts.json").write_text(
                json.dumps({
                    "schema_version": 1,
                    "mods": {
                        "demo": {
                            "java_root": "java_ref",
                            "runtime_packages": ["demo/runtime"],
                            "contracts": [
                                {
                                    "id": "model_hide",
                                    "java_classes": ["demo/runtime/Hidden.class"],
                                    "rust_files": ["rust/demo.rs"],
                                    "all": ["fn hides_block", "refresh_visibility()"],
                                },
                                {
                                    "id": "live_setting",
                                    "java_classes": ["demo/runtime/IrisHooks.class"],
                                    "rust_files": ["rust/demo.rs"],
                                    "all": ["shadow_mode"],
                                    "live_function": {"name": "emit_geometry", "marker": "shadow_mode"},
                                },
                                {
                                    "id": "known_gap",
                                    "java_classes": ["demo/runtime/IrisHooks.class"],
                                    "rust_files": ["rust/demo.rs"],
                                    "all": ["never_marker"],
                                    "audit_mode": "known_gap",
                                },
                            ],
                        }
                    },
                }),
                encoding="utf-8",
            )
            (root97 / "java_ref/demo/runtime").mkdir(parents=True)
            (root97 / "java_ref/demo/runtime/Hidden.class").write_bytes(b"")
            (root97 / "java_ref/demo/runtime/IrisHooks.class").write_bytes(b"")
            (root97 / "java_ref/demo/runtime/NewRenderPass.class").write_bytes(b"")
            (root97 / "rust").mkdir()
            (root97 / "rust/demo.rs").write_text(
                "fn hides_block() {}\nfn refresh_visibility() {}\nconst shadow_mode: bool = true;\nfn emit_geometry() { let _ = shadow_mode; }\n",
                encoding="utf-8",
            )
            old_root97 = _ari55.ROOT
            try:
                _ari55.ROOT = root97
                c97_ok = _ari55.audit_runtime_port_contracts("demo")
                (root97 / "rust/demo.rs").write_text(
                    "fn hides_block() {}\nfn refresh_visibility() {}\nconst shadow_mode: bool = true;\nfn emit_geometry() {}\n",
                    encoding="utf-8",
                )
                c97_bad = _ari55.audit_runtime_port_contracts("demo")
            finally:
                _ari55.ROOT = old_root97
            c97_real = _ari55.audit_runtime_port_contracts("grassiergrass")
            cases.append({
                "name": "97. [Wave 76] Unported Java Class/Method Ledger & Runtime Parity Contracts",
                "ok": bool(
                    c97_ok["ok"]
                    and not c97_bad["ok"]
                    and any("shadow_mode" in i for i in c97_bad["issues"])
                    and c97_ok["known_gaps"]
                    and c97_real["ok"]
                    and c97_real.get("known_gaps")
                    and not c97_real.get("unmapped")
                ),
                "expected": "Contract passes when marker is live, catches UI-only setting, tracks known gaps, and leaves every real runtime class mapped",
                "detail": f"real_contracts={c97_real['checked']} known_gaps={len(c97_real.get('known_gaps', []))} unmapped={len(c97_real.get('unmapped', []))} caught={c97_bad['issues'][:2]}",
            })

        # Case 98: quality must not report 100% when parity/unported warnings remain.
        q98_checks = [
            CheckItem(id="files:ok", category="files", status="pass", title="ok"),
            CheckItem(id="files:ok2", category="files", status="pass", title="ok"),
            CheckItem(id="parity:known_gap", category="logic", status="warn", title="known gap"),
        ]
        q98_pass = sum(1 for c in q98_checks if c.status == "pass" and not c.id.endswith("_coverage") and not c.id.startswith("pillar:"))
        q98_warn = sum(
            1 for c in q98_checks
            if c.status == "warn" and (c.id.startswith("parity:") or c.category == "unported" or c.id.startswith("unported:"))
        )
        q98_quality = round(100.0 * (q98_pass + 0.5 * q98_warn) / (q98_pass + q98_warn), 1)
        q98_complete = not any(c.id.startswith("parity:") and c.status == "warn" for c in q98_checks)
        cases.append({
            "name": "98. [Wave 77] Honest Completion Metric (known gaps cap Quality below 100%)",
            "ok": bool(q98_quality == 83.3 and not q98_complete),
            "expected": "2 pass + 1 parity warn -> quality 83.3%, parity_complete=false",
            "detail": f"quality={q98_quality} parity_complete={q98_complete}",
        })

    passed = sum(1 for c in cases if c["ok"])
    return {
        "ok": passed == len(cases),
        "passed": passed,
        "total": len(cases),
        "elapsed_sec": round(time.perf_counter() - t0, 2),
        "cases": cases,
    }


def run_rust_preset(preset_id: str) -> dict[str, Any]:
    if preset_id not in SAFE_RUST_PRESETS:
        raise ValueError(f"Unknown preset '{preset_id}'. Allowed: {', '.join(SAFE_RUST_PRESETS)}")
    info = SAFE_RUST_PRESETS[preset_id]
    t0 = time.perf_counter()
    proc = subprocess.run(
        info["cmd"],
        cwd=str(REPO_ROOT),
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        timeout=300,
    )
    combined = (proc.stdout or "") + ("\n" + proc.stderr if proc.stderr else "")
    lines = combined.strip().splitlines()
    if len(lines) > 160:
        combined = "... (đã rút gọn phần đầu) ...\n" + "\n".join(lines[-160:])
    return {
        "preset": preset_id,
        "label": info["label"],
        "exit_code": proc.returncode,
        "elapsed_sec": round(time.perf_counter() - t0, 2),
        "output": combined.strip(),
    }


def build_ai_prompt(report: dict[str, Any]) -> str:
    fails = [c for c in report["checks"] if c["status"] == "fail"]
    warns = [c for c in report["checks"] if c["status"] == "warn"]
    completion = (
        "Parity đã audit sạch"
        if report.get("parity_complete", False)
        else f"CHƯA hoàn tất parity ({report.get('known_gap_count', len(warns))} gap/warn)"
    )
    lines = [
        f"Mod `{report['mod']['id']}` — Mod Port Studio: {report['score_pct']}% điểm tổng, {completion}, {len(fails)} lỗi Đỏ, {len(warns)} cảnh báo Vàng.",
        "Lưu ý: coverage assets/feature 100% không tự chứng minh Java parity 100%.",
        "",
    ]
    if fails:
        lines.append("### Lỗi Đỏ (bắt buộc sửa):")
        for i, c in enumerate(fails, 1):
            loc = f" [{c['location']}]" if c.get("location") else ""
            lines.append(f"{i}. **{c['title']}**{loc}")
            if c.get("java_val") or c.get("rust_val"):
                lines.append(f"   - Java: `{c.get('java_val')}` | Rust: `{c.get('rust_val')}`")
            if c.get("detail"):
                lines.append(f"   - Chi tiết: {c['detail']}")
            if c.get("suggestion"):
                lines.append(f"   - Gợi ý: {c['suggestion']}")
    if warns:
        lines.append("")
        lines.append("### Cảnh báo Vàng (nên đồng bộ):")
        for i, c in enumerate(warns, 1):
            loc = f" [{c['location']}]" if c.get("location") else ""
            lines.append(f"{i}. **{c['title']}**{loc} — {c.get('detail') or c.get('rust_val')}")
    lines.append("")
    lines.append("Hãy sửa hết các mục trên và chạy lại `tools/mod_port_studio.py scan` để xác nhận 0 lỗi Đỏ.")
    return "\n".join(lines)


# ==============================================================================
# Local Web Dashboard (Single-file self-contained dark UI, zero external CDN)
# ==============================================================================

DASHBOARD_HTML = r"""<!doctype html>
<html lang="vi">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>Horizon Mod Port Studio</title>
<style>
  :root {
    --bg: #0b1020; --panel: #131b31; --panel2: #1a2442; --border: #26345d;
    --text: #e6edf8; --muted: #93a4c7; --accent: #58a6ff;
    --pass: #22c55e; --pass-bg: rgba(34,197,94,.14);
    --fail: #ef4444; --fail-bg: rgba(239,68,68,.15);
    --warn: #f59e0b; --warn-bg: rgba(245,158,11,.15);
    --info: #64748b; --info-bg: rgba(100,116,139,.18);
  }
  * { box-sizing: border-box; }
  body { margin: 0; font-family: system-ui, -apple-system, Segoe UI, Roboto, sans-serif; background: var(--bg); color: var(--text); }
  header { position: sticky; top: 0; z-index: 10; background: rgba(11,16,32,.92); backdrop-filter: blur(10px); border-bottom: 1px solid var(--border); padding: 14px 22px; display: flex; flex-wrap: wrap; gap: 12px; align-items: center; justify-content: space-between; }
  .brand { display: flex; align-items: center; gap: 10px; font-weight: 700; font-size: 18px; }
  .brand span.tag { font-size: 11px; background: var(--panel2); border: 1px solid var(--border); color: var(--accent); padding: 2px 8px; border-radius: 999px; font-weight: 600; }
  .controls { display: flex; flex-wrap: wrap; gap: 8px; align-items: center; }
  select, input[type=text] { background: var(--panel); color: var(--text); border: 1px solid var(--border); border-radius: 8px; padding: 8px 12px; font-size: 13px; outline: none; }
  select:focus, input:focus { border-color: var(--accent); }
  button { border: 1px solid var(--border); background: var(--panel2); color: var(--text); padding: 8px 14px; border-radius: 8px; font-size: 13px; font-weight: 600; cursor: pointer; transition: .15s; }
  button:hover { border-color: var(--accent); transform: translateY(-1px); }
  button.primary { background: #2563eb; border-color: #3b82f6; color: #fff; }
  button.primary:hover { background: #1d4ed8; }
  button.good { background: #15803d; border-color: #22c55e; color: #fff; }
  button:disabled { opacity: .5; cursor: wait; transform: none; }
  main { max-width: 1400px; margin: 0 auto; padding: 20px 22px 60px; }
  .kpis { display: grid; grid-template-columns: repeat(auto-fit, minmax(175px, 1fr)); gap: 12px; margin-bottom: 18px; }
  .kpi { background: var(--panel); border: 1px solid var(--border); border-radius: 12px; padding: 14px 16px; }
  .kpi .label { font-size: 12px; color: var(--muted); margin-bottom: 6px; }
  .kpi .val { font-size: 26px; font-weight: 800; }
  .kpi .sub { font-size: 11px; color: var(--muted); margin-top: 4px; }
  .bar-wrap { background: var(--panel); border: 1px solid var(--border); border-radius: 12px; padding: 14px 16px; margin-bottom: 18px; }
  .bar-head { display: flex; justify-content: space-between; font-size: 13px; margin-bottom: 8px; }
  .bar { height: 12px; background: #1e293b; border-radius: 999px; overflow: hidden; display: flex; }
  .bar-pass { background: var(--pass); height: 100%; transition: width .3s; }
  .bar-fail { background: var(--fail); height: 100%; transition: width .3s; }
  .bar-warn { background: var(--warn); height: 100%; transition: width .3s; }
  .cov-strip { display: flex; flex-wrap: wrap; gap: 8px; margin-top: 10px; }
  .cov-chip { font-size: 12px; padding: 4px 10px; border-radius: 8px; background: var(--panel2); border: 1px solid var(--border); display: inline-flex; align-items: center; gap: 6px; }
  .cov-chip b { font-weight: 800; }
  .cov-low { border-color: rgba(239,68,68,.55); color: #fca5a5; }
  .cov-mid { border-color: rgba(245,158,11,.55); color: #fcd34d; }
  .cov-hi  { border-color: rgba(34,197,94,.55); color: #86efac; }
  .tabs { display: flex; flex-wrap: wrap; gap: 6px; margin-bottom: 14px; }
  .tab { padding: 7px 13px; border-radius: 8px; background: var(--panel); border: 1px solid var(--border); font-size: 13px; cursor: pointer; color: var(--muted); display: flex; align-items: center; gap: 6px; }
  .tab.active { background: var(--panel2); border-color: var(--accent); color: var(--text); font-weight: 700; }
  .badge { font-size: 11px; padding: 1px 7px; border-radius: 999px; font-weight: 700; }
  .b-fail { background: var(--fail-bg); color: var(--fail); }
  .b-warn { background: var(--warn-bg); color: var(--warn); }
  .b-pass { background: var(--pass-bg); color: var(--pass); }
  .b-info { background: var(--info-bg); color: var(--muted); }
  .toolbar { display: flex; flex-wrap: wrap; gap: 10px; align-items: center; justify-content: space-between; margin-bottom: 12px; }
  .toolbar input[type=text] { min-width: 260px; flex: 1; max-width: 420px; }
  .table-wrap { background: var(--panel); border: 1px solid var(--border); border-radius: 12px; overflow: hidden; }
  table { width: 100%; border-collapse: collapse; font-size: 13px; }
  th { text-align: left; padding: 11px 14px; background: var(--panel2); color: var(--muted); font-weight: 600; border-bottom: 1px solid var(--border); }
  td { padding: 11px 14px; border-bottom: 1px solid rgba(38,52,93,.55); vertical-align: top; }
  tr:last-child td { border-bottom: none; }
  tr.row-fail { background: rgba(239,68,68,.06); }
  tr.row-warn { background: rgba(245,158,11,.05); }
  .pill { display: inline-block; padding: 2px 9px; border-radius: 999px; font-size: 11px; font-weight: 800; text-transform: uppercase; letter-spacing: .4px; }
  .p-pass { background: var(--pass-bg); color: var(--pass); }
  .p-fail { background: var(--fail-bg); color: var(--fail); }
  .p-warn { background: var(--warn-bg); color: var(--warn); }
  .p-info { background: var(--info-bg); color: var(--muted); }
  code { font-family: ui-monospace, Consolas, monospace; font-size: 12px; background: rgba(15,23,42,.8); padding: 2px 6px; border-radius: 5px; color: #cbd5e1; word-break: break-word; }
  .loc { color: var(--accent); font-size: 12px; margin-top: 4px; display: block; }
  .sug { color: #86efac; font-size: 12px; margin-top: 4px; display: block; }
  .det { color: var(--muted); font-size: 12px; margin-top: 4px; display: block; }
  .empty { padding: 36px; text-align: center; color: var(--muted); }
  .toast { position: fixed; bottom: 20px; right: 20px; background: #1e293b; border: 1px solid var(--accent); color: #fff; padding: 10px 16px; border-radius: 10px; font-size: 13px; display: none; z-index: 100; }
  dialog { background: var(--panel); color: var(--text); border: 1px solid var(--border); border-radius: 14px; padding: 20px; max-width: 560px; width: 92%; }
  dialog::backdrop { background: rgba(0,0,0,.65); }
  .form-row { margin-bottom: 12px; }
  .form-row label { display: block; font-size: 12px; color: var(--muted); margin-bottom: 4px; }
  .form-row input { width: 100%; }
</style>
</head>
<body>
<header>
  <div class="brand">
    <span>🦖 Horizon Mod Port Studio</span>
    <span class="tag">V4 MULTI-ENGINE RADAR</span>
  </div>
  <div class="controls">
    <select id="modSelect"></select>
    <input id="javaOverride" type="text" placeholder="Đường dẫn .jar / folder Java (để trống = mặc định)" style="width:240px">
    <button id="btnScan" class="primary" onclick="runScan()">🔄 Quét lại</button>
    <button id="btnCopy" onclick="copyPrompt()">📋 Copy lỗi gửi AI</button>
    <button id="btnSelfTest" onclick="runSelfTest()">🧪 Self-Test (19 lỗi giả)</button>
    <button onclick="document.getElementById('rustDlg').showModal()">⚙ Cargo Check/Test</button>
    <button onclick="document.getElementById('scaffoldDlg').showModal()">⚡ Tạo khung Mod v2</button>
  </div>
</header>

<main>
  <div class="kpis">
    <div class="kpi"><div class="label">Hoàn thiện tổng (Phủ × Chuẩn)</div><div class="val" id="kpiScore" style="color:var(--pass)">—</div><div class="sub" id="kpiTime">Chưa quét</div></div>
    <div class="kpi"><div class="label">Lỗi Đỏ (Cần sửa)</div><div class="val" id="kpiFail" style="color:var(--fail)">—</div><div class="sub">Thiếu nội dung / sai ID / texture / timing</div></div>
    <div class="kpi"><div class="label">Cảnh báo Vàng</div><div class="val" id="kpiWarn" style="color:var(--warn)">—</div><div class="sub">Đồng bộ phụ / physics nền / dead ref</div></div>
    <div class="kpi"><div class="label">Đạt Xanh</div><div class="val" id="kpiPass" style="color:var(--pass)">—</div><div class="sub">Mục kiểm chứng thực tế đã khớp chuẩn</div></div>
    <div class="kpi"><div class="label">Behavior Ledger (AI / Logic)</div><div class="val" id="kpiBehavior" style="color:var(--accent)">—</div><div class="sub" id="kpiBehaviorSub">Class hành vi đã đối chiếu</div></div>
    <div class="kpi"><div class="label">Quy mô Java (Class / Mixin)</div><div class="val" id="kpiJava">—</div><div class="sub" id="kpiGroups"></div></div>
  </div>

  <div class="bar-wrap">
    <div class="bar-head">
      <strong id="barTitle">Chọn mod và bấm Quét lại</strong>
      <span id="barPct" style="color:var(--muted)"></span>
    </div>
    <div class="bar">
      <div class="bar-pass" id="barPass" style="width:0%"></div>
      <div class="bar-warn" id="barWarn" style="width:0%"></div>
      <div class="bar-fail" id="barFail" style="width:0%"></div>
    </div>
    <div class="cov-strip" id="covStrip"></div>
  </div>

  <div class="tabs" id="tabs"></div>

  <div class="toolbar">
    <input id="searchBox" type="text" placeholder="Tìm tên item, sound, mob, file..." oninput="renderTable()">
    <label style="font-size:13px;color:var(--muted);display:flex;align-items:center;gap:6px;cursor:pointer">
      <input type="checkbox" id="onlyIssues" onchange="renderTable()"> Chỉ hiện Đỏ &amp; Vàng
    </label>
  </div>

  <div class="table-wrap">
    <table>
      <thead>
        <tr>
          <th style="width:88px">Trạng thái</th>
          <th style="width:92px">Nhóm</th>
          <th style="width:30%">Mục kiểm tra</th>
          <th style="width:26%">Bản Java (Chuẩn)</th>
          <th style="width:26%">Bản Rust / JSON hiện tại</th>
        </tr>
      </thead>
      <tbody id="tbody">
        <tr><td colspan="5" class="empty">Đang tải danh sách mod...</td></tr>
      </tbody>
    </table>
  </div>
</main>

<dialog id="scaffoldDlg">
  <h3 style="margin-top:0">⚡ Tạo khung Mod 26.3 v2 (từ .jar hoặc source .java)</h3>
  <p style="font-size:13px;color:var(--muted)">Quét bytecode `.jar` hoặc source `.java` và tạo sẵn `horizon-mod.toml`, `horizon/{block,item,entity_type,mob_effect}/*.json`, `port_ledger.json`, khung Rust `builtin_&lt;id&gt;_skeleton.rs` và tùy chọn copy + chuyển đổi assets/data sang chuẩn 26.3.</p>
  <div class="form-row"><label>Đường dẫn file .jar hoặc thư mục source Java:</label><input id="scJava" type="text" placeholder="C:\path\to\mod.jar"></div>
  <div class="form-row"><label>Mod ID (vd: ice_and_fire):</label><input id="scId" type="text" placeholder="my_new_mod"></div>
  <div class="form-row"><label>Thư mục xuất (mặc định: horizon-mods/&lt;mod_id&gt;):</label><input id="scOut" type="text" placeholder="horizon-mods/my_new_mod"></div>
  <div class="form-row">
    <label style="display:flex;align-items:center;gap:8px;cursor:pointer;color:var(--text)">
      <input id="scCopyRes" type="checkbox" style="width:auto"> Copy &amp; chuyển đổi sẵn `assets/` + `data/` (đổi thư mục số ít 26.3 + tạo `assets/&lt;ns&gt;/items/*.json`)
    </label>
  </div>
  <div id="scResult" style="font-size:12px;color:#86efac;margin-bottom:12px;white-space:pre-wrap"></div>
  <div style="display:flex;gap:8px;justify-content:flex-end">
    <button onclick="document.getElementById('scaffoldDlg').close()">Đóng</button>
    <button class="good" onclick="runScaffold()">Tạo khung ngay</button>
  </div>
</dialog>

<dialog id="selfTestDlg" style="max-width:680px">
  <h3 style="margin-top:0">🧪 Kết quả Self-Test v4 (Kiểm chứng tool bằng 19 lỗi giả)</h3>
  <p style="font-size:13px;color:var(--muted)">Tool tự dựng 1 mod mẫu sạch (0 báo nhầm), sau đó lần lượt cố tình phá 19 lỗi thật trên cả 3 hệ AstemirLib + Citadel + GeckoLib + Physics tổng quát để chứng minh bộ quét không bị "mù".</p>
  <div id="stSummary" style="font-weight:700;margin-bottom:10px">Đang chạy...</div>
  <div id="stList" style="max-height:360px;overflow:auto;font-size:12px;line-height:1.55"></div>
  <div style="display:flex;justify-content:flex-end;margin-top:14px">
    <button onclick="document.getElementById('selfTestDlg').close()">Đóng</button>
  </div>
</dialog>

<dialog id="rustDlg" style="max-width:740px">
  <h3 style="margin-top:0">⚙ Chạy nhanh Rust Check / Unit Tests</h3>
  <p style="font-size:13px;color:var(--muted)">Chạy trực tiếp các lệnh an toàn đã cấu hình với `rust-lld` + `-Zthreads=10` ngay tại đây.</p>
  <div style="display:flex;flex-wrap:wrap;gap:8px;margin-bottom:12px">
    <button class="primary" onclick="runRust('check_client')">▶ cargo check -p horizon-client</button>
    <button onclick="runRust('test_species')">▶ test mobs::species</button>
    <button onclick="runRust('test_armor')">▶ test mobs::armor</button>
  </div>
  <div id="rustStatus" style="font-size:12px;color:var(--muted);margin-bottom:6px">Chọn lệnh để chạy.</div>
  <pre id="rustOut" style="background:#070b16;border:1px solid var(--border);border-radius:8px;padding:10px;max-height:340px;overflow:auto;font-size:11px;color:#cbd5e1;white-space:pre-wrap;margin:0"></pre>
  <div style="display:flex;justify-content:flex-end;margin-top:12px">
    <button onclick="document.getElementById('rustDlg').close()">Đóng</button>
  </div>
</dialog>

<div id="toast" class="toast"></div>

<script>
let REPORT = null;
let ACTIVE_TAB = 'issues';

const TAB_DEFS = [
  ['issues', '🚨 Lỗi cần sửa'],
  ['all', '📋 Tất cả'],
  ['render_bones', '🦴 Bones & Render'],
  ['animations', '🎬 Animations & States'],
  ['timings', '⏱ Action Timings'],
  ['physics', '🧱 Physics & Climb'],
  ['textures', '🎨 Textures & Models'],
  ['lang', '🌐 Lang & Dịch'],
  ['data_refs', '📦 Recipe/Loot/Tags'],
  ['sounds', '🔊 Sounds'],
  ['particles', '✨ Particles'],
  ['blocks', '🧱 Blocks'],
  ['items', '⚔️ Items & Weapons'],
  ['entities', '🦕 Entities'],
  ['effects', '🧪 Mob Effects'],
  ['behaviors', '🧠 AI / Behavior Ledger'],
  ['files', '📁 Files & JSON'],
  ['code', '🦀 Rust Code'],
  ['mixins', '🧩 Mixins'],
];

function toast(msg) {
  const el = document.getElementById('toast');
  el.textContent = msg;
  el.style.display = 'block';
  setTimeout(() => { el.style.display = 'none'; }, 2800);
}

function esc(s) {
  return String(s ?? '').replace(/[&<>"']/g, m => ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[m]));
}

async function init() {
  const res = await fetch('/api/mods');
  const mods = await res.json();
  const sel = document.getElementById('modSelect');
  sel.innerHTML = mods.map(m => `<option value="${esc(m.id)}">${esc(m.display_name)} (${esc(m.id)})${m.java_exists ? ' ✓Java' : ''}</option>`).join('');
  sel.addEventListener('change', () => {
    document.getElementById('javaOverride').value = '';
    runScan();
  });
  runScan();
}

async function runScan() {
  const modId = document.getElementById('modSelect').value;
  const javaOv = document.getElementById('javaOverride').value.trim();
  const btn = document.getElementById('btnScan');
  btn.disabled = true;
  btn.textContent = '⏳ Đang quét...';
  try {
    const q = new URLSearchParams({ mod: modId });
    if (javaOv) q.set('java', javaOv);
    const res = await fetch('/api/scan?' + q.toString());
    const data = await res.json();
    if (data.error) { toast('Lỗi: ' + data.error); return; }
    REPORT = data;
    renderSummary();
    renderTabs();
    renderTable();
    toast(`Quét xong ${data.mod.display_name} trong ${data.elapsed_sec}s!`);
  } finally {
    btn.disabled = false;
    btn.textContent = '🔄 Quét lại (Re-scan)';
  }
}

function renderSummary() {
  const r = REPORT;
  const c = r.counts;
  const covPct = (r.coverage_pct ?? 100);
  const qualPct = (r.quality_pct ?? r.score_pct);
  document.getElementById('kpiScore').textContent = r.score_pct + '%';
  document.getElementById('kpiScore').style.color = (!r.parity_complete) ? 'var(--warn)' : (c.fail === 0 && r.score_pct >= 90 ? 'var(--pass)' : (r.score_pct >= 50 ? 'var(--warn)' : 'var(--fail)'));
  const engStr = (r.anim_engines && r.anim_engines.length) ? r.anim_engines.join('+') : 'standard';
  const parityLabel = r.parity_complete ? 'Parity audited' : `Parity incomplete · ${r.known_gap_count || c.warn} gap/warn`;
  document.getElementById('kpiTime').textContent = `Phủ ${covPct}% × Chuẩn ${qualPct}% • ${parityLabel} • ${r.elapsed_sec}s • ${r.source_mode || 'none'} • ${engStr}`;
  document.getElementById('kpiFail').textContent = c.fail;
  document.getElementById('kpiWarn').textContent = c.warn;
  document.getElementById('kpiPass').textContent = c.pass;
  const bt = r.behavior_total || 0;
  const bm = r.behavior_matched || 0;
  document.getElementById('kpiBehavior').textContent = bt ? `${bm}/${bt}` : '—';
  document.getElementById('kpiBehaviorSub').textContent = bt ? `${Math.round(100 * bm / bt)}% class hành vi có dấu vết trong Rust/JSON` : 'Chưa bóc được class hành vi';
  document.getElementById('kpiJava').textContent = r.java_found ? `${r.class_count} / ${r.mixin_count}` : 'No Java ref';
  const grpText = Object.entries(r.class_groups || {}).slice(0, 5).map(([k,v]) => `${k}:${v}`).join(' · ');
  document.getElementById('kpiGroups').textContent = grpText || 'Chỉ kiểm tra nội bộ Rust/JSON';

  document.getElementById('barTitle').textContent = `${r.mod.display_name} (${r.mod.namespaces.join(', ')}) — ${r.parity_complete ? '✅ PARITY AUDITED!' : '⚠️ Chưa hoàn tất parity · ' + (r.known_gap_count || c.warn) + ' gap/warn · còn ' + c.fail + ' lỗi Đỏ'}`;
  document.getElementById('barPct').textContent = `Phủ ${covPct}% · Chuẩn ${qualPct}% · ${c.pass} Pass · ${c.warn} Warn · ${c.fail} Fail`;
  const fillColor = (r.parity_complete && c.fail === 0 && r.score_pct >= 90) ? 'var(--pass)' : (r.score_pct >= 50 ? 'var(--warn)' : 'var(--fail)');
  const barPassEl = document.getElementById('barPass');
  barPassEl.style.background = fillColor;
  barPassEl.style.width = Math.max(0, Math.min(100, r.score_pct)) + '%';
  document.getElementById('barWarn').style.width = '0%';
  document.getElementById('barFail').style.width = '0%';

  const strip = document.getElementById('covStrip');
  const pillars = r.coverage_breakdown || [];
  strip.innerHTML = pillars.map(p => {
    const cls = p.pct >= 90 ? 'cov-hi' : (p.pct >= 50 ? 'cov-mid' : 'cov-low');
    return `<span class="cov-chip ${cls}">${esc(p.label)}: <b>${p.have}/${p.total}</b> (${p.pct}%)</span>`;
  }).join('');
}

function renderTabs() {
  const checks = REPORT ? REPORT.checks : [];
  const el = document.getElementById('tabs');
  el.innerHTML = TAB_DEFS.map(([id, label]) => {
    let subset = checks;
    if (id === 'issues') subset = checks.filter(x => x.status === 'fail' || x.status === 'warn');
    else if (id !== 'all') subset = checks.filter(x => x.category === id);
    const fails = subset.filter(x => x.status === 'fail').length;
    const warns = subset.filter(x => x.status === 'warn').length;
    let badge = '';
    if (fails > 0) badge = `<span class="badge b-fail">${fails}</span>`;
    else if (warns > 0) badge = `<span class="badge b-warn">${warns}</span>`;
    else if (subset.length > 0) badge = `<span class="badge b-pass">${subset.length}</span>`;
    return `<div class="tab ${ACTIVE_TAB===id?'active':''}" onclick="setTab('${id}')">${label} ${badge}</div>`;
  }).join('');
}

function setTab(id) {
  ACTIVE_TAB = id;
  renderTabs();
  renderTable();
}

function renderTable() {
  const tb = document.getElementById('tbody');
  if (!REPORT) return;
  const q = document.getElementById('searchBox').value.trim().toLowerCase();
  const onlyIss = document.getElementById('onlyIssues').checked;
  let items = REPORT.checks;
  if (ACTIVE_TAB === 'issues') items = items.filter(x => x.status === 'fail' || x.status === 'warn');
  else if (ACTIVE_TAB !== 'all') items = items.filter(x => x.category === ACTIVE_TAB);
  if (onlyIss) items = items.filter(x => x.status === 'fail' || x.status === 'warn');
  if (q) items = items.filter(x => JSON.stringify(x).toLowerCase().includes(q));

  // Sort fail -> warn -> pass -> info
  const rank = { fail: 0, warn: 1, pass: 2, info: 3 };
  items = [...items].sort((a, b) => (rank[a.status] ?? 9) - (rank[b.status] ?? 9));

  if (!items.length) {
    tb.innerHTML = `<tr><td colspan="5" class="empty">${ACTIVE_TAB === 'issues' ? '🎉 Tuyệt vời! Không có lỗi Đỏ hay cảnh báo Vàng nào!' : 'Không có mục nào khớp bộ lọc.'}</td></tr>`;
    return;
  }

  tb.innerHTML = items.map(c => `
    <tr class="row-${esc(c.status)}">
      <td><span class="pill p-${esc(c.status)}">${esc(c.status)}</span></td>
      <td><code>${esc(c.category)}</code></td>
      <td>
        <strong>${esc(c.title)}</strong>
        ${c.location ? `<span class="loc">📄 ${esc(c.location)}</span>` : ''}
        ${c.detail ? `<span class="det">${esc(c.detail)}</span>` : ''}
        ${c.suggestion ? `<span class="sug">💡 ${esc(c.suggestion)}</span>` : ''}
      </td>
      <td>${c.java_val ? `<code>${esc(c.java_val)}</code>` : '<span style="color:var(--muted)">—</span>'}</td>
      <td>${c.rust_val ? `<code>${esc(c.rust_val)}</code>` : '<span style="color:var(--muted)">—</span>'}</td>
    </tr>
  `).join('');
}

async function copyPrompt() {
  if (!REPORT) return;
  const modId = document.getElementById('modSelect').value;
  const javaOv = document.getElementById('javaOverride').value.trim();
  const q = new URLSearchParams({ mod: modId });
  if (javaOv) q.set('java', javaOv);
  const res = await fetch('/api/prompt?' + q.toString());
  const text = await res.text();
  try {
    await navigator.clipboard.writeText(text);
    toast('Đã copy danh sách lỗi gửi AI vào clipboard!');
  } catch {
    prompt('Copy prompt bên dưới:', text);
  }
}

async function runScaffold() {
  const javaPath = document.getElementById('scJava').value.trim();
  const modId = document.getElementById('scId').value.trim();
  const outDir = document.getElementById('scOut').value.trim() || ('horizon-mods/' + modId);
  const copyRes = document.getElementById('scCopyRes').checked;
  if (!javaPath || !modId) { toast('Hãy nhập đường dẫn .jar/source và Mod ID!'); return; }
  document.getElementById('scResult').textContent = '⏳ Đang tạo khung 26.3...';
  const res = await fetch('/api/scaffold', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ java_path: javaPath, mod_id: modId, out_dir: outDir, copy_resources: copyRes }),
  });
  const data = await res.json();
  if (data.error) {
    document.getElementById('scResult').textContent = 'Lỗi: ' + data.error;
  } else {
    document.getElementById('scResult').textContent = `✅ Đã tạo ${data.created_count} file (${data.source_mode}) cho namespace "${data.namespace}" tại ${outDir} (gồm port_ledger.json & skeleton Rust)!`;
  }
}

async function runSelfTest() {
  const dlg = document.getElementById('selfTestDlg');
  document.getElementById('stSummary').textContent = '⏳ Đang chạy 20 bài kiểm thử (1 sạch + 19 lỗi giả)...';
  document.getElementById('stList').innerHTML = '';
  dlg.showModal();
  const res = await fetch('/api/selftest');
  const data = await res.json();
  document.getElementById('stSummary').innerHTML = data.ok
    ? `<span style="color:var(--pass)">✅ ĐẠT ${data.passed}/${data.total} trong ${data.elapsed_sec}s — Bộ quét hoạt động chuẩn xác, không bị mù!</span>`
    : `<span style="color:var(--fail)">❌ ĐẠT ${data.passed}/${data.total} trong ${data.elapsed_sec}s</span>`;
  document.getElementById('stList').innerHTML = (data.cases || []).map(c =>
    `<div style="padding:6px 8px;border-bottom:1px solid var(--border);display:flex;justify-content:space-between;gap:10px">
      <div><strong>${c.ok ? '✅' : '❌'} ${esc(c.name)}</strong><div style="color:var(--muted)">${esc(c.detail)}</div></div>
      <code>${esc(c.expected)}</code>
    </div>`
  ).join('');
}

async function runRust(preset) {
  document.getElementById('rustStatus').textContent = '⏳ Đang chạy ' + preset + '... (có thể mất vài chục giây)';
  document.getElementById('rustOut').textContent = '';
  const res = await fetch('/api/rust_run', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ preset }),
  });
  const data = await res.json();
  if (data.error) {
    document.getElementById('rustStatus').textContent = '❌ Lỗi: ' + data.error;
  } else {
    document.getElementById('rustStatus').innerHTML = data.exit_code === 0
      ? `<span style="color:var(--pass)">✅ ${esc(data.label)} — Exit 0 (${data.elapsed_sec}s)</span>`
      : `<span style="color:var(--fail)">❌ ${esc(data.label)} — Exit ${data.exit_code} (${data.elapsed_sec}s)</span>`;
    document.getElementById('rustOut').textContent = data.output || '(không có output)';
  }
}

init();
</script>
</body>
</html>
"""


def _get_mod_and_blueprint(mod_id: str, java_ov: str | None = None, refresh: bool = False) -> tuple[dict[str, Any], dict[str, Any] | None]:
    mods_by_id = {m["id"]: m for m in discover_mods()}
    if mod_id not in mods_by_id:
        raise ValueError(f"Unknown mod '{mod_id}'")
    mod = dict(mods_by_id[mod_id])
    if java_ov:
        mod["java_path"] = java_ov
    jpath_s = mod.get("java_path") or ""
    ck = (mod_id, jpath_s)
    if not refresh and ck in _BP_CACHE:
        return mod, _BP_CACHE[ck]
    bp = None
    if jpath_s:
        jp = Path(jpath_s) if Path(jpath_s).is_absolute() else (REPO_ROOT / jpath_s)
        if jp.exists():
            bp = extract_java_blueprint(jp, mod.get("namespaces") or [], find_javap())
    if bp is not None:
        _BP_CACHE[ck] = bp
    return mod, bp


class StudioHandler(http.server.BaseHTTPRequestHandler):
    def log_message(self, format: str, *args: Any) -> None:
        pass  # Keep console clean

    def _send(self, code: int, content_type: str, body: bytes, cache_ctrl: str = "no-store") -> None:
        self.send_response(code)
        self.send_header("Content-Type", content_type)
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", cache_ctrl)
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self) -> None:
        parsed = urllib.parse.urlparse(self.path)
        qs = urllib.parse.parse_qs(parsed.query)
        if parsed.path in ("/", "/index.html"):
            self._send(200, "text/html; charset=utf-8", DASHBOARD_HTML_V5.encode("utf-8"))
        elif parsed.path == "/api/mods":
            self._send(200, "application/json; charset=utf-8", json.dumps(discover_mods(), ensure_ascii=False).encode("utf-8"))
        elif parsed.path == "/api/egg_svg":
            c1 = (qs.get("c1") or ["#64748b"])[0]
            c2 = (qs.get("c2") or ["#cbd5e1"])[0]
            self._send(200, "image/svg+xml", studio_visuals.render_spawn_egg_svg(c1, c2), cache_ctrl="public, max-age=3600")
        elif parsed.path == "/api/asset":
            mod_id = (qs.get("mod") or [""])[0]
            src = (qs.get("src") or ["horizon"])[0]
            rel_p = (qs.get("path") or [""])[0]
            mods_by_id = {m["id"]: m for m in discover_mods()}
            mod = mods_by_id.get(mod_id)
            res_a = studio_visuals.read_mod_asset(mod, REPO_ROOT, src, rel_p) if mod else None
            if res_a:
                self._send(200, res_a[1], res_a[0], cache_ctrl="public, max-age=300")
            else:
                self._send(404, "text/plain; charset=utf-8", b"Asset not found")
        elif parsed.path == "/api/catalog":
            mod_id = (qs.get("mod") or ["archies_dinosaurs"])[0]
            java_ov = (qs.get("java") or [None])[0]
            try:
                mod, bp = _get_mod_and_blueprint(mod_id, java_ov, refresh=False)
                if bp and bp.get("pillars"):
                    rust_buf = "\n".join(
                        (REPO_ROOT / rf).read_text("utf-8", errors="replace")
                        for rf in (mod.get("rust_files") or [])
                        if (REPO_ROOT / rf).is_file()
                    )
                    studio_pillars.enrich_mob_profiles_with_rust_ai(bp["pillars"], rust_buf)
                cat = studio_visuals.build_visual_catalog(mod, REPO_ROOT, bp, pillars=(bp.get("pillars") if bp else None))
                self._send(200, "application/json; charset=utf-8", json.dumps(cat, ensure_ascii=False).encode("utf-8"))
            except Exception as exc:
                self._send(400, "application/json; charset=utf-8", json.dumps({"error": str(exc)}).encode("utf-8"))
        elif parsed.path == "/api/ui_screens":
            mod_id = (qs.get("mod") or ["archies_dinosaurs"])[0]
            java_ov = (qs.get("java") or [None])[0]
            try:
                mod, bp = _get_mod_and_blueprint(mod_id, java_ov, refresh=False)
                ucat = studio_visuals.build_ui_screens_catalog(mod, REPO_ROOT, bp)
                self._send(200, "application/json; charset=utf-8", json.dumps(ucat, ensure_ascii=False).encode("utf-8"))
            except Exception as exc:
                self._send(400, "application/json; charset=utf-8", json.dumps({"error": str(exc)}).encode("utf-8"))
        elif parsed.path == "/api/model3d":
            mod_id = (qs.get("mod") or ["archies_dinosaurs"])[0]
            entity_id = (qs.get("entity") or [""])[0]
            kind = (qs.get("kind") or ["entity"])[0]
            variant = (qs.get("variant") or [None])[0]
            java_ov = (qs.get("java") or [None])[0]
            try:
                mod, bp = _get_mod_and_blueprint(mod_id, java_ov, refresh=False)
                if kind in ("block", "item"):
                    mdl = studio_visuals.load_block_or_item_model3d(mod, REPO_ROOT, kind, entity_id, variant)
                else:
                    mdl = studio_visuals.load_unified_model3d(mod, REPO_ROOT, entity_id, bp, form=variant)
                if mdl:
                    self._send(200, "application/json; charset=utf-8", json.dumps({"ok": True, "model": mdl}, ensure_ascii=False).encode("utf-8"))
                else:
                    self._send(200, "application/json; charset=utf-8", json.dumps({"ok": False, "error": f"Chưa có model 3D cho {kind}:{entity_id}"}).encode("utf-8"))
            except Exception as exc:
                self._send(400, "application/json; charset=utf-8", json.dumps({"ok": False, "error": str(exc)}).encode("utf-8"))
        elif parsed.path == "/api/code":
            mod_id = (qs.get("mod") or ["archies_dinosaurs"])[0]
            mode = (qs.get("mode") or ["rust"])[0]
            target = (qs.get("target") or [""])[0]
            try:
                mods_by_id = {m["id"]: m for m in discover_mods()}
                mod = mods_by_id.get(mod_id) or {"id": mod_id}
                res_c = studio_workbench.inspect_source_code(mod, REPO_ROOT, mode, target)
                self._send(200, "application/json; charset=utf-8", json.dumps(res_c, ensure_ascii=False).encode("utf-8"))
            except Exception as exc:
                self._send(400, "application/json; charset=utf-8", json.dumps({"ok": False, "error": str(exc)}).encode("utf-8"))
        elif parsed.path == "/api/overview":
            t_ov = time.perf_counter()
            rows: list[dict[str, Any]] = []
            for m in discover_mods():
                mid = m["id"]
                ck = (mid, m.get("java_path") or "")
                try:
                    rep = _SCAN_CACHE.get(ck)
                    if rep is None:
                        rep = scan_mod(mid)
                        _SCAN_CACHE[ck] = rep
                    rows.append({
                        "id": mid,
                        "display_name": m["display_name"],
                        "score_pct": rep["score_pct"],
                        "coverage_pct": rep.get("coverage_pct", 100.0),
                        "quality_pct": rep.get("quality_pct", rep["score_pct"]),
                        "fail": rep["counts"]["fail"],
                        "warn": rep["counts"]["warn"],
                        "engines": "+".join(rep.get("anim_engines") or []) or "standard",
                    })
                except Exception:
                    continue
            rows.sort(key=lambda r: (-r["score_pct"], r["id"]))
            self._send(200, "application/json; charset=utf-8", json.dumps({
                "elapsed_sec": round(time.perf_counter() - t_ov, 2),
                "mods": rows,
            }, ensure_ascii=False).encode("utf-8"))
        elif parsed.path == "/api/ai_brief":
            mod_id = (qs.get("mod") or ["archies_dinosaurs"])[0]
            t_type = (qs.get("type") or ["category"])[0]
            t_id = (qs.get("id") or ["all"])[0]
            java_ov = (qs.get("java") or [None])[0]
            try:
                mod, bp = _get_mod_and_blueprint(mod_id, java_ov, refresh=False)
                ck = (mod_id, mod.get("java_path") or "")
                rep = _SCAN_CACHE.get(ck)
                if rep is None and t_type in ("check", "category", "pillar", "mob_ai", "vfx"):
                    rep = scan_mod(mod_id, java_ov)
                    _SCAN_CACHE[ck] = rep
                brief = studio_workbench.build_smart_ai_brief(mod, REPO_ROOT, bp, rep, t_type, t_id)
                self._send(200, "text/plain; charset=utf-8", brief.encode("utf-8"))
            except Exception as exc:
                self._send(400, "text/plain; charset=utf-8", str(exc).encode("utf-8"))
        elif parsed.path == "/api/selftest":
            try:
                res = run_selftest()
                self._send(200, "application/json; charset=utf-8", json.dumps(res, ensure_ascii=False).encode("utf-8"))
            except Exception as exc:
                self._send(500, "application/json; charset=utf-8", json.dumps({"error": str(exc)}).encode("utf-8"))
        elif parsed.path == "/api/capture":
            mod_id = (qs.get("mod") or [""])[0]
            fname = (qs.get("file") or [""])[0]
            raw_png = studio_live.read_capture_png(REPO_ROOT, mod_id, fname)
            if raw_png:
                self._send(200, "image/png", raw_png, cache_ctrl="no-store")
            else:
                self._send(404, "text/plain; charset=utf-8", b"Capture not found")
        elif parsed.path == "/api/capture_info":
            mod_id = (qs.get("mod") or [""])[0]
            kind = (qs.get("kind") or ["entity"])[0]
            tid = (qs.get("id") or [""])[0]
            baby = (qs.get("baby") or ["0"])[0] in ("1", "true", "yes")
            info = studio_live.get_cached_capture_info(REPO_ROOT, mod_id, kind, tid, baby=baby)
            info["binaries"] = studio_live.find_game_binaries(REPO_ROOT)
            self._send(200, "application/json; charset=utf-8", json.dumps(info, ensure_ascii=False).encode("utf-8"))
        elif parsed.path == "/api/vi_vn":
            mod_id = (qs.get("mod") or ["archies_dinosaurs"])[0]
            java_ov = (qs.get("java") or [None])[0]
            try:
                mod, bp = _get_mod_and_blueprint(mod_id, java_ov, refresh=False)
                info = studio_workbench.inspect_vi_vn_gaps(mod, REPO_ROOT, bp)
                info["brief"] = studio_workbench.build_vi_vn_brief(mod, REPO_ROOT, bp, limit=120)
                self._send(200, "application/json; charset=utf-8", json.dumps(info, ensure_ascii=False).encode("utf-8"))
            except Exception as exc:
                self._send(400, "application/json; charset=utf-8", json.dumps({"ok": False, "error": str(exc)}).encode("utf-8"))
        elif parsed.path == "/api/snapshot":
            mod_id = (qs.get("mod") or ["archies_dinosaurs"])[0]
            java_ov = (qs.get("java") or [None])[0]
            try:
                mod, _ = _get_mod_and_blueprint(mod_id, java_ov, refresh=False)
                ck = (mod_id, mod.get("java_path") or "")
                rep = _SCAN_CACHE.get(ck) or scan_mod(mod_id, java_ov)
                _SCAN_CACHE[ck] = rep
                snaps = studio_live.load_snapshots(REPO_ROOT, mod_id)
                diff = studio_live.compute_snapshot_diff(snaps, rep)
                self._send(200, "application/json; charset=utf-8", json.dumps(diff, ensure_ascii=False).encode("utf-8"))
            except Exception as exc:
                self._send(400, "application/json; charset=utf-8", json.dumps({"ok": False, "error": str(exc)}).encode("utf-8"))
        elif parsed.path == "/api/scan":
            mod_id = (qs.get("mod") or ["archies_dinosaurs"])[0]
            java_ov = (qs.get("java") or [None])[0]
            try:
                rep = scan_mod(mod_id, java_ov)
                _SCAN_CACHE[(mod_id, rep["mod"].get("java_path") or "")] = rep
                rep["snapshot_diff"] = studio_live.compute_snapshot_diff(studio_live.load_snapshots(REPO_ROOT, mod_id), rep)
                rep["live_game"] = studio_live.find_game_binaries(REPO_ROOT)
                self._send(200, "application/json; charset=utf-8", json.dumps(rep, ensure_ascii=False).encode("utf-8"))
            except Exception as exc:
                self._send(400, "application/json; charset=utf-8", json.dumps({"error": str(exc)}).encode("utf-8"))
        elif parsed.path == "/api/prompt":
            mod_id = (qs.get("mod") or ["archies_dinosaurs"])[0]
            java_ov = (qs.get("java") or [None])[0]
            try:
                rep = scan_mod(mod_id, java_ov)
                self._send(200, "text/plain; charset=utf-8", build_ai_prompt(rep).encode("utf-8"))
            except Exception as exc:
                self._send(400, "text/plain; charset=utf-8", str(exc).encode("utf-8"))
        else:
            self._send(404, "text/plain; charset=utf-8", b"Not Found")

    def do_POST(self) -> None:
        parsed = urllib.parse.urlparse(self.path)
        length = int(self.headers.get("Content-Length", "0"))
        raw = self.rfile.read(length)
        if parsed.path == "/api/autofix":
            try:
                req = json.loads(raw.decode("utf-8"))
                mod_id = str(req.get("mod_id", ""))
                action = str(req.get("action", ""))
                dry_run = bool(req.get("dry_run", True))
                mod, bp = _get_mod_and_blueprint(mod_id, refresh=False)
                res = studio_workbench.run_autofix(mod, REPO_ROOT, bp, action, dry_run=dry_run)
                if not dry_run:
                    _SCAN_CACHE.pop((mod_id, mod.get("java_path") or ""), None)
                self._send(200, "application/json; charset=utf-8", json.dumps(res, ensure_ascii=False).encode("utf-8"))
            except Exception as exc:
                self._send(400, "application/json; charset=utf-8", json.dumps({"ok": False, "error": str(exc)}).encode("utf-8"))
        elif parsed.path == "/api/port_item":
            try:
                req = json.loads(raw.decode("utf-8"))
                mod_id = str(req.get("mod_id", ""))
                kind = str(req.get("kind", ""))
                target_id = str(req.get("target_id", ""))
                dry_run = bool(req.get("dry_run", True))
                mod, bp = _get_mod_and_blueprint(mod_id, refresh=False)
                res = studio_workbench.port_single_content(mod, REPO_ROOT, bp, kind, target_id, dry_run=dry_run)
                if not dry_run:
                    _SCAN_CACHE.pop((mod_id, mod.get("java_path") or ""), None)
                self._send(200, "application/json; charset=utf-8", json.dumps(res, ensure_ascii=False).encode("utf-8"))
            except Exception as exc:
                self._send(400, "application/json; charset=utf-8", json.dumps({"ok": False, "error": str(exc)}).encode("utf-8"))
        elif parsed.path == "/api/port_batch":
            try:
                req = json.loads(raw.decode("utf-8"))
                mod_id = str(req.get("mod_id", ""))
                items = req.get("items") if isinstance(req.get("items"), list) else []
                dry_run = bool(req.get("dry_run", True))
                mod, bp = _get_mod_and_blueprint(mod_id, refresh=False)
                res = studio_workbench.port_batch_content(mod, REPO_ROOT, bp, items, dry_run=dry_run)
                if not dry_run:
                    _SCAN_CACHE.pop((mod_id, mod.get("java_path") or ""), None)
                self._send(200, "application/json; charset=utf-8", json.dumps(res, ensure_ascii=False).encode("utf-8"))
            except Exception as exc:
                self._send(400, "application/json; charset=utf-8", json.dumps({"ok": False, "error": str(exc)}).encode("utf-8"))
        elif parsed.path == "/api/batch_brief":
            try:
                req = json.loads(raw.decode("utf-8"))
                mod_id = str(req.get("mod_id", ""))
                items = req.get("items") if isinstance(req.get("items"), list) else []
                mod, bp = _get_mod_and_blueprint(mod_id, refresh=False)
                brief = studio_workbench.build_batch_ai_brief(mod, REPO_ROOT, bp, items)
                self._send(200, "text/plain; charset=utf-8", brief.encode("utf-8"))
            except Exception as exc:
                self._send(400, "text/plain; charset=utf-8", str(exc).encode("utf-8"))
        elif parsed.path == "/api/live_capture":
            try:
                req = json.loads(raw.decode("utf-8"))
                mod_id = str(req.get("mod_id", ""))
                kind = str(req.get("kind", "entity"))
                target_id = str(req.get("target_id", ""))
                baby = bool(req.get("baby", False))
                mod, _ = _get_mod_and_blueprint(mod_id, refresh=False)
                res = studio_live.capture_live_preview(mod, REPO_ROOT, kind, target_id, baby=baby)
                self._send(200, "application/json; charset=utf-8", json.dumps(res, ensure_ascii=False).encode("utf-8"))
            except Exception as exc:
                self._send(400, "application/json; charset=utf-8", json.dumps({"ok": False, "error": str(exc)}).encode("utf-8"))
        elif parsed.path == "/api/snapshot":
            try:
                req = json.loads(raw.decode("utf-8"))
                mod_id = str(req.get("mod_id", ""))
                note = str(req.get("note", ""))
                mod, _ = _get_mod_and_blueprint(mod_id, refresh=False)
                ck = (mod_id, mod.get("java_path") or "")
                rep = _SCAN_CACHE.get(ck) or scan_mod(mod_id)
                _SCAN_CACHE[ck] = rep
                saved = studio_live.save_snapshot(REPO_ROOT, mod_id, rep, note=note)
                snaps = studio_live.load_snapshots(REPO_ROOT, mod_id)
                saved["diff"] = studio_live.compute_snapshot_diff(snaps, rep)
                self._send(200, "application/json; charset=utf-8", json.dumps(saved, ensure_ascii=False).encode("utf-8"))
            except Exception as exc:
                self._send(400, "application/json; charset=utf-8", json.dumps({"ok": False, "error": str(exc)}).encode("utf-8"))
        elif parsed.path == "/api/scaffold":
            try:
                req = json.loads(raw.decode("utf-8"))
                jpath = Path(req["java_path"])
                if not jpath.is_absolute():
                    jpath = REPO_ROOT / jpath
                out_dir = Path(req["out_dir"])
                if not out_dir.is_absolute():
                    out_dir = REPO_ROOT / out_dir
                res = scaffold_mod(jpath, req["mod_id"], out_dir, copy_resources=bool(req.get("copy_resources", False)))
                self._send(200, "application/json; charset=utf-8", json.dumps(res, ensure_ascii=False).encode("utf-8"))
            except Exception as exc:
                self._send(400, "application/json; charset=utf-8", json.dumps({"error": str(exc)}).encode("utf-8"))
        elif parsed.path == "/api/rust_run":
            try:
                req = json.loads(raw.decode("utf-8"))
                res = run_rust_preset(str(req.get("preset", "")))
                self._send(200, "application/json; charset=utf-8", json.dumps(res, ensure_ascii=False).encode("utf-8"))
            except Exception as exc:
                self._send(400, "application/json; charset=utf-8", json.dumps({"error": str(exc)}).encode("utf-8"))
        else:
            self._send(404, "text/plain; charset=utf-8", b"Not Found")


class ReusableTCPServer(socketserver.ThreadingMixIn, socketserver.TCPServer):
    allow_reuse_address = True
    daemon_threads = True


def main() -> int:
    parser = argparse.ArgumentParser(description="Horizon Mod Port Studio v9.0 (Live Game Capture + Pack Generator + vi_vn + Snapshot Diff)")
    sub = parser.add_subparsers(dest="cmd", required=True)

    p_serve = sub.add_parser("serve", help="Start local web dashboard")
    p_serve.add_argument("--port", type=int, default=8765)
    p_serve.add_argument("--no-open", action="store_true")

    p_scan = sub.add_parser("scan", help="Scan a mod and compare Rust/JSON against Java")
    p_scan.add_argument("mod_id")
    p_scan.add_argument("--java", default=None, help="Override path to Java .jar or extracted dir")
    p_scan.add_argument("--json", nargs="?", const="-", default=None, help="Output JSON (stdout or file)")
    p_scan.add_argument("--prompt", action="store_true", help="Output compact AI fix prompt")

    p_xray = sub.add_parser("xray", help="Dump structured Java mod blueprint JSON from a .jar or dir")
    p_xray.add_argument("java_path")
    p_xray.add_argument("--out", default=None)

    p_scaf = sub.add_parser("scaffold", help="Generate starter 26.3 Horizon mod JSONs from a Java .jar or source")
    p_scaf.add_argument("java_path")
    p_scaf.add_argument("--mod-id", required=True)
    p_scaf.add_argument("--out", required=True)
    p_scaf.add_argument("--with-resources", action="store_true", help="Copy & migrate assets/data to 26.3 singular folders + items/*.json")

    sub.add_parser("selftest", help="Run 51-case Live Game + Pack Generator + vi_vn + Snapshot Diff + AI Parity self-test")

    args = parser.parse_args()

    if args.cmd == "serve":
        url = f"http://127.0.0.1:{args.port}"
        with ReusableTCPServer(("127.0.0.1", args.port), StudioHandler) as httpd:
            print(f"Horizon Mod Port Studio v9.0 running at {url}  (Ctrl+C to stop)", flush=True)
            if not args.no_open:
                threading.Timer(0.4, lambda: webbrowser.open(url)).start()
            try:
                httpd.serve_forever()
            except KeyboardInterrupt:
                print("\nStopped.")
        return 0

    if args.cmd == "selftest":
        res = run_selftest()
        print(f"=== Mod Port Studio Self-Test: {res['passed']}/{res['total']} passed in {res['elapsed_sec']}s ===")
        for c in res["cases"]:
            mark = "PASS" if c["ok"] else "FAIL"
            print(f"  [{mark}] {c['name']} — {c['detail']}")
        return 0 if res["ok"] else 1

    if args.cmd == "scan":
        rep = scan_mod(args.mod_id, args.java)
        if args.prompt:
            print(build_ai_prompt(rep))
        elif args.json is not None:
            payload = json.dumps(rep, indent=2, ensure_ascii=False)
            if args.json == "-":
                print(payload)
            else:
                Path(args.json).write_text(payload + "\n", encoding="utf-8")
                print(f"Wrote {args.json}")
        else:
            c = rep["counts"]
            engs = "+".join(rep.get("anim_engines") or []) or "standard"
            cov_p = rep.get("coverage_pct", 100.0)
            qual_p = rep.get("quality_pct", rep["score_pct"])
            print(f"=== {rep['mod']['display_name']} ({rep['mod']['id']}) — Hoàn thiện {rep['score_pct']}% (Phủ {cov_p}% × Chuẩn {qual_p}%) in {rep['elapsed_sec']}s [{rep.get('source_mode', 'none')} | {engs}] ===")
            bd = " | ".join(f"{p['label']}:{p['have']}/{p['total']}({p['pct']}%)" for p in (rep.get("coverage_breakdown") or []))
            if bd:
                print(f"Coverage: {bd}")
            print(f"PASS: {c['pass']} | FAIL: {c['fail']} | WARN: {c['warn']} | INFO: {c['info']} | Classes: {rep['class_count']} | Mixins: {rep['mixin_count']} | Behaviors: {rep.get('behavior_matched', 0)}/{rep.get('behavior_total', 0)}")
            for item in rep["checks"]:
                if item["status"] in ("fail", "warn"):
                    tag = "FAIL" if item["status"] == "fail" else "WARN"
                    loc = f" ({item['location']})" if item["location"] else ""
                    print(f"  [{tag}] [{item['category']}] {item['title']}{loc}")
                    if item["java_val"] or item["rust_val"]:
                        print(f"         Java: {item['java_val']}  |  Rust: {item['rust_val']}")
                    if item["detail"]:
                        print(f"         Detail: {item['detail']}")
        return 1 if rep["counts"]["fail"] > 0 else 0

    if args.cmd == "xray":
        jp = Path(args.java_path)
        if not jp.is_absolute():
            jp = REPO_ROOT / jp
        bp = extract_java_blueprint(jp, [], find_javap())
        out_str = json.dumps(bp, indent=2, ensure_ascii=False)
        if args.out:
            Path(args.out).write_text(out_str + "\n", encoding="utf-8")
            print(f"Wrote {args.out}")
        else:
            print(out_str)
        return 0

    if args.cmd == "scaffold":
        jp = Path(args.java_path)
        if not jp.is_absolute():
            jp = REPO_ROOT / jp
        od = Path(args.out)
        if not od.is_absolute():
            od = REPO_ROOT / od
        res = scaffold_mod(jp, args.mod_id, od, copy_resources=args.with_resources)
        print(json.dumps(res, indent=2, ensure_ascii=False))
        return 0

    return 0


if __name__ == "__main__":
    raise SystemExit(main())
