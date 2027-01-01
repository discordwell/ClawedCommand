# Scenarios

A scenario plays the real game client the way a player does (keys, clicks, typed text, voice
transcripts), checks what happened, and saves screenshots. Use one to prove a feature works and
looks right.

## Run

```sh
scripts/run_scenario.sh scenarios/smoke_dream_office.ron [more.ron ...]
```

The script builds `cc_client` once, runs each file under `scripts/with_client_lock.sh` (one client
on the machine at a time), and prints one line per scenario:

```
PASS smoke_dream_office (12s) <repo>/target/scenario-out/smoke_dream_office/report.json
FAIL control_must_fail (exit 1, 1s) <repo>/target/scenario-out/control_must_fail/report.json
     FAIL control_must_fail at step 2: assertion is false (observed: mission=Some("demo_canyon"))
```

It exits 1 if any scenario failed. `CC_SCENARIO_FLAGS=--visible` shows the window (do not touch
the mouse over it). `CC_SCENARIO_NO_BUILD=1` reuses the existing binary. `CC_SCENARIO_DRAW=shots`
draws only the frames somebody looks at, which makes a run on a machine without a graphics card
many times faster.

Each output dir holds the PNGs, `report.json` (every step with status, frames, game and wall time,
observed values) and `client.log`. A failed step also writes `FAIL_<step>.png`. Read the PNGs you
cite: a black or wrong image is a failure.

The client alone: `cc_client --script <file.ron> [--out <dir>] [--visible]`. Exit codes: 0 pass,
1 step failed or scenario timeout, 2 bad command line or file, 3 watchdog (hung), 101 panic.
`HOME` points into the output dir, so campaign saves never touch your real save.

## Write

```ron
Scenario(
    args: ["--demo", "dream", "office"], // replaces the process args
    fixed_dt: Some(0.0166667),           // game seconds per frame (default 1/60); None = real time
    timeout_secs: 240,                   // wall clock for the whole run (default 300)
    steps: [
        WaitUntil(LoadingDone, 900),
        Click(UiText("BEGIN MISSION")),
        WaitUntil(Phase(InMission), 5),
        PressUntil(Space, Not(DialogueActive), 40),
        Click(Grid(40, 34)),
        WaitUntil(HeroNear(KellFisher, 40, 34, 1.5), 30),
        Shot("walked"),
    ],
)
```

Voice: `voice_files: ["crates/cc_voice/tests/fixtures/talk_to_rex_daniel.wav"]` plays WAVs (paths
from the repo root) into the voice pipeline in place of the microphone, starting
`voice_delay_secs` after voice is ready; use `fixed_dt: None`, since voice runs on wall time.
`Voice("text")` skips the audio and injects what Whisper would have written.

Steps: `WaitUntil(cond, game_secs)`, `Assert(cond)`, `Wait(game_secs)`, `WaitFrames(n)`,
`Key(KeyF)`, `HoldKey(ArrowUp, frames)`, `PressUntil(key, cond, max_presses)`, `TypeText("...")`,
`Click(target)`, `RightClick(target)`, `Voice("all attack")`, `Shot("name")`, `Log("...")`.
Keys are Bevy `KeyCode` names.

`WalkTo(x, y)` walks an explore scene's hero to a tile the way a player does: it clicks the
farthest tile of the shortest path that is well inside the window, waits for the hero to get
there or stop, and clicks again until the hero is within 1.5 tiles (180 game seconds at most).
Use it instead of `Click(Grid(..))` when the target is off screen (the camera follows the hero).
It clicks floor only: a click on the picture of a thing or a person would use it.

`FollowGoal(cond, game_secs)` plays an explore scene as somebody who only follows the arrow of the
goal line: it clicks what the arrow points at, and clicks the talk away, until the condition holds.

`StraitPolicy(level)` hands the Strait to the hint-ladder policy that knows the first `level`
hints (0 = the naive player, 5 = every hint; `docs/design/strait_hints.md`). It plays every
Strait attempt from then on with the player's own gestures, while later steps wait and check.

Targets: `Grid(x, y)` (tile center through the game camera), `UiText("...")` (the button whose
visible text contains it), `Screen(x, y)` (logical px in the 1280x720 window), `Hero(KellFisher)`,
`Thing("photo_wall")` (the picture of a thing or a person in an explore scene, by its id in the
scene file: the hero walks up to it and uses it),
`Minimap(x, y)` (click there to pan the camera to a tile). A target off screen fails the step.

Conditions: `LoadingDone`, `Phase(InMission)`, `MissionId("...")`, `Flag("...")`,
`PersistentFlag("...")`, `DialogueActive`, `DialogueContains("...")`, `TextVisible("...")`,
`HeroNear(hero, x, y, radius)`, `SimTick(n)`, `Counter(name: "work_sessions", op: Ge, value: 3)`,
`PersistentCounter(name: "dream_strait.failures", op: Eq, value: 1)`, `UnitsWith(player: 0, order: Holding, at_least: 3)`
(orders: `Moving`, `AttackMoving`, `Attacking`, `Holding`, `Idle`, `Any`), `Not(c)`, `All([..])`,
`Any([..])`.

Prefer what the player sees (`TextVisible`, a screenshot) over internal state. In dreams, left
click moves Kell.

## Add a condition

Add one arm to `Condition` and one to `Condition::eval` in
`crates/cc_client/src/automation/conditions.rs`, report the values you looked at in `observed`,
and add a unit test there.

## Files

- `smoke_*.ron`: fast checks that must pass. `control_must_fail.ron` must fail.
- `dream_base_tour.ron`: all 26 rooms of the dream base, a prop in each, a few people.
- `dream_first_pass.ron`: the dream played straight: rant, twenty sessions with the forced
  drinks and workouts, pass-out, lake, Prelude, the Strait's C2 briefing.
- `dream_by_the_arrow.ron`, `yaac_by_the_arrow.ron`: the dream and "You Are a Cat" played by
  somebody who only clicks what the arrow points at (`FollowGoal`).
- `dream_strait_loop.ron`: two Strait failures, two wakes, two hints, the C2 console back in.
- `dream_strait_win.ron`: a won Strait continues to the next campaign mission.
- `bug_*.ron`: a known bug; fails until it is fixed. The header says where.
- `yaac_*.ron`: "You Are a Cat": pass 1 (flat to the mug), pass 2 (a vet, the fragments), both
  pier branches end to end through the coda, and a tour of the city.
