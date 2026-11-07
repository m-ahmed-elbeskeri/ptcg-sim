//! Deck-building AI.
//!
//! Every search (GA, MAP-Elites, coach) uses the same building blocks:
//! - **Field**: the opponents, weighted (metagame share), with a hall of fame of
//!   past champions and periodic **Nash re-weighting** so the field is the
//!   equilibrium of the decks found so far, not an arbitrary gauntlet.
//! - **Paired seeds**: every candidate plays the same deals against the same opponents.
//! - **Racing** (successive halving): all candidates get a few games, the better
//!   half gets twice as many, and so on. Most games go to the contenders.
//! - **Objective**: mean win rate, or robust (mean − λ·spread, punishes bad
//!   matchups), or worst-q (average of the worst q fraction of matchups).
//! - **Surrogate** (DeepFM ensemble, `surrogate.rs`): screens many more mutants than
//!   we can simulate and picks which to simulate with UCB (mean + β·uncertainty).
//!   Its per-card values also steer mutations.
//! - **MAP-Elites with sliding boundaries**: best deck per style cell, cell edges
//!   follow the quantiles of decks actually found.

use crate::bots::{play_game, AgentKind};
use crate::cards::*;
use crate::deck::{self, Bias, Deck};
use crate::par::par_map;
use crate::rng::{mix, Rng};
use crate::state::DRAW;
use crate::surrogate::{spearman, Surrogate};
use std::collections::HashSet;

