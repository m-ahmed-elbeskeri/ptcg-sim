"""Meta-weighted deal for the trainer: env.deck_weights from current top-cut shares.

    python -I tools/meta_weights.py                       # -> py/python/train/configs/meta_weights.json
    python -I tools/meta_weights.py --recent 8 --jp-mix 0.4 --online-mix 0.4 --floor 0.15 --boost Crustle=2 Slowking=1.3

Target share of an archetype = online_mix * (its entry share in the Limitless online fields of
decks/limitless_online/meta.json, tools/fetch_limitless_online.py) + jp_mix * (its share of the Japanese City League top-8s in
decks/limitless_jp/meta.json `shares`, the window tools/fetch_limitless_jp.py fetched) + (1 - jp_mix - online_mix) * (its share of
the published top cut of the `--recent` newest international events in decks/limitless/ that the simulator plays,
i.e. >= 50% of the lists converted to decks/real/). Boosts multiply an archetype's target when its name contains the
key (default: Crustle x2 -- the bot misplays against the wall, incl. Mega Kangaskhan Crustle --, Slowking x1.3), then
the targets are renormalised over the archetypes that have at least one list in decks/real/ (the rest are reported).

Every list in decks/real/ keeps one dealing slot (the floor: the bot still sees every legal list); the meta part
gets `(1 - floor) / floor` times as many slots, spread evenly over an archetype's lists. One pattern per archetype,
`[0-9][0-9]_<Archetype>.txt` (exact archetype, so "Crustle" does not also match "Mega_Kangaskhan_Crustle"), with the
rounded per-list copy count (capped at --max-copies, so an archetype with only 1-2 lists in the pool is dealt less
than its share rather than over-fitting those lists); envutil.make_env reads the file when env.deck_weights is a path. Refresh after every
fetch + tools/build_pool.py run; the printout is the resulting dealt share per archetype.
"""
import argparse
import collections
import glob
import json
import os
import re

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))


def norm(name):
    return re.sub(r"[^A-Za-z0-9]+", "_", name).strip("_")


def arch_of(path):
    m = re.match(r"\d+_(.*)\.(txt|json)$", os.path.basename(path))
    return m.group(1) if m else None


def intl_shares(recent, min_conv=0.5):
    """Share of the published cut over the `recent` newest international events the simulator plays."""
    events = []
    for d in glob.glob(os.path.join(ROOT, "decks", "limitless", "*", "")):
        t = os.path.basename(os.path.dirname(d))
        fs = glob.glob(os.path.join(d, "[0-9]*.json"))
        if not t.isdigit() or not fs:
            continue
        conv = sum(os.path.exists(os.path.join(ROOT, "decks", "real", t, os.path.basename(f)[:-5] + ".txt")) for f in fs)
        if conv >= min_conv * len(fs):
            events.append((int(t), fs))
    events.sort(reverse=True)
    events = events[:recent]
    c = collections.Counter(arch_of(f) for _, fs in events for f in fs)
    n = sum(c.values())
    return {a: k / n for a, k in c.items()}, [t for t, _ in events], n


def jp_shares():
    p = os.path.join(ROOT, "decks", "limitless_jp", "meta.json")
    if not os.path.exists(p):
        return {}, None, 0
    m = json.load(open(p, encoding="utf-8"))
    c = collections.Counter()
    for a, k in m.get("shares", {}).items():
        c[norm(a)] += k
    n = sum(c.values())
    return ({a: k / n for a, k in c.items()} if n else {}), m.get("since"), n


