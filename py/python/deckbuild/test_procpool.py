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


def _write(d, name, text):
    os.makedirs(d, exist_ok=True)
    with open(os.path.join(d, name), "w") as f:
        f.write(text)


def test_cgroup_cores_v2_and_v1(tmp_path):
    r = str(tmp_path / "v2")
    _write(r, "cpu.max", "2304000 100000")
    assert procpool._cgroup_cores(r) == 24  # ceil(23.04)
    _write(r, "cpu.max", "max 100000")
    assert procpool._cgroup_cores(r) is None
    r1 = str(tmp_path / "v1")
    _write(os.path.join(r1, "cpu"), "cpu.cfs_quota_us", "400000")
    _write(os.path.join(r1, "cpu"), "cpu.cfs_period_us", "100000")
    assert procpool._cgroup_cores(r1) == 4
    _write(os.path.join(r1, "cpu"), "cpu.cfs_quota_us", "-1")
    assert procpool._cgroup_cores(r1) is None
    assert procpool._cgroup_cores(str(tmp_path / "none")) is None


def test_cores_quota_env_and_cap(monkeypatch):
    monkeypatch.delenv("PTCG_CORES", raising=False)
    monkeypatch.setattr(procpool.os, "sched_getaffinity", lambda _: set(range(192)), raising=False)
    monkeypatch.setattr(procpool, "_cgroup_cores", lambda *a: 24)
    assert procpool.cores() == 24
    assert procpool.default_procs() == 8
    assert procpool.share(8, 192) == (24, 3)
    monkeypatch.setattr(procpool, "_cgroup_cores", lambda *a: None)
    assert procpool.cores() == 192
    assert procpool.default_procs() == procpool.MAX_DEFAULT_PROCS  # capped (CUDA context + net per worker)
    monkeypatch.setenv("PTCG_CORES", "6")
    assert procpool.cores() == 6 and procpool.default_procs() == 2
