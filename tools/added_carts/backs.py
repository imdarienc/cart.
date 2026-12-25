"""Draws the backs of the carts, for the shelf's turned-over cart: the same grey moulded plastic as the
fronts, and over it what is not plastic, the printed labels and the steel of the screws.

    python3 tools/added_carts/backs.py assets

reads each <name>_cart.png for the silhouette and writes <name>_back.png, the grey the app tints, and
<name>_print.png, which it lays on as it is. Every size is in millimetres from the top left, looking at
the back. Needs numpy, Pillow, and the Liberation and IPAex Gothic fonts.

Where the shapes come from:
  gb, gba     measured original shells: https://github.com/Pizzahandhelds/gameboycartcad (sizes only)
  sfc         RetroXR's model of a real cartridge (GPL-3.0), as are the oval and the labels in backs/
  nes, famicom, sfc, genesis, megadrive, gg    measured off scans of real cartridges on archive.org
  snes        the sizes RetroXR gives for its model, and the Super Famicom's layout
  gbc         the Game Boy's layout on the Game Boy Color's outline
"""

import pathlib
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFont

from draw import FACE, OVER, PX, Solid, blur, plastic, save, small

HERE = pathlib.Path(__file__).parent
FONTS = "/usr/share/fonts"
SANS = f"{FONTS}/truetype/liberation/LiberationSans-Bold.ttf"
PLAIN = f"{FONTS}/truetype/liberation/LiberationSans-Regular.ttf"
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

    def wordmark(self, cx, cy, wide):
        """The maker's name alone, out of the oval."""
        img = Image.open(HERE / "backs/oval.png").convert("L").crop((84, 74, 1030, 210))
        w = round(wide * PX)
        img = img.resize((w, round(w * img.height / img.width)), Image.LANCZOS)
        return self.stamp(img, cx, cy)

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


def nes(notice="nes"):
    s = Back(120, 134)
    across = np.arange(s.size[0]) / PX
    down = np.arange(s.size[1])[:, None] / PX
    side = np.clip(1 - np.minimum(across, 120 - across) / 5.1, 0, 1)
    s.z = s.z - 4.0 * np.maximum(side, np.clip(1 - down / 5, 0, 1))
    # The grip cut into the top, in four steps.
    grip = s.box(75, -4, 101.2, 17.2, 1.5)
    s.set(grip, -4.0)
    for y in (0.6, 5, 10, 14.9):
        s.set(s.box(75.8, y, 100.4, y + 1.0), -3.2)
    s.add(s.box(1.1, 0, 7.3, 1.2) | s.box(109, 0, 115.2, 1.2), -1.0)
    for x, y in ((59.8, 59.2), (7.3, 100.5), (112.3, 100.5)):
        s.set(s.disc(x, y, 3.6), 0.12)
        s.screw(x, y, 2.7, 1.9, "bit")
    s.add(s.box(19.9, 65, 99.7, 97.2, 1), -0.3)
    s.label(notice, 20.4, 65.5, 99.2, 96.7, 0.8)
    s.add(s.box(34.5, 107.6, 84.8, 123, 0.6), -0.3)
    s.add(s.wordmark(54, 112.4, 20.6), 0.32)
    s.add(s.words("PAT.PEND. MADE IN JAPAN", 60.4, 119.2, 1.7, 33.4), 0.28)
    return s


def snes():
    s = Back(135.5, 87)
    s.add(s.box(0, 0, 20.6, 87) | s.box(114.9, 0, 135.5, 87), -0.6)
    s.add(s.box(43, 7, 92.5, 27, 3), -0.35)
    s.oval(67.75, 17.2, 34, 0.4)
    s.add(s.box(30.5, 42, 105, 73.4, 3), 0.25)
    s.add(s.box(32, 43.5, 103.5, 71.9, 2), -0.4)
    # The clips' two slots, which open at the top.
    s.set(s.box(30.7, 0, 40.2, 1.1) | s.box(95.3, 0, 104.8, 1.1), -1.5)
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
    s.set(s.box(x0 + 46 * k, 46.7, x0 + 978 * k, 81.1, 3.5), 0.1)
    s.add(s.box(x0 + 57 * k, 47.6, x0 + 967 * k, 80.2, 2.8), -0.4)
    s.label("sfc", x0 + 62 * k, 48.0, x0 + 962 * k, 79.8, 2.4)
    # The screws go in from the front, and their wells are open here.
    s.set(s.disc(7, 81, 2.5) | s.disc(121, 81, 2.5), -5)
    return s


