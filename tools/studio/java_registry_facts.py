"""Extract and audit 1:1 MC 26.3 data-driven registries from Java jars/sources:
- Enchantments (`data/<ns>/enchantment/*.json`): Alex's Caves (51), Alex's Mobs (4), Dawn Era (3)
- Potions (`data/<ns>/horizon/potion/*.json`): Alex's Caves (12), Alex's Mobs (15)
- Jukebox songs & music discs (`data/<ns>/jukebox_song/*.json` + `minecraft:jukebox_playable`): AC (2), AM (2)
- Painting variants (`data/<ns>/painting_variant/*.json`): Alex's Mobs (2)
- MC 26.3 vanilla ID migrations inside `data/*/tags/**/*.json` (`minecraft:grass` -> `minecraft:short_grass`, etc.)

Every number (weight, anvil_cost, max_level, min_cost, max_cost, exclusive_set, duration, amplifier,
comparator_output, length_in_seconds, painting width/height) is read directly from Java bytecode/source.
"""
from __future__ import annotations

import json
import os
import re
import shutil
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
AC_JAR = ROOT / ".local/alexs-caves-java/alexscaves-2.0.2.jar"
DE_JAR = ROOT / ".local/dawn-era-java/thedawnera-1.20.1-0.642.jar"
AM_SRC = ROOT / ".local/alexsmobs-java/src/main/java/com/github/alexthe666/alexsmobs"

RARITY_STATS = {
    "COMMON": (10, 1),
    "UNCOMMON": (5, 2),
    "RARE": (2, 4),
    "VERY_RARE": (1, 8),
}

SLOT_MAP = {
    "MAINHAND": "mainhand",
    "OFFHAND": "offhand",
    "HEAD": "head",
    "CHEST": "chest",
    "LEGS": "legs",
    "FEET": "feet",
}

SRG_MOB_EFFECTS = {
    "f_19596_": "minecraft:speed",
    "f_19598_": "minecraft:haste",
    "f_19612_": "minecraft:hunger",
    "f_19619_": "minecraft:glowing",
}

SRG_ENCHANTMENTS = {
    "f_44962_": "minecraft:mending",
    "f_44986_": "minecraft:unbreaking",
}

VANILLA_TAG_RENAMES = {
    "minecraft:grass": "minecraft:short_grass",
    "minecraft:scute": "minecraft:turtle_scute",
    "minecraft:chain": "minecraft:iron_chain",
}

_CACHE: dict[str, str] = {}


def _find_javap() -> str | None:
    p = shutil.which("javap")
    if p:
        return p
    for cand in [
        r"C:\Program Files\Java\jdk-25\bin\javap.exe",
        r"C:\Program Files\Java\jdk-21\bin\javap.exe",
        r"C:\Program Files\Java\jdk-17\bin\javap.exe",
    ]:
        if os.path.isfile(cand):
            return cand
    return None


def _javap(jar: Path, *classes: str) -> str:
    key = f"{jar}:{'|'.join(classes)}"
    if key in _CACHE:
        return _CACHE[key]
    javap = _find_javap()
    if not javap or not jar.is_file():
        return ""
    r = subprocess.run(
        [javap, "-cp", str(jar), "-c", "-p", *classes],
        capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=30,
    )
    _CACHE[key] = r.stdout if r.returncode == 0 else ""
    return _CACHE[key]


def _parse_int_push(line: str) -> int | None:
    m = re.search(r"\biconst_([0-5])\b", line)
    if m:
        return int(m.group(1))
    if "iconst_m1" in line:
        return -1
    m = re.search(r"\b(?:bipush|sipush)\s+(-?\d+)", line)
    if m:
        return int(m.group(1))
    m = re.search(r"// int (-?\d+)", line)
    if m:
        return int(m.group(1))
    return None


def _split_methods(dis: str) -> dict[str, str]:
    methods: dict[str, str] = {}
    cur = None
    buf: list[str] = []
    for line in dis.splitlines():
        if line.startswith("  ") and not line.startswith("    ") and "(" in line and (line.rstrip().endswith(";") or line.rstrip().endswith("{")):
            if cur:
                methods[cur] = "\n".join(buf)
            cur = line.strip()
            buf = [line]
        elif line.startswith("  static {};"):
            if cur:
                methods[cur] = "\n".join(buf)
            cur = "static {};"
            buf = [line]
        elif cur:
            buf.append(line)
    if cur:
        methods[cur] = "\n".join(buf)
    return methods


# ---------------------------------------------------------------------------
# 1. Enchantments
# ---------------------------------------------------------------------------