#[derive(Clone, Copy, Debug)]
pub struct EvalCfg {
    /// games per (candidate, opponent) pair per seat in the first racing round
    pub games: u32,
    pub pilot: AgentKind,
    pub threads: usize,
    /// successive-halving rounds (1 = no racing)
    pub race_rounds: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Objective {
    Mean,
    Robust(f64),
    Worst(f64),
}

impl Objective {
    pub fn parse(s: &str) -> Result<Objective, String> {
        let (name, v) = match s.split_once(':') {
            Some((a, b)) => (a, Some(b.parse::<f64>().map_err(|e| format!("{s}: {e}"))?)),
            None => (s, None),
        };
        Ok(match name {
            "mean" => Objective::Mean,
            "robust" => Objective::Robust(v.unwrap_or(1.0)),
            "worst" => Objective::Worst(v.unwrap_or(0.25)),
            _ => return Err(format!("unknown objective {s} (mean | robust[:lambda] | worst[:fraction])")),
        })
    }
}

/// Combine per-opponent win rates into one score.
pub fn combine(rates: &[f64], w: &[f64], obj: Objective) -> f64 {
    let ws: f64 = w.iter().sum::<f64>().max(1e-12);
    let mean = rates.iter().zip(w).map(|(r, w)| r * w).sum::<f64>() / ws;
    match obj {
        Objective::Mean => mean,
        Objective::Robust(l) => {
            let var = rates.iter().zip(w).map(|(r, w)| w * (r - mean) * (r - mean)).sum::<f64>() / ws;
            mean - l * var.sqrt()
        }
        Objective::Worst(q) => {
            let mut v: Vec<(f64, f64)> = rates.iter().cloned().zip(w.iter().cloned()).collect();
            v.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
            let budget = (q * ws).max(1e-9);
            let (mut acc, mut used) = (0.0, 0.0);
            for (r, w) in v {
                let take = w.min(budget - used);
                if take <= 0.0 {
                    break;
                }
                acc += r * take;
                used += take;
            }
            acc / used.max(1e-12)
        }
    }
}

/// The opponents a deck is judged against.
#[derive(Clone, Default)]
pub struct Field {
    pub decks: Vec<Deck>,
    pub weights: Vec<f64>,
    pub names: Vec<String>,
    /// fixed entries (the real metagame) are never dropped from the field
    pub fixed: Vec<bool>,
}

impl Field {
    pub fn push(&mut self, d: Deck, w: f64, name: String, fixed: bool) {
        if self.decks.contains(&d) {
            return;
        }
        self.decks.push(d);
        self.weights.push(w);
        self.names.push(name);
        self.fixed.push(fixed);
    }
    pub fn len(&self) -> usize {
        self.decks.len()
    }
    pub fn is_empty(&self) -> bool {
        self.decks.is_empty()
    }
    pub fn normalized(&self) -> Vec<f64> {
        let s: f64 = self.weights.iter().sum::<f64>().max(1e-12);
        self.weights.iter().map(|w| w / s).collect()
    }
    /// Drop the lowest-weight non-fixed decks until at most `cap` remain.
    pub fn trim(&mut self, cap: usize) {
        while self.len() > cap {
            let Some(i) = (0..self.len()).filter(|&i| !self.fixed[i]).min_by(|&a, &b| self.weights[a].partial_cmp(&self.weights[b]).unwrap()) else {
                break;
            };
            self.decks.remove(i);
            self.weights.remove(i);
            self.names.remove(i);
            self.fixed.remove(i);
        }
    }
}

/// One game in each seat on the same seed. Returns the candidate's points (0..=2).
fn paired(pool: &Pool, a: &[u16], b: &[u16], pilot: AgentKind, seed: u64) -> f64 {
    let mut pts = 0.0;
    for seat in 0..2 {
        let mut x = pilot.make(seed ^ 0xA5);
        let mut y = pilot.make(seed ^ 0x5A);
        let r = if seat == 0 {
            play_game(pool, a, b, x.as_mut(), y.as_mut(), seed)
        } else {
            play_game(pool, b, a, y.as_mut(), x.as_mut(), seed)
        };
        pts += if r.winner == DRAW {
            0.5
        } else if r.winner as usize == seat {
            1.0
        } else {
            0.0
        };
    }
    pts
}

/// points[c][f] from seeds k0..k0+games (seeds depend only on (f, k), so every
/// candidate sees the same deals, and a later call can extend the same stream).
pub fn eval_points(pool: &Pool, cands: &[Deck], field: &[Deck], pilot: AgentKind, threads: usize, games: u32, k0: u32, seed: u64) -> Vec<Vec<f64>> {
    let mut jobs = Vec::with_capacity(cands.len() * field.len() * games as usize);
    for ci in 0..cands.len() {
        for fi in 0..field.len() {
            for k in k0..k0 + games {
                jobs.push((ci, fi, k));
            }
        }
    }
    let res = par_map(&jobs, threads, |&(ci, fi, k)| (ci, fi, paired(pool, &cands[ci], &field[fi], pilot, mix(seed, fi as u64, k as u64))));
    let mut pts = vec![vec![0.0; field.len()]; cands.len()];
    for (ci, fi, p) in res {
        pts[ci][fi] += p;
    }
    pts
}

/// Mean win rate vs an equally weighted field (simple helper).
pub fn eval_vs_field(pool: &Pool, cands: &[Deck], field: &[Deck], cfg: &EvalCfg, seed: u64) -> Vec<f64> {
    let pts = eval_points(pool, cands, field, cfg.pilot, cfg.threads, cfg.games, 0, seed);
    let per = (field.len() as f64 * cfg.games as f64 * 2.0).max(1.0);
    pts.iter().map(|r| r.iter().sum::<f64>() / per).collect()
}

/// 95% margin of error for a win rate measured over `n` games.
pub fn margin(p: f64, n: f64) -> f64 {
    1.96 * (p * (1.0 - p) / n.max(1.0)).sqrt()
}

#[derive(Clone)]
pub struct Scored {
    pub deck: Deck,
    pub score: f64,
    /// win rate vs each field deck
    pub rates: Vec<f64>,
    /// games per opponent per seat
    pub games: u32,
    /// reached the final racing round
    pub survived: bool,
}

impl Scored {
    pub fn mean(&self, w: &[f64]) -> f64 {
        combine(&self.rates, w, Objective::Mean)
    }
}

/// Successive halving. Returns every candidate, finalists first, best first.
pub fn race(pool: &Pool, cands: Vec<Deck>, field: &Field, cfg: &EvalCfg, obj: Objective, keep: usize, seed: u64) -> Vec<Scored> {
    let n = cands.len();
    let nf = field.len();
    let w = field.normalized();
    let mut pts = vec![vec![0.0; nf]; n];
    let mut games = vec![0u32; n];
    let mut alive: Vec<usize> = (0..n).collect();
    let mut g = cfg.games.max(1);
    let mut k0 = 0u32;
    let rates = |pts: &Vec<Vec<f64>>, games: &Vec<u32>, i: usize| -> Vec<f64> { pts[i].iter().map(|p| p / (2.0 * games[i].max(1) as f64)).collect() };
    let rounds = cfg.race_rounds.max(1);
    for round in 0..rounds {
        let sub: Vec<Deck> = alive.iter().map(|&i| cands[i].clone()).collect();
        let p = eval_points(pool, &sub, &field.decks, cfg.pilot, cfg.threads, g, k0, seed);
        for (j, &i) in alive.iter().enumerate() {
            for f in 0..nf {
                pts[i][f] += p[j][f];
            }
            games[i] += g;
        }
        k0 += g;
        if round + 1 == rounds {
            break;
        }
        let mut sc: Vec<(usize, f64)> = alive.iter().map(|&i| (i, combine(&rates(&pts, &games, i), &w, obj))).collect();
        sc.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
        let next = (alive.len() / 2).max(keep).min(alive.len());
        alive = sc.into_iter().take(next).map(|x| x.0).collect();
        g *= 2;
    }
    let fin: HashSet<usize> = alive.iter().cloned().collect();
    let mut out: Vec<Scored> = (0..n)
        .map(|i| {
            let r = rates(&pts, &games, i);
            Scored { deck: cands[i].clone(), score: combine(&r, &w, obj), rates: r, games: games[i], survived: fin.contains(&i) }
        })
        .collect();
    out.sort_by(|a, b| b.survived.cmp(&a.survived).then(b.score.partial_cmp(&a.score).unwrap()));
    out
}

// ---------------------------------------------------------------- metagame

/// m[i][j] = win rate of deck i vs deck j (both seats, paired seeds).
pub fn matchup_matrix(pool: &Pool, decks: &[Deck], cfg: &EvalCfg, seed: u64) -> Vec<Vec<f64>> {
    let n = decks.len();
    let mut jobs = Vec::new();
    for i in 0..n {
        for j in i + 1..n {
            for k in 0..cfg.games {
                jobs.push((i, j, k));
            }
        }
    }
    let res = par_map(&jobs, cfg.threads, |&(i, j, k)| (i, j, paired(pool, &decks[i], &decks[j], cfg.pilot, mix(seed, (i * 1000 + j) as u64, k as u64))));
    let mut m = vec![vec![0.5; n]; n];
    let mut acc = vec![vec![0.0; n]; n];
    for (i, j, p) in res {
        acc[i][j] += p;
    }
    let per = cfg.games.max(1) as f64 * 2.0;
    for i in 0..n {
        for j in i + 1..n {
            m[i][j] = acc[i][j] / per;
            m[j][i] = 1.0 - m[i][j];
        }
    }
    m
}

/// Nash equilibrium of the symmetric "pick a deck" game (regret matching+).
/// Decks with weight are the real tier 1; zero weight = dominated.
pub fn nash(m: &[Vec<f64>], iters: usize) -> Vec<f64> {
    let n = m.len();
    if n == 0 {
        return vec![];
    }
    let mut regret = vec![0.0; n];
    let mut avg = vec![0.0; n];
    let mut x = vec![1.0 / n as f64; n];
    for t in 0..iters {
        let u: Vec<f64> = (0..n).map(|i| (0..n).map(|j| (m[i][j] - 0.5) * x[j]).sum()).collect();
        let ev: f64 = (0..n).map(|i| x[i] * u[i]).sum();
        for i in 0..n {
            regret[i] = (regret[i] + u[i] - ev).max(0.0);
        }
        let s: f64 = regret.iter().sum();
        for i in 0..n {
            x[i] = if s > 0.0 { regret[i] / s } else { 1.0 / n as f64 };
            avg[i] += x[i] * (t + 1) as f64; // linear averaging converges faster
        }
    }
    let s: f64 = avg.iter().sum();
    avg.iter().map(|v| v / s).collect()
}

/// Re-weight the field toward the equilibrium of its own decks:
/// w = prior_mix · current + (1 − prior_mix) · Nash.
pub fn nash_reweight(pool: &Pool, field: &mut Field, cfg: &EvalCfg, prior_mix: f64, seed: u64) -> Vec<f64> {
    let m = matchup_matrix(pool, &field.decks, cfg, seed);
    let eq = nash(&m, 4000);
    let prior = field.normalized();
    for i in 0..field.len() {
        field.weights[i] = prior_mix * prior[i] + (1.0 - prior_mix) * eq[i] + 1e-4;
    }
    eq
}

// ------------------------------------------------------------- proposals

pub struct SearchOpts {
    /// candidates generated per simulated candidate (surrogate screens them)
    pub oversample: usize,
    /// fraction of simulated candidates picked at random instead of by the surrogate
    pub explore: f64,
    /// UCB exploration weight on surrogate uncertainty
    pub beta: f32,
    pub nash_every: usize,
    pub field_size: usize,
    pub seed: u64,
}

impl Default for SearchOpts {
    fn default() -> Self {
        SearchOpts { oversample: 8, explore: 0.25, beta: 1.0, nash_every: 3, field_size: 12, seed: 1 }
    }
}

/// Generate `n` new decks from `parents` (best first): oversample with
/// surrogate-guided mutation and crossover, then pick by UCB.
/// Returns (decks, surrogate predictions or NaN).
fn field_counts(pool: &Pool, field: &Field) -> Vec<Vec<u8>> {
    field.decks.iter().map(|d| deck::counts(pool, d)).collect()
}

/// Feed every candidate's per-opponent results to the surrogate.
fn learn(pool: &Pool, sur: &mut Surrogate, field: &Field, scored: &[Scored]) {
    let fc = field_counts(pool, field);
    for s in scored {
        sur.add_matchups(&deck::counts(pool, &s.deck), &fc, &s.rates, s.games);
    }
    sur.train(1);
}

#[allow(clippy::too_many_arguments)]
fn propose(pool: &Pool, parents: &[Deck], sur: &Surrogate, field: &Field, obj: Objective, n: usize, o: &SearchOpts, seen: &HashSet<Deck>, rng: &mut Rng) -> (Vec<Deck>, Vec<f64>) {
    let fc = field_counts(pool, field);
    let w = field.normalized();
    let score = |r: &[f64]| combine(r, &w, obj);
    let values = if sur.trained() { Some(sur.card_values(&deck::counts(pool, &parents[0]), &fc, &score)) } else { None };
    let temp = values.as_ref().map(|v| {
        let m = v.iter().sum::<f32>() / v.len() as f32;
        (v.iter().map(|x| (x - m) * (x - m)).sum::<f32>() / v.len() as f32).sqrt().max(1e-4)
    });
    let bias = values.as_ref().map(|v| Bias { value: v, temp: temp.unwrap() });
    let want = if sur.trained() { n * o.oversample.max(1) } else { n };
    let mut kids: Vec<Deck> = Vec::with_capacity(want);
    let mut local: HashSet<Deck> = HashSet::new();
    let mut guard = 0;
    while kids.len() < want && guard < want * 20 {
        guard += 1;
        // parents ranked best first: bias selection toward the top
        let pick = |rng: &mut Rng| {
            let a = rng.below(parents.len() as u32) as usize;
            let b = rng.below(parents.len() as u32) as usize;
            a.min(b)
        };
        let a = pick(rng);
        let child = if rng.below(10) < 3 && parents.len() > 1 {
            let b = pick(rng);
            let c = deck::crossover(pool, &parents[a], &parents[b], rng);
            deck::mutate_with(pool, &c, rng, bias.as_ref())
        } else {
            deck::mutate_with(pool, &parents[a], rng, bias.as_ref())
        };
        if !seen.contains(&child) && local.insert(child.clone()) {
            kids.push(child);
        }
    }
    if !sur.trained() || kids.len() <= n {
        let p = vec![f64::NAN; kids.len()];
        return (kids, p);
    }
    let preds: Vec<(f32, f32)> = kids.iter().map(|k| sur.predict_field(&deck::counts(pool, k), &fc, &score)).collect();
    let mut idx: Vec<usize> = (0..kids.len()).collect();
    idx.sort_by(|&a, &b| (preds[b].0 + o.beta * preds[b].1).partial_cmp(&(preds[a].0 + o.beta * preds[a].1)).unwrap());
    let n_greedy = ((n as f64) * (1.0 - o.explore)).round() as usize;
    let mut chosen: Vec<usize> = idx[..n_greedy.min(idx.len())].to_vec();
    let mut rest: Vec<usize> = idx[n_greedy.min(idx.len())..].to_vec();
    rng.shuffle(&mut rest);
    chosen.extend(rest.into_iter().take(n - chosen.len()));
    let decks = chosen.iter().map(|&i| kids[i].clone()).collect();
    let p = chosen.iter().map(|&i| preds[i].0 as f64).collect();
    (decks, p)
}

fn surrogate_accuracy(pred: &[f64], scored: &[Scored], decks: &[Deck]) -> f64 {
    let (mut a, mut b) = (Vec::new(), Vec::new());
    for (d, p) in decks.iter().zip(pred) {
        if p.is_nan() {
            continue;
        }
        if let Some(s) = scored.iter().find(|s| &s.deck == d) {
            a.push(*p);
            b.push(s.score);
        }
    }
    spearman(&a, &b)
}

pub struct SearchResult {
    pub ranked: Vec<Scored>,
    pub field: Field,
    pub surrogate: Surrogate,
}

fn init_field(pool: &Pool, base: &Field, seeds: &[Deck], rng: &mut Rng) -> Field {
    let mut f = base.clone();
    for (i, d) in seeds.iter().enumerate() {
        f.push(d.clone(), 1.0, format!("seed{i}"), false);
    }
    while f.len() < 4 {
        f.push(deck::random_deck(pool, rng), 1.0, "random".into(), false);
    }
    f
}

// ------------------------------------------------------------------------ GA

pub struct GaOpts {
    pub pop: usize,
    pub gens: usize,
    pub elite: usize,
}

/// Surrogate-assisted genetic search against a co-evolving, Nash-weighted field.
pub fn evolve(pool: &Pool, seeds: &[Deck], base: &Field, cfg: &EvalCfg, obj: Objective, ga: &GaOpts, o: &SearchOpts, log: &mut dyn FnMut(String)) -> SearchResult {
    let mut rng = Rng::new(o.seed);
    let mut field = init_field(pool, base, seeds, &mut rng);
    let mut sur = Surrogate::new(pool.len(), 4, o.seed ^ 0x5u64);
    let mut seen: HashSet<Deck> = HashSet::new();
    let mut pop: Vec<Deck> = seeds.to_vec();
    pop.extend(base.decks.iter().cloned());
    while pop.len() < ga.pop {
        pop.push(deck::random_deck(pool, &mut rng));
    }
    pop.truncate(ga.pop.max(seeds.len()));
    let mut preds = vec![f64::NAN; pop.len()];
    let mut ranked: Vec<Scored> = Vec::new();
    let mut total_games = 0u64;
    for gen in 0..ga.gens {
        let t0 = std::time::Instant::now();
        let keep = ga.elite.max(ga.pop / 4);
        ranked = race(pool, pop.clone(), &field, cfg, obj, keep, mix(o.seed, gen as u64, 77));
        total_games += ranked.iter().map(|s| s.games as u64 * 2 * field.len() as u64).sum::<u64>();
        let acc = surrogate_accuracy(&preds, &ranked, &pop);
        for s in &ranked {
            seen.insert(s.deck.clone());
        }
        learn(pool, &mut sur, &field, &ranked);
        let w = field.normalized();
        log(format!(
            "gen {gen:>3}  best {:.3} (mean wr {:.3})  median {:.3}  field {:>2}  surrogate rank-corr {}  {:>8} games total  {:.1}s  [{:?}]",
            ranked[0].score,
            ranked[0].mean(&w),
            ranked[ranked.len() / 2].score,
            field.len(),
            if acc.is_nan() { "  -  ".to_string() } else { format!("{acc:+.2}") },
            total_games,
            t0.elapsed().as_secs_f64(),
            ALL_TYPES[deck::primary_type(pool, &ranked[0].deck)]
        ));
        // hall of fame + equilibrium field
        let avg_w = field.weights.iter().sum::<f64>() / field.len() as f64;
        field.push(ranked[0].deck.clone(), avg_w, format!("champ-g{gen}"), false);
        if o.nash_every > 0 && (gen + 1) % o.nash_every == 0 {
            let qcfg = EvalCfg { games: cfg.games.max(4), race_rounds: 1, ..*cfg };
            nash_reweight(pool, &mut field, &qcfg, 0.5, mix(o.seed, gen as u64, 5));
        }
        field.trim(o.field_size);
        if gen + 1 == ga.gens {
            break;
        }
        let parents: Vec<Deck> = ranked.iter().filter(|s| s.survived).map(|s| s.deck.clone()).collect();
        let elites: Vec<Deck> = parents.iter().take(ga.elite).cloned().collect();
        let (kids, kp) = propose(pool, &parents, &sur, &field, obj, ga.pop - elites.len(), o, &seen, &mut rng);
        preds = vec![f64::NAN; elites.len()];
        preds.extend(kp);
        pop = elites;
        pop.extend(kids);
    }
    SearchResult { ranked, field, surrogate: sur }
}

// ----------------------------------------------------------------- MAP-Elites

pub struct Archive {
    pub bins: usize,
    pub e_bounds: Vec<f64>,
    pub p_bounds: Vec<f64>,
    /// (deck, score, cell)
    pub elites: Vec<(Deck, f64, usize)>,
}

fn energy_count(pool: &Pool, d: &[u16]) -> f64 {
    d.iter().filter(|&&c| pool.card(c).kind == Kind::Energy).count() as f64
}
fn pokemon_count(pool: &Pool, d: &[u16]) -> f64 {
    d.iter().filter(|&&c| pool.card(c).is_pokemon()).count() as f64
}

fn quantile_bounds(mut v: Vec<f64>, bins: usize) -> Vec<f64> {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    (1..bins).map(|k| v[(k * v.len() / bins).min(v.len() - 1)]).collect()
}

fn bin_of(x: f64, bounds: &[f64]) -> usize {
    bounds.iter().filter(|&&b| x >= b).count()
}

impl Archive {
    pub fn cell(&self, pool: &Pool, d: &[u16]) -> usize {
        let t = deck::primary_type(pool, d);
        (t * self.bins + bin_of(energy_count(pool, d), &self.e_bounds)) * self.bins + bin_of(pokemon_count(pool, d), &self.p_bounds)
    }
    pub fn describe(&self, cell: usize) -> String {
        let b = self.bins;
        let pb = cell % b;
        let eb = (cell / b) % b;
        let t = cell / (b * b);
        let range = |bounds: &[f64], i: usize| {
            let lo = if i == 0 { "0".to_string() } else { format!("{}", bounds[i - 1]) };
            let hi = if i >= bounds.len() { "60".to_string() } else { format!("{}", bounds[i] - 1.0) };
            format!("{lo}-{hi}")
        };
        format!("{:?}, {} energy, {} pokemon", ALL_TYPES[t], range(&self.e_bounds, eb), range(&self.p_bounds, pb))
    }
    /// Insert; returns true if it became (or replaced) a cell's elite.
    pub fn insert(&mut self, pool: &Pool, d: Deck, s: f64) -> bool {
        let c = self.cell(pool, &d);
        match self.elites.iter_mut().find(|e| e.2 == c) {
            Some(e) => {
                if s > e.1 {
                    *e = (d, s, c);
                    true
                } else {
                    false
                }
            }
            None => {
                self.elites.push((d, s, c));
                true
            }
        }
    }
    /// Sliding boundaries: move cell edges to the quantiles of all decks seen,
    /// then re-insert the elites (best per new cell survives).
    pub fn rebin(&mut self, pool: &Pool, seen: &[(f64, f64)]) {
        if seen.len() < self.bins * 4 {
            return;
        }
        self.e_bounds = quantile_bounds(seen.iter().map(|x| x.0).collect(), self.bins);
        self.p_bounds = quantile_bounds(seen.iter().map(|x| x.1).collect(), self.bins);
        let old = std::mem::take(&mut self.elites);
        for (d, s, _) in old {
            self.insert(pool, d, s);
        }
    }
}

pub struct MeOpts {
    pub iters: usize,
    pub batch: usize,
    pub bins: usize,
    pub refresh: usize,
}

/// Surrogate-assisted MAP-Elites with sliding boundaries (DSA-ME style).
pub fn map_elites(pool: &Pool, seeds: &[Deck], base: &Field, cfg: &EvalCfg, obj: Objective, me: &MeOpts, o: &SearchOpts, log: &mut dyn FnMut(String)) -> (Archive, SearchResult) {
    let mut rng = Rng::new(o.seed);
    let mut field = init_field(pool, base, seeds, &mut rng);
    let mut sur = Surrogate::new(pool.len(), 4, o.seed ^ 0x9u64);
    let mut arch = Archive { bins: me.bins.max(1), e_bounds: vec![], p_bounds: vec![], elites: vec![] };
    arch.e_bounds = (1..arch.bins).map(|k| 6.0 + k as f64 * 12.0 / arch.bins as f64).collect();
    arch.p_bounds = (1..arch.bins).map(|k| 8.0 + k as f64 * 14.0 / arch.bins as f64).collect();
    let mut seen: HashSet<Deck> = HashSet::new();
    let mut desc: Vec<(f64, f64)> = Vec::new();
    let mut init: Vec<Deck> = seeds.to_vec();
    init.extend(base.decks.iter().cloned());
    while init.len() < me.batch * 3 {
        init.push(deck::random_deck(pool, &mut rng));
    }
    let mut decks = init;
    let mut preds = vec![f64::NAN; decks.len()];
    let rounds = me.iters.div_ceil(me.batch.max(1));
    let mut total_games = 0u64;
    let mut last = Vec::new();
    for r in 0..rounds {
        let scored = race(pool, decks.clone(), &field, cfg, obj, (decks.len() / 4).max(1), mix(o.seed, r as u64, 2));
        total_games += scored.iter().map(|s| s.games as u64 * 2 * field.len() as u64).sum::<u64>();
        let acc = surrogate_accuracy(&preds, &scored, &decks);
        let mut added = 0;
        for s in &scored {
            seen.insert(s.deck.clone());
            desc.push((energy_count(pool, &s.deck), pokemon_count(pool, &s.deck)));
            if s.survived && arch.insert(pool, s.deck.clone(), s.score) {
                added += 1;
            }
        }
        learn(pool, &mut sur, &field, &scored);
        last = scored;
        if (r + 1) % me.refresh.max(1) == 0 || r + 1 == rounds {
            arch.rebin(pool, &desc);
            // field = real metagame + strongest elites of distinct cells, Nash weighted
            let mut by_score: Vec<&(Deck, f64, usize)> = arch.elites.iter().collect();
            by_score.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
            let mut nf = base.clone();
            if nf.is_empty() {
                for (i, d) in seeds.iter().enumerate() {
                    nf.push(d.clone(), 1.0, format!("seed{i}"), true);
                }
            }
            for (d, _, c) in by_score.iter().take(o.field_size) {
                nf.push(d.clone(), 1.0, format!("elite-c{c}"), false);
            }
            let qcfg = EvalCfg { games: cfg.games.max(4), race_rounds: 1, ..*cfg };
            nash_reweight(pool, &mut nf, &qcfg, 0.5, mix(o.seed, r as u64, 9));
            nf.trim(o.field_size + base.len());
            field = nf;
            // re-score the archive against the new field
            let ad: Vec<Deck> = arch.elites.iter().map(|e| e.0.clone()).collect();
            let rs = race(pool, ad, &field, &EvalCfg { race_rounds: 1, ..*cfg }, obj, usize::MAX, mix(o.seed, r as u64, 3));
            learn(pool, &mut sur, &field, &rs);
            arch.elites = rs.iter().map(|s| (s.deck.clone(), s.score, arch.cell(pool, &s.deck))).collect();
            let best = arch.elites.iter().map(|x| x.1).fold(f64::MIN, f64::max);
            log(format!(
                "round {:>4}/{rounds}  cells {:>3}  best {best:.3}  +{added} this batch  surrogate rank-corr {}  field {}  {} games",
                r + 1,
                arch.elites.len(),
                if acc.is_nan() { "  -  ".to_string() } else { format!("{acc:+.2}") },
                field.len(),
                total_games
            ));
        }
        if r + 1 == rounds {
            break;
        }
        let mut parents: Vec<(Deck, f64)> = arch.elites.iter().map(|e| (e.0.clone(), e.1)).collect();
        parents.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
        // uniform over cells (diversity) — shuffle, but keep the best first for guided-mutation values
        let best = parents[0].0.clone();
        let mut ps: Vec<Deck> = parents.into_iter().map(|x| x.0).collect();
        rng.shuffle(&mut ps[1..]);
        ps[0] = best;
        let (kids, kp) = propose(pool, &ps, &sur, &field, obj, me.batch, o, &seen, &mut rng);
        decks = kids;
        preds = kp;
    }
    let mut ranked: Vec<Scored> = arch
        .elites
        .iter()
        .map(|(d, s, _)| last.iter().find(|x| &x.deck == d).cloned().unwrap_or(Scored { deck: d.clone(), score: *s, rates: vec![], games: 0, survived: true }))
        .collect();
    ranked.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap());
    (arch, SearchResult { ranked, field, surrogate: sur })
}

