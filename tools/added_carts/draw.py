"""Draws the cart shells cart. adds to Slot, in the manner of Slot's own: 50% grey moulded plastic
with a flat grey label well, which the app tints with each game's colour.

Each is the front of the real cartridge at its real proportions. The NES, both Super NES shapes and
the Genesis are shaded from the measured models in heights/ (see height.py). The Famicom, Mega Drive
and Game Gear are built up here in the same way, as heights in millimetres.

Every shell keeps the canvas of one of Slot's carts, so the shelf, the slot, the gift box and the
studio place it as they place that one: NES and Game Gear use the Game Boy pak's 312x337, the others
the GBA cart's 360x212. A cart stands on the bottom of its canvas, in the middle.

    python3 tools/added_carts/draw.py assets

writes <name>_cart.png (the silhouette) and <name>_neutral.png (the shell), and prints the label wells
for crates/slot-ui/src/cart.rs. Needs numpy and Pillow.
"""

import pathlib
import sys

import numpy as np
from PIL import Image, ImageDraw

HERE = pathlib.Path(__file__).parent
OVER = 4
PX = 10
PAK, WIDE = (312, 337), (360, 212)

# Slot's own tones: the face, the label well, and the outer rim.
FACE, WELL = 128.0, 119


class Solid:
    """A height map built by hand. Units are the drawing's own, `mm` of them to the millimetre."""

    def __init__(self, w, h, mm):
        self.k = PX / mm
        self.size = (round(w * self.k), round(h * self.k))
        self.z = np.full(self.size[::-1], -np.inf)

    def mask(self, paint):
        img = Image.new("L", self.size, 0)
        paint(ImageDraw.Draw(img))
        return np.asarray(img) > 127

    def box(self, x0, y0, x1, y1, r=0, corners=(True, True, True, True)):
        at = [x0 * self.k, y0 * self.k, x1 * self.k - 1, y1 * self.k - 1]
        return self.mask(
            lambda d: d.rounded_rectangle(at, r * self.k, fill=255, corners=corners)
        )

    def lines(self, points, width):
        points = [(x * self.k, y * self.k) for x, y in points]
        r = width * self.k / 2

        def paint(d):
            d.line(points, fill=255, width=round(2 * r))
            for x, y in points:
                d.ellipse([x - r, y - r, x + r, y + r], fill=255)

        return self.mask(paint)

    def set(self, mask, z):
        self.z = np.where(mask, z, self.z)

    def add(self, mask, z):
        self.z = np.where(mask, self.z + z, self.z)

    def cut(self, mask):
        self.set(mask, -np.inf)

    def map(self):
        return np.where(np.isfinite(self.z), self.z, 0), np.isfinite(self.z)


def measured(name):
    raw = np.asarray(Image.open(HERE / "heights" / f"{name}.png")).astype(np.float64)
    return raw / 1000, raw > 0


TOP = (True, True, False, False)
FOOT = (False, False, True, True)


def famicom():
    s = Solid(548, 352, 548 / 108)
    s.set(s.box(37, 200, 511, 352, 3), 8.0)
    s.set(s.box(0, 0, 548, 305, 24, TOP), 8.6)
    # A raised rim round a sunk panel, which runs on down the narrower foot.
    s.set(s.box(21, 22, 527, 284, 8, TOP), 8.0)
    s.set(s.box(49, 280, 499, 352), 8.0)
    s.set(s.box(49, 284, 499, 286), 7.7)
    s.add(s.box(40, 40, 508, 265, 10), -0.4)
    return s.map()


def mega_drive():
    s = Solid(544, 328, 544 / 120)
    # The rounded shoulders that keep a Japanese cart out of an American console.
    s.set(s.box(5, 5, 539, 305, 36), 6.0)
    across = np.arange(s.size[0]) / s.k
    out = np.clip(np.maximum(42 - across, across - 502) / 37, 0, 1)
    s.z = np.where(np.isfinite(s.z), s.z - 3.0 * out[None, :] ** 2, s.z)
    for i in range(18):
        y = 70 + i * 9.4
        s.set(s.box(0, y, 33, y + 4.6) | s.box(511, y, 544, y + 4.6), 5.4)
    s.cut(s.box(0, 178, 33, 201))
    s.set(s.box(42, 0, 502, 328, 3), 7.4)
    s.set(s.box(73, -40, 471, 297, 24, FOOT), 8.5)
    s.add(s.box(78, -40, 466, 292, 20, FOOT), -0.6)
    return s.map()


