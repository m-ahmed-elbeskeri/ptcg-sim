//! Round-1 features (data/effects/todo/FEATURES.md): F01 F02 F03 F04 F10 F17 F28.
//! Round-2 features: F05 F06 F07 F11 F12 F13 F14 F15 F16 F29 (second half of the file).
//! Round-3 features: F18 F19 F09 F08 F24 F20 F21 F23 F22 (synthetic pool `SYN3`).
//! Round-4 features: F25 F26 F27 (end of the file, synthetic pool `SYN4`).

use ptcg::bots::{hint_choice, play_game, AgentKind};
use ptcg::cards::*;
use ptcg::deck;
use ptcg::rng::Rng;
use ptcg::state::*;

// ------------------------------------------------------------------ helpers

/// A small synthetic pool for engine-mechanics tests.
const SYN: &str = r#"[
 {"name":"Fire Energy","kind":"Energy","basic":true,"provides":["Fire"]},
 {"name":"Grass Energy","kind":"Energy","basic":true,"provides":["Grass"]},
 {"name":"Psychic Energy","kind":"Energy","basic":true,"provides":["Psychic"]},
 {"name":"Double Turbo","kind":"Energy","provides":["Colorless","Colorless"]},
 {"name":"Mon","kind":"Pokemon","hp":100,"type":"Fire","retreat":2,"attacks":[{"name":"Hit","cost":[],"damage":30}]},
 {"name":"Wall","kind":"Pokemon","hp":300,"type":"Water","retreat":1,"attacks":[{"name":"Tap","cost":[],"damage":10}]},
 {"name":"Weak","kind":"Pokemon","hp":40,"type":"Water","retreat":1,"attacks":[{"name":"Tap","cost":[],"damage":10}]},
 {"name":"Drag","kind":"Pokemon","hp":300,"type":"Dragon","retreat":1,"attacks":[{"name":"Tap","cost":[],"damage":10}]},
 {"name":"Searcher","kind":"Pokemon","hp":100,"type":"Fire","attacks":[{"name":"Call","cost":[],"damage":100,"effects":[{"op":"Search","n":1,"filter":{"kind":"BasicEnergy"}}]}]},
 {"name":"Flipper","kind":"Pokemon","hp":100,"type":"Fire","attacks":[{"name":"Coin","cost":[],"damage":0,"effects":[
    {"op":"Flip"},{"op":"SkipUnless","cond":{"c":"Heads"},"n":1},{"op":"BonusDamage","amount":10},
    {"op":"SkipUnless","cond":{"c":"Tails"},"n":1},{"op":"BonusDamage","amount":20}]}]},
 {"name":"Sniper","kind":"Pokemon","hp":100,"type":"Fire","attacks":[{"name":"Shot","cost":[],"damage":0,"effects":[{"op":"Snipe","amount":30}]}]},
 {"name":"Hammer","kind":"Pokemon","hp":100,"type":"Fire","attacks":[{"name":"Smash","cost":[],"damage":50,"effects":[
    {"op":"Optional","n":2},{"op":"DiscardSelfEnergy","n":1},{"op":"BonusDamage","amount":100}]}]},
 {"name":"Psy","kind":"Pokemon","hp":100,"type":"Psychic","attacks":[{"name":"Beam","cost":[],"damage":100}]},
 {"name":"Fairy","kind":"Pokemon","hp":100,"type":"Psychic","attacks":[{"name":"Beam","cost":[],"damage":100}],
    "ability":{"name":"Fairy Zone","trigger":"Passive","effects":[{"op":"PassiveWeakness","filter":{"type":"Dragon"},"etype":"Psychic"}]}},
 {"name":"Guard","kind":"Pokemon","hp":300,"type":"Dragon","attacks":[{"name":"Stand","cost":[],"damage":10,"effects":[{"op":"NoWeaknessNext"}]}]},
 {"name":"Fez","kind":"Pokemon","hp":100,"type":"Darkness","attacks":[],
    "ability":{"name":"Flip the Script","trigger":"Activated","limit":"name","effects":[{"op":"Require","cond":{"c":"KoLastTurn"}},{"op":"Draw","n":3}]}},
 {"name":"Meow","kind":"Pokemon","hp":100,"type":"Colorless","attacks":[],
    "ability":{"name":"Last-Ditch Catch","trigger":"OnBench","limit_group":"Last-Ditch","effects":[{"op":"Search","n":1,"filter":{"kind":"Supporter"}}]}},
 {"name":"Chain","kind":"Pokemon","hp":100,"type":"Darkness","attacks":[],
    "ability":{"name":"Chains","trigger":"Activated","effects":[{"op":"SwitchOwn","filter":{"type":"Darkness","not_name":"Chain"}},{"op":"OwnActiveStatus","status":"Poisoned"}]}},
 {"name":"Dark","kind":"Pokemon","hp":100,"type":"Darkness","attacks":[{"name":"Bite","cost":[],"damage":10}]},
 {"name":"Mover","kind":"Pokemon","hp":100,"type":"Darkness","attacks":[{"name":"Shift","cost":[],"damage":0,"effects":[{"op":"DistributeCounters","n":5,"where":"Bench"}]}]},
 {"name":"Ultra","kind":"Item","discard":2,"effects":[{"op":"Search","n":1,"filter":{"kind":"Pokemon"}}]},
 {"name":"Xer","kind":"Supporter","effects":[{"op":"OppDiscardTo","n":3}]},
 {"name":"Helper","kind":"Supporter","effects":[{"op":"Draw","n":2}]},
 {"name":"Topper","kind":"Item","effects":[{"op":"Search","n":2,"dest":"Top"}]},
 {"name":"Bottomer","kind":"Item","effects":[{"op":"Search","n":2,"dest":"Bottom"}]},
 {"name":"Binner","kind":"Item","effects":[{"op":"Search","n":2,"dest":"Discard"}]},
 {"name":"Accel","kind":"Item","effects":[{"op":"AccelFromDeck","etype":"Fire","n":2}]},
 {"name":"Glow","kind":"Item","effects":[{"op":"Optional","n":1},{"op":"Draw","n":2}]},
 {"name":"Maker","kind":"Pokemon","hp":100,"type":"Metal","attacks":[],
    "ability":{"name":"Metal Maker","trigger":"Activated","effects":[{"op":"AccelFromTop","etype":"Fire","look":4}]}}
]"#;

fn syn() -> Pool {
    Pool::from_json(SYN).unwrap()
}

fn id(pool: &Pool, s: &str) -> u16 {
    pool.id(s).unwrap_or_else(|| panic!("no card {s}"))
}

/// Turn-3 main phase for player 0, empty zones, no Pokémon in play.
fn blank(pool: &Pool, basic: u16) -> Game {
    let d = vec![basic; 60];
    let mut g = Game::new(pool, &d, &d, 1);
    for q in 0..2 {
        let pl = &mut g.p[q];
        pl.hand.clear();
        pl.deck.clear();
        pl.prizes.clear();
        pl.discard.clear();
        pl.n = 0;
    }
    g.phase = Phase::Main;
    g.turn = 3;
    g.cur = 0;
    g.first = 0;
    g
}

fn put(g: &mut Game, q: usize, c: u16) -> usize {
    let pl = &mut g.p[q];
    let s = pl.n as usize;
    let mut sl = Slot::new(c, 0);
    sl.uid = pl.next_uid;
    pl.next_uid += 1;
    pl.slots[s] = sl;
    pl.n += 1;
    s
}

fn attach(pool: &Pool, g: &mut Game, q: usize, s: usize, c: u16) {
    let d = pool.card(c);
    let sl = &mut g.p[q].slots[s];
    sl.energy[sl.n_energy as usize] = c;
    sl.n_energy += 1;
    for t in 0..N_TYPES {
        sl.ecount[t] += d.provides[t];
    }
    sl.eany += d.provides_any;
    sl.etotal += d.provides_total + d.provides_any;
}

fn legal(pool: &Pool, g: &Game) -> Vec<Action> {
    let mut l = ActList::new();
    g.legal(pool, &mut l);
    l.as_slice().to_vec()
}

fn hand_idx(g: &Game, q: usize, c: u16) -> u8 {
    g.p[q].hand.position(c).unwrap() as u8
}

fn opp(s: usize) -> Action {
    Action::PickSlot(1 << 4 | s as u8)
}
fn own(s: usize) -> Action {
    Action::PickSlot(s as u8)
}

/// A cheap state fingerprint for replay tests.
fn fingerprint(g: &Game) -> Vec<u16> {
    let mut v = vec![g.turn, g.cur as u16, g.winner as u16];
    for q in 0..2 {
        let p = &g.p[q];
        v.extend_from_slice(p.deck.as_slice());
        v.extend_from_slice(p.hand.as_slice());
        v.extend_from_slice(p.discard.as_slice());
        v.extend_from_slice(p.prizes.as_slice());
        for s in p.in_play() {
            v.push(s.top());
            v.push(s.damage);
            v.extend_from_slice(&s.energy[..s.n_energy as usize]);
        }
        v.push(p.status as u16);
    }
    v
}

fn real() -> Option<Pool> {
    Pool::load("data/real_cards.json").ok()
}

// --------------------------------------------------------------------- F01

#[test]
fn f01_data_only_cards_are_exact() {
    let Ok(text) = std::fs::read_to_string("data/coverage.json") else { return };
    let cov: serde_json::Value = serde_json::from_str(&text).unwrap();
    let st = &cov["status"];
    // F01 plus every other card Round 1 makes exact
    let r1 = [
        "sv8pt5-35", "sv9-121", "me2pt5-155", "sv10-12", "me2pt5-201", "sv6-112", "me5-39", "me3-21", "rsv10pt5-83", "sv6-56", "me55-102", "sv7-51", // F01
        "me2pt5-142", "me3-62", "me1-104", "sv8pt5-163", "me2pt5-171", "me2pt5-105", // F02 / F10
        "sv8pt5-80", "sv6-15", "me2pt5-202", "me2pt5-208", "me2-84", "me2pt5-33", "sv8-100", "me2pt5-106", "sv6-93", "me2pt5-109", "me2pt5-133", "me2pt5-162",
        "zsv10pt5-70", "sv8pt5-6", "me2-3", "sv8-83", "me2-2", "sv8-116", "sv10-137", "me2pt5-10", "sv6-145", "sv6pt5-2", // F03
        "me2pt5-76", "sv8-130", // F04
        "sv6pt5-64", "sv5-157", "sv5-155", "me2pt5-190", // F28
    ];
    // reprints merge under one key, so resolve each id through the printings list
    let pool: serde_json::Value = serde_json::from_str(&std::fs::read_to_string("data/real_cards.json").unwrap()).unwrap();
    let key_of = |id: &str| -> String {
        pool.as_array()
            .unwrap()
            .iter()
            .find(|c| c["printings"].as_array().map_or(false, |p| p.iter().any(|x| x == id)))
            .and_then(|c| c["id"].as_str())
            .unwrap_or(id)
            .to_string()
    };
    let bad: Vec<_> = r1.iter().filter(|k| st[key_of(k).as_str()].as_str() != Some("exact")).collect();
    assert!(bad.is_empty(), "not exact: {bad:?}");
}

// --------------------------------------------------------------------- F02

#[test]
fn f02_name_limit_across_copies() {
    let pool = syn();
    let fez = id(&pool, "Fez");
    let mut g = blank(&pool, fez);
    put(&mut g, 0, fez);
    put(&mut g, 0, fez);
    put(&mut g, 1, fez);
    for _ in 0..10 {
        g.p[0].deck.push(id(&pool, "Fire Energy"));
    }
    g.p[0].ko_last_turn = true;
    let l = legal(&pool, &g);
    assert!(l.contains(&Action::Ability(0)) && l.contains(&Action::Ability(1)));
    g.step(&pool, Action::Ability(0));
    let l = legal(&pool, &g);
    assert!(!l.contains(&Action::Ability(1)), "second Flip the Script must be locked: {l:?}");
    assert_eq!(g.p[0].hand.len(), 3);
}

#[test]
fn f02_group_limit_on_bench_triggers() {
    let pool = syn();
    let meow = id(&pool, "Meow");
    let sup = id(&pool, "Helper");
    let mut g = blank(&pool, meow);
    put(&mut g, 0, id(&pool, "Wall"));
    put(&mut g, 1, id(&pool, "Wall"));
    for _ in 0..4 {
        g.p[0].deck.push(sup);
    }
    g.p[0].hand.push(meow);
    g.p[0].hand.push(meow);
    g.step(&pool, Action::PlayBasic(0));
    // "you may": a YesNo first
    assert_eq!(g.phase, Phase::Choose(0));
    assert_eq!(g.choice.kind, ChoiceKind::YesNo);
    g.step(&pool, Action::PickOpt(1));
    assert_eq!(g.choice.kind, ChoiceKind::PickCard);
    g.step(&pool, Action::Pick(sup));
    assert_eq!(g.phase, Phase::Main);
    assert_eq!(g.p[0].hand.as_slice().iter().filter(|&&c| c == sup).count(), 1);
    // the second Meowth does nothing this turn
    let h = hand_idx(&g, 0, meow);
    g.step(&pool, Action::PlayBasic(h));
    assert_eq!(g.phase, Phase::Main, "second Last-Ditch trigger must not fire");
    assert_eq!(g.p[0].hand.as_slice().iter().filter(|&&c| c == sup).count(), 1);
}

#[test]
fn f02_declined_trigger_does_not_use_the_group() {
    let pool = syn();
    let meow = id(&pool, "Meow");
    let sup = id(&pool, "Helper");
    let mut g = blank(&pool, meow);
    put(&mut g, 0, id(&pool, "Wall"));
    put(&mut g, 1, id(&pool, "Wall"));
    g.p[0].deck.push(sup);
    g.p[0].hand.push(meow);
    g.p[0].hand.push(meow);
    g.step(&pool, Action::PlayBasic(0));
    g.step(&pool, Action::PickOpt(0));
    assert_eq!(g.phase, Phase::Main);
    g.step(&pool, Action::PlayBasic(0));
    assert_eq!(g.choice.kind, ChoiceKind::YesNo, "declining keeps the group free");
}

// --------------------------------------------------------------------- F03

#[test]
fn f03_conditions() {
    let pool = syn();
    let mon = id(&pool, "Mon");
    let dark = id(&pool, "Dark");
    let fez = id(&pool, "Fez");
    let helper = id(&pool, "Helper");
    let fire = id(&pool, "Fire Energy");
    let mut g = blank(&pool, mon);
    put(&mut g, 0, mon);
    put(&mut g, 0, dark);
    put(&mut g, 1, mon);
    put(&mut g, 1, fez);
    let f = |name: &str| CardFilter { name: Some(Name32::new(name)), ..Default::default() };
    let c = |g: &Game, cond: Cond| g.cond(&pool, 0, 0, &cond);
    assert!(!c(&g, Cond::MyDeckGe { n: 1 }));
    g.p[0].deck.push(fire);
    assert!(c(&g, Cond::MyDeckGe { n: 1 }));
    assert!(c(&g, Cond::ActiveMatch { filter: f("Mon") }) && !c(&g, Cond::ActiveMatch { filter: f("Dark") }));
    assert!(c(&g, Cond::BenchHas { n: 1, filter: f("Dark") }) && !c(&g, Cond::BenchHas { n: 1, filter: f("Mon") }));
    assert!(!c(&g, Cond::AllInPlay { filter: f("Mon") }));
    assert!(c(&g, Cond::AllInPlay { filter: CardFilter { kind: Some(FKind::Pokemon), ..Default::default() } }));
    g.turn = 1;
    assert!(c(&g, Cond::MyFirstTurn) && !g.cond(&pool, 1, 0, &Cond::MyFirstTurn));
    g.turn = 2;
    assert!(!c(&g, Cond::MyFirstTurn) && g.cond(&pool, 1, 0, &Cond::MyFirstTurn));
    g.turn = 3;
    assert!(c(&g, Cond::WentFirst) && !g.cond(&pool, 1, 0, &Cond::WentFirst));
    g.p[1].slots[0].damage = 60;
    assert!(c(&g, Cond::OppActiveCountersEq { n: 6 }) && !c(&g, Cond::OppActiveCountersEq { n: 5 }));
    g.p[1].discard.push(fire);
    assert!(c(&g, Cond::OppDiscardHas { n: 1, filter: CardFilter { kind: Some(FKind::BasicEnergy), ..Default::default() } }));
    assert!(!c(&g, Cond::PlayedSupporter { filter: CardFilter::default() }));
    g.p[0].supporter_card = helper;
    assert!(c(&g, Cond::PlayedSupporter { filter: CardFilter { name_has: Some(Name32::new("Help")), ..Default::default() } }));
    assert!(!c(&g, Cond::SelfMovedUp));
    g.p[0].slots[0].up_turn = 3;
    assert!(c(&g, Cond::SelfMovedUp));
    assert!(!c(&g, Cond::SelfHealed));
    g.p[0].slots[0].healed_turn = 3;
    assert!(c(&g, Cond::SelfHealed));
    assert!(c(&g, Cond::SharedTypeInPlay)); // Fire vs Fire
    g.p[1].slots[0] = Slot::new(fez, 0);
    assert!(c(&g, Cond::SharedTypeInPlay)); // Darkness (my bench) vs Darkness
    g.p[0].slots[1] = Slot::new(mon, 0);
    assert!(!c(&g, Cond::SharedTypeInPlay));
    // last-turn attack tracking: my Dark (uid 1) attacked last turn
    g.p[0].slots[1] = Slot { uid: 1, ..Slot::new(dark, 0) };
    g.p[0].last_atk_uid = 1;
    g.p[0].last_atk_card = dark;
    g.p[0].last_atk_def = dark;
    g.p[0].last_atk_idx = 0;
    g.p[0].last_atk_turn = 1;
    assert!(c(&g, Cond::AllyAttackedLastTurn { filter: CardFilter { etype: Some(EType::Darkness), ..Default::default() } }));
    assert!(!g.cond(&pool, 0, 1, &Cond::AllyAttackedLastTurn { filter: CardFilter::default() }), "not 'other' Pokémon");
    assert!(g.cond(&pool, 0, 1, &Cond::UsedAttackLastTurn { name: Name32::new("Bite") }));
    assert!(!g.cond(&pool, 0, 0, &Cond::UsedAttackLastTurn { name: Name32::new("Bite") }));
    assert!(!c(&g, Cond::SelfHasCard { filter: f("Fire Energy") }));
    attach(&pool, &mut g, 0, 0, fire);
    assert!(c(&g, Cond::SelfHasCard { filter: f("Fire Energy") }));
    assert!(!c(&g, Cond::SelfHasStatus));
    g.p[0].status = POISON;
    assert!(c(&g, Cond::SelfHasStatus));
    assert!(!c(&g, Cond::StadiumIs { filter: CardFilter::default() }));
    g.x = 2;
    assert!(c(&g, Cond::XGe { n: 2 }) && !c(&g, Cond::XGe { n: 3 }));
    assert!(!c(&g, Cond::SelHasActive));
    g.sel[0] = 0;
    g.n_sel = 1;
    assert!(c(&g, Cond::SelHasActive));
}

