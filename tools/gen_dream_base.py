#!/usr/bin/env python3
"""Generate Kell Fisher's dream base: the map and the room furniture.

Usage:
    python3 tools/gen_dream_base.py            # write the map and the decor
    python3 tools/gen_dream_base.py --check    # check only, write nothing
    python3 tools/gen_dream_base.py --rooms    # print the room table

Writes:
- the `map: Inline(...)` section of assets/campaign/dream_office.ron;
- the block between `// BEGIN GENERATED DECOR` and `// END GENERATED DECOR`
  in assets/campaign/scenes/dream_office.ron (furniture, door frames and room
  signs). Furniture with no painted sprite is drawn by tools/draw_dream_props.py.

Interactables and people are written by hand in the scene file. The check
reads their positions back and fails when a room has no interactable, a room
cannot be reached from Kell's desk, or a prop or person stands in a wall.

Layout (x right, y down; 112 x 84 tiles):

    west yard        main building (x 21-104)                       east path
    gate             comms | briefing | CO | SCIF | bathroom | server room
    courtyard        -------------- north corridor ---------------
    and track        break room | ops floor          | C2 floor
                     vending    |                    |
    motor pool       -------------- south corridor ---------------
    and helipad      gym | mess hall | rec room | barracks
                     -------------- lower corridor ---------------
                     lockers | laundry | armory | supply | chapel | medical
    Patriot battery     drone hangar              pump house
    ~~~~~~~~~~~~~~~~~~~~~~~~~ the Millstone River ~~~~~~~~~~~~~~~~~~~~~~~~~
"""

import pathlib
import re
import sys
from collections import deque

ROOT = pathlib.Path(__file__).resolve().parent.parent
MISSION = ROOT / "assets/campaign/dream_office.ron"
SCENE = ROOT / "assets/campaign/scenes/dream_office.ron"

W, H = 112, 84
KELL_DESK = (57, 27)

D = "DryWall"
C = "Concrete"
T = "CarpetTile"
M = "MetalGrate"
L = "Linoleum"
R = "Road"
G = "Grass"
S = "Sand"
DI = "Dirt"
WA = "Water"
SH = "Shallows"
DOOR = C  # door tiles: concrete thresholds between floors

tiles = [[D] * W for _ in range(H)]


def fill(x1, y1, x2, y2, t):
    """Fill [x1, x2) x [y1, y2)."""
    for y in range(max(0, y1), min(H, y2)):
        for x in range(max(0, x1), min(W, x2)):
            tiles[y][x] = t


# Rooms: id -> (name, rect, floor). Rects are [x1, x2) x [y1, y2) of floor.
ROOMS = {}


def room(rid, name, rect, floor):
    ROOMS[rid] = (name, rect, floor)
    fill(*rect, floor)


DOORS = []


def door(x, y, horizontal, kind=""):
    """A two-tile door. `horizontal`: the gap runs along x (a door in a
    horizontal wall), else along y. `kind`: "" (a plain wooden frame),
    "exit" (out of the main building) or "scif"."""
    cells = [(x, y), (x + 1, y)] if horizontal else [(x, y), (x, y + 1)]
    for cx, cy in cells:
        tiles[cy][cx] = DOOR
    DOORS.append(((x, y), horizontal, kind))


# ---------------------------------------------------------------- outdoors
# West yard: gate, courtyard and track, motor pool and helipad.
room("gate", "Gate", (1, 1, 21, 13), R)
fill(12, 3, 17, 7, C)  # guard booth slab
room("courtyard", "Courtyard and track", (1, 13, 21, 40), G)
# The track: a sand loop around the courtyard lawn.
for x in range(3, 19):
    tiles[15][x] = S
    tiles[37][x] = S
for y in range(15, 38):
    tiles[y][3] = S
    tiles[y][18] = S
fill(8, 24, 14, 29, C)  # smokers' slab
room("motor_pool", "Motor pool and helipad", (1, 40, 21, 63), C)
fill(4, 52, 15, 61, R)  # helipad
# The H in pale paving, big enough to show round the helicopter.
fill(6, 53, 8, 60, "Sidewalk")
fill(11, 53, 13, 60, "Sidewalk")
fill(8, 56, 11, 57, "Sidewalk")
fill(1, 41, 21, 42, R)  # the vehicle row's lane

