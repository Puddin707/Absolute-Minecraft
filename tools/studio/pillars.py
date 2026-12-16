#!/usr/bin/env python3
"""Universal 9-Pillar Mod Coverage Extractor & Auditor for Horizon Mod Port Studio v7.0.

Covers EVERY Minecraft mod subsystem beyond basic items/blocks/entities across Forge, NeoForge,
Fabric, Balm, Architectury, Citadel, AstemirLib, GeckoLib, and compiled bytecode mods:
  1. 3D Armor, Weapons, Attachables, Player Anims & Render Layers
  2. Worldgen, Structures, Natural Spawning (Biome/Structure Modifiers) & POI
  3. Loot Modifiers, Chest/Equipment Injections, Custom Recipes & Trades
  4. Enchantments, Potions/Brewing, Damage Types, Paintings, Banners, Music Discs & Advancements
  5. Block Entities, Containers/Menus, Custom Shaders & HUD Assets
  6. Abilities, Data Components, Attachments, Entity Attributes & Curios Slots
  7. Network Packets, Keybinds, Commands, Configs & Pickup/Interaction Rules
  8. Multi-Format Guidebooks & Cross-Namespace Assets
  9. Deep Per-Mob Entity Profiles (AI Goals, Food/Tame, Sounds, Variants, Multipart, Layers, Spawns)
"""

from __future__ import annotations

import json
import math
import re
import struct
import zipfile
from pathlib import Path
from typing import Any

from .visuals import find_java_resource_roots


def _strip_comments(src: str) -> str:
    return re.sub(
        r'"(?:\\.|[^"\\])*"|//[^\n]*|/\*.*?\*/',
        lambda m: m.group(0) if m.group(0).startswith('"') else " ",
        src,
        flags=re.S,
    )


def _camel_to_snake(name: str) -> str:
    s = re.sub(r"^(?:Entity|Model|Layer|Item|Block|TileEntity|BlockEntity|Message|Packet|Goal|AI)", "", name)
    s = re.sub(r"(?:Entity|Model|Layer|Item|Block|TileEntity|BlockEntity|Message|Packet|Screen|Menu|Renderer|Goal)$", "", s)
    s = re.sub(r"([A-Z]+)([A-Z][a-z])", r"\1_\2", s)
    s = re.sub(r"([a-z0-9])([A-Z])", r"\1_\2", s).lower().strip("_")
    return re.sub(r"_+", "_", s)


def _iter_java_sources(java_root: Path) -> list[Path]:
    if not java_root or not java_root.is_dir():
        return []
    return sorted(
        p for p in java_root.rglob("*.java")
        if not any(part in ("build", "test", "generated", ".gradle", "out") for part in p.parts)
    )


def _iter_bytecode_classes(java_root: Path) -> list[Path]:
    if not java_root or not java_root.is_dir():
        return []
    return sorted(
        p for p in java_root.rglob("*.class")
        if "$" not in p.stem and not any(part in ("build", "test") for part in p.parts)
    )


def _collect_resource_files(root: Path | None) -> tuple[list[tuple[str, Path | None]], list[tuple[str, Path | None]]]:
    """Return `(assets_rel_list, data_rel_list)` across ALL namespaces (including cross-namespace assets!)."""
    assets_out: list[tuple[str, Path | None]] = []
    data_out: list[tuple[str, Path | None]] = []
    if not root or not root.exists():
        return assets_out, data_out
    if root.is_file() and root.suffix.lower() in (".jar", ".zip"):
        try:
            with zipfile.ZipFile(root, "r") as zf:
                for zn in sorted(zf.namelist()):
                    if zn.endswith("/"):
                        continue
                    if zn.startswith("assets/"):
                        assets_out.append((zn[len("assets/"):], None))
                    elif zn.startswith("data/"):
                        data_out.append((zn[len("data/"):], None))
        except Exception:
            pass
        return assets_out, data_out

    seen_a: set[str] = set()
    seen_d: set[str] = set()
    roots = find_java_resource_roots(root)
    if (root / "assets").is_dir() or (root / "data").is_dir():
        if root not in roots:
            roots.insert(0, root)
    for rr in roots:
        ad = rr / "assets"
        if ad.is_dir():
            for f in sorted(ad.rglob("*")):
                if f.is_file():
                    rel = f.relative_to(ad).as_posix()
                    if rel not in seen_a:
                        seen_a.add(rel)
                        assets_out.append((rel, f))
        dd = rr / "data"
        if dd.is_dir():
            for f in sorted(dd.rglob("*")):
                if f.is_file():
                    rel = f.relative_to(dd).as_posix()
                    if rel not in seen_d:
                        seen_d.add(rel)
                        data_out.append((rel, f))
    return assets_out, data_out


def _read_json_safe(root: Path, zip_prefix: str, rel: str, fpath: Path | None) -> Any:
    try:
        if fpath and fpath.is_file():
            return json.loads(fpath.read_text("utf-8-sig", errors="replace"))
        if root.is_file() and root.suffix.lower() in (".jar", ".zip"):
            with zipfile.ZipFile(root, "r") as zf:
                return json.loads(zf.read(f"{zip_prefix}/{rel}").decode("utf-8-sig", errors="replace"))
    except Exception:
        return None
    return None


# ---------------------------------------------------------------------------
# Pillar 14: Universal Shader, Post-Process, Dynamic Light & Client VFX Engine
# ---------------------------------------------------------------------------

_VFX_KIND_META: dict[str, tuple[str, str, str, str]] = {
    # kind -> (icon, Vietnamese label, horizon_ready, default Horizon engineering hint)
    "colored_light": (
        "💡",
        "Ánh sáng màu động (ColoredLight)",
        "pipeline_ready",
        "Horizon ĐÃ CÓ SẴN GPU pipeline `colored_lights` (`crates/horizon-client-render/src/dynamic_light.rs` & `crates/horizon-client/src/game/modding/native_visuals.rs`) — chỉ cần push `ColoredLight::new(at, rgb, radius, intensity)`!",
    ),
    "shockwave": (
        "🌊",
        "Sóng xung kích (Shockwave / Distortion)",
        "wgsl_needed",
        "Hiệu ứng bóp méo không gian 3D cần 1 post-process pass WGSL (tham khảo `crates/horizon-client-render/src/post_chain.rs` & `docs/hdr-passes.md`).",
    ),
    "bloom_pass": (
        "✨",
        "Hào quang phát sáng (BloomPass)",
        "wgsl_needed",
        "Mới dùng `full_bright: true` chỉ giữ sáng trong tối, chưa toả quầng mềm. Để giống Java cần HDR emissive bloom pass (`docs/hdr-passes.md`).",
    ),
    "dynamic_glow": (
        "🌟",
        "Phát sáng nhấp nháy động (Dynamic Glow Alpha)",
        "rust_api_ready",
        "Có thể làm ngay trong `crates/horizon-client/src/mobs/citadel.rs` bằng cách tính alpha động `((alpha * 255.0) as u32) << 24 | 0x00FF_FFFF` thay vì hằng `0xFFFF_FFFF`.",
    ),
    "post_process": (
        "🎞️",
        "Post-Process Shader (PostChain / Screen Effect)",
        "wgsl_needed",
        "Horizon đã hỗ trợ Vanilla `post_effect/*.json` + GLSL→WGSL ở `crates/horizon-client-render/src/post_chain.rs`; có thể port shader thành `post_effect/*.json` hoặc WGSL pass.",
    ),
    "custom_shader": (
        "🎨",
        "Custom Shader / RenderType",
        "wgsl_needed",
        "Kiểm tra shader/RenderType tùy biến (`ShaderInstance` / custom `RenderType`) để ánh xạ sang blend mode, `full_bright`, `particles_add` hoặc WGSL pass trong Horizon.",
    ),
    "fog_sky": (
        "🌫️",
        "Tùy biến Sương mù / Bầu trời (Fog / Sky)",
        "rust_api_ready",
        "Ánh xạ sang `crates/horizon-client-render/src/fog.rs` / sky renderer hoặc environment modifier khi trạng thái/mob/item kích hoạt.",
    ),
    "camera_shake": (
        "📳",
        "Rung màn hình (CameraShake)",
        "rust_api_ready",
        "Gắn camera shake theo khoảng cách & biên độ vào tick/render camera của mod trong Horizon.",
    ),
}

_VFX_SKIP_CLASSES = {
    "PostEffect", "AbstractPostEffect", "PostProcessEngine", "BloomPass", "Shockwave",
    "ColoredLight", "ShakeUtil", "PostRenderType", "ShaderInstance", "PostChain",
    "FabulousDeferredState", "RenderSystemState",
}


def _parse_class_const_pool(raw: bytes) -> tuple[list[str], list[float], list[int]]:
    """Fast pure-Python JVM `.class` constant pool parser (UTF-8 strings, floats, ints)."""
    if len(raw) < 12 or raw[:4] != b"\xca\xfe\xba\xbe":
        return [], [], []
    utf8s: list[str] = []
    floats: list[float] = []
    ints: list[int] = []
    try:
        cp_count = struct.unpack(">H", raw[8:10])[0]
        pos = 10
        i = 1
        n = len(raw)
        while i < cp_count and pos < n:
            tag = raw[pos]
            pos += 1
            if tag == 1:
                if pos + 2 > n:
                    break
                ln = struct.unpack(">H", raw[pos:pos + 2])[0]
                pos += 2
                if pos + ln > n:
                    break
                utf8s.append(raw[pos:pos + ln].decode("utf-8", errors="replace"))
                pos += ln
            elif tag == 3:
                if pos + 4 > n:
                    break
                ints.append(struct.unpack(">i", raw[pos:pos + 4])[0])
                pos += 4
            elif tag == 4:
                if pos + 4 > n:
                    break
                fv = struct.unpack(">f", raw[pos:pos + 4])[0]
                if math.isfinite(fv):
                    floats.append(round(fv, 3))
                pos += 4
            elif tag in (5, 6):
                pos += 8
                i += 1
            elif tag in (7, 8, 16, 19, 20):
                pos += 2
            elif tag in (9, 10, 11, 12, 17, 18):
                pos += 4
            elif tag == 15:
                pos += 3
            else:
                break
            i += 1
    except Exception:
        pass
    return utf8s, floats, ints


def _infer_vfx_target(cls: str) -> str:
    s = re.sub(r"^(?:Render|Layer|Model|Entity|Client)", "", cls)
    s = re.sub(
        r"(?:Client|Effects|Effect|Attachable|Renderer|Layer|Model|BlockEntity|TileEntity|Entity|PostEffect|SkyRenderer|Events|Handler|Item)$",
        "",
        s,
    )
    if not s:
        s = cls
    snake = re.sub(r"(?<=[a-z0-9])(?=[A-Z])|(?<=[A-Z])(?=[A-Z][a-z])", "_", s).lower().strip("_")
    return re.sub(r"_+", "_", snake) or cls.lower()


def _make_vfx_entry(
    kind: str,
    cls: str,
    rel_file: str,
    api: str,
    params: str = "",
    target: str | None = None,
    screen_space: bool = True,
) -> dict[str, Any]:
    icon, kind_label, ready, hint = _VFX_KIND_META[kind]
    tgt = target or _infer_vfx_target(cls)
    return {
        "id": f"{kind}:{cls}",
        "kind": kind,
        "icon": icon,
        "kind_label": kind_label,
        "class": cls,
        "target": tgt,
        "file": rel_file,
        "api": api,
        "params": params,
        "screen_space": screen_space,
        "horizon_ready": ready,
        "horizon_hint": hint,
        "rust_status": "missing",
        "rust_note": "",
    }


def _extract_shader_vfx_from_java(cls: str, rel_j: str, code: str) -> list[dict[str, Any]]:
    """Extract shader, post-process, dynamic/colored light, bloom, shockwave, fog & shake VFX from `.java` source."""
    if (
        cls in _VFX_SKIP_CLASSES
        or cls.startswith(("Abstract", "Base"))
        or cls.endswith(("Mixin", "Test", "Tests", "Registry", "Config"))
        or "@Mixin" in code[:600]
    ):
        return []
    found: list[dict[str, Any]] = []

    # 1. Dynamic / Colored Point Lights
    if re.search(r"\b(?:ColoredLight\.of|new\s+ColoredLight|DynamicLightManager|LambDynamicLights|PointLight\.of|addColoredLight)\b", code):
        bits: list[str] = []
        mc = re.search(r"\.color\s*\(([^)]{1,60})\)", code)
        if mc:
            bits.append(f"color({mc.group(1).strip()})")
        mr = re.search(r"\.radius\s*\(([^)]{1,30})\)", code)
        if mr:
            bits.append(f"radius={mr.group(1).strip()}")
        mi = re.search(r"\.intensity\s*\(([^)]{1,30})\)", code)
        if mi:
            bits.append(f"intensity={mi.group(1).strip()}")
        ml = re.search(r"\.lifetime\s*\(([^)]{1,30})\)", code)
        if ml:
            bits.append(f"lifetime={ml.group(1).strip()}t")
        if ".fadeOut(" in code:
            bits.append("fadeOut")
        found.append(_make_vfx_entry("colored_light", cls, rel_j, "ColoredLight / DynamicLight", ", ".join(bits)))

    # 2. Shockwave (screen-space distortion shader OR world/block shockwave renderer)
    if re.search(r"\b(?:Shockwave\.of|ShockwavePass|DistortionPass|ScreenDistortion)\b", code):
        ms = re.search(r"Shockwave\.of\s*\(([^)]{1,140})\)", code)
        found.append(_make_vfx_entry("shockwave", cls, rel_j, "Post-Process Shockwave Distortion", ms.group(1).strip()[:80] if ms else "", screen_space=True))
    elif "Shockwave" in cls and any(k in cls for k in ("Renderer", "BlockEntity", "Entity")):
        found.append(_make_vfx_entry("shockwave", cls, rel_j, f"World Shockwave ({cls})", "", screen_space=False))

    # 3. BloomPass / Additive Emissive Bloom
    if re.search(r"\b(?:BloomPass|PostRenderType\.MODEL_UNLIT|ADDITIVE_BLOOM|BloomEffect)\b", code):
        found.append(_make_vfx_entry("bloom_pass", cls, rel_j, "BloomPass / PostRenderType.MODEL_UNLIT"))

    # 4. Dynamic pulsing glow alpha (`ColorComponent.of().alpha(...)` or pulsing emissive layer)
    if (
        ("ColorComponent" in code and ".alpha(" in code)
        or (
            any(k in cls for k in ("Client", "Layer", "Renderer"))
            and re.search(r"RenderType\.eyes|emissive|_glow", code, re.I)
            and re.search(r"\b(?:Mth|AMath|Math)\.(?:sin|cos)\b", code)
            and re.search(r"\b(?:alpha|glowAlpha|brightness)\b", code, re.I)
        )
    ):
        found.append(_make_vfx_entry("dynamic_glow", cls, rel_j, "Dynamic Glow Alpha Curve"))

    # 5. Post-Process Chain / Screen Shaders (ONLY actual post-effect definitions/registrations, not packet/item callers!)
    is_post_cls = (
        cls.endswith("PostEffect")
        or bool(re.search(r"\b(?:PostChain|PostEffectRegistry|loadEffect)\b", code))
        or bool(re.search(r'(?:shaders/post/|post_effect/)[a-z0-9_/.-]+\.json', code))
    ) and not cls.endswith(("Packet", "Message", "Manager", "Item", "Handler"))
    if is_post_cls and not re.search(r"\b(?:ColoredLight\.of|Shockwave\.of)\b", code):
        api_name = "PostChain / PostEffect"
        if "PostEffectRegistry" in code:
            api_name = "Citadel PostEffectRegistry"
        elif cls.endswith("PostEffect"):
            api_name = f"PostChain ({cls})"
        m_sh = re.search(r'(?:shaders/post/|post_effect/)([a-z0-9_/.-]+)', code)
        found.append(_make_vfx_entry("post_process", cls, rel_j, api_name, m_sh.group(1) if m_sh else ""))

    # 6. Custom Core Shaders / RenderTypes
    if (
        re.search(r"\b(?:RegisterShadersEvent|CoreShaderRegistrationCallback)\b", code)
        or ("ShaderInstance" in code and any(k in cls for k in ("Shader", "Render", "Client")))
        or (cls.endswith("RenderTypes") and ("extends RenderType" in code or "RenderType.create" in code or "TexturingStateShard" in code))
        or ("RenderType.energySwirl" in code and any(k in cls for k in ("Render", "Layer")))
    ):
        names = re.findall(r'(?:RenderType\.)?create\s*\(\s*"([a-z0-9_:/-]+)"', code)[:5]
        if not names:
            names = [m.lower() for m in re.findall(r"TexturingStateShard\s+([A-Z0-9_]{4,36})", code)[:5]]
        sh_names = re.findall(r'new\s+ShaderInstance\s*\([^,]+,\s*[^,]+?"([a-z0-9_:/-]+)"', code)[:4]
        api_lbl = "Custom ShaderInstance" if ("ShaderInstance" in code or "RegisterShaders" in code) else "Custom RenderType"
        found.append(_make_vfx_entry("custom_shader", cls, rel_j, api_lbl, ", ".join(names or sh_names)))

    # 7. Fog / Custom Sky Renderer overrides
    if re.search(r"\b(?:ComputeFogColor|ViewportEvent\.RenderFog|DimensionSpecialEffects)\b", code) or (
        cls.endswith("SkyRenderer") and "RenderLevelStageEvent" in code
    ):
        bits = [k for k in ("ComputeFogColor", "RenderFog", "SkyRenderer", "DimensionSpecialEffects") if k in code or k in cls]
        found.append(_make_vfx_entry("fog_sky", cls, rel_j, " / ".join(bits) or "Fog/Sky Override"))

    # 8. Camera / Screen Shake callers
    if re.search(r"\b(?:ShakeUtil\.shake\w*|CameraShake|ScreenShake|addCameraShake)\b", code):
        m_calls = sorted(set(re.findall(r"ShakeUtil\.(shake[A-Za-z0-9_]+)", code)))[:5]
        found.append(_make_vfx_entry("camera_shake", cls, rel_j, "CameraShake / ShakeUtil", ", ".join(m_calls)))

    return found


