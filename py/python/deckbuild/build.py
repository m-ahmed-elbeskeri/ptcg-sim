"""Deck builder: constructs decks from the whole searchable card pool with the trained network as the pilot.

    python -I py/python/deckbuild/build.py --config py/python/deckbuild/configs/smoke.json
    python -I py/python/deckbuild/build.py --config ... --fresh            # ignore an existing checkpoint
    python -I py/python/deckbuild/build.py --config ... --set gens=50 arena.n_envs=1024
    python -I py/python/deckbuild/build.py --config ... --final-only        # skip search, redo final eval/report

Outer loop (one generation):
  1. every island proposes children from its MAP-Elites archive (Rust mutation / crossover / repair over the
     whole searchable pool, mutations biased by the surrogate's per-card values), oversampled and screened by
     the DeepFM matchup surrogate with UCB (mean + beta * ensemble std, + optional novelty bonus for an empty cell);
  2. racing (successive halving, per island): every child plays every field deck in both seats on paired seeds,
     the better half of each island gets twice the games, ...; results are cached per (deck, opponent) and reused;
  3. survivors (and any child that opens an empty cell) enter the island archive (cell = primary attack type x
     energy-count bin x Pokemon-count bin, bins slide to the quantiles of all decks seen);
  4. every `field.refresh_every` gens the field is rebuilt = tournament meta sample (fixed) + strongest elites,
     re-weighted to the Nash equilibrium (or PFSP) of its own matchup matrix; archives are re-scored against it;
  5. every `islands.migrate_every` gens each island's best deck migrates to the next island of the ring
     (human and scratch islands alternate, so migrants cross types).
Final: top decks + every island's seeds are re-played vs the frozen field on FRESH seeds (no winner's curse),
with 95% intervals; the top few are re-checked with play-time ISMCTS; report + deck lists in `out`.
"""
import os, sys  # noqa: E401
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import argparse  # noqa: E402
import glob  # noqa: E402
import hashlib  # noqa: E402
import json  # noqa: E402
import math  # noqa: E402
import pickle  # noqa: E402
import random  # noqa: E402
import re  # noqa: E402
import time  # noqa: E402
from collections import Counter, defaultdict  # noqa: E402

from arena import Arena, ptcg_py  # noqa: E402  (sets up sys.path / torch)
import numpy as np  # noqa: E402

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
MAIN_ROOT = os.path.abspath(os.path.join(ROOT, "..", "..", ".."))  # .claude/worktrees/<name> -> main checkout
_M64 = (1 << 64) - 1


def mix(*xs):
    h = 0x9E3779B97F4A7C15
    for x in xs:
        h = (h ^ (int(x) & _M64)) * 0xBF58476D1CE4E5B9 & _M64
        h ^= h >> 31
        h = h * 0x94D049BB133111EB & _M64
        h ^= h >> 29
    return h >> 1


def resolve(p, must=True):
    """Relative paths resolve against this checkout, then the main checkout (generated data lives there)."""
    if os.path.isabs(p):
        return p
    a = os.path.join(ROOT, p)
    if glob.glob(a, recursive=True) or not must:
        return a
    b = os.path.join(MAIN_ROOT, p)
    return b if glob.glob(b, recursive=True) else a


def deck_key(cards):
    return hashlib.blake2b(np.asarray(sorted(cards), np.uint16).tobytes(), digest_size=8).hexdigest()


DEFAULT = {
    "name": "smoke",
    "pool": "data/real_cards.json",
    "ckpt": "py/python/train/runs/long/best.pt",
    "human_decks": "decks/real/**/*.txt",
    "exclude": [],  # archetypes (fnmatch on the file stem after "NN_") left out of the seeds and the meta field
    "out": "decks/built/{name}",
    "seed": 1,
    "gens": 1000,
    "budget_minutes": 20,
    "arena": {"n_envs": 384, "threads": 0, "max_batch": 512, "adjudicate_turn": 0, "greedy": False, "temp": 1.0},
    "islands": {"human": 2, "scratch": 2, "seeds_per_island": 3, "init_pop": 8, "migrate_every": 4, "scratch_seeded_frac": 0.6},
    "batch": 8,
    "oversample": 6,
    "explore": 0.25,
    "beta": 1.0,
    "novelty": 0.0,
    "crossover": 0.3,
    "race": {"rounds": 3, "units": 1, "keep": 2},
    "objective": {"lam": 0.5},
    "archive": {"bins": 3, "rebin_every": 3},
    "field": {"meta": 6, "elites": 3, "weighting": "nash", "prior_mix": 0.5, "refresh_every": 3, "nash_units": 2, "pfsp_pow": 1.0, "rescore_units": 2},
    "surrogate": {"members": 4, "epochs": 2},
    "final": {"top": 4, "units": 16, "seed_base": 777},
    "verify": {"top": 1, "units": 2, "pilot": "search:CKPT,mode=is,sims=16,leaves=4,batch=256"},
    "cotrain": {"enabled": False, "dir": "decks/built/cotrain", "top": 8, "novel_only": False, "keep": 64},
    "log_every": 30,
}


def merge(a, b):
    out = dict(a)
    for k, v in b.items():
        out[k] = merge(a[k], v) if isinstance(v, dict) and isinstance(a.get(k), dict) else v
    return out


def set_path(cfg, dotted, val):
    ks = dotted.split(".")
    d = cfg
    for k in ks[:-1]:
        d = d.setdefault(k, {})
    try:
        val = json.loads(val)
    except Exception:
        pass
    d[ks[-1]] = val


