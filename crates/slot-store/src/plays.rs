//! What has happened to each game: how long it was played, whether it was beaten, and the deaths
//! counted in it.

use std::collections::BTreeMap;
use std::path::Path;

use crate::marks::WEAR_MAX;
use crate::slot_state::{recent_key, recent_value};
use crate::{atomic_write, Platform, Recent};

pub const PLAYS_FILE: &str = "Config/plays.txt";

#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
pub struct Play {
    pub seconds: u32,
    pub beaten: bool,
    pub deaths: u32,
}

/// Minutes of play at which a cart shows the next step of wear.
const WORN_AFTER: [u32; WEAR_MAX as usize] = [30, 120, 360, 900, 2400];

impl Play {
    pub fn wear(&self) -> u8 {
        WORN_AFTER
            .iter()
            .filter(|m| self.seconds >= *m * 60)
            .count() as u8
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Plays(BTreeMap<String, Play>);

fn key(platform: Platform, stem: &str) -> String {
    recent_key(&Recent {
        platform,
        stem: stem.to_string(),
    })
}

impl Plays {
    /// One game a line: seconds played, 1 if beaten, deaths, then the game as `favorites.txt` has it.
    pub fn read(root: &Path) -> Plays {
        let text = std::fs::read_to_string(root.join(PLAYS_FILE)).unwrap_or_default();
        Plays(text.lines().filter_map(line).collect())
    }

    pub fn write(&self, root: &Path) -> std::io::Result<()> {
        let text: String = self
            .0
            .iter()
            .map(|(k, p)| format!("{} {} {} {k}\n", p.seconds, p.beaten as u8, p.deaths))
            .collect();
        atomic_write(&root.join(PLAYS_FILE), text.as_bytes())
    }

    pub fn of(&self, platform: Platform, stem: &str) -> Play {
        self.0
            .get(&key(platform, stem))
            .copied()
            .unwrap_or_default()
    }

    pub fn entry(&mut self, platform: Platform, stem: &str) -> &mut Play {
        self.0.entry(key(platform, stem)).or_default()
    }

    /// Follows a game to its new name, or forgets one that was deleted.
    pub fn carry(&mut self, platform: Platform, stem: &str, to: Option<&str>) -> bool {
        let Some(play) = self.0.remove(&key(platform, stem)) else {
            return false;
        };
        if let Some(to) = to {
            self.0.insert(key(platform, to), play);
        }
        true
    }
}

fn line(text: &str) -> Option<(String, Play)> {
    let mut parts = text.trim_end().splitn(4, ' ');
    let play = Play {
        seconds: parts.next()?.parse().ok()?,
        beaten: parts.next()? == "1",
        deaths: parts.next()?.parse().ok()?,
    };
    let game = recent_value(parts.next()?)?;
    Some((recent_key(&game), play))
}
