//! Final round, engineer B: hidden information and reveals. Bug Out (`RevealBottom`), Weaponized Swords /
//! Colorful Whip (`Search{from: Hand, dest: Reveal}`, filter `names`), Mischievous Tentacles (`PeekOppTop`),
//! Fortunate Eye / Disruptive Radar (a reorder of the opponent's top 5: the chooser knows the order),
//! Searching Eyes (`LookPrize`), Familial March (`Search.any_stage`), Supernatural Shapeshifter
//! (`UseTrainer.costs`: modes and discard costs) and Mischievous Painting (`Attach{from: OppDiscard}` onto the
//! opponent's Pokémon). Leak checks: `determinize` / `determinize_with` keep exactly what the observer knows.
//! Synthetic pool `SYN_FB`; real-pool checks at the end.

use ptcg::cards::*;
use ptcg::deck;
use ptcg::rng::Rng;
use ptcg::state::*;

const SYN_FB: &str = r#"[
 {"name":"Wall","kind":"Pokemon","hp":300,"type":"Water","retreat":1,"attacks":[{"name":"Tap","cost":[],"damage":10}]},
 {"name":"Weak2","kind":"Pokemon","hp":40,"type":"Grass","retreat":1,"attacks":[{"name":"Tap","cost":[],"damage":10}]},
 {"name":"Fiery","kind":"Pokemon","hp":60,"type":"Fire","retreat":1,"attacks":[{"name":"Tap","cost":[],"damage":10}]},
 {"name":"Big ex","kind":"Pokemon","ex":true,"hp":200,"type":"Colorless","attacks":[{"name":"Smash","cost":[],"damage":40}]},
 {"name":"Fire Energy","kind":"Energy","basic":true,"provides":["Fire"]},
 {"name":"Water Energy","kind":"Energy","basic":true,"provides":["Water"]},
 {"name":"Mist Energy","kind":"Energy","provides":["Colorless"],"prevent_effects":true},
 {"name":"Helper","kind":"Supporter","effects":[{"op":"Draw","n":2}]},
 {"name":"Combee","kind":"Pokemon","hp":50,"type":"Grass","attacks":[{"name":"Bug Out","cost":[],"damage":0,"effects":[
    {"op":"RevealBottom","n":7,"count":{"kind":"Pokemon","attack":"Bug Out"},"keep":{"kind":"Pokemon"}},{"op":"PerX","per":50}]}]},
 {"name":"Sizzlipede","kind":"Pokemon","hp":80,"type":"Fire","attacks":[{"name":"Bug Out","cost":[],"damage":0,"effects":[
    {"op":"RevealBottom","n":7,"count":{"kind":"Pokemon","attack":"Bug Out"},"keep":{"kind":"Pokemon"}},{"op":"PerX","per":50}]}]},
 {"name":"Honedge","kind":"Pokemon","hp":70,"type":"Metal","attacks":[{"name":"Tap","cost":[],"damage":10}]},
 {"name":"Aegislash","kind":"Pokemon","hp":150,"type":"Metal","attacks":[{"name":"Tap","cost":[],"damage":10}]},
 {"name":"Doublade","kind":"Pokemon","hp":100,"type":"Metal","attacks":[{"name":"Weaponized Swords","cost":[],"damage":0,"effects":[
    {"op":"Search","from":"Hand","dest":"Reveal","n":99,"filter":{"names":["Honedge","Doublade","Aegislash"]}},{"op":"PerX","per":60}]}]},
 {"name":"Kecleon","kind":"Pokemon","hp":90,"type":"Colorless","attacks":[{"name":"Colorful Whip","cost":[],"damage":0,"effects":[
    {"op":"Search","from":"Hand","dest":"Reveal","n":99,"filter":{"kind":"Pokemon"},"distinct_types":true},{"op":"PerX","per":30}]}]},
 {"name":"Inkay","kind":"Pokemon","hp":60,"type":"Darkness","attacks":[{"name":"Mischievous Tentacles","cost":[],"damage":0,"effects":[
    {"op":"BeforeDamage","n":1},{"op":"PeekOppTop","look":1},{"op":"Optional","n":1},{"op":"OppShuffleDeck"}]}]},
 {"name":"Gothorita","kind":"Pokemon","hp":90,"type":"Psychic","attacks":[{"name":"Fortunate Eye","cost":[],"damage":0,"effects":[
    {"op":"Search","from":"OppTop","look":5,"n":5,"min":5,"dest":"Top","rest":"Keep"}]}]},
 {"name":"Blipbug","kind":"Pokemon","hp":60,"type":"Grass","attacks":[{"name":"Searching Eyes","cost":[],"damage":0,"effects":[{"op":"LookPrize"}]}]},
 {"name":"Tandemaus","kind":"Pokemon","hp":60,"type":"Colorless","attacks":[{"name":"Tap","cost":[],"damage":10}]},
 {"name":"Maushold","kind":"Pokemon","stage":1,"from":"Tandemaus","hp":80,"type":"Colorless","attacks":[{"name":"Familial March","cost":[],"damage":0,"effects":[
    {"op":"Search","n":2,"filter":{"names":["Maushold","Maushold ex"]},"dest":"Bench","any_stage":true}]}]},
 {"name":"Maushold ex","kind":"Pokemon","ex":true,"stage":1,"from":"Tandemaus","hp":260,"type":"Colorless","attacks":[{"name":"Tap","cost":[],"damage":10}]},
 {"name":"Ninetales","kind":"Pokemon","hp":120,"type":"Fire","attacks":[{"name":"Supernatural Shapeshifter","cost":[],"damage":0,"effects":[
    {"op":"UseTrainer","from":"MillTop","filter":{"kind":"Supporter"},"costs":true}]}]},
 {"name":"Old Ninetales","kind":"Pokemon","hp":120,"type":"Fire","attacks":[{"name":"Supernatural Shapeshifter","cost":[],"damage":0,"effects":[
    {"op":"UseTrainer","from":"MillTop","filter":{"kind":"Supporter"}}]}]},
 {"name":"Kieran","kind":"Supporter","effects":[],"modes":[[{"op":"Switch"}],[{"op":"TurnBonus","amount":30,"vs_ex":true}]]},
 {"name":"Iris","kind":"Supporter","discard":1,"effects":[{"op":"DrawUntil","n":6}]},
 {"name":"Taker","kind":"Item","effects":[{"op":"TakePrizes","n":1}]},
 {"name":"Grafaiai","kind":"Pokemon","hp":100,"type":"Darkness","attacks":[{"name":"Mischievous Painting","cost":[],"damage":0,"effects":[
    {"op":"Attach","from":"OppDiscard","n":3,"filter":{"kind":"Energy"}}]}]}
]"#;

