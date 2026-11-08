//! `ptcg_py`: a vectorised Pokémon TCG environment for Python (PyO3 + numpy).
//! See py/README.md for the API and token layouts.

mod encode;

use encode::*;
use numpy::{PyArray1, PyArray2, PyArray3, PyArrayMethods};
use ptcg::bots::AgentKind;
use ptcg::cards::Pool;
use ptcg::rng::{mix, Rng};
use ptcg::state::*;
use pyo3::exceptions::{PyIndexError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyDict;
use rayon::prelude::*;
use std::sync::Arc;

/// Hard cap on decisions per game (the engine also ends games after `max_turns`).
const MAX_DECISIONS: u32 = 20_000;

struct Env {
    g: Game,
    rng: Rng,
    decks: [usize; 2],
    legal: ActList,
    decisions: u32,
    bots: [Option<AgentKind>; 2],
    /// results of games finished since the last `step` report
    pend_reward: [f32; 2],
    pend_done: bool,
    pend_turns: u16,
    pend_winner: i8,
    games: u64,
    ents: Vec<Ent>,
    /// token / action rows written into the shared buffers by the last observe()
    dirty: (usize, usize),
    /// per token row of this env's `tok_float` buffer: bit c set = 16-float chunk c is not all zero
    tf_nz: Vec<u8>,
}

struct Shared {
    pool: Pool,
    decks: Vec<Vec<u16>>,
    lists: Vec<Vec<(u16, u8)>>,
    track_info: bool,
}

impl Env {
    fn new_game(&mut self, sh: &Shared) {
        let nd = sh.decks.len() as u32;
        self.decks = [self.rng.below(nd) as usize, self.rng.below(nd) as usize];
        let seed = self.rng.next();
        self.g = Game::new(&sh.pool, &sh.decks[self.decks[0]], &sh.decks[self.decks[1]], seed);
        if sh.track_info {
            self.g.track_info = true;
            self.g.update_info();
        }
        self.decisions = 0;
    }

    fn finish(&mut self, sh: &Shared) {
        let w = if self.g.is_over() { self.g.winner } else { DRAW };
        let r = match w {
            0 => [1.0, 0.0],
            1 => [0.0, 1.0],
            _ => [0.5, 0.5],
        };
        self.pend_reward[0] += r[0];
        self.pend_reward[1] += r[1];
        self.pend_done = true;
        self.pend_turns = self.g.turn;
        self.pend_winner = if w <= 1 { w as i8 } else { 2 };
        self.games += 1;
        self.new_game(sh);
    }

    /// Run bots / finished games until a non-bot seat must decide; `legal` is then filled.
    fn advance(&mut self, sh: &Shared) {
        let mut guard = 0u32;
        loop {
            guard += 1;
            if guard > 4 * MAX_DECISIONS {
                // pathological: give up on this game
                self.finish(sh);
                guard = 0;
                continue;
            }
            if self.g.is_over() || self.decisions >= MAX_DECISIONS {
                self.finish(sh);
                continue;
            }
            self.g.legal(&sh.pool, &mut self.legal);
            if self.legal.n == 0 {
                self.finish(sh); // stuck state counts as a draw
                continue;
            }
            let seat = self.g.actor();
            match self.bots[seat] {
                None => return,
                Some(k) => {
                    let mut agent = k.make(self.rng.next());
                    let a = agent.act(&sh.pool, &self.g, self.legal.as_slice());
                    self.g.step(&sh.pool, a);
                    self.decisions += 1;
                }
            }
        }
    }
}

struct SendPtr<T>(*mut T);
// (not derived: a derive would require T: Copy)
impl<T> Clone for SendPtr<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for SendPtr<T> {}
unsafe impl<T> Send for SendPtr<T> {}
unsafe impl<T> Sync for SendPtr<T> {}
impl<T> SendPtr<T> {
    #[inline]
    unsafe fn slice(self, off: usize, len: usize) -> &'static mut [T] {
        std::slice::from_raw_parts_mut(self.0.add(off), len)
    }
}

