// node --test server/*.test.mjs        FUZZ_SECONDS=600 keeps the last test going for ten minutes
import assert from 'node:assert/strict';
import { randomBytes, randomInt } from 'node:crypto';
import http from 'node:http';
import net from 'node:net';
import test from 'node:test';
import { setTimeout as sleep } from 'node:timers/promises';

import { answer, openTab } from './fake_tab.mjs';
import { LIMITS, addressOf, createRelay } from './relay.mjs';

const ORIGIN = 'http://localhost:8000';
const MODERN = '2026-07-28';
const KEY = 'A'.repeat(43);
const CODE_OF_KEY = 'b4ahhbnw7hklp3vsosdall7bvgckbi57'; // made with Python's hashlib and base64

/** A relay with its limits changed, which ends with the test. */
async function relayFor(t, limits = {}) {
  const relay = createRelay({ origins: [ORIGIN], publicUrl: 'https://game.test', limits: { ...LIMITS, reloadMs: 150, goodbyeMs: 100, ...limits } });
  const port = await relay.start(0);
  await sleep((limits.reloadMs ?? 150) + 5); // right after a start every code may be a good one
  t.after(() => relay.stop());
  const tab = (options) => {
    const opened = openTab(`ws://127.0.0.1:${port}/claude/tab`, options);
    t.after(() => opened.socket.close());
    return opened;
  };
  const at = async (opened) => `http://127.0.0.1:${port}/claude/${(await opened.open).code}`;
  return { relay, port, tab, at };
}

const meta = { 'io.modelcontextprotocol/protocolVersion': MODERN, 'io.modelcontextprotocol/clientCapabilities': {} };
const legacy = (method, params, id = 1) => ({ headers: {}, body: { jsonrpc: '2.0', id, method, params } });
const modern = (method, params = {}, id = 1) => ({
  headers: { 'mcp-protocol-version': MODERN, 'mcp-method': method, ...((params.name ?? params.uri) && { 'mcp-name': params.name ?? params.uri }) },
  body: { jsonrpc: '2.0', id, method, params: { ...params, _meta: meta } },
});

async function post(url, { headers = {}, body }, options = {}) {
  const response = await fetch(url, {
    method: 'POST',
    headers: { 'content-type': 'application/json', accept: 'application/json, text/event-stream', ...headers },
    body: typeof body === 'string' ? body : JSON.stringify(body),
    ...options,
  });
  const text = await response.text();
  return { status: response.status, said: text ? JSON.parse(text) : null };
}
const words = ({ said }) => said.error?.message ?? said.result.content[0].text;

/** A WebSocket client that can break every rule. */
async function rawTab(port, { key = KEY } = {}) {
  const socket = net.connect(port, '127.0.0.1');
  socket.on('error', () => {});
  let heard = Buffer.alloc(0);
  socket.on('data', (chunk) => (heard = Buffer.concat([heard, chunk])));
  const ended = new Promise((resolve) => socket.on('close', () => resolve('let go')));
  socket.write(
    `GET /claude/tab HTTP/1.1\r\nHost: x\r\nOrigin: ${ORIGIN}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Key: ${randomBytes(16).toString('base64')}\r\n\r\n`,
  );
  while (!heard.includes('\r\n\r\n')) await sleep(1);
  if (key) {
    socket.write(masked(1, JSON.stringify({ key })));
    while (!heard.includes('"url"')) await sleep(1);
  }
  heard = Buffer.alloc(0);
  return {
    socket,
    ended,
    /** The code it was closed with. */
    async closed() {
      await ended;
      const at = heard.lastIndexOf(0x88);
      return at < 0 ? null : heard.readUInt16BE(at + 2);
    },
  };
}

function masked(opcode, payload, { last = true, mask = randomBytes(4), bits = 0 } = {}) {
  const bytes = Buffer.from(payload);
  const long = bytes.length < 126 ? 0 : bytes.length < 65536 ? 2 : 8;
  const head = Buffer.alloc(2 + long);
  head[0] = (last ? 0x80 : 0) | bits | opcode;
  head[1] = 0x80 | (long === 0 ? bytes.length : long === 2 ? 126 : 127);
  if (long === 2) head.writeUInt16BE(bytes.length, 2);
  if (long === 8) head.writeBigUInt64BE(BigInt(bytes.length), 2);
  return Buffer.concat([head, mask, bytes.map((byte, i) => byte ^ mask[i & 3])]);
}

