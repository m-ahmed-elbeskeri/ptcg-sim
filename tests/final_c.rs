//! Final round C: the engine pieces five cards needed to become exact.
//! - Ferrothorn me4-63 Startling Drop: trigger `MilledByOpp` (a card discarded from my deck by the opponent's
//!   attack / Ability / Item / Supporter during their turn), resolved through the trigger queue;
//! - Snorlax me55-119 Good Sleep: `OnCheckup` abilities run during Pokémon Checkup;
//! - Huntail sv10-55 Diver's Catch: `PassiveKoTo{optional}` (the owner answers Yes / No after the KO);
//! - Rotom ex me2-29 Multi Adapter: `PassiveToolSlots` (2 Pokémon Tools on "Rotom" Pokémon, `Slot.tool2`);
//! - Kilowattrel ex sv8-68 Return Charge: switch, then attach (a "no Energy from hand" lock is left behind).

use ptcg::cards::*;
use ptcg::rng::Rng;
use ptcg::state::*;

const SYN_C: &str = r#"[
 {"name":"Water Energy","kind":"Energy","basic":true,"provides":["Water"]},
 {"name":"Lightning Energy","kind":"Energy","basic":true,"provides":["Lightning"]},
 {"name":"Wall","kind":"Pokemon","hp":300,"type":"Colorless","attacks":[{"name":"Tap","cost":[],"damage":10}]},
 {"name":"Hitter","kind":"Pokemon","hp":300,"type":"Colorless","attacks":[{"name":"Hit","cost":[],"damage":100}]},
 {"name":"Ferro","kind":"Pokemon","hp":130,"type":"Metal","attacks":[],
    "ability":{"name":"Startling Drop","trigger":"MilledByOpp","effects":[{"op":"MillOpp","n":8}]}},
 {"name":"Miller","kind":"Pokemon","hp":300,"type":"Colorless","attacks":[{"name":"Dig","cost":[],"damage":0,"effects":[{"op":"MillOpp","n":1}]},
    {"name":"Both Dig","cost":[],"damage":0,"effects":[{"op":"MillBoth","n":1}]}]},
 {"name":"MillItem","kind":"Item","effects":[{"op":"MillOpp","n":1}]},
 {"name":"MillCity","kind":"Stadium","effects":[],"action":[{"op":"MillOpp","n":1}]},
 {"name":"Snor","kind":"Pokemon","hp":160,"type":"Colorless","attacks":[{"name":"Collapse","cost":[],"damage":130,"effects":[{"op":"SelfStatus","status":"Asleep"}]}],
    "ability":{"name":"Good Sleep","trigger":"OnCheckup","effects":[{"op":"Require","cond":{"c":"SelfMatch","filter":{"status":["Asleep"]}}},{"op":"HealFull"}]}},
 {"name":"Lock","kind":"Stadium","effects":[{"op":"NoAbilities","filter":{}}]},
 {"name":"Hunt","kind":"Pokemon","hp":110,"type":"Water","attacks":[],
    "ability":{"name":"Diver's Catch","trigger":"Passive","effects":[{"op":"PassiveKoTo","dest":"Hand","by_attack":true,"optional":true,
      "cards":{"kind":"BasicEnergy","type":"Water"},"ko":{"type":"Water"}}]}},
 {"name":"Fish","kind":"Pokemon","hp":60,"type":"Water","attacks":[]},
 {"name":"Rock","kind":"Pokemon","hp":60,"type":"Fighting","attacks":[]},
 {"name":"Kilo","kind":"Pokemon","hp":260,"type":"Lightning","attacks":[{"name":"Return Charge","cost":[],"damage":0,"effects":[
    {"op":"SkipUnless","cond":{"c":"BenchHas","n":1,"filter":{}},"n":2},{"op":"SwitchSelf"},
    {"op":"Attach","from":"Hand","n":2,"filter":{"kind":"BasicEnergy","type":"Lightning"},"to":{"where":"Self"}}]}]},
 {"name":"Rotom ex","kind":"Pokemon","hp":190,"type":"Lightning","tags":["ex"],"attacks":[{"name":"Bolt","cost":[],"damage":10}],
    "ability":{"name":"Multi Adapter","trigger":"Passive","effects":[{"op":"PassiveToolSlots","filter":{"name_has":"Rotom"}}]}},
 {"name":"Wash Rotom","kind":"Pokemon","hp":90,"type":"Water","attacks":[{"name":"Splash","cost":[],"damage":10}]},
 {"name":"Cape","kind":"Tool","effects":[{"op":"ToolHp","amount":30}]},
 {"name":"Vest","kind":"Tool","effects":[{"op":"ToolHp","amount":50}]},
 {"name":"Memory","kind":"Tool","effects":[],"attacks":[{"name":"Geo","cost":[],"damage":70}]},
 {"name":"Scrapper","kind":"Item","effects":[{"op":"DiscardTools","n":2,"upto":true,"sides":"Both"}]},
 {"name":"Ruff","kind":"Supporter","effects":[{"op":"DiscardTargetTool"}]},
 {"name":"RockLock","kind":"Stadium","effects":[{"op":"NoAbilities","filter":{"ex":true}}]}
]"#;

