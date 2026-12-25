//! The back of a cart, with the stickers its game's achievements earned.

use slot_store::Cart;

use crate::cart::{back_of, cart_backing, gb_shell_of, overlay, spec_of, CartFace, CLEAR_ALPHA};
pub use crate::die_cut::StickerArt;
use crate::die_cut::{DieCut, CELLS};
use crate::shell::{shell_for, Finish};

/// Where a sticker sits on the back, from its middle, in the face's own pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    pub x: f32,
    pub y: f32,
    pub deg: f32,
}

pub struct CartBack {
    pub face: CartFace,
    pub spots: Vec<Spot>,
}

/// The side of a sticker with its border: three pixels of the screen to each of its own.
pub const STICKER: u32 = CELLS * 3;
/// The side of one held up to be looked at, and the room its shadow takes around it.
pub const HELD: u32 = CELLS * 6;
pub const HELD_PAD: u32 = 10;

/// The plastic left bare around the stickers.
const MARGIN: f32 = 8.0;
/// How far a sticker's middle strays from the middle of its place, and how far it leans.
const STRAY: f32 = 4.0;
const LEAN: f32 = 11.0;
/// The grey of flat plastic in the pictures of the backs.
const FACE: u8 = 128;

/// The back of this cart in its own colour. `seed` keeps a game's stickers where they were stuck.
pub fn cart_back(cart: &Cart, badges: &[Option<StickerArt>], seed: u32) -> CartBack {
    let s = spec_of(cart);
    let (back, print) = back_of(cart);
    let mask: Vec<u8> = mirrored(s.mask, s.w, 1);
    let shell = shell_for(cart);
    let clear = shell.finish != Finish::Solid;
    let board = clear.then(|| cart_backing(gb_shell_of(cart)));
    let board = board.filter(|b| (b.w, b.h) == (s.w, s.h));
    let board = board.map(|b| mirrored(&b.rgba, b.w, 4));
    let mut rgba = Vec::with_capacity(mask.len() * 4);
    for (i, cover) in mask.iter().enumerate() {
        let mut px = shell.colour.map(|c| overlay(back[i * 4], c));
        if clear {
            // Light goes through the plastic to the board, or to nothing much where there is none.
            let under = match &board {
                Some(b) if b[i * 4 + 3] > 0 => [b[i * 4], b[i * 4 + 1], b[i * 4 + 2]],
                _ => [0x30; 3],
            };
            px = std::array::from_fn(|c| mix(under[c], px[c], u32::from(CLEAR_ALPHA)));
        }
        // The labels and the screws are not the shell's plastic, and keep their own colour.
        let ink = &print[i * 4..][..4];
        let px: [u8; 3] = std::array::from_fn(|c| mix(px[c], ink[c], u32::from(ink[3])));
        rgba.extend_from_slice(&[px[0], px[1], px[2], *cover]);
    }
    let mut face = CartFace {
        rgba,
        w: s.w,
        h: s.h,
    };
    let busy = busy(back, print);
    let spots = spots(&mask, &busy, s.w, s.h, badges.len(), seed);
    for (badge, spot) in badges.iter().zip(&spots) {
        stick(
            &mut face,
            &DieCut::new(badge.as_ref(), 1),
            *spot,
            STICKER as f32,
        );
    }
    CartBack { face, spots }
}

/// One sticker on its own, larger, to look at.
pub fn held_sticker(badge: Option<&StickerArt>) -> CartFace {
    let side = HELD + 2 * HELD_PAD;
    let mut face = CartFace {
        rgba: vec![0; (side * side * 4) as usize],
        w: side,
        h: side,
    };
    let middle = side as f32 / 2.0;
    let spot = Spot {
        x: middle,
        y: middle,
        deg: 0.0,
    };
    stick(&mut face, &DieCut::new(badge, 2), spot, HELD as f32);
    face
}

fn mirrored(src: &[u8], w: u32, bytes: usize) -> Vec<u8> {
    src.chunks_exact(w as usize * bytes)
        .flat_map(|row| row.chunks_exact(bytes).rev().flatten().copied())
        .collect()
}

fn mix(under: u8, over: u8, a: u32) -> u8 {
    ((u32::from(over) * a + u32::from(under) * (255 - a) + 127) / 255) as u8
}

/// Where the cart itself is in its picture, by the lines through the middle of it: some carts are
/// smaller than the picture they share a size with.
fn body(mask: &[u8], w: u32, h: u32) -> [f32; 4] {
    let span = |len: u32, at: &dyn Fn(u32) -> u8| {
        let mut on = (0..len).filter(|i| at(*i) >= 128);
        let first = on.next().unwrap_or(0);
        let last = on.next_back().unwrap_or(len - 1);
        (first as f32, (last + 1 - first) as f32)
    };
    let (x, across) = span(w, &|x| mask[(h / 2 * w + x) as usize]);
    let (y, down) = span(h, &|y| mask[(y * w + w / 2) as usize]);
    [x, y, across, down]
}