/// Hint the CPU to pull env `i + 1`'s game state into cache while env `i` is being worked on (the next
/// env of a rayon chunk is usually the next one this thread handles). Only an address is computed, the
/// memory is not read, so another thread working on env `i + 1` is unaffected.
#[inline]
fn prefetch_next_game(base: SendPtr<Env>, i: usize, n: usize) {
    if i + 1 >= n {
        return;
    }
    #[cfg(target_arch = "x86_64")]
    // SAFETY: `i + 1 < n` is in bounds of the envs allocation; `addr_of!` makes no reference and
    // prefetching never faults or changes memory.
    unsafe {
        use std::arch::x86_64::{_mm_prefetch, _MM_HINT_T0};
        let g = std::ptr::addr_of!((*base.0.add(i + 1)).g) as *const i8;
        let mut o = 0;
        while o < std::mem::size_of::<Game>() {
            _mm_prefetch(g.add(o), _MM_HINT_T0);
            o += 64;
        }
    }
    #[cfg(not(target_arch = "x86_64"))]
    let _ = (base, i);
}

/// Vectorised environment: `n_envs` games stepped together on Rust threads.
///
/// Every env always has exactly one seat to act (turns alternate; bot seats are
/// played inside Rust), so `observe()` returns one row per env.
#[pyclass(module = "ptcg_py")]
struct VecEnv {
    sh: Arc<Shared>,
    envs: Vec<Env>,
    pool_threads: rayon::ThreadPool,
    max_tokens: usize,
    max_actions: usize,
    // persistent observation buffers (overwritten by every observe())
    tok_int: Py<PyArray3<i32>>,
    tok_float: Py<PyArray3<f32>>,
    tok_len: Py<PyArray1<i32>>,
    act_int: Py<PyArray3<i32>>,
    act_float: Py<PyArray3<f32>>,
    act_mask: Py<PyArray2<bool>>,
    n_actions: Py<PyArray1<i32>>,
    seat: Py<PyArray1<i32>>,
    env_ids: Py<PyArray1<i32>>,
    deck_paths: Vec<String>,
    deck_errors: Vec<String>,
    /// stats
    dropped_tokens: u64,
    dropped_actions: u64,
    max_legal_seen: usize,
}

fn zeros3<T: numpy::Element>(py: Python<'_>, a: usize, b: usize, c: usize) -> Py<PyArray3<T>> {
    PyArray3::<T>::zeros(py, [a, b, c], false).unbind()
}

impl VecEnv {
    fn check_env(&self, i: usize) -> PyResult<()> {
        if i >= self.envs.len() {
            return Err(PyIndexError::new_err(format!("env {i} out of range (n_envs = {})", self.envs.len())));
        }
        Ok(())
    }
}

