#!/usr/bin/env python3
"""Generate the maps for the "You Are a Cat" special mission.

Usage:
    python3 tools/gen_you_are_a_cat.py           # print the legend of named places
    python3 tools/gen_you_are_a_cat.py --write   # rewrite the map sections and the
                                                 # generated decor blocks

One compressed San Francisco, walked three times (story/special_you_are_a_cat.md, "Three
Tuesdays"). Each pass is its own mission on the same map:

    assets/campaign/you_are_a_cat.ron      pass 1, Tuesday
    assets/campaign/you_are_a_cat_2.ron    pass 2, eleven days later
    assets/campaign/you_are_a_cat_3.ron    pass 3, Friday

and the coda plays on a small break room of Kell's base:

    assets/campaign/you_are_a_cat_coda.ron

`--write` replaces only the `map: Inline(...)` section of each mission file and the lines
between `// BEGIN GENERATED DECOR` and `// END GENERATED DECOR` in each scene file, so the
writing in those files is left alone.

Grid: +x runs to the screen's lower right, +y to its lower left. Buildings face +y, so the
north side of Valencia (small y) shows its fronts to the street.
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CAMPAIGN = ROOT / "assets/campaign"
SCENES = CAMPAIGN / "scenes"

# Terrain aliases.
WALL = "DryWall"
FAC = "Facade"
ASPH = "Asphalt"
SIDE = "Sidewalk"
GRASS = "Grass"
TREES = "Forest"
STEPS = "Steps"
WOOD = "Boardwalk"
CONC = "Concrete"
LINO = "Linoleum"
CARPET = "CarpetTile"
WATER = "Water"
SHALLOWS = "Shallows"
SAND = "Sand"


class Grid:
    def __init__(self, w: int, h: int, fill: str):
        self.w, self.h = w, h
        self.t = [[fill] * w for _ in range(h)]

    def fill(self, x0, y0, x1, y1, t):
        """Fill the inclusive rectangle."""
        for y in range(max(0, y0), min(self.h, y1 + 1)):
            for x in range(max(0, x0), min(self.w, x1 + 1)):
                self.t[y][x] = t

    def room(self, x0, y0, x1, y1, floor, doors=()):
        """Walls on the border of the inclusive rectangle, floor inside, doors as floor."""
        self.fill(x0, y0, x1, y1, WALL)
        self.fill(x0 + 1, y0 + 1, x1 - 1, y1 - 1, floor)
        for x, y in doors:
            self.t[y][x] = floor

    def set(self, x, y, t):
        self.t[y][x] = t

    def section(self) -> str:
        lines = [f"        width: {self.w},", f"        height: {self.h},", "        tiles: ["]
        for row in self.t:
            lines.append("            " + ", ".join(row) + ",")
        lines.append("        ],")
        lines.append("        elevation: [")
        for _ in range(self.h):
            lines.append("            " + ",".join(["0"] * self.w) + ",")
        lines.append("        ],")
        return "\n".join(lines)


# ---------------------------------------------------------------------------
# The city
# ---------------------------------------------------------------------------

W, H = 96, 48

# Named places: the scene files use these coordinates. `python3 tools/gen_you_are_a_cat.py`
# prints them.
P: dict[str, tuple[int, int]] = {}


def place(name, x, y):
    P[name] = (x, y)
    return (x, y)


def city() -> tuple[Grid, list[str]]:
    g = Grid(W, H, FAC)
    decor: list[str] = []

    def d(x, y, sprite, scale=0.5, present=None, tint=None, comment=None):
        extra = ""
        if tint:
            extra += f", tint: Some(({tint[0]}, {tint[1]}, {tint[2]}, {tint[3]}))"
        if present:
            extra += f", present: Some({present})"
        c = f" // {comment}" if comment else ""
        path = f"sprites/{sprite}.png" if "/" in sprite else f"sprites/city/{sprite}.png"
        decor.append(f'        (pos: (x: {x}, y: {y}), sprite: Some("{path}"), scale: {scale}{extra}),{c}')

    # --- Valencia Street: sidewalks either side of the asphalt -------------
    g.fill(1, 16, 82, 17, SIDE)
    g.fill(1, 18, 82, 21, ASPH)
    g.fill(1, 22, 82, 23, SIDE)

    # --- The flat: top floor of a Victorian, open to the sky ---------------
    # Rooms: living room (x 3-9), kitchen (x 10-14); stairs down to the stoop.
    g.room(2, 3, 15, 13, WOOD, doors=[(8, 13)])
    g.fill(9, 4, 9, 8, WALL)  # half wall between living room and kitchen
    g.fill(8, 14, 8, 15, STEPS)  # the stoop
    place("spawn", 5, 7)
    place("flat_door", 8, 13)
    place("stoop", 8, 15)

    # --- North side of Valencia: fronts facing the street ------------------
    # Footprints are Facade; sprites stand on the front row of each footprint.
    houses = [
        (17, "victorian_blue"), (20, "victorian_butter"),
    ]
    for x, s in houses:
        d(x, 13, s, comment="neighbour")
    g.fill(16, 2, 22, 15, FAC)

    # Cafe (Bao): a counter in a recessed doorway.
    g.fill(23, 2, 27, 15, FAC)
    g.fill(24, 14, 26, 15, SIDE)  # recessed entry
    d(25, 12, "shop_cafe", comment="cafe")
    place("cafe_counter", 25, 14)

    # Pharmacy: vet 1 from pass 2.
    g.fill(28, 2, 32, 15, FAC)
    d(30, 13, "shop_pharmacy", present='Not(FlagSet("video_out"))', comment="pharmacy")
    d(30, 13, "shop_vet", present='FlagSet("video_out")', comment="vet 1")
    place("pharmacy", 30, 16)

    # Bank: vet 2 by the park.
    g.fill(33, 2, 37, 15, FAC)
    d(35, 13, "shop_bank", present='Not(FlagSet("video_out"))', comment="bank")
    d(35, 13, "shop_bank_vet", present='FlagSet("video_out")', comment="vet 2")
    place("bank", 35, 16)

    # Gym with the 4 a.m. class.
    g.fill(38, 2, 42, 15, FAC)
    d(40, 13, "shop_gym", comment="gym")
    place("gym", 40, 16)

    # The QR-code storefront.
    g.fill(43, 2, 47, 15, FAC)
    d(45, 13, "shop_qr", comment="storefront")
    place("storefront", 45, 16)

    # One more painted lady, then the corner.
    g.fill(48, 2, 50, 15, FAC)
    d(49, 13, "victorian_mint", comment="corner house")

    # Cross street (hiring line around the corner) at x 51-54.
    g.fill(51, 2, 52, 15, SIDE)
    g.fill(53, 2, 54, 15, ASPH)
    place("hiring_line", 51, 9)
    place("billboard", 52, 3)

    # --- Mission Bay: the lab block --------------------------------------
    # Plaza in front of the lab.
    g.fill(55, 14, 80, 15, CONC)
    # The lab: no sign. Walls all round; one front door at (66, 13).
    g.room(56, 1, 79, 13, LINO, doors=[(66, 13)])
    place("lab_door", 66, 13)
    place("lab_doorstep", 66, 15)
    place("lab_inside", 66, 11)
    # Lobby (x 57-71, y 9-12) | east kitchen (x 73-78, y 9-12) | north floor (y 2-7).
    g.fill(57, 8, 78, 8, WALL)
    g.set(62, 8, LINO)  # lobby -> north floor
    g.fill(72, 9, 72, 12, WALL)
    g.set(72, 11, LINO)  # lobby -> kitchen
    g.fill(73, 9, 78, 12, CARPET)
    # Felix's room in the old nap-pod wing (x 73-78, y 2-7), door at (72, 5).
    g.fill(72, 2, 72, 7, WALL)
    g.set(72, 5, CARPET)
    g.fill(73, 2, 78, 7, CARPET)
    place("felix_door", 72, 5)
    place("felix_room", 75, 5)


    # --- The vet on the lab block (pass 2 on), east of the lab ------------
    g.fill(81, 2, 85, 15, FAC)
    d(83, 13, "shop_lab_vet", present='FlagSet("video_out")', comment="vet 3")
    d(83, 13, "victorian_lavender", present='Not(FlagSet("video_out"))', comment="before the vet")
    place("vet_lab", 83, 16)
    g.fill(81, 16, 85, 17, SIDE)

    # --- The Embarcadero and Pier 14 -------------------------------------
    g.fill(83, 18, 84, 23, ASPH)
    g.fill(85, 2, 85, 40, SIDE)
    g.fill(86, 0, W - 1, H - 1, WATER)
    g.fill(86, 18, 95, 23, WOOD)  # the pier
    g.fill(86, 17, 86, 24, SHALLOWS)
    g.fill(86, 18, 86, 23, WOOD)
    # Two gangways at the end: rope side north (y 16-17), table side south (y 24-25).
    g.fill(90, 16, 91, 17, WOOD)
    g.fill(90, 24, 91, 25, WOOD)
    place("pier_entry", 86, 20)
    place("pier_head", 91, 20)
    place("rope_gangway", 90, 17)
    place("table_gangway", 90, 24)
    for x in range(87, 96, 2):
        d(x, 18, "pier_post", scale=0.35)
        d(x, 23, "pier_post", scale=0.35)
    # Alameda Point, far across the water: two rockets.
    d(94, 7, "rocket", scale=0.35, present='Not(FlagSet("rocket_up"))', comment="rocket, rope side")
    d(94, 7, "smoke_trail", scale=0.6, present='FlagSet("rocket_up")', comment="its smoke")
    d(95, 33, "rocket", scale=0.35, comment="rocket, table side")

    # --- Dolores Park, south of Valencia ---------------------------------
    g.fill(1, 24, 40, 46, GRASS)
    # Paths: up the middle and across, with flights of steps on the slope.
    g.fill(14, 24, 15, 46, SIDE)
    g.fill(1, 33, 40, 34, SIDE)
    for y in (26, 27, 29, 30, 37, 38, 41, 42):
        g.fill(14, y, 15, y, STEPS)
    for x in (6, 7, 24, 25, 32, 33):
        g.fill(x, 33, x, 34, STEPS)
    # Stands of trees.
    g.fill(2, 40, 6, 45, TREES)
    g.fill(34, 38, 39, 45, TREES)
    for (x, y) in ((13, 25), (16, 25), (13, 31), (16, 31), (13, 36), (16, 36), (13, 40), (16, 40)):
        d(x, y, "palm_tree")
    for (x, y) in ((4, 27), (26, 27), (36, 28), (9, 36), (29, 40), (21, 44)):
        d(x, y, "park_tree")
    d(10, 43, "playground", comment="playground")
    place("lawn", 22, 29)
    place("blanket", 27, 30)
    place("dog", 9, 29)
    place("playground", 10, 42)
    place("skyline", 24, 44)
    place("park_steps", 15, 38)
    d(24, 45, "bay_overlook", comment="top of the park")

    # Valencia south side, east of the park: the curb where Roberto counts cars,
    # the flyers, the cardboard sign.
    g.fill(41, 24, 82, 26, SIDE)
    for x in (44, 52, 60, 68, 76):
        d(x, 25, "street_tree", scale=0.45)

    # The blocks behind the fronts, and the houses south of Valencia: rows of painted ladies
    # climbing away from the street.
    colours = ["victorian_pink", "victorian_blue", "victorian_mint", "victorian_butter", "victorian_lavender"]
    k = 0
    for y in (6, 10):
        for x in range(18, 50, 3):
            d(x, y, colours[k % len(colours)])
            k += 1
    for y in (29, 33, 37, 41, 45):
        for x in range(43, 83, 3):
            d(x, y, colours[k % len(colours)])
            k += 1

    # Robotaxi lanes: the street itself.
    place("robotaxi_a", 4, 19)
    place("robotaxi_b", 80, 20)

    return g, decor


# ---------------------------------------------------------------------------
# The coda: Kell's break room
# ---------------------------------------------------------------------------

def coda() -> tuple[Grid, list[str]]:
    g = Grid(22, 16, WALL)
    decor: list[str] = []

    def d(x, y, sprite, scale=0.35):
        decor.append(f'        (pos: (x: {x}, y: {y}), sprite: Some("sprites/{sprite}.png"), scale: {scale}),')

    g.room(2, 2, 15, 12, LINO, doors=[(15, 7)])
    g.fill(16, 5, 20, 9, CONC)  # the corridor Pete comes in from
    g.fill(16, 6, 20, 8, CONC)
    d(5, 3, "dream/vending_machine", 0.4)
    d(7, 3, "dream/coffee_machine", 0.35)
    d(10, 3, "dream/microwave", 0.35)
    d(4, 10, "dream/couch", 0.4)
    d(9, 9, "dream/mess_table", 0.4)
    d(13, 3, "dream/bulletin_board", 0.35)
    d(19, 6, "dream/office_door", 0.35)
    return g, decor


# ---------------------------------------------------------------------------
# Writing
# ---------------------------------------------------------------------------

def replace_map(path: Path, section: str):
    text = path.read_text()
    new, n = re.subn(
        r"(    map: Inline\(\n).*?(\n    \),\n    player_setup:)",
        lambda m: m.group(1) + section + m.group(2),
        text,
        count=1,
        flags=re.S,
    )
    assert n == 1, f"{path}: map section not found"
    path.write_text(new)


def replace_decor(path: Path, lines: list[str]):
    text = path.read_text()
    new, n = re.subn(
        r"(// BEGIN GENERATED DECOR[^\n]*\n).*?( *// END GENERATED DECOR)",
        lambda m: m.group(1) + "".join(line + "\n" for line in lines) + m.group(2),
        text,
        count=1,
        flags=re.S,
    )
    assert n == 1, f"{path}: generated decor markers not found"
    path.write_text(new)


def main():
    city_grid, city_decor = city()
    coda_grid, coda_decor = coda()
    if "--write" in sys.argv:
        for mission in ("you_are_a_cat", "you_are_a_cat_2", "you_are_a_cat_3"):
            replace_map(CAMPAIGN / f"{mission}.ron", city_grid.section())
            replace_decor(SCENES / f"{mission}.ron", city_decor)
        replace_map(CAMPAIGN / "you_are_a_cat_coda.ron", coda_grid.section())
        replace_decor(SCENES / "you_are_a_cat_coda.ron", coda_decor)
        print("wrote the You Are a Cat maps and decor")
        return
    for name, (x, y) in sorted(P.items(), key=lambda kv: kv[0]):
        print(f"{name:16} ({x}, {y})")


if __name__ == "__main__":
    main()
