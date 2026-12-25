//! The rows of the Extras page at work: bootlegs, wear, the gold sticker, the death tally, and NES
//! carts that want blowing on.

use slot_store::{Cart, Marks, Play, Plays};
use slot_ui::{Draw, TexId};

use super::{
    draw_empty_slot, App, Btn, Millis, Phase, Platform, Sfx, SlotState, EJECT_S, INSERT_S,
    SEATED_AT,
};
use slot_input::{Action, Context};

/// How long B is held to stick or peel the gold sticker.
pub const STICKER_HOLD_MS: Millis = 600;

/// One NES cart in this many will not start until it is blown on.
const DUSTY_ONE_IN: u32 = 5;
/// The puffs that clear a cart.
pub const PUFFS: u8 = 3;
const PUFF_MS: Millis = 420;
const SETTLE_MS: Millis = 140;
/// How long the garbled picture stays up if nobody pulls the cart.
const STUCK_MS: Millis = 5_000;
const PULL_HOLD_MS: Millis = 180;
const LIFT: f32 = 34.0;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Dust {
    /// Going in, looking like any other cart.
    Going,
    /// In, and showing a garbled picture.
    Stuck,
    /// Coming back out.
    Pulled,
    /// Held over the slot to be blown on.
    Held { puffs: u8 },
}

fn ms(s: f32) -> Millis {
    (s * 1000.0) as Millis
}

fn marks_of(plays: &Plays, state: &SlotState, cart: &Cart) -> Marks {
    let play = plays.of(cart.platform, &cart.stem);
    Marks {
        bootlegs: state.bootleg_carts,
        beaten: state.gold_stickers && play.beaten,
        wear: if state.wear_tear { play.wear() } else { 0 },
        deaths: Some(play.deaths).filter(|n| *n > 0 && state.bootleg_carts),
    }
}

impl App {
    /// Brings every cart's marks up to date, and has the fronts that changed drawn again.
    pub(super) fn remark(&mut self) {
        let mut changed = false;
        for (_, shelf) in self.shelves.iter_mut() {
            for i in 0..shelf.carts.len() {
                let marks = marks_of(&self.plays, &self.state, &shelf.carts[i]);
                if shelf.carts[i].marks == marks {
                    continue;
                }
                shelf.carts[i].marks = marks;
                self.orphaned.extend(shelf.take_face(i));
                self.orphaned.extend(shelf.take_interior(i));
                changed = true;
            }
        }
        // The cart on Sonic & Knuckles is a copy of the one on its shelf.
        for lock_on in self.lock_ons.iter_mut().chain(&mut self.locked) {
            lock_on.cart.marks = marks_of(&self.plays, &self.state, &lock_on.cart);
        }
        self.core_stale |= changed;
    }

    pub fn play_of(&self, platform: Platform, stem: &str) -> Play {
        self.plays.of(platform, stem)
    }

    fn seated_id(&self) -> Option<(Platform, String)> {
        self.seated_cart().map(|c| (c.platform, c.stem.clone()))
    }

    pub(super) fn count_play(&mut self, dt: f32) {
        let playing = matches!(self.phase, Phase::Playing { .. })
            && self.in_game_menu.is_none()
            && self.game_menu.is_none();
        if playing {
            self.unsaved_play += dt;
        }
    }

    pub fn add_deaths(&mut self, deaths: u32) {
        let Some((platform, stem)) = self.seated_id().filter(|_| deaths > 0) else {
            return;
        };
        let play = self.plays.entry(platform, &stem);
        play.deaths = play.deaths.saturating_add(deaths);
        self.unsaved_plays = true;
    }

    /// Puts the time played since the last call on the game in the slot, and on the card.
    pub(super) fn note_play(&mut self) {
        let whole = self.unsaved_play as u32;
        if let Some((platform, stem)) = self.seated_id().filter(|_| whole > 0) {
            self.unsaved_play -= whole as f32;
            let play = self.plays.entry(platform, &stem);
            play.seconds = play.seconds.saturating_add(whole);
            self.unsaved_plays = true;
        }
        self.save_plays();
    }

