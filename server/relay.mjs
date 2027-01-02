// Passes messages between a browser tab that runs the game (WebSocket) and a Claude that commands it
// (MCP over Streamable HTTP). It keeps nothing, writes down no message and no address, and connects to nowhere.
// How to put it up, and what it stops: README.md.

import { isUtf8 } from 'node:buffer';
import { createHash } from 'node:crypto';
import { realpathSync } from 'node:fs';
import { createServer } from 'node:http';
import { isIP } from 'node:net';

const KB = 1024;
const MB = 1024 * KB;
const SECOND = 1000;
const MINUTE = 60 * SECOND;

export const LIMITS = Object.freeze({
  // How big
  claudeMessage: 256 * KB, // the longest script anybody writes is a tenth of this
  tabMessage: 3 * MB, // a screenshot of a large window as base64
  firstMessage: 1 * KB, // a key, and nothing else, from somebody who has not shown one yet
  headers: 8 * KB, // Claude sends less than 1 KB
  parts: 100_000, // commas and brackets in one message; 3 MB of nothing else take a tenth of a second to read
  fragments: 1024, // browsers cut 3 MB into a few dozen; each piece costs work
  unsentToTab: 1 * MB, // a tab that leaves this much unread has stopped reading
  memory: 96 * MB, // all half-received messages and unread answers together; the service gets 400 MB
  small: 64 * KB, // the last quarter of that memory is for pieces up to this size, so orders pass while pictures wait

  // How often
  calls: { perSecond: 10, atOnce: 30 }, // for one code; Claude connects with about five calls, then makes one or two a second
  callBytes: { perSecond: 64 * KB, atOnce: 1 * MB }, // for one code; orders are small, a tunnel is not
  tabMessages: { perSecond: 20, atOnce: 60 }, // twice what Claude may ask, so an honest tab never meets it
  tabBytes: { perSecond: 1 * MB, atOnce: 24 * MB }, // for one address; eight screenshots at once, then one every few seconds
  newTabs: { perSecond: 0.5, atOnce: 30 }, // for one address; a reload costs one
  wrongCodes: { perSecond: 0.5, atOnce: 30 }, // for one address; an old Claude asks a few times and gives up

  // How many
  callsAtOnce: 16, // for one code; Claude Code runs up to 10 calls side by side
  tabsPerAddress: 20, // a class room or an office behind one address
  tabs: 1000, // far more players than there are; each costs some 20 KB
  codes: 20000, // with the ones whose tab is closed; the one unused for longest goes first
  addresses: 50000, // remembered for counting; about 10 MB
  sockets: 4096, // every tab, and two calls for each

  // How long
  headersMs: 10 * SECOND, // headers come in one piece, except from somebody who holds the line on purpose
  bodyMs: 20 * SECOND, // 256 KB over a bad phone line
  idleMs: 75 * SECOND, // longer than Caddy keeps an unused connection (30 s), so it never picks one that is just closing
  firstMessageMs: 10 * SECOND,
  floodMs: 10 * SECOND, // a tab that is this far ahead of what it may send is no game
  tabMessageMs: 58 * SECOND, // after that nobody waits for it any more
  pingMs: 25 * SECOND, // routers forget a silent connection after 30 to 60 s
  reloadMs: 25 * SECOND, // the game is back within a few seconds, on a slow line within twenty
  answerMs: 58 * SECOND, // Claude Code gives up after 60 s, and an answer in words is better than that
  readMs: 30 * SECOND, // 3 MB at 1 Mbit/s take 24 s
  goodbyeMs: 2 * SECOND,
  codeLifeMs: 60 * MINUTE, // a lunch break
});

const SAY = {
  closed: "The game's tab is closed. Open it again, the address stays the same.",
  lost: "The game's tab went away in the middle of this call. It may have been carried out or not: look before you send it again.",
  late: 'The game did not answer in time. If its tab is in the background, bring it to the front.',
  rubbish: 'The game gave an answer that cannot be read.',
  restart: 'The connection to the game restarts. Try again in a few seconds.',
  busy: 'Too much is going on here. Try again in a minute.',
  nobody: 'No game has this address. Open the game and copy the line again.',
};

const now = () => performance.now();
const isObject = (value) => typeof value === 'object' && value !== null && !Array.isArray(value);

/** Somebody broke a rule: what a WebSocket is closed with, and what an HTTP request is answered with. */
class Breach extends Error {
  constructor(close, status, message) {
    super(message);
    this.close = close;
    this.status = status;
  }
}

