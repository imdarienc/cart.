//! An achievement's badge as a worn sticker, like the ones on the wooden desk: big square pixels, a
//! black line round the picture, a border cut to its shape, and years of being carried about.

/// An achievement's picture, or None to stand a star in for one that is not on the card.
pub type StickerArt = (Vec<u8>, u32, u32);

type Ink = [u8; 3];

/// Pixels across the picture, and across the whole sticker with its line and border.
const ART: usize = 16;
pub const CELLS: u32 = ART as u32 + 4;

const LINE: Ink = [20, 18, 20];
const PAPER: Ink = [206, 201, 186];
const TORN: Ink = [176, 170, 156];
const UNDER: [Ink; 3] = [[188, 184, 170], [160, 156, 143], [122, 118, 108]];
/// How unlike two colours are before they count as two, as a distance in RGB.
const LIKE: i32 = 58;

/// A sticker in its own pixels. `None` is where there is no sticker.
pub struct DieCut {
    side: usize,
    ink: Vec<Option<Ink>>,
}

impl DieCut {
    /// `fine` is how many pixels stand where one would: 1 on a cart, 2 held up to be looked at.
    pub fn new(badge: Option<&StickerArt>, fine: usize) -> DieCut {
        let mut out = DieCut::whole(badge, fine);
        // What has happened to it is settled at one size, so it is the same sticker at the other.
        let Some((rgba, ..)) = badge else { return out };
        let seed = fingerprint(rgba);
        match seed >> 8 & 3 {
            0 => {
                let small = (fine > 1).then(|| DieCut::whole(badge, 1));
                if let Some(curl) = small.as_ref().unwrap_or(&out).loosest(seed) {
                    out.peel(curl, fine as i32);
                }
            }
            1 => out.tear(fine, seed),
            _ => {}
        }
        out
    }

    /// The sticker as it came off its sheet, but for the scuffs.
    fn whole(badge: Option<&StickerArt>, fine: usize) -> DieCut {
        let seed = badge.map_or(7, |(rgba, ..)| fingerprint(rgba));
        let art = ART * fine;
        let mut cells = match badge {
            Some(badge) => cut(picture(badge, art), art, seed),
            None => star(art),
        };
        scuff(&mut cells, art, fine, seed);
        let side = CELLS as usize * fine;
        let mut out = DieCut {
            side,
            ink: vec![None; side * side],
        };
        for y in 0..art {
            for x in 0..art {
                out.ink[(y + 2 * fine) * side + x + 2 * fine] = cells[y * art + x];
            }
        }
        for _ in 0..fine {
            out.grow(LINE, false);
        }
        for _ in 0..fine {
            out.grow(PAPER, true);
        }
        out
    }

    /// The colour at a point of the sticker, from -1 to 1 each way.
    pub fn at(&self, u: f32, v: f32) -> Option<Ink> {
        let cell = |t: f32| ((t + 1.0) / 2.0 * self.side as f32).floor() as i32;
        self.cell(cell(u), cell(v))
    }

    fn cell(&self, x: i32, y: i32) -> Option<Ink> {
        let side = self.side as i32;
        let on = (0..side).contains(&x) && (0..side).contains(&y);
        on.then(|| self.ink[(y * side + x) as usize]).flatten()
    }

    /// One more pixel all round, through the corners too when `round` is asked for.
    fn grow(&mut self, ink: Ink, round: bool) {
        let side = self.side as i32;
        let next = (0..side * side).map(|i| {
            let (x, y) = (i % side, i / side);
            self.cell(x, y).or_else(|| {
                let near = |(dx, dy): (i32, i32)| {
                    (round || dx == 0 || dy == 0) && self.cell(x + dx, y + dy).is_some()
                };
                AROUND.into_iter().any(near).then_some(ink)
            })
        });
        self.ink = next.collect();
    }

    /// Where a place counted in from a corner is.
    fn place(&self, curl: Curl, dx: i32, dy: i32) -> (i32, i32) {
        let last = self.side as i32 - 1;
        let x = if curl.right { last - dx } else { dx };
        let y = if curl.foot { last - dy } else { dy };
        (x, y)
    }

    /// Whether the corner, turned over its fold, lies on this place.
    fn lands(&self, curl: Curl, fold: i32, dx: i32, dy: i32) -> bool {
        let (fx, fy) = (fold - dy, fold - dx);
        let (x, y) = self.place(curl, fx, fy);
        fx >= 0 && fy >= 0 && self.cell(x, y).is_some()
    }

