"""Information Set MCTS (single-observer, open-loop) with network-guided pUCT, re-determinized per simulation.

`mode=is` of the search player (`puct.PUCT` is `mode=det`). For each real env that must move:

* `SearchPool.set_roots` stores the env's position and the acting (root) seat's decklist posterior once.
* Every simulation samples a FRESH world from the root seat's information (`SearchPool.sample(root, seed)`):
  the opponent's hidden cards from the decklist posterior, the root seat's own unknown deck order / Prizes
  re-dealt, and a fresh game RNG. Every draw, shuffle and coin flip inside the simulation comes from that
  world, so chance outcomes after the root differ across simulations (no fixed imagined future, no strategy
  fusion over chance) and are identical when the same seed is replayed.
* One tree per env, keyed by action sequence (open loop): a node is (parent, action identity, acting seat);
  its edge statistics are pooled over every world that passed through it. Actions are identified across
  worlds by `SearchPool.sample/advance`'s `keys` (verb + card id + target, not hand indices: see search.rs).
* Legal sets differ across worlds (the root seat's draws, the opponent's sampled hand), so selection uses
  availability counts (ISMCTS): each edge counts the visits of its node in which it was legal, and
  score(a) = Q(a) + c * P'(a) * sqrt(avail(a)) / (1 + N(a)), with P' the prior renormalised over the
  actions legal in THIS world. When every action is always legal, avail(a) = N(node) + 1 (plain pUCT).
* Expansion / evaluation: a simulation stops at a node it reaches for the first time, or at a known node
  whose world has an action the tree has no prior for ("novel"); that world is encoded from its acting seat's
  view (opponent nodes: the opponent's sampled hand and list) and evaluated by the net: the priors of new keys
  come from it, its value (P(acting seat wins)) is backed up. Terminal worlds score 1 / 0 / 0.5 exactly.
* Lockstep batching: all envs' simulations (`leaves` per env per wave, virtual loss: N is counted at
  selection, W at backup) descend together, one Rust `advance` per depth level and one batched net forward
  per wave.
"""
import math
import time

import numpy as np

_MASK64 = (1 << 64) - 1


def _mix(*xs):
    """Deterministic 63-bit seed from ints (splitmix-style)."""
    h = 0x9E3779B97F4A7C15
    for x in xs:
        h = (h ^ (int(x) & _MASK64)) * 0xBF58476D1CE4E5B9 & _MASK64
        h ^= h >> 31
        h = h * 0x94D049BB133111EB & _MASK64
        h ^= h >> 29
    return h >> 1


class Node:
    __slots__ = ("seat", "vsum", "vcnt", "edges", "children")

    def __init__(self, seat):
        self.seat = int(seat)
        self.vsum = 0.0
        self.vcnt = 0
        self.edges = {}  # key -> [P, N, W, avail]
        self.children = {}  # (key, seat) -> Node


