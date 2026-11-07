//! Round 5, package P5 (data/effects/todo/FEATURES_R5.md §6): Trainer legality from public zones (F54), Heal v2
//! (F45), Antique Fossils (F48 + PRIORITY_PLAN GAP-A), "before doing damage" Tool discards (F50), Attach / move v3
//! and the on_attach rule fix (F51), Item / Supporter effect prevention and the other F52 scopes.

use ptcg::cards::*;
use ptcg::state::*;

const SYN5_P5: &str = r#"[
 {"name":"Fire Energy","kind":"Energy","basic":true,"provides":["Fire"]},
 {"name":"Fighting Energy","kind":"Energy","basic":true,"provides":["Fighting"]},
 {"name":"Wall","kind":"Pokemon","hp":300,"type":"Water","retreat":1,"attacks":[{"name":"Tap","cost":[],"damage":10}]},
 {"name":"Mon","kind":"Pokemon","hp":100,"type":"Fire","retreat":1,"attacks":[{"name":"Hit","cost":[],"damage":30}]},
 {"name":"Small","kind":"Pokemon","hp":60,"type":"Water","retreat":1,"attacks":[{"name":"Tap","cost":[],"damage":10}]},
 {"name":"Evo","kind":"Pokemon","stage":1,"from":"Mon","hp":120,"type":"Fire","retreat":1,"attacks":[{"name":"Hit","cost":[],"damage":30}]},
 {"name":"Top2","kind":"Pokemon","stage":2,"from":"Evo","hp":150,"type":"Fire","retreat":1,"attacks":[{"name":"Hit","cost":[],"damage":30}],
    "ability":{"name":"Draw It","trigger":"Activated","effects":[{"op":"Draw","n":1}]}},
 {"name":"Stretcher","kind":"Item","effects":[{"op":"Search","n":1,"from":"Discard","filter":{"kind":"PokemonOrBasicEnergy"}}]},
 {"name":"Ultra","kind":"Item","discard":2,"effects":[{"op":"Search","n":1,"filter":{"kind":"Pokemon"}}]},
 {"name":"Scrapper","kind":"Item","effects":[{"op":"DiscardTools","n":2,"upto":true,"sides":"Both"}]},
 {"name":"Rosa","kind":"Supporter","effects":[{"op":"Attach","from":"Discard","n":2,"filter":{"kind":"BasicEnergy"},"to":{"where":"Bench"},"one_target":true}]},
 {"name":"Modal","kind":"Item","modes":[[{"op":"Search","n":1,"from":"Discard","filter":{"kind":"Pokemon"}}],[{"op":"Draw","n":1}]]},
 {"name":"Cape","kind":"Tool","effects":[{"op":"ToolHp","amount":100}]},
 {"name":"Floette","kind":"Pokemon","hp":200,"type":"Psychic","attacks":[{"name":"Gentle Light","cost":[],"damage":0,"effects":[{"op":"HealAll","amount":30,"side":"Both"}]}]},
 {"name":"Fluff","kind":"Pokemon","hp":100,"type":"Psychic","attacks":[{"name":"Healing Fluff","cost":[],"damage":0,"effects":[{"op":"Heal","full":true,"target":"Choose","where":"Bench"}]}]},
 {"name":"Singer","kind":"Pokemon","hp":100,"type":"Psychic","attacks":[{"name":"Supportive Singing","cost":[],"damage":0,"effects":[{"op":"Heal","amount":100,"target":"Choose","where":"Bench","filter":{"type":"Water"}}]}]},
 {"name":"Guard","kind":"Pokemon","hp":300,"type":"Water","retreat":1,"attacks":[{"name":"Tap","cost":[],"damage":10}],
    "ability":{"name":"Cover","trigger":"Passive","effects":[{"op":"PassivePreventEffects"}]}},
 {"name":"Chow","kind":"Pokemon","stage":1,"from":"Mon","hp":160,"type":"Colorless","attacks":[{"name":"Hit","cost":[],"damage":30}],
    "ability":{"name":"Time to Chow Down","trigger":"OnEvolve","effects":[{"op":"HealAll","full":true,"filter":{"evolution":true}},{"op":"DiscardEnergy","who":"SelAll","all":true}]}},
 {"name":"Jaw Fossil","kind":"Item","play_as":{"hp":60,"type":"Colorless","no_retreat":true,"status_immune":true,
    "ability":{"name":"Primal Root","trigger":"Passive","effects":[{"op":"Require","cond":{"c":"SelfActive"}},{"op":"PassiveOppCost","delta":1,"filter":{"stage":0}}]}}},
 {"name":"Kabuto","kind":"Pokemon","stage":1,"from":"Jaw Fossil","hp":90,"type":"Fighting","attacks":[{"name":"Hit","cost":[],"damage":30}]},
 {"name":"Quarry","kind":"Stadium","action":[{"op":"Require","cond":{"c":"BenchSpace"}},{"op":"Search","n":2,"filter":{"kind":"Item","name_has":"Fossil"},"dest":"Bench"}]},
 {"name":"Nest","kind":"Item","effects":[{"op":"Search","n":1,"filter":{"stage":0},"dest":"Bench"}]},
 {"name":"Poisoner","kind":"Pokemon","hp":100,"type":"Grass","attacks":[{"name":"Sting","cost":[],"damage":10,"effects":[{"op":"Status","status":"Poisoned"}]}]},
 {"name":"Pecker","kind":"Pokemon","hp":100,"type":"Colorless","attacks":[{"name":"Peck Off","cost":[],"damage":60,"effects":[{"op":"BeforeDamage","n":1},{"op":"DiscardTools","who":"OppActive","all":true}]}]},
 {"name":"Axe","kind":"Pokemon","stage":0,"hp":130,"type":"Metal","attacks":[{"name":"Reforged Axe","cost":[],"damage":250,"effects":[{"op":"BeforeDamage","n":1},{"op":"DiscardTools","who":"Self","all":true},{"op":"FailUnless","cond":{"c":"XGe","n":1}}]}]},
 {"name":"Joltik","kind":"Pokemon","hp":60,"type":"Lightning","attacks":[{"name":"Zapping Short","cost":[],"damage":10,"effects":[{"op":"BeforeDamage","n":1},{"op":"DiscardTools","who":"OppActive","all":true},{"op":"SkipUnless","cond":{"c":"XGe","n":1},"n":1},{"op":"Status","status":"Paralyzed"}]}]},
 {"name":"Mudsdale","kind":"Pokemon","hp":130,"type":"Fighting","attacks":[{"name":"Mud Stock","cost":[],"damage":0,"effects":[{"op":"Attach","from":"Discard","n":8,"filter":{"kind":"BasicEnergy","type":"Fighting"},"to":{"where":"Bench"},"each_target":true}]}]},
 {"name":"Farfetch","kind":"Pokemon","hp":80,"type":"Colorless","attacks":[{"name":"Hit","cost":[],"damage":30}],
    "ability":{"name":"Impromptu Carrier","trigger":"OnBench","effects":[{"op":"Attach","from":"Deck","n":1,"filter":{"kind":"Tool"},"to":{"where":"Self"}}]}},
 {"name":"Jet Energy","kind":"Energy","provides":["Colorless"],"on_attach":[{"op":"PromoteTarget"}]},
 {"name":"Charger","kind":"Pokemon","hp":100,"type":"Colorless","attacks":[{"name":"Hit","cost":[],"damage":30}],
    "ability":{"name":"Charge","trigger":"Activated","effects":[{"op":"Attach","from":"Hand","n":1,"filter":{"kind":"SpecialEnergy"},"to":{"where":"Bench"}}]}},
 {"name":"Castform","kind":"Pokemon","hp":70,"type":"Fire","attacks":[{"name":"Sunny Assist","cost":[],"damage":50,"effects":[{"op":"MoveEnergy","from":"Self","to":"OwnBench","one_target":true,"all":true}]}]},
 {"name":"Rhyperior","kind":"Pokemon","stage":0,"hp":180,"type":"Fighting","retreat":3,"attacks":[{"name":"Hit","cost":[],"damage":30}],
    "ability":{"name":"Wide Wall","trigger":"Passive","effects":[{"op":"Require","cond":{"c":"SelfActive"}},{"op":"PassivePreventEffects","from":["Supporters"],"all_mine":true}]}},
 {"name":"Boss","kind":"Supporter","effects":[{"op":"Gust"}]},
 {"name":"Cetitan","kind":"Pokemon","hp":250,"type":"Water","attacks":[{"name":"Hit","cost":[],"damage":30}],
    "ability":{"name":"Snow Camouflage","trigger":"Passive","effects":[{"op":"PassivePreventEffects","from":["Items","Supporters"]}]}},
 {"name":"Catcher","kind":"Item","effects":[{"op":"Gust"}]},
 {"name":"Gusty","kind":"Pokemon","hp":100,"type":"Colorless","attacks":[{"name":"Hit","cost":[],"damage":30}],
    "ability":{"name":"Pull","trigger":"Activated","effects":[{"op":"GustChoose"}]}},
 {"name":"Gastrodon","kind":"Pokemon","hp":120,"type":"Water","attacks":[{"name":"Hit","cost":[],"damage":30}],
    "ability":{"name":"Sticky Bind","trigger":"Passive","effects":[{"op":"PassiveAbilityLock","side":"Both","where":"Bench","bench_holder":true,"filter":{"stage":2}}]}},
 {"name":"Booster","kind":"Tool","effects":[{"op":"ToolHp","amount":60},{"op":"ToolStatusImmune"}]},
 {"name":"Nitro","kind":"Energy","provides":["Fire"],"boomerang":"Hand","holder":{"type":"Fire"}},
 {"name":"Burner","kind":"Pokemon","hp":100,"type":"Fire","attacks":[{"name":"Burn Out","cost":[],"damage":50,"effects":[{"op":"DiscardSelfEnergy","n":1}]}]}
]"#;

