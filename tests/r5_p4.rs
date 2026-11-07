//! Round 5, package P4 (data/effects/todo/FEATURES_R5.md): removal and KO effects (F39), Prize modifiers /
//! taking Prizes / winning (F40), random opponent hand cards (F33), opponent-side actions and Search v3 (F46),
//! hidden-information ops (F49), `no_recover` (GAP-B), determinize correctness (F56) and the incremental
//! `update_info` (F57b). Synthetic pool `SYN5_P4`; real-pool checks at the end.

use ptcg::cards::*;
use ptcg::deck;
use ptcg::rng::Rng;
use ptcg::state::*;

const SYN5_P4: &str = r#"[
 {"name":"Wall","kind":"Pokemon","hp":300,"type":"Water","retreat":1,"attacks":[{"name":"Tap","cost":[],"damage":10}]},
 {"name":"Wall2","kind":"Pokemon","stage":1,"from":"Wall","hp":300,"type":"Water","retreat":1,"attacks":[{"name":"Tap","cost":[],"damage":10}]},
 {"name":"Weak","kind":"Pokemon","hp":40,"type":"Water","retreat":1,"attacks":[{"name":"Tap","cost":[],"damage":10}]},
 {"name":"Weak2","kind":"Pokemon","hp":40,"type":"Grass","retreat":1,"attacks":[{"name":"Tap","cost":[],"damage":10}]},
 {"name":"Tera","kind":"Pokemon","tags":["tera"],"hp":100,"type":"Water","retreat":1,"attacks":[{"name":"Tap","cost":[],"damage":10}]},
 {"name":"Mist Energy","kind":"Energy","provides":["Colorless"],"prevent_effects":true},
 {"name":"Fire Energy","kind":"Energy","basic":true,"provides":["Fire"]},
 {"name":"Big","kind":"Pokemon","hp":100,"type":"Colorless","attacks":[{"name":"Smash","cost":[],"damage":300}]},
 {"name":"Big ex","kind":"Pokemon","ex":true,"hp":200,"type":"Colorless","attacks":[{"name":"Smash","cost":[],"damage":400}]},
 {"name":"Furfrou","kind":"Pokemon","hp":90,"type":"Colorless","attacks":[{"name":"Hand Trim","cost":[],"damage":0,"effects":[{"op":"OppHandRandom","until":5,"dest":"Discard"}]}]},
 {"name":"Snorunt","kind":"Pokemon","hp":70,"type":"Water","attacks":[{"name":"Astonish","cost":[],"damage":20,"effects":[{"op":"OppHandRandom","n":1,"dest":"Deck","reveal":true}]}]},
 {"name":"Exeggutor ex","kind":"Pokemon","ex":true,"hp":300,"type":"Grass","attacks":[{"name":"Swing","cost":[],"damage":0,"effects":[{"op":"KnockOut","where":"Choose","side":"Opp","filter":{"stage":0},"bench_only":true}]}]},
 {"name":"Inteleon","kind":"Pokemon","hp":150,"type":"Water","attacks":[{"name":"Bring Down","cost":[],"damage":0,"effects":[{"op":"KnockOut","where":"LeastHp","side":"Both","except_self":true}]}]},
 {"name":"Gengar ex","kind":"Pokemon","ex":true,"hp":280,"type":"Darkness","attacks":[{"name":"Tap","cost":[],"damage":10}],
    "ability":{"name":"Fainting Spell","trigger":"OnDamaged","active_only":false,"ko_only":true,"effects":[{"op":"KnockOut","where":"Attacker"}]}},
 {"name":"Gengar","kind":"Pokemon","hp":130,"type":"Darkness","attacks":[{"name":"Tap","cost":[],"damage":10}],
    "ability":{"name":"Infinite Shadow","trigger":"Passive","effects":[{"op":"PassiveKoTo","dest":"Hand","by_attack":true}]}},
 {"name":"Mega Gengar ex","kind":"Pokemon","ex":true,"hp":350,"type":"Darkness","attacks":[{"name":"Tap","cost":[],"damage":10}],
    "ability":{"name":"Shadowy Concealment","trigger":"Passive","no_stack":true,"effects":[{"op":"PassivePrize","delta":-1,"ko":{"type":"Darkness"},"by":{"ex":true},"by_attack":true}]}},
 {"name":"Dark ex","kind":"Pokemon","ex":true,"hp":100,"type":"Darkness","attacks":[{"name":"Tap","cost":[],"damage":10}]},
 {"name":"Shedinja","kind":"Pokemon","hp":60,"type":"Psychic","attacks":[{"name":"Tap","cost":[],"damage":10}],
    "ability":{"name":"Fragile Husk","trigger":"Passive","effects":[{"op":"PassivePrize","set":0,"self_only":true,"by":{"ex":true},"by_attack":true}]}},
 {"name":"Hydreigon ex","kind":"Pokemon","ex":true,"hp":330,"type":"Darkness","attacks":[{"name":"Dark Bite","cost":[],"damage":400}],
    "ability":{"name":"Greedy Eater","trigger":"Passive","effects":[{"op":"PassivePrize","delta":1,"side":"Opp","ko":{"stage":0},"by_self":true,"by_attack":true}]}},
 {"name":"Pecharunt ex","kind":"Pokemon","ex":true,"hp":190,"type":"Darkness","attacks":[{"name":"Tap","cost":[],"damage":10}]},
 {"name":"Munkidori ex","kind":"Pokemon","ex":true,"hp":100,"type":"Psychic","attacks":[{"name":"Tap","cost":[],"damage":10}],
    "ability":{"name":"Oh No You Don't","trigger":"Passive","effects":[{"op":"Require","cond":{"c":"InPlayHas","n":1,"filter":{"name":"Pecharunt ex"}}},{"op":"PassivePrize","delta":-1,"self_only":true,"by_attack":true}]}},
 {"name":"Togekiss","kind":"Pokemon","hp":140,"type":"Psychic","attacks":[{"name":"Tap","cost":[],"damage":10}],
    "ability":{"name":"Wonder Kiss","trigger":"Passive","no_stack":true,"effects":[{"op":"PassivePrize","delta":1,"side":"Opp","where":"Active","coin":true}]}},
 {"name":"Umbreon ex","kind":"Pokemon","ex":true,"hp":280,"type":"Darkness","attacks":[{"name":"Onyx","cost":[],"damage":0,"effects":[{"op":"DiscardEnergy","who":"Self","all":true},{"op":"TakePrizes","n":1}]}]},
 {"name":"Sigilyph","kind":"Pokemon","hp":110,"type":"Psychic","attacks":[{"name":"Victory Symbol","cost":[],"damage":0,"effects":[{"op":"SkipUnless","cond":{"c":"MyPrizesEq","n":1},"n":1},{"op":"WinGame"}]}]},
 {"name":"Surge","kind":"Supporter","effects":[{"op":"Optional","who":"Opp","n":1,"else":1},{"op":"TakePrizes","n":1,"both":true},{"op":"Draw","n":4}]},
 {"name":"Memo","kind":"Item","effects":[{"op":"ByOpp","n":2},{"op":"HandToBottom"},{"op":"DrawX","per":1}]},
 {"name":"Delibird","kind":"Pokemon","hp":90,"type":"Water","attacks":[{"name":"Pleasing Present","cost":[],"damage":0,"effects":[
    {"op":"ByOpp","n":1},{"op":"Attach","from":"Hand","n":3,"filter":{"kind":"BasicEnergy"}},{"op":"Attach","from":"Hand","n":3,"filter":{"kind":"BasicEnergy"}}]}]},
 {"name":"Flute","kind":"Item","effects":[{"op":"Search","from":"OppTop","look":5,"n":5,"filter":{"kind":"Pokemon","stage":0},"dest":"Bench","rest":"Shuffle"}]},
 {"name":"Mime","kind":"Pokemon","hp":70,"type":"Psychic","attacks":[{"name":"Look-Alike Show","cost":[],"damage":0,"effects":[
    {"op":"Search","from":"OppHand","n":0},{"op":"UseTrainer","from":"OppHand","filter":{"kind":"Supporter"},"optional":true}]}]},
 {"name":"Boss","kind":"Supporter","effects":[{"op":"Gust"}]},
 {"name":"Helper","kind":"Supporter","effects":[{"op":"Draw","n":2}]},
 {"name":"Cresselia","kind":"Pokemon","hp":120,"type":"Psychic","attacks":[{"name":"Crescent Purge","cost":[],"damage":80,"effects":[{"op":"PrizeFaceUp","optional":true},{"op":"PerX","per":80}]}]},
 {"name":"Bother","kind":"Item","effects":[{"op":"PrizeHandSwap"}]},
 {"name":"Gumshoos","kind":"Pokemon","hp":120,"type":"Colorless","attacks":[],
    "ability":{"name":"Evidence Gathering","trigger":"Activated","effects":[{"op":"Require","cond":{"c":"HandHas","n":1,"filter":{}}},{"op":"Require","cond":{"c":"MyDeckGe","n":1}},{"op":"HandTopSwap"}]}},
 {"name":"Morpeko","kind":"Pokemon","hp":70,"type":"Lightning","attacks":[],
    "ability":{"name":"Snack Seek","trigger":"Activated","effects":[{"op":"Require","cond":{"c":"MyDeckGe","n":1}},{"op":"Search","n":1,"from":"Top","look":1,"dest":"Discard","rest":"Keep"}]}},
 {"name":"Milotic","kind":"Pokemon","hp":120,"type":"Water","attacks":[{"name":"Tap","cost":[],"damage":10}],
    "ability":{"name":"Mentally Calm","trigger":"Passive","effects":[{"op":"PassiveNoReturnToHand","side":"Opp"}]}},
 {"name":"Scoop","kind":"Item","effects":[{"op":"ToHand"}]},
 {"name":"Zone","kind":"Stadium","effects":[],"no_recover":true},
 {"name":"Recover","kind":"Item","effects":[{"op":"Search","n":1,"from":"Discard"}]},
 {"name":"Reveal","kind":"Item","effects":[{"op":"RevealOppHand"}]},
 {"name":"Snipe KO","kind":"Item","effects":[{"op":"KnockOut","where":"Each","side":"Both","filter":{"max_hp":40}}]},
 {"name":"Revavroom","kind":"Pokemon","hp":100,"type":"Metal","attacks":[{"name":"Shattering Speed","cost":[],"damage":250,"effects":[{"op":"DiscardFromPlay","who":"Self"}]}]}
]"#;

