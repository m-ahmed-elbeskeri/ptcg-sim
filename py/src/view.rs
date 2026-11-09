//! Human-play view (`py/python/play/`): a JSON-able picture of everything ONE seat may see, plus its legal
//! actions with readable descriptions. Additive: nothing here changes `observe()` / `step()` (the only touch
//! to `Env` is the opt-in `keep_final` snapshot of a finished game, off by default).
//!
//! Visibility follows the observation encoder (`encode.rs`) and `Game::fixed_hidden`:
//! - both players' Pokémon in play, attached cards, discard piles, the Stadium, the in-flight Trainer and a
//!   pending card are public;
//! - own hand: full; own deck: count + the cards whose position the seat knows (`known_top` / `known_bottom`);
//! - opponent hand: count + the cards the seat has seen (`known_hand`, or the whole hand while picking from it);
//! - opponent deck: count + positions the seat peeked at (Final B `peek_*`, still in place);
//! - Prizes: count + face-up Prizes (`prize_up`) and opponent Prizes the seat looked at (`pz_seen`);
//! - the region the seat's current pick looks at, and held cards (encoder rules).
//!
//! `view_leak_check` verifies it: the view must not change when the seat's hidden cards are re-dealt
//! (`Game::determinize`), like `VecEnv.leak_check` for the tokens.

use crate::encode::{verb, VERB_NAMES};
use crate::VecEnv;
use ptcg::cards::{Kind, Pool, Src, Target, ALL_TYPES, N_TYPES};
use ptcg::state::*;
use pyo3::exceptions::{PyIndexError, PyValueError};
use pyo3::prelude::*;
use serde_json::{json, Value};

fn card(pool: &Pool, c: u16) -> Value {
    if c == NONE {
        Value::Null
    } else {
        json!({"id": c, "name": pool.card(c).name})
    }
}

fn cards(pool: &Pool, cs: &[u16]) -> Value {
    Value::Array(cs.iter().map(|&c| card(pool, c)).collect())
}

/// Cards as a multiset sorted by (name, id): hides the order of the zone.
fn sorted(pool: &Pool, cs: &[u16]) -> Value {
    let mut v: Vec<u16> = cs.to_vec();
    v.sort_by(|&a, &b| pool.card(a).name.cmp(&pool.card(b).name).then(a.cmp(&b)));
    cards(pool, &v)
}

fn type_name(t: usize) -> String {
    format!("{:?}", ALL_TYPES[t])
}

fn cost_list(cost: &[u8; N_TYPES]) -> Value {
    let mut v = Vec::new();
    // coloured symbols first, Colorless last (as printed)
    for t in 0..N_TYPES {
        for _ in 0..cost[t] {
            v.push(Value::String(type_name(t)));
        }
    }
    Value::Array(v)
}

const STATUS_NAMES: [&str; 5] = ["Poisoned", "Burned", "Asleep", "Paralyzed", "Confused"];

fn kind_name(k: Kind) -> &'static str {
    match k {
        Kind::Pokemon => "Pokemon",
        Kind::Item => "Item",
        Kind::Supporter => "Supporter",
        Kind::Tool => "Tool",
        Kind::Stadium => "Stadium",
        Kind::Energy => "Energy",
    }
}

fn zone_name(z: Src, mine: bool) -> &'static str {
    match (z, mine) {
        (Src::Deck | Src::OppDeck, true) => "your deck",
        (Src::Deck | Src::OppDeck, false) => "the opponent's deck",
        (Src::Discard | Src::OppDiscard, true) => "your discard pile",
        (Src::Discard | Src::OppDiscard, false) => "the opponent's discard pile",
        (Src::Top | Src::OppTop, true) => "the top of your deck",
        (Src::Top | Src::OppTop, false) => "the top of the opponent's deck",
        (Src::Bottom, true) => "the bottom of your deck",
        (Src::Bottom, false) => "the bottom of the opponent's deck",
        (Src::Hand | Src::OppHand, true) => "your hand",
        (Src::Hand | Src::OppHand, false) => "the opponent's hand",
    }
}

/// What the effect at `eff` is: "Ultra Ball", "Pidgeot ex's ability Quick Search", "Charizard ex's attack Burning Darkness".
fn effect_name(pool: &Pool, eff: EffRef) -> Option<String> {
    if eff.card == NONE {
        return None;
    }
    let d = pool.card(eff.card);
    Some(match eff.list {
        0 => d.name.clone(),
        1 => format!("{}'s ability {}", d.name, d.ability.as_ref().map_or("?", |a| a.name.as_str())),
        2 => format!("{} (on attach)", d.name),
        n => format!("{}'s attack {}", d.name, d.attacks.get(n as usize - 3).map_or("?", |a| a.name.as_str())),
    })
}

