//! Final round, engineer A: Backtrack Badge (re-flip any coin batch of the holder's attack, also after the
//! damage), Lugia ex (DiscardEnergy `per_x`, uncapped coins), Lanturn (Confusion counters), Turtonator
//! (`ESlot::Attacker`), Ledian (`GustFilter`), Shiftry (`ShuffleOppBench{active}`), Swoobat (`BenchToHand`),
//! Ribombee (`DefenderKoPrizeNext`), Legendary Trench (`HealMult`), Paradise Resort (`StadiumRetreat.delta`).

use ptcg::cards::*;
use ptcg::rng::Rng;
use ptcg::state::*;

const SYN_FA: &str = r#"[
 {"name":"Fire Energy","kind":"Energy","basic":true,"provides":["Fire"]},
 {"name":"Water Energy","kind":"Energy","basic":true,"provides":["Water"]},
 {"name":"Wall","kind":"Pokemon","hp":300,"type":"Water","retreat":1,"attacks":[{"name":"Tap","cost":[],"damage":10}]},
 {"name":"Small","kind":"Pokemon","hp":90,"type":"Water","attacks":[{"name":"Tap","cost":[],"damage":10}]},
 {"name":"Mid","kind":"Pokemon","hp":120,"type":"Water","attacks":[{"name":"Tap","cost":[],"damage":10}]},
 {"name":"Badge","kind":"Tool","effects":[{"op":"ToolReflip","once_per_turn":true}],"holder":{"type":"Colorless"}},
 {"name":"Quad","kind":"Pokemon","hp":300,"type":"Colorless","attacks":[{"name":"Four","cost":[],"damage":0,"effects":[{"op":"CoinDamage","flips":4,"per":30}]}]},
 {"name":"Para","kind":"Pokemon","hp":300,"type":"Colorless","attacks":[{"name":"Body Slam","cost":[],"damage":50,"effects":[{"op":"CoinStatus","status":"Paralyzed"}]}]},
 {"name":"Two","kind":"Pokemon","hp":300,"type":"Colorless","attacks":[{"name":"Both","cost":[],"damage":10,"effects":[{"op":"CoinDamage","flips":1,"per":20},{"op":"CoinStatus","status":"Confused"}]}]},
 {"name":"Pair","kind":"Pokemon","hp":300,"type":"Colorless","attacks":[{"name":"Lariat","cost":[],"damage":10,"effects":[
    {"op":"Flip"},{"op":"SkipUnless","cond":{"c":"Heads"},"n":3},{"op":"Flip"},{"op":"SkipUnless","cond":{"c":"Heads"},"n":1},{"op":"BonusDamage","amount":100}]}]},
 {"name":"Aimer","kind":"Pokemon","hp":300,"type":"Colorless","attacks":[{"name":"Aim","cost":[],"damage":0,"effects":[{"op":"ToTarget"},{"op":"CoinDamage","flips":2,"per":50}]}]},
 {"name":"Whirl","kind":"Pokemon","hp":220,"type":"Colorless","ex":true,"attacks":[{"name":"Hyper Whirlpool","cost":[],"damage":140,"effects":[
    {"op":"CoinCount","until_tails":true},{"op":"DiscardEnergy","who":"OppActive","n":1,"per_x":true}]}]},
 {"name":"Lant","kind":"Pokemon","hp":120,"type":"Lightning","attacks":[{"name":"Disorienting Flash","cost":[],"damage":0,"effects":[{"op":"Status","status":"Confused","counters":8}]},
    {"name":"Plain Confuse","cost":[],"damage":0,"effects":[{"op":"Status","status":"Confused"}]}]},
 {"name":"Turt","kind":"Pokemon","hp":300,"type":"Fire","attacks":[{"name":"Tap","cost":[],"damage":10}],
    "ability":{"name":"Shell Spikes","trigger":"OnDamaged","active_only":true,"effects":[{"op":"DiscardEnergy","who":"Attacker","n":1}]}},
 {"name":"Runner","kind":"Pokemon","hp":300,"type":"Water","attacks":[{"name":"U-turn","cost":[],"damage":30,"effects":[{"op":"SwitchSelf"}]}]},
 {"name":"Leddy","kind":"Pokemon","hp":60,"type":"Grass","attacks":[]},
 {"name":"Ledi","kind":"Pokemon","stage":1,"from":"Leddy","hp":90,"type":"Grass","attacks":[],
    "ability":{"name":"Glittering Star Pattern","trigger":"OnEvolve","optional":false,"effects":[{"op":"GustFilter","filter":{"hp_left_le":90},"optional":true}]}},
 {"name":"Shift","kind":"Pokemon","hp":160,"type":"Grass","attacks":[{"name":"Reversing Gust","cost":[],"damage":0,"effects":[{"op":"ShuffleOppBench","targets":1,"active":true}]}]},
 {"name":"Swoo","kind":"Pokemon","hp":90,"type":"Psychic","attacks":[{"name":"Happy Return","cost":[],"damage":0,"effects":[{"op":"BenchToHand"}]}]},
 {"name":"Ribo","kind":"Pokemon","hp":300,"type":"Psychic","attacks":[{"name":"Plentiful Pollen","cost":[],"damage":30,"effects":[{"op":"DefenderKoPrizeNext","n":2}]},
    {"name":"Big","cost":[],"damage":300}]},
 {"name":"Healer","kind":"Pokemon","hp":300,"type":"Grass","attacks":[{"name":"Rest","cost":[],"damage":0,"effects":[{"op":"HealSelf","amount":30}]}]},
 {"name":"Trench","kind":"Stadium","effects":[{"op":"HealMult","factor":2}]},
 {"name":"Resort","kind":"Stadium","effects":[{"op":"StadiumRetreat","delta":-1,"filter":{"name":"Psyduck"}}]},
 {"name":"Castle","kind":"Stadium","effects":[{"op":"StadiumRetreat","set":0,"filter":{"name":"Psyduck"}}]},
 {"name":"Psyduck","kind":"Pokemon","hp":70,"type":"Water","retreat":2,"attacks":[]}
]"#;

