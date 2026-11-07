//! Deck surrogate model: predicts deck-vs-deck win rates from both card lists so the
//! deck search can screen thousands of candidates per second and only simulate
//! the promising ones (Deep Surrogate Assisted MAP-Elites, Zhang et al. 2022).
//!
//! Model = ensemble of DeepFM nets (pure Rust, Adam):
//!   y = b + Σ w_i x_i                         card value (linear)
//!     + ½ Σ_f [(Σ_i v_if x_i)² − Σ_i v_if² x_i²]   pairwise card synergy (factorization machine)
//!     + MLP(Σ_i v_i x_i)                       higher-order interactions
//! x_i = copies/4. Ensemble members train on bootstrap resamples; their spread
//! is the uncertainty used for UCB exploration (mean + β·std).

use crate::rng::Rng;

pub type Sparse = Vec<(u16, f32)>;

pub fn featurize(counts: &[u8]) -> Sparse {
    counts.iter().enumerate().filter(|(_, &c)| c > 0).map(|(i, &c)| (i as u16, c as f32 / 4.0)).collect()
}

const B1: f32 = 0.9;
const B2: f32 = 0.999;
const EPS: f32 = 1e-8;

#[derive(Clone)]
struct Net {
    n: usize,
    k: usize,
    h: usize,
    p: Vec<f32>,
    m: Vec<f32>,
    v: Vec<f32>,
    t: i32,
}

impl Net {
    // parameter layout offsets
    fn ow(&self) -> usize {
        1
    }
    fn ov(&self) -> usize {
        1 + self.n
    }
    fn ow1(&self) -> usize {
        self.ov() + self.n * self.k
    }
    fn ob1(&self) -> usize {
        self.ow1() + self.h * self.k
    }
    fn ow2(&self) -> usize {
        self.ob1() + self.h
    }
    fn ob2(&self) -> usize {
        self.ow2() + self.h
    }

    fn new(n: usize, k: usize, h: usize, rng: &mut Rng) -> Net {
        let total = 1 + n + n * k + h * k + h + h + 1;
        let mut net = Net { n, k, h, p: vec![0.0; total], m: vec![0.0; total], v: vec![0.0; total], t: 0 };
        let u = |rng: &mut Rng, s: f32| (rng.f32() * 2.0 - 1.0) * s;
        net.p[0] = 0.5;
        let (ov, ow1, ow2) = (net.ov(), net.ow1(), net.ow2());
        for i in 0..n * k {
            net.p[ov + i] = u(rng, 0.05);
        }
        for i in 0..h * k {
            net.p[ow1 + i] = u(rng, 1.0 / (k as f32).sqrt());
        }
        for i in 0..h {
            net.p[ow2 + i] = u(rng, 0.05);
        }
        net
    }

    /// Forward pass; fills s (pooled embedding, k) and a (pre-activations, h).
    fn forward(&self, x: &[(u16, f32)], s: &mut [f32], a: &mut [f32]) -> f32 {
        let (k, h) = (self.k, self.h);
        let p = &self.p;
        let (ow, ov, ow1, ob1, ow2) = (self.ow(), self.ov(), self.ow1(), self.ob1(), self.ow2());
        let mut y = p[0];
        let mut sq = 0.0;
        s.iter_mut().for_each(|z| *z = 0.0);
        for &(i, xi) in x {
            let i = i as usize;
            y += p[ow + i] * xi;
            let row = &p[ov + i * k..ov + i * k + k];
            for f in 0..k {
                s[f] += row[f] * xi;
                sq += row[f] * row[f] * xi * xi;
            }
        }
        let fm: f32 = s.iter().map(|z| z * z).sum();
        y += 0.5 * (fm - sq);
        for j in 0..h {
            let row = &p[ow1 + j * k..ow1 + j * k + k];
            let mut z = p[ob1 + j];
            for f in 0..k {
                z += row[f] * s[f];
            }
            a[j] = z;
            y += p[ow2 + j] * z.max(0.0);
        }
        y + p[self.ob2()]
    }

    #[inline]
    fn adam(&mut self, i: usize, g: f32, lr: f32, c1: f32, c2: f32) {
        self.m[i] = B1 * self.m[i] + (1.0 - B1) * g;
        self.v[i] = B2 * self.v[i] + (1.0 - B2) * g * g;
        self.p[i] -= lr * (self.m[i] / c1) / ((self.v[i] / c2).sqrt() + EPS);
    }