    fn save_plays(&mut self) {
        let Some(root) = self.root.as_ref().filter(|_| self.server.is_none()) else {
            return;
        };
        if std::mem::take(&mut self.unsaved_plays) {
            self.state_writer.save_plays(root, &self.plays);
        }
    }

    pub(super) fn read_plays(&mut self) {
        if let Some(root) = &self.root {
            self.plays = Plays::read(root);
        }
        self.remark();
    }

    pub(super) fn b_hold(&mut self) {
        let Some(at) = self.b_held else {
            return;
        };
        if self.input_context() != Context::Shelf || self.edit.is_some() {
            self.drop_b();
            return;
        }
        if self.turned_over() || !self.state.gold_stickers {
            return;
        }
        if self.now().saturating_sub(at) < STICKER_HOLD_MS {
            return;
        }
        self.drop_b();
        self.toggle_beaten();
    }

    /// Forgets that B is down, so that letting go of it does nothing.
    pub(super) fn drop_b(&mut self) {
        self.b_held = None;
        self.press = self.press.filter(|(btn, _)| *btn != Btn::B);
    }

    fn toggle_beaten(&mut self) {
        let Some((platform, stem)) = self.selected_cart().map(|c| (c.platform, c.stem.clone()))
        else {
            return;
        };
        let play = self.plays.entry(platform, &stem);
        play.beaten = !play.beaten;
        self.sfx = Some(match play.beaten {
            true => Sfx::Insert,
            false => Sfx::Tear,
        });
        self.unsaved_plays = true;
        self.save_plays();
        self.remark();
    }

    /// Gives the game in the slot its gold sticker.
    pub(super) fn beat_seated(&mut self) {
        if let Some((platform, stem)) = self.seated_id() {
            self.plays.entry(platform, &stem).beaten = true;
            self.unsaved_plays = true;
            self.save_plays();
            self.remark();
        }
    }

    /// Decides the next NES cart's fate instead of leaving it to chance.
    pub fn set_dusty(&mut self, dusty: Option<bool>) {
        self.dusty = dusty;
    }

    fn is_dusty(&mut self, platform: Platform) -> bool {
        if platform != Platform::Nes || !self.state.blow_cart {
            return false;
        }
        self.dusty.take().unwrap_or_else(|| {
            let mut roll = super::system_subsec_ms() ^ (self.clock as u32).rotate_left(7);
            roll ^= roll >> 9;
            roll.wrapping_mul(0x9e37_79b9) >> 16 & 0xffff < 0x1_0000 / DUSTY_ONE_IN
        })
    }

    /// Puts the cart in front in the slot, or has it act up first.
    pub(super) fn insert_or_blow(&mut self, clean: bool) {
        let picked = self.selected_cart().map(|c| (c.platform, c.stem.clone()));
        match picked {
            Some((platform, cart)) if self.on_shelf() && self.is_dusty(platform) => {
                self.play_held = None;
                self.refusal = None;
                // The next one starts, so that nobody has to blow twice in a row.
                self.dusty = Some(false);
                self.phase = Phase::Dusty {
                    cart,
                    clean,
                    step: Dust::Going,
                    at: self.now(),
                };
            }
            _ => self.insert(clean),
        }
    }

    pub(super) fn step_dust(&mut self) {
        let now = self.now();
        let Phase::Dusty {
            step, at, clean, ..
        } = &mut self.phase
        else {
            return;
        };
        let since = now.saturating_sub(*at);
        let was = self.dust_since;
        let passed = |mark: Millis| was < mark && since >= mark;
        let mut sound = None;
        let next = match *step {
            Dust::Going => {
                if passed(ms(SEATED_AT - Sfx::Insert.lead())) {
                    sound = Some(Sfx::Insert);
                }
                (since >= ms(INSERT_S)).then_some(Dust::Stuck)
            }
            Dust::Stuck => (since >= STUCK_MS).then_some(Dust::Pulled),
            Dust::Pulled => {
                if passed(PULL_HOLD_MS) {
                    sound = Some(Sfx::Eject);
                }
                (since >= PULL_HOLD_MS + ms(EJECT_S)).then_some(Dust::Held { puffs: 0 })
            }
            Dust::Held { puffs } if puffs >= PUFFS && since >= PUFF_MS + SETTLE_MS => {
                let clean = *clean;
                self.phase = Phase::Shelf;
                self.dust_since = 0;
                return self.insert(clean);
            }
            Dust::Held { .. } => None,
        };
        self.dust_since = since;
        if let Some(next) = next {
            (*step, *at) = (next, now);
            self.dust_since = 0;
        }
        if sound.is_some() {
            self.sfx = sound;
        }
    }