def _extract_shader_vfx_from_bytecode(cls: str, rel_c: str, raw: bytes) -> list[dict[str, Any]]:
    """Extract shader, post-process, ColoredLight, Shockwave, BloomPass, dynamic glow & shake VFX from `.class` bytecode."""
    if (
        cls in _VFX_SKIP_CLASSES
        or cls.startswith(("Abstract", "Base"))
        or cls.endswith(("Mixin", "Test", "Tests", "Registry", "Config"))
        or "$" in cls
    ):
        return []
    utf8s, floats, ints = _parse_class_const_pool(raw)
    if not utf8s:
        return []
    joined = "\n".join(utf8s)
    found: list[dict[str, Any]] = []

    # 1. ColoredLight (e.g. AstemirLib ColoredLight$Properties / PointLight)
    if "ColoredLight" in joined or "DynamicLightManager" in joined or "LambDynamicLights" in joined:
        bits: list[str] = []
        if "POINT" in utf8s:
            bits.append("POINT")
        elif "SPOT" in utf8s:
            bits.append("SPOT")
        if "fadeOut" in utf8s:
            bits.append("fadeOut")
        sig_f = sorted({f for f in floats if 0.5 <= f <= 100.0}, reverse=True)[:5]
        if sig_f:
            bits.append(f"floats={sig_f}")
        found.append(_make_vfx_entry("colored_light", cls, rel_c, "AstemirLib / Mod ColoredLight", ", ".join(bits)))

    # 2. Shockwave (Post-process distortion shader vs gameplay Shockwave entity)
    if "effect/shockwave/Shockwave" in joined or "ShockwavePass" in joined or "DistortionPass" in joined:
        sig_f = sorted({f for f in floats if 0.5 <= f <= 100.0}, reverse=True)[:5]
        found.append(_make_vfx_entry(
            "shockwave",
            cls,
            rel_c,
            "AstemirLib Post-Process Shockwave",
            f"floats={sig_f}" if sig_f else "",
            screen_space=True,
        ))
    elif "Shockwave" in cls and any(k in cls for k in ("Renderer", "BlockEntity", "Entity")):
        found.append(_make_vfx_entry("shockwave", cls, rel_c, f"World Shockwave ({cls})", "", screen_space=False))

    # 3. BloomPass / PostRenderType
    if "pass/BloomPass" in joined or "BloomPass" in utf8s or "PostRenderType" in joined:
        layers = [s for s in ("glow", "emissive", "bloom", "overlay") if s in utf8s]
        api_lbl = "AstemirLib BloomPass + PostRenderType.MODEL_UNLIT" if "MODEL_UNLIT" in utf8s else "BloomPass"
        found.append(_make_vfx_entry("bloom_pass", cls, rel_c, api_lbl, f"layer={','.join(layers)}" if layers else ""))

    # 4. Dynamic pulsing glow alpha (`ColorComponent$Dynamic` + `alpha`)
    if "ColorComponent$Dynamic" in joined and "alpha" in utf8s:
        triggers = [s for s in utf8s if s.startswith("action") and len(s) <= 28][:4]
        p_txt = f"triggers={','.join(triggers)}" if triggers else "dynamic alpha curve"
        found.append(_make_vfx_entry("dynamic_glow", cls, rel_c, "ColorComponent$Dynamic.alpha", p_txt))

    # 5. Post-Process Chains (when not already pure ColoredLight/Shockwave)
    if (
        cls.endswith("PostEffect")
        or "PostEffectRegistry" in joined
        or ("PostChain" in joined and not any(x["kind"] in ("colored_light", "shockwave") for x in found))
    ):
        found.append(_make_vfx_entry("post_process", cls, rel_c, "PostChain / PostEffect"))

    # 6. Custom RenderTypes / Core Shaders (exclude UI/book utility shader refs)
    if (cls.endswith("RenderTypes") or ("ShaderInstance" in joined and any(k in cls for k in ("Shader", "Render", "Client")))) and "guidebook" not in rel_c.lower():
        rt_names = [s for s in utf8s if re.match(r"^[a-z][a-z0-9_]{4,36}$", s) and any(k in s for k in ("eye", "glow", "alpha", "trans", "beam", "static", "shader", "emiss", "swirl"))][:4]
        found.append(_make_vfx_entry("custom_shader", cls, rel_c, f"Custom RenderType / Shader ({cls})", ", ".join(rt_names)))

    # 7. Fog / Sky overrides
    if any(k in joined for k in ("ComputeFogColor", "ViewportEvent$RenderFog", "DimensionSpecialEffects")) or cls.endswith("SkyRenderer"):
        found.append(_make_vfx_entry("fog_sky", cls, rel_c, "Fog / Custom Sky Renderer"))

    # 8. Camera Shake callers (`ShakeUtil`)
    if ("ShakeUtil" in joined or "CameraShake" in joined or "ScreenShake" in joined) and cls != "ShakeUtil":
        m_calls = sorted({s for s in utf8s if s.startswith("shake") and len(s) <= 28})[:5]
        if m_calls or "CameraShake" in joined or "ScreenShake" in joined:
            found.append(_make_vfx_entry("camera_shake", cls, rel_c, "ShakeUtil / CameraShake", ", ".join(m_calls)))

    return found


def _verify_shader_vfx_in_rust(
    vfx_items: list[dict[str, Any]],
    rust_text: str,
    h_assets_set: set[str],
) -> tuple[int, list[str], list[dict[str, Any]]]:
    """Strictly verify each Java Shader/Post-Process/Light/VFX item against real Rust rendering code.

    Never fooled by mere mob/item name presence: checks real GPU/shader/light/alpha/shake wiring!
    """
    rust_low = (rust_text or "").lower()

    # Pre-extract camera-shake function bodies from Rust so `camera_shake` checks real shake wiring!
    shake_scope = ""
    for sm in re.finditer(r"fn\s+[a-z0-9_]*shake[a-z0-9_]*\s*\([^{]*\{", rust_low):
        shake_scope += "\n" + _extract_brace_block(rust_low, sm.end() - 1, max_chars=5000)

    _vfx_stop = {
        "render", "types", "client", "events", "handler", "effect", "effects",
        "shader", "shaders", "block", "entity", "model", "layer", "item", "post",
        "core", "custom", "vanilla",
    }

    def _target_tokens(tgt: str) -> list[str]:
        t = tgt.lower().strip("_")
        toks = [t, t.replace("_", "")]
        parts = [p for p in t.split("_") if len(p) >= 4 and p not in _vfx_stop]
        if parts:
            toks.append(parts[0])
        return [x for x in dict.fromkeys(toks) if len(x) >= 4 and x not in _vfx_stop]

    def _has_api_near_target(api_pat: str, toks: list[str], radius: int = 800) -> bool:
        if not toks:
            return False
        for am in re.finditer(api_pat, rust_low):
            win = rust_low[max(0, am.start() - radius):min(len(rust_low), am.end() + radius)]
            if any(t in win for t in toks):
                return True
        return False

    def _find_glow_layer_block(tgt: str) -> str:
        for tok in _target_tokens(tgt):
            m = re.search(rf'texture:\s*"[^"]*{re.escape(tok)}[^"]*(?:glow|emissive|lava)[^"]*"', rust_low)
            if m:
                start = max(0, m.start() - 180)
                end = min(len(rust_low), m.end() + 260)
                return rust_low[start:end]
        return ""

    have = 0
    missing_labels: list[str] = []
    extra_checks: list[dict[str, Any]] = []

    for item in vfx_items:
        kind = item["kind"]
        tgt = item["target"]
        cls = item["class"]
        toks = _target_tokens(tgt)
        status = "missing"
        note = ""

        if kind == "colored_light":
            if _has_api_near_target(
                r"\b(?:coloredlight::new|colored_lights\.push|item_lights\.push|mod_lights\.push|add_colored_light|push_colored_light)\b",
                toks,
                radius=950,
            ):
                status = "pass"
                note = "Đã nối nguồn sáng màu động vào GPU pipeline `colored_lights`."
            else:
                status = "missing"
                note = "Chưa nối vào `colored_lights` (`dynamic_light.rs` / `native_visuals.rs` đã có sẵn trong Horizon!)."
        elif kind == "bloom_pass":
            glow_blk = _find_glow_layer_block(tgt)
            if _has_api_near_target(r"\b(?:bloom_pass|bloompass|emissive_bloom|post_bloom|bloom:\s*true)\b", toks, radius=650):
                status = "pass"
                note = "Đã nối BloomPass / emissive bloom."
            elif glow_blk and "full_bright: true" in glow_blk:
                status = "partial"
                note = "Hiện mới vẽ `full_bright: true` (sáng trong tối), chưa có `BloomPass` toả hào quang mềm."
            else:
                status = "missing"
                note = "Chưa có lớp phát sáng / `BloomPass` trong Rust."
        elif kind == "dynamic_glow":
            glow_blk = _find_glow_layer_block(tgt)
            if glow_blk:
                m_col = re.search(r"color:\s*([^,\n}]+)", glow_blk)
                col_expr = (m_col.group(1).strip() if m_col else "")
                if col_expr and not re.match(r"^0x[f_]+(?:u32)?$", col_expr):
                    status = "pass"
                    note = f"Đã có màu/alpha động (`{col_expr[:40]}`)."
                else:
                    status = "partial"
                    note = "Lớp glow đang dùng màu tĩnh `0xFFFF_FFFF`, chưa nhấp nháy alpha động theo trạng thái như Java."
            else:
                status = "missing"
                note = "Chưa tìm thấy lớp `*_glow` trong Rust để áp alpha động."
        elif kind == "shockwave":
            if item.get("screen_space", True):
                if _has_api_near_target(r"\b(?:shockwave_pass|screen_shockwave|distortion_pass|shockwave_uniform|shockwavepass)\b", toks, radius=750):
                    # Check if sonic-wave burst emitters (e.g. sculksaur_explosion_5/6) are fired at tick 0 instead of explosionFinalEvent.
                    m_start_burst = re.search(
                        r'\("ec_ad:sculksaur",\s*ec_ad_anim::SCULK_EXPLOSION\)\s*=>\s*\{([^}]{0,700})\}',
                        rust_text,
                    )
                    if m_start_burst and any(x in m_start_burst.group(1) for x in ("sculksaur_explosion_5", "sculksaur_explosion_6")):
                        status = "partial"
                        note = (
                            "Đã có `shockwave_pass`, nhưng `sculksaur_explosion_5/6` (`sonic_explosion`/`ring_4`) đang bắn ở tick 0 thay vì lúc `explosionFinalEvent` (~4.68s), khiến vòng sóng âm biến mất trước khi nổ."
                        )
                    else:
                        status = "pass"
                        note = "Đã nối screen-space Shockwave distortion pass & đồng bộ vòng sóng âm."
                else:
                    status = "missing"
                    note = "Chưa có post-process `Shockwave` bóp méo không gian (mới chỉ có particle phẳng nếu có)."
            else:
                if _has_api_near_target(r"\bshockwave\b", toks, radius=800) or (tgt == "shockwave" and "shockwave" in rust_low):
                    status = "pass"
                    note = "Đã có logic Shockwave trong Rust."
                else:
                    status = "missing"
                    note = "Chưa có xử lý Shockwave trong Rust."
        elif kind == "camera_shake":
            if shake_scope and any(t in shake_scope for t in toks):
                status = "pass"
                note = "Đã nối trigger rung camera trong hàm `*shake*` của Rust."
            elif _has_api_near_target(r"(?:camera_shake|screen_shake|shake_controller|shake_ec_ad_step)", toks, radius=900):
                status = "pass"
                note = "Đã có camera shake trong Rust."
            else:
                status = "missing"
                note = "Chưa thấy trigger rung camera cho đối tượng này trong Rust."
        elif kind == "post_process":
            stem = Path(item.get("params") or tgt).stem.lower()
            has_asset = any(("post_effect/" in a or "shaders/post/" in a or "shaders/program/" in a) and (stem in a or tgt in a) for a in h_assets_set)
            has_rust = _has_api_near_target(r"(?:post_chain|post_effect|polytone_post|pack_post|vfx_post|screenposteffect|fs_shockwave|bloom_pass|vista_screen_wgsl|apply_crt_effects|vista_shader_pipeline_id)", toks, radius=850)
            if has_asset or has_rust:
                status = "pass"
                note = "Đã có post-effect / WGSL shader pass tương ứng."
            else:
                status = "missing"
                note = "Chưa port Post-Process shader (`post_effect/*.json` hoặc WGSL pass)."
        elif kind == "fog_sky":
            if _has_api_near_target(r"\b(?:fog_color|fog_density|fog_start|fog_end|sky_color|custom_sky|render_sky)\b", toks, radius=800):
                status = "pass"
                note = "Đã có tùy biến fog/sky trong Rust."
            else:
                status = "missing"
                note = "Chưa port tùy biến sương mù / bầu trời (`ComputeFogColor` / `SkyRenderer`)."
        elif kind == "custom_shader":
            p_low = (item.get("params") or "").lower()
            p_toks = [x.strip().lstrip(":") for x in p_low.split(",") if len(x.strip().lstrip(":")) >= 5 and x.strip().lstrip(":") not in _vfx_stop]
            has_asset = any("shaders/" in a and (tgt in a or any(Path(pt).stem in a for pt in p_toks)) for a in h_assets_set)
            has_rust = bool(p_toks and any(pt in rust_low for pt in p_toks)) or _has_api_near_target(
                r"(?:wgsl|energy_swirl|shader_pipeline|custom_shader|screenposteffect|bloom_pass:\s*true|fs_bloom_composite|fs_shockwave)",
                toks,
                radius=850,
            )
            if has_asset or has_rust:
                status = "pass"
                note = "Đã có shader / RenderType tương ứng trong Horizon."
            else:
                status = "missing"
                note = "Chưa đối chiếu custom ShaderInstance / RenderType trong Horizon."

        item["rust_status"] = status
        item["rust_note"] = note
        if status == "pass":
            have += 1
        else:
            tag = "một phần" if status == "partial" else "thiếu"
            missing_labels.append(f"{item['icon']}{kind}:{cls} ({tag})")

    # Group missing/partial VFX into high-signal, non-spammy checks for the Overview tab & AI Fix Brief!
    by_kind: dict[str, list[dict[str, Any]]] = {}
    for it in vfx_items:
        if it["rust_status"] != "pass":
            by_kind.setdefault(it["kind"], []).append(it)

    for kind in ("colored_light", "shockwave", "bloom_pass", "dynamic_glow", "post_process", "fog_sky", "custom_shader", "camera_shake"):
        grp = by_kind.get(kind)
        if not grp:
            continue
        icon, klabel, ready, default_hint = _VFX_KIND_META[kind]
        sev = "warn"
        if kind in ("colored_light", "shockwave", "bloom_pass", "dynamic_glow") and ready in ("pipeline_ready", "rust_api_ready", "wgsl_needed"):
            sev = "warn"
        names = [f"{g['class']} ({g['target']})" for g in grp]
        params_bits = [f"{g['class']}: {g['params']}" for g in grp if g.get("params")]
        partial_cnt = sum(1 for g in grp if g["rust_status"] == "partial")
        ready_tag = {
            "pipeline_ready": "🟢 Horizon ĐÃ CÓ SẴN GPU pipeline!",
            "rust_api_ready": "🟢 Làm thẳng trong Rust (không cần WGSL mới)",
            "wgsl_needed": "🟣 Cần post-process / WGSL pass",
        }.get(ready, "")
        extra_checks.append({
            "id": f"vfx:{kind}",
            "category": "shaders",
            "status": sev,
            "title": f"[Shader & VFX] {icon} {klabel}: thiếu/chưa đủ {len(grp)} mục",
            "java_val": f"{', '.join(names[:5])}" + (f" (+{len(names) - 5})" if len(names) > 5 else ""),
            "rust_val": (
                f"{partial_cnt} mới có một phần (full_bright/tĩnh), {len(grp) - partial_cnt} chưa có"
                if partial_cnt else f"Chưa nối {len(grp)} mục trong Horizon"
            ),
            "detail": f"{ready_tag} · " + ("; ".join(params_bits[:4]) if params_bits else grp[0]["rust_note"]),
            "suggestion": default_hint,
        })

    return have, missing_labels, extra_checks


