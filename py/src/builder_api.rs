//! Deck-building API for Python (`py/python/deckbuild/`). Additive: nothing here changes what
//! `VecEnv.observe()` / `step()` return unless `set_decks` / `schedule` are called.
//!
//! - **Scheduled matches** (`set_decks`, `schedule`, `match_ids`, `pending`): play games with explicitly
//!   assigned decks per env and seat. `set_decks(env, decks)` replaces the env's deck list with card-id lists;
//!   `schedule(env, matches)` queues `(match_id, deck_seat0, deck_seat1, seed)` items in one global queue. Every
//!   env that starts a new game pops the next item (so long games never stall the others) and plays it on the
//!   given game seed (paired seeds: the same deal for every candidate vs the same opponent). With the queue
//!   empty envs fall back to random decks and report `match_id = -1` (ignore those games).
//! - **`DeckTools`**: the Rust builder's legality check, random / archetype-seeded generation over the whole
//!   searchable pool, (surrogate-biased) mutation, crossover, repair, behaviour descriptors and text I/O.
//! - **`Surrogate`**: the DeepFM matchup-surrogate ensemble of `ptcg::surrogate` (UCB screening, card values).
//! - **`nash(matrix)`**: equilibrium of the symmetric deck-choice game (`ptcg::builder::nash`).

use crate::VecEnv;
use ptcg::builder::{combine, nash as rnash, Objective};
use ptcg::cards::*;
use ptcg::deck::{self, Bias, Deck};
use ptcg::rng::Rng;
use ptcg::surrogate::Surrogate as RSurrogate;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyDict;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// Global queue of scheduled matches: (match id, [deck seat 0, deck seat 1], game seed).
#[derive(Default)]
pub struct Sched {
    on: AtomicBool,
    q: Mutex<VecDeque<(i64, [usize; 2], u64)>>,
}

impl Sched {
    /// Next scheduled match, if scheduling is on and the queue is not empty (no lock when it is off).
    pub fn pop(&self) -> Option<(i64, [usize; 2], u64)> {
        if !self.on.load(Ordering::Relaxed) {
            return None;
        }
        self.q.lock().unwrap().pop_front()
    }
}

fn lists_of(decks: &[Deck]) -> Vec<Vec<(u16, u8)>> {
    decks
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
        .collect()
}

/// set_decks(env, decks, strict=True): replace the env's deck list with card-id lists (each 60 ids), clear the
/// match queue and restart every env with random decks from the new list (pending results are dropped).
/// strict: every deck must be legal (`DeckTools.validate`). Fails while a SearchPool built on this env is alive
/// (it shares the deck list): drop it first.
#[pyfunction]
#[pyo3(signature = (env, decks, strict=true))]
fn set_decks(py: Python<'_>, env: &Bound<'_, VecEnv>, decks: Vec<Vec<u16>>, strict: bool) -> PyResult<()> {
    let mut e = env.borrow_mut();
    if decks.is_empty() {
        return Err(PyValueError::new_err("set_decks: empty deck list"));
    }
    {
        let n = e.sh.pool.len();
        for (i, d) in decks.iter().enumerate() {
            if d.iter().any(|&c| c as usize >= n) || d.is_empty() {
                return Err(PyValueError::new_err(format!("deck {i}: card id out of range or empty deck")));
            }
            if strict {
                deck::validate(&e.sh.pool, d).map_err(|m| PyValueError::new_err(format!("deck {i}: {m}")))?;
            }
        }
    }
    let mut ds: Vec<Deck> = decks;
    for d in ds.iter_mut() {
        d.sort_unstable();
    }
    let names: Vec<String> = (0..ds.len()).map(|i| format!("deck{i}")).collect();
    {
        let sh = Arc::get_mut(&mut e.sh).ok_or_else(|| PyValueError::new_err("set_decks: the env's deck list is shared with a SearchPool; delete it first"))?;
        sh.lists = lists_of(&ds);
        sh.decks = ds;
        sh.sched.on.store(false, Ordering::Relaxed);
        sh.sched.q.lock().unwrap().clear();
    }
    e.deck_paths = names;
    e.reset(py);
    Ok(())
}