# ---------------------------------------------------------------------------------------------- results book
class Book:
    """Cached results per ordered (deck, opponent): points of deck and games, both seats, paired seeds:
    the k-th unit of deck vs opp is 2 games (each seat) on seed mix(base, opp, k), the same for every deck."""

    def __init__(self, seed_base):
        self.base = seed_base
        self.pts = defaultdict(float)
        self.games = defaultdict(int)
        self.units = defaultdict(int)

    def rate(self, a, b):
        """(smoothed win rate of a vs b, games) using both orderings."""
        if a == b:
            return 0.5, 0
        p = self.pts[(a, b)] + (self.games[(b, a)] - self.pts[(b, a)])
        n = self.games[(a, b)] + self.games[(b, a)]
        return (p + 1.0) / (n + 2.0), n

    def ensure(self, arena, reg, pairs, log=None, label=""):
        """pairs: [(a, b, units)] -> play what is missing so every (a, b) has >= units units."""
        keys, idx, decks = [], {}, []
        matches, meta = [], []
        for a, b, u in pairs:
            if a == b:
                continue
            have = self.units[(a, b)]
            for k in (a, b):
                if k not in idx:
                    idx[k] = len(decks)
                    decks.append(reg[k]["cards"])
                    keys.append(k)
            for j in range(have, u):
                s = mix(self.base, int(b, 16), j)
                matches.append((idx[a], idx[b], s))
                meta.append((a, b, 0))
                matches.append((idx[b], idx[a], s))
                meta.append((a, b, 1))
            if u > have:
                self.units[(a, b)] = u
        if not matches:
            return 0
        w = arena.run(decks, matches, log_every=log or 0, label=label)
        for (a, b, seat), win in zip(meta, w):
            self.games[(a, b)] += 1
            self.pts[(a, b)] += 0.5 if win == 2 else float(win == seat)
        return len(matches)


def field_eval(book, key, field, lam):
    """-> dict(score, mean, se, rates[(opp, p, n)])"""
    w = np.asarray([f["w"] for f in field], np.float64)
    w = w / w.sum()
    ps, ns = [], []
    for f in field:
        p, n = book.rate(key, f["key"])
        ps.append(p)
        ns.append(n)
    ps = np.asarray(ps)
    ns = np.asarray(ns, np.float64)
    mean = float((w * ps).sum())
    std = float(np.sqrt((w * (ps - mean) ** 2).sum()))
    var = np.where(ns > 0, ps * (1 - ps) / np.maximum(ns, 1), 0.25)
    se = float(np.sqrt((w * w * var).sum()))
    return {"score": mean - lam * std, "mean": mean, "std": std, "se": se, "games": int(ns.sum()),
            "rates": [(f["key"], float(p), int(n)) for f, p, n in zip(field, ps, ns)]}


# ---------------------------------------------------------------------------------------------- archive
class Archive:
    """MAP-Elites archive of one island: cell -> deck key."""

    def __init__(self, bins):
        self.bins = bins
        self.e_bounds = [6 + k * 12 / bins for k in range(1, bins)]
        self.p_bounds = [8 + k * 14 / bins for k in range(1, bins)]
        self.cells = {}

    @staticmethod
    def _bin(x, bounds):
        return sum(1 for b in bounds if x >= b)

    def cell(self, desc):
        return (int(desc["primary_type"]), self._bin(desc["energy"], self.e_bounds), self._bin(desc["pokemon"], self.p_bounds))

    def insert(self, key, desc, score_of, only_empty=False):
        c = self.cell(desc)
        cur = self.cells.get(c)
        if cur is None:
            self.cells[c] = key
            return True
        if only_empty or cur == key:
            return False
        if score_of(key) > score_of(cur):
            self.cells[c] = key
            return True
        return False

    def rebin(self, e_bounds, p_bounds, descs, score_of):
        self.e_bounds, self.p_bounds = list(e_bounds), list(p_bounds)
        old = list(self.cells.values())
        self.cells = {}
        for k in old:
            self.insert(k, descs[k], score_of)

    def keys(self):
        return list(self.cells.values())


