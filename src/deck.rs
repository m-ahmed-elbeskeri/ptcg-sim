//! Decks: legality, random generation, mutation, crossover, text I/O.
//! A deck is a Vec of 60 card ids; internally we work on per-card counts.

use crate::cards::*;
use crate::rng::Rng;

pub type Deck = Vec<u16>;
pub const DECK_SIZE: usize = 60;
pub const MAX_COPIES: u8 = 4;

pub fn counts(pool: &Pool, d: &[u16]) -> Vec<u8> {
    let mut c = vec![0u8; pool.len()];
    for &x in d {
        c[x as usize] = c[x as usize].saturating_add(1);
    }
    c
}

pub fn from_counts(c: &[u8]) -> Deck {
    let mut d = Vec::with_capacity(DECK_SIZE);
    for (i, &n) in c.iter().enumerate() {
        for _ in 0..n {
            d.push(i as u16);
        }
    }
    d
}

/// Official deck rules: 60 cards, max 4 per name (except basic Energy),
/// at least 1 Basic Pokémon, max 1 ACE SPEC. (Evolutions without their
/// pre-evolution are legal; generated decks avoid them in `repair`.)
pub fn validate(pool: &Pool, d: &[u16]) -> Result<(), String> {
    if d.len() != DECK_SIZE {
        return Err(format!("deck has {} cards, needs {DECK_SIZE}", d.len()));
    }
    let c = counts(pool, d);
    let by_name = name_counts(pool, &c);
    for (i, &n) in c.iter().enumerate() {
        let cd = &pool.cards[i];
        let total = by_name[cd.name_id as usize];
        if n > 0 && total > MAX_COPIES as u32 && !cd.basic_energy {
            return Err(format!("{} x{total} across all versions (max {MAX_COPIES})", cd.name));
        }
    }
    if !d.iter().any(|&x| pool.is_basic(x)) {
        return Err("no Basic Pokémon".into());
    }
    let ace = d.iter().filter(|&&x| pool.card(x).has(tag::ACE_SPEC)).count();
    if ace > 1 {
        return Err(format!("{ace} ACE SPEC cards (max 1)"));
    }
    Ok(())
}

/// Copies per name_id (all versions of a name share the 4-copy limit).
pub fn name_counts(pool: &Pool, c: &[u8]) -> Vec<u32> {
    let mut n = vec![0u32; pool.len()];
    for (i, &k) in c.iter().enumerate() {
        n[pool.cards[i].name_id as usize] += k as u32;
    }
    n
}

/// The energy types this deck's attacks want, weighted by copies.
fn type_needs(pool: &Pool, c: &[u8]) -> [u32; N_TYPES] {
    let mut need = [0u32; N_TYPES];
    for (i, &n) in c.iter().enumerate() {
        if n == 0 {
            continue;
        }
        let d = &pool.cards[i];
        for a in &d.attacks {
            for t in 0..COLORLESS {
                need[t] += a.cost[t] as u32 * n as u32;
            }
        }
    }
    need
}

fn basic_energy_for(pool: &Pool, t: usize) -> Option<u16> {
    pool.cards.iter().find(|d| d.basic_energy && d.provides[t] > 0).map(|d| d.id)
}

fn pick_energy(pool: &Pool, c: &[u8], rng: &mut Rng) -> u16 {
    let need = type_needs(pool, c);
    let total: u32 = need.iter().sum();
    if total > 0 {
        let mut r = rng.below(total);
        for t in 0..COLORLESS {
            if r < need[t] {
                if let Some(e) = basic_energy_for(pool, t) {
                    return e;
                }
            }
            r = r.saturating_sub(need[t]);
        }
    }
    let basics: Vec<u16> = pool.cards.iter().filter(|d| d.basic_energy).map(|d| d.id).collect();
    basics[rng.below(basics.len() as u32) as usize]
}

