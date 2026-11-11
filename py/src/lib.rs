//! `ptcg_py`: a vectorised Pokémon TCG environment for Python (PyO3 + numpy).
//! See py/README.md for the API and token layouts.

mod builder_api;
mod encode;
mod leakdbg;
mod restart;
mod search;
mod view;

use encode::*;
use numpy::{PyArray1, PyArray2, PyArray3, PyArrayMethods};
use ptcg::bots::AgentKind;
use ptcg::cards::Pool;
use ptcg::rng::{mix, Rng};
use ptcg::state::*;
use pyo3::exceptions::{PyIndexError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict};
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
    /// recorded bot decisions (`record_bot_moves`): at most `rec_cap` kept until `bot_moves()` drains them
    rec: Vec<BotRow>,
    rec_cap: usize,
    rec_dropped: u64,
    /// scheduled match of the current game (builder_api), -1 = random decks
    match_id: i64,
    /// `PTCG_LEAK_DEBUG`: the current game's start position and actions (leakdbg)
    trace: Option<Box<leakdbg::Trace>>,
    /// `view::keep_final`: keep a copy of the last finished game in `last` (off by default)
    keep_last: bool,
    last: Option<Box<Game>>,
}

/// One recorded bot decision: the bot seat's own observation (only the used token / action rows) and the
/// index of the action it played in its legal-action list (the action-token order).
struct BotRow {
    ti: Vec<i32>,
    tf: Vec<f32>,
    ai: Vec<i32>,
    af: Vec<f32>,
    n: usize,
    na: usize,
    seat: u8,
    action: i32,
    kind: i8,
    game: u64,
    turn: u16,
}

struct Shared {
    pool: Pool,
    decks: Vec<Vec<u16>>,
    lists: Vec<Vec<(u16, u8)>>,
    track_info: bool,
    max_tokens: usize,
    max_actions: usize,
    sched: builder_api::Sched,
}

fn kind_code(k: AgentKind) -> i8 {
    match k {
        AgentKind::Random => 0,
        AgentKind::Heuristic => 1,
        AgentKind::Greedy(_) => 2,
        AgentKind::Mcts(_) => 3,
    }
}

