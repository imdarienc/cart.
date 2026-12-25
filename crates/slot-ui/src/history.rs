//! What a cart has been through, drawn on its finished front: wear, the masking tape and tally of a
//! taped bootleg, and the gold sticker of a beaten game. All of it is worked out from the game's own
//! name, so a cart keeps its scratches, and more play only adds to them.

use std::f32::consts::{PI, TAU};

use slot_store::WEAR_MAX;

use crate::cart::CartFace;
use crate::hand::{fnv, hand_font};

/// A label's box on a front, as x, y, width and height.
pub type LabelBox = (u32, u32, u32, u32);

const PAPER: [f32; 3] = [232.0, 226.0, 211.0];
const GLUE: [f32; 3] = [150.0, 146.0, 136.0];
const TAPE: [f32; 3] = [226.0, 209.0, 164.0];
const TAPE_INK: [f32; 3] = [38.0, 36.0, 44.0];
const TALLY_INK: [f32; 3] = [168.0, 32.0, 30.0];

fn hash(x: i32, y: i32, seed: u64) -> f32 {
    let mut h = seed
        ^ (x as u32 as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ (y as u32 as u64).wrapping_mul(0xc2b2_ae3d_27d4_eb4f);
    h ^= h >> 31;
    h = h.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    h ^= h >> 29;
    (h & 0xffff) as f32 / 65535.0
}

/// Smooth noise from 0 to 1 with lumps about `size` across.
fn lumps(x: f32, y: f32, size: f32, seed: u64) -> f32 {
    let (x, y) = (x / size, y / size);
    let (ix, iy) = (x.floor(), y.floor());
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    let (fx, fy) = (ease(x - ix), ease(y - iy));
    let at = |dx: i32, dy: i32| hash(ix as i32 + dx, iy as i32 + dy, seed);
    let top = at(0, 0) + (at(1, 0) - at(0, 0)) * fx;
    let low = at(0, 1) + (at(1, 1) - at(0, 1)) * fx;
    top + (low - top) * fy
}

fn ramp(from: f32, to: f32, v: f32) -> f32 {
    ((v - from) / (to - from)).clamp(0.0, 1.0)
}

/// Lays a colour over one pixel, on glass as well as on solid plastic.
fn lay(px: &mut [u8], colour: [f32; 3], a: f32) {
    let a = a.clamp(0.0, 1.0);
    if a <= 0.0 {
        return;
    }
    let under = f32::from(px[3]) / 255.0;
    let all = a + under * (1.0 - a);
    for c in 0..3 {
        let mixed = (colour[c] * a + f32::from(px[c]) * under * (1.0 - a)) / all;
        px[c] = mixed.round().clamp(0.0, 255.0) as u8;
    }
    px[3] = (all * 255.0).round() as u8;
}

fn shade(px: &mut [u8], by: f32) {
    for c in &mut px[..3] {
        *c = (f32::from(*c) * by).round().clamp(0.0, 255.0) as u8;
    }
}

/// Fades and scuffs a front. `paper` is whether there is a printed label in the box, and `mask` is
/// the cart's outline.
pub fn wear(face: &mut CartFace, mask: &[u8], label: LabelBox, paper: bool, level: u8, key: &str) {
    let level = level.min(WEAR_MAX);
    if level == 0 {
        return;
    }
    let t = f32::from(level) / f32::from(WEAR_MAX);
    let seed = fnv(key) ^ 0x5eed;
    let (w, h) = (face.w as i32, face.h as i32);
    let (lx, ly, lw, lh) = (
        label.0 as f32,
        label.1 as f32,
        label.2 as f32,
        label.3 as f32,
    );
    let covered = |x: i32, y: i32| {
        (0..w).contains(&x) && (0..h).contains(&y) && mask[(y * w + x) as usize] >= 128
    };
    // The corner that has begun to peel, and how much of it is gone.
    let corner = (hash(1, 7, seed) < 0.5, hash(2, 7, seed) < 0.5);
    let torn = if level >= 4 {
        10.0 + 22.0 * (t - 0.6) / 0.4
    } else {
        0.0
    };
    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) * 4) as usize;
            if face.rgba[i + 3] == 0 {
                continue;
            }
            let px = &mut face.rgba[i..i + 4];
            let (fx, fy) = (x as f32, y as f32);
            let edge = (fx - lx)
                .min(fy - ly)
                .min(lx + lw - 1.0 - fx)
                .min(ly + lh - 1.0 - fy);
            let grain = lumps(fx * 0.8 + fy * 0.6, fy * 0.8 - fx * 0.6, 2.4, seed ^ 1);
            if paper && edge >= 0.0 {
                let grey =
                    f32::from(px[0]) * 0.3 + f32::from(px[1]) * 0.59 + f32::from(px[2]) * 0.11;
                for c in 0..3 {
                    let v = f32::from(px[c]);
                    let v = v + (grey - v) * 0.5 * t;
                    let v = v + (PAPER[c] - v) * 0.2 * t;
                    px[c] = v.round() as u8;
                }
                let cx = if corner.0 {
                    fx - lx
                } else {
                    lx + lw - 1.0 - fx
                };
                let cy = if corner.1 {
                    fy - ly
                } else {
                    ly + lh - 1.0 - fy
                };
                let bite = cx + cy + 9.0 * (lumps(fx, fy, 7.0, seed ^ 2) - 0.5);
                let frayed = 1.0 + 4.5 * t * lumps(fx, fy, 9.0, seed ^ 3) + 1.5 * (grain - 0.5);
                if bite < torn {
                    lay(px, GLUE.map(|c| c + 16.0 * (grain - 0.5)), 0.92);
                } else if bite < torn + 3.0 {
                    lay(px, PAPER, 0.95);
                } else {
                    lay(px, PAPER, 0.9 * t.sqrt() * ramp(frayed, frayed - 1.5, edge));
                    let rubbed = lumps(fx, fy, 26.0, seed ^ 4) * 0.7 + grain * 0.3;
                    lay(
                        px,
                        PAPER,
                        0.7 * ramp(0.82 - 0.21 * t, 0.98 - 0.16 * t, rubbed),
                    );
                }
            } else {
                let grime = lumps(fx, fy, 46.0, seed ^ 5) * 0.45
                    + lumps(fx + 0.6 * fy, fy - 0.6 * fx, 17.0, seed ^ 8) * 0.3
                    + lumps(fx, fy, 6.0, seed ^ 9) * 0.25;
                shade(px, 1.0 - 0.24 * t * ramp(0.42, 0.8, grime));
                let near = [1, 2, 4].into_iter().find(|d| {
                    !(covered(x - d, y)
                        && covered(x + d, y)
                        && covered(x, y - d)
                        && covered(x, y + d))
                });
                if let Some(d) = near {
                    let rub = lumps(fx, fy, 14.0, seed ^ 6) * 0.7 + grain * 0.3;
                    let rub = ramp(0.75 - 0.35 * t, 0.95 - 0.25 * t, rub) / d as f32;
                    let light = [px[0], px[1], px[2]].map(|c| f32::from(c) * 0.45 + 140.0);
                    lay(px, light, 0.75 * rub);
                }
            }
        }
    }
    for n in 0..u32::from(level) * 3 {
        let r = |k: i32| hash(n as i32, k, seed ^ 0x5c7a);
        let from = (r(0) * w as f32, r(1) * h as f32);
        let turn = (r(2) - 0.5) * 1.6 + if r(3) < 0.25 { PI / 2.0 } else { 0.0 };
        let long = 14.0 + r(4) * 60.0;
        scratch(face, mask, from, turn, long, 0.2 + 0.35 * r(5));
    }
}

