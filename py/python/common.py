"""Shared helpers for the ptcg_py example scripts."""
import glob
import os
import sys

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
PY_DIR = os.path.join(ROOT, "py")
if PY_DIR not in sys.path:
    sys.path.insert(0, PY_DIR)

import ptcg_py  # noqa: E402


def default_pool():
    return os.path.join(ROOT, "data", "real_cards.json")


def default_decks(pattern="decks/real/**/*.txt"):
    return sorted(glob.glob(os.path.join(ROOT, pattern), recursive=True))
