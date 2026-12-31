#!/usr/bin/env python3
"""Make the art the game loads from the large originals.

    python3 tools/game_art.py

Reads tools/asset_pipeline/originals/{buildings,portraits}/ and writes the same
names to assets/. A building is drawn about 100 pixels wide, so its frame is 256
pixels here and 1024 there. The files are
reduced to 256 colours, which these flat drawings do not show.
"""

import sys
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
ORIGINALS = ROOT / "tools/asset_pipeline/originals"
JOBS = [
    # (originals, game folder, longest edge of the original -> size here)
    ("buildings", ROOT / "assets/sprites/buildings", 1024 / 256),
    ("portraits", ROOT / "assets/portraits", 1024 / 512),
]


def premultiplied_resize(img: Image.Image, size: tuple[int, int]) -> Image.Image:
    """Resize without the dark or white fringe that clear pixels leave."""
    return img.convert("RGBa").resize(size, Image.LANCZOS).convert("RGBA")


def main() -> int:
    for name, out_dir, factor in JOBS:
        out_dir.mkdir(parents=True, exist_ok=True)
        before = after = 0
        # The *_ambient and *_construct sheets are other drawings of the same
        # buildings, cut badly. The game shows the still pictures.
        files = sorted(
            f
            for f in (ORIGINALS / name).glob("*.png")
            if not f.stem.endswith(("_ambient", "_construct"))
        )
        for src in files:
            img = Image.open(src).convert("RGBA")
            small = premultiplied_resize(
                img, (round(img.width / factor), round(img.height / factor))
            )
            dst = out_dir / src.name
            small.quantize(256, method=Image.Quantize.FASTOCTREE, dither=Image.Dither.NONE).save(
                dst, optimize=True
            )
            before += src.stat().st_size
            after += dst.stat().st_size
        print(f"{name}: {len(files)} files, {before >> 20} MB -> {after / 1e6:.1f} MB")
    return 0


if __name__ == "__main__":
    sys.exit(main())