/// The prompt of `me`'s current decision (only while `me` acts).
fn prompt(pool: &Pool, g: &Game, me: usize) -> Value {
    let ch = &g.choice;
    let (kind, text) = match g.phase {
        Phase::Setup(_) => ("setup", "Set up: choose your Active Pokémon, then Bench Basic Pokémon, then finish setup.".to_string()),
        Phase::Promote(_) => ("promote", "Choose a Pokémon to move to your Active Spot.".to_string()),
        Phase::Main => {
            if g.attack_only {
                ("main", "You may attack again or end your turn.".to_string())
            } else {
                ("main", "Your turn: play cards, use abilities, attack or end your turn.".to_string())
            }
        }
        Phase::Choose(_) => {
            let mine = ch.who as usize == me;
            let what = match ch.purpose {
                Purpose::RetreatPay => format!("Pay the Retreat Cost: discard Energy ({} more unit(s) owed).", ch.left),
                Purpose::TrainerCost => "Discard card(s) from your hand to play the Trainer.".to_string(),
                Purpose::MulliganDraw => "Your opponent mulliganed: draw up to that many extra cards?".to_string(),
                Purpose::AttachRecipient => format!(
                    "Choose the Pokémon to attach {} to.",
                    if ch.pending == NONE { "the card".to_string() } else { pool.card(ch.pending).name.clone() }
                ),
                Purpose::BenchDiscard => "Your Bench is over its size: discard 1 of your Benched Pokémon.".to_string(),
                Purpose::KoToYes => "Put the Knocked Out Pokémon's cards into your hand instead of the discard pile?".to_string(),
                Purpose::ToolExcess => "This Pokémon may have only 1 Pokémon Tool: choose the one to discard.".to_string(),
                Purpose::RunYesNo => "Use this effect?".to_string(),
                Purpose::Effect => match ch.kind {
                    ChoiceKind::PickCard => format!("Choose a card from {} ({} pick(s) left, at least {}).", zone_name(ch.zone, mine), ch.left, ch.min.saturating_sub(ch.picked)),
                    ChoiceKind::PickSlot => {
                        let side = match ch.sides & 3 {
                            1 => "your",
                            2 => "the opponent's",
                            _ => "a",
                        };
                        format!("Choose {} Pokémon{}.", side, if ch.lo == 1 { " (Bench only)" } else { "" })
                    }
                    ChoiceKind::PickEnergy => "Choose an attached card.".to_string(),
                    ChoiceKind::YesNo => "Yes or no?".to_string(),
                    ChoiceKind::PickAmount => format!("Choose a number from {} to {}.", ch.lo, ch.lo as u16 + ch.n_opts.saturating_sub(1) as u16),
                    ChoiceKind::PickOpt => format!("Choose one of {} options.", ch.n_opts),
                },
            };
            let src = effect_name(pool, ch.eff);
            return json!({
                "kind": "choice",
                "choice_kind": format!("{:?}", ch.kind),
                "purpose": format!("{:?}", ch.purpose),
                "source": src,
                "text": match &src { Some(s) => format!("{s}: {what}"), None => what },
                "left": ch.left, "min": ch.min, "picked": ch.picked,
                "pending": card(pool, if ch.pending == NONE { NONE } else { ch.pending }),
            });
        }
        Phase::Over => ("over", "The game is over.".to_string()),
    };
    json!({"kind": kind, "text": text})
}