    fn step(&mut self, x: &[(u16, f32)], target: f32, lr: f32, l2: f32, s: &mut [f32], a: &mut [f32], gs: &mut [f32]) -> f32 {
        let (k, h) = (self.k, self.h);
        let y = self.forward(x, s, a);
        let e = (y - target).clamp(-1.0, 1.0);
        self.t += 1;
        let c1 = 1.0 - B1.powi(self.t);
        let c2 = 1.0 - B2.powi(self.t);
        let (ow, ov, ow1, ob1, ow2, ob2) = (self.ow(), self.ov(), self.ow1(), self.ob1(), self.ow2(), self.ob2());
        // deep part
        gs.iter_mut().for_each(|z| *z = 0.0);
        for j in 0..h {
            let act = a[j].max(0.0);
            let ga = if a[j] > 0.0 { e * self.p[ow2 + j] } else { 0.0 };
            self.adam(ow2 + j, e * act, lr, c1, c2);
            if ga != 0.0 {
                self.adam(ob1 + j, ga, lr, c1, c2);
                for f in 0..k {
                    gs[f] += ga * self.p[ow1 + j * k + f];
                    self.adam(ow1 + j * k + f, ga * s[f], lr, c1, c2);
                }
            }
        }
        self.adam(ob2, e, lr, c1, c2);
        self.adam(0, e, lr, c1, c2);
        // sparse rows
        for &(i, xi) in x {
            let i = i as usize;
            let wi = self.p[ow + i];
            self.adam(ow + i, e * xi + l2 * wi, lr, c1, c2);
            for f in 0..k {
                let idx = ov + i * k + f;
                let v = self.p[idx];
                let g = xi * (e * s[f] + gs[f]) - e * v * xi * xi + l2 * v;
                self.adam(idx, g, lr, c1, c2);
            }
        }
        e * e
    }

    fn emb(&self, i: usize) -> &[f32] {
        let ov = self.ov();
        &self.p[ov + i * self.k..ov + i * self.k + self.k]
    }
}

/// Matchup surrogate: predicts P(deck beats opponent) from both decklists.
/// Input = deck cards (index i) + opponent cards (index n + i); the FM term
/// learns synergies (deck×deck) and counters (deck×opponent). Because it models
/// matchups instead of "score vs the current field", old data stays valid when
/// the field changes, and every simulated candidate gives one sample per opponent.
pub struct Surrogate {
    nets: Vec<Net>,
    rng: Rng,
    pub n_cards: usize,
    /// (features, win rate, games) per matchup observation
    pub data: Vec<(Sparse, f32, f32)>,
    pub window: usize,
    pub k: usize,
    pub h: usize,
    pub lr: f32,
    pub l2: f32,
    pub last_mse: f32,
}

pub fn pair_features(deck: &[u8], opp: &[u8]) -> Sparse {
    let n = deck.len();
    let mut x = featurize(deck);
    x.extend(opp.iter().enumerate().filter(|(_, &c)| c > 0).map(|(i, &c)| ((n + i) as u16, c as f32 / 4.0)));
    x
}

impl Surrogate {
    pub fn new(n_cards: usize, members: usize, seed: u64) -> Surrogate {
        let mut rng = Rng::new(seed);
        let (k, h) = (16, 32);
        let nets = (0..members.max(1)).map(|_| Net::new(2 * n_cards, k, h, &mut rng)).collect();
        Surrogate { nets, rng, n_cards, data: Vec::new(), window: 40_000, k, h, lr: 3e-3, l2: 1e-4, last_mse: f32::NAN }
    }

    pub fn trained(&self) -> bool {
        self.data.len() >= 256
    }

    /// Record one candidate's results against each opponent.
    pub fn add_matchups(&mut self, deck: &[u8], opps: &[Vec<u8>], rates: &[f64], games: u32) {
        if games == 0 {
            return;
        }
        for (o, &r) in opps.iter().zip(rates) {
            self.data.push((pair_features(deck, o), r as f32, games as f32));
        }
        if self.data.len() > self.window {
            let extra = self.data.len() - self.window;
            self.data.drain(..extra);
        }
    }

