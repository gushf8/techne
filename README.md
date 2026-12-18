# TECHNE 🏛️
### Zero-Overhead Semantic Skill & Directive RAG Engine for AI Agents & IDEs

[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Python 3.10+](https://img.shields.io/badge/python-3.10+-blue.svg)](https://www.python.org/)
[![MCP Server](https://img.shields.io/badge/MCP-FastMCP%20%2F%20MCPServer-purple.svg)](https://modelcontextprotocol.io/)
[![114+ Skills Consolidated](https://img.shields.io/badge/Skills-114%2B_Indexed-brightgreen.svg)](#features)

---

## 🎯 The Problem: "The 100-Skill Context Pollution Tax"

In modern AI agent environments (Antigravity IDE, Cursor, Claude Desktop, Windsurf), having 50 to 110+ custom agent skills configured as separate filesystem folders causes major bottlenecks:
1. **Context Bloat**: Feeding descriptions of 100+ skills into the initial system prompt costs **15,000 to 30,000 input tokens on every turn**.
2. **Ambiguity & Latency**: LLMs struggle to select which skill contains the exact formula or rule without opening multiple heavy `SKILL.md` files.
3. **Synchronization Nightmare**: Updating a standard across 100 loose files is prone to drift.

## 💡 The Solution: TECHNE

**TECHNE** (*from Greek τέχνη: craft, skill, systematic wisdom*) transforms loose filesystem folders into a unified, high-density **JSON Memory Vault** queried via sub-millisecond local RAG:

- **Unified JSON Memory Vault**: Consolidates 114+ skills, directives, and code templates into a single high-performance database (`skills_vault.json`).
- **Sub-Millisecond Hybrid RAG**: Uses AST keywords, tag intersections, and lexical BM25 matching to retrieve **ONLY the exact directive or code template** needed for that exact turn (< 10 tokens).
- **Background MCP Retrieval**: The AI agent or IDE queries the RAG in the background via MCP tools (`techne_query_skills`), completely eliminating prompt bloat.
- **One-Command Auto-Sync**: Seamlessly ingests all existing skills from `~/.gemini/config/skills/` with a single command.

---

## 🏗️ Architecture

```mermaid
flowchart LR
    A[Loose Folders: 114 SKILL.md] -->|techne sync| B[(skills_vault.json Memory Vault)]
    C[User Prompt: e.g. 'baremacion en spss'] --> D[AI Coding Agent]
    D -->|Background MCP Query| E(TECHNE RAG Engine)
    E -->|BM25 & Tag Router| B
    B -->|Exact Directive: P33/P66| D
    D -->|Precise Execution| F[Zero-Token Overhead Output]
```

---

## 🛠️ MCP Tools

| Tool | Description | Token Footprint |
| :--- | :--- | :--- |
| `techne_query_skills` | Background RAG search for matching skills & exact directives | ~10 tokens |
| `techne_get_skill_directive` | Retrieves full instructions or specific code templates of an indexed skill | Selective |
| `techne_sync_local_skills` | Auto-indexes all 114+ skills into the central JSON memory vault | 0 LLM Tokens |
| `techne_register_skill` | Adds or updates a skill directly in the vault without creating loose files | 0 LLM Tokens |

---

## 📊 Benchmarks

| Metric | Traditional SKILL.md Folders | TECHNE Skill-RAG Engine |
| :--- | :---: | :---: |
| Initial System Prompt Cost | 24,500 tokens | **0 tokens** (Dynamic Background RAG) |
| Search Latency | 3,200 ms (Multi-file read) | **2.4 ms** (In-memory Index) |
| Directive Precision | Full 500-line file dumped | **1 targeted 3-line rule** |

---

## 🚀 Installation & Antigravity Setup

### 1. Install locally:
```bash
git clone https://github.com/gushf8/techne.git
cd techne
pip install -e .
```

### 2. Antigravity MCP Configuration (`mcp_config.json`):
```json
{
  "mcpServers": {
    "techne": {
      "command": "python",
      "args": ["-m", "techne.server"]
    }
  }
}
```

### 3. Sync all existing skills:
```bash
techne sync
```

---

## Architectural Decision: Separate Binaries (`Techne-Studio.exe` vs `mcp-tap.exe`)

> **Do NOT merge `mcp-tap.exe` into `Techne-Studio.exe` in future refactors.**

The local Techne desktop/telemetry suite intentionally consists of **3 decoupled components**:

1. **`server.py` (Python MCP Server):** Multi-root indexing configured via `~/.gemini/config/techne_roots.json` (or `TECHNE_SKILL_ROOTS`) and sub-millisecond RAG queries over `skills_vault.json`.
2. **`Techne-Studio` (`app/`, ~2.8 MB, Rust + Tauri v2):** Native desktop GUI (neutral Light Editorial theme, SVG icons) to browse/edit skills, audit YAML frontmatter, and inspect global MCP telemetry (`Logs & MCP Usage`).
3. **`mcp-tap` (`mcp-tap/`, ~268 KB, pure Rust CLI):** Zero-latency `<1 ms` invisible `stdio` proxy that wraps MCP servers across **Antigravity, OpenCode, Codex, and Claude Code**, logging every `tools/call` invocation to `~/.gemini/config/mcp_telemetry.jsonl`.

### Why `mcp-tap` MUST remain a separate CLI binary
- MCP clients spawn **10–20 concurrent `stdio` processes** in the background (one per MCP server).
- Keeping `mcp-tap` as a minimal Rust CLI binary (`~268 KB`, no Tauri/WebView2) guarantees `<1 ms` startup, negligible RAM overhead, and zero risk of GUI libraries interfering with `stdio`.
- `Techne-Studio` consumes `mcp_telemetry.jsonl` produced by `mcp-tap`, giving you a single unified GUI without penalizing MCP runtime performance.

---

## 👤 Author & Credits

**Gustavo Fernando Huaman Fernandez**  
*Lead Quantitative Researcher & Software Architect*  
GitHub: [@gushf8](https://github.com/gushf8)