fn pool() -> Pool {
    Pool::from_json(SYN_FB).unwrap()
}

fn id(pool: &Pool, s: &str) -> u16 {
    pool.id(s).unwrap_or_else(|| panic!("no card {s}"))
}

/// Turn-3 main phase for player 0, both decks 20 `Wall`s, 6 `Wall` Prizes, empty hands; `mine` / `theirs` Active.
fn duel(pool: &Pool, mine: &str, theirs: &str) -> Game {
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
    put(&mut g, 0, id(pool, mine));
    put(&mut g, 1, id(pool, theirs));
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

fn picks(pool: &Pool, g: &Game) -> Vec<String> {
    let mut v: Vec<String> = legal(pool, g)
        .into_iter()
        .map(|a| match a {
            Action::Pick(c) => pool.card(c).name.clone(),
            a => format!("{a:?}"),
        })
        .collect();
    v.sort();
    v
}

fn names(pool: &Pool, cs: &[u16]) -> Vec<String> {
    cs.iter().map(|&c| pool.card(c).name.clone()).collect()
}

fn counts(g: &Game) -> (usize, usize) {
    (g.card_count(0), g.card_count(1))
}

/// Put `cards` on top of player q's deck (the last one on top).
fn stack_top(pool: &Pool, g: &mut Game, q: usize, cards: &[&str]) {
    for n in cards {
        g.p[q].deck.push(id(pool, n));
    }
}

// ------------------------------------------------------------------------ Bug Out

#[test]
fn fb_bug_out_counts_bug_out_pokemon_and_shuffles_every_revealed_pokemon_back() {
    let pool = pool();
    let mut g = duel(&pool, "Combee", "Wall");
    // bottom 7 (deck index 0 = bottom): 2 Combee + 1 Sizzlipede have Bug Out; Wall is a Pokémon without it
    let bottom = ["Combee", "Fire Energy", "Sizzlipede", "Helper", "Wall", "Combee", "Water Energy"];
    let pl = &mut g.p[0];
    let d = pl.deck.len();
    pl.deck.c.copy_within(0..d, bottom.len());
    for (i, n) in bottom.iter().enumerate() {
        pl.deck.c[i] = id(&pool, n);
    }
    pl.deck.len += bottom.len() as u8;
    // the 8th card from the bottom (a Combee) is not revealed
    g.p[0].deck.c[7] = id(&pool, "Combee");
    let before = g.p[0].deck.len();
    let c0 = counts(&g);
    g.step(&pool, Action::Attack(0));
    assert_eq!(g.p[1].slots[0].damage, 150, "3 Bug Out Pokémon among the bottom 7");
    let mut disc = names(&pool, g.p[0].discard.as_slice());
    disc.sort();
    assert_eq!(disc, vec!["Fire Energy", "Helper", "Water Energy"], "the other revealed cards are discarded");
    assert_eq!(g.p[0].deck.len(), before - 3, "the 4 revealed Pokémon are back in the deck");
    assert_eq!(counts(&g), c0);
    // a short deck: reveal what there is
    let mut g = duel(&pool, "Sizzlipede", "Wall");
    g.p[0].deck.clear();
    stack_top(&pool, &mut g, 0, &["Combee", "Helper"]);
    g.step(&pool, Action::Attack(0));
    assert_eq!(g.p[1].slots[0].damage, 50);
    assert_eq!(names(&pool, g.p[0].deck.as_slice()), vec!["Combee"]);
    assert_eq!(names(&pool, g.p[0].discard.as_slice()), vec!["Helper"]);
}

#[test]
fn fb_bug_out_without_pokemon_does_not_shuffle() {
    let pool = pool();
    let mut g = duel(&pool, "Combee", "Wall");
    // the owner knows its top card (F11): with no Pokémon revealed the deck is not shuffled
    stack_top(&pool, &mut g, 0, &["Helper"]);
    g.p[0].known_top = 1;
    let pl = &mut g.p[0];
    for i in 0..7 {
        pl.deck.c[i] = id(&pool, "Fire Energy");
    }
    g.step(&pool, Action::Attack(0));
    assert_eq!(g.p[1].slots[0].damage, 0);
    assert_eq!(g.p[0].discard.len(), 7);
    assert_eq!(pool.card(*g.p[0].deck.as_slice().last().unwrap()).name, "Helper");
    assert_eq!(g.p[0].known_top, 1, "no shuffle");
}

// ------------------------------------------------------------------------ reveals from hand

#[test]
fn fb_weaponized_swords_reveal_any_number_without_re_offering() {
    let pool = pool();
    let mut g = duel(&pool, "Doublade", "Wall");
    g.track_info = true;
    for n in ["Honedge", "Doublade", "Aegislash", "Doublade", "Helper", "Wall"] {
        g.p[0].hand.push(id(&pool, n));
    }
    let c0 = counts(&g);
    g.step(&pool, Action::Attack(0));
    assert_eq!(g.phase, Phase::Choose(0));
    assert_eq!(picks(&pool, &g), vec!["Aegislash", "Doublade", "Honedge", "StopPick"]);
    g.step(&pool, Action::Pick(id(&pool, "Doublade")));
    assert_eq!(picks(&pool, &g), vec!["Aegislash", "Doublade", "Honedge", "StopPick"], "the second Doublade");
    g.step(&pool, Action::Pick(id(&pool, "Doublade")));
    assert_eq!(picks(&pool, &g), vec!["Aegislash", "Honedge", "StopPick"], "a revealed card is not offered again");
    assert_eq!(counts(&g), c0, "held cards are counted");
    g.step(&pool, Action::Pick(id(&pool, "Honedge")));
    g.step(&pool, Action::StopPick);
    assert_eq!(g.p[1].slots[0].damage, 180, "3 revealed");
    assert_eq!(g.p[0].hand.len(), 6, "the revealed cards stay in the hand");
    let mut k = names(&pool, g.p[0].known_hand.as_slice());
    k.sort();
    assert_eq!(k, vec!["Doublade", "Doublade", "Honedge"], "known to the opponent");
    // leak check: the opponent's determinization keeps exactly the revealed cards
    let mut aeg_moved = 0;
    for seed in 0..200 {
        let dz = g.determinize(1, seed);
        let h = names(&pool, dz.p[0].hand.as_slice());
        assert_eq!(h.iter().filter(|n| *n == "Doublade").count(), 2);
        assert!(h.iter().any(|n| n == "Honedge"));
        if !h.iter().any(|n| n == "Aegislash") {
            aeg_moved += 1;
        }
        assert_eq!(counts(&dz), counts(&g));
    }
    assert!(aeg_moved > 100, "the unrevealed Aegislash is re-dealt: {aeg_moved}");
    // reveal all: no stop needed once nothing is left
    let mut g = duel(&pool, "Doublade", "Wall");
    for n in ["Honedge", "Aegislash"] {
        g.p[0].hand.push(id(&pool, n));
    }
    g.step(&pool, Action::Attack(0));
    g.step(&pool, Action::Pick(id(&pool, "Honedge")));
    g.step(&pool, Action::Pick(id(&pool, "Aegislash")));
    assert_eq!(g.p[1].slots[0].damage, 120);
    // reveal nothing
    let mut g = duel(&pool, "Doublade", "Wall");
    g.p[0].hand.push(id(&pool, "Honedge"));
    g.step(&pool, Action::Attack(0));
    g.step(&pool, Action::StopPick);
    assert_eq!(g.p[1].slots[0].damage, 0);
}

#[test]
fn fb_colorful_whip_counts_distinct_types() {
    let pool = pool();
    let mut g = duel(&pool, "Kecleon", "Wall");
    for n in ["Wall", "Wall", "Weak2", "Fiery", "Helper", "Combee"] {
        g.p[0].hand.push(id(&pool, n));
    }
    g.step(&pool, Action::Attack(0));
    assert_eq!(picks(&pool, &g), vec!["Combee", "Fiery", "StopPick", "Wall", "Weak2"]);
    g.step(&pool, Action::Pick(id(&pool, "Weak2")));
    // Combee is Grass too: no second Grass
    assert_eq!(picks(&pool, &g), vec!["Fiery", "StopPick", "Wall"]);
    g.step(&pool, Action::Pick(id(&pool, "Wall")));
    g.step(&pool, Action::Pick(id(&pool, "Fiery")));
    assert_eq!(g.p[1].slots[0].damage, 90, "3 types");
    assert_eq!(g.p[0].hand.len(), 6);
}

// ------------------------------------------------------------------------ the opponent's deck

#[test]
fn fb_mischievous_tentacles_informed_shuffle_and_leak_check() {
    let pool = pool();
    let mut g = duel(&pool, "Inkay", "Wall");
    g.track_info = true;
    stack_top(&pool, &mut g, 1, &["Fiery", "Weak2", "Helper"]);
    g.step(&pool, Action::Attack(0));
    assert_eq!(g.phase, Phase::Choose(0), "you may have them shuffle");
    assert_eq!(g.p[0].peek_n, 1, "looked before deciding");
    let len = g.p[1].deck.len();
    let top = id(&pool, "Helper");
    let mut second_moved = 0;
    for seed in 0..300 {
        let dz = g.determinize(0, seed);
        assert_eq!(dz.p[1].deck.c[len - 1], top, "the card obs looked at stays (seed {seed})");
        if dz.p[1].deck.c[len - 2] != id(&pool, "Weak2") {
            second_moved += 1;
        }
        assert_eq!(counts(&dz), counts(&g));
        // the owner never looked: its own top card is re-dealt
        let dz1 = g.determinize(1, seed);
        assert_eq!(counts(&dz1), counts(&g));
    }
    assert!(second_moved > 50, "only the looked-at card is known: {second_moved}");
    let owner_moved = (0..300).filter(|&s| g.determinize(1, s).p[1].deck.c[len - 1] != top).count();
    assert!(owner_moved > 50, "the owner doesn't know it: {owner_moved}");
    // no: the opponent draws the card I know -> it is a known hand card of theirs
    g.step(&pool, Action::PickOpt(0));
    assert_eq!(g.cur, 1);
    assert_eq!(g.p[0].peek_n, 0);
    assert!(g.p[1].known_hand.as_slice().contains(&top), "the drawn card is known");
    // yes: shuffled, nothing known
    let mut g = duel(&pool, "Inkay", "Wall");
    stack_top(&pool, &mut g, 1, &["Helper"]);
    g.step(&pool, Action::Attack(0));
    g.step(&pool, Action::PickOpt(1));
    assert_eq!(g.p[0].peek_n, 0, "shuffled away");
}

#[test]
fn fb_fortunate_eye_reorders_and_only_the_chooser_knows_the_order() {
    let pool = pool();
    let mut g = duel(&pool, "Gothorita", "Wall");
    g.track_info = true;
    stack_top(&pool, &mut g, 1, &["Water Energy", "Fiery", "Weak2", "Helper", "Fire Energy", "Big ex"]);
    g.p[1].known_top = 2; // the owner knew its top 2 (e.g. after its own search)
    let len = g.p[1].deck.len();
    g.step(&pool, Action::Attack(0));
    assert_eq!(g.phase, Phase::Choose(0));
    assert_eq!(picks(&pool, &g), vec!["Big ex", "Fiery", "Fire Energy", "Helper", "Weak2"], "all 5, no stop");
    let window: Vec<u16> = g.p[1].deck.as_slice()[len - 5..].to_vec();
    for seed in 0..50 {
        let dz = g.determinize(0, seed);
        assert_eq!(&dz.p[1].deck.as_slice()[len - 5..], &window[..], "the window stays while I pick");
    }
    // first pick on top; the 5th settles, the attack ends and the opponent draws the new top card
    let order = ["Fire Energy", "Helper", "Weak2", "Big ex", "Fiery"];
    for n in &order[..4] {
        g.step(&pool, Action::Pick(id(&pool, n)));
    }
    assert_eq!(g.cur, 1);
    assert_eq!(g.p[1].deck.len(), len - 1);
    assert!(g.p[1].known_hand.as_slice().contains(&id(&pool, "Fire Energy")), "the drawn card was known to me");
    let len = len - 1;
    let top4: Vec<String> = names(&pool, &g.p[1].deck.as_slice()[len - 4..]).into_iter().rev().collect();
    assert_eq!(top4, order[1..], "put back in the chosen order");
    assert_eq!(g.p[0].peek_n, 4);
    assert_eq!(g.p[1].known_top, 0, "the owner doesn't know the new order");
    let known: Vec<u16> = g.p[1].deck.as_slice()[len - 4..].to_vec();
    let below = id(&pool, "Water Energy");
    assert_eq!(g.p[1].deck.c[len - 5], below);
    let mut below_moved = 0;
    for seed in 0..300 {
        let dz = g.determinize(0, seed);
        assert_eq!(&dz.p[1].deck.as_slice()[len - 4..], &known[..], "obs keeps the order (seed {seed})");
        if dz.p[1].deck.c[len - 5] != below {
            below_moved += 1;
        }
        assert_eq!(counts(&dz), counts(&g));
    }
    assert!(below_moved > 200, "a card obs never saw is re-dealt: {below_moved}");
    let owner_moved = (0..300).filter(|&s| g.determinize(1, s).p[1].deck.as_slice()[len - 4..] != known[..]).count();
    assert!(owner_moved > 250, "the owner's determinization re-deals its top cards: {owner_moved}");
    // (determinize_with needs 60-card decks: checked in `fb_choice_fuzz_and_leaks`)
    assert_eq!(g.fixed_hidden(0, 1).deck.count_ones(), 4);
    assert_eq!(g.fixed_hidden(1, 1).deck.count_ones(), 0, "the owner knows nothing of its deck");
}

#[test]
fn fb_knowledge_is_dropped_when_the_deck_changes_untracked() {
    let pool = pool();
    let mut g = duel(&pool, "Inkay", "Wall");
    stack_top(&pool, &mut g, 1, &["Helper"]);
    g.step(&pool, Action::Attack(0));
    g.step(&pool, Action::PickOpt(0));
    // the card obs knows is replaced without a tracked move: the ids no longer match, nothing is kept
    let mut h = g;
    let len = h.p[1].deck.len();
    let top = h.p[1].deck.c[len - 1];
    let other = if top == id(&pool, "Helper") { id(&pool, "Wall") } else { id(&pool, "Helper") };
    h.p[1].deck.c[len - 1] = other;
    assert_eq!(h.fixed_hidden(0, 1).deck, 0);
}

// ------------------------------------------------------------------------ Prizes

#[test]
fn fb_searching_eyes_looks_at_a_prize_known_only_to_the_looker() {
    let pool = pool();
    let mut g = duel(&pool, "Blipbug", "Wall");
    g.track_info = true;
    let pz = ["Helper", "Fiery", "Weak2", "Big ex", "Fire Energy", "Water Energy"];
    for (k, n) in pz.iter().enumerate() {
        g.p[1].prizes.c[k] = id(&pool, n);
    }
    g.step(&pool, Action::Attack(0));
    assert_eq!(legal(&pool, &g), (0..6).map(Action::PickOpt).collect::<Vec<_>>(), "any of the 6");
    g.step(&pool, Action::PickOpt(2));
    assert_eq!(g.p[0].pz_seen, 1 << 2);
    let mut others_moved = 0;
    for seed in 0..300 {
        let dz = g.determinize(0, seed);
        assert_eq!(dz.p[1].prizes.c[2], id(&pool, "Weak2"), "the looked-at Prize stays (seed {seed})");
        if dz.p[1].prizes.c[0] != id(&pool, "Helper") {
            others_moved += 1;
        }
        assert_eq!(counts(&dz), counts(&g));
    }
    assert!(others_moved > 200, "the other Prizes are re-dealt: {others_moved}");
    let owner_moved = (0..300).filter(|&s| g.determinize(1, s).p[1].prizes.c[2] != id(&pool, "Weak2")).count();
    assert!(owner_moved > 200, "the Prize's owner doesn't know it: {owner_moved}");
    assert_eq!(g.fixed_hidden(1, 1).prizes, 0);
    // a second look offers only the Prizes not seen yet; a face-up Prize isn't offered either
    let mut g2 = duel(&pool, "Blipbug", "Wall");
    for (k, n) in pz.iter().enumerate() {
        g2.p[1].prizes.c[k] = id(&pool, n);
    }
    g2.p[0].pz_seen = 1 << 2;
    g2.p[0].pz_c[2] = id(&pool, "Weak2");
    g2.p[1].prize_up = 1 << 5;
    g2.step(&pool, Action::Attack(0));
    assert_eq!(legal(&pool, &g2).len(), 4);
    g2.step(&pool, Action::PickOpt(3));
    assert_eq!(g2.p[0].pz_seen, 1 << 2 | 1 << 4, "option 3 = the 4th unseen face-down Prize");
    // the owner takes the looked-at Prize (the last one): it is a known card of their hand
    let mut g3 = duel(&pool, "Blipbug", "Wall");
    g3.track_info = true;
    for (k, n) in pz.iter().enumerate() {
        g3.p[1].prizes.c[k] = id(&pool, n);
    }
    g3.step(&pool, Action::Attack(0));
    g3.step(&pool, Action::PickOpt(5));
    assert_eq!(g3.cur, 1);
    let taker = id(&pool, "Taker");
    g3.p[1].hand.push(taker);
    let h = g3.p[1].hand.position(taker).unwrap() as u8;
    g3.step(&pool, Action::Trainer(h, 0));
    assert_eq!(g3.p[1].prizes.len(), 5);
    assert!(g3.p[1].known_hand.as_slice().contains(&id(&pool, "Water Energy")), "the taken Prize was known");
    assert_eq!(g3.p[0].pz_seen, 0);
}

// ------------------------------------------------------------------------ Familial March

#[test]
fn fb_familial_march_benches_evolution_pokemon() {
    let pool = pool();
    let mut g = duel(&pool, "Maushold", "Wall");
    stack_top(&pool, &mut g, 0, &["Maushold", "Tandemaus", "Maushold ex", "Maushold", "Helper"]);
    g.step(&pool, Action::Attack(0));
    assert_eq!(picks(&pool, &g), vec!["Maushold", "Maushold ex", "StopPick"], "only the named cards, any Stage");
    g.step(&pool, Action::Pick(id(&pool, "Maushold ex")));
    g.step(&pool, Action::Pick(id(&pool, "Maushold")));
    assert_eq!(g.p[0].n, 3);
    assert_eq!(names(&pool, &[g.p[0].slots[1].top(), g.p[0].slots[2].top()]), vec!["Maushold ex", "Maushold"]);
    // full Bench: nothing to bench
    let mut g = duel(&pool, "Maushold", "Wall");
    for _ in 0..5 {
        put(&mut g, 0, id(&pool, "Tandemaus"));
    }
    stack_top(&pool, &mut g, 0, &["Maushold"]);
    g.step(&pool, Action::Attack(0));
    assert_eq!(g.cur, 1, "nothing to decide");
}

// ------------------------------------------------------------------------ Supernatural Shapeshifter

#[test]
fn fb_shapeshifter_uses_a_mode_supporter() {
    let pool = pool();
    let mut g = duel(&pool, "Ninetales", "Wall");
    let b = put(&mut g, 0, id(&pool, "Fiery"));
    stack_top(&pool, &mut g, 0, &["Kieran"]);
    g.step(&pool, Action::Attack(0));
    assert_eq!(legal(&pool, &g), vec![Action::PickOpt(0), Action::PickOpt(1)], "Kieran's two modes");
    g.step(&pool, Action::PickOpt(0));
    // one Benched Pokémon: the switch settles
    assert_eq!(pool.card(g.p[0].slots[0].top()).name, "Fiery");
    assert_eq!(pool.card(g.p[0].slots[b].top()).name, "Ninetales");
    assert!(g.p[0].discard.as_slice().contains(&id(&pool, "Kieran")));
    // no Bench: only the second mode
    let mut g = duel(&pool, "Ninetales", "Wall");
    stack_top(&pool, &mut g, 0, &["Kieran"]);
    g.step(&pool, Action::Attack(0));
    assert_eq!(g.cur, 1, "a single option settles");
    // without `costs` (the old encoding) a mode Supporter does nothing
    let mut g = duel(&pool, "Old Ninetales", "Wall");
    put(&mut g, 0, id(&pool, "Fiery"));
    stack_top(&pool, &mut g, 0, &["Kieran"]);
    g.step(&pool, Action::Attack(0));
    assert_eq!(pool.card(g.p[0].slots[0].top()).name, "Old Ninetales");
}

#[test]
fn fb_shapeshifter_pays_a_discard_cost() {
    let pool = pool();
    let mut g = duel(&pool, "Ninetales", "Wall");
    for n in ["Helper", "Wall", "Fiery"] {
        g.p[0].hand.push(id(&pool, n));
    }
    stack_top(&pool, &mut g, 0, &["Iris"]);
    g.step(&pool, Action::Attack(0));
    // the only Supporter: its option settles, then I pick the card to discard
    assert_eq!(g.phase, Phase::Choose(0));
    assert_eq!(picks(&pool, &g), vec!["Fiery", "Helper", "Wall"], "1 card must go");
    g.step(&pool, Action::Pick(id(&pool, "Wall")));
    assert_eq!(g.p[0].hand.len(), 6, "drew until 6");
    let mut disc = names(&pool, g.p[0].discard.as_slice());
    disc.sort();
    assert_eq!(disc, vec!["Iris", "Wall"]);
    // exactly 1 card in hand: it is the cost, no decision
    let mut g = duel(&pool, "Ninetales", "Wall");
    g.p[0].hand.push(id(&pool, "Helper"));
    stack_top(&pool, &mut g, 0, &["Iris"]);
    g.step(&pool, Action::Attack(0));
    assert_eq!(g.p[0].discard.len(), 2);
    assert_eq!(g.p[0].hand.len(), 6);
    // empty hand: the cost can't be paid, nothing happens
    let mut g = duel(&pool, "Ninetales", "Wall");
    stack_top(&pool, &mut g, 0, &["Iris"]);
    g.step(&pool, Action::Attack(0));
    assert_eq!(g.p[0].hand.len(), 0);
    assert_eq!(names(&pool, g.p[0].discard.as_slice()), vec!["Iris"]);
}

// ------------------------------------------------------------------------ Mischievous Painting

#[test]
fn fb_mischievous_painting_attaches_from_their_discard_to_their_pokemon() {
    let pool = pool();
    let mut g = duel(&pool, "Grafaiai", "Wall");
    let b = put(&mut g, 1, id(&pool, "Fiery"));
    for n in ["Fire Energy", "Water Energy", "Helper", "Fire Energy", "Fire Energy"] {
        g.p[1].discard.push(id(&pool, n));
    }
    g.p[0].discard.push(id(&pool, "Water Energy"));
    g.step(&pool, Action::Attack(0));
    assert_eq!(g.phase, Phase::Choose(0), "I choose");
    assert_eq!(picks(&pool, &g), vec!["Fire Energy", "StopPick", "Water Energy"], "their Energy cards");
    g.step(&pool, Action::Pick(id(&pool, "Water Energy")));
    // the recipient: one of their Pokémon
    assert_eq!(legal(&pool, &g), vec![Action::PickSlot(1 << 4), Action::PickSlot(1 << 4 | b as u8)]);
    g.step(&pool, Action::PickSlot(1 << 4 | b as u8));
    g.step(&pool, Action::Pick(id(&pool, "Fire Energy")));
    g.step(&pool, Action::PickSlot(1 << 4));
    g.step(&pool, Action::StopPick);
    assert_eq!(g.p[1].slots[b].n_energy, 1);
    assert_eq!(g.p[1].slots[0].n_energy, 1);
    assert_eq!(g.p[1].discard.len(), 3);
    assert_eq!(g.p[0].discard.len(), 1, "my discard pile is untouched");
    assert_eq!(g.p[0].slots[0].n_energy, 0);
    // a Pokémon protected from effects of attacks (Mist Energy) is not a recipient
    let mut g = duel(&pool, "Grafaiai", "Wall");
    let b = put(&mut g, 1, id(&pool, "Fiery"));
    attach(&pool, &mut g, 1, b, id(&pool, "Mist Energy"));
    g.p[1].discard.push(id(&pool, "Fire Energy"));
    g.step(&pool, Action::Attack(0));
    g.step(&pool, Action::Pick(id(&pool, "Fire Energy")));
    assert_eq!(g.p[1].slots[0].n_energy, 1, "the only legal recipient settles");
    assert_eq!(g.p[1].slots[b].n_energy, 1);
}

// ------------------------------------------------------------------------ fuzz + leaks

/// Random play over this pool with tracking on: card counts, no single-option decision, and what the observer
/// looked at (deck positions, Prizes) is identical in every `determinize` / `determinize_with`.
#[test]
fn fb_choice_fuzz_and_leaks() {
    use ptcg::oppmodel::DeckModel;
    let pool = pool();
    let mut rng = Rng::new(77);
    let mut list = ActList::new();
    let decks: Vec<Vec<u16>> = (0..6).map(|_| deck::random_deck(&pool, &mut rng)).collect();
    let model = DeckModel::from_lists(&pool, decks.iter().enumerate().map(|(i, d)| (format!("t/{:02}_FB{}", i + 1, i % 2), d.clone())).collect(), &[]);
    let mut peeks = 0;
    for gi in 0..500u64 {
        let d0 = deck::random_deck(&pool, &mut rng);
        let d1 = deck::random_deck(&pool, &mut rng);
        let mut g = Game::new(&pool, &d0, &d1, gi);
        g.track_info = gi % 2 == 0;
        let mut steps = 0u64;
        while !g.is_over() && steps < 5000 {
            g.legal(&pool, &mut list);
            assert!(list.n > 0);
            if let Phase::Choose(_) = g.phase {
                assert!(list.n > 1, "single-option decision surfaced: {:?}", g.choice);
            }
            if g.turn > 0 && steps % 3 == 0 {
                let obs = g.actor();
                let o = 1 - obs;
                let fx = g.fixed_hidden(obs, o);
                if g.p[obs].peek_n > 0 || g.p[obs].pz_seen != 0 {
                    peeks += 1;
                }
                let dz = g.determinize(obs, steps);
                assert_eq!(counts(&dz), counts(&g), "game {gi} step {steps}");
                for (i, &c) in g.p[o].deck.as_slice().iter().enumerate() {
                    if fx.deck & (1 << i) != 0 {
                        assert_eq!(dz.p[o].deck.c[i], c, "known deck card kept");
                    }
                }
                for k in 0..g.p[o].prizes.len() {
                    if fx.prizes & (1 << k) != 0 {
                        assert_eq!(dz.p[o].prizes.c[k], g.p[o].prizes.c[k], "known Prize kept");
                    }
                }
                if g.track_info {
                    let post = model.posterior(&g, o);
                    let dw = g.determinize_with(&pool, obs, steps, &post, &model);
                    assert_eq!(counts(&dw), counts(&g));
                    for (i, &c) in g.p[o].deck.as_slice().iter().enumerate() {
                        if fx.deck & (1 << i) != 0 {
                            assert_eq!(dw.p[o].deck.c[i], c, "known deck card kept (determinize_with)");
                        }
                    }
                    for k in 0..g.p[o].prizes.len() {
                        if fx.prizes & (1 << k) != 0 {
                            assert_eq!(dw.p[o].prizes.c[k], g.p[o].prizes.c[k], "known Prize kept (determinize_with)");
                        }
                    }
                }
            }
            let a = list.a[rng.below(list.n as u32) as usize];
            g.step(&pool, a);
            assert_eq!(counts(&g), (60, 60), "game {gi} step {steps} after {a:?}");
            steps += 1;
        }
    }
    assert!(peeks > 100, "the fuzz reached states with knowledge: {peeks}");
}

// ------------------------------------------------------------------------ real pool

const FINAL_B: [&str; 13] = ["dlr-6", "me5-9", "dlr-58", "dlr-3", "mep-67", "dlr-83", "sv6pt5-33", "rsv10pt5-42", "sv10-88", "sv10-15", "sv8-158", "me1-20", "sv8-121"];

#[test]
fn fb_real_cards_are_exact() {
    let Ok(text) = std::fs::read_to_string("data/coverage.json") else { return };
    let cov: serde_json::Value = serde_json::from_str(&text).unwrap();
    for k in FINAL_B {
        if let Some(s) = cov["status"].get(k) {
            assert_eq!(s.as_str(), Some("exact"), "{k}");
        }
    }
}

#[test]
fn fb_real_pool_fuzz_with_the_new_cards() {
    let Ok(pool) = Pool::load("data/real_cards.json") else { return };
    let mut new: Vec<u16> = FINAL_B.iter().filter_map(|k| pool.id(k)).collect();
    for n in ["Kieran", "Canari", "Iris's Fighting Spirit", "Morty's Conviction", "Honedge", "Aegislash", "Tandemaus"] {
        if let Some(c) = pool.id(n) {
            new.push(c);
        }
    }
    assert!(new.len() >= 13, "{} of the cards are in the pool", new.len());
    let mut rng = Rng::new(46);
    let mut list = ActList::new();
    let deck_of = |rng: &mut Rng| -> Vec<u16> {
        let mut d = deck::random_deck(&pool, rng);
        let mut k = 0;
        for _ in 0..5 {
            let c = new[rng.below(new.len() as u32) as usize];
            let mut put = 0;
            for x in d.iter_mut() {
                if put == 4 || k >= 20 {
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
    for gi in 0..200u64 {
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
            assert_eq!(counts(&g), (60, 60), "game {gi} step {steps} after {a:?}");
            if steps % 7 == 0 && g.turn > 0 && !g.is_over() {
                let obs = g.actor();
                assert_eq!(counts(&g.determinize(obs, steps)), (60, 60));
            }
            steps += 1;
        }
    }
}
