//! The Sonic & Knuckles cart with its lid open and another cart in its top.

use slot_gfx::{Canvas, Draw, TexId};
use slot_store::Cart;

use crate::board::{Placed, TURN_PAD};
use crate::cart::{cart_face_with, cart_interior, CartFace, CART_H, CART_W};
use crate::slot_chrome::{colour_rect, ease};

/// How large the two carts are while they are put together, so that both fit over the slot.
pub const STACK_SCALE: f32 = 0.86;
const STACK_FOOT: f32 = 408.0;

/// The cart on top stands a little further back than the one it is in.
const TOP_SCALE: f32 = 0.95;
/// How much of the lower cart's height the upper one goes into it.
const SUNK: f32 = 0.17;

const HOVER_UP: f32 = 56.0;
const HOVER_TURN: f32 = -2.5 * std::f32::consts::PI / 180.0;

pub const FLAP_W: u32 = 316;
pub const FLAP_H: u32 = 48;
/// Where the lid's hinge is, down from the top edge of the cart.
const HINGE: f32 = 4.0;

/// Where Sonic & Knuckles stands with its lid open, and on the way there from the shelf.
pub fn base_at(canvas: Canvas, shelf: Placed, open: f32) -> Placed {
    let (w, h) = (CART_W as f32 * STACK_SCALE, CART_H as f32 * STACK_SCALE);
    let foot = STACK_FOOT + canvas.inset_y();
    let t = open.clamp(0.0, 1.0);
    let mix = |a: f32, b: f32| a + (b - a) * t;
    Placed {
        x: mix(shelf.x, canvas.centred(w)),
        y: mix(shelf.y, foot - h),
        w: mix(shelf.w, w),
        h: mix(shelf.h, h),
    }
}

/// Where the cart in the top of `base` is once it is all the way in.
pub fn top_on(base: Placed) -> Placed {
    let (w, h) = (base.w * TOP_SCALE, base.h * TOP_SCALE);
    Placed {
        x: base.x + (base.w - w) / 2.0,
        y: base.y + base.h * SUNK - h,
        w,
        h,
    }
}

/// The lower cart of a pair whose upper one is at a height and a size.
pub fn base_under(top_y: f32, w: f32, h: f32, centre: f32) -> Placed {
    Placed {
        x: centre - w / 2.0,
        y: top_y + h * (TOP_SCALE - SUNK),
        w,
        h,
    }
}

#[derive(Copy, Clone)]
pub struct Skin<'a> {
    pub cart: &'a Cart,
    pub face: Option<TexId>,
}

/// An upper cart: `aside` is in screens to the right, `lift` from in the lower cart at 0 to over it
/// at 1, and `away` from there to off the top of the screen.
#[derive(Copy, Clone, PartialEq, Debug, Default)]
pub struct TopPose {
    pub aside: f32,
    pub lift: f32,
    pub away: f32,
    pub shake: f32,
}

/// The lid, standing `up` between 0 and 1 behind the cart it belongs to.
pub fn draw_flap(base: Placed, flap: Option<TexId>, up: f32, alpha: f32, out: &mut Vec<Draw>) {
    let k = base.w / CART_W as f32;
    let h = FLAP_H as f32 * k * (up * std::f32::consts::FRAC_PI_2).sin();
    let (Some(tex), true) = (flap, h >= 1.0) else {
        return;
    };
    let w = FLAP_W as f32 * k;
    out.push(Draw::Tex {
        x: base.x + (base.w - w) / 2.0,
        y: base.y + HINGE * k - h,
        w,
        h,
        tex,
        alpha,
    });
}

pub fn draw_top(
    canvas: Canvas,
    base: Placed,
    top: Skin,
    pose: TopPose,
    alpha: f32,
    out: &mut Vec<Draw>,
) {
    let seat = top_on(base);
    let up = HOVER_UP * pose.lift;
    let gone = (seat.y - up + seat.h + 12.0) * pose.away;
    let (x, y) = (
        seat.x + pose.aside * canvas.w + pose.shake,
        seat.y - up - gone,
    );
    if x >= canvas.w || x + seat.w <= 0.0 || y + seat.h <= 0.0 {
        return;
    }
    let Some(tex) = top.face else {
        out.push(colour_rect(top.cart, [x, y, seat.w, seat.h], alpha));
        return;
    };
    let pad = TURN_PAD as f32 * seat.w / CART_W as f32;
    out.push(Draw::Turned {
        x: x - pad,
        y: y - pad,
        w: seat.w + 2.0 * pad,
        h: seat.h + 2.0 * pad,
        tex,
        alpha,
        turn: HOVER_TURN * ease(pose.lift.clamp(0.0, 1.0)),
    });
}

pub fn draw_base(
    base: Placed,
    skin: Skin,
    behind: [Option<TexId>; 2],
    alpha: f32,
    out: &mut Vec<Draw>,
) {
    let Placed { x, y, w, h } = base;
    if skin.face.is_none() {
        out.push(colour_rect(skin.cart, [x, y, w, h], alpha));
        return;
    }
    for tex in behind.into_iter().chain([skin.face]).flatten() {
        out.push(Draw::Tex {
            x,
            y,
            w,
            h,
            tex,
            alpha,
        });
    }
}

