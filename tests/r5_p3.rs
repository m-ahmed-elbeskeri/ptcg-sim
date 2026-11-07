//! Round 5 P3 (data/effects/todo/FEATURES_R5.md §3): turn structure, delayed effects, locks, the event
//! trigger queue, retreat modifiers, first-turn / setup / Tool attacks (F42, F43, F44, F47). Pool `SYN5_P3`.

use ptcg::cards::*;
use ptcg::rng::Rng;
use ptcg::state::*;

const SYN5_P3: &str = r#"[
 {"name":"Fire Energy","kind":"Energy","basic":true,"provides":["Fire"]},
 {"name":"Metal Energy","kind":"Energy","basic":true,"provides":["Metal"]},
 {"name":"Magnetic","kind":"Energy","provides":["Metal"],"holder":{"type":"Metal"},"effects":[{"op":"ToolRetreat","set":0}]},
 {"name":"Mon","kind":"Pokemon","hp":100,"type":"Fire","retreat":2,"attacks":[{"name":"Hit","cost":[],"damage":30}]},
 {"name":"Steel","kind":"Pokemon","hp":100,"type":"Metal","retreat":2,"attacks":[{"name":"Hit","cost":[],"damage":30}]},
 {"name":"Evo","kind":"Pokemon","stage":1,"from":"Mon","hp":120,"type":"Fire","retreat":2,"attacks":[{"name":"Hit","cost":[],"damage":30}]},
 {"name":"Cinder","kind":"Pokemon","stage":2,"from":"Evo","hp":160,"type":"Fire","retreat":0,"attacks":[{"name":"Flare","cost":[],"damage":50}],
    "ability":{"name":"Explosiveness","trigger":"Passive","effects":[{"op":"SetupActiveAnyStage"}]}},
 {"name":"Char","kind":"Pokemon","hp":70,"type":"Fire","retreat":1,"attacks":[{"name":"Coal","cost":[],"damage":20}],
    "ability":{"name":"Agile","trigger":"Passive","effects":[{"op":"RequireNot","cond":{"c":"SelfEnergyGe","n":1}},{"op":"PassiveRetreat","set":0,"self_only":true}]}},
 {"name":"Toed","kind":"Pokemon","hp":130,"type":"Grass","retreat":2,"attacks":[],
    "ability":{"name":"Secret Forest Path","trigger":"Passive","effects":[{"op":"PassiveRetreat","delta":-2,"where":"Active","bench_only":true}]}},
 {"name":"Net","kind":"Pokemon","hp":90,"type":"Grass","retreat":1,"attacks":[],
    "ability":{"name":"Big Net","trigger":"Passive","effects":[{"op":"PassiveRetreat","delta":1,"side":"Opp","where":"Active","filter":{"evolution":true}}]}},
 {"name":"Goo","kind":"Pokemon","hp":160,"type":"Dragon","retreat":3,"attacks":[],
    "ability":{"name":"Slimy Sliding","trigger":"Passive","effects":[{"op":"PassiveRetreatCoin"}]}},
 {"name":"Board","kind":"Tool","effects":[{"op":"ToolRetreat","n":1},{"op":"ToolRetreat","set":0,"cond":{"c":"SelfHpLeftLe","n":30}}]},
 {"name":"Screamer","kind":"Pokemon","hp":190,"type":"Psychic","retreat":1,"attacks":[{"name":"Scream","cost":[],"damage":0,"effects":[{"op":"OppSupporterLock"}]}]},
 {"name":"Helper","kind":"Supporter","effects":[{"op":"Draw","n":2}]},
 {"name":"Sloth","kind":"Pokemon","hp":60,"type":"Colorless","retreat":2,"attacks":[{"name":"Take It Easy","cost":[],"damage":0,"effects":[{"op":"HealSelf","amount":60},{"op":"SelfNoRetreatNext"}]}]},
 {"name":"Elec","kind":"Pokemon","hp":150,"type":"Lightning","retreat":3,"attacks":[{"name":"Unleash","cost":[],"damage":10,"effects":[{"op":"AttackLockNext","side":"Me"}]}]},
 {"name":"Fangs","kind":"Pokemon","hp":150,"type":"Water","retreat":3,"attacks":[{"name":"Frigid","cost":[],"damage":10,"effects":[{"op":"AttackLockNext","side":"Opp","filter":{"stage":0}}]}]},
 {"name":"Gouge","kind":"Pokemon","hp":230,"type":"Fire","retreat":2,"attacks":[{"name":"Heat","cost":[],"damage":10},{"name":"Blitz","cost":[],"damage":20,"effects":[{"op":"LockThisAttackNext","until_leaves_active":true}]}]},
 {"name":"Yvel","kind":"Pokemon","hp":120,"type":"Darkness","retreat":1,"attacks":[],
    "ability":{"name":"Life-Locked","trigger":"Passive","effects":[{"op":"PassiveNoHeal","where":"OppActive"}]}},
 {"name":"Potion","kind":"Item","effects":[{"op":"HealAll","amount":30}]},
 {"name":"Chill","kind":"Pokemon","hp":150,"type":"Water","retreat":1,"attacks":[{"name":"Freezing Chill","cost":[],"damage":10,"effects":[{"op":"DefenderLock","attack":true}]}]},
 {"name":"Sand","kind":"Pokemon","hp":150,"type":"Psychic","retreat":1,"attacks":[{"name":"Sand Attack","cost":[],"damage":10,"effects":[{"op":"DefenderLock","smokescreen":true}]}]},
 {"name":"Shards","kind":"Pokemon","hp":150,"type":"Fighting","retreat":1,"attacks":[{"name":"Corrosive Shards","cost":[],"damage":10,"effects":[{"op":"DefenderLock","attach_from_hand":true}]}]},
 {"name":"Hypno","kind":"Pokemon","hp":150,"type":"Psychic","retreat":1,"attacks":[{"name":"Daydream","cost":[],"damage":10,"effects":[{"op":"DefenderLock","end_turn_on_attach":true}]}]},
 {"name":"Pinsir","kind":"Pokemon","hp":110,"type":"Grass","retreat":2,"attacks":[{"name":"Slow Crunch","cost":[],"damage":0,"effects":[{"op":"Delayed","when":"EndOfOppTurn","n":1},{"op":"KnockOut"}]}]},
 {"name":"Glace","kind":"Pokemon","hp":120,"type":"Water","retreat":1,"attacks":[{"name":"Permeating Chill","cost":[],"damage":0,"effects":[{"op":"Delayed","when":"EndOfOppTurn","n":1},{"op":"PlaceCounters","n":9,"where":"Active"}]}]},
 {"name":"Gengar","kind":"Pokemon","hp":310,"type":"Darkness","retreat":2,"attacks":[],
    "ability":{"name":"Gnawing Curse","trigger":"OppAttachFromHand","effects":[{"op":"EventCounters","n":2}]}},
 {"name":"Mis","kind":"Pokemon","hp":260,"type":"Psychic","retreat":1,"attacks":[],
    "ability":{"name":"Swirling Prose","trigger":"OppActiveToBench","active_only":true,"effects":[{"op":"EventStatus","status":"Confused"}]}},
 {"name":"Holes","kind":"Pokemon","hp":100,"type":"Fighting","retreat":1,"attacks":[],
    "ability":{"name":"Holes","trigger":"OppActiveToBench","effects":[{"op":"EventCounters","n":2}]}},
 {"name":"Mag","kind":"Pokemon","hp":90,"type":"Metal","retreat":1,"attacks":[],
    "ability":{"name":"Auto Heal","trigger":"OwnAttachFromHand","active_only":true,"effects":[{"op":"EventHeal","amount":90}]}},
 {"name":"Pachi","kind":"Pokemon","hp":70,"type":"Lightning","retreat":1,"attacks":[{"name":"Electrified Incisors","cost":[],"damage":10,"effects":[{"op":"DefenderTrap","counters":8}]}]},
 {"name":"Melo","kind":"Pokemon","hp":200,"type":"Psychic","retreat":1,"attacks":[{"name":"Voice","cost":[],"damage":30}],
    "ability":{"name":"Debut Performance","trigger":"Passive","effects":[{"op":"PassiveFirstTurnAttack"}]}},
 {"name":"Memory","kind":"Tool","user":{"name":"Mon"},"effects":[],"attacks":[{"name":"Geo","cost":[],"damage":350}]},
 {"name":"Valley","kind":"Stadium","effects":[{"op":"KeepConfusion"}]},
 {"name":"Tower","kind":"Stadium","effects":[]},
 {"name":"Ange","kind":"Stadium","stadium_after":"Tower","effects":[{"op":"Require","cond":{"c":"StadiumIs","filter":{"name":"Tower"}}}]},
 {"name":"Amarys","kind":"Supporter","effects":[{"op":"Draw","n":4},{"op":"Delayed","when":"EndOfThisTurn","n":1,"on":"Player"},{"op":"Draw","n":1}]}
]"#;

