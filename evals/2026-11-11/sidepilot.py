"""Deck-vs-field matches where the CANDIDATE side and the FIELD side can have different pilots (paired seeds, both
seats). Used for Q3 (search depth: search pilots the candidate deck, the raw net pilots the field) and Q4.

    python -I evals/2026-11-11/sidepilot.py --cand decks/real/584/01_Slowking.txt ... --field A.txt B.txt \
        --cand-pilot "search:CKPT,mode=is,sims=128,leaves=8,batch=1024" --field-pilot net --units 16 --tag s128 --out X.jsonl

Pilots: "net" (raw policy of --ckpt, Gumbel sampling at T=1 like arena.py), "net:<other ckpt>", "search:<spec>"
(CKPT -> --ckpt). One JSON line per (pilot tag, candidate, opponent): wins per unit/seat, plus for every candidate
decision: Seek Inspiration offers/uses, Rocket Feathers uses, Gemstone Mimicry offers/uses (text counters).
"""
import os, sys, json, argparse, time
ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
for p in ("deckbuild", "search", "train"):
    sys.path.insert(0, os.path.join(ROOT, "py", "python", p))
import player as P  # noqa: E402
import numpy as np  # noqa: E402
import torch  # noqa: E402
from arena import Arena  # noqa: E402
from envutil import ptcg_py  # noqa: E402

_orig_load = P.load_model


def _slim_load(path, env, device):
    """drop the optimizer / league snapshots that player.load_model would keep cached (RAM)."""
    m, ck = _orig_load(path, env, device)
    slim = {"update": ck.get("update"), "cfg": ck.get("cfg")}
    P._MODELS[(os.path.abspath(path), str(device))] = (m, slim)
    return m, slim


P.load_model = _slim_load


def mix(*xs):
    h = 0x9E3779B97F4A7C15
    M = (1 << 64) - 1
    for x in xs:
        h = (h ^ (int(x) & M)) * 0xBF58476D1CE4E5B9 & M
        h ^= h >> 31
        h = h * 0x94D049BB133111EB & M
        h ^= h >> 29
    return h >> 33


class NetSide:
    def __init__(self, arena, ckpt=None):
        if ckpt is None or os.path.abspath(ckpt) == os.path.abspath(arena.ckpt):
            self.f = arena._net_act
        else:
            self.a2 = Arena.__new__(Arena)
            self.a2.__dict__.update(arena.__dict__)
            from arena import load_net
            self.a2.model, _ = load_net(ckpt, arena.env, arena.device)
            self.f = self.a2._net_act

    def act(self, env, obs, rows):
        return self.f(obs, rows)


def make_side(spec, arena, dev):
    if spec == "net":
        return NetSide(arena)
    if spec.startswith("net:"):
        return NetSide(arena, os.path.join(ROOT, spec[4:]))
    return P.make_player(spec.replace("CKPT", arena.ckpt), arena.env, dev)


