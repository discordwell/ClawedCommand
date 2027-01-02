// A film of a watched battle, from the real game, also on a machine without a graphics card: the page is
// led from picture to picture, and each is as much later as the film's rate says.
//   node tools/film.mjs PLAYWRIGHT URL BATTLE FROM-TICK SECONDS OUT-FOLDER
//   node tools/film.mjs ~/pw/node_modules/playwright/index.mjs http://localhost:8000/play/ cats-mice 1850 8.5 /tmp/film
// The game has to be a `site/build.sh --fast` one. tools/film.sh makes the films of the start page of it.
import { mkdirSync, writeFileSync } from 'node:fs';

const [playwright, url, battle, from, seconds, out] = process.argv.slice(2);
const { chromium } = await import(playwright);
const RATE = 30;
const SIZE = { width: 960, height: 540 };
const args = ['--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist'];
mkdirSync(out, { recursive: true });

const browser = await chromium.launch({ args });
try {
  const page = await browser.newPage({ viewport: SIZE });
  // While `held`, a picture is drawn only when `next` is called.
  await page.addInitScript(() => {
    const draw = window.requestAnimationFrame.bind(window);
    let waiting = [];
    window.held = false;
    window.requestAnimationFrame = (call) => (window.held ? waiting.push(call) : draw((now) => {
      if (window.held) waiting.push(call); else call(now);
    }));
    window.next = () => {
      const now = waiting;
      waiting = [];
      for (const call of now) call(performance.now());
      // In the same breath: later the browser has thrown the picture away.
      return document.getElementById('game-canvas').toDataURL('image/png');
    };
  });
  const tick = () => page.evaluate(() => new Promise((done) => {
    try { window.cc.cc_state(); } catch { done(null); return; }
    setTimeout(() => { const state = JSON.parse(window.cc.cc_state()); done(state?.watch ? state.tick : null); }, 250);
  }));
  await page.goto(`${url}?watch=${battle}&film=${RATE}`);
  while ((await tick()) === null) await page.waitForTimeout(300);
  await page.setViewportSize({ width: 420, height: 300 }); // small is quick
  while ((await tick()) < Number(from) - 25) await page.waitForTimeout(100);
  await page.setViewportSize(SIZE);
  while ((await tick()) < Number(from)) await page.waitForTimeout(50);
  await page.evaluate(() => { window.held = true; });
  await page.waitForTimeout(1500);
  for (let i = 0; i < seconds * RATE; i++) {
    const picture = await page.evaluate(() => window.next());
    writeFileSync(`${out}/${String(i).padStart(4, '0')}.png`, Buffer.from(picture.split(',')[1], 'base64'));
  }
  console.log(`${Math.round(seconds * RATE)} pictures in ${out}`);
} finally {
  await browser.close();
}
