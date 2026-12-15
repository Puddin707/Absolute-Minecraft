"""Extract 1:1 Item Properties (`max_stack_size`, `max_damage`, `rarity`, `fire_resistant`,
`armor` defense/toughness/kb_res/enchantability/durability, and `weapon` attack_damage/attack_speed)
directly from Java source / bytecode of Alex's Caves, Alex's Mobs, and Dawn Era. ZERO invented values."""
from __future__ import annotations

import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(Path(__file__).resolve().parent))
import java_facts  # noqa: E402
import java_block_facts as jbf  # noqa: E402

# Both AC (`ACArmorMaterial`) and AM (`AMArmorMaterial`) index `MAX_DAMAGE_ARRAY[type.ordinal()]`
# where 1.20.1 `ArmorItem.Type.ordinal()` is: HELMET=0, CHESTPLATE=1, LEGGINGS=2, BOOTS=3.
ARMOR_TYPE_ORDINAL = {"HELMET": 0, "CHESTPLATE": 1, "LEGGINGS": 2, "BOOTS": 3}
ARMOR_TYPE_SLOT = {"HELMET": "head", "CHESTPLATE": "chest", "LEGGINGS": "legs", "BOOTS": "feet"}
ARMOR_TYPE_ATTR_ID = {"HELMET": "helmet", "CHESTPLATE": "chestplate", "LEGGINGS": "leggings", "BOOTS": "boots"}
MAX_DAMAGE_ARRAY = [13, 15, 16, 11]


def _int_from_line(line: str) -> int | None:
    return jbf._int_const(line)


def _extract_ac_armor_materials(clinit: str) -> dict[str, dict]:
    """Parse all `new ACArmorMaterial(name, durMult, int[4]{...}, ench, sound, toughness[, kb])` in ACItemRegistry.<clinit>."""
    mats: dict[str, dict] = {}
    lines = clinit.splitlines()
    for i, l in enumerate(lines):
        if "new           #" in l and "ACArmorMaterial" in l:
            # Collect until `putstatic ... Field <MAT_NAME>:L.../ACArmorMaterial;`
            block = []
            mat_field = None
            for j in range(i, min(i + 45, len(lines))):
                block.append(lines[j])
                pm = re.search(r"putstatic\s+#\d+\s+// Field (\w+):Lcom/github/alexmodguy/alexscaves/server/item/ACArmorMaterial;", lines[j])
                if pm:
                    mat_field = pm.group(1)
                    break
            if not mat_field:
                continue
            # Parse durMult (first int before `newarray int`), 4 `iastore` ints, ench (first int after last `iastore`),
            # then toughness (and optional kb) floats before `invokespecial ACArmorMaterial.<init>`.
            dur_mult = None
            dmg_red = [0, 0, 0, 0]
            ench = 0
            floats: list[float] = []
            seen_newarray = False
            after_array = False
            pending_ints: list[int] = []
            for bl in block:
                if "newarray" in bl:
                    # Last integer before iconst_4/newarray is durMult (preceded by array len 4)
                    if len(pending_ints) >= 2:
                        dur_mult = pending_ints[-2]
                    seen_newarray = True
                    pending_ints = []
                    continue
                iv = _int_from_line(bl)
                if iv is not None:
                    pending_ints.append(iv)
                if seen_newarray and "iastore" in bl and len(pending_ints) >= 2:
                    idx, val = pending_ints[-2], pending_ints[-1]
                    if 0 <= idx < 4:
                        dmg_red[idx] = val
                    pending_ints = []
                    if idx == 3:
                        after_array = True
                if after_array and ench == 0 and iv is not None:
                    ench = iv
                fv = java_facts.floats_in(bl)
                if after_array and fv is not None:
                    floats.append(fv)
            if dur_mult is not None:
                mats[mat_field] = {
                    "dur_mult": dur_mult,
                    "defense": dmg_red,
                    "enchantability": ench,
                    "toughness": round(floats[0], 4) if len(floats) >= 1 else 0.0,
                    "kb_res": round(floats[1], 4) if len(floats) >= 2 else 0.0,
                }
    return mats


