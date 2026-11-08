//! Observation and action token encoders. Everything here is written against the
//! engine's public types; sizes that depend on the engine (number of Pokémon slots,
//! energy types, …) are read from the crate, so engine changes only move array sizes.
//!
//! The observation is strictly from seat `me`'s point of view: it reads only what
//! that seat can see (own hand, everything in play / discard / stadium, cards the
//! seat is currently looking at, cards of the opponent's hand it has seen) and
//! counts for the rest. `VecEnv.leak_check` verifies this empirically: the
//! encoding must not change when the hidden cards are re-dealt (`Game::determinize`).

use ptcg::cards::{tag, Kind, Pool, Src, Target, N_TYPES};
use ptcg::state::*;

// Pokémon slots per player (Active + Bench): `ptcg::state::N_SLOTS` (R5 P1, F57a), via `ptcg::state::*`.

// ---- observation token layout -------------------------------------------------
/// int fields per observation token
pub const NI: usize = 8;
/// float fields per observation token
pub const NF: usize = 48;

/// token kinds (int field 0)
pub mod kind {
    pub const PAD: i32 = 0;
    pub const GAME: i32 = 1;
    pub const PLAYER: i32 = 2;
    pub const POKEMON: i32 = 3;
    pub const CARD: i32 = 4;
    pub const HIDDEN: i32 = 5;
    pub const DECKLIST: i32 = 6;
}

/// zones (int field 2)
pub mod zone {
    pub const NONE: i32 = 0;
    pub const HAND: i32 = 1;
    pub const DISCARD: i32 = 2;
    pub const ACTIVE: i32 = 3;
    pub const BENCH: i32 = 4;
    pub const ATTACHED: i32 = 5;
    pub const STADIUM: i32 = 6;
    pub const DECK: i32 = 7;
    pub const PRIZES: i32 = 8;
    pub const DECK_TOP_KNOWN: i32 = 9;
    pub const DECK_BOTTOM_KNOWN: i32 = 10;
    pub const LOOKING_AT: i32 = 11;
    pub const IN_FLIGHT: i32 = 12;
    pub const PENDING: i32 = 13;
    pub const HELD: i32 = 14;
    pub const HAND_KNOWN: i32 = 15;
    pub const DECKLIST: i32 = 16;
}

/// max attacks per Pokémon given an "energy missing" feature
pub const MAX_ATK_F: usize = 4;

// POKEMON float offsets
const PK_E: usize = 3; // ecount by type: PK_E .. PK_E+N_TYPES
const PK_R: usize = PK_E + N_TYPES; // rest
const _: () = assert!(PK_R + 35 <= NF, "NF too small for N_TYPES");

// ---- action token layout ------------------------------------------------------
/// int fields per action token
pub const NAI: usize = 10;
/// float fields per action token
pub const NAF: usize = 4;

/// action verbs (action int field 0)
pub fn verb(a: &Action) -> i32 {
    #[allow(unreachable_patterns)]
    match a {
        Action::SetupActive(_) => 1,
        Action::SetupBench(_) => 2,
        Action::SetupDone => 3,
        Action::PlayBasic(_) => 4,
        Action::Evolve(..) => 5,
        Action::Attach(..) => 6,
        Action::Trainer(..) => 7,
        Action::Ability(_) => 8,
        Action::Retreat(_) => 9,
        Action::Attack(_) => 10,
        Action::EndTurn => 11,
        Action::Promote(_) => 12,
        Action::Pick(_) => 13,
        Action::StopPick => 14,
        Action::PickSlot(_) => 15,
        Action::PickOpt(_) => 16,
        Action::StadiumAct => 17,
        _ => 18,
    }
}
pub const VERB_NAMES: [&str; 19] = [
    "pad", "setup_active", "setup_bench", "setup_done", "play_basic", "evolve", "attach", "trainer", "ability", "retreat", "attack",
    "end_turn", "promote", "pick", "stop_pick", "pick_slot", "pick_opt", "stadium_act", "other",
];