    /// The corner that can curl with the least of the picture lost, if there is one that leaves
    /// enough to tell what it was.
    fn loosest(&self, seed: u32) -> Option<Curl> {
        let side = self.side as i32;
        let all = self.ink.iter().flatten().count();
        (0..4u32)
            .filter_map(|n| {
                let n = n ^ (seed >> 10 & 3);
                let mut curl = Curl {
                    right: n & 1 == 1,
                    foot: n & 2 == 2,
                    fold: 0,
                };
                // A round one has nothing in the corner of its square.
                let first = (0..2 * side).find(|d| {
                    (0..=*d).any(|dx| {
                        let (x, y) = self.place(curl, dx, d - dx);
                        self.cell(x, y).is_some()
                    })
                })?;
                curl.fold = first + 5;
                let lost = (0..side * side)
                    .filter(|i| {
                        let (dx, dy) = (i % side, i / side);
                        let (x, y) = self.place(curl, dx, dy);
                        let gone = dx + dy < curl.fold || self.lands(curl, curl.fold, dx, dy);
                        gone && self.cell(x, y).is_some()
                    })
                    .count();
                (lost * 4 < all).then_some((lost, curl))
            })
            .min_by_key(|(lost, _)| *lost)
            .map(|(_, curl)| curl)
    }

    /// A corner that has let go and curled over, so its grey underside shows.
    fn peel(&mut self, curl: Curl, fine: i32) {
        let side = self.side as i32;
        let fold = curl.fold * fine;
        let mut ink = self.ink.clone();
        for dy in 0..side {
            for dx in 0..side {
                let (x, y) = self.place(curl, dx, dy);
                let past = dx + dy - fold;
                let i = (y * side + x) as usize;
                if past < 0 {
                    ink[i] = None;
                } else if self.lands(curl, fold, dx, dy) {
                    ink[i] = Some(UNDER[[1, 0, 0, 1, 2][(past / fine).clamp(0, 4) as usize]]);
                } else if (1..=fine).any(|n| self.lands(curl, fold, dx - n, dy - n)) {
                    // The shadow the curl throws on the rest.
                    ink[i] = ink[i].map(|ink| mix(ink, [0; 3], 45));
                }
            }
        }
        self.ink = ink;
    }

    /// The foot torn away in steps, with the paper's own fibre along the tear.
    fn tear(&mut self, fine: usize, seed: u32) {
        let side = self.side;
        let foot = (0..side * side)
            .rfind(|i| self.ink[*i].is_some())
            .map_or(side, |i| i / side + 1);
        let left = seed >> 10 & 1 == 1;
        for x in 0..side {
            let along = (if left { side - 1 - x } else { x }) / fine;
            let ragged = (hash(seed ^ (x / fine) as u32) % 3) as usize;
            let lost = (along / 4 + ragged) * fine;
            let edge = foot.saturating_sub(lost);
            for y in edge..side {
                self.ink[y * side + x] = None;
            }
            if lost > fine {
                for y in edge.saturating_sub(fine)..edge {
                    let i = y * side + x;
                    self.ink[i] = self.ink[i].map(|_| TORN);
                }
            }
        }
    }
}

/// A corner that has come up, and how far in from it the fold is, in the pixels of a small one.
#[derive(Debug, Clone, Copy)]
struct Curl {
    right: bool,
    foot: bool,
    fold: i32,
}

const AROUND: [(i32, i32); 8] = [
    (-1, 0),
    (1, 0),
    (0, -1),
    (0, 1),
    (-1, -1),
    (1, -1),
    (-1, 1),
    (1, 1),
];

fn hash(mut v: u32) -> u32 {
    v ^= v >> 16;
    v = v.wrapping_mul(0x7feb_352d);
    v ^= v >> 15;
    v = v.wrapping_mul(0x846c_a68b);
    v ^ (v >> 16)
}

/// The same picture always wears the same way.
fn fingerprint(rgba: &[u8]) -> u32 {
    hash(rgba.iter().fold(0x811c_9dc5, |h, b| {
        (h ^ u32::from(*b)).wrapping_mul(0x0100_0193)
    }))
}

fn apart(a: Ink, b: Ink) -> i32 {
    let sum: i32 = (0..3)
        .map(|c| (i32::from(a[c]) - i32::from(b[c])).pow(2))
        .sum();
    sum.isqrt()
}

fn mix(a: Ink, b: Ink, part: u32) -> Ink {
    std::array::from_fn(|c| ((u32::from(a[c]) * (100 - part) + u32::from(b[c]) * part) / 100) as u8)
}

