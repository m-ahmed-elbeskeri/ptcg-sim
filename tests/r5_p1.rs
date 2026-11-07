//! Round 5, package P1 (FEATURES_R5.md F31 extended filters, F32 count expressions, F57a bindings API).
//! Synthetic pool `SYN5_P1`, plus real-pool checks of the re-encoded cards.

use ptcg::cards::*;
use ptcg::rng::Rng;
use ptcg::state::*;

const SYN5_P1: &str = r#"[
 {"name":"Wall","kind":"Pokemon","hp":300,"type":"Water","retreat":1,"attacks":[{"name":"Tap","cost":[],"damage":10}]},
 {"name":"Heavy","kind":"Pokemon","hp":300,"type":"Water","retreat":3,"attacks":[{"name":"Tap","cost":[],"damage":10}]},
 {"name":"Free","kind":"Pokemon","hp":300,"type":"Water","retreat":0,"resistance":"Fighting","attacks":[{"name":"Tap","cost":[],"damage":10}]},
 {"name":"Small","kind":"Pokemon","hp":100,"type":"Water","retreat":1,"attacks":[{"name":"Tap","cost":[],"damage":10}]},
 {"name":"Zap","kind":"Pokemon","hp":100,"type":"Lightning","attacks":[{"name":"Round","cost":[],"damage":10}]},
 {"name":"Fire Energy","kind":"Energy","basic":true,"provides":["Fire"]},
 {"name":"Grass Energy","kind":"Energy","basic":true,"provides":["Grass"]},
 {"name":"Water Energy","kind":"Energy","basic":true,"provides":["Water"]},
 {"name":"Spec","kind":"Energy","provides":["Colorless"]},
 {"name":"Belt","kind":"Tool","effects":[]},
 {"name":"Kofu","kind":"Supporter","effects":[]},
 {"name":"Okidogi","kind":"Pokemon","hp":250,"type":"Darkness","attacks":[{"name":"Chain-Crazed","cost":[],"damage":130,"effects":[
    {"op":"SkipUnless","cond":{"c":"SelfMatch","filter":{"status":["Poisoned"]}},"n":1},{"op":"BonusDamage","amount":130}]}]},
 {"name":"Fangs","kind":"Pokemon","hp":200,"type":"Fighting","attacks":[{"name":"Proud Fangs","cost":[],"damage":30,"effects":[
    {"op":"SkipUnless","cond":{"c":"BenchHas","n":1,"filter":{"damaged":true}},"n":1},{"op":"BonusDamage","amount":90}]}]},
 {"name":"Bullet","kind":"Pokemon","hp":200,"type":"Grass","attacks":[{"name":"Magical Bullet","cost":[],"damage":10,"effects":[{"op":"Snipe","amount":120,"filter":{"damaged":true}}]}]},
 {"name":"Lowhp","kind":"Pokemon","hp":200,"type":"Grass","attacks":[{"name":"Pick Off","cost":[],"damage":0,"effects":[{"op":"Snipe","amount":10,"filter":{"hp_left_le":90}}]}]},
 {"name":"Axe","kind":"Pokemon","hp":200,"type":"Fighting","attacks":[{"name":"Bring Down the Axe","cost":[],"damage":0,"effects":[
    {"op":"SkipUnless","cond":{"c":"OppActiveMatch","filter":{"has_card":{"kind":"SpecialEnergy"}}},"n":1},{"op":"KnockOut","where":"OppActive"}]}]},
 {"name":"Roar","kind":"Pokemon","hp":200,"type":"Water","attacks":[{"name":"Catharsis Roar","cost":[],"damage":10,"effects":[
    {"op":"SkipUnless","cond":{"c":"OppActiveMatch","filter":{"status":[]}},"n":1},{"op":"BonusDamage","amount":100}]}]},
 {"name":"Gimmi","kind":"Pokemon","hp":70,"type":"Metal","attacks":[]},
 {"name":"Ghold","kind":"Pokemon","stage":1,"from":"Gimmi","hp":150,"type":"Metal","attacks":[{"name":"Strike It Rich","cost":[],"damage":30,"effects":[
    {"op":"SkipUnless","cond":{"c":"SelfMatch","filter":{"evolved_this_turn":true}},"n":1},{"op":"BonusDamage","amount":90}]}]},
 {"name":"Ghold2","kind":"Pokemon","stage":2,"from":"Ghold","hp":150,"type":"Metal","attacks":[{"name":"Upper Spark","cost":[],"damage":30,"effects":[
    {"op":"SkipUnless","cond":{"c":"SelfMatch","filter":{"evolved_this_turn":true}},"n":1},{"op":"BonusDamage","amount":90}]}]},
 {"name":"Love Ball","kind":"Item","effects":[{"op":"Search","n":1,"filter":{"kind":"Pokemon","name_in_play":"Opp"}}]},
 {"name":"Chirp Ball","kind":"Item","effects":[{"op":"Search","n":2,"filter":{"kind":"Pokemon","resistance":"Fighting"}}]},
 {"name":"Arbok","kind":"Pokemon","hp":120,"type":"Darkness","attacks":[],
    "ability":{"name":"Potent Glare","trigger":"Passive","effects":[{"op":"PassiveOppCantPlay","filter":{"kind":"Pokemon","has_ability":true,"not_owner":"Team Rocket"},"active_only":true}]}},
 {"name":"Abil","kind":"Pokemon","hp":60,"type":"Colorless","attacks":[],"ability":{"name":"Nap","trigger":"Passive","effects":[]}},
 {"name":"Team Rocket's Abil","kind":"Pokemon","hp":60,"type":"Colorless","attacks":[],"ability":{"name":"Nap2","trigger":"Passive","effects":[]}},
 {"name":"Tinkaton","kind":"Pokemon","hp":160,"type":"Metal","attacks":[{"name":"Windup Swing","cost":[],"damage":240,"effects":[
    {"op":"CountX","count":{"k":"EnergyUnits","side":"Opp","where":"Active"}},{"op":"PerX","per":-60}]}]},
 {"name":"Sylveon","kind":"Pokemon","hp":270,"type":"Psychic","attacks":[{"name":"Colorful Harmony","cost":[],"damage":0,"effects":[
    {"op":"CountX","count":{"k":"EnergyTypes","where":"All","basic_only":true}},{"op":"PerX","per":50}]}]},
 {"name":"Ariados","kind":"Pokemon","hp":100,"type":"Grass","attacks":[{"name":"String Bind","cost":[],"damage":10,"effects":[
    {"op":"CountX","count":{"k":"Retreat","side":"Opp","where":"Active"}},{"op":"PerX","per":30}]}]},
 {"name":"Incin","kind":"Pokemon","hp":320,"type":"Fire","attacks":[{"name":"Blaze Blast","cost":["Fire","Colorless","Colorless","Colorless"],"damage":240}],
    "ability":{"name":"Hustle Play","trigger":"Passive","effects":[{"op":"CostLess","n":1,"per":{"k":"Bench","side":"Opp"}}]}},
 {"name":"Crab","kind":"Pokemon","hp":160,"type":"Water","attacks":[{"name":"Haymaker","cost":["Water","Colorless","Colorless"],"damage":250}],
    "ability":{"name":"Food Prep","trigger":"Passive","effects":[{"op":"CostLess","n":1,"per":{"k":"Discard","filter":{"name":"Kofu"}}}]}},
 {"name":"Decid","kind":"Pokemon","hp":320,"type":"Grass","attacks":[{"name":"Crushing Arrow","cost":["Grass","Colorless","Colorless","Colorless"],"damage":240}],
    "ability":{"name":"Sniper's Eye","trigger":"Passive","effects":[{"op":"Require","cond":{"c":"Cmp","a":{"k":"Hand","side":"Opp"},"op":"Eq","b":4}},{"op":"CostLess","n":99}]}},
 {"name":"Heavy Stadium","kind":"Stadium","effects":[{"op":"StadiumCost","delta":2}]},
 {"name":"Root","kind":"Pokemon","hp":60,"type":"Colorless","attacks":[],
    "ability":{"name":"Primal Root","trigger":"Passive","effects":[{"op":"Require","cond":{"c":"SelfActive"}},{"op":"PassiveOppCost","delta":1,"filter":{"stage":0}}]}},
 {"name":"Boulder","kind":"Pokemon","hp":140,"type":"Psychic","attacks":[{"name":"Adjusted Horn","cost":[],"damage":170,"effects":[
    {"op":"FailUnless","cond":{"c":"Cmp","a":{"k":"Hand"},"op":"Eq","b":{"k":"Hand","side":"Opp"}}}]}]},
 {"name":"Tyrant","kind":"Pokemon","hp":200,"type":"Fighting","attacks":[{"name":"Wreak Havoc","cost":[],"damage":10,"effects":[
    {"op":"CoinCount","until_tails":true},{"op":"MillOpp","n":1,"per_x":true}]}]},
 {"name":"Heli","kind":"Pokemon","hp":110,"type":"Lightning","attacks":[{"name":"Powerful Bolt","cost":[],"damage":0,"effects":[
    {"op":"CoinCount","flips":{"k":"EnergyUnits","where":"Self"}},{"op":"PerX","per":10}]}]},
 {"name":"Hypno","kind":"Pokemon","hp":110,"type":"Psychic","attacks":[{"name":"Bench Manipulation","cost":[],"damage":0,"effects":[
    {"op":"CoinCount","who":"Opp","count":"Tails","flips":{"k":"Bench","side":"Opp"}},{"op":"PerX","per":10}]}]},
 {"name":"Craw","kind":"Pokemon","hp":130,"type":"Darkness","attacks":[{"name":"Cutting Riposte","cost":["Darkness","Darkness","Colorless"],"damage":130,
    "cost_if":{"cond":{"c":"SelfDamaged"},"cost":["Darkness"]}}]},
 {"name":"Magcargo","kind":"Pokemon","hp":270,"type":"Fire","attacks":[{"name":"Ground Burn","cost":[],"damage":140,"effects":[
    {"op":"MillBoth","n":1,"count":{"kind":"Energy"}},{"op":"PerX","per":140}]}]},
 {"name":"Summer","kind":"Pokemon","hp":110,"type":"Grass","attacks":[{"name":"Barrage","cost":[],"damage":0,"effects":[
    {"op":"CountX","count":{"k":"Sum","of":[{"k":"EnergyUnits","where":"Active"},{"k":"EnergyUnits","side":"Opp","where":"Active"},2]}},{"op":"PerX","per":10}]}]},
 {"name":"Settle","kind":"Pokemon","hp":110,"type":"Fighting","attacks":[{"name":"Settle the Score","cost":[],"damage":80,"effects":[
    {"op":"CountX","count":{"k":"PrizesTakenLastTurn","side":"Opp"}},{"op":"PerX","per":60}]}]},
 {"name":"Muk","kind":"Pokemon","hp":130,"type":"Darkness","attacks":[{"name":"Hazardous Venom","cost":[],"damage":0,"effects":[
    {"op":"CountX","count":{"k":"Statuses","side":"Opp","where":"Active"}},{"op":"PerX","per":100}]}]},
 {"name":"Wiggly","kind":"Pokemon","hp":130,"type":"Colorless","attacks":[{"name":"Round","cost":[],"damage":0,"effects":[
    {"op":"CountX","count":{"k":"InPlay","filter":{"attack":"Round"}}},{"op":"PerX","per":40}]}]},
 {"name":"Alcremie","kind":"Pokemon","hp":110,"type":"Psychic","attacks":[{"name":"Colorful Confection","cost":[],"damage":0,"effects":[
    {"op":"Search","n":5,"filter":{"kind":"Pokemon","type_attached":"Self"}}]}]},
 {"name":"Mime","kind":"Pokemon","hp":70,"type":"Psychic","attacks":[{"name":"Mimic","cost":[],"damage":0,"effects":[
    {"op":"CountX","count":{"k":"Hand","side":"Opp","reveal":true}},{"op":"ShuffleHandDraw","n":0},{"op":"DrawX","per":1}]}]},
 {"name":"Lava","kind":"Pokemon","hp":130,"type":"Fire","attacks":[{"name":"Lava Wall","cost":[],"damage":0,"effects":[{"op":"Shield","damage":true,"attacker":{"status":["Burned"]}}]}]}
]"#;