#[inline]
fn c1(c: u16) -> i32 {
    if c == NONE {
        0
    } else {
        c as i32 + 1
    }
}

/// Where each emitted card/Pokémon token sits, for action → token pointers.
#[derive(Clone, Copy)]
pub struct Ent {
    pub zone: i32,
    pub owner: u8,
    pub slot: u8,
    pub card: u16,
    pub tok: u16,
}

/// Aggregate `cs` into distinct ids in first-appearance order (at most 64 distinct ids: later new ids are
/// ignored), counting copies in `cnt` (indexed by card id, all zero on entry; the caller zeroes the
/// returned ids' counters when done). Returns the number of distinct ids written to `ids`.
/// Every id of `cs` must be `< cnt.len()` (see `fits`).
#[inline]
fn agg(cnt: &mut [u16], ids: &mut [u16; 64], mut n: usize, cs: &[u16]) -> usize {
    for &c in cs {
        let x = &mut cnt[c as usize];
        if *x == 0 {
            if n == 64 {
                continue;
            }
            ids[n] = c;
            n += 1;
        }
        *x += 1;
    }
    n
}

/// All ids of `cs` index the count table (always true for zones of pool cards).
#[inline]
fn fits(cnt: &[u16], cs: &[u16]) -> bool {
    cs.iter().all(|&c| (c as usize) < cnt.len())
}

/// `agg` without the table (linear search; any ids): copies per id in `cnts`.
fn agg_slow(ids: &mut [u16; 64], cnts: &mut [u16; 64], mut n: usize, cs: &[u16]) -> usize {
    'outer: for &c in cs {
        for i in 0..n {
            if ids[i] == c {
                cnts[i] += 1;
                continue 'outer;
            }
        }
        if n < 64 {
            ids[n] = c;
            cnts[n] = 1;
            n += 1;
        }
    }
    n
}

pub struct Writer<'a> {
    pub ti: &'a mut [i32],
    pub tf: &'a mut [f32],
    pub n: usize,
    pub max: usize,
    /// tokens that did not fit
    pub dropped: usize,
    pub ents: &'a mut Vec<Ent>,
    /// card-count scratch table, one counter per pool card id (all zero; left zeroed)
    pub cnt: &'a mut [u16],
    /// `ents[hand.0..hand.1]` are the HAND tokens (filled by `encode_obs`)
    pub hand: (usize, usize),
    /// Pokémon token per (owner * N_SLOTS + slot), -1 none (filled by `encode_obs`)
    pub poke: [i32; 2 * N_SLOTS],
}
impl<'a> Writer<'a> {
    /// Start a token; None if full.
    #[inline]
    fn tok(&mut self, ints: [i32; NI]) -> Option<usize> {
        if self.n >= self.max {
            self.dropped += 1;
            return None;
        }
        let k = self.n;
        self.ti[k * NI..(k + 1) * NI].copy_from_slice(&ints);
        self.n += 1;
        Some(k)
    }
    #[inline]
    fn f(&mut self, k: usize) -> &mut [f32] {
        &mut self.tf[k * NF..(k + 1) * NF]
    }
    /// One aggregated CARD token per distinct card of `cs` (first-appearance order, at most 64).
    fn cards(&mut self, z: i32, owner: u8, slot: u8, cs: &[u16]) {
        let s1 = if z == zone::ATTACHED { slot as i32 + 1 } else { 0 };
        if cs.len() == 1 {
            self.card_tok(z, owner, slot, s1, cs[0], 1);
            return;
        }
        let mut ids = [0u16; 64];
        if fits(self.cnt, cs) {
            let n = agg(self.cnt, &mut ids, 0, cs);
            for &c in &ids[..n] {
                let cnt = std::mem::take(&mut self.cnt[c as usize]);
                self.card_tok(z, owner, slot, s1, c, cnt);
            }
        } else {
            let mut cnts = [0u16; 64];
            let n = agg_slow(&mut ids, &mut cnts, 0, cs);
            for i in 0..n {
                self.card_tok(z, owner, slot, s1, ids[i], cnts[i]);
            }
        }
    }
    #[inline]
    fn card_tok(&mut self, z: i32, owner: u8, slot: u8, s1: i32, c: u16, cnt: u16) {
        if let Some(k) = self.tok([kind::CARD, c as i32 + 1, z, owner as i32, s1, 0, 0, 0]) {
            self.f(k)[0] = cnt as f32 / 4.0;
            self.ents.push(Ent { zone: z, owner, slot, card: c, tok: k as u16 });
        }
    }
    fn hidden(&mut self, z: i32, owner: u8, n: usize) {
        if let Some(k) = self.tok([kind::HIDDEN, 0, z, owner as i32, 0, 0, 0, 0]) {
            self.f(k)[0] = n as f32 / 10.0;
        }
    }
}

