//! Rules that decide three archetypes the meta check (decks/meta_check/report.md) flagged: Crustle (anti-ex wall),
//! Slowking (Seek Inspiration engine) and Team Rocket's Honchkrow. Every test uses the real card pool
//! (`data/real_cards.json`; skipped when it is absent) and plays the real attacks / Abilities through `Game::step`,
//! so the card data and the engine are checked together against the printed texts:
//!
//! - Crustle sv10-12 Mysterious Rock Inn: "Prevent all damage done to this Pokémon by attacks from your opponent's
//!   Pokémon ex." Damage only (counters placed by attacks / Abilities are not damage), from ex attackers only,
//!   on the Bench too.
//! - Mist Energy sv5-161: "Prevent all effects of attacks used by your opponent's Pokémon done to the Pokémon this
//!   card is attached to. (... Damage is not an effect.)"
//! - Spiky Energy sv9-159: 2 counters on the Attacking Pokémon only when the Active holder "is damaged".
//! - Slowking sv7-58 Seek Inspiration: "Discard the top card of your deck, and if that card is a Pokémon that
//!   doesn't have a Rule Box, choose 1 of its attacks and use it as this attack."
//! - Ciphermaniac's Codebreaking sv8pt5-104: "Search your deck for 2 cards, shuffle your deck, then put those
//!   cards on top of it in any order."
//! - Lillie's Clefairy ex me2pt5-76 Fairy Zone: "The Weakness of each of your opponent's Dragon Pokémon in play is
//!   now Psychic."
//! - Team Rocket's Honchkrow me2pt5-127 Rocket Feathers: "You may discard any number of Supporter cards that have
//!   'Team Rocket' in their name from your hand, and this attack does 60 damage for each card you discarded."
//! - Team Rocket's Mimikyu me2pt5-97 Gemstone Mimicry: "Choose 1 of your opponent's Active Tera Pokémon's attacks
//!   and use it as this attack."
//! - Team Rocket's Articuno sv10-51 Repelling Veil: "Prevent all effects of attacks used by your opponent's Pokémon
//!   done to your Basic Team Rocket's Pokémon. (... Damage is not an effect.)"

use ptcg::cards::*;
use ptcg::state::*;

fn real() -> Option<Pool> {
    Pool::load("data/real_cards.json").ok()
}

fn id(pool: &Pool, s: &str) -> u16 {
    pool.id(s).unwrap_or_else(|| panic!("no card {s}"))
}

/// Turn-3 main phase for player 0, empty boards, 6 Prizes each, decks of 10 basic Psychic Energy.
fn blank(pool: &Pool) -> Game {
    let fill = id(pool, "swsh12pt5-156");
    let d = vec![fill; 60];
    let mut g = Game::new(pool, &d, &d, 1);
    for q in 0..2 {
        let pl = &mut g.p[q];
        pl.hand.clear();
        pl.deck.clear();
        pl.prizes.clear();
        pl.discard.clear();
        pl.n = 0;
        for _ in 0..6 {
            pl.prizes.push(fill);
        }
        for _ in 0..10 {
            pl.deck.push(fill);
        }
    }
    g.phase = Phase::Main;
    g.turn = 3;
    g.cur = 0;
    g.first = 0;
    g
}

/// Put card `c` into play for q (Active first, then Bench); evolutions are stacked on their real basics where given.
fn put(g: &mut Game, q: usize, stack: &[u16]) -> usize {
    let pl = &mut g.p[q];
    let s = pl.n as usize;
    let mut sl = Slot::new(stack[0], 0);
    for &c in &stack[1..] {
        sl.stack[sl.depth as usize] = c;
        sl.depth += 1;
    }
    sl.uid = pl.next_uid;
    pl.next_uid += 1;
    pl.slots[s] = sl;
    pl.n += 1;
    s
}

/// Attach energy card `c` directly (no on-attach effects), counting what it provides.
fn energize(pool: &Pool, g: &mut Game, q: usize, s: usize, c: u16, n: usize) {
    let d = pool.card(c);
    for _ in 0..n {
        let sl = &mut g.p[q].slots[s];
        sl.energy[sl.n_energy as usize] = c;
        sl.n_energy += 1;
        for t in 0..N_TYPES {
            sl.ecount[t] += d.provides[t];
        }
        sl.eany += d.provides_any;
        sl.etotal += d.provides_total + d.provides_any;
    }
}