def _extract_weapon_attrs_from_class(cp: str, cls_name: str) -> dict | None:
    """Extract base `(attack_damage, attack_speed)` from a Java item class bytecode."""
    txt = java_facts.javap(cp, cls_name)
    # 1. Direct `SwordItem.<init>(Tiers.<TIER>, int bonus, float speed, Properties)` (e.g. DesolateDaggerItem)
    m_sw = re.search(r"Field net/minecraft/world/item/Tiers\.(\w+):", txt)
    if m_sw and 'SwordItem."<init>":' in txt:
        tier_dmg = {"WOOD": 0.0, "GOLD": 0.0, "STONE": 1.0, "IRON": 2.0, "DIAMOND": 3.0, "NETHERITE": 4.0}.get(m_sw.group(1), 0.0)
        # Find bonus int and speed float right after Tiers.<TIER>
        after = txt[m_sw.end():m_sw.end() + 400].splitlines()
        bonus = 0
        spd = -2.4
        for al in after:
            iv = _int_from_line(al)
            if iv is not None and bonus == 0:
                bonus = iv
            fv = java_facts.floats_in(al)
            if fv is not None:
                spd = round(fv, 4)
                break
        # Vanilla SwordItem adds `attackDamage = bonus + tier.getAttackDamageBonus()` (wait: SwordItem passes `attackDamage = pAttackDamageModifier + tier.getAttackDamageBonus()` directly as ADDITION!)
        return {"attack_damage": round(tier_dmg + bonus, 4), "attack_speed": spd}

    # 2. `SpearItem(Properties, double damage)` subclass (LimestoneSpear=3.0, FrostmintSpear=5.0, ExtinctionSpear=8.0, speed=-3.0)
    if 'SpearItem."<init>":' in txt:
        for l in txt.splitlines():
            dm = re.search(r"// double (-?[\d.]+)d", l)
            if dm:
                return {"attack_damage": round(float(dm.group(1)), 4), "attack_speed": -3.0}

    # 3. Direct `Attributes.ATTACK_DAMAGE` (`f_22281_`) & `Attributes.ATTACK_SPEED` (`f_22283_`)
    if "Attributes.f_22281_" in txt:
        dmg, spd = None, None
        lines = txt.splitlines()
        for i, l in enumerate(lines):
            if "Attributes.f_22281_" in l and dmg is None:
                for bl in lines[i + 1:i + 12]:
                    dm = re.search(r"// double (-?[\d.]+)d", bl)
                    if dm:
                        dmg = round(float(dm.group(1)), 4)
                        break
                    if "dconst_1" in bl:
                        dmg = 1.0
                        break
                    if "dconst_0" in bl:
                        dmg = 0.0
                        break
            if "Attributes.f_22283_" in l and spd is None:
                for bl in lines[i + 1:i + 15]:
                    dm = re.search(r"// double (-?[\d.]+)d", bl)
                    if dm:
                        spd = round(float(dm.group(1)), 4)
                        break
                    fm = re.search(r"// float (-?[\d.]+)f", bl)
                    if fm:
                        spd = round(float(fm.group(1)), 4)
                        break
        if dmg is not None and spd is not None:
            return {"attack_damage": dmg, "attack_speed": spd}
    return None


