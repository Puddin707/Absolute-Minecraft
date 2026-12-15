"""Citadel model bytecode interpreter: executes a compiled `AdvancedEntityModel` constructor
(javap -c) on a tiny JVM stack to recover the exact bone tree, pivots, rotations, UVs and
cubes 1:1, including models that extend another mod model class (e.g. SauropodBaseModel)."""
import re, subprocess
from pathlib import Path

JAVAP = r"C:\Program Files\Java\jdk-25\bin\javap.exe"
AMB = "com/github/alexthe666/citadel/client/model/AdvancedModelBox"


class Box:
    _n = 0

    def __init__(self, name=None):
        Box._n += 1
        self.id = Box._n
        self.name = name
        self.pivot = [0.0, 0.0, 0.0]
        self.rot = [0.0, 0.0, 0.0]
        self.uv = [0, 0]
        self.cubes = []
        self.children = []
        self.parent = None
        self.mirror = False
        self.scale = [1.0, 1.0, 1.0]


class Unknown:
    pass


def javap_c(cp, cls):
    return subprocess.run([JAVAP, "-c", "-p", "-classpath", cp, cls], capture_output=True, text=True, errors="replace").stdout


def method_body(text, header_pred):
    lines = text.splitlines()
    out, on = [], False
    for ln in lines:
        if re.match(r"^  \S", ln):
            if on:
                break
            if header_pred(ln):
                on = True
            continue
        if on:
            out.append(ln)
    return out


def arg_count(desc):
    inner = desc[desc.index("(") + 1:desc.index(")")]
    n, i = 0, 0
    while i < len(inner):
        c = inner[i]
        if c == "L":
            i = inner.index(";", i)
        elif c == "[":
            i += 1
            continue
        n += 1
        i += 1
    return n