#[inline]
fn b(x: bool) -> f32 {
    x as u8 as f32
}

/// Encode seat `me`'s observation into `w` (the buffers must be zeroed by the caller).
/// `decklist`: me's own list as (card, copies).
pub fn encode_obs(pool: &Pool, g: &Game, me: usize, decklist: &[(u16, u8)], w: &mut Writer) {
    let op = 1 - me;
    let turn = g.turn;
    let choosing = g.phase == Phase::Choose(me as u8);
    let ch = &g.choice;
    w.ents.clear();
    w.poke = [-1; 2 * N_SLOTS];

    // ---- game token
    {
        let phase = match g.phase {
            Phase::Setup(_) => 1,
            Phase::Main => 2,
            Phase::Promote(_) => 3,
            Phase::Choose(_) => 4,
            Phase::Over => 5,
        };
        let ints = if choosing {
            [kind::GAME, c1(ch.eff.card), phase, ch.kind as i32 + 1, ch.purpose as i32 + 1, ch.zone as i32 + 1, ch.dest as i32 + 1, if g.atk.active { c1(g.atk.card) } else { 0 }]
        } else {
            [kind::GAME, 0, phase, 0, 0, 0, 0, if g.atk.active { c1(g.atk.card) } else { 0 }]
        };
        if let Some(k) = w.tok(ints) {
            let f = w.f(k);
            f[0] = turn as f32 / 50.0;
            f[1] = b(g.first as usize == me);
            f[2] = b(g.cur as usize == me);
            if choosing {
                f[3] = ch.step as f32 / 4.0;
                f[4] = ch.left as f32 / 10.0;
                f[5] = ch.min as f32 / 10.0;
                f[6] = ch.picked as f32 / 10.0;
                f[7] = b(ch.sides & 1 != 0);
                f[8] = b(ch.sides & 2 != 0);
                f[9] = ch.lo as f32 / 10.0;
                f[10] = ch.n_opts as f32 / 10.0;
                f[11] = ch.look as f32 / 10.0;
                f[12] = (ch.ctx_slot as f32 + 1.0) / N_SLOTS as f32;
                f[13] = b(ch.who as usize == me);
                f[20] = ch.aux as f32 / 10.0;
                f[21] = b(ch.pending != NONE);
            }
            f[14] = b(g.attack_only);
            f[15] = b(g.atk.active);
            f[16] = b(g.stadium != NONE);
            f[17] = b(g.stadium != NONE && g.stadium_owner as usize == me);
            f[18] = if choosing { g.n_hold as f32 / 8.0 } else { 0.0 };
            f[19] = (g.max_turns.saturating_sub(turn)) as f32 / g.max_turns.max(1) as f32;
        }
    }

    // ---- player tokens (me, opponent)
    for (rel, q) in [(0u8, me), (1u8, op)] {
        let pl = &g.p[q];
        if let Some(k) = w.tok([kind::PLAYER, if pl.supporter { c1(pl.supporter_card) } else { 0 }, 0, rel as i32, 0, c1(pl.last_atk_card), 0, 0]) {
            let f = w.f(k);
            f[0] = pl.prizes.len() as f32 / 6.0;
            f[1] = pl.hand.len() as f32 / 10.0;
            f[2] = pl.deck.len() as f32 / 30.0;
            f[3] = pl.discard.len() as f32 / 30.0;
            f[4] = pl.n as f32 / N_SLOTS as f32;
            f[5] = b(pl.attached);
            f[6] = b(pl.supporter);
            f[7] = b(pl.retreated);
            f[8] = b(pl.stadium_played);
            f[9] = b(pl.ko_last_turn);
            f[10] = b(pl.item_lock_turn == turn);
            f[11] = b(pl.evolve_lock_turn == turn);
            f[12] = b(pl.stadium_lock_turn == turn);
            f[13] = b(pl.need_active);
            f[14] = b(g.first as usize == q);
            f[15] = b(g.cur as usize == q);
            for i in 0..5 {
                f[16 + i] = b(pl.status & (1 << i) != 0);
            }
            f[21] = pl.known_top as f32 / 10.0;
            f[22] = pl.known_bottom as f32 / 10.0;
            f[23] = pl.attacks_done as f32;
            f[24] = b(pl.stadium_used);
            f[25] = b(g.stadium != NONE && g.stadium_owner as usize == q);
            f[26] = g.mull_pend[q] as f32 / 6.0;
            f[27] = pl.prize_bonus as f32;
            f[28] = b(pl.ko_flag);
            f[29] = b(pl.legacy_used);
        }
    }

    // ---- Pokémon in play
    for (rel, q) in [(0u8, me), (1u8, op)] {
        let pl = &g.p[q];
        for s in 0..pl.n as usize {
            let sl = &pl.slots[s];
            let active = s == 0 && !pl.need_active;
            let d = sl.depth as usize;
            let under1 = if d >= 2 { c1(sl.stack[d - 2]) } else { 0 };
            let under2 = if d >= 3 { c1(sl.stack[d - 3]) } else { 0 };
            let top = sl.top();
            let z = if active { zone::ACTIVE } else { zone::BENCH };
            let Some(k) = w.tok([kind::POKEMON, top as i32 + 1, z, rel as i32, s as i32 + 1, c1(sl.tool), under1, under2]) else { continue };
            w.ents.push(Ent { zone: z, owner: rel, slot: s as u8, card: top, tok: k as u16 });
            w.poke[rel as usize * N_SLOTS + s] = k as i32;
            let cd = pool.card(top);
            let hp = g.hp(pool, q, s);
            let rc = g.retreat_cost_of(pool, q, sl);
            let mut miss = [-1.0f32; MAX_ATK_F];
            for (i, m) in miss.iter_mut().enumerate().take(cd.attacks.len().min(MAX_ATK_F)) {
                *m = g.attack_missing(pool, q, s, i) as f32 / 4.0;
            }
            let f = w.f(k);
            f[0] = sl.damage as f32 / 100.0;
            f[1] = hp as f32 / 100.0;
            f[2] = hp.saturating_sub(sl.damage) as f32 / 100.0;
            for t in 0..N_TYPES {
                f[PK_E + t] = sl.ecount[t] as f32 / 4.0;
            }
            let r = PK_R;
            f[r] = sl.eany as f32 / 4.0;
            f[r + 1] = sl.etotal as f32 / 4.0;
            f[r + 2] = sl.n_energy as f32 / 4.0;
            f[r + 3] = cd.stage as f32 / 2.0;
            f[r + 4] = sl.depth as f32 / 3.0;
            if active {
                for i in 0..5 {
                    f[r + 5 + i] = b(pl.status & (1 << i) != 0);
                }
            }
            f[r + 10] = b(sl.entered == turn);
            f[r + 11] = (turn.saturating_sub(sl.entered)).min(10) as f32 / 10.0;
            f[r + 12] = b(sl.ability_turn == turn && turn != 0);
            f[r + 13] = b(sl.no_attack_turn >= turn && sl.no_attack_turn != 0);
            f[r + 14] = b(sl.no_retreat_turn >= turn && sl.no_retreat_turn != 0);
            f[r + 15] = b(sl.shield_turn >= turn && sl.shield_turn != 0);
            f[r + 16] = b(sl.reduce_turn >= turn && sl.reduce_turn != 0);
            f[r + 17] = b(sl.weaken_turn >= turn && sl.weaken_turn != 0);
            f[r + 18] = rc as f32 / 4.0;
            f[r + 19] = cd.prizes as f32 / 3.0;
            f[r + 20] = b(active);
            for i in 0..MAX_ATK_F {
                f[r + 21 + i] = miss[i];
            }
            f[r + 25] = b(cd.has(tag::EX));
            f[r + 26] = b(cd.has(tag::MEGA));
            f[r + 27] = b(cd.has(tag::TERA));
            f[r + 28] = b(cd.has(tag::RULE_BOX));
            f[r + 29] = b(sl.healed_turn == turn && turn != 0);
            f[r + 30] = b(sl.atk_lock_turn == turn && sl.atk_lock != 0);
            f[r + 31] = b(sl.up_turn == turn && turn != 0);
            f[r + 32] = b(sl.cost_up_turn >= turn && sl.cost_up_turn != 0);
            f[r + 33] = b(sl.no_weak_turn >= turn && sl.no_weak_turn != 0);
            f[r + 34] = b(sl.retal_turn >= turn && sl.retal_turn != 0);
        }
    }
    // attached energy cards (aggregated per slot)
    for (rel, q) in [(0u8, me), (1u8, op)] {
        let pl = &g.p[q];
        for s in 0..pl.n as usize {
            let sl = &pl.slots[s];
            w.cards(zone::ATTACHED, rel, s as u8, &sl.energy[..sl.n_energy as usize]);
            // ---- FINAL C ---- a second Pokémon Tool (Multi Adapter) is an attached card token too
            if sl.tool2 != NONE {
                w.cards(zone::ATTACHED, rel, s as u8, &[sl.tool2]);
            }
        }
    }
    // stadium, Trainer being played, card waiting for its recipient
    if g.stadium != NONE {
        let rel = (g.stadium_owner as usize != me) as u8;
        w.cards(zone::STADIUM, rel, 0, &[g.stadium]);
    }
    if g.in_flight != NONE {
        w.cards(zone::IN_FLIGHT, (g.cur as usize != me) as u8, 0, &[g.in_flight]);
    }
    if matches!(g.phase, Phase::Choose(_)) && ch.pending != NONE {
        w.cards(zone::PENDING, (ch.who as usize != me) as u8, 0, &[ch.pending]);
    }
    // my hand
    let h0 = w.ents.len();
    w.cards(zone::HAND, 0, 0, g.p[me].hand.as_slice());
    w.hand = (h0, w.ents.len());
    // what my current decision lets me look at (my deck while searching it, a revealed hand, …)
    let mut opp_hand_revealed = false;
    if choosing && ch.kind == ChoiceKind::PickCard {
        let who = ch.who as usize;
        let show = match ch.zone {
            Src::Deck | Src::Top | Src::Bottom | Src::OppDeck | Src::OppTop => true,
            Src::Hand | Src::OppHand => who != me,
            Src::Discard | Src::OppDiscard => false,
        };
        if show {
            if who != me && matches!(ch.zone, Src::Hand | Src::OppHand) {
                opp_hand_revealed = true;
            }
            let (z, lo, hi) = g.choice_region();
            w.cards(zone::LOOKING_AT, (who != me) as u8, 0, &z[lo..hi]);
        }
    }
    // held cards of a resolution in progress (rules of Game::public_cards)
    if matches!(g.phase, Phase::Choose(_)) && g.n_hold > 0 {
        let who = ch.who as usize;
        let seen = ch.zone == Src::Discard || (ch.zone == Src::Hand && g.actor() != who);
        if who == me || seen {
            w.cards(zone::HELD, (who != me) as u8, 0, &g.hold[..g.n_hold as usize]);
        }
    }
    // cards of my deck I know the position of
    {
        let pl = &g.p[me];
        let len = pl.deck.len();
        let kt = (pl.known_top as usize).min(len);
        let kb = (pl.known_bottom as usize).min(len - kt);
        if kt > 0 {
            w.cards(zone::DECK_TOP_KNOWN, 0, 0, &pl.deck.as_slice()[len - kt..]);
        }
        if kb > 0 {
            w.cards(zone::DECK_BOTTOM_KNOWN, 0, 0, &pl.deck.as_slice()[..kb]);
        }
    }
    // opponent's hand cards I have seen (needs Game.track_info)
    let opp_known = if opp_hand_revealed { 0 } else { g.p[op].known_hand.len() };
    if opp_known > 0 {
        w.cards(zone::HAND_KNOWN, 1, 0, g.p[op].known_hand.as_slice());
    }
    // ---- hidden-card counts
    {
        let pl = &g.p[me];
        let known = (pl.known_top as usize + pl.known_bottom as usize).min(pl.deck.len());
        let searching = choosing && ch.kind == ChoiceKind::PickCard && ch.who as usize == me && ch.zone == Src::Deck;
        w.hidden(zone::DECK, 0, if searching { 0 } else { pl.deck.len() - known });
        w.hidden(zone::PRIZES, 0, pl.prizes.len());
        let po = &g.p[op];
        w.hidden(zone::HAND, 1, if opp_hand_revealed { 0 } else { po.hand.len().saturating_sub(opp_known) });
        w.hidden(zone::DECK, 1, po.deck.len());
        w.hidden(zone::PRIZES, 1, po.prizes.len());
    }
    // ---- my decklist: copies total / still in deck or prizes
    {
        let pl = &g.p[me];
        let (deck, prizes) = (pl.deck.as_slice(), pl.prizes.as_slice());
        let mut ids = [0u16; 64];
        let mut cnts = [0u16; 64];
        let table = fits(w.cnt, deck) && fits(w.cnt, prizes);
        let nr = if table {
            let nr = agg(w.cnt, &mut ids, 0, deck);
            agg(w.cnt, &mut ids, nr, prizes)
        } else {
            let nr = agg_slow(&mut ids, &mut cnts, 0, deck);
            agg_slow(&mut ids, &mut cnts, nr, prizes)
        };
        for &(c, n) in decklist {
            let left = if table {
                // an id outside the table is in neither zone
                w.cnt.get(c as usize).copied().unwrap_or(0)
            } else {
                ids[..nr].iter().position(|&x| x == c).map_or(0, |i| cnts[i])
            };
            if let Some(k) = w.tok([kind::DECKLIST, c as i32 + 1, zone::DECKLIST, 0, 0, 0, 0, 0]) {
                let f = w.f(k);
                f[0] = n as f32 / 4.0;
                f[1] = left as f32 / 4.0;
                w.ents.push(Ent { zone: zone::DECKLIST, owner: 0, slot: 0, card: c, tok: k as u16 });
            }
        }
        if table {
            for &c in &ids[..nr] {
                w.cnt[c as usize] = 0;
            }
        }
    }
    // ---- discard piles (last: the first thing truncated)
    w.cards(zone::DISCARD, 0, 0, g.p[me].discard.as_slice());
    w.cards(zone::DISCARD, 1, 0, g.p[op].discard.as_slice());
}

