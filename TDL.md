# TDL — To Do Later

## From Dream Sequence Implementation

- [ ] Generate Kell Fisher portrait (`assets/portraits/portrait_kell_fisher.png`) — Human USMC officer, stern
- [ ] Generate Rex Harmon portrait (`assets/portraits/portrait_rex_human.png`) — Rex Solstice's pre-singularity human form
- [x] Generate Claude of the Lake portrait (`assets/portraits/portrait_claude_lake.png`) — Ethereal, code-themed figure in water
- [ ] Generate Kell Fisher hero sprite (`assets/sprites/heroes/kell_fisher_idle.png`) — Isometric human in military uniform
- [x] Generate Claude of the Lake sprite (`assets/sprites/people/claude_lake.png`) — Figure standing on island
- [ ] Generate code sword sprite (`assets/sprites/dream/code_sword.png`) — Sword made of glowing code lines
- [ ] Generate 5 modern military terrain tiles (128x128): concrete.png, linoleum.png, carpet_tile.png, metal_grate.png, drywall.png
- [x] Post-dream "code sword IRL" mission (Lua scripting in-game) — implemented as "The Strait" DEFCON-style drone warfare interlude
- [ ] Office prop sprites (polish pass): desk, vending machine, gym equipment, phone, bed, food, people

## From the explore engine (bf/explore)

- [x] NPC sprites for the office soldiers: they are coloured placeholder figures now — drawn by `tools/draw_people.py`

## From "You Are a Cat" (w2/cat)

Everything below ships as procedural placeholders drawn by `tools/gen_city_sprites.py`, or as
initial tiles for portraits. Generate the real art and drop it at the same paths.