def sega(s, x, y, h):
    """The four letters, each one stroke with the corners the logo has."""
    w, gap, t = h * 1.12, h * 0.42, h * 0.27
    c = h * 0.2
    bar = lambda *p: s.lines([(x + a * w, y + b * h) for a, b in p], t)
    k = c / w
    v = c / h
    out = bar((1, 0), (k, 0), (0, v), (0, 0.5 - v), (k, 0.5), (1 - k, 0.5), (1, 0.5 + v), (1, 1 - v), (1 - k, 1), (0, 1))
    x += w + gap
    out |= bar((1, 0), (k, 0), (0, v), (0, 1 - v), (k, 1), (1, 1)) | bar((0, 0.5), (1, 0.5))
    x += w + gap
    out |= bar((1, 0), (k, 0), (0, v), (0, 1 - v), (k, 1), (1, 1), (1, 0.5), (0.55, 0.5))
    x += w + gap
    out |= bar((0, 1), (0.5 - k / 2, 0), (0.5 + k / 2, 0), (1, 1)) | bar((0.45, 0.72), (0.62, 0.72))
    return out


def game_gear():
    s = Solid(544, 525, 544 / 66)
    s.set(s.box(0, 0, 544, 525, 22), 7.6)
    s.cut(s.box(0, 500, 544, 525) & ~s.box(0, 400, 544, 525, 9))
    s.set(s.box(0, 480, 544, 525, 9, FOOT), 7.6)
    # The thicker cap at the hand's end reaches down both sides and arches over the label.
    cap = s.box(0, 0, 544, 150, 22, TOP)
    cap |= s.box(0, 100, 37, 235, 17, FOOT) | s.box(507, 100, 544, 235, 17, FOOT)
    cap &= ~s.box(37, 101, 507, 420, 78, TOP)
    s.add(cap, 0.9)
    for y in (66, 85):
        s.add(s.box(141, y, 403, y + 9.5, 2), -0.7)
    for i in range(7):
        s.add(s.box(214 + i * 18.6, 5, 218.5 + i * 18.6, 10), -0.7)
    s.add(s.box(56, 114, 488, 428, 52, TOP) | s.box(56, 300, 488, 428, 10), -0.5)
    s.add(s.box(164, 441, 380, 497, 28), -0.5)
    s.add(sega(s, 204, 456, 26), 0.45)
    return s.map()


