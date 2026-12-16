"""Mod Port Studio: read every mob's `registerGoals()` 1:1 from the original mod.

* Alex's Caves / The Dawn Era jars: interprets the javap bytecode of `m_8099_` (SRG
  `registerGoals`), walking the mod's own superclasses that are called through `super`.
* Alex's Mobs: parses the real Java source of `registerGoals()`.

Each goal is `{"sel": "goal"|"target", "pri": int, "cls": SimpleName, "base": vanilla/base
class for anonymous subclasses, "args": [str], "anon": bool}`. Argument values are kept as
the literal text read (`1.25`, `Player.class`, `AMTagRegistry.ANACONDA_FOODSTUFFS`...).
Run as a script to dump `.local/studio-cache/java_goals_<ns>.json`."""
from __future__ import annotations

import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(Path(__file__).resolve().parent))
import java_facts  # noqa: E402

GOAL_SEL, TARGET_SEL = "f_21345_", "f_21346_"
ADD_GOAL = "m_25352_"


# ------------------------------------------------------------------ bytecode (jar mods)
def _desc_args(desc: str) -> int:
    inner = desc[1:desc.index(")")]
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


def _simple(cls: str) -> str:
    return cls.replace("/", ".").rsplit(".", 1)[-1]


def _const(line: str):
    m = re.search(r"\b([fdil])const_(m1|\d)\b", line)
    if m:
        v = -1 if m.group(2) == "m1" else int(m.group(2))
        return f"{float(v)!r}" if m.group(1) in "fd" else str(v)
    m = re.search(r"\b(?:bipush|sipush)\s+(-?\d+)", line)
    if m:
        return m.group(1)
    m = re.search(r"\bldc2?_?w?\s+#\d+\s+// (float|double|int|long) (-?[\d.E+-]+|NaN|Infinity)[fdl]?", line)
    if m:
        return m.group(2) if m.group(1) in ("int", "long") else repr(float(m.group(2).rstrip("fd")))
    m = re.search(r"\bldc\w*\s+#\d+\s+// class ([\w/$]+)", line)
    if m:
        return _simple(m.group(1)) + ".class"
    m = re.search(r'\bldc\w*\s+#\d+\s+// String (.*)$', line)
    if m:
        return json.dumps(m.group(1))
    return None


