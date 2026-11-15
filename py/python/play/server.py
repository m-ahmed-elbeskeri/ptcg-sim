"""Play Pokémon TCG against the trained bot in the browser.

    python -I py/python/play/server.py [--ckpt py/python/play/ckpt/best.pt] [--port 8765] [--device cuda]

then open http://127.0.0.1:8765/. Standard library HTTP server, no extra dependency; the bot uses the same
players as the evaluation scripts (py/python/search/player.py):

    net      the raw policy network (sampled, or argmax with "greedy")
    search   network-guided ISMCTS (mode=is) with N simulations per move (opponent decklist prior: decks/real)
    heuristic / greedy / random / mcts   the Rust bots (VecEnv.teacher_actions)

The human seat only ever gets `ptcg_py.view_json` (py/src/view.rs): its own view, no hidden information
(py/tests/view_check.py). One game = a 1-env VecEnv with the two chosen decks and a scheduled seed.

API (JSON): GET /api/info, /api/decks, /api/cards; POST /api/new {...}, /api/act {game, action}, /api/resign {game};
GET /api/state?game=ID, /api/review?game=ID (finished games: the per-move record, both hands). POST responses carry `steps`: one entry per move played during the request (the human's
move, then each bot move) with the redacted log entry and the human's view right after it, so the UI can replay
the bot's turn one move at a time.
"""
import argparse
import glob
import itertools
import json
import os
import random
import sys
import threading
import time
import traceback
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs, urlparse

_HERE = os.path.dirname(os.path.abspath(__file__))
_PYDIR = os.path.dirname(_HERE)
sys.path.insert(0, os.path.join(_PYDIR, "search"))
sys.path.insert(0, os.path.join(_PYDIR, "train"))

import envutil  # noqa: E402,F401  (sys.path / user site set-up, ptcg_py import)
import numpy as np  # noqa: E402
from envutil import ptcg_py  # noqa: E402

ROOT = os.path.abspath(os.path.join(_PYDIR, "..", ".."))
STATIC = os.path.join(_HERE, "static")
POOL = os.path.join(ROOT, "data", "real_cards.json")
DECK_DIR = os.path.join(ROOT, "decks", "real")
RECORDS = os.path.join(_HERE, "records")  # per-game review records (*.jsonl), one line per move

BOTS = {
    "net": "Network policy (sampled)",
    "net_greedy": "Network policy (argmax)",
    "search": "Network + ISMCTS search",
    "heuristic": "Rust heuristic bot",
    "greedy": "Rust greedy (1-ply) bot",
    "mcts": "Rust MCTS bot",
    "random": "Random",
}
REASONS = {
    "prizes": "{W} took the last Prize card",
    "no_pokemon": "{L} had no Pokémon left in play",
    "deck_out": "{L} could not draw a card at the start of the turn",
    "turn_limit": "turn limit reached",
    "draw": "both players won at once",
    "effect": "a card effect",
    "resign": "resignation",
}


def log(*a):
    print(time.strftime("%H:%M:%S"), *a, flush=True)


# ------------------------------------------------------------------ static data
def deck_catalog():
    out = []
    for p in sorted(glob.glob(os.path.join(DECK_DIR, "**", "*.txt"), recursive=True)):
        rel = os.path.relpath(p, ROOT).replace("\\", "/")
        stem = os.path.splitext(os.path.basename(p))[0]
        place, _, arch = stem.partition("_")
        if not arch:
            place, arch = "", stem
        out.append({"id": rel, "event": os.path.basename(os.path.dirname(p)), "place": place, "archetype": arch.replace("_s_", "'s ").replace("_", " ")})
    return out