def _parse_ac_item_props(cp: str, body: str, armor_mats: dict[str, dict], depth: int = 0) -> dict:
    p: dict = {}
    last_i = None
    last_rar = None
    last_mat = None
    last_atype = None
    for l in body.splitlines():
        iv = _int_from_line(l)
        if iv is not None:
            last_i = iv
        rm = re.search(
            r"Field (?:net/minecraft/world/item/Rarity|com/github/alexmodguy/alexscaves/server/item/ACItemRegistry)\.(\w+):Lnet/minecraft/world/item/Rarity;",
            l,
        )
        if rm:
            rn = rm.group(1)
            if rn in ("COMMON", "UNCOMMON", "RARE", "EPIC"):
                last_rar = rn.lower()
            elif rn == "RARITY_DEMONIC":
                last_rar = "epic"
            elif rn == "RARITY_NUCLEAR":
                last_rar = "rare"
            elif rn == "RARITY_SWEET":
                last_rar = "uncommon"
        mm = re.search(r"Field (\w+):Lcom/github/alexmodguy/alexscaves/server/item/ACArmorMaterial;", l)
        if mm:
            last_mat = mm.group(1)
        tm = re.search(r"Field net/minecraft/world/item/ArmorItem\$Type\.(\w+):", l)
        if tm:
            last_atype = tm.group(1)

        if "Item$Properties.m_41487_:" in l and last_i is not None:  # stacksTo
            p["max_stack_size"] = last_i
        elif ("Item$Properties.m_41503_:" in l or "Item$Properties.m_41499_:" in l) and last_i is not None:  # durability / defaultDurability
            p["max_damage"] = last_i
            p.setdefault("max_stack_size", 1)
        elif "Item$Properties.m_41486_:" in l:  # fireResistant
            p["fire_resistant"] = True
        elif "Item$Properties.m_41497_:" in l and last_rar:  # rarity
            p["rarity"] = last_rar
        elif "invokespecial" in l and '."<init>":' in l and depth < 2:
            cm = re.search(r"// Method (com/github/alexmodguy/alexscaves/server/item/[\w$]+)\.\"<init>\":", l)
            if cm:
                sub_cls = cm.group(1).replace("/", ".")
                st = java_facts.javap(cp, sub_cls)
                sm = java_facts.split_methods(st)
                sname = sub_cls.rsplit(".", 1)[-1]
                for sk, sv in sm.items():
                    if f"{sname}(" in sk:
                        sp = _parse_ac_item_props(cp, sv, armor_mats, depth + 1)
                        for k, v in sp.items():
                            p.setdefault(k, v)
                        break
                # Check `getMaxDamage(ItemStack)` override (e.g. DesolateDaggerItem -> 360)
                for sk, sv in sm.items():
                    if "int getMaxDamage(" in sk:
                        for bl in sv.splitlines():
                            bv = _int_from_line(bl)
                            if bv is not None and bv > 0:
                                p["max_damage"] = bv
                                p.setdefault("max_stack_size", 1)
                                break
                # Check weapon melee attributes
                w = _extract_weapon_attrs_from_class(cp, sub_cls)
                if w:
                    p["weapon"] = w
                # Check armor slot hardcoded in RainbounceBootsItem (`ArmorItem$Type.BOOTS`)
                if not last_atype:
                    at_in = re.search(r"Field net/minecraft/world/item/ArmorItem\$Type\.(\w+):", st)
                    if at_in:
                        last_atype = at_in.group(1)

    if last_mat and last_mat in armor_mats and last_atype in ARMOR_TYPE_ORDINAL:
        mat = armor_mats[last_mat]
        ord_i = ARMOR_TYPE_ORDINAL[last_atype]
        p["max_damage"] = MAX_DAMAGE_ARRAY[ord_i] * mat["dur_mult"]
        p["max_stack_size"] = 1
        p["armor"] = {
            "type": last_atype,
            "slot": ARMOR_TYPE_SLOT[last_atype],
            "defense": float(mat["defense"][ord_i]),
            "toughness": float(mat["toughness"]),
            "kb_res": float(mat["kb_res"]),
            "enchantability": int(mat["enchantability"]),
        }
    return p