fn legal(pool: &Pool, g: &Game) -> Vec<Action> {
    let mut l = ActList::new();
    g.legal(pool, &mut l);
    l.as_slice().to_vec()
}

fn attack_named(pool: &Pool, g: &Game, name: &str) -> Action {
    let d = pool.card(g.p[g.cur as usize].slots[0].top());
    let i = d.attacks.iter().position(|a| a.name.as_str() == name).unwrap_or_else(|| panic!("no attack {name}"));
    let a = Action::Attack(i as u8);
    assert!(legal(pool, g).contains(&a), "{name} not legal: {:?}", legal(pool, g));
    a
}

/// Resolve open choices of player `who` with `pick` (None = first legal option) until the game leaves them.
fn drive(pool: &Pool, g: &mut Game, who: u8, mut pick: impl FnMut(&Game, &[Action]) -> Option<Action>) {
    let mut n = 0;
    while g.phase == Phase::Choose(who) {
        let l = legal(pool, g);
        let a = pick(g, &l).unwrap_or(l[0]);
        assert!(l.contains(&a), "{a:?} not in {l:?}");
        g.step(pool, a);
        n += 1;
        assert!(n < 200, "choice loop");
    }
}

fn dmg(g: &Game, q: usize, s: usize) -> u16 {
    g.p[q].slots[s].damage
}

// ======================================================================================= Crustle

#[test]
fn crustle_card_data_matches_text() {
    let Some(pool) = real() else { return };
    let c = pool.card(id(&pool, "sv10-12"));
    assert_eq!((c.hp, c.attacks[0].damage), (150, 120));
    let ab = c.ability.as_ref().unwrap();
    assert!(matches!(ab.effects[..], [Effect::PassiveImmune { .. }]));
    assert!(pool.card(id(&pool, "sv5-161")).prevent_effects, "Mist Energy prevents attack effects");
}

/// Dragapult ex Phantom Dive into an Active Crustle: the 200 is prevented, the 6 counters still go on Benched
/// Pokémon, Benched Crustle included (counters are not damage).
#[test]
fn crustle_phantom_dive_counters_land_on_bench_crustle() {
    let Some(pool) = real() else { return };
    let (dw, cr, drag) = (id(&pool, "sv10-11"), id(&pool, "sv10-12"), id(&pool, "me2pt5-160"));
    let mut g = blank(&pool);
    let a = put(&mut g, 0, &[id(&pool, "me2pt5-158"), id(&pool, "me2pt5-159"), drag]);
    energize(&pool, &mut g, 0, a, id(&pool, "swsh12pt5-153"), 1);
    energize(&pool, &mut g, 0, a, id(&pool, "swsh12pt5-156"), 1);
    put(&mut g, 1, &[dw, cr]);
    let b = put(&mut g, 1, &[dw, cr]);
    let act = attack_named(&pool, &g, "Phantom Dive");
    g.step(&pool, act);
    // every counter onto the Benched Crustle
    drive(&pool, &mut g, 0, |_, l| l.iter().copied().find(|a| *a == Action::PickSlot(1 << 4 | b as u8)));
    assert_eq!(dmg(&g, 1, 0), 0, "Active Crustle takes no damage from an ex attack");
    assert_eq!(dmg(&g, 1, b), 60, "6 Phantom Dive counters on the Benched Crustle");
}

/// Mist Energy on a Benched Crustle stops the Phantom Dive counters (an effect of an attack).
#[test]
fn crustle_mist_energy_blocks_phantom_dive_counters() {
    let Some(pool) = real() else { return };
    let (dw, cr, drag) = (id(&pool, "sv10-11"), id(&pool, "sv10-12"), id(&pool, "me2pt5-160"));
    let mut g = blank(&pool);
    let a = put(&mut g, 0, &[id(&pool, "me2pt5-158"), id(&pool, "me2pt5-159"), drag]);
    energize(&pool, &mut g, 0, a, id(&pool, "swsh12pt5-153"), 1);
    energize(&pool, &mut g, 0, a, id(&pool, "swsh12pt5-156"), 1);
    put(&mut g, 1, &[dw, cr]);
    let b = put(&mut g, 1, &[dw, cr]);
    let k = put(&mut g, 1, &[id(&pool, "me1-104")]);
    energize(&pool, &mut g, 1, b, id(&pool, "sv5-161"), 1);
    let act = attack_named(&pool, &g, "Phantom Dive");
    g.step(&pool, act);
    let mut offered_mist = false;
    drive(&pool, &mut g, 0, |_, l| {
        offered_mist |= l.contains(&Action::PickSlot(1 << 4 | b as u8));
        None
    });
    assert!(!offered_mist, "Mist Energy Crustle must not be a counter target");
    assert_eq!(dmg(&g, 1, b), 0);
    assert_eq!(dmg(&g, 1, k), 60, "all 6 counters on the Kangaskhan");
}