# East path down to the river.
fill(105, 1, 111, 77, G)

# South yard: Patriot battery, drone hangar, pump house, river.
fill(1, 63, 111, 77, DI)
fill(20, 63, 111, 66, G)
room("patriot", "Patriot battery", (2, 64, 20, 76), S)
for px, py in [(5, 66), (11, 66), (5, 71), (11, 71)]:
    fill(px, py, px + 3, py + 3, C)  # launcher pads
# Drone hangar: a walled shed.
fill(29, 64, 55, 76, D)
room("hangar", "Drone hangar", (30, 65, 54, 75), M)
for y in (66, 74):  # painted bay lines
    fill(31, y, 53, y + 1, C)
door(29, 69, False)
door(41, 64, True)
# Pump house: a small walled station on the bank.
fill(73, 64, 88, 75, D)
room("pump_house", "Pump house", (74, 65, 87, 74), C)
door(79, 64, True)
door(85, 74, True)  # the second door, onto the bank
room("river", "River", (1, 75, 111, 78), SH)
fill(89, 74, 111, 75, SH)
fill(1, 78, 111, 83, WA)

# ------------------------------------------------------------ the building
fill(21, 1, 105, 63, D)

# Halls and corridors.
fill(22, 13, 24, 62, C)  # west hall
fill(22, 13, 104, 15, C)  # north corridor
fill(22, 38, 104, 40, C)  # south corridor
fill(22, 51, 104, 53, C)  # lower corridor

# North wing.
room("comms", "Comms room", (25, 2, 34, 12), L)
room("briefing", "Briefing room", (35, 2, 47, 12), T)
room("co_office", "CO's office", (48, 2, 58, 12), T)
room("scif", "SCIF", (59, 2, 69, 12), M)
room("bathroom", "Bathroom", (70, 5, 77, 12), L)
room("server_room", "Server room", (78, 2, 104, 12), M)

# Middle band.
room("break_room", "Break room", (25, 16, 37, 27), L)
room("vending", "Vending nook", (25, 28, 37, 37), L)
room("ops", "Ops floor", (38, 16, 76, 37), T)
room("c2", "C2 floor", (77, 16, 104, 37), M)

# South band, upper row.
room("gym", "Gym", (25, 41, 40, 50), L)
room("mess", "Mess hall", (41, 41, 62, 50), L)
room("rec", "Rec room", (63, 41, 78, 50), T)
room("barracks", "Barracks", (79, 41, 104, 50), L)

# South band, lower row.
room("lockers", "Locker room", (25, 54, 33, 62), L)
room("laundry", "Laundry", (34, 54, 43, 62), C)
room("armory", "Armory", (44, 54, 53, 62), M)
room("supply", "Supply closet", (54, 54, 60, 62), C)
room("chapel", "Chapel and memorial wall", (61, 54, 77, 62), T)
room("medical", "Medical", (78, 54, 104, 62), L)

# Doors out of the building.
door(21, 13, False, "exit")  # top of the west hall, onto the gate road
door(21, 26, False, "exit")  # courtyard
door(21, 45, False, "exit")  # motor pool
door(22, 62, True, "exit")   # south yard
door(104, 38, False, "exit")  # east path

# North rooms onto the north corridor (wall y 12).
for x in (29, 40, 52, 63, 72, 86):
    door(x, 12, True, "scif" if x == 63 else "")
# Middle rooms onto the north corridor (wall y 15).
for x in (30, 44, 68, 89):
    door(x, 15, True)
# Middle rooms onto the south corridor (wall y 37).
for x in (30, 50, 64, 89):
    door(x, 37, True)
# Middle band side doors.
door(24, 20, False)  # west hall -> break room
door(37, 21, False)  # break room -> ops floor
door(37, 31, False)  # ops floor -> vending nook
door(76, 26, False)  # ops floor -> C2 floor
# South upper rooms onto the south corridor (wall y 40) and lower corridor (wall y 50).
for x in (31, 50, 70, 90):
    door(x, 40, True)
