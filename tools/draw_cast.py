#!/usr/bin/env python3
"""Draw the heroes and the feral monkeys as unit sprites.

    python3 tools/draw_cast.py [name ...]

Every figure is a set of jointed parts (tools/cast/rig.py) that a pose moves, so
its idle picture, walk sheet and attack sheet match. The heroes wear the head of
their own portrait. All look down and to the right, as the older sprites do; the
game mirrors them. Writes assets/sprites/heroes/, assets/sprites/looks/ and the
shots in assets/sprites/projectiles/.
Needs rsvg-convert, pngquant, Pillow and numpy.
"""

import sys
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))

from cast.rig import (  # noqa: E402
    INK,
    Part,
    Pose,
    blob,
    cel,
    ellipse,
    fill,
    grain,
    line,
    picture,
    render,
    save,
    sheet,
    tufts,
)

PORTRAITS = ROOT / "tools/asset_pipeline/originals/portraits"


# --------------------------------------------------------------------- heads


def portrait_head(slug, outline, white=False):
    """The head cut out of a portrait; `outline` in 512-pixel coordinates."""
    img = Image.open(PORTRAITS / f"hero_{slug}.png").convert("RGBA")
    k = img.width / 512
    mask = Image.new("L", img.size, 0)
    ImageDraw.Draw(mask).polygon([(x * k, y * k) for x, y in outline], fill=255)
    if white:
        # This one was painted on white paper: clear what the edge can reach.
        probe = Image.new("RGB", (img.width + 2, img.height + 2), (255, 255, 255))
        probe.paste(img.convert("RGB"), (1, 1))
        ImageDraw.floodfill(probe, (0, 0), (255, 0, 255), thresh=60)
        paper = Image.new("L", img.size, 255)
        paper.putdata(
            [0 if p == (255, 0, 255) else 255 for p in probe.crop((1, 1, img.width + 1, img.height + 1)).getdata()]
        )
        mask = ImageChops.multiply(mask, paper)
    img.putalpha(ImageChops.multiply(img.getchannel("A"), mask))
    img = img.crop(img.getchannel("A").point(lambda a: 255 if a > 40 else 0).getbbox())
    # Six times the size it is drawn at is plenty.
    img.thumbnail((400, 400), Image.LANCZOS)
    return img


# --------------------------------------------------------------------- poses

# Leg swing, lift, and the bob of the body for four steps of a walk.
WALK = [(24, 0, 0), (4, 4, -2.4), (-24, 0, 0), (-4, 4, -2.4)]


def biped_walk():
    out = []
    for i, (swing, lift, bob) in enumerate(WALK):
        near_up = lift if i == 1 else 0
        far_up = lift if i == 3 else 0
        out.append(
            Pose(
                {
                    "body": (swing * 0.08, 0, bob),
                    "near_leg": (-swing, 0, bob - near_up),
                    "far_leg": (swing, 0, bob - far_up),
                    "near_arm": (swing * 0.9, 0, 0),
                    "far_arm": (-swing * 0.7, 0, 0),
                    "head": (-swing * 0.08, 0, 0.6 if bob else 0),
                    "tail": (swing * 0.5, 0, 0),
                }
            )
        )
    return out


def thrust(strike_glow=("spark",)):
    """Draw back, lunge, hold, come back."""
    return [
        Pose({"body": (-9, -5, 1), "far_arm": (-34, -6, 2), "near_arm": (22, 0, 0), "head": (5, 0, 0), "tail": (10, 0, 0), "near_leg": (6, -2, 0), "far_leg": (-8, 0, 0)}),
        Pose({"body": (12, 1, 1), "far_arm": (-22, 3, -1), "near_arm": (34, 0, 0), "head": (-9, 1, 0), "tail": (-16, 0, 0), "near_leg": (24, -5, 0), "far_leg": (-22, 0, 0)}, set(strike_glow), at_x=-9),
        Pose({"body": (10, 0, 1.5), "far_arm": (-17, 2, 0), "near_arm": (30, 0, 0), "head": (-7, 1, 0), "tail": (-10, 0, 0), "near_leg": (22, -5, 0), "far_leg": (-20, -1, 0)}, {f"{g}2" for g in strike_glow}, at_x=-9),
        Pose({"body": (3, 2, 0.5), "far_arm": (4, 1, 0), "near_arm": (8, 0, 0), "head": (-2, 0, 0), "tail": (-3, 0, 0), "near_leg": (6, 0, 0), "far_leg": (-6, 1, 0)}),
    ]


# -------------------------------------------------------------------- Kelpie

OTTER = ("#5a2a12", "#8c4519", "#b4622a")
CREAM = ("#c9a566", "#ecd5a0", "#f8ebc6")
OLIVE = ("#343a17", "#59622a", "#7d8740")


def fur(d, colors, seed=1, angle=100, light=None, stroke=1.7):
    s, b, li = colors
    return cel(d, s, b, li, stroke=stroke, inside=grain(d, s, light or li, angle, seed))


def zigzag(x0, y0, x1, y1, n, amp, seed=0):
    import random

    r = random.Random(seed)
    pts = []
    for i in range(n + 1):
        t = i / n
        off = 0 if i in (0, n) else amp * (1 if i % 2 else -1) * r.uniform(0.5, 1.2)
        dx, dy = x1 - x0, y1 - y0
        ln = (dx * dx + dy * dy) ** 0.5
        pts.append((x0 + dx * t - dy / ln * off, y0 + dy * t + dx / ln * off))
    return "M" + "L".join(f"{x:.1f},{y:.1f}" for x, y in pts)


def spark(cx, cy, size, core="#ffffff", glow="#37e6ff", seed=0):
    import math

    s = ellipse(cx, cy, size * 0.95, size * 0.95, glow, 0).replace("/>", ' opacity="0.28"/>', 1)
    for k in range(6):
        a = k * math.tau / 6 + 0.35
        d = zigzag(cx, cy, cx + math.cos(a) * size, cy + math.sin(a) * size, 4, size * 0.16, seed + k)
        s += line(d, 3.4, glow) + line(d, 1.5, core)
    return s + ellipse(cx, cy, size * 0.3, size * 0.3, core)


KELPIE_CUT = [(30, 15), (445, 15), (440, 200), (418, 262), (398, 300), (345, 322), (300, 344), (245, 352), (196, 345), (158, 310), (112, 282), (30, 285)]


