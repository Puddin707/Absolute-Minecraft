"""Sync 1:1 `data/minecraft/tags/` (converted to MC 26.3 singular tag directories) and
`data/minecraft/recipes/` (moved to own namespace `data/<ns>/recipe/` per Horizon's namespace fence
and converted to MC 26.3 format) from Java sources/jars for Alex's Caves, Alex's Mobs, and Dawn Era."""
from __future__ import annotations

import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]

PLURAL_TO_SINGULAR = {
    "blocks": "block",
    "items": "item",
    "entity_types": "entity_type",
    "fluids": "fluid",
    "game_events": "game_event",
    "functions": "function",
}

SOURCES = {
    "alexscaves": (ROOT / ".local/alexs-caves-java/extracted/data/minecraft", ROOT / "horizon-mods/alexscaves", "alexscaves"),
    "alexsmobs": (ROOT / ".local/alexsmobs-java/src/main/resources/data/minecraft", ROOT / "horizon-mods/alexsmobs", "alexsmobs"),
    "dawnera": (ROOT / ".local/dawn-era-java/extracted/data/minecraft", ROOT / "horizon-mods/dawnera", "dawnera"),
}


def expected_mc_tags(ns: str) -> dict[str, dict] | None:
    """Return `{rel_path_under_data_minecraft_tags: json_obj}` converted to MC 26.3 singular paths."""
    if ns not in SOURCES:
        return None
    src_mc, _, _ = SOURCES[ns]
    src_tags = src_mc / "tags"
    if not src_tags.is_dir():
        return None
    out: dict[str, dict] = {}
    for p in sorted(src_tags.rglob("*.json")):
        rel_parts = list(p.relative_to(src_tags).parts)
        if rel_parts and rel_parts[0] in PLURAL_TO_SINGULAR:
            rel_parts[0] = PLURAL_TO_SINGULAR[rel_parts[0]]
        rel = "/".join(rel_parts)
        doc = json.loads(p.read_text("utf-8"))
        out[rel] = doc
    return out


def _convert_120_cooking_recipe(doc: dict) -> dict:
    """Convert a 1.20.1 `smelting`/`smoking`/`campfire_cooking`/`blasting` recipe to MC 26.3 format."""
    out = dict(doc)
    ing = out.get("ingredient")
    if isinstance(ing, dict) and "item" in ing:
        out["ingredient"] = ing["item"]
    elif isinstance(ing, dict) and "tag" in ing:
        out["ingredient"] = "#" + ing["tag"]
    res = out.get("result")
    if isinstance(res, str):
        out["result"] = {"id": res}
    return out


def sync_mod(ns: str, apply: bool = False) -> tuple[int, int]:
    """Return `(tags_updated, recipes_updated)`."""
    if ns not in SOURCES:
        return (0, 0)
    src_mc, mod_root, own_ns = SOURCES[ns]
    tags = expected_mc_tags(ns) or {}
    t_upd = 0
    dst_tags = mod_root / "data/minecraft/tags"
    for rel, doc in sorted(tags.items()):
        fp = dst_tags / rel
        want = json.dumps(doc, indent=2) + "\n"
        cur = fp.read_text("utf-8") if fp.is_file() else None
        if cur != want:
            t_upd += 1
            if apply:
                fp.parent.mkdir(parents=True, exist_ok=True)
                fp.write_text(want, "utf-8", newline="\n")

    # Recipes placed under `data/minecraft/recipes/` in 1.20.1 jars -> `data/<own_ns>/recipe/` (MC 26.3)
    r_upd = 0
    src_rec = src_mc / "recipes"
    if src_rec.is_dir():
        dst_rec = mod_root / f"data/{own_ns}/recipe"
        for p in sorted(src_rec.glob("*.json")):
            doc = _convert_120_cooking_recipe(json.loads(p.read_text("utf-8")))
            fp = dst_rec / p.name
            want = json.dumps(doc, indent=2) + "\n"
            cur = fp.read_text("utf-8") if fp.is_file() else None
            if cur != want:
                r_upd += 1
                if apply:
                    fp.parent.mkdir(parents=True, exist_ok=True)
                    fp.write_text(want, "utf-8", newline="\n")
    return (t_upd, r_upd)


if __name__ == "__main__":
    do_apply = "--apply" in sys.argv
    targets = [a for a in sys.argv[1:] if not a.startswith("-")] or list(SOURCES.keys())
    for ns in targets:
        tu, ru = sync_mod(ns, apply=do_apply)
        verb = "synced" if do_apply else "pending"
        print(f"{ns:12s}: {tu:2d} data/minecraft/tags files + {ru:2d} recipes {verb}")
