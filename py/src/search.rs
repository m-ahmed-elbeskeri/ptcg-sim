//! `SearchPool`: determinized game copies for play-time search driven from Python (network-guided pUCT,
//! py/python/search/). Additive: nothing here touches a `VecEnv`'s games, RNGs or buffers (`spawn` only
//! reads them), so `VecEnv.observe()` / `step()` are byte-identical with or without search.
//!
//! A copy is spawned from the acting seat's information only:
//!   1. `Game::determinize_with` (opponent's hidden cards sampled from the opponent model's posterior over
//!      decklists given what the seat has seen; the seat's own unknown deck / Prizes re-dealt; the game RNG
//!      re-seeded from `seed`, so future draws / coin flips are a fresh sample, not the real ones);
//!   2. canonicalisation: each player's hidden positions (the ones `fixed_hidden` does not pin) are
//!      gathered, sorted and re-shuffled with an RNG seeded from `seed` only. The copy is then a function of
//!      (the seat's view, seed): two real games the seat cannot tell apart give byte-identical copies
//!      (`leak_test` checks exactly this).
//! The opponent's decklist (its DECKLIST tokens when an opponent node is encoded from its own seat) is the
//! multiset of every card it owns in the copy, i.e. the sampled list.
//!
//! Per-simulation determinization (ISMCTS, py/python/search/ismcts.py): `set_roots` stores each env's
//! position + the acting seat's posterior once; `sample(root, seed)` makes one fresh copy per simulation
//! (same `make_copy`, so a world is a function of the root seat's view and the seed, and every later draw /
//! shuffle / coin flip comes from that world's re-dealt hidden zones and re-seeded RNG); `advance` steps
//! copies in place; `keys` gives each legal action a world-independent identity (`action_key`).

