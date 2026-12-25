//! A cart taken off the shelf and turned over, to see the stickers on its back.

use slot_store::Platform;
use slot_ui::{ease, Millis, Spot, TexId};

use crate::cheevos::record::{Record, Sticker};

pub const TURN_MS: Millis = 340;
const HOLD_UP_MS: Millis = 130;
/// How far the cart comes up halfway round.
const LIFT: f32 = 14.0;

pub struct CartTurn {
    pub platform: Platform,
    pub stem: String,
    record: Record,
    back: Option<(TexId, Vec<Spot>)>,
    /// When it started moving, and how far round it was. None while its back is being drawn.
    since: Option<(Millis, f32)>,
    over: bool,
    picked: Option<(usize, Millis)>,
    held: Option<(usize, TexId)>,
}

/// How the cart is to be drawn at a moment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pose {
    /// Its width against that of a cart seen flat.
    pub width: f32,
    pub lift: f32,
    pub back: bool,
}

/// A sticker held up to be looked at.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Held {
    pub spot: Spot,
    pub tex: TexId,
    /// From 0, still on the cart, to 1.
    pub up: f32,
}

impl CartTurn {
    pub fn new(platform: Platform, stem: String, record: Option<Record>) -> CartTurn {
        CartTurn {
            platform,
            stem,
            record: record.unwrap_or_default(),
            back: None,
            since: None,
            over: true,
            picked: None,
            held: None,
        }
    }

    pub fn stickers(&self) -> &[Sticker] {
        &self.record.unlocked
    }

    /// Keeps a game's stickers in the same places whenever its cart is turned over.
    pub fn seed(&self) -> u32 {
        self.record.game
    }

    pub fn set_back(&mut self, tex: TexId, spots: Vec<Spot>, now: Millis) {
        self.back = Some((tex, spots));
        if self.since.is_none() {
            self.since = Some((now, 0.0));
        }
    }

    pub fn back(&self) -> Option<TexId> {
        self.back.as_ref().map(|(tex, _)| *tex)
    }

    /// How far round it is, from 0 for the front to 1 for the back.
    pub fn turned(&self, now: Millis) -> f32 {
        let Some((since, from)) = self.since else {
            return 0.0;
        };
        let gone = now.saturating_sub(since) as f32 / TURN_MS as f32;
        match self.over {
            true => (from + gone).min(1.0),
            false => (from - gone).max(0.0),
        }
    }

    pub fn finished(&self, now: Millis) -> bool {
        !self.over && self.turned(now) <= 0.0
    }

    /// Turns it the other way, from wherever it is.
    pub fn turn(&mut self, now: Millis) {
        let at = self.turned(now);
        if self.since.is_some() {
            self.since = Some((now, at));
        }
        self.over = !self.over;
        self.picked = None;
    }

    pub fn pose(&self, now: Millis) -> Pose {
        let round = ease(self.turned(now));
        let angle = round * std::f32::consts::PI;
        Pose {
            width: angle.cos().abs().max(0.02),
            lift: LIFT * angle.sin(),
            back: round >= 0.5,
        }
    }

    /// Holds up the next sticker one way or the other. Past the last one none is.
    pub fn step(&mut self, by: i32, now: Millis) {
        let n = self.stickers().len() as i32;
        if n == 0 || !self.over || self.turned(now) < 1.0 {
            return;
        }
        let none = n;
        let at = self.picked.map_or(none, |(i, _)| i as i32);
        let next = (at + by).rem_euclid(n + 1);
        self.picked = (next != none).then_some((next as usize, now));
    }

    pub fn picked(&self) -> Option<usize> {
        self.picked.map(|(i, _)| i)
    }

    pub fn set_held(&mut self, index: usize, tex: TexId) {
        self.held = Some((index, tex));
    }

    pub fn held(&self, now: Millis) -> Option<Held> {
        let (index, since) = self.picked?;
        let (_, tex) = self.held.filter(|(i, _)| *i == index)?;
        let spot = *self.back.as_ref()?.1.get(index)?;
        let up = now.saturating_sub(since) as f32 / HOLD_UP_MS as f32;
        Some(Held {
            spot,
            tex,
            up: ease(up.min(1.0)),
        })
    }

    /// The line over the slot.
    pub fn caption(&self) -> String {
        if let Some(sticker) = self.picked().and_then(|i| self.stickers().get(i)) {
            return sticker.title.clone();
        }
        match (self.record.unlocked.len(), self.record.total) {
            (_, 0) => "No achievements yet".into(),
            (n, total) => format!("{n} of {total} achievements"),
        }
    }
}