# ---------------------------------------------------------------------------------------------- builder
class Builder:
    def __init__(self, cfg, fresh=False):
        self.cfg = cfg
        self.out = resolve(cfg["out"].format(name=cfg["name"]), must=False)
        os.makedirs(self.out, exist_ok=True)
        self.logf = open(os.path.join(self.out, "log.txt"), "a", encoding="utf-8")
        self.pool_path = resolve(cfg["pool"])
        self.ckpt = resolve(cfg["ckpt"])
        self.dt = ptcg_py.DeckTools(self.pool_path)
        self.searchable = self.dt.searchable()
        self.n_cards = self.dt.n_cards
        self.human_paths = sorted(glob.glob(resolve(cfg["human_decks"]), recursive=True))
        if cfg.get("exclude"):  # e.g. archetypes the meta check found the pilot misjudges
            import fnmatch

            def _arch(p):
                m = re.match(r"\d+_(.*)\.txt$", os.path.basename(p))
                return m.group(1) if m else os.path.basename(p)
            n0 = len(self.human_paths)
            self.human_paths = [p for p in self.human_paths if not any(fnmatch.fnmatchcase(_arch(p), x) for x in cfg["exclude"])]
            print(f"exclude {cfg['exclude']}: {n0 - len(self.human_paths)} of {n0} tournament decks left out", flush=True)
        if not self.human_paths:
            raise SystemExit(f"no tournament decks under {cfg['human_decks']}")
        ac = cfg["arena"]
        self.arena = Arena(self.pool_path, self.ckpt, self.human_paths[0], n_envs=ac["n_envs"], threads=ac["threads"],
                           seed=cfg["seed"], max_batch=ac["max_batch"], greedy=ac["greedy"],
                           adjudicate_turn=ac["adjudicate_turn"], temp=ac.get("temp", 1.0))
        self.lam = cfg["objective"]["lam"]
        self.state_path = os.path.join(self.out, "state.pkl")
        if not fresh and os.path.exists(self.state_path):
            with open(self.state_path, "rb") as f:
                st = pickle.load(f)
            self.__dict__.update(st)
            self.rng = random.Random()
            self.rng.setstate(st["rng_state"])
            self.log(f"resumed {self.state_path}: gen {self.gen}, {len(self.reg)} decks, {self.total_games} games")
            self._rebuild_surrogate()
        else:
            self._init_state()

    # ------------------------------------------------------------------ utils
    def log(self, msg):
        line = f"[{time.strftime('%H:%M:%S')}] {msg}"
        print(line, flush=True)
        self.logf.write(line + "\n")
        self.logf.flush()

    def add_deck(self, cards, origin, island, parents=(), human_frac=None, name=None, gen=None):
        cards = sorted(int(c) for c in cards)
        k = deck_key(cards)
        if k in self.reg:
            return k
        err = self.dt.validate(cards)
        if err is not None:
            raise RuntimeError(f"illegal deck generated: {err}")
        if human_frac is None:
            human_frac = float(np.mean([self.reg[p]["human_frac"] for p in parents])) if parents else (1.0 if origin in ("human", "meta") else 0.0)
        d = self.dt.descriptors(cards)
        self.reg[k] = {"key": k, "cards": cards, "origin": origin, "island": island, "parents": list(parents),
                       "human_frac": human_frac, "name": name or d["archetype"], "gen": self.gen if gen is None else gen,
                       "desc": d, "migrations": []}
        self.descs_seen.append((d["energy"], d["pokemon"]))
        return k

    def score(self, k):
        return field_eval(self.book, k, self.field, self.lam)["score"]

    def counts(self, k):
        c = self.reg[k].get("_counts")
        if c is None:
            c = self.dt.counts(self.reg[k]["cards"])
            self.reg[k]["_counts"] = c
        return c

    # ------------------------------------------------------------------ init
    def _human_pool(self):
        """Tournament lists grouped by archetype (file stem without the placing): archetype -> [(tourn, place, path)]."""
        groups = defaultdict(list)
        for p in self.human_paths:
            stem = os.path.splitext(os.path.basename(p))[0]
            m = re.match(r"(\d+)_(.*)", stem)
            place, arch = (int(m.group(1)), m.group(2)) if m else (99, stem)
            t = os.path.basename(os.path.dirname(p))
            tn = int(t) if t.isdigit() else 0
            groups[arch].append((tn, place, p))
        return groups

    def _init_state(self):
        cfg = self.cfg
        self.rng = random.Random(cfg["seed"])
        self.gen = 0
        self.reg = {}
        self.descs_seen = []
        self.book = Book(mix(cfg["seed"], 0xB00C))
        self.total_games = 0
        self.sur_obs = []
        self.history = []
        self.t_search = 0.0
        groups = self._human_pool()
        order = sorted(groups, key=lambda a: (-len(groups[a]), a))
        total = sum(len(v) for v in groups.values())
        fc = cfg["field"]
        self.meta_keys = []
        self.field = []
        for arch in order[:fc["meta"]]:
            tn, place, p = sorted(groups[arch], key=lambda x: (-x[0], x[1]))[0]  # newest tournament, best placing
            k = self.add_deck(self.dt.load(p), "meta", -1, name=f"{arch} ({os.path.basename(os.path.dirname(p))}/{place:02d})")
            share = len(groups[arch]) / total
            self.field.append({"key": k, "w": share, "prior": share, "fixed": True})
            self.meta_keys.append(k)
        ic = cfg["islands"]
        kinds = []
        for i in range(max(ic["human"], ic["scratch"])):
            if i < ic["human"]:
                kinds.append("human")
            if i < ic["scratch"]:
                kinds.append("scratch")
        self.islands = []
        # human seeds: the most played archetypes, round-robin over islands, a different list than the field's
        n_seed = ic["human"] * ic["seeds_per_island"]
        seed_lists = []
        for arch in order:
            if len(seed_lists) >= n_seed:
                break
            lst = sorted(groups[arch], key=lambda x: (-x[0], x[1]))
            pick = lst[1] if len(lst) > 1 else lst[0]
            seed_lists.append((arch, pick))
        hi = 0
        pokes = [i for i in range(self.n_cards) if self.searchable[i] and self.dt.card_info(i)["pokemon"] and self.dt.card_info(i)["n_attacks"] > 0]
        for ii, kind in enumerate(kinds):
            isl = {"id": ii, "kind": kind, "arch": Archive(cfg["archive"]["bins"]), "seeds": [], "init": []}
            if kind == "human":
                mine = seed_lists[hi::ic["human"]]
                hi += 1
                for arch, (tn, place, p) in mine:
                    k = self.add_deck(self.dt.load(p), "human", ii, name=f"{arch} ({tn}/{place:02d})")
                    isl["seeds"].append(k)
                isl["init"] = list(isl["seeds"])
                g = 0
                while len(isl["init"]) < ic["init_pop"] and isl["seeds"]:
                    par = isl["seeds"][g % len(isl["seeds"])]
                    g += 1
                    kid = self.dt.mutate(self.reg[par]["cards"], mix(cfg["seed"], ii, g))
                    k = self.add_deck(kid, "human", ii, parents=[par])
                    if k not in isl["init"]:
                        isl["init"].append(k)
            else:
                g = 0
                while len(isl["init"]) < ic["init_pop"] and g < 50 * ic["init_pop"]:
                    g += 1
                    s = mix(cfg["seed"], ii, 1000 + g)
                    if self.rng.random() < ic["scratch_seeded_frac"]:
                        cards = self.dt.seeded_deck(self.rng.choice(pokes), s, support=self.rng.choice([0, 1, 1, 2]))
                    else:
                        cards = self.dt.random_deck(s)
                    if cards is None:
                        continue
                    k = self.add_deck(cards, "scratch", ii, human_frac=0.0)
                    isl["seeds"].append(k)
                    isl["init"].append(k)
            self.islands.append(isl)
        self.sur = ptcg_py.Surrogate(self.n_cards, cfg["surrogate"]["members"], cfg["seed"])
        self.log(f"init: {len(self.field)} meta field decks, islands {[i['kind'] for i in self.islands]}, "
                 f"{sum(len(i['init']) for i in self.islands)} initial decks, pool {self.n_cards} cards ({sum(self.searchable)} searchable)")
        for f in self.field:
            self.log(f"  field  w={f['w']:.3f}  {self.reg[f['key']]['name']}")

    def _rebuild_surrogate(self):
        self.sur = ptcg_py.Surrogate(self.n_cards, self.cfg["surrogate"]["members"], self.cfg["seed"])
        for a, b, r, n in self.sur_obs[-40000:]:
            self.sur.add(self.counts(a), [self.counts(b)], [r], n)
        if self.sur.n_data:
            self.sur.train(self.cfg["surrogate"]["epochs"] + 1)

    def save(self):
        st = {k: v for k, v in self.__dict__.items() if k not in ("cfg", "out", "logf", "pool_path", "ckpt", "dt", "searchable", "n_cards",
                                                                  "human_paths", "arena", "lam", "state_path", "rng", "sur")}
        st["rng_state"] = self.rng.getstate()
        tmp = self.state_path + ".tmp"
        with open(tmp, "wb") as f:
            pickle.dump(st, f)
        os.replace(tmp, self.state_path)

    # ------------------------------------------------------------------ evaluation
    def play(self, pairs, label=""):
        n = self.book.ensure(self.arena, self.reg, pairs, log=self.cfg["log_every"], label=label)
        self.total_games += n
        return n

    def race(self, groups):
        """Successive halving within each group (island) vs the current field. Returns surviving keys per group."""
        rc = self.cfg["race"]
        alive = [list(g) for g in groups]
        u = rc["units"]
        fkeys = [f["key"] for f in self.field]
        for r in range(rc["rounds"]):
            pairs = [(c, fk, u) for g in alive for c in g for fk in fkeys]
            self.play(pairs, label=f"race r{r}")
            if r + 1 == rc["rounds"]:
                break
            nxt = []
            for g in alive:
                g = sorted(g, key=self.score, reverse=True)
                nxt.append(g[:max(rc["keep"], (len(g) + 1) // 2)])
            alive = nxt
            u += rc["units"] * 2 ** (r + 1)
        return alive

    def learn(self, keys):
        for k in keys:
            ck = self.counts(k)
            for f in self.field:
                if f["key"] == k:
                    continue
                p, n = self.book.rate(k, f["key"])
                if n:
                    self.sur.add(ck, [self.counts(f["key"])], [p], n)
                    self.sur_obs.append((k, f["key"], p, n))
        self.sur_obs = self.sur_obs[-60000:]
        self.sur.train(self.cfg["surrogate"]["epochs"])

    # ------------------------------------------------------------------ field
    def refresh_field(self):
        fc = self.cfg["field"]
        meta = [f for f in self.field if f["fixed"]]
        allk = {k for isl in self.islands for k in isl["arch"].keys()}
        ranked = sorted(allk, key=self.score, reverse=True)
        elites = []
        for k in ranked:
            if k in self.meta_keys:
                continue
            elites.append(k)
            if len(elites) >= fc["elites"]:
                break
        avg = float(np.mean([f["prior"] for f in meta]))
        field = meta + [{"key": k, "w": avg, "prior": avg, "fixed": False} for k in elites]
        # matchup matrix of the field itself
        keys = [f["key"] for f in field]
        pairs = [(a, b, fc["nash_units"]) for i, a in enumerate(keys) for b in keys[i + 1:]]
        self.play(pairs, label="field matrix")
        n = len(keys)
        m = [[self.book.rate(keys[i], keys[j])[0] if i != j else 0.5 for j in range(n)] for i in range(n)]
        prior = np.asarray([f["prior"] for f in field])
        prior = prior / prior.sum()
        if fc["weighting"] == "nash":
            eq = np.asarray(ptcg_py.nash(m, 4000))
            w = fc["prior_mix"] * prior + (1 - fc["prior_mix"]) * eq + 1e-3
        elif fc["weighting"] == "pfsp":
            best = ranked[0] if ranked else keys[0]
            hard = np.asarray([1.0 - self.book.rate(best, k)[0] if k != best else 0.5 for k in keys])
            w = prior * np.power(np.clip(hard, 1e-3, 1), fc["pfsp_pow"]) + 1e-3
        else:
            w = prior + 1e-3
        for f, x in zip(field, w):
            f["w"] = float(x)
        self.field = field
        # re-score every archive elite vs the new field
        pairs = [(k, fk, fc["rescore_units"]) for k in allk for fk in keys]
        self.play(pairs, label="rescore")
        self.log("field: " + ", ".join(f"{self.reg[f['key']]['name'][:28]}={f['w']:.2f}" for f in field))

    def rebin(self):
        if len(self.descs_seen) < 12:
            return
        bins = self.cfg["archive"]["bins"]
        e = np.asarray([x[0] for x in self.descs_seen], np.float64)
        p = np.asarray([x[1] for x in self.descs_seen], np.float64)
        eb = [float(np.quantile(e, k / bins)) for k in range(1, bins)]
        pb = [float(np.quantile(p, k / bins)) for k in range(1, bins)]
        descs = {k: v["desc"] for k, v in self.reg.items()}
        for isl in self.islands:
            isl["arch"].rebin(eb, pb, descs, self.score)

    # ------------------------------------------------------------------ proposals
    def propose(self, isl, n):
        cfg = self.cfg
        parents = sorted(isl["arch"].keys(), key=self.score, reverse=True)
        if not parents:
            parents = list(isl["seeds"])
        fkeys = [f["key"] for f in self.field]
        fc = [self.counts(k) for k in fkeys]
        w = [f["w"] for f in self.field]
        values = None
        if self.sur.trained:
            v = np.asarray(self.sur.card_values(self.counts(parents[0]), fc, w, self.lam), np.float32)
            v[~np.asarray(self.searchable)] = -1.0
            values = (v / max(float(v.std()), 1e-4)).tolist()
        want = n * max(1, cfg["oversample"]) if self.sur.trained else n
        kids, seen = [], set()
        guard = 0
        while len(kids) < want and guard < want * 20:
            guard += 1
            a = parents[min(self.rng.randrange(len(parents)), self.rng.randrange(len(parents)))]
            s = self.rng.getrandbits(62)
            if self.rng.random() < cfg["crossover"] and len(parents) > 1:
                b = self.rng.choice(parents)
                c = self.dt.crossover(self.reg[a]["cards"], self.reg[b]["cards"], s)
                c = self.dt.mutate(c, s + 1, values, 1.0)
                par = [a, b] if a != b else [a]
            else:
                c = self.dt.mutate(self.reg[a]["cards"], s, values, 1.0)
                par = [a]
            k = deck_key(c)
            if k in self.reg or k in seen:
                continue
            seen.add(k)
            kids.append((c, par))
        if not kids:
            return [], []
        pred = [float("nan")] * len(kids)
        if self.sur.trained and len(kids) > n:
            pr = self.sur.predict([self.dt.counts(c) for c, _ in kids], fc, w, self.lam)
            ucb = []
            for (c, _), (m, s) in zip(kids, pr):
                bonus = 0.0
                if cfg["novelty"] > 0 and isl["arch"].cell(self.dt.descriptors(c)) not in isl["arch"].cells:
                    bonus = cfg["novelty"]
                ucb.append(m + cfg["beta"] * s + bonus)
            order = list(np.argsort(-np.asarray(ucb)))
            n_greedy = int(round(n * (1 - cfg["explore"])))
            chosen = order[:n_greedy]
            rest = order[n_greedy:]
            self.rng.shuffle(rest)
            chosen += rest[:n - len(chosen)]
            kids = [kids[i] for i in chosen]
            pred = [pr[i][0] for i in chosen]
        keys = [self.add_deck(c, isl["kind"], isl["id"], parents=par) for c, par in kids]
        return keys, pred

    def migrate(self):
        n = len(self.islands)
        if n < 2:
            return
        best = []
        for isl in self.islands:
            ks = isl["arch"].keys()
            best.append(max(ks, key=self.score) if ks else None)
        for i, k in enumerate(best):
            if k is None:
                continue
            dst = self.islands[(i + 1) % n]
            if dst["arch"].insert(k, self.reg[k]["desc"], self.score):
                self.reg[k]["migrations"].append((self.gen, i, dst["id"]))
                self.log(f"  migrate {self.reg[k]['name'][:40]} island {i} -> {dst['id']}")

    # ------------------------------------------------------------------ main loop
    def insert_results(self, isl, cands, survivors):
        added = 0
        for k in cands:
            if isl["arch"].insert(k, self.reg[k]["desc"], self.score, only_empty=k not in survivors):
                added += 1
        return added

    def run(self):
        cfg = self.cfg
        budget = cfg["budget_minutes"] * 60
        t_start = time.perf_counter() - self.t_search
        if self.gen == 0:
            t0 = time.perf_counter()
            surv = self.race([isl["init"] for isl in self.islands])
            for isl, s in zip(self.islands, surv):
                a = self.insert_results(isl, isl["init"], set(s))
                self.log(f"  island {isl['id']} ({isl['kind']}): {a} initial elites")
            self.learn([k for isl in self.islands for k in isl["init"]])
            self.rebin()
            self.refresh_field()
            self.t_search = time.perf_counter() - t_start
            self._gen_log(t0, [], [])
            self.gen = 1
            self.save()
        while self.gen <= cfg["gens"] and time.perf_counter() - t_start < budget:
            t0 = time.perf_counter()
            groups, preds = [], []
            for isl in self.islands:
                n = cfg["batch"] if isl["kind"] == "human" else cfg.get("batch_scratch") or cfg["batch"]
                ks, pr = self.propose(isl, n)
                groups.append(ks)
                preds.append(pr)
            surv = self.race(groups)
            for isl, g, s in zip(self.islands, groups, surv):
                self.insert_results(isl, g, set(s))
            allc = [k for g in groups for k in g]
            pr = [p for ps in preds for p in ps]
            self.learn(allc)
            if self.gen % cfg["archive"]["rebin_every"] == 0:
                self.rebin()
            if self.gen % cfg["islands"]["migrate_every"] == 0:
                self.migrate()
            if self.gen % cfg["field"]["refresh_every"] == 0:
                self.refresh_field()
            self.t_search = time.perf_counter() - t_start
            self._gen_log(t0, allc, pr)
            self.gen += 1
            self.save()
        self.log(f"search done: {self.gen - 1} gens, {self.total_games} games, {len(self.reg)} decks, {self.t_search / 60:.1f} min")

    def _gen_log(self, t0, cands, preds):
        def spearman(a, b):
            a, b = np.asarray(a), np.asarray(b)
            ok = ~np.isnan(a)
            if ok.sum() < 4:
                return float("nan")
            ra = np.argsort(np.argsort(a[ok]))
            rb = np.argsort(np.argsort(b[ok]))
            return float(np.corrcoef(ra, rb)[0, 1])

        rc = spearman(preds, [self.score(k) for k in cands]) if cands else float("nan")
        parts = []
        rows = []
        for isl in self.islands:
            ks = isl["arch"].keys()
            if not ks:
                parts.append(f"{isl['kind'][0]}{isl['id']}: -")
                continue
            b = max(ks, key=self.score)
            e = field_eval(self.book, b, self.field, self.lam)
            parts.append(f"{isl['kind'][0]}{isl['id']}: {len(ks)} cells best {e['score']:.3f} ({e['mean']:.3f})")
            rows.append({"island": isl["id"], "kind": isl["kind"], "cells": len(ks), "best": e["score"], "best_mean": e["mean"], "best_key": b})
        dt = time.perf_counter() - t0
        g_s = self.arena.games / max(self.arena.seconds, 1e-9)
        self.log(f"gen {self.gen:>3}  {' | '.join(parts)}  surr rank-corr {rc:+.2f} (n={self.sur.n_data})  "
                 f"games {self.total_games}  {g_s:.0f} g/s  {dt:.0f}s  [{self.t_search / 60:.1f} min]")
        self.history.append({"gen": self.gen, "islands": rows, "surrogate_rank_corr": rc, "games": self.total_games, "t": self.t_search})

    # ------------------------------------------------------------------ final
    def ancestors(self, k):
        out, stack, seen = [], [k], set()
        while stack:
            x = stack.pop()
            if x in seen:
                continue
            seen.add(x)
            ps = self.reg[x]["parents"]
            if not ps:
                out.append(x)
            stack.extend(ps)
        return out

    def final(self):
        cfg = self.cfg
        fc = cfg["final"]
        fbook = Book(mix(cfg["seed"], fc["seed_base"]))
        field = [dict(f) for f in self.field]
        fkeys = [f["key"] for f in field]
        allk = sorted({k for isl in self.islands for k in isl["arch"].keys()}, key=self.score, reverse=True)
        top = allk[:fc["top"]]
        for isl in self.islands:  # best of every island
            ks = isl["arch"].keys()
            if ks:
                b = max(ks, key=self.score)
                if b not in top:
                    top.append(b)
        seeds = [k for isl in self.islands if isl["kind"] == "human" for k in isl["seeds"]]
        cands = list(dict.fromkeys(top + seeds))
        self.log(f"final: {len(cands)} decks ({len(top)} built, {len(seeds)} human seeds) vs {len(field)} field decks, "
                 f"{fc['units']} units (x2 games) per opponent on fresh seeds")
        n = fbook.ensure(self.arena, self.reg, [(c, fk, fc["units"]) for c in cands for fk in fkeys], log=cfg["log_every"], label="final")
        self.total_games += n
        res = {k: field_eval(fbook, k, field, self.lam) for k in cands}
        # the same games scored vs the tournament meta only (archetype-share weights): no built deck in the field
        meta_field = [dict(f, w=f["prior"]) for f in field if f["fixed"]]
        res_meta = {k: field_eval(fbook, k, meta_field, self.lam) for k in cands}
        ranked = sorted(cands, key=lambda k: res[k]["score"], reverse=True)
        # verification with play-time search
        vc = cfg["verify"]
        ver = {}
        if vc["top"] > 0 and vc["units"] > 0:
            vbook = Book(mix(cfg["seed"], fc["seed_base"], 0x5EA))
            built = [k for k in ranked if k not in seeds][:vc["top"]]
            best_seed = max(seeds, key=lambda k: res[k]["score"]) if seeds else None
            vks = built + ([best_seed] if best_seed else [])
            self.log(f"verify with {vc['pilot']}: {len(vks)} decks x {len(fkeys)} opponents x {vc['units']} units")
            t0 = time.perf_counter()
            pairs = [(c, fk, vc["units"]) for c in vks for fk in fkeys]
            # search pilot: run through the arena with the search player for both seats
            reg = self.reg
            keys, idx, decks, matches, meta = [], {}, [], [], []
            for a, b, u in pairs:
                if a == b:
                    continue
                for k in (a, b):
                    if k not in idx:
                        idx[k] = len(decks)
                        decks.append(reg[k]["cards"])
                for j in range(u):
                    s = mix(vbook.base, int(b, 16), j)
                    matches += [(idx[a], idx[b], s), (idx[b], idx[a], s)]
                    meta += [(a, b, 0), (a, b, 1)]
            w = self.arena.run(decks, matches, pilot=vc["pilot"], log_every=cfg["log_every"], label="verify")
            for (a, b, seat), win in zip(meta, w):
                vbook.games[(a, b)] += 1
                vbook.pts[(a, b)] += 0.5 if win == 2 else float(win == seat)
            for k in vks:
                ver[k] = field_eval(vbook, k, field, self.lam)
            self.log(f"verify done in {time.perf_counter() - t0:.0f}s")
        self.write_report(ranked, res, ver, field, seeds, res_meta)

    def write_report(self, ranked, res, ver, field, seeds, res_meta):
        cfg = self.cfg
        out = self.out
        for f in glob.glob(os.path.join(out, "[0-9][0-9]_*.txt")):
            os.remove(f)
        built = [k for k in ranked if k not in seeds]
        rows = []
        for rank, k in enumerate(ranked):
            r = self.reg[k]
            e = res[k]
            anc = self.ancestors(k)
            hum_anc = [a for a in anc if self.reg[a]["origin"] == "human"]
            lin = "human seed" if k in seeds else ("human" if r["human_frac"] >= 0.999 else "scratch" if r["human_frac"] <= 0.001 else f"mixed ({100 * r['human_frac']:.0f}% human)")
            row = {"rank": rank + 1, "key": k, "name": r["name"], "archetype": r["desc"]["archetype"], "island": r["island"],
                   "island_kind": self.islands[r["island"]]["kind"] if r["island"] >= 0 else "meta", "origin": lin,
                   "human_frac": r["human_frac"], "gen": r["gen"], "score": e["score"], "win": e["mean"], "ci95": 1.96 * e["se"],
                   "games": e["games"], "win_meta": res_meta[k]["mean"], "ci95_meta": 1.96 * res_meta[k]["se"], "per_opponent": [(self.reg[o]["name"], p, n) for o, p, n in e["rates"]],
                   "key_cards": r["desc"]["key_cards"], "descriptors": {x: r["desc"][x] for x in ("type_name", "energy", "pokemon", "trainers", "rule_box", "stage2")},
                   "human_ancestors": [self.reg[a]["name"] for a in hum_anc], "migrations": r["migrations"],
                   "is_seed": k in seeds}
            if k in ver:
                row["verify"] = {"win": ver[k]["mean"], "ci95": 1.96 * ver[k]["se"], "games": ver[k]["games"], "pilot": cfg["verify"]["pilot"]}
            rows.append(row)
        for i, k in enumerate(built):
            nm = re.sub(r"[^A-Za-z0-9]+", "_", self.reg[k]["desc"]["archetype"]).strip("_")[:40]
            with open(os.path.join(out, f"{i + 1:02d}_{nm}.txt"), "w", encoding="utf-8") as f:
                f.write(self.dt.to_text(self.reg[k]["cards"]))
        # best built deck vs its seeds (and vs the best seed overall)
        cmp = []
        if built:
            b = built[0]
            anc = [a for a in self.ancestors(b) if a in seeds]
            best_seed = max(seeds, key=lambda k: res[k]["score"]) if seeds else None
            for s, why in [(x, "ancestor seed") for x in anc] + ([(best_seed, "best seed overall")] if best_seed and best_seed not in anc else []):
                for fname, R in (("evolved field", res), ("meta only", res_meta)):
                    d = R[b]["mean"] - R[s]["mean"]
                    ci = 1.96 * math.sqrt(R[b]["se"] ** 2 + R[s]["se"] ** 2)
                    cmp.append({"seed": self.reg[s]["name"], "why": why, "field": fname, "built_win": R[b]["mean"], "seed_win": R[s]["mean"],
                                "diff": d, "ci95": ci, "significant": d - ci > 0})
        origin_counts = Counter(r["origin"].split(" ")[0] for r in rows if not r["is_seed"])
        summary = {"name": cfg["name"], "ckpt": self.ckpt, "ckpt_update": self.arena.ckpt_update, "gens": self.gen - 1,
                   "games": self.total_games, "search_minutes": self.t_search / 60, "decks_evaluated": len(self.reg),
                   "archive_cells": {isl["id"]: len(isl["arch"].cells) for isl in self.islands},
                   "field": [{"name": self.reg[f["key"]]["name"], "w": f["w"], "fixed": f["fixed"]} for f in field],
                   "best_vs_seeds": cmp, "built_origin_counts": dict(origin_counts), "ranked": rows, "history": self.history,
                   "objective": f"weighted mean - {self.lam} * weighted std over field matchups", "config": cfg}
        with open(os.path.join(out, "report.json"), "w", encoding="utf-8") as f:
            json.dump(summary, f, indent=1, default=str)
        L = [f"# Deck builder report: {cfg['name']}", "",
             f"- pilot: `{os.path.relpath(self.ckpt, ROOT) if self.ckpt.startswith(ROOT) else self.ckpt}` (update {self.arena.ckpt_update}), raw policy both seats for screening/final"
             + (f"; verification `{cfg['verify']['pilot']}`" if ver else ""),
             f"- search: {self.gen - 1} generations, {self.t_search / 60:.1f} min, {self.total_games:,} games, {len(self.reg)} decks evaluated",
             f"- archive cells per island: " + ", ".join(f"{isl['id']} ({isl['kind']}) {len(isl['arch'].cells)}" for isl in self.islands),
             f"- objective (search): {summary['objective']}; final numbers on fresh seeds, 95% intervals (normal approx. over the field weights)",
             "", "## Field (frozen for the final evaluation)", "", "| deck | weight | kind |", "|---|---|---|"]
        for f in field:
            L.append(f"| {self.reg[f['key']]['name']} | {f['w']:.3f} | {'meta' if f['fixed'] else 'elite'} |")
        L += ["", "## Ranking (final evaluation)", "", "| # | deck | origin | island | win vs field | 95% CI | win vs meta only | score | games | search-verified |", "|---|---|---|---|---|---|---|---|---|---|"]
        for r in rows:
            v = f"{100 * r['verify']['win']:.1f}% ±{100 * r['verify']['ci95']:.1f} (n={r['verify']['games']})" if "verify" in r else ""
            L.append(f"| {r['rank']} | {r['name'][:50]} | {r['origin']} | {r['island']} ({r['island_kind']}) | {100 * r['win']:.1f}% | ±{100 * r['ci95']:.1f} | {100 * r['win_meta']:.1f}% ±{100 * r['ci95_meta']:.1f} | {r['score']:.3f} | {r['games']} | {v} |")
        if cmp:
            L += ["", "## Best built deck vs its seed decks (same opponents, same seeds)", "", "| seed | why | field | built | seed | diff | 95% CI | significant |", "|---|---|---|---|---|---|---|---|"]
            for c in cmp:
                L.append(f"| {c['seed']} | {c['why']} | {c['field']} | {100 * c['built_win']:.1f}% | {100 * c['seed_win']:.1f}% | {100 * c['diff']:+.1f} | ±{100 * c['ci95']:.1f} | {'yes' if c['significant'] else 'no'} |")
        L += ["", f"Built decks by origin: {dict(origin_counts)}", ""]
        for r in rows[:min(len(rows), 6)]:
            if r["is_seed"]:
                continue
            L += [f"### {r['rank']}. {r['name']}  ({r['origin']}, island {r['island']})", "",
                  f"win {100 * r['win']:.1f}% ±{100 * r['ci95']:.1f}; {r['descriptors']}; human ancestors: {', '.join(r['human_ancestors'][:4]) or 'none'}", "",
                  "key cards: " + ", ".join(r["key_cards"]), "", "per opponent: " + ", ".join(f"{n[:24]} {100 * p:.0f}%" for n, p, _ in r["per_opponent"]), "",
                  "```", self.dt.to_text(self.reg[r["key"]]["cards"]).strip(), "```", ""]
        with open(os.path.join(out, "report.md"), "w", encoding="utf-8") as f:
            f.write("\n".join(L))
        self.log(f"report: {os.path.join(out, 'report.md')}")
        for c in cmp:
            self.log(f"  best vs {c['seed'][:40]} ({c['why']}, {c['field']}): {100 * c['built_win']:.1f}% vs {100 * c['seed_win']:.1f}%  diff {100 * c['diff']:+.1f} +-{100 * c['ci95']:.1f}")
        cc = cfg["cotrain"]
        if cc["enabled"]:
            self.export_cotrain(built, cc)

    def export_cotrain(self, built, cc):
        """Write the best / novel built decks where the PPO trainer's deck pool picks them up (env.extra_decks)."""
        d = resolve(cc["dir"], must=False)
        os.makedirs(d, exist_ok=True)
        ks = [k for k in built if not cc["novel_only"] or self.reg[k]["human_frac"] < 0.5][:cc["top"]]
        for i, k in enumerate(ks):
            nm = re.sub(r"[^A-Za-z0-9]+", "_", self.reg[k]["desc"]["archetype"]).strip("_")[:32]
            with open(os.path.join(d, f"{self.cfg['name']}_{i + 1:02d}_{nm}_{k[:6]}.txt"), "w", encoding="utf-8") as f:
                f.write(self.dt.to_text(self.reg[k]["cards"]))
        files = sorted(glob.glob(os.path.join(d, "*.txt")), key=os.path.getmtime)
        for f in files[:-cc["keep"]] if len(files) > cc["keep"] else []:
            os.remove(f)
        self.log(f"cotrain: wrote {len(ks)} decks to {d} ({min(len(files), cc['keep'])} in pool)")


def main():
    # checkpoints pickle Book / Archive as build.Book / build.Archive (loadable from other scripts too)
    sys.modules.setdefault("build", sys.modules[__name__])
    Book.__module__ = Archive.__module__ = "build"
    ap = argparse.ArgumentParser()
    ap.add_argument("--config", required=True)
    ap.add_argument("--fresh", action="store_true")
    ap.add_argument("--final-only", action="store_true")
    ap.add_argument("--set", nargs="*", default=[])
    a = ap.parse_args()
    with open(a.config) as f:
        cfg = merge(DEFAULT, json.load(f))
    for s in a.set:
        k, _, v = s.partition("=")
        set_path(cfg, k, v)
    b = Builder(cfg, fresh=a.fresh)
    b.log("config: " + json.dumps(cfg))
    if not a.final_only:
        b.run()
    b.final()


if __name__ == "__main__":
    main()
