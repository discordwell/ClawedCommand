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

`node --test site/test/*.mjs` tests the page's own scripts.

Page scripts can ask the game what is on the screen: `cc.cc_state()` returns JSON with every text,
button and unit and where it is, as of the previous call. Tests drive the real page with it.

## From PLAY to the title

1. The landing page fetches the game while one reads (not for who saves data). Chrome and Edge open the
   whole play page unseen, and PLAY shows it as far as it is.
2. The play page draws the title itself (`play/title.js`), measure for measure as the game does
   (`crates/cc_client/src/ui/campaign_menu.rs`). Who changes one changes the other. Its buttons work at once:
   the one that was pressed fills up, and the game begins with it.
3. The game draws the same title under it, and the page's letters go. Kelpie and the cat (`play/cat.js`) stay
   the page's for as long as the title is up. The cat runs in a worker, so it does not freeze while the
   program starts. With reduced motion it sits still.
4. Only then come the pictures, what a player meets first before the rest (`crates/cc_client/src/loading.rs`).

`tools/title_art.py` makes `play/kelpie.webp` and `play/title.woff2`.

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
