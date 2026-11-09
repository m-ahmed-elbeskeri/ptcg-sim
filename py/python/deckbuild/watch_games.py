"""Watch network-piloted games of one matchup and keep a readable log of every decision.

    python -I py/python/deckbuild/watch_games.py --ckpt CKPT --a decks/real/559/02_Crustle.txt \
        --b decks/real/583/01_Dragapult.txt --games 20 --out logs/crustle_vs_dragapult.jsonl [--metrics crustle]

Each game is played with the same raw-policy sampling as `arena.py` (Gumbel, temperature 1), both seats piloted by
the net; half the games put deck A in seat 0. One JSON line per game: winner seat, deck per seat, turns, and the
decision list `[turn, seat, prizes_left_seat0, prizes_left_seat1, chosen action text, n_legal(, attacks on offer)]`
(the 7th field only when an attack is legal). Used for the
meta-check follow-up (decks/meta_check/pilot_audit.md).

`play_logged()` and `pilot_metrics()` are shared with the trainer's behaviour eval (py/python/train/behaviour.py):
the pilot-audit indicators (ex attacks into an Active Crustle, Seek Inspiration uses, Rocket Feathers sizing,
Gemstone Mimicry copy rate) from a list of logged games. `--metrics KIND` prints them for a log (KIND: crustle,
slowking, honchkrow; deck A must be that archetype); `--from-log FILE.jsonl[.gz]` recomputes them without playing.
"""
import argparse
import gzip
import json
import os
import sys

_HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, _HERE)

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(_HERE)))