def card_db(env):
    """Pool card metadata (view.rs cards_json) + printed text from data/standard_cards.json (by printing)."""
    meta = json.loads(ptcg_py.cards_json(env))
    by_print, by_name = {}, {}
    for path in (os.path.join(ROOT, "data", "standard_cards.json"), os.path.join(ROOT, "data", "cards.json")):
        if not os.path.exists(path):
            continue
        try:
            data = json.load(open(path, encoding="utf-8"))
        except Exception:
            continue
        if not isinstance(data, list):
            continue
        for c in data:
            if not isinstance(c, dict):
                continue
            for pr in c.get("printings") or []:
                by_print.setdefault(pr, c)
            if c.get("name"):
                by_name.setdefault(c["name"], c)
    for m in meta:
        src = by_print.get(m["key"]) or by_name.get(m["name"])
        if src:
            m["text"] = {
                "supertype": src.get("supertype"),
                "subtypes": src.get("subtypes") or [],
                "evolvesFrom": src.get("evolvesFrom"),
                "abilities": src.get("abilities") or [],
                "attacks": src.get("attacks") or [],
                "weaknesses": src.get("weaknesses") or [],
                "resistances": src.get("resistances") or [],
                "rules": src.get("rules") or [],
                "regulationMark": src.get("regulationMark"),
                "printings": src.get("printings") or [],
            }
        prints = [m["key"]] + [x for x in (m.get("text") or {}).get("printings", []) if x != m["key"]]
        m["printings"] = [x for x in prints if "-" in x]
        m["image"] = f"/img/{m['id']}.png" if m["printings"] else None
    return meta


# ------------------------------------------------------------------ bot players
class Bots:
    """Loads the network once; builds a player per game."""

    def __init__(self, ckpt, device):
        self.ckpt = ckpt
        self.device_name = device
        self._torch = None
        self.net = None
        self.max_tokens, self.max_actions = 112, 64
        self.ck_info = None
        if ckpt and os.path.exists(ckpt):
            import torch
            from player import ckpt_env_sizes

            self._torch = torch
            if device == "auto":
                device = "cuda" if torch.cuda.is_available() else "cpu"
            self.device = torch.device(device)
            self.max_tokens, self.max_actions = ckpt_env_sizes(ckpt)
            ck = torch.load(ckpt, map_location="cpu", weights_only=False)
            self.ck_info = {"path": os.path.relpath(ckpt, ROOT) if ckpt.startswith(ROOT) else ckpt, "update": ck.get("update"), "env_steps": ck.get("env_steps")}
            del ck
        else:
            self.device = None

    @property
    def has_net(self):
        return self.device is not None

    def evaluator(self, env):
        from player import load_model
        from puct import NetEval

        model, _ = load_model(self.ckpt, env, self.device)
        return NetEval(model, self.device, max_batch=64)

    def make(self, kind, env, sims, seed):
        from player import BotPlayer, NetPlayer, SearchPlayer

        if kind in ("net", "net_greedy", "search") and not self.has_net:
            raise ValueError(f"bot '{kind}' needs a checkpoint (--ckpt)")
        if kind == "net":
            return NetPlayer(self.ckpt, env, self.device, greedy=False, max_batch=64)
        if kind == "net_greedy":
            return NetPlayer(self.ckpt, env, self.device, greedy=True, max_batch=64)
        if kind == "search":
            # opponent decklist prior: every tournament list (not just the two decks of this env)
            return SearchPlayer(self.ckpt, env, self.device, mode="is", sims=int(sims), leaves=8 if sims >= 64 else 1, model=DECK_DIR, max_batch=256, seed=seed)
        if kind == "heuristic":
            return BotPlayer("heuristic")
        if kind == "greedy":
            return BotPlayer("greedy:2")
        if kind == "mcts":
            return BotPlayer(f"mcts:{max(10, int(sims))}")
        if kind == "random":
            return BotPlayer("random")
        raise ValueError(f"unknown bot {kind}")