def online_shares():
    p = os.path.join(ROOT, "decks", "limitless_online", "meta.json")
    if not os.path.exists(p):
        return {}, None, 0
    m = json.load(open(p, encoding="utf-8"))
    return {a: g["share"] for a, g in m.get("archetypes", {}).items()}, f"{m.get('since')}..{m.get('until')}", m.get("players", 0)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", default="py/python/train/configs/meta_weights.json")
    ap.add_argument("--recent", type=int, default=8, help="newest international events used")
    ap.add_argument("--jp-mix", type=float, default=0.4, help="weight of the Japanese top-8 shares")
    ap.add_argument("--online-mix", type=float, default=0.4,
                    help="weight of the Limitless online entry shares (decks/limitless_online/meta.json); the rest: intl cuts")
    ap.add_argument("--floor", type=float, default=0.15, help="fraction of dealing slots that are the 1-per-list floor")
    ap.add_argument("--boost", nargs="*", default=["Crustle=2", "Slowking=1.3"], help="SUBSTRING=factor on archetype names")
    ap.add_argument("--show", type=int, default=15)
    ap.add_argument("--max-copies", type=int, default=40,
                    help="cap on one list's copies (an archetype with 2 lists cannot take 5%% of the deal on those 2 lists)")
    a = ap.parse_args()

    lists = collections.defaultdict(list)
    for p in glob.glob(os.path.join(ROOT, "decks", "real", "**", "*.txt"), recursive=True):
        ar = arch_of(p)
        if ar:
            lists[ar].append(p)
    N = sum(len(v) for v in lists.values())
    if not N:
        raise SystemExit("no decks/real lists: run python -I tools/build_pool.py first")
    si, ev, ni = intl_shares(a.recent)
    sj, since, nj = jp_shares()
    so, owin, no = online_shares()
    mix = a.jp_mix if sj else 0.0
    omix = a.online_mix if so else 0.0
    if mix + omix > 1:
        mix, omix = mix / (mix + omix), omix / (mix + omix)
    tgt = collections.Counter()
    for ar, s in si.items():
        tgt[ar] += (1 - mix - omix) * s
    for ar, s in sj.items():
        tgt[ar] += mix * s
    for ar, s in so.items():
        tgt[ar] += omix * s
    boosts = [(b.split("=")[0], float(b.split("=")[1])) for b in a.boost]
    for ar in tgt:
        for key, f in boosts:
            if key in ar:
                tgt[ar] *= f
    missing = {ar: s for ar, s in tgt.items() if ar not in lists}
    tgt = {ar: s for ar, s in tgt.items() if ar in lists}
    z = sum(tgt.values())
    tgt = {ar: s / z for ar, s in tgt.items()}
    S = N * (1 - a.floor) / a.floor  # meta slots
    weights = {}
    for ar, s in sorted(tgt.items(), key=lambda x: -x[1]):
        w = min(a.max_copies, 1 + S * s / len(lists[ar]))
        if round(w) > 1:
            weights[f"[0-9][0-9]_{ar}.txt"] = int(round(w))
    # resulting dealt shares
    slots = {ar: len(ps) * weights.get(f"[0-9][0-9]_{ar}.txt", 1) for ar, ps in lists.items()}
    T = sum(slots.values())
    out = {"_info": {"generator": "tools/meta_weights.py", "jp_since": since, "jp_top8_placings": nj, "jp_mix": mix, "online": owin, "online_players": no, "online_mix": omix,
                     "intl_events": ev, "intl_lists": ni, "floor": a.floor, "boost": a.boost, "decks": N, "slots": T,
                     "dropped_no_lists": {k: round(v, 4) for k, v in sorted(missing.items(), key=lambda x: -x[1])},
                     "dealt_share_top": {ar: round(slots[ar] / T, 4) for ar in sorted(slots, key=lambda x: -slots[x])[:30]}}}
    out.update(weights)
    path = os.path.join(ROOT, a.out)
    with open(path, "w", encoding="utf-8") as f:
        json.dump(out, f, indent=1)
    print(f"{N} lists in decks/real, {len(lists)} archetypes; JP top-8 since {since} ({nj} placings, mix {mix}); "
          f"intl events {ev} ({ni} lists); online {owin} ({no} players, mix {omix})")
    if missing:
        print("meta archetypes without a list in decks/real (dropped):",
              ", ".join(f"{k} {100 * v:.1f}%" for k, v in sorted(missing.items(), key=lambda x: -x[1])[:10]))
    print(f"{len(weights)} archetype patterns, {T} dealing slots (floor {N}); dealt share (target):")
    for ar in sorted(slots, key=lambda x: -slots[x])[:a.show]:
        print(f"  {ar:36s} {100 * slots[ar] / T:5.1f}%  ({100 * tgt.get(ar, 0):4.1f}%)  {len(lists[ar])} lists x{slots[ar] // len(lists[ar])}")
    for key in ("Crustle", "Slowking", "Rocket_s_Honchkrow", "Rocket_s_Mewtwo"):
        tot = sum(v for ar, v in slots.items() if key in ar)
        print(f"  all *{key}*: {100 * tot / T:.1f}%")
    print(f"wrote {os.path.relpath(path, ROOT)}")


if __name__ == "__main__":
    main()