// ---------------------------------------------------------------------- coach

/// Hill-climb with single-card swaps: race every legal swap, then confirm the
/// winner head-to-head against the current list on fresh seeds.
pub fn coach(pool: &Pool, start: &[u16], field: &Field, cfg: &EvalCfg, obj: Objective, rounds: usize, seed: u64, log: &mut dyn FnMut(String)) -> Deck {
    let mut cur: Deck = start.to_vec();
    for r in 0..rounds {
        let c = deck::counts(pool, &cur);
        let mut cands: Vec<Deck> = vec![cur.clone()];
        let mut label: Vec<String> = vec!["(current)".into()];
        for out in 0..c.len() {
            if c[out] == 0 {
                continue;
            }
            for inn in 0..c.len() {
                if inn == out || !pool.cards[inn].searchable() {
                    continue;
                }
                let mut c2 = c.clone();
                c2[out] -= 1;
                c2[inn] += 1;
                let d = deck::from_counts(&c2);
                if deck::validate(pool, &d).is_ok() {
                    cands.push(d);
                    label.push(format!("-1 {}  +1 {}", pool.label(out as u16), pool.label(inn as u16)));
                }
            }
        }
        let screen = EvalCfg { games: (cfg.games / 4).max(1), race_rounds: cfg.race_rounds.max(3), ..*cfg };
        let res = race(pool, cands.clone(), field, &screen, obj, 6, mix(seed, r as u64, 11));
        let Some(best) = res.iter().find(|s| s.deck != cur) else { break };
        let bi = cands.iter().position(|d| d == &best.deck).unwrap();
        // confirm on fresh seeds
        let w = field.normalized();
        let pts = eval_points(pool, &[cur.clone(), best.deck.clone()], &field.decks, cfg.pilot, cfg.threads, cfg.games * 2, 1_000_000 + r as u32 * 10_000, seed);
        let per = (cfg.games * 4) as f64;
        let rc: Vec<f64> = pts[0].iter().map(|p| p / per).collect();
        let rb: Vec<f64> = pts[1].iter().map(|p| p / per).collect();
        let (sc, sb) = (combine(&rc, &w, obj), combine(&rb, &w, obj));
        let n = field.len() as f64 * per;
        if sb - sc < margin(combine(&rc, &w, Objective::Mean), n) * 0.5 {
            log(format!("round {r}: best swap {} did not hold up ({sc:.3} vs {sb:.3}); stopping", label[bi]));
            break;
        }
        log(format!("round {r}: {}  {sc:.3} -> {sb:.3}", label[bi]));
        cur = best.deck.clone();
    }
    cur
}

