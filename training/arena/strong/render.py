#!/usr/bin/env python3
"""Re-render a balance run's markdown and summary from its full JSON.

Usage: render.py <run.json>   writes <run>.md and <run>.summary.json beside it.

The balance binary prints the same markdown when the run ends; this rebuilds
it (entrants in the order the run listed them) without replaying any game.
"""
import json
import sys

path = sys.argv[1]
data = json.load(open(path))
s, rows = data["summary"], data["rows"]

names = []
for r in rows:
    for n in (r["a"], r["b"]):
        if n not in names:
            names.append(n)
# Held-line runs list the defenders after the armies.
names = [n for n in names if not n.endswith(")")] + [n for n in names if n.endswith(")")]

out = []
p = out.append
p(f"\n## Scores ({s['games']} games, {s['distinct_games']} distinct, {s['timeouts_or_draws']} draws "
  f"or timeouts, P0 won {s['p0_win_share'] * 100:.0f}% of decided games)\n")
p("| entrant | score |")
p("|---|---|")
for n, v in sorted(s["score"].items(), key=lambda kv: -kv[1]):
    p(f"| {n} | {v:.2f} |")
p("\n## Matrix (row's mean score vs column)\n")
p("| |" + "".join(f" {i} |" for i in range(len(names))))
p("|---|" + "---|" * len(names))
for i, a in enumerate(names):
    cells = "".join(
        f" {s['matrix'][a][b]:.2f} |" if b in s["matrix"].get(a, {}) else " - |" for b in names
    )
    p(f"| {i} {a} |{cells}")
if s["faction_score"]:
    p("\n## Faction score (cross-faction games)\n")
    p("| faction | score |")
    p("|---|---|")
    for f, v in s["faction_score"].items():
        p(f"| {f} | {v:.2f} |")
p("\n## Units fielded and lost\n")
p("| faction | unit | fielded | lost | share of fielded |")
p("|---|---|---|---|---|")
for f, ks in s["kinds"].items():
    total = sum(k["fielded"] for k in ks.values()) or 1
    for k, v in ks.items():
        p(f"| {f} | {k} | {v['fielded']} | {v['lost']} | {100 * v['fielded'] / total:.1f}% |")
p(f"\nWrote {path}")

stem = path[: -len(".json")]
open(stem + ".md", "w").write("\n".join(out) + "\n")
json.dump({"summary": s}, open(stem + ".summary.json", "w"), indent=1)