fn scratch(face: &mut CartFace, mask: &[u8], from: (f32, f32), turn: f32, long: f32, a: f32) {
    let (sin, cos) = turn.sin_cos();
    let steps = (long * 2.0) as i32;
    for s in 0..steps {
        let p = s as f32 / steps as f32;
        let bow = (p * PI).sin();
        let x = from.0 + cos * long * p - sin * bow * long * 0.05;
        let y = from.1 + sin * long * p + cos * bow * long * 0.05;
        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            let (ix, iy) = (x.floor() as i32 + dx, y.floor() as i32 + dy);
            if ix < 0 || iy < 0 || ix >= face.w as i32 || iy >= face.h as i32 {
                continue;
            }
            let i = (iy as u32 * face.w + ix as u32) as usize;
            if mask[i] < 128 {
                continue;
            }
            let cover = (1.0 - (x - ix as f32).abs()) * (1.0 - (y - iy as f32).abs());
            lay(
                &mut face.rgba[i * 4..i * 4 + 4],
                [228.0, 226.0, 220.0],
                cover.max(0.0) * a * bow * 0.6,
            );
        }
    }
}

/// A strip of masking tape and what is written on it, turned about its middle.
struct Strip<'a> {
    mid: (f32, f32),
    w: f32,
    h: f32,
    turn: f32,
    text: &'a str,
    ink: [f32; 3],
    seed: u64,
}

