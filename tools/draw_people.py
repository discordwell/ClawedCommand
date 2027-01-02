#!/usr/bin/env python3
"""Draw the people of the dream base and the city: assets/sprites/people/<id>.png,
Lorraine who the player walks there, and the portraits of those who talk.

    python3 tools/draw_people.py            all of them
    python3 tools/draw_people.py --sheet out.png   and one sheet to look at
    python3 tools/draw_people.py --looks    only who sits, sleeps or is held, and the later ops crew

One jointed figure in three-quarter view, facing down and left like the two
officers in assets/sprites/heroes. A person is a row in PEOPLE: skin, hair,
clothes, what they hold. Needs rsvg-convert and Pillow.
"""

import io
import subprocess
import sys
from pathlib import Path

from PIL import Image, ImageFilter

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "assets/sprites/people"
SIZE = 128
BIG = 4  # drawn this much larger, then made small
INK = "#15131a"

SKIN = {
    "pale": ("#f0c9a8", "#d49f7c"),
    "fair": ("#e3b089", "#c18760"),
    "tan": ("#cf9562", "#a86f42"),
    "brown": ("#a06a42", "#7b4c2c"),
    "dark": ("#6e452c", "#4f2f1d"),
    "moon": ("#dbeaf7", "#a9c4de"),
}
HAIR = {
    "black": "#1f1c22", "brown": "#4b3020", "chestnut": "#7a4526", "red": "#a34a24",
    "blond": "#cfa24e", "grey": "#9a9a9c", "white": "#dcdad4", "pink": "#c9588a", "teal": "#2f8f8c",
    "moon": "#f3f8fd",
}
# (light, shade)
CLOTH = {
    "olive": ("#8a8a4f", "#66683a"), "drab": ("#5f6b3f", "#454f2d"), "dark olive": ("#4c5a36", "#364227"),
    "navy": ("#4d6078", "#384759"), "slate": ("#66727d", "#4a545d"), "black": ("#2f2d36", "#1f1d25"),
    "white": ("#eceae2", "#c4c3bd"), "grey": ("#a3a5a8", "#7d8085"), "red": ("#b5413a", "#8a2d2a"),
    "blue": ("#3f73ad", "#2d5583"), "mustard": ("#c9952f", "#9a6f1f"), "green": ("#4b8a5a", "#346543"),
    "denim": ("#46597d", "#32415e"), "khaki": ("#b59a6a", "#8e764c"), "plum": ("#77436e", "#562f50"),
    "orange": ("#d0702c", "#a0521c"), "cream": ("#e2d3b0", "#b9a881"), "rose": ("#cf8391", "#a8606f"),
    "brown": ("#7b5536", "#5a3c25"), "water": ("#5f97c4", "#3c6c9b"),
}


def path(d, fill, line=2.0, extra=""):
    return f'<path d="{d}" fill="{fill}" stroke="{INK}" stroke-width="{line}" stroke-linejoin="round" stroke-linecap="round" {extra}/>'


def flat(d, fill, opacity=1.0):
    return f'<path d="{d}" fill="{fill}" opacity="{opacity}"/>'


def stroke(d, color=INK, width=1.6):
    return f'<path d="{d}" fill="none" stroke="{color}" stroke-width="{width}" stroke-linecap="round" stroke-linejoin="round"/>'


def limb(points, width, fill):
    """A sleeve or a leg: a thick line with an ink edge."""
    d = "M" + " L".join(f"{x} {y}" for x, y in points)
    return stroke(d, INK, width + 4) + stroke(d, fill, width)


def ball(x, y, r, fill, line=2.0):
    return f'<circle cx="{x}" cy="{y}" r="{r}" fill="{fill}" stroke="{INK}" stroke-width="{line}"/>'


def legs(p):
    light, shade = CLOTH[p["legs"]]
    shoe = p.get("shoes", "#26232a")
    if p.get("gown"):  # to the ground, lines of text running down it into the water
        out = path("M49 60 L79 61 Q84 94 93 114 Q66 124 36 113 Q46 92 49 60 Z", light) + flat("M70 62 L78 62 Q83 94 91 113 Q82 117 74 118 Q76 90 70 62 Z", shade)
        for i, (x, y, w) in enumerate(((53, 72, 9), (52, 79, 15), (50, 86, 7), (49, 93, 17), (47, 100, 11), (45, 107, 20), (60, 86, 8), (61, 100, 7))):
            out += stroke(f"M{x} {y} h{w}", "#c9f4ff" if i % 3 else "#8ff0c8", 1.7)
        return out + "".join(f'<ellipse cx="64" cy="115" rx="{r}" ry="{r / 5}" fill="none" stroke="#d9f1fb" stroke-width="1.4" opacity="{o}"/>' for r, o in ((38, .8), (48, .45)))
    if p.get("skirt"):
        c, s = CLOTH[p["skirt"]]
        skin = SKIN[p["skin"]]
        return (limb([(57, 84), (54, 106)], 6, skin[0]) + limb([(70, 86), (72, 110)], 6, skin[1])
                + shoes(shoe) + path("M50 62 L77 62 L83 92 Q66 98 47 90 Z", c) + flat("M68 63 L77 63 L82 92 L70 95 Z", s))
    bare = p.get("shorts")
    if bare:
        skin = SKIN[p["skin"]]
        return (limb([(57, 80), (54, 107)], 7, skin[0]) + limb([(70, 82), (72, 111)], 7, skin[1]) + shoes(shoe)
                + path("M49 62 L77 62 L79 86 L65 87 L63 74 L61 85 L48 83 Z", light) + flat("M66 64 L77 64 L78 85 L67 86 Z", shade))
    return (shoes(shoe) + path("M49 62 L63 62 L62 107 L49 105 Z", light)
            + path("M61 62 L78 62 L79 111 L65 111 Z", light) + flat("M71 64 L77 64 L78 109 L72 109 Z", shade)
            + flat("M58 66 L61 66 L61 105 L57 104 Z", shade))


def stride(p, step):
    """Legs mid-walk: `step` from -1 to 1 says which foot is ahead."""
    light, shade = CLOTH[p["legs"]]
    shoe = p.get("shoes", "#26232a")
    out = ""
    for hip, foot, side, color in ((71, 72, -1, shade), (57, 55, 1, light)):
        ahead = step * side
        x, y = foot - 7 * ahead, 108 - 2.5 * abs(ahead) + (2 if side < 0 else 0)
        out += path(f"M{x + 6} {y} L{x + 7} {y + 8} Q{x - 6} {y + 12} {x - 14} {y + 8} Q{x - 13} {y + 3} {x - 5} {y} Z", shoe)
        out += limb([(hip, 66), ((hip + x) / 2 - 1.5, 87), (x, y)], 11, color)
    return out