def play_logged(env, act_fn, n, seed, deck_a=0, deck_b=1):
    """Play n games of deck index deck_a vs deck_b on `env` (a VecEnv whose deck list holds both; half the games put
    A in seat 0), every decision chosen by act_fn(obs, rows) -> actions for the numpy `rows`. Returns one dict per
    game: game, a_seat, winner, a_won, turns, log (rows as in the module docstring). Uses (and clears) the env's
    match queue."""
    import numpy as np
    from envutil import ptcg_py

    matches = [(k, deck_a if k % 2 == 0 else deck_b, deck_b if k % 2 == 0 else deck_a, int(seed * 1000 + k // 2))
               for k in range(n)]
    ptcg_py.schedule(env, matches, restart=True)
    logs = {k: [] for k in range(n)}
    res = {}
    mids = np.asarray(ptcg_py.match_ids(env))
    guard = 0
    while len(res) < n:
        guard += 1
        if guard > 20000:  # a stuck game must not hang the trainer
            break
        obs = env.observe()
        rows = np.nonzero(mids >= 0)[0]
        act = np.zeros(env.n_envs, np.int64)
        if len(rows):
            act[rows] = act_fn(obs, rows)
        hl = env.hidden_labels(8)
        for i in rows:
            m = int(mids[i])
            if m in res:
                continue
            desc = env.describe_actions(int(i))
            seat = int(hl["seat"][i])
            mine, theirs = int(hl["my_prize_n"][i]), int(hl["opp_prize_n"][i])
            pz = (mine, theirs) if seat == 0 else (theirs, mine)
            turn = int(round(float(obs["tok_float"][i, 0, 0]) * 50))
            a = int(act[i])
            row = [turn, seat, pz[0], pz[1], desc[a] if a < len(desc) else f"#{a}", len(desc)]
            if any(" attacks with " in d for d in desc):
                # the attacks on offer (to see what the pilot passed up)
                row.append([d for d in desc if " attacks with " in d])
            logs[m].append(row)
        out = env.step(act)
        for i in np.nonzero(out["done"] & (mids >= 0))[0]:
            m = int(mids[i])
            if m not in res:
                res[m] = (int(out["winner"][i]), int(out["turns"][i]))
        mids = np.asarray(ptcg_py.match_ids(env))
        if not (mids >= 0).any() and ptcg_py.pending(env) == 0:
            break
    ptcg_py.unschedule(env)
    games = []
    for k in range(n):
        a_seat = 0 if k % 2 == 0 else 1
        w, t = res.get(k, (-1, 0))
        games.append(dict(game=k, a_seat=a_seat, winner=w, a_won=int(w == a_seat), turns=t, log=logs[k]))
    return games


# ---------------------------------------------------------------------------- pilot-audit indicators
def _attack(text):
    """'X attacks with Y -> Z' -> (X, Y, Z) or None."""
    if " attacks with " not in text:
        return None
    x, rest = text.split(" attacks with ", 1)
    y, _, z = rest.partition(" -> ")
    return x.strip(), y.strip(), z.strip()


def pilot_metrics(games, kind):
    """The pilot-audit numbers for logged games whose deck A is the `kind` archetype (vs any deck B):
    crustle:   B's attacks, share of them made by a Pokemon ex into an Active Crustle (0 damage), the same share of
               B's ex attacks only (ex_attacks_wasted; audit 62 / 108 = 0.57),
               share of B's Boss's Orders that targeted Crustle, A's win rate.
    slowking:  Seek Inspiration uses / offers per game (audit: 0 / 0), Slowking + Slowpoke discarded by A per game
               (audit ~1.7), A's win rate.
    honchkrow: Rocket Feathers uses per game, Team Rocket Supporters discarded per use (into ex / non-ex targets),
               share of uses into an ex with <= 3 discards (<= 180, no KO on a 320-HP ex) and into a non-ex with >= 4
               (overkill), Gemstone Mimicry used / offered (audit 3 / 29), A's win rate.
    Every key is prefixed with the kind. Rates are '' when undefined (no events)."""
    n = len(games)
    m = {f"{kind}_games": n, f"{kind}_win": sum(g["a_won"] for g in games) / n if n else ""}

    def rate(a, b):
        return a / b if b else ""

    if kind == "crustle":
        att = ex_att = ex_c = boss = boss_c = 0
        for g in games:
            b = 1 - g["a_seat"]
            for r in g["log"]:
                if r[1] != b:
                    continue
                at = _attack(r[4])
                if at:
                    att += 1
                    if at[0].endswith(" ex"):
                        ex_att += 1
                        ex_c += at[2].startswith("Crustle")
                elif r[4].startswith("plays Boss's Orders on "):
                    boss += 1
                    boss_c += r[4].endswith("on Crustle")
        m.update({f"{kind}_opp_attacks": att, f"{kind}_ex_into_crustle": rate(ex_c, att),
                  f"{kind}_ex_attacks_wasted": rate(ex_c, ex_att), f"{kind}_boss": boss,
                  f"{kind}_boss_on_crustle": rate(boss_c, boss)})
    elif kind == "slowking":
        used = offered = disc = 0
        for g in games:
            a = g["a_seat"]
            for r in g["log"]:
                if r[1] != a:
                    continue
                if len(r) > 6 and any("Seek Inspiration" in d for d in r[6]):
                    offered += 1
                at = _attack(r[4])
                if at and at[1] == "Seek Inspiration":
                    used += 1
                if r[4] in ("discards Slowking", "discards Slowpoke"):
                    disc += 1
        m.update({f"{kind}_seek_per_game": rate(used, n), f"{kind}_seek_offered_per_game": rate(offered, n),
                  f"{kind}_engine_discards_per_game": rate(disc, n)})
    elif kind == "honchkrow":
        uses = ex_uses = ex_low = nx_uses = nx_high = 0
        d_ex = d_nx = 0
        mim_off = mim_used = 0
        for g in games:
            a = g["a_seat"]
            L = g["log"]
            for i, r in enumerate(L):
                if r[1] != a:
                    continue
                if len(r) > 6 and any("Gemstone Mimicry" in d for d in r[6]):
                    mim_off += 1
                at = _attack(r[4])
                if not at:
                    continue
                if at[1] == "Gemstone Mimicry":
                    mim_used += 1
                if at[1] != "Rocket Feathers":
                    continue
                k = 0
                for rr in L[i + 1:]:
                    if rr[1] != a or rr[0] != r[0] or not rr[4].startswith("discards Team Rocket's"):
                        break
                    k += 1
                uses += 1
                if at[2].endswith(" ex"):
                    ex_uses += 1
                    d_ex += k
                    ex_low += k <= 3
                else:
                    nx_uses += 1
                    d_nx += k
                    nx_high += k >= 4
        m.update({f"{kind}_rf_per_game": rate(uses, n), f"{kind}_rf_discards_ex": rate(d_ex, ex_uses),
                  f"{kind}_rf_discards_nonex": rate(d_nx, nx_uses), f"{kind}_rf_ex_short": rate(ex_low, ex_uses),
                  f"{kind}_rf_nonex_overkill": rate(nx_high, nx_uses), f"{kind}_mimicry_offered": mim_off,
                  f"{kind}_mimicry_rate": rate(mim_used, mim_off)})
    else:
        raise ValueError(f"unknown metrics kind {kind}")
    return m


def read_log(path):
    op = gzip.open if path.endswith(".gz") else open
    with op(path, "rt", encoding="utf-8") as f:
        return [json.loads(line) for line in f if line.strip()]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--ckpt")
    ap.add_argument("--a")
    ap.add_argument("--b")
    ap.add_argument("--games", type=int, default=20)
    ap.add_argument("--seed", type=int, default=7)
    ap.add_argument("--pool", default=os.path.join(ROOT, "data", "real_cards.json"))
    ap.add_argument("--out")
    ap.add_argument("--metrics", choices=["crustle", "slowking", "honchkrow"], help="print the pilot-audit indicators")
    ap.add_argument("--from-log", help="compute --metrics from an existing log instead of playing")
    args = ap.parse_args()
    if args.from_log:
        print(json.dumps(pilot_metrics(read_log(args.from_log), args.metrics or "crustle"), indent=1))
        return
    if not (args.ckpt and args.a and args.b and args.out):
        ap.error("--ckpt, --a, --b and --out are required (or --from-log)")

    from arena import Arena, ptcg_py

    dt = ptcg_py.DeckTools(args.pool)
    decks = [sorted(dt.load(p)) for p in (args.a, args.b)]
    n = args.games
    ar = Arena(args.pool, args.ckpt, args.a, n_envs=n, seed=args.seed, max_batch=256)
    ar.set_decks(decks)
    games = play_logged(ar.env, ar._net_act, n, args.seed)
    os.makedirs(os.path.dirname(os.path.abspath(args.out)), exist_ok=True)
    names = [os.path.basename(args.a), os.path.basename(args.b)]
    with open(args.out, "w", encoding="utf-8") as f:
        for g in games:
            g = dict(g)
            log = g.pop("log")
            f.write(json.dumps(dict(game=g["game"], deck_seat0=names[0] if g["a_seat"] == 0 else names[1], a_seat=g["a_seat"],
                                    winner=g["winner"], a_won=g["a_won"], turns=g["turns"], log=log), ensure_ascii=False) + "\n")
    wins = sum(g["a_won"] for g in games)
    print(f"{names[0]} vs {names[1]}: A won {wins}/{n}")
    if args.metrics:
        print(json.dumps(pilot_metrics(games, args.metrics), indent=1))


if __name__ == "__main__":
    main()