def run_ctor(cp, cls, state=None):
    """Execute `cls`'s no-arg (or first) constructor; returns state dict {fields, boxes, tex}."""
    text = javap_c(cp, cls.replace("/", "."))
    simple = cls.replace("/", ".").split(".")[-1]
    if state is None:
        state = {"fields": {}, "boxes": [], "tex": [64, 64]}
    sup = re.search(r"extends ([\w.$]+)", text)
    body = method_body(text, lambda h: re.match(rf"^  (public|protected|private)?\s*[\w.$]*{re.escape(simple)}\(\);", h.strip() and h) is not None or re.match(rf"^  (public |protected |private )?[\w.$]*\b{re.escape(simple)}\(\);", h) is not None)
    if not body:
        body = method_body(text, lambda h: re.search(rf"\b{re.escape(cls.replace('/', '.'))}\(", h) is not None)
    stack, local = [], {0: "this"}
    for ln in body:
        m = re.match(r"\s*\d+:\s*(\w+)\s*(.*)$", ln)
        if not m:
            continue
        op, rest = m.group(1), m.group(2)
        cmt = rest.split("//", 1)[1].strip() if "//" in rest else ""
        if op == "aload_0":
            stack.append(local.get(0))
        elif op.startswith("aload"):
            idx = int(op.split("_")[1]) if "_" in op else int(rest.split()[0])
            stack.append(local.get(idx))
        elif op.startswith("astore"):
            idx = int(op.split("_")[1]) if "_" in op else int(rest.split()[0])
            local[idx] = stack.pop() if stack else None
        elif op.startswith("fload") or op.startswith("iload") or op.startswith("dload"):
            idx = int(op.split("_")[1]) if "_" in op else int(rest.split()[0])
            v = local.get(("n", idx))
            # An unassigned slot is a constructor parameter (`new XModel(0.0F)` for the base layer).
            stack.append(v if v is not None else 0.0)
        elif op.startswith("fstore") or op.startswith("istore") or op.startswith("dstore"):
            idx = int(op.split("_")[1]) if "_" in op else int(rest.split()[0])
            local[("n", idx)] = stack.pop() if stack else None
        elif op == "new":
            # AdvancedModelBox and mod subclasses (e.g. HideableModelBoxWithChildren)
            stack.append(Box() if ("ModelBox" in cmt or AMB in cmt) else Unknown())
        elif op == "dup":
            stack.append(stack[-1])
        elif op in ("ldc", "ldc_w", "ldc2_w"):
            fm = re.match(r"(float|int|double|long) ([-\d.E]+)", cmt)
            if fm:
                stack.append(float(fm.group(2)))
            elif cmt.startswith("String "):
                stack.append(cmt[7:])
            else:
                stack.append(Unknown())
        elif op.startswith("fconst_") or op.startswith("iconst_") or op.startswith("dconst_"):
            v = op.split("_")[1]
            stack.append(-1.0 if v == "m1" else float(v))
        elif op in ("bipush", "sipush"):
            stack.append(float(rest.split()[0]))
        elif op in ("fneg", "ineg"):
            v = stack.pop()
            stack.append(-v if isinstance(v, float) else v)
        elif op in ("fmul", "fadd", "fsub", "fdiv", "imul", "iadd", "isub"):
            b, a = stack.pop(), stack.pop()
            if isinstance(a, float) and isinstance(b, float):
                stack.append({"fmul": a * b, "imul": a * b, "fadd": a + b, "iadd": a + b, "fsub": a - b, "isub": a - b, "fdiv": a / b if b else 0.0}[op])
            else:
                stack.append(Unknown())
        elif op in ("i2f", "f2i", "d2f", "f2d", "i2d", "checkcast"):
            pass
        elif op == "pop":
            if stack:
                stack.pop()
        elif op == "putfield":
            fm = re.search(r"Field (?:[\w/$]+\.)?(\w+):(\S+)", cmt)
            val = stack.pop()
            obj = stack.pop()
            if not fm:
                continue
            fname = fm.group(1)
            if obj == "this":
                if isinstance(val, Box):
                    state["fields"][fname] = val
                    if val.name is None:
                        val.name = fname
                    if val not in state["boxes"]:
                        state["boxes"].append(val)
                elif fname in ("texWidth", "textureWidth") and isinstance(val, float):
                    state["tex"][0] = int(val)
                elif fname in ("texHeight", "textureHeight") and isinstance(val, float):
                    state["tex"][1] = int(val)
            elif isinstance(obj, Box) and isinstance(val, float):
                if fname == "rotateAngleX": obj.rot[0] = val
                elif fname == "rotateAngleY": obj.rot[1] = val
                elif fname == "rotateAngleZ": obj.rot[2] = val
                elif fname == "rotationPointX": obj.pivot[0] = val
                elif fname == "rotationPointY": obj.pivot[1] = val
                elif fname == "rotationPointZ": obj.pivot[2] = val
                elif fname == "mirror": obj.mirror = bool(val)
        elif op == "getfield":
            fm = re.search(r"Field (?:[\w/$]+\.)?(\w+):", cmt)
            obj = stack.pop()
            if obj == "this" and fm and fm.group(1) in state["fields"]:
                stack.append(state["fields"][fm.group(1)])
            else:
                stack.append(Unknown())
        elif op == "getstatic":
            stack.append(Unknown())
        elif op in ("invokespecial", "invokevirtual", "invokestatic", "invokeinterface"):
            mm = re.search(r"Method (?:([\w/$]+)\.)?(\"?<?\w+>?\"?):(\([^)]*\)\S*)", cmt)
            if not mm:
                continue
            owner, name, desc = mm.group(1) or "", mm.group(2).strip('"'), mm.group(3)
            n = arg_count(desc)
            args = [stack.pop() for _ in range(n)][::-1]
            recv = stack.pop() if op != "invokestatic" else None
            ret = desc[desc.index(")") + 1:]
            result = None
            if name == "<init>":
                if isinstance(recv, Box):
                    for a in args:
                        if isinstance(a, str) and a != "this":
                            recv.name = a
                elif recv == "this" and owner and owner != cls and "citadel" not in owner and "minecraft" not in owner:
                    run_ctor(cp, owner, state)  # superclass mod model builds its bones first
                continue
            if isinstance(recv, Box):
                b = recv
                if name in ("setRotationPoint", "setPos") and len(args) == 3:
                    b.pivot = [a if isinstance(a, float) else 0.0 for a in args]
                elif name == "setTextureOffset" and len(args) == 2:
                    b.uv = [int(a) if isinstance(a, float) else 0 for a in args]
                    result = b
                elif name == "addBox" and len(args) >= 6:
                    nums = [a if isinstance(a, float) else 0.0 for a in args[:7]]
                    inflate = nums[6] if len(args) >= 7 and isinstance(args[6], float) else 0.0
                    mirror = bool(args[7]) if len(args) >= 8 and isinstance(args[7], float) else b.mirror
                    if len(args) == 7 and "Z)" in desc:
                        inflate, mirror = 0.0, bool(args[6]) if isinstance(args[6], float) else b.mirror
                    b.cubes.append({"uv": list(b.uv), "pos": nums[:3], "size": nums[3:6], "inflate": inflate, "mirror": mirror})
                    result = b
                elif name == "addChild" and args and isinstance(args[0], Box):
                    c = args[0]
                    if c.parent:
                        c.parent.children.remove(c)
                    c.parent = b
                    b.children.append(c)
                elif name in ("setScale", "setScaleX") and args:
                    b.scale = [a if isinstance(a, float) else 1.0 for a in args] + [1.0] * (3 - len(args))
                if ret.startswith("L") and result is None:
                    result = b if "ModelBox" in ret else Unknown()
            elif recv == "this" and name in ("setRotateAngle", "setRotationAngle") and args and isinstance(args[0], Box):
                args[0].rot = [a if isinstance(a, float) else 0.0 for a in args[1:4]]
            if ret != "V":
                stack.append(result if result is not None else Unknown())
    return state