// -------------------------------------------------------------- card impact

pub struct CardImpact {
    pub card: u16,
    pub decks_with: usize,
    pub mean_with: f64,
    pub mean_without: f64,
}

/// Mean score of decks that run the card vs decks that don't.
pub fn card_impact(pool: &Pool, scored: &[(Deck, f64)]) -> Vec<CardImpact> {
    let mut out = Vec::new();
    for id in 0..pool.len() as u16 {
        let (mut sw, mut nw, mut so, mut no) = (0.0, 0usize, 0.0, 0usize);
        for (d, s) in scored {
            if d.contains(&id) {
                sw += s;
                nw += 1;
            } else {
                so += s;
                no += 1;
            }
        }
        out.push(CardImpact {
            card: id,
            decks_with: nw,
            mean_with: if nw > 0 { sw / nw as f64 } else { f64::NAN },
            mean_without: if no > 0 { so / no as f64 } else { f64::NAN },
        });
    }
    out
}

/// Re-test finalists with several pilots. A deck that only wins with one pilot
/// is probably exploiting that pilot's blind spots.
pub fn verify_pilots(pool: &Pool, decks: &[Deck], field: &Field, pilots: &[AgentKind], games: u32, threads: usize, obj: Objective, seed: u64) -> Vec<Vec<f64>> {
    let w = field.normalized();
    pilots
        .iter()
        .map(|&p| {
            let pts = eval_points(pool, decks, &field.decks, p, threads, games, 2_000_000, seed);
            pts.iter().map(|r| combine(&r.iter().map(|x| x / (2.0 * games as f64)).collect::<Vec<_>>(), &w, obj)).collect()
        })
        .collect()
}
