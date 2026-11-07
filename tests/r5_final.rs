//! Round 5 final card-encoding pass: the small engine pieces it needed.
//! - `PassiveHp.per` is multiplied in `hp()` (Conkeldurr Craftsmanship, Brambleghast Resilient Soul);
//! - `Count DamageTakenLastTurn` loads (Mega Heracross ex Juggernaut Horn, Lycanroc Counter);
//! - event-trigger abilities honour `no_stack` (Team Rocket's Ampharos Darkest Impulse).

use ptcg::cards::*;
use ptcg::state::*;

const SYN5_FINAL: &str = r#"[
 {"name":"Fighting Energy","kind":"Energy","basic":true,"provides":["Fighting"]},
 {"name":"Wall","kind":"Pokemon","hp":300,"type":"Colorless","attacks":[{"name":"Tap","cost":[],"damage":10}]},
 {"name":"Hitter","kind":"Pokemon","hp":300,"type":"Colorless","attacks":[{"name":"Hit","cost":[],"damage":100}]},
 {"name":"Conk","kind":"Pokemon","hp":140,"type":"Fighting","attacks":[],
    "ability":{"name":"Craftsmanship","trigger":"Passive","effects":[{"op":"PassiveHp","amount":40,"per":{"k":"EnergyUnits","where":"Self","etype":"Fighting"}}]}},
 {"name":"Bramble","kind":"Pokemon","hp":100,"type":"Grass","attacks":[],
    "ability":{"name":"Resilient Soul","trigger":"Passive","effects":[{"op":"PassiveHp","amount":50,"per":{"k":"PrizesTaken","side":"Opp"}}]}},
 {"name":"Hera","kind":"Pokemon","hp":280,"type":"Grass","attacks":[{"name":"Juggernaut Horn","cost":[],"damage":100,
    "effects":[{"op":"CountX","count":{"k":"DamageTakenLastTurn"}},{"op":"PerX","per":10}]}]},
 {"name":"Mon","kind":"Pokemon","hp":100,"type":"Fire","attacks":[]},
 {"name":"Evo","kind":"Pokemon","stage":1,"from":"Mon","hp":200,"type":"Fire","attacks":[]},
 {"name":"Amp","kind":"Pokemon","hp":140,"type":"Lightning","attacks":[],
    "ability":{"name":"Darkest Impulse","trigger":"OppEvolveFromHand","optional":false,"no_stack":true,"effects":[{"op":"EventCounters","n":4}]}},
 {"name":"AmpStack","kind":"Pokemon","hp":140,"type":"Lightning","attacks":[],
    "ability":{"name":"Stacking Impulse","trigger":"OppEvolveFromHand","optional":false,"effects":[{"op":"EventCounters","n":4}]}}
]"#;