fn pool() -> Pool {
    Pool::from_json(SYN5_P1).unwrap()
}

fn id(pool: &Pool, s: &str) -> u16 {
    pool.id(s).unwrap_or_else(|| panic!("no card {s}"))
}

/// Turn-3 main phase for player 0, empty zones, no Pokémon in play.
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

fn duel(pool: &Pool, mine: &str, theirs: &str) -> Game {
    let mut g = blank(pool);
    put(&mut g, 0, id(pool, mine));
    put(&mut g, 1, id(pool, theirs));
    g
}

/// Attack 0 with the Active; answer every decision with its first non-StopPick answer.
fn hit(pool: &Pool, g: &mut Game) {
    assert!(legal(pool, g).contains(&Action::Attack(0)), "attack not legal: {:?}", legal(pool, g));
    g.step(pool, Action::Attack(0));
    let mut guard = 0;
    while let Phase::Choose(_) = g.phase {
        let l = legal(pool, g);
        let a = *l.iter().find(|a| !matches!(a, Action::StopPick)).unwrap_or(&l[0]);
        g.step(pool, a);
        guard += 1;
        assert!(guard < 50);
    }
}

fn dmg_after(pool: &Pool, g: &Game) -> u16 {
    let mut g = *g;
    hit(pool, &mut g);
    g.p[1].slots[0].damage
}