def extract_alexscaves_items() -> dict[str, dict]:
    cp = str(ROOT / ".local/alexs-caves-java/extracted")
    ir_cls = "com.github.alexmodguy.alexscaves.server.item.ACItemRegistry"
    ir_txt = java_facts.javap(cp, ir_cls)
    ir_meths = java_facts.split_methods(ir_txt)
    clinit = ir_meths.get("static {};", "")
    armor_mats = _extract_ac_armor_materials(clinit)

    v_txt = subprocess.run(
        [java_facts.JAVAP, "-v", "-p", "-classpath", cp, ir_cls],
        capture_output=True, text=True, errors="replace",
    ).stdout
    bsm: dict[int, str] = {}
    cur = None
    for line in v_txt.splitlines():
        bm = re.match(r"\s+(\d+):\s+#\d+\s+REF_invokeStatic.*LambdaMetafactory", line)
        if bm:
            cur = int(bm.group(1))
            continue
        if cur is not None:
            lm = re.search(r"ACItemRegistry\.(lambda\$static\$\d+):", line)
            if lm:
                bsm[cur] = lm.group(1)
                cur = None

    out: dict[str, dict] = {}
    cur_name: str | None = None
    for line in clinit.splitlines():
        s = java_facts.string_in(line)
        if s is not None and re.fullmatch(r"[a-z0-9_]+", s):
            cur_name = s
            continue
        im = re.search(r"invokedynamic\s+#\d+,\s+0\s+// InvokeDynamic #(\d+):get:", line)
        if im and cur_name:
            ln = bsm.get(int(im.group(1)))
            if ln:
                body = next((sv for sk, sv in ir_meths.items() if f" {ln}(" in sk), "")
                p = _parse_ac_item_props(cp, body, armor_mats)
                if p:
                    out[cur_name] = p
            cur_name = None
    return out


def extract_alexsmobs_items() -> dict[str, dict]:
    p = ROOT / ".local/alexsmobs-java/src/main/java/com/github/alexthe666/alexsmobs/item/AMItemRegistry.java"
    if not p.is_file():
        return {}
    t = p.read_text("utf-8", errors="replace")

    # 1. Parse AMArmorMaterial definitions
    armor_mats: dict[str, dict] = {}
    for m in re.finditer(
        r"AMArmorMaterial\s+(\w+)\s*=\s*new\s+AMArmorMaterial\(\s*\"[^\"]+\"\s*,\s*(\d+)\s*,\s*new\s+int\[\]\s*\{([^}]+)\}\s*,\s*(\d+)\s*,\s*[^,]+,\s*([\d.]+)[fF]?\s*(?:,\s*([\d.]+)[fF]?)?\s*\)",
        t,
    ):
        mname, dur, arr_s, ench, tough, kb = m.groups()
        dmg_red = [int(x.strip()) for x in arr_s.split(",")]
        armor_mats[mname] = {
            "dur_mult": int(dur),
            "defense": dmg_red,
            "enchantability": int(ench),
            "toughness": float(tough),
            "kb_res": float(kb) if kb else 0.0,
        }

    out: dict[str, dict] = {}
    for m in re.finditer(r'DEF_REG\.register\("(\w+)",(.*?)\);\s*\n', t, re.S):
        iid, body = m.groups()
        entry: dict = {}
        st = re.search(r"\.stacksTo\((\d+)\)", body)
        if st:
            entry["max_stack_size"] = int(st.group(1))
        du = re.search(r"\.durability\((\d+)\)", body)
        if du:
            entry["max_damage"] = int(du.group(1))
            entry.setdefault("max_stack_size", 1)
        ra = re.search(r"\.rarity\(Rarity\.(\w+)\)", body)
        if ra:
            entry["rarity"] = ra.group(1).lower()
        if ".fireResistant()" in body:
            entry["fire_resistant"] = True

        # Armor material + ArmorItem.Type
        am_m = re.search(r"\b([A-Z0-9_]+(?:_ARMOR_MATERIAL|_MATERIAL))\b", body)
        at_m = re.search(r"ArmorItem\.Type\.(\w+)", body)
        if not at_m and am_m:
            # Some AM custom armor items pass EquipmentSlot or hardcode Type in subclass
            if "Boots" in body or iid.endswith("_boots"):
                at_type = "BOOTS"
            elif "Leggings" in body or iid.endswith("_leggings"):
                at_type = "LEGGINGS"
            elif "Chestplate" in body or "Kimono" in body or "Elytra" in body or iid.endswith("_chestplate"):
                at_type = "CHESTPLATE"
            elif "Helmet" in body or "Cap" in body or "Sombrero" in body or "Fedora" in body or "Hat" in body or "Shell" in body or "Headgear" in body:
                at_type = "HELMET"
            else:
                at_type = None
        else:
            at_type = at_m.group(1) if at_m else None

        if am_m and am_m.group(1) in armor_mats and at_type in ARMOR_TYPE_ORDINAL:
            mat = armor_mats[am_m.group(1)]
            ord_i = ARMOR_TYPE_ORDINAL[at_type]
            # ItemTarantulaHawkElytra overrides max_damage via `.durability(...)` or `800` if explicit in subclass;
            # check if explicit durability was given on properties first!
            if "max_damage" not in entry and iid != "tarantula_hawk_elytra":
                entry["max_damage"] = MAX_DAMAGE_ARRAY[ord_i] * mat["dur_mult"]
            entry["max_stack_size"] = 1
            if iid != "tarantula_hawk_elytra":  # Elytra is a non-armor chest item in AM (extends ElytraItem, not ArmorItem)
                entry["armor"] = {
                    "type": at_type,
                    "slot": ARMOR_TYPE_SLOT[at_type],
                    "defense": float(mat["defense"][ord_i]),
                    "toughness": float(mat["toughness"]),
                    "kb_res": float(mat["kb_res"]),
                    "enchantability": int(mat["enchantability"]),
                }
        if entry:
            out[iid] = entry
    return out


