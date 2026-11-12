//! Rare Candy is "playing a Pokémon from your hand to evolve": its OnEvolve ability (Alakazam's Psychic Draw,
//! "when you play this Pokémon from your hand to evolve 1 of your Pokémon during your turn, you may draw 3 cards")
//! must fire like a normal Evolve. Found by agents playing the day 3 decks (the Rare Candy path skipped it).

use ptcg::cards::*;
use ptcg::state::*;

const SYN: &str = r#"[
 {"name":"Fire Energy","kind":"Energy","basic":true,"provides":["Fire"]},
 {"name":"Wall","kind":"Pokemon","hp":300,"type":"Water","retreat":1,"attacks":[{"name":"Tap","cost":[],"damage":10}]},
 {"name":"Mon","kind":"Pokemon","hp":100,"type":"Psychic","retreat":1,"attacks":[{"name":"Hit","cost":[],"damage":30}]},
 {"name":"Evo","kind":"Pokemon","stage":1,"from":"Mon","hp":120,"type":"Psychic","retreat":1,"attacks":[{"name":"Hit","cost":[],"damage":30}]},
 {"name":"Zam","kind":"Pokemon","stage":2,"from":"Evo","hp":150,"type":"Psychic","retreat":1,"attacks":[{"name":"Hit","cost":[],"damage":30}],
    "ability":{"name":"Psychic Draw","trigger":"OnEvolve","effects":[{"op":"Draw","n":3}]}},
 {"name":"Candy","kind":"Item","effects":[{"op":"RareCandy"}]}
]"#;

fn id(pool: &Pool, s: &str) -> u16 {
    pool.id(s).unwrap_or_else(|| panic!("no card {s}"))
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

fn legal(pool: &Pool, g: &Game) -> Vec<Action> {
    let mut l = ActList::new();
    g.legal(pool, &mut l);
    l.as_slice().to_vec()
}

/// Turn-3 main phase for player 0: Mon Active (in play since an earlier turn) vs Wall; 10 Fire Energy in each deck.
fn game(pool: &Pool) -> Game {
    let fill = id(pool, "Fire Energy");
    let d = vec![id(pool, "Mon"); 60];
    let mut g = Game::new(pool, &d, &d, 1);
    for q in 0..2 {
        let pl = &mut g.p[q];
        pl.hand.clear();
        pl.deck.clear();
        pl.prizes.clear();
        pl.discard.clear();
        pl.n = 0;
        for _ in 0..10 {
            pl.deck.push(fill);
        }
        for _ in 0..6 {
            pl.prizes.push(fill);
        }
    }
    g.phase = Phase::Main;
    g.turn = 3;
    g.cur = 0;
    g.first = 0;
    put(&mut g, 0, id(pool, "Mon"));
    put(&mut g, 1, id(pool, "Wall"));
    g
}

/// Play Rare Candy on slot 0 and pick the Stage 2 from the hand; returns the game after the pick.
fn candy(pool: &Pool, g: &mut Game) {
    let (candy, zam) = (id(pool, "Candy"), id(pool, "Zam"));
    let h = g.p[0].hand.position(candy).unwrap() as u8;
    let play = *legal(pool, g).iter().find(|a| matches!(a, Action::Trainer(x, _) if *x == h)).expect("Rare Candy playable");
    g.step(pool, play);
    // the Stage 2 to put on (a pick from the hand; the target slot may be asked first)
    for _ in 0..4 {
        if g.p[0].slots[0].top() == zam {
            break;
        }
        let l = legal(pool, g);
        if let Some(a) = l.iter().find(|a| matches!(a, Action::PickSlot(0))) {
            g.step(pool, *a);
            continue;
        }
        let a = *l.iter().find(|a| matches!(a, Action::Pick(_))).expect("pick the Stage 2");
        g.step(pool, a);
    }
    assert_eq!(g.p[0].slots[0].top(), zam, "Rare Candy evolved the Basic into the Stage 2");
}

#[test]
fn rare_candy_fires_on_evolve_ability() {
    let pool = Pool::from_json(SYN).unwrap();
    let mut g = game(&pool);
    g.p[0].hand.push(id(&pool, "Candy"));
    g.p[0].hand.push(id(&pool, "Zam"));
    let deck0 = g.p[0].deck.len();
    candy(&pool, &mut g);
    assert_eq!(g.choice.kind, ChoiceKind::YesNo, "Psychic Draw: you may");
    g.step(&pool, Action::PickOpt(1));
    assert_eq!(g.p[0].deck.len(), deck0 - 3, "drew 3 cards");
    assert_eq!(g.p[0].hand.len(), 3);
    assert_eq!(g.phase, Phase::Main);
}

#[test]
fn rare_candy_on_evolve_can_be_declined() {
    let pool = Pool::from_json(SYN).unwrap();
    let mut g = game(&pool);
    g.p[0].hand.push(id(&pool, "Candy"));
    g.p[0].hand.push(id(&pool, "Zam"));
    let deck0 = g.p[0].deck.len();
    candy(&pool, &mut g);
    assert_eq!(g.choice.kind, ChoiceKind::YesNo);
    g.step(&pool, Action::PickOpt(0));
    assert_eq!(g.p[0].deck.len(), deck0, "declined: no draw");
    assert_eq!(g.phase, Phase::Main);
}