fn slot_view(pool: &Pool, g: &Game, q: usize, s: usize, legal: Option<&[Action]>) -> Value {
    let pl = &g.p[q];
    let sl = &pl.slots[s];
    let top = sl.top();
    let d = pool.card(top);
    let active = s == 0 && !pl.need_active;
    let hp = g.hp(pool, q, s);
    let rc = g.retreat_cost_of(pool, q, sl);
    let turn = g.turn;
    let can = |a: Action| legal.map_or(false, |l| l.contains(&a));
    let attacks: Vec<Value> = d
        .attacks
        .iter()
        .enumerate()
        .map(|(i, a)| {
            json!({
                "name": a.name, "cost": cost_list(&a.cost), "damage": a.damage,
                "missing": g.attack_missing(pool, q, s, i),
                "usable": active && can(Action::Attack(i as u8)),
            })
        })
        .collect();
    let ability = d.ability.as_ref().map(|a| {
        json!({
            "name": a.name,
            "used": sl.ability_turn == turn && turn != 0,
            "usable": can(Action::Ability(s as u8)),
        })
    });
    let mut energy: Vec<u16> = sl.energy[..sl.n_energy as usize].to_vec();
    energy.retain(|&c| c != NONE);
    let units: serde_json::Map<String, Value> = (0..N_TYPES).filter(|&t| sl.ecount[t] > 0).map(|t| (type_name(t), json!(sl.ecount[t]))).collect();
    let status: Vec<&str> = if active { (0..5).filter(|&i| pl.status & (1 << i) != 0).map(|i| STATUS_NAMES[i]).collect() } else { vec![] };
    let mut flags: Vec<&str> = Vec::new();
    if sl.entered == turn && turn != 0 {
        flags.push("new this turn");
    }
    if sl.no_attack_turn >= turn && sl.no_attack_turn != 0 {
        flags.push("can't attack");
    }
    if sl.no_retreat_turn >= turn && sl.no_retreat_turn != 0 {
        flags.push("can't retreat");
    }
    if sl.shield_turn >= turn && sl.shield_turn != 0 {
        flags.push("shielded");
    }
    if sl.reduce_turn >= turn && sl.reduce_turn != 0 {
        flags.push("takes less damage");
    }
    if sl.weaken_turn >= turn && sl.weaken_turn != 0 {
        flags.push("attacks weakened");
    }
    let d_ = sl.depth as usize;
    json!({
        "slot": s,
        "active": active,
        "card": card(pool, top),
        "under": cards(pool, &sl.stack[..d_.saturating_sub(1)]),
        "stage": d.stage,
        "type": format!("{:?}", d.ptype),
        "hp": hp,
        "damage": sl.damage,
        "hp_left": hp.saturating_sub(sl.damage),
        "energy": cards(pool, &energy),
        "units": units,
        "units_any": sl.eany,
        "tools": cards(pool, &sl.tools().iter().copied().filter(|&c| c != NONE).collect::<Vec<_>>()),
        "status": status,
        "retreat": if rc == u8::MAX { Value::Null } else { json!(rc) },
        "weakness": d.weakness.map(|t| format!("{t:?}")),
        "resistance": d.resistance.map(|t| format!("{t:?}")),
        "prizes": d.prizes,
        "ex": d.ex,
        "attacks": attacks,
        "ability": ability,
        "flags": flags,
    })
}

fn player_view(pool: &Pool, g: &Game, me: usize, q: usize, legal: Option<&[Action]>) -> Value {
    let pl = &g.p[q];
    let mine = q == me;
    let fx = g.fixed_hidden(me, q);
    let turn = g.turn;
    // hand
    let (hand, hand_known) = if mine {
        (cards(pool, pl.hand.as_slice()), Value::Array(vec![]))
    } else {
        let known: Vec<u16> = (0..pl.hand.len()).filter(|&i| fx.hand & (1 << i) != 0).map(|i| pl.hand.c[i]).collect();
        (Value::Null, sorted(pool, &known))
    };
    // deck cards whose position the seat knows (index 0 = top)
    let len = pl.deck.len();
    let mut deck_known = Vec::new();
    if mine {
        let kt = (pl.known_top as usize).min(len);
        let kb = (pl.known_bottom as usize).min(len - kt);
        for i in 0..kt {
            deck_known.push(json!({"from_top": i, "card": card(pool, pl.deck.c[len - 1 - i])}));
        }
        for i in 0..kb {
            deck_known.push(json!({"from_top": len - 1 - i, "card": card(pool, pl.deck.c[i])}));
        }
    } else {
        let ob = &g.p[me];
        for i in (0..ob.peek_n as usize).rev() {
            let pos = ob.peek_lo as usize + i;
            if pos < len && pl.deck.c[pos] == ob.peek_c[i] {
                deck_known.push(json!({"from_top": len - 1 - pos, "card": card(pool, pl.deck.c[pos])}));
            }
        }
    }
    // Prizes: face up or looked at
    let prizes_known: Vec<Value> =
        (0..pl.prizes.len()).filter(|&k| fx.prizes & (1 << k) != 0).map(|k| json!({"pos": k, "card": card(pool, pl.prizes.c[k]), "face_up": pl.prize_up & (1 << k) != 0})).collect();
    let pokemon: Vec<Value> = (0..pl.n as usize).map(|s| slot_view(pool, g, q, s, if mine { legal } else { None })).collect();
    json!({
        "seat": q,
        "you": mine,
        "pokemon": pokemon,
        "need_active": pl.need_active,
        "hand_count": pl.hand.len(),
        "hand": hand,
        "hand_known": hand_known,
        "deck_count": len,
        "deck_known": deck_known,
        "prizes_left": pl.prizes.len(),
        "prizes_known": prizes_known,
        "discard": cards(pool, pl.discard.as_slice()),
        "status": (0..5).filter(|&i| pl.status & (1 << i) != 0).map(|i| STATUS_NAMES[i]).collect::<Vec<_>>(),
        "went_first": g.first as usize == q,
        "supporter_played": pl.supporter,
        "supporter_card": if pl.supporter { card(pool, pl.supporter_card) } else { Value::Null },
        "energy_attached": pl.attached,
        "retreated": pl.retreated,
        "stadium_played": pl.stadium_played,
        "item_locked": turn > 0 && pl.item_lock_turn == turn,
        "ko_last_turn": pl.ko_last_turn,
        "mulligans_pending": g.mull_pend[q],
    })
}

