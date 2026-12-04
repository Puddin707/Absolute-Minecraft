#!/usr/bin/env python3
"""Multi-mod parity auditor for Horizon built-in mods vs extracted `.local/*-java/` references.

Covers all 7 `horizon-mods/*/` packages and all 11 `builtin_*.rs` modules across:
- Registries (`entity_type`, `block`, `item`, `mob_effect`, `enchantment`, `attribute`,
  `particle_type`, `sound_event`)
- Attributes, hitboxes (`citadel.rs` / `pack1_models.rs`), AI goal coverage
- Recipes, loot tables, advancements, worldgen/structures, tags, biome modifiers
- Client presentation: models/blockstates (`.json`/`.astemirmodel`), animations
  (`.astemiranim`), `.mcmeta` strips, particles, `sounds.json` + `.ogg`, localization
  (`lang/*.json` + hardcoded UI string lint)

CI-safe: when `.local/` is absent (and `--require-local` is not set), runs Horizon-side
self-checks and skips Java reference comparisons gracefully with exit code 0.
"""

from __future__ import annotations

import argparse
import dataclasses
import json
import math
import os
import re
import shutil
import struct
import subprocess
import sys
import tomllib
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

if os.name == "nt":
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    if hasattr(sys.stderr, "reconfigure"):
        sys.stderr.reconfigure(encoding="utf-8", errors="replace")


@dataclass(frozen=True)
class ModSpec:
    mod_id: str
    namespaces: tuple[str, ...]
    horizon_mod_dir: str | None
    rust_files: tuple[str, ...]
    java_dir: str | None = None
    java_resource_roots: tuple[str, ...] = ()
    java_source_roots: tuple[str, ...] = ()
    java_class_root: str | None = None
    extra_asset_namespaces: tuple[str, ...] = ()


MOD_SPECS: tuple[ModSpec, ...] = (
    ModSpec(
        mod_id="alexsmobs",
        namespaces=("alexsmobs",),
        horizon_mod_dir="horizon-mods/alexsmobs",
        rust_files=(
            "crates/horizon-client/src/game/modding/builtin_alexs_mobs.rs",
            "crates/horizon-client/src/game/modding/builtin_alexs_mobs/falconry.rs",
            "crates/horizon-client/src/game/modding/builtin_alexs_mobs/pack1.rs",
        ),
        java_dir="alexsmobs-java",
        java_resource_roots=("src/main/resources",),
        java_source_roots=("src/main/java",),
    ),
    ModSpec(
        mod_id="archies_dinosaurs",
        namespaces=("ec_ad",),
        horizon_mod_dir="horizon-mods/archies_dinosaurs",
        rust_files=(
            "crates/horizon-client/src/game/modding/builtin_archies_dinosaurs.rs",
        ),
        java_dir="archies-dinosaurs-java/extracted",
        java_resource_roots=(".",),
        java_class_root="com/eternal_creations/archies_dino_mod",
    ),
    ModSpec(
        mod_id="artifacts",
        namespaces=("artifacts",),
        horizon_mod_dir="horizon-mods/artifacts",
        rust_files=(
            "crates/horizon-client/src/game/modding/builtin_artifacts.rs",
        ),
        java_dir="artifacts-java",
        java_resource_roots=(
            "common/src/generated/resources",
            "common/src/main/resources",
            "fabric/src/main/resources",
            "neoforge/src/main/resources",
        ),
        java_source_roots=(
            "common/src/main/java",
            "fabric/src/main/java",
            "neoforge/src/main/java",
        ),
    ),
    ModSpec(
        mod_id="carry_on",
        namespaces=("carryon",),
        horizon_mod_dir=None,
        rust_files=(
            "crates/horizon-client/src/game/modding/builtin_carry_on.rs",
        ),
        java_dir="carryon-java",
        java_resource_roots=("Common/src/main/resources",),
        java_source_roots=("Common/src/main/java",),
    ),
    ModSpec(
        mod_id="reliquified_artifacts",
        namespaces=("ramcompat", "reliquified_artifacts"),
        horizon_mod_dir="horizon-mods/reliquified_artifacts",
        rust_files=(
            "crates/horizon-client/src/game/modding/builtin_relics.rs",
            "crates/horizon-client/src/game/modding/builtin_relics_ui.rs",
        ),
        java_dir="ram-compat-java",
        java_resource_roots=("src/main/resources",),
        java_source_roots=("src/main/java",),
        extra_asset_namespaces=("relics",),
    ),
    ModSpec(
        mod_id="relics",
        namespaces=("relics",),
        horizon_mod_dir="horizon-mods/relics",
        rust_files=(
            "crates/horizon-client/src/game/modding/builtin_relics.rs",
            "crates/horizon-client/src/game/modding/builtin_relics_ui.rs",
        ),
        java_dir="relics-java",
        java_resource_roots=("src/main/resources",),
        java_source_roots=("src/main/java",),
    ),
    ModSpec(
        mod_id="waystones",
        namespaces=("waystones",),
        horizon_mod_dir="horizon-mods/waystones",
        rust_files=(
            "crates/horizon-client/src/game/modding/builtin_waystones.rs",
        ),
        java_dir="waystones-java/Waystones",
        java_resource_roots=(
            "common/src/generated/resources",
            "common/src/main/resources",
        ),
        java_source_roots=("common/src/main/java",),
    ),
    ModSpec(
        mod_id="curios",
        namespaces=("curios",),
        horizon_mod_dir="horizon-mods/curios",
        rust_files=(
            "crates/horizon-client/src/game/modding/builtin_curios.rs",
        ),
        java_dir=None,
    ),
    ModSpec(
        mod_id="apple_skin",
        namespaces=("appleskin",),
        horizon_mod_dir=None,
        rust_files=(
            "crates/horizon-client/src/game/modding/builtin_apple_skin.rs",
        ),
        java_dir=None,
    ),
    ModSpec(
        mod_id="ench_desc",
        namespaces=("enchdesc",),
        horizon_mod_dir=None,
        rust_files=(
            "crates/horizon-client/src/game/modding/builtin_ench_desc.rs",
        ),
        java_dir=None,
    ),
    ModSpec(
        mod_id="jei",
        namespaces=("jei",),
        horizon_mod_dir=None,
        rust_files=(
            "crates/horizon-client/src/game/modding/builtin_jei.rs",
        ),
        java_dir=None,
    ),
)

MOD_SPEC_MAP: dict[str, ModSpec] = {spec.mod_id: spec for spec in MOD_SPECS}

CATEGORY_GROUPS: dict[str, tuple[str, ...]] = {
    "registries": (
        "registries.entity_type",
        "registries.block",
        "registries.item",
        "registries.mob_effect",
        "registries.enchantment",
        "registries.attribute",
        "registries.particle_type",
        "registries.sound_event",
    ),
    "hitboxes": ("hitboxes", "attributes", "ai_goals_coverage"),
    "data": (
        "recipes",
        "loot_tables",
        "advancements",
        "worldgen_structures",
        "tags",
        "biome_modifiers",
    ),
    "assets": (
        "models_blockstates",
        "animations",
        "textures_mcmeta",
        "particles",
    ),
    "audio": ("sounds_ogg",),
    "localization": (
        "localization_keys",
        "ui_hardcoded_strings",
        "json_validity",
    ),
}

ALL_CATEGORIES: tuple[str, ...] = tuple(
    cat for cats in CATEGORY_GROUPS.values() for cat in cats
)

REGISTRY_KINDS: tuple[str, ...] = (
    "entity_type",
    "block",
    "item",
    "mob_effect",
    "enchantment",
    "attribute",
    "particle_type",
    "sound_event",
)

# Pre-baked Horizon helper variants that are intentional engine adaptations rather
# than missing-from-Java defects.
HORIZON_PREBAKED_EXTRAS: dict[str, dict[str, set[str]]] = {
    "waystones": {
        "block": {
            "waystone",
            "waystone_active",
            "waystone_top",
            "waystone_top_active",
        },
        "item": {
            "waystone",
            "waystone_active",
            "waystone_top",
            "waystone_top_active",
        },
        "models_blockstates": {
            "blockstates/waystone.json",
            "blockstates/waystone_active.json",
            "blockstates/waystone_top.json",
            "blockstates/waystone_top_active.json",
            "models/block/waystone_active.json",
            "models/block/waystone_top.json",
            "models/block/waystone_top_active.json",
        },
    },
}

# Java vanilla Attribute field -> minecraft attribute ID
JAVA_ATTR_TO_MC: dict[str, str] = {
    "MAX_HEALTH": "minecraft:max_health",
    "MOVEMENT_SPEED": "minecraft:movement_speed",
    "ATTACK_DAMAGE": "minecraft:attack_damage",
    "KNOCKBACK_RESISTANCE": "minecraft:knockback_resistance",
    "FOLLOW_RANGE": "minecraft:follow_range",
    "ARMOR": "minecraft:armor",
    "ARMOR_TOUGHNESS": "minecraft:armor_toughness",
    "ATTACK_KNOCKBACK": "minecraft:attack_knockback",
    "FLYING_SPEED": "minecraft:flying_speed",
    "SWIM_SPEED": "minecraft:swim_speed",
    "STEP_HEIGHT": "minecraft:step_height",
    "SCALE": "minecraft:scale",
}


@dataclass
class ExtractedFacts:
    registries: dict[str, set[str]] = field(
        default_factory=lambda: {k: set() for k in REGISTRY_KINDS}
    )
    hitboxes: dict[str, tuple[float, float]] = field(default_factory=dict)
    entity_attributes: dict[str, dict[str, float]] = field(default_factory=dict)
    ai_goals: dict[str, set[str]] = field(default_factory=dict)
    recipes: set[str] = field(default_factory=set)
    loot_tables: set[str] = field(default_factory=set)
    advancements: set[str] = field(default_factory=set)
    worldgen_structures: set[str] = field(default_factory=set)
    tags: set[str] = field(default_factory=set)
    biome_modifiers: set[str] = field(default_factory=set)
    models_blockstates: set[str] = field(default_factory=set)
    animations: set[str] = field(default_factory=set)
    textures_mcmeta: set[str] = field(default_factory=set)
    particles: set[str] = field(default_factory=set)
    sound_events_json: set[str] = field(default_factory=set)
    sounds_ogg: set[str] = field(default_factory=set)
    sound_ref_errors: list[str] = field(default_factory=list)
    lang_en_us_keys: set[str] = field(default_factory=set)
    lang_vi_vn_keys: set[str] = field(default_factory=set)
    json_errors: list[str] = field(default_factory=list)
    mcmeta_orphan_errors: list[str] = field(default_factory=list)
    ui_hardcoded_strings: list[str] = field(default_factory=list)
    particle_fallbacks: list[str] = field(default_factory=list)
    rust_entity_impls: set[str] = field(default_factory=set)


def strip_c_comments(text: str) -> str:
    """Remove // line comments and /* ... */ block comments while preserving string literals."""
    out: list[str] = []
    n = len(text)
    i = 0
    while i < n:
        ch = text[i]
        if ch in ('"', "'"):
            quote = ch
            out.append(ch)
            i += 1
            while i < n:
                c = text[i]
                out.append(c)
                if c == "\\" and i + 1 < n:
                    out.append(text[i + 1])
                    i += 2
                    continue
                i += 1
                if c == quote:
                    break
        elif ch == "/" and i + 1 < n and text[i + 1] == "/":
            i += 2
            while i < n and text[i] != "\n":
                i += 1
        elif ch == "/" and i + 1 < n and text[i + 1] == "*":
            i += 2
            while i < n:
                if text[i] == "*" and i + 1 < n and text[i + 1] == "/":
                    i += 2
                    break
                if text[i] == "\n":
                    out.append("\n")
                i += 1
            out.append(" ")
        else:
            out.append(ch)
            i += 1
    return "".join(out)


_RUST_CHAR_LIT_RE = re.compile(
    r"(?:[^'\\\n\r]|\\(?:[nrt0\\'\"abfv]|x[0-9a-fA-F]{2}|u\{[0-9a-fA-F_]+\}))'"
)


