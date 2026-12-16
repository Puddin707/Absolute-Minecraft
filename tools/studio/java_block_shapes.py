"""1:1 Java `getShape` (`m_5940_`) & `getCollisionShape` (`m_5939_`) VoxelShape extractor.

Extracts exact `Block.box(x0, y0, z0, x1, y1, z1)` shapes (converted to block units `/ 16.0`)
from Alex's Caves bytecode and Alex's Mobs Java source, applying them to Horizon
`data/<ns>/horizon/block/*.json` (`shapes` / `collision_shapes`) and auditing 1:1 parity
inside Mod Port Studio.
"""
from __future__ import annotations

import json
import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools/studio"))
import java_facts  # noqa: E402

JAVAP = java_facts.JAVAP
AC_JAR = ROOT / ".local/alexs-caves-java/alexscaves-2.0.2.jar"
AM_BLK_SRC = ROOT / ".local/alexsmobs-java/src/main/java/com/github/alexthe666/alexsmobs/block"
CACHE_DIR = ROOT / ".local/studio-cache"
CACHE_VER = 2

# Vanilla templates that already carry exact multi-state outline & collision shapes in Horizon
SHAPED_VANILLA_TEMPLATES = {
    "minecraft:oak_stairs", "minecraft:stone_stairs", "minecraft:cobblestone_stairs",
    "minecraft:oak_slab", "minecraft:stone_slab", "minecraft:cobblestone_slab",
    "minecraft:cobblestone_wall", "minecraft:stone_brick_wall",
    "minecraft:oak_fence", "minecraft:oak_fence_gate",
    "minecraft:oak_door", "minecraft:iron_door", "minecraft:oak_trapdoor", "minecraft:iron_trapdoor",
    "minecraft:oak_button", "minecraft:stone_button",
    "minecraft:oak_pressure_plate", "minecraft:stone_pressure_plate",
    "minecraft:iron_bars", "minecraft:glass_pane", "minecraft:iron_chain",
    "minecraft:torch", "minecraft:wall_torch", "minecraft:lantern", "minecraft:soul_lantern",
    "minecraft:rail", "minecraft:powered_rail", "minecraft:oak_sign", "minecraft:oak_wall_sign",
    "minecraft:oak_hanging_sign", "minecraft:oak_wall_hanging_sign",
    "minecraft:snow", "minecraft:scaffolding", "minecraft:cauldron", "minecraft:ladder",
    "minecraft:vine", "minecraft:white_carpet", "minecraft:flower_pot",
    "minecraft:amethyst_cluster", "minecraft:turtle_egg", "minecraft:sniffer_egg",
    "minecraft:hopper", "minecraft:anvil", "minecraft:chest", "minecraft:ender_chest",
}

FLOWER_POT_BOX = [[5.0 / 16.0, 0.0, 5.0 / 16.0, 11.0 / 16.0, 6.0 / 16.0, 11.0 / 16.0]]


def _norm_boxes(boxes_px: list[list[float]]) -> list[list[float]]:
    out = []
    for b in boxes_px:
        x0, y0, z0, x1, y1, z1 = [round(float(v) / 16.0, 6) for v in b]
        if x0 > x1:
            x0, x1 = x1, x0
        if y0 > y1:
            y0, y1 = y1, y0
        if z0 > z1:
            z0, z1 = z1, z0
        out.append([x0, y0, z0, x1, y1, z1])
    return out


def _parse_double_push(line: str) -> float | None:
    if "dconst_0" in line:
        return 0.0
    if "dconst_1" in line:
        return 1.0
    m = re.search(r"// double ([-\d.eE]+)d", line)
    if m:
        return float(m.group(1))
    return None


def _parse_int_push(line: str) -> int | None:
    if "iconst_m1" in line:
        return -1
    m = re.search(r"iconst_([0-5])\b", line)
    if m:
        return int(m.group(1))
    m = re.search(r"(?:bipush|sipush)\s+(-?\d+)", line)
    if m:
        return int(m.group(1))
    m = re.search(r"// int (-?\d+)", line)
    if m:
        return int(m.group(1))
    return None


