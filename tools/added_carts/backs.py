"""Draws the backs of the carts, for the shelf's turned-over cart: the same grey moulded plastic as the
fronts, and over it what is not plastic, the printed labels and the steel of the screws.

    python3 tools/added_carts/backs.py assets

reads each <name>_cart.png for the silhouette and writes <name>_back.png, the grey the app tints, and
<name>_print.png, which it lays on as it is. Every size is in millimetres from the top left, looking at
the back. Needs numpy, Pillow, and the Liberation and IPAex Gothic fonts.

Where the shapes come from:
  gb, gba     measured original shells: https://github.com/Pizzahandhelds/gameboycartcad (sizes only)
  sfc         RetroXR's model of a real cartridge (GPL-3.0), as are the oval and the labels in backs/
  nes, snes,  the sizes and layout RetroXR gives for its models, with the same markings
  genesis
  gbc         the Game Boy's layout on the Game Boy Color's outline
  famicom, megadrive, gg    built up here
"""

import pathlib
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFont

from draw import FACE, OVER, PX, Solid, blur, plastic, save, small

HERE = pathlib.Path(__file__).parent
FONTS = "/usr/share/fonts"
SANS = f"{FONTS}/truetype/liberation/LiberationSans-Bold.ttf"
SERIF = f"{FONTS}/truetype/liberation/LiberationSerif-Bold.ttf"
GOTHIC = f"{FONTS}/opentype/ipaexfont-gothic/ipaexg.ttf"


class Back(Solid):
    """The back as heights in millimetres, and the things on it that keep their own colour."""

    def __init__(self, w, h):
        super().__init__(w, h, 1)
        self.w, self.h = w, h
        self.z[:] = 0
        self.prints = []
        self.screws = []

    def words(self, text, cx, cy, tall, wide=None, font=SANS):
        """A mask of `text` with capitals `tall` high, `wide` across when that is given."""
        f = ImageFont.truetype(font, 200)
        x0, y0, x1, y1 = f.getbbox(text)
        cap = f.getbbox("日" if font == GOTHIC else "H")
        img = Image.new("L", (x1 - x0, y1 - y0), 0)
        ImageDraw.Draw(img).text((-x0, -y0), text, font=f, fill=255)
        k = tall * PX / (cap[3] - cap[1])
        size = (round(wide * PX) if wide else round(img.width * k), round(img.height * k))
        return self.stamp(img.resize(size, Image.LANCZOS), cx, cy)

    def stamp(self, img, cx, cy):
        at = Image.new("L", self.size, 0)
        at.paste(img, (round(cx * PX - img.width / 2), round(cy * PX - img.height / 2)))
        return np.asarray(at) > 127

    def oval(self, cx, cy, wide, z=0.3):
        """The maker's oval with PAT. PEND. MADE IN JAPAN under it."""
        img = Image.open(HERE / "backs/oval.png").convert("L")
        w = round(wide * PX)
        img = img.resize((w, round(w * img.height / img.width)), Image.LANCZOS)
        self.add(self.stamp(img, cx, cy), z)

    def disc(self, cx, cy, r):
        return self.mask(
            lambda d: d.ellipse([(cx - r) * PX, (cy - r) * PX, (cx + r) * PX, (cy + r) * PX], fill=255)
        )

    def screw(self, cx, cy, bore, head, bit):
        self.set(self.disc(cx, cy, bore), -1.8)
        self.screws.append((cx, cy, head, bit))

    def label(self, img, x0, y0, x1, y1, r=0):
        self.prints.append((img, x0, y0, x1, y1, r))


def pak():
    """Two shallow channels, a framed panel at the top, and the foot a step down."""
    s = Back(56.75, 64.75)
    s.add(s.box(12.1, 0, 15, 54.3) | s.box(41.8, 0, 44.8, 54.3), -0.12)
    s.add(s.box(18.5, 2.1, 38.3, 5.2), -0.16)
    s.add(s.words("MADE IN JAPAN", 28.4, 3.65, 1.6, 17.6), 0.26)
    s.add(s.words("PAT. PEND.", 28.4, 7.2, 1.35, 11), 0.22)
    s.add(s.disc(28.4, 22.9, 1.3) & ~s.disc(28.4, 22.9, 1.1), -0.12)
    s.add(s.box(0, 54.3, 56.75, 64.75), -0.3)
    s.screw(28.4, 47.8, 2.6, 2.0, "bit")
    return s