for x in (35, 46, 70, 85):
    door(x, 50, True)
door(24, 45, False)  # west hall -> gym
# South lower rooms onto the lower corridor (wall y 53).
for x in (28, 38, 48, 68, 90):
    door(x, 53, True)
door(53, 57, False)  # armory -> supply closet
door(24, 57, False)  # west hall -> locker room

# Map border.
for x in range(W):
    tiles[0][x] = D
    tiles[H - 1][x] = D
for y in range(H):
    tiles[y][0] = D
    tiles[y][W - 1] = D


def passable(x, y):
    return 0 <= x < W and 0 <= y < H and tiles[y][x] not in (D, WA)


def reachable_from(start):
    seen = {start}
    q = deque([start])
    while q:
        x, y = q.popleft()
        for dx in (-1, 0, 1):
            for dy in (-1, 0, 1):
                n = (x + dx, y + dy)
                if n in seen or not passable(*n):
                    continue
                # No corner cutting past a wall (the sim's rule).
                if dx and dy and not (passable(x + dx, y) and passable(x, y + dy)):
                    continue
                seen.add(n)
                q.append(n)
    return seen


def room_of(x, y):
    for rid, (_, (x1, y1, x2, y2), _) in ROOMS.items():
        if x1 <= x < x2 and y1 <= y < y2:
            return rid
    return None


# ------------------------------------------------------------------ decor
# Furniture and signs: (x, y, sprite or None, scale, tint, sign label).
# Sprites drawn by tools/draw_dream_props.py are drawn at scale 0.5.
DECOR = []
DRAWN = 0.5


def prop(x, y, sprite, scale=0.35, tint=None):
    DECOR.append((x, y, sprite, scale, tint, None))


def drawn(x, y, name):
    """A prop drawn by tools/draw_dream_props.py."""
    prop(x, y, f"sprites/dream/{name}.png", DRAWN)


def sign(x, y, label, color=(0.18, 0.2, 0.24)):
    DECOR.append((x, y, None, 0, color, label))


def grid(xs, ys, sprite, scale=0.35, tint=None):
    for y in ys:
        for x in xs:
            prop(x, y, sprite, scale, tint)


DIM = (0.65, 0.65, 0.7, 0.85)

# Signs by every room's main door, so a glance says where you are.
for rid, (name, (x1, y1, x2, y2), _) in ROOMS.items():
    if rid in ("river",):
        continue
    sign(x1 + 1, y1, name.upper())

# A door frame on every door, so a gap in the wall reads as a way through.
for (x, y), horizontal, kind in DOORS:
    drawn(x, y, ("doorframe_u" if horizontal else "doorframe_v") + (f"_{kind}" if kind else ""))


# Ops floor: rows of desks. Kell's desk (57, 27) is the interactable; the
# desks around it are where the shifts sit (people are NPCs in the scene).
OPS_DESK_XS = (41, 45, 49, 53, 61, 65, 69, 73)
OPS_DESK_YS = (19, 23, 27, 31, 34)
for y in OPS_DESK_YS:
    for x in OPS_DESK_XS:
        prop(x, y, "sprites/dream/desk_pc.png")
        prop(x, y + 1, "sprites/dream/desk_chair.png", 0.44)
for y in (19, 23, 31, 34):
    prop(57, y, "sprites/dream/desk_pc.png")
    prop(57, y + 1, "sprites/dream/desk_chair.png", 0.44)
# C2 floor: screens on the wall at the back, left and right of the door, and the
# consoles facing them.
for x, shows in ((80, "strait"), (84, "sky"), (94, "strait"), (98, "list"), (102, "sky")):
    drawn(x, 16, f"big_screen_{shows}")
