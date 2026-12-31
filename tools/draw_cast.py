#!/usr/bin/env python3
"""Draw the heroes and the feral monkeys as unit sprites.

    python3 tools/draw_cast.py [name ...]

Every figure is a set of jointed parts (tools/cast/rig.py) that a pose moves, so
its idle picture, walk sheet and attack sheet match. The heroes wear the head of
their own portrait. All look down and to the right, as the older sprites do; the
game mirrors them. Writes assets/sprites/heroes/ and assets/sprites/looks/.
Needs rsvg-convert, Pillow and numpy.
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


def kelpie_drawn_head():
    """Style A: the otter's head drawn from shapes."""
    ear = lambda x, y: cel(blob([(x - 6, y, 1), (x, y - 7, 1), (x + 6, y, 1), (x, y + 6)], 3), *OTTER[:2]) + ellipse(x, y + 0.5, 2.6, 3, "#3b1a0c")
    skull = blob([(40, 38, 2.2), (46, 20, 3), (62, 12, 3.4), (80, 15, 3), (91, 28, 1.6), (94, 42, 1), (88, 55, 1), (72, 62, 2), (54, 60, 3), (43, 51, 3)], 5, 4, (-0.7, 0.4))
    muzzle = blob([(58, 46, 1), (70, 38), (86, 37), (97, 44), (95, 55), (82, 62, 1), (66, 62, 1.6)], 8, 3.6, (-0.4, 0.8))
    s = ear(42, 32) + ear(86, 20)
    s += cel(skull, *OTTER)
    s += tufts([(52, 20), (60, 16), (70, 16), (50, 30), (58, 25)], "#d98a3c", 160, 9, 3)
    s += cel(muzzle, *CREAM, stroke=0)
    s += fill("M60,41Q66,33 76,36L74,46Q66,48 60,41Z", "#fff", 1.5) + ellipse(71, 40.5, 3.6, 4.2, INK) + ellipse(72.4, 39, 1.2, 1.4, "#fff")
    s += fill("M84,35Q91,31 95,36L92,43Q87,43 84,35Z", "#fff", 1.4) + ellipse(91, 38, 2.7, 3.5, INK) + ellipse(92, 37, 0.9, 1.1, "#fff")
    s += line("M57,37Q66,29 78,34", 2.4) + line("M83,33Q90,27 97,32", 2.2)
    s += fill("M81,44Q90,40 97,44Q96,51 89,51Q82,50 81,44Z", INK) + ellipse(87, 45, 2.6, 1.2, "#7a6a62")
    s += fill("M66,52Q82,60 96,52Q92,63 80,63Q70,62 66,52Z", "#7c2620", 1.5) + fill("M69,54L72,59L75,56ZM86,57L89,60L91,55Z", "#fff")
    s += ellipse(38, 33, 4, 4.6, "#22d67c", 1.6) + ellipse(37.4, 32, 1.4, 1.8, "#e8fff0")
    return s


KELPIE_CUT = [(30, 15), (445, 15), (440, 200), (418, 262), (398, 300), (345, 322), (300, 344), (245, 352), (196, 345), (158, 310), (112, 282), (30, 285)]


def kelpie(drawn=False):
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

    if drawn:
        head = kelpie_drawn_head()
    else:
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


def write(folder, slug, parts, walk, attack, size):
    folder = ROOT / "assets/sprites" / folder
    folder.mkdir(parents=True, exist_ok=True)
    for kind, poses in (("idle", [Pose()]), ("walk", walk), ("attack", attack)):
        img = sheet([render(parts, p, size=size) for p in poses])
        img.save(folder / f"{slug}_{kind}.png", optimize=True)


def main() -> int:
    cast = {
        "kelpie": lambda: ("heroes", kelpie(), biped_walk(), thrust(), 0.84),
        "feral_monkey": lambda: ("looks", monkey(APE, board_club, 40, 0.86), lope(), smash(), 0.78),
        "feral_bruiser": lambda: ("looks", monkey(APE, pipe_wrench, 60, 1.12, outfit="hoodie"), lope(), smash(), 0.86),
        "pack_leader": lambda: ("looks", monkey(OLD_APE, antenna_spear, 80, 1.25, True, True, "chief"), lope(), jab(), 0.92),
    }
    for name in sys.argv[1:] or cast:
        folder, *rest = cast[name]()
        write(folder, name, *rest)
        print(name)
    return 0


if __name__ == "__main__":
    sys.exit(main())