def shoes(color):
    return path("M62 103 L63 111 Q50 116 41 111 Q42 106 49 103 Z", color) + path("M79 108 L80 117 Q68 122 56 118 Q58 112 65 108 Z", color)


def torso(p):
    light, shade = CLOTH[p["top"]]
    long = p.get("coat")
    hem = 90 if long else 68
    out = path(f"M50 33 Q64 28 78 34 L81 {hem} Q64 {hem + 5} 47 {hem - 1} Z", light)
    out += flat(f"M70 34 L77 35 L80 {hem} L71 {hem + 2} Z", shade)
    collar = p.get("collar")
    if p.get("open"):  # an open coat over something else
        inner = CLOTH[p["open"]][0]
        out += path(f"M58 32 L66 32 L64 {hem} L55 {hem - 1} Z", inner, 1.4)
    if collar == "vee":
        out += path("M56 31 L63 41 L69 31 Z", SKIN[p["skin"]][0], 1.4)
    elif collar == "priest":
        out += path("M55 31 L68 31 L68 35 L55 35 Z", light, 1.2) + flat("M58 31.5 L64 31.5 L64 35 L58 35 Z", "#f5f3ea")
    elif collar == "shirt":
        out += path("M55 30 L61 39 L60 30 Z", light, 1.2) + path("M69 30 L62 39 L63 30 Z", light, 1.2)
    elif collar == "hood":
        out += path("M52 33 Q62 42 75 33 Q74 27 62 28 Q52 28 52 33 Z", shade, 1.6)
    if p.get("uniform"):
        out += stroke("M61 40 L60 66", shade, 1.4) + path("M51 44 L58 45 L58 52 L51 51 Z", light, 1.0) + path("M65 45 L72 45 L72 52 L65 52 Z", light, 1.0)
        out += path("M48 62 L80 64 L80 69 L48 67 Z", "#3a2c1d", 1.4) + flat("M58 63.4 L63 63.6 L63 67.4 L58 67.2 Z", "#d8b24a")
    if p.get("ribbons"):
        for i, c in enumerate(("#c03a34", "#e2c44f", "#3c66a8")):
            out += flat(f"M{65 + 2.6 * i} 41 h2.4 v3 h-2.4 Z", c)
    if p.get("apron"):
        out += path("M54 42 L71 42 L77 92 Q63 97 49 91 Z", CLOTH[p["apron"]][0], 1.6) + stroke("M54 42 L56 32 M71 42 L69 32", INK, 1.6)
    if p.get("vest"):
        c, s = CLOTH[p["vest"]]
        out += path(f"M50 33 L57 31 L58 68 L48 67 Z", c, 1.6) + path("M68 31 L78 34 L80 69 L67 69 Z", s, 1.6)
    if p.get("cross"):
        out += flat("M66 44 h3 v3 h3 v3 h-3 v3 h-3 v-3 h-3 v-3 h3 Z", "#c0322c")
    if p.get("scarf"):
        c, s = CLOTH[p["scarf"]]
        out += path("M53 29 Q63 38 74 30 L74 35 Q63 43 53 35 Z", c, 1.6) + path("M56 36 L62 38 L60 54 L54 53 Z", s, 1.6)
    if p.get("lanyard"):
        out += stroke("M56 32 L62 52 L69 32", "#d9443a", 1.8) + path("M57 52 h10 v11 h-10 Z", "#f3f1ea", 1.3) + flat("M58.6 55 h6.8 v2 h-6.8 Z M58.6 58.6 h5 v1.6 h-5 Z", "#8d8f96")
    if p.get("bag"):
        out += stroke("M53 34 L78 66", INK, 4) + stroke("M53 34 L78 66", "#6b4a2c", 2) + path("M74 62 L88 64 L87 80 L73 78 Z", "#7b5536")
    return out


def arms(p):
    light, shade = CLOTH[p["top"]]
    skin, dim = SKIN[p["skin"]]
    lower = p.get("sleeves", "long") == "long"
    near, far = {
        # near = our right, his left; far = the one toward the viewer's left
        "sides": ([(77, 40), (84, 56), (82, 70)], [(51, 40), (44, 55), (45, 68)]),
        "hip": ([(77, 40), (90, 54), (80, 64)], [(51, 40), (44, 55), (45, 68)]),
        "hold": ([(77, 40), (84, 56), (82, 70)], [(51, 40), (42, 54), (36, 50)]),
        "both": ([(77, 40), (82, 56), (62, 56)], [(51, 40), (42, 54), (46, 58)]),
        "crossed": ([(77, 40), (83, 54), (58, 53)], [(51, 40), (45, 55), (68, 49)]),
        "phone": ([(77, 40), (84, 56), (82, 70)], [(51, 40), (41, 52), (47, 41)]),
        "wave": ([(77, 40), (84, 56), (82, 70)], [(51, 40), (38, 38), (33, 22)]),
        "up": ([(77, 40), (91, 30), (86, 12)], [(51, 40), (38, 30), (42, 12)]),
    }[p.get("pose", "sides")]
    out = ""
    for points, color, flesh in ((near, shade, dim), (far, light, skin)):
        shoulder, elbow, hand = points
        out += limb([shoulder, elbow, hand], 7, color if lower else flesh)
        if not lower:
            half = ((shoulder[0] + elbow[0]) / 2, (shoulder[1] + elbow[1]) / 2)
            out += limb([shoulder, half], 8.5, color)
        out += ball(hand[0], hand[1], 4.4, flesh)
    return out