/// Abilities are not attacks: Munkidori's Adrena-Brain moves counters onto Crustle, even through Mist Energy,
/// and Dusknoir's Cursed Blast puts 13 counters on it.
#[test]
fn crustle_ability_counters_go_through() {
    let Some(pool) = real() else { return };
    let (dw, cr) = (id(&pool, "sv10-11"), id(&pool, "sv10-12"));
    // Munkidori
    let mut g = blank(&pool);
    let m = put(&mut g, 0, &[id(&pool, "me2pt5-99")]);
    energize(&pool, &mut g, 0, m, id(&pool, "swsh12pt5-158"), 1);
    g.p[0].slots[m].damage = 50;
    let c = put(&mut g, 1, &[dw, cr]);
    energize(&pool, &mut g, 1, c, id(&pool, "sv5-161"), 1);
    assert!(legal(&pool, &g).contains(&Action::Ability(m as u8)));
    g.step(&pool, Action::Ability(m as u8));
    drive(&pool, &mut g, 0, |_, l| {
        l.iter().copied().find(|a| *a == Action::PickSlot(1 << 4 | c as u8)).or_else(|| l.iter().copied().filter(|a| matches!(a, Action::PickOpt(_))).last())
    });
    assert_eq!(dmg(&g, 1, c), 30, "Adrena-Brain moved 3 counters onto Mist-Energy Crustle");
    // Dusknoir
    let mut g = blank(&pool);
    put(&mut g, 0, &[id(&pool, "me2pt5-158")]);
    let dn = put(&mut g, 0, &[id(&pool, "sv8pt5-35"), id(&pool, "sv8pt5-36"), id(&pool, "sv8pt5-37")]);
    let c = put(&mut g, 1, &[dw, cr]);
    put(&mut g, 1, &[id(&pool, "me1-104")]);
    g.step(&pool, Action::Ability(dn as u8));
    drive(&pool, &mut g, 0, |_, l| l.iter().copied().find(|a| *a == Action::PickSlot(1 << 4 | c as u8)));
    assert_eq!(dmg(&g, 1, c), 130, "Cursed Blast's 13 counters on Crustle");
}

/// Non-ex attackers damage Crustle normally; ex attacks into its partners (Mega Kangaskhan ex) are not prevented.
#[test]
fn crustle_only_stops_ex_attackers_and_only_itself() {
    let Some(pool) = real() else { return };
    let (dw, cr) = (id(&pool, "sv10-11"), id(&pool, "sv10-12"));
    // Drakloak (not ex) Dragon Headbutt 70
    let mut g = blank(&pool);
    let a = put(&mut g, 0, &[id(&pool, "me2pt5-158"), id(&pool, "me2pt5-159")]);
    energize(&pool, &mut g, 0, a, id(&pool, "swsh12pt5-153"), 1);
    energize(&pool, &mut g, 0, a, id(&pool, "swsh12pt5-156"), 1);
    put(&mut g, 1, &[dw, cr]);
    let act = attack_named(&pool, &g, "Dragon Headbutt");
    g.step(&pool, act);
    drive(&pool, &mut g, 0, |_, _| None);
    assert_eq!(dmg(&g, 1, 0), 70);
    // Dragapult ex into an Active Mega Kangaskhan ex next to a Benched Crustle
    let mut g = blank(&pool);
    let a = put(&mut g, 0, &[id(&pool, "me2pt5-158"), id(&pool, "me2pt5-159"), id(&pool, "me2pt5-160")]);
    energize(&pool, &mut g, 0, a, id(&pool, "swsh12pt5-153"), 1);
    energize(&pool, &mut g, 0, a, id(&pool, "swsh12pt5-156"), 1);
    put(&mut g, 1, &[id(&pool, "me1-104")]);
    put(&mut g, 1, &[dw, cr]);
    let act = attack_named(&pool, &g, "Phantom Dive");
    g.step(&pool, act);
    drive(&pool, &mut g, 0, |_, _| None);
    assert_eq!(dmg(&g, 1, 0), 200, "Kangaskhan takes the full 200");
}

