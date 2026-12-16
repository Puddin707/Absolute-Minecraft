"""Migrate & validate mod loot tables and recipes against the exact MC 26.3 schema
parsed by Horizon (`crates/horizon-world/src/loot.rs` & `crates/horizon-items/src/items.rs`).

Zero gameplay values are invented or altered — only MC 1.20.1 -> MC 26.3 structural keys
(`conditions` -> `condition`, `functions` -> `modifier`, `condition`/`function` -> `type`,
un-namespaced `item`/`set_count` -> `minecraft:*`, untyped `{min,max}` -> `minecraft:uniform`,
`looting_enchant` -> `enchanted_count_increase`, `random_chance_with_looting` ->
`random_chance_with_enchanted_bonus`, `set_nbt` -> `set_custom_data`, `match_tool` predicates,
`entity_properties` `minecraft:flags`/`minecraft:equipment`, `loot_table` `name` -> `value`,
`tag` `name` -> `items`, `minecraft:scute` -> `minecraft:turtle_scute`, and recipe `result`/`ingredient`)."""
from __future__ import annotations

import copy
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]

ITEM_RENAMES = {
    "minecraft:scute": "minecraft:turtle_scute",
    "minecraft:grass": "minecraft:short_grass",
}


def _ns(s: str) -> str:
    return s if ":" in s else f"minecraft:{s}"


def _convert_number_provider(v):
    if isinstance(v, dict):
        out = dict(v)
        if "type" in out and isinstance(out["type"], str):
            out["type"] = _ns(out["type"])
        elif "min" in out and "max" in out:
            out["type"] = "minecraft:uniform"
        for k in ("min", "max", "n", "p", "value"):
            if k in out:
                out[k] = _convert_number_provider(out[k])
        return out
    return v


def _convert_item_predicate(p: dict) -> dict:
    out = dict(p)
    if "tag" in out and "items" not in out:
        tag = out.pop("tag")
        if isinstance(tag, str):
            out["items"] = tag if tag.startswith("#") else f"#{tag}"
    if "items" in out and isinstance(out["items"], list) and len(out["items"]) == 1 and isinstance(out["items"][0], str):
        out["items"] = out["items"][0]
    if "enchantments" in out:
        old_e = out.pop("enchantments")
        preds = dict(out.get("predicates") or {})
        new_e = []
        for e in (old_e if isinstance(old_e, list) else []):
            if isinstance(e, dict):
                ne = dict(e)
                if "enchantment" in ne and "enchantments" not in ne:
                    ne["enchantments"] = _ns(ne.pop("enchantment"))
                new_e.append(ne)
        preds["minecraft:enchantments"] = new_e
        out["predicates"] = preds
    if isinstance(out.get("predicates"), dict):
        preds = dict(out["predicates"])
        if isinstance(preds.get("minecraft:enchantments"), list):
            fixed = []
            for e in preds["minecraft:enchantments"]:
                if isinstance(e, dict):
                    ne = dict(e)
                    if "enchantment" in ne and "enchantments" not in ne:
                        ne["enchantments"] = _ns(ne.pop("enchantment"))
                    fixed.append(ne)
                else:
                    fixed.append(e)
            preds["minecraft:enchantments"] = fixed
        out["predicates"] = preds
    return out


def _convert_entity_predicate(p: dict) -> dict:
    out = dict(p)
    if "flags" in out and "minecraft:flags" not in out:
        out["minecraft:flags"] = out.pop("flags")
    if "type" in out and "minecraft:entity_type" not in out:
        out["minecraft:entity_type"] = out.pop("type")
    if "equipment" in out and "minecraft:equipment" not in out:
        eq = out.pop("equipment")
        if isinstance(eq, dict):
            eq = {k: (_convert_item_predicate(v) if isinstance(v, dict) else v) for k, v in eq.items()}
        out["minecraft:equipment"] = eq
    elif isinstance(out.get("minecraft:equipment"), dict):
        out["minecraft:equipment"] = {
            k: (_convert_item_predicate(v) if isinstance(v, dict) else v)
            for k, v in out["minecraft:equipment"].items()
        }
    if "slots" in out and "minecraft:slots" not in out:
        sl = out.pop("slots")
        if isinstance(sl, dict):
            sl = {k: (_convert_item_predicate(v) if isinstance(v, dict) else v) for k, v in sl.items()}
        out["minecraft:slots"] = sl
    if "vehicle" in out and "minecraft:vehicle" not in out:
        vh = out.pop("vehicle")
        out["minecraft:vehicle"] = _convert_entity_predicate(vh) if isinstance(vh, dict) else vh
    return out