def strip_rust_comments(text: str) -> str:
    """Remove Rust // and nested /* ... */ comments while preserving lifetimes, char literals, and raw/normal strings."""
    out: list[str] = []
    n = len(text)
    i = 0
    while i < n:
        ch = text[i]
        # Raw / byte-raw / c-raw strings: r"...", r#"..."#, br#"..."#, cr#"..."#
        if ch in ("r", "b", "c") and (i == 0 or not (text[i - 1].isalnum() or text[i - 1] == "_")):
            j = i + 1 if ch in ("b", "c") and i + 1 < n and text[i + 1] == "r" else i
            if text[j] == "r":
                k = j + 1
                hashes = 0
                while k < n and text[k] == "#":
                    hashes += 1
                    k += 1
                if k < n and text[k] == '"':
                    end_delim = '"' + ("#" * hashes)
                    end_pos = text.find(end_delim, k + 1)
                    if end_pos != -1:
                        out.append(text[i : end_pos + len(end_delim)])
                        i = end_pos + len(end_delim)
                        continue
        if ch == '"':
            out.append(ch)
            i += 1
            while i < n:
                c = text[i]
                out.append(c)
                if c == "\\" and i + 1 < n:
                    out.append(text[i + 1])
                    i += 2
                    continue
                i += 1
                if c == '"':
                    break
        elif ch == "'":
            m = _RUST_CHAR_LIT_RE.match(text, i + 1)
            if m:
                out.append(text[i : m.end()])
                i = m.end()
            else:
                out.append(ch)
                i += 1
        elif ch == "/" and i + 1 < n and text[i + 1] == "/":
            i += 2
            while i < n and text[i] != "\n":
                i += 1
        elif ch == "/" and i + 1 < n and text[i + 1] == "*":
            depth = 1
            i += 2
            while i < n and depth > 0:
                if text[i] == "/" and i + 1 < n and text[i + 1] == "*":
                    depth += 1
                    i += 2
                elif text[i] == "*" and i + 1 < n and text[i + 1] == "/":
                    depth -= 1
                    i += 2
                else:
                    if text[i] == "\n":
                        out.append("\n")
                    i += 1
            out.append(" ")
        else:
            out.append(ch)
            i += 1
    return "".join(out)


_JAVA_FLOAT_RE = r"[+-]?(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][+-]?\d+)?"
_JAVA_FRAC_RE = re.compile(
    rf"({_JAVA_FLOAT_RE})\s*[fFdD]?\s*/\s*({_JAVA_FLOAT_RE})\s*[fFdD]?"
)


def eval_simple_float(expr: str) -> float | None:
    """Evaluate simple Java float literals or `A / B` fraction expressions like `14F / 16F`."""
    cleaned = expr.strip()
    m = _JAVA_FRAC_RE.fullmatch(cleaned)
    if m:
        num = float(m.group(1))
        den = float(m.group(2))
        return num / den if den != 0.0 else None
    if cleaned.endswith(("f", "F", "d", "D")):
        cleaned = cleaned[:-1].strip()
    try:
        return float(cleaned)
    except ValueError:
        return None


def _read_u1(buf: bytes, pos: int) -> tuple[int, int]:
    return buf[pos], pos + 1


def _read_u2(buf: bytes, pos: int) -> tuple[int, int]:
    return struct.unpack_from(">H", buf, pos)[0], pos + 2


def _read_u4(buf: bytes, pos: int) -> tuple[int, int]:
    return struct.unpack_from(">I", buf, pos)[0], pos + 4


def _decode_mutf8(raw: bytes) -> str:
    return raw.decode("utf-8", errors="replace")


@dataclass
class ClassFile:
    this_class: str
    constant_pool: list[Any]
    methods: list[dict[str, Any]]
    bootstrap_methods: list[tuple[int, list[int]]]

    def utf8(self, idx: int) -> str:
        if 0 < idx < len(self.constant_pool):
            val = self.constant_pool[idx]
            if isinstance(val, tuple) and val[0] == "Utf8":
                return val[1]
        return ""

    def class_name(self, idx: int) -> str:
        if 0 < idx < len(self.constant_pool):
            val = self.constant_pool[idx]
            if isinstance(val, tuple) and val[0] == "Class":
                return self.utf8(val[1])
        return ""

    def name_and_type(self, idx: int) -> tuple[str, str]:
        if 0 < idx < len(self.constant_pool):
            val = self.constant_pool[idx]
            if isinstance(val, tuple) and val[0] == "NameAndType":
                return self.utf8(val[1]), self.utf8(val[2])
        return "", ""

    def member_ref(self, idx: int) -> tuple[str, str, str]:
        if 0 < idx < len(self.constant_pool):
            val = self.constant_pool[idx]
            if isinstance(val, tuple) and val[0] in ("Fieldref", "Methodref", "InterfaceMethodref"):
                cls = self.class_name(val[1])
                name, desc = self.name_and_type(val[2])
                return cls, name, desc
        return "", "", ""

    def ldc_value(self, idx: int) -> Any:
        if 0 < idx < len(self.constant_pool):
            val = self.constant_pool[idx]
            if isinstance(val, tuple):
                tag = val[0]
                if tag == "String":
                    return self.utf8(val[1])
                if tag in ("Float", "Integer", "Long", "Double"):
                    return val[1]
                if tag == "Class":
                    return ("Class", self.utf8(val[1]))
        return None


def parse_classfile(data: bytes) -> ClassFile:
    """Pure-Python JVM `.class` file parser (magic 0xCAFEBABE)."""
    if len(data) < 10 or data[:4] != b"\xca\xfe\xba\xbe":
        raise ValueError("Invalid JVM class magic (expected 0xCAFEBABE)")
    pos = 8  # skip magic + minor + major
    cp_count, pos = _read_u2(data, pos)
    cp: list[Any] = [None] * cp_count
    idx = 1
    while idx < cp_count:
        tag, pos = _read_u1(data, pos)
        if tag == 1:  # Utf8
            length, pos = _read_u2(data, pos)
            cp[idx] = ("Utf8", _decode_mutf8(data[pos : pos + length]))
            pos += length
        elif tag == 3:  # Integer
            val = struct.unpack_from(">i", data, pos)[0]
            cp[idx] = ("Integer", val)
            pos += 4
        elif tag == 4:  # Float
            val = struct.unpack_from(">f", data, pos)[0]
            cp[idx] = ("Float", val)
            pos += 4
        elif tag == 5:  # Long
            val = struct.unpack_from(">q", data, pos)[0]
            cp[idx] = ("Long", val)
            pos += 8
            idx += 1
        elif tag == 6:  # Double
            val = struct.unpack_from(">d", data, pos)[0]
            cp[idx] = ("Double", val)
            pos += 8
            idx += 1
        elif tag in (7, 8, 16, 19, 20):  # Class, String, MethodType, Module, Package
            name_idx, pos = _read_u2(data, pos)
            tag_name = {
                7: "Class",
                8: "String",
                16: "MethodType",
                19: "Module",
                20: "Package",
            }[tag]
            cp[idx] = (tag_name, name_idx)
        elif tag in (9, 10, 11, 12, 17, 18):  # Refs, NameAndType, Dynamic, InvokeDynamic
            a, pos = _read_u2(data, pos)
            b, pos = _read_u2(data, pos)
            tag_name = {
                9: "Fieldref",
                10: "Methodref",
                11: "InterfaceMethodref",
                12: "NameAndType",
                17: "Dynamic",
                18: "InvokeDynamic",
            }[tag]
            cp[idx] = (tag_name, a, b)
        elif tag == 15:  # MethodHandle
            kind, pos = _read_u1(data, pos)
            ref_idx, pos = _read_u2(data, pos)
            cp[idx] = ("MethodHandle", kind, ref_idx)
        else:
            raise ValueError(f"Unsupported constant pool tag {tag} at cp[{idx}]")
        idx += 1

    _access_flags, pos = _read_u2(data, pos)
    this_idx, pos = _read_u2(data, pos)
    _super_idx, pos = _read_u2(data, pos)
    iface_count, pos = _read_u2(data, pos)
    pos += iface_count * 2

    def _skip_attributes(p: int) -> tuple[dict[str, bytes], int]:
        count, p = _read_u2(data, p)
        attrs: dict[str, bytes] = {}
        for _ in range(count):
            name_i, p = _read_u2(data, p)
            length, p = _read_u4(data, p)
            name = ""
            if 0 < name_i < len(cp) and isinstance(cp[name_i], tuple) and cp[name_i][0] == "Utf8":
                name = cp[name_i][1]
            attrs[name] = data[p : p + length]
            p += length
        return attrs, p

    # Fields
    field_count, pos = _read_u2(data, pos)
    for _ in range(field_count):
        pos += 6  # access, name, descriptor
        _, pos = _skip_attributes(pos)

    # Methods
    method_count, pos = _read_u2(data, pos)
    methods: list[dict[str, Any]] = []
    for _ in range(method_count):
        m_access, pos = _read_u2(data, pos)
        m_name_i, pos = _read_u2(data, pos)
        m_desc_i, pos = _read_u2(data, pos)
        attrs, pos = _skip_attributes(pos)
        code_bytes = b""
        if "Code" in attrs and len(attrs["Code"]) >= 8:
            code_len = struct.unpack_from(">I", attrs["Code"], 4)[0]
            code_bytes = attrs["Code"][8 : 8 + code_len]
        m_name = cp[m_name_i][1] if 0 < m_name_i < len(cp) and cp[m_name_i] else ""
        m_desc = cp[m_desc_i][1] if 0 < m_desc_i < len(cp) and cp[m_desc_i] else ""
        methods.append(
            {
                "access": m_access,
                "name": m_name,
                "desc": m_desc,
                "code": code_bytes,
            }
        )

    class_attrs, _ = _skip_attributes(pos)
    bootstrap_methods: list[tuple[int, list[int]]] = []
    if "BootstrapMethods" in class_attrs:
        bm = class_attrs["BootstrapMethods"]
        bm_count, bpos = _read_u2(bm, 0)
        for _ in range(bm_count):
            mh_idx, bpos = _read_u2(bm, bpos)
            arg_count, bpos = _read_u2(bm, bpos)
            args: list[int] = []
            for _ in range(arg_count):
                a, bpos = _read_u2(bm, bpos)
                args.append(a)
            bootstrap_methods.append((mh_idx, args))

    cf = ClassFile(
        this_class="",
        constant_pool=cp,
        methods=methods,
        bootstrap_methods=bootstrap_methods,
    )
    cf.this_class = cf.class_name(this_idx)
    return cf


