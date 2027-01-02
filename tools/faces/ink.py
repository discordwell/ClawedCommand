"""The pen that draws everybody's face: a few words of SVG on a square of 200 by 200,
and how a drawing becomes pixels. Needs rsvg-convert and Pillow."""

import io
import subprocess

from PIL import Image

INK = "#15131a"
PAPER = "#fffae9"
MOUTH = "#511e2a"


class Drawing:
    def __init__(self, ground):
        self.parts = [
            '<svg xmlns="http://www.w3.org/2000/svg" width="200" height="200" '
            'viewBox="0 0 200 200" stroke-linejoin="round" stroke-linecap="round">',
            f'<rect width="200" height="200" fill="{ground}"/>']
        self.put = self.parts.append

    def path(self, d, color=INK, width=0, stroke=INK):
        edge = f' stroke="{stroke}" stroke-width="{width}"' if width else ""
        self.put(f'<path d="{d}" fill="{color}"{edge}/>')

    def line(self, d, width=4, color=INK):
        self.path(d, "none", width, color)

    def oval(self, x, y, rx, ry, color, width=0):
        self.put(f'<ellipse cx="{x}" cy="{y}" rx="{rx}" ry="{ry}" fill="{color}" '
                 f'stroke="{INK}" stroke-width="{width}"/>')

    def group(self, transform):
        self.put(f'<g transform="{transform}">')

    def clip(self, key, d):
        self.put(f'<clipPath id="{key}"><path d="{d}"/></clipPath><g clip-path="url(#{key})">')

    def end(self):
        self.put("</g>")

    def svg(self):
        return ("\n".join(self.parts) + "</svg>").encode()


def raster(svg, size=192):
    """Drawn four times as large and made small, so that the ink stays clean."""
    big = str(4 * size)
    png = subprocess.run(["rsvg-convert", "-w", big, "-h", big], input=svg, stdout=subprocess.PIPE, check=True).stdout
    with Image.open(io.BytesIO(png)) as im:
        return im.convert("RGB").resize((size, size), Image.Resampling.LANCZOS)