def extract_universal_pillars(
    java_root: Path | None,
    namespaces: list[str],
    blueprint: dict[str, Any] | None = None,
) -> dict[str, Any]:
    """Extract all 9 universal Minecraft mod pillars from Java source/bytecode + resources."""
    ns_set = set(namespaces or [])
    out: dict[str, Any] = {
        # Pillar 1: 3D Armor, Weapons, Attachables, Player Anims & Render Layers
        "armor_models": [],
        "weapon_classes": [],
        "attachables": [],
        "player_anims": [],
        "render_layers": [],
        # Pillar 2: Worldgen, Structures, Natural Spawns & POI
        "worldgen_biomes": [],
        "biome_modifiers": [],
        "spawn_entities": [],
        "structure_modifiers": [],
        "worldgen_structures": [],
        "worldgen_features": [],
        "worldgen_pools": [],
        "poi_types": [],
        # Pillar 3: Loot Modifiers, Chest/Equipment Injects, Custom Recipes & Trades
        "loot_modifiers": [],
        "chest_inject_loots": [],
        "custom_recipes": [],
        "recipe_serializers": [],
        "trades": [],
        # Pillar 4: Enchantments, Potions, Damage Types, Paintings, Banners, Discs & Advancements
        "enchantments": [],
        "potions": [],
        "damage_types": [],
        "paintings": [],
        "banner_patterns": [],
        "music_discs": [],
        "advancements": [],
        "recipe_advancements": [],
        "criterion_triggers": [],
        # Pillar 5: Block Entities, Menus, Shaders & HUD
        "block_entities": [],
        "block_entity_renderers": [],
        "menus": [],
        "shaders": [],
        "hud_textures": [],
        # Pillar 6: Abilities, Data Components, Attachments, Attributes & Curios Slots
        "curios_slots": {},
        "curios_slot_tags": [],
        "abilities": [],
        "synergies": [],
        "data_components": [],
        "attachments": [],
        "attributes": [],
        # Pillar 7: Network Packets, Keybinds, Commands, Configs & Pickup Rules
        "network_packets": [],
        "keybinds": [],
        "commands": [],
        "config_classes": [],
        "config_keys_count": 0,
        "pickup_tags": [],
        # Pillar 8: Multi-Format Guidebooks & Cross-Namespace Assets
        "book_entries": [],
        "custom_assets_extra": [],
        "cross_namespace_assets": [],
        # Pillar 9: Deep Per-Mob Entity Profiles
        "mob_profiles": {},
        "spawn_details": {},
        # Pillar 10: Mixin Injection Map, Event Hooks & Vanilla Hooks (Brewing/Dispenser/Trades/Tabs)
        "mixin_map": [],
        "event_handlers": [],
        "vanilla_hooks": [],
        # Pillar 11: JEI / REI / EMI Recipe Categories, Mod Plugins & Tooltip Extensions
        "jei_categories": [],
        "mod_plugins": [],
        "tooltip_hooks": [],
        # Pillar 12: Tags, Data Maps, Curios Entities, Special Data & Config Keys
        "data_tags": [],
        "data_maps": [],
        "curios_entities": [],
        "special_data": [],
        "config_entries": [],
        # Pillar 14: Shaders, Post-Process Passes, Dynamic/Colored Lights, Bloom, Shockwaves & Client VFX
        "shader_vfx": [],
        # Pillar 16: Mod Integrations & Companion Support
        "mod_integrations": {},
    }
    if not java_root or not java_root.exists():
        return out

    assets_list, data_list = _collect_resource_files(java_root)
    java_files = _iter_java_sources(java_root)
    class_files = [] if java_files else _iter_bytecode_classes(java_root)

    # -----------------------------------------------------------------------
    # A. Resource-driven extraction (works identically for source & bytecode!)
    # -----------------------------------------------------------------------
    spawn_ents_set: set[str] = set()
    for rel, fp in assets_list:
        parts = rel.split("/")
        ns = parts[0] if parts else ""
        low = rel.lower()
        # Cross-namespace assets (e.g. reliquified_artifacts shipping assets/relics/textures/gui/*.png!)
        if ns_set and ns not in ns_set and ns != "minecraft":
            out["cross_namespace_assets"].append(rel)
            continue

        if "/models/attachable/" in low and low.endswith((".json", ".astemirmodel")):
            out["attachables"].append(Path(rel).stem)
        elif "/animations/player/" in low and low.endswith((".json", ".astemiranim")):
            out["player_anims"].append(rel.split("/animations/player/", 1)[1])
        elif "/shaders/" in low:
            sh_rel = rel.split("/shaders/", 1)[1]
            out["shaders"].append(sh_rel)
            if sh_rel.endswith(".json") and (sh_rel.startswith(("post/", "program/")) or "/post/" in sh_rel):
                out["shader_vfx"].append(_make_vfx_entry(
                    "post_process", Path(sh_rel).stem, f"assets/{rel}", "Asset Post-Shader JSON", sh_rel, target=Path(sh_rel).stem,
                ))
            elif sh_rel.endswith(".json") and sh_rel.startswith("core/"):
                out["shader_vfx"].append(_make_vfx_entry(
                    "custom_shader", Path(sh_rel).stem, f"assets/{rel}", "Asset Core Shader JSON", sh_rel, target=Path(sh_rel).stem,
                ))
        elif "/post_effect/" in low and low.endswith(".json"):
            pe_rel = rel.split("/post_effect/", 1)[1]
            out["shaders"].append("post_effect/" + pe_rel)
            out["shader_vfx"].append(_make_vfx_entry(
                "post_process", Path(pe_rel).stem, f"assets/{rel}", "Vanilla 1.21+ post_effect JSON", pe_rel, target=Path(pe_rel).stem,
            ))
        elif "/textures/hud/" in low and low.endswith(".png"):
            out["hud_textures"].append(rel.split("/textures/hud/", 1)[1])
        elif "/textures/abilities/" in low and low.endswith(".png"):
            out["abilities"].append(Path(rel).stem)
        elif "/textures/synergies/" in low and low.endswith(".png"):
            out["synergies"].append(Path(rel).stem)
        elif "/textures/painting/" in low and low.endswith(".png"):
            out["paintings"].append(Path(rel).stem)
        elif "/sounds/music_disc/" in low and low.endswith(".ogg"):
            out["music_discs"].append(Path(rel).stem)
        elif ("/book/" in low or "/books/" in low) and low.endswith(".json"):
            out["book_entries"].append(rel)
        elif "/guidebook/" in low and low.endswith(".json"):
            out["book_entries"].append(rel)
        elif "/waystone_runes/" in low or "/punchy_rules/" in low or "/trashslot/" in low or "/atlases/" in low or "/skate_model_mappings/" in low or "/fieldguide/" in low or "/minigame/" in low or "/warning/" in low or ("/structure/" in low and low.endswith(".nbt")):
            out["custom_assets_extra"].append(rel)
        if "/" in rel and ns and ns not in ns_set and ns not in {"minecraft", "forge", "neoforge", "c", "fabric", "common"}:
            out["mod_integrations"].setdefault(ns, set()).add("assets")

    for rel, fp in data_list:
        parts = rel.split("/")
        ns = parts[0] if parts else ""
        low = rel.lower()

        # Curios slot definitions (`data/<ns>/curios/slots/*.json`), entity slots & item tags
        if "/curios/slots/" in low and low.endswith(".json"):
            sid = Path(rel).stem
            jdoc = _read_json_safe(java_root, "data", rel, fp)
            out["curios_slots"][sid] = {
                "size": jdoc.get("size", 1) if isinstance(jdoc, dict) else 1,
                "order": jdoc.get("order") if isinstance(jdoc, dict) else None,
                "icon": jdoc.get("icon", "") if isinstance(jdoc, dict) else "",
                "add_cosmetic": bool(jdoc.get("add_cosmetic", False)) if isinstance(jdoc, dict) else False,
                "render_toggle": bool(jdoc.get("render_toggle", True)) if isinstance(jdoc, dict) else True,
            }
        elif "/curios/entities/" in low and low.endswith(".json"):
            out["curios_entities"].append(Path(rel).stem)
        elif ns == "curios" and ("/tags/item/" in low or "/tags/items/" in low) and low.endswith(".json"):
            out["curios_slot_tags"].append(Path(rel).stem)

        # Skip unrelated test namespaces
        if ns.endswith("-test") or ns == "data":
            continue
        if "/" in rel and ns and ns not in ns_set and ns not in {"minecraft", "forge", "neoforge", "c", "fabric", "common"}:
            out["mod_integrations"].setdefault(ns, set()).add("data")
        if "/fieldguide/" in low and low.endswith(".json"):
            out["special_data"].append(rel)

        # Worldgen / Biome Modifiers / Structures (also capture exact per-mob spawn rules!)
        if "/biome_modifier/" in low and low.endswith(".json"):
            out["biome_modifiers"].append(Path(rel).stem)
            jdoc = _read_json_safe(java_root, "data", rel, fp)
            if isinstance(jdoc, dict):
                biomes_raw = jdoc.get("biomes", "")
                biomes_lbl = ", ".join(biomes_raw[:3]) if isinstance(biomes_raw, list) else str(biomes_raw)
                sp = jdoc.get("spawners")
                sp_list = sp if isinstance(sp, list) else ([sp] if isinstance(sp, dict) else [])
                for entry in sp_list:
                    if isinstance(entry, dict) and isinstance(entry.get("type"), str):
                        m_eid = entry["type"].split(":")[-1]
                        spawn_ents_set.add(m_eid)
                        out["spawn_details"].setdefault(m_eid, []).append({
                            "biomes": biomes_lbl[:80],
                            "weight": entry.get("weight", 0),
                            "min": entry.get("minCount", 1),
                            "max": entry.get("maxCount", 1),
                        })
        elif "/worldgen/biome/" in low and "/tags/" not in low and low.endswith(".json"):
            bname = Path(rel).stem
            out["worldgen_biomes"].append(bname)
            jdoc = _read_json_safe(java_root, "data", rel, fp)
            if isinstance(jdoc, dict) and isinstance(jdoc.get("spawners"), dict):
                for _sp_cat, sp_list in jdoc["spawners"].items():
                    if not isinstance(sp_list, list):
                        continue
                    for entry in sp_list:
                        if isinstance(entry, dict) and isinstance(entry.get("type"), str):
                            m_eid = entry["type"].split(":")[-1]
                            spawn_ents_set.add(m_eid)
                            out["spawn_details"].setdefault(m_eid, []).append({
                                "biomes": bname,
                                "weight": entry.get("weight", 0),
                                "min": entry.get("minCount", 1),
                                "max": entry.get("maxCount", 1),
                            })
        elif "/structure_modifier/" in low or "/worldgen_modifier/" in low:
            out["structure_modifiers"].append(Path(rel).stem)
        elif "/worldgen/structure/" in low or "/worldgen/structure_set/" in low or (("/structure/" in low or "/structures/" in low) and low.endswith(".nbt")):
            out["worldgen_structures"].append(rel)
        elif "/worldgen/configured_feature/" in low or "/worldgen/placed_feature/" in low or "/worldgen/feature/" in low:
            out["worldgen_features"].append(Path(rel).stem)
        elif "/worldgen/template_pool/" in low or "/rs_pool_additions/" in low or "/rs_pieces_spawn_counts/" in low:
            out["worldgen_pools"].append(Path(rel).stem)

        # Loot Modifiers & Chest / Equipment / Gameplay Injections
        elif "/loot_modifiers/" in low and low.endswith(".json"):
            out["loot_modifiers"].append(Path(rel).stem)
        elif ("/loot_table/" in low or "/loot_tables/" in low) and any(
            seg in low for seg in ("/chests/", "/inject/", "/entity_equipment/", "/gameplay/")
        ) and low.endswith(".json"):
            out["chest_inject_loots"].append(rel.split("/", 2)[-1])

        # Custom Recipes & Trades
        elif "/capsid_recipes/" in low and low.endswith(".json"):
            out["custom_recipes"].append(f"capsid:{Path(rel).stem}")
        elif "/recipe/archie_trade/" in low and low.endswith(".json"):
            out["trades"].append(Path(rel).stem)

        # Damage Types, Banner Patterns, Advancements
        elif "/damage_type/" in low and low.endswith(".json"):
            out["damage_types"].append(Path(rel).stem)
        elif "/tags/banner_pattern/" in low and low.endswith(".json"):
            out["banner_patterns"].append(Path(rel).stem)
        elif ("/advancement/" in low or "/advancements/" in low) and low.endswith(".json"):
            if "/recipes/" in low:
                out["recipe_advancements"].append(Path(rel).stem)
            else:
                out["advancements"].append(Path(rel).stem)
        elif "/data_maps/" in low and low.endswith(".json"):
            out["data_maps"].append(rel.split("/data_maps/", 1)[1])
        elif any(seg in low for seg in ("/structure_special_blocks/", "/structure_special_entities/", "/lithostitched/", "/unbreakables/", "/accessories/")) and low.endswith(".json"):
            out["special_data"].append(rel)
        elif "/tags/" in low and low.endswith(".json") and (not ns_set or ns in ns_set):
            t_rel = rel.split("/tags/", 1)[1]
            out["data_tags"].append(t_rel)
            if t_rel.startswith(("block/", "blocks/", "entity_type/", "entity_types/")):
                out["pickup_tags"].append("tags/" + t_rel)

    # -----------------------------------------------------------------------
    # B. Java Source Extraction (all 9 pillars + Deep Mob Profiles!)
    # -----------------------------------------------------------------------
    layer_to_mob: dict[str, list[str]] = {}
    config_keys = 0

    for jf in java_files:
        cls = jf.stem
        rel_j = jf.relative_to(java_root).as_posix()
        rel_low = rel_j.lower()
        try:
            raw_txt = jf.read_text("utf-8", errors="replace")
        except Exception:
            continue
        code = _strip_comments(raw_txt)

        # 1. Armor 3D Models, Weapons, Render Layers
        if not cls.endswith(("Registry", "Layers", "Locations")) and (
            "/model/layered/" in rel_low
            or "/models/items/" in rel_low
            or (cls.startswith("Model") and bool(re.search(r"(?:hat|cap$|helmet|boots|chestplate|elytra|sombrero|fedora|kimono|headgear|shell|armor)", cls.lower())))
            or (cls.endswith("Model") and ("/wearable/" in rel_low or "/curio/" in rel_low or "/armor/" in rel_low or "/items/" in rel_low))
        ):
            if "CubeListBuilder" in code or "AdvancedModelBox" in code or "HumanoidModel" in code:
                out["armor_models"].append(cls)

        if (
            (cls.startswith("Layer")
             or (cls.endswith("Layer") and not cls.endswith("InputLayer") and not re.match(r"^I[A-Z]", cls))
             or "implements ICurioRenderer" in code
             or "extends RenderLayer" in code)
            and not cls.endswith(("Registry", "Location"))
            and not re.search(r"\binterface\s+" + re.escape(cls) + r"\b", code)
        ):
            out["render_layers"].append(cls)
            # Link Layer to entity ID heuristically (e.g. LayerGrizzlyHoney -> grizzly_bear, LayerElephantItem -> elephant)
            lk = _camel_to_snake(cls)
            if lk:
                layer_to_mob.setdefault(lk, []).append(cls)

        if (
            any(k in cls.lower() for k in ("sword", "whip", "sprayer", "ray", "carver", "mace", "claw", "scythe", "bow", "staff", "gun", "spear", "shield"))
            and ("extends Item" in code or "extends SwordItem" in code or "extends ShieldItem" in code or "extends ProjectileWeaponItem" in code)
        ):
            out["weapon_classes"].append(cls)

        # 2. Worldgen Features & POI & Spawns
        for rv in re.findall(r"(?:DeferredRegister|Register)<\s*PoiType(?:\s*<[^>]*>)?\s*>\s+(\w+)", code):
            for m in re.finditer(rf"\b{re.escape(rv)}\.register\s*\(\s*\"([a-z0-9_]+)\"", code):
                out["poi_types"].append(m.group(1))
        if "AMWorldRegistry" in cls or "BiomeModifier" in cls:
            for m in re.finditer(r'AMEntityRegistry\.([A-Z0-9_]+)\.get\(\)', code):
                spawn_ents_set.add(m.group(1).lower())
        if "extends Feature<" in code:
            out["worldgen_features"].append(cls)

        # 3. Custom Recipe Serializers & Loot Modifiers
        for rv in re.findall(r"(?:DeferredRegister|Register)<\s*RecipeSerializer(?:\s*<[^>]*>)?\s*>\s+(\w+)", code):
            for m in re.finditer(rf"\b{re.escape(rv)}\.register\s*\(\s*\"([a-z0-9_]+)\"", code):
                out["recipe_serializers"].append(m.group(1))
        if "IGlobalLootModifier" in code or "extends LootModifier" in code:
            if not cls.endswith("Registry"):
                out["loot_modifiers"].append(cls)

        # 4. Enchantments, Potions, Paintings, Banner Patterns, Criterion Triggers
        # Restrict `.register(...)` to the specific DeferredRegister/Register variable declared for that registry,
        # plus local helper methods (`createAttribute`, `registerSynced`, etc.) in files that own that registry!
        for reg_type, dst_key in (
            ("Enchantment", "enchantments"),
            ("Potion", "potions"),
            ("PaintingVariant", "paintings"),
            ("BannerPattern", "banner_patterns"),
            ("Attribute", "attributes"),
            ("AttachmentType", "attachments"),
        ):
            r_vars = re.findall(rf"(?:DeferredRegister|Register)<\s*{reg_type}(?:\s*<[^>]*>)?\s*>\s+(\w+)", code)
            for rv in r_vars:
                for m in re.finditer(rf"\b{re.escape(rv)}\.register\s*\(\s*\"([a-z0-9_]+)\"", code):
                    out[dst_key].append(m.group(1))
            if r_vars and dst_key == "attributes":
                for m in re.finditer(r'\b(?:createPlayerAttribute|createAttribute|register)\s*\(\s*"([a-z0-9_]+)"', code):
                    out[dst_key].append(m.group(1))
        if "SimpleCriterionTrigger" in code or "implements CriterionTrigger" in code:
            out["criterion_triggers"].append(cls)

        # 5. Block Entities, Renderers & Menus
        be_vars = re.findall(r"(?:DeferredRegister|Register)<\s*BlockEntityType(?:\s*<[^>]*>)?\s*>\s+(\w+)", code)
        be_vars += re.findall(r"BalmBlockEntityRegistrar\s+(\w+)", code)
        for rv in be_vars:
            for m in re.finditer(rf"\b{re.escape(rv)}\.register(?:BlockEntity)?\s*\(\s*\"([a-z0-9_]+)\"", code):
                out["block_entities"].append(m.group(1))
        if not be_vars and "extends BlockEntity" in code and not cls.startswith("Abstract"):
            out["block_entities"].append(_camel_to_snake(cls) or cls)
        if "implements BlockEntityRenderer" in code or "extends BlockEntityRenderer" in code:
            out["block_entity_renderers"].append(cls)
        _cls_hdr_m = re.search(r"\bclass\s+" + re.escape(cls) + r"\b[^{]{0,300}\{", code)
        _cls_hdr_clean = _cls_hdr_m.group(0) if _cls_hdr_m else ""
        for _ in range(3):
            _cls_hdr_clean = re.sub(r"<[^<>]*>", "", _cls_hdr_clean)
        if re.search(r"\bextends\s+AbstractContainerMenu\b", _cls_hdr_clean):
            out["menus"].append(cls)
        for rv in re.findall(r"(?:DeferredRegister|Register)<\s*MenuType(?:\s*<[^>]*>)?\s*>\s+(\w+)", code):
            for m in re.finditer(rf"\b{re.escape(rv)}\.register\s*\(\s*\"([a-z0-9_]+)\"", code):
                out["menus"].append(m.group(1))

        # 6. Abilities & Data Components
        if "/component/ability/" in rel_low and not cls.startswith("Abstract"):
            out["abilities"].append(_camel_to_snake(cls) or cls)
        if "AbilityData.builder(" in code:
            for m in re.finditer(r'AbilityData\.builder\s*\(\s*"([a-z0-9_]+)"', code):
                out["abilities"].append(m.group(1))
        dc_vars = re.findall(r"(?:DeferredRegister\.DataComponents|(?:DeferredRegister|Register)<\s*DataComponentType(?:\s*<[^>]*>)?\s*>)\s+(\w+)", code)
        dc_vars += re.findall(r"BalmDataComponent(?:Type)?Registrar\s+(\w+)", code)
        for rv in dc_vars:
            for m in re.finditer(rf"\b{re.escape(rv)}\.register(?:Component|ComponentType)?\s*\(\s*\"([a-z0-9_]+)\"", code):
                out["data_components"].append(m.group(1))
        if dc_vars:
            for m in re.finditer(r'\b(?:registerSynced|registerCached|registerComponent|registerComponentType|register)\s*\(\s*"([a-z0-9_]+)"', code):
                out["data_components"].append(m.group(1))
        if "DataComponent" in cls and not dc_vars:
            for m in re.finditer(r'register(?:Component|ComponentType)?\s*\(\s*"([a-z0-9_]+)"', code):
                out["data_components"].append(m.group(1))
        # Programmatic HUD Overlays (code-drawn via GuiGraphics / RenderGuiLayer without dedicated HUD PNGs)
        if (
            (cls.endswith(("Overlay", "OverlayRenderer")) or "RenderGuiLayer" in code)
            and "GuiGraphics" in code
            and "@Mixin" not in code[:600]
            and not cls.endswith(("Screen", "Mixin"))
        ):
            out["hud_textures"].append(cls)

        # 7. Network Packets, Keybinds, Commands, Configs
        if (
            "implements CustomPacketPayload" in code
            or cls.startswith("Message")
            or cls.endswith(("Packet", "Payload", "Message"))
            or "/network/message/" in rel_low
            or "/network/payload/" in rel_low
            or "/network/client/" in rel_low
            or "/network/server/" in rel_low
        ) and not cls.endswith(("Handler", "Registry", "Helper", "Events")):
            out["network_packets"].append(cls)
        if "new KeyMapping" in code or "KeyMapping" in cls:
            kb_before = len(out["keybinds"])
            for m in re.finditer(r'new\s+KeyMapping\s*\(\s*"([^"]+)"\s*,', code):
                out["keybinds"].append(m.group(1))
            if len(out["keybinds"]) == kb_before and "new KeyMapping" in code:
                for m in re.finditer(r"\b(?:KeyMapping|Lazy<KeyMapping>)\s+([A-Z][A-Z0-9_]{2,})\s*=", code):
                    out["keybinds"].append(m.group(1).lower())
        if "Commands.literal(" in code:
            for m in re.finditer(r'Commands\.literal\s*\(\s*"([a-z0-9_-]+)"', code):
                if m.group(1) not in ("add", "remove", "set", "get", "list", "clear", "reset", "reload", "help"):
                    out["commands"].append(m.group(1))
        is_config_ui_or_iface = bool(
            re.search(r"\binterface\s+" + re.escape(cls) + r"\b", code)
            or re.match(r"^I[A-Z]", cls)
            or cls.endswith(("Editor", "Adapter", "Popup", "Controller", "Icon", "Serializer", "Button", "Screen", "Element", "Drawable", "Helper", "Factory", "ToggleState", "PreviewConfigValue"))
            or cls.startswith("Debug")
        )
        if ("Config" in cls or "/config/" in rel_low) and not is_config_ui_or_iface and any(
            k in code for k in ("ModConfigSpec", "ForgeConfigSpec", "define(", "defineInRange(", "BalmConfig", "AutoConfig", "@Config(", "@Property(", "public static boolean", "public static int", "public static double")
        ):
            out["config_classes"].append(cls)
            for mc in re.finditer(r'\bdefine(?:InRange|List|Enum)?\s*\(\s*"([^"]+)"\s*,\s*(?:ValueTypes\.[A-Z0-9_]+\s*,\s*)?([^,)\n]{1,36})', code):
                config_keys += 1
                if len(out["config_entries"]) < 80:
                    out["config_entries"].append({"class": cls, "key": mc.group(1), "default": mc.group(2).strip()})
            for ms in re.finditer(r"public\s+static\s+(?:boolean|int|double|float)\s+([a-zA-Z0-9_]+)\s*=\s*([^;\n]{1,28});", code):
                config_keys += 1
                if len(out["config_entries"]) < 80:
                    out["config_entries"].append({"class": cls, "key": ms.group(1), "default": ms.group(2).strip()})
            if "@Property(" in code:
                for mp in re.finditer(r"@Property\s*\(([^)]*)\)\s*public\s+(?:boolean|int|double|float|String|String\[\]|List<[^>]+>)\s+([a-zA-Z0-9_]+)\s*=\s*([^;\n]{1,36});", code, re.S):
                    if "PropertyType.CATEGORY" in mp.group(1):
                        continue
                    config_keys += 1
                    if len(out["config_entries"]) < 80:
                        out["config_entries"].append({"class": cls, "key": mp.group(2), "default": mp.group(3).strip()})
            elif "@Config(" in code or "@Comment(" in code:
                for mb in re.finditer(r"@Comment\s*\([^)]*\)\s*(?:@[A-Za-z]+\s*(?:\([^)]*\))?\s*)*public\s+(?:boolean|int|double|float|String|List<[^>]+>|Set<[^>]+>|[A-Z][A-Za-z0-9_]*)\s+([a-zA-Z0-9_]+)\s*=\s*([^;\n]{1,36});", code, re.S):
                    config_keys += 1
                    if len(out["config_entries"]) < 80:
                        out["config_entries"].append({"class": cls, "key": mb.group(1), "default": mb.group(2).strip()})

        # 10. Mixin Injection Map, Event Hooks & Vanilla Hooks (Brewing/Dispenser/Trades/CreativeTabs)
        _has_multiloader_non_fabric = (
            (java_root / "NeoForge").is_dir()
            or (java_root / "Forge").is_dir()
            or (java_root / "neoforge").is_dir()
        )
        if "@Mixin" in code[:1200]:
            targets: list[str] = []
            m_mix = re.search(r"@Mixin\s*\(([^)]+)\)", code)
            if m_mix:
                raw_t = m_mix.group(1)
                targets.extend(re.findall(r"([A-Za-z0-9_$]+)\.class", raw_t))
                targets.extend(t.split(".")[-1] for t in re.findall(r'"([A-Za-z0-9_.$]+)"', raw_t))
            hooks = re.findall(
                r"@(?:Inject|Redirect|ModifyVariable|ModifyArg|ModifyArgs|ModifyReturnValue|ModifyExpressionValue|WrapOperation|WrapWithCondition|Overwrite)\s*\([^)]*?method\s*=\s*\{?\s*\"([^\"]+)\"",
                code,
                re.S,
            )
            hooks = [h.split("(")[0].strip() for h in hooks]
            accessors = re.findall(r"@(?:Accessor|Invoker)\s*(?:\(\s*\"([^\"]+)\"\s*\))?", code)
            accessors = [a for a in accessors if a]
            is_pure_accessor = (not hooks) and (bool(accessors) or bool(re.search(r"\binterface\s+" + re.escape(cls) + r"\b", code)))
            is_external_compat_mixin = (
                "@OptionalMixin" in code[:1200]
                or "@Pseudo" in code[:1200]
                or "/compat/" in rel_low
                or cls.startswith(("Emi", "Rei", "Amecs", "ForgottenClothing", "Compat", "HackShush"))
                or any(
                    t.startswith(("Emi", "Rei", "Amecs", "ForgottenClothing"))
                    or t in ("RecipeScreen", "RecipeViewScreen")
                    for t in targets
                )
            )
            is_java_gl_plumbing_mixin = cls in {
                "ChunkMapMixin", "ChunkMapTrackedEntityMixin", "ChunkTrackingViewMixin",
                "ClientChunkCacheMixin", "ClientChunkCacheStorageMixin", "ClientHooksMixin",
                "ClientLevelMixin", "DebugRendererMixin", "FogRendererMixin", "FrustumMixin",
                "GameRendererMixin", "ItemRendererMixin", "LevelRendererTranslucencySortMixin",
                "MinecraftMixin", "ParticleEngineMixin", "RenderBuffersMixin",
                "RenderSectionMixin", "SectionOcclusionGraphMixin", "ViewAreaMixin",
            }
            is_offline_capture_mixin = bool(re.search(r"(?:Capture(?:Save)?|Sprint|SpawnSkip|FeatureSkip|Locate(?:Cancel)?|Freeze)Mixin$", cls))
            is_fabric_shim_in_multiloader = _has_multiloader_non_fabric and rel_low.startswith("fabric/")
            if not (is_pure_accessor or is_external_compat_mixin or is_java_gl_plumbing_mixin or is_offline_capture_mixin or is_fabric_shim_in_multiloader):
                out["mixin_map"].append({
                    "mixin": cls,
                    "targets": sorted(set(targets))[:6],
                    "hooks": sorted(set(hooks))[:10],
                    "accessors": sorted(set(accessors))[:8],
                    "file": rel_j,
                })

        _is_ext_compat_handler = (
            cls.endswith(("Test", "Tests", "CompatImpl"))
            or "/compat/" in rel_low
            or (_has_multiloader_non_fabric and (rel_low.startswith(("fabric/", "neoforge/", "forge/")) and cls.endswith(("Forge", "ForgeClient", "Fabric", "FabricClient"))))
        )
        if "@SubscribeEvent" in code and not _is_ext_compat_handler:
            for me in re.finditer(r"@SubscribeEvent(?:\([^)]*\))?\s+(?:public\s+|private\s+|protected\s+)?(?:static\s+)?void\s+(\w+)\s*\(\s*(?:final\s+)?([A-Z][A-Za-z0-9_.$]*)", code):
                out["event_handlers"].append({
                    "class": cls,
                    "method": me.group(1),
                    "event": me.group(2).split(".")[-1],
                    "file": rel_j,
                })
        if ".addListener(" in code and not _is_ext_compat_handler:
            # NeoForge `EVENT_BUS.addListener(Class::method)` / `addListener(EventPriority, Class::method)`
            meth_events: dict[str, str] = {}
            for msig in re.finditer(r"\bvoid\s+(\w+)\s*\(\s*(?:final\s+)?([A-Z][A-Za-z0-9_.$]*)\s+\w+", code):
                meth_events[msig.group(1)] = msig.group(2).split(".")[-1]
            for ml in re.finditer(r"\.addListener\s*\((?:[^,)]+,\s*)?(?:[A-Za-z0-9_]+::)(\w+)\s*\)", code):
                mname = ml.group(1)
                ev_name = meth_events.get(mname, mname)
                if ev_name in ("String", "Boolean", "Integer", "Float", "Double", "Object"):
                    continue
                out["event_handlers"].append({
                    "class": cls,
                    "method": mname,
                    "event": ev_name,
                    "file": rel_j,
                })
        if ".onEvent(" in code and not _is_ext_compat_handler:
            for me in re.finditer(r"onEvent\s*\(\s*([A-Z][A-Za-z0-9_]*)\.class", code):
                out["event_handlers"].append({
                    "class": cls,
                    "method": "onEvent",
                    "event": me.group(1),
                    "file": rel_j,
                })
        if ".EVENT.register(" in code and not _is_ext_compat_handler:
            for me in re.finditer(r"([A-Z][A-Za-z0-9_]*(?:Callback|Events?))\.EVENT\.register\s*\(", code):
                out["event_handlers"].append({
                    "class": cls,
                    "method": "register",
                    "event": me.group(1),
                    "file": rel_j,
                })

        if any(k in code for k in ("BrewingRecipeRegistry", "RegisterBrewingRecipesEvent", "PotionBrewing.Builder", "addMix(")):
            out["vanilla_hooks"].append(f"Brewing:{cls}")
        if "DispenserBlock.registerBehavior" in code or "registerDispenseBehavior" in code:
            out["vanilla_hooks"].append(f"Dispenser:{cls}")
        if "VillagerTradesEvent" in code or "WandererTradesEvent" in code:
            out["vanilla_hooks"].append(f"VillagerTrades:{cls}")
        if "CreativeModeTab" in code and ("register(" in code or "builder()" in code) and not cls.endswith("Mixin"):
            out["vanilla_hooks"].append(f"CreativeTab:{cls}")
        if any(k in code for k in ("AbstractTickableSoundInstance", "TickableSoundInstance")) and not cls.endswith("Mixin"):
            out["vanilla_hooks"].append(f"TickableSound:{cls}")
        if "ItemProperties.register(" in code:
            out["vanilla_hooks"].append(f"ItemProperty:{cls}")
        if any(k in code for k in ("BANNER_PATTERN", "PAINTING_VARIANT")) and ("register(" in code or "DeferredRegister" in code):
            out["vanilla_hooks"].append(f"BannerOrPainting:{cls}")
        if re.search(r"\bextends\s+SavedData\b", code) and not cls.endswith("Mixin"):
            out["vanilla_hooks"].append(f"SavedData:{cls}")

        # 11. JEI / REI / EMI Recipe Categories, Mod Plugins & Tooltip Extensions
        _is_debug_or_alt_viewer = (
            cls.startswith(("Debug", "Error", "Obnoxiously", "Emi", "EMI", "Rei", "REI", "RRV"))
            or cls in ("FabricGuiPlugin", "NeoForgeGuiPlugin", "JeiDebugPlugin", "JeiInternalPlugin", "JeiGuiPlugin")
        )
        if not _is_debug_or_alt_viewer and not any(t in cls for t in ("Test", "Tests", "Mock", "Helper", "Manager", "Lookup", "Builder", "Codec")):
            if re.search(r"\bclass\s+" + re.escape(cls) + r"\b[^{]*(?:implements[^{]*\bIRecipeCategory\b|extends\s+[A-Za-z0-9_]*RecipeCategory\b)", code):
                if not cls.startswith(("Abstract", "Base")):
                    out["jei_categories"].append(cls)
            if re.search(r"\b(?:implements|extends)\b[^{]*\b(?:IModPlugin|EmiPlugin|REIClientPlugin|REIServerPlugin)\b", code):
                out["mod_plugins"].append(cls)
        if any(k in code for k in ("appendHoverText(", "ItemTooltipEvent", "addToTooltip(")) and not cls.endswith("Tests"):
            out["tooltip_hooks"].append(cls)

        # 16. Mod Integrations / Companion Support (`isModLoaded`, `compat.<mod>`)
        for _m_comp in re.finditer(r'(?:isModLoaded|isLoaded)\s*\(\s*"([a-z0-9_]+)"\s*\)', code):
            _cm = _m_comp.group(1)
            if _cm not in ns_set and _cm not in {"minecraft", "forge", "neoforge", "fabric", "c"}:
                out["mod_integrations"].setdefault(_cm, set()).add("code:isModLoaded")
        _m_pkg = re.search(r"\bpackage\s+[A-Za-z0-9_.]*\.compat\.([a-z0-9_]+)", code)
        if _m_pkg:
            _cm = _m_pkg.group(1)
            if _cm not in ns_set and _cm not in {"minecraft", "forge", "neoforge", "fabric", "c"}:
                out["mod_integrations"].setdefault(_cm, set()).add("code:compat")

        # 14. Shaders, Post-Process Passes, Dynamic/Colored Lights, Bloom, Shockwaves & Client VFX
        out["shader_vfx"].extend(_extract_shader_vfx_from_java(cls, rel_j, code))

        # 9. Deep Per-Mob Entity Profile (`Entity*.java` or `*Entity.java`)
        # Strip generic `<...>` parameters from class header so `BackLayer<T extends LivingEntity>` is NEVER misclassified as a mob!
        m_cls_hdr = re.search(r"\bclass\s+" + re.escape(cls) + r"\b[^{]{0,300}\{", code)
        cls_hdr = m_cls_hdr.group(0) if m_cls_hdr else ""
        for _ in range(3):
            cls_hdr = re.sub(r"<[^<>]*>", "", cls_hdr)
        is_mob_cls = bool(
            cls_hdr
            and not cls.endswith(("Mixin", "BlockEntity", "TileEntity", "Part", "PartEntity", "Layer", "Renderer", "Model", "Screen", "Menu", "Event", "Category", "Base"))
            and not cls.startswith(("Block", "TileEntity", "Layer", "Render", "Model", "Abstract"))
            and "@Mixin" not in code[:600]
            and re.search(
                r"\bextends\s+[A-Za-z0-9_]*(?:Entity|Monster|Animal|Mob|PathfinderMob|TamableAnimal|AbstractGolem|WaterAnimal|FlyingMob|SchoolingFish)\b",
                cls_hdr,
            )
            and not re.search(
                r"\bextends\s+[A-Za-z0-9_]*(?:BlockWithEntity|BlockEntity|TileEntity|Goal|AI|Projectile|Arrow|Layer|Renderer|Model|Event)\b",
                cls_hdr,
            )
        )
        if is_mob_cls:
            eid = _camel_to_snake(cls) or cls.lower()
            goals_raw: list[str] = []
            # Standard GoalSelector / TargetSelector (`addGoal(prio, new GoalName(...))` & `new Outer.InnerGoal(...)`)
            for gm in re.finditer(r"(?:goalSelector|targetSelector)\.addGoal\s*\([^,]+,\s*new\s+(?:[A-Z]\w*\.)?([A-Z][A-Za-z0-9_]*)", code):
                goals_raw.append(gm.group(1))
            # Static factory / Brain / SmartBrainLib / Behavior goals (`addActivity`, `BrainActivityGroup`, `new *Behavior(...)`)
            if "Brain" in code or "Behavior" in code:
                for bm in re.finditer(r"\bnew\s+([A-Z][A-Za-z0-9_]*(?:Behavior|Task|Goal|Sensor))\s*\(", code):
                    goals_raw.append(bm.group(1))
            # Inner `*Goal` classes defined directly inside the entity class (e.g. `class FishMeleeAttackGoal extends Goal`)
            for im in re.finditer(r"\bclass\s+([A-Z][A-Za-z0-9_]*(?:Goal|AI|Behavior))\b", code):
                goals_raw.append(im.group(1))
            goals = sorted(set(goals_raw))
            # Food / Tame items referenced inside isFood(...) or mobInteract(...)
            foods: list[str] = []
            m_food = re.search(r"boolean\s+isFood\s*\([^)]*\)\s*\{([^}]{1,700})\}", code, re.S)
            if m_food:
                foods.extend(re.findall(r"[A-Za-z0-9_]*(?:Items|ItemRegistry|TagRegistry|Tags)\.([A-Z0-9_]+)", m_food.group(1)))
            # Ambient / Hurt / Death sounds
            sounds_map: dict[str, str] = {}
            for smeth, skey in (("getAmbientSound", "ambient"), ("getHurtSound", "hurt"), ("getDeathSound", "death")):
                m_snd = re.search(rf"{smeth}\s*\([^)]*\)\s*\{{([^}}]{{1,350}})\}}", code, re.S)
                if m_snd:
                    ms = re.search(r"[A-Za-z0-9_]*Sound[A-Za-z0-9_]*\.([A-Z0-9_]+)", m_snd.group(1))
                    if ms:
                        sounds_map[skey] = ms.group(1).lower()
            has_variant = bool(re.search(r"DATA_VARIANT|VARIANT|getVariant\s*\(|setVariant\s*\(", code))
            has_multipart = bool(re.search(r"isMultipartEntity|getParts\s*\(|PartEntity|SimplePart", code))
            has_interact = bool(re.search(r"\bmobInteract\s*\(", code))
            has_baby = bool(re.search(r"\bgetBreedOffspring\s*\(|\bisBaby\s*\(", code))
            has_tame = bool(re.search(r"TamableAnimal|setTame\(|isTame\(|setOrderedToSit", code))
            has_ride = bool(re.search(r"Saddleable|isSaddled\(|getControllingPassenger|startRiding", code))
            out["mob_profiles"][eid] = {
                "class": cls,
                "ai_goals": goals[:24],
                "ai_goal_count": len(goals),
                "food_items": sorted(set(f.lower() for f in foods))[:8],
                "sounds": sounds_map,
                "has_variants": has_variant,
                "multipart": has_multipart,
                "interact": has_interact,
                "baby": has_baby,
                "tameable": has_tame,
                "rideable": has_ride,
                "render_layers": [],
                "natural_spawn": eid in spawn_ents_set,
            }

    # -----------------------------------------------------------------------
    # C. Bytecode-only fallback (e.g. Archie's Dinosaurs extracted .class dir!)
    # -----------------------------------------------------------------------
    if class_files:
        for cf in class_files:
            cls = cf.stem
            rel_c = cf.relative_to(java_root).as_posix()
            rel_low = rel_c.lower()
            try:
                raw_b = cf.read_bytes()
                out["shader_vfx"].extend(_extract_shader_vfx_from_bytecode(cls, rel_c, raw_b))
                if b"isModLoaded" in raw_b or b"isLoaded" in raw_b:
                    _known_mods = {"distanthorizons", "entityculling", "betteradvancements", "jei", "rei", "emi", "jade", "wthit", "theoneprobe", "curios", "create", "alexsmobs", "alexscaves", "optifine", "iris", "oculus", "sodium", "embeddium", "rubidium", "farmersdelight", "supplementaries", "quark", "patchouli", "waystones", "carryon", "dawnera", "fieldguide", "sereneseasons", "eclipticseasons", "exposure", "tide", "cobblemon"}
                    for _bm in re.finditer(rb"\x01[\x00-\xff]{2}([a-z][a-z0-9_]{2,30})", raw_b):
                        _cm = _bm.group(1).decode("ascii", "ignore")
                        if _cm not in ns_set and _cm in _known_mods:
                            out["mod_integrations"].setdefault(_cm, set()).add("code:isModLoaded")
            except Exception:
                pass
            if ("/model/armor/" in rel_low or cls.endswith("ArmorModel")) and not cls.startswith(("Abstract", "Base")):
                out["armor_models"].append(cls)
            elif "/compat/" in rel_low and cls.endswith("Category"):
                out["jei_categories"].append(cls)
            elif "/compat/" in rel_low and cls.endswith("Plugin"):
                out["mod_plugins"].append(cls)
            elif "/recipe/" in rel_low and cls.endswith("Recipe") and not cls.startswith(("Abstract", "Base")):
                out["custom_recipes"].append(cls)
            elif "/items/armor/" in rel_low or "armor" in cls.lower() and "item" in cls.lower():
                out["weapon_classes"].append(cls)
            elif any(k in cls.lower() for k in ("claw", "mace", "scythe", "horn", "sword", "spear")) and cls.endswith("Item"):
                out["weapon_classes"].append(cls)
            elif ("/networking/" in rel_low or "/message/" in rel_low) and cls.endswith(("Message", "Packet")) and not cls.startswith(("Abstract", "Base")):
                out["network_packets"].append(cls)
            elif "/compat/" in rel_low:
                _m_cp = re.search(r"/compat/([a-z0-9_]+)/", rel_low)
                if _m_cp:
                    _cm = _m_cp.group(1)
                    if _cm not in ns_set and _cm not in {"minecraft", "forge", "neoforge", "fabric", "c"}:
                        out["mod_integrations"].setdefault(_cm, set()).add("code:compat")
            elif (cls.endswith("Layer") or cls.startswith("Layer")) and not cls.startswith(("Abstract", "Base")) and "mixin" not in cls.lower():
                out["render_layers"].append(cls)
            elif (cls.endswith("KeyMappings") or "keymapping" in cls.lower() or "keybind" in cls.lower()) and "mixin" not in cls.lower():
                out["keybinds"].append(cls)
            elif cls.endswith("Config") and "mixin" not in cls.lower():
                out["config_classes"].append(cls)
            elif cls.endswith("BlockEntity") and "mixin" not in rel_low:
                out["block_entities"].append(_camel_to_snake(cls) or cls)
            elif cls.endswith("Menu") and "mixin" not in rel_low:
                out["menus"].append(cls)
            elif cls.endswith("Command"):
                out["commands"].append(cls)
            elif ("/entity/mob/" in rel_low or "/entity/living/" in rel_low) and cls.endswith("Entity") and "part" not in cls.lower() and "$" not in cls:
                eid = _camel_to_snake(cls) or cls.lower()
                out["mob_profiles"].setdefault(eid, {
                    "class": cls,
                    "ai_goals": [],
                    "ai_goal_count": 0,
                    "food_items": [],
                    "sounds": {},
                    "has_variants": False,
                    "multipart": False,
                    "interact": True,
                    "baby": True,
                    "tameable": True,
                    "rideable": True,
                    "render_layers": [],
                    "natural_spawn": True,
                })
        # Extract per-mob AI goals from: (1) `/mob/<dino>/ai/*.class`, (2) inner `$*Goal.class`,
        # and (3) fast constant-pool scan of `<Mob>Entity.class` + `<Mob>AI.class`!
        cp_ai_re = re.compile(
            r"/([A-Z][A-Za-z0-9_$]*(?:Goal|Behavior|Sensor|CombatAttack|EnragedAttack|RangedAttack|MeleeAttack|SonicBoom|Emerging|Listening|Sniffing|Roar|Scream|Flee|HideFromEntities|DrinkLava|EatPile|FollowPack|TakeOffForTarget|FollowOwner|ProtectOwner|FollowFriend|GoAway|ListenToPlayer))(?![A-Za-z0-9_])"
        )
        for cf in class_files:
            rel_low = cf.relative_to(java_root).as_posix().lower()
            stem = cf.stem
            # (1) Dedicated /mob/<mob>/ai/*.class folder
            m_ai = re.search(r"/mob/([a-z0-9_]+)/ai/([^/]+)\.class$", rel_low)
            if m_ai and "$" not in stem and not stem.endswith(("State", "Navigation", "PathNavigation")):
                mid_e = m_ai.group(1)
                if mid_e in out["mob_profiles"] and stem.lower() != f"{mid_e}ai":
                    out["mob_profiles"][mid_e]["ai_goals"].append(stem)
            # (2) Inner `$*Goal.class` inside `/mob/<mob>/` (e.g. `CoralosaurEntity$FishMeleeAttackGoal.class`)
            m_mob = re.search(r"/mob/([a-z0-9_]+)/", rel_low)
            if m_mob:
                mid_e = m_mob.group(1)
                if mid_e in out["mob_profiles"]:
                    if "$" in stem and re.search(r"(?:Goal|Behavior|Sensor)$", stem):
                        out["mob_profiles"][mid_e]["ai_goals"].append(stem.split("$", 1)[1])
                    # (3) Constant-pool scan on `<Mob>Entity.class` or `<Mob>AI.class`
                    if "$" not in stem and (stem.endswith("Entity") or stem.endswith("AI")):
                        try:
                            raw_cp = cf.read_bytes().decode("latin1", errors="ignore")
                            for ref in cp_ai_re.findall(raw_cp):
                                clean_ref = ref.split("$")[-1] if "$" in ref else ref
                                if len(clean_ref) >= 5 and clean_ref not in ("Goal", "Behavior", "Sensor"):
                                    out["mob_profiles"][mid_e]["ai_goals"].append(clean_ref)
                        except Exception:
                            pass
            if "multipart" in rel_low:
                for eid in out["mob_profiles"]:
                    if eid in rel_low:
                        out["mob_profiles"][eid]["multipart"] = True
        for prof in out["mob_profiles"].values():
            prof["ai_goals"] = sorted(set(prof["ai_goals"]))[:24]
            prof["ai_goal_count"] = len(prof["ai_goals"])
    elif not java_files and java_root.is_file() and java_root.suffix.lower() in (".jar", ".zip"):
        try:
            with zipfile.ZipFile(java_root, "r") as zf:
                for zn in zf.namelist():
                    if zn.endswith(".class") and "$" not in zn:
                        cls = Path(zn).stem
                        out["shader_vfx"].extend(_extract_shader_vfx_from_bytecode(cls, zn, zf.read(zn)))
        except Exception:
            pass

    # Fallback for compiled mods without .java source: pull enchantments from `en_us.json` (`enchantment.<ns>.<id>`)
    if not out["enchantments"] and isinstance(blueprint, dict):
        j_en = blueprint.get("java_lang_en") or {}
        for lk in j_en:
            for _ns in ns_set:
                _ep = f"enchantment.{_ns}."
                if lk.startswith(_ep):
                    _eid = lk[len(_ep):]
                    if "." not in _eid and re.match(r"^[a-z0-9_]+$", _eid):
                        out["enchantments"].append(_eid)

    # Drop generic shared base armor-model wrappers (e.g. `ADArmorModel`, `ModArmorModel`) when concrete armor models exist
    if len(out["armor_models"]) > 1:
        out["armor_models"] = [
            am for am in out["armor_models"]
            if not re.match(r"^(?:[A-Z]{1,3}|Mod|Custom|Base|Abstract)ArmorModel$", am)
        ]

    # Link discovered RenderLayers, Natural Spawns & Spawn Details back onto mob_profiles
    for eid, prof in out["mob_profiles"].items():
        if eid in spawn_ents_set:
            prof["natural_spawn"] = True
        sp_det = out["spawn_details"].get(eid) or out["spawn_details"].get(eid.replace("_", "")) or []
        if sp_det:
            prof["spawns"] = sp_det[:6]
        e_compact = eid.replace("_", "")
        matched_layers: list[str] = []
        for lcls in out["render_layers"]:
            ll = lcls.lower()
            if eid in ll or e_compact in ll or (eid.split("_")[0] in ll and len(eid.split("_")[0]) >= 5):
                matched_layers.append(lcls)
        prof["render_layers"] = sorted(set(matched_layers))

    # Deduplicate & sort all string-list fields cleanly (preserve structured dict lists)
    for k, v in list(out.items()):
        if isinstance(v, list) and (not v or all(isinstance(x, str) for x in v)):
            out[k] = sorted(set(v))
    out["mixin_map"].sort(key=lambda x: x.get("mixin", ""))
    out["event_handlers"].sort(key=lambda x: (x.get("event", ""), x.get("class", ""), x.get("method", "")))
    # Deduplicate shader_vfx by (kind, class) preserving richest entry, and drop asset JSON dupes covered by *PostEffect class
    seen_vfx: dict[tuple[str, str], dict[str, Any]] = {}
    for vx in out.get("shader_vfx") or []:
        vk = (vx["kind"], vx["class"])
        if vk not in seen_vfx or len(vx.get("params") or "") > len(seen_vfx[vk].get("params") or ""):
            seen_vfx[vk] = vx
    post_cls_stems = {
        Path(v.get("params") or v["target"]).stem.lower()
        for v in seen_vfx.values()
        if v["kind"] == "post_process" and not v.get("file", "").startswith("assets/")
    }
    out["shader_vfx"] = sorted(
        [
            v for v in seen_vfx.values()
            if not (v["kind"] == "post_process" and v.get("file", "").startswith("assets/") and v["target"].lower() in post_cls_stems)
        ],
        key=lambda x: (x["kind"], x["class"]),
    )
    out["spawn_entities"] = sorted(spawn_ents_set)
    out["config_keys_count"] = config_keys
    return out


