use ptcg::bots::{play_game, AgentKind};
use ptcg::builder::{self, EvalCfg, Field, GaOpts, MeOpts, Objective, SearchOpts};
use ptcg::surrogate::Surrogate;
use ptcg::cards::Pool;
use ptcg::deck::{self, Deck};
use ptcg::par::{par_map, threads};
use ptcg::rng::{mix, Rng};
use ptcg::state::{ActList, Game, DRAW};
use std::time::Instant;

const HELP: &str = "ptcg — fast Pokemon-TCG-style simulator, bots and deck builder

USAGE: ptcg <command> [--options]

  bench     [--games 20000]                          engine speed (random + heuristic play)
  play      --a P --b P --deck-a F --deck-b F [--seed S]   one game with a full log
  arena     --a P --b P --deck-a F --deck-b F [--games 1000]
  evolve    [--pop 48 --gens 30 --elite 6]           surrogate-assisted GA, co-evolving Nash-weighted field
  mapelites [--iters 4000 --batch 64 --bins 3 --refresh 5]   best deck per style cell (sliding boundaries)
     shared: --seeds DIR (starting decks)  --meta DIR (real metagame field; optional weights.txt: name weight per line)
             --games 4 (first racing round)  --race 3 (successive-halving rounds)  --pilot heuristic
             --objective robust:0.5 | mean | worst:0.25   --field 12   --nash-every 3
             --oversample 8 --explore 0.25 --beta 1.0 (surrogate screening)  --out DIR
             --verify 8 --verify-pilots heuristic,greedy --verify-games N
  meta      --decks DIR [--games 100 --pilot greedy]  matchup matrix + equilibrium tier list
  coach     --deck F --field DIR [--games 16 --race 4 --rounds 10 --objective robust:0.5 --out F]
  cards                                              list the card pool

Common: --cards data/cards.json  --threads N  --seed S
Pilots (P): random | heuristic | greedy[:worlds] | mcts[:iters]
  play/arena: --opp-model decks/real   greedy/mcts sample the opponent's hidden cards from tournament
              lists (the two decks played are left out of the model); default: oracle determinize
              --opp-model-for a|b|both   --compare pilots|decks (force the arena mode)";

struct Args(Vec<String>);
impl Args {
    fn get(&self, k: &str) -> Option<&str> {
        self.0.iter().position(|a| a == k).and_then(|i| self.0.get(i + 1)).map(|s| s.as_str())
    }
    fn str(&self, k: &str, d: &str) -> String {
        self.get(k).unwrap_or(d).to_string()
    }
    fn num<T: std::str::FromStr>(&self, k: &str, d: T) -> T {
        self.get(k).and_then(|v| v.parse().ok()).unwrap_or(d)
    }
}

fn die(msg: String) -> ! {
    eprintln!("error: {msg}");
    std::process::exit(1)
}