def _disassemble_opcodes(cf: ClassFile, code: bytes) -> list[tuple[int, str, Any]]:
    """Decode key JVM bytecode opcodes (`ldc`, `fconst`, `get/putstatic`, `invoke*`)."""
    ops: list[tuple[int, str, Any]] = []
    pc = 0
    n = len(code)
    while pc < n:
        op = code[pc]
        # Fixed 1-byte opcodes of interest
        if op == 0x0B:
            ops.append((pc, "fconst", 0.0))
            pc += 1
        elif op == 0x0C:
            ops.append((pc, "fconst", 1.0))
            pc += 1
        elif op == 0x0D:
            ops.append((pc, "fconst", 2.0))
            pc += 1
        elif op == 0x0E:
            ops.append((pc, "dconst", 0.0))
            pc += 1
        elif op == 0x0F:
            ops.append((pc, "dconst", 1.0))
            pc += 1
        elif 0x02 <= op <= 0x08:  # iconst_m1..5
            ops.append((pc, "iconst", op - 3))
            pc += 1
        elif op == 0x10:  # bipush
            val = struct.unpack_from(">b", code, pc + 1)[0] if pc + 1 < n else 0
            ops.append((pc, "bipush", val))
            pc += 2
        elif op == 0x11:  # sipush
            val = struct.unpack_from(">h", code, pc + 1)[0] if pc + 2 < n else 0
            ops.append((pc, "sipush", val))
            pc += 3
        elif op == 0x12:  # ldc
            idx = code[pc + 1] if pc + 1 < n else 0
            ops.append((pc, "ldc", cf.ldc_value(idx)))
            pc += 2
        elif op == 0x13:  # ldc_w
            idx = struct.unpack_from(">H", code, pc + 1)[0] if pc + 2 < n else 0
            ops.append((pc, "ldc", cf.ldc_value(idx)))
            pc += 3
        elif op == 0x14:  # ldc2_w
            idx = struct.unpack_from(">H", code, pc + 1)[0] if pc + 2 < n else 0
            ops.append((pc, "ldc2", cf.ldc_value(idx)))
            pc += 3
        elif op in (0x15, 0x16, 0x17, 0x18, 0x19, 0x36, 0x37, 0x38, 0x39, 0x3A, 0xA9, 0xBC):
            pc += 2
        elif op in (0x84,):  # iinc
            pc += 3
        elif op in (0x99, 0x9A, 0x9B, 0x9C, 0x9D, 0x9E, 0x9F, 0xA0, 0xA1, 0xA2, 0xA3, 0xA4, 0xA5, 0xA6, 0xA7, 0xA8, 0xC6, 0xC7):
            pc += 3
        elif op in (0xB2, 0xB3, 0xB4, 0xB5):  # getstatic, putstatic, getfield, putfield
            idx = struct.unpack_from(">H", code, pc + 1)[0] if pc + 2 < n else 0
            name = {0xB2: "getstatic", 0xB3: "putstatic", 0xB4: "getfield", 0xB5: "putfield"}[op]
            ops.append((pc, name, cf.member_ref(idx)))
            pc += 3
        elif op in (0xB6, 0xB7, 0xB8):  # invokevirtual, invokespecial, invokestatic
            idx = struct.unpack_from(">H", code, pc + 1)[0] if pc + 2 < n else 0
            name = {0xB6: "invokevirtual", 0xB7: "invokespecial", 0xB8: "invokestatic"}[op]
            ops.append((pc, name, cf.member_ref(idx)))
            pc += 3
        elif op == 0xB9:  # invokeinterface
            idx = struct.unpack_from(">H", code, pc + 1)[0] if pc + 4 < n else 0
            ops.append((pc, "invokeinterface", cf.member_ref(idx)))
            pc += 5
        elif op == 0xBA:  # invokedynamic
            idx = struct.unpack_from(">H", code, pc + 1)[0] if pc + 4 < n else 0
            ops.append((pc, "invokedynamic", idx))
            pc += 5
        elif op in (0xBB, 0xBD, 0xC0, 0xC1):  # new, anewarray, checkcast, instanceof
            idx = struct.unpack_from(">H", code, pc + 1)[0] if pc + 2 < n else 0
            if op == 0xBB:
                ops.append((pc, "new", cf.class_name(idx)))
            pc += 3
        elif op == 0xC5:  # multianewarray
            pc += 4
        elif op in (0xC8, 0xC9):  # goto_w, jsr_w
            pc += 5
        elif op == 0xAA:  # tableswitch
            pad = (4 - ((pc + 1) % 4)) % 4
            base = pc + 1 + pad
            if base + 12 <= n:
                low, high = struct.unpack_from(">ii", code, base + 4)
                count = max(0, high - low + 1)
                pc = base + 12 + count * 4
            else:
                break
        elif op == 0xAB:  # lookupswitch
            pad = (4 - ((pc + 1) % 4)) % 4
            base = pc + 1 + pad
            if base + 8 <= n:
                npairs = struct.unpack_from(">i", code, base + 4)[0]
                pc = base + 8 + max(0, npairs) * 8
            else:
                break
        elif op == 0xC4:  # wide
            if pc + 1 < n and code[pc + 1] == 0x84:
                pc += 6
            else:
                pc += 4
        else:
            pc += 1
    return ops


def _resolve_bootstrap_target_method(cf: ClassFile, indy_cp_idx: int) -> str | None:
    if not (0 < indy_cp_idx < len(cf.constant_pool)):
        return None
    entry = cf.constant_pool[indy_cp_idx]
    if not isinstance(entry, tuple) or entry[0] != "InvokeDynamic":
        return None
    bm_idx = entry[1]
    if bm_idx >= len(cf.bootstrap_methods):
        return None
    _, args = cf.bootstrap_methods[bm_idx]
    for arg_cp in args:
        if 0 < arg_cp < len(cf.constant_pool):
            val = cf.constant_pool[arg_cp]
            if isinstance(val, tuple) and val[0] == "MethodHandle":
                cls, name, _ = cf.member_ref(val[2])
                if cls == cf.this_class:
                    return name
    return None


def _extract_sized_from_method(cf: ClassFile, method_name: str) -> tuple[float, float] | None:
    for m in cf.methods:
        if m["name"] != method_name or not m["code"]:
            continue
        ops = _disassemble_opcodes(cf, m["code"])
        floats: list[float] = []
        for _, op, arg in ops:
            if op in ("ldc", "fconst") and isinstance(arg, (int, float)):
                floats.append(float(arg))
            elif op == "invokevirtual" and isinstance(arg, tuple) and arg[1] in ("method_17687", "sized"):
                if len(floats) >= 2:
                    return (round(floats[-2], 4), round(floats[-1], 4))
    return None


def extract_classfile_facts(
    class_root: Path,
    facts: ExtractedFacts,
    use_javap: bool = True,
) -> None:
    """Extract registry IDs, hitboxes, stats, and AI goals from JVM `.class` files."""
    block_field_to_id: dict[str, str] = {}

    def _read_cf(rel: str) -> ClassFile | None:
        p = class_root / rel
        if not p.is_file():
            return None
        return parse_classfile(p.read_bytes())

    # 1. Blocks
    cf_blocks = _read_cf("common/block/ADBlocks.class")
    if cf_blocks:
        for m in cf_blocks.methods:
            if m["name"] == "<clinit>":
                ops = _disassemble_opcodes(cf_blocks, m["code"])
                last_str: str | None = None
                pending_id: str | None = None
                for _, op, arg in ops:
                    if op == "ldc" and isinstance(arg, str):
                        last_str = arg
                    elif op == "invokestatic" and isinstance(arg, tuple) and "registerBlock" in arg[1]:
                        if last_str:
                            facts.registries["block"].add(last_str)
                            pending_id = last_str
                            last_str = None
                    elif op == "putstatic" and isinstance(arg, tuple) and pending_id:
                        block_field_to_id[arg[1]] = pending_id
                        pending_id = None

    # 2. Items (direct registerItem + block items via ADBlocks.<FIELD>)
    cf_items = _read_cf("common/items/ADItems.class")
    if cf_items:
        for m in cf_items.methods:
            if m["name"] == "<clinit>":
                ops = _disassemble_opcodes(cf_items, m["code"])
                last_str = None
                last_block_field: str | None = None
                for _, op, arg in ops:
                    if op == "ldc" and isinstance(arg, str):
                        last_str = arg
                    elif op == "getstatic" and isinstance(arg, tuple) and arg[0].endswith("/ADBlocks"):
                        last_block_field = arg[1]
                    elif op == "invokeinterface" and isinstance(arg, tuple) and arg[1] == "registerItem":
                        if last_str:
                            facts.registries["item"].add(last_str)
                            last_str = None
                    elif (
                        op == "invokestatic"
                        and isinstance(arg, tuple)
                        and arg[1] in ("registerBlock", "registerTotem")
                    ):
                        if last_block_field and last_block_field in block_field_to_id:
                            facts.registries["item"].add(block_field_to_id[last_block_field])
                            last_block_field = None

    # 3. Entities + Hitboxes
    cf_entities = _read_cf("common/entity/ADEntityTypes.class")
    if cf_entities:
        for m in cf_entities.methods:
            if m["name"] == "<clinit>":
                ops = _disassemble_opcodes(cf_entities, m["code"])
                last_str = None
                indy_targets: list[str] = []
                for _, op, arg in ops:
                    if op == "ldc" and isinstance(arg, str):
                        last_str = arg
                        indy_targets.clear()
                    elif op == "invokedynamic" and isinstance(arg, int):
                        target = _resolve_bootstrap_target_method(cf_entities, arg)
                        if target:
                            indy_targets.append(target)
                    elif op == "invokestatic" and isinstance(arg, tuple) and arg[1] == "register":
                        if last_str:
                            facts.registries["entity_type"].add(last_str)
                            for target in indy_targets:
                                dims = _extract_sized_from_method(cf_entities, target)
                                if dims:
                                    facts.hitboxes[last_str] = dims
                                    break
                        last_str = None
                        indy_targets.clear()

    # 4. Mob effects, Particles, Sounds
    simple_registries = (
        ("common/effect/ADMobEffects.class", "mob_effect", "registerMobEffect"),
        ("common/particle/ADParticles.class", "particle_type", "registerParticleEmitterType"),
        ("common/sound/ADSoundEvents.class", "sound_event", "register"),
    )
    for rel_path, kind, _ in simple_registries:
        cf = _read_cf(rel_path)
        if not cf:
            continue
        for m in cf.methods:
            if m["name"] == "<clinit>":
                ops = _disassemble_opcodes(cf, m["code"])
                last_str = None
                for _, op, arg in ops:
                    if op == "ldc" and isinstance(arg, str):
                        last_str = arg
                    elif op in ("invokestatic", "invokeinterface") and isinstance(arg, tuple):
                        mname = arg[1]
                        if "register" in mname and last_str:
                            val = last_str
                            if kind == "sound_event":
                                if mname == "registerMobSound":
                                    val = f"mob.{val}"
                                elif mname == "registerItemSound":
                                    val = f"item.{val}"
                            facts.registries[kind].add(val)
                            last_str = None

    # 5. Mob AI goals & attributes from entity/AI/actions `.class` files
    mob_root = class_root / "common" / "entity" / "mob"
    if mob_root.is_dir():
        for cls_path in sorted(mob_root.rglob("*.class")):
            if not cls_path.name.endswith(("Entity.class", "AI.class", "Actions.class")):
                continue
            rel_parts = cls_path.relative_to(mob_root).parts
            if not rel_parts:
                continue
            entity_id = rel_parts[0]
            cf_mob = parse_classfile(cls_path.read_bytes())
            for m in cf_mob.methods:
                if not m["code"]:
                    continue
                ops = _disassemble_opcodes(cf_mob, m["code"])
                mname = m["name"]
                # Goal/Action classes instantiated inside registerGoals / setupAI / lambdas
                if mname in ("method_5959", "registerGoals", "setupAI") or mname.startswith("lambda$"):
                    for _, op, arg in ops:
                        if op == "new" and isinstance(arg, str):
                            cls_simple = arg.rsplit("/", 1)[-1]
                            if any(tok in cls_simple for tok in ("Goal", "Action", "Target", "Attack")):
                                facts.ai_goals.setdefault(entity_id, set()).add(cls_simple)
                # Brain behavior classes instantiated inside makeBrain / init*Activity
                if (
                    mname in ("method_18868", "makeBrain")
                    or (mname.startswith("init") and mname.endswith("Activity"))
                ):
                    for _, op, arg in ops:
                        if (
                            op == "new"
                            and isinstance(arg, str)
                            and arg.startswith("com/eternal_creations/archies_dino_mod/")
                        ):
                            cls_simple = arg.rsplit("/", 1)[-1]
                            if not cls_simple.endswith(("State", "Settings", "Navigation", "Control")):
                                facts.ai_goals.setdefault(entity_id, set()).add(cls_simple)
                # DEFAULT_STATS: EntityStats(speed, [flyingSpeed], health, kb, armor, follow, atk, atkKb)
                if mname == "<clinit>" and cls_path.name.endswith("Entity.class"):
                    doubles: list[float] = []
                    for _, op, arg in ops:
                        if op in ("dconst", "ldc2") and isinstance(arg, (int, float)):
                            doubles.append(float(arg))
                        elif op == "invokespecial" and isinstance(arg, tuple) and "EntityStats" in arg[0]:
                            desc = arg[2]
                            if desc == "(DDDDDDD)V" and len(doubles) >= 7:
                                vals = doubles[-7:]
                                facts.entity_attributes[entity_id] = {
                                    "minecraft:movement_speed": vals[0],
                                    "minecraft:max_health": vals[1],
                                    "minecraft:knockback_resistance": vals[2],
                                    "minecraft:armor": vals[3],
                                    "minecraft:follow_range": vals[4],
                                    "minecraft:attack_damage": vals[5],
                                }
                                doubles.clear()
                            elif desc == "(DDDDDDDD)V" and len(doubles) >= 8:
                                vals = doubles[-8:]
                                facts.entity_attributes[entity_id] = {
                                    "minecraft:movement_speed": vals[0],
                                    "minecraft:flying_speed": vals[1],
                                    "minecraft:max_health": vals[2],
                                    "minecraft:knockback_resistance": vals[3],
                                    "minecraft:armor": vals[4],
                                    "minecraft:follow_range": vals[5],
                                    "minecraft:attack_damage": vals[6],
                                }
                                doubles.clear()

    # Optional `javap` enrichment for any `.class` attributes not captured
    javap = shutil.which("javap") if use_javap else None
    if javap and cf_entities is None:
        # Fallback if class layout ever changed
        entity_cls = class_root / "common/entity/ADEntityTypes.class"
        if entity_cls.is_file():
            res = subprocess.run(
                [javap, "-c", "-p", str(entity_cls)],
                capture_output=True,
                text=True,
                check=False,
            )
            if res.returncode == 0:
                for m in re.finditer(r'// String ([a-z0-9_./-]+)', res.stdout):
                    facts.registries["entity_type"].add(m.group(1))


