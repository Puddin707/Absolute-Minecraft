@echo off
setlocal
cd /d "%~dp0\.."

set "PY_EXE="
for %%P in (
  "%LOCALAPPDATA%\Programs\Python\Python313\python.exe"
  "%LOCALAPPDATA%\Programs\Python\Python312\python.exe"
  "%LOCALAPPDATA%\Programs\Python\Python311\python.exe"
  "%LOCALAPPDATA%\Programs\Python\Python310\python.exe"
) do (
  if not defined PY_EXE if exist %%~P set "PY_EXE=%%~P"
)

if not defined PY_EXE (
  where py >nul 2>&1 && set "PY_EXE=py"
)
if not defined PY_EXE (
  where python >nul 2>&1 && set "PY_EXE=python"
)

if not defined PY_EXE (
  echo [ERROR] Khong tim thay Python 3.10+ tren may!
  pause
  exit /b 1
)

rem Tu dong tat ban Studio cu dang chiem cong 8765 (neu co) de nap code moi nhat
for /f "tokens=5" %%a in ('netstat -aon ^| findstr ":8765 " ^| findstr "LISTENING"') do (
  taskkill /F /PID %%a >nul 2>&1
)

echo Dang khoi dong Horizon Mod Port Studio v5.6 (3D + UI + Workbench) tai http://127.0.0.1:8765 ...
"%PY_EXE%" tools\mod_port_studio.py serve --port 8765
pause
