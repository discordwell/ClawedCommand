//! Balance runner: round-robin leagues of strategies and cost-equal army fights,
//! both on the headless arena.
//!
//! League: every pair of strategies plays every seed from both sides.
//!   cargo run -p cc_agent --bin balance --features harness -- league \
//!     --strategies training/arena/strong/catgpt/hold.lua,fsm:catGPT --seeds 1-20
//!
//! Fights: armies of equal cost meet on open ground, both sides driven by the
//! shared strong plan and micro scripts.
//!   cargo run -p cc_agent --bin balance --features harness -- fights \
//!     --armies catGPT/Hisser,catGPT/Chonk+Hisser,"The Clawed/Swarmer" --seeds 1-10

#[cfg(feature = "harness")]
fn main() {
    harness_main::run();
}

#[cfg(not(feature = "harness"))]
fn main() {
    eprintln!("balance requires --features harness");
    std::process::exit(1);
}

#[cfg(feature = "harness")]
mod harness_main {
    use std::collections::BTreeMap;
    use std::path::{Path, PathBuf};
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use cc_agent::arena::{ArenaConfig, BotConfig, KindStats, ScriptSource, run_arena_match};
    use cc_core::components::{Faction, UnitKind};
    use cc_core::unit_stats::base_stats;
    use cc_sim::ai::fsm::{AiDifficulty, AiPersonalityProfile, faction_personality};
    use cc_sim::harness::MatchOutcome;
    use clap::{Parser, Subcommand};
    use serde::Serialize;

    #[derive(Parser)]
    #[command(name = "balance")]
    struct Cli {
        #[command(subcommand)]
        mode: Mode,
    }

    #[derive(Subcommand)]
    enum Mode {
        /// Round-robin of strategies over full matches.
        League {
            /// Comma-separated strategy files, or `fsm:<faction>` for the bare FSM.
            #[arg(long)]
            strategies: String,
            #[arg(long, default_value = "1-20")]
            seeds: String,
            #[arg(long, default_value_t = 6000)]
            max_ticks: u64,
            #[arg(long, default_value_t = 8)]
            threads: usize,
            /// Write every match row and the summary as JSON here.
            #[arg(long)]
            out: Option<PathBuf>,
        },
        /// Round-robin of equal-cost armies with no economy.
        Fights {
            /// Comma-separated `Faction/Kind[+Kind...]` armies.
            #[arg(long)]
            armies: String,
            #[arg(long, default_value = "1-10")]
            seeds: String,
            /// Army value in food, counting 1 GPU as 1 food and 1 supply as 8 food.
            #[arg(long, default_value_t = 1500)]
            budget: u32,
            #[arg(long, default_value_t = 3000)]
            max_ticks: u64,
            #[arg(long, default_value_t = 8)]
            threads: usize,
            #[arg(long)]
            out: Option<PathBuf>,
        },
    }

    pub fn run() {
        match Cli::parse().mode {
            Mode::League {
                strategies,
                seeds,
                max_ticks,
                threads,
                out,
            } => {
                let strategies: Vec<Strategy> = split_list(&strategies)
                    .iter()
                    .map(|s| Strategy::load(s))
                    .collect();
                league(&strategies, &parse_seeds(&seeds), max_ticks, threads, out);
            }
            Mode::Fights {
                armies,
                seeds,
                budget,
                max_ticks,
                threads,
                out,
            } => {
                let armies: Vec<Army> = split_list(&armies)
                    .iter()
                    .map(|s| Army::parse(s, budget))
                    .collect();
                fights(&armies, &parse_seeds(&seeds), max_ticks, threads, out);
            }
        }
    }

    // -----------------------------------------------------------------------
    // Inputs
    // -----------------------------------------------------------------------

    fn split_list(s: &str) -> Vec<String> {
        s.split(',')
            .map(|p| p.trim().to_string())
            .filter(|p| !p.is_empty())
            .collect()
    }

    /// `1-20` or `1,5,9`.
    fn parse_seeds(s: &str) -> Vec<u64> {
        if let Some((a, b)) = s.split_once('-') {
            let (a, b): (u64, u64) = (a.parse().unwrap(), b.parse().unwrap());
            (a..=b).collect()
        } else {
            s.split(',').map(|x| x.trim().parse().unwrap()).collect()
        }
    }