#[pymethods]
impl VecEnv {
    /// VecEnv(pool_path, decks, n_envs=1024, seed=0, threads=0, max_tokens=128, max_actions=128,
    ///        track_info=True, strict=False)
    /// decks: list of deck file paths. Decks that fail to load are skipped (listed in `deck_errors`)
    /// unless strict=True.
    #[new]
    #[pyo3(signature = (pool_path, decks, n_envs=1024, seed=0, threads=0, max_tokens=128, max_actions=128, track_info=true, strict=false))]
    #[allow(clippy::too_many_arguments)]
    fn new(
        py: Python<'_>,
        pool_path: &str,
        decks: Vec<String>,
        n_envs: usize,
        seed: u64,
        threads: usize,
        max_tokens: usize,
        max_actions: usize,
        track_info: bool,
        strict: bool,
    ) -> PyResult<VecEnv> {
        if n_envs == 0 || max_tokens == 0 || max_actions == 0 {
            return Err(PyValueError::new_err("n_envs, max_tokens and max_actions must be > 0"));
        }
        let pool = Pool::load(pool_path).map_err(PyValueError::new_err)?;
        let mut dl = Vec::new();
        let mut names = Vec::new();
        let mut errors = Vec::new();
        for p in &decks {
            match ptcg::deck::load(&pool, p) {
                Ok(d) => {
                    dl.push(d);
                    names.push(p.clone());
                }
                Err(e) => {
                    if strict {
                        return Err(PyValueError::new_err(e));
                    }
                    errors.push(e);
                }
            }
        }
        if dl.is_empty() {
            return Err(PyValueError::new_err(format!("no deck could be loaded ({} errors; first: {:?})", errors.len(), errors.first())));
        }
        let lists = dl
            .iter()
            .map(|d| {
                let mut v: Vec<(u16, u8)> = Vec::new();
                for &c in d {
                    match v.iter_mut().find(|x| x.0 == c) {
                        Some(x) => x.1 += 1,
                        None => v.push((c, 1)),
                    }
                }
                v
            })
            .collect();
        let sh = Arc::new(Shared { pool, decks: dl, lists, track_info });
        let threads = if threads == 0 { ptcg::par::threads() } else { threads };
        let pool_threads = rayon::ThreadPoolBuilder::new().num_threads(threads).build().map_err(|e| PyValueError::new_err(e.to_string()))?;
        let envs = (0..n_envs)
            .map(|i| Env {
                g: Game::new(&sh.pool, &sh.decks[0], &sh.decks[0], 0),
                rng: Rng::new(mix(seed, i as u64, 0x5eed)),
                decks: [0, 0],
                legal: ActList::new(),
                decisions: 0,
                bots: [None, None],
                pend_reward: [0.0; 2],
                pend_done: false,
                pend_turns: 0,
                pend_winner: -1,
                games: 0,
                ents: Vec::with_capacity(max_tokens),
                dirty: (max_tokens, max_actions),
                tf_nz: vec![0; max_tokens],
            })
            .collect();
        let me = VecEnv {
            sh,
            deck_paths: names,
            deck_errors: errors,
            envs,
            pool_threads,
            max_tokens,
            max_actions,
            tok_int: zeros3(py, n_envs, max_tokens, NI),
            tok_float: zeros3(py, n_envs, max_tokens, NF),
            tok_len: PyArray1::<i32>::zeros(py, n_envs, false).unbind(),
            act_int: zeros3(py, n_envs, max_actions, NAI),
            act_float: zeros3(py, n_envs, max_actions, NAF),
            act_mask: PyArray2::<bool>::zeros(py, [n_envs, max_actions], false).unbind(),
            n_actions: PyArray1::<i32>::zeros(py, n_envs, false).unbind(),
            seat: PyArray1::<i32>::zeros(py, n_envs, false).unbind(),
            env_ids: PyArray1::<i32>::from_vec(py, (0..n_envs as i32).collect()).unbind(),
            dropped_tokens: 0,
            dropped_actions: 0,
            max_legal_seen: 0,
        };
        Ok(me)
    }

    /// Paths of the decks that loaded (deck_ids() index into this).
    #[getter]
    fn deck_paths(&self) -> Vec<String> {
        self.deck_paths.clone()
    }
    /// Load errors of skipped decks.
    #[getter]
    fn deck_errors(&self) -> Vec<String> {
        self.deck_errors.clone()
    }

    /// Start a fresh game in every env (new random decks), playing bot seats up to the first learner decision.
    fn reset(&mut self, py: Python<'_>) {
        let sh = self.sh.clone();
        let envs = &mut self.envs;
        let tp = &self.pool_threads;
        py.detach(|| {
            tp.install(|| {
                envs.par_iter_mut().with_min_len(8).for_each(|e| {
                    e.new_game(&sh);
                    e.advance(&sh);
                    e.pend_reward = [0.0; 2];
                    e.pend_done = false;
                    e.pend_winner = -1;
                    e.pend_turns = 0;
                })
            })
        });
    }