// ------------------------------------------------------------------ F31 filters / conds

#[test]
fn r5p1_okidogi_only_while_poisoned() {
    let pool = pool();
    let mut g = duel(&pool, "Okidogi", "Wall");
    assert_eq!(dmg_after(&pool, &g), 130);
    g.p[0].status = BURN;
    assert_eq!(dmg_after(&pool, &g), 130, "Burned alone: no bonus");
    g.p[0].status = BURN | POISON;
    assert_eq!(dmg_after(&pool, &g), 260);
}

#[test]
fn r5p1_bench_damaged_conditions_and_snipe_filters() {
    let pool = pool();
    let mut g = duel(&pool, "Fangs", "Wall");
    let b = put(&mut g, 0, id(&pool, "Wall"));
    assert_eq!(dmg_after(&pool, &g), 30);
    g.p[0].slots[b].damage = 10;
    assert_eq!(dmg_after(&pool, &g), 120);
    // Magical Bullet: only damaged Benched Pokémon are offered
    let mut g = duel(&pool, "Bullet", "Wall");
    put(&mut g, 1, id(&pool, "Wall"));
    put(&mut g, 1, id(&pool, "Wall"));
    let d2 = put(&mut g, 1, id(&pool, "Wall"));
    g.p[1].slots[d2].damage = 20;
    let mut h = g;
    hit(&pool, &mut h);
    assert_eq!(h.p[1].slots[d2].damage, 140, "the single damaged target is hit");
    assert_eq!(h.p[1].slots[1].damage + h.p[1].slots[2].damage, 0);
    // hp_left_le 90: a 100-HP Pokémon with 2 counters (80 left) is offered, a full 100-HP one is not
    let mut g = duel(&pool, "Lowhp", "Wall");
    put(&mut g, 1, id(&pool, "Small"));
    let s2 = put(&mut g, 1, id(&pool, "Small"));
    g.p[1].slots[s2].damage = 20;
    hit(&pool, &mut g);
    assert_eq!(g.p[1].slots[1].damage, 0);
    assert_eq!(g.p[1].slots[s2].damage, 30);
}