fn pool() -> Pool {
    Pool::from_json(SYN_FA).unwrap()
}

fn id(pool: &Pool, s: &str) -> u16 {
    pool.id(s).unwrap_or_else(|| panic!("no card {s}"))
}

/// Turn-3 main phase for player 0; both decks hold 10 Walls, 6 Prizes each, nothing in play.
fn blank(pool: &Pool, seed: u64) -> Game {
    let w = id(pool, "Wall");
    let d = vec![w; 60];
    let mut g = Game::new(pool, &d, &d, seed);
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
    g.rng = Rng::new(seed);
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

fn opp(s: usize) -> Action {
    Action::PickSlot(1 << 4 | s as u8)
}
fn own(s: usize) -> Action {
    Action::PickSlot(s as u8)
}

fn duel(pool: &Pool, mine: &str, theirs: &str, seed: u64) -> Game {
    let mut g = blank(pool, seed);
    put(&mut g, 0, id(pool, mine));
    put(&mut g, 1, id(pool, theirs));
    g
}

fn step(pool: &Pool, g: &mut Game, a: Action) {
    assert!(legal(pool, g).contains(&a), "{a:?} not legal: {:?} (phase {:?})", legal(pool, g), g.phase);
    g.step(pool, a);
}

fn heads_of(g: &Game) -> u32 {
    let n = g.atk.cb_n.min(64) as u32;
    (g.atk.cb & if n >= 64 { u64::MAX } else { (1u64 << n) - 1 }).count_ones()
}

/// The next `k` coins the game's RNG will flip (1 = heads).
fn predict(g: &Game, k: usize) -> Vec<bool> {
    let mut r = g.rng;
    (0..k).map(|_| r.coin()).collect()
}

// ================================================================== Backtrack Badge (F53 v2)

#[test]
fn badge_pass0_batch_shown_then_kept_or_reflipped() {
    let pool = pool();
    for seed in 0..40 {
        // keep: the damage is exactly the shown coins
        let mut g = duel(&pool, "Quad", "Wall", seed);
        g.p[0].slots[0].tool = id(&pool, "Badge");
        step(&pool, &mut g, Action::Attack(0));
        assert_eq!(g.phase, Phase::Choose(0), "the re-flip YesNo after the 4 coins");
        assert_eq!(g.atk.cb_n, 4);
        let h = heads_of(&g);
        assert_eq!(g.p[1].slots[0].damage, 0, "decided before the damage");
        step(&pool, &mut g, Action::PickOpt(0));
        assert_ne!(g.phase, Phase::Choose(0));
        assert_eq!(g.p[1].slots[0].damage, 30 * h as u16, "seed {seed}");
        assert_ne!(g.p[0].reflip_turn, 3, "declining doesn't use the Badge");
        // re-flip: new coins (the next ones of the RNG after the shown 4), once per turn
        let mut g = duel(&pool, "Quad", "Wall", seed);
        g.p[0].slots[0].tool = id(&pool, "Badge");
        step(&pool, &mut g, Action::Attack(0));
        let fresh = predict(&g, 4).iter().filter(|&&c| c).count() as u16;
        step(&pool, &mut g, Action::PickOpt(1));
        assert_ne!(g.phase, Phase::Choose(0), "once per turn: no second offer");
        assert_eq!(g.p[1].slots[0].damage, 30 * fresh, "seed {seed}");
        assert_eq!(g.p[0].reflip_turn, 3);
    }
    // the shown coins are the coins of a Badge-less game with the same RNG
    for seed in 0..20 {
        let mut a = duel(&pool, "Quad", "Wall", seed);
        let mut b = a;
        b.p[0].slots[0].tool = id(&pool, "Badge");
        step(&pool, &mut a, Action::Attack(0));
        step(&pool, &mut b, Action::Attack(0));
        assert_eq!(a.p[1].slots[0].damage, 30 * heads_of(&b) as u16);
    }
}

#[test]
fn badge_covers_coins_flipped_after_the_damage() {
    let pool = pool();
    let mut seen = [false; 2];
    for seed in 0..40 {
        let mut g = duel(&pool, "Para", "Wall", seed);
        g.p[0].slots[0].tool = id(&pool, "Badge");
        step(&pool, &mut g, Action::Attack(0));
        assert_eq!(g.phase, Phase::Choose(0));
        assert_eq!(g.p[1].slots[0].damage, 50, "the damage is done before the CoinStatus coin");
        assert_eq!(g.atk.cb_n, 1);
        let h = heads_of(&g) == 1;
        seen[h as usize] = true;
        step(&pool, &mut g, Action::PickOpt(0));
        assert_eq!(g.p[1].status & PARA != 0, h, "seed {seed}: kept coin");
        // re-flip
        let mut g = duel(&pool, "Para", "Wall", seed);
        g.p[0].slots[0].tool = id(&pool, "Badge");
        step(&pool, &mut g, Action::Attack(0));
        let fresh = predict(&g, 1)[0];
        step(&pool, &mut g, Action::PickOpt(1));
        assert_eq!(g.p[1].status & PARA != 0, fresh, "seed {seed}: re-flipped coin");
    }
    assert!(seen[0] && seen[1]);
}

#[test]
fn badge_two_batches_once_per_turn() {
    let pool = pool();
    // declining the first batch: the second (after the damage) is offered
    let mut g = duel(&pool, "Two", "Wall", 5);
    g.p[0].slots[0].tool = id(&pool, "Badge");
    step(&pool, &mut g, Action::Attack(0));
    assert_eq!((g.phase, g.atk.pass), (Phase::Choose(0), 0));
    step(&pool, &mut g, Action::PickOpt(0));
    assert_eq!((g.phase, g.atk.pass), (Phase::Choose(0), 1), "the CoinStatus coin is offered too");
    step(&pool, &mut g, Action::PickOpt(0));
    assert_ne!(g.phase, Phase::Choose(0));
    // using it on the first batch: no second offer
    let mut g = duel(&pool, "Two", "Wall", 5);
    g.p[0].slots[0].tool = id(&pool, "Badge");
    step(&pool, &mut g, Action::Attack(0));
    step(&pool, &mut g, Action::PickOpt(1));
    assert_ne!(g.phase, Phase::Choose(0));
    assert_eq!(g.p[0].reflip_turn, 3);
}

#[test]
fn badge_one_offer_for_a_flip_run_and_after_a_target_pick() {
    let pool = pool();
    // "flip 2 coins" written as Flip / SkipUnless pairs: one offer covering both coins
    for seed in 0..20 {
        let mut g = duel(&pool, "Pair", "Wall", seed);
        g.p[0].slots[0].tool = id(&pool, "Badge");
        step(&pool, &mut g, Action::Attack(0));
        // the second coin is only flipped when the first is heads
        let first = g.atk.cb & 1 == 1;
        assert_eq!(g.atk.cb_n, if first { 2 } else { 1 }, "seed {seed}");
        let both = heads_of(&g) == 2;
        step(&pool, &mut g, Action::PickOpt(0));
        assert_ne!(g.phase, Phase::Choose(0), "a single offer");
        assert_eq!(g.p[1].slots[0].damage, if both { 110 } else { 10 });
    }
    // a target pick before the coins (pass 0, not a scaler): the coins are still offered
    let mut g = duel(&pool, "Aimer", "Wall", 3);
    put(&mut g, 1, id(&pool, "Mid"));
    g.p[0].slots[0].tool = id(&pool, "Badge");
    step(&pool, &mut g, Action::Attack(0));
    step(&pool, &mut g, opp(1));
    assert_eq!(g.phase, Phase::Choose(0));
    assert_eq!(g.atk.cb_n, 2);
    let h = heads_of(&g) as u16;
    step(&pool, &mut g, Action::PickOpt(0));
    assert_eq!(g.p[1].slots[1].damage, 50 * h);
    // no Badge / a non-Colorless holder: no offer
    let mut g = duel(&pool, "Quad", "Wall", 3);
    step(&pool, &mut g, Action::Attack(0));
    assert_ne!(g.phase, Phase::Choose(0));
    let mut g = duel(&pool, "Lant", "Wall", 3);
    g.p[0].slots[0].tool = id(&pool, "Badge");
    step(&pool, &mut g, Action::Attack(0));
    assert_ne!(g.phase, Phase::Choose(0));
}

// ================================================================== Lugia ex

#[test]
fn lugia_discards_one_energy_per_heads_uncapped() {
    let pool = pool();
    let fire = id(&pool, "Fire Energy");
    let mut multi = false;
    for seed in 0..60 {
        let mut g = duel(&pool, "Whirl", "Wall", seed);
        for _ in 0..12 {
            attach(&pool, &mut g, 1, 0, fire);
        }
        let mut r = g.rng;
        let mut heads = 0;
        while r.coin() {
            heads += 1;
        }
        step(&pool, &mut g, Action::Attack(0));
        assert_ne!(g.phase, Phase::Choose(0), "identical cards: no decision");
        assert_eq!(g.p[1].slots[0].damage, 140);
        assert_eq!(g.p[1].slots[0].n_energy as usize, 12 - heads.min(12), "seed {seed}");
        multi |= heads >= 2;
    }
    assert!(multi);
    // different cards: the attacker picks each one
    let water = id(&pool, "Water Energy");
    let seed = (0..200).find(|&s| predict(&blank(&pool, s), 2) == [true, false]).unwrap();
    let mut g = duel(&pool, "Whirl", "Wall", seed);
    attach(&pool, &mut g, 1, 0, fire);
    attach(&pool, &mut g, 1, 0, water);
    step(&pool, &mut g, Action::Attack(0));
    assert_eq!(g.phase, Phase::Choose(0));
    step(&pool, &mut g, Action::Pick(water));
    assert_eq!(g.p[1].slots[0].energy[..1], [fire]);
}

// ================================================================== Lanturn

#[test]
fn lanturn_confusion_places_eight_counters() {
    let pool = pool();
    let mut hits = 0;
    for seed in 0..40 {
        let mut g = duel(&pool, "Lant", "Wall", seed);
        step(&pool, &mut g, Action::Attack(0));
        assert_eq!(g.p[1].status & CONF, CONF);
        assert_eq!(g.p[1].conf_n, 8);
        // the attack ended player 0's turn
        if g.cur != 1 || g.phase != Phase::Main || g.p[1].status & CONF == 0 {
            continue;
        }
        let tails = !predict(&g, 1)[0];
        step(&pool, &mut g, Action::Attack(0));
        if tails {
            assert_eq!(g.p[1].slots[0].damage, 80, "seed {seed}");
            assert_eq!(g.p[0].slots[0].damage, 0);
            hits += 1;
        } else {
            assert_eq!(g.p[1].slots[0].damage, 0);
            assert_eq!(g.p[0].slots[0].damage, 10);
        }
    }
    assert!(hits > 0);
    // a new, normal Confusion replaces the amount
    let mut g = duel(&pool, "Lant", "Wall", 1);
    g.p[1].status = CONF;
    g.p[1].conf_n = 8;
    step(&pool, &mut g, Action::Attack(1));
    assert_eq!(g.p[1].status & CONF, CONF);
    assert_eq!(g.p[1].conf_n, 0, "back to the normal 3 counters");
}

// ================================================================== Turtonator

#[test]
fn turtonator_discards_from_the_attacking_pokemon_after_it_switched_out() {
    let pool = pool();
    let fire = id(&pool, "Fire Energy");
    let water = id(&pool, "Water Energy");
    let mut g = duel(&pool, "Runner", "Turt", 1);
    attach(&pool, &mut g, 0, 0, fire);
    attach(&pool, &mut g, 0, 0, fire);
    let b = put(&mut g, 0, id(&pool, "Wall"));
    attach(&pool, &mut g, 0, b, water);
    step(&pool, &mut g, Action::Attack(0));
    // the only Benched Pokémon is switched in automatically; then Shell Spikes hits the Runner (now Benched)
    assert_eq!(g.p[1].slots[0].damage, 30);
    assert_eq!(pool.card(g.p[0].slots[0].top()).name, "Wall");
    assert_eq!(g.p[0].slots[0].n_energy, 1, "the new Active keeps its Energy");
    assert_eq!(pool.card(g.p[0].slots[1].top()).name, "Runner");
    assert_eq!(g.p[0].slots[1].n_energy, 1, "an Energy of the Attacking Pokémon is discarded");
    assert_eq!(g.p[0].discard.as_slice(), &[fire]);
}

// ================================================================== Ledian

#[test]
fn ledian_gusts_only_a_benched_pokemon_with_90_hp_or_less_left() {
    let pool = pool();
    let setup = || {
        let mut g = duel(&pool, "Leddy", "Wall", 1);
        put(&mut g, 1, id(&pool, "Wall")); // 300 left
        let m = put(&mut g, 1, id(&pool, "Mid")); // 120 HP, 40 damage: 80 left
        g.p[1].slots[m].damage = 40;
        put(&mut g, 1, id(&pool, "Small")); // 90 left
        put(&mut g, 1, id(&pool, "Mid")); // 120 left
        g.p[0].hand.push(id(&pool, "Ledi"));
        g
    };
    let mut g = setup();
    step(&pool, &mut g, Action::Evolve(0, 0));
    assert_eq!(g.phase, Phase::Choose(0));
    let l = legal(&pool, &g);
    assert!(l.contains(&opp(2)) && l.contains(&opp(3)) && l.contains(&Action::StopPick));
    assert!(!l.contains(&opp(1)) && !l.contains(&opp(4)) && !l.contains(&opp(0)));
    step(&pool, &mut g, opp(2));
    assert_eq!(pool.card(g.p[1].slots[0].top()).name, "Mid");
    assert_eq!(g.p[1].slots[0].damage, 40);
    // "you may": stop
    let mut g = setup();
    step(&pool, &mut g, Action::Evolve(0, 0));
    step(&pool, &mut g, Action::StopPick);
    assert_eq!(pool.card(g.p[1].slots[0].top()).name, "Wall");
    assert_eq!(g.phase, Phase::Main);
    // nothing with 90 HP or less left: no decision
    let mut g = duel(&pool, "Leddy", "Wall", 1);
    put(&mut g, 1, id(&pool, "Mid"));
    g.p[0].hand.push(id(&pool, "Ledi"));
    step(&pool, &mut g, Action::Evolve(0, 0));
    assert_eq!(g.phase, Phase::Main);
}

// ================================================================== Shiftry

#[test]
fn shiftry_may_shuffle_the_opponents_active_into_their_deck() {
    let pool = pool();
    let fire = id(&pool, "Fire Energy");
    let mut g = duel(&pool, "Shift", "Mid", 1);
    attach(&pool, &mut g, 1, 0, fire);
    put(&mut g, 1, id(&pool, "Small"));
    put(&mut g, 1, id(&pool, "Wall"));
    let deck = g.p[1].deck.len();
    step(&pool, &mut g, Action::Attack(0));
    let l = legal(&pool, &g);
    assert!(l.contains(&opp(0)) && l.contains(&opp(1)) && l.contains(&opp(2)));
    step(&pool, &mut g, opp(0));
    assert_eq!(g.p[1].deck.len(), deck + 2, "the Pokémon and its Energy");
    assert_eq!(g.p[1].n, 2);
    // the opponent promotes a new Active
    assert_eq!(g.phase, Phase::Promote(1));
    let l = legal(&pool, &g);
    assert!(l.iter().all(|a| matches!(a, Action::Promote(_))), "{l:?}");
    step(&pool, &mut g, l[0]);
    assert!(!g.p[1].need_active);
    assert!(g.p[1].in_play().iter().all(|s| pool.card(s.top()).name != "Mid"));
    // a Benched one still works
    let mut g = duel(&pool, "Shift", "Mid", 1);
    put(&mut g, 1, id(&pool, "Small"));
    put(&mut g, 1, id(&pool, "Wall"));
    step(&pool, &mut g, Action::Attack(0));
    step(&pool, &mut g, opp(1));
    assert_eq!(g.p[1].n, 2);
    assert_eq!(pool.card(g.p[1].slots[0].top()).name, "Mid");
}

// ================================================================== Swoobat

#[test]
fn swoobat_puts_a_benched_pokemon_and_its_cards_into_the_hand() {
    let pool = pool();
    let fire = id(&pool, "Fire Energy");
    let mut g = duel(&pool, "Swoo", "Wall", 1);
    put(&mut g, 0, id(&pool, "Small"));
    let m = put(&mut g, 0, id(&pool, "Mid"));
    attach(&pool, &mut g, 0, m, fire);
    g.p[0].slots[m].damage = 50;
    step(&pool, &mut g, Action::Attack(0));
    assert_eq!(g.phase, Phase::Choose(0));
    let l = legal(&pool, &g);
    assert!(l.contains(&own(1)) && l.contains(&own(2)) && !l.contains(&own(0)) && !l.contains(&Action::StopPick));
    step(&pool, &mut g, own(2));
    assert_eq!(g.p[0].n, 2);
    let mut hand = g.p[0].hand.as_slice().to_vec();
    hand.sort();
    let mut want = vec![id(&pool, "Mid"), fire];
    want.sort();
    assert_eq!(hand, want);
    // no Benched Pokémon: nothing
    let mut g = duel(&pool, "Swoo", "Wall", 1);
    step(&pool, &mut g, Action::Attack(0));
    assert_ne!(g.phase, Phase::Choose(0));
    assert_eq!(g.p[0].n, 1);
}

// ================================================================== Ribombee

/// Player 0 attacks with Pollen, player 1 passes, then player 0 KOs with "Big" during its next turn.
fn ribombee_game(pool: &Pool, before_ko: impl Fn(&mut Game)) -> Game {
    let mut g = duel(pool, "Ribo", "Mid", 1);
    put(&mut g, 1, id(pool, "Small"));
    step(pool, &mut g, Action::Attack(0));
    assert_eq!(g.p[1].slots[0].damage, 30);
    assert_eq!(g.cur, 1);
    step(pool, &mut g, Action::EndTurn);
    assert_eq!((g.cur, g.turn), (0, 5));
    // skip the draw-phase noise: player 0 is in its main phase
    assert_eq!(g.phase, Phase::Main);
    before_ko(&mut g);
    g
}

#[test]
fn ribombee_two_more_prizes_for_the_defending_pokemon_next_turn() {
    let pool = pool();
    let mut g = ribombee_game(&pool, |_| {});
    let before = g.p[0].prizes.len();
    step(&pool, &mut g, Action::Attack(1));
    assert_eq!(before - g.p[0].prizes.len(), 3, "1 + 2 Prizes");
    // the Defending Pokémon left the Active Spot (and came back): no bonus
    let mut g = ribombee_game(&pool, |g| {
        let p = &mut g.p[1];
        p.slots.swap(0, 1);
        p.slots[1].clear_attack_effects();
        p.slots.swap(0, 1);
    });
    let before = g.p[0].prizes.len();
    step(&pool, &mut g, Action::Attack(1));
    assert_eq!(before - g.p[0].prizes.len(), 1);
    // another Pokémon KO'd: normal Prizes
    let mut g = ribombee_game(&pool, |g| g.p[1].slots.swap(0, 1));
    let before = g.p[0].prizes.len();
    step(&pool, &mut g, Action::Attack(1));
    assert_eq!(before - g.p[0].prizes.len(), 1);
    // not during that next turn (the turn after): normal Prizes
    let mut g = ribombee_game(&pool, |g| g.p[0].dkp_turn = [3, 3]);
    let before = g.p[0].prizes.len();
    step(&pool, &mut g, Action::Attack(1));
    assert_eq!(before - g.p[0].prizes.len(), 1);
    // Pollen again during that next turn, and it KOs the Defending Pokémon: the earlier bonus still counts
    let mut g = ribombee_game(&pool, |g| g.p[1].slots[0].damage = 90);
    let before = g.p[0].prizes.len();
    step(&pool, &mut g, Action::Attack(0));
    assert_eq!(before - g.p[0].prizes.len(), 3);
}

// ================================================================== Legendary Trench / Paradise Resort

#[test]
fn legendary_trench_doubles_healing() {
    let pool = pool();
    for (stadium, left) in [(None, 70), (Some("Trench"), 40)] {
        let mut g = duel(&pool, "Healer", "Wall", 1);
        g.p[0].slots[0].damage = 100;
        if let Some(s) = stadium {
            g.stadium = id(&pool, s);
            g.stadium_owner = 1;
        }
        step(&pool, &mut g, Action::Attack(0));
        assert_eq!(g.p[0].slots[0].damage, left);
    }
    // never more than the damage
    let mut g = duel(&pool, "Healer", "Wall", 1);
    g.p[0].slots[0].damage = 50;
    g.stadium = id(&pool, "Trench");
    step(&pool, &mut g, Action::Attack(0));
    assert_eq!(g.p[0].slots[0].damage, 0);
}

#[test]
fn paradise_resort_psyduck_retreats_for_one_less() {
    let pool = pool();
    let mut g = duel(&pool, "Psyduck", "Psyduck", 1);
    put(&mut g, 0, id(&pool, "Wall"));
    let sl = g.p[0].slots[0];
    assert_eq!(g.retreat_cost_of(&pool, 0, &sl), 2);
    g.stadium = id(&pool, "Resort");
    assert_eq!(g.retreat_cost_of(&pool, 0, &sl), 1);
    let o = g.p[1].slots[0];
    assert_eq!(g.retreat_cost_of(&pool, 1, &o), 1, "both players' Psyduck");
    let w = g.p[0].slots[1];
    assert_eq!(g.retreat_cost_of(&pool, 0, &w), 1, "not a Psyduck");
    g.stadium = id(&pool, "Castle");
    assert_eq!(g.retreat_cost_of(&pool, 0, &sl), 0, "`set` still works");
}

// ================================================================== real pool

#[test]
fn real_cards_load_exact() {
    let Ok(pool) = Pool::load("data/real_cards.json") else { return };
    let card = |k: &str| pool.card(pool.id(k).unwrap_or_else(|| panic!("no card {k}")));
    let atk = |k: &str, a: &str| card(k).attacks.iter().find(|x| x.name == a).unwrap_or_else(|| panic!("{k} {a}")).effects.clone();
    assert!(matches!(atk("sv8pt5-82", "Hyper Whirlpool")[..], [Effect::CoinCount { until_tails: true, .. }, Effect::DiscardEnergy { per_x: true, .. }]));
    assert!(matches!(atk("sv7-49", "Disorienting Flash")[..], [Effect::Status { status: Status::Confused, counters: 8 }]));
    assert!(matches!(atk("me1-15", "Reversing Gust")[..], [Effect::Flip, Effect::SkipUnless { .. }, Effect::ShuffleOppBench { targets: 1, active: true }]));
    assert!(matches!(atk("rsv10pt5-37", "Happy Return")[..], [Effect::BenchToHand]));
    assert!(matches!(atk("sv5-76", "Plentiful Pollen")[..], [Effect::DefenderKoPrizeNext { n: 2 }]));
    let ab = card("me3-17").ability.as_ref().unwrap();
    assert!(matches!(ab.effects[..], [Effect::DiscardEnergy { who: ESlot::Attacker, .. }]));
    let ab = card("sv7-3").ability.as_ref().unwrap();
    assert!(ab.has_trigger(Trigger::OnEvolve) && !ab.optional);
    assert!(matches!(ab.effects[..], [Effect::GustFilter { optional: true, .. }]));
    assert!(matches!(card("dlr-98").effects[..], [Effect::HealMult { factor: 2 }]));
    for k in ["mep-92", "svp-150"] {
        assert!(matches!(card(k).effects[..], [Effect::StadiumRetreat { delta: -1, set: NO_SET, .. }]), "{k}");
    }
    assert!(matches!(card("me5-74").effects[..], [Effect::ToolReflip { once_per_turn: true }]));
    assert!(pool.feat.reflip && pool.feat.heal_mult && pool.feat.def_ko_prize && pool.feat.conf_n);
    // none of them is listed as approximate any more
    if let Ok(cov) = std::fs::read_to_string("data/coverage.json") {
        // coverage.json maps each printing to its status ("exact" / "approx" / "todo")
        let squash: String = cov.chars().filter(|c| !c.is_whitespace()).collect();
        for k in ["me5-74", "sv8pt5-82", "sv7-49", "me3-17", "sv7-3", "me1-15", "rsv10pt5-37", "sv5-76", "dlr-98", "mep-92", "svp-150"] {
            assert!(!squash.contains(&format!("\"{k}\":\"approx\"")), "{k} still approx");
        }
    }
}

/// Random games with decks of the real cards above: card conservation after every step, determinize
/// mid-game, and the new decisions are reached (Badge re-flip offers before / after the damage, Ledian).
#[test]
fn real_cards_random_fuzz() {
    let Ok(pool) = Pool::load("data/real_cards.json") else { return };
    let a = "4 Lugia ex [sv8pt5-82]\n4 Stufful [me1-111]\n4 Bewear [me1-112]\n4 Miltank [me1-106]\n4 Jigglypuff [me2-76]\n4 Backtrack Badge [me5-74]\n\
             4 Legendary Trench [dlr-98]\n4 Potion [me3-83]\n4 Switch [me55-127]\n4 Turtonator [me3-17]\n4 Psyduck [me2pt5-39]\n4 Paradise Resort [mep-92]\n12 Fire Energy [swsh12pt5-153]";
    let b = "4 Chinchou [sv7-48]\n4 Lanturn [sv7-49]\n4 Ledyba [sv7-2]\n4 Ledian [sv7-3]\n4 Seedot [me1-13]\n3 Nuzleaf [me1-14]\n3 Shiftry [me1-15]\n4 Woobat [rsv10pt5-36]\n\
             3 Swoobat [rsv10pt5-37]\n4 Cutiefly [sv5-75]\n4 Ribombee [sv5-76]\n3 Legendary Trench [dlr-98]\n4 Potion [me3-83]\n4 Grass Energy [swsh12pt5-152]\n\
             4 Lightning Energy [swsh12pt5-155]\n4 Psychic Energy [swsh12pt5-156]";
    let (da, db) = (ptcg::deck::from_text(&pool, a).unwrap(), ptcg::deck::from_text(&pool, b).unwrap());
    assert_eq!((da.len(), db.len()), (60, 60));
    let mut offers = [0usize; 2];
    let mut ledian = 0;
    for seed in 0..400u64 {
        let (d0, d1) = if seed % 2 == 0 { (&da, &db) } else { (&db, &da) };
        let mut g = Game::new(&pool, d0, d1, seed);
        let mut r = Rng::new(seed ^ 0x5eed);
        let mut steps = 0u64;
        while !g.is_over() && steps < 3000 {
            let l = legal(&pool, &g);
            assert!(!l.is_empty());
            if matches!(g.phase, Phase::Choose(_)) {
                match (g.choice_effect(&pool), g.choice.kind) {
                    (Some(Effect::ToolReflip { .. }), ChoiceKind::YesNo) => offers[g.atk.pass.min(1) as usize] += 1,
                    (Some(Effect::GustFilter { .. }), ChoiceKind::PickSlot) => ledian += 1,
                    _ => {}
                }
            }
            let act = l[r.below(l.len() as u32) as usize];
            g.step(&pool, act);
            for q in 0..2 {
                assert_eq!(g.card_count(q), 60, "seed {seed} step {steps}: card count of player {q} after {act:?}");
            }
            if steps % 7 == 0 && !g.is_over() {
                let w = g.determinize(g.actor(), seed + steps);
                assert_eq!((w.atk.cb, w.atk.cb_n), (g.atk.cb, g.atk.cb_n));
            }
            steps += 1;
        }
    }
    assert!(offers[0] > 0 && offers[1] > 0 && ledian > 0, "offers {offers:?}, Ledian picks {ledian}");
}
