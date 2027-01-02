# Lua in the browser

Scripts (a commander's lieutenants, a player's own) run on the website as they do natively: the same source gives the
same orders, spends the same budget and fails at the same line. How that works, and what was tried.

## Shape

```
ctx_api.rs            every function of ctx, once: arguments in, results out (bytes, cc_lua::wire)
   |
cc_lua::run(job)      one call on both targets
   |-- natively       machine.rs: Luau inside the game
   `-- in the page    page.rs -> site/play/luau.js -> luau.wasm, which is machine.rs again
```

- `crates/cc_lua` is compiled twice. Natively it is part of the game. For the page `tools/build_luau.sh` compiles the
  same code with emscripten to `site/play/luau.wasm`, which is checked in. The bytes that cross between the script and
  the game are the same in both, so what is tested natively is what runs in the page.
- The game tells the machine with every script which functions there are. A new function in `ctx_api.rs` needs no new
  `luau.wasm`. A change in `crates/cc_lua/src` (without `page.rs`) or another version of `mlua` does.
- The page fetches it when the first script wants to run (`lua_runtime::load`), and the game goes on meanwhile.
  `lua_runtime::state` says how far it is; natively it is always ready. Scripts and triggers wait for it.
- While a script runs, the game is lent to it: `page.rs` hands out the one `&mut` for each call and takes it back.
  The functions see the `ScriptContext` and never the `World`.

## What was tried

On 2 January 2027, all 183 `.lua` files of the repository on seven recorded battles, 15,498 runs, in Chromium.

| | Luau 0.663, the version of the game, with emscripten | `luau` 0.739, a port to Rust |
|---|---|---|
| Scripts with the same orders, budget and notes as natively | 183 of 183 | 183 of 183 |
| Runs that are the same altogether, also in what an error says | 15,498 | 14,754 |
| One run of the middle script, and of the largest | 0.22 ms, 0.58 ms | 0.31 ms, 0.81 ms |
| The same when it is not compiled again each time, as it is now | 0.14 ms, 0.33 ms | not tried |
| To fetch, as brotli and as gzip | 211 KB, 261 KB | 382 KB, 498 KB |

Luau itself won: the same machine on both sides, and half the size. The port calls itself experimental, and it would be
a second Luau of another version beside the native one. Of the others, `luaur` needs unwinding, which stable Rust has
not for this target, and the descendants of `piccolo` speak another Lua: they also take the 21 files that Luau refuses.

The game's own program grew by 42 KB as brotli, to 4.04 MB: the functions of `ctx` and the script runner. In a skirmish
five lieutenants, each running twice a second, took 0.2 to 0.6 ms of a picture on average; the middle picture took the
game as long as without them.

## Limits

They hold natively too. `cc_lua` has those of the machine, `script_context.rs` those of the game.

| What | How much |
|---|---|
| Loops and calls | 10,000; a commander's lieutenant 100,000 |
| Time | 2 s. Then the script is switched off, because it would hold up the game at every run |
| Memory | 16 MB. The page starts the machine anew when it has grown past 24 MB |
| Handed to the game in one run | 4 MB, and orders for 5,000 units, each counted as often as it is named |
| Kept from run to run (blackboard, events, squads) | 1 MB a player |

Luau does not look at the clock inside its own library. `table.move`, `table.sort`, `string.find` and `string.split`
could go on for hours there, so each has a check before it. A source is only taken as text, never as bytecode. There is
no `os`, `debug`, `require` or `io`.

## Try it

`tools/lua_trial.mjs` runs all of this again and says how. It also runs the scripts that were written to break out
(`HOSTILE` in `crates/cc_agent/src/trial.rs`).
