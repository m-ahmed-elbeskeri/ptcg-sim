//! Debug path of `VecEnv.leak_check` (set `PTCG_LEAK_DEBUG=1`): every env records its game (the start
//! position and the actions played), and every observation that changes under `determinize` is reported
//! on stderr with the differing token rows / actions in readable form and the game trace leading there.
//! Off (the default) it costs one cached flag test per decision and changes nothing.

use crate::encode::*;
use ptcg::cards::Pool;
use ptcg::state::*;
use std::sync::OnceLock;

/// `PTCG_LEAK_DEBUG` is set (read once).
pub fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("PTCG_LEAK_DEBUG").is_some_and(|v| !v.is_empty() && v != "0"))
}

/// The game of one env so far: its start position and every action played since.
pub struct Trace {
    pub g0: Game,
    pub acts: Vec<Action>,
}

const KINDS: [&str; 7] = ["PAD", "GAME", "PLAYER", "POKEMON", "CARD", "HIDDEN", "DECKLIST"];
const ZONES: [&str; 17] = [
    "none", "hand", "discard", "active", "bench", "attached", "stadium", "deck", "prizes", "deck_top_known", "deck_bottom_known",
    "looking_at", "in_flight", "pending", "held", "hand_known", "decklist",
];

fn name(pool: &Pool, c1: i32) -> String {
    if c1 <= 0 || c1 as usize > pool.len() {
        format!("#{c1}")
    } else {
        pool.label((c1 - 1) as u16)
    }
}

fn tok(pool: &Pool, ti: &[i32], tf: &[f32], r: usize) -> String {
    let i = &ti[r * NI..(r + 1) * NI];
    let f = &tf[r * NF..(r + 1) * NF];
    let k = KINDS.get(i[0] as usize).copied().unwrap_or("?");
    let z = ZONES.get(i[2] as usize).copied().unwrap_or("?");
    let nz: Vec<String> = f.iter().enumerate().filter(|(_, &x)| x != 0.0).map(|(j, x)| format!("f{j}={x}")).collect();
    let card = if matches!(i[0], 3 | 4 | 6) { name(pool, i[1]) } else { i[1].to_string() };
    format!("{k} card={card} zone={z} owner(rel)={} ints={:?} floats[{}]", i[3], i, nz.join(" "))
}

fn rows(ti: &[i32]) -> usize {
    ti.chunks(NI).take_while(|r| r[0] != 0).count()
}

fn zone_s(pool: &Pool, cs: &[u16]) -> String {
    cs.iter().map(|&c| pool.label(c)).collect::<Vec<_>>().join(", ")
}

/// A state summary of `g` from `me`'s point of view (true contents, for debugging).
pub fn state(pool: &Pool, g: &Game, me: usize) -> String {
    let mut s = format!("turn {} phase {:?} cur {} actor {} me {}\n  choice {:?}\n", g.turn, g.phase, g.cur, g.actor(), me, g.choice);
    if g.n_hold > 0 {
        s += &format!("  hold [{}]\n", zone_s(pool, &g.hold[..g.n_hold as usize]));
    }
    for q in 0..2 {
        let p = &g.p[q];
        s += &format!(
            "  P{q}: hand [{}]\n      known_hand [{}]\n      deck({}) known_top {} known_bottom {} top5 [{}] bottom3 [{}]\n      prizes [{}] prize_up {:#b} peek n{} lo{} pz_seen {:#b}\n",
            zone_s(pool, p.hand.as_slice()),
            zone_s(pool, p.known_hand.as_slice()),
            p.deck.len(),
            p.known_top,
            p.known_bottom,
            zone_s(pool, &p.deck.as_slice()[p.deck.len().saturating_sub(5)..]),
            zone_s(pool, &p.deck.as_slice()[..p.deck.len().min(3)]),
            zone_s(pool, p.prizes.as_slice()),
            p.prize_up,
            p.peek_n,
            p.peek_lo,
            p.pz_seen,
        );
    }
    s
}

/// One report: what differs between the encodings `a` (true game) and `b` (determinized `gd`).
#[allow(clippy::too_many_arguments)]
pub fn report(
    pool: &Pool,
    env: usize,
    g: &Game,
    gd: &Game,
    me: usize,
    a: (&[i32], &[f32], &[i32], &[f32], &[bool]),
    b: (&[i32], &[f32], &[i32], &[f32], &[bool]),
    legal_a: &[Action],
    legal_b: &[Action],
    trace: Option<&Trace>,
) -> String {
    let mut s = format!("==== LEAK env {env} ====\n{}", state(pool, g, me));
    s += &format!("-- determinized:\n{}", state(pool, gd, me));
    let (na, nb) = (rows(a.0), rows(b.0));
    if na != nb {
        s += &format!("token count {na} vs {nb}\n");
    }
    for r in 0..na.max(nb) {
        let ra = (&a.0[r * NI..(r + 1) * NI], &a.1[r * NF..(r + 1) * NF]);
        let rb = (&b.0[r * NI..(r + 1) * NI], &b.1[r * NF..(r + 1) * NF]);
        if ra.0 != rb.0 || ra.1.iter().zip(rb.1).any(|(x, y)| x.to_bits() != y.to_bits()) {
            s += &format!("  tok {r}: true {}\n         det  {}\n", tok(pool, a.0, a.1, r), tok(pool, b.0, b.1, r));
        }
    }
    let am = a.4.len();
    let diff_acts = (0..am).any(|k| a.4[k] != b.4[k] || a.2[k * NAI..(k + 1) * NAI] != b.2[k * NAI..(k + 1) * NAI] || a.3[k * NAF..(k + 1) * NAF] != b.3[k * NAF..(k + 1) * NAF]);
    if diff_acts || legal_a != legal_b {
        s += "  actions differ:\n";
        for k in 0..legal_a.len().max(legal_b.len()) {
            let da = legal_a.get(k).map_or("-".to_string(), |&x| g.describe(pool, x));
            let db = legal_b.get(k).map_or("-".to_string(), |&x| gd.describe(pool, x));
            let ia = if k < am { format!("{:?}", &a.2[k * NAI..(k + 1) * NAI]) } else { String::new() };
            let ib = if k < am { format!("{:?}", &b.2[k * NAI..(k + 1) * NAI]) } else { String::new() };
            let m = if da != db || ia != ib { "*" } else { " " };
            s += &format!("   {m}{k}: {da} {ia} | {db} {ib}\n");
        }
    }
    if let Some(t) = trace {
        s += "-- trace:\n";
        let mut h = t.g0;
        for (i, &x) in t.acts.iter().enumerate() {
            s += &format!("  {i:4} t{} P{}: {}\n", h.turn, h.actor(), h.describe(pool, x));
            h.step(pool, x);
        }
    }
    s
}