test('Claude reaches the tab in both eras, and the tab gets only the known fields', async (t) => {
  const { tab, at } = await relayFor(t);
  const heard = [];
  const url = await at(tab({ hear: (msg) => heard.push(msg) && answer(msg) }));

  const hello = await post(url, legacy('initialize', { protocolVersion: '2025-11-25', capabilities: {} }));
  assert.equal(hello.status, 200);
  assert.equal(hello.said.result.protocolVersion, '2025-11-25');
  assert.deepEqual(await post(url, { body: { jsonrpc: '2.0', method: 'notifications/initialized' } }), { status: 202, said: null });

  const call = modern('tools/call', { name: 'command', arguments: { orders: [{}, {}] } }, 'seven');
  const done = await post(url, { ...call, body: { ...call.body, extra: 1 } });
  assert.equal(done.said.id, 'seven');
  assert.equal(done.said.result.resultType, 'complete');
  assert.equal(words(done), '{"done":2}');
  assert.deepEqual(heard.map(({ method }) => method), ['initialize', 'tools/call']);
  assert.deepEqual(heard[1], call.body);
});

test('the address comes from the key alone, and a second tab with the key takes over', async (t) => {
  const { tab, at } = await relayFor(t);
  const first = tab({ key: KEY, hear: () => undefined });
  const url = await at(first);
  assert.deepEqual(await first.open, { code: CODE_OF_KEY, url: `https://game.test/claude/${CODE_OF_KEY}` });
  const inTheMiddle = post(url, legacy('tools/call', { name: 'observe' }));
  const question = post(url, legacy('tools/list'));
  await sleep(50);
  const second = tab({ key: KEY });
  assert.equal(await at(second), url);
  assert.equal((await first.closed).code, 4001);
  assert.match(words(await inTheMiddle), /in the middle of this call/); // an order is not given twice
  assert.equal((await question).said.result.tools.length, 4); // a question is asked again
});

test('a call waits while the tab reloads, and is told when it does not come back', async (t) => {
  const { tab, at } = await relayFor(t, { reloadMs: 400 });
  const first = tab();
  const url = await at(first);
  first.socket.close();
  await first.closed;
  const waiting = post(url, modern('tools/call', { name: 'observe' }));
  await sleep(100);
  const second = tab({ key: first.key });
  assert.match(words(await waiting), /Hisser/);

  second.socket.close();
  await second.closed;
  const closed = "The game's tab is closed. Open it again, the address stays the same.";
  for (const round of ['waits', 'is told at once']) {
    const told = await post(url, modern('tools/call', { name: 'observe' }));
    assert.deepEqual([told.status, told.said.result.isError, told.said.result.resultType, words(told)], [200, true, 'complete', closed], round);
  }
  assert.equal((await post(url, legacy('tools/call', { name: 'observe' }))).said.result.resultType, undefined);
  const connecting = await post(url, modern('server/discover'));
  assert.deepEqual([connecting.status, words(connecting)], [503, closed]);
});

test('a code nobody knows waits only right after a start', async (t) => {
  const relay = createRelay({ origins: [ORIGIN], publicUrl: '', limits: { ...LIMITS, reloadMs: 300 } });
  const port = await relay.start(0);
  t.after(() => relay.stop());
  const early = post(`http://127.0.0.1:${port}/claude/${CODE_OF_KEY}`, legacy('tools/list'));
  const wrong = post(`http://127.0.0.1:${port}/claude/${'a'.repeat(32)}`, legacy('tools/list'));
  await sleep(50);
  const back = openTab(`ws://127.0.0.1:${port}/claude/tab`, { key: KEY });
  t.after(() => back.socket.close());
  assert.equal((await early).said.result.tools.length, 4);
  assert.equal((await wrong).status, 404);
});

