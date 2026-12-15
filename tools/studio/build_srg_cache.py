"""Build `.local/studio-cache/srg_1_20_1.json` mapping MC 1.20.1 Forge SRG field/method IDs
(`f_41867_`, `m_6473_`, ...) to exact Mojang names (`Items.SAND`, `Item.getEnchantmentValue`, ...).

Fetches:
  1. Forge MCPConfig 1.20.1 (`joined.tsrg`, obfuscated -> SRG)
  2. Mojang 1.20.1 `client_mappings` (Mojang -> obfuscated)
Joins on `(obf_class, obf_member)` and caches `.local/studio-cache/srg_1_20_1.json` (gitignored).
"""
from __future__ import annotations

import io
import json
import urllib.request
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
CACHE = ROOT / ".local/studio-cache/srg_1_20_1.json"
MCP_URL = "https://maven.minecraftforge.net/de/oceanlabs/mcp/mcp_config/1.20.1-20230612.114412/mcp_config-1.20.1-20230612.114412.zip"
MANIFEST_URL = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json"


def _fetch(url: str) -> bytes:
    req = urllib.request.Request(url, headers={"User-Agent": "horizon-mod-port-studio/1.0"})
    with urllib.request.urlopen(req, timeout=30) as r:
        return r.read()


def build() -> dict[str, dict[str, str]]:
    # 1. Mojang 1.20.1 client_mappings (Mojang -> obf)
    manifest = json.loads(_fetch(MANIFEST_URL).decode("utf-8"))
    vurl = next(v["url"] for v in manifest["versions"] if v["id"] == "1.20.1")
    vmeta = json.loads(_fetch(vurl).decode("utf-8"))
    cmap_txt = _fetch(vmeta["downloads"]["client_mappings"]["url"]).decode("utf-8")

    # (obf_cls, obf_field) -> (mojang_cls, mojang_field)
    obf_field_to_moj: dict[tuple[str, str], tuple[str, str]] = {}
    # (obf_cls, obf_method, obf_sig_or_name) -> (mojang_cls, mojang_method)
    obf_cls_to_moj: dict[str, str] = {}
    cur_moj_cls = cur_obf_cls = None
    for line in cmap_txt.splitlines():
        if not line or line.startswith("#"):
            continue
        if not line.startswith("    "):
            moj_c, obf_c = line.rstrip(":").split(" -> ")
            cur_moj_cls = moj_c.replace(".", "/")
            cur_obf_cls = obf_c.replace(".", "/")
            obf_cls_to_moj[cur_obf_cls] = cur_moj_cls
        elif cur_obf_cls and "(" not in line:
            lhs, obf_f = line.strip().split(" -> ")
            moj_f = lhs.split(" ")[-1]
            obf_field_to_moj[(cur_obf_cls, obf_f)] = (cur_moj_cls, moj_f)

    # 2. Forge MCPConfig joined.tsrg (obf -> SRG)
    zbytes = _fetch(MCP_URL)
    with zipfile.ZipFile(io.BytesIO(zbytes)) as zf:
        tsrg = zf.read("config/joined.tsrg").decode("utf-8")

    fields: dict[str, str] = {}
    cur_obf = None
    for line in tsrg.splitlines():
        if not line or line.startswith("tsrg2") or line.startswith("\t\t"):
            continue
        if not line.startswith("\t"):
            parts = line.split()
            cur_obf = parts[0]
        elif cur_obf:
            parts = line.strip().split()
            # Field line in tsrg2: `<obf> <srg> [<id>]` (no `(` in parts[1])
            if len(parts) >= 2 and "(" not in parts[1] and parts[1].startswith("f_"):
                obf_f, srg_f = parts[0], parts[1]
                moj = obf_field_to_moj.get((cur_obf, obf_f))
                if moj:
                    fields[srg_f] = f"{moj[0].rsplit('/', 1)[-1]}.{moj[1]}"

    out = {"fields": fields}
    CACHE.parent.mkdir(parents=True, exist_ok=True)
    CACHE.write_text(json.dumps(out, indent=1), "utf-8")
    return out


if __name__ == "__main__":
    import sys
    if CACHE.is_file() and "--rebuild" not in sys.argv:
        data = json.loads(CACHE.read_text("utf-8"))
    else:
        data = build()
    f = data["fields"]
    print(f"cached {len(f)} SRG fields")
    for tok in sys.argv[1:]:
        if not tok.startswith("-"):
            print(f"  {tok} -> {f.get(tok)}")