def kelpie():
    s, b, li = OTTER
    hot = "#d98a3c"
    tail = fur(blob([(52, 84), (40, 90, 1), (26, 99, 1.6), (13, 96, 1.6), (5, 85, 1), (13, 106, 1.6), (30, 114, 1.8), (48, 108, 1.4), (58, 99)], 2, 4, (-1, 0.2)), OTTER, 3, 200, hot)

    def leg(x, y, seed):
        thigh = blob([(x - 7, y - 4), (x + 7, y - 4), (x + 9, y + 8, 1.4), (x + 5, y + 15, 1), (x - 6, y + 15, 1), (x - 9, y + 7, 1.6)], seed, 4)
        foot = blob([(x - 7, y + 14), (x + 2, y + 11), (x + 13, y + 15), (x + 15, y + 20), (x + 4, y + 22), (x - 7, y + 21)], seed)
        return fur(thigh, OTTER, seed) + cel(foot, "#3a1a0c", "#74390f", "#a05a28") + line(f"M{x + 6},{y + 20}l1,-3M{x + 10.5},{y + 19.5}l0.6,-2.6", 1.3)

    torso = blob([(47, 58), (62, 53), (78, 56), (84, 68), (85, 84, 1), (80, 97, 2), (66, 101, 2.4), (52, 98, 2), (44, 85, 1), (44, 70)], 4, 4.2)
    chest = blob([(56, 54), (76, 54), (79, 70), (79, 90, 1.5), (70, 99, 2), (60, 93, 1.5), (57, 74)], 6, 3.6)
    vs, vb, vl = OLIVE
    web = "#7a4a26"
    vest = cel("M44,60Q52,52 60,54Q63,70 61,92Q51,94 42,88Q40,72 44,60Z", vs, vb, vl)
    vest += cel("M75,54Q83,57 87,66Q89,78 87,89Q80,93 74,92Q77,72 75,54Z", vs, vb, vl)
    vest += cel("M44,74L58,76L57.5,89L43.5,87Z", vs, "#6d7634", "#98a24f", (1.6, -1.6), 1.6) + line("M44,79L58,81", 1.6) + ellipse(51, 82, 1.2, 1.2, "#d8b25a")
    vest += cel("M77,76L87,74L86.5,87L76.5,89Z", vs, "#6d7634", "#98a24f", (1.6, -1.6), 1.6) + line("M77,80.6L87,78.6", 1.6) + ellipse(82, 82, 1.1, 1.1, "#d8b25a")
    vest += cel("M47,60L56,61L55.5,70L46,69Z", "#4a2c16", web, "#a86f3e", (1.2, -1.2), 1.5) + line("M50.5,61l-0.4,8", 1.2)
    vest += line("M42,91Q62,99 87,91", 5.4) + line("M42.6,91Q62,98.6 86.4,91", 2.8, web)
    vest += cel("M66,92.5h8v6h-8Z", "#8c6a24", "#e0ba62", None, (1, -1), 1.3)
    body = fur(torso, OTTER, 5) + cel(chest, *CREAM, stroke=0, inside=grain(chest, CREAM[0], CREAM[2], 95, 7, 5.5, 7)) + vest

    def arm(pts, seed, hand):
        paw = blob([(hand[0] - 5.8, hand[1] - 1), (hand[0], hand[1] - 5.4), (hand[0] + 5.8, hand[1]), (hand[0], hand[1] + 5.4)], seed)
        return fur(blob(pts, seed, 4), OTTER, seed, 105, hot) + cel(paw, "#3a1a0c", "#74390f", "#a05a28")

    near = arm([(43, 59), (51, 60), (53, 72), (48, 84, 1), (41, 88), (35, 82, 1.4), (36, 70, 1.8)], 11, (43, 89))
    rod = fill("M89,83L117,65L120,69.5L92,88Z", "#2b313a", 1.8) + line("M93,83L117,67.6", 1.2, "#5a6673") + fill("M89,83L99,76.6L102,81.4L92,88Z", "#a86f3e", 1.5)
    rod += line("M104,75l2.4,4M108.4,72.2l2.4,4M112.8,69.4l2.4,4", 2.2, "#f2c23c")
    rod += line("M118,66l6.5,-6.6M119.4,68.6l8,-3", 4.6) + line("M118,66l6.5,-6.6M119.4,68.6l8,-3", 2, "#d7e1e8") + ellipse(124.8, 59.4, 2.3, 2.3, "#6ff2ff") + ellipse(127, 65.6, 2.3, 2.3, "#6ff2ff")
    far = rod + arm([(78, 59), (86, 60), (93, 69, 1), (99, 76), (96, 83), (88, 82, 1.2), (80, 72)], 12, (95.5, 80.5))

    head = picture(portrait_head("kelpie", KELPIE_CUT), 27, -5, 77, mirror=True)
    return [
        Part("tail", (52, 95), tail, "body"),
        Part("far_leg", (75, 92), leg(75, 91, 21)),
        Part("near_leg", (55, 93), leg(55, 93, 22)),
        Part("body", (65, 97), body),
        Part("far_arm", (82, 63), far, "body"),
        Part("head", (66, 57), head, "body"),
        Part("near_arm", (47, 63), near, "body"),
        Part("spark", (122, 62), spark(121, 62, 13, seed=1), "far_arm", glow=True),
        Part("spark2", (122, 62), spark(121, 62, 9, seed=9), "far_arm", glow=True),
    ]


# --------------------------------------------------------------- the monkeys

APE = ("#3d2f3c", "#65505f", "#8d7284")
OLD_APE = ("#2e2a33", "#4c4653", "#756c7c")
FACE = ("#b0705a", "#dd9f80", "#f4c5a4")
RUST = ("#6b2f14", "#a9552a", "#d98a4e")


def ape_head(coat, seed, scar=False, bored=False):
    """Round ears, pale mask, heavy brow; the middle of the head is at 80, 40."""
    s, b, li = coat
    out = ""
    for x, y, r in ((52, 40, 9.5), (104, 31, 7)):
        ear = blob([(x - r, y), (x, y - r), (x + r, y), (x, y + r)], seed)
        out += cel(ear, s, b) + ellipse(x + (0.6 if x < 70 else -0.4), y + 0.5, r * 0.58, r * 0.62, FACE[1]) + ellipse(x + 0.4, y + 2, r * 0.3, r * 0.34, FACE[0])
    skull = blob([(55, 40, 2), (59, 25, 2.6), (71, 15, 3.6), (84, 13, 3.8), (97, 21, 2.4), (103, 34, 1.4), (102, 48, 1.4), (92, 60, 1.6), (76, 63, 2.6), (61, 55, 2.6)], seed, 4, (-0.6, -0.1))
    out += fur(skull, coat, seed + 1, 200)
    mask = blob([(68, 40), (69, 31), (77, 29), (85, 33), (92, 28), (99, 31), (101, 39), (99, 46), (101, 53), (92, 61), (78, 62), (68, 56), (67, 48)], seed)
    out += cel(mask, *FACE, stroke=1.3)
    # Eyes under one long brow.
    out += ellipse(78.5, 39, 5, 4.8, "#fff3c4", 1.4) + ellipse(93.5, 37.5, 4.2, 4.4, "#fff3c4", 1.3)
    if bored:
        out += f'<path d="M73.2,39.5Q78.5,32 84,39Z" fill="{FACE[0]}" stroke="{INK}" stroke-width="1.3"/>'
        out += f'<path d="M89,38Q93.5,31 98,37.2Z" fill="{FACE[0]}" stroke="{INK}" stroke-width="1.2"/>'
    out += ellipse(80.6, 40.4, 2.1, 2.3, INK) + ellipse(95, 39, 1.9, 2.1, INK)
    out += ellipse(81.3, 39.6, 0.7, 0.8, "#fff") + ellipse(95.6, 38.2, 0.6, 0.7, "#fff")
    out += line("M71,34.5Q79,30.5 85.6,36.4M89,35.6Q94,30 100,33", 3.6)
    out += line("M86.4,45.6l1.4,1.4M92,45l-1,1.4", 2)
    if bored:
        out += line("M74,54Q85,50.5 97,53", 2.2) + fill("M78,53.4l1.6,-4.6l2.6,3.8Z", "#fff6dc", 1.1) + line("M80,58.4Q86,57 91,58", 1.2, FACE[0])
    else:
        out += fill("M71,51Q85,53.5 98.5,49Q99,58.6 86,59.6Q73.5,59.4 71,51Z", "#54161a", 1.6)
        out += fill("M73,51.7L76,56.4L78.6,52.2L82,52.4L84,54.6L86.4,52.3L91,51.8L94,56L96.4,49.9Z", "#fff6dc")
        out += fill("M78,59L80.4,56L82.6,59.5M88,59.3L90.2,56.4L92,58.6", "#fff6dc")
    if scar:
        out += line("M71,26L79,47", 3.4) + line("M71.4,26.6L78.8,46.4", 1.6, "#f7c9b4") + line("M71.6,33l5,-2.4M74.6,41l5.4,-2.4", 1.5, "#f7c9b4")
    return out


