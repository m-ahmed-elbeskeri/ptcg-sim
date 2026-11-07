//! Opponent-decklist prediction for `determinize` (FEATURES.md F29).
//!
//! `Game::determinize` re-deals the opponent's hidden cards from their *true* remaining cards, which
//! tells a searching agent the exact 60 the opponent registered. `determinize_with` instead samples
//! the hidden cards from a prior over tournament lists (`decks/real/**/NN_Archetype.txt`), conditioned
//! on what the observer has seen of the opponent's cards (`Player.seen_*`, `known_hand`, the public
//! zones). The model never reads the opponent's hand, deck or Prizes; tables live here, not in `Game`.

use crate::cards::*;
use crate::deck::{self, Deck};
use crate::rng::Rng;
use crate::state::*;

/// Lists that miss k of the observed copies of a card are kept with weight eps^k.
pub const EPS: f32 = 0.05;

pub struct DeckModel {
    /// list name (`<tournament>/<file stem>`), archetype id, placement prior
    pub names: Vec<String>,
    pub archetype: Vec<u16>,
    pub archetypes: Vec<String>,
    pub prior: Vec<f32>,
    n_cards: usize,
    /// lists × cards, copies of each card id
    counts: Vec<u8>,
}

/// Posterior weights over the model's lists for one decision.
pub struct Posterior {
    pub w: Vec<f32>,
    cdf: Vec<f32>,
}

impl Posterior {
    pub fn sample(&self, r: &mut Rng) -> usize {
        let tot = *self.cdf.last().unwrap_or(&0.0);
        let x = r.f32() * tot;
        self.cdf.partition_point(|&c| c <= x).min(self.cdf.len().saturating_sub(1))
    }
    /// Posterior mass of lists whose archetype name starts with `prefix`.
    pub fn archetype_mass(&self, m: &DeckModel, prefix: &str) -> f32 {
        let tot: f32 = self.w.iter().sum();
        let hit: f32 = self.w.iter().enumerate().filter(|(l, _)| m.archetypes[m.archetype[*l] as usize].starts_with(prefix)).map(|(_, w)| w).sum();
        if tot > 0.0 {
            hit / tot
        } else {
            0.0
        }
    }
}

/// "NN_Archetype" -> (place, archetype)
fn parse_name(stem: &str) -> (u32, String) {
    match stem.split_once('_') {
        Some((n, a)) if n.chars().all(|c| c.is_ascii_digit()) => (n.parse().unwrap_or(1), a.to_string()),
        _ => (1, stem.to_string()),
    }
}