class ISPUCT:
    def __init__(self, pool, net, sims=128, c_puct=1.25, fpu=0.0, dirichlet=0.0, dir_eps=0.25, leaves=1, temp=0.0, seed=0):
        self.pool = pool
        self.net = net
        self.sims = sims
        self.c = c_puct
        self.fpu = fpu
        self.dirichlet = dirichlet
        self.dir_eps = dir_eps
        self.leaves = max(1, leaves)
        self.temp = temp
        self.rng = np.random.default_rng(seed)
        self.calls = 0
        self.stats = {"moves": 0, "searched": 0, "seconds": 0.0, "nodes": 0, "waves": 0, "depth": 0, "sims": 0}

    @staticmethod
    def _key_index(keys_row, n):
        """key -> first action index of this world (identical keys = the same move, e.g. two copies of a card)."""
        m = {}
        for i in range(n):
            k = int(keys_row[i])
            if k not in m:
                m[k] = i
        return m

    def _eval_into(self, node, keys_row, n, probs, value):
        node.vsum += float(value)
        node.vcnt += 1
        # this world's prior per key (identical keys, e.g. two copies of a card in hand, add up)
        pk = {}
        for i in range(n):
            k = int(keys_row[i])
            pk[k] = pk.get(k, 0.0) + float(probs[i])
        ed = node.edges
        for k, p in pk.items():
            if k not in ed:  # priors come from the first world in which the key was legal here
                ed[k] = [p, 0.0, 0.0, 0.0]

    def _select(self, node, kmap):
        """Pick a key among the ones legal in this world; updates availability and applies the virtual visit."""
        ed = node.edges
        q0 = node.vsum / max(node.vcnt, 1) - self.fpu
        psum = 0.0
        for k in kmap:
            psum += ed[k][0]
        psum = psum if psum > 0 else 1.0
        best, bk = -1e30, None
        c = self.c
        for k in kmap:
            e = ed[k]
            e[3] += 1.0
            q = e[2] / e[1] if e[1] > 0 else q0
            s = q + c * (e[0] / psum) * math.sqrt(e[3]) / (1.0 + e[1])
            if s > best:
                best, bk = s, k
        ed[bk][1] += 1.0  # visit counted now (virtual loss until backup adds W)
        return bk

    def search(self, env, env_ids, seed=None, alt=None):
        """Choose a move for every env in env_ids (their acting seats). Returns (actions int64, info with the
        root visit counts per env over its action indices). alt: search from an alternative true game the
        root seat cannot tell apart from the real one (`SearchPool.set_roots`, leak tests)."""
        t0 = time.perf_counter()
        env_ids = [int(i) for i in env_ids]
        E, L = len(env_ids), self.leaves
        seed = self.calls * 1000003 + 17 if seed is None else int(seed)
        self.calls += 1
        pool = self.pool
        pool.clear()
        pool.set_roots(env, env_ids, alt)
        rid = np.arange(E, dtype=np.int64)
        # root: one world per env, evaluated once (the root seat's own view is the same in every world)
        hs, ki = pool.sample(rid, [_mix(seed, e, 0xA11CE) for e in range(E)])
        obs = pool.observe(hs)
        probs, value = self.net(obs)
        roots = [Node(s) for s in obs["seat"]]
        root_kmap = []
        nact = obs["n_actions"]
        root_keys = [np.asarray(ki["keys"][e][: int(nact[e])]).copy() for e in range(E)]
        for e in range(E):
            n = int(nact[e])
            self._eval_into(roots[e], ki["keys"][e], n, probs[e], value[e])
            root_kmap.append(self._key_index(ki["keys"][e], n))
            if self.dirichlet > 0 and len(root_kmap[e]) > 1:
                ks = list(root_kmap[e])
                noise = self.rng.dirichlet([self.dirichlet] * len(ks))
                for k, z in zip(ks, noise):
                    ed = roots[e].edges[k]
                    ed[0] = (1 - self.dir_eps) * ed[0] + self.dir_eps * z
        pool.free(hs)
        live = [e for e in range(E) if len(root_kmap[e]) > 1]
        waves = 0
        nodes = E
        depth_tot = 0
        n_sims = 0
        if live:
            W = math.ceil(self.sims / L)
            for w in range(W):
                waves += 1
                wenv = [e for e in live for _ in range(L)]
                seeds = [_mix(seed, e, w, j) for e in live for j in range(L)]
                hs, ki = pool.sample(np.asarray(wenv, np.int64), seeds)
                M = len(wenv)
                n_sims += M
                node = [roots[e] for e in wenv]
                path = [[] for _ in range(M)]
                val0 = np.zeros(M, np.float64)
                hw = [int(h) for h in hs]
                leaf = []  # (world, node, keys, n) to evaluate
                act_w = list(range(M))  # worlds still descending (rows of ki follow act_w)
                while act_w:
                    keys, na, seat, term, win = ki["keys"], ki["n_actions"], ki["seat"], ki["terminal"], ki["winner"]
                    cont_w, cont_a = [], []
                    for r, wi in enumerate(act_w):
                        if term[r]:
                            wv = int(win[r])
                            val0[wi] = 1.0 if wv == 0 else (0.0 if wv == 1 else 0.5)
                            continue
                        nd = node[wi]
                        if nd is None:  # stepped into a (parent, key, seat) child the tree does not have yet
                            pn, pk = path[wi][-1]
                            nd = pn.children[(pk, int(seat[r]))] = Node(seat[r])
                            node[wi] = nd
                            nodes += 1
                        n = int(na[r])
                        kmap = self._key_index(keys[r], n)
                        if nd.vcnt == 0 or any(k not in nd.edges for k in kmap):
                            leaf.append((wi, nd, keys[r], n))
                            continue
                        k = self._select(nd, kmap)
                        path[wi].append((nd, k))
                        cont_w.append(wi)
                        cont_a.append(kmap[k])
                    if not cont_w:
                        break
                    ki = pool.advance(np.asarray([hw[wi] for wi in cont_w], np.int64), np.asarray(cont_a, np.int64))
                    for r, wi in enumerate(cont_w):
                        if not ki["terminal"][r]:
                            pn, pk = path[wi][-1]
                            node[wi] = pn.children.get((pk, int(ki["seat"][r])))
                    act_w = cont_w
                if leaf:
                    o2 = pool.observe(np.asarray([hw[wi] for wi, _, _, _ in leaf], np.int64))
                    p2, v2 = self.net(o2)
                    for j, (wi, nd, kr, n) in enumerate(leaf):
                        self._eval_into(nd, kr, n, p2[j], v2[j])
                        val0[wi] = v2[j] if nd.seat == 0 else 1.0 - v2[j]
                for wi in range(M):
                    v = val0[wi]
                    depth_tot += len(path[wi])
                    for nd, k in path[wi]:
                        nd.edges[k][2] += v if nd.seat == 0 else 1.0 - v
                pool.free(hs)
        # play the most visited root action (ties: prior)
        acts = np.zeros(E, np.int64)
        visits = []
        # search value of each root (P(root seat wins) = visit-weighted mean of its edges' Q; the net value when
        # nothing was searched) and the root key rows (identical keys = the same move: distill_worker spreads a
        # key's visits over its copies)
        sval = np.zeros(E, np.float32)
        for e in range(E):
            ed = roots[e].edges
            n_tot = sum(v[1] for v in ed.values())
            sval[e] = sum(v[2] for v in ed.values()) / n_tot if n_tot > 0 else roots[e].vsum / max(roots[e].vcnt, 1)
        for e in range(E):
            km = root_kmap[e]
            n = int(nact[e])
            Nv = np.zeros(max(n, 1), np.float32)
            pri = np.zeros(max(n, 1), np.float32)
            for k, i in km.items():
                Nv[i] = roots[e].edges[k][1]
                pri[i] = roots[e].edges[k][0]
            if len(km) <= 1:
                acts[e] = 0
            elif self.temp > 0:
                pv = Nv ** (1.0 / self.temp)
                pv = pv / pv.sum() if pv.sum() > 0 else pri / pri.sum()
                acts[e] = int(self.rng.choice(len(pv), p=pv))
            else:
                acts[e] = int(np.lexsort((pri, Nv))[-1])
            visits.append(Nv)
        dt = time.perf_counter() - t0
        st = self.stats
        st["moves"] += E
        st["searched"] += len(live)
        st["seconds"] += dt
        st["nodes"] += nodes
        st["waves"] += waves
        st["depth"] += depth_tot
        st["sims"] += n_sims
        pool.clear()
        return acts, {"visits": visits, "root_value": np.array([r.vsum / max(r.vcnt, 1) for r in roots], np.float32), "seconds": dt,
                      "search_value": sval, "root_keys": root_keys, "root_seat": np.asarray(obs["seat"]).copy()}
