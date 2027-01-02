//! A battle that is shown again ends as it did, also when the rules have changed
//! since.

use cc_harness::battle::open_skirmish;
use cc_harness::headless::HeadlessSim;
use cc_core::components::Faction;
use cc_sim::ai::fsm::AiDifficulty;
use cc_sim::campaign::mutator_state::MutatorState;
use cc_sim::record::{End, Given, Looker, Record, Replay, Setup, orders_from_outside};
use cc_sim::resources::GameState;

fn setup() -> Setup {
    Setup { map: "ford".into(), mine: Faction::CatGpt, enemy: Faction::TheClawed, level: AiDifficulty::Medium }
}

fn end(sim: &HeadlessSim) -> Option<End> {
    match sim.game_state() {
        GameState::Victory { winner } => Some(End { tick: sim.tick(), won: winner == 0 }),
        _ => None,
    }
}

/// The two ready lieutenants play it alone.
fn played() -> Record {
    let host = cc_harness::host::HeadlessHost::battle(open_skirmish(&setup()).unwrap(), None);
    let commander = host.commander(cc_agent::commander::Profile::Frontier);
    for name in ["quartermaster", "captain"] {
        commander.call("install_script", &serde_json::json!({"ready": name}));
    }
    let (mut looker, mut orders, mut frames) = (Looker::default(), Vec::new(), Vec::new());
    let end = loop {
        if host.with_sim(|sim| sim.tick()) == 2400 {
            commander.call("command", &serde_json::json!({"lua": "ctx:blackboard_set('mode', 'attack')"}));
        }
        let over = host.with_sim(|sim| {
            let tick = sim.tick();
            assert!(tick < 18_000, "nobody wins");
            orders.extend(orders_from_outside(sim.world_mut()).into_iter().map(|(by, order)| Given(tick, by, order)));
            sim.advance(1);
            let over = end(sim);
            frames.extend(looker.look(sim.world_mut(), over.is_some()));
            over
        });
        if let Some(end) = over {
            break end;
        }
    };
    Record { setup: setup(), who: "nobody".into(), words: String::new(), end, orders, lines: Vec::new(), frames }
}

fn shown(record: Record, change: impl Fn(&mut HeadlessSim)) -> (Replay, End) {
    let mut sim = open_skirmish(&record.setup).unwrap();
    change(&mut sim);
    let mut replay = Replay::new(record);
    loop {
        replay.give(sim.world_mut());
        sim.advance(1);
        replay.look(sim.world_mut());
        if let Some(end) = end(&sim) {
            return (replay, end);
        }
        assert!(sim.tick() < replay.record.end.tick + 50, "it has no end");
    }
}

#[test]
fn a_battle_ends_as_it_did_also_under_other_rules() {
    let record = played();
    let (replay, now) = shown(record.clone(), |_| ());
    assert_eq!((replay.off, now), (0, record.end));
    for (ours, theirs) in [(0.5, 2.0), (2.0, 0.5)] {
        let (replay, now) = shown(record.clone(), |sim| {
            let mut rules = sim.world_mut().resource_mut::<MutatorState>();
            rules.player_damage_multiplier = cc_core::math::Fixed::from_num(ours);
            rules.enemy_damage_multiplier = cc_core::math::Fixed::from_num(theirs);
        });
        println!("{ours} {theirs}: off in {} of {}, {now:?} and then {:?}", replay.off, replay.off + replay.agreed, record.end);
        assert!(replay.off > 0);
        assert_eq!(now.won, record.end.won);
        assert!(now.tick.abs_diff(record.end.tick) <= 2, "{now:?}, and then {:?}", record.end);
    }
}