def _pick_default_shape_field(fields: dict[str, list[list[float]]], method_body: str) -> list[list[float]] | None:
    """Pick the default/primary VoxelShape field returned by `getShape` (`m_5940_`)."""
    referenced = re.findall(r"getstatic\s+#\d+\s+// Field (?:[^:\s]+\.)?(\w+):Lnet/minecraft/world/phys/shapes/VoxelShape;", method_body)
    cands = [f for f in referenced if f in fields]
    if not cands:
        return None
    # Prefer canonical default orientation (UP / BOTTOM / Y / NORTH / ONE / SINGLE / SHAPE / 0)
    for pref in ("SHAPE", "SHAPE_UP", "SHAPE_BOTTOM", "SHAPE_Y", "SHAPE_Y_UP", "SHAPE_NS",
                 "SHAPE_NORTH", "ONE_SHAPE", "ONE_EGG_SHAPE", "SHAPE_0", "SHAPE_FULL", "STABLE_SHAPE"):
        if pref in cands:
            return fields[pref]
    # Otherwise first referenced shape that looks upright/primary
    for c in cands:
        if any(k in c for k in ("UP", "BOTTOM", "NORTH", "_Y", "_0", "ONE")):
            return fields[c]
    return fields[cands[0]]


def _extract_ac_shapes() -> dict[str, dict]:
    if not AC_JAR.is_file():
        return {}
    v_txt = subprocess.run(
        [JAVAP, "-v", "-p", "-cp", str(AC_JAR), "com.github.alexmodguy.alexscaves.server.block.ACBlockRegistry"],
        capture_output=True, text=True, errors="replace",
    ).stdout
    bsm: dict[int, str] = {}
    cur = None
    for l in v_txt.splitlines():
        m = re.match(r"\s+(\d+):\s+#\d+\s+REF_invokeStatic.*LambdaMetafactory", l)
        if m:
            cur = int(m.group(1))
            continue
        if cur is not None:
            lm = re.search(r"ACBlockRegistry\.(lambda\$static\$\d+):", l)
            if lm:
                bsm[cur] = lm.group(1)
                cur = None

    c_txt = subprocess.run(
        [JAVAP, "-c", "-p", "-cp", str(AC_JAR), "com.github.alexmodguy.alexscaves.server.block.ACBlockRegistry"],
        capture_output=True, text=True, errors="replace",
    ).stdout
    meths: dict[str, str] = {}
    cur_k, buf = None, []
    for l in c_txt.splitlines():
        if re.match(r"^\s*(?:public|private|protected|static)", l) and "(" in l and l.endswith(";"):
            if cur_k:
                meths[cur_k] = "\n".join(buf)
            cur_k, buf = l.strip(), []
        elif l.strip() == "static {};":
            if cur_k:
                meths[cur_k] = "\n".join(buf)
            cur_k, buf = "static {};", []
        elif cur_k:
            buf.append(l)
    if cur_k:
        meths[cur_k] = "\n".join(buf)

    block_cls: dict[str, tuple[str, str]] = {}
    cur_name = None
    for l in meths.get("static {};", "").splitlines():
        s = java_facts.string_in(l)
        if s and re.fullmatch(r"[a-z0-9_]+", s):
            cur_name = s
        im = re.search(r"invokedynamic\s+#\d+,\s+0\s+// InvokeDynamic #(\d+):get:", l)
        if im and cur_name:
            ln = bsm.get(int(im.group(1)))
            if ln:
                for sk, sv in meths.items():
                    if f" {ln}(" in sk:
                        nm = re.search(r"new\s+#\d+\s+// class ([^\s]+)", sv)
                        if nm:
                            block_cls[cur_name] = (nm.group(1).replace("/", "."), sv)
                        break
            cur_name = None

    ac_clss = sorted({c for c, _ in block_cls.values() if c.startswith("com.github.alexmodguy.alexscaves.server.block.")})
    all_dis = subprocess.run([JAVAP, "-c", "-p", "-cp", str(AC_JAR), *ac_clss], capture_output=True, text=True, errors="replace").stdout

    cls_outline: dict[str, list[list[float]]] = {}
    cls_collision: dict[str, list[list[float]]] = {}
    for blk in all_dis.split('Compiled from "')[1:]:
        cm = re.search(r"class\s+([\w.$]+)", blk)
        if not cm:
            continue
        cname = cm.group(1)
        # 1. Extract all static VoxelShape fields from <clinit>
        static_fields: dict[str, list[list[float]]] = {}
        mc = re.search(r"static \{\};(.*?)\n\}", blk, re.S)
        if mc:
            stack: list[float] = []
            cur_boxes: list[list[float]] = []
            for l in mc.group(1).splitlines():
                dv = _parse_double_push(l)
                if dv is not None:
                    stack.append(dv)
                    continue
                if "Block.m_49796_:(DDDDDD)" in l:
                    if len(stack) >= 6:
                        cur_boxes.append(stack[-6:])
                        stack = stack[:-6]
                    else:
                        stack.clear()
                elif "putstatic" in l:
                    fm = re.search(r"// Field (\w+):Lnet/minecraft/world/phys/shapes/VoxelShape;", l)
                    if fm and cur_boxes:
                        static_fields[fm.group(1)] = list(cur_boxes)
                    cur_boxes.clear()
                    stack.clear()
        # 2. Check getShape (`m_5940_`)
        ms = re.search(r"public net\.minecraft\.world\.phys\.shapes\.VoxelShape m_5940_\([^)]*\);(.*?)(?=\n  (?:public|protected|private|static)|\n\})", blk, re.S)
        if ms:
            picked = _pick_default_shape_field(static_fields, ms.group(1))
            if picked:
                cls_outline[cname] = _norm_boxes(picked)
        # 3. Check getCollisionShape (`m_5939_`) — only if different from outline (e.g. GuanoBlock, MuckBlock, PrimalMagmaBlock, UnrefinedWasteBlock)
        mcol = re.search(r"public net\.minecraft\.world\.phys\.shapes\.VoxelShape m_5939_\([^)]*\);(.*?)(?=\n  (?:public|protected|private|static)|\n\})", blk, re.S)
        if mcol:
            picked = _pick_default_shape_field(static_fields, mcol.group(1))
            if picked:
                cls_collision[cname] = _norm_boxes(picked)

    # Map every AC block ID to its exact outline / collision shape
    out: dict[str, dict] = {}
    for bid, (cname, body) in sorted(block_cls.items()):
        entry: dict = {}
        if cname == "net.minecraft.world.level.block.FlowerPotBlock" or cname.endswith(".PottedFlytrapBlock"):
            entry["shapes"] = FLOWER_POT_BOX
        elif cname.endswith(".DinosaurEggBlock"):
            # DinosaurEggBlock(Properties, RegistryObject, int width, int height)
            ints = []
            for l in body.splitlines():
                if "DinosaurEggBlock" in l and "<init>" in l:
                    break
                iv = _parse_int_push(l)
                if iv is not None:
                    ints.append(iv)
            if len(ints) >= 2:
                w, h = ints[-2], ints[-1]
                lo = (16 - w) / 2.0
                entry["shapes"] = _norm_boxes([[lo, 0.0, lo, lo + w, float(h), lo + w]])
        elif cname.endswith(".TremorzillaEggBlock"):
            # TremorzillaEggBlock calls super(props, TREMORZILLA, 14, 16)
            entry["shapes"] = _norm_boxes([[1.0, 0.0, 1.0, 15.0, 16.0, 15.0]])
        elif cname.endswith(".GuanoLayerBlock"):
            entry["shapes"] = _norm_boxes([[0.0, 0.0, 0.0, 16.0, 2.0, 16.0]])
        else:
            if cname in cls_outline:
                entry["shapes"] = cls_outline[cname]
            if cname in cls_collision and cls_collision[cname] != cls_outline.get(cname):
                entry["collision_shapes"] = cls_collision[cname]
        if entry:
            out[bid] = entry
    return out