    fn faction(name: &str) -> Faction {
        Faction::from_faction_str(name).unwrap_or_else(|| panic!("unknown faction '{name}'"))
    }

    /// The shared plan and micro scripts every strong strategy runs under.
    fn strong_dir() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../training/arena/strong")
    }

    /// A strategy: the FSM lieutenant (economy, building, production by the
    /// profile's unit mix) plus, unless bare, a strategy script that sets the
    /// shared plan's knobs, the plan, and the micro.
    #[derive(Clone)]
    struct Strategy {
        name: String,
        faction: Faction,
        profile: AiPersonalityProfile,
        scripts: Option<Vec<ScriptSource>>,
    }

    impl Strategy {
        fn load(spec: &str) -> Self {
            if let Some(f) = spec.strip_prefix("fsm:") {
                let faction = faction(f);
                return Self {
                    name: format!("fsm/{}", faction.as_str()),
                    faction,
                    profile: faction_personality(faction),
                    scripts: None,
                };
            }
            let path = PathBuf::from(spec);
            let source = std::fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
            let tag = |key: &str| {
                source.lines().find_map(|l| {
                    l.trim()
                        .strip_prefix("--")
                        .map(str::trim)
                        .and_then(|l| l.strip_prefix(&format!("@{key}:")))
                        .map(|v| v.trim().to_string())
                })
            };
            let faction = faction(&tag("faction").expect("strategy needs -- @faction:"));
            let mut profile = faction_personality(faction);
            // The FSM leaves BuildUp at half this army size and only builds
            // tech in MidGame, so the threshold paces its tech. The plan
            // script overrides its attack orders for every free unit.
            profile.attack_threshold =
                tag("attack_at").map_or(16, |v| v.parse().expect("attack_at"));
            profile.chaos_factor = 0;
            if let Some(mix) = tag("mix") {
                profile.unit_preferences = mix
                    .split(',')
                    .map(|part| {
                        let (kind, weight) = part.trim().split_once(':').expect("Kind:weight");
                        let kind: UnitKind = kind.trim().parse().expect("unit kind");
                        (kind, weight.trim().parse().expect("weight"))
                    })
                    .collect();
            }
            if let Some(w) = tag("workers") {
                profile.target_workers = w.parse().expect("workers");
            }
            let stem = path.file_stem().unwrap().to_string_lossy();
            let dir = path
                .parent()
                .and_then(|p| p.file_name())
                .map(|d| d.to_string_lossy().to_string())
                .unwrap_or_default();
            Self {
                name: format!("{dir}/{stem}"),
                faction,
                profile,
                scripts: Some(vec![
                    ScriptSource::File(path),
                    ScriptSource::File(strong_dir().join("plan.lua")),
                    ScriptSource::File(strong_dir().join("micro.lua")),
                ]),
            }
        }
    }

    /// Effective cost of a unit in food.
    fn unit_value(kind: UnitKind) -> u32 {
        let s = base_stats(kind);
        s.food_cost + s.gpu_cost + 8 * s.supply_cost
    }

    #[derive(Clone)]
    struct Army {
        name: String,
        faction: Faction,
        units: Vec<(UnitKind, u32)>,
    }

    impl Army {
        /// `Faction/Kind+Kind`: buy the kinds in turn until the budget runs out.
        fn parse(spec: &str, budget: u32) -> Self {
            let (f, kinds) = spec.split_once('/').expect("Faction/Kind");
            let kinds: Vec<UnitKind> = kinds
                .split('+')
                .map(|k| k.trim().parse().expect("unit kind"))
                .collect();
            let mut counts: BTreeMap<String, (UnitKind, u32)> = BTreeMap::new();
            let mut spent = 0;
            'buy: loop {
                for &k in &kinds {
                    let v = unit_value(k);
                    if spent + v > budget {
                        break 'buy;
                    }
                    spent += v;
                    counts.entry(k.to_string()).or_insert((k, 0)).1 += 1;
                }
            }
            Self {
                name: spec.to_string(),
                faction: faction(f),
                units: counts.into_values().filter(|(_, n)| *n > 0).collect(),
            }
        }
    }

    // -----------------------------------------------------------------------
    // Running
    // -----------------------------------------------------------------------

    /// Result of one match from side A's point of view.
    #[derive(Serialize, Clone)]
    struct Row {
        a: String,
        b: String,
        seed: u64,
        a_is_p0: bool,
        /// 1 win, 0.5 draw or timeout, 0 loss for A.
        a_score: f64,
        outcome: String,
        ticks: u64,
        a_kinds: BTreeMap<String, KindStats>,
        b_kinds: BTreeMap<String, KindStats>,
    }

    fn bot(player_id: u8, faction: Faction, profile: AiPersonalityProfile) -> BotConfig {
        BotConfig {
            player_id,
            difficulty: AiDifficulty::Medium,
            profile,
            faction,
        }
    }

    /// Run `jobs` across `threads` workers.
    fn run_pool<J: Sync, R: Send>(
        jobs: &[J],
        threads: usize,
        f: impl Fn(&J) -> R + Sync,
    ) -> Vec<R> {
        let next = AtomicUsize::new(0);
        let done = AtomicUsize::new(0);
        let results: Mutex<Vec<(usize, R)>> = Mutex::new(Vec::new());
        std::thread::scope(|scope| {
            for _ in 0..threads.max(1) {
                scope.spawn(|| {
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        if i >= jobs.len() {
                            break;
                        }
                        let r = f(&jobs[i]);
                        results.lock().unwrap().push((i, r));
                        let n = done.fetch_add(1, Ordering::Relaxed) + 1;
                        if n % 50 == 0 || n == jobs.len() {
                            eprintln!("  {n}/{} matches", jobs.len());
                        }
                    }
                });
            }
        });
        let mut results = results.into_inner().unwrap();
        results.sort_by_key(|(i, _)| *i);
        results.into_iter().map(|(_, r)| r).collect()
    }

    fn score(outcome: &MatchOutcome, a_player: u8) -> f64 {
        match outcome {
            MatchOutcome::Victory { winner, .. } if *winner == a_player => 1.0,
            MatchOutcome::Victory { .. } => 0.0,
            _ => 0.5,
        }
    }

    fn play(a: (&str, u8), b: &str, seed: u64, mut config: ArenaConfig) -> Row {
        config.seed = seed;
        let (a_name, a_player) = a;
        let result = run_arena_match(&config);
        if let MatchOutcome::Error { message, .. } = &result.outcome {
            eprintln!("  match error {a_name} vs {b} seed {seed}: {message}");
        }
        for e in result.stats.script_errors.iter().take(1) {
            eprintln!(
                "  script error {} at {}: {}",
                e.script_name, e.tick, e.message
            );
        }
        let ap = a_player as usize;
        Row {
            a: a_name.to_string(),
            b: b.to_string(),
            seed,
            a_is_p0: a_player == 0,
            a_score: score(&result.outcome, a_player),
            outcome: result.outcome.to_string(),
            ticks: result.final_tick,
            a_kinds: result.stats.players[ap].by_kind.clone(),
            b_kinds: result.stats.players[1 - ap].by_kind.clone(),
        }
    }

    fn league(
        strategies: &[Strategy],
        seeds: &[u64],
        max_ticks: u64,
        threads: usize,
        out: Option<PathBuf>,
    ) {
        let mut jobs = Vec::new();
        for i in 0..strategies.len() {
            for j in (i + 1)..strategies.len() {
                for &seed in seeds {
                    for a_is_p0 in [true, false] {
                        jobs.push((i, j, seed, a_is_p0));
                    }
                }
            }
        }
        eprintln!(
            "league: {} strategies, {} matches",
            strategies.len(),
            jobs.len()
        );
        let rows = run_pool(&jobs, threads, |&(i, j, seed, a_is_p0)| {
            let (a, b) = (&strategies[i], &strategies[j]);
            let (p0, p1) = if a_is_p0 { (a, b) } else { (b, a) };
            let config = ArenaConfig {
                max_ticks,
                bots: [
                    bot(0, p0.faction, p0.profile.clone()),
                    bot(1, p1.faction, p1.profile.clone()),
                ],
                scripts: [p0.scripts.clone(), p1.scripts.clone()],
                ..Default::default()
            };
            play(
                (&a.name, if a_is_p0 { 0 } else { 1 }),
                &b.name,
                seed,
                config,
            )
        });
        let names: Vec<String> = strategies.iter().map(|s| s.name.clone()).collect();
        let factions: BTreeMap<String, String> = strategies
            .iter()
            .map(|s| (s.name.clone(), s.faction.as_str().to_string()))
            .collect();
        report(&names, &factions, &rows, out);
    }

    fn fights(
        armies: &[Army],
        seeds: &[u64],
        max_ticks: u64,
        threads: usize,
        out: Option<PathBuf>,
    ) {
        for a in armies {
            eprintln!("  {}: {:?}", a.name, a.units);
        }
        let mut jobs = Vec::new();
        for i in 0..armies.len() {
            for j in (i + 1)..armies.len() {
                for &seed in seeds {
                    for a_is_p0 in [true, false] {
                        jobs.push((i, j, seed, a_is_p0));
                    }
                }
            }
        }
        eprintln!("fights: {} armies, {} fights", armies.len(), jobs.len());
        let push_now = ScriptSource::Inline {
            name: "fight".into(),
            source: "ctx:blackboard_set('push_ratio', 0)\nctx:blackboard_set('push_min', 0)\n"
                .into(),
        };
        let scripts = Some(vec![
            push_now,
            ScriptSource::File(strong_dir().join("plan.lua")),
            ScriptSource::File(strong_dir().join("micro.lua")),
        ]);
        let rows = run_pool(&jobs, threads, |&(i, j, seed, a_is_p0)| {
            let (a, b) = (&armies[i], &armies[j]);
            let (p0, p1) = if a_is_p0 { (a, b) } else { (b, a) };
            // Interleave kinds and rotate the order by seed, so each seed puts
            // different units in the front rank.
            let mut extra_spawns = Vec::new();
            for (player, army) in [(0u8, p0), (1u8, p1)] {
                let mut order = Vec::new();
                let most = army.units.iter().map(|(_, n)| *n).max().unwrap_or(0);
                for round in 0..most {
                    for &(kind, n) in &army.units {
                        if round < n {
                            order.push(kind);
                        }
                    }
                }
                let shift = seed as usize % order.len().max(1);
                order.rotate_left(shift);
                extra_spawns.extend(order.into_iter().map(|k| (player, k, 1)));
            }
            let config = ArenaConfig {
                max_ticks,
                map_size: (48, 48),
                bots: [
                    bot(0, p0.faction, faction_personality(p0.faction)),
                    bot(1, p1.faction, faction_personality(p1.faction)),
                ],
                scripts: [scripts.clone(), scripts.clone()],
                extra_spawns,
                starting_entities: false,
                ..Default::default()
            };
            play(
                (&a.name, if a_is_p0 { 0 } else { 1 }),
                &b.name,
                seed,
                config,
            )
        });
        let names: Vec<String> = armies.iter().map(|a| a.name.clone()).collect();
        let factions: BTreeMap<String, String> = armies
            .iter()
            .map(|a| (a.name.clone(), a.faction.as_str().to_string()))
            .collect();
        report(&names, &factions, &rows, out);
    }

    // -----------------------------------------------------------------------
    // Reporting
    // -----------------------------------------------------------------------

    #[derive(Serialize)]
    struct Summary {
        /// Mean score per entrant (1 win, 0.5 draw, 0 loss).
        score: BTreeMap<String, f64>,
        /// Mean score of `a` against `b`.
        matrix: BTreeMap<String, BTreeMap<String, f64>>,
        /// Mean score per faction over cross-faction games only.
        faction_score: BTreeMap<String, f64>,
        /// Share of all games won by player 0, draws excluded.
        p0_win_share: f64,
        timeouts_or_draws: usize,
        games: usize,
        /// Per faction, per unit kind: fielded, lost, and share of the faction's fielded units.
        kinds: BTreeMap<String, BTreeMap<String, KindStats>>,
    }

    fn report(
        names: &[String],
        factions: &BTreeMap<String, String>,
        rows: &[Row],
        out: Option<PathBuf>,
    ) {
        let mut total: BTreeMap<String, (f64, u32)> = BTreeMap::new();
        let mut pair: BTreeMap<(String, String), (f64, u32)> = BTreeMap::new();
        let mut fac: BTreeMap<String, (f64, u32)> = BTreeMap::new();
        let mut kinds: BTreeMap<String, BTreeMap<String, KindStats>> = BTreeMap::new();
        let (mut p0_wins, mut decided, mut draws) = (0u32, 0u32, 0usize);
        for r in rows {
            for (me, them, s, my_kinds) in [
                (&r.a, &r.b, r.a_score, &r.a_kinds),
                (&r.b, &r.a, 1.0 - r.a_score, &r.b_kinds),
            ] {
                let t = total.entry(me.clone()).or_default();
                t.0 += s;
                t.1 += 1;
                let p = pair.entry((me.clone(), them.clone())).or_default();
                p.0 += s;
                p.1 += 1;
                if factions[me] != factions[them] {
                    let f = fac.entry(factions[me].clone()).or_default();
                    f.0 += s;
                    f.1 += 1;
                }
                let fk = kinds.entry(factions[me].clone()).or_default();
                for (k, ks) in my_kinds {
                    let e = fk.entry(k.clone()).or_default();
                    e.fielded += ks.fielded;
                    e.lost += ks.lost;
                }
            }
            if r.a_score == 0.5 {
                draws += 1;
            } else {
                decided += 1;
                let p0_won = (r.a_score == 1.0) == r.a_is_p0;
                if p0_won {
                    p0_wins += 1;
                }
            }
        }
        let mean = |(s, n): (f64, u32)| if n == 0 { 0.0 } else { s / n as f64 };
        let summary = Summary {
            score: total.iter().map(|(k, v)| (k.clone(), mean(*v))).collect(),
            matrix: names
                .iter()
                .map(|a| {
                    let row = names
                        .iter()
                        .filter_map(|b| {
                            pair.get(&(a.clone(), b.clone()))
                                .map(|v| (b.clone(), mean(*v)))
                        })
                        .collect();
                    (a.clone(), row)
                })
                .collect(),
            faction_score: fac.iter().map(|(k, v)| (k.clone(), mean(*v))).collect(),
            p0_win_share: if decided == 0 {
                0.5
            } else {
                p0_wins as f64 / decided as f64
            },
            timeouts_or_draws: draws,
            games: rows.len(),
            kinds,
        };

        // Markdown to stdout.
        println!(
            "\n## Scores ({} games, {} draws or timeouts, P0 won {:.0}% of decided games)\n",
            summary.games,
            summary.timeouts_or_draws,
            summary.p0_win_share * 100.0
        );
        let mut ranked: Vec<_> = summary.score.iter().collect();
        ranked.sort_by(|a, b| b.1.partial_cmp(a.1).unwrap());
        println!("| entrant | score |");
        println!("|---|---|");
        for (n, s) in &ranked {
            println!("| {n} | {:.2} |", s);
        }
        println!("\n## Matrix (row's mean score vs column)\n");
        print!("| |");
        for (i, _) in names.iter().enumerate() {
            print!(" {i} |");
        }
        println!();
        print!("|---|");
        for _ in names {
            print!("---|");
        }
        println!();
        for (i, a) in names.iter().enumerate() {
            print!("| {i} {a} |");
            for b in names {
                match summary.matrix[a].get(b) {
                    Some(v) => print!(" {:.2} |", v),
                    None => print!(" - |"),
                }
            }
            println!();
        }
        if !summary.faction_score.is_empty() {
            println!("\n## Faction score (cross-faction games)\n");
            println!("| faction | score |");
            println!("|---|---|");
            for (f, s) in &summary.faction_score {
                println!("| {f} | {:.2} |", s);
            }
        }
        println!("\n## Units fielded and lost\n");
        println!("| faction | unit | fielded | lost | share of fielded |");
        println!("|---|---|---|---|---|");
        for (f, ks) in &summary.kinds {
            let all: u32 = ks.values().map(|k| k.fielded).sum();
            for (k, s) in ks {
                println!(
                    "| {f} | {k} | {} | {} | {:.1}% |",
                    s.fielded,
                    s.lost,
                    100.0 * s.fielded as f64 / all.max(1) as f64
                );
            }
        }
        if let Some(path) = out {
            if let Some(dir) = path.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let json = serde_json::json!({ "summary": summary, "rows": rows });
            std::fs::write(&path, serde_json::to_string_pretty(&json).unwrap()).unwrap();
            println!("\nWrote {}", path.display());
        }
    }
}