fn main() {
    let raw: Vec<String> = std::env::args().skip(1).collect();
    let Some(cmd) = raw.first().cloned() else {
        println!("{HELP}");
        return;
    };
    let a = Args(raw);
    let pool = Pool::load(&a.str("--cards", "data/cards.json")).unwrap_or_else(|e| die(e));
    let th = a.num("--threads", threads());
    let seed: u64 = a.num("--seed", 1);
    let pilot = |k: &str, d: &str| AgentKind::parse(&a.str(k, d)).unwrap_or_else(|e| die(e));
    let load = |k: &str| deck::load(&pool, &a.get(k).unwrap_or_else(|| die(format!("{k} required")))).unwrap_or_else(|e| die(e));
    let seeds_dir = |pool: &Pool| -> Vec<Deck> {
        match a.get("--seeds") {
            Some(d) => deck::load_dir(pool, d).unwrap_or_else(|e| die(e)).into_iter().map(|x| x.1).collect(),
            None => vec![],
        }
    };
    match cmd.as_str() {
        "bench" => bench(&pool, a.num("--games", 20000), th),
        "cards" => {
            for c in &pool.cards {
                println!("{:>3}  {:<22} {:?}{}", c.id, c.name, c.kind, if c.is_pokemon() { format!(" stage {} {:?} {}hp", c.stage, c.ptype, c.hp) } else { String::new() });
            }
        }
        "play" => {
            let (d0, d1) = (load("--deck-a"), load("--deck-b"));
            let (pa, pb) = (pilot("--a", "greedy"), pilot("--b", "heuristic"));
            let model = opp_model(&pool, a.get("--opp-model"), &[&d0, &d1]);
            let (ma, mb) = model_seats(&a, &model);
            let mut ag = [pa.make_with(seed, ma), pb.make_with(seed + 1, mb)];
            let mut g = Game::new(&pool, &d0, &d1, seed);
            if ag[0].wants_info() || ag[1].wants_info() {
                g.track_info = true;
            }
            let mut list = ActList::new();
            let mut last_turn = u16::MAX;
            while !g.is_over() {
                g.legal(&pool, &mut list);
                let who = g.actor();
                let act = ag[who].act(&pool, &g, list.as_slice());
                if g.turn != last_turn {
                    last_turn = g.turn;
                    let s = |q: usize| {
                        let p = &g.p[q];
                        format!("P{q}: prizes {} hand {} deck {}", p.prizes.len(), p.hand.len(), p.deck.len())
                    };
                    println!("--- turn {} (P{} to move)   {}   {}", g.turn, g.cur, s(0), s(1));
                }
                println!("  P{who} {}", g.describe(&pool, act));
                g.step(&pool, act);
            }
            println!("winner: {}", if g.winner == DRAW { "draw".into() } else { format!("P{}", g.winner) });
        }
        "arena" => {
            let (d0, d1) = (load("--deck-a"), load("--deck-b"));
            let (pa, pb) = (pilot("--a", "greedy"), pilot("--b", "heuristic"));
            let n: u64 = a.num("--games", 1000);
            let t0 = Instant::now();
            let seeds: Vec<u64> = (0..n).collect();
            // Same pilot on both sides => compare DECKS: A keeps deck A, seats swap.
            // Different pilots => compare PILOTS: seats and decks both swap, so deck strength cancels.
            let decks_mode = (pa == pb && a.get("--compare") != Some("pilots")) || a.get("--compare") == Some("decks");
            let model = opp_model(&pool, a.get("--opp-model"), &[&d0, &d1]);
            let (ma, mb) = model_seats(&a, &model);
            println!("comparing {}", if decks_mode { "decks (A = deck A)" } else { "pilots (A = pilot A, decks swapped)" });
            let res = par_map(&seeds, th, |&k| {
                let s = mix(seed, k, 0);
                let mut x = pa.make_with(s ^ 1, ma.clone());
                let mut y = pb.make_with(s ^ 2, mb.clone());
                let r1 = play_game(&pool, &d0, &d1, x.as_mut(), y.as_mut(), s);
                let r2 = if decks_mode { play_game(&pool, &d1, &d0, y.as_mut(), x.as_mut(), s) } else { play_game(&pool, &d0, &d1, y.as_mut(), x.as_mut(), s) };
                let sc = |w: u8, me: u8| if w == DRAW { 0.5 } else if w == me { 1.0 } else { 0.0 };
                sc(r1.winner, 0) + sc(r2.winner, 1)
            });
            let pts: f64 = res.iter().sum();
            let games = (n * 2) as f64;
            let p = pts / games;
            println!(
                "A ({:?}) vs B ({:?}): A scores {:.1}/{games} = {:.1}% ± {:.1}%   [{:.1}s]",
                pa,
                pb,
                pts,
                p * 100.0,
                builder::margin(p, games) * 100.0,
                t0.elapsed().as_secs_f64()
            );
        }
        "evolve" | "mapelites" => {
            let cfg = EvalCfg { games: a.num("--games", 4), pilot: pilot("--pilot", "heuristic"), threads: th, race_rounds: a.num("--race", 3) };
            let obj = Objective::parse(&a.str("--objective", "robust:0.5")).unwrap_or_else(|e| die(e));
            let o = SearchOpts {
                oversample: a.num("--oversample", 8),
                explore: a.num("--explore", 0.25),
                beta: a.num("--beta", 1.0),
                nash_every: a.num("--nash-every", 3),
                field_size: a.num("--field", 12),
                seed,
            };
            let seeds = seeds_dir(&pool);
            let base = meta_field(&pool, a.get("--meta"));
            let mut logf = |s: String| println!("{s}");
            let t0 = Instant::now();
            let (res, arch) = if cmd == "evolve" {
                let ga = GaOpts { pop: a.num("--pop", 48), gens: a.num("--gens", 30), elite: a.num("--elite", 6) };
                (builder::evolve(&pool, &seeds, &base, &cfg, obj, &ga, &o, &mut logf), None)
            } else {
                let me = MeOpts { iters: a.num("--iters", 4000), batch: a.num("--batch", 64), bins: a.num("--bins", 3), refresh: a.num("--refresh", 5) };
                let (arch, res) = builder::map_elites(&pool, &seeds, &base, &cfg, obj, &me, &o, &mut logf);
                (res, Some(arch))
            };
            println!("search took {:.1}s", t0.elapsed().as_secs_f64());
            let out = a.str("--out", if cmd == "evolve" { "decks/evolved" } else { "decks/elites" });
            std::fs::create_dir_all(&out).ok();
            // verification: top N, fresh seeds, several pilots; rank by the worst pilot
            let top: Vec<Deck> = res.ranked.iter().take(a.num("--verify", 8)).map(|r| r.deck.clone()).collect();
            let pilots: Vec<AgentKind> = a.str("--verify-pilots", "heuristic,greedy").split(',').map(|p| AgentKind::parse(p).unwrap_or_else(|e| die(e))).collect();
            println!("verifying top {} against the final field ({} decks) with {:?} ...", top.len(), res.field.len(), pilots);
            let v = builder::verify_pilots(&pool, &top, &res.field, &pilots, a.num("--verify-games", cfg.games * 4), th, obj, mix(seed, 999, 999));
            let worst: Vec<f64> = (0..top.len()).map(|i| v.iter().map(|p| p[i]).fold(f64::MAX, f64::min)).collect();
            let mut order: Vec<usize> = (0..top.len()).collect();
            order.sort_by(|&x, &y| worst[y].partial_cmp(&worst[x]).unwrap());
            print!("{:<5}", "rank");
            for p in &pilots {
                print!("{:>14}", format!("{p:?}"));
            }
            println!("{:>10}  style", "worst");
            for (rank, &i) in order.iter().enumerate() {
                print!("#{:<4}", rank + 1);
                for p in &v {
                    print!("{:>14.3}", p[i]);
                }
                let spread = v.iter().map(|p| p[i]).fold(f64::MIN, f64::max) - worst[i];
                let style = match &arch {
                    Some(ar) => ar.describe(ar.cell(&pool, &top[i])),
                    None => format!("{:?}", ptcg::cards::ALL_TYPES[deck::primary_type(&pool, &top[i])]),
                };
                println!("{:>10.3}  {style}{}", worst[i], if spread > 0.12 { "   (pilot-sensitive)" } else { "" });
                std::fs::write(format!("{out}/rank{:02}.txt", rank + 1), deck::to_text(&pool, &top[i])).ok();
            }
            if let Some(ar) = &arch {
                let mut cells: Vec<&(Deck, f64, usize)> = ar.elites.iter().collect();
                cells.sort_by(|x, y| y.1.partial_cmp(&x.1).unwrap());
                println!("\narchive: {} style cells", cells.len());
                for (d, s, c) in &cells {
                    println!("  {:<46} {:.3}", ar.describe(*c), s);
                    std::fs::write(format!("{out}/cell{:03}.txt", c), deck::to_text(&pool, d)).ok();
                }
            }
            let best = &top[order[0]];
            println!("\nBest deck (also in {out}/rank01.txt):\n{}", deck::to_text(&pool, best));
            surrogate_report(&pool, &res.surrogate, best, &top, &res.field, obj);
        }
        "meta" => {
            let decks = deck::load_dir(&pool, &a.get("--decks").unwrap_or_else(|| die("--decks DIR required".into()))).unwrap_or_else(|e| die(e));
            let cfg = EvalCfg { games: a.num("--games", 100), pilot: pilot("--pilot", "greedy"), threads: th, race_rounds: 1 };
            let ds: Vec<Deck> = decks.iter().map(|x| x.1.clone()).collect();
            let t0 = Instant::now();
            let m = builder::matchup_matrix(&pool, &ds, &cfg, seed);
            let eq = builder::nash(&m, 20000);
            println!("matchups ({:?}, {} games per pair, {:.1}s)", cfg.pilot, cfg.games * 2, t0.elapsed().as_secs_f64());
            print!("{:<16}", "");
            for (n, _) in &decks {
                print!("{:>8}", &n[..n.len().min(7)]);
            }
            println!("   avg   equilibrium");
            let mut order: Vec<usize> = (0..ds.len()).collect();
            order.sort_by(|&x, &y| eq[y].partial_cmp(&eq[x]).unwrap());
            for &i in &order {
                print!("{:<16}", &decks[i].0[..decks[i].0.len().min(15)]);
                for j in 0..ds.len() {
                    print!("{:>8.2}", m[i][j]);
                }
                let avg: f64 = (0..ds.len()).filter(|&j| j != i).map(|j| m[i][j]).sum::<f64>() / (ds.len() - 1).max(1) as f64;
                println!("  {avg:.3}  {:>6.1}%", eq[i] * 100.0);
            }
        }
        "coach" => {
            let d = load("--deck");
            let field = meta_field(&pool, Some(a.get("--field").unwrap_or_else(|| die("--field DIR required".into()))));
            let cfg = EvalCfg { games: a.num("--games", 16), pilot: pilot("--pilot", "heuristic"), threads: th, race_rounds: a.num("--race", 4) };
            let obj = Objective::parse(&a.str("--objective", "robust:0.5")).unwrap_or_else(|e| die(e));
            let best = builder::coach(&pool, &d, &field, &cfg, obj, a.num("--rounds", 10), seed, &mut |s| println!("{s}"));
            let text = deck::to_text(&pool, &best);
            if let Some(out) = a.get("--out") {
                std::fs::write(out, &text).ok();
            }
            println!("\n{text}");
        }
        _ => println!("{HELP}"),
    }
}

