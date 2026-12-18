# -*- coding: utf-8 -*-
"""
indexer.py
==========
Parses SKILL.md files, extracts YAML frontmatter, headers, directives, and code blocks.
Transforms loose filesystem folders into structured SkillRecord objects.
"""

import os
import re
from typing import List, Dict, Any, Optional
from .vault import SkillRecord


class SkillMarkdownIndexer:
    """
    Extracts high-density semantic representations from SKILL.md files.
    """

    @classmethod
    def parse_skill_file(cls, skill_md_path: str) -> Optional[SkillRecord]:
        if not os.path.exists(skill_md_path):
            return None

        with open(skill_md_path, "r", encoding="utf-8", errors="ignore") as f:
            content = f.read()

        # 1. Parse YAML frontmatter
        name = ""
        description = ""
        tags = []
        body = content

        fm_match = re.match(r"^---\s*\n(.*?)\n---\s*\n(.*)$", content, re.DOTALL)
        if fm_match:
            frontmatter_text = fm_match.group(1)
            body = fm_match.group(2)

            for line in frontmatter_text.splitlines():
                if line.startswith("name:"):
                    name = line.replace("name:", "").strip().strip('"').strip("'")
                elif line.startswith("description:"):
                    description = line.replace("description:", "").strip().strip('"').strip("'")

        if not name:
            parent_dir = os.path.basename(os.path.dirname(skill_md_path))
            name = parent_dir if parent_dir else os.path.splitext(os.path.basename(skill_md_path))[0]

        # 2. Extract Directives
        directives = []
        for line in body.splitlines():
            line_str = line.strip()
            if re.match(r"^[-*]\s+\*\*(.+?)\*\*:\s*(.+)$", line_str):
                directives.append(line_str)
            elif re.match(r"^\d+\.\s+\*\*(.+?)\*\*:\s*(.+)$", line_str):
                directives.append(line_str)

        # 3. Extract Code Templates
        templates = {}
        code_pattern = re.compile(r"```([a-zA-Z0-9_-]*)\s*\n(.*?)```", re.DOTALL)
        for idx, match in enumerate(code_pattern.finditer(body)):
            lang = match.group(1).strip()
            code = match.group(2).strip()
            key = f"template_{idx + 1}_{lang or 'txt'}"
            templates[key] = code

        # 4. Generate Semantic Tags
        category = "academic" if any(w in name.lower() for w in ["tesis", "apa", "citar", "universidad", "redaccion"]) else "tool"
        extracted_tags = set(re.findall(r"\b[a-zA-Z]{4,}\b", (name + " " + description).lower()))
        extracted_tags.add(category)

        return SkillRecord(
            name=name,
            description=description,
            category=category,
            tags=list(extracted_tags)[:15],
            directives=directives[:20],
            templates=templates,
            full_markdown=body[:8000],
            source_path=skill_md_path,
        )

    SKIP_DIRS = {
        ".git", "node_modules", "__pycache__", "dist", "build", "target",
        "archive", "buckups", "backups", ".venv", "venv", ".wrangler", "_refs",
    }

    @classmethod
    def scan_skills_directory(cls, root_dir: str) -> List[SkillRecord]:
        records = []
        if not os.path.exists(root_dir):
            return records

        for entry in os.scandir(root_dir):
            if entry.is_dir() and not entry.name.startswith("."):
                skill_md = os.path.join(entry.path, "SKILL.md")
                if os.path.exists(skill_md):
                    rec = cls.parse_skill_file(skill_md)
                    if rec:
                        records.append(rec)
        return records

    @classmethod
    def scan_recursive_directory(cls, root_dir: str, include_frontmatter_md: bool = False) -> List[SkillRecord]:
        """Recursively scans a directory tree for SKILL.md
        and optionally structured .md files that contain YAML frontmatter (name: ...)."""
        records: List[SkillRecord] = []
        if not os.path.exists(root_dir):
            return records

        for dirpath, dirnames, filenames in os.walk(root_dir):
            dirnames[:] = [
                d for d in dirnames
                if d not in cls.SKIP_DIRS and not d.startswith(".")
            ]
            for fname in filenames:
                if fname == "SKILL.md":
                    rec = cls.parse_skill_file(os.path.join(dirpath, fname))
                    if rec:
                        records.append(rec)
                elif include_frontmatter_md and fname.endswith(".md") and fname.lower() != "readme.md":
                    fpath = os.path.join(dirpath, fname)
                    try:
                        with open(fpath, "r", encoding="utf-8", errors="ignore") as f:
                            head = f.read(400)
                        if head.startswith("---\n") or head.startswith("---\r\n"):
                            if re.search(r"^name\s*:", head, re.MULTILINE):
                                rec = cls.parse_skill_file(fpath)
                                if rec:
                                    records.append(rec)
                    except OSError:
                        pass
        return records

    @classmethod
    def scan_multi_roots(cls, roots: List[str]) -> List[SkillRecord]:
        all_records: List[SkillRecord] = []
        seen_names = set()
        for root in roots:
            if not root or not os.path.exists(root):
                continue
            is_biblioteca = os.path.basename(root.rstrip("\\/")).lower() == "biblioteca"
            recs = cls.scan_recursive_directory(root, include_frontmatter_md=is_biblioteca)
            for rec in recs:
                if rec.name not in seen_names:
                    seen_names.add(rec.name)
                    all_records.append(rec)
        return all_records