class _BytecodeGoals:
    def __init__(self, cp: str, pkg_root: str):
        self.cp, self.pkg_root, self._cache = cp, pkg_root, {}

    def text(self, cls: str) -> str:
        if cls not in self._cache:
            self._cache[cls] = java_facts.javap(self.cp, cls)
        return self._cache[cls]

    def super_of(self, cls: str) -> str | None:
        m = re.search(r"class [\w.$]+(?:<[^>]*>)? extends ([\w.$]+)", self.text(cls))
        return m.group(1) if m else None

    def base_goal(self, cls: str) -> str:
        """First superclass outside the anonymous / inner chain (`Foo$1` -> its parent)."""
        c = cls
        for _ in range(6):
            if "$" not in _simple(c):
                return _simple(c)
            s = self.super_of(c)
            if not s:
                break
            c = s
        return _simple(c)

    def goals(self, cls: str, depth: int = 0) -> list[dict]:
        if depth > 5 or not cls or not cls.startswith(self.pkg_root):
            return []
        body = java_facts.split_methods(self.text(cls))
        code = next((b for s, b in body.items() if "m_8099_()" in s), None)
        if code is None:
            return self.goals(self.super_of(cls), depth + 1)
        out, stack = [], []
        skip_until: int | None = None
        for line in code.splitlines():
            ins = re.match(r"\s*(\d+):\s+(\w+)", line)
            if not ins:
                continue
            pc = int(ins.group(1))
            if skip_until is not None:
                if pc < skip_until:
                    continue
                skip_until = None
            op = ins.group(2)
            if op in ("goto", "goto_w"):
                gm = re.search(r"goto(?:_w)?\s+(\d+)", line)
                if gm and int(gm.group(1)) > pc:
                    skip_until = int(gm.group(1))
                continue
            if op in ("ifeq", "ifne", "iflt", "ifge", "ifgt", "ifle", "ifnull", "ifnonnull"):
                if stack:
                    stack.pop()
                continue
            if op.startswith(("if_icmp", "if_acmp")):
                del stack[-2:]
                continue
            c = _const(line)
            if c is not None:
                stack.append(c)
            elif op == "aconst_null":
                stack.append("null")
            elif op.startswith("aload"):
                stack.append("this" if op in ("aload_0",) or line.strip().endswith(" 0") else "local")
            elif op in ("fload", "dload", "iload") or re.match(r"[fdil]load_\d", op):
                stack.append("local")
            elif op == "getfield":
                m = re.search(r"Field (\w+):", line)
                if stack:
                    stack.pop()
                stack.append({"field": m.group(1) if m else "?"})
            elif op == "getstatic":
                m = re.search(r"Field ([\w/$]+)\.(\w+):", line) or re.search(r"Field (\w+):", line)
                stack.append((_simple(m.group(1)) + "." + m.group(2)) if m and m.lastindex == 2 else (m.group(1) if m else "?"))
            elif op == "new":
                m = re.search(r"// class ([\w/$]+)", line)
                stack.append({"new": m.group(1).replace("/", ".")})
            elif op == "dup":
                if stack:
                    stack.append(stack[-1])
            elif op == "dup_x1":
                if len(stack) >= 2:
                    stack.insert(-2, stack[-1])
            elif op == "putfield":
                del stack[-2:]
            elif op == "anewarray":
                if stack:
                    stack.pop()
                stack.append({"arr": []})
            elif op == "aastore":
                val = stack.pop() if stack else "?"
                if stack:
                    stack.pop()  # index
                arr = stack.pop() if stack else None
                if isinstance(arr, dict) and "arr" in arr:
                    arr["arr"].append(val)
            elif op in ("invokespecial", "invokevirtual", "invokestatic", "invokeinterface", "invokedynamic"):
                m = (re.search(r"// (?:Method|InterfaceMethod) ([\w/$.\"<>]+):(\([^)]*\)\S+)", line)
                     or re.search(r"// InvokeDynamic #\d+:(\w+):(\([^)]*\)\S+)", line))
                if not m:
                    continue
                name, desc = m.group(1), m.group(2)
                n = _desc_args(desc)
                args = [stack.pop() if stack else "?" for _ in range(n)][::-1]
                if op == "invokespecial" and name.endswith('"<init>"'):
                    recv = stack.pop() if stack else None  # the dup
                    if stack and isinstance(stack[-1], dict) and "new" in stack[-1]:
                        stack.pop()
                    if isinstance(recv, dict) and "new" in recv:
                        full = recv["new"]
                        stack.append({"goal": full, "args": args})
                    continue
                if op == "invokespecial" and name.endswith("m_8099_"):
                    if stack:
                        stack.pop()
                    out += self.goals(self.super_of(cls), depth + 1)
                    continue
                if op == "invokevirtual" and name.endswith(ADD_GOAL):
                    goal = args[1] if len(args) > 1 else None
                    pri = args[0] if args else "?"
                    selector = stack.pop() if stack else None
                    sel = selector.get("field") if isinstance(selector, dict) else None
                    if isinstance(goal, dict) and "goal" in goal:
                        full = goal["goal"]
                        simple = _simple(full)
                        out.append({
                            "sel": "target" if sel == TARGET_SEL else "goal",
                            "pri": int(pri) if str(pri).lstrip("-").isdigit() else pri,
                            "cls": simple,
                            "base": self.base_goal(full) if "$" in simple else simple,
                            "anon": "$" in simple,
                            "args": [_fmt_arg(a) for a in args_of(goal)],
                            "chain": goal.get("chain", []),
                        })
                    elif goal is not None:
                        out.append({"sel": "target" if sel == TARGET_SEL else "goal", "pri": pri,
                                    "cls": "?field", "base": "?field", "anon": False,
                                    "args": [_fmt_arg(goal)]})
                    continue
                if op == "invokevirtual" and name.endswith("RegistryObject.get") and n == 0:
                    # Keep the registry constant name on the stack.
                    continue
                if op == "invokevirtual" and stack and isinstance(stack[-1], dict) and "goal" in stack[-1] \
                        and not desc.endswith(")V"):
                    # builder call on the goal itself (`setAlertOthers`): keep the goal
                    stack[-1] = dict(stack[-1], chain=stack[-1].get("chain", []) + [name.split(".")[-1]])
                    continue
                if op not in ("invokestatic", "invokedynamic") and stack:
                    stack.pop()
                if not desc.endswith(")V"):
                    short = name.split("/")[-1]
                    stack.append(f"{short}({', '.join(_fmt_arg(a) for a in args)})")
            elif op == "pop":
                if stack:
                    stack.pop()
            elif op in ("checkcast",):
                pass
            elif op.startswith("astore") or op.startswith("istore") or op.startswith("fstore") or op.startswith("dstore"):
                if stack:
                    stack.pop()
            elif op in ("return",):
                break
        return out


