"""Checks of search distillation (py/python/train/distill.py, py/python/search/distill_worker.py):

  1. shard round trip: real observe() rows -> stack_rows (trimmed to the shard max) -> write_shard (atomic) ->
     read_shard -> pad_batch reproduces every row exactly (tokens, actions, mask, visit distribution, targets),
     padding zero; batches mixing shards of different widths pad consistently;
  2. visit_dist: a key's visits split evenly over its action indices, normalised over the legal ones;
  3. prune_shards keeps the newest K;
  4. training a tiny model (CPU) on one fixed shard lowers the distill CE and value loss;
  5. DistillSource ages out old shards and samples padded batches.

    python -I py/tests/distill_check.py
"""
import os
import site
import sys
import tempfile
import time

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
for p in (os.path.join(ROOT, "py", "python", "train"), os.path.join(ROOT, "py", "python", "search")):
    sys.path.insert(0, p)
if site.getusersitepackages() not in sys.path:
    sys.path.append(site.getusersitepackages())

import envutil  # noqa: E402
import numpy as np  # noqa: E402
import torch  # noqa: E402

from distill import (DistillSource, batch_tensors, distill_loss, obs_row, pad_batch, prune_shards,  # noqa: E402
                     read_shard, stack_rows, write_shard)
from envutil import make_env, ptcg_py  # noqa: E402
from model import build_model  # noqa: E402

ok = True


def check(cond, msg):
    global ok
    print(("ok   " if cond else "FAIL ") + msg)
    ok &= bool(cond)


def collect_rows(env, steps, rng):
    """Random-play rows with a random 'visit distribution' over the legal actions and a fake outcome."""
    rows = []
    for _ in range(steps):
        obs = env.observe()
        n = env.n_envs
        for i in range(n):
            k = int(obs["n_actions"][i])
            if k < 2:
                continue
            r = obs_row(obs, i)
            pi = np.zeros(k, np.float32)
            # a peaked target: most mass on one action (learnable from the tokens: the first legal action)
            pi[0] = 0.8
            pi[1:] = 0.2 / (k - 1)
            r.update(pi=pi, q=float(rng.random()), vnet=0.5, z=float(int(obs["seat"][i]) == 0), seat=int(obs["seat"][i]),
                     target=bool(i % 2), deck=i % 3, update=7)
            rows.append(r)
        env.step(rng.integers(0, np.maximum(obs["n_actions"], 1)).astype(np.int64))
    return rows


def main():
    rng = np.random.default_rng(0)
    env = make_env({"decks": "decks/real/584/*.txt", "max_tokens": 112, "max_actions": 64}, n_envs=16, seed=3)
    env.reset()
    rows = collect_rows(env, 12, rng)
    check(len(rows) > 50, f"collected {len(rows)} decision rows")
    d = tempfile.mkdtemp(prefix="distill_check_")
    half = len(rows) // 2
    sa, sb = stack_rows(rows[:half]), stack_rows(rows[half:])
    pa = write_shard(d, sa, tag="a")
    time.sleep(1.1)
    pb = write_shard(d, sb, tag="b")
    check(not [f for f in os.listdir(d) if f.endswith(".tmp")], "no tmp files left after atomic writes")
    ra, rb = read_shard(pa), read_shard(pb)
    check(ra["ti"].shape[1] == max(int(r["tlen"]) for r in rows[:half]), "token axis trimmed to the shard max tok_len")
    check(ra["ai"].shape[1] == max(int(r["nact"]) for r in rows[:half]), "action axis trimmed to the shard max n_actions")
    # pad both shards into one batch, compare with the original untrimmed rows
    b = pad_batch([(ra, np.arange(len(ra["z"]))), (rb, np.arange(len(rb["z"])))], T=112, A=64)
    bad = 0
    for j, r in enumerate(rows):
        for k in ("ti", "tf", "ai", "af", "am"):
            if not np.array_equal(b[k][j], r[k]):
                bad += 1
        k_ = int(r["nact"])
        if not np.allclose(b["pi"][j, :k_], r["pi"]) or b["pi"][j, k_:].any():
            bad += 1
        for k in ("tlen", "nact", "seat", "target", "deck", "update"):
            if int(b[k][j]) != int(r[k]):
                bad += 1
        if abs(float(b["z"][j]) - r["z"]) > 1e-6 or abs(float(b["q"][j]) - r["q"]) > 1e-6:
            bad += 1
    check(bad == 0, f"round trip exact for {len(rows)} rows incl. zero padding ({bad} mismatches)")
    check(np.allclose(b["pi"].sum(1), 1.0, atol=1e-5), "visit distributions sum to 1")
    check(not (b["pi"] * ~b["am"]).any(), "no visit mass on illegal actions")

    # visit_dist: duplicate keys share their key's visits
    from distill_worker import visit_dist

    pi = visit_dist(np.array([6, 0, 2, 0], np.float32), np.array([11, 11, 22, 33]), 4)
    check(np.allclose(pi, [0.375, 0.375, 0.25, 0.0]), f"visit_dist splits a key's visits over its copies {pi}")
    check(visit_dist(np.zeros(3), np.array([1, 2, 3]), 3) is None, "visit_dist: no visits -> None")

    # training on the fixed shard lowers the loss (tiny model, CPU)
    torch.manual_seed(0)
    cfg = {"model": {"d": 32, "layers": 1, "heads": 2, "ff": 64}}
    model = build_model(env, ptcg_py.layout(), cfg)
    opt = torch.optim.AdamW(model.parameters(), lr=3e-3)
    src = DistillSource(d, max_age_min=60, max_rows=10**6, seed=1)
    src.refresh(min_interval=0)
    check(src.rows == len(rows), f"DistillSource loads both shards ({src.rows} rows)")
    ces, vls = [], []
    for it in range(60):
        bb = src.sample(64)
        x, p_, z, q = batch_tensors(bb, torch.device("cpu"))
        opt.zero_grad()
        loss, ce, kl, vl = distill_loss(model, x, p_, z, q, weight=1.0, value_weight=1.0)
        loss.backward()
        opt.step()
        ces.append(float(ce.detach()))
        vls.append(float(vl.detach()))
    c0, c1, v0, v1 = np.mean(ces[:5]), np.mean(ces[-5:]), np.mean(vls[:5]), np.mean(vls[-5:])
    print(f"     distill CE {c0:.3f} -> {c1:.3f}   value BCE {v0:.3f} -> {v1:.3f}")
    check(c1 < c0 - 0.1, "distill CE decreases when training on a fixed shard")
    check(v1 < v0, "value BCE decreases when training on a fixed shard")

    # target_only filter and ageing
    src_t = DistillSource(d, max_age_min=60, target_only=True)
    src_t.refresh(min_interval=0)
    check(src_t.rows == sum(1 for r in rows if r["target"]), "target_only keeps the --decks seat's rows only")
    os.utime(pa, (time.time() - 7200, time.time() - 7200))
    src.refresh(min_interval=0)
    check(src.rows == len(rb["z"]), "shards older than max_age_min are dropped")
    gone = prune_shards(d, max_shards=1)
    check(gone == 1 and os.path.exists(pb) and not os.path.exists(pa), "prune_shards keeps the newest")
    for f in os.listdir(d):
        os.remove(os.path.join(d, f))
    os.rmdir(d)
    print("ALL OK" if ok else "SOME CHECKS FAILED")
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()
