//! Putting another cart in the top of Sonic & Knuckles: its lid opens, the carts that fit come by
//! over it, and the one that is chosen drops in before the pair goes into the slot.

use slot_ui::lock_on::TopPose;
use slot_ui::{ease, Millis, Refusal};

pub const OPEN_MS: Millis = 520;
pub const CLOSE_MS: Millis = 380;
pub const SLIDE_MS: Millis = 260;
pub const DROP_MS: Millis = 170;
const BUMP_MS: Millis = 120;
pub const SEAT_MS: Millis = DROP_MS + BUMP_MS + 130;
pub const PULL_MS: Millis = 200;

const BUMP: f32 = 5.0;
/// How far to the side a cart that is not chosen goes, in screens.
const ASIDE: f32 = 0.8;

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Press {
    Left,
    Right,
    Choose,
    Back,
}

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Outcome {
    Nothing,
    /// The cart is on its way in.
    Drop,
    /// The cart cannot be played.
    Refused,
}

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum End {
    /// Back on the shelf.
    Shelf,
    /// Into the slot, with this cart on top or by itself.
    Insert(Option<usize>),
}

#[derive(Copy, Clone, PartialEq, Debug)]
pub struct Pose {
    /// From the cart's place on the shelf at 0 to where it stands under another at 1.
    pub open: f32,
    pub lid: f32,
    /// How far down the pair is knocked, in pixels.
    pub bump: f32,
    /// 1 while the buttons can be used, and less on the way in or out.
    pub legends: f32,
    pub tops: [Option<(usize, TopPose)>; 2],
}

#[derive(Copy, Clone)]
struct Slide {
    from: Option<usize>,
    side: f32,
    started: Millis,
}

#[derive(Copy, Clone)]
enum Stage {
    Open(Millis),
    Close {
        started: Millis,
        from: f32,
        insert: bool,
    },
    Seat(Millis),
    /// Coming apart after a game.
    Pull(Millis),
}

#[derive(Copy, Clone)]
pub struct LockScene {
    count: usize,
    at: Option<usize>,
    stage: Stage,
    slide: Option<Slide>,
    refusal: Option<Refusal>,
    /// Chosen while it was still on its way over the lower cart.
    chosen: bool,
    pub clean: bool,
}

fn share(now: Millis, started: Millis, over: Millis) -> f32 {
    (now.saturating_sub(started) as f32 / over as f32).min(1.0)
}

fn between(t: f32, from: f32, to: f32) -> f32 {
    ease(((t - from) / (to - from)).clamp(0.0, 1.0))
}

impl LockScene {
    pub fn open(count: usize, at: Option<usize>, clean: bool, now: Millis) -> Self {
        LockScene {
            count,
            at,
            stage: Stage::Open(now),
            slide: None,
            refusal: None,
            chosen: false,
            clean,
        }
    }

    pub fn pull(count: usize, at: usize, now: Millis) -> Self {
        LockScene {
            stage: Stage::Pull(now),
            ..LockScene::open(count, Some(at), false, now)
        }
    }

    pub fn at(&self) -> Option<usize> {
        self.at
    }

    fn openness(&self, now: Millis) -> f32 {
        match self.stage {
            Stage::Open(since) => share(now, since, OPEN_MS),
            Stage::Close { started, from, .. } => {
                (from - now.saturating_sub(started) as f32 / CLOSE_MS as f32).max(0.0)
            }
            Stage::Seat(_) => 1.0,
            Stage::Pull(since) => 1.0 - share(now, since + PULL_MS, CLOSE_MS),
        }
    }

    pub fn end(&self, now: Millis) -> Option<End> {
        match self.stage {
            Stage::Open(_) => None,
            Stage::Seat(since) => {
                (now.saturating_sub(since) >= SEAT_MS).then_some(End::Insert(self.at))
            }
            Stage::Close { insert, .. } => (self.openness(now) <= 0.0).then_some(match insert {
                true => End::Insert(None),
                false => End::Shelf,
            }),
            Stage::Pull(_) => (self.openness(now) <= 0.0).then_some(End::Shelf),
        }
    }