impl DeckModel {
    /// Every list `deck::load` accepts under `dir` (one level of tournament folders, or the folder
    /// itself). Lists equal to one of `exclude` (as multisets) are left out: leave-one-out evaluation.
    pub fn load(pool: &Pool, dir: &str, exclude: &[&[u16]]) -> DeckModel {
        let mut lists: Vec<(String, Deck)> = Vec::new();
        let mut dirs: Vec<std::path::PathBuf> = vec![std::path::PathBuf::from(dir)];
        if let Ok(rd) = std::fs::read_dir(dir) {
            let mut sub: Vec<_> = rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
            sub.sort();
            dirs.extend(sub);
        }
        for d in dirs {
            let Ok(rd) = std::fs::read_dir(&d) else { continue };
            let mut files: Vec<_> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().map_or(false, |x| x == "txt")).collect();
            files.sort();
            let folder = d.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            for f in files {
                if let Ok(dk) = deck::load(pool, &f.to_string_lossy()) {
                    lists.push((format!("{folder}/{}", f.file_stem().unwrap().to_string_lossy()), dk));
                }
            }
        }
        DeckModel::from_lists(pool, lists, exclude)
    }

    pub fn from_lists(pool: &Pool, lists: Vec<(String, Deck)>, exclude: &[&[u16]]) -> DeckModel {
        let n_cards = pool.len();
        let mut m = DeckModel { names: vec![], archetype: vec![], archetypes: vec![], prior: vec![], n_cards, counts: vec![] };
        let sorted = |d: &[u16]| {
            let mut v = d.to_vec();
            v.sort_unstable();
            v
        };
        let ex: Vec<Vec<u16>> = exclude.iter().map(|d| sorted(d)).collect();
        for (name, d) in lists {
            if ex.contains(&sorted(&d)) {
                continue;
            }
            let stem = name.rsplit('/').next().unwrap_or(&name);
            let (place, arch) = parse_name(stem);
            let a = match m.archetypes.iter().position(|x| *x == arch) {
                Some(i) => i,
                None => {
                    m.archetypes.push(arch);
                    m.archetypes.len() - 1
                }
            };
            m.names.push(name);
            m.archetype.push(a as u16);
            m.prior.push(1.0 / (1.0 + 0.1 * (place.max(1) - 1) as f32));
            let base = m.counts.len();
            m.counts.resize(base + n_cards, 0);
            for &c in &d {
                m.counts[base + c as usize] = m.counts[base + c as usize].saturating_add(1);
            }
        }
        m
    }

    pub fn len(&self) -> usize {
        self.names.len()
    }
    pub fn is_empty(&self) -> bool {
        self.names.is_empty()
    }
    #[inline]
    pub fn count(&self, l: usize, c: u16) -> u8 {
        self.counts[l * self.n_cards + c as usize]
    }

    /// Weights of each list given what is known about player `opp`'s cards in `g`.
    pub fn posterior(&self, g: &Game, opp: usize) -> Posterior {
        let k = evidence(g, opp);
        let ln_eps = EPS.ln();
        let mut lw: Vec<f32> = (0..self.len())
            .map(|l| {
                let mut s = self.prior[l].ln();
                for &(c, n) in &k {
                    let have = if (c as usize) < self.n_cards { self.count(l, c) } else { 0 };
                    if have < n {
                        s += (n - have) as f32 * ln_eps;
                    }
                }
                s
            })
            .collect();
        let mx = lw.iter().cloned().fold(f32::MIN, f32::max);
        for x in lw.iter_mut() {
            *x = (*x - mx).exp();
        }
        let mut cdf = Vec::with_capacity(lw.len());
        let mut acc = 0.0;
        for &x in &lw {
            acc += x;
            cdf.push(acc);
        }
        Posterior { w: lw, cdf }
    }
}

/// What player q's opponent knows q's list contains, per card id: the most copies ever public at
/// once (`Player.seen_*`, maintained while `Game.track_info`), and the cards public right now plus
/// the known hand cards. Sparse, sorted by card id.
pub fn evidence(g: &Game, q: usize) -> Vec<(u16, u8)> {
    // ---- R5 P4 ----
    // (face-up Prize cards, F49, are part of `public_cards`)
    let mut now: Vec<(u16, u8)> = Vec::new();
    let add = |c: u16, v: &mut Vec<(u16, u8)>| match v.iter_mut().find(|x| x.0 == c) {
        Some(x) => x.1 += 1,
        None => v.push((c, 1)),
    };
    g.public_cards(q, false, &mut |c| add(c, &mut now));
    for &c in known_in_hand(g, q).iter() {
        add(c, &mut now);
    }
    let pl = &g.p[q];
    for i in 0..pl.n_seen as usize {
        let (c, n) = (pl.seen_c[i], pl.seen_n[i]);
        match now.iter_mut().find(|x| x.0 == c) {
            Some(x) => x.1 = x.1.max(n),
            None => now.push((c, n)),
        }
    }
    now.sort_unstable();
    now
}

/// q's known hand cards that really are in q's hand (multiset intersection).
fn known_in_hand(g: &Game, q: usize) -> Vec<u16> {
    let pl = &g.p[q];
    let mut hand: Vec<u16> = pl.hand.as_slice().to_vec();
    let mut out = Vec::new();
    for &c in pl.known_hand.as_slice() {
        if let Some(i) = hand.iter().position(|&x| x == c) {
            hand.swap_remove(i);
            out.push(c);
        }
    }
    out
}

