#!/usr/bin/env python3
"""Draw everybody's face: assets/portraits/<face>.png, and <face>_angry, _uneasy and _glad for
the moods somebody has.

    python3 tools/draw_faces.py               all of them
    python3 tools/draw_faces.py kell zip      only these
    python3 tools/draw_faces.py --sheet F     and everybody on one sheet to look at

One pen for all (faces/ink.py), and a file for each company of people. Who shows which face, and
in which moods, stands in assets/portraits/portraits.ron. They are seen at 34 pixels beside a line,
at 96 in a talk and at up to 150 on a card, so that is how large they are, twice over for fine
screens. Needs rsvg-convert, pngquant and Pillow.
"""

import subprocess
import sys
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "assets/portraits"
sys.path.insert(0, str(ROOT / "tools/faces"))

import base_one, base_two, beasts_one, beasts_three, beasts_two, city, machines, officers  # noqa: E401, E402
from ink import raster  # noqa: E402

COMPANIES = (officers, base_one, base_two, city, beasts_one, beasts_two, beasts_three, machines)
SIZE = 192
# Who also stands on the card of an act or of an army.
LARGE = {"kelpie": 256, "felix_nine": 256, "thimble": 256, "mother_granite": 256, "rex_solstice": 256,
         "king_ringtail": 256, "the_eternal": 256}


def faces():
    """(face, mood, how to draw it), in the order of the files."""
    for company in COMPANIES:
        for face, moods in company.FACES.items():
            for mood, draw in moods.items():
                yield face, mood, draw


def main() -> int:
    args = sys.argv[1:]
    sheet = args.pop(args.index("--sheet") + 1) if "--sheet" in args else None
    only = [a for a in args if not a.startswith("--")]
    tiles, weight = [], 0
    for face, mood, draw in faces():
        if only and face not in only:
            continue
        size = LARGE.get(face, SIZE) if mood == "calm" else SIZE
        tile = raster(draw(), size)
        tiles.append(tile)
        file = OUT / (f"{face}.png" if mood == "calm" else f"{face}_{mood}.png")
        tile.save(file)
        subprocess.run(["pngquant", "--force", "--strip", "--speed", "1", "--nofs", "--output", file, "80", file], check=True)
        weight += file.stat().st_size
    print(f"{len(tiles)} faces, {weight / 1000:.0f} kB")
    if sheet:
        cols = 12
        rows = -(-len(tiles) // cols)
        page = Image.new("RGB", (cols * 104 + 8, 50 * -(-len(tiles) // 24) + rows * 104 + 12), "#14171c")
        for i, tile in enumerate(tiles):
            page.paste(tile.resize((34, 34), Image.Resampling.LANCZOS), (8 + i % 24 * 50, 8 + i // 24 * 50))
            page.paste(tile.resize((96, 96), Image.Resampling.LANCZOS),
                       (8 + i % cols * 104, 50 * -(-len(tiles) // 24) + 12 + i // cols * 104))
        page.save(sheet)
    return 0


if __name__ == "__main__":
    sys.exit(main())
