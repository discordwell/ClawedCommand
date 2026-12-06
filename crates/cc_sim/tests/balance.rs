//! Balance guards from the December 2026 balance pass (docs/design/balance_2026-12.md).
//!
//! Equal-value armies meet on generated maps with plain attack-move orders, on
//! the game's own sim (`headless_sim_app`). Each test pins a finding from the
//! strong-strategy measurements: when a unit that dominated its cost bracket
//! comes back, or a dead unit dies again, these fail.

use bevy::prelude::*;
use cc_core::commands::{EntityId, GameCommand};
use cc_core::components::{Dead, Health, Owner, UnitKind, UnitType};
use cc_core::coords::GridPos;
use cc_core::map_gen::{MapGenParams, generate_map};
use cc_core::unit_stats::base_stats;
use cc_sim::harness::{headless_sim_app, spawn_combat_unit, step};
use cc_sim::resources::{CommandQueue, PlayerResources};

/// Food value of a unit: 1 GPU counts as 1 food (GPU piles up unspent in real games) and 1 supply as 8 food.
fn unit_value(kind: UnitKind) -> u32 {
    let s = base_stats(kind);
    s.food_cost + s.gpu_cost + 8 * s.supply_cost
}

/// Buy the kinds in turn until `budget` runs out.
fn army(kinds: &[UnitKind], budget: u32) -> Vec<UnitKind> {
    let mut out = Vec::new();
    let mut spent = 0;
    loop {
        for &k in kinds {
            if spent + unit_value(k) > budget {
                return out;
            }
            spent += unit_value(k);
            out.push(k);
        }
    }
}

/// Fraction of starting army value each side has left when one side is wiped
/// out or time runs out.
fn fight(a: &[UnitKind], b: &[UnitKind], seed: u64) -> (f64, f64) {
    let map_def = generate_map(&MapGenParams {
        width: 40,
        height: 40,
        seed,
        ..Default::default()
    });
    let mut app = headless_sim_app(map_def.to_game_map(), seed);
    let world = app.world_mut();
    world.insert_resource(PlayerResources::default());
    let (w, h) = (map_def.width as i32, map_def.height as i32);
    let p0 = map_def
        .spawn_points
        .iter()
        .find(|s| s.player == 0)
        .map(|s| GridPos::new(s.pos.0, s.pos.1))
        .unwrap();
    // Player 1 stands at the exact rotation of player 0, so both get the same ground.
    let bases = [p0, GridPos::new(w - 1 - p0.x, h - 1 - p0.y)];
    for (player, units) in [(0u8, a), (1u8, b)] {
        let base = bases[player as usize];
        let s = if player == 0 { 1 } else { -1 };
        for (i, &kind) in units.iter().enumerate() {
            let i = i as i32;
            let pos = GridPos::new(base.x + s * (i % 6 - 2), base.y + s * (i / 6 + 2));
            spawn_combat_unit(world, pos, player, kind);
        }
    }
    let total = |units: &[UnitKind]| units.iter().map(|&k| unit_value(k) as f64).sum::<f64>();
    let start = [total(a), total(b)];

    let mut left = [0.0f64; 2];
    for tick in 0..2500u32 {
        let world = app.world_mut();
        let mut units: Vec<(Entity, u8, UnitKind, GridPos, f64)> = world
            .query_filtered::<(
                Entity,
                &Owner,
                &UnitType,
                &cc_core::components::GridCell,
                &Health,
            ), Without<Dead>>()
            .iter(world)
            .map(|(e, o, u, g, hp)| {
                let frac = hp.current.to_num::<f64>() / hp.max.to_num::<f64>();
                (e, o.player_id, u.kind, g.pos, frac)
            })
            .collect();
        units.sort_by_key(|u| u.0);
        left = [0.0; 2];
        for u in &units {
            left[u.1 as usize] += unit_value(u.2) as f64 * u.4;
        }
        if left[0] == 0.0 || left[1] == 0.0 {
            break;
        }
        if tick % 20 == 0 {
            // Both armies attack-move onto the other's centroid.
            for player in 0..2u8 {
                let foes: Vec<&GridPos> = units
                    .iter()
                    .filter(|u| u.1 != player)
                    .map(|u| &u.3)
                    .collect();
                let n = foes.len() as i32;
                let target = GridPos::new(
                    foes.iter().map(|p| p.x).sum::<i32>() / n,
                    foes.iter().map(|p| p.y).sum::<i32>() / n,
                );
                let ids = units
                    .iter()
                    .filter(|u| u.1 == player)
                    .map(|u| EntityId::from_entity(u.0))
                    .collect();
                world.resource_mut::<CommandQueue>().push_for_player(
                    player,
                    GameCommand::AttackMove {
                        unit_ids: ids,
                        target,
                    },
                );
            }
        }
        step(&mut app);
    }
    (left[0] / start[0], left[1] / start[1])
}