test('the tab hears when Claude hangs up, and Claude hears when the tab is too slow', async (t) => {
  const { tab, at } = await relayFor(t, { answerMs: 200 });
  const opened = tab({ hear: () => undefined });
  const url = await at(opened);
  const hangUp = new AbortController();
  const given = post(url, legacy('tools/call', { name: 'observe' }), { signal: hangUp.signal });
  await sleep(50);
  hangUp.abort();
  await assert.rejects(given);
  await sleep(50);
  assert.equal(opened.gone.length, 1);
  assert.match(words(await post(url, legacy('tools/call', { name: 'observe' }))), /did not answer in time/);
  await sleep(20);
  assert.equal(opened.gone.length, 2);
});

test('what is not in order is refused in the words of the protocol', async (t) => {
  const { tab, at } = await relayFor(t);
  const heard = [];
  const url = await at(tab({ hear: (msg) => heard.push(msg) && answer(msg) }));
  const observe = modern('tools/call', { name: 'observe' });
  const without = (name) => ({ ...observe, headers: { ...observe.headers, [name]: undefined } });
  const withHeader = (name, value) => ({ ...observe, headers: { ...observe.headers, [name]: value } });
  const drop = ({ headers = {}, body }) => ({ headers: Object.fromEntries(Object.entries(headers).filter(([, value]) => value !== undefined)), body });
  for (const [what, message, wanted, code] of [
    ['a page', withHeader('origin', ORIGIN), 403, -32600],
    ['no JSON', { body: '{' }, 400, -32700],
    ['nested without end', { body: '['.repeat(100_000) }, 400, -32700],
    ['a batch', { body: [observe.body] }, 400, -32600],
    ['no id', { body: { ...observe.body, id: null } }, 400, -32600],
    ['an answer', { body: { jsonrpc: '2.0', id: 1, result: {} } }, 400, -32600],
    ['params as a list', legacy('tools/call', ['observe']), 400, -32600],
    ['no version header', without('mcp-protocol-version'), 400, -32020],
    ['another version in the header', withHeader('mcp-protocol-version', '2025-11-25'), 400, -32020],
    ['no method header', without('mcp-method'), 400, -32020],
    ['another tool in the header', withHeader('mcp-name', 'command'), 400, -32020],
    ['no capabilities', { ...observe, body: { ...observe.body, params: { name: 'observe', _meta: { ...meta, 'io.modelcontextprotocol/clientCapabilities': undefined } } } }, 400, -32602],
    ['a version to come', { headers: { ...observe.headers, 'mcp-protocol-version': '2030-01-01' }, body: { ...observe.body, params: { _meta: { ...meta, 'io.modelcontextprotocol/protocolVersion': '2030-01-01' } } } }, 400, -32022],
    ['an unknown older version', { ...legacy('tools/list'), headers: { 'mcp-protocol-version': '2020-01-01' } }, 400, -32022],
    ['a method that is not passed on', modern('prompts/list'), 404, -32601],
    ['the same in the older era', legacy('prompts/list'), 200, -32601],
    ['a method by the name of a built-in', legacy('__proto__'), 200, -32601],
    ['another type', withHeader('content-type', 'text/plain'), 415, -32600],
    ['compressed', withHeader('content-encoding', 'gzip'), 415, -32600],
  ]) {
    const { status, said } = await post(url, drop(message));
    assert.deepEqual({ what, status, code: said.error.code }, { what, status: wanted, code });
  }
  assert.equal(heard.length, 0);
  assert.match(words(await post(url, withHeader('mcp-name', `=?base64?${Buffer.from('observe').toString('base64')}?=`))), /Hisser/);
  for (const method of ['GET', 'DELETE', 'PUT']) assert.equal((await fetch(url, { method })).status, 405);
});