#[test]
fn r5p1_opp_active_match_has_card_and_status() {
    let pool = pool();
    let mut g = duel(&pool, "Axe", "Wall");
    attach(&pool, &mut g, 1, 0, id(&pool, "Water Energy"));
    let mut h = g;
    hit(&pool, &mut h);
    assert_eq!(h.p[1].slots[0].damage, 0, "Basic Energy only: no KO");
    attach(&pool, &mut g, 1, 0, id(&pool, "Spec"));
    put(&mut g, 1, id(&pool, "Small"));
    hit(&pool, &mut g);
    assert_eq!(g.p[0].prizes.len(), 5, "Special Energy: Knocked Out, a Prize taken");
    let mut g = duel(&pool, "Roar", "Wall");
    assert_eq!(dmg_after(&pool, &g), 10);
    g.p[1].status = CONF;
    assert_eq!(dmg_after(&pool, &g), 110, "any Special Condition");
}

#[test]
fn r5p1_evolved_this_turn_from_its_pre_evolution() {
    let pool = pool();
    let mut g = duel(&pool, "Gimmi", "Wall");
    {
        let sl = &mut g.p[0].slots[0];
        sl.stack[1] = id(&pool, "Ghold");
        sl.depth = 2;
        sl.entered = g.turn;
    }
    assert_eq!(dmg_after(&pool, &g), 120);
    g.p[0].slots[0].entered = g.turn - 2;
    assert_eq!(dmg_after(&pool, &g), 30, "evolved on an earlier turn");
    // a Stage 2 put straight onto the Basic (Rare Candy) did not evolve from its Stage 1
    let mut g = duel(&pool, "Gimmi", "Wall");
    {
        let sl = &mut g.p[0].slots[0];
        sl.stack[1] = id(&pool, "Ghold2");
        sl.depth = 2;
        sl.entered = g.turn;
    }
    assert_eq!(dmg_after(&pool, &g), 30);
}