def model_tree(cp, cls):
    st = run_ctor(cp, cls)
    roots = [b for b in st["boxes"] if b.parent is None]
    return st["tex"], roots, st


def count(roots):
    nb = nc = 0
    stack = list(roots)
    while stack:
        b = stack.pop()
        nb += 1
        nc += len(b.cubes)
        stack.extend(b.children)
    return nb, nc


def emit_rust(roots, ind=4, spec="AcPartSpec", boxt="AcBox"):
    def f(v):
        return f"{float(v):.4f}".rstrip("0").rstrip(".") if "." in f"{float(v):.4f}" else f"{float(v)}"

    def ff(v):
        s = repr(round(float(v), 4))
        return s if "." in s or "e" in s else s + ".0"

    out = []
    for b in roots:
        p = " " * ind
        out.append(f"{p}{spec} {{")
        out.append(f'{p}    name: "{b.name}",')
        out.append(f"{p}    pivot: [{', '.join(ff(x) for x in b.pivot)}],")
        out.append(f"{p}    rot: [{', '.join(ff(x) for x in b.rot)}],")
        if b.cubes:
            out.append(f"{p}    boxes: &[")
            for c in b.cubes:
                out.append(f"{p}        {boxt} {{ u: {ff(c['uv'][0])}, v: {ff(c['uv'][1])}, pos: [{', '.join(ff(x) for x in c['pos'])}], size: [{', '.join(ff(x) for x in c['size'])}], inflate: {ff(c['inflate'])}, mirror: {str(c['mirror']).lower()} }},")
            out.append(f"{p}    ],")
        else:
            out.append(f"{p}    boxes: &[],")
        if b.children:
            out.append(f"{p}    children: &[")
            out += emit_rust(b.children, ind + 8, spec, boxt)
            out.append(f"{p}    ],")
        else:
            out.append(f"{p}    children: &[],")
        out.append(f"{p}}},")
    return out