def _expand_waystones_discriminated(src_root: Path, facts: ExtractedFacts) -> None:
    """Expand Balm discriminated blocks/items from Waystone/Sharestone/Portstone/WarpStoneTypes."""
    type_files = {
        "WaystoneTypes": "api/WaystoneTypes.java",
        "SharestoneTypes": "api/SharestoneTypes.java",
        "PortstoneTypes": "api/PortstoneTypes.java",
        "WarpStoneTypes": "api/WarpStoneTypes.java",
    }
    type_values: dict[str, list[str]] = {}
    for key, rel in type_files.items():
        matches = list(src_root.rglob(Path(rel).name))
        if not matches:
            continue
        text = strip_c_comments(matches[0].read_text(encoding="utf-8", errors="replace"))
        vals = re.findall(r'new\s+Builtin\w+Type\s*\(\s*"([a-z0-9_]+)"', text)
        type_values[key] = vals

    for t in type_values.get("WaystoneTypes", []):
        name = f"{t}_waystone"
        facts.registries["block"].add(name)
        facts.registries["item"].add(name)
    for t in type_values.get("SharestoneTypes", []):
        name = f"{t}_sharestone"
        facts.registries["block"].add(name)
        facts.registries["item"].add(name)
    for t in type_values.get("PortstoneTypes", []):
        name = "portstone" if t == "unscoped" else f"{t}_portstone"
        facts.registries["block"].add(name)
        facts.registries["item"].add(name)
    for t in type_values.get("WarpStoneTypes", []):
        name = "warp_stone" if t == "unscoped" else f"{t}_warp_stone"
        facts.registries["item"].add(name)


def _find_matching_paren(text: str, open_idx: int) -> int:
    """Return index of matching ')' for text[open_idx] == '(', respecting strings/char literals."""
    n = len(text)
    depth = 1
    i = open_idx + 1
    while i < n and depth > 0:
        ch = text[i]
        if ch in ("r", "b", "c") and (i == 0 or not (text[i - 1].isalnum() or text[i - 1] == "_")):
            j = i + 1 if ch in ("b", "c") and i + 1 < n and text[i + 1] == "r" else i
            if text[j] == "r":
                k = j + 1
                hashes = 0
                while k < n and text[k] == "#":
                    hashes += 1
                    k += 1
                if k < n and text[k] == '"':
                    end_delim = '"' + ("#" * hashes)
                    end_pos = text.find(end_delim, k + 1)
                    if end_pos != -1:
                        i = end_pos + len(end_delim)
                        continue
        if ch == '"':
            i += 1
            while i < n:
                if text[i] == "\\" and i + 1 < n:
                    i += 2
                    continue
                if text[i] == '"':
                    i += 1
                    break
                i += 1
            continue
        if ch == "'":
            cm = _RUST_CHAR_LIT_RE.match(text, i + 1)
            if cm:
                i = cm.end()
                continue
        if ch == "(":
            depth += 1
        elif ch == ")":
            depth -= 1
            if depth == 0:
                return i
        i += 1
    return n - 1


def _camel_to_snake_entity(class_name: str) -> str:
    s = re.sub(r"^Entity", "", class_name)
    s = re.sub(r"Entity$", "", s)
    s = re.sub(r"([a-z0-9])([A-Z])", r"\1_\2", s)
    return s.lower()


def extract_java_source_facts(
    spec: ModSpec,
    java_root: Path,
    facts: ExtractedFacts,
) -> None:
    """Extract registries, hitboxes, attributes, and AI goals from `.java` sources."""
    for src_rel in spec.java_source_roots:
        src_root = java_root / src_rel
        if not src_root.is_dir():
            continue

        if spec.mod_id == "waystones":
            _expand_waystones_discriminated(src_root, facts)

        for java_file in sorted(src_root.rglob("*.java")):
            raw = java_file.read_text(encoding="utf-8", errors="replace")
            text = strip_c_comments(raw)
            fname = java_file.name

            # --- Registry files ---
            if fname in ("AMEntityRegistry.java", "ModEntityTypes.java", "RelicsEntities.java"):
                reg_matches = list(
                    re.finditer(
                        r'(?:DEF_REG|ENTITY_TYPES|ENTITIES)\.register\(\s*"([a-z0-9_./-]+)"\s*,',
                        text,
                    )
                )
                for idx, m in enumerate(reg_matches):
                    eid = m.group(1)
                    facts.registries["entity_type"].add(eid)
                    open_paren = text.find("(", m.start())
                    call_end = (
                        _find_matching_paren(text, open_paren) + 1
                        if open_paren != -1
                        else m.end()
                    )
                    if idx + 1 < len(reg_matches):
                        call_end = min(call_end, reg_matches[idx + 1].start())
                    tail = text[m.end() : call_end]
                    sm = re.search(r'\.sized\(\s*([^,]+?)\s*,\s*([^)]+?)\s*\)', tail)
                    if sm:
                        w = eval_simple_float(sm.group(1))
                        h = eval_simple_float(sm.group(2))
                        if w is not None and h is not None:
                            facts.hitboxes[eid] = (round(w, 4), round(h, 4))

            if fname in ("AMBlockRegistry.java", "RelicsBlocks.java", "ModBlocks.java"):
                for m in re.finditer(
                    r'registerBlockAndItem\(\s*"([a-z0-9_./-]+)"\s*,', text
                ):
                    bid = m.group(1)
                    facts.registries["block"].add(bid)
                    facts.registries["item"].add(bid)
                for m in re.finditer(
                    r'(?:DEF_REG|BLOCKS)\.register\(\s*"([a-z0-9_./-]+)"\s*,', text
                ):
                    bid = m.group(1)
                    facts.registries["block"].add(bid)
                    if fname == "RelicsBlocks.java" and "ITEMS.register(block.getId().getPath()" in text:
                        facts.registries["item"].add(bid)
                if fname == "ModBlocks.java":
                    for m in re.finditer(
                        r'blocks\.register\(\s*"([a-z0-9_./-]+)"\s*,([^;]*)', text
                    ):
                        bid = m.group(1)
                        facts.registries["block"].add(bid)
                        if ".withDefaultItem(" in m.group(2) or ".withItems(" in m.group(2):
                            facts.registries["item"].add(bid)

            if fname in ("AMItemRegistry.java", "ModItems.java", "RelicsItems.java", "ItemRegistry.java"):
                for m in re.finditer(
                    r'(?:DEF_REG|ITEMS)\.register\(\s*"([a-z0-9_./-]+)"\s*,', text
                ):
                    facts.registries["item"].add(m.group(1))
                if fname == "ModItems.java":
                    for m in re.finditer(
                        r'(?:items\.register|(?<![.\w])register)\(\s*"([a-z0-9_./-]+)"\s*[,)]',
                        text,
                    ):
                        facts.registries["item"].add(m.group(1))
                if fname == "AMItemRegistry.java":
                    for m in re.finditer(r'registerPatternItem\(\s*"([a-z0-9_]+)"', text):
                        facts.registries["item"].add(f"banner_pattern_{m.group(1)}")
                    if '"dimensional_carver_shard_"' in text:
                        for idx in range(11):
                            facts.registries["item"].add(f"dimensional_carver_shard_{idx}")

            if fname in ("AMEffectRegistry.java", "ModMobEffects.java", "RelicsMobEffects.java"):
                for m in re.finditer(
                    r'(?:EFFECT_DEF_REG|MOB_EFFECTS|EFFECTS)\.register\(\s*"([a-z0-9_./-]+)"\s*,',
                    text,
                ):
                    facts.registries["mob_effect"].add(m.group(1))
                if fname == "ModMobEffects.java":
                    for m in re.finditer(r'(?<![.\w])register\(\s*"([a-z0-9_./-]+)"\s*[,)]', text):
                        facts.registries["mob_effect"].add(m.group(1))

            if fname == "AMEnchantmentRegistry.java":
                for m in re.finditer(r'DEF_REG\.register\(\s*"([a-z0-9_./-]+)"\s*,', text):
                    facts.registries["enchantment"].add(m.group(1))

            if fname == "ModAttributes.java":
                for m in re.finditer(
                    r'(?:createAttribute|createPlayerAttribute|ATTRIBUTES\.register)\(\s*"([a-z0-9_./-]+)"\s*[,)]',
                    text,
                ):
                    facts.registries["attribute"].add(m.group(1))
                if "SWIM_SPEED" in text:
                    facts.registries["attribute"].add("swim_speed")

            if fname in ("AMParticleRegistry.java", "RelicsParticles.java"):
                for m in re.finditer(
                    r'(?:DEF_REG|PARTICLES)\.register\(\s*"([a-z0-9_./-]+)"\s*,', text
                ):
                    facts.registries["particle_type"].add(m.group(1))

            if fname in ("AMSoundRegistry.java", "ModSoundEvents.java", "RelicsSounds.java"):
                for m in re.finditer(
                    r'(?:createSoundEvent|SOUNDS\.register|(?<![.\w])register)\(\s*"([a-z0-9_./-]+)"\s*[,)]',
                    text,
                ):
                    facts.registries["sound_event"].add(m.group(1))

            # --- Entity attributes & AI goals ---
            if ("Entity" in fname or "Mob" in fname) and (
                "bakeAttributes" in text or "createMobAttributes" in text or "createAttributes" in text
            ):
                eid = _camel_to_snake_entity(fname.removesuffix(".java"))
                for am in re.finditer(
                    r'\.add\(\s*Attributes\.([A-Z_]+)\s*,\s*([+-]?(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][+-]?\d+)?)[fFdD]?\s*\)',
                    text,
                ):
                    attr_key = JAVA_ATTR_TO_MC.get(am.group(1))
                    if attr_key:
                        facts.entity_attributes.setdefault(eid, {})[attr_key] = float(am.group(2))

            if "registerGoals" in text:
                eid = _camel_to_snake_entity(fname.removesuffix(".java"))
                for gm in re.finditer(
                    r'(?:goalSelector|targetSelector)\.addGoal\(\s*\d+\s*,\s*new\s+([A-Za-z0-9_$.]+)',
                    text,
                ):
                    facts.ai_goals.setdefault(eid, set()).add(gm.group(1))