impl Game {
    /// Like `determinize(obs, seed)`, but the opponent's hidden cards (hand minus the cards obs has
    /// seen there, deck, Prizes) are sampled from `model`'s lists weighted by `post` (from
    /// `DeckModel::posterior(self, 1 - obs)`), patched to contain everything obs has seen. The
    /// opponent's true list is never read. Falls back to `determinize` if the sample can't be dealt.
    pub fn determinize_with(&self, pool: &Pool, obs: usize, seed: u64, post: &Posterior, model: &DeckModel) -> Game {
        let mut g = self.determinize(obs, seed);
        g.track_info = false;
        if model.is_empty() {
            return g;
        }
        let o = 1 - obs;
        let mut r = Rng::new(seed ^ 0x9e37_79b9_7f4a_7c15);
        let n = pool.len();
        // fixed (public / known) cards of the opponent
        let mut fixed = vec![0u8; n];
        self.public_cards(o, true, &mut |c| fixed[c as usize] += 1);
        let opp_hand_seen = self.phase == Phase::Choose(obs as u8) && self.choice.kind == ChoiceKind::PickCard && self.choice.who as usize == o && self.choice.zone == Src::Hand;
        let kh: Vec<u16> = if opp_hand_seen { self.p[o].hand.as_slice().to_vec() } else { known_in_hand(self, o) };
        for &c in &kh {
            fixed[c as usize] += 1;
        }
        // [R5 P4] the opponent's deck cards obs is looking at (F56 2) stay; face-up Prizes are in `public_cards`
        let fx = self.fixed_hidden(obs, o);
        for (i, &c) in self.p[o].deck.as_slice().iter().enumerate() {
            if fx.deck & (1 << i) != 0 {
                fixed[c as usize] += 1;
            }
        }
        // ---- FINAL B ---- face-down Prizes obs has looked at (LookPrize) stay too
        for (k, &c) in self.p[o].prizes.as_slice().iter().enumerate() {
            if fx.prizes & !self.p[o].prize_up & (1 << k) != 0 {
                fixed[c as usize] += 1;
            }
        }
        // target list T = max(L, K), trimmed back to 60 copies that keep K
        let l = post.sample(&mut r);
        let mut t: Vec<u8> = (0..n).map(|c| model.count(l, c as u16)).collect();
        let mut need = vec![0u8; n];
        for (c, k) in evidence(self, o) {
            need[c as usize] = k.max(fixed[c as usize]);
        }
        for c in 0..n {
            need[c] = need[c].max(fixed[c]);
            t[c] = t[c].max(need[c]);
        }
        let mut total: usize = t.iter().map(|&x| x as usize).sum();
        while total > deck::DECK_SIZE {
            // drop a random copy the evidence doesn't require
            let spare: usize = (0..n).map(|c| (t[c] - need[c]) as usize).sum();
            if spare == 0 {
                break;
            }
            let mut x = r.below(spare as u32) as usize;
            for c in 0..n {
                let s = (t[c] - need[c]) as usize;
                if x < s {
                    t[c] -= 1;
                    break;
                }
                x -= s;
            }
            total -= 1;
        }
        // hidden multiset H = T - fixed, dealt into the hidden hand slots, the deck and the Prizes
        let mut h: Vec<u16> = Vec::with_capacity(64);
        for c in 0..n {
            for _ in fixed[c]..t[c] {
                h.push(c as u16);
            }
        }
        let pl = &self.p[o];
        let hidden_hand = pl.hand.len() - kh.len();
        let slots = hidden_hand + (pl.deck.len() - fx.deck.count_ones() as usize) + (pl.prizes.len() - fx.prizes.count_ones() as usize);
        if h.len() != slots || (0..n).any(|c| fixed[c] > t[c]) {
            debug_assert!(false, "determinize_with: {} hidden cards for {} slots", h.len(), slots);
            return g;
        }
        r.shuffle(&mut h);
        let gp = &mut g.p[o];
        let mut k = 0;
        for (i, &c) in kh.iter().enumerate() {
            gp.hand.c[i] = c;
        }
        for i in kh.len()..gp.hand.len() {
            gp.hand.c[i] = h[k];
            k += 1;
        }
        for i in 0..gp.deck.len() {
            if fx.deck & (1 << i) == 0 {
                gp.deck.c[i] = h[k];
                k += 1;
            }
        }
        for i in 0..gp.prizes.len() {
            if fx.prizes & (1 << i) == 0 {
                gp.prizes.c[i] = h[k];
                k += 1;
            }
        }
        g
    }
}