    /// Encode every env's acting seat. Returns a dict of numpy arrays (the same buffers each call:
    /// copy them if you keep them past the next observe(), and don't write into them):
    ///   tok_int   (N, T, 8)  int32    tok_float (N, T, 48) float32   tok_len (N,) int32
    ///   act_int   (N, A, 10) int32    act_float (N, A, 4)  float32   act_mask (N, A) bool
    ///   n_actions (N,) int32          seat (N,) int32                env (N,) int32
    fn observe<'py>(&mut self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let (t, am) = (self.max_tokens, self.max_actions);
        let ti = self.tok_int.bind(py);
        let tf = self.tok_float.bind(py);
        let tl = self.tok_len.bind(py);
        let ai = self.act_int.bind(py);
        let af = self.act_float.bind(py);
        let mk = self.act_mask.bind(py);
        let na = self.n_actions.bind(py);
        let st = self.seat.bind(py);
        let p = (
            SendPtr(ti.data()),
            SendPtr(tf.data()),
            SendPtr(tl.data()),
            SendPtr(ai.data()),
            SendPtr(af.data()),
            SendPtr(mk.data()),
            SendPtr(na.data()),
            SendPtr(st.data()),
        );
        let sh = self.sh.clone();
        let envs = &mut self.envs;
        let (base, n_envs) = (SendPtr(envs.as_mut_ptr()), envs.len());
        let tp = &self.pool_threads;
        let (dt, da, ml) = py.detach(|| {
            tp.install(|| {
                envs.par_iter_mut()
                    .enumerate()
                    .with_min_len(8)
                    .map(|(i, e)| {
                        let p = p;
                        prefetch_next_game(base, i, n_envs);
                        // SAFETY: each env writes only its own row of buffers we own and keep alive.
                        let (ti, tf, tl, ai, af, mk, na, st) = unsafe {
                            (
                                p.0.slice(i * t * NI, t * NI),
                                p.1.slice(i * t * NF, t * NF),
                                &mut p.2.slice(i, 1)[0],
                                p.3.slice(i * am * NAI, am * NAI),
                                p.4.slice(i * am * NAF, am * NAF),
                                p.5.slice(i * am, am),
                                &mut p.6.slice(i, 1)[0],
                                &mut p.7.slice(i, 1)[0],
                            )
                        };
                        SCRATCH.with(|sc| {
                            let sc = &mut *sc.borrow_mut();
                            sc.fit(t, am, sh.pool.len());
                            let r = encode_env(&sh, e, t, am, &mut sc.ti, &mut sc.tf, &mut sc.ai, &mut sc.af, &mut sc.cnt);
                            let (pn, pna) = e.dirty;
                            let (pn, pna) = (pn.min(t), pna.min(am));
                            // copy the scratch rows out (only the chunks that differ); zero what was used last time
                            sync_rows::<NI, _, _>(ti, &sc.ti, r.n, pn);
                            sync_tf(tf, &sc.tf, r.n, pn, &mut e.tf_nz);
                            sync_rows::<NAI, _, _>(ai, &sc.ai, r.na, pna);
                            sync_rows::<NAF, _, _>(af, &sc.af, r.na, pna);
                            for (k, m) in mk[..r.na.max(pna)].iter_mut().enumerate() {
                                set_if(m, k < r.na);
                            }
                            // leave the scratch zeroed for the next env
                            sc.ti[..r.n * NI].fill(0);
                            sc.tf[..r.n * NF].fill(0.0);
                            sc.ai[..r.na * NAI].fill(0);
                            sc.af[..r.na * NAF].fill(0.0);
                            e.dirty = (r.n, r.na);
                            set_if(tl, r.n as i32);
                            set_if(na, r.na as i32);
                            set_if(st, e.g.actor() as i32);
                            (r.dropped as u64, r.dropped_actions as u64, e.legal.n)
                        })
                    })
                    .reduce(|| (0, 0, 0), |a, b| (a.0 + b.0, a.1 + b.1, a.2.max(b.2)))
            })
        });
        self.dropped_tokens += dt;
        self.dropped_actions += da;
        self.max_legal_seen = self.max_legal_seen.max(ml);
        let d = PyDict::new(py);
        d.set_item("tok_int", ti)?;
        d.set_item("tok_float", tf)?;
        d.set_item("tok_len", tl)?;
        d.set_item("act_int", ai)?;
        d.set_item("act_float", af)?;
        d.set_item("act_mask", mk)?;
        d.set_item("n_actions", na)?;
        d.set_item("seat", st)?;
        d.set_item("env", self.env_ids.bind(py))?;
        Ok(d)
    }

    /// step(actions): one legal-action index per env (row order of observe()). Bot seats then move,
    /// finished games are auto-reset with new random decks. Returns a dict:
    ///   reward (N, 2) float32 per seat (+1 win / 0 loss / 0.5 draw at game end, else 0)
    ///   done (N,) bool, turns (N,) int32 (turn count of the finished game, else 0),
    ///   winner (N,) int8 (-1 not done, 0/1 seat, 2 draw)
    fn step<'py>(&mut self, py: Python<'py>, actions: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyDict>> {
        let acts: Vec<i64> = match actions.extract::<numpy::PyReadonlyArray1<i64>>() {
            Ok(a) => a.as_slice()?.to_vec(),
            // int32 arrays: the same values the generic sequence path below reads, without a Python object per element
            Err(_) => match actions.extract::<numpy::PyReadonlyArray1<i32>>() {
                Ok(a) => a.as_array().iter().map(|&x| x as i64).collect(),
                Err(_) => actions.extract::<Vec<i64>>()?,
            },
        };
        let n = self.envs.len();
        if acts.len() != n {
            return Err(PyValueError::new_err(format!("expected {n} actions, got {}", acts.len())));
        }
        let am = self.max_actions as i64;
        for (i, (&a, e)) in acts.iter().zip(&self.envs).enumerate() {
            if a < 0 || a >= e.legal.n as i64 || a >= am {
                return Err(PyValueError::new_err(format!("env {i}: action {a} out of range ({} legal)", e.legal.n.min(am as usize))));
            }
        }
        let mut reward = vec![0f32; 2 * n];
        let mut done = vec![false; n];
        let mut turns = vec![0i32; n];
        let mut winner = vec![-1i8; n];
        let sh = self.sh.clone();
        let envs = &mut self.envs;
        let tp = &self.pool_threads;
        let pr = SendPtr(reward.as_mut_ptr());
        let pd = SendPtr(done.as_mut_ptr());
        let pt = SendPtr(turns.as_mut_ptr());
        let pw = SendPtr(winner.as_mut_ptr());
        let (base, n_envs) = (SendPtr(envs.as_mut_ptr()), envs.len());
        py.detach(|| {
            tp.install(|| {
                envs.par_iter_mut().enumerate().with_min_len(8).for_each(|(i, e)| {
                    let (pr, pd, pt, pw) = (pr, pd, pt, pw);
                    prefetch_next_game(base, i, n_envs);
                    let a = e.legal.a[acts[i] as usize];
                    e.g.step(&sh.pool, a);
                    e.decisions += 1;
                    e.advance(&sh);
                    unsafe {
                        let r = pr.slice(2 * i, 2);
                        r[0] = e.pend_reward[0];
                        r[1] = e.pend_reward[1];
                        pd.slice(i, 1)[0] = e.pend_done;
                        pt.slice(i, 1)[0] = if e.pend_done { e.pend_turns as i32 } else { 0 };
                        pw.slice(i, 1)[0] = e.pend_winner;
                    }
                    e.pend_reward = [0.0; 2];
                    e.pend_done = false;
                    e.pend_winner = -1;
                })
            })
        });
        let d = PyDict::new(py);
        d.set_item("reward", PyArray1::from_vec(py, reward).reshape([n, 2])?)?;
        d.set_item("done", PyArray1::from_vec(py, done))?;
        d.set_item("turns", PyArray1::from_vec(py, turns))?;
        d.set_item("winner", PyArray1::from_vec(py, winner))?;
        Ok(d)
    }

    /// set_bot(seat, kind, envs=None): make `seat` (0/1) a Rust bot in the given envs (default all).
    /// kind: "random" | "heuristic" | "greedy[:worlds]" | "mcts[:iters]" | None (learner-controlled).
    /// Both seats of an env can't be bots. Bot moves that are now due are played at once; a game they
    /// finish is reported by the next step().
    #[pyo3(signature = (seat, kind, envs=None))]
    fn set_bot(&mut self, py: Python<'_>, seat: usize, kind: Option<&str>, envs: Option<Vec<usize>>) -> PyResult<()> {
        if seat > 1 {
            return Err(PyValueError::new_err("seat must be 0 or 1"));
        }
        let k = match kind {
            None => None,
            Some(s) => Some(AgentKind::parse(s).map_err(PyValueError::new_err)?),
        };
        let ids: Vec<usize> = envs.unwrap_or_else(|| (0..self.envs.len()).collect());
        for &i in &ids {
            self.check_env(i)?;
            if k.is_some() && self.envs[i].bots[1 - seat].is_some() {
                return Err(PyValueError::new_err(format!("env {i}: seat {} is already a bot (both seats can't be bots)", 1 - seat)));
            }
        }
        for &i in &ids {
            self.envs[i].bots[seat] = k;
        }
        let sh = self.sh.clone();
        let envs = &mut self.envs;
        let tp = &self.pool_threads;
        py.detach(|| tp.install(|| envs.par_iter_mut().with_min_len(8).for_each(|e| e.advance(&sh))));
        Ok(())
    }

    /// Bot kind per env and seat (None = learner).
    fn bots(&self) -> Vec<(Option<String>, Option<String>)> {
        let f = |k: &Option<AgentKind>| k.map(|k| format!("{k:?}"));
        self.envs.iter().map(|e| (f(&e.bots[0]), f(&e.bots[1]))).collect()
    }

    /// Human-readable legal actions of env i (same order as its action tokens).
    fn describe_actions(&self, i: usize) -> PyResult<Vec<String>> {
        self.check_env(i)?;
        let e = &self.envs[i];
        Ok(e.legal.as_slice().iter().map(|&a| e.g.describe(&self.sh.pool, a)).collect())
    }

    /// Deck indices (into `deck_paths`) of both seats per env.
    fn deck_ids(&self) -> Vec<(usize, usize)> {
        self.envs.iter().map(|e| (e.decks[0], e.decks[1])).collect()
    }

    /// Games finished so far, summed over envs.
    fn games_played(&self) -> u64 {
        self.envs.iter().map(|e| e.games).sum()
    }

    /// Encoder statistics: tokens / actions dropped for lack of room, the largest legal-action count seen.
    fn stats(&self) -> (u64, u64, usize) {
        (self.dropped_tokens, self.dropped_actions, self.max_legal_seen)
    }

    /// No-leak check: for each env, re-deal the acting seat's hidden cards `samples` times
    /// (Game::determinize) and compare the encodings. Returns the number of envs whose observation or
    /// action tokens changed (should be 0).
    #[pyo3(signature = (samples=4))]
    fn leak_check(&mut self, py: Python<'_>, samples: usize) -> usize {
        let sh = self.sh.clone();
        let (t, am) = (self.max_tokens, self.max_actions);
        let envs = &mut self.envs;
        let tp = &self.pool_threads;
        py.detach(|| {
            tp.install(|| {
                envs.par_iter_mut()
                    .map(|e| {
                        SCRATCH.with(|sc| {
                            let sc = &mut *sc.borrow_mut();
                            sc.fit(0, 0, sh.pool.len());
                            let cnt = &mut sc.cnt;
                            let buf = Bufs::encode(&sh, e, t, am, cnt);
                            let me = e.g.actor();
                            let orig = e.g;
                            let mut bad = false;
                            for k in 0..samples {
                                e.g = orig.determinize(me, e.rng.next() ^ k as u64);
                                e.g.legal(&sh.pool, &mut e.legal);
                                let b2 = Bufs::encode(&sh, e, t, am, cnt);
                                if b2.ti != buf.ti || b2.tf != buf.tf || b2.ai != buf.ai || b2.af != buf.af || b2.mk != buf.mk {
                                    bad = true;
                                }
                            }
                            e.g = orig;
                            e.g.legal(&sh.pool, &mut e.legal);
                            bad as usize
                        })
                    })
                    .sum()
            })
        })
    }

    /// Static per-card features: (ints (n_cards, 8), floats (n_cards, 24)). Card id c is row c
    /// (token card fields store c + 1, 0 = none). Layout in py/README.md.
    fn card_table<'py>(&self, py: Python<'py>) -> PyResult<(Bound<'py, PyArray2<i32>>, Bound<'py, PyArray2<f32>>)> {
        let n = self.sh.pool.len();
        let mut ci = vec![0i32; n * CI];
        let mut cf = vec![0f32; n * CF];
        for id in 0..n {
            card_row(&self.sh.pool, id as u16, &mut ci[id * CI..(id + 1) * CI], &mut cf[id * CF..(id + 1) * CF]);
        }
        Ok((PyArray1::from_vec(py, ci).reshape([n, CI])?, PyArray1::from_vec(py, cf).reshape([n, CF])?))
    }

    /// Card names by id.
    fn card_names(&self) -> Vec<String> {
        self.sh.pool.cards.iter().map(|c| self.sh.pool.label(c.id)).collect()
    }

    #[getter]
    fn n_envs(&self) -> usize {
        self.envs.len()
    }
    #[getter]
    fn n_cards(&self) -> usize {
        self.sh.pool.len()
    }
    #[getter]
    fn max_tokens(&self) -> usize {
        self.max_tokens
    }
    #[getter]
    fn max_actions(&self) -> usize {
        self.max_actions
    }
    #[getter]
    fn n_decks(&self) -> usize {
        self.sh.decks.len()
    }
}

