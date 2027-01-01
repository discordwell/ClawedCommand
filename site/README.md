# The website

`site/build.sh` makes `dist/`, everything clawedcommand.com serves:

| Path | What |
|---|---|
| `/` | The landing page (`site/index.html`) |
| `/play/` | The game: page, program (`cc_client_bg.wasm`), pictures, sound |

They are plain files. Any web server will do, nothing runs on the server. Two settings help:

- send `cc_client_bg.wasm.br` for `cc_client_bg.wasm` when the browser takes brotli (Caddy:
  `file_server { precompressed br gzip }`, as in `caddy.conf`). It is about a quarter of the size.
- the type `application/wasm` for `.wasm`. Caddy and nginx do that already.

## Try it here

```sh
site/build.sh --fast            # unoptimized, for trying things out; no flag for the real build
python3 -m http.server -d dist  # then open http://localhost:8000/play/
```

`/play/?mission=act1_m1_pond_defense` opens a mission directly, `&no-briefing` straight into play.

`node --test site/test/*.mjs` tests the page's own scripts.

Page scripts can ask the game what is on the screen: `cc.cc_state()` returns JSON with every text,
button and unit and where it is, as of the previous call. Tests drive the real page with it.

## Put it online

`site/deploy.sh` builds and copies `dist/` to the server. The GitHub workflow "Deploy Web Build" does
the same on every push to `main`.