fn pool() -> Pool {
    Pool::from_json(SYN5_P5).unwrap()
}

fn id(pool: &Pool, s: &str) -> u16 {
    pool.id(s).unwrap_or_else(|| panic!("no card {s}"))
}

/// Turn-3 main phase for player 0: `mine` vs `theirs` Active, decks and Prizes of Fire Energy.
fn duel(pool: &Pool, mine: &str, theirs: &str) -> Game {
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
        for _ in 0..6 {
            pl.deck.push(fill);
            pl.prizes.push(fill);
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

fn hand_idx(g: &Game, q: usize, c: u16) -> u8 {
    g.p[q].hand.position(c).unwrap() as u8
}

fn own(s: usize) -> Action {
    Action::PickSlot(s as u8)
}
fn opp(s: usize) -> Action {
    Action::PickSlot(1 << 4 | s as u8)
}

/// Is any `Trainer(h, _)` action of the card in hand legal?
fn can_play(pool: &Pool, g: &Game, c: u16) -> bool {
    let h = hand_idx(g, 0, c);
    legal(pool, g).iter().any(|a| matches!(*a, Action::Trainer(x, _) if x == h))
}

/// Player 0 ends the turn; player 1's Active uses attack 0.
fn opp_attacks(pool: &Pool, g: &mut Game) {
    g.step(pool, Action::EndTurn);
    assert_eq!(g.cur, 1);
    g.step(pool, Action::Attack(0));
}

// ------------------------------------------------------------------ F54

#[test]
fn r5p5_f54_trainer_legality_from_public_zones() {
    let pool = pool();
    let (stretcher, ultra, scrapper, rosa, modal) = (id(&pool, "Stretcher"), id(&pool, "Ultra"), id(&pool, "Scrapper"), id(&pool, "Rosa"), id(&pool, "Modal"));
    let mut g = duel(&pool, "Mon", "Wall");
    for c in [stretcher, ultra, scrapper, rosa, modal] {
        g.p[0].hand.push(c);
    }
    // nothing in the discard pile / no Tool in play / no Benched recipient: not playable
    assert!(!can_play(&pool, &g, stretcher), "Night Stretcher with an empty discard pile");
    assert!(!can_play(&pool, &g, scrapper), "Tool Scrapper with no Tools in play");
    assert!(!can_play(&pool, &g, rosa), "Rosa's Encouragement with no Benched recipient");
    // a deck search stays playable (the deck is hidden): Ultra Ball with no Pokémon in the deck
    assert!(can_play(&pool, &g, ultra));
    // modes: the discard-pile mode isn't offered, the draw mode is
    let h = hand_idx(&g, 0, modal);
    assert!(!legal(&pool, &g).contains(&Action::Trainer(h, 0)));
    assert!(legal(&pool, &g).contains(&Action::Trainer(h, 1 << 5)));
    // once the public zones have something, they are playable
    g.p[0].discard.push(id(&pool, "Mon"));
    assert!(can_play(&pool, &g, stretcher));
    assert!(legal(&pool, &g).contains(&Action::Trainer(hand_idx(&g, 0, modal), 0)));
    g.p[1].slots[0].tool = id(&pool, "Cape");
    assert!(can_play(&pool, &g, scrapper), "an opponent's Tool counts");
    put(&mut g, 0, id(&pool, "Mon"));
    assert!(!can_play(&pool, &g, rosa), "a recipient but no Basic Energy in the discard pile");
    g.p[0].discard.push(id(&pool, "Fire Energy"));
    assert!(can_play(&pool, &g, rosa));
}

// ------------------------------------------------------------------ F45

#[test]
fn r5p5_f45_gentle_light_heals_both_sides_except_protected() {
    let pool = pool();
    let mut g = duel(&pool, "Floette", "Wall");
    let b = put(&mut g, 0, id(&pool, "Mon"));
    let gb = put(&mut g, 1, id(&pool, "Guard"));
    g.p[0].slots[0].damage = 50;
    g.p[0].slots[b].damage = 20;
    g.p[1].slots[0].damage = 40;
    g.p[1].slots[gb].damage = 40;
    g.step(&pool, Action::Attack(0));
    assert_eq!((g.p[0].slots[0].damage, g.p[0].slots[b].damage), (20, 0));
    assert_eq!(g.p[1].slots[0].damage, 10, "the opponent's Pokémon are healed too");
    assert_eq!(g.p[1].slots[gb].damage, 40, "healing is an effect of the attack: prevented");
}

#[test]
fn r5p5_f45_heal_choose_bench_and_filter() {
    let pool = pool();
    // Healing Fluff: only Benched Pokémon, all damage
    let mut g = duel(&pool, "Fluff", "Wall");
    let b1 = put(&mut g, 0, id(&pool, "Mon"));
    let b2 = put(&mut g, 0, id(&pool, "Mon"));
    g.p[0].slots[0].damage = 50;
    g.p[0].slots[b1].damage = 70;
    g.p[0].slots[b2].damage = 20;
    g.step(&pool, Action::Attack(0));
    let l = legal(&pool, &g);
    assert!(!l.contains(&own(0)), "Healing Fluff can't pick the Active");
    assert!(l.contains(&own(b1)) && l.contains(&own(b2)));
    g.step(&pool, own(b1));
    assert_eq!(g.p[0].slots[b1].damage, 0);
    assert_eq!(g.p[0].slots[0].damage, 50);
    // Supportive Singing-style filter: only the matching Benched Pokémon (a single candidate: no decision)
    let mut g = duel(&pool, "Singer", "Wall");
    let m = put(&mut g, 0, id(&pool, "Mon"));
    let w = put(&mut g, 0, id(&pool, "Wall"));
    g.p[0].slots[m].damage = 50;
    g.p[0].slots[w].damage = 150;
    g.step(&pool, Action::Attack(0));
    assert_eq!(g.p[0].slots[w].damage, 50);
    assert_eq!(g.p[0].slots[m].damage, 50);
}

#[test]
fn r5p5_f45_dachsbun_heals_evolutions_and_discards_from_the_healed_only() {
    let pool = pool();
    let fire = id(&pool, "Fire Energy");
    let mut g = duel(&pool, "Mon", "Wall");
    let e1 = put(&mut g, 0, id(&pool, "Evo"));
    let e2 = put(&mut g, 0, id(&pool, "Evo"));
    let basic = put(&mut g, 0, id(&pool, "Mon"));
    g.p[0].slots[0].damage = 30;
    g.p[0].slots[e1].damage = 20;
    g.p[0].slots[basic].damage = 40;
    for s in [0, e1, e2, basic] {
        attach(&pool, &mut g, 0, s, fire);
    }
    let chow = id(&pool, "Chow");
    g.p[0].hand.push(chow);
    g.step(&pool, Action::Evolve(hand_idx(&g, 0, chow), 0));
    assert_eq!(g.choice.kind, ChoiceKind::YesNo, "you may");
    g.step(&pool, Action::PickOpt(1));
    let sl = |s: usize| (g.p[0].slots[s].damage, g.p[0].slots[s].n_energy);
    assert_eq!(sl(0), (0, 0), "the new Evolution is healed and loses its Energy");
    assert_eq!(sl(e1), (0, 0));
    assert_eq!(sl(e2), (0, 1), "not damaged: not healed, keeps its Energy");
    assert_eq!(sl(basic), (40, 1), "not an Evolution");
}

// ------------------------------------------------------------------ F48 + GAP-A

#[test]
fn r5p5_f48_fossil_is_played_as_a_basic_pokemon() {
    let pool = pool();
    let jaw = id(&pool, "Jaw Fossil");
    let twin = pool.card(jaw).play_as;
    assert_ne!(twin, NONE_ID);
    let t = pool.card(twin);
    assert!(t.is_basic() && t.hp == 60 && t.ptype == EType::Colorless && t.name_id == pool.card(jaw).name_id && t.twin_of == jaw);
    assert!(!t.searchable(), "the deck builder never adds the twin");
    let mut g = duel(&pool, "Mon", "Wall");
    g.p[0].hand.push(jaw);
    // it's an Item: Item locks apply
    g.p[0].item_lock_turn = g.turn;
    assert!(!can_play(&pool, &g, jaw));
    g.p[0].item_lock_turn = 0;
    let h = hand_idx(&g, 0, jaw);
    assert!(legal(&pool, &g).contains(&Action::Trainer(h, 0)));
    assert!(!legal(&pool, &g).contains(&Action::PlayBasic(h)));
    g.step(&pool, Action::Trainer(h, 0));
    assert_eq!(g.p[0].n, 2);
    assert_eq!(g.p[0].slots[1].top(), twin, "on the Bench as the twin");
    assert!(!g.p[0].discard.as_slice().contains(&jaw));
    // Kabuto evolves from it
    let kabuto = id(&pool, "Kabuto");
    g.p[0].slots[1].entered = 1;
    g.p[0].hand.push(kabuto);
    assert!(legal(&pool, &g).contains(&Action::Evolve(hand_idx(&g, 0, kabuto), 1)));
    // a full Bench: not playable
    let mut g = duel(&pool, "Mon", "Wall");
    for _ in 0..5 {
        put(&mut g, 0, id(&pool, "Mon"));
    }
    g.p[0].hand.push(jaw);
    assert!(!can_play(&pool, &g, jaw));
    // not during setup (Items can't be played then)
    let d = vec![jaw; 60];
    let mut d0 = d.clone();
    d0[0] = id(&pool, "Mon");
    let g = Game::new(&pool, &d0, &d0, 3);
    if let Phase::Setup(q) = g.phase {
        assert!(legal(&pool, &g).iter().all(|a| !matches!(a, Action::SetupBench(h) | Action::SetupActive(h) if g.p[q as usize].hand.c[*h as usize] == jaw)));
    }
}

#[test]
fn r5p5_f48_fossil_rules_in_play() {
    let pool = pool();
    let jaw = id(&pool, "Jaw Fossil");
    let twin = pool.card(jaw).play_as;
    let fire = id(&pool, "Fire Energy");
    let mut g = duel(&pool, "Mon", "Poisoner");
    g.p[0].slots[0] = Slot::new(twin, 0);
    put(&mut g, 0, id(&pool, "Mon"));
    for _ in 0..3 {
        attach(&pool, &mut g, 0, 0, fire);
    }
    // 60 HP, can't retreat
    assert_eq!(g.hp(&pool, 0, 0), 60);
    assert!(!legal(&pool, &g).iter().any(|a| matches!(a, Action::Retreat(_))), "a fossil can't retreat");
    // Primal Root (GAP-A): the opponent's Basic attackers' attacks cost Colorless more while it is Active
    assert_eq!(g.attack_missing(&pool, 1, 0, 0), 1);
    g.p[1].slots[0] = Slot::new(id(&pool, "Kabuto"), 0);
    assert_eq!(g.attack_missing(&pool, 1, 0, 0), 0, "a Stage 1 attacker pays the printed cost");
    g.p[1].slots[0] = Slot::new(id(&pool, "Poisoner"), 0);
    attach(&pool, &mut g, 1, 0, fire);
    // can't be affected by Special Conditions
    opp_attacks(&pool, &mut g);
    assert_eq!(g.p[0].status, 0, "not Poisoned");
    assert_eq!(g.p[0].slots[0].damage, 10);
}

#[test]
fn r5p5_f48_discarding_a_fossil_gives_no_prize_and_returns_the_item() {
    let pool = pool();
    let jaw = id(&pool, "Jaw Fossil");
    let twin = pool.card(jaw).play_as;
    let mut g = duel(&pool, "Mon", "Wall");
    g.p[0].slots[0] = Slot::new(twin, 0);
    put(&mut g, 0, id(&pool, "Mon"));
    assert!(legal(&pool, &g).contains(&Action::DiscardFossil(0)));
    assert!(!legal(&pool, &g).contains(&Action::DiscardFossil(1)));
    g.step(&pool, Action::DiscardFossil(0));
    assert_eq!(g.phase, Phase::Promote(0), "the owner promotes");
    g.step(&pool, Action::Promote(0));
    assert_eq!(g.phase, Phase::Main);
    assert_eq!(pool.card(g.p[0].slots[0].top()).name, "Mon");
    assert_eq!(g.p[1].prizes.len(), 6, "no Prize");
    assert_eq!(g.p[0].discard.as_slice(), &[jaw], "the Item, not the twin");
    // Knocked Out: 1 Prize, and the Item goes to the discard pile
    let mut g = duel(&pool, "Mon", "Mon");
    g.p[0].slots[0] = Slot::new(twin, 0);
    g.p[0].slots[0].damage = 30;
    put(&mut g, 0, id(&pool, "Mon"));
    // Primal Root: the Basic attacker needs 1 more Energy
    attach(&pool, &mut g, 1, 0, id(&pool, "Fire Energy"));
    opp_attacks(&pool, &mut g);
    assert_eq!(g.p[1].prizes.len(), 5);
    assert!(g.p[0].discard.as_slice().contains(&jaw) && !g.p[0].discard.as_slice().contains(&twin));
}

#[test]
fn r5p5_f48_fossil_quarry_benches_fossils_and_nest_ball_does_not() {
    let pool = pool();
    let jaw = id(&pool, "Jaw Fossil");
    let mut g = duel(&pool, "Mon", "Wall");
    g.stadium = id(&pool, "Quarry");
    g.stadium_owner = 1;
    g.p[0].deck.push(jaw);
    g.p[0].deck.push(id(&pool, "Mon"));
    let nest = id(&pool, "Nest");
    g.p[0].hand.push(nest);
    g.step(&pool, Action::Trainer(hand_idx(&g, 0, nest), 0));
    assert!(!legal(&pool, &g).contains(&Action::Pick(jaw)), "a Basic-Pokémon search can't take a fossil");
    g.step(&pool, Action::StopPick);
    assert_eq!(g.p[0].n, 1);
    g.step(&pool, Action::StadiumAct);
    // one candidate (the fossil) and n 2: the pick is offered, then the search ends with nothing else
    if matches!(g.phase, Phase::Choose(_)) {
        assert!(legal(&pool, &g).contains(&Action::Pick(jaw)));
        g.step(&pool, Action::Pick(jaw));
    }
    assert_eq!(g.p[0].n, 2);
    assert_eq!(g.p[0].slots[1].top(), pool.card(jaw).play_as);
}

// ------------------------------------------------------------------ F50

#[test]
fn r5p5_f50_tool_discards_before_damage() {
    let pool = pool();
    let cape = id(&pool, "Cape");
    // Peck Off: the Cape's +100 HP is gone before the 60 damage: KO
    let mut g = duel(&pool, "Pecker", "Small");
    put(&mut g, 1, id(&pool, "Wall"));
    g.p[1].slots[0].tool = cape;
    g.step(&pool, Action::Attack(0));
    assert_eq!(g.p[0].prizes.len(), 5, "the 60-HP Pokémon was Knocked Out");
    assert!(g.p[1].discard.as_slice().contains(&cape));
    // Reforged Axe without a Tool does nothing; with one, 250
    let mut g = duel(&pool, "Axe", "Wall");
    g.step(&pool, Action::Attack(0));
    assert_eq!(g.p[1].slots[0].damage, 0);
    let mut g = duel(&pool, "Axe", "Wall");
    g.p[0].slots[0].tool = cape;
    g.step(&pool, Action::Attack(0));
    assert_eq!(g.p[1].slots[0].damage, 250);
    assert_eq!(g.p[0].slots[0].tool, NONE);
    // Zapping Short: Paralyzed only if a Tool was discarded
    let mut g = duel(&pool, "Joltik", "Wall");
    g.step(&pool, Action::Attack(0));
    assert_eq!(g.p[1].status, 0);
    let mut g = duel(&pool, "Joltik", "Wall");
    g.p[1].slots[0].tool = cape;
    g.step(&pool, Action::Attack(0));
    assert_eq!(g.p[1].status, PARA);
    assert_eq!(g.p[1].slots[0].tool, NONE);
}

// ------------------------------------------------------------------ F51

#[test]
fn r5p5_f51_each_target_attaches_one_to_each() {
    let pool = pool();
    let fighting = id(&pool, "Fighting Energy");
    let mut g = duel(&pool, "Mudsdale", "Wall");
    for _ in 0..3 {
        put(&mut g, 0, id(&pool, "Mon"));
    }
    for _ in 0..5 {
        g.p[0].discard.push(fighting);
    }
    g.step(&pool, Action::Attack(0));
    let mut picks = 0;
    while let Phase::Choose(_) = g.phase {
        let l = legal(&pool, &g);
        assert!(!l.contains(&Action::StopPick), "no early stop: {l:?}");
        g.step(&pool, l[0]);
        picks += 1;
        assert!(picks < 20);
    }
    for s in 1..4 {
        assert_eq!(g.p[0].slots[s].n_energy, 1, "slot {s}");
    }
    assert_eq!(g.p[0].discard.len(), 2);
}

#[test]
fn r5p5_f51_tool_attach_from_deck() {
    let pool = pool();
    let cape = id(&pool, "Cape");
    let far = id(&pool, "Farfetch");
    let mut g = duel(&pool, "Mon", "Wall");
    g.p[0].deck.push(cape);
    g.p[0].hand.push(far);
    g.step(&pool, Action::PlayBasic(hand_idx(&g, 0, far)));
    assert_eq!(g.choice.kind, ChoiceKind::YesNo);
    g.step(&pool, Action::PickOpt(1));
    assert!(legal(&pool, &g).contains(&Action::Pick(cape)));
    assert!(!legal(&pool, &g).contains(&Action::Pick(id(&pool, "Fire Energy"))), "only a Tool");
    g.step(&pool, Action::Pick(cape));
    assert_eq!(g.p[0].slots[1].tool, cape);
    assert_eq!(g.p[0].slots[1].n_energy, 0);
    assert_eq!(g.hp(&pool, 0, 1), 180);
}

#[test]
fn r5p5_f51_on_attach_fires_on_an_attach_from_hand_by_an_ability() {
    let pool = pool();
    let jet = id(&pool, "Jet Energy");
    let mut g = duel(&pool, "Charger", "Wall");
    let b = put(&mut g, 0, id(&pool, "Mon"));
    g.p[0].hand.push(jet);
    g.step(&pool, Action::Ability(0));
    if matches!(g.phase, Phase::Choose(_)) {
        g.step(&pool, Action::Pick(jet));
    }
    assert_eq!(g.phase, Phase::Main);
    assert_eq!(pool.card(g.p[0].slots[0].top()).name, "Mon", "Jet Energy switched its holder in");
    assert_eq!(g.p[0].slots[0].n_energy, 1);
    assert_eq!(pool.card(g.p[0].slots[b].top()).name, "Charger");
}

#[test]
fn r5p5_f51_move_all_energy_to_one_benched() {
    let pool = pool();
    let fire = id(&pool, "Fire Energy");
    let mut g = duel(&pool, "Castform", "Wall");
    let b1 = put(&mut g, 0, id(&pool, "Mon"));
    let b2 = put(&mut g, 0, id(&pool, "Mon"));
    for _ in 0..3 {
        attach(&pool, &mut g, 0, 0, fire);
    }
    g.step(&pool, Action::Attack(0));
    let mut first = true;
    while let Phase::Choose(_) = g.phase {
        let l = legal(&pool, &g);
        assert!(!l.contains(&Action::StopPick) || l.len() == 1, "all of them: {l:?}");
        let a = if l.contains(&own(b2)) && first {
            first = false;
            own(b2)
        } else {
            l[0]
        };
        g.step(&pool, a);
    }
    assert_eq!(g.p[0].slots[0].n_energy, 0);
    assert_eq!((g.p[0].slots[b1].n_energy, g.p[0].slots[b2].n_energy), (0, 3));
}

// ------------------------------------------------------------------ F52

#[test]
fn r5p5_f52_item_and_supporter_prevention() {
    let pool = pool();
    let boss = id(&pool, "Boss");
    // Wide Wall: while Rhyperior is the Active, Boss's Orders can't gust any Benched Pokémon of that player
    let mut g = duel(&pool, "Mon", "Rhyperior");
    put(&mut g, 1, id(&pool, "Mon"));
    g.p[0].hand.push(boss);
    assert!(!can_play(&pool, &g, boss));
    // Rhyperior on the Bench: no protection
    let mut g = duel(&pool, "Mon", "Wall");
    let r = put(&mut g, 1, id(&pool, "Rhyperior"));
    g.p[0].hand.push(boss);
    assert!(legal(&pool, &g).contains(&Action::Trainer(hand_idx(&g, 0, boss), r as u8)));
    // Cetitan: an Item can't gust it, an Ability can
    let catcher = id(&pool, "Catcher");
    let mut g = duel(&pool, "Gusty", "Wall");
    let c = put(&mut g, 1, id(&pool, "Cetitan"));
    let m = put(&mut g, 1, id(&pool, "Mon"));
    g.p[0].hand.push(catcher);
    let h = hand_idx(&g, 0, catcher);
    assert!(!legal(&pool, &g).contains(&Action::Trainer(h, c as u8)));
    assert!(legal(&pool, &g).contains(&Action::Trainer(h, m as u8)));
    g.step(&pool, Action::Ability(0));
    assert!(legal(&pool, &g).contains(&opp(c)), "an Ability's effect isn't prevented");
}

#[test]
fn r5p5_f52_gastrodon_locks_benched_stage_2_only() {
    let pool = pool();
    let mut g = duel(&pool, "Mon", "Wall");
    let gas = put(&mut g, 0, id(&pool, "Gastrodon"));
    let top = put(&mut g, 0, id(&pool, "Top2"));
    g.p[0].deck.push(id(&pool, "Fire Energy"));
    assert!(!legal(&pool, &g).contains(&Action::Ability(top as u8)), "a Benched Stage 2 has no Ability");
    // the Active Stage 2 keeps it
    g.p[0].slots.swap(0, top);
    assert!(legal(&pool, &g).contains(&Action::Ability(0)));
    // Gastrodon in the Active Spot: no lock
    g.p[0].slots.swap(0, top);
    g.p[0].slots.swap(0, gas);
    assert!(legal(&pool, &g).contains(&Action::Ability(top as u8)));
}

#[test]
fn r5p5_f52_ancient_booster_cures_at_once() {
    let pool = pool();
    let booster = id(&pool, "Booster");
    let mut g = duel(&pool, "Mon", "Poisoner");
    g.p[0].status = POISON;
    g.p[0].hand.push(booster);
    g.step(&pool, Action::Trainer(hand_idx(&g, 0, booster), 0));
    assert_eq!(g.p[0].slots[0].tool, booster);
    assert_eq!(g.p[0].status, 0, "recovers at once");
    opp_attacks(&pool, &mut g);
    assert_eq!(g.p[0].status, 0, "can't be Poisoned");
}

#[test]
fn r5p5_f52_nitro_fire_returns_to_hand() {
    let pool = pool();
    let nitro = id(&pool, "Nitro");
    let mut g = duel(&pool, "Burner", "Wall");
    attach(&pool, &mut g, 0, 0, nitro);
    g.step(&pool, Action::Attack(0));
    assert!(g.p[0].hand.as_slice().contains(&nitro));
    assert!(!g.p[0].discard.as_slice().contains(&nitro));
    // a non-Fire holder: discarded as usual
    let mut g = duel(&pool, "Burner", "Wall");
    g.p[0].slots[0] = Slot::new(id(&pool, "Mudsdale"), 0);
    let text = SYN5_P5.replacen(r#""name":"Mudsdale","kind":"Pokemon","hp":130,"type":"Fighting","attacks":[{"name":"Mud Stock","cost":[],"damage":0,"effects":[{"op":"Attach","from":"Discard","n":8,"filter":{"kind":"BasicEnergy","type":"Fighting"},"to":{"where":"Bench"},"each_target":true}]}]"#, r#""name":"Mudsdale","kind":"Pokemon","hp":130,"type":"Fighting","attacks":[{"name":"Burn Out","cost":[],"damage":50,"effects":[{"op":"DiscardSelfEnergy","n":1}]}]"#, 1);
    let pool2 = Pool::from_json(&text).unwrap();
    attach(&pool2, &mut g, 0, 0, nitro);
    g.step(&pool2, Action::Attack(0));
    assert!(g.p[0].discard.as_slice().contains(&nitro));
}

// ------------------------------------------------------------------ loading / real pool

#[test]
fn r5p5_loading() {
    let e = Pool::from_json(r#"[{"name":"X","kind":"Pokemon","hp":60,"play_as":{"hp":60}}]"#).err().unwrap();
    assert!(e.contains("play_as"), "{e}");
    let e = Pool::from_json(r#"[{"name":"X","kind":"Item","play_as":{"hp":60,"name":"Y"}}]"#).err().unwrap();
    assert!(e.contains("taken from the Item"), "{e}");
    let e = Pool::from_json(r#"[{"name":"X","kind":"Item","play_as":{"hp":60,"zzz":1}}]"#).err().unwrap();
    assert!(e.contains("zzz"), "{e}");
    let e = Pool::from_json(r#"[{"name":"X","kind":"Energy","boomerang":"Deck"}]"#).err().unwrap();
    assert!(e.contains("boomerang"), "{e}");
    assert!(Pool::from_json(r#"[{"name":"X","kind":"Pokemon","hp":60,"ability":{"name":"A","trigger":"Passive","effects":[{"op":"PassivePreventEffects","from":["Items","Supporters","Attacks"]}]}}]"#).is_ok());
}

#[test]
fn r5p5_real_pool() {
    let Ok(pool) = Pool::load("data/real_cards.json") else { return };
    assert!(pool.feat.fossils && pool.feat.trainer_rule && pool.feat.opp_cost);
    let root = id(&pool, "Antique Root Fossil");
    let twin = pool.card(root).play_as;
    assert_ne!(twin, NONE_ID);
    assert_eq!(pool.card(twin).hp, 60);
    let lileep = pool.cards.iter().find(|c| c.name == "Lileep").unwrap();
    assert_eq!(lileep.from, pool.card(root).name_id, "Lileep evolves from the fossil");
    assert!(pool.card(id(&pool, "Fossil Quarry")).action.iter().any(|e| matches!(e, Effect::Search { dest: Dst::Bench, .. })));
    // random games with every fossil in the decks keep running
    let mon = pool.cards.iter().find(|c| c.is_basic() && c.searchable() && c.attacks.iter().any(|a| a.cost_total <= 1)).unwrap().id;
    let fossils: Vec<u16> = pool.cards.iter().filter(|c| c.play_as != NONE_ID).map(|c| c.id).collect();
    let quarry = id(&pool, "Fossil Quarry");
    let mut deck = vec![mon; 20];
    for k in 0..36 {
        deck.push(fossils[k % fossils.len()]);
    }
    deck.extend([quarry; 4]);
    let mut rng = ptcg::rng::Rng::new(5);
    let mut list = ActList::new();
    let (mut in_play, mut discarded, mut steps) = (0, 0, 0);
    for seed in 0..60u64 {
        let mut g = Game::new(&pool, &deck, &deck, seed);
        let mut n = 0;
        while !g.is_over() && n < 3000 {
            g.legal(&pool, &mut list);
            let a = list.as_slice()[rng.below(list.n as u32) as usize];
            discarded += matches!(a, Action::DiscardFossil(_)) as usize;
            g.step(&pool, a);
            n += 1;
            steps += 1;
            in_play += g.p[0].in_play().iter().filter(|s| pool.card(s.top()).twin_of != NONE_ID).count();
            for q in 0..2 {
                assert_eq!(g.card_count(q), 60, "seed {seed} step {n}");
                for z in [g.p[q].hand.as_slice(), g.p[q].deck.as_slice(), g.p[q].discard.as_slice(), g.p[q].prizes.as_slice()] {
                    assert!(z.iter().all(|&c| pool.card(c).twin_of == NONE_ID), "a twin outside play");
                }
            }
        }
    }
    assert!(in_play > 0 && discarded > 0, "fossils were played ({in_play}) and discarded ({discarded}) in {steps} steps");
}