def _convert_condition_obj(c):
    if isinstance(c, str):
        return _ns(c)
    if isinstance(c, list):
        conv = [_convert_condition_obj(x) for x in c]
        if len(conv) == 1:
            return conv[0]
        return {"type": "minecraft:all_of", "terms": conv}
    if not isinstance(c, dict):
        return c
    out = dict(c)
    if "condition" in out and "type" not in out:
        out["type"] = _ns(out.pop("condition"))
    elif "type" in out and isinstance(out["type"], str):
        out["type"] = _ns(out["type"])

    t = out.get("type", "")
    if t == "minecraft:alternative":
        out["type"] = t = "minecraft:any_of"

    if t == "minecraft:inverted" and "term" in out:
        out["term"] = _convert_condition_obj(out["term"])
    elif t in ("minecraft:any_of", "minecraft:all_of") and isinstance(out.get("terms"), list):
        out["terms"] = [_convert_condition_obj(x) for x in out["terms"]]
    elif t == "minecraft:match_tool" and isinstance(out.get("predicate"), dict):
        out["predicate"] = _convert_item_predicate(out["predicate"])
    elif t == "minecraft:entity_properties" and isinstance(out.get("predicate"), dict):
        out["predicate"] = _convert_entity_predicate(out["predicate"])
    elif t == "minecraft:damage_source_properties" and isinstance(out.get("predicate"), dict):
        pr = dict(out["predicate"])
        for dk in ("direct_entity", "source_entity"):
            if isinstance(pr.get(dk), dict):
                pr[dk] = _convert_entity_predicate(pr[dk])
        out["predicate"] = pr
    elif t == "minecraft:random_chance" and "chance" in out:
        out["chance"] = _convert_number_provider(out["chance"])
    elif t == "minecraft:random_chance_with_looting":
        ch = float(out.pop("chance", 0.0))
        mult = float(out.pop("looting_multiplier", 0.0))
        out["type"] = "minecraft:random_chance_with_enchanted_bonus"
        out["enchantment"] = "minecraft:looting"
        out["unenchanted_chance"] = ch
        out["enchanted_chance"] = {
            "type": "minecraft:linear",
            "base": round(ch + mult, 6),
            "per_level_above_first": mult,
        }
    return out


def _convert_cond_field(obj: dict) -> None:
    if "conditions" in obj:
        old = obj.pop("conditions")
        if old:
            obj["condition"] = _convert_condition_obj(old)
    elif "condition" in obj:
        cur = obj["condition"]
        if cur == []:
            obj.pop("condition")
        else:
            obj["condition"] = _convert_condition_obj(cur)


def _convert_modifier_obj(f):
    if isinstance(f, str):
        return _ns(f)
    if not isinstance(f, dict):
        return f
    out = dict(f)
    if "function" in out and "type" not in out:
        out["type"] = _ns(out.pop("function"))
    elif "type" in out and isinstance(out["type"], str):
        out["type"] = _ns(out["type"])

    _convert_cond_field(out)
    t = out.get("type", "")
    if t == "minecraft:looting_enchant":
        out["type"] = t = "minecraft:enchanted_count_increase"
        out.setdefault("enchantment", "minecraft:looting")
    elif t == "minecraft:set_nbt":
        out["type"] = t = "minecraft:set_custom_data"
    elif t == "minecraft:copy_nbt":
        out["type"] = t = "minecraft:copy_custom_data"

    if t in ("minecraft:set_count", "minecraft:enchanted_count_increase") and "count" in out:
        out["count"] = _convert_number_provider(out["count"])
    elif t == "minecraft:set_damage" and "damage" in out:
        out["damage"] = _convert_number_provider(out["damage"])
    elif t == "minecraft:enchant_with_levels" and "levels" in out:
        out["levels"] = _convert_number_provider(out["levels"])
    elif t == "minecraft:apply_bonus" and isinstance(out.get("formula"), str):
        out["formula"] = _ns(out["formula"])
    elif t == "minecraft:sequence" and isinstance(out.get("functions"), list):
        out["functions"] = [_convert_modifier_obj(x) for x in out["functions"]]
    elif t == "minecraft:filtered":
        if isinstance(out.get("item_filter"), dict):
            out["item_filter"] = _convert_item_predicate(out["item_filter"])
        for bk in ("on_pass", "on_fail"):
            if bk in out:
                out[bk] = _convert_mod_list(out[bk])
    elif t == "minecraft:set_item" and isinstance(out.get("item"), str):
        out["item"] = ITEM_RENAMES.get(out["item"], out["item"])
    return out


