// The ear of the page: the browser's own speech recognition, and how loud
// somebody speaks. The game says when to listen (crates/cc_client/src/
// browser_ear.rs) and gets the words as they come, every sentence as soon as it
// is over, and the end. A browser without it has no talk button.
//
//   ccSpeech.maker()       who writes the speech down ("Google"), or ''
//   ccSpeech.start()       listen until stop()
//   ccSpeech.keep(once)    it was a tap: go on listening without the finger; `once`: to the end of a sentence
//   ccSpeech.stop()        that was all; the last words still come
//   ccSpeech.loudness()    0 to 1 while somebody speaks, below 0 when nobody can tell
//
// Chrome sends the sound to Google, Edge to Microsoft; Safari may send it to
// Apple. The game says so beside the button, before anybody presses it.

const TOLD = 'cc-speech-told';
const USUAL = 'cc-speech-usual'; // how loud this player speaks, in dB
const WHISPER = 0, SAID = 1, YELL = 2, UNKNOWN = 3;
const agent = navigator.userAgent;

const recogniser = () => window.SpeechRecognition || window.webkitSpeechRecognition;

const kept = (key) => { try { return localStorage.getItem(key); } catch { return null; } };
const keep = (key, value) => { try { localStorage.setItem(key, value); } catch { /* only for now */ } };
let heardOf = false;
const told = () => heardOf || kept(TOLD) === 'yes';
const tell = () => { heardOf = true; keep(TOLD, 'yes'); };

