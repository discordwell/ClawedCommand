#!/usr/bin/env python3
"""Merge league runs over disjoint seeds into one run JSON.

Usage: merge.py <out.json> <part.json>...

Concatenates the parts' rows and recomputes the summary the balance binary
writes (scores, matrix, faction scores over cross-faction games, draws, player
0 share, distinct games, units by faction). An entrant's faction comes from its
strategy file's `@faction` tag (`fsm/<faction>` for the bare FSM). Then run
render.py on the output for the markdown.
"""
import json
import pathlib
import sys
from collections import defaultdict

STRONG = pathlib.Path(__file__).resolve().parent


def faction_of(name):
    d, stem = name.split("/", 1)
    if d == "fsm":
        return {"catGPT": "catGPT"}.get(stem, stem)
    for line in (STRONG / d / f"{stem}.lua").read_text().splitlines():
        line = line.strip()
        if line.startswith("-- @faction:"):
            return line.split(":", 1)[1].strip()
    raise SystemExit(f"no @faction in {d}/{stem}.lua")


out, parts = sys.argv[1], sys.argv[2:]
rows = [r for p in parts for r in json.load(open(p))["rows"]]
total, pair, fac = defaultdict(lambda: [0.0, 0]), defaultdict(lambda: [0.0, 0]), defaultdict(lambda: [0.0, 0])
kinds = defaultdict(lambda: defaultdict(lambda: {"fielded": 0, "lost": 0}))
p0_wins = decided = draws = 0
factions = {}
for r in rows:
    for n in (r["a"], r["b"]):
        factions.setdefault(n, faction_of(n))
    for me, them, s, mk in ((r["a"], r["b"], r["a_score"], r["a_kinds"]), (r["b"], r["a"], 1 - r["a_score"], r["b_kinds"])):
        total[me][0] += s; total[me][1] += 1
        pair[(me, them)][0] += s; pair[(me, them)][1] += 1
        if factions[me] != factions[them]:
            fac[factions[me]][0] += s; fac[factions[me]][1] += 1
        for k, v in mk.items():
            kinds[factions[me]][k]["fielded"] += v["fielded"]
            kinds[factions[me]][k]["lost"] += v["lost"]
    if r["a_score"] == 0.5:
        draws += 1
    else:
        decided += 1
        p0_wins += (r["a_score"] == 1.0) == r["a_is_p0"]
mean = lambda v: v[0] / v[1] if v[1] else 0.0
names = sorted(total)
summary = {
    "score": {n: mean(total[n]) for n in names},
    "matrix": {a: {b: mean(pair[(a, b)]) for b in names if (a, b) in pair} for a in names},
    "faction_score": {f: mean(v) for f, v in sorted(fac.items())},
    "p0_win_share": p0_wins / decided if decided else 0.5,
    "timeouts_or_draws": draws,
    "games": len(rows),
    "distinct_games": len({json.dumps([r["a"], r["b"], r["a_is_p0"], r["outcome"], r["ticks"], r["a_kinds"], r["b_kinds"]], sort_keys=True) for r in rows}),
    "kinds": {f: dict(sorted(ks.items())) for f, ks in sorted(kinds.items())},
}
json.dump({"summary": summary, "rows": rows}, open(out, "w"), indent=1)