    pub fn press(&mut self, press: Press, playable: bool, now: Millis) -> Outcome {
        let Stage::Open(_) = self.stage else {
            return Outcome::Nothing;
        };
        match press {
            Press::Left => self.step(-1, now),
            Press::Right => self.step(1, now),
            Press::Back => self.close(false, now),
            Press::Choose if self.at.is_none() => self.close(true, now),
            Press::Choose if !playable => {
                self.refusal = Some(Refusal::started(now));
                return Outcome::Refused;
            }
            Press::Choose => {
                self.chosen = true;
                if self.drop_chosen(now) {
                    return Outcome::Drop;
                }
            }
        }
        Outcome::Nothing
    }

    /// Drops the chosen cart once it is over the other one. True when it starts.
    pub fn drop_chosen(&mut self, now: Millis) -> bool {
        let over = self.openness(now) >= 1.0 && self.sliding(now).is_none();
        let drop = self.chosen && over && matches!(self.stage, Stage::Open(_));
        if drop {
            self.stage = Stage::Seat(now);
        }
        drop
    }

    fn close(&mut self, insert: bool, now: Millis) {
        self.stage = Stage::Close {
            started: now,
            from: self.openness(now),
            insert,
        };
    }

    /// The carts go round, with the lower one by itself between the last and the first.
    fn step(&mut self, by: i32, now: Millis) {
        let places = self.count as i32 + 1;
        let here = self.at.map_or(self.count as i32, |i| i as i32);
        let to = (here + by).rem_euclid(places) as usize;
        self.slide = Some(Slide {
            from: self.at,
            side: by as f32,
            started: now,
        });
        self.at = (to < self.count).then_some(to);
        self.refusal = None;
        self.chosen = false;
    }

    fn sliding(&self, now: Millis) -> Option<(Slide, f32)> {
        let slide = self.slide?;
        let t = share(now, slide.started, SLIDE_MS);
        (t < 1.0).then(|| (slide, ease(t)))
    }

    pub fn pose(&self, now: Millis) -> Pose {
        let t = self.openness(now);
        let has_top = |at: Option<usize>| f32::from(u8::from(at.is_some()));
        let mut lid = has_top(self.at);
        let mut pose = TopPose {
            lift: 1.0,
            away: 1.0 - between(t, 0.46, 1.0),
            shake: self.refusal.map_or(0.0, |r| r.offset(now)),
            ..TopPose::default()
        };
        let (mut bump, mut legends) = (0.0, between(t, 0.3, 1.0));
        match self.stage {
            Stage::Seat(since) => {
                let down = share(now, since, DROP_MS);
                let bumped = share(now, since + DROP_MS, BUMP_MS);
                pose.lift = 1.0 - down * down;
                bump = BUMP * (std::f32::consts::PI * bumped).sin();
                legends = 1.0 - ease(share(now, since, SEAT_MS));
            }
            Stage::Pull(since) => {
                pose.lift = ease(share(now, since, PULL_MS));
                legends = 0.0;
            }
            _ => {}
        }
        let mut tops = [self.at.map(|i| (i, pose)), None];
        if let Some((slide, s)) = self.sliding(now) {
            lid = has_top(slide.from) + (lid - has_top(slide.from)) * s;
            // Right brings in the next cart from the right, and sends this one off to the left.
            if let Some((_, pose)) = &mut tops[0] {
                pose.aside = slide.side * ASIDE * (1.0 - s);
            }
            let out = TopPose {
                aside: -slide.side * ASIDE * s,
                shake: 0.0,
                ..pose
            };
            tops[1] = slide.from.map(|i| (i, out));
        }
        Pose {
            open: between(t, 0.0, 0.5),
            lid: lid * between(t, 0.27, 0.65),
            bump,
            legends,
            tops,
        }
    }
}