def held(p):
    what = p.get("holds")
    x, y = {"hold": (36, 50), "phone": (47, 41), "wave": (33, 22), "both": (54, 57), "up": (64, 10)}.get(p.get("pose", "sides"), (45, 68))
    if what == "mug":
        return path(f"M{x - 5} {y - 7} h10 v10 q-5 3 -10 0 Z", "#f1efe8", 1.6) + stroke(f"M{x - 5} {y - 4} q-5 1 0 5", INK, 1.6)
    if what == "book":
        return path(f"M{x - 13} {y - 10} L{x} {y - 6} L{x + 13} {y - 10} L{x + 13} {y + 4} L{x} {y + 8} L{x - 13} {y + 4} Z", "#8a3a34", 1.6) + flat(f"M{x - 11} {y - 9.5} L{x} {y - 6} L{x + 11} {y - 9.5} L{x + 11} {y + 1} L{x} {y + 5} L{x - 11} {y + 1} Z", "#efe9d8") + stroke(f"M{x} {y - 6} V{y + 5}", INK, 1.2)
    if what == "tablet":
        return path(f"M{x - 11} {y - 10} L{x + 9} {y - 8} L{x + 8} {y + 6} L{x - 12} {y + 4} Z", "#23262e", 1.6) + flat(f"M{x - 9} {y - 8} L{x + 7} {y - 6.4} L{x + 6} {y + 4} L{x - 10} {y + 2.4} Z", "#69c7d8")
    if what == "phone":
        return path(f"M{x - 4} {y - 9} l7 1 l-1 12 l-7 -1 Z", "#22242b", 1.4) + flat(f"M{x - 2.6} {y - 7.4} l4.4 .6 l-.7 8 l-4.4 -.6 Z", "#8fd3e8")
    if what == "wrench":
        return stroke(f"M{x + 1} {y + 8} L{x - 6} {y - 14}", INK, 6) + stroke(f"M{x + 1} {y + 8} L{x - 6} {y - 14}", "#b9bec4", 3) + path(f"M{x - 12} {y - 15} l3 -7 l4 4 l4 -4 l1 7 l-5 5 Z", "#b9bec4", 1.6)
    if what == "ladle":
        return stroke(f"M{x} {y + 6} L{x - 5} {y - 16}", INK, 5) + stroke(f"M{x} {y + 6} L{x - 5} {y - 16}", "#c9cdd1", 2.4) + ball(x - 6, y - 18, 5, "#c9cdd1", 1.8)
    if what == "tray":
        return path(f"M{x - 18} {y - 2} L{x + 12} {y + 1} L{x + 10} {y + 5} L{x - 18} {y + 2} Z", "#b9bec4", 1.6) + path(f"M{x - 12} {y - 8} h10 v7 h-10 Z", "#e0b06a", 1.4) + ball(x + 3, y - 4, 4, "#c24b3a", 1.4)
    if what == "cue":
        return stroke(f"M{x + 2} {y + 34} L{x - 6} {y - 34}", INK, 4.4) + stroke(f"M{x + 2} {y + 34} L{x - 6} {y - 34}", "#caa15c", 2.2)
    if what == "letter":
        return path(f"M{x - 9} {y - 8} l15 2 l-1 10 l-15 -2 Z", "#f3efe2", 1.4) + stroke(f"M{x - 9} {y - 8} l7 7 l8 -5", INK, 1.2)
    if what == "sock":
        return path(f"M{x - 3} {y - 2} h6 v12 l-7 6 l-4 -4 l5 -5 Z", "#e8e4d8", 1.5) + flat(f"M{x - 3} {y} h6 v2 h-6 Z", "#b5413a")
    if what == "folder":
        return path(f"M{x - 12} {y - 9} L{x + 6} {y - 7} L{x + 5} {y + 7} L{x - 13} {y + 5} Z", "#d9b777", 1.6) + stroke(f"M{x - 8} {y - 4} l9 1", INK, 1.2)
    if what == "flowers":
        out = path(f"M{x - 5} {y - 4} L{x + 5} {y - 4} L{x + 1} {y + 11} L{x - 1} {y + 11} Z", "#e9e2cf", 1.5)
        for dx, dy, c in ((-6, -9, "#d9607e"), (0, -13, "#f0c04c"), (6, -9, "#e8e4f2"), (-2, -7, "#c8483f"), (3, -6, "#e790b0")):
            out += ball(x + dx, y + dy, 3.6, c, 1.3)
        return out
    if what == "sign":
        return stroke(f"M{x} {y + 14} V{y - 18}", INK, 5) + stroke(f"M{x} {y + 14} V{y - 18}", "#a98352", 2.4) + path(f"M{x - 19} {y - 42} H{x + 19} V{y - 18} H{x - 19} Z", "#efe7cf", 1.8) + stroke(f"M{x - 13} {y - 35} h26 M{x - 13} {y - 30} h26 M{x - 13} {y - 25} h16", INK, 1.8)
    if what == "bowl":
        return path(f"M{x - 9} {y - 4} h18 q-1 9 -9 9 q-8 0 -9 -9 Z", "#e6e2d6", 1.6) + stroke(f"M{x - 4} {y - 8} q2 -4 0 -7 M{x + 3} {y - 8} q2 -4 0 -7", "#d8d8dc", 1.4)
    if what == "laptop":
        return path(f"M{x - 15} {y + 2} L{x + 9} {y + 5} L{x + 13} {y - 2} L{x - 10} {y - 4} Z", "#a9adb3", 1.5) + path(f"M{x - 10} {y - 4} L{x + 13} {y - 2} L{x + 15} {y - 17} L{x - 8} {y - 19} Z", "#2a2d35", 1.5)
    if what == "dumbbell":
        return stroke(f"M{x - 9} {y} h18", INK, 5) + stroke(f"M{x - 9} {y} h18", "#b9bec4", 2.4) + path(f"M{x - 13} {y - 6} h5 v12 h-5 Z", "#33353c", 1.6) + path(f"M{x + 8} {y - 6} h5 v12 h-5 Z", "#33353c", 1.6)
    if what == "leash":
        return stroke(f"M{x} {y} Q{x - 10} {y + 26} {x - 18} {y + 38}", INK, 1.8)
    return ""


