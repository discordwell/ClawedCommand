#!/usr/bin/env python3
"""Mend the unit pictures that came out poorly, so that they can be moved.

    python3 tools/draw_mended.py [name ...]

Some unit pictures had scraps of paper under them, feet that fade away, or holes
in their eyes. Where the same unit was drawn whole in one of the older sheets in
tools/asset_pipeline/raw/units/, that drawing takes its place (WHOLE); the others
are cleaned where they are (CLEAN), which can be done twice without harm.
Writes assets/sprites/units/<name>_idle.png. Needs Pillow and numpy.
"""

import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parent.parent
RAW = ROOT / "tools/asset_pipeline/raw/units"
UNITS = ROOT / "assets/sprites/units"
SIDE = 128
INK = (24, 19, 25)

Box = tuple[int, int, int, int]
Outline = list[tuple[float, float]]


def inside(size: tuple[int, int], outline: Outline) -> np.ndarray:
    """Which pixels an outline holds."""
    mask = Image.new("L", size)
    ImageDraw.Draw(mask).polygon(outline, fill=255)
    return np.array(mask) > 0


def around(mask: np.ndarray) -> np.ndarray:
    """A mask and its neighbours."""
    out = mask.copy()
    out[1:] |= mask[:-1]
    out[:-1] |= mask[1:]
    out[:, 1:] |= mask[:, :-1]
    out[:, :-1] |= mask[:, 1:]
    return out


def spread(start: np.ndarray, over: np.ndarray) -> np.ndarray:
    """Everything of `over` that hangs together with `start`."""
    now = start & over
    while True:
        more = around(now) & over
        if (more == now).all():
            return now
        now = more


def lift_ground(px: np.ndarray, below: float, plain: int = 34, thin: int = 200) -> None:
    """Take away the shadow or plate a figure was drawn on: what is see-through or
    grey and not dark, in the lower part of the picture, reached from outside."""
    color = px[..., :3].astype(int)
    grey = (color.max(2) - color.min(2) < plain) & (color.max(2) > 70)
    thin = px[..., 3] < thin
    low = np.arange(px.shape[0])[:, None] > below * px.shape[0]
    clear = px[..., 3] < 10
    ground = spread(clear, clear | (low & (grey | thin)))
    px[ground, 3] = 0


def alone(px: np.ndarray, at: tuple[int, int], keep: Box | None = None) -> None:
    """Keep what hangs together with a point, and what lies in a box."""
    solid = px[..., 3] > 60
    start = np.zeros_like(solid)
    start[at[1], at[0]] = True
    # Two more rounds for the soft edge.
    mine = around(around(spread(start, solid)))
    if keep:
        mine[keep[1] : keep[3], keep[0] : keep[2]] = True
    px[~mine, 3] = 0