# ------------------------------------------------------------------ one game
class Game:
    _ids = itertools.count(1)

    def __init__(self, srv, opts):
        self.lock = threading.Lock()
        self.id = str(next(Game._ids))
        self.srv = srv
        cat = srv.decks
        rng = random.Random(opts.get("seed"))
        self.seed = int(opts.get("seed") if opts.get("seed") not in (None, "") else random.randrange(1 << 30))
        rng = random.Random(self.seed)
        self.human_deck = pick_deck(cat, opts.get("you_deck"), opts.get("you_arch"), rng)
        self.bot_deck = pick_deck(cat, opts.get("bot_deck"), opts.get("bot_arch"), rng)
        seat = opts.get("seat", "random")
        self.human = rng.randrange(2) if seat in (None, "", "random") else int(seat)
        self.bot = 1 - self.human
        first = opts.get("first", "random")
        self.bot_kind = opts.get("bot", "net")
        self.sims = int(opts.get("sims") or 128)
        self.show_value = bool(opts.get("show_value", True))
        b = srv.bots
        decks = [os.path.join(ROOT, self.human_deck["id"]), os.path.join(ROOT, self.bot_deck["id"])]
        self.env = ptcg_py.VecEnv(POOL, decks, n_envs=1, seed=self.seed, threads=0, max_tokens=b.max_tokens, max_actions=b.max_actions, track_info=True, strict=True)
        ptcg_py.keep_final(self.env, True)
        # deck 0 = the human's: seat order by self.human; retry game seeds until the first player is as asked
        d0, d1 = (0, 1) if self.human == 0 else (1, 0)
        want = None if first in (None, "", "random") else (self.human if first == "you" else self.bot)
        s = self.seed
        for k in range(64):
            s = (self.seed * 1000003 + k) & ((1 << 62) - 1)
            ptcg_py.schedule(self.env, [(0, d0, d1, s)], True)
            v = json.loads(ptcg_py.view_json(self.env, 0, self.human))
            if want is None or v["first"] == want:
                break
        self.game_seed = s
        self.player = b.make(self.bot_kind, self.env, self.sims, self.seed)
        # lethal solver for the network bots: before each bot decision where a win this turn is plausible, search the
        # bot's own turn for a line that wins in >= 5 of 6 sampled worlds and play its first move (py/python/search/lethal.py)
        self.lethal = None
        if self.bot_kind in ("net", "search", "net_greedy") and not opts.get("no_lethal"):
            from lethal import LethalSolver

            self.lethal = LethalSolver(self.env, seed=self.seed)
        self.lethal_moves = 0
        # always loaded (the review record keeps the net's estimates); state() hides them unless show_value
        self.evaluator = b.evaluator(self.env) if b.has_net else None
        self.log = []
        self.steps = []  # moves played during the current request (see _add_step)
        self.over = False
        self.final = None
        self.value = None
        self.value_hist = []
        self.n_moves = 0
        self.bot_seconds = 0.0
        self.actions = []  # every action index in order: with game_seed + decks the game replays exactly
        self.rec_path = None
        try:
            os.makedirs(RECORDS, exist_ok=True)
            self.rec_path = os.path.join(RECORDS, time.strftime("%Y%m%d_%H%M%S", time.gmtime()) + f"_g{self.id}_{self.seed}.jsonl")
            self._rec({"kind": "game", "seed": self.seed, "game_seed": self.game_seed, "human_seat": self.human,
                       "you_deck": self.human_deck["id"], "bot_deck": self.bot_deck["id"], "bot": self.bot_kind, "sims": self.sims,
                       "ckpt": srv.bots.ck_info, "pool": os.path.relpath(POOL, ROOT) if POOL.startswith(ROOT) else POOL})
        except OSError:
            traceback.print_exc()
            self.rec_path = None
        self.add_log("sys", f"New game: you ({self.human_deck['archetype']}) vs bot ({BOTS.get(self.bot_kind, self.bot_kind)}, {self.bot_deck['archetype']}). "
                     f"{'You go' if v['first'] == self.human else 'The bot goes'} first. Seed {self.seed}.")
        self.run_bot()

    # -------------------------------------------------------------- helpers
    def add_log(self, who, text, turn=None, verb=None):
        e = {"n": len(self.log), "who": who, "text": text, "turn": turn}
        if verb:
            e["verb"] = verb
        self.log.append(e)
        return e

    def _rec(self, obj):
        """Append one line to the game's review record (py/python/play/records/*.jsonl): never shown during the game."""
        if self.rec_path:
            try:
                with open(self.rec_path, "a", encoding="utf-8") as f:
                    f.write(json.dumps(obj, separators=(",", ":")) + "\n")
            except OSError:
                self.rec_path = None

    def _rec_move(self, who, seat_view, descs, a, obs, lethal=None):
        """A decision with what the mover could see (its own hand included), every legal option and, when a network is
        loaded, its value and top-5 move probabilities for that position."""
        r = {"kind": "move", "i": len(self.actions), "who": who, "turn": seat_view.get("turn"), "action": a,
             "text": descs[a] if a < len(descs) else f"#{a}", "options": list(descs), "view": seat_view}
        if lethal is not None:
            r["lethal"] = lethal  # the lethal solver ran: its stats, and "move" when it chose this move
        if self.evaluator is not None:
            try:
                pr, v = self.evaluator(obs, np.array([0]))
                pr = np.asarray(pr, dtype=np.float64).reshape(-1)[:len(descs)]
                top = np.argsort(-pr)[:5]
                r["net_win"] = float(np.asarray(v).reshape(-1)[0])  # P(mover wins) by the net
                r["net_top"] = [[int(j), descs[j], round(float(pr[j]), 4)] for j in top]
            except Exception:
                pass
        self._rec(r)

    def _redact(self, v):
        """The opponent's setup Pokémon are face down until both players are ready."""
        if v and not v.get("over") and v.get("phase") == "setup":
            for p in v["opp"]["pokemon"]:
                slot, active = p.get("slot"), p.get("active")  # where a card lies is public, not which card
                p.clear()
                p.update({"face_down": True, "slot": slot, "active": active})
        return v

    def _add_step(self, entry, after):
        """One move for UI playback: its log entry and the human's (redacted) view right after it."""
        v = self.final if after is None else after
        self.steps.append({"log": entry, "view": self._redact(json.loads(json.dumps(v))) if v is not None else None})

    def view(self, seat=None):
        return json.loads(ptcg_py.view_json(self.env, 0, self.human if seat is None else seat))

    def actor(self):
        return json.loads(ptcg_py.view_json(self.env, 0))["seat"]

    def _finish(self, reason=None):
        self.over = True
        f = ptcg_py.view_json(self.env, 0, self.human, True)
        self.final = json.loads(f) if f else self.view()
        w = self.final.get("winner")
        if reason:
            self.final["end_reason"] = reason
            w = self.bot
            self.final["winner"] = w
        r = self.final.get("end_reason", "")
        if self.final.get("decisions_capped"):
            r, w = "turn_limit", 2
            self.final["winner"] = 2
        res = "Draw" if w == 2 or w is None else ("You win" if w == self.human else "The bot wins")
        self.final["result"] = res
        names = {self.human: ("you", "you"), self.bot: ("the bot", "the bot")}
        wn = names.get(w, ("?", "?"))[0]
        ln = names.get(1 - w if w in (0, 1) else -1, ("?", "?"))[0]
        txt = REASONS.get(r, r).replace("{W}", wn).replace("{L}", ln)
        txt = txt[0].upper() + txt[1:]
        self.final["reason_text"] = txt
        self.add_log("sys", f"Game over: {res} ({txt}) on turn {self.final.get('turn')}.")
        self._rec({"kind": "end", "result": res, "winner": w, "reason": txt, "turn": self.final.get("turn"), "actions": self.actions,
                   "log": self.log, "value_hist": self.value_hist, "final_view": self.final})

    def _step(self, a):
        self.actions.append(int(a))
        out = self.env.step(np.array([a], np.int64))
        self.n_moves += 1
        if bool(out["done"][0]):
            self._finish()
            return True
        return False

    def _bot_text(self, before, after, text, verb):
        """Hide what the bot picks from hidden zones (its deck search / face-down setup) unless revealed."""
        if before.get("phase") == "setup" and verb in ("setup_active", "setup_bench"):
            return "places a Basic Pokémon face down"
        if verb == "pick" and before.get("looking_at"):
            # the bot looks at its own deck: the human sees the card only if it became known
            name = text.split(" ", 1)[1] if " " in text else text
            known = [c["name"] for c in after["opp"]["hand_known"]] if after else []
            if name not in known and not text.startswith("discards"):
                return "takes a card"
        return text

    def run_bot(self):
        """Play the bot's decisions until the human must act or the game ends."""
        guard = 0
        while not self.over:
            obs = self.env.observe()
            seat = int(obs["seat"][0])
            if seat == self.human:
                break
            guard += 1
            if guard > 5000:
                self._finish("resign")
                break
            descs = self.env.describe_actions(0)
            n = int(obs["n_actions"][0])
            bv = self.view(self.bot)
            t0 = time.perf_counter()
            a, lethal = None, None
            if n > 1 and self.lethal is not None and self.lethal.plausible(bv):
                try:
                    a = self.lethal.find(self.env)
                except Exception:
                    traceback.print_exc()
                    a = None
                lethal = dict(self.lethal.stats)
                if a is not None:
                    self.lethal_moves += 1
            if a is None:
                a = int(self.player.act(self.env, obs, np.array([0]))[0]) if n > 1 else 0
            self.bot_seconds += time.perf_counter() - t0
            a = min(max(a, 0), n - 1)
            self._rec_move("bot", bv, descs, a, obs, lethal)
            text, verb = descs[a], bv["actions"][a]["verb"] if a < len(bv["actions"]) else ""
            turn = bv["turn"]
            done = self._step(a)
            after = None if done else self.view()
            e = self.add_log("bot", self._bot_text(bv, after, text, verb), turn, verb)
            # the Pokémon the move targets (public: in play), from the human's side of the table
            f = bv["actions"][a] if a < len(bv["actions"]) else {}
            if "slot" in f and verb not in ("setup_active", "setup_bench"):
                e["target"] = {"side": "opp" if f["side"] == "you" else "you", "slot": f["slot"]}
            self._add_step(e, after)
        if not self.over:
            self._value()

    def _value(self):
        if self.evaluator is None:
            return
        try:
            obs = self.env.observe()
            _, v = self.evaluator(obs, np.array([0]))
            p_human = float(v[0])  # P(acting seat = human wins)
            self.value = 1.0 - p_human
            self.value_hist.append({"turn": self.view()["turn"], "bot": self.value})
        except Exception:
            traceback.print_exc()
            self.value = None

    # -------------------------------------------------------------- API
    def act(self, a):
        if self.over:
            raise ValueError("the game is over")
        obs = self.env.observe()
        if int(obs["seat"][0]) != self.human:
            raise ValueError("not your decision")
        n = int(obs["n_actions"][0])
        if not 0 <= a < n:
            raise ValueError(f"action {a} out of range ({n} legal)")
        v = self.view()
        f = v["actions"][a]
        self._rec_move("you", v, self.env.describe_actions(0), a, obs)
        e = self.add_log("you", f["text"], v["turn"], f["verb"])
        if "slot" in f:
            e["target"] = {"side": f["side"], "slot": f["slot"]}
        done = self._step(a)
        self._add_step(e, None if done else self.view())
        if not done:
            self.run_bot()

    def resign(self):
        if not self.over:
            self.add_log("you", "resigns")
            self._finish("resign")

    def state(self, since=0, steps=False):
        v = self.final if self.over else self._redact(self.view())
        out = {
            "game": self.id,
            "view": v,
            "log": self.log[since:],
            "log_len": len(self.log),
            "over": self.over,
            "final": {k: self.final.get(k) for k in ("result", "reason_text", "winner", "end_reason", "turn")} if self.over else None,
            "bot_win": self.value if self.show_value else None,
            "value_hist": self.value_hist if self.show_value else [],
            "info": {
                "you_deck": self.human_deck, "bot_deck": self.bot_deck, "bot": self.bot_kind, "bot_name": BOTS.get(self.bot_kind, self.bot_kind),
                "sims": self.sims, "seed": self.seed, "seat": self.human, "bot_seconds": round(self.bot_seconds, 2),
            },
        }
        if steps:
            out["steps"] = self.steps
            self.steps = []
        return out