/// Mean value-left margin of army `a` over army `b` across seeds and both
/// sides: +1 means `a` always won untouched, -1 the reverse.
fn margin(a: &[UnitKind], b: &[UnitKind], budget: u32) -> f64 {
    let (a, b) = (army(a, budget), army(b, budget));
    let seeds = [1u64, 2, 3, 4];
    let mut sum = 0.0;
    for &seed in &seeds {
        let (x, y) = fight(&a, &b, seed);
        sum += x - y;
        let (y, x) = fight(&b, &a, seed);
        sum += x - y;
    }
    let m = sum / (2 * seeds.len()) as f64;
    eprintln!("margin {:?} vs {:?}: {m:.2}", a[0], b[0]);
    m
}

const BUDGET: u32 = 1200;

/// Swarmers once beat every catGPT army of equal value (Lanchester efficiency
/// 4.6x a Nuisance's). Mice win by numbers and swarm abilities, not raw stats.
#[test]
fn swarmers_do_not_crush_nuisances_at_equal_value() {
    let m = margin(&[UnitKind::Swarmer], &[UnitKind::Nuisance], BUDGET);
    assert!(m < 0.5, "Swarmer margin over Nuisance {m:.2}");
}

/// Shriekers at 55 food out-traded Hissers at 100 two to one.
#[test]
fn shriekers_do_not_crush_hissers_at_equal_value() {
    let m = margin(&[UnitKind::Shrieker], &[UnitKind::Hisser], BUDGET);
    assert!(m < 0.5, "Shrieker margin over Hisser {m:.2}");
}

/// Plaguetails at 45 food were a better Hisser than the Hisser.
#[test]
fn plaguetails_do_not_crush_hissers_at_equal_value() {
    let m = margin(&[UnitKind::Plaguetail], &[UnitKind::Hisser], BUDGET);
    assert!(m < 0.5, "Plaguetail margin over Hisser {m:.2}");
}

/// Flying Foxes lost to every ground army of equal value.
#[test]
fn flying_foxes_hold_their_own_against_nuisances() {
    let m = margin(&[UnitKind::FlyingFox], &[UnitKind::Nuisance], BUDGET);
    assert!(m > -0.5, "Flying Fox margin over Nuisance {m:.2}");
}

/// Quillbacks, the Clawed heavy, lost to nearly every army of equal value.
#[test]
fn quillbacks_hold_their_own_against_nuisances() {
    let m = margin(&[UnitKind::Quillback], &[UnitKind::Nuisance], BUDGET);
    assert!(m > -0.5, "Quillback margin over Nuisance {m:.2}");
}

#[test]
#[ignore]
fn print_matrix() {
    use UnitKind::*;
    let units: Vec<UnitKind> = std::env::var("UNITS")
        .map(|v| v.split(',').map(|k| k.parse().unwrap()).collect())
        .unwrap_or_else(|_| {
            vec![
                Nuisance, Chonk, Hisser, FlyingFox, Mouser, Swarmer, Shrieker, Plaguetail, Sparks,
                Quillback, Gnawer,
            ]
        });
    for (i, &a) in units.iter().enumerate() {
        for &b in &units[i + 1..] {
            margin(&[a], &[b], BUDGET);
        }
    }
}