/// The badge in `art` pixels a side, each the colour most of its patch has, so that lines stay lines
/// and nothing blurs, and with the few colours an old console would have had.
fn picture((rgba, w, h): &StickerArt, art: usize) -> Vec<Option<Ink>> {
    let (w, h) = (*w as usize, *h as usize);
    let mut cells = Vec::with_capacity(art * art);
    for cy in 0..art {
        for cx in 0..art {
            let span = |c: usize, len: usize| {
                let from = (c * len / art).min(len - 1);
                from..((c + 1) * len / art).clamp(from + 1, len)
            };
            // Up to a handful of colours, each with how many pixels were like it.
            let mut kinds: Vec<([u32; 3], u32, Ink)> = Vec::new();
            let (mut clear, mut all) = (0, 0);
            for y in span(cy, h) {
                for x in span(cx, w) {
                    let px = &rgba[(y * w + x) * 4..][..4];
                    all += 1;
                    if px[3] < 128 {
                        clear += 1;
                        continue;
                    }
                    let ink = [px[0], px[1], px[2]];
                    let kind = match kinds.iter().position(|k| apart(k.2, ink) < LIKE) {
                        Some(at) => &mut kinds[at],
                        None => {
                            kinds.push(([0; 3], 0, ink));
                            kinds.last_mut().expect("just pushed")
                        }
                    };
                    for (sum, c) in kind.0.iter_mut().zip(ink) {
                        *sum += u32::from(c);
                    }
                    kind.1 += 1;
                }
            }
            let most = kinds.iter().max_by_key(|k| k.1);
            cells.push(match most {
                Some((sum, n, _)) if clear * 2 <= all => Some(sum.map(|c| (c / n) as u8)),
                _ => None,
            });
        }
    }
    // The commonest colours are kept, and the rest go to the nearest of them.
    let mut kept: Vec<(Ink, u32)> = Vec::new();
    for ink in cells.iter().flatten() {
        match kept.iter_mut().find(|(k, _)| apart(*k, *ink) < 30) {
            Some(k) => k.1 += 1,
            None => kept.push((*ink, 1)),
        }
    }
    kept.sort_by_key(|k| std::cmp::Reverse(k.1));
    kept.truncate(if art > ART { 24 } else { 14 });
    for ink in cells.iter_mut().flatten() {
        let near = kept.iter().min_by_key(|(k, _)| apart(*k, *ink));
        *ink = lively(near.map_or(*ink, |k| k.0));
    }
    cells
}

/// Printed ink is stronger than a small picture's shading.
fn lively(ink: Ink) -> Ink {
    let grey = ink.iter().map(|c| i32::from(*c)).sum::<i32>() / 3;
    ink.map(|c| {
        let v = grey + (i32::from(c) - grey) * 6 / 5;
        ((v - 128) * 11 / 10 + 124).clamp(0, 255) as u8
    })
}

/// Cuts round what is in the picture. A picture with a plain ground loses the ground, and one that is
/// full to its edges is cut to a badge's shape.
fn cut(mut cells: Vec<Option<Ink>>, art: usize, seed: u32) -> Vec<Option<Ink>> {
    let total = art * art;
    let filled = |cells: &[Option<Ink>]| cells.iter().flatten().count();
    let rim: Vec<usize> = (0..total)
        .filter(|i| {
            let (x, y) = (i % art, i / art);
            x == 0 || y == 0 || x == art - 1 || y == art - 1
        })
        .collect();
    let ground = rim
        .iter()
        .filter_map(|i| cells[*i])
        .map(|ink| {
            let like = |i: &&usize| cells[**i].is_some_and(|other| apart(ink, other) < LIKE);
            (rim.iter().filter(like).count(), ink)
        })
        .max_by_key(|(n, _)| *n);
    if let Some((_, ground)) = ground.filter(|(n, _)| n * 3 > rim.len() * 2) {
        let mut bare = cells.clone();
        let mut next = rim.clone();
        while let Some(i) = next.pop() {
            if bare[i].is_none_or(|ink| apart(ink, ground) >= LIKE) {
                continue;
            }
            bare[i] = None;
            let (x, y) = (i % art, i / art);
            if x > 0 {
                next.push(i - 1);
            }
            if y > 0 {
                next.push(i - art);
            }
            if x + 1 < art {
                next.push(i + 1);
            }
            if y + 1 < art {
                next.push(i + art);
            }
        }
        let left = filled(&bare);
        if (total / 7..total * 9 / 10).contains(&left) {
            return bare;
        }
    }
    if filled(&cells) < total * 9 / 10 {
        return cells;
    }
    let half = art as f32 / 2.0;
    for (i, ink) in cells.iter_mut().enumerate() {
        let x = ((i % art) as f32 + 0.5 - half).abs() / half;
        let down = ((i / art) as f32 + 0.5 - half) / half;
        let y = down.abs();
        let inside = match seed >> 4 & 3 {
            // A round one, one with its corners taken off, a shield, and a square just softened.
            0 => x * x + y * y < 1.02,
            1 => x + y < 1.55,
            2 => x < 1.0 - ((down - 0.1).max(0.0)).powi(2) * 0.95 && x + (-down).max(0.0) < 1.84,
            _ => x + y < 1.82,
        };
        if !inside {
            *ink = None;
        }
    }
    cells
}