#[test]
fn f03_filters() {
    let pool = syn();
    let d = |s: &str| pool.card(id(&pool, s));
    let f = CardFilter { not_name: Some(Name32::new("Fez")), ..Default::default() };
    assert!(!f.matches(d("Fez")) && f.matches(d("Mon")));
    let f = CardFilter { has_ability: Some(true), ..Default::default() };
    assert!(f.matches(d("Fez")) && !f.matches(d("Mon")) && !f.matches(d("Helper")));
    let f = CardFilter { not_ability: Some(Name32::new("Flip the Script")), ..Default::default() };
    assert!(!f.matches(d("Fez")) && f.matches(d("Meow")) && f.matches(d("Mon")));
    let f: CardFilter = serde_json::from_str(r#"{"types":["Psychic","Fire"]}"#).unwrap();
    assert!(f.matches(d("Mon")) && f.matches(d("Psy")) && f.matches(d("Fire Energy")) && !f.matches(d("Wall")));
    let f: CardFilter = serde_json::from_str(r#"{"kind":"ItemOrTool"}"#).unwrap();
    assert!(f.matches(d("Ultra")) && !f.matches(d("Helper")));
}

#[test]
fn f03_thwackey_needs_festival_lead_active() {
    let Some(pool) = real() else { return };
    let thw = id(&pool, "sv6-15");
    let dip = id(&pool, "sv8pt5-10");
    let other = id(&pool, "me2-63");
    let mut g = blank(&pool, other);
    put(&mut g, 0, other);
    put(&mut g, 0, thw);
    put(&mut g, 1, other);
    g.p[0].deck.push(other);
    assert!(!legal(&pool, &g).contains(&Action::Ability(1)));
    g.p[0].slots[0] = Slot::new(dip, 0);
    assert!(legal(&pool, &g).contains(&Action::Ability(1)));
}

#[test]
fn f03_ariana_draws_to_8_only_all_team_rocket() {
    let Some(pool) = real() else { return };
    let ariana = id(&pool, "me2pt5-202");
    let murk = id(&pool, "me2pt5-126");
    let absol = id(&pool, "me2-63");
    for (bench, want) in [(murk, 8), (absol, 5)] {
        let mut g = blank(&pool, murk);
        put(&mut g, 0, murk);
        put(&mut g, 0, bench);
        put(&mut g, 1, absol);
        for _ in 0..20 {
            g.p[0].deck.push(absol);
        }
        g.p[0].hand.push(ariana);
        g.step(&pool, Action::Trainer(0, 0));
        assert_eq!(g.p[0].hand.len(), want);
    }
}

#[test]
fn f03_knockout_and_spread_both() {
    let Some(pool) = real() else { return };
    // Annihilape sv8-100 Destined Fight: both Active Pokémon are Knocked Out
    let ape = id(&pool, "sv8-100");
    let absol = id(&pool, "me2-63");
    let mut g = blank(&pool, absol);
    put(&mut g, 0, ape);
    put(&mut g, 0, absol);
    put(&mut g, 1, absol);
    put(&mut g, 1, absol);
    for q in 0..2 {
        for _ in 0..6 {
            g.p[q].prizes.push(absol);
            g.p[q].deck.push(absol);
        }
    }
    let i = pool.card(ape).attacks.iter().position(|a| a.name == "Destined Fight").unwrap();
    for t in 0..N_TYPES {
        g.p[0].slots[0].ecount[t] = 5;
    }
    g.p[0].slots[0].etotal = 10;
    g.step(&pool, Action::Attack(i as u8));
    assert_eq!(g.p[0].prizes.len(), 5);
    assert_eq!(g.p[1].prizes.len(), 5);
}

// --------------------------------------------------------------------- F04

#[test]
fn f04_passive_weakness() {
    let pool = syn();
    let psy = id(&pool, "Psy");
    let fairy = id(&pool, "Fairy");
    let drag = id(&pool, "Drag");
    for (attacker, with_fairy, want) in [(psy, true, 200), (psy, false, 100), (fairy, false, 200)] {
        let mut g = blank(&pool, psy);
        put(&mut g, 0, attacker);
        if with_fairy {
            put(&mut g, 0, fairy);
        }
        put(&mut g, 1, drag);
        g.step(&pool, Action::Attack(0));
        assert_eq!(g.p[1].slots[0].damage, want, "attacker {} fairy {with_fairy}", pool.card(attacker).name);
    }
}

#[test]
fn f04_no_weakness_next_turn() {
    let pool = syn();
    let guard = id(&pool, "Guard");
    let fairy = id(&pool, "Fairy");
    let mut g = blank(&pool, guard);
    put(&mut g, 0, guard);
    put(&mut g, 1, fairy);
    for q in 0..2 {
        for _ in 0..5 {
            g.p[q].deck.push(guard);
        }
    }
    g.step(&pool, Action::Attack(0)); // Guard: no Weakness during the opponent's next turn
    assert_eq!(g.cur, 1);
    assert_eq!(g.weakness_of(&pool, 0, 0), None);
    g.step(&pool, Action::Attack(0));
    assert_eq!(g.p[0].slots[0].damage, 100, "Fairy's weakness change is cancelled by NoWeaknessNext");
}

// --------------------------------------------------------------------- F10

#[test]
fn f10_switch_own_player_choice_and_poison() {
    let pool = syn();
    let chain = id(&pool, "Chain");
    let dark = id(&pool, "Dark");
    let mon = id(&pool, "Mon");
    let mut g = blank(&pool, mon);
    put(&mut g, 0, chain);
    put(&mut g, 0, dark);
    put(&mut g, 0, mon);
    put(&mut g, 0, dark);
    g.p[0].slots[3].damage = 50; // the heuristic would not pick this one
    attach(&pool, &mut g, 0, 1, id(&pool, "Fire Energy"));
    put(&mut g, 1, mon);
    g.step(&pool, Action::Ability(0));
    let l = legal(&pool, &g);
    assert_eq!(g.choice.kind, ChoiceKind::PickSlot);
    assert!(l.contains(&own(1)) && l.contains(&own(3)) && !l.contains(&own(2)), "only Benched Darkness, not Chain/Mon: {l:?}");
    assert_eq!(hint_choice(&pool, &g, &l), Some(own(1)));
    g.step(&pool, own(3));
    assert_eq!(g.p[0].slots[0].top(), dark);
    assert_eq!(g.p[0].slots[0].damage, 50);
    assert_eq!(g.p[0].status & POISON, POISON);
    assert_eq!(g.p[0].slots[0].up_turn, g.turn);
}

#[test]
fn f10_pecharunt_real_card() {
    let Some(pool) = real() else { return };
    let pech = id(&pool, "sv8pt5-163");
    let d1 = id(&pool, "me2-63");
    let d2 = id(&pool, "sv10-138");
    let mut g = blank(&pool, d1);
    put(&mut g, 0, d1);
    put(&mut g, 0, pech);
    put(&mut g, 0, d2);
    put(&mut g, 1, d1);
    assert!(legal(&pool, &g).contains(&Action::Ability(1)));
    g.step(&pool, Action::Ability(1));
    // the Active (Absol) and the other Pecharunt can't be picked: only Arven's Maschiff
    assert_eq!(g.p[0].slots[0].top(), d2, "single candidate is auto-picked");
    assert_eq!(g.p[0].status & POISON, POISON);
    assert!(!legal(&pool, &g).contains(&Action::Ability(1)));
}

#[test]
fn f10_stop_pick_illegal_below_min() {
    let pool = syn();
    let mon = id(&pool, "Mon");
    let ultra = id(&pool, "Ultra");
    let fire = id(&pool, "Fire Energy");
    let grass = id(&pool, "Grass Energy");
    let psy = id(&pool, "Psychic Energy");
    let mut g = blank(&pool, mon);
    put(&mut g, 0, mon);
    put(&mut g, 1, mon);
    g.p[0].deck.push(mon);
    for c in [ultra, fire, grass, psy] {
        g.p[0].hand.push(c);
    }
    g.step(&pool, Action::Trainer(0, 0));
    assert_eq!(g.choice.purpose, Purpose::TrainerCost);
    let l = legal(&pool, &g);
    assert!(!l.contains(&Action::StopPick));
    assert_eq!(l.len(), 3);
    g.step(&pool, Action::Pick(psy));
    assert!(!legal(&pool, &g).contains(&Action::StopPick));
    g.step(&pool, Action::Pick(grass));
    // cost paid; Ultra Ball now searches (StopPick allowed: "up to")
    assert_eq!(g.choice.purpose, Purpose::Effect);
    assert!(legal(&pool, &g).contains(&Action::StopPick));
    assert_eq!(g.p[0].discard.as_slice(), &[psy, grass, ultra]);
    assert_eq!(g.p[0].hand.as_slice(), &[fire]);
}

#[test]
fn f10_card_count_for_every_new_dst() {
    let pool = syn();
    let mon = id(&pool, "Mon");
    let fire = id(&pool, "Fire Energy");
    let grass = id(&pool, "Grass Energy");
    for item in ["Topper", "Bottomer", "Binner", "Accel"] {
        let it = id(&pool, item);
        let mut g = blank(&pool, mon);
        put(&mut g, 0, mon);
        put(&mut g, 0, mon);
        put(&mut g, 1, mon);
        for k in 0..20 {
            g.p[0].deck.push(if k % 2 == 0 { fire } else { grass });
        }
        g.p[0].hand.push(it);
        let before = g.card_count(0);
        g.step(&pool, Action::Trainer(0, 0));
        let mut guard = 0;
        while let Phase::Choose(_) = g.phase {
            assert_eq!(g.card_count(0), before, "{item}: mid-choice count");
            let l = legal(&pool, &g);
            let a = *l.iter().find(|a| !matches!(a, Action::StopPick)).unwrap_or(&l[0]);
            if item == "Topper" && g.choice.picked == 0 {
                g.step(&pool, Action::Pick(grass));
            } else if item == "Topper" && g.choice.picked == 1 && l.contains(&Action::Pick(fire)) {
                g.step(&pool, Action::Pick(fire));
            } else {
                g.step(&pool, a);
            }
            guard += 1;
            assert!(guard < 20);
        }
        assert_eq!(g.card_count(0), before, "{item}");
        match item {
            "Topper" => {
                // first pick on top
                let d = g.p[0].deck.as_slice();
                assert_eq!(&d[d.len() - 2..], &[fire, grass]);
            }
            "Bottomer" => assert_eq!(g.p[0].deck.len(), 20),
            "Binner" => assert_eq!(g.p[0].discard.len(), 3),
            "Accel" => assert_eq!(g.p[0].slots[0].n_energy + g.p[0].slots[1].n_energy, 2),
            _ => {}
        }
    }
}

#[test]
fn f10_pick_slot_replay_is_deterministic() {
    let pool = syn();
    let mover = id(&pool, "Mover");
    let weak = id(&pool, "Weak");
    let mk = || {
        let mut g = blank(&pool, mover);
        put(&mut g, 0, mover);
        put(&mut g, 1, mover);
        for _ in 0..3 {
            put(&mut g, 1, weak);
        }
        for q in 0..2 {
            for _ in 0..10 {
                g.p[q].deck.push(weak);
            }
            for _ in 0..6 {
                g.p[q].prizes.push(weak);
            }
        }
        g
    };
    let script = |g: &mut Game| -> Vec<Action> {
        let mut log = vec![];
        g.step(&pool, Action::Attack(0));
        let mut rng = Rng::new(3);
        while let Phase::Choose(_) = g.phase {
            let l = legal(&pool, g);
            let a = l[rng.below(l.len() as u32) as usize];
            log.push(a);
            g.step(&pool, a);
        }
        log
    };
    let (mut a, mut b) = (mk(), mk());
    let la = script(&mut a);
    let lb = script(&mut b);
    assert!(!la.is_empty());
    assert!(la.iter().any(|a| matches!(a, Action::PickSlot(_))));
    assert_eq!(la, lb);
    assert_eq!(fingerprint(&a), fingerprint(&b));
}

#[test]
fn f10_distribute_counters_in_any_way() {
    let pool = syn();
    let mover = id(&pool, "Mover");
    let wall = id(&pool, "Wall");
    let mut g = blank(&pool, mover);
    put(&mut g, 0, mover);
    put(&mut g, 1, wall);
    put(&mut g, 1, wall);
    put(&mut g, 1, wall);
    for q in 0..2 {
        for _ in 0..5 {
            g.p[q].deck.push(wall);
        }
    }
    g.step(&pool, Action::Attack(0));
    g.step(&pool, opp(1));
    assert_eq!(g.choice.kind, ChoiceKind::PickAmount);
    g.step(&pool, Action::PickOpt(1)); // 2 counters
    g.step(&pool, opp(2));
    g.step(&pool, Action::PickOpt(2)); // 3 counters: all placed
    let dmg: Vec<u16> = g.p[1].in_play().iter().map(|s| s.damage).collect();
    assert_eq!(dmg, vec![0, 20, 30]);
}

// --------------------------------------------------------------------- F17

#[test]
fn f17_attack_pauses_for_search_and_finishes_once() {
    let pool = syn();
    let s = id(&pool, "Searcher");
    let weak = id(&pool, "Weak");
    let fire = id(&pool, "Fire Energy");
    let grass = id(&pool, "Grass Energy");
    let mut g = blank(&pool, s);
    put(&mut g, 0, s);
    put(&mut g, 1, weak);
    put(&mut g, 1, weak);
    for q in 0..2 {
        for _ in 0..6 {
            g.p[q].prizes.push(weak);
        }
    }
    g.p[0].deck.push(fire);
    g.p[0].deck.push(grass);
    g.p[1].deck.push(weak);
    g.step(&pool, Action::Attack(0));
    // paused: the defender is KO'd only after the search resolves
    assert_eq!(g.phase, Phase::Choose(0));
    assert!(g.atk.active);
    assert_eq!(g.p[1].n, 2);
    assert_eq!(g.p[0].prizes.len(), 6);
    g.step(&pool, Action::Pick(grass));
    assert!(!g.atk.active);
    assert_eq!(g.p[0].prizes.len(), 5, "exactly one KO processed once");
    assert!(g.p[0].hand.as_slice().contains(&grass));
    assert_eq!(g.phase, Phase::Promote(1));
}

#[test]
fn f17_flip_then_skip_in_order() {
    let pool = syn();
    let fl = id(&pool, "Flipper");
    let wall = id(&pool, "Wall");
    let (mut heads, mut tails) = (0, 0);
    for seed in 0..64u64 {
        let mut g = blank(&pool, fl);
        g.rng = Rng::new(seed);
        put(&mut g, 0, fl);
        put(&mut g, 1, wall);
        for q in 0..2 {
            g.p[q].deck.push(wall);
        }
        g.step(&pool, Action::Attack(0));
        let d = g.p[1].slots[0].damage;
        assert!(d == 10 || d == 20, "exactly one branch: {d}");
        if d == 10 {
            heads += 1;
        } else {
            tails += 1;
        }
    }
    assert!(heads > 10 && tails > 10);
}

#[test]
fn f17_optional_yes_no_and_infeasible() {
    let pool = syn();
    let h = id(&pool, "Hammer");
    let wall = id(&pool, "Wall");
    let fire = id(&pool, "Fire Energy");
    for (energy, answer, want) in [(true, 1u8, 150u16), (true, 0, 50), (false, 1, 50)] {
        let mut g = blank(&pool, h);
        put(&mut g, 0, h);
        put(&mut g, 1, wall);
        for q in 0..2 {
            g.p[q].deck.push(wall);
        }
        if energy {
            attach(&pool, &mut g, 0, 0, fire);
        }
        g.step(&pool, Action::Attack(0));
        if energy {
            assert_eq!(g.choice.kind, ChoiceKind::YesNo);
            g.step(&pool, Action::PickOpt(answer));
        }
        assert!(!g.atk.active);
        assert_eq!(g.p[1].slots[0].damage, want);
        let kept = if energy && answer == 0 { 1 } else { 0 };
        assert_eq!(g.p[0].slots[0].n_energy, kept);
    }
}

#[test]
fn f17_optional_in_trainer_list() {
    let pool = syn();
    let mon = id(&pool, "Mon");
    let glow = id(&pool, "Glow");
    for (ans, want) in [(1u8, 2usize), (0, 0)] {
        let mut g = blank(&pool, mon);
        put(&mut g, 0, mon);
        put(&mut g, 1, mon);
        for _ in 0..5 {
            g.p[0].deck.push(mon);
        }
        g.p[0].hand.push(glow);
        g.step(&pool, Action::Trainer(0, 0));
        g.step(&pool, Action::PickOpt(ans));
        assert_eq!(g.p[0].hand.len(), want);
    }
}

#[test]
fn f17_replay_gives_identical_state() {
    let pool = syn();
    let mut rng = Rng::new(11);
    let mut list = ActList::new();
    for gi in 0..200u64 {
        let d0 = deck::random_deck(&pool, &mut rng);
        let d1 = deck::random_deck(&pool, &mut rng);
        let mut g = Game::new(&pool, &d0, &d1, gi);
        let mut h = g;
        let mut r = Rng::new(gi);
        let mut steps = 0;
        while !g.is_over() && steps < 3000 {
            g.legal(&pool, &mut list);
            let a = list.a[r.below(list.n as u32) as usize];
            g.step(&pool, a);
            h.step(&pool, a);
            steps += 1;
        }
        assert_eq!(fingerprint(&g), fingerprint(&h));
    }
}

// --------------------------------------------------------------------- F28

#[test]
fn f28_engine_has_no_decision_heuristics() {
    let src = include_str!("../src/engine.rs");
    for ident in ["best_target", "distribute(", "accel_target", "best_bench", "pay_discard", "auto_search", "hint_"] {
        assert!(!src.contains(ident), "engine.rs still contains {ident}");
    }
}

#[test]
fn f28_retreat_pays_with_the_chosen_card() {
    let pool = syn();
    let mon = id(&pool, "Mon"); // retreat 2
    let grass = id(&pool, "Grass Energy");
    let dt = id(&pool, "Double Turbo");
    let fire = id(&pool, "Fire Energy");
    // [Grass, Double Turbo, Fire]: paying 2 can be Double Turbo alone or Grass + Fire
    for pick in [dt, grass] {
        let mut g = blank(&pool, mon);
        put(&mut g, 0, mon);
        put(&mut g, 0, mon);
        put(&mut g, 1, mon);
        attach(&pool, &mut g, 0, 0, grass);
        attach(&pool, &mut g, 0, 0, dt);
        attach(&pool, &mut g, 0, 0, fire);
        g.step(&pool, Action::Retreat(1));
        assert_eq!(g.choice.purpose, Purpose::RetreatPay);
        g.step(&pool, Action::Pick(pick));
        if pick == grass {
            assert_eq!(g.phase, Phase::Choose(0), "1 unit still owed");
            g.step(&pool, Action::Pick(fire));
        }
        assert_eq!(g.phase, Phase::Main);
        let moved = &g.p[0].slots[1];
        let left: Vec<u16> = moved.energy[..moved.n_energy as usize].to_vec();
        if pick == dt {
            assert_eq!(left.len(), 2);
            assert!(left.contains(&grass) && left.contains(&fire));
        } else {
            assert_eq!(left, vec![dt]);
        }
        assert!(g.p[0].retreated);
    }
}

#[test]
fn f28_ultra_ball_discard_choice_before_search() {
    let pool = syn();
    let mon = id(&pool, "Mon");
    let ultra = id(&pool, "Ultra");
    let fire = id(&pool, "Fire Energy");
    let helper = id(&pool, "Helper");
    let mut g = blank(&pool, mon);
    put(&mut g, 0, mon);
    put(&mut g, 1, mon);
    g.p[0].deck.push(mon);
    for c in [ultra, fire, fire, helper] {
        g.p[0].hand.push(c);
    }
    g.step(&pool, Action::Trainer(0, 0));
    assert_eq!((g.choice.purpose, g.choice.zone), (Purpose::TrainerCost, Src::Hand));
    // the played Ultra Ball is in flight: counted, not in hand nor discard
    assert_eq!(g.card_count(0), 1 + 1 + 3 + 1);
    // keep the energy, discard the Supporter (not what the old heuristic did); the second
    // discard (the two Fire Energy are equivalent) is then automatic
    g.step(&pool, Action::Pick(helper));
    assert_eq!(g.choice.zone, Src::Deck);
    g.step(&pool, Action::Pick(mon));
    assert_eq!(g.phase, Phase::Main);
    assert_eq!(g.p[0].hand.as_slice().len(), 2);
    assert!(g.p[0].hand.as_slice().contains(&fire) && g.p[0].hand.as_slice().contains(&mon));
}

#[test]
fn f28_xerosic_opponent_keeps_its_choice() {
    let pool = syn();
    let mon = id(&pool, "Mon");
    let xer = id(&pool, "Xer");
    let cards = ["Fire Energy", "Grass Energy", "Psychic Energy", "Helper", "Ultra", "Wall"].map(|s| id(&pool, s));
    let mut g = blank(&pool, mon);
    put(&mut g, 0, mon);
    put(&mut g, 1, mon);
    g.p[0].hand.push(xer);
    for &c in &cards {
        g.p[1].hand.push(c);
    }
    g.step(&pool, Action::Trainer(0, 0));
    assert_eq!(g.phase, Phase::Choose(1), "the opponent decides");
    assert_eq!(g.actor(), 1);
    for &c in &cards[..3] {
        assert!(!legal(&pool, &g).contains(&Action::StopPick));
        g.step(&pool, Action::Pick(c));
    }
    assert_eq!(g.phase, Phase::Main);
    assert_eq!(g.actor(), 0);
    let mut kept = g.p[1].hand.as_slice().to_vec();
    kept.sort();
    let mut want = cards[3..].to_vec();
    want.sort();
    assert_eq!(kept, want);
}

#[test]
fn f28_snipe_can_target_any_bench() {
    let pool = syn();
    let sn = id(&pool, "Sniper");
    let weak = id(&pool, "Weak");
    let wall = id(&pool, "Wall");
    let mut g = blank(&pool, sn);
    put(&mut g, 0, sn);
    put(&mut g, 1, wall);
    put(&mut g, 1, weak);
    put(&mut g, 1, wall);
    for q in 0..2 {
        g.p[q].deck.push(wall);
    }
    g.step(&pool, Action::Attack(0));
    let l = legal(&pool, &g);
    assert_eq!(l, vec![opp(1), opp(2)]);
    assert_eq!(hint_choice(&pool, &g, &l), Some(opp(1)), "the hint KOs the 40-HP Weak");
    g.step(&pool, opp(2)); // not the optimal target
    assert_eq!(g.p[1].slots[2].damage, 30);
    assert_eq!(g.p[1].slots[1].damage, 0);
}

#[test]
fn f28_mulligan_bonus_is_a_choice() {
    let pool = syn();
    let mon = id(&pool, "Mon");
    let fire = id(&pool, "Fire Energy");
    // player 1 has a single Basic: mulligans are likely; player 0 then decides how many to draw
    let mut d1 = vec![fire; 59];
    d1.push(mon);
    let d0 = vec![mon; 60];
    let mut seen = false;
    for seed in 0..40 {
        let mut g = Game::new(&pool, &d0, &d1, seed);
        if let Phase::Choose(0) = g.phase {
            assert_eq!(g.choice.purpose, Purpose::MulliganDraw);
            let l = legal(&pool, &g);
            assert_eq!(l.len() as u8, g.choice.n_opts);
            assert!(l.len() >= 2);
            g.step(&pool, Action::PickOpt(0)); // draw none
            assert_eq!(g.p[0].hand.len(), 7);
            assert_eq!(g.p[0].prizes.len(), 6);
            assert!(matches!(g.phase, Phase::Setup(_)));
            assert_eq!(g.card_count(0), 60);
            seen = true;
        }
    }
    assert!(seen);
}

/// The hints reproduce the old engine heuristics: 1,000 seeded heuristic-vs-heuristic games
/// (fixture recorded with the pre-F28 engine) end the same way. The one tolerated kind of
/// difference: equal-id cards picked from the discard pile may leave it in a different order,
/// which can flip a later tie-break (game 539 in the fixture).
#[test]
fn f28_heuristic_regression() {
    let Ok(text) = std::fs::read_to_string("tests/heuristic_fixture.txt") else { return };
    let pool = Pool::load("data/cards.json").unwrap();
    let mut rng = Rng::new(7);
    let decks: Vec<_> = (0..32).map(|_| deck::random_deck(&pool, &mut rng)).collect();
    let mut same = 0;
    let lines: Vec<&str> = text.lines().collect();
    for (k, line) in lines.iter().enumerate() {
        let k = k as u64;
        let mut x = AgentKind::Heuristic.make(k);
        let mut y = AgentKind::Heuristic.make(k + 77);
        let r = play_game(&pool, &decks[(k % 32) as usize], &decks[((k * 7 + 3) % 32) as usize], x.as_mut(), y.as_mut(), k);
        if format!("{} {}", r.winner, r.turns) == *line {
            same += 1;
        }
    }
    assert!(same * 1000 >= lines.len() * 995, "only {same}/{} games identical to the pre-F28 engine", lines.len());
}

/// Random play over the synthetic pool: every new decision keeps the invariants.
#[test]
fn choice_fuzz_card_conservation() {
    let pool = syn();
    let mut rng = Rng::new(77);
    let mut list = ActList::new();
    for gi in 0..2000u64 {
        let d0 = deck::random_deck(&pool, &mut rng);
        let d1 = deck::random_deck(&pool, &mut rng);
        let mut g = Game::new(&pool, &d0, &d1, gi);
        let mut steps = 0;
        while !g.is_over() {
            g.legal(&pool, &mut list);
            assert!(list.n > 0, "no legal moves in {:?} {:?}", g.phase, g.choice.kind);
            if let Phase::Choose(_) = g.phase {
                assert!(list.n > 1, "single-option decisions must be settled by the engine");
            }
            let a = list.a[rng.below(list.n as u32) as usize];
            g.step(&pool, a);
            for q in 0..2 {
                assert_eq!(g.card_count(q), 60, "game {gi} step {steps} after {a:?}");
            }
            let dz = g.determinize(g.actor(), gi + steps);
            assert_eq!(dz.card_count(0), 60);
            assert_eq!(dz.card_count(1), 60);
            steps += 1;
            assert!(steps < 20000);
        }
    }
}

#[test]
fn f28_accel_from_top_any_number() {
    let pool = syn();
    let maker = id(&pool, "Maker");
    let mon = id(&pool, "Mon");
    let fire = id(&pool, "Fire Energy");
    let mut g = blank(&pool, mon);
    put(&mut g, 0, mon);
    put(&mut g, 0, maker);
    put(&mut g, 1, mon);
    for c in [mon, mon, mon, fire, mon, fire, fire] {
        g.p[0].deck.push(c); // top 4 = mon fire fire + (fire below mon)
    }
    let before = g.card_count(0);
    g.step(&pool, Action::Ability(1));
    assert_eq!(g.choice.kind, ChoiceKind::PickSlot);
    assert_eq!(g.card_count(0), before);
    assert!(legal(&pool, &g).contains(&Action::StopPick), "any number: may stop");
    g.step(&pool, own(1)); // first Fire to the Maker itself
    assert_eq!(g.phase, Phase::Choose(0));
    g.step(&pool, Action::StopPick); // keep the rest unattached
    assert_eq!(g.phase, Phase::Main);
    assert_eq!(g.p[0].slots[1].n_energy, 1);
    assert_eq!(g.p[0].slots[0].n_energy, 0);
    assert_eq!(g.card_count(0), before);
    assert_eq!(g.p[0].deck.len(), 6);
    // the untouched card (index 0..3 = 3 cards below the look window) stays below the looked-at cards
    assert_eq!(g.p[0].deck.as_slice()[3..].iter().filter(|&&c| c == fire).count() + g.p[0].deck.as_slice()[..3].iter().filter(|&&c| c == fire).count(), 2);
}

/// Real pool + real decks: decisions are never single-option, and determinize keeps 60 cards.
#[test]
fn real_choice_fuzz() {
    let Some(pool) = real() else { return };
    let mut decks = Vec::new();
    for t in std::fs::read_dir("decks/real").unwrap().flatten() {
        if let Ok(ds) = deck::load_dir(&pool, &t.path().to_string_lossy()) {
            decks.extend(ds.into_iter().map(|x| x.1));
        }
    }
    let mut rng = Rng::new(99);
    let mut list = ActList::new();
    let mut choices = 0;
    for gi in 0..600u64 {
        let d0 = &decks[rng.below(decks.len() as u32) as usize];
        let d1 = &decks[rng.below(decks.len() as u32) as usize];
        let mut g = Game::new(&pool, d0, d1, gi);
        let mut steps = 0u64;
        while !g.is_over() {
            g.legal(&pool, &mut list);
            assert!(list.n > 0);
            if let Phase::Choose(_) = g.phase {
                assert!(list.n > 1, "single-option decision surfaced: {:?}", g.choice);
                choices += 1;
                let dz = g.determinize(g.actor(), steps);
                assert_eq!((dz.card_count(0), dz.card_count(1)), (60, 60));
                let mut l2 = ActList::new();
                dz.legal(&pool, &mut l2);
                assert!(l2.n > 0);
            }
            let a = list.a[rng.below(list.n as u32) as usize];
            g.step(&pool, a);
            assert_eq!((g.card_count(0), g.card_count(1)), (60, 60), "game {gi} step {steps} {a:?}");
            steps += 1;
            assert!(steps < 20000);
        }
    }
    assert!(choices > 1000);
}

// =====================================================================================
// Round 2 (FEATURES.md F05 F06 F07 F11 F12 F13 F14 F15 F16 F29)
// =====================================================================================

const SYN2: &str = r#"[
 {"name":"Fire Energy","kind":"Energy","basic":true,"provides":["Fire"]},
 {"name":"Water Energy","kind":"Energy","basic":true,"provides":["Water"]},
 {"name":"Grass Energy","kind":"Energy","basic":true,"provides":["Grass"]},
 {"name":"Spark","kind":"Energy","provides":["Colorless"]},
 {"name":"Legacy","kind":"Energy","provides_any":1,"tags":["ace_spec"],"prize_reduce":{"n":1,"once_per_game":true}},
 {"name":"Bubbly","kind":"Energy","provides":["Water"],"status_immune":{"type":"Water"}},
 {"name":"Mon","kind":"Pokemon","hp":100,"type":"Fire","retreat":1,"attacks":[{"name":"Hit","cost":[],"damage":30}]},
 {"name":"Mon2","kind":"Pokemon","stage":1,"from":"Mon","hp":150,"type":"Fire","attacks":[{"name":"Hit2","cost":[],"damage":60}]},
 {"name":"Mon3","kind":"Pokemon","stage":2,"from":"Mon2","hp":200,"type":"Fire","attacks":[{"name":"Hit3","cost":[],"damage":90}]},
 {"name":"Wall","kind":"Pokemon","hp":300,"type":"Water","retreat":1,"attacks":[{"name":"Tap","cost":[],"damage":10}]},
 {"name":"Poisoner","kind":"Pokemon","hp":100,"type":"Grass","attacks":[{"name":"Sting","cost":[],"damage":0,"effects":[{"op":"Status","status":"Poisoned"}]},{"name":"Nap","cost":[],"damage":0,"effects":[{"op":"Status","status":"Asleep"}]}]},
 {"name":"Owl","kind":"Pokemon","hp":100,"type":"Colorless","attacks":[{"name":"Tap","cost":[],"damage":10}],"ability":{"name":"Insomnia","trigger":"Passive","effects":[{"op":"PassiveStatusImmune","statuses":["Asleep"]}]}},
 {"name":"Grounds","kind":"Stadium","effects":[{"op":"NoStatus","filter":{},"has_energy":true}]},
 {"name":"Lady","kind":"Supporter","effects":[{"op":"Heal","amount":60},{"op":"CureStatus"}]},
 {"name":"Kora","kind":"Pokemon","hp":200,"type":"Fighting","attacks":[{"name":"Fang","cost":[],"damage":50},{"name":"Blow","cost":[],"damage":200,"effects":[{"op":"LockThisAttackNext"}]}]},
 {"name":"Tormentor","kind":"Pokemon","hp":100,"type":"Darkness","attacks":[{"name":"Torment","cost":[],"damage":10,"effects":[{"op":"LockDefenderAttack"}]}]},
 {"name":"Flutter","kind":"Pokemon","hp":90,"type":"Psychic","attacks":[{"name":"Hex","cost":[],"damage":10}],"ability":{"name":"Midnight Fluttering","trigger":"Passive","effects":[{"op":"PassiveAbilityLock","side":"Opp","where":"Active","filter":{"not_ability":"Midnight Fluttering"},"self_active":true}]}},
 {"name":"Drawer","kind":"Pokemon","hp":100,"type":"Colorless","attacks":[],"ability":{"name":"Draw Up","trigger":"Activated","effects":[{"op":"Draw","n":1}]}},
 {"name":"Blaster","kind":"Pokemon","hp":100,"type":"Colorless","attacks":[],"ability":{"name":"Cursed Blast","trigger":"Activated","effects":[{"op":"KnockOutSelf"}]}},
 {"name":"Duck","kind":"Pokemon","hp":70,"type":"Water","attacks":[],"ability":{"name":"Damp","trigger":"Passive","effects":[{"op":"PassiveAbilityLock","side":"Both","where":"All","filter":{"ability_kos_self":true}}]}},
 {"name":"Jelly","kind":"Pokemon","hp":100,"type":"Psychic","attacks":[],"ability":{"name":"Curse","trigger":"Passive","effects":[{"op":"PassiveOppCantPlay","filter":{"kind":"ItemOrTool"},"active_only":true}]}},
 {"name":"Jammer","kind":"Pokemon","hp":100,"type":"Psychic","attacks":[{"name":"Jam","cost":[],"damage":10,"effects":[{"op":"OppEvolveLock"}]}]},
 {"name":"Tera","kind":"Pokemon","hp":200,"type":"Fire","tags":["tera"],"attacks":[{"name":"Big","cost":[],"damage":300},{"name":"Signal","cost":[],"damage":300,"effects":[{"op":"ExtraPrizeIfKo","n":1}]}]},
 {"name":"Exmon","kind":"Pokemon","hp":200,"type":"Water","ex":true,"attacks":[{"name":"Tap","cost":[],"damage":10}]},
 {"name":"Lillie's Mon","kind":"Pokemon","hp":200,"type":"Water","ex":true,"attacks":[{"name":"Tap","cost":[],"damage":10}]},
 {"name":"Briar","kind":"Supporter","effects":[{"op":"TurnPrizeBonus","n":1,"attacker":{"tera":true}}]},
 {"name":"Pearl","kind":"Tool","effects":[],"prize_reduce":{"n":1,"holder":{"owner":"Lillie"}}},
 {"name":"Recon","kind":"Pokemon","hp":90,"type":"Dragon","attacks":[],"ability":{"name":"Recon Directive","trigger":"Activated","effects":[{"op":"Search","n":1,"min":1,"from":"Top","look":2,"rest":"Bottom"}]}},
 {"name":"Cipher","kind":"Supporter","effects":[{"op":"Search","n":2,"min":2,"dest":"Top"}]},
 {"name":"Brock","kind":"Supporter","effects":[{"op":"Search","n":2,"filter":{"stage":0},"alt":{"evolution":true},"n_alt":1,"exclusive":true}]},
 {"name":"Colorful","kind":"Item","effects":[{"op":"Search","n":3,"filter":{"kind":"BasicEnergy"},"distinct_types":true}]},
 {"name":"Explorer","kind":"Supporter","effects":[{"op":"Search","n":2,"min":2,"from":"Top","look":6,"rest":"Discard"}]},
 {"name":"Lucian","kind":"Supporter","effects":[{"op":"HandToBottom","both":true},{"op":"CoinDraw","heads":6,"tails":3,"both":true,"if_any":true}]},
 {"name":"Ticket","kind":"Item","effects":[{"op":"ReplacePrizes"}]},
 {"name":"Rosa","kind":"Supporter","effects":[{"op":"Attach","from":"Discard","n":2,"filter":{"kind":"BasicEnergy"},"to":{"filter":{"stage":2}},"one_target":true}]},
 {"name":"Janine","kind":"Supporter","effects":[{"op":"Attach","from":"Deck","n":2,"filter":{"kind":"BasicEnergy","type":"Fire"},"to":{"filter":{"type":"Fire"}},"distinct_targets":true},{"op":"SkipUnless","cond":{"c":"SelHasActive"},"n":1},{"op":"OwnActiveStatus","status":"Poisoned"}]},
 {"name":"Surge","kind":"Pokemon","hp":140,"type":"Fire","attacks":[],"ability":{"name":"Sinister Surge","trigger":"Activated","effects":[{"op":"Attach","from":"Deck","n":1,"filter":{"kind":"BasicEnergy","type":"Fire"},"to":{"where":"Bench","filter":{"type":"Fire"}}},{"op":"SkipUnless","cond":{"c":"XGe","n":1},"n":1},{"op":"PlaceOwnCounters","n":2,"target":"Sel"}]}},
 {"name":"Gwynn","kind":"Supporter","effects":[{"op":"DiscardFromHand","n":2,"min":1,"upto":true,"filter":{"kind":"Pokemon"}},{"op":"DrawX","per":3}]},
 {"name":"Eri","kind":"Supporter","effects":[{"op":"Search","from":"OppHand","n":2,"filter":{"kind":"Item"},"dest":"Discard"}]},
 {"name":"Trimmer","kind":"Item","effects":[{"op":"OppDiscardTo","n":5},{"op":"DiscardTo","n":5}]},
 {"name":"Bolt","kind":"Pokemon","hp":240,"type":"Dragon","attacks":[{"name":"Thunder","cost":[],"damage":0,"effects":[{"op":"DiscardEnergy","who":"OwnAny","n":60,"upto":true,"filter":{"kind":"BasicEnergy"}},{"op":"PerX","per":70}]}]},
 {"name":"Pump","kind":"Pokemon","hp":210,"type":"Water","attacks":[{"name":"Pump","cost":[],"damage":100,"effects":[{"op":"Optional","n":2},{"op":"DiscardEnergy","who":"Self","n":3,"dest":"Deck"},{"op":"Snipe","amount":120}]}]},
 {"name":"Shifter","kind":"Pokemon","hp":60,"type":"Psychic","attacks":[{"name":"Shift","cost":[],"damage":0,"effects":[{"op":"MoveEnergy","from":"OppAny","to":"OppOther","n":1}]}]},
 {"name":"Kieran","kind":"Supporter","effects":[],"modes":[[{"op":"Switch"}],[{"op":"TurnBonus","amount":30,"vs_ex":true}]]},
 {"name":"Tome","kind":"Item","play_pair":true,"effects":[{"op":"Require","cond":{"c":"DiscardHas","n":1,"filter":{"stage":0}}},{"op":"SwapFromDiscard","filter":{"stage":0}}]},
 {"name":"Scrapper","kind":"Item","effects":[{"op":"DiscardTools","n":2,"upto":true,"sides":"Both"}]},
 {"name":"Scoop","kind":"Item","effects":[{"op":"ToHand"}]},
 {"name":"Factory","kind":"Stadium","effects":[],"action":[{"op":"Require","cond":{"c":"PlayedSupporter","filter":{"name_has":"Rocket"}}},{"op":"Draw","n":2}]},
 {"name":"Team Rocket's Helper","kind":"Supporter","effects":[{"op":"Draw","n":1}]},
 {"name":"City","kind":"Stadium","effects":[],"action":[{"op":"Require","cond":{"c":"BenchSpace"}},{"op":"Search","n":1,"filter":{"stage":0},"dest":"Bench"},{"op":"EndTurn"}]},
 {"name":"Potion","kind":"Item","effects":[{"op":"Heal","amount":30}]}
]"#;

fn syn2() -> Pool {
    Pool::from_json(SYN2).unwrap()
}

/// Both decks get `n` copies of `c` (for draws), both players 6 Prizes of `c`.
fn stock(g: &mut Game, c: u16, n: usize) {
    for q in 0..2 {
        for _ in 0..n {
            g.p[q].deck.push(c);
        }
        while g.p[q].prizes.len() < 6 {
            g.p[q].prizes.push(c);
        }
    }
}

/// Answer every open decision with the first non-StopPick answer.
fn drain(pool: &Pool, g: &mut Game) {
    let mut guard = 0;
    while let Phase::Choose(_) = g.phase {
        let l = legal(pool, g);
        let a = *l.iter().find(|a| !matches!(a, Action::StopPick)).unwrap_or(&l[0]);
        g.step(pool, a);
        guard += 1;
        assert!(guard < 100);
    }
}

// --------------------------------------------------------------------- F05

#[test]
fn f05_festival_grounds_and_cure_on_attach() {
    let pool = syn2();
    let (pois, mon, fire, grounds) = (id(&pool, "Poisoner"), id(&pool, "Mon"), id(&pool, "Fire Energy"), id(&pool, "Grounds"));
    // an Active with energy can't be poisoned
    let mut g = blank(&pool, mon);
    put(&mut g, 0, pois);
    put(&mut g, 1, mon);
    stock(&mut g, mon, 5);
    g.stadium = grounds;
    g.stadium_owner = 1;
    attach(&pool, &mut g, 1, 0, fire);
    g.step(&pool, Action::Attack(0));
    assert_eq!(g.p[1].status, 0, "Festival Grounds: energy-holding Active is immune");
    // without energy it is poisoned; attaching energy later cures it
    let mut g = blank(&pool, mon);
    put(&mut g, 0, pois);
    put(&mut g, 1, mon);
    stock(&mut g, mon, 5);
    g.stadium = grounds;
    g.stadium_owner = 1;
    g.p[1].hand.push(fire);
    g.step(&pool, Action::Attack(0));
    assert_eq!(g.cur, 1);
    assert_eq!(g.p[1].status & POISON, POISON);
    let h = hand_idx(&g, 1, fire);
    g.step(&pool, Action::Attach(h, 0));
    assert_eq!(g.p[1].status, 0, "attaching energy cures (recovers from all conditions)");
}

#[test]
fn f05_insomnia_and_bubbly_water() {
    let pool = syn2();
    let (pois, owl, wall, bubbly, mon) = (id(&pool, "Poisoner"), id(&pool, "Owl"), id(&pool, "Wall"), id(&pool, "Bubbly"), id(&pool, "Mon"));
    for (def, energy, atk, want) in [(owl, None, 1u8, 0u8), (owl, None, 0, POISON), (wall, Some(bubbly), 0, 0), (mon, Some(bubbly), 0, POISON)] {
        let mut g = blank(&pool, mon);
        put(&mut g, 0, pois);
        put(&mut g, 1, def);
        stock(&mut g, mon, 5);
        if let Some(e) = energy {
            attach(&pool, &mut g, 1, 0, e);
        }
        g.step(&pool, Action::Attack(atk));
        assert_eq!(g.p[1].status, want, "{} attack {atk}", pool.card(def).name);
    }
}

#[test]
fn f05_center_lady_targets_a_conditioned_active_and_cures() {
    let pool = syn2();
    let (mon, lady) = (id(&pool, "Mon"), id(&pool, "Lady"));
    let mut g = blank(&pool, mon);
    put(&mut g, 0, mon);
    put(&mut g, 0, mon);
    put(&mut g, 1, mon);
    g.p[0].status = POISON | CONF;
    g.p[0].hand.push(lady);
    let l = legal(&pool, &g);
    assert!(l.contains(&Action::Trainer(0, 0)) && !l.contains(&Action::Trainer(0, 1)), "undamaged Active with a condition is a target, the healthy Bench isn't: {l:?}");
    g.step(&pool, Action::Trainer(0, 0));
    assert_eq!(g.p[0].status, 0);
}

// --------------------------------------------------------------------- F06

#[test]
fn f06_lock_this_attack_only() {
    let pool = syn2();
    let (kora, wall) = (id(&pool, "Kora"), id(&pool, "Wall"));
    let mut g = blank(&pool, kora);
    put(&mut g, 0, kora);
    put(&mut g, 1, wall);
    stock(&mut g, wall, 5);
    g.step(&pool, Action::Attack(1)); // Blow
    g.step(&pool, Action::EndTurn); // opponent passes
    assert_eq!((g.cur, g.turn), (0, 5));
    let l = legal(&pool, &g);
    assert!(l.contains(&Action::Attack(0)) && !l.contains(&Action::Attack(1)), "{l:?}");
}

#[test]
fn f06_torment_locks_the_chosen_defender_attack() {
    let pool = syn2();
    let (tor, kora) = (id(&pool, "Tormentor"), id(&pool, "Kora"));
    let mut g = blank(&pool, tor);
    put(&mut g, 0, tor);
    put(&mut g, 1, kora);
    stock(&mut g, tor, 5);
    g.step(&pool, Action::Attack(0));
    assert_eq!(g.choice.kind, ChoiceKind::PickOpt);
    assert_eq!(legal(&pool, &g).len(), 2);
    assert_eq!(hint_choice(&pool, &g, &legal(&pool, &g)), Some(Action::PickOpt(1)), "hint: the hardest-hitting attack");
    g.step(&pool, Action::PickOpt(0)); // lock Fang instead
    assert_eq!(g.cur, 1);
    let l = legal(&pool, &g);
    assert!(!l.contains(&Action::Attack(0)) && l.contains(&Action::Attack(1)), "{l:?}");
}

#[test]
fn f06_flutter_mane_and_damp() {
    let pool = syn2();
    let (flut, drawer, blaster, duck, mon) = (id(&pool, "Flutter"), id(&pool, "Drawer"), id(&pool, "Blaster"), id(&pool, "Duck"), id(&pool, "Mon"));
    let mut g = blank(&pool, mon);
    put(&mut g, 0, drawer);
    put(&mut g, 0, drawer);
    put(&mut g, 1, flut);
    put(&mut g, 1, mon);
    stock(&mut g, mon, 5);
    let l = legal(&pool, &g);
    assert!(!l.contains(&Action::Ability(0)) && l.contains(&Action::Ability(1)), "only the Active is locked: {l:?}");
    g.p[1].slots.swap(0, 1); // Flutter Mane to the Bench: no lock
    assert!(legal(&pool, &g).contains(&Action::Ability(0)));
    // Damp: KnockOutSelf abilities are gone on both sides while Duck is in play
    let mut g = blank(&pool, mon);
    put(&mut g, 0, blaster);
    put(&mut g, 0, blaster);
    put(&mut g, 1, mon);
    stock(&mut g, mon, 5);
    assert!(legal(&pool, &g).contains(&Action::Ability(0)));
    put(&mut g, 1, duck);
    let l = legal(&pool, &g);
    assert!(!l.contains(&Action::Ability(0)) && !l.contains(&Action::Ability(1)), "{l:?}");
}

#[test]
fn f06_play_locks() {
    let pool = syn2();
    let (jelly, mon, mon2, potion, lady, jammer) = (id(&pool, "Jelly"), id(&pool, "Mon"), id(&pool, "Mon2"), id(&pool, "Potion"), id(&pool, "Lady"), id(&pool, "Jammer"));
    let mut g = blank(&pool, mon);
    put(&mut g, 0, mon);
    put(&mut g, 1, jelly);
    g.p[0].slots[0].damage = 50;
    g.p[0].hand.push(potion);
    g.p[0].hand.push(lady);
    let l = legal(&pool, &g);
    assert!(!l.iter().any(|a| matches!(a, Action::Trainer(0, _))) && l.contains(&Action::Trainer(1, 0)), "Items locked, Supporters not: {l:?}");
    // Evolution Jammer: the opponent can't evolve from hand next turn
    let mut g = blank(&pool, jammer);
    put(&mut g, 0, jammer);
    put(&mut g, 1, mon);
    stock(&mut g, mon, 5);
    g.p[1].hand.push(mon2);
    g.step(&pool, Action::Attack(0));
    assert_eq!(g.cur, 1);
    assert!(!legal(&pool, &g).iter().any(|a| matches!(a, Action::Evolve(..))));
}

// --------------------------------------------------------------------- F07

#[test]
fn f07_briar_extra_prize_and_signal() {
    let pool = syn2();
    let (tera, exmon, briar, mon) = (id(&pool, "Tera"), id(&pool, "Exmon"), id(&pool, "Briar"), id(&pool, "Mon"));
    let mut g = blank(&pool, tera);
    put(&mut g, 0, tera);
    put(&mut g, 1, exmon);
    put(&mut g, 1, mon);
    stock(&mut g, mon, 5);
    g.p[0].hand.push(briar);
    g.step(&pool, Action::Trainer(0, 0));
    g.step(&pool, Action::Attack(0));
    assert_eq!(g.p[0].prizes.len(), 3, "2-prize ex + Briar = 3 Prizes");
    assert!(g.p[1].ko_by_atk & 1 != 0);
    // ExtraPrizeIfKo on a 1-prize Pokémon
    let mut g = blank(&pool, tera);
    put(&mut g, 0, tera);
    put(&mut g, 1, mon);
    put(&mut g, 1, mon);
    stock(&mut g, mon, 5);
    g.step(&pool, Action::Attack(1));
    assert_eq!(g.p[0].prizes.len(), 4);
}

#[test]
fn f07_pearl_and_legacy_energy() {
    let pool = syn2();
    let (tera, lmon, exmon, pearl, legacy, mon) = (id(&pool, "Tera"), id(&pool, "Lillie's Mon"), id(&pool, "Exmon"), id(&pool, "Pearl"), id(&pool, "Legacy"), id(&pool, "Mon"));
    let mut g = blank(&pool, tera);
    put(&mut g, 0, tera);
    put(&mut g, 1, lmon);
    put(&mut g, 1, mon);
    stock(&mut g, mon, 5);
    g.p[1].slots[0].tool = pearl;
    g.step(&pool, Action::Attack(0));
    assert_eq!(g.p[0].prizes.len(), 5, "Lillie's Pearl: 1 fewer");
    // Legacy Energy works once per game
    let mut g = blank(&pool, tera);
    put(&mut g, 0, tera);
    put(&mut g, 1, exmon);
    put(&mut g, 1, exmon);
    stock(&mut g, mon, 8);
    attach(&pool, &mut g, 1, 0, legacy);
    attach(&pool, &mut g, 1, 1, legacy);
    g.step(&pool, Action::Attack(0));
    assert_eq!(g.p[0].prizes.len(), 5);
    assert!(g.p[1].legacy_used);
    g.step(&pool, Action::Promote(0));
    assert_eq!(g.cur, 1);
    // KoLastTurn{by_attack} on the opponent's side now
    g.step(&pool, Action::EndTurn);
    g.step(&pool, Action::Attack(0));
    assert_eq!(g.p[0].prizes.len(), 3, "second Legacy Energy no longer reduces");
}

#[test]
fn f07_ko_by_attack_condition() {
    let pool = syn2();
    let (tera, mon, pois) = (id(&pool, "Tera"), id(&pool, "Mon"), id(&pool, "Poisoner"));
    let by = Cond::KoLastTurn { by_attack: true };
    let any = Cond::KoLastTurn { by_attack: false };
    // KO by attack damage
    let mut g = blank(&pool, tera);
    put(&mut g, 0, tera);
    put(&mut g, 1, mon);
    put(&mut g, 1, mon);
    stock(&mut g, mon, 5);
    g.step(&pool, Action::Attack(0));
    g.step(&pool, Action::Promote(0));
    assert!(g.cond(&pool, 1, 0, &by) && g.cond(&pool, 1, 0, &any));
    // KO by poison at Pokémon Checkup: not by attack
    let mut g = blank(&pool, pois);
    put(&mut g, 0, pois);
    put(&mut g, 1, mon);
    put(&mut g, 1, mon);
    stock(&mut g, mon, 5);
    g.p[1].slots[0].damage = 90;
    g.step(&pool, Action::Attack(0));
    g.step(&pool, Action::Promote(0));
    assert_eq!(g.cur, 1);
    assert!(!g.cond(&pool, 1, 0, &by) && g.cond(&pool, 1, 0, &any));
}

// --------------------------------------------------------------------- F11

#[test]
fn f11_recon_directive_rest_to_bottom() {
    let pool = syn2();
    let (recon, mon, wall, fire) = (id(&pool, "Recon"), id(&pool, "Mon"), id(&pool, "Wall"), id(&pool, "Fire Energy"));
    let mut g = blank(&pool, mon);
    put(&mut g, 0, recon);
    put(&mut g, 1, mon);
    for c in [mon, wall, fire] {
        g.p[0].deck.push(c); // top = fire, then wall
    }
    g.step(&pool, Action::Ability(0));
    let l = legal(&pool, &g);
    assert!(!l.contains(&Action::StopPick) && l.contains(&Action::Pick(fire)) && l.contains(&Action::Pick(wall)) && !l.contains(&Action::Pick(mon)), "{l:?}");
    g.step(&pool, Action::Pick(fire));
    assert_eq!(g.p[0].deck.as_slice(), &[wall, mon], "the other card is on the bottom");
    assert_eq!(g.p[0].known_bottom, 1);
    assert!(g.p[0].hand.as_slice().contains(&fire));
}

#[test]
fn f11_ciphermaniac_order_survives_determinize() {
    let pool = syn2();
    let (cipher, mon, fire, grass, water) = (id(&pool, "Cipher"), id(&pool, "Mon"), id(&pool, "Fire Energy"), id(&pool, "Grass Energy"), id(&pool, "Water Energy"));
    let mut g = blank(&pool, mon);
    put(&mut g, 0, mon);
    put(&mut g, 1, mon);
    stock(&mut g, mon, 5);
    for _ in 0..6 {
        g.p[0].deck.push(water);
        g.p[0].deck.push(mon);
    }
    g.p[0].deck.push(fire);
    g.p[0].deck.push(grass);
    g.p[0].hand.push(cipher);
    g.step(&pool, Action::Trainer(0, 0));
    assert!(!legal(&pool, &g).contains(&Action::StopPick), "must take 2");
    g.step(&pool, Action::Pick(grass));
    g.step(&pool, Action::Pick(fire));
    let d = g.p[0].deck.as_slice();
    assert_eq!(&d[d.len() - 2..], &[fire, grass], "first pick on top");
    assert_eq!(g.p[0].known_top, 2);
    for seed in 0..20 {
        let dz = g.determinize(0, seed);
        let d = dz.p[0].deck.as_slice();
        assert_eq!(&d[d.len() - 2..], &[fire, grass]);
        assert_eq!(dz.card_count(0), g.card_count(0));
    }
    // the next two draws are the picked cards, in order; then the knowledge is used up
    g.step(&pool, Action::EndTurn);
    g.step(&pool, Action::EndTurn);
    assert!(g.p[0].hand.as_slice().contains(&grass));
    assert_eq!(g.p[0].known_top, 1);
}

#[test]
fn f11_brock_exclusive_pools_and_distinct_types() {
    let pool = syn2();
    let (brock, mon, mon2, wall, colorful, fire, grass) = (id(&pool, "Brock"), id(&pool, "Mon"), id(&pool, "Mon2"), id(&pool, "Wall"), id(&pool, "Colorful"), id(&pool, "Fire Energy"), id(&pool, "Grass Energy"));
    let mut g = blank(&pool, mon);
    put(&mut g, 0, mon);
    put(&mut g, 1, mon);
    for c in [mon, wall, mon2, mon2] {
        g.p[0].deck.push(c);
    }
    g.p[0].hand.push(brock);
    g.step(&pool, Action::Trainer(0, 0));
    assert!(legal(&pool, &g).contains(&Action::Pick(mon2)));
    g.step(&pool, Action::Pick(mon2));
    assert_eq!(g.phase, Phase::Main, "after an Evolution, no more picks");
    // after a Basic: only Basics
    let mut g = blank(&pool, mon);
    put(&mut g, 0, mon);
    put(&mut g, 1, mon);
    for c in [mon, wall, mon2] {
        g.p[0].deck.push(c);
    }
    g.p[0].hand.push(brock);
    g.step(&pool, Action::Trainer(0, 0));
    g.step(&pool, Action::Pick(mon));
    assert!(!legal(&pool, &g).contains(&Action::Pick(mon2)));
    // different types
    let mut g = blank(&pool, mon);
    put(&mut g, 0, mon);
    put(&mut g, 1, mon);
    for c in [fire, fire, grass] {
        g.p[0].deck.push(c);
    }
    g.p[0].hand.push(colorful);
    g.step(&pool, Action::Trainer(0, 0));
    g.step(&pool, Action::Pick(fire));
    let l = legal(&pool, &g);
    assert!(!l.contains(&Action::Pick(fire)) && l.contains(&Action::Pick(grass)), "{l:?}");
}

#[test]
fn f11_explorer_lucian_ticket() {
    let pool = syn2();
    let (explorer, lucian, ticket, mon, fire, wall) = (id(&pool, "Explorer"), id(&pool, "Lucian"), id(&pool, "Ticket"), id(&pool, "Mon"), id(&pool, "Fire Energy"), id(&pool, "Wall"));
    let mut g = blank(&pool, mon);
    put(&mut g, 0, mon);
    put(&mut g, 1, mon);
    for k in 0..10 {
        g.p[0].deck.push(if k % 2 == 0 { fire } else { wall });
    }
    g.p[0].hand.push(explorer);
    g.step(&pool, Action::Trainer(0, 0));
    g.step(&pool, Action::Pick(fire));
    g.step(&pool, Action::Pick(wall));
    assert_eq!((g.p[0].deck.len(), g.p[0].discard.len(), g.p[0].hand.len()), (4, 5, 2), "the other 4 are discarded");
    // Lucian: hands to the bottom, then 6 or 3 cards each
    let mut g = blank(&pool, mon);
    put(&mut g, 0, mon);
    put(&mut g, 1, mon);
    stock(&mut g, mon, 10);
    g.p[0].hand.push(lucian);
    g.p[0].hand.push(fire);
    g.p[1].hand.push(wall);
    g.step(&pool, Action::Trainer(0, 0));
    for q in 0..2 {
        assert!(matches!(g.p[q].hand.len(), 3 | 6), "{}", g.p[q].hand.len());
    }
    assert_eq!(g.p[0].deck.c[0], fire);
    assert_eq!(g.p[1].deck.c[0], wall);
    // Redeemable Ticket keeps every card
    let mut g = blank(&pool, mon);
    put(&mut g, 0, mon);
    put(&mut g, 1, mon);
    stock(&mut g, mon, 10);
    g.p[0].prizes.c[0] = fire;
    g.p[0].hand.push(ticket);
    let before = g.card_count(0);
    g.step(&pool, Action::Trainer(0, 0));
    assert_eq!((g.card_count(0), g.p[0].prizes.len()), (before, 6));
    assert!(g.p[0].deck.as_slice()[..6].contains(&fire), "old Prizes are on the bottom");
}

// --------------------------------------------------------------------- F12

#[test]
fn f12_rosa_one_stage2_target() {
    let pool = syn2();
    let (rosa, mon, mon3, fire) = (id(&pool, "Rosa"), id(&pool, "Mon"), id(&pool, "Mon3"), id(&pool, "Fire Energy"));
    let mut g = blank(&pool, mon);
    put(&mut g, 0, mon);
    put(&mut g, 0, mon3);
    put(&mut g, 1, mon);
    g.p[0].discard.push(fire);
    g.p[0].discard.push(fire);
    g.p[0].hand.push(rosa);
    g.step(&pool, Action::Trainer(0, 0));
    // the only Stage 2 is the recipient (auto); then up to 2 cards
    assert_eq!(g.choice.kind, ChoiceKind::PickCard);
    g.step(&pool, Action::Pick(fire));
    g.step(&pool, Action::Pick(fire));
    assert_eq!((g.p[0].slots[0].n_energy, g.p[0].slots[1].n_energy), (0, 2));
    assert_eq!(g.x, 2);
}

#[test]
fn f12_janine_poisons_only_when_the_active_got_energy() {
    let pool = syn2();
    let (janine, mon, wall, fire) = (id(&pool, "Janine"), id(&pool, "Mon"), id(&pool, "Wall"), id(&pool, "Fire Energy"));
    for to_active in [true, false] {
        let mut g = blank(&pool, mon);
        put(&mut g, 0, mon);
        put(&mut g, 0, mon);
        put(&mut g, 0, wall);
        put(&mut g, 1, mon);
        for _ in 0..3 {
            g.p[0].deck.push(fire);
        }
        g.p[0].hand.push(janine);
        g.step(&pool, Action::Trainer(0, 0));
        g.step(&pool, Action::Pick(fire));
        let l = legal(&pool, &g);
        assert_eq!(l, vec![own(0), own(1)], "Darkness-type rule: the Water Wall can't receive");
        g.step(&pool, own(1));
        if to_active {
            g.step(&pool, Action::Pick(fire)); // the recipient (own 0) is the only one left: automatic
        } else {
            g.step(&pool, Action::StopPick);
        }
        assert_eq!(g.phase, Phase::Main);
        assert_eq!(g.p[0].slots[0].n_energy, to_active as u8);
        assert_eq!(g.p[0].status & POISON != 0, to_active);
    }
}

#[test]
fn f12_toxtricity_counters_on_the_recipient() {
    let pool = syn2();
    let (surge, mon, wall, fire) = (id(&pool, "Surge"), id(&pool, "Mon"), id(&pool, "Wall"), id(&pool, "Fire Energy"));
    let mut g = blank(&pool, mon);
    put(&mut g, 0, surge);
    put(&mut g, 0, wall);
    put(&mut g, 0, mon);
    put(&mut g, 1, mon);
    g.p[0].deck.push(fire);
    g.step(&pool, Action::Ability(0));
    g.step(&pool, Action::Pick(fire));
    assert_eq!(g.p[0].slots[2].n_energy, 1, "only the Benched Fire Pokémon can receive");
    assert_eq!(g.p[0].slots[2].damage, 20);
    assert_eq!(g.p[0].slots[0].damage + g.p[0].slots[1].damage, 0);
}

// --------------------------------------------------------------------- F13

#[test]
fn f13_gwynn_eri_trimmer() {
    let pool = syn2();
    let (gwynn, eri, trimmer, mon, wall, fire, potion, ticket, lady) =
        (id(&pool, "Gwynn"), id(&pool, "Eri"), id(&pool, "Trimmer"), id(&pool, "Mon"), id(&pool, "Wall"), id(&pool, "Fire Energy"), id(&pool, "Potion"), id(&pool, "Ticket"), id(&pool, "Lady"));
    // Gwynn: 2 discards, 6 draws
    let mut g = blank(&pool, mon);
    put(&mut g, 0, mon);
    put(&mut g, 1, mon);
    stock(&mut g, fire, 10);
    for c in [gwynn, mon, wall, fire] {
        g.p[0].hand.push(c);
    }
    g.step(&pool, Action::Trainer(0, 0));
    assert!(!legal(&pool, &g).contains(&Action::StopPick), "at least 1");
    g.step(&pool, Action::Pick(mon));
    assert!(legal(&pool, &g).contains(&Action::StopPick), "up to 2");
    g.step(&pool, Action::Pick(wall));
    assert_eq!(g.p[0].hand.len(), 7);
    // Eri: the opponent's hand is revealed (and remembered), I discard up to 2 Items
    let mut g = blank(&pool, mon);
    g.track_info = true;
    put(&mut g, 0, mon);
    put(&mut g, 1, mon);
    for c in [potion, potion, ticket, lady] {
        g.p[1].hand.push(c);
    }
    g.p[0].hand.push(eri);
    g.step(&pool, Action::Trainer(0, 0));
    assert_eq!(g.phase, Phase::Choose(0));
    g.step(&pool, Action::Pick(ticket));
    g.step(&pool, Action::Pick(potion));
    let mut h = g.p[1].hand.as_slice().to_vec();
    h.sort();
    assert_eq!(h, {
        let mut v = vec![potion, lady];
        v.sort();
        v
    });
    let mut k = g.p[1].known_hand.as_slice().to_vec();
    k.sort();
    assert_eq!(k, h, "the rest of the revealed hand stays known");
    // Hand Trimmer: the opponent discards first (its choice), then me
    let mut g = blank(&pool, mon);
    put(&mut g, 0, mon);
    put(&mut g, 1, mon);
    g.p[0].hand.push(trimmer);
    for _ in 0..7 {
        g.p[0].hand.push(fire);
        g.p[1].hand.push(wall);
    }
    g.p[1].hand.push(lady);
    g.step(&pool, Action::Trainer(0, 0));
    assert_eq!(g.phase, Phase::Choose(1));
    drain(&pool, &mut g);
    assert_eq!((g.p[0].hand.len(), g.p[1].hand.len()), (5, 5));
}

// --------------------------------------------------------------------- F14

#[test]
fn f14_bellowing_thunder_any_basic_from_any_pokemon() {
    let pool = syn2();
    let (bolt, mon, wall, fire, water, spark) = (id(&pool, "Bolt"), id(&pool, "Mon"), id(&pool, "Wall"), id(&pool, "Fire Energy"), id(&pool, "Water Energy"), id(&pool, "Spark"));
    let mut g = blank(&pool, bolt);
    put(&mut g, 0, bolt);
    put(&mut g, 0, mon);
    put(&mut g, 1, wall);
    stock(&mut g, mon, 5);
    attach(&pool, &mut g, 0, 0, fire);
    attach(&pool, &mut g, 0, 0, fire);
    attach(&pool, &mut g, 0, 0, spark);
    attach(&pool, &mut g, 0, 1, water);
    g.step(&pool, Action::Attack(0));
    let mut guard = 0;
    while let Phase::Choose(_) = g.phase {
        let l = legal(&pool, &g);
        assert!(!l.contains(&Action::Pick(spark)), "Special Energy is not offered");
        let a = *l.iter().find(|a| !matches!(a, Action::StopPick)).unwrap();
        g.step(&pool, a);
        guard += 1;
        assert!(guard < 20);
    }
    assert_eq!(g.p[1].slots[0].damage, 210, "X = 3");
    assert_eq!(&g.p[0].slots[0].energy[..g.p[0].slots[0].n_energy as usize], &[spark]);
    assert_eq!(g.p[0].slots[1].n_energy, 0);
}

#[test]
fn f14_x_stop_hint_and_upto() {
    let pool = syn2();
    let (bolt, mon, fire) = (id(&pool, "Bolt"), id(&pool, "Mon"), id(&pool, "Fire Energy"));
    // 100 HP defender: 2 discards (140) KO; the hint stops there
    let mut g = blank(&pool, bolt);
    put(&mut g, 0, bolt);
    put(&mut g, 1, mon);
    put(&mut g, 1, mon);
    stock(&mut g, mon, 5);
    for _ in 0..4 {
        attach(&pool, &mut g, 0, 0, fire);
    }
    g.step(&pool, Action::Attack(0));
    for _ in 0..2 {
        let l = legal(&pool, &g);
        assert_eq!(hint_choice(&pool, &g, &l), Some(Action::Pick(fire)));
        g.step(&pool, Action::Pick(fire));
    }
    let l = legal(&pool, &g);
    assert_eq!(hint_choice(&pool, &g, &l), Some(Action::StopPick));
    g.step(&pool, Action::StopPick);
    assert_eq!(g.p[0].slots[0].n_energy, 2);
    assert_eq!(g.p[0].prizes.len(), 5);
}

#[test]
fn f14_torrential_pump_and_slight_shift() {
    let pool = syn2();
    let (pump, wall, water, shifter, mon, fire) = (id(&pool, "Pump"), id(&pool, "Wall"), id(&pool, "Water Energy"), id(&pool, "Shifter"), id(&pool, "Mon"), id(&pool, "Fire Energy"));
    let mut g = blank(&pool, pump);
    put(&mut g, 0, pump);
    put(&mut g, 1, wall);
    put(&mut g, 1, wall);
    stock(&mut g, wall, 5);
    for _ in 0..3 {
        attach(&pool, &mut g, 0, 0, water);
    }
    let deck = g.p[0].deck.len();
    g.step(&pool, Action::Attack(0));
    assert_eq!(g.choice.kind, ChoiceKind::YesNo);
    g.step(&pool, Action::PickOpt(1));
    assert_eq!(g.p[0].deck.len(), deck + 3, "3 Energy shuffled into the deck");
    assert_eq!((g.p[1].slots[0].damage, g.p[1].slots[1].damage), (100, 120));
    // Slight Shift: an Energy moves between the opponent's Pokémon (the attacker decides)
    let mut g = blank(&pool, shifter);
    put(&mut g, 0, shifter);
    put(&mut g, 1, wall);
    put(&mut g, 1, mon);
    stock(&mut g, wall, 5);
    attach(&pool, &mut g, 1, 0, fire);
    g.step(&pool, Action::Attack(0));
    assert_eq!((g.p[1].slots[0].n_energy, g.p[1].slots[1].n_energy), (0, 1));
    assert_eq!(g.card_count(1), 1 + 2 + 5 + 6);
}

// --------------------------------------------------------------------- F15

#[test]
fn f15_kieran_modes_tome_pairs_scrapper_scoop() {
    let pool = syn2();
    let (kieran, mon, wall, tome, scrapper, scoop, pearl) = (id(&pool, "Kieran"), id(&pool, "Mon"), id(&pool, "Wall"), id(&pool, "Tome"), id(&pool, "Scrapper"), id(&pool, "Scoop"), id(&pool, "Pearl"));
    let mut g = blank(&pool, mon);
    put(&mut g, 0, mon);
    put(&mut g, 0, mon);
    put(&mut g, 0, wall);
    put(&mut g, 1, mon);
    g.p[0].hand.push(kieran);
    let k: Vec<Action> = legal(&pool, &g).into_iter().filter(|a| matches!(a, Action::Trainer(0, _))).collect();
    assert_eq!(k, vec![Action::Trainer(0, 1), Action::Trainer(0, 2), Action::Trainer(0, 1 << 5)], "switch to 2 Benched + the damage mode");
    g.step(&pool, Action::Trainer(0, 1 << 5));
    assert_eq!(g.p[0].n_bonus, 1);
    // Transformation Tome needs two copies
    let mut g = blank(&pool, mon);
    put(&mut g, 0, mon);
    put(&mut g, 1, mon);
    g.p[0].slots[0].damage = 40;
    g.p[0].discard.push(wall);
    g.p[0].hand.push(tome);
    assert!(!legal(&pool, &g).iter().any(|a| matches!(a, Action::Trainer(..))));
    g.p[0].hand.push(tome);
    g.step(&pool, Action::Trainer(0, 0));
    assert_eq!(g.p[0].slots[0].top(), wall);
    assert_eq!(g.p[0].slots[0].damage, 40, "damage stays on the new Pokémon");
    assert_eq!(g.p[0].hand.len(), 0);
    assert_eq!(g.p[0].discard.as_slice().iter().filter(|&&c| c == tome).count(), 2);
    assert!(g.p[0].discard.as_slice().contains(&mon));
    // Tool Scrapper: the player picks whose tools
    let mut g = blank(&pool, mon);
    put(&mut g, 0, mon);
    put(&mut g, 1, mon);
    put(&mut g, 1, mon);
    g.p[0].slots[0].tool = pearl;
    g.p[1].slots[1].tool = pearl;
    g.p[0].hand.push(scrapper);
    g.step(&pool, Action::Trainer(0, 0));
    assert_eq!(hint_choice(&pool, &g, &legal(&pool, &g)), Some(opp(1)));
    g.step(&pool, opp(1));
    g.step(&pool, Action::StopPick);
    assert_eq!((g.p[0].slots[0].tool, g.p[1].slots[1].tool), (pearl, NONE));
    // Scoop Up: the Active and its cards to hand; a new Active is promoted
    let mut g = blank(&pool, mon);
    put(&mut g, 0, mon);
    put(&mut g, 0, wall);
    put(&mut g, 1, mon);
    attach(&pool, &mut g, 0, 0, id(&pool, "Fire Energy"));
    g.p[0].hand.push(scoop);
    g.step(&pool, Action::Trainer(0, 0));
    assert_eq!(g.p[0].hand.len(), 2);
    assert_eq!(g.p[0].slots[0].top(), wall, "the Benched Pokémon is the one left to promote");
}

// --------------------------------------------------------------------- F16

#[test]
fn f16_stadium_actions() {
    let pool = syn2();
    let (factory, helper, city, mon, wall) = (id(&pool, "Factory"), id(&pool, "Team Rocket's Helper"), id(&pool, "City"), id(&pool, "Mon"), id(&pool, "Wall"));
    let mut g = blank(&pool, mon);
    put(&mut g, 0, mon);
    put(&mut g, 1, mon);
    stock(&mut g, wall, 10);
    g.stadium = factory;
    g.stadium_owner = 1;
    g.p[0].hand.push(helper);
    assert!(!legal(&pool, &g).contains(&Action::StadiumAct), "not before a Team Rocket's Supporter");
    g.step(&pool, Action::Trainer(0, 0));
    assert!(legal(&pool, &g).contains(&Action::StadiumAct));
    let h = g.p[0].hand.len();
    g.step(&pool, Action::StadiumAct);
    assert_eq!(g.p[0].hand.len(), h + 2);
    assert!(!legal(&pool, &g).contains(&Action::StadiumAct), "once per turn");
    // Lumiose City: bench a Basic, then the turn ends
    let mut g = blank(&pool, mon);
    put(&mut g, 0, mon);
    put(&mut g, 1, mon);
    stock(&mut g, wall, 5);
    g.p[0].deck.push(mon);
    g.stadium = city;
    g.stadium_owner = 0;
    g.step(&pool, Action::StadiumAct);
    if let Phase::Choose(_) = g.phase {
        g.step(&pool, Action::Pick(wall));
    }
    assert_eq!(g.p[0].n, 2);
    assert_eq!((g.cur, g.turn), (1, 4), "the turn ended");
}

// --------------------------------------------------------------------- F29

fn real_lists(pool: &Pool) -> Vec<(String, Vec<u16>)> {
    let mut v = Vec::new();
    for t in std::fs::read_dir("decks/real").unwrap().flatten() {
        if let Ok(ds) = deck::load_dir(pool, &t.path().to_string_lossy()) {
            v.extend(ds);
        }
    }
    v
}

/// Everything both players can see of player q (multiset): in play, discard, stadium.
fn public_of(g: &Game, q: usize) -> Vec<u16> {
    let mut v = Vec::new();
    g.public_cards(q, true, &mut |c| v.push(c));
    v.sort();
    v
}

#[test]
fn f29_predictor_is_leave_one_out_and_keeps_public_info() {
    use ptcg::oppmodel::DeckModel;
    let Some(pool) = real() else { return };
    let lists = real_lists(&pool);
    let mut rng = Rng::new(29);
    let mut list = ActList::new();
    for gi in 0..8u64 {
        let d0 = lists[rng.below(lists.len() as u32) as usize].1.clone();
        let d1 = lists[rng.below(lists.len() as u32) as usize].1.clone();
        // leave-one-out: the model holds neither decklist in play
        let model = DeckModel::load(&pool, "decks/real", &[&d0, &d1]);
        let sorted = |d: &[u16]| {
            let mut v = d.to_vec();
            v.sort();
            v
        };
        for l in 0..model.len() {
            let mut v = Vec::new();
            for c in 0..pool.len() as u16 {
                for _ in 0..model.count(l, c) {
                    v.push(c);
                }
            }
            assert!(v != sorted(&d0) && v != sorted(&d1), "model list {} is a deck in play", model.names[l]);
        }
        let mut g = Game::new(&pool, &d0, &d1, gi);
        g.track_info = true;
        let mut steps = 0u64;
        while !g.is_over() && steps < 400 {
            g.legal(&pool, &mut list);
            if steps % 7 == 0 && g.turn > 0 {
                let obs = g.actor();
                let o = 1 - obs;
                let post = model.posterior(&g, o);
                // the posterior only reads public information: scrambling o's hidden cards changes nothing
                let mut h = g;
                let n = h.p[o].deck.len();
                for i in 0..n {
                    h.p[o].deck.c[i] = d0[i % d0.len()];
                }
                let post2 = model.posterior(&h, o);
                assert_eq!(post.w, post2.w, "posterior must not read hidden zones");
                let dz = g.determinize_with(&pool, obs, gi * 1000 + steps, &post, &model);
                assert_eq!((dz.card_count(0), dz.card_count(1)), (60, 60), "game {gi} step {steps}");
                for q in 0..2 {
                    assert_eq!(public_of(&dz, q), public_of(&g, q), "public zones of {q}");
                    assert_eq!(dz.p[q].hand.len(), g.p[q].hand.len());
                    assert_eq!(dz.p[q].deck.len(), g.p[q].deck.len());
                    assert_eq!(dz.p[q].prizes.len(), g.p[q].prizes.len());
                }
                let mut a = dz.p[obs].hand.as_slice().to_vec();
                let mut b = g.p[obs].hand.as_slice().to_vec();
                a.sort();
                b.sort();
                assert_eq!(a, b, "obs's own hand");
                for &c in g.p[o].known_hand.as_slice() {
                    assert!(dz.p[o].hand.as_slice().contains(&c), "known hand card kept");
                }
                let mut l2 = ActList::new();
                dz.legal(&pool, &mut l2);
                assert!(l2.n > 0);
            }
            let a = list.a[rng.below(list.n as u32) as usize];
            g.step(&pool, a);
            steps += 1;
        }
    }
}

#[test]
fn f29_posterior_finds_the_archetype() {
    use ptcg::oppmodel::DeckModel;
    let Some(pool) = real() else { return };
    let lists = real_lists(&pool);
    let (_, d) = lists.iter().find(|(n, _)| n.ends_with("_Dragapult")).expect("a Dragapult list");
    let model = DeckModel::load(&pool, "decks/real", &[d]);
    // turn 4: Dreepy / Drakloak / Dragapult ex of this list are in play
    let filler = id(&pool, "me2-63");
    let mut g = blank(&pool, filler);
    let line: Vec<u16> = {
        let mut v: Vec<u16> = d.iter().copied().filter(|&c| ["Dreepy", "Drakloak", "Dragapult ex"].contains(&pool.card(c).name.as_str())).collect();
        v.dedup();
        v
    };
    assert!(line.len() >= 2, "Dragapult line in {line:?}");
    for &c in &line {
        put(&mut g, 1, c);
    }
    put(&mut g, 0, filler);
    g.turn = 4;
    let post = model.posterior(&g, 1);
    let m = post.archetype_mass(&model, "Dragapult");
    assert!(m >= 0.8, "Dragapult mass {m}");
    // an off-meta deck still deals a valid 60
    let mut rng = Rng::new(3);
    let odd = deck::random_deck(&pool, &mut rng);
    let mut g = Game::new(&pool, &lists[0].1, &odd, 5);
    g.track_info = true;
    let mut list = ActList::new();
    for _ in 0..150 {
        if g.is_over() {
            break;
        }
        g.legal(&pool, &mut list);
        let a = list.a[rng.below(list.n as u32) as usize];
        g.step(&pool, a);
    }
    let post = model.posterior(&g, 1);
    for s in 0..10 {
        let dz = g.determinize_with(&pool, 0, s, &post, &model);
        assert_eq!((dz.card_count(0), dz.card_count(1)), (60, 60));
    }
}

/// Round-2 mechanics under random play with tracking on: card counts and determinize_with stay valid.
#[test]
fn r2_choice_fuzz_with_tracking() {
    use ptcg::oppmodel::DeckModel;
    let pool = syn2();
    let mut rng = Rng::new(1234);
    let mut list = ActList::new();
    let decks: Vec<Vec<u16>> = (0..8).map(|_| deck::random_deck(&pool, &mut rng)).collect();
    let model = DeckModel::from_lists(&pool, decks.iter().enumerate().map(|(i, d)| (format!("t/{:02}_Syn{}", i + 1, i % 3), d.clone())).collect(), &[]);
    for gi in 0..1500u64 {
        let d0 = deck::random_deck(&pool, &mut rng);
        let d1 = deck::random_deck(&pool, &mut rng);
        let mut g = Game::new(&pool, &d0, &d1, gi);
        g.track_info = gi % 2 == 0;
        let mut steps = 0;
        while !g.is_over() {
            g.legal(&pool, &mut list);
            assert!(list.n > 0, "no legal moves in {:?} {:?}", g.phase, g.choice.kind);
            if let Phase::Choose(_) = g.phase {
                assert!(list.n > 1, "single-option decision surfaced: {:?}", g.choice);
            }
            let a = list.a[rng.below(list.n as u32) as usize];
            g.step(&pool, a);
            for q in 0..2 {
                assert_eq!(g.card_count(q), 60, "game {gi} step {steps} after {a:?}");
            }
            if g.track_info && steps % 5 == 0 && g.turn > 0 {
                let obs = g.actor();
                let post = model.posterior(&g, 1 - obs);
                let dz = g.determinize_with(&pool, obs, steps, &post, &model);
                assert_eq!((dz.card_count(0), dz.card_count(1)), (60, 60));
            }
            steps += 1;
            assert!(steps < 20000);
        }
    }
}

// ------------------------------------------------- Round 2: real cards

#[test]
fn r2_cards_are_exact() {
    let Ok(text) = std::fs::read_to_string("data/coverage.json") else { return };
    let cov: serde_json::Value = serde_json::from_str(&text).unwrap();
    let st = &cov["status"];
    let r2 = [
        "sv6-149", "sv8pt5-108", "me1-123", "sv8-179", "me4-84", "dlr-132", "sv8pt5-77", "me3-78", // F05
        "me2pt5-39", "sv6pt5-40", "me2pt5-121", "me4-70", "sv8pt5-43", "me2pt5-126", "sv5-69", "me1-77", "sv8pt5-32", "me1-31", "rsv10pt5-45", "sv9-111", // F06
        "sv8pt5-100", "sv9-151", "sv6-167", "me55-72", "me2pt5-96", // F07
        "sv8pt5-105", "me2pt5-159", "sv8pt5-104", "sv9-146", "me1-12", "me2pt5-187", "sv8pt5-107", "sv6-157", "sv8pt5-172", "sv10-165", "sv9-156", "sv6pt5-50", "me2pt5-289", // F11
        "me3-84", "me2pt5-195", "sv8pt5-11", "me2pt5-287", "sv8pt5-112", "me2pt5-19", "sv8-75", "me2-68", "me3-43", "sv8pt5-14", "me4-79", "me2pt5-172", // F12
        "sv8pt5-136", "sv6pt5-54", "me5-78", "me1-86", "me4-80", "me2pt5-127", "sv10-153", "sv9-96", "sv5-150", "me3-79", "me2pt5-194", // F13
        "sv8pt5-27", "sv8pt5-176", "sv8pt5-166", "me4-61", "me2pt5-79", "zsv10pt5-40", "sv9-158", "me3-55", "me1-3", "zsv10pt5-83", "me2-41", "me4-22", // F14
        "sv8pt5-113", "me2pt5-212", "me4-115", "me2-91", "me4-109", "me2pt5-204", "me4-83", "me55-115", "sv9-157", "sv8pt5-128", "sv6-85", "sv6-147", // F15
        "me2pt5-203", "me3-77", "sv6-146", "sv10-169", "me1-129", "me4-114", // F16
    ];
    let pool: serde_json::Value = serde_json::from_str(&std::fs::read_to_string("data/real_cards.json").unwrap()).unwrap();
    let key_of = |id: &str| -> String {
        pool.as_array()
            .unwrap()
            .iter()
            .find(|c| c["printings"].as_array().map_or(false, |p| p.iter().any(|x| x == id)))
            .and_then(|c| c["id"].as_str())
            .unwrap_or(id)
            .to_string()
    };
    let bad: Vec<_> = r2.iter().filter(|k| st[key_of(k).as_str()].as_str() != Some("exact")).collect();
    assert!(bad.is_empty(), "not exact: {bad:?}");
}

#[test]
fn r2_real_naveen_purrloin_lisia_giovanni() {
    let Some(pool) = real() else { return };
    let filler = id(&pool, "me2-63");
    let fire = id(&pool, "Basic Fire Energy");
    // Naveen: with 6 other cards in hand at least 2 must go ("if you can't draw, you can't use this card")
    let naveen = id(&pool, "Naveen");
    let mut g = blank(&pool, filler);
    put(&mut g, 0, filler);
    put(&mut g, 1, filler);
    stock(&mut g, filler, 10);
    g.p[0].hand.push(naveen);
    for _ in 0..6 {
        g.p[0].hand.push(fire);
    }
    g.step(&pool, Action::Trainer(0, 0));
    // equal cards: the 2 required discards are automatic, then "any number" more
    assert_eq!(g.p[0].discard.as_slice().iter().filter(|&&c| c == fire).count(), 2);
    assert!(legal(&pool, &g).contains(&Action::StopPick));
    g.step(&pool, Action::StopPick);
    assert_eq!(g.p[0].hand.len(), 5);
    // N's Purrloin: a card of the opponent's revealed hand goes under their deck
    let purr = id(&pool, "sv9-96");
    let mut g = blank(&pool, filler);
    put(&mut g, 0, purr);
    put(&mut g, 1, filler);
    stock(&mut g, filler, 5);
    for t in 0..N_TYPES {
        g.p[0].slots[0].ecount[t] = 3;
    }
    g.p[0].slots[0].etotal = 6;
    g.p[1].hand.push(fire);
    g.p[1].hand.push(naveen);
    let i = pool.card(purr).attacks.iter().position(|a| a.name == "Thieving Swipe").unwrap();
    g.step(&pool, Action::Attack(i as u8));
    assert_eq!(g.phase, Phase::Choose(0), "the attacker chooses");
    g.step(&pool, Action::Pick(naveen));
    assert_eq!(g.p[1].deck.c[0], naveen);
    assert_eq!(g.card_count(1), 1 + 6 + 5 + 2 - 0);
    // Lisia's Appeal: only Benched Basics; the new Active is Confused
    let lisia = id(&pool, "Lisia's Appeal");
    let stage1 = pool.cards.iter().find(|c| c.is_pokemon() && c.stage == 1 && c.searchable()).unwrap().id;
    let mut g = blank(&pool, filler);
    put(&mut g, 0, filler);
    put(&mut g, 1, filler);
    put(&mut g, 1, stage1);
    put(&mut g, 1, filler);
    g.p[0].hand.push(lisia);
    let l: Vec<Action> = legal(&pool, &g).into_iter().filter(|a| matches!(a, Action::Trainer(..))).collect();
    assert_eq!(l, vec![Action::Trainer(0, 2)]);
    g.step(&pool, Action::Trainer(0, 2));
    assert_eq!(g.p[1].status & CONF, CONF);
    // Team Rocket's Giovanni: own TR switch, then a gust chosen by the player
    let gio = id(&pool, "Team Rocket's Giovanni");
    let tr = id(&pool, "me2pt5-126"); // Team Rocket's Murkrow
    let mut g = blank(&pool, filler);
    put(&mut g, 0, filler);
    put(&mut g, 0, tr);
    put(&mut g, 1, filler);
    put(&mut g, 1, filler);
    put(&mut g, 1, stage1);
    g.p[0].hand.push(gio);
    assert!(!legal(&pool, &g).iter().any(|a| matches!(a, Action::Trainer(..))), "the Active must be a Team Rocket's Pokémon");
    g.p[0].slots.swap(0, 1);
    put(&mut g, 0, tr);
    let l: Vec<Action> = legal(&pool, &g).into_iter().filter(|a| matches!(a, Action::Trainer(..))).collect();
    assert_eq!(l, vec![Action::Trainer(0, 2)], "only the Benched Team Rocket's Pokémon");
    g.step(&pool, Action::Trainer(0, 2));
    assert_eq!(g.choice.kind, ChoiceKind::PickSlot);
    g.step(&pool, opp(2));
    assert_eq!(g.p[1].slots[0].top(), stage1);
}

#[test]
fn r2_real_ditto_academy() {
    let Some(pool) = real() else { return };
    let filler = id(&pool, "me2-63");
    let ditto = id(&pool, "me55-115");
    let big = pool.cards.iter().find(|c| c.is_pokemon() && c.stage == 2 && c.searchable()).unwrap().id;
    let i = pool.card(ditto).attacks.iter().position(|a| a.name == "Surprisingly Transform").unwrap() as u8;
    let mut swapped = false;
    for seed in 0..16 {
        let mut g = blank(&pool, filler);
        g.rng = Rng::new(seed);
        put(&mut g, 0, ditto);
        put(&mut g, 1, filler);
        stock(&mut g, filler, 5);
        g.p[0].deck.push(big);
        g.p[0].slots[0].damage = 30;
        for t in 0..N_TYPES {
            g.p[0].slots[0].ecount[t] = 3;
        }
        g.p[0].slots[0].etotal = 6;
        let before = g.card_count(0);
        g.step(&pool, Action::Attack(i));
        if let Phase::Choose(0) = g.phase {
            g.step(&pool, Action::Pick(big));
            assert_eq!(g.p[0].slots[0].top(), big);
            assert_eq!(g.p[0].slots[0].damage, 30, "damage stays");
            assert!(g.p[0].deck.as_slice().contains(&ditto), "Ditto goes into the deck");
            swapped = true;
        }
        assert_eq!(g.card_count(0), before);
    }
    assert!(swapped);
    // Academy at Night: a hand card goes on top of the deck, and its owner remembers it
    let academy = id(&pool, "Academy at Night");
    let fire = id(&pool, "Basic Fire Energy");
    let mut g = blank(&pool, filler);
    put(&mut g, 0, filler);
    put(&mut g, 1, filler);
    stock(&mut g, filler, 5);
    g.stadium = academy;
    g.stadium_owner = 1;
    g.p[0].hand.push(fire);
    g.p[0].hand.push(filler);
    g.step(&pool, Action::StadiumAct);
    g.step(&pool, Action::Pick(fire));
    assert_eq!(g.p[0].deck.as_slice().last(), Some(&fire));
    assert_eq!(g.p[0].known_top, 1);
    assert!(!legal(&pool, &g).contains(&Action::StadiumAct));
}

// =====================================================================================
// Round 3 (FEATURES.md F18 F19 F09 F08 F24 F20 F21 F23 F22)
// =====================================================================================

const SYN3: &str = r#"[
 {"name":"Fire Energy","kind":"Energy","basic":true,"provides":["Fire"]},
 {"name":"Grass Energy","kind":"Energy","basic":true,"provides":["Grass"]},
 {"name":"Water Energy","kind":"Energy","basic":true,"provides":["Water"]},
 {"name":"Darkness Energy","kind":"Energy","basic":true,"provides":["Darkness"]},
 {"name":"Mist Energy","kind":"Energy","provides":["Colorless"],"prevent_effects":true},
 {"name":"Rocky Energy","kind":"Energy","provides":["Fighting"],"prevent_effects":true,"holder":{"type":"Fighting"}},
 {"name":"Growing Grass Energy","kind":"Energy","provides":["Grass"],"hp_bonus":20,"holder":{"type":"Grass"}},
 {"name":"Boomerang Energy","kind":"Energy","provides":["Colorless"],"boomerang":true},
 {"name":"Team Rocket's Energy","kind":"Energy","provides_flex":{"n":2,"types":["Psychic","Darkness"]},"attach_only":{"owner":"Team Rocket"}},
 {"name":"Ignition Energy","kind":"Energy","provides":["Colorless"],"provides_if":{"holder":{"evolution":true},"provides":["Colorless","Colorless","Colorless"]},"end_turn_discard":true},
 {"name":"Mon","kind":"Pokemon","hp":100,"type":"Fire","retreat":2,"attacks":[{"name":"Hit","cost":[],"damage":30}]},
 {"name":"Wall","kind":"Pokemon","hp":300,"type":"Water","retreat":1,"attacks":[{"name":"Tap","cost":[],"damage":10}]},
 {"name":"Weak","kind":"Pokemon","hp":30,"type":"Water","retreat":1,"attacks":[{"name":"Tap","cost":[],"damage":10}]},
 {"name":"Psy","kind":"Pokemon","hp":100,"type":"Psychic","attacks":[{"name":"Beam","cost":[],"damage":100}]},
 {"name":"Nuke","kind":"Pokemon","hp":100,"type":"Colorless","attacks":[{"name":"Boom","cost":[],"damage":400}]},
 {"name":"Big ex","kind":"Pokemon","hp":200,"type":"Fire","ex":true,"attacks":[{"name":"Burn","cost":[],"damage":100},{"name":"Daze","cost":[],"damage":0,"effects":[{"op":"Status","status":"Confused"}]}]},
 {"name":"Tera","kind":"Pokemon","hp":200,"type":"Water","tags":["tera"],"attacks":[{"name":"Wave","cost":["Water","Water","Colorless"],"damage":100}]},
 {"name":"Kyu","kind":"Pokemon","hp":130,"type":"Dragon","attacks":[{"name":"Trifrost","cost":["Water"],"damage":0,"effects":[
    {"op":"DiscardEnergy","who":"Self","all":true},{"op":"DamageMulti","targets":3,"amount":110,"distinct":true}]}],
    "ability":{"name":"Plasma Bane","trigger":"Passive","effects":[{"op":"Require","cond":{"c":"OppDiscardHas","n":1,"filter":{"name_has":"Colress"}}},{"op":"CostSet","attack":"Trifrost","cost":["Colorless"]}]}},
 {"name":"Colress's Experiment","kind":"Supporter","effects":[{"op":"Draw","n":1}]},
 {"name":"Crown","kind":"Pokemon","hp":220,"type":"Psychic","attacks":[{"name":"Twin Shotels","cost":[],"damage":0,"effects":[
    {"op":"DamageMulti","targets":2,"amount":50,"distinct":true,"ignore_wr":true,"ignore_fx_all":true}]}]},
 {"name":"Oil","kind":"Pokemon","hp":310,"type":"Grass","attacks":[{"name":"Oil Salvo","cost":[],"damage":0,"effects":[
    {"op":"DamageMulti","targets":6,"amount":20,"distinct":false,"ignore_wr":true}]}]},
 {"name":"Bolt","kind":"Pokemon","hp":130,"type":"Dragon","attacks":[{"name":"Storm","cost":[],"damage":0,"effects":[{"op":"PerEnergy","per":30},{"op":"ToTarget"}]}]},
 {"name":"Sneasel","kind":"Pokemon","hp":80,"type":"Darkness","attacks":[{"name":"Strike","cost":[],"damage":0,"effects":[{"op":"ToTarget","where":"Bench","per_target_counter":20}]}]},
 {"name":"Hacker","kind":"Pokemon","hp":140,"type":"Psychic","attacks":[{"name":"Hack","cost":[],"damage":0,"effects":[{"op":"MoveCountersChoose","from":"OppAny","to":"OppOther","all":false}]}]},
 {"name":"Wobb","kind":"Pokemon","hp":110,"type":"Psychic","attacks":[{"name":"Mirror","cost":[],"damage":0,"effects":[{"op":"MoveCountersChoose","from":"OwnBench","to":"OppActive","all":true}]}]},
 {"name":"Tomb","kind":"Pokemon","hp":60,"type":"Psychic","attacks":[{"name":"End","cost":[],"damage":0,"effects":[{"op":"MultiplyCounters","targets":2,"factor":4}]}]},
 {"name":"Sylv","kind":"Pokemon","hp":270,"type":"Psychic","attacks":[{"name":"Angelite","cost":[],"damage":0,"effects":[
    {"op":"RequireNot","cond":{"c":"AnyUsedAttackLastTurn","name":"Angelite"}},{"op":"ShuffleOppBench","targets":2}]}]},
 {"name":"Dolly","kind":"Pokemon","hp":90,"type":"Grass","attacks":[{"name":"Nutrients","cost":[],"damage":0,"effects":[{"op":"Heal","amount":40,"target":"Choose"}]}]},
 {"name":"Sneak","kind":"Pokemon","hp":50,"type":"Psychic","attacks":[{"name":"Hang","cost":[],"damage":10}],
    "ability":{"name":"Hide 'n' Sneak","trigger":"Passive","effects":[{"op":"PassivePreventEffects","from":["Attacks","Abilities"]}]}},
 {"name":"Diver","kind":"Pokemon","hp":320,"type":"Psychic","attacks":[{"name":"Dive","cost":[],"damage":0,"effects":[{"op":"DistributeCounters","n":6,"where":"Bench"}]},
    {"name":"Pull","cost":[],"damage":0,"effects":[{"op":"GustChoose"}]}]},
 {"name":"Sniper","kind":"Pokemon","hp":100,"type":"Fire","attacks":[{"name":"Shot","cost":[],"damage":0,"effects":[{"op":"Snipe","amount":30}]}]},
 {"name":"Digger","kind":"Pokemon","hp":60,"type":"Colorless","attacks":[{"name":"Dig","cost":[],"damage":30,"effects":[{"op":"Shield","damage":true,"effects":true}]}]},
 {"name":"Drummer","kind":"Pokemon","hp":180,"type":"Grass","attacks":[{"name":"Drum","cost":[],"damage":10,"effects":[{"op":"DefenderCostUp","attack":1,"retreat":1}]}]},
 {"name":"Oki","kind":"Pokemon","hp":130,"type":"Fighting","attacks":[{"name":"Good Punch","cost":[],"damage":70}],
    "ability":{"name":"Adrena-Power","trigger":"Passive","effects":[{"op":"Require","cond":{"c":"SelfHasEnergy","etype":"Darkness"}},{"op":"PassiveBoost","amount":100,"self_only":true},{"op":"PassiveHp","amount":100}]}},
 {"name":"Pika","kind":"Pokemon","hp":200,"type":"Lightning","attacks":[{"name":"Zap","cost":[],"damage":10}],
    "ability":{"name":"Resolute Heart","trigger":"Passive","effects":[{"op":"PassiveSurvive","full_hp_only":true}]}},
 {"name":"Mara","kind":"Pokemon","hp":110,"type":"Grass","attacks":[{"name":"Corner","cost":[],"damage":20}],
    "ability":{"name":"Exploding Needles","trigger":"OnDamaged","active_only":true,"ko_only":true,"effects":[{"op":"DamageAttacker","amount":60}]}},
 {"name":"Bouf","kind":"Pokemon","hp":130,"type":"Colorless","attacks":[{"name":"Ready to Ram","cost":[],"damage":40,"effects":[{"op":"RetaliateNext","counters":6}]}]},
 {"name":"Ursa","kind":"Pokemon","hp":260,"type":"Colorless","attacks":[{"name":"Blood Moon","cost":["Colorless","Colorless","Colorless","Colorless","Colorless"],"damage":240}],
    "ability":{"name":"Seasoned Skill","trigger":"Passive","effects":[{"op":"CostLess","attack":"Blood Moon","per":"OppPrizesTaken"}]}},
 {"name":"N's Mon","kind":"Pokemon","hp":100,"type":"Darkness","retreat":2,"attacks":[{"name":"Hit","cost":[],"damage":10}]},
 {"name":"Cynthia's Mon","kind":"Pokemon","hp":100,"type":"Dragon","attacks":[{"name":"Hit","cost":[],"damage":10}]},
 {"name":"Mega","kind":"Pokemon","hp":160,"type":"Grass","attacks":[],
    "ability":{"name":"Wild Growth","trigger":"Passive","effects":[{"op":"PassiveEnergyBoost","filter":{"kind":"BasicEnergy","type":"Grass"},"provides_each":2}]}},
 {"name":"Leafy","kind":"Pokemon","hp":120,"type":"Grass","attacks":[{"name":"Solar","cost":["Grass","Grass","Grass","Grass"],"damage":140}]},
 {"name":"Team Rocket's Mon","kind":"Pokemon","hp":100,"type":"Darkness","attacks":[{"name":"Dark","cost":["Psychic","Darkness"],"damage":60}]},
 {"name":"Evo","kind":"Pokemon","stage":1,"from":"Mon","hp":130,"type":"Fire","attacks":[{"name":"Big","cost":["Colorless","Colorless","Colorless"],"damage":90}]},
 {"name":"Dip","kind":"Pokemon","hp":80,"type":"Grass","attacks":[{"name":"Wave","cost":[],"damage":100}],
    "ability":{"name":"Festival Lead","trigger":"Passive","effects":[{"op":"Require","cond":{"c":"StadiumIs","filter":{"name":"Festival Grounds"}}},{"op":"AttackTwice"}]}},
 {"name":"Boomer","kind":"Pokemon","hp":100,"type":"Fire","retreat":1,"attacks":[{"name":"Blast","cost":[],"damage":50,"effects":[{"op":"DiscardSelfEnergy","n":1}]}]},
 {"name":"Festival Grounds","kind":"Stadium","effects":[]},
 {"name":"Battle Cage","kind":"Stadium","effects":[{"op":"NoBenchCounters"}]},
 {"name":"N's Castle","kind":"Stadium","effects":[{"op":"StadiumRetreat","set":0,"filter":{"owner":"N"}}]},
 {"name":"Acerola","kind":"Supporter","effects":[{"op":"ShieldTarget","damage":true,"effects":true,"attacker":{"ex":true}}]},
 {"name":"Payapa","kind":"Tool","effects":[{"op":"ToolReduce","amount":60,"vs":{"type":"Psychic"},"discard_after":true}]},
 {"name":"Crystal","kind":"Tool","effects":[{"op":"ToolCost","delta":-1,"symbol":"Any"}],"holder":{"tera":true}},
 {"name":"Fan","kind":"Tool","effects":[],"on_damaged":[{"op":"MoveAttackerEnergyToBench"}]},
 {"name":"Helmet","kind":"Tool","effects":[],"holder":{"type":"Darkness"},"on_damaged":[{"op":"DamageAttacker","amount":40}]},
 {"name":"Cynthia Weight","kind":"Tool","effects":[{"op":"ToolHp","amount":70}],"holder":{"owner":"Cynthia"}},
 {"name":"Brace","kind":"Tool","effects":[{"op":"ToolSurvive","full_hp_only":true,"discard_after":true}]},
 {"name":"Powerglass","kind":"Tool","effects":[],"end_turn":[{"op":"Require","cond":{"c":"SelfActive"}},{"op":"Optional","n":1},
    {"op":"Attach","from":"Discard","n":1,"filter":{"kind":"BasicEnergy"},"to":{"where":"Self"}}]}
]"#;

