# The Strait: hint ladder

When Kell fails the Strait he wakes at his desk, and Rex gives him one more
hint. This page lists the hints in the order Rex gives them, what each one
teaches, the exact input, and the measured win rate. The words players read
(Rex's line, each owner's vague and explicit line, the HUD tip) live in
`assets/data/strait_hints.ron`; the base scene quotes them word for word.

## How to reproduce

```sh
cargo build -p cc_harness --bin strait_ladder
./target/debug/strait_ladder 30                    # 30 seeds per level
LADDER_SINGLES=1 ./target/debug/strait_ladder 30   # also each hint on its own
./target/debug/strait_ladder 30 ladder=HuntSoldiers,KillLaunchers+Airstrikes   # try another order
./target/debug/strait_ladder 30 patriot_range=120.0   # try a tuning change
```

The guard test plays the same 30 seeds per level and fails if a hint stops
raising the win rate or the table below drifts. It is ignored by default
because it plays 180 games; run it after any change to the Strait's config,
sim or policy, and update the table and the test's `DOCUMENTED` together:

```sh
cargo test -p cc_harness --test strait_ladder -- --ignored
```

`cc_agent::strait_policy::HumanPolicy` plays like a person: it sees only what the
player sees (ground units need drone or satellite vision; missiles and flying
shaheeds are radar tracks), decides every 1.5 seconds, and makes at most two
gestures per decision (a box-select plus a click, or one key). Its drone orders
come from `cc_core::strait::group_*`, the same functions the client's mouse and
keys call. Level 0 is the naive player: launch the convoy at once and send the
whole fleet to escort the lane. Each level adds the next hint's tricks. Scenarios
can hand the client's Strait to the same policy with `StraitPolicy(level)`.

## Results (default config, seeds 1 to 30, measured 2026-12-06)

| Level | Hint | Adds | Wins | Win rate | Avg through (wins) | Avg through (all) | Losses | Sunk by missiles / shore fire / shaheeds |
|---|---|---|---|---|---|---|---|---|
| 0 | | naive | 0/30 | 0% | - | 0.0 | tankers 30 | 26 / 124 / 0 |
| 1 | the_shore | HuntSoldiers + KillLaunchers + Airstrikes | 7/30 | 23% | 9.6 | 3.1 | tankers 23 | 38 / 94 / 0 |
| 2 | launch_window | LaunchWindow | 8/30 | 27% | 11.6 | 3.8 | base 17, tankers 5 | 0 / 31 / 0 |
| 3 | patriots_for_missiles | PatriotsMissilesOnly | 11/30 | 37% | 11.5 | 5.0 | base 13, tankers 6 | 5 / 39 / 0 |
| 4 | guard_the_base | GuardBase | 13/30 | 43% | 11.8 | 5.8 | base 6, tankers 11 | 5 / 57 / 0 |
| 5 | swarm_aa | SwarmAa + RebuildDrones | 29/30 | 97% | 11.7 | 11.3 | tankers 1 | 1 / 12 / 0 |

Every hint raises the win rate. Each hint on its own (naive player plus that
hint only) wins 0/30 except the first (7/30): the later hints only pay once the
shore is handled.

### Why the first hint teaches three tricks

The earlier ladder gave "kill the launchers" alone as the first hint, and it won
0/30: a player who handles one shore threat still loses to the other. Measured
on their own, soldiers win 0/30 and launchers with airstrikes 0/30; each of the
eight tricks alone wins 0/12; soldiers and launchers without airstrikes win
1/30, soldiers and airstrikes without the satellite 0/30. Shore fire and missiles each sink five tankers on
their own, so the first hint has to cover both, and the airstrikes are what make
the launchers dead in time. Hints 2 to 5 are one idea each. No balance value
changed.

The script's eight tricks map onto five hints: `kill_soldiers`, `kill_launchers`
and `airstrikes` became `the_shore`; `rebuild_drones` joined `swarm_aa`;
`ready_bombs` is folded into the explicit lines (send a drone with a bomb ready),
since every policy that bombs already does it. The script's `launch_window` said
the opposite of what wins ("don't hold them forever"); the hint now says what the
policy does: hold until the shore is quiet, launch by five minutes.

