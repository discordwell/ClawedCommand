// The poster on the end card: the funniest order of the battle, what Le Chat
// answered, the best moment, and what came of it. The game chooses them
// (crates/cc_client/src/moments) and leaves an empty place on its card. Here they
// are drawn: first as a short film, in which the moment plays once more, then as
// a picture. Both are made in the browser and go nowhere unless the player sends
// them. The picture is one of the page, so that a long press or a right click
// saves and copies it as any other.

const W = 1080;
const H = 1350;
const EDGE = 56;
const INK = '#edf2f7';
const FAINT = '#9eadbd';
const TEAL = '#73d9c7';
const GOLD = '#ffd14d';
const RED = '#ff6b5c';
const NIGHT = '#090d14';
const HUSH = '#b3d6ff';

const canvas = document.getElementById('game-canvas');
const box = document.getElementById('moment');
const figure = box.querySelector('figure');
const picture = box.querySelector('img');
const film = box.querySelector('canvas');
const [savePicture, saveFilm] = box.querySelectorAll('button');

// ------------------------------------------------------------------ drawing

const font = (size) => `${size}px Clawed, ui-monospace, Menlo, Consolas, monospace`;

function broken(c, text, width) {
  const lines = [];
  let line = '';
  for (const word of text.split(/\s+/)) {
    const longer = line ? `${line} ${word}` : word;
    if (line && c.measureText(longer).width > width) {
      lines.push(line);
      line = word;
    } else {
      line = longer;
    }
    while (c.measureText(line).width > width) {
      let fits = line.length - 1;
      while (c.measureText(line.slice(0, fits)).width > width) fits--;
      lines.push(line.slice(0, fits));
      line = line.slice(fits);
    }
  }
  return [...lines, line];
}

/** The text in the largest letters that fit, in lines. */
function fitted(c, text, { width, height, largest, smallest, lead }) {
  for (let size = largest; ; size -= 2) {
    c.font = font(size);
    const lines = broken(c, text, width);
    const step = size * lead;
    if (lines.length * step <= height || size <= smallest) return { size, lines, step, height: lines.length * step };
  }
}

/** `share`: how much of it is there already, as if typed. */
function write(c, text, x, y, color, share = 1) {
  let left = Math.round(share * text.lines.reduce((sum, line) => sum + line.length, 0));
  c.font = font(text.size);
  c.fillStyle = color;
  c.textAlign = 'left';
  text.lines.forEach((line, i) => {
    if (left > 0) c.fillText(line.slice(0, left), x, y + text.size * 0.82 + i * text.step);
    left -= line.length;
  });
}

function drawFace(c, face, x, y, size) {
  c.save();
  c.beginPath();
  c.arc(x + size / 2, y + size / 2, size / 2, 0, 7);
  c.fillStyle = '#1a2431';
  c.fill();
  c.clip();
  c.drawImage(face, x, y, size, size);
  c.restore();
  c.lineWidth = 5;
  c.strokeStyle = TEAL;
  c.stroke();
}

/** VICTORY or DEFEAT across the corner of the picture, as with a rubber stamp. `down`: how far it has come. */
function stamp(c, won, x, y, down) {
  const word = won ? 'VICTORY' : 'DEFEAT';
  c.save();
  c.font = font(78);
  const width = c.measureText(word).width + 52;
  c.globalAlpha = down;
  c.translate(x - width / 2, y - 52);
  c.rotate(-0.13);
  c.scale(2.2 - 1.2 * down, 2.2 - 1.2 * down);
  c.beginPath();
  c.roundRect(-width / 2, -52, width, 104, 12);
  c.fillStyle = '#090d14d9';
  c.fill();
  c.lineWidth = 8;
  c.strokeStyle = won ? GOLD : RED;
  c.stroke();
  c.fillStyle = won ? GOLD : RED;
  c.fillText(word, 26 - width / 2, 27);
  c.restore();
}