function maker() {
  if (!recogniser()) return '';
  if (/Edg\//.test(agent)) return 'Microsoft';
  if (/Chrome|Chromium|CriOS/.test(agent)) return 'Google';
  if (/Safari/.test(agent)) return 'Apple';
  return "your browser's maker";
}

// ------------------------------------------------------------------ loudness

// Only where two may listen at once: on a phone the second takes the microphone from the first.
const measures = () => /Chrome|Edg/.test(agent) && !/Android|Mobile|CriOS/.test(agent) && Boolean(navigator.mediaDevices?.getUserMedia);
const STEP_MS = 40;
const QUIET = -58; // dB, a room in which nobody speaks

const meter = { stream: null, context: null, node: null, timer: 0, wanted: false, now: -1, steps: [], floor: QUIET, usual: Number(kept(USUAL)) || -32 };

async function measure() {
  if (!measures() || meter.wanted) return;
  meter.wanted = true;
  try {
    // As it is: what makes everybody equally loud is off. The game's own noise is taken out.
    meter.stream = await navigator.mediaDevices.getUserMedia({ audio: { echoCancellation: true, noiseSuppression: false, autoGainControl: false } });
  } catch {
    meter.wanted = false;
    return;
  }
  if (!meter.wanted) { rest(); return; }
  meter.context = new AudioContext();
  meter.node = meter.context.createAnalyser();
  meter.node.fftSize = 2048;
  meter.context.createMediaStreamSource(meter.stream).connect(meter.node);
  meter.context.resume().catch(() => {});
  meter.timer = setInterval(listenToHowLoud, STEP_MS);
}

/** The microphone is only open as long as somebody is listened to. */
function rest() {
  meter.wanted = false;
  clearInterval(meter.timer);
  for (const track of meter.stream?.getTracks() ?? []) track.stop();
  meter.context?.close().catch(() => {});
  Object.assign(meter, { stream: null, context: null, node: null, now: -1, steps: [] });
}

const wave = new Float32Array(2048);
function listenToHowLoud() {
  meter.node.getFloatTimeDomainData(wave);
  let sum = 0;
  for (const x of wave) sum += x * x;
  const db = 10 * Math.log10(sum / wave.length + 1e-9);
  // Up at once, down slowly: between two syllables nobody is quiet.
  meter.floor = db < meter.floor ? db : Math.min(meter.floor + 0.05, meter.usual - 14);
  const over = Math.max(0, Math.min(1, 0.5 + (db - meter.usual) / 30));
  const speaks = db > Math.max(meter.floor + 7, QUIET);
  meter.now = Math.max(speaks ? over : 0, Math.max(meter.now, 0) * 0.86);
  if (speaks) meter.steps.push({ db, tone: tone(), at: performance.now() });
  if (meter.steps.length > 400) meter.steps.splice(0, 200);
}

/** How much of a tone is in it, 0 to 1. A whisper has none, however near the microphone is. */
function tone() {
  const every = Math.max(1, Math.round(meter.context.sampleRate / 8000));
  const few = [];
  for (let i = 0; i + every <= wave.length; i += every) {
    let sum = 0;
    for (let j = 0; j < every; j++) sum += wave[i + j];
    few.push(sum);
  }
  let best = 0;
  for (let lag = 18; lag < 110 && lag < few.length / 2; lag++) {
    let both = 0, a = 0, b = 0;
    for (let i = 0; i + lag < few.length; i++) {
      both += few[i] * few[i + lag];
      a += few[i] * few[i];
      b += few[i + lag] * few[i + lag];
    }
    best = Math.max(best, both / Math.sqrt(a * b + 1e-12));
  }
  return best;
}

/** How the last sentence was said, and what is usual for who said it. `from`: when its first word was written down. */
function volume(from) {
  // An open ear hears more than sentences.
  const steps = meter.steps.filter((s) => s.at > from - 1800);
  meter.steps = [];
  if (steps.length < 4) return meter.node ? SAID : UNKNOWN;
  const sorted = (key) => steps.map((s) => s[key]).sort((a, b) => a - b);
  const db = sorted('db')[Math.floor(steps.length * 0.8)];
  const sings = steps.filter((s) => s.tone > 0.5).length / steps.length;
  const how = sings < 0.2 && db < meter.usual + 4 ? WHISPER
    : db > meter.usual + 9 || db > -16 ? YELL
      : db < meter.usual - 11 ? WHISPER : SAID;
  // Microphones differ by more than voices do.
  const means = db + { [WHISPER]: 12, [SAID]: 0, [YELL]: -13 }[how];
  Object.assign(ccSpeech.last, { how, db, sings, usual: meter.usual, steps: steps.length });
  meter.usual += 0.2 * (Math.max(-50, Math.min(-20, means)) - meter.usual);
  keep(USUAL, meter.usual.toFixed(1));
  return how;
}

// --------------------------------------------------------------------- words

/** Chrome ends by itself after a while, and then is started again. On Android it ends after every sentence. */
const PHONE = /Android/.test(agent);
const AGAIN = 4; // so often in a row it may end at once before we give up

let ear = null; // the one that listens now, see start()

const say = (what) => window.cc?.cc_ear(what);

function sentence(mine, results) {
  const words = [...new Set(results.map((one) => one.transcript.trim()).filter(Boolean))];
  mine.part = '';
  if (!words.length) return;
  mine.said = true;
  window.cc?.cc_said(words, volume(mine.first || performance.now()));
  mine.first = 0;
  if (mine.once) stop();
}

function begin(mine) {
  const r = new (recogniser())();
  mine.r = r;
  mine.began = performance.now();
  mine.listens = false;
  mine.sentences = 0;
  r.lang = navigator.language?.startsWith('en') ? navigator.language : 'en-US';
  r.interimResults = true;
  r.maxAlternatives = 6;
  r.continuous = !PHONE;
  r.onaudiostart = () => {
    mine.listens = true;
    if (ear !== mine) return;
    clearTimeout(mine.asks);
    mine.fails = 0;
    say('listens');
    measure();
  };
  r.onresult = (e) => {
    if (ear !== mine) return;
    // What is not sure yet may come in two pieces, of which only the second is new.
    let part = '';
    for (let i = 0; i < e.results.length; i++) {
      if (!e.results[i].isFinal) part += `${e.results[i][0].transcript} `;
      else if (i >= mine.sentences) {
        mine.sentences = i + 1;
        sentence(mine, [...e.results[i]]);
      }
      if (ear !== mine) return;
    }
    mine.part = part.replace(/\s+/g, ' ').trim();
    if (mine.part) mine.first ||= performance.now();
    window.cc?.cc_words(mine.part);
  };
  r.onerror = (e) => {
    if (e.error !== 'no-speech' && e.error !== 'aborted') mine.why = e.error === 'service-not-allowed' ? 'not-allowed' : e.error;
  };
  r.onend = () => {
    if (ear !== mine || mine.r !== r) return;
    // Some end without having said that the sentence was over.
    if (mine.part) sentence(mine, [{ transcript: mine.part }]);
    if (ear !== mine) return;
    if (!mine.listens) mine.fails += 1;
    if (!mine.over && !mine.why && mine.fails < AGAIN && !document.hidden) begin(mine);
    else end(mine);
  };
  try { r.start(); } catch { mine.why ||= 'busy'; end(mine); }
}

function end(mine) {
  if (ear !== mine) return;
  clearTimeout(mine.asks);
  ear = null;
  rest();
  window.ccSound?.hush(false);
  window.cc?.cc_ear_over(mine.said ? '' : mine.why || (mine.fails >= AGAIN ? 'network' : 'no-speech'));
}

function start() {
  if (ear) {
    // Who presses again at once has not lost the end of the last sentence.
    const old = ear;
    if (old.part) window.cc?.cc_said([old.part], volume(old.first));
    ear = null;
    old.r.abort();
  }
  const mine = { once: false, over: false, first: 0, part: '', why: '', said: false, fails: 0 };
  ear = mine;
  tell();
  window.ccSound?.hush(true);
  begin(mine);
  // It is quick when it may. When it is not, Chrome has asked the player, or the microphone is a slow one.
  let may = '';
  navigator.permissions?.query({ name: 'microphone' }).then((answer) => { may = answer.state; }).catch(() => {});
  mine.asks = setTimeout(() => { if (ear === mine && !mine.listens && may !== 'granted') { mine.asked = true; say('asks'); } }, 450);
}

function finish(mine) {
  if (ear !== mine) return;
  if (mine.part) sentence(mine, [{ transcript: mine.part }]);
  end(mine);
  mine.r.abort();
}

/** Nobody holds the button any more and it goes on. */
function hold(once) {
  if (!ear) return;
  ear.once = once;
  // Who leaves it open for long wants to hear the battle.
  if (!once) window.ccSound?.hush(false);
}

function stop() {
  const mine = ear;
  if (!mine || mine.over) return;
  // The hand went from the button to Chrome's question. Whoever says yes there wants to be heard now.
  if (!mine.listens && mine.asked) { mine.once = true; return; }
  mine.over = true;
  mine.r.stop();
  // An army does not wait for a slow line: then the last guess is the sentence. Nor for an answer that never comes.
  setTimeout(() => { if (mine.part) finish(mine); }, 700);
  setTimeout(() => finish(mine), 2500);
}

/** Nobody is heard who looks at another page. */
document.addEventListener('visibilitychange', () => { if (document.hidden) stop(); });

// `last` is for trying things out: how the last sentence was measured.
window.ccSpeech = { maker, told, start, keep: hold, stop, loudness: () => meter.now, last: {} };
