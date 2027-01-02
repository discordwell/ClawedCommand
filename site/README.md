# The website

`site/build.sh` makes `dist/`, everything clawedcommand.com serves:

| Path | What |
|---|---|
| `/` | The landing page (`site/index.html`) |
| `/play/` | The game's page and its pictures and sounds (`assets/`) |
| `/play/build-<hash>/` | The program (`cc_client_bg.wasm`), the page's scripts, and what the title needs. Named after what it holds, so a new version never mixes with an old one |

They are plain files. Any web server will do, nothing runs on the server. Three settings help, and
`caddy.conf` has them:

- send `cc_client_bg.wasm.br` for `cc_client_bg.wasm` when the browser takes brotli (Caddy:
  `file_server { precompressed br gzip }`). It is about a quarter of the size.
- the type `application/wasm` for `.wasm`. Caddy and nginx do that already. The game does not start without it.
- let browsers keep `/play/build-*` and every picture asked for with `?v=` for good, and ask for the two
  pages each time. Then a second visit fetches nothing but the page.

## Try it here

```sh
site/build.sh --fast            # unoptimized, for trying things out; no flag for the real build
python3 -m http.server -d dist  # then open http://localhost:8000/play/
```

`/play/?mission=act1_m1_pond_defense` opens a mission directly, `&no-briefing` straight into play.

`/play/?watch=cats-mice` shows a battle that Claude played, `?watch` the list of them.

`node --test site/test/*.mjs` tests the page's own scripts.

Page scripts can ask the game what is on the screen: `cc.cc_state()` returns JSON with every text,
button and unit and where it is, as of the previous call. Tests drive the real page with it.

## From PLAY to the title

1. The landing page fetches the game while one reads (not for who saves data). Chrome and Edge open the
   whole play page unseen, and PLAY shows it as far as it is.
2. The play page draws the title itself (`play/title.js`), measure for measure as the game does
   (`crates/cc_client/src/ui/campaign_menu.rs`). Who changes one changes the other. Its buttons work at once:
   the one that was pressed fills up, and the game begins with it. The dialog for a Claude needs no game yet.
3. The game draws the same title under it, and the page's letters go. Kelpie and the cat (`play/cat.js`) stay
   the page's for as long as the title is up. The cat runs in a worker, so it does not freeze while the
   program starts. With reduced motion it sits still.
4. Only then come the pictures, what a player meets first before the rest (`crates/cc_client/src/loading.rs`).

`tools/title_art.py` makes `play/kelpie.webp` and `play/title.woff2`.

## A Claude that commands

`play/claude.js` has the dialog, the sign at the edge and the connection, and is fetched when somebody wants
it. It opens a WebSocket to `/claude/tab` on the page's own host, where `server/relay.mjs` has to run
(`server/README.md`). Messages go into `crates/cc_client/src/commander/tab.rs`, which answers them between two
pictures, four milliseconds of work at most before it waits for the next one.

To try it here:

```sh
PORT=8790 PUBLIC_URL=http://127.0.0.1:8790 node server/relay.mjs
# then http://localhost:8000/play/?relay=ws://localhost:8790
```

A browser makes no pictures in a hidden tab, and the game moves on only with a picture. `play/beat.js` makes
them while the line is open, with a worker's clock, and nothing is drawn then except a screenshot for Claude.
Measured on 2 January 2027 with the unoptimized build on a busy machine without a graphics card, as steps of the
simulation a second (it wants 10):

| | In front | Hidden |
|---|---|---|
| Chromium 161 | 4 to 5.5, the drawing is too slow there | 9.8 to 10, for seven minutes |
| Firefox 162 | 10 | 10 |

The open line, with or without a Claude, makes no difference to the work per picture that could be measured
(14 to 15 ms in that build). One call costs 0.5 to 2 ms with 17 to 50 units on the map. Safari was not tried.
Where a hidden tab sleeps all the same, its title says "Bring this tab to the front".

## Battles to watch

"Watch Claude play" runs a battle in the game itself, from the orders that Claude and its lieutenants gave
(`assets/battles`, 10 to 20 KB each as brotli, fetched when somebody watches). The same orders give the same
battle, so nothing else is needed. Every five seconds the file also says how everybody stood: when the armies
have been balanced anew since, the battle follows that, and still ends as it did.

```sh
# Claude plays against the headless game, which keeps a diary. Skirmishes only.
cargo run -p cc_harness -- --skirmish ford --as cats --against mice --level hard --port 7777 --log RUN/diary.jsonl
# Make a file of it. RUN may also hold what `claude --output-format stream-json` wrote, as claude.jsonl.
cargo run -p cc_harness --bin record -- RUN assets/battles/NAME.json "a few words of the line for the list"
# Which of them still come out by themselves?
cargo run -p cc_harness --bin record -- --check
```

`assets/battles/list.ron` is the list, in its order; `record` adds to it. The page's part is
`crates/cc_client/src/watch`, the file's `crates/cc_sim/src/record.rs`.

## Lua

Scripts in the game run in `play/luau.wasm`, a program of its own beside the game. `play/luau.js` fetches it when the
first script wants to run, and nobody else does. It is checked in; `tools/build_luau.sh` makes it from `crates/cc_lua`.
More in `docs/design/lua_in_the_browser.md`.

## The poster on the end card

After a battle `play/moment.js` draws the funniest order, the answer, the best moment and what came of it,
as a film of about ten seconds and as a picture. Both are made in the browser and sent nowhere. The buttons
save them, or open the share sheet on a phone. Chrome and Safari make an MP4, Firefox a WebM; a browser that
can record neither has only the picture. What is chosen and why: `crates/cc_client/src/moments`.

## What it weighs

Measured on 1 January 2027 with the real build, in Chrome, on a shared machine without a graphics card.

| What | How much |
|---|---|
| `dist/` on the server | 41 MB with the packed copies |
| The program | 18.1 MB, 3.9 MB as brotli, 5.8 MB as gzip |
| From the click on PLAY until the title answers | 4.4 MB in 20 files |
| Lua, when the first script runs | 211 KB as brotli, 261 KB as gzip |
| Computing until the title answers | 0.7 s |
| The game's own work per picture, with drawing switched off | 4 to 12 ms, at a steady 60 pictures a second |

At 60 pictures a second each has 16.7 ms. The drawing comes on top and depends on the graphics card; it
was not measured.

From the click on PLAY until the game answers, with nothing fetched before, on a line with 40 ms to the
server. The title itself is there, and its buttons can be pressed, after about a third of a second. The
middle of two to five tries, with reduced motion: without a graphics card the cat takes time from the game.

| Line, and how long on the landing page | Before | Now |
|---|---|---|
| 10 Mbit/s, not at all | 5.4 s | 4.6 s |
| 10 Mbit/s, 1 second | 5.1 s | 3.9 s |
| 10 Mbit/s, 3 seconds | 4.8 s | 1.7 s |
| 10 Mbit/s, 6 seconds | 5.0 s | 0.9 s |
| 25 Mbit/s, not at all | 2.9 s | 2.4 s |
| A second visit | 1.1 s | 0.9 s |

The rows after the first need a browser that opens pages ahead (Chrome, Edge). Others have the gain when the
whole program was fetched before the click.

## Put it online

`site/deploy.sh` builds and copies `dist/` to the server. The GitHub workflow "Deploy Web Build" does
the same on every push to `main`.