/** So much per second, and so much at once. The last one may overdraw; the next waits until it is paid back. */
class Bucket {
  constructor({ perSecond, atOnce }) {
    this.perSecond = perSecond;
    this.atOnce = atOnce;
    this.left = atOnce;
    this.at = now();
  }

  #refill() {
    const time = now();
    this.left = Math.min(this.atOnce, this.left + ((time - this.at) / SECOND) * this.perSecond);
    this.at = time;
  }

  /** Milliseconds until the next one may come, 0 for now. */
  wait() {
    this.#refill();
    return this.left >= 1 ? 0 : Math.ceil(((1 - this.left) / this.perSecond) * SECOND);
  }

  spend(amount) {
    this.#refill();
    this.left -= amount;
  }

  get full() {
    this.#refill();
    return this.left >= this.atOnce;
  }
}

/** What all half-received messages and unread answers take together. */
class Memory {
  used = 0;

  constructor({ memory, small }) {
    this.most = memory;
    this.small = small;
  }

  has(bytes) {
    return this.used + bytes <= (bytes > this.small ? 0.75 * this.most : this.most);
  }

  take(bytes) {
    if (!this.has(bytes)) return false;
    this.used += bytes;
    return true;
  }

  give(bytes) {
    this.used -= bytes;
  }
}

/** One message as it arrives. Copied into one growing buffer, since a list of tiny pieces costs a hundred times their size. */
class Arriving {
  #bytes = Buffer.alloc(0);
  #length = 0;

  constructor(memory, most, parts) {
    this.memory = memory;
    this.most = most;
    this.parts = parts;
    this.since = now();
  }

