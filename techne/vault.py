# -*- coding: utf-8 -*-
"""
vault.py
========
Persistent JSON Vault for Skills, Directives, Rules, and Code Templates.
"""

import json
import os
import time
from dataclasses import dataclass, asdict, field
from typing import List, Dict, Any, Optional


@dataclass
class SkillRecord:
    name: str
    description: str
    category: str = "general"
    tags: List[str] = field(default_factory=list)
    directives: List[str] = field(default_factory=list)
    templates: Dict[str, str] = field(default_factory=dict)
    full_markdown: str = ""
    source_path: str = ""
    updated_at: float = field(default_factory=time.time)

    def to_dict(self) -> Dict[str, Any]:
        return asdict(self)

    @classmethod
    def from_dict(cls, data: Dict[str, Any]) -> "SkillRecord":
        return cls(**data)


class SkillVault:
    """
    Manages the centralized JSON database of indexed skills.
    Fast memory caching with safe atomic disk persistence.
    """

    def __init__(self, vault_path: Optional[str] = None):
        if vault_path is None:
            # Default to user's config directory
            appdata = os.environ.get("APPDATA", "")
            base = os.path.expanduser("~/.gemini/config")
            os.makedirs(base, exist_ok=True)
            self.vault_path = os.path.join(base, "skills_vault.json")
        else:
            self.vault_path = vault_path

        self.skills: Dict[str, SkillRecord] = {}
        self.load()

    def load(self) -> None:
        if os.path.exists(self.vault_path):
            try:
                with open(self.vault_path, "r", encoding="utf-8") as f:
                    data = json.load(f)
                    for item in data.get("skills", []):
                        rec = SkillRecord.from_dict(item)
                        self.skills[rec.name] = rec
            except Exception as e:
                print(f"[WARN] Failed to load skill vault from {self.vault_path}: {e}")

    def save(self) -> None:
        data = {
            "version": "1.0.0",
            "count": len(self.skills),
            "updated_at": time.time(),
            "skills": [s.to_dict() for s in self.skills.values()],
        }
        tmp_path = self.vault_path + ".tmp"
        with open(tmp_path, "w", encoding="utf-8") as f:
            json.dump(data, f, indent=2, ensure_ascii=False)
        os.replace(tmp_path, self.vault_path)

    def upsert(self, skill: SkillRecord) -> None:
        skill.updated_at = time.time()
        self.skills[skill.name] = skill

    def get(self, name: str) -> Optional[SkillRecord]:
        return self.skills.get(name)

    def list_all(self) -> List[SkillRecord]:
        return list(self.skills.values())

    def count(self) -> int:
        return len(self.skills)
