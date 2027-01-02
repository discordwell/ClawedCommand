"""Claude's sign, the paw whose toes fly off like sparks, as a picture for the poster on the end card.
The same shape as `paw` in crates/cc_client/src/renderer/mark_images.rs, in its violet (selection.rs, CLAUDE).

    python3 tools/draw_claude_sign.py      # writes assets/portraits/claude_sign.png
"""
from pathlib import Path

import numpy as np
from PIL import Image

N = 128
VIOLET, PLATE = (168, 92, 255), (20, 24, 38)

y, x = np.mgrid[0:N, 0:N]
px, py = (x + 0.5) / N * 2 - 1, -((y + 0.5) / N * 2 - 1)
px, py = px * 1.3, py * 1.3 + 0.34


def toe(angle):
    way = np.array([np.sin(angle), np.cos(angle)])
    a, b = way * 0.5, way * 0.98
    t = np.clip(((px - a[0]) * (b - a)[0] + (py - a[1]) * (b - a)[1]) / ((b - a) ** 2).sum(), 0, 1)
    return np.hypot(px - a[0] - t * (b - a)[0], py - a[1] - t * (b - a)[1]) - (0.06 + 0.11 * t)


ball = np.hypot(px, py * 1.18) - 0.36
paw = np.minimum.reduce([ball] + [toe(a) for a in (-1.28, -0.44, 0.44, 1.28)])
ink = np.clip(0.5 - paw * N / 2.6, 0, 1)[..., None]
picture = np.array(VIOLET) * ink + np.array(PLATE) * (1 - ink)
out = Path(__file__).parent.parent / "assets/portraits/claude_sign.png"
Image.fromarray(picture.round().astype(np.uint8)).save(out, optimize=True)