def _extract_am_shapes() -> dict[str, dict]:
    reg_p = AM_BLK_SRC / "AMBlockRegistry.java"
    if not reg_p.is_file():
        return {}
    reg = reg_p.read_text("utf-8")
    block_cls: dict[str, str] = {}
    for m in re.finditer(r'(?:DEF_REG\.register|registerBlockAndItem)\("(\w+)",\s*\(\)\s*->\s*new\s+(\w+)\(', reg):
        block_cls[m.group(1)] = m.group(2)

    cls_outline: dict[str, list[list[float]]] = {}
    cls_collision: dict[str, list[list[float]]] = {}
    for cf in sorted(AM_BLK_SRC.glob("Block*.java")):
        cname = cf.stem
        txt = cf.read_text("utf-8")
        if re.search(rf"class\s+{re.escape(cname)}\s+extends\s+CarpetBlock\b", txt):
            cls_outline[cname] = _norm_boxes([[0.0, 0.0, 0.0, 16.0, 1.0, 16.0]])
            continue
        # Parse static VoxelShape fields (including Shapes.or(A, B, ...))
        static_fields: dict[str, list[list[float]]] = {}
        for sm in re.finditer(r"static\s+final\s+VoxelShape\s+(\w+)\s*=\s*([^;]+);", txt, re.S):
            fname, rhs = sm.groups()
            boxes = []
            for bm in re.finditer(r"Block\.box\(([^)]+)\)", rhs):
                nums = [float(x.strip().rstrip("fFdD")) for x in bm.group(1).split(",")]
                if len(nums) == 6:
                    boxes.append(nums)
            if not boxes and "Shapes.or(" in rhs:
                for ref in re.findall(r"\b([A-Z][A-Z0-9_]+)\b", rhs):
                    if ref in static_fields:
                        boxes.extend(static_fields[ref])
            if boxes:
                static_fields[fname] = boxes
        # Check getShape(...)
        ms = re.search(r"public\s+VoxelShape\s+getShape\([^)]*\)\s*\{(.*?)\n    \}", txt, re.S)
        if ms:
            body = ms.group(1)
            cands = [f for f in static_fields if re.search(rf"\b{re.escape(f)}\b", body)]
            if cands:
                picked = None
                for pref in ("AABB", "SHAPE", "NS_AABB", "ONE_EGG_AABB", "AABB_EMPTY", "AABB_UP", "SOUTH_AABB", "AABB_NS", "AABB_X", "SHAPE_BOTTOM"):
                    if pref in cands:
                        picked = static_fields[pref]
                        break
                if picked is None:
                    picked = static_fields[cands[0]]
                cls_outline[cname] = _norm_boxes(picked)
        # Check getCollisionShape(...)
        mcol = re.search(r"public\s+VoxelShape\s+getCollisionShape\([^)]*\)\s*\{(.*?)\n    \}", txt, re.S)
        if mcol:
            body = mcol.group(1)
            cands = [f for f in static_fields if re.search(rf"\b{re.escape(f)}\b", body)]
            if cands:
                cls_collision[cname] = _norm_boxes(static_fields[cands[0]])

    out: dict[str, dict] = {}
    for bid, cname in sorted(block_cls.items()):
        entry: dict = {}
        if cname in cls_outline:
            entry["shapes"] = cls_outline[cname]
        if cname in cls_collision and cls_collision[cname] != cls_outline.get(cname):
            entry["collision_shapes"] = cls_collision[cname]
        if entry:
            out[bid] = entry
    return out


