// A Claude that commands the battle in this tab: the dialog with the line to copy, the sign at the edge,
// and the connection. A small program on the server (server/relay.mjs) passes messages between this page
// and the player's Claude. What comes from there goes into the game's one function for it
// (crates/cc_client/src/commander/tab.rs) and nowhere else.

import * as beat from './beat.js';

const TASK = 'You command in ClawedCommand. Win a battle in my tab.'; // on the title there is no battle yet
const NAME = 'clawed-command';
/** As much as the server lets Claude send, and its wrapping. */
const LONGEST = 300_000;
const TRY_AGAIN_MS = [1000, 2000, 4000, 8000, 15000];
/** The server's word for it: the same key, in another tab. */
const ELSEWHERE = 4001;
const ADDRESS = /^https?:\/\/([a-z0-9.-]+)(:\d+)?\/claude\/[a-z2-7]{32}$/;

// ---------------------------------------------------------------- the line

/** Where the server is: on the page's own host, or on this machine for trying things out. */
function server() {
  const wanted = new URLSearchParams(location.search).get('relay');
  const url = URL.canParse(wanted ?? '') ? new URL(wanted) : null;
  if (url && /^wss?:$/.test(url.protocol) && /^(localhost|127\.0\.0\.1)$/.test(url.hostname)) return `${url.origin.replace(/^http/, 'ws')}/claude/tab`;
  return `${location.protocol === 'http:' ? 'ws' : 'wss'}://${location.host}/claude/tab`;
}

/** A browser that keeps nothing throws already when one asks for the store. */
function keep(store, name, value) {
  try {
    if (value === null) window[store].removeItem(name);
    else window[store].setItem(name, value);
  } catch { /* then it is so until the tab is closed */ }
}

const KEY = 'cc_claude_key'; // for the browser: the address stays the same
const ON = 'cc_claude_on'; // for the tab: play.js looks for it after a reload
const newKey = () => btoa(String.fromCharCode(...crypto.getRandomValues(new Uint8Array(32)))).replace(/[+/=]/g, (c) => ({ '+': '-', '/': '_' })[c] ?? '');
/** Who has it commands from this browser's tabs. It goes to the server and to nobody else. */
function myKey() {
  try {
    const old = localStorage.getItem(KEY);
    if (/^[\w-]{43}$/.test(old ?? '')) return old;
  } catch { /* nothing is kept here */ }
  const made = newKey();
  keep('localStorage', KEY, made);
  return made;
}
let key = null;

let on = false;
let socket = null;
let address = '';
let elsewhere = false;
let cut = false;
let tries = 0;
let retryAt = Infinity;
let taken = false; // the game knows of the line
let early = []; // what came before there was a game

function connect() {
  retryAt = Infinity;
  const mine = new WebSocket(server());
  socket = mine;
  mine.onopen = () => mine.send(JSON.stringify({ key }));
  mine.onmessage = ({ data }) => {
    if (mine !== socket || typeof data !== 'string' || data.length > LONGEST) return;
    if (!mine.greeted) return greeted(mine, data);
    if (taken) window.cc.cc_claude_hear(data);
    else if (early.length < 32) early.push(data);
    beat.hurry(document.hidden ? 15 : undefined);
  };
  mine.onclose = ({ code }) => lost(mine, code);
}

function lost(mine, code) {
  if (mine !== socket) return;
  socket = null;
  early = [];
  if (taken) window.cc.cc_claude_cut();
  elsewhere = code === ELSEWHERE;
  cut = !elsewhere;
  if (cut) retryAt = performance.now() + TRY_AGAIN_MS[Math.min(tries++, TRY_AGAIN_MS.length - 1)];
  draw();
}

/** The server's first word is the address. It goes into a line for a terminal, so it is looked at closely. */
function greeted(mine, data) {
  let url = '';
  try {
    url = String(JSON.parse(data).url);
  } catch { /* no address */ }
  const host = ADDRESS.exec(url)?.[1];
  const plain = (name) => name?.replace(/^www\./, '').replace('localhost', '127.0.0.1');
  if (!host || plain(host) !== plain(new URL(server()).hostname)) {
    lost(mine);
    return mine.close();
  }
  mine.greeted = true;
  address = url;
  cut = false;
  tries = 0;
  draw();
}

