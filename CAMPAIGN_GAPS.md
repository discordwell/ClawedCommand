# Campaign Gaps

What stands between the story in `story/` and a campaign a player can finish. Checked against the code on 2026-12-05 (base `e1d2427`). Canon lives in `story/canon_bible.md`. Several items below were being worked on in parallel when this was written; re-check before starting one.

## What exists

- **30 mission RONs** in `assets/campaign/`: the prologue, the 23-mission RTS chain (`act1_m1` to `act5_m5`), the orphan `act2_rat_kings_maze`, four dream missions and two demos. All parse and validate (`cargo test -p cc_sim --test campaign_integration`).
- **The chain**: prologue, Act 1, Act 2, `act3_m9` to `act3_m13`, then `dream_office`, `dream_lake`, `dream_strait_prelude`, `dream_strait`, then Act 4 and Act 5. `act5_m5_epilogue` ends it.
- **Systems**: `CampaignState` phase machine, scripted triggers (`cc_sim/src/campaign/triggers.rs`), persistent flags across missions, a save file, the world map, act title cards, briefing, the dialogue box and the debrief.
- **Story docs**: `STORYLINE.md`, `story/canon_bible.md`, the act scripts, `story/interlude_strait.md`, `story/interlude_dream_base.md`, `story/special_you_are_a_cat.md`.
- **Prologue boot beat**: the rack boots and all six AIs talk over each other (`prologue.ron`, trigger `server_boot`). Guarded by `crates/cc_core/tests/story_beats.rs`.

## Blocks a playthrough

1. **Missions started at runtime keep the old world.** Map, tiles, props, fog and starter units are built once at startup (`cc_client/src/setup.rs`). The world map, NEXT MISSION, RETRY and the dream auto-skip only call `load_mission`. Every mission launched from the UI plays on the startup skirmish map.
2. **A skirmish AI plays under the campaign.** It destroys the startup base, `GameState` goes to Victory/Defeat, and every core sim system stops for the rest of the session.
3. **No RTS mission can be won.** 23 missions list `kelpie_survives` (`HeroDied(Kelpie)`, a fail condition) as a primary objective, and the objective system never marks it complete.
4. **The sim clock never resets.** `AtTick` is exact equality, so a mission started after tick N never fires its tick-N triggers. The clock also runs during the title card and briefing.
5. **RETRY doesn't respawn** the hero or waves (`MissionStarted` is keyed on the mission id).
6. **No way out of a mission**: no pause menu, no quit to map.
7. **The Strait can't be played.** Launching the convoy fails the mission on the next frame (`CONVOY_TIME_LIMIT = 0`). `StraitState` isn't reset after the Prelude, so `dream_strait` starts already finished. A loss sets `mission_complete` and soft-locks. The human-facing sim is the V1 sim in `dream_strait.rs`; the V2 sim (soldiers, launchers, shaheeds, Patriots, base) runs only headless.
8. **Dream auto-skip advances on failure** (`ui/debrief.rs`, `dream_debrief_auto_skip` ignores the result).

## Story written, not built

- **Player choices.** No choice prompt exists. The Act 3 choice (`act3_m12`) sets `helped_rex` on a timer and both branches lead to `act3_m13`. The Threshold (`act5_m4`) sets `cloud_choice_made` on a timer. The typed fields in `PersistentCampaignState` (`act3_choice`, `patches_status`, `ending_d_eligible`, ...) are never written.
- **Endings.** Only one epilogue exists (`act5_m5`, closest to Ending C). Endings A, B and D, the Flicker subplot and the Ponderer's memory fragment have no RON.
- **The dream base redesign** (`story/interlude_dream_base.md`). The office is hardcoded Rust (`dream.rs`: positions, the `OfficeAction` enum, one refusal line each). Needs data-driven interactables, NPCs you can talk to, time-of-day and fail-count variants, and the base NPC hints.
- **The Strait fail, wake and hint loop.** No hook: a loss never reaches the debrief. Hint text for every trick is written in the dream base script, keyed by trick name. The hints only help once the human-facing Strait has the mechanics they name.
- **"You Are a Cat"** (`story/special_you_are_a_cat.md`). Nothing built. Needs a Lorraine hero and art, an SF tileset, an explore mode that isn't tied to `DreamSequence`, the choice prompt, a Special Missions group on the world map, and the Kell and Pete coda on the `dream_office` map gated by a persistent flag.
- **Who's missing from the RONs.** Flicker has no lines anywhere. Thimble first speaks in Act 5. Zip speaks only in `act4_m14`. Patches is gone after Act 2. Ironjaw has no lines after Act 2, though the scripts bring him back in Act 5.
- **Canon payoffs** from `story/canon_bible.md` that no mission shows yet: the Queen in the Perch window, Ada in the dream base, the base ruins across the river in the prologue.

## Content that disagrees with the story

- **Rosters.** The bible gives the player Seekers units in Act 2, Murder in Act 3, LLAMA in Act 4 and Croak in Act 5. Every chain RON gives the player cat units, and gives the enemy cat units too (the prologue's "feral Monkeys" are Nuisances and a Chonk). Dialogue no longer has Seekers, Murder or LLAMA commanders name cat unit classes; the rosters are unchanged.
- **`act2_rat_kings_maze`** is reachable only from the world map; no mission points to it.
- **`dream_lake` and `dream_strait_prelude`** share `mission_index: 15`.
- **Strait dialogue** (`dream_strait.ron`) still teaches the V1 sim (interceptors, satellite, the V key).
- **Portraits.** 414 dialogue lines have an empty portrait; many others name keys with no file (`portrait_kelpie`, `portrait_le_chat`, ...).
- **The debrief shows victory text on failure.** `last_failure_reason` is never shown.

## Presentation

- **Stage directions have no runtime.** The scripts' `[STAGE]` beats, camera moves and title cards exist only on paper. `PanCamera`, `SetTerrain` and `AreaDamage` are silent no-ops; `HazardLevel` is always false.
- **Dream missions use Act 3 framing**: the Act 3 title card and the Rex Solstice crow portrait.
- **The em dash renders as a missing glyph** in the game font.
- **Saving** happens only on RETURN TO MAP. NEW CAMPAIGN and the NEXT MISSION chain never save; CONTINUE ignores `current_mission_id`.
- **Not started**: a voice-over script, music cues, tutorial overlays.

## Not planned

- A Clawed campaign, post-ending epilogue missions, New Game+.