fn find(ents: &[Ent], z: i32, owner: u8, slot: Option<u8>, card: Option<u16>) -> i32 {
    ents.iter()
        .find(|e| e.zone == z && e.owner == owner && slot.map_or(true, |s| e.slot == s) && card.map_or(true, |c| e.card == c))
        .map_or(-1, |e| e.tok as i32)
}

/// Token lookups for action pointers, built by `encode_obs` (same answers as scanning `ents`).
pub struct Look<'a> {
    pub ents: &'a [Ent],
    /// `ents[hand.0..hand.1]`: the HAND tokens (the only HAND entries in `ents`)
    pub hand: (usize, usize),
    /// Pokémon token per owner * N_SLOTS + slot (-1 none)
    pub poke: [i32; 2 * N_SLOTS],
}
impl Look<'_> {
    /// = find(ents, zone::HAND, 0, None, Some(c))
    #[inline]
    fn hand_tok(&self, c: u16) -> i32 {
        self.ents[self.hand.0..self.hand.1].iter().find(|e| e.card == c).map_or(-1, |e| e.tok as i32)
    }
    /// The Pokémon token of (owner, slot), -1 none.
    #[inline]
    fn poke_tok(&self, owner: u8, slot: u8) -> i32 {
        if (slot as usize) < N_SLOTS && owner < 2 {
            self.poke[owner as usize * N_SLOTS + slot as usize]
        } else {
            -1
        }
    }
}