test('a tab that answers rubbish reaches nobody but its own Claude', async (t) => {
  const { tab, at } = await relayFor(t);
  let reply;
  const url = await at(tab({ hear: (msg) => reply(msg) }));
  const good = { jsonrpc: '2.0', id: 1, result: { content: [] } };
  let deep = {};
  for (let i = 0; i < 3000; i++) deep = { deep };
  for (const rubbish of [7, 'x', [], {}, { ...good, id: 2 }, { ...good, jsonrpc: '1.0' }, { ...good, result: 'x' }, { ...good, error: {} }, { jsonrpc: '2.0', id: 1, error: { code: 'x', message: 'y' } }]) {
    reply = () => rubbish;
    const { status, said } = await post(url, legacy('tools/call', { name: 'observe' }));
    assert.deepEqual([status, said.result.isError], [200, true], JSON.stringify(rubbish));
  }
  reply = () => ({ ...good, extra: 1, result: JSON.parse('{"__proto__":{"isError":true},"content":[]}') });
  const { said } = await post(url, legacy('tools/call', { name: 'observe' }));
  assert.deepEqual([Object.keys(said), said.result.isError], [['jsonrpc', 'id', 'result'], undefined]);
  reply = ({ id }) => ({ jsonrpc: '2.0', id, error: { code: -32601, message: 'no' } });
  assert.equal((await post(url, modern('resources/list'))).status, 404);
});

test('only the site itself may open a tab', async (t) => {
  const { tab, port } = await relayFor(t);
  for (const origin of ['https://evil.example', 'http://localhost:8001', 'null', `${ORIGIN}.evil.example`]) {
    assert.equal((await tab({ origin }).closed).code, 1006, origin);
  }
  const asked = http.get({ port, path: '/claude/tab', headers: { Connection: 'Upgrade', Upgrade: 'websocket' } });
  const [refused] = await new Promise((resolve) => asked.on('response', (...all) => resolve(all)));
  assert.equal(refused.statusCode, 403);
});

test('the limits hold, and a right code goes through where wrong ones are held back', async (t) => {
  const { tab, at, port } = await relayFor(t, { tabsPerAddress: 2, callsAtOnce: 3, calls: { perSecond: 1, atOnce: 12 }, wrongCodes: { perSecond: 0.1, atOnce: 3 } });
  const url = await at(tab({ hear: async (msg) => (await sleep(100), answer(msg)) }));
  const status = async (...all) => (await post(...all)).status;
  const ask = legacy('tools/call', { name: 'observe' });

  assert.equal(await status(url, { body: { ...ask.body, params: { name: 'observe', text: 'x'.repeat(LIMITS.claudeMessage) } } }), 413);
  assert.deepEqual((await Promise.all([1, 2, 3, 4].map(() => status(url, ask)))).sort(), [200, 200, 200, 429]);

  const wrong = `http://127.0.0.1:${port}/claude/${'b'.repeat(32)}`;
  for (const wanted of [404, 404, 404, 429]) assert.equal(await status(wrong, ask), wanted);
  assert.equal(await status(url, ask), 200);

  let passed = 0;
  while ((await status(url, legacy('ping'))) === 200) passed++;
  assert.ok(passed >= 6 && passed <= 8, `${passed} more calls passed`);

  const second = tab();
  await second.open;
  assert.equal((await tab().closed).code, 4002);
});

