"""Draws the circuit boards of the carts cart. adds, which show when a cart opens to change its core.

They are put together the way Slot's two are, and from their parts: the chips, the coin cell, the
gold and the solder pads are cut from gb_board_empty.png and board.png. Each has its own cartridge's
outline and row of contacts. The two sockets stay where board.rs seats the chips.

    python3 tools/added_carts/boards.py assets

writes <name>_board.png. Needs numpy and Pillow.
"""

import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

OVER = 4
PAK, WIDE = (312, 337), (360, 212)
GREEN = np.array([2.0, 78.0, 40.0])
DARK, EDGE = (0, 52, 28), (24, 110, 72)
RING, SILK = (120, 140, 62), (214, 226, 208)

# Each board: canvas, its outline from the top left clockwise, the contacts as (first x, last x, how
# many) runs, and where the contacts start and end. The numbers of contacts are the real ones for
# the side that shows.
BOARDS = {
    "nes": (
        PAK,
        [(26, 104), (286, 104), (286, 278), (278, 286), (278, 331), (34, 331), (34, 286), (26, 278)],
        [(38, 274, 36)],
        (298, 326),
    ),
    "famicom": (
        WIDE,
        [(36, 30), (324, 30), (324, 156), (312, 162), (312, 207), (48, 207), (48, 162), (36, 156)],
        [(52, 308, 30)],
        (174, 202),
    ),
    "snes": (
        WIDE,
        [(42, 26), (318, 26), (318, 152), (308, 162), (308, 207), (52, 207), (52, 162), (42, 152)],
        [(56, 85, 4), (98, 262, 23), (275, 304, 4)],
        (174, 202),
    ),
    "sfc": (
        WIDE,
        [(40, 22), (320, 22), (320, 152), (308, 162), (308, 207), (52, 207), (52, 162), (40, 152)],
        [(56, 85, 4), (98, 262, 23), (275, 304, 4)],
        (174, 202),
    ),
    "genesis": (
        WIDE,
        [(34, 28), (326, 28), (326, 150), (314, 160), (314, 207), (46, 207), (46, 160), (34, 150)],
        [(50, 310, 32)],
        (174, 202),
    ),
    "megadrive": (
        WIDE,
        [(40, 28), (320, 28), (320, 150), (310, 160), (310, 207), (50, 207), (50, 160), (40, 150)],
        [(54, 306, 32)],
        (174, 202),
    ),
    "gg": (
        PAK,
        [(24, 66), (288, 66), (288, 290), (280, 298), (280, 331), (32, 331), (32, 298), (24, 290)],
        [(36, 276, 45)],
        (298, 326),
    ),
}

# Round openings for the shell's posts, the first of them the big one.
HOLES = {
    "nes": [(156, 104, 13), (44, 120, 4), (268, 120, 4)],
    "famicom": [(180, 30, 12), (46, 44, 4), (314, 44, 4)],
    "snes": [(180, 26, 12), (54, 42, 4), (306, 42, 4)],
    "sfc": [(180, 22, 12), (52, 38, 4), (308, 38, 4)],
    "genesis": [(180, 28, 13), (46, 44, 4), (314, 44, 4)],
    "megadrive": [(180, 28, 13), (52, 44, 4), (308, 44, 4)],
    "gg": [(156, 66, 14), (40, 84, 4), (272, 84, 4)],
}

# The parts besides the sockets: the picture, and its top left corner.
PARTS = {
    "nes": [("small", 74, 112), ("cap", 124, 126), ("cap", 176, 126), ("square", 194, 107)],
    "famicom": [("rom", 55, 47), ("cap", 160, 60), ("small", 246, 38)],
    "snes": [("rom", 55, 47), ("cap", 150, 56), ("small", 204, 38), ("cap", 254, 56), ("cap", 280, 56)],
    "sfc": [("rom", 55, 47), ("cap", 150, 56), ("small", 204, 38), ("cap", 254, 56), ("cap", 280, 56)],
    "genesis": [("rom", 55, 47), ("cap", 156, 60), ("cap", 226, 60), ("cap", 246, 60)],
    "megadrive": [("rom", 55, 47), ("cap", 156, 60), ("cap", 226, 60), ("cap", 246, 60)],
    "gg": [("square", 68, 100), ("cap", 134, 120), ("cell", 172, 48)],
}