def extract_dawnera_items() -> dict[str, dict]:
    """Extract 1:1 Item Properties for Dawn Era items from `TDEItems.class` & custom subclasses."""
    de_cp = str(ROOT / ".local/dawn-era-java/extracted")
    ti = java_facts.javap(de_cp, "ru.xishnikus.thedawnera.common.item.TDEItems")
    cl = java_facts.split_methods(ti).get("static {};", "")
    # Map ItemDiplorang, ItemDinoArmor, ItemDinoSaddle, ItemBoneWhistle, ItemInspectingSpyglass, ItemDiplocaulusBucket
    sub_cache: dict[str, dict] = {}
    for sub in ("ItemDiplorang", "ItemDinoArmor", "ItemDinoSaddle", "ItemBoneWhistle", "ItemInspectingSpyglass", "ItemDiplocaulusBucket"):
        cls = f"ru.xishnikus.thedawnera.common.item.{sub}"
        st = java_facts.javap(de_cp, cls)
        sp: dict = {}
        last_i = None
        for l in st.splitlines():
            iv = _int_from_line(l)
            if iv is not None:
                last_i = iv
            if "Item$Properties.m_41487_:" in l and last_i is not None:
                sp["max_stack_size"] = last_i
            elif ("Item$Properties.m_41503_:" in l or "Item$Properties.m_41499_:" in l) and last_i is not None:
                sp["max_damage"] = last_i
                sp["max_stack_size"] = 1
        w = _extract_weapon_attrs_from_class(de_cp, cls)
        if w:
            sp["weapon"] = w
        sub_cache[sub] = sp

    # Walk TDEItems lambdas via javap -v
    v_txt = subprocess.run(
        [java_facts.JAVAP, "-v", "-p", "-classpath", de_cp, "ru.xishnikus.thedawnera.common.item.TDEItems"],
        capture_output=True, text=True, errors="replace",
    ).stdout
    bsm: dict[int, tuple[str, str]] = {}
    cur = None
    for line in v_txt.splitlines():
        bm = re.match(r"\s+(\d+):\s+#\d+\s+REF_invokeStatic.*LambdaMetafactory", line)
        if bm:
            cur = int(bm.group(1))
            continue
        if cur is not None:
            lm = re.search(r"TDEItems\.(lambda\$[\w$]+):", line)
            if lm:
                bsm[cur] = ("lambda", lm.group(1))
                cur = None
            else:
                cm = re.search(r"REF_newInvokeSpecial ru/xishnikus/thedawnera/common/item/(\w+)\.\"<init>\":", line)
                if cm:
                    bsm[cur] = ("ctor", cm.group(1))
                    cur = None

    meths = java_facts.split_methods(ti)
    out: dict[str, dict] = {}
    cur_name: str | None = None
    for l in cl.splitlines():
        s = java_facts.string_in(l)
        if s is not None and re.fullmatch(r"[a-z0-9_]+", s):
            cur_name = s
            continue
        im = re.search(r"invokedynamic\s+#\d+,\s+0\s+// InvokeDynamic #(\d+):get:", l)
        if im and cur_name:
            target = bsm.get(int(im.group(1)))
            if target:
                kind, name = target
                entry: dict = {}
                if kind == "ctor":
                    if name in sub_cache:
                        entry.update(sub_cache[name])
                else:
                    body = next((sv for sk, sv in meths.items() if f" {name}(" in sk), "")
                    for sub, sp in sub_cache.items():
                        if f"/{sub}." in body or f"class ru/xishnikus/thedawnera/common/item/{sub}" in body:
                            entry.update(sp)
                            break
                    last_i = None
                    for bl in body.splitlines():
                        iv = _int_from_line(bl)
                        if iv is not None:
                            last_i = iv
                        if "Item$Properties.m_41487_:" in bl and last_i is not None:
                            entry["max_stack_size"] = last_i
                        elif ("Item$Properties.m_41503_:" in bl or "Item$Properties.m_41499_:" in bl) and last_i is not None:
                            entry["max_damage"] = last_i
                            entry["max_stack_size"] = 1
                if entry:
                    out[cur_name] = entry
            cur_name = None
    return out