def _record_asset_or_data_file(
    rel_posix: str,
    target_namespaces: set[str],
    extra_asset_namespaces: set[str],
    facts: ExtractedFacts,
    is_horizon: bool = False,
) -> None:
    """Classify a normalized `assets/...` or `data/...` path into `facts`."""
    parts = rel_posix.split("/")
    if len(parts) < 3:
        return
    top, ns = parts[0], parts[1]
    sub = "/".join(parts[2:])

    if top == "data":
        # External tags (e.g. curios/tags/..., minecraft/tags/...)
        if ns not in target_namespaces:
            if parts[2] == "tags" and len(parts) >= 5:
                tag_kind = parts[3]
                norm_kind = {
                    "blocks": "block",
                    "items": "item",
                    "entity_types": "entity_type",
                }.get(tag_kind, tag_kind)
                tag_rest = "/".join(parts[4:])
                facts.tags.add(f"{ns}/{norm_kind}/{tag_rest}")
            return

        if sub.startswith(("recipe/", "recipes/")) and sub.endswith(".json"):
            rest = sub.split("/", 1)[1]
            facts.recipes.add(f"{ns}/{rest}")
        elif sub.startswith(("loot_table/", "loot_tables/")) and sub.endswith(".json"):
            rest = sub.split("/", 1)[1]
            facts.loot_tables.add(f"{ns}/{rest}")
        elif sub.startswith(("advancement/", "advancements/")) and sub.endswith(".json"):
            rest = sub.split("/", 1)[1]
            facts.advancements.add(f"{ns}/{rest}")
        elif sub.startswith(("worldgen/", "structure/", "structures/")):
            rest = sub.replace("structures/", "structure/", 1)
            facts.worldgen_structures.add(f"{ns}/{rest}")
        elif sub.startswith(("forge/biome_modifier/", "neoforge/biome_modifier/", "lithostitched/worldgen_modifier/")):
            rest = sub.split("biome_modifier/", 1)[-1] if "biome_modifier/" in sub else sub.split("worldgen_modifier/", 1)[-1]
            facts.biome_modifiers.add(f"{ns}/{rest}")
        elif parts[2] == "tags" and len(parts) >= 5:
            tag_kind = parts[3]
            norm_kind = {
                "blocks": "block",
                "items": "item",
                "entity_types": "entity_type",
            }.get(tag_kind, tag_kind)
            tag_rest = "/".join(parts[4:])
            facts.tags.add(f"{ns}/{norm_kind}/{tag_rest}")
        elif sub.startswith("enchantment/") and sub.endswith(".json"):
            facts.registries["enchantment"].add(sub.split("/", 1)[1].removesuffix(".json"))

    elif top == "assets":
        allowed_ns = target_namespaces | extra_asset_namespaces
        if ns not in allowed_ns:
            return
        if sub.startswith("blockstates/") and sub.endswith(".json"):
            facts.models_blockstates.add(f"{ns}/{sub}")
        elif sub.startswith("models/") and sub.endswith((".json", ".astemirmodel")):
            norm = sub.removesuffix(".astemirmodel") + ".json" if sub.endswith(".astemirmodel") else sub
            facts.models_blockstates.add(f"{ns}/{norm}")
        elif sub.startswith("animations/") and sub.endswith(".astemiranim"):
            facts.animations.add(f"{ns}/{sub}")
        elif sub.startswith("textures/") and sub.endswith(".png"):
            facts.textures_mcmeta.add(f"{ns}/{sub}")
        elif sub.startswith("textures/") and sub.endswith(".png.mcmeta"):
            facts.textures_mcmeta.add(f"{ns}/{sub}")
        elif sub.startswith("particles/") and sub.endswith(".json"):
            facts.particles.add(f"{ns}/{sub}")
        elif sub.startswith("sounds/") and sub.endswith(".ogg"):
            facts.sounds_ogg.add(f"{ns}/{sub}")


ASTEMIR_MAGIC = b"ASTEMIR-MODEL-1"


def extract_astemir_json_text(raw: bytes) -> str:
    """Extract UTF-8 JSON payload from plain or binary `ASTEMIR-MODEL-1` `.astemirmodel` data."""
    if not raw.startswith(ASTEMIR_MAGIC):
        return raw.decode("utf-8")
    pos = len(ASTEMIR_MAGIC)

    def _read_u32() -> int:
        nonlocal pos
        if pos + 4 > len(raw):
            raise ValueError("truncated ASTEMIR-MODEL-1 header")
        val = struct.unpack_from("<I", raw, pos)[0]
        pos += 4
        return val

    tex_count = _read_u32()
    if len(raw) - pos < tex_count * 8 + 4:
        raise ValueError("truncated ASTEMIR-MODEL-1 texture table")
    for _ in range(tex_count):
        name_len = _read_u32()
        if pos + name_len > len(raw):
            raise ValueError("truncated ASTEMIR-MODEL-1 texture name")
        raw[pos : pos + name_len].decode("utf-8")
        pos += name_len
        data_len = _read_u32()
        if pos + data_len > len(raw):
            raise ValueError("truncated ASTEMIR-MODEL-1 texture data")
        pos += data_len

    json_len = _read_u32()
    if pos + json_len > len(raw):
        raise ValueError("truncated ASTEMIR-MODEL-1 JSON payload")
    if pos + json_len != len(raw):
        raise ValueError(
            f"unexpected {len(raw) - (pos + json_len)} trailing bytes after ASTEMIR-MODEL-1 JSON payload"
        )
    return raw[pos : pos + json_len].decode("utf-8")


def validate_astemir_model_doc(doc: Any) -> str | None:
    """Validate Astemir model JSON schema, returning an error message or None."""
    if not isinstance(doc, dict):
        return "Astemir model root must be a JSON object"
    tw = doc.get("texture_width")
    th = doc.get("texture_height")
    if (
        not isinstance(tw, (int, float))
        or isinstance(tw, bool)
        or not math.isfinite(tw)
        or tw <= 0
        or not isinstance(th, (int, float))
        or isinstance(th, bool)
        or not math.isfinite(th)
        or th <= 0
    ):
        return "Astemir model requires positive texture_width and texture_height"
    bones = doc.get("bones")
    if not isinstance(bones, list) or not bones:
        return "Astemir model `bones` must be a non-empty array"
    for i, bone in enumerate(bones):
        if not isinstance(bone, dict) or not isinstance(bone.get("name"), str) or not bone["name"]:
            return f"Astemir bone[{i}] missing non-empty string `name`"
    anims = doc.get("animations")
    if anims is not None:
        if isinstance(anims, list):
            for i, anim in enumerate(anims):
                if (
                    not isinstance(anim, dict)
                    or not isinstance(anim.get("name"), str)
                    or not anim["name"]
                ):
                    return f"Astemir animations[{i}] missing non-empty string `name`"
        elif isinstance(anims, dict):
            for k, v in anims.items():
                if not isinstance(k, str) or not k or not isinstance(v, dict):
                    return f"Astemir animation {k!r} must be an object"
        else:
            return "Astemir `animations` must be array or object"
    return None


def validate_astemir_anim_doc(doc: Any) -> str | None:
    """Validate Astemir animation JSON schema, returning an error message or None."""
    if isinstance(doc, list):
        if not doc:
            return "Astemir animations list must not be empty"
        for i, anim in enumerate(doc):
            if (
                not isinstance(anim, dict)
                or not isinstance(anim.get("name"), str)
                or not anim["name"]
                or not isinstance(anim.get("bones"), dict)
            ):
                return f"Astemir animations[{i}] missing `name` or `bones` object"
        return None
    if isinstance(doc, dict):
        if not doc:
            return "Astemir animations object must not be empty"
        for k, v in doc.items():
            if not isinstance(k, str) or not k or not isinstance(v, dict) or not isinstance(v.get("bones"), dict):
                return f"Astemir animation {k!r} missing `bones` object"
        return None
    return "Astemir animation root must be array or object"


_RL_NS_RE = re.compile(r"^[a-z0-9_.-]+$")
_RL_PATH_RE = re.compile(r"^[a-z0-9/._-]+$")


def _is_valid_sound_resource_location(raw_name: str) -> bool:
    """Return True iff `raw_name` is a valid Minecraft ResourceLocation (`[ns:]path`)."""
    if ":" in raw_name:
        ns_part, path_part = raw_name.split(":", 1)
        return bool(_RL_NS_RE.fullmatch(ns_part) and _RL_PATH_RE.fullmatch(path_part))
    return bool(_RL_PATH_RE.fullmatch(raw_name))


def extract_resource_tree(
    roots: list[Path],
    target_namespaces: set[str],
    extra_asset_namespaces: set[str],
    facts: ExtractedFacts,
    validate_json_and_refs: bool = False,
    display_root: Path | None = None,
) -> None:
    """Walk ordered resource roots (merging multi-loader trees) into `facts`."""
    sounds_json_merged: dict[str, dict[str, Any]] = {}
    en_us_merged: dict[str, str] = {}
    vi_vn_merged: dict[str, str] = {}

    for root in roots:
        if not root.is_dir():
            continue
        for file_path in sorted(root.rglob("*")):
            if not file_path.is_file():
                continue
            rel = file_path.relative_to(root).as_posix()
            if rel.startswith(".cache/") or "/.cache/" in rel:
                continue

            parts = rel.split("/")
            suffix = file_path.suffix.lower()
            disp = (
                file_path.relative_to(display_root).as_posix()
                if display_root
                else rel
            )

            if validate_json_and_refs and suffix in (
                ".json",
                ".astemirmodel",
                ".astemiranim",
                ".mcmeta",
            ):
                try:
                    raw_bytes = file_path.read_bytes()
                    if suffix == ".astemirmodel":
                        doc = json.loads(extract_astemir_json_text(raw_bytes))
                        err = validate_astemir_model_doc(doc)
                        if err:
                            facts.json_errors.append(f"{disp}: {err}")
                    elif suffix == ".astemiranim":
                        doc = json.loads(raw_bytes.decode("utf-8"))
                        err = validate_astemir_anim_doc(doc)
                        if err:
                            facts.json_errors.append(f"{disp}: {err}")
                    else:
                        doc = json.loads(raw_bytes.decode("utf-8"))
                        if (
                            suffix == ".json"
                            and len(parts) >= 5
                            and parts[0] == "assets"
                            and parts[2] == "models"
                            and parts[3] in ("entity", "attachable")
                        ):
                            err = validate_astemir_model_doc(doc)
                            if err:
                                facts.json_errors.append(f"{disp}: {err}")
                except Exception as exc:  # noqa: BLE001
                    facts.json_errors.append(f"{disp}: {exc}")

            if (
                validate_json_and_refs
                and suffix == ".mcmeta"
                and file_path.name.lower() != "pack.mcmeta"
            ):
                companion = file_path.with_name(file_path.name.removesuffix(".mcmeta"))
                if not companion.is_file():
                    facts.mcmeta_orphan_errors.append(disp)

            _record_asset_or_data_file(
                rel,
                target_namespaces,
                extra_asset_namespaces,
                facts,
                is_horizon=validate_json_and_refs,
            )

            if len(parts) >= 3 and parts[0] == "assets" and parts[1] in target_namespaces:
                ns = parts[1]
                sub = "/".join(parts[2:])
                if sub == "sounds.json":
                    try:
                        doc = json.loads(file_path.read_text(encoding="utf-8"))
                        if isinstance(doc, dict):
                            sounds_json_merged.setdefault(ns, {}).update(doc)
                        elif validate_json_and_refs:
                            facts.json_errors.append(f"{disp}: sounds.json root must be a JSON object")
                    except Exception:  # noqa: BLE001
                        pass
                elif sub == "lang/en_us.json":
                    try:
                        doc = json.loads(file_path.read_text(encoding="utf-8"))
                        if isinstance(doc, dict):
                            for k, v in doc.items():
                                if isinstance(v, str):
                                    en_us_merged[k] = v
                    except Exception:  # noqa: BLE001
                        pass
                elif sub == "lang/vi_vn.json":
                    try:
                        doc = json.loads(file_path.read_text(encoding="utf-8"))
                        if isinstance(doc, dict):
                            for k, v in doc.items():
                                if isinstance(v, str):
                                    vi_vn_merged[k] = v
                    except Exception:  # noqa: BLE001
                        pass

    for ns, events in sounds_json_merged.items():
        for event_name in events:
            facts.sound_events_json.add(f"{ns}:{event_name}")

    if validate_json_and_refs:
        for ns, events in sounds_json_merged.items():
            for event_name, entry in events.items():
                if not isinstance(entry, dict):
                    facts.json_errors.append(
                        f"{ns}/sounds.json event {event_name}: entry must be a JSON object"
                    )
                    continue
                sounds_val = entry.get("sounds", [])
                if not isinstance(sounds_val, list):
                    facts.json_errors.append(
                        f"{ns}/sounds.json event {event_name}: `sounds` must be a JSON array"
                    )
                    continue
                for item in sounds_val:
                    if isinstance(item, str):
                        if not item:
                            facts.json_errors.append(
                                f"{ns}/sounds.json event {event_name}: `sounds` string element must be non-empty"
                            )
                            continue
                        raw_name, kind = item, "file"
                    elif isinstance(item, dict):
                        raw_name = item.get("name")
                        if not isinstance(raw_name, str) or not raw_name:
                            facts.json_errors.append(
                                f"{ns}/sounds.json event {event_name}: `sounds` object element requires a non-empty string `name`"
                            )
                            continue
                        kind = item.get("type", "file")
                        if not isinstance(kind, str) or kind not in ("file", "event"):
                            facts.json_errors.append(
                                f"{ns}/sounds.json event {event_name}: `sounds` object element `type` must be 'file' or 'event'"
                            )
                            continue
                    else:
                        facts.json_errors.append(
                            f"{ns}/sounds.json event {event_name}: `sounds` element must be a string or object"
                        )
                        continue
                    if not _is_valid_sound_resource_location(raw_name):
                        facts.json_errors.append(
                            f"{ns}/sounds.json event {event_name}: invalid sound resource location `{raw_name}`"
                        )
                        continue
                    if kind == "event":
                        tns, tpath = raw_name.split(":", 1) if ":" in raw_name else ("minecraft", raw_name)
                        if tns in target_namespaces and f"{tns}:{tpath}" not in facts.sound_events_json:
                            facts.sound_ref_errors.append(
                                f"{ns}/sounds.json event {event_name} -> missing event {tns}:{tpath}"
                            )
                        continue
                    sns, spath = raw_name.split(":", 1) if ":" in raw_name else (ns, raw_name)
                    if sns in target_namespaces:
                        expected_ogg = f"{sns}/sounds/{spath}.ogg"
                        if expected_ogg not in facts.sounds_ogg:
                            facts.sound_ref_errors.append(
                                f"{ns}/sounds.json event {event_name} -> missing {expected_ogg}"
                            )

    facts.lang_en_us_keys.update(en_us_merged.keys())
    facts.lang_vi_vn_keys.update(vi_vn_merged.keys())