struct Bufs {
    ti: Vec<i32>,
    tf: Vec<f32>,
    ai: Vec<i32>,
    af: Vec<f32>,
    mk: Vec<bool>,
}
impl Bufs {
    fn new(t: usize, am: usize) -> Bufs {
        Bufs { ti: vec![0; t * NI], tf: vec![0.0; t * NF], ai: vec![0; am * NAI], af: vec![0.0; am * NAF], mk: vec![false; am] }
    }
    /// A fresh encoding of env `e` (leak_check).
    fn encode(sh: &Shared, e: &mut Env, t: usize, am: usize, cnt: &mut [u16]) -> Bufs {
        let mut b = Bufs::new(t, am);
        let r = encode_env(sh, e, t, am, &mut b.ti, &mut b.tf, &mut b.ai, &mut b.af, cnt);
        b.mk[..r.na].fill(true);
        b
    }
}

/// Per-thread encoding scratch: one env's rows and the card-count table (one counter per card id), all
/// zero between uses.
struct Scratch {
    t: usize,
    am: usize,
    ti: Vec<i32>,
    tf: Vec<f32>,
    ai: Vec<i32>,
    af: Vec<f32>,
    cnt: Vec<u16>,
}
impl Scratch {
    fn fit(&mut self, t: usize, am: usize, n_cards: usize) {
        if self.cnt.len() != n_cards {
            self.cnt = vec![0; n_cards];
        }
        if self.t < t {
            self.t = t;
            self.ti = vec![0; t * NI];
            self.tf = vec![0.0; t * NF];
        }
        if self.am < am {
            self.am = am;
            self.ai = vec![0; am * NAI];
            self.af = vec![0.0; am * NAF];
        }
    }
}
thread_local! {
    static SCRATCH: std::cell::RefCell<Scratch> = std::cell::RefCell::new(Scratch {
        t: 0,
        am: 0,
        ti: Vec::new(),
        tf: Vec::new(),
        ai: Vec::new(),
        af: Vec::new(),
        cnt: Vec::new(),
    });
}

