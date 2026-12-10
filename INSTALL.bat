@echo off
setlocal
cd /d "%~dp0"
echo ============================================
echo   TECHNE - Universal AI Agent Installer
echo ============================================
echo.

where python >nul 2>&1
if %errorlevel%==0 (
    set PY=python
) else (
    where py >nul 2>&1
    if %errorlevel%==0 (
        set PY=py -3
    ) else (
        echo [ERROR] Python 3 not found. Please install Python 3.10+ first.
        pause
        exit /b 1
    )
)

echo [1/2] Installing Python dependencies...
%PY% -m pip install -q -r requirements.txt

echo [2/2] Configuring AI agents (Antigravity, Codex, Claude Code, OpenCode, Cursor)...
%PY% install.py

echo.
pause