use crate::encode::*;
use crate::{Shared, VecEnv, SendPtr, Scratch, SCRATCH};
use numpy::{PyArray1, PyArrayMethods};
use ptcg::cards::Src;
use ptcg::oppmodel::{DeckModel, Posterior};
use ptcg::rng::{mix, Rng};
use ptcg::state::*;
use pyo3::exceptions::{PyIndexError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyDict;
use rayon::prelude::*;
use std::sync::Arc;

/// Decisions a copy may take beyond its spawn point before it counts as a draw (runaway guard).
const MAX_COPY_DECISIONS: u32 = 4000;

#[derive(Clone)]
struct SNode {
    g: Game,
    /// decklist per seat used for that seat's DECKLIST tokens: the spawning seat's own list, the sampled one
    lists: Arc<[Vec<(u16, u8)>; 2]>,
    decisions: u32,
}

impl SNode {
    /// Terminal: 0/1 winner, 2 draw (stuck / runaway / turn limit), None = a seat must decide.
    fn result(&self, sh: &Shared, legal: &mut ActList) -> Option<u8> {
        if self.g.is_over() {
            return Some(if self.g.winner <= 1 { self.g.winner } else { DRAW });
        }
        if self.decisions >= MAX_COPY_DECISIONS {
            return Some(DRAW);
        }
        self.g.legal(&sh.pool, legal);
        if legal.n == 0 {
            return Some(DRAW);
        }
        None
    }
}

/// The multiset of every card player q owns in `g` (hand, deck, Prizes and all public / held cards).
fn owned_list(g: &Game, q: usize) -> Vec<(u16, u8)> {
    let mut v: Vec<u16> = Vec::with_capacity(64);
    let pl = &g.p[q];
    v.extend_from_slice(pl.hand.as_slice());
    v.extend_from_slice(pl.deck.as_slice());
    // face-down Prizes only: face-up ones are reported by public_cards
    for (k, &c) in pl.prizes.as_slice().iter().enumerate() {
        if pl.prize_up & (1 << k) == 0 {
            v.push(c);
        }
    }
    g.public_cards(q, true, &mut |c| v.push(c));
    v.sort_unstable();
    let mut out: Vec<(u16, u8)> = Vec::new();
    for c in v {
        match out.last_mut() {
            Some(x) if x.0 == c => x.1 = x.1.saturating_add(1),
            _ => out.push((c, 1)),
        }
    }
    out
}

/// Re-deal player q's hidden positions of `g` (those `fixed_hidden(obs, q)` does not pin) as a sorted
/// multiset shuffled by `r`, so the result depends only on the multiset and the RNG, not on the input order.
fn canonical_redeal(g: &mut Game, obs: usize, q: usize, r: &mut Rng) {
    let fx = g.fixed_hidden(obs, q);
    if q == obs {
        let ch = &g.choice;
        let searching = g.phase == Phase::Choose(obs as u8) && ch.kind == ChoiceKind::PickCard && ch.who as usize == obs && matches!(ch.zone, Src::Deck | Src::Top | Src::Bottom);
        if searching {
            return;
        }
    }
    let mut buf: Vec<u16> = Vec::with_capacity(80);
    let pl = &g.p[q];
    for (i, &c) in pl.hand.as_slice().iter().enumerate() {
        if fx.hand & (1 << i) == 0 {
            buf.push(c);
        }
    }
    for (i, &c) in pl.deck.as_slice().iter().enumerate() {
        if fx.deck & (1 << i) == 0 {
            buf.push(c);
        }
    }
    for (i, &c) in pl.prizes.as_slice().iter().enumerate() {
        if fx.prizes & (1 << i) == 0 {
            buf.push(c);
        }
    }
    buf.sort_unstable();
    r.shuffle(&mut buf);
    let gp = &mut g.p[q];
    let mut k = 0;
    for i in 0..gp.hand.len() {
        if fx.hand & (1 << i) == 0 {
            gp.hand.c[i] = buf[k];
            k += 1;
        }
    }
    for i in 0..gp.deck.len() {
        if fx.deck & (1 << i) == 0 {
            gp.deck.c[i] = buf[k];
            k += 1;
        }
    }
    for i in 0..gp.prizes.len() {
        if fx.prizes & (1 << i) == 0 {
            gp.prizes.c[i] = buf[k];
            k += 1;
        }
    }
}

/// One determinized copy of `g` from seat `me`'s view (see the module doc).
fn make_copy(sh: &Shared, model: Option<&DeckModel>, post: Option<&Posterior>, g: &Game, me: usize, my_list: &[(u16, u8)], seed: u64) -> SNode {
    let mut c = match (model, post) {
        (Some(m), Some(p)) => g.determinize_with(&sh.pool, me, seed, p, m),
        _ => g.determinize(me, seed),
    };
    let mut r = Rng::new(mix(seed, 0xc0b1, 0x5eac));
    canonical_redeal(&mut c, me, me, &mut r);
    canonical_redeal(&mut c, me, 1 - me, &mut r);
    c.rng = Rng::new(r.next());
    c.track_info = sh.track_info;
    let opp = owned_list(&c, 1 - me);
    let mut lists = [Vec::new(), Vec::new()];
    lists[me] = my_list.to_vec();
    lists[1 - me] = opp;
    SNode { g: c, lists: Arc::new(lists), decisions: 0 }
}


/// The game a root (or a leak test's alternative world) starts from, and its acting seat. `alt`: an
/// alternative true game the seat cannot tell apart from `g` (its opponent's hidden cards re-sampled from
/// the model, its own unknown cards re-dealt).
fn root_game(sh: &Shared, model: Option<&DeckModel>, g: &Game, alt: Option<u64>) -> (Game, usize) {
    let me = g.actor();
    let base = match alt {
        None => *g,
        Some(a) => match model {
            Some(m) => g.determinize_with(&sh.pool, me, a, &m.posterior(g, 1 - me), m),
            None => g.determinize(me, a),
        },
    };
    (base, me)
}

/// Play action-token index `a` in `n` (then, with `skip`, every forced single-action decision).
fn step_node(sh: &Shared, mut n: SNode, a: i64, am: usize, skip: bool) -> Result<SNode, String> {
    let mut legal = ActList::new();
    if n.result(sh, &mut legal).is_some() {
        return Err("expand: the position is terminal".to_string());
    }
    if a < 0 || a >= legal.n as i64 || a >= am as i64 {
        return Err(format!("expand: action {a} out of range ({} legal)", legal.n.min(am)));
    }
    n.g.step(&sh.pool, legal.a[a as usize]);
    n.decisions += 1;
    while skip && n.result(sh, &mut legal).is_none() && legal.n == 1 {
        n.g.step(&sh.pool, legal.a[0]);
        n.decisions += 1;
    }
    Ok(n)
}

/// A search root for per-simulation determinization (`set_roots` / `sample`): the position, the acting
/// seat, its decklist and the opponent-list posterior given what it has seen (computed once per root).
struct Root {
    g: Game,
    me: usize,
    post: Option<Arc<Posterior>>,
    my_list: Vec<(u16, u8)>,
}

/// A stable identity of action `a` of the actor of `g` across worlds the root seat cannot tell apart
/// (ISMCTS trees are keyed by it): `Action::parts` with the hand index replaced by the card id at that
/// index (hand order differs across sampled worlds once a hidden card is drawn; two copies of a card in
/// hand give the same key, i.e. the same move). Layout: verb << 40 | source << 20 | target (source: a
/// card id -- hand card or `Pick`'s card --, a slot, an option or an attack index; target: a slot / Trainer
/// target code). Action indices are not stable: they depend on hand order and on the legal set.
pub fn action_key(g: &Game, a: &Action) -> i64 {
    let (v, s, t) = a.parts();
    let pl = &g.p[g.actor()];
    let card = |h: u16| -> u16 { if (h as usize) < pl.hand.len() { pl.hand.c[h as usize] } else { 0xffff } };
    let s = match *a {
        Action::SetupActive(_) | Action::SetupBench(_) | Action::PlayBasic(_) | Action::HandAbility(_) | Action::Evolve(..) | Action::Attach(..) | Action::Trainer(..) => card(s),
        _ => s,
    };
    ((v as i64) << 40) | ((s as i64) << 20) | t as i64
}

/// Determinized search copies, stepped and encoded in batch (rows = handles).
#[pyclass(module = "ptcg_py")]
pub struct SearchPool {
    sh: Arc<Shared>,
    model: Option<Arc<DeckModel>>,
    nodes: Vec<Option<SNode>>,
    free: Vec<usize>,
    /// roots for per-simulation determinization (`set_roots` / `sample`)
    roots: Vec<Root>,
    tp: rayon::ThreadPool,
    skip_forced: bool,
    max_tokens: usize,
    max_actions: usize,
}

impl SearchPool {
    fn alloc(&mut self, n: SNode) -> i64 {
        match self.free.pop() {
            Some(i) => {
                self.nodes[i] = Some(n);
                i as i64
            }
            None => {
                self.nodes.push(Some(n));
                (self.nodes.len() - 1) as i64
            }
        }
    }
    fn get(&self, h: i64) -> PyResult<&SNode> {
        if h < 0 || h as usize >= self.nodes.len() {
            return Err(PyIndexError::new_err(format!("handle {h} out of range")));
        }
        self.nodes[h as usize].as_ref().ok_or_else(|| PyIndexError::new_err(format!("handle {h} was freed")))
    }
    /// keys / n_actions / seat / terminal / winner of copies (`keys`).
    fn keys_dict<'py>(&self, py: Python<'py>, hs: &[i64]) -> PyResult<Bound<'py, PyDict>> {
        let am = self.max_actions;
        let m = hs.len();
        let mut nodes: Vec<&SNode> = Vec::with_capacity(m);
        for &h in hs {
            nodes.push(self.get(h)?);
        }
        let sh = &self.sh;
        let rows: Vec<(Vec<i64>, i32, i32, bool, i8)> = py.detach(|| {
            self.tp.install(|| {
                nodes
                    .par_iter()
                    .map(|n| {
                        let mut legal = ActList::new();
                        let seat = n.g.actor() as i32;
                        let mut k = vec![-1i64; am];
                        match n.result(sh, &mut legal) {
                            Some(w) => (k, 0, seat, true, w as i8),
                            None => {
                                let na = legal.n.min(am);
                                for (i, a) in legal.a[..na].iter().enumerate() {
                                    k[i] = action_key(&n.g, a);
                                }
                                (k, na as i32, seat, false, -1)
                            }
                        }
                    })
                    .collect()
            })
        });
        let mut keys = Vec::with_capacity(m * am);
        let (mut na, mut seat, mut term, mut win) = (Vec::with_capacity(m), Vec::with_capacity(m), Vec::with_capacity(m), Vec::with_capacity(m));
        for (k, n, s, t, w) in rows {
            keys.extend_from_slice(&k);
            na.push(n);
            seat.push(s);
            term.push(t);
            win.push(w);
        }
        let d = PyDict::new(py);
        d.set_item("keys", PyArray1::from_vec(py, keys).reshape([m, am])?)?;
        d.set_item("n_actions", PyArray1::from_vec(py, na))?;
        d.set_item("seat", PyArray1::from_vec(py, seat))?;
        d.set_item("terminal", PyArray1::from_vec(py, term))?;
        d.set_item("winner", PyArray1::from_vec(py, win))?;
        Ok(d)
    }
    fn spawn_nodes(&self, env: &VecEnv, ids: &[usize], k: usize, seed: u64, alt: Option<u64>) -> PyResult<Vec<SNode>> {
        for &i in ids {
            env.check_env(i)?;
        }
        let sh = &self.sh;
        let model = self.model.as_deref();
        let out: Vec<Vec<SNode>> = self.tp.install(|| {
            ids.par_iter()
                .map(|&i| {
                    let e = &env.envs[i];
                    // `alt`: spawn from another world the seat cannot tell apart from the real one (leak_test)
                    let (base, me) = root_game(sh, model, &e.g, alt);
                    let post = model.map(|m| m.posterior(&base, 1 - me));
                    let my_list = &sh.lists[e.decks[me]];
                    (0..k).map(|j| make_copy(sh, model, post.as_ref(), &base, me, my_list, mix(seed, i as u64, j as u64))).collect()
                })
                .collect()
        });
        Ok(out.into_iter().flatten().collect())
    }
}