#[inline]
fn set_if<T: PartialEq + Copy>(d: &mut T, v: T) {
    if *d != v {
        *d = v;
    }
}

/// i32 / f32: viewed as u32 so that floats compare by bit pattern (byte identity, not float equality).
trait Bits32: Copy {}
impl Bits32 for i32 {}
impl Bits32 for f32 {}
#[inline]
fn bits<T: Bits32>(x: &[T]) -> &[u32] {
    // SAFETY: i32 / f32 have the size and alignment of u32, and every bit pattern is valid for all three
    unsafe { std::slice::from_raw_parts(x.as_ptr() as *const u32, x.len()) }
}
#[inline]
fn bits_mut<T: Bits32>(x: &mut [T]) -> &mut [u32] {
    // SAFETY: as in `bits`
    unsafe { std::slice::from_raw_parts_mut(x.as_mut_ptr() as *mut u32, x.len()) }
}

/// Make rows `0..max(n, prev)` of `dst` (rows of W values) equal to `src` rows `0..n` followed by zero
/// rows, writing only the 64-byte chunks that differ: unchanged memory is read but never dirtied.
/// Rows from `max(n, prev)` on are zero already (nothing past `prev` was written last time).
#[inline]
fn sync_rows<const W: usize, D: Bits32, S: Bits32>(dst: &mut [D], src: &[S], n: usize, prev: usize) {
    const C: usize = 16;
    let (d, s) = (bits_mut(dst), bits(src));
    let used = n * W;
    for (dc, sc) in d[..used].chunks_mut(C).zip(s[..used].chunks(C)) {
        if dc != sc {
            dc.copy_from_slice(sc);
        }
    }
    if prev > n {
        for dc in d[used..prev * W].chunks_mut(C) {
            if dc.iter().any(|&x| x != 0) {
                dc.fill(0);
            }
        }
    }
}