/// Encode legal action `a` for seat `me` (the actor) into one action token.
pub fn encode_action(pool: &Pool, g: &Game, me: usize, a: &Action, lk: &Look, ai: &mut [i32], af: &mut [f32]) {
    let ents = lk.ents;
    let pl = &g.p[me];
    let op = 1 - me;
    let choosing = matches!(g.phase, Phase::Choose(_));
    let ch = &g.choice;
    let hand = |h: u8| -> u16 { if (h as usize) < pl.hand.len() { pl.hand.c[h as usize] } else { NONE } };
    let top = |q: usize, s: u8| -> u16 {
        let p = &g.p[q];
        if (s as usize) < p.n as usize {
            p.slots[s as usize].top()
        } else {
            NONE
        }
    };
    let hand_tok = |c: u16| lk.hand_tok(c);
    let poke_tok = |_: &[Ent], owner: u8, slot: u8| lk.poke_tok(owner, slot);
    // (src card, src tok, tgt side 0/1/2, tgt slot, option index+1)
    let mut src = NONE;
    let mut stok = -1;
    let mut side = 0i32;
    let mut slot: i32 = -1;
    let mut opt = 0i32;
    #[allow(unreachable_patterns)]
    match *a {
        Action::SetupActive(h) | Action::SetupBench(h) | Action::PlayBasic(h) => {
            src = hand(h);
            stok = hand_tok(src);
        }
        Action::Evolve(h, s) | Action::Attach(h, s) => {
            src = hand(h);
            stok = hand_tok(src);
            side = 1;
            slot = s as i32;
        }
        Action::Trainer(h, tm) => {
            src = hand(h);
            stok = hand_tok(src);
            if src != NONE {
                let d = pool.card(src);
                let m = (tm >> 5) as usize;
                let target = if d.modes.is_empty() {
                    d.target
                } else {
                    opt = m as i32 + 1;
                    d.mode_targets.get(m.min(d.modes.len() - 1)).copied().unwrap_or(Target::None)
                };
                #[allow(unreachable_patterns)]
                match target {
                    Target::None => {}
                    Target::OppBench | Target::OppWithEnergy | Target::OppToolOrSpecial => {
                        side = 2;
                        slot = (tm & 31) as i32;
                    }
                    _ => {
                        side = 1;
                        slot = (tm & 31) as i32;
                    }
                }
                if d.kind == Kind::Tool && side == 0 {
                    side = 1;
                    slot = (tm & 31) as i32;
                }
            }
        }
        Action::Ability(s) => {
            src = top(me, s);
            stok = poke_tok(ents, 0, s);
            side = 1;
            slot = s as i32;
        }
        Action::Retreat(bs) => {
            src = top(me, 0);
            stok = poke_tok(ents, 0, 0);
            side = 1;
            slot = bs as i32;
        }
        Action::Attack(i) => {
            src = top(me, 0);
            stok = poke_tok(ents, 0, 0);
            opt = i as i32 + 1;
            if src != NONE {
                if let Some(atk) = pool.card(src).attacks.get(i as usize) {
                    af[1] = atk.damage as f32 / 100.0;
                    af[2] = atk.cost_total as f32 / 4.0;
                }
            }
            if g.p[op].n > 0 && !g.p[op].need_active {
                side = 2;
                slot = 0;
            }
        }
        Action::Promote(s) => {
            side = 1;
            slot = s as i32;
        }
        Action::Pick(c) => {
            src = c;
            if choosing {
                let who = ch.who as usize;
                let rel = (who != me) as u8;
                stok = match ch.kind {
                    ChoiceKind::PickEnergy => {
                        side = 1 + rel as i32;
                        slot = ch.ctx_slot as i32;
                        find(ents, zone::ATTACHED, rel, Some(ch.ctx_slot), Some(c))
                    }
                    _ => match ch.zone {
                        Src::Discard => find(ents, zone::DISCARD, rel, None, Some(c)),
                        Src::Hand | Src::OppHand if who == me => hand_tok(c),
                        _ => find(ents, zone::LOOKING_AT, rel, None, Some(c)),
                    },
                };
            }
        }
        Action::PickSlot(code) => {
            side = 1 + (code >> 4) as i32;
            slot = (code & 15) as i32;
        }
        Action::PickOpt(k) => {
            opt = k as i32 + 1;
            if choosing && ch.kind == ChoiceKind::PickAmount {
                af[0] = (ch.lo as f32 + k as f32) / 10.0;
            } else {
                af[0] = k as f32 / 10.0;
            }
        }
        Action::StadiumAct => {
            src = g.stadium;
            stok = find(ents, zone::STADIUM, (g.stadium_owner as usize != me) as u8, None, None);
        }
        Action::SetupDone | Action::EndTurn | Action::StopPick => af[3] = 1.0,
        _ => {}
    }
    let (tcard, ttok) = if side > 0 && slot >= 0 {
        let q = if side == 1 { me } else { op };
        (top(q, slot as u8), poke_tok(ents, (side - 1) as u8, slot as u8))
    } else {
        (NONE, -1)
    };
    ai[0] = verb(a);
    ai[1] = c1(src);
    ai[2] = side;
    ai[3] = slot + 1;
    ai[4] = c1(tcard);
    ai[5] = opt;
    ai[6] = if choosing { ch.kind as i32 + 1 } else { 0 };
    ai[7] = if choosing { c1(ch.eff.card) } else { 0 };
    ai[8] = stok;
    ai[9] = ttok;
}