/// Fingerprint of everything hidden + both seats' encodings of a copy (leak_test).
fn node_print(sh: &Shared, n: &SNode, t: usize, am: usize) -> Vec<u64> {
    let mut v: Vec<u64> = Vec::new();
    for q in 0..2 {
        let pl = &n.g.p[q];
        for z in [pl.hand.as_slice(), pl.deck.as_slice(), pl.prizes.as_slice()] {
            v.push(z.len() as u64);
            v.extend(z.iter().map(|&c| c as u64));
        }
        v.extend(n.lists[q].iter().map(|&(c, m)| ((c as u64) << 8) | m as u64));
    }
    v.push(n.g.rng.0);
    let mut legal = ActList::new();
    n.g.legal(&sh.pool, &mut legal);
    let (mut ti, mut tf, mut ai, mut af) = (vec![0i32; t * NI], vec![0f32; t * NF], vec![0i32; am * NAI], vec![0f32; am * NAF]);
    let mut cnt = vec![0u16; sh.pool.len()];
    let mut ents = Vec::new();
    let (nt, na) = encode_node(sh, &n.g, &n.lists[n.g.actor()], &legal, t, am, &mut ti, &mut tf, &mut ai, &mut af, &mut cnt, &mut ents);
    v.push(nt as u64);
    v.push(na as u64);
    v.extend(ti.iter().map(|&x| x as u32 as u64));
    v.extend(tf.iter().map(|&x| x.to_bits() as u64));
    v.extend(ai.iter().map(|&x| x as u32 as u64));
    v.extend(af.iter().map(|&x| x.to_bits() as u64));
    v
}