/// Spiky Energy on the Active Crustle: no "damaged" trigger when the ex attack's damage is prevented; it does
/// trigger against a non-ex attacker.
#[test]
fn crustle_spiky_energy_needs_damage() {
    let Some(pool) = real() else { return };
    let (dw, cr, spiky) = (id(&pool, "sv10-11"), id(&pool, "sv10-12"), id(&pool, "sv9-159"));
    for (atk_stack, name, expect) in [
        (vec![id(&pool, "me2pt5-158"), id(&pool, "me2pt5-159"), id(&pool, "me2pt5-160")], "Phantom Dive", 0u16),
        (vec![id(&pool, "me2pt5-158"), id(&pool, "me2pt5-159")], "Dragon Headbutt", 20),
    ] {
        let mut g = blank(&pool);
        let a = put(&mut g, 0, &atk_stack);
        energize(&pool, &mut g, 0, a, id(&pool, "swsh12pt5-153"), 1);
        energize(&pool, &mut g, 0, a, id(&pool, "swsh12pt5-156"), 1);
        let c = put(&mut g, 1, &[dw, cr]);
        energize(&pool, &mut g, 1, c, spiky, 1);
        put(&mut g, 1, &[id(&pool, "me1-104")]);
        let act = attack_named(&pool, &g, name);
        g.step(&pool, act);
        drive(&pool, &mut g, 0, |_, _| None);
        assert_eq!(dmg(&g, 0, a), expect, "{name}: Spiky Energy counters on the attacker");
    }
}

/// Dwebble's Ascension evolves it into Crustle from the deck on the turn it is played.
#[test]
fn crustle_dwebble_ascension() {
    let Some(pool) = real() else { return };
    let (dw, cr) = (id(&pool, "sv10-11"), id(&pool, "sv10-12"));
    let mut g = blank(&pool);
    let a = put(&mut g, 0, &[dw]);
    g.p[0].slots[a].entered = 3;
    energize(&pool, &mut g, 0, a, id(&pool, "me3-86"), 1);
    g.p[0].deck.push(cr);
    put(&mut g, 1, &[id(&pool, "me1-104")]);
    let act = attack_named(&pool, &g, "Ascension");
    g.step(&pool, act);
    drive(&pool, &mut g, 0, |_, l| l.iter().copied().find(|a| *a == Action::Pick(cr)));
    assert_eq!(g.p[0].slots[a].top(), cr);
}

// ======================================================================================= Slowking

/// Codebreaking stacks two chosen cards in a chosen order; Seek Inspiration then mills Kyurem and uses Trifrost:
/// 110 to 3 opposing Pokémon, Psychic Weakness from Lillie's Clefairy ex's Fairy Zone doubles it on the Active
/// Dragapult ex (Benched ones take no Weakness), and Slowking's own Energy is discarded.
#[test]
fn slowking_codebreaking_then_trifrost_with_fairy_zone() {
    let Some(pool) = real() else { return };
    let (sk, ky, mg, code) = (id(&pool, "sv7-58"), id(&pool, "sv6pt5-47"), id(&pool, "me4-61"), id(&pool, "sv8pt5-104"));
    let drag = [id(&pool, "me2pt5-158"), id(&pool, "me2pt5-159"), id(&pool, "me2pt5-160")];
    let mut g = blank(&pool);
    let s = put(&mut g, 0, &[id(&pool, "sv7-57"), sk]);
    put(&mut g, 0, &[id(&pool, "me2pt5-76")]);
    energize(&pool, &mut g, 0, s, id(&pool, "swsh12pt5-156"), 2);
    g.p[0].deck.push(ky);
    g.p[0].deck.push(mg);
    g.p[0].hand.push(code);
    put(&mut g, 1, &drag);
    put(&mut g, 1, &drag);
    put(&mut g, 1, &[id(&pool, "me2pt5-158")]);
    // Codebreaking: pick Kyurem and Metagross; put Kyurem on top
    let h = g.p[0].hand.position(code).unwrap() as u8;
    let play = legal(&pool, &g).into_iter().find(|a| matches!(a, Action::Trainer(x, _) if *x == h)).unwrap();
    g.step(&pool, play);
    let mut order = vec![];
    drive(&pool, &mut g, 0, |_, l| {
        // pick Metagross first so that Kyurem goes on top (the second card put back lands on top), whatever the order
        // semantics, we verify the top card below
        let a = if order.is_empty() && l.contains(&Action::Pick(mg)) { Action::Pick(mg) } else if l.contains(&Action::Pick(ky)) { Action::Pick(ky) } else { l[0] };
        order.push(a);
        Some(a)
    });
    let top = *g.p[0].deck.as_slice().last().unwrap();
    let second = g.p[0].deck.as_slice()[g.p[0].deck.len() - 2];
    assert!([ky, mg].contains(&top) && [ky, mg].contains(&second) && top != second, "the 2 chosen cards are on top");
    if top != ky {
        // the other order: reverse with a second game is overkill; just swap the two for the attack below
        let n = g.p[0].deck.len();
        g.p[0].deck.as_mut_slice().swap(n - 1, n - 2);
    }
    let act = attack_named(&pool, &g, "Seek Inspiration");
    g.step(&pool, act);
    drive(&pool, &mut g, 0, |_, l| {
        // target the Active and both Benched
        l.iter().copied().find(|a| matches!(a, Action::PickSlot(x) if x >> 4 == 1))
    });
    assert!(g.p[0].discard.as_slice().contains(&ky), "Kyurem milled");
    assert_eq!(g.p[0].slots[s].n_energy, 0, "Trifrost discards Slowking's Energy");
    assert_eq!(dmg(&g, 1, 0), 220, "220 on the Active Dragapult ex (Psychic Weakness from Fairy Zone)");
    assert_eq!(dmg(&g, 1, 1), 0, "a Benched Tera Pokémon (Dragapult ex) can't be damaged by attacks: only 2 legal targets");
    assert!(g.p[1].discard.as_slice().contains(&drag[0]) && g.p[1].n == 2, "the Benched Dreepy (70) is knocked out");
}