#[test]
fn r5p1_love_ball_and_resistance_search() {
    let pool = pool();
    let mut g = duel(&pool, "Wall", "Zap");
    g.p[0].deck.clear();
    for n in ["Wall", "Small", "Zap", "Free"] {
        g.p[0].deck.push(id(&pool, n));
    }
    g.p[0].hand.push(id(&pool, "Love Ball"));
    g.p[0].hand.push(id(&pool, "Chirp Ball"));
    let mut h = g;
    h.step(&pool, Action::Trainer(0, 0));
    if let Phase::Choose(_) = h.phase {
        let l = legal(&pool, &h);
        assert!(l.contains(&Action::Pick(id(&pool, "Zap"))) && !l.contains(&Action::Pick(id(&pool, "Wall"))), "{l:?}");
        h.step(&pool, Action::Pick(id(&pool, "Zap")));
    }
    assert!(h.p[0].hand.as_slice().contains(&id(&pool, "Zap")));
    // Fighting Resistance
    let mut h = g;
    h.step(&pool, Action::Trainer(1, 0));
    if let Phase::Choose(_) = h.phase {
        let l = legal(&pool, &h);
        assert!(l.contains(&Action::Pick(id(&pool, "Free"))) && !l.contains(&Action::Pick(id(&pool, "Small"))), "{l:?}");
        h.step(&pool, Action::Pick(id(&pool, "Free")));
    }
    assert!(h.p[0].hand.as_slice().contains(&id(&pool, "Free")));
}

#[test]
fn r5p1_arbok_blocks_non_team_rocket_abilities() {
    let pool = pool();
    let mut g = duel(&pool, "Wall", "Arbok");
    for n in ["Abil", "Team Rocket's Abil", "Small"] {
        g.p[0].hand.push(id(&pool, n));
    }
    let l = legal(&pool, &g);
    assert!(!l.contains(&Action::PlayBasic(0)), "a Pokémon with an Ability is blocked");
    assert!(l.contains(&Action::PlayBasic(1)) && l.contains(&Action::PlayBasic(2)));
}

#[test]
fn r5p1_type_attached_and_attack_name_filters() {
    let pool = pool();
    let mut g = duel(&pool, "Alcremie", "Wall");
    attach(&pool, &mut g, 0, 0, id(&pool, "Water Energy"));
    g.p[0].deck.clear();
    for n in ["Zap", "Small", "Free"] {
        g.p[0].deck.push(id(&pool, n));
    }
    g.step(&pool, Action::Attack(0));
    let l = legal(&pool, &g);
    assert!(l.contains(&Action::Pick(id(&pool, "Small"))) && !l.contains(&Action::Pick(id(&pool, "Zap"))), "{l:?}");
    // Round: my Pokémon in play with an attack named Round
    let mut g = duel(&pool, "Wiggly", "Wall");
    put(&mut g, 0, id(&pool, "Zap"));
    put(&mut g, 0, id(&pool, "Zap"));
    put(&mut g, 0, id(&pool, "Wall"));
    assert_eq!(dmg_after(&pool, &g), 120, "Wiggly + 2 Zap have Round; Wall has not");
}

#[test]
fn r5p1_lava_wall_shield_against_burned_attackers() {
    let pool = pool();
    let mut g = duel(&pool, "Lava", "Okidogi");
    hit(&pool, &mut g);
    // during the opponent's next turn: only a Burned attacker is shielded against
    let oki = id(&pool, "Okidogi");
    let mut h = g;
    assert_eq!(h.cur, 1, "the attack ended the turn");
    assert!(!h.dmg_shielded(&pool, 0, 0, oki));
    h.p[1].status = BURN;
    assert!(h.dmg_shielded(&pool, 0, 0, oki), "Burned attacker: prevented");
}

// ------------------------------------------------------------------ F32 counts