/// Structured fields of one legal action of the acting seat `me` (for direct manipulation in the UI):
/// `hand` (index in `me`'s hand) + `card` (its id), the target Pokémon as `side` ("you" / "opp") + `slot`,
/// `attack` (index into the attacker's attacks) + `attacker` (card id), Trainer `mode`, `opt` / `amount` of a
/// PickOpt, and `card` of a Pick. Only names what `describe()` already names (no hidden information).
fn act_fields(pool: &Pool, g: &Game, me: usize, a: Action) -> Value {
    let pl = &g.p[me];
    let hc = |h: u8| pl.hand.c.get(h as usize).copied().unwrap_or(NONE);
    let hand = |h: u8| json!({"hand": h, "card": hc(h)});
    let own = |s: u8| json!({"side": "you", "slot": s});
    let both = |h: u8, side: &str, s: u8| json!({"hand": h, "card": hc(h), "side": side, "slot": s});
    match a {
        Action::SetupActive(h) | Action::SetupBench(h) | Action::PlayBasic(h) | Action::HandAbility(h) => hand(h),
        Action::Evolve(h, s) | Action::Attach(h, s) => both(h, "you", s),
        Action::Trainer(h, tm) => {
            let c = hc(h);
            if c == NONE {
                return hand(h);
            }
            let d = pool.card(c);
            let (t, m) = (tm & 31, (tm >> 5) as usize);
            let target = if d.modes.is_empty() { d.target } else { d.mode_targets[m.min(d.modes.len() - 1)] };
            let mut v = match target {
                Target::None => hand(h),
                Target::OppBench | Target::OppWithEnergy | Target::OppToolOrSpecial => both(h, "opp", t),
                _ => both(h, "you", t),
            };
            if !d.modes.is_empty() {
                v["mode"] = json!(m);
            }
            v
        }
        Action::Ability(s) | Action::Retreat(s) | Action::Promote(s) | Action::DiscardFossil(s) => own(s),
        Action::Attack(i) => {
            let (c, k) = g.attack_of(i);
            json!({"attack": k, "attacker": if c == NONE { Value::Null } else { json!(c) }})
        }
        Action::Pick(c) => json!({"card": c}),
        Action::PickSlot(code) => json!({"side": if code >> 4 == 0 { "you" } else { "opp" }, "slot": code & 15}),
        Action::PickOpt(k) => {
            let mut v = json!({"opt": k});
            if g.choice.kind == ChoiceKind::PickAmount {
                v["amount"] = json!(g.choice.lo as u16 + k as u16);
            }
            v
        }
        _ => json!({}),
    }
}