# Where the board says what it is, by the right end of the words.
WORDS = {"nes": (150, 274), "gg": (150, 280)}
LANDS = [(66, 164), (184, 164)]


def whole(mask, least):
    """The mask without the specks that belong to something beside the part."""
    todo, kept = {tuple(p) for p in np.argwhere(mask)}, np.zeros(mask.shape, bool)
    while todo:
        blob, edge = [], [todo.pop()]
        while edge:
            y, x = edge.pop()
            blob.append((y, x))
            near = {(y + dy, x + dx) for dy in (-1, 0, 1) for dx in (-1, 0, 1)} & todo
            todo -= near
            edge.extend(near)
        if len(blob) >= least:
            kept[tuple(np.array(blob).T)] = True
    return kept


def cut(art, box, least=1):
    """A part off one of Slot's boards, without the board."""
    part = np.asarray(art.crop(box)).astype(np.float32)
    r, g, b = part[..., 0], part[..., 1], part[..., 2]
    off = (part[..., 3] > 200) & ~((g > r + 14) & (g > b + 6))
    part[..., 3] = whole(off, least) * 255
    return Image.fromarray(part.astype(np.uint8))


def solid(part):
    """Fills the holes the cut left inside a part."""
    a = np.asarray(part).copy()
    alpha = Image.fromarray(a[..., 3])
    alpha = alpha.filter(ImageFilter.MaxFilter(5)).filter(ImageFilter.MinFilter(5))
    a[..., 3] = np.asarray(alpha)
    return Image.fromarray(a)


def trace(d, points, width=1.3, ink=DARK):
    points = [(x * OVER, y * OVER) for x, y in points]
    d.line(points, fill=ink, width=round(width * OVER), joint="curve")


def lead(d, x0, y0, x1, y1):
    """A track from a contact up to a chip, straight but for one slope."""
    slope = min(abs(x1 - x0), abs(y0 - y1) * 0.8)
    mid = (y0 + y1) / 2
    trace(d, [(x0, y0), (x0, mid + slope / 2), (x1, mid - slope / 2), (x1, y1)])