def sega_logo(s, cx, cy, wide, tall):
    from draw import sega

    plate = Solid(80, 20, 1)
    letters = sega(plate, 5, 5, 10)
    ys, xs = np.flatnonzero(letters.any(1)), np.flatnonzero(letters.any(0))
    img = Image.fromarray(letters[ys[0] : ys[-1] + 1, xs[0] : xs[-1] + 1])
    img = img.convert("L").resize((round(wide * PX), round(tall * PX)), Image.LANCZOS)
    return s.stamp(img, cx, cy)


def trough(s, x0, y0, x1, y1, r):
    """The long hollow for a finger: it falls away from its top edge and climbs back at the foot."""
    down = np.clip((np.arange(s.size[1])[:, None] / PX - y0) / (y1 - y0), 0, 1)
    s.add(s.box(x0, y0, x1, y1, r), -3.2 * np.sin(np.pi * down**0.8) - 0.5)


PATENTS = [
    "Patents: U.S. Nos. 4,442,486/",
    "4,454,594/4,462,076; Europe No.",
    "80244; Canada No. 1,183,276;",
    "Hong Kong No. 88-4302;",
    "Singapore No. 88-155; Japan",
    "No. 82-205605 (Pending)",
]
CARE = [
    "CAUTION",
    "• Avoid exposing cartridge to extreme",
    "   temperatures.",
    "• Be careful not to immerse cartridge in water.",
    "• For protection, place cartridge inside",
    "   protective plastic case, when not in use.",
]


def genesis():
    s = Back(108, 67)
    # The rear half is cut away at both sides, which leaves the front half's lip.
    s.set(s.box(0, 28, 7, 67) | s.box(101, 28, 108, 67), -4)
    trough(s, 13, 8.3, 94.8, 17.9, 4)
    s.add(s.box(38.7, 20.6, 68.9, 35.6, 0.3), -0.4)
    s.add(sega_logo(s, 53.9, 26.7, 23, 6.9), 0.4)
    s.add(s.words("MADE IN JAPAN", 53.9, 32.4, 1.6, 21.6), 0.35)
    s.add(s.box(13, 38.1, 95, 63.2, 1.6), -0.4)
    for lines, x, wide in ((PATENTS, 17, 29.2), (CARE, 49.1, 43)):
        k = wide / max(ImageFont.truetype(PLAIN, 100).getlength(t) for t in lines)
        for i, line in enumerate(lines):
            w = ImageFont.truetype(PLAIN, 100).getlength(line.strip()) * k
            pad = (len(line) - len(line.lstrip())) * 0.55
            low = 0.2 if any(c in line for c in "gpy,;") else 0
            s.add(s.words(line.strip(), x + pad + w / 2, 42.8 + i * 3.2 + low, 1.7, w, PLAIN), 0.35)
    for x in (17.9, 88.3):
        s.screw(x, 32.3, 3.2, 2.2, "bit")
    return s


def megadrive():
    s = Back(120, 72.4)
    s.add(s.box(9.3, 0, 110.7, 72.4), 1.4)
    trough(s, 15.2, 6.5, 104.5, 17.1, 4.4)
    s.add(sega_logo(s, 59.6, 21.3, 14.1, 4.1), 0.35)
    s.add(s.box(15.7, 26, 103.7, 52.8, 3.6), -0.35)
    s.label("megadrive", 16.2, 26.5, 103.2, 52.3, 3.2)
    return s


def game_gear():
    s = Back(66, 63.7)
    s.add(s.box(0, 1.4, 66, 1.9), -0.5)
    s.add(s.box(4, 1.9, 62.7, 50), 0.18)
    s.add(s.box(21, 10.7, 45.8, 15.3, 0.2), -0.45)
    s.add(s.words("MADE IN JAPAN", 33.4, 13, 1.95, 21), 0.35)
    s.add(s.disc(33.3, 32.6, 1.0), -0.4)
    s.add(s.disc(33.3, 32.6, 0.45), 0.4)
    s.screw(33.4, 44.2, 3.7, 2.1, "bit")
    return s


def famicom():
    s = Back(108, 69.4)
    s.add(s.box(0, 61.4, 108, 69.4), -0.4)
    s.add(s.box(3.2, 3.4, 104.3, 33.6, 1), -0.3)
    s.label("famicom", 4.2, 4, 103.6, 32.8, 0.8)
    return s