#[test]
fn r5p1_tinkaton_sylveon_ariados_scalers() {
    let pool = pool();
    let mut g = duel(&pool, "Tinkaton", "Wall");
    for _ in 0..3 {
        attach(&pool, &mut g, 1, 0, id(&pool, "Water Energy"));
    }
    assert_eq!(dmg_after(&pool, &g), 60);
    for _ in 0..2 {
        attach(&pool, &mut g, 1, 0, id(&pool, "Water Energy"));
    }
    assert_eq!(dmg_after(&pool, &g), 0, "never below 0");
    // Sylveon: Grass + Grass + Water on two Pokémon = 2 types (Special Energy is not Basic)
    let mut g = duel(&pool, "Sylveon", "Wall");
    let b = put(&mut g, 0, id(&pool, "Wall"));
    attach(&pool, &mut g, 0, 0, id(&pool, "Grass Energy"));
    attach(&pool, &mut g, 0, b, id(&pool, "Grass Energy"));
    attach(&pool, &mut g, 0, b, id(&pool, "Water Energy"));
    attach(&pool, &mut g, 0, b, id(&pool, "Spec"));
    assert_eq!(dmg_after(&pool, &g), 100);
    // Ariados: 10 + 30 × Retreat Cost 3
    let g = duel(&pool, "Ariados", "Heavy");
    assert_eq!(dmg_after(&pool, &g), 100);
}

#[test]
fn r5p1_cost_scalers_and_ignore_all_colorless() {
    let pool = pool();
    // Incineroar: 1 less per opponent's Benched Pokémon (and the bots' payability check sees it)
    let mut g = duel(&pool, "Incin", "Wall");
    attach(&pool, &mut g, 0, 0, id(&pool, "Fire Energy"));
    assert!(g.attack_missing(&pool, 0, 0, 0) == 3);
    for _ in 0..3 {
        put(&mut g, 1, id(&pool, "Wall"));
    }
    assert_eq!(g.attack_missing(&pool, 0, 0, 0), 0);
    assert!(legal(&pool, &g).contains(&Action::Attack(0)));
    // Crabominable: n × Kofu in the discard pile
    let mut g = duel(&pool, "Crab", "Wall");
    attach(&pool, &mut g, 0, 0, id(&pool, "Water Energy"));
    g.p[0].discard.push(id(&pool, "Kofu"));
    assert_eq!(g.attack_missing(&pool, 0, 0, 0), 1);
    g.p[0].discard.push(id(&pool, "Kofu"));
    assert_eq!(g.attack_missing(&pool, 0, 0, 0), 0);
    // Decidueye: ignore all Colorless (also those a Stadium adds) while the opponent has exactly 4 cards
    let mut g = duel(&pool, "Decid", "Wall");
    attach(&pool, &mut g, 0, 0, id(&pool, "Grass Energy"));
    g.stadium = id(&pool, "Heavy Stadium");
    assert_eq!(g.attack_missing(&pool, 0, 0, 0), 5);
    for _ in 0..4 {
        g.p[1].hand.push(id(&pool, "Wall"));
    }
    assert_eq!(g.attack_missing(&pool, 0, 0, 0), 0);
    g.p[1].hand.push(id(&pool, "Wall"));
    assert_eq!(g.attack_missing(&pool, 0, 0, 0), 5);
}

#[test]
fn r5p1_passive_opp_cost_gap_a() {
    let pool = pool();
    let mut g = duel(&pool, "Crab", "Root");
    attach(&pool, &mut g, 0, 0, id(&pool, "Water Energy"));
    g.p[0].discard.push(id(&pool, "Kofu"));
    g.p[0].discard.push(id(&pool, "Kofu"));
    assert_eq!(g.attack_missing(&pool, 0, 0, 0), 1, "Basic attacker: +1 while the Fossil is Active");
    let mut h = g;
    put(&mut h, 1, id(&pool, "Wall"));
    h.p[1].slots.swap(0, 1);
    assert_eq!(h.attack_missing(&pool, 0, 0, 0), 0, "Benched Fossil: no effect");
}

#[test]
fn r5p1_cost_if_conditional_cost() {
    let pool = pool();
    let mut g = duel(&pool, "Craw", "Wall");
    attach(&pool, &mut g, 0, 0, id(&pool, "Water Energy"));
    assert!(g.attack_missing(&pool, 0, 0, 0) > 0);
    g.p[0].slots[0].ecount[EType::Darkness as usize] += 1;
    g.p[0].slots[0].etotal += 1;
    assert!(g.attack_missing(&pool, 0, 0, 0) > 0);
    g.p[0].slots[0].damage = 10;
    assert_eq!(g.attack_missing(&pool, 0, 0, 0), 0, "damaged: costs Darkness only");
}

