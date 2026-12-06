#!/usr/bin/env python3
"""Empirical noise of a league's scores: compare seeds in two halves.

Usage: split_half.py <league.json>   (the full JSON with rows, not the summary)

For each entrant (and each faction, cross-faction games only), scores the odd
seeds and the even seeds separately. If the halves are independent samples of
the same strength, the standard error of the full-run score is about
sd(half_a - half_b) / 2. Repeated or correlated games show up as halves that
agree better than chance would allow, which this cannot see, so read it with
the distinct-game count.
"""
import json
import statistics
import sys
from collections import defaultdict

rows = json.load(open(sys.argv[1]))["rows"]


def faction(name, rows=rows):
    return name.split("/")[0]


def scores(key):
    halves = [defaultdict(lambda: [0.0, 0]), defaultdict(lambda: [0.0, 0])]
    for r in rows:
        h = halves[r["seed"] % 2]
        for me, them, s in ((r["a"], r["b"], r["a_score"]), (r["b"], r["a"], 1 - r["a_score"])):
            k = key(me, them)
            if k is None:
                continue
            h[k][0] += s
            h[k][1] += 1
    names = sorted(set(halves[0]) & set(halves[1]))
    return [(n, halves[0][n][0] / halves[0][n][1], halves[1][n][0] / halves[1][n][1]) for n in names]


for title, key in (
    ("entrant", lambda me, them: me),
    ("faction (cross-faction)", lambda me, them: faction(me) if faction(me) != faction(them) else None),
):
    rows_ = scores(key)
    print(f"| {title} | odd seeds | even seeds |")
    print("|---|---|---|")
    for n, a, b in rows_:
        print(f"| {n} | {a:.2f} | {b:.2f} |")
    diffs = [a - b for _, a, b in rows_]
    if len(diffs) > 1:
        print(f"\nEmpirical standard error of a full-run {title} score: "
              f"{statistics.pstdev(diffs) / 2:.3f}\n")