    pub(super) fn dust_input(&mut self, action: Action) {
        let now = self.now();
        let Phase::Dusty { step, at, .. } = &mut self.phase else {
            return;
        };
        let pressed = matches!(action, Action::GbaDown(_) | Action::Eject | Action::Insert);
        match *step {
            Dust::Stuck if pressed => (*step, *at) = (Dust::Pulled, now),
            Dust::Held { puffs } if puffs < PUFFS => match action {
                Action::GbaDown(Btn::A) if puffs == 0 || now.saturating_sub(*at) >= PUFF_MS => {
                    (*step, *at) = (Dust::Held { puffs: puffs + 1 }, now);
                    self.sfx = Some(Sfx::Blow);
                }
                Action::GbaDown(Btn::B) => self.phase = Phase::Shelf,
                _ => return,
            },
            _ => return,
        }
        self.dust_since = 0;
    }

    /// How far a cart that acts up is into the slot.
    pub(super) fn dust_seat(&self) -> f32 {
        let Phase::Dusty { step, at, .. } = &self.phase else {
            return 0.0;
        };
        let since = self.now().saturating_sub(*at) as f32 / 1000.0;
        match step {
            Dust::Going => (since / SEATED_AT).clamp(0.0, 1.0),
            Dust::Stuck => 1.0,
            Dust::Pulled => {
                1.0 - ((since - PULL_HOLD_MS as f32 / 1000.0) / EJECT_S).clamp(0.0, 1.0)
            }
            Dust::Held { .. } => 0.0,
        }
    }

    pub fn set_blow_faces(&mut self, faces: [[(TexId, u32); 2]; 2]) {
        self.blow_faces = Some(faces);
    }

    pub(super) fn draw_dust(&self, out: &mut Vec<Draw>) {
        let Phase::Dusty { cart, step, at, .. } = &self.phase else {
            return;
        };
        let since = self.now().saturating_sub(*at);
        match step {
            Dust::Going | Dust::Pulled => {
                self.draw_background(out);
                self.shelf()
                    .draw_row(self.canvas(), Some(cart), 0.0, self.seat(), 1.0, out);
                self.chrome(cart, 0.0, out);
            }
            Dust::Stuck => self.draw_garbled(cart, since, out),
            Dust::Held { puffs } => {
                self.draw_background(out);
                self.shelf()
                    .draw_row(self.canvas(), Some(cart), 0.0, 0.0, 1.0, out);
                self.draw_blown(*puffs, since, out);
                draw_empty_slot(self.canvas(), self.slot_faces, out);
                if let Some(faces) = self.blow_faces {
                    let [back, blow] = faces[self.light() as usize];
                    self.draw_side_legend(back, false, self.legend_y(), out);
                    if *puffs < PUFFS {
                        self.draw_side_legend(blow, true, self.legend_y(), out);
                    }
                }
            }
        }
    }