def head(p):
    skin, dim = SKIN[p["skin"]]
    hair = HAIR[p.get("hair_color", "brown")]
    style = p.get("hair", "short")
    out = path("M57 24 L69 24 L69 34 Q63 38 57 33 Z", dim, 1.6)  # neck
    back = {
        "long": "M50 10 Q62 -1 76 8 Q82 20 79 40 Q70 46 66 36 L52 36 Q47 24 50 10 Z",
        "pony": "M72 8 Q90 8 86 34 Q80 38 78 28 Q78 18 70 14 Z",
        "bob": "M50 9 Q62 -2 76 8 Q81 18 78 31 L52 31 Q47 20 50 9 Z",
        "bun": "M70 5 Q82 -2 84 9 Q82 17 73 14 Z",
        "afro": "M62 -4 Q84 -4 84 14 Q84 27 74 29 L52 27 Q43 20 45 9 Q48 -3 62 -4 Z",
        "braids": "M72 10 Q82 12 80 44 L75 44 Q76 26 70 18 Z",
    }.get(style)
    if back:
        out += path(back, hair)
    out += ball(75, 19, 3.4, dim, 1.6)  # ear
    out += path("M51 9 Q63 1 74 9 Q77 20 72 27 Q66 33 58 31 Q51 29 50 22 Z", skin)
    out += flat("M69 8 Q75 12 74 20 Q72 28 65 31 Q69 20 69 8 Z", dim, 0.75)
    # Face, turned to our left.
    out += stroke("M53.5 15.6 L57 15 M61.5 15 L66 15.8", hair if style != "bald" else INK, 1.9)
    if p.get("asleep") or p.get("eyes") == "shut":
        out += stroke("M53.4 19 q1.8 1.6 3.4 0 M61.6 19 q2 1.6 4 0", INK, 1.5)
    else:
        out += f'<ellipse cx="55.2" cy="19" rx="1.5" ry="2.1" fill="{INK}"/><ellipse cx="63.6" cy="19.2" rx="1.6" ry="2.2" fill="{INK}"/>'
        out += '<circle cx="54.8" cy="18.2" r=".6" fill="#fff"/><circle cx="63.1" cy="18.4" r=".6" fill="#fff"/>'
    out += stroke("M57.6 20 L56.6 23.2 L58.8 23.6", dim, 1.4)
    out += stroke({"smile": "M55 26.4 Q59 29.4 63.4 26.4", "flat": "M55.6 27.2 L62 27.2", "frown": "M55.6 28 Q58.8 25.8 62.4 27.8", "open": "M56 26.4 Q59 30.6 62.8 26.4 Z"}[p.get("mouth", "flat")], "#6b2f28" if p["skin"] in ("pale", "fair") else INK, 1.6)
    if p.get("beard"):
        out += path("M52 24 Q58 23.4 64 24 Q70 23 73 19 Q74 30 65 34 Q57 35 52 29 Z", hair, 1.4) + stroke("M56 27.6 L62 27.6", INK, 1.4)
    if p.get("moustache"):
        out += path("M53.6 25.4 Q58 22.8 64.4 25.4 Q59 27.6 53.6 25.4 Z", hair, 1.0)
    if p.get("wrinkles"):
        out += stroke("M52 22.6 q.8 1.6 2 2 M66.4 22.4 q-.8 2 -2.2 2.6", dim, 1.0)
    front = {
        "short": "M49 14 Q48 3 62 1 Q77 1 77 14 L75 19 L72.6 13 Q66 8.6 58 10.6 Q51 11.6 50.6 17 Z",
        "buzz": "M50 12 Q51 3.4 62 3 Q75 3.4 76 14 L74.6 17 L72.6 12 Q63 8 52 11.4 Z",
        "side": "M49 15 Q46 1 63 0 Q78 1 77.4 15 L75 19 L73 12 Q66 13 60 8.6 Q55 13 51 13.4 Z",
        "curly": "M48 14 Q44 7 51 4 Q53 -2 60 0 Q67 -4 72 1 Q80 3 78 11 Q80 16 75 18 L73 12 Q69 9 65 11 Q60 8 56 11.6 Q52 10 50.6 16 Z",
        "long": "M49.6 16 Q47 1 63 0 Q79 1 78 18 L75 20 L73 11 Q63 13 58 7 Q54 13 50.8 14 Z",
        "bob": "M49.6 18 Q46 1 63 0 Q79 1 78 18 L75 20 L73 11 Q62 13.4 51.4 12 Z",
        "pony": "M49.6 14 Q48 1.6 62 1 Q77 1 77 14 L74.6 17 L72 9.6 Q62 7.6 51.6 11.6 Z",
        "bun": "M49.6 14 Q48 1.6 62 1 Q77 1 77 14 L74.6 17 L72 9.6 Q62 7.6 51.6 11.6 Z",
        "braids": "M49.6 14 Q48 1.6 62 1 Q77 1 77 14 L74.6 17 L72 9.6 Q62 7.6 51.6 11.6 Z",
        "afro": "M50 13 Q52 5 62 5 Q74 5 75.6 14 L73.4 13 Q63 8 51 13.6 Z",
        "mohawk": "M55 8 Q54 -7 66 -7 Q74 -5 72 9 Q63 5 55 8 Z",
        "balding": "M73 6 Q79 10 77 21 L74 20 Q75 12 72 9 Z",
        "bald": "",
    }[style]
    if front:
        out += path(front, hair, 1.8)
    if p.get("glasses"):
        out += f'<g fill="#cfe6ee" fill-opacity=".55" stroke="{INK}" stroke-width="1.4"><circle cx="55" cy="19.2" r="3.3"/><circle cx="64" cy="19.4" r="3.6"/><path d="M58.2 19 L60.4 19 M67.6 19 L74 17.6" fill="none"/></g>'
    hat = p.get("hat")
    if hat == "garrison":
        c, s = CLOTH[p.get("hat_color", "olive")]
        out += path("M47 10 Q56 -4 74 0 Q80 4 79 13 Q64 5 47 10 Z", c) + stroke("M50 7 Q64 0 78 8", s, 1.6)
    elif hat == "patrol":
        c, s = CLOTH[p.get("hat_color", "olive")]
        out += path("M49 9 Q50 -2 63 -2 Q78 -2 78 11 Q64 5 49 9 Z", c) + path("M49 8 Q42 9 39 13.6 Q49 12.6 58 9 Q54 6.8 49 8 Z", s, 1.6)
    elif hat == "service":
        c, s = CLOTH[p.get("hat_color", "olive")]
        out += path("M44 5 Q50 -7 66 -5 Q83 -3 82 6 Q64 0 44 5 Z", c) + path("M50 4 Q64 -1 78 6 L78 11 Q64 5 50 9 Z", "#3a2c1d", 1.6) + path("M50 8 Q44 9 42 13 Q51 12.6 60 8.6 Z", "#17161b", 1.4) + ball(60, 1.6, 2, "#e0bd55", 1.0)
    elif hat == "chef":
        out += path("M51 9 Q41 2 49 -5 Q53 -11 62 -8 Q72 -12 77 -5 Q86 1 77 11 Q64 5 51 9 Z", "#f1efe6") + stroke("M52 6 Q64 2 77 7", "#c4c3bd", 1.6)
    elif hat == "beanie":
        c, s = CLOTH[p.get("hat_color", "red")]
        out += path("M49 12 Q48 -3 63 -4 Q79 -3 78 14 Q64 7 49 12 Z", c) + path("M48.6 9 Q64 3 78.6 11 L78 16 Q64 8.6 49 13.6 Z", s, 1.6)
    elif hat == "cap":
        c, s = CLOTH[p.get("hat_color", "blue")]
        out += path("M50 10 Q50 -2 63 -2 Q77 -2 77.4 11 Q64 6 50 10 Z", c) + path("M51 8 Q42 8 37 12.6 Q48 13 59 9 Z", s, 1.6)
    elif hat == "sun":
        c, s = CLOTH[p.get("hat_color", "cream")]
        out += path("M36 12 Q50 4 64 6 Q84 6 92 14 Q76 12 64 11 Q48 11 36 12 Z", c) + path("M50 8 Q51 -4 64 -4 Q77 -3 77 9 Q64 5 50 8 Z", c) + stroke("M50.6 6.4 Q64 2.6 77 7.6", s, 2)
    if p.get("headset"):
        out += stroke("M53 4 Q64 -4 76 8", "#3a3d46", 3) + ball(76, 18, 4, "#3a3d46", 1.6) + stroke("M74 22 Q66 30 58 27", "#3a3d46", 1.8)
    return out


