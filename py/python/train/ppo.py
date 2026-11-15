"""Vectorised rollouts over VecEnv, zero-sum GAE, and the PPO / behaviour-cloning update.

Rollout: every env has exactly one acting seat per step (VecEnv guarantees this), so a rollout is an
(L, N) grid of decisions. The learner net scores every row (value + policy); rows whose actor is a
league snapshot are re-scored by that snapshot net and are not policy-trained. Rust-bot seats are
played inside VecEnv.step() and never appear.

GAE with gamma = 1 over the env's decision sequence, values always from the acting seat's view
(V = P(actor wins)). Because the game is zero-sum with rewards summing to 1,
V_opp(s) = 1 - V_me(s) and the TD error flips sign between seats, so one backward recursion works:
    vnext  = V[t+1]       if the same seat acts at t+1, else 1 - V[t+1]   (0 after a game end)
    delta  = r_t + vnext - V[t]
    A[t]   = delta + lambda * (+1 same seat / -1 other seat) * A[t+1]      (cut at game end)
Reward: +1 win / 0 loss / 0.5 draw for the actor of the final step, 0 otherwise.

Hidden-card aux labels come from VecEnv.hidden_labels() (training-only ground truth of the opponent's
hand and decklist, in every game including games against Rust bots). They are loss targets only and
never reach the policy / value inputs.
"""
import copy
import time

import numpy as np
import torch
import torch.nn.functional as F

from envutil import KD, KH, ObsBatch, RustTeacher, sample_masked, trimmed
from league import BOT, SELF, SNAP