def _convert_mod_list(v):
    if isinstance(v, list):
        return [_convert_modifier_obj(x) for x in v]
    return _convert_modifier_obj(v)


def _convert_mod_field(obj: dict) -> None:
    if "functions" in obj:
        old = obj.pop("functions")
        if old:
            obj["modifier"] = _convert_mod_list(old)
    elif "modifier" in obj:
        cur = obj["modifier"]
        if cur == []:
            obj.pop("modifier")
        else:
            obj["modifier"] = _convert_mod_list(cur)


def _convert_entry(e: dict) -> dict:
    out = dict(e)
    if "type" in out and isinstance(out["type"], str):
        out["type"] = _ns(out["type"])
    _convert_cond_field(out)
    _convert_mod_field(out)
    t = out.get("type", "")
    if t == "minecraft:item" and isinstance(out.get("name"), str):
        out["name"] = ITEM_RENAMES.get(_ns(out["name"]), _ns(out["name"]))
    elif t == "minecraft:loot_table":
        if "name" in out and "value" not in out:
            out["value"] = out.pop("name")
        if isinstance(out.get("value"), dict):
            out["value"] = convert_loot_table(out["value"])
    elif t == "minecraft:tag":
        if "name" in out and "items" not in out:
            tag = out.pop("name")
            if isinstance(tag, str):
                out["items"] = tag if tag.startswith("#") else f"#{tag}"
    if isinstance(out.get("children"), list):
        out["children"] = [_convert_entry(c) if isinstance(c, dict) else c for c in out["children"]]
    return out


def convert_loot_table(doc: dict) -> dict:
    out = copy.deepcopy(doc)
    _convert_mod_field(out)
    if isinstance(out.get("pools"), list):
        new_pools = []
        for pool in out["pools"]:
            if not isinstance(pool, dict):
                new_pools.append(pool)
                continue
            p = dict(pool)
            _convert_cond_field(p)
            _convert_mod_field(p)
            if "rolls" in p:
                p["rolls"] = _convert_number_provider(p["rolls"])
            if "bonus_rolls" in p:
                p["bonus_rolls"] = _convert_number_provider(p["bonus_rolls"])
            if isinstance(p.get("entries"), list):
                p["entries"] = [_convert_entry(e) if isinstance(e, dict) else e for e in p["entries"]]
            new_pools.append(p)
        out["pools"] = new_pools
    return out


def _convert_ing(v):
    if isinstance(v, dict):
        if "item" in v and len(v) == 1:
            return v["item"]
        if "tag" in v and len(v) == 1:
            t = v["tag"]
            return t if t.startswith("#") else f"#{t}"
        return v
    if isinstance(v, list):
        return [_convert_ing(x) for x in v]
    return v


def convert_recipe(doc: dict) -> dict:
    out = copy.deepcopy(doc)
    res = out.get("result")
    if isinstance(res, str):
        out["result"] = {"id": res}
    elif isinstance(res, dict) and "item" in res and "id" not in res:
        nr = dict(res)
        nr["id"] = nr.pop("item")
        out["result"] = nr
    if "ingredient" in out:
        out["ingredient"] = _convert_ing(out["ingredient"])
    if isinstance(out.get("ingredients"), list):
        out["ingredients"] = [_convert_ing(x) for x in out["ingredients"]]
    if isinstance(out.get("key"), dict):
        out["key"] = {k: _convert_ing(v) for k, v in out["key"].items()}
    for fk in ("template", "base", "addition"):
        if fk in out:
            out[fk] = _convert_ing(out[fk])
    return out