def figure(p, step=None):
    lift = p.get("height", 0)
    body = (legs(p) if step is None else stride(p, step)) + torso(p)
    near_first = arms(p)
    parts = body + near_first + held(p) + head(p)
    return f'<g transform="translate({64 - 64 * (1 + lift)} {118 - 118 * (1 + lift)}) scale({1 + lift})">{parts}</g>'


def sleeper(p):
    """Under a blanket, along the bunk."""
    c, s = CLOTH[p.get("blanket", "drab")]
    face = f'<g transform="translate(-6 66) rotate(-24 63 18)">{head(p)}</g>'
    return (path("M34 84 L62 70 L78 80 L48 97 Z", "#ece8dc") + face
            + path("M56 78 Q78 66 112 88 Q120 96 114 106 L84 118 Q60 108 52 92 Z", c)
            + flat("M96 80 Q116 88 118 98 L112 106 L86 117 Q104 100 96 80 Z", s))


def nape(p):
    """A head from behind, turned a little to the right: hair, and what sits on it."""
    skin, dim = SKIN[p["skin"]]
    hair = HAIR[p.get("hair_color", "brown")]
    style = p.get("hair", "short")
    out = path("M55 22 L68 22 L69 36 Q62 39 55 35 Z", dim, 1.6)  # neck
    out += ball(50, 19, 3.2, skin, 1.6) + ball(75, 19, 3.2, dim, 1.6)  # ears
    low = {"long": 44, "bob": 32, "afro": 29, "braids": 27}.get(style, 25)
    if style in ("bald", "balding"):
        out += path("M49 12 Q50 -1 62 -1 Q76 -1 77 12 L75 25 Q62 31 50 25 Z", hair)
        out += path("M54 8 Q56 0 63 0 Q71 0 72 8 Q63 13 54 8 Z", skin, 1.2)
    else:
        wide = 5 if style == "afro" else 0
        out += path(f"M{49 - wide} 13 Q{50 - wide} {-1 - wide} 62 {-1 - wide} Q{76 + wide} {-1 - wide} {77 + wide} 13 L{75 + wide} {low} Q62 {low + 6} {50 - wide} {low} Z", hair)
        out += flat(f"M69 2 Q76 6 76 14 L74 {low} L68 {low + 2} Q73 16 69 2 Z", INK, 0.22)
    if style == "pony":
        out += path("M58 10 Q66 8 68 14 Q72 30 64 42 Q56 32 57 18 Z", hair)
    elif style == "bun":
        out += ball(63, 8, 7, hair, 1.8)
    elif style == "braids":
        out += path("M58 22 L66 22 L67 48 Q62 51 59 48 Z", hair, 1.8)
    if p.get("hat") in ("patrol", "garrison", "cap", "chef", "service"):
        c, s = ("#f1efe6", "#c4c3bd") if p["hat"] == "chef" else CLOTH[p.get("hat_color", "olive")]
        out += path("M48.6 12 Q48 -4 63 -4 Q78 -4 77.6 12 Q63 17 48.6 12 Z", c) + stroke("M49 9 Q63 14 77 9", s, 1.8)
    if p.get("headset"):
        out += stroke("M49 15 Q50 -3 63 -3 Q76 -3 77 15", "#3a3d46", 3) + ball(49.5, 18, 4, "#3a3d46", 1.6) + ball(76.5, 18, 4, "#3a3d46", 1.6)
    return out


def chair_back():
    """What stands between the viewer and who works at a desk."""
    return path("M50 74 Q62 69 75 73 L77 97 Q63 102 49 98 Z", "#3b4150") + flat("M69 73 L74.6 74 L76 96 L69 98 Z", "#2a2e3a")


def chair_legs():
    return (stroke("M63 99 L63 109", INK, 6) + stroke("M63 99 L63 108", "#5a606c", 2.4)
            + "".join(stroke(f"M63 109 L{x} {y}", INK, 4.6) for x, y in ((48, 113), (57, 118), (72, 117), (79, 111))))


def sitter(p, turned=None):
    """At a desk up and to the right, seen from behind. `turned`: the head, and
    so the face, to one side, for somebody who comes by."""
    light, shade = CLOTH[p["top"]]
    skin, dim = SKIN[p["skin"]]
    bare = p.get("sleeves", "long") != "long"
    thigh = CLOTH[p["legs"]][1]
    out = chair_legs() + limb([(66, 96), (86, 88), (88, 104)], 10, thigh)
    out += limb([(77, 64), (88, 76), (98, 70)], 7, dim if bare else shade) + ball(99, 69, 4, dim)
    if bare:
        out += limb([(77, 64), (82, 70)], 8.5, shade)
    out += path("M47 62 Q62 55 79 62 L80 97 Q63 102 47 97 Z", light) + flat("M70 59 L78 62 L79 96 L71 98 Z", shade)
    out += limb([(50, 64), (42, 78), (50, 86)], 7, skin if bare else light)
    if bare:
        out += limb([(50, 64), (46, 71)], 8.5, light)
    face = {None: nape(p), "left": head(p), "right": f'<g transform="translate(126 0) scale(-1 1)">{head(p)}</g>'}[turned]
    return out + f'<g transform="translate(0 29)">{face}</g>' + chair_back()