# ---------------------------------------------------------------------------
# Deep Per-Mob, Per-Goal Java <-> Rust AI Parity Engine (v8.5)
# ---------------------------------------------------------------------------

_JAVA_TO_RUST_GOAL_MAP: list[tuple[re.Pattern[str], tuple[str, ...]]] = [
    (re.compile(r"(?:^float|swim|findwater)", re.I), ("float", "randomswim", "smoothswimming", "swim")),
    (re.compile(r"(?:sitwhenordered|aisit|^sitgoal)", re.I), ("citadelsit", "sitwhenordered", "sitting", "ecadactionhold")),
    (re.compile(r"(?:melee|attackgoal|combatattack|enragedattack|actionmelee|chargemelee|flymelee|fishmelee)", re.I), ("meleeattack", "melee", "attack")),
    (re.compile(r"(?:tempt)", re.I), ("tempt", "wildtempt")),
    (re.compile(r"(?:followparent|rideparent)", re.I), ("followparent",)),
    (re.compile(r"(?:followowner|followfriend)", re.I), ("followowner", "follow_owner", "follow_friend")),
    (re.compile(r"(?:breed|mate)", re.I), ("breed", "mate")),
    (re.compile(r"(?:panic)", re.I), ("panic",)),
    (re.compile(r"(?:avoid|flee|goaway|hidefrom)", re.I), ("avoidentity", "flee", "avoid", "hide")),
    (re.compile(r"(?:stroll|wander|hopgoal|randomswim)", re.I), ("stroll", "randomswim", "wander")),
    (re.compile(r"(?:lookatplayer|listentoplayer|facerandom)", re.I), ("lookatplayer", "listening", "look_at")),
    (re.compile(r"(?:randomlookaround|lookaround)", re.I), ("randomlookaround",)),
    (re.compile(r"(?:hurtbytarget)", re.I), ("hurtbytarget", "adulthurtbytarget")),
    (re.compile(r"(?:ownerhurtby|friendhurtby)", re.I), ("ownerhurtby",)),
    (re.compile(r"(?:ownerhurttarget|friendhurttarget|protectowner)", re.I), ("ownerhurt", "protect_owner")),
    (re.compile(r"(?:nearestattackable|nearesttarget|nearestplayer|targetgoal|set\w*attacktarget)", re.I), ("nearesttarget", "target")),
    (re.compile(r"(?:leap|pounce|tackle)", re.I), ("leap", "tackle", "pounce")),
    (re.compile(r"(?:roar)", re.I), ("roar",)),
    (re.compile(r"(?:sonicboom)", re.I), ("sonic_boom", "sonicboom")),
    (re.compile(r"(?:emerging|emerge)", re.I), ("emerging", "emerge")),
    (re.compile(r"(?:sniff)", re.I), ("sniff",)),
    (re.compile(r"(?:scream)", re.I), ("scream",)),
    (re.compile(r"(?:drinklava)", re.I), ("drink_lava", "lava_charge", "lava")),
    (re.compile(r"(?:eatpile)", re.I), ("eat_pile", "food_block", "therimoss_food")),
    (re.compile(r"(?:landonglove|glove)", re.I), ("falconry", "glove")),
    (re.compile(r"(?:takeoff|fly|glide)", re.I), ("flying", "takeoff", "flight_move_controller", "fly")),
    (re.compile(r"(?:followpack|pack)", re.I), ("pack", "flock")),
    (re.compile(r"(?:ranged|shoot|spit)", re.I), ("ranged", "shoot", "projectile")),
    (re.compile(r"(?:sleep)", re.I), ("sleep",)),
    (re.compile(r"(?:beg)", re.I), ("beg",)),
    (re.compile(r"(?:breakdoor|opendoor)", re.I), ("door",)),
    (re.compile(r"(?:layegg)", re.I), ("layegg", "lay_egg", "crocodile_egg", "triops_eggs")),
]

