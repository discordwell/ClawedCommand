// Starts the game and gives it what only a page has: loading progress, sound
// and the browser's speech recognition.

import { touchAsMouse } from './touch.js';
import './speech.js';
import { openField } from './typing.js';

import('./sound.js').catch(() => {}); // Without it the game is only silent.

const bar = document.querySelector('#bar i');
const statusLine = document.getElementById('status');
const loading = document.getElementById('loading');
const canvas = document.getElementById('game-canvas');

function progress(part, text) {
  bar.style.width = `${Math.round(part * 100)}%`;
  if (text) statusLine.textContent = text;
}

function fail(text) {
  statusLine.textContent = text;
  bar.parentElement.style.display = 'none';
}

// ---------------------------------------------------------------- the program

// The unpacked size of the program, written here by site/build.sh. The server sends it packed, so the
// answer's own length says nothing about how far the unpacked stream is.
const PROGRAM_BYTES = 40e6;

/** The program as a stream that reports how much of it has arrived. */
async function program() {
  const response = await fetch('cc_client_bg.wasm');
  if (!response.ok) throw new Error(`cc_client_bg.wasm: ${response.status}`);
  let seen = 0;
  const counted = response.body.pipeThrough(new TransformStream({
    transform(chunk, out) {
      seen += chunk.byteLength;
      progress(0.7 * Math.min(1, seen / PROGRAM_BYTES), 'Loading');
      out.enqueue(chunk);
    },
  }));
  return new Response(counted, { headers: { 'content-type': 'application/wasm' } });
}

function webgl2() {
  const probe = document.createElement('canvas').getContext('webgl2');
  probe?.getExtension('WEBGL_lose_context')?.loseContext();
  return Boolean(probe);
}

let game = null;
touchAsMouse(canvas, {
  place: (x, y) => window.cc?.cc_place(x, y) ?? 0,
  grip: (...moved) => window.cc?.cc_grip(...moved),
  openField,
});

async function start() {
  if (!webgl2()) {
    fail('This browser has no WebGL 2. A current Chrome, Edge, Firefox or Safari does.');
    return;
  }
  const [module, response] = await Promise.all([import('./cc_client.js'), program()]);
  game = module;
  window.cc = module;
  await module.default({ module_or_path: response });
}

/** Lift the curtain once the game has drawn and its first pictures are in. */
function curtain() {
  let part = 0;
  try {
    part = game?.cc_get_loading_progress() ?? 0;
  } catch {
    // The program is here but has not started yet.
  }
  if (part > 0) progress(0.75 + 0.25 * part, 'Loading');
  if (part < 1) {
    requestAnimationFrame(curtain);
    return;
  }
  loading.classList.add('gone');
  setTimeout(() => loading.remove(), 500);
  canvas.focus();
  performance.mark('cc-playable');
}

// winit leaves its start function by throwing; that one is not a failure.
start().catch((e) => {
  if (String(e).includes('Using exceptions for control flow')) return;
  console.error(e);
  fail('The game did not start. Reload the page to try again.');
});
requestAnimationFrame(curtain);

// The browser menu would cover the game on every order.
addEventListener('contextmenu', (e) => e.preventDefault());