/// Make any count vector into a legal 60-card deck.
pub fn repair(pool: &Pool, c: &mut Vec<u8>, rng: &mut Rng) {
    for _round in 0..20 {
        // copy limit by name: trim versions until each name has <= 4 copies in total
        let mut by_name = name_counts(pool, c);
        for i in 0..c.len() {
            let nid = pool.cards[i].name_id as usize;
            while !pool.cards[i].basic_energy && c[i] > 0 && by_name[nid] > MAX_COPIES as u32 {
                c[i] -= 1;
                by_name[nid] -= 1;
            }
        }
        // at most one ACE SPEC card in the deck
        let mut ace = 0;
        for i in 0..c.len() {
            if pool.cards[i].has(tag::ACE_SPEC) {
                let keep = 1u8.saturating_sub(ace).min(c[i]);
                ace += keep;
                c[i] = keep;
            }
        }
        // NOTE: evolutions without their pre-evolution are kept on purpose: they are
        // legal and some decks use them (e.g. via abilities); the search decides.
        if !(0..c.len()).any(|i| c[i] > 0 && pool.cards[i].is_basic()) {
            let basics: Vec<u16> = pool.cards.iter().filter(|d| d.is_basic()).map(|d| d.id).collect();
            let b = basics[rng.below(basics.len() as u32) as usize];
            c[b as usize] = 4;
        }
        let total: usize = c.iter().map(|&n| n as usize).sum();
        if total == DECK_SIZE {
            return;
        }
        if total > DECK_SIZE {
            let mut extra = total - DECK_SIZE;
            while extra > 0 {
                // remove a random copy, weighted by count
                let tot: u32 = c.iter().map(|&n| n as u32).sum();
                let mut r = rng.below(tot);
                for i in 0..c.len() {
                    if r < c[i] as u32 {
                        c[i] -= 1;
                        break;
                    }
                    r -= c[i] as u32;
                }
                extra -= 1;
            }
        } else {
            let mut short = DECK_SIZE - total;
            while short > 0 {
                if rng.below(10) < 6 {
                    let e = pick_energy(pool, c, rng);
                    c[e as usize] += 1;
                } else {
                    let tr: Vec<usize> = (0..c.len()).filter(|&i| c[i] > 0 && c[i] < MAX_COPIES && pool.cards[i].is_trainer()).collect();
                    if tr.is_empty() {
                        let e = pick_energy(pool, c, rng);
                        c[e as usize] += 1;
                    } else {
                        c[tr[rng.below(tr.len() as u32) as usize]] += 1;
                    }
                }
                short -= 1;
            }
        }
    }
}

fn line_of(pool: &Pool, basic: u16, rng: &mut Rng) -> Vec<u16> {
    let mut line = vec![basic];
    let mut cur = pool.card(basic).name_id;
    loop {
        let next: Vec<u16> = pool.cards.iter().filter(|d| d.is_pokemon() && d.from == cur && d.searchable()).map(|d| d.id).collect();
        if next.is_empty() {
            break;
        }
        let n = next[rng.below(next.len() as u32) as usize];
        line.push(n);
        cur = pool.card(n).name_id;
    }
    line
}