#[test]
fn r5p1_iron_boulder_hand_sizes() {
    let pool = pool();
    let mut g = duel(&pool, "Boulder", "Wall");
    g.p[0].hand.push(id(&pool, "Wall"));
    assert_eq!(dmg_after(&pool, &g), 0, "different hand sizes: nothing");
    g.p[1].hand.push(id(&pool, "Wall"));
    assert_eq!(dmg_after(&pool, &g), 170);
}

#[test]
fn r5p1_coin_counts() {
    let pool = pool();
    // Wreak Havoc mills exactly the heads before the first tails
    for seed in 0..20u64 {
        let mut g = duel(&pool, "Tyrant", "Wall");
        g.rng = Rng::new(seed);
        let mut r = Rng::new(seed);
        let mut heads = 0;
        while r.coin() {
            heads += 1;
        }
        let before = g.p[1].deck.len();
        hit(&pool, &mut g);
        assert_eq!(g.p[1].discard.len(), heads.min(before), "seed {seed}");
    }
    // one coin per Energy unit: X ≤ units; the opponent's tails per Benched Pokémon
    let mut g = duel(&pool, "Heli", "Wall");
    for _ in 0..4 {
        attach(&pool, &mut g, 0, 0, id(&pool, "Fire Energy"));
    }
    let mut total = 0;
    for seed in 0..40u64 {
        let mut h = g;
        h.rng = Rng::new(seed);
        let d = dmg_after(&pool, &h);
        assert!(d <= 40 && d % 10 == 0);
        total += d;
    }
    assert!(total > 0 && total < 40 * 40);
    let mut g = duel(&pool, "Hypno", "Wall");
    assert_eq!(dmg_after(&pool, &g), 0, "no Benched Pokémon: no coins");
    put(&mut g, 1, id(&pool, "Wall"));
    put(&mut g, 1, id(&pool, "Wall"));
    let mut seen = [false; 3];
    for seed in 0..40u64 {
        let mut h = g;
        h.rng = Rng::new(seed);
        seen[(dmg_after(&pool, &h) / 10) as usize] = true;
    }
    assert!(seen.iter().all(|&x| x));
}

#[test]
fn r5p1_mill_both_sum_statuses_prizes_last_turn() {
    let pool = pool();
    let mut g = duel(&pool, "Magcargo", "Wall");
    g.p[0].deck.push(id(&pool, "Fire Energy"));
    g.p[1].deck.push(id(&pool, "Spec"));
    assert_eq!(dmg_after(&pool, &g), 420, "140 + 2 Energy cards milled");
    g.p[1].deck.push(id(&pool, "Wall"));
    assert_eq!(dmg_after(&pool, &g), 280);
    // Sum: both Actives' Energy + 2
    let mut g = duel(&pool, "Summer", "Wall");
    attach(&pool, &mut g, 0, 0, id(&pool, "Fire Energy"));
    attach(&pool, &mut g, 1, 0, id(&pool, "Water Energy"));
    attach(&pool, &mut g, 1, 0, id(&pool, "Water Energy"));
    assert_eq!(dmg_after(&pool, &g), 50);
    // Statuses: Poisoned + Burned + Confused = 3
    let mut g = duel(&pool, "Muk", "Wall");
    g.p[1].status = POISON | BURN | CONF;
    assert_eq!(dmg_after(&pool, &g), 300);
    // PrizesTakenLastTurn: set when a turn ends
    let mut g = duel(&pool, "Settle", "Wall");
    g.p[1].prize_last = 2;
    assert_eq!(dmg_after(&pool, &g), 200);
    let mut h = duel(&pool, "Wall", "Wall");
    h.p[0].prize_mark = 6;
    h.p[0].prizes.pop();
    h.step(&pool, Action::EndTurn);
    assert_eq!(h.p[0].prize_last, 1);
}

