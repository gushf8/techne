#!/usr/bin/env python3
"""
Techne Universal Agent Installer
--------------------------------
One-command setup that registers the Techne MCP server and injects mandatory
global rules across all detected AI coding agents on this machine:
  - Antigravity (~/.gemini/GEMINI.md + ~/.gemini/antigravity/mcp_config.json + skill)
  - Codex CLI   (~/.codex/AGENTS.md + ~/.codex/config.toml)
  - Claude Code (~/.claude/CLAUDE.md + ~/.claude.json)
  - OpenCode    (~/.config/opencode/AGENTS.md + ~/.config/opencode/opencode.json)
  - Cursor      (~/.cursor/mcp.json)

Usage:
  python install.py             # Install / update globally
  python install.py --uninstall # Remove Techne rules and MCP entries cleanly
"""

from __future__ import annotations

import argparse
import json
import os
import re
import shutil
import sys
from pathlib import Path

MARKER_START = "<!-- TECHNE_GLOBAL_RULE_START -->"
MARKER_END = "<!-- TECHNE_GLOBAL_RULE_END -->"

GLOBAL_RULE_BLOCK = f"""{MARKER_START}
## Mandatory Skill-RAG Protocol (Techne)

- **ALWAYS query `techne_query_skills` / `techne_get_skill_directive` FIRST** before reading large `SKILL.md` files or improvising domain-specific procedures, templates, or standards.
- Whenever a task matches a specialized workflow (academic writing, econometrics, presentations, deployment, CAD, audio, UI, etc.), retrieve the exact directive from **Techne** to save context tokens and enforce canonical rules.
- If local skills were recently added or edited, run `techne_sync_local_skills` once to refresh the vault.
{MARKER_END}
"""


def repo_root() -> Path:
    return Path(__file__).resolve().parent


def normalize_posix(p: Path) -> str:
    return p.as_posix()


def inject_rule_file(path: Path, uninstall: bool = False) -> str:
    pattern = re.compile(
        re.escape(MARKER_START) + r".*?" + re.escape(MARKER_END) + r"\n?",
        re.DOTALL,
    )
    if uninstall:
        if not path.exists():
            return "not found"
        content = path.read_text(encoding="utf-8")
        new_content = pattern.sub("", content).rstrip() + ("\n" if content.strip() else "")
        if new_content != content:
            path.write_text(new_content, encoding="utf-8")
            return "removed"
        return "not present"

    path.parent.mkdir(parents=True, exist_ok=True)
    content = path.read_text(encoding="utf-8") if path.exists() else ""
    if pattern.search(content):
        new_content = pattern.sub(GLOBAL_RULE_BLOCK, content)
        action = "updated"
    else:
        sep = "\n\n" if content.strip() else ""
        new_content = content.rstrip() + sep + GLOBAL_RULE_BLOCK
        action = "installed"
    path.write_text(new_content, encoding="utf-8")
    return action


