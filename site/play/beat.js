// Pictures for a hidden tab. A browser makes none there, and the game moves on only with a picture. But
// who pastes the line into a terminal has the tab hidden behind it. So while a Claude commands, a
// worker counts the time, which browsers leave alone, and the pictures that are missing are made here.
// The same worker packs the screenshots: the browser's own way to do it sleeps in a hidden tab too.

const native = { ask: window.requestAnimationFrame.bind(window), forget: window.cancelAnimationFrame.bind(window) };
/** Numbers from here on are ours; the browser's own stay below. */
const OURS = 1e9;
/** A hidden battle needs its ten steps a second and nothing more. */
const HIDDEN_MS = 80;
/** In a tab that is seen the browser makes the pictures, unless it has stopped for another reason. */
const SEEN_MS = 400;
const WORKER = `
  setInterval(() => postMessage(null), 50);
  onmessage = async ({ data: picture }) => {
    let png = null;
    try {
      const paper = new OffscreenCanvas(picture.width, picture.height);
      paper.getContext('2d').drawImage(picture, 0, 0);
      png = await (await paper.convertToBlob({ type: 'image/png' })).arrayBuffer();
    } catch { /* no picture, and the game says so */ }
    postMessage({ png }, png ? [png] : []);
  };
`;

let waiting = new Map(); // number -> what wants to be called with the next picture
let due = new Map(); // and with this one
let number = OURS;
let asked = false;
let ended = performance.now();
let worker = null;
let after = null;

function ask() {
  if (asked) return;
  asked = true;
  native.ask((now) => {
    asked = false;
    picture(now);
  });
}

function picture(now) {
  [due, waiting] = [waiting, due];
  for (const [call, run] of due) {
    due.delete(call);
    try {
      run(now);
    } catch (error) {
      reportError(error);
    }
  }
  after?.(now);
  ended = performance.now();
  if (waiting.size) ask();
}

window.requestAnimationFrame = (run) => {
  waiting.set(++number, run);
  ask();
  return number;
};
window.cancelAnimationFrame = (call) => {
  if (call < OURS) native.forget(call);
  else waiting.delete(call) || due.delete(call);
};

/** Make the picture that is due, if the browser has not. */
export function hurry(ms = document.hidden ? HIDDEN_MS : SEEN_MS) {
  if (performance.now() - ended >= ms) picture(performance.now());
}

/** From now on no picture is missing. `then` is called after each, while the canvas still holds it. */
export function start(then) {
  after = then;
  if (worker) return;
  worker = new Worker(URL.createObjectURL(new Blob([WORKER], { type: 'text/javascript' })));
  worker.onmessage = ({ data }) => (data ? packed?.(data.png) : hurry());
  // On battery Chrome freezes a hidden tab that works, after five minutes, but none that holds a lock.
  navigator.locks?.request('claude-commands', { mode: 'shared' }, () => new Promise((open) => { unlock = open; }));
}
let unlock = null;

/** What the canvas shows now, so large, as PNG. To be called right after a picture, one at a time. */
export async function pack(canvas, width, height) {
  const done = new Promise((resolve) => { packed = resolve; });
  const picture = await createImageBitmap(canvas, { resizeWidth: width, resizeHeight: height, resizeQuality: 'medium' });
  worker.postMessage(picture, [picture]);
  const png = await done;
  return png ? new Uint8Array(png) : undefined;
}
let packed = null;

export function stop() {
  after = null;
  worker?.terminate();
  worker = null;
  unlock?.();
  unlock = null;
}
