"""Players for evaluation, parsed from specs:

    net:<ckpt>[,greedy=1]                         the raw policy (samples by default, like evaluate.py)
    search:<ckpt>[,mode=det,sims=64,dets=4,c=1.25,fpu=0,dir=0,leaves=1,temp=0,model=env]
        mode=det: one pUCT tree per determinized copy (puct.PUCT; sims per copy, dets copies)
        mode=is : one open-loop ISMCTS tree per env, a fresh world per simulation (ismcts.ISPUCT; sims
                  total per move, dets ignored, leaves = simulations per env per wave with virtual loss)
        batch=512: max rows per net forward (lower it on a small / shared GPU)
    bot:<kind>                                    a Rust bot (VecEnv.teacher_actions)

Every player implements act(env, obs, rows) -> int64 actions for the given env rows (their acting seats).
"""
import os
import sys

_HERE = os.path.dirname(os.path.abspath(__file__))
_TRAIN = os.path.join(os.path.dirname(_HERE), "train")
if _TRAIN not in sys.path:
    sys.path.insert(0, _TRAIN)

import envutil  # noqa: E402,F401  (sys.path / site set-up, ptcg_py import)
import numpy as np  # noqa: E402
import torch  # noqa: E402
from envutil import ptcg_py, sample_masked  # noqa: E402

from ismcts import ISPUCT  # noqa: E402
from puct import PUCT, NetEval  # noqa: E402

_MODELS = {}


def load_model(path, env, device):
    """PTCGNet from a trainer checkpoint (cached per path)."""
    from model import build_model

    key = (os.path.abspath(path), str(device))
    if key not in _MODELS:
        ck = torch.load(path, map_location="cpu", weights_only=False)
        m = build_model(env, ptcg_py.layout(), ck["cfg"]).to(device)
        m.load_state_dict(ck["model"])
        m.eval()
        _MODELS[key] = (m, ck)
    return _MODELS[key]


def ckpt_env_sizes(path):
    ck = torch.load(path, map_location="cpu", weights_only=False)
    e = ck["cfg"]["env"]
    return e.get("max_tokens", 112), e.get("max_actions", 64)


def parse_spec(spec):
    kind, _, rest = spec.partition(":")
    if kind == "bot":
        return kind, rest, {}
    parts = rest.split(",")
    path = parts[0]
    opts = {}
    for p in parts[1:]:
        k, _, v = p.partition("=")
        opts[k.strip()] = v.strip()
    return kind, path, opts


class BotPlayer:
    def __init__(self, kind):
        self.kind = kind
        self.name = f"bot:{kind}"
        self.t = 0
        self.moves = 0
        self.seconds = 0.0

    def act(self, env, obs, rows):
        import time

        t0 = time.perf_counter()
        self.t += 1
        a = env.teacher_actions(self.kind, seed=self.t, envs=[int(i) for i in rows]).astype(np.int64)
        self.moves += len(rows)
        self.seconds += time.perf_counter() - t0
        return a[rows]


class NetPlayer:
    def __init__(self, path, env, device, greedy=False, max_batch=512):
        self.model, ck = load_model(path, env, device)
        self.net = NetEval(self.model, device, max_batch=max_batch)
        self.greedy = greedy
        self.name = f"net{'(argmax)' if greedy else ''}:{os.path.basename(path)}@{ck.get('update')}"
        self.moves = 0
        self.seconds = 0.0

    @torch.no_grad()
    def act(self, env, obs, rows):
        import time

        t0 = time.perf_counter()
        p, _ = self.net(obs, np.asarray(rows))
        if self.greedy:
            a = p.argmax(1)
        else:
            # Gumbel sampling from the masked softmax (same distribution as evaluate.py's sample_masked)
            lp = np.log(np.maximum(p, 1e-30))
            lp[p <= 0] = -np.inf
            g = -np.log(-np.log(np.random.default_rng(self.moves).random(p.shape).clip(1e-9, 1.0)))
            a = (lp + g).argmax(1)
        self.moves += len(rows)
        self.seconds += time.perf_counter() - t0
        return a.astype(np.int64)


class SearchPlayer:
    def __init__(self, path, env, device, mode="det", sims=64, dets=4, c=1.25, fpu=0.0, dir=0.0, leaves=1, temp=0.0, model="env", max_batch=512, seed=0, threads=0):
        self.model, ck = load_model(path, env, device)
        self.net = NetEval(self.model, device, max_batch=max_batch)
        self.pool = ptcg_py.SearchPool(env, model=model, threads=threads)  # threads=0: all cores
        if mode == "det":
            self.search = PUCT(self.pool, self.net, sims=sims, dets=dets, c_puct=c, fpu=fpu, dirichlet=dir, leaves=leaves, temp=temp, seed=seed)
            desc = f"det,sims={sims},dets={dets}"
        elif mode == "is":
            self.search = ISPUCT(self.pool, self.net, sims=sims, c_puct=c, fpu=fpu, dirichlet=dir, leaves=leaves, temp=temp, seed=seed)
            desc = f"is,sims={sims},leaves={leaves}"
        else:
            raise SystemExit(f"unknown search mode {mode} (det | is)")
        self.name = f"search({desc},c={c},fpu={fpu}):{os.path.basename(path)}@{ck.get('update')}"

    @property
    def moves(self):
        return self.search.stats["moves"]

    @property
    def seconds(self):
        return self.search.stats["seconds"]

    def act(self, env, obs, rows):
        a, _ = self.search.search(env, rows)
        return a


def make_player(spec, env, device, threads=0):
    kind, path, o = parse_spec(spec)
    if kind == "bot":
        return BotPlayer(path)
    if kind == "net":
        return NetPlayer(path, env, device, greedy=o.get("greedy", "0") not in ("0", "false"))
    if kind == "search":
        return SearchPlayer(
            path, env, device, mode=o.get("mode", "det"),
            sims=int(o.get("sims", 64)), dets=int(o.get("dets", 4)), c=float(o.get("c", 1.25)), fpu=float(o.get("fpu", 0.0)),
            dir=float(o.get("dir", 0.0)), leaves=int(o.get("leaves", 1)), temp=float(o.get("temp", 0.0)), model=o.get("model", "env"),
            max_batch=int(o.get("batch", 512)), threads=threads,
        )
    raise SystemExit(f"unknown player spec {spec}")