/// The order Codebreaking leaves: both orders are reachable.
#[test]
fn slowking_codebreaking_any_order() {
    let Some(pool) = real() else { return };
    let (ky, mg, code) = (id(&pool, "sv6pt5-47"), id(&pool, "me4-61"), id(&pool, "sv8pt5-104"));
    let mut tops = std::collections::HashSet::new();
    for first in [ky, mg] {
        let mut g = blank(&pool);
        put(&mut g, 0, &[id(&pool, "sv7-57"), id(&pool, "sv7-58")]);
        put(&mut g, 1, &[id(&pool, "me2pt5-158")]);
        g.p[0].deck.push(ky);
        g.p[0].deck.push(mg);
        g.p[0].hand.push(code);
        let h = g.p[0].hand.position(code).unwrap() as u8;
        let play = legal(&pool, &g).into_iter().find(|a| matches!(a, Action::Trainer(x, _) if *x == h)).unwrap();
        g.step(&pool, play);
        let mut k = 0;
        drive(&pool, &mut g, 0, |_, l| {
            k += 1;
            let want = if k == 1 { first } else if first == ky { mg } else { ky };
            l.iter().copied().find(|a| *a == Action::Pick(want))
        });
        tops.insert(*g.p[0].deck.as_slice().last().unwrap());
    }
    assert_eq!(tops.len(), 2, "either card can be put on top");
}

/// Seek Inspiration mills a Rule-Box Pokémon (or a Trainer): nothing happens, the card is still discarded.
#[test]
fn slowking_seek_inspiration_whiffs_on_rule_box() {
    let Some(pool) = real() else { return };
    let mew = id(&pool, "me55-66");
    let mut g = blank(&pool);
    let s = put(&mut g, 0, &[id(&pool, "sv7-57"), id(&pool, "sv7-58")]);
    energize(&pool, &mut g, 0, s, id(&pool, "swsh12pt5-156"), 2);
    g.p[0].deck.push(mew);
    put(&mut g, 1, &[id(&pool, "me2pt5-158")]);
    let act = attack_named(&pool, &g, "Seek Inspiration");
    g.step(&pool, act);
    drive(&pool, &mut g, 0, |_, _| None);
    assert!(g.p[0].discard.as_slice().contains(&mew));
    assert_eq!(dmg(&g, 1, 0), 0);
}