/// Which pilots get the opponent model: `--opp-model-for a | b | both` (default both).
type Model = Option<std::sync::Arc<ptcg::oppmodel::DeckModel>>;
fn model_seats(a: &Args, m: &Model) -> (Model, Model) {
    match a.get("--opp-model-for").unwrap_or("both") {
        "a" => (m.clone(), None),
        "b" => (None, m.clone()),
        _ => (m.clone(), m.clone()),
    }
}

/// Opponent-decklist model (F29) from DIR, leaving out the decks being played.
fn opp_model(pool: &Pool, dir: Option<&str>, exclude: &[&[u16]]) -> Option<std::sync::Arc<ptcg::oppmodel::DeckModel>> {
    let m = ptcg::oppmodel::DeckModel::load(pool, dir?, exclude);
    println!("opponent model: {} lists, {} archetypes", m.len(), m.archetypes.len());
    Some(std::sync::Arc::new(m))
}

/// Field from a directory of decks; weights from DIR/weights.txt ("name weight"), default 1.
fn meta_field(pool: &Pool, dir: Option<&str>) -> Field {
    let mut f = Field::default();
    let Some(dir) = dir else { return f };
    let decks = deck::load_dir(pool, dir).unwrap_or_else(|e| die(e));
    let weights: std::collections::HashMap<String, f64> = std::fs::read_to_string(format!("{dir}/weights.txt"))
        .unwrap_or_default()
        .lines()
        .filter_map(|l| {
            let (n, w) = l.trim().rsplit_once(' ')?;
            Some((n.trim().to_string(), w.parse().ok()?))
        })
        .collect();
    for (name, d) in decks {
        let w = *weights.get(&name).unwrap_or(&1.0);
        f.push(d, w, name, true);
    }
    f
}