def pipe_wrench():
    """Head up; the hand holds it at 100, 78."""
    s, b, li = RUST
    out = cel("M97,86L101,44L107,44.6L104,87Z", s, b, li, (1.4, -0.8), 1.8)
    out += line("M100.2,60l4.6,0.5M99.8,65l4.6,0.5M99.4,70l4.6,0.5", 1.3, s)
    out += cel("M97,46L96,36L103,29L118,30L119,37L108,37.6L107,41L119,42.4L118.4,48L108,49.6Z", "#4a4f57", "#8b949d", "#c5ced4", (1.6, -1.4), 1.9)
    return out + line("M110,37.4l0,-1.6M113,37.2l0,-1.6M116,37l0,-1.6M110,42.2l0,1.6M113,42.6l0,1.6M116,43l0,1.6", 1.2)


def board_club():
    """A stripped circuit board, held by its edge."""
    out = cel("M96,82L98,52L93,36L113,31L119,48L107,56L103,83Z", "#1c4a32", "#2f7a4c", "#58a868", (1.6, -1.4), 1.9)
    out += fill("M100,40L108,38L110,45L102,47Z", "#22262b", 1.1) + line("M99,52L106,50M100,57L104,56M112,37L114,43", 1.4, "#e2b84a")
    return out + ellipse(97.6, 41, 1.2, 1.2, "#e2b84a") + ellipse(101, 63, 1.1, 1.1, "#e2b84a") + line("M113,31l4,-4M117,38l5,-2.4", 1.5, "#c9803c")


def antenna_spear():
    out = line("M90,112L117,8", 4.8) + line("M90,112L105,54", 2.6, "#7b858e") + line("M105,54L113,24", 2, "#aeb8bf") + line("M113,24L117,8", 1.4, "#e1e8ec")
    out += ellipse(117.4, 6.6, 2.6, 2.6, "#dfe6ea", 1.5) + ellipse(105, 54, 2.3, 2.3, "#aeb8bf", 1.2) + ellipse(113, 24, 1.9, 1.9, "#d4dce1", 1.1)
    # A rag and a car badge tied below the tip.
    out += cel("M109,38L99,41L101,47L95,52L104,53L107,48Z", "#7c1f2c", "#c23b45", "#e8736c", (1, -1), 1.5)
    return out


def swoosh(d, color, core="#ffffff", width=5):
    return line(d, width, color).replace("/>", ' opacity="0.75"/>') + line(d, width * 0.4, core)


def burst(cx, cy, size, color="#ffcf5c", core="#ffffff"):
    """The star of a hit."""
    import math

    def star(r, k):
        pts = []
        for i in range(16):
            q = r * (1 if i % 2 == 0 else k) * (0.8 if i % 4 == 2 else 1)
            pts.append(f"{cx + q * math.cos(i * math.tau / 16 + 0.2):.1f},{cy + q * math.sin(i * math.tau / 16 + 0.2):.1f}")
        return "M" + "L".join(pts) + "Z"

    return fill(star(size, 0.45), color, 1.2) + fill(star(size * 0.6, 0.45), core)


def monkey(coat=APE, weapon=pipe_wrench, seed=40, thick=1.0, scar=False, bored=False, outfit="rope"):
    s, b, li = coat
    tail = line("M40,88C22,96 8,86 10,70C12,58 26,58 25,68C24.5,74 18,73 19,69", 7.6) + line("M40,88C22,96 8,86 10,70C12,58 26,58 25,68C24.5,74 18,73 19,69", 4.4, b)

    def foot(x, y, k):
        thigh = blob([(x - 9, y - 16), (x + 5, y - 18), (x + 11, y - 8, 1.4), (x + 5, y + 3, 1), (x - 5, y + 3, 1), (x - 11, y - 6, 1.8)], seed + k, 4)
        sole = blob([(x - 7, y + 2), (x + 2, y), (x + 13, y + 3), (x + 15, y + 7), (x + 3, y + 9), (x - 7, y + 8)], seed)
        return fur(thigh, coat, seed + k) + cel(sole, FACE[0], FACE[1], FACE[2]) + line(f"M{x + 7},{y + 7}l1,-2.6M{x + 11},{y + 7}l0.6,-2.2", 1.2)

    torso = blob([(34, 84, 2.4), (38, 68, 3), (50, 55, 3.4), (66, 50, 2), (80, 56), (85, 69), (80, 84, 1.4), (68, 95, 2), (50, 97, 2.4), (38, 93, 2)], seed + 3, 4.2, (-0.5, 0.6))
    belly = blob([(68, 60), (80, 60), (83, 71), (78, 84, 1), (67, 91, 1), (62, 80), (63, 68)], seed + 4)
    body = fur(torso, coat, seed + 5, 120) + cel(belly, *FACE, stroke=0)
    body += line("M66,70Q73,73 81,70M66,77Q73,80 80,76.6", 1.3, FACE[0])
    if outfit == "rope":
        body += line("M37,86Q56,98 80,85", 4.6) + line("M37,86Q56,98 80,85", 2.4, "#c2a26a") + cel("M60,91L73,89.6L75,104L68,101L63,106Z", "#50402f", "#8c7350", "#b89a6c", (1, -1), 1.5)
    else:
        hood = {"hoodie": ("#7a1f4e", "#b8387a", "#e06aa3"), "chief": ("#3a2a5e", "#5f479a", "#8f76cc")}[outfit]
        body += cel("M36,72Q44,55 62,50Q69,60 66,76L69,95L62,91L58,98L52,92L45,97L41,89L34,88Z", *hood)
        body += cel("M78,54Q88,60 87,73L85,88L81,83L77,88Q80,70 78,54Z", *hood)
        body += line("M66,57l1.6,12", 1.6, "#f3e6d0")
        if outfit == "chief":
            # A necklace of dead graphics cards.
            body += line("M60,56Q72,74 84,58", 3.4) + line("M60,56Q72,74 84,58", 1.5, "#d8b25a")
            for x, y, r in ((65, 64, 14), (75, 66, -6)):
                body += f'<g transform="rotate({r} {x} {y})">' + cel(f"M{x - 5},{y - 1}h10v9h-10Z", "#14512f", "#2f8a52", "#6ec583", (1, -1), 1.4) + ellipse(x, y + 3.5, 2.6, 2.6, "#1a1d22", 0.8) + "</g>"

    def arm(shoulder, elbow, hand, w, k):
        (x0, y0), (x1, y1), (x2, y2) = shoulder, elbow, hand
        w *= thick
        d = blob([(x0 - w, y0), (x0, y0 - w), (x0 + w, y0), (x1 + w * 0.95, y1, 1), (x2 + w * 0.72, y2), (x2 - w * 0.72, y2), (x1 - w, y1, 2.2)], seed + k, 4)
        fist = blob([(x2 - 6.4 * thick, y2), (x2, y2 - 5.6 * thick), (x2 + 6.4 * thick, y2), (x2, y2 + 6 * thick)], seed)
        return fur(d, coat, seed + k, 100) + cel(fist, *FACE) + line(f"M{x2 - 1},{y2 + 4.6}l0.4,-3.4M{x2 + 2.4},{y2 + 4}l0.2,-3", 1.2)

    # The near arm hangs to the ground, the far one swings the weapon.
    near = arm((46, 63), (38, 84), (43, 105), 7.6, 6)
    far = weapon() + arm((80, 62), (93, 74), (100, 79), 6.6, 7)
    swing = swoosh("M86,12Q124,24 124,70", "#ffe9bd")
    hit = burst(124, 86, 11)
    if weapon is antenna_spear:
        swing = swoosh("M92,60L128,57M96,68L122,66", "#ffe9bd", width=3.6)
        hit = burst(135, 62, 10)
    if outfit == "chief":
        near += line("M33,79L45,82", 5) + line("M33.4,79L44.8,81.8", 2.6, "#d8b25a")
    return [
        Part("tail", (42, 88), tail, "body"),
        Part("far_leg", (70, 88), foot(72, 104, 8)),
        Part("near_leg", (50, 90), foot(52, 106, 9)),
        Part("body", (58, 94), body),
        Part("far_arm", (80, 62), far, "body"),
        Part("head", (72, 56), f'<g transform="translate(-3,-1)">{ape_head(coat, seed + 10, scar, bored)}</g>', "body"),
        Part("near_arm", (46, 63), near, "body"),
        Part("swing", (100, 79), swing, "body", glow=True),
        Part("hit", (100, 79), hit, "body", glow=True),
    ]