fn syn3() -> Pool {
    Pool::from_json(SYN3).unwrap()
}

/// Attach energy card c to player q's slot s through the engine (as an attach from hand: recount included).
fn attach_real(pool: &Pool, g: &mut Game, q: usize, s: usize, c: u16) {
    let (cur, phase) = (g.cur, g.phase);
    g.cur = q as u8;
    g.phase = Phase::Main;
    g.p[q].attached = false;
    g.p[q].hand.push(c);
    let h = hand_idx(g, q, c);
    g.step(pool, Action::Attach(h, s as u8));
    g.p[q].attached = false;
    g.cur = cur;
    g.phase = phase;
}

/// Player `g.cur`'s Active uses attack i; then each listed answer (each must be legal at that point).
fn attack_with(pool: &Pool, g: &mut Game, i: u8, picks: &[Action]) {
    assert!(legal(pool, g).contains(&Action::Attack(i)), "attack {i} not legal: {:?}", legal(pool, g));
    g.step(pool, Action::Attack(i));
    for &a in picks {
        assert!(matches!(g.phase, Phase::Choose(_)), "expected a decision for {a:?}, phase {:?}", g.phase);
        assert!(legal(pool, g).contains(&a), "{a:?} not legal: {:?}", legal(pool, g));
        g.step(pool, a);
    }
}