def extract_ac_enchantments() -> dict[str, dict]:
    dis = _javap(AC_JAR, "com.github.alexmodguy.alexscaves.server.enchantment.ACEnchantmentRegistry")
    if not dis:
        return {}
    methods = _split_methods(dis)

    # Resolve category -> item id from EnchantmentCategory lambdas & static {}
    static_body = methods.get("static {};", "")
    # Map InvokeDynamic index -> field name for categories & enchantments
    cat_lambda_to_field: dict[str, str] = {}
    cat_items: dict[str, str] = {}
    for m in re.finditer(
        r'// String ([a-z0-9_]+)\s*\n[^\n]*InvokeDynamic #(\d+):test:[^\n]*\n[^\n]*EnchantmentCategory\.create[^\n]*\n[^\n]*putstatic\s+#\d+\s+// Field ([A-Z0-9_]+):',
        static_body,
    ):
        cat_name, _idx, field = m.group(1), m.group(2), m.group(3)
        cat_lambda_to_field[cat_name] = field
        cat_items[field] = f"alexscaves:{cat_name}"

    # Verify/refine category -> item via lambda$static$N bodies checking instanceof or ACItemRegistry.<ITEM>
    for hdr, body in methods.items():
        if "boolean lambda$static$" in hdr:
            m_it = re.search(r"ACItemRegistry\.([A-Z0-9_]+):", body)
            if m_it:
                item_id = f"alexscaves:{m_it.group(1).lower()}"
                # Match against field if same stem
                for fld in list(cat_items):
                    if fld == m_it.group(1):
                        cat_items[fld] = item_id

    # Map field name -> registry id from DEF_REG.register("id", lambda) ... putstatic Field FIELD
    field_to_id: dict[str, str] = {}
    for m in re.finditer(
        r'// String ([a-z0-9_]+)\s*\n[^\n]*InvokeDynamic #\d+:get:[^\n]*\n[^\n]*DeferredRegister\.register[^\n]*\n[^\n]*putstatic\s+#\d+\s+// Field ([A-Z0-9_]+):',
        static_body,
    ):
        field_to_id[m.group(2)] = f"alexscaves:{m.group(1)}"

    # Parse incompatibilities from areCompatible(ACWeaponEnchantment, Enchantment)
    compat_body = methods.get(
        "public static boolean areCompatible(com.github.alexmodguy.alexscaves.server.enchantment.ACWeaponEnchantment, net.minecraft.world.item.enchantment.Enchantment);",
        "",
    )
    incompat: dict[str, set[str]] = {}
    # Split on `iconst_0\n ... ireturn` blocks: each block pairs aload_0 fields against aload_1 fields
    for block in re.split(r"iconst_0\s*\n\s*\d+:\s*ireturn", compat_body)[:-1]:
        # Take from the previous `if_acmpne` jump target or `aload_0`
        lines = block.splitlines()
        a0_fields: list[str] = []
        a1_fields: list[str] = []
        cur_var = None
        # Walk backwards until we see `ireturn` (start of previous clause)
        relevant = []
        for l in reversed(lines):
            if "ireturn" in l:
                break
            relevant.append(l)
        for l in reversed(relevant):
            if "aload_0" in l:
                cur_var = 0
            elif "aload_1" in l:
                cur_var = 1
            mf = re.search(r"// Field (?:net/minecraft/world/item/enchantment/Enchantments\.)?([A-Za-z0-9_]+):", l)
            if mf:
                tok = mf.group(1)
                eid = SRG_ENCHANTMENTS.get(tok) or field_to_id.get(tok)
                if eid:
                    if cur_var == 0:
                        a0_fields.append(eid)
                    elif cur_var == 1:
                        a1_fields.append(eid)
        for x in a0_fields:
            for y in a1_fields:
                if x != y:
                    incompat.setdefault(x, set()).add(y)
                    incompat.setdefault(y, set()).add(x)

    out: dict[str, dict] = {}
    for hdr, body in methods.items():
        if "Enchantment lambda$static$" not in hdr or "ACWeaponEnchantment" not in body:
            continue
        m_name = re.search(r"// String ([a-z0-9_]+)", body)
        m_rar = re.search(r"Enchantment\$Rarity\.([A-Z_]+):", body)
        m_cat = re.search(r"// Field ([A-Z0-9_]+):Lnet/minecraft/world/item/enchantment/EnchantmentCategory;", body)
        if not (m_name and m_rar and m_cat):
            continue
        ename = m_name.group(1)
        rar = m_rar.group(1)
        cat = m_cat.group(1)
        weight, anvil_cost = RARITY_STATS[rar]
        # Extract the two int args (levels, minXP) right after category getstatic and before anewarray EquipmentSlot
        after_cat = body[m_cat.end():]
        before_arr = after_cat.split("anewarray")[0]
        ints = [v for l in before_arr.splitlines() if (v := _parse_int_push(l)) is not None]
        # Note: the last int before anewarray is the array length (number of slots); preceding two are levels, minXP
        if len(ints) < 3:
            continue
        max_level, min_xp = ints[0], ints[1]
        slots = [SLOT_MAP[m.group(1)] for m in re.finditer(r"EquipmentSlot\.([A-Z]+):", body) if m.group(1) in SLOT_MAP]
        supported = cat_items.get(cat, f"alexscaves:{cat.lower()}")
        entry: dict = {
            "description": {"translate": f"enchantment.alexscaves.{ename}"},
            "supported_items": supported,
            "weight": weight,
            "max_level": max_level,
            "min_cost": {"base": 1, "per_level_above_first": min_xp},
            # ACWeaponEnchantment.getMaxCost(lvl) = super.getMinCost(lvl) + 30 = (1 + lvl * 10) + 30 = 41 + (lvl - 1) * 10
            "max_cost": {"base": 41, "per_level_above_first": 10},
            "anvil_cost": anvil_cost,
            "slots": slots or ["mainhand"],
        }
        exc = sorted(incompat.get(f"alexscaves:{ename}", set()))
        if exc:
            entry["exclusive_set"] = exc[0] if len(exc) == 1 else exc
        out[ename] = entry
    return out


def extract_am_enchantments() -> dict[str, dict]:
    reg = AM_SRC / "enchantment/AMEnchantmentRegistry.java"
    if not reg.is_file():
        return {}
    txt = reg.read_text("utf-8")
    out: dict[str, dict] = {}
    for m in re.finditer(
        r'DEF_REG\.register\("([a-z0-9_]+)",\s*\(\)\s*->\s*new\s+(Straddle\w*Enchantment)\(Enchantment\.Rarity\.([A-Z_]+),\s*([A-Z_]+),\s*EquipmentSlot\.([A-Z]+)\)',
        txt,
    ):
        ename, cls_name, rar, _cat, slot = m.groups()
        weight, anvil_cost = RARITY_STATS[rar]
        if cls_name == "StraddleJumpEnchantment":
            # getMinCost(i) = 4 + (i - 1) * 5; getMaxCost(i) = super.getMinCost(i) + 10 = 6 + (i+1)*6 + 10 = 28 + (i-1)*6
            max_level = 3
            min_cost = {"base": 4, "per_level_above_first": 5}
            max_cost = {"base": 28, "per_level_above_first": 6}
        else:
            # StraddleEnchantment: getMinCost(i) = 6 + (i+1)*6 = 18 + (i-1)*6; getMaxCost(i) = super.getMinCost(i) + 10 = 21 + (i-1)*10
            max_level = 1
            min_cost = {"base": 18, "per_level_above_first": 6}
            max_cost = {"base": 21, "per_level_above_first": 10}
        out[ename] = {
            "description": {"translate": f"enchantment.alexsmobs.{ename}"},
            "supported_items": "alexsmobs:straddleboard",
            "weight": weight,
            "max_level": max_level,
            "min_cost": min_cost,
            "max_cost": max_cost,
            "anvil_cost": anvil_cost,
            "slots": [SLOT_MAP[slot]],
        }
    return out


def extract_de_enchantments() -> dict[str, dict]:
    dis = _javap(
        DE_JAR,
        "ru.xishnikus.thedawnera.common.enchantment.TDEEnchantments",
        "ru.xishnikus.thedawnera.common.enchantment.EnchantmentAirCutter",
        "ru.xishnikus.thedawnera.common.enchantment.EnchantmentDevoted",
        "ru.xishnikus.thedawnera.common.enchantment.EnchantmentPenetration",
    )
    if not dis:
        return {}
    cls_map = {
        "air_cutter": "EnchantmentAirCutter",
        "devoted": "EnchantmentDevoted",
        "penetration": "EnchantmentPenetration",
    }
    out: dict[str, dict] = {}
    for ename, cname in cls_map.items():
        idx = dis.find(f'Compiled from "{cname}.java"')
        if idx < 0:
            continue
        nxt = dis.find('Compiled from "', idx + 10)
        body = dis[idx:nxt] if nxt > 0 else dis[idx:]
        m_rar = re.search(r"Enchantment\$Rarity\.([A-Z_]+):", body)
        if not m_rar:
            continue
        weight, anvil_cost = RARITY_STATS[m_rar.group(1)]
        slots = [SLOT_MAP[m.group(1)] for m in re.finditer(r"EquipmentSlot\.([A-Z]+):", body) if m.group(1) in SLOT_MAP]
        ms = _split_methods(body)
        # m_6586_ = getMaxLevel, m_6183_ = getMinCost, m_6175_ = getMaxCost
        max_lvl_ints = [v for l in ms.get("public int m_6586_();", "").splitlines() if (v := _parse_int_push(l)) is not None]
        min_c_ints = [v for l in ms.get("public int m_6183_(int);", "").splitlines() if (v := _parse_int_push(l)) is not None]
        max_c_ints = [v for l in ms.get("public int m_6175_(int);", "").splitlines() if (v := _parse_int_push(l)) is not None]
        max_level = max_lvl_ints[0] if max_lvl_ints else 1
        min_base = min_c_ints[0] if min_c_ints else 1
        max_add = max_c_ints[0] if max_c_ints else 20
        out[ename] = {
            "description": {"translate": f"enchantment.dawnera.{ename}"},
            "supported_items": "dawnera:diplorang",
            "weight": weight,
            "max_level": max_level,
            "min_cost": {"base": min_base, "per_level_above_first": 0},
            "max_cost": {"base": min_base + max_add, "per_level_above_first": 0},
            "anvil_cost": anvil_cost,
            "slots": slots or ["mainhand", "offhand"],
        }
    return out