fn strip(face: &mut CartFace, s: &Strip) {
    let (tw, th) = (s.w.round() as u32, s.h.round() as u32);
    let ink = hand_font()
        .map(|f| {
            f.write(s.text, &[], s.text, tw, th, TAPE.map(|c| c as u8))
                .ink
        })
        .unwrap_or_else(|| vec![0; (tw * th) as usize]);
    let written = |u: f32, v: f32| {
        let at = |x: i32, y: i32| {
            let inside = (0..tw as i32).contains(&x) && (0..th as i32).contains(&y);
            if inside {
                f32::from(ink[(y as u32 * tw + x as u32) as usize]) / 255.0
            } else {
                0.0
            }
        };
        let (x, y) = (u.floor(), v.floor());
        let (fx, fy) = (u - x, v - y);
        let (x, y) = (x as i32, y as i32);
        (at(x, y) * (1.0 - fx) + at(x + 1, y) * fx) * (1.0 - fy)
            + (at(x, y + 1) * (1.0 - fx) + at(x + 1, y + 1) * fx) * fy
    };
    let (sin, cos) = s.turn.sin_cos();
    let reach = (s.w / 2.0).hypot(s.h / 2.0) + 6.0;
    let span = |mid: f32, size: u32| {
        let from = (mid - reach).floor().max(0.0) as u32;
        from..((mid + reach).ceil().max(0.0) as u32).min(size)
    };
    // How far inside the tape a place is, with its two short ends torn.
    let inside = |u: f32, v: f32| {
        let torn = |end: u64| 5.0 * lumps(v, 0.0, 3.2, s.seed ^ end);
        (u - torn(11)).min(s.w - u - torn(12)).min(v).min(s.h - v)
    };
    let local = |x: f32, y: f32| {
        let (dx, dy) = (x - s.mid.0, y - s.mid.1);
        (
            dx * cos + dy * sin + s.w / 2.0,
            dy * cos - dx * sin + s.h / 2.0,
        )
    };
    for y in span(s.mid.1, face.h) {
        for x in span(s.mid.0, face.w) {
            let i = ((y * face.w + x) * 4) as usize;
            let px = &mut face.rgba[i..i + 4];
            if px[3] == 0 {
                continue;
            }
            let (u, v) = local(x as f32 - 1.5, y as f32 - 2.5);
            lay(px, [0.0; 3], 0.32 * ramp(-2.5, 2.5, inside(u, v)));
            let (u, v) = local(x as f32, y as f32);
            let cover = ramp(-0.5, 0.5, inside(u, v));
            if cover <= 0.0 {
                continue;
            }
            // Crêpe paper: fine ridges across the strip, and lumps where it did not lie flat.
            let ridge = lumps(u, v * 0.22, 1.7, s.seed ^ 13) - 0.5;
            let bump = lumps(u, v, 16.0, s.seed ^ 14) - 0.5;
            let light = 1.0 + 0.13 * ridge + 0.09 * bump;
            lay(px, TAPE.map(|c| (c * light).min(255.0)), 0.95 * cover);
            lay(px, s.ink, 0.92 * cover * written(u, v));
        }
    }
}

/// The hack's name on masking tape across the label, and its deaths on a scrap under it.
pub fn tape(face: &mut CartFace, label: LabelBox, name: &str, deaths: Option<u32>, key: &str) {
    let seed = fnv(key) ^ 0x7a9e;
    let (lx, ly, lw, lh) = (
        label.0 as f32,
        label.1 as f32,
        label.2 as f32,
        label.3 as f32,
    );
    let lean = |n: i32| (hash(n, 3, seed) - 0.5) * 0.07;
    strip(
        face,
        &Strip {
            mid: (lx + lw / 2.0, ly + lh * 0.58),
            w: lw + 34.0,
            h: lh * 0.66,
            turn: lean(0),
            text: name,
            ink: TAPE_INK,
            seed,
        },
    );
    if let Some(deaths) = deaths.filter(|d| *d > 0) {
        let text = match deaths {
            1 => "1 death".to_string(),
            n => format!("{n} deaths"),
        };
        strip(
            face,
            &Strip {
                mid: (lx + lw * 0.33, ly + lh + (face.h as f32 - ly - lh) * 0.36),
                w: 34.0 + 12.0 * text.len() as f32,
                h: 38.0,
                turn: lean(1) - 0.05,
                text: &text,
                ink: TALLY_INK,
                seed: seed ^ 0x99,
            },
        );
    }
}

pub const STICKER_R: f32 = 27.0;

/// The middle of the gold sticker: over the lower right corner of the label, whole on the cart, or
/// under the label where a taped cart has the end of its name there.
pub fn sticker_at(label: LabelBox, taped: bool) -> (f32, f32) {
    let inset = STICKER_R * 0.8;
    let under = if taped { inset + STICKER_R * 1.6 } else { 0.0 };
    (
        (label.0 + label.2) as f32 - inset,
        (label.1 + label.3) as f32 - inset + under,
    )
}

