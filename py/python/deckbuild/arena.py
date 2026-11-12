"""Arena: plays scheduled deck-vs-deck matches with the trained network as the pilot of BOTH seats.

One VecEnv runs many games at once; its deck list is replaced per batch (`ptcg_py.set_decks`) and the matches
are queued in Rust (`ptcg_py.schedule`): every env that finishes a game pops the next match, so the GPU sees
one batched forward over all envs per step and long games never stall the others. Each match carries its own
game seed (paired seeds: every candidate meets an opponent on the same deals, both seats).

    arena = Arena(pool, ckpt, n_envs=256)
    winners = arena.run(decks, [(deck_i, deck_j, seed), ...])  # winner seat per match: 0 / 1 / 2 (draw)

`pilot="net"` samples from the raw policy (screening); `pilot="search:<opts>"` uses play-time ISMCTS from
py/python/search (final verification; slow). With `cand_seat` (per match: the seat of the candidate deck) only the
candidate's decisions use the search pilot, the field side plays the raw policy of the same net.
`arena.with_ckpt(other)` -> an Arena for another pilot checkpoint that shares this one's VecEnv when the observation
sizes match (else a new VecEnv).
"""
import os
import sys
import time

_HERE = os.path.dirname(os.path.abspath(__file__))
_PY = os.path.dirname(_HERE)
for p in (os.path.join(_PY, "train"), os.path.join(_PY, "search"), _PY):
    if p not in sys.path:
        sys.path.insert(0, p)

import envutil  # noqa: E402,F401  (sys.path / site set-up, ptcg_py import)
import numpy as np  # noqa: E402
import torch  # noqa: E402
from envutil import ptcg_py  # noqa: E402


def load_net(ckpt, env, device):
    from model import build_model

    ck = torch.load(ckpt, map_location="cpu", weights_only=False)
    m = build_model(env, ptcg_py.layout(), ck["cfg"]).to(device)
    m.load_state_dict(ck["model"])
    m.eval()
    return m, ck


_ENV_DECKS = {}  # id(VecEnv) -> deck list key currently set (shared by every Arena on that env)


def ckpt_sizes(ckpt):
    ck = torch.load(ckpt, map_location="cpu", weights_only=False)
    e = ck["cfg"]["env"]
    return e.get("max_tokens", 112), e.get("max_actions", 64)