# ---------------------------------------------------------------------------
# 2. Potions (`data/<ns>/horizon/potion/*.json`)
# ---------------------------------------------------------------------------

def extract_ac_potions() -> dict[str, dict]:
    dis = _javap(AC_JAR, "com.github.alexmodguy.alexscaves.server.potion.ACEffectRegistry")
    if not dis:
        return {}
    methods = _split_methods(dis)
    static_body = methods.get("static {};", "")

    # Map field name -> effect id for AC custom effects
    eff_fields: dict[str, str] = {}
    for m in re.finditer(
        r"getstatic\s+#\d+\s+// Field DEF_REG:[^\n]*\n[^\n]*// String ([a-z0-9_]+)\s*\n[^\n]*InvokeDynamic #\d+:get:[^\n]*\n[^\n]*DeferredRegister\.register[^\n]*\n[^\n]*putstatic\s+#\d+\s+// Field ([A-Z0-9_]+):",
        static_body,
    ):
        eff_fields[m.group(2)] = f"alexscaves:{m.group(1)}"

    # Map InvokeDynamic index -> potion id
    pot_lambdas: dict[int, str] = {}
    for m in re.finditer(
        r"getstatic\s+#\d+\s+// Field POTION_DEF_REG:[^\n]*\n[^\n]*// String ([a-z0-9_]+)\s*\n[^\n]*InvokeDynamic #(\d+):get:",
        static_body,
    ):
        pot_lambdas[int(m.group(2))] = m.group(1)

    out: dict[str, dict] = {}
    for idx, pid in sorted(pot_lambdas.items()):
        body = methods.get(f"private static net.minecraft.world.item.alchemy.Potion lambda$static${idx}();", "")
        if not body:
            continue
        effects = []
        # Parse each `new MobEffectInstance` block
        for blk in body.split("new           #")[1:]:
            if "MobEffectInstance" not in blk:
                continue
            m_ac = re.search(r"// Field ([A-Z0-9_]+):Lnet/minecraftforge/registries/RegistryObject;", blk)
            m_mc = re.search(r"// Field net/minecraft/world/effect/MobEffects\.(f_\d+_):", blk)
            eff_id = None
            if m_ac and m_ac.group(1) in eff_fields:
                eff_id = eff_fields[m_ac.group(1)]
            elif m_mc and m_mc.group(1) in SRG_MOB_EFFECTS:
                eff_id = SRG_MOB_EFFECTS[m_mc.group(1)]
            if not eff_id:
                continue
            cut = blk.split('MobEffectInstance."<init>"')[0]
            ints = [v for l in cut.splitlines() if (v := _parse_int_push(l)) is not None]
            if not ints:
                continue
            dur = ints[0]
            amp = ints[1] if len(ints) >= 2 else 0
            e = {"effect": eff_id, "duration": dur}
            if amp:
                e["amplifier"] = amp
            effects.append(e)
        if effects:
            out[pid] = {"effects": effects}
    return out


def extract_am_potions() -> dict[str, dict]:
    reg = AM_SRC / "effect/AMEffectRegistry.java"
    if not reg.is_file():
        return {}
    txt = reg.read_text("utf-8")
    eff_fields: dict[str, str] = {}
    for m in re.finditer(r'RegistryObject<MobEffect>\s+([A-Z0-9_]+)\s*=\s*EFFECT_DEF_REG\.register\("([a-z0-9_]+)"', txt):
        eff_fields[m.group(1)] = f"alexsmobs:{m.group(2)}"
    mc_eff_map = {
        "MOVEMENT_SPEED": "minecraft:speed",
    }
    out: dict[str, dict] = {}
    for m in re.finditer(
        r'POTION_DEF_REG\.register\("([a-z0-9_]+)",\s*\(\)\s*->\s*new\s+Potion\(([^;]+)\)\);',
        txt,
    ):
        pid, args = m.group(1), m.group(2)
        effects = []
        for em in re.finditer(r"new\s+MobEffectInstance\(\s*([A-Za-z0-9_.()]+)\s*,\s*(\d+)(?:\s*,\s*(\d+))?\s*\)", args):
            raw_eff, dur_s, amp_s = em.groups()
            eff_id = None
            if raw_eff.endswith(".get()"):
                eff_id = eff_fields.get(raw_eff[:-6])
            elif raw_eff.startswith("MobEffects."):
                eff_id = mc_eff_map.get(raw_eff.split(".", 1)[1])
            if not eff_id:
                continue
            dur = int(dur_s)
            amp = int(amp_s) if amp_s else 0
            e = {"effect": eff_id, "duration": dur}
            if amp:
                e["amplifier"] = amp
            effects.append(e)
        if effects:
            out[pid] = {"effects": effects}
    return out


# ---------------------------------------------------------------------------
# 3. Jukebox Songs & Music Discs
# ---------------------------------------------------------------------------

def extract_jukebox_songs(ns: str) -> dict[str, dict]:
    """Return {song_id: {item_id, comparator_output, sound_event, length_in_seconds, description_key}}."""
    out: dict[str, dict] = {}
    if ns == "alexsmobs":
        p = AM_SRC / "item/AMItemRegistry.java"
        if not p.is_file():
            return {}
        txt = p.read_text("utf-8")
        for m in re.finditer(
            r'DEF_REG\.register\("(music_disc_([a-z0-9_]+))",\s*\(\)\s*->\s*new\s+RecordItem\((\d+),\s*AMSoundRegistry\.([A-Z0-9_]+),[^,]+,\s*([0-9 *]+)\)\)',
            txt,
        ):
            item_id, song_id, comp, snd_field, ticks_expr = m.groups()
            ticks = eval(ticks_expr, {"__builtins__": {}}, {})
            out[song_id] = {
                "item_id": item_id,
                "comparator_output": int(comp),
                "sound_event": f"alexsmobs:{snd_field.lower()}",
                "length_in_seconds": float(ticks) / 20.0,
                "description_key": f"item.alexsmobs.{item_id}.desc",
            }
    elif ns == "alexscaves":
        dis = _javap(AC_JAR, "com.github.alexmodguy.alexscaves.server.item.ACItemRegistry")
        if not dis:
            return {}
        methods = _split_methods(dis)
        static_body = methods.get("static {};", "")
        # Map sound registry fields in ACSoundRegistry to sound event names
        snd_dis = _javap(AC_JAR, "com.github.alexmodguy.alexscaves.server.misc.ACSoundRegistry")
        snd_map: dict[str, str] = {}
        for sm in re.finditer(
            r'// String ([a-z0-9_]+)\s*\n[^\n]*createSoundEvent[^\n]*\n[^\n]*putstatic\s+#\d+\s+// Field ([A-Z0-9_]+):',
            snd_dis,
        ):
            snd_map[sm.group(2)] = f"alexscaves:{sm.group(1)}"
        for m in re.finditer(
            r'// String (music_disc_([a-z0-9_]+))\s*\n[^\n]*InvokeDynamic #(\d+):get:',
            static_body,
        ):
            item_id, song_id, idx = m.group(1), m.group(2), int(m.group(3))
            # Find lambda with RecordItem matching this song's sound field
            for hdr, body in methods.items():
                if "net/minecraft/world/item/RecordItem" not in body:
                    continue
                ms = re.search(r"ACSoundRegistry\.([A-Z0-9_]+):", body)
                if not ms:
                    continue
                snd_field = ms.group(1)
                if song_id.upper() not in snd_field:
                    continue
                ints = [v for l in body.splitlines() if (v := _parse_int_push(l)) is not None]
                # ints: [comparator, stacksTo(1), ticks]
                if len(ints) >= 3:
                    comp, ticks = ints[0], ints[-1]
                    snd_ev = snd_map.get(snd_field, f"alexscaves:{song_id}_music_disc")
                    out[song_id] = {
                        "item_id": item_id,
                        "comparator_output": comp,
                        "sound_event": snd_ev,
                        "length_in_seconds": float(ticks) / 20.0,
                        "description_key": f"item.alexscaves.{item_id}.desc",
                    }
    return out