/// Seek Inspiration -> Zeraora Thunder Raid: 210 to a Benched Pokémon ex only (a non-ex Benched one can't be
/// chosen), Slowking's Energy discarded.
#[test]
fn slowking_thunder_raid_snipes_bench_ex() {
    let Some(pool) = real() else { return };
    let zer = id(&pool, "sv10-78");
    let mut g = blank(&pool);
    let s = put(&mut g, 0, &[id(&pool, "sv7-57"), id(&pool, "sv7-58")]);
    energize(&pool, &mut g, 0, s, id(&pool, "swsh12pt5-156"), 2);
    g.p[0].deck.push(zer);
    put(&mut g, 1, &[id(&pool, "me2pt5-158")]);
    let small = put(&mut g, 1, &[id(&pool, "me2pt5-158")]);
    let ex = put(&mut g, 1, &[id(&pool, "me3-62")]);
    let act = attack_named(&pool, &g, "Seek Inspiration");
    g.step(&pool, act);
    let mut saw_small = false;
    drive(&pool, &mut g, 0, |g, l| {
        if g.choice.kind == ChoiceKind::PickOpt {
            return Some(Action::PickOpt(1)); // Thunder Raid, Zeraora's second attack
        }
        saw_small |= l.contains(&Action::PickSlot(1 << 4 | small as u8));
        l.iter().copied().find(|a| *a == Action::PickSlot(1 << 4 | ex as u8))
    });
    assert!(!saw_small, "Thunder Raid targets Benched Pokémon ex only");
    assert!(g.p[1].discard.as_slice().contains(&id(&pool, "me3-62")) || dmg(&g, 1, ex) == 210, "210 on Meowth ex");
    assert_eq!(g.p[0].slots[s].n_energy, 0);
}

/// Academy at Night: either player may put a card from hand on top of their deck once during their turn.
#[test]
fn slowking_academy_at_night_top_deck() {
    let Some(pool) = real() else { return };
    let (acad, ky) = (id(&pool, "sv6pt5-54"), id(&pool, "sv6pt5-47"));
    let mut g = blank(&pool);
    put(&mut g, 0, &[id(&pool, "sv7-57"), id(&pool, "sv7-58")]);
    put(&mut g, 1, &[id(&pool, "me2pt5-158")]);
    g.stadium = acad;
    g.stadium_owner = 1;
    g.p[0].hand.push(ky);
    assert!(legal(&pool, &g).contains(&Action::StadiumAct), "the non-owner may use it too");
    g.step(&pool, Action::StadiumAct);
    drive(&pool, &mut g, 0, |_, l| l.iter().copied().find(|a| *a == Action::Pick(ky)));
    assert_eq!(*g.p[0].deck.as_slice().last().unwrap(), ky);
    assert!(!legal(&pool, &g).contains(&Action::StadiumAct), "once per turn");
}

// ======================================================================================= Honchkrow

fn rocket_feathers(n_sup: usize, discard: usize) -> Option<u16> {
    let pool = real()?;
    let hk = [id(&pool, "me2pt5-126"), id(&pool, "me2pt5-127")];
    let sup = [id(&pool, "me2pt5-201"), id(&pool, "me2pt5-202"), id(&pool, "me2pt5-207"), id(&pool, "me2pt5-208"), id(&pool, "me2pt5-204")];
    let mut g = blank(&pool);
    let a = put(&mut g, 0, &hk);
    energize(&pool, &mut g, 0, a, id(&pool, "swsh12pt5-158"), 2);
    for i in 0..n_sup {
        g.p[0].hand.push(sup[i % sup.len()]);
    }
    g.p[0].hand.push(id(&pool, "me55-126")); // a non-Team-Rocket card never counts
    g.p[0].hand.push(id(&pool, "me2pt5-183")); // Boss's Orders: a Supporter without "Team Rocket"
    put(&mut g, 1, &[id(&pool, "me1-104")]);
    let act = attack_named(&pool, &g, "Rocket Feathers");
    g.step(&pool, act);
    let mut left = discard;
    drive(&pool, &mut g, 0, |g, l| {
        // amount choice (PickAmount lo..) or one-by-one card picks
        if g.choice.kind == ChoiceKind::PickAmount {
            return Some(Action::PickOpt((discard as u8).saturating_sub(g.choice.lo as u8)));
        }
        if left > 0 {
            if let Some(a) = l.iter().copied().find(|a| matches!(a, Action::Pick(c) if sup.contains(c))) {
                left -= 1;
                return Some(a);
            }
        }
        l.iter().copied().find(|a| *a == Action::StopPick)
    });
    Some(dmg(&g, 1, 0))
}

#[test]
fn honchkrow_rocket_feathers_any_number() {
    if real().is_none() {
        return;
    }
    assert_eq!(rocket_feathers(4, 4), Some(240));
    assert_eq!(rocket_feathers(4, 2), Some(120), "may discard fewer than all");
    assert_eq!(rocket_feathers(0, 0), Some(0));
    assert_eq!(rocket_feathers(6, 6), Some(360), "no cap at 4");
}