def gba():
    s = Back(60, 34.5)
    s.add(s.box(13.2, 0, 16.1, 23.8) | s.box(44, 0, 46.9, 23.8), -0.12)
    s.add(s.box(18.2, 8.2, 41.8, 19.6, 0.8), -0.3)
    s.oval(30, 12.4, 14, 0.28)
    # Only the oval: this one's small print is its own.
    s.set(s.box(18.6, 14.0, 41.4, 19.2), -0.3)
    s.add(s.words("MODEL NO. AGB-002", 30, 15.4, 1.25, 16), 0.28)
    s.add(s.words("PAT. PEND. MADE IN JAPAN", 30, 17.7, 1.1, 20), 0.28)
    s.add(s.box(0, 23.8, 60, 34.5), -0.3)
    s.screw(30, 3.5, 2.6, 1.75, "tri")
    return s


def nes():
    s = Back(120, 134)
    across = np.arange(s.size[0]) / PX
    down = np.arange(s.size[1])[:, None] / PX
    side = np.clip(1 - np.minimum(across, 120 - across) / 5.3, 0, 1)
    s.z = s.z - 4.0 * np.maximum(side, np.clip(1 - down / 5.3, 0, 1))
    s.add(s.box(14, 17, 106, 53.5, 1), -0.5)
    s.label("nes", 15, 18, 105, 52.4, 0.8)
    s.screw(60, 64, 4.4, 3.2, "bit")
    s.screw(17.5, 101, 4.4, 3.2, "bit")
    s.screw(102.5, 101, 4.4, 3.2, "bit")
    s.add(s.box(30, 76, 90, 97, 1), -0.5)
    s.oval(60, 86.5, 42, 0.4)
    return s


def snes():
    s = Back(135.5, 87)
    s.add(s.box(0, 0, 20.6, 87) | s.box(114.9, 0, 135.5, 87), -0.6)
    s.add(s.box(43, 7, 92.5, 27, 3), -0.35)
    s.oval(67.75, 17.2, 34, 0.4)
    s.add(s.box(30.5, 42, 105, 73.4, 3), 0.25)
    s.add(s.box(32, 43.5, 103.5, 71.9, 2), -0.4)
    s.label("snes", 32.5, 44, 103, 71.4, 1.6)
    return s


def sfc():
    s = Back(128, 87.5)
    x0, x1 = 20.2, 107.8
    k = (x1 - x0) / 1024
    for i in range(60):
        y = 1.0 + i * 1.483
        s.add(s.box(x0 + 0.5, y, x1 - 0.5, y + 0.55), -0.35)
    s.add(s.box(x0 - 0.2, 0, x0 + 0.2, 87.5) | s.box(x1 - 0.2, 0, x1 + 0.2, 87.5), -0.5)
    s.set(s.box(x0 + 60 * k, 0, x0 + 176 * k, 1.1) | s.box(x0 + 847 * k, 0, x0 + 963 * k, 1.1), -1.5)
    s.set(s.box(x0 + 233 * k, 7.4, x0 + 789 * k, 25.7, 3), 0.1)
    s.add(s.box(x0 + 240 * k, 8.0, x0 + 782 * k, 25.1, 2.5), -0.3)
    s.oval(64, 16.8, 31, 0.4)
    s.set(s.box(x0 + 46 * k, 45.4, x0 + 978 * k, 79.8, 3.5), 0.1)
    s.add(s.box(x0 + 57 * k, 46.3, x0 + 967 * k, 78.9, 2.8), -0.4)
    s.label("sfc", x0 + 62 * k, 46.7, x0 + 962 * k, 78.5, 2.4)
    return s


def sega_logo(s, cx, cy, h):
    from draw import sega

    wide = h * (4 * 1.12 + 3 * 0.42)
    return sega(s, cx - wide / 2, cy - h / 2, h)


CARE = [
    "CAUTION",
    "o Avoid exposing cartridge to extreme temperature.",
    "o Be careful not to immerse cartridge in water.",
    "o For protection, when cartridge is not in use, place",
    "   cartridge inside protective plastic case.",
]


def ridges(s, x0, x1, y, n, pitch, tall=0.9):
    for i in range(n):
        s.add(s.box(x0, y + i * pitch, x1, y + i * pitch + tall, tall / 2), 0.5)