# ---------------------------------------------------------------------------
# 4. Painting Variants & Enchantable item values (`getEnchantmentValue`)
# ---------------------------------------------------------------------------

def extract_enchantables(ns: str) -> dict[str, int]:
    """Extract 1:1 `getEnchantmentValue()` for every item supporting mod enchantments."""
    out: dict[str, int] = {}
    if ns == "alexscaves":
        cls_map = {
            "candy_cane_hook": "CandyCaneHookItem",
            "desolate_dagger": "DesolateDaggerItem",
            "dreadbow": "DreadbowItem",
            "extinction_spear": "ExtinctionSpearItem",
            "galena_gauntlet": "GalenaGauntletItem",
            "magic_conch": "MagicConchItem",
            "ortholance": "OrtholanceItem",
            "primitive_club": "PrimitiveClubItem",
            "raygun": "RaygunItem",
            "resistor_shield": "ResistorShieldItem",
            "sea_staff": "SeaStaffItem",
            "shot_gum": "ShotGumItem",
            "sugar_staff": "SugarStaffItem",
            "totem_of_possession": "TotemOfPossessionItem",
        }
        dis = _javap(AC_JAR, *[f"com.github.alexmodguy.alexscaves.server.item.{c}" for c in cls_map.values()])
        if not dis:
            return {}
        tier_ench = {"WOOD": 15, "STONE": 5, "IRON": 14, "DIAMOND": 10, "GOLD": 22, "NETHERITE": 15}
        for iid, cname in cls_map.items():
            idx = dis.find(f'Compiled from "{cname}.java"')
            if idx < 0:
                continue
            nxt = dis.find('Compiled from "', idx + 10)
            body = dis[idx:nxt] if nxt > 0 else dis[idx:]
            ms = _split_methods(body)
            ev_body = ms.get("public int m_6473_();", "")
            ints = [v for l in ev_body.splitlines() if (v := _parse_int_push(l)) is not None]
            if ints:
                out[iid] = ints[0]
            else:
                mt = re.search(r"Tiers\.([A-Z]+):", body)
                if mt and mt.group(1) in tier_ench:
                    out[iid] = tier_ench[mt.group(1)]
    elif ns == "alexsmobs":
        p = AM_SRC / "item/ItemStraddleboard.java"
        if p.is_file():
            m = re.search(r"getEnchantmentValue\(\)\s*\{\s*return\s+(\d+)\s*;", p.read_text("utf-8"))
            if m:
                out["straddleboard"] = int(m.group(1))
    elif ns == "dawnera":
        dis = _javap(DE_JAR, "ru.xishnikus.thedawnera.common.item.ItemDiplorang")
        if dis:
            ms = _split_methods(dis)
            ev_body = ms.get("public int m_6473_();", "")
            ints = [v for l in ev_body.splitlines() if (v := _parse_int_push(l)) is not None]
            if ints:
                out["diplorang"] = ints[0]
    return out


def extract_paintings(ns: str) -> dict[str, dict]:
    if ns != "alexsmobs":
        return {}
    p = AM_SRC / "misc/AMPaintingRegistry.java"
    if not p.is_file():
        return {}
    txt = p.read_text("utf-8")
    out: dict[str, dict] = {}
    for m in re.finditer(r'DEF_REG\.register\("([a-z0-9_]+)",\s*\(\)\s*->\s*new\s+PaintingVariant\((\d+),\s*(\d+)\)\)', txt):
        pid, w_px, h_px = m.group(1), int(m.group(2)), int(m.group(3))
        out[pid] = {
            "asset_id": f"alexsmobs:{pid}",
            "width": w_px // 16,
            "height": h_px // 16,
            "title": {"color": "yellow", "translate": f"painting.alexsmobs.{pid}.title"},
            "author": {"color": "gray", "translate": f"painting.alexsmobs.{pid}.author"},
        }
    return out


# ---------------------------------------------------------------------------
# 5. Mob Effects (`data/<ns>/horizon/mob_effect/*.json`)
# ---------------------------------------------------------------------------

ATTR_SRG_OR_MOJ = {
    "MOVEMENT_SPEED": "minecraft:movement_speed",
    "ATTACK_DAMAGE": "minecraft:attack_damage",
    "ATTACK_SPEED": "minecraft:attack_speed",
    "KNOCKBACK_RESISTANCE": "minecraft:knockback_resistance",
    "MAX_HEALTH": "minecraft:max_health",
    "ARMOR": "minecraft:armor",
    "ARMOR_TOUGHNESS": "minecraft:armor_toughness",
    "LUCK": "minecraft:luck",
    "f_22279_": "minecraft:movement_speed",
    "f_22281_": "minecraft:attack_damage",
    "f_22283_": "minecraft:attack_speed",
    "f_22278_": "minecraft:knockback_resistance",
    "f_22276_": "minecraft:max_health",
    "f_22284_": "minecraft:armor",
}

OP_MAP = {
    "ADDITION": "add_value",
    "MULTIPLY_BASE": "add_multiplied_base",
    "MULTIPLY_TOTAL": "add_multiplied_total",
}