/** The balloon of a yell: teeth all around. Each tooth is a little off, always the same way. */
function teeth(c, x, y, wide, high) {
  const many = 46;
  c.beginPath();
  for (let i = 0; i < many; i++) {
    const a = (i / many) * 2 * Math.PI;
    const far = i % 2 ? 0.86 : 1 + 0.05 * Math.sin(i * 12.9898);
    // Nearer to a box than to an egg, so that a long order fits.
    const box = 1 / Math.max(Math.abs(Math.cos(a)) ** 0.7, Math.abs(Math.sin(a)) ** 0.7);
    c.lineTo(x + Math.cos(a) * wide * far * Math.min(box, 1.16), y + Math.sin(a) * high * far * Math.min(box, 1.16));
  }
  c.closePath();
}

/** What was ordered, as loud as it was. `seen`: 0 to 1, how far it is out. */
function balloon(c, plan, seen) {
  const { order, loud } = plan;
  if (!loud || seen <= 0) {
    write(c, order, EDGE, 54, INK, seen);
    return;
  }
  const x = W / 2;
  const y = 24 + loud.high / 2;
  c.save();
  c.translate(x, y);
  if (loud.yelled) {
    const t = Math.min(1, seen * 1.6) - 1;
    const size = Math.max(0.01, 1 + 2.7 * t ** 3 + 1.7 * t ** 2);
    c.scale(size, size);
    if (seen < 1) c.rotate(0.03 * Math.sin(seen * 60) * (1 - seen));
    teeth(c, 0, 0, W / 2 - 44, loud.high / 2 - 8);
    c.fillStyle = GOLD;
    c.fill();
  } else {
    c.beginPath();
    c.roundRect(EDGE - x, 10 - loud.high / 2, W - 2 * EDGE, loud.high - 20, 60);
    c.setLineDash([10, 16]);
    c.lineWidth = 4;
    c.strokeStyle = HUSH;
    c.globalAlpha = seen;
    c.stroke();
  }
  c.font = font(order.size);
  c.textAlign = 'center';
  c.fillStyle = loud.yelled ? NIGHT : HUSH;
  order.lines.forEach((line, i) => c.fillText(line, 0, order.size * 0.82 - order.height / 2 + i * order.step));
  c.restore();
}

/** Where everything stands: three boxes, as in a comic. What was said, what it looked like, what came of it. */
function layout(c, words, face) {
  const inner = W - 2 * EDGE;
  const yelled = words.how === 'yelled';
  const order = yelled ? fitted(c, words.said, { width: W - 250, height: 250, largest: 124, smallest: 44, lead: 1.06 })
    : words.how ? fitted(c, words.said, { width: inner - 90, height: 190, largest: 58, smallest: 32, lead: 1.2 })
      : fitted(c, words.by ? `\u201c${words.said}\u201d` : words.said, { width: inner, height: 330, largest: 88, smallest: 40, lead: 1.14 });
  const plan = { words, face, order, color: words.won ? GOLD : RED };
  if (words.how) plan.loud = { yelled, high: order.height + (yelled ? 150 : 90) };
  let y = plan.loud ? plan.loud.high + 44 : 54 + order.height + 30;
  // Le Chat answers an order; a line of the story has only its speaker.
  const reply = words.answer || words.by;
  if (reply) {
    const left = face ? EDGE + 124 : EDGE;
    const text = fitted(c, reply, { width: W - EDGE - left, height: 138, largest: 38, smallest: 24, lead: 1.22 });
    const high = Math.max(face ? 100 : 0, text.height);
    plan.reply = { text, left, top: y + (high - text.height) / 2, face: y + (high - 100) / 2 };
    y += high + 34;
  }
  plan.after = fitted(c, words.after, { width: inner, height: 120, largest: 52, smallest: 28, lead: 1.14 });
  plan.top = y;
  plan.bottom = H - 130 - plan.after.height;
  return plan;
}

const ALL = { order: 1, reply: 1, picture: 1, after: 1, stamp: 1 };