/// Add an evolution line (basic + its evolutions) with sensible counts.
fn add_line(pool: &Pool, c: &mut [u8], basic: u16, rng: &mut Rng) {
    let line = line_of(pool, basic, rng);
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

pub fn random_deck(pool: &Pool, rng: &mut Rng) -> Deck {
    let mut c = vec![0u8; pool.len()];
    let types: Vec<EType> = {
        let mut ts: Vec<EType> = ALL_TYPES.iter().copied().filter(|&t| pool.cards.iter().any(|d| d.is_basic() && d.ptype == t)).collect();
        rng.shuffle(&mut ts);
        ts.truncate(if rng.coin() { 1 } else { 2 });
        ts
    };
    let basics: Vec<u16> = pool
        .cards
        .iter()
        .filter(|d| d.is_basic() && d.searchable() && (types.contains(&d.ptype) || d.ptype == EType::Colorless))
        .map(|d| d.id)
        .collect();
    let lines = 2 + rng.below(3);
    for _ in 0..lines {
        if basics.is_empty() {
            break;
        }
        let b = basics[rng.below(basics.len() as u32) as usize];
        add_line(pool, &mut c, b, rng);
    }
    let trainers: Vec<u16> = pool.cards.iter().filter(|d| d.is_trainer() && d.searchable()).map(|d| d.id).collect();
    let target_tr = 22 + rng.below(12) as usize;
    let mut tr = 0;
    let mut guard = 0;
    while tr < target_tr && !trainers.is_empty() && guard < 500 {
        guard += 1;
        let t = trainers[rng.below(trainers.len() as u32) as usize];
        let add = (1 + rng.below(4) as u8).min(MAX_COPIES - c[t as usize]);
        c[t as usize] += add;
        tr += add as usize;
    }
    repair(pool, &mut c, rng);
    from_counts(&c)
}

fn random_card(pool: &Pool, c: &[u8], rng: &mut Rng) -> u16 {
    let r = rng.below(100);
    let present: Vec<u16> = (0..c.len()).filter(|&i| c[i] > 0).map(|i| i as u16).collect();
    if r < 35 && !present.is_empty() {
        return present[rng.below(present.len() as u32) as usize];
    }
    if r < 70 {
        let t: Vec<u16> = pool.cards.iter().filter(|d| d.is_trainer() && d.searchable()).map(|d| d.id).collect();
        return t[rng.below(t.len() as u32) as usize];
    }
    if r < 85 {
        return pick_energy(pool, c, rng);
    }
    loop {
        let c = rng.below(pool.len() as u32) as u16;
        if pool.card(c).searchable() {
            return c;
        }
    }
}

/// Pick an index from `cands` with probability proportional to exp(score / temp).
fn soft_pick(cands: &[usize], score: impl Fn(usize) -> f32, temp: f32, rng: &mut Rng) -> usize {
    let s: Vec<f32> = cands.iter().map(|&i| score(i) / temp).collect();
    let m = s.iter().cloned().fold(f32::MIN, f32::max);
    let w: Vec<f32> = s.iter().map(|x| (x - m).exp()).collect();
    let tot: f32 = w.iter().sum();
    let mut r = rng.f32() * tot;
    for (k, &x) in w.iter().enumerate() {
        if r < x {
            return cands[k];
        }
        r -= x;
    }
    cands[cands.len() - 1]
}

/// Value per card copy (e.g. surrogate model weights) used to steer mutations:
/// good cards are added more often, bad cards are cut more often.
pub struct Bias<'a> {
    pub value: &'a [f32],
    pub temp: f32,
}

fn add_card(pool: &Pool, c: &[u8], rng: &mut Rng, bias: Option<&Bias>) -> u16 {
    if let Some(b) = bias {
        if rng.coin() {
            let cands: Vec<usize> = (0..c.len()).filter(|&i| (c[i] < MAX_COPIES || pool.cards[i].basic_energy) && pool.cards[i].searchable()).collect();
            return soft_pick(&cands, |i| b.value[i], b.temp, rng) as u16;
        }
    }
    random_card(pool, c, rng)
}

fn cut_card(c: &[u8], rng: &mut Rng, bias: Option<&Bias>) -> usize {
    let present: Vec<usize> = (0..c.len()).filter(|&i| c[i] > 0).collect();
    match bias {
        Some(b) if rng.coin() => soft_pick(&present, |i| -b.value[i], b.temp, rng),
        _ => present[rng.below(present.len() as u32) as usize],
    }
}

pub fn mutate(pool: &Pool, d: &[u16], rng: &mut Rng) -> Deck {
    mutate_with(pool, d, rng, None)
}

pub fn mutate_with(pool: &Pool, d: &[u16], rng: &mut Rng, bias: Option<&Bias>) -> Deck {
    let mut c = counts(pool, d);
    let ops = 1 + rng.below(3);
    for _ in 0..ops {
        match rng.below(8) {
            0..=2 => {
                // swap 1-3 cards
                for _ in 0..1 + rng.below(3) {
                    let i = cut_card(&c, rng, bias);
                    c[i] -= 1;
                    let j = add_card(pool, &c, rng, bias) as usize;
                    c[j] = c[j].saturating_add(1);
                }
            }
            3 => {
                let j = add_card(pool, &c, rng, bias) as usize;
                c[j] = c[j].saturating_add(1);
            }
            4 => {
                let basics: Vec<u16> = pool.cards.iter().filter(|d| d.is_basic() && d.searchable()).map(|d| d.id).collect();
                let b = basics[rng.below(basics.len() as u32) as usize];
                add_line(pool, &mut c, b, rng);
            }
            5 => {
                let present: Vec<usize> = (0..c.len()).filter(|&i| c[i] > 0 && !pool.cards[i].basic_energy).collect();
                if !present.is_empty() {
                    c[present[rng.below(present.len() as u32) as usize]] = 0;
                }
            }
            6 => {
                // move energy <-> trainers
                let e: Vec<usize> = (0..c.len()).filter(|&i| c[i] > 0 && pool.cards[i].kind == Kind::Energy).collect();
                if !e.is_empty() && rng.coin() {
                    c[e[rng.below(e.len() as u32) as usize]] -= 1;
                } else {
                    let x = pick_energy(pool, &c, rng) as usize;
                    c[x] += 1;
                }
            }
            _ => {
                // change copies of one existing card by +-1
                let present: Vec<usize> = (0..c.len()).filter(|&i| c[i] > 0).collect();
                let i = present[rng.below(present.len() as u32) as usize];
                if rng.coin() {
                    c[i] = c[i].saturating_add(1);
                } else {
                    c[i] -= 1;
                }
            }
        }
    }
    repair(pool, &mut c, rng);
    from_counts(&c)
}