    /// A dirty connector: the console resets about once a second and never gets past a screen of
    /// the wrong tiles.
    fn draw_garbled(&self, cart: &str, since: Millis, out: &mut Vec<Draw>) {
        const COLUMNS: u32 = 16;
        const ROWS: u32 = 12;
        const COLOURS: [[u8; 3]; 6] = [
            [0x7c, 0x7c, 0x7c],
            [0xbc, 0xbc, 0xbc],
            [0x00, 0x78, 0xf8],
            [0xd8, 0x28, 0x00],
            [0x00, 0x00, 0x00],
            [0xf8, 0xb8, 0x00],
        ];
        let canvas = self.canvas();
        let mut rect = |x: f32, y: f32, w: f32, h: f32, c: [u8; 3]| {
            let [r, g, b] = c.map(|c| f32::from(c) / 255.0);
            out.push(Draw::Rect {
                x,
                y,
                w,
                h,
                colour: [r, g, b, 1.0],
            });
        };
        rect(0.0, 0.0, canvas.w, canvas.h, [0, 0, 0]);
        if since % 1000 >= 560 {
            return;
        }
        let w = (canvas.h * 4.0 / 3.0).min(canvas.w);
        let left = ((canvas.w - w) / 2.0).floor();
        let (tw, th) = (w / COLUMNS as f32, canvas.h / ROWS as f32);
        rect(left, 0.0, w, canvas.h, COLOURS[0]);
        let seed = slot_ui::hand::fnv(cart) as u32;
        for i in 0..COLUMNS * ROWS {
            let (col, row) = (i % COLUMNS, i / COLUMNS);
            // Whole columns repeat, the way a stuck address line makes them.
            let tile = (seed ^ (col % 4).wrapping_mul(0x9e37) ^ (row / 2).wrapping_mul(0x51ed))
                .wrapping_mul(0x0101_4f6b);
            if tile & 0x700 < 0x300 {
                continue;
            }
            let (x, y) = (left + col as f32 * tw, row as f32 * th);
            let c = |n: u32| COLOURS[((tile >> n) % 6) as usize];
            match tile >> 12 & 3 {
                0 => rect(x, y, tw, th, c(3)),
                1 => rect(x, y + th / 2.0, tw, th / 2.0, c(5)),
                2 => rect(x + tw / 4.0, y, tw / 4.0, th, c(7)),
                _ => {
                    rect(x, y, tw / 2.0, th / 2.0, c(4));
                    rect(x + tw / 2.0, y + th / 2.0, tw / 2.0, th / 2.0, c(9));
                }
            }
        }
    }

    /// The cart held up over the slot, shivering at each puff with the dust leaving its contacts.
    fn draw_blown(&self, puffs: u8, since: Millis, out: &mut Vec<Draw>) {
        const MOTES: u32 = 48;
        let shelf = self.shelf();
        let Some(cart) = shelf.carts.get(shelf.index) else {
            return;
        };
        let canvas = self.canvas();
        let (x, scale) = shelf.selected_at(canvas);
        let (cw, ch) = slot_ui::cart_box(cart);
        let (w, h) = (cw as f32 * scale, ch as f32 * scale);
        let up = match puffs {
            0 => 1.0 - (1.0 - (since as f32 / 220.0).min(1.0)).powi(2),
            // Down to the slot again once it is clean.
            PUFFS => 1.0 - (since.saturating_sub(PUFF_MS) as f32 / SETTLE_MS as f32).min(1.0),
            _ => 1.0,
        };
        let y = slot_ui::foot_y(canvas, ch as f32) - h - LIFT * up;
        let p = match puffs {
            0 => 1.0,
            _ => since as f32 / PUFF_MS as f32,
        };
        let start = out.len();
        shelf.draw_cart_at(shelf.index, [x, y, w, h], out);
        if p < 1.0 {
            let shiver = (p * 34.0).sin() * 1.6 * (1.0 - p);
            slot_ui::turn_about(&mut out[start..], [x + w / 2.0, y + h / 2.0], shiver);
        }
        let blown = p * 1.25;
        for n in (0..MOTES).filter(|_| blown < 1.0) {
            let r = |k: u32| {
                let mut h = n * 7 + k + u32::from(puffs) * 1031;
                for m in [0x9e37_79b9, 0x85eb_ca6b, 0xc2b2_ae35] {
                    h = (h ^ h >> 15).wrapping_mul(m);
                }
                (h >> 16) as f32 / 65535.0
            };
            let fast = 30.0 + 200.0 * r(1);
            let side = if r(0) < 0.5 { -1.0 } else { 1.0 };
            let ease = 1.0 - (1.0 - blown).powi(2);
            let size = (2.0 + 4.0 * r(3) * r(5)).round();
            out.push(Draw::Rect {
                x: (x + w * (0.2 + 0.6 * r(4)) + side * fast * ease).round(),
                y: (y + h - 4.0 + (r(2) * 56.0 - 22.0) * ease + 26.0 * blown * blown).round(),
                w: size,
                h: size,
                colour: [0.80, 0.77, 0.70, 0.85 * (1.0 - blown)],
            });
        }
    }
}
