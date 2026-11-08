"""Network-guided pUCT over determinized copies (AlphaZero-style search for imperfect information).

This is `mode=det` (one fixed determinization per tree). `ismcts.ISPUCT` (`mode=is`) re-determinizes per
simulation over one open-loop tree per env; `NetEval` is shared by both.

For each real env that must move, `ptcg_py.SearchPool.spawn` makes `dets` determinized copies of the position
from the acting seat's view (opponent's hidden cards sampled from the decklist posterior, own unknown cards
re-dealt, game RNG re-seeded). One pUCT tree is grown per copy; the root visit counts of all copies of an env
are summed and the most visited action is played (perfect-information Monte Carlo / ensemble determinization).

Nodes are states (a copy's transitions are deterministic: its RNG is part of the state, so every draw and coin
flip in the tree is one fixed sample of the chance outcomes; different determinizations sample different
outcomes, which is how chance is averaged). Every node is evaluated by the same network from the seat that
acts there: prior = softmax of the policy logits over its legal action tokens, value = sigmoid(value logit)
= P(that seat wins). Opponent nodes therefore use the opponent's own observation of the copy (its sampled hand
and sampled decklist), and backed-up values are flipped (1 - v) on edges chosen by the other seat. Turn
passing needs no special case: seats are read per node. Terminal copies are scored exactly (1 / 0 / 0.5).
Forced single-action decisions are stepped through inside Rust (skip_forced) and never become nodes.

All trees advance in lockstep, one leaf per tree per wave (optionally `leaves` > 1 with virtual loss), so each
wave is one Rust expand + one observe + one batched GPU forward over every tree of every env.

Selection: argmax_a Q(s,a) + c_puct * P(s,a) * sqrt(N(s) + 1) / (1 + N(s,a)), Q of an unvisited edge =
FPU = V_net(s) - fpu_reduction (s's own value estimate). Optional root Dirichlet noise.
"""
import math
import time

import numpy as np
import torch


class NetEval:
    """Batched policy/value evaluation of observe()-style dicts with a PTCGNet."""

    def __init__(self, model, device, max_batch=512, amp=True):
        self.model = model.eval()
        self.device = device
        self.max_batch = max_batch
        self.amp = amp and device.type == "cuda"
        self.calls = 0
        self.rows = 0
        self.seconds = 0.0

    @torch.no_grad()
    def __call__(self, obs, rows=None):
        """-> (probs (M, A) float32 numpy, zero past n_actions; value (M,) float32 = P(acting seat wins))."""
        t0 = time.perf_counter()
        if rows is None:
            rows = np.arange(len(obs["tok_len"]))
        M = len(rows)
        A = obs["act_mask"].shape[1]
        probs = np.zeros((M, A), np.float32)
        value = np.zeros(M, np.float32)
        if M == 0:
            return probs, value
        # sort by length so chunks pad little
        order = np.argsort(obs["tok_len"][rows], kind="stable")
        for s in range(0, M, self.max_batch):
            ch = order[s:s + self.max_batch]
            r = rows[ch]
            t = max(int(obs["tok_len"][r].max()), 1)
            a = max(int(obs["n_actions"][r].max()), 1)
            dev = self.device
            ti = torch.from_numpy(obs["tok_int"][r, :t]).to(dev, non_blocking=True).long()
            tf = torch.from_numpy(obs["tok_float"][r, :t]).to(dev, non_blocking=True)
            tl = torch.from_numpy(obs["tok_len"][r]).to(dev).long()
            ai = torch.from_numpy(obs["act_int"][r, :a]).to(dev, non_blocking=True).long()
            af = torch.from_numpy(obs["act_float"][r, :a]).to(dev, non_blocking=True)
            am = torch.from_numpy(obs["act_mask"][r, :a]).to(dev, non_blocking=True)
            with torch.autocast(dev.type, dtype=torch.bfloat16, enabled=self.amp):
                logits, v, _ = self.model(ti, tf, tl, ai, af, am)
            logits = logits.float()
            # rows with no legal action (never passed here by the search) would be all -inf
            p = torch.softmax(logits.masked_fill(~am, -1e9), -1)
            probs[ch, :a] = p.cpu().numpy()
            value[ch] = torch.sigmoid(v.float()).cpu().numpy()
        self.calls += 1
        self.rows += M
        self.seconds += time.perf_counter() - t0
        return probs, value