grid(range(82, 101, 4), (24, 28), "sprites/dream/desk_pc.png", 0.35, DIM)
# Break room: a second couch and a table.
prop(26, 25, "sprites/dream/couch.png", 0.35, DIM)
drawn(29, 20, "side_table")
# Vending nook: a row of machines, all but one empty.
prop(34, 29, "sprites/dream/vending_machine.png", 0.35, DIM)
prop(26, 33, "sprites/dream/vending_machine.png", 0.35, DIM)
# Comms room: the switchboard desks.
grid((29, 32), (3,), "sprites/dream/desk_pc.png", 0.3, DIM)
# Briefing room: seats facing the map.
for y in (8, 10):
    for x in range(37, 46, 2):
        drawn(x, y, "chair")
# CO's office.
prop(55, 4, "sprites/dream/desk_pc.png", 0.4)
prop(49, 10, "sprites/dream/couch.png", 0.3)
# SCIF.
grid((61, 67), (4, 9), "sprites/dream/desk_pc.png", 0.3, DIM)
# Server room: racks in rows.
grid(range(81, 103, 4), (4, 7), "sprites/dream/server_rack.png", 0.4)
# Bathroom: cubicles along the back wall, basins on the left.
for x in (71, 75):
    drawn(x, 5, "toilet")
drawn(70, 10, "basin")
# Medical: beds.
grid(range(81, 103, 5), (60,), "sprites/dream/bunk_bed.png", 0.3, (0.9, 0.95, 1.0, 1.0))
# Armory and supply: weapon lockers, shelves.
grid((46, 51), (59, 61), "sprites/dream/locker.png", 0.3, DIM)
for x in (55, 58):
    drawn(x, 60, "shelf")
# Chapel: pews.
grid(range(64, 75, 3), (60,), "sprites/dream/chapel_pew.png", 0.3)
# Rec room.
prop(72, 43, "sprites/dream/arcade_cabinet.png", 0.35, DIM)
# Laundry and lockers.
for x in (35, 36, 41, 42):  # two pairs of washers along the back wall
    drawn(x, 60, "washer")
grid((26, 31), (60,), "sprites/dream/locker.png", 0.3)
# Gym.
grid((27, 37), (48,), "sprites/dream/gym_rack.png", 0.35)
# Mess hall: tables in rows.
for y in (44, 47):
    for x in range(44, 61, 5):
        if (x, y) != (59, 47):  # the hot sauce table stands there
            drawn(x, y, "mess_table")
# Barracks: bunks in rows.
grid(range(82, 103, 4), (43, 48), "sprites/dream/bunk_bed.png", 0.35)
# Courtyard: a second bench.
drawn(6, 35, "bench")
# Motor pool.
for x in (3, 11, 15):
    drawn(x, 44, "humvee")
drawn(18, 48, "ammo_crates")
# Patriot battery: one launcher marker per pad.
for px, py in [(5, 66), (11, 66), (5, 71), (11, 71)]:
    drawn(px + 1, py + 1, "m903_launcher")
# Drone hangar: the wrecks the airframes came from.
for x in (34, 48):
    drawn(x, 72, "drone_wreck")
drawn(49, 68, "drone_airframe")
drawn(32, 72, "ammo_crates")
# Pump house: pipes and the new install.
drawn(76, 67, "pump")
drawn(76, 71, "pump")
drawn(84, 67, "shelf")

# ------------------------------------------------------------------ output


def map_section():
    lines = [f"        width: {W},", f"        height: {H},", "        tiles: ["]
    for y in range(H):
        lines.append(f"            {', '.join(tiles[y])},")
    lines.append("        ],")
    lines.append("        elevation: [")
    for _ in range(H):
        lines.append(f"            {','.join(['0'] * W)},")
    lines.append("        ],")
    return "\n".join(lines)


def decor_section(taken):
    """Every decor prop except those on a tile an interactable already uses."""
    out = ["        // BEGIN GENERATED DECOR (tools/gen_dream_base.py; do not edit by hand)"]
    for x, y, sprite, scale, tint, label in DECOR:
        if (x, y) in taken:
            continue
        if label is not None:
            r, g, b = tint
            out.append(
                f'        (pos: (x: {x}, y: {y}), marker: (color: ({r}, {g}, {b}), label: "{label}", sign: true)),'
            )
        else:
            t = f", tint: ({tint[0]}, {tint[1]}, {tint[2]}, {tint[3]})" if tint else ""
            out.append(f'        (pos: (x: {x}, y: {y}), sprite: "{sprite}", scale: {scale}{t}),')
    out.append("        // END GENERATED DECOR")
    return "\n".join(out)


