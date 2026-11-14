"""Lethal solver: "can I win THIS turn?" -- an exhaustive search over the acting seat's own turn.

Card-game bots miss long same-turn kills (e.g. Poke Pad -> Dusclops -> evolve -> Cursed Blast -> evolve -> Cursed Blast
on a lone Active): the policy / ISMCTS spread their effort and stop short. This module searches the seat's own move
sequences for one that ends the game in its favour before its turn ends, and returns the first move of such a line.

Information: it only uses what the seat knows. It searches K determinized worlds (`SearchPool.sample`: the
opponent's hidden cards and the seat's OWN unknown deck order / Prizes re-dealt, fresh RNG), so a line that needs a
lucky draw or a card that might be prized only wins in some worlds. A root move is returned when it starts a winning
line in at least `min_share` (default 0.8, i.e. 5 of 6) of the worlds. The caller replans at every decision (it plays one move, then asks
again), so once a search reveals the deck the later decisions are exact.

Search, per world: OR over the seat's own moves, AND over the opponent's decisions inside the seat's turn (e.g.
promoting a new Active after a knock-out by an ability: the line must win against every choice). A branch fails when
the turn passes without a win. Identical moves (same action key) are tried once. Budgeted by node count and time;
over budget = "not found" (never a false claim of lethal).

    from lethal import LethalSolver
    sol = LethalSolver(env)                    # one per VecEnv (row 0 is searched)
    a = sol.find(env)                          # action index in env row 0, or None
"""
import time

import numpy as np


class _Budget(Exception):
    pass


def _turn(pool, h):
    return int(round(float(pool.observe([h])["tok_float"][0, 0, 0]) * 50))


class LethalSolver:
    def __init__(self, env, worlds=6, min_share=0.8, max_nodes=60000, max_seconds=4.0, seed=0, threads=1):
        from envutil import ptcg_py

        self.pool = ptcg_py.SearchPool(env, model="env", threads=threads, skip_forced=True)
        self.worlds, self.min_share = worlds, min_share
        self.max_nodes, self.max_seconds = max_nodes, max_seconds
        self.seed = seed
        self.calls = 0
        self.stats = {}
        self.hint = set()  # action keys of the last winning line (tried first next time)

    # ------------------------------------------------------------------ gate
    @staticmethod
    def plausible(view):
        """Cheap gate from the acting seat's view (view_json): a win this turn is only plausible when the opponent
        has no Benched Pokemon or the seat needs <= 3 more Prize cards."""
        try:
            opp_bench = sum(1 for p in view["opp"]["pokemon"] if not p.get("active"))
            return opp_bench == 0 or int(view["you"]["prizes_left"]) <= 3
        except (KeyError, TypeError):
            return True

    # ------------------------------------------------------------------ search
    def _order(self, h, n, keys=None):
        """Action indices to try: moves of the last winning line first (`self.hint`: replanning after a claim is then
        a quick re-check), then attacks and abilities (the usual finishers), turn-ending moves last."""
        desc = self.pool.describe_actions(h)
        hint = self.hint
        def rank(i):
            if hint and keys is not None and int(keys[i]) in hint:
                return -1
            d = desc[i] if i < len(desc) else ""
            if " attacks with " in d:
                return 0
            if "ability" in d:
                return 1
            if "ends turn" in d:
                return 3
            return 2
        return sorted(range(n), key=rank)

    def _win(self, h, me, turn0, path=None):
        self.nodes += 1
        if self.nodes > self.max_nodes or time.perf_counter() > self.deadline:
            raise _Budget
        k = self.pool.keys([h])
        if bool(k["terminal"][0]):
            return int(k["winner"][0]) == me
        seat, n = int(k["seat"][0]), int(k["n_actions"][0])
        if seat != me and _turn(self.pool, h) != turn0:
            return False  # the turn passed without a win
        keys = k["keys"][0]
        seen, order = set(), []
        for i in self._order(h, n, keys):
            if int(keys[i]) in seen:
                continue
            seen.add(int(keys[i]))
            order.append(i)
        mine = seat == me
        for i in order:
            c = int(self.pool.expand([h], [i])[0])
            try:
                r = self._win(c, me, turn0, path)
            finally:
                self.pool.free([c])
            if mine and r:
                if path is not None:
                    path.append(int(keys[i]))  # the winning line's own moves (collected leaf -> root)
                return True   # OR: one winning move is enough
            if not mine and not r:
                return False  # AND: the opponent picks the answer that survives
        return not mine and bool(order)

    def find(self, env, row=0):
        """Index of a move in env row `row` that starts a winning line this turn, or None."""
        t0 = time.perf_counter()
        self.deadline = t0 + self.max_seconds
        self.nodes = 0
        self.calls += 1
        real = env.describe_actions(row)
        if len(real) <= 1:
            return None
        self.pool.clear()
        self.pool.set_roots(env, [row])
        seeds = [int(self.seed * 1000003 + self.calls * 101 + w) & ((1 << 62) - 1) for w in range(self.worlds)]
        hs, kd = self.pool.sample([0] * self.worlds, seeds)
        hs = [int(x) for x in hs]
        me = int(kd["seat"][0])
        turn0 = _turn(self.pool, hs[0])
        wins = {}       # action key -> worlds where it starts a winning line
        lines = {}      # action key -> keys of the rest of its winning lines
        idx = {}        # action key -> real env index (by description)
        searched, total = 0, 0
        per_world = self.max_nodes // self.worlds
        try:
            for w, h in enumerate(hs):
                if time.perf_counter() > t0 + self.max_seconds:
                    break  # out of time: the remaining worlds count as "no win found"
                self.deadline = t0 + self.max_seconds
                self.nodes, cap = 0, per_world
                self.max_nodes, saved = cap, self.max_nodes
                desc = self.pool.describe_actions(h)
                keys = kd["keys"][w]
                n = int(kd["n_actions"][w])
                seen = set()
                try:
                    for i in self._order(h, n, keys):
                        key = int(keys[i])
                        if key in seen:
                            continue
                        seen.add(key)
                        if key not in idx and desc[i] in real:
                            idx[key] = real.index(desc[i])
                        c = int(self.pool.expand([h], [i])[0])
                        try:
                            path = []
                            if self._win(c, me, turn0, path):
                                wins[key] = wins.get(key, 0) + 1
                                lines.setdefault(key, set()).update(path)
                                break  # one winning first move per world is enough
                        finally:
                            self.pool.free([c])
                except _Budget:
                    pass  # this world over budget: counts as "no win found" (never a false claim)
                finally:
                    self.max_nodes = saved
                    total += self.nodes
                searched += 1
        finally:
            self.pool.clear()
        self.stats = {"nodes": total, "worlds": searched, "seconds": round(time.perf_counter() - t0, 3),
                      "wins": {k: v for k, v in wins.items()}}
        best = max(wins.items(), key=lambda kv: kv[1], default=None)
        if best is None or best[1] < self.min_share * self.worlds or best[0] not in idx:
            self.hint = set()
            return None
        self.hint = lines.get(best[0], set())
        self.stats["move"] = real[idx[best[0]]]
        self.stats["share"] = best[1] / self.worlds
        return idx[best[0]]
