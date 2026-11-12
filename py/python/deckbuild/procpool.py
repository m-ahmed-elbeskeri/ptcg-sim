"""Worker processes for search-pilot games (meta_check `play --procs`, builder `verify.procs`).

ISMCTS (`search/ismcts.py`) runs its tree loop in Python, so one process drives ~1-3 cores and leaves the GPU
mostly idle. ArenaPool starts N spawned workers; each owns its own VecEnv (`n_envs`), Rust thread pools
(`threads`), network copy and search trees, so the tree loops run in parallel and the GPU sees N streams of
forwards. The search itself is unchanged (same pilot spec, same determinization per simulation).

Determinism: every job is one `Arena.run` on a fresh search player with the arena's sampling generator reseeded
from the job's `gen_seed`, so a job's games depend only on (matches, pilot, n_envs, gen_seed) and not on which
worker runs it or what ran before. `split()` cuts a match list into a fixed number of chunks (both seats of a
pairing stay in the same chunk), so a run is reproducible for a given number of chunks and envs per worker.

    pool = ArenaPool(4, pool_json, any_deck, n_envs=64, threads=4, max_batch=1024, seed=1)
    winners = pool.run_split(ckpt, decks, matches, "search:CKPT,mode=is,sims=128", cand_seat=None, seed=7)
    pool.close()
"""
import multiprocessing as mp
import os
import time

import numpy as np

_M64 = (1 << 64) - 1
_THREAD_VARS = ("RAYON_NUM_THREADS", "OMP_NUM_THREADS", "MKL_NUM_THREADS", "OPENBLAS_NUM_THREADS")


def mix(*xs):
    h = 0x9E3779B97F4A7C15
    for x in xs:
        h = (h ^ (int(x) & _M64)) * 0xBF58476D1CE4E5B9 & _M64
        h ^= h >> 31
        h = h * 0x94D049BB133111EB & _M64
        h ^= h >> 29
    return h >> 1


def cores():
    try:
        return len(os.sched_getaffinity(0))
    except AttributeError:
        return os.cpu_count() or 1


def default_procs():
    """Search worker processes when not set: one per 3 cores (a worker's tree loop + its Rust rollouts)."""
    return max(1, cores() // 3)


def share(procs, n_envs, threads=0):
    """(envs, threads) per worker: an equal split of n_envs (>= 1) and of the cores (or of `threads` when set)."""
    procs = max(1, procs)
    return max(1, n_envs // procs), max(1, (threads or cores()) // procs)


# ------------------------------------------------------------------------------------------- worker side
_W = {}


def _init(cfg):
    import torch

    torch.set_num_threads(cfg["threads"])
    _W["cfg"] = cfg
    _W["arenas"] = {}


def _arena(ckpt):
    from arena import Arena

    ar = _W["arenas"].get(ckpt)
    if ar is None:
        c = _W["cfg"]
        if _W["arenas"]:
            ar = next(iter(_W["arenas"].values())).with_ckpt(ckpt)
        else:
            ar = Arena(c["pool"], ckpt, c["any_deck"], n_envs=c["n_envs"], threads=c["threads"], seed=c["seed"],
                       max_batch=c["max_batch"], adjudicate_turn=c["adjudicate_turn"], greedy=c["greedy"], temp=c["temp"])
        _W["arenas"][ckpt] = ar
    return ar


def _job(job):
    ar = _arena(job["ckpt"])
    ar._gen.manual_seed(job["gen_seed"] & ((1 << 63) - 1))
    t0 = time.perf_counter()
    w = ar.run(job["decks"], job["matches"], pilot=job["pilot"], log_every=job.get("log_every", 0),
               label=job.get("label", ""), cand_seat=job.get("cand_seat"))
    return job.get("id"), w, ar.ckpt_update, time.perf_counter() - t0


# ------------------------------------------------------------------------------------------- parent side
class ArenaPool:
    def __init__(self, procs, pool, any_deck, n_envs, threads, max_batch, seed, adjudicate_turn=0, greedy=False, temp=1.0):
        self.procs = max(1, int(procs))
        self.n_envs, self.threads = int(n_envs), int(threads)
        cfg = dict(pool=pool, any_deck=any_deck, n_envs=self.n_envs, threads=self.threads, max_batch=max_batch,
                   seed=seed, adjudicate_turn=adjudicate_turn, greedy=greedy, temp=temp)
        # spawned children read these at start-up (OpenMP / MKL / rayon global pools); restored right after
        old = {k: os.environ.get(k) for k in _THREAD_VARS}
        for k in _THREAD_VARS:
            os.environ[k] = str(self.threads)
        try:
            self.pool = mp.get_context("spawn").Pool(self.procs, initializer=_init, initargs=(cfg,))
        finally:
            for k, v in old.items():
                if v is None:
                    os.environ.pop(k, None)
                else:
                    os.environ[k] = v

    def submit(self, job):
        return self.pool.apply_async(_job, (job,))

    @staticmethod
    def split(matches, n, cand_seat=None):
        """Chunks of match indices: pairing p (matches 2p, 2p+1: both seats of the same deal) -> chunk p % n."""
        m = len(matches)
        chunks = [[] for _ in range(max(1, n))]
        for p in range((m + 1) // 2):
            chunks[p % len(chunks)] += [i for i in (2 * p, 2 * p + 1) if i < m]
        return [c for c in chunks if c]

    def run_split(self, ckpt, decks, matches, pilot, cand_seat=None, seed=0, label="", log_every=0):
        """Play `matches` (Arena.run semantics) split over the workers -> winner per match (int8)."""
        res = np.full(len(matches), -1, np.int8)
        if not matches:
            return res
        decks = [list(d) for d in decks]
        rs = []
        for c, idx in enumerate(self.split(matches, self.procs)):
            job = dict(id=c, ckpt=ckpt, decks=decks, matches=[matches[i] for i in idx], pilot=pilot,
                       cand_seat=[cand_seat[i] for i in idx] if cand_seat is not None else None,
                       gen_seed=mix(seed, c), label=f"{label} [{c}]", log_every=log_every)
            rs.append((idx, self.submit(job)))
        for idx, r in rs:
            _, w, _, _ = r.get()
            res[idx] = w
        return res

    def close(self):
        self.pool.terminate()
        self.pool.join()

    def __enter__(self):
        return self

    def __exit__(self, *exc):
        self.close()