def lope():
    """Knuckle walk: near fist and far foot together, a rocking back."""
    out = []
    for i, (swing, lift, bob) in enumerate(WALK):
        out.append(
            Pose(
                {
                    "body": (swing * 0.16, 0, bob * 1.2),
                    "near_leg": (-swing * 0.9, 0, bob - (lift if i == 1 else 0)),
                    "far_leg": (swing * 0.9, 0, bob - (lift if i == 3 else 0)),
                    "near_arm": (swing * 0.95 + 4, 0, 0),
                    "far_arm": (-swing * 0.35, 0, 0),
                    "head": (-swing * 0.14, 0, 1 if bob else 0),
                    "tail": (swing * 0.6, 0, 0),
                }
            )
        )
    return out


def smash():
    """Weapon up, down in front, hold, lift again."""
    down = {"body": (12, -2, 1), "near_arm": (26, 0, 0), "head": (-8, 0, 1), "tail": (-18, 0, 0), "near_leg": (16, -6, 0), "far_leg": (-18, -2, 0)}
    return [
        Pose({"body": (-10, -6, 0), "far_arm": (-38, 2, -10), "near_arm": (-14, 0, 0), "head": (6, -3, 1), "tail": (14, 0, 0), "near_leg": (4, -4, 0), "far_leg": (-6, -4, 0)}, at_x=-6),
        Pose({**down, "far_arm": (40, -3, 0)}, {"swing"}, at_x=-14),
        Pose({**down, "far_arm": (52, -4, 1)}, {"hit"}, at_x=-14),
        Pose({"body": (3, -2, 0.5), "far_arm": (14, 0, 0), "near_arm": (8, 0, 0), "head": (-2, 0, 0), "tail": (-4, 0, 0), "near_leg": (6, -2, 0), "far_leg": (-6, -2, 0)}, at_x=-8),
    ]


def jab():
    """The spear laid level, drawn back, driven home."""
    low = {"body": (11, -2, 1), "near_arm": (30, 0, 0), "head": (-8, 0, 1), "tail": (-16, 0, 0), "near_leg": (18, -6, 0), "far_leg": (-20, -2, 0)}
    return [
        Pose({"body": (-8, -4, 0), "far_arm": (66, -26, 2), "near_arm": (-12, 0, 0), "head": (6, 0, 0), "tail": (12, 0, 0), "near_leg": (6, -4, 0), "far_leg": (-6, -2, 0)}, at_x=-6),
        Pose({**low, "far_arm": (56, -8, -3)}, {"swing"}, at_x=-22),
        Pose({**low, "far_arm": (57, -10, -3)}, {"hit"}, at_x=-22),
        Pose({"body": (3, -2, 0.5), "far_arm": (24, -4, 0), "near_arm": (8, 0, 0), "head": (-2, 0, 0), "tail": (-4, 0, 0), "near_leg": (6, -2, 0), "far_leg": (-6, -2, 0)}, at_x=-12),
    ]


# --------------------------------------------------------- the other heroes

STEEL = ("#2f353d", "#5d6873", "#96a3ae")
BRONZE = ("#43321c", "#7f6236", "#b8955a")
SLATE = ("#25222e", "#4a4557", "#7b7590")
CALICO = ("#c9b79a", "#f1e6d2", "#fffaf0")
MOUSE = ("#7d7a74", "#b3aea6", "#d9d5cd")

HEADS = {
    "patches": ([(85, 55), (455, 90), (450, 190), (425, 290), (412, 335), (345, 385), (245, 412), (165, 398), (132, 350), (130, 300), (85, 290)], False),
    "felix_nine": ([(122, 96), (165, 98), (208, 128), (300, 130), (352, 122), (388, 118), (386, 165), (372, 205), (366, 262), (330, 290), (292, 312), (255, 332), (228, 340), (198, 326), (168, 300), (140, 275), (90, 285), (90, 240), (140, 235), (138, 185), (126, 135)], False),
    "thimble": ([(180, 45), (250, 32), (345, 45), (372, 100), (376, 140), (425, 110), (468, 150), (462, 215), (432, 252), (398, 262), (392, 292), (360, 312), (318, 335), (280, 345), (245, 365), (215, 392), (185, 372), (163, 330), (150, 300), (156, 252), (118, 236), (86, 180), (92, 120), (150, 104), (168, 118)], True),
    "mother_granite": ([(0, 0), (512, 0), (512, 262), (440, 300), (352, 334), (300, 354), (240, 368), (180, 362), (110, 332), (0, 292)], False),
    "ironjaw": ([(98, 52), (150, 30), (262, 40), (300, 66), (318, 104), (352, 132), (362, 186), (352, 232), (300, 286), (252, 292), (180, 290), (110, 292), (44, 262), (28, 210), (62, 110)], False),
    "rex_solstice": ([(0, 0), (512, 0), (512, 262), (420, 300), (352, 345), (300, 372), (230, 388), (165, 372), (110, 332), (0, 262)], False),
}