/// A turn-3 game: player 0 has `mine` Active, player 1 has `theirs`; both decks stocked.
fn duel(pool: &Pool, mine: &str, theirs: &str) -> Game {
    let filler = id(pool, "Wall");
    let mut g = blank(pool, filler);
    put(&mut g, 0, id(pool, mine));
    put(&mut g, 1, id(pool, theirs));
    stock(&mut g, filler, 6);
    g
}

/// Player 0 ends the turn; player 1's Active uses attack i (answers: `picks`).
fn opp_attacks(pool: &Pool, g: &mut Game, i: u8, picks: &[Action]) {
    g.step(pool, Action::EndTurn);
    assert_eq!(g.cur, 1);
    attack_with(pool, g, i, picks);
}

// --------------------------------------------------------------------- F18

#[test]
fn f18_trifrost_distinct_targets_and_plasma_bane() {
    let pool = syn3();
    let (wall, water, fire) = (id(&pool, "Wall"), id(&pool, "Water Energy"), id(&pool, "Fire Energy"));
    let mut g = duel(&pool, "Kyu", "Wall");
    put(&mut g, 1, wall);
    put(&mut g, 1, wall);
    attach_real(&pool, &mut g, 0, 0, water);
    g.step(&pool, Action::Attack(0));
    assert_eq!(g.choice.kind, ChoiceKind::PickSlot);
    assert!(!legal(&pool, &g).contains(&Action::StopPick), "must pick 3");
    g.step(&pool, opp(1));
    assert!(!legal(&pool, &g).contains(&opp(1)), "the same Bench can't be picked twice");
    g.step(&pool, opp(2));
    g.step(&pool, opp(0));
    let d: Vec<u16> = g.p[1].in_play().iter().map(|s| s.damage).collect();
    assert_eq!(d, vec![110, 110, 110]);
    assert_eq!(g.p[0].slots[0].n_energy, 0, "all energy discarded");
    // Plasma Bane: Trifrost for Colorless only while the opponent has a Colress card in the discard
    let mut g = duel(&pool, "Kyu", "Wall");
    attach_real(&pool, &mut g, 0, 0, fire);
    assert!(!legal(&pool, &g).contains(&Action::Attack(0)));
    g.p[1].discard.push(id(&pool, "Colress's Experiment"));
    assert!(legal(&pool, &g).contains(&Action::Attack(0)));
}