def _extract_rust_hitboxes_and_impls(repo_root: Path) -> tuple[dict[str, tuple[float, float]], set[str]]:
    """Parse `citadel.rs`, `pack1_models.rs`, `species.rs` for Horizon entity hitboxes and IDs."""
    hitboxes: dict[str, tuple[float, float]] = {}
    impls: set[str] = set()

    for rel in (
        "crates/horizon-client/src/mobs/citadel.rs",
        "crates/horizon-client/src/mobs/citadel/pack1_models.rs",
    ):
        p = repo_root / rel
        if not p.is_file():
            continue
        text = p.read_text(encoding="utf-8", errors="replace")
        for m in re.finditer(
            r'"([a-z0-9_]+:[a-z0-9_./-]+)"\s*=>\s*(?:Some\()?\(\s*([0-9.]+)\s*,\s*([0-9.]+)\s*,\s*([0-9.]+)\s*\)',
            text,
        ):
            hitboxes[m.group(1)] = (float(m.group(2)), float(m.group(3)))
            impls.add(m.group(1))
        for m in re.finditer(r'"([a-z0-9_]+:[a-z0-9_./-]+)"', text):
            if "is_citadel_type" in text[max(0, m.start() - 400) : m.start()]:
                impls.add(m.group(1))

    species_p = repo_root / "crates/horizon-client/src/mobs/species.rs"
    if species_p.is_file():
        text = species_p.read_text(encoding="utf-8", errors="replace")
        for m in re.finditer(r'def!\(\s*\w+\s*,\s*"([a-z0-9_]+:[a-z0-9_./-]+)"', text):
            impls.add(m.group(1))

    return hitboxes, impls


_UI_NON_TEXT_CALL_RE = re.compile(
    r"(?:(?:[A-Za-z_][A-Za-z0-9_]*::)*(?:lang::(?:get|tr|tr_fmt)|tr_waystone_fmt)|starts_with|ends_with|strip_prefix|strip_suffix|contains|trim_end_matches|trim_start_matches|matches!)\s*\("
)
_UI_CALL_HEAD_RE = re.compile(
    r"(Text::literal|Text::legacy|batch\.text|draw_text\w*)\s*\("
)
_STRING_LIT_RE = re.compile(r'"((?:[^"\\]|\\.)*)"')


def _split_top_level_args(args_text: str) -> list[str]:
    args: list[str] = []
    n = len(args_text)
    i = 0
    start = 0
    p_depth = 0
    b_depth = 0
    c_depth = 0
    while i < n:
        ch = args_text[i]
        if ch in ("r", "b", "c") and (i == 0 or not (args_text[i - 1].isalnum() or args_text[i - 1] == "_")):
            j = i + 1 if ch in ("b", "c") and i + 1 < n and args_text[i + 1] == "r" else i
            if args_text[j] == "r":
                k = j + 1
                hashes = 0
                while k < n and args_text[k] == "#":
                    hashes += 1
                    k += 1
                if k < n and args_text[k] == '"':
                    end_delim = '"' + ("#" * hashes)
                    end_pos = args_text.find(end_delim, k + 1)
                    if end_pos != -1:
                        i = end_pos + len(end_delim)
                        continue
        if ch == '"':
            i += 1
            while i < n:
                if args_text[i] == "\\" and i + 1 < n:
                    i += 2
                    continue
                if args_text[i] == '"':
                    i += 1
                    break
                i += 1
            continue
        if ch == "'":
            cm = _RUST_CHAR_LIT_RE.match(args_text, i + 1)
            if cm:
                i = cm.end()
                continue
        if ch == "(":
            p_depth += 1
        elif ch == ")":
            p_depth = max(0, p_depth - 1)
        elif ch == "[":
            b_depth += 1
        elif ch == "]":
            b_depth = max(0, b_depth - 1)
        elif ch == "{":
            c_depth += 1
        elif ch == "}":
            c_depth = max(0, c_depth - 1)
        elif ch == "," and p_depth == 0 and b_depth == 0 and c_depth == 0:
            args.append(args_text[start:i])
            start = i + 1
        i += 1
    args.append(args_text[start:])
    return args


def _mask_non_ui_expr(expr: str) -> str:
    """Mask balanced-paren lang/predicate calls and `== "..."` comparisons, preserving newlines."""
    out: list[str] = []
    pos = 0
    n = len(expr)
    while pos < n:
        m = _UI_NON_TEXT_CALL_RE.search(expr, pos)
        if not m:
            out.append(expr[pos:])
            break
        out.append(expr[pos : m.start()])
        close_idx = _find_matching_paren(expr, m.end() - 1)
        masked = "".join("\n" if c == "\n" else " " for c in expr[m.start() : close_idx + 1])
        out.append(masked)
        pos = close_idx + 1
    masked_calls = "".join(out)
    pieces: list[str] = []
    last = 0
    for lm in _STRING_LIT_RE.finditer(masked_calls):
        before = masked_calls[: lm.start()]
        after = masked_calls[lm.end() :]
        is_cmp = bool(
            re.search(r"(?:==|!=)\s*$", before)
            or re.match(r"^\s*(?:==|!=)", after)
        )
        if is_cmp:
            pieces.append(masked_calls[last : lm.start()])
            pieces.append("".join("\n" if c == "\n" else " " for c in lm.group(0)))
            last = lm.end()
    pieces.append(masked_calls[last:])
    return "".join(pieces)


def _is_hardcoded_ui_literal(raw_lit: str) -> bool:
    cleaned = re.sub(r"(?:§|\\u\{0*[aA]7\})[0-9a-fA-Fk-oK-OrR]?", "", raw_lit)
    cleaned = re.sub(r"\\u\{[0-9a-fA-F_]+\}", "", cleaned)
    cleaned = re.sub(r"\\x[0-9a-fA-F]{2}", "", cleaned)
    cleaned = re.sub(r"""\\[ntr0\\'"]""", " ", cleaned)
    cleaned = re.sub(r"\{[^}]*\}", "", cleaned)
    stripped = cleaned.strip()
    if stripped in {"km"}:
        return False
    if re.fullmatch(r"[a-z0-9_]+(?:\.[a-z0-9_]+)+", stripped):
        return False
    letters = re.findall(r"[^\W\d_]", cleaned, flags=re.UNICODE)
    return len(letters) >= 2


def _extract_let_rhs(text: str, call_start: int, var_name: str) -> tuple[int, str] | None:
    window_start = max(0, call_start - 1200)
    window = text[window_start:call_start]
    matches = list(
        re.finditer(rf"\blet\s+(?:mut\s+)?{re.escape(var_name)}\b[^=;]*=\s*", window)
    )
    if not matches:
        return None
    m = matches[-1]
    rhs_abs_start = window_start + m.end()
    n = call_start
    i = rhs_abs_start
    brace_depth = 0
    paren_depth = 0
    bracket_depth = 0
    while i < n:
        ch = text[i]
        if ch == '"':
            i += 1
            while i < n:
                if text[i] == "\\" and i + 1 < n:
                    i += 2
                    continue
                if text[i] == '"':
                    i += 1
                    break
                i += 1
            continue
        if ch == "'":
            cm = _RUST_CHAR_LIT_RE.match(text, i + 1)
            if cm:
                i = cm.end()
                continue
        if ch == "{":
            brace_depth += 1
        elif ch == "}":
            brace_depth = max(0, brace_depth - 1)
        elif ch == "(":
            paren_depth += 1
        elif ch == ")":
            paren_depth = max(0, paren_depth - 1)
        elif ch == "[":
            bracket_depth += 1
        elif ch == "]":
            bracket_depth = max(0, bracket_depth - 1)
        elif ch == ";" and brace_depth == 0 and paren_depth == 0 and bracket_depth == 0:
            return rhs_abs_start, text[rhs_abs_start:i]
        i += 1
    return None


def scan_hardcoded_ui_strings(rust_path: Path, rel_label: str) -> list[str]:
    """Find hardcoded user-facing literals in `Text::literal`/`Text::legacy`/`batch.text`/`draw_text*`."""
    if not rust_path.is_file():
        return []
    text = strip_rust_comments(rust_path.read_text(encoding="utf-8", errors="replace"))
    hits: list[str] = []
    seen_hits: set[tuple[int, str]] = set()

    for m in _UI_CALL_HEAD_RE.finditer(text):
        head = m.group(1)
        open_idx = m.end() - 1
        close_idx = _find_matching_paren(text, open_idx)
        args_text = text[open_idx + 1 : close_idx]
        args = _split_top_level_args(args_text)
        if head in ("Text::literal", "Text::legacy"):
            if not args:
                continue
            target_arg = args[0]
            arg_abs_offset = open_idx + 1
        elif head == "batch.text":
            if len(args) < 2:
                continue
            target_arg = args[1]
            arg_abs_offset = open_idx + 1 + len(args[0]) + 1
        else:
            target_arg = args_text
            arg_abs_offset = open_idx + 1

        var_m = re.fullmatch(r"\s*&?\s*([A-Za-z_][A-Za-z0-9_]*)\s*", target_arg)
        if var_m:
            resolved = _extract_let_rhs(text, m.start(), var_m.group(1))
            if not resolved:
                continue
            expr_offset, expr_text = resolved
        else:
            expr_offset, expr_text = arg_abs_offset, target_arg

        masked_expr = _mask_non_ui_expr(expr_text)
        for lm in _STRING_LIT_RE.finditer(masked_expr):
            raw_lit = lm.group(1)
            if _is_hardcoded_ui_literal(raw_lit):
                abs_pos = expr_offset + lm.start()
                line_no = text[:abs_pos].count("\n") + 1
                key = (line_no, raw_lit)
                if key not in seen_hits:
                    seen_hits.add(key)
                    hits.append(f"{rel_label}:{line_no}: {raw_lit!r}")
    return hits