/// Years in a pocket: a scratch or two down to the paper, ink rubbed off in specks, and all of it a
/// little faded.
fn scuff(cells: &mut [Option<Ink>], art: usize, fine: usize, seed: u32) {
    let n = (art / fine) as i32;
    let scratch = |k: u32| {
        let r = hash(seed ^ (91 + k));
        let from = (r % n as u32) as i32;
        let slant = 1 + (r >> 8 & 1) as i32;
        let start = (r >> 12) as i32 % (n / 2);
        move |x: i32, y: i32| (y - start) * slant + from == x && (0..n / 2).contains(&(y - start))
    };
    let scratches = [scratch(0), scratch(1)];
    for (i, ink) in cells.iter_mut().enumerate() {
        let Some(ink) = ink else { continue };
        let (x, y) = (i % art, i / art);
        let (cx, cy) = ((x / fine) as i32, (y / fine) as i32);
        let speck = hash(seed ^ hash(i as u32 + 1)) % 100;
        *ink = mix(*ink, [118, 104, 84], 9);
        let fibre = (x + y) % fine == 0;
        if speck < 4 {
            *ink = mix(*ink, PAPER, 45);
        } else if speck < 12 {
            *ink = mix(*ink, LINE, 16);
        }
        if fibre && scratches.iter().any(|on| on(cx, cy)) {
            *ink = mix(*ink, PAPER, 38);
        }
    }
}

/// A gold star, for a badge whose picture has not been fetched yet.
fn star(art: usize) -> Vec<Option<Ink>> {
    const ROWS: [&str; ART] = [
        ".......oo.......",
        ".......oo.......",
        "......owgo......",
        "......owgo......",
        ".....owwggo.....",
        "ooooowwggggooooo",
        "owwwwwggggggggdo",
        ".owwwgggggggggo.",
        "..owggggggggdo..",
        "...owggggggdo...",
        "...owggggggdo...",
        "..owggggggggdo..",
        "..owgggdggggdo..",
        ".owgggo..odggdo.",
        ".owgdo....oddgo.",
        ".ooo........ooo.",
    ];
    let fine = art / ART;
    (0..art * art)
        .map(|i| {
            let row = ROWS[i / art / fine].as_bytes();
            match row[i % art / fine] {
                b'w' => Some([255, 236, 150]),
                b'g' => Some([240, 184, 48]),
                b'd' => Some([204, 134, 32]),
                b'o' => Some([168, 100, 24]),
                _ => None,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn art(paint: impl Fn(u32, u32) -> [u8; 4]) -> StickerArt {
        let px = (0..64 * 64).flat_map(|i| paint(i % 64, i / 64));
        (px.collect(), 64, 64)
    }

    #[test]
    fn a_plain_ground_is_cut_away() {
        let badge = art(
            |x, y| match (20..44).contains(&x) && (16..48).contains(&y) {
                true => [220, 30, 30, 255],
                false => [20, 60, 200, 255],
            },
        );
        let cells = cut(picture(&badge, ART), ART, 1);
        assert_eq!(cells[0], None);
        assert_eq!(cells.iter().flatten().count(), 6 * 8);
    }

    #[test]
    fn a_full_picture_is_cut_to_a_shape_and_keeps_its_middle() {
        let badge = art(|x, y| [(x * 4) as u8, (y * 4) as u8, ((x ^ y) * 4) as u8, 255]);
        for seed in [0, 16, 32, 48] {
            let cells = cut(picture(&badge, ART), ART, seed);
            assert_eq!(cells[0], None, "the corner goes");
            assert!(cells[ART * 8 + 8].is_some());
            assert!(cells.iter().flatten().count() > 180, "{seed}");
        }
    }

    #[test]
    fn every_sticker_has_a_border_and_fits_its_square() {
        for (n, fine) in [(None, 1), (None, 2)] {
            let cut = DieCut::new(n, fine);
            assert_eq!(cut.side, CELLS as usize * fine);
            assert!(cut.ink.iter().flatten().any(|ink| *ink == PAPER));
            assert!(cut.ink.iter().flatten().any(|ink| *ink == LINE));
        }
    }

    #[test]
    fn a_blank_or_clear_picture_is_still_a_sticker() {
        for a in [0, 255] {
            let badge = art(|_, _| [90, 90, 90, a]);
            let cut = DieCut::new(Some(&badge), 1);
            assert_eq!(cut.ink.iter().flatten().count() > 100, a == 255);
        }
    }
}