fn pool() -> Pool {
    Pool::from_json(SYN5_P4).unwrap()
}

fn id(pool: &Pool, s: &str) -> u16 {
    pool.id(s).unwrap_or_else(|| panic!("no card {s}"))
}

/// Turn-3 main phase for player 0, empty zones, no Pokémon in play; both decks hold 20 `Wall`s and
/// 6 `Wall` Prizes.
fn blank(pool: &Pool) -> Game {
    let filler = id(pool, "Wall");
    let d = vec![filler; 60];
    let mut g = Game::new(pool, &d, &d, 1);
    for q in 0..2 {
        let pl = &mut g.p[q];
        pl.hand.clear();
        pl.deck.clear();
        pl.prizes.clear();
        pl.discard.clear();
        pl.n = 0;
        for _ in 0..20 {
            pl.deck.push(filler);
        }
        for _ in 0..6 {
            pl.prizes.push(filler);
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

fn opp(s: usize) -> Action {
    Action::PickSlot(1 << 4 | s as u8)
}
fn own(s: usize) -> Action {
    Action::PickSlot(s as u8)
}

/// Player 0 has `mine` Active, player 1 `theirs`; both have a Benched `Wall` (no game end on a KO).
fn duel(pool: &Pool, mine: &str, theirs: &str) -> Game {
    let mut g = blank(pool);
    put(&mut g, 0, id(pool, mine));
    put(&mut g, 1, id(pool, theirs));
    g
}

fn play(pool: &Pool, g: &mut Game, q: usize, name: &str) {
    let c = id(pool, name);
    g.p[q].hand.push(c);
    let h = g.p[q].hand.position(c).unwrap() as u8;
    let a = legal(pool, g).into_iter().find(|a| matches!(a, Action::Trainer(x, _) if *x == h)).unwrap_or_else(|| panic!("{name} not playable: {:?}", legal(pool, g)));
    g.step(pool, a);
}

fn card_counts(g: &Game) -> (usize, usize) {
    (g.card_count(0), g.card_count(1))
}

// ------------------------------------------------------------------------ F33

#[test]
fn r5p4_hand_trim_discards_random_cards_until_5() {
    let pool = pool();
    let names = ["Wall2", "Weak", "Weak2", "Tera", "Big", "Snorunt", "Boss", "Helper"];
    let mut freq = [0u32; 8];
    let runs = 4000;
    for seed in 0..runs {
        let mut g = duel(&pool, "Furfrou", "Wall");
        put(&mut g, 1, id(&pool, "Wall"));
        for n in names {
            g.p[1].hand.push(id(&pool, n));
        }
        g.rng = Rng::new(seed);
        g.step(&pool, Action::Attack(0));
        // the opponent's turn: 5 kept + 1 drawn
        assert_eq!(g.p[1].hand.len(), 6);
        assert_eq!(g.p[1].discard.len(), 3);
        for (k, n) in names.iter().enumerate() {
            if g.p[1].discard.as_slice().contains(&id(&pool, n)) {
                freq[k] += 1;
            }
        }
    }
    // each card is discarded with probability 3/8
    let exp = runs as f64 * 3.0 / 8.0;
    let chi2: f64 = freq.iter().map(|&f| (f as f64 - exp).powi(2) / exp).sum();
    assert!(chi2 < 30.0, "not uniform: {freq:?} chi2 {chi2}");
    // fewer than 5 cards: nothing happens
    let mut g = duel(&pool, "Furfrou", "Wall");
    g.p[1].hand.push(id(&pool, "Boss"));
    g.step(&pool, Action::Attack(0));
    assert!(g.p[1].discard.is_empty());
}

#[test]
fn r5p4_astonish_shuffles_a_random_card_into_the_deck() {
    let pool = pool();
    let mut g = duel(&pool, "Snorunt", "Wall");
    g.track_info = true;
    let boss = id(&pool, "Boss");
    for _ in 0..4 {
        g.p[1].hand.push(id(&pool, "Weak"));
    }
    g.p[1].hand.push(boss);
    g.p[1].known_top = 3;
    let deck0 = g.p[1].deck.len();
    let mut moved_boss = 0;
    for seed in 0..200 {
        let mut h = g;
        h.rng = Rng::new(seed);
        h.step(&pool, Action::Attack(0));
        assert_eq!(h.p[1].deck.len(), deck0, "1 card in, 1 drawn");
        assert_eq!(h.p[1].hand.len(), 5, "4 kept + 1 drawn");
        assert_eq!(h.p[1].known_top, 0, "the deck was shuffled");
        // the revealed card counts as seen; Boss is picked 1 time in 5
        if h.p[1].seen(boss) >= 1 {
            moved_boss += 1;
        }
        assert_eq!(card_counts(&h), (g.card_count(0), g.card_count(1)));
    }
    assert!(moved_boss > 15 && moved_boss < 80, "{moved_boss}/200");
}

// ------------------------------------------------------------------------ F39

#[test]
fn r5p4_knock_out_a_chosen_benched_basic_is_an_effect_not_damage() {
    let pool = pool();
    let mut g = duel(&pool, "Exeggutor ex", "Wall2");
    put(&mut g, 1, id(&pool, "Weak")); // 1
    put(&mut g, 1, id(&pool, "Tera")); // 2: damage-only protection doesn't stop it
    let mist = put(&mut g, 1, id(&pool, "Weak2")); // 3: Mist Energy stops it
    attach(&pool, &mut g, 1, mist, id(&pool, "Mist Energy"));
    put(&mut g, 1, id(&pool, "Wall2")); // 4: not a Basic
    g.step(&pool, Action::Attack(0));
    assert_eq!(legal(&pool, &g), vec![opp(1), opp(2)]);
    let hand0 = g.p[0].hand.len();
    g.step(&pool, opp(2));
    assert_eq!(g.p[0].hand.len(), hand0 + 1, "1 Prize for the KO");
    assert_eq!(g.p[0].prizes.len(), 5);
    assert!(g.p[1].in_play().iter().all(|s| pool.card(s.top()).name != "Tera"));
    assert!(g.p[1].discard.as_slice().contains(&id(&pool, "Tera")));
}

#[test]
fn r5p4_bring_down_least_hp_tie_and_own_pokemon() {
    let pool = pool();
    let mut g = duel(&pool, "Inteleon", "Wall");
    g.p[0].slots[0].damage = 140; // 10 left, but "except for this Pokémon"
    put(&mut g, 0, id(&pool, "Weak"));
    put(&mut g, 1, id(&pool, "Weak2"));
    g.step(&pool, Action::Attack(0));
    assert_eq!(legal(&pool, &g), vec![own(1), opp(1)], "a tie: the attacker picks");
    g.step(&pool, own(1));
    // my own Pokémon was Knocked Out: the opponent takes the Prize
    assert_eq!(g.p[1].prizes.len(), 5);
    assert_eq!(g.p[0].prizes.len(), 6);
    assert_eq!(g.p[0].n, 1);
    // a single least-HP Pokémon: no decision
    let mut g = duel(&pool, "Inteleon", "Wall");
    put(&mut g, 1, id(&pool, "Weak2"));
    g.p[1].slots[1].damage = 10;
    put(&mut g, 1, id(&pool, "Weak"));
    g.step(&pool, Action::Attack(0));
    assert_eq!(g.p[0].prizes.len(), 5);
    assert_eq!(pool.card(g.p[1].slots[1].top()).name, "Weak");
}

#[test]
fn r5p4_fainting_spell_knocks_out_the_attacker() {
    let pool = pool();
    let mut g = duel(&pool, "Big", "Gengar ex");
    put(&mut g, 0, id(&pool, "Wall"));
    put(&mut g, 1, id(&pool, "Wall"));
    g.step(&pool, Action::Attack(0));
    // Gengar ex KO'd (2 Prizes for me), and its trigger KO'd my attacker (1 for the opponent)
    assert_eq!(g.p[0].prizes.len(), 4);
    assert_eq!(g.p[1].prizes.len(), 5);
    assert!(g.p[0].discard.as_slice().contains(&id(&pool, "Big")));
}

#[test]
fn r5p4_infinite_shadow_goes_to_hand_and_prizes_are_taken() {
    let pool = pool();
    let mut g = duel(&pool, "Big", "Gengar");
    put(&mut g, 1, id(&pool, "Wall"));
    attach(&pool, &mut g, 1, 0, id(&pool, "Fire Energy"));
    g.step(&pool, Action::Attack(0));
    assert_eq!(g.p[0].prizes.len(), 5);
    assert!(g.p[1].hand.as_slice().contains(&id(&pool, "Gengar")));
    assert!(g.p[1].discard.as_slice().contains(&id(&pool, "Fire Energy")));
    assert!(!g.p[1].discard.as_slice().contains(&id(&pool, "Gengar")));
}

#[test]
fn r5p4_discard_from_play_gives_no_prizes() {
    let pool = pool();
    let mut g = duel(&pool, "Revavroom", "Wall");
    put(&mut g, 0, id(&pool, "Wall"));
    g.step(&pool, Action::Attack(0));
    assert_eq!(g.p[1].slots[0].damage, 250);
    assert_eq!(g.p[1].prizes.len(), 6, "discarded, not Knocked Out");
    assert!(g.p[0].discard.as_slice().contains(&id(&pool, "Revavroom")));
    // the each-KO Item: every Pokémon with max HP 40 on both sides
    let mut g = duel(&pool, "Wall", "Wall");
    put(&mut g, 0, id(&pool, "Weak"));
    put(&mut g, 1, id(&pool, "Weak2"));
    put(&mut g, 1, id(&pool, "Weak"));
    play(&pool, &mut g, 0, "Snipe KO");
    assert_eq!((g.p[0].n, g.p[1].n), (1, 1));
    assert_eq!((g.p[0].prizes.len(), g.p[1].prizes.len()), (4, 5));
}

// ------------------------------------------------------------------------ F40

fn ko_prizes_taken(pool: &Pool, attacker: &str, defender: &str, bench_of_defender: &[&str]) -> usize {
    let mut g = duel(pool, attacker, defender);
    put(&mut g, 0, id(pool, "Wall"));
    for b in bench_of_defender {
        put(&mut g, 1, id(pool, b));
    }
    put(&mut g, 1, id(pool, "Wall"));
    g.step(pool, Action::Attack(0));
    6 - g.p[0].prizes.len()
}

#[test]
fn r5p4_shadowy_concealment_does_not_stack() {
    let pool = pool();
    let two = ["Mega Gengar ex", "Mega Gengar ex"];
    assert_eq!(ko_prizes_taken(&pool, "Big ex", "Dark ex", &two), 1, "2 - 1, once");
    assert_eq!(ko_prizes_taken(&pool, "Big", "Dark ex", &two), 2, "not by a Pokémon ex");
    assert_eq!(ko_prizes_taken(&pool, "Big ex", "Big ex", &two), 2, "not a Darkness Pokémon");
    assert_eq!(ko_prizes_taken(&pool, "Big ex", "Dark ex", &[]), 2);
}

#[test]
fn r5p4_fragile_husk_greedy_eater_and_oh_no_you_dont() {
    let pool = pool();
    assert_eq!(ko_prizes_taken(&pool, "Big ex", "Shedinja", &[]), 0);
    assert_eq!(ko_prizes_taken(&pool, "Big", "Shedinja", &[]), 1);
    assert_eq!(ko_prizes_taken(&pool, "Hydreigon ex", "Weak", &[]), 2, "a Basic, by itself");
    assert_eq!(ko_prizes_taken(&pool, "Hydreigon ex", "Wall2", &[]), 1, "not a Basic");
    assert_eq!(ko_prizes_taken(&pool, "Big", "Munkidori ex", &["Pecharunt ex"]), 1);
    assert_eq!(ko_prizes_taken(&pool, "Big", "Munkidori ex", &[]), 2, "no Pecharunt ex");
}

#[test]
fn r5p4_wonder_kiss_one_coin_per_ko() {
    let pool = pool();
    let mut seen = [0; 4];
    for seed in 0..200 {
        let mut g = duel(&pool, "Big", "Weak");
        put(&mut g, 0, id(&pool, "Togekiss"));
        put(&mut g, 0, id(&pool, "Togekiss"));
        put(&mut g, 1, id(&pool, "Wall"));
        g.rng = Rng::new(seed);
        g.step(&pool, Action::Attack(0));
        seen[6 - g.p[0].prizes.len()] += 1;
    }
    assert_eq!(seen[0] + seen[3], 0, "{seen:?}");
    assert!(seen[1] > 50 && seen[2] > 50, "{seen:?}");
}

#[test]
fn r5p4_onyx_takes_a_prize_and_the_last_one_wins() {
    let pool = pool();
    let mut g = duel(&pool, "Umbreon ex", "Wall");
    attach(&pool, &mut g, 0, 0, id(&pool, "Fire Energy"));
    let h = g.p[0].hand.len();
    g.step(&pool, Action::Attack(0));
    assert_eq!(g.p[0].prizes.len(), 5);
    assert_eq!(g.p[0].hand.len(), h + 1);
    assert_eq!(g.p[0].slots[0].n_energy, 0);
    let mut g = duel(&pool, "Umbreon ex", "Wall");
    while g.p[0].prizes.len() > 1 {
        g.p[0].prizes.pop();
    }
    g.step(&pool, Action::Attack(0));
    assert!(g.is_over());
    assert_eq!(g.winner, 0);
}

#[test]
fn r5p4_victory_symbol_needs_exactly_one_prize() {
    let pool = pool();
    let mut g = duel(&pool, "Sigilyph", "Wall");
    g.step(&pool, Action::Attack(0));
    assert!(!g.is_over());
    let mut g = duel(&pool, "Sigilyph", "Wall");
    while g.p[0].prizes.len() > 1 {
        g.p[0].prizes.pop();
    }
    g.step(&pool, Action::Attack(0));
    assert!(g.is_over());
    assert_eq!(g.winner, 0);
}

#[test]
fn r5p4_lt_surges_bargain_is_the_opponents_choice() {
    let pool = pool();
    // yes: each player takes a Prize, no draw
    let mut g = duel(&pool, "Wall", "Wall");
    play(&pool, &mut g, 0, "Surge");
    assert_eq!(g.phase, Phase::Choose(1), "the opponent answers");
    let h0 = g.p[0].hand.len();
    g.step(&pool, Action::PickOpt(1));
    assert_eq!((g.p[0].prizes.len(), g.p[1].prizes.len()), (5, 5));
    assert_eq!(g.p[0].hand.len(), h0 + 1);
    assert_eq!(g.phase, Phase::Main);
    // no: I draw 4
    let mut g = duel(&pool, "Wall", "Wall");
    play(&pool, &mut g, 0, "Surge");
    let h0 = g.p[0].hand.len();
    g.step(&pool, Action::PickOpt(0));
    assert_eq!((g.p[0].prizes.len(), g.p[1].prizes.len()), (6, 6));
    assert_eq!(g.p[0].hand.len(), h0 + 4);
    // both take their last Prize: a draw
    let mut g = duel(&pool, "Wall", "Wall");
    for q in 0..2 {
        while g.p[q].prizes.len() > 1 {
            g.p[q].prizes.pop();
        }
    }
    play(&pool, &mut g, 0, "Surge");
    g.step(&pool, Action::PickOpt(1));
    assert!(g.is_over());
    assert_eq!(g.winner, DRAW);
}

// ------------------------------------------------------------------------ F46

#[test]
fn r5p4_meddling_memo_the_opponent_redraws_their_hand() {
    let pool = pool();
    let mut g = duel(&pool, "Wall", "Wall");
    let old: Vec<u16> = ["Boss", "Helper", "Weak", "Weak2", "Tera", "Big"].iter().map(|n| id(&pool, n)).collect();
    for &c in &old {
        g.p[1].hand.push(c);
    }
    let fire = id(&pool, "Fire Energy");
    for _ in 0..6 {
        g.p[1].deck.push(fire);
    }
    play(&pool, &mut g, 0, "Memo");
    assert_eq!(g.p[1].hand.len(), 6);
    assert!(g.p[1].hand.as_slice().iter().all(|&c| c == fire), "6 new cards from the top");
    let mut bottom = g.p[1].deck.as_slice()[..6].to_vec();
    let mut want = old.clone();
    bottom.sort();
    want.sort();
    assert_eq!(bottom, want, "the old hand is at the bottom");
    assert_eq!(g.p[0].hand.len(), 0, "my hand is untouched");
}

#[test]
fn r5p4_pleasing_present_the_opponent_attaches_first() {
    let pool = pool();
    let mut g = duel(&pool, "Delibird", "Wall");
    let fire = id(&pool, "Fire Energy");
    g.p[0].hand.push(fire);
    g.p[1].hand.push(fire);
    g.step(&pool, Action::Attack(0));
    assert_eq!(g.phase, Phase::Choose(1), "the opponent decides first");
    g.step(&pool, Action::Pick(fire));
    if g.phase == Phase::Choose(1) {
        g.step(&pool, own(0));
    }
    assert_eq!(g.p[1].slots[0].n_energy, 1);
    assert_eq!(g.phase, Phase::Choose(0), "then me");
    g.step(&pool, Action::Pick(fire));
    if g.phase == Phase::Choose(0) {
        g.step(&pool, own(0));
    }
    assert_eq!(g.p[0].slots[0].n_energy, 1);
}

#[test]
fn r5p4_accompanying_flute_benches_onto_their_side_and_keeps_the_window() {
    let pool = pool();
    let mut g = duel(&pool, "Wall", "Wall");
    let top = ["Weak", "Fire Energy", "Weak2", "Boss", "Tera"];
    for n in top {
        g.p[1].deck.push(id(&pool, n));
    }
    play(&pool, &mut g, 0, "Flute");
    assert_eq!(g.phase, Phase::Choose(0), "I pick");
    let mut l = legal(&pool, &g);
    l.sort_by_key(|a| format!("{a:?}"));
    assert_eq!(l.len(), 4, "3 Basics + stop: {l:?}");
    // F56 (2): the window stays in every determinization of my decision
    let d = g.p[1].deck.len();
    let window: Vec<u16> = g.p[1].deck.as_slice()[d - 5..].to_vec();
    for seed in 0..100 {
        let dz = g.determinize(0, seed);
        assert_eq!(&dz.p[1].deck.as_slice()[d - 5..], &window[..]);
        assert_eq!((dz.card_count(0), dz.card_count(1)), card_counts(&g));
    }
    g.step(&pool, Action::Pick(id(&pool, "Weak")));
    g.step(&pool, Action::Pick(id(&pool, "Tera")));
    g.step(&pool, Action::StopPick);
    assert_eq!(g.p[1].n, 3, "onto their Bench");
    assert_eq!(g.p[0].n, 1);
    assert_eq!(g.p[1].deck.len(), d - 2);
}

#[test]
fn r5p4_look_alike_show_uses_their_boss() {
    let pool = pool();
    let mut g = duel(&pool, "Mime", "Wall");
    put(&mut g, 1, id(&pool, "Weak"));
    let w2 = put(&mut g, 1, id(&pool, "Weak2"));
    let boss = id(&pool, "Boss");
    g.p[1].hand.push(boss);
    g.p[1].hand.push(id(&pool, "Weak"));
    g.track_info = true;
    g.step(&pool, Action::Attack(0));
    // options: Boss, decline
    assert_eq!(legal(&pool, &g), vec![Action::PickOpt(0), Action::PickOpt(1)]);
    g.step(&pool, Action::PickOpt(0));
    // two Benched Pokémon: I pick
    assert_eq!(legal(&pool, &g), vec![opp(1), opp(2)]);
    g.step(&pool, opp(w2));
    assert_eq!(pool.card(g.p[1].slots[0].top()).name, "Weak2");
    assert!(g.p[1].hand.as_slice().contains(&boss), "the Supporter stays in their hand");
    assert!(!g.p[0].supporter, "using the effect is not playing a Supporter");
    // decline
    let mut g = duel(&pool, "Mime", "Wall");
    put(&mut g, 1, id(&pool, "Weak2"));
    g.p[1].hand.push(boss);
    g.step(&pool, Action::Attack(0));
    g.step(&pool, Action::PickOpt(1));
    assert_eq!(pool.card(g.p[1].slots[0].top()).name, "Wall");
    // no Supporter: nothing to decide
    let mut g = duel(&pool, "Mime", "Wall");
    g.p[1].hand.push(id(&pool, "Weak"));
    g.step(&pool, Action::Attack(0));
    assert_eq!(g.cur, 1);
}

// ------------------------------------------------------------------------ F49

#[test]
fn r5p4_crescent_purge_face_up_prize() {
    let pool = pool();
    let mut g = duel(&pool, "Cresselia", "Wall");
    let ids: Vec<u16> = ["Weak", "Weak2", "Tera", "Big", "Boss", "Helper"].iter().map(|n| id(&pool, n)).collect();
    for (k, &c) in ids.iter().enumerate() {
        g.p[0].prizes.c[k] = c;
    }
    g.step(&pool, Action::Attack(0));
    assert_eq!(g.phase, Phase::Choose(0));
    g.step(&pool, Action::PickOpt(1));
    assert_eq!(g.p[1].slots[0].damage, 160);
    let up = g.p[0].prize_up;
    assert_eq!(up.count_ones(), 1);
    let k = up.trailing_zeros() as usize;
    let c = g.p[0].prizes.c[k];
    // a face-up Prize is never re-dealt (both observers)
    for seed in 0..200 {
        for obs in 0..2 {
            let dz = g.determinize(obs, seed);
            assert_eq!(dz.p[0].prizes.c[k], c);
        }
    }
    // declined: no bonus, nothing face up
    let mut g = duel(&pool, "Cresselia", "Wall");
    g.step(&pool, Action::Attack(0));
    g.step(&pool, Action::PickOpt(0));
    assert_eq!(g.p[1].slots[0].damage, 80);
    assert_eq!(g.p[0].prize_up, 0);
    // all face up: no choice, +0
    let mut g = duel(&pool, "Cresselia", "Wall");
    g.p[0].prize_up = 0x3f;
    g.step(&pool, Action::Attack(0));
    assert_eq!(g.p[1].slots[0].damage, 80);
}

#[test]
fn r5p4_bother_bot_switches_a_face_up_prize_with_a_hand_card() {
    let pool = pool();
    let mut g = duel(&pool, "Wall", "Wall");
    g.track_info = true;
    let ids: Vec<u16> = ["Weak", "Weak2", "Tera", "Big", "Boss", "Helper"].iter().map(|n| id(&pool, n)).collect();
    for (k, &c) in ids.iter().enumerate() {
        g.p[1].prizes.c[k] = c;
    }
    let fire = id(&pool, "Fire Energy");
    g.p[1].hand.push(fire);
    play(&pool, &mut g, 0, "Bother");
    assert_eq!(g.phase, Phase::Choose(0));
    let k = g.p[1].prize_up.trailing_zeros() as usize;
    let pz = g.p[1].prizes.c[k];
    g.step(&pool, Action::PickOpt(1));
    assert_eq!(g.p[1].prizes.c[k], fire);
    assert_eq!(g.p[1].hand.as_slice(), &[pz]);
    assert!(g.p[1].known_hand.as_slice().contains(&pz), "the switched-in card is known");
    assert_ne!(g.p[1].prize_up & (1 << k), 0, "stays face up");
    // an empty hand: only the Prize turns face up
    let mut g = duel(&pool, "Wall", "Wall");
    play(&pool, &mut g, 0, "Bother");
    assert_eq!(g.phase, Phase::Main);
    assert_eq!(g.p[1].prize_up.count_ones(), 1);
}

#[test]
fn r5p4_evidence_gathering_switches_hand_and_top() {
    let pool = pool();
    let mut g = duel(&pool, "Gumshoos", "Wall");
    let (boss, fire) = (id(&pool, "Boss"), id(&pool, "Fire Energy"));
    g.p[0].hand.push(boss);
    g.p[0].hand.push(id(&pool, "Weak"));
    g.p[0].deck.push(fire);
    g.step(&pool, Action::Ability(0));
    assert_eq!(g.phase, Phase::Choose(0));
    assert!(!legal(&pool, &g).contains(&Action::StopPick), "must switch a card");
    g.step(&pool, Action::Pick(boss));
    assert_eq!(g.p[0].hand.len(), 2);
    assert!(g.p[0].hand.as_slice().contains(&fire));
    assert_eq!(*g.p[0].deck.as_slice().last().unwrap(), boss);
    assert!(g.p[0].known_top >= 1);
}

#[test]
fn r5p4_snack_seek_keeps_the_card_on_top() {
    let pool = pool();
    let mut g = duel(&pool, "Morpeko", "Wall");
    let fire = id(&pool, "Fire Energy");
    g.p[0].deck.push(fire);
    let d = g.p[0].deck.len();
    g.step(&pool, Action::Ability(0));
    g.step(&pool, Action::StopPick);
    assert_eq!(g.p[0].deck.len(), d);
    assert_eq!(*g.p[0].deck.as_slice().last().unwrap(), fire, "stays on top");
    assert!(g.p[0].known_top >= 1);
    for seed in 0..50 {
        assert_eq!(*g.determinize(0, seed).p[0].deck.as_slice().last().unwrap(), fire);
    }
    let mut g = duel(&pool, "Morpeko", "Wall");
    g.p[0].deck.push(fire);
    g.step(&pool, Action::Ability(0));
    g.step(&pool, Action::Pick(fire));
    assert_eq!(g.p[0].discard.as_slice(), &[fire]);
}

#[test]
fn r5p4_mentally_calm_and_no_recover() {
    let pool = pool();
    let mut g = duel(&pool, "Wall", "Milotic");
    put(&mut g, 0, id(&pool, "Weak"));
    play(&pool, &mut g, 0, "Scoop");
    assert_eq!(g.p[0].n, 2, "can't be put into the hand");
    let mut g = duel(&pool, "Wall", "Wall");
    put(&mut g, 0, id(&pool, "Weak"));
    play(&pool, &mut g, 0, "Scoop");
    assert_eq!(g.p[0].n, 1);
    // GAP-B: Neutralization Zone-style "can't be put into your hand or deck from the discard pile"
    let mut g = duel(&pool, "Wall", "Wall");
    let (zone, fire) = (id(&pool, "Zone"), id(&pool, "Fire Energy"));
    g.p[0].discard.push(zone);
    g.p[0].discard.push(fire);
    play(&pool, &mut g, 0, "Recover");
    let l = legal(&pool, &g);
    assert!(l.contains(&Action::Pick(fire)) && !l.contains(&Action::Pick(zone)), "{l:?}");
    g.step(&pool, Action::Pick(fire));
    assert!(g.p[0].hand.as_slice().contains(&fire));
    assert!(g.p[0].discard.as_slice().contains(&zone));
}

// ------------------------------------------------------------------------ F56

#[test]
fn r5p4_determinize_keeps_known_hand_cards() {
    let pool = pool();
    let mut g = duel(&pool, "Wall", "Wall");
    g.track_info = true;
    let known: Vec<u16> = ["Boss", "Helper", "Tera"].iter().map(|n| id(&pool, n)).collect();
    for &c in &known {
        g.p[1].hand.push(c);
    }
    play(&pool, &mut g, 0, "Reveal");
    let mut k = g.p[1].known_hand.as_slice().to_vec();
    k.sort();
    let mut want = known.clone();
    want.sort();
    assert_eq!(k, want);
    // more unknown cards join the hand
    for _ in 0..3 {
        g.p[1].hand.push(id(&pool, "Weak"));
    }
    let mut unknown_moved = 0;
    for seed in 0..300 {
        let dz = g.determinize(0, seed);
        for &c in &known {
            assert!(dz.p[1].hand.as_slice().contains(&c), "known {c} kept (seed {seed})");
        }
        assert_eq!(card_counts(&dz), card_counts(&g));
        if dz.p[1].hand.as_slice().iter().filter(|&&c| c == id(&pool, "Weak")).count() < 3 {
            unknown_moved += 1;
        }
    }
    assert!(unknown_moved > 200, "the unknown hand cards are re-dealt: {unknown_moved}");
}

/// Random play over the P4 pool with tracking on: card counts, known hand cards, face-up Prizes and the
/// looked-at window of the opponent's deck stay fixed in `determinize` / `determinize_with`; no single-option
/// decision is surfaced; the incremental `update_info` (F57b) matches the full rescan.
#[test]
fn r5p4_choice_fuzz_and_leaks() {
    use ptcg::oppmodel::DeckModel;
    let pool = pool();
    let mut rng = Rng::new(2024);
    let mut list = ActList::new();
    let decks: Vec<Vec<u16>> = (0..6).map(|_| deck::random_deck(&pool, &mut rng)).collect();
    let model = DeckModel::from_lists(&pool, decks.iter().enumerate().map(|(i, d)| (format!("t/{:02}_P4{}", i + 1, i % 2), d.clone())).collect(), &[]);
    for gi in 0..600u64 {
        let d0 = deck::random_deck(&pool, &mut rng);
        let d1 = deck::random_deck(&pool, &mut rng);
        let mut g = Game::new(&pool, &d0, &d1, gi);
        g.track_info = true;
        g.update_info();
        let mut steps = 0;
        while !g.is_over() {
            g.legal(&pool, &mut list);
            assert!(list.n > 0, "no legal moves in {:?} {:?}", g.phase, g.choice.kind);
            if let Phase::Choose(_) = g.phase {
                assert!(list.n > 1, "single-option decision surfaced: {:?}", g.choice);
            }
            if g.turn > 0 && steps % 3 == 0 {
                let obs = g.actor();
                let o = 1 - obs;
                let dz = g.determinize(obs, steps);
                assert_eq!(card_counts(&dz), card_counts(&g), "game {gi} step {steps}");
                for &c in g.p[o].known_hand.as_slice() {
                    assert!(dz.p[o].hand.as_slice().contains(&c), "known hand card kept");
                }
                for q in 0..2 {
                    for k in 0..g.p[q].prizes.len() {
                        if g.p[q].prize_up & (1 << k) != 0 {
                            assert_eq!(dz.p[q].prizes.c[k], g.p[q].prizes.c[k], "face-up Prize kept");
                        }
                    }
                }
                let fx = g.fixed_hidden(obs, o);
                let post = model.posterior(&g, o);
                let dw = g.determinize_with(&pool, obs, steps, &post, &model);
                assert_eq!(card_counts(&dw), card_counts(&g));
                for (i, &c) in g.p[o].deck.as_slice().iter().enumerate() {
                    if fx.deck & (1 << i) != 0 {
                        assert_eq!(dz.p[o].deck.c[i], c, "window kept (determinize)");
                        assert_eq!(dw.p[o].deck.c[i], c, "window kept (determinize_with)");
                    }
                }
                for k in 0..g.p[o].prizes.len() {
                    if g.p[o].prize_up & (1 << k) != 0 {
                        assert_eq!(dw.p[o].prizes.c[k], g.p[o].prizes.c[k]);
                    }
                }
            }
            let a = list.a[rng.below(list.n as u32) as usize];
            g.step(&pool, a);
            for q in 0..2 {
                assert_eq!(g.card_count(q), 60, "game {gi} step {steps} after {a:?}");
            }
            // F57b: the pre-R5 full rescan finds nothing the incremental update missed (cards revealed in the
            // middle of the step, F33 `reveal`, are already in `seen`)
            let mut full = g;
            reference_update_info(&mut full);
            for q in 0..2 {
                assert_eq!(full.p[q].known_hand.as_slice(), g.p[q].known_hand.as_slice(), "known_hand (game {gi} step {steps})");
                assert_eq!(&full.p[q].seen_c[..full.p[q].n_seen as usize], &g.p[q].seen_c[..g.p[q].n_seen as usize], "seen ids (game {gi} step {steps})");
                assert_eq!(&full.p[q].seen_n[..full.p[q].n_seen as usize], &g.p[q].seen_n[..g.p[q].n_seen as usize], "seen counts (game {gi} step {steps})");
            }
            steps += 1;
            assert!(steps < 20000);
        }
    }
}

/// The pre-R5 `update_info` (quadratic rescan), for the F57b check.
fn reference_update_info(full: &mut Game) {
    for q in 0..2 {
        {
            let pl = &mut full.p[q];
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
        let mut ids = [u16::MAX; 96];
        let mut cnt = [0u8; 96];
        let mut m = 0usize;
        let mut add = |c: u16| {
            if let Some(i) = ids[..m].iter().position(|&x| x == c) {
                cnt[i] += 1;
            } else if m < ids.len() {
                ids[m] = c;
                cnt[m] = 1;
                m += 1;
            }
        };
        full.public_cards(q, false, &mut add);
        for &c in full.p[q].known_hand.as_slice() {
            add(c);
        }
        let pl = &mut full.p[q];
        for i in 0..m {
            let c = ids[i];
            match pl.seen_c[..pl.n_seen as usize].iter().position(|&x| x == c) {
                Some(j) => pl.seen_n[j] = pl.seen_n[j].max(cnt[i]),
                None => {
                    if (pl.n_seen as usize) < MAX_SEEN {
                        pl.seen_c[pl.n_seen as usize] = c;
                        pl.seen_n[pl.n_seen as usize] = cnt[i];
                        pl.n_seen += 1;
                    }
                }
            }
        }
    }
}

// ------------------------------------------------------------------ real pool

/// The Pokémon re-encoded by P4 (exact now).
const REENCODED: [&str; 48] = [
    "sv6pt5-37", "sv8pt5-60", "me2pt5-125", "mep-73", "me2-56", "me3-67", "me1-110", "sv6-138", "me2pt5-161", "sv8pt5-64", "me2pt5-135", "me3-50", "me55-90", "dlr-60", "sv8-133", "me2pt5-139",
    "rsv10pt5-67", "sv10-31", "sv6-72", "sv6pt5-15", "sv9-64", "me2pt5-82", "sv8pt5-34", "sv10-85", "sv5-63", "sv6pt5-21", "me1-61", "sv8-84", "sv6-51", "sv6-50", "mep-2", "me1-41", "zsv10pt5-71",
    "me2-78", "dlr-68", "rsv10pt5-56", "me2pt5-134", "sv7-83", "sv9-84", "me3-14", "sv5-22", "rsv10pt5-16", "me55-26", "sv6-66", "sv6pt5-16", "sv5-43", "me2pt5-78", "me2pt5-91",
];
const REENCODED_TRAINERS: [&str; 5] = ["Lt. Surge's Bargain", "Meddling Memo", "Accompanying Flute", "Team Rocket's Bother-Bot", "Legendary Summit"];

/// Random decks of the real pool with the P4 cards mixed in: random play keeps every invariant, and
/// `determinize` / `determinize_with` keep 60 cards per player.
#[test]
fn r5p4_real_pool_fuzz_with_the_new_cards() {
    use ptcg::oppmodel::DeckModel;
    let Ok(pool) = Pool::load("data/real_cards.json") else { return };
    let new: Vec<u16> = REENCODED.iter().chain(REENCODED_TRAINERS.iter()).filter_map(|k| pool.id(k)).collect();
    assert!(new.len() > 40, "{} of the P4 cards are in the pool", new.len());
    let mut rng = Rng::new(45);
    let mut list = ActList::new();
    let deck_of = |rng: &mut Rng| -> Vec<u16> {
        let mut d = deck::random_deck(&pool, rng);
        // replace up to 16 non-Basic cards by 4 copies of 4 P4 cards
        let mut k = 0;
        for _ in 0..4 {
            let c = new[rng.below(new.len() as u32) as usize];
            let mut put = 0;
            for x in d.iter_mut() {
                if put == 4 || k >= 16 {
                    break;
                }
                if !pool.is_basic(*x) && !pool.card(*x).basic_energy {
                    *x = c;
                    put += 1;
                    k += 1;
                }
            }
        }
        d
    };
    let decks: Vec<Vec<u16>> = (0..6).map(|_| deck_of(&mut rng)).collect();
    let model = DeckModel::from_lists(&pool, decks.iter().enumerate().map(|(i, d)| (format!("t/{:02}_R{}", i + 1, i % 2), d.clone())).collect(), &[]);
    for gi in 0..150u64 {
        let d0 = deck_of(&mut rng);
        let d1 = deck_of(&mut rng);
        let mut g = Game::new(&pool, &d0, &d1, gi);
        g.track_info = gi % 2 == 0;
        let mut steps = 0;
        while !g.is_over() && steps < 3000 {
            g.legal(&pool, &mut list);
            assert!(list.n > 0, "no legal moves in {:?} {:?}", g.phase, g.choice.kind);
            if let Phase::Choose(_) = g.phase {
                assert!(list.n > 1, "single-option decision surfaced: {:?}", g.choice);
            }
            let a = list.a[rng.below(list.n as u32) as usize];
            g.step(&pool, a);
            assert_eq!(card_counts(&g), (60, 60), "game {gi} step {steps} after {a:?}");
            if steps % 7 == 0 && g.turn > 0 && !g.is_over() {
                let obs = g.actor();
                assert_eq!(card_counts(&g.determinize(obs, steps)), (60, 60));
                if g.track_info {
                    let post = model.posterior(&g, 1 - obs);
                    assert_eq!(card_counts(&g.determinize_with(&pool, obs, steps, &post, &model)), (60, 60));
                }
            }
            steps += 1;
        }
    }
}

#[test]
fn r5p4_real_cards_are_exact() {
    let Ok(text) = std::fs::read_to_string("data/coverage.json") else { return };
    let cov: serde_json::Value = serde_json::from_str(&text).unwrap();
    let st = &cov["status"];
    for k in REENCODED.iter().chain(REENCODED_TRAINERS.iter()) {
        if let Some(s) = st.get(k) {
            assert_eq!(s.as_str(), Some("exact"), "{k}");
        }
    }
    let Ok(pool) = Pool::load("data/real_cards.json") else { return };
    for name in REENCODED_TRAINERS {
        if let Some(c) = pool.id(name) {
            assert!(!pool.card(c).effects.is_empty(), "{name} is encoded");
        }
    }
}

/// F57b acceptance (timing, run with `--ignored --nocapture`): random play with `track_info` on vs off.
#[test]
#[ignore]
fn r5p4_track_info_cost() {
    let pool = Pool::load("data/cards.json").unwrap();
    let mut rng = Rng::new(7);
    let decks: Vec<_> = (0..32).map(|_| deck::random_deck(&pool, &mut rng)).collect();
    let mut list = ActList::new();
    for round in 0..3 {
        for track in [false, true] {
            let t0 = std::time::Instant::now();
            let mut steps = 0u64;
            for k in 0..4000u64 {
                let mut g = Game::new(&pool, &decks[(k % 32) as usize], &decks[((k * 7 + 3) % 32) as usize], k);
                g.track_info = track;
                let mut r = Rng::new(k);
                while !g.is_over() {
                    g.legal(&pool, &mut list);
                    if list.n == 0 {
                        break;
                    }
                    g.step(&pool, list.a[r.below(list.n as u32) as usize]);
                    steps += 1;
                }
            }
            println!("round {round} track_info {track}: {:.0} steps/s", steps as f64 / t0.elapsed().as_secs_f64());
        }
    }
}
