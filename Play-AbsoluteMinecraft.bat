@echo off
title Absolute Minecraft
echo ========================================================
echo          Dang khoi dong Absolute Minecraft (Rust)
echo ========================================================
cd /d "%~dp0"
start "" "AbsoluteMinecraft.exe" --resources ".local\horizon-client\26.3" --dev-mod "horizon-mods\waystones"