_GOAL_STOPWORDS = {
    "goal", "ai", "entity", "animal", "tameable", "custom", "action", "mob", "set",
    "from", "to", "for", "the", "of", "in", "on", "at", "by", "with", "not", "and",
    "random", "target", "nearest", "attackable", "entities", "player", "baby",
}


def _extract_brace_block(text: str, open_brace_pos: int, max_chars: int = 8000) -> str:
    depth = 1
    pos = open_brace_pos + 1
    end_cap = min(len(text), pos + max_chars)
    while pos < end_cap and depth > 0:
        ch = text[pos]
        if ch == "{":
            depth += 1
        elif ch == "}":
            depth -= 1
        pos += 1
    return text[open_brace_pos + 1:pos - 1]


def extract_rust_mob_ai(rust_text: str) -> dict[str, dict[str, Any]]:
    """Parse per-mob Rust AI goal registrations (`g.add`/`t.add`) and mob-scoped AI logic blocks."""
    out: dict[str, dict[str, Any]] = {}
    if not rust_text:
        return out

    def _entry(key: str) -> dict[str, Any]:
        return out.setdefault(key, {"goals": [], "has_register": False, "has_ai_step": False, "scope_text": ""})

    # 1. Match arms like `"ec_ad:chorusoatl" => { ... }` or `Species::BaldEagle => { ... }`
    arm_re = re.compile(
        r'(?:"[a-z0-9_]+:([a-z0-9_]+)"|Species::([A-Z][A-Za-z0-9_]*))\s*=>\s*\{',
    )
    goal_call_re = re.compile(
        r"\b(?:g|t|goals|targets)\.add\s*\(\s*\d+\s*,\s*(?:[a-zA-Z0-9_:]+\()?(?:[a-z0-9_]+::)*([A-Z][A-Za-z0-9_]*)",
    )
    for m in arm_re.finditer(rust_text):
        mob_id = m.group(1) or _camel_to_snake(m.group(2))
        if not mob_id:
            continue
        blk = _extract_brace_block(rust_text, m.end() - 1)
        ent = _entry(mob_id)
        ent["scope_text"] += "\n" + blk.lower()
        found_g = goal_call_re.findall(blk)
        if found_g:
            ent["has_register"] = True
            ent["goals"].extend(found_g)
        if any(tok in blk for tok in ("events.push", "start_action", "m.extra", "m.ai.", "m.velocity")):
            ent["has_ai_step"] = True

    # 2. Also scan `if m.kind.id == "ns:mob"` or `if species == Species::Mob` blocks
    if_re = re.compile(r'(?:kind\.id\s*==\s*"[a-z0-9_]+:([a-z0-9_]+)"|species\s*==\s*Species::([A-Z][A-Za-z0-9_]*))[^{]{0,120}\{')
    for m in if_re.finditer(rust_text):
        mob_id = m.group(1) or _camel_to_snake(m.group(2))
        if not mob_id:
            continue
        blk = _extract_brace_block(rust_text, m.end() - 1, max_chars=4000)
        ent = _entry(mob_id)
        ent["scope_text"] += "\n" + blk.lower()
        if any(tok in blk for tok in ("m.extra", "start_action", "events.push", "set_malus", "m.ai.")):
            ent["has_ai_step"] = True

    for ent in out.values():
        ent["goals"] = sorted(set(ent["goals"]))
    return out


def enrich_mob_profiles_with_rust_ai(pillars: dict[str, Any], rust_text: str) -> dict[str, dict[str, Any]]:
    """Compute per-mob, per-goal Java <-> Rust AI parity and attach directly onto `pillars['mob_profiles']`."""
    mobs = pillars.get("mob_profiles") or {}
    if not mobs:
        return {}
    rust_ai = extract_rust_mob_ai(rust_text)
    rust_low = (rust_text or "").lower()

    for eid, prof in mobs.items():
        e_comp = eid.replace("_", "")
        rai = rust_ai.get(eid) or next((v for k, v in rust_ai.items() if k.replace("_", "") == e_comp), None)
        r_goals = (rai or {}).get("goals") or []
        r_goals_low = {g.lower(): g for g in r_goals}
        scope_low = (rai or {}).get("scope_text") or ""
        has_rust = bool(rai and (rai.get("has_register") or rai.get("has_ai_step") or r_goals))
        if not has_rust and (f":{eid}" in rust_low or f"species::{e_comp}" in rust_low.replace("_", "")):
            has_rust = True

        # Also collect global Rust helper functions mentioning this mob's distinctive stem (e.g. `therimoss`, `obsidi`, `eagle`)
        stem_tok = eid.split("_")[0]
        extra_scope = ""
        if has_rust and len(stem_tok) >= 4:
            for fm in re.finditer(rf"fn\s+[a-z0-9_]*{re.escape(stem_tok[:5])}[a-z0-9_]*\s*\([^{{]*\{{", rust_low):
                extra_scope += "\n" + _extract_brace_block(rust_low, fm.end() - 1, max_chars=2500)
        full_scope = scope_low + "\n" + extra_scope

        j_goals = prof.get("ai_goals") or []
        parity_rows: list[dict[str, Any]] = []
        ported_cnt = 0
        for jg in j_goals:
            matched_lbl = ""
            if has_rust:
                # 1. Semantic Java Goal -> Rust Goal / Behavior equivalence check
                for pat, rust_cands in _JAVA_TO_RUST_GOAL_MAP:
                    if pat.search(jg):
                        for rc in rust_cands:
                            if rc in r_goals_low:
                                matched_lbl = r_goals_low[rc]
                                break
                            if rc in full_scope:
                                matched_lbl = rc
                                break
                        if matched_lbl:
                            break
                # 2. Custom goal keyword check inside this mob's Rust scope
                if not matched_lbl:
                    snake_g = _camel_to_snake(jg)
                    mob_words = set(eid.split("_"))
                    kw_toks = [t for t in snake_g.split("_") if len(t) >= 4 and t not in _GOAL_STOPWORDS and t not in mob_words]
                    if kw_toks:
                        # Exact compound snake phrase or >=1 distinctive keyword in mob's own Rust scope
                        compound = "_".join(kw_toks)
                        if len(compound) >= 6 and (compound in full_scope or compound in rust_low):
                            matched_lbl = compound
                        elif any(kw in full_scope for kw in kw_toks):
                            matched_lbl = next(kw for kw in kw_toks if kw in full_scope)
            is_ok = bool(matched_lbl)
            if is_ok:
                ported_cnt += 1
            parity_rows.append({"goal": jg, "ported": is_ok, "match": matched_lbl})

        prof["rust_ai_goals"] = r_goals
        prof["has_rust_ai"] = has_rust
        prof["ai_parity"] = parity_rows
        prof["ai_ported_count"] = ported_cnt
        prof["ai_total_count"] = len(j_goals)
        prof["ai_pct"] = round(100.0 * ported_cnt / len(j_goals), 1) if j_goals else (100.0 if has_rust else 0.0)
    return mobs


_STUB_ARRAY_RE = re.compile(
    r"(?:pub(?:\([^)]*\))?\s+)?const\s+[A-Z0-9_]+:\s*\[&(?:static\s+)?str;\s*\d+\]\s*=\s*\[.*?\];",
    re.DOTALL,
)


def strip_rust_string_table_stubs(rust_text: str) -> str:
    """Strip static `&str` catalog/stub arrays (`const *_BEHAVIORS: [&str; N] = [...]`) so they never fake behavior parity."""
    return _STUB_ARRAY_RE.sub("", rust_text or "")