/// The gold sticker by itself, a square just big enough for it and its shadow.
pub fn gold_sticker(key: &str) -> CartFace {
    const SMOOTH: i32 = 3;
    let size = (STICKER_R * 2.0) as u32 + 10;
    let mid = size as f32 / 2.0;
    let tilt = (hash(4, 4, fnv(key)) - 0.5) * 0.6;
    let mut rgba = vec![0u8; (size * size * 4) as usize];
    for (i, px) in rgba.chunks_exact_mut(4).enumerate() {
        let (x, y) = ((i as u32 % size) as f32, (i as u32 / size) as f32);
        let drop = (x + 0.5 - mid - 1.0).hypot(y + 0.5 - mid - 2.0);
        lay(
            px,
            [0.0; 3],
            0.4 * ramp(STICKER_R + 1.5, STICKER_R - 2.0, drop),
        );
        let (mut sum, mut hits) = ([0.0f32; 3], 0.0f32);
        for n in 0..SMOOTH * SMOOTH {
            let part = |k: i32| (k as f32 + 0.5) / SMOOTH as f32;
            let (dx, dy) = (x + part(n % SMOOTH) - mid, y + part(n / SMOOTH) - mid);
            if let Some(c) = foil(dx, dy, tilt) {
                hits += 1.0;
                (0..3).for_each(|k| sum[k] += c[k]);
            }
        }
        if hits > 0.0 {
            lay(px, sum.map(|c| c / hits), hits / (SMOOTH * SMOOTH) as f32);
        }
    }
    CartFace {
        rgba,
        w: size,
        h: size,
    }
}

/// The colour of the foil at a place, from the sticker's middle: a scalloped seal with a rim round
/// a raised star.
fn foil(dx: f32, dy: f32, tilt: f32) -> Option<[f32; 3]> {
    const DARK: [f32; 3] = [150.0, 96.0, 14.0];
    const GOLD: [f32; 3] = [238.0, 182.0, 48.0];
    const SHINE: [f32; 3] = [255.0, 243.0, 176.0];
    let r = dx.hypot(dy) / STICKER_R;
    let turn = dy.atan2(dx);
    let scallops = 0.945 + 0.055 * ((turn + tilt) * 18.0).cos();
    if r > scallops {
        return None;
    }
    // Which way the light runs round the foil.
    let sheen = 0.5 + 0.5 * ((turn + 0.8) * 2.0).cos();
    let mut light = 0.42 + 0.3 * sheen;
    if (0.74..0.82).contains(&r) {
        light -= 0.24;
    } else if r > 0.82 {
        light += 0.1 * ((turn + tilt) * 18.0).cos();
    }
    let star = star_edge(dx / STICKER_R, dy / STICKER_R, tilt * 0.5);
    if star > 0.0 {
        // Lit from the upper left, each arm folded along its middle.
        let arm = ((turn - tilt * 0.5 + PI / 2.0).rem_euclid(TAU / 5.0)) / (TAU / 5.0);
        light = if arm < 0.5 { 0.95 } else { 0.7 };
    } else if star > -0.045 {
        light -= 0.26;
    }
    let mix = |a: [f32; 3], b: [f32; 3], t: f32| [0, 1, 2].map(|c| a[c] + (b[c] - a[c]) * t);
    Some(match light {
        l if l < 0.5 => mix(DARK, GOLD, (l * 2.0).max(0.0)),
        l => mix(GOLD, SHINE, ((l - 0.5) * 2.0).min(1.0)),
    })
}

/// How far inside a five pointed star a place is, in parts of the sticker's radius.
fn star_edge(x: f32, y: f32, tilt: f32) -> f32 {
    const OUT: f32 = 0.6;
    const IN: f32 = 0.27;
    let turn = (y.atan2(x) - tilt + PI / 2.0).rem_euclid(TAU / 5.0);
    let turn = turn.min(TAU / 5.0 - turn);
    let r = x.hypot(y);
    let (px, py) = (r * turn.cos(), r * turn.sin());
    let (bx, by) = (IN * (PI / 5.0).cos(), IN * (PI / 5.0).sin());
    let (ex, ey) = (bx - OUT, by);
    (ey * (px - OUT) - ex * py) / -ex.hypot(ey)
}

/// Sticks the gold sticker on a front.
pub fn stick(face: &mut CartFace, label: LabelBox, taped: bool, key: &str) {
    let sticker = gold_sticker(key);
    let (mx, my) = sticker_at(label, taped);
    let (left, top) = (
        (mx - sticker.w as f32 / 2.0).round() as i32,
        (my - sticker.h as f32 / 2.0).round() as i32,
    );
    for (i, src) in sticker.rgba.chunks_exact(4).enumerate() {
        let x = left + (i as u32 % sticker.w) as i32;
        let y = top + (i as u32 / sticker.w) as i32;
        if (0..face.w as i32).contains(&x) && (0..face.h as i32).contains(&y) {
            let at = ((y as u32 * face.w + x as u32) * 4) as usize;
            let colour = [src[0], src[1], src[2]].map(f32::from);
            lay(
                &mut face.rgba[at..at + 4],
                colour,
                f32::from(src[3]) / 255.0,
            );
        }
    }
}