impl Env {
    fn new_game(&mut self, sh: &Shared) {
        let seed = match sh.sched.pop() {
            Some((m, d, s)) => {
                (self.match_id, self.decks) = (m, d);
                s
            }
            None => {
                let nd = sh.decks.len() as u32;
                self.decks = [self.rng.below(nd) as usize, self.rng.below(nd) as usize];
                self.match_id = -1;
                self.rng.next()
            }
        };
        self.g = Game::new(&sh.pool, &sh.decks[self.decks[0]], &sh.decks[self.decks[1]], seed);
        if sh.track_info {
            self.g.track_info = true;
            self.g.update_info();
        }
        self.decisions = 0;
        if leakdbg::on() {
            self.trace = Some(Box::new(leakdbg::Trace { g0: self.g, acts: Vec::new() }));
        }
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
        if self.keep_last {
            self.last = Some(Box::new(self.g));
        }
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
                    if self.rec_cap > 0 {
                        self.record_bot(sh, a, k);
                    }
                    if let Some(t) = &mut self.trace {
                        t.acts.push(a);
                    }
                    self.g.step(&sh.pool, a);
                    self.decisions += 1;
                }
            }
        }
    }

    /// End the current game now with `winner` (0/1, DRAW) and per-seat rewards `r` (summing to 1), as if it
    /// had finished: the result is reported by the next step() / resign() / adjudicate() and a new game starts.
    fn end_now(&mut self, sh: &Shared, winner: u8, r: [f32; 2]) {
        self.pend_reward[0] += r[0];
        self.pend_reward[1] += r[1];
        self.pend_done = true;
        self.pend_turns = self.g.turn;
        self.pend_winner = if winner <= 1 { winner as i8 } else { 2 };
        self.games += 1;
        if self.keep_last {
            self.last = Some(Box::new(self.g));
        }
        self.new_game(sh);
        self.advance(sh);
    }

    /// Start a new game from the snapshot position `g` (restart.rs): the current game is discarded without a
    /// result, results still pending since the last step() are dropped, and bot seats play up to the next
    /// learner decision. `redeal`: permute the cards hidden from both seats with `seed` (restart.rs).
    fn restore_game(&mut self, sh: &Shared, mut g: Game, decks: [usize; 2], seed: u64, redeal: bool) {
        if redeal {
            restart::redeal_unknown(&mut g, seed);
        }
        let had = g.track_info;
        g.track_info = sh.track_info;
        if sh.track_info && !had {
            g.update_info();
        }
        self.g = g;
        self.decks = decks;
        self.match_id = -1;
        self.decisions = 0;
        let cur = self.games;
        self.rec.retain(|r| r.game != cur); // bot moves of the discarded game
        self.pend_reward = [0.0; 2];
        self.pend_done = false;
        self.pend_winner = -1;
        self.pend_turns = 0;
        if leakdbg::on() {
            self.trace = Some(Box::new(leakdbg::Trace { g0: self.g, acts: Vec::new() }));
        }
        self.advance(sh);
    }

    /// Record the bot decision `a` (about to be played from `self.legal`) with the bot seat's own observation.
    fn record_bot(&mut self, sh: &Shared, a: Action, k: AgentKind) {
        let (t, am) = (sh.max_tokens, sh.max_actions);
        let idx = self.legal.as_slice().iter().position(|&x| x == a);
        let idx = match idx {
            Some(i) if i < am && self.rec.len() < self.rec_cap => i,
            _ => {
                self.rec_dropped += 1;
                return;
            }
        };
        let row = SCRATCH.with(|sc| {
            let sc = &mut *sc.borrow_mut();
            sc.fit(t, am, sh.pool.len());
            let r = encode_env(sh, self, t, am, &mut sc.ti, &mut sc.tf, &mut sc.ai, &mut sc.af, &mut sc.cnt);
            let row = BotRow {
                ti: sc.ti[..r.n * NI].to_vec(),
                tf: sc.tf[..r.n * NF].to_vec(),
                ai: sc.ai[..r.na * NAI].to_vec(),
                af: sc.af[..r.na * NAF].to_vec(),
                n: r.n,
                na: r.na,
                seat: self.g.actor() as u8,
                action: idx as i32,
                kind: kind_code(k),
                game: self.games,
                turn: self.g.turn,
            };
            sc.ti[..r.n * NI].fill(0);
            sc.tf[..r.n * NF].fill(0.0);
            sc.ai[..r.na * NAI].fill(0);
            sc.af[..r.na * NAF].fill(0.0);
            row
        });
        self.rec.push(row);
    }
}

