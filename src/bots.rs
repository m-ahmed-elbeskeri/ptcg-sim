//! Agents. All of them only use information their seat can see: anything that
//! looks ahead does so on `determinize`d copies of the game.
//!
//! - `RandomAgent`    uniform random legal move
//! - `HeuristicAgent` hand-written priorities (also the rollout policy) — very fast
//! - `GreedyAgent`    tries every legal move, finishes the turn with the heuristic,
//!                    scores the position; picks the best (one-step policy improvement)
//! - `MctsAgent`      determinized Monte Carlo search (UCB1 over root moves,
//!                    heuristic rollouts, eval cut-off)

use crate::cards::*;
use crate::engine::{energy_units, is_attack_list, max_hp, missing, missing_flex, slot_missing};
use crate::oppmodel::{DeckModel, Posterior};
use crate::rng::Rng;
use crate::state::*;
use std::sync::Arc;

/// [R5 P1, F57a] every agent is `Send` (bindings move agents to worker threads).
pub trait Agent: Send {
    fn act(&mut self, pool: &Pool, g: &Game, legal: &[Action]) -> Action;
    /// The agent reads the F29 public-information fields (`play_game` turns on `Game.track_info`).
    fn wants_info(&self) -> bool {
        false
    }
}

/// Hidden-information worlds for a searching agent: opponent-list prediction (F29) when a model is
/// given, else the oracle `determinize` (the opponent's true remaining cards re-dealt).
pub struct Worlds {
    pub model: Option<Arc<DeckModel>>,
    post: Option<Posterior>,
}
impl Worlds {
    pub fn new(model: Option<Arc<DeckModel>>) -> Worlds {
        Worlds { model, post: None }
    }
    /// Once per decision.
    pub fn prepare(&mut self, g: &Game, me: usize) {
        self.post = self.model.as_ref().map(|m| m.posterior(g, 1 - me));
    }
    pub fn sample(&self, pool: &Pool, g: &Game, me: usize, seed: u64) -> Game {
        match (&self.model, &self.post) {
            (Some(m), Some(p)) => g.determinize_with(pool, me, seed, p, m),
            _ => g.determinize(me, seed),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AgentKind {
    Random,
    Heuristic,
    Greedy(u32),
    Mcts(u32),
}

impl AgentKind {
    pub fn parse(s: &str) -> Result<AgentKind, String> {
        let (name, n) = match s.split_once(':') {
            Some((a, b)) => (a, Some(b.parse::<u32>().map_err(|e| format!("{s}: {e}"))?)),
            None => (s, None),
        };
        Ok(match name {
            "random" => AgentKind::Random,
            "heuristic" | "h" => AgentKind::Heuristic,
            "greedy" | "g" => AgentKind::Greedy(n.unwrap_or(2)),
            "mcts" | "m" => AgentKind::Mcts(n.unwrap_or(300)),
            _ => return Err(format!("unknown agent {s} (random|heuristic|greedy[:worlds]|mcts[:iters])")),
        })
    }
    pub fn make(&self, seed: u64) -> Box<dyn Agent> {
        self.make_with(seed, None)
    }
    /// [R5 P1, F57a] `make_with` as an explicitly `Send` box (every `Agent` is `Send`).
    pub fn make_send(&self, seed: u64, model: Option<Arc<DeckModel>>) -> Box<dyn Agent + Send> {
        self.make_with(seed, model)
    }
    /// `model`: opponent-decklist prediction for the searching agents (F29); None = oracle determinize.
    pub fn make_with(&self, seed: u64, model: Option<Arc<DeckModel>>) -> Box<dyn Agent> {
        match *self {
            AgentKind::Random => Box::new(RandomAgent { rng: Rng::new(seed) }),
            AgentKind::Heuristic => Box::new(HeuristicAgent { rng: Rng::new(seed), eps: 0.0 }),
            AgentKind::Greedy(w) => Box::new(GreedyAgent { rng: Rng::new(seed), worlds: w.max(1), model: Worlds::new(model) }),
            AgentKind::Mcts(it) => Box::new(MctsAgent { rng: Rng::new(seed), iters: it.max(1), c: 0.7, depth: 12, model: Worlds::new(model) }),
        }
    }
}

pub struct RandomAgent {
    pub rng: Rng,
}
impl Agent for RandomAgent {
    fn act(&mut self, _: &Pool, _: &Game, legal: &[Action]) -> Action {
        legal[self.rng.below(legal.len() as u32) as usize]
    }
}

// ------------------------------------------------------------------ heuristic

fn best_attack_damage(pool: &Pool, g: &Game, p: usize, s: usize, payable_only: bool) -> f32 {
    // ---- R5 P2 ----
    let sl = &g.p[p].slots[s];
    let d = pool.card(sl.top());
    let o = &g.p[1 - p];
    let def = if o.n > 0 && !o.need_active { Some(pool.card(o.slots[0].top())) } else { None };
    let mut best = 0.0f32;
    for (i, atk) in d.attacks.iter().enumerate() {
        if payable_only && (g.attack_missing(pool, p, s, i) > 0 || (sl.atk_lock_turn == g.turn && sl.atk_lock & (1 << i.min(7)) != 0)) {
            continue;
        }
        let mut dmg = atk.damage as f32;
        for e in &atk.effects {
            match *e {
                Effect::CoinDamage { flips, per } => dmg += flips as f32 * per as f32 * 0.5,
                Effect::CoinOrFail => dmg *= 0.5,
                Effect::PerEnergy { per, .. } => dmg += (per as u32 * sl.etotal as u32) as f32,
                Effect::PerOppEnergy { per } if o.n > 0 => dmg += (per as u32 * o.slots[0].etotal as u32) as f32,
                Effect::PerBench { per } => dmg += (per as u32 * (g.p[p].n as u32 - 1)) as f32,
                Effect::BonusIfDamaged { amount } if o.n > 0 && o.slots[0].damage > 0 => dmg += amount as f32,
                _ => {}
            }
        }
        if let Some(dd) = def {
            if dmg > 0.0 {
                if g.weakness_of(pool, 1 - p, 0) == Some(d.ptype) {
                    dmg *= 2.0;
                }
                if dd.resistance == Some(d.ptype) {
                    dmg -= 30.0;
                }
            }
        }
        best = best.max(dmg);
    }
    best
}

/// Value of p's Active using attack i of `card` (its own, a Benched Pokémon's via Memory Helix, or a copied
/// one; `depth` 1 = inside a copy). A copying attack is worth its best option.
pub fn attack_estimate(pool: &Pool, g: &Game, p: usize, card: u16, i: usize, depth: u8) -> f32 {
    // ---- R5 P1 ----
    // ---- R5 P2 ----
    let p2_extra = p2_attack_extra(pool, g, p, card, i);
    let sl = &g.p[p].slots[0];
    let d = pool.card(sl.top());
    let atk = &pool.card(card).attacks[i];
    let o = &g.p[1 - p];
    let dd = pool.card(o.slots[0].top());
    let mut dmg = atk.damage as f32;
    let mut extra = 0.0;
    for e in &atk.effects {
        match *e {
            Effect::CopyAttack { from, filter, .. } => {
                if depth > 0 {
                    return 0.0;
                }
                let mut buf = [NONE; MAX_COPY_SRC];
                let k = g.copy_cards(pool, p, from, filter, &mut buf);
                if k == 0 {
                    // milled / revealed cards: unknown in advance
                    extra += if matches!(from, CopyFrom::MillTop | CopyFrom::OppTop) { 40.0 } else { 0.0 };
                    continue;
                }
                let mut best = 0.0f32;
                for &c in &buf[..k] {
                    for j in 0..pool.card(c).attacks.len() {
                        if !pool.card(c).attacks[j].effects.iter().any(|x| matches!(x, Effect::CopyAttack { .. })) {
                            best = best.max(attack_estimate(pool, g, p, c, j, 1));
                        }
                    }
                }
                return best;
            }
            Effect::CoinDamage { flips, per } => dmg += flips as f32 * per as f32 * 0.5,
            Effect::CoinOrFail => dmg *= 0.5,
            Effect::PerEnergy { per, .. } => dmg += (per as u32 * sl.etotal as u32) as f32,
            Effect::PerOppEnergy { per } => dmg += (per as u32 * o.slots[0].etotal as u32) as f32,
            Effect::PerBench { per } => dmg += (per as u32 * (g.p[p].n as u32 - 1)) as f32,
            Effect::BonusIfDamaged { amount } if o.slots[0].damage > 0 => dmg += amount as f32,
            Effect::Status { .. } => extra += 15.0,
            Effect::CoinStatus { .. } => extra += 7.0,
            Effect::Snipe { amount, .. } => extra += amount as f32 * 0.8,
            Effect::DamageMulti { targets, amount, .. } => extra += (targets as f32 - 1.0).max(0.0) * amount as f32 * 0.8 + amount as f32,
            Effect::MultiplyCounters { targets, factor } => extra += targets as f32 * factor as f32 * 10.0,
            Effect::ShuffleOppBench { targets, .. } => extra += targets as f32 * 40.0,
            Effect::MoveCountersChoose { all: true, .. } => extra += 30.0,
            Effect::Shield { .. } | Effect::RetaliateNext { .. } => extra += 12.0,
            Effect::DefenderCostUp { .. } => extra += 10.0,
            Effect::SpreadBench { amount, .. } => extra += amount as f32 * (o.n as f32 - 1.0) * 0.7,
            Effect::SelfDamage { amount } => extra -= amount as f32 * 0.5,
            Effect::DiscardSelfEnergy { n } => extra -= n as f32 * 12.0,
            Effect::DiscardOppEnergy { n } => extra += n as f32 * 15.0,
            Effect::HealSelf { amount, .. } => extra += amount.min(sl.damage) as f32 * 0.6,
            Effect::AccelFromDeck { n, .. } | Effect::AccelFromDiscard { n, .. } => extra += n as f32 * 15.0,
            Effect::Draw { n } => extra += n as f32 * 6.0,
            Effect::BonusIfOppEx { amount } if dd.ex => dmg += amount as f32,
            Effect::PerBenchBoth { per } => dmg += per as f32 * (g.p[p].n as f32 + o.n as f32 - 2.0),
            Effect::PerEnergyBoth { per } => dmg += per as f32 * (sl.etotal as f32 + o.slots[0].etotal as f32),
            Effect::CoinUntilTails { per } => dmg += per as f32,
            Effect::PerOppEx { per } => dmg += per as f32 * o.in_play().iter().filter(|s| pool.card(s.top()).ex).count() as f32,
            Effect::PerOppPrizesTaken { per } => dmg += per as f32 * (6.0 - o.prizes.len() as f32),
            Effect::PerMyBasic { per } => dmg += per as f32 * g.p[p].in_play().iter().filter(|s| pool.card(s.top()).stage == 0).count() as f32,
            Effect::DamageAny { amount, .. } => dmg += amount as f32,
            Effect::CountersPerHand { per } => extra += per as f32 * 10.0 * g.p[p].hand.len() as f32,
            Effect::DistributeCounters { n, .. } | Effect::PlaceCounters { n, .. } => extra += n as f32 * 9.0,
            Effect::OppItemLock => extra += 25.0,
            Effect::OppNoRetreat => extra += 8.0,
            Effect::SelfToHand { .. } => extra -= 10.0,
            // "for each card discarded": as if the most is discarded
            Effect::PerX { per } => dmg += per as f32 * max_x(pool, g, p, &atk.effects) as f32,
            Effect::Attach { n, .. } => extra += n.max(1) as f32 * 15.0,
            Effect::LockDefenderAttack | Effect::OppEvolveLock => extra += 10.0,
            _ => {}
        }
    }
    if dmg > 0.0 {
        if g.weakness_of(pool, 1 - p, 0) == Some(d.ptype) {
            dmg *= 2.0;
        }
        if dd.resistance == Some(d.ptype) {
            dmg -= 30.0;
        }
    }
    if g.dmg_shielded(pool, 1 - p, 0, sl.top()) {
        // the Defending Pokemon is shielded from this attacker (F19)
        dmg = 0.0;
    }
    let remaining = max_hp(pool, &o.slots[0]) as f32 - o.slots[0].damage as f32;
    let ko = if dmg >= remaining { 200.0 * dd.prizes as f32 } else { 0.0 };
    dmg.max(0.0).min(remaining.max(0.0)) + ko + extra + p2_extra
}

/// [R5 P2] value of the damage-pipeline ops of attack i of `card` not covered by `attack_estimate`'s arms:
/// own-side damage (F34: minus the value of my damaged / Knocked Out Pokémon), DamageEach, counters on
/// several targets (F35), next-turn boosts and Weakness changes (F36).
fn p2_attack_extra(pool: &Pool, g: &Game, p: usize, card: u16, i: usize) -> f32 {
    let atk = &pool.card(card).attacks[i];
    let mut v = 0.0f32;
    let own_hit = |amount: u16, s: usize| -> f32 {
        let sl = &g.p[p].slots[s];
        let d = pool.card(sl.top());
        if s > 0 && d.has(tag::TERA) {
            return 0.0;
        }
        let left = g.hp(pool, p, s).saturating_sub(sl.damage);
        if amount >= left {
            -(150.0 * d.prizes as f32 + 40.0)
        } else {
            -(amount as f32) * 0.4
        }
    };
    for e in &atk.effects {
        match *e {
            Effect::SpreadBench { amount, both, side } => {
                let side = if both { Sides::Both } else { side };
                if side != Sides::Opp {
                    v += (1..g.p[p].n as usize).map(|s| own_hit(amount, s)).sum::<f32>();
                }
                if side == Sides::Own {
                    // the Opp arm above counted the opponent's Bench: not hit
                    v -= amount as f32 * (g.p[1 - p].n as f32 - 1.0) * 0.7;
                }
            }
            Effect::Snipe { amount, side: Sides::Own, .. } => {
                v -= amount as f32 * 0.8;
                v += (1..g.p[p].n as usize).map(|s| own_hit(amount, s)).fold(f32::MIN, f32::max).max(-(amount as f32) * 0.4).min(0.0);
            }
            Effect::DamageEach { amount, side, coin, .. } => {
                let a = amount as f32 * if coin { 0.5 } else { 1.0 };
                if side != Sides::Own {
                    v += a * 0.8 * g.p[1 - p].n as f32;
                }
                if side != Sides::Opp {
                    v += (0..g.p[p].n as usize).map(|s| own_hit(amount, s)).sum::<f32>() * if coin { 0.5 } else { 1.0 };
                }
            }
            Effect::PlaceCounters { n, targets, .. } if targets > 1 => v += (targets as f32 - 1.0) * n as f32 * 9.0,
            Effect::CountersToHp { hp, wh } => {
                let o = &g.p[1 - p];
                let r = match wh {
                    CtWhere::Active => 0..1.min(o.n as usize),
                    CtWhere::EachBench => 1..o.n as usize,
                };
                v += r.map(|s| (g.hp(pool, 1 - p, s).saturating_sub(o.slots[s].damage).saturating_sub(hp)) as f32 * 0.8).sum::<f32>();
            }
            Effect::BoostNext { amount, .. } => v += amount as f32 * 0.5,
            Effect::DefenderWeakness { .. } => v += 10.0,
            Effect::SelfVulnerableNext { amount } => v -= amount as f32 * 0.4,
            _ => {}
        }
    }
    v
}

/// [R5 P2] hints for the P2 decisions: an own-Bench snipe (my Benched Pokémon that loses least), the
/// re-flip YesNo (re-flip when the coins failed the attack or added nothing).
fn hint_choice_p2(pool: &Pool, g: &Game, legal: &[Action]) -> Option<Action> {
    let Phase::Choose(q) = g.phase else { return None };
    let q = q as usize;
    match (g.choice_effect(pool), g.choice.kind) {
        (Some(&Effect::Snipe { amount, side: Sides::Own, .. }), ChoiceKind::PickSlot) => (1..g.p[q].n as usize)
            .filter(|&s| legal.contains(&own_code(s)))
            .max_by_key(|&s| {
                let sl = &g.p[q].slots[s];
                let left = g.hp(pool, q, s).saturating_sub(sl.damage) as i32;
                let d = pool.card(sl.top());
                (if left > amount as i32 { 10_000 } else { 0 }) + left - d.prizes as i32 * 100 - sl.etotal as i32 * 20
            })
            .map(own_code),
        (Some(&Effect::StatusChoose { options }), ChoiceKind::PickOpt) => {
            // Paralysis if offered, else the first option
            let k = if options & PARA != 0 { (options & (PARA - 1)).count_ones() } else { 0 };
            Some(Action::PickOpt(k as u8))
        }
        (Some(Effect::ToolReflip { .. }), ChoiceKind::YesNo) => {
            // ---- FINAL A ---- F53 v2: the shown coins are in `atk.cb`; flip again when fewer than half are heads
            let n = g.atk.cb_n.min(64) as u32;
            let mask = if n >= 64 { u64::MAX } else { (1u64 << n) - 1 };
            let heads = (g.atk.cb & mask).count_ones();
            Some(Action::PickOpt((2 * heads < n) as u8))
        }
        _ => None,
    }
}

/// The largest X the X-producing effects of an attack can reach right now (PerX estimates).
fn max_x(pool: &Pool, g: &Game, p: usize, effs: &[Effect]) -> u32 {
    // ---- R5 P1 ----
    let pl = &g.p[p];
    let mut x = 0u32;
    for e in effs {
        match *e {
            Effect::DiscardEnergy { who, n, ref filter, all, .. } => {
                let t = if who.opp() { 1 - p } else { p };
                let k: u32 = (0..g.p[t].n as usize)
                    .filter(|&s| match who {
                        ESlot::Itself | ESlot::OwnActive | ESlot::OppActive => s == 0,
                        ESlot::OwnBench | ESlot::OppBench => s > 0,
                        _ => true,
                    })
                    .map(|s| {
                        let sl = &g.p[t].slots[s];
                        sl.energy[..sl.n_energy as usize].iter().filter(|&&c| filter.matches(pool.card(c))).count() as u32
                    })
                    .sum();
                x = if all { k } else { k.min(n as u32) };
            }
            Effect::DiscardFromHand { n, ref filter, .. } => x = (pl.hand.as_slice().iter().filter(|&&c| filter.matches(pool.card(c))).count() as u32).min(n as u32),
            // [R5 P1] counts are exact; coins by expectation (until tails: 1, k coins: k / 2)
            Effect::CountX { ref count } => x = g.count(pool, p, 0, count).clamp(0, 255) as u32,
            Effect::CoinCount { ref flips, until_tails, .. } => x = if until_tails { 1 } else { (g.count(pool, p, 0, flips).clamp(0, 255) as u32).div_ceil(2) },
            Effect::MillBoth { n, .. } => x = n as u32,
            _ => {}
        }
    }
    x
}

fn energy_helps(pool: &Pool, sl: &Slot, c: u16) -> (bool, u16) {
    let d = pool.card(sl.top());
    let e = pool.card(c);
    let mut best: Option<&AttackDef> = None;
    for a in &d.attacks {
        if best.map_or(true, |b| a.damage >= b.damage) {
            best = Some(a);
        }
    }
    // also consider the evolution line's needs crudely: any colored energy matching the pokemon type helps
    let Some(atk) = best else { return (false, 0) };
    let before = slot_missing(sl, &atk.cost);
    if e.attach_only.as_ref().map_or(false, |f| !f.matches(d)) {
        return (false, atk.damage);
    }
    // what the card provides on this holder (F21: conditional / flexible units; game-wide conditions ignored)
    let (pr, tot, any, flex) = energy_units(pool, sl.top(), c, sl.energy[..sl.n_energy as usize].iter().any(|&x| !pool.card(x).basic_energy));
    let mut ec = sl.ecount;
    for t in 0..N_TYPES {
        ec[t] += pr[t];
    }
    let (mut fm, mut fnn) = (sl.flex_m, sl.flex_n);
    if flex.1 > 0 {
        let k = if fm[0] == 0 || fm[0] == flex.0 { 0 } else { 1 };
        fm[k] = flex.0;
        fnn[k] += flex.1;
    }
    let after = missing_flex(&ec, sl.eany + any, sl.etotal + tot, &fm, &fnn, &atk.cost);
    (after < before || (before == 0 && pr[d.ptype as usize] > 0 && sl.etotal < 4), atk.damage)
}

/// Score a move with hand-written priorities. Higher = do it first. Attacks
/// score ~1-2 so that every useful set-up move happens before attacking.
/// Decisions with a hint score 100 for the hinted answer and 0 otherwise.
pub fn heuristic_score(pool: &Pool, g: &Game, a: Action) -> f32 {
    if let Phase::Choose(_) = g.phase {
        let mut l = ActList::new();
        g.legal(pool, &mut l);
        if let Some(h) = hint_choice(pool, g, l.as_slice()) {
            return if h == a { 100.0 } else { 0.0 };
        }
    }
    score_move(pool, g, a)
}

thread_local! {
    /// [R5 P3] `score_move` is scoring the move without its trigger penalty
    static P3_GUARD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// [R5 P3] What the opponent's event triggers (F43) cost the mover: damage counters that an Attach (Gnawing Curse,
/// Electrified Incisors), an Evolve (Darkest Impulse, at most 1) or a Retreat (Holes) would put on the Pokémon,
/// in score points (a KO costs 200); a Daydream lock that ends the turn costs 50.
pub fn trigger_penalty(pool: &Pool, g: &Game, a: Action) -> f32 {
    let p = g.actor();
    let o = 1 - p;
    let (t, s) = match a {
        Action::Attach(_, s) => (Trigger::OppAttachFromHand, s as usize),
        Action::Evolve(_, s) => (Trigger::OppEvolveFromHand, s as usize),
        Action::Retreat(_) => (Trigger::OppActiveToBench, 0),
        _ => return 0.0,
    };
    let pl = &g.p[p];
    if s >= pl.n as usize {
        return 0.0;
    }
    let sl = &pl.slots[s];
    let mut counters = 0u16;
    let mut pen = 0.0;
    for h in 0..g.p[o].n as usize {
        let Some(ab) = &pool.card(g.p[o].slots[h].top()).ability else { continue };
        if !ab.has_trigger(t) || g.ability_off(pool, o, h) || (ab.ev_active_only && h != 0) {
            continue;
        }
        let n: u16 = ab.effects.iter().map(|e| if let Effect::EventCounters { n } = *e { n as u16 } else { 0 }).sum();
        counters = if t == Trigger::OppEvolveFromHand { counters.max(n) } else { counters + n };
    }
    if t == Trigger::OppAttachFromHand && sl.lk_turn == g.turn {
        if sl.lk_bits & lk::TRAP != 0 {
            counters += sl.trap_n as u16;
        }
        if sl.lk_bits & lk::END_ON_ATTACH != 0 {
            pen += 50.0;
        }
    }
    if counters > 0 {
        let hp = max_hp(pool, sl);
        pen += if sl.damage + counters * 10 >= hp { 200.0 } else { counters as f32 * 3.0 };
    }
    pen
}

/// [R5 P3] Scores that differ because of P3 features (trigger penalties, Tool attacks); None = the usual score.
#[inline(never)]
fn score_move_p3(pool: &Pool, g: &Game, a: Action) -> Option<f32> {
    if pool.feat.triggers2 && matches!(a, Action::Attach(..) | Action::Evolve(..) | Action::Retreat(_)) && !P3_GUARD.with(|c| c.get()) {
        let pen = trigger_penalty(pool, g, a);
        if pen > 0.0 {
            P3_GUARD.with(|c| c.set(true));
            let v = score_move(pool, g, a);
            P3_GUARD.with(|c| c.set(false));
            return Some(v - pen);
        }
    }
    if pool.feat.tool_attacks {
        // a Tool whose attack the target can use (F47): like a strong Tool on the Active, else worthless
        if let Action::Trainer(h, tm) = a {
            let pl = &g.p[g.actor()];
            let d = pool.card(pl.hand.c[h as usize]);
            if d.kind == Kind::Tool && !d.attacks.is_empty() {
                let t = (tm & 31) as usize;
                let ok = t < pl.n as usize && d.tool_user.as_ref().map_or(true, |f| g.pmatch(pool, f, g.actor(), t));
                return Some(if ok { 45.0 + if t == 0 { 5.0 } else { 0.0 } } else { -1.0 });
            }
        }
    }
    None
}

/// `heuristic_score` without the hint lookup.
fn score_move(pool: &Pool, g: &Game, a: Action) -> f32 {
    // ---- R5 P3 ----
    if pool.feat.triggers2 || pool.feat.tool_attacks {
        if let Some(v) = score_move_p3(pool, g, a) {
            return v;
        }
    }
    // ---- R5 P5 ----
    if let Action::Trainer(h, _) = a {
        // F48: a fossil is played like a Basic Pokémon (an evolution base with its twin's HP)
        let p = g.actor();
        let d = pool.card(g.p[p].hand.c[h as usize]);
        if d.play_as != NONE_ID {
            let t = pool.card(d.play_as);
            let n = g.p[p].n;
            let has_line = pool.has_line(t.name_id) as u8 as f32;
            return (if n <= 2 {
                70.0
            } else if n < 5 {
                35.0
            } else {
                12.0
            }) + has_line * 5.0
                + t.hp as f32 / 100.0;
        }
    }
    let p = g.actor();
    let pl = &g.p[p];
    let op = &g.p[1 - p];
    match a {
        Action::SetupActive(h) => {
            let d = pool.card(pl.hand.c[h as usize]);
            let min_cost = d.attacks.iter().map(|a| a.cost_total).min().unwrap_or(5) as f32;
            d.hp as f32 / 10.0 - min_cost * 3.0 - d.retreat as f32 * 2.0 - if d.ex { 4.0 } else { 0.0 }
        }
        Action::SetupBench(_) => 10.0,
        Action::SetupDone => 0.0,
        Action::Promote(i) => {
            let sl = &pl.slots[i as usize];
            best_attack_damage(pool, g, p, i as usize, true) * 2.0
                + (max_hp(pool, sl) as f32 - sl.damage as f32) / 10.0
                + sl.etotal as f32 * 10.0
        }
        Action::Pick(c) => {
            let d = pool.card(c);
            match d.kind {
                Kind::Pokemon => {
                    let evolves_now = pl.in_play().iter().any(|s| pool.card(s.top()).name_id == d.from);
                    let already = pl.hand.as_slice().iter().filter(|&&x| x == c).count() as f32;
                    if d.stage > 0 {
                        if evolves_now {
                            60.0 + d.stage as f32 * 5.0 - already * 30.0
                        } else {
                            20.0 + d.stage as f32
                        }
                    } else {
                        let lines = pool.has_line(d.name_id) as u8 as f32;
                        (if pl.n < 4 { 45.0 } else { 15.0 }) + lines * 8.0 + d.hp as f32 / 40.0 - already * 10.0
                    }
                }
                Kind::Energy => {
                    let need = pl.in_play().iter().any(|s| energy_helps(pool, s, c).0);
                    if need {
                        30.0
                    } else {
                        10.0
                    }
                }
                _ => 5.0,
            }
        }
        Action::StopPick => 0.0,
        Action::PlayBasic(h) => {
            let d = pool.card(pl.hand.c[h as usize]);
            let has_line = pool.has_line(d.name_id) as u8 as f32;
            (if pl.n <= 2 {
                70.0
            } else if pl.n < 5 {
                35.0
            } else {
                12.0
            }) + has_line * 5.0
                - if d.ex && pl.n > 2 { 10.0 } else { 0.0 }
        }
        Action::Evolve(h, s) => 100.0 + pool.card(pl.hand.c[h as usize]).stage as f32 * 5.0 + if s == 0 { 3.0 } else { 0.0 },
        Action::Attach(h, s) => {
            let c = pl.hand.c[h as usize];
            let sl = &pl.slots[s as usize];
            let (helps, dmg) = energy_helps(pool, sl, c);
            // prefer pokemon that can evolve into something hungrier
            if helps {
                60.0 + if s == 0 { 15.0 } else { 0.0 } + dmg as f32 / 20.0 - sl.etotal as f32
            } else if s == 0 {
                8.0
            } else {
                3.0
            }
        }
        Action::Trainer(h, tm) => {
            let d = pool.card(pl.hand.c[h as usize]);
            let hand_n = pl.hand.len() as f32 - 1.0;
            let effects = Game::trainer_list(d, tm).1;
            let t = tm & 31;
            if d.kind == Kind::Stadium {
                return if g.stadium == NONE || g.stadium_owner as usize != p { 22.0 } else { -1.0 };
            }
            if d.kind == Kind::Tool {
                let mut v = 0.0;
                for e in &d.effects {
                    match *e {
                        Effect::ToolHp { .. } => v += if t == 0 { 45.0 } else { 25.0 },
                        Effect::ToolDamage { vs_ex, .. } => {
                            let opp_ex = op.n > 0 && pool.card(op.slots[0].top()).ex;
                            v += if t == 0 && (!vs_ex || opp_ex) { 50.0 } else { 15.0 }
                        }
                        Effect::ToolRetreat { .. } => {
                            v += if t == 0 && pool.card(pl.slots[0].top()).retreat >= 2 { 30.0 } else { -1.0 }
                        }
                        _ => {}
                    }
                }
                return v;
            }
            let mut v = 0.0f32;
            for e in effects {
                v += match *e {
                    Effect::Draw { n } => {
                        if hand_n <= 6.0 {
                            60.0 + n as f32
                        } else {
                            20.0
                        }
                    }
                    Effect::DrawUntil { n } => (n as f32 - hand_n) * 15.0,
                    Effect::DiscardHandDraw { n } => {
                        if hand_n <= 2.0 {
                            85.0
                        } else if hand_n <= 4.0 {
                            50.0
                        } else {
                            n as f32 - hand_n * 2.0
                        }
                    }
                    Effect::ShuffleHandDraw { n } => (n as f32 - hand_n) * 15.0 + 10.0,
                    Effect::OppShuffleHandDraw { n } => (op.hand.len() as f32 - n as f32) * 6.0,
                    Effect::Search { dest: Dst::Bench, .. } => {
                        if pl.n >= 6 || pl.deck.is_empty() {
                            -1.0
                        } else {
                            82.0
                        }
                    }
                    Effect::Search { from: Src::Discard, .. } => {
                        if pl.discard.is_empty() {
                            -1.0
                        } else {
                            35.0
                        }
                    }
                    Effect::Search { .. } => {
                        if pl.deck.is_empty() {
                            -1.0
                        } else {
                            75.0
                        }
                    }
                    Effect::BothShuffleDraw { me, opp } => (me as f32 - hand_n) * 12.0 + (op.hand.len() as f32 - opp as f32) * 6.0 + 10.0,
                    Effect::OppHandBottomDraw { n } => (op.hand.len() as f32 - n as f32) * 8.0 + 5.0,
                    Effect::OppDiscardTo { n } => (op.hand.len() as f32 - n as f32) * 7.0,
                    Effect::GustAndSwitch | Effect::CoinGust => {
                        let target = &op.slots[t as usize];
                        let mut gg = *g;
                        gg.p[1 - p].slots.swap(0, t as usize);
                        let dmg_vs = best_attack_damage(pool, &gg, p, 0, false);
                        let rem = max_hp(pool, target) as f32 - target.damage as f32;
                        if dmg_vs >= rem && g.turn > 1 {
                            110.0 + pool.card(target.top()).prizes as f32 * 30.0
                        } else {
                            -1.0
                        }
                    }
                    Effect::OppEnergyDiscard { .. } => 30.0 + op.slots[t as usize].etotal as f32 * 5.0 + if t == 0 { 10.0 } else { 0.0 },
                    Effect::MoveBasicEnergy => {
                        let (helps, _) = (0..pl.n as usize)
                            .find_map(|s| (s != t as usize).then(|| ()).and_then(|_| pl.slots[s].energy[..pl.slots[s].n_energy as usize].iter().find(|&&c| pool.card(c).basic_energy).map(|&c| energy_helps(pool, &pl.slots[t as usize], c))))
                            .unwrap_or((false, 0));
                        if helps {
                            45.0 + if t == 0 { 10.0 } else { 0.0 }
                        } else {
                            -1.0
                        }
                    }
                    Effect::RareCandy => 105.0,
                    Effect::TurnBonus { amount, .. } => {
                        let a0 = best_attack_damage(pool, g, p, 0, true);
                        let rem = if op.n > 0 { max_hp(pool, &op.slots[0]) as f32 - op.slots[0].damage as f32 } else { 0.0 };
                        if a0 > 0.0 && a0 < rem && a0 + amount as f32 >= rem {
                            60.0
                        } else {
                            -1.0
                        }
                    }
                    Effect::Require { .. } | Effect::SkipUnless { .. } => 0.0,
                    Effect::SearchBasic { .. } | Effect::SearchPokemon { .. } | Effect::SearchEvolution { .. } => {
                        if pl.deck.is_empty() {
                            -1.0
                        } else {
                            80.0
                        }
                    }
                    Effect::SearchBasicToBench { .. } => {
                        if pl.n >= 6 || pl.deck.is_empty() {
                            -1.0
                        } else {
                            82.0
                        }
                    }
                    Effect::SearchEnergy { .. } => {
                        if pl.attached {
                            5.0
                        } else {
                            55.0
                        }
                    }
                    Effect::RecoverEnergy { .. } => {
                        if pl.discard.as_slice().iter().any(|&c| pool.card(c).basic_energy) {
                            35.0
                        } else {
                            -1.0
                        }
                    }
                    Effect::RecoverPokemon { .. } => {
                        if pl.discard.as_slice().iter().any(|&c| pool.card(c).is_pokemon()) {
                            30.0
                        } else {
                            -1.0
                        }
                    }
                    Effect::Gust => {
                        let target = &op.slots[t as usize];
                        let dmg = best_attack_damage(pool, g, p, 0, false);
                        let mut gg = *g;
                        gg.p[1 - p].slots.swap(0, t as usize);
                        let dmg_vs = best_attack_damage(pool, &gg, p, 0, false);
                        let rem = max_hp(pool, target) as f32 - target.damage as f32;
                        if dmg_vs >= rem && g.turn > 1 {
                            120.0 + pool.card(target.top()).prizes as f32 * 30.0
                        } else if dmg_vs > dmg + 30.0 {
                            15.0
                        } else {
                            -1.0
                        }
                    }
                    Effect::Switch => {
                        let a0 = best_attack_damage(pool, g, p, 0, true);
                        let at = best_attack_damage(pool, g, p, t as usize, true);
                        if pl.status & (ASLEEP | PARA) != 0 && at > 0.0 {
                            70.0
                        } else if at > a0 + 20.0 {
                            62.0
                        } else {
                            -1.0
                        }
                    }
                    Effect::Heal { amount, .. } => {
                        let dmg = pl.slots[t as usize].damage.min(amount) as f32;
                        if dmg >= 30.0 {
                            25.0 + dmg / 5.0
                        } else {
                            -1.0
                        }
                    }
                    Effect::AccelFromDeck { .. } | Effect::AccelFromDiscard { .. } | Effect::Attach { .. } => 70.0,
                    Effect::GustChoose => {
                        // the best gust target this would allow
                        (1..op.n as usize)
                            .map(|s| {
                                let target = &op.slots[s];
                                let mut gg = *g;
                                gg.p[1 - p].slots.swap(0, s);
                                let rem = max_hp(pool, target) as f32 - target.damage as f32;
                                if best_attack_damage(pool, &gg, p, 0, false) >= rem && g.turn > 1 {
                                    110.0 + pool.card(target.top()).prizes as f32 * 30.0
                                } else {
                                    -1.0
                                }
                            })
                            .fold(-1.0f32, f32::max)
                    }
                    Effect::DiscardTools { .. } => {
                        if op.in_play().iter().any(|s| s.tool != NONE) {
                            25.0
                        } else {
                            -1.0
                        }
                    }
                    Effect::DiscardTargetTool => 30.0,
                    Effect::ToHand => {
                        let sl = &pl.slots[t as usize];
                        if sl.damage as f32 > max_hp(pool, sl) as f32 * 0.6 {
                            30.0
                        } else {
                            -5.0
                        }
                    }
                    Effect::SwapFromDiscard { .. } => 15.0,
                    Effect::CureStatus | Effect::CureOne => {
                        if pl.status != 0 {
                            20.0
                        } else {
                            0.0
                        }
                    }
                    Effect::DiscardFromHand { .. } | Effect::DiscardTo { .. } => -2.0,
                    Effect::DrawX { per } => per as f32 * 12.0,
                    Effect::DrawUntilInPlay { .. } => 20.0,
                    Effect::HandToBottom { .. } => (op.hand.len() as f32 - hand_n) * 6.0,
                    Effect::CoinDraw { heads, tails, .. } => (heads + tails) as f32 * 4.0,
                    Effect::OppDiscardFromHand { n } => n as f32 * 10.0,
                    Effect::TurnPrizeBonus { .. } => 30.0,
                    Effect::OppStatus { .. } => 10.0,
                    _ => 0.0,
                };
            }
            if d.kind == Kind::Supporter {
                v -= 3.0;
            }
            v
        }
        Action::Ability(s) => {
            let d = pool.card(pl.slots[s as usize].top());
            let mut v = 0.0;
            if let Some(ab) = &d.ability {
                for e in &ab.effects {
                    v += match *e {
                        Effect::Draw { .. } => {
                            if pl.deck.len() > 6 {
                                90.0
                            } else {
                                -1.0
                            }
                        }
                        Effect::AccelFromDeck { .. } | Effect::AccelFromDiscard { .. } | Effect::Attach { .. } => 88.0,
                        Effect::MoveEnergy { .. } => 25.0,
                        Effect::PlaceCounters { n, .. } | Effect::DistributeCounters { n, .. } => {
                            let ko = op.in_play().iter().filter(|s| (max_hp(pool, s) as i32 - s.damage as i32) <= n as i32 * 10).map(|s| pool.card(s.top()).prizes).max().unwrap_or(0);
                            if ko > 0 {
                                80.0 + ko as f32 * 40.0
                            } else {
                                -20.0
                            }
                        }
                        Effect::MoveCounters { .. } => {
                            if pl.in_play().iter().any(|s| s.damage >= 10) {
                                50.0
                            } else {
                                -1.0
                            }
                        }
                        Effect::KnockOutSelf => -35.0 * d.prizes as f32,
                        Effect::ShuffleSelfIntoDeck => -20.0,
                        Effect::AttachFromHand { .. } => {
                            if pl.hand.as_slice().iter().any(|&c| pool.card(c).basic_energy) {
                                70.0
                            } else {
                                -1.0
                            }
                        }
                        Effect::Require { .. } | Effect::SkipUnless { .. } => 0.0,
                        e if e.is_search() => 85.0,
                        _ => 10.0,
                    };
                }
            }
            v
        }
        Action::Retreat(b) => {
            let a0 = best_attack_damage(pool, g, p, 0, true);
            let ab = best_attack_damage(pool, g, p, b as usize, true);
            let act = &pl.slots[0];
            let hurt = act.damage as f32 / max_hp(pool, act) as f32;
            if ab > a0 + 20.0 {
                40.0 + ab / 20.0
            } else if hurt > 0.6 && ab >= a0 && pl.slots[b as usize].damage == 0 {
                20.0
            } else {
                -5.0
            }
        }
        Action::Attack(i) => {
            let (c, j) = g.attack_of(i);
            1.0 + attack_estimate(pool, g, p, c, j, 0) / 1000.0
        }
        // Excited Dive-style "put this Pokémon onto your Bench" from hand
        Action::HandAbility(_) => 40.0,
        // [R5 P5] F48: rarely worth it (no Prize for the opponent, but a Pokémon less)
        Action::DiscardFossil(_) => -50.0,
        Action::EndTurn => 0.5,
        Action::PickSlot(_) | Action::PickOpt(_) => 0.0,
        Action::StadiumAct => {
            let effs: &[Effect] = if g.stadium == NONE { &[] } else { &pool.card(g.stadium).action };
            let ends = effs.iter().any(|e| matches!(e, Effect::EndTurn));
            let mut v = 0.0f32;
            for e in effs {
                v += match *e {
                    Effect::Draw { .. } | Effect::DrawUntilInPlay { .. } => {
                        if pl.deck.len() > 6 {
                            30.0
                        } else {
                            -1.0
                        }
                    }
                    // Lumiose City-style: bench a Basic, then the turn ends — only instead of ending the turn
                    Effect::Search { dest: Dst::Bench, .. } if ends => {
                        if pl.n < 6 && !pl.deck.is_empty() {
                            0.6
                        } else {
                            -1.0
                        }
                    }
                    Effect::Search { from: Src::Hand, .. } => {
                        // Academy at Night: only with a dead card in hand
                        if pl.hand.as_slice().iter().any(|&c| pool.card(c).kind == Kind::Energy) && pl.attached {
                            5.0
                        } else {
                            -1.0
                        }
                    }
                    Effect::Search { .. } => 30.0,
                    Effect::DiscardFromHand { .. } => -8.0,
                    Effect::HealAll { .. } => {
                        if pl.in_play().iter().any(|s| s.damage > 0) {
                            10.0
                        } else {
                            -1.0
                        }
                    }
                    Effect::SwitchOwn { .. } => -1.0,
                    _ => 0.0,
                };
            }
            v
        }
    }
}


// ---------------------------------------------------------------------- hints
//
// The engine makes no decisions (FEATURES.md F28). These are the heuristics it used to
// apply on the player's behalf; `heuristic_pick` follows them, so the HeuristicAgent (and
// every rollout) plays exactly as before, while Greedy / MCTS search the real choice.

/// Best opponent target for `dmg` (KO with most prizes first, else most valuable).
pub fn hint_best_target(pool: &Pool, g: &Game, o: usize, dmg: u16, w: Where, attack: bool) -> Option<usize> {
    // ---- R5 P2 ----
    let op = &g.p[o];
    let (lo, hi) = match w {
        Where::Any => (0, op.n as usize),
        Where::Active => (0, (op.n as usize).min(1)),
        Where::Bench => (1, op.n as usize),
    };
    let mut best = None;
    let mut best_v = i32::MIN;
    for s in lo..hi {
        if s == 0 && op.need_active {
            continue;
        }
        if attack && s > 0 && g.bench_protected(pool, o, s) {
            continue;
        }
        let sl = &op.slots[s];
        let d = pool.card(sl.top());
        let left = g.hp(pool, o, s).saturating_sub(sl.damage);
        let v = if dmg >= left { 10_000 + d.prizes as i32 * 1000 - left as i32 } else { sl.damage as i32 + d.prizes as i32 * 40 + sl.etotal as i32 * 15 + d.stage as i32 * 10 };
        if v > best_v {
            best_v = v;
            best = Some(s);
        }
    }
    best
}

/// `hint_best_target` among the opponent's slots that are legal picks.
pub fn hint_best_legal(pool: &Pool, g: &Game, o: usize, dmg: u16, legal: &[Action]) -> Option<usize> {
    let op = &g.p[o];
    let mut best = None;
    let mut best_v = i32::MIN;
    for s in 0..op.n as usize {
        if !legal.contains(&opp_code(s)) {
            continue;
        }
        let sl = &op.slots[s];
        let d = pool.card(sl.top());
        let left = g.hp(pool, o, s).saturating_sub(sl.damage);
        let v = if dmg >= left && dmg > 0 { 10_000 + d.prizes as i32 * 1000 - left as i32 } else { sl.damage as i32 + d.prizes as i32 * 40 + sl.etotal as i32 * 15 + d.stage as i32 * 10 };
        if v > best_v {
            best_v = v;
            best = Some(s);
        }
    }
    best
}

/// "Spread counters to KO as much as possible": the next (slot, counters) of the old plan.
pub fn hint_distribute(pool: &Pool, g: &Game, o: usize, left_counters: u8, w: Where) -> Option<(usize, u8)> {
    // ---- R5 P2 ----
    let left = left_counters as u16 * 10;
    let op = &g.p[o];
    let (lo, hi) = match w {
        Where::Bench => (1, op.n as usize),
        Where::Active => (0, (op.n as usize).min(1)),
        Where::Any => (0, op.n as usize),
    };
    let ko = (lo..hi)
        .filter(|&s| !(s == 0 && op.need_active))
        .map(|s| (s, g.hp(pool, o, s).saturating_sub(op.slots[s].damage)))
        .filter(|&(_, need)| need <= left && need > 0)
        .max_by_key(|&(s, need)| pool.card(op.slots[s].top()).prizes as i32 * 1000 - need as i32);
    match ko {
        Some((s, need)) => Some((s, need.div_ceil(10) as u8)),
        None => hint_best_target(pool, g, o, 0, w, false).map(|s| (s, left_counters)),
    }
}

/// Which own Pokémon should get accelerated energy of type `et` (among those `ok` allows).
pub fn hint_accel_target(pool: &Pool, g: &Game, p: usize, et: EType, bench_only: bool, recipient: Option<EType>, ok: impl Fn(usize) -> bool) -> Option<usize> {
    // ---- R5 P5 ----
    let pl = &g.p[p];
    let mut best = None;
    let mut best_v = i32::MIN;
    for s in (if bench_only { 1 } else { 0 })..pl.n as usize {
        if !ok(s) {
            continue;
        }
        let sl = &pl.slots[s];
        let d = pool.card(sl.top());
        if let Some(r) = recipient {
            if d.ptype != r {
                continue;
            }
        }
        let mut v = 0i32;
        if let Some(atk) = d.attacks.iter().max_by_key(|a| a.damage) {
            let before = slot_missing(sl, &atk.cost);
            let mut ec = sl.ecount;
            ec[et as usize] += 1;
            let after = missing(&ec, sl.eany, sl.etotal + 1, &atk.cost);
            if after < before {
                v += 100 + atk.damage as i32 / 10;
            }
        }
        v += d.stage as i32 * 5 + if s == 0 { 3 } else { 0 } - sl.n_energy as i32;
        if v > best_v {
            best_v = v;
            best = Some(s);
        }
    }
    best
}

/// My Benched Pokémon that can attack hardest right now (for forced switches).
pub fn hint_best_bench(pool: &Pool, g: &Game, p: usize, ok: impl Fn(usize) -> bool) -> Option<usize> {
    let pl = &g.p[p];
    (1..pl.n as usize).filter(|&s| ok(s)).max_by_key(|&s| {
        let sl = &pl.slots[s];
        let d = pool.card(sl.top());
        (0..d.attacks.len()).filter(|&i| g.attack_missing(pool, p, s, i) == 0).map(|i| d.attacks[i].damage).max().unwrap_or(0) as i32 * 4 + sl.etotal as i32 * 10 - sl.damage as i32 / 10
    })
}

/// Hand card to discard (cheapest first): index into the hand.
pub fn hint_pay_discard(pool: &Pool, hand: &[u16], ok: impl Fn(u16) -> bool) -> Option<u16> {
    let n_energy = hand.iter().filter(|&&c| pool.card(c).kind == Kind::Energy).count();
    let mut best = None;
    let mut best_v = i32::MAX;
    for &c in hand {
        if !ok(c) {
            continue;
        }
        let d = pool.card(c);
        let dup = hand.iter().filter(|&&x| x == c).count() as i32;
        let v = match d.kind {
            Kind::Energy => {
                if n_energy > 1 {
                    1
                } else {
                    6
                }
            }
            Kind::Item | Kind::Tool | Kind::Stadium => 3,
            Kind::Supporter => 4,
            Kind::Pokemon => 5 + d.stage as i32,
        } * 4
            - dup;
        if v < best_v {
            best_v = v;
            best = Some(c);
        }
    }
    best
}

/// Value of a card picked by a search inside an attack (the old in-attack auto-search).
pub fn hint_search_score(pool: &Pool, g: &Game, p: usize, c: u16) -> i32 {
    let pl = &g.p[p];
    let d = pool.card(c);
    if d.is_pokemon() {
        if d.stage > 0 && pl.in_play().iter().any(|s| pool.card(s.top()).name_id == d.from) {
            60
        } else if d.stage == 0 {
            40 + d.hp as i32 / 20
        } else {
            20
        }
    } else if d.kind == Kind::Supporter {
        35
    } else if d.kind == Kind::Energy {
        25
    } else {
        20
    }
}

/// X-count decisions before a `PerX` in an attack: Some(true) = stop now (the damage so far KOs the
/// Defending Pokémon), Some(false) = take one more; None = no PerX follows.
fn hint_x_stop(pool: &Pool, g: &Game, q: usize, eff: EffRef, picked: u8) -> Option<bool> {
    if !is_attack_list(eff.list) || !g.atk.active {
        return None;
    }
    let effs = Game::effect_list(pool, eff.card, eff.list);
    let per = effs.iter().skip(eff.idx as usize + 1).find_map(|e| if let Effect::PerX { per } = *e { Some(per) } else { None })?;
    let o = 1 - q;
    if g.p[o].n == 0 || g.p[o].need_active {
        return Some(false);
    }
    let mut dmg = g.atk.dmg as f32 + per as f32 * picked as f32;
    if g.weakness_of(pool, o, 0) == Some(pool.card(g.p[q].slots[0].top()).ptype) {
        dmg *= 2.0;
    }
    let rem = g.hp(pool, o, 0) as f32 - g.p[o].slots[0].damage as f32;
    Some(picked > 0 && dmg >= rem)
}

/// Energy type an attach effect hands out (for the recipient hint).
fn attach_type(e: Option<&Effect>) -> (EType, bool, Option<EType>) {
    match e {
        Some(&Effect::AccelFromDiscard { etype, bench_only, recipient, .. }) => (etype, bench_only, recipient),
        Some(&Effect::AccelFromDeck { etype, .. }) => (etype, false, None),
        Some(&Effect::Attach { ref filter, to, .. }) | Some(&Effect::Search { ref filter, to, .. }) => (filter.etype.unwrap_or(EType::Colorless), to.wh == ToWhere::Bench, None),
        _ => (EType::Colorless, false, None),
    }
}

#[inline]
fn opp_code(s: usize) -> Action {
    Action::PickSlot(1 << 4 | s as u8)
}
#[inline]
fn own_code(s: usize) -> Action {
    Action::PickSlot(s as u8)
}

/// The hinted answer to the current decision (None: score the moves with `heuristic_score`,
/// e.g. ordinary searches). Always one of `legal`.
pub fn hint_choice(pool: &Pool, g: &Game, legal: &[Action]) -> Option<Action> {
    // ---- R5 P1 ----
    // ---- R5 P2 ----
    if let Some(a) = hint_choice_p2(pool, g, legal) {
        return Some(a);
    }
    // ---- R5 P3 ----
    // ---- R5 P4 ----
    if let Some(a) = hint_r5_p4(pool, g, legal) {
        return Some(a);
    }
    /// Round 5 P4 decisions: the opponent's Lt. Surge's answer, Bother-Bot, UseTrainer, KnockOut picks.
    fn hint_r5_p4(pool: &Pool, g: &Game, legal: &[Action]) -> Option<Action> {
        let Phase::Choose(q) = g.phase else { return None };
        let q = q as usize;
        let o = 1 - q;
        let ch = &g.choice;
        if ch.purpose != Purpose::Effect {
            return None;
        }
        let e = Game::eff_at(pool, ch.eff)?;
        let pick = |a: Action| legal.contains(&a).then_some(a);
        let value = |t: usize, s: usize| {
            let sl = &g.p[t].slots[s];
            let d = pool.card(sl.top());
            d.prizes as i32 * 100 + sl.etotal as i32 * 10 + d.stage as i32 * 5 + (s == 0) as i32
        };
        match (ch.kind, *e) {
            (ChoiceKind::YesNo, Effect::Optional { who: Side::Opp, .. }) => {
                // the opponent answers: "each player takes a Prize" helps whoever is ahead (or wins outright)
                let next = Game::effect_list(pool, ch.eff.card, ch.eff.list).get(ch.eff.idx as usize + 1);
                let yes = matches!(next, Some(Effect::TakePrizes { both: true, .. })) && g.p[q].prizes.len() <= g.p[o].prizes.len();
                pick(Action::PickOpt(yes as u8))
            }
            (ChoiceKind::YesNo, Effect::PrizeHandSwap) => {
                // switch when the revealed hand card is worth more to the opponent than the face-up Prize
                let j = ch.aux as usize;
                let pz = g.p[o].prizes.as_slice().get(j).copied();
                let yes = pz.map_or(false, |pz| hint_search_score(pool, g, o, ch.cardx) > hint_search_score(pool, g, o, pz));
                pick(Action::PickOpt(yes as u8))
            }
            (ChoiceKind::PickOpt, Effect::UseTrainer { .. }) => {
                // a Trainer, not declining (the options are the candidates, then "no")
                pick(Action::PickOpt(0))
            }
            (ChoiceKind::PickSlot, Effect::Gust | Effect::CoinGust | Effect::GustAndSwitch) if ch.step == 200 => {
                // the target of a used Boss's Orders-style Trainer
                hint_best_target(pool, g, o, 0, Where::Bench, false).map(|s| Action::PickSlot(1 << 4 | s as u8)).and_then(pick)
            }
            (ChoiceKind::PickSlot, Effect::Switch) if ch.step == 200 => hint_best_bench(pool, g, q, |_| true).map(|s| Action::PickSlot(s as u8)).and_then(pick),
            (ChoiceKind::PickSlot, Effect::KnockOut { .. }) => {
                // the opponent's most valuable Pokémon, else my least valuable one
                legal
                    .iter()
                    .filter_map(|a| if let Action::PickSlot(c) = *a { Some(c) } else { None })
                    .max_by_key(|&c| {
                        let (t, s) = (if c >> 4 == 0 { q } else { o }, (c & 15) as usize);
                        if t == o {
                            value(t, s)
                        } else {
                            -value(t, s)
                        }
                    })
                    .map(Action::PickSlot)
            }
            _ => None,
        }
    }
    // ---- R5 P5 ----
    // ---- FINAL C ---- which of 2 Pokémon Tools goes: my less useful one / the opponent's more useful one
    if let Some(a) = hint_final_c(pool, g, legal) {
        return Some(a);
    }
    fn hint_final_c(pool: &Pool, g: &Game, legal: &[Action]) -> Option<Action> {
        let Phase::Choose(q) = g.phase else { return None };
        let q = q as usize;
        let ch = &g.choice;
        if ch.kind != ChoiceKind::PickOpt || !pool.feat.multi_tool {
            return None;
        }
        let (t, s) = match (ch.purpose, g.choice_effect(pool)) {
            (Purpose::ToolExcess, _) => (q, ch.ctx_slot as usize),
            (Purpose::Effect, Some(Effect::DiscardTargetTool)) => (1 - q, ch.ctx_slot as usize),
            (Purpose::Effect, Some(Effect::DiscardTools { .. })) if ch.step == 2 => ((ch.cardx >> 4) as usize & 1, (ch.cardx & 15) as usize),
            _ => return None,
        };
        let sl = g.p[t].slots.get(s)?;
        let (a, b) = (hint_search_score(pool, g, t, sl.tool), hint_search_score(pool, g, t, sl.tool2));
        // discard option k: the lower-valued one of mine, the higher-valued one of the opponent's
        let k = if (t == q) == (b < a) { 1 } else { 0 };
        legal.contains(&Action::PickOpt(k)).then_some(Action::PickOpt(k))
    }
    // ---- FINAL B ----
    if let Some(a) = hint_final_b(pool, g, legal) {
        return Some(a);
    }
    /// Final round B decisions: reordering the opponent's top cards, reveals from hand, Inkay's shuffle,
    /// Energy attached to the opponent's Pokémon. Only what the chooser knows is read.
    fn hint_final_b(pool: &Pool, g: &Game, legal: &[Action]) -> Option<Action> {
        let Phase::Choose(q) = g.phase else { return None };
        let q = q as usize;
        let o = 1 - q;
        let ch = &g.choice;
        if ch.purpose != Purpose::Effect && ch.purpose != Purpose::AttachRecipient {
            return None;
        }
        let e = Game::eff_at(pool, ch.eff)?;
        let pick = |a: Action| legal.contains(&a).then_some(a);
        match (ch.kind, e) {
            (ChoiceKind::PickCard, Effect::Search { dest: Dst::Top, .. }) if ch.who as usize == o => {
                // the opponent's top cards (first pick on top): the card worth least to them first
                let (zone, lo, hi) = g.choice_region();
                zone[lo..hi].iter().copied().filter(|&c| legal.contains(&Action::Pick(c))).min_by_key(|&c| hint_search_score(pool, g, o, c)).map(Action::Pick)
            }
            (ChoiceKind::PickCard, Effect::Search { dest: Dst::Reveal, .. }) => {
                // every reveal adds damage: reveal while there is something to reveal
                legal.iter().copied().find(|a| matches!(a, Action::Pick(_)))
            }
            (ChoiceKind::YesNo, Effect::Optional { .. }) => {
                // "you may have your opponent shuffle their deck": when the top card I looked at is a good one for them
                let next = Game::effect_list(pool, ch.eff.card, ch.eff.list).get(ch.eff.idx as usize + 1);
                if !matches!(next, Some(Effect::OppShuffleDeck)) {
                    return None;
                }
                let me = &g.p[q];
                let len = g.p[o].deck.len();
                let top = (me.peek_n > 0 && me.peek_lo as usize + me.peek_n as usize == len).then(|| me.peek_c[me.peek_n as usize - 1]);
                pick(Action::PickOpt(top.map_or(false, |c| hint_search_score(pool, g, o, c) >= 35) as u8))
            }
            (ChoiceKind::PickSlot, Effect::Attach { .. }) if ch.purpose == Purpose::AttachRecipient && ch.sides == 2 => {
                // an Energy for the opponent's Pokémon: the one that can use it least (Benched, fewest attacks it pays for)
                legal
                    .iter()
                    .filter_map(|a| if let Action::PickSlot(c) = *a { Some(c) } else { None })
                    .min_by_key(|&c| {
                        let s = (c & 15) as usize;
                        let sl = &g.p[o].slots[s];
                        let d = pool.card(sl.top());
                        (s == 0, d.attacks.iter().map(|a| a.damage).max().unwrap_or(0) as i32 - sl.etotal as i32 * 10)
                    })
                    .map(Action::PickSlot)
            }
            _ => None,
        }
    }
    let Phase::Choose(q) = g.phase else { return None };
    let q = q as usize;
    let o = 1 - q;
    let ch = &g.choice;
    let eff = g.choice_effect(pool);
    let first_legal = || legal.iter().copied().find(|a| !matches!(a, Action::StopPick));
    let a = match ch.kind {
        ChoiceKind::YesNo => Some(Action::PickOpt(1)),
        ChoiceKind::PickOpt => match eff {
            Some(Effect::CopyAttack { .. }) => {
                // the copied attack with the best estimate (declining is the last option, worth 0)
                let mut best = (0usize, f32::MIN);
                for k in 0..ch.n_opts as usize {
                    let v = g.copy_option(pool, k).map_or(0.0, |(c, j)| attack_estimate(pool, g, q, c, j, 1));
                    if v > best.1 {
                        best = (k, v);
                    }
                }
                Some(Action::PickOpt(best.0 as u8))
            }
            Some(Effect::CureOne) => {
                // the worst condition: Paralyzed > Asleep > Confused > Burned > Poisoned
                let st = g.p[q].status;
                let present: Vec<u8> = [POISON, BURN, ASLEEP, PARA, CONF].into_iter().filter(|&b| st & b != 0).collect();
                let rank = |b: u8| [PARA, ASLEEP, CONF, BURN, POISON].iter().position(|&x| x == b).unwrap_or(9);
                (0..present.len()).min_by_key(|&i| rank(present[i])).map(|i| Action::PickOpt(i as u8))
            }
            Some(Effect::LockDefenderAttack) => {
                // the Defending Pokémon's hardest-hitting attack it can pay for (else its hardest)
                let sl = &g.p[o].slots[0];
                let d = pool.card(sl.top());
                let _ = sl;
                (0..d.attacks.len().min(8)).max_by_key(|&i| (g.attack_missing(pool, o, 0, i) == 0, d.attacks[i].damage)).map(|i| Action::PickOpt(i as u8))
            }
            _ => Some(Action::PickOpt(0)),
        },
        ChoiceKind::PickAmount => match eff {
            Some(&Effect::DistributeCounters { .. }) => {
                let (side, s) = ((ch.ctx_slot >> 4) as usize, (ch.ctx_slot & 15) as usize);
                let t = if side == 0 { q } else { o };
                let sl = &g.p[t].slots[s];
                let need = g.hp(pool, t, s).saturating_sub(sl.damage).div_ceil(10);
                let hi = ch.lo + ch.n_opts - 1;
                let amt = if need > 0 && need <= hi as u16 { need as u8 } else { hi };
                Some(Action::PickOpt(amt.max(ch.lo) - ch.lo))
            }
            _ => Some(Action::PickOpt(ch.n_opts.saturating_sub(1))),
        },
        ChoiceKind::PickEnergy => {
            if matches!(eff, Some(Effect::DiscardEnergy { .. })) && hint_x_stop(pool, g, q, ch.eff, ch.picked) == Some(true) {
                Some(Action::StopPick)
            } else {
                // the last attached card that may be picked
                let sl = &g.p[ch.who as usize].slots[ch.ctx_slot as usize];
                (0..sl.n_energy as usize).rev().map(|k| Action::Pick(sl.energy[k])).find(|a| legal.contains(a))
            }
        }
        ChoiceKind::PickSlot => {
            let legal_own = |s: usize| legal.contains(&own_code(s));
            if ch.purpose == Purpose::AttachRecipient {
                let (et, bench_only, recipient) = attach_type(eff);
                hint_accel_target(pool, g, q, et, bench_only, recipient, legal_own).map(own_code)
            } else if ch.purpose == Purpose::BenchDiscard {
                // the least valuable Benched Pokémon (F27)
                (1..g.p[q].n as usize)
                    .filter(|&s| legal_own(s))
                    .min_by_key(|&s| {
                        let sl = &g.p[q].slots[s];
                        let d = pool.card(sl.top());
                        d.stage as i32 * 50 + sl.etotal as i32 * 20 + d.tags.count_ones() as i32 * 5 + d.hp as i32 / 10 - sl.damage as i32 / 10
                    })
                    .map(own_code)
            } else {
                match (eff?, ch.step) {
                    (Effect::Gust | Effect::CoinGust | Effect::GustAndSwitch | Effect::GustChoose, 0) => hint_best_target(pool, g, o, 0, Where::Bench, false).map(opp_code),
                    (Effect::Attach { .. }, 1) => {
                        let (et, bench_only, recipient) = attach_type(eff);
                        hint_accel_target(pool, g, q, et, bench_only, recipient, legal_own).map(own_code)
                    }
                    (Effect::DiscardEnergy { filter, .. } | Effect::MoveEnergy { filter, .. }, 1) => {
                        if matches!(eff, Some(Effect::DiscardEnergy { .. })) && hint_x_stop(pool, g, q, ch.eff, ch.picked) == Some(true) {
                            Some(Action::StopPick)
                        } else {
                            // the holder with the most matching cards (ties: the later slot, i.e. Benched)
                            legal
                                .iter()
                                .filter_map(|a| if let Action::PickSlot(c) = *a { Some(c) } else { None })
                                .max_by_key(|&c| {
                                    let t = if c >> 4 == 0 { q } else { o };
                                    let sl = &g.p[t].slots[(c & 15) as usize];
                                    (sl.energy[..sl.n_energy as usize].iter().filter(|&&e| filter.matches(pool.card(e))).count(), c & 15)
                                })
                                .map(Action::PickSlot)
                        }
                    }
                    (&Effect::MoveEnergy { to, .. }, 3) => {
                        if to.opp() {
                            None
                        } else {
                            let d = pool.card(ch.cardx);
                            let et = (0..N_TYPES).find(|&t| d.provides[t] > 0).map_or(EType::Colorless, |t| ALL_TYPES[t]);
                            hint_accel_target(pool, g, q, et, false, None, legal_own).map(own_code)
                        }
                    }
                    (Effect::DiscardTools { .. }, 1) => {
                        // the opponent's tools; never my own
                        (0..g.p[o].n as usize).map(opp_code).find(|a| legal.contains(a)).or(Some(Action::StopPick))
                    }
                    (Effect::ShuffleOwnBench, 1) => (1..g.p[q].n as usize)
                        .filter(|&s| legal_own(s))
                        .min_by_key(|&s| {
                            let sl = &g.p[q].slots[s];
                            pool.card(sl.top()).stage as i32 * 50 + sl.etotal as i32 * 20 - sl.damage as i32 / 10
                        })
                        .map(own_code),
                    (Effect::OppEnergyDiscard { .. }, 0) => Some(opp_code(0)),
                    (Effect::GustAndSwitch | Effect::SwitchSelf, 1) => hint_best_bench(pool, g, q, |_| true).map(own_code),
                    (Effect::SwitchOwn { .. }, 1) => hint_best_bench(pool, g, q, |s| legal.contains(&own_code(s))).map(own_code),
                    (Effect::MoveBasicEnergy, 1) => {
                        let pl = &g.p[q];
                        (0..pl.n as usize).filter(|&s| legal.contains(&own_code(s))).max_by_key(|&s| pl.slots[s].etotal as i32 - if s == 0 { 2 } else { 0 }).map(own_code)
                    }
                    (&Effect::PlaceCounters { n, r#where, per_x, .. }, 1) => {
                        let n = if per_x { n as u16 * g.x as u16 } else { n as u16 };
                        hint_best_legal(pool, g, o, n * 10, legal).or_else(|| hint_best_target(pool, g, o, n * 10, r#where, false)).map(opp_code)
                    }
                    (&Effect::DistributeCounters { r#where, .. }, 1) => hint_distribute(pool, g, o, ch.left, r#where).map(|(s, _)| opp_code(s)),
                    (Effect::MoveCounters { .. }, 1) => (0..g.p[q].n as usize).filter(|&s| g.p[q].slots[s].damage >= 10).max_by_key(|&s| g.p[q].slots[s].damage).map(own_code),
                    (&Effect::MoveCounters { n }, 2) => {
                        let amt = (n as u16 * 10).min(g.p[q].slots[ch.ctx_slot as usize].damage);
                        hint_best_target(pool, g, o, amt, Where::Any, false).map(opp_code)
                    }
                    (&Effect::Snipe { amount, .. }, 1) => hint_best_legal(pool, g, o, amount, legal).map(opp_code),
                    (&Effect::DamageAny { amount, wh: Where::Any, filter }, 1) if filter.is_none() => {
                        // the Active takes Weakness/Resistance, the Bench doesn't
                        let ad = pool.card(g.p[q].slots[0].top());
                        let dd = pool.card(g.p[o].slots[0].top());
                        let mut act = amount as i32;
                        if g.weakness_of(pool, o, 0) == Some(ad.ptype) {
                            act *= 2;
                        }
                        if dd.resistance == Some(ad.ptype) {
                            act -= 30;
                        }
                        let act = act.max(0) as u16;
                        let a_left = g.hp(pool, o, 0).saturating_sub(g.p[o].slots[0].damage);
                        let b = hint_best_target(pool, g, o, amount, Where::Bench, true);
                        let bench_ko = b.map_or(false, |s| {
                            let sl = &g.p[o].slots[s];
                            amount >= g.hp(pool, o, s).saturating_sub(sl.damage)
                        });
                        let b_prizes = b.map_or(0, |s| pool.card(g.p[o].slots[s].top()).prizes);
                        if bench_ko && (act < a_left || b_prizes > dd.prizes) {
                            b.map(opp_code)
                        } else {
                            Some(opp_code(0))
                        }
                    }
                    (&Effect::AccelFromTop { etype, .. }, 1) => hint_accel_target(pool, g, q, etype, false, None, |_| true).map(own_code),
                    // ---- round 3 ----
                    (Effect::ToTarget { per_target_counter, .. }, 1) => {
                        if *per_target_counter > 0 {
                            // per counter on the target: the most damaged one
                            (0..g.p[o].n as usize).filter(|&s| legal.contains(&opp_code(s))).max_by_key(|&s| g.p[o].slots[s].damage).map(opp_code)
                        } else {
                            // a Benched KO, else the Active (it takes Weakness)
                            let dmg = g.atk.dmg.max(0) as u16;
                            match hint_best_legal(pool, g, o, dmg, legal) {
                                Some(b) if b != 0 && legal.contains(&opp_code(0)) => {
                                    let sl = &g.p[o].slots[b];
                                    if dmg >= g.hp(pool, o, b).saturating_sub(sl.damage) {
                                        Some(opp_code(b))
                                    } else {
                                        Some(opp_code(0))
                                    }
                                }
                                b => b.map(opp_code),
                            }
                        }
                    }
                    (&Effect::DamageMulti { amount, .. }, 1) => {
                        // greedy, one target at a time: KO first (hits already picked count)
                        let mut best = None;
                        let mut best_v = i32::MIN;
                        for s in 0..g.p[o].n as usize {
                            if !legal.contains(&opp_code(s)) {
                                continue;
                            }
                            let sl = &g.p[o].slots[s];
                            let d = pool.card(sl.top());
                            let left = g.hp(pool, o, s) as i32 - sl.damage as i32 - amount as i32 * g.mhits[s] as i32;
                            let v = if left <= 0 {
                                -1000
                            } else if amount as i32 >= left {
                                10_000 + d.prizes as i32 * 1000 - left
                            } else {
                                sl.damage as i32 + d.prizes as i32 * 40 + sl.etotal as i32 * 15 + d.stage as i32 * 10
                            };
                            if v > best_v {
                                best_v = v;
                                best = Some(s);
                            }
                        }
                        best.map(opp_code)
                    }
                    (Effect::MultiplyCounters { .. }, 1) => (0..g.p[o].n as usize).filter(|&s| legal.contains(&opp_code(s))).max_by_key(|&s| g.p[o].slots[s].damage).map(opp_code),
                    (Effect::ShuffleOppBench { .. }, 1) => hint_best_legal(pool, g, o, 0, legal).map(opp_code),
                    // ---- FINAL A ----
                    (Effect::GustFilter { .. }, 0) => hint_best_legal(pool, g, o, 0, legal).map(opp_code).or(Some(Action::StopPick)).filter(|a| legal.contains(a)),
                    (Effect::BenchToHand, 1) => {
                        // the most damaged Benched Pokémon (it is healed by replaying it), else the least valuable
                        (1..g.p[q].n as usize)
                            .filter(|&s| legal_own(s))
                            .max_by_key(|&s| {
                                let sl = &g.p[q].slots[s];
                                sl.damage as i32 - sl.etotal as i32 * 15 - pool.card(sl.top()).stage as i32 * 20
                            })
                            .map(own_code)
                    }
                    (&Effect::MoveCountersChoose { all, .. }, 1) => {
                        if !all && legal.contains(&Action::StopPick) {
                            Some(Action::StopPick)
                        } else {
                            legal
                                .iter()
                                .filter_map(|a| if let Action::PickSlot(c) = *a { Some(c) } else { None })
                                .max_by_key(|&c| {
                                    let t = if c >> 4 == 0 { q } else { o };
                                    g.p[t].slots[(c & 15) as usize].damage
                                })
                                .map(Action::PickSlot)
                        }
                    }
                    (Effect::MoveCountersChoose { .. }, 2) => {
                        let (hs, hslot) = ((ch.ctx_slot >> 4) as usize, (ch.ctx_slot & 15) as usize);
                        let ht = if hs == 0 { q } else { o };
                        let amt = g.p[ht].slots[hslot].damage;
                        hint_best_legal(pool, g, o, amt, legal).map(opp_code)
                    }
                    (Effect::Heal { .. }, 1) => (0..g.p[q].n as usize).filter(|&s| legal.contains(&own_code(s))).max_by_key(|&s| g.p[q].slots[s].damage).map(own_code),
                    // ---- round 4 ----
                    (Effect::EvolveFromDeck { .. }, 1) => {
                        // the Active first, else the Pokémon with the most energy
                        (0..g.p[q].n as usize).filter(|&s| legal_own(s)).max_by_key(|&s| (s == 0, g.p[q].slots[s].etotal)).map(own_code)
                    }
                    (Effect::Devolve { .. }, 1) => {
                        // the opponent's highest-Stage Pokémon (most cards under it), Active first on ties
                        legal
                            .iter()
                            .filter_map(|a| if let Action::PickSlot(c) = *a { Some(c) } else { None })
                            .max_by_key(|&c| {
                                let t = if c >> 4 == 0 { q } else { o };
                                let sl = &g.p[t].slots[(c & 15) as usize];
                                (sl.depth, sl.damage, (c & 15) == 0)
                            })
                            .map(Action::PickSlot)
                    }
                    (Effect::MoveAttackerEnergyToBench, 2) => {
                        // the Benched Pokémon that can use it least
                        (1..g.p[o].n as usize).filter(|&s| legal.contains(&opp_code(s))).min_by_key(|&s| pool.card(g.p[o].slots[s].top()).attacks.iter().map(|a| a.damage).max().unwrap_or(0)).map(opp_code)
                    }
                    _ => None,
                }
            }
        }
        ChoiceKind::PickCard => {
            let (zone, lo, hi) = g.choice_region();
            let in_zone = || zone[lo..hi].iter().copied().filter(|&c| legal.contains(&Action::Pick(c)));
            if ch.purpose == Purpose::TrainerCost {
                hint_pay_discard(pool, g.p[q].hand.as_slice(), |c| legal.contains(&Action::Pick(c))).map(Action::Pick)
            } else {
                match eff {
                    Some(e) if e.is_search() && is_attack_list(ch.eff.list) && !matches!(e, Effect::Search { from: Src::Hand | Src::OppHand, .. }) => {

                        // in-attack search: the old auto-pick (best value; never stops early)
                        Some(in_zone().max_by_key(|&c| hint_search_score(pool, g, q, c)).map(Action::Pick).unwrap_or(Action::StopPick))
                    }
                    Some(Effect::RecoverPokemon { .. }) => in_zone().max_by_key(|&c| pool.card(c).stage).map(Action::Pick),
                    Some(&Effect::DiscardFromHand { min_to_draw, .. }) => {
                        // X-count discards: stop once the attack KOs; otherwise discard only what is required,
                        // unless a "draw for each" follows
                        let effs = Game::effect_list(pool, ch.eff.card, ch.eff.list);
                        let draws = effs.iter().skip(ch.eff.idx as usize + 1).any(|e| matches!(e, Effect::DrawX { .. }));
                        let stop_ok = legal.contains(&Action::StopPick);
                        match hint_x_stop(pool, g, q, ch.eff, ch.picked) {
                            Some(true) if stop_ok => Some(Action::StopPick),
                            Some(_) => in_zone().next().map(Action::Pick),
                            None if stop_ok && !draws && ch.picked >= ch.min && (min_to_draw.is_some() || ch.min < ch.picked + ch.left) => Some(Action::StopPick),
                            None => hint_pay_discard(pool, g.p[q].hand.as_slice(), |c| legal.contains(&Action::Pick(c))).map(Action::Pick),
                        }
                    }
                    Some(Effect::DiscardTo { .. } | Effect::OppDiscardFromHand { .. }) => hint_pay_discard(pool, g.p[q].hand.as_slice(), |c| legal.contains(&Action::Pick(c))).map(Action::Pick),
                    Some(Effect::Search { from: Src::OppHand, .. }) => {
                        // the opponent's most valuable card
                        in_zone().max_by_key(|&c| hint_search_score(pool, g, o, c)).map(Action::Pick)
                    }
                    Some(Effect::Search { from: Src::Hand, .. }) => hint_pay_discard(pool, g.p[q].hand.as_slice(), |c| legal.contains(&Action::Pick(c))).map(Action::Pick),
                    Some(
                        Effect::RecoverEnergy { .. }
                        | Effect::BenchFromDiscard { .. }
                        | Effect::AttachFromHand { .. }
                        | Effect::RareCandy

                        | Effect::AccelFromDeck { .. }
                        | Effect::AccelFromDiscard { .. },
                    ) => in_zone().next().map(Action::Pick),
                    Some(Effect::OppDiscardTo { .. }) => hint_pay_discard(pool, g.p[q].hand.as_slice(), |c| legal.contains(&Action::Pick(c))).map(Action::Pick),
                    _ => None,
                }
            }
        }
    };
    match a {
        Some(a) if legal.contains(&a) => Some(a),
        Some(_) => first_legal(),
        None => None,
    }
}

pub fn heuristic_pick(pool: &Pool, g: &Game, legal: &[Action], rng: &mut Rng, eps: f32) -> Action {
    if legal.len() == 1 {
        return legal[0];
    }
    if eps > 0.0 && rng.f32() < eps {
        return legal[rng.below(legal.len() as u32) as usize];
    }
    if let Phase::Choose(_) = g.phase {
        if let Some(a) = hint_choice(pool, g, legal) {
            return a;
        }
    }
    let mut best = legal[0];
    let mut bv = f32::MIN;
    for &a in legal {
        let v = score_move(pool, g, a) + rng.f32() * 0.001;
        if v > bv {
            bv = v;
            best = a;
        }
    }
    best
}

pub struct HeuristicAgent {
    pub rng: Rng,
    pub eps: f32,
}
impl Agent for HeuristicAgent {
    fn act(&mut self, pool: &Pool, g: &Game, legal: &[Action]) -> Action {
        heuristic_pick(pool, g, legal, &mut self.rng, self.eps)
    }
}

// ----------------------------------------------------------------- evaluation

/// Static evaluation from `me`'s point of view (roughly "points"; ±1e6 = won/lost).
pub fn evaluate(pool: &Pool, g: &Game, me: usize) -> f32 {
    // ---- R5 P4 ----
    if g.is_over() {
        return if g.winner == me as u8 {
            1e6
        } else if g.winner == DRAW {
            0.0
        } else {
            -1e6
        };
    }
    let side = |q: usize| -> f32 {
        let pl = &g.p[q];
        let mut v = (6 - pl.prizes.len()) as f32 * 120.0; // prizes taken
        for (i, s) in pl.in_play().iter().enumerate() {
            let d = pool.card(s.top());
            let hp_left = max_hp(pool, s) as f32 - s.damage as f32;
            v += hp_left * 0.25 + s.etotal as f32 * 14.0 + d.stage as f32 * 18.0 + 15.0;
            if i == 0 && !pl.need_active {
                v += best_attack_damage(pool, g, q, 0, true) * 0.35;
            }
            if s.tool != NONE {
                v += 8.0;
            }
            // ---- FINAL C ---- a second Tool (Multi Adapter)
            if s.tool2 != NONE {
                v += 8.0;
            }
        }
        v += (pl.hand.len().min(10)) as f32 * 4.0;
        if pl.deck.len() < 6 {
            v -= (6 - pl.deck.len()) as f32 * 15.0;
        }
        if pl.status != 0 {
            v -= 12.0;
        }
        v
    };
    side(me) - side(1 - me)
}

#[inline]
fn to_prob(v: f32) -> f32 {
    1.0 / (1.0 + (-v / 150.0).exp())
}

/// Play with the heuristic policy until turn `t` is over.
fn finish_turn(pool: &Pool, s: &mut Game, t: u16, rng: &mut Rng, list: &mut ActList) {
    let mut guard = 0;
    while !s.is_over() && s.turn == t && guard < 200 {
        s.legal(pool, list);
        if list.n == 0 {
            break;
        }
        let a = heuristic_pick(pool, s, list.as_slice(), rng, 0.0);
        s.step(pool, a);
        guard += 1;
    }
}

pub struct GreedyAgent {
    pub rng: Rng,
    pub worlds: u32,
    pub model: Worlds,
}
impl Agent for GreedyAgent {
    fn wants_info(&self) -> bool {
        self.model.model.is_some()
    }
    fn act(&mut self, pool: &Pool, g: &Game, legal: &[Action]) -> Action {
        if legal.len() == 1 {
            return legal[0];
        }
        if !matches!(g.phase, Phase::Main | Phase::Choose(_)) || g.turn == 0 {
            return heuristic_pick(pool, g, legal, &mut self.rng, 0.0);
        }
        let me = g.actor();
        let mut list = ActList::new();
        self.model.prepare(g, me);
        let seeds: Vec<u64> = (0..self.worlds).map(|_| self.rng.next()).collect();
        let mut best = legal[0];
        let mut bv = f32::MIN;
        for &a in legal {
            let mut tot = 0.0;
            for &sd in &seeds {
                let mut s = self.model.sample(pool, g, me, sd);
                let t = g.turn;
                s.step(pool, a);
                // finish my turn, then let the opponent reply with the heuristic, then score:
                // every move is judged at the same point (start of my next turn)
                finish_turn(pool, &mut s, t, &mut self.rng, &mut list);
                if g.phase != Phase::Setup(0) && g.phase != Phase::Setup(1) {
                    finish_turn(pool, &mut s, t + 1, &mut self.rng, &mut list);
                }
                tot += evaluate(pool, &s, me);
            }
            tot += heuristic_score(pool, g, a) * 0.01; // tie-break toward sensible order
            if std::env::var_os("PTCG_DEBUG").is_some() {
                eprintln!("    t{} {:<45} {:>9.1}", g.turn, g.describe(pool, a), tot / self.worlds as f32);
            }
            if tot > bv {
                bv = tot;
                best = a;
            }
        }
        best
    }
}

// ----------------------------------------------------------------------- MCTS

pub struct MctsAgent {
    pub rng: Rng,
    pub iters: u32,
    pub c: f32,
    pub depth: u16,
    pub model: Worlds,
}

pub fn rollout(pool: &Pool, s: &mut Game, me: usize, rng: &mut Rng, depth: u16, list: &mut ActList) -> f32 {
    let stop = s.turn + depth;
    let mut guard = 0;
    while !s.is_over() && s.turn < stop && guard < 3000 {
        s.legal(pool, list);
        if list.n == 0 {
            break;
        }
        let a = heuristic_pick(pool, s, list.as_slice(), rng, 0.08);
        s.step(pool, a);
        guard += 1;
    }
    if s.is_over() {
        return if s.winner == me as u8 {
            1.0
        } else if s.winner == DRAW {
            0.5
        } else {
            0.0
        };
    }
    to_prob(evaluate(pool, s, me))
}

impl Agent for MctsAgent {
    fn wants_info(&self) -> bool {
        self.model.model.is_some()
    }
    fn act(&mut self, pool: &Pool, g: &Game, legal: &[Action]) -> Action {
        let k = legal.len();
        if k == 1 {
            return legal[0];
        }
        if g.turn == 0 {
            return heuristic_pick(pool, g, legal, &mut self.rng, 0.0);
        }
        let me = g.actor();
        self.model.prepare(g, me);
        let mut n = vec![0u32; k];
        let mut w = vec![0f32; k];
        let mut list = ActList::new();
        // heuristic prior: try the heuristic's favourite first, it breaks ties
        let prior: Vec<f32> = legal.iter().map(|&a| heuristic_score(pool, g, a)).collect();
        for it in 0..self.iters.max(k as u32) {
            let i = if (it as usize) < k {
                it as usize
            } else {
                let ln = ((it + 1) as f32).ln();
                let mut bi = 0;
                let mut bv = f32::MIN;
                for j in 0..k {
                    let v = w[j] / n[j] as f32 + self.c * (ln / n[j] as f32).sqrt() + prior[j] * 1e-4;
                    if v > bv {
                        bv = v;
                        bi = j;
                    }
                }
                bi
            };
            let mut s = self.model.sample(pool, g, me, self.rng.next());
            s.step(pool, legal[i]);
            let r = rollout(pool, &mut s, me, &mut self.rng, self.depth, &mut list);
            n[i] += 1;
            w[i] += r;
        }
        let mut bi = 0;
        for j in 1..k {
            if n[j] > n[bi] || (n[j] == n[bi] && w[j] > w[bi]) {
                bi = j;
            }
        }
        legal[bi]
    }
}

// ----------------------------------------------------------------------- games

pub struct GameResult {
    pub winner: u8,
    pub turns: u16,
    pub decisions: u32,
}

pub fn play_game(pool: &Pool, d0: &[u16], d1: &[u16], a0: &mut dyn Agent, a1: &mut dyn Agent, seed: u64) -> GameResult {
    let mut g = Game::new(pool, d0, d1, seed);
    if a0.wants_info() || a1.wants_info() {
        g.track_info = true;
        g.update_info();
    }
    let mut list = ActList::new();
    let mut decisions = 0u32;

    while !g.is_over() && decisions < 20_000 {
        g.legal(pool, &mut list);
        if list.n == 0 {
            break;
        }
        let a = if g.actor() == 0 { a0.act(pool, &g, list.as_slice()) } else { a1.act(pool, &g, list.as_slice()) };
        g.step(pool, a);
        decisions += 1;
    }
    let winner = if g.is_over() { g.winner } else { DRAW };
    GameResult { winner, turns: g.turn, decisions }
}