#[test]
fn f18_twin_shotels_ignores_effects_and_oil_salvo_repeats() {
    let pool = syn3();
    let mut g = duel(&pool, "Crown", "Wall");
    put(&mut g, 1, id(&pool, "Wall"));
    g.p[1].slots[1].reduce_turn = g.turn;
    g.p[1].slots[1].reduce_amt = 100;
    attack_with(&pool, &mut g, 0, &[opp(1)]); // the second target is the only one left: no decision
    assert_eq!(g.p[1].slots[1].damage, 50, "ReduceDamageNext on the Benched target is ignored");
    assert_eq!(g.p[1].slots[0].damage, 50);
    // Oil Salvo: the same Pokémon 6 times = 120, no Weakness
    let mut g = duel(&pool, "Oil", "Wall");
    put(&mut g, 1, id(&pool, "Wall"));
    attack_with(&pool, &mut g, 0, &[opp(1); 6]);
    assert_eq!(g.p[1].slots[1].damage, 120);
    assert_eq!(g.p[1].slots[0].damage, 0);
}

#[test]
fn f18_to_target_and_counter_effects() {
    let pool = syn3();
    let (wall, fire) = (id(&pool, "Wall"), id(&pool, "Fire Energy"));
    // ToTarget: 30 per energy to the picked Benched Pokémon (no Weakness there)
    let mut g = duel(&pool, "Bolt", "Wall");
    put(&mut g, 1, wall);
    attach_real(&pool, &mut g, 0, 0, fire);
    attach_real(&pool, &mut g, 0, 0, fire);
    attack_with(&pool, &mut g, 0, &[opp(1)]);
    assert_eq!((g.p[1].slots[0].damage, g.p[1].slots[1].damage), (0, 60));
    // per counter on the Benched target
    let mut g = duel(&pool, "Sneasel", "Wall");
    put(&mut g, 1, wall);
    g.p[1].slots[1].damage = 30;
    g.step(&pool, Action::Attack(0)); // one Benched target: no decision
    assert_eq!(g.p[1].slots[1].damage, 90);
    // move counters one at a time until the attacker stops
    let mut g = duel(&pool, "Hacker", "Wall");
    put(&mut g, 1, wall);
    g.p[1].slots[0].damage = 30;
    // "you may move any number": 1 counter per (source, destination); the destination is the only other one
    attack_with(&pool, &mut g, 0, &[opp(0), opp(0), Action::StopPick]);
    assert_eq!((g.p[1].slots[0].damage, g.p[1].slots[1].damage), (10, 20));
    // all counters from my Benched Pokémon to the opponent's Active
    let mut g = duel(&pool, "Wobb", "Wall");
    put(&mut g, 0, wall);
    g.p[0].slots[1].damage = 50;
    g.step(&pool, Action::Attack(0));
    assert_eq!((g.p[0].slots[1].damage, g.p[1].slots[0].damage), (0, 50));
    // quadruple the counters on 2 Pokémon
    let mut g = duel(&pool, "Tomb", "Wall");
    put(&mut g, 1, wall);
    put(&mut g, 1, wall);
    g.p[1].slots[0].damage = 20;
    g.p[1].slots[2].damage = 10;
    attack_with(&pool, &mut g, 0, &[opp(0), opp(2)]);
    assert_eq!((g.p[1].slots[0].damage, g.p[1].slots[2].damage), (80, 40));
    // shuffle 2 Benched Pokémon into the deck; Angelite can't be used next turn
    let mut g = duel(&pool, "Sylv", "Wall");
    for _ in 0..3 {
        put(&mut g, 1, wall);
    }
    let deck = g.p[1].deck.len();
    attack_with(&pool, &mut g, 0, &[opp(1), opp(1)]);
    assert_eq!(g.p[1].n, 2);
    assert_eq!(g.p[1].deck.len(), deck + 2 - 1, "+2 shuffled in, -1 drawn");
    g.step(&pool, Action::EndTurn);
    assert_eq!(g.cur, 0);
    assert!(!legal(&pool, &g).contains(&Action::Attack(0)));
    // heal 40 from the picked Pokémon
    let mut g = duel(&pool, "Dolly", "Wall");
    put(&mut g, 0, wall);
    g.p[0].slots[0].damage = 10;
    g.p[0].slots[1].damage = 50;
    attack_with(&pool, &mut g, 0, &[own(1)]);
    assert_eq!((g.p[0].slots[0].damage, g.p[0].slots[1].damage), (10, 10));
}