def get_block_shapes(ns: str) -> dict[str, dict]:
    CACHE_DIR.mkdir(parents=True, exist_ok=True)
    cp = CACHE_DIR / f"block_shapes_{ns}_v{CACHE_VER}.json"
    if cp.is_file():
        return json.loads(cp.read_text("utf-8"))
    if ns == "alexscaves":
        data = _extract_ac_shapes()
    elif ns == "alexsmobs":
        data = _extract_am_shapes()
    else:
        data = {}
    if data:
        cp.write_text(json.dumps(data, indent=2, sort_keys=True), "utf-8", newline="\n")
    return data


def _is_full_cube(boxes: list[list[float]]) -> bool:
    return boxes == [[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]]


def audit_block_shapes(ns: str, mod_dir: pathlib.Path) -> list[str]:
    shapes_map = get_block_shapes(ns)
    if not shapes_map:
        return []
    bdir = mod_dir / "data" / ns / "horizon/block"
    issues: list[str] = []
    for bid, exp in sorted(shapes_map.items()):
        fp = bdir / f"{bid}.json"
        if not fp.is_file():
            continue
        doc = json.loads(fp.read_text("utf-8"))
        if doc.get("template") in SHAPED_VANILLA_TEMPLATES:
            continue
        if "shapes" in exp and not _is_full_cube(exp["shapes"]):
            cur = (doc.get("shapes") or {}).get("default")
            if cur != exp["shapes"]:
                issues.append(f"{bid}.shapes: rust={cur!r} java={exp['shapes']!r}")
        if "collision_shapes" in exp and not _is_full_cube(exp["collision_shapes"]):
            # Do not flag blocks with explicit empty `noCollission()` collision_shapes
            cur_c = (doc.get("collision_shapes") or {}).get("default")
            if cur_c != [] and cur_c != exp["collision_shapes"]:
                issues.append(f"{bid}.collision_shapes: rust={cur_c!r} java={exp['collision_shapes']!r}")
    return issues