/** The player wants a Claude. Stays so in this tab, also after a reload. */
export function begin() {
  if (on && !elsewhere) return;
  on = true;
  elsewhere = false;
  key ??= myKey();
  keep('sessionStorage', ON, '1');
  beat.start(between);
  connect();
  draw();
}

function end() {
  on = elsewhere = cut = false;
  tries = 0;
  retryAt = Infinity;
  address = '';
  early = [];
  keep('sessionStorage', ON, null);
  const last = socket;
  socket = null;
  last?.close();
  if (taken) window.cc.cc_claude_line(false);
  taken = false;
  here = 0;
  beat.stop();
  draw();
}

function newAddress() {
  end();
  key = newKey();
  keep('localStorage', KEY, key);
  begin();
}

/** After each picture: bring the answers away, and see how things stand. */
function between(now) {
  if (!taken) {
    try {
      taken = window.cc?.cc_ready() ?? false;
    } catch { /* the program is here but has not started yet */ }
    if (!taken) return;
    window.cc.cc_claude_line(true);
    for (const text of early) window.cc.cc_claude_hear(text);
    early = [];
  }
  const answers = window.cc.cc_claude_answers();
  if (socket?.greeted) for (const text of answers) socket.send(text);
  if (window.cc.cc_claude_wants_picture()) takePicture();
  if (performance.now() >= retryAt) connect();
  watchThePace(now);
  const was = here;
  here = window.cc.cc_claude_here();
  watches = window.cc.cc_claude_watches();
  if (here !== was) draw();
  if (fingers.matches) sign?.classList.toggle('battle', window.cc.cc_place(...corner) === BUTTON);
  if (was === 0 && here === 1 && dialog?.open) setTimeout(() => dialog.close(), 1200);
}
let here = 0; // 0 nobody yet, 1 Claude, 2 it was here
let watches = false; // it waits for what happens, or else it thinks

addEventListener('online', () => { if (on && cut) retryAt = 0; });
addEventListener('visibilitychange', () => { if (on && cut && !document.hidden) retryAt = 0; });

/** The screen for Claude, at most 1024 wide or high. */
async function takePicture() {
  const screen = document.getElementById('game-canvas');
  const part = Math.min(1, 1024 / Math.max(screen.width, screen.height));
  let png;
  try {
    png = await beat.pack(screen, Math.round(screen.width * part), Math.round(screen.height * part));
  } catch (error) {
    console.error(error);
  }
  if (taken) window.cc.cc_claude_picture(png);
}

// ---------------------------------------------------------------- a hidden tab

/** Some browsers let a hidden tab sleep all the same. The battle stands still then, and the tab says so. */
const LATE_MS = 1000;
let before = 0;
let late = 0;
function watchThePace(now) {
  const gap = now - before;
  before = now;
  if (!document.hidden) late = 0;
  else late = gap > LATE_MS ? late + 1 : Math.max(0, late - 0.02);
  const said = late >= 3 ? 'Bring this tab to the front' : here === 1 ? 'Claude has joined' : TITLE;
  if (document.title !== said) document.title = said;
}
const TITLE = document.title;

// ---------------------------------------------------------------- the lines to copy

const config = (quote) => JSON.stringify({ mcpServers: { [NAME]: { type: 'http', url: address } } }).replaceAll('"', quote);
/** Each system wants its quotes its own way. The task comes first: the options after it take all that follows. */
const LINES = {
  Terminal: () => `claude '${TASK}' --mcp-config '${config('"')}' --allowedTools 'mcp__${NAME}__*'`,
  PowerShell: () => `Set-Content "$env:TEMP\\clawed.json" '${config('"')}'; claude '${TASK}' --mcp-config "$env:TEMP\\clawed.json" --allowedTools 'mcp__${NAME}__*'`,
  cmd: () => `claude "${TASK}" --mcp-config "${config('\\"')}" --allowedTools "mcp__${NAME}__*"`,
  // A session that runs takes no new server. But it can ask one.
  'Already open': () => `${TASK} The game is an MCP server at ${address} without sign-in. Talk to it with curl: one JSON-RPC message per POST, initialize and tools/list first, then tools/call until the battle is over.`,
};
const windows = /^win/i.test(navigator.userAgentData?.platform ?? navigator.platform ?? '');
const choices = windows ? ['PowerShell', 'cmd', 'Already open'] : ['Terminal', 'Already open'];
let chosen = choices[0];