def _fmt_arg(a) -> str:
    if isinstance(a, str):
        return a
    if isinstance(a, dict) and "arr" in a:
        return "[" + ", ".join(_fmt_arg(x) for x in a["arr"]) + "]"
    return json.dumps(a)


def args_of(goal: dict) -> list:
    """Constructor arguments without the leading owner/outer `this` references."""
    a = list(goal.get("args") or [])
    while a and a[0] == "this":
        a.pop(0)
    return a


# ------------------------------------------------------------------ Java source (Alex's Mobs)
def _split_args(s: str) -> list[str]:
    out, depth, cur, i, q = [], 0, "", 0, None
    while i < len(s):
        ch = s[i]
        if q:
            cur += ch
            if ch == "\\":
                cur += s[i + 1]
                i += 1
            elif ch == q:
                q = None
        elif ch in "\"'":
            q = ch
            cur += ch
        elif ch in "([{":
            depth += 1
            cur += ch
        elif ch in ")]}":
            depth -= 1
            cur += ch
        elif ch == "," and depth == 0:
            out.append(cur.strip())
            cur = ""
        else:
            cur += ch
        i += 1
    if cur.strip():
        out.append(cur.strip())
    return out


def _balanced(s: str, start: int, open_ch: str = "(", close_ch: str = ")") -> int:
    """Index just past the bracket matching `s[start]`."""
    depth, i, q = 0, start, None
    while i < len(s):
        ch = s[i]
        if q:
            if ch == "\\":
                i += 1
            elif ch == q:
                q = None
        elif ch in "\"'":
            q = ch
        elif ch == open_ch:
            depth += 1
        elif ch == close_ch:
            depth -= 1
            if depth == 0:
                return i + 1
        i += 1
    return len(s)


def _num(a: str) -> str:
    a = a.strip()
    m = re.fullmatch(r"(-?\d+(?:\.\d*)?(?:[eE][-+]?\d+)?)[dDfFL]?", a)
    if m:
        v = m.group(1)
        return repr(float(v)) if ("." in v or a[-1] in "dDfF" or "e" in v.lower()) else v
    return a