test('broken frames close the tab with the code that says why', async (t) => {
  const { port, relay } = await relayFor(t, { firstMessageMs: 600 });
  const key = JSON.stringify({ key: KEY });
  for (const [what, bytes, code, options] of [
    ['a good goodbye', masked(8, Buffer.from([3, 232])), 1000],
    ['unmasked', Buffer.from([0x81, 2, 0x7b, 0x7d]), 1002],
    ['a reserved bit, as compression has', masked(1, '{}', { bits: 0x40 }), 1002],
    ['an unknown kind', masked(3, ''), 1002],
    ['binary', masked(2, '{}'), 1003],
    ['a piece of nothing', masked(0, '{}'), 1002],
    ['a message within another', Buffer.concat([masked(1, '{', { last: false }), masked(1, '{}')]), 1002],
    ['a ping in pieces', masked(9, '', { last: false }), 1002],
    ['a long ping', masked(9, 'x'.repeat(126)), 1002],
    ['a length longer than it need be', Buffer.from([0x81, 0xfe, 0, 2, 0, 0, 0, 0, 0x7b, 0x7d]), 1002],
    ['too long', Buffer.from([0x81, 0xff, 0, 0, 0, 0, 0, 0x40, 0, 0, 0, 0, 0, 0]), 1009],
    ['longer than any number', Buffer.from([0x81, 0xff, ...Array(8).fill(255), 0, 0, 0, 0]), 1009],
    ['too long in pieces', Buffer.concat([masked(1, 'x'.repeat(2 ** 21), { last: false }), masked(0, 'x'.repeat(2 ** 21))]), 1009],
    ['too many pieces', Buffer.concat([masked(1, '', { last: false }), ...Array(1100).fill(masked(0, '', { last: false }))]), 1008],
    ['nothing but commas', masked(1, `[${'1,'.repeat(100_001)}1]`), 1009],
    ['no UTF-8', masked(1, Buffer.from([0xff])), 1007],
    ['no JSON', masked(1, '{'), 1008],
    ['no answer', masked(1, '[]'), 1008],
    ['a flood', Buffer.concat(Array(2000).fill(masked(9, ''))), 1008],
    ['a short key', masked(1, '{"key":"abc"}'), 1008, { key: null }],
    ['a long first message', masked(1, 'x'.repeat(2000)), 1009, { key: null }],
    ['no key at all', '', 1008, { key: null }],
  ]) {
    const raw = await rawTab(port, options);
    raw.socket.write(bytes);
    assert.equal(await raw.closed(), code, what);
  }
  // In order, though odd: byte by byte, in pieces, with a ping in between.
  const raw = await rawTab(port, { key: null });
  for (const byte of Buffer.concat([masked(1, key.slice(0, 9), { last: false }), masked(9, 'x'), masked(0, key.slice(9))])) {
    raw.socket.write(Buffer.from([byte]));
    await sleep(0);
  }
  while (!raw.socket.destroyed && relay.held().codes === 0) await sleep(5);
  await sleep(150);
  assert.equal(raw.socket.destroyed, false);
});

test('who reads or writes too slowly is let go, and a silent tab too', async (t) => {
  const { tab, at, port, relay } = await relayFor(t, { readMs: 300, headersMs: 300, bodyMs: 400, tabMessageMs: 100, pingMs: 150 });
  const url = await at(tab());
  const line = (text) => {
    const socket = net.connect(port, '127.0.0.1');
    socket.on('error', () => {});
    socket.write(text);
    return { socket, ended: new Promise((resolve) => socket.on('close', () => resolve('let go'))) };
  };
  const late = () => sleep(3000).then(() => 'still there');
  const head = `POST ${new URL(url).pathname} HTTP/1.1\r\nHost: x\r\nContent-Type: application/json\r\n`;
  const slow = [line(''), line(head), line(`${head}Content-Length: 100\r\n\r\n{`)];
  for (const { socket } of slow) socket.resume();

  const body = JSON.stringify(legacy('tools/call', { name: 'screenshot', arguments: { bytes: 2.9e6 } }).body);
  for (let i = 0; i < 5; i++) line(`${head}Content-Length: ${body.length}\r\n\r\n${body}`).socket.pause();

  const half = await rawTab(port);
  half.socket.write(masked(1, 'x'.repeat(100_000)).subarray(0, 50_000));
  const silent = await rawTab(port, { key: 'B'.repeat(43) }); // reads, and answers no ping
  for (const { ended } of [...slow, half, silent]) assert.equal(await Promise.race([ended, late()]), 'let go');
  await sleep(300);
  assert.equal(relay.held().memory, 0);
  assert.equal(relay.held().tabs, 1); // the honest one
});

test('an IPv6 household counts as one, and only this machine may speak for others', () => {
  assert.equal(addressOf('127.0.0.1', '203.0.113.9'), '203.0.113.9');
  assert.equal(addressOf('127.0.0.1', '198.51.100.1, 203.0.113.9'), '203.0.113.9');
  assert.equal(addressOf('203.0.113.9', '198.51.100.1'), '203.0.113.9');
  assert.equal(addressOf('::ffff:203.0.113.9'), '203.0.113.9');
  assert.equal(addressOf('2001:db8:1:2:3:4:5:6'), '2001:db8:1:2::/64');
  assert.equal(addressOf('2001:0DB8:0001:0002::9'), '2001:db8:1:2::/64');
  assert.equal(addressOf('2001:db8::1'), '2001:db8:0:0::/64');
  assert.equal(addressOf('127.0.0.1', 'rubbish'), 'unknown');
});

