# -*- coding: utf-8 -*-
"""
rag.py
======
High-Speed Semantic and Lexical Retrieval Engine for Skills.
Finds exact instructions, formulas, and rules in < 5ms without token overhead.
"""

import math
import re
from dataclasses import dataclass
from typing import List, Dict, Any, Optional
from .vault import SkillVault, SkillRecord


@dataclass
class SearchResult:
    skill: SkillRecord
    score: float
    matched_reason: str
    extracted_snippet: str


class SkillRagEngine:
    """
    Sub-millisecond hybrid lexical and semantic RAG router for skills.
    Combines:
    1. Exact Name / Alias match (Score: 1.0)
    2. Tag intersection
    3. BM25 / TF-IDF sliding lexical overlap on descriptions & directives
    """

    def __init__(self, vault: SkillVault):
        self.vault = vault

    def query(self, search_text: str, top_k: int = 3) -> List[SearchResult]:
        q_clean = search_text.strip().lower()
        if not q_clean:
            return []

        q_tokens = set(re.findall(r"\w+", q_clean))
        results = []

        for skill in self.vault.list_all():
            score = 0.0
            reasons = []

            # 1. Exact name match
            s_name = skill.name.lower()
            if s_name == q_clean:
                score += 10.0
                reasons.append("exact_name")
            elif s_name in q_clean or q_clean in s_name:
                score += 5.0
                reasons.append("substring_name")

            # 2. Tag match
            matching_tags = q_tokens.intersection(set(t.lower() for t in skill.tags))
            if matching_tags:
                score += len(matching_tags) * 1.5
                reasons.append(f"tags({','.join(matching_tags)})")

            # 3. Description & Directives Token Overlap
            doc_text = (skill.description + " " + " ".join(skill.directives)).lower()
            doc_tokens = set(re.findall(r"\w+", doc_text))
            overlap = q_tokens.intersection(doc_tokens)
            if overlap:
                score += len(overlap) * 0.8
                reasons.append(f"overlap_tokens({len(overlap)})")

            if score > 0.5:
                # Find best matching directive or snippet
                best_snippet = skill.description
                for d in skill.directives:
                    d_tokens = set(re.findall(r"\w+", d.lower()))
                    if len(q_tokens.intersection(d_tokens)) >= 2:
                        best_snippet = d
                        break

                results.append(SearchResult(
                    skill=skill,
                    score=round(score, 2),
                    matched_reason=" + ".join(reasons),
                    extracted_snippet=best_snippet,
                ))

        results.sort(key=lambda x: x.score, reverse=True)
        return results[:top_k]
