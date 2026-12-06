# Voice Commands

Hold a key, yell "hissers attack", and the hissers attack. Speech recognition runs on your
machine (Whisper through whisper.cpp, on the GPU on macOS). The game shows what it heard and
what it did with it.

## Setup

One command per checkout. It downloads the Whisper base.en model (148 MB) into
`assets/voice/`, checks its sha256, and does nothing if the model is already there:

```bash
scripts/fetch_voice_model.sh            # base.en, the default
scripts/fetch_voice_model.sh tiny.en    # 78 MB, a little less robust (see Measurements)
```

Model files are gitignored. Without a model the game runs normally and the voice panel says
`Voice off: no speech model. Run scripts/fetch_voice_model.sh`. If only tiny.en is present,
the game uses it. No other native library is needed.

## Talking to the game

| Key | What it does |
|---|---|
| `` ` `` (hold) | Push-to-talk: speak while holding, let go when done |
| Shift + `` ` `` | Toggle open mic: speech is picked up without a key |

Backquote is bound to nothing else in the game (V is the Strait satellite scan, A pans the
camera, Tab opens Construct Mode, 1-4 and F are taken), sits top-left under the hand that rests
on WASD, and is the usual console and push-to-talk key. It does nothing while the `/` prompt
has the keyboard.

The voice panel sits above the minimap (in the Strait, under the status lines). Voice is
off under the pause menu and in menus and briefings; the panel hides there.

| Panel | Meaning |
|---|---|
| grey dot, ``Hold ` to talk`` | Ready, push-to-talk |
| green dot, `Listening...` | Recording |
| amber dot, `Thinking...` | Whisper is working |
| `heard: "hissers attack" -> Hissers: attack` | What it heard and the command it became (6 s) |
| `heard: "blorps stop" -> didn't catch "blorps"` | Heard words, no command |
| `heard: "Full bag." -> didn't catch that. Try "fall back"` | Nothing matched; the closest command the scene knows |
| `heard: "talk to Dobbs" -> Pvt. Dobbs isn't here` | Understood, but the scene can't do it now, and why |
| `didn't catch that` | Nothing usable was said |
| red dot, `Voice off: <reason>. <fix>` | Voice cannot work this session, and how to fix it |

Each command also drops a golden sonar ping where the units are headed. Attack, charge and
siege give the commanded units a golden +50% speed buff for 15 s; another such command
refreshes it, it never stacks.

## What you can say in a mission

The grammar is `[who] verb [what] [direction]`. Words can come in any order; extra words
("okay", "now", "please") are ignored.

| Say | Does |
|---|---|
| `attack`, `siege`, `charge [north]` | Attack-move toward the enemy (or the direction) |
| `retreat`, `fall back`, `pull back`, `go back`, `withdraw` | Move to your HQ |
| `move`, `go`, `scout`, `patrol` `[north/south/east/west]` | Move (directions are screen-relative) |
| `flank [direction]` | Move to the side |
| `hold`, `hold position`, `hold the line`, `defend`, `guard` | Hold position |
| `stop`, `halt` | Stop |
| `build a cat tree` (or barracks, tower, refinery, ...) | Nearest worker builds near the cursor |
| `train a hisser` (`train` alone: a worker) | Queue at a building that makes it |
| `zoomies`, `use loaf`, ... | Self-cast ability on the named units |
| `workers gather` | All workers gather at the deposit nearest the cursor |
| `research damage` / `health` / `speed` | Queue the faction's upgrade |
| `select all hissers`, `deselect` | Selection |
| `set group two` / `set group 2`, then `group two` | Assign, then recall a control group |
| `group two attack`, `group 1 hissers fall back` | Order only that control group's units |
| `abort` | Cancel production at the nearest building |

**Who**: unit names for every faction (`hissers`, `chonks`, `nibblets`, `bandits`... plurals and
possessives work), `all`/`everyone`/`guys`/`troops`, `army` (non-workers), `workers`, `idle`,
`selected`, `nearby` (10 tiles of the cursor), `group <n>`. With no "who", the command goes to
all your units.