def board(folder, name, paint):
    (w, h), outline, runs, (top, foot) = BOARDS[name]
    pak = h > w
    rng = np.random.default_rng(sum(map(ord, name)))
    size = (w * OVER, h * OVER)
    grown = lambda p: [(x * OVER, y * OVER) for x, y in p]

    mask = Image.new("L", size, 0)
    d = ImageDraw.Draw(mask)
    d.polygon(grown(outline), fill=255)
    # The tabs that sit in the shell's grooves.
    x0, x1 = outline[0][0], outline[1][0]
    y0, y1 = outline[0][1], outline[2][1]
    for y in (y0 + (y1 - y0) * 0.22, y0 + (y1 - y0) * 0.66):
        d.rectangle([(x0 - 5) * OVER, y * OVER, (x1 + 5) * OVER, (y + 14) * OVER], fill=255)
    for x, y, r in HOLES[name]:
        d.ellipse([(x - r) * OVER, (y - r) * OVER, (x + r) * OVER, (y + r) * OVER], fill=0)

    art = Image.new("RGB", size, tuple(int(c) for c in GREEN))
    d = ImageDraw.Draw(art)
    contacts = [a + (b - a) * i / (n - 1) for a, b, n in runs for i in range(n)]
    pitch = (runs[0][1] - runs[0][0]) / (runs[0][2] - 1)
    if pak:
        ends = [74 + i * 109 / 17 for i in range(18)]
        ends = [70 + i * 3.6 for i in range(16)] + [188 + i * 3.6 for i in range(16)]
        rise = 262
    else:
        ends = [62 + i * 4.4 for i in range(16)]
        ends += [152 + i * 5.4 for i in range(11)] + [236 + i * 5.4 for i in range(11)]
        rise = 140
    picks = np.linspace(0, len(contacts) - 1, len(ends)).round().astype(int)
    if len(contacts) < len(ends):
        ends = [ends[i] for i in np.linspace(0, len(ends) - 1, len(contacts)).round().astype(int)]
        picks = range(len(contacts))
    via_y = top - 6
    for i, x in zip(picks, ends):
        lead(d, contacts[i], via_y, x, rise)
    if pak:
        for y in range(184, 250, 8):
            trace(d, [(124, y), (194, y)])
    else:
        for y in range(66, 132, 6):
            trace(d, [(134, y), (142 + (y % 4), y + 3), (152, y + 12)])
        for y in (104, 112, 120, 128):
            trace(d, [(210, y), (234, y)])
    # Tracks along the edges, and up to the parts at the top.
    for i in range(3):
        gap = 7 + 3.5 * i
        trace(d, [(x0 + gap, y1 - 8), (x0 + gap, y0 + 24), (x0 + gap + 9, y0 + 13 + gap)])
        trace(d, [(x1 - gap, y1 - 8), (x1 - gap, y0 + 24), (x1 - gap - 9, y0 + 13 + gap)])
    vias = [(x, via_y) for x in contacts] if pitch > 6.5 else [(x, via_y + (i % 2) * 5 - 5) for i, x in enumerate(contacts)]
    for side in (x0 + 16, x1 - 16):
        for _ in range(7):
            vias.append((side + rng.uniform(-6, 6), rng.uniform(y0 + 34, y1 - 14)))

    grain = rng.normal(0, 1, (h, w)) * 1.6
    mottle = rng.normal(0, 1, (h // 24 + 2, w // 24 + 2)).astype(np.float32)
    mottle = np.asarray(Image.fromarray(mottle).resize((w, h), Image.BICUBIC)) * 4.5
    body = np.asarray(mask.resize((w, h), Image.BOX)).astype(np.float32) / 255
    px = np.asarray(art.resize((w, h), Image.BOX)).astype(np.float32)
    px = px + (grain + mottle)[..., None] * np.array([0.3, 1.0, 0.8])
    # The cut edge of the board is paler.
    inside = np.asarray(mask.filter(ImageFilter.MinFilter(9)).resize((w, h), Image.BOX))[..., None] / 255.0
    px = px * inside + np.array(EDGE) * (1 - inside)

    face = Image.fromarray(np.dstack([np.clip(px, 0, 255), body * 255]).astype(np.uint8))
    for a, b, n in runs:
        for i in range(n):
            x = a + (b - a) * i / (n - 1)
            finger = paint["finger"][(i * 7) % len(paint["finger"])]
            wide = max(2, round((b - a) / (n - 1) * 0.84))
            left = round(x - wide / 2)
            face.paste(finger.resize((wide, foot - top), Image.BOX), (left, top))

    over = Image.new("RGBA", size, (*RING, 0))
    holes = Image.new("L", size, 255)
    d, dh = ImageDraw.Draw(over), ImageDraw.Draw(holes)
    r = min(2.6, pitch * 0.42)
    for x, y in vias:
        for draw, k, ink in ((d, r, (*RING, 255)), (dh, r * 0.55, 0)):
            draw.ellipse([(x - k) * OVER, (y - k) * OVER, (x + k) * OVER, (y + k) * OVER], fill=ink)
    face.alpha_composite(over.resize((w, h), Image.BOX))
    alpha = np.asarray(holes.resize((w, h), Image.BOX)).astype(np.float32) / 255
    a = np.asarray(face).copy()
    a[..., 3] = np.minimum(a[..., 3] * alpha, body * 255)
    face = Image.fromarray(a)

    parts = list(PARTS[name]) + ([("land", x, y) for x, y in LANDS] if pak else [])
    for part, x, y in parts:
        art = paint[part]
        if part in ("small", "square", "rom", "cell"):
            shadow = Image.new("RGBA", face.size, (0, 0, 0, 0))
            dark = Image.new("RGBA", art.size, (0, 20, 10, 150))
            shadow.paste(dark, (x, y + 2), art.getchannel("A"))
            shadow = shadow.filter(ImageFilter.GaussianBlur(1.6))
            shadow.putalpha(Image.fromarray(np.minimum(np.asarray(shadow)[..., 3], np.asarray(face)[..., 3])))
            face.alpha_composite(shadow)
        face.alpha_composite(art, (x, y))
    letter(face, *WORDS.get(name, (268, 157)))
    face.save(f"{folder}/{name}_board.png", optimize=True)


def relabel(path):
    """Letters Slot's own board again: the word on it is the last thing that says Slot."""
    face = Image.open(path).convert("RGBA")
    x0, y0, x1, y1 = 211, 139, 265, 157
    a = np.asarray(face).copy()
    spot = a[y0:y1, x0:x1].astype(int)
    ink = spot.max(2, initial=0, where=[True, True, True, False]) > 100
    ink &= spot[..., 0] > 60
    ink = np.asarray(Image.fromarray(ink).convert("L").filter(ImageFilter.MaxFilter(3))) > 0
    ground = np.median(spot[~ink][:, :3], 0)
    speck = np.random.default_rng(9).normal(0, 2, (*ink.shape, 1))
    a[y0:y1, x0:x1, :3][ink] = np.clip(ground + speck, 0, 255)[ink].astype(np.uint8)
    face = Image.fromarray(a)
    words = Image.new("L", (54 * OVER, 18 * OVER))
    font = ImageFont.truetype("crates/slot-ui/assets/label.ttf", 16 * OVER)
    ImageDraw.Draw(words).text((OVER, 13.5 * OVER), "cart.", font=font, fill=235, anchor="ls")
    face.paste(Image.new("RGBA", (54, 18), (*SILK, 255)), (x0, y0), words.resize((54, 18), Image.BOX))
    face.save(path, optimize=True)


def letter(face, right, foot):
    words = Image.new("L", (90 * OVER, 20 * OVER))
    d = ImageDraw.Draw(words)
    font = lambda px: ImageFont.truetype("crates/slot-ui/assets/label.ttf", px * OVER)
    d.text((90 * OVER, 14 * OVER), "cart.", font=font(13), fill=255, anchor="rs")
    d.text((50 * OVER, 14 * OVER), "2026", font=font(10), fill=200, anchor="rs")
    words = words.resize((90, 20), Image.BOX)
    face.paste(Image.new("RGBA", words.size, (*SILK, 255)), (right - 90, foot - 14), words)


def main(folder):
    pak = Image.open(f"{folder}/gb_board_empty.png").convert("RGBA")
    gba = Image.open(f"{folder}/board.png").convert("RGBA")
    paint = {
        "small": cut(pak, (113, 45, 150, 92), 100),
        "square": cut(pak, (66, 100, 124, 158), 100),
        "cell": solid(cut(pak, (165, 39, 281, 155), 1500)),
        "cap": cut(gba, (39, 51, 53, 75), 8),
        "rom": cut(gba, (55, 47, 138, 140)),
        "land": cut(pak, (65, 164, 133, 266)),
        "finger": [pak.crop((x, 286, x + 7, 314)) for x in range(44, 260, 9)],
    }
    for name in BOARDS:
        board(folder, name, paint)


if __name__ == "__main__":
    main(sys.argv[1])