def head_of(slug, x, y, w):
    cut, white = HEADS[slug]
    return picture(portrait_head(slug, cut, white), x, y, w, mirror=True)


def patched(d, colors, spots, seed=1, angle=100):
    """Calico: big patches of other fur on a light coat."""
    s, b, li = colors
    marks = grain(d, s, li, angle, seed)
    for pts, coat in spots:
        p = blob([(*q, 1.6) for q in pts], seed + 3, 3.4)
        marks += fill(p, coat[1]) + f'<g opacity="0.8">{grain(p, coat[0], coat[2], angle, seed + 4)}</g>'
    return cel(d, s, b, li, inside=marks)


GINGER = ("#b05a1c", "#e08a32", "#f4b566")
SOOT = ("#2b2422", "#4a403c", "#6e625c")


def patches():
    coat = CALICO
    tail_d = blob([(48, 88), (38, 92), (26, 88), (20, 76), (22, 60), (16, 57), (11, 68), (12, 86), (22, 100), (40, 103), (52, 98)], 3, 4)
    tail = patched(tail_d, coat, [([(10, 54), (26, 54), (24, 72), (10, 74)], SOOT), ([(18, 88), (32, 86), (34, 104), (20, 104)], GINGER)], 3, 200)

    def leg(x, y, seed, spot):
        thigh = blob([(x - 7, y - 4), (x + 6, y - 4), (x + 8, y + 7, 1), (x + 4, y + 15), (x - 5, y + 15), (x - 8, y + 7, 1.2)], seed, 4)
        foot = blob([(x - 6, y + 14), (x + 2, y + 11), (x + 11, y + 15), (x + 13, y + 20), (x + 3, y + 22), (x - 6, y + 21)], seed)
        return patched(thigh, coat, [([(x - 9, y - 6), (x + 9, y - 6), (x + 6, y + 6), (x - 8, y + 9)], spot)], seed) + cel(foot, *coat) + line(f"M{x + 5},{y + 20}l0.8,-3M{x + 9},{y + 19.6}l0.6,-2.6", 1.2)

    torso = blob([(48, 60), (62, 55), (77, 58), (82, 70), (82, 86, 1), (77, 97, 1.6), (64, 100, 1.8), (52, 97, 1.4), (46, 85, 1), (45, 71)], 4, 4.2)
    body = patched(torso, coat, [([(42, 56), (57, 56), (59, 72), (50, 84), (42, 82)], GINGER), ([(74, 66), (86, 64), (86, 92), (76, 94)], SOOT)], 5)
    # A scout's strap with a radio, and nothing else to weigh her down.
    body += line("M50,60L80,90", 5.4) + line("M50,60L80,90", 3, "#4b5560")
    body += cel("M69,83L80,80L83,91L72,94Z", *STEEL, (1.2, -1.2), 1.5) + ellipse(76, 87, 2.6, 2.6, "#5fe6ff", 1.1)

    def arm(pts, seed, hand, spot):
        d = blob(pts, seed, 4)
        paw = blob([(hand[0] - 5.4, hand[1]), (hand[0], hand[1] - 5), (hand[0] + 5.4, hand[1]), (hand[0], hand[1] + 5)], seed)
        x, y = pts[0]
        return patched(d, coat, [([(x - 8, y - 4), (x + 12, y - 4), (x + 10, y + 12), (x - 9, y + 12)], spot)], seed) + cel(paw, *coat) + line(f"M{hand[0] - 1},{hand[1] + 4}l0.4,-3M{hand[0] + 2.4},{hand[1] + 3.6}l0.2,-2.8", 1.1)

    near = arm([(45, 62), (52, 63), (53, 74), (49, 85), (42, 88), (37, 83), (39, 72)], 11, (44, 89), SOOT)
    far = arm([(77, 62), (84, 62), (92, 70), (99, 74), (97, 81), (89, 81), (80, 74)], 12, (98, 77), GINGER)
    claws = "".join(swoosh(f"M{96 + k * 7},{42 + k * 3}Q{122 + k * 3},{56 + k * 5} {102 + k * 6},{92 + k * 2}", "#8fe9ff", width=4) for k in range(3))
    head = head_of("patches", 26, -4, 80)
    return [
        Part("tail", (50, 95), tail, "body"),
        Part("far_leg", (73, 92), leg(73, 92, 21, SOOT)),
        Part("near_leg", (55, 93), leg(55, 93, 22, GINGER)),
        Part("body", (64, 97), body),
        Part("far_arm", (80, 65), far, "body"),
        Part("head", (66, 60), head, "body"),
        Part("near_arm", (48, 65), near, "body"),
        Part("spark", (100, 70), claws, "", glow=True),
        Part("spark2", (100, 70), burst(116, 74, 9, "#8fe9ff"), "", glow=True),
    ]


def plate(d, metal, shift=(2.2, -2.2), inside=""):
    return cel(d, *metal, shift=shift, stroke=1.9, inside=inside)


def lamp(x, y, w, h, color, rot=0):
    return f'<g transform="rotate({rot} {x} {y})">' + fill(f"M{x - w / 2},{y - h / 2}h{w}v{h}h{-w}Z", color, 1.3) + fill(f"M{x - w / 4},{y - h / 4}h{w / 2}v{h / 2}h{-w / 2}Z", "#ffffff") + "</g>"


def suit_leg(x, y, metal, light):
    """A powered boot and shin."""
    out = plate(f"M{x - 8},{y - 8}L{x + 8},{y - 8}L{x + 9},{y + 4}L{x - 9},{y + 4}Z", metal)
    out += plate(f"M{x - 9},{y + 2}L{x + 9},{y + 2}L{x + 11},{y + 14}L{x + 17},{y + 18}L{x + 17},{y + 23}L{x - 11},{y + 23}L{x - 11},{y + 12}Z", metal)
    out += line(f"M{x - 10},{y + 18}L{x + 16},{y + 18.6}", 1.5) + lamp(x + 1, y + 9, 5, 4, light)
    return out