class Forest:
    """Flat node tables for many trees (rows = nodes, columns = action slots)."""

    def __init__(self, A, cap=4096):
        self.A = A
        self.n = 0
        self._alloc(cap)

    def _alloc(self, cap):
        A = self.A
        self.cap = cap
        self.P = np.zeros((cap, A), np.float32)
        self.N = np.zeros((cap, A), np.float32)
        self.W = np.zeros((cap, A), np.float32)
        self.child = np.full((cap, A), -1, np.int64)
        self.nact = np.zeros(cap, np.int64)
        self.seat = np.zeros(cap, np.int64)
        self.term = np.zeros(cap, bool)
        self.p0 = np.zeros(cap, np.float32)  # terminal: seat 0's score
        self.v = np.zeros(cap, np.float32)  # net value, P(node seat wins)
        self.Ns = np.zeros(cap, np.float32)
        self.handle = np.zeros(cap, np.int64)

    def _grow(self, need):
        if need <= self.cap:
            return
        old = {k: getattr(self, k) for k in ("P", "N", "W", "child", "nact", "seat", "term", "p0", "v", "Ns", "handle")}
        cap = max(need, 2 * self.cap)
        self._alloc(cap)
        for k, a in old.items():
            getattr(self, k)[: self.n] = a[: self.n]

    def add(self, handles, obs, probs, value):
        """Append nodes for `handles` (observe() rows aligned); returns their indices."""
        m = len(handles)
        self._grow(self.n + m)
        idx = np.arange(self.n, self.n + m)
        self.n += m
        self.handle[idx] = handles
        self.nact[idx] = obs["n_actions"]
        self.seat[idx] = obs["seat"]
        term = obs["terminal"]
        self.term[idx] = term
        w = obs["winner"]
        self.p0[idx] = np.where(w == 0, 1.0, np.where(w == 1, 0.0, 0.5))
        self.P[idx] = probs
        self.v[idx] = value
        return idx