def extract_horizon_facts(
    spec: ModSpec,
    repo_root: Path,
    rust_hitboxes: dict[str, tuple[float, float]],
    rust_impls: set[str],
) -> ExtractedFacts:
    facts = ExtractedFacts()
    ns_set = set(spec.namespaces)
    extra_ns_set = set(spec.extra_asset_namespaces)

    for eid in rust_impls:
        ns, name = eid.split(":", 1) if ":" in eid else ("", eid)
        if ns in ns_set:
            facts.rust_entity_impls.add(name)
            if eid in rust_hitboxes:
                facts.hitboxes[name] = rust_hitboxes[eid]

    if spec.horizon_mod_dir:
        mod_dir = repo_root / spec.horizon_mod_dir
        toml_path = mod_dir / "horizon-mod.toml"
        if toml_path.is_file():
            try:
                manifest = tomllib.loads(toml_path.read_text(encoding="utf-8"))
                for extra_ns in manifest.get("namespaces", []):
                    ns_set.add(extra_ns)
            except Exception as exc:  # noqa: BLE001
                facts.json_errors.append(f"{spec.horizon_mod_dir}/horizon-mod.toml: {exc}")
        else:
            facts.json_errors.append(f"Missing {spec.horizon_mod_dir}/horizon-mod.toml")

        if mod_dir.is_dir():
            extract_resource_tree(
                [mod_dir],
                ns_set,
                extra_ns_set,
                facts,
                validate_json_and_refs=True,
                display_root=repo_root,
            )
            # Parse `data/<ns>/horizon/<kind>/*.json`
            data_dir = mod_dir / "data"
            if data_dir.is_dir():
                for ns in ns_set:
                    hdir = data_dir / ns / "horizon"
                    if not hdir.is_dir():
                        continue
                    for kind in REGISTRY_KINDS:
                        kdir = hdir / kind
                        if not kdir.is_dir():
                            continue
                        for jf in sorted(kdir.rglob("*.json")):
                            entry_id = jf.relative_to(kdir).with_suffix("").as_posix()
                            facts.registries[kind].add(entry_id)
                            if kind == "block":
                                try:
                                    bdoc = json.loads(jf.read_text(encoding="utf-8"))
                                    if isinstance(bdoc, dict) and bdoc.get("item", True) is True:
                                        facts.registries["item"].add(entry_id)
                                except Exception:  # noqa: BLE001
                                    pass
                            elif kind == "entity_type":
                                try:
                                    doc = json.loads(jf.read_text(encoding="utf-8"))
                                    attrs = doc.get("attributes", {})
                                    if isinstance(attrs, dict) and attrs:
                                        facts.entity_attributes[entry_id] = {
                                            k: float(v)
                                            for k, v in attrs.items()
                                            if isinstance(v, (int, float))
                                        }
                                except Exception:  # noqa: BLE001
                                    pass

    # Rust builtin files checks (hardcoded UI strings, ParticleType fallbacks, Rust-side goals/items)
    for rel_rust in spec.rust_files:
        rp = repo_root / rel_rust
        if not rp.is_file():
            continue
        facts.ui_hardcoded_strings.extend(scan_hardcoded_ui_strings(rp, rel_rust))
        rtext = strip_rust_comments(rp.read_text(encoding="utf-8", errors="replace"))
        for pm in re.finditer(r"ParticleType::([A-Za-z0-9_]+)", rtext):
            facts.particle_fallbacks.append(f"{rel_rust}: ParticleType::{pm.group(1)}")
        # Track mod-specific AI tick functions in Rust (e.g. `tick_grizzly_bear`, `tick_therimoss`)
        for fm in re.finditer(r"fn\s+tick_([a-z0-9_]+)\s*\(", rtext):
            entity_guess = fm.group(1)
            facts.ai_goals.setdefault(entity_guess, set()).add(f"rust:{fm.group(1)}")
        # Also detect Horizon-implemented blocks/items in builtin_*.rs when horizon_mod_dir is absent or partial
        for ns in ns_set:
            for im in re.finditer(rf'"{re.escape(ns)}:([a-z0-9_./-]+)"', rtext):
                # Do not blindly inflate registry counts; only record sound events if `emit_sound`/`play`
                ctx = rtext[max(0, im.start() - 40) : im.start()]
                if "emit_sound(" in ctx or ".play(" in ctx:
                    facts.registries["sound_event"].add(im.group(1))

    # Include `sounds.json` keys into Horizon `sound_event` registry coverage when present
    for ev in facts.sound_events_json:
        if ":" in ev:
            facts.registries["sound_event"].add(ev.split(":", 1)[1])

    return facts


def extract_java_facts(spec: ModSpec, local_dir: Path) -> ExtractedFacts:
    facts = ExtractedFacts()
    if not spec.java_dir:
        return facts
    java_root = local_dir / spec.java_dir
    if not java_root.is_dir():
        return facts

    ns_set = set(spec.namespaces)
    extra_ns_set = set(spec.extra_asset_namespaces)
    res_roots = [java_root / rel for rel in spec.java_resource_roots]
    extract_resource_tree(
        res_roots,
        ns_set,
        extra_ns_set,
        facts,
        validate_json_and_refs=False,
    )
    if spec.java_source_roots:
        extract_java_source_facts(spec, java_root, facts)
    if spec.java_class_root:
        extract_classfile_facts(java_root / spec.java_class_root, facts)

    # Include Java sounds.json keys into Java sound_event set if not already extracted
    for ev in facts.sound_events_json:
        if ":" in ev:
            facts.registries["sound_event"].add(ev.split(":", 1)[1])
    return facts


def _compare_sets(
    java_set: set[str],
    horizon_set: set[str],
    allowed_extras: set[str] | None = None,
) -> dict[str, Any]:
    missing = sorted(java_set - horizon_set)
    extras = sorted(horizon_set - java_set - (allowed_extras or set()))
    prebaked = sorted((horizon_set - java_set) & (allowed_extras or set()))
    status = "pass" if not missing else "fail"
    res: dict[str, Any] = {
        "status": status,
        "java_count": len(java_set),
        "horizon_count": len(horizon_set),
        "missing": missing,
        "mismatched": [],
        "horizon_extra": extras,
    }
    if prebaked:
        res["horizon_prebaked"] = prebaked
    return res


def _normalize_resource_set(items: set[str], namespaces: tuple[str, ...]) -> set[str]:
    """Strip single primary namespace prefix for cleaner diff display while preserving multi-ns."""
    if len(namespaces) == 1:
        prefix = f"{namespaces[0]}/"
        return {x.removeprefix(prefix) for x in items}
    return items


def audit_mod(
    spec: ModSpec,
    repo_root: Path,
    local_dir: Path,
    rust_hitboxes: dict[str, tuple[float, float]],
    rust_impls: set[str],
    selected_categories: set[str],
) -> dict[str, Any]:
    horizon = extract_horizon_facts(spec, repo_root, rust_hitboxes, rust_impls)
    has_java_ref = spec.java_dir is not None and (local_dir / spec.java_dir).is_dir()
    java = extract_java_facts(spec, local_dir) if has_java_ref else ExtractedFacts()

    categories: dict[str, dict[str, Any]] = {}
    prebaked = HORIZON_PREBAKED_EXTRAS.get(spec.mod_id, {})

    def _na_or_skip(horizon_count: int) -> dict[str, Any]:
        return {
            "status": "na" if spec.java_dir is None else "skip",
            "java_count": 0,
            "horizon_count": horizon_count,
            "missing": [],
            "mismatched": [],
            "horizon_extra": [],
        }

    # 1. Registries
    for kind in REGISTRY_KINDS:
        cat_name = f"registries.{kind}"
        if cat_name not in selected_categories:
            continue
        h_set = set(horizon.registries[kind])
        if kind == "entity_type":
            h_set |= horizon.rust_entity_impls
        if not has_java_ref:
            categories[cat_name] = _na_or_skip(len(h_set))
        else:
            categories[cat_name] = _compare_sets(
                java.registries[kind],
                h_set,
                prebaked.get(kind),
            )

    # 2. Hitboxes
    if "hitboxes" in selected_categories:
        if not has_java_ref:
            categories["hitboxes"] = _na_or_skip(len(horizon.hitboxes))
        else:
            missing_hb: list[str] = []
            mismatched_hb: list[dict[str, Any]] = []
            for eid, j_dims in sorted(java.hitboxes.items()):
                if eid not in horizon.hitboxes:
                    missing_hb.append(eid)
                else:
                    h_dims = horizon.hitboxes[eid]
                    if abs(j_dims[0] - h_dims[0]) > 1e-3 or abs(j_dims[1] - h_dims[1]) > 1e-3:
                        mismatched_hb.append(
                            {
                                "entity": eid,
                                "java": list(j_dims),
                                "horizon": list(h_dims),
                            }
                        )
            categories["hitboxes"] = {
                "status": "pass" if not missing_hb and not mismatched_hb else "fail",
                "java_count": len(java.hitboxes),
                "horizon_count": len(horizon.hitboxes),
                "missing": missing_hb,
                "mismatched": mismatched_hb,
                "horizon_extra": sorted(set(horizon.hitboxes) - set(java.hitboxes)),
            }

    # 3. Attributes
    if "attributes" in selected_categories:
        if not has_java_ref:
            categories["attributes"] = _na_or_skip(len(horizon.entity_attributes))
        else:
            missing_attr: list[str] = []
            mismatched_attr: list[dict[str, Any]] = []
            for eid, j_attrs in sorted(java.entity_attributes.items()):
                h_attrs = horizon.entity_attributes.get(eid)
                if h_attrs is None:
                    missing_attr.append(eid)
                    continue
                diffs: dict[str, Any] = {}
                for k, jv in sorted(j_attrs.items()):
                    hv = h_attrs.get(k)
                    if hv is None or abs(jv - hv) > 1e-3:
                        diffs[k] = {"java": jv, "horizon": hv}
                if diffs:
                    mismatched_attr.append({"entity": eid, "diffs": diffs})
            categories["attributes"] = {
                "status": "pass" if not missing_attr and not mismatched_attr else "fail",
                "java_count": len(java.entity_attributes),
                "horizon_count": len(horizon.entity_attributes),
                "missing": missing_attr,
                "mismatched": mismatched_attr,
                "horizon_extra": sorted(
                    set(horizon.entity_attributes) - set(java.entity_attributes)
                ),
            }

    # 4. AI Goals coverage
    if "ai_goals_coverage" in selected_categories:
        if not has_java_ref:
            categories["ai_goals_coverage"] = _na_or_skip(len(horizon.ai_goals))
        else:
            missing_ai = sorted(
                eid for eid in java.ai_goals
                if eid not in horizon.ai_goals and eid not in horizon.rust_entity_impls
            )
            categories["ai_goals_coverage"] = {
                "status": "pass" if not missing_ai else "fail",
                "java_count": len(java.ai_goals),
                "horizon_count": len(horizon.ai_goals | dict.fromkeys(horizon.rust_entity_impls)),
                "missing": missing_ai,
                "mismatched": [],
                "horizon_extra": [],
            }

    # 5. Resource categories (recipes, loot_tables, advancements, worldgen_structures, tags,
    # biome_modifiers, models_blockstates, animations, textures_mcmeta, particles)
    resource_fields = (
        ("recipes", "recipes"),
        ("loot_tables", "loot_tables"),
        ("advancements", "advancements"),
        ("worldgen_structures", "worldgen_structures"),
        ("tags", "tags"),
        ("biome_modifiers", "biome_modifiers"),
        ("models_blockstates", "models_blockstates"),
        ("animations", "animations"),
        ("textures_mcmeta", "textures_mcmeta"),
        ("particles", "particles"),
    )
    for cat_name, attr_name in resource_fields:
        if cat_name not in selected_categories:
            continue
        h_items = _normalize_resource_set(getattr(horizon, attr_name), spec.namespaces)
        if not has_java_ref:
            categories[cat_name] = _na_or_skip(len(h_items))
        else:
            j_items = _normalize_resource_set(getattr(java, attr_name), spec.namespaces)
            categories[cat_name] = _compare_sets(
                j_items, h_items, prebaked.get(cat_name)
            )

    # 6. Sounds & OGG
    if "sounds_ogg" in selected_categories:
        h_ogg = _normalize_resource_set(horizon.sounds_ogg, spec.namespaces)
        if not has_java_ref:
            status = "fail" if horizon.sound_ref_errors else ("na" if spec.java_dir is None else "skip")
            categories["sounds_ogg"] = {
                "status": status,
                "java_count": 0,
                "horizon_count": len(h_ogg),
                "missing": [],
                "mismatched": horizon.sound_ref_errors,
                "horizon_extra": [],
            }
        else:
            j_ogg = _normalize_resource_set(java.sounds_ogg, spec.namespaces)
            res = _compare_sets(j_ogg, h_ogg)
            if horizon.sound_ref_errors:
                res["mismatched"] = horizon.sound_ref_errors
                res["status"] = "fail"
            categories["sounds_ogg"] = res

    # 7. Localization keys (`en_us` vs Java + Horizon `en_us` vs `vi_vn`)
    if "localization_keys" in selected_categories:
        if not has_java_ref:
            missing_vi = sorted(horizon.lang_en_us_keys - horizon.lang_vi_vn_keys)
            res = _na_or_skip(len(horizon.lang_en_us_keys))
            if missing_vi:
                res["vi_vn_missing_count"] = len(missing_vi)
                res["vi_vn_missing_sample"] = missing_vi[:10]
            categories["localization_keys"] = res
        else:
            res = _compare_sets(java.lang_en_us_keys, horizon.lang_en_us_keys)
            missing_vi = sorted(horizon.lang_en_us_keys - horizon.lang_vi_vn_keys)
            if missing_vi:
                res["vi_vn_missing_count"] = len(missing_vi)
            categories["localization_keys"] = res

    # 8. Hardcoded UI strings
    if "ui_hardcoded_strings" in selected_categories:
        categories["ui_hardcoded_strings"] = {
            "status": "pass" if not horizon.ui_hardcoded_strings else "fail",
            "java_count": 0,
            "horizon_count": len(horizon.ui_hardcoded_strings),
            "missing": [],
            "mismatched": horizon.ui_hardcoded_strings,
            "horizon_extra": [],
        }

    # 9. JSON / .mcmeta validity
    if "json_validity" in selected_categories:
        errors = horizon.json_errors + horizon.mcmeta_orphan_errors
        categories["json_validity"] = {
            "status": "pass" if not errors else "fail",
            "java_count": 0,
            "horizon_count": 0,
            "missing": [],
            "mismatched": errors,
            "horizon_extra": [],
        }

    return {
        "mod_id": spec.mod_id,
        "namespaces": list(spec.namespaces),
        "has_java_reference": has_java_ref,
        "particle_fallbacks": sorted(set(horizon.particle_fallbacks)),
        "categories": categories,
    }