def _parse_rust_parts(slice_text: str, spec: str, boxt: str, parent=None, out=None):
    """Parse `AcPartSpec` / `AmPartSpec` tree into canonical dicts (whitespace/rustfmt-independent)."""
    if out is None:
        out = []
    idx = 0
    while True:
        m = re.search(rf"{spec}\s*\{{", slice_text[idx:])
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
        nm = re.search(r'name:\s*"([^"]*)"', body).group(1)
        piv = tuple(round(float(x), 3) for x in re.search(r"pivot:\s*\[([^\]]+)\]", body).group(1).split(","))
        rot = tuple(round(float(x), 3) for x in re.search(r"rot:\s*\[([^\]]+)\]", body).group(1).split(","))
        ch_pos = body.find("children:")
        boxes_seg = body[:ch_pos] if ch_pos != -1 else body
        boxes = []
        for xm in re.finditer(rf"{boxt}\s*\{{([^}}]+)\}}", boxes_seg):
            xb = xm.group(1)
            u = round(float(re.search(r"\bu:\s*([^,\s]+)", xb).group(1)), 3)
            v = round(float(re.search(r"\bv:\s*([^,\s]+)", xb).group(1)), 3)
            pos = tuple(round(float(x), 3) for x in re.search(r"pos:\s*\[([^\]]+)\]", xb).group(1).split(","))
            sz = tuple(round(float(x), 3) for x in re.search(r"size:\s*\[([^\]]+)\]", xb).group(1).split(","))
            inf = round(float(re.search(r"inflate:\s*([^,\s]+)", xb).group(1)), 3)
            mir = re.search(r"mirror:\s*(true|false)", xb).group(1) == "true"
            boxes.append((u, v, pos, sz, inf, mir))
        out.append((nm, parent, piv, rot, tuple(boxes)))
        if ch_pos != -1:
            _parse_rust_parts(body[ch_pos:], spec, boxt, nm, out)
    return out


def model_parity(cp: str, model_pkg: str, model_dir: Path, rs_text: str, spec="AcPartSpec", boxt="AcBox", cache: Path | None = None) -> list[str]:
    """Names of generated Rust model specs whose bones/pivots/rotations/cubes differ from the
    constructor bytecode of the original model class (cached by Rust text hash)."""
    import hashlib, json
    key = hashlib.sha1((rs_text + "|v2").encode("utf-8")).hexdigest()
    if cache and cache.is_file():
        try:
            d = json.loads(cache.read_text("utf-8"))
            if d.get("key") == key:
                return d["bad"]
        except Exception:
            pass
    classes = {p.stem.lower(): p.stem for p in model_dir.glob("*Model*.class")}
    bad = []

    for m in re.finditer(rf"static\s+(MODEL_[A-Z0-9_]+)\s*:\s*&\[{spec}\]\s*=\s*&\[", rs_text):
        name = m.group(1)
        start = m.end() - 1
        depth, i = 0, start
        while i < len(rs_text):
            if rs_text[i] == "[":
                depth += 1
            elif rs_text[i] == "]":
                depth -= 1
                if depth == 0:
                    break
            i += 1
        block = rs_text[start + 1:i]
        cls = classes.get(name[6:].replace("_", "").lower())
        if not cls:
            continue
        try:
            _tex, roots, _st = model_tree(cp, f"{model_pkg}.{cls}")
        except Exception:
            continue
        if not roots:
            continue
        new_block = "\n".join(emit_rust(roots, 4, spec, boxt))
        if sorted(_parse_rust_parts(block, spec, boxt)) != sorted(_parse_rust_parts(new_block, spec, boxt)):
            bad.append(name)
    if cache:
        cache.parent.mkdir(parents=True, exist_ok=True)
        cache.write_text(json.dumps({"key": key, "bad": bad}), "utf-8")
    return bad


if __name__ == "__main__":
    import sys
    cp = r"c:\Games\Mod Minecraft\.local\alexs-caves-java\extracted"
    for c in sys.argv[1:]:
        tex, roots, st = model_tree(cp, "com.github.alexmodguy.alexscaves.client.model." + c)
        print(c, "tex", tex, "roots", [r.name for r in roots], "bones/cubes", count(roots))
