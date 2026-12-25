//! The back of a cart, with the stickers its game's achievements earned.

use slot_store::Cart;

use crate::cart::{cart_backing, gb_shell_of, overlay, spec_of, CartFace, CLEAR_ALPHA, NEUTRAL};
use crate::shell::{shell_for, Finish};

/// An achievement's picture, or None to stand a star in for one that is not on the card.
pub type StickerArt = (Vec<u8>, u32, u32);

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

/// The side of a sticker with its white border.
pub const STICKER: u32 = 46;
/// The side of one held up to be looked at, and the room its shadow takes around it.
pub const HELD: u32 = 104;
pub const HELD_PAD: u32 = 10;

const BORDER: f32 = 0.07;
const CORNER: f32 = 0.12;
const BEVEL: u32 = 7;
/// The screw that holds the two halves together: how far down it is, and its size.
const SCREW_Y: f32 = 30.0;
const SCREW_R: f32 = 7.5;
/// The plastic left bare around the stickers.
const MARGIN: f32 = 13.0;
/// How far a sticker's middle strays from the middle of its place, and how far it leans.
const STRAY: f32 = 4.0;
const LEAN: f32 = 11.0;

/// The back of this cart in its own colour. `seed` keeps a game's stickers where they were stuck.
pub fn cart_back(cart: &Cart, badges: &[Option<StickerArt>], seed: u32) -> CartBack {
    let s = spec_of(cart);
    let mask: Vec<u8> = mirrored(s.mask, s.w, 1);
    let shell = shell_for(cart);
    let clear = shell.finish != Finish::Solid;
    let board = clear.then(|| cart_backing(gb_shell_of(cart)));
    let board = board.filter(|b| (b.w, b.h) == (s.w, s.h));
    let board = board.map(|b| mirrored(&b.rgba, b.w, 4));
    let relief = relief(&mask, s.w, s.h);
    let mut rgba = Vec::with_capacity(mask.len() * 4);
    for (i, cover) in mask.iter().enumerate() {
        let mut px = shell.colour.map(|c| overlay(relief[i], c));
        if clear {
            // Light goes through the plastic to the board, or to nothing much where there is none.
            let under = match &board {
                Some(b) if b[i * 4 + 3] > 0 => [b[i * 4], b[i * 4 + 1], b[i * 4 + 2]],
                _ => [0x30; 3],
            };
            px = std::array::from_fn(|c| mix(under[c], px[c], u32::from(CLEAR_ALPHA)));
        }
        rgba.extend_from_slice(&[px[0], px[1], px[2], *cover]);
    }
    let mut face = CartFace {
        rgba,
        w: s.w,
        h: s.h,
    };
    let spots = spots(&mask, s.w, s.h, badges.len(), seed);
    for (badge, spot) in badges.iter().zip(&spots) {
        stick(&mut face, badge.as_ref(), *spot, STICKER as f32);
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
    stick(&mut face, badge, spot, HELD as f32);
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

/// How far each pixel is from the outside, no further than `most`.
fn depth(mask: &[u8], w: u32, h: u32, most: u32) -> Vec<f32> {
    let (w, h) = (w as i32, h as i32);
    let far = most as f32;
    let mut d: Vec<f32> = mask
        .iter()
        .map(|m| if *m < 128 { 0.0 } else { far })
        .collect();
    let at = |d: &[f32], x: i32, y: i32| match (0..w).contains(&x) && (0..h).contains(&y) {
        true => d[(y * w + x) as usize],
        false => 0.0,
    };
    let near = [(-1, 0, 1.0), (0, -1, 1.0), (-1, -1, 1.414), (1, -1, 1.414)];
    for back in [false, true] {
        for n in 0..w * h {
            let i = if back { w * h - 1 - n } else { n };
            let (x, y) = (i % w, i / w);
            let sign = if back { -1 } else { 1 };
            for (dx, dy, step) in near {
                let d2 = at(&d, x + dx * sign, y + dy * sign) + step;
                d[i as usize] = d[i as usize].min(d2);
            }
        }
    }
    d
}

/// The bare moulding in grey, lit from the top left as the fronts are: a rounded edge, a shallow
/// panel for the stickers and a screw at the top.
fn relief(mask: &[u8], w: u32, h: u32) -> Vec<u8> {
    let top = body(mask, w, h)[1];
    let deep = depth(mask, w, h, 40);
    let (wi, hi) = (w as i32, h as i32);
    let at = |x: i32, y: i32| deep[(y.clamp(0, hi - 1) * wi + x.clamp(0, wi - 1)) as usize];
    let panel = MARGIN - 4.0;
    let mut out = Vec::with_capacity(mask.len());
    for y in 0..hi {
        for x in 0..wi {
            let d = at(x, y);
            let slope = |far: i32| {
                let (dx, dy) = (
                    at(x + far, y) - at(x - far, y),
                    at(x, y + far) - at(x, y - far),
                );
                (dx * 0.5 + dy * 0.85) / (2 * far) as f32
            };
            // Up to the light at the top and left of the edge, away from it at the foot and right.
            let edge = (1.0 - d / BEVEL as f32).max(0.0);
            let groove = (1.0 - (d - panel).abs() / 1.6).max(0.0);
            let lift = slope(2) * (52.0 * edge) - slope(1) * 30.0 * groove - 8.0 * groove;
            // A little lighter at the top, as flat plastic is under a lamp.
            let screw = screw(
                x as f32 + 0.5 - w as f32 / 2.0,
                y as f32 + 0.5 - top - SCREW_Y,
            );
            let fall = 7.0 * (0.5 - y as f32 / h as f32);
            out.push((f32::from(NEUTRAL) + lift + fall + screw).clamp(0.0, 255.0) as u8);
        }
    }
    out
}

/// How much lighter or darker than the plastic the sunken screw is, from its own middle.
fn screw(x: f32, y: f32) -> f32 {
    let r = (x * x + y * y).sqrt();
    let wall = (1.0 - (r - SCREW_R).abs() / 1.5).max(0.0);
    let toward = if r > 0.0 {
        (x * 0.5 + y * 0.85) / r
    } else {
        0.0
    };
    let head = (SCREW_R - 1.5 - r).clamp(0.0, 1.0);
    // Three short arms, as only a console maker's own screwdriver fits.
    let arm = (0..3).any(|n| {
        let (sin, cos) = (n as f32 * std::f32::consts::TAU / 3.0).sin_cos();
        let (along, across) = (x * sin - y * cos, x * cos + y * sin);
        (0.0..SCREW_R - 3.0).contains(&along) && across.abs() < 1.1
    });
    wall * (40.0 * toward - 14.0) + head * if arm { -70.0 } else { -22.0 }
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

/// Places for `count` stickers. They fill the back in an order that looks like none, and once it
/// is full the next ones go over the joins.
fn spots(mask: &[u8], w: u32, h: u32, count: usize, seed: u32) -> Vec<Spot> {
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
        let mut places: Vec<(u32, Spot)> = (0..(rows - less).max(1))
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
                fits(x, y).then_some((hash(seed ^ hash(n * 4 + 3)), spot))
            })
            .collect();
        if places.is_empty() {
            // Too small a cart for even one: the middle will do.
            places.push((
                0,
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

/// Whether a point of a sticker, from -1 to 1 each way, is on it: how far inside its rounded edge,
/// as a part of its half side. Negative is outside.
fn inside(u: f32, v: f32) -> f32 {
    let r = CORNER * 2.0;
    let (qx, qy) = (u.abs() - (1.0 - r), v.abs() - (1.0 - r));
    let out = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    r - out - qx.max(qy).min(0.0)
}

/// Prints a badge with a white border and sticks it down, with the shadow a thin thing casts.
fn stick(face: &mut CartFace, badge: Option<&StickerArt>, spot: Spot, side: f32) {
    let half = side / 2.0;
    let reach = half * 1.45 + 6.0;
    let (sin, cos) = spot.deg.to_radians().sin_cos();
    let local = |x: f32, y: f32| {
        let (dx, dy) = (x - spot.x, y - spot.y);
        ((dx * cos + dy * sin) / half, (dy * cos - dx * sin) / half)
    };
    let drop = side * 0.035;
    let soft = 2.5 / half + 0.04;
    let ys = (spot.y - reach).max(0.0) as u32..((spot.y + reach) as u32).min(face.h);
    for y in ys {
        for x in (spot.x - reach).max(0.0) as u32..((spot.x + reach) as u32).min(face.w) {
            let i = ((y * face.w + x) * 4) as usize;
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let (u, v) = local(px, py);
            let cover = (inside(u, v) * half + 0.5).clamp(0.0, 1.0);
            if cover < 1.0 {
                let (su, sv) = local(px, py - drop);
                let shade = ((inside(su, sv) + soft) / (2.0 * soft)).clamp(0.0, 1.0);
                blend(&mut face.rgba[i..i + 4], [0; 3], shade * 0.42);
            }
            if cover <= 0.0 {
                continue;
            }
            let mut sum = [0.0f32; 3];
            for (ox, oy) in [(-0.25, -0.25), (0.25, -0.25), (-0.25, 0.25), (0.25, 0.25)] {
                let (u, v) = local(px + ox, py + oy);
                let ink = printed(badge, u, v);
                for c in 0..3 {
                    sum[c] += ink[c] / 4.0;
                }
            }
            blend(&mut face.rgba[i..i + 4], sum.map(|c| c as u8), cover);
        }
    }
}

const PAPER: [f32; 3] = [250.0, 249.0, 246.0];

/// The colour of a sticker at a point of it.
fn printed(badge: Option<&StickerArt>, u: f32, v: f32) -> [f32; 3] {
    let frame = 1.0 - 2.0 * BORDER;
    if u.abs() > frame || v.abs() > frame {
        return PAPER;
    }
    let (u, v) = ((u / frame + 1.0) / 2.0, (v / frame + 1.0) / 2.0);
    let Some((rgba, w, h)) = badge else {
        return star(u, v);
    };
    let (fx, fy) = (u * *w as f32 - 0.5, v * *h as f32 - 0.5);
    let at = |x: f32, y: f32| {
        let x = x.clamp(0.0, *w as f32 - 1.0) as u32;
        let y = y.clamp(0.0, *h as f32 - 1.0) as u32;
        let i = ((y * w + x) * 4) as usize;
        let a = f32::from(rgba[i + 3]) / 255.0;
        let ink = |c: usize| f32::from(rgba[i + c]) * a + PAPER[c] * (1.0 - a);
        [ink(0), ink(1), ink(2)]
    };
    let (x0, y0) = (fx.floor(), fy.floor());
    let (tx, ty) = (fx - x0, fy - y0);
    let (a, b) = (at(x0, y0), at(x0 + 1.0, y0));
    let (c, d) = (at(x0, y0 + 1.0), at(x0 + 1.0, y0 + 1.0));
    std::array::from_fn(|k| {
        (a[k] * (1.0 - tx) + b[k] * tx) * (1.0 - ty) + (c[k] * (1.0 - tx) + d[k] * tx) * ty
    })
}

/// A white star on blue, for a badge whose picture has not been fetched yet.
fn star(u: f32, v: f32) -> [f32; 3] {
    let (x, y) = (u - 0.5, v - 0.52);
    let turn = std::f32::consts::TAU / 5.0;
    let angle = (x.atan2(-y) + turn / 2.0).rem_euclid(turn) - turn / 2.0;
    let r = (x * x + y * y).sqrt();
    // Along each arm, from its point out at 0.36 to the notch beside it at 0.15.
    let (px, py) = (r * angle.abs().sin(), r * angle.abs().cos());
    let (nx, ny) = (0.15 * (turn / 2.0).sin(), 0.15 * (turn / 2.0).cos());
    let side = (nx * (py - 0.36)) - (ny - 0.36) * px;
    match side < 0.0 {
        true => [255.0, 255.0, 255.0],
        false => [62.0, 104.0, 176.0],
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