fn pool() -> Pool {
    Pool::from_json(SYN_C).unwrap()
}

fn id(pool: &Pool, s: &str) -> u16 {
    pool.id(s).unwrap_or_else(|| panic!("no card {s}"))
}

/// Turn-3 main phase for player 0; both decks hold 10 Walls, 6 Prizes each, nothing in play.
fn blank(pool: &Pool) -> Game {
    let w = id(pool, "Wall");
    let d = vec![w; 60];
    let mut g = Game::new(pool, &d, &d, 1);
    for q in 0..2 {
        let pl = &mut g.p[q];
        pl.hand.clear();
        pl.deck.clear();
        pl.prizes.clear();
        pl.discard.clear();
        pl.n = 0;
        for _ in 0..10 {
            pl.deck.push(w);
        }
        for _ in 0..6 {
            pl.prizes.push(w);
        }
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

/// Answer every open decision with the first legal answer that is not StopPick.
fn drain(pool: &Pool, g: &mut Game) {
    let mut guard = 0;
    while let Phase::Choose(_) = g.phase {
        let l = legal(pool, g);
        let a = l.iter().copied().find(|a| !matches!(a, Action::StopPick)).unwrap_or(l[0]);
        g.step(pool, a);
        guard += 1;
        assert!(guard < 50, "decision loop");
    }
}

// ------------------------------------------------------------------ Ferrothorn

#[test]
fn finalc_ferrothorn_milled_by_opponent_attack() {
    let pool = pool();
    let mut g = blank(&pool);
    put(&mut g, 0, id(&pool, "Miller"));
    put(&mut g, 1, id(&pool, "Wall"));
    g.p[1].deck.push(id(&pool, "Ferro"));
    let total = [g.card_count(0), g.card_count(1)];
    g.step(&pool, Action::Attack(0));
    // the attack milled Ferro; at the end of p0's turn Startling Drop discards p0's top 8
    assert_eq!(g.p[1].discard.as_slice(), &[id(&pool, "Ferro")]);
    assert_eq!(g.p[0].discard.len(), 8, "8 cards of the attacker's deck");
    assert_eq!(g.p[0].deck.len(), 2);
    assert_eq!(g.cur, 1);
    assert_eq!([g.card_count(0), g.card_count(1)], total);
}

#[test]
fn finalc_ferrothorn_item_and_not_stadium_or_own() {
    let pool = pool();
    // an Item: resolved right after the Item
    let mut g = blank(&pool);
    put(&mut g, 0, id(&pool, "Wall"));
    put(&mut g, 1, id(&pool, "Wall"));
    g.p[1].deck.push(id(&pool, "Ferro"));
    let it = id(&pool, "MillItem");
    g.p[0].hand.push(it);
    g.step(&pool, Action::Trainer(hand_idx(&g, 0, it), 0));
    assert_eq!(g.n_trig, 0);
    assert_eq!(g.p[0].deck.len(), 2, "8 milled after the Item");
    assert_eq!(g.phase, Phase::Main);
    // a Stadium's action is not an attack / Ability / Item / Supporter: nothing
    let mut g = blank(&pool);
    put(&mut g, 0, id(&pool, "Wall"));
    put(&mut g, 1, id(&pool, "Wall"));
    g.p[1].deck.push(id(&pool, "Ferro"));
    g.stadium = id(&pool, "MillCity");
    g.stadium_owner = 0;
    assert!(legal(&pool, &g).contains(&Action::StadiumAct));
    g.step(&pool, Action::StadiumAct);
    assert_eq!(g.p[1].discard.len(), 1);
    assert_eq!(g.p[0].deck.len(), 10, "a Stadium mill does not trigger it");
    // my own Ferro milled by my own attack (MillBoth): nothing; the opponent's Ferro: their Startling Drop
    let mut g = blank(&pool);
    put(&mut g, 0, id(&pool, "Miller"));
    put(&mut g, 1, id(&pool, "Wall"));
    g.p[0].deck.push(id(&pool, "Ferro"));
    g.step(&pool, Action::Attack(1));
    assert_eq!(g.p[0].discard.as_slice(), &[id(&pool, "Ferro")]);
    assert_eq!(g.p[1].discard.len(), 1, "only the Both Dig card");
    assert_eq!(g.p[0].deck.len(), 10, "own mill: no trigger");
}

// ------------------------------------------------------------------ Snorlax

#[test]
fn finalc_snorlax_good_sleep() {
    let pool = pool();
    let mut seen = [false; 2];
    for seed in 0..40u64 {
        let mut g = blank(&pool);
        g.rng = Rng::new(seed);
        put(&mut g, 0, id(&pool, "Snor"));
        put(&mut g, 1, id(&pool, "Wall"));
        g.p[0].slots[0].damage = 100;
        g.p[0].status = ASLEEP | POISON;
        g.step(&pool, Action::EndTurn);
        let asleep = g.p[0].status & ASLEEP != 0;
        // Poison (10) first, then the Sleep flip; still Asleep: all damage healed
        assert_eq!(g.p[0].slots[0].damage, if asleep { 0 } else { 110 }, "seed {seed}");
        seen[asleep as usize] = true;
    }
    assert_eq!(seen, [true, true], "both coin results seen");
    // not Asleep: nothing; ability switched off: nothing
    let mut g = blank(&pool);
    put(&mut g, 0, id(&pool, "Snor"));
    put(&mut g, 1, id(&pool, "Wall"));
    g.p[0].slots[0].damage = 100;
    g.step(&pool, Action::EndTurn);
    assert_eq!(g.p[0].slots[0].damage, 100);
    for seed in 0..20u64 {
        let mut g = blank(&pool);
        g.rng = Rng::new(seed);
        put(&mut g, 0, id(&pool, "Snor"));
        put(&mut g, 1, id(&pool, "Wall"));
        g.stadium = id(&pool, "Lock");
        g.stadium_owner = 1;
        g.p[0].slots[0].damage = 100;
        g.p[0].status = ASLEEP;
        g.step(&pool, Action::EndTurn);
        assert_eq!(g.p[0].slots[0].damage, 100, "no Abilities: no heal");
    }
}

// ------------------------------------------------------------------ Huntail

fn huntail_ko(pool: &Pool, victim: &str, answer: Option<u8>) -> Game {
    let mut g = blank(pool);
    put(&mut g, 0, id(pool, "Hitter"));
    let v = put(&mut g, 1, id(pool, victim));
    put(&mut g, 1, id(pool, "Hunt"));
    put(&mut g, 1, id(pool, "Wall"));
    let (w, l) = (id(pool, "Water Energy"), id(pool, "Lightning Energy"));
    attach(pool, &mut g, 1, v, w);
    attach(pool, &mut g, 1, v, l);
    attach(pool, &mut g, 1, v, w);
    let total = [g.card_count(0), g.card_count(1)];
    g.step(pool, Action::Attack(0));
    if let Some(k) = answer {
        assert_eq!(g.phase, Phase::Choose(1), "Huntail's owner decides");
        assert_eq!(g.choice.purpose, Purpose::KoToYes);
        assert_eq!(legal(pool, &g), vec![Action::PickOpt(0), Action::PickOpt(1)]);
        assert_eq!(g.p[1].discard.len(), 4, "until then the cards are in the discard pile");
        g.step(pool, Action::PickOpt(k));
    }
    // the KO'd owner promotes
    assert_eq!(g.phase, Phase::Promote(1));
    g.step(pool, Action::Promote(1));
    assert_eq!([g.card_count(0), g.card_count(1)], total);
    g
}

#[test]
fn finalc_huntail_you_may() {
    let pool = pool();
    let w = id(&pool, "Water Energy");
    // Yes: both Basic Water Energy to the hand, the Lightning Energy and the Pokémon to the discard pile
    let g = huntail_ko(&pool, "Fish", Some(1));
    let hand_w = g.p[1].hand.as_slice().iter().filter(|&&c| c == w).count();
    assert_eq!(hand_w, 2);
    assert_eq!(g.p[1].discard.len(), 2);
    assert!(!g.p[1].discard.as_slice().contains(&w));
    // No: all of it in the discard pile
    let g = huntail_ko(&pool, "Fish", Some(0));
    assert!(!g.p[1].hand.as_slice().contains(&w));
    assert_eq!(g.p[1].discard.len(), 4);
    // not a Water Pokémon: no question
    let g = huntail_ko(&pool, "Rock", None);
    assert_eq!(g.p[1].discard.len(), 4);
    // Huntail itself is a Water Pokémon
    let mut g = blank(&pool);
    put(&mut g, 0, id(&pool, "Hitter"));
    let v = put(&mut g, 1, id(&pool, "Hunt"));
    put(&mut g, 1, id(&pool, "Wall"));
    attach(&pool, &mut g, 1, v, w);
    g.p[1].slots[v].damage = 20;
    g.step(&pool, Action::Attack(0));
    assert_eq!(g.choice.purpose, Purpose::KoToYes);
    g.step(&pool, Action::PickOpt(1));
    assert_eq!(g.p[1].hand.as_slice(), &[w]);
}

#[test]
fn finalc_huntail_not_for_counters_or_own_turn() {
    let pool = pool();
    // KO'd during the Checkup (Poison counters): not "damage from an attack"
    let mut g = blank(&pool);
    put(&mut g, 0, id(&pool, "Wall"));
    let v = put(&mut g, 1, id(&pool, "Fish"));
    put(&mut g, 1, id(&pool, "Hunt"));
    let w = id(&pool, "Water Energy");
    attach(&pool, &mut g, 1, v, w);
    g.p[1].slots[v].damage = 50;
    g.p[1].status = POISON;
    g.step(&pool, Action::EndTurn);
    assert_eq!(g.phase, Phase::Promote(1));
    assert!(g.p[1].discard.as_slice().contains(&w));
}

// ------------------------------------------------------------------ Kilowattrel ex

#[test]
fn finalc_return_charge_switch_then_attach() {
    let pool = pool();
    let mut g = blank(&pool);
    let k = put(&mut g, 0, id(&pool, "Kilo"));
    put(&mut g, 0, id(&pool, "Wall"));
    put(&mut g, 1, id(&pool, "Wall"));
    let l = id(&pool, "Lightning Energy");
    for _ in 0..3 {
        g.p[0].hand.push(l);
    }
    // a Cursed Roots-style lock: no Energy from hand onto the Defending Pokémon during this turn
    g.p[0].slots[k].lk_turn = g.turn;
    g.p[0].slots[k].lk_bits = lk::NO_ATTACH;
    g.step(&pool, Action::Attack(0));
    drain(&pool, &mut g);
    // Kilowattrel ex moved to the Bench (the lock ended there) and got 2 Lightning Energy
    let pl = &g.p[0];
    let s = (0..pl.n as usize).find(|&s| pl.slots[s].top() == id(&pool, "Kilo")).unwrap();
    assert_eq!(s, 1, "on the Bench");
    assert_eq!(pl.slots[s].n_energy, 2);
    assert_eq!(pl.hand.as_slice(), &[l], "1 Energy left");
}

// ------------------------------------------------------------------ Rotom ex

fn tool_hand(pool: &Pool, g: &mut Game, q: usize, names: &[&str]) {
    for n in names {
        g.p[q].hand.push(id(pool, n));
    }
}

#[test]
fn finalc_rotom_two_tools() {
    let pool = pool();
    let mut g = blank(&pool);
    let r = put(&mut g, 0, id(&pool, "Rotom ex"));
    let wr = put(&mut g, 0, id(&pool, "Wash Rotom"));
    let wall = put(&mut g, 0, id(&pool, "Wall"));
    put(&mut g, 1, id(&pool, "Wall"));
    tool_hand(&pool, &mut g, 0, &["Cape", "Vest", "Cape", "Cape", "Vest", "Memory"]);
    let (cape, vest, mem) = (id(&pool, "Cape"), id(&pool, "Vest"), id(&pool, "Memory"));
    for s in [r, wr, wall] {
        g.step(&pool, Action::Trainer(hand_idx(&g, 0, cape), s as u8));
    }
    // a second Tool: only on the Rotom Pokémon
    let l = legal(&pool, &g);
    let h = hand_idx(&g, 0, vest);
    assert!(l.contains(&Action::Trainer(h, r as u8)) && l.contains(&Action::Trainer(h, wr as u8)));
    assert!(!l.contains(&Action::Trainer(h, wall as u8)), "Wall has its Tool");
    g.step(&pool, Action::Trainer(h, r as u8));
    assert_eq!((g.p[0].slots[r].tool, g.p[0].slots[r].tool2), (cape, vest));
    assert_eq!(g.hp(&pool, 0, r), 190 + 30 + 50, "both Tools work");
    // a third: no room
    let h = hand_idx(&g, 0, vest);
    assert!(!legal(&pool, &g).contains(&Action::Trainer(h, r as u8)));
    // Tool attacks of either Tool: Memory as the second Tool of Wash Rotom (Active after a switch)
    let total = g.card_count(0);
    g.step(&pool, Action::Trainer(hand_idx(&g, 0, mem), wr as u8));
    assert_eq!(g.p[0].slots[wr].tool2, mem);
    assert_eq!(g.card_count(0), total);
    g.p[0].slots.swap(0, wr);
    assert!(legal(&pool, &g).contains(&Action::Attack(ATK_TOOL | 4)), "{:?}", legal(&pool, &g));
    assert_eq!(g.attack_of(ATK_TOOL | 4), (mem, 0));
    g.step(&pool, Action::Attack(ATK_TOOL | 4));
    assert_eq!(g.p[1].slots[0].damage, 70);
}

#[test]
fn finalc_rotom_tool_removal_picks_the_tool() {
    let pool = pool();
    let (cape, vest) = (id(&pool, "Cape"), id(&pool, "Vest"));
    for k in 0..2u8 {
        // Ruffian-style: the player picks which of the 2 Tools
        let mut g = blank(&pool);
        put(&mut g, 0, id(&pool, "Wall"));
        let r = put(&mut g, 1, id(&pool, "Rotom ex"));
        g.p[1].slots[r].tool = cape;
        g.p[1].slots[r].tool2 = vest;
        let ruff = id(&pool, "Ruff");
        g.p[0].hand.push(ruff);
        g.step(&pool, Action::Trainer(hand_idx(&g, 0, ruff), r as u8));
        assert_eq!(g.phase, Phase::Choose(0));
        assert_eq!(legal(&pool, &g), vec![Action::PickOpt(0), Action::PickOpt(1)]);
        g.step(&pool, Action::PickOpt(k));
        assert_eq!(g.p[1].slots[r].tool, if k == 0 { vest } else { cape });
        assert_eq!(g.p[1].slots[r].tool2, NONE);
        assert_eq!(g.p[1].discard.as_slice(), &[if k == 0 { cape } else { vest }]);
        assert_eq!(g.card_count(1), 16 + 3);
        // Tool Scrapper: the same Pokémon may be picked again for its other Tool
        let mut g = blank(&pool);
        put(&mut g, 0, id(&pool, "Wall"));
        let r = put(&mut g, 1, id(&pool, "Rotom ex"));
        g.p[1].slots[r].tool = cape;
        g.p[1].slots[r].tool2 = vest;
        let sc = id(&pool, "Scrapper");
        g.p[0].hand.push(sc);
        g.step(&pool, Action::Trainer(hand_idx(&g, 0, sc), 0));
        assert_eq!(g.phase, Phase::Choose(0));
        g.step(&pool, Action::PickSlot(1 << 4 | r as u8));
        assert_eq!(g.choice.kind, ChoiceKind::PickOpt);
        g.step(&pool, Action::PickOpt(k));
        assert_eq!(g.p[1].slots[r].tool, if k == 0 { vest } else { cape });
        assert!(legal(&pool, &g).contains(&Action::PickSlot(1 << 4 | r as u8)));
        g.step(&pool, Action::PickSlot(1 << 4 | r as u8));
        assert_eq!(g.p[1].slots[r].n_tools(), 0);
        assert_eq!(g.x, 2);
        assert_eq!(g.p[1].discard.len(), 2);
        assert_eq!(g.phase, Phase::Main);
    }
}

#[test]
fn finalc_rotom_ability_goes_away() {
    let pool = pool();
    let (cape, vest) = (id(&pool, "Cape"), id(&pool, "Vest"));
    // Rotom ex is Knocked Out: Wash Rotom's owner discards 1 of its 2 Tools (their pick) before promoting
    let mut g = blank(&pool);
    put(&mut g, 0, id(&pool, "Hitter"));
    let r = put(&mut g, 1, id(&pool, "Rotom ex"));
    let wr = put(&mut g, 1, id(&pool, "Wash Rotom"));
    g.p[1].slots[r].tool = cape;
    g.p[1].slots[r].tool2 = vest;
    g.p[1].slots[wr].tool = cape;
    g.p[1].slots[wr].tool2 = vest;
    g.p[1].slots[r].damage = 200;
    let total = [g.card_count(0), g.card_count(1)];
    g.step(&pool, Action::Attack(0));
    assert_eq!(g.p[1].n, 1);
    assert_eq!(g.p[1].discard.len(), 3, "Rotom ex and both its Tools");
    assert_eq!(g.phase, Phase::Choose(1));
    assert_eq!(g.choice.purpose, Purpose::ToolExcess);
    g.step(&pool, Action::PickOpt(0));
    assert_eq!((g.p[1].slots[0].tool, g.p[1].slots[0].tool2), (vest, NONE));
    assert_eq!([g.card_count(0), g.card_count(1)], total);
    // an ability lock on Pokémon ex (a Stadium played): the owner answers at the end of that step
    let mut g = blank(&pool);
    put(&mut g, 0, id(&pool, "Wall"));
    put(&mut g, 1, id(&pool, "Rotom ex"));
    let wr = put(&mut g, 1, id(&pool, "Wash Rotom"));
    g.p[1].slots[wr].tool = cape;
    g.p[1].slots[wr].tool2 = vest;
    assert_eq!(g.hp(&pool, 1, wr), 90 + 80);
    let st = id(&pool, "RockLock");
    g.p[0].hand.push(st);
    g.step(&pool, Action::Trainer(hand_idx(&g, 0, st), 0));
    assert_eq!(g.phase, Phase::Choose(1));
    assert_eq!(g.choice.purpose, Purpose::ToolExcess);
    // meanwhile only the first Tool works
    assert_eq!(g.hp(&pool, 1, wr), 90 + 30);
    g.step(&pool, Action::PickOpt(1));
    assert_eq!((g.p[1].slots[wr].tool, g.p[1].slots[wr].tool2), (cape, NONE));
    assert_eq!(g.phase, Phase::Main);
    assert_eq!(g.cur, 0);
    // two copies of the same Tool: no decision
    let mut g = blank(&pool);
    put(&mut g, 0, id(&pool, "Wall"));
    let r = put(&mut g, 1, id(&pool, "Rotom ex"));
    let wr = put(&mut g, 1, id(&pool, "Wash Rotom"));
    g.p[1].slots[wr].tool = cape;
    g.p[1].slots[wr].tool2 = cape;
    let _ = r;
    let st = id(&pool, "RockLock");
    g.p[0].hand.push(st);
    let total = g.card_count(1);
    g.step(&pool, Action::Trainer(hand_idx(&g, 0, st), 0));
    assert_eq!(g.phase, Phase::Main);
    assert_eq!(g.p[1].slots[wr].n_tools(), 1);
    assert_eq!(g.card_count(1), total);
}

// ------------------------------------------------------------------ real cards

fn real() -> Option<Pool> {
    Pool::load("data/real_cards.json").ok()
}

fn deck_of(pool: &Pool, list: &[(usize, &str)]) -> Vec<u16> {
    let mut d = Vec::new();
    for &(n, c) in list {
        let i = pool.id(c).unwrap_or_else(|| panic!("no card {c}"));
        d.extend(std::iter::repeat(i).take(n));
    }
    assert_eq!(d.len(), 60);
    d
}

#[test]
fn finalc_real_cards_exact() {
    let Some(pool) = real() else { return };
    let ab = |k: &str| pool.card(pool.id(k).unwrap()).ability.clone().unwrap();
    assert!(ab("me4-63").has_trigger(Trigger::MilledByOpp));
    assert!(ab("me55-119").has_trigger(Trigger::OnCheckup));
    assert!(matches!(ab("sv10-55").effects[0], Effect::PassiveKoTo { optional: true, .. }));
    assert!(matches!(ab("me2-29").effects[0], Effect::PassiveToolSlots { .. }));
    let kilo = pool.card(pool.id("sv8-68").unwrap());
    assert!(matches!(kilo.attacks[0].effects[1], Effect::SwitchSelf));
    assert!(pool.feat.multi_tool && pool.feat.milled && pool.feat.on_checkup && pool.feat.koto_opt);
    if let Ok(cov) = std::fs::read_to_string("data/coverage.json") {
        for k in ["me4-63", "me55-119", "sv10-55", "me2-29", "sv8-68"] {
            assert!(cov.contains(&format!("\"{k}\": \"exact\"")), "{k} exact in coverage.json");
        }
    }
}

/// Random play with decks full of the five cards (and Tools, Tool removal, opponent mills): every card stays
/// accounted for (two Tools on a Pokémon included) and determinize keeps the counts.
#[test]
fn finalc_real_fuzz() {
    let Some(pool) = real() else { return };
    let a = deck_of(
        &pool,
        &[
            (4, "me2-29"),
            (4, "sv10-77"),
            (2, "sv10-61"),
            (2, "me4-62"),
            (2, "me4-63"),
            (4, "me55-119"),
            (3, "Hero's Cape"),
            (3, "me2pt5-181"),
            (2, "Maximum Belt"),
            (2, "Payapa Berry"),
            (1, "Handheld Fan"),
            (1, "Lucky Helmet"),
            (2, "Technical Machine: Fluorite"),
            (3, "me4-115"),
            (3, "Ruffian"),
            (4, "sv8pt5-55"),
            (18, "sv1-257"),
        ],
    );
    let b = deck_of(
        &pool,
        &[
            (4, "sv10-54"),
            (4, "sv10-55"),
            (4, "sv8-66"),
            (4, "sv8-68"),
            (4, "me55-119"),
            (3, "me4-62"),
            (3, "me4-63"),
            (4, "sv10-94"),
            (4, "sv8pt5-55"),
            (2, "Ruffian"),
            (2, "me4-115"),
            (12, "sv2-279"),
            (10, "sv1-257"),
        ],
    );
    let decks = [a, b];
    let mut rng = Rng::new(11);
    let mut list = ActList::new();
    let mut stats = [0u32; 5];
    for gi in 0..1500u64 {
        let (x, y) = ((gi % 2) as usize, ((gi / 2) % 2) as usize);
        let mut g = Game::new(&pool, &decks[x], &decks[y], gi);
        let mut steps = 0;
        while !g.is_over() {
            g.legal(&pool, &mut list);
            assert!(list.n > 0, "no legal moves in phase {:?}", g.phase);
            if steps % 5 == 0 {
                let d = g.determinize(g.actor(), gi ^ steps as u64);
                for q in 0..2 {
                    assert_eq!(d.card_count(q), 60, "determinize game {gi} step {steps}");
                }
            }
            let a = list.a[rng.below(list.n as u32) as usize];
            g.step(&pool, a);
            for q in 0..2 {
                assert_eq!(g.card_count(q), 60, "game {gi} step {steps} after {a:?}");
                for s in 0..g.p[q].n as usize {
                    let sl = &g.p[q].slots[s];
                    assert!(sl.tool2 == NONE || sl.tool != NONE, "tool2 without tool");
                    stats[0] += (sl.tool2 != NONE) as u32;
                }
            }
            stats[3] += g.n_trig as u32;
            if let Phase::Choose(_) = g.phase {
                match g.choice.purpose {
                    Purpose::KoToYes => stats[1] += 1,
                    Purpose::ToolExcess => stats[2] += 1,
                    _ => {}
                }
            }
            steps += 1;
            assert!(steps < 20000);
        }
    }
    eprintln!("final C fuzz: steps with a second Tool {}, Huntail questions {}, Tool-excess choices {}, queued triggers {}", stats[0], stats[1], stats[2], stats[3]);
    assert!(stats[0] > 0, "a second Tool was attached");
    assert!(stats[1] > 0, "Huntail's question came up");
}
