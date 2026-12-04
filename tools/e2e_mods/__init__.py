"""Plugin discovery and shared exports for `tools/e2e_mods.py`."""

from __future__ import annotations

import importlib
from types import ModuleType
from typing import Iterable

from tools.e2e_mods import area_a1_a5, common, parity_local

REQUIRED_AREA_MODULES: tuple[str, ...] = ("area_a1_a5",)
OPTIONAL_AREA_MODULES: tuple[str, ...] = (
    "area_a7_a9",
    "area_a6_a10_a12",
    "area_a13_a14",
    "tier3_pairwise",
    "tier4_scenarios",
)
OPTIONAL_CTL_MODULES: tuple[str, ...] = (
    "ctl_scenarios",
    "tier4_scenarios",
)

__all__ = [
    "OPTIONAL_AREA_MODULES",
    "OPTIONAL_CTL_MODULES",
    "REQUIRED_AREA_MODULES",
    "area_a1_a5",
    "common",
    "discover_area_plugins",
    "discover_ctl_plugins",
    "parity_local",
]


def _try_import_optional(
    mod_name: str, *, package: str = __name__
) -> ModuleType | None:
    full_name = f"{package}.{mod_name}"
    try:
        return importlib.import_module(full_name)
    except ModuleNotFoundError as exc:
        if exc.name in (mod_name, full_name):
            return None
        raise


def discover_area_plugins(
    *,
    package: str = __name__,
    optional_modules: Iterable[str] = OPTIONAL_AREA_MODULES,
) -> list[ModuleType]:
    """Load `area_a1_a5` plus any optional E2E-M2..M5 area modules present in `tools/e2e_mods/`."""
    plugins: list[ModuleType] = []
    for name in REQUIRED_AREA_MODULES:
        plugins.append(importlib.import_module(f"{package}.{name}"))
    for name in optional_modules:
        mod = _try_import_optional(name, package=package)
        if mod is not None:
            plugins.append(mod)
    return plugins


def discover_ctl_plugins(
    *,
    package: str = __name__,
    optional_modules: Iterable[str] = OPTIONAL_CTL_MODULES,
) -> list[ModuleType]:
    """Load optional Layer C (`horizon-ctl`) scenario modules if present."""
    plugins: list[ModuleType] = []
    for name in optional_modules:
        mod = _try_import_optional(name, package=package)
        if mod is not None and mod not in plugins:
            plugins.append(mod)
    return plugins