def genesis():
    s = Back(108, 67)
    # The rear half is cut away at both sides, which leaves the front half's lip.
    s.set(s.box(0, 27, 7, 67) | s.box(101, 27, 108, 67), -4)
    ridges(s, 30, 78, 3.0, 4, 1.9)
    s.add(s.box(36, 13.4, 72, 25.4, 1.2), -0.45)
    s.add(sega_logo(s, 54, 19.4, 5.2), 0.45)
    s.add(s.box(19, 33, 89, 56, 1.2), -0.45)
    for i, line in enumerate(CARE):
        mask = s.words(line, 54, 36 + i * 4.3, 1.8 if i else 2.3, None, SERIF)
        if i:
            left = np.flatnonzero(mask.any(0))[0]
            mask = np.roll(mask, round(22 * PX) - left, 1)
            if i == 4:
                mask = np.roll(mask, round(2.6 * PX), 1)
        s.add(mask, 0.4)
    for x in (14.5, 93.5):
        s.screw(x, 20, 3.6, 2.4, "bit")
    return s


def megadrive():
    s = Back(120, 72.4)
    s.add(s.box(9.3, 0, 110.7, 72.4), 1.4)
    ridges(s, 36, 84, 3.2, 4, 1.9)
    s.add(s.box(42, 14.4, 78, 27, 1.2), -0.45)
    s.add(sega_logo(s, 60, 20.7, 5.2), 0.45)
    s.add(s.box(23, 35, 97, 60, 1.2), -0.45)
    s.add(s.words("使用上のご注意", 60, 38.6, 2.8, None, GOTHIC), 0.4)
    lines = [
        "●精密機器ですので、極端な温度条件での",
        "　使用や保管、強いショックを避けてください。",
        "●端子部に触れたり、水にぬらさないでください。",
        "●ご使用後はケースに入れて保管してください。",
    ]
    for i, line in enumerate(lines):
        mask = s.words(line, 60, 43.8 + i * 4.2, 2.3, None, GOTHIC)
        left = np.flatnonzero(mask.any(0))[0]
        s.add(np.roll(mask, round((27 + (i == 1) * 2.6) * PX) - left, 1), 0.4)
    for x in (18.5, 101.5):
        s.screw(x, 21, 3.6, 2.4, "bit")
    return s


def game_gear():
    s = Back(66, 63.7)
    s.add(s.box(0, 0, 66, 17.6), 0.9)
    ridges(s, 14, 52, 3.4, 5, 2.2, 1.0)
    s.screw(33, 25.4, 2.9, 2.1, "bit")
    s.add(s.box(18, 32.4, 48, 42.6, 5.1), -0.4)
    s.add(sega_logo(s, 33, 37.5, 4.0), 0.4)
    s.add(s.words("MADE IN JAPAN", 33, 46.6, 1.7, 17), 0.3)
    s.add(s.box(0, 53, 66, 63.7), -0.3)
    return s


def famicom():
    s = Back(108, 69.4)
    s.add(s.box(4, 4.2, 104, 56, 1.8), 0.4)
    s.add(s.box(0, 60.1, 108, 69.4), -0.6)
    s.oval(54, 14.4, 30, 0.35)
    s.add(s.box(23, 24.4, 85, 51.4, 1), -0.3)
    s.label("famicom", 23.6, 25, 84.4, 50.8, 0.8)
    return s


def famicom_label():
    """The white notice, set anew."""
    img = Image.new("RGBA", (912, 387), (232, 230, 222, 255))
    d = ImageDraw.Draw(img)
    f = lambda size: ImageFont.truetype(GOTHIC, size)
    ink = (38, 38, 42)
    d.text((456, 48), "使用上のご注意", font=f(48), fill=ink, anchor="mm")
    lines = [
        "１）精密機器ですので、極端な温度条件下での使用や保管",
        "　　および強いショックを避けてください。また絶対に",
        "　　分解しないでください。",
        "２）端子部に手を触れたり、水にぬらすなど、汚さない",
        "　　ようにしてください。故障の原因となります。",
        "３）シンナー、ベンジン、アルコール等の揮発油でふか",
        "　　ないでください。",
    ]
    for i, line in enumerate(lines):
        d.text((40, 100 + i * 39), line, font=f(33), fill=ink, anchor="lm")
    return img


def art(name):
    if name == "famicom":
        return famicom_label()
    return Image.open(HERE / f"backs/{name}.png").convert("RGBA")


