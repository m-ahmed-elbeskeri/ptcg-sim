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
  4. every `field.refresh_every` gens the field is rebuilt = the REAL meta (fixed: every archetype of
     decks/limitless_online/meta.json with >= `field.min_share` entry share and lists in decks/real, weighted by its
     online entry share, `field.lists` best-placed recent lists each; nothing excluded) + the strongest builder
     elites, whose total weight is capped at `field.elite_frac` (default 25%); archives are re-scored against it;
  5. every `islands.migrate_every` gens each island's best deck migrates to the next island of the ring
     (human and scratch islands alternate, so migrants cross types).
Fitness = field score - `sanity.dead_penalty` x dead copies (evolution cards with no way into play, sanity.py);
basic Energy is canonicalised (one pool id per type) on every deck that enters the registry.
Final: (1) shortlist (top built, island bests, human seeds, best list of the top meta archetypes) vs the
VERIFICATION field (same archetypes, `verify.lists` lists each, + elites <= elite_frac) on fresh seeds with the
raw net; (2) the top `verify.top` built decks + their seeds + the `verify.best_meta` best meta lists are re-played
with EVERY pilot in `verify.pilots` (CKPT = the build's checkpoint; e.g. an older one), raw net and ISMCTS
(`verify.search`, candidate seat searched) to `verify.search_games` games per deck and pilot, time-boxed by
`deadline` / `verify.minutes` (achieved n is reported); ranking = conservative score (min over pilots and modes of
the 95% lower bound, minus the dead-card penalty); built - seed paired differences per pilot; a deck is called an
improvement only if it beats its seed under every pilot. Report + deck lists in `out`.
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
from sanity import Sanity  # noqa: E402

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


def _arch_of(p):
    """decks/real/<tourn>/NN_<Archetype>.txt -> (placing NN, archetype)."""
    m = re.match(r"(\d+)_(.*)\.txt$", os.path.basename(p))
    return (int(m.group(1)), m.group(2)) if m else (99, os.path.splitext(os.path.basename(p))[0])


def deck_key(cards):
    return hashlib.blake2b(np.asarray(sorted(cards), np.uint16).tobytes(), digest_size=8).hexdigest()


DEFAULT = {
    "name": "smoke",
    "pool": "data/real_cards.json",
    "ckpt": "py/python/train/runs/long/best.pt",
    "human_decks": "decks/real/**/*.txt",
    "exclude": [],  # archetypes (fnmatch on the file stem after "NN_") left out of the island SEEDS only (never the field)
    "flagged": [],  # archetypes the meta check flagged (report only: they stay in the field at their real share)
    "out": "decks/built/{name}",
    "seed": 1,
    "gens": 1000,
    "budget_minutes": 20,
    "deadline": 0,  # unix seconds: hard end of the whole build (search stops `final.reserve_minutes` before it)
    "arena": {"n_envs": 384, "threads": 0, "max_batch": 512, "adjudicate_turn": 0, "greedy": False, "temp": 1.0},
    "islands": {"human": 2, "scratch": 2, "seeds_per_island": 3, "init_pop": 8, "migrate_every": 4, "scratch_seeded_frac": 0.6,
                "scratch_protect": True},  # scratch islands never receive decks with human (tournament) ancestry
    "batch": 8,
    "oversample": 6,
    "explore": 0.25,
    "beta": 1.0,
    "novelty": 0.0,
    "crossover": 0.3,
    "race": {"rounds": 3, "units": 1, "keep": 2},
    "objective": {"lam": 0.5},
    "archive": {"bins": 3, "rebin_every": 3},
    # source "online": archetype weights = entry shares in `online` (Limitless online fields); "lists": legacy (share of
    # the lists in decks/real, `meta` most-listed archetypes)
    "field": {"source": "online", "online": "decks/limitless_online/meta.json", "min_share": 0.015, "max_archetypes": 20,
              "lists": 2, "recent_events": 8, "meta": 6, "elites": 3, "elites_per_arch": 2, "elite_frac": 0.25,
              "weighting": "nash", "prior_mix": 0.5, "refresh_every": 3, "nash_units": 2, "pfsp_pow": 1.0, "rescore_units": 2},
    "sanity": {"canon_energy": True, "dead_penalty": 0.04, "dead_cap": 10},  # 0.015 let 4 dead Raichu score 42% (day 5)
    "surrogate": {"members": 4, "epochs": 2},
    "final": {"top": 4, "units": 16, "seed_base": 777, "meta_shortlist": 6, "reserve_minutes": 0,
              "new": 6},  # best from-scratch decks added to the final shortlist (own report section)
    # pilots: checkpoints ("CKPT" = this build's); modes: raw net (net_games per deck) + ISMCTS (search_games per deck,
    # in waves of wave_games; seats "cand" = only the candidate's seat searched, "both"); minutes: time box when there
    # is no deadline (0 = none); procs: worker processes for the search waves (0 = cores/3, 1 = in this process), each
    # with arena.n_envs/procs envs and its own search trees (ISMCTS is a Python tree loop: one process drives ~3 cores)
    "verify": {"top": 1, "best_meta": 3, "lists": 3, "pilots": ["CKPT"], "net_games": 256, "search_games": 64, "wave_games": 32,
               "min_search_games": 128, "seats": "cand", "search": "search:CKPT,mode=is,sims=16,leaves=4,batch=256",
               "minutes": 0, "margin_s": 90, "procs": 0, "new_top": 3},  # new_top: best from-scratch decks also verified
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
    selfm = np.asarray([f["key"] == key for f in field])  # the mirror of the identical list: 0.5, no variance
    var = np.where(ns > 0, ps * (1 - ps) / np.maximum(ns, 1), np.where(selfm, 0.0, 0.25))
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
        self.san = Sanity(self.dt, self.pool_path)
        self.human_paths = sorted(glob.glob(resolve(cfg["human_decks"]), recursive=True))
        if not self.human_paths:
            raise SystemExit(f"no tournament decks under {cfg['human_decks']}")
        self.seed_excluded = set()
        if cfg.get("exclude"):  # seeds only: the field always keeps every archetype at its real share
            import fnmatch

            self.seed_excluded = {a for a in {_arch_of(p)[1] for p in self.human_paths} if any(fnmatch.fnmatchcase(a, x) for x in cfg["exclude"])}
            print(f"exclude {cfg['exclude']}: archetypes {sorted(self.seed_excluded)} not used as island seeds (still in the field)", flush=True)
        self._loaded = {}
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

    def canon(self, cards):
        cards = [int(c) for c in cards]
        return self.san.canon(cards) if self.cfg["sanity"]["canon_energy"] else sorted(cards)

    def load(self, path):
        if path not in self._loaded:
            self._loaded[path] = self.canon(self.dt.load(path))
        return self._loaded[path]

    def add_deck(self, cards, origin, island, parents=(), human_frac=None, name=None, gen=None):
        cards = self.canon(cards)
        k = deck_key(cards)
        if k in self.reg:
            return k
        err = self.dt.validate(cards)
        if err is not None:
            raise RuntimeError(f"illegal deck generated: {err}")
        if human_frac is None:
            human_frac = float(np.mean([self.reg[p]["human_frac"] for p in parents])) if parents else (1.0 if origin in ("human", "meta") else 0.0)
        d = self.dt.descriptors(cards)
        d["type_name"] = self.main_type(cards, d)
        self.reg[k] = {"key": k, "cards": cards, "origin": origin, "island": island, "parents": list(parents),
                       "human_frac": human_frac, "name": name or d["archetype"], "gen": self.gen if gen is None else gen,
                       "desc": d, "migrations": [], "sanity": self.san.check(cards)}
        self.descs_seen.append((d["energy"], d["pokemon"]))
        return k

    def main_type(self, cards, d):
        """The deck's type for reports: the type of its main Pokemon line (descriptors' archetype[0], the most invested
        line), the printing with the most copies. Rust's type_name is the most-demanded ATTACK energy type, so one
        tech attacker (e.g. a single Electivire ex in Crustle) relabelled a Crustle deck Lightning. Tech cards and
        splash energy are untouched: this only names the deck."""
        face = str(d.get("archetype") or "").split(" / ")[0]
        best = None
        for i, n in Counter(int(x) for x in cards).items():
            ci = self.dt.card_info(i)
            if ci["pokemon"] and ci["name"] == face and (best is None or n > best[0]):
                best = (n, ci["type"])
        return best[1] if best else d.get("type_name")

    def dead(self, k):
        """Copies of evolution cards with no way into play (sanity.py; legal tricks count as a way in)."""
        r = self.reg[k].get("sanity")
        if r is None:
            r = self.reg[k]["sanity"] = self.san.check(self.reg[k]["cards"])
        return r["dead_copies"]

    def penalty(self, k):
        """Soft fitness penalty for dead evolution cards (sanity.py): no ban, legal tricks keep their way into play."""
        r = self.reg[k].get("sanity")
        if r is None:
            r = self.reg[k]["sanity"] = self.san.check(self.reg[k]["cards"])
        sc = self.cfg["sanity"]
        return sc["dead_penalty"] * min(r["dead_copies"], sc["dead_cap"])

    def score(self, k):
        return field_eval(self.book, k, self.field, self.lam)["score"] - self.penalty(k)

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
            place, arch = _arch_of(p)
            t = os.path.basename(os.path.dirname(p))
            tn = int(t) if t.isdigit() else 0
            groups[arch].append((tn, place, p))
        return groups

    def _online(self):
        p = resolve(self.cfg["field"].get("online") or "decks/limitless_online/meta.json")
        if not os.path.exists(p):
            return None
        with open(p, encoding="utf-8") as f:
            return json.load(f)

    def _catalog(self):
        """archetype -> lists ranked best first: dict(path, tid, place, bucket, pct). Bucket 0 = online events of the
        meta.json window (pct = placing / players) and the `recent_events` newest numbered top cuts (pct = placing / 256,
        a top cut of a ~256-player event); bucket 1 = older online events, older top cuts, JP City Leagues (placing / 64)."""
        on = self._online() or {}
        ev = {e["id"]: e for e in on.get("events", [])}
        nums = sorted({int(os.path.basename(os.path.dirname(p))) for p in self.human_paths
                       if os.path.basename(os.path.dirname(p)).isdigit()}, reverse=True)
        recent = set(nums[:self.cfg["field"].get("recent_events", 8)])
        per_dir = Counter(os.path.dirname(p) for p in self.human_paths)
        cat = defaultdict(list)
        for p in self.human_paths:
            place, arch = _arch_of(p)
            tid = os.path.basename(os.path.dirname(p))
            if tid.startswith("online-"):
                e = ev.get(tid[7:])
                bucket, pct = (0, (place + 1) / max(int(e.get("players") or 1), 1)) if e else (1, (place + 1) / max(4 * per_dir[os.path.dirname(p)], 32))
            elif tid.isdigit():
                bucket, pct = (0 if int(tid) in recent else 1), place / 256
            else:
                bucket, pct = 1, place / 64
            cat[arch].append({"path": p, "tid": tid, "place": place, "bucket": bucket, "pct": pct})
        for a in cat:
            cat[a].sort(key=lambda r: (r["bucket"], r["pct"], r["tid"]))
        return cat

    def _pick_lists(self, cat, arch, n, avoid=()):
        """`n` representative lists of `arch`: best ranked first, distinct card multisets, one per event where possible."""
        picked, seen, evs = [], set(avoid), set()
        for pass_ in (0, 1):
            for r in cat.get(arch, []):
                if len(picked) >= n:
                    break
                try:
                    cards = self.load(r["path"])
                except Exception:
                    continue
                k = deck_key(cards)
                if k in seen or (pass_ == 0 and r["tid"] in evs):
                    continue
                if self.dt.validate(cards) is not None:
                    continue
                seen.add(k)
                evs.add(r["tid"])
                picked.append(dict(r, cards=cards, key=k))
        return picked

    def meta_archetypes(self, cat):
        """-> ([(arch, share)], info). source=online: Limitless online entry shares (nothing excluded; archetypes
        without a list in decks/real are reported); source=lists: share of the lists in decks/real (legacy)."""
        fc = self.cfg["field"]
        on = self._online() if fc.get("source", "online") == "online" else None
        if on and on.get("archetypes"):
            shares = {a: float(g["share"]) for a, g in on["archetypes"].items()}
            tot = sum(shares.values())
            order = sorted(shares, key=lambda a: (-shares[a], a))
            big = [a for a in order if shares[a] >= fc["min_share"]]
            use = [a for a in big if a in cat][:fc["max_archetypes"]]
            info = {"source": f"online {on.get('since')}..{on.get('until')}, {on.get('players')} players, {len(on.get('events', []))} events",
                    "coverage": sum(shares[a] for a in use) / tot, "n_archetypes": len(shares),
                    "missing": [(a, shares[a]) for a in big if a not in cat],
                    "cut": [(a, shares[a]) for a in big if a in cat and a not in use]}
            return [(a, shares[a]) for a in use], info
        total = sum(len(v) for v in cat.values())
        order = sorted(cat, key=lambda a: (-len(cat[a]), a))[:fc["meta"]]
        return [(a, len(cat[a]) / total) for a in order], {"source": "decks/real list counts (legacy)", "coverage": float("nan"),
                                                           "n_archetypes": len(cat), "missing": [], "cut": []}

    def meta_field(self, n_lists):
        """Fixed (meta) part of a field: [dict(key, prior, arch, share, fixed=True)], prior = archetype share / lists."""
        cat = self._catalog()
        archs, info = self.meta_archetypes(cat)
        out = []
        for arch, share in archs:
            picked = self._pick_lists(cat, arch, n_lists)
            for r in picked:
                k = self.add_deck(r["cards"], "meta", -1, name=f"{arch} ({r['tid'][:14]}/{r['place']:02d})")
                out.append({"key": k, "w": share / len(picked), "prior": share / len(picked), "fixed": True, "arch": arch, "share": share})
        return out, info

    def set_weights(self, field, elite_dist=None):
        """Meta lists: their archetype share (renormalised) x (1 - elite_frac); elites: elite_frac x elite_dist (uniform
        by default) -- the builder's own decks never exceed `field.elite_frac` of the field."""
        meta = [f for f in field if f["fixed"]]
        el = [f for f in field if not f["fixed"]]
        ef = min(max(self.cfg["field"]["elite_frac"], 0.0), 1.0) if el else 0.0
        tot = sum(f["prior"] for f in meta) or 1.0
        for f in meta:
            f["w"] = (1 - ef) * f["prior"] / tot
        if el:
            d = np.asarray(elite_dist if elite_dist is not None else [1.0] * len(el), np.float64)
            d = d / d.sum()
            for f, x in zip(el, d):
                f["w"] = float(ef * x)
        return field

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
        fc = cfg["field"]
        self.field, self.field_info = self.meta_field(fc["lists"])
        self.set_weights(self.field)
        self.meta_keys = [f["key"] for f in self.field]
        # seed archetypes: the field's archetypes by real share, then the most-listed others
        cat = self._catalog()
        field_archs = list(dict.fromkeys(f["arch"] for f in sorted(self.field, key=lambda f: -f["share"])))
        order = field_archs + sorted((a for a in groups if a not in field_archs), key=lambda a: (-len(groups[a]), a))
        order = [a for a in order if a not in self.seed_excluded]
        ic = cfg["islands"]
        kinds = []
        for i in range(max(ic["human"], ic["scratch"])):
            if i < ic["human"]:
                kinds.append("human")
            if i < ic["scratch"]:
                kinds.append("scratch")
        self.islands = []
        # human seeds: the most played archetypes (real share), round-robin over islands, the best-ranked list that
        # is not already in the field (so a seed is not compared with its own mirror)
        n_seed = ic["human"] * ic["seeds_per_island"]
        seed_lists = []
        fset = set(self.meta_keys)
        for arch in order:
            if len(seed_lists) >= n_seed:
                break
            pk = self._pick_lists(cat, arch, 1, avoid=fset) or self._pick_lists(cat, arch, 1)
            if pk:
                seed_lists.append((arch, (pk[0]["tid"][:14], pk[0]["place"], pk[0]["path"])))
        hi = 0
        pokes = [i for i in range(self.n_cards) if self.searchable[i] and self.dt.card_info(i)["pokemon"] and self.dt.card_info(i)["n_attacks"] > 0]
        for ii, kind in enumerate(kinds):
            isl = {"id": ii, "kind": kind, "arch": Archive(cfg["archive"]["bins"]), "seeds": [], "init": []}
            if kind == "human":
                mine = seed_lists[hi::ic["human"]]
                hi += 1
                for arch, (tn, place, p) in mine:
                    k = self.add_deck(self.load(p), "human", ii, name=f"{arch} ({tn}/{place:02d})")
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
        self.log(f"init: {len(self.field)} meta field lists ({len({f['arch'] for f in self.field})} archetypes, {self.field_info['source']}, "
                 f"{100 * self.field_info['coverage']:.0f}% of the online entries), islands {[i['kind'] for i in self.islands]}, "
                 f"{sum(len(i['init']) for i in self.islands)} initial decks, pool {self.n_cards} cards ({sum(self.searchable)} searchable)")
        if self.field_info["missing"]:
            self.log("  archetypes >= min_share without a list in decks/real (not in the field): "
                     + ", ".join(f"{a} {100 * s:.1f}%" for a, s in self.field_info["missing"]))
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
                                                                  "human_paths", "arena", "lam", "state_path", "rng", "sur",
                                                                  "san", "seed_excluded", "_loaded", "_pilot_arenas")}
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
        elites, per_arch = [], Counter()
        for k in ranked:
            a = self.reg[k]["desc"]["archetype"]
            if k in self.meta_keys or per_arch[a] >= fc.get("elites_per_arch", 99):
                continue
            elites.append(k)
            per_arch[a] += 1
            if len(elites) >= fc["elites"]:
                break
        field = meta + [{"key": k, "w": 0.0, "prior": 0.0, "fixed": False, "arch": f"elite: {self.reg[k]['desc']['archetype']}", "share": 0.0}
                        for k in elites]
        # meta lists keep their real share; the elites share `elite_frac`: uniform mixed with the Nash equilibrium of
        # their own matchup matrix (or PFSP: how hard each is for the current best)
        dist = None
        if len(elites) > 1:
            pairs = [(a, b, fc["nash_units"]) for i, a in enumerate(elites) for b in elites[i + 1:]]
            self.play(pairs, label="elite matrix")
            n = len(elites)
            uni = np.full(n, 1.0 / n)
            if fc["weighting"] == "nash":
                m = [[self.book.rate(elites[i], elites[j])[0] if i != j else 0.5 for j in range(n)] for i in range(n)]
                dist = fc["prior_mix"] * uni + (1 - fc["prior_mix"]) * np.asarray(ptcg_py.nash(m, 4000)) + 1e-3
            elif fc["weighting"] == "pfsp":
                best = ranked[0]
                hard = np.asarray([1.0 - self.book.rate(best, k)[0] if k != best else 0.5 for k in elites])
                dist = uni * np.power(np.clip(hard, 1e-3, 1), fc["pfsp_pow"]) + 1e-3
        self.field = self.set_weights(field, dist)
        keys = [f["key"] for f in self.field]
        # re-score every archive elite vs the new field
        pairs = [(k, fk, fc["rescore_units"]) for k in allk for fk in keys]
        self.play(pairs, label="rescore")
        ew = sum(f["w"] for f in self.field if not f["fixed"])
        self.log(f"field: {len(self.field)} decks, elites {100 * ew:.1f}% of the weight (cap {100 * fc['elite_frac']:.0f}%): "
                 + ", ".join(f"{self.reg[f['key']]['name'][:28]}={f['w']:.3f}" for f in self.field if not f["fixed"]))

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
            if cfg["sanity"]["canon_energy"]:
                v[self.san.non_canonical] = -1.0  # duplicate basic Energy ids: the canonical one carries the value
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
            c = self.canon(c)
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
                sc = cfg["sanity"]
                pen = sc["dead_penalty"] * min(self.san.check(c)["dead_copies"], sc["dead_cap"])
                ucb.append(m + cfg["beta"] * s + bonus - pen)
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
            if (dst["kind"] == "scratch" and self.cfg["islands"].get("scratch_protect", True)
                    and self.reg[k]["human_frac"] > 0.001):
                continue  # protected: tournament-derived decks would take over and crowd out the new ideas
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
        # wall clock: with a deadline the search also stops when the next generation (as long as the last one) would
        # eat into the final evaluation's reserve
        stop_at = (cfg["deadline"] - 60 * cfg["final"].get("reserve_minutes", 0)) if cfg.get("deadline") else float("inf")
        last_gen = 0.0
        while self.gen <= cfg["gens"] and time.perf_counter() - t_start < budget:
            if time.time() + last_gen > stop_at:
                self.log(f"deadline: stopping the search {(stop_at - time.time()) / 60:.1f} min before the final reserve "
                         f"(last generation took {last_gen / 60:.1f} min)")
                break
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
            last_gen = time.perf_counter() - t0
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

    def is_scratch(self, k):
        """Built entirely on scratch islands: no tournament list anywhere in its ancestry."""
        r = self.reg[k]
        return r["origin"] == "scratch" and r["human_frac"] <= 0.001

    _STOP = {"ex", "mega", "s", "box", "basic", "lead", "festival", "team", "rocket", "n", "lillie", "toolbox", "control"}

    @staticmethod
    def _tokens(text):
        return {t for t in re.split(r"[^a-z0-9]+", text.lower()) if t} - Builder._STOP

    def is_new_archetype(self, k, meta_archs):
        """The deck's main attacker (first name of its archetype) is not part of any field archetype's name, so a scratch
        Dragapult is not 'new' but a Gholdengo deck that also plays Dudunsparce is."""
        mt = set().union(*(self._tokens(a.replace("_s_", "_")) for a in meta_archs)) if meta_archs else set()
        part = re.split(r"[/,]", self.reg[k]["desc"]["archetype"] or "")[0]
        words = [w for w in re.split(r"[^a-z0-9]+", part.lower()) if w and w not in self._STOP]
        return bool(words) and words[-1] not in mt  # species = last word ("Team Rocket's Honchkrow" -> honchkrow)

    def ref_seed(self, k, seeds):
        """The human seed a built deck descends from (the closest one by card overlap when several), else None."""
        anc = [a for a in self.ancestors(k) if a in seeds]
        if not anc:
            return None
        ck = Counter(self.reg[k]["cards"])
        return max(anc, key=lambda a: sum((ck & Counter(self.reg[a]["cards"])).values()))

    def verify_field(self):
        """The real meta (verify.lists lists per archetype, online shares) + the frozen field's elites (<= elite_frac)."""
        vc = self.cfg["verify"]
        meta, info = self.meta_field(max(vc.get("lists", 3), 1))
        el = [dict(f) for f in self.field if not f["fixed"]]
        ew = np.asarray([f["w"] for f in el], np.float64)
        field = self.set_weights(meta + el, (ew / ew.sum()) if len(el) and ew.sum() > 0 else None)
        return field, info

    def pilot_arenas(self):
        out = []
        for p in self.cfg["verify"].get("pilots") or ["CKPT"]:
            ck = self.ckpt if p in ("CKPT", "", None) else resolve(p)
            if not os.path.exists(ck):
                self.log(f"  WARN verify pilot {p} not found ({ck}): skipped")
                continue
            if any(os.path.abspath(ck) == os.path.abspath(a.ckpt) for a in out):
                continue
            out.append(self.arena.with_ckpt(ck))
        return out

    @staticmethod
    def _schedule(w, n):
        """n (opponent index, unit) slots, smooth weighted round robin: every prefix is ~proportional to w."""
        credit = np.zeros(len(w))
        used = np.zeros(len(w), np.int64)
        out = []
        for _ in range(n):
            credit += w
            i = int(np.argmax(credit))
            credit[i] -= 1.0
            out.append((i, int(used[i])))
            used[i] += 1
        return out

    def _vplay(self, arena, mode, spec, decks, fkeys, slots, store, vbase, seats, apool=None, gen_seed=0):
        """One batch of verification games: every deck x slots, both seats, paired seeds per (mode, opponent, unit).
        apool (procpool.ArenaPool): play them split over its worker processes (arena only names the checkpoint)."""
        reg = self.reg
        keys, idx = [], {}
        matches, meta, cseat = [], [], []
        for k in list(decks) + list(fkeys):
            if k not in idx:
                idx[k] = len(keys)
                keys.append(k)
        for d in decks:
            st = store.setdefault(d, {})
            for fi, u in slots:
                o = fkeys[fi]
                if (fi, u) in st:
                    continue
                if o == d:  # the mirror of the identical list
                    st[(fi, u)] = [0.5, 0.5]
                    continue
                s = mix(vbase, 1 if mode == "search" else 0, int(o, 16), u)
                matches += [(idx[d], idx[o], s), (idx[o], idx[d], s)]
                meta += [(d, fi, u, 0), (d, fi, u, 1)]
                cseat += [0, 1]
        if not matches:
            return 0
        cs = cseat if (spec != "net" and seats == "cand") else None
        if apool is not None:
            w = apool.run_split(arena.ckpt, [reg[k]["cards"] for k in keys], matches, spec, cand_seat=cs, seed=gen_seed,
                                label=f"verify {mode} u{arena.ckpt_update}", log_every=self.cfg["log_every"])
        else:
            w = arena.run([reg[k]["cards"] for k in keys], matches, pilot=spec, log_every=self.cfg["log_every"],
                          label=f"verify {mode} u{arena.ckpt_update}", cand_seat=cs)
        tmp = defaultdict(lambda: [None, None])
        for (d, fi, u, seat), win in zip(meta, w):
            tmp[(d, fi, u)][seat] = 0.5 if win == 2 else float(win == seat)
        for (d, fi, u), sc in tmp.items():
            store[d][(fi, u)] = sc
        self.total_games += len(matches)
        return len(matches)

    @staticmethod
    def _estimate(store, w, d, ref=None):
        """Weighted win rate of d over the field (or the paired difference d - ref on the same deals / seats) from
        per-unit values (unit = both seats): sum_o w_o mean_o over the opponents with data (weights renormalised),
        se from the pooled within-opponent variance. -> dict(mean, se, games, cover)"""
        a = store.get(d, {})
        b = store.get(ref, {}) if ref is not None else None
        by = defaultdict(list)
        for key, sc in a.items():
            if b is not None:
                if key not in b:
                    continue
                by[key[0]].append(0.5 * (sc[0] + sc[1]) - 0.5 * (b[key][0] + b[key][1]))
            else:
                by[key[0]].append(0.5 * (sc[0] + sc[1]))
        if not by:
            return {"mean": float("nan"), "se": float("nan"), "games": 0, "cover": 0.0}
        opps = sorted(by)
        ww = np.asarray([w[o] for o in opps], np.float64)
        cover = float(ww.sum())
        ww = ww / max(cover, 1e-12)
        means = np.asarray([np.mean(by[o]) for o in opps])
        ns = np.asarray([len(by[o]) for o in opps], np.float64)
        N = ns.sum()
        resid = sum(float(((np.asarray(by[o]) - m) ** 2).sum()) for o, m in zip(opps, means))
        # pooled within-opponent variance, shrunk toward a conservative prior (a unit = 2 games: <= 0.125 for a win
        # rate, <= 0.25 for a difference) with 8 pseudo degrees of freedom, so a few units cannot give a tiny interval
        prior, k0 = (0.25 if b is not None else 0.125), 8.0
        s2 = (resid + prior * k0) / (max(N - len(opps), 0) + k0)
        return {"mean": float((ww * means).sum()), "se": float(math.sqrt((ww ** 2 * s2 / ns).sum())), "games": int(2 * N), "cover": cover}

    def _search_pool(self):
        """procpool.ArenaPool for the search waves (verify.procs workers; None = play them in this process)."""
        import procpool

        procs = int(self.cfg["verify"].get("procs", 0) or 0) or procpool.default_procs()
        if procs <= 1:
            return None
        ac = self.cfg["arena"]
        n_envs, threads = procpool.share(procs, self.arena.n, ac["threads"])
        self.log(f"  search waves: {procs} worker processes x {n_envs} envs x {threads} threads")
        return procpool.ArenaPool(procs, self.pool_path, self.human_paths[0], n_envs=n_envs, threads=threads,
                                  max_batch=ac["max_batch"], seed=self.cfg["seed"], adjudicate_turn=ac["adjudicate_turn"],
                                  greedy=ac["greedy"], temp=ac.get("temp", 1.0))

    def verify(self, vdecks, field, refs, t_end):
        """Every deck in vdecks with every pilot: raw net (net_games) then ISMCTS (search_games, waves), time-boxed."""
        vc = self.cfg["verify"]
        fkeys = [f["key"] for f in field]
        w = np.asarray([f["w"] for f in field], np.float64)
        w = w / w.sum()
        arenas = self.pilot_arenas()
        vbase = mix(self.cfg["seed"], self.cfg["final"]["seed_base"], 0x5EA)
        stores = {}
        t0 = time.time()
        self.log(f"verify: {len(vdecks)} decks x {len(arenas)} pilots ({', '.join(f'u{a.ckpt_update}' for a in arenas)}) vs {len(fkeys)} field decks; "
                 f"net {vc['net_games']} + search {vc['search_games']} games per deck and pilot ({vc['search']}, seats={vc['seats']}); "
                 + (f"time box {(t_end - t0) / 60:.0f} min" if t_end < float("inf") else "no time box"))
        # 1. raw net, every pilot (cheap)
        net_slots = self._schedule(w, max(vc["net_games"] // 2, 1))
        for pi, ar in enumerate(arenas):
            if time.time() > t_end - vc["margin_s"]:
                self.log(f"  verify: no time left for the net pass of pilot u{ar.ckpt_update}")
                break
            st = stores.setdefault((pi, "net"), {})
            n = self._vplay(ar, "net", "net", vdecks, fkeys, net_slots, st, vbase, vc["seats"])
            self.log(f"  net pilot u{ar.ckpt_update}: {n} games ({time.time() - t0:.0f}s)")
        # 2. search waves: every pilot plays the same slot prefix, so the decks stay comparable at any cut-off
        s_slots = self._schedule(w, max(vc["search_games"] // 2, 0))
        wave = max(vc["wave_games"] // 2, 1)
        dur = {}
        done_slots = 0
        apool = self._search_pool() if s_slots and time.time() < t_end - vc["margin_s"] else None
        try:
            for s0 in range(0, len(s_slots), wave):
                sl = s_slots[s0:s0 + wave]
                need = sum(dur.get(pi, 0.0) for pi in range(len(arenas))) * len(sl) / wave
                if time.time() + need > t_end - vc["margin_s"]:
                    self.log(f"  verify: time box reached after {done_slots} search slots per deck "
                             f"({2 * done_slots} games per deck and pilot; next wave needs ~{need / 60:.1f} min)")
                    break
                for pi, ar in enumerate(arenas):
                    ts = time.time()
                    st = stores.setdefault((pi, "search"), {})
                    n = self._vplay(ar, "search", vc["search"], vdecks, fkeys, sl, st, vbase, vc["seats"],
                                    apool=apool, gen_seed=mix(vbase, 0x5EA2, pi, s0))
                    dur[pi] = time.time() - ts
                    self.log(f"  search pilot u{ar.ckpt_update} slots {s0}-{s0 + len(sl)}: {n} games in {dur[pi]:.0f}s "
                             f"({n / max(dur[pi], 1e-9):.2f} games/s)")
                done_slots += len(sl)
        finally:
            if apool is not None:
                apool.close()
        out = {"pilots": [{"ckpt": a.ckpt, "update": a.ckpt_update} for a in arenas], "decks": {}, "diffs": {},
               "net_games": vc["net_games"], "search_games_target": vc["search_games"], "search": vc["search"], "seats": vc["seats"],
               "minutes": (time.time() - t0) / 60}
        for d in vdecks:
            ev = {}
            for pi in range(len(arenas)):
                for mode in ("net", "search"):
                    if (pi, mode) in stores:
                        ev[f"{pi}:{mode}"] = self._estimate(stores[(pi, mode)], w, d)
            out["decks"][d] = ev
        for d, r in refs.items():
            if r is None:
                continue
            ev = {}
            for pi in range(len(arenas)):
                for mode in ("net", "search"):
                    if (pi, mode) in stores:
                        ev[f"{pi}:{mode}"] = self._estimate(stores[(pi, mode)], w, d, r)
            out["diffs"][d] = ev
        # per-opponent-archetype win rates of every verified deck (pilot 0, net) for the flagged-archetype check
        st = stores.get((0, "net"), {})
        per = {}
        for d in vdecks:
            agg = defaultdict(list)
            for (fi, u), sc in st.get(d, {}).items():
                agg[field[fi]["arch"]].append(0.5 * (sc[0] + sc[1]))
            per[d] = {a: float(np.mean(v)) for a, v in agg.items()}
        out["per_arch_net0"] = per
        self.log(f"verify done in {(time.time() - t0) / 60:.1f} min")
        return out

    def conservative(self, ev):
        """min over pilots and modes of the 95% lower bound; a mode counts only with its minimum games."""
        vc = self.cfg["verify"]
        lbs = []
        for k, e in ev.items():
            mode = k.split(":")[1]
            if e["games"] == 0 or (mode == "search" and e["games"] < vc["min_search_games"]):
                continue
            lbs.append(e["mean"] - 1.96 * e["se"])
        return min(lbs) if lbs else float("nan")

    def verdict(self, dv, n_pilots):
        """improvement: under EVERY pilot the primary paired difference (search if it reached min_search_games, else
        net) has its 95% lower bound > 0 and no mode's point estimate is <= 0; worse: some pilot's primary upper bound < 0."""
        vc = self.cfg["verify"]
        if not dv:
            return "no seed"
        prim = []
        for pi in range(n_pilots):
            s, n = dv.get(f"{pi}:search"), dv.get(f"{pi}:net")
            p = s if (s and s["games"] >= vc["min_search_games"]) else n
            if p is None or not p["games"]:
                return "not measured"
            prim.append(p)
        if any(p["mean"] + 1.96 * p["se"] < 0 for p in prim):
            return "WORSE than seed"
        if all(p["mean"] - 1.96 * p["se"] > 0 for p in prim) and all(e["mean"] > 0 for e in dv.values() if e["games"]):
            return "IMPROVEMENT (all pilots)"
        return "not shown"

    def final(self):
        cfg = self.cfg
        fc = cfg["final"]
        vc = cfg["verify"]
        t_final = time.time()
        if cfg.get("deadline"):
            t_end = cfg["deadline"] - 60
        elif vc.get("minutes"):
            t_end = t_final + 60 * vc["minutes"]
        else:
            t_end = float("inf")
        field, finfo = self.verify_field()
        self.vfield_info = finfo
        fkeys = [f["key"] for f in field]
        fbook = Book(mix(cfg["seed"], fc["seed_base"]))
        allk = sorted({k for isl in self.islands for k in isl["arch"].keys()}, key=self.score, reverse=True)
        top = allk[:fc["top"]]
        for isl in self.islands:  # best of every island
            ks = isl["arch"].keys()
            if ks:
                b = max(ks, key=self.score)
                if b not in top:
                    top.append(b)
        seeds = [k for isl in self.islands if isl["kind"] == "human" for k in isl["seeds"]]
        # the best-ranked list of the most played archetypes (meta reference decks)
        seen_a, meta_short = set(), []
        for f in sorted((f for f in field if f["fixed"]), key=lambda f: -f["share"]):
            if f["arch"] not in seen_a and len(seen_a) < fc.get("meta_shortlist", 6):
                seen_a.add(f["arch"])
                meta_short.append(f["key"])
        # genuinely new decks: pure from-scratch lineage (no tournament ancestor), best by search score
        new_short = [k for k in allk if self.is_scratch(k) and not self.dead(k)][:fc.get("new", 6)]
        cands = list(dict.fromkeys(top + seeds + meta_short + new_short))
        self.log(f"final: {len(cands)} decks ({len(top)} built, {len(seeds)} human seeds, {len(meta_short)} meta) vs the verification field "
                 f"({len(field)} decks, {len({f['arch'] for f in field if f['fixed']})} archetypes, elites {100 * sum(f['w'] for f in field if not f['fixed']):.1f}%), "
                 f"{fc['units']} units (x2 games) per opponent on fresh seeds, raw net u{self.arena.ckpt_update}")
        n = fbook.ensure(self.arena, self.reg, [(c, fk, fc["units"]) for c in cands for fk in fkeys], log=cfg["log_every"], label="final")
        self.total_games += n
        res = {k: field_eval(fbook, k, field, self.lam) for k in cands}
        meta_field = [dict(f) for f in field if f["fixed"]]
        res_meta = {k: field_eval(fbook, k, meta_field, self.lam) for k in cands}
        ranked = sorted(cands, key=lambda k: res[k]["mean"] - self.penalty(k), reverse=True)
        mset = set(meta_short) - set(top)
        built = [k for k in ranked if k not in seeds and k not in mset]
        ver = None
        if vc["top"] > 0:
            finalists = built[:vc["top"]]
            refs = {k: self.ref_seed(k, seeds) for k in finalists}
            best_meta = sorted(mset, key=lambda k: res[k]["mean"], reverse=True)[:vc.get("best_meta", 3)]
            new_v = [k for k in built if self.is_scratch(k) and not self.dead(k)][:vc.get("new_top", 3)]
            vdecks = list(dict.fromkeys(finalists + [r for r in refs.values() if r] + best_meta + new_v))
            ver = self.verify(vdecks, field, refs, t_end)
            ver["finalists"], ver["refs"], ver["best_meta"], ver["new"] = finalists, refs, best_meta, new_v
            for k in vdecks:
                ver["decks"][k]["_conservative"] = self.conservative(ver["decks"][k])
        self.write_report(ranked, res, ver, field, seeds, res_meta, mset)

    # ------------------------------------------------------------------ report
    def write_report(self, ranked, res, ver, field, seeds, res_meta, mset=()):
        cfg = self.cfg
        vc = cfg["verify"]
        out = self.out
        for f in glob.glob(os.path.join(out, "[0-9][0-9]_*.txt")):
            os.remove(f)
        npil = len(ver["pilots"]) if ver else 0

        def cons(k):
            if not ver or k not in ver["decks"]:
                return float("nan")
            return ver["decks"][k]["_conservative"] - self.penalty(k)

        built = [k for k in ranked if k not in seeds and k not in mset]
        if ver:  # finalists by the conservative score first, then the rest by the final raw-net evaluation
            fin = sorted(ver["finalists"], key=lambda k: (-(cons(k) if cons(k) == cons(k) else -9)))
            built = fin + [k for k in built if k not in fin]
        flagged = list(cfg.get("flagged") or [])
        meta_archs = sorted({f["arch"] for f in field if f["fixed"]})
        rows = []
        for rank, k in enumerate(ranked):
            r = self.reg[k]
            e = res[k]
            anc = self.ancestors(k)
            hum_anc = [a for a in anc if self.reg[a]["origin"] == "human"]
            lin = "human seed" if k in seeds else "meta list" if k in mset else ("human" if r["human_frac"] >= 0.999 else "scratch" if r["human_frac"] <= 0.001 else f"mixed ({100 * r['human_frac']:.0f}% human)")
            san = r.get("sanity") or self.san.check(r["cards"])
            row = {"rank": rank + 1, "key": k, "name": r["name"], "archetype": r["desc"]["archetype"], "island": r["island"],
                   "island_kind": self.islands[r["island"]]["kind"] if r["island"] >= 0 else "meta", "origin": lin,
                   "human_frac": r["human_frac"], "gen": r["gen"], "score": e["score"], "win": e["mean"], "ci95": 1.96 * e["se"],
                   "games": e["games"], "win_meta": res_meta[k]["mean"], "ci95_meta": 1.96 * res_meta[k]["se"],
                   "per_opponent": [(self.reg[o]["name"], p, n) for o, p, n in e["rates"]],
                   "key_cards": r["desc"]["key_cards"], "descriptors": {x: r["desc"][x] for x in ("type_name", "energy", "pokemon", "trainers", "rule_box", "stage2")},
                   "human_ancestors": [self.reg[a]["name"] for a in hum_anc], "migrations": r["migrations"],
                   "is_seed": k in seeds, "is_meta": k in mset, "sanity": {"dead": san["dead"], "thin": san["thin"], "flags": self.san.describe(san)},
                   "penalty": self.penalty(k), "scratch": self.is_scratch(k) and k not in seeds and k not in mset,
                   "new_archetype": self.is_new_archetype(k, meta_archs)}
            if ver and k in ver["decks"]:
                ev = ver["decks"][k]
                row["conservative"] = cons(k)
                s0 = ev.get("0:search")
                if s0 and s0["games"]:  # day_summary compatibility: pilot 0 search
                    row["verify"] = {"win": s0["mean"], "ci95": 1.96 * s0["se"], "games": s0["games"], "pilot": vc["search"]}
            rows.append(row)
        for i, k in enumerate(built):
            nm = re.sub(r"[^A-Za-z0-9]+", "_", self.reg[k]["desc"]["archetype"]).strip("_")[:40]
            with open(os.path.join(out, f"{i + 1:02d}_{nm}.txt"), "w", encoding="utf-8") as f:
                f.write(self.dt.to_text(self.reg[k]["cards"]))
        # field composition
        fcomp = []
        for f in field:
            fcomp.append({"name": self.reg[f["key"]]["name"], "arch": f["arch"], "kind": "meta" if f["fixed"] else "elite",
                          "share": f.get("share", 0.0), "w": f["w"]})
        ew = sum(f["w"] for f in field if not f["fixed"])
        info = getattr(self, "vfield_info", self.field_info)
        # verification tables
        vrows, drows = [], []
        if ver:
            role = {}
            for k in ver["finalists"]:
                role[k] = "built"
            for k, r in ver["refs"].items():
                if r:
                    role.setdefault(r, "seed")
            for k in ver["best_meta"]:
                role.setdefault(k, "meta")
            for k in ver.get("new", []):
                role.setdefault(k, "new")
            for k in sorted(ver["decks"], key=lambda k: -(cons(k) if cons(k) == cons(k) else -9)):
                ev = ver["decks"][k]
                flags = self.san.describe(self.reg[k].get("sanity") or self.san.check(self.reg[k]["cards"]))
                ref = ver["refs"].get(k)
                swing = self.san.energy_swing(self.reg[k]["cards"], self.reg[ref]["cards"]) if role.get(k) == "built" and ref else ""
                vrows.append({"key": k, "name": self.reg[k]["name"], "role": role.get(k, "?"), "conservative": cons(k), "penalty": self.penalty(k),
                              "evals": {kk: v for kk, v in ev.items() if not kk.startswith("_")},
                              "flags": "; ".join(x for x in (flags, swing) if x)})
            for k in ver["finalists"]:
                r = ver["refs"].get(k)
                dv = ver["diffs"].get(k, {})
                drows.append({"key": k, "name": self.reg[k]["name"], "seed": self.reg[r]["name"] if r else None,
                              "diffs": dv, "verdict": self.verdict(dv, npil)})
        summary = {"name": cfg["name"], "ckpt": self.ckpt, "ckpt_update": self.arena.ckpt_update, "gens": self.gen - 1,
                   "games": self.total_games, "search_minutes": self.t_search / 60, "decks_evaluated": len(self.reg),
                   "archive_cells": {isl["id"]: len(isl["arch"].cells) for isl in self.islands},
                   "field": [{"name": x["name"], "w": x["w"], "fixed": x["kind"] == "meta"} for x in fcomp],
                   "field_composition": {"decks": fcomp, "elite_weight": ew, "elite_cap": cfg["field"]["elite_frac"], "info": info},
                   "flagged": flagged, "verification": ({"pilots": ver["pilots"], "rows": vrows, "built_vs_seed": drows, "minutes": ver["minutes"],
                                                        "search": ver["search"], "seats": ver["seats"], "net_games": ver["net_games"],
                                                        "search_games_target": ver["search_games_target"], "min_search_games": vc["min_search_games"]}
                                                       if ver else None),
                   "best_vs_seeds": [], "built_origin_counts": dict(Counter(r["origin"].split(" ")[0] for r in rows if not r["is_seed"] and not r["is_meta"])),
                   "new_decks": [r["key"] for r in rows if r["scratch"]],
                   "ranked": rows, "history": self.history,
                   "objective": f"weighted mean - {self.lam} * weighted std over field matchups - {cfg['sanity']['dead_penalty']} x dead copies", "config": cfg}
        with open(os.path.join(out, "report.json"), "w", encoding="utf-8") as f:
            json.dump(summary, f, indent=1, default=str)
        # ---------------- markdown
        pil = ", ".join(f"P{i} u{p['update']} `{os.path.basename(os.path.dirname(p['ckpt']))}/{os.path.basename(p['ckpt'])}`" for i, p in enumerate(ver["pilots"])) if ver else "-"
        L = [f"# Deck builder report: {cfg['name']}", "",
             f"- builder pilot: `{os.path.relpath(self.ckpt, ROOT) if self.ckpt.startswith(ROOT) else self.ckpt}` (update {self.arena.ckpt_update}), raw policy both seats for search / final screening",
             f"- verification pilots: {pil}; modes: raw net ({vc['net_games']} games per deck and pilot) + `{vc['search']}` "
             f"(seats: {vc['seats']}; target {vc['search_games']} games per deck and pilot)" if ver else "- verification: off",
             f"- search: {self.gen - 1} generations, {self.t_search / 60:.1f} min, {self.total_games:,} games, {len(self.reg)} decks evaluated",
             f"- objective (search): {summary['objective']}"]
        # ---- headline: the best deck of each type (main attacker's type), built / tournament / meta alike, ranked by the
        # final raw-net evaluation (every deck: same field, fresh seeds, same games) -- one deck per type, not a long list
        best_t = {}
        for r in rows:
            if r["sanity"]["dead"]:
                continue  # a list with unplayable evolution cards is never the headline pick
            t = r["descriptors"].get("type_name") or "?"
            if t not in best_t or r["win"] - r["penalty"] > best_t[t]["win"] - best_t[t]["penalty"]:
                best_t[t] = r
        bt_dir = os.path.join(out, "best_by_type")
        os.makedirs(bt_dir, exist_ok=True)
        for f in glob.glob(os.path.join(bt_dir, "*.txt")):
            os.remove(f)
        bt = sorted(best_t.items(), key=lambda kv: -(kv[1]["win"] - kv[1]["penalty"]))
        L += ["", "## Best deck per type", "",
              "One deck per type (the type of its main attacker), whatever its origin; win rate vs the real meta field from the "
              f"final evaluation. Lists: `{os.path.relpath(bt_dir, ROOT) if bt_dir.startswith(ROOT) else bt_dir}/`.", "",
              "| type | deck | origin | win vs field | 95% CI | verified (worst pilot) |", "|---|---|---|---|---|---|"]
        for t, r in bt:
            c = r.get("conservative")
            L.append(f"| {t} | {r['name'][:48]} | {r['origin']} | {100 * r['win']:.1f}% | ±{100 * r['ci95']:.1f} | "
                     f"{f'{100 * c:.1f}%' if c is not None and c == c else '-'} |")
            with open(os.path.join(bt_dir, re.sub(r"[^A-Za-z0-9]+", "_", f"{t}_{r['name']}").strip("_")[:60] + ".txt"), "w", encoding="utf-8") as f:
                f.write(self.dt.to_text(self.reg[r["key"]]["cards"]))
        with open(os.path.join(bt_dir, "best_by_type.json"), "w", encoding="utf-8") as f:
            json.dump([{"type": t, "name": r["name"], "origin": r["origin"], "win": r["win"], "ci95": r["ci95"],
                        "conservative": r.get("conservative"), "key": r["key"]} for t, r in bt], f, indent=1)
        L += ["", "<details><summary>Deck lists</summary>", ""]
        for t, r in bt:
            L += [f"**{t}: {r['name']}** ({100 * r['win']:.1f}%)", "", "```", self.dt.to_text(self.reg[r["key"]]["cards"]).strip(), "```", ""]
        L += ["</details>"]
        if flagged:
            L += ["", f"> **Meta check flagged {', '.join(flagged)}** (the pilot misjudges them). They are NOT excluded: they stay "
                  f"in the field at their real online share ({100 * sum(x['w'] for x in fcomp if x['arch'] in flagged):.1f}% of the verification field). "
                  "Win rates against them are unreliable; see the per-archetype columns below."]
        L += ["", f"## Field = the real online meta ({info['source']})", "",
              f"{len({x['arch'] for x in fcomp if x['kind'] == 'meta'})} archetypes covering {100 * info['coverage']:.0f}% of the online entries "
              f"(of {info['n_archetypes']}; shares renormalised over the included ones); builder elites {100 * ew:.1f}% of the weight "
              f"(cap {100 * cfg['field']['elite_frac']:.0f}%).", ""]
        if info.get("missing"):
            L += ["Archetypes >= min share with no list in decks/real (left out, weight redistributed): "
                  + ", ".join(f"{a} {100 * s:.1f}%" for a, s in info["missing"]), ""]
        L += ["| archetype | online share | field weight | lists |", "|---|---|---|---|"]
        byA = defaultdict(list)
        for x in fcomp:
            byA[x["arch"]].append(x)
        for a, xs in sorted(byA.items(), key=lambda t: -sum(x["w"] for x in t[1])):
            L.append(f"| {a}{' (flagged)' if a in flagged else ''} | {100 * xs[0]['share']:.1f}% | {100 * sum(x['w'] for x in xs):.1f}% | "
                     + "; ".join(x["name"] for x in xs) + " |")
        if ver:
            n_s = [e["games"] for v in vrows for kk, e in v["evals"].items() if kk.endswith(":search")]
            L += ["", "## Verification (fresh seeds, real field, every pilot)", "",
                  f"{len(vrows)} decks, {ver['minutes']:.0f} min; achieved search games per deck and pilot: "
                  f"{min(n_s) if n_s else 0}-{max(n_s) if n_s else 0} (target {vc['search_games']}; a search mode counts in the conservative score "
                  f"from {vc['min_search_games']} games). Conservative = min over pilots/modes of the 95% lower bound - dead-card penalty.", ""]
            head = "| # | deck | role | conservative |" + "".join(f" P{i} net | P{i} search (n) |" for i in range(npil)) + " flags |"
            L += [head, "|" + "---|" * (4 + 2 * npil + 1)]
            for i, v in enumerate(vrows):
                cells = []
                for pi in range(npil):
                    for mode in ("net", "search"):
                        e = v["evals"].get(f"{pi}:{mode}")
                        cells.append(f"{100 * e['mean']:.1f}% ±{196 * e['se']:.1f}" + (f" (n={e['games']})" if mode == "search" else "")
                                     if e and e["games"] else "-")
                c = v["conservative"]
                L.append(f"| {i + 1} | {v['name'][:44]} | {v['role']} | {100 * c:.1f}% |" if c == c else f"| {i + 1} | {v['name'][:44]} | {v['role']} | - |")
                L[-1] += "".join(f" {x} |" for x in cells) + f" {v['flags'] or ''} |"
            L += ["", "## Built minus seed (paired: same opponents, deals and seats; per pilot)", "",
                  "| built deck | seed | " + " | ".join(f"P{i} net | P{i} search" for i in range(npil)) + " | verdict |",
                  "|" + "---|" * (2 + 2 * npil + 1)]
            for d in drows:
                cells = []
                for pi in range(npil):
                    for mode in ("net", "search"):
                        e = d["diffs"].get(f"{pi}:{mode}")
                        cells.append(f"{100 * e['mean']:+.1f} [{100 * (e['mean'] - 1.96 * e['se']):+.1f}, {100 * (e['mean'] + 1.96 * e['se']):+.1f}]"
                                     + (f" n={e['games']}" if mode == "search" else "") if e and e["games"] else "-")
                L.append(f"| {d['name'][:40]} | {(d['seed'] or 'none (scratch)')[:36]} | " + " | ".join(cells) + f" | **{d['verdict']}** |")
            if flagged:
                per = ver.get("per_arch_net0", {})
                L += ["", "Per flagged archetype (P0 raw net win rate): " + "; ".join(
                    f"{self.reg[v['key']]['name'][:28]}: " + ", ".join(
                        f"{a} {100 * per[v['key']][a]:.0f}%" if a in per.get(v["key"], {}) else f"{a} (no games)" for a in flagged)
                    for v in vrows)]
        new_rows = [r for r in rows if r["scratch"]]
        L += ["", "## Best new decks (built from scratch, no tournament ancestor)", "",
              "Scratch islands are protected (they never receive tournament-derived decks), so these are the builder's own ideas. "
              "'off-meta' = none of the main Pokemon is the core of a meta archetype. Judged against the same real field; "
              "the top ones are also in the verification table (role 'new').", ""]
        if new_rows:
            L += ["| # | deck | off-meta | win vs field | win vs meta only | conservative | best matchups | worst matchups |",
                  "|---|---|---|---|---|---|---|---|"]
            for r in new_rows:
                po = sorted(r["per_opponent"], key=lambda x: -x[1])
                c = r.get("conservative")
                L.append(f"| {r['rank']} | {r['name'][:44]} | {'yes' if r['new_archetype'] else 'no'} | {100 * r['win']:.1f}% ±{100 * r['ci95']:.1f} | "
                         f"{100 * r['win_meta']:.1f}% ±{100 * r['ci95_meta']:.1f} | {f'{100 * c:.1f}%' if c is not None and c == c else '-'} | "
                         + ", ".join(f"{n[:18]} {100 * p:.0f}%" for n, p, _ in po[:3]) + " | "
                         + ", ".join(f"{n[:18]} {100 * p:.0f}%" for n, p, _ in po[-3:][::-1]) + " |")
            for r in new_rows[:3]:
                L += ["", f"### New: {r['name']} (#{r['rank']}, {100 * r['win']:.1f}% vs field)", "",
                      "```", self.dt.to_text(self.reg[r["key"]]["cards"]).strip(), "```"]
        else:
            L += ["- none survived to the final shortlist"]
        L += ["", "## Ranking (final raw-net evaluation vs the verification field, fresh seeds)", "",
              "| # | deck | origin | island | win vs field | 95% CI | win vs meta only | games | conservative | sanity |", "|---|---|---|---|---|---|---|---|---|---|"]
        for r in rows:
            c = r.get("conservative")
            L.append(f"| {r['rank']} | {r['name'][:50]} | {r['origin']} | {r['island']} ({r['island_kind']}) | {100 * r['win']:.1f}% | ±{100 * r['ci95']:.1f} | "
                     f"{100 * r['win_meta']:.1f}% ±{100 * r['ci95_meta']:.1f} | {r['games']} | {f'{100 * c:.1f}%' if c is not None and c == c else ''} | {r['sanity']['flags']} |")
        bad = [r for r in rows if r["sanity"]["dead"] or r["sanity"]["thin"]]
        L += ["", f"## List sanity: {len(bad)} of {len(rows)} ranked decks flagged", "",
              "Dead = an evolution card with no way into play in the list (no pre-evolution, no Rare Candy line, no ability such as "
              "Excited Dive); soft penalty, not a ban. Thin = one pre-evolution for >= 2 evolutions (or fewer than half). Basic Energy is "
              "canonicalised to one id per type.", ""]
        L += [f"- {r['name'][:50]} (#{r['rank']}): {r['sanity']['flags']}" for r in bad] or ["- none"]
        L += ["", f"Built decks by origin: {summary['built_origin_counts']}", ""]
        shown = 0
        for k in built[:6]:
            r = next(x for x in rows if x["key"] == k)
            shown += 1
            L += [f"### {shown}. {r['name']}  ({r['origin']}, island {r['island']})", "",
                  f"final win {100 * r['win']:.1f}% ±{100 * r['ci95']:.1f}; {r['descriptors']}; human ancestors: {', '.join(r['human_ancestors'][:4]) or 'none'}"
                  + (f"; sanity: {r['sanity']['flags']}" if r['sanity']['flags'] else ""), "",
                  "key cards: " + ", ".join(r["key_cards"]), "", "per opponent: " + ", ".join(f"{n[:24]} {100 * p:.0f}%" for n, p, _ in r["per_opponent"][:24]), "",
                  "```", self.dt.to_text(self.reg[k]["cards"]).strip(), "```", ""]
        with open(os.path.join(out, "report.md"), "w", encoding="utf-8") as f:
            f.write("\n".join(L))
        self.log(f"report: {os.path.join(out, 'report.md')}")
        for d in drows:
            self.log(f"  {d['name'][:40]} vs seed {str(d['seed'])[:30]}: {d['verdict']}")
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