/// schedule(env, matches, restart=True): queue matches `(match_id, deck0, deck1, seed)` (deck indices into the
/// env's deck list, deck0 plays seat 0). restart=True restarts every env at once (current games are abandoned,
/// pending results dropped) so each pops its first match now; otherwise envs pick matches up as their current
/// games end. Returns the queue length.
#[pyfunction]
#[pyo3(signature = (env, matches, restart=true))]
fn schedule(py: Python<'_>, env: &Bound<'_, VecEnv>, matches: Vec<(i64, usize, usize, u64)>, restart: bool) -> PyResult<usize> {
    let mut e = env.borrow_mut();
    let nd = e.sh.decks.len();
    if let Some(m) = matches.iter().find(|m| m.1 >= nd || m.2 >= nd) {
        return Err(PyValueError::new_err(format!("match {}: deck index out of range ({nd} decks)", m.0)));
    }
    let len = {
        let mut q = e.sh.sched.q.lock().unwrap();
        q.extend(matches.into_iter().map(|(m, a, b, s)| (m, [a, b], s)));
        e.sh.sched.on.store(true, Ordering::Relaxed);
        q.len()
    };
    if restart {
        e.reset(py);
    }
    Ok(len)
}

/// Clear the queue and turn scheduling off (envs go back to random decks as their games end).
#[pyfunction]
fn unschedule(env: &Bound<'_, VecEnv>) {
    let e = env.borrow();
    e.sh.sched.q.lock().unwrap().clear();
    e.sh.sched.on.store(false, Ordering::Relaxed);
}

/// Match id of each env's current game (-1 = not a scheduled game), int64 (N,). Read it before step(): a game
/// reported done by step() is the one that was running before the step.
#[pyfunction]
fn match_ids(env: &Bound<'_, VecEnv>) -> Vec<i64> {
    env.borrow().envs.iter().map(|x| x.match_id).collect()
}

/// Matches still waiting in the queue.
#[pyfunction]
fn pending(env: &Bound<'_, VecEnv>) -> usize {
    env.borrow().sh.sched.q.lock().unwrap().len()
}

/// The env's current deck list (sorted card ids).
#[pyfunction]
fn env_decks(env: &Bound<'_, VecEnv>) -> Vec<Vec<u16>> {
    env.borrow().sh.decks.clone()
}

/// Nash equilibrium weights of the symmetric deck-choice game with win-rate matrix m (rows beat columns).
#[pyfunction]
#[pyo3(signature = (m, iters=4000))]
fn nash(m: Vec<Vec<f64>>, iters: usize) -> Vec<f64> {
    rnash(&m, iters)
}

// ------------------------------------------------------------------ DeckTools

/// Deck tools over a card pool: DeckTools(pool_path).
#[pyclass(module = "ptcg_py")]
pub struct DeckTools {
    pool: Pool,
}

fn as_deck(pool: &Pool, d: &[u16]) -> PyResult<Deck> {
    if d.iter().any(|&c| c as usize >= pool.len()) {
        return Err(PyValueError::new_err("card id out of range"));
    }
    let mut v = d.to_vec();
    v.sort_unstable();
    Ok(v)
}

/// Pre-evolution chain of `id` (basic first) using searchable cards; None if some stage has no searchable card.
fn chain_to(pool: &Pool, id: u16, rng: &mut Rng) -> Option<Vec<u16>> {
    let mut line = vec![id];
    let mut cur = pool.card(id);
    let mut guard = 0;
    while cur.stage > 0 && cur.from != u16::MAX {
        guard += 1;
        if guard > 4 {
            return None;
        }
        let pre: Vec<u16> = pool.cards.iter().filter(|d| d.is_pokemon() && d.name_id == cur.from && d.searchable()).map(|d| d.id).collect();
        if pre.is_empty() {
            return None;
        }
        let p = pre[rng.below(pre.len() as u32) as usize];
        line.push(p);
        cur = pool.card(p);
    }
    line.reverse();
    Some(line)
}

fn add_chain(c: &mut [u8], line: &[u16], rng: &mut Rng) {
    let len = line.len();
    for (k, &id) in line.iter().enumerate() {
        let n = match (len, k) {
            (1, _) => 2 + rng.below(3) as u8,
            (_, 0) => 3 + rng.below(2) as u8,
            (2, 1) => 2 + rng.below(3) as u8,
            (_, 1) => 2 + rng.below(2) as u8,
            _ => 2 + rng.below(2) as u8,
        };
        c[id as usize] = c[id as usize].max(n);
    }
}