/// Where there is something to read or to look at on the bare back: print, lettering and screws.
fn busy(back: &[u8], print: &[u8]) -> Vec<bool> {
    let marked = |(px, ink): (&[u8], &[u8])| ink[3] > 0 || px[0].abs_diff(FACE) > 26;
    back.chunks_exact(4)
        .zip(print.chunks_exact(4))
        .map(marked)
        .collect()
}

fn hash(mut v: u32) -> u32 {
    v ^= v >> 16;
    v = v.wrapping_mul(0x7feb_352d);
    v ^= v >> 15;
    v = v.wrapping_mul(0x846c_a68b);
    v ^ (v >> 16)
}

/// From -1 to 1.
fn chance(seed: u32, n: u32) -> f32 {
    (hash(seed ^ hash(n.wrapping_add(1))) % 2001) as f32 / 1000.0 - 1.0
}

/// Places for `count` stickers. They go on the bare plastic first and over the labels last, otherwise
/// in an order that looks like none, and once the back is full the next ones go over the joins.
fn spots(mask: &[u8], busy: &[bool], w: u32, h: u32, count: usize, seed: u32) -> Vec<Spot> {
    let room = MARGIN + STICKER as f32 / 2.0;
    let fits = |x: f32, y: f32| {
        // The corners of a sticker standing straight, a little in from the edge.
        let r = STICKER as f32 / 2.0 + 3.0;
        [(-r, -r), (r, -r), (-r, r), (r, r)].iter().all(|(dx, dy)| {
            let (x, y) = ((x + dx) as i32, (y + dy) as i32);
            (0..w as i32).contains(&x)
                && (0..h as i32).contains(&y)
                && mask[(y as u32 * w + x as u32) as usize] >= 128
        })
    };
    // How much of what is on the back a sticker here would hide, in a few steps.
    let covers = |x: f32, y: f32| {
        let r = STICKER as f32 / 2.0 - 4.0;
        let (x0, x1) = ((x - r).max(0.0) as u32, ((x + r) as u32).min(w));
        let (y0, y1) = ((y - r).max(0.0) as u32, ((y + r) as u32).min(h));
        let hidden = (y0..y1)
            .flat_map(|y| (x0..x1).map(move |x| (y * w + x) as usize))
            .filter(|i| busy[*i])
            .count() as u32;
        hidden * 6 / (4.0 * r * r) as u32
    };
    let body = body(mask, w, h);
    let across = |len: f32| {
        let free = len - 2.0 * room;
        let n = (free / (STICKER as f32 + 3.0)).floor().max(0.0);
        (n as i32 + 1, if n > 0.0 { free / n } else { 0.0 })
    };
    let ((cols, dx), (rows, dy)) = (across(body[2]), across(body[3]));
    let mut out: Vec<Spot> = Vec::with_capacity(count);
    let mut layer = 0u32;
    while out.len() < count {
        let over = layer % 2 == 1;
        let half = if over { 0.5 } else { 0.0 };
        let less = i32::from(over);
        let mut places: Vec<((u32, u32), Spot)> = (0..(rows - less).max(1))
            .flat_map(|row| (0..(cols - less).max(1)).map(move |col| (row, col)))
            .filter_map(|(row, col)| {
                let n = layer * 1000 + (row * cols + col) as u32;
                let x = body[0] + room + (col as f32 + half) * dx + chance(seed, n * 4) * STRAY;
                let y = body[1] + room + (row as f32 + half) * dy + chance(seed, n * 4 + 1) * STRAY;
                let spot = Spot {
                    x,
                    y,
                    deg: chance(seed, n * 4 + 2) * LEAN,
                };
                fits(x, y).then(|| ((covers(x, y), hash(seed ^ hash(n * 4 + 3))), spot))
            })
            .collect();
        if places.is_empty() {
            // Too small a cart for even one: the middle will do.
            places.push((
                (0, 0),
                Spot {
                    x: w as f32 / 2.0,
                    y: h as f32 / 2.0,
                    deg: 0.0,
                },
            ));
        }
        places.sort_by_key(|(order, _)| *order);
        let more = count - out.len();
        out.extend(places.into_iter().take(more).map(|(_, spot)| spot));
        layer += 1;
    }
    out
}