/// `sync_rows::<NF>` for `tok_float`, which is mostly zeros (CARD / HIDDEN / DECKLIST tokens use only
/// the first chunk): `nz` records which 16-float chunks of each row hold non-zero data (the buffers are
/// only ever written here), so a chunk that is zero before and after is not even read.
#[inline]
fn sync_tf(dst: &mut [f32], src: &[f32], n: usize, prev: usize, nz: &mut [u8]) {
    const C: usize = 16;
    const NCH: usize = NF.div_ceil(C);
    const _: () = assert!(NCH <= 8);
    let (d, s) = (bits_mut(dst), bits(src));
    for r in 0..n.max(prev) {
        let mut m = nz[r];
        for c in 0..NCH {
            let (lo, hi) = (r * NF + c * C, (r * NF + (c + 1) * C).min((r + 1) * NF));
            let dc = &mut d[lo..hi];
            let old = m & (1 << c) != 0;
            if r < n && s[lo..hi].iter().any(|&x| x != 0) {
                let sc = &s[lo..hi];
                if !old || dc != sc {
                    dc.copy_from_slice(sc);
                }
                m |= 1 << c;
            } else if old {
                dc.fill(0);
                m &= !(1 << c);
            }
        }
        nz[r] = m;
    }
}

/// What `encode_env` wrote.
struct Enc {
    /// tokens written / dropped
    n: usize,
    dropped: usize,
    /// action rows written / legal actions that did not fit
    na: usize,
    dropped_actions: usize,
}