def pick_deck(cat, deck_id, arch, rng):
    if deck_id and deck_id not in ("random", "best"):
        for d in cat:
            if d["id"] == deck_id:
                return d
        raise ValueError(f"unknown deck {deck_id}")
    if not arch or arch == "random":
        arch = rng.choice(sorted({d["archetype"] for d in cat}))
    pool = [d for d in cat if d["archetype"] == arch]
    if not pool:
        raise ValueError(f"no deck of archetype {arch}")
    return min(pool, key=_list_rank)  # the archetype's best list


def _list_rank(d):
    """Best list of an archetype: lists from the biggest events first (Limitless majors, then Japanese events, then
    online events), then the best placement ("00" = unplaced: last), then the most recent event (ids grow over time)."""
    ev = d["event"]
    try:
        if ev.startswith("online-"):
            tier, recent = 2, int(ev[7:], 16)
        elif ev.startswith("jp"):
            tier, recent = 1, int(ev[2:])
        else:
            tier, recent = 0, int(ev)
    except ValueError:
        tier, recent = 3, 0
    try:
        place = int(d["place"]) or 10**6
    except (TypeError, ValueError):
        place = 10**6
    return (tier, place, -recent, d["id"])


# ------------------------------------------------------------------ HTTP
class Images:
    """Card images from images.pokemontcg.io (the only external host), proxied and cached: tries the card's
    printings in order until one exists (newer sets are missing there: a 404 placeholder)."""

    BASE = "https://images.pokemontcg.io"
    # fallback for sets images.pokemontcg.io doesn't have yet (Mega Evolution era): Limitless TCG's card image CDN,
    # addressed by the set's PTCGO code (external/*/sets/en.json: me2pt5 -> ASC) and the 3-digit card number
    ALT = "https://limitlesstcg.nyc3.cdn.digitaloceanspaces.com/tpci/{code}/{code}_{num}_R_EN_LG.png"

    def __init__(self, cards, cache_dir):
        self.prints = {c["id"]: c.get("printings") or [] for c in cards}
        self.codes = {}
        for sf in ("pokemon-tcg-data", "extra-sets"):
            try:
                for x in json.load(open(os.path.join(ROOT, "external", sf, "sets", "en.json"), encoding="utf-8")):
                    if x.get("ptcgoCode"):
                        self.codes.setdefault(x["id"], x["ptcgoCode"])
            except (OSError, ValueError):
                pass
        self.dir = cache_dir
        self.mem = {}
        self.lock = threading.Lock()
        os.makedirs(cache_dir, exist_ok=True)

    def get(self, cid):
        with self.lock:
            if cid in self.mem:
                return self.mem[cid]
        import urllib.request

        data, failed = None, False
        for pr in self.prints.get(cid, []):
            setid, _, num = pr.rpartition("-")
            if not (setid.isalnum() and num.isalnum()):
                continue
            f = os.path.join(self.dir, f"{setid}_{num}.png")
            if os.path.exists(f):
                data = open(f, "rb").read()
                break
            if os.path.exists(f + ".missing"):
                continue
            urls = [f"{self.BASE}/{setid}/{num}.png"]
            code = self.codes.get(setid)
            if code:
                urls.append(self.ALT.format(code=code, num=num.zfill(3) if num.isdigit() else num))
            n404 = 0
            for url in urls:
                try:
                    req = urllib.request.Request(url, headers={"User-Agent": "Mozilla/5.0 (ptcg-play)"})
                    with urllib.request.urlopen(req, timeout=8) as r:
                        data = r.read()
                    with open(f, "wb") as out:
                        out.write(data)
                    break
                except urllib.error.HTTPError as e:
                    if e.code in (403, 404):
                        n404 += 1
                    else:
                        failed = True
                        break
                except Exception:
                    failed = True  # offline: text only (not cached, retried later)
                    break
            if data is not None or failed:
                break
            if n404 == len(urls):
                open(f + ".missing", "w").close()
        if not failed:
            with self.lock:
                self.mem[cid] = data
        return data