/// Distinct (card id + 1, copies) of `cards`, sorted by id, written into `ids` / `cnt` (length k, zero padded).
/// Returns (total cards, distinct cards that did not fit).
fn multiset(cards: &[u16], ids: &mut [i32], cnt: &mut [i32]) -> (i32, i32) {
    let mut v: Vec<u16> = cards.to_vec();
    v.sort_unstable();
    let (mut k, mut over) = (0usize, 0i32);
    let mut i = 0;
    while i < v.len() {
        let mut j = i;
        while j < v.len() && v[j] == v[i] {
            j += 1;
        }
        if k < ids.len() {
            ids[k] = v[i] as i32 + 1;
            cnt[k] = (j - i) as i32;
            k += 1;
        } else {
            over += 1;
        }
        i = j;
    }
    (v.len() as i32, over)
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

    /// End the games with `plan[i] = Some(w)` (score them with `f(shared, game, w) -> (winner, rewards)`),
    /// reset them, and return step()-style results for all envs (draining pending results).
    fn end_games<'py, F>(&mut self, py: Python<'py>, plan: &[Option<u8>], f: F) -> PyResult<Bound<'py, PyDict>>
    where
        F: Fn(&Shared, &Game, u8) -> (u8, [f32; 2]) + Sync,
    {
        let n = self.envs.len();
        let mut reward = vec![0f32; 2 * n];
        let mut done = vec![false; n];
        let mut turns = vec![0i32; n];
        let mut winner = vec![-1i8; n];
        let sh = self.sh.clone();
        let envs = &mut self.envs;
        let tp = &self.pool_threads;
        let (pr, pd, pt, pw) = (SendPtr(reward.as_mut_ptr()), SendPtr(done.as_mut_ptr()), SendPtr(turns.as_mut_ptr()), SendPtr(winner.as_mut_ptr()));
        py.detach(|| {
            tp.install(|| {
                envs.par_iter_mut().enumerate().with_min_len(8).for_each(|(i, e)| {
                    let (pr, pd, pt, pw) = (pr, pd, pt, pw);
                    if let Some(w0) = plan[i] {
                        let (w, r) = f(&sh, &e.g, w0);
                        e.end_now(&sh, w, r);
                    }
                    // SAFETY: each env writes only its own entries of the result vectors, which outlive the scope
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
        let sh = Arc::new(Shared { pool, decks: dl, lists, track_info, max_tokens, max_actions, sched: Default::default() });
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
                rec: Vec::new(),
                rec_cap: 0,
                rec_dropped: 0,
                match_id: -1,
                trace: None,
                keep_last: false,
                last: None,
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
                    if let Some(t) = &mut e.trace {
                        t.acts.push(a);
                    }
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
                    .enumerate()
                    .map(|(ei, e)| {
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
                                    if leakdbg::on() && !bad {
                                        let (ta, tb) = ((&buf.ti[..], &buf.tf[..], &buf.ai[..], &buf.af[..], &buf.mk[..]), (&b2.ti[..], &b2.tf[..], &b2.ai[..], &b2.af[..], &b2.mk[..]));
                                        let mut la = ActList::new();
                                        orig.legal(&sh.pool, &mut la);
                                        eprintln!("{}", leakdbg::report(&sh.pool, ei, &orig, &e.g, me, ta, tb, la.as_slice(), e.legal.as_slice(), e.trace.as_deref()));
                                    }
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

    // ------------------------------------------------------------------ training extras (additive API)

    /// teacher_actions(kind, seed=0, envs=None) -> int32 (N,)
    /// The move a Rust bot (`kind`: "random" | "heuristic" | "greedy[:worlds]" | "mcts[:iters]") would play
    /// for the acting seat of every env, as an index into the CURRENT legal-action list (the action-token
    /// order of observe(); always < n_actions). The bot sees the game from the acting seat only (searching
    /// bots look ahead on `determinize`d copies), and is offered the first `max_actions` legal actions, i.e.
    /// exactly the actions the learner can pick. Nothing is played and no env state (game or env RNG)
    /// changes, so calling it never alters later observe() / step() results. Envs not in `envs` get -1.
    /// Bot RNG = mix(seed, env, game/decision counter): pass a different `seed` per call for fresh draws.
    /// Runs on the env thread pool with the GIL released.
    #[pyo3(signature = (kind, seed=0, envs=None))]
    fn teacher_actions<'py>(&self, py: Python<'py>, kind: &str, seed: u64, envs: Option<Vec<usize>>) -> PyResult<Bound<'py, PyArray1<i32>>> {
        let k = AgentKind::parse(kind).map_err(PyValueError::new_err)?;
        let n = self.envs.len();
        let mut want = vec![envs.is_none(); n];
        if let Some(ids) = &envs {
            for &i in ids {
                self.check_env(i)?;
                want[i] = true;
            }
        }
        let sh = self.sh.clone();
        let am = self.max_actions;
        let envs = &self.envs;
        let tp = &self.pool_threads;
        let out: Vec<i32> = py.detach(|| {
            tp.install(|| {
                envs.par_iter()
                    .enumerate()
                    .with_min_len(1)
                    .map(|(i, e)| {
                        if !want[i] || e.legal.n == 0 {
                            return -1;
                        }
                        let legal = &e.legal.as_slice()[..e.legal.n.min(am)];
                        let mut agent = k.make(mix(seed, i as u64, (e.games << 24) ^ e.decisions as u64));
                        let a = agent.act(&sh.pool, &e.g, legal);
                        legal.iter().position(|&x| x == a).map_or(-1, |p| p as i32)
                    })
                    .collect()
            })
        });
        Ok(PyArray1::from_vec(py, out))
    }

    /// record_bot_moves(cap=4096): while cap > 0, every decision a Rust bot seat makes inside step() /
    /// reset() / set_bot() / resign() / adjudicate() is recorded with the bot seat's own observation (the same
    /// encoding observe() would give that seat) and the index of the action it played. At most `cap` rows are
    /// kept per env until bot_moves() drains them (extra decisions, and moves past max_actions, are counted
    /// in bot_moves()["dropped"]). cap = 0 (the default) turns recording off; recorded rows are kept.
    /// Recording does not change any game: observe() / step() results are identical with it on or off.
    #[pyo3(signature = (cap=4096))]
    fn record_bot_moves(&mut self, cap: usize) {
        for e in &mut self.envs {
            e.rec_cap = cap;
        }
    }

    /// bot_moves() -> dict, draining the rows recorded since the last call (M rows, in env order, then in
    /// play order). Arrays padded like observe(): tok_int (M, T, 8), tok_float (M, T, 48), tok_len (M,),
    /// act_int (M, A, 10), act_float (M, A, 4), act_mask (M, A), n_actions (M,), plus seat (M,) int32 (the bot
    /// seat = the observing seat), env (M,) int32, game (M,) int64 (games finished in that env before this
    /// one: the game ends at the env's next done with that count), turn (M,) int32, action (M,) int32 (the
    /// chosen action-token index), bot (M,) int8 (0 random, 1 heuristic, 2 greedy, 3 mcts), and dropped
    /// (int, decisions not recorded since the last call).
    fn bot_moves<'py>(&mut self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let (t, am) = (self.max_tokens, self.max_actions);
        let m: usize = self.envs.iter().map(|e| e.rec.len()).sum();
        let mut ti = vec![0i32; m * t * NI];
        let mut tf = vec![0f32; m * t * NF];
        let mut ai = vec![0i32; m * am * NAI];
        let mut af = vec![0f32; m * am * NAF];
        let mut mk = vec![false; m * am];
        let mut tl = Vec::with_capacity(m);
        let mut na = Vec::with_capacity(m);
        let mut seat = Vec::with_capacity(m);
        let mut env = Vec::with_capacity(m);
        let mut game = Vec::with_capacity(m);
        let mut turn = Vec::with_capacity(m);
        let mut act = Vec::with_capacity(m);
        let mut bot = Vec::with_capacity(m);
        let mut dropped = 0u64;
        let mut r = 0;
        for (i, e) in self.envs.iter_mut().enumerate() {
            dropped += e.rec_dropped;
            e.rec_dropped = 0;
            for row in e.rec.drain(..) {
                ti[r * t * NI..r * t * NI + row.n * NI].copy_from_slice(&row.ti);
                tf[r * t * NF..r * t * NF + row.n * NF].copy_from_slice(&row.tf);
                ai[r * am * NAI..r * am * NAI + row.na * NAI].copy_from_slice(&row.ai);
                af[r * am * NAF..r * am * NAF + row.na * NAF].copy_from_slice(&row.af);
                mk[r * am..r * am + row.na].fill(true);
                tl.push(row.n as i32);
                na.push(row.na as i32);
                seat.push(row.seat as i32);
                env.push(i as i32);
                game.push(row.game as i64);
                turn.push(row.turn as i32);
                act.push(row.action);
                bot.push(row.kind);
                r += 1;
            }
        }
        let d = PyDict::new(py);
        d.set_item("tok_int", PyArray1::from_vec(py, ti).reshape([m, t, NI])?)?;
        d.set_item("tok_float", PyArray1::from_vec(py, tf).reshape([m, t, NF])?)?;
        d.set_item("tok_len", PyArray1::from_vec(py, tl))?;
        d.set_item("act_int", PyArray1::from_vec(py, ai).reshape([m, am, NAI])?)?;
        d.set_item("act_float", PyArray1::from_vec(py, af).reshape([m, am, NAF])?)?;
        d.set_item("act_mask", PyArray1::from_vec(py, mk).reshape([m, am])?)?;
        d.set_item("n_actions", PyArray1::from_vec(py, na))?;
        d.set_item("seat", PyArray1::from_vec(py, seat))?;
        d.set_item("env", PyArray1::from_vec(py, env))?;
        d.set_item("game", PyArray1::from_vec(py, game))?;
        d.set_item("turn", PyArray1::from_vec(py, turn))?;
        d.set_item("action", PyArray1::from_vec(py, act))?;
        d.set_item("bot", PyArray1::from_vec(py, bot))?;
        d.set_item("dropped", dropped)?;
        Ok(d)
    }

    /// hidden_labels(k=64) -> dict.  TRAINING-ONLY ground truth: the hidden zones of the current game, per
    /// env, relative to the acting seat of observe() (row i = env i; works with bot seats too). It reads
    /// information the acting seat cannot see: use it only as loss targets / diagnostics, NEVER as policy or
    /// value input (that would be a leak; leak_check() does not cover it).
    /// For each of `opp_hand` (opponent's hand), `opp_deck` (opponent's remaining deck, any order),
    /// `opp_prize` (opponent's Prizes), `my_prize` (the acting seat's own Prizes), `my_deck` (its remaining
    /// deck) and `opp_list` (the opponent's full decklist):
    ///   <name>_ids (N, k) int32 distinct card ids + 1 sorted by id (0 = padding),
    ///   <name>_cnt (N, k) int32 copies of each, <name>_n (N,) int32 total cards in the zone.
    /// Also seat (N,) int32 (the acting seat) and truncated (int, distinct cards that did not fit in k; a
    /// 60-card deck has at most 60 distinct cards, so k >= 60 never truncates).
    #[pyo3(signature = (k=64))]
    fn hidden_labels<'py>(&self, py: Python<'py>, k: usize) -> PyResult<Bound<'py, PyDict>> {
        const NAMES: [&str; 6] = ["opp_hand", "opp_deck", "opp_prize", "my_prize", "my_deck", "opp_list"];
        let n = self.envs.len();
        let mut ids: Vec<Vec<i32>> = (0..6).map(|_| vec![0i32; n * k]).collect();
        let mut cnt: Vec<Vec<i32>> = (0..6).map(|_| vec![0i32; n * k]).collect();
        let mut tot: Vec<Vec<i32>> = (0..6).map(|_| vec![0i32; n]).collect();
        let mut seat = vec![0i32; n];
        let mut over = 0i64;
        let mut list = Vec::with_capacity(60);
        for (i, e) in self.envs.iter().enumerate() {
            let me = e.g.actor();
            let op = 1 - me;
            seat[i] = me as i32;
            list.clear();
            for &(c, m) in &self.sh.lists[e.decks[op]] {
                list.extend(std::iter::repeat_n(c, m as usize));
            }
            let zones: [&[u16]; 6] =
                [e.g.p[op].hand.as_slice(), e.g.p[op].deck.as_slice(), e.g.p[op].prizes.as_slice(), e.g.p[me].prizes.as_slice(), e.g.p[me].deck.as_slice(), &list];
            for z in 0..6 {
                let (t, o) = multiset(zones[z], &mut ids[z][i * k..(i + 1) * k], &mut cnt[z][i * k..(i + 1) * k]);
                tot[z][i] = t;
                over += o as i64;
            }
        }
        let d = PyDict::new(py);
        for (z, name) in NAMES.iter().enumerate() {
            d.set_item(format!("{name}_ids"), PyArray1::from_vec(py, std::mem::take(&mut ids[z])).reshape([n, k])?)?;
            d.set_item(format!("{name}_cnt"), PyArray1::from_vec(py, std::mem::take(&mut cnt[z])).reshape([n, k])?)?;
            d.set_item(format!("{name}_n"), PyArray1::from_vec(py, std::mem::take(&mut tot[z])))?;
        }
        d.set_item("seat", PyArray1::from_vec(py, seat))?;
        d.set_item("truncated", over)?;
        Ok(d)
    }

    /// resign(envs, seats=None) -> dict like step(): the given seat (default: the acting seat of observe())
    /// of each listed env concedes, so the other seat wins (+1 / 0). The game is reset at once with new
    /// random decks (bot seats then play up to the next learner decision). Returns reward (N, 2), done (N,),
    /// turns (N,), winner (N,) for ALL envs, including results still pending from set_bot(); envs that did
    /// not finish have done = False and zero rewards.
    #[pyo3(signature = (envs, seats=None))]
    fn resign<'py>(&mut self, py: Python<'py>, envs: Vec<usize>, seats: Option<Vec<usize>>) -> PyResult<Bound<'py, PyDict>> {
        if let Some(s) = &seats {
            if s.len() != envs.len() {
                return Err(PyValueError::new_err("seats must have one entry per env"));
            }
            if s.iter().any(|&x| x > 1) {
                return Err(PyValueError::new_err("seats must be 0 or 1"));
            }
        }
        let mut plan: Vec<Option<u8>> = vec![None; self.envs.len()];
        for (j, &i) in envs.iter().enumerate() {
            self.check_env(i)?;
            let loser = match &seats {
                Some(s) => s[j],
                None => self.envs[i].g.actor(),
            };
            plan[i] = Some(1 - loser as u8);
        }
        self.end_games(py, &plan, |_, _, w| (w, if w == 0 { [1.0, 0.0] } else { [0.0, 1.0] }))
    }

    /// adjudicate(envs, margin=0.0, soft=False) -> dict like resign(): end the listed games now and score
    /// them with the engine's static evaluation `ptcg::bots::evaluate` (prizes taken, board HP / energy /
    /// stages, hand and deck size: public information only), v = evaluate(seat 0). Seat 0 wins if
    /// v > margin, seat 1 if v < -margin, else a draw (0.5 / 0.5). soft=True instead pays
    /// reward = (p, 1 - p) with p = sigmoid(v / 150) (the squashing the MCTS bot uses); winner is still
    /// the hard result. Rewards sum to 1 either way.
    #[pyo3(signature = (envs, margin=0.0, soft=false))]
    fn adjudicate<'py>(&mut self, py: Python<'py>, envs: Vec<usize>, margin: f32, soft: bool) -> PyResult<Bound<'py, PyDict>> {
        let mut plan: Vec<Option<u8>> = vec![None; self.envs.len()];
        for &i in &envs {
            self.check_env(i)?;
            plan[i] = Some(0); // the winner is decided per env below
        }
        self.end_games(py, &plan, move |sh, g, _| {
            let v = ptcg::bots::evaluate(&sh.pool, g, 0);
            let w = if v > margin {
                0
            } else if v < -margin {
                1
            } else {
                DRAW
            };
            let r = if soft {
                let p = 1.0 / (1.0 + (-v / 150.0).exp());
                [p, 1.0 - p]
            } else {
                match w {
                    0 => [1.0, 0.0],
                    1 => [0.0, 1.0],
                    _ => [0.5, 0.5],
                }
            };
            (w, r)
        })
    }

    // ------------------------------------------------------------------ restarts (Go-Explore, additive API)

    /// snapshot(envs) -> list[bytes]: the full current game of each listed env (both seats' hidden cards
    /// included) plus its deck ids, for restore(). Format and validity rules: py/src/restart.rs (same build only).
    /// Read-only: never changes any env.
    fn snapshot<'py>(&self, py: Python<'py>, envs: Vec<usize>) -> PyResult<Vec<Bound<'py, PyBytes>>> {
        let mut out = Vec::with_capacity(envs.len());
        for &i in &envs {
            self.check_env(i)?;
            let e = &self.envs[i];
            let fps = [restart::deck_fp(&self.sh.decks[e.decks[0]]), restart::deck_fp(&self.sh.decks[e.decks[1]])];
            out.push(PyBytes::new(py, &restart::encode(&e.g, e.decks, fps)));
        }
        Ok(out)
    }

    /// restore(envs, snaps, seed=0, redeal=True) -> list[bool]: start a NEW game in env envs[j] from snapshot
    /// snaps[j]. The env's current game is discarded with no result (no done / reward is ever reported for
    /// it) and results pending since the last step() are dropped, so call it right after a step() that
    /// reported done for that env (before the next observe()). The restored game counts as a fresh game: decision
    /// counter 0, match id -1 (not a scheduled match), same decks as the snapshot; bot seats (set_bot) then play
    /// up to the next learner decision; its end is reported by step() like any game. redeal=True permutes the
    /// deck / Prize positions hidden from BOTH seats with mix(seed, env) and re-seeds the game RNG (restart.rs),
    /// so the continuation is not a replay; hands, public zones and anything either seat knows stay exact.
    /// Returns ok per entry: False (env left untouched) when the snapshot's deck ids no longer name the same
    /// decklists (set_decks since). Malformed bytes, finished games or repeated envs raise ValueError.
    #[pyo3(signature = (envs, snaps, seed=0, redeal=true))]
    fn restore(&mut self, envs: Vec<usize>, snaps: Vec<Vec<u8>>, seed: u64, redeal: bool) -> PyResult<Vec<bool>> {
        if envs.len() != snaps.len() {
            return Err(PyValueError::new_err("restore: envs and snaps differ in length"));
        }
        let mut seen = vec![false; self.envs.len()];
        let mut dec = Vec::with_capacity(envs.len());
        for (&i, b) in envs.iter().zip(&snaps) {
            self.check_env(i)?;
            if std::mem::replace(&mut seen[i], true) {
                return Err(PyValueError::new_err(format!("restore: env {i} listed twice")));
            }
            let d = restart::decode(b).map_err(|m| PyValueError::new_err(format!("restore env {i}: {m}")))?;
            if d.g.is_over() {
                return Err(PyValueError::new_err(format!("restore env {i}: the snapshot's game is over")));
            }
            dec.push(d);
        }
        let sh = self.sh.clone();
        let nd = sh.decks.len();
        let mut ok = Vec::with_capacity(envs.len());
        for (&i, d) in envs.iter().zip(dec) {
            let valid = d.decks.iter().zip(d.fps).all(|(&k, fp)| k < nd && restart::deck_fp(&sh.decks[k]) == fp);
            if valid {
                self.envs[i].restore_game(&sh, d.g, d.decks, mix(seed, i as u64, 0x4e57), redeal);
            }
            ok.push(valid);
        }
        Ok(ok)
    }

    /// cell_features(envs=None) -> int32 (n, 18): generic position features of each env from its ACTING
    /// seat's view (public information + that seat's own hand / deck sizes; nothing deck-specific), for
    /// archive cells: 0 own deck id, 1 opponent deck id, 2 turn, 3 own Prizes left, 4 opponent Prizes left,
    /// 5/6/7 own Pokemon in play that are Basic / Stage 1 / Stage 2, 8 Energy cards attached to own Pokemon,
    /// 9 own hand, 10 own deck, 11 own discard, 12 opponent Pokemon in play, 13 of them evolved, 14 Energy on
    /// them, 15 opponent hand size, 16 acting seat, 17 phase (0 main, 1 choice, 2 promote, 3 setup, 4 over).
    #[pyo3(signature = (envs=None))]
    fn cell_features<'py>(&self, py: Python<'py>, envs: Option<Vec<usize>>) -> PyResult<Bound<'py, PyArray2<i32>>> {
        let ids: Vec<usize> = envs.unwrap_or_else(|| (0..self.envs.len()).collect());
        let k = restart::NCELL;
        let mut out = vec![0i32; ids.len() * k];
        for (j, &i) in ids.iter().enumerate() {
            self.check_env(i)?;
            let e = &self.envs[i];
            restart::cell_features(&self.sh.pool, &e.g, e.g.actor(), e.decks, &mut out[j * k..(j + 1) * k]);
        }
        PyArray1::from_vec(py, out).reshape([ids.len(), k])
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
    m.add_class::<search::SearchPool>()?;
    m.add_function(wrap_pyfunction!(layout, m)?)?;
    builder_api::register(m)?;
    view::register(m)?;
    Ok(())
}