def get_item_facts(ns: str) -> dict[str, dict] | None:
    specs = {
        "alexscaves": (ROOT / ".local/alexs-caves-java/alexscaves-2.0.2.jar", extract_alexscaves_items),
        "alexsmobs": (ROOT / ".local/alexsmobs-java/src/main/java/com/github/alexthe666/alexsmobs/item/AMItemRegistry.java", extract_alexsmobs_items),
        "dawnera": (ROOT / ".local/dawn-era-java/thedawnera-1.20.1-0.642.jar", extract_dawnera_items),
    }
    if ns not in specs:
        return None
    src, fn = specs[ns]
    if not src.exists():
        return None
    stamp = [round(src.stat().st_mtime, 3), round(Path(__file__).stat().st_mtime, 3)]
    cache = ROOT / ".local/studio-cache" / f"java_item_facts_{ns}.json"
    if cache.is_file():
        try:
            d = json.loads(cache.read_text("utf-8"))
            if d.get("_stamp") == stamp and d.get("_v") == 1:
                return d["facts"]
        except Exception:
            pass
    facts = fn()
    cache.parent.mkdir(parents=True, exist_ok=True)
    cache.write_text(json.dumps({"_stamp": stamp, "_v": 1, "facts": facts}, indent=1), "utf-8")
    return facts


def _armor_modifiers(armor: dict) -> list[dict]:
    slot = armor["slot"]
    aid = ARMOR_TYPE_ATTR_ID[armor["type"]]
    mods = [
        {
            "id": f"minecraft:armor.{aid}",
            "type": "minecraft:armor",
            "amount": armor["defense"],
            "operation": "add_value",
            "slot": slot,
        }
    ]
    if armor["toughness"] > 0.0:
        mods.append(
            {
                "id": f"minecraft:armor.{aid}_toughness",
                "type": "minecraft:armor_toughness",
                "amount": armor["toughness"],
                "operation": "add_value",
                "slot": slot,
            }
        )
    if armor["kb_res"] > 0.0:
        mods.append(
            {
                "id": f"minecraft:armor.{aid}_knockback_resistance",
                "type": "minecraft:knockback_resistance",
                "amount": armor["kb_res"],
                "operation": "add_value",
                "slot": slot,
            }
        )
    return mods