// ---- static card table ----------------------------------------------------------
pub const CI: usize = 8;
pub const CF: usize = 24;

/// Per-card static features: ints [kind, stage, ptype+1, weakness+1, resistance+1, retreat, prizes, name_id]
/// (kind: 0 Pokemon 1 Item 2 Supporter 3 Tool 4 Stadium 5 Energy; types: 0 = none, 1.. = EType+1).
pub fn card_row(pool: &Pool, id: u16, ci: &mut [i32], cf: &mut [f32]) {
    let d = pool.card(id);
    let k = match d.kind {
        Kind::Pokemon => 0,
        Kind::Item => 1,
        Kind::Supporter => 2,
        Kind::Tool => 3,
        Kind::Stadium => 4,
        Kind::Energy => 5,
    };
    let pk = d.is_pokemon();
    ci[0] = k;
    ci[1] = d.stage as i32;
    ci[2] = if pk { d.ptype as i32 + 1 } else { 0 };
    ci[3] = d.weakness.map_or(0, |t| t as i32 + 1);
    ci[4] = d.resistance.map_or(0, |t| t as i32 + 1);
    ci[5] = d.retreat as i32;
    ci[6] = d.prizes as i32;
    ci[7] = d.name_id as i32;
    cf[0] = d.hp as f32 / 100.0;
    for i in 0..7 {
        cf[1 + i] = b(d.tags & (1 << i) != 0);
    }
    cf[8] = d.attacks.len() as f32;
    for (i, atk) in d.attacks.iter().take(3).enumerate() {
        cf[9 + 2 * i] = atk.damage as f32 / 100.0;
        cf[10 + 2 * i] = atk.cost_total as f32 / 4.0;
    }
    cf[15] = d.provides_total as f32;
    cf[16] = d.provides_any as f32;
    cf[17] = b(d.basic_energy);
    cf[18] = b(d.ability.is_some());
    cf[19] = d.discard_cost as f32;
    cf[20] = b(!d.searchable());
    cf[21] = b(!d.modes.is_empty());
    cf[22] = d.hp_bonus as f32 / 100.0;
    cf[23] = b(d.play_pair);
}