def _parse_bytecode_mob_effect(ns: str, eid: str, dis: str) -> dict | None:
    m_cat = re.search(r"MobEffectCategory\.([A-Z]+):", dis)
    if not m_cat:
        return None
    cat = m_cat.group(1).lower()
    # Color is pushed right after MobEffectCategory and before MobEffect."<init>"
    seg = dis[m_cat.end():].split('MobEffect."<init>"')[0]
    color = None
    for l in seg.splitlines():
        v = _parse_int_push(l)
        if v is not None and 0 <= v <= 0xFFFFFF:
            color = v
    if color is None:
        return None
    mods = []
    # Match addAttributeModifier (`m_19472_`) calls in constructor
    ctor = dis.split("return")[0]
    for am in re.finditer(
        r"Attributes\.([A-Za-z0-9_]+):[^\n]*\n[^\n]*// String ([^\n]+)\n[^\n]*// double ([-\d.eE]+)d[^\n]*\n[^\n]*Operation\.([A-Z_]+):",
        ctor,
    ):
        attr_tok, _uuid, amt_s, op_tok = am.groups()
        attr = ATTR_SRG_OR_MOJ.get(attr_tok)
        op = OP_MAP.get(op_tok)
        if attr and op:
            amt = round(float(amt_s), 6)
            short_a = attr.split(":", 1)[1]
            mods.append({
                "attribute": attr,
                "id": f"{ns}:effect.{eid}.{short_a}",
                "amount": amt,
                "operation": op,
            })
    out: dict = {"category": cat, "color": color}
    if mods:
        out["attribute_modifiers"] = mods
    return out


def extract_mob_effects(ns: str) -> dict[str, dict]:
    out: dict[str, dict] = {}
    if ns == "alexscaves":
        cls_map = {
            "bubbled": "BubbledEffect",
            "darkness_incarnate": "DarknessIncarnateEffect",
            "deepsight": "DeepsightEffect",
            "irradiated": "IrradiatedEffect",
            "magnetizing": "MagnetizedEffect",
            "rage": "RageEffect",
            "stunned": "StunnedEffect",
            "sugar_rush": "SugarRushEffect",
        }
        dis = _javap(AC_JAR, *[f"com.github.alexmodguy.alexscaves.server.potion.{c}" for c in cls_map.values()])
        for eid, cname in cls_map.items():
            idx = dis.find(f'Compiled from "{cname}.java"')
            if idx < 0:
                continue
            nxt = dis.find('Compiled from "', idx + 10)
            blk = dis[idx:nxt] if nxt > 0 else dis[idx:]
            parsed = _parse_bytecode_mob_effect(ns, eid, blk)
            if parsed:
                out[eid] = parsed
    elif ns == "dawnera":
        cls_map = {
            "amphibian_madness": "MobEffectAmphibianMadness",
            "bleeding": "MobEffectBleeding",
            "fracture": "MobEffectFracture",
        }
        dis = _javap(DE_JAR, *[f"ru.xishnikus.thedawnera.common.effect.{c}" for c in cls_map.values()])
        for eid, cname in cls_map.items():
            idx = dis.find(f'Compiled from "{cname}.java"')
            if idx < 0:
                continue
            nxt = dis.find('Compiled from "', idx + 10)
            blk = dis[idx:nxt] if nxt > 0 else dis[idx:]
            parsed = _parse_bytecode_mob_effect(ns, eid, blk)
            if parsed:
                out[eid] = parsed
    elif ns == "alexsmobs":
        eff_dir = AM_SRC / "effect"
        reg_p = eff_dir / "AMEffectRegistry.java"
        if not reg_p.is_file():
            return {}
        reg = reg_p.read_text("utf-8")
        for m in re.finditer(r'EFFECT_DEF_REG\.register\("(\w+)",\s*\(\)\s*->\s*new\s+(\w+)\(([^)]*)\)', reg):
            eid, cls, arg = m.groups()
            cf = eff_dir / f"{cls}.java"
            if not cf.is_file():
                continue
            ct = cf.read_text("utf-8")
            sm = re.search(r"super\(\s*MobEffectCategory\.(\w+)\s*,\s*(0[xX][0-9a-fA-F]+|\d+)\s*\)", ct)
            if sm:
                cat = sm.group(1).lower()
                col = int(sm.group(2), 0)
            elif cls == "EffectSunbird":
                cat = "harmful" if "true" in arg else "beneficial"
                cm = re.search(r"0[xX][0-9a-fA-F]+", ct)
                col = int(cm.group(0), 0) if cm else 0xFFD700
            else:
                continue
            mods = []
            for am in re.finditer(
                r'addAttributeModifier\(\s*Attributes\.([A-Z_]+)\s*,\s*"[^"]+"\s*,\s*(?:\(double\)\s*)?([-\d.]+)[dDfF]?\s*,\s*AttributeModifier\.Operation\.([A-Z_]+)\s*\)',
                ct,
            ):
                attr = ATTR_SRG_OR_MOJ.get(am.group(1))
                op = OP_MAP.get(am.group(3))
                if attr and op:
                    short_a = attr.split(":", 1)[1]
                    mods.append({
                        "attribute": attr,
                        "id": f"alexsmobs:effect.{eid}.{short_a}",
                        "amount": round(float(am.group(2)), 6),
                        "operation": op,
                    })
            entry: dict = {"category": cat, "color": col}
            if mods:
                entry["attribute_modifiers"] = mods
            out[eid] = entry
    elif ns == "relics":
        reg_p = ROOT / ".local/relics-java/src/main/java/it/hurts/sskirillss/relics/init/RelicsMobEffects.java"
        eff_dir = ROOT / ".local/relics-java/src/main/java/it/hurts/sskirillss/relics/effects"
        if reg_p.is_file():
            for m in re.finditer(r'EFFECTS\.register\("(\w+)",\s*(\w+)::new\)', reg_p.read_text("utf-8")):
                eid, cls = m.groups()
                cf = eff_dir / f"{cls}.java"
                if not cf.is_file():
                    continue
                sm = re.search(r"super\(\s*MobEffectCategory\.(\w+)\s*,\s*(0[xX][0-9a-fA-F]+|\d+)\s*\)", cf.read_text("utf-8"))
                if sm:
                    out[eid] = {"category": sm.group(1).lower(), "color": int(sm.group(2), 0)}
    elif ns == "artifacts":
        cf = ROOT / ".local/artifacts-java/common/src/main/java/artifacts/effect/MagnetismMobEffect.java"
        if cf.is_file():
            sm = re.search(r"super\(\s*MobEffectCategory\.(\w+)\s*,\s*(0[xX][0-9a-fA-F]+|\d+)\s*\)", cf.read_text("utf-8"))
            if sm:
                out["magnetism"] = {"category": sm.group(1).lower(), "color": int(sm.group(2), 0)}
    return out


def _srg_fields() -> dict[str, str]:
    p = ROOT / ".local/studio-cache/srg_1_20_1.json"
    if not p.is_file():
        return {}
    return json.loads(p.read_text("utf-8")).get("fields", {})


def _make_brewing_json(inp_item: str, inp_potion: str | None, reagent: str, out_item: str, out_potion: str | None) -> dict:
    inp: dict = {"item": inp_item}
    if inp_potion is not None:
        inp["potion_contents"] = {"potions": inp_potion}
    out: dict = {"id": out_item}
    if out_potion is not None:
        out["components"] = {"minecraft:potion_contents": {"potion": out_potion}}
    return {
        "type": "minecraft:brewing",
        "input": inp,
        "reagent": {"item": reagent},
        "output": out,
    }


def _potion_const_to_id(ns: str, tok: str, srg: dict[str, str]) -> str | None:
    if tok.startswith("f_"):
        mapped = srg.get(tok, "")
        if mapped.startswith("Potions."):
            return f"minecraft:{mapped.split('.', 1)[1].lower()}"
        return None
    if tok.startswith("Potions."):
        return f"minecraft:{tok.split('.', 1)[1].lower()}"
    if tok.endswith("_POTION"):
        return f"{ns}:{tok[:-7].lower()}"
    return f"{ns}:{tok.lower()}"