// ---------------------------------------------------------------- what one sees of it

const fingers = matchMedia('(pointer: coarse)');
let dialog = null;
let sign = null;
let parts = {};

// The colours and sizes of crates/cc_client/src/ui/kit.rs. --s is one of its pixels.
const STYLE = `
  #claude, #claude-sign { font: 500 calc(15 * var(--s))/1.35 'Fira Mono', ui-monospace, Menlo, Consolas, monospace; color: #edf2f7; }
  #claude {
    box-sizing: border-box; width: min(calc(760 * var(--s)), calc(100vw - 20px)); max-width: none; max-height: calc(100dvh - 20px); overflow: auto;
    padding: calc(22 * var(--s)); border: 0; border-left: calc(4 * var(--s)) solid #73d9c7; border-radius: calc(10 * var(--s)); background: #090d14;
    overscroll-behavior: contain;
  }
  #claude::backdrop { background: rgba(0, 0, 0, .6); }
  #claude:focus { outline: none; }
  #claude[open] { display: flex; flex-direction: column; gap: calc(14 * var(--s)); }
  #claude h2 { margin: 0; padding-right: calc(50 * var(--s)); font-size: calc(24 * var(--s)); line-height: 1.2; font-weight: 500; }
  #claude p { margin: 0 0 calc(6 * var(--s)); font-size: calc(14 * var(--s)); color: #9eaebd; }
  #claude .copy { display: flex; align-items: stretch; gap: calc(8 * var(--s)); }
  #claude code {
    flex: 1 1 0; min-width: 0; box-sizing: border-box; padding: calc(10 * var(--s)) calc(12 * var(--s)); border-radius: calc(6 * var(--s)); background: #141c27;
    font: inherit; font-size: calc(13 * var(--s)); overflow-wrap: anywhere; user-select: all; -webkit-user-select: all; cursor: text;
  }
  #claude button, #claude-sign {
    min-height: calc(40 * var(--s)); padding: 0 calc(18 * var(--s)); border: 0; border-radius: calc(6 * var(--s)); background: #1f2938; color: #edf2f7; font: inherit;
    white-space: nowrap; cursor: pointer; touch-action: manipulation;
  }
  #claude:not(.phone) .terminal .copy button, #claude.phone .connector .copy button { font-size: calc(18 * var(--s)); padding: 0 calc(28 * var(--s)); background: #21786b; }
  #claude button:focus-visible, #claude-sign:focus-visible { outline: 2px solid #73d9c7; outline-offset: 2px; }
  #claude button:disabled { opacity: .45; cursor: default; }
  #claude button:active { background: #2e4d5c; }
  @media (hover: hover) {
    #claude button:hover, #claude-sign:hover { background: #2e4d5c; }
    #claude:not(.phone) .terminal .copy button:hover, #claude.phone .connector .copy button:hover { background: #2e9987; }
  }
  #claude .choices { display: flex; gap: calc(6 * var(--s)); margin-top: calc(6 * var(--s)); }
  #claude .choices button { min-height: calc(30 * var(--s)); padding: 0 calc(12 * var(--s)); font-size: calc(13 * var(--s)); border-bottom: calc(3 * var(--s)) solid transparent; }
  #claude .choices button[aria-pressed=true] { border-color: #73d9c7; }
  #claude .x { position: absolute; right: calc(14 * var(--s)); top: calc(14 * var(--s)); width: calc(40 * var(--s)); padding: 0; }
  #claude .foot { display: flex; align-items: center; flex-wrap: wrap; gap: calc(8 * var(--s)); }
  #claude .state { flex: 1 1 auto; display: flex; align-items: center; gap: calc(10 * var(--s)); min-height: calc(40 * var(--s)); font-size: calc(16 * var(--s)); }
  #claude.phone .terminal { order: 1; }
  #claude.phone .foot { order: 2; }
  #claude.phone button { min-height: calc(46 * var(--s)); }
  #claude.phone.narrow .copy { flex-direction: column; }
  #claude.phone.narrow .state { flex-basis: 100%; }
  #claude.phone:not(.narrow) { padding: calc(14 * var(--s)) calc(18 * var(--s)); }
  #claude.phone:not(.narrow)[open] { gap: calc(8 * var(--s)); }
  #claude.phone:not(.narrow) p { margin-bottom: calc(3 * var(--s)); }
  #claude.elsewhere section { display: none; }
  /* Where the game has nothing: the upper right corner, and in a battle on a phone under the pause button
     (ui/pause_menu.rs) and the goal (ui/goals.rs). */
  #claude-sign {
    position: fixed; z-index: 1; top: calc(6 * var(--s)); right: calc(10 * var(--s)); display: flex; align-items: center; gap: .6em;
    min-height: calc(28 * var(--s)); padding: 0 calc(12 * var(--s)); font-size: calc(14 * var(--s)); background: rgba(9, 13, 20, .92);
  }
  #claude-sign.fingers { right: calc(8 * var(--s)); min-height: calc(44 * var(--s)); }
  #claude-sign.fingers.battle { top: calc(62 * var(--s)); }
  #claude-sign.fingers.battle.narrow { top: calc(100 * var(--s)); }
  #claude-sign[hidden] { display: none; }
  .claude-dot { flex: none; width: .7em; height: .7em; border-radius: 50%; background: #ffd14d; }
  .claude-dot.waits { animation: claude-waits 1.4s ease-in-out infinite; }
  .claude-dot.here { background: #73d9c7; }
  .claude-dot.cut { background: #ff6b5c; }
  @keyframes claude-waits { 50% { opacity: .25; } }
  @media (prefers-reduced-motion: reduce) { .claude-dot.waits { animation: none; } }
`;