def update_json_mcp(path: Path, root_key: str, entry: dict, uninstall: bool = False) -> str:
    if uninstall:
        if not path.exists():
            return "not found"
        data = json.loads(path.read_text(encoding="utf-8"))
        servers = data.get(root_key, {})
        if "techne" in servers:
            del servers["techne"]
            path.write_text(json.dumps(data, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
            return "removed"
        return "not present"

    path.parent.mkdir(parents=True, exist_ok=True)
    if path.exists():
        try:
            data = json.loads(path.read_text(encoding="utf-8"))
        except json.JSONDecodeError:
            data = {}
    else:
        data = {}

    if root_key not in data or not isinstance(data[root_key], dict):
        data[root_key] = {}

    data[root_key]["techne"] = entry
    path.write_text(json.dumps(data, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    return "configured"


def update_codex_toml(path: Path, python_exe: str, server_py: str, repo_dir: str, uninstall: bool = False) -> str:
    block_start = "# TECHNE_MCP_START"
    block_end = "# TECHNE_MCP_END"
    pattern = re.compile(
        re.escape(block_start) + r".*?" + re.escape(block_end) + r"\n?",
        re.DOTALL,
    )
    if uninstall:
        if not path.exists():
            return "not found"
        content = path.read_text(encoding="utf-8")
        new_content = pattern.sub("", content)
        if new_content != content:
            path.write_text(new_content, encoding="utf-8")
            return "removed"
        return "not present"

    toml_block = (
        f"{block_start}\n"
        f"[mcp_servers.techne]\n"
        f'command = "{python_exe}"\n'
        f'args = ["{server_py}"]\n'
        f"\n"
        f"[mcp_servers.techne.env]\n"
        f'PYTHONIOENCODING = "utf-8"\n'
        f'PYTHONPATH = "{repo_dir}"\n'
        f"{block_end}\n"
    )
    path.parent.mkdir(parents=True, exist_ok=True)
    content = path.read_text(encoding="utf-8") if path.exists() else ""
    if pattern.search(content):
        new_content = pattern.sub(toml_block, content)
    else:
        sep = "\n\n" if content.strip() else ""
        new_content = content.rstrip() + sep + toml_block
    path.write_text(new_content, encoding="utf-8")
    return "configured"


def main() -> int:
    parser = argparse.ArgumentParser(description="Universal installer for Techne MCP + Global Agent Rules")
    parser.add_argument("--uninstall", action="store_true", help="Remove Techne rules and MCP configs")
    args = parser.parse_args()

    home = Path.home()
    root = repo_root()
    python_exe = normalize_posix(Path(sys.executable))
    server_py = normalize_posix(root / "server.py")
    repo_str = normalize_posix(root)

    std_mcp_entry = {
        "command": python_exe,
        "args": [server_py],
        "env": {
            "PYTHONIOENCODING": "utf-8",
            "PYTHONPATH": repo_str,
        },
    }

    opencode_mcp_entry = {
        "type": "local",
        "command": [python_exe, server_py],
        "environment": {
            "PYTHONIOENCODING": "utf-8",
            "PYTHONPATH": repo_str,
        },
        "enabled": True,
    }

    mode = "UNINSTALLING" if args.uninstall else "INSTALLING"
    print(f"=== TECHNE UNIVERSAL INSTALLER ({mode}) ===")
    print(f"Repo:   {repo_str}")
    print(f"Python: {python_exe}\n")

    # 1. Antigravity
    if (home / ".gemini").exists():
        r = inject_rule_file(home / ".gemini" / "GEMINI.md", args.uninstall)
        m = update_json_mcp(home / ".gemini" / "antigravity" / "mcp_config.json", "mcpServers", std_mcp_entry, args.uninstall)
        skill_src = root / "skill" / "SKILL.md"
        skill_dst = home / ".gemini" / "config" / "skills" / "techne" / "SKILL.md"
        if not args.uninstall and skill_src.exists():
            skill_dst.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(skill_src, skill_dst)
        print(f"[Antigravity] Rules: {r} | MCP: {m}")

    # 2. Codex CLI
    if (home / ".codex").exists():
        r = inject_rule_file(home / ".codex" / "AGENTS.md", args.uninstall)
        m = update_codex_toml(home / ".codex" / "config.toml", python_exe, server_py, repo_str, args.uninstall)
        print(f"[Codex CLI]   Rules: {r} | MCP: {m}")

    # 3. Claude Code
    if (home / ".claude").exists():
        r = inject_rule_file(home / ".claude" / "CLAUDE.md", args.uninstall)
        m = update_json_mcp(home / ".claude.json", "mcpServers", std_mcp_entry, args.uninstall)
        print(f"[Claude Code] Rules: {r} | MCP: {m}")

    # 4. OpenCode
    if (home / ".config" / "opencode").exists():
        r = inject_rule_file(home / ".config" / "opencode" / "AGENTS.md", args.uninstall)
        m = update_json_mcp(home / ".config" / "opencode" / "opencode.json", "mcp", opencode_mcp_entry, args.uninstall)
        print(f"[OpenCode]    Rules: {r} | MCP: {m}")

    # 5. Cursor
    if (home / ".cursor").exists():
        m = update_json_mcp(home / ".cursor" / "mcp.json", "mcpServers", std_mcp_entry, args.uninstall)
        print(f"[Cursor]      MCP: {m}")

    print("\nDone! Restart your AI agent(s) to activate Techne globally.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
