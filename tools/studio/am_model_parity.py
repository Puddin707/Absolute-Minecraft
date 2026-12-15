"""Mod Port Studio: 1:1 geometry verifier for Alex's Mobs (`Model*.java` vs `pack2_geo.rs` + `pack3_models.rs`).

Compares texWidth/texHeight, bone parent tree, pivots, initial rotations, box UV, box origin/size,
inflate, and mirror flags directly against the real Java `AdvancedEntityModel` constructors."""
from __future__ import annotations

import math
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def _eval_num(expr: str) -> float:
    e = expr.strip()
    e = re.sub(r"(\d+(?:\.\d*)?|\.\d+)[fFdD]\b", r"\1", e)
    e = e.replace("Math.PI", str(math.pi)).replace("Mth.PI", str(math.pi))
    e = e.replace("(float)", "").replace("(double)", "")
    e = re.sub(r"(?:AMMath|Maths)\.rad\(([^)]+)\)", r"((\1)*3.141592653589793/180.0)", e)
    return float(eval(e, {"__builtins__": {}}, {"pi": math.pi}))


def _ctor_body(text: str, cls: str) -> tuple[str, str] | None:
    t = re.sub(r"/\*.*?\*/", "", text, flags=re.S)
    t = re.sub(r"//.*", "", t)
    cm = re.search(rf"public\s+{re.escape(cls)}\s*\(([^)]*)\)\s*\{{", t)
    if not cm:
        return None
    depth, i = 0, cm.end() - 1
    while i < len(t):
        if t[i] == "{":
            depth += 1
        elif t[i] == "}":
            depth -= 1
            if depth == 0:
                break
        i += 1
    ctor = t[cm.end():i]
    for pm in re.finditer(r"(?:float|double)\s+(\w+)", cm.group(1)):
        ctor = re.sub(rf"\b{re.escape(pm.group(1))}\b", "0.0", ctor)
    return cm.group(1), ctor


def _parse_ctor_block(ctor: str) -> tuple[tuple[int, int], dict[str, dict]]:
    tw = re.search(r"texWidth\s*=\s*(\d+)", ctor)
    th = re.search(r"texHeight\s*=\s*(\d+)", ctor)
    tex = (int(tw.group(1)) if tw else 64, int(th.group(1)) if th else 64)
    bones: dict[str, dict] = {}
    for m in re.finditer(r"(\w+)\s*=\s*new\s+AdvancedModelBox\s*\(\s*this(?:\s*,\s*\"([^\"]+)\")?\s*\)", ctor):
        var = m.group(1)
        bones[var] = {"name": var, "parent": None, "pivot": [0.0, 0.0, 0.0], "rot": [0.0, 0.0, 0.0], "boxes": []}
    for m in re.finditer(r"(\w+)\.(?:setRotationPoint|setPos)\s*\(\s*([^,]+),\s*([^,]+),\s*([^)]+)\)", ctor):
        var = m.group(1)
        if var in bones:
            try:
                bones[var]["pivot"] = [_eval_num(x) for x in m.groups()[1:]]
            except Exception:
                pass
    for m in re.finditer(r"(\w+)\.addChild\s*\(\s*(\w+)\s*\)", ctor):
        par, ch = m.group(1), m.group(2)
        if par in bones and ch in bones:
            bones[ch]["parent"] = par
    for m in re.finditer(r"(?:setRotateAngle|setRotationAngle)\s*\(\s*(\w+)\s*,\s*([^,]+),\s*([^,]+),\s*([^)]+)\)", ctor):
        var = m.group(1)
        if var in bones:
            try:
                bones[var]["rot"] = [_eval_num(x) for x in m.groups()[1:]]
            except Exception:
                pass
    for m in re.finditer(r"(\w+)\.(?:(?:setTextureOffset|texOffs)\s*\(\s*(\d+)\s*,\s*(\d+)\s*\)\.)?addBox\s*\(([^)]+)\)", ctor):
        var, u, v, rest = m.groups()
        if var not in bones:
            continue
        parts = [x.strip() for x in rest.split(",")]
        try:
            nums = [_eval_num(x) for x in parts[:6]]
            inf, mir = 0.0, False
            if len(parts) == 7:
                if parts[6] in ("true", "false"):
                    mir = parts[6] == "true"
                else:
                    inf = _eval_num(parts[6])
            elif len(parts) >= 8:
                inf = _eval_num(parts[6])
                mir = parts[7] == "true"
            bones[var]["boxes"].append((int(u or 0), int(v or 0), *nums, inf, mir))
        except Exception:
            pass
    return tex, bones


