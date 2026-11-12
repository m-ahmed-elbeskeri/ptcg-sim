//! Rules engine: setup, legal moves, applying actions, attacks, KOs, prizes,
//! special conditions, Pokémon Checkup, Stadiums, special Energy, triggers.
//! No allocation in the hot path.
//!
//! The engine never makes a decision that belongs to a player (FEATURES.md F28):
//! every "choose", "you may", "up to" and every cost payment with alternatives opens
//! a `Phase::Choose` decision (`state::Choice`) that is answered by single-pick Actions
//! (`Pick`, `PickSlot`, `PickOpt`, `StopPick`). A decision with exactly one legal
//! answer is applied automatically (`settle`). Randomness stays in the RNG.

use crate::cards::*;
use crate::rng::Rng;
use crate::state::*;

// ---- R5 P2: live filter evaluation (has_ability / PassiveTypes) without recursion ----
thread_local! {
    static LIVE_DEPTH: std::cell::Cell<u8> = const { std::cell::Cell::new(0) };
}

/// Run `f` with the live filter parts switched off (printed values are used inside).
#[inline]
fn live_guard<T>(f: impl FnOnce() -> T) -> T {
    LIVE_DEPTH.with(|c| c.set(c.get() + 1));
    let r = f();
    LIVE_DEPTH.with(|c| c.set(c.get() - 1));
    r
}

/// Does `f` need the live card match (`Game::card_match_live`)?
#[inline]
fn live_needed(pool: &Pool, f: &CardFilter) -> bool {
    (pool.feat.live_ability && f.has_ability.is_some()) || (pool.feat.ptypes && (f.etype.is_some() || f.not_type.is_some() || f.types.is_some()))
}

struct Seen {
    n: usize,
    a: [u16; 64],
}
impl Seen {
    #[inline]
    fn new() -> Self {
        Seen { n: 0, a: [0; 64] }
    }
    #[inline]
    fn has(&self, c: u16) -> bool {
        self.a[..self.n].contains(&c)
    }
    #[inline]
    fn insert(&mut self, c: u16) -> bool {
        if self.a[..self.n].contains(&c) {
            return false;
        }
        if self.n < 64 {
            self.a[self.n] = c;
            self.n += 1;
        }
        true
    }
}

/// Energy units still missing to pay `cost` with the given attached energy.
/// `eany` units can pay any one type each.
#[inline]
pub fn missing(ecount: &[u8; N_TYPES], eany: u8, etotal: u8, cost: &[u8; N_TYPES]) -> u8 {
    let mut deficit = 0u8;
    let mut used = 0u8;
    for t in 0..COLORLESS {
        let need = cost[t];
        let have = ecount[t];
        if have >= need {
            used += need;
        } else {
            used += have;
            deficit += need - have;
        }
    }
    let any_used = eany.min(deficit);
    deficit -= any_used;
    let left = etotal.saturating_sub(used + any_used);
    let cc = cost[COLORLESS];
    if left < cc {
        deficit += cc - left;
    }
    deficit
}

/// `missing` with flexible units (F21): `flex_n[k]` units that each pay one of the types in `flex_m[k]`
/// (both pool orders are tried). `etotal` includes the flexible units.
pub fn missing_flex(ecount: &[u8; N_TYPES], eany: u8, etotal: u8, flex_m: &[u16; 2], flex_n: &[u8; 2], cost: &[u8; N_TYPES]) -> u8 {
    if flex_n[0] == 0 && flex_n[1] == 0 {
        return missing(ecount, eany, etotal, cost);
    }
    let mut best = u8::MAX;
    for order in [[0usize, 1], [1, 0]] {
        let mut fl = *flex_n;
        let mut deficit = 0u8;
        let mut used = 0u8;
        for t in 0..COLORLESS {
            let need = cost[t];
            let take = ecount[t].min(need);
            used += take;
            let mut d = need - take;
            for &k in &order {
                if d > 0 && flex_m[k] & (1 << t) != 0 {
                    let x = d.min(fl[k]);
                    fl[k] -= x;
                    d -= x;
                    used += x;
                }
            }
            deficit += d;
        }
        let any_used = eany.min(deficit);
        deficit -= any_used;
        let left = etotal.saturating_sub(used + any_used);
        let cc = cost[COLORLESS];
        if left < cc {
            deficit += cc - left;
        }
        best = best.min(deficit);
        if flex_n[1] == 0 {
            break;
        }
    }
    best
}

#[inline]
pub fn slot_missing(s: &Slot, cost: &[u8; N_TYPES]) -> u8 {
    missing_flex(&s.ecount, s.eany, s.etotal, &s.flex_m, &s.flex_n, cost)
}

/// Does the holder `top` satisfy a Tool's / Special Energy's `holder` restriction?
#[inline]
pub fn holder_ok(pool: &Pool, card: u16, top: u16) -> bool {
    pool.card(card).holder.as_ref().map_or(true, |f| f.matches(pool.card(top)))
}

/// What one attached energy card provides on holder `top`, ignoring game-wide conditions (F21):
/// (units by type, total units, any-type units, flexible (mask, units)).
pub fn energy_units(pool: &Pool, top: u16, c: u16, other_special: bool) -> ([u8; N_TYPES], u8, u8, (u16, u8)) {
    let d = pool.card(c);
    let h = pool.card(top);
    if d.any_if_basic && h.stage == 0 && h.is_pokemon() {
        return ([0; N_TYPES], 1, 1, (0, 0));
    }
    if let Some(pi) = &d.provides_if {
        if pi.holder.as_ref().map_or(true, |f| f.matches(h)) && (!pi.other_special || other_special) && pi.cond.is_none() {
            return (pi.provides, pi.provides_total + pi.provides_any, pi.provides_any, (0, 0));
        }
    }
    let flex = d.provides_flex.unwrap_or((0, 0));
    (d.provides, d.provides_total + d.provides_any + flex.1, d.provides_any, flex)
}

/// Tool (and, F41, Special Energy `effects`) HP / retreat bonus ignoring Stadiums and in-play holder
/// fields (used by bots for estimates).
#[inline]
pub fn tool_mods(pool: &Pool, s: &Slot) -> (u16, u8) {
    let (mut hp, mut ret) = (0u16, 0u8);
    let mut add = |c: u16| {
        if holder_ok(pool, c, s.top()) {
            for e in &pool.card(c).effects {
                match *e {
                    Effect::ToolHp { amount } => hp += amount,
                    Effect::ToolRetreat { n, .. } => ret += n,
                    _ => {}
                }
            }
        }
    };
    if s.tool != NONE {
        add(s.tool);
    }
    // ---- FINAL C ----
    if s.tool2 != NONE {
        add(s.tool2);
    }
    if pool.feat.energy_effects {
        for &c in &s.energy[..s.n_energy as usize] {
            add(c);
        }
    }
    (hp, ret)
}

/// Max HP ignoring Stadiums (bots' estimate).
#[inline]
pub fn max_hp(pool: &Pool, s: &Slot) -> u16 {
    pool.card(s.top()).hp + tool_mods(pool, s).0
}

/// [R5 P5] Effect sources that effect prevention can block (F52): attacks, abilities, Items, Supporters.
pub const FX_GATED: u8 = fx::PK | fx::ITEM | fx::SUPPORTER;

/// First effect list index of attacks in `EffRef.list` / `Resume.list` (attack i = ATK_LIST + i).
pub const ATK_LIST: u8 = 3;
/// Trainer mode m ("Choose 1:") = MODE_LIST + m.
pub const MODE_LIST: u8 = 240;
/// The Stadium's once-per-turn action.
pub const STADIUM_LIST: u8 = 250;
/// A Tool's / Energy's `on_damaged` triggers (F24).
pub const ON_DAMAGED_LIST: u8 = 251;
/// A Tool's `end_turn` effects (F23).
pub const END_TURN_LIST: u8 = 252;

/// Is this effect list an attack?
#[inline]
pub fn is_attack_list(l: u8) -> bool {
    (ATK_LIST..MODE_LIST).contains(&l)
}

/// Type bits of a card for "different types" searches: a Pokémon's type, or the types an energy provides.
#[inline]
pub fn type_mask(d: &CardDef) -> u16 {
    if d.is_pokemon() {
        1 << d.ptype as u16
    } else if d.kind == Kind::Energy {
        (0..N_TYPES).filter(|&t| d.provides[t] > 0).fold(0u16, |m, t| m | 1 << t)
    } else {
        0
    }
}

/// The card filter a card-picking effect uses (legacy shorthands included).
fn pick_filter(e: &Effect) -> CardFilter {
    let energy = |etype: EType| CardFilter { kind: Some(FKind::BasicEnergy), etype: if etype == EType::Colorless { None } else { Some(etype) }, ..Default::default() };
    match *e {
        Effect::Search { filter, .. } => filter,
        Effect::SearchBasic { .. } | Effect::SearchBasicToBench { .. } => CardFilter { stage: Some(0), ..Default::default() },
        Effect::SearchPokemon { .. } | Effect::RecoverPokemon { .. } => CardFilter { kind: Some(FKind::Pokemon), ..Default::default() },
        Effect::SearchEvolution { .. } => CardFilter { evolution: Some(true), ..Default::default() },
        Effect::SearchEnergy { .. } | Effect::RecoverEnergy { .. } => CardFilter { kind: Some(FKind::BasicEnergy), ..Default::default() },
        Effect::BenchFromDiscard { filter, .. } | Effect::DiscardFromHand { filter, .. } | Effect::Attach { filter, .. } | Effect::SwapFromDiscard { filter } | Effect::SwapFromDeck { filter } => filter,
        Effect::AttachFromHand { etype } | Effect::AccelFromDeck { etype, .. } | Effect::AccelFromDiscard { etype, .. } => energy(etype),
        _ => CardFilter::default(),
    }
}

/// "Put this Pokémon into play only with …" (PlayOnlyBySwap)
#[inline]
fn only_by_swap(d: &CardDef) -> bool {
    d.ability.as_ref().map_or(false, |a| a.effects.iter().any(|e| matches!(e, Effect::PlayOnlyBySwap)))
}

/// Is effect i of this attack resolved before the damage (pass 0)? (`AttackDef.pass0`; i < 64 by the loader)
#[inline]
fn is_pass0(a: &AttackDef, i: usize) -> bool {
    a.pass0 & (1u64 << (i & 63)) != 0
}

/// Iterator over the effects of the cards attached to a Pokémon (`Game::attached_fx`, F41):
/// (source card, effect), the Tool first, then the attached Energy cards with `effects`.
pub struct AttachedFx<'a> {
    pool: &'a Pool,
    it: std::slice::Iter<'a, Effect>,
    card: u16,
    /// [FINAL C] + 1: a second Tool first
    rest: [u16; MAX_ENERGY + 1],
    n: u8,
    k: u8,
}

impl<'a> Iterator for AttachedFx<'a> {
    type Item = (u16, &'a Effect);
    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        loop {
            if let Some(e) = self.it.next() {
                return Some((self.card, e));
            }
            if self.k >= self.n {
                return None;
            }
            self.card = self.rest[self.k as usize];
            self.k += 1;
            self.it = self.pool.card(self.card).effects.iter();
        }
    }
}

/// Where legal decision answers go: the agent's list, or a counter (`settle`).
trait Sink {
    fn put(&mut self, a: Action);
    fn count(&self) -> usize;
    /// [perf] no further answer can change what the caller learns (a counter that already saw two)
    #[inline]
    fn enough(&self) -> bool {
        false
    }
}
impl Sink for ActList {
    #[inline]
    fn put(&mut self, a: Action) {
        self.push(a)
    }
    #[inline]
    fn count(&self) -> usize {
        self.n
    }
}
/// Counts answers and remembers the first one.
struct CountSink(usize, Action);
impl Sink for CountSink {
    #[inline]
    fn put(&mut self, a: Action) {
        if self.0 == 0 {
            self.1 = a;
        }
        self.0 += 1;
    }
    #[inline]
    fn count(&self) -> usize {
        self.0
    }
    #[inline]
    fn enough(&self) -> bool {
        self.0 >= 2
    }
}

/// What a PickCard choice accepts (computed once per `legal()` / pick).
struct PickRule {
    filter: CardFilter,
    basic_only: bool,
    bench_room: bool,
    /// Rare Candy: Stage 2 whose line starts at this name id
    candy_root: u16,
    /// EvolveFromDeck: the card must evolve from a Pokémon with this name id
    evolve_onto: u16,
    /// AttachChosen: is there any legal recipient?
    recipient: bool,
    /// Search v2 (F11): second pool, caps, exclusivity, type rules
    alt: Option<CardFilter>,
    main_left: u8,
    alt_left: u8,
    /// types a pick must avoid
    avoid: u16,
}

/// [perf] the public cards gathered by `update_info` (the first 160; `big`: some id is past the count table)
struct InfoBuf {
    c: [u16; 160],
    m: usize,
    big: bool,
}
impl InfoBuf {
    #[inline(always)]
    fn new() -> Self {
        InfoBuf { c: [0; 160], m: 0, big: false }
    }
    #[inline(always)]
    fn add(&mut self, c: u16) {
        if self.m < self.c.len() {
            self.c[self.m] = c;
            self.m += 1;
        }
        self.big |= c as usize >= Game::INFO_IDS;
    }
}

impl Game {
    pub fn new(pool: &Pool, d0: &[u16], d1: &[u16], seed: u64) -> Game {
        let mut g = Game {
            p: [Player::new(), Player::new()],
            turn: 0,
            cur: 0,
            first: 0,
            phase: Phase::Setup(0),
            winner: NO_WINNER,
            rng: Rng::new(seed),
            choice: Choice::EMPTY,
            resume: [Resume::NONE; MAX_RESUME],
            n_resume: 0,
            atk: AttackCtx::NONE,
            sel: [0; 4],
            n_sel: 0,
            x: 0,
            hold: [NONE; MAX_HOLD],
            n_hold: 0,
            in_flight: NONE,
            mull_pend: [0; 2],
            mhits: [0; MAX_SLOTS],
            copy_src: [NONE; MAX_COPY_SRC],
            n_copy_src: 0,
            copy_optional: false,
            bench_first: 0,
            down_uid: 0,
            up_uid: 0,
            fx_self: 0,
            // ---- R5 P1 ----
            // ---- R5 P2 ----
            // ---- R5 P3 ----
            trigq: [TrigRec::NONE; MAX_TRIG],
            n_trig: 0,
            ev_side: 0,
            ev_slot: 0,
            // ---- R5 P4 ----
            info_fp: [0; 2],
            // ---- R5 P5 ----
            onattach_card: NONE,
            onattach_uid: 0,
            onattach_p: 0,
            heal_mask: 0,
            // ---- FINAL C ----
            koto: [NONE; MAX_KOTO],
            koto_end: [0; MAX_KOTO_G],
            koto_ng: 0,
            koto_p: 0,
            attack_only: false,
            eot: 0,
            after: After::Checkup,
            max_turns: 300,
            stadium: NONE,
            stadium_owner: 0,
            last_coin: false,
            ptypes: 0,
            ctypes: 0,
            atk_extra_prize: 0,
            end_turn_pending: false,
            track_info: false,
        };

        for &c in d0.iter().take(60) {
            g.p[0].deck.push(c);
        }
        for &c in d1.iter().take(60) {
            g.p[1].deck.push(c);
        }
        let hb = [d0.iter().any(|&c| pool.is_basic(c)), d1.iter().any(|&c| pool.is_basic(c))];
        if !hb[0] || !hb[1] {
            g.winner = match (hb[0], hb[1]) {
                (true, false) => 0,
                (false, true) => 1,
                _ => DRAW,
            };
            g.phase = Phase::Over;
            return g;
        }
        let mut mull = [0u8; 2];
        for i in 0..2 {
            loop {
                while let Some(c) = g.p[i].hand.pop() {
                    g.p[i].deck.push(c);
                }
                g.shuffle_deck(i);
                for _ in 0..7 {
                    g.draw(i);
                }
                if g.p[i].hand.as_slice().iter().any(|&c| pool.is_basic(c)) {
                    break;
                }
                mull[i] += 1;
            }
        }
        // "the opponent may draw up to that many cards": a decision of each player (F28 row 1)
        for i in 0..2 {
            g.mull_pend[i] = mull[1 - i].min(6);
            if g.mull_pend[i] == 0 {
                g.place_prizes(i);
            }
        }
        g.first = (g.rng.next() & 1) as u8;
        g.phase = Phase::Setup(g.first);
        g.open_mulligan();
        g.settle(pool);
        g
    }

    fn place_prizes(&mut self, i: usize) {
        for _ in 0..6 {
            if let Some(c) = self.p[i].deck.pop() {
                self.p[i].prizes.push(c);
            }
        }
    }

    /// Open the next pending mulligan-draw decision, or start setup.
    fn open_mulligan(&mut self) {
        for i in 0..2 {
            let k = self.mull_pend[i];
            if k > 0 {
                self.choice = Choice { kind: ChoiceKind::PickAmount, purpose: Purpose::MulliganDraw, aux: i as u8, lo: 0, n_opts: k + 1, who: i as u8, ..Choice::EMPTY };
                self.phase = Phase::Choose(i as u8);
                return;
            }
        }
        self.phase = Phase::Setup(self.first);
    }

    #[inline]
    pub fn is_over(&self) -> bool {
        self.phase == Phase::Over
    }

    /// The player who must decide now.
    #[inline]
    pub fn actor(&self) -> usize {
        match self.phase {
            Phase::Setup(q) | Phase::Promote(q) | Phase::Choose(q) => q as usize,
            _ => self.cur as usize,
        }
    }

    // ------------------------------------------------------- passive effects

    #[inline]
    fn stadium_effects<'a>(&self, pool: &'a Pool) -> &'a [Effect] {
        if self.stadium == NONE {
            &[]
        } else {
            &pool.card(self.stadium).effects
        }
    }

    #[inline]
    pub fn tools_off(&self, pool: &Pool) -> bool {
        self.stadium_effects(pool).iter().any(|e| matches!(e, Effect::NoTools))
    }

    // ---- FINAL C ---- Multi Adapter (2 Pokémon Tools)
    /// May player q's Pokémon `sl` have 2 Pokémon Tools (a working `PassiveToolSlots` of q's matches it)?
    #[inline]
    pub fn tool2_works(&self, pool: &Pool, q: usize, sl: &Slot) -> bool {
        pool.feat.multi_tool && self.multi_tool_slots(pool, q, |f| self.pmatch_r_sl(pool, f, q, sl))
    }
    /// Does a working `PassiveToolSlots` of player q's have a filter for which `ok` holds?
    fn multi_tool_slots(&self, pool: &Pool, q: usize, ok: impl Fn(FRef) -> bool) -> bool {
        (0..self.p[q].n as usize).any(|t| {
            let top = self.p[q].slots[t].top();
            pool.card(top).ability.as_ref().map_or(false, |a| a.effects.iter().any(|e| matches!(e, Effect::PassiveToolSlots { .. })))
                && self.passive_on(pool, q, t).map_or(false, |a| a.effects.iter().any(|e| matches!(*e, Effect::PassiveToolSlots { filter } if ok(filter))))
        })
    }
    /// Can a Pokémon Tool be attached to player q's slot s (no Tool yet, or 1 and Multi Adapter allows 2)?
    #[inline]
    pub fn tool_room(&self, pool: &Pool, q: usize, s: usize) -> bool {
        let sl = &self.p[q].slots[s];
        sl.tool == NONE || (pool.feat.multi_tool && sl.tool2 == NONE && self.multi_tool_slots(pool, q, |f| self.pmatch_r(pool, f, q, s)))
    }
    /// The Tool cards attached to q's Pokémon `sl` that work (the second one only while it may have 2).
    #[inline]
    pub fn tools_on(&self, pool: &Pool, q: usize, sl: &Slot) -> [u16; 2] {
        [sl.tool, if sl.tool2 != NONE && self.tool2_works(pool, q, sl) { sl.tool2 } else { NONE }]
    }

    /// The effects of the cards attached to player q's Pokémon `sl` (F41): its Tool's effects (unless a
    /// NoTools Stadium is in play), then each attached Energy card's `effects` (when `feat.energy_effects`),
    /// each part only while the holder matches that card's `holder` rule. Items are (source card, effect).
    #[inline]
    pub fn attached_fx<'a>(&self, pool: &'a Pool, q: usize, sl: &Slot) -> AttachedFx<'a> {
        let mut it = AttachedFx { pool, it: [].iter(), card: NONE, rest: [NONE; MAX_ENERGY + 1], n: 0, k: 0 };
        if sl.tool != NONE && !self.tools_off(pool) && self.holder_sl(pool, sl.tool, q, sl) {
            it.it = pool.card(sl.tool).effects.iter();
            it.card = sl.tool;
        }
        // ---- FINAL C ---- the second Tool (Multi Adapter), only while the Pokémon may hold 2
        if sl.tool2 != NONE && !self.tools_off(pool) && self.holder_sl(pool, sl.tool2, q, sl) && self.tool2_works(pool, q, sl) {
            it.rest[0] = sl.tool2;
            it.n = 1;
        }
        if pool.feat.energy_effects {
            for &c in &sl.energy[..sl.n_energy as usize] {
                if !pool.card(c).effects.is_empty() && self.holder_sl(pool, c, q, sl) {
                    it.rest[it.n as usize] = c;
                    it.n += 1;
                }
            }
        }
        it
    }

    /// `attached_fx` without the source card (F41): what Tool-vocabulary consumers iterate.
    #[inline]
    pub fn attached_effects<'a>(&self, pool: &'a Pool, q: usize, sl: &Slot) -> impl Iterator<Item = &'a Effect> + 'a {
        self.attached_fx(pool, q, sl).map(|(_, e)| e)
    }

    // ------------------------------------------------- filters (R5 P0, F31 interface)

    /// Does player q's Pokémon in slot s match `f`? The card part, then the in-play part `f.x` (F31).
    #[inline]
    pub fn pmatch(&self, pool: &Pool, f: &CardFilter, q: usize, s: usize) -> bool {
        let c = self.p[q].slots[s].top();
        (if live_needed(pool, f) { self.card_match_live(pool, f, q, s) } else { f.matches(pool.card(c)) }) && self.xmatch(pool, f.x, Some((q, s)), c)
    }

    /// [R5 P2] the card part of `f` for q's Pokémon in slot s with live `has_ability` (an Ability that is
    /// switched off doesn't count) and live types (`types_of`). Inside an ability-lock / type evaluation the
    /// printed values are used (no recursion).
    #[cold]
    fn card_match_live(&self, pool: &Pool, f: &CardFilter, q: usize, s: usize) -> bool {
        let d = pool.card(self.p[q].slots[s].top());
        if LIVE_DEPTH.with(|c| c.get()) > 0 {
            return f.matches(d);
        }
        let live_ab = pool.feat.live_ability && f.has_ability.is_some();
        let live_ty = pool.feat.ptypes && d.is_pokemon() && (f.etype.is_some() || f.not_type.is_some() || f.types.is_some());
        let mut g = *f;
        if live_ab {
            g.has_ability = None;
        }
        if live_ty {
            g.etype = None;
            g.not_type = None;
            g.types = None;
        }
        if !g.matches(d) {
            return false;
        }
        if let (true, Some(h)) = (live_ab, f.has_ability) {
            let on = d.is_pokemon() && d.ability.is_some() && !live_guard(|| self.ability_off(pool, q, s));
            if on != h {
                return false;
            }
        }
        if live_ty {
            let m = self.types_of(pool, q, s);
            if f.etype.map_or(false, |t| m & (1 << t as u16) == 0) || f.not_type.map_or(false, |t| m & (1 << t as u16) != 0) || f.types.map_or(false, |k| m & k == 0) {
                return false;
            }
        }
        true
    }

    /// [R5 P2, F36] the types of q's Pokémon in slot s as a mask (a working PassiveTypes replaces the printed type).
    pub fn types_of(&self, pool: &Pool, q: usize, s: usize) -> u16 {
        let d = pool.card(self.p[q].slots[s].top());
        let base = 1u16 << d.ptype as u16;
        if !pool.feat.ptypes || LIVE_DEPTH.with(|c| c.get()) > 0 {
            return base;
        }
        match &d.ability {
            Some(ab) if ab.effects.iter().any(|e| matches!(e, Effect::PassiveTypes { .. })) => live_guard(|| {
                self.passive_on(pool, q, s).and_then(|ab| ab.effects.iter().find_map(|e| if let Effect::PassiveTypes { types } = *e { Some(types) } else { None })).unwrap_or(base)
            }),
            _ => base,
        }
    }

    /// [R5 P2] the attacking Pokémon's types (`types_of` its slot; the printed type if it isn't found).
    fn attacker_types(&self, pool: &Pool, by: usize, src: u16) -> u16 {
        if pool.feat.ptypes {
            if let Some(s) = self.attacking_slot(by, src) {
                return self.types_of(pool, by, s);
            }
        }
        1u16 << pool.card(src).ptype as u16
    }

    /// `pmatch` for an out-of-line filter (`FRef::NONE` matches every Pokémon).
    #[inline]
    pub fn pmatch_r(&self, pool: &Pool, r: FRef, q: usize, s: usize) -> bool {
        pool.f(r).map_or(true, |f| self.pmatch(pool, f, q, s))
    }

    /// `pmatch` for a slot given by reference (its index is found by address, else by uid).
    #[inline]
    pub fn pmatch_sl(&self, pool: &Pool, f: &CardFilter, q: usize, sl: &Slot) -> bool {
        if live_needed(pool, f) {
            if let Some(s) = self.slot_of(q, sl) {
                return self.pmatch(pool, f, q, s);
            }
        }
        f.matches(pool.card(sl.top())) && (f.x.is_none() || self.slot_of(q, sl).map_or(false, |s| self.xmatch(pool, f.x, Some((q, s)), sl.top())))
    }

    #[inline]
    pub fn pmatch_r_sl(&self, pool: &Pool, r: FRef, q: usize, sl: &Slot) -> bool {
        pool.f(r).map_or(true, |f| self.pmatch_sl(pool, f, q, sl))
    }

    /// Does the zone card `c` (hand, deck, discard pile, Prize, attached card, Stadium) match `f`? In-play
    /// fields of `f.x` fail; game-dependent card fields are read (F31).
    #[inline]
    pub fn cmatch(&self, pool: &Pool, f: &CardFilter, c: u16) -> bool {
        f.matches(pool.card(c)) && self.xmatch(pool, f.x, None, c)
    }

    #[inline]
    pub fn cmatch_r(&self, pool: &Pool, r: FRef, c: u16) -> bool {
        pool.f(r).map_or(true, |f| self.cmatch(pool, f, c))
    }

    /// Does player `by`'s attacking Pokémon `src` match `f`? Its slot is found by `atk.uid` (during the attack),
    /// else `by`'s Active if `src` is on top of it; otherwise only the card part (and card fields) is read.
    #[inline]
    pub fn pmatch_attacker(&self, pool: &Pool, f: &CardFilter, by: usize, src: u16) -> bool {
        if f.x.is_none() && !live_needed(pool, f) {
            return f.matches(pool.card(src));
        }
        match self.attacking_slot(by, src) {
            Some(s) => self.pmatch(pool, f, by, s),
            None => self.cmatch(pool, f, src),
        }
    }

    #[inline]
    pub fn pmatch_attacker_r(&self, pool: &Pool, r: FRef, by: usize, src: u16) -> bool {
        pool.f(r).map_or(true, |f| self.pmatch_attacker(pool, f, by, src))
    }

    /// The slot of player `by` whose Pokémon `src` is attacking now (see `pmatch_attacker`).
    fn attacking_slot(&self, by: usize, src: u16) -> Option<usize> {
        let pl = &self.p[by];
        if self.atk.active && by == self.cur as usize && self.atk.attacker == src {
            if let Some(s) = (0..pl.n as usize).find(|&s| pl.slots[s].uid == self.atk.uid && pl.slots[s].top() == src) {
                return Some(s);
            }
        }
        (pl.n > 0 && !pl.need_active && pl.slots[0].top() == src).then_some(0)
    }

    /// The index of `sl` among player q's slots: by address, else by uid (a copy of the slot).
    fn slot_of(&self, q: usize, sl: &Slot) -> Option<usize> {
        let pl = &self.p[q];
        (0..pl.n as usize).find(|&s| std::ptr::eq(&pl.slots[s], sl)).or_else(|| (0..pl.n as usize).find(|&s| pl.slots[s].uid == sl.uid && pl.slots[s].top() == sl.top()))
    }

    /// Does the attached card `card` (Tool / Special Energy) work on player q's slot s (its `holder` rule)?
    #[inline]
    pub fn holder_at(&self, pool: &Pool, card: u16, q: usize, s: usize) -> bool {
        pool.card(card).holder.as_ref().map_or(true, |f| self.pmatch(pool, f, q, s))
    }

    #[inline]
    fn holder_sl(&self, pool: &Pool, card: u16, q: usize, sl: &Slot) -> bool {
        pool.card(card).holder.as_ref().map_or(true, |f| self.pmatch_sl(pool, f, q, sl))
    }

    /// The in-play / game-dependent filter part (F31). `slot`: the Pokémon matched (None = a zone card:
    /// every in-play field fails). `SRef::NONE` always matches.
    #[inline]
    pub fn xmatch(&self, pool: &Pool, x: SRef, slot: Option<(usize, usize)>, card: u16) -> bool {
        x.is_none() || self.xmatch_fields(pool, x, slot, card)
    }

    /// [R5 P1] The fields of `pool.xfilters[x]` (F31). In-play fields need `slot`; card fields read `card`.
    /// "Me" / "Opp" (`name_in_play`) and the effect's own Pokémon (`type_attached`) are relative to the
    /// player whose turn it is (`cur`, slot `fx_self`).
    fn xmatch_fields(&self, pool: &Pool, x: SRef, slot: Option<(usize, usize)>, card: u16) -> bool {
        let x = &pool.xfilters[x.0 as usize];
        let d = pool.card(card);
        // ---- card fields
        if let Some(t) = x.resistance {
            if d.resistance != Some(t) {
                return false;
            }
        }
        if let Some(o) = x.not_owner {
            if d.owner == o {
                return false;
            }
        }
        if let Some(n) = x.attack {
            if !d.attacks.iter().any(|a| Name32::new(&a.name) == n) {
                return false;
            }
        }
        if let Some(side) = x.name_in_play {
            let q = if side == Side::Me { self.cur as usize } else { 1 - self.cur as usize };
            if !self.p[q].in_play().iter().any(|s| pool.card(s.top()).name_id == d.name_id) {
                return false;
            }
        }
        if x.type_attached.is_some() {
            let pl = &self.p[self.cur as usize];
            let f = self.fx_self as usize;
            let ok = d.is_pokemon()
                && f < pl.n as usize
                && pl.slots[f].energy[..pl.slots[f].n_energy as usize].iter().any(|&c| {
                    let e = pool.card(c);
                    e.basic_energy && e.provides[d.ptype as usize] > 0
                });
            if !ok {
                return false;
            }
        }
        // ---- FINAL B ---- `names`: the card name is one of these
        if let Some(ns) = x.names {
            if !ns.iter().any(|n| !n.as_bytes().is_empty() && n.as_bytes() == d.name.as_bytes()) {
                return false;
            }
        }
        // ---- in-play fields
        let in_play = x.damaged.is_some()
            || x.counters.is_some()
            || x.counters_ge.is_some()
            || x.hp_left_le.is_some()
            || x.hp_left_ge.is_some()
            || x.energy_le.is_some()
            || x.energy_ge.is_some()
            || x.has_energy.is_some()
            || !x.has_card.is_none()
            || x.status.is_some()
            || x.retreat.is_some()
            || x.retreat_le.is_some()
            || x.retreat_ge.is_some()
            || x.evolved_this_turn.is_some()
            || x.position.is_some();
        if !in_play {
            return true;
        }
        let Some((q, s)) = slot else { return false };
        let pl = &self.p[q];
        let sl = &pl.slots[s];
        let active = s == 0 && !pl.need_active;
        if let Some(w) = x.damaged {
            if (sl.damage > 0) != w {
                return false;
            }
        }
        if let Some(n) = x.counters {
            if sl.damage / 10 != n as u16 {
                return false;
            }
        }
        if let Some(n) = x.counters_ge {
            if sl.damage / 10 < n as u16 {
                return false;
            }
        }
        if x.hp_left_le.is_some() || x.hp_left_ge.is_some() {
            let left = self.hp(pool, q, s).saturating_sub(sl.damage);
            if x.hp_left_le.map_or(false, |n| left > n) || x.hp_left_ge.map_or(false, |n| left < n) {
                return false;
            }
        }
        // Energy *units* provided (PRIORITY_PLAN spec correction)
        if x.energy_le.map_or(false, |n| sl.etotal > n) || x.energy_ge.map_or(false, |n| sl.etotal < n) {
            return false;
        }
        if let Some(t) = x.has_energy {
            if sl.ecount[t as usize] == 0 && sl.eany == 0 {
                return false;
            }
        }
        if !x.has_card.is_none() && !(sl.energy[..sl.n_energy as usize].iter().any(|&c| self.cmatch_r(pool, x.has_card, c)) || (sl.tool != NONE && self.cmatch_r(pool, x.has_card, sl.tool)) || (sl.tool2 != NONE && self.cmatch_r(pool, x.has_card, sl.tool2))) {
            return false;
        }
        if let Some(m) = x.status {
            // Special Conditions live on the Active; `[]` (0) = any
            if !active || pl.status == 0 || (m != 0 && pl.status & m == 0) {
                return false;
            }
        }
        if x.retreat.is_some() || x.retreat_le.is_some() || x.retreat_ge.is_some() {
            let r = self.retreat_cost_of(pool, q, sl);
            if x.retreat.map_or(false, |n| r != n) || x.retreat_le.map_or(false, |n| r > n) || x.retreat_ge.map_or(false, |n| r < n) {
                return false;
            }
        }
        if let Some(w) = x.evolved_this_turn {
            // "evolved from <its printed pre-evolution> during this turn" (not via Rare Candy from a Basic)
            let evolved = sl.depth > 1 && sl.entered == self.turn && pool.card(sl.stack[sl.depth as usize - 2]).name_id == pool.card(sl.top()).from;
            if evolved != w {
                return false;
            }
        }
        match x.position {
            Some(Where::Active) if !active => false,
            Some(Where::Bench) if active => false,
            _ => true,
        }
    }

    // ------------------------------------------------- counts (R5 P0, F32 interface)

    /// The value of `c` for player p; `me_slot` = the effect's own Pokémon (`Count` `where: Self`).
    /// P0 evaluates `Const` and `X`; P1 adds the other kinds below its anchor (until then the loader
    /// rejects them).
    pub fn count(&self, pool: &Pool, p: usize, me_slot: usize, c: &Count) -> i32 {
        let sides = |side: CSide| -> (usize, usize) {
            match side {
                CSide::Me => (p, p),
                CSide::Opp => (1 - p, 1 - p),
                CSide::Both => (0, 1),
            }
        };
        let zone = |side: CSide, f: &dyn Fn(&Player) -> usize| -> i32 {
            let (a, b) = sides(side);
            (a..=b).map(|q| f(&self.p[q])).sum::<usize>() as i32
        };
        // sum of `f(q, s)` over the Pokémon a (side, where) pair selects
        let slots = |side: CSide, wh: CWhere, f: &dyn Fn(usize, usize) -> i32| -> i32 {
            self.count_slots(p, me_slot, side, wh, f)
        };
        match *c {
            Count::Const { n } => n as i32,
            Count::X => self.x as i32,
            // ---- R5 P1 ----
            Count::Hand { side, filter, .. } => zone(side, &|pl| pl.hand.as_slice().iter().filter(|&&c| self.cmatch_r(pool, filter, c)).count()),
            Count::Deck { side } => zone(side, &|pl| pl.deck.len()),
            Count::Prizes { side } => zone(side, &|pl| pl.prizes.len()),
            Count::PrizesTaken { side } => zone(side, &|pl| 6usize.saturating_sub(pl.prizes.len())),
            Count::PrizesTakenLastTurn { side } => zone(side, &|pl| pl.prize_last as usize),
            Count::Discard { side, filter } => zone(side, &|pl| pl.discard.as_slice().iter().filter(|&&c| self.cmatch_r(pool, filter, c)).count()),
            Count::Bench { side } => zone(side, &|pl| if pl.need_active { pl.n as usize } else { (pl.n as usize).saturating_sub(1) }),
            Count::InPlay { side, wh, filter, except_self } => slots(side, wh, &|q, s| (self.pmatch_r(pool, filter, q, s) && !(except_self && q == p && s == me_slot)) as i32),
            Count::EnergyCards { side, wh, pokemon, card } => slots(side, wh, &|q, s| {
                if !self.pmatch_r(pool, pokemon, q, s) {
                    return 0;
                }
                let sl = &self.p[q].slots[s];
                sl.energy[..sl.n_energy as usize].iter().filter(|&&c| self.cmatch_r(pool, card, c)).count() as i32
            }),
            Count::EnergyUnits { side, wh, pokemon, etype } => slots(side, wh, &|q, s| {
                if !self.pmatch_r(pool, pokemon, q, s) {
                    return 0;
                }
                let sl = &self.p[q].slots[s];
                match etype {
                    None | Some(EType::Colorless) => sl.etotal as i32,
                    Some(t) => sl.ecount[t as usize] as i32 + sl.eany as i32,
                }
            }),
            Count::EnergyTypes { side, wh, basic_only } => {
                let mask = std::cell::Cell::new(0u16);
                slots(side, wh, &|q, s| {
                    let sl = &self.p[q].slots[s];
                    let mut m = mask.get();
                    if basic_only {
                        for &c in &sl.energy[..sl.n_energy as usize] {
                            let e = pool.card(c);
                            if e.basic_energy {
                                for t in 0..COLORLESS {
                                    if e.provides[t] > 0 {
                                        m |= 1 << t;
                                    }
                                }
                            }
                        }
                    } else {
                        for t in 0..COLORLESS {
                            if sl.ecount[t] > 0 {
                                m |= 1 << t;
                            }
                        }
                    }
                    mask.set(m);
                    0
                });
                mask.get().count_ones() as i32
            }
            // [FINAL C] Multi Adapter: up to 2 per Pokémon
            Count::Tools { side, wh } => slots(side, wh, &|q, s| self.p[q].slots[s].n_tools() as i32),
            Count::Statuses { side, wh } => slots(side, wh, &|q, s| {
                let pl = &self.p[q];
                if s == 0 && !pl.need_active {
                    let st = pl.status;
                    (st & POISON != 0) as i32 + (st & BURN != 0) as i32 + (st & (ASLEEP | PARA | CONF) != 0) as i32
                } else {
                    0
                }
            }),
            Count::Retreat { side, wh } => slots(side, wh, &|q, s| self.retreat_cost_of(pool, q, &self.p[q].slots[s]) as i32),
            Count::HpLeft { side, wh } => slots(side, wh, &|q, s| self.hp(pool, q, s).saturating_sub(self.p[q].slots[s].damage) as i32),
            Count::Counters { side, wh } => slots(side, wh, &|q, s| (self.p[q].slots[s].damage / 10) as i32),
            Count::Sum { of } => pool.count_lists[of.0 as usize].iter().map(|c| self.count(pool, p, me_slot, c)).sum(),
            // ---- R5 P2 ----
            // F37: damage (/ 10) done to the effect's own Pokémon by attacks during the opponent's last turn
            Count::DamageTakenLastTurn => {
                let pl = &self.p[p];
                match pl.slots.get(me_slot) {
                    Some(sl) if me_slot < pl.n as usize && self.turn > 0 && sl.dm_taken_turn + 1 == self.turn => sl.dm_taken as i32,
                    _ => 0,
                }
            }
            // ---- R5 P3 ----
            // ---- R5 P4 ----
            // ---- R5 P5 ----
            // DamageTakenLastTurn: P2 (F37); the loader rejects it until then
            #[allow(unreachable_patterns)]
            _ => unreachable!("Count DamageTakenLastTurn is evaluated by Round 5 P2"),
        }
    }

    /// [R5 P1] The sum of `f(q, s)` over the Pokémon that a `Count`'s (side, where) selects for player p
    /// (`Self` = p's slot `me_slot`; `Sel` = the Sel register, either side).
    fn count_slots(&self, p: usize, me_slot: usize, side: CSide, wh: CWhere, f: &dyn Fn(usize, usize) -> i32) -> i32 {
        match wh {
            CWhere::Me => return if me_slot < self.p[p].n as usize { f(p, me_slot) } else { 0 },
            CWhere::Sel => {
                return self.sel[..self.n_sel as usize]
                    .iter()
                    .map(|&code| {
                        let q = if code >> 4 == 0 { p } else { 1 - p };
                        let s = (code & 15) as usize;
                        if s < self.p[q].n as usize { f(q, s) } else { 0 }
                    })
                    .sum();
            }
            _ => {}
        }
        let (a, b) = match side {
            CSide::Me => (p, p),
            CSide::Opp => (1 - p, 1 - p),
            CSide::Both => (0, 1),
        };
        let mut t = 0;
        for q in a..=b {
            let pl = &self.p[q];
            let n = pl.n as usize;
            let act = n > 0 && !pl.need_active;
            let (lo, hi) = match wh {
                CWhere::Active => (0, act as usize),
                CWhere::Bench => (act as usize, n),
                _ => (0, n),
            };
            for s in lo..hi {
                t += f(q, s);
            }
        }
        t
    }

    /// Current HP of q's slot s (card + Tool + Stadium + energy `hp_bonus` + PassiveHp, F09).
    pub fn hp(&self, pool: &Pool, q: usize, s: usize) -> u16 {
        let sl = &self.p[q].slots[s];
        let d = pool.card(sl.top());
        let mut hp = d.hp as i32;
        for e in self.attached_effects(pool, q, sl) {
            if let Effect::ToolHp { amount } = *e {
                hp += amount as i32;
            }
        }
        for e in self.stadium_effects(pool) {
            if let Effect::StadiumHp { amount, ref filter } = *e {
                if self.pmatch(pool, filter, q, s) {
                    hp += amount as i32;
                }
            }
        }
        if pool.feat.hp_mod {
            for &c in &sl.energy[..sl.n_energy as usize] {
                let ed = pool.card(c);
                if ed.hp_bonus > 0 && self.holder_at(pool, c, q, s) {
                    hp += ed.hp_bonus as i32;
                }
            }
            if let Some(ab) = if pool.pf(sl.top()) & pf::HP != 0 { self.passive_on(pool, q, s) } else { None } {
                for e in &ab.effects {
                    // [R5 final] `per`: amount × the count (self = this Pokémon; Conkeldurr, Brambleghast)
                    if let Effect::PassiveHp { amount, ref per } = *e {
                        let k = per.as_ref().map_or(1, |c| self.count(pool, q, s, c).max(0));
                        hp += amount as i32 * k;
                    }
                }
            }
        }
        // [R5 P2, F36] PassiveHpAll of q's Pokémon (every copy, unless `no_stack`)
        if pool.feat.hp_all {
            let mut seen = [u16::MAX; MAX_SLOTS];
            for t in 0..self.p[q].n as usize {
                if pool.pf(self.p[q].slots[t].top()) & pf::HP_ALL == 0 {
                    continue;
                }
                if let Some(ab) = self.passive_on(pool, q, t) {
                    if ab.no_stack {
                        let nid = pool.card(self.p[q].slots[t].top()).name_id;
                        if seen.contains(&nid) {
                            continue;
                        }
                        seen[t] = nid;
                    }
                    for e in &ab.effects {
                        if let Effect::PassiveHpAll { amount, filter } = *e {
                            if self.pmatch_r(pool, filter, q, s) {
                                hp += amount as i32;
                            }
                        }
                    }
                }
            }
        }
        hp.max(10) as u16
    }

    /// Is q's slot s Knocked Out (damage >= HP)?
    #[inline]
    pub fn is_ko(&self, pool: &Pool, q: usize, s: usize) -> bool {
        let dmg = self.p[q].slots[s].damage;
        dmg > 0 && dmg >= self.hp(pool, q, s)
    }

    pub fn retreat_cost(&self, pool: &Pool, q: usize, s: &Slot) -> u8 {
        let (minus, set) = self.tool_retreat(pool, q, s);
        let r = pool.card(s.top()).retreat.saturating_sub(minus);
        set.map_or(r, |v| r.min(v))
    }

    /// [R5 P3] The Tool / Energy Retreat modifiers of q's Pokémon `s` (F44): (reduction, "set" value). A
    /// `cond` is evaluated with self = the holder.
    fn tool_retreat(&self, pool: &Pool, q: usize, s: &Slot) -> (u8, Option<u8>) {
        let mut minus = 0u8;
        let mut set: Option<u8> = None;
        for e in self.attached_effects(pool, q, s) {
            if let Effect::ToolRetreat { n, set: v, ref cond } = *e {
                if let Some(c) = cond {
                    match self.slot_of(q, s) {
                        Some(i) if self.cond(pool, q, i, c) => {}
                        _ => continue,
                    }
                }
                minus = minus.saturating_add(n);
                if let Some(v) = v {
                    set = Some(set.map_or(v, |x| x.min(v)));
                }
            }
        }
        (minus, set)
    }

    /// [R5 P3] PassiveRetreat abilities in play that apply to q's Pokémon `s` (F44): (increase, reduction, "set").
    fn passive_retreat(&self, pool: &Pool, q: usize, s: &Slot) -> (u8, u8, Option<u8>) {
        let (mut plus, mut minus, mut set) = (0u8, 0u8, None::<u8>);
        let Some(si) = self.slot_of(q, s) else { return (0, 0, None) };
        let active = si == 0 && !self.p[q].need_active;
        for r in 0..2 {
            let pl = &self.p[r];
            for h in 0..pl.n as usize {
                let Some(ab) = &pool.card(pl.slots[h].top()).ability else { continue };
                if !ab.has_trigger(Trigger::Passive) || !ab.effects.iter().any(|e| matches!(e, Effect::PassiveRetreat { .. })) || self.passive_on(pool, r, h).is_none() {
                    continue;
                }
                let holder_bench = h > 0 || pl.need_active;
                for e in &ab.effects {
                    if let Effect::PassiveRetreat { set: v, delta, side, wh, filter, self_only, bench_only } = *e {
                        let tq = if side == Side::Me { r } else { 1 - r };
                        if tq != q
                            || (self_only && !(r == q && h == si))
                            || (bench_only && !holder_bench)
                            || (wh == Where::Active && !active)
                            || (wh == Where::Bench && active)
                            || !self.pmatch_r(pool, filter, q, si)
                        {
                            continue;
                        }
                        if let Some(v) = v {
                            set = Some(set.map_or(v, |x| x.min(v)));
                        } else if delta > 0 {
                            plus = plus.saturating_add(delta as u8);
                        } else {
                            minus = minus.saturating_add(delta.unsigned_abs());
                        }
                    }
                }
            }
        }
        (plus, minus, set)
    }

    /// All `Require` conditions hold and no `RequireNot` condition does.
    #[inline]
    pub fn requires_ok(&self, pool: &Pool, effs: &[Effect], p: usize, s: usize) -> bool {
        effs.iter().all(|e| match e {
            Effect::Require { cond } => self.cond(pool, p, s, cond),
            Effect::RequireNot { cond } => !self.cond(pool, p, s, cond),
            _ => true,
        })
    }

    /// The passive ability of q's slot s, if it is working (not locked, Require conditions met).
    #[inline]
    pub fn passive_on<'a>(&self, pool: &'a Pool, q: usize, s: usize) -> Option<&'a AbilityDef> {
        let top = self.p[q].slots[s].top();
        if pool.pf(top) & pf::PASSIVE == 0 {
            return None;
        }
        self.passive_on_slow(pool, q, s, top)
    }

    /// `passive_on` when the card has a Passive ability: is it working?
    fn passive_on_slow<'a>(&self, pool: &'a Pool, q: usize, s: usize, top: u16) -> Option<&'a AbilityDef> {
        let d = pool.card(top);
        match &d.ability {
            Some(a) if a.has_trigger(Trigger::Passive) && !self.ability_off(pool, q, s) && self.requires_ok(pool, &a.effects, q, s) => Some(a),
            _ => None,
        }
    }

    /// Does player q have a Pokémon in play whose (working) passive ability matches?
    pub fn has_passive(&self, pool: &Pool, q: usize, f: impl Fn(&Effect) -> bool) -> bool {
        // [perf] the (pure) effect test first, then whether the ability is working
        (0..self.p[q].n as usize).any(|s| {
            let top = self.p[q].slots[s].top();
            pool.pf(top) & pf::PASSIVE != 0 && pool.card(top).ability.as_ref().map_or(false, |a| a.effects.iter().any(&f)) && self.passive_on_slow(pool, q, s, top).is_some()
        })
    }

    /// Retreat cost of q's Active `s` including passive abilities and (F20) Stadium "set", Gravity
    /// Gemstone-style "+N for both Actives" and the Drum Beating debuff; then Tool reductions.
    pub fn retreat_cost_of(&self, pool: &Pool, q: usize, s: &Slot) -> u8 {
        let d = pool.card(s.top());
        // [R5 P5] F48: "this card can't retreat" (a fossil twin), whatever lowers Retreat Costs
        if pool.feat.fossils && d.retreat == NO_RETREAT {
            return NO_RETREAT;
        }
        let mut base = d.retreat;
        if d.stage == 0 && self.has_passive(pool, q, |e| matches!(e, Effect::PassiveNoRetreatBasic)) {
            base = 0;
        }
        if !pool.feat.retreat_mod && !pool.feat.retreat2 {
            if base == 0 {
                return 0;
            }
            return self.retreat_cost(pool, q, s);
        }
        // F44 order: printed -> Stadium "set" -> increases -> reductions -> "set" effects last
        let mut plus = 0u8;
        // ---- FINAL A ---- StadiumRetreat `delta` < 0
        let mut stad_minus = 0u8;
        if pool.feat.retreat_mod {
            for e in self.stadium_effects(pool) {
                if let Effect::StadiumRetreat { set, filter, delta } = *e {
                    if self.pmatch_r_sl(pool, filter, q, s) {
                        if set != NO_SET {
                            base = base.min(set);
                        }
                        // ---- FINAL A ---- `delta` (Paradise Resort): with the other increases / reductions
                        if delta > 0 {
                            plus = plus.saturating_add(delta as u8);
                        } else if delta < 0 {
                            stad_minus = stad_minus.saturating_add(delta.unsigned_abs());
                        }
                    }
                }
            }
            for r in 0..2 {
                let pl = &self.p[r];
                if pl.n > 0 && !pl.need_active {
                    for e in self.attached_effects(pool, r, &pl.slots[0]) {
                        if let Effect::ToolRetreatBoth { delta } = *e {
                            plus += delta;
                        }
                    }
                }
            }
            if s.cost_up_turn == self.turn && self.turn > 0 {
                plus += s.cost_up_ret;
            }
        }
        let (mut minus, mut set) = self.tool_retreat(pool, q, s);
        minus = minus.saturating_add(stad_minus);
        if pool.feat.retreat2 {
            let (pp, mm, ss) = self.passive_retreat(pool, q, s);
            plus = plus.saturating_add(pp);
            minus = minus.saturating_add(mm);
            if let Some(v) = ss {
                set = Some(set.map_or(v, |x| x.min(v)));
            }
        }
        let r = base.saturating_add(plus).saturating_sub(minus);
        set.map_or(r, |v| r.min(v))
    }

    /// Benched Pokémon that attack damage can't touch (Tera; damage-preventing bench shields such as
    /// Shaymin's / Rabsca's, unless `ignore_fx`: the damage isn't affected by effects on the target).
    pub fn bench_protected(&self, pool: &Pool, q: usize, s: usize) -> bool {
        self.bench_protected_x(pool, q, s, false)
    }

    pub fn bench_protected_x(&self, pool: &Pool, q: usize, s: usize, ignore_fx: bool) -> bool {
        let d = pool.card(self.p[q].slots[s].top());
        d.has(tag::TERA) || (!ignore_fx && self.bench_shield(pool, q, s, false))
    }

    /// A working PassiveBenchShield of q protects q's Benched slot s from damage (`effects`: from effects).
    fn bench_shield(&self, pool: &Pool, q: usize, s: usize, effects: bool) -> bool {
        if s == 0 && !self.p[q].need_active {
            return false;
        }
        (0..self.p[q].n as usize).any(|t| {
            self.passive_on(pool, q, t).map_or(false, |ab| {
                ab.effects.iter().any(|e| match *e {
                    Effect::PassiveBenchShield { damage, effects: fx, filter } => (if effects { fx } else { damage }) && self.pmatch_r(pool, filter, q, s),
                    _ => false,
                })
            })
        })
    }

    /// Weakness of q's slot s right now (F04): none during a NoWeaknessNext turn, else the
    /// first matching PassiveWeakness of q's opponent, else the printed one.
    pub fn weakness_of(&self, pool: &Pool, q: usize, s: usize) -> Option<EType> {
        let sl = &self.p[q].slots[s];
        if sl.no_weak_turn == self.turn && self.turn > 0 {
            return None;
        }
        let d = pool.card(sl.top());
        // [R5 P2, F36] DefenderWeakness: "until the end of your next turn"
        if sl.dm_weak_turn >= self.turn && sl.dm_weak_turn > 0 {
            return Some(ALL_TYPES[sl.dm_weak as usize]);
        }
        if pool.any_passive_weakness {
            let o = 1 - q;
            for t in 0..self.p[o].n as usize {
                if let Some(ab) = self.passive_on(pool, o, t) {
                    for e in &ab.effects {
                        if let Effect::PassiveWeakness { ref filter, etype } = *e {
                            if self.pmatch(pool, filter, q, s) {
                                return Some(etype);
                            }
                        }
                    }
                }
            }
        }
        d.weakness
    }

    /// Take slot s out of play: its cards go to hand (to_hand) or deck.
    fn remove_from_play(&mut self, q: usize, s: usize, to_hand: bool) {
        // ---- R5 P4 ----
        let pl = &mut self.p[q];
        if s >= pl.n as usize {
            return;
        }
        let sl = pl.slots[s];
        let mut cards = [NONE; 3 + MAX_ENERGY + 2];
        let mut k = 0;
        for i in 0..sl.depth as usize {
            cards[k] = sl.stack[i];
            k += 1;
        }
        for i in 0..sl.n_energy as usize {
            cards[k] = sl.energy[i];
            k += 1;
        }
        // [FINAL C] both Tools
        for t in sl.tools() {
            if t != NONE {
                cards[k] = t;
                k += 1;
            }
        }
        let track = self.track_info;
        for &c in &cards[..k] {
            if to_hand {
                pl.hand.push(c);
                if track {
                    pl.known_hand.push_capped(c);
                }
            } else {
                pl.deck.push(c);
            }
        }
        let n = pl.n as usize;
        for i in s..n - 1 {
            pl.slots[i] = pl.slots[i + 1];
        }
        pl.n -= 1;
        if s == 0 && !pl.need_active {
            pl.need_active = true;
            pl.status = 0;
        }
        if !to_hand {
            self.shuffle_deck(q);
        }
    }

    /// KOs that happen in the middle of a turn (abilities, trainers): resolve them,
    /// let players promote, then go back to the main phase.
    fn midturn(&mut self, pool: &Pool) {
        if self.phase != Phase::Main || self.atk.active {
            return;
        }
        let ko = (0..2).any(|q| (0..self.p[q].n as usize).any(|s| self.is_ko(pool, q, s)) || (self.p[q].need_active));
        if !ko {
            return;
        }
        self.process_kos(pool, false);
        if self.is_over() {
            return;
        }
        self.after = After::ResumeMain;
        self.next_promote(pool);
    }

    /// A Stadium turns off this card's ability.
    #[inline]
    fn stadium_no_ability(&self, pool: &Pool, q: usize, s: usize) -> bool {
        self.stadium != NONE && self.stadium_effects(pool).iter().any(|e| matches!(e, Effect::NoAbilities { filter } if self.pmatch(pool, filter, q, s)))
    }

    /// Does q's slot s have no Ability right now (Stadium, or a working PassiveAbilityLock in play, F06)?
    /// A lock source's own working status is judged by Stadium locks only (no recursion).
    pub fn ability_off(&self, pool: &Pool, q: usize, s: usize) -> bool {
        if self.stadium_no_ability(pool, q, s) {
            return true;
        }
        if !pool.any_ability_lock {
            return false;
        }
        let active = s == 0 && !self.p[q].need_active;
        for r in 0..2 {
            for t in 0..self.p[r].n as usize {
                // [perf] only Pokémon whose Passive ability holds a PassiveAbilityLock can lock
                if pool.pf(self.p[r].slots[t].top()) & pf::ABILITY_LOCK == 0 {
                    continue;
                }
                let sd = pool.card(self.p[r].slots[t].top());
                let Some(ab) = &sd.ability else { continue };
                if !ab.has_trigger(Trigger::Passive) {
                    continue;
                }
                for e in &ab.effects {
                    if let Effect::PassiveAbilityLock { side, wh, ref filter, self_active, bench_holder } = *e {
                        let src_active = t == 0 && !self.p[r].need_active;
                        if (side == Sides::Opp && r == q)
                            || (side == Sides::Own && r != q)
                            || (wh == LockWhere::Active && !active)
                            || (self_active && !src_active)
                            // ---- R5 P5 ---- (F52 Bench scope: Benched Pokémon only / while the source is Benched)
                            || (wh == LockWhere::Bench && active)
                            || (bench_holder && src_active)
                            || !self.pmatch(pool, filter, q, s)
                            || self.stadium_no_ability(pool, r, t)
                            || !self.requires_ok(pool, &ab.effects, r, t)
                        {
                            continue;
                        }
                        return true;
                    }
                }
            }
        }
        false
    }

    // ------------------------------------------------------------ primitives

    #[inline]
    fn shuffle_deck(&mut self, i: usize) {
        let Game { p, rng, .. } = self;
        rng.shuffle(p[i].deck.as_mut_slice());
        p[i].known_top = 0;
        p[i].known_bottom = 0;
        // [Final B] the opponent's knowledge of this deck (PeekOppTop) is gone
        p[1 - i].peek_n = 0;
    }

    #[inline]
    fn draw(&mut self, i: usize) -> bool {
        // [Final B] a card the opponent looked at is drawn: they know it is in this hand now
        if self.p[1 - i].peek_n != 0 {
            self.peek_drawn(i);
        }
        let pl = &mut self.p[i];
        match pl.deck.pop() {
            Some(c) => {
                pl.hand.push(c);
                pl.known_top = pl.known_top.saturating_sub(1);
                if pl.known_bottom > pl.deck.len {
                    pl.known_bottom = pl.deck.len;
                }
                true
            }
            None => false,
        }
    }

    /// Cards were taken off the top of q's deck / put under it: keep the known regions valid.
    #[inline]
    fn deck_changed(&mut self, q: usize, top_removed: u8, bottom_unknown: bool) {
        let pl = &mut self.p[q];
        pl.known_top = pl.known_top.saturating_sub(top_removed);
        if bottom_unknown {
            pl.known_bottom = 0;
        }
        let len = pl.deck.len;
        pl.known_top = pl.known_top.min(len);
        pl.known_bottom = pl.known_bottom.min(len - pl.known_top);
        // [Final B] the opponent's known positions past the new top are gone
        let pk = &mut self.p[1 - q];
        if pk.peek_n != 0 {
            pk.peek_n = (pk.peek_n as usize).min((len as usize).saturating_sub(pk.peek_lo as usize)) as u8;
        }
    }

    fn hand_to_deck(&mut self, i: usize) {
        while let Some(c) = self.p[i].hand.pop() {
            self.p[i].deck.push(c);
        }
        self.p[i].known_hand.clear();
        self.shuffle_deck(i);
    }

    /// Card c (now in q's hand) is known to the opponent (F29).
    #[inline]
    fn reveal_in_hand(&mut self, q: usize, c: u16) {
        if self.track_info {
            self.p[q].known_hand.push_capped(c);
        }
    }

    fn put_in_play(&mut self, q: usize, c: u16, turn: u16) {
        let pl = &mut self.p[q];
        if (pl.n as usize) < MAX_SLOTS {
            let mut sl = Slot::new(c, turn);
            sl.uid = pl.next_uid;
            pl.next_uid = pl.next_uid.wrapping_add(1);
            pl.slots[pl.n as usize] = sl;
            pl.n += 1;
        } else {
            pl.discard.push(c);
        }
    }

    /// How many Pokémon player q may have on the Bench right now (5; a BenchSize Stadium, F27).
    #[inline]
    pub fn bench_max(&self, pool: &Pool, q: usize) -> usize {
        if pool.feat.bench_size {
            for e in self.stadium_effects(pool) {
                if let Effect::BenchSize { n, ref cond } = *e {
                    if cond.as_ref().map_or(true, |c| self.cond(pool, q, 0, c)) {
                        return (n as usize).clamp(BENCH, MAX_SLOTS - 1);
                    }
                }
            }
        }
        BENCH
    }

    /// May player q put another Pokémon onto the Bench?
    #[inline]
    pub fn bench_room(&self, pool: &Pool, q: usize) -> bool {
        (self.p[q].n as usize) < 1 + self.bench_max(pool, q)
    }

    /// Bench a Pokémon from hand/deck during its owner's turn (Risky Ruins etc.).
    fn bench_from_effect(&mut self, pool: &Pool, q: usize, c: u16) {
        // [R5 P5] F48: a fossil Item goes onto the Bench as its Pokémon twin
        let c = if pool.feat.fossils && pool.card(c).play_as != NONE_ID { pool.card(c).play_as } else { c };
        let before = self.p[q].n;
        if !self.bench_room(pool, q) {
            self.p[q].discard.push(c);
            return;
        }
        self.put_in_play(q, c, self.turn);
        if self.p[q].n > before {
            let s = self.p[q].n as usize - 1;
            for e in self.stadium_effects(pool) {
                if let Effect::BenchPenalty { amount, ref filter } = *e {
                    if self.pmatch(pool, filter, q, s) {
                        self.p[q].slots[s].damage += amount;
                    }
                }
            }
        }
    }

    /// Switch q's Active with Benched slot b (gust, switch, retreat): the new Active has no
    /// Special Conditions; during its owner's turn it "moved up" (F03 SelfMovedUp).
    fn swap_active(&mut self, q: usize, b: usize) {
        // ---- R5 P3 ----
        let turn = self.turn;
        let mine = q == self.cur as usize;
        let pl = &mut self.p[q];
        if b == 0 || b >= pl.n as usize {
            return;
        }
        pl.slots.swap(0, b);
        pl.status = 0;
        if mine {
            pl.slots[0].up_turn = turn;
        }
        // effects of attacks end when the Pokémon moves to the Bench (F06)
        pl.slots[b].clear_attack_effects();
        let down = pl.slots[b].uid.wrapping_add(1);
        let up = pl.slots[0].uid.wrapping_add(1);
        if mine {
            self.down_uid = down;
            self.up_uid = up;
        }
    }

    /// Recompute energy units of a slot (depends on the Pokémon, e.g. Prism Energy).
    fn recount(&mut self, pool: &Pool, q: usize, s: usize) {
        if pool.feat.energy_mod {
            self.recount_mod(pool, q, s);
        } else {
            let sl = &mut self.p[q].slots[s];
            let basic = pool.card(sl.top()).stage == 0;
            sl.ecount = [0; N_TYPES];
            sl.eany = 0;
            sl.etotal = 0;
            for k in 0..sl.n_energy as usize {
                let d = pool.card(sl.energy[k]);
                if d.any_if_basic && basic {
                    sl.eany += 1;
                    sl.etotal += 1;
                } else {
                    for t in 0..N_TYPES {
                        sl.ecount[t] += d.provides[t];
                    }
                    sl.eany += d.provides_any;
                    sl.etotal += d.provides_total + d.provides_any;
                }
            }
        }
        if s == 0 && pool.any_status_immune {
            self.cure_if_immune(pool, q);
        }
    }

    /// F21 recount: `attach_only` cards on a wrong holder are discarded; conditional provision
    /// (`provides_if`), flexible units (`provides_flex`) and the player's PassiveEnergyBoost (`Player.e_boost`).
    fn recount_mod(&mut self, pool: &Pool, q: usize, s: usize) {
        // "If this card is attached to anything other than …, discard this card."
        loop {
            let sl = &self.p[q].slots[s];
            let bad = (0..sl.n_energy as usize).find(|&k| pool.card(sl.energy[k]).attach_only.as_ref().map_or(false, |f| !self.pmatch(pool, f, q, s)));
            match bad {
                Some(k) => {
                    let pl = &mut self.p[q];
                    let sl = &mut pl.slots[s];
                    let c = sl.energy[k];
                    sl.n_energy -= 1;
                    sl.energy[k] = sl.energy[sl.n_energy as usize];
                    pl.discard.push(c);
                }
                None => break,
            }
        }
        let boost = match Game::eff_at(pool, self.p[q].e_boost) {
            Some(&Effect::PassiveEnergyBoost { filter, provides_each }) => Some((filter, provides_each)),
            _ => None,
        };
        let sl = self.p[q].slots[s];
        let n = sl.n_energy as usize;
        let n_special = sl.energy[..n].iter().filter(|&&c| !pool.card(c).basic_energy).count();
        let (mut ec, mut any, mut tot, mut fm, mut fnn) = ([0u8; N_TYPES], 0u8, 0u8, [0u16; 2], [0u8; 2]);
        for &c in &sl.energy[..n] {
            let d = pool.card(c);
            let other_special = n_special > (!d.basic_energy) as usize;
            let (mut pr, mut t, mut a, fl) = energy_units(pool, sl.top(), c, other_special);
            if let Some(pi) = &d.provides_if {
                if let Some(cond) = &pi.cond {
                    if pi.holder.as_ref().map_or(true, |f| self.pmatch(pool, f, q, s)) && (!pi.other_special || other_special) && self.cond(pool, q, s, cond) {
                        pr = pi.provides;
                        t = pi.provides_total + pi.provides_any;
                        a = pi.provides_any;
                    }
                }
            }
            if let Some((f, each)) = boost {
                if self.cmatch_r(pool, f, c) {
                    for x in pr.iter_mut() {
                        if *x > 0 {
                            t = t + each - *x;
                            *x = each;
                        }
                    }
                }
            }
            for k in 0..N_TYPES {
                ec[k] += pr[k];
            }
            any += a;
            tot += t;
            if fl.1 > 0 {
                let k = if fm[0] == 0 || fm[0] == fl.0 { 0 } else { 1 };
                fm[k] = fl.0;
                fnn[k] += fl.1;
            }
        }
        let sl = &mut self.p[q].slots[s];
        sl.ecount = ec;
        sl.eany = any;
        sl.etotal = tot;
        sl.flex_m = fm;
        sl.flex_n = fnn;
    }

    /// The working PassiveEnergyBoost of player q (the first one found), and the prize comparison read by
    /// conditional energy (F21).
    fn energy_state(&self, pool: &Pool, q: usize) -> (EffRef, bool) {
        let mut boost = EffRef::NONE;
        for s in 0..self.p[q].n as usize {
            let top = self.p[q].slots[s].top();
            if pool.pf(top) & pf::ENERGY_BOOST == 0 {
                continue;
            }
            let Some(ab) = &pool.card(top).ability else { continue };
            if !ab.has_trigger(Trigger::Passive) {
                continue;
            }
            if let Some(i) = ab.effects.iter().position(|e| matches!(e, Effect::PassiveEnergyBoost { .. })) {
                if self.passive_on(pool, q, s).is_some() {
                    boost = EffRef { card: top, list: 1, idx: i as u8 };
                    break;
                }
            }
        }
        (boost, self.p[q].prizes.len() > self.p[1 - q].prizes.len())
    }

    /// Recount every Pokémon of a player whose game-wide energy state changed (F21; after every step).
    fn refresh_energy(&mut self, pool: &Pool) {
        for q in 0..2 {
            let st = self.energy_state(pool, q);
            if st != (self.p[q].e_boost, self.p[q].e_more) {
                self.p[q].e_boost = st.0;
                self.p[q].e_more = st.1;
                for s in 0..self.p[q].n as usize {
                    self.recount(pool, q, s);
                }
            }
        }
    }

    /// Can q's Active not be affected by this Special Condition bit right now (F05)?
    pub fn status_immune(&self, pool: &Pool, q: usize, bit: u8) -> bool {
        if !pool.any_status_immune {
            return false;
        }
        let pl = &self.p[q];
        if pl.n == 0 || pl.need_active {
            return false;
        }
        let sl = &pl.slots[0];
        // ---- R5 P5 ---- a fossil twin (F48); a Tool's ToolStatusImmune (F52)
        if pool.feat.is_twin(sl.top()) && pool.card(sl.top()).no_status {
            return true;
        }
        if pool.feat.tool_status && self.attached_effects(pool, q, sl).any(|e| matches!(*e, Effect::ToolStatusImmune { statuses } if statuses & bit != 0)) {
            return true;
        }
        for e in self.stadium_effects(pool) {
            if let Effect::NoStatus { ref filter, has_energy } = *e {
                if self.pmatch(pool, filter, q, 0) && (!has_energy || sl.n_energy > 0) {
                    return true;
                }
            }
        }
        for &c in &sl.energy[..sl.n_energy as usize] {
            if let Some(f) = &pool.card(c).status_immune {
                if self.pmatch(pool, f, q, 0) {
                    return true;
                }
            }
        }
        if let Some(ab) = self.passive_on(pool, q, 0) {
            for e in &ab.effects {
                if let Effect::PassiveStatusImmune { statuses } = *e {
                    if statuses & bit != 0 {
                        return true;
                    }
                }
            }
        }
        false
    }

    /// The Active recovers from the Special Conditions it is immune to (F05).
    fn cure_if_immune(&mut self, pool: &Pool, q: usize) {
        let st = self.p[q].status;
        if st == 0 {
            return;
        }
        let mut keep = st;
        for bit in [POISON, BURN, ASLEEP, PARA, CONF] {
            if st & bit != 0 && self.status_immune(pool, q, bit) {
                keep &= !bit;
            }
        }
        self.p[q].status = keep;
    }

    // ------------------------------------------------- effect immunity (F19)

    /// Source of the effect list `er` for effect prevention: `fx::ATTACK`, `fx::ABILITY`, else the kind of
    /// the card (`fx::ITEM` / `SUPPORTER` / `TOOL` / `STADIUM` / `ENERGY`; 0 = none, e.g. `EffRef::NONE`).
    /// Item / Supporter kinds can be prevented (R5 P5, F52, `FX_GATED`); Tool / Stadium / Energy sources never are.
    #[inline]
    pub fn fx_kind(pool: &Pool, er: EffRef) -> u8 {
        if is_attack_list(er.list) {
            fx::ATTACK
        } else if er.list == 1 {
            fx::ABILITY
        } else if er.card == NONE {
            0
        } else {
            match pool.card(er.card).kind {
                Kind::Item => fx::ITEM,
                Kind::Supporter => fx::SUPPORTER,
                Kind::Tool => fx::TOOL,
                Kind::Stadium => fx::STADIUM,
                Kind::Energy => fx::ENERGY,
                Kind::Pokemon => 0,
            }
        }
    }

    /// The Pokémon attacking now for player `by` (the attack's attacker, else `by`'s Active).
    #[inline]
    pub fn attacker_card(&self, by: usize) -> u16 {
        if self.atk.active && by == self.cur as usize && self.atk.attacker != NONE {
            self.atk.attacker
        } else if self.p[by].n > 0 && !self.p[by].need_active {
            self.p[by].slots[0].top()
        } else {
            NONE
        }
    }

    /// Are effects of `by`'s attacks (`kind` = fx::ATTACK, by the Pokémon `src`) / abilities (fx::ABILITY)
    /// prevented on q's slot s? Damage is not an effect (`dmg_blocked`).
    pub fn fx_blocked(&self, pool: &Pool, by: usize, kind: u8, src: u16, q: usize, s: usize) -> bool {
        // ---- R5 P5: Item / Supporter sources can be prevented too (F52); Tool / Stadium / Energy never ----
        if kind & FX_GATED == 0 || by == q || !pool.feat.fx_shield || s >= self.p[q].n as usize {
            return false;
        }
        let sl = &self.p[q].slots[s];
        let src_ok = |f: FRef| src == NONE || self.pmatch_attacker_r(pool, f, by, src);
        if kind == fx::ATTACK {
            if sl.shield_turn == self.turn && self.turn > 0 && sl.shield_flags & sh::FX != 0 && src_ok(self.shield_attacker(pool, sl)) {
                return true;
            }
            if sl.energy[..sl.n_energy as usize].iter().any(|&c| pool.card(c).prevent_effects && self.holder_at(pool, c, q, s)) {
                return true;
            }
            if self.bench_shield(pool, q, s, true) {
                return true;
            }
            for t in 0..self.p[q].n as usize {
                if pool.pf(self.p[q].slots[t].top()) & pf::PREVENT_ALL == 0 {
                    continue;
                }
                if let Some(ab) = self.passive_on(pool, q, t) {
                    if ab.effects.iter().any(|e| matches!(*e, Effect::PassivePreventEffectsAll { filter } if self.pmatch_r(pool, filter, q, s))) {
                        return true;
                    }
                }
            }
        }
        if let Some(ab) = if pool.pf(sl.top()) & pf::PREVENT != 0 { self.passive_on(pool, q, s) } else { None } {
            for e in &ab.effects {
                if let Effect::PassivePreventEffects { from, attacker, .. } = *e {
                    if from & kind != 0 && (kind != fx::ATTACK || src_ok(attacker)) {
                        return true;
                    }
                }
            }
        }
        // ---- R5 P5 ---- "prevent all effects of that card done to all of your Pokémon" (F52 Wide Wall)
        for t in 0..if pool.feat.fx_all_mine { self.p[q].n as usize } else { 0 } {
            if t == s || pool.pf(self.p[q].slots[t].top()) & pf::PREVENT == 0 {
                continue;
            }
            if let Some(ab) = self.passive_on(pool, q, t) {
                for e in &ab.effects {
                    if let Effect::PassivePreventEffects { from, attacker, all_mine: true } = *e {
                        if from & kind != 0 && (kind != fx::ATTACK || src_ok(attacker)) {
                            return true;
                        }
                    }
                }
            }
        }
        false
    }

    /// The attacker filter of slot `sl`'s shield (`FRef::NONE` = every attacker).
    #[inline]
    fn shield_attacker(&self, pool: &Pool, sl: &Slot) -> FRef {
        match Game::eff_at(pool, sl.shield_ref) {
            Some(&Effect::Shield { attacker, .. }) | Some(&Effect::ShieldTarget { attacker, .. }) => attacker,
            _ => FRef::NONE,
        }
    }

    /// May an effect from source `kind` used by player `by` affect player t's slot s?
    #[inline]
    fn fx_ok(&self, pool: &Pool, kind: u8, by: usize, t: usize, s: usize) -> bool {
        t == by || kind & FX_GATED == 0 || !pool.feat.fx_shield || !self.fx_blocked(pool, by, kind, self.attacker_src(kind, by), t, s)
    }

    /// The source Pokémon read by attacker filters: the attacker for attacks, none for abilities.
    #[inline]
    fn attacker_src(&self, kind: u8, by: usize) -> u16 {
        if kind == fx::ATTACK {
            self.attacker_card(by)
        } else {
            NONE
        }
    }

    /// May an effect from source `kind` used by player `by` put damage counters on player t's slot s
    /// (effect prevention, and Battle Cage's NoBenchCounters for the Bench)?
    #[inline]
    fn counters_ok(&self, pool: &Pool, kind: u8, by: usize, t: usize, s: usize) -> bool {
        self.fx_ok(pool, kind, by, t, s) && !(pool.feat.no_bench_counters && kind & fx::PK != 0 && t != by && (s > 0 || self.p[t].need_active) && self.no_bench_counters(pool))
    }

    #[inline]
    fn no_bench_counters(&self, pool: &Pool) -> bool {
        self.stadium_effects(pool).iter().any(|e| matches!(e, Effect::NoBenchCounters))
    }

    /// Is the damage of the current attack of player p to player q's slot s prevented by a shield /
    /// immunity on it (F19 step 5 prevention)? `src` = the attacking card.
    pub fn dmg_shielded(&self, pool: &Pool, q: usize, s: usize, src: u16) -> bool {
        let sl = &self.p[q].slots[s];
        if sl.shield_turn == self.turn && self.turn > 0 && sl.shield_flags & sh::DMG != 0 && self.pmatch_attacker_r(pool, self.shield_attacker(pool, sl), 1 - q, src) && !matches!(Game::eff_at(pool, sl.shield_ref), Some(Effect::Shield { max_damage: 1.., .. })) {
            return true;
        }
        if let Some(ab) = self.passive_on(pool, q, s) {
            if ab.effects.iter().any(|e| matches!(e, Effect::PassiveImmune { filter } if self.pmatch_attacker(pool, filter, 1 - q, src))) {
                return true;
            }
        }
        false
    }

    // ------------------------------------------------- costs (F20)

    /// The cost of q's slot s's attack i right now: (cost by type, "n Energy of any type less").
    pub fn attack_cost(&self, pool: &Pool, q: usize, s: usize, i: usize) -> ([u8; N_TYPES], u8) {
        self.attack_cost_of(pool, q, s, self.p[q].slots[s].top(), i)
    }

    /// The cost of attack i of card `card` used by q's slot s (Memory Helix pays a Benched Pokémon's attack).
    pub fn attack_cost_of(&self, pool: &Pool, q: usize, s: usize, card: u16, i: usize) -> ([u8; N_TYPES], u8) {
        let sl = &self.p[q].slots[s];
        let d = pool.card(card);
        let atk = &d.attacks[i];
        let mut cost = atk.cost;
        if !pool.feat.cost_mod {
            return (cost, 0);
        }
        if let Some(c) = &atk.free_if {
            if self.cond(pool, q, s, c) {
                return ([0; N_TYPES], 0);
            }
        }
        // [R5 P1] `cost_if`: the cost while the condition holds (as a CostSet)
        if let Some(ci) = &atk.cost_if {
            if self.cond(pool, q, s, &ci.cond) {
                cost = ci.cost;
            }
        }
        let (mut plus, mut minus, mut any_less) = (0i32, 0i32, 0u8);
        // [R5 P1] "ignore all Colorless" (`CostLess{n >= 99}`): applied after every addition
        let mut no_colorless = false;
        let name_ok = |n: &Option<Name32>| n.map_or(true, |n| Name32::new(&atk.name) == n);
        if let Some(ab) = if pool.pf(sl.top()) & pf::COST != 0 { self.passive_on(pool, q, s) } else { None } {
            for e in &ab.effects {
                match *e {
                    Effect::CostSet { ref attack, cost: c } if name_ok(attack) => cost = c,
                    Effect::CostLess { ref attack, n, per } if name_ok(attack) => match per {
                        _ if n >= 99 => no_colorless = true,
                        // Blood Moon: n + 1 per Prize the opponent has taken
                        Some(CostPer::OppPrizesTaken) => minus += n as i32 + 6 - self.p[1 - q].prizes.len() as i32,
                        // F32: n × count
                        Some(CostPer::Count(ref c)) => minus += n as i32 * self.count(pool, q, s, c).max(0),
                        None => minus += n as i32,
                    },
                    _ => {}
                }
            }
        }
        // [R5 P1] GAP-A: the opponent's passives that make this attacker's attacks cost more
        if pool.feat.opp_cost {
            let o = 1 - q;
            for r in 0..self.p[o].n as usize {
                if pool.pf(self.p[o].slots[r].top()) & pf::OPP_COST == 0 {
                    continue;
                }
                if let Some(ab) = self.passive_on(pool, o, r) {
                    for e in &ab.effects {
                        if let Effect::PassiveOppCost { delta, filter } = *e {
                            if self.pmatch_r(pool, filter, q, s) {
                                if delta > 0 {
                                    plus += delta as i32;
                                } else {
                                    minus -= delta as i32;
                                }
                            }
                        }
                    }
                }
            }
        }
        for e in self.stadium_effects(pool) {
            if let Effect::StadiumCost { delta, filter } = *e {
                if self.pmatch_r(pool, filter, q, s) {
                    if delta > 0 {
                        plus += delta as i32;
                    } else {
                        minus -= delta as i32;
                    }
                }
            }
        }
        for e in self.attached_effects(pool, q, sl) {
            if let Effect::ToolCost { delta, symbol, ref cond } = *e {
                if cond.as_ref().map_or(true, |c| self.cond(pool, q, s, c)) {
                    match symbol {
                        CostSym::Any if delta < 0 => any_less += (-delta) as u8,
                        _ if delta > 0 => plus += delta as i32,
                        _ => minus -= delta as i32,
                    }
                }
            }
        }
        if sl.cost_up_turn == self.turn && self.turn > 0 {
            plus += sl.cost_up_atk as i32;
        }
        cost[COLORLESS] = if no_colorless { 0 } else { (cost[COLORLESS] as i32 + plus - minus).clamp(0, 30) as u8 };
        (cost, any_less)
    }

    /// Energy units q's slot s still misses to use attack i (F20 cost modifiers; "any type less" picks the
    /// best symbol to drop).
    pub fn attack_missing(&self, pool: &Pool, q: usize, s: usize, i: usize) -> u8 {
        self.attack_missing_of(pool, q, s, self.p[q].slots[s].top(), i)
    }

    /// `attack_missing` for attack i of card `card` paid by q's slot s.
    pub fn attack_missing_of(&self, pool: &Pool, q: usize, s: usize, card: u16, i: usize) -> u8 {
        let sl = &self.p[q].slots[s];
        if !pool.feat.cost_mod {
            return slot_missing(sl, &pool.card(card).attacks[i].cost);
        }
        let (mut cost, any_less) = self.attack_cost_of(pool, q, s, card, i);
        for _ in 0..any_less {
            let mut best: Option<(u8, usize)> = None;
            for t in 0..N_TYPES {
                if cost[t] > 0 {
                    cost[t] -= 1;
                    let m = slot_missing(sl, &cost);
                    cost[t] += 1;
                    if best.map_or(true, |(bm, _)| m < bm) {
                        best = Some((m, t));
                    }
                }
            }
            if let Some((_, t)) = best {
                cost[t] -= 1;
            }
        }
        slot_missing(sl, &cost)
    }

    fn cure_both(&mut self, pool: &Pool) {
        if pool.any_status_immune {
            self.cure_if_immune(pool, 0);
            self.cure_if_immune(pool, 1);
        }
    }

    fn attach_energy(&mut self, pool: &Pool, q: usize, s: usize, c: u16) {
        // ---- R5 P5 ----
        let d = pool.card(c);
        if d.kind == Kind::Tool {
            // F51: an Attach of a Pokémon Tool (the recipient rules let only a Pokémon without a Tool get it)
            // [FINAL C] a second Tool where Multi Adapter allows it
            if self.tool_room(pool, q, s) {
                self.p[q].slots[s].add_tool(c);
            } else {
                self.p[q].discard.push(c);
            }
            return;
        }
        if pool.feat.hand_on_attach && !d.on_attach.is_empty() && self.choice.zone == Src::Hand && matches!(self.phase, Phase::Choose(_)) && !self.atk.active {
            // F51 rule fix: "when you attach this card from your hand" also when an effect attaches it from the hand;
            // its on_attach runs once the attaching effect list is done (`p5_after_step`)
            self.onattach_card = c;
            self.onattach_uid = self.p[q].slots[s].uid;
            self.onattach_p = q as u8;
        }
        let pl = &mut self.p[q];
        let sl = &mut pl.slots[s];
        if sl.n_energy as usize >= MAX_ENERGY {
            pl.discard.push(c);
            return;
        }
        sl.energy[sl.n_energy as usize] = c;
        sl.n_energy += 1;
        self.recount(pool, q, s);
    }

    fn remove_energy(&mut self, pool: &Pool, q: usize, s: usize, k: usize) -> u16 {
        let pl = &mut self.p[q];
        let sl = &mut pl.slots[s];
        let c = sl.energy[k];
        sl.n_energy -= 1;
        sl.energy[k] = sl.energy[sl.n_energy as usize];
        self.recount(pool, q, s);
        c
    }

    /// Index of the last attached copy of card `c` (picks are by card id; equal ids are equivalent).
    #[inline]
    fn energy_index(&self, q: usize, s: usize, c: u16) -> Option<usize> {
        let sl = &self.p[q].slots[s];
        (0..sl.n_energy as usize).rev().find(|&k| sl.energy[k] == c)
    }

    fn discard_energy(&mut self, pool: &Pool, q: usize, s: usize, k: usize) {
        let uid = self.p[q].slots[s].uid;
        let c = self.remove_energy(pool, q, s, k);
        self.energy_discarded(pool, q, uid, c);
    }

    /// Energy card c, just removed from q's Pokémon with Slot.uid `uid`, goes to the discard pile. Boomerang
    /// Energy discarded by an effect of its holder's attack is remembered for re-attaching (F23).
    fn energy_discarded(&mut self, pool: &Pool, q: usize, uid: u8, c: u16) {
        // ---- R5 P5 ----
        if pool.feat.boomerang_hand && self.atk.active && q == self.cur as usize && uid == self.atk.uid && pool.card(c).boomerang_hand {
            // F52 Nitro Fire Energy: discarded by an effect of its holder's attack (holder rule `holder`) -> the hand
            let pl = &self.p[q];
            if let Some(s) = (0..pl.n as usize).find(|&s| pl.slots[s].uid == uid) {
                if self.holder_at(pool, c, q, s) {
                    self.p[q].hand.push(c);
                    self.reveal_in_hand(q, c);
                    return;
                }
            }
        }
        self.p[q].discard.push(c);
        if pool.feat.boomerang && self.atk.active && q == self.cur as usize && uid == self.atk.uid && pool.card(c).boomerang && (self.atk.n_boomer as usize) < 2 {
            self.atk.boomer[self.atk.n_boomer as usize] = c;
            self.atk.n_boomer += 1;
        }
    }

    fn inflict(&mut self, pool: &Pool, q: usize, st: Status) {
        if self.p[q].n == 0 || self.p[q].need_active || self.status_immune(pool, q, st.bit()) {
            return;
        }
        if st == Status::Poisoned {
            // [R5 P2, F38] a new Poisoning replaces the old amount
            self.p[q].poison_n = 0;
        }
        // ---- FINAL A ---- a new Confusion places the normal 3 counters (unless `Status{counters}` sets more)
        if st == Status::Confused {
            self.p[q].conf_n = 0;
        }
        let s = &mut self.p[q].status;
        match st {
            Status::Poisoned => *s |= POISON,
            Status::Burned => *s |= BURN,
            Status::Asleep => *s = (*s & (POISON | BURN)) | ASLEEP,
            Status::Paralyzed => *s = (*s & (POISON | BURN)) | PARA,
            Status::Confused => *s = (*s & (POISON | BURN)) | CONF,
        }
    }

    /// Heal q's slot s; a heal of at least 10 marks it "healed this turn".
    fn heal(&mut self, pool: &Pool, q: usize, s: usize, amount: u16) {
        // ---- R5 P3 ----
        // "Your opponent's Active Pokémon can't be healed" (PassiveNoHeal, F42)
        if pool.feat.locks2 && s == 0 && !self.p[q].need_active && self.has_passive(pool, 1 - q, |e| matches!(e, Effect::PassiveNoHeal { .. })) {
            return;
        }
        // ---- R5 P5 ----
        // ---- FINAL A ---- Legendary Trench: "double the amount of damage healed"
        let amount = if pool.feat.heal_mult { amount.saturating_mul(self.heal_factor(pool)) } else { amount };
        let turn = self.turn;
        let sl = &mut self.p[q].slots[s];
        let before = sl.damage;
        sl.damage = sl.damage.saturating_sub(amount);
        if before - sl.damage >= 10 {
            sl.healed_turn = turn;
        }
    }

    fn evolve_slot(&mut self, pool: &Pool, q: usize, s: usize, c: u16) {
        let turn = self.turn;
        // [R5 P3] Dizzying Valley: Confusion stays when it evolves
        let keep = if pool.feat.locks2 && self.keep_confusion(pool) { self.p[q].status & CONF } else { 0 };
        let pl = &mut self.p[q];
        let sl = &mut pl.slots[s];
        if (sl.depth as usize) < 3 {
            sl.stack[sl.depth as usize] = c;
            sl.depth += 1;
        } else {
            pl.discard.push(c);
        }
        sl.entered = turn;
        sl.clear_attack_effects();
        if s == 0 {
            pl.status = keep;
        }
        self.recount(pool, q, s);
    }

    /// [R5 P3] A KeepConfusion Stadium is in play (Dizzying Valley).
    #[inline]
    fn keep_confusion(&self, pool: &Pool) -> bool {
        self.stadium_effects(pool).iter().any(|e| matches!(e, Effect::KeepConfusion))
    }


    #[inline]
    fn group_used(&self, q: usize, g: u16) -> bool {
        g != 0 && self.p[q].groups_used[..self.p[q].n_groups as usize].contains(&g)
    }

    fn use_group(&mut self, q: usize, g: u16) {
        if g != 0 && !self.group_used(q, g) {
            let pl = &mut self.p[q];
            if (pl.n_groups as usize) < pl.groups_used.len() {
                pl.groups_used[pl.n_groups as usize] = g;
                pl.n_groups += 1;
            }
        }
    }

    #[inline]
    fn reset_registers(&mut self) {
        self.n_sel = 0;
        self.x = 0;
        self.ptypes = 0;
    }

    pub fn cond(&self, pool: &Pool, p: usize, target: usize, c: &Cond) -> bool {
        let me = &self.p[p];
        let op = &self.p[1 - p];
        let opp_active = op.n > 0 && !op.need_active;
        match *c {
            Cond::MyPrizesEq { n } => me.prizes.len() == n as usize,
            Cond::MyPrizesLe { n } => me.prizes.len() <= n as usize,
            Cond::OppPrizesEq { n } => op.prizes.len() == n as usize,
            Cond::OppPrizesLe { n } => op.prizes.len() <= n as usize,
            Cond::MorePrizesThanOpp => me.prizes.len() > op.prizes.len(),
            Cond::KoLastTurn { by_attack } => {
                if by_attack {
                    me.ko_last_by_atk != 0
                } else {
                    me.ko_last_turn
                }
            }
            Cond::LastCardInHand => me.hand.len() <= 1,
            Cond::TargetIsType { etype } => target < me.n as usize && pool.card(me.slots[target].top()).ptype == etype,
            Cond::HaveTera => me.in_play().iter().any(|s| pool.card(s.top()).has(tag::TERA)),
            Cond::OppBenchGe { n } => op.n as usize > n as usize,
            Cond::ActiveEnergyGe { n } => me.n > 0 && me.slots[0].etotal >= n,
            Cond::SelfActive => target == 0 && !me.need_active,
            Cond::SelfDamaged => target < me.n as usize && me.slots[target].damage > 0,
            Cond::SelfCountersGe { n } => target < me.n as usize && me.slots[target].damage >= n as u16 * 10,
            Cond::KoLastTurnMatch { ref filter, by_attack } => {
                me.ko_last_cards.iter().enumerate().any(|(k, &c)| c != NONE && (!by_attack || me.ko_last_by_atk & (1 << k) != 0) && self.cmatch(pool, filter, c))
            }
            Cond::Heads => self.last_coin,
            Cond::Tails => !self.last_coin,
            Cond::SelfEnergyGe { n } => target < me.n as usize && me.slots[target].etotal >= n,
            Cond::SelfHasSpecialEnergy => target < me.n as usize && me.slots[target].energy[..me.slots[target].n_energy as usize].iter().any(|&c| !pool.card(c).basic_energy),
            Cond::StadiumInPlay => self.stadium != NONE,
            Cond::OppActiveEx => opp_active && pool.card(op.slots[0].top()).has(tag::EX),
            Cond::OppActiveTera => opp_active && pool.card(op.slots[0].top()).has(tag::TERA),
            Cond::OppActiveStage { n } => opp_active && pool.card(op.slots[0].top()).stage == n,
            Cond::OppActiveEvolution => opp_active && pool.card(op.slots[0].top()).stage > 0,
            Cond::OppActiveType { etype } => opp_active && pool.card(op.slots[0].top()).ptype == etype,
            Cond::OppActiveHasAbility => opp_active && pool.card(op.slots[0].top()).ability.is_some(),
            Cond::OppActiveDamaged => opp_active && op.slots[0].damage > 0,
            Cond::OppPrizesGe { n } => op.prizes.len() >= n as usize,
            Cond::HandHas { n, ref filter } => me.hand.as_slice().iter().filter(|&&c| self.cmatch(pool, filter, c)).take(n as usize).count() >= n as usize,
            Cond::DiscardHas { n, ref filter } => me.discard.as_slice().iter().filter(|&&c| self.cmatch(pool, filter, c)).take(n as usize).count() >= n as usize,
            Cond::InPlayHas { n, ref filter } => (0..me.n as usize).filter(|&s| self.pmatch(pool, filter, p, s)).take(n as usize).count() >= n as usize,
            Cond::SelfHasEnergy { etype } => target < me.n as usize && me.slots[target].ecount[etype as usize] > 0,
            Cond::MyDeckGe { n } => me.deck.len() >= n as usize,
            Cond::ActiveMatch { ref filter } => me.n > 0 && !me.need_active && self.pmatch(pool, filter, p, 0),
            Cond::BenchHas { n, ref filter } => {
                let lo = if me.need_active { 0 } else { 1 };
                (lo.min(me.n as usize)..me.n as usize).filter(|&s| self.pmatch(pool, filter, p, s)).take(n as usize).count() >= n as usize
            }
            Cond::AllInPlay { ref filter } => (0..me.n as usize).all(|s| self.pmatch(pool, filter, p, s)),
            Cond::MyFirstTurn => (self.turn == 1 && self.first as usize == p) || (self.turn == 2 && self.first as usize != p),
            Cond::WentFirst => self.first as usize == p,
            Cond::OppActiveCountersEq { n } => opp_active && op.slots[0].damage == n as u16 * 10,
            Cond::OppDiscardHas { n, ref filter } => op.discard.as_slice().iter().filter(|&&c| self.cmatch(pool, filter, c)).take(n as usize).count() >= n as usize,
            Cond::PlayedSupporter { ref filter } => me.supporter_card != NONE && self.cmatch(pool, filter, me.supporter_card),
            Cond::SelfMovedUp => target == 0 && !me.need_active && me.n > 0 && me.slots[0].up_turn == self.turn,
            Cond::SelfHealed => target < me.n as usize && me.slots[target].healed_turn == self.turn,
            Cond::SharedTypeInPlay => {
                let mask = |pl: &Player| pl.in_play().iter().fold(0u16, |m, s| m | 1 << pool.card(s.top()).ptype as u16);
                mask(me) & mask(op) != 0
            }
            Cond::AllyAttackedLastTurn { ref filter } => {
                me.last_atk_card != NONE
                    && self.turn >= 2
                    && me.last_atk_turn == self.turn - 2
                    && self.cmatch(pool, filter, me.last_atk_card)
                    && (target >= me.n as usize || me.slots[target].uid != me.last_atk_uid)
                    && me.in_play().iter().any(|s| s.uid == me.last_atk_uid)
            }
            Cond::UsedAttackLastTurn { name } | Cond::AnyUsedAttackLastTurn { name } => {
                let any = matches!(c, Cond::AnyUsedAttackLastTurn { .. });
                me.last_atk_card != NONE
                    && self.turn >= 2
                    && me.last_atk_turn == self.turn - 2
                    && (any || (target < me.n as usize && me.slots[target].uid == me.last_atk_uid))
                    && me.last_atk_def != NONE
                    && pool.card(me.last_atk_def).attacks.get(me.last_atk_idx as usize).map_or(false, |a| Name32::new(&a.name) == name)
            }
            Cond::SelfHasCard { ref filter } => {
                target < me.n as usize && {
                    let sl = &me.slots[target];
                    sl.energy[..sl.n_energy as usize].iter().any(|&c| self.cmatch(pool, filter, c)) || sl.tools().iter().any(|&t| t != NONE && self.cmatch(pool, filter, t))
                }
            }
            Cond::SelfHasStatus => target == 0 && !me.need_active && me.status != 0,
            Cond::StadiumIs { ref filter } => self.stadium != NONE && self.cmatch(pool, filter, self.stadium),
            Cond::XGe { n } => self.x >= n,
            Cond::SelHasActive => self.sel[..self.n_sel as usize].contains(&0),
            Cond::BenchSpace => self.bench_room(pool, p),
            Cond::StadiumMine => self.stadium != NONE && self.stadium_owner as usize == p,
            Cond::ToolInPlay => self.p.iter().any(|q| q.in_play().iter().any(|s| s.tool != NONE)),
            Cond::SelfHpLeftLe { n } => target < me.n as usize && self.hp(pool, p, target).saturating_sub(me.slots[target].damage) <= n,
            // ---- R5 P0: declared, evaluated by P1 ----
            // ---- R5 P1 ----
            Cond::Cmp { ref a, op, ref b } => op.test(self.count(pool, p, target, a), self.count(pool, p, target, b)),
            Cond::SelfMatch { ref filter } => target < me.n as usize && self.pmatch(pool, filter, p, target),
            Cond::OppActiveMatch { ref filter } => opp_active && self.pmatch(pool, filter, 1 - p, 0),
            // ---- R5 P2 ----
            Cond::KoByThisAttack => self.atk.ko_hit,
            Cond::WeakToAttacker => {
                // the holder (player p's `target`) vs the Pokémon attacking it now (the opponent's attacker)
                let a = 1 - p;
                let src = self.attacker_card(a);
                target < me.n as usize && src != NONE && self.weakness_of(pool, p, target).map_or(false, |w| self.attacker_types(pool, a, src) & (1 << w as u16) != 0)
            }
            // ---- R5 P3 ----
            // ---- R5 P4 ----
            // ---- R5 P5 ----
        }
    }

    // ------------------------------------------------------------------ legal

    pub fn legal(&self, pool: &Pool, out: &mut ActList) {
        out.clear();
        match self.phase {
            Phase::Over => {}
            Phase::Setup(q) => {
                let pl = &self.p[q as usize];
                let mut seen = Seen::new();
                for (h, &c) in pl.hand.as_slice().iter().enumerate() {
                    // [R5 P3] "you may put it face down in the Active Spot" (Cinderace Explosiveness, F47): any stage,
                    // Active only; the mulligan rule is unchanged
                    if pool.feat.locks2 && pl.n == 0 && !pool.is_basic(c) && pool.card(c).ability.as_ref().map_or(false, |a| a.effects.iter().any(|e| matches!(e, Effect::SetupActiveAnyStage))) {
                        if seen.insert(c) {
                            out.push(Action::SetupActive(h as u8));
                        }
                        continue;
                    }
                    if pool.is_basic(c) && seen.insert(c) {
                        if pl.n == 0 {
                            out.push(Action::SetupActive(h as u8));
                        } else if self.bench_room(pool, q as usize) {
                            out.push(Action::SetupBench(h as u8));
                        }
                    }
                }
                if pl.n > 0 {
                    out.push(Action::SetupDone);
                }
            }
            Phase::Promote(q) => {
                for i in 0..self.p[q as usize].n {
                    out.push(Action::Promote(i));
                }
            }
            Phase::Choose(q) => self.legal_choice(pool, q as usize, out),
            Phase::Main => self.legal_main(pool, out),
        }
    }

    fn legal_choice<S: Sink>(&self, pool: &Pool, q: usize, out: &mut S) {
        let ch = &self.choice;
        match ch.kind {
            ChoiceKind::PickCard => {
                let rule = self.pick_rule(pool);
                let mut seen = Seen::new();
                // [perf] `card_ok` is pure: a card id already accepted (in `seen`) or rejected is not re-checked
                let mut rejected = Seen::new();
                let (zone, lo, hi) = self.choice_region();
                for &c in &zone[lo..hi] {
                    if seen.has(c) || rejected.has(c) {
                        continue;
                    }
                    if self.card_ok(pool, &rule, c) {
                        seen.insert(c);
                        out.put(Action::Pick(c));
                        if out.enough() {
                            break;
                        }
                    } else {
                        rejected.insert(c);
                    }
                }
                if ch.picked >= ch.min || out.count() == 0 {
                    out.put(Action::StopPick);
                }
            }
            ChoiceKind::PickEnergy => {
                let sl = &self.p[ch.who as usize].slots[ch.ctx_slot as usize];
                let mut seen = Seen::new();
                for k in 0..sl.n_energy as usize {
                    let c = sl.energy[k];
                    if self.energy_ok(pool, c) && seen.insert(c) {
                        out.put(Action::Pick(c));
                    }
                }
                if ch.picked >= ch.min || out.count() == 0 {
                    out.put(Action::StopPick);
                }
            }
            ChoiceKind::PickSlot => {
                for side in 0..2u8 {
                    if ch.sides & (1 << side) == 0 {
                        continue;
                    }
                    let t = if side == 0 { q } else { 1 - q };
                    for s in ch.lo as usize..self.p[t].n as usize {
                        if self.slot_ok(pool, q, t, s) {
                            out.put(Action::PickSlot(side << 4 | s as u8));
                        }
                    }
                }
                if (ch.picked >= ch.min && ch.purpose != Purpose::AttachRecipient) || out.count() == 0 {
                    out.put(Action::StopPick);
                }
            }
            ChoiceKind::YesNo => {
                out.put(Action::PickOpt(0));
                out.put(Action::PickOpt(1));
            }
            ChoiceKind::PickAmount | ChoiceKind::PickOpt => {
                for k in 0..ch.n_opts.max(1) {
                    out.put(Action::PickOpt(k));
                }
            }
        }
    }

    /// The effect a choice / resume entry points at.
    pub fn eff_at<'a>(pool: &'a Pool, er: EffRef) -> Option<&'a Effect> {
        if er.card == NONE {
            return None;
        }
        Game::effect_list(pool, er.card, er.list).get(er.idx as usize)
    }

    /// The effect that opened the current choice (None for engine-rule choices).
    pub fn choice_effect<'a>(&self, pool: &'a Pool) -> Option<&'a Effect> {
        if self.choice.purpose == Purpose::Effect || self.choice.purpose == Purpose::AttachRecipient {
            Game::eff_at(pool, self.choice.eff)
        } else {
            None
        }
    }

    /// Cards a PickCard choice looks at: (zone, lo, hi).
    pub fn choice_region(&self) -> (&[u16], usize, usize) {
        let pl = &self.p[self.choice.who as usize];
        match self.choice.zone {
            // [R5 P4] `open_pick` stores the Opp* zones as the owner's (`who`) plain zones
            Src::Deck | Src::OppDeck => (pl.deck.as_slice(), 0, pl.deck.len()),
            Src::Discard | Src::OppDiscard => (pl.discard.as_slice(), 0, pl.discard.len()),
            Src::Top | Src::OppTop => {
                let n = pl.deck.len();
                (pl.deck.as_slice(), n.saturating_sub(self.choice.look as usize), n)
            }
            Src::Bottom => (pl.deck.as_slice(), 0, (self.choice.look as usize).min(pl.deck.len())),
            Src::Hand | Src::OppHand => (pl.hand.as_slice(), 0, pl.hand.len()),
        }
    }

    fn pick_rule(&self, pool: &Pool) -> PickRule {
        let ch = &self.choice;
        let who = ch.who as usize;
        let mut r = PickRule { filter: CardFilter::default(), basic_only: false, bench_room: false, candy_root: NONE, evolve_onto: NONE, recipient: true, alt: None, main_left: u8::MAX, alt_left: 0, avoid: 0 };
        if ch.purpose == Purpose::Effect {
            if let Some(e) = Game::eff_at(pool, ch.eff) {
                r.filter = pick_filter(e);
                match *e {
                    Effect::Search { n, alt, n_main, n_alt, exclusive, distinct_types, distinct_from_prev, .. } => {
                        let picked_main = ch.picked - ch.picked_alt;
                        if let Some(f) = pool.f(alt) {
                            r.alt = Some(*f);
                            r.alt_left = if exclusive && picked_main > 0 { 0 } else { n_alt.unwrap_or(n).saturating_sub(ch.picked_alt) };
                        }
                        r.main_left = if exclusive && ch.picked_alt > 0 { 0 } else { n_main.unwrap_or(n).saturating_sub(picked_main) };
                        if distinct_types {
                            r.avoid |= self.ctypes;
                        }
                        if distinct_from_prev {
                            r.avoid |= self.ptypes;
                        }
                    }
                    _ => {}
                }
                match e {
                    Effect::BenchFromDiscard { .. } => r.basic_only = true,
                    Effect::EvolveFromDeck { filter, .. } => {
                        r.filter = pool.f(*filter).copied().unwrap_or_default();
                        let s = ch.ctx_slot as usize;
                        r.evolve_onto = if s < self.p[who].n as usize { pool.card(self.p[who].slots[s].top()).name_id } else { NONE - 1 };
                    }
                    Effect::RareCandy => {
                        let s = ch.ctx_slot as usize;
                        r.candy_root = if s < self.p[who].n as usize { pool.card(self.p[who].slots[s].top()).name_id } else { NONE - 1 };
                    }
                    _ => {}
                }
            }
        }
        match ch.dest {
            Dst::Bench => {
                // [Final B] `any_stage`: Evolution Pokémon too (Familial March)
                r.basic_only = !matches!(self.choice_effect(pool), Some(Effect::Search { any_stage: true, .. }));
                r.bench_room = true;
            }
            Dst::AttachChosen => r.recipient = (0..self.p[who].n as usize).any(|s| self.recipient_ok(pool, who, s)),
            _ => {}
        }
        r
    }

    #[inline]
    fn card_ok(&self, pool: &Pool, r: &PickRule, c: u16) -> bool {
        let d = pool.card(c);
        if (r.basic_only && !d.is_basic() && !self.fossil_to_bench(pool, d)) || !r.recipient {
            return false;
        }
        // [R5 P5] F51: a Pokémon Tool needs a recipient without a Tool
        if d.kind == Kind::Tool && !self.tool_recipient(pool) {
            return false;
        }
        // [R5 P4] GAP-B: "can't be put into your hand or deck from the discard pile" (Neutralization Zone)
        if pool.feat.no_recover && d.no_recover && self.choice.zone == Src::Discard && matches!(self.choice.dest, Dst::Hand | Dst::Deck | Dst::Top | Dst::Bottom) {
            return false;
        }
        let main = r.main_left > 0 && self.cmatch(pool, &r.filter, c);
        if !main && !(r.alt_left > 0 && r.alt.as_ref().map_or(false, |f| self.cmatch(pool, f, c))) {
            return false;
        }
        if r.avoid != 0 && type_mask(d) & r.avoid != 0 {
            return false;
        }
        if r.bench_room && !self.bench_room(pool, self.choice.who as usize) {
            return false;
        }
        // ---- FINAL B ---- `any_stage`: only Pokémon go onto the Bench
        if r.bench_room && !r.basic_only && !d.is_pokemon() {
            return false;
        }
        if r.candy_root != NONE && !(d.is_pokemon() && d.stage == 2 && d.root == r.candy_root) {
            return false;
        }
        if r.evolve_onto != NONE && !(d.is_pokemon() && d.stage > 0 && d.from == r.evolve_onto && !only_by_swap(d)) {
            return false;
        }
        true
    }

    /// [R5 P5] F48: a search putting cards onto the Bench may take a fossil Item (it goes there as its twin).
    #[inline]
    fn fossil_to_bench(&self, pool: &Pool, d: &CardDef) -> bool {
        pool.feat.fossils && d.play_as != NONE_ID && self.choice.dest == Dst::Bench && matches!(self.choice_effect(pool), Some(Effect::Search { .. }))
    }

    /// [R5 P5] F51: for an attach of a Pokémon Tool in the current pick, is there a recipient without a Tool?
    fn tool_recipient(&self, pool: &Pool) -> bool {
        let q = self.choice.who as usize;
        let pl = &self.p[q];
        // [FINAL C] or a second one where Multi Adapter allows it
        let free = |s: usize| s < pl.n as usize && self.tool_room(pool, q, s);
        match self.choice.dest {
            Dst::AttachSelf => free(self.choice.ctx_slot as usize),
            Dst::AttachSel => free(if self.n_sel > 0 { (self.sel[0] & 15) as usize } else { 0 }),
            Dst::AttachChosen => (0..pl.n as usize).any(|s| free(s) && self.recipient_ok(pool, q, s)),
            _ => true,
        }
    }

    fn has_candidate(&self, pool: &Pool) -> bool {
        let rule = self.pick_rule(pool);
        let (zone, lo, hi) = self.choice_region();
        zone[lo..hi].iter().any(|&c| self.card_ok(pool, &rule, c))
    }

    /// May the attached card `c` be picked in the current PickEnergy choice?
    fn energy_ok(&self, pool: &Pool, c: u16) -> bool {
        match self.choice_effect(pool) {
            Some(Effect::OppEnergyDiscard { special_only: true, .. }) => !pool.card(c).basic_energy,
            Some(Effect::MoveBasicEnergy) => pool.card(c).basic_energy,
            Some(Effect::DiscardEnergy { filter, .. } | Effect::MoveEnergy { filter, .. }) => self.cmatch(pool, filter, c),
            _ => true,
        }
    }

    fn any_energy(&self, pool: &Pool) -> bool {
        let sl = &self.p[self.choice.who as usize].slots[self.choice.ctx_slot as usize];
        (0..sl.n_energy as usize).any(|k| self.energy_ok(pool, sl.energy[k]))
    }

    /// Recipient rules of the effect behind an AttachChosen pick (player q's slot s).
    fn recipient_ok(&self, pool: &Pool, q: usize, s: usize) -> bool {
        let pl = &self.p[q];
        if s >= pl.n as usize || (s == 0 && pl.need_active) {
            return false;
        }
        // "This card can only be attached to …" (F21)
        let c = self.choice.pending;
        if c != NONE && pool.card(c).attach_only.as_ref().map_or(false, |f| !self.pmatch(pool, f, q, s)) {
            return false;
        }
        // [R5 P3] DefenderLock{attach_from_hand} (F42)
        if pool.feat.locks2 && c != NONE && self.choice.zone == Src::Hand && self.hand_attach_locked(pool, q, s, c) {
            return false;
        }
        // [R5 P5] F51: a Pokémon Tool goes only to a Pokémon without a Tool
        if c != NONE && pool.card(c).kind == Kind::Tool && !self.tool_room(pool, q, s) {
            return false;
        }
        // ---- FINAL B ---- attaching to the opponent's Pokémon is an effect on it (Mischievous Painting)
        if self.attach_from_opp(pool) && !self.fx_ok(pool, Game::fx_kind(pool, self.choice.eff), 1 - q, q, s) {
            return false;
        }
        match Game::eff_at(pool, self.choice.eff) {
            Some(&Effect::AccelFromDiscard { bench_only, recipient, .. }) => (!bench_only || s > 0) && recipient.map_or(true, |r| pool.card(pl.slots[s].top()).ptype == r),
            Some(&Effect::Attach { to, distinct_targets, each_target, .. }) => {
                self.to_ok(pool, to, q, s) && !(distinct_targets && self.sel[..self.n_sel as usize].contains(&(s as u8))) && !(each_target && self.mhits[s] > 0)
            }
            Some(&Effect::Search { to, .. }) => self.to_ok(pool, to, q, s),
            _ => true,
        }
    }

    /// [R5 P5] `to_ok` outside a choice (`ToWhere::Itself` is not decided here: true).
    #[inline]
    fn attach_to_ok(&self, pool: &Pool, to: AttachTo, q: usize, s: usize) -> bool {
        (match to.wh {
            ToWhere::Bench => s > 0,
            ToWhere::Active => s == 0,
            _ => true,
        }) && self.pmatch_r(pool, to.filter, q, s)
    }

    /// An attach's `to` rules (position + recipient filter) for q's slot s.
    #[inline]
    fn to_ok(&self, pool: &Pool, to: AttachTo, q: usize, s: usize) -> bool {
        (match to.wh {
            ToWhere::Any => true,
            ToWhere::Bench => s > 0,
            ToWhere::Active => s == 0,
            ToWhere::Itself => s == self.choice.ctx_slot as usize,
        }) && self.pmatch_r(pool, to.filter, q, s)
    }

    /// Does q's slot s (relative to the effect's own Pokémon `me`, Sel, and `src` for "Other") satisfy `w`?
    /// `t` is the player the slot belongs to.
    fn eslot_ok(&self, w: ESlot, p: usize, t: usize, s: usize, me: usize, src: Option<(usize, usize)>) -> bool {
        let pl = &self.p[t];
        if s >= pl.n as usize || (s == 0 && pl.need_active) {
            return false;
        }
        let own = t == p;
        match w {
            ESlot::Itself => own && s == me,
            ESlot::OwnAny => own,
            ESlot::OwnBench => own && s > 0,
            ESlot::OwnActive => own && s == 0,
            ESlot::OwnOther => own && src.map_or(s != me, |(st, ss)| !(st == t && ss == s)),
            ESlot::Sel => own && self.n_sel > 0 && self.sel[0] & 0xf0 == 0 && (self.sel[0] & 15) as usize == s,
            ESlot::OppAny => !own,
            ESlot::OppActive => !own && s == 0,
            ESlot::OppBench => !own && s > 0,
            ESlot::OppOther => !own && src.map_or(true, |(st, ss)| !(st == t && ss == s)),
            // [R5 P5] the Pokémon the last HealAll healed (F45)
            ESlot::SelAll => own && self.heal_mask & (1 << s) != 0,
            // ---- FINAL A ---- the Attacking Pokémon (found by uid)
            ESlot::Attacker => !own && t == self.cur as usize && self.attacker_slot() == Some(s),
        }
    }

    /// Number of attached cards on player t's slot s matching `f`.
    #[inline]
    fn matching_energy(&self, pool: &Pool, t: usize, s: usize, f: &CardFilter) -> u8 {
        let sl = &self.p[t].slots[s];
        sl.energy[..sl.n_energy as usize].iter().filter(|&&c| self.cmatch(pool, f, c)).count() as u8
    }

    /// DiscardEnergy / MoveEnergy: may player t's slot s be the holder (F14)? `me` = the effect's own Pokémon.
    /// `kind`: the effect's source (`fx::*`, 0 = a Trainer) for effect prevention on the opponent's Pokémon.
    #[allow(clippy::too_many_arguments)]
    fn de_holder_ok(&self, pool: &Pool, e: &Effect, kind: u8, p: usize, t: usize, s: usize, me: usize) -> bool {
        if !self.fx_ok(pool, kind, p, t, s) {
            return false;
        }
        match *e {
            Effect::DiscardEnergy { who, ref filter, .. } => self.eslot_ok(who, p, t, s, me, None) && self.matching_energy(pool, t, s, filter) > 0,
            Effect::MoveEnergy { from, to, ref filter, .. } => {
                self.eslot_ok(from, p, t, s, me, None) && self.matching_energy(pool, t, s, filter) > 0 && {
                    let rt = if to.opp() { 1 - p } else { p };
                    (0..self.p[rt].n as usize).any(|r| self.eslot_ok(to, p, rt, r, me, Some((t, s))) && self.fx_ok(pool, kind, p, rt, r))
                }
            }
            _ => false,
        }
    }


    /// May the chooser q pick player t's slot s in the current PickSlot choice?
    fn slot_ok(&self, pool: &Pool, q: usize, t: usize, s: usize) -> bool {
        let pl = &self.p[t];
        if s >= pl.n as usize || (s == 0 && pl.need_active) {
            return false;
        }
        let ch = &self.choice;
        if ch.purpose == Purpose::AttachRecipient {
            return self.recipient_ok(pool, t, s);
        }
        let Some(e) = Game::eff_at(pool, ch.eff) else { return true };
        let sl = &pl.slots[s];
        let kind = Game::fx_kind(pool, ch.eff);
        // effects (not damage) of attacks / abilities on the opponent's Pokémon may be prevented (F19)
        let fx = |me: &Game| me.fx_ok(pool, kind, q, t, s);
        let counters = |me: &Game| me.counters_ok(pool, kind, q, t, s);
        let wh_ok = |w: Where| match w {
            Where::Any => true,
            Where::Active => s == 0,
            Where::Bench => s > 0,
        };
        match (e, ch.step) {
            (Effect::Gust | Effect::CoinGust | Effect::GustAndSwitch | Effect::GustChoose, 0) => s > 0 && fx(self),
            (Effect::Attach { .. }, 1) => t == q && self.recipient_ok(pool, t, s),
            (Effect::DiscardEnergy { .. } | Effect::MoveEnergy { .. }, 1) => self.de_holder_ok(pool, e, kind, q, t, s, ch.aux as usize),
            (&Effect::MoveEnergy { to, one_target, .. }, 3) => {
                let (hs, hslot) = ((ch.ctx_slot >> 4) as usize, (ch.ctx_slot & 15) as usize);
                let ht = if hs == 0 { q } else { 1 - q };
                self.eslot_ok(to, q, t, s, ch.aux as usize, Some((ht, hslot))) && fx(self) && (!one_target || self.mhits[s] > 0 || !self.mhits.iter().any(|&h| h > 0))
            }
            (&Effect::DiscardTools { who, .. }, 1) => sl.tool != NONE && fx(self) && who.map_or(true, |w| self.eslot_ok(w, q, t, s, ch.ctx_slot as usize, None)),
            (Effect::ShuffleOwnBench, 1) => s > 0,
            (&Effect::OppEnergyDiscard { special_only, .. }, 0) => (0..sl.n_energy as usize).any(|k| !special_only || !pool.card(sl.energy[k]).basic_energy) && fx(self),
            (Effect::GustAndSwitch | Effect::SwitchSelf, 1) => s > 0,
            (Effect::SwitchOwn { filter }, 1) => s > 0 && self.pmatch(pool, filter, t, s),
            (Effect::MoveBasicEnergy, 1) => s != ch.ctx_slot as usize && (0..sl.n_energy as usize).any(|k| pool.card(sl.energy[k]).basic_energy),
            (&Effect::PlaceCounters { r#where, targets, .. }, 1) => wh_ok(r#where) && !(targets > 1 && self.mhits[s] > 0) && counters(self),
            (&Effect::DistributeCounters { r#where, .. }, 1) => wh_ok(r#where) && counters(self),
            (Effect::MoveCounters { .. }, 1) => sl.damage >= 10,
            (Effect::MoveCounters { .. }, 2) => counters(self),
            // own Bench (F34): only the Tera rule protects ("from the opponent's" shields don't)
            (&Effect::Snipe { filter, .. }, 1) if t == q => s > 0 && !pool.card(sl.top()).has(tag::TERA) && self.pmatch_r(pool, filter, t, s),
            (&Effect::Snipe { filter, .. }, 1) => s > 0 && !self.bench_protected(pool, t, s) && self.pmatch_r(pool, filter, t, s),
            (&Effect::DamageAny { wh, filter, .. }, 1) => wh_ok(wh) && (s == 0 || !self.bench_protected(pool, t, s)) && self.pmatch_r(pool, filter, t, s),
            // ---- round 3 ----
            (&Effect::ToTarget { wh, .. }, 1) => t != q && wh_ok(wh) && (s == 0 || !self.bench_protected(pool, t, s)),
            (&Effect::DamageMulti { wh, distinct, ignore_fx_all, .. }, 1) => {
                t != q && wh_ok(wh) && !(distinct && self.mhits[s] > 0) && (s == 0 || !self.bench_protected_x(pool, t, s, ignore_fx_all))
            }
            (Effect::MultiplyCounters { .. }, 1) => t != q && self.mhits[s] == 0 && counters(self),
            // [FINAL A] `active`: the opponent's Active may be picked too
            (&Effect::ShuffleOppBench { active, .. }, 1) => t != q && (s > 0 || active) && fx(self),
            (&Effect::MoveCountersChoose { from, to, from_filter, .. }, 1) => {
                sl.damage >= 10
                    && self.eslot_ok(from, q, t, s, 0, None)
                    && self.pmatch_r(pool, from_filter, t, s)
                    && fx(self)
                    && {
                        let rt = if to.opp() { 1 - q } else { q };
                        (0..self.p[rt].n as usize).any(|r| self.eslot_ok(to, q, rt, r, 0, Some((t, s))) && self.counters_ok(pool, kind, q, rt, r))
                    }
            }
            (&Effect::MoveCountersChoose { to, .. }, 2) => {
                let (hs, hslot) = ((ch.ctx_slot >> 4) as usize, (ch.ctx_slot & 15) as usize);
                let ht = if hs == 0 { q } else { 1 - q };
                self.eslot_ok(to, q, t, s, 0, Some((ht, hslot))) && counters(self)
            }
            (&Effect::Heal { target: EffTarget::Choose, wh, filter, .. }, 1) => t == q && sl.damage > 0 && wh_ok(wh) && self.pmatch_r(pool, filter, t, s),
            (Effect::MoveAttackerEnergyToBench, 2) => t != q && s > 0 && s != ch.ctx_slot as usize,
            // ---- round 4 ----
            (&Effect::EvolveFromDeck { filter, wh, pokemon, ignore_turn, from, .. }, 1) => {
                t == q && wh_ok(wh) && self.mhits[s] == 0 && self.deck_evolve_ok(pool, q, s, pokemon, ignore_turn) && self.deck_has_evolution(pool, q, s, filter, from)
            }
            (&Effect::Devolve { filter, .. }, 1) => self.devolve_ok(pool, kind, q, t, s, filter),
            // ---- round 5: slot rules of new PickSlot steps ----
            // ---- R5 P1 ----
            // ---- R5 P2 ----
            // ---- R5 P3 ----
            // ---- R5 P4 ----
            (&Effect::KnockOut { r#where: w @ (KoWhere::Choose | KoWhere::LeastHp), .. }, 1) => {
                let me = self.fx_self as usize;
                self.ko_ok(pool, e, ch.eff, q, t, s, me) && (w != KoWhere::LeastHp || self.hp_left(pool, t, s) == self.ko_least_hp(pool, e, ch.eff, q, me))
            }
            (_, Game::USE_TARGET_STEP) => self.use_target_ok(pool, q, ch.eff.card, ch.eff.list, t, s),
            // ---- R5 P5 ----
            // ---- FINAL A ----
            (&Effect::GustFilter { filter, .. }, 0) => t != q && s > 0 && fx(self) && self.pmatch_r(pool, filter, t, s),
            (Effect::BenchToHand, 1) => t == q && s > 0,
            _ => true,
        }
    }

    fn any_slot(&self, pool: &Pool, q: usize) -> bool {
        let ch = &self.choice;
        (0..2usize).any(|side| {
            ch.sides & (1 << side) != 0 && {
                let t = if side == 0 { q } else { 1 - q };
                (ch.lo as usize..self.p[t].n as usize).any(|s| self.slot_ok(pool, q, t, s))
            }
        })
    }

    /// The only legal answer of the current decision, if there is exactly one.
    fn single_option(&self, pool: &Pool) -> Option<Action> {
        let mut c = CountSink(0, Action::StopPick);
        self.legal_choice(pool, self.actor(), &mut c);
        if c.0 == 1 {
            Some(c.1)
        } else {
            None
        }
    }

    /// Apply decisions that have exactly one legal answer (they are not decisions).
    fn settle(&mut self, pool: &Pool) {
        let mut guard = 0;
        while let Phase::Choose(_) = self.phase {
            let Some(a) = self.single_option(pool) else { break };
            self.choose(pool, a);
            guard += 1;
            if guard > 200 {
                break;
            }
        }
    }

    /// The effect list of a Trainer played with `Action::Trainer(_, t)` (modes: t >> 5).
    pub fn trainer_list(d: &CardDef, t: u8) -> (u8, &[Effect]) {
        if d.modes.is_empty() {
            (0, &d.effects)
        } else {
            let m = ((t >> 5) as usize).min(d.modes.len() - 1);
            (MODE_LIST + m as u8, &d.modes[m])
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn trainer_targets(&self, pool: &Pool, p: usize, d: &CardDef, h: u8, target: Target, effects: &[Effect], mode: u8, out: &mut ActList) {
        let pl = &self.p[p];
        let op = &self.p[1 - p];
        let n = pl.n as usize;
        let m = mode << 5;
        // restrictions on which of my Pokémon may be the target
        let own_ok = |s: usize| -> bool {
            let sl = &pl.slots[s];
            d.target_filter.as_ref().map_or(true, |f| self.pmatch(pool, f, p, s))
                && d.target_max_left.map_or(true, |m| self.hp(pool, p, s).saturating_sub(sl.damage) <= m)
                && (!d.target_active || s == 0)
                && sl.n_energy >= d.target_min_energy
        };
        // [R5 P5] F52: the opponent's Pokémon protected from effects of this Item / Supporter aren't targets
        let kind = Game::fx_kind(pool, EffRef { card: d.id, list: 0, idx: 0 });
        let opp_ok = |s: usize| self.fx_ok(pool, kind, p, 1 - p, s);
        match target {
            Target::None => out.push(Action::Trainer(h, m)),
            Target::OppBench => {
                for s in 1..op.n {
                    if d.opp_target_filter.as_ref().map_or(true, |f| self.pmatch(pool, f, 1 - p, s as usize)) && opp_ok(s as usize) {
                        out.push(Action::Trainer(h, s | m));
                    }
                }
            }
            Target::OppToolOrSpecial => {
                for s in 0..op.n as usize {
                    let sl = &op.slots[s];
                    if (sl.tool != NONE || sl.energy[..sl.n_energy as usize].iter().any(|&c| !pool.card(c).basic_energy)) && opp_ok(s) {
                        out.push(Action::Trainer(h, s as u8 | m));
                    }
                }
            }
            Target::OwnPokemon => {
                if n > 1 {
                    for s in 0..n {
                        if own_ok(s) {
                            out.push(Action::Trainer(h, s as u8 | m));
                        }
                    }
                }
            }
            Target::OwnInPlay => {
                for s in 0..n {
                    if own_ok(s) {
                        out.push(Action::Trainer(h, s as u8 | m));
                    }
                }
            }
            Target::OwnBasic => {
                for s in 0..n {
                    if pl.slots[s].depth == 1 && pool.card(pl.slots[s].top()).is_basic() && own_ok(s) {
                        out.push(Action::Trainer(h, s as u8 | m));
                    }
                }
            }
            Target::OppWithEnergy => {
                let special = effects.iter().any(|e| matches!(e, Effect::OppEnergyDiscard { special_only: true, .. }));
                for s in 0..op.n as usize {
                    let sl = &op.slots[s];
                    if (0..sl.n_energy as usize).any(|k| !special || !pool.card(sl.energy[k]).basic_energy) && opp_ok(s) {
                        out.push(Action::Trainer(h, s as u8 | m));
                    }
                }
            }
            Target::OwnBench => {
                for s in 1..pl.n {
                    if own_ok(s as usize) {
                        out.push(Action::Trainer(h, s | m));
                    }
                }
            }
            Target::OwnEvolved => {
                for s in 0..n {
                    if pl.slots[s].depth >= 2 && own_ok(s) {
                        out.push(Action::Trainer(h, s as u8 | m));
                    }
                }
            }
            Target::OwnDamaged => {
                for s in 0..n {
                    // a cure makes a Pokémon with a Special Condition (only the Active has one) a target too
                    let hurt = pl.slots[s].damage > 0 || (d.cures && s == 0 && pl.status != 0);
                    if hurt && own_ok(s) {
                        out.push(Action::Trainer(h, s as u8 | m));
                    }
                }
            }
            Target::OwnNoTool => {
                for s in 0..n {
                    // [FINAL C] or room for a second Tool (Multi Adapter)
                    if self.tool_room(pool, p, s) {
                        out.push(Action::Trainer(h, s as u8 | m));
                    }
                }
            }
            Target::OwnAny => {
                // Energy Switch: recipient s, needs a basic energy on another Pokémon
                for s in 0..n {
                    let src = (0..n).any(|o| o != s && (0..pl.slots[o].n_energy as usize).any(|k| pool.card(pl.slots[o].energy[k]).basic_energy));
                    if src {
                        out.push(Action::Trainer(h, s as u8 | m));
                    }
                }
            }
            Target::OwnCandy => {
                if self.turn >= 3 && pl.evolve_lock_turn != self.turn {
                    for s in 0..n {
                        let sl = &pl.slots[s];
                        let top = pool.card(sl.top());
                        if top.stage == 0
                            && sl.entered < self.turn
                            && sl.no_evolve_turn != self.turn
                            && pl.hand.as_slice().iter().any(|&c| {
                                let e = pool.card(c);
                                e.is_pokemon() && e.stage == 2 && e.root == top.name_id
                            })
                        {
                            out.push(Action::Trainer(h, s as u8 | m));
                        }
                    }
                }
            }
        }
    }

    /// Play locks from the opponent's working PassiveOppCantPlay abilities (F06): does one stop card d?
    fn play_locked(&self, pool: &Pool, p: usize, d: &CardDef) -> bool {
        let o = 1 - p;
        (0..self.p[o].n as usize).any(|s| {
            pool.pf(self.p[o].slots[s].top()) & pf::OPP_CANT_PLAY != 0
                && self.passive_on(pool, o, s).map_or(false, |ab| {
                ab.effects.iter().any(|e| matches!(e, Effect::PassiveOppCantPlay { filter, active_only } if (!active_only || (s == 0 && !self.p[o].need_active)) && self.cmatch(pool, filter, d.id)))
            })
        })
    }

    fn legal_main(&self, pool: &Pool, out: &mut ActList) {
        let p = self.cur as usize;
        let pl = &self.p[p];
        let turn = self.turn;
        let n = pl.n as usize;
        if self.attack_only {
            // the second attack of Festival Lead (F22): attack again, or end the turn
            self.legal_attacks(pool, out);
            out.push(Action::EndTurn);
            return;
        }
        let mut seen = Seen::new();
        let locks = pool.any_play_lock && {
            let o = &self.p[1 - p];
            (0..o.n as usize).any(|s| pool.card(o.slots[s].top()).ability.as_ref().map_or(false, |a| a.effects.iter().any(|e| matches!(e, Effect::PassiveOppCantPlay { .. }))))
        };
        for (h, &c) in pl.hand.as_slice().iter().enumerate() {
            if !seen.insert(c) {
                continue;
            }
            let h = h as u8;
            let d = pool.card(c);
            if locks && self.play_locked(pool, p, d) {
                continue;
            }
            match d.kind {
                Kind::Pokemon => {
                    if d.stage == 0 {
                        if self.bench_room(pool, p) && self.basic_playable(pool, p, d) {
                            out.push(Action::PlayBasic(h));
                        }
                    } else if (turn >= 3 || pool.feat.evolve_mod) && pl.evolve_lock_turn != turn {
                        // ---- R5 P3 ---- (evolve locks)
                        for s in 0..n {
                            if self.can_evolve(pool, p, s, c) {
                                out.push(Action::Evolve(h, s as u8));
                            }
                        }
                    }
                }
                Kind::Energy => {
                    // ---- R5 P3 ---- (attach locks)
                    if pool.feat.locks2 {
                        // DefenderLock{attach_from_hand} (F42): no Energy from hand onto the locked Pokémon
                        if !pl.attached {
                            for s in 0..n {
                                let sl = &pl.slots[s];
                                if (sl.lk_turn != turn || sl.lk_bits & lk::NO_ATTACH == 0) && d.attach_only.as_ref().map_or(true, |f| self.pmatch(pool, f, p, s)) {
                                    out.push(Action::Attach(h, s as u8));
                                }
                            }
                        }
                        continue;
                    }
                    if !pl.attached {
                        for s in 0..n {
                            // "This card can only be attached to …" (F21)
                            if d.attach_only.as_ref().map_or(true, |f| self.pmatch(pool, f, p, s)) {
                                out.push(Action::Attach(h, s as u8));
                            }
                        }
                    }
                }
                Kind::Item | Kind::Supporter | Kind::Tool | Kind::Stadium => {
                    if d.kind == Kind::Item && pl.item_lock_turn == turn {
                        continue;
                    }
                    // ---- R5 P3 ---- (Supporter locks)
                    if pool.feat.locks2 {
                        // OppSupporterLock (F42)
                        if d.kind == Kind::Supporter && pl.supporter_lock_turn == turn {
                            continue;
                        }
                        // Ange Floette (F47): may follow a Prism Tower played this turn
                        if d.kind == Kind::Stadium
                            && pl.stadium_played
                            && pl.stadium_lock_turn != turn
                            && d.stadium_after.map_or(false, |nid| self.stadium != NONE && self.stadium_owner as usize == p && pool.card(self.stadium).name_id == nid)
                        {
                            if self.trainer_playable(pool, p, d) && self.requires_ok(pool, &d.effects, p, 0) {
                                self.trainer_targets(pool, p, d, h, d.target, &d.effects, 0, out);
                            }
                            continue;
                        }
                    }
                    if !self.trainer_playable(pool, p, d) {
                        continue;
                    }
                    if d.kind == Kind::Supporter {
                        let first_ok = match d.first_turn_ok {
                            FirstTurn::No => false,
                            FirstTurn::Yes => true,
                            FirstTurn::IfFirst => self.first as usize == p,
                        };
                        if pl.supporter || (turn == 1 && !first_ok) {
                            continue;
                        }
                    }
                    if d.kind == Kind::Stadium && (pl.stadium_played || pl.stadium_lock_turn == turn || (self.stadium != NONE && pool.card(self.stadium).name_id == d.name_id)) {
                        continue;
                    }
                    let pair = d.play_pair as usize;
                    if pl.hand.len() - 1 < d.discard_cost as usize + pair {
                        continue;
                    }
                    if pair == 1 && pl.hand.as_slice().iter().filter(|&&x| pool.card(x).name_id == d.name_id).count() < 2 {
                        continue;
                    }
                    if d.modes.is_empty() {
                        if self.requires_ok(pool, &d.effects, p, 0) {
                            self.trainer_targets(pool, p, d, h, d.target, &d.effects, 0, out);
                        }
                    } else {
                        for (m, effs) in d.modes.iter().enumerate() {
                            // [R5 P5] F54: a mode with nothing to act on in a public zone isn't offered
                            if self.requires_ok(pool, effs, p, 0) && self.list_playable(pool, p, d, effs) {
                                self.trainer_targets(pool, p, d, h, d.mode_targets[m], effs, m as u8, out);
                            }
                        }
                    }
                }
            }
        }
        if pool.feat.hand_ability {
            let mut seen = Seen::new();
            for (h, &c) in pl.hand.as_slice().iter().enumerate() {
                if let Some(ab) = &pool.card(c).ability {
                    if ab.has_trigger(Trigger::InHand) && seen.insert(c) && self.requires_ok(pool, &ab.effects, p, MAX_SLOTS) {
                        out.push(Action::HandAbility(h as u8));
                    }
                }
            }
        }
        if self.stadium != NONE && !pl.stadium_used {
            let sd = pool.card(self.stadium);
            if !sd.action.is_empty() && self.requires_ok(pool, &sd.action, p, 0) {
                out.push(Action::StadiumAct);
            }
        }
        // ---- R5 P5 ---- F48: "At any time during your turn, you may discard this card from play."
        if pool.feat.fossils {
            for s in 0..n {
                if pool.feat.is_twin(pl.slots[s].top()) {
                    out.push(Action::DiscardFossil(s as u8));
                }
            }
        }
        for s in 0..n {
            let sl = &pl.slots[s];
            let d = pool.card(sl.top());
            if let Some(ab) = &d.ability {
                if ab.has_trigger(Trigger::Activated)
                    && !ab.effects.is_empty()
                    && (if ab.unlimited { pl.unlimited_uses < 16 } else { sl.ability_turn != turn })
                    && !self.group_used(p, ab.group)
                    && !self.ability_off(pool, p, s)
                    && self.requires_ok(pool, &ab.effects, p, s)
                {
                    out.push(Action::Ability(s as u8));
                }
            }
        }
        // ---- R5 P3 ---- (retreat locks / modifiers)
        if pool.feat.retreat2 && pl.ret_lock_turn == turn && n > 0 && !pl.need_active && self.retreat_locked(pool, p) {
            self.legal_attacks(pool, out);
            out.push(Action::EndTurn);
            return;
        }
        let a = &pl.slots[0];
        let can_move = pl.status & (ASLEEP | PARA) == 0;
        if !pl.retreated && n > 1 && can_move && a.no_retreat_turn != turn && a.etotal >= self.retreat_cost_of(pool, p, a) {
            for b in 1..n {
                out.push(Action::Retreat(b as u8));
            }
        }
        self.legal_attacks(pool, out);
        out.push(Action::EndTurn);
    }

    /// [R5 P0 stub, P5 fills] May player p play the Trainer `d` from hand at all (F54: legality from public
    /// zones; F48 fossils)? Called once from `legal_main`'s Trainer branch.
    #[inline]
    fn trainer_playable(&self, pool: &Pool, p: usize, d: &CardDef) -> bool {
        // ---- R5 P5 ----
        if d.rule_ops {
            // modes are checked one by one in `legal_main`
            return !d.modes.is_empty() || self.list_playable(pool, p, d, &d.effects);
        }
        // a fossil is played onto the Bench as a Pokémon (F48)
        d.play_as == NONE_ID || self.bench_room(pool, p)
    }

    /// [R5 P5] F54: can the effect list `effs` of player p's Item / Supporter `d` do anything? Not if every effect
    /// (Require lines aside) acts on a public zone that has nothing for it: my discard pile, the Pokémon in play,
    /// the Stadium, a full Bench. Any other effect (a draw, a deck search, a coin flip, an Optional …) or a
    /// targeted effect (its target kind already needs a legal target) makes it playable.
    fn list_playable(&self, pool: &Pool, p: usize, d: &CardDef, effs: &[Effect]) -> bool {
        // `rule_ops`: an Item / Supporter with an op the rule checks (computed at load)
        if !d.rule_ops {
            return true;
        }
        let kind = match d.kind {
            Kind::Item => fx::ITEM,
            _ => fx::SUPPORTER,
        };
        let mut idle = false;
        for e in effs {
            match e {
                Effect::Require { .. } | Effect::RequireNot { .. } => {}
                e if e.public_rule_op() => {
                    if self.public_op_acts(pool, p, e, kind) {
                        return true;
                    }
                    idle = true;
                }
                _ => return true,
            }
        }
        !idle
    }

    /// [R5 P5] F54: does the public-zone effect `e` of player p's Trainer have something to act on?
    fn public_op_acts(&self, pool: &Pool, p: usize, e: &Effect, kind: u8) -> bool {
        let o = 1 - p;
        let pl = &self.p[p];
        let n = pl.n as usize;
        let live = |q: usize, s: usize| s < self.p[q].n as usize && !(s == 0 && self.p[q].need_active);
        let in_discard = |f: &CardFilter, alt: FRef, basic: bool| {
            pl.discard.as_slice().iter().any(|&c| (self.cmatch(pool, f, c) || (!alt.is_none() && self.cmatch_r(pool, alt, c))) && (!basic || pool.is_basic(c)))
        };
        // a recipient of an attach (`to` rules; a Tool needs a Pokémon without a Tool)
        let recipient = |to: AttachTo, tool: bool| {
            (0..n).any(|s| {
                live(p, s)
                    && match to.wh {
                        ToWhere::Bench => s > 0,
                        ToWhere::Active => s == 0,
                        _ => true,
                    }
                    && self.pmatch_r(pool, to.filter, p, s)
                    && (!tool || self.tool_room(pool, p, s))
            })
        };
        match *e {
            Effect::Search { ref filter, alt, from, dest, to, .. } => {
                if dest == Dst::Bench && !self.bench_room(pool, p) {
                    return false;
                }
                if from != Src::Discard {
                    return true;
                }
                let basic = dest == Dst::Bench;
                in_discard(filter, alt, basic) && (dest != Dst::AttachChosen || recipient(to, filter.kind == Some(FKind::Tool)))
            }
            Effect::RecoverEnergy { .. } => pl.discard.as_slice().iter().any(|&c| pool.card(c).basic_energy),
            Effect::RecoverPokemon { .. } => pl.discard.as_slice().iter().any(|&c| pool.card(c).is_pokemon()),
            Effect::BenchFromDiscard { ref filter, .. } => self.bench_room(pool, p) && in_discard(filter, FRef::NONE, true),
            Effect::SwapFromDiscard { ref filter } => in_discard(filter, FRef::NONE, true),
            Effect::Attach { from, ref filter, to, .. } => {
                let tool = filter.kind == Some(FKind::Tool);
                (to.wh == ToWhere::Itself || recipient(to, tool))
                    && match from {
                        Src::Discard => in_discard(filter, FRef::NONE, false),
                        Src::Hand => pl.hand.as_slice().iter().any(|&c| self.cmatch(pool, filter, c)),
                        _ => true,
                    }
            }
            Effect::AccelFromDiscard { bench_only, recipient: rt, .. } => {
                in_discard(&pick_filter(e), FRef::NONE, false) && (0..n).any(|s| live(p, s) && (!bench_only || s > 0) && rt.map_or(true, |r| pool.card(pl.slots[s].top()).ptype == r))
            }
            Effect::Heal { wh, filter, .. } => (0..n).any(|s| {
                live(p, s)
                    && pl.slots[s].damage > 0
                    && match wh {
                        Where::Bench => s > 0,
                        Where::Active => s == 0,
                        Where::Any => true,
                    }
                    && self.pmatch_r(pool, filter, p, s)
            }),
            Effect::HealAll { r#where, filter, side, .. } => [(p, CSide::Opp), (o, CSide::Me)].iter().any(|&(q, skip)| {
                side != skip
                    && (0..self.p[q].n as usize).any(|s| {
                        live(q, s)
                            && self.p[q].slots[s].damage > 0
                            && match r#where {
                                Where::Bench => s > 0,
                                Where::Active => s == 0,
                                Where::Any => true,
                            }
                            && self.pmatch_r(pool, filter, q, s)
                            && self.fx_ok(pool, kind, p, q, s)
                    })
            }),
            Effect::DiscardTools { sides, who, .. } => [(p, 1u8), (o, 2u8)].iter().any(|&(q, bit)| {
                let mask = match (who, sides) {
                    (Some(w), _) => {
                        if w.opp() {
                            2
                        } else {
                            1
                        }
                    }
                    (None, Sides::Own) => 1,
                    (None, Sides::Opp) => 2,
                    (None, Sides::Both) => 3,
                };
                mask & bit != 0 && (0..self.p[q].n as usize).any(|s| self.p[q].slots[s].tool != NONE && who.map_or(true, |w| w == ESlot::Itself || self.eslot_ok(w, p, q, s, 0, None)) && self.fx_ok(pool, kind, p, q, s))
            }),
            Effect::DiscardEnergy { who: ESlot::Itself, .. } | Effect::MoveEnergy { from: ESlot::Itself, .. } => true,
            Effect::DiscardEnergy { who: w, .. } | Effect::MoveEnergy { from: w, .. } => {
                let t = if w.opp() { o } else { p };
                (0..self.p[t].n as usize).any(|s| self.de_holder_ok(pool, e, kind, p, t, s, 0))
            }
            Effect::GustChoose => (1..self.p[o].n as usize).any(|s| self.fx_ok(pool, kind, p, o, s)),
            Effect::SwitchOwn { ref filter } => !pl.need_active && (1..n).any(|s| self.pmatch(pool, filter, p, s)),
            Effect::OppSwitchOut => self.p[o].n > 1 && !self.p[o].need_active && self.fx_ok(pool, kind, p, o, 0),
            Effect::DiscardStadium { opp_only } => self.stadium != NONE && (!opp_only || self.stadium_owner as usize != p),
            _ => true,
        }
    }

    /// [R5 P0 stub, P5 fills] May player p play the Basic Pokémon `d` from hand onto the Bench (F48)?
    #[inline]
    fn basic_playable(&self, pool: &Pool, p: usize, d: &CardDef) -> bool {
        let _ = (pool, p, d);
        // ---- R5 P5 ----
        true
    }

    fn legal_attacks(&self, pool: &Pool, out: &mut ActList) {
        // ---- R5 P3 ---- (first-turn / setup / Tool attacks, F47)
        let p = self.cur as usize;
        let pl = &self.p[p];
        let turn = self.turn;
        let a = &pl.slots[0];
        let can_move = pl.status & (ASLEEP | PARA) == 0;
        if pool.feat.locks2 && can_move && self.attack_locked(pool, p) {
            return;
        }
        // "If you go first, this Pokémon can use attacks during your first turn" (Meloetta ex, F47)
        let all_first = turn == 1 && pool.feat.locks2 && pool.pf(a.top()) & pf::FIRST_TURN_ATTACK != 0 && self.passive_on(pool, p, 0).map_or(false, |ab| ab.effects.iter().any(|e| matches!(e, Effect::PassiveFirstTurnAttack)));
        if turn == 1 && !all_first && can_move && self.may_attack(pool, p) {
            // "If you go first, you can use this attack during your first turn" (Exeggcute)
            for (i, atk) in pool.card(a.top()).attacks.iter().enumerate() {
                if atk.effects.iter().any(|e| matches!(e, Effect::FirstTurnAttack)) && self.attack_missing(pool, p, 0, i) == 0 && self.requires_ok(pool, &atk.effects, p, 0) {
                    out.push(Action::Attack(i as u8));
                }
            }
            // Tool attacks with the first-turn marker
            if pool.feat.tool_attacks {
                self.tool_attacks(pool, p, true, out);
            }
        }
        if (turn != 1 || all_first) && can_move && a.no_attack_turn != turn && self.may_attack(pool, p) {
            let mut lock = if a.atk_lock_turn == turn { a.atk_lock } else { 0 };
            // "can't use <attack> again until it leaves the Active Spot" (F42)
            lock |= a.atk_lock_perm;
            for (i, atk) in pool.card(a.top()).attacks.iter().enumerate() {
                if self.attack_missing(pool, p, 0, i) == 0 && lock & (1 << i.min(7)) == 0 && self.requires_ok(pool, &atk.effects, p, 0) {
                    out.push(Action::Attack(i as u8));
                }
            }
            // Memory Dive: the attacks of the Evolution cards under an evolved Active (any working PassiveUsePrevEvoAttacks of mine)
            if pool.feat.bench_attacks && a.depth >= 2 && self.has_passive(pool, p, |e| matches!(e, Effect::PassiveUsePrevEvoAttacks)) {
                let mut seen = Seen::new();
                seen.insert(a.top());
                for k in 0..a.depth as usize - 1 {
                    let c = a.stack[k];
                    if !seen.insert(c) {
                        continue;
                    }
                    for (j, atk) in pool.card(c).attacks.iter().enumerate().take(8) {
                        if self.attack_missing_of(pool, p, 0, c, j) == 0 && self.requires_ok(pool, &atk.effects, p, 0) && !self.copy_locked(pool, p, c, j) {
                            out.push(Action::Attack(ATK_PREV | (k as u8) << 3 | j as u8));
                        }
                    }
                }
            }
            // Memory Helix (F25): the attacks of my Benched Pokémon, paid by the Active
            if pool.feat.bench_attacks && pool.pf(a.top()) & pf::BENCH_ATTACKS != 0 {
                if let Some(f) = self.passive_on(pool, p, 0).and_then(|ab| ab.effects.iter().find_map(|e| if let Effect::PassiveUseBenchAttacks { filter } = *e { Some(filter) } else { None })) {
                    let mut seen = Seen::new();
                    for b in 1..pl.n as usize {
                        let c = pl.slots[b].top();
                        if !self.pmatch_r(pool, f, p, b) || !seen.insert(c) {
                            continue;
                        }
                        for (j, atk) in pool.card(c).attacks.iter().enumerate().take(8) {
                            if self.attack_missing_of(pool, p, 0, c, j) == 0 && self.requires_ok(pool, &atk.effects, p, 0) && !self.copy_locked(pool, p, c, j) {
                                out.push(Action::Attack(ATK_BENCH | (b as u8) << 3 | j as u8));
                            }
                        }
                    }
                }
            }
            // Tool attacks (F47): the attacks on the Active's Pokémon Tool
            if pool.feat.tool_attacks {
                self.tool_attacks(pool, p, false, out);
            }
        }
    }

    /// [R5 P3] The attacks of p's Active's Tool it may use now (F47; `first_only`: only `FirstTurnAttack` ones).
    fn tool_attacks(&self, pool: &Pool, p: usize, first_only: bool, out: &mut ActList) {
        let a = &self.p[p].slots[0];
        if a.tool == NONE || self.p[p].need_active || self.tools_off(pool) {
            return;
        }
        // [FINAL C] each working Tool (Multi Adapter: the second one's attacks are ATK_TOOL | 4 | j)
        for (k, tool) in self.tools_on(pool, p, a).into_iter().enumerate() {
            if tool == NONE {
                continue;
            }
            let td = pool.card(tool);
            if td.attacks.is_empty() || !td.tool_user.as_ref().map_or(true, |f| self.pmatch(pool, f, p, 0)) || !self.holder_at(pool, tool, p, 0) {
                continue;
            }
            for (j, atk) in td.attacks.iter().enumerate().take(4) {
                if first_only && !atk.effects.iter().any(|e| matches!(e, Effect::FirstTurnAttack)) {
                    continue;
                }
                if self.attack_missing_of(pool, p, 0, tool, j) == 0 && self.requires_ok(pool, &atk.effects, p, 0) && !self.copy_locked(pool, p, tool, j) {
                    out.push(Action::Attack(ATK_TOOL | (k as u8) << 2 | j as u8));
                }
            }
        }
    }

    /// [R5 P3] Can't p's Active attack at all this turn (DefenderLock{attack}, AttackLockNext; F42)?
    fn attack_locked(&self, pool: &Pool, p: usize) -> bool {
        let pl = &self.p[p];
        let turn = self.turn;
        if pl.n == 0 || pl.need_active || turn == 0 {
            return false;
        }
        let a = &pl.slots[0];
        if a.lk_turn == turn && a.lk_bits & lk::ATTACK != 0 {
            return true;
        }
        if pl.team_lock_turn == turn {
            return match Game::eff_at(pool, pl.team_lock_ref) {
                Some(&Effect::AttackLockNext { filter, .. }) => self.pmatch_r(pool, filter, p, 0),
                _ => true,
            };
        }
        false
    }

    /// [R5 P3] Can't p's Active retreat because of a RetreatLockNext (its filter read live; F42)?
    fn retreat_locked(&self, pool: &Pool, p: usize) -> bool {
        let pl = &self.p[p];
        if pl.ret_lock_turn != self.turn || self.turn == 0 || pl.n == 0 || pl.need_active {
            return false;
        }
        match Game::eff_at(pool, pl.ret_lock_ref) {
            Some(&Effect::RetreatLockNext { filter, .. }) => self.pmatch_r(pool, filter, p, 0),
            _ => true,
        }
    }

    /// [R5 P3] Can't Energy card `c` be attached from hand to q's slot s (DefenderLock{attach_from_hand}, F42)?
    #[inline]
    fn hand_attach_locked(&self, pool: &Pool, q: usize, s: usize, c: u16) -> bool {
        let sl = &self.p[q].slots[s];
        sl.lk_turn == self.turn && self.turn > 0 && sl.lk_bits & lk::NO_ATTACH != 0 && pool.card(c).kind == Kind::Energy
    }

    /// [R5 P3] Locks `bits` (`lk::*`) on q's Active for q's next turn (F42 / F43).
    fn lock_defender(&mut self, q: usize, bits: u8) {
        let turn = self.turn + 1;
        let s = &mut self.p[q].slots[0];
        if s.lk_turn != turn {
            s.lk_bits = 0;
        }
        s.lk_turn = turn;
        s.lk_bits |= bits;
    }

    /// [R5 P3] Record the delayed effects after `er` (F42) for player p. `Defending`: keyed to the opponent's
    /// Active (nothing is recorded if the effect is prevented on it now).
    fn add_delayed(&mut self, pool: &Pool, p: usize, er: EffRef, when: DelayWhen, on: DelayOn) {
        let o = 1 - p;
        let turn = self.turn;
        let (def, uid) = if on == DelayOn::Defending {
            if self.p[o].n == 0 || self.p[o].need_active || !self.fx_ok(pool, Game::fx_kind(pool, er), p, o, 0) {
                return;
            }
            self.p[o].slots[0].dly_turn = turn;
            (true, self.p[o].slots[0].uid)
        } else {
            (false, 0)
        };
        let pl = &mut self.p[p];
        debug_assert!((pl.n_delayed as usize) < MAX_DELAYED, "delayed effects overflow");
        if (pl.n_delayed as usize) < MAX_DELAYED {
            pl.delayed[pl.n_delayed as usize] = DelayRec { card: er.card, list: er.list, idx: er.idx + 1, turn, when: when as u8, def, uid };
            pl.n_delayed += 1;
        }
    }

    /// [R5 P3] Run owner's delayed effects that are due now at `when` (F42), oldest first; stale ones are dropped.
    /// Returns true if one paused for a choice (call again to continue).
    fn fire_delayed(&mut self, pool: &Pool, owner: usize, when: DelayWhen) -> bool {
        loop {
            let turn = self.turn;
            let pl = &mut self.p[owner];
            let mut found = None;
            let mut k = 0;
            while k < pl.n_delayed as usize {
                let r = pl.delayed[k];
                let due = r.turn
                    + match r.when {
                        w if w == DelayWhen::EndOfOppTurn as u8 => 1,
                        w if w == DelayWhen::EndOfThisTurn as u8 => 0,
                        _ => 2,
                    };
                if due < turn || (due == turn && r.when == when as u8) {
                    // remove it (keeping the order)
                    pl.delayed.copy_within(k + 1..pl.n_delayed as usize, k);
                    pl.n_delayed -= 1;
                    if due == turn {
                        found = Some(r);
                        break;
                    }
                    continue;
                }
                k += 1;
            }
            let Some(r) = found else { return false };
            if r.def {
                // only while the Defending Pokémon is still the opponent's Active and hasn't moved / evolved since
                let op = &self.p[1 - owner];
                if op.n == 0 || op.need_active || op.slots[0].uid != r.uid || op.slots[0].dly_turn != r.turn {
                    continue;
                }
            }
            self.reset_registers();
            self.run_effects(pool, owner, r.card, r.list, r.idx as usize, 0);
            if self.is_over() || matches!(self.phase, Phase::Choose(_)) {
                return true;
            }
        }
    }

    /// [R5 P3] Event `e` (`ev::*`) happened to player x's Pokémon in slot s (F43): queue the abilities it
    /// triggers (the turn player's first) and the DefenderTrap / DefenderLock{end_turn_on_attach} reactions.
    /// Nothing runs here: `drain_triggers` resolves the queue after the effect that caused the event.
    fn emit(&mut self, pool: &Pool, e: u8, x: usize, s: usize) {
        if s >= self.p[x].n as usize {
            return;
        }
        let ev_uid = self.p[x].slots[s].uid;
        if e == ev::ATTACH {
            let (lk_turn, bits) = (self.p[x].slots[s].lk_turn, self.p[x].slots[s].lk_bits);
            if lk_turn == self.turn && self.turn > 0 {
                if bits & lk::TRAP != 0 {
                    self.enqueue(TrigRec { card: NONE, owner: 1 - x as u8, uid: 0, ev: e, ev_side: x as u8, ev_uid });
                }
                if bits & lk::END_ON_ATTACH != 0 && x == self.cur as usize {
                    // Daydream: their turn ends (after the attach)
                    self.end_turn_pending = true;
                }
            }
        }
        let cur = self.cur as usize;
        for owner in [cur, 1 - cur] {
            let t = match (e, owner == x) {
                (ev::ATTACH, false) => Trigger::OppAttachFromHand,
                (ev::ATTACH, true) => Trigger::OwnAttachFromHand,
                (ev::EVOLVE, false) => Trigger::OppEvolveFromHand,
                (ev::TO_BENCH, false) if x == cur => Trigger::OppActiveToBench,
                (ev::MOVED_UP, true) if x == cur => Trigger::AllyMovedUp,
                _ => continue,
            };
            // [R5 final] "The effect of X doesn't stack" (`no_stack`): one working copy per name triggers
            let mut seen = [u16::MAX; MAX_SLOTS];
            for h in 0..self.p[owner].n as usize {
                let sl = &self.p[owner].slots[h];
                let Some(ab) = &pool.card(sl.top()).ability else { continue };
                if !ab.has_trigger(t) || (ab.ev_active_only && (h != 0 || self.p[owner].need_active)) {
                    continue;
                }
                if ab.no_stack {
                    let nid = pool.card(sl.top()).name_id;
                    if seen.contains(&nid) || self.ability_off(pool, owner, h) {
                        continue;
                    }
                    seen[h] = nid;
                }
                let sl = &self.p[owner].slots[h];
                if t == Trigger::AllyMovedUp && !self.pmatch_r(pool, ab.watch_moved, x, s) {
                    continue;
                }
                let r = TrigRec { card: sl.top(), owner: owner as u8, uid: sl.uid, ev: e, ev_side: x as u8, ev_uid };
                self.enqueue(r);
            }
        }
    }

    /// [R5 P3] Events for the turn player's last Active -> Bench / Bench -> Active moves (`down_uid`, `up_uid`).
    fn emit_moves(&mut self, pool: &Pool) {
        let p = self.cur as usize;
        for (u, e) in [(self.down_uid, ev::TO_BENCH), (self.up_uid, ev::MOVED_UP)] {
            if u == 0 {
                continue;
            }
            let uid = u.wrapping_sub(1);
            if let Some(s) = (0..self.p[p].n as usize).find(|&s| self.p[p].slots[s].uid == uid) {
                self.emit(pool, e, p, s);
            }
        }
    }

    // ---- FINAL C ----
    /// Card `c` went from q's deck to the discard pile by an effect (`er`) of player p: a `MilledByOpp` ability
    /// (Ferrothorn) triggers if it is p's turn, q is p's opponent and the source is an attack, Ability, Item or
    /// Supporter. Resolved through the trigger queue after the effect.
    #[inline]
    fn mill_event(&mut self, pool: &Pool, p: usize, q: usize, c: u16, er: EffRef) {
        if pool.feat.milled && p == self.cur as usize && q != p && Game::fx_kind(pool, er) & (fx::ATTACK | fx::ABILITY | fx::ITEM | fx::SUPPORTER) != 0 && pool.card(c).ability.as_ref().map_or(false, |a| a.has_trigger(Trigger::MilledByOpp)) {
            self.enqueue(TrigRec { card: c, owner: q as u8, uid: 0, ev: ev::MILLED, ev_side: q as u8, ev_uid: 0 });
        }
    }

    #[inline]
    fn enqueue(&mut self, r: TrigRec) {
        debug_assert!((self.n_trig as usize) < MAX_TRIG, "trigger queue overflow");
        if (self.n_trig as usize) < MAX_TRIG {
            self.trigq[self.n_trig as usize] = r;
            self.n_trig += 1;
        }
    }

    /// [R5 P3] Resolve queued event triggers (F43), FIFO, while nothing else is resolving. Each re-checks that
    /// its Pokémon and the event's Pokémon are still in play and the ability still works. A "you may" ability
    /// asks its owner (RunYesNo); the rest of the queue waits for it.
    /// `eot`: at the end of the turn (events during an attack), where the phase need not be Main. Returns true
    /// if a choice is open.
    fn drain_triggers(&mut self, pool: &Pool, eot: bool) -> bool {
        while self.n_trig > 0 && (self.phase == Phase::Main || (eot && !matches!(self.phase, Phase::Choose(_)))) && !self.atk.active && self.n_resume == 0 && !self.is_over() {
            let r = self.trigq[0];
            self.trigq.copy_within(1..self.n_trig as usize, 0);
            self.n_trig -= 1;
            let (x, owner) = (r.ev_side as usize, r.owner as usize);
            // ---- FINAL C ---- Startling Drop: the milled card's ability (in the discard pile: no ability lock
            // applies, no Pokémon in play)
            if r.ev == ev::MILLED {
                self.reset_registers();
                self.run_effects(pool, owner, r.card, 1, 0, 0);
                if eot {
                    if matches!(self.phase, Phase::Choose(_)) {
                        return true;
                    }
                } else {
                    self.settle(pool);
                    self.midturn(pool);
                }
                continue;
            }
            let Some(es) = (0..self.p[x].n as usize).find(|&s| self.p[x].slots[s].uid == r.ev_uid) else { continue };
            self.ev_side = x as u8;
            self.ev_slot = es as u8;
            if r.card == NONE {
                // Electrified Incisors: counters from the attack's effect, placed now
                let sl = &mut self.p[x].slots[es];
                if sl.lk_turn == self.turn && sl.lk_bits & lk::TRAP != 0 {
                    sl.damage += sl.trap_n as u16 * 10;
                }
            } else {
                let Some(h) = (0..self.p[owner].n as usize).find(|&s| self.p[owner].slots[s].uid == r.uid && self.p[owner].slots[s].top() == r.card) else { continue };
                let Some(ab) = &pool.card(r.card).ability else { continue };
                if self.ability_off(pool, owner, h) || self.group_used(owner, ab.group) || !self.requires_ok(pool, &ab.effects, owner, h) {
                    continue;
                }
                // "once during your turn" (Lustrous Assist)
                if ab.has_trigger(Trigger::AllyMovedUp) {
                    if self.p[owner].slots[h].ability_turn == self.turn {
                        continue;
                    }
                    self.p[owner].slots[h].ability_turn = self.turn;
                }
                self.reset_registers();
                if ab.optional {
                    self.push_resume(Resume { card: r.card, list: 1, idx: 0, target: h as u8, player: owner as u8, end: 0 });
                    self.open_yesno(owner, Purpose::RunYesNo, EffRef::NONE, 1);
                    return true;
                }
                self.use_group(owner, ab.group);
                self.run_effects(pool, owner, r.card, 1, 0, h);
            }
            if eot {
                // the Checkup resolves the KOs; a choice is settled by the caller's caller (as for Tool end_turn lists)
                if matches!(self.phase, Phase::Choose(_)) {
                    return true;
                }
            } else {
                self.settle(pool);
                self.midturn(pool);
            }
        }
        matches!(self.phase, Phase::Choose(_))
    }

    /// The attack an `Action::Attack` code of the current player means: (card whose AttackDef is used, index).
    pub fn attack_of(&self, code: u8) -> (u16, usize) {
        let pl = &self.p[self.cur as usize];
        if code >= ATK_BENCH {
            let b = ((code >> 3) & 15) as usize;
            (pl.slots[b.min(MAX_SLOTS - 1)].top(), (code & 7) as usize)
        } else if code >= ATK_TOOL {
            // [R5 P3] an attack of the Active's Tool (F47); [FINAL C] bit 2: its second Tool
            (if code & 4 != 0 { pl.slots[0].tool2 } else { pl.slots[0].tool }, (code & 3) as usize)
        } else if code >= ATK_PREV {
            let k = ((code >> 3) & 7) as usize;
            (pl.slots[0].stack[k.min(2)], (code & 7) as usize)
        } else {
            (pl.slots[0].top(), code as usize)
        }
    }

    /// Is attack j of `card` (used by p's Active, not as its own printed attack) blocked by a "can't use <name>"
    /// lock: a lock on a copied attack (`clock_*`), or a lock on a printed attack with the same name (F25)?
    pub fn copy_locked(&self, pool: &Pool, p: usize, card: u16, j: usize) -> bool {
        let pl = &self.p[p];
        let sl = &pl.slots[0];
        let name = &pool.card(card).attacks[j].name;
        if pl.clock_turn == self.turn && self.turn > 0 && pl.clock_uid == sl.uid && pl.clock_card != NONE && pool.card(pl.clock_card).attacks.get(pl.clock_idx as usize).map_or(false, |a| a.name == *name) {
            return true;
        }
        // [R5 P3] `atk_lock_perm`: "until it leaves the Active Spot" (F42)
        let lock = (if sl.atk_lock_turn == self.turn { sl.atk_lock } else { 0 }) | sl.atk_lock_perm;
        if lock != 0 {
            let own = &pool.card(sl.top()).attacks;
            if own.iter().enumerate().any(|(i, a)| lock & (1 << i.min(7)) != 0 && a.name == *name) {
                return true;
            }
        }
        false
    }

    /// May player q evolve slot s by playing `card` from hand (F26 evolution rules)?
    pub fn can_evolve(&self, pool: &Pool, q: usize, s: usize, card: u16) -> bool {
        let pl = &self.p[q];
        let sl = &pl.slots[s];
        let d = pool.card(card);
        let top = pool.card(sl.top());
        if pl.evolve_lock_turn == self.turn || (sl.no_evolve_turn == self.turn && self.turn > 0) {
            return false;
        }
        if pool.feat.evolve_mod && only_by_swap(d) {
            return false;
        }
        if d.from != top.name_id
            && !(pool.feat.evolve_mod && pool.pf(sl.top()) & pf::EVOLVE != 0 && self.passive_on(pool, q, s).map_or(false, |ab| ab.effects.iter().any(|e| matches!(*e, Effect::PassiveEvolvesInto { filter } if self.cmatch_r(pool, filter, card)))))
        {
            return false;
        }
        if self.turn >= 3 && sl.entered < self.turn {
            return true;
        }
        if !pool.feat.evolve_mod {
            return false;
        }
        // "can evolve during your first turn or the turn you play it" (Eevee, Karrablast)
        if pool.pf(sl.top()) & pf::EVOLVE != 0 && self.passive_on(pool, q, s).map_or(false, |ab| ab.effects.iter().any(|e| matches!(e, Effect::PassiveEvolveEarly))) {
            return true;
        }
        // Forest of Vitality: also the turn it was played, but not during the player's first turn
        !self.first_turn_of(q) && self.stadium_effects(pool).iter().any(|e| matches!(*e, Effect::EvolveAnytime { filter, into } if self.pmatch_r(pool, filter, q, s) && self.cmatch_r(pool, into, card)))
    }

    /// Is this player q's first turn of the game?
    #[inline]
    pub fn first_turn_of(&self, q: usize) -> bool {
        (self.turn == 1 && self.first as usize == q) || (self.turn == 2 && self.first as usize != q)
    }

    /// EvolveFromDeck (F26): may player q's slot s be evolved by it? (`ignore_turn`: no timing rules)
    fn deck_evolve_ok(&self, pool: &Pool, q: usize, s: usize, pokemon: FRef, ignore_turn: bool) -> bool {
        let pl = &self.p[q];
        if s >= pl.n as usize || (s == 0 && pl.need_active) {
            return false;
        }
        let sl = &pl.slots[s];
        if sl.no_evolve_turn == self.turn && self.turn > 0 {
            return false;
        }
        if !ignore_turn && (self.first_turn_of(q) || sl.entered >= self.turn) {
            return false;
        }
        self.pmatch_r(pool, pokemon, q, s)
    }

    /// May q's deck (`from` Hand: hand) hold a card matching `filter` that evolves from slot s? The Pokémon
    /// is picked before the search, so for the deck this asks what q knows from its decklist: is one left in
    /// the deck or the face-down Prizes (where in them is hidden; a search that then finds nothing just
    /// shuffles). Which of the two holds it must not decide the options (`determinize` re-deals them).
    fn deck_has_evolution(&self, pool: &Pool, q: usize, s: usize, filter: FRef, from: Src) -> bool {
        let pl = &self.p[q];
        let nid = pool.card(pl.slots[s].top()).name_id;
        let zone: &[u16] = if from == Src::Hand { pl.hand.as_slice() } else { pl.deck.as_slice() };
        let prizes: &[u16] = if from == Src::Hand { &[] } else { pl.prizes.as_slice() };
        let face_down = prizes.iter().enumerate().filter(|&(k, _)| pl.prize_up & (1 << k) == 0).map(|(_, c)| c);
        zone.iter().chain(face_down).any(|&c| {
            let d = pool.card(c);
            d.is_pokemon() && d.stage > 0 && d.from == nid && self.cmatch_r(pool, filter, c)
        })
    }

    /// CantAttackUnless passives on the Active (F03).
    #[inline]
    fn may_attack(&self, pool: &Pool, p: usize) -> bool {
        // ---- R5 P3 ----
        if !pool.any_cant_attack_unless || pool.pf(self.p[p].slots[0].top()) & pf::CANT_ATTACK == 0 {
            return true;
        }
        match self.passive_on(pool, p, 0) {
            Some(ab) => ab.effects.iter().all(|e| match e {
                Effect::CantAttackUnless { cond } => self.cond(pool, p, 0, cond),
                _ => true,
            }),
            None => true,
        }
    }

    // ------------------------------------------------------------------- step

    pub fn step(&mut self, pool: &Pool, a: Action) {
        match a {
            Action::SetupActive(h) | Action::SetupBench(h) => {
                let q = self.actor();
                let c = self.p[q].hand.swap_remove(h as usize);
                self.put_in_play(q, c, 0);
            }
            Action::SetupDone => {
                if let Phase::Setup(q) = self.phase {
                    if q == self.first {
                        self.phase = Phase::Setup(1 - q);
                    } else {
                        self.cur = self.first;
                        self.turn = 1;
                        self.begin_turn();
                    }
                }
            }
            Action::PlayBasic(h) => {
                let p = self.cur as usize;
                let c = self.p[p].hand.swap_remove(h as usize);
                let before = self.p[p].n;
                self.bench_from_effect(pool, p, c);
                if self.p[p].n > before {
                    self.trigger(pool, p, c, Trigger::OnBench, before as usize);
                }
            }
            Action::Evolve(h, s) => {
                let p = self.cur as usize;
                let c = self.p[p].hand.swap_remove(h as usize);
                self.evolve_slot(pool, p, s as usize, c);
                if pool.feat.triggers2 {
                    // [R5 P3] OppEvolveFromHand (F43)
                    self.emit(pool, ev::EVOLVE, p, s as usize);
                }
                self.trigger(pool, p, c, Trigger::OnEvolve, s as usize);
            }
            Action::Attach(h, s) => {
                let p = self.cur as usize;
                let c = self.p[p].hand.swap_remove(h as usize);
                self.p[p].attached = true;
                self.attach_energy(pool, p, s as usize, c);
                if pool.feat.triggers2 {
                    // [R5 P3] Opp / OwnAttachFromHand, DefenderTrap (F43)
                    self.emit(pool, ev::ATTACH, p, s as usize);
                }
                let d = pool.card(c);
                if !d.on_attach.is_empty() {
                    self.reset_registers();
                    if d.on_attach_optional {
                        self.push_resume(Resume { card: c, list: 2, idx: 0, target: s, player: p as u8, end: 0 });
                        self.open_yesno(p, Purpose::RunYesNo, EffRef::NONE, 0);
                    } else {
                        self.run_effects(pool, p, c, 2, 0, s as usize);
                    }
                }
            }
            Action::Trainer(h, t) => self.play_trainer(pool, h as usize, t as usize),
            Action::Ability(s) => {
                let p = self.cur as usize;
                let top = self.p[p].slots[s as usize].top();
                if let Some(ab) = &pool.card(top).ability {
                    if ab.unlimited {
                        self.p[p].unlimited_uses += 1;
                    } else {
                        self.p[p].slots[s as usize].ability_turn = self.turn;
                    }
                    self.use_group(p, ab.group);
                }
                self.reset_registers();
                self.run_effects(pool, p, top, 1, 0, s as usize);
            }
            Action::HandAbility(h) => {
                // an ability used from hand (Trigger::InHand): the card stays in hand until its effects move it
                let p = self.cur as usize;
                let c = self.p[p].hand.c[h as usize];
                self.reset_registers();
                self.run_effects(pool, p, c, 1, 0, MAX_SLOTS);
            }
            Action::Retreat(b) => self.retreat(pool, b as usize),
            Action::Attack(i) => self.do_attack(pool, i as usize),
            Action::EndTurn => self.checkup(pool),
            Action::Promote(i) => {
                let q = self.actor();
                let mine = q == self.cur as usize;
                let turn = self.turn;
                let pl = &mut self.p[q];
                pl.slots[..=i as usize].rotate_right(1);
                pl.need_active = false;
                pl.status = 0;
                if mine {
                    pl.slots[0].up_turn = turn;
                    let u = pl.slots[0].uid.wrapping_add(1);
                    self.up_uid = u;
                }
                self.next_promote(pool);
            }
            Action::Pick(_) | Action::StopPick | Action::PickSlot(_) | Action::PickOpt(_) => self.choose(pool, a),
            Action::StadiumAct => {
                let p = self.cur as usize;
                self.p[p].stadium_used = true;
                self.reset_registers();
                self.run_effects(pool, p, self.stadium, STADIUM_LIST, 0, 0);
            }
            // [R5 P5] F48: "you may discard this card from play" (no Prizes; the owner promotes if it was the Active)
            Action::DiscardFossil(s) => {
                let p = self.cur as usize;
                self.discard_from_play(p, s as usize);
            }
        }
        self.settle(pool);
        if !matches!(a, Action::Attack(_) | Action::EndTurn | Action::Promote(_) | Action::SetupActive(_) | Action::SetupBench(_) | Action::SetupDone) {
            self.midturn(pool);
        }
        // ---- R5 P3 ---- trigger queue (F43): moves between the Active Spot and the Bench, then drain
        if pool.feat.triggers2 {
            if self.phase == Phase::Main && (self.down_uid != 0 || self.up_uid != 0) {
                self.emit_moves(pool);
                if !pool.feat.to_bench {
                    self.down_uid = 0;
                    self.up_uid = 0;
                }
            }
            if self.n_trig > 0 {
                self.drain_triggers(pool, false);
            }
        }
        if pool.feat.to_bench && self.phase == Phase::Main && (self.down_uid != 0 || self.up_uid != 0) {
            // "when this Pokémon moves from the Active Spot to the Bench / from the Bench to the Active Spot"
            // (Zero to Hero, Buzzing Boost): after the effect that moved it
            let p = self.cur as usize;
            for (u, t) in [(self.down_uid, Trigger::OnToBench), (self.up_uid, Trigger::OnToActive)] {
                if u == 0 || self.phase != Phase::Main {
                    continue;
                }
                let uid = u.wrapping_sub(1);
                let lo = if t == Trigger::OnToBench { 1 } else { 0 };
                let hi = if t == Trigger::OnToBench { self.p[p].n as usize } else { (self.p[p].n as usize).min(1) };
                if let Some(s) = (lo..hi).find(|&s| self.p[p].slots[s].uid == uid && !self.p[p].need_active) {
                    let top = self.p[p].slots[s].top();
                    if pool.card(top).ability.as_ref().map_or(false, |a| a.has_trigger(t)) && self.p[p].slots[s].ability_turn != self.turn {
                        // "once during your turn"
                        self.p[p].slots[s].ability_turn = self.turn;
                        self.trigger(pool, p, top, t, s);
                        self.settle(pool);
                    }
                }
            }
            self.down_uid = 0;
            self.up_uid = 0;
        }
        if pool.feat.bench_size && self.phase == Phase::Main {
            self.check_bench(pool);
        }
        // ---- FINAL C ---- Multi Adapter went away: down to 1 Tool on each Pokémon
        if pool.feat.multi_tool && self.phase == Phase::Main {
            self.check_tools(pool, false);
        }
        if self.end_turn_pending && self.phase == Phase::Main {
            // "your turn ends" (F16): after the effect list and any mid-turn KOs
            self.end_turn_pending = false;
            self.checkup(pool);
            self.settle(pool);
        }
        // ---- R5 P5 ----
        if pool.feat.fossils || pool.feat.tool_status || self.onattach_card != NONE {
            self.p5_after_step(pool);
        }
        if pool.feat.energy_global {
            self.refresh_energy(pool);
        }
        if self.track_info {
            self.update_info();
        }
    }

    /// [R5 P5] End of a step: fossil twins that left play become their Items again (F48: in every zone the card is
    /// the Item); Tool-granted immunity cures at once (F52); a Special Energy attached from hand by an effect runs
    /// its `on_attach` once that effect list is done (F51 rule fix).
    fn p5_after_step(&mut self, pool: &Pool) {
        if pool.feat.fossils {
            // [perf] twins are the ids first_twin.. (NONE excluded): a branch-free (vectorised) test per zone first
            let lo = pool.feat.first_twin;
            let span = NONE.wrapping_sub(lo);
            for q in 0..2 {
                let pl = &mut self.p[q];
                for z in [pl.hand.as_mut_slice(), pl.deck.as_mut_slice(), pl.discard.as_mut_slice(), pl.prizes.as_mut_slice(), pl.known_hand.as_mut_slice()] {
                    if !z.iter().fold(false, |a, &c| a | (c.wrapping_sub(lo) < span)) {
                        continue;
                    }
                    for c in z.iter_mut() {
                        if pool.feat.is_twin(*c) {
                            *c = pool.card(*c).twin_of;
                        }
                    }
                }
            }
        }
        if pool.feat.tool_status {
            self.cure_both(pool);
        }
        if self.onattach_card != NONE && self.phase == Phase::Main && self.n_resume == 0 && !self.atk.active && !self.is_over() {
            let (c, p) = (self.onattach_card, self.onattach_p as usize);
            self.onattach_card = NONE;
            let uid = self.onattach_uid;
            let pl = &self.p[p];
            // the holder (found by uid) still has the card attached
            if let Some(s) = (0..pl.n as usize).find(|&s| pl.slots[s].uid == uid && pl.slots[s].energy[..pl.slots[s].n_energy as usize].contains(&c)) {
                self.reset_registers();
                if pool.card(c).on_attach_optional {
                    self.push_resume(Resume { card: c, list: 2, idx: 0, target: s as u8, player: p as u8, end: 0 });
                    self.open_yesno(p, Purpose::RunYesNo, EffRef::NONE, 0);
                } else {
                    self.run_effects(pool, p, c, 2, 0, s);
                }
                self.settle(pool);
                self.midturn(pool);
            }
        }
    }

    /// F29: fold the current public cards into `seen`, and drop known hand cards that left the hand.
    /// [R5 P4] F57b: incremental — a player whose inputs (the public cards, `known_hand`, and the hand while
    /// `known_hand` is not empty) have the same multiset fingerprint as at the last update is skipped (`seen` is a
    /// running maximum, so unchanged inputs change nothing). `update_info_full` is the plain rescan.
    pub fn update_info(&mut self) {
        // ---- R5 P4 ----
        // [perf] one pass over the public cards both fingerprints them and gathers them for the update
        for q in 0..2 {
            let mut buf = InfoBuf::new();
            let fp = self.info_gather(q, &mut buf);
            if fp == self.info_fp[q] {
                continue;
            }
            let k = self.p[q].known_hand.len();
            self.update_info_from(q, &mut buf);
            // the inputs changed only if known hand cards were dropped
            self.info_fp[q] = if self.p[q].known_hand.len() == k { fp } else { self.info_fingerprint(q) };
        }
    }

    /// `update_info` without the fingerprint shortcut (tests compare the two).
    pub fn update_info_full(&mut self) {
        for q in 0..2 {
            self.update_info_player(q);
        }
    }

    /// Multiset fingerprint of player q's `update_info` inputs (never 0, so a fresh `info_fp` always differs).
    fn info_fingerprint(&self, q: usize) -> u64 {
        let mut buf = InfoBuf::new();
        self.info_gather(q, &mut buf)
    }

    #[inline(always)]
    fn info_mix(c: u16, k: u64) -> u64 {
        let x = (c as u64 + 1).wrapping_mul(k);
        x ^ (x >> 29)
    }

    /// Player q's public cards (`public_cards(q, false)`) into `buf` (the first 160; `big`: some id is past the
    /// count table), and the fingerprint of q's `update_info` inputs (public cards, `known_hand`, and the hand
    /// while `known_hand` is not empty).
    fn info_gather(&self, q: usize, buf: &mut InfoBuf) -> u64 {
        let mut h = 0u64;
        let mut n = 0u64;
        self.public_cards(q, false, &mut |c| {
            h = h.wrapping_add(Game::info_mix(c, 0x9E37_79B9_7F4A_7C15));
            n += 1;
            buf.add(c);
        });
        let pl = &self.p[q];
        for &c in pl.known_hand.as_slice() {
            h = h.wrapping_add(Game::info_mix(c, 0xC2B2_AE3D_27D4_EB4F));
        }
        if !pl.known_hand.is_empty() {
            for &c in pl.hand.as_slice() {
                h = h.wrapping_add(Game::info_mix(c, 0x1656_67B1_9E37_79F9));
            }
        }
        (h ^ (n << 56) ^ ((pl.known_hand.len() as u64) << 48) ^ ((pl.hand.len() as u64) << 40)) | 1
    }

    /// The F29 update of one player: known_hand ⊆ hand, then the public multiset (+ known hand) into `seen`.
    fn update_info_player(&mut self, q: usize) {
        let mut buf = InfoBuf::new();
        self.info_gather(q, &mut buf);
        self.update_info_from(q, &mut buf);
    }

    /// `update_info_player` with q's public cards already gathered in `buf`.
    fn update_info_from(&mut self, q: usize, buf: &mut InfoBuf) {
        // known_hand ⊆ hand (as multisets)
        {
            let pl = &mut self.p[q];
            let mut k = 0;
            while k < pl.known_hand.len() {
                let c = pl.known_hand.c[k];
                let in_hand = pl.hand.as_slice().iter().filter(|&&x| x == c).count();
                let known = pl.known_hand.as_slice().iter().filter(|&&x| x == c).count();
                if known > in_hand {
                    pl.known_hand.swap_remove(k);
                } else {
                    k += 1;
                }
            }
        }
        // the public multiset (+ known hand), counted per card id; new ids are appended in order of first appearance
        for &c in self.p[q].known_hand.as_slice() {
            buf.add(c);
        }
        let (m, big) = (buf.m, buf.big);
        let buf = &buf.c;
        let pl = &mut self.p[q];
        if big {
            // ids past the table: the plain quadratic count
            for i in 0..m {
                let c = buf[i];
                if buf[..i].contains(&c) {
                    continue;
                }
                let cnt = buf[i..m].iter().filter(|&&x| x == c).count().min(255) as u8;
                Game::fold_seen(pl, c, cnt);
            }
            return;
        }
        thread_local! {
            /// per-card-id counts, all zero between calls (only the touched entries are reset)
            static CNT: std::cell::RefCell<Vec<u8>> = std::cell::RefCell::new(vec![0; Game::INFO_IDS]);
        }
        CNT.with(|t| {
            let cnt = &mut t.borrow_mut()[..];
            for &c in &buf[..m] {
                cnt[c as usize] = cnt[c as usize].saturating_add(1);
            }
            for j in 0..pl.n_seen as usize {
                let c = pl.seen_c[j] as usize;
                if c < Game::INFO_IDS {
                    pl.seen_n[j] = pl.seen_n[j].max(cnt[c]);
                    cnt[c] = 0;
                }
            }
            for &c in &buf[..m] {
                let k = cnt[c as usize];
                if k > 0 {
                    cnt[c as usize] = 0;
                    if (pl.n_seen as usize) < MAX_SEEN {
                        pl.seen_c[pl.n_seen as usize] = c;
                        pl.seen_n[pl.n_seen as usize] = k;
                        pl.n_seen += 1;
                    }
                }
            }
        });
    }

    /// `seen[c] = max(seen[c], cnt)` (a new id is appended while there is room).
    fn fold_seen(pl: &mut Player, c: u16, cnt: u8) {
        match pl.seen_c[..pl.n_seen as usize].iter().position(|&x| x == c) {
            Some(j) => pl.seen_n[j] = pl.seen_n[j].max(cnt),
            None => {
                if (pl.n_seen as usize) < MAX_SEEN {
                    pl.seen_c[pl.n_seen as usize] = c;
                    pl.seen_n[pl.n_seen as usize] = cnt;
                    pl.n_seen += 1;
                }
            }
        }
    }

    /// Every card of player q both players can see right now (in play, discard, stadium, the Trainer being
    /// played, a card waiting for its attach recipient), not counting `known_hand`. `held`: also the cards
    /// held out of their zone by a decision that the opponent may not have seen (a secret deck search).
    pub fn public_cards(&self, q: usize, held: bool, f: &mut impl FnMut(u16)) {
        // ---- R5 P4 ----
        let pl = &self.p[q];
        // face-up Prize cards (F49)
        if pl.prize_up != 0 {
            for (k, &c) in pl.prizes.as_slice().iter().enumerate() {
                if pl.prize_up & (1 << k) != 0 {
                    f(c);
                }
            }
        }
        for &c in pl.discard.as_slice() {
            f(c);
        }
        for sl in pl.in_play() {
            for &c in &sl.stack[..sl.depth as usize] {
                f(c);
            }
            for &c in &sl.energy[..sl.n_energy as usize] {
                f(c);
            }
            if sl.tool != NONE {
                f(sl.tool);
            }
            // [FINAL C]
            if sl.tool2 != NONE {
                f(sl.tool2);
            }
        }
        if self.stadium != NONE && self.stadium_owner as usize == q {
            f(self.stadium);
        }
        if self.in_flight != NONE && self.cur as usize == q {
            f(self.in_flight);
        }
        if matches!(self.phase, Phase::Choose(_)) && self.choice.who as usize == q {
            if self.choice.pending != NONE {
                f(self.choice.pending);
            }
            // held cards are seen when they came from the discard or the opponent's revealed hand
            let seen = self.choice.zone == Src::Discard || (self.choice.zone == Src::Hand && self.actor() != q);
            if held || seen {
                for &c in &self.hold[..self.n_hold as usize] {
                    f(c);
                }
            }
        }
    }

    fn retreat(&mut self, pool: &Pool, b: usize) {
        // ---- R5 P3 ----
        let p = self.cur as usize;
        // Slimy Sliding (F44): one flip however many copies; tails, nothing is discarded, no switch, and the
        // retreat for the turn is used
        if pool.feat.retreat2 && self.has_passive(pool, 1 - p, |e| matches!(e, Effect::PassiveRetreatCoin)) && !self.rng.coin() {
            self.p[p].retreated = true;
            return;
        }
        let cost = self.retreat_cost_of(pool, p, &self.p[p].slots[0]);
        let a = &self.p[p].slots[0];
        if cost > 0 && a.n_energy > 0 {
            if a.etotal <= cost {
                // every attached card is needed: no decision
                while self.p[p].slots[0].n_energy > 0 {
                    let k = self.p[p].slots[0].n_energy as usize - 1;
                    self.discard_energy(pool, p, 0, k);
                }
            } else {
                self.choice = Choice { kind: ChoiceKind::PickEnergy, purpose: Purpose::RetreatPay, who: p as u8, ctx_slot: 0, left: cost, min: u8::MAX, aux: b as u8, ..Choice::EMPTY };
                self.phase = Phase::Choose(p as u8);
                return;
            }
        }
        self.finish_retreat(p, b);
    }

    fn finish_retreat(&mut self, p: usize, b: usize) {
        self.swap_active(p, b);
        self.p[p].retreated = true;
    }

    /// Run an on-bench / on-evolve ability of the card just played.
    fn trigger(&mut self, pool: &Pool, p: usize, c: u16, t: Trigger, slot: usize) {
        // ---- R5 P3 ----
        let d = pool.card(c);
        if let Some(ab) = &d.ability {
            if ab.has_trigger(t) && self.phase == Phase::Main && !self.ability_off(pool, p, slot) && !self.group_used(p, ab.group) && self.requires_ok(pool, &ab.effects, p, slot) {
                self.reset_registers();
                if ab.optional {
                    self.push_resume(Resume { card: c, list: 1, idx: 0, target: slot as u8, player: p as u8, end: 0 });
                    self.open_yesno(p, Purpose::RunYesNo, EffRef::NONE, 1);
                } else {
                    self.use_group(p, ab.group);
                    self.run_effects(pool, p, c, 1, 0, slot);
                }
            }
        }
    }

    #[inline]
    fn push_resume(&mut self, r: Resume) {
        debug_assert!((self.n_resume as usize) < self.resume.len(), "resume stack overflow");
        let k = (self.n_resume as usize).min(self.resume.len() - 1);
        self.resume[k] = r;
        self.n_resume = k as u8 + 1;
    }

    // ------------------------------------------------------------- choices

    fn open_yesno(&mut self, chooser: usize, purpose: Purpose, eff: EffRef, aux: u8) {
        self.choice = Choice { kind: ChoiceKind::YesNo, purpose, eff, aux, who: chooser as u8, n_opts: 2, ..Choice::EMPTY };
        self.phase = Phase::Choose(chooser as u8);
    }

    /// Open a card pick from `who`'s `zone`; false (after the usual shuffle) if nothing can be picked.
    #[allow(clippy::too_many_arguments)]
    fn open_pick(&mut self, pool: &Pool, chooser: usize, who: usize, zone: Src, look: u8, dest: Dst, n: u8, min: u8, eff: EffRef, ctx: usize) -> bool {
        // ---- R5 P4 ----
        let (who, zone) = match zone {
            Src::OppHand => {
                // the opponent reveals their hand (F29: all of it is now known)
                let o = 1 - who;
                if self.track_info {
                    let pl = &mut self.p[o];
                    pl.known_hand.clear();
                    for i in 0..pl.hand.len().min(16) {
                        let c = pl.hand.c[i];
                        pl.known_hand.push_capped(c);
                    }
                }
                (o, Src::Hand)
            }
            // F46: the opponent's zones (what goes into play goes to the zone owner's side)
            Src::OppTop => (1 - who, Src::Top),
            Src::OppDeck => (1 - who, Src::Deck),
            Src::OppDiscard => (1 - who, Src::Discard),
            _ => (who, zone),
        };
        self.choice = Choice { kind: ChoiceKind::PickCard, purpose: Purpose::Effect, zone, dest, eff, who: who as u8, look, left: n, min, ctx_slot: ctx as u8, ..Choice::EMPTY };
        self.ctypes = 0;
        if n == 0 || !self.has_candidate(pool) {
            if matches!(zone, Src::Deck | Src::Top | Src::Bottom) {
                self.rest_of_look(pool, who);
            }
            return false;
        }
        self.phase = Phase::Choose(chooser as u8);
        true
    }

    /// A deck search is over: shuffle, or (from Top / Bottom with `rest`) put the looked-at cards not taken
    /// on the bottom / into the discard pile (F11); [R5 P4] `Keep` leaves them where they are (F49), and a
    /// Bottom window's `rest` applies to the bottom cards (F46 fix).
    fn rest_of_look(&mut self, pool: &Pool, q: usize) {
        // ---- R5 P4 ----
        let rest = match (self.choice.zone, Game::eff_at(pool, self.choice.eff)) {
            (Src::Top | Src::Bottom, Some(&Effect::Search { rest, .. })) => rest,
            _ => Rest::Shuffle,
        };
        let k = (self.choice.look as usize).min(self.p[q].deck.len());
        if self.choice.zone == Src::Bottom {
            let chooser_is_owner = self.actor() == q;
            match rest {
                Rest::Shuffle => self.shuffle_deck(q),
                Rest::Discard => {
                    // the bottom k cards go to the discard pile
                    let pl = &mut self.p[q];
                    let d = pl.deck.len();
                    for i in 0..k {
                        pl.discard.push(pl.deck.c[i]);
                    }
                    // ---- FINAL C ----
                    if pool.feat.milled {
                        let (by, er) = (self.actor(), self.choice.eff);
                        for i in 0..k {
                            let c = self.p[q].deck.c[i];
                            self.mill_event(pool, by, q, c, er);
                        }
                    }
                    let pl = &mut self.p[q];
                    pl.deck.c.copy_within(k..d, 0);
                    pl.deck.len -= k as u8;
                    self.deck_changed(q, 0, true);
                }
                Rest::Bottom | Rest::Keep => {
                    // they stay under the deck in order; the chooser knows them (the owner: known_bottom)
                    if chooser_is_owner {
                        let pl = &mut self.p[q];
                        pl.known_bottom = pl.known_bottom.max(k as u8).min(pl.deck.len - pl.known_top);
                    }
                }
                Rest::ShuffleBottom => {
                    let Game { p: pls, rng, .. } = self;
                    rng.shuffle(&mut pls[q].deck.c[..k]);
                    pls[q].known_bottom = 0;
                }
            }
            return;
        }
        match rest {
            Rest::Shuffle => self.shuffle_deck(q),
            Rest::Keep => {
                // F49: the cards not taken stay on top in order; their owner, if choosing, knows them
                if self.actor() == q {
                    let pl = &mut self.p[q];
                    pl.known_top = pl.known_top.max(k as u8).min(pl.deck.len);
                    pl.known_bottom = pl.known_bottom.min(pl.deck.len - pl.known_top);
                }
            }
            Rest::Discard => {
                for _ in 0..k {
                    let c = self.p[q].deck.pop().unwrap();
                    self.p[q].discard.push(c);
                    // ---- FINAL C ----
                    let (by, er) = (self.actor(), self.choice.eff);
                    self.mill_event(pool, by, q, c, er);
                }
                self.deck_changed(q, k as u8, false);
            }
            Rest::Bottom => {
                // the top k cards go under the deck (keeping their order); the owner knows them
                let pl = &mut self.p[q];
                let d = pl.deck.len();
                pl.deck.c[..d].rotate_right(k);
                let kt = pl.known_top.saturating_sub(k as u8);
                pl.known_top = kt;
                pl.known_bottom = (pl.known_bottom + k as u8).min(pl.deck.len - kt);
                self.peek_under(q, k);
            }
            Rest::ShuffleBottom => {
                // shuffled, then under the deck: nobody knows their order
                let Game { p: pls, rng, .. } = self;
                let pl = &mut pls[q];
                let d = pl.deck.len();
                pl.deck.c[..d].rotate_right(k);
                rng.shuffle(&mut pl.deck.c[..k]);
                pl.known_top = pl.known_top.saturating_sub(k as u8);
                pl.known_bottom = 0;
                self.peek_under(q, k);
            }
        }
    }

    /// Open a Pokémon pick; false if there is no candidate.
    #[allow(clippy::too_many_arguments)]
    fn open_slot(&mut self, pool: &Pool, chooser: usize, sides: u8, bench_only: bool, eff: EffRef, step: u8, ctx: u8, left: u8) -> bool {
        self.choice = Choice { kind: ChoiceKind::PickSlot, purpose: Purpose::Effect, eff, step, sides, lo: bench_only as u8, min: 1, who: chooser as u8, ctx_slot: ctx, left, ..Choice::EMPTY };
        if !self.any_slot(pool, chooser) {
            return false;
        }
        self.phase = Phase::Choose(chooser as u8);
        true
    }

    /// Open a pick among the cards attached to `who`'s slot s; false if none qualifies.
    #[allow(clippy::too_many_arguments)]
    fn open_energy(&mut self, pool: &Pool, chooser: usize, who: usize, s: usize, n: u8, min: u8, eff: EffRef, step: u8, aux: u8) -> bool {
        self.choice = Choice { kind: ChoiceKind::PickEnergy, purpose: Purpose::Effect, eff, step, who: who as u8, ctx_slot: s as u8, left: n, min, aux, ..Choice::EMPTY };
        if n == 0 || s >= self.p[who].n as usize || !self.any_energy(pool) {
            return false;
        }
        self.phase = Phase::Choose(chooser as u8);
        true
    }

    fn open_amount(&mut self, chooser: usize, lo: u8, hi: u8, step: u8) {
        let ch = &mut self.choice;
        ch.kind = ChoiceKind::PickAmount;
        ch.lo = lo;
        ch.n_opts = hi.saturating_sub(lo) + 1;
        ch.step = step;
        self.phase = Phase::Choose(chooser as u8);
    }

    /// Apply one answer to the current decision.
    fn choose(&mut self, pool: &Pool, a: Action) {
        match (self.choice.kind, a) {
            (ChoiceKind::PickCard, Action::Pick(c)) => self.pick_card(pool, c),
            (ChoiceKind::PickCard, Action::StopPick) => self.close_pick(pool),
            (ChoiceKind::PickEnergy, Action::Pick(c)) => self.pick_energy(pool, c),
            (ChoiceKind::PickEnergy, Action::StopPick) => {
                if let Some(Effect::DiscardEnergy { .. } | Effect::MoveEnergy { .. }) = self.choice_effect(pool) {
                    self.de_finish(pool);
                } else {
                    self.x = self.choice.picked;
                    self.end_choice(pool);
                }
            }
            (ChoiceKind::PickSlot, Action::PickSlot(code)) => self.pick_slot(pool, code),
            (ChoiceKind::PickSlot, Action::StopPick) => {
                if self.choice.purpose == Purpose::AttachRecipient {
                    // no recipient: the card goes back where it came from
                    let c = self.choice.pending;
                    self.choice.pending = NONE;
                    self.choice.kind = ChoiceKind::PickCard;
                    self.choice.purpose = Purpose::Effect;
                    self.choice.picked = self.choice.picked.saturating_sub(1);
                    self.return_to_zone(c);
                    self.close_pick(pool);
                } else {
                    match self.choice_effect(pool) {
                        Some(Effect::AccelFromTop { .. }) => {
                            self.unattached_to_bottom();
                            self.end_choice(pool);
                        }
                        Some(Effect::DiscardEnergy { .. } | Effect::MoveEnergy { .. }) => self.de_finish(pool),
                        Some(Effect::DiscardTools { .. }) => {
                            self.x = self.choice.picked;
                            self.end_choice(pool);
                        }
                        Some(&Effect::DamageMulti { amount, ignore_wr, ignore_fx_all, .. }) => {
                            self.multi_damage(pool, amount, ignore_wr, ignore_fx_all);
                            self.end_choice(pool);
                        }
                        Some(Effect::MultiplyCounters { .. }) => {
                            self.mhits = [0; MAX_SLOTS];
                            self.end_choice(pool);
                        }
                        Some(Effect::EvolveFromDeck { .. }) => {
                            self.x = self.mhits.iter().filter(|&&h| h > 0).count() as u8;
                            self.mhits = [0; MAX_SLOTS];
                            self.end_choice(pool);
                        }
                        _ => self.end_choice(pool),
                    }
                }
            }

            (ChoiceKind::YesNo | ChoiceKind::PickAmount | ChoiceKind::PickOpt, Action::PickOpt(k)) => self.pick_opt(pool, k),
            _ => debug_assert!(false, "action {a:?} does not answer {:?}", self.choice.kind),
        }
    }

    /// AccelFromTop stopped early: the energy not attached joins the other looked-at cards,
    /// shuffled on the bottom of the deck (`aux` = how many are already there).
    fn unattached_to_bottom(&mut self) {
        let q = self.choice.who as usize;
        let k = self.n_hold as usize;
        let nr = self.choice.aux as usize;
        let pl = &mut self.p[q];
        let d = pl.deck.len();
        for i in (0..d).rev() {
            pl.deck.c[i + k] = pl.deck.c[i];
        }
        pl.deck.c[..k].copy_from_slice(&self.hold[..k]);
        pl.deck.len += k as u8;
        self.n_hold = 0;
        self.peek_under(q, k);
        let Game { p, rng, .. } = self;
        rng.shuffle(&mut p[q].deck.as_mut_slice()[..(nr + k).min(d + k)]);
    }

    fn return_to_zone(&mut self, c: u16) {
        let q = self.choice.who as usize;
        match self.choice.zone {
            Src::Discard => self.p[q].discard.push(c),
            Src::Hand | Src::OppHand => self.p[q].hand.push(c),
            _ => self.p[q].deck.push(c),
        }
    }

    /// The decision is over: back to the main phase and continue whatever was paused.
    fn end_choice(&mut self, pool: &Pool) {
        self.choice.pending = NONE;
        self.n_hold = 0;
        if matches!(self.phase, Phase::Choose(_)) {
            self.phase = Phase::Main;
        }
        self.resume_pending(pool);
    }

    /// Continue paused effect lists (innermost first), then a paused attack.
    fn resume_pending(&mut self, pool: &Pool) {
        loop {
            if self.is_over() || matches!(self.phase, Phase::Choose(_)) {
                return;
            }
            if self.n_resume > 0 {
                self.n_resume -= 1;
                let r = self.resume[self.n_resume as usize];
                self.run_effects_to(pool, r.player as usize, r.card, r.list, r.idx as usize, r.target as usize, r.end);
                continue;
            }
            if self.atk.active {
                self.attack_run(pool);
            } else if self.eot != 0 && self.phase == Phase::Main {
                // end-of-turn effects paused by a choice (F23): continue them, then the Checkup
                self.checkup(pool);
            }
            return;
        }
    }

    fn pick_card(&mut self, pool: &Pool, c: u16) {
        // ---- R5 P4 ----
        let q = self.choice.who as usize;
        if let Some(Effect::HandTopSwap) = self.choice_effect(pool) {
            // F49 (Gumshoos): the picked hand card and the top card of the deck switch places
            if let Some(h) = self.p[q].hand.position(c) {
                self.p[q].hand.swap_remove(h);
                if let Some(t) = self.p[q].deck.pop() {
                    self.p[q].hand.push(t);
                    self.deck_changed(q, 1, false);
                }
                let pl = &mut self.p[q];
                pl.deck.push(c);
                pl.known_top = (pl.known_top + 1).min(pl.deck.len);
                pl.known_bottom = pl.known_bottom.min(pl.deck.len - pl.known_top);
            }
            self.choice.picked = 1;
            self.x = 1;
            self.end_choice(pool);
            return;
        }
        let (lo, hi) = {
            let (_, lo, hi) = self.choice_region();
            (lo, hi)
        };
        let pos = {
            let (zone, _, _) = self.choice_region();
            zone[lo..hi].iter().position(|&x| x == c).map(|i| i + lo)
        };
        let Some(i) = pos else {
            debug_assert!(false, "pick of a card not in the zone: {c} {:?} {:?}", self.choice, self.p[q].hand.as_slice());
            return;
        };
        match self.choice.zone {
            Src::Discard | Src::OppDiscard => {
                self.p[q].discard.swap_remove(i);
            }
            Src::Hand | Src::OppHand => {
                self.p[q].hand.swap_remove(i);
            }
            Src::Top | Src::OppTop => {
                // the top `look` cards stay the top `look - 1` cards
                self.p[q].deck.swap_remove(i);
                self.choice.look -= 1;
                self.deck_changed(q, 1, false);
            }
            Src::Bottom => {
                let pl = &mut self.p[q];
                let d = pl.deck.len();
                pl.deck.c.copy_within(i + 1..d, i);
                pl.deck.len -= 1;
                self.choice.look -= 1;
                self.deck_changed(q, 0, true);
            }
            Src::Deck | Src::OppDeck => {
                self.p[q].deck.swap_remove(i);
            }
        }
        // which pool the pick counts toward (Search alt), and its types (distinct-type searches)
        let mut reveal = self.choice.zone == Src::Discard;
        if let Some(&Effect::Search { ref filter, alt, reveal: rv, .. }) = Game::eff_at(pool, self.choice.eff).filter(|_| self.choice.purpose == Purpose::Effect) {
            let d = pool.card(c);
            if !alt.is_none() {
                let main_left = self.pick_rule(pool).main_left;
                if !(main_left > 0 && self.cmatch(pool, &filter, c)) {
                    self.choice.picked_alt += 1;
                }
            }
            let tm = type_mask(d);
            self.ptypes |= tm;
            self.ctypes |= tm;
            reveal |= rv.unwrap_or(*filter != CardFilter::default() || !alt.is_none());
        }
        self.choice.picked += 1;
        self.choice.left = self.choice.left.saturating_sub(1);
        let ctx = self.choice.ctx_slot as usize;
        match self.choice.dest {
            Dst::Hand => {
                self.p[q].hand.push(c);
                if reveal && self.choice.zone != Src::Hand {
                    self.reveal_in_hand(q, c);
                }
            }
            Dst::Swap => {
                // the picked card replaces the Pokémon; the replaced card goes where the pick came from
                if ctx < self.p[q].n as usize {
                    let sl = &mut self.p[q].slots[ctx];
                    let k = sl.depth as usize - 1;
                    let old = sl.stack[k];
                    sl.stack[k] = c;
                    match self.choice.zone {
                        Src::Discard => self.p[q].discard.push(old),
                        _ => self.p[q].deck.push(old),
                    }
                    self.recount(pool, q, ctx);
                } else {
                    self.return_to_zone(c);
                }
            }

            Dst::Bench => {
                let n0 = self.p[q].n;
                self.bench_from_effect(pool, q, c);
                // F46: the benched Pokémon joins Sel (a later `MoveEnergy{to: Sel}`; side relative to the chooser)
                if self.p[q].n > n0 && (self.n_sel as usize) < self.sel.len() {
                    let side = (q != self.actor()) as u8;
                    self.sel[self.n_sel as usize] = side << 4 | n0;
                    self.n_sel += 1;
                }
            }
            Dst::Deck => self.p[q].deck.push(c),
            Dst::Discard => {
                self.p[q].discard.push(c);
                // ---- FINAL C ---- a card picked from a deck into the discard pile
                if pool.feat.milled && matches!(self.choice.zone, Src::Deck | Src::OppDeck | Src::Top | Src::OppTop | Src::Bottom) {
                    let (by, er) = (self.actor(), self.choice.eff);
                    self.mill_event(pool, by, q, c, er);
                }
            }
            Dst::Top | Dst::Bottom => {
                if (self.n_hold as usize) < MAX_HOLD {
                    self.hold[self.n_hold as usize] = c;
                    self.n_hold += 1;
                } else {
                    self.p[q].deck.push(c);
                }
            }
            // ---- FINAL B ---- a revealed hand card is held aside (not offered again) until the search ends
            Dst::Reveal => {
                if (self.n_hold as usize) < MAX_HOLD {
                    self.hold[self.n_hold as usize] = c;
                    self.n_hold += 1;
                    if self.n_hold as usize == MAX_HOLD {
                        self.choice.left = 0;
                    }
                } else {
                    self.p[q].hand.push(c);
                    self.choice.picked -= 1;
                    self.choice.left = 0;
                }
            }
            Dst::AttachSelf => {
                if pool.feat.locks2 && ctx < self.p[q].n as usize && self.choice.zone == Src::Hand && self.hand_attach_locked(pool, q, ctx, c) {
                    // [R5 P3] DefenderLock{attach_from_hand} (F42): the card stays in hand
                    self.p[q].hand.push(c);
                } else if ctx < self.p[q].n as usize {
                    self.attach_energy(pool, q, ctx, c);
                    // [R5 P3] an Energy card attached from hand (F43)
                    if pool.feat.triggers2 && self.choice.zone == Src::Hand && pool.card(c).kind == Kind::Energy {
                        self.emit(pool, ev::ATTACH, q, ctx);
                    }
                } else {
                    self.p[q].discard.push(c);
                }
            }
            Dst::AttachSel => {
                let s = if self.n_sel > 0 { (self.sel[0] & 15) as usize } else { 0 };
                if pool.feat.locks2 && s < self.p[q].n as usize && self.choice.zone == Src::Hand && self.hand_attach_locked(pool, q, s, c) {
                    // [R5 P3] DefenderLock{attach_from_hand} (F42): the card stays in hand
                    self.p[q].hand.push(c);
                } else if s < self.p[q].n as usize {
                    self.attach_energy(pool, q, s, c);
                    // [R5 P3] an Energy card attached from hand (F43)
                    if pool.feat.triggers2 && self.choice.zone == Src::Hand && pool.card(c).kind == Kind::Energy {
                        self.emit(pool, ev::ATTACH, q, s);
                    }
                } else {
                    self.p[q].discard.push(c);
                }
            }
            Dst::Evolve => {
                if ctx < self.p[q].n as usize {
                    self.evolve_slot(pool, q, ctx, c);
                    if let Some(Effect::EvolveFromDeck { .. }) = Game::eff_at(pool, self.choice.eff) {
                        // F26: remember the evolved Pokémon (X, Sel)
                        self.mhits[ctx] = 1;
                        let code = ctx as u8;
                        if !self.sel[..self.n_sel as usize].contains(&code) && (self.n_sel as usize) < self.sel.len() {
                            self.sel[self.n_sel as usize] = code;
                            self.n_sel += 1;
                        }
                    }
                } else {
                    self.p[q].discard.push(c);
                }
            }
            Dst::AttachChosen => {
                // [Final B] a card from the opponent's zone goes to one of their Pokémon (Mischievous Painting)
                let sides = if self.attach_from_opp(pool) { 2 } else { 1 };
                let ch = &mut self.choice;
                ch.pending = c;
                ch.kind = ChoiceKind::PickSlot;
                ch.purpose = Purpose::AttachRecipient;
                ch.sides = sides;
                ch.lo = 0;
                return;
            }
        }
        self.after_card_pick(pool);
    }

    fn after_card_pick(&mut self, pool: &Pool) {
        if self.choice.left == 0 || !self.has_candidate(pool) {
            self.close_pick(pool);
        }
    }

    /// A card pick is over: shuffle a searched deck, place held cards, continue.
    fn close_pick(&mut self, pool: &Pool) {
        // ---- R5 P4 ----
        let ch = self.choice;
        let q = ch.who as usize;
        if matches!(ch.zone, Src::Top | Src::Bottom) {
            self.rest_of_look(pool, q);
        } else if ch.zone == Src::Deck || ch.dest == Dst::Deck {
            self.shuffle_deck(q);
        }
        let k = self.n_hold as usize;
        // ---- FINAL B ---- the revealed hand cards go back into the hand, known to the opponent; cards
        // put back on top of the opponent's deck (Fortunate Eye) are known to the chooser, not to their owner
        let chooser = self.actor();
        if k > 0 && ch.dest == Dst::Reveal {
            for i in 0..k {
                let c = self.hold[i];
                self.p[q].hand.push(c);
                self.reveal_in_hand(q, c);
            }
            self.n_hold = 0;
        } else if k > 0 && ch.dest == Dst::Top && chooser != q && matches!(ch.zone, Src::Top | Src::Deck | Src::Bottom) {
            let pl = &mut self.p[q];
            for i in (0..k).rev() {
                pl.deck.push(self.hold[i]);
            }
            pl.known_top = 0;
            self.n_hold = 0;
            let kept = if ch.zone == Src::Top && matches!(Game::eff_at(pool, ch.eff), Some(Effect::Search { rest: Rest::Keep, .. })) { ch.look as usize } else { 0 };
            self.peek_set(chooser, k + kept);
        }
        let k = self.n_hold as usize;
        if k > 0 {
            let pl = &mut self.p[q];
            match ch.dest {
                Dst::Bottom => {
                    let d = pl.deck.len();
                    for i in (0..d).rev() {
                        pl.deck.c[i + k] = pl.deck.c[i];
                    }
                    pl.deck.c[..k].copy_from_slice(&self.hold[..k]);
                    pl.deck.len += k as u8;
                    // the owner knows the order of what they put there (F11)
                    pl.known_bottom = (pl.known_bottom + k as u8).min(pl.deck.len - pl.known_top);
                    let o = 1 - q;
                    let pk = &mut self.p[o];
                    if pk.peek_n != 0 {
                        pk.peek_lo = pk.peek_lo.saturating_add(k as u8);
                    }
                }
                _ => {
                    for i in (0..k).rev() {
                        pl.deck.push(self.hold[i]);
                    }
                    pl.known_top = (pl.known_top + k as u8).min(pl.deck.len);
                    pl.known_bottom = pl.known_bottom.min(pl.deck.len - pl.known_top);
                }
            }
            self.n_hold = 0;
        }

        self.x = ch.picked;
        if ch.purpose == Purpose::Effect {
            if let Some(&Effect::EvolveFromDeck { target, wh, .. }) = Game::eff_at(pool, ch.eff) {
                self.x = self.mhits.iter().filter(|&&h| h > 0).count() as u8;
                // "up to n of your Pokémon": the next target
                if target == EvoTarget::Choose && ch.aux > 0 && self.open_slot(pool, q, 1, wh == Where::Bench, ch.eff, 1, 0, ch.aux) {
                    self.choice.min = 0;
                    return;
                }
                self.mhits = [0; MAX_SLOTS];
            }
        }
        if ch.purpose == Purpose::TrainerCost && self.in_flight != NONE {
            let c = self.in_flight;
            self.in_flight = NONE;
            self.p[self.cur as usize].discard.push(c);
        }
        // A Pokémon played from the hand to evolve through an effect (Rare Candy) is "played from your hand to
        // evolve": its OnEvolve ability (Alakazam's Psychic Draw, ...) and the evolve-from-hand event fire like a
        // normal Evolve once the pick has closed (trigger() needs Phase::Main). Evolutions from the deck do not.
        let s = ch.ctx_slot as usize;
        if ch.dest == Dst::Evolve && ch.zone == Src::Hand && ch.picked > 0 && s < self.p[q].n as usize && self.p[q].slots[s].depth > 0 {
            self.choice.pending = NONE;
            self.n_hold = 0;
            if matches!(self.phase, Phase::Choose(_)) {
                self.phase = Phase::Main;
            }
            let sl = &self.p[q].slots[s];
            let c = sl.stack[sl.depth as usize - 1];
            if pool.feat.triggers2 {
                self.emit(pool, ev::EVOLVE, q, s);
            }
            self.trigger(pool, q, c, Trigger::OnEvolve, s);
            self.resume_pending(pool);
            return;
        }
        self.end_choice(pool);
    }

    fn pick_energy(&mut self, pool: &Pool, c: u16) {
        let ch = self.choice;
        let (q, s) = (ch.who as usize, ch.ctx_slot as usize);
        let Some(k) = self.energy_index(q, s, c) else {
            debug_assert!(false, "pick of an energy not attached");
            return;
        };
        if ch.purpose == Purpose::RetreatPay {
            let before = self.p[q].slots[s].etotal;
            self.discard_energy(pool, q, s, k);
            let paid = before - self.p[q].slots[s].etotal;
            self.choice.left = ch.left.saturating_sub(paid.max(1));
            if self.choice.left == 0 || self.p[q].slots[s].n_energy == 0 {
                self.finish_retreat(q, ch.aux as usize);
                self.end_choice(pool);
            }
            return;
        }
        let Some(e) = Game::eff_at(pool, ch.eff) else {
            self.end_choice(pool);
            return;
        };
        match *e {
            Effect::DiscardEnergy { dest, .. } => {
                let uid = self.p[q].slots[s].uid;
                let c = self.remove_energy(pool, q, s, k);
                match dest {
                    EDest::Discard => self.energy_discarded(pool, q, uid, c),
                    EDest::Deck => self.p[q].deck.push(c),
                    EDest::Hand => {
                        self.p[q].hand.push(c);
                        self.reveal_in_hand(q, c);
                    }
                }
                let p = self.actor();
                if !self.de_unit(pool, p, ch.eff, ch.aux as usize, ch.picked + 1) {
                    self.end_choice(pool);
                }
            }
            Effect::MoveEnergy { to, .. } => {
                // the card stays attached until its recipient is picked
                let p = self.actor();
                let side = (q != p) as u8;
                let ch2 = Choice {
                    kind: ChoiceKind::PickSlot,
                    purpose: Purpose::Effect,
                    eff: ch.eff,
                    step: 3,
                    sides: if to.opp() { 2 } else { 1 },
                    who: p as u8,
                    ctx_slot: side << 4 | s as u8,
                    cardx: c,
                    picked: ch.picked,
                    min: u8::MAX,
                    left: ch.left,
                    aux: ch.aux,
                    ..Choice::EMPTY
                };
                self.choice = ch2;
                if !self.any_slot(pool, p) && !self.de_unit(pool, p, ch.eff, ch.aux as usize, ch.picked) {
                    self.end_choice(pool);
                }
            }
            Effect::OppEnergyDiscard { .. } => {
                self.discard_energy(pool, q, s, k);
                self.end_choice(pool);
            }
            Effect::MoveAttackerEnergyToBench => {
                // the card stays on the Attacking Pokémon until its Benched recipient is picked
                let p = self.actor();
                self.choice = Choice { kind: ChoiceKind::PickSlot, purpose: Purpose::Effect, eff: ch.eff, step: 2, sides: 2, lo: 1, min: 1, who: p as u8, ctx_slot: s as u8, cardx: c, ..Choice::EMPTY };
                if !self.any_slot(pool, p) {
                    self.end_choice(pool);
                }
            }
            Effect::MoveBasicEnergy => {
                let c = self.remove_energy(pool, q, s, k);
                let to = ch.aux as usize;
                if to < self.p[q].n as usize {
                    self.attach_energy(pool, q, to, c);
                } else {
                    self.p[q].discard.push(c);
                }
                self.end_choice(pool);
            }
            _ => {
                // SelfEnergyToHand / DiscardSelfEnergy / DiscardOppEnergy: n picks
                let uid = self.p[q].slots[s].uid;
                let c = self.remove_energy(pool, q, s, k);
                if matches!(e, Effect::SelfEnergyToHand { .. }) {
                    self.p[q].hand.push(c);
                    self.reveal_in_hand(q, c);
                } else {
                    self.energy_discarded(pool, q, uid, c);
                }
                self.choice.picked += 1;
                self.choice.left = self.choice.left.saturating_sub(1);
                if self.choice.left == 0 || !self.any_energy(pool) {
                    self.x = self.choice.picked;
                    self.end_choice(pool);
                }
            }
        }
    }

    fn pick_slot(&mut self, pool: &Pool, code: u8) {
        let chooser = self.actor();
        let (side, s) = ((code >> 4) as usize, (code & 15) as usize);
        let t = if side == 0 { chooser } else { 1 - chooser };
        let ch = self.choice;
        let picks_pokemon = !matches!(self.choice_effect(pool), Some(Effect::DiscardEnergy { .. } | Effect::MoveEnergy { .. } | Effect::DiscardTools { .. }));
        if picks_pokemon && (self.n_sel as usize) < self.sel.len() {
            self.sel[self.n_sel as usize] = code;
            self.n_sel += 1;
        }
        if ch.purpose == Purpose::AttachRecipient {
            let c = ch.pending;
            self.choice.pending = NONE;
            self.choice.kind = ChoiceKind::PickCard;
            self.choice.purpose = Purpose::Effect;
            // [R5 P5] F51 `each_target`: this recipient is done
            if let Some(Effect::Attach { each_target: true, .. }) = Game::eff_at(pool, ch.eff) {
                self.mhits[s] = 1;
            }
            self.attach_energy(pool, t, s, c);
            // [R5 P3] an Energy card attached from hand (F43)
            if pool.feat.triggers2 && ch.zone == Src::Hand && pool.card(c).kind == Kind::Energy {
                self.emit(pool, ev::ATTACH, t, s);
            }
            self.after_card_pick(pool);
            return;
        }
        if ch.purpose == Purpose::BenchDiscard {
            // F27: the Bench is too big; check_bench reopens this at the end of the step if needed
            self.discard_from_play(t, s);
            self.end_choice(pool);
            return;
        }
        let Some(e) = Game::eff_at(pool, ch.eff) else {
            self.end_choice(pool);
            return;
        };
        let p = chooser;
        let o = 1 - p;
        match (e, ch.step) {
            (&Effect::EvolveFromDeck { from, .. }, 1) => {
                // the Pokémon to evolve is picked; now the card from the deck
                let zone = if from == Src::Hand { Src::Hand } else { Src::Deck };
                if self.open_pick(pool, p, p, zone, 0, Dst::Evolve, 1, 0, ch.eff, s) {
                    self.choice.aux = ch.left.saturating_sub(1);
                } else {
                    self.mhits = [0; MAX_SLOTS];
                    self.end_choice(pool);
                }
            }
            (&Effect::Devolve { any_number, dest, .. }, 1) => {
                if !self.devolve_pick(pool, p, t, s, any_number, dest, ch.eff) {
                    self.end_choice(pool);
                }
            }
            // target of a targeted effect used outside a Trainer (abilities)
            (Effect::Gust | Effect::CoinGust | Effect::GustAndSwitch | Effect::OppEnergyDiscard { .. }, 0) => {
                if !self.apply_effect(pool, p, e, s, ch.eff) {
                    self.end_choice(pool);
                }
            }
            (Effect::GustChoose, 0) => {
                self.swap_active(t, s);
                self.end_choice(pool);
            }
            (&Effect::Attach { from, .. }, 1) => {
                // the one recipient (Sel) is chosen; now up to `left` cards
                if !self.open_pick(pool, p, p, from, 0, Dst::AttachSel, ch.left, 0, ch.eff, ch.ctx_slot as usize) {
                    self.x = 0;
                    self.end_choice(pool);
                }
            }
            (Effect::DiscardEnergy { .. } | Effect::MoveEnergy { .. }, 1) => {
                // holder picked: now the card on it (must pick one)
                self.choice = Choice {
                    kind: ChoiceKind::PickEnergy,
                    purpose: Purpose::Effect,
                    eff: ch.eff,
                    step: 2,
                    who: t as u8,
                    ctx_slot: s as u8,
                    picked: ch.picked,
                    min: ch.picked + 1,
                    left: ch.left,
                    aux: ch.aux,
                    ..Choice::EMPTY
                };
            }
            (&Effect::MoveEnergy { one_target, .. }, 3) => {
                if one_target {
                    self.mhits[s] = 1;
                }
                let (hs, hslot) = ((ch.ctx_slot >> 4) as usize, (ch.ctx_slot & 15) as usize);
                let ht = if hs == 0 { p } else { o };
                if let Some(k) = self.energy_index(ht, hslot, ch.cardx) {
                    let c = self.remove_energy(pool, ht, hslot, k);
                    self.attach_energy(pool, t, s, c);
                }
                if !self.de_unit(pool, p, ch.eff, ch.aux as usize, ch.picked + 1) {
                    self.end_choice(pool);
                }
            }
            (Effect::DiscardTools { .. }, 1) => {
                // ---- FINAL C ---- 2 different Tools (Multi Adapter): which one is a decision (PickOpt, step 2)
                let sl = &self.p[t].slots[s];
                if sl.tool2 != NONE && sl.tool2 != sl.tool {
                    self.choice.kind = ChoiceKind::PickOpt;
                    self.choice.step = 2;
                    self.choice.n_opts = 2;
                    self.choice.cardx = (t << 4 | s) as u16;
                    return;
                }
                let tool = self.p[t].slots[s].tool;
                if self.p[t].slots[s].remove_tool(tool) {
                    self.p[t].discard.push(tool);
                }
                self.choice.picked += 1;
                self.choice.left = self.choice.left.saturating_sub(1);
                if self.choice.left == 0 || !self.any_slot(pool, p) {
                    self.x = self.choice.picked;
                    self.end_choice(pool);
                }
            }
            (Effect::ShuffleOwnBench, 1) => {
                self.remove_from_play(t, s, false);
                self.end_choice(pool);
            }
            (Effect::GustAndSwitch | Effect::SwitchSelf | Effect::SwitchOwn { .. }, 1) => {
                self.swap_active(t, s);
                self.end_choice(pool);
            }
            (Effect::MoveBasicEnergy, 1) => {
                // source picked; now the energy card on it (aux = recipient)
                if !self.open_energy(pool, p, p, s, 1, 1, ch.eff, 2, ch.ctx_slot) {
                    self.end_choice(pool);
                }
            }
            (&Effect::PlaceCounters { n, targets, per_x, .. }, 1) => {
                let n = if per_x { n as u16 * self.x as u16 } else { n as u16 };
                self.p[t].slots[s].damage += n * 10;
                if targets > 1 {
                    // F35: the next different target
                    self.mhits[s] = 1;
                    self.choice.picked += 1;
                    self.choice.left = self.choice.left.saturating_sub(1);
                    if self.choice.left == 0 || !self.any_slot(pool, p) {
                        self.mhits = [0; MAX_SLOTS];
                        self.end_choice(pool);
                    }
                } else {
                    self.end_choice(pool);
                }
            }
            (Effect::DistributeCounters { .. }, 1) => {
                // how many of the remaining counters go here ("in any way you like")
                let only = {
                    let mut k = 0;
                    for side in 0..2usize {
                        if ch.sides & (1 << side) != 0 {
                            let tt = if side == 0 { p } else { o };
                            k += (ch.lo as usize..self.p[tt].n as usize).filter(|&x| self.slot_ok(pool, p, tt, x)).count();
                        }
                    }
                    k <= 1
                };
                if only || ch.left <= 1 {
                    self.p[t].slots[s].damage += ch.left as u16 * 10;
                    self.end_choice(pool);
                } else {
                    self.choice.ctx_slot = code;
                    self.open_amount(p, 1, ch.left, 2);
                }
            }
            (Effect::MoveCounters { .. }, 1) => {
                // source (mine) picked; now the destination
                let src = s as u8;
                if !self.open_slot(pool, p, 2, false, ch.eff, 2, src, 0) {
                    self.end_choice(pool);
                }
            }
            (&Effect::MoveCounters { n }, 2) => {
                let src = ch.ctx_slot as usize;
                let have = (self.p[p].slots[src].damage / 10).min(255) as u8;
                self.choice.aux = s as u8;
                self.open_amount(p, 0, n.min(have), 3);
            }
            (&Effect::Snipe { amount, .. }, 1) | (&Effect::DamageAny { amount, .. }, 1) => {
                // W/R only on the Active; everything else per §3.0
                self.hit(pool, t, s, amount as i32, 0);
                self.end_choice(pool);
            }
            (&Effect::ToTarget { per_target_counter, .. }, 1) => {
                self.atk.target = s as u8;
                if per_target_counter > 0 {
                    self.atk.dmg += per_target_counter as i32 * (self.p[t].slots[s].damage / 10) as i32;
                }
                self.end_choice(pool);
            }
            (&Effect::DamageMulti { amount, ignore_wr, ignore_fx_all, .. }, 1) => {
                self.mhits[s] = self.mhits[s].saturating_add(1);
                self.choice.picked += 1;
                self.choice.left = self.choice.left.saturating_sub(1);
                if self.choice.left == 0 || !self.any_slot(pool, p) {
                    self.multi_damage(pool, amount, ignore_wr, ignore_fx_all);
                    self.end_choice(pool);
                }
            }
            (&Effect::MultiplyCounters { factor, .. }, 1) => {
                self.mhits[s] = 1;
                let sl = &mut self.p[t].slots[s];
                sl.damage = sl.damage.saturating_mul(factor as u16);
                self.choice.picked += 1;
                self.choice.left = self.choice.left.saturating_sub(1);
                if self.choice.left == 0 || !self.any_slot(pool, p) {
                    self.mhits = [0; MAX_SLOTS];
                    self.end_choice(pool);
                }
            }
            (Effect::ShuffleOppBench { .. }, 1) => {
                self.remove_from_play(t, s, false);
                self.choice.picked += 1;
                self.choice.left = self.choice.left.saturating_sub(1);
                if self.choice.left == 0 || !self.any_slot(pool, p) {
                    self.end_choice(pool);
                }
            }
            (&Effect::MoveCountersChoose { to, .. }, 1) => {
                // source picked; now the destination
                let left = self.choice.left;
                let min = self.choice.min;
                let sides = if to.opp() { 2 } else { 1 };
                if self.open_slot(pool, p, sides, matches!(to, ESlot::OwnBench | ESlot::OppBench), ch.eff, 2, code, left) {
                    self.choice.min = 1;
                    self.choice.aux = min;
                } else {
                    self.end_choice(pool);
                }
            }
            (&Effect::MoveCountersChoose { all, .. }, 2) => {
                let (hs, hslot) = ((ch.ctx_slot >> 4) as usize, (ch.ctx_slot & 15) as usize);
                let ht = if hs == 0 { p } else { o };
                let amt = if all { self.p[ht].slots[hslot].damage } else { 10.min(self.p[ht].slots[hslot].damage) };
                self.p[ht].slots[hslot].damage -= amt;
                self.p[t].slots[s].damage += amt;
                let left = ch.left.saturating_sub(1);
                // "any number … in any way you like": 1 counter per (source, destination) pick, until StopPick
                if all || left == 0 || !self.open_slot(pool, p, if matches!(Game::eff_at(pool, ch.eff), Some(Effect::MoveCountersChoose { from, .. }) if from.opp()) { 2 } else { 1 }, false, ch.eff, 1, 0, left) {
                    self.end_choice(pool);
                } else {
                    self.choice.min = 0;
                }
            }
            (&Effect::Heal { amount, full, .. }, 1) => {
                // [R5 P5] `full` (F45); X = 1 if damage was healed ("if you healed any damage")
                let before = self.p[t].slots[s].damage;
                self.heal(pool, t, s, if full { before } else { amount });
                self.x = (self.p[t].slots[s].damage < before) as u8;
                self.end_choice(pool);
            }
            (Effect::MoveAttackerEnergyToBench, 2) => {
                let (a, sa) = (1 - p, ch.ctx_slot as usize);
                if let Some(k) = self.energy_index(a, sa, ch.cardx) {
                    let c = self.remove_energy(pool, a, sa, k);
                    self.attach_energy(pool, a, s, c);
                }
                self.end_choice(pool);
            }
            (Effect::AccelFromTop { .. }, 1) => {
                let c = self.hold[0];
                let k = self.n_hold as usize;
                self.hold.copy_within(1..k, 0);
                self.n_hold -= 1;
                self.attach_energy(pool, t, s, c);
                if self.n_hold == 0 {
                    self.end_choice(pool);
                }
            }
            // ---- round 5: what a PickSlot of a new op does ----
            // ---- R5 P1 ----
            // ---- R5 P2 ----
            // ---- R5 P3 ----
            // ---- R5 P4 ----
            (Effect::KnockOut { .. }, 1) => {
                self.ko_slot(pool, t, s);
                self.end_choice(pool);
            }
            (_, Game::USE_TARGET_STEP) => {
                // F46 UseTrainer: the target of the used Trainer; its effect list goes on with it
                if self.n_resume > 0 {
                    self.resume[self.n_resume as usize - 1].target = s as u8;
                }
                self.end_choice(pool);
            }
            // ---- R5 P5 ----
            // ---- FINAL A ----
            (Effect::GustFilter { .. }, 0) => {
                self.swap_active(t, s);
                self.end_choice(pool);
            }
            (Effect::BenchToHand, 1) => {
                self.remove_from_play(t, s, true);
                self.end_choice(pool);
            }
            _ => self.end_choice(pool),
        }
    }

    fn pick_opt(&mut self, pool: &Pool, k: u8) {
        let ch = self.choice;
        match ch.purpose {
            Purpose::MulliganDraw => {
                let i = ch.aux as usize;
                for _ in 0..k.min(ch.n_opts.saturating_sub(1)) {
                    self.draw(i);
                }
                self.place_prizes(i);
                self.mull_pend[i] = 0;
                self.open_mulligan();
            }
            // ---- FINAL C ----
            Purpose::KoToYes => self.koto_answer(pool, k == 1),
            Purpose::ToolExcess => self.tool_excess_answer(pool, k),
            Purpose::RunYesNo => {
                if k == 0 {
                    self.n_resume = self.n_resume.saturating_sub(1);
                } else if ch.aux == 1 && self.n_resume > 0 {
                    let r = self.resume[self.n_resume as usize - 1];
                    if let Some(ab) = &pool.card(r.card).ability {
                        self.use_group(r.player as usize, ab.group);
                    }
                }
                self.end_choice(pool);
            }
            _ => {
                let Some(e) = Game::eff_at(pool, ch.eff) else {
                    self.end_choice(pool);
                    return;
                };
                let p = self.actor();
                match (*e, ch.step) {
                    // ---- FINAL C ---- DiscardTargetTool (Ruffian) on a Pokémon with 2 Tools: 0 = `tool`, 1 = `tool2`
                    (Effect::DiscardTargetTool, _) => {
                        let (o, s) = (1 - p, ch.ctx_slot as usize);
                        if s < self.p[o].n as usize {
                            let sl = self.p[o].slots[s];
                            let tool = if k == 1 { sl.tool2 } else { sl.tool };
                            if self.p[o].slots[s].remove_tool(tool) {
                                self.p[o].discard.push(tool);
                            }
                        }
                        self.end_choice(pool);
                    }
                    // ---- FINAL C ---- DiscardTools on a Pokémon with 2 Tools: 0 = `tool`, 1 = `tool2`; then the
                    // Pokémon picks go on
                    (Effect::DiscardTools { .. }, 2) => {
                        let (t, s) = ((ch.cardx >> 4) as usize & 1, (ch.cardx & 15) as usize);
                        let sl = self.p[t].slots[s];
                        let tool = if k == 1 { sl.tool2 } else { sl.tool };
                        if self.p[t].slots[s].remove_tool(tool) {
                            self.p[t].discard.push(tool);
                        }
                        self.choice.kind = ChoiceKind::PickSlot;
                        self.choice.step = 1;
                        self.choice.n_opts = 0;
                        self.choice.cardx = NONE;
                        self.choice.picked += 1;
                        self.choice.left = self.choice.left.saturating_sub(1);
                        if self.choice.left == 0 || !self.any_slot(pool, p) {
                            self.x = self.choice.picked;
                            self.end_choice(pool);
                        }
                    }
                    (Effect::Optional { n, els, .. }, _) => {
                        if k == 0 {
                            self.decline(ch.eff, n);
                        } else if els > 0 {
                            // [R5 P4] yes: the n effects, not the `else` block
                            self.accept_else(ch.eff, n, els);
                        }
                        self.end_choice(pool);
                    }
                    (Effect::DistributeCounters { r#where, .. }, 2) => {
                        let amt = ch.lo + k;
                        let (side, s) = ((ch.ctx_slot >> 4) as usize, (ch.ctx_slot & 15) as usize);
                        let t = if side == 0 { p } else { 1 - p };
                        self.p[t].slots[s].damage += amt as u16 * 10;
                        let left = ch.left.saturating_sub(amt);
                        if left == 0 || !self.open_slot(pool, p, ch.sides, r#where == Where::Bench, ch.eff, 1, 0, left) {
                            self.end_choice(pool);
                        }
                    }
                    (Effect::MoveCounters { .. }, 3) => {
                        let amt = (ch.lo + k) as u16 * 10;
                        let (src, dst) = (ch.ctx_slot as usize, ch.aux as usize);
                        let amt = amt.min(self.p[p].slots[src].damage);
                        self.p[p].slots[src].damage -= amt;
                        self.p[1 - p].slots[dst].damage += amt;
                        self.end_choice(pool);
                    }
                    (Effect::CopyAttack { .. }, _) => {
                        match self.copy_option(pool, k as usize) {
                            Some((c, j)) => self.start_copy(pool, c, j),
                            None => self.atk.flags |= af::FAIL,
                        }
                        self.end_choice(pool);
                    }
                    (Effect::Devolve { dest, .. }, 2) => {
                        let amt = ch.lo + k;
                        let (side, s) = ((ch.ctx_slot >> 4) as usize, (ch.ctx_slot & 15) as usize);
                        let t = if side == 0 { p } else { 1 - p };
                        self.devolve(pool, t, s, amt, dest);
                        self.end_choice(pool);
                    }
                    (Effect::CureOne, _) => {
                        // option k = the k-th condition the Active has
                        let st = self.p[p].status;
                        if let Some(bit) = [POISON, BURN, ASLEEP, PARA, CONF].into_iter().filter(|&b| st & b != 0).nth(k as usize) {
                            self.p[p].status &= !bit;
                        }
                        self.end_choice(pool);
                    }
                    (Effect::LockDefenderAttack, _) => {
                        let o = 1 - p;
                        if self.p[o].n > 0 && !self.p[o].need_active {
                            let turn = self.turn + 1;
                            self.p[o].slots[0].lock_attack(turn, k);
                        }
                        self.end_choice(pool);
                    }
                    // ---- round 5: PickOpt / PickAmount answers of new ops ----
                    // ---- R5 P1 ----
                    // ---- R5 P2 ----
                    (Effect::StatusChoose { options }, _) => {
                        // option k = the k-th set bit of `options` (POISON, BURN, ASLEEP, PARA, CONF order)
                        let o = 1 - p;
                        if let Some(st) = [Status::Poisoned, Status::Burned, Status::Asleep, Status::Paralyzed, Status::Confused].into_iter().filter(|s| options & s.bit() != 0).nth(k as usize) {
                            self.inflict(pool, o, st);
                        }
                        self.end_choice(pool);
                    }
                    (Effect::ToolReflip { once_per_turn }, _) => {
                        // ---- FINAL A ---- F53 v2: yes = the shown coins are ignored and flipped again (live);
                        // no = the batch uses the shown coins
                        if k == 1 {
                            if once_per_turn {
                                self.p[p].reflip_turn = self.turn;
                            }
                            self.atk.cb_mode = 0;
                        } else {
                            self.atk.cb_mode = 2;
                            self.atk.cb_pos = 0;
                        }
                        self.end_choice(pool);
                    }
                    // ---- R5 P3 ----
                    // ---- R5 P4 ----
                    (Effect::UseTrainer { from, filter, costs, .. }, _) => {
                        // F46: option k = the k-th candidate (the last option of an optional one declines); its
                        // effect list runs next, as this effect, with its target picked first (NO_TARGET)
                        let mut buf = [(NONE, 0u8); 8];
                        let n = self.use_candidates(pool, p, from, filter, costs, &mut buf);
                        if (k as usize) < n {
                            let (c, list) = buf[k as usize];
                            self.push_resume(Resume { card: c, list, idx: 0, target: NO_TARGET, player: p as u8, end: 0 });
                            // ---- FINAL B ---- a discard cost is paid first (the player picks the cards)
                            let cost = pool.card(c).discard_cost;
                            if cost > 0 {
                                if self.p[p].hand.len() <= cost as usize {
                                    while let Some(x) = self.p[p].hand.pop() {
                                        self.p[p].discard.push(x);
                                    }
                                } else {
                                    self.choice = Choice { kind: ChoiceKind::PickCard, purpose: Purpose::TrainerCost, zone: Src::Hand, dest: Dst::Discard, who: p as u8, left: cost, min: cost, ..Choice::EMPTY };
                                    self.phase = Phase::Choose(p as u8);
                                    return;
                                }
                            }
                        }
                        self.end_choice(pool);
                    }
                    (Effect::PrizeFaceUp { .. }, _) => {
                        self.x = 0;
                        if k == 1 && self.prize_face_up(p).is_some() {
                            self.x = 1;
                        }
                        self.end_choice(pool);
                    }
                    (Effect::PrizeHandSwap, _) => {
                        // yes: the face-up Prize (aux) and the revealed hand card (cardx) switch places
                        let o = 1 - p;
                        let j = ch.aux as usize;
                        if k == 1 && j < self.p[o].prizes.len() {
                            if let Some(h) = self.p[o].hand.position(ch.cardx) {
                                let pz = self.p[o].prizes.c[j];
                                self.p[o].prizes.c[j] = ch.cardx;
                                self.p[o].hand.c[h] = pz;
                                self.reveal_in_hand(o, pz);
                            }
                        }
                        // [Final B] that Prize is face up now (no longer only seen)
                        self.p[p].pz_seen &= !(1u8 << j.min(7));
                        self.end_choice(pool);
                    }
                    // ---- R5 P5 ----
                    // ---- FINAL B ----
                    (Effect::LookPrize, _) => {
                        // option k = the k-th face-down Prize of the opponent not seen yet
                        let m = self.look_prize_options(p);
                        if let Some(j) = (0..6).filter(|&i| m & (1 << i) != 0).nth(k as usize) {
                            let o = 1 - p;
                            let c = self.p[o].prizes.c[j];
                            self.p[p].pz_seen |= 1 << j;
                            self.p[p].pz_c[j] = c;
                            self.mark_public(o, c);
                        }
                        self.end_choice(pool);
                    }
                    _ => self.end_choice(pool),
                }
            }
        }
    }

    /// "You may" answered no: the next n effects after the Optional at `er` don't happen.
    fn decline(&mut self, er: EffRef, n: u8) {
        if er.list >= ATK_LIST && self.atk.active {
            self.atk_off(er.idx as usize + 1, n as usize);
        } else if self.n_resume > 0 {
            let r = &mut self.resume[self.n_resume as usize - 1];
            r.idx = r.idx.saturating_add(n);
        }
    }

    /// [R5 P4] "you may" answered yes with an `else` block (F46): the `els` effects after the n ones don't happen.
    fn accept_else(&mut self, er: EffRef, n: u8, els: u8) {
        if er.list >= ATK_LIST && self.atk.active {
            self.atk_off(er.idx as usize + 1 + n as usize, els as usize);
        } else if self.n_resume > 0 {
            // the paused list goes on after the else block; the n effects run first, as a bounded block
            let r = self.resume[self.n_resume as usize - 1];
            let stop = r.idx.saturating_add(n);
            self.resume[self.n_resume as usize - 1].idx = stop.saturating_add(els);
            self.push_resume(Resume { end: stop, ..r });
        }
    }

    #[inline]
    fn atk_off(&mut self, from: usize, n: usize) {
        for k in from..(from + n).min(64) {
            self.atk.on &= !(1u64 << k);
        }
    }

    /// Can effect `e` (the one after an `Optional`) be done at all? (slot = the effect's own Pokémon)
    fn feasible(&self, pool: &Pool, p: usize, e: &Effect, slot: usize, kind: u8) -> bool {
        let pl = &self.p[p];
        let sl = &pl.slots[slot.min(MAX_SLOTS - 1)];
        match *e {
            // "all" amounts (n >= 99): at least 1 card (F30 c)
            Effect::DiscardSelfEnergy { n } | Effect::SelfEnergyToHand { n } => slot < pl.n as usize && sl.n_energy >= if n >= 99 { 1 } else { n },
            Effect::DiscardFromHand { n, ref filter, min, upto, .. } => {
                let k = pl.hand.as_slice().iter().filter(|&&c| self.cmatch(pool, filter, c)).count();
                k >= min.unwrap_or(if upto { 0 } else { n }).max(1) as usize
            }
            Effect::DiscardEnergy { who, n, ref filter, min, upto, all, .. } => {
                let t = if who.opp() { 1 - p } else { p };
                let k: usize = (0..self.p[t].n as usize).filter(|&s| self.eslot_ok(who, p, t, s, slot, None) && self.fx_ok(pool, kind, p, t, s)).map(|s| self.matching_energy(pool, t, s, filter) as usize).sum();
                k > 0 && (all || n >= 99 || k >= min.unwrap_or(if upto { 0 } else { n }) as usize)
            }
            Effect::MoveEnergy { from, .. } => {
                let t = if from.opp() { 1 - p } else { p };
                (0..self.p[t].n as usize).any(|s| self.de_holder_ok(pool, e, kind, p, t, s, slot))
            }
            Effect::DiscardOppEnergy { n } => {
                let op = &self.p[1 - p];
                op.n > 0 && op.slots[0].n_energy >= n.min(1)
            }
            Effect::SwitchSelf => pl.n > 1,
            Effect::Attach { from: from @ (Src::Discard | Src::Hand), ref filter, .. } => {
                let zone = if from == Src::Discard { pl.discard.as_slice() } else { pl.hand.as_slice() };
                zone.iter().any(|&c| self.cmatch(pool, filter, c))
            }
            _ => true,
        }
    }

    pub fn effect_list<'a>(pool: &'a Pool, card: u16, list: u8) -> &'a [Effect] {
        let d = pool.card(card);
        match list {
            0 => &d.effects,
            1 => d.ability.as_ref().map_or(&[][..], |a| &a.effects[..]),
            2 => &d.on_attach,
            STADIUM_LIST => &d.action,
            ON_DAMAGED_LIST => &d.on_damaged,
            END_TURN_LIST => &d.end_turn,
            l if l >= MODE_LIST => d.modes.get((l - MODE_LIST) as usize).map_or(&[][..], |m| &m[..]),
            l => d.attacks.get((l - ATK_LIST) as usize).map_or(&[][..], |a| &a.effects[..]),
        }
    }

    /// Run a card's effect list from `start`; pauses (and records where) on a choice.
    fn run_effects(&mut self, pool: &Pool, p: usize, card: u16, list: u8, start: usize, target: usize) {
        self.run_effects_to(pool, p, card, list, start, target, 0);
    }

    /// `run_effects` up to (not including) effect `end` (0 = the whole list): [R5 P4] `ByOpp` blocks and
    /// `Optional.else` run as bounded lists (F46).
    #[allow(clippy::too_many_arguments)]
    fn run_effects_to(&mut self, pool: &Pool, p: usize, card: u16, list: u8, start: usize, target: usize, end: u8) {
        let effs = Game::effect_list(pool, card, list);
        let stop = if end == 0 { effs.len() } else { (end as usize).min(effs.len()) };
        let mut target = target;
        let mut i = start;
        while i < stop {
            if self.is_over() {
                return;
            }
            let e = &effs[i];
            let er = EffRef { card, list, idx: i as u8 };
            // the effect's own Pokémon (F31 / F32 `Self`)
            self.fx_self = target as u8;
            match e {
                Effect::SkipUnless { cond, n } => {
                    if !self.cond(pool, p, target, cond) {
                        i += *n as usize + 1;
                        continue;
                    }
                }
                Effect::SkipIf { cond, n } => {
                    if self.cond(pool, p, target, cond) {
                        i += *n as usize + 1;
                        continue;
                    }
                }
                // [R5 P3] the rest of the list runs later (F42; the loader checks it covers the rest)
                Effect::Delayed { when, on, .. } => {
                    self.add_delayed(pool, p, er, *when, *on);
                    return;
                }
                Effect::Require { .. } | Effect::RequireNot { .. } => {}
                Effect::SwitchSelfIn => {
                    // the effect's own Pokémon becomes the Active: later effects follow it
                    if target > 0 && target < self.p[p].n as usize && !self.p[p].need_active {
                        self.swap_active(p, target);
                        target = 0;
                    }
                }
                Effect::Optional { n, who, .. } => {
                    if effs.get(i + 1).map_or(true, |nx| !self.feasible(pool, p, nx, target, Game::fx_kind(pool, er))) {
                        // not doable: the n effects are skipped (an `else` block runs)
                        i += *n as usize + 1;
                        continue;
                    }
                    // [R5 P4] `who: Opp`: the opponent decides (F46)
                    let chooser = if *who == Side::Opp { 1 - p } else { p };
                    self.open_yesno(chooser, Purpose::Effect, er, 0);
                    self.push_resume(Resume { card, list, idx: (i + 1) as u8, target: target as u8, player: p as u8, end });
                    return;
                }
                // ---- R5 P4 ----
                Effect::ByOpp { n } => {
                    // F46: the next n effects are the opponent's (their zones, their choices); then this list goes on
                    let to = (i + 1 + *n as usize).min(stop);
                    self.push_resume(Resume { card, list, idx: to as u8, target: target as u8, player: p as u8, end });
                    let k = self.n_resume;
                    self.run_effects_to(pool, 1 - p, card, list, i + 1, 0, to as u8);
                    if self.is_over() || matches!(self.phase, Phase::Choose(_)) || self.n_resume != k {
                        return;
                    }
                    self.n_resume -= 1;
                    i = to;
                    continue;
                }
                _ if (list == 0 || (MODE_LIST..STADIUM_LIST).contains(&list)) && target == NO_TARGET as usize && Game::trainer_target_effect(e) => {
                    // F46 UseTrainer: a targeted effect of a Trainer used without playing it: its target is picked first
                    // ([Final B] a used mode: the mode's target kind)
                    if self.open_slot(pool, p, Game::use_target_sides(Game::use_list_target(pool.card(card), list).0), false, er, Self::USE_TARGET_STEP, 0, 0) {
                        self.push_resume(Resume { card, list, idx: i as u8, target: target as u8, player: p as u8, end });
                        return;
                    }
                    // no legal target: the effect does nothing
                }
                _ => {
                    // targeted effects outside a Trainer: the player picks the target
                    let paused = if list != 0 && matches!(e, Effect::Gust | Effect::CoinGust | Effect::GustAndSwitch | Effect::OppEnergyDiscard { .. }) {
                        self.open_slot(pool, p, 2, !matches!(e, Effect::OppEnergyDiscard { .. }), er, 0, 0, 0)
                    } else {
                        self.apply_effect(pool, p, e, target, er)
                    };
                    if paused {
                        self.push_resume(Resume { card, list, idx: (i + 1) as u8, target: target as u8, player: p as u8, end });
                        return;
                    }
                }
            }
            i += 1;
        }
    }

    fn play_trainer(&mut self, pool: &Pool, h: usize, tm: usize) {
        // ---- R5 P3 ----
        let p = self.cur as usize;
        let c = self.p[p].hand.swap_remove(h);
        let d = pool.card(c);
        let (list, _) = Game::trainer_list(d, tm as u8);
        let t = tm & 31;
        self.reset_registers();
        if self.p[p].trainer_coin_turn == self.turn && self.turn > 0 && !self.rng.coin() {
            // Quaking Fist: tails, the Trainer is discarded instead of used (it was still played)
            let pl = &mut self.p[p];
            match d.kind {
                Kind::Supporter => {
                    pl.supporter = true;
                    pl.supporter_card = c;
                }
                Kind::Stadium => pl.stadium_played = true,
                _ => {}
            }
            pl.discard.push(c);
            return;
        }
        if d.play_pair {
            // "You must play 2 <this card> at once": the other copy goes with it
            if let Some(k) = self.p[p].hand.as_slice().iter().position(|&x| pool.card(x).name_id == d.name_id) {
                let c2 = self.p[p].hand.swap_remove(k);
                self.p[p].discard.push(c2);
            }
        }
        match d.kind {
            Kind::Supporter => {
                self.p[p].supporter = true;
                self.p[p].supporter_card = c;
            }
            Kind::Tool => {
                // [FINAL C] the second place when Multi Adapter allows it (the target rule checked room)
                self.p[p].slots[t].add_tool(c);
                return;
            }
            Kind::Stadium => {
                if self.stadium != NONE {
                    let o = self.stadium_owner as usize;
                    self.bench_first = o as u8;
                    let old = self.stadium;
                    self.p[o].discard.push(old);
                }
                self.stadium = c;
                self.stadium_owner = p as u8;
                self.p[p].stadium_played = true;
                self.cure_both(pool);
                return;
            }
            _ => {}
        }
        let n = d.discard_cost;
        if n > 0 {
            if self.p[p].hand.len() <= n as usize {
                // the whole hand is the cost: no decision
                while let Some(x) = self.p[p].hand.pop() {
                    self.p[p].discard.push(x);
                }
            } else {
                // the player picks the cards to discard before the Trainer resolves (F28 row 3)
                self.in_flight = c;
                self.push_resume(Resume { card: c, list, idx: 0, target: t as u8, player: p as u8, end: 0 });
                self.choice = Choice { kind: ChoiceKind::PickCard, purpose: Purpose::TrainerCost, zone: Src::Hand, dest: Dst::Discard, who: p as u8, left: n, min: n, ..Choice::EMPTY };
                self.phase = Phase::Choose(p as u8);
                return;
            }
        }
        self.p[p].discard.push(c);
        self.run_effects(pool, p, c, list, 0, t);
    }

    /// The own slot an `EffTarget` names: the effect's target, or the first Pokémon in Sel.
    #[inline]
    fn eff_slot(&self, p: usize, tg: EffTarget, target: usize) -> Option<usize> {
        let s = match tg {
            EffTarget::Target => target,
            EffTarget::Sel => {
                if self.n_sel == 0 || self.sel[0] & 0xf0 != 0 {
                    return None;
                }
                (self.sel[0] & 15) as usize
            }
            EffTarget::Choose => return None,
        };
        (s < self.p[p].n as usize).then_some(s)
    }

    /// A working PassiveNoCounterMove is in play (F06).
    fn counters_locked(&self, pool: &Pool) -> bool {
        pool.any_no_counter_move && (0..2).any(|q| self.has_passive(pool, q, |e| matches!(e, Effect::PassiveNoCounterMove)))
    }

    /// DiscardEnergy / MoveEnergy (F14): open the next unit — a holder pick, or (one holder) the card
    /// pick on it — or finish. `me` = the effect's own Pokémon, `done` = units already done.
    /// Returns true if a choice is open.
    fn de_unit(&mut self, pool: &Pool, p: usize, eff: EffRef, me: usize, done: u8) -> bool {
        let Some(e) = Game::eff_at(pool, eff) else { return false };
        let (opp, n, min) = match *e {
            Effect::DiscardEnergy { who, n, min, upto, per_x, .. } => {
                // ---- FINAL A ---- `per_x` (X is unchanged until the effect ends)
                let n = if per_x { n.saturating_mul(self.x) } else { n };
                (who.opp(), n, min.unwrap_or(if upto { 0 } else { n }))
            }
            // [R5 P5] `all` (F51): every matching card
            Effect::MoveEnergy { from, all: true, .. } => (from.opp(), u8::MAX, u8::MAX),
            Effect::MoveEnergy { from, n, min, upto, .. } => (from.opp(), n, min.unwrap_or(if upto { 0 } else { n })),
            _ => return false,
        };
        let t = if opp { 1 - p } else { p };
        if done < n {
            let mut cnt = 0;
            let mut only = 0;
            for s in 0..self.p[t].n as usize {
                if self.de_holder_ok(pool, e, Game::fx_kind(pool, eff), p, t, s, me) {
                    cnt += 1;
                    only = s;
                }
            }
            let base = Choice { purpose: Purpose::Effect, eff, picked: done, left: n - done, min, aux: me as u8, ..Choice::EMPTY };
            if cnt == 1 {
                self.choice = Choice { kind: ChoiceKind::PickEnergy, step: 2, who: t as u8, ctx_slot: only as u8, ..base };
                self.phase = Phase::Choose(p as u8);
                return true;
            } else if cnt > 1 {
                self.choice = Choice { kind: ChoiceKind::PickSlot, step: 1, sides: if opp { 2 } else { 1 }, who: p as u8, ..base };
                self.phase = Phase::Choose(p as u8);
                return true;
            }
        }
        self.x = done;
        if let Effect::DiscardEnergy { dest: EDest::Deck, .. } = *e {
            self.shuffle_deck(t);
        }
        false
    }

    /// The player stopped a DiscardEnergy / MoveEnergy early.
    fn de_finish(&mut self, pool: &Pool) {
        let ch = self.choice;
        let p = self.actor();
        if let Some(e) = Game::eff_at(pool, ch.eff) {
            self.x = ch.picked;
            if let Effect::DiscardEnergy { who, dest: EDest::Deck, .. } = *e {
                self.shuffle_deck(if who.opp() { 1 - p } else { p });
            }
        }
        self.end_choice(pool);
    }


    /// Effects usable outside attacks (also called for general effects inside attacks).
    /// Returns true if the effect opened a choice (processing must pause).
    fn apply_effect(&mut self, pool: &Pool, p: usize, e: &Effect, target: usize, er: EffRef) -> bool {
        let o = 1 - p;
        match *e {
            Effect::Draw { n } => {
                for _ in 0..n {
                    self.draw(p);
                }
            }
            Effect::DrawUntil { n } => while self.p[p].hand.len() < n as usize && self.draw(p) {},
            Effect::DiscardHandDraw { n } => {
                while let Some(c) = self.p[p].hand.pop() {
                    self.p[p].discard.push(c);
                }
                for _ in 0..n {
                    self.draw(p);
                }
            }
            Effect::ShuffleHandDraw { n } => {
                self.hand_to_deck(p);
                for _ in 0..n {
                    self.draw(p);
                }
            }
            Effect::OppShuffleHandDraw { n } => {
                self.hand_to_deck(o);
                for _ in 0..n {
                    self.draw(o);
                }
            }
            Effect::BothShuffleDraw { me, opp } => {
                self.hand_to_deck(p);
                self.hand_to_deck(o);
                for _ in 0..me {
                    self.draw(p);
                }
                for _ in 0..opp {
                    self.draw(o);
                }
            }
            Effect::OppHandBottomDraw { n } => {
                let k = self.p[o].hand.len();
                if k > 0 {
                    let Game { p: pls, rng, .. } = self;
                    rng.shuffle(pls[o].hand.as_mut_slice());
                    let pl = &mut pls[o];
                    // put hand under the deck: shift the deck up by k
                    let d = pl.deck.len();
                    for i in (0..d).rev() {
                        pl.deck.c[i + k] = pl.deck.c[i];
                    }
                    for i in 0..k {
                        pl.deck.c[i] = pl.hand.c[i];
                    }
                    pl.deck.len += k as u8;
                    pl.hand.clear();
                    pl.known_hand.clear();
                    self.deck_changed(o, 0, true);
                    self.peek_under(o, k);
                    for _ in 0..n {
                        self.draw(o);
                    }
                }
            }
            Effect::HandToBottom { both } => {
                self.x = 0;
                for q in [p, o] {
                    if q == o && !both {
                        continue;
                    }
                    let k = self.p[q].hand.len();
                    if k == 0 {
                        continue;
                    }
                    let Game { p: pls, rng, .. } = self;
                    rng.shuffle(pls[q].hand.as_mut_slice());
                    let pl = &mut pls[q];
                    let d = pl.deck.len();
                    for i in (0..d).rev() {
                        pl.deck.c[i + k] = pl.deck.c[i];
                    }
                    pl.deck.c[..k].copy_from_slice(&pl.hand.c[..k]);
                    pl.deck.len += k as u8;
                    pl.hand.clear();
                    pl.known_hand.clear();
                    self.deck_changed(q, 0, true);
                    self.peek_under(q, k);
                    self.x = self.x.saturating_add(k as u8);
                }
            }
            Effect::CoinDraw { heads, tails, both, if_any } => {
                if !if_any || self.x > 0 {
                    for q in [p, o] {
                        if q == o && !both {
                            continue;
                        }
                        // [Final A] my coin is an attack coin (Backtrack Badge)
                        let k = if if q == p { self.acoin() } else { self.rng.coin() } { heads } else { tails };
                        for _ in 0..k {
                            self.draw(q);
                        }
                    }
                }
            }
            Effect::ReplacePrizes => {
                let Game { p: pls, rng, .. } = self;
                let pl = &mut pls[p];
                // [R5 P4] the new Prizes are face down (F49)
                pl.prize_up = 0;
                let k = pl.prizes.len();
                rng.shuffle(pl.prizes.as_mut_slice());
                let d = pl.deck.len();
                for i in (0..d).rev() {
                    pl.deck.c[i + k] = pl.deck.c[i];
                }
                pl.deck.c[..k].copy_from_slice(&pl.prizes.c[..k]);
                pl.deck.len += k as u8;
                pl.prizes.clear();
                for _ in 0..k {
                    if let Some(c) = pl.deck.pop() {
                        pl.prizes.push(c);
                    }
                }
                self.deck_changed(p, k as u8, true);
                // [Final B] the opponent's knowledge of these Prizes / this deck is gone
                self.p[o].pz_seen = 0;
                self.p[o].peek_n = 0;
            }
            Effect::DiscardTo { n } => {
                let k = self.p[p].hand.len();
                if k > n as usize {
                    let m = (k - n as usize) as u8;
                    return self.open_pick(pool, p, p, Src::Hand, 0, Dst::Discard, m, m, er, 0);
                }
            }
            Effect::OppDiscardFromHand { n } => {
                let m = n.min(self.p[o].hand.len() as u8);
                if m > 0 {
                    return self.open_pick(pool, o, o, Src::Hand, 0, Dst::Discard, m, m, er, 0);
                }
            }
            Effect::DrawX { per } => {
                for _ in 0..per as u16 * self.x as u16 {
                    self.draw(p);
                }
            }
            Effect::DrawUntilInPlay { ref filter } => {
                let k = (0..self.p[p].n as usize).filter(|&s| self.pmatch(pool, filter, p, s)).count();
                while self.p[p].hand.len() < k && self.draw(p) {}
            }
            Effect::CoinCount { ref flips, until_tails, count, who } => {
                // [R5 P1] flips: a Count (F32); until_tails: flip until a tails, no cap (X ≤ 255)
                let (mut heads, mut tails) = (0u32, 0u32);
                // [Final A] my coins are attack coins (Backtrack Badge); `who: Opp` flips the opponent's
                let mine = who == Side::Me;
                if until_tails {
                    while heads < 255 && if mine { self.acoin() } else { self.rng.coin() } {
                        heads += 1;
                    }
                    tails = 1;
                } else {
                    let k = self.count(pool, p, self.fx_self as usize, flips).clamp(0, 255);
                    for _ in 0..k {
                        if if mine { self.acoin() } else { self.rng.coin() } {
                            heads += 1;
                        } else {
                            tails += 1;
                        }
                    }
                }
                self.x = (if count == CoinFace::Tails { tails } else { heads }).min(255) as u8;
            }
            Effect::Attach { from, n, ref filter, to, one_target, per_x, each_target, .. } => {
                let n = if per_x > 0 { per_x.saturating_mul(self.x) } else { n };
                self.x = 0;
                if each_target && to.wh != ToWhere::Itself {
                    // [R5 P5] F51: 1 card to each legal recipient; no stop while cards and recipients remain
                    // (mhits: the recipients so far)
                    self.mhits = [0; MAX_SLOTS];
                    let tool = filter.kind == Some(FKind::Tool);
                    let pl = &self.p[p];
                    let k = (0..pl.n as usize).filter(|&s| !(s == 0 && pl.need_active) && self.attach_to_ok(pool, to, p, s) && (!tool || self.tool_room(pool, p, s))).count() as u8;
                    return self.open_pick(pool, p, p, from, 0, Dst::AttachChosen, n.min(k), n.min(k), er, target);
                }
                if to.wh == ToWhere::Itself {
                    if target < self.p[p].n as usize {
                        return self.open_pick(pool, p, p, from, 0, Dst::AttachSelf, n, 0, er, target);
                    }
                } else if one_target {
                    // the recipient first, if there is anything to attach
                    let zone = match from {
                        Src::Discard => self.p[p].discard.as_slice(),
                        Src::Hand => self.p[p].hand.as_slice(),
                        _ => self.p[p].deck.as_slice(),
                    };
                    if n > 0 && zone.iter().any(|&c| self.cmatch(pool, filter, c)) {
                        return self.open_slot(pool, p, 1, to.wh == ToWhere::Bench, er, 1, target as u8, n);
                    }
                    if from == Src::Deck {
                        self.shuffle_deck(p);
                    }
                } else {
                    return self.open_pick(pool, p, p, from, 0, Dst::AttachChosen, n, 0, er, target);
                }
            }
            Effect::PlaceOwnCounters { n, target: tg } => {
                let s = self.eff_slot(p, tg, target);
                if let Some(s) = s {
                    self.p[p].slots[s].damage += n as u16 * 10;
                }
            }
            Effect::DiscardEnergy { who, n, ref filter, min, upto, all, dest, per_x } => {
                // ---- FINAL A ---- `per_x`: n × X cards
                let n = if per_x { n.saturating_mul(self.x) } else { n };
                let t = if who.opp() { o } else { p };
                // [R5 P4] not into the hand while a PassiveNoReturnToHand works (Milotic, F49)
                if dest == EDest::Hand && self.no_return(pool, t) {
                    self.x = 0;
                    return false;
                }
                let lo = min.unwrap_or(if upto { 0 } else { n });
                let kind = Game::fx_kind(pool, er);
                let total: usize = (0..self.p[t].n as usize).filter(|&s| self.eslot_ok(who, p, t, s, target, None) && self.fx_ok(pool, kind, p, t, s)).map(|s| self.matching_energy(pool, t, s, filter) as usize).sum();
                if all || total <= lo as usize {
                    // every matching card goes: no decision
                    let mut k = 0u8;
                    for s in 0..self.p[t].n as usize {
                        if !self.eslot_ok(who, p, t, s, target, None) || !self.fx_ok(pool, kind, p, t, s) {
                            continue;
                        }
                        let mut i = self.p[t].slots[s].n_energy as usize;
                        while i > 0 {
                            i -= 1;
                            let c = self.p[t].slots[s].energy[i];
                            if self.cmatch(pool, filter, c) && (all || k < n) {
                                let uid = self.p[t].slots[s].uid;
                                self.remove_energy(pool, t, s, i);
                                match dest {
                                    EDest::Discard => self.energy_discarded(pool, t, uid, c),
                                    EDest::Deck => self.p[t].deck.push(c),
                                    EDest::Hand => {
                                        self.p[t].hand.push(c);
                                        self.reveal_in_hand(t, c);
                                    }
                                }
                                k += 1;
                            }
                        }
                    }
                    self.x = k;
                    if dest == EDest::Deck {
                        self.shuffle_deck(t);
                    }
                } else {
                    return self.de_unit(pool, p, er, target, 0);
                }
            }
            Effect::MoveEnergy { .. } => {
                // mhits: the recipient(s) so far (`one_target`)
                self.mhits = [0; MAX_SLOTS];
                return self.de_unit(pool, p, er, target, 0);
            }
            Effect::OppEvolveLock => self.p[o].evolve_lock_turn = self.turn + 1,
            Effect::OppStadiumLock => self.p[o].stadium_lock_turn = self.turn + 1,
            Effect::TurnPrizeBonus { n, .. } => {
                self.p[p].prize_bonus = n;
                self.p[p].prize_bonus_ref = er;
            }
            Effect::CureStatus => {
                if target == 0 {
                    self.p[p].status = 0;
                }
            }
            Effect::CureOne => {
                let k = self.p[p].status.count_ones() as u8;
                if k > 0 && self.p[p].n > 0 && !self.p[p].need_active {
                    self.choice = Choice { kind: ChoiceKind::PickOpt, purpose: Purpose::Effect, eff: er, who: p as u8, n_opts: k, ..Choice::EMPTY };
                    self.phase = Phase::Choose(p as u8);
                    return true;
                }
            }
            Effect::SelfCure => self.p[p].status = 0,
            Effect::OppStatus { status } => {
                if self.fx_ok(pool, Game::fx_kind(pool, er), p, o, 0) {
                    self.inflict(pool, o, status);
                }
            }
            Effect::GustChoose => return self.open_slot(pool, p, 2, true, er, 0, 0, 0),
            Effect::DiscardTools { n, upto, sides, who, all } => {
                let mask = match (who, sides) {
                    // [R5 P5] `who` overrides `sides` (F50)
                    (Some(w), _) => {
                        if w.opp() {
                            2
                        } else {
                            1
                        }
                    }
                    (None, Sides::Own) => 1,
                    (None, Sides::Opp) => 2,
                    (None, Sides::Both) => 3,
                };
                if all {
                    // [R5 P5] every Tool on those Pokémon (effect prevention per Pokémon), no choice; X = Tools discarded
                    let kind = Game::fx_kind(pool, er);
                    let mut k = 0u8;
                    for (side, t) in [(1u8, p), (2u8, o)] {
                        if mask & side == 0 {
                            continue;
                        }
                        for s in 0..self.p[t].n as usize {
                            let ok = self.p[t].slots[s].tool != NONE && who.map_or(true, |w| self.eslot_ok(w, p, t, s, target, None)) && self.fx_ok(pool, kind, p, t, s);
                            if ok {
                                // [FINAL C] both Tools
                                for tool in self.p[t].slots[s].tools() {
                                    if tool != NONE {
                                        self.p[t].discard.push(tool);
                                        k += 1;
                                    }
                                }
                                self.p[t].slots[s].tool = NONE;
                                self.p[t].slots[s].tool2 = NONE;
                            }
                        }
                    }
                    self.x = k;
                } else if self.open_slot(pool, p, mask, false, er, 1, target as u8, n) {
                    self.choice.min = if upto { 0 } else { n };
                    return true;
                } else {
                    self.x = 0;
                }
            }
            Effect::DiscardTargetTool => {
                if target < self.p[o].n as usize && self.fx_ok(pool, Game::fx_kind(pool, er), p, o, target) {
                    // ---- FINAL C ---- 2 different Tools (Multi Adapter): the player picks which (PickOpt 0 / 1)
                    let sl = &self.p[o].slots[target];
                    if sl.tool2 != NONE && sl.tool2 != sl.tool {
                        self.choice = Choice { kind: ChoiceKind::PickOpt, purpose: Purpose::Effect, eff: er, who: p as u8, n_opts: 2, ctx_slot: target as u8, ..Choice::EMPTY };
                        self.phase = Phase::Choose(p as u8);
                        return true;
                    }
                    let tool = self.p[o].slots[target].tool;
                    if self.p[o].slots[target].remove_tool(tool) {
                        self.p[o].discard.push(tool);
                    }
                }
            }
            Effect::ToHand => {
                if target < self.p[p].n as usize {
                    // [R5 P4] not while a PassiveNoReturnToHand works (Milotic, F49)
                    if !self.no_return(pool, p) {
                        self.remove_from_play(p, target, true);
                    }
                }
            }
            Effect::ShuffleOwnBench => return self.open_slot(pool, p, 1, true, er, 1, 0, 0),
            Effect::SwapFromDiscard { .. } => {
                if target < self.p[p].n as usize {
                    return self.open_pick(pool, p, p, Src::Discard, 0, Dst::Swap, 1, 1, er, target);
                }
            }
            Effect::SwapFromDeck { .. } => {
                if target < self.p[p].n as usize {
                    return self.open_pick(pool, p, p, Src::Deck, 0, Dst::Swap, 1, 0, er, target);
                }
            }
            Effect::EndTurn => self.end_turn_pending = true,
            // ---- round 4 ----
            Effect::BenchSelfFromHand => {
                if let Some(h) = self.p[p].hand.position(er.card) {
                    if self.bench_room(pool, p) {
                        self.p[p].hand.swap_remove(h);
                        self.bench_from_effect(pool, p, er.card);
                    }
                }
            }
            Effect::EvolveFromDeck { target: tg, n, wh, pokemon, ignore_turn, from, .. } => {
                self.x = 0;
                self.mhits = [0; MAX_SLOTS];
                let zone = if from == Src::Hand { Src::Hand } else { Src::Deck };
                match tg {
                    EvoTarget::Itself | EvoTarget::Sel => {
                        let s = if tg == EvoTarget::Itself { Some(target).filter(|&s| s < self.p[p].n as usize) } else { self.eff_slot(p, EffTarget::Sel, target) };
                        match s {
                            Some(s) if self.deck_evolve_ok(pool, p, s, pokemon, ignore_turn) => return self.open_pick(pool, p, p, zone, 0, Dst::Evolve, 1, 0, er, s),
                            _ => {
                                if zone == Src::Deck {
                                    self.shuffle_deck(p);
                                }
                            }
                        }
                    }
                    EvoTarget::Choose => {
                        if self.open_slot(pool, p, 1, wh == Where::Bench, er, 1, 0, n) {
                            self.choice.min = 0;
                            return true;
                        }
                    }
                }
            }
            Effect::Devolve { side, target: dt, filter, any_number, dest } => {
                let t = if side == Side::Me { p } else { o };
                let kind = Game::fx_kind(pool, er);
                match dt {
                    DevolveTarget::Target => {
                        if self.devolve_ok(pool, kind, p, t, target, filter) {
                            return self.devolve_pick(pool, p, t, target, any_number, dest, er);
                        }
                    }
                    DevolveTarget::Active => {
                        if self.devolve_ok(pool, kind, p, t, 0, filter) {
                            return self.devolve_pick(pool, p, t, 0, any_number, dest, er);
                        }
                    }
                    DevolveTarget::All => {
                        for s in 0..self.p[t].n as usize {
                            if self.devolve_ok(pool, kind, p, t, s, filter) {
                                self.devolve(pool, t, s, 1, dest);
                            }
                        }
                    }
                    DevolveTarget::Choose => return self.open_slot(pool, p, if t == p { 1 } else { 2 }, false, er, 1, 0, 0),
                }
            }
            Effect::ExtraPrizeIfKo { n } => self.atk_extra_prize = self.atk_extra_prize.saturating_add(n),
            Effect::OppDiscardTo { n } => {
                // the opponent chooses which cards they keep (F28 row 20)
                let k = self.p[o].hand.len();
                if k > n as usize {
                    let m = (k - n as usize) as u8;
                    return self.open_pick(pool, o, o, Src::Hand, 0, Dst::Discard, m, m, er, 0);
                }
            }
            Effect::Search { n, from, look, dest, min, per_x, .. } => {
                // [R5 P4] `per_x`: up to X cards (F46)
                let n = if per_x { self.x } else { n };
                self.x = 0;
                return self.open_pick(pool, p, p, from, look, dest, n, min, er, target);
            }
            Effect::SearchBasic { n } | Effect::SearchPokemon { n } | Effect::SearchEvolution { n } | Effect::SearchEnergy { n } => return self.open_pick(pool, p, p, Src::Deck, 0, Dst::Hand, n, 0, er, target),
            Effect::SearchBasicToBench { n } => return self.open_pick(pool, p, p, Src::Deck, 0, Dst::Bench, n, 0, er, target),
            Effect::RecoverEnergy { n } | Effect::RecoverPokemon { n } => return self.open_pick(pool, p, p, Src::Discard, 0, Dst::Hand, n, 0, er, target),
            Effect::BenchFromDiscard { n, .. } => return self.open_pick(pool, p, p, Src::Discard, 0, Dst::Bench, n, 0, er, target),
            Effect::AttachFromHand { .. } => {
                if target < self.p[p].n as usize {
                    return self.open_pick(pool, p, p, Src::Hand, 0, Dst::AttachSelf, 1, 1, er, target);
                }
            }
            Effect::DiscardFromHand { n, min, upto, min_to_draw, .. } => {
                let mut lo = min.unwrap_or(if upto { 0 } else { n });
                if let Some(m) = min_to_draw {
                    // discard until the hand is below m
                    lo = lo.max((self.p[p].hand.len() + 1).saturating_sub(m as usize) as u8);
                }
                self.x = 0;
                return self.open_pick(pool, p, p, Src::Hand, 0, Dst::Discard, n, lo, er, target);
            }
            Effect::AccelFromDeck { n, .. } => return self.open_pick(pool, p, p, Src::Deck, 0, Dst::AttachChosen, n, 0, er, target),
            Effect::AccelFromDiscard { n, .. } => return self.open_pick(pool, p, p, Src::Discard, 0, Dst::AttachChosen, n, 0, er, target),
            Effect::RareCandy => {
                if target < self.p[p].n as usize {
                    return self.open_pick(pool, p, p, Src::Hand, 0, Dst::Evolve, 1, 1, er, target);
                }
            }
            Effect::Gust => self.swap_active(o, target),
            Effect::CoinGust => {
                if self.acoin() {
                    self.swap_active(o, target);
                }
            }
            Effect::GustAndSwitch => {
                if target > 0 && target < self.p[o].n as usize {
                    self.swap_active(o, target);
                    // then switch my Active with 1 of my Benched Pokémon (my choice)
                    return self.open_slot(pool, p, 1, true, er, 1, 0, 0);
                }
            }
            Effect::Switch | Effect::PromoteTarget => self.swap_active(p, target),
            Effect::SwitchOwn { .. } => return self.open_slot(pool, p, 1, true, er, 1, 0, 0),
            Effect::Heal { amount, target: tg, full, wh, .. } => {
                self.x = 0;
                if tg == EffTarget::Choose {
                    // "heal N damage from 1 of your (Benched / matching) Pokémon" (F18, R5 P5 F45)
                    return self.open_slot(pool, p, 1, wh == Where::Bench, er, 1, 0, 0);
                }
                if let Some(s) = self.eff_slot(p, tg, target) {
                    let before = self.p[p].slots[s].damage;
                    self.heal(pool, p, s, if full { before } else { amount });
                    self.x = (self.p[p].slots[s].damage < before) as u8;
                }
            }
            Effect::ShieldTarget { damage, effects, .. } => {
                if target < self.p[p].n as usize {
                    let turn = self.turn + 1;
                    let sl = &mut self.p[p].slots[target];
                    sl.shield_turn = turn;
                    sl.shield_flags = (damage as u8 * sh::DMG) | (effects as u8 * sh::FX) | sh::KEEP;
                    sl.shield_ref = er;
                }
            }
            Effect::TeamReduceNext { amount, .. } => {
                let pl = &mut self.p[p];
                pl.team_red_turn = self.turn + 1;
                pl.team_red_amt = amount;
                pl.team_red_ref = er;
            }
            Effect::MoveCountersChoose { from, all, .. } => {
                if !self.counters_locked(pool) {
                    let sides = if from.opp() { 2 } else { 1 };
                    let bench = matches!(from, ESlot::OwnBench | ESlot::OppBench);
                    if self.open_slot(pool, p, sides, bench, er, 1, 0, 0) {
                        // "move all counters from 1 of …" must pick; "any number" may stop
                        self.choice.min = all as u8;
                        self.choice.left = 30;
                        return true;
                    }
                }
            }
            Effect::DamageAttacker { amount, per_x } => {
                // trigger of player p's Pokémon `target`: counters on the Attacking Pokémon (F24);
                // `per_x`: amount × X (F37); `x_placed` records whether any were placed (DiscardSource)
                self.atk.x_placed = false;
                if let Some(sa) = self.attacker_slot() {
                    let a = 1 - p;
                    let src = self.p[p].slots[target.min(MAX_SLOTS - 1)].top();
                    let amount = if per_x { amount.saturating_mul(self.x as u16) } else { amount };
                    if amount > 0 && !self.fx_blocked(pool, p, Game::fx_kind(pool, er), src, a, sa) {
                        self.p[a].slots[sa].damage += amount;
                        self.atk.x_placed = true;
                    }
                }
            }
            Effect::StatusAttacker { status } => {
                if let Some(sa) = self.attacker_slot() {
                    let a = 1 - p;
                    let src = self.p[p].slots[target.min(MAX_SLOTS - 1)].top();
                    if sa == 0 && !self.fx_blocked(pool, p, Game::fx_kind(pool, er), src, a, 0) {
                        self.inflict(pool, a, status);
                    }
                }
            }
            Effect::MoveAttackerEnergyToBench => {
                // the holder's owner (p) moves an Energy from the Attacking Pokémon to 1 of its owner's Benched Pokémon
                if let Some(sa) = self.attacker_slot() {
                    let a = 1 - p;
                    if self.p[a].n > 1 && self.p[a].slots[sa].n_energy > 0 && self.open_energy(pool, p, a, sa, 1, 1, er, 1, 0) {
                        return true;
                    }
                }
            }
            Effect::OppEnergyDiscard { coin, .. } => {
                if (!coin || self.acoin()) && target < self.p[o].n as usize && self.fx_ok(pool, Game::fx_kind(pool, er), p, o, target) {
                    return self.open_energy(pool, p, o, target, 1, 1, er, 1, 0);
                }
            }
            Effect::MoveBasicEnergy => {
                if target < self.p[p].n as usize {
                    return self.open_slot(pool, p, 1, false, er, 1, target as u8, 0);
                }
            }
            Effect::TurnBonus { amount, vs_ex, etype, no_rule_box } => {
                let pl = &mut self.p[p];
                if (pl.n_bonus as usize) < pl.bonuses.len() {
                    pl.bonuses[pl.n_bonus as usize] = Bonus { amount, vs_ex, etype: etype.map_or(255, |t| t as u8), no_rule_box };
                    pl.n_bonus += 1;
                }
            }
            Effect::PlaceCounters { r#where, targets, .. } => {
                // F35: `targets` different Pokémon (fewer if there aren't enough legal ones)
                if targets > 1 {
                    self.mhits = [0; MAX_SLOTS];
                    if self.open_slot(pool, p, 2, r#where == Where::Bench, er, 1, 0, targets) {
                        let cand = (0..self.p[o].n as usize).filter(|&s| self.slot_ok(pool, p, o, s)).count() as u8;
                        self.choice.min = targets.min(cand);
                        return true;
                    }
                    return false;
                }
                return self.open_slot(pool, p, 2, r#where == Where::Bench, er, 1, 0, 0);
            }
            Effect::DistributeCounters { n, r#where } => return self.open_slot(pool, p, 2, r#where == Where::Bench, er, 1, 0, n),
            Effect::MoveCounters { .. } => {
                // "damage counters can't be moved" (F06)
                if !self.counters_locked(pool) {
                    return self.open_slot(pool, p, 1, false, er, 1, 0, 0);
                }
            }

            Effect::KnockOutSelf => {
                if target < self.p[p].n as usize {
                    let hp = self.hp(pool, p, target);
                    self.p[p].slots[target].damage = self.p[p].slots[target].damage.max(hp);
                }
            }
            Effect::ShuffleSelfIntoDeck => self.remove_from_play(p, target, false),
            Effect::OppSwitchOut => {
                let blocked = !self.fx_ok(pool, Game::fx_kind(pool, er), p, o, 0);
                let op = &mut self.p[o];
                if op.n > 1 && !op.need_active && !blocked {
                    let n = op.n as usize;
                    op.slots[..n].rotate_left(1);
                    op.need_active = true;
                    op.status = 0;
                }
            }
            Effect::DiscardStadium { opp_only } => {
                self.x = 0;
                if self.stadium != NONE && (!opp_only || self.stadium_owner as usize != p) {
                    let ow = self.stadium_owner as usize;
                    self.bench_first = ow as u8;
                    let st = self.stadium;
                    self.p[ow].discard.push(st);
                    self.stadium = NONE;
                    self.x = 1;
                }
            }
            Effect::OppItemLock => self.p[o].item_lock_turn = self.turn + 1,
            Effect::MillOpp { n, per_x } => {
                // [R5 P1] per_x: n × X cards
                let n = if per_x { n.saturating_mul(self.x) } else { n };
                for _ in 0..n {
                    match self.p[o].deck.pop() {
                        Some(c) => {
                            self.p[o].discard.push(c);
                            // ---- FINAL C ----
                            self.mill_event(pool, p, o, c, er);
                        }
                        None => break,
                    }
                }
                self.deck_changed(o, n, false);
            }
            Effect::Flip => self.last_coin = self.acoin(),
            Effect::SelfCounters { n } => {
                if self.p[p].n > 0 && !self.p[p].need_active {
                    self.p[p].slots[0].damage += n as u16 * 10;
                }
            }
            Effect::CountersEach { n, both, ref filter } => {
                let kind = Game::fx_kind(pool, er);
                for q in [o, p] {
                    if q == p && !both {
                        continue;
                    }
                    for s in 0..self.p[q].n as usize {
                        if filter.as_ref().map_or(true, |f| self.pmatch(pool, f, q, s)) && self.counters_ok(pool, kind, p, q, s) {
                            self.p[q].slots[s].damage += n as u16 * 10;
                        }
                    }
                }
            }
            Effect::HealFull => {
                if target < self.p[p].n as usize {
                    let d = self.p[p].slots[target].damage;
                    self.heal(pool, p, target, d);
                }
            }
            Effect::TargetEnergyToHand => {
                // [R5 P4] not while a PassiveNoReturnToHand works (Milotic, F49)
                while target < self.p[p].n as usize && self.p[p].slots[target].n_energy > 0 && !self.no_return(pool, p) {
                    let k = self.p[p].slots[target].n_energy as usize - 1;
                    let c = self.remove_energy(pool, p, target, k);
                    self.p[p].hand.push(c);
                    self.reveal_in_hand(p, c);
                }
            }
            Effect::AccelFromTop { etype, look } => {
                let d = self.p[p].deck.len();
                let lo = d.saturating_sub(look as usize);
                let mut rest = [NONE; 64];
                let mut nr = 0;
                self.n_hold = 0;
                for i in lo..d {
                    let c = self.p[p].deck.c[i];
                    let cd = pool.card(c);
                    if cd.basic_energy && cd.provides[etype as usize] > 0 && (self.n_hold as usize) < MAX_HOLD {
                        self.hold[self.n_hold as usize] = c;
                        self.n_hold += 1;
                    } else {
                        rest[nr] = c;
                        nr += 1;
                    }
                }
                self.p[p].deck.len = lo as u8;
                // shuffle the others and put them on the bottom
                {
                    let Game { rng, .. } = self;
                    rng.shuffle(&mut rest[..nr]);
                }
                let pl = &mut self.p[p];
                let dl = pl.deck.len();
                for i in (0..dl).rev() {
                    pl.deck.c[i + nr] = pl.deck.c[i];
                }
                pl.deck.c[..nr].copy_from_slice(&rest[..nr]);
                pl.deck.len += nr as u8;
                self.deck_changed(p, look, true);
                self.peek_under(p, nr);
                // "attach any number of them in any way you like": a recipient per card, or stop
                if self.n_hold > 0 {
                    if self.open_slot(pool, p, 1, false, er, 1, 0, 0) {
                        self.choice.min = 0;
                        self.choice.aux = nr as u8;
                        return true;
                    }
                    for i in 0..self.n_hold as usize {
                        let c = self.hold[i];
                        self.p[p].discard.push(c);
                    }
                    self.n_hold = 0;
                }
            }
            Effect::HealAll { amount, r#where, full, filter, side } => {
                // [R5 P5] F45: `full`, `filter`, `side`; the healed Pokémon go into Sel (and SelAll), X = how many.
                // Healing the opponent's Pokémon is an effect done to them (effect prevention applies).
                let kind = Game::fx_kind(pool, er);
                self.x = 0;
                self.heal_mask = 0;
                for (q, rel) in [(p, 0u8), (o, 1u8)] {
                    if (q == p && side == CSide::Opp) || (q == o && side == CSide::Me) {
                        continue;
                    }
                    let lo = if r#where == Where::Bench { 1 } else { 0 };
                    let hi = if r#where == Where::Active { 1 } else { self.p[q].n as usize };
                    for s in lo..hi.min(self.p[q].n as usize) {
                        let dmg = self.p[q].slots[s].damage;
                        if dmg == 0 || (r#where == Where::Active && self.p[q].need_active) || !self.pmatch_r(pool, filter, q, s) || !self.fx_ok(pool, kind, p, q, s) {
                            continue;
                        }
                        self.heal(pool, q, s, if full { dmg } else { amount });
                        if self.p[q].slots[s].damage < dmg {
                            self.x = self.x.saturating_add(1);
                            if rel == 0 {
                                self.heal_mask |= 1 << s;
                            }
                            let code = rel << 4 | s as u8;
                            if (self.n_sel as usize) < self.sel.len() && !self.sel[..self.n_sel as usize].contains(&code) {
                                self.sel[self.n_sel as usize] = code;
                                self.n_sel += 1;
                            }
                        }
                    }
                }
            }
            Effect::OwnActiveStatus { status } => self.inflict(pool, p, status),
            Effect::KnockOut { r#where, .. } if matches!(r#where, KoWhere::OppActive | KoWhere::BothActive) => {
                let kind = Game::fx_kind(pool, er);
                for q in [o, p] {
                    if q == p && r#where != KoWhere::BothActive {
                        continue;
                    }
                    if self.p[q].n > 0 && !self.p[q].need_active && self.fx_ok(pool, kind, p, q, 0) {
                        let hp = self.hp(pool, q, 0);
                        self.p[q].slots[0].damage = self.p[q].slots[0].damage.max(hp);
                    }
                }
            }
            // ---- round 5: new ops of Trainers / abilities / attack side effects (pass 1 falls through to here) ----
            // ---- R5 P1 ----
            Effect::CountX { ref count } => {
                self.x = self.count(pool, p, self.fx_self as usize, count).clamp(0, 255) as u8;
                // `Hand{reveal}`: that hand is revealed (F29 information; P4's F49 hook may replace this)
                if let Count::Hand { side, reveal: true, .. } = *count {
                    if self.track_info {
                        for q in [p, o] {
                            if (q == p && side == CSide::Opp) || (q == o && side == CSide::Me) {
                                continue;
                            }
                            let pl = &mut self.p[q];
                            pl.known_hand.clear();
                            for i in 0..pl.hand.len().min(16) {
                                let c = pl.hand.c[i];
                                pl.known_hand.push_capped(c);
                            }
                        }
                    }
                }
            }
            Effect::MillBoth { n, count } => {
                let mut k = 0u8;
                for q in [p, o] {
                    for _ in 0..n {
                        match self.p[q].deck.pop() {
                            Some(c) => {
                                k = k.saturating_add(self.cmatch_r(pool, count, c) as u8);
                                self.p[q].discard.push(c);
                                // ---- FINAL C ----
                                self.mill_event(pool, p, q, c, er);
                            }
                            None => break,
                        }
                    }
                    self.deck_changed(q, n, false);
                }
                self.x = k;
            }
            // ---- R5 P2 ----
            // F36: "during this turn, attacks used by this Pokémon do N more damage" (an Ability: kept on the Bench)
            Effect::BoostThisTurn { amount } => {
                if target < self.p[p].n as usize {
                    let turn = self.turn;
                    let sl = &mut self.p[p].slots[target];
                    sl.dm_boost_turn = turn;
                    sl.dm_boost_amt = (amount / 10).min(255) as u8;
                    sl.dm_boost_atk = BOOST_KEEP;
                }
            }
            // F35: counters (not damage) until the remaining HP is `hp`
            Effect::CountersToHp { hp, wh } => {
                let kind = Game::fx_kind(pool, er);
                let range = match wh {
                    CtWhere::Active => 0..1,
                    CtWhere::EachBench => 1..self.p[o].n as usize,
                };
                for s in range {
                    if s >= self.p[o].n as usize || (s == 0 && self.p[o].need_active) || !self.counters_ok(pool, kind, p, o, s) {
                        continue;
                    }
                    let left = self.hp(pool, o, s).saturating_sub(self.p[o].slots[s].damage);
                    if left > hp {
                        self.p[o].slots[s].damage += (left - hp) / 10 * 10;
                    }
                }
            }
            // F37: discard the Tool / Energy card whose list runs (`er.card`) from its holder `target`, if the
            // previous DamageAttacker placed counters
            Effect::DiscardSource => {
                if self.atk.x_placed && target < self.p[p].n as usize {
                    let c = er.card;
                    // [FINAL C] either Tool
                    if self.p[p].slots[target].remove_tool(c) {
                        self.p[p].discard.push(c);
                    } else if let Some(k) = self.energy_index(p, target, c) {
                        self.discard_energy(pool, p, target, k);
                    }
                }
            }
            // ---- R5 P3 ----
            Effect::OppSupporterLock => self.p[o].supporter_lock_turn = self.turn + 1,
            Effect::AttackLockNext { side, .. } | Effect::RetreatLockNext { side, .. } => {
                // "during your next turn" = turn + 2, "during your opponent's next turn" = turn + 1; the filter is read live
                let (q, t) = if side == Side::Me { (p, self.turn + 2) } else { (o, self.turn + 1) };
                let pl = &mut self.p[q];
                if matches!(e, Effect::AttackLockNext { .. }) {
                    pl.team_lock_turn = t;
                    pl.team_lock_ref = er;
                } else {
                    pl.ret_lock_turn = t;
                    pl.ret_lock_ref = er;
                }
            }
            Effect::EventCounters { n } => {
                let (q, s) = (self.ev_side as usize & 1, self.ev_slot as usize);
                if s < self.p[q].n as usize && self.counters_ok(pool, Game::fx_kind(pool, er), p, q, s) {
                    self.p[q].slots[s].damage += n as u16 * 10;
                }
            }
            Effect::EventHeal { amount } => {
                let (q, s) = (self.ev_side as usize & 1, self.ev_slot as usize);
                if s < self.p[q].n as usize && self.fx_ok(pool, Game::fx_kind(pool, er), p, q, s) {
                    self.heal(pool, q, s, amount);
                }
            }
            Effect::EventStatus { status } => {
                // on the event side's Active (Lava Zone / Swirling Prose: "their new Active Pokémon")
                let q = self.ev_side as usize & 1;
                if self.p[q].n > 0 && !self.p[q].need_active && self.fx_ok(pool, Game::fx_kind(pool, er), p, q, 0) {
                    self.inflict(pool, q, status);
                }
            }
            // outside attacks `run_effects` stops the list after it (F42)
            Effect::Delayed { when, on, .. } => self.add_delayed(pool, p, er, when, on),
            // ---- R5 P4 ----
            Effect::OppHandRandom { n, until, per_x, dest, reveal } => {
                // F33: "choose a random card" is randomness, not a decision
                let h = self.p[o].hand.len();
                let k = if per_x {
                    self.x as usize
                } else if let Some(u) = until {
                    h.saturating_sub(u as usize)
                } else {
                    n as usize
                }
                .min(h);
                for _ in 0..k {
                    let Some(j) = self.random_hand_card(o) else { break };
                    let c = self.p[o].hand.swap_remove(j);
                    match dest {
                        HandDest::Discard => self.p[o].discard.push(c),
                        HandDest::Deck => self.p[o].deck.push(c),
                        HandDest::Bottom => {
                            let pl = &mut self.p[o];
                            let d = pl.deck.len();
                            pl.deck.c.copy_within(0..d, 1);
                            pl.deck.c[0] = c;
                            pl.deck.len += 1;
                            self.deck_changed(o, 0, true);
                            self.peek_under(o, 1);
                        }
                    }
                    if reveal && dest != HandDest::Discard {
                        self.mark_public(o, c);
                    }
                }
                if dest == HandDest::Deck && k > 0 {
                    self.shuffle_deck(o);
                }
                self.x = k as u8;
            }
            Effect::KnockOut { r#where, side, .. } => {
                // F39: a Knock Out by an effect (fx-checked, not damage); `process_kos` gives the Prizes
                let me = self.fx_self as usize;
                match r#where {
                    KoWhere::Choose | KoWhere::LeastHp => {
                        let sides = match side {
                            Sides::Own => 1,
                            Sides::Opp => 2,
                            Sides::Both => 3,
                        };
                        return self.open_slot(pool, p, sides, false, er, 1, 0, 0);
                    }
                    KoWhere::Each => {
                        let mut hit = [0u16; 2];
                        for (t, h) in hit.iter_mut().enumerate() {
                            for s in 0..self.p[t].n as usize {
                                if self.ko_ok(pool, e, er, p, t, s, me) {
                                    *h |= 1 << s;
                                }
                            }
                        }
                        for (t, h) in hit.into_iter().enumerate() {
                            for s in 0..MAX_SLOTS {
                                if h & (1 << s) != 0 {
                                    self.ko_slot(pool, t, s);
                                }
                            }
                        }
                    }
                    KoWhere::Attacker => {
                        // a trigger of player p's Pokémon `target`: the Attacking Pokémon
                        if let Some(sa) = self.attacker_slot() {
                            let a = self.cur as usize;
                            let src = self.p[p].slots[target.min(MAX_SLOTS - 1)].top();
                            if a != p && !self.fx_blocked(pool, p, Game::fx_kind(pool, er), src, a, sa) {
                                self.ko_slot(pool, a, sa);
                            }
                        }
                    }
                    KoWhere::OppActive | KoWhere::BothActive => {}
                }
            }
            Effect::DiscardFromPlay { who } => {
                // F39: to the discard pile, not a Knock Out (no Prizes)
                let (t, s) = if who.opp() { (o, 0) } else { (p, if who == ESlot::Itself { self.fx_self as usize } else { 0 }) };
                if s < self.p[t].n as usize && !(s == 0 && self.p[t].need_active) && self.fx_ok(pool, Game::fx_kind(pool, er), p, t, s) {
                    self.discard_from_play(t, s);
                }
            }
            Effect::SelfToDeck { top, discard_attached } => {
                if target < self.p[p].n as usize {
                    if discard_attached {
                        self.discard_attached(pool, p, target);
                    }
                    if top {
                        self.self_to_top(p, target);
                    } else {
                        self.remove_from_play(p, target, false);
                    }
                }
            }
            Effect::TakePrizes { n, both } => {
                // F40: taken like KO Prizes; the current player first
                let mut took = [false; 2];
                for q in [p, o] {
                    if q == o && !both {
                        continue;
                    }
                    for _ in 0..n {
                        if self.take_prize(q) {
                            took[q] = true;
                        }
                    }
                }
                self.prize_win_check(took);
            }
            Effect::WinGame => {
                self.winner = p as u8;
                self.phase = Phase::Over;
            }
            Effect::ByOpp { .. } => {} // run_effects / attack_pass1 run the block as the opponent
            Effect::UseTrainer { from, filter, optional, costs } => {
                // F46: the candidates (a milled card first goes to the discard pile), then a PickOpt (one option settles)
                if from == UseFrom::MillTop {
                    match self.p[p].deck.pop() {
                        Some(c) => {
                            self.p[p].discard.push(c);
                            self.deck_changed(p, 1, false);
                            // ---- FINAL B ---- the milled card is the candidate (it was never recorded: the
                            // attack used whatever an earlier CopyAttack had left in `copy_src`)
                            self.copy_src[0] = c;
                            self.n_copy_src = 1;
                        }
                        None => return false,
                    }
                }
                let mut buf = [(NONE, 0u8); 8];
                let k = self.use_candidates(pool, p, from, filter, costs, &mut buf);
                if k > 0 {
                    self.choice = Choice { kind: ChoiceKind::PickOpt, purpose: Purpose::Effect, eff: er, who: p as u8, n_opts: (k + optional as usize) as u8, ..Choice::EMPTY };
                    self.phase = Phase::Choose(p as u8);
                    return true;
                }
            }
            Effect::OppShuffleDeck => self.shuffle_deck(o),
            Effect::RevealOppHand => {
                if self.track_info {
                    let pl = &mut self.p[o];
                    pl.known_hand.clear();
                    for i in 0..pl.hand.len().min(16) {
                        let c = pl.hand.c[i];
                        pl.known_hand.push_capped(c);
                    }
                }
            }
            Effect::PrizeFaceUp { optional } => {
                // F49: X = 1 if a Prize was turned face up
                self.x = 0;
                let pl = &self.p[p];
                if Game::mask64(pl.prizes.len()) as u8 & !pl.prize_up != 0 {
                    if optional {
                        self.open_yesno(p, Purpose::Effect, er, 0);
                        return true;
                    }
                    self.prize_face_up(p);
                    self.x = 1;
                }
            }
            Effect::PrizeHandSwap => {
                // F49 (Bother-Bot): a random face-down Prize turns face up, a random hand card is revealed; may switch
                let j = self.prize_face_up(o);
                if let Some(h) = self.random_hand_card(o) {
                    let c = self.p[o].hand.c[h];
                    self.reveal_in_hand(o, c);
                    if let Some(j) = j {
                        self.open_yesno(p, Purpose::Effect, er, 0);
                        self.choice.aux = j as u8;
                        self.choice.cardx = c;
                        return true;
                    }
                }
            }
            Effect::HandTopSwap => {
                // F49 (Gumshoos): the hand card is picked first; the old top card is unseen until the switch
                if !self.p[p].hand.is_empty() && !self.p[p].deck.is_empty() {
                    return self.open_pick(pool, p, p, Src::Hand, 0, Dst::Top, 1, 1, er, target);
                }
            }
            Effect::PassivePrize { .. } | Effect::StadiumPrize { .. } | Effect::PassiveKoTo { .. } | Effect::PassiveNoReturnToHand { .. } => {}
            // ---- FINAL A ----
            Effect::GustFilter { optional, .. } => {
                // the player picks 1 of the opponent's matching Benched Pokémon ("you may": or stops)
                if self.open_slot(pool, p, 2, true, er, 0, 0, 0) {
                    if optional {
                        self.choice.min = 0;
                    }
                    return true;
                }
            }
            Effect::BenchToHand => {
                // Swoobat Happy Return: 1 of my Benched Pokémon (my pick) and its cards to my hand (not while a
                // PassiveNoReturnToHand works, F49)
                if !self.no_return(pool, p) {
                    return self.open_slot(pool, p, 1, true, er, 1, 0, 0);
                }
            }
            Effect::DefenderKoPrizeNext { n } => {
                // Ribombee: the Defending Pokémon is marked (`dly_turn`, cleared when it leaves the Active Spot or
                // evolves); its KO during my next turn gives n more Prizes (`ko_prizes`)
                if self.p[o].n > 0 && !self.p[o].need_active {
                    let turn = self.turn;
                    let uid = self.p[o].slots[0].uid;
                    if self.p[o].slots[0].dly_turn < turn {
                        self.p[o].slots[0].dly_turn = turn;
                    }
                    let pl = &mut self.p[p];
                    let k = ((turn + 2) / 2 & 1) as usize;
                    pl.dkp_turn[k] = turn + 2;
                    pl.dkp_uid[k] = uid;
                    pl.dkp_n[k] = n;
                }
            }
            Effect::HealMult { .. } => {}
            // ---- R5 P5 ----
            Effect::PlayAsPokemon => {
                // F48: the fossil Item just played (on top of the discard pile) goes onto the Bench as its twin
                let c = er.card;
                if let Some(i) = self.p[p].discard.as_slice().iter().rposition(|&x| x == c) {
                    if self.bench_room(pool, p) {
                        let d = &mut self.p[p].discard;
                        let n = d.len();
                        d.c.copy_within(i + 1..n, i);
                        d.len -= 1;
                        // (an Item, not a Pokémon played from hand: no OnBench trigger)
                        self.bench_from_effect(pool, p, c);
                    }
                }
            }
            // ---- FINAL B ----
            Effect::PeekOppTop { look } => self.peek_set(p, look as usize),
            Effect::LookPrize => {
                // the player picks 1 of the opponent's face-down Prizes it hasn't seen yet (one option settles)
                let k = self.look_prize_options(p).count_ones() as u8;
                if k > 0 {
                    self.choice = Choice { kind: ChoiceKind::PickOpt, purpose: Purpose::Effect, eff: er, who: p as u8, n_opts: k, ..Choice::EMPTY };
                    self.phase = Phase::Choose(p as u8);
                    return true;
                }
            }
            Effect::RevealBottom { n, count, keep } => self.reveal_bottom(pool, p, n as usize, count, keep),
            _ => {}
        }
        false
    }

    /// The Attacking Pokémon's slot (found by uid: it may have moved during the attack).
    fn attacker_slot(&self) -> Option<usize> {
        if self.atk.attacker == NONE {
            return None;
        }
        let pl = &self.p[self.cur as usize];
        (0..pl.n as usize).find(|&s| pl.slots[s].uid == self.atk.uid && !(s == 0 && pl.need_active))
    }

    /// F24: queue an on-damaged record for player q's slot s (damaged by the current attack).
    fn push_pend(&mut self, pool: &Pool, q: usize, s: usize) {
        if !pool.feat.on_damaged || q == self.cur as usize {
            return;
        }
        let uid = self.p[q].slots[s].uid as u16;
        let rec = uid | if s == 0 && !self.p[q].need_active { 0x100 } else { 0 };
        let n = self.atk.n_pend as usize;
        if self.atk.pend[..n].iter().any(|&r| r & 0xff == uid) {
            return;
        }
        if n < MAX_PEND {
            self.atk.pend[n] = rec;
            self.atk.n_pend += 1;
        }
    }

    /// F24 pass 2: resolve the on-damaged triggers of every Pokémon the attack damaged (Tool, Energy,
    /// OnDamaged ability, RetaliateNext), in order. Returns true if a trigger opened a choice.
    fn resolve_pend(&mut self, pool: &Pool) -> bool {
        // ---- R5 P2 ----
        let o = 1 - self.cur as usize;
        while (self.atk.pidx as usize) < self.atk.n_pend as usize {
            let rec = self.atk.pend[self.atk.pidx as usize];
            let (uid, was_active) = ((rec & 0xff) as u8, rec & 0x100 != 0);
            let Some(s) = (0..self.p[o].n as usize).find(|&s| self.p[o].slots[s].uid == uid) else {
                self.atk.pidx += 1;
                self.atk.psrc = 0;
                continue;
            };
            let k = self.atk.psrc;
            self.atk.psrc += 1;
            let sl = self.p[o].slots[s];
            let n_e = sl.n_energy;
            // F37: X = the damage (/ 10) this attack did to this Pokémon
            let taken = self.atk.pend_amt[self.atk.pidx as usize];
            // sources: 0 = Tool, 1..=MAX_ENERGY = attached card k-1, 17 = Ability, 18 = retaliation
            let (card, list) = match k {
                0 => {
                    if sl.tool == NONE || self.tools_off(pool) || !self.holder_at(pool, sl.tool, o, s) {
                        continue;
                    }
                    (sl.tool, ON_DAMAGED_LIST)
                }
                1..=16 => {
                    if k > n_e {
                        continue;
                    }
                    let c = sl.energy[k as usize - 1];
                    if !self.holder_at(pool, c, o, s) {
                        continue;
                    }
                    (c, ON_DAMAGED_LIST)
                }
                17 => {
                    let top = sl.top();
                    match &pool.card(top).ability {
                        Some(ab) if ab.has_trigger(Trigger::OnDamaged) && ab.watch.is_none() && !self.ability_off(pool, o, s) && (!ab.ko_only || self.is_ko(pool, o, s)) && (!ab.active_only || was_active) && self.requires_ok(pool, &ab.effects, o, s) => {
                            (top, 1)
                        }
                        _ => continue,
                    }
                }
                18 => {
                    if sl.retal_turn == self.turn && sl.retal_n > 0 {
                        if let Some(sa) = self.attacker_slot() {
                            let a = self.cur as usize;
                            // an effect of the defender's attack (Ready to Ram) done to the attacker
                            if !self.fx_blocked(pool, o, fx::ATTACK, sl.top(), a, sa) {
                                // F37 `equal` (0xFF): as many counters as the damage it took
                                let n = if sl.retal_n == 0xFF { taken } else { sl.retal_n };
                                self.p[a].slots[sa].damage += n as u16 * 10;
                            }
                        }
                    }
                    continue;
                }
                // [R5 P2, F37] OnDamaged abilities with `watch` on any of the owner's Pokémon (Spiteful Swirl)
                19..=34 => {
                    let t = k as usize - 19;
                    if t >= self.p[o].n as usize || !pool.feat.watch {
                        self.atk.psrc = 35;
                        continue;
                    }
                    let top = self.p[o].slots[t].top();
                    match &pool.card(top).ability {
                        Some(ab)
                            if ab.has_trigger(Trigger::OnDamaged)
                                && ab.watch.as_ref().map_or(false, |f| self.pmatch(pool, f, o, s))
                                && (!ab.active_only || was_active)
                                && (!ab.ko_only || self.is_ko(pool, o, s))
                                && !self.ability_off(pool, o, t)
                                && self.requires_ok(pool, &ab.effects, o, t) =>
                        {
                            self.x = taken;
                            self.run_effects(pool, o, top, 1, 0, t);
                            if self.is_over() || matches!(self.phase, Phase::Choose(_)) {
                                return true;
                            }
                        }
                        _ => {}
                    }
                    continue;
                }
                // ---- FINAL C ---- the second Tool (Multi Adapter)
                35 => {
                    if sl.tool2 == NONE || self.tools_off(pool) || !self.holder_at(pool, sl.tool2, o, s) || !self.tool2_works(pool, o, &sl) {
                        continue;
                    }
                    (sl.tool2, ON_DAMAGED_LIST)
                }
                _ => {
                    self.atk.pidx += 1;
                    self.atk.psrc = 0;
                    continue;
                }
            };
            if list == ON_DAMAGED_LIST && (pool.card(card).on_damaged.is_empty() || (pool.card(card).on_damaged_active_only && !was_active) || (pool.card(card).on_damaged_ko_only && !self.is_ko(pool, o, s))
                    || pool.card(card).on_damaged_attacker.as_ref().map_or(false, |f| !self.pmatch_attacker(pool, f, 1 - o, self.atk.attacker)))
            {
                continue;
            }
            self.x = taken;
            // a "you may" ability (Flygon's two-trigger Sandy Flapping, F30 d): the owner decides
            if list == 1 && pool.card(card).ability.as_ref().map_or(false, |a| a.optional) {
                self.reset_registers();
                self.push_resume(Resume { card, list, idx: 0, target: s as u8, player: o as u8, end: 0 });
                self.open_yesno(o, Purpose::RunYesNo, EffRef::NONE, 0);
                return true;
            }
            self.run_effects(pool, o, card, list, 0, s);
            if self.is_over() || matches!(self.phase, Phase::Choose(_)) {
                return true;
            }
        }
        false
    }

    // ----------------------------------------------------------------- attack

    fn do_attack(&mut self, pool: &Pool, code: usize) {
        let p = self.cur as usize;
        let top = self.p[p].slots[0].top();
        let (card, i) = self.attack_of(code as u8);
        self.attack_only = false;
        {
            let turn = self.turn;
            let pl = &mut self.p[p];
            pl.last_atk_uid = pl.slots[0].uid;
            pl.last_atk_card = top;
            pl.last_atk_def = card;
            pl.last_atk_idx = i as u8;
            pl.last_atk_turn = turn;
            pl.attacks_done = pl.attacks_done.saturating_add(1);
        }
        let uid = self.p[p].slots[0].uid;
        if self.p[p].status & CONF != 0 && !self.rng.coin() {
            // ---- FINAL A ---- Lanturn's Confusion: `conf_n` counters
            let n = if pool.feat.conf_n && self.p[p].conf_n > 0 { self.p[p].conf_n as u16 } else { 3 };
            self.p[p].slots[0].damage += n * 10;
            self.atk = AttackCtx { uid, attacker: top, ..AttackCtx::NONE };
            self.after_attack(pool);
            return;
        }
        // [R5 P3] DefenderLock{smokescreen} (F42): the attacker's owner flips (1 or 2 coins); tails, the attack
        // doesn't happen (it still counts as used)
        let a = &self.p[p].slots[0];
        if pool.feat.locks2 && a.lk_turn == self.turn && a.lk_bits & (lk::SMOKE | lk::SMOKE2) != 0 {
            let coins = if a.lk_bits & lk::SMOKE2 != 0 { 2 } else { 1 };
            let mut heads = true;
            for _ in 0..coins {
                heads &= self.rng.coin();
            }
            if !heads {
                self.atk = AttackCtx { uid, attacker: top, ..AttackCtx::NONE };
                self.after_attack(pool);
                return;
            }
        }
        self.reset_registers();
        self.atk_extra_prize = 0;
        let base = pool.card(card).attacks[i].damage as i32;
        self.atk = AttackCtx { active: true, card, atk: i as u8, dmg: base, uid, attacker: top, ..AttackCtx::NONE };
        self.attack_run(pool);
    }

    /// CopyAttack (F25): the cards in play whose attacks `from` offers (OwnBench / OppActive / OppInPlay),
    /// matching `filter`, without duplicates. Returns how many were written to `out`.
    pub fn copy_cards(&self, pool: &Pool, p: usize, from: CopyFrom, filter: FRef, out: &mut [u16; MAX_COPY_SRC]) -> usize {
        let o = 1 - p;
        let mut k = 0;
        let mut add = |c: u16| {
            if self.cmatch_r(pool, filter, c) && !out[..k].contains(&c) && k < MAX_COPY_SRC {
                out[k] = c;
                k += 1;
            }
        };
        match from {
            CopyFrom::OwnBench => {
                let pl = &self.p[p];
                let lo = if pl.need_active { 0 } else { 1 };
                for s in lo..pl.n as usize {
                    add(pl.slots[s].top());
                }
            }
            CopyFrom::OppActive => {
                if self.p[o].n > 0 && !self.p[o].need_active {
                    add(self.p[o].slots[0].top());
                }
            }
            CopyFrom::OppInPlay => {
                for s in 0..self.p[o].n as usize {
                    add(self.p[o].slots[s].top());
                }
            }
            CopyFrom::MillTop | CopyFrom::OppTop => {}
        }
        k
    }

    /// May the current attacker use attack j of `card` as a copied attack? (no copying attacks: depth 1;
    /// its Require conditions hold; not locked by name)
    pub fn copy_ok(&self, pool: &Pool, card: u16, j: usize) -> bool {
        let p = self.cur as usize;
        let a = &pool.card(card).attacks[j];
        !a.effects.iter().any(|e| matches!(e, Effect::CopyAttack { .. })) && self.requires_ok(pool, &a.effects, p, 0) && !self.copy_locked(pool, p, card, j)
    }

    /// Option k of the open CopyAttack choice: (card, attack index); None = declined / out of range.
    pub fn copy_option(&self, pool: &Pool, k: usize) -> Option<(u16, usize)> {
        let mut i = 0;
        for &c in &self.copy_src[..self.n_copy_src as usize] {
            for j in 0..pool.card(c).attacks.len() {
                if self.copy_ok(pool, c, j) {
                    if i == k {
                        return Some((c, j));
                    }
                    i += 1;
                }
            }
        }
        None
    }

    fn copy_count(&self, pool: &Pool) -> usize {
        self.copy_src[..self.n_copy_src as usize].iter().map(|&c| (0..pool.card(c).attacks.len()).filter(|&j| self.copy_ok(pool, c, j)).count()).sum()
    }

    /// The attack continues as attack j of `card` (its cost is not paid; the attacker stays the same).
    fn start_copy(&mut self, pool: &Pool, card: u16, j: usize) {
        let p = self.cur as usize;
        self.atk.card = card;
        self.atk.atk = j as u8;
        self.atk.pass = 0;
        self.atk.idx = 0;
        self.atk.on = u64::MAX;
        self.atk.dmg = pool.card(card).attacks[j].damage as i32;
        self.p[p].last_atk_def = card;
        self.p[p].last_atk_idx = j as u8;
        self.n_copy_src = 0;
        // ---- FINAL A ---- the copied attack's coin batches are offered afresh (Backtrack Badge)
        self.atk.rf_end = [0; 2];
        self.atk.cb_mode = 0;
    }

    /// Devolve player t's slot s by `k` Evolution cards (to hand / deck / discard) (F26).
    fn devolve(&mut self, pool: &Pool, t: usize, s: usize, k: u8, dest: EDest) {
        // [R5 P4] not into the hand while a PassiveNoReturnToHand works (Milotic, F49)
        if dest == EDest::Hand && self.no_return(pool, t) {
            return;
        }
        let turn = self.turn;
        let track = self.track_info;
        // [R5 P3] Dizzying Valley: Confusion stays when it devolves
        let keep = if pool.feat.locks2 && self.keep_confusion(pool) { self.p[t].status & CONF } else { 0 };
        let pl = &mut self.p[t];
        if s >= pl.n as usize {
            return;
        }
        let sl = &mut pl.slots[s];
        let k = (k as usize).min(sl.depth as usize - 1);
        for _ in 0..k {
            sl.depth -= 1;
            let c = sl.stack[sl.depth as usize];
            sl.stack[sl.depth as usize] = NONE;
            match dest {
                EDest::Hand => {
                    pl.hand.push(c);
                    if track {
                        pl.known_hand.push_capped(c);
                    }
                }
                EDest::Deck => pl.deck.push(c),
                EDest::Discard => pl.discard.push(c),
            }
        }
        // "That Pokémon can't evolve this turn"; devolving ends Special Conditions and effects of attacks
        sl.no_evolve_turn = turn;
        sl.clear_attack_effects();
        if s == 0 && !pl.need_active {
            pl.status = keep;
        }
        if dest == EDest::Deck {
            self.shuffle_deck(t);
        }
        self.recount(pool, t, s);
    }

    /// May player p's effect (`kind`) devolve player t's slot s (evolved, matching `filter`)?
    fn devolve_ok(&self, pool: &Pool, kind: u8, p: usize, t: usize, s: usize, filter: FRef) -> bool {
        let pl = &self.p[t];
        s < pl.n as usize && !(s == 0 && pl.need_active) && pl.slots[s].depth >= 2 && self.pmatch_r(pool, filter, t, s) && self.fx_ok(pool, kind, p, t, s)
    }

    /// Devolve t's slot s: by 1 card, or (`any_number`) by an amount the player picks. True if a choice is open.
    #[allow(clippy::too_many_arguments)]
    fn devolve_pick(&mut self, pool: &Pool, p: usize, t: usize, s: usize, any_number: bool, dest: EDest, er: EffRef) -> bool {
        let depth = self.p[t].slots[s].depth;
        if any_number && depth > 2 {
            let side = (t != p) as u8;
            self.choice = Choice { kind: ChoiceKind::PickAmount, purpose: Purpose::Effect, eff: er, who: p as u8, ctx_slot: side << 4 | s as u8, lo: 1, n_opts: depth - 1, step: 2, ..Choice::EMPTY };
            self.phase = Phase::Choose(p as u8);
            return true;
        }
        self.devolve(pool, t, s, 1, dest);
        false
    }

    /// Discard q's slot s and everything attached (no Prizes): Bench size rule (F27).
    fn discard_from_play(&mut self, q: usize, s: usize) {
        let pl = &mut self.p[q];
        if s >= pl.n as usize {
            return;
        }
        let sl = pl.slots[s];
        for k in 0..sl.depth as usize {
            pl.discard.push(sl.stack[k]);
        }
        for k in 0..sl.n_energy as usize {
            pl.discard.push(sl.energy[k]);
        }
        if sl.tool != NONE {
            pl.discard.push(sl.tool);
        }
        // ---- FINAL C ----
        if sl.tool2 != NONE {
            pl.discard.push(sl.tool2);
        }
        let n = pl.n as usize;
        for k in s..n - 1 {
            pl.slots[k] = pl.slots[k + 1];
        }
        pl.n -= 1;
        if s == 0 && !pl.need_active {
            pl.need_active = true;
            pl.status = 0;
        }
    }

    /// F27: a player with more Benched Pokémon than allowed discards one (their choice) until it fits; the player
    /// who played the Stadium that left play goes first.
    fn check_bench(&mut self, pool: &Pool) {
        let f = self.bench_first as usize & 1;
        for q in [f, 1 - f] {
            let pl = &self.p[q];
            if pl.n > 0 && !pl.need_active && pl.n as usize > 1 + self.bench_max(pool, q) {
                self.choice = Choice { kind: ChoiceKind::PickSlot, purpose: Purpose::BenchDiscard, sides: 1, lo: 1, min: 1, who: q as u8, ..Choice::EMPTY };
                self.phase = Phase::Choose(q as u8);
                return;
            }
        }
    }

    #[inline]
    fn atk_is_on(&self, i: usize) -> bool {
        // the loader rejects attacks with more than 64 effects (F30 b)
        debug_assert!(i < 64);
        self.atk.on & (1u64 << (i & 63)) != 0
    }

    /// Run (or resume) the attack in `self.atk`; returns when it pauses for a choice or ends.
    /// Passes: 0 = scalers / targets, then the main damage; 1 = side effects; 2 = on-damaged triggers (F24);
    /// then Boomerang Energy returns (F23) and the attack ends.
    fn attack_run(&mut self, pool: &Pool) {
        let ad: &AttackDef = &pool.card(self.atk.card).attacks[self.atk.atk as usize];
        let effs: &[Effect] = &ad.effects;
        let list = ATK_LIST + self.atk.atk;
        let p = self.cur as usize;
        if self.atk.pass == 0 {
            while (self.atk.idx as usize) < effs.len() {
                let i = self.atk.idx as usize;
                // ---- FINAL A ---- the Backtrack Badge probe's dry run ends before effect `stop`
                if self.atk.stop != 0 && i >= self.atk.stop as usize {
                    return;
                }
                self.atk.idx += 1;
                if !self.atk_is_on(i) {
                    continue;
                }
                let er = EffRef { card: self.atk.card, list, idx: i as u8 };
                let e = &effs[i];
                // ---- FINAL A ---- F53 v2: after a batch of coins, the Backtrack Badge's owner may flip them again
                if pool.feat.reflip && self.atk.stop == 0 && (i as u8) >= self.atk.rf_end[0] && is_pass0(ad, i) && e.flips_coins() && self.reflip_probe(pool, i, 0) {
                    return;
                }
                // the effect's own Pokémon = the Attacking Pokémon (F31 / F32 `Self`)
                self.fx_self = self.attacker_slot().unwrap_or(0) as u8;
                match e {
                    Effect::SkipUnless { cond, n } | Effect::SkipIf { cond, n } => {
                        // register conditions guarding side effects are read where they stand (pass 1)
                        let deferred = cond.reads_registers() && i + 1 < effs.len() && !is_pass0(ad, i + 1);
                        if !deferred {
                            let want = matches!(e, Effect::SkipUnless { .. });
                            if self.cond(pool, p, 0, cond) != want {
                                self.atk_off(i + 1, *n as usize);
                            }
                        }
                    }
                    Effect::Optional { n, who, .. } => {
                        if effs.get(i + 1).map_or(true, |nx| !self.feasible(pool, p, nx, 0, fx::ATTACK)) {
                            self.atk_off(i + 1, *n as usize);
                        } else {
                            // [R5 P4] `who: Opp`: the opponent decides (F46)
                            let chooser = if *who == Side::Opp { 1 - p } else { p };
                            self.open_yesno(chooser, Purpose::Effect, er, 0);
                            return;
                        }
                    }
                    _ if is_pass0(ad, i) => {
                        if e.is_scaler() {
                            self.attack_pass0(pool, e);
                        } else if self.attack_pass1(pool, e, er) {
                            // an X-producing effect read by a later PerX / a target pick: resolved before the damage
                            return;
                        }
                    }
                    _ => {}
                }
            }
            // ---- R5 P2 ---- F53: coin re-flip (Backtrack Badge): replaced by the per-batch probe (FINAL A)
            // ---- FINAL A ----
            if self.atk.stop != 0 {
                return;
            }
            self.atk.cb_mode = 0;
            self.atk.pass = 1;
            self.atk.idx = 0;
            if self.atk.flags & af::FAIL == 0 {
                self.main_damage(pool);
            }
        }
        if self.atk.pass == 1 {
            if self.atk.flags & af::FAIL == 0 {
                while (self.atk.idx as usize) < effs.len() {
                    if self.is_over() {
                        break;
                    }
                    let i = self.atk.idx as usize;
                    // ---- FINAL A ---- the probe's dry run ends before effect `stop`
                    if self.atk.stop != 0 && i >= self.atk.stop as usize {
                        return;
                    }
                    self.atk.idx += 1;
                    if !self.atk_is_on(i) {
                        continue;
                    }
                    let er = EffRef { card: self.atk.card, list, idx: i as u8 };
                    let e = &effs[i];
                    // ---- FINAL A ---- F53 v2 (coins flipped after the damage too)
                    if pool.feat.reflip && self.atk.stop == 0 && (i as u8) >= self.atk.rf_end[1] && !is_pass0(ad, i) && e.flips_coins() && self.reflip_probe(pool, i, 1) {
                        return;
                    }
                    self.fx_self = self.attacker_slot().unwrap_or(0) as u8;
                    match e {
                        Effect::SkipUnless { cond, n } | Effect::SkipIf { cond, n } => {
                            let deferred = cond.reads_registers() && i + 1 < effs.len() && !is_pass0(ad, i + 1);
                            if deferred {
                                let want = matches!(e, Effect::SkipUnless { .. });
                                if self.cond(pool, p, 0, cond) != want {
                                    self.atk_off(i + 1, *n as usize);
                                }
                            }
                        }
                        _ if is_pass0(ad, i) => {}
                        _ => {
                            if self.attack_pass1(pool, e, er) {
                                return;
                            }
                        }
                    }
                }
            }
            // ---- FINAL A ----
            if self.atk.stop != 0 {
                return;
            }
            self.atk.cb_mode = 0;
            self.atk.pass = 2;
            self.atk.pidx = 0;
            self.atk.psrc = 0;
        }
        if self.atk.pass == 2 && self.atk.n_pend > 0 && !self.is_over() && self.resolve_pend(pool) {
            return;
        }
        // Boomerang Energy: back onto the attacker if it is still in play (F23)
        if self.atk.n_boomer > 0 {
            if let Some(sa) = self.attacker_slot() {
                for k in 0..self.atk.n_boomer as usize {
                    let c = self.atk.boomer[k];
                    if let Some(i) = self.p[p].discard.position(c) {
                        let d = &mut self.p[p].discard;
                        let n = d.len();
                        d.c.copy_within(i + 1..n, i);
                        d.len -= 1;
                        self.attach_energy(pool, p, sa, c);
                    }
                }
            }
            self.atk.n_boomer = 0;
        }
        self.atk.active = false;
        self.after_attack(pool);
    }

    /// Damage scalers and flags (before damage).
    fn attack_pass0(&mut self, pool: &Pool, e: &Effect) {
        let p = self.cur as usize;
        let o = 1 - p;
        let mut dmg = self.atk.dmg;
        match *e {
            Effect::Flip => self.last_coin = self.acoin(),
            Effect::NoWeakness => self.atk.flags |= af::NO_WEAK,
            Effect::IgnoreWR => self.atk.flags |= af::NO_WEAK | af::NO_RES,
            Effect::IgnoreResistance => self.atk.flags |= af::NO_RES,
            Effect::IgnoreEffects => self.atk.flags |= af::IGNORE_FX,
            Effect::FailUnless { ref cond } => {
                if !self.cond(pool, p, 0, cond) {
                    self.atk.flags |= af::FAIL;
                }
            }
            Effect::BonusDamage { amount } => dmg += amount as i32,
            Effect::PerSelfCounter { per } => dmg += per as i32 * (self.p[p].slots[0].damage / 10) as i32,
            Effect::PerOppCounter { per } => dmg += per as i32 * (self.p[o].slots[0].damage / 10) as i32,
            Effect::PerOppBench { per } => dmg += per as i32 * (self.p[o].n as i32 - 1),
            Effect::PerOppHand { per } => dmg += per as i32 * self.p[o].hand.len() as i32,
            Effect::PerTypeEnergyAll { per, etype, also } => {
                let k: u32 = self.p[p]
                    .in_play()
                    .iter()
                    .map(|s| if etype == EType::Colorless { s.etotal as u32 } else { s.ecount[etype as usize] as u32 + also.map_or(0, |t| s.ecount[t as usize] as u32) + s.eany as u32 })
                    .sum();
                dmg += per as i32 * k as i32;
            }
            Effect::PerOppEnergyAll { per } => dmg += per as i32 * self.p[o].in_play().iter().map(|s| s.etotal as i32).sum::<i32>(),
            Effect::PerDiscard { per, ref filter } => dmg += per as i32 * self.p[p].discard.as_slice().iter().filter(|&&c| self.cmatch(pool, filter, c)).count() as i32,
            Effect::CoinDamage { flips, per } => {
                for _ in 0..flips {
                    if self.acoin() {
                        dmg += per as i32;
                    }
                }
            }
            Effect::CoinOrFail => {
                if !self.acoin() {
                    self.atk.flags |= af::FAIL;
                }
            }
            Effect::PerEnergy { per, etype } => {
                let s = &self.p[p].slots[0];
                let k = match etype {
                    None => s.etotal as i32,
                    Some(t) => s.ecount[t as usize] as i32 + s.eany as i32,
                };
                dmg += per as i32 * k;
            }
            Effect::PerOppEnergy { per } => dmg += per as i32 * self.p[o].slots[0].etotal as i32,
            Effect::PerBench { per } => dmg += per as i32 * (self.p[p].n as i32 - 1),
            Effect::BonusIfDamaged { amount } => {
                if self.p[o].slots[0].damage > 0 {
                    dmg += amount as i32
                }
            }
            Effect::BonusIfOppEx { amount } => {
                if pool.card(self.p[o].slots[0].top()).has(tag::EX) {
                    dmg += amount as i32
                }
            }
            Effect::PerBenchBoth { per } => dmg += per as i32 * (self.p[p].n as i32 - 1 + self.p[o].n as i32 - 1),
            Effect::PerEnergyBoth { per } => dmg += per as i32 * (self.p[p].slots[0].etotal as i32 + self.p[o].slots[0].etotal as i32),
            Effect::CoinUntilTails { per } => {
                let mut k = 0;
                while self.acoin() && k < 30 {
                    dmg += per as i32;
                    k += 1;
                }
            }
            Effect::PerOppEx { per } => dmg += per as i32 * self.p[o].in_play().iter().filter(|s| pool.card(s.top()).has(tag::EX)).count() as i32,
            Effect::PerOppPrizesTaken { per } => dmg += per as i32 * (6 - self.p[o].prizes.len() as i32),
            Effect::PerMyBasic { per } => dmg += per as i32 * self.p[p].in_play().iter().filter(|s| pool.card(s.top()).stage == 0).count() as i32,
            Effect::PerInPlay { per, ref filter, side } => {
                let q = if side == Side::Me { p } else { o };
                dmg += per as i32 * (0..self.p[q].n as usize).filter(|&s| self.pmatch(pool, filter, q, s)).count() as i32;
            }
            Effect::PerOppDiscard { per, ref filter } => dmg += per as i32 * self.p[o].discard.as_slice().iter().filter(|&&c| self.cmatch(pool, filter, c)).count() as i32,
            Effect::PerBenchCounters { per, ref filter } => {
                let k: u32 = (1..self.p[p].n as usize).filter(|&s| self.pmatch(pool, filter, p, s)).map(|s| (self.p[p].slots[s].damage / 10) as u32).sum();
                dmg += per as i32 * k as i32;
            }
            Effect::PerX { per } => dmg += per as i32 * self.x as i32,
            Effect::PerBenchWithEnergy { per, etype } => {
                let k = self.p[p].bench().iter().filter(|s| s.ecount[etype as usize] > 0 || s.eany > 0).count();
                dmg += per as i32 * k as i32;
            }
            // ---- round 5: new scalers (also list them in `Effect::is_scaler_r5`) ----
            // ---- R5 P1 ----
            // ---- R5 P2 ----
            // ---- R5 P3 ----
            // ---- R5 P4 ----
            // ---- R5 P5 ----
            _ => {}
        }
        self.atk.dmg = dmg;
    }

    /// §3.0 canonical damage: the damage of player p's current attack (base = the attack's own damage incl.
    /// pass-0 scalers) to player q's slot s, in rules order:
    /// 1. base; 2. the attacker's "+N" (Tool, TurnBonus, PassiveBoost, StadiumBoost; opponent's Active only),
    /// "−N" on the attacker (WeakenDefender, Double Turbo); 3. Weakness, 4. Resistance (Active only, unless
    /// flagged off); 5. unless the attack ignores effects on the target: reductions (ReduceDamageNext,
    /// PassiveReduce(All), ToolReduce, TeamReduceNext) and prevention (shields, PassiveImmune, bench shields);
    /// 6. clamp ≥ 0. Returns (damage, a ToolReduce with `discard_after` applied).
    pub fn attack_damage(&self, pool: &Pool, p: usize, base: i32, q: usize, s: usize, flags: u8) -> (i32, u8) {
        if base <= 0 || s >= self.p[q].n as usize {
            return (0, 0);
        }
        let opp = q != p;
        let active = s == 0 && !self.p[q].need_active;
        let src = self.attacker_card(p);
        if src == NONE {
            return (0, 0);
        }
        let ad = pool.card(src);
        let dsl = &self.p[q].slots[s];
        let dd = pool.card(dsl.top());
        // Tera rule: no damage from attacks while on the Bench (any attack, also my own: F34)
        if !active && dd.has(tag::TERA) {
            return (0, 0);
        }
        // damage from my attack to my own Pokémon (F34): no W/R, no boosts, none of the defender's
        // "from the opponent's Pokémon" reductions / prevention
        if !opp {
            return (base, 0);
        }
        let dmg_mod = pool.feat.dmg_mod;
        let mut dmg = base;
        let att = &self.p[p].slots[0];
        let turn = self.turn;
        if active {
            let def_ex = dd.has(tag::EX);
            let rule_box = ad.has(tag::RULE_BOX);
            let poisoned = self.p[p].status & POISON != 0;
            for e in self.attached_effects(pool, p, att) {
                if let Effect::ToolDamage { amount, vs_ex, no_rule_box, ref holder, if_poisoned } = *e {
                    if (!vs_ex || def_ex) && (!no_rule_box || !rule_box) && holder.as_ref().map_or(true, |f| self.pmatch_attacker(pool, f, p, src)) && (!if_poisoned || poisoned) {
                        dmg += amount as i32;
                    }
                }
            }
            let pl = &self.p[p];
            for b in &pl.bonuses[..pl.n_bonus as usize] {
                if (!b.vs_ex || def_ex) && (b.etype == 255 || b.etype == ad.ptype as u8) && (!b.no_rule_box || !rule_box) {
                    dmg += b.amount as i32;
                }
            }
            // passive boosts on my side: every working copy counts, unless the ability "doesn't stack"
            // (`no_stack`: each ability name once) (R5 P2-bugs 1)
            let mut seen = [u16::MAX; MAX_SLOTS];
            for t in 0..self.p[p].n as usize {
                if let Some(ab) = self.passive_on(pool, p, t) {
                    if ab.no_stack {
                        let nid = pool.card(self.p[p].slots[t].top()).name_id;
                        if seen.contains(&nid) {
                            continue;
                        }
                        seen[t] = nid;
                    }
                    for e in &ab.effects {
                        if let Effect::PassiveBoost { amount, ref filter, self_only, ref vs, ref per } = *e {
                            if self.pmatch_attacker(pool, filter, p, src) && (!self_only || t == 0) && vs.as_ref().map_or(true, |f| self.pmatch(pool, f, q, s)) {
                                let k = per.as_ref().map_or(1, |c| self.count(pool, p, t, c));
                                dmg += amount as i32 * k;
                            }
                        }
                    }
                }
            }
            for e in self.stadium_effects(pool) {
                if let Effect::StadiumBoost { amount, filter } = *e {
                    if self.pmatch_attacker_r(pool, filter, p, src) {
                        dmg += amount as i32;
                    }
                }
            }
            // BoostNext / BoostThisTurn on the attacking Pokémon (F36)
            if dmg_mod {
                if let Some(sa) = self.attacking_slot(p, src) {
                    let a = &self.p[p].slots[sa];
                    if a.dm_boost_turn == turn && turn > 0 && (a.dm_boost_atk >= BOOST_KEEP || !self.atk.active || a.dm_boost_atk == self.atk.atk) {
                        dmg += a.dm_boost_amt as i32 * 10;
                    }
                }
            }
        }
        if att.weaken_turn == turn {
            dmg -= att.weaken_amt as i32;
        }
        for &c in &att.energy[..att.n_energy as usize] {
            dmg -= pool.card(c).damage_minus as i32;
        }
        // "attacks used by your opponent's Active Pokémon do N less damage" (F36, before W/R)
        if dmg_mod && self.attacking_slot(p, src) == Some(0) {
            let mut seen = [u16::MAX; MAX_SLOTS];
            for t in 0..self.p[q].n as usize {
                if let Some(ab) = self.passive_on(pool, q, t) {
                    if ab.no_stack {
                        let nid = pool.card(self.p[q].slots[t].top()).name_id;
                        if seen.contains(&nid) {
                            continue;
                        }
                        seen[t] = nid;
                    }
                    for e in &ab.effects {
                        if let Effect::PassiveWeakenOpp { amount, attacker } = *e {
                            if self.pmatch_attacker_r(pool, attacker, p, src) {
                                dmg -= amount as i32;
                            }
                        }
                    }
                }
            }
        }
        if active {
            let types = self.attacker_types(pool, p, src);
            if flags & af::NO_WEAK == 0 && self.weakness_of(pool, q, s).map_or(false, |w| types & (1 << w as u16) != 0) {
                dmg *= if dmg_mod { self.weakness_factor(pool) } else { 2 };
            }
            if flags & af::NO_RES == 0 && dd.resistance.map_or(false, |r| types & (1 << r as u16) != 0) {
                dmg -= 30;
            }
        }
        if dsl.vuln_turn == turn && turn > 0 {
            // "takes N more damage from attacks (after applying Weakness and Resistance)"
            dmg += dsl.vuln_amt as i32;
        }
        // [FINAL C] bit 1: discard `tool`, bit 2: `tool2` (ToolReduce discard_after)
        let mut berry = 0u8;
        let ignore = flags & af::IGNORE_FX_ALL != 0 || (active && (flags & af::IGNORE_FX != 0 || (dmg_mod && self.attacker_ignores_effects(pool, p, src))));
        if !ignore {
            let mut prevent = false;
            if dsl.reduce_turn == turn && (dsl.dm_reduce_vs == u16::MAX || self.pmatch_attacker_r(pool, FRef(dsl.dm_reduce_vs), p, src)) {
                dmg -= dsl.reduce_amt as i32;
            }
            if let Some(ab) = self.passive_on(pool, q, s) {
                for e in &ab.effects {
                    if let Effect::PassiveReduce { amount, attacker } = *e {
                        if attacker.is_none() || self.pmatch_attacker_r(pool, attacker, p, src) {
                            dmg -= amount as i32;
                        }
                    }
                }
            }
            let mut seen = [u16::MAX; MAX_SLOTS];
            for t in 0..self.p[q].n as usize {
                if let Some(ab) = self.passive_on(pool, q, t) {
                    if ab.no_stack {
                        let nid = pool.card(self.p[q].slots[t].top()).name_id;
                        if seen.contains(&nid) {
                            continue;
                        }
                        seen[t] = nid;
                    }
                    for e in &ab.effects {
                        if let Effect::PassiveReduceAll { amount, ref filter, prevent: pv, attacker, bench_only } = *e {
                            if (!bench_only || t > 0) && self.pmatch(pool, filter, q, s) && (attacker.is_none() || self.pmatch_attacker_r(pool, attacker, p, src)) {
                                dmg -= amount as i32;
                                prevent |= pv;
                            }
                        }
                    }
                }
            }
            for (from, e) in self.attached_fx(pool, q, dsl) {
                match *e {
                    Effect::ToolReduce { amount, vs, discard_after } => {
                        if self.pmatch_attacker_r(pool, vs, p, src) {
                            dmg -= amount as i32;
                            // the discard applies to the Tool (an Energy card with this op keeps itself)
                            berry |= (discard_after && from == dsl.tool) as u8 | (((discard_after && from == dsl.tool2) as u8) << 1);
                        }
                    }
                    // Shadowy Darkness Energy (F36): no damage while the holder is in `where`
                    Effect::ToolShield { damage: true, wh } => {
                        prevent |= match wh {
                            Where::Any => true,
                            Where::Active => active,
                            Where::Bench => !active,
                        };
                    }
                    _ => {}
                }
            }
            let dp = &self.p[q];
            if dp.team_red_turn == turn && turn > 0 {
                if let Some(&Effect::TeamReduceNext { filter, .. }) = Game::eff_at(pool, dp.team_red_ref) {
                    if self.pmatch_r(pool, filter, q, s) {
                        dmg -= dp.team_red_amt as i32;
                    }
                }
            }
            if dmg_mod {
                for e in self.stadium_effects(pool) {
                    if let Effect::StadiumReduce { amount, prevent: pv, filter, attacker } = *e {
                        if self.pmatch_r(pool, filter, q, s) && self.pmatch_attacker_r(pool, attacker, p, src) {
                            dmg -= amount as i32;
                            prevent |= pv;
                        }
                    }
                }
                // "prevent damage of N or less" shields compare the damage after reductions
                if dsl.shield_turn == turn && turn > 0 && dsl.shield_flags & sh::DMG != 0 {
                    if let Some(&Effect::Shield { max_damage: m @ 1.., attacker, .. }) = Game::eff_at(pool, dsl.shield_ref) {
                        if dmg <= m as i32 && self.pmatch_attacker_r(pool, attacker, p, src) {
                            prevent = true;
                        }
                    }
                }
                // team shield (C.O.D.E.: Protect): while its Pokémon stays my Active if `while_active`
                let dp = &self.p[q];
                if dp.team_shield_turn == turn && turn > 0 {
                    if let Some(&Effect::Shield { damage: true, team, while_active, attacker, .. }) = Game::eff_at(pool, dp.team_shield_ref) {
                        let on = !while_active || (dp.n > 0 && !dp.need_active && dp.slots[0].uid == dp.team_shield_uid);
                        if on && self.pmatch_r(pool, team, q, s) && self.pmatch_attacker_r(pool, attacker, p, src) {
                            prevent = true;
                        }
                    }
                }
                if let Some(ab) = self.passive_on(pool, q, s) {
                    for e in &ab.effects {
                        if let Effect::PassivePreventIfGe { n } = *e {
                            if dmg >= n as i32 {
                                prevent = true;
                            }
                        }
                    }
                }
            }
            if prevent || self.dmg_shielded(pool, q, s, src) || self.bench_shield(pool, q, s, false) {
                dmg = 0;
            }
        }
        (dmg.max(0), berry)
    }

    /// [R5 P2, F36] the Weakness multiplier: ×`factor` under a working PassiveWeaknessMult, else ×2.
    fn weakness_factor(&self, pool: &Pool) -> i32 {
        let mut f = 2;
        for q in 0..2 {
            for t in 0..self.p[q].n as usize {
                if let Some(ab) = self.passive_on(pool, q, t) {
                    for e in &ab.effects {
                        if let Effect::PassiveWeaknessMult { factor } = *e {
                            f = f.max(factor as i32);
                        }
                    }
                }
            }
        }
        f
    }

    /// [R5 P2, F36] the attacking Pokémon has a working PassiveIgnoreEffects (Walking Wake ex Azure Seas).
    fn attacker_ignores_effects(&self, pool: &Pool, p: usize, src: u16) -> bool {
        self.attacking_slot(p, src).map_or(false, |sa| self.passive_on(pool, p, sa).map_or(false, |ab| ab.effects.iter().any(|e| matches!(e, Effect::PassiveIgnoreEffects))))
    }

    /// Put the attack damage `amount` on player q's slot s (§3.0 `deal_attack_damage`): coin prevention,
    /// survive-a-KO (F08), atk_hit_turn (F07), the on-damaged queue (F24). `berry`: discard the holder's
    /// ToolReduce tool afterwards.
    fn deal_attack_damage(&mut self, pool: &Pool, p: usize, q: usize, s: usize, amount: i32, berry: u8) {
        // ---- R5 P2 ----
        if s >= self.p[q].n as usize {
            return;
        }
        // [FINAL C] second Tool first (removing `tool` moves `tool2` up)
        if berry & 2 != 0 {
            let t = self.p[q].slots[s].tool2;
            if self.p[q].slots[s].remove_tool(t) {
                self.p[q].discard.push(t);
            }
        }
        if berry & 1 != 0 {
            let t = self.p[q].slots[s].tool;
            if self.p[q].slots[s].remove_tool(t) {
                self.p[q].discard.push(t);
            }
        }
        if amount <= 0 {
            return;
        }
        let mut amount = amount as u16;
        if q != p {
            if let Some(ab) = self.passive_on(pool, q, s) {
                if ab.effects.iter().any(|e| matches!(e, Effect::PassiveCoinPrevent)) && self.rng.coin() {
                    return;
                }
            }
            if pool.feat.survive {
                let hp = self.hp(pool, q, s);
                let before = self.p[q].slots[s].damage;
                if before + amount >= hp && hp > 10 {
                    let mut saved = false;
                    if let Some(ab) = self.passive_on(pool, q, s) {
                        for e in &ab.effects {
                            if let Effect::PassiveSurvive { full_hp_only, coin } = *e {
                                if (!full_hp_only || before == 0) && !saved && (!coin || self.rng.coin()) {
                                    saved = true;
                                }
                            }
                        }
                    }
                    if !saved {
                        let sl = self.p[q].slots[s];
                        for (from, e) in self.attached_fx(pool, q, &self.p[q].slots[s]) {
                            if let Effect::ToolSurvive { full_hp_only, discard_after } = *e {
                                if !full_hp_only || before == 0 {
                                    saved = true;
                                    // [FINAL C] either Tool
                                    if discard_after && (from == sl.tool || from == sl.tool2) && self.p[q].slots[s].remove_tool(from) {
                                        self.p[q].discard.push(from);
                                    }
                                    break;
                                }
                            }
                        }
                    }
                    if saved {
                        amount = (hp - 10).saturating_sub(before);
                    }
                }
            }
        }
        let turn = self.turn;
        let sl = &mut self.p[q].slots[s];
        sl.damage += amount;
        sl.atk_hit_turn = turn;
        // damage memory (F37): damage taken this turn (/ 10), the damage to the opponent's Active
        if sl.dm_taken_turn != turn {
            sl.dm_taken_turn = turn;
            sl.dm_taken = 0;
        }
        let tens = (amount / 10).min(255) as u8;
        sl.dm_taken = sl.dm_taken.saturating_add(tens);
        if q != p && s == 0 && !self.p[q].need_active {
            self.atk.dealt_active = self.atk.dealt_active.saturating_add(amount);
        }
        if pool.feat.dmg_memory && q != p && self.p[q].slots[s].damage >= self.hp(pool, q, s) {
            self.atk.ko_hit = true;
        }
        self.push_pend(pool, q, s);
        if pool.feat.on_damaged && q != p {
            let uid = self.p[q].slots[s].uid as u16;
            if let Some(k) = self.atk.pend[..self.atk.n_pend as usize].iter().position(|&r| r & 0xff == uid) {
                self.atk.pend_amt[k] = self.atk.pend_amt[k].saturating_add(tens);
            }
        }
    }

    /// Compute and deal the current attack's damage `base` to player q's slot s with the attack's flags.
    fn hit(&mut self, pool: &Pool, q: usize, s: usize, base: i32, extra_flags: u8) {
        // ---- R5 P2 ----
        let p = self.cur as usize;
        let (dmg, berry) = self.attack_damage(pool, p, base, q, s, self.atk.flags | extra_flags);
        self.deal_attack_damage(pool, p, q, s, dmg, berry);
    }

    /// The attack's damage to its target (the opponent's Active, or the ToTarget pick).
    fn main_damage(&mut self, pool: &Pool) {
        // ---- R5 P2 ----
        let p = self.cur as usize;
        let o = 1 - p;
        let t = self.atk.target;
        if t == NO_TARGET || self.atk.dmg <= 0 || (t == 0 && self.p[o].need_active) {
            return;
        }
        self.hit(pool, o, t as usize, self.atk.dmg, 0);
    }

    /// DamageMulti: deal the picked hits (F18).
    fn multi_damage(&mut self, pool: &Pool, amount: u16, ignore_wr: bool, ignore_fx_all: bool) {
        let o = 1 - self.cur as usize;
        let mut extra = 0u8;
        if ignore_wr {
            extra |= af::NO_WEAK | af::NO_RES;
        }
        if ignore_fx_all {
            extra |= af::IGNORE_FX_ALL;
        }
        for s in 0..MAX_SLOTS {
            let h = self.mhits[s];
            if h > 0 && s < self.p[o].n as usize {
                self.hit(pool, o, s, amount as i32 * h as i32, extra);
            }
        }
        self.mhits = [0; MAX_SLOTS];
    }

    /// Side effects (after damage). Returns true if a choice was opened.
    fn attack_pass1(&mut self, pool: &Pool, e: &Effect, er: EffRef) -> bool {
        let p = self.cur as usize;
        let o = 1 - p;
        // effects done to the opponent's Active (F19: effect immunity)
        let opp_fx = |me: &Game| me.p[o].n > 0 && !me.p[o].need_active && me.fx_ok(pool, fx::ATTACK, p, o, 0);
        match *e {
            Effect::SelfStatus { status } => self.inflict(pool, p, status),
            Effect::LockThisAttackNext { until_leaves_active } => {
                let (turn, i) = (self.turn + 2, self.atk.atk);
                if until_leaves_active && self.atk.card == self.atk.attacker {
                    // [R5 P3] "can't use <this attack> again until it leaves the Active Spot" (F42): cleared by
                    // `clear_attack_effects`
                    if let Some(sa) = self.attacker_slot().filter(|&s| s == 0) {
                        self.p[p].slots[sa].atk_lock_perm |= 1 << i.min(7);
                    }
                } else if self.atk.card == self.atk.attacker {
                    self.p[p].slots[0].lock_attack(turn, i);
                } else {
                    // a copied / Memory Helix attack: locked by name for this Pokémon (F25)
                    let pl = &mut self.p[p];
                    pl.clock_uid = self.atk.uid;
                    pl.clock_card = self.atk.card;
                    pl.clock_idx = i;
                    pl.clock_turn = turn;
                }
            }
            Effect::CopyAttack { from, filter, look, optional } => {
                // F25: collect the cards whose attacks may be copied; the attacker picks one attack
                self.n_copy_src = 0;
                self.copy_optional = optional;
                match from {
                    CopyFrom::MillTop => {
                        if let Some(c) = self.p[p].deck.pop() {
                            self.p[p].discard.push(c);
                            self.deck_changed(p, 1, false);
                            if self.cmatch_r(pool, filter, c) {
                                self.copy_src[0] = c;
                                self.n_copy_src = 1;
                            }
                        }
                    }
                    CopyFrom::OppTop => {
                        let d = self.p[o].deck.len();
                        for i in d.saturating_sub(look as usize)..d {
                            let c = self.p[o].deck.c[i];
                            let k = self.n_copy_src as usize;
                            if pool.card(c).is_pokemon() && self.cmatch_r(pool, filter, c) && !self.copy_src[..k].contains(&c) && k < MAX_COPY_SRC {
                                self.copy_src[k] = c;
                                self.n_copy_src += 1;
                            }
                        }
                        // the revealed cards are shuffled back
                        self.shuffle_deck(o);
                    }
                    _ => {
                        let mut buf = [NONE; MAX_COPY_SRC];
                        let k = self.copy_cards(pool, p, from, filter, &mut buf);
                        self.copy_src = buf;
                        self.n_copy_src = k as u8;
                    }
                }
                let k = self.copy_count(pool);
                if k == 0 {
                    // nothing to copy: the attack does nothing
                    self.atk.flags |= af::FAIL;
                    return false;
                }
                self.choice = Choice { kind: ChoiceKind::PickOpt, purpose: Purpose::Effect, eff: er, who: p as u8, n_opts: (k + optional as usize).min(255) as u8, ..Choice::EMPTY };
                self.phase = Phase::Choose(p as u8);
                return true;
            }
            Effect::LockDefenderAttack => {
                let k = if opp_fx(self) { pool.card(self.p[o].slots[0].top()).attacks.len().min(8) as u8 } else { 0 };
                if k > 0 {
                    self.choice = Choice { kind: ChoiceKind::PickOpt, purpose: Purpose::Effect, eff: er, who: p as u8, n_opts: k, ..Choice::EMPTY };
                    self.phase = Phase::Choose(p as u8);
                    return true;
                }
            }
            Effect::ReduceDamageNext { amount, attacker } => {
                let s = &mut self.p[p].slots[0];
                s.reduce_turn = self.turn + 1;
                s.reduce_amt = amount;
                // [R5 P2, F36] only from attackers matching (Metal Block)
                s.dm_reduce_vs = attacker.0;
            }
            Effect::WeakenDefender { amount } => {
                if opp_fx(self) {
                    let s = &mut self.p[o].slots[0];
                    s.weaken_turn = self.turn + 1;
                    s.weaken_amt = amount;
                }
            }
            Effect::NoWeaknessNext => self.p[p].slots[0].no_weak_turn = self.turn + 1,
            Effect::Status { status, counters } => {
                if opp_fx(self) {
                    self.inflict(pool, o, status);
                    self.set_poison_n(o, status, counters);
                }
            }
            Effect::CoinStatus { status, counters } => {
                if self.acoin() && opp_fx(self) {
                    self.inflict(pool, o, status);
                    self.set_poison_n(o, status, counters);
                }
            }
            Effect::SelfDamage { amount } => self.p[p].slots[0].damage += amount,
            // F34: `side: Own` picks 1 of my Benched Pokémon (none: nothing happens)
            Effect::Snipe { side, .. } => return self.open_slot(pool, p, if side == Sides::Own { 1 } else { 2 }, true, er, 1, 0, 0),
            Effect::DamageAny { wh, .. } => return self.open_slot(pool, p, 2, wh == Where::Bench, er, 1, 0, 0),
            Effect::SpreadBench { amount, both, side } => {
                let side = if both { Sides::Both } else { side };
                for q in [o, p] {
                    if (q == p && side == Sides::Opp) || (q == o && side == Sides::Own) {
                        continue;
                    }
                    for s in 1..self.p[q].n as usize {
                        self.hit(pool, q, s, amount as i32, 0);
                    }
                }
            }
            Effect::CountersPerHand { per } => {
                if opp_fx(self) {
                    self.p[o].slots[0].damage += per as u16 * 10 * self.p[p].hand.len() as u16;
                }
            }
            Effect::OppNoRetreat => {
                if opp_fx(self) {
                    self.p[o].slots[0].no_retreat_turn = self.turn + 1;
                }
            }
            Effect::DefenderCostUp { attack, retreat } => {
                if opp_fx(self) {
                    let s = &mut self.p[o].slots[0];
                    s.cost_up_turn = self.turn + 1;
                    s.cost_up_atk = attack;
                    s.cost_up_ret = retreat;
                }
            }
            Effect::CoinProtect | Effect::Protect | Effect::Shield { .. } => {
                // Protect / CoinProtect: "prevent all damage from and effects of attacks done to this Pokémon"
                let (dmg, fxb, coin) = match *e {
                    Effect::Shield { damage, effects, coin, .. } => (damage, effects, coin),
                    Effect::CoinProtect => (true, true, true),
                    _ => (true, true, false),
                };
                let team = matches!(*e, Effect::Shield { team: FRef(0..=0xFFFE), .. });
                if team {
                    // [R5 P2, F36] each of my Pokémon matching `team` (C.O.D.E.: Protect): read in attack_damage
                    let (turn, uid) = (self.turn + 1, self.atk.uid);
                    let pl = &mut self.p[p];
                    pl.team_shield_turn = turn;
                    pl.team_shield_ref = er;
                    pl.team_shield_uid = uid;
                } else if !coin || self.acoin() {
                    let turn = self.turn + 1;
                    let s = &mut self.p[p].slots[0];
                    s.shield_turn = turn;
                    s.shield_flags = (dmg as u8 * sh::DMG) | (fxb as u8 * sh::FX);
                    s.shield_ref = er;
                }
            }
            Effect::RetaliateNext { counters, equal } => {
                let s = &mut self.p[p].slots[0];
                s.retal_turn = self.turn + 1;
                // F37 `equal`: as many counters as the damage taken (sentinel 0xFF)
                s.retal_n = if equal { 0xFF } else { counters };
            }
            Effect::ToTarget { wh, .. } => {
                // pass 0: the attacker picks the Pokémon the damage goes to
                if self.open_slot(pool, p, 2, wh == Where::Bench, er, 1, 0, 0) {
                    return true;
                }
                self.atk.target = NO_TARGET;
            }
            Effect::DamageMulti { targets, amount, distinct, ignore_wr, ignore_fx_all, .. } => {
                self.mhits = [0; MAX_SLOTS];
                if self.open_slot(pool, p, 2, false, er, 1, 0, targets) {
                    // all `targets` picks (fewer if there aren't enough different Pokémon)
                    let cand = (0..self.p[o].n as usize).filter(|&s| self.slot_ok(pool, p, o, s)).count() as u8;
                    self.choice.min = if distinct { targets.min(cand) } else { targets };
                    let _ = (amount, ignore_wr, ignore_fx_all);
                    return true;
                }
            }
            Effect::MultiplyCounters { targets, .. } | Effect::ShuffleOppBench { targets, .. } => {
                self.mhits = [0; MAX_SLOTS];
                // [FINAL A] ShuffleOppBench `active`: any of the opponent's Pokémon
                let bench = matches!(e, Effect::ShuffleOppBench { active: false, .. });
                if self.open_slot(pool, p, 2, bench, er, 1, 0, targets) {
                    let cand = (0..self.p[o].n as usize).filter(|&s| self.slot_ok(pool, p, o, s)).count() as u8;
                    self.choice.min = targets.min(cand);
                    return true;
                }
            }
            Effect::SwitchSelf => return self.open_slot(pool, p, 1, true, er, 1, 0, 0),
            Effect::SelfToHand { discard_attached } => {
                // [R5 P4] `discard_attached` (F39); not while a PassiveNoReturnToHand works (Milotic, F49)
                if let Some(sa) = self.attacker_slot().filter(|_| !self.no_return(pool, p)) {
                    if discard_attached {
                        self.discard_attached(pool, p, sa);
                    }
                    self.remove_from_play(p, sa, true);
                }
            }
            Effect::HealSelf { amount, from_damage } => self.heal(pool, p, 0, if from_damage { self.atk.dealt_active } else { amount }),
            Effect::SelfEnergyToHand { n } | Effect::DiscardSelfEnergy { n } => {
                // [R5 P4] attached cards can't go to the hand while a PassiveNoReturnToHand works (Milotic, F49)
                if matches!(e, Effect::SelfEnergyToHand { .. }) && self.no_return(pool, p) {
                    self.x = 0;
                    return false;
                }
                let k = self.p[p].slots[0].n_energy;
                if n >= k {
                    // all of them: no decision
                    let to_hand = matches!(e, Effect::SelfEnergyToHand { .. });
                    let uid = self.p[p].slots[0].uid;
                    while self.p[p].slots[0].n_energy > 0 {
                        let i = self.p[p].slots[0].n_energy as usize - 1;
                        let c = self.remove_energy(pool, p, 0, i);
                        if to_hand {
                            self.p[p].hand.push(c);
                            self.reveal_in_hand(p, c);
                        } else {
                            self.energy_discarded(pool, p, uid, c);
                        }
                    }
                    self.x = k;
                } else {
                    return self.open_energy(pool, p, p, 0, n, n, er, 0, 0);
                }
            }
            Effect::DiscardOppEnergy { n } => {
                if !opp_fx(self) {
                    self.x = 0;
                    return false;
                }
                let k = self.p[o].slots[0].n_energy;
                if n >= k {
                    while self.p[o].slots[0].n_energy > 0 {
                        let i = self.p[o].slots[0].n_energy as usize - 1;
                        self.discard_energy(pool, o, 0, i);
                    }
                    self.x = k;
                } else {
                    return self.open_energy(pool, p, o, 0, n, n, er, 0, 0);
                }
            }
            Effect::CantAttackNext => self.p[p].slots[0].no_attack_turn = self.turn + 2,
            Effect::DefenderVulnerableNext { amount } => {
                if opp_fx(self) {
                    let s = &mut self.p[o].slots[0];
                    s.vuln_turn = self.turn + 2;
                    s.vuln_amt = amount;
                }
            }
            Effect::OppTrainerCoinNext => self.p[o].trainer_coin_turn = self.turn + 1,
            // ---- round 5 ----
            // [P0] gust inside an attack (F30 a): the attacker picks 1 of the opponent's Benched Pokémon (as in
            // `run_effects`); `slot_ok` step 0 skips Benched Pokémon protected from effects of attacks
            Effect::Gust | Effect::CoinGust | Effect::GustAndSwitch => return self.open_slot(pool, p, 2, true, er, 0, 0, 0),
            // [P0] marker only: its effects are pass 0 (`AttackDef.pass0`)
            Effect::BeforeDamage { .. } => {}
            // ---- R5 P1 ----
            // ---- R5 P2 ----
            // F34: one hit per Pokémon of the set fixed before the first hit
            Effect::DamageEach { amount, side, wh, filter, except_self, ignore_wr, coin, amount_per_x } => {
                let sa = self.attacker_slot();
                let mut set = [(0u8, 0u8); 2 * MAX_SLOTS];
                let mut k = 0;
                for q in [o, p] {
                    if (q == p && side == Sides::Opp) || (q == o && side == Sides::Own) {
                        continue;
                    }
                    let pl = &self.p[q];
                    for s in 0..pl.n as usize {
                        let ok = match wh {
                            Where::Any => !(s == 0 && pl.need_active),
                            Where::Active => s == 0 && !pl.need_active,
                            Where::Bench => s > 0,
                        };
                        if ok && !(except_self && q == p && sa == Some(s)) && self.pmatch_r(pool, filter, q, s) {
                            set[k] = (q as u8, s as u8);
                            k += 1;
                        }
                    }
                }
                let extra = if ignore_wr { af::NO_WEAK | af::NO_RES } else { 0 };
                let amt = if amount_per_x { amount as i32 * self.x as i32 } else { amount as i32 };
                for &(q, s) in &set[..k] {
                    if coin && !self.acoin() {
                        continue;
                    }
                    self.hit(pool, q as usize, s as usize, amt, extra);
                }
            }
            // F36: during my next turn this Pokémon's attacks (or only this attack) do N more
            Effect::BoostNext { amount, this_attack, attack } => {
                let turn = self.turn + 2;
                let idx = match attack {
                    // the named attack of this Pokémon (Watchog: Hyper Fang)
                    Some(n) => pool.card(self.p[p].slots[0].top()).attacks.iter().position(|a| Name32::new(&a.name) == n).map(|k| k as u8),
                    None if this_attack => Some(self.atk.atk),
                    None => Some(BOOST_ANY),
                };
                if let Some(idx) = idx {
                    let sl = &mut self.p[p].slots[0];
                    sl.dm_boost_turn = turn;
                    sl.dm_boost_amt = (amount / 10).min(255) as u8;
                    sl.dm_boost_atk = idx;
                }
            }
            // F38: the attacker picks the Special Condition (PickOpt over the set bits of `options`)
            Effect::StatusChoose { options } => {
                if opp_fx(self) && options != 0 {
                    self.choice = Choice { kind: ChoiceKind::PickOpt, purpose: Purpose::Effect, eff: er, who: p as u8, n_opts: options.count_ones() as u8, ..Choice::EMPTY };
                    self.phase = Phase::Choose(p as u8);
                    return true;
                }
            }
            // F36: the Defending Pokémon's Weakness is `etype` until the end of my next turn (an effect of the attack)
            Effect::DefenderWeakness { etype } => {
                if opp_fx(self) {
                    let turn = self.turn + 2;
                    let sl = &mut self.p[o].slots[0];
                    sl.dm_weak_turn = turn;
                    sl.dm_weak = etype as u8;
                }
            }
            // F36: during the opponent's next turn this Pokémon takes N more damage from attacks
            Effect::SelfVulnerableNext { amount } => {
                let turn = self.turn + 1;
                let sl = &mut self.p[p].slots[0];
                if sl.vuln_turn == turn {
                    sl.vuln_amt += amount;
                } else {
                    sl.vuln_turn = turn;
                    sl.vuln_amt = amount;
                }
            }
            // ---- R5 P3 ----
            Effect::SelfNoRetreatNext => {
                if let Some(sa) = self.attacker_slot().filter(|&s| s == 0) {
                    self.p[p].slots[sa].no_retreat_turn = self.turn + 2;
                }
            }
            Effect::DefenderLock { attack, smokescreen, smokescreen_coins, attach_from_hand, end_turn_on_attach } => {
                if opp_fx(self) {
                    let smoke = if !smokescreen {
                        0
                    } else if smokescreen_coins >= 2 {
                        lk::SMOKE2
                    } else {
                        lk::SMOKE
                    };
                    let bits = (attack as u8 * lk::ATTACK) | smoke | (attach_from_hand as u8 * lk::NO_ATTACH) | (end_turn_on_attach as u8 * lk::END_ON_ATTACH);
                    self.lock_defender(o, bits);
                }
            }
            Effect::DefenderTrap { counters } => {
                if opp_fx(self) {
                    self.lock_defender(o, lk::TRAP);
                    self.p[o].slots[0].trap_n = counters;
                }
            }
            Effect::Delayed { when, n, on } => {
                // the rest of the list runs later (F42)
                self.add_delayed(pool, p, er, when, on);
                self.atk_off(er.idx as usize + 1, n as usize);
            }
            // ---- R5 P4 ----
            Effect::ByOpp { n } => {
                // F46: the next n effects are the opponent's; they run as a bounded list, then the attack goes on
                let from = er.idx as usize + 1;
                self.atk_off(from, n as usize);
                self.run_effects_to(pool, o, er.card, er.list, from, 0, (from + n as usize) as u8);
                return self.is_over() || matches!(self.phase, Phase::Choose(_));
            }
            // ---- R5 P5 ----
            // ---- FINAL C ---- "attach … to this Pokémon" after it moved (Return Charge: switch, then attach):
            // the Attacking Pokémon wherever it is now
            Effect::Attach { to: AttachTo { wh: ToWhere::Itself, .. }, .. } => {
                let sa = self.attacker_slot().unwrap_or(0);
                return self.apply_effect(pool, p, e, sa, er);
            }
            ref e => return self.apply_effect(pool, p, e, 0, er),
        }
        false
    }

    fn after_attack(&mut self, pool: &Pool) {
        self.atk.active = false;
        self.process_kos(pool, true);
        if self.is_over() {
            return;
        }
        self.after = if pool.feat.attack_twice { After::SecondAttack } else { After::Checkup };
        self.next_promote(pool);
    }

    /// Festival Lead (F22): after the first attack (KOs and promotions done), may the same Pokémon attack again?
    fn second_attack_ok(&self, pool: &Pool) -> bool {
        let p = self.cur as usize;
        let pl = &self.p[p];
        pl.attacks_done == 1
            && pl.n > 0
            && !pl.need_active
            && pl.slots[0].uid == self.atk.uid
            && self.passive_on(pool, p, 0).map_or(false, |ab| ab.effects.iter().any(|e| matches!(e, Effect::AttackTwice)))
    }

    fn next_promote(&mut self, pool: &Pool) {
        // ---- FINAL C ---- a "you may" PassiveKoTo of the Knock Outs just processed (Huntail): its owner answers first
        if self.koto_ng > 0 {
            self.open_yesno(self.koto_p as usize, Purpose::KoToYes, EffRef::NONE, 0);
            return;
        }
        // Multi Adapter went away with a Knock Out: down to 1 Tool on each Pokémon first
        if pool.feat.multi_tool && self.check_tools(pool, true) {
            return;
        }
        let c = self.cur as usize;
        for q in [1 - c, c] {
            if self.p[q].need_active && self.p[q].n > 0 {
                self.phase = Phase::Promote(q as u8);
                return;
            }
        }
        match self.after {
            After::Checkup => self.checkup(pool),
            After::NextTurn => self.next_turn(pool),
            After::ResumeMain => self.phase = Phase::Main,
            After::SecondAttack => {
                if self.second_attack_ok(pool) {
                    self.phase = Phase::Main;
                    self.attack_only = true;
                } else {
                    self.checkup(pool);
                }
            }
        }
    }

    /// End-of-turn effects of the current player (F23), before the Checkup: Ignition-style energy is
    /// discarded, then Tool `end_turn` lists run (they may pause; `Game.eot` remembers the next slot).
    /// Returns true if a choice is open.
    fn end_of_turn(&mut self, pool: &Pool) -> bool {
        // ---- R5 P3 ----
        let p = self.cur as usize;
        if (pool.feat.delayed || pool.feat.triggers2) && (self.eot == 0 || self.eot == EOT_DELAYED) {
            // event triggers still queued (events during the attack, F43), then delayed effects (F42): the
            // opponent's "at the end of your opponent's next turn", then mine "at the end of this turn"
            // (`eot` = EOT_DELAYED while one is paused for a choice)
            if pool.feat.triggers2 && self.eot == 0 && (self.down_uid != 0 || self.up_uid != 0) {
                // moves during the attack
                self.emit_moves(pool);
                self.down_uid = 0;
                self.up_uid = 0;
            }
            self.eot = EOT_DELAYED;
            if self.n_trig > 0 && self.drain_triggers(pool, true) {
                return true;
            }
            if pool.feat.delayed && (self.fire_delayed(pool, 1 - p, DelayWhen::EndOfOppTurn) || self.fire_delayed(pool, p, DelayWhen::EndOfThisTurn)) {
                return true;
            }
            self.eot = 0;
        }
        if self.eot == 0 {
            for s in 0..self.p[p].n as usize {
                let mut k = self.p[p].slots[s].n_energy as usize;
                while k > 0 {
                    k -= 1;
                    let c = self.p[p].slots[s].energy[k];
                    if pool.card(c).end_turn_discard {
                        self.discard_energy(pool, p, s, k);
                    }
                }
            }
            self.eot = 1;
        }
        // [FINAL C] Multi Adapter: then each second Tool (eot - 1 = n + slot)
        let lim = if pool.feat.multi_tool { 2 } else { 1 };
        while ((self.eot - 1) as usize) < lim * self.p[p].n as usize {
            let (s, second) = {
                let k = (self.eot - 1) as usize;
                let n = self.p[p].n as usize;
                if k < n { (k, false) } else { (k - n, true) }
            };
            self.eot += 1;
            let sl = self.p[p].slots[s];
            let tool = if second { if self.tool2_works(pool, p, &sl) { sl.tool2 } else { NONE } } else { sl.tool };
            if tool != NONE && !pool.card(tool).end_turn.is_empty() && !self.tools_off(pool) && self.holder_at(pool, tool, p, s) && self.requires_ok(pool, &pool.card(tool).end_turn, p, s) {
                self.reset_registers();
                self.run_effects(pool, p, tool, END_TURN_LIST, 0, s);
                if self.is_over() || matches!(self.phase, Phase::Choose(_)) {
                    return true;
                }
            }
        }
        false
    }

    /// Pokémon Checkup between turns.
    fn checkup(&mut self, pool: &Pool) {
        // ---- R5 P2 ----
        let c = self.cur as usize;
        self.attack_only = false;
        if pool.feat.end_turn {
            if self.end_of_turn(pool) {
                return;
            }
            self.eot = 0;
        }
        self.cure_both(pool);
        // ---- FINAL A ---- "during your next turn" (Ribombee) ends here: Checkup KOs are between turns
        if pool.feat.def_ko_prize {
            let k = (self.turn / 2 & 1) as usize;
            if self.p[c].dkp_turn[k] == self.turn {
                self.p[c].dkp_n[k] = 0;
            }
        }
        // F38: extra Poison / Burn counters (Stadium and Abilities), read before the conditions change
        let extra = if pool.feat.checkup_mod { self.checkup_status_extra(pool) } else { [[0u8; 2]; 2] };
        {
            let Game { p, rng, .. } = self;
            for q in [c, 1 - c] {
                let pl = &mut p[q];
                if pl.n == 0 || pl.need_active {
                    continue;
                }
                let st = pl.status;
                if st & POISON != 0 {
                    // Tormenting Poison-style amounts (F38); the counters are not an effect of an attack (§7 T10)
                    let n = if pl.poison_n > 0 { pl.poison_n } else { 1 };
                    pl.slots[0].damage += (n as u16 + extra[q][0] as u16) * 10;
                }
                if st & BURN != 0 {
                    pl.slots[0].damage += 20 + extra[q][1] as u16 * 10;
                    if rng.coin() {
                        pl.status &= !BURN;
                    }
                }
                if st & ASLEEP != 0 && rng.coin() {
                    pl.status &= !ASLEEP;
                }
                if st & PARA != 0 && q == c {
                    pl.status &= !PARA;
                }
            }
        }
        // Ability counters (Froslass Freezing Shroud, CheckupExtra without a status), turn player's first.
        // Each working copy places its own (unless `no_stack`); on the opponent's Pokémon they are effects of
        // the holder's Ability (`counters_ok`: Hide 'n' Sneak, Battle Cage on the Bench) (R5 P2-bugs 3).
        for r in [c, 1 - c] {
            let mut seen = [u16::MAX; MAX_SLOTS];
            for t in 0..self.p[r].n as usize {
                // cheap card check first: only Pokémon with a Checkup-counter passive
                // [perf] (cached: a Passive ability holding one; `passive_on` below needs the Passive trigger anyway)
                let has = pool.pf(self.p[r].slots[t].top()) & pf::CHECKUP_CTR != 0;
                if !has {
                    continue;
                }
                let Some(ab) = self.passive_on(pool, r, t) else { continue };
                if ab.no_stack {
                    let nid = pool.card(self.p[r].slots[t].top()).name_id;
                    if seen.contains(&nid) {
                        continue;
                    }
                    seen[t] = nid;
                }
                for e in &ab.effects {
                    match *e {
                        Effect::PassiveCheckupCounters { n } => {
                            for q in 0..2 {
                                for s in 0..self.p[q].n as usize {
                                    let d = pool.card(self.p[q].slots[s].top());
                                    let has_ab = d.ability.as_ref().map_or(false, |a| !a.effects.iter().any(|e| matches!(e, Effect::PassiveCheckupCounters { .. })));
                                    if has_ab && !self.ability_off(pool, q, s) && self.counters_ok(pool, fx::ABILITY, r, q, s) {
                                        self.p[q].slots[s].damage += n as u16 * 10;
                                    }
                                }
                            }
                        }
                        Effect::CheckupExtra { status: None, n, side, filter, active_only } if pool.feat.checkup_mod && (!active_only || (t == 0 && !self.p[r].need_active)) => {
                            self.checkup_extra_each(pool, fx::ABILITY, r, side, filter, n);
                        }
                        _ => {}
                    }
                }
            }
            // ---- FINAL C ---- r's OnCheckup abilities (Snorlax Good Sleep), after r's Ability counters
            if pool.feat.on_checkup {
                self.on_checkup(pool, r);
            }
        }
        if pool.feat.checkup_mod {
            for e in self.stadium_effects(pool) {
                if let Effect::CheckupExtra { status: None, n, side, filter, .. } = *e {
                    self.checkup_extra_each(pool, fx::STADIUM, self.stadium_owner as usize, side, filter, n);
                }
            }
        }
        self.process_kos(pool, false);
        if self.is_over() {
            return;
        }
        self.after = After::NextTurn;
        self.next_promote(pool);
    }

    // ---- FINAL C ----
    /// Player r's working `OnCheckup` abilities run (after the Special Conditions; the ability's `Require`s
    /// decide, e.g. Good Sleep `SelfMatch{status: [Asleep]}`: an Active still Asleep after its flip). Their
    /// effects make no choices (Heal / HealFull of the ability's Pokémon).
    fn on_checkup(&mut self, pool: &Pool, r: usize) {
        for t in 0..self.p[r].n as usize {
            if t == 0 && self.p[r].need_active {
                continue;
            }
            let top = self.p[r].slots[t].top();
            let Some(ab) = &pool.card(top).ability else { continue };
            if !ab.has_trigger(Trigger::OnCheckup) || self.ability_off(pool, r, t) || !self.requires_ok(pool, &ab.effects, r, t) {
                continue;
            }
            self.reset_registers();
            self.run_effects(pool, r, top, 1, 0, t);
            debug_assert!(!matches!(self.phase, Phase::Choose(_)), "an OnCheckup ability made a choice");
        }
    }

    /// [R5 P2, F38] extra Checkup counters on each player's Poisoned / Burned Active: [player][0 = Poison,
    /// 1 = Burn] from the Stadium (both players; never prevented) and from working Abilities (each copy,
    /// unless `no_stack`; on the opponent's Pokémon an effect of that Ability: `counters_ok`).
    fn checkup_status_extra(&self, pool: &Pool) -> [[u8; 2]; 2] {
        let mut out = [[0u8; 2]; 2];
        let mut add = |me: &Game, kind: u8, by: usize, st: Status, n: u8, side: Sides, filter: FRef| {
            let k = match st {
                Status::Poisoned => 0,
                Status::Burned => 1,
                _ => return,
            };
            for q in 0..2 {
                let pl = &me.p[q];
                if pl.n == 0 || pl.need_active || pl.status & st.bit() == 0 || (side == Sides::Own && q != by) || (side == Sides::Opp && q == by) {
                    continue;
                }
                if me.pmatch_r(pool, filter, q, 0) && (kind == fx::STADIUM || me.counters_ok(pool, kind, by, q, 0)) {
                    out[q][k] = out[q][k].saturating_add(n);
                }
            }
        };
        for e in self.stadium_effects(pool) {
            if let Effect::CheckupExtra { status: Some(st), n, side, filter, .. } = *e {
                add(self, fx::STADIUM, self.stadium_owner as usize, st, n, side, filter);
            }
        }
        for r in 0..2 {
            let mut seen = [u16::MAX; MAX_SLOTS];
            for t in 0..self.p[r].n as usize {
                if pool.pf(self.p[r].slots[t].top()) & pf::CHECKUP_ST == 0 {
                    continue;
                }
                let Some(ab) = self.passive_on(pool, r, t) else { continue };
                if ab.no_stack {
                    let nid = pool.card(self.p[r].slots[t].top()).name_id;
                    if seen.contains(&nid) {
                        continue;
                    }
                    seen[t] = nid;
                }
                for e in &ab.effects {
                    if let Effect::CheckupExtra { status: Some(st), n, side, filter, active_only } = *e {
                        if !active_only || (t == 0 && !self.p[r].need_active) {
                            add(self, fx::ABILITY, r, st, n, side, filter);
                        }
                    }
                }
            }
        }
        out
    }

    /// [R5 P2, F38] `n` counters on each Pokémon of `side` (relative to player `by`) matching `filter`.
    fn checkup_extra_each(&mut self, pool: &Pool, kind: u8, by: usize, side: Sides, filter: FRef, n: u8) {
        for q in 0..2 {
            if (side == Sides::Own && q != by) || (side == Sides::Opp && q == by) {
                continue;
            }
            for s in 0..self.p[q].n as usize {
                if (s == 0 && self.p[q].need_active) || !self.pmatch_r(pool, filter, q, s) {
                    continue;
                }
                if kind == fx::STADIUM || self.counters_ok(pool, kind, by, q, s) {
                    self.p[q].slots[s].damage += n as u16 * 10;
                }
            }
        }
    }

    /// [R5 P2, F38] after inflicting `st` on q's Active: a Poisoning with `counters` places that many each
    /// Checkup (a new Poisoning replaces the old amount; `inflict` resets it to the normal 1).
    #[inline]
    fn set_poison_n(&mut self, q: usize, st: Status, counters: u8) {
        if st == Status::Poisoned && counters > 0 && self.p[q].status & POISON != 0 {
            self.p[q].poison_n = counters;
        }
        // ---- FINAL A ---- `Status{Confused, counters}` (Lanturn: 8 instead of 3)
        if st == Status::Confused && counters > 0 && self.p[q].status & CONF != 0 {
            self.p[q].conf_n = counters;
        }
    }

    // ---- FINAL A ----
    /// [Final A] Stadium HealMult (Legendary Trench): the factor applied to every heal (1 = none)
    fn heal_factor(&self, pool: &Pool) -> u16 {
        let mut f = 1u16;
        for e in self.stadium_effects(pool) {
            if let Effect::HealMult { factor } = *e {
                f = f.saturating_mul(factor.max(1) as u16);
            }
        }
        f
    }

    /// [Final A, F53 v2] A coin of the attacking player for the current attack: live, recorded by the Backtrack
    /// Badge probe's dry run (`cb_mode` 1), or replayed from the coins the player saw and kept (`cb_mode` 2).
    #[inline]
    fn acoin(&mut self) -> bool {
        if self.atk.cb_mode == 0 {
            return self.rng.coin();
        }
        self.acoin_slow()
    }

    fn acoin_slow(&mut self) -> bool {
        if self.atk.cb_mode == 1 {
            let c = self.rng.coin();
            let a = &mut self.atk;
            if a.cb_n < 64 {
                a.cb |= (c as u64) << a.cb_n;
            }
            a.cb_n = a.cb_n.saturating_add(1);
            return c;
        }
        let a = &mut self.atk;
        if a.cb_pos < a.cb_n.min(64) {
            let c = (a.cb >> a.cb_pos) & 1 != 0;
            a.cb_pos += 1;
            if a.cb_pos >= a.cb_n {
                a.cb_mode = 0;
            }
            return c;
        }
        a.cb_mode = 0;
        self.rng.coin()
    }

    /// [Final A, F53 v2] Backtrack Badge: "after you flip any coins for an attack of the Colorless Pokémon this
    /// card is attached to, you may ignore all results of those coin flips and begin flipping those coins
    /// again" (once during your turn). Called before the attack's effect `i` (of pass `pass`) that flips coins,
    /// when the attacker has a working ToolReflip. The batch = effect i and the effects after it that only
    /// flip, test conditions or scale damage (pass 0: "flip 3 coins" written as Flip / SkipUnless runs). The
    /// batch is dry-run on a copy (its coins recorded), the coins are stored in `atk.cb` (public: both players
    /// see them) and the attacker answers a YesNo: yes = the batch runs with new coins, no = with these.
    /// Returns true if the YesNo opened (the attack resumes at effect i).
    fn reflip_probe(&mut self, pool: &Pool, i: usize, pass: usize) -> bool {
        let p = self.cur as usize;
        let Some(sa) = self.attacker_slot() else { return false };
        let turn = self.turn;
        let sl = self.p[p].slots[sa];
        let mut badge = None;
        for (from, e) in self.attached_fx(pool, p, &sl) {
            if let Effect::ToolReflip { once_per_turn } = *e {
                if once_per_turn && self.p[p].reflip_turn == turn {
                    continue;
                }
                let k = pool.card(from).effects.iter().position(|x| matches!(x, Effect::ToolReflip { .. })).unwrap_or(0);
                badge = Some(EffRef { card: from, list: 0, idx: k as u8 });
                break;
            }
        }
        let Some(er) = badge else { return false };
        let ad = &pool.card(self.atk.card).attacks[self.atk.atk as usize];
        let effs = &ad.effects;
        let mut j = i + 1;
        while j < effs.len() {
            let e = &effs[j];
            let p0 = is_pass0(ad, j);
            let ok = e.flips_coins()
                || matches!(e, Effect::SkipUnless { .. } | Effect::SkipIf { .. })
                || if pass == 0 { !p0 || (e.is_scaler() && !matches!(e, Effect::Optional { .. })) } else { p0 };
            if !ok {
                break;
            }
            j += 1;
        }
        self.atk.rf_end[pass] = j as u8;
        let mut g = *self;
        g.atk.idx = i as u8;
        g.atk.stop = j as u8;
        g.atk.cb = 0;
        g.atk.cb_n = 0;
        g.atk.cb_mode = 1;
        g.attack_run(pool);
        if g.atk.cb_n == 0 {
            return false;
        }
        self.rng = g.rng;
        self.atk.cb = g.atk.cb;
        self.atk.cb_n = g.atk.cb_n;
        self.atk.cb_pos = 0;
        self.atk.cb_mode = 0;
        self.atk.idx = i as u8;
        self.open_yesno(p, Purpose::Effect, er, 0);
        true
    }

    fn next_turn(&mut self, pool: &Pool) {
        // ---- R5 P1 ----
        {
            // Prizes taken during the turn that ends (incl. its Checkup); mark the next player's start
            let c = self.cur as usize;
            let pl = &mut self.p[c];
            pl.prize_last = pl.prize_mark.saturating_sub(pl.prizes.len() as u8);
            let nx = &mut self.p[1 - c];
            nx.prize_mark = nx.prizes.len() as u8;
        }
        // ---- R5 P3 ----
        // event triggers of the turn that ended without resolving (an event during an attack) are dropped
        self.n_trig = 0;
        self.down_uid = 0;
        self.up_uid = 0;
        self.cur ^= 1;
        self.turn += 1;
        if self.turn > self.max_turns {
            self.winner = DRAW;
            self.phase = Phase::Over;
            return;
        }
        self.begin_turn();
        // "at the start of my next turn" delayed effects (F42)
        if pool.feat.delayed && self.phase == Phase::Main && self.p[self.cur as usize].n_delayed > 0 {
            let c = self.cur as usize;
            self.fire_delayed(pool, c, DelayWhen::MyNextTurn);
            if self.phase == Phase::Main {
                self.midturn(pool);
            }
        }
    }

    fn begin_turn(&mut self) {
        // ---- R5 P3 ----
        let p = self.cur as usize;
        let pl = &mut self.p[p];
        pl.attached = false;
        pl.supporter = false;
        pl.supporter_card = NONE;
        pl.retreated = false;
        pl.stadium_played = false;
        pl.n_bonus = 0;
        pl.n_groups = 0;
        pl.unlimited_uses = 0;
        pl.ko_last_turn = pl.ko_flag;
        pl.ko_flag = false;
        pl.ko_last_cards = pl.ko_cards;
        pl.ko_cards = [NONE; MAX_SLOTS];
        pl.ko_last_by_atk = pl.ko_by_atk;
        pl.ko_by_atk = 0;
        pl.prize_bonus = 0;
        pl.stadium_used = false;
        pl.attacks_done = 0;
        if !self.draw(p) {
            self.winner = 1 - p as u8;
            self.phase = Phase::Over;
            return;
        }
        self.phase = Phase::Main;
    }

    /// Knock Out every Pokémon with damage >= HP and take Prizes. `by_attack`: right after an attack,
    /// so a Pokémon of the defender damaged by it is "Knocked Out by damage from an attack" (F07).
    /// [R5 P4] Prizes and destinations (F40 `PassivePrize` / `StadiumPrize`, F39 `PassiveKoTo`) are read while
    /// every KO'd Pokémon is still in play; Pokémon Knocked Out because of those removals follow in a next round.
    fn process_kos(&mut self, pool: &Pool, by_attack: bool) {
        // ---- R5 P4 ----
        if self.is_over() {
            return;
        }
        let mut take = [0u8; 2];
        let cur = self.cur as usize;
        loop {
            let mut ko = [0u16; 2];
            let mut pz = [[0u8; MAX_SLOTS]; 2];
            let mut dest = [[(None, None); MAX_SLOTS]; 2];
            // ---- FINAL C ---- "you may" PassiveKoTo (Huntail): the attached cards it may return
            let mut kopt = [[FRef::NONE; MAX_SLOTS]; 2];
            for q in 0..2 {
                for i in 0..self.p[q].n as usize {
                    if self.is_ko(pool, q, i) {
                        ko[q] |= 1 << i;
                        pz[q][i] = self.ko_prizes(pool, q, i, by_attack);
                        if pool.feat.prize_mod {
                            let atk_ko = by_attack && q != cur && self.p[q].slots[i].atk_hit_turn == self.turn;
                            dest[q][i] = self.ko_dest(pool, q, i, atk_ko);
                            if pool.feat.koto_opt {
                                kopt[q][i] = self.ko_dest_opt(pool, q, i, atk_ko);
                            }
                        }
                    }
                }
            }
            if ko == [0, 0] {
                break;
            }
            for q in 0..2 {
                let mut removed = 0;
                for k in 0..MAX_SLOTS {
                    if ko[q] & (1 << k) == 0 {
                        continue;
                    }
                    let i = k - removed;
                    removed += 1;
                    let sl = self.p[q].slots[i];
                    let atk_ko = by_attack && q != cur && sl.atk_hit_turn == self.turn;
                    take[1 - q] += pz[q][k];
                    if cur != q {
                        self.p[q].ko_flag = true;
                        if let Some(j) = self.p[q].ko_cards.iter().position(|&c| c == NONE) {
                            self.p[q].ko_cards[j] = sl.top();
                            if atk_ko {
                                self.p[q].ko_by_atk |= 1 << j;
                            }
                        }
                    }
                    let (stack_to, att_to) = dest[q][k];
                    for j in 0..sl.depth as usize {
                        self.ko_card_to(q, sl.stack[j], stack_to.unwrap_or(EDest::Discard));
                    }
                    // ---- FINAL C ----
                    let ko_opt = kopt[q][k];
                    let g0 = self.koto_end.get(self.koto_ng.wrapping_sub(1) as usize).map_or(0, |&e| e as usize) * (self.koto_ng > 0) as usize;
                    let mut gn = g0;
                    for &c in &sl.energy[..sl.n_energy as usize] {
                        let to = att_to.filter(|&(f, _)| self.cmatch_r(pool, f, c)).map_or(EDest::Discard, |(_, d)| d);
                        self.ko_card_to(q, c, to);
                        // ---- FINAL C ---- may come back to the hand (Yes in `next_promote`)
                        if !ko_opt.is_none() && to == EDest::Discard && gn < MAX_KOTO && (self.koto_ng as usize) < MAX_KOTO_G && self.cmatch_r(pool, ko_opt, c) {
                            self.koto[gn] = c;
                            gn += 1;
                        }
                    }
                    if gn > g0 {
                        self.koto_end[self.koto_ng as usize] = gn as u8;
                        self.koto_ng += 1;
                        self.koto_p = q as u8;
                    }
                    // [FINAL C] both Tools
                    for t in sl.tools() {
                        if t != NONE {
                            let to = att_to.filter(|&(f, _)| self.cmatch_r(pool, f, t)).map_or(EDest::Discard, |(_, d)| d);
                            self.ko_card_to(q, t, to);
                        }
                    }
                    if stack_to == Some(EDest::Deck) || att_to.map_or(false, |(_, d)| d == EDest::Deck) {
                        self.shuffle_deck(q);
                    }
                    let pl = &mut self.p[q];
                    let n = pl.n as usize;
                    for j in i..n - 1 {
                        pl.slots[j] = pl.slots[j + 1];
                    }
                    pl.n -= 1;
                    if i == 0 && !pl.need_active {
                        pl.need_active = true;
                        pl.status = 0;
                    }
                }
            }
        }
        for q in 0..2 {
            for _ in 0..take[q] {
                if !self.take_prize(q) {
                    break;
                }
            }
        }
        let w0 = (take[0] > 0 && self.p[0].prizes.is_empty()) || self.p[1].n == 0;
        let w1 = (take[1] > 0 && self.p[1].prizes.is_empty()) || self.p[0].n == 0;
        if w0 || w1 {
            self.winner = match (w0, w1) {
                (true, true) => DRAW,
                (true, false) => 0,
                _ => 1,
            };
            self.phase = Phase::Over;
        }
    }

    /// A card of q's KO'd Pokémon goes to `to` (F39 `PassiveKoTo`; the hand: known to both players).
    #[inline]
    fn ko_card_to(&mut self, q: usize, c: u16, to: EDest) {
        match to {
            EDest::Discard => self.p[q].discard.push(c),
            EDest::Deck => self.p[q].deck.push(c),
            EDest::Hand => {
                self.p[q].hand.push(c);
                self.reveal_in_hand(q, c);
            }
        }
    }

    // ------------------------------------------------------- hidden information

    /// A copy of the game where everything `obs` cannot see is re-dealt at random:
    /// opponent hand + deck + prizes, and obs's own deck + prizes. The game RNG is
    /// re-seeded so future coin flips/draws are not the real ones.
    ///
    /// Kept fixed (`fixed_hidden`): obs's deck while obs is searching it (`Phase::Choose(obs)` on a deck zone),
    /// the cards obs knows on top / at the bottom of its deck, the opponent's hand while obs is picking from it
    /// (revealed), and every card out of its zone in the middle of a resolution (in-flight Trainer, pending /
    /// held cards). [R5 P4] Also: the opponent's hand cards obs has seen (`known_hand`, F56 1), the opponent's
    /// deck window while obs picks from it (F56 2: Lure Out, Accompanying Flute), and face-up Prizes (F49).
    pub fn determinize(&self, obs: usize, seed: u64) -> Game {
        // ---- R5 P4 ----
        let mut g = *self;
        let mut r = Rng::new(seed);
        let mut buf = [0u16; 128];
        for q in [obs, 1 - obs] {
            let fx = self.fixed_hidden(obs, q);
            let pl = &self.p[q];
            if q == obs && self.obs_searching_own(obs) {
                // obs is searching its own deck: nothing of its own is re-dealt
                continue;
            }
            // gather the hidden positions (hand, deck, Prizes), shuffle, deal back
            let mut k = 0;
            for (i, &c) in pl.hand.as_slice().iter().enumerate() {
                if fx.hand & (1 << i) == 0 {
                    buf[k] = c;
                    k += 1;
                }
            }
            for (i, &c) in pl.deck.as_slice().iter().enumerate() {
                if fx.deck & (1 << i) == 0 {
                    buf[k] = c;
                    k += 1;
                }
            }
            for (i, &c) in pl.prizes.as_slice().iter().enumerate() {
                if fx.prizes & (1 << i) == 0 {
                    buf[k] = c;
                    k += 1;
                }
            }
            r.shuffle(&mut buf[..k]);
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
        g.rng = Rng::new(r.next());
        g
    }

    /// [R5 P4] The positions of player q's hand / deck / Prizes that `obs` knows (bit i = position i), so
    /// `determinize` / `determinize_with` keep them (F56, F49). obs's own hand is always known.
    pub fn fixed_hidden(&self, obs: usize, q: usize) -> Fixed {
        let mask64 = Game::mask64;
        let pl = &self.p[q];
        let ch = &self.choice;
        let choosing = self.phase == Phase::Choose(obs as u8) && ch.kind == ChoiceKind::PickCard;
        let len = pl.deck.len();
        let mut f = Fixed { hand: 0, deck: 0, prizes: pl.prize_up };
        let window = |look: u8, zone: Src| -> u64 {
            let look = (look as usize).min(len);
            match zone {
                Src::Deck => mask64(len),
                Src::Top => mask64(len) & !mask64(len - look),
                Src::Bottom => mask64(look),
                _ => 0,
            }
        };
        if q == obs {
            f.hand = mask64(pl.hand.len());
            if self.obs_searching_own(obs) {
                f.deck = mask64(len);
            } else {
                // the cards obs knows on top / at the bottom of its deck (F11)
                let kt = (pl.known_top as usize).min(len);
                let kb = (pl.known_bottom as usize).min(len - kt);
                f.deck = mask64(kb) | (mask64(len) & !mask64(len - kt));
            }
            return f;
        }
        if choosing && ch.who as usize == q && matches!(ch.zone, Src::Hand | Src::OppHand) {
            // obs is picking from the opponent's revealed hand
            f.hand = mask64(pl.hand.len());
        } else {
            // F56 (1): the opponent's hand cards obs has seen stay (multiset: the first unmarked copy of each)
            for &c in pl.known_hand.as_slice() {
                if let Some(i) = (0..pl.hand.len()).find(|&i| f.hand & (1 << i) == 0 && pl.hand.c[i] == c) {
                    f.hand |= 1 << i;
                }
            }
        }
        if choosing && ch.who as usize == q {
            // F56 (2): obs is picking from the opponent's deck: the looked-at window stays
            f.deck = window(ch.look, ch.zone);
        }
        // ---- FINAL B ---- the opponent's deck cards / face-down Prizes obs has looked at (while still in place)
        let ob = &self.p[obs];
        for i in 0..ob.peek_n as usize {
            let pos = ob.peek_lo as usize + i;
            if pos < len && pl.deck.c[pos] == ob.peek_c[i] {
                f.deck |= 1 << pos;
            }
        }
        if ob.pz_seen != 0 {
            for k in 0..pl.prizes.len() {
                if ob.pz_seen & (1 << k) != 0 && pl.prizes.c[k] == ob.pz_c[k] {
                    f.prizes |= 1 << k;
                }
            }
        }
        f
    }

    /// obs is picking from its own deck (it sees it: nothing of its own is re-dealt).
    fn obs_searching_own(&self, obs: usize) -> bool {
        let ch = &self.choice;
        self.phase == Phase::Choose(obs as u8) && ch.kind == ChoiceKind::PickCard && ch.who as usize == obs && matches!(ch.zone, Src::Deck | Src::Top | Src::Bottom)
    }

    /// Bits 0..n set.
    #[inline]
    pub fn mask64(n: usize) -> u64 {
        if n >= 64 {
            u64::MAX
        } else {
            (1u64 << n) - 1
        }
    }

    // ------------------------------------------------- R5 P4: removal, Prizes, hands, zones (helpers)

    /// `choice.step` of the target pick of a Trainer used by `UseTrainer` (F46)
    const USE_TARGET_STEP: u8 = 200;
    /// card ids counted by a table in `update_info` (larger ids: a plain count)
    const INFO_IDS: usize = 4096;

    /// Is `e` the targeted effect of a Trainer (the one `infer_target` reads)?
    fn trainer_target_effect(e: &Effect) -> bool {
        matches!(
            e,
            Effect::Gust
                | Effect::GustAndSwitch
                | Effect::CoinGust
                | Effect::OppEnergyDiscard { .. }
                | Effect::Switch
                | Effect::Heal { target: EffTarget::Target, .. }
                | Effect::HealFull
                | Effect::MoveBasicEnergy
                | Effect::RareCandy
                | Effect::DiscardTargetTool
                | Effect::ToHand
                | Effect::SwapFromDiscard { .. }
                | Effect::ShieldTarget { .. }
                | Effect::Devolve { side: Side::Me, target: DevolveTarget::Target, .. }
        )
    }

    /// PickSlot sides of a Trainer target kind (bit0 own, bit1 the opponent's).
    fn use_target_sides(t: Target) -> u8 {
        match t {
            Target::None => 0,
            Target::OppBench | Target::OppWithEnergy | Target::OppToolOrSpecial => 2,
            _ => 1,
        }
    }

    /// May player q pick player t's slot s as the target of the Trainer `card` used without playing it
    /// (the same targets as playing it; an opponent's Pokémon protected from the using attack's effects is not)?
    fn use_target_ok(&self, pool: &Pool, q: usize, card: u16, list: u8, t: usize, s: usize) -> bool {
        let d = pool.card(card);
        // [Final B] a mode of the used Trainer (list MODE_LIST + m) has its own target kind
        let (tk, effs, m) = Game::use_list_target(d, list);
        let sides = Game::use_target_sides(tk);
        if (sides == 2) != (t != q) {
            return false;
        }
        let mut out = ActList::new();
        self.trainer_targets(pool, q, d, 0, tk, effs, m, &mut out);
        out.as_slice().iter().any(|&a| a == Action::Trainer(0, s as u8 | m << 5)) && (t == q || !self.atk.active || self.fx_ok(pool, fx::ATTACK, q, t, s))
    }

    /// [Final B] (target kind, effects, mode) of a used Trainer's list: 0 = its effects, MODE_LIST + m = mode m.
    fn use_list_target(d: &CardDef, list: u8) -> (Target, &[Effect], u8) {
        if (MODE_LIST..STADIUM_LIST).contains(&list) {
            let m = list - MODE_LIST;
            (d.mode_targets.get(m as usize).copied().unwrap_or(Target::None), d.modes.get(m as usize).map_or(&[][..], |v| &v[..]), m)
        } else {
            (d.target, &d.effects[..], 0)
        }
    }

    /// The Trainers `UseTrainer` may use (F46): distinct cards of `from` matching `filter`, with their `Require`s
    /// met, one effect list (no modes) and no cost (unless `costs`, below); a targeted one needs a target. Returns how many.
    /// [Final B] with `costs`, a card with modes gives one option per legal mode (list `MODE_LIST + m`) and a
    /// card with a discard cost needs that many other cards in my hand. `out[i]` = (card, effect list).
    fn use_candidates(&self, pool: &Pool, p: usize, from: UseFrom, filter: FRef, costs: bool, out: &mut [(u16, u8); 8]) -> usize {
        let o = 1 - p;
        let zone: &[u16] = match from {
            UseFrom::OppHand => self.p[o].hand.as_slice(),
            UseFrom::MillTop => &self.copy_src[..self.n_copy_src as usize],
        };
        let mut k = 0;
        for &c in zone {
            let d = pool.card(c);
            if k == out.len() || out[..k].iter().any(|x| x.0 == c) || !d.is_trainer() || !self.cmatch_r(pool, filter, c) {
                continue;
            }
            if !costs && (!d.modes.is_empty() || d.discard_cost > 0) {
                continue;
            }
            // ---- FINAL B ---- "you can use this card only if you discard another card from your hand"
            if d.discard_cost as usize > self.p[p].hand.len() {
                continue;
            }
            let lists = if d.modes.is_empty() { 0..1 } else { MODE_LIST..MODE_LIST + d.modes.len().min(8) as u8 };
            for list in lists {
                let (tk, effs, _) = Game::use_list_target(d, list);
                if k == out.len() || !self.requires_ok(pool, effs, p, 0) {
                    continue;
                }
                if tk != Target::None && effs.iter().any(Game::trainer_target_effect) {
                    let t = if Game::use_target_sides(tk) == 2 { o } else { p };
                    if !(0..self.p[t].n as usize).any(|s| self.use_target_ok(pool, p, c, list, t, s)) {
                        continue;
                    }
                }
                out[k] = (c, list);
                k += 1;
            }
        }
        k
    }

    /// A working `PassiveNoReturnToHand` (Milotic, F49): q's Pokémon in play and attached cards can't be put into q's hand.
    pub fn no_return(&self, pool: &Pool, q: usize) -> bool {
        pool.feat.no_return
            && (0..2).any(|r| {
                self.has_passive(pool, r, |e| matches!(*e, Effect::PassiveNoReturnToHand { side } if (side == Side::Opp) == (r != q)))
            })
    }

    /// Player q takes 1 Prize card (the last one; a face-up one is known to both players). False if none is left.
    fn take_prize(&mut self, q: usize) -> bool {
        let pl = &mut self.p[q];
        let k = pl.prizes.len();
        if k == 0 {
            return false;
        }
        let up = pl.prize_up & (1 << (k - 1)) != 0;
        pl.prize_up &= !(1u8 << (k - 1));
        let c = pl.prizes.pop().unwrap();
        pl.hand.push(c);
        // [Final B] a Prize the opponent looked at (LookPrize): they know it is in this hand now
        let ob = &mut self.p[1 - q];
        let seen = ob.pz_seen & (1 << (k - 1)) != 0 && ob.pz_c[k - 1] == c;
        ob.pz_seen &= !(1u8 << (k - 1));
        if up || seen {
            self.reveal_in_hand(q, c);
        }
        true
    }

    /// A random index into player q's hand (F33: "choose a random card"), None if it is empty.
    fn random_hand_card(&mut self, q: usize) -> Option<usize> {
        let h = self.p[q].hand.len();
        (h > 0).then(|| self.rng.below(h as u32) as usize)
    }

    /// Card c of player q is shown to both players (F29): it counts toward `seen` (`known_hand` / public zones
    /// cover cards that stay visible).
    fn mark_public(&mut self, q: usize, c: u16) {
        if !self.track_info {
            return;
        }
        let mut k = 1u8;
        self.public_cards(q, false, &mut |x| k += (x == c) as u8);
        let pl = &mut self.p[q];
        k += pl.known_hand.as_slice().iter().filter(|&&x| x == c).count() as u8;
        match pl.seen_c[..pl.n_seen as usize].iter().position(|&x| x == c) {
            Some(j) => pl.seen_n[j] = pl.seen_n[j].max(k),
            None => {
                if (pl.n_seen as usize) < MAX_SEEN {
                    pl.seen_c[pl.n_seen as usize] = c;
                    pl.seen_n[pl.n_seen as usize] = k;
                    pl.n_seen += 1;
                }
            }
        }
    }

    /// Knock Out q's slot s by an effect (F39): not damage, so no survival effects; `process_kos` gives the Prizes.
    fn ko_slot(&mut self, pool: &Pool, q: usize, s: usize) {
        if s < self.p[q].n as usize {
            let hp = self.hp(pool, q, s);
            let sl = &mut self.p[q].slots[s];
            sl.damage = sl.damage.max(hp).max(10);
        }
    }

    /// May the KnockOut effect at `er` (player p's) Knock Out player t's slot s? `me` = the effect's own Pokémon.
    fn ko_ok(&self, pool: &Pool, e: &Effect, er: EffRef, p: usize, t: usize, s: usize, me: usize) -> bool {
        let Effect::KnockOut { side, filter, bench_only, except_self, .. } = *e else { return false };
        let pl = &self.p[t];
        s < pl.n as usize
            && !(s == 0 && pl.need_active)
            && !(bench_only && s == 0)
            && !(except_self && t == p && s == me)
            && match side {
                Sides::Own => t == p,
                Sides::Opp => t != p,
                Sides::Both => true,
            }
            && !self.is_ko(pool, t, s)
            && self.pmatch_r(pool, filter, t, s)
            && self.fx_ok(pool, Game::fx_kind(pool, er), p, t, s)
    }

    /// Remaining HP of q's slot s.
    #[inline]
    fn hp_left(&self, pool: &Pool, q: usize, s: usize) -> u16 {
        self.hp(pool, q, s).saturating_sub(self.p[q].slots[s].damage)
    }

    /// `LeastHp`: the least remaining HP among the Pokémon the KnockOut effect may Knock Out.
    fn ko_least_hp(&self, pool: &Pool, e: &Effect, er: EffRef, p: usize, me: usize) -> u16 {
        let mut m = u16::MAX;
        for t in 0..2 {
            for s in 0..self.p[t].n as usize {
                if self.ko_ok(pool, e, er, p, t, s, me) {
                    m = m.min(self.hp_left(pool, t, s));
                }
            }
        }
        m
    }

    /// Prizes for Knocking Out q's slot i (`by_attack`: right after an attack; F07 / F40): printed (+ex / Mega),
    /// the attack's extra Prizes, Tool / Energy reductions, then the Prize modifiers in play (`prize_mods`).
    /// Read while every KO'd Pokémon is still in play.
    fn ko_prizes(&mut self, pool: &Pool, q: usize, i: usize, by_attack: bool) -> u8 {
        let cur = self.cur as usize;
        let sl = self.p[q].slots[i];
        let mut pz = pool.card(sl.top()).prizes as i32;
        let atk_ko = by_attack && q != cur && sl.atk_hit_turn == self.turn;
        if atk_ko {
            pz += self.atk_extra_prize as i32;
            let was_active = i == 0 && !self.p[q].need_active;
            let bonus = self.p[cur].prize_bonus;
            if bonus > 0 && was_active {
                if let Some(Effect::TurnPrizeBonus { attacker, .. }) = Game::eff_at(pool, self.p[cur].prize_bonus_ref) {
                    if self.atk.attacker != NONE && self.pmatch_attacker(pool, &attacker, cur, self.atk.attacker) {
                        pz += bonus as i32;
                    }
                }
            }
            // [FINAL C] each working Tool (Multi Adapter)
            for tool in self.tools_on(pool, q, &sl) {
                if tool == NONE || self.tools_off(pool) {
                    continue;
                }
                if let Some(r) = &pool.card(tool).prize_reduce {
                    if r.holder.as_ref().map_or(true, |f| self.pmatch(pool, f, q, i)) {
                        pz -= r.n as i32;
                    }
                }
            }
            for &c in &sl.energy[..sl.n_energy as usize] {
                if let Some(r) = &pool.card(c).prize_reduce {
                    if r.once_per_game {
                        if self.p[q].legacy_used {
                            continue;
                        }
                        self.p[q].legacy_used = true;
                    }
                    pz -= r.n as i32;
                }
            }
        }
        // ---- FINAL A ---- DefenderKoPrizeNext (Ribombee): the marked Defending Pokémon KO'd during the
        // taker's next turn (by anything), still the Active since the attack
        if pool.feat.def_ko_prize {
            let tk = &self.p[1 - q];
            let k = (self.turn / 2 & 1) as usize;
            if tk.dkp_n[k] > 0 && tk.dkp_turn[k] == self.turn && cur == 1 - q && i == 0 && !self.p[q].need_active && sl.uid == tk.dkp_uid[k] && sl.dly_turn != 0 && sl.dly_turn + 2 >= tk.dkp_turn[k] {
                pz += tk.dkp_n[k] as i32;
            }
        }
        if pool.feat.prize_mod {
            pz = self.prize_mods(pool, q, i, by_attack, atk_ko, pz);
        }
        pz.max(0) as u8
    }

    /// F40: `PassivePrize` of the KO'd Pokémon's owner (side Me) and of the taker (side Opp), then the Stadium's
    /// `StadiumPrize`; a `set` wins. `no_stack` abilities apply once per name (one coin for Wonder Kiss).
    fn prize_mods(&mut self, pool: &Pool, q: usize, i: usize, by_attack: bool, atk_ko: bool, mut pz: i32) -> i32 {
        let cur = self.cur as usize;
        let was_active = i == 0 && !self.p[q].need_active;
        let attacker = if by_attack { self.atk.attacker } else { NONE };
        let mut set: Option<u8> = None;
        let mut used = [Name32::default(); 8];
        let mut n_used = 0;
        for (r, want) in [(q, Side::Me), (1 - q, Side::Opp)] {
            for t in 0..self.p[r].n as usize {
                let Some(ab) = self.passive_on(pool, r, t) else { continue };
                for e in &ab.effects {
                    let Effect::PassivePrize { delta, set: st, side, ko, by, by_attack: ba, self_only, by_self, wh, coin } = *e else { continue };
                    let ok = side == want
                        && !(self_only && !(r == q && t == i))
                        && !(ba && !atk_ko)
                        && (by.is_none() || (attacker != NONE && self.pmatch_attacker_r(pool, by, cur, attacker)))
                        && !(by_self && !(atk_ko && r == cur && self.p[r].slots[t].uid == self.atk.uid))
                        && match wh {
                            Where::Any => true,
                            Where::Active => was_active,
                            Where::Bench => !was_active,
                        }
                        && self.pmatch_r(pool, ko, q, i);
                    if !ok {
                        continue;
                    }
                    if ab.no_stack {
                        let nm = Name32::new(&ab.name);
                        if used[..n_used].contains(&nm) {
                            continue;
                        }
                        if n_used < used.len() {
                            used[n_used] = nm;
                            n_used += 1;
                        }
                    }
                    if coin && !self.rng.coin() {
                        continue;
                    }
                    match st {
                        Some(v) => set = Some(set.map_or(v, |x| x.min(v))),
                        None => pz += delta as i32,
                    }
                }
            }
        }
        for e in self.stadium_effects(pool) {
            if let Effect::StadiumPrize { delta, ko, by, by_attack: ba } = *e {
                if !(ba && !atk_ko) && (by.is_none() || (attacker != NONE && self.pmatch_attacker_r(pool, by, cur, attacker))) && self.pmatch_r(pool, ko, q, i) {
                    pz += delta as i32;
                }
            }
        }
        set.map_or(pz, |v| v as i32)
    }

    /// F39 `PassiveKoTo`: where q's KO'd slot i goes (by its owner's passives): (its Pokémon cards' zone,
    /// attached cards matching the filter → zone). None = the discard pile.
    fn ko_dest(&self, pool: &Pool, q: usize, i: usize, atk_ko: bool) -> (Option<EDest>, Option<(FRef, EDest)>) {
        let mut out = (None, None);
        let blocked = self.no_return(pool, q);
        for t in 0..self.p[q].n as usize {
            let Some(ab) = self.passive_on(pool, q, t) else { continue };
            for e in &ab.effects {
                if let Effect::PassiveKoTo { dest, by_attack, cards, ko, optional } = *e {
                    let applies = if ko.is_none() { t == i } else { self.pmatch_r(pool, ko, q, i) };
                    // [FINAL C] a "you may" one is `ko_dest_opt`
                    if optional || !applies || (by_attack && !atk_ko) || (dest == EDest::Hand && blocked) {
                        continue;
                    }
                    if cards.is_none() {
                        out.0 = Some(dest);
                    } else {
                        out.1 = Some((cards, dest));
                    }
                }
            }
        }
        out
    }

    // ---- FINAL C ----
    /// Multi Adapter: a Pokémon with 2 Tools that may no longer have 2 loses one, its owner's choice
    /// (`Purpose::ToolExcess`, PickOpt 0 / 1 = discard `tool` / `tool2`; two copies of the same card: no
    /// choice). `promote`: called from `next_promote` (it continues there). Returns true if a choice opened.
    fn check_tools(&mut self, pool: &Pool, promote: bool) -> bool {
        let c = self.cur as usize;
        for q in [c, 1 - c] {
            for s in 0..self.p[q].n as usize {
                let sl = self.p[q].slots[s];
                if sl.tool2 == NONE || self.tool2_works(pool, q, &sl) {
                    continue;
                }
                if sl.tool2 == sl.tool {
                    self.p[q].slots[s].tool2 = NONE;
                    self.p[q].discard.push(sl.tool2);
                    continue;
                }
                self.choice = Choice { kind: ChoiceKind::PickOpt, purpose: Purpose::ToolExcess, who: q as u8, ctx_slot: s as u8, aux: promote as u8, n_opts: 2, ..Choice::EMPTY };
                self.phase = Phase::Choose(q as u8);
                return true;
            }
        }
        false
    }

    /// [FINAL C] The answer to `Purpose::ToolExcess`.
    fn tool_excess_answer(&mut self, pool: &Pool, k: u8) {
        let (q, s) = (self.choice.who as usize, self.choice.ctx_slot as usize);
        if s < self.p[q].n as usize {
            let sl = self.p[q].slots[s];
            let t = if k == 1 { sl.tool2 } else { sl.tool };
            if self.p[q].slots[s].remove_tool(t) {
                self.p[q].discard.push(t);
            }
        }
        let promote = self.choice.aux == 1;
        self.phase = Phase::Main;
        if promote {
            self.next_promote(pool);
        } else {
            self.check_tools(pool, false);
        }
    }

    /// A "you may" `PassiveKoTo{cards, dest: Hand, optional}` (Huntail Diver's Catch) of q's for its KO'd slot i:
    /// the filter of the attached cards that may go to the hand instead of the discard pile (NONE = none).
    fn ko_dest_opt(&self, pool: &Pool, q: usize, i: usize, atk_ko: bool) -> FRef {
        if self.no_return(pool, q) {
            return FRef::NONE;
        }
        for t in 0..self.p[q].n as usize {
            let Some(ab) = self.passive_on(pool, q, t) else { continue };
            for e in &ab.effects {
                if let Effect::PassiveKoTo { by_attack, cards, ko, optional: true, .. } = *e {
                    let applies = if ko.is_none() { t == i } else { self.pmatch_r(pool, ko, q, i) };
                    if applies && (!by_attack || atk_ko) {
                        return cards;
                    }
                }
            }
        }
        FRef::NONE
    }

    /// [FINAL C] Huntail's "you may" (`Game.koto`, first group): Yes = those cards go from the discard pile to
    /// the owner's hand.
    fn koto_answer(&mut self, pool: &Pool, yes: bool) {
        let q = self.koto_p as usize;
        let end = self.koto_end[0] as usize;
        if yes {
            for j in 0..end {
                let c = self.koto[j];
                let pl = &mut self.p[q];
                if let Some(i) = pl.discard.as_slice().iter().rposition(|&x| x == c) {
                    let n = pl.discard.len();
                    pl.discard.c.copy_within(i + 1..n, i);
                    pl.discard.len -= 1;
                    pl.hand.push(c);
                    self.reveal_in_hand(q, c);
                }
            }
        }
        // drop the group
        let ng = self.koto_ng as usize;
        let total = self.koto_end[ng - 1] as usize;
        self.koto.copy_within(end..total, 0);
        for g in 1..ng {
            self.koto_end[g - 1] = self.koto_end[g] - end as u8;
        }
        self.koto_ng -= 1;
        self.phase = Phase::Main;
        self.next_promote(pool);
    }

    /// The Energy and Tool attached to q's slot s go to the discard pile (F39 `discard_attached`).
    fn discard_attached(&mut self, pool: &Pool, q: usize, s: usize) {
        if s >= self.p[q].n as usize {
            return;
        }
        while self.p[q].slots[s].n_energy > 0 {
            let k = self.p[q].slots[s].n_energy as usize - 1;
            let c = self.remove_energy(pool, q, s, k);
            self.p[q].discard.push(c);
        }
        // [FINAL C] both Tools
        for t in self.p[q].slots[s].tools() {
            if t != NONE {
                self.p[q].discard.push(t);
            }
        }
        self.p[q].slots[s].tool = NONE;
        self.p[q].slots[s].tool2 = NONE;
    }

    /// F39 `SelfToDeck{top}`: q's slot s and its attached cards go on top of the deck, the Pokémon card on top
    /// (its owner knows them).
    fn self_to_top(&mut self, q: usize, s: usize) {
        let pl = &mut self.p[q];
        if s >= pl.n as usize {
            return;
        }
        let sl = pl.slots[s];
        let mut k = 0u8;
        if sl.tool != NONE {
            pl.deck.push(sl.tool);
            k += 1;
        }
        // [FINAL C]
        if sl.tool2 != NONE {
            pl.deck.push(sl.tool2);
            k += 1;
        }
        for &c in &sl.energy[..sl.n_energy as usize] {
            pl.deck.push(c);
            k += 1;
        }
        for &c in &sl.stack[..sl.depth as usize] {
            pl.deck.push(c);
            k += 1;
        }
        pl.known_top = (pl.known_top + k).min(pl.deck.len);
        pl.known_bottom = pl.known_bottom.min(pl.deck.len - pl.known_top);
        let n = pl.n as usize;
        for i in s..n - 1 {
            pl.slots[i] = pl.slots[i + 1];
        }
        pl.n -= 1;
        if s == 0 && !pl.need_active {
            pl.need_active = true;
            pl.status = 0;
        }
    }

    /// F49: a random face-down Prize of q turns face up (for the rest of the game). Its index, None if none is left.
    fn prize_face_up(&mut self, q: usize) -> Option<usize> {
        let pl = &self.p[q];
        let down = Game::mask64(pl.prizes.len()) as u8 & !pl.prize_up;
        if down == 0 {
            return None;
        }
        let k = self.rng.below(down.count_ones()) as usize;
        let j = (0..8).filter(|&i| down & (1 << i) != 0).nth(k)?;
        self.p[q].prize_up |= 1 << j;
        Some(j)
    }

    /// F40: after Prizes were taken by an effect, a player with none left wins (both: a draw).
    fn prize_win_check(&mut self, took: [bool; 2]) {
        let w0 = took[0] && self.p[0].prizes.is_empty();
        let w1 = took[1] && self.p[1].prizes.is_empty();
        if w0 || w1 {
            self.winner = match (w0, w1) {
                (true, true) => DRAW,
                (true, false) => 0,
                _ => 1,
            };
            self.phase = Phase::Over;
        }
    }

    /// Total cards owned by player q across all zones (must always be the deck size).
    pub fn card_count(&self, q: usize) -> usize {
        let pl = &self.p[q];
        let mut n = pl.deck.len() + pl.hand.len() + pl.discard.len() + pl.prizes.len();
        for s in pl.in_play() {
            n += s.depth as usize + s.n_energy as usize + s.n_tools(); // [FINAL C] both Tools
        }
        if self.stadium != NONE && self.stadium_owner as usize == q {
            n += 1;
        }
        if self.in_flight != NONE && self.cur as usize == q {
            n += 1;
        }
        if matches!(self.phase, Phase::Choose(_)) && self.choice.who as usize == q {
            n += (self.choice.pending != NONE) as usize + self.n_hold as usize;
        }
        n
    }

    pub fn describe(&self, pool: &Pool, a: Action) -> String {
        let p = self.actor();
        let pl = &self.p[p];
        let hand = |h: u8| pool.card(pl.hand.c[h as usize]).name.clone();
        let slot = |q: usize, s: u8| {
            let sl = &self.p[q].slots[s as usize];
            if sl.depth == 0 {
                "?".to_string()
            } else {
                pool.card(sl.top()).name.clone()
            }
        };
        match a {
            Action::SetupActive(h) => format!("sets {} active", hand(h)),
            Action::SetupBench(h) => format!("benches {}", hand(h)),
            Action::SetupDone => "finishes setup".into(),
            Action::PlayBasic(h) => format!("plays {} to bench", hand(h)),
            Action::Evolve(h, s) => format!("evolves {} into {}", slot(p, s), hand(h)),
            Action::Attach(h, s) => format!("attaches {} to {}", hand(h), slot(p, s)),
            Action::Trainer(h, tm) => {
                let d = pool.card(pl.hand.c[h as usize]);
                let (t, m) = (tm & 31, (tm >> 5) as usize);
                let (target, name) = if d.modes.is_empty() { (d.target, d.name.clone()) } else { (d.mode_targets[m.min(d.modes.len() - 1)], format!("{} (mode {})", d.name, m + 1)) };
                match target {
                    Target::None => format!("plays {name}"),
                    Target::OppBench | Target::OppWithEnergy | Target::OppToolOrSpecial => format!("plays {name} on {}", slot(1 - p, t)),
                    _ => format!("plays {name} on {}", slot(p, t)),
                }
            }
            Action::Ability(s) => format!(
                "uses {}'s ability {}",
                slot(p, s),
                pool.card(pl.slots[s as usize].top()).ability.as_ref().map(|a| a.name.as_str()).unwrap_or("?")
            ),
            Action::HandAbility(h) => format!("uses the ability of {} in hand", hand(h)),
            Action::Retreat(b) => format!("retreats {} for {}", slot(p, 0), slot(p, b)),
            Action::Attack(i) => format!(
                "{} attacks with {} -> {}",
                slot(p, 0),
                // a copied / Tool / previous-Stage attack is coded (ATK_BENCH, ATK_TOOL, ATK_PREV)
                {
                    let (c, k) = self.attack_of(i);
                    if c == NONE { "?" } else { pool.card(c).attacks.get(k).map_or("?", |a| a.name.as_str()) }
                },
                slot(1 - p, 0)
            ),
            Action::EndTurn => "ends turn".into(),
            Action::Promote(i) => format!("promotes {}", slot(p, i)),
            Action::Pick(c) => match (self.choice.kind, self.choice.purpose, self.choice.dest) {
                (ChoiceKind::PickEnergy, Purpose::RetreatPay, _) => format!("pays {}", pool.card(c).name),
                (ChoiceKind::PickEnergy, _, _) => format!("picks attached {}", pool.card(c).name),
                (_, Purpose::TrainerCost, _) | (_, _, Dst::Discard) => format!("discards {}", pool.card(c).name),
                _ => format!("takes {}", pool.card(c).name),
            },
            Action::StopPick => "stops picking".into(),
            Action::StadiumAct => format!("uses {}", if self.stadium == NONE { "?" } else { &pool.card(self.stadium).name }),
            Action::DiscardFossil(s) => format!("discards {} from play", slot(p, s)),
            Action::PickSlot(code) => {
                let side = (code >> 4) as usize;
                let q = if side == 0 { p } else { 1 - p };
                format!("picks {}{}", if side == 0 { "own " } else { "opponent's " }, slot(q, code & 15))
            }
            Action::PickOpt(k) => match self.choice.kind {
                ChoiceKind::YesNo => (if k == 1 { "yes" } else { "no" }).into(),
                ChoiceKind::PickAmount => format!("picks {}", self.choice.lo + k),
                _ => format!("picks option {k}"),
            },
        }
    }
}

// ======================================================================== FINAL B: hidden information, reveals
// ---- FINAL B ----
impl Game {
    /// obs looks at the top n cards of the opponent's deck (PeekOppTop, a reorder): obs knows them in order,
    /// joined with what obs already knew right below them (at most MAX_PEEK positions, the top ones).
    fn peek_set(&mut self, obs: usize, n: usize) {
        let o = 1 - obs;
        let len = self.p[o].deck.len();
        let n = n.min(len);
        if n == 0 {
            return;
        }
        let mut lo = len - n;
        let ob = &self.p[obs];
        let old_lo = ob.peek_lo as usize;
        let old_ok = ob.peek_n != 0 && (0..ob.peek_n as usize).all(|i| old_lo + i >= len || self.p[o].deck.c[old_lo + i] == ob.peek_c[i]);
        if old_ok && old_lo < lo && old_lo + ob.peek_n as usize >= lo {
            lo = old_lo;
        }
        lo = lo.max(len.saturating_sub(MAX_PEEK));
        let k = len - lo;
        let mut ids = [0u16; MAX_PEEK];
        ids[..k].copy_from_slice(&self.p[o].deck.c[lo..len]);
        let ob = &mut self.p[obs];
        ob.peek_lo = lo as u8;
        ob.peek_n = k as u8;
        ob.peek_c = ids;
        // F29: the opponent's cards obs has seen
        for &c in &ids[k.saturating_sub(n)..k] {
            self.mark_public(o, c);
        }
    }

    /// Player q is about to draw: if the opponent knows the top card, it is known in q's hand afterwards.
    fn peek_drawn(&mut self, q: usize) {
        let len = self.p[q].deck.len();
        let ob = &self.p[1 - q];
        let (lo, n) = (ob.peek_lo as usize, ob.peek_n as usize);
        if len > 0 && lo + n == len && self.p[q].deck.c[len - 1] == ob.peek_c[n - 1] {
            let c = ob.peek_c[n - 1];
            self.p[1 - q].peek_n -= 1;
            self.reveal_in_hand(q, c);
        } else if lo + n > len.saturating_sub(1) {
            self.p[1 - q].peek_n = (len.saturating_sub(1)).saturating_sub(lo).min(n) as u8;
        }
    }

    /// The current pick is an `Attach` from the opponent's zone: the cards go to the zone owner's Pokémon
    /// (`choice.who`), chosen by their opponent.
    #[inline]
    fn attach_from_opp(&self, pool: &Pool) -> bool {
        matches!(Game::eff_at(pool, self.choice.eff), Some(Effect::Attach { from: Src::OppDiscard | Src::OppDeck | Src::OppTop, .. }))
    }

    /// k cards went under q's deck: the positions the opponent knows move up.
    #[inline]
    fn peek_under(&mut self, q: usize, k: usize) {
        let pk = &mut self.p[1 - q];
        if pk.peek_n != 0 {
            let lo = pk.peek_lo as usize + k;
            if lo > u8::MAX as usize {
                pk.peek_n = 0;
            } else {
                pk.peek_lo = lo as u8;
            }
        }
    }

    /// Bit k: the opponent's Prize k is face down and p hasn't seen it (LookPrize options, in order).
    fn look_prize_options(&self, p: usize) -> u8 {
        let o = 1 - p;
        let pl = &self.p[o];
        let ob = &self.p[p];
        let mut m = 0u8;
        for k in 0..pl.prizes.len() {
            let seen = ob.pz_seen & (1 << k) != 0 && ob.pz_c[k] == pl.prizes.c[k];
            if pl.prize_up & (1 << k) == 0 && !seen {
                m |= 1 << k;
            }
        }
        m
    }

    /// Bug Out: reveal my bottom n cards; X = those matching `count`; those matching `keep` are shuffled back
    /// into my deck (a shuffle only if there is one), the others go to the discard pile.
    fn reveal_bottom(&mut self, pool: &Pool, p: usize, n: usize, count: FRef, keep: FRef) {
        let k = n.min(self.p[p].deck.len());
        let mut cards = [NONE; 60];
        cards[..k].copy_from_slice(&self.p[p].deck.c[..k]);
        {
            let pl = &mut self.p[p];
            let d = pl.deck.len();
            pl.deck.c.copy_within(k..d, 0);
            pl.deck.len -= k as u8;
        }
        self.deck_changed(p, 0, true);
        let pk = &mut self.p[1 - p];
        if pk.peek_n != 0 {
            if pk.peek_lo as usize >= k {
                pk.peek_lo -= k as u8;
            } else {
                pk.peek_n = 0;
            }
        }
        let (mut x, mut kept) = (0u8, 0usize);
        for &c in &cards[..k] {
            if self.cmatch_r(pool, count, c) {
                x += 1;
            }
            if self.cmatch_r(pool, keep, c) {
                self.p[p].deck.push(c);
                self.mark_public(p, c);
                kept += 1;
            } else {
                self.p[p].discard.push(c);
            }
        }
        if kept > 0 {
            self.shuffle_deck(p);
        }
        self.x = x;
    }
}