class PUCT:
    def __init__(self, pool, net, sims=64, dets=4, c_puct=1.25, fpu=0.0, dirichlet=0.0, dir_eps=0.25, leaves=1, temp=0.0, seed=0):
        self.pool = pool
        self.net = net
        self.sims = sims
        self.dets = dets
        self.c = c_puct
        self.fpu = fpu
        self.dirichlet = dirichlet
        self.dir_eps = dir_eps
        self.leaves = max(1, leaves)
        self.temp = temp
        self.rng = np.random.default_rng(seed)
        self.calls = 0
        self.stats = {"moves": 0, "searched": 0, "seconds": 0.0, "nodes": 0, "waves": 0}

    # ------------------------------------------------------------------
    def _select(self, F, roots):
        """One descent per active tree. Returns (paths: list of (nodes, actions) per depth with tree ids,
        leaf_tree, leaf_parent, leaf_action, term_tree, term_node)."""
        cur = roots.copy()
        tree = np.arange(len(roots))
        path = []
        exp_t, exp_n, exp_a = [], [], []
        term_t, term_n = [], []
        depth = 0
        while len(cur):
            depth += 1
            Nn = F.N[cur]
            W = F.W[cur]
            q = np.where(Nn > 0, W / np.maximum(Nn, 1.0), (F.v[cur] - self.fpu)[:, None])
            u = self.c * F.P[cur] * np.sqrt(F.Ns[cur] + 1.0)[:, None] / (1.0 + Nn)
            s = q + u
            s[np.arange(F.A)[None, :] >= F.nact[cur][:, None]] = -np.inf
            a = s.argmax(1)
            path.append((tree, cur, a))
            ch = F.child[cur, a]
            new = ch < 0
            if new.any():
                exp_t.append(tree[new]); exp_n.append(cur[new]); exp_a.append(a[new])
            old = ~new
            ch = ch[old]
            tr = tree[old]
            t = F.term[ch]
            if t.any():
                term_t.append(tr[t]); term_n.append(ch[t])
            cur = ch[~t]
            tree = tr[~t]
            if depth > 400:  # cannot happen in practice (copies end after MAX_COPY_DECISIONS)
                break
        cat = lambda xs: np.concatenate(xs) if xs else np.zeros(0, np.int64)  # noqa: E731
        return path, cat(exp_t), cat(exp_n), cat(exp_a), cat(term_t), cat(term_n)

    def _backup(self, F, path, tree_val_seat0, mask_tree, vloss=0.0, sign=1.0):
        """Add one visit along each path of trees with mask_tree; value per tree given as seat-0 score."""
        for tree, nodes, acts in path:
            keep = mask_tree[tree]
            if not keep.any():
                continue
            n = nodes[keep]
            a = acts[keep]
            v0 = tree_val_seat0[tree[keep]]
            val = np.where(F.seat[n] == 0, v0, 1.0 - v0)
            np.add.at(F.N, (n, a), sign)
            np.add.at(F.W, (n, a), sign * val)
            np.add.at(F.Ns, n, sign)

    def search(self, env, env_ids, seed=None):
        """Choose a move for every env in env_ids (their acting seats). Returns (actions int64 (len,),
        info dict with root visit distributions per env)."""
        t0 = time.perf_counter()
        env_ids = [int(i) for i in env_ids]
        E, D = len(env_ids), self.dets
        seed = self.calls * 1000003 + 17 if seed is None else seed
        self.calls += 1
        pool = self.pool
        pool.clear()
        hs = pool.spawn(env, env_ids, D, seed)
        obs = pool.observe(hs)
        probs, value = self.net(obs)
        A = obs["act_mask"].shape[1]
        F = Forest(A, cap=max(1024, E * D * (self.sims + 2)))
        roots = F.add(hs, obs, probs, value)
        nact_root = F.nact[roots].reshape(E, D)
        if self.dirichlet > 0:
            for r in roots:
                k = int(F.nact[r])
                if k > 1:
                    F.P[r, :k] = (1 - self.dir_eps) * F.P[r, :k] + self.dir_eps * self.rng.dirichlet([self.dirichlet] * k)
        # trees worth searching: more than one legal action at the root
        live = F.nact[roots] > 1
        waves = 0
        if live.any():
            tr_roots = roots[live]
            n_tr = len(tr_roots)
            for w in range(self.sims):
                waves += 1
                # (leaves > 1: several descents per wave with a virtual loss on each path)
                paths, legs = [], []
                for li in range(self.leaves):
                    path, et, en, ea, tt, tn = self._select(F, tr_roots)
                    if self.leaves > 1 and li < self.leaves - 1:
                        # virtual loss: a visit with value 0 for the seat choosing each edge
                        for tree, nodes, acts in path:
                            np.add.at(F.N, (nodes, acts), 1.0)
                            np.add.at(F.Ns, nodes, 1.0)
                    paths.append(path)
                    legs.append((et, en, ea, tt, tn))
                if self.leaves > 1:
                    for path in paths[:-1]:
                        for tree, nodes, acts in path:
                            np.add.at(F.N, (nodes, acts), -1.0)
                            np.add.at(F.Ns, nodes, -1.0)
                for path, (et, en, ea, tt, tn) in zip(paths, legs):
                    val0 = np.zeros(n_tr, np.float32)
                    done = np.zeros(n_tr, bool)
                    if len(tt):
                        val0[tt] = F.p0[tn]
                        done[tt] = True
                    if len(et):
                        # an edge selected twice in one wave (leaves > 1) is expanded once
                        key = en * A + ea
                        _, first = np.unique(key, return_index=True)
                        keepe = np.zeros(len(et), bool)
                        keepe[first] = True
                        et, en, ea = et[keepe], en[keepe], ea[keepe]
                        # already expanded by an earlier descent of this wave: back up that child's value
                        have = F.child[en, ea]
                        old = have >= 0
                        if old.any():
                            c_ = have[old]
                            val0[et[old]] = np.where(F.term[c_], F.p0[c_], np.where(F.seat[c_] == 0, F.v[c_], 1.0 - F.v[c_]))
                            done[et[old]] = True
                            et, en, ea = et[~old], en[~old], ea[~old]
                    if len(et):
                        new_h = pool.expand(F.handle[en], ea)
                        o2 = pool.observe(new_h)
                        nt = ~o2["terminal"]
                        p2 = np.zeros((len(new_h), A), np.float32)
                        v2 = np.zeros(len(new_h), np.float32)
                        if nt.any():
                            p2n, v2n = self.net(o2, np.nonzero(nt)[0])
                            p2[nt] = p2n
                            v2[nt] = v2n
                        idx = F.add(new_h, o2, p2, v2)
                        F.child[en, ea] = idx
                        s = F.seat[idx]
                        leaf0 = np.where(o2["terminal"], F.p0[idx], np.where(s == 0, v2, 1.0 - v2))
                        val0[et] = leaf0
                        done[et] = True
                    self._backup(F, path, val0, done)
        # aggregate root visits over determinizations
        acts = np.zeros(E, np.int64)
        visits = []
        for e in range(E):
            rs = roots[e * D:(e + 1) * D]
            k = int(nact_root[e].min())
            if k <= 1:
                acts[e] = 0
                visits.append(np.ones(1, np.float32))
                continue
            Nv = F.N[rs, :k].sum(0)
            pri = F.P[rs, :k].mean(0)
            if self.temp > 0:
                pv = Nv ** (1.0 / self.temp)
                pv = pv / pv.sum() if pv.sum() > 0 else pri / pri.sum()
                acts[e] = int(self.rng.choice(k, p=pv))
            else:
                acts[e] = int(np.lexsort((pri, Nv))[-1])  # most visits, ties by prior
            visits.append(Nv)
        dt = time.perf_counter() - t0
        st = self.stats
        st["moves"] += E
        st["searched"] += int(live.reshape(E, D).any(1).sum())
        st["seconds"] += dt
        st["nodes"] += F.n
        st["waves"] += waves
        pool.clear()
        return acts, {"visits": visits, "root_value": F.v[roots].reshape(E, D).mean(1), "seconds": dt}