def convert_advancement(doc: dict) -> dict:
    """Migrate MC 1.20.1 advancement JSON to exact MC 26.3 schema parsed by `advancements.rs`."""
    out = copy.deepcopy(doc)

    def _conv_item_pred(it):
        if not isinstance(it, dict):
            return it
        r = _convert_item_predicate(it)
        if "nbt" in r:
            nbt = r.pop("nbt")
            preds = dict(r.get("predicates") or {})
            preds.setdefault("minecraft:custom_data", nbt)
            r["predicates"] = preds
        return r

    def _conv_ent_pred(e):
        if isinstance(e, list):
            return [_conv_ent_pred(x) for x in e]
        if not isinstance(e, dict):
            return e
        # Loot-condition wrapped entity predicate: `{"condition": "minecraft:entity_properties", "predicate": ...}`
        if ("condition" in e or "type" in e) and "predicate" in e and str(e.get("condition") or e.get("type", "")).endswith("entity_properties"):
            r = dict(e)
            if "condition" in r and "type" not in r:
                r["type"] = _ns(r.pop("condition"))
            if isinstance(r.get("predicate"), dict):
                r["predicate"] = _conv_ent_pred(r["predicate"])
            return r
        r = _convert_entity_predicate(e)
        if "passenger" in r and "minecraft:passenger" not in r:
            r["minecraft:passenger"] = _conv_ent_pred(r.pop("passenger"))
        elif "minecraft:passenger" in r:
            r["minecraft:passenger"] = _conv_ent_pred(r["minecraft:passenger"])
        if "minecraft:vehicle" in r and isinstance(r["minecraft:vehicle"], dict):
            r["minecraft:vehicle"] = _conv_ent_pred(r["minecraft:vehicle"])
        if "type_specific" in r and isinstance(r["type_specific"], dict):
            ts = dict(r.pop("type_specific"))
            ts_t = str(ts.pop("type", "")).removeprefix("minecraft:")
            if ts_t in ("player", "lightning", "fishing_hook"):
                if "looking_at" in ts and isinstance(ts["looking_at"], dict):
                    ts["looking_at"] = _conv_ent_pred(ts["looking_at"])
                r[f"minecraft:type_specific/{ts_t}"] = ts
            else:
                ts["type"] = ts_t
                r["type_specific"] = ts
        return r

    disp = out.get("display")
    if isinstance(disp, dict) and isinstance(disp.get("icon"), dict):
        icon = dict(disp["icon"])
        if "item" in icon and "id" not in icon:
            icon["id"] = icon.pop("item")
        disp["icon"] = icon

    crits = out.get("criteria")
    if isinstance(crits, dict):
        for cn, co in crits.items():
            if not isinstance(co, dict):
                continue
            trig = str(co.get("trigger", ""))
            cond = co.get("conditions")
            if not isinstance(cond, dict):
                continue
            if trig.endswith("recipe_unlocked") and "recipe" in cond and "recipes" not in cond:
                cond["recipes"] = cond.pop("recipe")
            def _wrap_ctx_pred(v):
                if isinstance(v, list):
                    terms = [_wrap_ctx_pred(x) for x in v]
                    return terms[0] if len(terms) == 1 else {"type": "minecraft:all_of", "terms": terms}
                if isinstance(v, dict) and "type" not in v:
                    return {"type": "minecraft:entity_properties", "entity": "this", "predicate": v}
                return v

            for ek in ("entity", "player", "parent", "partner", "child", "villager", "victims"):
                if ek in cond and not trig.endswith("impossible"):
                    conv_v = _conv_ent_pred(cond[ek])
                    if ek == "victims" and isinstance(conv_v, list):
                        cond[ek] = [_wrap_ctx_pred(x) for x in conv_v]
                    else:
                        cond[ek] = _wrap_ctx_pred(conv_v)
            if "item" in cond and isinstance(cond["item"], dict):
                cond["item"] = _conv_item_pred(cond["item"])
            if "items" in cond and isinstance(cond["items"], list):
                cond["items"] = [_conv_item_pred(x) for x in cond["items"]]
            if "damage" in cond and isinstance(cond["damage"], dict):
                dmg = cond["damage"]
                if "source_entity" in dmg:
                    dmg["source_entity"] = _conv_ent_pred(dmg["source_entity"])
                if isinstance(dmg.get("type"), dict):
                    for dk in ("direct_entity", "source_entity"):
                        if dk in dmg["type"]:
                            dmg["type"][dk] = _conv_ent_pred(dmg["type"][dk])
    return out


