//! Mega Kangaskhan ex + Talonflame ex (the Japanese City League deck of November 2026) on the real pool
//! (data/real_cards.json from tools/build_pool.py; skipped when it is missing).
//!   Talonflame ex (dlr-88) Excited Dive: "Once during your turn, if this Pokémon is in your hand, and if you have any
//!     Colorless Mega Evolution Pokémon ex in play, you may use this Ability. Put this Pokémon onto your Bench."
//!   Mega Kangaskhan ex (me1-104 / mep-25) Run Errand: "Once during your turn, if this Pokémon is in the Active Spot,
//!     you may use this Ability. Draw 2 cards. You can't use more than 1 Run Errand Ability each turn."

use ptcg::cards::*;
use ptcg::state::*;

fn real() -> Option<Pool> {
    Pool::load("data/real_cards.json").ok()
}

fn key(pool: &Pool, k: &str) -> u16 {
    (0..pool.len() as u16).find(|&i| pool.card(i).key == k).unwrap_or_else(|| panic!("no card {k}"))
}

/// Turn-3 main phase for player 0, empty zones; decks stocked with `filler`.
fn blank(pool: &Pool, filler: u16) -> Game {
    let d = vec![filler; 60];
    let mut g = Game::new(pool, &d, &d, 1);
    for q in 0..2 {
        let pl = &mut g.p[q];
        pl.hand.clear();
        pl.deck.clear();
        pl.prizes.clear();
        pl.discard.clear();
        pl.n = 0;
        for _ in 0..10 {
            pl.deck.push(filler);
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

fn legal(pool: &Pool, g: &Game) -> Vec<Action> {
    let mut l = ActList::new();
    g.legal(pool, &mut l);
    l.as_slice().to_vec()
}

#[test]
fn excited_dive_from_hand_needs_a_colorless_mega_ex_in_play() {
    let Some(pool) = real() else { return };
    let talon = key(&pool, "dlr-88");
    let wall = key(&pool, "sv10-151"); // Kangaskhan: Colorless, not a Mega ex
    let opp = key(&pool, "sv10-151");
    assert!(pool.card(talon).ability.as_ref().unwrap().has_trigger(Trigger::InHand));
    // a Colorless Mega Evolution Pokémon ex on the Bench (both printings): Talonflame ex goes from the hand to the Bench
    for mega in ["me1-104", "mep-25"] {
        let mk = key(&pool, mega);
        assert_eq!(pool.card(mk).prizes, 3, "{mega}: a Mega Evolution ex gives 3 Prizes");
        let mut g = blank(&pool, wall);
        put(&mut g, 0, wall);
        put(&mut g, 0, mk);
        put(&mut g, 1, opp);
        g.p[0].hand.push(talon);
        assert!(legal(&pool, &g).contains(&Action::HandAbility(0)), "{mega}: {:?}", legal(&pool, &g));
        g.step(&pool, Action::HandAbility(0));
        assert_eq!((g.p[0].n, g.p[0].slots[2].top()), (3, talon), "{mega}: Talonflame ex benched");
        assert!(g.p[0].hand.is_empty());
        // a second copy may dive too (each card's own ability)
        g.p[0].hand.push(talon);
        assert!(legal(&pool, &g).contains(&Action::HandAbility(0)));
    }
    // no Mega ex: not usable
    let mut g = blank(&pool, wall);
    put(&mut g, 0, wall);
    put(&mut g, 1, opp);
    g.p[0].hand.push(talon);
    assert!(!legal(&pool, &g).contains(&Action::HandAbility(0)), "no Mega ex in play");
    // a Mega Evolution ex of another type: not usable
    let other = (0..pool.len() as u16)
        .find(|&i| {
            let c = pool.card(i);
            c.tags & tag::MEGA != 0 && c.ptype != pool.card(wall).ptype && c.stage == 0
        })
        .expect("a non-Colorless Basic Mega ex");
    let mut g = blank(&pool, wall);
    put(&mut g, 0, other);
    put(&mut g, 1, opp);
    g.p[0].hand.push(talon);
    assert!(!legal(&pool, &g).contains(&Action::HandAbility(0)), "{} is not Colorless", pool.card(other).key);
    // the Mega ex only in the opponent's play: not usable ("you have ... in play")
    let mut g = blank(&pool, wall);
    put(&mut g, 0, wall);
    put(&mut g, 1, key(&pool, "me1-104"));
    g.p[0].hand.push(talon);
    assert!(!legal(&pool, &g).contains(&Action::HandAbility(0)), "the opponent's Mega ex does not count");
    // a full Bench: not usable
    let mut g = blank(&pool, wall);
    put(&mut g, 0, key(&pool, "me1-104"));
    for _ in 0..5 {
        put(&mut g, 0, wall);
    }
    put(&mut g, 1, opp);
    g.p[0].hand.push(talon);
    assert!(!legal(&pool, &g).contains(&Action::HandAbility(0)), "Bench full");
}

#[test]
fn run_errand_draws_two_from_the_active_spot_once_per_turn() {
    let Some(pool) = real() else { return };
    let mk = key(&pool, "me1-104");
    let promo = key(&pool, "mep-25");
    let filler = key(&pool, "sv10-151");
    let mut g = blank(&pool, filler);
    put(&mut g, 0, mk);
    put(&mut g, 0, promo);
    put(&mut g, 1, filler);
    let l = legal(&pool, &g);
    assert!(l.contains(&Action::Ability(0)), "Active Mega Kangaskhan ex: {l:?}");
    assert!(!l.contains(&Action::Ability(1)), "Run Errand needs the Active Spot");
    g.step(&pool, Action::Ability(0));
    if matches!(g.phase, Phase::Choose(_)) {
        g.step(&pool, Action::PickOpt(1)); // "you may"
    }
    assert_eq!(g.p[0].hand.len(), 2, "draw 2");
    assert!(!legal(&pool, &g).iter().any(|a| matches!(a, Action::Ability(_))), "once per turn, and only one Run Errand");
}

#[test]
fn japanese_city_league_lists_load() {
    // decks/real/jp<id>/ (tools/fetch_limitless_jp.py + build_pool.py): every converted list is a legal 60-card deck
    let Some(pool) = real() else { return };
    let Ok(rd) = std::fs::read_dir("decks/real") else { return };
    let mut n = 0;
    for d in rd.flatten().filter(|e| e.file_name().to_string_lossy().starts_with("jp")) {
        for f in std::fs::read_dir(d.path()).unwrap().flatten() {
            let p = f.path().to_string_lossy().to_string();
            ptcg::deck::load(&pool, &p).unwrap_or_else(|e| panic!("{p}: {e}"));
            n += 1;
        }
    }
    eprintln!("{n} Japanese City League lists load");
}
