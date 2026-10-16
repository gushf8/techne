# -*- coding: utf-8 -*-
"""
test_techne.py
==============
Unit tests for TECHNE Engine.
"""

import os
import tempfile
import unittest
from techne.vault import SkillVault, SkillRecord
from techne.rag import SkillRagEngine
from techne.indexer import SkillMarkdownIndexer


class TestTechne(unittest.TestCase):

    def setUp(self):
        self.temp_vault_file = tempfile.NamedTemporaryFile(suffix=".json", delete=False)
        self.temp_vault_file.close()
        self.vault = SkillVault(self.temp_vault_file.name)

        # Seed sample skills
        self.vault.upsert(SkillRecord(
            name="citar_apa_7",
            description="Guia para insertar citas bibliograficas nativas de Word en APA 7",
            category="academic",
            tags=["apa", "citar", "word", "xml"],
            directives=["- **Directiva 1**: Usar primer apellido y ano.", "- **Directiva 2**: Sin saltos de linea forzados."],
            templates={"snippet": "<b:Source>...</b:Source>"}
        ))
        self.vault.upsert(SkillRecord(
            name="spss_baremacion",
            description="Genera sintaxis SPSS para baremacion de dimensiones y percentiles",
            category="statistics",
            tags=["spss", "baremacion", "percentiles", "likert"],
            directives=["- **Calculo**: P33 y P66 para niveles Bajo Medio y Alto."],
        ))
        self.rag = SkillRagEngine(self.vault)

    def tearDown(self):
        if os.path.exists(self.temp_vault_file.name):
            os.remove(self.temp_vault_file.name)

    def test_vault_upsert_and_retrieve(self):
        s = self.vault.get("citar_apa_7")
        self.assertIsNotNone(s)
        self.assertEqual(s.name, "citar_apa_7")
        self.assertEqual(len(s.directives), 2)

    def test_rag_query_by_keywords(self):
        results = self.rag.query("como hacer baremacion con percentiles en spss", top_k=1)
        self.assertEqual(len(results), 1)
        self.assertEqual(results[0].skill.name, "spss_baremacion")
        self.assertIn("percentiles", results[0].extracted_snippet.lower())

    def test_rag_query_by_apa(self):
        results = self.rag.query("citas bibliograficas apa word", top_k=1)
        self.assertEqual(len(results), 1)
        self.assertEqual(results[0].skill.name, "citar_apa_7")


if __name__ == "__main__":
    unittest.main()
