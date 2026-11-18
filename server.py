# -*- coding: utf-8 -*-
"""
server.py
=========
Root entry point runner for TECHNE FastMCP server.
Forwards directly to techne.server.mcp.
"""
import os
import sys

# Ensure techne package can be resolved
CURRENT_DIR = os.path.dirname(os.path.abspath(__file__))
if CURRENT_DIR not in sys.path:
    sys.path.insert(0, CURRENT_DIR)

from techne.server import mcp, techne_query_skills, techne_get_skill_directive, techne_sync_local_skills, techne_register_skill

if __name__ == "__main__":
    mcp.run()
