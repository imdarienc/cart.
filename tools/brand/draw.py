"""Draws the cart. wordmark into every picture that carries it, at the size and place Slot's had.

    python3 tools/brand/draw.py

Run from the repository's root. It redraws the boot logo, the cartridge on the update screen, the
Android icon and the web icons in place. Needs numpy, Pillow and fontTools.
"""

import numpy as np
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont
from PIL import Image, ImageDraw, ImageFont

FONT = "crates/slot-ui/assets/label.ttf"
WORD = "cart."
INK = (244, 245, 249)
TRACKING = -0.008
OVER = 8


def word(px):
    """The wordmark's coverage, cut to its ink."""
    font = ImageFont.truetype(FONT, round(px * OVER))
    image = Image.new("L", (round(px * OVER * 5), round(px * OVER * 2)))
    draw, x = ImageDraw.Draw(image), px * OVER / 2
    for letter in WORD:
        draw.text((x, px * OVER / 4), letter, font=font, fill=255)
        x += font.getlength(letter) + TRACKING * px * OVER
    image = image.crop(image.getbbox())
    w, h = (-(-side // OVER) for side in image.size)
    whole = Image.new("L", (w * OVER, h * OVER))
    whole.paste(image, (0, h * OVER - image.height))
    return whole.resize((w, h), Image.BOX)


def boot_logo():
    ink = word(97)
    for path in ("card/System/bootlogo.bmp", "web/public/bootlogo.bmp"):
        ground = Image.open(path).convert("RGB").getpixel((0, 0))
        out = Image.new("RGB", ink.size, ground)
        out.paste(INK, (0, 0), ink)
        out.save(path)


def relabel(path, panel, foot, px):
    """Wipe a cartridge's label with its own gradient and letter it again, on the same baseline."""
    art = Image.open(path).convert("RGBA")
    x0, y0, x1, y1 = panel
    pixels = np.array(art)
    pixels[y0:y1, x0:x1] = pixels[y0:y1, x0 + 1 : x0 + 2]
    art = Image.fromarray(pixels)
    ink = word(px)
    art.paste((*INK, 255), ((x0 + x1 - ink.width) // 2, foot - ink.height), ink)
    art.save(path, optimize=True)


def icons():
    font = TTFont(FONT)
    glyphs = font.getGlyphSet()
    name = font.getBestCmap()[ord("c")]
    scale = 11.6 / 1140
    pen = SVGPathPen(glyphs, ntos=lambda v: f"{v:.2f}".rstrip("0").rstrip("."))
    glyphs[name].draw(TransformPen(pen, (scale, 0, 0, -scale, 6.4, 21.5)))
    colour = "#%02x%02x%02x" % INK
    marks = (
        f'<path d="{pen.getCommands()}" fill="{colour}"/>'
        f'<rect x="18.6" y="17" width="4.6" height="4.6" rx="1" fill="{colour}"/>'
    )
    svg = (
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32"><rect x=".75" y=".75" width="30.5"'
        ' height="30.5" rx="6.25" fill="#1b1b21" stroke="#4d4d57" stroke-width="1.5"/>' + marks + "</svg>"
    )
    for path in ("web/public/favicon.svg", "site/docs/favicon.svg"):
        with open(path, "w") as out:
            out.write(svg + "\n")


if __name__ == "__main__":
    boot_logo()
    relabel("assets/update_cart.png", (49, 51, 311, 185), 151, 85.5)
    relabel("site/docs/assets/doc-cart.png", (49, 51, 311, 185), 151, 85.5)
    for size, k in (("xxxhdpi", 1), ("hdpi", 162 / 432)):
        panel = [round(v * k) for v in (123, 178, 309, 271)]
        path = f"android/res/mipmap-{size}/ic_launcher_foreground.png"
        relabel(path, panel, round(254 * k), 77.5 * k * 0.93)
    icons()
