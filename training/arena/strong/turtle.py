#!/usr/bin/env python3
"""Counter-turtle table from a held-line fights run and its open-field control.

Usage: turtle.py <held.json> <open.json>

Armies come in pairs: a faction's base army, then the same army with its
counter-turtle unit (the last kind in the name). For each defender, prints the
attacker's mean score with and without that unit against the held line and
against the same defender pushing in the open. The counter-turtle effect is how
much more the unit adds against a held line than in the open.
"""
import json
import sys


def load(path):
    with open(path) as f:
        return json.load(f)["summary"]["matrix"]


def strip(name):
    return name.rsplit(" (", 1)[0]


held, opened = load(sys.argv[1]), load(sys.argv[2])
attackers = [a for a in held if not a.endswith(")")]
defenders = sorted({strip(d) for a in attackers for d in held[a]})
print("| faction | counter unit | defender | held: without | held: with | open: without | open: with | counter-turtle effect |")
print("|---|---|---|---|---|---|---|---|")
for base, plus in zip(attackers[0::2], attackers[1::2]):
    faction, kinds = plus.split("/", 1)
    unit = kinds.split("+")[-1]
    for d in defenders:
        hb, hp = held[base][d + " (held)"], held[plus][d + " (held)"]
        ob, op = opened[base][d + " (open)"], opened[plus][d + " (open)"]
        effect = (hp - hb) - (op - ob)
        print(f"| {faction} | {unit} | {d} | {hb:.2f} | {hp:.2f} | {ob:.2f} | {op:.2f} | {effect:+.2f} |")