/// Sticks a sticker down, with the shadow a thin thing casts.
fn stick(face: &mut CartFace, cut: &DieCut, spot: Spot, side: f32) {
    /// Points looked at in each pixel, along each side.
    const FINE: i32 = 3;
    let half = side / 2.0;
    let reach = half * 1.45 + 6.0;
    let (sin, cos) = spot.deg.to_radians().sin_cos();
    let at = |x: f32, y: f32| {
        let (dx, dy) = (x - spot.x, y - spot.y);
        cut.at((dx * cos + dy * sin) / half, (dy * cos - dx * sin) / half)
    };
    let points = |x: u32, y: u32, wide: f32| {
        (0..FINE * FINE).map(move |n| {
            let off = |i: i32| ((i as f32 + 0.5) / FINE as f32 - 0.5) * wide + 0.5;
            (x as f32 + off(n % FINE), y as f32 + off(n / FINE))
        })
    };
    let all = (FINE * FINE) as f32;
    let drop = 1.0 + side * 0.02;
    let ys = (spot.y - reach).max(0.0) as u32..((spot.y + reach) as u32).min(face.h);
    for y in ys {
        for x in (spot.x - reach).max(0.0) as u32..((spot.x + reach) as u32).min(face.w) {
            let i = ((y * face.w + x) * 4) as usize;
            let (mut sum, mut on) = ([0u32; 3], 0u32);
            for (px, py) in points(x, y, 1.0) {
                if let Some(ink) = at(px, py) {
                    on += 1;
                    for c in 0..3 {
                        sum[c] += u32::from(ink[c]);
                    }
                }
            }
            if on < (FINE * FINE) as u32 {
                let under = points(x, y, 4.0).filter(|(px, py)| at(*px, *py - drop).is_some());
                let shade = under.count() as f32 / all;
                blend(&mut face.rgba[i..i + 4], [0; 3], shade * 0.5);
            }
            if on > 0 {
                let ink = sum.map(|c| (c / on) as u8);
                blend(&mut face.rgba[i..i + 4], ink, on as f32 / all);
            }
        }
    }
}

fn blend(px: &mut [u8], ink: [u8; 3], a: f32) {
    let under = f32::from(px[3]) / 255.0;
    let out = a + under * (1.0 - a);
    if a <= 0.0 || out <= 0.0 {
        return;
    }
    for c in 0..3 {
        let v = f32::from(ink[c]) * a + f32::from(px[c]) * under * (1.0 - a);
        px[c] = (v / out).round() as u8;
    }
    px[3] = (out * 255.0).round() as u8;
}

#[cfg(test)]
mod tests {
    use super::*;
    use slot_store::Platform;

    fn cart(platform: Platform, stem: &str) -> Cart {
        Cart {
            platform,
            stem: stem.into(),
            rom: "/none".into(),
            folder: None,
            label: None,
            title: String::new(),
            code: String::new(),
            shell: None,
            tags: Vec::new(),
            marks: Default::default(),
        }
    }

    fn print_showing(face: &CartFace, bare: &CartFace, print: &[u8]) -> usize {
        let same = |i: &usize| face.rgba[i * 4..][..4] == bare.rgba[i * 4..][..4];
        (0..print.len() / 4)
            .filter(|i| print[i * 4 + 3] > 0)
            .filter(same)
            .count()
    }

    #[test]
    fn the_first_stickers_leave_the_label_on_the_back_alone() {
        for stem in ["Orchard (USA)", "Orchard (Japan)"] {
            let cart = cart(Platform::Snes, stem);
            let (_, print) = back_of(&cart);
            let all = print.chunks_exact(4).filter(|px| px[3] > 0).count();
            assert!(all > 5000, "{stem} has its notice");
            let bare = cart_back(&cart, &[], 1).face;
            for seed in 0..12 {
                let face = cart_back(&cart, &vec![None; 4], seed).face;
                let shows = print_showing(&face, &bare, print);
                assert!(shows * 10 > all * 9, "{stem} {seed}: {shows} of {all}");
            }
        }
    }

    #[test]
    fn an_nes_cart_with_a_battery_has_the_yellow_notice() {
        let dir = tempfile::tempdir().unwrap();
        for (flags, saves) in [(0u8, false), (2, true)] {
            let mut nes = cart(Platform::Nes, "Knight (USA)");
            nes.rom = dir.path().join(format!("{flags}.nes"));
            std::fs::write(&nes.rom, [b'N', b'E', b'S', 0x1a, 1, 1, flags, 0]).unwrap();
            let face = cart_back(&nes, &[], 1).face;
            let yellow = |px: &&[u8]| px[0] > 200 && px[1] > 170 && px[2] < 140;
            let count = face.rgba.chunks_exact(4).filter(yellow).count();
            assert_eq!(count > 8000, saves, "{count}");
        }
    }
}