def find_advancement_issues(mod_root: Path) -> list[str]:
    bad = []
    for fp in sorted(mod_root.rglob("*.json")):
        rel = str(fp.relative_to(mod_root)).replace("\\", "/")
        if "/advancement/" not in rel:
            continue
        try:
            doc = json.loads(fp.read_text("utf-8"))
        except Exception:
            continue
        if isinstance(doc, dict) and convert_advancement(doc) != doc:
            bad.append(rel)
    return bad


def find_loot_table_issues(mod_root: Path) -> list[str]:
    """Return list of relative loot table paths in `mod_root` that still use pre-26.3 syntax."""
    bad = []
    for fp in sorted(mod_root.rglob("*.json")):
        rel = str(fp.relative_to(mod_root)).replace("\\", "/")
        if "/loot_table/" not in rel:
            continue
        try:
            doc = json.loads(fp.read_text("utf-8"))
        except Exception:
            continue
        if isinstance(doc, dict) and convert_loot_table(doc) != doc:
            bad.append(rel)
    return bad


def find_recipe_issues(mod_root: Path) -> list[str]:
    """Return list of relative recipe paths in `mod_root` that still use pre-26.3 syntax."""
    bad = []
    for fp in sorted(mod_root.rglob("*.json")):
        rel = str(fp.relative_to(mod_root)).replace("\\", "/")
        if "/recipe/" not in rel:
            continue
        try:
            doc = json.loads(fp.read_text("utf-8"))
        except Exception:
            continue
        if isinstance(doc, dict) and convert_recipe(doc) != doc:
            bad.append(rel)
    return bad


def migrate_all(apply: bool = False, mod_filter: list[str] | None = None) -> None:
    tot_lt = tot_rec = tot_adv = 0
    for mod_dir in sorted((ROOT / "horizon-mods").iterdir()):
        if not mod_dir.is_dir():
            continue
        if mod_filter and mod_dir.name not in mod_filter:
            continue
        lt_cnt = rec_cnt = adv_cnt = 0
        for fp in sorted(mod_dir.rglob("*.json")):
            rel = str(fp.relative_to(mod_dir)).replace("\\", "/")
            if "/loot_table/" in rel:
                doc = json.loads(fp.read_text("utf-8"))
                if not isinstance(doc, dict):
                    continue
                conv = convert_loot_table(doc)
                if conv != doc:
                    lt_cnt += 1
                    if apply:
                        fp.write_text(json.dumps(conv, indent=2) + "\n", "utf-8", newline="\n")
            elif "/recipe/" in rel:
                doc = json.loads(fp.read_text("utf-8"))
                if not isinstance(doc, dict):
                    continue
                conv = convert_recipe(doc)
                if conv != doc:
                    rec_cnt += 1
                    if apply:
                        fp.write_text(json.dumps(conv, indent=2) + "\n", "utf-8", newline="\n")
            elif "/advancement/" in rel:
                doc = json.loads(fp.read_text("utf-8"))
                if not isinstance(doc, dict):
                    continue
                conv = convert_advancement(doc)
                if conv != doc:
                    adv_cnt += 1
                    if apply:
                        fp.write_text(json.dumps(conv, indent=2) + "\n", "utf-8", newline="\n")
        if lt_cnt or rec_cnt or adv_cnt:
            verb = "migrated" if apply else "needs migration"
            print(f"  {mod_dir.name:24s}: {lt_cnt:3d} loot_tables + {rec_cnt:3d} recipes + {adv_cnt:3d} advancements {verb}")
            tot_lt += lt_cnt
            tot_rec += rec_cnt
            tot_adv += adv_cnt
    print(f"TOTAL: {tot_lt} loot_tables + {tot_rec} recipes + {tot_adv} advancements")


if __name__ == "__main__":
    do_apply = "--apply" in sys.argv
    mods = [a for a in sys.argv[1:] if not a.startswith("-")] or None
    migrate_all(apply=do_apply, mod_filter=mods)
