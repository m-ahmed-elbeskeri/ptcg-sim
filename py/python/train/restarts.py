"""Go-Explore-style restarts: start a fraction of new learner games from archived "interesting" positions.

Off unless the config has a `restarts` block with prob > 0 (top level, next to `ppo`):

    restarts: {prob: 0.15, archive: 20000, min_turn: 2, descriptor: generic, weight_rare: 1.0, weight_surprise: 1.0}

How it works (ppo.Runner calls the hooks; nothing here is deck-specific and no reward is changed):
  * visit counts: every rollout step, the positions of `count_sample` random envs (default 512; all when fewer) are mapped to a generic CELL (descriptor below) from
    VecEnv.cell_features() (acting seat's view) and the cell's visit count n_c is incremented.
  * capture: `capture` learner rows per step (default 8) with turn >= min_turn (not in setup) are snapshotted
    (VecEnv.snapshot(), zlib-compressed: ~1 KB each), picked with probability ~ 1/sqrt(n_c) (rare cells first),
    together with the learner's value estimate v (P(acting seat wins)) at that moment. They wait in a per-env
    pending list until their game ends; the outcome z for the snapshot's owner (1 win / 0 loss / 0.5 draw) then
    gives surprise = |z - v|, and the entry goes into the archive (games that never end are never archived).
  * archive: cells -> up to `per_cell` entries (default 4; a full cell replaces its least surprising entry when the
    new one is more surprising). Bounded by `archive` entries in total: over the cap, the least surprising entry of
    the most crowded cell is dropped.
  * restart: when a learner game ends (VecEnv step done), with probability `prob` the env's next game is restored
    from an archive entry instead of the freshly dealt one (VecEnv.restore: exact position, cards hidden from BOTH
    seats re-dealt with a new seed, RNG re-seeded). The cell is drawn with weight
        weight_rare * r_c / mean(r) + weight_surprise * s_c / mean(s) + 0.05,   r_c = 1 / sqrt(n_c), s_c = mean surprise
    then an entry of the cell with weight 0.1 + surprise. The learner seat is the snapshot's owner (the seat that
    was acting when it was taken); the opponent comes from the league as usual (a snapshot / bot seat is put on the
    other seat; self-play games stay self-play). Opponents with a deck rule (exploiters through ppo.Dealer) never get
    a restart, so deck rules still hold. Visiting a cell by restart also increments n_c.
    PPO treats a restored game like any other episode (GAE from its first decision; no special-casing).

Cell descriptor `generic` (all from cell_features, own = acting seat):
    (own deck = canonical deck-list index (repeats from deck_weights merged), own turn number (turn+1)//2 capped at
     12, prize difference opp_left - own_left clipped to [-3, 3], own Basic / Stage 1 / Stage 2 in play each capped
     at 3, Energy attached to own Pokemon bucketed {0, 1, 2, 3-4, 5-7, 8+}, own hand bucketed {0-2, 3-5, 6-8, 9+},
     opponent evolved Pokemon capped at 2)
`descriptor: nodeck` drops the deck id (cells pooled over decks).
"""
import zlib

import numpy as np

E_EDGES = np.array([1, 2, 3, 5, 8])  # energy buckets: 0 | 1 | 2 | 3-4 | 5-7 | 8+
H_EDGES = np.array([3, 6, 9])  # hand buckets: 0-2 | 3-5 | 6-8 | 9+