def apply_block_shapes(ns: str, mod_dir: pathlib.Path) -> int:
    shapes_map = get_block_shapes(ns)
    if not shapes_map:
        return 0
    bdir = mod_dir / "data" / ns / "horizon/block"
    changed = 0
    for bid, exp in sorted(shapes_map.items()):
        fp = bdir / f"{bid}.json"
        if not fp.is_file():
            continue
        doc = json.loads(fp.read_text("utf-8"))
        if doc.get("template") in SHAPED_VANILLA_TEMPLATES:
            continue
        mod = False
        if "shapes" in exp and not _is_full_cube(exp["shapes"]):
            if (doc.get("shapes") or {}).get("default") != exp["shapes"]:
                doc["shapes"] = {"default": exp["shapes"]}
                mod = True
        if "collision_shapes" in exp and not _is_full_cube(exp["collision_shapes"]):
            cur_c = (doc.get("collision_shapes") or {}).get("default")
            if cur_c != [] and cur_c != exp["collision_shapes"]:
                doc["collision_shapes"] = {"default": exp["collision_shapes"]}
                mod = True
        if mod:
            fp.write_text(json.dumps(doc, indent=2) + "\n", "utf-8", newline="\n")
            changed += 1
    return changed


if __name__ == "__main__":
    do_apply = "--apply" in sys.argv
    for ns in ("alexscaves", "alexsmobs"):
        mdir = ROOT / "horizon-mods" / ns
        smap = get_block_shapes(ns)
        print(f"{ns:12s}: extracted {len(smap)} custom-shape blocks")
        if do_apply:
            n = apply_block_shapes(ns, mdir)
            print(f"  -> applied to {n} block JSONs")
        iss = audit_block_shapes(ns, mdir)
        print(f"  -> audit: {len(iss)} issues")
        for x in iss[:10]:
            print("    ", x)
