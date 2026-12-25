//! RetroAchievements: the account, the game being watched, what goes to the site and what of it
//! stays on the card. Only casual unlocks are earned, since rewind and save states are always there.

pub mod account;
pub mod record;
pub mod site;
pub mod watch;

use slot_store::Platform;

/// The site's number for a console.
pub fn console(platform: Platform) -> Option<u32> {
    match platform {
        Platform::Genesis => Some(1),
        Platform::Snes => Some(3),
        // A Game Boy Color holds all the memory a Game Boy has at the same addresses, and a Game
        // Boy game is known by its hash either way.
        Platform::Gb | Platform::Gbc => Some(6),
        Platform::Gba => Some(5),
        Platform::Nes => Some(7),
        Platform::GameGear => Some(15),
        Platform::Gbav => None,
        #[cfg(feature = "nds")]
        Platform::Nds => None,
    }
}

/// Whether this build can watch games at all.
pub const HERE: bool = cfg!(not(target_os = "android"));

/// Another site to ask in place of RetroAchievements, for trying things out.
pub fn host() -> Option<String> {
    std::env::var("SLOT_RA_HOST").ok().filter(|h| !h.is_empty())
}
