#!/usr/bin/env bash
set -e
cd "$(dirname "$0")"

echo "============================================"
echo "  TECHNE - Universal AI Agent Installer"
echo "============================================"

PY=$(command -v python3 || command -v python)
if [ -z "$PY" ]; then
  echo "[ERROR] Python 3 not found. Please install Python 3.10+ first."
  exit 1
fi

echo "[1/2] Installing Python dependencies..."
"$PY" -m pip install -q -r requirements.txt

echo "[2/2] Configuring AI agents (Antigravity, Codex, Claude Code, OpenCode, Cursor)..."
"$PY" install.py