// --------------------------------------------------------------------- F19

#[test]
fn f19_mist_and_rocky_energy_prevent_attack_effects() {
    let pool = syn3();
    let mut g = duel(&pool, "Wall", "Big ex");
    attach_real(&pool, &mut g, 0, 0, id(&pool, "Mist Energy"));
    opp_attacks(&pool, &mut g, 1, &[]);
    assert_eq!(g.p[0].status, 0, "Mist Energy: no Confusion");
    // Rocky Fighting Energy only protects a Fighting Pokémon
    let mut g = duel(&pool, "Wall", "Big ex");
    attach_real(&pool, &mut g, 0, 0, id(&pool, "Rocky Energy"));
    opp_attacks(&pool, &mut g, 1, &[]);
    assert_eq!(g.p[0].status, CONF);
    let mut g = duel(&pool, "Oki", "Big ex");
    attach_real(&pool, &mut g, 0, 0, id(&pool, "Rocky Energy"));
    opp_attacks(&pool, &mut g, 1, &[]);
    assert_eq!(g.p[0].status, 0);
}

#[test]
fn f19_hide_n_sneak_battle_cage_and_shields() {
    let pool = syn3();
    let (wall, sneak) = (id(&pool, "Wall"), id(&pool, "Sneak"));
    // counters from an attack and gusts by an attack can't touch a Hide 'n' Sneak Pokémon
    let mut g = duel(&pool, "Diver", "Wall");
    put(&mut g, 1, sneak);
    put(&mut g, 1, wall);
    g.step(&pool, Action::Attack(0)); // the only legal Bench target gets all 6 counters
    assert_eq!((g.p[1].slots[1].damage, g.p[1].slots[2].damage), (0, 60));
    let mut g = duel(&pool, "Diver", "Wall");
    put(&mut g, 1, sneak);
    g.step(&pool, Action::Attack(1));
    assert_eq!(g.p[1].slots[0].top(), wall, "Sneak can't be gusted by an attack");
    // Battle Cage blocks Bench counters, not Bench damage
    let mut g = duel(&pool, "Diver", "Wall");
    put(&mut g, 1, wall);
    g.stadium = id(&pool, "Battle Cage");
    g.step(&pool, Action::Attack(0));
    assert_eq!(g.p[1].slots[1].damage, 0);
    let mut g = duel(&pool, "Sniper", "Wall");
    put(&mut g, 1, wall);
    g.stadium = id(&pool, "Battle Cage");
    g.step(&pool, Action::Attack(0));
    assert_eq!(g.p[1].slots[1].damage, 30);
    // Dig: neither damage nor effects of attacks next turn
    let mut g = duel(&pool, "Digger", "Big ex");
    g.step(&pool, Action::Attack(0));
    attack_with(&pool, &mut g, 1, &[]);
    assert_eq!(g.p[0].status, 0);
    let mut g = duel(&pool, "Digger", "Big ex");
    g.step(&pool, Action::Attack(0));
    attack_with(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[0].slots[0].damage, 0);
    // Acerola's Mischief: only Pokémon ex attackers
    for (attacker, dmg) in [("Big ex", 0), ("Mon", 30)] {
        let mut g = duel(&pool, "Wall", attacker);
        let acer = id(&pool, "Acerola");
        g.p[0].hand.push(acer);
        g.step(&pool, Action::Trainer(hand_idx(&g, 0, acer), 0));
        opp_attacks(&pool, &mut g, 0, &[]);
        assert_eq!(g.p[0].slots[0].damage, dmg, "{attacker}");
    }
}

// --------------------------------------------------------------------- F09

#[test]
fn f09_okidogi_payapa_cynthia_growing_grass() {
    let pool = syn3();
    let dark = id(&pool, "Darkness Energy");
    // Okidogi with Darkness Energy: HP 230 and Good Punch does 170; without: 130 / 70
    for (with, hp, dmg) in [(true, 230, 170), (false, 130, 70)] {
        let mut g = duel(&pool, "Oki", "Wall");
        if with {
            attach_real(&pool, &mut g, 0, 0, dark);
        } else {
            attach_real(&pool, &mut g, 0, 0, id(&pool, "Fire Energy"));
        }
        assert_eq!(g.hp(&pool, 0, 0), hp);
        g.step(&pool, Action::Attack(0));
        assert_eq!(g.p[1].slots[0].damage, dmg);
    }
    // Payapa Berry: 60 less from a Psychic attacker, then discarded
    let mut g = duel(&pool, "Psy", "Wall");
    let berry = id(&pool, "Payapa");
    g.p[1].slots[0].tool = berry;
    g.step(&pool, Action::Attack(0));
    assert_eq!(g.p[1].slots[0].damage, 40);
    assert_eq!(g.p[1].slots[0].tool, NONE);
    assert!(g.p[1].discard.as_slice().contains(&berry));
    // holder filters: Cynthia's Power Weight, Growing Grass Energy
    let mut g = duel(&pool, "Cynthia's Mon", "Mon");
    let w = id(&pool, "Cynthia Weight");
    g.p[0].slots[0].tool = w;
    g.p[1].slots[0].tool = w;
    assert_eq!((g.hp(&pool, 0, 0), g.hp(&pool, 1, 0)), (170, 100));
    let mut g = duel(&pool, "Leafy", "Mon");
    let gg = id(&pool, "Growing Grass Energy");
    attach_real(&pool, &mut g, 0, 0, gg);
    attach_real(&pool, &mut g, 1, 0, gg);
    assert_eq!((g.hp(&pool, 0, 0), g.hp(&pool, 1, 0)), (140, 100));
}

// --------------------------------------------------------------------- F08

#[test]
fn f08_survive_at_10_from_full_hp() {
    let pool = syn3();
    let mut g = duel(&pool, "Nuke", "Pika");
    g.step(&pool, Action::Attack(0));
    assert_eq!(g.p[1].slots[0].damage, 190, "Resolute Heart: remaining HP 10");
    let mut g = duel(&pool, "Nuke", "Pika");
    g.p[1].slots[0].damage = 10;
    g.step(&pool, Action::Attack(0));
    assert_eq!(g.p[1].n, 0, "not at full HP: Knocked Out");
    // Survival Brace (tool) is discarded after it saves the holder
    let mut g = duel(&pool, "Nuke", "Wall");
    let brace = id(&pool, "Brace");
    g.p[1].slots[0].tool = brace;
    g.step(&pool, Action::Attack(0));
    assert_eq!((g.p[1].slots[0].damage, g.p[1].slots[0].tool), (290, NONE));
}

// --------------------------------------------------------------------- F24

#[test]
fn f24_handheld_fan_maractus_bouffalant_helmet() {
    let pool = syn3();
    let (wall, fire) = (id(&pool, "Wall"), id(&pool, "Fire Energy"));
    // Handheld Fan: the defender's owner moves an Energy from the attacker to its Bench, even if KO'd
    let mut g = duel(&pool, "Big ex", "Weak");
    put(&mut g, 0, wall);
    put(&mut g, 0, wall);
    put(&mut g, 1, wall);
    attach_real(&pool, &mut g, 0, 0, fire);
    g.p[1].slots[0].tool = id(&pool, "Fan");
    g.step(&pool, Action::Attack(0));
    assert_eq!(g.phase, Phase::Choose(1), "the defender's owner chooses the recipient");
    g.step(&pool, opp(2));
    assert_eq!((g.p[0].slots[0].n_energy, g.p[0].slots[2].n_energy), (0, 1));
    assert!(g.p[1].discard.as_slice().contains(&id(&pool, "Weak")), "the holder was KO'd");
    // Maractus: only when Knocked Out in the Active Spot
    for (attacker, counters) in [("Big ex", 0), ("Nuke", 60)] {
        let mut g = duel(&pool, attacker, "Mara");
        put(&mut g, 1, wall);
        g.step(&pool, Action::Attack(0));
        assert_eq!(g.p[0].slots[0].damage, counters, "{attacker}");
    }
    // Bouffalant: 6 counters on whoever damages it during the next turn
    let mut g = duel(&pool, "Bouf", "Mon");
    g.step(&pool, Action::Attack(0));
    attack_with(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[1].slots[0].damage, 40 + 60, "Ready to Ram's 40, then 6 counters");
    // Punk Helmet: only on a Darkness Pokémon
    for (holder, counters) in [("N's Mon", 40), ("Wall", 0)] {
        let mut g = duel(&pool, "Mon", holder);
        g.p[1].slots[0].tool = id(&pool, "Helmet");
        g.step(&pool, Action::Attack(0));
        assert_eq!(g.p[0].slots[0].damage, counters, "{holder}");
    }
}

// --------------------------------------------------------------------- F20

#[test]
fn f20_cost_modifiers() {
    let pool = syn3();
    let (fire, water, mon) = (id(&pool, "Fire Energy"), id(&pool, "Water Energy"), id(&pool, "Mon"));
    // Ursaluna: Blood Moon costs 1 Colorless less per Prize the opponent has taken
    for (taken, ok) in [(4usize, true), (3, false)] {
        let mut g = duel(&pool, "Ursa", "Wall");
        while g.p[1].prizes.len() > 6 - taken {
            g.p[1].prizes.pop();
        }
        attach_real(&pool, &mut g, 0, 0, fire);
        assert_eq!(legal(&pool, &g).contains(&Action::Attack(0)), ok, "{taken} taken");
    }
    // Sparkling Crystal: a Tera with [W,W,C] pays with [W,W]
    let mut g = duel(&pool, "Tera", "Wall");
    attach_real(&pool, &mut g, 0, 0, water);
    attach_real(&pool, &mut g, 0, 0, water);
    assert!(!legal(&pool, &g).contains(&Action::Attack(0)));
    g.p[0].slots[0].tool = id(&pool, "Crystal");
    assert!(legal(&pool, &g).contains(&Action::Attack(0)));
    // N's Castle: N's Pokémon have no Retreat Cost
    let mut g = duel(&pool, "N's Mon", "Wall");
    put(&mut g, 0, mon);
    put(&mut g, 1, id(&pool, "N's Mon"));
    assert!(!legal(&pool, &g).iter().any(|a| matches!(a, Action::Retreat(_))));
    g.stadium = id(&pool, "N's Castle");
    assert!(legal(&pool, &g).contains(&Action::Retreat(1)));
    assert_eq!(g.retreat_cost_of(&pool, 0, &g.p[0].slots[1]), 2, "Mon isn't N's");
    // Drum Beating: the Defending Pokémon's attacks and Retreat cost 1 more next turn
    let mut g = duel(&pool, "Drummer", "Mon");
    put(&mut g, 1, mon);
    g.step(&pool, Action::Attack(0));
    assert_eq!(g.cur, 1);
    let l = legal(&pool, &g);
    assert!(!l.contains(&Action::Attack(0)), "{l:?}");
    assert_eq!(g.retreat_cost_of(&pool, 1, &g.p[1].slots[0]), 3);
}

// --------------------------------------------------------------------- F21

#[test]
fn f21_conditional_energy() {
    let pool = syn3();
    let grass = id(&pool, "Grass Energy");
    // Wild Growth: a Grass Pokémon with 2 Basic Grass Energy pays [G,G,G,G] while Meganium is in play
    let mut g = duel(&pool, "Leafy", "Wall");
    attach_real(&pool, &mut g, 0, 0, grass);
    attach_real(&pool, &mut g, 0, 0, grass);
    assert!(!legal(&pool, &g).contains(&Action::Attack(0)));
    let mega = id(&pool, "Mega");
    g.p[0].hand.push(mega);
    g.step(&pool, Action::PlayBasic(hand_idx(&g, 0, mega)));
    assert_eq!(g.p[0].slots[0].etotal, 4);
    assert!(legal(&pool, &g).contains(&Action::Attack(0)));
    // Team Rocket's Energy: 2 units of Psychic / Darkness, only on Team Rocket's Pokémon
    let mut g = duel(&pool, "Team Rocket's Mon", "Wall");
    put(&mut g, 0, id(&pool, "Mon"));
    let tr = id(&pool, "Team Rocket's Energy");
    g.p[0].hand.push(tr);
    let h = hand_idx(&g, 0, tr);
    let l = legal(&pool, &g);
    assert!(l.contains(&Action::Attach(h, 0)) && !l.contains(&Action::Attach(h, 1)));
    g.step(&pool, Action::Attach(h, 0));
    assert!(legal(&pool, &g).contains(&Action::Attack(0)));
    // Ignition Energy: [C,C,C] on an Evolution; discarded at the end of the turn even without an attack
    let mut g = duel(&pool, "Mon", "Wall");
    let ign = id(&pool, "Ignition Energy");
    let evo = id(&pool, "Evo");
    g.p[0].hand.push(evo);
    g.step(&pool, Action::Evolve(hand_idx(&g, 0, evo), 0));
    attach_real(&pool, &mut g, 0, 0, ign);
    assert!(legal(&pool, &g).contains(&Action::Attack(0)));
    g.step(&pool, Action::EndTurn);
    assert_eq!(g.p[0].slots[0].n_energy, 0);
    assert!(g.p[0].discard.as_slice().contains(&ign));
}

// --------------------------------------------------------------------- F23

#[test]
fn f23_boomerang_and_powerglass() {
    let pool = syn3();
    let (boom, wall, fire) = (id(&pool, "Boomerang Energy"), id(&pool, "Wall"), id(&pool, "Fire Energy"));
    // Boomerang Energy comes back after the attack discards it
    let mut g = duel(&pool, "Boomer", "Wall");
    attach_real(&pool, &mut g, 0, 0, boom);
    g.step(&pool, Action::Attack(0));
    assert_eq!(g.p[0].slots[0].energy[..g.p[0].slots[0].n_energy as usize], [boom]);
    assert!(!g.p[0].discard.as_slice().contains(&boom));
    // … but not when it pays a Retreat Cost
    let mut g = duel(&pool, "Boomer", "Wall");
    put(&mut g, 0, wall);
    attach_real(&pool, &mut g, 0, 0, boom);
    g.step(&pool, Action::Retreat(1));
    assert!(g.p[0].discard.as_slice().contains(&boom));
    // Powerglass: at the end of my turn, may attach a Basic Energy from my discard pile to the Active
    let mut g = duel(&pool, "Mon", "Wall");
    g.p[0].slots[0].tool = id(&pool, "Powerglass");
    g.p[0].discard.push(fire);
    g.step(&pool, Action::EndTurn);
    assert_eq!((g.phase, g.choice.kind), (Phase::Choose(0), ChoiceKind::YesNo));
    g.step(&pool, Action::PickOpt(1));
    g.step(&pool, Action::Pick(fire));
    assert_eq!(g.p[0].slots[0].n_energy, 1);
    assert_eq!((g.cur, g.phase), (1, Phase::Main), "the turn ended after the choice");
}

// --------------------------------------------------------------------- F22

#[test]
fn f22_festival_lead_attacks_twice() {
    let pool = syn3();
    let wall = id(&pool, "Wall");
    let mut g = duel(&pool, "Dip", "Weak");
    put(&mut g, 1, wall);
    g.stadium = id(&pool, "Festival Grounds");
    g.step(&pool, Action::Attack(0)); // KOs Weak
    assert_eq!(g.phase, Phase::Promote(1));
    g.step(&pool, Action::Promote(0));
    assert_eq!((g.cur, g.phase, g.attack_only), (0, Phase::Main, true));
    assert_eq!(legal(&pool, &g), vec![Action::Attack(0), Action::EndTurn]);
    g.step(&pool, Action::Attack(0));
    assert_eq!(g.cur, 1);
    assert_eq!(g.p[1].slots[0].damage, 100, "the second attack hits the new Active");
    // without Festival Grounds: one attack
    let mut g = duel(&pool, "Dip", "Wall");
    g.step(&pool, Action::Attack(0));
    assert_eq!(g.cur, 1);
}

// --------------------------------------------------------------------- fuzz + real cards

/// Random play over the Round-3 pool: every decision keeps 60 cards per player, no single-option decision
/// is surfaced, determinize stays consistent.
#[test]
fn r3_choice_fuzz() {
    let pool = syn3();
    let mut rng = Rng::new(4321);
    let mut list = ActList::new();
    for gi in 0..2000u64 {
        let d0 = deck::random_deck(&pool, &mut rng);
        let d1 = deck::random_deck(&pool, &mut rng);
        let mut g = Game::new(&pool, &d0, &d1, gi);
        let mut steps = 0u64;
        while !g.is_over() {
            g.legal(&pool, &mut list);
            assert!(list.n > 0, "no legal moves in {:?} {:?}", g.phase, g.choice.kind);
            if let Phase::Choose(_) = g.phase {
                assert!(list.n > 1, "single-option decision surfaced: {:?}", g.choice);
                if steps % 7 == 0 {
                    let dz = g.determinize(g.actor(), steps);
                    assert_eq!((dz.card_count(0), dz.card_count(1)), (60, 60));
                }
            }
            let a = list.a[rng.below(list.n as u32) as usize];
            g.step(&pool, a);
            for q in 0..2 {
                assert_eq!(g.card_count(q), 60, "game {gi} step {steps} after {a:?}");
            }
            steps += 1;
            assert!(steps < 20000);
        }
    }
}

#[test]
fn r3_heuristic_and_greedy_play_round3_pool() {
    let pool = syn3();
    let mut rng = Rng::new(5);
    for gi in 0..200u64 {
        let d0 = deck::random_deck(&pool, &mut rng);
        let d1 = deck::random_deck(&pool, &mut rng);
        let mut x = AgentKind::Heuristic.make(gi);
        let mut y = AgentKind::parse("greedy:1").unwrap().make(gi + 1);
        let r = play_game(&pool, &d0, &d1, x.as_mut(), y.as_mut(), gi);
        assert!(r.turns > 0);
    }
}