/// Encode the actor of `g` (buffers zeroed by the caller). Returns (tokens, action rows).
#[allow(clippy::too_many_arguments)]
fn encode_node(
    sh: &Shared,
    g: &Game,
    list: &[(u16, u8)],
    legal: &ActList,
    t: usize,
    am: usize,
    ti: &mut [i32],
    tf: &mut [f32],
    ai: &mut [i32],
    af: &mut [f32],
    cnt: &mut [u16],
    ents: &mut Vec<Ent>,
) -> (usize, usize) {
    let me = g.actor();
    let mut w = Writer { ti, tf, n: 0, max: t, dropped: 0, ents, cnt, hand: (0, 0), poke: [-1; 2 * N_SLOTS] };
    encode_obs(&sh.pool, g, me, list, &mut w);
    let (n, hand, poke) = (w.n, w.hand, w.poke);
    let lk = Look { ents, hand, poke };
    let na = legal.n.min(am);
    for k in 0..na {
        encode_action(&sh.pool, g, me, &legal.a[k], &lk, &mut ai[k * NAI..(k + 1) * NAI], &mut af[k * NAF..(k + 1) * NAF]);
    }
    (n, na)
}

#[pymethods]
impl SearchPool {
    /// SearchPool(env, model="env", threads=0, skip_forced=True)
    /// model: "env" = opponent-decklist model over the env's own deck lists (the prior the env deals from),
    ///        "oracle" = `Game::determinize` (re-deals the opponent's TRUE remaining cards: leaks its list),
    ///        or a directory of lists (`DeckModel::load`).
    /// skip_forced: `expand` keeps stepping while the position has exactly one legal action.
    #[new]
    #[pyo3(signature = (env, model="env", threads=0, skip_forced=true))]
    fn new(env: &VecEnv, model: &str, threads: usize, skip_forced: bool) -> PyResult<SearchPool> {
        let sh = env.sh.clone();
        let model = match model {
            "oracle" => None,
            "env" => {
                let lists = env
                    .deck_paths
                    .iter()
                    .zip(sh.decks.iter())
                    .map(|(p, d)| {
                        let pb = std::path::Path::new(p);
                        let folder = pb.parent().and_then(|x| x.file_name()).map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                        let stem = pb.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                        (format!("{folder}/{stem}"), d.clone())
                    })
                    .collect();
                Some(Arc::new(DeckModel::from_lists(&sh.pool, lists, &[])))
            }
            dir => {
                let m = DeckModel::load(&sh.pool, dir, &[]);
                if m.is_empty() {
                    return Err(PyValueError::new_err(format!("no deck list loaded from {dir}")));
                }
                Some(Arc::new(m))
            }
        };
        let threads = if threads == 0 { ptcg::par::threads() } else { threads };
        let tp = rayon::ThreadPoolBuilder::new().num_threads(threads).build().map_err(|e| PyValueError::new_err(e.to_string()))?;
        Ok(SearchPool { sh, model, nodes: Vec::new(), free: Vec::new(), roots: Vec::new(), tp, skip_forced, max_tokens: env.max_tokens, max_actions: env.max_actions })
    }

