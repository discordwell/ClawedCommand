# Explore scenes: RON reference for writers

An explore scene is a mission the player walks instead of commands. They play
one hero, walk with WASD or a click, and use props and people with a click on
them (or **F** beside them). The pointer names what a click would use.
The Kell dream office and the lake are explore scenes, and so is "You Are a Cat"
(`you_are_a_cat`, `_2`, `_3`, `_coda`). So is the test fixture `test_explore_choice`.

You can add or change any line, prop, person or cutscene in RON. You do not
need to touch Rust.

## Files

| File | What it holds |
|---|---|
| `assets/campaign/<id>.ron` | The mission: map, hero spawn, objectives, briefing, the `dialogue` list, `next_mission`. |
| `assets/campaign/scenes/<id>.ron` | The explore scene for that mission. The matching file name makes the mission an explore scene. |

Start every scene file with `#![enable(implicit_some)]`. You can then write
`when: FlagSet("x")` instead of `when: Some(FlagSet("x"))`.

Mission files whose names start with `test_` or `demo_` do not show on the
world map. To open any mission directly, run:

```
cargo run -p cc_client -- --demo dream <mission id>
```

Check your work with `cargo test -p cc_core --test explore_scenes`. The test
fails with a readable list when:

- an id is wrong;
- a prop or person cannot be reached from the hero spawn;
- two props, two people, or a prop and a person are too close and have the
  same priority;
- a portrait or sprite file is missing.

## Scene

```ron
#![enable(implicit_some)]
(
    hero: KellFisher,              // must be in the mission's player_setup.heroes
    walk_speed: 3.5,               // tiles per second (default 3.5)
    camera_follow: true,           // default true
    camera_zoom: 0.9,              // smaller is closer (default 0.9)
    portrait: "portrait_kell_fisher",  // briefing card portrait
    clock: (start_hour: 8.0, start_day: 1, tint: true),  // optional
    hud: "SESSION {counter:work_sessions}/20  |  Day {day}  |  {time}",
    hud_lines: [
        (when: FlagSet("night"), text: "The lights are off."),
        // With a place it is what to do next: on the goal line, with the arrow.
        // The first one whose condition holds.
        (when: FlagSet("need_drink"), text: "Kell needs an energy drink.", at: (x: 31, y: 29)),
    ],
    speakers: {"Cmdr. Kell Fisher": "portrait_kell_fisher"},  // speaker -> portrait
    placeholder_portraits: ["portrait_claude_lake"],          // allowed to have no file yet
    interact_radius: 1,            // default F range in tiles
    seed: 1953,                    // for Chance rolls
    interactables: [...],
    npcs: [...],
    decor: [...],
    cutscenes: [...],
    rules: [...],
    places: [(name: "break room", pos: (x: 20, y: 12), aliases: ["kitchen"])],  // for voice
)
```

`places` names rooms and landmarks for voice ("go to the break room"); each `pos` must be
reachable from the hero spawn. People and props are places already. VOICE.md lists what the
player can say in a scene.

The HUD template accepts these placeholders:

- `{counter:NAME}` for a mission counter;
- `{pcounter:NAME}` for a persistent counter;
- `{day}` for the clock's day;
- `{time}` for the clock time as `HH:MM`.

## Interactables

```ron
(
    id: "photos",                       // unique in the scene
    pos: (x: 25, y: 11),
    prompt: "Look at the Photos",       // shown as "[F]  Look at the Photos"
    style: Muted,                       // Normal | Muted | Urgent | Disabled
    sprite: "sprites/dream/bulletin_board.png",   // or a marker:
    // marker: (color: (0.4, 0.6, 0.3), label: "[TRACK]"),
    sprite_scale: 0.5,
    radius: 1,                          // default: the scene's interact_radius
    priority: 0,                        // breaks ties between close props
    present: HourBetween(from: 8.0, to: 20.0),  // only there while this holds
    hidden: false,                      // true: hidden until a Show("photos")
    responses: [
        (when: TimesSeen(id: "photos", op: Ge, value: 1),
         effects: [Say("I feel like I should feel something here, but I don't.")]),
        (effects: [Say("My unit.")]),
    ],
)
```

Pressing F runs the **first response whose `when` holds**. A response with no
`when` always matches, so put it last as the default.

A response can also set its own `prompt` or `style` while it is the response
that would run. For example, the desk turns grey (`Disabled`) when Kell must
drink first. A response with no effects shows its prompt, and F does nothing.