#[pymethods]
impl DeckTools {
    #[new]
    fn new(pool_path: &str) -> PyResult<DeckTools> {
        Ok(DeckTools { pool: Pool::load(pool_path).map_err(PyValueError::new_err)? })
    }

    #[getter]
    fn n_cards(&self) -> usize {
        self.pool.len()
    }

    /// Per card id: may the builder add it on its own (coded, not stronger than printed)?
    fn searchable(&self) -> Vec<bool> {
        self.pool.cards.iter().map(|c| c.searchable()).collect()
    }

    /// Card labels by id (as deck files write them).
    fn labels(&self) -> Vec<String> {
        (0..self.pool.len() as u16).map(|i| self.pool.label(i)).collect()
    }

    /// Static info of card `id`: name, kind, stage, type, hp, prizes, ex, basic_energy, ace_spec, searchable,
    /// max attack damage, attack count, has_ability.
    fn card_info<'py>(&self, py: Python<'py>, id: u16) -> PyResult<Bound<'py, PyDict>> {
        if id as usize >= self.pool.len() {
            return Err(PyValueError::new_err("card id out of range"));
        }
        let c = self.pool.card(id);
        let d = PyDict::new(py);
        d.set_item("name", &c.name)?;
        d.set_item("label", self.pool.label(id))?;
        d.set_item("kind", format!("{:?}", c.kind))?;
        d.set_item("stage", c.stage)?;
        d.set_item("type", format!("{:?}", c.ptype))?;
        d.set_item("hp", c.hp)?;
        d.set_item("prizes", c.prizes)?;
        d.set_item("ex", c.ex)?;
        d.set_item("pokemon", c.is_pokemon())?;
        d.set_item("trainer", c.is_trainer())?;
        d.set_item("basic_energy", c.basic_energy)?;
        d.set_item("ace_spec", c.has(tag::ACE_SPEC))?;
        d.set_item("searchable", c.searchable())?;
        d.set_item("n_attacks", c.attacks.len())?;
        d.set_item("has_ability", c.ability.is_some())?;
        Ok(d)
    }

    /// None if the deck is legal, else the reason.
    fn validate(&self, deck: Vec<u16>) -> Option<String> {
        if deck.iter().any(|&c| c as usize >= self.pool.len()) {
            return Some("card id out of range".into());
        }
        deck::validate(&self.pool, &deck).err()
    }

    /// Uniformly random type-themed legal deck over the searchable pool (`deck::random_deck`).
    fn random_deck(&self, seed: u64) -> Deck {
        let mut d = deck::random_deck(&self.pool, &mut Rng::new(seed));
        d.sort_unstable();
        d
    }

    /// Archetype-seeded legal deck: the full evolution chain of `core` (a Pokémon id), `support` more random lines
    /// of its type (or Colorless), random searchable Trainers (or `trainers` (id, copies) if given), then
    /// `repair` (energy by attack costs). None if `core`'s chain has no searchable pre-evolution.
    #[pyo3(signature = (core, seed, support=1, trainers=None))]
    fn seeded_deck(&self, core: u16, seed: u64, support: usize, trainers: Option<Vec<(u16, u8)>>) -> PyResult<Option<Deck>> {
        let pool = &self.pool;
        if core as usize >= pool.len() || !pool.card(core).is_pokemon() {
            return Err(PyValueError::new_err("core must be a Pokémon card id"));
        }
        let mut rng = Rng::new(seed);
        let Some(line) = chain_to(pool, core, &mut rng) else { return Ok(None) };
        let mut c = vec![0u8; pool.len()];
        add_chain(&mut c, &line, &mut rng);
        // the core attacker itself: 3-4 copies
        c[core as usize] = c[core as usize].max(3 + rng.below(2) as u8);
        let t = pool.card(core).ptype;
        let basics: Vec<u16> = pool.cards.iter().filter(|d| d.is_basic() && d.searchable() && (d.ptype == t || d.ptype == EType::Colorless)).map(|d| d.id).collect();
        for _ in 0..support {
            if basics.is_empty() {
                break;
            }
            let b = basics[rng.below(basics.len() as u32) as usize];
            // a random line on top of that basic
            let mut l = vec![b];
            let mut cur = pool.card(b).name_id;
            loop {
                let next: Vec<u16> = pool.cards.iter().filter(|d| d.is_pokemon() && d.from == cur && d.searchable()).map(|d| d.id).collect();
                if next.is_empty() || l.len() >= 3 {
                    break;
                }
                let n = next[rng.below(next.len() as u32) as usize];
                l.push(n);
                cur = pool.card(n).name_id;
            }
            add_chain(&mut c, &l, &mut rng);
        }
        match trainers {
            Some(tr) => {
                for (id, n) in tr {
                    if (id as usize) < pool.len() && pool.card(id).is_trainer() {
                        c[id as usize] = c[id as usize].max(n.min(4));
                    }
                }
            }
            None => {
                let tr: Vec<u16> = pool.cards.iter().filter(|d| d.is_trainer() && d.searchable()).map(|d| d.id).collect();
                let target = 24 + rng.below(10) as usize;
                let mut got = 0;
                let mut guard = 0;
                while got < target && !tr.is_empty() && guard < 500 {
                    guard += 1;
                    let x = tr[rng.below(tr.len() as u32) as usize];
                    let add = (1 + rng.below(4) as u8).min(4 - c[x as usize].min(4));
                    c[x as usize] += add;
                    got += add as usize;
                }
            }
        }
        deck::repair(pool, &mut c, &mut rng);
        let d = deck::from_counts(&c);
        Ok(if deck::validate(pool, &d).is_ok() { Some(d) } else { None })
    }

    /// `deck::mutate_with`: 1-3 random edits (swaps, add a line, cut a card, energy <-> trainer, +-1 copy) then
    /// repair. `values` (per card id, e.g. surrogate card values) biases adds toward / cuts away from high values
    /// with softmax temperature `temp` (None = unbiased).
    #[pyo3(signature = (deck, seed, values=None, temp=1.0))]
    fn mutate(&self, deck: Vec<u16>, seed: u64, values: Option<Vec<f32>>, temp: f32) -> PyResult<Deck> {
        let d = as_deck(&self.pool, &deck)?;
        let mut rng = Rng::new(seed);
        let bias = values.as_ref().map(|v| Bias { value: v.as_slice(), temp: temp.max(1e-4) });
        if let Some(v) = &values {
            if v.len() != self.pool.len() {
                return Err(PyValueError::new_err("values must have one entry per card"));
            }
        }
        let mut out = deck::mutate_with(&self.pool, &d, &mut rng, bias.as_ref());
        out.sort_unstable();
        Ok(out)
    }

    /// Uniform per-card crossover of two decks, then repair.
    fn crossover(&self, a: Vec<u16>, b: Vec<u16>, seed: u64) -> PyResult<Deck> {
        let (a, b) = (as_deck(&self.pool, &a)?, as_deck(&self.pool, &b)?);
        let mut out = deck::crossover(&self.pool, &a, &b, &mut Rng::new(seed));
        out.sort_unstable();
        Ok(out)
    }

    /// Make any per-card count vector (len n_cards) into a legal 60-card deck.
    fn repair(&self, counts: Vec<u8>, seed: u64) -> PyResult<Deck> {
        if counts.len() != self.pool.len() {
            return Err(PyValueError::new_err("counts must have one entry per card"));
        }
        let mut c = counts;
        deck::repair(&self.pool, &mut c, &mut Rng::new(seed));
        Ok(deck::from_counts(&c))
    }

    /// Per-card copy counts (len n_cards).
    fn counts(&self, deck: Vec<u16>) -> PyResult<Vec<u8>> {
        Ok(deck::counts(&self.pool, &as_deck(&self.pool, &deck)?))
    }

    /// Behaviour descriptors: primary_type (most-demanded attack energy type, as in the Rust MAP-Elites),
    /// type_name, energy, pokemon, trainers, supporters, items, basics, stage1, stage2, rule_box (prizes > 1),
    /// distinct (names), lines (basics with an evolution in the deck), ace_spec, max_hp, archetype (names of the
    /// two most-invested Pokémon lines, top stage first) and key_cards (most copies, Pokémon first).
    fn descriptors<'py>(&self, py: Python<'py>, deck: Vec<u16>) -> PyResult<Bound<'py, PyDict>> {
        let pool = &self.pool;
        let d = as_deck(pool, &deck)?;
        let c = deck::counts(pool, &d);
        let t = deck::primary_type(pool, &d);
        let mut s = [0u32; 12];
        let mut names = std::collections::HashSet::new();
        let mut max_hp = 0u16;
        // invested weight per line root (name id of the basic): copies * (stage + 1), extra for rule boxes
        let mut lines: std::collections::HashMap<u16, (f32, u16, u8)> = std::collections::HashMap::new();
        for (i, &n) in c.iter().enumerate() {
            if n == 0 {
                continue;
            }
            let cd = &pool.cards[i];
            names.insert(cd.name_id);
            let n32 = n as u32;
            match cd.kind {
                Kind::Energy => s[0] += n32,
                Kind::Pokemon => {
                    s[1] += n32;
                    match cd.stage {
                        0 => s[5] += n32,
                        1 => s[6] += n32,
                        _ => s[7] += n32,
                    }
                    if cd.prizes > 1 {
                        s[8] += n32;
                    }
                    max_hp = max_hp.max(cd.hp);
                    let root = if cd.stage == 0 { cd.name_id } else { cd.root };
                    let w = n as f32 * (cd.stage as f32 + 1.0) * if cd.prizes > 1 { 1.5 } else { 1.0 } * if cd.attacks.is_empty() { 0.3 } else { 1.0 };
                    let e = lines.entry(root).or_insert((0.0, cd.id as u16, 0));
                    e.0 += w;
                    // the line's face: highest stage, then rule box, then most copies
                    let cur = pool.card(e.1);
                    if (cd.stage, cd.prizes, n) > (cur.stage, cur.prizes, e.2) {
                        e.1 = cd.id as u16;
                        e.2 = n;
                    }
                }
                Kind::Supporter => {
                    s[2] += n32;
                    s[3] += n32
                }
                Kind::Item => {
                    s[2] += n32;
                    s[4] += n32
                }
                _ => s[2] += n32,
            }
            if cd.has(tag::ACE_SPEC) {
                s[9] += n32;
            }
        }
        let n_lines = (0..c.len()).filter(|&i| c[i] > 0 && pool.cards[i].is_basic() && pool.has_line(pool.cards[i].name_id) && (0..c.len()).any(|j| c[j] > 0 && pool.cards[j].from == pool.cards[i].name_id)).count();
        let mut lv: Vec<(f32, u16)> = lines.values().map(|v| (v.0, v.1)).collect();
        lv.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
        let arche: Vec<String> = lv.iter().take(2).map(|x| pool.card(x.1).name.clone()).collect();
        let mut kc: Vec<(bool, u8, usize)> = (0..c.len()).filter(|&i| c[i] > 0 && !pool.cards[i].basic_energy).map(|i| (pool.cards[i].is_pokemon(), c[i], i)).collect();
        kc.sort_by(|a, b| b.cmp(a));
        let key: Vec<String> = kc.iter().take(8).map(|x| format!("{} {}", x.1, pool.label(x.2 as u16))).collect();
        let out = PyDict::new(py);
        out.set_item("primary_type", t)?;
        out.set_item("type_name", if t < N_TYPES { format!("{:?}", ALL_TYPES[t]) } else { "Colorless".into() })?;
        out.set_item("energy", s[0])?;
        out.set_item("pokemon", s[1])?;
        out.set_item("trainers", s[2])?;
        out.set_item("supporters", s[3])?;
        out.set_item("items", s[4])?;
        out.set_item("basics", s[5])?;
        out.set_item("stage1", s[6])?;
        out.set_item("stage2", s[7])?;
        out.set_item("rule_box", s[8])?;
        out.set_item("ace_spec", s[9])?;
        out.set_item("distinct", names.len())?;
        out.set_item("lines", n_lines)?;
        out.set_item("max_hp", max_hp)?;
        out.set_item("archetype", arche.join(" / "))?;
        out.set_item("key_cards", key)?;
        Ok(out)
    }

    /// Deck file text ("# Pokemon (n)" sections, "N Name" lines).
    fn to_text(&self, deck: Vec<u16>) -> PyResult<String> {
        Ok(deck::to_text(&self.pool, &as_deck(&self.pool, &deck)?))
    }

    /// Parse deck text (must be legal).
    fn from_text(&self, text: &str) -> PyResult<Deck> {
        deck::from_text(&self.pool, text).map_err(PyValueError::new_err)
    }

    /// Load a deck file (must be legal).
    fn load(&self, path: &str) -> PyResult<Deck> {
        deck::load(&self.pool, path).map_err(PyValueError::new_err)
    }
}