test('noise from both sides: an honest pair goes on playing, and nothing is left behind', async (t) => {
  const { tab, at, port, relay } = await relayFor(t, { calls: { perSecond: 1e6, atOnce: 1e6 }, tabBytes: { perSecond: 1e9, atOnce: 1e9 }, tabsPerAddress: 1e4, newTabs: { perSecond: 1e6, atOnce: 1e6 } });
  const url = await at(tab());
  const path = new URL(url).pathname;
  const pick = (list) => list[randomInt(list.length)];
  const spoil = (bytes) => {
    const copy = Buffer.from(bytes);
    for (let i = randomInt(4); i > 0; i--) if (copy.length) copy[randomInt(copy.length)] = randomInt(256);
    return pick([copy, copy.subarray(0, randomInt(copy.length + 1)), Buffer.concat([copy, randomBytes(randomInt(50))])]);
  };
  const json = ['{"id":1,"msg":{}}', '{"id":1,"msg":{"jsonrpc":"2.0","id":1,"result":{}}}', '{"__proto__":{"id":1},"id":1}', '[[[[', '\ud800', JSON.stringify({ key: KEY })];
  const frames = () => Array.from({ length: 1 + randomInt(6) }, () => masked(pick([0, 1, 1, 1, 2, 8, 9, 10]), pick([...json, randomBytes(randomInt(300)), 'x'.repeat(randomInt(70_000))]), { last: randomInt(4) > 0 }));
  const requests = () => {
    const { headers, body } = pick([legacy, modern])(pick(['tools/call', 'tools/list', 'ping', 'x']), pick([{ name: 'observe' }, { uri: 'x' }, {}]));
    const text = pick([JSON.stringify(body), ...json]);
    return Buffer.from(
      `${pick(['POST', 'POST', 'POST', 'GET', 'DELETE'])} ${pick([path, path, '/claude/tab', `/claude/${'c'.repeat(32)}`, '/'])} HTTP/1.1\r\nHost: x\r\nContent-Type: application/json\r\n${Object.entries(headers).map(([name, value]) => `${name}: ${value}\r\n`).join('')}${pick([`Content-Length: ${text.length}`, 'Content-Length: 999', 'Transfer-Encoding: chunked', 'X: y'])}\r\n\r\n${text}`,
    );
  };
  const end = Date.now() + 1000 * (process.env.FUZZ_SECONDS ?? 2);
  let noises = 0;
  const noise = async () => {
    while (Date.now() < end) {
      const asTab = randomInt(2) === 0;
      const socket = asTab ? (await rawTab(port, { key: pick([null, randomBytes(32).toString('base64url')]) })).socket : net.connect(port, '127.0.0.1');
      socket.on('error', () => {}).resume();
      for (const bytes of asTab ? frames() : [requests()]) socket.write(pick([bytes, spoil(bytes)]));
      await sleep(randomInt(10));
      pick([() => socket.destroy(), () => socket.end(), () => socket.resetAndDestroy()])();
      noises++;
    }
  };
  const honest = async () => {
    const seen = [];
    while (Date.now() < end) {
      assert.match(words(await post(url, modern('tools/call', { name: 'observe' }))), /Hisser/);
      if (seen.push(process.memoryUsage().rss) % 500 === 0) t.diagnostic(`${noises} noises, ${Math.round(seen.at(-1) / 2 ** 20)} MB, ${JSON.stringify(relay.held())}`);
      await sleep(20);
    }
  };
  await Promise.all([honest(), ...Array.from({ length: 20 }, noise)]);
  t.diagnostic(`${noises} noises`);
  for (let i = 0; i < 150 && relay.held().tabs > 1; i++) await sleep(100); // who sent too much is read slowly, to the end
  assert.deepEqual([relay.held().tabs, relay.held().memory], [1, 0]);
});