class Server:
    def __init__(self, args):
        self.decks = deck_catalog()
        if not self.decks:
            raise SystemExit("no decks in decks/real: run `python -I tools/build_pool.py` (or copy decks/real from the main checkout)")
        self.bots = Bots(args.ckpt, args.device)
        probe = ptcg_py.VecEnv(POOL, [os.path.join(ROOT, self.decks[0]["id"])], n_envs=1, seed=0, max_tokens=self.bots.max_tokens, max_actions=self.bots.max_actions)
        cards = card_db(probe)
        self.cards = json.dumps(cards)
        self.images = Images(cards, os.path.join(_HERE, "cache", "img"))
        if self.bots.has_net:
            t0 = time.time()
            self.bots.evaluator(probe)  # load the model now
            log(f"model {self.bots.ckpt} on {self.bots.device} loaded in {time.time() - t0:.1f}s")
        else:
            log("no checkpoint: only the Rust bots are available")
        del probe
        self.games = {}
        self.lock = threading.Lock()

    def info(self):
        archs = {}
        for d in self.decks:
            archs[d["archetype"]] = archs.get(d["archetype"], 0) + 1
        return {
            "bots": [{"id": k, "name": v, "needs_net": k in ("net", "net_greedy", "search")} for k, v in BOTS.items()],
            "has_net": self.bots.has_net,
            "ckpt": self.bots.ck_info,
            "device": str(self.bots.device) if self.bots.device is not None else None,
            "archetypes": sorted(([a, n] for a, n in archs.items()), key=lambda x: (-x[1], x[0])),
            "n_decks": len(self.decks),
        }

    def new_game(self, opts):
        g = Game(self, opts)
        with self.lock:
            self.games[g.id] = g
            # keep the last few games only
            for k in list(self.games)[:-8]:
                del self.games[k]
        return g