// ------------------------------------------------------------------ Surrogate

/// Surrogate(n_cards, members=4, seed=1): DeepFM matchup-surrogate ensemble (`ptcg::surrogate`): predicts
/// P(deck beats opponent) from both lists; ensemble spread = uncertainty for UCB.
#[pyclass(module = "ptcg_py")]
pub struct Surrogate {
    s: RSurrogate,
}

fn score_fn(w: &[f64], lam: f64) -> impl Fn(&[f64]) -> f64 + '_ {
    move |r: &[f64]| combine(r, w, if lam > 0.0 { Objective::Robust(lam) } else { Objective::Mean })
}

fn check_w(opps: &[Vec<u8>], w: &[f64]) -> PyResult<()> {
    if opps.len() != w.len() || opps.is_empty() {
        return Err(PyValueError::new_err("need one weight per opponent (and at least one opponent)"));
    }
    Ok(())
}

#[pymethods]
impl Surrogate {
    #[new]
    #[pyo3(signature = (n_cards, members=4, seed=1))]
    fn new(n_cards: usize, members: usize, seed: u64) -> Surrogate {
        Surrogate { s: RSurrogate::new(n_cards, members, seed) }
    }

    /// Record one deck's results (counts vectors) vs opponents: rates[i] = win rate vs opps[i] over `games`.
    fn add(&mut self, deck: Vec<u8>, opps: Vec<Vec<u8>>, rates: Vec<f64>, games: u32) -> PyResult<()> {
        if deck.len() != self.s.n_cards || opps.iter().any(|o| o.len() != self.s.n_cards) || opps.len() != rates.len() {
            return Err(PyValueError::new_err("counts vectors must have n_cards entries; one rate per opponent"));
        }
        self.s.add_matchups(&deck, &opps, &rates, games);
        Ok(())
    }