F picks the nearest prop or person in range. On a tie, the higher `priority`
wins, then the one listed first. A ring marks the target. When two targets are
within the sum of their radii of each other, the validation test asks you to
move one or to give them different priorities. This covers people you can
talk to as well as props. A person who walks is checked at every place they
stop: home widened by the `Wander` radius, and each `Route` point. Two targets
whose `present` hours never meet are fine together, like day and night guards.
The office gives its people `priority: -1`, so a prop beside someone wins the
tie and the player steps closer to talk.

## NPCs

```ron
(
    id: "medic",
    name: "Doc Alvarez",                 // name label and dialogue speaker; "" = no label
    portrait: "portrait_medic",
    sprite: "sprites/heroes/rex_harmon_idle.png",  // or a coloured placeholder figure:
    color: (0.85, 0.85, 0.85),
    home: (x: 36, y: 15),
    movement: Wander(radius: 2, pause: 2.5),       // Idle | Wander(...) | Route(points: [...], looping: true)
    speed: 2.0,
    prompt: "Talk to Doc",               // default "Talk to <name>"
    present: Counter(name: "work_sessions", op: Ge, value: 3),
    talk: [
        (when: Counter(name: "work_sessions", op: Ge, value: 10),
         effects: [SayAs(who: "medic", text: "Your hands are shaking, Commander.")]),
        (effects: [SayAs(who: "medic", text: "Hydrate.")]),
    ],
)
```

`talk` works like `responses`. An NPC with no `talk` cannot be talked to.

- Wandering and route walking pause while a script runs, so nobody walks out
  of their own conversation.
- `MoveNpc` makes the target tile the NPC's new home.
- Every home and route point must be reachable from the hero spawn.

## Decor

Use decor for props that do nothing: a sprite or marker with an optional
`tint` and an optional `present`.

```ron
(pos: (x: 56, y: 30), sprite: "sprites/dream/desk_pc.png", scale: 0.35, tint: (0.6, 0.6, 0.6, 0.8)),
```

A marker with `sign: true` draws its label large on a plate of its colour, for
room signs:

```ron
(pos: (x: 26, y: 16), marker: (color: (0.18, 0.2, 0.24), label: "BREAK ROOM", sign: true)),
```

The dream base's furniture is drawn by `tools/draw_dream_props.py` (boxes and
cylinders projected to the game's view, used at `scale: 0.5`) and placed by
`tools/gen_dream_base.py`.

## Rules

Rules are checked every frame.

```ron
(id: "meet_claude", when: HeroAtPos(hero: KellFisher, position: (x: 10, y: 10), radius: 2),
 effects: [PlayCutscene("the_sword")]),
```

- `once: true` (the default) fires a rule once per mission.
- `once: false` fires it each time `when` turns from false to true.
- A rule with `when: Always` runs at scene start. Use it for an opening.

## Cutscenes

A cutscene is a named list of effects. It runs in order and waits on every
waiting effect. The player cannot walk or press F while any script runs.
Start one with `PlayCutscene("id")`.

```ron
(id: "passout", steps: [
    Say("Just one more..."),
    Fade(to: 1.0, seconds: 3.0),
    Wait(3.0),
    CompleteObjective("complete_work"),
    EndMission(result: Victory),
]),
```

## Conditions

These are the same conditions that mission `triggers` use.

| Condition | True when |
|---|---|
| `Always` | always |
| `Not(c)`, `All([..])`, `Any([..])` | logic |
| `FlagSet("x")` | mission flag set (cleared when a mission loads) |
| `PersistentFlag("x")` | campaign flag set (kept across missions) |
| `Counter(name: "x", op: Ge, value: 3)` | mission counter compare. `op`: `Eq Ne Lt Le Gt Ge`; unset is 0 |
| `PersistentCounter(name: "dream_strait.failures", op: Ge, value: 2)` | campaign counter compare |
| `TimesSeen(id: "photos", op: Ge, value: 1)` | times the player has used that prop or NPC, counting before this use |
| `HourBetween(from: 22.0, to: 6.0)` | clock hour in `[from, to)`; wraps past midnight |
| `HeroAtPos(hero: KellFisher, position: (x: 9, y: 10), radius: 2)` | hero within the square radius |
| `TriggerFired("id")` | a rule or mission trigger with that id has fired |
| `Chance(50)` | a 50% roll, the same on every replay |

These conditions are always false in explore scenes, and the validation test
flags them: `AtTick`, `EnemyKillCount`, `AllEnemiesDead`, `WaveEliminated`,
`HeroHpBelow`, `HazardLevel`, `Periodic`. `TimesSeen` and `HourBetween` only
work in explore scenes.

## Effects