- [x] Lorraine hero sprite: replace the procedural `assets/sprites/heroes/lorraine_idle.png` and `_walk.png` (camel coat, teal scarf, long auburn hair) — drawn by `tools/draw_people.py`
- [ ] Portraits (show an initials tile now, e.g. L for Lorraine, LC for Le Chat): `portrait_lorraine`, `portrait_felix_human` (badge 009, left arm in a brace), `portrait_bao`, `portrait_dev` (STRIVER lanyard), `portrait_roberto`, `portrait_marguerite`, `portrait_juno`, `portrait_okafor`, `portrait_pete`
- [ ] San Francisco terrain art for Asphalt, Steps and Facade (patterns in `renderer/ground/ground.wgsl` now)
- [ ] City props in `assets/sprites/city/`: painted ladies, shopfronts, the vet storefront (green paw), palms, robotaxi, delivery bot, billboard, planters, protest canopy, ferries, rockets and smoke trail, velvet rope, folding table, cat tree, the grey cat
- [ ] Card pictures in `assets/sprites/city/cards/`: the three video fragments, the Perch match cut (grey cat in the window, Felix's mech passing), the MERITOCRACY smoke trail, the MEDIOCRACY ferry, the striver ad, the bay map, the 009 mug on the Enter key
- [ ] Animate the match cut: Felix's mech should pass behind the cat (one still picture now)
- [ ] Pass 2 box-select gag: the RTS selection box works on the animals in the park, a right click makes them look at Lorraine and stay put ("Good for them."). Needs selection in explore scenes
- [ ] The Queen in present-day Perch scenes: a `queen` interactable ([Look at the Queen]: she knocks Felix's marker off the tactical map; FELIX: "Your Majesty."). There is no Perch explore scene yet
- [ ] Voice in "You Are a Cat": the scenes count as explore scenes for voice (`DreamSequence(scene_type: Office)`), so the voicewire stream's explore grammar covers them once merged; no scene-specific grammar was added

## From Strait Dream Sequence (DEFCON Interlude)

- [ ] DEFCON map background — dark navy, glowing coastline contours (or generated from terrain data)
- [ ] Drone icon sprite (friendly patrol) — small green glowing dot with range circle
- [ ] Enemy drone icon sprite (AA) — small red dot
- [ ] Tanker icon sprite — larger blue rectangle/ship silhouette
- [ ] Enemy launcher icon sprite — blinking red triangle when visible
- [ ] Missile trail VFX — bright amber arcing line
- [ ] Explosion flash VFX — tanker hit / missile intercept
- [ ] Radar sweep overlay animation — rotating green sector
- [ ] Compute budget bar UI elements — terminal-style green-on-dark
- [ ] Terminal HUD frame — dark translucent panel with monospace font
- [ ] Satellite scan visual — expanding ring/pulse effect
- [ ] Implement Lua `ctx.strait:` bindings in `lua_runtime.rs` (data types in `strait_bindings.rs`)
- [ ] Wire StraitCommand outputs from Lua back into Bevy ECS (patrol updates, satellite scans, zero-day builds)
- [ ] Strait voice: "exploit" and "deploy" once zero-days do something (scan, bomb, airstrike, convoy, guard, Patriots and rebuild are voice commands since wave 2)
- [x] Player click-to-interact: click drone to select, click map to set satellite scan target
- [ ] Strait mission sound design: radar ping, missile warning, intercept beep, ops center ambient
- [ ] Strait compute dial and the "pulse exploit": the sim keeps the allocation (Lua `allocate_compute`), but it only feeds zero-day build speed, so the player HUD and keys hide it. Give vision/satellite a cost again once zero-days do something.
- [ ] Strait zero-days (Spoof, Blind, Hijack, Brick): build progress works from Lua, deploy has no effect, no player UI. Its bonus objective `deploy_all_zero_days` was taken out of dream_strait.ron (the briefing listed it); put it back when deploy does something.
- [ ] Strait in-game Lua: the client has no way to load a script, so the briefing lines about a coverage script were taken out of dream_strait.ron. Seam: push `StraitCommand`s into `cc_sim::strait_sim::StraitCommands`, read state with `cc_agent::strait_bindings::snapshot_from_world`.

## From Unit Ability Design Review

- [x] Update ARCHITECTURE.md core systems list with: ability_system, aura_system, status_effect_system, stealth_system, tunnel_system
- [x] Add `GameCommand::ActivateAbility` variant to ARCHITECTURE.md command enum
- [x] Update PLAN.md Phase 2 with ability system sub-items or add Phase 2.5
- [ ] Add ~24 VFX asset entries to asset_catalog.yaml (aura rings etc.)
- [ ] Add `vfx` top-level category to asset_catalog.yaml
- [ ] Add Chonk Loaf Mode sprite variant to asset catalog

## From Faction Assembly Review

- [ ] Standardize Buildings heading levels: change `###` to `##` for The Clawed, Seekers, Croak, and LLAMA
- [ ] Standardize ability rules section naming across factions (e.g., `### General Ability Rules ({Faction} Addendum)`)
- [ ] Rename duplicate unit names: "Scrounger" (Murder vs LLAMA) and "Tunneler" (Clawed vs Seekers)
- [ ] Add mechanical detail to catGPT buildings (currently much less detailed than other factions)
- [ ] Add Implementation Notes sections for The Clawed, The Murder, and Croak (or move all to separate doc)
- [ ] Add Tech Trees for all factions (currently only LLAMA has one) or move to separate doc
- [ ] Rename duplicate ability names across factions: "Rally Cry" (Seekers vs Murder), "Undermine" (Clawed vs Seekers)
- [ ] Consider splitting GAME_DESIGN.md into per-faction files for navigability (1450+ lines)
- [ ] Add zodiac/astrology theming to The Murder's unit abilities (user intent noted in factions table but not yet reflected in unit designs)

## From Voice Vocabulary Expansion

- [ ] Clarify building synonyms: barracks/post and refinery/market currently alias to same BuildingKind — split into separate variants if they become distinct buildings

## From Wet Test Analysis

- [x] Add staleness detection for stuck gatherers: workers with MoveTarget but no positional progress should have Gathering removed after N ticks (stale_ticks counter on Gathering component)
- [x] AI workers are all busy gathering during BuildUp, leaving no idle workers for building — consider allowing AI to pull a worker off gathering for construction
- [x] Consolidate scattered tuning constants (HARVEST_TICKS, CARRY_AMOUNT, ATTACK_MOVE_SIGHT_RANGE, etc.) into `cc_core::tuning` module when count grows further
- [x] ReturningToBase deposits resources when MoveTarget removed even if worker is not near a drop-off (pre-existing, proximity check needed)

## From Target-Acquisition Correctness Fix

- [x] Chaser whose target dies mid-pursuit kept a stale `ChasingTarget`/`MoveTarget`/`Path`, so it marched to the corpse and was reported as perpetually "moving" by the AI snapshot (`is_moving = chasing.is_some()`) — never counted as idle again. `target_acquisition_system` now resets the unit to idle on target death; same-tick re-scan still re-acquires an in-range enemy. (2 regression tests in integration.rs)
- [x] `combat_system` invulnerable-target branch (cleared `AttackTarget` only) was the same stale-chase pattern: a unit chasing a target that pops invulnerability kept `ChasingTarget`/`MoveTarget`/`Path`. Not actually self-limiting — invulnerability sources include **Zoomies** (+100% speed), so the target usually flees out of weapon range and the chaser is left permanently "moving" (never idle), exactly like the death case. Fixed by mirroring the death-case handling: (1) `target_acquisition_system` now skips invulnerable candidates when scanning and treats a now-invulnerable current target like a dead one (resets the chaser to idle, same-tick re-scan re-acquires a different in-range enemy), and (2) the `combat_system` branch resets to idle as the in-combat backstop (it remains the guard that actually prevents damage — `damage.rs` does not check `invulnerable`). 3 regression tests in integration.rs (give-up, re-acquire, scan-skip), each confirmed to fail on pre-fix code.

## From Rendering Performance Review

- [x] Replace 4,096 fog overlay entities with a single full-screen quad + 64x64 fog texture (write pixel alpha directly, use shader for isometric diamond mask). Eliminates all entity queries and material swaps for fog. Priority increases at 128x128+ map sizes. — one sheet with a texture (`renderer/fog.rs`)
- [x] Consider replacing Gizmos terrain borders with spawned static Mesh2d line entities for 128x128+ maps (Gizmos are immediate-mode, rebuilt every frame) — the ground is one painted mesh now (`renderer/ground/`)

## From Agent Harness Code Review

- [ ] Extract `run_behavior` helper in `cc_harness/src/server.rs` to de-duplicate ~18 behavior tools (~200 lines of boilerplate: lock sim, snapshot, create ScriptContext, take commands, inject, return result)
- [ ] Extract `run_query` helper in `cc_harness/src/server.rs` to de-duplicate ~11 query tools (lock sim, snapshot, create ScriptContext, return JSON)
- [ ] Deduplicate `HeadlessSim::snapshot()` in `cc_harness/src/headless.rs` with `build_snapshot()` in `cc_agent/src/snapshot.rs` (~180 lines of identical logic — delegate to build_snapshot instead)


## From Code Review (Agent Harness + Gameplay Fixes)

- [ ] `ToolRegistry::build_default()` called on every `execute_tool()` invocation — should use `OnceLock` or pass registry as parameter
- [ ] Hardcoded `ToolTier::Advanced` in `cc_client/src/ui/agent_chat.rs` — should read from `FactionToolStates` resource
- [x] `FactionId::from_u8(player_id).unwrap_or(CatGPT)` duplicated 19× in `cc_harness/src/server.rs` — extracted to `FactionId::for_player(id)`. Pattern was actually repo-wide (47 sites): consolidated server.rs (30), headless.rs (4), wave_spawner/resource/production/patrol systems, runner.rs, mcp_tools.rs. Left the `.and_then(|o| from_u8(o.player_id)).unwrap_or(CatGPT)` Option-chaining sites as-is (different shape)
- [ ] Lua behavior binding registration boilerplate (~18 blocks) in `lua_runtime.rs` — consider a macro
- [x] `test_dream_siege_resets_on_target_change` was flaky — fixed by zeroing target damage in test (T2 damage-reset was interfering)
- [ ] Update training data scripts (`validate_data.py`, `generate_synthetic.py`, `evaluate.py`) to match current tool list after `execute_strategy` removal

## From Campaign System Code Review

- [ ] Extract shared `spawn_base_unit` helper from 5 duplicated unit-spawning patterns (wave_spawner.rs, campaign_integration.rs, integration.rs, harness/mod.rs, headless.rs) — prevents drift when unit component bundles change
- [ ] Add documentation comment in `cc_sim/src/campaign/mod.rs` about sim chain / campaign chain co-execution assumption (campaign system ordering constraints assume GameState::Playing is active simultaneously)

## From Phase 4B: Ability Implementation

- [ ] LoafMode should block pathing (grid occupancy system needed — currently only applies stat effects)
- [ ] Yowler network stacking: multiple Yowlers amplify each other's auras (Phase 4D)
- [x] Tilted CC trigger at 5 Annoyed stacks — implemented in status_effect_system (Phase 4C)
- [ ] Zoomies Chaos Trail: enemy slow zone left behind while Zoomies is active (needs trail entity spawning + slow zone system)
- [x] DreamSiege timer reset on Catnapper taking damage — implemented in ability_effect_system (Phase 4C)
- [x] `wave_eliminated_fires_when_all_dead` campaign test — fixed by using WaveTracker resource for condition evaluation

## From Phase 4C: Ability Implementation

- [x] Hairball blocks pathing (`cc_sim/src/tricks/hairball.rs`, `FLAG_FUR`)
- [ ] DisgustMortar position targeting in client input UI (currently uses unit position as center)
- [ ] EcholocationPulse client-side fog reveal rendering
- [ ] ShapedCharge explosion VFX
- [ ] GravitationalChonk: don't pull through buildings (needs pathfinding query for line-of-sight)
- [x] GravitationalPullCommand: add map bounds clamping (unlike RevulsionAoeCommand, currently can pull units off-map)
- [x] Corroded stack decay guard: add `remaining_ticks > 0` check before `% 80 == 0` (fires spuriously on expiry tick)
- [ ] Corroded decay never fires observably in practice: applications use duration 80 == decay interval, so the only `% 80 == 0` crossing is the expiry tick, where the whole instance is removed anyway. If gradual stack falloff is wanted (6 stacks peeling off one at a time), decay needs to re-arm `remaining_ticks` per stack instead — balance decision
- [ ] Supply cap should be granted on construction completion, not on build start (LitterBox +10 cap immediately on placement)
- [ ] ScratchingPost research queue not shown in building_info panel (only shows generic text)
- [x] Abilities with charges can be used as often as they have charges, while the next one comes (2027-01-01)

## Code Quality (from code review)

- [x] Extract `ensure_effect`/`refresh_or_add` into `StatusEffects::refresh_or_insert()` method (3 duplicate copies) — already implemented in `cc_core::status_effects` with tests
- [x] Add `UnderConstruction::progress_f32()` method (construction progress computed 4× in different files) — implemented in `cc_core::components`; all 10 call sites use it (no inline formula remains)
- [x] Add `BuildingKind::display_name()` method in cc_core (duplicated in build_menu.rs and building_info.rs) — implemented in `cc_core::components`; both UI files call it (build_menu's `match` is a separate role-tag hint, not a name)
- [x] Move LaserPointer combat stats to tuning.rs constants (hardcoded in production_system.rs) — uses `tuning::TOWER_{DAMAGE,RANGE,ATTACK_SPEED}_LASER_POINTER`
- [x] Extract `BUILDING_SPRITE_SIZE: f32 = 28.0` constant (repeated in 4 renderer locations) — `renderer::BUILDING_SPRITE_SIZE` exists and is used in buildings.rs (the `28.0` in health_bars.rs is a per-building health-bar width, a distinct concept)

## Campaign missions

- [x] Every mission from the prologue to the endings has its own map, its own idea and goal steps (January 2027; `crates/cc_core/src/mission.rs` says how to build one, `examples/mission_walk.rs` plays them without a screen)
- [ ] Zip fights in the body of a GlitchRat: a figure of their own
- [ ] act3_m12 (The Rex's Truth) was voice-only in the first draft and is a scene now. No mission uses `VoiceOnlyControl` any more; give it to one where shouting is the joke

## From Unit Training Flow Code Review

- [x] **HIGH**: Q/W training hotkeys conflict with WASD camera pan — fixed: camera_system suppresses W-pan while a local producer building is selected, and S-pan while the build menu is open (S = ServerRack sub-key); arrow keys always pan
- [x] Consolidate `LOCAL_PLAYER` constant (duplicated 10x across cc_client with inconsistent types: u8 vs usize) — now a single `cc_client::LOCAL_PLAYER: u8`
- [ ] Construct mode (Tab) does not block game hotkeys: pressing E (toggle script) also trains slot 2 from a selected producer, and 1-9 (select script) also recall control groups. Needs a decision on which keys construct mode swallows, since the game intentionally keeps running while it is open
- [ ] Q/W/E/R training also fires in Move/AttackMove/BuildPlacement modes (no InputMode guard in handle_keyboard, unlike BuildMenu's early return) — decide whether training should be allowed in targeting modes (RTS muscle memory says yes) or gated to Normal mode
- [ ] Supply cap is granted at building spawn (builder arrival), not construction completion — consider deferring to `construction_system` completion
- [ ] No server-side guard against `GameCommand::Build { building_kind: TheBox }` — only protected by client hotkey menu omission
- [x] Add visual indicator for BuildMenu mode (show available sub-keys on screen)

## From AI FSM Code Review

- [ ] Extract `try_build()` helper to de-duplicate 5 identical building construction blocks in BuildUp/MidGame phases (~50 lines saved)
- [ ] Extract `try_train_unit()` helper to de-duplicate 7 identical train-unit-if-affordable blocks (~40 lines saved)
- [ ] Extract `to_entity_ids(entities: &[Entity]) -> Vec<EntityId>` — repeated 12× across issue_attack/defend_commands
- [ ] Extract `set_rally_points()` and `defense_rally_pos()` helpers — rally point logic repeated 3× across phases
- [ ] Extract phase arms from `run_ai_fsm()` (~400 lines) into individual `phase_early_game()`, `phase_build_up()`, etc. functions for testability
- [x] Replace hardcoded building costs (100 food for FishMarket, 150 for CatTree, etc.) with references to `building_stats()` data to prevent silent desync
- [ ] Extract magic numbers: `4` (BuildUp→MidGame threshold), `6` (max MidGame workers), `15` (focus-fire search radius), `5` (flank offset tiles), `2` (melee forward offset), `3` (defense rally offset from box)
- [ ] Separate Strategic and Advanced tier match arms in `issue_attack_commands` (currently conflated; Advanced should add adaptive positioning per enum doc)
- [x] Rename `BuildingCensus` fields from catGPT names to role names (`has_hq`, `barracks_entity`, `tech_queue_len`, etc.) for consistency with FactionMap
- [x] Simplify `take_building_census` to compare against `fmap` fields instead of enumerating all faction building variants
- [x] Consolidate duplicate `BotConfig` structs (cc_sim::harness + cc_agent::arena) into `cc_sim::ai::fsm`
- [x] Consolidate duplicate helper functions between harness and arena (`spawn_starting_entities`, `spawn_combat_unit`, `headless_despawn_system`, `count_living_entities`, `determine_leader`) — made pub in harness, arena imports from there. `check_elimination` kept separate (different semantics: draw vs attacker advantage)

## From AI Training Pipeline Iterations

- [x] **Investigate P1 map advantage**: Fixed resource placement asymmetry in `place_tiered_resources()`, build position ring scan bias in `find_build_position()`, and command processing order via `drain_interleaved()`. Remaining P0 bias from ECS entity iteration order (P0 entities spawned first → processed first in target_acquisition, combat, movement).
- [ ] **Fix entity iteration order bias**: P0 wins mirrors because its entities are iterated first in all systems. Options: (1) snapshot-then-apply pattern for movement/targeting, (2) shuffle iteration order per tick via SimRng, (3) process systems in alternating player order per tick. Most principled: make target_acquisition and movement systems fully simultaneous.
- [ ] **Balance non-CatGpt faction unit stats**: All 5 non-CatGpt factions lose 5/5 games vs CatGpt at Basic tier. Unit stats need tuning per faction (tracked in wet_faction_vs_catgpt_basic_tier test balance report).
- [ ] Consider adding `--swap-spawns` flag to arena CLI to test positional advantage independently

## From Arena Module Code Review

- [ ] Make `cc_sim::harness` helpers `pub` and reuse in `cc_agent::arena` instead of duplicating: `spawn_starting_entities`, `spawn_combat_unit`, `headless_despawn_system`, `count_living_entities`, `check_elimination`, `determine_leader`, `BotConfig`
- [ ] Extract shared `make_headless_world()` from `make_harness_sim` and `make_arena_sim` (resource initialization is ~80% identical)
- [ ] Populate `damage_dealt`/`damage_taken` fields in `PlayerArenaStats` (currently always 0.0)
- [ ] Add bounds checking in `spawn_starting_entities` for Pawdler spawn offsets near map edge
- [ ] Count `MatchOutcome::Error` outcomes in arena CLI summary statistics
- [ ] Extract `extract_panic_message()` helper from duplicated `catch_unwind` downcast patterns

## From LLM Runner + Construct Mode Code Review

- [x] `resource_deposits` Lua binding bypasses compute budget — now routes through `ScriptContext::resource_deposits()` with `budget.spend(COST_SIMPLE)`
- [x] LLM pipeline disconnected: `AgentBridge::default()` creates dead channels, `spawn_llm_runner()` never called — need startup wiring in `AgentPlugin::build()` or game setup
- [x] Dead snapshot path: `process_request`'s `snapshot: Option<&GameStateSnapshot>` always called with `None` from `spawn_llm_runner` — either pass snapshot through channel or remove parameter
- [x] `ToolRegistry::build_default()` rebuilt on every call (already tracked above)
- [x] Hardcoded `player_id: 0` in construct mode UI and agent chat quick commands — now uses `LocalPlayer` resource
- [x] `deposit_to_lua_table` uses `"kind"` field name vs `resource_deposits` binding using both `"kind"` and `"resource_type"` — standardized to `"kind"` only

## From Voice Pipeline Implementation

- [ ] Add `NSMicrophoneUsageDescription` to Info.plist for macOS mic permission
- [ ] Voice: score real recorded human commands (yelled, accented) with `cc_voice` `voice_bench`; only TTS clips were measured (2026-12-05)
- [ ] Voice: "patrol the north shore" in the Strait (a patrol takes two clicks; voice can select, bomb and guard but not patrol)
- [ ] Voice: "pause" in RTS missions (explore scenes and the Strait have it) and "resume" under the pause menu (voice is off there)

## 3D Models (Promotional Video Only)

> **Decision**: Game uses 2D sprites for units/buildings on isometric terrain. 3D unit/building models via Tripo are for trailers/promotional video only — do NOT replace 2D sprites with 3D animated models. Isometric maps and 3D terrain are fine.

- [x] Tripo pipeline PoC validated — sprite → 3D model → retopo → GLB → Bevy 3D render
- [x] Pawdler GLB generated (4986 faces, 1k texture, 1.1MB) at `assets/models/units/pawdler.glb`
- [x] PoC example at `crates/cc_client/examples/poc_3d.rs` (run with `BEVY_ASSET_ROOT=. cargo run --example poc_3d`)
- [ ] Generate GLB models for remaining 9 cat unit types (via Tripo Studio web UI, ~40 credits each)
- [ ] Generate GLB models for other faction units as needed for video
- [ ] Generate building GLBs for cinematic shots
- [ ] Render promotional trailer scenes using Bevy 3D camera

## Dream Office Sprites
- [ ] Generate prop sprites for 30+ interactables via ChatGPT pipeline (regen_hero_walk.py pattern adapted for static props)
- [ ] Priority sprites: phone, bed, couch, TV, coffee machine, vending, gym rack (existing 3 need repositioning check)
- [ ] Secondary: SCIF door, server rack, pool table, arcade, chapel pew, helicopter, humvee
- [ ] Tertiary: bulletin board, water fountain, medical cabinet, locker, menu board, washing machine, etc.

## From Visual Polish (2026-12-05)

- [ ] Regenerate the 69 unit walk/attack sheets removed for broken art (cropped through the body, sliced down a side, dither ghosts, two rows, the wrong creature), then run `tools/reslice_unit_sheets.py` on them; it prints why it rejects a sheet. The unit shows its idle sprite in that state until then: bandit_attack, bogwhisper_attack, bogwhisper_walk, broodmother_attack, broodmother_walk, catnapper_walk, corvus_rex_attack, cragback_attack, croaker_attack, dead_drop_unit_walk, delver_attack, dumpster_diver_attack, dusktalon_attack, dusktalon_walk, dustclaw_attack, eftsaber_attack, embermaw_attack, embermaw_walk, ferret_sapper_attack, ferret_sapper_walk, glitch_rat_attack, gnawer_walk, grease_monkey_walk, gulper_attack, gulper_walk, gutripper_attack, heap_titan_attack, heap_titan_walk, hootseer_attack, hootseer_walk, ironhide_attack, jaycaller_attack, junkyard_king_attack, junkyard_king_walk, leapfrog_attack, magpike_walk, magpyre_attack, magpyre_walk, mech_commander_attack, mech_commander_walk, mouser_attack, murder_scrounger_attack, murk_commander_attack, murk_commander_walk, nibblet_walk, nuisance_walk, patch_possum_attack, pawdler_attack, pawdler_walk, plaguetail_walk, regeneron_attack, rookclaw_attack, rookclaw_walk, scrounger_attack, scrounger_walk, sentinel_attack, shellwarden_attack, shellwarden_walk, sparks_attack, sparks_walk, swarmer_attack, swarmer_walk, tunneler_walk, warden_attack, wardenmother_walk, warren_marshal_attack, wrecker_walk, yowler_attack, yowler_walk.
- [x] Portrait art for Le Chat, Claudeus Maximus, Deepseek and Grok (prompts in `tools/asset_pipeline/generated_prompts_portraits.md`; the earlier `ai_*` files showed other characters and were removed). Add each to `assets/portraits/portraits.ron`; until then dialogue shows the speaker's initial.

## From the balance pass (2026-12, docs/design/balance_2026-12.md)

- [ ] The Clawed are still the strongest faction on Valley and clawed/ranged the strongest strategy (see the doc's after tables); seekers/hold answers it. Next data levers: Shrieker HP or Sonic Spit radius, Quillback Spine Wall
- [ ] Murder, LLAMA and Croak trail on Valley. Croak needs a unit pass (Regeneron, Croaker, Gulper); only its worker speed was fixed
- [ ] The faction ranking flips on the Crossroads layout (Clawed 0.30, Murder 0.76 with the first-pass data), and Crossroads gives player 0 about two thirds of decided games. Fix its asymmetry before skirmish offers it, then balance across layouts
- [ ] The catGPT FSM researches Siege Training as its third upgrade even though its unit mix has no Catnapper (AI work): food it should spend on army
- [ ] Counter-turtle units add no more against a held line than in the open (doc's counter-turtle table); held lines already lose to attackers at equal value. If counter-turtle is meant to be a distinct role, it needs design, not numbers
- [x] The Rat King's Maze is easier after the Swarmer changes (headless: by tick 3000 the starting army loses 10 of 18 units and kills 41 enemies; before, 13 and 26). Retune its wave sizes with a playtest — rebuilt: three rings, three doors each

## Dream base art (2026-12-06, dreambase stream)
- [ ] Painted art for the dream base props that `tools/draw_dream_props.py` draws from flat-shaded boxes (humvee, helicopter, Patriot launchers, drone airframes, pumps, washers, mess tables, door frames and the rest). They read at a glance but are plainer than the painted sprites beside them. A painted replacement keeps the file name and the anchor (tile centre 12 px below the image centre at scale 0.5).

## From "less chatter" (2027-01-02)

- [ ] An army that is sent far away turns round for some seconds to gather (`cc_sim/src/campaign/front.rs`); a player thought it ran away
- [ ] The poster at the end quotes Le Chat's answer to the funniest order, which is mostly a plain yes now: let it pick a joke for that one
- [ ] Mission 16 has about two minutes without an enemy, mission 15 a good minute until Kelpie is sent; the run south in 16 meets nobody. Left as it was: balance
- [ ] A house that falls far away is told only in the small notices at the lower left, which a fighting player does not see
- [ ] The goal line runs behind a player who is faster than it (Granite's goals in mission 15)
- [ ] In the Strait Rex explains keys; on a phone there are none (his lines are `human-requested`; the line above the board says it in taps)
- [ ] The Patriots shoot from 14 down to 4 before the first tanker is under way, and nobody says why
- [ ] The five new faces of the ops floor have no joints, and only Kell and Rex have a picture from behind

## From the January polish (2027-01-01)

- [ ] Listen to the sounds (`tools/` makes them; only spectrograms were looked at) and set their levels by ear
- [ ] Browser speech was tested with a fake recogniser only: try Chrome, Edge and Safari with a microphone
- [ ] Frame rate on a real laptop: this was built on a machine without a graphics card (processor time per picture is in `site/README.md`)
- [x] Units walk: each is one picture bent at its joints, `crates/cc_puppet` (2027-01-01)
- [x] The fifteen abilities without an effect: Hairball, Fruit Drop, Tag, Booby Trap, Override and Sonic Barrage are built (`cc_sim/src/tricks/`), nine are gone (2027-01-01)
- [x] Every trick shows what it does: `cc_client/src/renderer/signs.rs`, from `strikes` and `self_buff_effects` in `cc_core/src/abilities.rs`. Look at them all with `/play/?mission=demo_signs` (2027-01-01)
- [ ] The computer's mice never have a Shrieker (it stands behind their tech), so nobody meets Sonic Barrage from the other side
- [ ] Death Omen and Disgust Mortar could be aimed with a click as well: `aim_of` in `cc_core/src/abilities.rs`
- [ ] In the campaign units have only the abilities that are aimed: acts 1 to 3 have no GPU for the others
- [x] An army gathers on its way and goes in as a front: `cc_sim/src/campaign/front.rs` (2027-01-01)
- [ ] Playing as the mice on hard is next to hopeless (2 of 75 for the test player)
- [ ] The film at the end is silent; sound would have to be mixed in the page (`site/play/moment.js`)
- [ ] Firefox and WebKit run the title, the prologue and the end card here (Linux, no graphics card); Safari itself, real phones and the share sheet are untried
- [ ] The Sentinel and the Hootseer carry the branch they sit on when they walk: a picture of each without it, or one that flies
- [ ] The panel of a picked unit can cover what one wants to right-click next (Jinx's perch, the south ramp of the Terraces)
- [ ] No fresh player has gone through The Long Retreat, The Three-Front War, The Grotto and the Four Talks since the units walk; only the walker has