    /// A few epochs of Adam per member on its own bootstrap resample, drawn in
    /// proportion to how many games each observation is based on.
    pub fn train(&mut self, epochs: usize) {
        if self.data.is_empty() {
            return;
        }
        let n = self.data.len();
        let mut cum = Vec::with_capacity(n);
        let mut acc = 0.0f32;
        for d in &self.data {
            acc += d.2;
            cum.push(acc);
        }
        let mut s = vec![0.0; self.k];
        let mut a = vec![0.0; self.h];
        let mut gs = vec![0.0; self.k];
        let mut mse = 0.0;
        let mut cnt = 0;
        for m in 0..self.nets.len() {
            for _ in 0..epochs {
                for _ in 0..n {
                    let r = self.rng.f32() * acc;
                    let j = cum.partition_point(|&c| c < r).min(n - 1);
                    let (lr, l2) = (self.lr, self.l2);
                    let (x, t) = (&self.data[j].0, self.data[j].1);
                    mse += self.nets[m].step(x, t, lr, l2, &mut s, &mut a, &mut gs);
                    cnt += 1;
                }
            }
        }
        self.last_mse = mse / cnt.max(1) as f32;
    }

    /// Predicted win rate vs each opponent, per ensemble member: [member][opp].
    pub fn predict_rates(&self, deck: &[u8], opps: &[Vec<u8>]) -> Vec<Vec<f64>> {
        let mut s = vec![0.0; self.k];
        let mut a = vec![0.0; self.h];
        let xs: Vec<Sparse> = opps.iter().map(|o| pair_features(deck, o)).collect();
        self.nets.iter().map(|n| xs.iter().map(|x| n.forward(x, &mut s, &mut a).clamp(0.0, 1.0) as f64).collect()).collect()
    }

    /// Predicted field score (mean, std across the ensemble) under any objective.
    pub fn predict_field(&self, deck: &[u8], opps: &[Vec<u8>], score: &dyn Fn(&[f64]) -> f64) -> (f32, f32) {
        let per: Vec<f64> = self.predict_rates(deck, opps).iter().map(|r| score(r)).collect();
        let mean = per.iter().sum::<f64>() / per.len() as f64;
        let var = per.iter().map(|y| (y - mean) * (y - mean)).sum::<f64>() / per.len() as f64;
        (mean as f32, var.sqrt() as f32)
    }

    /// Predicted change in field score from adding one copy of each card to `base`.
    pub fn card_values(&self, base: &[u8], opps: &[Vec<u8>], score: &dyn Fn(&[f64]) -> f64) -> Vec<f32> {
        let (y0, _) = self.predict_field(base, opps, score);
        let mut b = base.to_vec();
        (0..base.len())
            .map(|i| {
                b[i] += 1;
                let v = self.predict_field(&b, opps, score).0 - y0;
                b[i] -= 1;
                v
            })
            .collect()
    }

    /// Learned synergy between two cards in the same deck (FM term, ensemble mean).
    pub fn synergy(&self, a: usize, b: usize) -> f32 {
        let s: f32 = self.nets.iter().map(|n| n.emb(a).iter().zip(n.emb(b)).map(|(x, y)| x * y).sum::<f32>()).sum();
        s / self.nets.len() as f32
    }

    /// How much having card `a` helps against an opponent that plays card `b`.
    pub fn counter(&self, a: usize, b: usize) -> f32 {
        let nb = self.n_cards + b;
        let s: f32 = self.nets.iter().map(|n| n.emb(a).iter().zip(n.emb(nb)).map(|(x, y)| x * y).sum::<f32>()).sum();
        s / self.nets.len() as f32
    }
}

pub fn pearson(a: &[f64], b: &[f64]) -> f64 {
    let n = a.len().min(b.len());
    if n < 3 {
        return f64::NAN;
    }
    let ma = a[..n].iter().sum::<f64>() / n as f64;
    let mb = b[..n].iter().sum::<f64>() / n as f64;
    let (mut sab, mut saa, mut sbb) = (0.0, 0.0, 0.0);
    for i in 0..n {
        sab += (a[i] - ma) * (b[i] - mb);
        saa += (a[i] - ma) * (a[i] - ma);
        sbb += (b[i] - mb) * (b[i] - mb);
    }
    sab / (saa.sqrt() * sbb.sqrt()).max(1e-12)
}

/// Spearman rank correlation (what matters for picking candidates is the ranking).
pub fn spearman(a: &[f64], b: &[f64]) -> f64 {
    let rank = |v: &[f64]| -> Vec<f64> {
        let mut idx: Vec<usize> = (0..v.len()).collect();
        idx.sort_by(|&i, &j| v[i].partial_cmp(&v[j]).unwrap_or(std::cmp::Ordering::Equal));
        let mut r = vec![0.0; v.len()];
        for (k, &i) in idx.iter().enumerate() {
            r[i] = k as f64;
        }
        r
    };
    pearson(&rank(a), &rank(b))
}
