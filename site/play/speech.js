// The ear of the page: the browser's own speech recognition. The game says
// when to listen (crates/cc_client/src/browser_ear.rs) and gets the words, as
// they come and once more when the speaker is done. A browser without it has
// no talk button.
//
//   ccSpeech.maker()   who writes the speech down ("Google"), or ''
//   ccSpeech.start()   listen
//   ccSpeech.stop()    that was all; the last words still come
//
// Chrome sends the sound to Google, Edge to Microsoft; Safari may send it to
// Apple. The game says so once, before the first time, and asks for a second
// press.

const TOLD = 'cc-speech-told';
let ear = null;

const recogniser = () => window.SpeechRecognition || window.webkitSpeechRecognition;

function maker() {
  if (!recogniser()) return '';
  const ua = navigator.userAgent;
  if (/Edg\//.test(ua)) return 'Microsoft';
  if (/Chrome|Chromium|CriOS/.test(ua)) return 'Google';
  if (/Safari/.test(ua)) return 'Apple';
  return "your browser's maker";
}

function told() {
  try { return localStorage.getItem(TOLD) === 'yes'; } catch { return ear?.told ?? false; }
}

function tell() {
  try { localStorage.setItem(TOLD, 'yes'); } catch { /* asked again next time */ }
}

function start() {
  ear?.recogniser.abort();
  const Recogniser = recogniser();
  const mine = { recogniser: new Recogniser(), text: '', why: '' };
  ear = mine;
  const r = mine.recogniser;
  r.lang = navigator.language?.startsWith('en') ? navigator.language : 'en-US';
  r.interimResults = true;
  r.continuous = false;
  r.onresult = (e) => {
    mine.text = [...e.results].map((one) => one[0].transcript).join(' ').trim();
    if (ear === mine) window.cc?.cc_words(mine.text);
  };
  r.onerror = (e) => { mine.why = e.error === 'service-not-allowed' ? 'not-allowed' : e.error; };
  r.onend = () => {
    if (ear !== mine) return;
    ear = null;
    window.cc?.cc_words_over(mine.text, mine.why);
  };
  r.start();
}

function stop() {
  ear?.recogniser.stop();
}

window.ccSpeech = { maker, told, tell, start, stop };