def slumped(p):
    """The same one, the head on the arms on the desk."""
    light, shade = CLOTH[p["top"]]
    skin, dim = SKIN[p["skin"]]
    flesh = skin if p.get("sleeves", "long") != "long" else light
    out = chair_legs() + limb([(66, 96), (86, 88), (88, 104)], 10, CLOTH[p["legs"]][1])
    out += limb([(92, 74), (112, 72), (104, 62)], 7, dim if flesh == skin else shade)
    out += path("M47 92 Q52 72 80 62 Q96 62 97 76 Q86 92 78 99 Q60 102 47 97 Z", light)
    out += flat("M84 64 Q96 64 96 76 Q86 92 78 98 L70 99 Q86 82 84 64 Z", shade)
    out += f'<g transform="translate(44 40) rotate(38 63 18)">{nape(p)}</g>'
    out += limb([(80, 74), (92, 86), (110, 78)], 7, flesh) + ball(111, 77, 4, skin)
    return out + chair_back()


def seated(p):
    """On a couch or a bench, facing us."""
    light, shade = CLOTH[p["legs"]]
    shoe = p.get("shoes", "#26232a")
    out = f'<g transform="translate(-4 2)">{shoes(shoe)}</g>'
    out += limb([(71, 90), (64, 97), (66, 109)], 11, shade) + limb([(57, 88), (47, 95), (49, 105)], 11, light)
    return out + f'<g transform="translate(0 24)">{torso(p)}{arms(p)}{held(p)}{head(p)}</g>'


def holding(p, other):
    """Somebody in tears, and who holds them."""
    light, shade = CLOTH[other["top"]]
    out = f'<g transform="translate(-13 0)">{figure(dict(other, pose="sides"))}</g>'
    bowed = dict(p, pose="sides", eyes="shut", mouth="frown", holds=None)
    body = legs(bowed) + torso(bowed) + arms(bowed) + f'<g transform="translate(-7 6) rotate(-16 63 30)">{head(bowed)}</g>'
    out += f'<g transform="translate(13 4)">{body}</g>'
    return out + limb([(64, 42), (80, 52), (88, 46)], 7, light) + ball(89, 45, 4.2, SKIN[other["skin"]][0])


def outline(img):
    """One dark line around the whole figure, so that it stands off any floor."""
    alpha = img.getchannel("A")
    grown = alpha.filter(ImageFilter.MaxFilter(2 * BIG + 1))
    rim = Image.new("RGBA", img.size, tuple(int(INK[i:i + 2], 16) for i in (1, 3, 5)) + (255,))
    rim.putalpha(grown)
    return Image.alpha_composite(rim, img)


def draw(p, step=None, parts=None):
    svg = (f'<svg xmlns="http://www.w3.org/2000/svg" width="{SIZE * BIG}" height="{SIZE * BIG}" viewBox="-5 -15 138 138">'
           + (parts or (sleeper(p) if p.get("asleep") else figure(p, step))) + "</svg>")
    png = subprocess.run(["rsvg-convert", "-f", "png"], input=svg.encode(), capture_output=True, check=True).stdout
    img = outline(Image.open(io.BytesIO(png)).convert("RGBA"))
    small = img.convert("RGBa").resize((SIZE, SIZE), Image.LANCZOS).convert("RGBA")
    return small.quantize(64, method=Image.Quantize.FASTOCTREE, dither=Image.Dither.NONE)


SOLDIER = dict(top="olive", legs="drab", uniform=True, collar="vee", sleeves="short")
OPS = dict(top="navy", legs="navy", uniform=True, collar="shirt", headset=True)

