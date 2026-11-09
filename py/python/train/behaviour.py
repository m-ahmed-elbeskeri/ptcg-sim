"""Behaviour metrics during training: the pilot-audit indicators (decks/meta_check/pilot_audit.md) on a small batch
of learner-vs-learner games per matchup, at every eval. Reuses deckbuild/watch_games.py (play_logged, pilot_metrics).

Config (train.py, off by default: key absent or matchups empty):
    eval:
      behaviour:
        games: 24          # per matchup (even: both seats)
        envs: 48           # envs of the dedicated VecEnv (all matchups' games are not batched together)
        every: 0           # 0: at every eval; N: every N updates
        matchups:          # kind = the archetype of deck A (crustle | slowking | honchkrow); paths relative to the repo
          - {kind: crustle, a: decks/real/559/02_Crustle.txt, b: decks/real/583/01_Dragapult.txt}
One row per eval in runs/<name>/behaviour.csv: update, env_steps, seconds, and every metric of every matchup.
"""
import os
import sys
import time

import numpy as np
import torch

from envutil import ptcg_py, resolve

_DB = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "deckbuild")
if _DB not in sys.path:
    sys.path.append(_DB)
from watch_games import pilot_metrics, play_logged  # noqa: E402

DEFAULT_MATCHUPS = [
    {"kind": "crustle", "a": "decks/real/559/02_Crustle.txt", "b": "decks/real/583/01_Dragapult.txt"},
    {"kind": "slowking", "a": "decks/real/584/01_Slowking.txt", "b": "decks/real/583/01_Dragapult.txt"},
    {"kind": "honchkrow", "a": "decks/real/584/02_Rocket_s_Honchkrow.txt", "b": "decks/real/583/01_Dragapult.txt"},
]


class BehaviourEval:
    def __init__(self, bcfg, env_cfg, device, seed=0):
        self.cfg = bcfg
        self.device = device
        self.games = int(bcfg.get("games", 24))
        ms = bcfg.get("matchups") or DEFAULT_MATCHUPS
        self.matchups = []
        paths = []
        for m in ms:
            for k in ("a", "b"):
                p = resolve(m[k])
                if not os.path.exists(p):
                    raise SystemExit(f"behaviour eval: deck {m[k]} not found")
                if p not in paths:
                    paths.append(p)
            self.matchups.append((m["kind"], paths.index(resolve(m["a"])), paths.index(resolve(m["b"]))))
        from envutil import ensure_pool

        self.env = ptcg_py.VecEnv(ensure_pool(env_cfg.get("pool", "data/real_cards.json")), paths,
                                  n_envs=int(bcfg.get("envs", self.games)), seed=seed, threads=env_cfg.get("threads", 0),
                                  max_tokens=env_cfg.get("max_tokens", 112), max_actions=env_cfg.get("max_actions", 64),
                                  track_info=True, strict=True)
        self.gen = torch.Generator(device=device)
        self.gen.manual_seed(seed + 1)
        self.model = None

    @torch.no_grad()
    def _act(self, obs, rows):
        dev = self.device
        out = np.zeros(len(rows), np.int64)
        order = np.argsort(obs["tok_len"][rows], kind="stable")
        for s in range(0, len(rows), 256):
            ch = order[s:s + 256]
            r = rows[ch]
            t = max(int(obs["tok_len"][r].max()), 1)
            a = max(int(obs["n_actions"][r].max()), 1)
            x = (torch.from_numpy(obs["tok_int"][r, :t]).to(dev).long(), torch.from_numpy(obs["tok_float"][r, :t]).to(dev).float(),
                 torch.from_numpy(obs["tok_len"][r]).to(dev).long(), torch.from_numpy(obs["act_int"][r, :a]).to(dev).long(),
                 torch.from_numpy(obs["act_float"][r, :a]).to(dev).float(), torch.from_numpy(obs["act_mask"][r, :a]).to(dev).bool())
            with torch.autocast(dev.type, dtype=torch.bfloat16, enabled=dev.type == "cuda"):
                logits, _, _ = self.model(*x)
            logits = logits.float()
            u = torch.rand(logits.shape, device=dev, generator=self.gen).clamp_(1e-9, 1.0)
            out[ch] = (logits - torch.log(-torch.log(u))).argmax(-1).cpu().numpy()
        return out

    def run(self, model, seed):
        """{metric: value} over every matchup (the net pilots both seats, Gumbel sampling like arena.py)."""
        was = model.training
        model.eval()
        self.model = model
        t0 = time.perf_counter()
        row = {}
        try:
            for j, (kind, ia, ib) in enumerate(self.matchups):
                g = play_logged(self.env, self._act, self.games, seed * 7 + j, deck_a=ia, deck_b=ib)
                row.update(pilot_metrics(g, kind))
        finally:
            self.model = None
            model.train(was)
        row["behaviour_s"] = time.perf_counter() - t0
        return row


def summary(row):
    keys = ["crustle_ex_attacks_wasted", "crustle_boss_on_crustle", "slowking_seek_per_game",
            "slowking_engine_discards_per_game", "honchkrow_rf_ex_short", "honchkrow_mimicry_rate"]
    parts = []
    for k in keys:
        if k in row:
            v = row[k]
            parts.append(f"{k}={v:.2f}" if isinstance(v, float) else f"{k}={v}")
    for k, v in row.items():
        if k.endswith("_win"):
            parts.append(f"{k}={v:.2f}" if isinstance(v, float) else f"{k}={v}")
    return " ".join(parts)