fn surrogate_report(pool: &Pool, sur: &Surrogate, best: &Deck, top: &[Deck], field: &Field, obj: Objective) {
    if !sur.trained() {
        return;
    }
    let base = deck::counts(pool, best);
    let fc: Vec<Vec<u8>> = field.decks.iter().map(|d| deck::counts(pool, d)).collect();
    let w = field.normalized();
    let score = |r: &[f64]| builder::combine(r, &w, obj);
    let v = sur.card_values(&base, &fc, &score);
    let mut adds: Vec<usize> = (0..pool.len()).filter(|&i| base[i] < 4 && !pool.cards[i].basic_energy).collect();
    adds.sort_by(|&x, &y| v[y].partial_cmp(&v[x]).unwrap());
    let mut cuts: Vec<usize> = (0..pool.len()).filter(|&i| base[i] > 0).collect();
    cuts.sort_by(|&x, &y| v[x].partial_cmp(&v[y]).unwrap());
    println!("surrogate (DeepFM matchup ensemble, {} matchup samples, train mse {:.4}):", sur.data.len(), sur.last_mse);
    let fmt = |ids: &[usize]| ids.iter().take(8).map(|&i| format!("{} {:+.3}", pool.label(i as u16), v[i])).collect::<Vec<_>>().join(", ");
    println!("  would add next : {}", fmt(&adds));
    println!("  weakest in list: {}", fmt(&cuts));
    let mut used: Vec<usize> = (0..pool.len()).filter(|&i| top.iter().any(|d| d.contains(&(i as u16)))).collect();
    used.retain(|&i| !pool.cards[i].basic_energy);
    let mut pairs = Vec::new();
    for (x, &i) in used.iter().enumerate() {
        for &j in &used[x + 1..] {
            pairs.push((sur.synergy(i, j), i, j));
        }
    }
    pairs.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
    let syn: Vec<String> = pairs.iter().take(8).map(|(s, i, j)| format!("{} + {} ({s:+.3})", pool.label(*i as u16), pool.label(*j as u16))).collect();
    println!("  top synergies  : {}", syn.join(", "));
    // which of our cards does best against the cards the field plays most
    let mut field_cards: Vec<(usize, f64)> = (0..pool.len())
        .filter(|&i| !pool.cards[i].basic_energy)
        .map(|i| (i, fc.iter().zip(&w).map(|(c, w)| c[i] as f64 * w).sum::<f64>()))
        .filter(|x| x.1 > 0.0)
        .collect();
    field_cards.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
    let mut ctr = Vec::new();
    for &(j, _) in field_cards.iter().take(6) {
        if let Some(&i) = used.iter().max_by(|&&x, &&y| sur.counter(x, j).partial_cmp(&sur.counter(y, j)).unwrap()) {
            ctr.push(format!("vs {}: {} ({:+.3})", pool.label(j as u16), pool.label(i as u16), sur.counter(i, j)));
        }
    }
    println!("  best answers   : {}", ctr.join(", "));
}