#[test]
fn r3_cards_are_exact() {
    let Ok(text) = std::fs::read_to_string("data/coverage.json") else { return };
    let cov: serde_json::Value = serde_json::from_str(&text).unwrap();
    let st = &cov["status"];
    let r3 = [
        "sv6pt5-47", "sv8pt5-158", "sv10-78", "sv10-23", "sv10-22", "sv6-82", "me5-35", "sv6-106", "sv7-111", "sv10-82", "rsv10pt5-40", "me2-8", "sv8pt5-41", "sv10-128", // F18
        "sv8pt5-79", "sv5-161", "me2-85", "sv5-24", "sv10-51", "me3-87", "me5-34", "me5-33", "me5-5", "me5-6", "me2pt5-180", "me2pt5-179", "sv7-13", "me2-70", "me2pt5-95", "sv8-42", // F19
        "sv10-162", "sv8pt5-57", "sv9-154", "me2-93", "sv8pt5-45", "me1-118", "sv7-141", // F09
        "me5-41", "me2pt5-57", "sv6-164", // F08
        "sv6-150", "me2-92", "sv9-8", "sv8-151", "sv6-123", "me5-31", // F24
        "sv8pt5-168", "sv9-152", "me2pt5-197", "sv8pt5-129", "sv8-169", "sv6-105", "sv6-16", "sv9-148", "sv7-137", // F20
        "me1-10", "me3-86", "me2pt5-217", "me2-124", "sv5-162", "sv6-226", // F21
        "sv6-166", "sv6pt5-63", // F23
        "sv8pt5-10", "sv8pt5-20", "sv8pt5-21", // F22
    ];
    let pool: serde_json::Value = serde_json::from_str(&std::fs::read_to_string("data/real_cards.json").unwrap()).unwrap();
    let key_of = |id: &str| -> String {
        pool.as_array()
            .unwrap()
            .iter()
            .find(|c| c["printings"].as_array().map_or(false, |p| p.iter().any(|x| x == id)))
            .and_then(|c| c["id"].as_str())
            .unwrap_or(id)
            .to_string()
    };
    let bad: Vec<_> = r3.iter().filter(|k| st[key_of(k).as_str()].as_str() != Some("exact")).collect();
    assert!(bad.is_empty(), "not exact: {bad:?}");
}

/// Real cards: Festival Lead Dipplin, Kyurem's Trifrost, Meganium's Wild Growth.
#[test]
fn r3_real_dipplin_kyurem_meganium() {
    let Some(pool) = real() else { return };
    let (dip, grounds, filler) = (id(&pool, "sv8pt5-10"), id(&pool, "sv6-149"), id(&pool, "me2-63"));
    let mut g = blank(&pool, filler);
    put(&mut g, 0, dip);
    put(&mut g, 0, filler);
    put(&mut g, 1, filler);
    put(&mut g, 1, filler);
    stock(&mut g, filler, 6);
    g.stadium = grounds;
    attach_real(&pool, &mut g, 0, 0, id(&pool, "Basic Grass Energy"));
    g.step(&pool, Action::Attack(0));
    if g.phase == Phase::Promote(1) {
        g.step(&pool, Action::Promote(0));
    }
    assert_eq!((g.cur, g.attack_only), (0, true), "Festival Lead: a second attack");
    // Meganium: Basic Grass Energy provides GG
    let mega = id(&pool, "me1-10");
    let mut g = blank(&pool, filler);
    put(&mut g, 0, filler);
    put(&mut g, 0, mega);
    put(&mut g, 1, filler);
    stock(&mut g, filler, 6);
    attach_real(&pool, &mut g, 0, 0, id(&pool, "Basic Grass Energy"));
    assert_eq!(g.p[0].slots[0].etotal, 2);
}

// =====================================================================================
// Round 4 (FEATURES.md F25 F26 F27): attack copying, evolution rules, 8-slot Bench
// =====================================================================================

const SYN4: &str = r#"[
 {"name":"Fire Energy","kind":"Energy","basic":true,"provides":["Fire"]},
 {"name":"Psychic Energy","kind":"Energy","basic":true,"provides":["Psychic"]},
 {"name":"Wall","kind":"Pokemon","hp":300,"type":"Water","retreat":1,"attacks":[{"name":"Tap","cost":[],"damage":10}]},
 {"name":"N's Zoroark ex","kind":"Pokemon","ex":true,"hp":280,"type":"Darkness","retreat":2,"attacks":[
    {"name":"Night Joker","cost":[],"damage":0,"effects":[{"op":"CopyAttack","from":"OwnBench","filter":{"owner":"N"}}]}]},
 {"name":"N's Mon","kind":"Pokemon","hp":100,"type":"Psychic","attacks":[
    {"name":"Psy Hit","cost":["Psychic","Psychic","Psychic"],"damage":60},
    {"name":"Echo","cost":[],"damage":0,"effects":[{"op":"CopyAttack","from":"OppActive"}]}]},
 {"name":"Weakling","kind":"Pokemon","hp":300,"type":"Water","weakness":"Darkness","retreat":1,"attacks":[
    {"name":"Tap","cost":[],"damage":10},
    {"name":"Big","cost":["Fire","Fire","Fire","Fire"],"damage":100,"effects":[{"op":"LockThisAttackNext"}]}]},
 {"name":"Slowking","kind":"Pokemon","hp":120,"type":"Psychic","attacks":[
    {"name":"Seek Inspiration","cost":[],"damage":0,"effects":[{"op":"CopyAttack","from":"MillTop","filter":{"kind":"Pokemon","rule_box":false}}]}]},
 {"name":"Mew ex","kind":"Pokemon","ex":true,"hp":160,"type":"Psychic","retreat":0,"attacks":[{"name":"Tap","cost":[],"damage":10}],
    "ability":{"name":"Memory Helix","trigger":"Passive","effects":[{"op":"PassiveUseBenchAttacks"}]}},
 {"name":"Big Mon","kind":"Pokemon","hp":100,"type":"Fire","attacks":[{"name":"Blast","cost":["Fire","Fire"],"damage":90}]},
 {"name":"Foul","kind":"Pokemon","hp":120,"type":"Darkness","attacks":[{"name":"Foul Play","cost":[],"damage":0,"effects":[{"op":"CopyAttack","from":"OppActive"}]}]},
 {"name":"Helper","kind":"Supporter","effects":[{"op":"Draw","n":2}]},
 {"name":"Sprout","kind":"Pokemon","hp":60,"type":"Grass","attacks":[{"name":"Tap","cost":[],"damage":10}]},
 {"name":"Bloom","kind":"Pokemon","stage":1,"from":"Sprout","hp":90,"type":"Grass","attacks":[{"name":"Tap","cost":[],"damage":10}]},
 {"name":"Blossom","kind":"Pokemon","stage":2,"from":"Bloom","hp":150,"type":"Grass","attacks":[{"name":"Tap","cost":[],"damage":10}]},
 {"name":"Forest","kind":"Stadium","effects":[{"op":"EvolveAnytime","filter":{"type":"Grass"},"into":{"type":"Grass"}}]},
 {"name":"Eevee ex","kind":"Pokemon","ex":true,"tags":["tera"],"hp":200,"type":"Colorless","attacks":[{"name":"Tap","cost":[],"damage":10}],
    "ability":{"name":"Rainbow DNA","trigger":"Passive","effects":[{"op":"PassiveEvolvesInto","filter":{"ex":true,"evolves_from":"Eevee"}}]}},
 {"name":"Eevee","kind":"Pokemon","hp":60,"type":"Colorless","attacks":[{"name":"Tap","cost":[],"damage":10}],
    "ability":{"name":"Boosted Evolution","trigger":"Passive","effects":[{"op":"Require","cond":{"c":"SelfActive"}},{"op":"PassiveEvolveEarly"}]}},
 {"name":"Sylveon ex","kind":"Pokemon","ex":true,"stage":1,"from":"Eevee","hp":270,"type":"Psychic","attacks":[{"name":"Tap","cost":[],"damage":10}]},
 {"name":"Ralts","kind":"Pokemon","hp":70,"type":"Psychic","attacks":[{"name":"Tap","cost":[],"damage":10}]},
 {"name":"Kirlia","kind":"Pokemon","stage":1,"from":"Ralts","hp":90,"type":"Psychic","attacks":[{"name":"Tap","cost":[],"damage":10}]},
 {"name":"Gardevoir","kind":"Pokemon","stage":2,"from":"Kirlia","hp":140,"type":"Psychic","attacks":[{"name":"Tap","cost":[],"damage":10}]},
 {"name":"Timepiece","kind":"Item","target_filter":{"type":"Psychic"},"effects":[{"op":"Devolve","side":"Me","target":"Target","any_number":true}]},
 {"name":"Salvatore","kind":"Supporter","effects":[{"op":"EvolveFromDeck","target":"Choose","filter":{"has_ability":false},"ignore_turn":true}]},
 {"name":"Grand Tree","kind":"Stadium","effects":[],"action":[
    {"op":"EvolveFromDeck","target":"Choose","filter":{"stage":1},"pokemon":{"stage":0}},
    {"op":"SkipUnless","cond":{"c":"XGe","n":1},"n":1},
    {"op":"EvolveFromDeck","target":"Sel","filter":{"stage":2},"ignore_turn":true}]},
 {"name":"Dwebble","kind":"Pokemon","hp":70,"type":"Grass","attacks":[{"name":"Ascension","cost":[],"damage":0,"effects":[{"op":"EvolveFromDeck","target":"Self","ignore_turn":true}]}]},
 {"name":"Crustle","kind":"Pokemon","stage":1,"from":"Dwebble","hp":150,"type":"Grass","attacks":[{"name":"Tap","cost":[],"damage":10}]},
 {"name":"Area Zero","kind":"Stadium","effects":[{"op":"BenchSize","n":8,"cond":{"c":"HaveTera"}}]},
 {"name":"Plain Stadium","kind":"Stadium","effects":[]},
 {"name":"Tera Mon","kind":"Pokemon","tags":["tera"],"hp":200,"type":"Fire","attacks":[{"name":"Tap","cost":[],"damage":10}]},
 {"name":"Espeon","kind":"Pokemon","hp":100,"type":"Psychic","attacks":[{"name":"Shine","cost":[],"damage":0,"effects":[{"op":"Devolve","side":"Opp","target":"All"}]}]},
 {"name":"Talon","kind":"Pokemon","stage":2,"from":"Bloom","hp":280,"type":"Colorless","attacks":[{"name":"Tap","cost":[],"damage":10}],
    "ability":{"name":"Excited Dive","trigger":"InHand","effects":[{"op":"Require","cond":{"c":"BenchSpace"}},{"op":"BenchSelfFromHand"}]}},
 {"name":"Stun","kind":"Pokemon","hp":110,"type":"Lightning","attacks":[{"name":"Pouncing Trap","cost":[],"damage":10,"effects":[{"op":"OppNoRetreat"},{"op":"DefenderVulnerableNext","amount":100}]}]},
 {"name":"Armar","kind":"Pokemon","hp":140,"type":"Fire","attacks":[{"name":"Flame Legion","cost":[],"damage":40,"effects":[{"op":"PerBenchWithEnergy","per":40,"etype":"Fire"}]}]},
 {"name":"Toad","kind":"Pokemon","hp":160,"type":"Fighting","attacks":[{"name":"Quaking Fist","cost":[],"damage":60,"effects":[{"op":"OppTrainerCoinNext"}]}]},
 {"name":"Finizen","kind":"Pokemon","hp":60,"type":"Water","attacks":[{"name":"Tap","cost":[],"damage":10}]},
 {"name":"Palafin","kind":"Pokemon","stage":1,"from":"Finizen","hp":100,"type":"Water","retreat":0,"attacks":[{"name":"Tap","cost":[],"damage":10}],
    "ability":{"name":"Zero to Hero","trigger":"OnToBench","optional":true,"effects":[{"op":"SwapFromDeck","filter":{"name":"Palafin ex"}}]}},
 {"name":"Palafin ex","kind":"Pokemon","ex":true,"stage":1,"from":"Finizen","hp":340,"type":"Water","attacks":[{"name":"Giga Impact","cost":[],"damage":250}],
    "ability":{"name":"Hero's Spirit","trigger":"Passive","effects":[{"op":"PlayOnlyBySwap"}]}}
]"#;

fn syn4() -> Pool {
    Pool::from_json(SYN4).unwrap()
}

/// A turn-3 game of SYN4: player 0 `mine` Active vs player 1 `theirs`; decks stocked with Walls.
fn duel4(pool: &Pool, mine: &str, theirs: &str) -> Game {
    let filler = id(pool, "Wall");
    let mut g = blank(pool, filler);
    put(&mut g, 0, id(pool, mine));
    put(&mut g, 1, id(pool, theirs));
    stock(&mut g, filler, 6);
    g
}

#[test]
fn f25_night_joker_copies_a_benched_n_attack_with_its_own_type() {
    let pool = syn4();
    let mut g = duel4(&pool, "N's Zoroark ex", "Weakling");
    put(&mut g, 0, id(&pool, "N's Mon"));
    // the copied attack's cost (PPP) is not paid; "Echo" copies too, so it is not offered: no decision
    attack_with(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[1].slots[0].damage, 120, "60 doubled by Weakness to Darkness (the attacker's type)");
    assert_eq!(g.p[0].last_atk_def, id(&pool, "N's Mon"));
    // nothing on the Bench: the attack does nothing
    let mut g = duel4(&pool, "N's Zoroark ex", "Weakling");
    attack_with(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[1].slots[0].damage, 0);
}

#[test]
fn f25_slowking_mills_then_copies_only_a_pokemon_without_rule_box() {
    let pool = syn4();
    let mut g = duel4(&pool, "Slowking", "Wall");
    g.p[0].deck.push(id(&pool, "Helper"));
    attack_with(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[1].slots[0].damage, 0, "a Trainer: nothing");
    assert_eq!(*g.p[0].discard.as_slice().last().unwrap(), id(&pool, "Helper"));
    let mut g = duel4(&pool, "Slowking", "Wall");
    g.p[0].deck.push(id(&pool, "Mew ex"));
    attack_with(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[1].slots[0].damage, 0, "a Rule Box: nothing");
    let mut g = duel4(&pool, "Slowking", "Wall");
    g.p[0].deck.push(id(&pool, "Big Mon"));
    attack_with(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[1].slots[0].damage, 90);
}

#[test]
fn f25_mew_lists_a_benched_attack_only_when_it_can_pay() {
    let pool = syn4();
    let mut g = duel4(&pool, "Mew ex", "Wall");
    put(&mut g, 0, id(&pool, "Big Mon"));
    let code = Action::Attack(ATK_BENCH | 1 << 3);
    assert!(!legal(&pool, &g).contains(&code));
    attach(&pool, &mut g, 0, 0, id(&pool, "Fire Energy"));
    attach(&pool, &mut g, 0, 0, id(&pool, "Fire Energy"));
    assert!(legal(&pool, &g).contains(&code));
    // the Benched Pokémon's own energy does not count
    let mut g2 = duel4(&pool, "Mew ex", "Wall");
    put(&mut g2, 0, id(&pool, "Big Mon"));
    attach(&pool, &mut g2, 0, 1, id(&pool, "Fire Energy"));
    attach(&pool, &mut g2, 0, 1, id(&pool, "Fire Energy"));
    assert!(!legal(&pool, &g2).contains(&code));
    g.step(&pool, code);
    assert_eq!(g.p[1].slots[0].damage, 90);
    assert_eq!(g.p[0].n_energy_total(), 2, "Memory Helix discards nothing");
}

trait EnergyTotal {
    fn n_energy_total(&self) -> usize;
}
impl EnergyTotal for Player {
    fn n_energy_total(&self) -> usize {
        self.in_play().iter().map(|s| s.n_energy as usize).sum()
    }
}

#[test]
fn f25_foul_play_is_a_choice_and_a_copied_lock_holds_by_name() {
    let pool = syn4();
    let (weak, foul) = (id(&pool, "Weakling"), id(&pool, "Foul"));
    let mut g = duel4(&pool, "Foul", "Weakling");
    g.step(&pool, Action::Attack(0));
    assert_eq!(g.phase, Phase::Choose(0));
    assert_eq!(legal(&pool, &g), vec![Action::PickOpt(0), Action::PickOpt(1)]);
    let h = hint_choice(&pool, &g, &legal(&pool, &g));
    assert_eq!(h, Some(Action::PickOpt(1)), "the hint copies the stronger attack");
    g.step(&pool, Action::PickOpt(1));
    assert_eq!(g.p[1].slots[0].damage, 200, "Big (100, Weakness to Foul's Darkness): its FFFF cost is not paid");
    assert_eq!((g.p[0].clock_card, g.p[0].clock_turn), (weak, 5));
    // my next turn: Foul can't use "Big" again (only Tap remains: no decision)
    g.turn = 5;
    assert!(g.copy_locked(&pool, 0, weak, 1));
    assert!(!g.copy_locked(&pool, 0, weak, 0));
    let _ = foul;
}

#[test]
fn f26_forest_of_vitality_same_turn_grass_evolution() {
    let pool = syn4();
    let (sprout, bloom, blossom, forest) = (id(&pool, "Sprout"), id(&pool, "Bloom"), id(&pool, "Blossom"), id(&pool, "Forest"));
    let mut g = duel4(&pool, "Wall", "Wall");
    let s = put(&mut g, 0, sprout);
    g.p[0].slots[s].entered = g.turn;
    g.p[0].hand.push(bloom);
    g.p[0].hand.push(blossom);
    let ev = |g: &Game| legal(&pool, g).iter().any(|a| matches!(a, Action::Evolve(_, 1)));
    assert!(!ev(&g), "played this turn");
    g.stadium = forest;
    assert!(ev(&g));
    g.step(&pool, Action::Evolve(hand_idx(&g, 0, bloom), 1));
    assert!(ev(&g), "and on into the Stage 2 the same turn");
    // not during the player's first turn
    g.turn = 1;
    assert!(!ev(&g));
}

#[test]
fn f26_eevee_ex_rainbow_dna_and_boosted_evolution() {
    let pool = syn4();
    let (eex, syl, eevee) = (id(&pool, "Eevee ex"), id(&pool, "Sylveon ex"), id(&pool, "Eevee"));
    let mut g = duel4(&pool, "Eevee ex", "Wall");
    g.p[0].hand.push(syl);
    assert!(legal(&pool, &g).contains(&Action::Evolve(0, 0)), "Eevee ex accepts Sylveon ex");
    g.p[0].slots[0].entered = g.turn;
    assert!(!legal(&pool, &g).contains(&Action::Evolve(0, 0)), "not the turn it was played");
    let _ = eex;
    // Eevee: as the Active, on the turn it is played (and the first turn)
    let mut g = duel4(&pool, "Eevee", "Wall");
    g.p[0].slots[0].entered = g.turn;
    g.p[0].hand.push(syl);
    assert!(legal(&pool, &g).contains(&Action::Evolve(0, 0)));
    g.turn = 1;
    assert!(legal(&pool, &g).contains(&Action::Evolve(0, 0)));
    let s = put(&mut g, 0, eevee);
    assert!(!legal(&pool, &g).contains(&Action::Evolve(0, s as u8)), "only as the Active");
}

#[test]
fn f26_strange_timepiece_devolves_and_blocks_evolution() {
    let pool = syn4();
    let (ralts, kirlia, gard, tp) = (id(&pool, "Ralts"), id(&pool, "Kirlia"), id(&pool, "Gardevoir"), id(&pool, "Timepiece"));
    let mut g = duel4(&pool, "Ralts", "Wall");
    let sl = &mut g.p[0].slots[0];
    sl.stack = [ralts, kirlia, gard];
    sl.depth = 3;
    g.p[0].slots[0].damage = 80;
    g.p[0].hand.push(tp);
    g.step(&pool, Action::Trainer(0, 0));
    assert_eq!(legal(&pool, &g), vec![Action::PickOpt(0), Action::PickOpt(1)], "1 or 2 Evolution cards");
    g.step(&pool, Action::PickOpt(1));
    assert_eq!((g.p[0].slots[0].depth, g.p[0].slots[0].top()), (1, ralts));
    assert!(g.p[0].hand.position(kirlia).is_some() && g.p[0].hand.position(gard).is_some());
    // the Basic can't evolve this turn; 80 damage KOs Ralts (70 HP)
    assert_eq!(g.phase, Phase::Over, "the devolved Pokémon is Knocked Out (its only Pokémon)");
    let mut g = duel4(&pool, "Ralts", "Wall");
    put(&mut g, 0, id(&pool, "Wall"));
    let sl = &mut g.p[0].slots[0];
    sl.stack = [ralts, kirlia, NONE];
    sl.depth = 2;
    g.p[0].hand.push(tp);
    g.step(&pool, Action::Trainer(0, 0));
    assert_eq!(g.p[0].slots[0].top(), ralts, "one Evolution card: no decision");
    assert!(!legal(&pool, &g).iter().any(|a| matches!(a, Action::Evolve(_, 0))), "can't evolve this turn");
}

#[test]
fn f26_salvatore_grand_tree_and_ascension() {
    let pool = syn4();
    let (ralts, kirlia, sprout, bloom, blossom) = (id(&pool, "Ralts"), id(&pool, "Kirlia"), id(&pool, "Sprout"), id(&pool, "Bloom"), id(&pool, "Blossom"));
    // Salvatore: a Pokémon put into play this turn
    let mut g = duel4(&pool, "Ralts", "Wall");
    g.p[0].slots[0].entered = g.turn;
    g.p[0].deck.push(kirlia);
    g.p[0].hand.push(id(&pool, "Salvatore"));
    g.step(&pool, Action::Trainer(0, 0));
    assert!(legal(&pool, &g).contains(&own(0)));
    g.step(&pool, own(0));
    g.step(&pool, Action::Pick(kirlia));
    assert_eq!(g.p[0].slots[0].top(), kirlia);
    let _ = ralts;
    // Grand Tree: Basic -> Stage 1 -> Stage 2, not on a Basic played this turn
    let mut g = duel4(&pool, "Sprout", "Wall");
    g.stadium = id(&pool, "Grand Tree");
    g.p[0].deck.push(bloom);
    g.p[0].deck.push(blossom);
    g.step(&pool, Action::StadiumAct);
    g.step(&pool, own(0));
    g.step(&pool, Action::Pick(bloom));
    assert!(legal(&pool, &g).contains(&Action::Pick(blossom)), "then the Stage 2 (may)");
    g.step(&pool, Action::Pick(blossom));
    assert_eq!((g.p[0].slots[0].top(), g.p[0].slots[0].depth), (blossom, 3));
    let mut g = duel4(&pool, "Sprout", "Wall");
    g.stadium = id(&pool, "Grand Tree");
    g.p[0].slots[0].entered = g.turn;
    g.p[0].deck.push(bloom);
    g.step(&pool, Action::StadiumAct);
    assert_eq!(g.phase, Phase::Main, "no legal target");
    assert_eq!(g.p[0].slots[0].top(), sprout);
    // the options don't read the hidden deck, only what the decklist tells: an Evolution left in the deck
    // or the face-down Prizes. Kirlia is prized: Ralts is offered (the search then finds nothing), the
    // Wall (no Evolution left) is not, and the options are the same in every re-deal of the hidden cards
    let mut g = duel4(&pool, "Sprout", "Wall");
    g.stadium = id(&pool, "Grand Tree");
    put(&mut g, 0, ralts);
    put(&mut g, 0, id(&pool, "Wall"));
    g.p[0].deck.push(bloom);
    g.p[0].prizes.c[3] = kirlia;
    g.step(&pool, Action::StadiumAct);
    let opts = legal(&pool, &g);
    assert!(opts.contains(&own(0)) && opts.contains(&own(1)) && !opts.contains(&own(2)), "{opts:?}");
    for seed in 0..16 {
        assert_eq!(legal(&pool, &g.determinize(0, seed)), opts);
    }
    g.step(&pool, own(1));
    assert_eq!((g.phase, g.p[0].slots[1].top()), (Phase::Main, ralts), "no Kirlia in the deck: nothing happens");
    // Dwebble Ascension (attack)
    let mut g = duel4(&pool, "Dwebble", "Wall");
    let crustle = id(&pool, "Crustle");
    g.p[0].deck.push(crustle);
    attack_with(&pool, &mut g, 0, &[Action::Pick(crustle)]);
    if g.phase == Phase::Main && g.cur == 1 {
        assert_eq!(g.p[0].slots[0].top(), crustle);
    }
}

#[test]
fn f26_devolve_each_opponent_pokemon() {
    let pool = syn4();
    let (ralts, kirlia, gard) = (id(&pool, "Ralts"), id(&pool, "Kirlia"), id(&pool, "Gardevoir"));
    let mut g = duel4(&pool, "Espeon", "Wall");
    let s = put(&mut g, 1, ralts);
    g.p[1].slots[s].stack = [ralts, kirlia, gard];
    g.p[1].slots[s].depth = 3;
    attack_with(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[1].slots[s].top(), kirlia, "the highest Stage card only");
    assert!(g.p[1].hand.position(gard).is_some());
}