/// The view of seat `me` (see the module doc). `legal`: the legal actions when `me` acts (`max_actions`
/// first ones are offered), else empty.
pub fn view(pool: &Pool, g: &Game, me: usize, legal: &[Action], max_actions: usize) -> Value {
    let op = 1 - me;
    let acting = !g.is_over() && g.actor() == me;
    let legal_me: Option<&[Action]> = if acting { Some(legal) } else { None };
    let ch = &g.choice;
    let choosing = g.phase == Phase::Choose(me as u8);
    // what the current pick lets me look at (encode.rs rules)
    let mut looking = Value::Null;
    if choosing && ch.kind == ChoiceKind::PickCard {
        let who = ch.who as usize;
        let show = match ch.zone {
            Src::Deck | Src::Top | Src::Bottom | Src::OppDeck | Src::OppTop => true,
            Src::Hand | Src::OppHand => who != me,
            Src::Discard | Src::OppDiscard => false,
        };
        if show {
            let (z, lo, hi) = g.choice_region();
            let cs = match ch.zone {
                // a window of the deck: its order (top first) is known
                Src::Top | Src::OppTop => {
                    let mut v: Vec<u16> = z[lo..hi].to_vec();
                    v.reverse();
                    cards(pool, &v)
                }
                Src::Bottom => cards(pool, &z[lo..hi]),
                _ => sorted(pool, &z[lo..hi]),
            };
            looking = json!({"owner_you": who == me, "zone": zone_name(ch.zone, who == me), "cards": cs});
        }
    }
    let mut held = Value::Null;
    if matches!(g.phase, Phase::Choose(_)) && g.n_hold > 0 {
        let who = ch.who as usize;
        let seen = ch.zone == Src::Discard || (ch.zone == Src::Hand && g.actor() != who);
        if who == me || seen {
            held = json!({"owner_you": who == me, "cards": cards(pool, &g.hold[..g.n_hold as usize])});
        }
    }
    let actions: Vec<Value> = if acting {
        legal
            .iter()
            .take(max_actions)
            .enumerate()
            .map(|(i, &a)| {
                let mut v = json!({"i": i, "text": g.describe(pool, a), "verb": VERB_NAMES[verb(&a) as usize]});
                if let (Value::Object(m), Value::Object(x)) = (&mut v, act_fields(pool, g, me, a)) {
                    m.extend(x);
                }
                v
            })
            .collect()
    } else {
        vec![]
    };
    let phase = match g.phase {
        Phase::Setup(_) => "setup",
        Phase::Main => "main",
        Phase::Promote(_) => "promote",
        Phase::Choose(_) => "choose",
        Phase::Over => "over",
    };
    json!({
        "seat": me,
        "turn": g.turn,
        "max_turns": g.max_turns,
        "phase": phase,
        "your_turn": g.cur as usize == me,
        "you_act": acting,
        "actor": g.actor(),
        "first": g.first,
        "over": g.is_over(),
        "winner": if g.is_over() { json!(g.winner) } else { Value::Null },
        "stadium": if g.stadium == NONE { Value::Null } else { json!({"card": card(pool, g.stadium), "yours": g.stadium_owner as usize == me}) },
        "in_flight": card(pool, g.in_flight),
        "pending": if matches!(g.phase, Phase::Choose(_)) { card(pool, ch.pending) } else { Value::Null },
        "attacking": if g.atk.active { card(pool, g.atk.card) } else { Value::Null },
        "looking_at": looking,
        "held": held,
        "prompt": if acting { prompt(pool, g, me) } else { json!({"kind": "wait", "text": "Opponent is deciding."}) },
        "you": player_view(pool, g, me, me, legal_me),
        "opp": player_view(pool, g, me, op, None),
        "actions": actions,
        "n_legal": legal.len(),
    })
}

/// Why a finished game ended (public information): "prizes", "no_pokemon", "deck_out", "turn_limit", "other".
pub fn end_reason(g: &Game) -> &'static str {
    if !g.is_over() {
        return "not_over";
    }
    if g.winner == DRAW {
        return if g.turn > g.max_turns { "turn_limit" } else { "draw" };
    }
    let w = g.winner as usize;
    let l = 1 - w;
    if g.p[w].prizes.is_empty() {
        "prizes"
    } else if g.p[l].n == 0 {
        "no_pokemon"
    } else if g.p[l].deck.is_empty() && g.cur as usize == l {
        "deck_out"
    } else {
        "effect"
    }
}

fn card_meta(pool: &Pool, id: u16) -> Value {
    let d = pool.card(id);
    json!({
        "id": id, "key": d.key, "name": d.name, "kind": kind_name(d.kind), "stage": d.stage, "hp": d.hp,
        "type": format!("{:?}", d.ptype), "retreat": d.retreat, "prizes": d.prizes, "ex": d.ex,
        "weakness": d.weakness.map(|t| format!("{t:?}")), "resistance": d.resistance.map(|t| format!("{t:?}")),
        "attacks": d.attacks.iter().map(|a| json!({"name": a.name, "cost": cost_list(&a.cost), "damage": a.damage})).collect::<Vec<_>>(),
        "ability": d.ability.as_ref().map(|a| a.name.clone()),
    })
}