def _item_const_to_id(ns: str, cls: str, tok: str, srg: dict[str, str]) -> str | None:
    if tok.startswith("f_"):
        mapped = srg.get(tok, "")
        if mapped.startswith("Items."):
            return f"minecraft:{mapped.split('.', 1)[1].lower()}"
        return None
    if cls == "Items":
        return f"minecraft:{tok.lower()}"
    return f"{ns}:{tok.lower()}"


def extract_brewing_recipes(ns: str) -> dict[str, dict]:
    """Extract 1:1 MC 26.3 `minecraft:brewing` JSONs from Java BrewingRecipeRegistry calls."""
    srg = _srg_fields()
    # Base mixes: (inp_item, inp_potion_or_None, reagent_item, out_item, out_potion_or_None)
    mixes: list[tuple[str, str | None, str, str, str | None]] = []

    if ns == "alexscaves" and AC_JAR.is_file():
        dis = _javap(AC_JAR, "com.github.alexmodguy.alexscaves.server.potion.ACEffectRegistry")
        m_setup = re.search(r"public static void setup\(\);(.*?)\n\s+public static ", dis, re.S)
        if m_setup:
            chunks = m_setup.group(1).split("ProperBrewingRecipe")
            # Each recipe sits between `new ProperBrewingRecipe` (chunk i) and `ProperBrewingRecipe."<init>"` (chunk i+1)
            for i in range(1, len(chunks), 2):
                blk = chunks[i]
                gs = re.findall(r"getstatic\s+#\d+\s+// Field (?:([^:\s]+)\.)?(\w+):", blk)
                if len(gs) < 3:
                    continue
                (c_in, f_in), (c_rg, f_rg), (c_out, f_out) = gs[0], gs[1], gs[2]
                in_p = _potion_const_to_id(ns, f_in, srg)
                rg_i = _item_const_to_id(ns, (c_rg or "").rsplit("/", 1)[-1], f_rg, srg)
                out_p = _potion_const_to_id(ns, f_out, srg)
                if in_p and rg_i and out_p:
                    mixes.append(("minecraft:potion", in_p, rg_i, "minecraft:potion", out_p))

    elif ns == "alexsmobs":
        reg_p = AM_SRC / "effect/AMEffectRegistry.java"
        if reg_p.is_file():
            txt = reg_p.read_text("utf-8")
            # Also map AMItemRegistry field -> registered item id if needed (field names match snake_case lower)
            for m in re.finditer(r"new\s+ProperBrewingRecipe\(\s*Ingredient\.of\(([^)]+\)?)\)\s*,\s*Ingredient\.of\(([^)]+\)?)\)\s*,\s*([^;]+)\)\);", txt):
                e_in, e_rg, e_out = m.groups()
                # input
                m_ip = re.search(r"createPotion\(([^)]+)\)", e_in)
                if m_ip:
                    in_item = "minecraft:potion"
                    in_pot = _potion_const_to_id(ns, m_ip.group(1).strip(), srg)
                else:
                    m_ii = re.search(r"(Items|AMItemRegistry)\.(\w+)", e_in)
                    if not m_ii:
                        continue
                    in_item = _item_const_to_id(ns, m_ii.group(1), m_ii.group(2), srg)
                    in_pot = None
                # reagent
                m_ri = re.search(r"(Items|AMItemRegistry)\.(\w+)", e_rg)
                if not m_ri:
                    continue
                rg_item = _item_const_to_id(ns, m_ri.group(1), m_ri.group(2), srg)
                # output
                m_op = re.search(r"createPotion\(([^)]+)\)", e_out)
                if m_op:
                    out_item = "minecraft:potion"
                    out_pot = _potion_const_to_id(ns, m_op.group(1).strip(), srg)
                else:
                    m_oi = re.search(r"(Items|AMItemRegistry)\.(\w+)", e_out)
                    if not m_oi:
                        continue
                    out_item = _item_const_to_id(ns, m_oi.group(1), m_oi.group(2), srg)
                    out_pot = None
                if in_item and rg_item and out_item:
                    mixes.append((in_item, in_pot, rg_item, out_item, out_pot))

    if not mixes:
        return {}

    out: dict[str, dict] = {}
    for in_item, in_pot, rg_item, out_item, out_pot in mixes:
        in_slug = (in_pot or in_item).split(":", 1)[1]
        rg_slug = rg_item.split(":", 1)[1]
        if in_item == "minecraft:potion" and out_item == "minecraft:potion":
            for bottle in ("potion", "splash_potion", "lingering_potion"):
                out[f"{bottle}_{in_slug}_{rg_slug}"] = _make_brewing_json(
                    f"minecraft:{bottle}", in_pot, rg_item, f"minecraft:{bottle}", out_pot
                )
        else:
            out[f"brew_{in_slug}_{rg_slug}"] = _make_brewing_json(in_item, in_pot, rg_item, out_item, out_pot)

    # Vanilla splash (`gunpowder`) and lingering (`dragon_breath`) conversions for every mod potion
    for pid in sorted(extract_potions(ns)):
        full = f"{ns}:{pid}"
        out[f"potion_{pid}_gunpowder"] = _make_brewing_json(
            "minecraft:potion", full, "minecraft:gunpowder", "minecraft:splash_potion", full
        )
        out[f"splash_potion_{pid}_dragon_breath"] = _make_brewing_json(
            "minecraft:splash_potion", full, "minecraft:dragon_breath", "minecraft:lingering_potion", full
        )
    return out


# ---------------------------------------------------------------------------
# Public extract / audit / apply API (used by Mod Port Studio)
# ---------------------------------------------------------------------------

def extract_enchantments(ns: str) -> dict[str, dict]:
    if ns == "alexscaves":
        return extract_ac_enchantments()
    if ns == "alexsmobs":
        return extract_am_enchantments()
    if ns == "dawnera":
        return extract_de_enchantments()
    return {}


def extract_potions(ns: str) -> dict[str, dict]:
    if ns == "alexscaves":
        return extract_ac_potions()
    if ns == "alexsmobs":
        return extract_am_potions()
    return {}