pub fn crossover(pool: &Pool, a: &[u16], b: &[u16], rng: &mut Rng) -> Deck {
    let ca = counts(pool, a);
    let cb = counts(pool, b);
    let mut c: Vec<u8> = (0..ca.len()).map(|i| if rng.coin() { ca[i] } else { cb[i] }).collect();
    repair(pool, &mut c, rng);
    from_counts(&c)
}

pub fn to_text(pool: &Pool, d: &[u16]) -> String {
    let c = counts(pool, d);
    let mut s = String::new();
    for (title, f) in [
        ("Pokemon", (|d: &CardDef| d.is_pokemon()) as fn(&CardDef) -> bool),
        ("Trainer", |d: &CardDef| d.is_trainer()),
        ("Energy", |d: &CardDef| d.kind == Kind::Energy),
    ] {
        let n: u32 = (0..c.len()).filter(|&i| f(&pool.cards[i])).map(|i| c[i] as u32).sum();
        s += &format!("# {title} ({n})\n");
        for i in 0..c.len() {
            if c[i] > 0 && f(&pool.cards[i]) {
                s += &format!("{} {}\n", c[i], pool.label(i as u16));
            }
        }
    }
    s
}

pub fn from_text(pool: &Pool, text: &str) -> Result<Deck, String> {
    let mut d = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (n, name) = line.split_once(' ').ok_or_else(|| format!("bad line: {line}"))?;
        let n: usize = n.parse().map_err(|_| format!("bad count: {line}"))?;
        let name = name.trim();
        // "Pikachu ex [sv8-57]" picks one version of an ambiguous name
        let key = match (name.find('['), name.ends_with(']')) {
            (Some(i), true) => &name[i + 1..name.len() - 1],
            _ => name,
        };
        let id = pool.id(key).ok_or_else(|| {
            if pool.ambiguous.contains(name) {
                format!("{name} has several versions; write it as \"{name} [id]\"")
            } else {
                format!("unknown card: {name}")
            }
        })?;
        for _ in 0..n {
            d.push(id);
        }
    }
    d.sort_unstable(); // canonical order so equal decks compare equal
    validate(pool, &d)?;
    Ok(d)
}

pub fn load(pool: &Pool, path: &str) -> Result<Deck, String> {
    let t = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    from_text(pool, &t).map_err(|e| format!("{path}: {e}"))
}

/// Load every *.txt deck in a directory (sorted by name).
pub fn load_dir(pool: &Pool, dir: &str) -> Result<Vec<(String, Deck)>, String> {
    let mut out = Vec::new();
    let mut paths: Vec<_> = std::fs::read_dir(dir).map_err(|e| format!("{dir}: {e}"))?.filter_map(|e| e.ok()).map(|e| e.path()).collect();
    paths.sort();
    for p in paths {
        if p.extension().map_or(false, |e| e == "txt") {
            let name = p.file_stem().unwrap().to_string_lossy().to_string();
            out.push((name, load(pool, &p.to_string_lossy())?));
        }
    }
    Ok(out)
}

/// Primary energy type of a deck (most-demanded attack type).
pub fn primary_type(pool: &Pool, d: &[u16]) -> usize {
    let need = type_needs(pool, &counts(pool, d));
    (0..COLORLESS).max_by_key(|&t| need[t]).filter(|&t| need[t] > 0).unwrap_or(COLORLESS)
}