class Dealer:
    """Plans each game's opponent AND decks ahead, through the env's match queue (ptcg_py.schedule), so a seat can
    be restricted to a deck subset: e.g. an archetype exploiter always plays Crustle, or the learner always plays
    Slowking against it. Off unless a Runner is given one (default: random decks, the old path).

    rule_fn(kind, arg) -> None | {"seat": "exploiter"|"opponent"|"main"|"learner", "include": [patterns]}:
    "exploiter"/"opponent" restricts the opponent's seat, "main"/"learner" the learner's seat (in a self-play
    game the learner holds both seats; a rule then restricts seat 0 or 1 at random). The other seat draws
    uniformly from the whole dealing list (deck_weights included), as the env would.
    `fixed`: one rule for every game (exploit.py's own runs), applied before rule_fn.
    The queue is kept `ahead` games long; a game that starts while it is empty (more games ended in one step
    than were queued) gets random decks and a freshly sampled opponent, like the old path."""

    def __init__(self, env, league, rule_fn=None, fixed=None, ahead=None, seed=0, focus=None):
        from envutil import match_decks

        self.env = env
        self.league = league
        self.rule_fn = rule_fn
        self.fixed = fixed
        self.paths = list(env.deck_paths)
        self.nd = len(self.paths)
        self.ahead = int(ahead or max(64, env.n_envs // 8))
        self.rng = np.random.default_rng(seed + 4242)
        self.plans = {}  # match id -> (kind, arg, seat)
        self.next_mid = 0
        self._cache = {}
        self._match = match_decks
        self.restricted = 0  # games dealt under a rule
        self.dealt = 0
        self.fallback = 0
        # focus matchups (league.focus): [{prob, a: [patterns], b: [patterns] | null, name}]: with probability `prob` a
        # game WITHOUT a deck rule deals seat A (random side) from `a` and the other seat from `b` (null = the whole
        # list). The learner plays either side (self-play: both), so it practises e.g. breaking a Crustle wall AND
        # walling. Entries with no matching deck are dropped with a warning.
        self.focus = []
        for f in focus or []:
            sa = self.subset(f["a"])
            sb = self.subset(f["b"]) if f.get("b") else None
            if not len(sa) or (sb is not None and not len(sb)):
                print(f"  [dealer] focus {f.get('name', f['a'])}: no matching deck, dropped", flush=True)
                continue
            self.focus.append((float(f["prob"]), sa, sb, f.get("name") or str(f["a"])))
        self.focused = {name: 0 for _, _, _, name in self.focus}
        if fixed is not None and not len(self.subset(fixed["include"])):
            raise SystemExit(f"deck rule {fixed}: no deck in the env's list matches")

    def subset(self, include):
        key = tuple([include] if isinstance(include, str) else include)
        if key not in self._cache:
            self._cache[key] = np.array(self._match(self.paths, list(key)), dtype=np.int64)
        return self._cache[key]

    def _plan(self, n):
        kind, arg, seat, names = self.league.sample(n)
        out = []
        d = self.rng.integers(0, self.nd, size=(n, 2))
        for i in range(n):
            k, a, s = int(kind[i]), int(arg[i]), int(seat[i])
            rule = self.fixed or (self.rule_fn(k, a) if self.rule_fn else None)
            if rule:
                sub = self.subset(rule["include"])
                if len(sub):
                    if s < 0:  # self-play: the learner holds both seats
                        rs = int(self.rng.integers(0, 2))
                    else:
                        rs = s if rule.get("seat", "exploiter") in ("exploiter", "opponent") else 1 - s
                    d[i, rs] = sub[self.rng.integers(0, len(sub))]
                    self.restricted += 1
            elif self.focus:
                r = self.rng.random()
                for prob, sa, sb, name in self.focus:
                    if r < prob:
                        ra = int(self.rng.integers(0, 2))
                        d[i, ra] = sa[self.rng.integers(0, len(sa))]
                        if sb is not None:
                            d[i, 1 - ra] = sb[self.rng.integers(0, len(sb))]
                        self.focused[name] += 1
                        break
                    r -= prob
            m = self.next_mid
            self.next_mid += 1
            self.plans[m] = (k, a, s)
            out.append((m, int(d[i, 0]), int(d[i, 1]), int(self.rng.integers(0, 2**62))))
        self.dealt += n
        return out

    def start(self):
        """Queue `ahead` + n_envs games and restart every env (each pops its first planned game)."""
        from envutil import ptcg_py

        ptcg_py.unschedule(self.env)
        self.plans.clear()
        ptcg_py.schedule(self.env, self._plan(self.env.n_envs + self.ahead), restart=True)

    def topup(self):
        from envutil import ptcg_py

        k = self.ahead - ptcg_py.pending(self.env)
        if k > 0:
            ptcg_py.schedule(self.env, self._plan(k), restart=False)

    def assign(self, ids):
        """The planned opponent of each env in `ids` (their current games): arrays kind, arg, seat; rows whose game
        was not planned (empty queue) are sampled now (decks random)."""
        from envutil import ptcg_py

        mids = np.asarray(ptcg_py.match_ids(self.env))[ids]
        n = len(ids)
        kind = np.zeros(n, np.int64)
        arg = np.full(n, -1, np.int64)
        seat = np.full(n, -1, np.int64)
        miss = []
        for j, m in enumerate(mids.tolist()):
            p = self.plans.pop(m, None) if m >= 0 else None
            if p is None:
                miss.append(j)
            else:
                kind[j], arg[j], seat[j] = p
        if miss:
            self.fallback += len(miss)
            k2, a2, s2, _ = self.league.sample(len(miss))
            kind[miss], arg[miss], seat[miss] = k2, a2, s2
        return kind, arg, seat

    def stop(self):
        from envutil import ptcg_py

        ptcg_py.unschedule(self.env)
        self.plans.clear()


class Runner:
    def __init__(self, env, model, league, device, cfg, teacher=None, dealer=None, restarts=None):
        self.env = env
        self.dealer = dealer
        self.restarts = restarts  # restarts.RestartArchive (Go-Explore restarts) or None (off: the old paths exactly)
        self.model = model
        self.league = league
        self.device = device
        self.cfg = cfg
        self.teacher = teacher
        self.N = env.n_envs
        self.T = env.max_tokens
        self.A = env.max_actions
        self.amp = torch.bfloat16 if cfg.get("amp", "bf16") == "bf16" else torch.float16
        N, dev = self.N, device
        self.opp = {"kind": np.zeros(N, np.int64), "arg": np.full(N, -1, np.int64), "seat": np.full(N, -1, np.int64)}
        self.bot_names = list(league.bots.keys())
        # opponent-decklist label: "list" = its full decklist, "remaining" = its deck + Prizes now
        self.deck_target = cfg.get("deck_target", "list")
        self.teacher_seed = 0
        self.games = 0
        self.turns = []
        self.results = []  # (label, learner score) of finished non-self games since last pop
        self.env_steps = 0
        self.env.set_bot(0, None)  # drop bots left over from a previous runner on this env
        self.env.set_bot(1, None)
        if dealer is not None:
            dealer.start()  # restarts every env on a planned game
        else:
            self.env.reset()
        self.reassign(np.arange(N))
        self._alloc()
        use_graphs = cfg.get("cuda_graphs", False) and device.type == "cuda"
        self.infer = InferGraphs(model, device, N, self.T, self.A, self.amp, tq=cfg.get("t_quantum", 8)) if use_graphs else None
        self.train_graphs = None  # built by update()
        self.comp = Compiler(model, cfg, device) if compile_mode(cfg) != "off" else None  # ppo.compile (default off)

    def _alloc(self):
        L, N, T, A, dev = self.cfg["rollout_len"], self.N, self.T, self.A, self.device
        lay = self.model.lay
        NI, NF, NAI, NAF = lay["NI"], lay["NF"], lay["NAI"], lay["NAF"]
        # the big observation arrays (~14 KB per decision at T = 112, A = 64): on the GPU by default
        # (buffer: gpu; 768 x 32 rows = 350 MB), else in pinned host RAM (buffer: host, for a shared
        # or smaller card), with minibatches gathered on the host and copied over
        where = self.cfg.get("buffer", "gpu") if dev.type == "cuda" else "host"
        if where == "gpu":
            mk = lambda *s, dtype: torch.zeros(*s, dtype=dtype, device=dev)  # noqa: E731
        elif dev.type == "cuda":
            mk = lambda *s, dtype: torch.zeros(*s, dtype=dtype).pin_memory()  # noqa: E731
        else:
            mk = lambda *s, dtype: torch.zeros(*s, dtype=dtype)  # noqa: E731
        self.big = {
            "ti": mk(L, N, T, NI, dtype=torch.int16),
            "tf": mk(L, N, T, NF, dtype=torch.float16),
            "ai": mk(L, N, A, NAI, dtype=torch.int16),
            "af": mk(L, N, A, NAF, dtype=torch.float16),
            "am": mk(L, N, A, dtype=torch.bool),
        }
        self.buf = {
            "tlen": torch.zeros(L, N, dtype=torch.int16, device=dev),
            "nact": torch.zeros(L, N, dtype=torch.int16, device=dev),
            "seat": torch.zeros(L, N, dtype=torch.long, device=dev),
            "act": torch.zeros(L, N, dtype=torch.long, device=dev),
            "logp": torch.zeros(L, N, dtype=torch.float32, device=dev),
            "val": torch.zeros(L, N, dtype=torch.float32, device=dev),
            "rew": torch.zeros(L, N, dtype=torch.float32, device=dev),
            "done": torch.zeros(L, N, dtype=torch.bool, device=dev),
            "pol": torch.zeros(L, N, dtype=torch.bool, device=dev),  # policy-trainable (learner) row
            "known": torch.zeros(L, N, dtype=torch.bool, device=dev),  # action chosen in Python (label source)
            "verb": torch.zeros(L, N, dtype=torch.long, device=dev),
            "card": torch.zeros(L, N, dtype=torch.long, device=dev),
            "nv": torch.zeros(L, N, dtype=torch.long, device=dev),
            "nc": torch.zeros(L, N, dtype=torch.long, device=dev),
            "h_ids": torch.zeros(L, N, KH, dtype=torch.int16, device=dev),
            "h_cnt": torch.zeros(L, N, KH, dtype=torch.float16, device=dev),
            "h_ok": torch.zeros(L, N, dtype=torch.bool, device=dev),
            "d_ids": torch.zeros(L, N, KD, dtype=torch.int16, device=dev),
            "d_cnt": torch.zeros(L, N, KD, dtype=torch.float16, device=dev),
        }

    # ------------------------------------------------------------------ league plumbing
    def reassign(self, ids):
        if self.dealer is not None:
            kind, arg, seat = self.dealer.assign(ids)
            self.league.apply(self.env, ids, kind, arg, seat, self.bot_names, self.opp)
            return
        kind, arg, seat, names = self.league.sample(len(ids))
        self.league.apply(self.env, ids, kind, arg, seat, names, self.opp)

    def _finish(self, out):
        done = out["done"]
        if not done.any():
            return
        ids = np.nonzero(done)[0]
        w = out["winner"][ids]
        if self.restarts is not None:
            self.restarts.on_done(ids, w)
        self.games += len(ids)
        self.turns.extend(out["turns"][ids].tolist())
        for i, wi in zip(ids, w):
            k, a, s = self.opp["kind"][i], self.opp["arg"][i], self.opp["seat"][i]
            if k == SELF:
                self.league.report(k, a, self.bot_names, 0.5)
                continue
            ls = 1 - s
            score = 0.5 if wi == 2 else float(wi == ls)
            self.league.report(k, a, self.bot_names, score)
            self.results.append((self.league.label(k, a, self.bot_names), score))
        if self.restarts is None:
            self.reassign(ids)
        else:
            self._reassign_restart(ids)

    def _reassign_restart(self, ids):
        """reassign() for envs whose games just ended, then a fraction of them restart from the archive
        (restarts.py): the learner takes the snapshot owner's seat, the sampled opponent the other seat (self-play
        stays self-play); opponents with a deck rule are never restarted, so deck rules hold."""
        R = self.restarts
        m = R.plan(len(ids))
        pos = np.nonzero(m)[0]
        picks = R.choose(len(pos))
        pos = pos[:len(picks)]
        if self.dealer is not None:
            kind, arg, seat = self.dealer.assign(ids)
            names = self.bot_names
        else:
            kind, arg, seat, names = self.league.sample(len(ids))
        keep_pos, keep_picks = [], []
        for j, pk in zip(pos.tolist(), picks):
            if self.dealer is not None and (self.dealer.fixed or (self.dealer.rule_fn and self.dealer.rule_fn(int(kind[j]), int(arg[j])))):
                continue
            if kind[j] != SELF:
                seat[j] = 1 - pk[1]
            keep_pos.append(j)
            keep_picks.append(pk)
        self.league.apply(self.env, ids, kind, arg, seat, names, self.opp)
        if keep_pos:
            R.restore(self.env, ids[np.array(keep_pos)], keep_picks)

    # ------------------------------------------------------------------ forward helpers
    def _fwd(self, net, ob, rows=None):
        """Policy logits (n, A') and value logits (n,) of `net` on all rows or on the numpy `rows`
        (A' >= the rows' max n_actions; extra columns are -inf).
        The full batch (768 rows, GPU-bound) runs eager on the batch's exact max T / A (a graph would
        pad to a T bucket and is measured ~10% slower); row subsets (snapshot seats, a few dozen rows,
        launch-bound eager) replay a CUDA graph when self.infer is set."""
        if rows is not None and self.infer is not None:
            return self.infer.forward(net, False, ob, rows)
        ti, tf, tl, ai, af, am, na = ob.ti, ob.tf, ob.tlen, ob.ai, ob.af, ob.am, ob.nact
        if rows is None:  # ObsBatch is already cut to the batch max: no host sync needed
            x = (ti.long(), tf.float(), tl.long(), ai.long(), af.float(), am.bool())
        else:
            r = torch.from_numpy(rows).to(self.device)
            x = trimmed(ti[r], tf[r], tl[r], ai[r], af[r], am[r], na[r])
        with torch.autocast(self.device.type, dtype=self.amp, enabled=self.device.type == "cuda"):
            if rows is None and self.comp is not None and net is self.model:
                logits, v, _ = self.comp.forward(net, x)  # ppo.compile: compiled or eager, same math
            else:
                logits, v, _ = net(*x)
        return logits, v

    @torch.inference_mode()
    def collect(self, mode="ppo"):
        """Fill self.buf with rollout_len steps. mode 'ppo' samples the learner; 'bc' plays the teacher
        (policy target = teacher action, stored in buf['act'])."""
        L, N, dev = self.cfg["rollout_len"], self.N, self.device
        b = self.buf
        ar = torch.arange(N, device=dev)
        t_env = 0.0
        t0 = time.perf_counter()
        self.model.eval()
        for t in range(L):
            te = time.perf_counter()
            obs = self.env.observe()
            t_env += time.perf_counter() - te
            ob = ObsBatch(obs, dev)
            seat = ob.seat
            # opponent-hidden labels: the true hidden zones (training-only, loss targets only)
            self._labels(t)

            logits, v = self._fwd(self.model, ob)
            # which rows are played by a snapshot (host-side: no device syncs)
            snap_np = (self.opp["kind"] == SNAP) & (self.opp["seat"] == ob.seat_np)
            snap_rows = torch.from_numpy(snap_np).to(dev)
            if mode == "bc" and isinstance(self.teacher, RustTeacher):
                te = time.perf_counter()
                self.teacher_seed += 1
                act = torch.from_numpy(self.teacher.act_env(self.env, self.teacher_seed)).to(dev).long()
                t_env += time.perf_counter() - te
            elif mode == "bc":
                act = self.teacher.act(ob.ti, ob.tf, ob.ai, ob.af, ob.am)
            else:
                act = sample_masked(logits)
            if snap_np.any():
                oa = self.opp["arg"]
                for k in np.unique(oa[snap_np]).tolist():
                    rows = np.nonzero(snap_np & (oa == k))[0]
                    net = self.league.snapshot_net(int(k), self.model, dev)
                    sl, _ = self._fwd(net, ob, rows)
                    act[torch.from_numpy(rows).to(dev)] = sample_masked(sl)
            logp = torch.log_softmax(logits, -1).gather(1, act[:, None]).squeeze(1)
            if self.restarts is not None:  # Go-Explore archive: visit counts + snapshots of learner positions
                self.restarts.on_step(self.env, ~snap_np, lambda rows: torch.sigmoid(v[torch.from_numpy(rows).to(dev)].float()).cpu().numpy())
            act_np = act.cpu().numpy()
            g = self.big
            if g["ti"].is_cuda:  # from the (already trimmed) device copies; zero the padding
                for k, src in (("ti", ob.ti), ("tf", ob.tf), ("ai", ob.ai), ("af", ob.af), ("am", ob.am)):
                    n = src.shape[1]
                    g[k][t, :, :n].copy_(src)
                    g[k][t, :, n:].zero_()
            else:
                g["ti"][t].copy_(torch.from_numpy(obs["tok_int"]))
                g["tf"][t].copy_(torch.from_numpy(obs["tok_float"]))
                g["ai"][t].copy_(torch.from_numpy(obs["act_int"]))
                g["af"][t].copy_(torch.from_numpy(obs["act_float"]))
                g["am"][t].copy_(torch.from_numpy(obs["act_mask"]))
            te = time.perf_counter()
            if self.dealer is not None:
                self.dealer.topup()
            out = self.env.step(act_np)
            t_env += time.perf_counter() - te
            # store
            b["tlen"][t] = ob.tlen.to(torch.int16)
            b["nact"][t] = ob.nact.to(torch.int16)
            b["seat"][t] = seat
            b["act"][t] = act
            b["logp"][t] = logp
            b["val"][t] = torch.sigmoid(v)
            r = torch.from_numpy(out["reward"]).to(dev)
            b["rew"][t] = r[ar, seat]
            b["done"][t] = torch.from_numpy(out["done"]).to(dev)
            b["pol"][t] = ~snap_rows
            b["known"][t] = True
            ai_ch = ob.ai[ar, act]
            b["verb"][t] = ai_ch[:, 0].long()
            b["card"][t] = ai_ch[:, 1].long().clamp(min=0)
            self.env_steps += N
            self._finish(out)
        # bootstrap value from the next observation
        obs = self.env.observe()
        ob = ObsBatch(obs, dev)
        _, v = self._fwd(self.model, ob)
        self.last_v = torch.sigmoid(v)
        self.last_seat = ob.seat
        self._next_action_labels()
        dt = time.perf_counter() - t0
        res = {"t_collect": dt, "t_env": t_env}
        if self.restarts is not None:
            res.update(self.restarts.pop_stats())
        return res

    def _labels(self, t):
        lab = self.env.hidden_labels(KD)
        b, dev = self.buf, self.device
        b["h_ids"][t] = torch.from_numpy(lab["opp_hand_ids"][:, :KH]).to(dev, torch.int16)
        b["h_cnt"][t] = torch.from_numpy(lab["opp_hand_cnt"][:, :KH]).to(dev, torch.float16)
        b["h_ok"][t] = True  # rows with an empty hand drop out in soft_ce
        if self.deck_target == "remaining":
            # deck + Prizes merged (ids sorted per zone; scatter_add in soft_ce sums duplicates)
            ids = np.concatenate([lab["opp_deck_ids"], lab["opp_prize_ids"][:, :6]], 1)
            cnt = np.concatenate([lab["opp_deck_cnt"], lab["opp_prize_cnt"][:, :6]], 1)
            order = np.argsort(ids == 0, axis=1, kind="stable")[:, :KD]
            ids, cnt = np.take_along_axis(ids, order, 1), np.take_along_axis(cnt, order, 1)
        else:
            ids, cnt = lab["opp_list_ids"], lab["opp_list_cnt"]
        b["d_ids"][t] = torch.from_numpy(np.ascontiguousarray(ids)).to(dev, torch.int16)
        b["d_cnt"][t] = torch.from_numpy(np.ascontiguousarray(cnt)).to(dev, torch.float16)

    def _next_action_labels(self):
        b = self.buf
        L, N = b["seat"].shape
        dev = self.device
        ar = torch.arange(N, device=dev)
        nv = torch.full((N, 2), -1, dtype=torch.long, device=dev)
        nc = torch.full((N, 2), -1, dtype=torch.long, device=dev)
        for t in range(L - 1, -1, -1):
            d = b["done"][t]
            nv[d] = -1
            nc[d] = -1
            s = b["seat"][t]
            b["nv"][t] = nv[ar, 1 - s]
            b["nc"][t] = nc[ar, 1 - s]
            k = b["known"][t]
            nv[ar[k], s[k]] = b["verb"][t][k]
            nc[ar[k], s[k]] = b["card"][t][k]

    def gae(self, lam):
        b = self.buf
        L, N = b["seat"].shape
        adv = torch.zeros(L, N, device=self.device)
        nxt_v, nxt_s = self.last_v, self.last_seat
        nxt_a = torch.zeros(N, device=self.device)
        for t in range(L - 1, -1, -1):
            s, v, r, d = b["seat"][t], b["val"][t], b["rew"][t], b["done"][t].float()
            same = (nxt_s == s).float()
            vnext = same * nxt_v + (1 - same) * (1 - nxt_v)
            delta = r + (1 - d) * vnext - v
            sign = 2 * same - 1
            a = delta + lam * (1 - d) * sign * nxt_a
            adv[t] = a
            nxt_v, nxt_s, nxt_a = v, s, a
        ret = (adv + b["val"]).clamp(0.0, 1.0)
        return adv, ret

    def pop_results(self):
        r, self.results = self.results, []
        t, self.turns = self.turns, []
        return r, t


# ---------------------------------------------------------------------------- losses / update
def soft_ce(logits, ids, cnt, n):
    """Cross-entropy of `logits` (B, n) against the count distribution given sparsely by ids/cnt."""
    tgt = torch.zeros(logits.shape[0], n, device=logits.device)
    tgt.scatter_add_(1, ids.long().clamp(0, n - 1), cnt.float() * (ids > 0).float())
    tot = tgt.sum(1, keepdim=True)
    ok = tot.squeeze(1) > 0
    tgt = tgt / tot.clamp(min=1e-6)
    l = -(tgt * torch.log_softmax(logits, -1)).sum(1)
    return l, ok


def masked_mean(x, m):
    m = m.float()
    return (x * m).sum() / m.sum().clamp(min=1.0)


STAT_KEYS = ("loss", "pg", "v", "ent", "kl_or_acc", "clipfrac", "aux_verb", "aux_card", "aux_hand", "aux_deck", "gnorm")


def train_step(model, opt, x, tg, mode, ent_coef, cfg, amp, params):
    """One minibatch: forward, losses, backward, grad clip, optimizer step. Returns the STAT_KEYS
    vector as a device tensor (no host sync), so the whole step can run inside a CUDA graph.
    x = (ti, tf, tlen, ai, af, am) model inputs; tg = per-row targets (see update())."""
    clip = cfg.get("clip", 0.2)
    vf, auxw = cfg.get("vf_coef", 1.0), cfg.get("aux_coef", 0.1)
    n_cards1 = model.n_cards1
    with torch.autocast("cuda", dtype=amp, enabled=x[0].is_cuda):
        logits, v, aux = model(*x, aux=True)
    act, pm = tg["act"], tg["pol"]
    logp_all = torch.log_softmax(logits, -1)
    logp = logp_all.gather(1, act[:, None]).squeeze(1)
    p = logp_all.exp()
    ent = -(p * torch.where(x[5], logp_all, torch.zeros_like(logp_all))).sum(-1)
    if mode == "ppo":
        ratio = torch.exp(logp - tg["logp"])
        a = tg["adv"]
        pg = -torch.min(ratio * a, ratio.clamp(1 - clip, 1 + clip) * a)
        pg_loss = masked_mean(pg, pm)
        with torch.no_grad():
            kl = masked_mean((ratio - 1) - torch.log(ratio), pm)
            cf = masked_mean(((ratio - 1).abs() > clip).float(), pm)
    else:
        pg_loss = masked_mean(-logp, pm)
        with torch.no_grad():
            kl = masked_mean((logits.argmax(-1) == act).float(), pm)  # BC: accuracy
            cf = torch.zeros((), device=logits.device)
    ent_m = masked_mean(ent, pm)
    v_loss = F.binary_cross_entropy_with_logits(v, tg["ret"])
    # aux heads
    nv, nc = tg["nv"], tg["nc"]
    okv = nv >= 0
    l_verb = masked_mean(F.cross_entropy(aux["opp_verb"], nv.clamp(min=0), reduction="none"), okv)
    l_card = masked_mean(F.cross_entropy(aux["opp_card"], nc.clamp(0, n_cards1 - 1), reduction="none"), okv)
    lh, okh = soft_ce(aux["opp_hand"], tg["h_ids"], tg["h_cnt"], n_cards1)
    l_hand = masked_mean(lh, okh & tg["h_ok"])
    ld, okd = soft_ce(aux["opp_deck"], tg["d_ids"], tg["d_cnt"], n_cards1)
    l_deck = masked_mean(ld, okd & tg["h_ok"])
    loss = pg_loss - ent_coef * ent_m + vf * v_loss + auxw * (l_verb + l_card + l_hand + l_deck)
    loss.backward()
    gn = torch.nn.utils.clip_grad_norm_(params, cfg.get("grad_clip", 1.0))
    opt.step()
    return torch.stack([t.detach().float() for t in (loss, pg_loss, v_loss, ent_m, kl, cf, l_verb, l_card, l_hand, l_deck, gn)])


class TrainGraphs:
    """CUDA graphs of the whole train step (train_step), one per (mode, T bucket, A bucket).

    Eager, a minibatch is ~1000 small kernels and launch-bound on Windows (the GPU idles between
    them); a graph replays them with one launch. All graphs share one memory pool and one set of
    static input buffers (views of flat storage). That is safe because they never run concurrently
    and nothing they leave in pool memory (grads, temporaries) is read after a replay: the stats are
    copied to `out`, which lives outside the pool. The first minibatch of each new shape is a normal
    eager step (on the capture stream, as warm-up) followed by the capture, so every minibatch still
    makes exactly one real update. Needs an optimizer with capturable=True and a device-tensor lr
    (train.make_optimizer); a float lr is converted (and the graphs re-captured) by update()."""

    def __init__(self, model, opt, mb, T, A, device):
        lay = model.lay
        self.model, self.opt, self.mb, self.dev, self.lay = model, opt, mb, device, lay
        self.params = [p for p in model.parameters() if p.requires_grad]

        def z(n, dt):
            return torch.zeros(n, dtype=dt, device=device)

        self.flat = {"ti": z(mb * T * lay["NI"], torch.long), "tf": z(mb * T * lay["NF"], torch.float32),
                     "ai": z(mb * A * lay["NAI"], torch.long), "af": z(mb * A * lay["NAF"], torch.float32),
                     "am": z(mb * A, torch.bool)}
        self.tlen = z(mb, torch.long)
        self.tg = {"act": z(mb, torch.long), "logp": z(mb, torch.float32), "adv": z(mb, torch.float32),
                   "ret": z(mb, torch.float32), "pol": z(mb, torch.bool), "nv": z(mb, torch.long), "nc": z(mb, torch.long),
                   "h_ids": z((mb, KH), torch.int16), "h_cnt": z((mb, KH), torch.float16), "h_ok": z(mb, torch.bool),
                   "d_ids": z((mb, KD), torch.int16), "d_cnt": z((mb, KD), torch.float16)}
        self.ent = z((), torch.float32)
        self.out = z(len(STAT_KEYS), torch.float32)
        self.graphs = {}
        self.pool = torch.cuda.graph_pool_handle()
        self.stream = torch.cuda.Stream(device)

    def clear(self):
        self.graphs = {}
        self.pool = torch.cuda.graph_pool_handle()

    def views(self, Tb, Ab):
        mb, lay, f = self.mb, self.lay, self.flat
        return (f["ti"][:mb * Tb * lay["NI"]].view(mb, Tb, lay["NI"]), f["tf"][:mb * Tb * lay["NF"]].view(mb, Tb, lay["NF"]),
                self.tlen, f["ai"][:mb * Ab * lay["NAI"]].view(mb, Ab, lay["NAI"]),
                f["af"][:mb * Ab * lay["NAF"]].view(mb, Ab, lay["NAF"]), f["am"][:mb * Ab].view(mb, Ab))

    def step(self, mode, x_src, tg_src, ent_coef, cfg, amp):
        Tb, Ab = x_src[0].shape[1], x_src[3].shape[1]
        x = self.views(Tb, Ab)
        for d, s in zip(x, x_src):
            d.copy_(s)
        for k, d in self.tg.items():
            d.copy_(tg_src[k])
        self.ent.fill_(ent_coef)
        key = (mode, Tb, Ab)
        g = self.graphs.get(key)
        if g is not None:
            g.replay()
            return self.out
        # new shape: one real eager step on the capture stream (warm-up), then capture
        self.stream.wait_stream(torch.cuda.current_stream())
        with torch.cuda.stream(self.stream):
            self.opt.zero_grad(set_to_none=True)
            self.out.copy_(train_step(self.model, self.opt, x, self.tg, mode, self.ent, cfg, amp, self.params))
        torch.cuda.current_stream().wait_stream(self.stream)
        self.opt.zero_grad(set_to_none=True)
        g = torch.cuda.CUDAGraph()
        with torch.cuda.graph(g, pool=self.pool, stream=self.stream):
            st = train_step(self.model, self.opt, x, self.tg, mode, self.ent, cfg, amp, self.params)
            self.out.copy_(st)
        self.graphs[key] = g
        return self.out


class InferGraphs:
    """CUDA graphs of the rollout forward (policy + value logits, no aux heads) for row subsets: the
    snapshot-seat rows, a few dozen per snapshot per step. Eager, such a forward is launch-bound
    (~11 ms for 16 rows, measured); replayed it costs ~5 ms. All snapshots share one scratch net:
    the snapshot's weights are copied into it (one foreach copy, ~17 MB) before the replay, so there
    is one graph per (row bucket, T bucket, A bucket), not per snapshot. Rows are padded to a bucket
    (powers of two from 64 up to the env count) with tlen = 1 dummy rows whose outputs are dropped;
    outputs are cloned out of the shared pool right away. forward(net, True, ...) graphs `net`
    itself (the learner) instead of the scratch copy."""

    def __init__(self, model, device, N, T, A, amp, tq=8):
        lay = model.lay
        self.model, self.dev, self.N, self.T, self.A, self.amp, self.tq, self.lay = model, device, N, T, A, amp, tq, lay
        self.scratch = copy.deepcopy(model).eval()
        for p in self.scratch.parameters():
            p.requires_grad_(False)
            p.grad = None
        self.scratch_params = list(self.scratch.parameters())

        def z(n, dt):
            return torch.zeros(n, dtype=dt, device=device)

        self.flat = {"ti": z(N * T * lay["NI"], torch.long), "tf": z(N * T * lay["NF"], torch.float32),
                     "ai": z(N * A * lay["NAI"], torch.long), "af": z(N * A * lay["NAF"], torch.float32),
                     "am": z(N * A, torch.bool), "tlen": z(N, torch.long)}
        self.graphs = {}
        self.pool = torch.cuda.graph_pool_handle()
        self.stream = torch.cuda.Stream(device)
        b, self.row_buckets = 64, []
        while b < N:
            self.row_buckets.append(b)
            b *= 2
        self.row_buckets.append(N)

    def views(self, R, Tb, Ab):
        lay, f = self.lay, self.flat
        return (f["ti"][:R * Tb * lay["NI"]].view(R, Tb, lay["NI"]), f["tf"][:R * Tb * lay["NF"]].view(R, Tb, lay["NF"]),
                f["tlen"][:R], f["ai"][:R * Ab * lay["NAI"]].view(R, Ab, lay["NAI"]),
                f["af"][:R * Ab * lay["NAF"]].view(R, Ab, lay["NAF"]), f["am"][:R * Ab].view(R, Ab))

    def _run(self, net, x):
        with torch.autocast("cuda", dtype=self.amp):
            logits, v, _ = net(*x)
        return logits, v

    def forward(self, net, is_learner, ob, rows=None):
        n = self.N if rows is None else len(rows)
        tl_np = ob.tlen_np if rows is None else ob.tlen_np[rows]
        na_np = ob.nact_np if rows is None else ob.nact_np[rows]
        R = next(b for b in self.row_buckets if b >= n)
        Tb = _bucket_t(max(int(tl_np.max()), 1), self.tq, self.T)
        a = ob.am.shape[1]
        Ab = _bucket_a(max(int(na_np.max()), 1), self.A)
        x = self.views(R, Tb, Ab)
        src = (ob.ti, ob.tf, ob.tlen, ob.ai, ob.af, ob.am)
        if rows is not None:
            r = torch.from_numpy(rows).to(self.dev, non_blocking=True)
            src = tuple(s[r] for s in src)
        tb_src, ab_src = src[0].shape[1], src[3].shape[1]
        for i, (d, s) in enumerate(zip(x, src)):
            if i == 2:
                d[:n].copy_(s)
                d[n:].fill_(1)  # dummy rows: one (zero) token, no NaN from an all-masked softmax
            elif i < 2:
                w = min(Tb, tb_src)
                d[:n, :w].copy_(s[:, :w])
                d[:n, w:].zero_()
            else:
                w = min(Ab, ab_src)
                d[:n, :w].copy_(s[:, :w])
                d[:n, w:].zero_()
        if not is_learner:
            torch._foreach_copy_(self.scratch_params, list(net.parameters()))
            net = self.scratch
        key = (is_learner, R, Tb, Ab)
        g = self.graphs.get(key)
        if g is None:
            # captured under no_grad, not inference mode: a capture inside inference mode makes the CUDA
            # RNG's graph state an inference tensor, and the next train-step capture then fails
            with torch.inference_mode(False), torch.no_grad():
                self.stream.wait_stream(torch.cuda.current_stream())
                with torch.cuda.stream(self.stream):
                    self._run(net, x)  # warm-up
                torch.cuda.current_stream().wait_stream(self.stream)
                g = torch.cuda.CUDAGraph()
                with torch.cuda.graph(g, pool=self.pool, stream=self.stream):
                    out = self._run(net, x)
            self.graphs[key] = (g, out)
        else:
            g, out = g
        g.replay()
        logits, v = out
        lo = logits[:n, :a]
        if Ab < a:  # the batch is wider than this subset's bucket: pad with -inf (illegal)
            lo = F.pad(lo, (0, a - Ab), value=float("-inf"))
        return lo.clone(), v[:n].clone()


def _bucket_t(t, q, cap):
    return min(cap, max(q, -(-t // q) * q))


def _bucket_a(a, cap):
    b = 8
    while b < a:
        b *= 2
    return min(b, cap)


def minibatch_plan(tlen, nact, mb, sort_chunk, T, A, tq=8, rng=None):
    """Shuffled minibatches of row indices (numpy) with their padded shape (Tb, Ab): Tb = max tok_len
    rounded up to a multiple of tq, Ab = max n_actions rounded up to a power of two (>= 8), so only a
    handful of shapes occur (one CUDA graph each).
    sort_chunk > 1: after the shuffle, each group of `sort_chunk` consecutive minibatches is sorted
    by tok_len and re-split, then the minibatch order is shuffled again. Each minibatch then holds
    rows of similar length (much less padding: mean tok_len is ~60% of a random minibatch's max);
    every row is still used once per epoch, but a minibatch is now a length stratum of a random
    1/(rows / (mb * sort_chunk)) slice of the rollout instead of a uniform sample."""
    rng = rng or np.random
    M = len(tlen)
    nmb = M // mb
    perm = rng.permutation(M)[:nmb * mb].reshape(nmb, mb)
    if sort_chunk > 1:
        for g in range(0, nmb, sort_chunk):
            rows = perm[g:g + sort_chunk].reshape(-1)
            perm[g:g + sort_chunk] = rows[np.argsort(tlen[rows], kind="stable")].reshape(-1, mb)
        perm = perm[rng.permutation(nmb)]
    out = []
    for rows in perm:
        tb = _bucket_t(int(tlen[rows].max()), tq, T)
        ab = _bucket_a(max(int(nact[rows].max()), 1), A)
        out.append((rows, tb, ab))
    return out


def update(model, opt, runner, adv, ret, cfg, mode, ent_coef, lr):
    """PPO (mode 'ppo') or behaviour cloning (mode 'bc') epochs over the rollout buffer."""
    b = runner.buf
    L, N = b["seat"].shape
    M = L * N
    dev = runner.device
    flat = {k: v.reshape(M, *v.shape[2:]) for k, v in b.items()}
    big = {k: v.reshape(M, *v.shape[2:]) for k, v in runner.big.items()}
    on_gpu = big["ti"].is_cuda
    adv_f = adv.reshape(M)
    ret_f = ret.reshape(M)
    pol = flat["pol"]
    if mode == "ppo":
        a_sel = adv_f[pol]
        adv_f = (adv_f - a_sel.mean()) / (a_sel.std() + 1e-6)
    tgt_src = {"act": flat["act"], "logp": flat["logp"], "adv": adv_f, "ret": ret_f, "pol": pol, "nv": flat["nv"], "nc": flat["nc"],
               "h_ids": flat["h_ids"], "h_cnt": flat["h_cnt"], "h_ok": flat["h_ok"], "d_ids": flat["d_ids"], "d_cnt": flat["d_cnt"]}
    mb = cfg["minibatch"]
    T, A = big["ti"].shape[1], big["ai"].shape[1]
    graphs = None
    if cfg.get("cuda_graphs", False) and dev.type == "cuda":
        graphs = getattr(runner, "train_graphs", None)
        if graphs is None or graphs.mb != mb or graphs.model is not model or graphs.opt is not opt:
            graphs = runner.train_graphs = TrainGraphs(model, opt, mb, T, A, dev)
    for g in opt.param_groups:
        if graphs is not None and not (torch.is_tensor(g["lr"]) and g["lr"].is_cuda):
            g["lr"] = torch.tensor(float(lr), device=dev)  # graphs read the lr from this tensor
            graphs.clear()
        if torch.is_tensor(g["lr"]):
            g["lr"].fill_(lr)
        else:
            g["lr"] = lr
    epochs = cfg["epochs"] if mode == "ppo" else cfg.get("bc_epochs", 2)
    target_kl = cfg.get("target_kl", 0.05) * 1.5
    params = [p for p in model.parameters() if p.requires_grad]
    tl_np = flat["tlen"].cpu().numpy().astype(np.int64)  # one host sync for the whole plan
    na_np = flat["nact"].cpu().numpy().astype(np.int64)
    tq = cfg.get("t_quantum", 8)
    plan = [p for _ in range(epochs) for p in minibatch_plan(tl_np, na_np, mb, cfg.get("sort_chunk", 0), T, A, tq=tq)]

    def gather(rows, tb, ab):
        if on_gpu:
            idx = torch.from_numpy(rows).to(dev, non_blocking=True)
            xs = (big["ti"][idx, :tb], big["tf"][idx, :tb], flat["tlen"][idx], big["ai"][idx, :ab], big["af"][idx, :ab], big["am"][idx, :ab])
        else:  # rollout in pinned host RAM: gather on the host, copy the minibatch over
            idx_c = torch.from_numpy(rows)
            idx = idx_c.to(dev)
            xs = tuple(big[k][idx_c, :n].to(dev) for k, n in (("ti", tb), ("tf", tb), ("ai", ab), ("af", ab), ("am", ab)))
            xs = xs[:2] + (flat["tlen"][idx],) + xs[2:]
        return xs, {k: v[idx] for k, v in tgt_src.items()}

    acc = torch.zeros(len(STAT_KEYS), device=dev)
    cnt = 0
    model.train()
    nxt = gather(*plan[0]) if plan else None
    comp = getattr(runner, "comp", None)  # ppo.compile: benchmark once, then the compiled eager step or the configured one
    if comp is not None and not comp.train_decided and nxt is not None:
        comp.decide_train(model, opt, nxt, graphs, mode, ent_coef, cfg, runner.amp)
    step_net = comp.train_net if comp is not None and comp.train_net is not None else None
    if step_net is not None:
        graphs = None
    for i in range(len(plan)):
        xs, tg = nxt
        if graphs is not None:
            st = graphs.step(mode, xs, tg, ent_coef, cfg, runner.amp)
        elif step_net is not None:
            x = (xs[0].long(), xs[1].float(), xs[2].long(), xs[3].long(), xs[4].float(), xs[5].bool())
            opt.zero_grad(set_to_none=True)
            try:
                st = train_step(step_net, opt, x, tg, mode, ent_coef, cfg, runner.amp, params)
            except Exception as e:  # noqa: BLE001  (a failed recompile: eager from now on, this minibatch redone)
                comp.log(f"train step: compiled call failed ({type(e).__name__}: {str(e)[:200]}) -> eager from now on")
                comp.train_net = step_net = None
                comp.info["train"] = "configured"
                opt.zero_grad(set_to_none=True)
                st = train_step(model, opt, x, tg, mode, ent_coef, cfg, runner.amp, params)
        else:
            x = (xs[0].long(), xs[1].float(), xs[2].long(), xs[3].long(), xs[4].float(), xs[5].bool())
            opt.zero_grad(set_to_none=True)
            st = train_step(model, opt, x, tg, mode, ent_coef, cfg, runner.amp, params)
        acc += st
        cnt += 1
        # queue the next minibatch's gathers before the KL sync, so their launches overlap this step
        nxt = gather(*plan[i + 1]) if i + 1 < len(plan) else None
        if mode == "ppo" and float(st[4]) > target_kl:  # KL early stop (host sync per minibatch)
            break
    out = {k: v / max(cnt, 1) for k, v in zip(STAT_KEYS, acc.tolist())}
    out["minibatches"] = cnt
    with torch.no_grad():
        out["ev"] = float(1 - torch.var(ret_f - flat["val"]) / torch.var(ret_f).clamp(min=1e-6))
    return out


# ------------------------------------------------------------------ torch.compile (ppo.compile: auto | true | false)
def compile_mode(cfg):
    """ppo.compile -> "off" | "auto" | "on". Absent / false: off (the old paths exactly)."""
    v = cfg.get("compile", False)
    if isinstance(v, str):
        v = v.strip().lower()
        return "auto" if v == "auto" else ("on" if v in ("true", "on", "1", "yes") else "off")
    return "on" if v else "off"


class Compiler:
    """Optional torch.compile of the learner's full-batch rollout forward (Runner._fwd) and of the PPO train step
    (update()), decided once per process. Pure speed: same model, same parameters, same math (the train step's
    candidates are benchmarked on a deep copy of the model + optimizer, so the benchmark never touches the real
    weights or optimizer state).

    ppo.compile: auto  benchmark at the first use (a few iterations each way, compile warm-up excluded) and keep the
                       faster path (> 2% faster); the train step compares the configured path (CUDA graphs when
                       ppo.cuda_graphs, else eager) with the compiled eager step. Off without CUDA, on Windows, or
                       without triton (inductor backend).
                 true  compiled forward + compiled train step (CUDA graphs off for the train step), no benchmark.
                 false (default) never.
    Any error (compile, a recompile on a new shape, a numerical mismatch with eager) falls back to eager / the
    configured path for the rest of the run; every decision is printed as a "[compile]" line with the speedup.
    ppo.compile_backend: inductor (default); aot_eager / eager test the plumbing without triton (no speedup).
    ppo.compile_bench: timed iterations per candidate (default 5)."""

    def __init__(self, model, cfg, device):
        self.mode = compile_mode(cfg)
        self.backend = cfg.get("compile_backend", "inductor")
        self.iters = int(cfg.get("compile_bench", 5))
        self.dev = device
        self.fwd = None  # compiled module for the rollout forward (None: eager)
        self.train_net = None  # compiled module of the real model for the train step (None: configured path)
        self.fwd_decided = self.train_decided = self.mode == "off"
        self.info = {"mode": self.mode, "forward": "eager", "train": "configured", "fwd_speedup": None, "train_speedup": None}
        why = self.unavailable()
        if why and self.mode != "off":
            self.log(f"off ({why}): eager / configured paths")
            self.fwd_decided = self.train_decided = True

    def unavailable(self):
        import importlib.util
        import os

        if self.mode == "auto" and self.dev.type != "cuda":
            return "no CUDA"
        if self.backend != "inductor":
            return None
        if os.name == "nt":
            return "Windows"
        if importlib.util.find_spec("triton") is None:
            return "no triton"
        return None

    def log(self, msg):
        print(f"  [compile] {msg}", flush=True)

    def _sync(self):
        if self.dev.type == "cuda":
            torch.cuda.synchronize(self.dev)

    def _time(self, fn, n):
        self._sync()
        t = time.perf_counter()
        for _ in range(n):
            fn()
        self._sync()
        return (time.perf_counter() - t) / max(n, 1)

    def _ab(self, fa, fb, n):
        """Alternating timings a, b, a, b -> (min a, min b): warm-up / clock drift hit both sides alike."""
        ta, tb = [], []
        for _ in range(2):
            ta.append(self._time(fa, n))
            tb.append(self._time(fb, n))
        return min(ta), min(tb)

    @staticmethod
    def _close(a, b, tol=0.05):
        """Outputs agree: same finite pattern, finite entries within tol (relative to the max; bf16 autocast noise)."""
        for x, y in zip(a, b):
            if not torch.is_tensor(x):
                continue
            x, y = x.float(), y.float()
            fx, fy = torch.isfinite(x), torch.isfinite(y)
            if not torch.equal(fx, fy):
                return False
            if fx.any() and float((x[fx] - y[fx]).abs().max()) > tol * max(1.0, float(y[fx].abs().max())):
                return False
        return True

    def _compile(self, net):
        return torch.compile(net, backend=self.backend)

    # ---------------------------------------------------------------- rollout forward
    def forward(self, net, x):
        """net(*x) for the learner's full batch (called inside Runner._fwd's autocast / inference mode)."""
        if not self.fwd_decided:
            self.fwd_decided = True
            try:
                cn = self._compile(net)
                t0 = time.perf_counter()
                out = cn(*x)
                self._sync()
                tc = time.perf_counter() - t0
                if not self._close(net(*x)[:2], out[:2]):
                    raise RuntimeError("compiled forward differs from eager")
                n = 2 if self.mode == "on" else self.iters
                te, tcmp = self._ab(lambda: net(*x), lambda: cn(*x), n)
                sp = te / max(tcmp, 1e-9)
                self.info["fwd_speedup"] = sp
                keep = self.mode == "on" or sp > 1.02
                self.fwd = cn if keep else None
                self.info["forward"] = "compiled" if keep else "eager"
                self.log(f"rollout forward ({x[0].shape[0]} rows): eager {1e3 * te:.1f} ms, compiled {1e3 * tcmp:.1f} ms "
                         f"({sp:.2f}x; first call incl. compile {tc:.0f}s) -> {self.info['forward']}")
            except Exception as e:  # noqa: BLE001  (speed only: never kill a run)
                self.fwd = None
                self.info["forward"] = "eager"
                self.log(f"rollout forward: compile failed ({type(e).__name__}: {str(e)[:200]}) -> eager")
        if self.fwd is not None:
            try:
                return self.fwd(*x)
            except Exception as e:  # noqa: BLE001
                self.fwd = None
                self.info["forward"] = "eager"
                self.log(f"rollout forward: compiled call failed ({type(e).__name__}: {str(e)[:200]}) -> eager from now on")
        return net(*x)

    # ---------------------------------------------------------------- train step
    def decide_train(self, model, opt, batch, graphs, mode, ent_coef, cfg, amp):
        """Benchmark the configured train step (`graphs` or eager) vs the compiled eager step on a deep copy of
        (model, opt) with one real minibatch (auto), then set self.train_net = compiled REAL model, or None."""
        self.train_decided = True
        xs, tg = batch
        x = (xs[0].long(), xs[1].float(), xs[2].long(), xs[3].long(), xs[4].float(), xs[5].bool())
        try:
            if self.mode == "auto":
                m2, o2 = copy.deepcopy((model, opt))
                p2 = [p for p in m2.parameters() if p.requires_grad]
                g2 = None
                if graphs is not None:
                    T = graphs.flat["ti"].numel() // (graphs.mb * graphs.lay["NI"])
                    A = graphs.flat["am"].numel() // graphs.mb
                    g2 = TrainGraphs(m2, o2, graphs.mb, T, A, self.dev)
                    label = "CUDA graphs"

                    def base():
                        g2.step(mode, xs, tg, ent_coef, cfg, amp)
                else:
                    label = "eager"

                    def base():
                        o2.zero_grad(set_to_none=True)
                        train_step(m2, o2, x, tg, mode, ent_coef, cfg, amp, p2)
                base()
                base()  # warm-up (and the graph capture)
                tb = self._time(base, self.iters)
                base2 = base
                cm2 = self._compile(m2)
                with torch.no_grad(), torch.autocast(self.dev.type, dtype=amp, enabled=self.dev.type == "cuda"):
                    if not self._close(m2(*x, aux=True)[:2], cm2(*x, aux=True)[:2]):
                        raise RuntimeError("compiled train forward differs from eager")

                def comp():
                    o2.zero_grad(set_to_none=True)
                    train_step(cm2, o2, x, tg, mode, ent_coef, cfg, amp, p2)
                t0 = time.perf_counter()
                comp()
                self._sync()
                tc0 = time.perf_counter() - t0
                comp()
                tb2, tc = self._ab(base2, comp, self.iters)
                tb = min(tb, tb2)
                sp = tb / max(tc, 1e-9)
                self.info["train_speedup"] = sp
                del comp, cm2, m2, o2, p2, base, base2, g2
                if self.dev.type == "cuda":
                    torch.cuda.empty_cache()
                keep = sp > 1.02
                self.log(f"train step (minibatch {x[0].shape[0]}): {label} {1e3 * tb:.1f} ms, compiled {1e3 * tc:.1f} ms "
                         f"({sp:.2f}x; first call incl. compile {tc0:.0f}s) -> {'compiled' if keep else label}")
                if not keep:
                    return
            self.train_net = self._compile(model)
            self.info["train"] = "compiled"
            if self.mode == "on":
                self.log("train step: compiled (ppo.compile: true; CUDA graphs off for the train step)")
        except Exception as e:  # noqa: BLE001
            self.train_net = None
            self.info["train"] = "configured"
            self.log(f"train step: compile benchmark failed ({type(e).__name__}: {str(e)[:200]}) -> configured path")
            if self.dev.type == "cuda":
                torch.cuda.empty_cache()