def audit_universal_pillars(
    mod_cfg: dict[str, Any],
    repo_root: Path,
    pillars: dict[str, Any],
    rust_text: str,
) -> tuple[list[dict[str, Any]], list[dict[str, Any]]]:
    """Compare all 9 extracted pillars against Horizon mod files & Rust code.

    Returns `(pillar_summary_rows, checks_to_append)`.
    """
    hdir_s = mod_cfg.get("horizon_mod_dir")
    hdir = (repo_root / hdir_s) if hdir_s else None
    h_assets_list, h_data_list = _collect_resource_files(hdir)
    h_assets_set = {r.lower() for r, _ in h_assets_list}
    h_data_set = {r.lower() for r, _ in h_data_list}
    rust_low = strip_rust_string_table_stubs(rust_text or "").lower()

    def _has_in_rust(token: str) -> bool:
        t = token.lower()
        t_snake = _camel_to_snake(token)
        t_clean = re.sub(r"^(?:am_|ad_|curios_|waystones_|relics_|artifacts_|carryon_)", "", t)
        cands = {t, t_snake, t_clean, t.replace("_", "")}
        return any(
            (len(c) >= 4 and c in rust_low)
            or (len(c) == 3 and (f'"{c}"' in rust_low or f':{c}"' in rust_low))
            or (len(c) == 2 and (f'"{c}"' in rust_low or f"{c}entity" in rust_low or f"{c}_block" in rust_low))
            for c in cands
        )

    def _count_matched_rust(items: list[str]) -> tuple[int, list[str]]:
        have = 0
        miss: list[str] = []
        for it in items:
            if _has_in_rust(it):
                have += 1
            else:
                miss.append(it)
        return have, miss

    def _count_matched_files(items: list[str], target_set: set[str], folder_hint: str = "") -> tuple[int, list[str]]:
        have = 0
        miss: list[str] = []
        for it in items:
            il = it.lower()
            stem = Path(il).stem
            found = any(
                (il in f or (folder_hint in f and (f.endswith(f"/{stem}.json") or f.endswith(f"/{stem}.png") or f.endswith(f"/{stem}.nbt") or f.endswith(f"/{stem}.ogg"))))
                for f in target_set
            )
            if found or _has_in_rust(stem):
                have += 1
            else:
                miss.append(it)
        return have, miss

    summary_rows: list[dict[str, Any]] = []
    checks: list[dict[str, Any]] = []

    def _add_pillar(
        pid: str,
        icon: str,
        title: str,
        have: int,
        total: int,
        missing: list[str],
        detail_bits: list[str],
        category: str,
        severity_if_missing: str = "warn",
    ) -> None:
        if total <= 0:
            return
        pct = round(100.0 * have / total, 1)
        status = "pass" if have >= total else (severity_if_missing if have == 0 or pct < 50 else "warn")
        summary_rows.append({
            "id": pid,
            "icon": icon,
            "title": title,
            "have": have,
            "total": total,
            "pct": pct,
            "status": status,
            "missing": missing[:15],
            "detail": " · ".join(detail_bits),
        })
        if status == "pass":
            checks.append({
                "id": f"pillar:{pid}",
                "category": category,
                "status": "pass",
                "title": f"[9-Pillar] {title}: {have}/{total} ({pct}%)",
                "java_val": f"{total} mục Java",
                "rust_val": f"{have}/{total} đã đối chiếu Horizon",
                "detail": " · ".join(detail_bits),
                "suggestion": "",
            })
        else:
            checks.append({
                "id": f"pillar:{pid}",
                "category": category,
                "status": status,
                "title": f"[9-Pillar] {title}: mới có {have}/{total} ({pct}%)",
                "java_val": f"{total} mục ({' · '.join(detail_bits)})",
                "rust_val": f"Còn thiếu {len(missing)} mục",
                "detail": "Thiếu: " + ", ".join(missing[:14]) + (f" ... (+{len(missing)-14})" if len(missing) > 14 else ""),
                "suggestion": f"Mở tab 🧠 Logic & Code hoặc bấm 🤖 Gửi AI sửa để port nhóm {title}.",
            })

    # Pillar 1: 3D Armor, Weapons, Attachables, Player Anims & Render Layers
    p1_items = (
        [f"armor:{x}" for x in pillars["armor_models"]]
        + [f"attachable:{x}" for x in pillars["attachables"]]
        + [f"layer:{x}" for x in pillars["render_layers"]]
    )
    if p1_items:
        h_arm, m_arm = _count_matched_rust(pillars["armor_models"])
        h_att, m_att = _count_matched_files(pillars["attachables"], h_assets_set, "/attachable/")
        h_lay, m_lay = _count_matched_rust(pillars["render_layers"])
        h1 = h_arm + h_att + h_lay
        m1 = [f"Armor:{x}" for x in m_arm] + [f"Attach:{x}" for x in m_att] + [f"Layer:{x}" for x in m_lay]
        bits = []
        if pillars["armor_models"]: bits.append(f"{len(pillars['armor_models'])} Giáp 3D")
        if pillars["attachables"]: bits.append(f"{len(pillars['attachables'])} Attachable")
        if pillars["player_anims"]: bits.append(f"{len(pillars['player_anims'])} Player Anim")
        if pillars["render_layers"]: bits.append(f"{len(pillars['render_layers'])} RenderLayer")
        _add_pillar("gear_layers", "🛡️", "Giáp 3D, Attachable & Render Layers", h1, len(p1_items), m1, bits, "render_bones", "warn")

    # Pillar 2: Worldgen, Structures, Natural Spawns & POI
    wb_list = pillars.get("worldgen_biomes") or []
    p2_total = len(wb_list) + len(pillars["biome_modifiers"]) + len(pillars["worldgen_structures"]) + len(pillars["worldgen_features"]) + len(pillars["poi_types"])
    if p2_total:
        h_wb, m_wb = _count_matched_files(wb_list, h_data_set, "biome")
        h_bm, m_bm = _count_matched_files(pillars["biome_modifiers"], h_data_set, "biome_modifier")
        h_st, m_st = _count_matched_files(pillars["worldgen_structures"], h_data_set, "structure")
        h_ft, m_ft = _count_matched_files(pillars["worldgen_features"], h_data_set, "worldgen")
        h_poi, m_poi = _count_matched_rust(pillars["poi_types"])
        bits = []
        if wb_list: bits.append(f"{len(wb_list)} Biome")
        if pillars["biome_modifiers"]: bits.append(f"{len(pillars['biome_modifiers'])} BiomeSpawn ({len(pillars['spawn_entities'])} mob)")
        elif pillars["spawn_entities"]: bits.append(f"{len(pillars['spawn_entities'])} SpawnMob")
        if pillars["worldgen_structures"]: bits.append(f"{len(pillars['worldgen_structures'])} Structure")
        if pillars["worldgen_features"]: bits.append(f"{len(pillars['worldgen_features'])} Feature")
        if pillars["poi_types"]: bits.append(f"{len(pillars['poi_types'])} POI")
        _add_pillar("worldgen_spawns", "🌍", "Worldgen, Công trình & Spawn tự nhiên", h_wb + h_bm + h_st + h_ft + h_poi, p2_total, m_wb + m_bm + m_st + m_ft + m_poi, bits, "data_refs", "warn")

    # Pillar 3: Loot Modifiers, Chest/Equipment Injects, Custom Recipes & Trades
    p3_total = len(pillars["loot_modifiers"]) + len(pillars["chest_inject_loots"]) + len(pillars["custom_recipes"]) + len(pillars["recipe_serializers"]) + len(pillars["trades"])
    if p3_total:
        h_lm, m_lm = _count_matched_files(pillars["loot_modifiers"], h_data_set, "loot_modifier")
        h_ci, m_ci = _count_matched_files(pillars["chest_inject_loots"], h_data_set, "loot_table")
        h_cr, m_cr = _count_matched_files([x.split(":")[-1] for x in pillars["custom_recipes"]], h_data_set, "recipe")
        h_rs, m_rs = _count_matched_rust(pillars["recipe_serializers"])
        h_tr, m_tr = _count_matched_files(pillars["trades"], h_data_set, "trade")
        bits = []
        if pillars["loot_modifiers"]: bits.append(f"{len(pillars['loot_modifiers'])} LootModifier")
        if pillars["chest_inject_loots"]: bits.append(f"{len(pillars['chest_inject_loots'])} Chest/Inject Loot")
        if pillars["custom_recipes"] or pillars["recipe_serializers"]:
            bits.append(f"{len(pillars['custom_recipes']) + len(pillars['recipe_serializers'])} Custom Recipe")
        if pillars["trades"]: bits.append(f"{len(pillars['trades'])} Giao dịch Trade")
        _add_pillar("loot_recipes", "🎁", "Loot Modifiers, Rương & Giao dịch", h_lm + h_ci + h_cr + h_rs + h_tr, p3_total, m_lm + m_ci + m_cr + m_rs + m_tr, bits, "data_refs", "warn")

    # Pillar 4: Enchantments, Potions, Damage Types, Paintings, Banners, Discs & Advancements
    p4_total = (
        len(pillars["enchantments"]) + len(pillars["potions"]) + len(pillars["damage_types"])
        + len(pillars["paintings"]) + len(pillars["banner_patterns"]) + len(pillars["music_discs"])
        + len(pillars["advancements"])
    )
    if p4_total:
        h_en, m_en = _count_matched_rust(pillars["enchantments"])
        h_po, m_po = _count_matched_rust(pillars["potions"])
        h_dt, m_dt = _count_matched_files(pillars["damage_types"], h_data_set, "damage_type")
        h_pa, m_pa = _count_matched_files(pillars["paintings"], h_assets_set, "painting")
        h_ba, m_ba = _count_matched_files(pillars["banner_patterns"], h_data_set, "banner_pattern")
        h_md, m_md = _count_matched_files(pillars["music_discs"], h_assets_set, "music_disc")
        h_ad, m_ad = _count_matched_files(pillars["advancements"], h_data_set, "advancement")
        bits = []
        if pillars["enchantments"]: bits.append(f"{len(pillars['enchantments'])} Enchantment")
        if pillars["potions"]: bits.append(f"{len(pillars['potions'])} Potion")
        if pillars["damage_types"]: bits.append(f"{len(pillars['damage_types'])} DamageType")
        if pillars["paintings"]: bits.append(f"{len(pillars['paintings'])} Tranh")
        if pillars["banner_patterns"]: bits.append(f"{len(pillars['banner_patterns'])} Cờ")
        if pillars["music_discs"]: bits.append(f"{len(pillars['music_discs'])} Đĩa nhạc")
        if pillars["advancements"]: bits.append(f"{len(pillars['advancements'])} Thành tựu")
        _add_pillar(
            "registry_extras", "✨", "Phù phép, Thuốc, Thành tựu & Mở rộng",
            h_en + h_po + h_dt + h_pa + h_ba + h_md + h_ad, p4_total,
            m_en + m_po + m_dt + m_pa + m_ba + m_md + m_ad, bits, "data_refs", "warn",
        )

    # Pillar 5: Block Entities, Menus, Shaders & HUD
    p5_total = len(pillars["block_entities"]) + len(pillars["menus"]) + len(pillars["shaders"]) + len(pillars["hud_textures"])
    if p5_total:
        h_be, m_be = _count_matched_rust(pillars["block_entities"])
        h_mn, m_mn = _count_matched_rust(pillars["menus"])
        h_sh, m_sh = _count_matched_files(pillars["shaders"], h_assets_set, "shaders")
        h_hu, m_hu = _count_matched_files(pillars["hud_textures"], h_assets_set, "hud")
        bits = []
        if pillars["block_entities"]: bits.append(f"{len(pillars['block_entities'])} BlockEntity")
        if pillars["menus"]: bits.append(f"{len(pillars['menus'])} Menu")
        if pillars["shaders"]: bits.append(f"{len(pillars['shaders'])} Shader")
        if pillars["hud_textures"]: bits.append(f"{len(pillars['hud_textures'])} HUD")
        _add_pillar("block_entities_ui", "🏭", "BlockEntity, Menu, Shader & HUD", h_be + h_mn + h_sh + h_hu, p5_total, m_be + m_mn + m_sh + m_hu, bits, "blocks", "warn")

    # Pillar 6: Abilities, Data Components, Attachments, Attributes & Curios Slots
    slot_ids = sorted(pillars["curios_slots"].keys())
    p6_total = len(slot_ids) + len(pillars["abilities"]) + len(pillars["data_components"]) + len(pillars["attachments"]) + len(pillars["attributes"])
    if p6_total:
        h_sl, m_sl = _count_matched_files(slot_ids, h_data_set, "curios")
        h_ab, m_ab = _count_matched_rust(pillars["abilities"])
        h_dc, m_dc = _count_matched_rust(pillars["data_components"])
        h_at, m_at = _count_matched_rust(pillars["attachments"])
        h_ar, m_ar = _count_matched_rust(pillars["attributes"])
        bits = []
        if slot_ids: bits.append(f"{len(slot_ids)} Curios Slot")
        if pillars["abilities"]: bits.append(f"{len(pillars['abilities'])} Ability")
        if pillars["synergies"]: bits.append(f"{len(pillars['synergies'])} Synergy")
        if pillars["data_components"]: bits.append(f"{len(pillars['data_components'])} DataComponent")
        if pillars["attachments"]: bits.append(f"{len(pillars['attachments'])} Attachment")
        if pillars["attributes"]: bits.append(f"{len(pillars['attributes'])} Attribute")
        _add_pillar("abilities_slots", "💍", "Kỹ năng (Abilities), Slot & Components", h_sl + h_ab + h_dc + h_at + h_ar, p6_total, m_sl + m_ab + m_dc + m_at + m_ar, bits, "behaviors", "warn")

    # Pillar 7: Network Packets, Keybinds, Commands, Configs & Pickup Rules
    p7_total = len(pillars["network_packets"]) + len(pillars["keybinds"]) + len(pillars["commands"]) + len(pillars["config_classes"])
    if p7_total:
        h_np, m_np = _count_matched_rust(pillars["network_packets"])
        h_kb, m_kb = _count_matched_rust(pillars["keybinds"])
        h_cm, m_cm = _count_matched_rust(pillars["commands"])
        h_cf, m_cf = _count_matched_rust(pillars["config_classes"])
        bits = []
        if pillars["network_packets"]: bits.append(f"{len(pillars['network_packets'])} Packet mạng")
        if pillars["keybinds"]: bits.append(f"{len(pillars['keybinds'])} Phím tắt")
        if pillars["commands"]: bits.append(f"{len(pillars['commands'])} Lệnh /cmd")
        if pillars["config_classes"]: bits.append(f"{len(pillars['config_classes'])} Config ({pillars['config_keys_count']} biến)")
        _add_pillar("systems_io", "📡", "Mạng, Phím tắt, Lệnh & Config", h_np + h_kb + h_cm + h_cf, p7_total, m_np + m_kb + m_cm + m_cf, bits, "behaviors", "warn")

    # Pillar 8: Multi-Format Guidebooks & Cross-Namespace Assets
        _cna = [x for x in pillars["cross_namespace_assets"] if "/" in x and "'" not in x]
        p8_total = len(pillars["book_entries"]) + len(_cna) + len(pillars["custom_assets_extra"])
        if p8_total:
            h_bk, m_bk = _count_matched_files(pillars["book_entries"], h_assets_set, "book")
            h_cn, m_cn = _count_matched_files(_cna, h_assets_set, "")
            h_ex, m_ex = _count_matched_files(pillars["custom_assets_extra"], h_assets_set, "")
            bits = []
            if pillars["book_entries"]: bits.append(f"{len(pillars['book_entries'])} Trang sách")
            if _cna: bits.append(f"{len(_cna)} Cross-NS Asset")
            if pillars["custom_assets_extra"]: bits.append(f"{len(pillars['custom_assets_extra'])} Custom Asset")
            _add_pillar("books_cross", "📖", "Sách hướng dẫn & Asset đặc thù", h_bk + h_cn + h_ex, p8_total, m_bk + m_cn + m_ex, bits, "files", "warn")

    # Pillar 9: Deep Per-Mob Entity Profiles
    mobs = pillars.get("mob_profiles") or {}
    if mobs:
        mob_ids = sorted(mobs.keys())
        h_m, m_m = _count_matched_rust(mob_ids)
        tot_goals = sum(p.get("ai_goal_count", 0) for p in mobs.values())
        tot_layers = sum(len(p.get("render_layers") or []) for p in mobs.values())
        tot_mp = sum(1 for p in mobs.values() if p.get("multipart"))
        bits = [f"{len(mob_ids)} Mob", f"{tot_goals} AI Goals", f"{tot_layers} RenderLayers"]
        if tot_mp:
            bits.append(f"{tot_mp} Multipart")
        _add_pillar("mob_profiles", "🧬", "Hồ sơ chi tiết Mob (AI/Food/Sound/Layers)", h_m, len(mob_ids), m_m, bits, "entities", "warn")

    # Pillar 10: Mixin Injection Map, Event Hooks & Vanilla Hooks (Brewing/Dispenser/Trades/CreativeTab)
    mix_list = pillars.get("mixin_map") or []
    ev_list = pillars.get("event_handlers") or []
    vh_list = pillars.get("vanilla_hooks") or []
    # Deduplicate event handlers by (class, event) so huge mods stay concise
    ev_unique = sorted({f"{e['event']}@{e['class']}" for e in ev_list})
    p10_total = len(mix_list) + len(ev_unique) + len(vh_list)
    if p10_total:
        h_mx = 0
        m_mx: list[str] = []
        for mx in mix_list:
            tgts = mx.get("targets") or []
            hks = mx.get("hooks") or []
            lbl = f"{mx['mixin']}→{','.join(tgts[:1])}" + (f"#{hks[0]}" if hks else "")
            if any(_has_in_rust(tok) for tok in [mx["mixin"], *hks]):
                h_mx += 1
            else:
                m_mx.append(lbl)
        h_ev, m_ev = _count_matched_rust([e.split("@", 1)[1] for e in ev_unique])
        m_ev_lbl = [e for e in ev_unique if not _has_in_rust(e.split("@", 1)[1])]
        h_vh, m_vh = _count_matched_rust([v.split(":", 1)[-1] for v in vh_list])
        m_vh_lbl = [v for v in vh_list if not _has_in_rust(v.split(":", 1)[-1])]
        bits = []
        if mix_list: bits.append(f"{len(mix_list)} Mixin")
        if ev_unique: bits.append(f"{len(ev_unique)} Event Hook")
        if vh_list: bits.append(f"{len(vh_list)} Vanilla Hook")
        _add_pillar("hooks_mixins", "⚡", "Mixin Vanilla, Event Hooks & Tương tác", h_mx + h_ev + h_vh, p10_total, m_mx + m_ev_lbl + m_vh_lbl, bits, "mixins", "warn")

    # Pillar 11: JEI / REI / EMI Recipe Categories, Mod Plugins & Tooltip Extensions
    jc_list = pillars.get("jei_categories") or []
    mp_list = pillars.get("mod_plugins") or []
    th_list = pillars.get("tooltip_hooks") or []
    p11_total = len(jc_list) + len(mp_list) + len(th_list)
    if p11_total:
        h_jc, m_jc = _count_matched_rust(jc_list)
        h_mp, m_mp = _count_matched_rust(mp_list)
        h_th, m_th = _count_matched_rust(th_list)
        bits = []
        if jc_list: bits.append(f"{len(jc_list)} RecipeCategory")
        if mp_list: bits.append(f"{len(mp_list)} Plugin JEI/EMI/REI")
        if th_list: bits.append(f"{len(th_list)} Tooltip Hook")
        _add_pillar("plugins_tooltips", "🔌", "JEI / Plugin tích hợp & Tooltip", h_jc + h_mp + h_th, p11_total, m_jc + m_mp + m_th, bits, "behaviors", "warn")

    # Pillar 12: Tags, Data Maps, Curios Entities & Special Data
    dt_list = pillars.get("data_tags") or []
    dm_list = pillars.get("data_maps") or []
    ce_list = pillars.get("curios_entities") or []
    sd_list = pillars.get("special_data") or []
    p12_total = len(dt_list) + len(dm_list) + len(ce_list) + len(sd_list)
    if p12_total:
        h_dt, m_dt = _count_matched_files(dt_list, h_data_set, "tags")
        h_dm, m_dm = _count_matched_files(dm_list, h_data_set, "data_maps")
        h_ce, m_ce = _count_matched_files(ce_list, h_data_set, "curios")
        h_sd, m_sd = _count_matched_files(sd_list, h_data_set, "")
        bits = []
        if dt_list: bits.append(f"{len(dt_list)} Tag JSON")
        if dm_list: bits.append(f"{len(dm_list)} DataMap")
        if ce_list: bits.append(f"{len(ce_list)} Curios Entity")
        if sd_list: bits.append(f"{len(sd_list)} Special Data")
        _add_pillar("tags_datamaps", "🏷️", "Tags, Data Maps & Dữ liệu mở rộng", h_dt + h_dm + h_ce + h_sd, p12_total, m_dt + m_dm + m_ce + m_sd, bits, "data_refs", "warn")

    # Pillar 13: Deep Per-Mob, Per-Goal AI Parity (Java Goals/Brain <-> Rust `register_goals`/`ai_step`)
    mobs_ai = enrich_mob_profiles_with_rust_ai(pillars, rust_text)
    ai_mobs_with_goals = [(eid, p) for eid, p in sorted(mobs_ai.items()) if (p.get("ai_total_count") or 0) > 0]
    if ai_mobs_with_goals:
        tot_j_goals = sum(p["ai_total_count"] for _, p in ai_mobs_with_goals)
        tot_r_goals = sum(p["ai_ported_count"] for _, p in ai_mobs_with_goals)
        ported_mobs_ai = [(eid, p) for eid, p in ai_mobs_with_goals if p.get("has_rust_ai")]
        miss_ai_labels: list[str] = []
        for eid, p in ported_mobs_ai:
            miss_g = [row["goal"] for row in (p.get("ai_parity") or []) if not row["ported"]]
            if miss_g:
                miss_ai_labels.append(f"{eid}: {', '.join(miss_g[:3])}" + (f" (+{len(miss_g)-3})" if len(miss_g) > 3 else ""))
                if len(miss_g) >= 2:
                    checks.append({
                        "id": f"ai:goals:{eid}",
                        "category": "behaviors",
                        "status": "warn",
                        "title": f"[AI Parity] Mob `{eid}`: đã khớp {p['ai_ported_count']}/{p['ai_total_count']} AI Goals ({p['ai_pct']}%)",
                        "java_val": f"{p['ai_total_count']} Java AI Goals ({', '.join(p['ai_goals'][:5])})",
                        "rust_val": f"Thiếu {len(miss_g)} Goal: {', '.join(miss_g[:5])}",
                        "detail": "Rust Goals hiện có: " + (", ".join(p.get("rust_ai_goals") or []) or "(chỉ có ai_step/logic riêng)"),
                        "suggestion": f"Mở `🔎 Hồ sơ` của `{eid}` và bấm `🤖 Copy AI Parity Brief` để port nốt các AI Goal còn thiếu!",
                    })
        for eid, p in ai_mobs_with_goals:
            if not p.get("has_rust_ai") and len(miss_ai_labels) < 15:
                miss_ai_labels.append(f"{eid} (0/{p['ai_total_count']})")
        bits = [
            f"{len(ported_mobs_ai)}/{len(ai_mobs_with_goals)} Mob có AI Rust",
            f"{tot_r_goals}/{tot_j_goals} AI Goals khớp",
        ]
        _add_pillar("mob_ai_parity", "🤖", "Đối chiếu AI Goals chi tiết (Java ↔ Rust)", tot_r_goals, tot_j_goals, miss_ai_labels, bits, "behaviors", "warn")

    # Pillar 14: Shaders, Post-Process Passes, Dynamic/Colored Lights, Bloom, Shockwaves & Client VFX
    vfx_list = pillars.get("shader_vfx") or []
    if vfx_list:
        h_vfx, m_vfx, vfx_extra_chks = _verify_shader_vfx_in_rust(vfx_list, rust_text, h_assets_set)
        kind_counts: dict[str, int] = {}
        for vx in vfx_list:
            kind_counts[vx["kind"]] = kind_counts.get(vx["kind"], 0) + 1
        kind_short = {
            "colored_light": "ColoredLight",
            "shockwave": "Shockwave",
            "bloom_pass": "BloomPass",
            "dynamic_glow": "DynamicGlow",
            "post_process": "PostChain",
            "custom_shader": "Shader/RenderType",
            "fog_sky": "Fog/Sky",
            "camera_shake": "CameraShake",
        }
        v_bits = [f"{cnt} {kind_short.get(k, k)}" for k, cnt in sorted(kind_counts.items())]
        _add_pillar("shader_vfx", "✨", "Shader, Post-Process, Ánh sáng động & VFX", h_vfx, len(vfx_list), m_vfx, v_bits, "shaders", "warn")
        checks.extend(vfx_extra_chks)

    # Pillar 14b: Attachable 1P/3P Hold Transform Parity (`AttachableSpec` vs `.astemirmodel` hold clips)
    att_list = pillars.get("attachables") or []
    if att_list and "AttachableSpec" in rust_text:
        bad_att: list[str] = []
        for m_att in re.finditer(r"AttachableSpec\s*\{([\s\S]{120,2200}?)\n\s*\}", rust_text):
            blk = m_att.group(1)
            m_id = re.search(r'id:\s*"([^"]+)"', blk)
            aid = m_id.group(1) if m_id else "?"
            if "fp_rotation: [0.0, 90.0, 0.0]" in blk:
                bad_att.append(f"{aid} (fp_rotation=[0,90,0] xoay ngang 90° so với hold_first_person)")
            elif "tp_rotation: [90.0, 0.0, 0.0]" in blk:
                bad_att.append(f"{aid} (tp_rotation=[90,0,0] triệt tiêu/lệch hold_third_person)")
        if bad_att:
            checks.append({
                "id": "vfx:attachable_pose",
                "category": "render_bones",
                "status": "warn",
                "title": f"[Attachable Pose] Lệch góc cầm 1P/3P ở {len(bad_att)} vũ khí 3D",
                "java_val": "AstemirModel `hold_first_person` / `hold_third_person` tự định hướng sẵn",
                "rust_val": f"{len(bad_att)} AttachableSpec dùng góc xoay giữ chỗ `[0,90,0]` / `[90,0,0]`",
                "detail": "; ".join(bad_att[:6]),
                "suggestion": "Chỉnh `fp_rotation` / `tp_rotation` trong `crates/horizon-client/src/mobs/citadel/astemir.rs` khớp với bone `hold_first_person` / `hold_third_person` của `.astemirmodel`.",
            })

    # Pillar 15: Live Runtime Wiring Audits (3D Wearables, Entity Model Dispatch, GUI Sprite Paths, Scroll/Click UI)
    _ns_list = [ns.lower() for ns in (mod_cfg.get("namespaces") or []) if ns]
    _rust_non_test = rust_text.split("#[cfg(test)]", 1)[0] if "#[cfg(test)]" in rust_text else rust_text

    # 15a. 3D Curios / Wearables wired into live player renderer (`register_curio_wearable` + `set_equipped_curios`)
    _has_wearables = bool(
        hdir and hdir.is_dir() and any(
            ns in ("artifacts", "relics", "ramcompat", "curios")
            for ns in _ns_list
        )
    )
    if _has_wearables:
        _missing_wire: list[str] = []
        if any(ns in ("artifacts", "relics", "ramcompat") for ns in _ns_list):
            if "register_curio_wearable(" not in _rust_non_test:
                _missing_wire.append("register_curio_wearable(...) chưa được gọi trong runtime Rust -> mặc lên người không hiện model 3D!")
        if "curios" in _ns_list or "builtin_curios.rs" in rust_text or "CuriosState" in _rust_non_test:
            if "set_equipped_curios(" not in _rust_non_test:
                _missing_wire.append("set_equipped_curios(0, ...) chưa đồng bộ slot Curios vào player renderer!")
        if _missing_wire:
            checks.append({
                "id": "runtime:wearable_3d_wire",
                "category": "render_bones",
                "status": "fail",
                "title": "[Runtime 3D] Thiếu nối model phụ kiện 3D (Curios/Artifacts/Relics) vào Player Renderer",
                "java_val": "CuriosRendererRegistry / register_curio_wearable + set_equipped_curios",
                "rust_val": f"Thiếu {len(_missing_wire)} kết nối runtime trong game",
                "detail": " | ".join(_missing_wire),
                "suggestion": "Đăng ký `CurioWearableDef` qua `horizon_client::mobs::render::register_curio_wearable` khi khởi tạo mod và đồng bộ `self.curios.slots` qua `set_equipped_curios(0, ...)`.",
            })

    # 15b. GUI Atlas Sprite Path Verification (`atlas.sprites.get("<ns>:<path>")` -> `textures/gui/sprites/<path>.png`)
    if hdir and hdir.is_dir() and _ns_list:
        _missing_gui_sprites: list[str] = []
        _sprite_refs: set[str] = set()
        for _m_sp in re.finditer(r'(?:atlas\.sprites\.get\(|sprite_key\s*\([^)]*\)[^{]*\{[^}]*|=>\s*)"([a-z0-9_]+:[a-z0-9_./]+)"', _rust_non_test):
            _ref = _m_sp.group(1)
            _rns, _rpath = _ref.split(":", 1)
            if _rns in _ns_list and ("slot/" in _rpath or "gui/" in _rpath):
                _sprite_refs.add(_ref)
        # Also match `Self::... => "curios:slot/..."` arms
        for _m_sp in re.finditer(r'"([a-z0-9_]+:slot/[a-z0-9_]+)"', _rust_non_test):
            _ref = _m_sp.group(1)
            if _ref.split(":", 1)[0] in _ns_list:
                _sprite_refs.add(_ref)
        for _ref in sorted(_sprite_refs):
            _rns, _rpath = _ref.split(":", 1)
            # `HudAtlas` (`crates/horizon-client-render/src/hud.rs:1977`) packs ALL PNGs under
            # `assets/<ns>/textures/gui/**` as `<ns>:<relative_without_png>` (including both
            # `textures/gui/...` and `textures/gui/sprites/...`), NOT `textures/slot/...`!
            _exact_sp = hdir / "assets" / _rns / "textures" / f"{_rpath}.png"
            if not _rpath.startswith("gui/"):
                _in_sprites = hdir / "assets" / _rns / "textures" / "gui" / "sprites" / f"{_rpath}.png"
                _hint = f" (HudAtlas chỉ nạp `textures/gui/**`; hãy dùng `{_rns}:gui/sprites/{_rpath}`)" if _in_sprites.is_file() else " (HudAtlas chỉ nạp `textures/gui/**`)"
                _missing_gui_sprites.append(f"{_ref}{_hint}")
            elif not _exact_sp.is_file():
                _rpath_clean = _rpath[len("gui/sprites/"):] if _rpath.startswith("gui/sprites/") else _rpath
                _alt_sp = hdir / "assets" / _rns / "textures" / "gui" / "sprites" / f"{_rpath_clean}.png"
                _hint = f" (file đang ở `textures/gui/sprites/{_rpath_clean}.png` -> đổi key sang `{_rns}:gui/sprites/{_rpath_clean}`)" if _alt_sp.is_file() else ""
                _missing_gui_sprites.append(f"{_ref}{_hint}")
        if _missing_gui_sprites:
            checks.append({
                "id": "runtime:gui_sprite_paths",
                "category": "assets",
                "status": "fail",
                "title": f"[Runtime GUI] Thiếu {len(_missing_gui_sprites)} sprite trong `textures/gui/sprites/` -> UI fallback về chữ",
                "java_val": f"{len(_sprite_refs)} sprite GUI được Rust tham chiếu",
                "rust_val": f"Thiếu {len(_missing_gui_sprites)} file trong `textures/gui/sprites/`",
                "detail": "; ".join(_missing_gui_sprites[:6]),
                "suggestion": "Copy/chuyển các icon slot từ `textures/slot/*.png` sang `textures/gui/sprites/slot/*.png` (hoặc load `textures/slot/` vào `gui.atlas.sprites`) để game hiện đúng icon thay vì chữ cái.",
            })

    # 15c. Scroll / Drag / Equip UI Input Sanity (`dragging_scrollbar` & `scroll_row`)
    if "dragging_scrollbar" in _rust_non_test and "curios_drag_scrollbar" in _rust_non_test:
        _ui_issues: list[str] = []
        # Check if `curios_drag_scrollbar` checks actual mouse button down state or relies solely on release event
        _m_drag = re.search(r"fn\s+curios_drag_scrollbar\s*\([^)]*\)\s*\{([\s\S]{0,900}?)\n\s*\}", _rust_non_test)
        if _m_drag:
            _drag_body = _m_drag.group(1)
            if "self.dragging" not in _drag_body and "mouse_buttons" not in _drag_body and "left_down" not in _drag_body and "is_mouse_down" not in _drag_body:
                _ui_issues.append("`curios_drag_scrollbar()` không kiểm tra nút chuột trái đang giữ -> dễ kẹt `dragging_scrollbar = true` làm trượt nhảy liên tục khi rê chuột")
        if "set_curios_scroll_from_y" in _rust_non_test and "wheel_delta" not in _rust_non_test and "delta_y.abs()" not in _rust_non_test:
            # Check if `try_scroll_curios` clamps/snaps cleanly without raw noisy delta
            pass
        if _ui_issues:
            checks.append({
                "id": "runtime:ui_scroll_input",
                "category": "behaviors",
                "status": "fail",
                "title": "[Runtime UI] Lỗi kẹt thanh trượt / thao tác gắn đồ Curios",
                "java_val": "Thanh trượt chỉ cuộn khi giữ chuột trái trên track & thả ra phải dừng ngay",
                "rust_val": f"Phát hiện {len(_ui_issues)} nguy cơ kẹt/giật scroll UI",
                "detail": " | ".join(_ui_issues),
                "suggestion": "Kiểm tra trạng thái nút chuột trái thực tế trong `curios_drag_scrollbar()`, chỉ kéo thanh trượt khi click đúng vùng thumb/track và hỗ trợ click-đổi/gắn đồ mượt.",
            })

    # 15d. Spawn Egg & Entity Model Runtime Dispatch Check (`zombie` fallback / missing egg PNG)
    if hdir and hdir.is_dir() and _ns_list:
        _egg_issues: list[str] = []
        _ent_issues: list[str] = []
        for _ns in _ns_list:
            _et_dir = hdir / "data" / _ns / "horizon" / "entity_type"
            if _et_dir.is_dir():
                for _ef in sorted(_et_dir.glob("*.json")):
                    _eid = _ef.stem
                    _egg_png = hdir / "assets" / _ns / "textures" / "item" / f"{_eid}_spawn_egg.png"
                    _egg_item = hdir / "assets" / _ns / "items" / f"{_eid}_spawn_egg.json"
                    _egg_model = hdir / "assets" / _ns / "models" / "item" / f"{_eid}_spawn_egg.json"
                    _egg_model_txt = _egg_model.read_text(encoding="utf-8", errors="ignore") if _egg_model.is_file() else ""
                    _uses_tpl = "template_spawn_egg" in _egg_model_txt or '"elements"' in _egg_model_txt
                    if _egg_item.is_file() and not _uses_tpl and not _egg_png.is_file():
                        _ent_issues.append(f"{_ns}:{_eid}_spawn_egg thiếu texture PNG")
                    try:
                        _ej = json.loads(_ef.read_text(encoding="utf-8", errors="ignore"))
                    except Exception:
                        _ej = {}
                    if _ej.get("template") == "minecraft:zombie":
                        _prof = (pillars.get("mob_profiles") or {}).get(_eid)
                        if _prof and (_prof.get("render_layers") or _eid == "mimic"):
                            if f'"{_ns}:{_eid}"' not in _rust_non_test:
                                _ent_issues.append(f"{_ns}:{_eid} dùng template zombie nhưng chưa dispatch model trong Rust")
        if _ent_issues:
            checks.append({
                "id": "runtime:entity_model_wire",
                "category": "render_bones",
                "status": "warn",
                "title": f"[Runtime Entity] Kiểm tra model/trứng cho {len(_ent_issues)} thực thể",
                "java_val": "Entity dùng model & spawn egg riêng",
                "rust_val": f"Phát hiện {len(_ent_issues)} vấn đề",
                "detail": "; ".join(_ent_issues[:6]),
                "suggestion": "Đảm bảo entity dispatch trong `citadel::body`/`citadel::model` trả về đúng model + texture và `_spawn_egg.png` khớp Modded Omelet.",
            })

    # 15e. Content Fence & Horizon TOML/JSON Schema Audit (prevents "mod content not loaded")
    if hdir and hdir.is_dir():
        _fence_issues: list[str] = []
        _toml_p = hdir / "horizon-mod.toml"
        if _toml_p.is_file():
            _toml_txt = _toml_p.read_text(encoding="utf-8", errors="ignore")
            _m_id = re.search(r'^\s*id\s*=\s*"([^"]+)"', _toml_txt, re.M)
            _m_ns = re.search(r'^\s*namespaces\s*=\s*\[([^\]]*)\]', _toml_txt, re.M)
            if _m_id and _m_ns:
                _mid_s = _m_id.group(1)
                if f'"{_mid_s}"' in _m_ns.group(1):
                    _fence_issues.append(f"horizon-mod.toml: namespace `{_mid_s}` bị khai báo trùng trong `namespaces`")
        _assets_dir = hdir / "assets"
        if _assets_dir.is_dir():
            for _af in _assets_dir.iterdir():
                if _af.is_file():
                    _fence_issues.append(f"assets/{_af.name}: file nằm ngoài `assets/<namespace>/` (lỗi not a plain assets/ path)")
            for _af in _assets_dir.rglob("*"):
                if _af.is_file() and "'" in _af.name:
                    _fence_issues.append(f"{_af.relative_to(hdir).as_posix()}: chứa dấu `'` bị content fence chặn")
        for _ns in _ns_list:
            _hb = hdir / "data" / _ns / "horizon" / "block"
            if _hb.is_dir():
                for _bf in _hb.glob("*.json"):
                    try:
                        _bj = json.loads(_bf.read_text(encoding="utf-8", errors="ignore"))
                    except Exception:
                        continue
                    if "destroy_time" in _bj:
                        _fence_issues.append(f"{_bf.name}: `destroy_time` sai schema (dùng `properties.hardness`)")
                    if isinstance(_bj.get("properties"), dict) and "class" in _bj["properties"]:
                        _fence_issues.append(f"{_bf.name}: `properties.class` không hợp lệ")
            _hi = hdir / "data" / _ns / "horizon" / "item"
            if _hi.is_dir():
                for _itf in _hi.glob("*.json"):
                    try:
                        _ij = json.loads(_itf.read_text(encoding="utf-8", errors="ignore"))
                    except Exception:
                        continue
                    if isinstance(_ij.get("components"), dict) and "minecraft:max_stack_size" in _ij["components"]:
                        _fence_issues.append(f"{_itf.name}: `minecraft:max_stack_size` phải đặt ở top-level `max_stack_size`")
            _he = hdir / "data" / _ns / "horizon" / "entity_type"
            if _he.is_dir():
                for _ef in _he.glob("*.json"):
                    try:
                        _ej = json.loads(_ef.read_text(encoding="utf-8", errors="ignore"))
                    except Exception:
                        continue
                    if _ej.get("template") == "minecraft:snowball" and "item" not in _ej:
                        _fence_issues.append(f"{_ef.name}: `minecraft:snowball` thiếu `item` (dùng `minecraft:wolf` cho projectile)")
        if _fence_issues:
            checks.append({
                "id": "runtime:content_fence_schema",
                "category": "data_refs",
                "status": "fail",
                "title": f"[Content Fence] {len(_fence_issues)} lỗi cấu trúc khiến mod không load được",
                "java_val": "Đúng chuẩn horizon-mod.toml & data/<ns>/horizon/*.json",
                "rust_val": f"Phát hiện {len(_fence_issues)} lỗi chặn load mod",
                "detail": "; ".join(_fence_issues[:6]),
                "suggestion": "Sửa các lỗi schema/namespace trên và chạy `cargo run -p cargo-horizon-mod -- build` trong thư mục mod để xác nhận.",
            })

    # 15g. Biome Modifier Compatibility Audit (catches custom Forge/NeoForge modifiers skipped by Horizon -> 0 natural spawns)
    if hdir and hdir.is_dir() and _ns_list:
        _supported_bm_types = {
            "neoforge:add_spawns", "forge:add_spawns",
            "neoforge:remove_spawns", "forge:remove_spawns",
            "neoforge:add_features", "forge:add_features",
            "neoforge:remove_features", "forge:remove_features",
            "neoforge:add_spawn_costs", "forge:add_spawn_costs",
            "neoforge:none", "forge:none",
        }
        _skipped_bm: list[str] = []
        for _ns in _ns_list:
            for _loader in ("neoforge", "forge"):
                _bm_dir = hdir / "data" / _ns / _loader / "biome_modifier"
                if not _bm_dir.is_dir():
                    continue
                for _bmf in sorted(_bm_dir.rglob("*.json")):
                    try:
                        _bmj = json.loads(_bmf.read_text(encoding="utf-8", errors="ignore"))
                    except Exception:
                        continue
                    _btype = str(_bmj.get("type") or "")
                    if _btype and _btype not in _supported_bm_types:
                        _skipped_bm.append(f"{_bmf.name} (`{_btype}` bị Horizon bỏ qua)")
        if _skipped_bm:
            checks.append({
                "id": "runtime:biome_modifier_compat",
                "category": "data_refs",
                "status": "fail",
                "title": f"[Runtime Spawn] {len(_skipped_bm)} biome_modifier dùng type tùy chỉnh bị Horizon bỏ qua -> mob không spawn tự nhiên",
                "java_val": "neoforge:add_spawns / forge:add_spawns chuẩn",
                "rust_val": f"{len(_skipped_bm)} file bị skipped khi load game",
                "detail": "; ".join(_skipped_bm[:6]),
                "suggestion": "Chuyển `biome_modifier` sang chuẩn `neoforge:add_spawns` hoặc bổ sung vòng lặp spawn tự nhiên trong Rust.",
            })

    # 15h. Multiblock Half / Worldgen Top-Block Audit (catches double-bottom waystone/tall-block worldgen)
    if hdir and hdir.is_dir() and _ns_list:
        _half_issues: list[str] = []
        for _ns in _ns_list:
            _hb = hdir / "data" / _ns / "horizon" / "block"
            _bs = hdir / "assets" / _ns / "blockstates"
            if not (_hb.is_dir() and _bs.is_dir()):
                continue
            for _bf in sorted(_hb.glob("*.json")):
                _stem = _bf.stem
                _top_bf = _hb / f"{_stem}_top.json"
                _bs_f = _bs / f"{_stem}.json"
                if _top_bf.is_file() and _bs_f.is_file():
                    # Check if Rust calls `.with_props(..., &[("half", "upper")])` on this base block that has no `half` property
                    try:
                        _bj = json.loads(_bf.read_text(encoding="utf-8", errors="ignore"))
                    except Exception:
                        _bj = {}
                    if "state_properties" not in _bj and f'"{_ns}:{_stem}"' in _rust_non_test and '("half", "upper")' in _rust_non_test:
                        if f"{_ns}:{_stem}_top" not in _rust_non_test and '"{ws_id}_top"' not in _rust_non_test:
                            _half_issues.append(f"{_ns}:{_stem} thiếu `half=upper` nhưng worldgen gọi `with_props(half=upper)` -> rơi về đặt 2 khối `{_stem}` chồng nhau")
        if _half_issues:
            checks.append({
                "id": "runtime:worldgen_multiblock_half",
                "category": "behaviors",
                "status": "fail",
                "title": f"[Runtime Worldgen] {len(_half_issues)} khối 2 tầng đặt sai phần ngọn khi sinh tự nhiên",
                "java_val": "Đặt đúng block phần trên (`*_top` hoặc `half=upper`)",
                "rust_val": f"Phát hiện {len(_half_issues)} lỗi đặt trùng khối đáy",
                "detail": "; ".join(_half_issues[:6]),
                "suggestion": "Dùng `*_top` (ví dụ `waystones:waystone_top`) hoặc khai báo `half` property khi đặt khối ở `y + 1`.",
            })

    # 15i. Curio Wearable Texture Atlas & Geometry Audit (catches invisible Artifacts / distorted placeholder Relics)
    if _has_wearables and "register_curio_wearable(" in _rust_non_test:
        _wear_issues: list[str] = []
        _missing_ent_tex: list[str] = []
        for _mw in re.finditer(r'"([a-z0-9_]+:(?:entity|item)/[a-z0-9_./]+)"', _rust_non_test):
            _tref = _mw.group(1)
            _tns, _tpath = _tref.split(":", 1)
            if _tns not in _ns_list:
                continue
            if not _tpath.startswith("entity/") and not _tpath.startswith("attachable/") and not _tpath.startswith("item/model/"):
                _missing_ent_tex.append(f"{_tref} (HudAtlas chỉ pack `textures/entity/` và `item/model/`, không pack `textures/{_tpath}`)")
        if _missing_ent_tex:
            _wear_issues.append(f"{len(_missing_ent_tex)} texture wearable ngoài `textures/entity/`: {', '.join(_missing_ent_tex[:4])}")
        if re.search(r"compile_curio_part\s*\(\s*\[64\.0\s*,\s*64\.0\]\s*,\s*&spec\s*\)", _rust_non_test) and "uv: [0.0, 0.0]" in _rust_non_test:
            _wear_issues.append("Vẫn dùng `make_pass` hộp chữ nhật giả (`uv: [0.0, 0.0]`, `[64.0, 64.0]`) thay vì hình khối + UV thật từ Java")
        if _wear_issues:
            checks.append({
                "id": "runtime:curio_wearable_textures",
                "category": "render_bones",
                "status": "fail",
                "title": "[Runtime 3D] Model/Texture phụ kiện Curio trên Player bị thiếu atlas hoặc sai hộp UV",
                "java_val": "Texture trong `textures/entity/` + đúng kích thước/UV từng bộ phận Java",
                "rust_val": f"Phát hiện {len(_wear_issues)} lỗi wearable 3D",
                "detail": " | ".join(_wear_issues),
                "suggestion": "Pack hoặc đặt texture wearable vào `textures/entity/` (hoặc mở rộng `HudAtlas` cho `item/model`) và dùng đúng `CurioBox` + `[tex_w, tex_h]` từ Java.",
            })

    # 15j. Creative Tab Coverage Audit (catches items/spawn eggs ported to horizon/item but missing from creative_tab/*.json)
    if hdir and hdir.is_dir() and _ns_list:
        _missing_tab_items: list[str] = []
        for _ns in _ns_list:
            _ct_dir = hdir / "data" / _ns / "horizon" / "creative_tab"
            if not _ct_dir.is_dir():
                continue
            _tab_items: set[str] = set()
            for _ctf in _ct_dir.glob("*.json"):
                try:
                    _ctj = json.loads(_ctf.read_text(encoding="utf-8", errors="ignore"))
                    for _it in (_ctj.get("items") or []):
                        _tab_items.add(str(_it))
                except Exception:
                    pass
            _hi_dir = hdir / "data" / _ns / "horizon" / "item"
            _java_non_tab_items = {
                "tab_icon", "advancement_tab_icon", "halo",
                # Java CustomTabBehavior / non-tab / debug / unused items
                "bear_dust", "sand_circle", "red_sand_circle", "ender_residue", "skunk_spray",
                "dodo_feather", "struthiomimus_feather", "tall_seagrass_eggs",
                "guardian_minion_spawn_egg",
                "alex_meal", "dinosaur_train", "game_controller", "licowitch_radiant_essence",
                "natures_compass_warning", "notor_gizmo", "stinky_fish", "underground_cabin_explorer_map",
            }
            if _hi_dir.is_dir():
                for _itf in sorted(_hi_dir.glob("*.json")):
                    _stem = _itf.stem
                    if (
                        _stem in _java_non_tab_items
                        or _stem.endswith(("_inventory", "_hand", "_loading"))
                        or "_pulling_" in _stem
                        or _stem.startswith("dimensional_carver_shard_")
                    ):
                        continue
                    if _stem.endswith("_spawn_egg") and not _stem.startswith("spawn_egg_") and f"{_ns}:spawn_egg_{_stem[:-10]}" in _tab_items:
                        continue
                    _full = f"{_ns}:{_stem}"
                    if _full not in _tab_items and not (_ns == "alexsmobs" and _stem.endswith("_spawn_egg") and not _stem.startswith("spawn_egg_")):
                        _missing_tab_items.append(_full)
            if _missing_tab_items:
                checks.append({
                    "id": "runtime:creative_tab_coverage",
                    "category": "data_refs",
                    "status": "fail",
                    "title": f"[Runtime Creative] {len(_missing_tab_items)} item/trứng đã port nhưng thiếu trong `creative_tab/` -> không hiện trong túi Creative",
                    "java_val": "Đầy đủ item, block và spawn_egg trong `creative_tab/*.json`",
                    "rust_val": f"Thiếu {len(_missing_tab_items)} mục trong Creative Tab",
                    "detail": "; ".join(_missing_tab_items[:8]),
                    "suggestion": "Cập nhật `data/<ns>/horizon/creative_tab/*.json` để thêm toàn bộ item, block và trứng spawn mới.",
                })

    # 15k. Attachable First-Person Framing & Swing Animation Audit (catches off-screen 1P weapons & flickering swing_variant)
    if hdir and hdir.is_dir() and _ns_list:
        _att_issues: list[str] = []
        _fg_path = Path("crates/horizon-client/src/game/interface/frame_geometry.rs")
        if _fg_path.is_file():
            _fg_txt = _fg_path.read_text(encoding="utf-8", errors="ignore")
            if "swing_variant: (self.world.game_time & 1)" in _fg_txt:
                _att_issues.append("`frame_geometry.rs` dùng `world.game_time & 1` cho `swing_variant` -> nhấp nháy giữa 2 animation chém mỗi tick")
        _ast_path = Path("crates/horizon-client/src/mobs/citadel/astemir.rs")
        if _ast_path.is_file():
            _ast_txt = _ast_path.read_text(encoding="utf-8", errors="ignore").split("#[cfg(test)]", 1)[0]
            for _ns in _ns_list:
                _att_dir = hdir / "assets" / _ns / "models" / "attachable"
                if not _att_dir.is_dir():
                    continue
                for _amf in sorted(_att_dir.glob("*.json")):
                    try:
                        _amd = json.loads(_amf.read_text(encoding="utf-8", errors="ignore"))
                    except Exception:
                        continue
                    _hold_y = 0.0
                    for _an in (_amd.get("animations") or []):
                        if isinstance(_an, dict) and _an.get("name") in ("hold_first_person", "first_person_hold"):
                            for _bn, _bdata in (_an.get("bones") or {}).items():
                                for _pk in (_bdata.get("position") or []):
                                    _pv = _pk.get("value") if isinstance(_pk, dict) else None
                                    if isinstance(_pv, list) and len(_pv) >= 2:
                                        _hold_y = max(_hold_y, abs(float(_pv[1])))
                    if _hold_y > 12.0:
                        _m_spec = re.search(rf'model_asset:\s*"{_ns}:models/attachable/{re.escape(_amf.stem)}"[\s\S]{{0,700}}?fp_offset:\s*\[([^\]]+)\]', _ast_txt)
                        if _m_spec and _m_spec.group(1).replace(" ", "") == "0.0,0.0,0.0":
                            _att_issues.append(f"{_ns}:{_amf.stem} có `hold_first_person` dịch Y={_hold_y:.1f}px nhưng `fp_offset = [0,0,0]` -> bị văng khỏi khung hình góc nhìn thứ 1")
        if _att_issues:
            checks.append({
                "id": "runtime:attachable_fp_framing",
                "category": "render_bones",
                "status": "fail",
                "title": f"[Runtime 1P] {len(_att_issues)} lỗi hiển thị/animation vũ khí 3D ở góc nhìn thứ nhất",
                "java_val": "Vũ khí attachable nằm gọn trong tầm nhìn 1P & animation chém mượt",
                "rust_val": f"Phát hiện {len(_att_issues)} lỗi attachable 1P",
                "detail": " | ".join(_att_issues[:6]),
                "suggestion": "Chỉnh `fp_offset` trong `astemir.rs` cho vừa tầm tay 1P và dùng `self.swing.count & 1` cho `swing_variant`.",
            })

    # 15l. 3D Shockwave Depth Binding Audit (catches shockwaves falling back to 2D screen circles on scaled/Android targets)
    if "shockwaves" in _rust_non_test or "EcAdShockwave" in _rust_non_test:
        _gfx_p = Path("crates/horizon-client-render/src/gfx.rs")
        if _gfx_p.is_file():
            _gfx_txt = _gfx_p.read_text(encoding="utf-8", errors="ignore")
            if "scaled_depth" not in _gfx_txt:
                checks.append({
                    "id": "runtime:shockwave_depth_pass",
                    "category": "render_vfx",
                    "status": "fail",
                    "title": "[Runtime VFX] Sóng xung kích 3D thiếu depth khi render ở độ phân giải scale (Android) -> rơi về vòng tròn 2D",
                    "java_val": "3D Shockwave đọc depth thế giới để lướt ánh sáng trên bề mặt block",
                    "rust_val": "`gfx.rs` bỏ qua depth khi `scaled.is_some()` và không bật MSAA",
                    "detail": "Overlay thiếu `scaled_depth` cho `VfxPost::draw_world` khi render scale trên Android/PC",
                    "suggestion": "Truyền `scaled_depth` vào `Overlay` và `VfxPost::draw_world` trong `gfx.rs`.",
                })

    # 15f. 26.3 Datapack Advancement & Recipe Schema Audit (prevents integrated server crash on world load)
    if hdir and hdir.is_dir():
        _adv_crashes: list[str] = []
        _rec_legacy: list[str] = []
        _rec_forge_tags: list[str] = []
        _bad_biomes: list[str] = []
        for _ns in _ns_list:
            _adv_dir = hdir / "data" / _ns / "advancement"
            if _adv_dir.is_dir():
                for _af in _adv_dir.rglob("*.json"):
                    _atxt = _af.read_text(encoding="utf-8", errors="ignore")
                    if re.search(r'"condition"\s*:\s*"', _atxt) or '"type_specific"' in _atxt:
                        _adv_crashes.append(f"{_af.relative_to(_adv_dir).as_posix()} (dùng `condition`/`type_specific` 1.20.1 -> crash 26.3 `No key type in predicate`)")
                    else:
                        try:
                            _aj = json.loads(_atxt)
                            for _cname, _crit in (_aj.get("criteria") or {}).items():
                                _conds = _crit.get("conditions") or {}
                                for _pk in ("player", "location"):
                                    _pv = _conds.get(_pk)
                                    if isinstance(_pv, list) or (isinstance(_pv, dict) and "type" not in _pv):
                                        _adv_crashes.append(f"{_af.relative_to(_adv_dir).as_posix()} ({_cname}.{_pk} sai schema 26.3 -> crash `No key type in predicate`)")
                                        break
                                else:
                                    continue
                                break
                        except Exception:
                            pass
            _rec_dir = hdir / "data" / _ns / "recipe"
            if _rec_dir.is_dir():
                for _rf in _rec_dir.rglob("*.json"):
                    _rtxt = _rf.read_text(encoding="utf-8", errors="ignore")
                    if re.search(r'"(?:item|tag)"\s*:\s*"', _rtxt) and ('"ingredients"' in _rtxt or '"key"' in _rtxt or '"template"' in _rtxt):
                        _rec_legacy.append(_rf.name)
                    if '"#forge:' in _rtxt:
                        _rec_forge_tags.append(_rf.name)
            _bio_dir = hdir / "data" / _ns / "worldgen" / "biome"
            if _bio_dir.is_dir():
                for _bf in _bio_dir.glob("*.json"):
                    try:
                        _bdoc = json.loads(_bf.read_text(encoding="utf-8-sig"))
                    except Exception:
                        continue
                    if isinstance(_bdoc, dict):
                        if isinstance(_bdoc.get("carvers"), dict) or not isinstance(_bdoc.get("attributes"), dict):
                            _bad_biomes.append(f"{_ns}/{_bf.name}")
        if _adv_crashes:
            checks.append({
                "id": "runtime:datapack_26_3_advancement",
                "category": "data_refs",
                "status": "fail",
                "title": f"[Crash Vào Map] {len(_adv_crashes)} advancement dùng predicate 1.20.1 gây sập server 26.3",
                "java_val": "Advancement 26.3 dùng `\"type\": \"minecraft:entity_properties\"` & `\"minecraft:type_specific/player\"`",
                "rust_val": f"{len(_adv_crashes)} file sai schema (`No key type in predicate`)",
                "detail": "; ".join(_adv_crashes[:6]),
                "suggestion": "Đổi `player` predicate sang chuẩn 26.3 (`{\"type\": \"minecraft:entity_properties\", \"entity\": \"this\", \"predicate\": ...}` và `\"minecraft:type_specific/player\"`).",
            })
        if _rec_legacy:
            checks.append({
                "id": "runtime:datapack_26_3_recipe",
                "category": "data_refs",
                "status": "warn",
                "title": f"[Recipe 26.3] {len(_rec_legacy)} recipe dùng `{{\"item\":...}}`/`{{\"tag\":...}}` cũ bị skip khi load",
                "java_val": "Recipe 26.3 dùng chuỗi `\"ns:item\"` hoặc `\"#ns:tag\"` trong `key`/`ingredients`",
                "rust_val": f"{len(_rec_legacy)} recipe dùng object 1.20.1",
                "detail": ", ".join(_rec_legacy[:8]),
                "suggestion": "Chuyển `{\"item\": \"...\"}` → `\"...\"` và `{\"tag\": \"...\"}` → `\"#...\"` trong `data/<ns>/recipe/*.json`.",
            })
        if _rec_forge_tags:
            checks.append({
                "id": "runtime:recipe_forge_tags",
                "category": "data_refs",
                "status": "warn",
                "title": f"[Recipe 26.3] {len(_rec_forge_tags)} recipe dùng tag `#forge:*` 1.20.1 không tồn tại -> bị skip",
                "java_val": "Dùng ID item vanilla (`minecraft:*`) hoặc tag `#c:*` / `#minecraft:*`",
                "rust_val": f"{len(_rec_forge_tags)} recipe dùng `#forge:*`",
                "detail": ", ".join(_rec_forge_tags[:8]),
                "suggestion": "Đổi `#forge:dyes/*`, `#forge:ingots/iron`, `#forge:rods/wooden`... sang ID item/tag 26.3 tương ứng.",
            })
        if _bad_biomes:
            checks.append({
                "id": "runtime:datapack_26_3_biome",
                "category": "data_refs",
                "status": "fail",
                "title": f"[Crash Vào Map] {len(_bad_biomes)} biome dùng `carvers` object 1.20.1 / thiếu `attributes` -> crash `invalid world generation field: type`",
                "java_val": "Biome 26.3 dùng `\"carvers\": [...]` (mảng) và `\"attributes\": {}`",
                "rust_val": f"{len(_bad_biomes)} biome sai schema 26.3",
                "detail": ", ".join(_bad_biomes[:8]),
                "suggestion": "Chuyển `carvers` từ `{}` / `{\"air\": [...]}` sang mảng `[...]` và thêm `\"attributes\": {}` trong `worldgen/biome/*.json`.",
            })

    # Pillar 16: Mod Integrations & Companion Support (which other mods this mod enhances/supports)
    _integ_map = pillars.get("mod_integrations") or {}
    if _integ_map:
        _horizon_ns: dict[str, str] = {}
        _hmods_root = repo_root / "horizon-mods"
        if _hmods_root.is_dir():
            for _md in _hmods_root.iterdir():
                if not _md.is_dir():
                    continue
                _tp = _md / "horizon-mod.toml"
                if _tp.is_file():
                    _tt = _tp.read_text(encoding="utf-8", errors="ignore")
                    _mi = re.search(r'^\s*id\s*=\s*"([^"]+)"', _tt, re.M)
                    if _mi:
                        _horizon_ns[_mi.group(1).lower()] = _md.name
                    _mn = re.search(r'^\s*namespaces\s*=\s*\[([^\]]*)\]', _tt, re.M)
                    if _mn:
                        for _ns_s in re.findall(r'"([^"]+)"', _mn.group(1)):
                            _horizon_ns[_ns_s.lower()] = _md.name
                _dd = _md / "data"
                if _dd.is_dir():
                    for _nsd in _dd.iterdir():
                        if _nsd.is_dir() and _nsd.name not in ("minecraft", "forge", "neoforge"):
                            _horizon_ns.setdefault(_nsd.name.lower(), _md.name)
        _in_horizon = sorted(m for m in _integ_map if m.lower() in _horizon_ns)
        _external = sorted(m for m in _integ_map if m.lower() not in _horizon_ns)
        _ns_by_mod: dict[str, set[str]] = {}
        for _k_ns, _v_dir in _horizon_ns.items():
            _ns_by_mod.setdefault(_v_dir, set()).add(_k_ns)
        _jei_rust = ""
        _jei_p = Path("crates/horizon-client/src/game/modding/builtin_jei.rs")
        if _jei_p.is_file():
            _jei_rust = _jei_p.read_text(encoding="utf-8", errors="ignore").split("#[cfg(test)]", 1)[0]
        _wired_h = []
        for _m_h in _in_horizon:
            _ml = _m_h.lower()
            _aliases = _ns_by_mod.get(_horizon_ns[_ml], {_ml}) | {_ml}
            _is_wired = any(
                f"{_al}:" in _rust_non_test
                or (hdir and ((hdir / "data" / _al).is_dir() or (hdir / "assets" / _al).is_dir()))
                for _al in _aliases
            )
            if not _is_wired and _ml == "jei" and _jei_rust:
                _is_wired = any(
                    f"{_ns}:" in _jei_rust or f'"{_ns}.' in _jei_rust or f"jei_{_ns}" in _jei_rust
                    for _ns in _ns_list
                ) or bool(
                    hdir and any((hdir / "data" / _ns / "capsid_recipes").is_dir() or (hdir / "data" / _ns / "recipe").is_dir() for _ns in _ns_list)
                )
            if _is_wired:
                _wired_h.append(_m_h)
        _unwired_h = [m for m in _in_horizon if m not in _wired_h]
        _bits = [f"{len(_integ_map)} mod tích hợp"]
        if _in_horizon:
            _bits.append(f"{len(_in_horizon)} đã có trong Horizon")
        if _external:
            _bits.append(f"{len(_external)} mod ngoài")
        _detail_parts = []
        if _in_horizon:
            _detail_parts.append("Bổ trợ mod đã có trong Horizon: " + ", ".join(f"{m} ({_horizon_ns[m.lower()]})" for m in _in_horizon))
        if _external:
            _detail_parts.append("Mod ngoài hỗ trợ: " + ", ".join(_external[:14]) + (f" (+{len(_external)-14})" if len(_external) > 14 else ""))
        _status = "warn" if _unwired_h else ("pass" if _in_horizon else "info")
        checks.append({
            "id": "pillar:mod_integrations",
            "category": "behaviors",
            "status": _status,
            "title": f"[Tích hợp & Bổ trợ] Hỗ trợ {len(_integ_map)} mod khác ({len(_in_horizon)} có sẵn trong Horizon: {', '.join(_in_horizon) or 'không'})",
            "java_val": " · ".join(_bits),
            "rust_val": f"Đã nối {len(_wired_h)}/{len(_in_horizon)} mod Horizon" if _in_horizon else f"{len(_external)} mod ngoài",
            "detail": " | ".join(_detail_parts),
            "suggestion": f"Có thể port thêm gói bổ trợ cho: {', '.join(_unwired_h)}" if _unwired_h else "Các mod tích hợp trong Horizon đã có kết nối.",
        })

    return summary_rows, checks