#[test]
fn r5p1_mr_mime_counts_before_the_shuffle_and_reveals() {
    let pool = pool();
    let mut g = duel(&pool, "Mime", "Wall");
    g.track_info = true;
    for _ in 0..3 {
        g.p[1].hand.push(id(&pool, "Small"));
        g.p[0].hand.push(id(&pool, "Wall"));
    }
    g.p[0].hand.push(id(&pool, "Wall"));
    hit(&pool, &mut g);
    assert_eq!(g.p[0].hand.len(), 3);
    assert_eq!(g.p[1].known_hand.len(), 3, "the opponent's hand was revealed");
}

#[test]
fn r5p1_cmp_cond_strict_loading() {
    // every P1 kind loads; P2's damage memory is still a load error
    assert!(Pool::from_json(SYN5_P1).is_ok());
    let e = Pool::from_json(r#"[{"name":"Y","kind":"Pokemon","hp":60,"attacks":[{"name":"A","effects":[{"op":"CountX","count":{"k":"DamageTakenLastTurn"}}]}]}]"#).err().unwrap();
    assert!(e.contains("DamageTakenLastTurn"), "{e}");
    let e = Pool::from_json(r#"[{"name":"Y","kind":"Pokemon","hp":60,"ability":{"name":"A","trigger":"Passive","effects":[{"op":"PassiveHp","amount":10,"per":{"k":"Hand"}}]}}]"#).err().unwrap();
    assert!(e.contains("PassiveHp.per"), "{e}");
    let e = Pool::from_json(r#"[{"name":"Y","kind":"Pokemon","hp":60,"ability":{"name":"A","trigger":"Passive","effects":[{"op":"CostLess","n":1,"per":"Bogus"}]}}]"#).err().unwrap();
    assert!(e.contains("OppPrizesTaken"), "{e}");
    let p = pool();
    assert!(p.feat.counts && p.feat.opp_cost && p.feat.xfilter);
}

// ------------------------------------------------------------------ F57a bindings API

#[test]
fn r5p1_action_parts_round_trip_and_phase_index() {
    let pool = pool();
    let mut deck: Vec<u16> = Vec::new();
    for (n, k) in [("Wall", 14), ("Tinkaton", 6), ("Fangs", 6), ("Incin", 4), ("Love Ball", 4), ("Fire Energy", 13), ("Water Energy", 13)] {
        deck.extend(std::iter::repeat(id(&pool, n)).take(k));
    }
    let mut r = Rng::new(7);
    let mut n_actions = 0;
    for seed in 0..200u64 {
        let mut g = Game::new(&pool, &deck, &deck, seed);
        let mut steps = 0;
        while g.phase != Phase::Over && steps < 3000 {
            let l = legal(&pool, &g);
            for &a in &l {
                let (v, s, t) = a.parts();
                assert_eq!(Action::from_parts(v, s, t), Some(a));
                assert!((v as usize) < VERBS.len());
                if let Action::Trainer(..) = a {
                    assert!(g.trainer_target(&pool, a).is_some());
                }
                n_actions += 1;
            }
            let a = l[r.below(l.len() as u32) as usize];
            g.step(&pool, a);
            steps += 1;
        }
    }
    assert!(n_actions > 1000);
    let phases = [Phase::Setup(0), Phase::Setup(1), Phase::Main, Phase::Promote(0), Phase::Promote(1), Phase::Choose(0), Phase::Choose(1), Phase::Over];
    let idx: std::collections::HashSet<(u8, u8)> = phases.iter().map(|p| p.index()).collect();
    assert_eq!(idx.len(), phases.len());
    assert_eq!(ptcg::N_SLOTS, MAX_SLOTS);
    assert_eq!(ptcg::BENCH_SIZE, BENCH);
    fn is_send<T: Send + ?Sized>() {}
    is_send::<dyn ptcg::bots::Agent>();
}

// ------------------------------------------------------------------ real pool

#[test]
fn r5p1_real_pool_loads_with_the_reencoded_cards() {
    let Ok(pool) = Pool::load("data/real_cards.json") else { return };
    for (key, atk) in [("sv6pt5-36", "Chain-Crazed"), ("sv8-131", "Strike It Rich"), ("me55-71", "Colorful Harmony"), ("sv7-86", "Diffuse Reflection")] {
        let c = pool.card(pool.id(key).unwrap_or_else(|| panic!("{key}")));
        let a = c.attacks.iter().find(|a| a.name == atk).unwrap();
        assert!(!a.effects.is_empty(), "{key} {atk}");
    }
    assert!(pool.feat.counts && pool.feat.xfilter);
}