def source_goals(text: str, files: dict, depth: int = 0) -> list[dict]:
    m = re.search(r"void\s+registerGoals\s*\(\s*\)\s*\{", text)
    if not m:
        parent = re.search(r"class\s+\w+(?:<[^>]*>)?\s+extends\s+(\w+)", text)
        if parent and parent.group(1) in files and depth < 4:
            return source_goals(files[parent.group(1)].read_text("utf-8", errors="replace"), files, depth + 1)
        return []
    body = text[m.end() - 1:_balanced(text, m.end() - 1, "{", "}")]
    out = []
    if re.search(r"super\.registerGoals\(\)", body):
        parent = re.search(r"class\s+\w+(?:<[^>]*>)?\s+extends\s+(\w+)", text)
        if parent and parent.group(1) in files and depth < 4:
            out += source_goals(files[parent.group(1)].read_text("utf-8", errors="replace"), files, depth + 1)
    for am in re.finditer(r"(?:this\.)?(goalSelector|targetSelector)\.addGoal\s*\(", body):
        end = _balanced(body, am.end() - 1)
        args = _split_args(body[am.end():end - 1])
        if len(args) < 2:
            continue
        pri, expr = args[0], args[1].strip()
        expr = re.sub(r"^\w+\s*=\s*", "", expr)
        while expr.startswith("(") and _balanced(expr, 0) == len(expr):
            expr = expr[1:-1].strip()
        if expr.startswith("(new "):
            close = _balanced(expr, 0)
            expr = expr[1:close - 1].strip() + expr[close:]
        nm = re.match(r"new\s+([\w.]+)\s*(?:<[^>]*>)?\s*\(", expr)
        sel = "target" if am.group(1) == "targetSelector" else "goal"
        if not nm:
            out.append({"sel": sel, "pri": int(pri) if pri.isdigit() else pri, "cls": "?field",
                        "base": "?field", "anon": False, "args": [expr]})
            continue
        cls = nm.group(1).rsplit(".", 1)[-1]
        a_end = _balanced(expr, nm.end() - 1)
        cargs = _split_args(expr[nm.end():a_end - 1])
        rest = expr[a_end:].strip()
        while cargs and cargs[0] in ("this", f"{cls}.this"):
            cargs.pop(0)
        out.append({"sel": sel, "pri": int(pri) if pri.isdigit() else pri, "cls": cls, "base": cls,
                    "anon": rest.startswith("{"), "args": [_num(c) for c in cargs],
                    "chain": re.findall(r"\.(\w+)\(", rest) if not rest.startswith("{") else [],
                    "anon_body": rest[:600] if rest.startswith("{") else ""})
    return out


# ------------------------------------------------------------------ entry points
def extract(ns: str) -> dict[str, list[dict]]:
    facts = java_facts.get_entity_facts(ns) or {}
    out = {}
    if ns == "alexsmobs":
        src = ROOT / ".local/alexsmobs-java/src/main/java/com/github/alexthe666/alexsmobs"
        files = {p.stem: p for p in (src / "entity").rglob("*.java")}
        for name, f in facts.items():
            p = files.get(f.get("class") or "")
            if p:
                out[name] = source_goals(p.read_text("utf-8", errors="replace"), files)
        return out
    spec = {
        "alexscaves": (".local/alexs-caves-java/extracted", "com.github.alexmodguy"),
        "dawnera": (".local/dawn-era-java/extracted", "ru.xishnikus"),
    }.get(ns)
    if not spec:
        return out
    bg = _BytecodeGoals(str(ROOT / spec[0]), spec[1])
    for name, f in facts.items():
        if f.get("class"):
            out[name] = bg.goals(f["class"])
    return out


def get_goals(ns: str) -> dict | None:
    spec = java_facts.EXTRACTORS.get(ns)
    if not spec or not (ROOT / spec[0]).exists():
        return None
    cache = ROOT / ".local" / "studio-cache" / f"java_goals_{ns}.json"
    stamp = (ROOT / spec[0]).stat().st_mtime
    if cache.is_file():
        try:
            d = json.loads(cache.read_text("utf-8"))
            if d.get("_stamp") == stamp and d.get("_v") == 5:
                return d["goals"]
        except Exception:
            pass
    goals = extract(ns)
    cache.parent.mkdir(parents=True, exist_ok=True)
    cache.write_text(json.dumps({"_stamp": stamp, "_v": 5, "goals": goals}, indent=1), "utf-8")
    return goals


if __name__ == "__main__":
    for ns in sys.argv[1:] or ["alexscaves", "alexsmobs"]:
        g = get_goals(ns) or {}
        from collections import Counter
        cnt = Counter(x["base"] for v in g.values() for x in v)
        print(ns, "mobs", len(g), "with goals", sum(1 for v in g.values() if v), "goal rows", sum(len(v) for v in g.values()))
        for k, v in cnt.most_common():
            print(f"  {v:4d} {k}")