function make(tag, { into, text, press, ...rest } = {}) {
  const node = Object.assign(document.createElement(tag), rest);
  if (text !== undefined) node.textContent = text;
  if (press) node.addEventListener('click', press);
  into?.append(node);
  return node;
}

/** A box with something to copy, and its button. */
function copyBox(section, what) {
  const row = make('div', { into: section, className: 'copy' });
  const code = make('code', { into: row });
  const button = make('button', { into: row, type: 'button', text: 'COPY' });
  let back = 0;
  button.addEventListener('click', async () => {
    let done = false;
    try {
      await navigator.clipboard.writeText(code.textContent);
      done = true;
    } catch {
      getSelection().selectAllChildren(code); // what is marked can still be copied by hand
      done = document.execCommand('copy');
    }
    button.textContent = done ? 'COPIED' : 'MARKED';
    clearTimeout(back);
    back = setTimeout(() => { button.textContent = 'COPY'; }, 1600);
  });
  return () => {
    const text = address ? what() : '...';
    if (code.textContent !== text) code.textContent = text;
    // A Claude that starts while the line is cut finds no game, and does not look again.
    button.disabled = !socket?.greeted;
  };
}

function build() {
  document.head.append(make('style', { text: STYLE }));
  dialog = make('dialog', { into: document.body, id: 'claude', tabIndex: -1 });
  dialog.setAttribute('aria-labelledby', 'claude-title');
  make('h2', { into: dialog, id: 'claude-title', text: 'LET YOUR CLAUDE COMMAND' });
  make('button', { into: dialog, type: 'button', className: 'x', text: '\u2715', ariaLabel: 'Close', press: () => dialog.close() });

  const terminal = make('section', { into: dialog, className: 'terminal' });
  make('p', { into: terminal, text: 'Claude Code: paste this. It starts by itself, and you can join in or talk to it' });
  const line = copyBox(terminal, () => LINES[chosen]());
  const row = make('div', { into: terminal, className: 'choices' });
  const buttons = choices.map((name) => make('button', { into: row, type: 'button', text: name, press: () => { chosen = name; draw(); } }));

  const connector = make('section', { into: dialog, className: 'connector' });
  make('p', { into: connector, text: 'claude.ai: add this address as a connector' });
  const url = copyBox(connector, () => address);

  const foot = make('div', { into: dialog, className: 'foot' });
  const state = make('div', { into: foot, className: 'state', role: 'status' });
  const dot = make('i', { into: state });
  const words = make('span', { into: state });
  const back = make('button', { into: foot, type: 'button', text: 'COMMAND HERE', press: begin });
  const fresh = make('button', { into: foot, type: 'button', text: 'NEW ADDRESS', press: newAddress });
  make('button', { into: foot, type: 'button', text: 'END', press: () => { dialog.close(); end(); } });

  sign = make('button', { into: document.body, id: 'claude-sign', type: 'button', press: open });
  const signDot = make('i', { into: sign });
  const signWords = make('span', { into: sign, text: 'Claude' });

  dialog.addEventListener('click', (e) => { if (e.target === dialog && outside(e)) dialog.close(); });
  dialog.addEventListener('close', () => document.getElementById('game-canvas').focus());
  // The game takes the browser's menu away, but here one copies.
  dialog.addEventListener('contextmenu', (e) => e.stopPropagation());
  parts = { line, url, buttons, dot, words, back, fresh, signDot, signWords };
  addEventListener('resize', fit);
  fit();
}