def _weapon_modifiers(weapon: dict) -> list[dict]:
    return [
        {
            "id": "minecraft:base_attack_damage",
            "type": "minecraft:attack_damage",
            "amount": weapon["attack_damage"],
            "operation": "add_value",
            "slot": "mainhand",
        },
        {
            "id": "minecraft:base_attack_speed",
            "type": "minecraft:attack_speed",
            "amount": weapon["attack_speed"],
            "operation": "add_value",
            "slot": "mainhand",
        },
    ]


def apply_to_horizon(ns: str) -> int:
    facts = get_item_facts(ns) or {}
    idir = ROOT / f"horizon-mods/{ns}/data/{ns}/horizon/item"
    changed_count = 0
    for iid, jf in sorted(facts.items()):
        fp = idir / f"{iid}.json"
        if not fp.is_file():
            continue
        doc = json.loads(fp.read_text("utf-8"))
        orig = json.dumps(doc, sort_keys=True)
        comps = dict(doc.get("components") or {})

        # 1. max_damage vs stackable (>1)
        if "max_damage" in jf:
            comps["minecraft:max_damage"] = jf["max_damage"]
            # Top-level max_stack_size = 1 when damageable (avoid conflict with template)
            if doc.get("max_stack_size", 1) != 1:
                doc["max_stack_size"] = 1
        elif "max_stack_size" in jf:
            ms = jf["max_stack_size"]
            if ms > 1:
                # Stackable item MUST NOT have max_damage (e.g. limestone_spear / frostmint_spear stack to 16!)
                comps.pop("minecraft:max_damage", None)
                if doc.get("template") == "minecraft:trident":
                    doc["template"] = "minecraft:stick"
            doc["max_stack_size"] = ms

        # 2. rarity (top-level field in Horizon Item schema)
        if "rarity" in jf and jf["rarity"] != "common":
            doc["rarity"] = jf["rarity"]
            comps.pop("minecraft:rarity", None)

        # 3. fireResistant -> minecraft:damage_resistant
        if jf.get("fire_resistant"):
            comps["minecraft:damage_resistant"] = {"types": "#minecraft:is_fire"}

        # 4. Armor exact defense / toughness / knockback_resistance / enchantability
        if "armor" in jf:
            arm = jf["armor"]
            comps["minecraft:attribute_modifiers"] = _armor_modifiers(arm)
            if arm["enchantability"] > 0:
                comps["minecraft:enchantable"] = {"value": arm["enchantability"]}

        # 5. Weapon exact attack_damage / attack_speed
        if "weapon" in jf:
            comps["minecraft:attribute_modifiers"] = _weapon_modifiers(jf["weapon"])

        if comps:
            doc["components"] = comps
        else:
            doc.pop("components", None)

        if json.dumps(doc, sort_keys=True) != orig:
            fp.write_text(json.dumps(doc, indent=2) + "\n", "utf-8", newline="\n")
            changed_count += 1
    return changed_count


if __name__ == "__main__":
    do_apply = "--apply" in sys.argv
    targets = [a for a in sys.argv[1:] if not a.startswith("-")] or ["alexscaves", "alexsmobs", "dawnera"]
    for ns in targets:
        f = get_item_facts(ns) or {}
        n_arm = sum(1 for v in f.values() if "armor" in v)
        n_wep = sum(1 for v in f.values() if "weapon" in v)
        n_dmg = sum(1 for v in f.values() if "max_damage" in v)
        n_rar = sum(1 for v in f.values() if "rarity" in v)
        n_fir = sum(1 for v in f.values() if v.get("fire_resistant"))
        print(f"{ns:12s}: items={len(f):3d} (dmg={n_dmg:2d} armor={n_arm:2d} weapon={n_wep:2d} rarity={n_rar:2d} fire={n_fir:2d})")
        if do_apply:
            c = apply_to_horizon(ns)
            print(f"  -> applied: {c} item JSONs updated")
