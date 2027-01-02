# The program between the tab and Claude

`relay.mjs` passes messages between a browser tab that runs the game and a Claude that commands it. One file for
Node 22 or newer, no packages. It listens on 127.0.0.1 only; Caddy stands in front of it.

```
the game's tab --WebSocket--> /claude/tab      relay      /claude/<code> <--MCP over HTTP-- Claude
```

## Put it up

1. Copy `relay.mjs` to `/opt/clawed/relay/` on the server.
2. Copy `relay.service` to `/etc/systemd/system/clawed-relay.service`. Node has to be `/usr/bin/node`, or change the line.
3. `systemctl daemon-reload && systemctl enable --now clawed-relay`
4. `curl http://127.0.0.1:8792/claude/health` says `ok`.
5. Put the two pieces of `Caddyfile.part` into the Caddyfile. The first keeps the secret addresses out of Caddy's error log.
6. `caddy validate`, then `systemctl reload caddy`.
7. `curl https://clawedcommand.com/claude/health` says `ok`.

A new version: copy the file, `systemctl restart clawed-relay`. Games in progress go on, at the same addresses.
`journalctl -u clawed-relay` shows starts, stops, and once an hour how many tabs and calls there were.

## Try it here

```sh
PUBLIC_URL=http://127.0.0.1:8790 node server/relay.mjs    # takes tabs from a page at http://localhost:8000
node server/fake_tab.mjs                                  # a tab without a game; prints the address for Claude
claude --mcp-config '{"mcpServers":{"clawed-command":{"type":"http","url":"ADDRESS"}}}'
node --test server/*.test.mjs
```

`PORT`, `PUBLIC_URL` and `ORIGINS` (with commas) are all there is to set. On the server it is 8792 (`relay.service`,
`Caddyfile.part`), since 8790 and 8791 belong to others there; without `PORT` it is 8790. The limits stand at the top of `relay.mjs`,
each with its reason.

## What the tab does

1. Opens `/claude/tab` and sends `{"key": "..."}`: 32 random bytes or more as base64url, kept in `localStorage`. The address
   is made from the key, so a reloaded tab, the next battle and a restarted server come back to the same one, and a second tab of
   the same browser takes over (4001). Nobody can get from the address to the key.
2. Gets `{"code", "url"}`, then `{"id": n, "msg": <JSON-RPC request>}`, and answers `{"id": n, "msg": <JSON-RPC answer>}`.
   `{"id": n, "gone": true}` means nobody waits for that answer any more.
3. Answers `initialize`, `ping`, `server/discover`, `tools/list`, `tools/call`, `resources/list`, `resources/templates/list` and
   `resources/read` itself. `params._meta["io.modelcontextprotocol/protocolVersion"]` is there in the era of 2026-07-28 and
   missing in the older one. `fake_tab.mjs` shows both. No `listChanged`, and no `x-mcp-header` in a tool: neither is passed on.
4. Answers within 50 s. After 58 s Claude is told that the game did not answer.
5. Connects again after 1, 2, 4, 8 and then every 15 seconds when the line is closed, except after 4001. The codes:

| Code | Why |
|---|---|
| 4001 | Another tab with the same key took over |
| 4002 | Too many tabs from this address |
| 4003 | The server is full |
| 1008, 1009 | The tab broke a rule, or sent more than 3 MB |

## What it does not do

- It keeps nothing. After a restart it knows a game again when its tab is back; calls wait up to 25 s for that.
- It does not repeat an order that was under way when the tab went away. Claude is told to look first.
- It does not check what a tool says. Whoever pastes an address into their Claude trusts the page it came from.
- It does not let Claude connect while the tab is closed. Claude Code tries three times more, then wants `/mcp` and "Reconnect".
- It opens no connection to anywhere, and the service may not.

## Who would misuse it?

| Who | What stops them |
|---|---|
| Guesses codes | A code has 160 random bits. 30 wrong ones at once from one address, then one in two seconds |
| Has the address | May command, as the player wanted. Cannot pose as the tab: that takes the key. A new key makes a new address |
| Another website, in a visitor's browser | The tab's side takes only the site's own `Origin`, Claude's side takes none at all (403) |
| Wants a free tunnel or proxy | It connects to nowhere. Eight methods of MCP, put together anew. Through one code 64 KB a second in, from one address 1 MB a second back |
| Floods | Limits for a code, an address and the whole. Who sends too much is read more slowly. An IPv6 address counts as its /64 |
| Holds the line: reads or writes slowly, or not at all | 10 s for headers, 20 s for a request, 58 s for a tab's message, 30 s to read an answer. All that waits shares 96 MB, and pictures leave the last quarter to orders |
| A tab that answers rubbish, or with a wrong id | Its own Claude hears that the answer cannot be read. An answer counts only for a call this tab was given |
| `__proto__` in JSON | Stays a field like any other: known fields are read by name, nothing is copied from object to object |
| Endless nesting, or a million tiny parts | At most 100 000 commas and brackets in a message, counted before it is read |
| Compression bombs | Nothing compressed is taken, on either side |
| Reads the logs | No message, code or key is in them, in Caddy's neither |
| Many machines at once | Nothing here. They can fill the 1000 places. The website itself goes on |