def suit_body(metal, light, wide=0):
    """Chest, waist and shoulder yoke of a powered suit."""
    w = wide
    out = plate(f"M{46 - w},82L{84 + w},82L{80 + w},99L{50 - w},99Z", (metal[0], metal[0], metal[1]))
    out += plate(f"M{40 - w},58L{52 - w},50L{80 + w},50L{90 + w},58L{88 + w},78L{76 + w},88L{54 - w},88L{42 - w},78Z", metal)
    out += line(f"M{42 - w},70L{56},74L{76},74L{89 + w},69M56,74L58,88M76,74L74,88", 1.7)
    for x, y in ((48 - w, 63), (84 + w, 63), (60, 80), (72, 80), (54 - w, 96), (76 + w, 96)):
        out += ellipse(x, y, 1.5, 1.5, metal[0]) + ellipse(x + 0.4, y - 0.4, 0.7, 0.7, metal[2])
    out += line(f"M{52 - w},51L{60},58L{72},58L{80 + w},51", 1.5) + line(f"M{44 - w},60L{50 - w},54", 1.6, "#ffffff").replace("/>", ' opacity="0.45"/>')
    out += lamp(66, 80.5, 9, 5, light) + line(f"M{50 - w},93L{80 + w},93", 1.5)
    return out


def suit_arm(shoulder, hand, metal, r=11):
    """Round shoulder plate, elbow, gauntlet."""
    (x, y), (hx, hy) = shoulder, hand
    mx, my = (x + hx) / 2, (y + hy) / 2
    out = line(f"M{x},{y}L{hx},{hy}", 14) + line(f"M{x},{y}L{hx},{hy}", 10, metal[0])
    out += plate("M" + "L".join(f"{mx + dx},{my + dy}" for dx, dy in ((-7, -5), (6, -6), (8, 5), (-6, 7))) + "Z", metal)
    out += plate("M" + "L".join(f"{hx + dx},{hy + dy}" for dx, dy in ((-7, -7), (6, -8), (9, 1), (5, 8), (-6, 8), (-9, 1))) + "Z", metal)
    out += line(f"M{hx - 7},{hy + 1}L{hx + 7},{hy}M{hx - 2},{hy + 2}l0,5M{hx + 2.4},{hy + 2}l0,5", 1.4)
    out += plate("M" + "L".join(f"{x + dx * r / 11},{y + dy * r / 11}" for dx, dy in ((-11, 2), (-9, -8), (0, -12), (9, -8), (11, 2), (6, 8), (-7, 8))) + "Z", metal)
    return out + line(f"M{x - 9 * r / 11},{y + 1}L{x + 9 * r / 11},{y + 1}", 1.6)


def felix_nine():
    blue = "#38c8ff"
    pack = plate("M30,32L46,24L88,24L102,32L100,62L32,62Z", STEEL) + plate("M22,40L34,34L36,58L24,60Z", STEEL) + lamp(29, 47, 5, 8, blue)
    pack += line("M38,26L30,4", 4.2) + line("M38,26L30,4", 1.8, "#9aa6b0") + ellipse(30, 4, 2.4, 2.4, "#ff5a4a", 1.4)
    # The left arm is dead: it hangs, with a cable out.
    near = suit_arm((38, 62), (32, 92), STEEL, 13) + line("M36,78q-9,3 -5,9", 3.4) + line("M36,78q-9,3 -5,9", 1.5, "#e0a03c")
    gun = plate("M88,70L112,64L116,78L92,86Z", STEEL) + plate("M110,61L122,58.6L126,76L114,80Z", STEEL) + ellipse(123.6, 67.6, 3.6, 7.2, "#123049", 1.6, -13) + ellipse(124, 67.6, 2, 4.6, blue, 0, -13)
    far = gun + suit_arm((88, 58), (94, 76), STEEL, 11) + lamp(104, 73.4, 7, 4, blue, -14)
    collar = plate("M44,58Q66,72 88,56L90,64Q66,82 42,66Z", STEEL) + line("M50,65Q66,74 83,62.6", 2.4, blue)
    blast = burst(136, 63, 13, "#5fdcff") + ellipse(136, 63, 4, 4, "#fff")
    return [
        Part("tail", (66, 60), pack, "body"),
        Part("far_leg", (77, 92), suit_leg(77, 91, STEEL, blue)),
        Part("near_leg", (53, 93), suit_leg(53, 93, STEEL, blue)),
        Part("body", (65, 97), suit_body(STEEL, blue, 2)),
        Part("far_arm", (88, 58), far, "body"),
        Part("head", (66, 58), head_of("felix_nine", 36, 2, 62) + collar, "body"),
        Part("near_arm", (38, 62), near, "body"),
        Part("spark", (122, 68), blast, "far_arm", glow=True),
        Part("spark2", (122, 68), burst(134, 64, 8, "#5fdcff"), "far_arm", glow=True),
    ]


def recoil():
    """A gun arm: aim, fire, kick back, settle."""
    return [
        Pose({"far_arm": (4, -2, 0), "body": (2, 0, 0)}, at_x=-6),
        Pose({"far_arm": (-2, -5, 0), "body": (-4, -2, 0), "head": (2, 0, 0), "tail": (0, -1, 0)}, {"spark"}, at_x=-10),
        Pose({"far_arm": (-8, -8, -1), "body": (-7, -4, 0.5), "head": (4, 0, 0), "tail": (0, -2, 0)}, {"spark2"}, at_x=-10),
        Pose({"far_arm": (-3, -3, 0), "body": (-2, -1, 0), "head": (1, 0, 0)}, at_x=-6),
    ]


def thimble():
    coat = OLIVE
    tail = line("M50,98C34,110 16,108 12,94C10,86 16,80 20,84", 6) + line("M50,98C34,110 16,108 12,94C10,86 16,80 20,84", 3, "#d39a8a")

    def leg(x, y, seed):
        shin = blob([(x - 5, y), (x + 5, y), (x + 5, y + 14), (x - 5, y + 14)], seed)
        foot = blob([(x - 6, y + 13), (x + 2, y + 11), (x + 12, y + 15), (x + 15, y + 20), (x + 3, y + 22), (x - 6, y + 21)], seed)
        return cel(shin, *MOUSE) + cel(foot, "#a5695c", "#d39a8a", "#ebbdae")

    # The coat is three sizes too big: it nearly hides the feet.
    body = cel("M48,56L62,52L78,55L86,72L92,106L82,109L78,105L70,110L62,106L54,110L46,106L38,107L42,76Z", *coat, inside=line("M44,80l-2,24M54,84l-1,22M80,82l5,22", 1.4, coat[0]))
    body += cel("M60,54L74,54L72,74L66,82L60,72Z", *MOUSE, stroke=1.3) + cel("M48,56L60,53L66,80L58,76L48,68Z", *coat) + cel("M76,54L84,60L84,70L74,78L66,80Z", *coat)
    body += line("M66,80L67,107", 1.7) + line("M43,88Q66,95 88,86", 5) + line("M43,88Q66,95 88,86", 2.6, "#7a4a26") + cel("M63,87.6h8v7h-8Z", "#8c6a24", "#e0ba62", None, (1, -1), 1.3)
    body += ellipse(76, 64, 2, 2, "#f0cd62", 1) + ellipse(80, 68, 1.8, 1.8, "#e8635a", 1)

    def sleeve(pts, seed, hand):
        paw = blob([(hand[0] - 5, hand[1]), (hand[0], hand[1] - 5), (hand[0] + 5, hand[1]), (hand[0], hand[1] + 5)], seed)
        return cel(paw, "#a5695c", "#d39a8a", "#ebbdae") + cel(blob(pts, seed), *coat)

    near = sleeve([(44, 60), (53, 60), (55, 74), (52, 88), (42, 91), (34, 85), (38, 72)], 11, (43, 92)) + line("M35,83L51,87", 1.6, "#f0cd62")
    needle = line("M92,84L124,40", 5.2) + line("M92,84L124,40", 2.8, "#c3ced6") + line("M93.4,82.6L124,40", 1, "#ffffff") + line("M88,77L100,86", 5) + line("M88,77L100,86", 2.6, "#d8b25a")
    far = needle + sleeve([(78, 60), (86, 62), (94, 72), (97, 80), (90, 86), (82, 80), (78, 72)], 12, (96, 82))
    slash = swoosh("M112,18Q138,46 118,86", "#f4f7ff", width=5)
    return [
        Part("tail", (50, 98), tail, "body"),
        Part("far_leg", (74, 94), leg(73, 92, 21)),
        Part("near_leg", (57, 95), leg(56, 93, 22)),
        Part("body", (65, 100), body),
        Part("far_arm", (82, 64), far, "body"),
        Part("head", (68, 58), head_of("thimble", 25, -14, 84), "body"),
        Part("near_arm", (48, 64), near, "body"),
        Part("spark", (100, 70), slash, "", glow=True),
        Part("spark2", (100, 70), burst(126, 70, 9, "#ffe08a"), "", glow=True),
    ]


