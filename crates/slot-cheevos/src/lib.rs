//! RetroAchievements' own library, rcheevos, behind a small safe client. It does no networking:
//! what it wants to ask the site comes out of `take_requests`, and the answers go into `respond`.

mod memory;
pub use memory::{CoreMemory, Descriptor, Region};

/// A question for the site. It has to be answered with `Client::respond`.
#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub id: u64,
    pub url: String,
    pub post: Option<String>,
    pub content_type: Option<String>,
}

/// The site could not be reached. The library asks again later where that makes sense.
pub const UNREACHED: i32 = -2;
/// The answer will never come.
pub const ABANDONED: i32 = -1;

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// The game is known and its achievements are being watched.
    Loaded,
    /// The game has no achievements, or they could not be fetched.
    NotLoaded(String),
    Unlocked(u32),
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Achievement {
    pub id: u32,
    pub title: String,
    pub description: String,
    pub badge: String,
    pub points: u32,
    /// When it was earned, in seconds since 1970.
    pub unlocked: Option<i64>,
}

#[cfg(not(target_os = "android"))]
mod client;
#[cfg(target_os = "android")]
#[path = "none.rs"]
mod client;

pub use client::{award_post, hash, login_post, Client};