KEYS = [("seek_off", "Seek Inspiration", 1), ("rf", "Rocket Feathers", 0), ("mim_off", "Gemstone Mimicry", 1)]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--ckpt", default="py/python/train/runs/vast_next/latest.pt")
    ap.add_argument("--cand", nargs="+", required=True)
    ap.add_argument("--field", nargs="+", required=True)
    ap.add_argument("--cand-pilot", default="net")
    ap.add_argument("--field-pilot", default="net")
    ap.add_argument("--units", type=int, default=16)
    ap.add_argument("--unit0", type=int, default=0)
    ap.add_argument("--envs", type=int, default=128)
    ap.add_argument("--seed", type=int, default=20261111)
    ap.add_argument("--tag", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--texts", action="store_true", help="count Seek Inspiration / Rocket Feathers / Mimicry on candidate decisions")
    a = ap.parse_args()
    os.chdir(ROOT)
    dev = torch.device("cuda" if torch.cuda.is_available() else "cpu")
    pool = "data/real_cards.json"
    paths = a.cand + [f for f in a.field if f not in a.cand]
    dt = ptcg_py.DeckTools(pool)
    decks = [sorted(dt.load(p)) for p in paths]
    arena = Arena(pool, a.ckpt, paths[0], n_envs=a.envs, seed=a.seed, max_batch=1024)
    arena.set_decks(decks)
    env = arena.env
    cand_p = make_side(a.cand_pilot, arena, dev)
    field_p = cand_p if a.field_pilot == a.cand_pilot else make_side(a.field_pilot, arena, dev)
    idx = {p: i for i, p in enumerate(paths)}
    for c in a.cand:
        ci = idx[c]
        matches, meta = [], []
        for f in a.field:
            fi = idx[f]
            for u in range(a.unit0, a.unit0 + a.units):
                s = mix(a.seed, u)
                for cs in (0, 1):
                    matches.append((len(matches), ci if cs == 0 else fi, fi if cs == 0 else ci, s))
                    meta.append((f, u, cs))
        cseat = np.array([m[2] for m in meta])
        ptcg_py.schedule(env, matches, restart=True)
        res = np.full(len(matches), -1, np.int8)
        cnt = {k: np.zeros(len(matches), np.int32) for k in ("seek_off", "seek", "rf", "mim_off", "mim", "dec")}
        t0 = time.perf_counter()
        left = len(matches)
        mids = np.asarray(ptcg_py.match_ids(env))
        while left > 0:
            obs = env.observe()
            act = np.zeros(env.n_envs, np.int64)
            rows = np.nonzero(mids >= 0)[0]
            if len(rows):
                is_c = obs["seat"][rows] == cseat[mids[rows]]
                rc, rf = rows[is_c], rows[~is_c]
                if len(rc):
                    act[rc] = cand_p.act(env, obs, rc)
                if len(rf):
                    act[rf] = field_p.act(env, obs, rf)
                if a.texts:
                    for i in rc:
                        m = mids[i]
                        cnt["dec"][m] += 1
                        desc = env.describe_actions(int(i))
                        ch = desc[act[i]] if act[i] < len(desc) else ""
                        if any("Seek Inspiration" in d for d in desc):
                            cnt["seek_off"][m] += 1
                        if "attacks with Seek Inspiration" in ch:
                            cnt["seek"][m] += 1
                        if "attacks with Rocket Feathers" in ch:
                            cnt["rf"][m] += 1
                        if any("Gemstone Mimicry" in d for d in desc):
                            cnt["mim_off"][m] += 1
                        if "attacks with Gemstone Mimicry" in ch:
                            cnt["mim"][m] += 1
            out = env.step(act)
            for i in np.nonzero(out["done"] & (mids >= 0))[0]:
                k = mids[i]
                if res[k] < 0:
                    res[k] = out["winner"][i]
                    left -= 1
            mids = np.asarray(ptcg_py.match_ids(env))
            if not (mids >= 0).any() and ptcg_py.pending(env) == 0 and left > 0:
                res[res < 0] = 2
                left = 0
        ptcg_py.unschedule(env)
        dt_ = time.perf_counter() - t0
        score = np.where(res == 2, 0.5, (res == cseat).astype(float))
        with open(a.out, "a") as fo:
            for f in a.field:
                sel = [k for k, m in enumerate(meta) if m[0] == f]
                r = dict(tag=a.tag, ckpt=a.ckpt, cand=c, opp=f, cand_pilot=a.cand_pilot, field_pilot=a.field_pilot,
                         units=[meta[k][1] for k in sel], cseat=[meta[k][2] for k in sel],
                         score=[float(score[k]) for k in sel])
                if a.texts:
                    r.update({k: [int(v[q]) for q in sel] for k, v in cnt.items()})
                fo.write(json.dumps(r) + "\n")
        print(f"{a.tag} {os.path.basename(c)}: {100 * score.mean():.1f}% over {len(matches)} games in {dt_:.0f}s"
              + (f"  seek/game {cnt['seek'].sum() / len(matches):.2f} (offered {cnt['seek_off'].sum() / len(matches):.2f})" if a.texts else ""),
              flush=True)


if __name__ == "__main__":
    main()