def fitted(px: np.ndarray, room: int = 124) -> Image.Image:
    """Scaled into the middle of a unit picture."""
    im = Image.fromarray(px)
    im = im.crop(im.getchannel("A").point(lambda a: 255 * (a > 20)).getbbox())
    # Clear pixels have no say in the colour of an edge.
    im = im.convert("RGBa")
    im.thumbnail((room, room), Image.Resampling.LANCZOS)
    im = im.convert("RGBA")
    out = Image.new("RGBA", (SIDE, SIDE))
    out.paste(im, ((SIDE - im.width) // 2, (SIDE - im.height) // 2))
    return out


def sheet(name: str, box: Box) -> np.ndarray:
    return np.array(Image.open(RAW / f"{name}_raw.png").convert("RGBA").crop(box))


def whole(name: str, box: Box, at: tuple[int, int], keep: Box | None = None, **ground):
    def draw() -> Image.Image:
        px = sheet(name, box)
        lift_ground(px, **ground)
        alone(px, at, keep)
        return fitted(px)

    return draw


def murk_commander() -> Image.Image:
    px = sheet("murk_commander_walk", (95, 340, 470, 625))
    lift_ground(px, 0.6)
    alone(px, (170, 110))
    return fitted(px)


def rookclaw() -> Image.Image:
    """It had been given a second pair of claws, on its wings."""
    px = sheet("rookclaw_attack", (50, 340, 420, 640))
    alone(px, (190, 180))
    for left, top, right, bottom in [(112, 96, 178, 160), (278, 88, 340, 148)]:
        part = px[top:bottom, left:right]
        color = part[..., :3].astype(float)
        light = color.max(2, keepdims=True) / 255
        gold = ((color[..., :1] - color[..., 2:]) / 40).clip(0, 1)
        feather = np.array([58, 66, 92.0]) * (0.45 + 0.55 * light)
        # The claws themselves go down to the grey of feathers, too.
        color = np.minimum(color, 120) * (1 - gold) + feather * gold
        part[..., :3] = color.astype(np.uint8)
    return fitted(px)


def jayflicker() -> Image.Image:
    """As blue as its name, or one takes it for a jaycaller."""
    px = sheet("jayflicker_walk", (40, 370, 430, 575))
    lift_ground(px, 0.9)
    alone(px, (250, 100), (0, 0, 250, 205))
    light = px[..., :3].max(2)
    steps = [0, 60, 130, 185, 225, 255]
    blues = [(12, 14, 40), (22, 32, 92), (38, 76, 190), (70, 138, 240), (150, 205, 255), (232, 244, 255)]
    blue = np.stack([np.interp(light, steps, [b[c] for b in blues]) for c in range(3)], axis=2)
    px[..., :3] = blue.astype(np.uint8)
    return fitted(px)


def patch_possum() -> Image.Image:
    """A pencil drawing on white paper: cut out, coloured and inked."""
    figure: Outline = [
        (8, 230), (10, 205), (18, 165), (28, 130), (45, 98), (62, 76), (80, 66), (100, 60), (130, 58), (165, 60), (184, 62),
        (186, 50), (194, 38), (205, 33), (218, 36), (228, 40), (245, 33), (262, 30), (285, 30), (300, 31), (312, 22), (326, 31),
        (337, 46), (339, 62), (335, 68), (341, 80), (348, 92), (348, 98), (360, 108), (374, 118), (384, 126), (386, 138),
        (385, 148), (378, 158), (368, 170), (350, 180), (330, 187), (322, 192), (328, 202), (328, 222), (320, 234), (330, 246),
        (342, 260), (350, 280), (360, 300), (358, 314), (348, 322), (340, 328), (330, 322), (318, 316), (312, 304), (310, 297),
        (300, 295), (290, 291), (278, 287), (262, 298), (254, 306), (256, 316), (264, 320), (280, 320), (290, 326), (296, 336),
        (280, 340), (256, 342), (240, 342), (222, 336), (208, 326), (198, 315), (170, 311), (160, 318), (150, 322), (146, 330),
        (160, 336), (168, 348), (150, 352), (130, 353), (110, 350), (96, 346), (86, 334), (84, 318), (83, 304), (66, 306),
        (50, 304), (34, 294), (20, 274), (12, 252),
    ]  # fmt: skip
    face: Outline = [
        (170, 100), (186, 70), (200, 95), (240, 100), (262, 60), (270, 20), (400, 20), (400, 200), (300, 196), (240, 190), (200, 160),
    ]  # fmt: skip
    kit: Outline = [(110, 205), (128, 190), (190, 196), (204, 215), (196, 300), (176, 302), (108, 284)]
    box = (1120, 330, 1536, 760)
    paper = Image.open(RAW / "patch_possum_walk_raw.png").convert("RGB").crop(box)
    size = paper.size
    # Thin pencil lines would be lost on the way down to 128 pixels.
    lines = np.minimum(np.array(paper), np.array(paper.filter(ImageFilter.MinFilter(5)))).astype(float)
    color = np.array(paper) * 0.35 + lines * 0.65
    light = color.max(2)
    strength = color.max(2) - color.min(2)
    fur = np.array(Image.fromarray(np.uint8(inside(size, face) * 255)).filter(ImageFilter.GaussianBlur(5))) / 255
    deep = ((light - 70) / 180).clip(0, 1)[..., None] ** 1.25
    grey_fur, pale_fur = np.array([176, 166, 172.0]), np.array([250, 242, 230.0])
    coat = grey_fur * (1 - fur[..., None]) + pale_fur * fur[..., None]
    furry = np.array(INK) * (1 - deep) + coat * deep
    # What has a colour of its own keeps it, stronger.
    mean = color.mean(2, keepdims=True)
    painted = ((mean + (color - mean) * 1.75) * (0.25 + 0.75 * deep)).clip(0, 255)
    own = ((strength - 14) / 22).clip(0, 1)[..., None]
    own = np.where(inside(size, kit)[..., None], 1.0, own)
    out = np.zeros((size[1], size[0], 4), np.uint8)
    out[..., :3] = furry * (1 - own) + painted * own
    out[..., 3] = inside(size, figure) * 255
    small = fitted(out, 120)
    rim = small.getchannel("A").filter(ImageFilter.MaxFilter(3)).filter(ImageFilter.GaussianBlur(0.6))
    inked = Image.new("RGBA", small.size, INK)
    inked.putalpha(rim.point(lambda a: min(255, int(a * 1.5))))
    inked.alpha_composite(small)
    return inked


WHOLE = {
    "murk_commander": murk_commander,
    "regeneron": whole("regeneron_walk", (940, 270, 1330, 695), (200, 150), below=0.6),
    "heap_titan": whole("heap_titan_walk", (670, 190, 1180, 775), (250, 300), (270, 0, 420, 130), below=0.7),
    "bandit": whole("bandit_walk", (100, 275, 565, 650), (230, 180), below=0.7, plain=0, thin=150),
    "patch_possum": patch_possum,
    "jayflicker": jayflicker,
    "rookclaw": rookclaw,
}


def paper(outline: Outline, plain: int = 30, dark: int = 70, shut_in: bool = False):
    """Takes away what is grey and light there, as far as it is reached from outside,
    or all of it where the figure closes around it."""

    def mend(px: np.ndarray) -> None:
        here = inside((SIDE, SIDE), outline)
        color = px[..., :3].astype(int)
        grey = (color.max(2) - color.min(2) < plain) & (color.max(2) > dark)
        clear = px[..., 3] < 10
        scrap = here & (grey | (px[..., 3] < 150))
        px[scrap if shut_in else spread(clear, clear | scrap), 3] = 0

    return mend


def inked(outline: Outline, ink: tuple[int, int, int] = INK):
    """Gives what fades away there the edge everything else has."""

    def mend(px: np.ndarray) -> None:
        here = inside((SIDE, SIDE), outline)
        px[here & (px[..., 3] < 130), 3] = 0
        px[here & (px[..., 3] >= 130), 3] = 255
        px[here & around(px[..., 3] == 0) & (px[..., 3] > 0)] = (*ink, 255)

    return mend


def dyed(outline: Outline, dark: tuple[int, int, int], light: tuple[int, int, int]):
    """Gives its colour back to what has faded to grey there."""

    def mend(px: np.ndarray) -> None:
        color = px[..., :3].astype(float)
        # The dyes are stronger than this, so that a second time changes nothing.
        pale = (color.max(2) - color.min(2) < 55) & inside((SIDE, SIDE), outline)
        bright = ((color.max(2) - 40) / 200).clip(0, 1)[..., None]
        dye = np.array(dark) * (1 - bright) + np.array(light) * bright
        px[pale, :3] = dye[pale].astype(np.uint8)

    return mend


def wiped(outline: Outline, ink: tuple[int, int, int] = INK):
    """Takes away everything there, and gives the cut an edge of ink."""

    def mend(px: np.ndarray) -> None:
        here = inside((SIDE, SIDE), outline)
        px[here, 3] = 0
        edge = around(here) & ~here & (px[..., 3] > 120)
        px[edge] = (*ink, 255)

    return mend


def closed(outline: Outline, color: tuple[int, int, int]):
    """Paints behind what is see-through there and should not be."""

    def mend(px: np.ndarray) -> None:
        here = inside((SIDE, SIDE), outline)
        back = Image.new("RGBA", (SIDE, SIDE), color)
        back.alpha_composite(Image.fromarray(px))
        px[here] = np.array(back)[here]

    return mend


CLEAN = {
    "quillback": [closed([(11, 58), (44, 58), (44, 74), (11, 74)], (246, 246, 240))],
    "gnawer": [closed([(22, 31), (54, 31), (54, 43), (22, 43)], (246, 246, 240))],
    "murder_scrounger": [
        paper([(0, 57), (8, 57), (12, 64), (30, 67.5), (48, 65), (54, 58), (58, 56), (62, 60), (74, 70), (74, 76), (0, 76)], 40),
        closed([(64, 30), (78, 29), (90, 32), (92, 42), (96, 47), (95, 56), (70, 58), (64, 50)], (222, 224, 230)),
        paper([(96, 67), (106, 67), (106, 75), (90, 75)]),
        closed([(95, 18), (105, 18), (105, 28), (95, 28)], (240, 240, 240)),
    ],
    "dusktalon": [paper([(88, 38), (108, 38), (108, 51), (88, 51)], 40)],
    "corvus_rex": [
        paper([(18, 92), (30, 94), (34, 104), (56, 104), (56, 112), (18, 112)], 40, 90),
        paper([(58, 101), (92, 101), (92, 108), (62, 108), (64, 126), (59, 126)], 40, 60),
        paper([(100, 104), (112, 104), (112, 116), (100, 116)], 40, 60),
    ],
    "glitch_rat": [paper([(28, 83), (90, 83), (90, 100), (28, 100)], 40, 100)],
    "grease_monkey": [
        paper([(128, 84), (128, 128), (40, 128), (40, 96), (54, 90), (98, 90), (108, 88), (118, 84)], 40, 100),
        wiped([(56, 111), (68, 116), (68, 122), (52, 116)]),
        wiped([(95, 97), (102, 97), (122, 100), (122, 122), (86, 122), (94, 112)]),
    ],
    "dumpster_diver": [
        paper([(91, 64), (114, 64), (114, 112), (10, 112), (10, 92), (20, 90), (47, 104), (60, 106), (84, 90), (90, 88)], 50),
    ],
    "junkyard_king": [
        wiped([(-1, 80), (3, 86), (10, 92.5), (20, 97), (29, 102), (40, 106), (52, 110), (64, 115), (75, 120), (75, 128), (-1, 128)]),
        wiped([(75, 120), (88, 111), (99, 103), (109, 96), (117, 88), (123, 79), (128, 78), (128, 128), (75, 128)]),
    ],
    "gulper": [
        dyed([(-1, 84), (30, 84), (44, 86), (44, 112), (-1, 112)], (14, 80, 40), (76, 140, 52)),
        dyed([(58, 88), (92, 88), (92, 104), (58, 104)], (14, 80, 40), (120, 160, 70)),
        dyed([(108, 74), (128, 74), (128, 104), (98, 104), (98, 94)], (14, 80, 40), (76, 140, 52)),
        inked([(-1, 86), (44, 86), (44, 112), (-1, 112)], (8, 34, 26)),
        inked([(58, 90), (92, 90), (92, 104), (58, 104)], (8, 34, 26)),
        inked([(110, 74), (128, 74), (128, 104), (98, 104), (98, 94), (106, 94)], (8, 34, 26)),
    ],
    "leapfrog": [
        paper([(54, 26), (72, 26), (72, 33), (54, 35)], 40, 90),
        wiped([(27, 82), (44, 82), (44, 110), (24, 110), (28, 98)], (12, 52, 44)),
        wiped([(62, 98), (72, 98), (78, 106), (78, 114), (62, 114)], (12, 52, 44)),
        wiped([(91, 105), (100, 102), (100, 114), (88, 114)], (12, 52, 44)),
        inked([(2, 86), (30, 86), (30, 112), (2, 112)], (12, 52, 44)),
        inked([(70, 94), (100, 94), (100, 114), (70, 114)], (12, 52, 44)),
        inked([(106, 82), (128, 82), (128, 102), (106, 102)], (12, 52, 44)),
    ],
    "shellwarden": [paper([(24, 88), (112, 72), (128, 72), (128, 106), (20, 106), (20, 90)], 40, 110)],
    "eftsaber": [paper([(64, 77), (86, 77), (86, 89), (64, 86)], 30, 180, shut_in=True)],
    "bogwhisper": [
        paper([(41, 33), (60, 33), (60, 42), (41, 42)], 30, 150, shut_in=True),
        paper([(54, 26), (66, 26), (66, 32), (54, 32)], 30, 150, shut_in=True),
    ],
    "scrounger": [closed([(99, 51), (115, 51), (115, 67), (99, 67)], (92, 112, 88))],
}


def main() -> None:
    names = sys.argv[1:] or [*WHOLE, *CLEAN]
    for name in names:
        path = UNITS / f"{name}_idle.png"
        if name in WHOLE:
            picture = WHOLE[name]()
        else:
            px = np.array(Image.open(path).convert("RGBA"))
            for mend in CLEAN[name]:
                mend(px)
            picture = Image.fromarray(px)
        picture.save(path, optimize=True)
        print(name)


if __name__ == "__main__":
    main()
