# -*- coding: utf-8 -*-
"""
server.py
=========
TECHNE MCP Server (Model Context Protocol).
Exposes instant skill retrieval, background RAG queries, and skill synchronization.
"""

import json
import os
import sys

try:
    from mcp.server.fastmcp import FastMCP
except (ImportError, ModuleNotFoundError):
    from mcp.server.mcpserver import MCPServer as FastMCP

from techne.vault import SkillVault, SkillRecord
from techne.rag import SkillRagEngine
from techne.indexer import SkillMarkdownIndexer

mcp = FastMCP("techne")
vault = SkillVault()
rag_engine = SkillRagEngine(vault)


@mcp.tool()
def techne_query_skills(query: str, top_k: int = 3) -> str:
    """
    Queries the central skill memory vault in the background using RAG.
    Returns ONLY the exact directives, rules, or formulas matching the user's task
    without loading 100+ loose skill files into prompt context.
    Cost: ~10 tokens vs 20,000 tokens.
    """
    results = rag_engine.query(query, top_k=top_k)
    if not results:
        return json.dumps({
            "status": "not_found",
            "message": f"No skill matched query: '{query}'",
            "vault_total_skills": vault.count(),
        }, ensure_ascii=False, indent=2)

    payload = []
    for r in results:
        payload.append({
            "name": r.skill.name,
            "category": r.skill.category,
            "score": r.score,
            "matched_by": r.matched_reason,
            "description": r.skill.description,
            "relevant_snippet": r.extracted_snippet,
            "directives": r.skill.directives[:5],
            "templates_available": list(r.skill.templates.keys()),
        })

    return json.dumps({
        "status": "found",
        "matches": payload,
    }, ensure_ascii=False, indent=2)


@mcp.tool()
def techne_get_skill_directive(skill_name: str, template_key: str = "") -> str:
    """
    Retrieves full instructions, directives, or a specific code template of an indexed skill.
    """
    skill = vault.get(skill_name)
    if not skill:
        return json.dumps({"error": f"Skill '{skill_name}' not found in vault"})

    if template_key and template_key in skill.templates:
        return json.dumps({
            "name": skill.name,
            "template_key": template_key,
            "code": skill.templates[template_key],
        }, ensure_ascii=False, indent=2)

    return json.dumps({
        "name": skill.name,
        "description": skill.description,
        "directives": skill.directives,
        "templates": skill.templates,
        "full_markdown": skill.full_markdown[:3000],
    }, ensure_ascii=False, indent=2)


@mcp.tool()
def techne_sync_local_skills(skills_root_dir: str = "") -> str:
    """
    Scans the local skills directory (defaults to ~/.gemini/config/skills)
    and synchronizes all loose SKILL.md folders into the unified JSON memory vault.
    """
    target_dir = skills_root_dir
    if not target_dir:
        target_dir = os.path.expanduser("~/.gemini/config/skills")

    records = SkillMarkdownIndexer.scan_skills_directory(target_dir)
    for rec in records:
        vault.upsert(rec)

    # Poda: elimina entradas cuyo SKILL.md ya no existe (sync no borraba antes).
    pruned = []
    for name in list(vault.skills.keys()):
        rec = vault.skills[name]
        if rec.source_path and not os.path.exists(rec.source_path):
            pruned.append(name)
            del vault.skills[name]

    vault.save()

    return json.dumps({
        "status": "synced",
        "scanned_directory": target_dir,
        "indexed_count": len(records),
        "total_in_vault": vault.count(),
        "pruned_count": len(pruned),
        "pruned": pruned[:20],
    }, ensure_ascii=False, indent=2)


@mcp.tool()
def techne_register_skill(
    name: str,
    description: str,
    directives: list,
    category: str = "general",
    tags: list = None,
    templates: dict = None,
) -> str:
    """
    Registers a new skill directly into the JSON vault memory without creating loose files.
    """
    rec = SkillRecord(
        name=name,
        description=description,
        category=category,
        tags=tags or [],
        directives=directives or [],
        templates=templates or {},
    )
    vault.upsert(rec)
    vault.save()
    return json.dumps({
        "status": "registered",
        "name": name,
        "total_in_vault": vault.count(),
    }, ensure_ascii=False, indent=2)


if __name__ == "__main__":
    mcp.run()