/** Each part as far as it has come, from 0 to 1. */
function draw(c, plan, scene, seen = ALL) {
  const { words, top, bottom, reply, color } = plan;
  c.fillStyle = NIGHT;
  c.fillRect(0, 0, W, H);
  balloon(c, plan, seen.order);
  if (reply && seen.reply > 0) {
    if (plan.face) drawFace(c, plan.face, EDGE, reply.face, 100);
    write(c, reply.text, reply.left, reply.top, TEAL, seen.reply);
  }
  if (seen.picture > 0) {
    const whole = bottom - top;
    const scale = Math.max(W / scene.width, whole / scene.height);
    const open = whole * seen.picture;
    const from = top + (whole - open) / 2;
    c.drawImage(scene, (scene.width - W / scale) / 2, (scene.height - open / scale) / 2, W / scale, open / scale, 0, from, W, open);
    c.fillStyle = color;
    c.fillRect(0, from - 5, W, 5);
    c.fillRect(0, from + open, W, 5);
  }
  if (seen.stamp > 0) stamp(c, words.won, W - 34, bottom - 20, seen.stamp);
  write(c, plan.after, EDGE, bottom + 36, color, seen.after);
  c.font = font(25);
  c.fillStyle = FAINT;
  c.fillText(`${words.place}  ${words.time}`, EDGE, H - 42);
  c.textAlign = 'right';
  c.fillStyle = TEAL;
  c.fillText('clawedcommand.com', W - EDGE, H - 42);
}

// --------------------------------------------------------- from the game

const loaded = (src) => new Promise((done) => {
  const image = new Image();
  image.onload = () => done(image);
  image.onerror = () => done(null);
  image.src = src;
});

let letters = null;
/** The letters of the game are inside the program. */
function gameFont() {
  letters ??= new FontFace('Clawed', window.cc.cc_font()).load()
    .then((face) => document.fonts.add(face)).catch(() => {});
  return letters;
}

/** What is drawn, where; null until everything for it is here. */
let plan = null;
let latest = 0;
const files = { picture: null, film: null };

async function make(words, pixels, side) {
  const mine = ++latest;
  const still = document.createElement('canvas');
  still.width = still.height = side;
  still.getContext('2d', { alpha: false }).putImageData(new ImageData(new Uint8ClampedArray(pixels), side, side), 0, 0);
  const [face] = await Promise.all([words.face ? loaded(`assets/${words.face}`) : null, gameFont()]);
  if (mine !== latest) return;
  const poster = document.createElement('canvas');
  poster.width = W;
  poster.height = H;
  const c = poster.getContext('2d', { alpha: false });
  plan = layout(c, words, face);
  draw(c, plan, still);
  const blob = await new Promise((done) => poster.toBlob(done, 'image/png'));
  if (mine !== latest || !blob) return;
  files.picture = new File([blob], 'clawed-command.png', { type: blob.type });
  picture.src = URL.createObjectURL(blob);
  picture.alt = [words.said, words.answer, words.after].filter(Boolean).join(' / ');
  offer(savePicture, 'picture');
}

// ------------------------------------------------------------------ the film

const SMALLER = 2 / 3;
const FILMS = ['video/mp4;codecs=avc1.42E01F', 'video/mp4', 'video/webm;codecs=vp9', 'video/webm'];
const moment = document.createElement('canvas'); // the best moment, as the game sends it
let playing = null;

const part = (now, from, length) => Math.min(1, Math.max(0, (now - from) / length));

/** First the order as if typed, then the answer, then it happens, then what came of it. In seconds. */
function beats({ now, first, cut }) {
  const typed = plan.loud ? 0.6 : Math.min(1.5, 0.35 + plan.order.lines.join('').length * 0.03);
  return {
    order: part(now, 0.1, typed),
    reply: part(now, typed + 0.45, 0.5),
    picture: part(now, Math.max(2.5, first), 0.15),
    stamp: part(now, cut + 0.1, 0.14),
    after: part(now, cut + 0.5, 0.4),
  };
}

/** Writes down what the canvas shows; nothing where the browser cannot. */
function recorder() {
  const type = filmed;
  if (!type || !film.captureStream) return null;
  const pieces = [];
  const made = new MediaRecorder(film.captureStream(30), { mimeType: type, videoBitsPerSecond: 4e6 });
  const mine = latest;
  made.ondataavailable = (e) => pieces.push(e.data);
  made.onstop = () => {
    if (mine !== latest) return;
    const plain = type.split(';')[0];
    files.film = new File(pieces, `clawed-command.${plain.split('/')[1]}`, { type: plain });
    offer(saveFilm, 'film');
  };
  made.start();
  return made;
}

