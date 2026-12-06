# The Strait: trick ladder and hints

When Kell fails the Strait, he wakes, and someone gives him one more trick. This
page lists those tricks in the order to give them, most decisive first, with the
exact input and three hint lines for each. The win rates come from headless
policies that play the same sim the client runs.

## How to reproduce

```sh
cargo build -p cc_harness --bin strait_ladder
./target/debug/strait_ladder 30            # 30 seeds per level
./target/debug/strait_ladder 30 patriot_range=120.0   # try a tuning change
```

`cc_agent::strait_policy::HumanPolicy` plays like a person: it sees only what the
player sees (ground units need drone or satellite vision; missiles and flying
shaheeds are radar tracks), decides every 1.5 seconds, and makes at most two
gestures per decision (a box-select plus a click, or one key). Its drone orders
come from `cc_core::strait::group_*`, the same functions the client's mouse and
keys call, so each input below is exactly what the policy plays. Level 0 is the
naive player: launch the convoy at once and send the whole fleet to escort the
lane. Each level adds the next trick. The client screenshot demo
(`CC_STRAIT_DEMO=win|lose`) runs the same policy in the real client.

## Results (default config, seeds 1 to 30)

| Level | Adds | Wins | Win rate | Losses | Tankers sunk by missiles / shore fire / shaheeds (all games) |
|---|---|---|---|---|---|
| 0 | naive | 0/30 | 0% | tankers 30 | 74 / 76 / 0 |
| 1 | Kill the launchers | 1/30 | 3% | tankers 29 | 52 / 97 / 0 |
| 2 | Hunt the soldiers | 16/30 | 53% | tankers 14 | 26 / 108 / 0 |
| 3 | Hold and guard | 22/30 | 73% | base 7, tankers 1 | 3 / 103 / 0 |
| 4 | Swarm the AA, rebuild | 29/30 | 97% | base 1 | 0 / 116 / 0 |

Each trick on its own (naive player plus that trick only): kill the launchers
1/30, hunt the soldiers 0/30, hold and guard 0/30, swarm the AA 0/30. The
launchers come first because nothing else wins without them; the soldiers come
second because, once the missiles stop, shore fire sinks the convoy.

So: a naive player loses every time. The first two tricks win half the games,
the first three about three in four, and all four nearly every game. Trick 3
moves the losses from sunk tankers to the base. Trick 4 removes most of those:
without it the AA shoot down about 7 of the 20 drones during the wait (with it,
the AA die and the fleet is back to about 19 by launch, counting rebuilds), and
the base falls in 7 games instead of 1.

Every win in this table ends at exactly 8 of 12: the policy never finds the
soldiers that dig in beside the lane outside its hunters' sight, and they sink
4 tankers. A player who pauses the convoy (`Enter` again) after a loss and
sweeps the lane can do better; the policy does not.

## What sinks a convoy

- **Missiles.** Five launchers hide on the north shore (y 4), roll out to fire
  (y 9), fire one missile at the nearest tanker, and relocate. They are visible
  for 7 seconds per cycle. Patriots at Dubai shoot down missiles within 90 tiles
  of the base, which reaches the lane from x 0 to about x 137 of 300: a bit
  under the western half.
- **Shore fire.** Fourteen soldiers walk south from the shore, dig in beside the lane
  (y 28), and hit any tanker within 2 tiles every 10 seconds. Tankers have 3 HP.
  A trickle of reinforcements adds more.
- **AA.** Three AA drones hunt the nearest drone. One locks on, and a drone
  without a ready flare dies about 6 seconds later. Three drones with flares
  ready inside its red circle overwhelm it.
- **The base.** While the convoy waits, every missile and shaheed goes for
  Dubai (12 HP). With Patriots on all targets, the shaheeds burn the 14 Patriots
  and the base falls in about two minutes.

The mission fails when 5 tankers are lost (8 of 12 can no longer arrive) or the
base falls. The failure reason names the causes, for example "5 tankers lost (3
to missiles, 2 to shore fire)". The hint loop can pick the hint from the cause.

## The ladder

### 1. Kill the launchers

Every missile trail starts at a launcher. The satellite sees launchers even while
they hide. Airstrikes hit everything on the ground in their radius, hidden
launchers included. Drones can bomb a launcher caught in the open.

Input: `O`, then click the coast where a trail starts (the satellite circle shows
the pad). `X`, then click the launcher (3 strikes, one more every minute, lands
4 seconds later). Or select drones, `B`, click a launcher in the open.

- Vague: "Those missiles come from somewhere, Kell."
- Clear: "Every trail points back at a launcher. Kill it before it fires again."
- Explicit: "When a missile goes up, press O and click where the trail starts. The satellite sees the pad even when it hides. Then press X and click the pad."

### 2. Hunt the soldiers

Soldiers walk down to the lane and dig in. They are slow and easy to bomb on the
way, but only drones near the shore see them.

Input: drag a box around four drones, `P`, click one end of a stretch of north
shore, then click the other end; repeat for three more groups. When a red cross appears, select a
drone nearby, `B`, click the cross.

- Vague: "Something on the shore is chewing up the hulls."
- Clear: "Infantry walk down to the lane and dig in. Catch them on the way, before the tankers sail past."
- Explicit: "Drag a box around four drones, press P, click one end of the north shore and then the other. When a red cross shows, select a drone, press B, and click the cross."

### 3. Hold and guard

The convoy can wait. Keep it at Dubai until the shore goes quiet, and protect the
station while you wait: Patriots on missiles only, three drones over the base to
shoot down shaheeds (any drone within 5 tiles kills one).

Input: do not press `Enter` yet. `M` sets Patriots to missiles only. Select three
drones, `G` parks them over Dubai. Press `Enter` when no trails have gone up and
no soldiers have shown for half a minute.

- Vague: "Nobody said the convoy sails the minute you sit down."
- Clear: "Keep the tankers in port until the shore goes quiet. Guard the station while you wait."
- Explicit: "Don't press Enter yet. Press M so the Patriots only fire at missiles. Select three drones and press G to park them over Dubai. Launch when no trails go up for half a minute."

### 4. Swarm the AA, rebuild

One AA drone locks the nearest drone and shoots it down about 6 seconds later. A
ready flare breaks the lock once. Three drones with flares ready inside its red circle
overwhelm it and can bomb it.

Input: select three drones, `B`, click the red diamond. `R` rebuilds a lost drone
at Dubai (2 charges).

- Vague: "Don't send one bird where three can go."
- Clear: "One AA kills one drone at a time. Three drones with flares ready are too many for it."
- Explicit: "Select three drones, press B, and click the red diamond. Press R to rebuild a drone you lost."

## Not in the ladder

The compute dial, the "pulse exploit" and the zero-days have no effect on the
outcome in this build. They have no player controls and are listed in TDL.md.