def mother_granite():
    amber = "#ffb03a"
    near = suit_arm((32, 62), (30, 94), BRONZE, 15) + lamp(32, 60, 7, 5, amber)
    haft = line("M88,104L112,36", 7) + line("M88,104L112,36", 3.6, "#8a6238")
    maul = haft + plate("M94,16L124,26L118,46L88,36Z", ("#3b3a3c", "#76757a", "#aeb0b6")) + line("M100,18L94,38M118,24L112,44", 1.7) + lamp(106, 31, 7, 7, amber, 18)
    far = maul + suit_arm((98, 60), (100, 82), BRONZE, 13)
    boom = burst(120, 92, 14, "#ffb648")
    return [
        Part("tail", (66, 60), plate("M26,44L46,34L90,34L108,44L104,74L30,74Z", BRONZE), "body"),
        Part("far_leg", (80, 92), suit_leg(80, 91, BRONZE, amber)),
        Part("near_leg", (50, 93), suit_leg(50, 93, BRONZE, amber)),
        Part("body", (65, 97), suit_body(BRONZE, amber, 7)),
        Part("far_arm", (98, 60), far, "body"),
        Part("head", (66, 60), head_of("mother_granite", 22, -8, 88), "body"),
        Part("near_arm", (32, 62), near, "body"),
        Part("spark", (100, 70), swoosh("M104,2Q142,28 128,80", "#ffd9a0", width=6), "", glow=True),
        Part("spark2", (100, 70), boom, "", glow=True),
    ]


def ironjaw():
    """Mother Granite's guard: grey steel, a shield as wide as he is, and the
    red collar of the oath."""
    lamp_light = "#ff6a4a"
    shield = plate("M10,58L30,50L52,54L54,88L34,108L12,92Z", STEEL) + plate("M32,64L43,76L33,90L22,78Z", ("#7c1f1a", "#c8332b", "#ee6a58"))
    shield += "".join(ellipse(x, y, 2.4, 2.4, "#c9d1d8", 1.2) for x, y in ((17, 62), (46, 59), (47, 85), (34, 101), (17, 88)))
    near = suit_arm((32, 62), (32, 88), STEEL, 14) + shield
    fist = suit_arm((98, 60), (108, 82), STEEL, 14) + plate("M98,78L118,74L122,92L102,96Z", STEEL)
    collar = plate("M36,58Q62,74 96,56L98,66Q64,84 34,68Z", ("#7c1f1a", "#c8332b", "#ee6a58"))
    return [
        Part("tail", (66, 60), plate("M30,44L48,36L88,36L104,46L100,72L34,72Z", STEEL), "body"),
        Part("far_leg", (80, 92), suit_leg(80, 91, STEEL, lamp_light)),
        Part("near_leg", (50, 93), suit_leg(50, 93, STEEL, lamp_light)),
        Part("body", (65, 97), suit_body(STEEL, lamp_light, 6)),
        Part("far_arm", (98, 60), fist, "body"),
        Part("head", (66, 60), collar + head_of("ironjaw", 26, -4, 82), "body"),
        Part("near_arm", (32, 62), near, "body"),
        Part("spark", (100, 70), swoosh("M104,34Q140,48 134,88", "#ffd9c0", width=6), "", glow=True),
        Part("spark2", (100, 70), burst(128, 86, 12, "#ff8a5c"), "", glow=True),
    ]


def pound():
    low = {"body": (9, -2, 1), "near_arm": (20, 0, 0), "head": (-6, 0, 1), "near_leg": (6, -3, 0), "far_leg": (-8, 0, 0)}
    return [
        Pose({"body": (-8, -4, 0), "far_arm": (-30, 0, -8), "near_arm": (-10, 0, 0), "head": (5, 0, 0)}, at_x=-6),
        Pose({**low, "far_arm": (34, -6, 2)}, {"spark"}, at_x=-14),
        Pose({**low, "far_arm": (44, -8, 3)}, {"spark2"}, at_x=-14),
        Pose({"body": (2, -1, 0), "far_arm": (10, 0, 0), "near_arm": (6, 0, 0)}, at_x=-8),
    ]


CROW = ("#17151d", "#2f2b3b", "#565069")