def _parse_parts(slice_text: str, parent=None, out=None):
    if out is None:
        out = {}
    idx = 0
    while True:
        m = re.search(r"AmPartSpec\s*\{", slice_text[idx:])
        if not m:
            break
        start = idx + m.end() - 1
        depth, i = 0, start
        while i < len(slice_text):
            if slice_text[i] == "{":
                depth += 1
            elif slice_text[i] == "}":
                depth -= 1
                if depth == 0:
                    break
            i += 1
        body = slice_text[start + 1:i]
        idx = i + 1
        nm = re.search(r'name:\s*"([^"]+)"', body).group(1)
        piv = [float(x) for x in re.search(r"pivot:\s*\[([^\]]+)\]", body).group(1).split(",")]
        rot = [float(x) for x in re.search(r"rot:\s*\[([^\]]+)\]", body).group(1).split(",")]
        ch_pos = body.find("children:")
        boxes_seg = body[:ch_pos] if ch_pos != -1 else body
        boxes = []
        for xm in re.finditer(r"AmBox\s*\{([^}]+)\}", boxes_seg):
            xb = xm.group(1)
            u = float(re.search(r"\bu:\s*([^,\s]+)", xb).group(1))
            v = float(re.search(r"\bv:\s*([^,\s]+)", xb).group(1))
            pos = [float(x) for x in re.search(r"pos:\s*\[([^\]]+)\]", xb).group(1).split(",")]
            sz = [float(x) for x in re.search(r"size:\s*\[([^\]]+)\]", xb).group(1).split(",")]
            inf = float(re.search(r"inflate:\s*([^,\s]+)", xb).group(1))
            mir = re.search(r"mirror:\s*(true|false)", xb).group(1) == "true"
            boxes.append((int(round(u)), int(round(v)), *pos, *sz, inf, mir))
        out[nm] = {"name": nm, "parent": parent, "pivot": piv, "rot": rot, "boxes": boxes}
        if ch_pos != -1:
            _parse_parts(body[ch_pos:], nm, out)
    return out


def _parse_rust_am(path: Path) -> dict[str, tuple[tuple[int, int], dict]]:
    txt = path.read_text("utf-8", errors="replace")
    texs = {}
    for m in re.finditer(r"static\s+(MODEL_\w+)_TEX\s*:\s*\[f32;\s*2\]\s*=\s*\[([\d.]+),\s*([\d.]+)\]", txt):
        texs[m.group(1)] = (int(float(m.group(2))), int(float(m.group(3))))
    specs = {}
    for m in re.finditer(r"static\s+(MODEL_\w+)\s*:\s*&\[AmPartSpec\]\s*=\s*&\[", txt):
        name = m.group(1)
        start = m.end() - 1
        depth, i = 0, start
        while i < len(txt):
            if txt[i] == "[":
                depth += 1
            elif txt[i] == "]":
                depth -= 1
                if depth == 0:
                    break
            i += 1
        tex_key = name
        if tex_key not in texs:
            for suf in ("_HEAD", "_BODY", "_TAIL"):
                if tex_key.endswith(suf) and tex_key[:-len(suf)] in texs:
                    tex_key = tex_key[:-len(suf)]
                    break
        specs[name] = (texs.get(tex_key, (64, 64)), _parse_parts(txt[start + 1:i]))
    return specs


def _compare(jtex, jbones, rtex, rbones) -> list[str]:
    diffs = []
    if jtex != rtex:
        diffs.append(f"tex java={jtex} rust={rtex}")
    if len(jbones) != len(rbones):
        diffs.append(f"bones java={len(jbones)} rust={len(rbones)}")
    for bn, jb in jbones.items():
        rb = rbones.get(bn)
        if not rb:
            diffs.append(f"missing bone {bn}")
            continue
        if jb["parent"] != rb["parent"]:
            diffs.append(f"{bn}.parent java={jb['parent']} rust={rb['parent']}")
        if any(abs(a - b) > 1e-3 for a, b in zip(jb["pivot"], rb["pivot"])):
            diffs.append(f"{bn}.pivot java={jb['pivot']} rust={rb['pivot']}")
        if any(abs(a - b) > 1e-3 for a, b in zip(jb["rot"], rb["rot"])):
            diffs.append(f"{bn}.rot java={jb['rot']} rust={rb['rot']}")
        if len(jb["boxes"]) != len(rb["boxes"]):
            diffs.append(f"{bn}.boxes java={len(jb['boxes'])} rust={len(rb['boxes'])}")
        else:
            for bi, (jx, rx) in enumerate(zip(jb["boxes"], rb["boxes"])):
                if jx[:2] != rx[:2] or jx[9] != rx[9] or any(abs(a - b) > 1e-3 for a, b in zip(jx[2:9], rx[2:9])):
                    diffs.append(f"{bn}.box[{bi}] java={jx} rust={rx}")
                    break
    return diffs