#[test]
fn f27_area_zero_eight_bench_and_shrink() {
    let pool = syn4();
    let (wall, tera, az, plain) = (id(&pool, "Wall"), id(&pool, "Tera Mon"), id(&pool, "Area Zero"), id(&pool, "Plain Stadium"));
    let mut g = duel4(&pool, "Tera Mon", "Wall");
    g.stadium = az;
    g.stadium_owner = 1;
    for _ in 0..7 {
        put(&mut g, 0, wall);
    }
    g.p[0].hand.push(wall);
    assert!(legal(&pool, &g).contains(&Action::PlayBasic(0)), "8th Benched Pokémon");
    g.step(&pool, Action::PlayBasic(0));
    assert_eq!(g.p[0].n, 9);
    g.p[0].hand.push(wall);
    assert!(!legal(&pool, &g).contains(&Action::PlayBasic(0)), "no 9th");
    // player 1 (who played Area Zero) has a Tera and 6 Benched
    g.p[1].slots[0] = Slot { uid: 50, ..Slot::new(tera, 0) };
    for _ in 0..6 {
        put(&mut g, 1, wall);
    }
    // the Stadium leaves: player 1 discards first, then player 0 (each one at a time, their choice)
    g.p[0].hand.clear();
    g.p[0].hand.push(plain);
    g.step(&pool, Action::Trainer(0, 0));
    assert_eq!(g.phase, Phase::Choose(1));
    assert_eq!(legal(&pool, &g).len(), 6);
    g.step(&pool, own(3));
    assert_eq!(g.p[1].n, 6);
    for k in 0..3 {
        assert_eq!(g.phase, Phase::Choose(0), "step {k}");
        g.step(&pool, own(1));
    }
    assert_eq!((g.phase, g.p[0].n), (Phase::Main, 6));
    // losing the last Tera with Area Zero in play: discard down to 5
    let mut g = duel4(&pool, "Wall", "Wall");
    g.stadium = az;
    let t = put(&mut g, 0, tera);
    for _ in 0..6 {
        put(&mut g, 0, wall);
    }
    assert!(!matches!(g.phase, Phase::Choose(_)));
    g.p[0].slots[t].stack[0] = wall; // the Tera is gone
    g.step(&pool, Action::EndTurn);
    assert_eq!(g.phase, Phase::Choose(0), "after the turn passes, player 0 must discard");
    g.step(&pool, own(2));
    g.step(&pool, own(2));
    assert_eq!(g.p[0].n, 6);
}

#[test]
fn f27_bench_discard_hint_is_legal() {
    let pool = syn4();
    let (wall, az, plain) = (id(&pool, "Wall"), id(&pool, "Area Zero"), id(&pool, "Plain Stadium"));
    let mut g = duel4(&pool, "Tera Mon", "Wall");
    g.stadium = az;
    for _ in 0..8 {
        put(&mut g, 0, wall);
    }
    g.p[0].hand.push(plain);
    g.step(&pool, Action::Trainer(0, 0));
    let l = legal(&pool, &g);
    assert!(l.contains(&hint_choice(&pool, &g, &l).unwrap()));
}

#[test]
fn r4_talonflame_from_hand_and_palafin_swap() {
    let pool = syn4();
    let (talon, wall, pal, palex, fin) = (id(&pool, "Talon"), id(&pool, "Wall"), id(&pool, "Palafin"), id(&pool, "Palafin ex"), id(&pool, "Finizen"));
    let mut g = duel4(&pool, "Wall", "Wall");
    g.p[0].hand.push(talon);
    assert!(legal(&pool, &g).contains(&Action::HandAbility(0)));
    g.step(&pool, Action::HandAbility(0));
    assert_eq!((g.p[0].n, g.p[0].slots[1].top()), (2, talon));
    // Palafin retreats: Zero to Hero swaps in Palafin ex from the deck
    let mut g = duel4(&pool, "Palafin", "Wall");
    put(&mut g, 0, wall);
    g.p[0].slots[0].stack = [fin, pal, NONE];
    g.p[0].slots[0].depth = 2;
    g.p[0].slots[0].damage = 30;
    g.p[0].deck.push(palex);
    g.p[0].hand.push(palex);
    assert!(!legal(&pool, &g).iter().any(|a| matches!(a, Action::Evolve(..))), "Palafin ex can't be played to evolve");
    g.step(&pool, Action::Retreat(1));
    assert_eq!(g.phase, Phase::Choose(0), "you may");
    g.step(&pool, Action::PickOpt(1));
    g.step(&pool, Action::Pick(palex));
    let sl = &g.p[0].slots[1];
    assert_eq!((sl.top(), sl.damage, sl.depth), (palex, 30, 2));
    assert!(g.p[0].deck.position(pal).is_some(), "Palafin goes into the deck");
}

#[test]
fn r4_pouncing_trap_flame_legion_quaking_fist() {
    let pool = syn4();
    let (wall, fire, helper) = (id(&pool, "Wall"), id(&pool, "Fire Energy"), id(&pool, "Helper"));
    let mut g = duel4(&pool, "Stun", "Wall");
    attack_with(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[1].slots[0].damage, 10);
    g.step(&pool, Action::EndTurn);
    assert_eq!(g.cur, 0);
    attack_with(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[1].slots[0].damage, 120, "10 + 100 more during my next turn");
    let mut g = duel4(&pool, "Armar", "Wall");
    for k in 0..3 {
        let s = put(&mut g, 0, wall);
        if k < 2 {
            attach(&pool, &mut g, 0, s, fire);
        }
    }
    attack_with(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[1].slots[0].damage, 120, "40 + 2 x 40");
    // Quaking Fist: the opponent's Trainers need heads; over many seeds both outcomes happen
    let (mut used, mut lost) = (0, 0);
    for seed in 0..40u64 {
        let mut g = duel4(&pool, "Toad", "Wall");
        g.rng = Rng::new(seed);
        attack_with(&pool, &mut g, 0, &[]);
        assert_eq!(g.cur, 1);
        g.p[1].hand.clear();
        g.p[1].hand.push(helper);
        let before = g.p[1].hand.len();
        g.step(&pool, Action::Trainer(0, 0));
        assert!(g.p[1].supporter, "it counts as the Supporter for the turn");
        if g.p[1].hand.len() > before - 1 {
            used += 1;
        } else {
            lost += 1;
        }
    }
    assert!(used > 5 && lost > 5, "{used} {lost}");
}

#[test]
fn r4_choice_fuzz() {
    let pool = syn4();
    let mut rng = Rng::new(9876);
    let mut list = ActList::new();
    for gi in 0..2000u64 {
        let d0 = deck::random_deck(&pool, &mut rng);
        let d1 = deck::random_deck(&pool, &mut rng);
        let mut g = Game::new(&pool, &d0, &d1, gi);
        let mut steps = 0u64;
        while !g.is_over() {
            g.legal(&pool, &mut list);
            assert!(list.n > 0, "no legal moves in {:?} {:?}", g.phase, g.choice.kind);
            if let Phase::Choose(_) = g.phase {
                assert!(list.n > 1, "single-option decision surfaced: {:?}", g.choice);
                if steps % 5 == 0 {
                    let dz = g.determinize(g.actor(), steps);
                    assert_eq!((dz.card_count(0), dz.card_count(1)), (60, 60));
                }
            }
            for q in 0..2 {
                assert!(g.p[q].n as usize <= 1 + 8);
            }
            let a = list.a[rng.below(list.n as u32) as usize];
            g.step(&pool, a);
            for q in 0..2 {
                assert_eq!(g.card_count(q), 60, "game {gi} step {steps} after {a:?}");
            }
            steps += 1;
            assert!(steps < 20000);
        }
    }
}

#[test]
fn r4_heuristic_and_greedy_play_round4_pool() {
    let pool = syn4();
    let mut rng = Rng::new(6);
    for gi in 0..200u64 {
        let d0 = deck::random_deck(&pool, &mut rng);
        let d1 = deck::random_deck(&pool, &mut rng);
        let mut x = AgentKind::Heuristic.make(gi);
        let mut y = AgentKind::parse("greedy:1").unwrap().make(gi + 1);
        let r = play_game(&pool, &d0, &d1, x.as_mut(), y.as_mut(), gi);
        assert!(r.turns > 0);
    }
}

#[test]
fn r4_cards_are_exact() {
    let Ok(text) = std::fs::read_to_string("data/coverage.json") else { return };
    let cov: serde_json::Value = serde_json::from_str(&text).unwrap();
    let st = &cov["status"];
    let r4 = [
        "me2pt5-137", "sv7-58", "me55-66", "me2pt5-97", "sv10-93", "rsv10pt5-62", // F25
        "sv10-11", "sv8pt5-74", "sv8pt5-75", "sv8pt5-94", "me3-109", "sv7-136", "sv5-160", "me1-128", // F26 / F27
    ];
    let bad: Vec<_> = r4.iter().filter(|k| st[**k].as_str().map_or(false, |s| s != "exact")).collect();
    assert!(bad.is_empty(), "not exact: {bad:?}");
}

/// Real cards: N's Zoroark ex copies a Benched N's Pokémon; Area Zero lets a Tera deck bench 8.
#[test]
fn r4_real_zoroark_and_area_zero() {
    let Some(pool) = real() else { return };
    let (zor, filler) = (id(&pool, "me2pt5-137"), id(&pool, "me2-63"));
    let mut g = blank(&pool, filler);
    put(&mut g, 0, zor);
    put(&mut g, 1, filler);
    stock(&mut g, filler, 6);
    attach_real(&pool, &mut g, 0, 0, id(&pool, "Darkness Energy"));
    attach_real(&pool, &mut g, 0, 0, id(&pool, "Darkness Energy"));
    assert!(legal(&pool, &g).contains(&Action::Attack(0)));
    g.step(&pool, Action::Attack(0));
    assert_eq!(g.p[1].slots[0].damage, 0, "no Benched N's Pokémon: nothing");
    let az = id(&pool, "sv8pt5-94");
    let mut g = blank(&pool, filler);
    g.stadium = az;
    put(&mut g, 0, filler);
    put(&mut g, 1, filler);
    assert_eq!(g.bench_max(&pool, 0), 5);
    let tera = pool.cards.iter().find(|c| c.is_basic() && c.has(tag::TERA)).unwrap().id;
    put(&mut g, 0, tera);
    assert_eq!(g.bench_max(&pool, 0), 8);
}

/// StadiumMine: only true for the player who put the Stadium in play (Dhelmise Earthen Power); ToolInPlay.
#[test]
fn r4m_stadium_mine_and_tool_in_play() {
    let pool = Pool::from_json(
        r#"[
 {"name":"Mon","kind":"Pokemon","hp":200,"type":"Colorless","attacks":[{"name":"Earthen Power","cost":[],"damage":20,
   "effects":[{"op":"SkipUnless","cond":{"c":"StadiumMine"},"n":1},{"op":"BonusDamage","amount":50}]}]},
 {"name":"Arena","kind":"Stadium","effects":[]},
 {"name":"Belt","kind":"Tool","effects":[]}
]"#,
    )
    .unwrap();
    let (mon, arena) = (id(&pool, "Mon"), id(&pool, "Arena"));
    let mut g = blank(&pool, mon);
    put(&mut g, 0, mon);
    put(&mut g, 1, mon);
    stock(&mut g, mon, 5);
    let c = |g: &Game, q: usize| g.cond(&pool, q, 0, &Cond::StadiumMine);
    assert!(!c(&g, 0) && !c(&g, 1), "no Stadium in play");
    g.stadium = arena;
    g.stadium_owner = 1;
    assert!(!c(&g, 0) && c(&g, 1), "the opponent's Stadium is not mine");
    let mut g1 = g.clone();
    g1.step(&pool, Action::Attack(0));
    assert_eq!(g1.p[1].slots[0].damage, 20, "opponent's Stadium: no bonus");
    g.stadium_owner = 0;
    assert!(c(&g, 0) && !c(&g, 1));
    let mut g2 = g.clone();
    g.step(&pool, Action::Attack(0));
    assert_eq!(g.p[1].slots[0].damage, 70, "my Stadium: +50");
    // ToolInPlay: a Tool on either side's Pokémon (Tool Scrapper)
    let t = |g: &Game, q: usize| g.cond(&pool, q, 0, &Cond::ToolInPlay);
    assert!(!t(&g2, 0) && !t(&g2, 1));
    g2.p[1].slots[0].tool = id(&pool, "Belt");
    assert!(t(&g2, 0) && t(&g2, 1));
}

// ======================================================================== Round 5, P0 (FEATURES_R5.md)

const SYN5: &str = r#"[
 {"name":"Wall","kind":"Pokemon","hp":300,"type":"Water","retreat":1,"attacks":[{"name":"Tap","cost":[],"damage":10}]},
 {"name":"Leafy","kind":"Pokemon","hp":200,"type":"Water","weakness":"Grass","retreat":1,"attacks":[{"name":"Tap","cost":[],"damage":10}]},
 {"name":"Mist Energy","kind":"Energy","provides":["Colorless"],"prevent_effects":true},
 {"name":"Voltaic","kind":"Energy","provides":["Lightning"],"holder":{"type":"Lightning"},"effects":[{"op":"ToolDamage","amount":20}]},
 {"name":"Syrup","kind":"Pokemon","hp":100,"type":"Grass","attacks":[{"name":"Syrup Catcher","cost":[],"damage":0,"effects":[{"op":"Gust"},{"op":"DamageAny","amount":70,"where":"Active"}]}]},
 {"name":"Puller","kind":"Pokemon","hp":100,"type":"Grass","attacks":[{"name":"Pull Hit","cost":[],"damage":30,"effects":[{"op":"BeforeDamage","n":1},{"op":"Gust"}]}]},
 {"name":"Zap","kind":"Pokemon","hp":100,"type":"Lightning","attacks":[{"name":"Zap","cost":[],"damage":30}]},
 {"name":"Plain","kind":"Pokemon","hp":100,"type":"Colorless","attacks":[{"name":"Zap","cost":[],"damage":30}]},
 {"name":"Shed","kind":"Pokemon","hp":100,"type":"Fire","attacks":[{"name":"Shed","cost":[],"damage":10,"effects":[{"op":"Optional","n":1},{"op":"SelfEnergyToHand","n":99}]}]},
 {"name":"Trapinch","kind":"Pokemon","hp":60,"type":"Fighting","attacks":[{"name":"Tap","cost":[],"damage":10}]},
 {"name":"Flygon","kind":"Pokemon","stage":1,"from":"Trapinch","hp":100,"type":"Fighting","attacks":[{"name":"Tap","cost":[],"damage":10}],
    "ability":{"name":"Sandy Flapping","triggers":["OnEvolve","OnDamaged"],"active_only":true,"ko_only":true,"effects":[{"op":"MillOpp","n":2}]}},
 {"name":"Big","kind":"Pokemon","hp":100,"type":"Colorless","attacks":[{"name":"Smash","cost":[],"damage":200}]},
 {"name":"Fire Energy","kind":"Energy","basic":true,"provides":["Fire"]}
]"#;

fn syn5() -> Pool {
    Pool::from_json(SYN5).unwrap()
}

fn duel5(pool: &Pool, mine: &str, theirs: &str) -> Game {
    let filler = id(pool, "Wall");
    let mut g = blank(pool, filler);
    put(&mut g, 0, id(pool, mine));
    put(&mut g, 1, id(pool, theirs));
    stock(&mut g, filler, 6);
    g
}

#[test]
fn r5p0_strict_loading_names_card_op_and_field() {
    let e = Pool::from_json(r#"[{"name":"X","kind":"Item","effects":[{"op":"Draw","n":2,"nn":1}]}]"#).err().unwrap();
    assert!(e.contains("card X") && e.contains("op Draw") && e.contains("`nn`"), "{e}");
    let e = Pool::from_json(r#"[{"name":"Y","kind":"Pokemon","hp":60,"attacks":[{"name":"Bonk","effects":[{"op":"SkipUnless","n":1,"cond":{"c":"XGe","n":1,"zz":2}}]}]}]"#).err().unwrap();
    assert!(e.contains("attack \"Bonk\"") && e.contains("c XGe") && e.contains("`zz`"), "{e}");
    // declared-but-unimplemented parts (later packages) are load errors, not runtime panics
    // (R5 P1 implemented F31 / Cmp / the Count kinds; the final pass enabled DamageTakenLastTurn)
    for j in [
        r#"{"op":"SkipUnless","n":1,"cond":{"c":"ActiveMatch","filter":{"damaged":true}}}"#,
        r#"{"op":"SkipUnless","n":1,"cond":{"c":"Cmp","a":{"k":"X"},"op":"Ge","b":1}}"#,
        r#"{"op":"SkipUnless","n":1,"cond":{"c":"OppActiveMatch","filter":{}}}"#,
    ] {
        let text = format!(r#"[{{"name":"Y","kind":"Pokemon","hp":60,"attacks":[{{"name":"Bonk","effects":[{j}]}}]}}]"#);
        assert!(Pool::from_json(&text).is_ok(), "{j}");
    }
    // the R5 final pass removed the last pending guard (DamageTakenLastTurn): it loads now
    assert!(Pool::from_json(r#"[{"name":"Y","kind":"Pokemon","hp":60,"ability":{"name":"A","trigger":"Passive","effects":[{"op":"PassiveBoost","amount":10,"per":{"k":"DamageTakenLastTurn"}}]}}]"#).is_ok());
    // Count Const / X and a bare number parse
    assert!(Pool::from_json(r#"[{"name":"Y","kind":"Pokemon","hp":60,"ability":{"name":"A","trigger":"Passive","effects":[{"op":"PassiveBoost","amount":10,"per":3}]}}]"#).is_ok());
    let e = Pool::from_json(r#"[{"name":"Y","kind":"Pokemon","hp":60,"ability":{"name":"A","trigger":"OnBench","triggers":["OnEvolve"],"effects":[]}}]"#).err().unwrap();
    assert!(e.contains("not both"), "{e}");
}

#[test]
fn r5p0_64_effect_mask() {
    // effect 45 guarded by a SkipUnless (past the old 32-effect mask)
    let mut effs: Vec<String> = (0..44).map(|_| r#"{"op":"Flip"}"#.to_string()).collect();
    effs.push(r#"{"op":"SkipUnless","cond":{"c":"OppActiveEx"},"n":1}"#.into());
    effs.push(r#"{"op":"BonusDamage","amount":100}"#.into());
    effs.extend((0..4).map(|_| r#"{"op":"Flip"}"#.to_string()));
    let mon = format!(r#"{{"name":"Many","kind":"Pokemon","hp":100,"type":"Colorless","attacks":[{{"name":"Many","cost":[],"damage":10,"effects":[{}]}}]}}"#, effs.join(","));
    let text = SYN5.replacen("[\n", &format!("[\n {mon},\n"), 1);
    let pool = Pool::from_json(&text).unwrap();
    assert_eq!(pool.card(id(&pool, "Many")).attacks[0].effects.len(), 50);
    let mut g = duel5(&pool, "Many", "Wall");
    attack_with(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[1].slots[0].damage, 10, "the guarded bonus is skipped");
    let effs65 = vec![r#"{"op":"Flip"}"#; 65].join(",");
    let text = format!(r#"[{{"name":"M","kind":"Pokemon","hp":100,"attacks":[{{"name":"Too","effects":[{effs65}]}}]}}]"#);
    let e = Pool::from_json(&text).err().unwrap();
    assert!(e.contains("more than 64"), "{e}");
}

#[test]
fn r5p0_gust_inside_an_attack() {
    let pool = syn5();
    let mut g = duel5(&pool, "Syrup", "Wall");
    put(&mut g, 1, id(&pool, "Leafy"));
    let misty = put(&mut g, 1, id(&pool, "Leafy"));
    attach(&pool, &mut g, 1, misty, id(&pool, "Mist Energy"));
    // one legal target (the Mist Energy holder is not one): settled without a decision
    g.step(&pool, Action::Attack(0));
    assert_eq!(pool.card(g.p[1].slots[0].top()).name, "Leafy");
    assert_eq!(g.p[1].slots[0].n_energy, 0, "the unprotected one was pulled");
    assert_eq!(g.p[1].slots[0].damage, 140, "70 to the new Active, with Weakness");
    // two legal targets: the attacker picks
    let mut g = duel5(&pool, "Syrup", "Wall");
    put(&mut g, 1, id(&pool, "Leafy"));
    put(&mut g, 1, id(&pool, "Leafy"));
    g.step(&pool, Action::Attack(0));
    assert_eq!(legal(&pool, &g), vec![opp(1), opp(2)]);
    g.step(&pool, opp(2));
    assert_eq!(g.p[1].slots[0].damage, 140);
    // BeforeDamage: gust first, then the base damage hits the new Active
    let mut g = duel5(&pool, "Puller", "Wall");
    put(&mut g, 1, id(&pool, "Leafy"));
    attack_with(&pool, &mut g, 0, &[]);
    assert_eq!(pool.card(g.p[1].slots[0].top()).name, "Leafy");
    assert_eq!(g.p[1].slots[0].damage, 60);
    assert_eq!(g.p[1].slots[1].damage, 0);
}

#[test]
fn r5p0_optional_all_energy_is_offered() {
    let pool = syn5();
    let mut g = duel5(&pool, "Shed", "Wall");
    attach(&pool, &mut g, 0, 0, id(&pool, "Fire Energy"));
    g.step(&pool, Action::Attack(0));
    assert!(matches!(g.phase, Phase::Choose(0)), "a YesNo, not auto-declined");
    g.step(&pool, Action::PickOpt(1));
    assert_eq!(g.p[0].slots[0].n_energy, 0);
    assert!(g.p[0].hand.as_slice().contains(&id(&pool, "Fire Energy")));
}

#[test]
fn r5p0_two_trigger_ability() {
    let pool = syn5();
    let fly = id(&pool, "Flygon");
    let ab = pool.card(fly).ability.as_ref().unwrap();
    assert!(ab.has_trigger(Trigger::OnEvolve) && ab.has_trigger(Trigger::OnDamaged) && ab.optional);
    assert!(pool.feat.on_damaged);
    // on evolve: "you may"
    let mut g = duel5(&pool, "Trapinch", "Wall");
    g.p[0].hand.push(fly);
    g.step(&pool, Action::Evolve(0, 0));
    assert!(matches!(g.phase, Phase::Choose(0)));
    let before = g.p[1].deck.len();
    g.step(&pool, Action::PickOpt(1));
    assert_eq!(g.p[1].deck.len(), before - 2);
    // Knocked Out in the Active Spot by an attack: its owner may use it too
    let mut g = duel5(&pool, "Big", "Flygon");
    let before = g.p[0].deck.len();
    g.step(&pool, Action::Attack(0));
    assert!(matches!(g.phase, Phase::Choose(1)), "the defender decides: {:?}", g.phase);
    g.step(&pool, Action::PickOpt(1));
    assert_eq!(g.p[0].deck.len(), before - 2, "the attacker's deck is milled");
    // declining mills nothing
    let mut g = duel5(&pool, "Big", "Flygon");
    let before = g.p[0].deck.len();
    g.step(&pool, Action::Attack(0));
    g.step(&pool, Action::PickOpt(0));
    assert_eq!(g.p[0].deck.len(), before);
}

#[test]
fn r5p0_energy_cards_use_the_tool_vocabulary() {
    let pool = syn5();
    assert!(pool.feat.energy_effects);
    let v = id(&pool, "Voltaic");
    let mut g = duel5(&pool, "Zap", "Wall");
    attach(&pool, &mut g, 0, 0, v);
    attack_with(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[1].slots[0].damage, 50, "+20 on a Lightning holder");
    let mut g = duel5(&pool, "Plain", "Wall");
    attach(&pool, &mut g, 0, 0, v);
    attack_with(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[1].slots[0].damage, 30, "a Colorless holder gets nothing");
    // the Benched Pokémon are not hit
    let mut g = duel5(&pool, "Zap", "Wall");
    put(&mut g, 1, id(&pool, "Wall"));
    attach(&pool, &mut g, 0, 0, v);
    attack_with(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[1].slots[1].damage, 0);
}

#[test]
fn r5p0_fx_kind_of_trainers_and_energy() {
    let pool = syn5();
    let wall = id(&pool, "Wall");
    let fe = id(&pool, "Fire Energy");
    assert_eq!(Game::fx_kind(&pool, EffRef { card: wall, list: ptcg::engine::ATK_LIST, idx: 0 }), fx::ATTACK);
    assert_eq!(Game::fx_kind(&pool, EffRef { card: fe, list: 0, idx: 0 }), fx::ENERGY);
    assert_eq!(Game::fx_kind(&pool, EffRef::NONE), 0);
}

#[test]
fn r5p0_real_pool_cards() {
    let Some(pool) = real() else { return };
    for k in ["sv5-126", "me1-105", "sv6-9", "mep-16", "me2-53", "sv10-3"] {
        assert!(pool.card(id(&pool, k)).searchable(), "{k}");
    }
    assert!(pool.feat.energy_effects, "Voltaic Lightning Energy");
    // (R5 P1 re-encoded real cards with F31 filters, so `feat.xfilter` is now on)
    assert_eq!(pool.card(id(&pool, "mep-16")).ability.as_ref().unwrap().trigger2, Some(Trigger::OnDamaged));
}