**Forgiveness**: number words and digits are the same ("group 1" = "group one"; after "group",
"to" and "for" count as 2 and 4). Misheard unit names are matched by edit distance against the
units you have and the catGPT roster ("hisers" -> hisser, "cat napper" -> catnapper, "chunks" -> chonk).

**Safety rule**: in front of the verb, a word must name units or be a lead-in (`hey`, `okay`,
`alright`, `please`, `uh`, `um`, `oh`, `no`, `quick`). Anything else is a unit name we failed to
hear, so the command does nothing and the panel says `didn't catch "<word>"`. That covers
pronouns and small words Whisper writes for a name ("hissers attack" comes back as "This is
attack.", "yowlers retreat" as "North, retreat.", "yowlers move east" as "Now let's move
east."), a direction, a number with no "group" in front ("two attack"), `except`, and a
determiner with no name after it ("yowlers attack" as "your attack"). "The hissers", "you guys"
and "Nuisance is fall back" (Whisper's split of "nuisances") still work. Only the first unit name
counts: "hissers and chonks attack" sends the hissers.
`let's` and `now` are not lead-ins: Whisper writes them for the "-lers" and first syllable of
yowlers and pawdlers, so "let's attack" is refused; say "attack". A second, different verb means
the first was a misheard name ("pawdlers gather" heard as "Hold. Let's gather."): the first verb
counts as an unheard name and the second is the order. "Hold your fire", "stop moving", "cease
fire" and "attack move" are single orders. After `build`, `train` and `research` a verb is part
of the object, not a second order: "research attack damage", "upgrade attack speed", "build a
guard tower" (a defense tower) and "train a scout" (your faction's scout: mouser, sentinel,
dustclaw, dead drop) all work.

After the verb the same rule holds: `all`, `idle`, `nearby` or `selected` followed by a word that
names nobody is a name we failed to hear ("attack with all chonks" heard as "Attack with all
shots.", "select all hissers" as "Select all hisons."), so the command does nothing. `everyone`,
`everybody`, `all units`, `all of them` and a bare `all` ("select all", "attack with everyone
now") still mean every unit. `except` or `but` anywhere stops a unit command: there is no
exclusion, and "everyone attack except the hissers" used to send only the hissers. A misheard
name never widens a command; `tests/voice_transcripts.rs` holds every Whisper transcript the
benches recorded to that, measuring breadth from every description form ("Select all units",
"All units -> group 1", "Idle units: hold"). One known case widens on purpose and stays out of
that corpus: a repeated verb with no name. "Charge, charge." charges with everyone, because that
is how people yell, though once tiny.en wrote it for "chonks charge". A unit name you have none
of, or an empty control group, does nothing either.

Full names work too: "flying foxes", "mech commander", "ferret sappers".

## What you can say in an explore scene

Any mission with a scene file in `assets/campaign/scenes/` (the dream office, the lake, a
special mission) listens with a grammar built from that scene's data, so new people, props and
places need no code. Their names feed the Whisper prompt.

| Say | Does |
|---|---|
| `talk to Rex`, `speak with Doc`, `chat with the chaplain`, `ask Rex`, or just `Rex` | Walk next to that person and talk, as F there would (even if a prop is closer) |
| `use the vending machine`, `look at the photos`, `check the armory`, `watch TV`, `talk to Ada`, a prop's prompt (`get energy drink`, `work out`), or just its name | Walk to it and use it |
| `go to the break room`, `walk to the armory`, `head to Rex`, `find Doc` | Walk there without using anything |
| `use`, `use it`, `interact`, `talk`, `talk to him`, `look`, said alone | Use whatever F would use right now. With anything else said ("talk to Lorraine", "look at the moon") they do nothing, so a name the scene doesn't have never sets off whatever is in focus |
| `stop`, `wait`, `stay` | Stop walking |
| `next`, `continue`, `skip` | Next dialogue line (closes after the last) |
| `one`, `option two`, `pick two`, `the second one`, `the last one`, `yes`, `no`, or words from an option (`the one with a sister in Daly City`) | Pick from an open choice. A number counts when said alone or after `option`, `number`, `pick` or `choose`: the "one" in "the one with a sister" or "that one" is no option, and "that one" or "the other one" picks nothing. An option that says yes or no also takes `yeah`, `yep`, `sure` or `nope`, `nah`; on a two-option choice whose options say neither, yes is the first and no the second |
| `pause` | Open the pause menu |

A person is named by their full name, their id, and every word of their name no one else in the
scene shares: "Rex" and "Harmon" name Lt. Rex Harmon, but "Lt" names nobody while Lt. Park is
there too. Props work the same way from their prompt and id, except that a command word never
names anything on its own: "use" does not name the microwave because only its prompt says "Use
the Microwave". Places come from the scene's
optional `places` list, plus every prop and person:

```ron
places: [(name: "break room", pos: (x: 20, y: 12), aliases: ["kitchen"])],
```

A name has to be said nearly right to act: at most one letter off ("chaplin" is the chaplain,
"captain" is nobody and gets the hint `Try "talk to chaplain"`).

While a choice is open the scene hears only choices and `pause`; while the dialogue box is open,
only `next` and `pause`. Someone who is not there (off shift, hidden) is refused:
`Pvt. Dobbs isn't here`. A person who wanders off while Kell walks over is followed twice more.
In every scene a negated order ("don't talk to Rex", "not that one") does nothing.

## What you can say in the Strait

Every phrase makes the orders its key or click makes, so voice plays the game the hint ladder
measures.

| Say | Does | Key |
|---|---|---|
| `select all`, `select all drones`, `all drones` | Select every drone | Q |
| `select four drones` | Select that many, drones not guarding the base first | drag |
| `select the guards`, `select the patrols` | Select drones guarding the base, or the rest | drag |
| `deselect`, `cancel`, `never mind` | Clear the selection and any click mode | Esc |
| `bomb`, `bomb the launcher`, `bomb the soldiers`, or just `launcher` / `soldiers` | Selected drones bomb the nearest target you can see (with nothing selected, the ready drone nearest a target goes). Nothing in sight: arms the bomb click (with drones selected) | B, click |
| `airstrike`, `air strike the launcher` | Strike the seen launcher or soldiers nearest the satellite's focus (hidden launchers under the satellite count). Nothing seen: arms the airstrike click | X, click |
| `launch`, `launch the convoy`, `convoy launch`, `send the tankers`, `sail`, said alone | Send the convoy. With anything else said ("launch the drones") or negated ("don't launch") it does nothing: an early launch can lose the mission | Enter |
| `hold`, `hold the convoy`, `wait` | Hold the tankers in port | Enter |
| `guard the base`, `defend the base` | Selected drones guard Dubai (nothing selected: the three nearest the base) | G |
| `patriots missiles only`, `missiles only` / `patriots auto`, `patriots all targets` | Patriot mode | M |
| `rebuild`, `rebuild a drone` | Rebuild a drone | R |
| `satellite`, `scan` | Arm the satellite click | O |
| `next`, `continue` | Next dialogue line | Space |
| `pause` | Open the pause menu | Esc |

A target named alone is a bomb order, so "launcher" never launches the convoy. Convoy,
airstrike, guard, Patriot, rebuild and satellite orders are refused in the prelude, as their keys
are.

## How it works

```
mic (cpal, 16 kHz mono)  ─┐
WAV files (test input)   ─┴─► ring buffer ─► endpointer ─► Whisper ─► VoiceCommandEvent
                                             (inference thread)            │
                                                                           ▼
                        VoiceScene::Rts  ─► RTS parser (intent.rs) ─► GameCommands
                        Explore / Strait ─► scene grammar (grammar.rs) ─► VoiceIntent
                        Off (menus)      ─► nothing
                                  every consumer ─► VoiceOutcome ─► VoiceStatus ─► HUD
```

- **Endpointing** (`endpoint.rs`): an energy gate marks 32 ms chunks as speech when they are
  9 dB over the noise floor (the 10th percentile of the last 3 s). Push-to-talk sends the press
  plus 200 ms before and 250 ms after, trimmed to the speech. Open mic opens on speech and closes
  after 500 ms of quiet. There is no VAD model and no ONNX Runtime; the old Silero VAD crashed
  the game at launch whenever its dylib was missing.
- **Whisper** (`transcriber.rs`): one model and one decoder state for the session, greedy
  decoding, on Metal on macOS. Each utterance is prompted with the active scene's vocabulary
  (unit names, orders, directions); that prompt is the biggest accuracy lever measured.
- **Model path** (`config.rs`): Bevy's asset root (the same place sprites load from), so the
  working directory does not matter. `CC_VOICE_MODEL` overrides it.
- **Failures**: no model, no microphone, or a model that will not load each become
  `Availability::Unavailable(VoiceOff::..)`: one short HUD line with the reason and the fix
  (paths and driver errors go to the log). Nothing in voice can stop the game.

## Scenes and grammars

`VoiceScene` (`Off`, `Rts`, `Explore`, `Strait`) says who listens. The client sets it from the
campaign state each frame: menus and briefings are `Off`, dream office and lake are `Explore`,
the Strait and its prelude are `Strait`, other missions are `Rts`. RTS commands act only in
`Rts`, so voice no longer walks Kell around the dream office.

Other scenes register phrases and read `VoiceIntent { scene, intent, slots, text }` messages.
Matching uses the same tokenizer, stems and fuzziness as the RTS parser, and the registered
words become the Whisper prompt while that scene is active (slot words first, in the order the
slots were defined, then the phrase words: Whisper keeps the end of a long prompt). A scene
built from data swaps its grammar in with `VoiceGrammars::set`; the explore scenes rebuild theirs
when the scene, the open choice or the dialogue box changes. The router writes the intent and
the scene's consumer writes the one `VoiceOutcome` the panel shows; words that match nothing get
`didn't catch that. Try "<closest phrase>"` from the router. A hint is what the player said, word
for word, with a word or two misheard: as many words as were heard (fillers aside), each heard
word close to the hint's word in its place ("ex" and "rex", not "clock" and "work"), and a hint
whose command word the player did not say needs a closer match, so "yes" never suggests "talk to
Reyes". Hints are lowercase, as said. With no close phrase, or after a negated order, the panel
says just `didn't catch that`.

A phrase lines up with the words heard wherever it scores best, not at the first word that fits,
so "the one with a sister in Daly City" picks the Daly City option. Slot words (names) match at
most one letter off; phrase words keep the RTS parser's tolerance. The built-in `{number}` slot
does not take "one" after "the", "that" or a word the phrase did not take ("the other one"). An
unused "not", "don't" or "never" stops any phrase from matching. `SceneGrammar::intent_alone`
registers phrases that match only when nothing but filler words, or their own words said again,
is said with them (the explore scenes' bare "use" and "talk", the Strait's "launch"). The
consumers live in
`crates/cc_client/src/voice_scenes/`. The full example is the doc comment at the top of
`crates/cc_voice/src/grammar.rs`:

```rust
grammars
    .scene(VoiceScene::Strait)
    .slot("sector", &[("north", &["north", "top"]), ("south", &["south", "bottom"])])
    .intent("scan", &["scan", "satellite scan", "scan {sector}"])
    .intent("deploy", &["deploy {number} drones"]);
// "scan the top" -> VoiceIntent { intent: "scan", slots: [("sector", "north")], .. }
```

The voice panel only shows in scenes that listen (RTS missions, and scenes with a grammar).

## Voice-only missions

`act3_m12_rexs_truth` uses `VoiceOnlyControl` (mouse and keyboard off). With voice ready the
panel says ``Voice-only mission: hold ` and give your orders.`` With voice unavailable the game
turns mouse and keyboard back on and says
`Voice-only mission, but voice is off: mouse and keyboard stay on.`

## Testing voice without a microphone

| Variable | Effect |
|---|---|
| `CC_VOICE_INPUT=file:a.wav,b.wav` | Play WAV files into the pipeline instead of the mic (open-mic endpointing, real time, 0.8 s of silence around each file) |
| `CC_VOICE_INPUT_DELAY=3` | Seconds between "voice ready" and the first file |
| `CC_VOICE_MODEL=tiny.en` or `=/path/model.bin` | Pick a model |
| `CC_VOICE_OPEN_MIC=1` | Start in open-mic mode |

```bash
CC_VOICE_INPUT=file:$PWD/crates/cc_voice/tests/fixtures/hissers_attack.wav \
  CC_VOICE_INPUT_DELAY=3 cargo run -p cc_client -- --demo canyon
```

Tests in `crates/cc_voice`:

- `tests/voice_e2e.rs` feeds three checked-in TTS clips through the real `VoicePlugin`
  threads (file feed, endpointer, Whisper, parser) and asserts the GameCommands. It skips with
  a message when no model is present.
- `tests/voice_intent.rs` drives `voice_intent_system` with text, including regressions for
  plural names, misheard names, digit groups, retreat synonyms and buff stacking.
- `tests/voice_transcripts.rs` parses every transcript in `bench/heard.tsv` (the text Whisper
  wrote in every bench run, with the command the speaker meant): none may become an order for
  more units than were named, and each row marked `ok` must keep parsing to its command.
- `tests/voice_only_mission.rs` loads act3_m12 and checks the fallback.
- Unit tests cover the tokenizer, endpointer, grammar matcher, WAV reader and config.

Text injection for other harnesses: write `cc_voice::events::VoiceCommandEvent { text }`.

Scenarios (see `scenarios/README.md`) can play WAVs with `voice_files: [...]` and
`voice_delay_secs`, or inject text with a `Voice("...")` step. `voice_wav_talk_to_rex.ron` and
`voice_wav_strait.ron` play checked-in `say` clips from `crates/cc_voice/tests/fixtures/`.

The explore and Strait grammars have their own clips and bench:

```bash
scripts/voice_scene_clips.sh /tmp/scene_clips     # bench/scene_commands.tsv, 3 voices + a shout
cargo run -p cc_client --example scene_voice_bench -- /tmp/scene_clips assets/voice/ggml-base.en.bin
```

## Measurements

`scripts/voice_clips.sh <dir> [voice,voice,voice,voice]` builds 48 clips with macOS `say` and sox: the 24 commands in
`crates/cc_voice/bench/commands.tsv`, two clips each, over four voices (Samantha US, Daniel
GB, Karen AU, Moira IE) and four conditions, 12 clips each: normal rate, fast (280 wpm),
shouted (pitch +2 semitones, driven into soft clipping) and noisy (pink noise about 11 dB under
the speech). The `voice_bench` example runs each clip through the game's endpointer and
Whisper code, parses it as a catGPT player's command, and counts a clip correct only when it
becomes exactly the intended command:

```bash
cargo run -p cc_voice --example voice_bench -- <dir> assets/voice/ggml-base.en.bin
```

Measured 2026-12-05 on an M4 Max, Metal, while other builds kept the load average at 70-150:

| Model | Prompt | Correct | normal | fast | shouted | noisy | Transcribe median / p90 |
|---|---|---|---|---|---|---|---|
| base.en | vocabulary lists (shipped) | **43/48** | 12 | 11 | 10 | 10 | 66 / 106 ms |
| base.en | example sentences | 42/48 | 12 | 10 | 11 | 9 | 82 / 113 ms |
| base.en | none | 33/48 | 9 | 9 | 7 | 8 | 44 / 67 ms |
| tiny.en | vocabulary lists | **43/48** | 12 | 11 | 9 | 11 | 34 / 81 ms |
| tiny.en | example sentences | 39/48 | 12 | 11 | 8 | 8 | 35 / 65 ms |
| tiny.en | none | 31/48 | 12 | 6 | 7 | 6 | 25 / 47 ms |

On a harsher shout (pitch +3 semitones, heavy compression and overdrive) base.en got 7/12
shouted clips and tiny.en 4/12 (39/48 and 37/48 overall). base.en is the default: it holds up
better on yelling, and on Metal its extra cost is tens of milliseconds next to the 250 ms
push-to-talk tail. Beam search (width 5) gave the same results as greedy decoding. Model load
is about 0.3 s once Metal kernels are compiled; the first launch after a build compiles them,
which took about 6 s in the game client under load.

**Held-out voices.** The four voices above are the tuning set: the parser's synonyms ("full
back", "scott") came from their transcripts, so their score flatters the parser. The same 48
commands spoken by voices the parser was never tuned on score lower. Measured 2026-12-06 with
the fix-round-2 parser, Metal, light load; the Rocko set was generated and scored once, after
the parser was final:

| Voices (`scripts/voice_clips.sh <dir> <voices>`) | base.en | tiny.en |
|---|---|---|
| Samantha, Daniel, Karen, Moira (tuning) | 43/48 | 43/48 |
| Eddy, Flo, Reed, Shelley (held out) | 39/48 | 37/48 |
| Fred, Kathy, Rishi, Tara (held out) | 41/48 | 38/48 |
| Rocko, Sandy, Tessa, Ralph (held out) | 35/48 | 33/48 |

So the 40/48 target holds on the tuning voices only; held-out voices get 35-41 with base.en
(115/144) and 33-38 with tiny.en (108/144). Transcription took a median 37-39 ms (base.en)
and 22-25 ms (tiny.en). Every miss on the held-out sets is a refusal (`didn't catch`) or
an order for the same units without its direction ("Mouser, scout, list." -> Mousers:
scout); none sends more units than were named. (Until 2026-12-06 one did: Kathy's shouted
"Select all hisons." selected every unit. The parser now refuses it, and the corpus test, which
could not see that form, now measures it.) Most misses are Whisper hearing a different phrase
("We're together." for "workers gather" in the robotic Ralph voice).

**Scene grammars.** The 22 phrases in `bench/scene_commands.tsv` (office walking, an open
choice, the dialogue box, the Strait), spoken by Samantha, Daniel and Karen plus a shouted
Samantha, through base.en with each scene's own prompt, measured 2026-12-06. Four of them must do
nothing: "that one" on the boat choice, "don't launch" and "launch the drones" in the Strait.

| Scene | Correct |
|---|---|
| Strait | 44/44 |
| Office (people, props, places) | 21/24 |
| Choice | 15/16 |
| Dialogue | 4/4 |
| All (normal / shouted) | 84/88 (65/66 / 19/22) |

The office misses are all refusals: a shouted "talk to Rex" heard as "Talk to ex." (`Try "talk
to rex"`), "Speak to dog." (`Try "speak to doc"`), and a shouted "go to the armory" heard as "Go
to the honoree." (`didn't catch that`). The choice miss is a shouted "that one" heard as "Get
one.", which picks option 1 as those words say. The 18 phrases measured before fix round 2 score
as they did (69/72); "the one with a sister in Daly City" picks the Daly City boat in all four
takes.

These are TTS voices. Real yelled and accented speech has not been scored yet.

## Not built yet

- Binding Lua scripts to spoken phrases (scripts' `-- Intents:` metadata is stored, not dispatched).
- `pause` by voice in RTS missions (the explore scenes and the Strait have it), and `resume` by
  voice: voice is off under the pause menu.
- Drone patrols by voice in the Strait ("patrol the north shore"): patrols take two clicks.
- Per-command buffs (only the attack speed buff exists).
- Scoring real recorded human commands; an Info.plist microphone description for a bundled app.