## What sinks a convoy

- **Missiles.** Five launchers hide on the north shore (y 4), roll out to fire
  (y 9), fire one missile at the nearest tanker, and relocate. They are visible
  for 7 seconds per cycle. Patriots at Dubai shoot down missiles within 90 tiles
  of the base, which reaches the lane from x 0 to about x 137 of 300.
- **Shore fire.** Nine soldiers walk south from the shore, dig in beside the lane
  (y 28), and hit any tanker within 3.5 tiles every 10 seconds. That reaches all
  three tanker lanes (y 29, 30 and 31). Tankers have 3 HP. A trickle of
  reinforcements adds more.
- **AA.** Three AA drones hunt the nearest drone. One locks on, and a drone
  without a ready flare dies about 6 seconds later. Three drones with flares
  ready inside its red circle overwhelm it.
- **The base.** While the convoy waits, every missile and shaheed goes for
  Dubai (16 HP). With Patriots on all targets, the shaheeds burn the 14 Patriots
  and the base falls in about two minutes.

The mission fails when 5 tankers are lost or the base falls. A loss sets the
persistent counter `dream_strait.last_loss` (1 tankers, 2 base, 3 base fell
before any tanker sailed) and `dream_strait.failures` goes up by one; the wake
scene reads both.

## The ladder

Rex gives hint `n` on the wake after failure `n`. Before that, the hint's owners
on the base say it vaguely; after, explicitly. The HUD tip shows in the Strait
from the next attempt on.

| # | Hint | Owners | HUD tip |
|---|---|---|---|
| 1 | `the_shore` | Pete (soldiers), Pvt. Dobbs (launchers), Lt. Park (airstrikes) | SHORE: Box 4 drones, P, click two points along the north shore; make 4 groups. B on a red cross. O where a trail starts, then X on the pad. |
| 2 | `launch_window` | The Colonel | WAIT: Don't press Enter at once. Launch when no trail or soldier has shown for 30 seconds, and by 5:00 at the latest. |
| 3 | `patriots_for_missiles` | SSgt. Bell | PATRIOTS: Press M at the start. Patriots then fire only at missiles. They don't come back. |
| 4 | `guard_the_base` | Lt. Ortiz | GUARD: Box 3 drones, G. They park over Dubai and shoot down the shaheeds. |
| 5 | `swarm_aa` | Lt. Vance (swarm), Gunny Pruitt (rebuild) | AA: Box the 3 nearest drones with a bomb ready, B on the red diamond. R rebuilds a lost drone (2 charges). |

The exact inputs the policy plays for each trick:

- **HuntSoldiers:** four groups of four drones, each patrolling a stretch of the
  north shore (x 15-85, 85-155, 155-225, 225-290, y 16-20): box, `P`, click one
  end, click the other. A visible soldier gets the nearest drone with a bomb
  ready: select it, `B`, click the soldier.
- **KillLaunchers:** a launcher in the open within 40 tiles gets the nearest
  drone with a bomb ready (`B`, click). Otherwise `O` and click where a fresh
  missile trail starts; otherwise sweep `O` along the shore.
- **Airstrikes:** `X`, click any launcher pad in sight (three charges, one back
  every minute, lands 4 seconds later).
- **LaunchWindow:** no `Enter` before one minute; `Enter` once no trail and no
  soldier has shown for 30 seconds; `Enter` at five minutes regardless.
- **PatriotsMissilesOnly:** `M` at the start.
- **GuardBase:** box three drones, `G`.
- **SwarmAa:** when an AA drone shows, box the three nearest drones with a bomb
  ready, `B`, click it.
- **RebuildDrones:** `R` whenever fewer than 18 drones fly and a charge is left.

Tests keep the words and the play in step: `cc_agent` checks that the hint file
teaches `LADDER` in order and that each tip names its tricks' keys;
`cc_core --test explore_scenes` checks that the base scene quotes every line.

## Not in the ladder

The compute dial, the "pulse exploit" and the zero-days have no effect on the
outcome in this build. They have no player controls and are listed in TDL.md.
