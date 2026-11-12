"""procpool: match splitting and per-worker shares (no GPU, no worker processes).

    python -I -m pytest py/python/deckbuild/test_procpool.py -q
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import procpool  # noqa: E402


def test_split_keeps_both_seats_together_and_covers_everything():
    matches = [(i, i + 1, s) for s in range(7) for i in (0, 1)]  # 7 pairings x 2 seats
    for n in (1, 2, 3, 8, 20):
        chunks = procpool.ArenaPool.split(matches, n)
        flat = sorted(i for c in chunks for i in c)
        assert flat == list(range(len(matches)))
        assert len(chunks) == min(n, 7)
        for c in chunks:
            for i in c:
                assert (i ^ 1) in c  # seat partner (2p <-> 2p+1) in the same chunk


def test_split_is_deterministic_and_odd_tail():
    m = list(range(5))
    assert procpool.ArenaPool.split(m, 2) == procpool.ArenaPool.split(m, 2) == [[0, 1, 4], [2, 3]]
    assert procpool.ArenaPool.split([], 3) == []


def test_share():
    assert procpool.share(4, 256, 24) == (64, 6)
    assert procpool.share(8, 4, 2) == (1, 1)
    assert procpool.share(1, 100, 0)[0] == 100
    assert procpool.default_procs() >= 1