class RestartArchive:
    def __init__(self, cfg, env, seed=0):
        self.prob = float(cfg.get("prob", 0.15))
        self.cap = int(cfg.get("archive", 20000))
        self.min_turn = int(cfg.get("min_turn", 2))
        self.descriptor = cfg.get("descriptor", "generic")
        if self.descriptor not in ("generic", "nodeck"):
            raise SystemExit(f"restarts.descriptor: {self.descriptor!r} (generic | nodeck)")
        self.w_rare = float(cfg.get("weight_rare", 1.0))
        self.w_surp = float(cfg.get("weight_surprise", 1.0))
        self.capture = int(cfg.get("capture", 8))
        self.per_cell = int(cfg.get("per_cell", 4))
        self.min_size = int(cfg.get("min_size", 64))  # no restarts before the archive holds this many entries
        self.level = int(cfg.get("zlib", 1))
        self.refresh = max(1, int(cfg.get("refresh", 8)))
        self.max_visits = int(cfg.get("max_visits", 1_000_000))
        self.count_sample = max(1, int(cfg.get("count_sample", 512)))  # envs whose cells are counted per step  # visit-count table bound (~100 MB at 1M cells)
        self.rng = np.random.default_rng(seed + 9191)
        self.seed = int(seed) * 1000003
        # canonical deck index per env deck id (deck_weights lists a deck several times)
        paths = list(env.deck_paths)
        first = {}
        self.canon = np.array([first.setdefault(p, i) for i, p in enumerate(paths)], np.int64)
        self.N = env.n_envs
        self.visits = {}  # cell -> n_c
        self.cells = {}  # cell -> list of [blob, owner, surprise]
        self.size = 0
        self.pending = [[] for _ in range(self.N)]  # per env: (cell, blob, owner, v) of the running game
        self.stat = {"started": 0, "restored": 0, "archived": 0, "surprise_sum": 0.0, "surprise_n": 0}
        self.n_restore_calls = 0

    # ------------------------------------------------------------------ cells
    def keys(self, f):
        """Cell keys (int64, one per row) of cell_features rows f (n, 18)."""
        own_turn = np.minimum((f[:, 2] + 1) // 2, 12)
        pdiff = np.clip(f[:, 4] - f[:, 3], -3, 3) + 3
        b, s1, s2 = (np.minimum(f[:, k], 3) for k in (5, 6, 7))
        e = np.searchsorted(E_EDGES, f[:, 8], side="right")
        h = np.searchsorted(H_EDGES, f[:, 9], side="right")
        oe = np.minimum(f[:, 13], 2)
        k = own_turn
        for v, r in ((pdiff, 7), (b, 4), (s1, 4), (s2, 4), (e, 6), (h, 4), (oe, 3)):
            k = k * r + v
        if self.descriptor == "generic":
            k = k + (self.canon[np.clip(f[:, 0], 0, len(self.canon) - 1)] + 1) * 10_000_000
        return k.astype(np.int64)

    # ------------------------------------------------------------------ rollout hooks
    def on_step(self, env, learner_rows, value_fn):
        """Before env.step(): count the cells of `count_sample` random envs (all envs when n_envs <= count_sample) and
        snapshot `capture` of their learner rows (rare cells first). learner_rows: bool (N,) rows whose actor is the
        learner. value_fn(rows) -> numpy P(actor wins) of those env rows."""
        N = len(learner_rows)
        S = np.arange(N) if N <= self.count_sample else np.sort(self.rng.choice(N, self.count_sample, replace=False))
        f = env.cell_features(S.tolist())
        k = self.keys(f)
        u, c = np.unique(k, return_counts=True)
        vis = self.visits
        for a, n in zip(u.tolist(), c.tolist()):
            vis[a] = vis.get(a, 0) + n
        if len(vis) > self.max_visits:  # bound the count table: halve every count, drop the cells that reach 0
            self.visits = vis = {q: n // 2 for q, n in vis.items() if n > 1}
        ok = learner_rows[S] & (f[:, 2] >= self.min_turn) & (f[:, 17] != 3) & (f[:, 17] != 4)
        cand = np.nonzero(ok)[0]  # positions in S
        if not len(cand) or self.capture <= 0:
            return
        w = np.array([vis.get(x, 1) for x in k[cand].tolist()], np.float64) ** -0.5
        m = min(self.capture, len(cand))
        pick = np.sort(self.rng.choice(cand, size=m, replace=False, p=w / w.sum()))
        envs = S[pick]
        v = value_fn(envs)
        blobs = env.snapshot(envs.tolist())
        for j, (q, i) in enumerate(zip(pick.tolist(), envs.tolist())):
            p = self.pending[i]
            if len(p) >= 4:  # keep at most 4 per game: replace a random one
                p.pop(int(self.rng.integers(0, len(p))))
            p.append((int(k[q]), zlib.compress(blobs[j], self.level), int(f[q, 16]), float(v[j])))

    def on_done(self, ids, winner):
        """Games of envs `ids` ended with `winner` (0/1 seat, 2 draw): archive their pending captures."""
        for i, w in zip(ids.tolist(), winner.tolist()):
            for cell, blob, owner, v in self.pending[i]:
                z = 0.5 if w == 2 else float(w == owner)
                self._add(cell, blob, owner, abs(z - v))
            self.pending[i] = []

    def _add(self, cell, blob, owner, s):
        self.stat["archived"] += 1
        self.stat["surprise_sum"] += s
        self.stat["surprise_n"] += 1
        lst = self.cells.setdefault(cell, [])
        if len(lst) >= self.per_cell:
            j = min(range(len(lst)), key=lambda q: lst[q][2])
            if lst[j][2] < s:
                lst[j] = [blob, owner, s]
            return
        lst.append([blob, owner, s])
        self.size += 1
        while self.size > self.cap:
            big = max(self.cells.values(), key=len)
            j = min(range(len(big)), key=lambda q: big[q][2])
            big.pop(j)
            self.size -= 1
            if not big:
                self.cells = {c: v for c, v in self.cells.items() if v}

    def choose(self, n):
        """n restarts: lists of (blob bytes, owner seat), or [] when the archive is still too small."""
        if n <= 0 or self.size < self.min_size:
            return []
        # cell weights are rebuilt every `refresh` calls (a pass over all cells is ~10 ms at 20k cells)
        self._calls = getattr(self, "_calls", 0) + 1
        if getattr(self, "_w", None) is None or self._calls % self.refresh == 0:
            cl = [c for c, v in self.cells.items() if v]
            r = np.array([self.visits.get(c, 1) for c in cl], np.float64) ** -0.5
            s = np.array([sum(e[2] for e in self.cells[c]) / len(self.cells[c]) for c in cl])
            w = 0.05 + self.w_rare * r / max(r.mean(), 1e-9) + self.w_surp * s / max(s.mean(), 1e-9)
            self._cl, self._w = cl, w / w.sum()
        cl = self._cl
        idx = self.rng.choice(len(cl), size=n, p=self._w)
        out = []
        for q in idx.tolist():
            c = cl[q]
            lst = self.cells.get(c)
            if not lst:  # evicted since the weights were built
                continue
            ws = np.array([0.1 + e[2] for e in lst])
            e = lst[int(self.rng.choice(len(lst), p=ws / ws.sum()))]
            self.visits[c] = self.visits.get(c, 0) + 1
            out.append((zlib.decompress(e[0]), e[1]))
        return out

    def plan(self, n_done):
        """How many of n_done ending games restart (Bernoulli(prob) each); returns a bool mask."""
        self.stat["started"] += n_done
        if self.size < self.min_size:
            return np.zeros(n_done, bool)
        return self.rng.random(n_done) < self.prob

    def restore(self, env, ids, picks):
        """Restore envs `ids` from `picks` (choose()); returns the bool mask of envs actually restored."""
        if not len(ids):
            return np.zeros(0, bool)
        self.n_restore_calls += 1
        ok = np.asarray(env.restore([int(i) for i in ids], [b for b, _ in picks], seed=self.seed + self.n_restore_calls), bool)
        for i in np.asarray(ids)[ok].tolist():
            self.pending[i] = []
        self.stat["restored"] += int(ok.sum())
        return ok

    def pop_stats(self):
        st = self.stat
        out = {
            "restart_frac": st["restored"] / max(1, st["started"]),
            "archive_size": self.size,
            "cells": sum(1 for v in self.cells.values() if v),
            "cells_seen": len(self.visits),
            "mean_surprise": st["surprise_sum"] / st["surprise_n"] if st["surprise_n"] else 0.0,
        }
        self.stat = {"started": 0, "restored": 0, "archived": 0, "surprise_sum": 0.0, "surprise_n": 0}
        return out


def make_restarts(cfg, env, seed=0):
    """A RestartArchive when cfg (the config's `restarts` block) is on (prob > 0), else None."""
    if not cfg or float(cfg.get("prob", 0.0)) <= 0 or cfg.get("enabled", True) is False:
        return None
    return RestartArchive(cfg, env, seed)


def lam_at(pc, u):
    """GAE lambda at learner update u: ppo.lam, or ppo.lam_schedule {start, end, updates, from: 0} ramped linearly
    from `start` at update `from` to `end` at `from + updates` (constant after)."""
    s = pc.get("lam_schedule")
    if not s:
        return pc["lam"]
    a, b = float(s.get("start", pc["lam"])), float(s["end"])
    t = (u - int(s.get("from", 0))) / max(1, int(s.get("updates", 1)))
    return a + (b - a) * min(1.0, max(0.0, t))
