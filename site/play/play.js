// Starts the game and gives it what only a page has: loading progress, sound
// and the browser's speech recognition.

import { touchAsMouse } from './touch.js';
import './moment.js';
import './speech.js';
import { openField } from './typing.js';
import * as title from './title.js';

import('./sound.js').catch(() => {}); // Without it the game is only silent.

// Lua, for the scripts in the game. It is fetched when the first one wants to run.
globalThis.ccLua = async (call) => (await import('./luau.js')).open(call);

const canvas = document.getElementById('game-canvas');

// ---------------------------------------------------------------- the program

// The unpacked size of the program, written here by site/build.sh. The server sends it packed, so the
// answer's own length says nothing about how far the unpacked stream is.
const PROGRAM_BYTES = 40e6;

/** Ask for the program, and report how much of it has arrived. */
async function program() {
  const response = await fetch(new URL('cc_client_bg.wasm', import.meta.url));
  if (!response.ok) throw new Error(`cc_client_bg.wasm: ${response.status}`);
  // Counted on a copy. A browser keeps what it has compiled for the next visit, but only of an answer
  // that comes to it untouched.
  count(response.clone().body.getReader());
  return response;
}

async function count(reader) {
  for (let seen = 0; ;) {
    const { done, value } = await reader.read();
    if (done) return;
    seen += value.byteLength;
    title.progress(0.85 * Math.min(1, seen / PROGRAM_BYTES));
  }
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

/** The dialog for a player's own Claude, and its connection: fetched when somebody wants one. */
const claude = () => import('./claude.js');
const letClaude = () => claude().then((c) => c.open(), console.error);
document.getElementById('let-claude').addEventListener('click', letClaude);
if (new URLSearchParams(location.search).has('claude')) letClaude(); // from the start page
try {
  if (sessionStorage.getItem('cc_claude_on')) claude().then((c) => c.resume(), console.error);
} catch { /* this browser keeps nothing */ }

async function start() {
  const [module, compiled] = await Promise.all([import('./cc_client.js'), program().then(WebAssembly.compileStreaming)]);
  // The landing page opens this one ahead, unseen, where the browser can. It fetches, and starts when
  // it is looked at.
  if (document.prerendering) await new Promise((seen) => document.addEventListener('prerenderingchange', seen, { once: true }));
  // The program takes the page's thread for a moment when it starts. The title is painted before that.
  await new Promise((painted) => requestAnimationFrame(() => requestAnimationFrame(() => setTimeout(painted))));
  game = module;
  window.cc = module;
  await module.default({ module_or_path: compiled });
}

/** Once a picture: what the page shows over the game. */
function follow() {
  requestAnimationFrame(follow);
  let ready = false;
  try {
    ready = game?.cc_ready() ?? false;
  } catch {
    // The program is here but has not started yet.
  }
  if (!ready || title.held()) return;
  if (game.cc_claude_asked()) letClaude();
  if (!playable) {
    playable = true;
    title.progress(1);
    performance.mark('cc-playable');
    canvas.focus();
    if (title.choice() !== null) game.cc_press(title.choice());
  }
  // A button that was pressed early stays until what it opens is there.
  const up = game.cc_title_up();
  if (!up || title.choice() === null) title.gamesTurn();
  title.show(up);
  // A lieutenant's name was pressed: its text.
  const script = game.cc_script?.();
  if (script) import('./script.js').then(({ openScript }) => openScript(script));
}
let playable = false;

/** Say what is wrong instead of loading for ever. Only looked into now: asking for WebGL takes a while. */
function failed(error) {
  if (playable) return;
  console.error(error);
  title.fail(webgl2()
    ? 'The game did not start. Reload the page to try again.'
    : 'This browser has no WebGL 2. A current Chrome, Edge, Firefox or Safari does.');
}

start().catch((e) => {
  // winit leaves its start function by throwing; that one is not a failure.
  if (!String(e).includes('Using exceptions for control flow')) failed(e);
});
// What goes wrong after that comes from a callback.
addEventListener('error', (e) => { if (e.error instanceof WebAssembly.RuntimeError) failed(e.error); });
addEventListener('unhandledrejection', (e) => { if (e.reason instanceof WebAssembly.RuntimeError) failed(e.reason); });
requestAnimationFrame(follow);

// The browser menu would cover the game on every order.
addEventListener('contextmenu', (e) => e.preventDefault());
