---
name: techne
description: Motor de recuperacion semantica ultrarrapido (Skill-RAG) para consultar directivas, formulas y reglas exactas de las mas de 110 skills del sistema directamente desde un JSON unificado en memoria sin sobrecargar el contexto de tokens.
---

# TECHNE: Motor Semántico de Skill-RAG y Memoria de Habilidades

## 1. Misión
Permite a los agentes de IA consultar en segundo plano las instrucciones exactas, directivas metodológicas y plantillas de código de cualquier habilidad del ecosistema (114+ skills indexadas) sin necesidad de cargar carpetas completas ni saturar el contexto de la conversación.

## 2. Herramientas MCP Disponibles

### A. `techne_query_skills`
Búsqueda híbrida (BM25 + etiquetas semánticas) en la base de datos `skills_vault.json`:
- **`query`**: Intención o frase de búsqueda (ej. "baremacion percentiles spss", "citas nativas word apa", "modelo logit stata").
- **`top_k`**: Cantidad de directivas coincidentes (por defecto 3).
- **Costo**: ~10 tokens vs 25,000 tokens de prompt.

### B. `techne_get_skill_directive`
Obtiene las directivas completas o una plantilla específica de una skill determinada:
- **`skill_name`**: Nombre canónico de la skill (ej. `citar_apa`, `spss_baremacion`, `tablas_profesionales_word`).
- **`template_key`**: Identificador de la plantilla o snippet deseado.

### C. `techne_sync_local_skills`
Escanea la carpeta de skills (`~/.gemini/config/skills/`) y sincroniza todas las carpetas `SKILL.md` en el catálogo maestro `skills_vault.json` de forma determinista y en menos de 1 segundo.

### D. `techne_register_skill`
Registra una habilidad o directiva directamente en la memoria JSON sin crear carpetas sueltas en el disco.