def build_report(
    repo_root: Path,
    local_dir: Path,
    mod_ids: list[str] | None = None,
    category_filters: list[str] | None = None,
) -> dict[str, Any]:
    specs = [MOD_SPEC_MAP[m] for m in mod_ids] if mod_ids else list(MOD_SPECS)
    selected_categories: set[str] = set()
    if category_filters:
        for filt in category_filters:
            if filt in CATEGORY_GROUPS:
                selected_categories.update(CATEGORY_GROUPS[filt])
            elif filt in ALL_CATEGORIES:
                selected_categories.add(filt)
            else:
                raise ValueError(f"Unknown category filter: {filt}")
    else:
        selected_categories.update(ALL_CATEGORIES)

    local_present = local_dir.is_dir()
    missing_local_dirs: list[str] = []
    for spec in specs:
        if spec.java_dir and not (local_dir / spec.java_dir).is_dir():
            missing_local_dirs.append(spec.java_dir)

    rust_hitboxes, rust_impls = _extract_rust_hitboxes_and_impls(repo_root)

    mods_report = [
        audit_mod(
            spec,
            repo_root,
            local_dir,
            rust_hitboxes,
            rust_impls,
            selected_categories,
        )
        for spec in specs
    ]

    total_missing = 0
    total_mismatched = 0
    failing_categories = 0
    for mr in mods_report:
        for cat_res in mr["categories"].values():
            total_missing += len(cat_res.get("missing", []))
            total_mismatched += len(cat_res.get("mismatched", []))
            if cat_res["status"] == "fail":
                failing_categories += 1

    return {
        "repo_root": repo_root.as_posix(),
        "local_dir": local_dir.as_posix(),
        "local_present": local_present,
        "missing_local_dirs": missing_local_dirs,
        "summary": {
            "mods_audited": len(mods_report),
            "failing_categories": failing_categories,
            "total_missing": total_missing,
            "total_mismatched": total_mismatched,
        },
        "mods": mods_report,
    }


def format_markdown(report: dict[str, Any]) -> str:
    lines: list[str] = [
        "# Multi-Mod Parity Audit Report",
        "",
        f"- Local reference root: `{report['local_dir']}` (present: `{report['local_present']}`)",
        f"- Mods audited: **{report['summary']['mods_audited']}**",
        f"- Failing categories: **{report['summary']['failing_categories']}**",
        f"- Total missing entries: **{report['summary']['total_missing']}**",
        f"- Total mismatched / invalid entries: **{report['summary']['total_mismatched']}**",
        "",
        "| Mod | Java Ref | Category | Status | Java | Horizon | Missing | Mismatched |",
        "|---|---|---|---|---:|---:|---:|---:|",
    ]
    for mod in report["mods"]:
        jref = "yes" if mod["has_java_reference"] else "no"
        for cat_name, cat in mod["categories"].items():
            lines.append(
                f"| `{mod['mod_id']}` | {jref} | `{cat_name}` | `{cat['status']}` | "
                f"{cat['java_count']} | {cat['horizon_count']} | "
                f"{len(cat['missing'])} | {len(cat['mismatched'])} |"
            )
    return "\n".join(lines) + "\n"


def format_text_summary(report: dict[str, Any]) -> str:
    lines: list[str] = []
    if not report["local_present"]:
        lines.append(
            f"[SKIP] {report['local_dir']} not present — Java reference comparisons skipped (Horizon self-checks ran)."
        )
    elif report["missing_local_dirs"]:
        lines.append(
            f"[WARN] Missing .local reference directories: {', '.join(report['missing_local_dirs'])}"
        )

    for mod in report["mods"]:
        fails = [
            f"{k}(missing={len(v['missing'])},mismatched={len(v['mismatched'])})"
            for k, v in mod["categories"].items()
            if v["status"] == "fail"
        ]
        status = "PASS" if not fails else "FAIL"
        detail = ", ".join(fails) if fails else "all checked categories passed"
        lines.append(f"[{status}] {mod['mod_id']}: {detail}")

    s = report["summary"]
    lines.append(
        f"Summary: mods={s['mods_audited']}, failing_categories={s['failing_categories']}, "
        f"missing={s['total_missing']}, mismatched={s['total_mismatched']}"
    )
    return "\n".join(lines)


def parse_args(argv: list[str] | None = None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "positional_mods",
        nargs="*",
        help="Optional mod IDs to filter (positional).",
    )
    parser.add_argument(
        "--mod",
        dest="flag_mods",
        action="append",
        default=[],
        help="Filter to one or more mod IDs (repeatable).",
    )
    parser.add_argument(
        "--repo-root",
        type=Path,
        default=Path(__file__).resolve().parent.parent,
        help="Override repository root (default: parent of tools/).",
    )
    parser.add_argument(
        "--local-dir",
        type=Path,
        default=None,
        help="Override .local directory (default: <repo-root>/.local).",
    )
    parser.add_argument(
        "--require-local",
        action="store_true",
        help="Exit with code 2 if .local/ or any expected *-java directory is missing.",
    )
    parser.add_argument(
        "--report-only",
        action="store_true",
        help="Emit full gap report and exit 0 even when gaps exist.",
    )
    parser.add_argument(
        "--strict",
        action="store_true",
        help="Fail (exit 1) if any missing/mismatched/invalid item or hardcoded UI string exists.",
    )
    parser.add_argument(
        "--json",
        nargs="?",
        const="-",
        default=None,
        metavar="PATH",
        help="Write machine-readable JSON report to PATH (or stdout if no PATH).",
    )
    parser.add_argument(
        "--markdown",
        nargs="?",
        const="-",
        default=None,
        metavar="PATH",
        help="Write Markdown summary report to PATH (or stdout if no PATH).",
    )
    parser.add_argument(
        "--category",
        action="append",
        default=[],
        help=(
            "Filter check categories (group: registries, hitboxes, data, assets, audio, "
            "localization; or exact category name)."
        ),
    )
    return parser.parse_args(argv)


def main(argv: list[str] | None = None) -> int:
    args = parse_args(argv)
    repo_root = args.repo_root.resolve()
    local_dir = (
        args.local_dir if args.local_dir is not None else repo_root / ".local"
    )
    if not local_dir.is_absolute():
        local_dir = (repo_root / local_dir).resolve()

    mod_ids: list[str] = []
    for m in [*args.flag_mods, *args.positional_mods]:
        if m not in MOD_SPEC_MAP:
            print(
                f"error: unknown mod {m!r}; valid mods: {', '.join(MOD_SPEC_MAP)}",
                file=sys.stderr,
            )
            return 2
        if m not in mod_ids:
            mod_ids.append(m)

    if args.require_local:
        target_specs = [MOD_SPEC_MAP[m] for m in mod_ids] if mod_ids else list(MOD_SPECS)
        if not local_dir.is_dir():
            print(
                f"error: --require-local set but local directory does not exist: {local_dir}",
                file=sys.stderr,
            )
            return 2
        missing_dirs = [
            s.java_dir
            for s in target_specs
            if s.java_dir and not (local_dir / s.java_dir).is_dir()
        ]
        if missing_dirs:
            print(
                f"error: --require-local set but missing expected Java reference dirs: {', '.join(missing_dirs)}",
                file=sys.stderr,
            )
            return 2

    try:
        report = build_report(
            repo_root=repo_root,
            local_dir=local_dir,
            mod_ids=mod_ids or None,
            category_filters=args.category or None,
        )
    except ValueError as exc:
        print(f"error: {exc}", file=sys.stderr)
        return 2

    wrote_stdout = False
    if args.json is not None:
        payload = json.dumps(report, indent=2, ensure_ascii=False) + "\n"
        if args.json == "-":
            sys.stdout.write(payload)
            wrote_stdout = True
        else:
            out_p = Path(args.json)
            out_p.parent.mkdir(parents=True, exist_ok=True)
            out_p.write_text(payload, encoding="utf-8")

    if args.markdown is not None:
        md = format_markdown(report)
        if args.markdown == "-":
            sys.stdout.write(md)
            wrote_stdout = True
        else:
            out_p = Path(args.markdown)
            out_p.parent.mkdir(parents=True, exist_ok=True)
            out_p.write_text(md, encoding="utf-8")

    if not wrote_stdout:
        print(format_text_summary(report))

    if args.report_only:
        return 0

    has_failures = report["summary"]["failing_categories"] > 0
    if args.strict:
        return 1 if has_failures else 0
    if not report["local_present"]:
        # CI-safe default when `.local/` is absent: fail only on corrupt JSON/OGG refs
        structural_fail = any(
            mod["categories"].get(cat, {}).get("status") == "fail"
            for mod in report["mods"]
            for cat in ("json_validity", "sounds_ogg")
        )
        return 1 if structural_fail else 0
    return 1 if has_failures else 0


if __name__ == "__main__":
    raise SystemExit(main())
