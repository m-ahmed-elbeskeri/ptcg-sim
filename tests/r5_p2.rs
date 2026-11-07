//! Round 5, package P2 (data/effects/todo/FEATURES_R5.md §5 and §7): damage pipeline, counters, Checkup.
//! F34 own-side / filtered spread and snipe, F35 counter targeting, F36 damage modifiers, F37 retaliation and
//! damage memory, F38 Checkup modifiers, F53 coin re-flip, the P2 reviewer bugs, and the §7 rules tests
//! (damage counters vs damage). Synthetic pool `SYN5_P2`.

use ptcg::cards::*;
use ptcg::state::*;

const SYN5_P2: &str = r#"[
 {"name":"Fire Energy","kind":"Energy","basic":true,"provides":["Fire"]},
 {"name":"Mist Energy","kind":"Energy","provides":["Colorless"],"prevent_effects":true},
 {"name":"Rocky Energy","kind":"Energy","provides":["Fighting"],"prevent_effects":true,"holder":{"type":"Fighting"}},
 {"name":"Shadowy","kind":"Energy","provides":["Darkness"],"holder":{"type":"Darkness"},"effects":[{"op":"ToolShield","damage":true,"where":"Bench"}]},
 {"name":"Wall","kind":"Pokemon","hp":300,"type":"Water","retreat":1,"attacks":[{"name":"Tap","cost":[],"damage":10}]},
 {"name":"Weakling","kind":"Pokemon","hp":400,"type":"Water","weakness":"Psychic","attacks":[{"name":"Tap","cost":[],"damage":10}]},
 {"name":"WeakF","kind":"Pokemon","hp":400,"type":"Water","weakness":"Fighting","attacks":[{"name":"Tap","cost":[],"damage":10}]},
 {"name":"WeakW","kind":"Pokemon","hp":400,"type":"Fire","weakness":"Water","attacks":[{"name":"Tap","cost":[],"damage":10}]},
 {"name":"Resist","kind":"Pokemon","hp":400,"type":"Water","resistance":"Psychic","attacks":[{"name":"Tap","cost":[],"damage":10}]},
 {"name":"Tiny","kind":"Pokemon","hp":30,"type":"Water","attacks":[{"name":"Tap","cost":[],"damage":10}]},
 {"name":"Small","kind":"Pokemon","hp":90,"type":"Water","attacks":[{"name":"Tap","cost":[],"damage":10}]},
 {"name":"TeraMon","kind":"Pokemon","hp":200,"type":"Water","tags":["tera"],"attacks":[{"name":"Tap","cost":[],"damage":10}]},
 {"name":"Steel","kind":"Pokemon","hp":300,"type":"Metal","attacks":[{"name":"Clang","cost":[],"damage":100}]},
 {"name":"DarkMon","kind":"Pokemon","hp":300,"type":"Darkness","attacks":[{"name":"Bite","cost":[],"damage":10}]},
 {"name":"Plain","kind":"Pokemon","hp":300,"type":"Colorless","attacks":[{"name":"Zap","cost":[],"damage":30}]},
 {"name":"Hitter","kind":"Pokemon","hp":300,"type":"Colorless","attacks":[{"name":"Hit","cost":[],"damage":100},{"name":"H190","cost":[],"damage":190},{"name":"H200","cost":[],"damage":200}]},
 {"name":"Aqua","kind":"Pokemon","hp":300,"type":"Water","attacks":[{"name":"Splash","cost":[],"damage":60}]},
 {"name":"Psy","kind":"Pokemon","hp":300,"type":"Psychic","attacks":[{"name":"Beam","cost":[],"damage":100}]},
 {"name":"Bigex","kind":"Pokemon","hp":300,"type":"Fire","ex":true,"weakness":"Fighting","attacks":[{"name":"Burn","cost":[],"damage":100},{"name":"Hit","cost":[],"damage":10}]},
 {"name":"MegaH","kind":"Pokemon","hp":400,"type":"Fire","ex":true,"tags":["mega"],"attacks":[{"name":"M230","cost":[],"damage":230},{"name":"M240","cost":[],"damage":240}]},
 {"name":"Garg","kind":"Pokemon","hp":100,"type":"Fighting","attacks":[],"ability":{"name":"Salty Body","trigger":"Passive","effects":[{"op":"PassiveBoost","amount":30}]}},
 {"name":"Snor","kind":"Pokemon","hp":100,"type":"Colorless","attacks":[],"ability":{"name":"Extra Helpings","trigger":"Passive","no_stack":true,"effects":[{"op":"PassiveBoost","amount":30}]}},
 {"name":"Ogre","kind":"Pokemon","hp":300,"type":"Grass","ex":true,"attacks":[{"name":"Tap","cost":[],"damage":10}],
    "ability":{"name":"Cornerstone Stance","trigger":"Passive","effects":[{"op":"PassiveImmune","filter":{"has_ability":true}}]}},
 {"name":"AbPlain","kind":"Pokemon","hp":300,"type":"Colorless","attacks":[{"name":"Hit","cost":[],"damage":50}],
    "ability":{"name":"Doodle","trigger":"Activated","effects":[{"op":"Draw","n":1}]}},
 {"name":"Thorns","kind":"Pokemon","hp":300,"type":"Lightning","ex":true,"attacks":[{"name":"Volt","cost":[],"damage":100}],
    "ability":{"name":"Initialization","trigger":"Passive","effects":[{"op":"PassiveAbilityLock","filter":{"rule_box":true}}]}},
 {"name":"Centi","kind":"Pokemon","hp":300,"type":"Fire","attacks":[{"name":"Heat Wave","cost":[],"damage":130,"effects":[{"op":"SpreadBench","amount":30,"side":"Own"}]}]},
 {"name":"Curly","kind":"Pokemon","hp":300,"type":"Colorless","attacks":[],"ability":{"name":"Curly Wall","trigger":"Passive","effects":[{"op":"PassiveReduceAll","amount":60,"filter":{}}]}},
 {"name":"Gira","kind":"Pokemon","hp":300,"type":"Colorless","attacks":[{"name":"Dual Headbutt","cost":[],"damage":30,"effects":[{"op":"Snipe","amount":10,"side":"Own"}]}]},
 {"name":"Flyg","kind":"Pokemon","hp":300,"type":"Fighting","attacks":[{"name":"Sonic Peridot","cost":[],"damage":0,"effects":[{"op":"DamageEach","amount":100,"where":"Any","filter":{"ex":true},"ignore_wr":true}]}]},
 {"name":"Bolt","kind":"Pokemon","hp":300,"type":"Lightning","attacks":[{"name":"Collateral","cost":[],"damage":0,"effects":[{"op":"DamageEach","amount":50,"side":"Both","where":"Any","except_self":true}]}]},
 {"name":"Ghost","kind":"Pokemon","hp":300,"type":"Psychic","attacks":[{"name":"Hands","cost":[],"damage":0,"effects":[{"op":"PlaceCounters","n":3,"where":"Any","targets":2}]},
    {"name":"Pain","cost":[],"damage":0,"effects":[{"op":"PlaceCounters","n":3,"where":"Active"}]},
    {"name":"Bench","cost":[],"damage":0,"effects":[{"op":"PlaceCounters","n":3,"where":"Bench"}]},
    {"name":"Hit","cost":[],"damage":40}]},
 {"name":"Cursed","kind":"Pokemon","hp":300,"type":"Psychic","attacks":[{"name":"Tap","cost":[],"damage":10}],
    "ability":{"name":"Cursed Blast","trigger":"Activated","effects":[{"op":"PlaceCounters","n":3,"where":"Any"}]}},
 {"name":"Munki","kind":"Pokemon","hp":300,"type":"Psychic","attacks":[{"name":"Tap","cost":[],"damage":10}],
    "ability":{"name":"Adrena-Brain","trigger":"Activated","effects":[{"op":"MoveCounters","n":3}]}},
 {"name":"Medi","kind":"Pokemon","hp":300,"type":"Fighting","attacks":[{"name":"Chi-Atsu","cost":[],"damage":0,"effects":[{"op":"CountersToHp","hp":50}]}]},
 {"name":"Palo","kind":"Pokemon","hp":300,"type":"Psychic","attacks":[{"name":"Barite Jail","cost":[],"damage":0,"effects":[{"op":"CountersToHp","hp":100,"where":"EachBench"}]}]},
 {"name":"Full Metal Lab","kind":"Stadium","effects":[{"op":"StadiumReduce","amount":30,"filter":{"type":"Metal"}}]},
 {"name":"Neutral","kind":"Stadium","effects":[{"op":"StadiumReduce","prevent":true,"filter":{"rule_box":false},"attacker":{"ex":true}}]},
 {"name":"Battle Cage","kind":"Stadium","effects":[{"op":"NoBenchCounters"}]},
 {"name":"Watchtower","kind":"Stadium","effects":[{"op":"NoAbilities","filter":{"type":"Colorless"}}]},
 {"name":"Jungle","kind":"Stadium","effects":[{"op":"CheckupExtra","status":"Poisoned","n":2,"side":"Both","filter":{"not_type":"Darkness"}}]},
 {"name":"Dred","kind":"Pokemon","hp":400,"type":"Metal","attacks":[{"name":"Tap","cost":[],"damage":10}],
    "ability":{"name":"Impervious Shell","trigger":"Passive","effects":[{"op":"PassivePreventIfGe","n":200}]}},
 {"name":"Pyroar","kind":"Pokemon","hp":300,"type":"Fire","weakness":"Water","attacks":[{"name":"Tap","cost":[],"damage":10}],
    "ability":{"name":"Intimidating Fang","trigger":"Passive","effects":[{"op":"Require","cond":{"c":"SelfActive"}},{"op":"PassiveWeakenOpp","amount":30}]}},
 {"name":"Illumise","kind":"Pokemon","hp":100,"type":"Grass","attacks":[],
    "ability":{"name":"Pheromones","trigger":"Passive","effects":[{"op":"Require","cond":{"c":"InPlayHas","n":1,"filter":{"name":"Volbeat"}}},{"op":"PassiveWeaknessMult","factor":3}]}},
 {"name":"Volbeat","kind":"Pokemon","hp":100,"type":"Grass","attacks":[]},
 {"name":"Oran","kind":"Pokemon","hp":300,"type":"Colorless","attacks":[{"name":"In My Power","cost":[],"damage":0,"effects":[{"op":"DefenderWeakness","etype":"Colorless"}]},{"name":"Smack","cost":[],"damage":80}]},
 {"name":"Ramp","kind":"Pokemon","hp":300,"type":"Fighting","attacks":[{"name":"Rowdy Hammer","cost":[],"damage":10,"effects":[{"op":"BoostNext","amount":150}]},{"name":"Hit","cost":[],"damage":10}]},
 {"name":"Mochi","kind":"Pokemon","hp":300,"type":"Psychic","attacks":[{"name":"Mochi Rush","cost":[],"damage":20,"effects":[{"op":"BoostNext","amount":50,"this_attack":true}]},{"name":"Hit","cost":[],"damage":10}]},
 {"name":"Feral","kind":"Pokemon","hp":300,"type":"Water","attacks":[{"name":"Giant Wave","cost":[],"damage":160}],
    "ability":{"name":"Torrential Heart","trigger":"Activated","effects":[{"op":"PlaceOwnCounters","n":5},{"op":"BoostThisTurn","amount":120}]}},
 {"name":"Wake","kind":"Pokemon","hp":300,"type":"Water","ex":true,"attacks":[{"name":"Roar","cost":[],"damage":100}],
    "ability":{"name":"Azure Seas","trigger":"Passive","effects":[{"op":"PassiveIgnoreEffects"}]}},
 {"name":"Ludi","kind":"Pokemon","hp":130,"type":"Water","attacks":[],"ability":{"name":"Vibrant Dance","trigger":"Passive","no_stack":true,"effects":[{"op":"PassiveHpAll","amount":40}]}},
 {"name":"Future Booster Energy Capsule","kind":"Tool","effects":[]},
 {"name":"Treads","kind":"Pokemon","hp":300,"type":"Lightning","attacks":[{"name":"Hit","cost":[],"damage":100}],
    "ability":{"name":"Dual Core","trigger":"Passive","effects":[{"op":"Require","cond":{"c":"SelfHasCard","filter":{"name":"Future Booster Energy Capsule"}}},{"op":"PassiveTypes","types":["Fighting","Metal"]}]}},
 {"name":"Mira","kind":"Pokemon","hp":300,"type":"Lightning","tags":["future"],"attacks":[{"name":"Protect","cost":[],"damage":40,"effects":[{"op":"Shield","damage":true,"attacker":{"ex":true},"team":{"future":true},"while_active":true}]}]},
 {"name":"Futr","kind":"Pokemon","hp":300,"type":"Lightning","tags":["future"],"attacks":[{"name":"Tap","cost":[],"damage":10}]},
 {"name":"Harden","kind":"Pokemon","hp":300,"type":"Grass","attacks":[{"name":"Harden","cost":[],"damage":0,"effects":[{"op":"Shield","damage":true,"max_damage":60}]}]},
 {"name":"Sniper","kind":"Pokemon","hp":100,"type":"Fire","attacks":[{"name":"Shot","cost":[],"damage":0,"effects":[{"op":"Snipe","amount":30}]}]},
 {"name":"Zama","kind":"Pokemon","hp":300,"type":"Metal","attacks":[{"name":"Strong Bash","cost":[],"damage":70,"effects":[{"op":"RetaliateNext","equal":true}]}]},
 {"name":"Deluxe Bomb","kind":"Tool","effects":[],"on_damaged":[{"op":"DamageAttacker","amount":120},{"op":"DiscardSource"}]},
 {"name":"Tremendous Bomb","kind":"Tool","effects":[],"holder":{"mega":false},"attacker":{"mega":true,"ex":true},
    "on_damaged":[{"op":"SkipUnless","cond":{"c":"XGe","n":24},"n":2},{"op":"DamageAttacker","amount":120},{"op":"DiscardSource"}]},
 {"name":"Amulet","kind":"Tool","effects":[],"active_only":false,"ko_only":true,"on_damaged":[{"op":"Draw","n":2}]},
 {"name":"Helmet","kind":"Tool","effects":[],"on_damaged":[{"op":"DamageAttacker","amount":40}]},
 {"name":"Plus30","kind":"Tool","effects":[{"op":"ToolDamage","amount":30}]},
 {"name":"Spirit","kind":"Pokemon","hp":300,"type":"Psychic","attacks":[{"name":"Tap","cost":[],"damage":10}],
    "ability":{"name":"Spiteful Swirl","trigger":"OnDamaged","active_only":true,"watch":{"type":"Darkness"},"effects":[{"op":"DamageAttacker","amount":10}]}},
 {"name":"Leech","kind":"Pokemon","hp":300,"type":"Grass","attacks":[{"name":"Leech Life","cost":[],"damage":30,"effects":[{"op":"HealSelf","from_damage":true}]}]},
 {"name":"Golis","kind":"Pokemon","hp":300,"type":"Water","attacks":[{"name":"Critical Slash","cost":[],"damage":30,"effects":[{"op":"SkipUnless","cond":{"c":"KoByThisAttack"},"n":1},{"op":"Protect"}]}]},
 {"name":"Ariados","kind":"Pokemon","hp":300,"type":"Grass","attacks":[{"name":"Tormenting Poison","cost":[],"damage":0,"effects":[{"op":"Status","status":"Poisoned","counters":4}]},
    {"name":"Poison","cost":[],"damage":0,"effects":[{"op":"Status","status":"Poisoned"}]}]},
 {"name":"Pecha","kind":"Pokemon","hp":300,"type":"Darkness","attacks":[{"name":"Poison Chain","cost":[],"damage":0,"effects":[{"op":"Status","status":"Poisoned"}]}],
    "ability":{"name":"Toxic Subjugation","trigger":"Passive","effects":[{"op":"CheckupExtra","status":"Poisoned","n":5,"side":"Opp","active_only":true}]}},
 {"name":"Frosl","kind":"Pokemon","hp":300,"type":"Water","attacks":[{"name":"Tap","cost":[],"damage":0}],
    "ability":{"name":"Freezing Shroud","trigger":"Passive","effects":[{"op":"PassiveCheckupCounters","n":1}]}},
 {"name":"Sneak","kind":"Pokemon","hp":300,"type":"Psychic","attacks":[{"name":"Hang","cost":[],"damage":10}],
    "ability":{"name":"Hide 'n' Sneak","trigger":"Passive","effects":[{"op":"PassivePreventEffects","from":["Attacks","Abilities"]}]}},
 {"name":"Shay","kind":"Pokemon","hp":300,"type":"Grass","attacks":[{"name":"Tap","cost":[],"damage":10}],
    "ability":{"name":"Flower Curtain","trigger":"Passive","effects":[{"op":"PassiveBenchShield","damage":true,"filter":{"rule_box":false}}]}},
 {"name":"Reducer","kind":"Pokemon","hp":400,"type":"Water","weakness":"Psychic","attacks":[{"name":"Tap","cost":[],"damage":10}],
    "ability":{"name":"Thick","trigger":"Passive","effects":[{"op":"PassiveReduce","amount":30}]}},
 {"name":"Immune","kind":"Pokemon","hp":300,"type":"Water","attacks":[{"name":"Tap","cost":[],"damage":10}],
    "ability":{"name":"Immune","trigger":"Passive","effects":[{"op":"PassiveImmune","filter":{}}]}},
 {"name":"Survivor","kind":"Pokemon","hp":300,"type":"Water","attacks":[{"name":"Tap","cost":[],"damage":10}],
    "ability":{"name":"Resolute","trigger":"Passive","effects":[{"op":"PassiveSurvive","full_hp_only":true}]}},
 {"name":"Eye","kind":"Pokemon","hp":300,"type":"Psychic","attacks":[{"name":"Abyss Eye","cost":[],"damage":0,"effects":[{"op":"KnockOut"}]}]},
 {"name":"Badge","kind":"Tool","effects":[{"op":"ToolReflip","once_per_turn":true}],"holder":{"type":"Colorless"}},
 {"name":"Flipper","kind":"Pokemon","hp":300,"type":"Colorless","attacks":[{"name":"Surprise","cost":[],"damage":100,"effects":[{"op":"CoinOrFail"}]}]},
 {"name":"FlipperF","kind":"Pokemon","hp":300,"type":"Fire","attacks":[{"name":"Surprise","cost":[],"damage":100,"effects":[{"op":"CoinOrFail"}]}]},
 {"name":"Painter","kind":"Pokemon","hp":300,"type":"Psychic","attacks":[{"name":"Paint","cost":[],"damage":0,"effects":[{"op":"StatusChoose"}]}]},
 {"name":"Drif","kind":"Pokemon","hp":300,"type":"Psychic","attacks":[{"name":"Explode","cost":[],"damage":0,"effects":[{"op":"PerInPlay","per":50,"filter":{"name_has":"Drif"}},
    {"op":"DamageEach","amount":30,"side":"Own","where":"Any","filter":{"name_has":"Drif"}}]}]}
]"#;

