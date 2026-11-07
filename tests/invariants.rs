use ptcg::bots::{play_game, AgentKind, RandomAgent};
use ptcg::cards::Pool;
use ptcg::deck;
use ptcg::rng::Rng;
use ptcg::state::*;

fn pool() -> Pool {
    Pool::load("data/cards.json").unwrap()
}

/// Random play over many games: no panics, every card stays accounted for,
/// every legal list is non-empty until the game ends, and games terminate.
#[test]
fn fuzz_card_conservation() {
    let pool = pool();
    let mut rng = Rng::new(42);
    let mut list = ActList::new();
    for gi in 0..3000u64 {
        let d0 = deck::random_deck(&pool, &mut rng);
        let d1 = deck::random_deck(&pool, &mut rng);
        deck::validate(&pool, &d0).unwrap();
        let mut g = Game::new(&pool, &d0, &d1, gi);
        let mut steps = 0;
        while !g.is_over() {
            g.legal(&pool, &mut list);
            assert!(list.n > 0, "no legal moves in phase {:?}", g.phase);
            let a = list.a[rng.below(list.n as u32) as usize];
            g.step(&pool, a);
            for q in 0..2 {
                assert_eq!(g.card_count(q), 60, "game {gi} step {steps} after {a:?}: card count");
                let p = &g.p[q];
                if g.phase == Phase::Main {
                    assert!(p.n > 0 && !p.need_active, "main phase without an active");
                }
            }
            steps += 1;
            assert!(steps < 20000, "game did not terminate");
        }
    }
}

#[test]
fn determinism() {
    let pool = pool();
    let mut rng = Rng::new(9);
    let d0 = deck::random_deck(&pool, &mut rng);
    let d1 = deck::random_deck(&pool, &mut rng);
    for s in 0..50 {
        let r1 = play_game(&pool, &d0, &d1, &mut RandomAgent { rng: Rng::new(s) }, &mut RandomAgent { rng: Rng::new(s + 1) }, s);
        let r2 = play_game(&pool, &d0, &d1, &mut RandomAgent { rng: Rng::new(s) }, &mut RandomAgent { rng: Rng::new(s + 1) }, s);
        assert_eq!((r1.winner, r1.turns, r1.decisions), (r2.winner, r2.turns, r2.decisions));
    }
}

#[test]
fn heuristic_beats_random() {
    let pool = pool();
    let d = deck::load(&pool, "decks/starter/fire.txt").unwrap();
    let mut wins = 0;
    for s in 0..200 {
        let mut h = AgentKind::Heuristic.make(s);
        let mut r = AgentKind::Random.make(s);
        let res = if s % 2 == 0 { play_game(&pool, &d, &d, h.as_mut(), r.as_mut(), s) } else { play_game(&pool, &d, &d, r.as_mut(), h.as_mut(), s) };
        if res.winner as u64 == s % 2 {
            wins += 1;
        }
    }
    assert!(wins > 170, "heuristic only won {wins}/200 vs random");
}

#[test]
fn starter_decks_valid() {
    let pool = pool();
    assert_eq!(deck::load_dir(&pool, "decks/starter").unwrap().len(), 4);
}

/// Real Standard pool + real tournament decks: random play must keep every invariant.
#[test]
fn real_decks_fuzz() {
    let Ok(pool) = Pool::load("data/real_cards.json") else { return };
    let mut decks = Vec::new();
    for t in std::fs::read_dir("decks/real").unwrap().flatten() {
        if let Ok(ds) = deck::load_dir(&pool, &t.path().to_string_lossy()) {
            decks.extend(ds.into_iter().map(|x| x.1));
        }
    }
    assert!(decks.len() > 100, "only {} real decks loaded", decks.len());
    let mut rng = Rng::new(5);
    let mut list = ActList::new();
    for gi in 0..2000u64 {
        let d0 = &decks[rng.below(decks.len() as u32) as usize];
        let d1 = &decks[rng.below(decks.len() as u32) as usize];
        let mut g = Game::new(&pool, d0, d1, gi);
        let mut steps = 0;
        while !g.is_over() {
            g.legal(&pool, &mut list);
            assert!(list.n > 0, "no legal moves in phase {:?}", g.phase);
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