/// The front of an upper cart, with the inside of a clear one already behind it.
pub fn top_face(cart: &Cart, art: Option<Vec<u8>>) -> CartFace {
    let mut face = cart_face_with(cart, art);
    if crate::cart::shelf_shape(cart).1 {
        let behind = cart_interior(cart);
        if behind.rgba.len() == face.rgba.len() {
            for (px, under) in face
                .rgba
                .chunks_exact_mut(4)
                .zip(behind.rgba.chunks_exact(4))
            {
                let (a, b) = (f32::from(px[3]) / 255.0, f32::from(under[3]) / 255.0);
                let sum = a + b * (1.0 - a);
                if sum <= 0.0 {
                    continue;
                }
                for c in 0..3 {
                    let mix = f32::from(px[c]) * a + f32::from(under[c]) * b * (1.0 - a);
                    px[c] = (mix / sum).round() as u8;
                }
                px[3] = (sum * 255.0).round() as u8;
            }
        }
    }
    crate::board::padded(&face, TURN_PAD)
}

/// The strip of bare plastic to the left of a Genesis cart's label, which the lid is cut from.
const PLASTIC: [u32; 4] = [18, 30, 30, 150];
const FLAP_ROUND: f32 = 9.0;
const PANEL_IN: f32 = 6.0;

/// The inside of the lid in the plastic of the cart it is on: a rim round a sunken panel, with
/// arrows that show which way a cart goes in.
pub fn flap_face(cart: &Cart) -> CartFace {
    let shell = crate::cart::bare_face(cart);
    let (w, h) = (FLAP_W, FLAP_H);
    let mut rgba = vec![0; (w * h * 4) as usize];
    if (shell.w, shell.h) != (CART_W, CART_H) {
        return CartFace { rgba, w, h };
    }
    let [sx, sy, sw, sh] = PLASTIC;
    let fold = |v: u32, n: u32| match v / n % 2 {
        0 => v % n,
        _ => n - 1 - v % n,
    };
    for y in 0..h {
        for x in 0..w {
            // Taken sideways, so the strip is long enough to go along the lid.
            let (px, py) = (sx + fold(y, sw), sy + fold(x, sh));
            let from = ((py * shell.w + px) * 4) as usize;
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let edge = inside(
                fx,
                fy,
                [0.0, 0.0, w as f32, h as f32 + FLAP_ROUND],
                FLAP_ROUND,
            );
            let panel = inside(
                fx,
                fy,
                [
                    PANEL_IN,
                    PANEL_IN,
                    w as f32 - 2.0 * PANEL_IN,
                    h as f32 + FLAP_ROUND,
                ],
                FLAP_ROUND - 3.0,
            );
            let light = flap_light(fx, fy, edge, panel);
            let to = ((y * w + x) * 4) as usize;
            for c in 0..3 {
                rgba[to + c] = (f32::from(shell.rgba[from + c]) * light.0 + light.1)
                    .clamp(0.0, 255.0)
                    .round() as u8;
            }
            rgba[to + 3] = ((edge + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8;
        }
    }
    CartFace { rgba, w, h }
}

/// How far a point is inside a rounded box, negative outside it.
fn inside(x: f32, y: f32, [bx, by, bw, bh]: [f32; 4], r: f32) -> f32 {
    let dx = (x - bx - bw / 2.0).abs() - (bw / 2.0 - r);
    let dy = (y - by - bh / 2.0).abs() - (bh / 2.0 - r);
    r - dx.max(0.0).hypot(dy.max(0.0)) - dx.max(dy).min(0.0)
}

/// What the plastic is multiplied by at a point of the lid, and what is added to it.
fn flap_light(x: f32, y: f32, edge: f32, panel: f32) -> (f32, f32) {
    let foot = (y / FLAP_H as f32).powi(2);
    if panel < 0.0 {
        let shine = if edge < 1.6 { 26.0 } else { 8.0 };
        return (1.15 - 0.35 * foot, shine * (1.0 - foot));
    }
    let wall = if panel < 1.5 { 0.45 } else { 0.72 };
    let cut = arrows(x, y);
    let (dim, glint) = match (cut, arrows(x, y - 1.2)) {
        (true, true) => (0.45, 0.0),
        (true, false) => (0.3, 0.0),
        (false, true) => (1.0, 16.0),
        (false, false) => (1.0, 0.0),
    };
    (wall * dim * (1.0 - 0.45 * foot), glint * (1.0 - foot))
}

fn arrows(x: f32, y: f32) -> bool {
    let mid = FLAP_W as f32 / 2.0;
    [-74.0, 0.0, 74.0].iter().any(|at| {
        let (dx, dy) = ((x - mid - at).abs(), y - 14.0);
        (0.0..=11.0).contains(&dy) && dx <= 11.0 - dy
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const CANVAS: Canvas = Canvas { w: 720.0, h: 480.0 };

    #[test]
    fn both_carts_fit_over_the_slot_with_the_top_one_in_and_lifted() {
        let shelf = crate::shelf_cart(CANVAS);
        assert_eq!(base_at(CANVAS, shelf, 0.0), shelf);
        let base = base_at(CANVAS, shelf, 1.0);
        let top = top_on(base);
        assert!(top.y - HOVER_UP > 0.0, "{top:?}");
        assert!(top.y + top.h > base.y && base.y + base.h < crate::band_y(CANVAS));
    }

    #[test]
    fn the_lower_cart_is_found_from_the_upper_one() {
        let base = base_under(424.0, 240.0, 141.0, 360.0);
        assert!((top_on(base).y - 424.0).abs() < 0.01);
    }
}