class Arena:
    def __init__(self, pool, ckpt, any_deck, n_envs=256, threads=0, seed=0, device=None, max_batch=512,
                 greedy=False, adjudicate_turn=0, temp=1.0):
        self.device = device or torch.device("cuda" if torch.cuda.is_available() else "cpu")
        T, A = ckpt_sizes(ckpt)
        self.env = ptcg_py.VecEnv(pool, [any_deck], n_envs=n_envs, seed=seed, threads=threads, max_tokens=T,
                                  max_actions=A, track_info=True, strict=True)
        self._pool, self._any_deck, self._threads, self._seed = pool, any_deck, threads, seed
        self.n = n_envs
        self.ckpt = ckpt
        self.model, ck = load_net(ckpt, self.env, self.device)
        self.ckpt_update = ck.get("update")
        self.max_batch = max_batch
        self.greedy = greedy
        self.temp = temp
        self.adjudicate_turn = adjudicate_turn
        self.decks = None
        self.games = 0
        self.decisions = 0
        self.seconds = 0.0
        self._gen = torch.Generator(device=self.device)
        self._gen.manual_seed(seed + 1)

    # ------------------------------------------------------------------ policy
    @torch.no_grad()
    def _net_act(self, obs, rows):
        dev = self.device
        out = np.zeros(len(rows), np.int64)
        order = np.argsort(obs["tok_len"][rows], kind="stable")
        for s in range(0, len(rows), self.max_batch):
            ch = order[s:s + self.max_batch]
            r = rows[ch]
            t = max(int(obs["tok_len"][r].max()), 1)
            a = max(int(obs["n_actions"][r].max()), 1)
            ti = torch.from_numpy(obs["tok_int"][r, :t]).to(dev, non_blocking=True).long()
            tf = torch.from_numpy(obs["tok_float"][r, :t]).to(dev, non_blocking=True)
            tl = torch.from_numpy(obs["tok_len"][r]).to(dev).long()
            ai = torch.from_numpy(obs["act_int"][r, :a]).to(dev, non_blocking=True).long()
            af = torch.from_numpy(obs["act_float"][r, :a]).to(dev, non_blocking=True)
            am = torch.from_numpy(obs["act_mask"][r, :a]).to(dev, non_blocking=True)
            with torch.autocast(dev.type, dtype=torch.bfloat16, enabled=dev.type == "cuda"):
                logits, _, _ = self.model(ti, tf, tl, ai, af, am)
            logits = logits.float()
            if self.greedy:
                act = logits.argmax(-1)
            else:
                u = torch.rand(logits.shape, device=dev, generator=self._gen).clamp_(1e-9, 1.0)
                act = (logits / self.temp - torch.log(-torch.log(u))).argmax(-1)
            out[ch] = act.cpu().numpy()
        return out

    # ------------------------------------------------------------------ matches
    def set_decks(self, decks):
        """decks: list of card-id lists. Skipped when unchanged."""
        key = [tuple(d) for d in decks]
        if key != _ENV_DECKS.get(id(self.env)):
            ptcg_py.set_decks(self.env, [list(d) for d in decks])
            _ENV_DECKS[id(self.env)] = key
        self.decks = key

    def with_ckpt(self, ckpt):
        """Arena piloted by another checkpoint (same envs / settings)."""
        if os.path.abspath(ckpt) == os.path.abspath(self.ckpt):
            return self
        if ckpt_sizes(ckpt) != ckpt_sizes(self.ckpt):
            return Arena(self._pool, ckpt, self._any_deck, n_envs=self.n, threads=self._threads, seed=self._seed + 7,
                         device=self.device, max_batch=self.max_batch, greedy=self.greedy, adjudicate_turn=self.adjudicate_turn, temp=self.temp)
        a = Arena.__new__(Arena)
        a.__dict__.update(self.__dict__)
        a.ckpt = ckpt
        a.model, ck = load_net(ckpt, self.env, self.device)
        a.ckpt_update = ck.get("update")
        a.games, a.decisions, a.seconds = 0, 0, 0.0
        a._gen = torch.Generator(device=self.device)
        a._gen.manual_seed(self._seed + 11)
        return a

    def run(self, decks, matches, pilot="net", log_every=0, label="", cand_seat=None):
        """Play `matches` [(i, j, seed)] (deck i in seat 0 vs deck j in seat 1, indices into `decks`).
        cand_seat: optional per-match seat (0/1) that `pilot` plays; the other seat plays the raw net (None: both seats).
        Returns winner per match: int8 array (0, 1, 2 = draw)."""
        res = np.full(len(matches), -1, np.int8)
        if not matches:
            return res
        self.set_decks(decks)
        env = self.env
        player = None
        if pilot != "net":
            import player as P

            player = P.make_player(pilot.replace("CKPT", self.ckpt), env, self.device, threads=self._threads)
        cs = np.asarray(cand_seat, np.int64) if (cand_seat is not None and player is not None) else None
        ptcg_py.schedule(env, [(k, int(i), int(j), int(s)) for k, (i, j, s) in enumerate(matches)], restart=True)
        t0 = time.perf_counter()
        last = t0
        left = len(matches)
        mids = np.asarray(ptcg_py.match_ids(env))
        while left > 0:
            obs = env.observe()
            outs = []
            if self.adjudicate_turn:
                late = np.nonzero((obs["tok_float"][:, 0, 0] * 50 >= self.adjudicate_turn - 0.5) & (mids >= 0))[0]
                if len(late):
                    outs.append((mids.copy(), env.adjudicate([int(i) for i in late])))
                    mids = np.asarray(ptcg_py.match_ids(env))
                    obs = env.observe()
            act = np.zeros(self.n, np.int64)
            rows = np.nonzero(mids >= 0)[0]
            if len(rows):
                if player is None:
                    act[rows] = self._net_act(obs, rows)
                elif cs is None:
                    act[rows] = player.act(env, obs, rows)
                else:
                    is_c = np.asarray(obs["seat"])[rows] == cs[mids[rows]]
                    rc, rf = rows[is_c], rows[~is_c]
                    if len(rc):
                        act[rc] = player.act(env, obs, rc)
                    if len(rf):
                        act[rf] = self._net_act(obs, rf)
                self.decisions += len(rows)
            outs.append((mids, env.step(act)))
            for m, out in outs:
                d = out["done"]
                if d.any():
                    for i in np.nonzero(d & (m >= 0))[0]:
                        k = m[i]
                        if res[k] < 0:
                            res[k] = out["winner"][i]
                            left -= 1
            mids = np.asarray(ptcg_py.match_ids(env))
            if not (mids >= 0).any() and ptcg_py.pending(env) == 0 and left > 0:
                # should not happen: every scheduled match is either running or queued
                print(f"arena: {left} matches lost, marking draws", flush=True)
                res[res < 0] = 2
                left = 0
            if log_every and time.perf_counter() - last > log_every:
                last = time.perf_counter()
                done = len(matches) - left
                print(f"    {label} {done}/{len(matches)} games  {done / (last - t0):.1f} games/s", flush=True)
        ptcg_py.unschedule(env)
        dt = time.perf_counter() - t0
        self.seconds += dt
        self.games += len(matches)
        if player is not None:
            # SearchPool shares the env's deck list; drop it so the next set_decks can replace the list
            del player
            import gc

            gc.collect()
        return res