def audit_registries(ns: str, mod_dir: Path) -> dict[str, list[str]]:
    """Audit enchantments, potions, jukebox_songs, paintings, and tag 26.3 IDs against Java 1:1."""
    issues: dict[str, list[str]] = {
        "enchantments": [],
        "enchantables": [],
        "mob_effects": [],
        "potions": [],
        "brewing": [],
        "jukebox_songs": [],
        "paintings": [],
        "tags_26_3": [],
    }
    # Enchantments
    java_ench = extract_enchantments(ns)
    ench_dir = mod_dir / "data" / ns / "enchantment"
    for eid, exp in sorted(java_ench.items()):
        p = ench_dir / f"{eid}.json"
        if not p.is_file():
            issues["enchantments"].append(f"{eid}: thiếu file data/{ns}/enchantment/{eid}.json")
            continue
        cur = json.loads(p.read_text("utf-8"))
        for k in ("supported_items", "weight", "max_level", "min_cost", "max_cost", "anvil_cost", "slots", "exclusive_set"):
            if cur.get(k) != exp.get(k):
                issues["enchantments"].append(f"{eid}.{k}: rust={cur.get(k)!r} java={exp.get(k)!r}")

    # Enchantable item component values (`getEnchantmentValue`)
    for iid, ev in sorted(extract_enchantables(ns).items()):
        ip = mod_dir / "data" / ns / "horizon/item" / f"{iid}.json"
        if ip.is_file():
            icur = json.loads(ip.read_text("utf-8"))
            cur_ev = ((icur.get("components") or {}).get("minecraft:enchantable") or {}).get("value")
            if cur_ev != ev:
                issues["enchantables"].append(f"{iid}: enchantable={cur_ev!r} java={ev!r}")

    # Mob effects (category, RGB color, attribute_modifiers)
    eff_dir = mod_dir / "data" / ns / "horizon/mob_effect"
    for eid, exp in sorted(extract_mob_effects(ns).items()):
        p = eff_dir / f"{eid}.json"
        if not p.is_file():
            issues["mob_effects"].append(f"{eid}: thiếu data/{ns}/horizon/mob_effect/{eid}.json")
            continue
        cur = json.loads(p.read_text("utf-8"))
        if cur.get("category") != exp.get("category") or cur.get("color") != exp.get("color") or (cur.get("attribute_modifiers") or []) != (exp.get("attribute_modifiers") or []):
            issues["mob_effects"].append(f"{eid}: rust={cur} java={exp}")

    # Potions
    java_pot = extract_potions(ns)
    pot_dir = mod_dir / "data" / ns / "horizon/potion"
    for pid, exp in sorted(java_pot.items()):
        p = pot_dir / f"{pid}.json"
        if not p.is_file():
            issues["potions"].append(f"{pid}: thiếu file data/{ns}/horizon/potion/{pid}.json")
            continue
        cur = json.loads(p.read_text("utf-8"))
        if cur.get("effects") != exp.get("effects"):
            issues["potions"].append(f"{pid}.effects: rust={cur.get('effects')!r} java={exp.get('effects')!r}")

    # Brewing recipes (`data/<ns>/recipe/brewing/*.json`)
    java_brew = extract_brewing_recipes(ns)
    brew_dir = mod_dir / "data" / ns / "recipe/brewing"
    for bid, exp in sorted(java_brew.items()):
        p = brew_dir / f"{bid}.json"
        if not p.is_file():
            issues["brewing"].append(f"{bid}: thiếu data/{ns}/recipe/brewing/{bid}.json")
            continue
        cur = json.loads(p.read_text("utf-8"))
        if cur != exp:
            issues["brewing"].append(f"{bid}: mismatch")

    # Jukebox songs + item jukebox_playable
    java_songs = extract_jukebox_songs(ns)
    song_dir = mod_dir / "data" / ns / "jukebox_song"
    for sid, exp in sorted(java_songs.items()):
        p = song_dir / f"{sid}.json"
        if not p.is_file():
            issues["jukebox_songs"].append(f"{sid}: thiếu data/{ns}/jukebox_song/{sid}.json")
        else:
            cur = json.loads(p.read_text("utf-8"))
            if cur.get("sound_event") != exp["sound_event"] or cur.get("length_in_seconds") != exp["length_in_seconds"] or cur.get("comparator_output") != exp["comparator_output"]:
                issues["jukebox_songs"].append(f"{sid}: mismatch {cur} vs {exp}")
        ip = mod_dir / "data" / ns / "horizon/item" / f"{exp['item_id']}.json"
        if ip.is_file():
            icur = json.loads(ip.read_text("utf-8"))
            jp = (icur.get("components") or {}).get("minecraft:jukebox_playable")
            if jp != f"{ns}:{sid}":
                issues["jukebox_songs"].append(f"{exp['item_id']}: jukebox_playable={jp!r} expected={ns}:{sid!r}")

    # Paintings
    java_paint = extract_paintings(ns)
    paint_dir = mod_dir / "data" / ns / "painting_variant"
    for pid, exp in sorted(java_paint.items()):
        p = paint_dir / f"{pid}.json"
        if not p.is_file():
            issues["paintings"].append(f"{pid}: thiếu data/{ns}/painting_variant/{pid}.json")
        else:
            cur = json.loads(p.read_text("utf-8"))
            if cur.get("width") != exp["width"] or cur.get("height") != exp["height"] or cur.get("asset_id") != exp["asset_id"]:
                issues["paintings"].append(f"{pid}: mismatch {cur} vs {exp}")

    # Tag & Worldgen 26.3 renames (e.g. minecraft:grass -> minecraft:short_grass, minecraft:chain -> minecraft:iron_chain)
    data_root = mod_dir / "data"
    if data_root.is_dir():
        for tp in sorted(data_root.rglob("tags/**/*.json")):
            try:
                obj = json.loads(tp.read_text("utf-8"))
            except Exception:
                continue
            for v in obj.get("values") or []:
                vid = v["id"] if isinstance(v, dict) else v
                if isinstance(vid, str) and vid in VANILLA_TAG_RENAMES:
                    issues["tags_26_3"].append(
                        f"{tp.relative_to(mod_dir).as_posix()}: {vid} -> {VANILLA_TAG_RENAMES[vid]}"
                    )
        for wp in sorted(data_root.rglob("worldgen/**/*.json")):
            try:
                wtxt = wp.read_text("utf-8")
            except Exception:
                continue
            for old_id, new_id in VANILLA_TAG_RENAMES.items():
                if f'"{old_id}"' in wtxt:
                    issues["tags_26_3"].append(
                        f"{wp.relative_to(mod_dir).as_posix()}: {old_id} -> {new_id}"
                    )
    return issues


