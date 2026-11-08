"""Head-to-head match diagnostics: what does player A do differently when it beats player B?

play_match(net_a, net_b, cfg_env, games) plays A against B (both seats, alternating per env, both
policies sampled) and returns one dict per finished game with public per-side statistics read from
the observations both nets get (every decision of both seats is a Python row here, no bots):

    turns, a_win (1 / 0 / 0.5), a_first (A went first), a_deck / b_deck (deck file stems),
    per side x in {a, b}:
      x_prizes      prizes taken (6 - prizes left at that side's last view; the final KO is not seen,
                    so the winner's count is usually 1-2 short of 6)
      x_deck_end    cards left in deck at the last view
      x_hand_mean   mean hand size over the side's decisions
      x_inplay_mean mean Pokémon in play (Active + Bench) over the side's decisions
      x_<verb>      decisions of each verb (attack, end_turn, retreat, trainer, ability, evolve,
                    attach, play_basic, pick, ...)
    loss_type       how the loser lost, from its last view: "deckout" (deck 0), "prizes" (winner had
                    <= 2 prizes left), "no_pokemon" (loser had <= 1 Pokémon in play), "turn_limit"
                    (max-turns fraction ~0), else "other"; "draw" for draws

summarize(rows) aggregates (means per side, win rate with a 95% Wilson interval, loss types, win rate by
A's / B's deck). compare(exp_rows, base_rows) prints exploiter-vs-main next to main-vs-main so the
exploited behaviour stands out (e.g. the main decking out, passing without attacking, a thin bench).

    python -I py/python/train/diag.py --a runs/exploit/latest.pt --b ../../../py/python/train/runs/long/latest.pt --games 512
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))  # python -I drops the script dir
import envutil  # noqa: F401,E402

import collections  # noqa: E402
import math  # noqa: E402

import numpy as np  # noqa: E402
import torch  # noqa: E402

from envutil import LAYOUT, make_env, sample_masked, trimmed, wilson  # noqa: E402

VERB_NAMES = LAYOUT["verbs"]
SHOW_VERBS = ("attack", "end_turn", "retreat", "trainer", "ability", "evolve", "attach", "play_basic", "pick", "promote")
P_PRIZE, P_HAND, P_DECK, P_INPLAY = 0, 1, 2, 4  # PLAYER tok_float fields
N_SLOTS = LAYOUT["N_SLOTS"]


def _fwd(net, x, rows, device):
    r = torch.from_numpy(rows).to(device)
    xs = trimmed(*(t[r] for t in x))
    with torch.autocast(device.type, dtype=torch.bfloat16, enabled=device.type == "cuda"):
        logits, _, _ = net(*xs)
    return sample_masked(logits)


@torch.no_grad()
def play_match(net_a, net_b, cfg_env, games=256, n_envs=128, device=None, seed=777, env=None):
    device = device or torch.device("cuda" if torch.cuda.is_available() else "cpu")
    own = env is None
    if own:
        env = make_env(cfg_env, n_envs=min(n_envs, games), seed=seed)
    N = env.n_envs
    env.set_bot(0, None)
    env.set_bot(1, None)
    env.reset()
    net_a.eval()
    net_b.eval()
    deck_names = [os.path.splitext(os.path.basename(p))[0] for p in env.deck_paths]
    quota = math.ceil(games / N)
    got = np.zeros(N, np.int64)
    a_seat = np.arange(N) % 2
    nv = len(VERB_NAMES)
    # per env, per seat accumulators
    verbs = np.zeros((N, 2, nv), np.int64)
    ndec = np.zeros((N, 2), np.int64)
    hand_sum = np.zeros((N, 2))
    inplay_sum = np.zeros((N, 2))
    last = np.zeros((N, 2, 3))  # prizes left, deck, in play (from the latest view of either seat)
    first = np.full(N, -1, np.int64)  # seat that went first
    turns_left = np.ones(N)
    rows = []
    decks = np.asarray(env.deck_ids()).reshape(N, 2).copy()
    while (got < quota).any():
        obs = env.observe()
        seat = obs["seat"].astype(np.int64)
        ar = np.arange(N)
        tf = obs["tok_float"]
        me, op = tf[:, 1], tf[:, 2]  # PLAYER(me), PLAYER(opp)
        last[ar, seat, 0] = np.rint(me[:, P_PRIZE] * 6)
        last[ar, seat, 1] = np.rint(me[:, P_DECK] * 30)
        last[ar, seat, 2] = np.rint(me[:, P_INPLAY] * N_SLOTS)
        last[ar, 1 - seat, 0] = np.rint(op[:, P_PRIZE] * 6)
        last[ar, 1 - seat, 1] = np.rint(op[:, P_DECK] * 30)
        last[ar, 1 - seat, 2] = np.rint(op[:, P_INPLAY] * N_SLOTS)
        ndec[ar, seat] += 1
        hand_sum[ar, seat] += me[:, P_HAND] * 10
        inplay_sum[ar, seat] += me[:, P_INPLAY] * N_SLOTS
        went_first = tf[:, 0, 1] > 0.5
        f = first < 0
        first[f] = np.where(went_first[f], seat[f], 1 - seat[f])
        turns_left = tf[:, 0, 19]
        x = [torch.from_numpy(obs[k]).to(device) for k in ("tok_int", "tok_float", "tok_len", "act_int", "act_float", "act_mask", "n_actions")]
        act = torch.zeros(N, dtype=torch.long, device=device)
        ra = np.nonzero(seat == a_seat)[0]
        rb = np.nonzero(seat != a_seat)[0]
        if len(ra):
            act[torch.from_numpy(ra).to(device)] = _fwd(net_a, x, ra, device)
        if len(rb):
            act[torch.from_numpy(rb).to(device)] = _fwd(net_b, x, rb, device)
        act_np = act.cpu().numpy()
        vb = obs["act_int"][ar, act_np, 0]
        verbs[ar, seat, vb] += 1
        out = env.step(act_np)
        done = out["done"]
        for i in np.nonzero(done)[0]:
            if got[i] < quota:
                got[i] += 1
                sa = int(a_seat[i])
                w = int(out["winner"][i])
                r = {"turns": int(out["turns"][i]), "a_win": 0.5 if w == 2 else float(w == sa), "a_first": float(first[i] == sa),
                     "a_deck": deck_names[decks[i, sa]], "b_deck": deck_names[decks[i, 1 - sa]]}
                for side, s in (("a", sa), ("b", 1 - sa)):
                    r[f"{side}_prizes"] = 6 - last[i, s, 0]
                    r[f"{side}_deck_end"] = last[i, s, 1]
                    r[f"{side}_hand_mean"] = hand_sum[i, s] / max(ndec[i, s], 1)
                    r[f"{side}_inplay_mean"] = inplay_sum[i, s] / max(ndec[i, s], 1)
                    r[f"{side}_decisions"] = int(ndec[i, s])
                    for vi, vn in enumerate(VERB_NAMES):
                        if vn in SHOW_VERBS:
                            r[f"{side}_{vn}"] = int(verbs[i, s, vi])
                if w == 2:
                    lt = "draw"
                else:
                    lo, wi = 1 - w, w
                    if last[i, lo, 1] == 0:
                        lt = "deckout"
                    elif last[i, wi, 0] <= 2:
                        lt = "prizes"
                    elif last[i, lo, 2] <= 1:
                        lt = "no_pokemon"
                    elif turns_left[i] < 0.03:
                        lt = "turn_limit"
                    else:
                        lt = "other"
                r["loss_type"] = lt
                r["loser"] = "draw" if w == 2 else ("a" if w != sa else "b")
                rows.append(r)
            a_seat[i] = 1 - a_seat[i]  # alternate A's seat per env
            verbs[i] = 0
            ndec[i] = 0
            hand_sum[i] = 0
            inplay_sum[i] = 0
            last[i] = 0
            first[i] = -1
        if done.any():
            decks = np.asarray(env.deck_ids()).reshape(N, 2).copy()
    if not own:
        env.reset()
    return rows


def summarize(rows):
    n = len(rows)
    if n == 0:
        return {"games": 0}
    s = {"games": n}
    w = sum(r["a_win"] for r in rows)
    s["win"], s["lo"], s["hi"] = wilson(w, n)
    keys = [k for k in rows[0] if k[:2] in ("a_", "b_") and k not in ("a_deck", "b_deck", "a_win")]
    for k in ["turns"] + keys:
        s[k] = float(np.mean([r[k] for r in rows]))
    fw = [r["a_win"] for r in rows if r["a_first"] > 0.5]
    sw = [r["a_win"] for r in rows if r["a_first"] < 0.5]
    s["a_win_first"] = float(np.mean(fw)) if fw else float("nan")
    s["a_win_second"] = float(np.mean(sw)) if sw else float("nan")
    lt = collections.Counter((r["loser"], r["loss_type"]) for r in rows)
    s["losses"] = {f"{lo}:{t}": c / n for (lo, t), c in sorted(lt.items())}
    by_a = collections.defaultdict(list)
    by_b = collections.defaultdict(list)
    for r in rows:
        by_a[r["a_deck"]].append(r["a_win"])
        by_b[r["b_deck"]].append(r["a_win"])
    s["by_a_deck"] = {d: (float(np.mean(v)), len(v)) for d, v in by_a.items()}
    s["by_b_deck"] = {d: (float(np.mean(v)), len(v)) for d, v in by_b.items()}
    return s


def compare(exp, base, a_name="exploiter", b_name="main", top=6):
    """Text report: exploiter-vs-main next to main-vs-main (the 'a' side of the baseline is a main
    copy, so a/b there are the same policy and the difference shows the exploiter's effect)."""
    L = []
    L.append(f"{a_name} vs {b_name}: {100 * exp['win']:.1f}% [{100 * exp['lo']:.1f}, {100 * exp['hi']:.1f}] n={exp['games']}   "
             f"(baseline {b_name} vs {b_name}: {100 * base['win']:.1f}% [{100 * base['lo']:.1f}, {100 * base['hi']:.1f}] n={base['games']})")
    L.append(f"  win going first {100 * exp['a_win_first']:.0f}% / second {100 * exp['a_win_second']:.0f}%   "
             f"turns {exp['turns']:.1f} (baseline {base['turns']:.1f})")
    L.append(f"  {'per game':<16}{a_name:>10}{b_name:>10}   | base a  base b")
    ks = ["prizes", "deck_end", "hand_mean", "inplay_mean", "decisions"] + list(SHOW_VERBS)
    for k in ks:
        ka, kb = f"a_{k}", f"b_{k}"
        if ka in exp:
            L.append(f"  {k:<16}{exp[ka]:10.2f}{exp[kb]:10.2f}   | {base[ka]:6.2f}  {base[kb]:6.2f}")
    L.append("  how games end (loser:type, share of games):")
    keys = sorted(set(exp["losses"]) | set(base["losses"]))
    for k in keys:
        L.append(f"    {k:<20} {100 * exp['losses'].get(k, 0):5.1f}%   baseline {100 * base['losses'].get(k, 0):5.1f}%")

    def decks(d, title):
        items = sorted(((v[0], v[1], k) for k, v in d.items() if v[1] >= 5), reverse=True)
        if items:
            L.append(f"  {title} (win %, games): " + ", ".join(f"{k} {100 * p:.0f}% ({c})" for p, c, k in items[:top]))
            L.append("     ... worst: " + ", ".join(f"{k} {100 * p:.0f}% ({c})" for p, c, k in items[-3:]))

    decks(exp["by_a_deck"], f"{a_name} by its own deck")
    decks(exp["by_b_deck"], f"{a_name} by {b_name}'s deck")
    return "\n".join(L)


def load_net(path, env, device):
    from model import build_model

    ck = torch.load(path, map_location="cpu", weights_only=False)
    net = build_model(env, LAYOUT, ck["cfg"]).to(device)
    net.load_state_dict({k: v.float() if v.is_floating_point() else v for k, v in ck["model"].items()})
    net.eval()
    return net, ck


def main():
    import argparse

    ap = argparse.ArgumentParser()
    ap.add_argument("--a", required=True)
    ap.add_argument("--b", required=True)
    ap.add_argument("--games", type=int, default=512)
    ap.add_argument("--envs", type=int, default=128)
    a = ap.parse_args()
    dev = torch.device("cuda" if torch.cuda.is_available() else "cpu")
    env = make_env({}, n_envs=a.envs, seed=4242)
    na, _ = load_net(a.a, env, dev)
    nb, _ = load_net(a.b, env, dev)
    e = summarize(play_match(na, nb, {}, a.games, device=dev, env=env))
    b = summarize(play_match(nb, nb, {}, a.games, device=dev, env=env))
    print(compare(e, b))


if __name__ == "__main__":
    main()