PEOPLE = {
    # The dream base
    "pete": dict(SOLDIER, skin="brown", hair="short", hair_color="grey", moustache=True, wrinkles=True, pose="hold", holds="mug", mouth="smile"),
    "colonel": dict(top="dark olive", legs="dark olive", uniform=True, ribbons=True, collar="shirt", skin="pale", hair="short", hair_color="white", hat="service", hat_color="dark olive", wrinkles=True, mouth="frown", pose="hip", height=0.03),
    "henderson": dict(SOLDIER, skin="fair", hair="buzz", hair_color="blond", hat="patrol", pose="sides"),
    "dobbs": dict(SOLDIER, skin="pale", hair="short", hair_color="red", glasses=True, pose="both", holds="book", height=-0.04),
    "park": dict(OPS, skin="fair", hair="side", hair_color="black", pose="both", holds="tablet"),
    "ortiz": dict(OPS, skin="tan", hair="bun", hair_color="black", mouth="smile", pose="hold", holds="mug", height=-0.05),
    "vance": dict(OPS, skin="pale", hair="short", hair_color="chestnut", eyes="shut", mouth="frown"),
    "bell": dict(SOLDIER, skin="dark", hair="buzz", hair_color="black", hat="patrol", pose="crossed", mouth="flat", height=0.02),
    "pruitt": dict(top="khaki", legs="khaki", uniform=True, collar="shirt", skin="fair", hair="balding", hair_color="grey", moustache=True, pose="hold", holds="wrench", wrinkles=True),
    "amari": dict(top="white", legs="navy", coat=True, open="blue", cross=True, skin="brown", hair="braids", hair_color="black", pose="both", holds="folder", mouth="smile", height=-0.03),
    "lusk": dict(top="black", legs="black", collar="priest", skin="dark", hair="balding", hair_color="grey", glasses=True, pose="both", holds="book", mouth="smile"),
    "tran": dict(top="white", legs="slate", apron="white", skin="fair", hair="short", hair_color="black", hat="chef", pose="hold", holds="ladle", mouth="smile", height=-0.03),
    "dunn": dict(top="grey", legs="black", shorts=True, sleeves="short", skin="pale", hair="buzz", hair_color="brown", pose="hold", holds="dumbbell", shoes="#d8d8dc"),
    "haas": dict(top="grey", legs="black", shorts=True, sleeves="short", skin="fair", hair="pony", hair_color="blond", pose="sides", shoes="#d0d4dc", mouth="open", height=-0.04),
    "okoye": dict(top="grey", legs="black", shorts=True, sleeves="short", skin="dark", hair="buzz", hair_color="black", pose="hip", shoes="#d8d8dc", height=0.04),
    "petrov": dict(top="drab", legs="drab", collar="shirt", skin="pale", hair="short", hair_color="brown", beard=True, pose="hold", holds="wrench"),
    "lindqvist": dict(OPS, skin="pale", hair="bob", hair_color="blond", glasses=True, pose="both", holds="tablet", height=-0.04),
    "osei": dict(OPS, skin="dark", hair="afro", hair_color="black", headset=False, pose="hold", holds="mug"),
    "kim": dict(SOLDIER, skin="fair", hair="short", hair_color="black", hat="garrison", pose="sides", mouth="smile", height=-0.05),
    "reyes": dict(SOLDIER, skin="tan", hair="short", hair_color="black", hat="garrison", pose="hold", holds="letter", mouth="open"),
    "nguyen": dict(SOLDIER, skin="fair", hair="pony", hair_color="black", pose="both", holds="tray", height=-0.05),
    "baker": dict(SOLDIER, skin="brown", hair="curly", hair_color="black", pose="hold", holds="cue", mouth="smile"),
    "shaw": dict(SOLDIER, top="white", uniform=False, skin="pale", hair="short", hair_color="chestnut", pose="hold", holds="sock", mouth="frown"),
    "matsuda": dict(SOLDIER, skin="fair", hair="side", hair_color="black", pose="phone", holds="phone"),
    "byrne": dict(SOLDIER, skin="pale", hair="curly", hair_color="red", pose="hold", holds="letter", mouth="frown"),
    "silva": dict(skin="tan", hair="short", hair_color="black", asleep=True),
    "sleeper_a": dict(skin="dark", hair="buzz", hair_color="black", asleep=True, blanket="dark olive"),
    "sleeper_b": dict(skin="pale", hair="bob", hair_color="brown", asleep=True),
    "ops_a": dict(OPS, skin="pale", hair="short", hair_color="brown"),
    "ops_b": dict(OPS, skin="dark", hair="bun", hair_color="black", height=-0.05),
    "ops_c": dict(OPS, skin="tan", hair="buzz", hair_color="black", glasses=True, pose="crossed"),
    "ops_d": dict(OPS, skin="fair", hair="bob", hair_color="chestnut", pose="both", holds="tablet", height=-0.04),
    "ops_e": dict(OPS, skin="brown", hair="curly", hair_color="black", pose="hold", holds="mug"),
    "ops_f": dict(OPS, skin="pale", hair="pony", hair_color="blond", pose="both", holds="folder", mouth="open", height=-0.06),
    "ops_g": dict(OPS, skin="pale", hair="balding", hair_color="grey", glasses=True, wrinkles=True, pose="hold", holds="mug"),
    "ops_h": dict(OPS, skin="dark", hair="buzz", hair_color="black", beard=True, pose="sides", height=0.03),
    "ops_i": dict(OPS, skin="tan", hair="pony", hair_color="red", pose="crossed", height=-0.03),
    # The lake
    "claude_lake": dict(top="water", legs="water", gown=True, collar="vee", skin="moon", hair="long", hair_color="moon", pose="both", mouth="smile", height=0.03),
    # The city
    "marguerite": dict(top="plum", legs="black", coat=True, scarf="mustard", skin="pale", hair="bun", hair_color="white", glasses=True, wrinkles=True, mouth="smile", height=-0.08),
    "bao": dict(top="black", legs="denim", apron="green", collar="vee", skin="fair", hair="side", hair_color="black", glasses=True, pose="hold", holds="mug", mouth="smile"),
    "dev": dict(top="slate", legs="denim", collar="hood", lanyard="STRIVER", skin="brown", hair="curly", hair_color="black", pose="phone", holds="phone", mouth="smile", shoes="#e6e4de"),
    "roberto": dict(top="cream", legs="khaki", vest="brown", collar="shirt", skin="tan", hair="side", hair_color="grey", moustache=True, hat="cap", hat_color="brown", mouth="smile"),
    "juno": dict(top="black", legs="denim", collar="hood", skin="fair", hair="bob", hair_color="pink", pose="hip", mouth="smile", height=-0.06, shoes="#c0322c"),
    "couple": dict(top="blue", legs="khaki", collar="shirt", skin="fair", hair="short", hair_color="chestnut", pose="sides", mouth="smile"),
    "couple_2": dict(top="rose", legs="denim", skirt="cream", skin="brown", hair="long", hair_color="black", mouth="smile", height=-0.05),
    "stop": dict(top="green", legs="denim", collar="hood", skin="pale", hair="long", hair_color="brown", glasses=True, pose="crossed", mouth="frown"),
    "faster": dict(top="orange", legs="black", collar="hood", skin="tan", hair="short", hair_color="black", pose="wave", mouth="open", shoes="#e6e4de"),
    "okafor": dict(top="grey", legs="black", vest="black", collar="shirt", skin="dark", hair="buzz", hair_color="black", headset=True, pose="crossed", height=0.04),
    "felix": dict(top="grey", legs="denim", collar="shirt", skin="pale", hair="side", hair_color="grey", pose="phone", holds="phone", mouth="frown"),
    "florist": dict(top="green", legs="denim", apron="cream", skin="tan", hair="pony", hair_color="chestnut", pose="both", holds="flowers", mouth="smile", height=-0.04),
    "sign_man": dict(top="brown", legs="slate", coat=True, skin="fair", hair="long", hair_color="grey", beard=True, pose="hold", holds="sign", mouth="open"),
    "tenant": dict(top="mustard", legs="denim", skin="fair", hair="bob", hair_color="teal", pose="hold", holds="mug"),
    "gym_1": dict(top="blue", legs="black", shorts=True, sleeves="short", skin="brown", hair="buzz", hair_color="black", pose="hold", holds="dumbbell", shoes="#e6e4de"),
    "gym_2": dict(top="rose", legs="black", sleeves="short", skin="pale", hair="pony", hair_color="red", pose="up", shoes="#e6e4de", height=-0.04),
    "folk_a": dict(top="red", legs="denim", collar="hood", skin="fair", hair="short", hair_color="brown", pose="phone", holds="phone"),
    "folk_b": dict(top="cream", legs="brown", coat=True, open="black", skin="dark", hair="afro", hair_color="black", bag=True, height=-0.04),
    "folk_c": dict(top="navy", legs="slate", collar="shirt", skin="tan", hair="side", hair_color="black", bag=True),
    "folk_d": dict(top="mustard", legs="denim", collar="vee", skin="pale", hair="long", hair_color="blond", pose="hold", holds="mug", height=-0.05),
    "folk_e": dict(top="grey", legs="black", collar="hood", skin="brown", hair="short", hair_color="black", hat="beanie", hat_color="red", pose="hip"),
    "folk_f": dict(top="plum", legs="plum", skirt="plum", skin="fair", hair="bun", hair_color="grey", scarf="cream", wrinkles=True, height=-0.07),
    "folk_g": dict(top="green", legs="khaki", collar="shirt", skin="dark", hair="buzz", hair_color="black", hat="cap", hat_color="orange", pose="wave", mouth="smile"),
    "folk_h": dict(top="white", legs="denim", sleeves="short", skin="tan", hair="curly", hair_color="brown", hat="sun", pose="sides", mouth="smile", height=-0.03),
}


