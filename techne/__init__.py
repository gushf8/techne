# -*- coding: utf-8 -*-
"""
TECHNE
======
Zero-Overhead Semantic Skill & Directive RAG Engine for AI Agents & IDEs.
Consolidates loose SKILL.md folders into an ultra-dense, searchable JSON memory vault.
"""

__version__ = "1.0.0"
__author__ = "Gustavo Fernando Huaman Fernandez"
__license__ = "MIT"

from .vault import SkillVault, SkillRecord
from .rag import SkillRagEngine
from .indexer import SkillMarkdownIndexer

__all__ = [
    "SkillVault",
    "SkillRecord",
    "SkillRagEngine",
    "SkillMarkdownIndexer",
]