def grain(rng, w, h):
    """Slot's plastic: fine speckle, mostly in 2px cells."""
    cells = rng.normal(0, 1, (h // 2 + 1, w // 2 + 1)).repeat(2, 0).repeat(2, 1)[:h, :w]
    return cells * 3.6 + rng.normal(0, 1, (h, w)) * 1.8


def shifted(a, dx, dy):
    return np.roll(a, (dy, dx), (0, 1))


def blur(a, px):
    """A soft average, as three passes of a box."""
    r = max(1, round(px * OVER * 0.6))
    for axis in (0, 1, 0, 1, 0, 1):
        pad = [(0, 0), (0, 0)]
        pad[axis] = (r + 1, r)
        run = np.cumsum(np.pad(a.astype(np.float64), pad, mode="edge"), axis=axis)
        n = run.shape[axis]
        high, low = np.arange(2 * r + 1, n), np.arange(0, n - 2 * r - 1)
        a = (run.take(high, axis) - run.take(low, axis)) / (2 * r + 1)
    return a


def shade(z, body):
    """Light from above, and a little from the left: a step up catches it, a step down loses it."""
    out = np.zeros(z.shape)
    for dx, dy, lit, dark in ((0, 1, 78, 40), (1, 0, 26, 32), (-1, 0, 16, 24)):
        near = shifted(z, dx * OVER, dy * OVER)
        both = body & shifted(body, dx * OVER, dy * OVER)
        step = np.where(both, np.tanh((z - near) / 0.4), 0)
        out += np.where(step > 0, step * lit, step * dark)
    filled = np.where(body, z, z[body].mean())
    slope = np.gradient(blur(filled, 2.0), axis=1) * OVER
    out += np.clip(slope, -0.25, 0.25) * 70
    face = np.percentile(z[body], 92)
    out -= np.sqrt(np.clip(face - z, 0, 5)) * 8
    out -= np.clip(blur(filled, 5) - filled, 0, 2) * 9
    # The outer rim turns away on every side.
    edge = blur(np.pad(body * 1.0, 8 * OVER), 1.3)[8 * OVER : -8 * OVER, 8 * OVER : -8 * OVER]
    return out - np.clip(1 - edge, 0, 0.5) * 50


def small(a, canvas):
    w, h = canvas
    return a.reshape(h, OVER, w, OVER).mean((1, 3))


def stand(height, canvas, width):
    """The height map laid on its canvas, `width` pixels wide and standing on the bottom."""
    z, body = height
    w, h = canvas
    k = width / (z.shape[1] / PX)
    size = (width * OVER, round(z.shape[0] / PX * k * OVER))
    fit = lambda a: np.asarray(Image.fromarray(a).resize(size, Image.NEAREST))
    left, top = (w - width) // 2 * OVER, h * OVER - size[1]
    lay = lambda a, off: np.pad(
        a,
        ((max(top, 0), 0), (left, w * OVER - left - size[0])),
        constant_values=off,
    )[max(-top, 0) :]
    return lay(fit(z.astype(np.float32)), 0.0), lay(fit(body), False), k, left, top


def plastic(z, solid, canvas, face, seed):
    grey = small(shade(z, solid) * solid, canvas) / np.maximum(small(solid * 1.0, canvas), 1e-6)
    return grey + face + grain(np.random.default_rng(seed), *canvas)


def save(path, grey, solid, canvas):
    w, h = canvas
    out = np.zeros((h, w, 4), np.uint8)
    out[..., :3] = np.round(grey)[..., None]
    out[..., 3] = np.round(small(solid * 1.0, canvas) * 255)
    Image.fromarray(out).save(path, optimize=True)


def draw(folder, name, height, label, canvas, width, corners, seed):
    """`label` is the well in millimetres from the cart's top left, `width` the cart's in pixels."""
    z, solid, k, left, top = stand(height, canvas, width)
    grey = plastic(z, solid, canvas, FACE, seed)
    x0, y0 = (int(np.ceil((v * k * OVER + o) / OVER)) for v, o in zip(label[:2], (left, top)))
    x1, y1 = (int((v * k * OVER + o) / OVER) for v, o in zip(label[2:], (left, top)))
    y0 = max(y0, 0)
    well = Image.new("L", canvas, 0)
    r = [round(c * k) for c in corners]
    d = ImageDraw.Draw(well)
    d.rounded_rectangle([x0, y0, x1 - 1, y1 - 2 - r[1]], r[0], fill=255, corners=TOP)
    d.rounded_rectangle([x0, y0 + r[0] + 1, x1 - 1, y1 - 1], r[1], fill=255, corners=FOOT)
    well = np.asarray(well) > 127
    grey = np.where(well, WELL, np.clip(grey, 40, 205))
    save(f"{folder}/{name}_neutral.png", grey, solid, canvas)
    save(f"{folder}/{name}_cart.png", np.full(grey.shape, 255), solid, canvas)
    print(f"{name}: well {(x0, y0, x1 - x0, y1 - y0)} corners {tuple(r)}")
    back(folder, name, solid, canvas, seed)


def back(folder, name, solid, canvas, seed):
    """The back half of the shell from the inside: a floor, a rim round it that is open where the
    contacts come out, and the posts that hold the board."""
    w, h = canvas
    ys, xs = np.mgrid[0 : h * OVER, 0 : w * OVER] / OVER
    inner = blur(np.pad(solid * 1.0, 8 * OVER), 2.6)[8 * OVER : -8 * OVER, 8 * OVER : -8 * OVER]
    z = np.where(inner < 0.93, 4.0, 1.0)
    row = solid[round((h - 12) * OVER)]
    foot0, foot1 = np.flatnonzero(row)[[0, -1]] / OVER
    ledge = h - (24 if w > h else 40)
    mouth = (ys > ledge) & (xs > foot0 + 7) & (xs < foot1 - 7)
    z = np.where(mouth, 0.4, z)
    z = np.where((np.abs(ys - ledge) < 2) & (inner >= 0.93), 2.2, z)
    for x, y, r in POSTS[name]:
        off = np.hypot(xs - x, ys - y)
        z = np.where(off < r, 3.0, z)
        z = np.where(off < r * 0.45, 0.2, z)
    grey = plastic(np.where(solid, z, 0), solid, canvas, 104, seed + 20)
    save(f"{folder}/{name}_interior.png", np.clip(grey, 40, 175), solid, canvas)


# Where each cart's screws go through, in pixels of its canvas.
POSTS = {
    "nes": [(156, 92, 9), (38, 24, 6), (274, 24, 6)],
    "famicom": [(180, 22, 7)],
    "snes": [(33, 196, 6), (327, 196, 6), (180, 24, 6)],
    "sfc": [(41, 194, 6), (319, 194, 6), (180, 22, 6)],
    "genesis": [(180, 24, 7)],
    "megadrive": [(180, 24, 7)],
    "gg": [(156, 76, 9)],
}


def main(folder):
    fc, md, gg = 108 / 548, 120 / 544, 66 / 544
    by = lambda k, *v: [n * k for n in v]
    draw(folder, "nes", measured("nes"), (48.2, 0.8, 103.3, 90.8), PAK, 301, (0, 1.6), 1)
    draw(folder, "famicom", famicom(), by(fc, 40, 40, 508, 265), WIDE, 327, by(fc, 10, 10), 2)
    draw(folder, "snes", measured("snes"), (26.4, 2.4, 109.1, 39.4), WIDE, 330, (0, 0), 3)
    draw(folder, "sfc", measured("sfc"), (10.9, 4.0, 117.1, 40.6), WIDE, 310, (3.4, 3.4), 4)
    draw(folder, "genesis", measured("genesis"), (17, 2, 91, 62), WIDE, 342, (0, 1.8), 5)
    draw(folder, "megadrive", mega_drive(), by(md, 78, 2, 466, 292), WIDE, 351, by(md, 0, 20), 6)
    draw(folder, "gg", game_gear(), by(gg, 56, 114, 488, 428), PAK, 312, by(gg, 52, 10), 7)


if __name__ == "__main__":
    main(sys.argv[1])