/// Team Rocket's Mimikyu copies Dragapult ex's Phantom Dive (a Tera Pokémon) for P+C: 200 to the Active
/// Dragapult ex and 6 counters on the Bench.
#[test]
fn honchkrow_mimikyu_copies_phantom_dive() {
    let Some(pool) = real() else { return };
    let mut g = blank(&pool);
    let m = put(&mut g, 0, &[id(&pool, "me2pt5-97")]);
    energize(&pool, &mut g, 0, m, id(&pool, "swsh12pt5-156"), 2);
    put(&mut g, 1, &[id(&pool, "me2pt5-158"), id(&pool, "me2pt5-159"), id(&pool, "me2pt5-160")]);
    let b = put(&mut g, 1, &[id(&pool, "me2pt5-158")]);
    let act = attack_named(&pool, &g, "Gemstone Mimicry");
    g.step(&pool, act);
    drive(&pool, &mut g, 0, |g, l| {
        if g.choice.kind == ChoiceKind::PickOpt {
            // Phantom Dive is Dragapult ex's second attack
            return l.iter().copied().find(|a| *a == Action::PickOpt(1));
        }
        l.iter().copied().find(|a| *a == Action::PickSlot(1 << 4 | b as u8))
    });
    assert_eq!(dmg(&g, 1, 0), 200);
    assert_eq!(dmg(&g, 1, b), 60, "the 6 counters on the Benched Dreepy");
}

/// Repelling Veil: Phantom Dive counters can't be put on Basic Team Rocket's Pokémon while Articuno is in play;
/// the Stage 1 Honchkrow can still be targeted.
#[test]
fn honchkrow_repelling_veil_vs_phantom_dive() {
    let Some(pool) = real() else { return };
    let mut g = blank(&pool);
    let a = put(&mut g, 0, &[id(&pool, "me2pt5-158"), id(&pool, "me2pt5-159"), id(&pool, "me2pt5-160")]);
    energize(&pool, &mut g, 0, a, id(&pool, "swsh12pt5-153"), 1);
    energize(&pool, &mut g, 0, a, id(&pool, "swsh12pt5-156"), 1);
    put(&mut g, 1, &[id(&pool, "me2pt5-126")]);
    let art = put(&mut g, 1, &[id(&pool, "sv10-51")]);
    let mur = put(&mut g, 1, &[id(&pool, "me2pt5-126")]);
    let hk = put(&mut g, 1, &[id(&pool, "me2pt5-126"), id(&pool, "me2pt5-127")]);
    let hk_card = id(&pool, "me2pt5-127");
    let act = attack_named(&pool, &g, "Phantom Dive");
    g.step(&pool, act);
    // the only legal counter target is Honchkrow, so the engine places all 6 without asking
    drive(&pool, &mut g, 0, |_, l| l.iter().copied().find(|a| *a == Action::PickSlot(1 << 4 | hk as u8)));
    assert!(g.p[1].discard.as_slice().contains(&id(&pool, "me2pt5-126")), "the Active Basic Murkrow still takes the 200 damage");
    let board: Vec<(u16, u16)> = (0..g.p[1].n as usize).map(|s| (g.p[1].slots[s].top(), dmg(&g, 1, s))).collect();
    for &(c, d) in &board {
        assert_eq!(d, if c == hk_card { 60 } else { 0 }, "counters only on the Stage 1 Honchkrow: {board:?}");
    }
    let _ = (art, mur);
}

/// Boomerang Energy discarded by a copied attack's effect (Seek Inspiration -> Trifrost) comes back to Slowking.
#[test]
fn slowking_boomerang_energy_returns_after_copied_trifrost() {
    let Some(pool) = real() else { return };
    let (ky, boom, psy) = (id(&pool, "sv6pt5-47"), id(&pool, "sv6-166"), id(&pool, "swsh12pt5-156"));
    let mut g = blank(&pool);
    let s = put(&mut g, 0, &[id(&pool, "sv7-57"), id(&pool, "sv7-58")]);
    energize(&pool, &mut g, 0, s, psy, 1);
    energize(&pool, &mut g, 0, s, boom, 1);
    g.p[0].deck.push(ky);
    put(&mut g, 1, &[id(&pool, "me1-104")]);
    put(&mut g, 1, &[id(&pool, "me1-104")]);
    let act = attack_named(&pool, &g, "Seek Inspiration");
    g.step(&pool, act);
    drive(&pool, &mut g, 0, |_, _| None);
    let sl = &g.p[0].slots[s];
    assert_eq!(&sl.energy[..sl.n_energy as usize], &[boom], "Boomerang Energy re-attached, the Psychic Energy discarded");
    assert!(g.p[0].discard.as_slice().contains(&psy));
    assert_eq!(dmg(&g, 1, 0), 110);
}

