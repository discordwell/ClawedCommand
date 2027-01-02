// A tab without a game: it answers as the real one does, in both eras of MCP. For trying the relay, and for its tests.
//   node server/fake_tab.mjs [ws://127.0.0.1:8790/claude/tab]
// KEY keeps the address, ORIGIN poses as another page. It prints the address, then what Claude asks for.

import { randomBytes } from 'node:crypto';

const MODERN = '2026-07-28';
const LEGACY = ['2025-11-25', '2025-06-18', '2025-03-26', '2024-11-05'];
const SERVER = { name: 'clawed-command', version: '0.0.0' };
const ABOUT = { capabilities: { tools: { listChanged: false }, resources: { listChanged: false } }, instructions: 'You command the cats.' };
const LISTED = { ttlMs: 0, cacheScope: 'private' };

const tool = (name, description, properties = {}, readOnly = true) => ({
  name,
  description,
  inputSchema: { type: 'object', properties },
  annotations: { readOnlyHint: readOnly },
  _meta: { 'anthropic/alwaysLoad': true },
});
const TOOLS = [
  tool('observe', 'What your side can see now.'),
  tool('command', 'Give orders to your units.', { orders: { type: 'array', items: { type: 'object' } } }, false),
  tool('events', 'Waits until something happens, at most so many seconds.', { seconds: { type: 'number' } }),
  tool('screenshot', 'A picture of so many bytes.', { bytes: { type: 'number' } }),
];

const text = (value) => ({ content: [{ type: 'text', text: JSON.stringify(value) }], isError: false });
const PLAY = {
  observe: () => text({ tick: 1200, units: [{ id: 7, kind: 'Hisser', x: 12, y: 30, hp: 80 }], enemies: [] }),
  command: ({ orders = [] }) => text({ done: orders.length }),
  events: async ({ seconds = 1 }) => {
    await new Promise((resolve) => setTimeout(resolve, seconds * 1000));
    return text({ events: ['a mouse was seen'] });
  },
  screenshot: ({ bytes = 1000 }) => ({ content: [{ type: 'image', mimeType: 'image/png', data: 'A'.repeat(bytes) }], isError: false }),
};

/** The answer to one JSON-RPC request. */
export async function answer({ id, method, params = {} }) {
  const modern = params._meta?.['io.modelcontextprotocol/protocolVersion'] !== undefined;
  const good = (result) => ({
    jsonrpc: '2.0',
    id,
    result: modern ? { resultType: 'complete', ...result, _meta: { 'io.modelcontextprotocol/serverInfo': SERVER } } : result,
  });
  const bad = (code, message) => ({ jsonrpc: '2.0', id, error: { code, message } });
  switch (method) {
    case 'initialize':
      return good({ protocolVersion: LEGACY.includes(params.protocolVersion) ? params.protocolVersion : LEGACY[0], serverInfo: SERVER, ...ABOUT });
    case 'server/discover':
      return good({ supportedVersions: [MODERN, ...LEGACY], ...ABOUT, ...LISTED });
    case 'ping':
      return good({});
    case 'tools/list':
      return good({ tools: TOOLS, ...(modern && LISTED) });
    case 'tools/call':
      return Object.hasOwn(PLAY, params.name) ? good(await PLAY[params.name](params.arguments ?? {})) : bad(-32602, 'No such tool.');
    case 'resources/list':
      return good({ resources: [{ uri: 'cc://briefing', name: 'briefing', mimeType: 'text/markdown' }], ...(modern && LISTED) });
    case 'resources/templates/list':
      return good({ resourceTemplates: [], ...(modern && LISTED) });
    case 'resources/read':
      return good({ contents: [{ uri: params.uri, mimeType: 'text/markdown', text: 'Hold the pond.' }], ...(modern && LISTED) });
    default:
      return bad(-32601, 'Method not found');
  }
}

/** Opens a tab. `hear` may answer a request itself, or return undefined for no answer at all. */
export function openTab(url, { key = randomBytes(32).toString('base64url'), origin = 'http://localhost:8000', hear = answer } = {}) {
  const socket = new WebSocket(url, { headers: { origin } });
  const gone = [];
  const closed = new Promise((resolve) => socket.addEventListener('close', ({ code, reason }) => resolve({ code, reason })));
  const open = new Promise((resolve, reject) => {
    socket.addEventListener('error', () => {});
    socket.addEventListener('open', () => socket.send(JSON.stringify({ key })));
    socket.addEventListener('message', async ({ data }) => {
      const said = JSON.parse(data);
      if (said.code) return resolve(said);
      if (said.gone) return gone.push(said.id);
      const msg = await hear(said.msg);
      if (msg && socket.readyState === WebSocket.OPEN) socket.send(JSON.stringify({ id: said.id, msg }));
    });
    closed.then(({ code, reason }) => reject(new Error(`closed: ${code} ${reason}`)));
  });
  open.catch(() => {});
  return { key, socket, open, closed, gone };
}

if (import.meta.filename === process.argv[1]) {
  const { KEY: key, ORIGIN: origin } = process.env;
  const hear = (msg) => {
    const meta = msg.params?._meta ?? {};
    const version = meta['io.modelcontextprotocol/protocolVersion'] ?? msg.params?.protocolVersion ?? '';
    console.log(msg.method, msg.params?.name ?? '', version);
    return answer(msg);
  };
  let tab;
  const again = async () => {
    tab = openTab(process.argv[2] ?? 'ws://127.0.0.1:8790/claude/tab', { key: key ?? tab?.key, origin, hear });
    tab.open.then(({ url }) => console.log(url), () => {});
    const { code } = await tab.closed;
    console.log(`closed: ${code}`);
    if (code === 1006 || code === 1012) setTimeout(again, 1000);
  };
  again();
}