# Who the player walks in "You Are a Cat".
LORRAINE = dict(top="mustard", legs="navy", coat=True, open="cream", scarf="green", skin="pale", hair="long", hair_color="chestnut", mouth="flat", shoes="#e9e7e0", height=-0.03)


# Who speaks in the dialogue box: assets/portraits/<name>.png, on a plain card.
PORTRAITS = {"lorraine": "#31566b", "marguerite": "#5b3f55", "dev": "#3d4a63", "roberto": "#5a4a34",
             "juno": "#2f4f4a", "felix": "#3f4650", "pete": "#3f4a34", "okafor": "#3a3f49", "bao": "#4b3a30", "claude_lake": "#1f4560"}


def portrait(p, card):
    """Head and shoulders of the same figure, close up."""
    scale = p.get("height", 0)
    svg = (f'<svg xmlns="http://www.w3.org/2000/svg" width="512" height="512" viewBox="{39 + 2 * scale} {-8 - 100 * scale} 48 48">'
           f'<rect x="0" y="-60" width="200" height="200" fill="{card}"/><circle cx="60" cy="16" r="30" fill="#ffffff" opacity=".07"/>'
           + figure(p) + "</svg>")
    png = subprocess.run(["rsvg-convert", "-f", "png"], input=svg.encode(), capture_output=True, check=True).stdout
    small = Image.open(io.BytesIO(png)).convert("RGB").resize((256, 256), Image.LANCZOS)
    return small.quantize(128, dither=Image.Dither.NONE)


# The two officers of assets/sprites/heroes, near enough from behind.
REX = dict(SOLDIER, skin="fair", hair="buzz", hair_color="brown", hat="garrison", sleeves="long")
KELL = dict(SOLDIER, skin="tan", hair="short", hair_color="black")

# How somebody looks who does not stand (`Place(look: ...)` in a scene file):
# assets/sprites/looks/<their picture>_<look>.png. The crew
# at the desks has two more pictures, the head turned to the `_left` or the `_right`.
LOOKS = {"sit": sitter, "asleep": slumped, "seat": seated}
AT_DESKS = ("park", "ortiz", "vance", "ops_a", "ops_b", "ops_c", "ops_d", "ops_e", "ops_f", "ops_g", "ops_h", "ops_i")


def draw_looks():
    folder = ROOT / "assets/sprites/looks"
    folder.mkdir(exist_ok=True)
    who = {name: PEOPLE[name] for name in AT_DESKS} | {"rex_harmon_idle": REX, "kell_fisher_idle": KELL}
    pictures = {(name, look): LOOKS[look](person) for name, person in who.items() for look in ("sit", "asleep")}
    for name in ("vance", "byrne", "colonel", "haas", "shaw"):
        pictures[name, "seat"] = seated(PEOPLE[name])
    for name in AT_DESKS:
        for side in ("left", "right"):
            pictures[name, f"sit_{side}"] = sitter(PEOPLE[name], side)
    pictures["ortiz", "held"] = holding(PEOPLE["ortiz"], PEOPLE["amari"])
    # Their chairs without them, 14 map pixels higher in the picture: furniture is
    # drawn that much lower than people. Cut down to what there is round the middle.
    chair = draw({}, parts=f'<g transform="translate(0 -34)">{chair_legs()}{chair_back()}</g>').convert("RGBA")
    left, top, right, bottom = chair.getbbox()
    dx, dy = (max(abs(a - SIZE // 2), abs(b - SIZE // 2)) + 2 for a, b in ((left, right), (top, bottom)))
    chair.crop((SIZE // 2 - dx, SIZE // 2 - dy, SIZE // 2 + dx, SIZE // 2 + dy)).save(ROOT / "assets/sprites/dream/desk_chair.png", optimize=True)
    for (name, look), parts in pictures.items():
        draw({}, parts=parts).save(folder / f"{name}_{look}.png", optimize=True)


def main() -> int:
    if "--looks" in sys.argv:
        draw_looks()
        for name in ("ops_e", "ops_f", "ops_g", "ops_h", "ops_i"):
            draw(PEOPLE[name]).save(OUT / f"{name}.png", optimize=True)
        return 0
    OUT.mkdir(parents=True, exist_ok=True)
    heroes = ROOT / "assets/sprites/heroes"
    draw(LORRAINE).save(heroes / "lorraine_idle.png", optimize=True)
    for name, card in PORTRAITS.items():
        who = LORRAINE if name == "lorraine" else PEOPLE[name]
        where = "portrait" if name == "claude_lake" else "city"
        portrait(who, card).save(ROOT / f"assets/portraits/{where}_{name}.png", optimize=True)
    for name, person in PEOPLE.items():
        draw(person).save(OUT / f"{name}.png", optimize=True)
    draw_looks()
    print(f"{len(PEOPLE)} people, {sum(f.stat().st_size for f in OUT.glob('*.png')) / 1000:.0f} kB")
    if "--sheet" in sys.argv:
        cols = 12
        names = list(PEOPLE)
        sheet = Image.new("RGBA", (cols * SIZE, -(-len(names) // cols) * SIZE), "#68707c")
        for i, name in enumerate(names):
            pic = Image.open(OUT / f"{name}.png").convert("RGBA")
            sheet.alpha_composite(pic, (i % cols * SIZE, i // cols * SIZE))
        sheet.save(sys.argv[sys.argv.index("--sheet") + 1])
    return 0


if __name__ == "__main__":
    sys.exit(main())