def rex_solstice():
    violet = "#b48cff"

    def wing(root, side, seed):
        """Three rows of feathers fanned from the shoulder."""
        import math

        x, y = root
        out = ""
        for row, (ln, wd, n, tone) in enumerate(((52, 9, 7, CROW), (36, 8, 6, CROW), (22, 7, 5, SLATE))):
            for k in range(n):
                a = math.radians(-58 + k * 118 / (n - 1)) if side > 0 else math.radians(238 - k * 118 / (n - 1))
                q = ln * (1 - 0.055 * k)
                ex, ey = x + math.cos(a) * q, y + math.sin(a) * q
                px, py = -math.sin(a) * wd / 2, math.cos(a) * wd / 2
                mx, my = x + math.cos(a) * q * 0.7, y + math.sin(a) * q * 0.7
                d = f"M{x + px * 0.4:.1f},{y + py * 0.4:.1f}L{mx + px:.1f},{my + py:.1f}L{ex:.1f},{ey:.1f}L{mx - px:.1f},{my - py:.1f}L{x - px * 0.4:.1f},{y - py * 0.4:.1f}Z"
                out += cel(d, *tone, shift=(1.2, -1.4), stroke=1.4)
        r = 9
        out += plate("M" + "L".join(f"{x + dx},{y + dy}" for dx, dy in ((-r, 3), (-r, -6), (0, -r - 2), (r, -6), (r, 3), (0, r))) + "Z", SLATE) + lamp(x, y - 1, 6, 5, violet)
        return out

    def talon(x, y):
        return line(f"M{x},{y - 6}L{x + 1},{y + 10}", 8) + line(f"M{x},{y - 6}L{x + 1},{y + 10}", 4.6, "#6a6275") + line(f"M{x + 1},{y + 10}l-7,8M{x + 1},{y + 10}l3,10M{x + 1},{y + 10}l11,7", 5) + line(f"M{x + 1},{y + 10}l-7,8M{x + 1},{y + 10}l3,10M{x + 1},{y + 10}l11,7", 2.2, "#a79fb4")

    fan = "".join(cel(f"M{58 + k * 3},88L{44 + k * 7},112L{51 + k * 7},116L{64 + k * 2},92Z", *CROW, shift=(1, -1), stroke=1.4) for k in range(5))
    torso = blob([(48, 60), (64, 54), (80, 58), (86, 72), (80, 90, 2), (66, 100, 2.6), (54, 92, 2), (46, 76)], 5, 4)
    body = fan + fur(torso, CROW, 6, 95) + plate("M48,58L64,64L82,56L86,70L76,84L66,88L56,84L46,72Z", SLATE) + lamp(66, 75, 8, 6, violet) + line("M48,68L58,72L56,84M84,68L74,72L76,84", 1.6)
    bolt = burst(122, 56, 12, "#c7a4ff")
    return [
        Part("near_wing", (46, 58), wing((44, 58), -1, 2), "body"),
        Part("far_wing", (86, 56), wing((87, 56), 1, 3), "body"),
        Part("far_leg", (74, 88), talon(74, 92), "body"),
        Part("near_leg", (60, 90), talon(59, 94), "body"),
        Part("body", (65, 80), body),
        Part("head", (66, 56), head_of("rex_solstice", 31, -4, 72), "body"),
        Part("spark", (100, 70), bolt, "", glow=True),
        Part("spark2", (100, 70), burst(126, 58, 8, "#c7a4ff"), "", glow=True),
    ]


def flap():
    out = []
    for up, rise in ((-26, 1), (4, -2), (30, -4), (6, -1)):
        out.append(Pose({"near_wing": (-up, 0, 0), "far_wing": (up, 0, 0), "body": (6, 0, rise), "head": (-4, 0, 0), "near_leg": (20, 0, -2), "far_leg": (20, 0, -2)}))
    return out


def swoop():
    return [
        Pose({"near_wing": (34, 0, 0), "far_wing": (-34, 0, 0), "body": (-6, -4, -3), "near_leg": (6, 0, 0), "far_leg": (6, 0, 0)}, at_x=-6),
        Pose({"near_wing": (-24, 0, 0), "far_wing": (24, 0, 0), "body": (14, -2, 2), "head": (-6, 1, 0), "near_leg": (-30, 2, -4), "far_leg": (-34, 2, -4)}, {"spark"}, at_x=-10),
        Pose({"near_wing": (-30, 0, 0), "far_wing": (30, 0, 0), "body": (12, -2, 2), "head": (-6, 0, 0), "near_leg": (-26, 2, -4), "far_leg": (-28, 2, -4)}, {"spark2"}, at_x=-10),
        Pose({"near_wing": (4, 0, 0), "far_wing": (-4, 0, 0), "body": (3, 0, 0)}, at_x=-4),
    ]


def shots():
    """What flies through the air, pointing right; the middle is at 64, 64."""
    spit = cel(blob([(20, 64), (44, 50), (70, 42), (96, 50), (104, 64), (96, 78), (70, 86), (44, 78)], 1), "#2f7d1c", "#66d233", "#b6f56a", (4, -5), 5) + ellipse(84, 56, 7, 5, "#efffd0") + ellipse(28, 40, 6, 6, "#66d233", 4) + ellipse(20, 86, 5, 5, "#66d233", 4)
    laser = swoosh("M16,64H112", "#ff4a36", width=26) + line("M30,64H108", 9, "#ffffff")
    sonic = "".join(line(f"M{x},{64 - r}Q{x + r * 0.9},64 {x},{64 + r}", 13) + line(f"M{x},{64 - r}Q{x + r * 0.9},64 {x},{64 + r}", 6.5, c) for x, r, c in ((34, 18, "#d9b3ff"), (54, 30, "#b677ff"), (74, 42, "#8f45f0")))
    mech = swoosh("M14,64H80", "#4fd8ff", width=22) + ellipse(86, 64, 22, 18, "#2aa5dc", 5) + ellipse(90, 61, 12, 9, "#e6fbff")
    bomb = ellipse(60, 70, 30, 30, "#2b2e36", 5) + ellipse(50, 58, 9, 7, "#6d7480", 0, -30) + line("M78,46Q86,30 98,34", 8) + line("M78,46Q86,30 98,34", 4, "#d9b36a") + burst(102, 32, 17, "#ff9d2e")
    stone = cel(blob([(40, 60), (54, 42), (78, 42), (92, 60), (84, 84), (56, 88)], 1), "#5b5348", "#9c9080", "#d3c8b4", (4, -5), 5)
    return {"spit": spit, "laser_beam": laser, "sonic_wave": sonic, "mech_shot": mech, "explosive": bomb, "generic": stone}


def write_shots():
    from cast.rig import rasterize

    for slug, svg in shots().items():
        img = rasterize(svg).convert("RGBa").resize((64, 64), Image.LANCZOS).convert("RGBA")
        save(img, ROOT / f"assets/sprites/projectiles/{slug}.png")


def write(folder, slug, parts, walk, attack, size):
    folder = ROOT / "assets/sprites" / folder
    folder.mkdir(parents=True, exist_ok=True)
    for kind, poses in (("idle", [Pose()]), ("walk", walk), ("attack", attack)):
        img = sheet([render(parts, p, size=size) for p in poses])
        save(img, folder / f"{slug}_{kind}.png")


def main() -> int:
    cast = {
        "kelpie": lambda: ("heroes", kelpie(), biped_walk(), thrust(), 0.84),
        "patches": lambda: ("heroes", patches(), biped_walk(), thrust(), 0.78),
        "felix_nine": lambda: ("heroes", felix_nine(), biped_walk(), recoil(), 0.92),
        "thimble": lambda: ("heroes", thimble(), biped_walk(), pound(), 0.78),
        "mother_granite": lambda: ("heroes", mother_granite(), biped_walk(), pound(), 0.85),
        "ironjaw": lambda: ("heroes", ironjaw(), biped_walk(), pound(), 0.85),
        "rex_solstice": lambda: ("heroes", rex_solstice(), flap(), swoop(), 0.92),
        "feral_monkey": lambda: ("looks", monkey(APE, board_club, 40, 0.86), lope(), smash(), 0.78),
        "feral_bruiser": lambda: ("looks", monkey(APE, pipe_wrench, 60, 1.12, outfit="hoodie"), lope(), smash(), 0.86),
        "pack_leader": lambda: ("looks", monkey(OLD_APE, antenna_spear, 80, 1.25, True, True, "chief"), lope(), jab(), 0.92),
    }
    for name in sys.argv[1:] or cast:
        folder, *rest = cast[name]()
        write(folder, name, *rest)
        print(name)
    if not sys.argv[1:]:
        write_shots()
    return 0


if __name__ == "__main__":
    sys.exit(main())
