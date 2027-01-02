// The loudspeaker of the page. The game says what to play (crates/cc_client/
// src/audio/web.rs), the browser decodes and mixes it beside the game's only
// thread. A sound that is missing or not here yet is silence, never an error.
//
//   ccSound.load(files)                          fetch these effects
//   ccSound.play(file, gain, rate, pan)          one sound
//   ccSound.music(file, level, lead, seconds)    a looping piece; level < 0 stops it
//   ccSound.hush(on)                             quieter while somebody speaks into the microphone
//
// For trying things out: ccSound.log holds the last sounds, ccSound.tap() gives
// a MediaStream of everything that is heard.

const files = new Map(); // name -> { bytes } | { buffer, skip }
const pieces = new Map(); // name -> { level, lead, seconds, gain, source }
const log = [];
let context = null;
let out = null; // where sounds go in
let heard = null; // and where they come out
let allowed = false;
const LOUD = 0.8;
let beat = 0; // When the pieces that sound together began.

async function fetchFile(name) {
  if (files.has(name)) return files.get(name);
  const entry = {};
  files.set(name, entry);
  try {
    const answer = await fetch(`assets/audio/${name}.mp3`);
    if (answer.ok) entry.bytes = await answer.arrayBuffer();
  } catch { /* silence */ }
  if (context) await decode(entry);
  return entry;
}

async function decode(entry) {
  if (!entry.bytes) return;
  const { bytes } = entry;
  entry.bytes = null;
  try {
    const buffer = await context.decodeAudioData(bytes);
    // mp3 puts up to 50 ms of nothing before the sound; a click must not wait for it.
    const samples = buffer.getChannelData(0);
    let first = 0;
    while (first < samples.length && Math.abs(samples[first]) < 0.002) first += 1;
    entry.skip = first < samples.length ? Math.max(0, first / buffer.sampleRate - 0.001) : 0;
    entry.buffer = buffer;
  } catch { /* silence */ }
}

/** Fetch the effects, a few at a time. The game asks once it has drawn. */
async function load(names) {
  const queue = [...names];
  const worker = async () => {
    while (queue.length) await fetchFile(queue.shift());
  };
  await Promise.all(Array.from({ length: 6 }, worker));
}

/** A browser lets a page be heard only after the first click, tap or key. */
function unlock() {
  if (allowed) return;
  allowed = true;
  try {
    context = new AudioContext({ latencyHint: 'interactive' });
  } catch {
    return;
  }
  // The last stop: a crowd of sounds is pressed together instead of crackling.
  const limiter = context.createDynamicsCompressor();
  limiter.threshold.value = -8;
  limiter.knee.value = 6;
  limiter.ratio.value = 12;
  limiter.attack.value = 0.002;
  limiter.release.value = 0.12;
  // Browsers turn a compressor up by what it could take away; take that back.
  const trim = context.createGain();
  trim.gain.value = LOUD;
  limiter.connect(trim).connect(context.destination);
  out = limiter;
  heard = trim;
  context.resume().catch(() => {});
  for (const entry of files.values()) decode(entry);
  for (const [name, piece] of pieces) begin(name, piece);
}

for (const event of ['pointerdown', 'keydown', 'touchend']) {
  addEventListener(event, () => {
    unlock();
    // Safari and phones stop the sound on their own, after a call for instance.
    if (context?.state === 'suspended' && !document.hidden) context.resume().catch(() => {});
  }, { capture: true, passive: true });
}

document.addEventListener('visibilitychange', () => {
  if (document.hidden) context?.suspend().catch(() => {});
  else context?.resume().catch(() => {});
});

function play(name, gain, rate, pan) {
  log.push({ at: performance.now(), name, gain, rate, pan });
  if (log.length > 2000) log.splice(0, 1000);
  const entry = files.get(name);
  if (!context || context.state !== 'running' || !entry?.buffer) return;
  const source = context.createBufferSource();
  source.buffer = entry.buffer;
  source.playbackRate.value = rate;
  const volume = context.createGain();
  volume.gain.value = gain;
  const side = context.createStereoPanner();
  side.pan.value = pan;
  source.connect(volume).connect(side).connect(out);
  source.start(0, entry.skip);
}

async function begin(name, piece) {
  const entry = await fetchFile(name);
  if (!entry.buffer && entry.bytes) await decode(entry);
  if (!entry.buffer || !context || piece.source || pieces.get(name) !== piece) return;
  if (![...pieces.values()].some((p) => p.source)) beat = context.currentTime;
  piece.gain = context.createGain();
  piece.gain.gain.value = piece.level;
  const source = context.createBufferSource();
  source.buffer = entry.buffer;
  source.loop = true;
  source.loopStart = piece.lead;
  source.loopEnd = piece.lead + piece.seconds;
  source.connect(piece.gain).connect(out);
  source.start(0, piece.lead + ((context.currentTime - beat) % piece.seconds));
  piece.source = source;
}

function music(name, level, lead, seconds) {
  let piece = pieces.get(name);
  if (level < 0) {
    pieces.delete(name);
    piece?.source?.stop();
    return;
  }
  if (!piece) {
    piece = { level, lead, seconds };
    pieces.set(name, piece);
    if (context) begin(name, piece);
  }
  piece.level = level;
  piece.gain?.gain.setTargetAtTime(level, context.currentTime, 0.03);
}

/** The microphone hears the game, too. */
function hush(on) {
  heard?.gain.setTargetAtTime(on ? LOUD * 0.3 : LOUD, context.currentTime, on ? 0.04 : 0.25);
}

function tap() {
  const node = context.createMediaStreamDestination();
  heard.connect(node);
  return node.stream;
}

globalThis.ccSound = {
  load, play, music, hush, tap, log,
  get state() {
    return { context: context?.state ?? 'none', files: files.size, ready: [...files.values()].filter((f) => f.buffer).length, music: [...pieces].map(([n, p]) => [n, p.level, Boolean(p.source)]) };
  },
};