def steel(size, bit):
    """A security screw's head as it looks from straight above, `size` pixels across."""
    ys, xs = (np.mgrid[0:size, 0:size] + 0.5) / size * 2 - 1
    r, turn = np.hypot(xs, ys), np.arctan2(ys, xs)
    grey = 178 - 46 * (ys * 0.8 + xs * 0.4) * np.clip(r * 1.4 - 0.4, 0, 1)
    if bit == "bit":
        # A round post in a scalloped ring.
        ring = (r < 0.70 + 0.08 * np.cos(turn * 6)) & (r > 0.36)
        grey = np.where(ring, 62 + 30 * ys, grey)
    else:
        for i in range(3):
            a = i * 2 * np.pi / 3 - np.pi / 2
            along, side = xs * np.cos(a) + ys * np.sin(a), xs * np.sin(a) - ys * np.cos(a)
            grey = np.where((along > 0) & (along < 0.62) & (np.abs(side) < 0.16), 48, grey)
    return np.clip(grey, 0, 255), r < 0.97


def draw(folder, name, s, seed):
    outline = Image.open(f"{folder}/{name}_cart.png").getchannel("A").transpose(Image.FLIP_LEFT_RIGHT)
    w, h = canvas = outline.size
    alpha = np.asarray(outline)
    big = (w * OVER, h * OVER)
    solid = np.asarray(outline.resize(big, Image.BICUBIC)) > 127
    ys, xs = np.flatnonzero((alpha > 127).any(1)), np.flatnonzero((alpha > 127).any(0))
    x0, y0, x1, y1 = (v * OVER for v in (xs[0], ys[0], xs[-1] + 1, ys[-1] + 1))
    kx, ky = (x1 - x0) / s.w, (y1 - y0) / s.h
    z = np.zeros(big[::-1], np.float32)
    fit = Image.fromarray(s.z.astype(np.float32)).resize((x1 - x0, y1 - y0), Image.BOX)
    z[y0:y1, x0:x1] = np.asarray(fit)
    grey = plastic(z + 8.0, solid, canvas, FACE, seed + 40)
    # The fronts are lit from above, so what slopes up to the light is a little brighter.
    fall = np.gradient(blur(z, 2.0), axis=0) * OVER
    grey += small(np.clip(fall, -0.25, 0.25) * 60 * solid, canvas)
    grey = np.clip(grey, 40, 205)
    out = np.dstack([np.round(grey)] * 3 + [alpha]).astype(np.uint8)
    Image.fromarray(out).convert("LA").save(f"{folder}/{name}_back.png", optimize=True)

    over = Image.new("RGBA", big, (0, 0, 0, 0))
    for img, a, b, c, d, r in s.prints:
        size = (round((c - a) * kx), round((d - b) * ky))
        paper = np.asarray(art(img).convert("RGB").resize(size, Image.LANCZOS)).astype(float)
        # The cut edge of the paper: light along the top, dark along the foot.
        edge = np.zeros(size[::-1])
        edge[: OVER // 2], edge[-OVER // 2 :] = 26, -34
        edge[:, : OVER // 2], edge[:, -OVER // 2 :] = 14, -20
        rng = np.random.default_rng(seed + 60)
        paper = np.clip(paper * 0.96 + edge[..., None] + rng.normal(0, 5, size[::-1])[..., None], 0, 255)
        cut = Image.new("L", size, 0)
        ImageDraw.Draw(cut).rounded_rectangle([0, 0, size[0] - 1, size[1] - 1], r * kx, fill=255)
        over.paste(Image.fromarray(paper.astype(np.uint8)), (x0 + round(a * kx), y0 + round(b * ky)), cut)
    for cx, cy, r, bit in s.screws:
        head, on = steel(round(2 * r * kx), bit)
        img = Image.fromarray(np.dstack([head, head, head * 1.02]).clip(0, 255).astype(np.uint8))
        at = (x0 + round((cx - r) * kx), y0 + round(cy * ky - r * kx))
        over.paste(img, at, Image.fromarray((on * 255).astype(np.uint8)))
    over.resize(canvas, Image.BOX).save(f"{folder}/{name}_print.png", optimize=True)


BACKS = {
    "gba": gba,
    "gb": pak,
    "gbc": pak,
    "nes": nes,
    "famicom": famicom,
    "snes": snes,
    "sfc": sfc,
    "genesis": genesis,
    "megadrive": megadrive,
    "gg": game_gear,
}


if __name__ == "__main__":
    for seed, (name, back) in enumerate(BACKS.items()):
        if len(sys.argv) < 3 or name in sys.argv[2:]:
            draw(sys.argv[1], name, back(), seed)