/// Encode env `e`'s acting seat into one row of buffers, which must be all zero (`cnt` too: it is left zeroed).
#[allow(clippy::too_many_arguments)]
fn encode_env(sh: &Shared, e: &mut Env, t: usize, am: usize, ti: &mut [i32], tf: &mut [f32], ai: &mut [i32], af: &mut [f32], cnt: &mut [u16]) -> Enc {
    let me = e.g.actor();
    let list = &sh.lists[e.decks[me]];
    let mut w = Writer { ti, tf, n: 0, max: t, dropped: 0, ents: &mut e.ents, cnt, hand: (0, 0), poke: [-1; 2 * N_SLOTS] };
    encode_obs(&sh.pool, &e.g, me, list, &mut w);
    let (n, dropped, hand, poke) = (w.n, w.dropped, w.hand, w.poke);
    let lk = Look { ents: &e.ents, hand, poke };
    let na = e.legal.n.min(am);
    for k in 0..na {
        encode_action(&sh.pool, &e.g, me, &e.legal.a[k], &lk, &mut ai[k * NAI..(k + 1) * NAI], &mut af[k * NAF..(k + 1) * NAF]);
    }
    Enc { n, dropped, na, dropped_actions: e.legal.n - na }
}

/// Layout constants for Python code.
#[pyfunction]
fn layout<'py>(py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
    let d = PyDict::new(py);
    d.set_item("N_SLOTS", N_SLOTS)?;
    d.set_item("N_TYPES", ptcg::cards::N_TYPES)?;
    d.set_item("NI", NI)?;
    d.set_item("NF", NF)?;
    d.set_item("NAI", NAI)?;
    d.set_item("NAF", NAF)?;
    d.set_item("CI", CI)?;
    d.set_item("CF", CF)?;
    d.set_item("MAX_ATK_F", MAX_ATK_F)?;
    d.set_item("verbs", VERB_NAMES.to_vec())?;
    let kinds = PyDict::new(py);
    for (n, v) in [("pad", kind::PAD), ("game", kind::GAME), ("player", kind::PLAYER), ("pokemon", kind::POKEMON), ("card", kind::CARD), ("hidden", kind::HIDDEN), ("decklist", kind::DECKLIST)] {
        kinds.set_item(n, v)?;
    }
    d.set_item("kinds", kinds)?;
    let zones = PyDict::new(py);
    for (n, v) in [
        ("none", zone::NONE),
        ("hand", zone::HAND),
        ("discard", zone::DISCARD),
        ("active", zone::ACTIVE),
        ("bench", zone::BENCH),
        ("attached", zone::ATTACHED),
        ("stadium", zone::STADIUM),
        ("deck", zone::DECK),
        ("prizes", zone::PRIZES),
        ("deck_top_known", zone::DECK_TOP_KNOWN),
        ("deck_bottom_known", zone::DECK_BOTTOM_KNOWN),
        ("looking_at", zone::LOOKING_AT),
        ("in_flight", zone::IN_FLIGHT),
        ("pending", zone::PENDING),
        ("held", zone::HELD),
        ("hand_known", zone::HAND_KNOWN),
        ("decklist", zone::DECKLIST),
    ] {
        zones.set_item(n, v)?;
    }
    d.set_item("zones", zones)?;
    Ok(d)
}

#[pymodule]
fn ptcg_py(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<VecEnv>()?;
    m.add_function(wrap_pyfunction!(layout, m)?)?;
    Ok(())
}
