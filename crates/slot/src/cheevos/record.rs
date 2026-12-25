use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};
use slot_cheevos::Achievement;
use slot_store::Platform;

pub const DIR: &str = "Achievements";
pub const BADGES: &str = "Cache/badges";

/// One earned achievement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sticker {
    pub id: u32,
    pub title: String,
    pub description: String,
    pub badge: String,
    pub points: u32,
    /// Seconds since 1970.
    pub at: i64,
}

/// What a game's achievements looked like the last time it was played, kept on the card so that the
/// shelf can show it without asking the site.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Record {
    pub game: u32,
    pub total: usize,
    pub beaten: bool,
    /// In the order they were earned.
    pub unlocked: Vec<Sticker>,
}

pub fn path(root: &Path, platform: Platform, stem: &str) -> PathBuf {
    root.join(DIR)
        .join(platform.dir_name())
        .join(format!("{stem}.json"))
}

/// Where a badge's picture is kept. The name comes from the site, so only a plain one is taken.
pub fn badge_path(root: &Path, badge: &str) -> Option<PathBuf> {
    let plain = !badge.is_empty()
        && badge.len() <= 32
        && badge
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_');
    plain.then(|| root.join(BADGES).join(format!("{badge}.png")))
}

impl Record {
    pub fn new(game: u32, beaten: bool, achievements: Vec<Achievement>) -> Record {
        let total = achievements.len();
        let mut unlocked: Vec<Sticker> = achievements
            .into_iter()
            .filter_map(|a| {
                Some(Sticker {
                    at: a.unlocked?,
                    id: a.id,
                    title: a.title,
                    description: a.description,
                    badge: a.badge,
                    points: a.points,
                })
            })
            .collect();
        unlocked.sort_by_key(|s| (s.at, s.id));
        Record {
            game,
            total,
            beaten,
            unlocked,
        }
    }

    /// Adds what was earned in another game to this one, for a cart that is part of both.
    pub fn join(mut self, other: Record) -> Record {
        self.game = self.game.max(other.game);
        self.total += other.total;
        self.unlocked.extend(other.unlocked);
        self
    }

    pub fn load(root: &Path, platform: Platform, stem: &str) -> Option<Record> {
        let bytes = fs::read(path(root, platform, stem)).ok()?;
        let v: Value = serde_json::from_slice(&bytes).ok()?;
        let text = |v: &Value, key: &str| v[key].as_str().unwrap_or_default().to_string();
        let number = |v: &Value, key: &str| v[key].as_u64().unwrap_or(0);
        let unlocked = v["unlocked"].as_array().into_iter().flatten();
        Some(Record {
            game: number(&v, "game") as u32,
            total: number(&v, "total") as usize,
            beaten: v["beaten"].as_bool().unwrap_or(false),
            unlocked: unlocked
                .map(|s| Sticker {
                    id: number(s, "id") as u32,
                    title: text(s, "title"),
                    description: text(s, "description"),
                    badge: text(s, "badge"),
                    points: number(s, "points") as u32,
                    at: s["at"].as_i64().unwrap_or(0),
                })
                .collect(),
        })
    }

    pub fn save(&self, root: &Path, platform: Platform, stem: &str) -> io::Result<()> {
        let path = path(root, platform, stem);
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let unlocked: Vec<Value> = self
            .unlocked
            .iter()
            .map(|s| {
                json!({
                    "id": s.id,
                    "title": s.title,
                    "description": s.description,
                    "badge": s.badge,
                    "points": s.points,
                    "at": s.at,
                })
            })
            .collect();
        let v = json!({
            "game": self.game,
            "total": self.total,
            "beaten": self.beaten,
            "unlocked": unlocked,
        });
        slot_store::atomic_write(&path, v.to_string().as_bytes())
    }
}
