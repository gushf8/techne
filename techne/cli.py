# -*- coding: utf-8 -*-
"""
cli.py
======
Command Line Interface for TECHNE.
"""

import argparse
import json
import os
import sys

# Ensure UTF-8 output on Windows consoles
if hasattr(sys.stdout, "reconfigure"):
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")

from .vault import SkillVault, SkillRecord
from .rag import SkillRagEngine
from .indexer import SkillMarkdownIndexer


def main():
    parser = argparse.ArgumentParser(
        prog="techne",
        description="TECHNE: Zero-Overhead Semantic Skill & Directive RAG Engine for AI Agents",
    )
    subparsers = parser.add_subparsers(dest="command", help="Sub-commands")

    # Sync
    p_sync = subparsers.add_parser("sync", help="Sync skills from directory into JSON vault")
    p_sync.add_argument("--dir", default="", help="Path to skills directory (defaults to ~/.gemini/config/skills)")

    # Query
    p_query = subparsers.add_parser("query", help="Query skills via RAG")
    p_query.add_argument("search", help="Search query or requirement")
    p_query.add_argument("-k", type=int, default=3, help="Number of top results")

    # Show
    p_show = subparsers.add_parser("show", help="Show details of a specific skill")
    p_show.add_argument("name", help="Skill name")

    # List
    p_list = subparsers.add_parser("list", help="List all skills in vault")

    args = parser.parse_args()
    vault = SkillVault()
    rag = SkillRagEngine(vault)

    if args.command == "sync":
        d = args.dir or os.path.expanduser("~/.gemini/config/skills")
        records = SkillMarkdownIndexer.scan_skills_directory(d)
        for r in records:
            vault.upsert(r)
        vault.save()
        print(f"[OK] Synced {len(records)} skills from {d}. Total in vault: {vault.count()}")

    elif args.command == "query":
        results = rag.query(args.search, top_k=args.k)
        if not results:
            print(f"No matching skills found for '{args.search}'.")
        else:
            print(f"\nFound {len(results)} matches for '{args.search}':\n")
            for r in results:
                print(f"[MATCH score={r.score}] {r.skill.name} ({r.skill.category})")
                print(f"   Desc: {r.skill.description[:120]}...")
                print(f"   Snippet: {r.extracted_snippet}")
                print()

    elif args.command == "show":
        s = vault.get(args.name)
        if s:
            print(f"Skill: {s.name}")
            print(f"Description: {s.description}")
            print(f"Directives ({len(s.directives)}):")
            for d in s.directives[:5]:
                print(f"  - {d}")
        else:
            print(f"Skill '{args.name}' not found.")

    elif args.command == "list":
        all_s = vault.list_all()
        print(f"Total skills in vault: {len(all_s)}")
        for s in sorted(all_s, key=lambda x: x.name):
            print(f" - {s.name} [{s.category}]")

    else:
        parser.print_help()


if __name__ == "__main__":
    main()
