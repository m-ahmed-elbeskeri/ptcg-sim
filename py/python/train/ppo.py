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
import time

import numpy as np
import torch
import torch.nn.functional as F

from envutil import KD, KH, ObsBatch, RustTeacher, sample_masked, trimmed
from league import BOT, SELF, SNAP


class Runner:
    def __init__(self, env, model, league, device, cfg, teacher=None):
        self.env = env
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
        self.env.reset()
        self.reassign(np.arange(N))
        self._alloc()

    def _alloc(self):
        L, N, T, A, dev = self.cfg["rollout_len"], self.N, self.T, self.A, self.device
        lay = self.model.lay
        NI, NF, NAI, NAF = lay["NI"], lay["NF"], lay["NAI"], lay["NAF"]
        # the big observation arrays live in pinned host memory (VRAM is scarce on a 4 GB card);
        # minibatches are gathered on the host and copied over
        pin = dev.type == "cuda"
        self.big = {
            "ti": torch.zeros(L, N, T, NI, dtype=torch.int16).pin_memory() if pin else torch.zeros(L, N, T, NI, dtype=torch.int16),
            "tf": torch.zeros(L, N, T, NF, dtype=torch.float16).pin_memory() if pin else torch.zeros(L, N, T, NF, dtype=torch.float16),
            "ai": torch.zeros(L, N, A, NAI, dtype=torch.int16).pin_memory() if pin else torch.zeros(L, N, A, NAI, dtype=torch.int16),
            "af": torch.zeros(L, N, A, NAF, dtype=torch.float16).pin_memory() if pin else torch.zeros(L, N, A, NAF, dtype=torch.float16),
            "am": torch.zeros(L, N, A, dtype=torch.bool).pin_memory() if pin else torch.zeros(L, N, A, dtype=torch.bool),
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
        kind, arg, seat, names = self.league.sample(len(ids))
        self.league.apply(self.env, ids, kind, arg, seat, names, self.opp)

    def _finish(self, out):
        done = out["done"]
        if not done.any():
            return
        ids = np.nonzero(done)[0]
        w = out["winner"][ids]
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
        self.reassign(ids)

    # ------------------------------------------------------------------ forward helpers
    def _fwd(self, net, ob, rows=None):
        ti, tf, tl, ai, af, am, na = ob.ti, ob.tf, ob.tlen, ob.ai, ob.af, ob.am, ob.nact
        if rows is not None:
            ti, tf, tl, ai, af, am, na = ti[rows], tf[rows], tl[rows], ai[rows], af[rows], am[rows], na[rows]
        x = trimmed(ti, tf, tl, ai, af, am, na)
        with torch.autocast(self.device.type, dtype=self.amp, enabled=self.device.type == "cuda"):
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
            # which rows are played by a snapshot
            ok = torch.from_numpy(self.opp["kind"]).to(dev)
            os_ = torch.from_numpy(self.opp["seat"]).to(dev)
            oa = torch.from_numpy(self.opp["arg"]).to(dev)
            snap_rows = (ok == SNAP) & (os_ == seat)
            if mode == "bc" and isinstance(self.teacher, RustTeacher):
                te = time.perf_counter()
                self.teacher_seed += 1
                act = torch.from_numpy(self.teacher.act_env(self.env, self.teacher_seed)).to(dev).long()
                t_env += time.perf_counter() - te
            elif mode == "bc":
                act = self.teacher.act(ob.ti, ob.tf, ob.ai, ob.af, ob.am)
            else:
                act = sample_masked(logits)
            if snap_rows.any():
                for k in torch.unique(oa[snap_rows]).tolist():
                    rows = torch.nonzero(snap_rows & (oa == k)).squeeze(1)
                    net = self.league.snapshot_net(int(k), self.model, dev)
                    sl, _ = self._fwd(net, ob, rows)
                    act[rows] = sample_masked(sl)
            logp = torch.log_softmax(logits, -1).gather(1, act[:, None]).squeeze(1)
            act_np = act.cpu().numpy()
            g = self.big
            g["ti"][t].copy_(torch.from_numpy(obs["tok_int"]))
            g["tf"][t].copy_(torch.from_numpy(obs["tok_float"]))
            g["ai"][t].copy_(torch.from_numpy(obs["act_int"]))
            g["af"][t].copy_(torch.from_numpy(obs["act_float"]))
            g["am"][t].copy_(torch.from_numpy(obs["act_mask"]))
            te = time.perf_counter()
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
        return {"t_collect": dt, "t_env": t_env}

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


def update(model, opt, runner, adv, ret, cfg, mode, ent_coef, lr):
    """PPO (mode 'ppo') or behaviour cloning (mode 'bc') epochs over the rollout buffer."""
    b = runner.buf
    L, N = b["seat"].shape
    M = L * N
    flat = {k: v.reshape(M, *v.shape[2:]) for k, v in b.items()}
    big = {k: v.reshape(M, *v.shape[2:]) for k, v in runner.big.items()}
    dev = runner.device

    def host(k, idx_cpu, ncols):
        x = big[k][idx_cpu, :ncols]
        return x.to(dev)
    adv_f = adv.reshape(M)
    ret_f = ret.reshape(M)
    pol = flat["pol"]
    if mode == "ppo":
        a_sel = adv_f[pol]
        adv_f = (adv_f - a_sel.mean()) / (a_sel.std() + 1e-6)
    for g in opt.param_groups:
        g["lr"] = lr
    mb = cfg["minibatch"]
    epochs = cfg["epochs"] if mode == "ppo" else cfg.get("bc_epochs", 2)
    clip = cfg.get("clip", 0.2)
    vf, auxw = cfg.get("vf_coef", 1.0), cfg.get("aux_coef", 0.1)
    amp = runner.amp
    n_cards1 = model.n_cards1
    stats = {}
    cnt = 0
    model.train()
    stop = False
    for ep in range(epochs):
        perm = torch.randperm(M, device=runner.device)
        for s0 in range(0, M - mb + 1, mb):
            idx = perm[s0:s0 + mb]
            idx_c = idx.cpu()
            tl, na = flat["tlen"][idx], flat["nact"][idx]
            tmax, amax = int(tl.max()), max(int(na.max()), 1)
            x = trimmed(host("ti", idx_c, tmax), host("tf", idx_c, tmax), tl, host("ai", idx_c, amax), host("af", idx_c, amax), host("am", idx_c, amax), na)
            with torch.autocast(runner.device.type, dtype=amp, enabled=runner.device.type == "cuda"):
                logits, v, aux = model(*x, aux=True)
            act = flat["act"][idx]
            pm = pol[idx]
            logp_all = torch.log_softmax(logits, -1)
            logp = logp_all.gather(1, act[:, None]).squeeze(1)
            p = logp_all.exp()
            ent = -(p * torch.where(x[5], logp_all, torch.zeros_like(logp_all))).sum(-1)
            if mode == "ppo":
                ratio = torch.exp(logp - flat["logp"][idx])
                a = adv_f[idx]
                pg = -torch.min(ratio * a, ratio.clamp(1 - clip, 1 + clip) * a)
                pg_loss = masked_mean(pg, pm)
                with torch.no_grad():
                    kl = masked_mean((ratio - 1) - torch.log(ratio), pm)
                    cf = masked_mean(((ratio - 1).abs() > clip).float(), pm)
            else:
                pg_loss = masked_mean(-logp, pm)
                with torch.no_grad():
                    kl = masked_mean((logits.argmax(-1) == act).float(), pm)  # BC: accuracy
                    cf = torch.zeros(())
            ent_m = masked_mean(ent, pm)
            v_loss = F.binary_cross_entropy_with_logits(v, ret_f[idx])
            # aux heads
            nv, nc = flat["nv"][idx], flat["nc"][idx]
            okv = nv >= 0
            l_verb = masked_mean(F.cross_entropy(aux["opp_verb"], nv.clamp(min=0), reduction="none"), okv)
            l_card = masked_mean(F.cross_entropy(aux["opp_card"], nc.clamp(0, n_cards1 - 1), reduction="none"), okv)
            lh, okh = soft_ce(aux["opp_hand"], flat["h_ids"][idx], flat["h_cnt"][idx], n_cards1)
            l_hand = masked_mean(lh, okh & flat["h_ok"][idx])
            ld, okd = soft_ce(aux["opp_deck"], flat["d_ids"][idx], flat["d_cnt"][idx], n_cards1)
            l_deck = masked_mean(ld, okd & flat["h_ok"][idx])
            loss = pg_loss - ent_coef * ent_m + vf * v_loss + auxw * (l_verb + l_card + l_hand + l_deck)
            opt.zero_grad(set_to_none=True)
            loss.backward()
            gn = torch.nn.utils.clip_grad_norm_(model.parameters(), cfg.get("grad_clip", 1.0))
            opt.step()
            vals = {"loss": loss, "pg": pg_loss, "v": v_loss, "ent": ent_m, "kl_or_acc": kl, "clipfrac": cf,
                    "aux_verb": l_verb, "aux_card": l_card, "aux_hand": l_hand, "aux_deck": l_deck, "gnorm": gn}
            for k, val in vals.items():
                stats[k] = stats.get(k, 0.0) + val.detach().float()
            cnt += 1
            if mode == "ppo" and float(kl) > cfg.get("target_kl", 0.05) * 1.5:
                stop = True
                break
        if stop:
            break
    out = {k: float(v) / max(cnt, 1) for k, v in stats.items()}
    out["minibatches"] = cnt
    with torch.no_grad():
        out["ev"] = float(1 - torch.var(ret_f - flat["val"]) / torch.var(ret_f).clamp(min=1e-6))
    return out