fn bench(pool: &Pool, games: u64, th: usize) {
    let mut rng = Rng::new(7);
    let decks: Vec<Deck> = (0..32).map(|_| deck::random_deck(pool, &mut rng)).collect();
    for kind in [AgentKind::Random, AgentKind::Heuristic] {
        // single core
        let n1 = games / 4;
        let t0 = Instant::now();
        let mut dec = 0u64;
        let mut turns = 0u64;
        for k in 0..n1 {
            let mut x = kind.make(k);
            let mut y = kind.make(k + 77);
            let r = play_game(pool, &decks[(k % 32) as usize], &decks[((k * 7 + 3) % 32) as usize], x.as_mut(), y.as_mut(), k);
            dec += r.decisions as u64;
            turns += r.turns as u64;
        }
        let dt = t0.elapsed().as_secs_f64();
        println!(
            "{:<10} 1 core : {:>9.0} games/s  {:>11.0} decisions/s  (avg {:.1} turns, {:.0} decisions/game)",
            format!("{kind:?}"),
            n1 as f64 / dt,
            dec as f64 / dt,
            turns as f64 / n1 as f64,
            dec as f64 / n1 as f64
        );
        // all cores
        let ks: Vec<u64> = (0..games).collect();
        let t0 = Instant::now();
        let r = par_map(&ks, th, |&k| {
            let mut x = kind.make(k);
            let mut y = kind.make(k + 77);
            play_game(pool, &decks[(k % 32) as usize], &decks[((k * 7 + 3) % 32) as usize], x.as_mut(), y.as_mut(), k).decisions
        });
        let dt = t0.elapsed().as_secs_f64();
        println!("{:<10} {th} cores: {:>9.0} games/s  {:>11.0} decisions/s", format!("{kind:?}"), games as f64 / dt, r.iter().map(|&x| x as f64).sum::<f64>() / dt);
    }
}
