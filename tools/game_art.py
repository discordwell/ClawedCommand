#!/usr/bin/env python3
"""Make the art the game loads from the large originals.

    python3 tools/game_art.py

Reads tools/asset_pipeline/originals/{buildings,portraits}/ and writes the same
names to assets/. A building is drawn about 100 pixels wide, so its frame is 256
pixels here and 1024 there. Needs Pillow and pngquant.
"""

import subprocess
import sys
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw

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


def without_white_card(img: Image.Image) -> Image.Image:
    """Clear a plain white background, from the corners inwards."""
    corners = [(0, 0), (img.width - 1, 0), (0, img.height - 1), (img.width - 1, img.height - 1)]
    if any(min(img.getpixel(c)) < 245 for c in corners):
        return img
    marked = img.convert("RGB")
    for corner in corners:
        ImageDraw.floodfill(marked, corner, (255, 0, 255), thresh=40)
    card = ImageChops.difference(marked, Image.new("RGB", img.size, (255, 0, 255))).convert("L")
    img.putalpha(card.point(lambda v: 255 if v else 0))
    return img


def make(job: tuple[Path, Path, float]) -> tuple[int, int]:
    src, dst, factor = job
    img = without_white_card(Image.open(src).convert("RGBA"))
    small = premultiplied_resize(img, (round(img.width / factor), round(img.height / factor)))
    small.save(dst, optimize=True)
    # 256 colours of its own per picture; pngquant leaves alone what would suffer.
    subprocess.run(
        ["pngquant", "--quality", "85-99", "--strip", "--force", "--ext", ".png", "--", dst],
        stderr=subprocess.DEVNULL,
    )
    return src.stat().st_size, dst.stat().st_size


def main() -> int:
    for name, out_dir, factor in JOBS:
        out_dir.mkdir(parents=True, exist_ok=True)
        # The *_ambient and *_construct sheets are other drawings of the same
        # buildings, cut badly. The game shows the still pictures.
        files = sorted(
            f
            for f in (ORIGINALS / name).glob("*.png")
            if not f.stem.endswith(("_ambient", "_construct"))
        )
        jobs = [(f, out_dir / f.name, factor) for f in files]
        with ProcessPoolExecutor(max_workers=4) as pool:
            sizes = list(pool.map(make, jobs))
        before, after = (sum(s[i] for s in sizes) for i in (0, 1))
        print(f"{name}: {len(jobs)} files, {before >> 20} MB -> {after / 1e6:.1f} MB")
    return 0


if __name__ == "__main__":
    sys.exit(main())
