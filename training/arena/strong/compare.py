#!/usr/bin/env python3
"""Print before/after markdown tables from two balance result JSON files.

Usage: compare.py <before.json> <after.json>
"""
import json
import sys


def load(path):
    with open(path) as f:
        return json.load(f)["summary"]


def main():
    before, after = load(sys.argv[1]), load(sys.argv[2])
    names = sorted(set(before["score"]) | set(after["score"]),
                   key=lambda n: -after["score"].get(n, 0))
    print("| entrant | before | after |")
    print("|---|---|---|")
    for n in names:
        b, a = before["score"].get(n), after["score"].get(n)
        fmt = lambda v: "-" if v is None else f"{v:.2f}"
        print(f"| {n} | {fmt(b)} | {fmt(a)} |")
    if before["faction_score"] or after["faction_score"]:
        print()
        print("| faction (cross-faction games) | before | after |")
        print("|---|---|---|")
        for f in sorted(set(before["faction_score"]) | set(after["faction_score"])):
            b, a = before["faction_score"].get(f), after["faction_score"].get(f)
            fmt = lambda v: "-" if v is None else f"{v:.2f}"
            print(f"| {f} | {fmt(b)} | {fmt(a)} |")
    print()
    distinct = lambda s: s.get("distinct_games", "?")
    print(f"Games: {before['games']} before ({distinct(before)} distinct), "
          f"{after['games']} after ({distinct(after)} distinct). "
          f"Draws or timeouts: {before['timeouts_or_draws']} before, "
          f"{after['timeouts_or_draws']} after. Player 0 won "
          f"{before['p0_win_share']:.0%} / {after['p0_win_share']:.0%} of decided games.")
    print()
    print("| faction | unit | share of fielded before | after | survived before | after |")
    print("|---|---|---|---|---|---|")
    for fac in sorted(set(before["kinds"]) | set(after["kinds"])):
        bk, ak = before["kinds"].get(fac, {}), after["kinds"].get(fac, {})
        btot = sum(k["fielded"] for k in bk.values()) or 1
        atot = sum(k["fielded"] for k in ak.values()) or 1
        for unit in sorted(set(bk) | set(ak)):
            b, a = bk.get(unit), ak.get(unit)
            share = lambda k, t: "0%" if not k else f"{100 * k['fielded'] / t:.1f}%"
            surv = lambda k: "-" if not k or not k["fielded"] else \
                f"{100 * (1 - k['lost'] / k['fielded']):.0f}%"
            print(f"| {fac} | {unit} | {share(b, btot)} | {share(a, atot)} | {surv(b)} | {surv(a)} |")


if __name__ == "__main__":
    main()
