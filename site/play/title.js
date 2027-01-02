// What one sees from the first moment: the title, laid out as the game lays it
// out (crates/cc_client/src/ui/campaign_menu.rs), while the program is still on
// its way. Its buttons can be pressed at once; the one that was is the loading
// bar. When the game draws its own title, letters and buttons give way to that
// one. Kelpie and the cat stay in front of it as long as it is up.

import { keep } from './cat.js';

const layer = document.getElementById('title');
const headline = layer.querySelector('h1');
const kelpie = document.getElementById('kelpie');
const statusLine = document.getElementById('status');
const buttons = [...layer.querySelectorAll('button')];
const calm = matchMedia('(prefers-reduced-motion: reduce)');
const fingers = matchMedia('(pointer: coarse)');

// `/play/?mission=...` goes straight into a mission, and `?watch=...` into a battle: nothing to choose.
const asked = new URLSearchParams(location.search);
const straight = asked.has('mission') || asked.has('watch');
layer.classList.toggle('straight', straight);
try {
  if (localStorage.getItem('cc_campaign_save') !== null) layer.classList.add('saved');
} catch { /* this browser keeps no saves */ }

// ---------------------------------------------------------------- layout

const catCanvas = document.getElementById('cat');
let tellCat = () => {};
let corner = { x: 0, y: 0 }; // of the cat's canvas
let unit = 1;

/** The same sizes as `scale_for` and `Fit` in ui/kit.rs and `fold_title` in ui/campaign_menu.rs. */
function fit() {
  unit = Math.min(2, Math.max(0.85, Math.min(innerWidth / 1280, innerHeight / 720)));
  layer.style.setProperty('--u', `${unit}px`);
  // The game's lines of text are whole pixels high.
  const sharp = devicePixelRatio || 1;
  const high = (size) => `${Math.ceil(size * 1.2 * unit * sharp) / sharp}px`;
  for (const size of [18, 16]) layer.style.setProperty(`--l${size}`, high(size));
  const low = innerHeight / unit < 520;
  const upright = innerWidth / unit < 720 && !low;
  layer.classList.toggle('upright', upright);
  const rest = innerHeight / unit - 436 - 60 * buttons.length;
  // Where there is no height to spare the headline takes one line and not two.
  const head = low || (upright && rest < 90) ? 40 : 56;
  layer.style.setProperty('--head', head);
  layer.style.setProperty('--lhead', high(head));
  const place = !upright ? 420 : rest < 90 ? 0 : Math.min(360, rest);
  layer.style.setProperty('--place', `${place * unit}px`);
  // Beside the buttons she makes room for the sound switches, which the game puts under her.
  const switches = (fingers.matches ? 165 : 115) * unit;
  const size = upright ? place * unit : Math.min(place * unit, innerHeight - switches - 8);
  const shift = upright ? 0 : Math.min(0, innerHeight / 2 - switches - size / 2);
  layer.style.setProperty('--hero', `${size}px`);
  layer.style.setProperty('--shift', `${shift}px`);

  // A headline of two lines is as wide as the longer one, not as wide as there is room.
  const range = document.createRange();
  range.selectNodeContents(headline);
  headline.style.width = '';
  if (range.getBoundingClientRect().height > 1.25 * head * unit) headline.style.width = 'min-content';
  // The cat walks on the capitals of the first line.
  const words = range.getClientRects()[0];
  if (!words) return;
  const em = head * unit;
  const ledge = words.top + 0.246 * em;
  const left = Math.max(0, words.left - 90 * unit);
  const right = Math.min(innerWidth, words.right + 90 * unit);
  const top = Math.max(0, ledge - 165 * unit);
  const tall = ledge + 30 * unit - top;
  corner = { x: left, y: top };
  Object.assign(catCanvas.style, {
    left: `${left}px`, top: `${top}px`, width: `${right - left}px`, height: `${tall}px`,
  });
  const dots = Math.min(3, sharp);
  tellCat({
    size: [Math.round((right - left) * dots), Math.round(tall * dots), dots * unit],
    ledge: { left: (words.left - left) / unit + 16, right: (words.right - left) / unit - 16, y: (ledge - top) / unit },
  });
}