/// Ignition Energy provides CCC on an Evolution (Honchkrow: Darkness + Ignition pays Hammer In's D C C, a Basic
/// Murkrow gets only C) and is discarded at the end of the turn.
#[test]
fn honchkrow_ignition_energy() {
    let Some(pool) = real() else { return };
    let (ign, dark) = (id(&pool, "me2-124"), id(&pool, "swsh12pt5-158"));
    let mut g = blank(&pool);
    let a = put(&mut g, 0, &[id(&pool, "me2pt5-126"), id(&pool, "me2pt5-127")]);
    energize(&pool, &mut g, 0, a, dark, 1);
    put(&mut g, 1, &[id(&pool, "me1-104")]);
    g.p[0].hand.push(ign);
    let hammer = Action::Attack(1);
    assert!(!legal(&pool, &g).contains(&hammer));
    let at = legal(&pool, &g).into_iter().find(|x| matches!(x, Action::Attach(_, s) if *s as usize == a)).unwrap();
    g.step(&pool, at);
    drive(&pool, &mut g, 0, |_, _| None);
    assert!(legal(&pool, &g).contains(&hammer), "Hammer In payable with Darkness + Ignition on an Evolution");
    g.step(&pool, Action::EndTurn);
    assert!(g.p[0].discard.as_slice().contains(&ign), "Ignition Energy discarded at the end of the turn");
    // on a Basic it provides one Colorless: Murkrow's Torment (D C) is payable, nothing more
    let mut g = blank(&pool);
    let m = put(&mut g, 0, &[id(&pool, "me2pt5-126")]);
    energize(&pool, &mut g, 0, m, dark, 1);
    energize(&pool, &mut g, 0, m, ign, 1);
    put(&mut g, 1, &[id(&pool, "me1-104")]);
    assert!(legal(&pool, &g).contains(&Action::Attack(1)));
}

/// Mist Energy protects the Pokémon, not the player: Budew's Itchy Pollen item lock still applies through a
/// Mist-Energy Crustle (its 10 damage is prevented by nothing: Budew is not ex), while Munkidori's Confusion is
/// prevented.
#[test]
fn crustle_mist_energy_vs_budew_and_confusion() {
    let Some(pool) = real() else { return };
    let (dw, cr, mist) = (id(&pool, "sv10-11"), id(&pool, "sv10-12"), id(&pool, "sv5-161"));
    let mut g = blank(&pool);
    put(&mut g, 0, &[id(&pool, "me2pt5-16")]);
    let c = put(&mut g, 1, &[dw, cr]);
    energize(&pool, &mut g, 1, c, mist, 1);
    let act = attack_named(&pool, &g, "Itchy Pollen");
    g.step(&pool, act);
    drive(&pool, &mut g, 0, |_, _| None);
    assert_eq!(dmg(&g, 1, c), 10);
    // opponent's turn: Items locked
    while g.cur == 0 && !g.is_over() {
        let l = legal(&pool, &g);
        g.step(&pool, l[0]);
    }
    let ice = id(&pool, "zsv10pt5-84"); // Pokégear 3.0: playable with cards in the deck, but for the lock
    g.p[1].hand.push(ice);
    let h = g.p[1].hand.position(ice).unwrap() as u8;
    assert_eq!((g.cur, g.phase), (1, Phase::Main));
    assert!(!legal(&pool, &g).iter().any(|a| matches!(a, Action::Trainer(x, _) if *x == h)), "Item locked by Itchy Pollen");
    // Confusion from Mind Bend is an effect: prevented by Mist Energy
    let mut g = blank(&pool);
    let m = put(&mut g, 0, &[id(&pool, "me2pt5-99")]);
    energize(&pool, &mut g, 0, m, id(&pool, "swsh12pt5-156"), 2);
    let c = put(&mut g, 1, &[dw, cr]);
    energize(&pool, &mut g, 1, c, mist, 1);
    let act = attack_named(&pool, &g, "Mind Bend");
    g.step(&pool, act);
    drive(&pool, &mut g, 0, |_, _| None);
    assert_eq!(dmg(&g, 1, c), 60);
    assert_eq!(g.p[1].status, 0, "no Confusion through Mist Energy");
}