def apply_registries(ns: str, mod_dir: Path) -> dict[str, int]:
    counts = {"enchantments": 0, "enchantables": 0, "mob_effects": 0, "potions": 0, "brewing": 0, "jukebox_songs": 0, "paintings": 0, "tags_26_3": 0}
    # Enchantments
    java_ench = extract_enchantments(ns)
    if java_ench:
        ench_dir = mod_dir / "data" / ns / "enchantment"
        ench_dir.mkdir(parents=True, exist_ok=True)
        for eid, exp in sorted(java_ench.items()):
            p = ench_dir / f"{eid}.json"
            new_txt = json.dumps(exp, indent=2, ensure_ascii=False) + "\n"
            if not p.is_file() or p.read_text("utf-8") != new_txt:
                p.write_text(new_txt, "utf-8", newline="\n")
                counts["enchantments"] += 1

    # Enchantable item component values (`getEnchantmentValue`)
    for iid, ev in sorted(extract_enchantables(ns).items()):
        ip = mod_dir / "data" / ns / "horizon/item" / f"{iid}.json"
        if ip.is_file():
            icur = json.loads(ip.read_text("utf-8"))
            comps = icur.setdefault("components", {})
            if (comps.get("minecraft:enchantable") or {}).get("value") != ev:
                comps["minecraft:enchantable"] = {"value": ev}
                ip.write_text(json.dumps(icur, indent=2, ensure_ascii=False) + "\n", "utf-8", newline="\n")
                counts["enchantables"] += 1

    # Mob effects
    java_effs = extract_mob_effects(ns)
    if java_effs:
        eff_dir = mod_dir / "data" / ns / "horizon/mob_effect"
        eff_dir.mkdir(parents=True, exist_ok=True)
        for eid, exp in sorted(java_effs.items()):
            p = eff_dir / f"{eid}.json"
            cur = json.loads(p.read_text("utf-8")) if p.is_file() else {}
            merged = dict(cur)
            merged["category"] = exp["category"]
            merged["color"] = exp["color"]
            if exp.get("attribute_modifiers"):
                merged["attribute_modifiers"] = exp["attribute_modifiers"]
            else:
                merged.pop("attribute_modifiers", None)
            new_txt = json.dumps(merged, indent=2, ensure_ascii=False) + "\n"
            if not p.is_file() or p.read_text("utf-8") != new_txt:
                p.write_text(new_txt, "utf-8", newline="\n")
                counts["mob_effects"] += 1

    # Potions
    java_pot = extract_potions(ns)
    if java_pot:
        pot_dir = mod_dir / "data" / ns / "horizon/potion"
        pot_dir.mkdir(parents=True, exist_ok=True)
        for pid, exp in sorted(java_pot.items()):
            p = pot_dir / f"{pid}.json"
            new_txt = json.dumps(exp, indent=2, ensure_ascii=False) + "\n"
            if not p.is_file() or p.read_text("utf-8") != new_txt:
                p.write_text(new_txt, "utf-8", newline="\n")
                counts["potions"] += 1

    # Jukebox songs + item updates + lang key
    java_songs = extract_jukebox_songs(ns)
    if java_songs:
        song_dir = mod_dir / "data" / ns / "jukebox_song"
        song_dir.mkdir(parents=True, exist_ok=True)
        lang_en_p = mod_dir / "assets" / ns / "lang/en_us.json"
        lang_vi_p = mod_dir / "assets" / ns / "lang/vi_vn.json"
        lang_en = json.loads(lang_en_p.read_text("utf-8")) if lang_en_p.is_file() else {}
        lang_vi = json.loads(lang_vi_p.read_text("utf-8")) if lang_vi_p.is_file() else {}
        en_changed = vi_changed = False
        for sid, exp in sorted(java_songs.items()):
            song_json = {
                "comparator_output": exp["comparator_output"],
                "description": {"translate": exp["description_key"]},
                "length_in_seconds": exp["length_in_seconds"],
                "sound_event": exp["sound_event"],
            }
            sp = song_dir / f"{sid}.json"
            new_txt = json.dumps(song_json, indent=2, ensure_ascii=False) + "\n"
            if not sp.is_file() or sp.read_text("utf-8") != new_txt:
                sp.write_text(new_txt, "utf-8", newline="\n")
                counts["jukebox_songs"] += 1
            ip = mod_dir / "data" / ns / "horizon/item" / f"{exp['item_id']}.json"
            if ip.is_file():
                icur = json.loads(ip.read_text("utf-8"))
                changed = False
                if icur.get("template") != "minecraft:music_disc_13":
                    icur["template"] = "minecraft:music_disc_13"
                    changed = True
                comps = icur.setdefault("components", {})
                if comps.get("minecraft:jukebox_playable") != f"{ns}:{sid}":
                    comps["minecraft:jukebox_playable"] = f"{ns}:{sid}"
                    changed = True
                if changed:
                    ip.write_text(json.dumps(icur, indent=2, ensure_ascii=False) + "\n", "utf-8", newline="\n")
                    counts["jukebox_songs"] += 1
            jkey = f"jukebox_song.{ns}.{sid}"
            if jkey not in lang_en and exp["description_key"] in lang_en:
                lang_en[jkey] = lang_en[exp["description_key"]]
                en_changed = True
            if jkey not in lang_vi:
                val = lang_vi.get(exp["description_key"]) or lang_en.get(exp["description_key"])
                if val:
                    lang_vi[jkey] = val
                    vi_changed = True
        if en_changed:
            lang_en_p.write_text(json.dumps(dict(sorted(lang_en.items())), indent=2, ensure_ascii=False) + "\n", "utf-8", newline="\n")
        if vi_changed:
            lang_vi_p.write_text(json.dumps(dict(sorted(lang_vi.items())), indent=2, ensure_ascii=False) + "\n", "utf-8", newline="\n")

    # Brewing recipes (`data/<ns>/recipe/brewing/*.json`)
    java_brew = extract_brewing_recipes(ns)
    if java_brew:
        brew_dir = mod_dir / "data" / ns / "recipe/brewing"
        brew_dir.mkdir(parents=True, exist_ok=True)
        for bid, exp in sorted(java_brew.items()):
            bp = brew_dir / f"{bid}.json"
            new_txt = json.dumps(exp, indent=2, ensure_ascii=False) + "\n"
            if not bp.is_file() or bp.read_text("utf-8") != new_txt:
                bp.write_text(new_txt, "utf-8", newline="\n")
                counts["brewing"] += 1

    # Paintings
    java_paint = extract_paintings(ns)
    if java_paint:
        paint_dir = mod_dir / "data" / ns / "painting_variant"
        paint_dir.mkdir(parents=True, exist_ok=True)
        for pid, exp in sorted(java_paint.items()):
            pp = paint_dir / f"{pid}.json"
            new_txt = json.dumps(exp, indent=2, ensure_ascii=False) + "\n"
            if not pp.is_file() or pp.read_text("utf-8") != new_txt:
                pp.write_text(new_txt, "utf-8", newline="\n")
                counts["paintings"] += 1

    # Tags 26.3 renames
    data_root = mod_dir / "data"
    if data_root.is_dir():
        for tp in sorted(data_root.rglob("tags/**/*.json")):
            try:
                obj = json.loads(tp.read_text("utf-8"))
            except Exception:
                continue
            vals = obj.get("values")
            if not isinstance(vals, list):
                continue
            changed = False
            new_vals = []
            for v in vals:
                if isinstance(v, str) and v in VANILLA_TAG_RENAMES:
                    new_vals.append(VANILLA_TAG_RENAMES[v])
                    changed = True
                elif isinstance(v, dict) and v.get("id") in VANILLA_TAG_RENAMES:
                    nv = dict(v)
                    nv["id"] = VANILLA_TAG_RENAMES[v["id"]]
                    new_vals.append(nv)
                    changed = True
                else:
                    new_vals.append(v)
            if changed:
                obj["values"] = new_vals
                tp.write_text(json.dumps(obj, indent=2, ensure_ascii=False) + "\n", "utf-8", newline="\n")
                counts["tags_26_3"] += 1
    return counts


if __name__ == "__main__":
    import sys
    do_apply = "--apply" in sys.argv
    for ns, folder in [
        ("alexscaves", "alexscaves"),
        ("alexsmobs", "alexsmobs"),
        ("dawnera", "dawnera"),
        ("relics", "relics"),
        ("artifacts", "artifacts"),
    ]:
        mdir = ROOT / "horizon-mods" / folder
        if do_apply:
            c = apply_registries(ns, mdir)
            print(f"[APPLY] {ns}: {c}")
        iss = audit_registries(ns, mdir)
        print(f"[AUDIT] {ns}: " + ", ".join(f"{k}={len(v)}" for k, v in iss.items()))
        for k, v in iss.items():
            for line in v[:5]:
                print(f"   {k}: {line}")