def _strip_switch_except(ctor: str, keep_case: str) -> str:
    """Keep only one `case <keep_case>` branch inside a Java `switch (...) { ... }` block."""
    sm = re.search(r"switch\s*\([^)]+\)\s*\{", ctor)
    if not sm:
        return ctor
    depth, i = 0, sm.end() - 1
    while i < len(ctor):
        if ctor[i] == "{":
            depth += 1
        elif ctor[i] == "}":
            depth -= 1
            if depth == 0:
                break
        i += 1
    sw_body = ctor[sm.end():i]
    # Split on `case X ->` or `case X:`
    parts = re.split(r"\bcase\s+(\w+)\s*(?:->|:)", sw_body)
    kept = ""
    for idx in range(1, len(parts), 2):
        if parts[idx] == keep_case:
            kept = parts[idx + 1]
            break
    return ctor[:sm.start()] + "\n" + kept + "\n" + ctor[i + 1:]


def model_parity() -> tuple[int, list[str]]:
    """Return `(checked_count, list_of_mismatches)` for Alex's Mobs models."""
    src_dir = ROOT / ".local/alexsmobs-java/src/main/java/com/github/alexthe666/alexsmobs/client/model"
    p2_path = ROOT / "crates/horizon-client/src/mobs/citadel/pack2_geo.rs"
    p3_path = ROOT / "crates/horizon-client/src/mobs/citadel/pack3_models.rs"
    if not src_dir.is_dir() or not p2_path.is_file() or not p3_path.is_file():
        return 0, []
    all_rust = {**_parse_rust_am(p2_path), **_parse_rust_am(p3_path)}
    checked, bad = 0, []
    for jfile in sorted(src_dir.glob("Model*.java")):
        stem = jfile.stem
        res = _ctor_body(jfile.read_text("utf-8", errors="replace"), stem)
        if not res:
            continue
        _, ctor = res
        # Multi-part switch models
        if stem == "ModelAnaconda":
            jtex, jbones = _parse_ctor_block(_strip_switch_except(ctor, "HEAD"))
            checked += 1
            if "MODEL_MODELANACONDA" in all_rust:
                ds = _compare(jtex, jbones, *all_rust["MODEL_MODELANACONDA"])
                if ds:
                    bad.append(f"{stem}(HEAD): {ds[0]}")
            continue
        if stem == "ModelCaveCentipede":
            for cnum, rkey in (("0", "MODEL_MODELCAVECENTIPEDE_HEAD"),
                               ("1", "MODEL_MODELCAVECENTIPEDE_BODY"),
                               ("2", "MODEL_MODELCAVECENTIPEDE_TAIL")):
                jtex, jbones = _parse_ctor_block(_strip_switch_except(ctor, cnum))
                checked += 1
                if rkey not in all_rust:
                    bad.append(f"{stem}(case {cnum}): missing {rkey}")
                else:
                    ds = _compare(jtex, jbones, *all_rust[rkey])
                    if ds:
                        bad.append(f"{stem}(case {cnum}): {ds[0]}")
            continue
        norm = stem[5:].lower()
        rkey = next((k for k in all_rust if k[6:].lower().replace("_", "") in (norm, "model" + norm)), None)
        if not rkey:
            continue
        jtex, jbones = _parse_ctor_block(ctor)
        if not jbones:
            continue
        checked += 1
        ds = _compare(jtex, jbones, *all_rust[rkey])
        if ds:
            bad.append(f"{stem}: {ds[0]}")
    return checked, bad


if __name__ == "__main__":
    n, bad = model_parity()
    print(f"Alex's Mobs 1:1 geometry parity: checked={n}, mismatched={len(bad)}")
    for b in bad:
        print(" ", b)