// ------------------------------------------------------------------ helpers (as in tests/features.rs)

fn pool() -> Pool {
    Pool::from_json(SYN5_P2).unwrap()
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

/// A turn-3 game: player 0 has `mine` Active, player 1 has `theirs`; both decks stocked.
fn duel(pool: &Pool, mine: &str, theirs: &str) -> Game {
    let filler = id(pool, "Wall");
    let mut g = blank(pool, filler);
    put(&mut g, 0, id(pool, mine));
    put(&mut g, 1, id(pool, theirs));
    stock(&mut g, filler, 10);
    g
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

/// Player 0 ends the turn; player 1's Active uses attack i.
fn opp_attacks(pool: &Pool, g: &mut Game, i: u8, picks: &[Action]) {
    g.step(pool, Action::EndTurn);
    assert_eq!(g.cur, 1);
    attack_with(pool, g, i, picks);
}

/// The current player passes (EndTurn from Main).
fn pass(pool: &Pool, g: &mut Game) {
    assert_eq!(g.phase, Phase::Main);
    g.step(pool, Action::EndTurn);
}

fn tool(pool: &Pool, g: &mut Game, q: usize, s: usize, name: &str) {
    g.p[q].slots[s].tool = id(pool, name);
}

fn real() -> Option<Pool> {
    Pool::load("data/real_cards.json").ok()
}

// ================================================================== P2-bugs

#[test]
fn p2bug_passive_boost_stacks_unless_no_stack() {
    let pool = pool();
    assert!(pool.feat.stack_dedup);
    // two Garganacl (no "doesn't stack" clause): +30 each
    let mut g = duel(&pool, "Plain", "Wall");
    put(&mut g, 0, id(&pool, "Garg"));
    put(&mut g, 0, id(&pool, "Garg"));
    attack_with(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[1].slots[0].damage, 90);
    // two Hop's Snorlax ("doesn't stack"): +30 once
    let mut g = duel(&pool, "Plain", "Wall");
    put(&mut g, 0, id(&pool, "Snor"));
    put(&mut g, 0, id(&pool, "Snor"));
    attack_with(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[1].slots[0].damage, 60);
}

#[test]
fn p2bug_live_has_ability() {
    let pool = pool();
    assert!(pool.feat.live_ability);
    // an attacker with an Ability: Cornerstone prevents the damage
    let mut g = duel(&pool, "AbPlain", "Ogre");
    attack_with(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[1].slots[0].damage, 0);
    // the attacker's Ability is switched off by a Stadium: it has no Ability, the damage goes through
    let mut g = duel(&pool, "AbPlain", "Ogre");
    g.stadium = id(&pool, "Watchtower");
    attack_with(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[1].slots[0].damage, 50);
    // Iron Thorns ex: Rule Box Pokémon have no Abilities, so Ogerpon ex's Cornerstone doesn't work
    let mut g = duel(&pool, "Thorns", "Ogre");
    attack_with(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[1].slots[0].damage, 100);
    // a has_ability filter inside an ability lock is a load error (it would recurse)
    let e = Pool::from_json(r#"[{"name":"L","kind":"Stadium","effects":[{"op":"NoAbilities","filter":{"has_ability":true}}]}]"#).err().unwrap();
    assert!(e.contains("ability-lock"), "{e}");
}

// ================================================================== F34

#[test]
fn f34_centiskorch_hits_only_my_bench() {
    let pool = pool();
    let mut g = duel(&pool, "Centi", "Wall");
    let w = put(&mut g, 0, id(&pool, "Wall"));
    let c = put(&mut g, 0, id(&pool, "Curly"));
    let t = put(&mut g, 0, id(&pool, "TeraMon"));
    put(&mut g, 1, id(&pool, "Wall"));
    attack_with(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[1].slots[0].damage, 130);
    assert_eq!(g.p[1].slots[1].damage, 0, "the opponent's Bench is not hit");
    assert_eq!(g.p[0].slots[w].damage, 30);
    assert_eq!(g.p[0].slots[c].damage, 30, "Curly Wall only reduces damage from the opponent's attacks");
    assert_eq!(g.p[0].slots[t].damage, 0, "a Benched Tera takes no damage from any attack");
}

#[test]
fn f34_snipe_own_bench() {
    let pool = pool();
    // no Bench: no pick, nothing happens
    let mut g = duel(&pool, "Gira", "Wall");
    attack_with(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[1].slots[0].damage, 30);
    assert_eq!(g.p[0].slots[0].damage, 0);
    // the attacker picks 1 of its Benched Pokémon; a Benched Tera is not a legal pick
    let mut g = duel(&pool, "Gira", "Wall");
    put(&mut g, 0, id(&pool, "Wall"));
    put(&mut g, 0, id(&pool, "TeraMon"));
    put(&mut g, 0, id(&pool, "Curly"));
    put(&mut g, 1, id(&pool, "Wall"));
    g.step(&pool, Action::Attack(0));
    assert_eq!(legal(&pool, &g), vec![own(1), own(3)]);
    g.step(&pool, own(3));
    assert_eq!(g.p[0].slots[3].damage, 10);
    assert_eq!(g.p[1].slots[1].damage, 0);
}

#[test]
fn f34_damage_each_fixed_set_and_weakness() {
    let pool = pool();
    // Sonic Peridot: every ex once, without Weakness
    let mut g = duel(&pool, "Flyg", "Bigex");
    put(&mut g, 1, id(&pool, "Bigex"));
    put(&mut g, 1, id(&pool, "Wall"));
    put(&mut g, 0, id(&pool, "Bigex"));
    attack_with(&pool, &mut g, 0, &[]);
    assert_eq!((g.p[1].slots[0].damage, g.p[1].slots[1].damage, g.p[1].slots[2].damage), (100, 100, 0));
    assert_eq!(g.p[0].slots[1].damage, 0, "side Opp");
    // both sides except the attacker
    let mut g = duel(&pool, "Bolt", "Wall");
    put(&mut g, 0, id(&pool, "Wall"));
    put(&mut g, 1, id(&pool, "Wall"));
    attack_with(&pool, &mut g, 0, &[]);
    assert_eq!((g.p[0].slots[0].damage, g.p[0].slots[1].damage, g.p[1].slots[0].damage, g.p[1].slots[1].damage), (0, 50, 50, 50));
    // Drifblim: 50 per own "Drif", then 30 to each of them (also itself, the Active: no W/R)
    let mut g = duel(&pool, "Drif", "Wall");
    put(&mut g, 0, id(&pool, "Drif"));
    put(&mut g, 0, id(&pool, "Wall"));
    attack_with(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[1].slots[0].damage, 100);
    assert_eq!((g.p[0].slots[0].damage, g.p[0].slots[1].damage, g.p[0].slots[2].damage), (30, 30, 0));
}

// ================================================================== F35

#[test]
fn f35_place_counters_on_different_targets() {
    let pool = pool();
    let mut g = duel(&pool, "Ghost", "Weakling");
    put(&mut g, 1, id(&pool, "Wall"));
    g.step(&pool, Action::Attack(0));
    assert!(matches!(g.phase, Phase::Choose(0)));
    g.step(&pool, opp(0));
    assert!(!legal(&pool, &g).contains(&opp(0)), "can't pick the same Pokémon twice");
    g.step(&pool, opp(1));
    assert_eq!((g.p[1].slots[0].damage, g.p[1].slots[1].damage), (30, 30), "counters ignore Weakness (T1)");
    // only one legal target: it gets its counters once
    let mut g = duel(&pool, "Ghost", "Wall");
    attack_with(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[1].slots[0].damage, 30);
}

#[test]
fn f35_counters_until_remaining_hp() {
    let pool = pool();
    let mut g = duel(&pool, "Medi", "Wall");
    g.p[1].slots[0].damage = 30;
    attack_with(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[1].slots[0].damage, 250, "remaining HP 50");
    // Barite Jail: each Benched Pokémon separately; skips ones at <= 100 and a Mist Energy holder
    let mut g = duel(&pool, "Palo", "Wall");
    let a = put(&mut g, 1, id(&pool, "Wall"));
    let b = put(&mut g, 1, id(&pool, "Small"));
    let c = put(&mut g, 1, id(&pool, "Wall"));
    attach(&pool, &mut g, 1, c, id(&pool, "Mist Energy"));
    attack_with(&pool, &mut g, 0, &[]);
    assert_eq!((g.p[1].slots[0].damage, g.p[1].slots[a].damage, g.p[1].slots[b].damage, g.p[1].slots[c].damage), (0, 200, 0, 0));
}

// ================================================================== F36

#[test]
fn f36_full_metal_lab_and_own_damage() {
    let pool = pool();
    let fml = id(&pool, "Full Metal Lab");
    let mut g = duel(&pool, "Hitter", "Steel");
    g.stadium = fml;
    attack_with(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[1].slots[0].damage, 70);
    // the opponent's Metal attacking my Metal: −30 too
    let mut g = duel(&pool, "Steel", "Steel");
    g.stadium = fml;
    opp_attacks(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[0].slots[0].damage, 70);
    // damage from my own attack to my own Metal Pokémon is not reduced
    let mut g = duel(&pool, "Centi", "Wall");
    g.stadium = fml;
    let s = put(&mut g, 0, id(&pool, "Steel"));
    attack_with(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[0].slots[s].damage, 30);
}

#[test]
fn f36_neutralization_zone() {
    let pool = pool();
    let nz = id(&pool, "Neutral");
    let mut g = duel(&pool, "Bigex", "Wall");
    g.stadium = nz;
    attack_with(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[1].slots[0].damage, 0, "an ex attacker vs a Pokémon without a Rule Box");
    let mut g = duel(&pool, "Bigex", "Ogre");
    g.stadium = nz;
    attack_with(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[1].slots[0].damage, 100, "a Rule Box defender takes it");
    let mut g = duel(&pool, "Hitter", "Wall");
    g.stadium = nz;
    attack_with(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[1].slots[0].damage, 100, "a non-ex attacker");
}

#[test]
fn f36_drednaw_threshold() {
    let pool = pool();
    for (i, want) in [(1u8, 190), (2, 0)] {
        let mut g = duel(&pool, "Hitter", "Dred");
        attack_with(&pool, &mut g, i, &[]);
        assert_eq!(g.p[1].slots[0].damage, want, "attack {i}");
    }
    // 200 − 30 (Full Metal Lab) = 170 < 200: goes through
    let mut g = duel(&pool, "Hitter", "Dred");
    g.stadium = id(&pool, "Full Metal Lab");
    attack_with(&pool, &mut g, 2, &[]);
    assert_eq!(g.p[1].slots[0].damage, 170);
}

#[test]
fn f36_pyroar_weakens_before_weakness() {
    let pool = pool();
    // (60 − 30) × 2
    let mut g = duel(&pool, "Pyroar", "Aqua");
    opp_attacks(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[0].slots[0].damage, 60);
    // only while Pyroar is Active
    let mut g = duel(&pool, "WeakW", "Aqua");
    put(&mut g, 0, id(&pool, "Pyroar"));
    opp_attacks(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[0].slots[0].damage, 120);
}

#[test]
fn f36_illumise_triple_weakness() {
    let pool = pool();
    let mut g = duel(&pool, "Psy", "Weakling");
    put(&mut g, 0, id(&pool, "Illumise"));
    attack_with(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[1].slots[0].damage, 200, "no Volbeat: ×2");
    let mut g = duel(&pool, "Psy", "Weakling");
    put(&mut g, 0, id(&pool, "Illumise"));
    put(&mut g, 0, id(&pool, "Volbeat"));
    attack_with(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[1].slots[0].damage, 300);
}

#[test]
fn f36_defender_weakness_until_end_of_next_turn() {
    let pool = pool();
    let mut g = duel(&pool, "Oran", "Wall");
    attack_with(&pool, &mut g, 0, &[]); // turn 3
    pass(&pool, &mut g); // turn 4 (opponent)
    attack_with(&pool, &mut g, 1, &[]); // turn 5: Colorless 80 ×2
    assert_eq!(g.p[1].slots[0].damage, 160);
    pass(&pool, &mut g); // turn 6
    attack_with(&pool, &mut g, 1, &[]); // turn 7: over
    assert_eq!(g.p[1].slots[0].damage, 240);
}

#[test]
fn f36_boost_next_and_this_turn() {
    let pool = pool();
    // Rampardos: +150 for every attack during my next turn only
    let mut g = duel(&pool, "Ramp", "Wall");
    attack_with(&pool, &mut g, 0, &[]);
    pass(&pool, &mut g);
    attack_with(&pool, &mut g, 1, &[]);
    assert_eq!(g.p[1].slots[0].damage, 10 + 160);
    pass(&pool, &mut g);
    attack_with(&pool, &mut g, 1, &[]);
    assert_eq!(g.p[1].slots[0].damage, 10 + 160 + 10);
    // Pecharunt: only Mochi Rush itself
    let mut g = duel(&pool, "Mochi", "Wall");
    attack_with(&pool, &mut g, 0, &[]);
    pass(&pool, &mut g);
    attack_with(&pool, &mut g, 1, &[]);
    assert_eq!(g.p[1].slots[0].damage, 20 + 10);
    let mut g = duel(&pool, "Mochi", "Wall");
    attack_with(&pool, &mut g, 0, &[]);
    pass(&pool, &mut g);
    attack_with(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[1].slots[0].damage, 20 + 70);
    // Feraligatr: 5 counters on itself, +120 this turn
    let mut g = duel(&pool, "Feral", "Wall");
    g.step(&pool, Action::Ability(0));
    assert_eq!(g.p[0].slots[0].damage, 50);
    attack_with(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[1].slots[0].damage, 280);
}

#[test]
fn f36_walking_wake_ignores_effects_on_the_defender() {
    let pool = pool();
    let mut g = duel(&pool, "Wake", "Steel");
    g.stadium = id(&pool, "Full Metal Lab");
    attack_with(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[1].slots[0].damage, 100);
    // a damage shield on the Defending Pokémon
    let mut g = duel(&pool, "Wake", "Wall");
    let sl = &mut g.p[1].slots[0];
    sl.shield_turn = 3;
    sl.shield_flags = sh::DMG;
    attack_with(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[1].slots[0].damage, 100);
    // without Azure Seas the shield holds
    let mut g = duel(&pool, "Hitter", "Wall");
    let sl = &mut g.p[1].slots[0];
    sl.shield_turn = 3;
    sl.shield_flags = sh::DMG;
    attack_with(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[1].slots[0].damage, 0);
}

#[test]
fn f36_hp_all_and_types() {
    let pool = pool();
    let mut g = duel(&pool, "Wall", "Wall");
    put(&mut g, 0, id(&pool, "Ludi"));
    put(&mut g, 0, id(&pool, "Ludi"));
    assert_eq!(g.hp(&pool, 0, 0), 340, "Vibrant Dance doesn't stack");
    assert_eq!(g.hp(&pool, 0, 1), 170);
    assert_eq!(g.hp(&pool, 1, 0), 300);
    // Iron Treads: Fighting and Metal with the Capsule
    let mut g = duel(&pool, "Treads", "WeakF");
    attack_with(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[1].slots[0].damage, 100);
    let mut g = duel(&pool, "Treads", "WeakF");
    tool(&pool, &mut g, 0, 0, "Future Booster Energy Capsule");
    assert_eq!(g.types_of(&pool, 0, 0), 1 << EType::Fighting as u16 | 1 << EType::Metal as u16);
    attack_with(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[1].slots[0].damage, 200, "Weakness to Fighting");
    // and a Metal Pokémon for Full Metal Lab
    let mut g = duel(&pool, "Treads", "Hitter");
    tool(&pool, &mut g, 0, 0, "Future Booster Energy Capsule");
    g.stadium = id(&pool, "Full Metal Lab");
    opp_attacks(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[0].slots[0].damage, 70);
}

#[test]
fn f36_team_shield_ends_when_its_pokemon_leaves() {
    let pool = pool();
    let mut g = duel(&pool, "Mira", "Bigex");
    put(&mut g, 0, id(&pool, "Futr"));
    attack_with(&pool, &mut g, 0, &[]);
    attack_with(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[0].slots[0].damage, 0, "Pokémon ex attacker: prevented");
    // Miraidon is no longer the Active: the effect ends
    let mut g = duel(&pool, "Mira", "Bigex");
    put(&mut g, 0, id(&pool, "Futr"));
    attack_with(&pool, &mut g, 0, &[]);
    g.p[0].slots.swap(0, 1);
    attack_with(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[0].slots[0].damage, 100);
    // a non-ex attacker is not prevented
    let mut g = duel(&pool, "Mira", "Hitter");
    attack_with(&pool, &mut g, 0, &[]);
    attack_with(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[0].slots[0].damage, 100);
}

#[test]
fn f36_threshold_shield_and_shadowy_energy() {
    let pool = pool();
    // Harden: prevents 60 or less only
    let mut g = duel(&pool, "Harden", "Aqua");
    attack_with(&pool, &mut g, 0, &[]);
    attack_with(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[0].slots[0].damage, 0);
    let mut g = duel(&pool, "Harden", "Hitter");
    attack_with(&pool, &mut g, 0, &[]);
    attack_with(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[0].slots[0].damage, 100);
    // Shadowy Darkness Energy: only on a Benched Darkness Pokémon
    let sh_e = id(&pool, "Shadowy");
    let mut g = duel(&pool, "Wall", "Sniper");
    let d = put(&mut g, 0, id(&pool, "DarkMon"));
    attach(&pool, &mut g, 0, d, sh_e);
    opp_attacks(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[0].slots[d].damage, 0);
    let mut g = duel(&pool, "Wall", "Sniper");
    let d = put(&mut g, 0, id(&pool, "Wall"));
    attach(&pool, &mut g, 0, d, sh_e);
    opp_attacks(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[0].slots[d].damage, 30, "not a Darkness holder");
    let mut g = duel(&pool, "DarkMon", "Hitter");
    attach(&pool, &mut g, 0, 0, sh_e);
    opp_attacks(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[0].slots[0].damage, 100, "Active: no protection");
}

// ================================================================== F37

#[test]
fn f37_retaliation_equal_to_damage() {
    let pool = pool();
    let mut g = duel(&pool, "Zama", "Hitter");
    attack_with(&pool, &mut g, 0, &[]);
    attack_with(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[0].slots[0].damage, 100);
    assert_eq!(g.p[1].slots[0].damage, 70 + 100);
}

#[test]
fn f37_bombs() {
    let pool = pool();
    // Deluxe Bomb: 12 counters, then discarded
    let mut g = duel(&pool, "Wall", "Hitter");
    tool(&pool, &mut g, 0, 0, "Deluxe Bomb");
    opp_attacks(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[1].slots[0].damage, 120);
    assert_eq!(g.p[0].slots[0].tool, NONE);
    assert!(g.p[0].discard.as_slice().contains(&id(&pool, "Deluxe Bomb")));
    // Tremendous Bomb: 240 or more from a Mega ex only
    for (i, want) in [(0u8, 0u16), (1, 120)] {
        let mut g = duel(&pool, "Weakling", "MegaH");
        tool(&pool, &mut g, 0, 0, "Tremendous Bomb");
        opp_attacks(&pool, &mut g, i, &[]);
        assert_eq!(g.p[1].slots[0].damage, want, "attack {i}");
        assert_eq!(g.p[0].slots[0].tool == NONE, want > 0);
    }
    let mut g = duel(&pool, "Weakling", "Hitter");
    tool(&pool, &mut g, 0, 0, "Tremendous Bomb");
    opp_attacks(&pool, &mut g, 2, &[]);
    assert_eq!(g.p[1].slots[0].damage, 0, "not a Mega attacker");
}

#[test]
fn f37_watch_and_ko_only_tool() {
    let pool = pool();
    // Spiritomb on the Bench: my Active Darkness Pokémon is damaged
    let mut g = duel(&pool, "DarkMon", "Hitter");
    put(&mut g, 0, id(&pool, "Spirit"));
    opp_attacks(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[1].slots[0].damage, 10);
    let mut g = duel(&pool, "Wall", "Hitter");
    put(&mut g, 0, id(&pool, "Spirit"));
    opp_attacks(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[1].slots[0].damage, 0, "not a Darkness Pokémon");
    // a ko_only Tool: only when the holder is Knocked Out
    let mut g = duel(&pool, "Tiny", "Hitter");
    put(&mut g, 0, id(&pool, "Wall"));
    tool(&pool, &mut g, 0, 0, "Amulet");
    opp_attacks(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[0].hand.len(), 2, "drew 2 before the Knock Out was processed");
    let mut g = duel(&pool, "Wall", "Hitter");
    tool(&pool, &mut g, 0, 0, "Amulet");
    opp_attacks(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[0].hand.len(), 1, "not Knocked Out: only the turn's draw");
}

#[test]
fn f37_damage_memory_heal_and_ko_by_this_attack() {
    let pool = pool();
    let mut g = duel(&pool, "Wall", "Hitter");
    opp_attacks(&pool, &mut g, 0, &[]); // turn 4: 100 to my Wall
    assert_eq!(g.turn, 5);
    assert_eq!(g.count(&pool, 0, 0, &Count::DamageTakenLastTurn), 10);
    pass(&pool, &mut g);
    pass(&pool, &mut g);
    assert_eq!(g.count(&pool, 0, 0, &Count::DamageTakenLastTurn), 0, "not attacked during the last turn");
    // heal the damage done to the opponent's Active
    let mut g = duel(&pool, "Leech", "Weakling");
    g.p[0].slots[0].damage = 50;
    attack_with(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[0].slots[0].damage, 20);
    // Critical Slash: Protect only after a KO by this attack
    let mut g = duel(&pool, "Golis", "Tiny");
    put(&mut g, 1, id(&pool, "Wall"));
    attack_with(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[0].slots[0].shield_turn, 4);
    let mut g = duel(&pool, "Golis", "Wall");
    attack_with(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[0].slots[0].shield_turn, 0);
}

// ================================================================== F38

#[test]
fn f38_poison_amounts() {
    let pool = pool();
    let mut g = duel(&pool, "Ariados", "Wall");
    attack_with(&pool, &mut g, 0, &[]); // Checkup after my turn: 4 counters
    assert_eq!(g.p[1].slots[0].damage, 40);
    pass(&pool, &mut g); // their Checkup: 4 more
    assert_eq!(g.p[1].slots[0].damage, 80);
    attack_with(&pool, &mut g, 1, &[]); // a normal Poisoning replaces the amount
    assert_eq!(g.p[1].slots[0].damage, 90);
}

#[test]
fn f38_extra_checkup_counters() {
    let pool = pool();
    // Perilous Jungle + Pecharunt (Active): a non-Darkness Poisoned Active takes 1 + 2 + 5
    let mut g = duel(&pool, "Pecha", "Wall");
    g.stadium = id(&pool, "Jungle");
    attack_with(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[1].slots[0].damage, 80);
    let mut g = duel(&pool, "Pecha", "DarkMon");
    g.stadium = id(&pool, "Jungle");
    attack_with(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[1].slots[0].damage, 60, "Darkness: no Jungle counters");
    // Pecharunt on the Bench: no extra
    let mut g = duel(&pool, "Ariados", "Wall");
    put(&mut g, 0, id(&pool, "Pecha"));
    attack_with(&pool, &mut g, 1, &[]);
    assert_eq!(g.p[1].slots[0].damage, 10);
}

#[test]
fn f38_froslass_per_copy_and_prevention() {
    let pool = pool();
    let (ab, sneak) = (id(&pool, "AbPlain"), id(&pool, "Sneak"));
    let mut g = duel(&pool, "Frosl", "AbPlain");
    put(&mut g, 0, id(&pool, "Frosl"));
    let mine = put(&mut g, 0, ab);
    let s = put(&mut g, 1, sneak);
    let b = put(&mut g, 1, ab);
    attack_with(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[1].slots[0].damage, 20, "2 Froslass: 2 counters");
    assert_eq!(g.p[1].slots[s].damage, 0, "Hide 'n' Sneak (T7, T12)");
    assert_eq!(g.p[1].slots[b].damage, 20);
    assert_eq!(g.p[0].slots[mine].damage, 20, "my own Pokémon with an Ability too");
    assert_eq!((g.p[0].slots[0].damage, g.p[0].slots[1].damage), (0, 0), "except any Froslass");
    // Battle Cage: none on the opponent's Bench, my own Bench still
    let mut g = duel(&pool, "Frosl", "AbPlain");
    g.stadium = id(&pool, "Battle Cage");
    let mine = put(&mut g, 0, ab);
    let b = put(&mut g, 1, ab);
    attack_with(&pool, &mut g, 0, &[]);
    assert_eq!((g.p[1].slots[0].damage, g.p[1].slots[b].damage, g.p[0].slots[mine].damage), (10, 0, 10));
}

#[test]
fn f38_status_choose() {
    let pool = pool();
    let mut g = duel(&pool, "Painter", "Wall");
    g.step(&pool, Action::Attack(0));
    assert!(matches!(g.phase, Phase::Choose(0)));
    assert_eq!(legal(&pool, &g).len(), 5);
    g.step(&pool, Action::PickOpt(3)); // Paralyzed
    assert_eq!(g.p[1].status, PARA);
}

// ================================================================== F53

#[test]
fn f53_backtrack_badge_reflip() {
    let pool = pool();
    assert!(pool.feat.reflip);
    let mut g = duel(&pool, "Flipper", "Wall");
    tool(&pool, &mut g, 0, 0, "Badge");
    g.step(&pool, Action::Attack(0));
    assert!(matches!(g.phase, Phase::Choose(0)), "the re-flip YesNo");
    g.step(&pool, Action::PickOpt(1));
    // once per turn: the second result stands
    assert!(!matches!(g.phase, Phase::Choose(0)));
    let d = g.p[1].slots[0].damage;
    assert!(d == 0 || d == 100);
    assert_eq!(g.p[0].reflip_turn, 3);
    // declining keeps the first result
    let mut g = duel(&pool, "Flipper", "Wall");
    tool(&pool, &mut g, 0, 0, "Badge");
    g.step(&pool, Action::Attack(0));
    g.step(&pool, Action::PickOpt(0));
    assert!(!matches!(g.phase, Phase::Choose(0)));
    // a non-Colorless holder: no re-flip
    let mut g = duel(&pool, "FlipperF", "Wall");
    tool(&pool, &mut g, 0, 0, "Badge");
    g.step(&pool, Action::Attack(0));
    assert!(!matches!(g.phase, Phase::Choose(0)));
}

// ================================================================== §7 rules: damage counters vs damage

#[test]
fn r7_t1_t4_counters_ignore_weakness_resistance_boosts_and_reductions() {
    let pool = pool();
    for def in ["Weakling", "Resist"] {
        let mut g = duel(&pool, "Ghost", def);
        attack_with(&pool, &mut g, 1, &[]);
        assert_eq!(g.p[1].slots[0].damage, 30, "{def}");
    }
    // T3: +damage of the attacker; T4: reductions of the defender
    let mut g = duel(&pool, "Ghost", "Reducer");
    tool(&pool, &mut g, 0, 0, "Plus30");
    put(&mut g, 0, id(&pool, "Garg"));
    g.p[0].bonuses[0] = Bonus { amount: 30, vs_ex: false, etype: 255, no_rule_box: false };
    g.p[0].n_bonus = 1;
    g.p[1].slots[0].reduce_turn = 3;
    g.p[1].slots[0].reduce_amt = 50;
    g.stadium = id(&pool, "Full Metal Lab");
    attack_with(&pool, &mut g, 1, &[]);
    assert_eq!(g.p[1].slots[0].damage, 30);
    // the same set-up does change an attack's damage
    let mut g = duel(&pool, "Ghost", "Reducer");
    tool(&pool, &mut g, 0, 0, "Plus30");
    attack_with(&pool, &mut g, 3, &[]);
    assert_eq!(g.p[1].slots[0].damage, (40 + 30) * 2 - 30);
}

#[test]
fn r7_t5_damage_only_protection_doesnt_stop_counters() {
    let pool = pool();
    // T5a: a Benched Tera can get counters, but not snipe damage
    let mut g = duel(&pool, "Ghost", "Wall");
    let t = put(&mut g, 1, id(&pool, "TeraMon"));
    attack_with(&pool, &mut g, 2, &[]);
    assert_eq!(g.p[1].slots[t].damage, 30);
    let mut g = duel(&pool, "Sniper", "Wall");
    put(&mut g, 1, id(&pool, "TeraMon"));
    attack_with(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[1].slots[1].damage, 0);
    // T5b: Flower Curtain is damage-only
    let mut g = duel(&pool, "Ghost", "Shay");
    let w = put(&mut g, 1, id(&pool, "Wall"));
    attack_with(&pool, &mut g, 2, &[]);
    assert_eq!(g.p[1].slots[w].damage, 30);
    // T5c: a damage-only Shield
    let mut g = duel(&pool, "Ghost", "Wall");
    g.p[1].slots[0].shield_turn = 3;
    g.p[1].slots[0].shield_flags = sh::DMG;
    attack_with(&pool, &mut g, 1, &[]);
    assert_eq!(g.p[1].slots[0].damage, 30);
    // T5d: Dig / Protect = damage and effects of attacks: no counters from an attack, but from an Ability
    let mut g = duel(&pool, "Ghost", "Wall");
    g.p[1].slots[0].shield_turn = 3;
    g.p[1].slots[0].shield_flags = sh::DMG | sh::FX;
    attack_with(&pool, &mut g, 1, &[]);
    assert_eq!(g.p[1].slots[0].damage, 0);
    let mut g = duel(&pool, "Cursed", "Wall");
    g.p[1].slots[0].shield_turn = 3;
    g.p[1].slots[0].shield_flags = sh::DMG | sh::FX;
    g.step(&pool, Action::Ability(0));
    assert_eq!(g.p[1].slots[0].damage, 30);
}

#[test]
fn r7_t6_t7_mist_rocky_hide_n_sneak() {
    let pool = pool();
    let mist = id(&pool, "Mist Energy");
    // T6a / T6b
    let mut g = duel(&pool, "Ghost", "Wall");
    attach(&pool, &mut g, 1, 0, mist);
    attack_with(&pool, &mut g, 1, &[]);
    assert_eq!(g.p[1].slots[0].damage, 0);
    let mut g = duel(&pool, "Cursed", "Wall");
    attach(&pool, &mut g, 1, 0, mist);
    g.step(&pool, Action::Ability(0));
    assert_eq!(g.p[1].slots[0].damage, 30);
    // T6c: Rocky Fighting Energy only on a Fighting holder
    for (def, want) in [("Garg", 0u16), ("Wall", 30)] {
        let mut g = duel(&pool, "Ghost", def);
        attach(&pool, &mut g, 1, 0, id(&pool, "Rocky Energy"));
        attack_with(&pool, &mut g, 1, &[]);
        assert_eq!(g.p[1].slots[0].damage, want, "{def}");
    }
    // T7: Hide 'n' Sneak stops both
    let mut g = duel(&pool, "Ghost", "Sneak");
    attack_with(&pool, &mut g, 1, &[]);
    assert_eq!(g.p[1].slots[0].damage, 0);
    let mut g = duel(&pool, "Cursed", "Sneak");
    assert!(!legal(&pool, &g).contains(&Action::Ability(0)) || {
        g.step(&pool, Action::Ability(0));
        g.p[1].slots[0].damage == 0
    });
}

#[test]
fn r7_t8_t9_battle_cage_and_moving_counters() {
    let pool = pool();
    let cage = id(&pool, "Battle Cage");
    // T8a: no Bench counters from attacks or Abilities; the Active still
    let mut g = duel(&pool, "Ghost", "Wall");
    g.stadium = cage;
    put(&mut g, 1, id(&pool, "Wall"));
    attack_with(&pool, &mut g, 2, &[]);
    assert_eq!(g.p[1].slots[1].damage, 0);
    let mut g = duel(&pool, "Cursed", "Wall");
    g.stadium = cage;
    put(&mut g, 1, id(&pool, "Wall"));
    g.step(&pool, Action::Ability(0));
    assert_eq!((g.p[1].slots[0].damage, g.p[1].slots[1].damage), (30, 0), "only the Active was legal");
    // T8b: Bench damage is not stopped
    let mut g = duel(&pool, "Sniper", "Wall");
    g.stadium = cage;
    put(&mut g, 1, id(&pool, "Wall"));
    attack_with(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[1].slots[1].damage, 30);
    // T9a: moving counters onto a Pokémon is an effect: not onto Hide 'n' Sneak
    let mut g = duel(&pool, "Munki", "Sneak");
    put(&mut g, 1, id(&pool, "Wall"));
    put(&mut g, 1, id(&pool, "Wall"));
    g.p[0].slots[0].damage = 30;
    g.step(&pool, Action::Ability(0));
    assert_eq!(legal(&pool, &g), vec![opp(1), opp(2)], "the source (my only damaged Pokémon) settled; Sneak is no destination");
    // T9b: Battle Cage blocks a Benched destination (only the Active is left: settled)
    let mut g = duel(&pool, "Munki", "Wall");
    g.stadium = cage;
    put(&mut g, 1, id(&pool, "Wall"));
    g.p[0].slots[0].damage = 30;
    g.step(&pool, Action::Ability(0));
    while matches!(g.phase, Phase::Choose(_)) {
        let l = legal(&pool, &g);
        assert!(!l.contains(&opp(1)), "{l:?}");
        g.step(&pool, *l.iter().filter(|a| !matches!(a, Action::StopPick)).last().unwrap());
    }
    assert_eq!((g.p[1].slots[0].damage, g.p[1].slots[1].damage), (30, 0));
}

#[test]
fn r7_t10_checkup_counters_are_not_attack_effects() {
    let pool = pool();
    let mut g = duel(&pool, "Wall", "Wall");
    attach(&pool, &mut g, 1, 0, id(&pool, "Mist Energy"));
    g.p[1].status = POISON | BURN;
    pass(&pool, &mut g);
    assert_eq!(g.p[1].slots[0].damage, 30);
    // T10b: inflicting the condition is an effect of the attack
    let mut g = duel(&pool, "Ariados", "Wall");
    attach(&pool, &mut g, 1, 0, id(&pool, "Mist Energy"));
    attack_with(&pool, &mut g, 1, &[]);
    assert_eq!((g.p[1].status, g.p[1].slots[0].damage), (0, 0));
}

#[test]
fn r7_t11_knock_out_is_an_effect_not_damage() {
    let pool = pool();
    let mist = id(&pool, "Mist Energy");
    let mut g = duel(&pool, "Eye", "Wall");
    put(&mut g, 1, id(&pool, "Wall"));
    attach(&pool, &mut g, 1, 0, mist);
    attack_with(&pool, &mut g, 0, &[]);
    assert_eq!(g.p[1].slots[0].damage, 0, "T11a: Mist Energy");
    // T11b: damage-only protection and survival don't help
    for def in ["Immune", "Survivor", "Wall"] {
        let mut g = duel(&pool, "Eye", def);
        put(&mut g, 1, id(&pool, "Wall"));
        if def == "Wall" {
            g.p[1].slots[0].shield_turn = 3;
            g.p[1].slots[0].shield_flags = sh::DMG;
        }
        let prizes = g.p[0].prizes.len();
        attack_with(&pool, &mut g, 0, &[]);
        assert_eq!(g.p[0].prizes.len(), prizes - 1, "{def}: Knocked Out, a Prize taken");
    }
}

#[test]
fn r7_t13_t14_counters_dont_trigger_on_damaged_or_hit_memory() {
    let pool = pool();
    let mut g = duel(&pool, "Ghost", "Wall");
    tool(&pool, &mut g, 1, 0, "Helmet");
    attack_with(&pool, &mut g, 1, &[]);
    assert_eq!(g.p[0].slots[0].damage, 0, "T13: counters don't trigger the Helmet");
    assert_ne!(g.p[1].slots[0].atk_hit_turn, 3, "T14");
    assert_eq!(g.p[1].slots[0].dm_taken_turn, 0, "not damage taken");
    let mut g = duel(&pool, "Ghost", "Wall");
    tool(&pool, &mut g, 1, 0, "Helmet");
    attack_with(&pool, &mut g, 3, &[]);
    assert_eq!(g.p[0].slots[0].damage, 40, "the attack's damage does");
}

// ================================================================== real pool

#[test]
fn r5p2_real_pool_cards() {
    let Some(pool) = real() else { return };
    // the cards P2 made exact (data/coverage.json, written by tools/build_pool.py)
    let cov: serde_json::Value = serde_json::from_str(&std::fs::read_to_string("data/coverage.json").unwrap()).unwrap();
    let bad: Vec<String> = [
        "sv8-28", "sv6-83", "sv5-41", "sv5-118", "sv9-21", "sv9-69", "sv8-106", "me55-64", "sv8pt5-23", "sv7-44", "sv10-146", "svp-129", "dlr-59", "sv10-96",
        "me1-24", "me55-4", "sv8-156", "me5-45", "sv8-69", "me1-87", "sv9-37", "Full Metal Lab", "Perilous Jungle", "Shadowy Darkness Energy", "Granite Cave",
        "Deluxe Bomb", "Tremendous Bomb", "Amulet of Hope", "Adversity Policy",
    ]
    .iter()
    .map(|k| pool.card(id(&pool, k)).key.clone())
    .filter(|k| cov["status"][k.as_str()].as_str() != Some("exact"))
    .collect();
    assert!(bad.is_empty(), "not exact: {bad:?}");
    for k in ["sv8-28", "sv9-69"] {
        assert!(!pool.card(id(&pool, k)).stronger, "{k}");
    }
    assert!(pool.feat.dmg_mod && pool.feat.checkup_mod && pool.feat.stack_dedup && pool.feat.ptypes && pool.feat.reflip && pool.feat.hp_all);
    // "doesn't stack" is read from the printed text (14 Standard cards)
    let n = pool.cards.iter().filter(|c| c.ability.as_ref().map_or(false, |a| a.no_stack)).count();
    assert!(n >= 10, "{n}");
}

// ================================================================== fuzz

#[test]
fn r5p2_choice_fuzz_and_bots() {
    use ptcg::bots::{play_game, AgentKind};
    use ptcg::deck;
    use ptcg::rng::Rng;
    let pool = pool();
    let mut rng = Rng::new(5252);
    let mut list = ActList::new();
    for gi in 0..1500u64 {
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
            let a = list.a[rng.below(list.n as u32) as usize];
            g.step(&pool, a);
            for q in 0..2 {
                assert_eq!(g.card_count(q), 60, "game {gi} step {steps} after {a:?}");
            }
            steps += 1;
            assert!(steps < 20000);
        }
    }
    // the real pool with random decks (every newly exact card can show up)
    if let Some(real) = real() {
        for gi in 0..400u64 {
            let d0 = deck::random_deck(&real, &mut rng);
            let d1 = deck::random_deck(&real, &mut rng);
            let mut g = Game::new(&real, &d0, &d1, gi);
            let mut steps = 0u64;
            while !g.is_over() {
                g.legal(&real, &mut list);
                assert!(list.n > 0, "no legal moves in {:?} {:?}", g.phase, g.choice.kind);
                let a = list.a[rng.below(list.n as u32) as usize];
                g.step(&real, a);
                steps += 1;
                assert!(steps < 20000);
            }
        }
    }
    for gi in 0..150u64 {
        let d0 = deck::random_deck(&pool, &mut rng);
        let d1 = deck::random_deck(&pool, &mut rng);
        let mut x = AgentKind::Heuristic.make(gi);
        let mut y = AgentKind::parse("greedy:1").unwrap().make(gi + 1);
        let r = play_game(&pool, &d0, &d1, x.as_mut(), y.as_mut(), gi);
        assert!(r.turns > 0);
    }
}

