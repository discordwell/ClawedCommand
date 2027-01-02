// Runs every script of the repository on recorded battles in Chromium and holds what they did against what
// they do natively: orders, budget left, errors, what they returned and what they keep.
//
//   cargo run -p cc_harness --bin lua_trial -- record DIR
//   cargo run -p cc_harness --bin lua_trial -- run DIR DIR/native.json
//   cargo run -p cc_harness --bin lua_trial -- hostile DIR DIR/hostile.json
//   cargo build -p cc_agent --features trial --bin trial_page --target wasm32-unknown-unknown
//   node tools/lua_trial.mjs DIR [path to trial_page.wasm]
//
// Needs wasm-bindgen and Playwright (PLAYWRIGHT names its folder if it is not installed here).
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import http from 'node:http';
import os from 'node:os';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

const root = path.resolve(import.meta.dirname, '..');
const [dir, program = `${root}/target/wasm32-unknown-unknown/debug/trial_page.wasm`] = process.argv.slice(2);
const playwright = process.env.PLAYWRIGHT ? pathToFileURL(path.resolve(process.env.PLAYWRIGHT, 'index.mjs')).href : 'playwright';
const { chromium } = await import(playwright);

const site = fs.mkdtempSync(path.join(os.tmpdir(), 'lua-trial-'));
execFileSync('wasm-bindgen', [program, '--out-dir', site, '--target', 'web', '--no-typescript']);
for (const file of ['luau.js', 'luau.wasm']) fs.copyFileSync(`${root}/site/play/${file}`, `${site}/${file}`);
for (const file of ['battles.json', 'scripts.json']) fs.copyFileSync(`${dir}/${file}`, `${site}/${file}`);
fs.writeFileSync(`${site}/index.html`, `<!doctype html><title>trial</title><script type="module">
  import { open } from './luau.js';
  globalThis.ccLua = open;
  globalThis.trial = await import('./trial_page.js');
  await trial.default();
  trial.trial_open(await (await fetch('battles.json')).text());
  globalThis.scripts = await (await fetch('scripts.json')).json();
  globalThis.ready = true;
</script>`);

const types = { '.html': 'text/html', '.js': 'text/javascript', '.wasm': 'application/wasm', '.json': 'application/json' };
const server = http.createServer((ask, answer) => {
  const file = path.join(site, ask.url === '/' ? 'index.html' : path.basename(ask.url));
  if (!fs.existsSync(file)) return answer.writeHead(404).end();
  answer.writeHead(200, { 'content-type': types[path.extname(file)] });
  fs.createReadStream(file).pipe(answer);
}).listen(0, '127.0.0.1');
await new Promise((listening) => server.once('listening', listening));

const browser = await chromium.launch();
let bad = 0;
try {
  const page = await browser.newPage();
  page.on('pageerror', (e) => console.log('page error:', e.message));
  page.on('console', (m) => m.type() === 'error' && console.log('page says:', m.text()));
  await page.goto(`http://127.0.0.1:${server.address().port}/`);
  await page.waitForFunction(() => globalThis.ready, null, { timeout: 120_000 });
  const loading = await page.evaluate(async () => {
    const begun = performance.now();
    trial.trial_load();
    while (trial.trial_state() === 'Loading') await new Promise((later) => setTimeout(later, 5));
    return { state: trial.trial_state(), ms: Math.round(performance.now() - begun) };
  });
  console.log(`the machine: ${loading.state} after ${loading.ms} ms`);

  const native = JSON.parse(fs.readFileSync(`${dir}/native.json`));
  const tries = Object.keys(native);
  const allowances = { player: [500, 1e4], commander: [2000, 1e5], open: [1e6, 1e6] };
  const count = { runs: 0, same: 0, orders: 0, errors: 0 };
  // An address is another one at every run, natively too.
  const plain = (run) => JSON.stringify(run).replace(/0x[0-9a-f]+/g, '0x');
  for (let i = 0; i < tries.length; i += 50) {
    const some = tries.slice(i, i + 50);
    const got = await page.evaluate(({ some, allowances }) => some.map((key) => {
      const [name, battle, who] = key.split('|');
      return JSON.parse(trial.trial_run(Number(battle), name, scripts[name], ...allowances[who]));
    }), { some, allowances });
    some.forEach((key, k) => native[key].forEach((run, moment) => {
      const here = got[k][moment];
      count.runs++;
      count.orders += here.orders.length + here.strait_orders.length;
      count.errors += here.error !== null;
      if (plain(run) === plain(here)) return count.same++;
      if (bad++ >= 10) return;
      for (const what of Object.keys(run)) {
        const [a, b] = [plain(run[what]), plain(here[what])];
        if (a === b) continue;
        const from = Math.max(0, [...a].findIndex((c, n) => c !== b[n]) - 60);
        console.log(`${key} moment ${moment}, ${what}:\n  native  ${a.slice(from, from + 200)}\n  browser ${b.slice(from, from + 200)}`);
      }
    }));
  }
  console.log(`${count.runs} runs, ${count.orders} orders, ${count.errors} with an error; ${count.same} the same as natively, ${bad} not`);

  // Scripts that were written to break out. Each gets an answer, and after each an ordinary script still runs.
  const hostile = JSON.parse(fs.readFileSync(`${dir}/hostile.json`));
  const broke = await page.evaluate(() => JSON.parse(trial.trial_hostile()).map(([name, source]) => {
    const begun = performance.now();
    const runs = JSON.parse(trial.trial_run(0, name, source, 2000, 1e5));
    const ms = Math.round((performance.now() - begun) / runs.length);
    const [after] = JSON.parse(trial.trial_run(0, 'after', 'return #ctx:my_units()', 2000, 1e5));
    return { name, ms, runs, after: after.error ?? after.returned };
  }));
  for (const { name, ms, runs, after } of broke) {
    const [a, b] = [plain(hostile[name]), plain(runs)];
    const said = runs[0].error?.split('\n')[0] ?? `returns ${JSON.stringify(runs[0].returned)}`;
    if (typeof after !== 'number') bad++;
    if (a !== b || ms > 50 || typeof after !== 'number') {
      console.log(`${name}: ${ms} ms, ${a === b ? 'as natively' : 'NOT AS NATIVELY'}, then ${after}\n  ${said.slice(0, 160)}`);
      if (a !== b) console.log(`  natively ${(hostile[name][0].error ?? 'no error').split('\n')[0].slice(0, 160)}`);
    }
  }
  console.log(`${broke.length} hostile scripts, ${broke.filter((b) => plain(hostile[b.name]) === plain(b.runs)).length} end as natively`);

  // Microseconds a run, over all moments of the first battle, as a commander's lieutenant.
  const times = await page.evaluate(() => Object.entries(scripts).map(([name, source]) => {
    trial.trial_repeat(0, name, source, 5);
    const begun = performance.now();
    const runs = trial.trial_repeat(0, name, source, 20);
    return [Math.round((performance.now() - begun) * 1000 / runs), name];
  }).sort((a, b) => b[0] - a[0]));
  console.log(`middle ${times[times.length >> 1][0]} us a run`);
  for (const [us, name] of times.slice(0, 8)) console.log(`${String(us).padStart(8)} us  ${name}`);
} finally {
  await browser.close();
  server.close();
  fs.rmSync(site, { recursive: true });
}
process.exit(bad ? 1 : 0);