  /** Room for so many more bytes, and where they go. */
  room(count) {
    const needed = this.#length + count;
    if (needed > this.most) throw new Breach(1009, 413, 'This message is too long.');
    if (needed > this.#bytes.length) {
      const size = Math.min(this.most, Math.max(needed, 2 * this.#bytes.length, KB));
      if (!this.memory.take(size - this.#bytes.length)) throw new Breach(1013, 503, SAY.busy);
      const larger = Buffer.allocUnsafeSlow(size);
      this.#bytes.copy(larger, 0, 0, this.#length);
      this.#bytes = larger;
    }
    const at = this.#length;
    this.#length = needed;
    return this.#bytes.subarray(at, needed);
  }

  text() {
    const bytes = this.#bytes.subarray(0, this.#length);
    if (!isUtf8(bytes)) throw new Breach(1007, 400, 'This is not UTF-8.');
    let parts = 0;
    for (let i = 0; i < bytes.length; i++) if (bytes[i] === 0x2c || bytes[i] === 0x5b || bytes[i] === 0x7b) parts++; // , [ {
    if (parts > this.parts) throw new Breach(1009, 413, 'This message has too many parts.');
    return bytes.toString('utf8');
  }

  free() {
    this.memory.give(this.#bytes.length);
    this.#bytes = Buffer.alloc(0);
    this.#length = 0;
  }
}

// ---- WebSocket (RFC 6455), the server's side, text only, without extensions ----

const MORE = 0;
const TEXT = 1;
const BINARY = 2;
const CLOSE = 8;
const PING = 9;
const PONG = 10;

const broken = (what) => new Breach(1002, 400, what);

/** Takes bytes as they come and delivers whole messages: text as a string, the others as bytes. */
class FrameReader {
  #head = Buffer.alloc(14);
  #have = 0;
  #need = 2;
  #frame = null; // {opcode, last, left, at, into}
  #control = Buffer.alloc(125);
  #fragments = 0;
  text = null; // the message whose pieces are arriving

  constructor(memory, limits, deliver) {
    this.memory = memory;
    this.limits = limits;
    this.most = limits.firstMessage;
    this.deliver = deliver;
    this.over = false;
  }

  push(chunk) {
    let at = 0;
    while (at < chunk.length && !this.over) {
      if (!this.#frame) {
        this.#head[this.#have++] = chunk[at++];
        if (this.#have === 2) this.#need = this.#headLength();
        if (this.#have < this.#need) continue;
        this.#open();
      } else {
        at += this.#fill(chunk, at);
      }
      if (this.#frame.left === 0) this.#end();
    }
  }

  stop() {
    this.over = true;
    this.text?.free();
    this.text = null;
  }

  #headLength() {
    const [first, second] = this.#head;
    const opcode = first & 0x0f;
    const short = second & 0x7f;
    if (first & 0x70) throw broken('No extension was agreed on.');
    if (!(second & 0x80)) throw broken('A browser masks what it sends.');
    if (opcode === BINARY) throw new Breach(1003, 400, 'Text only.');
    if (opcode >= CLOSE) {
      if (opcode > PONG || !(first & 0x80) || short > 125) throw broken('No such control frame.');
    } else if (opcode > BINARY || (opcode === MORE) !== (this.text !== null)) {
      throw broken('This frame does not belong here.');
    }
    return 6 + (short === 126 ? 2 : short === 127 ? 8 : 0);
  }

  #open() {
    const head = this.#head;
    const opcode = head[0] & 0x0f;
    let left = head[1] & 0x7f;
    if (left === 126) {
      left = head.readUInt16BE(2);
      if (left < 126) throw broken('A length is written as short as it can be.');
    } else if (left === 127) {
      left = Number(head.readBigUInt64BE(2));
      if (left < 65536) throw broken('A length is written as short as it can be.');
    }
    if (left > this.most) throw new Breach(1009, 413, 'This message is too long.');
    if (opcode === TEXT) {
      this.text = new Arriving(this.memory, this.most, this.limits.parts);
      this.#fragments = 0;
    }
    if (opcode < CLOSE && ++this.#fragments > this.limits.fragments) throw new Breach(1008, 400, 'Too many pieces.');
    this.#frame = { opcode, last: (head[0] & 0x80) !== 0, left, done: 0, mask: this.#need - 4 };
  }

  #fill(chunk, at) {
    const frame = this.#frame;
    const count = Math.min(frame.left, chunk.length - at);
    const into = frame.opcode >= CLOSE ? this.#control.subarray(frame.done) : this.text.room(count);
    for (let i = 0; i < count; i++) into[i] = chunk[at + i] ^ this.#head[frame.mask + ((frame.done + i) & 3)];
    frame.done += count;
    frame.left -= count;
    return count;
  }

  #end() {
    const { opcode, last, done } = this.#frame;
    this.#frame = null;
    this.#have = 0;
    this.#need = 2;
    if (opcode >= CLOSE) return this.deliver(opcode, this.#control.subarray(0, done));
    if (!last) return;
    const text = this.text.text();
    this.text.free();
    this.text = null;
    this.deliver(TEXT, text);
  }
}

function frame(opcode, payload) {
  const size = payload.length;
  const head = Buffer.alloc(size < 126 ? 2 : size < 65536 ? 4 : 10);
  head[0] = 0x80 | opcode;
  if (size < 126) {
    head[1] = size;
  } else if (size < 65536) {
    head[1] = 126;
    head.writeUInt16BE(size, 2);
  } else {
    head[1] = 127;
    head.writeBigUInt64BE(BigInt(size), 2);
  }
  return Buffer.concat([head, payload]);
}

function closeFrame(code, reason) {
  const payload = Buffer.alloc(2 + Buffer.byteLength(reason));
  payload.writeUInt16BE(code);
  payload.write(reason, 2);
  return frame(CLOSE, payload);
}

// ---- Codes and addresses ----

/** The code in the address: the first 32 letters of SHA-256(the key as the tab sent it) in base32. */
export function codeOf(key) {
  const letters = 'abcdefghijklmnopqrstuvwxyz234567';
  const digest = createHash('sha256').update(key).digest();
  let code = '';
  for (let bit = 0; bit < 160; bit += 5) {
    code += letters[((digest.readUInt16BE(bit >> 3) >> (11 - (bit & 7))) & 31)];
  }
  return code;
}

/** Who asks, for counting. Only Caddy, on this machine, may say it speaks for somebody else. An IPv6 household counts as one. */
export function addressOf(remote = '', forwarded) {
  const local = ['127.0.0.1', '::1', '::ffff:127.0.0.1'].includes(remote);
  const said = local && forwarded ? forwarded.split(',').at(-1).trim() : remote;
  if (isIP(said) !== 6) return isIP(said) === 4 ? said : 'unknown';
  const whole = new URL(`http://[${said.split('%')[0]}]`).hostname.slice(1, -1);
  const [front, back] = whole.split('::').map((half) => (half ? half.split(':') : []));
  const groups = back ? [...front, ...Array(8 - front.length - back.length).fill('0'), ...back] : front;
  if (groups.slice(0, 5).every((group) => group === '0') && groups[5] === 'ffff') {
    return groups.slice(6).flatMap((group) => [parseInt(group, 16) >> 8, parseInt(group, 16) & 255]).join('.');
  }
  return `${groups.slice(0, 4).join(':')}::/64`;
}

// ---- MCP ----

// 2026-07-28 says with every request which version it speaks. The older ones agree on one with `initialize`.
const MODERN = '2026-07-28';
const LEGACY = ['2025-11-25', '2025-06-18', '2025-03-26', '2024-11-05'];
const META = 'io.modelcontextprotocol/';

// What is passed on to the tab, and in which era it exists.
const METHODS = new Map([
  ['initialize', { legacy: true }],
  ['ping', { legacy: true }],
  ['server/discover', { modern: true }],
  ['tools/list', { legacy: true, modern: true }],
  ['tools/call', { legacy: true, modern: true, named: 'name' }],
  ['resources/list', { legacy: true, modern: true }],
  ['resources/templates/list', { legacy: true, modern: true }],
  ['resources/read', { legacy: true, modern: true, named: 'uri' }],
]);

const PARSE_ERROR = -32700;
const INVALID_REQUEST = -32600;
const NO_METHOD = -32601;
const INVALID_PARAMS = -32602;
const INTERNAL = -32603;
const HEADER_MISMATCH = -32020;
const MISSING_CAPABILITY = -32021;
const UNSUPPORTED_VERSION = -32022;

const MODERN_STATUS = new Map([[NO_METHOD, 404], [HEADER_MISMATCH, 400], [MISSING_CAPABILITY, 400], [UNSUPPORTED_VERSION, 400]]);

const failure = (id, code, message, data) => ({
  jsonrpc: '2.0',
  ...(id !== undefined && { id }),
  error: { code, message, ...(data !== undefined && { data }) },
});

/** A header's value as the client meant it: what is no plain ASCII comes as =?base64?...?=. */
function headerValue(value = '') {
  const packed = /^=\?base64\?([A-Za-z0-9+/]*={0,2})\?=$/.exec(value);
  if (packed) return Buffer.from(packed[1], 'base64').toString('utf8');
  return /^[\x20-\x7e\t]+$/.test(value) ? value : undefined;
}

/**
 * One message from Claude: `{request}`, `{notification}`, or `{refusal: {status, body}}`.
 * The request is put together anew from the fields that are known.
 */
export function readMessage(text, headers) {
  const refuse = (status, id, code, message, data) => ({ refusal: { status, body: failure(id, code, message, data) } });
  let said;
  try {
    said = JSON.parse(text);
  } catch {
    return refuse(400, undefined, PARSE_ERROR, 'This is not JSON.');
  }
  if (!isObject(said) || said.jsonrpc !== '2.0' || typeof said.method !== 'string') {
    return refuse(400, undefined, INVALID_REQUEST, 'One JSON-RPC 2.0 request at a time.');
  }
  const { id, method, params } = said;
  if (id === undefined) return { notification: true };
  if (typeof id !== 'string' && !Number.isSafeInteger(id)) return refuse(400, undefined, INVALID_REQUEST, 'The id is a string or a whole number.');
  if (params !== undefined && !isObject(params)) return refuse(400, id, INVALID_REQUEST, 'params is an object.');

  const meta = isObject(params?._meta) ? params._meta : {};
  const version = meta[`${META}protocolVersion`];
  const header = headers['mcp-protocol-version'];
  const known = METHODS.get(method);
  const unsupported = (requested) => refuse(400, id, UNSUPPORTED_VERSION, 'Unsupported protocol version', { supported: [MODERN, ...LEGACY], requested });
  const mismatch = (name) => refuse(400, id, HEADER_MISMATCH, `Header mismatch: ${name} is missing or differs from the body`);

  const modern = method !== 'initialize' && (version !== undefined || header === MODERN || method === 'server/discover');
  if (modern) {
    if (header === undefined || (version !== undefined && header !== version)) return mismatch('MCP-Protocol-Version');
    if (version === undefined || !isObject(meta[`${META}clientCapabilities`])) {
      return refuse(400, id, INVALID_PARAMS, `_meta needs ${META}protocolVersion and ${META}clientCapabilities.`);
    }
    if (version !== MODERN) return unsupported(version);
    if (headers['mcp-method'] !== method) return mismatch('Mcp-Method');
  } else if (method !== 'initialize' && header !== undefined && !LEGACY.includes(header)) {
    return unsupported(header);
  }
  if (!known?.[modern ? 'modern' : 'legacy']) return refuse(modern ? 404 : 200, id, NO_METHOD, 'Method not found');
  if (known.named) {
    const name = params?.[known.named];
    if (typeof name !== 'string') return refuse(modern ? 400 : 200, id, INVALID_PARAMS, `params.${known.named} is missing.`);
    if (modern && headerValue(headers['mcp-name']) !== name) return mismatch('Mcp-Name');
  }
  return { request: { id, method, params, modern } };
}

/**
 * What Claude reads when the game cannot answer. What the model asked for gets the words with a 200, since of a 5xx it
 * sees only the number. The rest Claude Code asks while it connects, and after a 503 it tries three times more.
 */
function trouble({ id, method, modern }, text) {
  if (method !== 'tools/call') return { status: METHODS.get(method).named ? 200 : 503, body: failure(id, INTERNAL, text) };
  const result = { ...(modern && { resultType: 'complete' }), content: [{ type: 'text', text }], isError: true };
  return { status: 200, body: { jsonrpc: '2.0', id, result } };
}

/** The tab's answer, put together anew, or null when it is none. */
function readAnswer(said, { id, modern }) {
  if (!isObject(said) || said.jsonrpc !== '2.0' || said.id !== id) return null;
  const { result, error } = said;
  if (isObject(result) && error === undefined) return { status: 200, body: { jsonrpc: '2.0', id, result } };
  if (result !== undefined || !isObject(error) || !Number.isInteger(error.code) || typeof error.message !== 'string') return null;
  return { status: (modern && MODERN_STATUS.get(error.code)) || 200, body: failure(id, error.code, error.message, error.data) };
}

/** As JSON, or null for what is nested too deeply to be written. */
function toJson(value) {
  try {
    return JSON.stringify(value);
  } catch {
    return null;
  }
}

// ---- The program ----

/**
 * A game is a code with or without a tab. Its calls are in `open` from the first header until Claude has read the
 * answer. A call with a `request` and no `tab` waits for one; with a `tab` it waits for that tab's answer.
 */
export function createRelay({ origins, publicUrl, limits = LIMITS, log = () => {} }) {
  const games = new Map(); // code -> game, the longest unused first
  const tabs = new Set();
  const addresses = new Map(); // address -> {tabs, newTabs, wrongCodes, bytes}
  const memory = new Memory(limits);
  const startedAt = now();
  const counted = { calls: 0, mostTabs: 0 };
  let numbers = 0;
  let stopping = false;

  function addressFor(req) {
    const name = addressOf(req.socket.remoteAddress, req.headers['x-forwarded-for']);
    let address = addresses.get(name);
    if (!address) {
      if (addresses.size >= limits.addresses) forgetAddresses(() => true);
      address = { tabs: 0, newTabs: new Bucket(limits.newTabs), wrongCodes: new Bucket(limits.wrongCodes), bytes: new Bucket(limits.tabBytes) };
      addresses.set(name, address);
    }
    return address;
  }

  function forgetAddresses(which) {
    for (const [name, address] of addresses) if (address.tabs === 0 && which(address)) addresses.delete(name);
  }

  // ---- Games and their calls ----

  function newGame(code) {
    if (games.size >= limits.codes) {
      for (const [old, game] of games) {
        if (game.tab || game.open.size) continue;
        clearTimeout(game.reload);
        games.delete(old);
        break;
      }
    }
    const game = { code, tab: null, seen: false, reload: null, open: new Map(), usedAt: now(), calls: new Bucket(limits.calls), bytes: new Bucket(limits.callBytes) };
    games.set(code, game);
    return game;
  }

  /** Calls wait so long for a tab; then they are told. */
  function waitForTab(game, ms) {
    game.reload = setTimeout(() => {
      game.reload = null;
      if (!game.seen) games.delete(game.code);
      for (const call of game.open.values()) {
        if (!call.request || call.tab) continue;
        settle(call, game.seen ? trouble(call.request, SAY.closed) : { status: 404, body: failure(call.request.id, INTERNAL, SAY.nobody) });
      }
    }, ms);
  }

  /** Right after a start no tab is back yet, so a code nobody knows may still be a good one. */
  function gameFor(code) {
    const left = startedAt + limits.reloadMs - now();
    if (games.has(code) || left <= 0) return games.get(code);
    const game = newGame(code);
    waitForTab(game, left);
    return game;
  }

  function pass(game, call) {
    const { id, method, params } = call.request;
    if (game.tab) {
      const text = toJson({ id: call.number, msg: { jsonrpc: '2.0', id, method, params } });
      if (text === null) return settle(call, { status: 400, body: failure(id, INVALID_REQUEST, 'This is nested too deeply.') });
      call.tab = game.tab;
      write(game.tab, text);
    } else if (!game.reload) {
      settle(call, trouble(call.request, SAY.closed));
    }
  }

  function settle(call, answer) {
    clearTimeout(call.timer);
    let json = toJson(answer.body);
    if (json === null || !memory.has(json.length)) {
      answer = trouble(call.request, json === null ? SAY.rubbish : SAY.busy);
      json = toJson(answer.body);
    }
    call.request = null;
    call.tab = null;
    send(call.res, answer.status, json);
  }

  // ---- Claude's side ----

  function send(res, status, json, headers = {}) {
    if (res.destroyed) return;
    const bytes = Buffer.from(json);
    if (!memory.take(bytes.length)) return res.destroy();
    const slow = setTimeout(() => res.destroy(), limits.readMs);
    res.once('close', () => {
      clearTimeout(slow);
      memory.give(bytes.length);
    });
    res.writeHead(status, {
      'Content-Type': 'application/json',
      'Content-Length': bytes.length,
      'Cache-Control': 'no-store',
      'X-Content-Type-Options': 'nosniff',
      ...headers,
    });
    res.end(bytes);
  }

  const refuse = (res, status, message, headers) => send(res, status, JSON.stringify(failure(undefined, INVALID_REQUEST, message)), headers);

  function fromClaude(req, res, code) {
    if (req.headers.origin !== undefined) return refuse(res, 403, 'Not from a web page.');
    if (req.method !== 'POST') return refuse(res, 405, 'This address is for Claude, not for a browser.', { Allow: 'POST' });
    const game = gameFor(code);
    if (!game) {
      // Only wrong codes are held back: everybody's claude.ai comes from the same few addresses.
      const { wrongCodes } = addressFor(req);
      const wait = wrongCodes.wait();
      if (wait) return refuse(res, 429, SAY.nobody, { 'Retry-After': Math.ceil(wait / SECOND) });
      wrongCodes.spend(1);
      return refuse(res, 404, SAY.nobody);
    }
    game.usedAt = now();
    const wait = Math.max(game.calls.wait(), game.bytes.wait());
    if (wait || game.open.size >= limits.callsAtOnce) {
      return refuse(res, 429, 'Too many calls at once. Wait a second.', { 'Retry-After': Math.max(1, Math.ceil(wait / SECOND)) });
    }
    game.calls.spend(1);
    if (!/^application\/json\s*(;|$)/i.test(req.headers['content-type'] ?? '')) return refuse(res, 415, 'Send application/json.');
    if (req.headers['content-encoding'] !== undefined) return refuse(res, 415, 'Send it uncompressed.');
    if (!/application\/(json|\*)|\*\/\*/i.test(req.headers.accept ?? '*/*')) return refuse(res, 406, 'The answer is application/json.');

    const call = { number: ++numbers, res, request: null, tab: null, timer: null };
    const body = new Arriving(memory, limits.claudeMessage, limits.parts);
    game.open.set(call.number, call);
    res.once('close', () => {
      body.free();
      clearTimeout(call.timer);
      game.open.delete(call.number);
      if (call.tab) write(call.tab, JSON.stringify({ id: call.number, gone: true }));
    });
    const take = (chunk) => {
      try {
        body.room(chunk.length).set(chunk);
      } catch (error) {
        giveUp(error);
      }
    };
    const giveUp = (error) => {
      req.off('data', take).off('end', done).resume();
      if (!(error instanceof Breach)) throw error;
      refuse(res, error.status, error.message);
    };
    const done = () => {
      try {
        const text = body.text();
        game.bytes.spend(text.length);
        body.free();
        const { request, refusal } = readMessage(text, req.headers);
        if (refusal) return send(res, refusal.status, JSON.stringify(refusal.body));
        if (!request) return res.writeHead(202).end();
        call.request = request;
        call.timer = setTimeout(() => {
          const { tab } = call;
          settle(call, trouble(request, tab ? SAY.late : SAY.closed));
          if (tab) write(tab, JSON.stringify({ id: call.number, gone: true }));
        }, limits.answerMs);
        counted.calls++;
        if (stopping) return settle(call, trouble(request, SAY.restart));
        pass(game, call);
      } catch (error) {
        giveUp(error);
      }
    };
    req.on('data', take).on('end', done);
  }

  // ---- The tab's side ----

  function write(tab, text, opcode = TEXT) {
    if (tab.over) return;
    if (tab.socket.writableLength > limits.unsentToTab) return drop(tab);
    tab.socket.write(frame(opcode, Buffer.from(text)));
  }

  /** Without a goodbye, for who would not read it. */
  function drop(tab) {
    leave(tab);
    tab.socket.destroy();
  }

  function fromTab(req, socket, head) {
    socket.on('error', () => {});
    const turnAway = (status, header = '') => {
      socket.write(`HTTP/1.1 ${status}\r\n${header}Connection: close\r\nContent-Length: 0\r\n\r\n`);
      socket.destroySoon();
    };
    if (req.url !== '/claude/tab' || req.method !== 'GET') return turnAway('404 Not Found');
    if (!origins.includes(req.headers.origin)) return turnAway('403 Forbidden');
    if (req.headers.upgrade?.toLowerCase() !== 'websocket') return turnAway('400 Bad Request');
    if (req.headers['sec-websocket-version'] !== '13') return turnAway('426 Upgrade Required', 'Sec-WebSocket-Version: 13\r\n');
    const nonce = req.headers['sec-websocket-key'] ?? '';
    if (!/^[A-Za-z0-9+/]{22}==$/.test(nonce)) return turnAway('400 Bad Request');
    const accept = createHash('sha1').update(`${nonce}258EAFA5-E914-47DA-95CA-C5AB0DC85B11`).digest('base64');
    socket.setTimeout(0);
    socket.setNoDelay(true);
    socket.write(`HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: ${accept}\r\n\r\n`);

    const address = addressFor(req);
    const tab = { socket, address, game: null, over: false, alive: true, paused: null, first: null, messages: new Bucket(limits.tabMessages), reader: null };
    tab.reader = new FrameReader(memory, limits, (opcode, payload) => hear(tab, opcode, payload));
    tabs.add(tab);
    address.tabs++;
    counted.mostTabs = Math.max(counted.mostTabs, tabs.size);
    socket.on('data', (chunk) => read(tab, chunk));
    socket.on('end', () => socket.destroySoon());
    socket.on('close', () => leave(tab));

    if (stopping) return close(tab, 1012, 'The server restarts.');
    if (tabs.size > limits.tabs) return close(tab, 4003, 'Too many games at once.');
    if (address.tabs > limits.tabsPerAddress || address.newTabs.wait()) return close(tab, 4002, 'Too many games from your address.');
    address.newTabs.spend(1);
    tab.first = setTimeout(() => close(tab, 1008, 'No key came.'), limits.firstMessageMs);
    if (head.length) read(tab, head);
  }

  function read(tab, chunk) {
    if (tab.over) return;
    tab.alive = true;
    tab.address.bytes.spend(chunk.length);
    try {
      tab.reader.push(chunk);
    } catch (error) {
      if (!(error instanceof Breach)) throw error;
      return close(tab, error.close, error.message);
    }
    // Who sends too much is read more slowly, and TCP tells them so.
    const own = tab.messages.wait();
    const wait = Math.max(own, tab.address.bytes.wait());
    if (!wait || tab.over) return;
    if (own > limits.floodMs) return close(tab, 1008, 'Too many messages.');
    tab.socket.pause();
    tab.paused = setTimeout(() => {
      tab.paused = null;
      tab.socket.resume();
    }, wait);
  }

  function hear(tab, opcode, payload) {
    tab.messages.spend(1);
    if (opcode === PING) return write(tab, payload, PONG);
    if (opcode === CLOSE) return close(tab, 1000, '');
    if (opcode !== TEXT) return;
    let said = null;
    try {
      said = JSON.parse(payload);
    } catch {}
    if (!tab.game) return greet(tab, said?.key);
    if (!isObject(said) || !Number.isSafeInteger(said.id)) return close(tab, 1008, 'This is no answer.');
    const call = tab.game.open.get(said.id);
    if (call?.tab !== tab) return; // Claude had gone, or nobody asked
    settle(call, readAnswer(said.msg, call.request) ?? trouble(call.request, SAY.rubbish));
  }

  function greet(tab, key) {
    if (typeof key !== 'string' || !/^[A-Za-z0-9_-]{43,128}$/.test(key)) return close(tab, 1008, 'The first message is the key.');
    clearTimeout(tab.first);
    const code = codeOf(key);
    const game = games.get(code) ?? newGame(code);
    const before = game.tab;
    clearTimeout(game.reload);
    Object.assign(game, { tab, seen: true, reload: null });
    tab.game = game;
    tab.reader.most = limits.tabMessage;
    if (before) close(before, 4001, 'Another tab took over.');
    write(tab, JSON.stringify({ code, url: `${publicUrl}/claude/${code}` }));
    for (const call of game.open.values()) if (call.request && !call.tab) pass(game, call);
  }

  function close(tab, code, reason) {
    if (tab.over) return;
    leave(tab);
    tab.socket.end(closeFrame(code, reason));
    tab.socket.resume();
    setTimeout(() => tab.socket.destroy(), limits.goodbyeMs).unref();
  }

  /** The tab no longer counts. An order it had may or may not be carried out; a mere question is asked again. */
  function leave(tab) {
    if (tab.over) return;
    tab.over = true;
    tab.reader.stop();
    tabs.delete(tab);
    tab.address.tabs--;
    clearTimeout(tab.first);
    clearTimeout(tab.paused);
    const { game } = tab;
    if (!game) return;
    if (game.tab === tab) {
      game.tab = null;
      game.usedAt = now();
      games.delete(game.code);
      games.set(game.code, game);
      waitForTab(game, limits.reloadMs);
    }
    for (const call of game.open.values()) {
      if (call.tab !== tab) continue;
      if (call.request.method === 'tools/call') settle(call, trouble(call.request, SAY.lost));
      else call.tab = null;
    }
  }

  // ---- Running ----

  const server = createServer(
    {
      maxHeaderSize: limits.headers,
      headersTimeout: limits.headersMs,
      requestTimeout: limits.bodyMs,
      keepAliveTimeout: limits.idleMs,
      connectionsCheckingInterval: Math.min(5 * SECOND, limits.headersMs / 2),
    },
    (req, res) => {
      if (req.url === '/claude/health' && req.method === 'GET') return res.writeHead(200, { 'Content-Type': 'text/plain' }).end('ok');
      const code = /^\/claude\/([a-z2-7]{32})$/.exec(req.url)?.[1];
      if (code) fromClaude(req, res, code);
      else refuse(res, 404, SAY.nobody);
    },
  );
  server.maxConnections = limits.sockets;
  server.on('upgrade', fromTab);

  const timers = [
    setInterval(() => {
      for (const tab of tabs) {
        const { text } = tab.reader;
        if (text && now() - text.since > limits.tabMessageMs) {
          close(tab, 1008, 'This message takes too long.');
        } else if (tab.alive || tab.paused) {
          tab.alive = false;
          write(tab, '', PING);
        } else {
          drop(tab);
        }
      }
    }, limits.pingMs),
    setInterval(() => {
      for (const [code, game] of games) {
        if (!game.tab && !game.open.size && now() - game.usedAt > limits.codeLifeMs) games.delete(code);
      }
      forgetAddresses(({ newTabs, wrongCodes, bytes }) => newTabs.full && wrongCodes.full && bytes.full);
    }, Math.min(MINUTE, limits.codeLifeMs)),
    setInterval(() => {
      log(`tabs ${tabs.size} (at most ${counted.mostTabs}), calls ${counted.calls}`);
      Object.assign(counted, { calls: 0, mostTabs: tabs.size });
    }, 60 * MINUTE),
  ];

  return {
    /** Listens on this machine only; the world comes in through Caddy. */
    start: (port) =>
      new Promise((resolve, reject) => {
        server.once('error', reject);
        server.listen(port, '127.0.0.1', () => resolve(server.address().port));
      }),

    /** Answers who waits, tells every tab, and closes. */
    stop() {
      stopping = true;
      timers.forEach(clearInterval);
      for (const tab of tabs) close(tab, 1012, 'The server restarts.');
      for (const game of games.values()) {
        clearTimeout(game.reload);
        for (const call of game.open.values()) if (call.request) settle(call, trouble(call.request, SAY.restart));
      }
      setTimeout(() => server.closeAllConnections(), limits.goodbyeMs).unref();
      return new Promise((resolve) => server.close(resolve));
    },

    /** For tests: what is held right now. */
    held: () => ({ tabs: tabs.size, codes: games.size, memory: memory.used, addresses: addresses.size }),
  };
}

if (import.meta.filename === realpathSync(process.argv[1] ?? '.')) {
  const { ORIGINS, PUBLIC_URL, PORT } = process.env;
  const log = (line) => console.log(line);
  const relay = createRelay({
    origins: (ORIGINS ?? 'https://clawedcommand.com,http://localhost:8000,http://127.0.0.1:8000').split(',').map((origin) => origin.trim()),
    publicUrl: (PUBLIC_URL ?? 'https://clawedcommand.com').replace(/\/+$/, ''),
    log,
  });
  // Where it broke, without the error's words: they may quote a message.
  process.on('uncaughtException', (error) => {
    log(`broke: ${error?.name} ${String(error?.stack).split('\n').filter((line) => /^\s+at /.test(line)).slice(0, 6).join('')}`);
    process.exit(1);
  });
  for (const signal of ['SIGTERM', 'SIGINT']) {
    process.once(signal, async () => {
      await relay.stop();
      log('stopped');
      process.exit(0);
    });
  }
  relay.start(Number(PORT ?? 8790)).then(
    (port) => log(`started on 127.0.0.1:${port}`),
    (error) => {
      log(`cannot start: ${error.code}`);
      process.exit(1);
    },
  );
}