/// view(env, i, seat=None, final_=False) -> JSON str: seat's view of env i (default: the acting seat).
/// final_=True: the last finished game of env i (needs `keep_final(env, True)` before it ended), with
/// "end_reason" added; None if there is none.
#[pyfunction]
#[pyo3(signature = (env, i, seat=None, final_=false))]
fn view_json(env: &Bound<'_, VecEnv>, i: usize, seat: Option<usize>, final_: bool) -> PyResult<Option<String>> {
    let e = env.borrow();
    if i >= e.envs.len() {
        return Err(PyIndexError::new_err("env out of range"));
    }
    if seat.map_or(false, |s| s > 1) {
        return Err(PyValueError::new_err("seat must be 0 or 1"));
    }
    let x = &e.envs[i];
    let pool = &e.sh.pool;
    if final_ {
        let Some(g) = x.last.as_deref() else { return Ok(None) };
        let me = seat.unwrap_or(0);
        let mut v = view(pool, g, me, &[], 0);
        v["end_reason"] = json!(end_reason(g));
        v["decisions_capped"] = json!(!g.is_over());
        return Ok(Some(v.to_string()));
    }
    let me = seat.unwrap_or_else(|| x.g.actor());
    Ok(Some(view(pool, &x.g, me, x.legal.as_slice(), e.max_actions).to_string()))
}

/// keep_final(env, on): from now on each env keeps a copy of its last finished game (for `view_json(final_=True)`).
#[pyfunction]
fn keep_final(env: &Bound<'_, VecEnv>, on: bool) {
    let mut e = env.borrow_mut();
    for x in e.envs.iter_mut() {
        x.keep_last = on;
        if !on {
            x.last = None;
        }
    }
}

/// Static card metadata of every pool card (JSON str list): id, key (printing id such as "sv8-57"), name, kind, …
#[pyfunction]
fn cards_json(env: &Bound<'_, VecEnv>) -> String {
    let e = env.borrow();
    let pool = &e.sh.pool;
    Value::Array((0..pool.len() as u16).map(|i| card_meta(pool, i)).collect()).to_string()
}

/// view_leak_check(env, samples=4, seat=None) -> envs whose view changed when the seat's hidden cards were
/// re-dealt (`Game::determinize`, as `leak_check`); should be 0. seat None = the acting seat; 0/1 = that seat in
/// every env (the non-acting seat's view, legal actions excluded). Nothing changes in the envs.
#[pyfunction]
#[pyo3(signature = (env, samples=4, seat=None, seed=0))]
fn view_leak_check(env: &Bound<'_, VecEnv>, samples: usize, seat: Option<usize>, seed: u64) -> usize {
    let e = env.borrow();
    let pool = &e.sh.pool;
    let mut bad = 0;
    let mut legal = ActList::new();
    for (ei, x) in e.envs.iter().enumerate() {
        let me = seat.unwrap_or_else(|| x.g.actor());
        x.g.legal(pool, &mut legal);
        let la: &[Action] = if x.g.actor() == me { legal.as_slice() } else { &[] };
        let v0 = view(pool, &x.g, me, la, e.max_actions).to_string();
        for k in 0..samples {
            let g2 = x.g.determinize(me, ptcg::rng::mix(seed, ei as u64, k as u64));
            let mut l2 = ActList::new();
            g2.legal(pool, &mut l2);
            let lb: &[Action] = if g2.actor() == me { l2.as_slice() } else { &[] };
            let v1 = view(pool, &g2, me, lb, e.max_actions).to_string();
            if v1 != v0 {
                if std::env::var("PTCG_VIEW_DEBUG").is_ok() {
                    eprintln!("view leak env {ei} seat {me}:\n{v0}\n{v1}");
                }
                bad += 1;
                break;
            }
        }
    }
    bad
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(view_json, m)?)?;
    m.add_function(wrap_pyfunction!(keep_final, m)?)?;
    m.add_function(wrap_pyfunction!(cards_json, m)?)?;
    m.add_function(wrap_pyfunction!(view_leak_check, m)?)?;
    Ok(())
}
