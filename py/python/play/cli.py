"""Text client for the play server (py/python/play/server.py): play the bot from a terminal or an agent.

    python -I py/python/play/cli.py new --you DECK_PATH --bot-deck DECK_PATH [--bot net|search|...] [--sims 128] [--seed N]
    python -I py/python/play/cli.py act GAME I        # play legal action i, then print what the bot did and your view
    python -I py/python/play/cli.py show GAME         # print the current view again
    python -I py/python/play/cli.py card NAME         # printed text of a card (substring match)
    python -I py/python/play/cli.py resign GAME

Server: --url (default http://127.0.0.1:8771). The human seat only ever sees its own view (no hidden information).
"""
import argparse
import json
import sys
import urllib.request

URL = "http://127.0.0.1:8771"


def call(path, body=None):
    req = urllib.request.Request(URL + path, data=None if body is None else json.dumps(body).encode(),
                                 headers={"Content-Type": "application/json"}, method="GET" if body is None else "POST")
    with urllib.request.urlopen(req, timeout=600) as r:
        return json.loads(r.read().decode())


def mon(p):
    if p.get("face_down"):
        return "(face down)"
    en = ",".join(e if isinstance(e, str) else str(e.get("type", e)) for e in p.get("energy", [])) or "-"
    tools = ",".join(t.get("name", "?") if isinstance(t, dict) else str(t) for t in p.get("tools", []))
    st = ",".join(p.get("status", []))
    atk = "; ".join(f"{a['name']} {a.get('damage', '')} [{'/'.join(a.get('cost', []))}]{' OK' if a.get('usable') else ''}" for a in p.get("attacks", []))
    ab = p.get("ability") or {}
    abs_ = f" | ability {ab.get('name')}{' (usable)' if ab.get('usable') else ''}{' (used)' if ab.get('used') else ''}" if ab else ""
    return (f"{p['card']['name']} {p.get('hp_left')}/{p.get('hp')}hp energy[{en}]" + (f" tools[{tools}]" if tools else "")
            + (f" status[{st}]" if st else "") + f" retreat {p.get('retreat')} weak {p.get('weakness')} | {atk}{abs_}")


def side(s, who):
    out = [f"== {who}: prizes left {s['prizes_left']}, deck {s['deck_count']}, hand {s['hand_count']}"
           + (", supporter played" if s.get("supporter_played") else "") + (", energy attached" if s.get("energy_attached") else "")
           + (", retreated" if s.get("retreated") else "")]
    for p in s.get("pokemon", []):
        out.append(("  ACTIVE " if p.get("active") else "  bench  ") + mon(p))
    if s.get("hand"):
        out.append("  hand: " + ", ".join(c["name"] for c in s["hand"]))
    if s.get("discard"):
        names = [c["name"] if isinstance(c, dict) else str(c) for c in s["discard"]]
        out.append(f"  discard ({len(names)}): " + ", ".join(names))
    return out


def show(g, since=None):
    v = g["view"]
    lines = []
    steps = g.get("steps") or []
    for st in steps:
        lg = st.get("log") or {}
        if lg.get("who") == "bot":
            lines.append(f"  BOT: {lg.get('text')}")
        elif lg.get("who") == "sys":
            lines.append(f"  SYS: {lg.get('text')}")
    if lines:
        print("-- moves since your last action:")
        print("\n".join(lines))
    print(f"\n### game {g['game']}  turn {v.get('turn')}  phase {v.get('phase')}  stadium {v.get('stadium')}")
    print("\n".join(side(v["opp"], "OPPONENT (bot)")))
    print("\n".join(side(v["you"], "YOU")))
    if v.get("looking_at"):
        print("looking at:", json.dumps(v["looking_at"])[:600])
    if v.get("prompt"):
        print("PROMPT:", v["prompt"].get("text"))
    if g.get("over") or v.get("over"):
        w = v.get("winner")  # bot_win is the bot's value estimate (P(bot wins)), not the result
        res = "YOU WIN" if w == v["you"]["seat"] else ("BOT WINS" if w == v["opp"]["seat"] else "draw / unknown")
        print("GAME OVER:", res, json.dumps(g.get("final"))[:400])
        return
    print("LEGAL ACTIONS:")
    for a in v.get("actions", []):
        print(f"  [{a['i']}] {a['text']}")


def main():
    global URL
    ap = argparse.ArgumentParser()
    ap.add_argument("--url", default=URL)
    sub = ap.add_subparsers(dest="cmd", required=True)
    n = sub.add_parser("new")
    n.add_argument("--you", required=True)
    n.add_argument("--bot-deck", required=True)
    n.add_argument("--bot", default="net")
    n.add_argument("--sims", type=int, default=128)
    n.add_argument("--seed", type=int, default=None)
    a = sub.add_parser("act")
    a.add_argument("game")
    a.add_argument("i", type=int)
    s = sub.add_parser("show")
    s.add_argument("game")
    c = sub.add_parser("card")
    c.add_argument("name")
    r = sub.add_parser("resign")
    r.add_argument("game")
    o = ap.parse_args()
    URL = o.url
    if o.cmd == "new":
        body = {"you_deck": o.you, "bot_deck": o.bot_deck, "bot": o.bot, "sims": o.sims, "seat": "random", "first": "random"}
        if o.seed is not None:
            body["seed"] = o.seed
        show(call("/api/new", body))
    elif o.cmd == "act":
        show(call("/api/act", {"game": o.game, "action": o.i}))
    elif o.cmd == "show":
        g = call(f"/api/state?game={o.game}")
        g.setdefault("game", o.game)
        g["steps"] = []
        show(g)
    elif o.cmd == "card":
        cards = call("/api/cards")
        items = cards.values() if isinstance(cards, dict) else cards
        hits = [x for x in items if o.name.lower() in str(x.get("name", "")).lower()]
        for x in hits[:4]:
            print(json.dumps(x, ensure_ascii=False)[:1500])
    elif o.cmd == "resign":
        print(json.dumps(call("/api/resign", {"game": o.game}))[:400])


if __name__ == "__main__":
    sys.exit(main())