def make_handler(srv):
    class H(BaseHTTPRequestHandler):
        protocol_version = "HTTP/1.1"

        def log_message(self, fmt, *a):
            pass

        def _send(self, code, body, ctype="application/json; charset=utf-8"):
            if isinstance(body, (dict, list)):
                body = json.dumps(body)
            if isinstance(body, str):
                body = body.encode("utf-8")
            self.send_response(code)
            self.send_header("Content-Type", ctype)
            self.send_header("Content-Length", str(len(body)))
            self.send_header("Cache-Control", "no-store")
            self.end_headers()
            self.wfile.write(body)

        def _game(self, gid):
            g = srv.games.get(str(gid))
            if g is None:
                raise KeyError(f"no game {gid}")
            return g

        def do_GET(self):
            u = urlparse(self.path)
            q = parse_qs(u.query)
            try:
                if u.path == "/api/info":
                    return self._send(200, srv.info())
                if u.path == "/api/decks":
                    return self._send(200, srv.decks)
                if u.path == "/api/cards":
                    return self._send(200, srv.cards)
                if u.path == "/api/state":
                    g = self._game(q.get("game", [""])[0])
                    with g.lock:
                        return self._send(200, g.state(int(q.get("since", ["0"])[0])))
                if u.path == "/api/review":
                    # the full record (both hands, the net's top moves) only once the game is over
                    g = self._game(q.get("game", [""])[0])
                    with g.lock:
                        if not g.over:
                            return self._send(403, {"error": "the review opens when the game is over"})
                        recs = []
                        if g.rec_path and os.path.exists(g.rec_path):
                            with open(g.rec_path, encoding="utf-8") as f:
                                recs = [json.loads(x) for x in f if x.strip()]
                        return self._send(200, {"game": g.id, "path": g.rec_path, "records": recs})
                if u.path.startswith("/img/") and u.path.endswith(".png"):
                    data = srv.images.get(int(u.path[5:-4]))
                    if data is None:
                        # 204, not 404: the page falls back to its text frame without a console error
                        self.send_response(204)
                        self.send_header("Cache-Control", "max-age=3600")
                        self.send_header("Content-Length", "0")
                        self.end_headers()
                        return
                    self.send_response(200)
                    self.send_header("Content-Type", "image/png")
                    self.send_header("Content-Length", str(len(data)))
                    self.send_header("Cache-Control", "max-age=86400")
                    self.end_headers()
                    self.wfile.write(data)
                    return
                path = u.path.lstrip("/") or "index.html"
                full = os.path.abspath(os.path.join(STATIC, path))
                if not full.startswith(os.path.abspath(STATIC)) or not os.path.isfile(full):
                    return self._send(404, {"error": "not found"})
                ext = os.path.splitext(full)[1]
                ctype = {".html": "text/html; charset=utf-8", ".js": "text/javascript; charset=utf-8", ".css": "text/css; charset=utf-8", ".svg": "image/svg+xml"}.get(ext, "application/octet-stream")
                with open(full, "rb") as f:
                    return self._send(200, f.read(), ctype)
            except KeyError as e:
                return self._send(404, {"error": str(e)})
            except Exception as e:
                traceback.print_exc()
                return self._send(500, {"error": f"{type(e).__name__}: {e}"})

        def do_POST(self):
            u = urlparse(self.path)
            try:
                n = int(self.headers.get("Content-Length") or 0)
                body = json.loads(self.rfile.read(n) or b"{}")
                if u.path == "/api/new":
                    g = srv.new_game(body)
                    log(f"game {g.id}: {g.human_deck['id']} vs {g.bot_deck['id']} bot={g.bot_kind} seed={g.seed}")
                    with g.lock:
                        return self._send(200, g.state(0, True))
                if u.path == "/api/act":
                    g = self._game(body.get("game"))
                    with g.lock:
                        since = len(g.log)
                        g.steps = []
                        g.act(int(body["action"]))
                        return self._send(200, g.state(since, True))
                if u.path == "/api/resign":
                    g = self._game(body.get("game"))
                    with g.lock:
                        since = len(g.log)
                        g.steps = []
                        g.resign()
                        return self._send(200, g.state(since, True))
                return self._send(404, {"error": "not found"})
            except KeyError as e:
                return self._send(404, {"error": str(e)})
            except ValueError as e:
                return self._send(400, {"error": str(e)})
            except Exception as e:
                traceback.print_exc()
                return self._send(500, {"error": f"{type(e).__name__}: {e}"})

    return H


def default_ckpt():
    for p in (os.path.join(_HERE, "ckpt", "best.pt"), os.path.join(_HERE, "ckpt", "latest.pt"), os.path.join(_PYDIR, "train", "runs", "vast_4090", "best.pt")):
        if os.path.exists(p):
            return p
    return None


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--ckpt", default=default_ckpt(), help="trainer checkpoint (.pt); default py/python/play/ckpt/best.pt")
    ap.add_argument("--port", type=int, default=8765)
    ap.add_argument("--host", default="127.0.0.1")
    ap.add_argument("--device", default="auto", help="auto | cuda | cpu")
    a = ap.parse_args()
    srv = Server(a)
    httpd = ThreadingHTTPServer((a.host, a.port), make_handler(srv))
    log(f"{srv.info()['n_decks']} decks; serving http://{a.host}:{a.port}/  (Ctrl+C to stop)")
    try:
        httpd.serve_forever()
    except KeyboardInterrupt:
        pass


if __name__ == "__main__":
    main()