| Effect | What it does | Waits? |
|---|---|---|
| `Say("text")` | a line over the hero's head for a few seconds | no |
| `SayAs(who: "npc_id", text: "...")` | a line over an NPC's head | no |
| `Dialogue([(speaker: "Lt. Rex Harmon", text: "..."), ...])` | the dialogue box. `portrait` and `voice_style` (`Normal`, `AiVoice`, `Whisper`, `Shout`) are optional; the portrait comes from `speakers` or the NPC with that name | until closed |
| `ShowDialogue([0, 1, 2])` | lines from the mission's `dialogue` list | until closed |
| `Choice(id: "boat", prompt: "...", options: [(id: "earned", label: "...", effects: [...]), ...])` | a choice. Keys 1-9, arrows and Enter, or a click. Picking sets the mission **and** persistent flag `boat.earned`, then runs that option's effects | until picked |
| `SetFlag` / `ClearFlag` / `SetPersistentFlag` / `ClearPersistentFlag` `("x")` | flags | no |
| `AddCounter("x", 1)` / `SetCounter("x", 0)` | mission counters | no |
| `AddPersistentCounter("x", 1)` / `SetPersistentCounter("x", 0)` | campaign counters | no |
| `AdvanceClock(4.0)` | move the clock forward by hours | no |
| `Busy(seconds: 2.5, label: "Working")` | a progress bar, the hero is busy | yes |
| `Wait(1.5)` | pause | yes |
| `PlayCutscene("id")` | run a cutscene inside this script | its steps wait |
| `Hide("id")` / `Show("id")` | hide or show a prop or NPC | no |
| `MoveNpc(npc: "rex", to: (x: 23, y: 13), wait: true)` | walk an NPC around walls and furniture | with `wait` |
| `MoveHero(to: (x: 5, y: 5), wait: true)` | walk the hero | with `wait` |
| `CameraFocus(Npc("claude"))` | point the camera at `Hero`, `Npc("id")`, `Interactable("id")` or `Pos((x: 1, y: 2))`. It stays there until the next `CameraFocus(Hero)` | no |
| `Fade(to: 1.0, seconds: 2.0)` | fade toward black (`to: 0.0` fades back in) | no; add a `Wait` |
| `Card(text: "ELEVEN DAYS LATER", seconds: 2.5)` | a full-screen title card. Add `image: "sprites/city/cards/perch.png"` to show a picture behind the text (a path under `assets/`; validation checks it exists), and `low: true` to put the words at its foot. A click or Space passes a card | yes |
| `CompleteObjective("id")` | complete a mission objective. When every primary objective is done, the mission is won | no |
| `EndMission(result: Victory, reason: "")` | end the mission now (`Victory` or `Failure`); the reason shows on a failure | stops scripts |
| `If(when: cond, then: [...], otherwise: [...])` | branch | branch decides |
| `SpawnWave("id")`, `ToggleMutator(...)` | the RTS effects, passed to the sim | no |

### The same effects in RTS missions

Mission `triggers` take the same effects. Flags, counters, `If` and
`EndMission` apply in the sim. Presentation effects play on the client in
order: `Say`, `Dialogue`, `Choice`, `Card`, `Fade`, `CameraFocus`, `Busy` and
`Wait`.

A `Choice` in an RTS trigger, for example, is how a mission asks the player
to pick a side. While the prompt is open it takes the keyboard and mouse: its
keys do not recall control groups and a click on an option does not reach
the map.

```ron
(id: "rex_asks", condition: AtTick(250), once: true, actions: [
    Choice(id: "act3", prompt: "Help Rex?", options: [
        (id: "help", label: "Help him.", effects: [SetPersistentFlag("helped_rex")]),
        (id: "refuse", label: "Walk away."),
    ]),
]),
```

These effects only work in explore scenes, and mission validation rejects them
in `triggers`: `Hide`, `Show`, `MoveNpc`, `MoveHero`, `SayAs`,
`PlayCutscene`, `AdvanceClock`.

## Briefings that change

A mission can show another briefing while a condition holds, read from campaign
flags and counters. The first variant that holds wins; an empty `text` skips the
briefing screen. The dream base and the Strait skip theirs once Kell has failed
the Strait:

```ron
briefing_variants: [
    (when: PersistentCounter(name: "dream_strait.failures", op: Ge, value: 1)),
],
```

## Operator text

Wherever the operator wrote a line, keep it exactly as written. Mark it with
a dated comment:

```ron
responses: [(effects: [Say("Waste of quarters.")])]), // human-requested text (2026-04-06)
```

`cargo test -p cc_core --test explore_scenes` checks that every operator line
from the office is still present, still has its marker, and is unchanged.

## Style

- Use short declarative lines. Show, don't tell.
- Keep a refusal line under about 25 words.
- Do not use em dashes in new text. The game font renders them as a box.