function wakeCat() {
  try {
    const worker = new Worker(new URL('./cat.js', import.meta.url), { type: 'module' });
    const canvas = catCanvas.transferControlToOffscreen();
    worker.postMessage({ canvas, awake: true }, [canvas]);
    tellCat = (news) => worker.postMessage(news);
  } catch {
    tellCat = keep(catCanvas);
  }
}

// ---------------------------------------------------------------- the light

const dot = document.getElementById('light');
const irises = [...kelpie.querySelectorAll('.iris')];
let fading = 0;

function light(e) {
  if (!shown || calm.matches) return;
  dot.style.transform = `translate(${e.clientX}px, ${e.clientY}px)`;
  dot.classList.add('on');
  tellCat({ light: { x: (e.clientX - corner.x) / unit, y: (e.clientY - corner.y) / unit } });
  // Kelpie follows it too, with her eyes only.
  const face = kelpie.getBoundingClientRect();
  const x = e.clientX - (face.left + face.width * 0.43);
  const y = e.clientY - (face.top + face.height * 0.38);
  const far = Math.hypot(x, y) / (face.width * 0.5);
  const turn = Math.min(1, far) / (far * face.width * 0.5 || 1);
  for (const iris of irises) iris.style.transform = `translate(${x * turn * 17}px, ${y * turn * 11}px)`;
  clearTimeout(fading);
  fading = setTimeout(dark, e.pointerType === 'touch' ? 2600 : 5000);
}

function dark() {
  dot.classList.remove('on');
  tellCat({ light: null });
  for (const iris of irises) iris.style.transform = '';
}

function blink() {
  if (shown && !calm.matches) {
    kelpie.classList.add('blink');
    setTimeout(() => kelpie.classList.remove('blink'), 150);
  }
  setTimeout(blink, 2200 + Math.random() * 4500);
}
setTimeout(blink, 1800);

// Without a graphics card each picture of this page is dear, and the game wants the processor. Most of
// the first pictures have to be late: one or two are when the program starts.
const gaps = [];
let before = 0;
function pace(now) {
  if (before) gaps.push(now - before);
  before = now;
  if (gaps.length < 15) requestAnimationFrame(pace);
  else if (gaps.filter((gap) => gap > 40).length > 8) {
    layer.classList.add('slow');
    tellCat({ every: 120 });
  }
}
requestAnimationFrame(pace);

// ---------------------------------------------------------------- what play.js says

let shown = true;
let chosen = null;

/** How much of the way is done, 0 to 1. */
export function progress(part) {
  layer.style.setProperty('--part', part);
}

export function fail(text) {
  statusLine.textContent = text;
  layer.classList.add('failed');
}

/** The button that was pressed before there was a game: its number in cc_press, or null. */
export const choice = () => chosen;

/** Whether a button is being pressed this moment. */
export const held = () => Boolean(layer.querySelector('button:active'));

/** The game draws the letters and the buttons from now on. */
export function gamesTurn() {
  layer.classList.add('games-turn');
  document.getElementById('words').inert = true; // or Tab would take the keys from the game
}

/** Whether Kelpie and the cat are to be seen. */
export function show(up) {
  if (up === shown) return;
  shown = up;
  layer.classList.toggle('gone', !up);
  if (!up) dark();
  clearTimeout(hiding);
  if (up) {
    layer.hidden = false;
    fit();
    tellCat({ awake: true });
  } else {
    hiding = setTimeout(() => {
      layer.hidden = true;
      tellCat({ awake: false });
    }, 400);
  }
}
let hiding = 0;

for (const button of buttons) {
  if (!button.dataset.press) continue; // opens a dialog, and the program is not needed for that
  button.addEventListener('click', () => {
    chosen = Number(button.dataset.press);
    layer.classList.add('chosen');
    for (const other of buttons) other.classList.toggle('pressed', other === button);
  });
}

wakeCat();
tellCat({ still: calm.matches });
calm.addEventListener('change', () => tellCat({ still: calm.matches }));
fit();
document.fonts.load('500 56px "Fira Mono"').then(fit, () => {});
addEventListener('resize', fit);
addEventListener('pointermove', light, { capture: true, passive: true });
addEventListener('pointerdown', light, { capture: true, passive: true });