fn pool() -> Pool {
    Pool::from_json(SYN5_P3).unwrap()
}

fn id(pool: &Pool, s: &str) -> u16 {
    pool.id(s).unwrap_or_else(|| panic!("no card {s}"))
}

/// Turn-3 main phase for player 0 (who went first), both decks 20 Fire Energy, 6 Prizes, nothing in play.
fn blank(pool: &Pool) -> Game {
    let e = id(pool, "Fire Energy");
    let d = vec![e; 60];
    let mut g = Game::new(pool, &d, &d, 1);
    for q in 0..2 {
        let pl = &mut g.p[q];
        pl.hand.clear();
        pl.deck.clear();
        pl.prizes.clear();
        pl.discard.clear();
        pl.n = 0;
        for _ in 0..20 {
            pl.deck.push(e);
        }
        for _ in 0..6 {
            pl.prizes.push(e);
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

fn rc(pool: &Pool, g: &Game, q: usize, s: usize) -> u8 {
    g.retreat_cost_of(pool, q, &g.p[q].slots[s])
}

fn attacks(pool: &Pool, g: &Game) -> Vec<u8> {
    legal(pool, g).into_iter().filter_map(|a| if let Action::Attack(i) = a { Some(i) } else { None }).collect()
}

fn can_retreat(pool: &Pool, g: &Game) -> bool {
    legal(pool, g).iter().any(|a| matches!(a, Action::Retreat(_)))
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

/// Step and answer the decisions; promotions pick the first Benched Pokémon.
fn go(pool: &Pool, g: &mut Game, a: Action) {
    g.step(pool, a);
    drain(pool, g);
    while let Phase::Promote(_) = g.phase {
        g.step(pool, Action::Promote(0));
        drain(pool, g);
    }
}

// ------------------------------------------------------------------- F44 retreat modifiers

#[test]
fn r5p3_self_no_retreat_cost_without_energy() {
    let pool = pool();
    let mut g = blank(&pool);
    let ch = id(&pool, "Char");
    put(&mut g, 0, ch);
    put(&mut g, 0, id(&pool, "Mon"));
    put(&mut g, 1, id(&pool, "Mon"));
    assert_eq!(rc(&pool, &g, 0, 0), 0, "Agile: no Energy, no Retreat Cost");
    assert_eq!(rc(&pool, &g, 0, 1), 2, "self_only: the other Pokémon keeps its cost");
    attach(&pool, &mut g, 0, 0, id(&pool, "Fire Energy"));
    assert_eq!(rc(&pool, &g, 0, 0), 1, "with Energy the printed cost");
}

#[test]
fn r5p3_bench_only_reduction_and_evolution_increase() {
    let pool = pool();
    let mut g = blank(&pool);
    let (toed, mon, evo, net) = (id(&pool, "Toed"), id(&pool, "Mon"), id(&pool, "Evo"), id(&pool, "Net"));
    put(&mut g, 0, mon);
    put(&mut g, 0, toed);
    put(&mut g, 1, mon);
    assert_eq!(rc(&pool, &g, 0, 0), 0, "Toedscruel on the Bench: Active cost 2 - 2");
    assert_eq!(rc(&pool, &g, 0, 1), 2, "only the Active");
    // Toedscruel Active: nothing
    g.p[0].slots.swap(0, 1);
    assert_eq!(rc(&pool, &g, 0, 0), 2);
    // Big Net: +1 for the opponent's Active Evolution Pokémon only
    let mut g = blank(&pool);
    put(&mut g, 0, net);
    put(&mut g, 1, mon);
    put(&mut g, 1, evo);
    assert_eq!(rc(&pool, &g, 1, 0), 2, "Basic Active: +0");
    g.p[1].slots.swap(0, 1);
    assert_eq!(rc(&pool, &g, 1, 0), 3, "Evolution Active: +1");
    assert_eq!(rc(&pool, &g, 1, 1), 2, "Bench: +0");
}

#[test]
fn r5p3_rescue_board_and_magnetic_energy() {
    let pool = pool();
    let mut g = blank(&pool);
    let (mon, steel) = (id(&pool, "Mon"), id(&pool, "Steel"));
    put(&mut g, 0, mon);
    put(&mut g, 1, mon);
    g.p[0].slots[0].tool = id(&pool, "Board");
    assert_eq!(rc(&pool, &g, 0, 0), 1, "1 less");
    g.p[0].slots[0].damage = 70;
    assert_eq!(rc(&pool, &g, 0, 0), 0, "30 HP left: no Retreat Cost");
    g.p[0].slots[0].damage = 60;
    assert_eq!(rc(&pool, &g, 0, 0), 1);
    // Magnetic Metal Energy: the Metal holder has no Retreat Cost, another holder keeps it
    let mut g = blank(&pool);
    put(&mut g, 0, steel);
    put(&mut g, 0, mon);
    put(&mut g, 1, mon);
    let m = id(&pool, "Magnetic");
    attach(&pool, &mut g, 0, 0, m);
    attach(&pool, &mut g, 0, 1, m);
    assert_eq!(rc(&pool, &g, 0, 0), 0);
    assert_eq!(rc(&pool, &g, 0, 1), 2);
}

#[test]
fn r5p3_slimy_sliding_tails_keeps_energy_and_uses_the_retreat() {
    let pool = pool();
    let (mon, goo, e) = (id(&pool, "Mon"), id(&pool, "Goo"), id(&pool, "Fire Energy"));
    let (mut heads, mut tails) = (0, 0);
    for seed in 0..40u64 {
        let mut g = blank(&pool);
        g.rng = Rng::new(seed);
        put(&mut g, 0, mon);
        put(&mut g, 0, mon);
        put(&mut g, 1, goo);
        attach(&pool, &mut g, 0, 0, e);
        attach(&pool, &mut g, 0, 0, e);
        let uid = g.p[0].slots[0].uid;
        go(&pool, &mut g, Action::Retreat(1));
        assert!(g.p[0].retreated);
        if g.p[0].slots[0].uid == uid {
            tails += 1;
            assert_eq!(g.p[0].slots[0].n_energy, 2, "tails: nothing discarded");
            assert!(!can_retreat(&pool, &g), "the retreat for the turn is used");
        } else {
            heads += 1;
            assert_eq!(g.p[0].slots[1].n_energy, 0);
        }
    }
    assert!(heads > 0 && tails > 0);
}

// ------------------------------------------------------------------- F42 locks

#[test]
fn r5p3_supporter_lock_for_the_next_turn_only() {
    let pool = pool();
    let mut g = blank(&pool);
    put(&mut g, 0, id(&pool, "Screamer"));
    put(&mut g, 1, id(&pool, "Mon"));
    let helper = id(&pool, "Helper");
    g.p[1].hand.push(helper);
    go(&pool, &mut g, Action::Attack(0));
    assert_eq!((g.turn, g.cur), (4, 1));
    assert!(!legal(&pool, &g).iter().any(|a| matches!(a, Action::Trainer(..))), "no Supporter during their next turn");
    go(&pool, &mut g, Action::EndTurn);
    go(&pool, &mut g, Action::EndTurn);
    assert_eq!(g.turn, 6);
    assert!(legal(&pool, &g).contains(&Action::Trainer(hand_idx(&g, 1, helper), 0)));
}

#[test]
fn r5p3_self_no_retreat_next_turn() {
    let pool = pool();
    let mut g = blank(&pool);
    put(&mut g, 0, id(&pool, "Sloth"));
    put(&mut g, 0, id(&pool, "Mon"));
    put(&mut g, 1, id(&pool, "Mon"));
    let e = id(&pool, "Fire Energy");
    attach(&pool, &mut g, 0, 0, e);
    attach(&pool, &mut g, 0, 0, e);
    g.p[0].slots[0].damage = 50;
    go(&pool, &mut g, Action::Attack(0));
    assert_eq!(g.p[0].slots[0].damage, 0, "healed");
    go(&pool, &mut g, Action::EndTurn);
    assert_eq!((g.turn, g.cur), (5, 0));
    assert!(!can_retreat(&pool, &g), "can't retreat during my next turn");
    go(&pool, &mut g, Action::EndTurn);
    go(&pool, &mut g, Action::EndTurn);
    assert!(can_retreat(&pool, &g));
}

#[test]
fn r5p3_team_attack_lock_me_and_opp_filter() {
    let pool = pool();
    // Electivire: next turn none of my Pokémon can attack, including one switched in
    let mut g = blank(&pool);
    put(&mut g, 0, id(&pool, "Elec"));
    put(&mut g, 0, id(&pool, "Mon"));
    put(&mut g, 1, id(&pool, "Mon"));
    go(&pool, &mut g, Action::Attack(0));
    assert!(!attacks(&pool, &g).is_empty(), "the opponent can attack");
    go(&pool, &mut g, Action::EndTurn);
    assert!(attacks(&pool, &g).is_empty());
    g.p[0].slots.swap(0, 1);
    assert!(attacks(&pool, &g).is_empty(), "includes other Pokémon");
    go(&pool, &mut g, Action::EndTurn);
    go(&pool, &mut g, Action::EndTurn);
    assert!(!attacks(&pool, &g).is_empty());
    // Frigid Fangs-style filter (read live): Basic Pokémon can't attack, an Evolution can
    let mut g = blank(&pool);
    put(&mut g, 0, id(&pool, "Fangs"));
    put(&mut g, 1, id(&pool, "Mon"));
    put(&mut g, 1, id(&pool, "Evo"));
    go(&pool, &mut g, Action::Attack(0));
    assert!(attacks(&pool, &g).is_empty());
    g.p[1].slots.swap(0, 1);
    assert_eq!(attacks(&pool, &g), vec![0]);
}

#[test]
fn r5p3_lock_until_it_leaves_the_active_spot() {
    let pool = pool();
    let mut g = blank(&pool);
    put(&mut g, 0, id(&pool, "Gouge"));
    put(&mut g, 0, id(&pool, "Mon"));
    put(&mut g, 1, id(&pool, "Chill")); // hp 150 survives
    g.p[1].slots[0].damage = 0;
    go(&pool, &mut g, Action::Attack(1));
    for k in 0..2 {
        go(&pool, &mut g, Action::EndTurn);
        assert_eq!(g.cur, 0);
        assert_eq!(attacks(&pool, &g), vec![0], "Blaze Blitz stays locked");
        if k == 0 {
            go(&pool, &mut g, Action::EndTurn);
        }
    }
    // retreat and come back: legal again
    g.p[0].retreated = false;
    go(&pool, &mut g, Action::Retreat(1));
    let b = (1..g.p[0].n as usize).find(|&s| g.p[0].slots[s].top() == id(&pool, "Gouge")).unwrap();
    g.p[0].slots.swap(0, b);
    assert_eq!(attacks(&pool, &g), vec![0, 1]);
}

#[test]
fn r5p3_no_heal_on_the_opponents_active() {
    let pool = pool();
    let mut g = blank(&pool);
    let (mon, potion) = (id(&pool, "Mon"), id(&pool, "Potion"));
    put(&mut g, 0, mon);
    put(&mut g, 0, mon);
    put(&mut g, 1, id(&pool, "Yvel"));
    g.p[0].slots[0].damage = 50;
    g.p[0].slots[1].damage = 50;
    g.p[0].hand.push(potion);
    let t = legal(&pool, &g).into_iter().find(|a| matches!(a, Action::Trainer(..))).unwrap();
    go(&pool, &mut g, t);
    assert_eq!(g.p[0].slots[0].damage, 50, "the Active can't be healed");
    assert_eq!(g.p[0].slots[1].damage, 20, "the Bench can");
}

#[test]
fn r5p3_defender_cant_attack_new_active_can() {
    let pool = pool();
    let mut g = blank(&pool);
    put(&mut g, 0, id(&pool, "Chill"));
    put(&mut g, 1, id(&pool, "Mon"));
    put(&mut g, 1, id(&pool, "Mon"));
    go(&pool, &mut g, Action::Attack(0));
    assert!(attacks(&pool, &g).is_empty());
    // switch: the new Active can attack; the old one, back in, too (the effect ended on the Bench)
    go(&pool, &mut g, Action::Retreat(1));
    assert_eq!(attacks(&pool, &g), vec![0]);
    g.p[1].slots.swap(0, 1);
    assert_eq!(attacks(&pool, &g), vec![0]);
}

#[test]
fn r5p3_smokescreen_tails_the_attack_does_nothing() {
    let pool = pool();
    let (mut done, mut failed) = (0, 0);
    for seed in 0..40u64 {
        let mut g = blank(&pool);
        g.rng = Rng::new(seed);
        put(&mut g, 0, id(&pool, "Sand"));
        put(&mut g, 1, id(&pool, "Mon"));
        go(&pool, &mut g, Action::Attack(0));
        assert_eq!(g.cur, 1);
        let before = g.p[0].slots[0].damage;
        go(&pool, &mut g, Action::Attack(0));
        assert_eq!(g.p[1].last_atk_turn, 4, "the attack counts as used");
        if g.p[0].slots[0].damage == before {
            failed += 1;
        } else {
            done += 1;
            assert_eq!(g.p[0].slots[0].damage, before + 30);
        }
    }
    assert!(done > 0 && failed > 0);
}

#[test]
fn r5p3_no_attach_from_hand_and_daydream() {
    let pool = pool();
    let e = id(&pool, "Fire Energy");
    let mut g = blank(&pool);
    put(&mut g, 0, id(&pool, "Shards"));
    put(&mut g, 1, id(&pool, "Mon"));
    put(&mut g, 1, id(&pool, "Mon"));
    go(&pool, &mut g, Action::Attack(0));
    let h = hand_idx(&g, 1, e);
    let l = legal(&pool, &g);
    assert!(!l.contains(&Action::Attach(h, 0)), "not to the Defending Pokémon");
    assert!(l.contains(&Action::Attach(h, 1)));
    // Daydream: attaching from hand to the Defending Pokémon ends the turn
    let mut g = blank(&pool);
    put(&mut g, 0, id(&pool, "Hypno"));
    put(&mut g, 1, id(&pool, "Mon"));
    go(&pool, &mut g, Action::Attack(0));
    assert_eq!(g.cur, 1);
    let h = hand_idx(&g, 1, e);
    go(&pool, &mut g, Action::Attach(h, 0));
    assert_eq!((g.turn, g.cur), (5, 0), "their turn ended");
}

// ------------------------------------------------------------------- F42 delayed effects

#[test]
fn r5p3_delayed_knock_out_at_the_end_of_the_opponents_turn() {
    let pool = pool();
    let (pinsir, mon) = (id(&pool, "Pinsir"), id(&pool, "Mon"));
    let mut g = blank(&pool);
    put(&mut g, 0, pinsir);
    put(&mut g, 1, mon);
    put(&mut g, 1, mon);
    go(&pool, &mut g, Action::Attack(0));
    assert_eq!(g.p[0].n_delayed, 1);
    assert_eq!(g.p[1].slots[0].damage, 0);
    go(&pool, &mut g, Action::EndTurn);
    assert_eq!(g.p[0].prizes.len(), 5, "KO'd at the end of their turn: I take a Prize");
    assert_eq!(g.p[1].n, 1);
    assert_eq!(g.p[0].n_delayed, 0);
    // it retreated first: nothing happens
    let mut g = blank(&pool);
    put(&mut g, 0, pinsir);
    put(&mut g, 1, mon);
    put(&mut g, 1, mon);
    go(&pool, &mut g, Action::Attack(0));
    go(&pool, &mut g, Action::Retreat(1));
    go(&pool, &mut g, Action::EndTurn);
    assert_eq!(g.p[0].prizes.len(), 6);
    assert_eq!(g.p[1].n, 2);
    // back in the Active Spot before the end of the turn: still nothing (the effect ended)
    let mut g = blank(&pool);
    put(&mut g, 0, pinsir);
    put(&mut g, 1, mon);
    put(&mut g, 1, mon);
    go(&pool, &mut g, Action::Attack(0));
    let uid = g.p[1].slots[0].uid;
    go(&pool, &mut g, Action::Retreat(1));
    g.p[1].slots.swap(0, 1);
    assert_eq!(g.p[1].slots[0].uid, uid);
    go(&pool, &mut g, Action::EndTurn);
    assert_eq!(g.p[0].prizes.len(), 6);
}

#[test]
fn r5p3_delayed_counters_and_end_of_this_turn() {
    let pool = pool();
    let mut g = blank(&pool);
    put(&mut g, 0, id(&pool, "Glace"));
    put(&mut g, 1, id(&pool, "Chill"));
    go(&pool, &mut g, Action::Attack(0));
    assert_eq!(g.p[1].slots[0].damage, 0);
    go(&pool, &mut g, Action::EndTurn);
    assert_eq!(g.p[1].slots[0].damage, 90, "9 counters at the end of their turn");
    // EndOfThisTurn on a Trainer: runs once, at the end of this turn
    let mut g = blank(&pool);
    put(&mut g, 0, id(&pool, "Mon"));
    put(&mut g, 1, id(&pool, "Mon"));
    let am = id(&pool, "Amarys");
    g.p[0].hand.push(am);
    { let h = hand_idx(&g, 0, am); go(&pool, &mut g, Action::Trainer(h, 0)); }
    assert_eq!(g.p[0].hand.len(), 4, "Draw 4 now, the Draw 1 later");
    go(&pool, &mut g, Action::EndTurn);
    assert_eq!(g.p[0].hand.len(), 5);
    assert_eq!(g.p[0].n_delayed, 0);
}

#[test]
fn r5p3_delayed_must_cover_the_rest_of_the_list() {
    let bad = r#"[{"name":"X","kind":"Pokemon","hp":10,"attacks":[{"name":"A","cost":[],"damage":0,"effects":[{"op":"Delayed","when":"EndOfOppTurn","n":1},{"op":"KnockOut"},{"op":"Draw","n":1}]}]}]"#;
    let e = Pool::from_json(bad).err().unwrap();
    assert!(e.contains("Delayed"), "{e}");
    let bad = r#"[{"name":"X","kind":"Pokemon","hp":10,"attacks":[{"name":"A","cost":[],"damage":0,"effects":[{"op":"DefenderLock","atack":true}]}]}]"#;
    let e = Pool::from_json(bad).err().unwrap();
    assert!(e.contains("atack"), "{e}");
}

// ------------------------------------------------------------------- F43 event triggers

#[test]
fn r5p3_gnawing_curse_on_attach_from_hand() {
    let pool = pool();
    let e = id(&pool, "Fire Energy");
    let mut g = blank(&pool);
    put(&mut g, 0, id(&pool, "Mon"));
    put(&mut g, 0, id(&pool, "Mon"));
    put(&mut g, 1, id(&pool, "Gengar"));
    g.p[0].hand.push(e);
    { let h = hand_idx(&g, 0, e); go(&pool, &mut g, Action::Attach(h, 1)); }
    assert_eq!(g.p[0].slots[1].damage, 20, "2 counters on that Pokémon");
    assert_eq!(g.p[0].slots[0].damage, 0);
    assert_eq!(g.n_trig, 0);
    // my own attach: nothing
    let mut g = blank(&pool);
    put(&mut g, 0, id(&pool, "Gengar"));
    put(&mut g, 1, id(&pool, "Mon"));
    g.p[0].hand.push(e);
    { let h = hand_idx(&g, 0, e); go(&pool, &mut g, Action::Attach(h, 0)); }
    assert_eq!(g.p[0].slots[0].damage, 0);
}

#[test]
fn r5p3_auto_heal_only_while_active() {
    let pool = pool();
    let e = id(&pool, "Metal Energy");
    let mut g = blank(&pool);
    put(&mut g, 0, id(&pool, "Mag"));
    put(&mut g, 0, id(&pool, "Mon"));
    put(&mut g, 1, id(&pool, "Mon"));
    g.p[0].slots[1].damage = 100 - 10;
    g.p[0].hand.push(e);
    { let h = hand_idx(&g, 0, e); go(&pool, &mut g, Action::Attach(h, 1)); }
    assert_eq!(g.p[0].slots[1].damage, 0, "healed 90");
    let mut g = blank(&pool);
    put(&mut g, 0, id(&pool, "Mon"));
    put(&mut g, 0, id(&pool, "Mag"));
    put(&mut g, 1, id(&pool, "Mon"));
    g.p[0].slots[0].damage = 50;
    g.p[0].hand.push(e);
    { let h = hand_idx(&g, 0, e); go(&pool, &mut g, Action::Attach(h, 0)); }
    assert_eq!(g.p[0].slots[0].damage, 50, "Magearna on the Bench: nothing");
}

#[test]
fn r5p3_active_to_bench_triggers_during_their_turn_only() {
    let pool = pool();
    let mon = id(&pool, "Mon");
    // the opponent (player 1 here is me; player 0 retreats during their own turn)
    let mut g = blank(&pool);
    put(&mut g, 0, mon);
    put(&mut g, 0, mon);
    put(&mut g, 1, id(&pool, "Mis"));
    put(&mut g, 1, id(&pool, "Holes"));
    let uid = g.p[0].slots[0].uid;
    go(&pool, &mut g, Action::Retreat(1));
    assert_ne!(g.p[0].slots[0].uid, uid);
    assert_ne!(g.p[0].status & CONF, 0, "Swirling Prose: the new Active is Confused");
    let b = (0..g.p[0].n as usize).find(|&s| g.p[0].slots[s].uid == uid).unwrap();
    assert_eq!(g.p[0].slots[b].damage, 20, "Holes: 2 counters on the Pokémon that moved to the Bench");
    // during my own turn (the owner of the abilities switches the opponent): nothing
    let mut g = blank(&pool);
    put(&mut g, 0, id(&pool, "Mis"));
    put(&mut g, 0, id(&pool, "Holes"));
    put(&mut g, 1, mon);
    put(&mut g, 1, mon);
    g.cur = 1;
    // Mismagius on the Bench (not Active): no Confusion, Holes still works
    g.p[0].slots.swap(0, 1);
    go(&pool, &mut g, Action::Retreat(1));
    assert_eq!(g.p[1].status & CONF, 0);
    assert_eq!(g.p[1].slots[1].damage, 20);
}

#[test]
fn r5p3_electrified_incisors_trap() {
    let pool = pool();
    let e = id(&pool, "Fire Energy");
    let mut g = blank(&pool);
    put(&mut g, 0, id(&pool, "Pachi"));
    put(&mut g, 1, id(&pool, "Chill"));
    put(&mut g, 1, id(&pool, "Mon"));
    go(&pool, &mut g, Action::Attack(0));
    assert_eq!(g.p[1].slots[0].damage, 10);
    { let h = hand_idx(&g, 1, e); go(&pool, &mut g, Action::Attach(h, 1)); }
    assert_eq!(g.p[1].slots[1].damage, 0, "only the Defending Pokémon");
    g.p[1].attached = false;
    g.p[1].hand.push(e);
    { let h = hand_idx(&g, 1, e); go(&pool, &mut g, Action::Attach(h, 0)); }
    assert_eq!(g.p[1].slots[0].damage, 90, "8 counters");
}

// ------------------------------------------------------------------- F47 attack legality

#[test]
fn r5p3_first_turn_attacks_and_setup_active() {
    let pool = pool();
    let mut g = blank(&pool);
    g.turn = 1;
    put(&mut g, 0, id(&pool, "Melo"));
    put(&mut g, 0, id(&pool, "Mon"));
    put(&mut g, 1, id(&pool, "Mon"));
    assert_eq!(attacks(&pool, &g), vec![0], "Debut Performance");
    g.p[0].slots.swap(0, 1);
    assert!(attacks(&pool, &g).is_empty());
    // Cinderace may be the setup Active; the mulligan still needs a Basic
    let mut g = blank(&pool);
    g.phase = Phase::Setup(0);
    let (cin, mon) = (id(&pool, "Cinder"), id(&pool, "Mon"));
    g.p[0].hand.push(cin);
    g.p[0].hand.push(mon);
    let l = legal(&pool, &g);
    assert!(l.contains(&Action::SetupActive(0)) && l.contains(&Action::SetupActive(1)));
    g.step(&pool, Action::SetupActive(0));
    let l = legal(&pool, &g);
    assert!(l.contains(&Action::SetupBench(0)), "the Basic may go to the Bench");
    assert!(!l.iter().any(|a| matches!(a, Action::SetupActive(_))));
    let d = vec![cin; 60];
    let g2 = Game::new(&pool, &d, &d, 3);
    assert_eq!(g2.phase, Phase::Over, "a deck with no Basic can't set up");
}

#[test]
fn r5p3_tool_attack_for_its_user_only() {
    let pool = pool();
    let mut g = blank(&pool);
    let (mon, mem) = (id(&pool, "Mon"), id(&pool, "Memory"));
    put(&mut g, 0, mon);
    put(&mut g, 0, id(&pool, "Steel"));
    put(&mut g, 1, id(&pool, "Chill"));
    g.p[0].slots[0].tool = mem;
    g.p[0].slots[1].tool = mem;
    assert_eq!(attacks(&pool, &g), vec![0, ATK_TOOL]);
    assert_eq!(g.attack_of(ATK_TOOL), (mem, 0));
    go(&pool, &mut g, Action::Attack(ATK_TOOL));
    assert_eq!(g.p[1].n, 0, "350 damage: KO");
    let mut g = blank(&pool);
    put(&mut g, 0, id(&pool, "Steel"));
    put(&mut g, 1, mon);
    g.p[0].slots[0].tool = mem;
    assert_eq!(attacks(&pool, &g), vec![0], "not the user");
}

#[test]
fn r5p3_keep_confusion_and_ange_floette() {
    let pool = pool();
    let mut g = blank(&pool);
    let (mon, evo) = (id(&pool, "Mon"), id(&pool, "Evo"));
    put(&mut g, 0, mon);
    put(&mut g, 1, mon);
    g.p[0].status = CONF;
    g.stadium = id(&pool, "Valley");
    g.p[0].hand.push(evo);
    { let h = hand_idx(&g, 0, evo); go(&pool, &mut g, Action::Evolve(h, 0)); }
    assert_eq!(g.p[0].slots[0].top(), evo);
    assert_eq!(g.p[0].status, CONF, "Dizzying Valley: still Confused");
    // Ange Floette after a Prism Tower played this turn
    let mut g = blank(&pool);
    put(&mut g, 0, mon);
    put(&mut g, 1, mon);
    let (tower, ange) = (id(&pool, "Tower"), id(&pool, "Ange"));
    g.p[0].hand.push(tower);
    g.p[0].hand.push(ange);
    let ai = hand_idx(&g, 0, ange);
    assert!(!legal(&pool, &g).contains(&Action::Trainer(ai, 0)), "needs Prism Tower in play");
    { let h = hand_idx(&g, 0, tower); go(&pool, &mut g, Action::Trainer(h, 0)); }
    assert!(legal(&pool, &g).contains(&Action::Trainer(hand_idx(&g, 0, ange), 0)), "same turn as Prism Tower");
    { let h = hand_idx(&g, 0, ange); go(&pool, &mut g, Action::Trainer(h, 0)); }
    assert_eq!(g.stadium, ange);
}

// ------------------------------------------------------------------- random games / real pool

#[test]
fn r5p3_random_games_conserve_cards() {
    let pool = pool();
    let names = ["Mon", "Pinsir", "Glace", "Gengar", "Mis", "Holes", "Pachi", "Sand", "Chill", "Hypno", "Shards", "Goo", "Gouge", "Elec", "Fangs", "Sloth", "Toed", "Char"];
    let mut deck: Vec<u16> = Vec::new();
    for (k, n) in names.iter().enumerate() {
        for _ in 0..2 {
            deck.push(id(&pool, n));
        }
        if k % 3 == 0 {
            deck.push(id(&pool, "Amarys"));
        }
    }
    while deck.len() < 60 {
        deck.push(id(&pool, "Fire Energy"));
    }
    for seed in 0..60u64 {
        let mut g = Game::new(&pool, &deck, &deck, seed);
        let mut rng = Rng::new(seed ^ 77);
        let mut steps = 0;
        while !g.is_over() && steps < 3000 {
            let l = legal(&pool, &g);
            assert!(!l.is_empty());
            let a = l[(rng.next() as usize) % l.len()];
            g.step(&pool, a);
            assert_eq!(g.card_count(0), 60, "seed {seed} step {steps} {a:?}");
            assert_eq!(g.card_count(1), 60);
            steps += 1;
        }
    }
}

#[test]
fn r5p3_real_pool_cards() {
    let Ok(pool) = Pool::load("data/real_cards.json") else { return };
    let get = |k: &str| pool.card(pool.id(k).unwrap_or_else(|| panic!("{k}")));
    let gf = get("sv5-38");
    assert!(!gf.stronger, "Gouging Fire ex is no longer stronger than printed");
    assert!(gf.attacks[1].effects.iter().any(|e| matches!(e, Effect::LockThisAttackNext { until_leaves_active: true })));
    assert!(get("sv6-94").attacks[0].effects.iter().any(|e| matches!(e, Effect::OppSupporterLock)));
    assert!(get("me1-28").ability.as_ref().unwrap().effects.iter().any(|e| matches!(e, Effect::SetupActiveAnyStage)));
    assert!(pool.feat.retreat2 && pool.feat.locks2 && pool.feat.delayed && pool.feat.triggers2 && pool.feat.tool_attacks);
    let mm = get("Magnetic Metal Energy");
    assert!(mm.effects.iter().any(|e| matches!(e, Effect::ToolRetreat { set: Some(0), .. })));
}