function play() {
  film.width = W * SMALLER;
  film.height = H * SMALLER;
  const c = film.getContext('2d', { alpha: false });
  c.scale(SMALLER, SMALLER);
  const run = { now: 0, first: Infinity, cut: Infinity };
  let last = performance.now();
  playing = run;
  figure.classList.add('playing');
  draw(c, plan, moment, beats(run));
  let tape = null;
  try {
    tape = recorder();
  } catch (e) {
    console.warn('no film', e);
  }
  const step = () => {
    if (playing !== run) {
      tape?.stop();
      return;
    }
    // On a slow machine the film goes slower. Were it to jump, its last line would be missing.
    const now = performance.now();
    run.now += Math.min(0.15, (now - last) / 1000);
    last = now;
    if (run.now > run.cut + 2.5) {
      tape?.stop();
      figure.classList.remove('playing');
      return;
    }
    draw(c, plan, moment, beats(run));
    requestAnimationFrame(step);
  };
  requestAnimationFrame(step);
}

// -------------------------------------------------------------- saving them

const byHand = (file) => matchMedia('(pointer: coarse)').matches && Boolean(navigator.canShare?.({ files: [file] }));

const label = (button, what, file) => { button.textContent = `${byHand(file) ? 'Share' : 'Save'} ${what}`; };
// Both have their width from the start, or the first one jumps when the second comes.
const filmed = FILMS.find((kind) => globalThis.MediaRecorder?.isTypeSupported(kind));
label(savePicture, 'picture', new File([], 'a.png', { type: 'image/png' }));
if (filmed && film.captureStream) label(saveFilm, 'film', new File([], `a.${filmed.split(/[/;]/)[1]}`, { type: filmed.split(';')[0] }));
else saveFilm.hidden = true;

function offer(button, what) {
  const file = files[what];
  label(button, what, file);
  button.disabled = false;
  button.onclick = async () => {
    if (byHand(file)) {
      try {
        await navigator.share({ files: [file] });
        return;
      } catch (e) {
        if (e.name === 'AbortError') return; // The player thought better of it.
      }
    }
    const link = document.createElement('a');
    link.href = URL.createObjectURL(file);
    link.download = file.name;
    link.click();
    setTimeout(() => URL.revokeObjectURL(link.href), 60000);
  };
}

/** Back to nothing, for the next battle. */
function clear() {
  latest++;
  plan = playing = files.picture = files.film = null;
  savePicture.disabled = saveFilm.disabled = true;
  URL.revokeObjectURL(picture.src);
  picture.removeAttribute('src');
  figure.classList.remove('playing');
}

// The card under the picture scrolls on a phone, and the finger is on the picture.
let finger = 0;
picture.addEventListener('touchstart', (e) => { finger = e.touches[0].clientY; }, { passive: true });
picture.addEventListener('touchmove', (e) => {
  const { clientX, clientY } = e.touches[0];
  canvas.dispatchEvent(new WheelEvent('wheel', { bubbles: true, cancelable: true, clientX, clientY, deltaY: finger - clientY, deltaMode: 0 }));
  finger = clientY;
}, { passive: true });
// A click takes the keys away from the game.
box.addEventListener('click', () => canvas.focus({ preventScroll: true }));
// The page keeps the browser's menu from the game; on the picture one wants it.
picture.addEventListener('contextmenu', (e) => e.stopPropagation());

globalThis.ccMoment = {
  make(words, pixels, side) {
    clear();
    make(JSON.parse(words), pixels.slice(), side).catch((e) => console.warn('no poster', e));
  },
  play() {
    if (plan) play();
    return Boolean(plan);
  },
  frame(pixels, width, height) {
    if (!playing) return;
    if (moment.width !== width || moment.height !== height) Object.assign(moment, { width, height });
    moment.getContext('2d', { alpha: false }).putImageData(new ImageData(new Uint8ClampedArray(pixels), width, height), 0, 0);
    playing.first = Math.min(playing.first, playing.now);
  },
  cut() {
    if (playing) playing.cut = playing.now;
  },
  /** All in pixels of the page. What lies above `from` or below `to` is cut off. */
  place(left, top, width, height, from, to) {
    box.hidden = width < 1;
    if (box.hidden) clear();
    box.style.top = `${from}px`;
    box.style.height = `${Math.max(0, to - from)}px`;
    Object.assign(figure.style, { left: `${left}px`, top: `${top - from}px`, width: `${width}px`, height: `${height}px` });
  },
};