def scene_positions(text):
    """(kind, id, x, y) of every interactable and person in the scene RON."""
    found = []
    for m in re.finditer(r'\(id: "([a-z0-9_]+)",[^()]*?(pos|home): \(x: (\d+), y: (\d+)\)', text):
        found.append((m.group(2), m.group(1), int(m.group(3)), int(m.group(4))))
    return found


def check(scene_text):
    errors = []
    reach = reachable_from(KELL_DESK)
    for rid, (name, (x1, y1, x2, y2), _) in ROOMS.items():
        cells = [(x, y) for x in range(x1, x2) for y in range(y1, y2) if passable(x, y)]
        if not any(c in reach for c in cells):
            errors.append(f"room {name} cannot be reached from Kell's desk")
    for (x, y), horizontal, _ in DOORS:
        if (x, y) not in reach:
            errors.append(f"door at ({x}, {y}) cannot be reached")
    positions = scene_positions(scene_text)
    rooms_with_props = set()
    for kind, pid, x, y in positions:
        if not passable(x, y):
            errors.append(f"{pid} at ({x}, {y}) stands in a wall or the river")
        elif (x, y) not in reach:
            errors.append(f"{pid} at ({x}, {y}) cannot be reached")
        if kind == "pos":
            rooms_with_props.add(room_of(x, y))
    for rid, (name, _, _) in ROOMS.items():
        if rid not in rooms_with_props:
            errors.append(f"room {name} has no interactable")
    taken = {(x, y) for kind, _, x, y in positions if kind == "pos"}
    for x, y, sprite, scale, *_ in DECOR:
        if not (0 <= x < W and 0 <= y < H) or tiles[y][x] in (D,):
            errors.append(f"decor at ({x}, {y}) sits in a wall")
        # A drawn prop beside an interactable hides it; people sit and sleep
        # beside furniture on purpose.
        if sprite is None or (x, y) in taken or "doorframe" in sprite or not scale == DRAWN:
            continue
        for kind, pid, px, py in positions:
            if kind == "pos" and max(abs(px - x), abs(py - y)) <= 1:
                errors.append(f"decor {sprite} at ({x}, {y}) crowds {pid} at ({px}, {py})")
    return errors


def main():
    scene_text = SCENE.read_text()
    if "--rooms" in sys.argv:
        for rid, (name, rect, floor) in ROOMS.items():
            print(f"{rid:12} {name:28} x {rect[0]}-{rect[2] - 1}  y {rect[1]}-{rect[3] - 1}  {floor}")
        return 0
    if "--check" not in sys.argv:
        text = MISSION.read_text()
        new, n = re.subn(
            r"(    map: Inline\(\n).*?(\n    \),\n    player_setup:)",
            lambda m: m.group(1) + map_section() + "\n" + m.group(2),
            text,
            count=1,
            flags=re.S,
        )
        assert n == 1, "map section not found in the mission"
        MISSION.write_text(new)
        new_scene, n = re.subn(
            r"        // BEGIN GENERATED DECOR.*?// END GENERATED DECOR",
            lambda m: decor_section({(x, y) for kind, _, x, y in scene_positions(scene_text) if kind == "pos"}),
            scene_text,
            count=1,
            flags=re.S,
        )
        assert n == 1, "GENERATED DECOR markers not found in the scene"
        SCENE.write_text(new_scene)
        scene_text = new_scene
        print(f"wrote {MISSION.relative_to(ROOT)} and the decor in {SCENE.relative_to(ROOT)}")
    errors = check(scene_text)
    for e in errors:
        print("ERROR:", e)
    print(f"{len(ROOMS)} rooms, {len(DOORS)} doors, {len(DECOR)} decor props, {len(errors)} errors")
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())