let corner = [0, 0]; // where the pause button is when there is one
const BUTTON = 1; // crates/cc_client/src/web.rs, Place

function outside({ clientX: x, clientY: y }) {
  const box = dialog.getBoundingClientRect();
  return x < box.left || x > box.right || y < box.top || y > box.bottom;
}

function fit() {
  const size = Math.min(2, Math.max(0.85, Math.min(innerWidth / 1280, innerHeight / 720)));
  for (const node of [dialog, sign]) node.style.setProperty('--s', `${size}px`);
  const narrow = innerWidth / size < 720;
  dialog.classList.toggle('phone', fingers.matches && (narrow || innerHeight / size < 520));
  sign.classList.toggle('fingers', fingers.matches);
  for (const node of [dialog, sign]) node.classList.toggle('narrow', narrow);
  corner = [innerWidth - 32 * size, 30 * size];
}

const WORDS = {
  waits: 'Waiting for Claude',
  here: 'Claude has joined',
  cut: 'The line is cut. Trying again',
  elsewhere: 'Claude commands in another tab',
};

function draw() {
  if (!dialog) return;
  const state = elsewhere ? 'elsewhere' : cut ? 'cut' : here === 1 ? 'here' : 'waits';
  const look = `claude-dot ${state === 'elsewhere' ? 'cut' : state}`;
  parts.dot.className = parts.signDot.className = look;
  if (parts.words.textContent !== WORDS[state]) parts.words.textContent = WORDS[state];
  sign.ariaLabel = WORDS[state];
  sign.hidden = !on;
  // On a phone there is only room for the name.
  const does = state === 'here' && !sign.classList.contains('narrow') ? (watches ? ' watches' : ' thinks') : '';
  if (parts.signWords.textContent !== `Claude${does}`) parts.signWords.textContent = `Claude${does}`;
  parts.back.hidden = !elsewhere;
  parts.fresh.hidden = elsewhere;
  dialog.classList.toggle('elsewhere', elsewhere);
  parts.line();
  parts.url();
  for (const button of parts.buttons) button.ariaPressed = String(button.textContent === chosen);
}

/** The dialog, and with it the connection: who looks at the line wants it to work. */
export function open() {
  if (!dialog) build();
  if (!on) begin();
  draw();
  if (dialog.open) return;
  dialog.showModal();
  dialog.focus(); // and not the first button: nobody has chosen it
}

/** After a reload, when it was on in this tab. */
export function resume() {
  if (!dialog) build();
  begin();
}
