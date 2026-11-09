"""End-to-end check of the play server (py/python/play/server.py) over HTTP: the static page loads, and
full games against several bot kinds run to the end with random human actions, without errors.

    python -I py/python/play/server.py --port 8766 &      # then
    python -I py/tests/play_check.py --url http://127.0.0.1:8766 [--games 6] [--bots net,heuristic,search]

Also checks per response: the opponent's hand is never listed (also in the playback `steps`), the action indices are 0..n-1, the bot win
estimate is in [0, 1], and the game ends with a result and reason.
"""
import argparse
import json
import random
import re
import time
import urllib.request


def get(url):
    with urllib.request.urlopen(url, timeout=600) as r:
        return r.status, r.headers.get("Content-Type", ""), r.read()


def post(url, body):
    req = urllib.request.Request(url, data=json.dumps(body).encode(), headers={"Content-Type": "application/json"}, method="POST")
    with urllib.request.urlopen(req, timeout=600) as r:
        return json.loads(r.read())


def check_state(st, acted=False):
    v = st["view"]
    assert v["opp"]["hand"] is None, "opponent hand leaked"
    # playback steps: one per move of the request (the human's first), each with the human's view
    steps = st.get("steps")
    assert isinstance(steps, list), "no steps"
    if acted:
        assert steps and steps[0]["log"]["who"] == "you", steps[:1]
    for s in steps:
        assert s["log"]["who"] in ("you", "bot", "sys") and s["log"]["text"]
        sv = s["view"]
        assert sv["opp"]["hand"] is None, "opponent hand leaked in a step"
        assert sv["seat"] == v["seat"]
        if not sv["over"] and sv["phase"] == "setup":
            assert all(p.get("face_down") for p in sv["opp"]["pokemon"]), "setup Pokémon not face down"
    if steps and not st["over"]:
        assert steps[-1]["view"]["turn"] == v["turn"]
    assert [a["i"] for a in v["actions"]] == list(range(len(v["actions"])))
    if st["bot_win"] is not None:
        assert 0.0 <= st["bot_win"] <= 1.0
    if not st["over"]:
        assert v["you_act"] and v["actions"], "server returned while the human cannot act"


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--url", default="http://127.0.0.1:8765")
    ap.add_argument("--games", type=int, default=6)
    ap.add_argument("--bots", default="net,heuristic,search,net_greedy,greedy,random")
    ap.add_argument("--sims", type=int, default=32)
    ap.add_argument("--seed", type=int, default=0)
    a = ap.parse_args()
    u = a.url.rstrip("/")

    # static page and assets
    s, ct, body = get(u + "/")
    html = body.decode()
    assert s == 200 and "text/html" in ct and "<title>" in html, "index.html"
    for ref in re.findall(r'(?:src|href)="([^"]+\.(?:js|css))"', html):
        s, ct, b = get(f"{u}/{ref}")
        assert s == 200 and len(b) > 100, ref
    print("static: index.html + assets OK")
    s, _, b = get(u + "/api/info")
    info = json.loads(b)
    cards = json.loads(get(u + "/api/cards")[2])
    decks = json.loads(get(u + "/api/decks")[2])
    print(f"info: has_net={info['has_net']} device={info['device']} {len(info['archetypes'])} archetypes, {len(decks)} decks, {len(cards)} cards, "
          f"{sum(1 for c in cards if c.get('text'))} with text")

    rng = random.Random(a.seed)
    bots = a.bots.split(",")
    results = []
    for k in range(a.games):
        bot = bots[k % len(bots)]
        body = {"bot": bot, "sims": a.sims, "seed": 1000 + k + a.seed, "first": ["random", "you", "bot"][k % 3], "show_value": True}
        if k % 2:
            body["you_arch"] = rng.choice(info["archetypes"])[0]
        t0 = time.time()
        st = post(u + "/api/new", body)
        gid = st["game"]
        check_state(st)
        moves = 0
        logn = st["log_len"]
        while not st["over"]:
            acts = st["view"]["actions"]
            # mostly random, but prefer attacking / ending turn now and then so games finish
            pref = [x["i"] for x in acts if x["verb"] in ("attack",)]
            i = rng.choice(pref) if pref and rng.random() < 0.7 else rng.randrange(len(acts))
            st = post(u + "/api/act", {"game": gid, "action": i})
            check_state(st, acted=True)
            logn = st["log_len"]
            moves += 1
            if moves > 3000:
                st = post(u + "/api/resign", {"game": gid})
                break
        f = st["final"]
        assert f and f["result"] and f["reason_text"], f
        full = json.loads(get(f"{u}/api/state?game={gid}")[2])
        assert full["log_len"] == logn and full["over"]
        results.append((bot, f["result"], f["reason_text"], f["turn"], moves, round(time.time() - t0, 1)))
        print(f"game {k}: bot={bot:<11} {f['result']:<13} ({f['reason_text']}, turn {f['turn']}) human moves {moves}, log {logn}, {time.time() - t0:.1f}s, "
              f"bot think {full['info']['bot_seconds']}s")
    # errors are reported as JSON
    try:
        post(u + "/api/act", {"game": "nope", "action": 0})
        raise AssertionError("expected 404")
    except urllib.error.HTTPError as e:
        assert e.code == 404
    print(f"OK: {len(results)} games")


if __name__ == "__main__":
    main()