    /// Epochs of Adam per member on a games-weighted bootstrap of the data (GIL released).
    #[pyo3(signature = (epochs=1))]
    fn train(&mut self, py: Python<'_>, epochs: usize) -> f32 {
        let s = &mut self.s;
        py.detach(|| s.train(epochs));
        self.s.last_mse
    }

    #[getter]
    fn trained(&self) -> bool {
        self.s.trained()
    }
    #[getter]
    fn n_data(&self) -> usize {
        self.s.data.len()
    }

    /// Predicted field score of each deck (counts vectors) vs `opps` weighted by `w` (robust with lam > 0):
    /// list of (mean, std over the ensemble).
    #[pyo3(signature = (decks, opps, w, lam=0.0))]
    fn predict(&self, py: Python<'_>, decks: Vec<Vec<u8>>, opps: Vec<Vec<u8>>, w: Vec<f64>, lam: f64) -> PyResult<Vec<(f32, f32)>> {
        check_w(&opps, &w)?;
        let s = &self.s;
        Ok(py.detach(|| {
            let f = score_fn(&w, lam);
            decks.iter().map(|d| s.predict_field(d, &opps, &f)).collect()
        }))
    }

    /// Predicted per-opponent win rates (ensemble mean) of one deck.
    fn predict_rates(&self, deck: Vec<u8>, opps: Vec<Vec<u8>>) -> Vec<f64> {
        let per = self.s.predict_rates(&deck, &opps);
        (0..opps.len()).map(|j| per.iter().map(|m| m[j]).sum::<f64>() / per.len() as f64).collect()
    }

    /// Predicted change in field score from adding one copy of each card to `base` (mutation bias).
    #[pyo3(signature = (base, opps, w, lam=0.0))]
    fn card_values(&self, py: Python<'_>, base: Vec<u8>, opps: Vec<Vec<u8>>, w: Vec<f64>, lam: f64) -> PyResult<Vec<f32>> {
        check_w(&opps, &w)?;
        let s = &self.s;
        Ok(py.detach(|| s.card_values(&base, &opps, &score_fn(&w, lam))))
    }
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<DeckTools>()?;
    m.add_class::<Surrogate>()?;
    for f in [
        wrap_pyfunction!(set_decks, m)?,
        wrap_pyfunction!(schedule, m)?,
        wrap_pyfunction!(unschedule, m)?,
        wrap_pyfunction!(match_ids, m)?,
        wrap_pyfunction!(pending, m)?,
        wrap_pyfunction!(env_decks, m)?,
        wrap_pyfunction!(nash, m)?,
    ] {
        m.add_function(f)?;
    }
    Ok(())
}