def sheet(size, paper):
    img = Image.new("RGBA", size, (*paper, 255))
    pen = ImageDraw.Draw(img)

    def line(text, x, y, tall, ink, font=GOTHIC, wide=None, bold=0):
        """Set `text` from `x`, squeezed or stretched to `wide`, about the line `y`."""
        f = ImageFont.truetype(font, 100)
        w = round(f.getlength(text))
        strip = Image.new("L", (w + 8, 130), 0)
        ImageDraw.Draw(strip).text((4, 65), text, font=f, fill=255, anchor="lm", stroke_width=bold)
        k = tall / 100
        strip = strip.resize((round(wide or w * k), round(130 * k)), Image.LANCZOS)
        img.paste(ink, (round(x), round(y - strip.height / 2)), strip)

    return img, pen, line


def nes_label():
    """The plain notice of a cart without a battery."""
    ink = (226, 224, 214)
    img, pen, line = sheet((1182, 456), (64, 64, 84))
    line("CAUTION", 420, 56, 66, ink, SANS, 316)
    pen.rectangle([350, 90, 794, 96], fill=ink)
    line("REV-A", 858, 54, 30, ink, SANS, 94)
    rows = [
        ("DO NOT STORE IN EXTREME TEMPERATURES.", 136, 1040, True),
        ("DO NOT IMMERSE IN WATER.", 204, 664, True),
        ("DO NOT CLEAN WITH BENZENE, THINNER,", 272, 956, True),
        ("ALCOHOL OR OTHER SUCH SOLVENTS.", 324, 884, False),
    ]
    for text, y, wide, dot in rows:
        line(text, 86, y, 48, ink, SANS, wide)
        if dot:
            pen.ellipse([50, y - 13, 76, y + 13], fill=ink)
    name = Image.open(HERE / "backs/oval.png").convert("L").crop((84, 74, 1030, 210))
    name = name.resize((300, 45), Image.LANCZOS)
    img.paste(ink, (450, 364), name)
    line("©", 366, 386, 44, ink, SANS)
    line("1985", 782, 388, 46, ink, SANS, 102)
    return img


def famicom_label():
    ink = (28, 28, 32)
    img, pen, line = sheet((1314, 390), (234, 233, 228))
    pen.rounded_rectangle([248, 24, 1032, 100], 38, outline=ink, width=5)
    line("カセットについてのお願い", 286, 62, 62, ink, wide=712, bold=2)
    rows = [
        ("精密機器ですので、極端な温度条件下での使用や保管および強い", 160, 1146, True),
        ("ショックをさけてください。また、絶対に分解しないでください。", 224, 1166, False),
        ("端子部に手を触れたり、水にぬらしたりして汚さないようにして", 286, 1144, True),
        ("ください。故障の原因となります。", 348, 616, False),
    ]
    for text, y, wide, dot in rows:
        line(text, 94, y, 42, ink, wide=wide, bold=1)
        if dot:
            pen.ellipse([62, y - 12, 86, y + 12], fill=ink)
    line("831018", 1144, 350, 38, ink, SANS, 90)
    return img


def megadrive_label():
    ink = (232, 232, 228)
    img, pen, line = sheet((1420, 422), (24, 24, 26))
    line("お願い", 84, 74, 74, ink, wide=264, bold=5)
    line("カートリッジを正しく使うために", 386, 82, 50, ink, wide=860, bold=2)
    rows = [
        ("精密機器ですので、取扱いには十分注意してください。", 158, 1214),
        ("極端に高い温度や低い温度には近づけないでください。", 214, 1214),
        ("強いショックを与えたり、分解しないでください。", 270, 1110),
        ("端子部に触れたり、水で濡らさないようにしてください。", 326, 1262),
    ]
    for text, y, wide in rows:
        line(text, 100, y, 46, ink, wide=wide, bold=2)
        pen.ellipse([56, y - 17, 92, y + 17], fill=ink)
    line("670-0062", 56, 384, 32, ink, PLAIN, 142)
    line("MADE IN JAPAN", 1070, 380, 32, ink, PLAIN, 286)
    return img


SET_HERE = {"nes": nes_label, "famicom": famicom_label, "megadrive": megadrive_label}


def art(name):
    if name in SET_HERE:
        return SET_HERE[name]()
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


def draw(folder, name, s, seed, saves=None):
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

    prints(folder, f"{name}_print", s, canvas, (x0, y0, kx, ky), seed)
    if saves:
        prints(folder, f"{name}_save_print", saves, canvas, (x0, y0, kx, ky), seed)


def prints(folder, file, s, canvas, at, seed):
    """What is on the plastic, on a clear ground."""
    x0, y0, kx, ky = at
    big = (canvas[0] * OVER, canvas[1] * OVER)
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
    over.resize(canvas, Image.BOX).save(f"{folder}/{file}.png", optimize=True)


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
            # An NES cart that saves has a yellow notice about its battery.
            draw(sys.argv[1], name, back(), seed, nes("nes_save") if name == "nes" else None)