fn pool() -> Pool {
    Pool::from_json(SYN5_FINAL).unwrap()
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

#[test]
fn r5final_passive_hp_per_count() {
    let pool = pool();
    let f = id(&pool, "Fighting Energy");
    let mut g = blank(&pool);
    let s = put(&mut g, 0, id(&pool, "Conk"));
    put(&mut g, 1, id(&pool, "Wall"));
    assert_eq!(g.hp(&pool, 0, s), 140, "no Fighting Energy: printed HP");
    attach(&pool, &mut g, 0, s, f);
    attach(&pool, &mut g, 0, s, f);
    assert_eq!(g.hp(&pool, 0, s), 220, "+40 per Fighting Energy");
    // Brambleghast: +50 per Prize card the opponent has taken
    let mut g = blank(&pool);
    let s = put(&mut g, 0, id(&pool, "Bramble"));
    put(&mut g, 1, id(&pool, "Wall"));
    assert_eq!(g.hp(&pool, 0, s), 100);
    g.p[1].prizes.pop();
    g.p[1].prizes.pop();
    g.p[1].prizes.pop();
    assert_eq!(g.hp(&pool, 0, s), 250, "3 Prizes taken: +150");
}

#[test]
fn r5final_damage_taken_last_turn_scaler() {
    let pool = pool();
    let mut g = blank(&pool);
    put(&mut g, 0, id(&pool, "Hera"));
    put(&mut g, 1, id(&pool, "Hitter"));
    // not attacked: base damage only
    assert!(legal(&pool, &g).contains(&Action::Attack(0)));
    g.step(&pool, Action::Attack(0));
    assert_eq!(g.p[1].slots[0].damage, 100);
    // the opponent hits it for 100 during their turn: +100 on my next attack
    assert_eq!(g.cur, 1);
    g.p[1].slots[0].damage = 0;
    g.step(&pool, Action::Attack(0));
    assert_eq!(g.p[0].slots[0].damage, 100);
    assert_eq!(g.cur, 0);
    g.step(&pool, Action::Attack(0));
    assert_eq!(g.p[1].slots[0].damage, 200, "100 + the 100 it took last turn");
}

fn evolve_under(pool: &Pool, watchers: &[&str]) -> u16 {
    let mut g = blank(pool);
    let s = put(&mut g, 0, id(pool, "Mon"));
    for w in watchers {
        put(&mut g, 1, id(pool, w));
    }
    let evo = id(pool, "Evo");
    g.p[0].hand.push(evo);
    let h = g.p[0].hand.position(evo).unwrap() as u8;
    let a = Action::Evolve(h, s as u8);
    assert!(legal(pool, &g).contains(&a), "{:?}", legal(pool, &g));
    g.step(pool, a);
    assert_eq!(g.n_trig, 0);
    g.p[0].slots[s].damage
}

#[test]
fn r5final_event_trigger_no_stack() {
    let pool = pool();
    assert_eq!(evolve_under(&pool, &["Amp"]), 40, "4 counters on the evolved Pokémon");
    assert_eq!(evolve_under(&pool, &["Amp", "Amp"]), 40, "Darkest Impulse doesn't stack");
    assert_eq!(evolve_under(&pool, &["AmpStack", "AmpStack"]), 80, "without no_stack every copy triggers");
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

#[test]
fn r5final_heavy_baton_moves_basic_energy_on_ko() {
    let Ok(pool) = Pool::load("data/real_cards.json") else { return };
    let fire = id(&pool, "Basic Fire Energy");
    for (holder, moved) in [("me3-63", 2usize), ("dlr-79", 0)] {
        // Snorlax me3-63 has Retreat 4; Delibird dlr-79 has Retreat 1 (no move)
        let d = vec![fire; 60];
        let mut g = Game::new(&pool, &d, &d, 1);
        for q in 0..2 {
            let pl = &mut g.p[q];
            pl.hand.clear();
            pl.deck.clear();
            pl.prizes.clear();
            pl.discard.clear();
            pl.n = 0;
            for _ in 0..10 {
                pl.deck.push(fire);
            }
            for _ in 0..6 {
                pl.prizes.push(fire);
            }
        }
        g.phase = Phase::Main;
        g.turn = 4;
        g.cur = 1;
        g.first = 0;
        let a = put(&mut g, 0, id(&pool, holder));
        let b = put(&mut g, 0, id(&pool, "dlr-79"));
        attach(&pool, &mut g, 0, a, fire);
        attach(&pool, &mut g, 0, a, fire);
        g.p[0].slots[a].tool = id(&pool, "Heavy Baton");
        g.p[0].slots[a].damage = g.hp(&pool, 0, a) - 10;
        let s = put(&mut g, 1, id(&pool, "dlr-79"));
        attach(&pool, &mut g, 1, s, fire);
        g.step(&pool, Action::Attack(0)); // Beat: 10
        drain(&pool, &mut g);
        let _ = b;
        assert_eq!(g.p[0].n, 1, "{holder} was Knocked Out");
        let left: usize = (0..g.p[0].n as usize).map(|t| g.p[0].slots[t].n_energy as usize).sum();
        assert_eq!(left, moved, "{holder}");
    }
}

#[test]
fn r5final_real_pool_loads() {
    // the re-encoded real cards load under strict loading (skipped when the pool was not built)
    if let Ok(p) = Pool::load("data/real_cards.json") {
        for name in ["Neutralization Zone", "Heavy Baton", "Poké Vital A", "Mega Heracross ex", "Antique Jaw Fossil"] {
            assert!(p.id(name).is_some(), "{name}");
        }
    }
}