    /// spawn(env, envs, k, seed) -> int64 handles (len(envs) * k, env-major): k determinized copies of each
    /// listed env's current position, from its acting seat's view. Copy j of env i uses seed mix(seed, i, j).
    /// The env is only read (its game, RNG and buffers are untouched).
    fn spawn<'py>(&mut self, py: Python<'py>, env: &VecEnv, envs: Vec<usize>, k: usize, seed: u64) -> PyResult<Bound<'py, PyArray1<i64>>> {
        let nodes = py.detach(|| self.spawn_nodes(env, &envs, k, seed, None))?;
        let hs: Vec<i64> = nodes.into_iter().map(|n| self.alloc(n)).collect();
        Ok(PyArray1::from_vec(py, hs))
    }

    /// expand(parents, actions) -> new handles: a copy of each parent with action-token index actions[i]
    /// played (then, with skip_forced, every forced single-action decision). Parents stay as they were.
    fn expand<'py>(&mut self, py: Python<'py>, parents: Vec<i64>, actions: Vec<i64>) -> PyResult<Bound<'py, PyArray1<i64>>> {
        if parents.len() != actions.len() {
            return Err(PyValueError::new_err("parents and actions must have the same length"));
        }
        let mut src: Vec<SNode> = Vec::with_capacity(parents.len());
        for &h in &parents {
            src.push(self.get(h)?.clone());
        }
        let sh = &self.sh;
        let am = self.max_actions;
        let skip = self.skip_forced;
        let res: Vec<Result<SNode, String>> = py.detach(|| {
            self.tp.install(|| {
                src.into_par_iter()
                    .zip(actions.par_iter())
                    .map(|(n, &a)| step_node(sh, n, a, am, skip))
                    .collect()
            })
        });
        let mut hs = Vec::with_capacity(res.len());
        for r in res {
            match r {
                Ok(n) => hs.push(self.alloc(n)),
                Err(e) => {
                    for &h in &hs {
                        self.nodes[h as usize] = None;
                        self.free.push(h as usize);
                    }
                    return Err(PyValueError::new_err(e));
                }
            }
        }
        Ok(PyArray1::from_vec(py, hs))
    }

    /// observe(handles) -> dict with the observe() arrays of each copy's acting seat (rows = handles, fresh
    /// arrays): tok_int, tok_float, tok_len, act_int, act_float, act_mask, n_actions, seat, plus
    /// terminal (M,) bool and winner (M,) int8 (-1 not over, 0/1, 2 draw). Terminal rows have n_actions 0.
    fn observe<'py>(&self, py: Python<'py>, handles: Vec<i64>) -> PyResult<Bound<'py, PyDict>> {
        let (t, am) = (self.max_tokens, self.max_actions);
        let m = handles.len();
        let mut nodes: Vec<&SNode> = Vec::with_capacity(m);
        for &h in &handles {
            nodes.push(self.get(h)?);
        }
        let mut ti = vec![0i32; m * t * NI];
        let mut tf = vec![0f32; m * t * NF];
        let mut ai = vec![0i32; m * am * NAI];
        let mut af = vec![0f32; m * am * NAF];
        let mut mk = vec![false; m * am];
        let mut tl = vec![0i32; m];
        let mut na = vec![0i32; m];
        let mut seat = vec![0i32; m];
        let mut term = vec![false; m];
        let mut win = vec![-1i8; m];
        let p = (
            SendPtr(ti.as_mut_ptr()),
            SendPtr(tf.as_mut_ptr()),
            SendPtr(ai.as_mut_ptr()),
            SendPtr(af.as_mut_ptr()),
            SendPtr(mk.as_mut_ptr()),
            SendPtr(tl.as_mut_ptr()),
            SendPtr(na.as_mut_ptr()),
            SendPtr(seat.as_mut_ptr()),
            SendPtr(term.as_mut_ptr()),
            SendPtr(win.as_mut_ptr()),
        );
        let sh = &self.sh;
        py.detach(|| {
            self.tp.install(|| {
                nodes.par_iter().enumerate().with_min_len(4).for_each(|(i, n)| {
                    let p = p;
                    // SAFETY: row i of each buffer is written by this iteration only; the buffers outlive the scope
                    let (ti, tf, ai, af, mk, tl, na, st, te, wi) = unsafe {
                        (
                            p.0.slice(i * t * NI, t * NI),
                            p.1.slice(i * t * NF, t * NF),
                            p.2.slice(i * am * NAI, am * NAI),
                            p.3.slice(i * am * NAF, am * NAF),
                            p.4.slice(i * am, am),
                            &mut p.5.slice(i, 1)[0],
                            &mut p.6.slice(i, 1)[0],
                            &mut p.7.slice(i, 1)[0],
                            &mut p.8.slice(i, 1)[0],
                            &mut p.9.slice(i, 1)[0],
                        )
                    };
                    let mut legal = ActList::new();
                    *st = n.g.actor() as i32;
                    match n.result(sh, &mut legal) {
                        Some(w) => {
                            *te = true;
                            *wi = w as i8;
                            legal.n = 0;
                        }
                        None => {}
                    }
                    SCRATCH.with(|sc| {
                        let sc: &mut Scratch = &mut sc.borrow_mut();
                        sc.fit(0, 0, sh.pool.len());
                        let mut ents = Vec::with_capacity(t);
                        let (nt, nact) = encode_node(sh, &n.g, &n.lists[n.g.actor()], &legal, t, am, ti, tf, ai, af, &mut sc.cnt, &mut ents);
                        *tl = nt as i32;
                        *na = nact as i32;
                        mk[..nact].fill(true);
                    });
                })
            })
        });
        let d = PyDict::new(py);
        d.set_item("tok_int", PyArray1::from_vec(py, ti).reshape([m, t, NI])?)?;
        d.set_item("tok_float", PyArray1::from_vec(py, tf).reshape([m, t, NF])?)?;
        d.set_item("tok_len", PyArray1::from_vec(py, tl))?;
        d.set_item("act_int", PyArray1::from_vec(py, ai).reshape([m, am, NAI])?)?;
        d.set_item("act_float", PyArray1::from_vec(py, af).reshape([m, am, NAF])?)?;
        d.set_item("act_mask", PyArray1::from_vec(py, mk).reshape([m, am])?)?;
        d.set_item("n_actions", PyArray1::from_vec(py, na))?;
        d.set_item("seat", PyArray1::from_vec(py, seat))?;
        d.set_item("terminal", PyArray1::from_vec(py, term))?;
        d.set_item("winner", PyArray1::from_vec(py, win))?;
        Ok(d)
    }

    /// set_roots(env, envs, alt=None): store the current position of each listed env as search root r
    /// (r = its index in `envs`; replaces earlier roots) with its acting seat, that seat's decklist and the
    /// opponent-list posterior given what the seat has seen. Only `sample` reads roots. The env is only read.
    /// alt: root each env at an alternative true game the seat cannot tell apart from the real one
    /// (`Game::determinize_with` from the seat's view with seed mix(alt, i)): leak tests.
    #[pyo3(signature = (env, envs, alt=None))]
    fn set_roots(&mut self, py: Python<'_>, env: &VecEnv, envs: Vec<usize>, alt: Option<u64>) -> PyResult<()> {
        for &i in &envs {
            env.check_env(i)?;
        }
        let sh = &self.sh;
        let model = self.model.as_deref();
        let roots: Vec<Root> = py.detach(|| {
            self.tp.install(|| {
                envs.par_iter()
                    .map(|&i| {
                        let e = &env.envs[i];
                        let (base, me) = root_game(sh, model, &e.g, alt.map(|a| mix(a, i as u64, 0x5a17)));
                        let post = model.map(|m| Arc::new(m.posterior(&base, 1 - me)));
                        Root { g: base, me, post, my_list: sh.lists[e.decks[me]].clone() }
                    })
                    .collect()
            })
        });
        self.roots = roots;
        Ok(())
    }

    /// sample(roots, seeds) -> (handles, keys dict): one fresh determinized world of root roots[i] per
    /// seed (a function of the root seat's view and the seed only, like `spawn`: the opponent's hidden
    /// cards from the posterior, the seat's own unknown deck order / Prizes, the game RNG). Every draw,
    /// shuffle and coin flip after the root comes from that world, so it varies with the seed and is
    /// identical when a seed is replayed. The dict is `keys(handles)`.
    fn sample<'py>(&mut self, py: Python<'py>, roots: Vec<i64>, seeds: Vec<u64>) -> PyResult<(Bound<'py, PyArray1<i64>>, Bound<'py, PyDict>)> {
        if roots.len() != seeds.len() {
            return Err(PyValueError::new_err("roots and seeds must have the same length"));
        }
        for &r in &roots {
            if r < 0 || r as usize >= self.roots.len() {
                return Err(PyIndexError::new_err(format!("root {r} out of range ({} roots)", self.roots.len())));
            }
        }
        let sh = &self.sh;
        let model = self.model.as_deref();
        let rs = &self.roots;
        let nodes: Vec<SNode> = py.detach(|| {
            self.tp.install(|| {
                roots
                    .par_iter()
                    .zip(seeds.par_iter())
                    .map(|(&r, &s)| {
                        let ro = &rs[r as usize];
                        make_copy(sh, model, ro.post.as_deref(), &ro.g, ro.me, &ro.my_list, s)
                    })
                    .collect()
            })
        });
        let hs: Vec<i64> = nodes.into_iter().map(|n| self.alloc(n)).collect();
        let d = self.keys_dict(py, &hs)?;
        Ok((PyArray1::from_vec(py, hs), d))
    }

    /// advance(handles, actions) -> keys dict: play action-token index actions[i] in copy handles[i] IN
    /// PLACE (then, with skip_forced, every forced single-action decision), like `expand` without copying.
    fn advance<'py>(&mut self, py: Python<'py>, handles: Vec<i64>, actions: Vec<i64>) -> PyResult<Bound<'py, PyDict>> {
        if handles.len() != actions.len() {
            return Err(PyValueError::new_err("handles and actions must have the same length"));
        }
        let mut seen = std::collections::HashSet::with_capacity(handles.len());
        let mut src: Vec<SNode> = Vec::with_capacity(handles.len());
        for &h in &handles {
            if !seen.insert(h) {
                return Err(PyValueError::new_err(format!("advance: handle {h} listed twice")));
            }
            src.push(self.get(h)?.clone());
        }
        let sh = &self.sh;
        let am = self.max_actions;
        let skip = self.skip_forced;
        let res: Vec<Result<SNode, String>> = py.detach(|| self.tp.install(|| src.into_par_iter().zip(actions.par_iter()).map(|(n, &a)| step_node(sh, n, a, am, skip)).collect()));
        let mut out = Vec::with_capacity(res.len());
        for r in res {
            out.push(r.map_err(PyValueError::new_err)?);
        }
        for (&h, n) in handles.iter().zip(out) {
            self.nodes[h as usize] = Some(n);
        }
        self.keys_dict(py, &handles)
    }

    /// keys(handles) -> dict: keys (M, A) int64 (`action_key` of each action-token index, -1 past
    /// n_actions), n_actions (M,), seat (M,), terminal (M,) bool, winner (M,) int8 (as `observe`) without
    /// encoding tokens. Identical keys within a row are the same move (e.g. two copies of a card in hand).
    fn keys<'py>(&self, py: Python<'py>, handles: Vec<i64>) -> PyResult<Bound<'py, PyDict>> {
        self.keys_dict(py, &handles)
    }

    /// free(handles): release copies (their handles may be reused by later spawn / expand).
    fn free(&mut self, handles: Vec<i64>) -> PyResult<()> {
        for &h in &handles {
            self.get(h)?;
            self.nodes[h as usize] = None;
            self.free.push(h as usize);
        }
        Ok(())
    }

    /// Release every copy.
    fn clear(&mut self) {
        self.nodes.clear();
        self.free.clear();
    }

    /// Live copies.
    fn __len__(&self) -> usize {
        self.nodes.len() - self.free.len()
    }

    /// Human-readable legal actions of a copy (action-token order).
    fn describe_actions(&self, handle: i64) -> PyResult<Vec<String>> {
        let n = self.get(handle)?;
        let mut legal = ActList::new();
        n.g.legal(&self.sh.pool, &mut legal);
        Ok(legal.as_slice().iter().map(|&a| n.g.describe(&self.sh.pool, a)).collect())
    }

    /// The true hidden zones of copies (diagnostics / tests): per handle, for seat 0 and 1, (hand, deck,
    /// prizes) card ids, and the decklists used for encoding.
    #[allow(clippy::type_complexity)]
    fn zones(&self, handle: i64) -> PyResult<(Vec<(Vec<u16>, Vec<u16>, Vec<u16>)>, Vec<Vec<(u16, u8)>>)> {
        let n = self.get(handle)?;
        let z = (0..2).map(|q| (n.g.p[q].hand.as_slice().to_vec(), n.g.p[q].deck.as_slice().to_vec(), n.g.p[q].prizes.as_slice().to_vec())).collect();
        Ok((z, n.lists.iter().cloned().collect()))
    }

    /// leak_test(env, envs, k=4, seed=0, alt_seeds=4) -> (mismatching (env, alt) pairs, pairs tested).
    /// For each env, `alt_seeds` alternative "true" games are drawn that the acting seat cannot tell apart
    /// from the real one (its opponent's hidden cards re-sampled from the opponent model, its own unknown
    /// cards re-dealt). k copies are spawned from the real game and from each alternative with the same
    /// seed: they must be identical (hidden zones of both seats, sampled lists, game RNG, the acting seat's
    /// tokens). Identical copies mean a copy is a function of the seat's view and the seed only: no leak.
    #[pyo3(signature = (env, envs, k=4, seed=0, alt_seeds=4))]
    fn leak_test(&self, py: Python<'_>, env: &VecEnv, envs: Vec<usize>, k: usize, seed: u64, alt_seeds: usize) -> PyResult<(usize, usize)> {
        let (t, am) = (self.max_tokens, self.max_actions);
        let base = py.detach(|| self.spawn_nodes(env, &envs, k, seed, None))?;
        let fb: Vec<Vec<u64>> = base.iter().map(|n| node_print(&self.sh, n, t, am)).collect();
        let (mut bad, mut tot) = (0usize, 0usize);
        for a in 0..alt_seeds {
            let alt = py.detach(|| self.spawn_nodes(env, &envs, k, seed, Some(mix(seed, 0xa17, a as u64))))?;
            for (ei, _) in envs.iter().enumerate() {
                let differs = (0..k).any(|j| node_print(&self.sh, &alt[ei * k + j], t, am) != fb[ei * k + j]);
                bad += differs as usize;
                tot += 1;
            }
        }
        Ok((bad, tot))
    }

    #[getter]
    fn max_tokens(&self) -> usize {
        self.max_tokens
    }
    #[getter]
    fn max_actions(&self) -> usize {
        self.max_actions
    }
}
