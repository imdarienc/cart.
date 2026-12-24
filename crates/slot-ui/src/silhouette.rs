use std::sync::OnceLock;

use slot_store::Platform;

use crate::bitmaps;
use crate::cart::{CART_H, CART_W, GB_CART_H, GB_CART_W};

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum GbShell {
    Notched,
    Rounded,
    Nes,
    Snes,
    Genesis,
    GameGear,
}

impl GbShell {
    pub const COUNT: usize = 6;

    pub const ALL: [GbShell; GbShell::COUNT] = [
        GbShell::Notched,
        GbShell::Rounded,
        GbShell::Nes,
        GbShell::Snes,
        GbShell::Genesis,
        GbShell::GameGear,
    ];

    /// The one shell of an added system.
    pub fn added(platform: Platform) -> Option<GbShell> {
        match platform {
            Platform::Nes => Some(GbShell::Nes),
            Platform::Snes => Some(GbShell::Snes),
            Platform::Genesis => Some(GbShell::Genesis),
            Platform::GameGear => Some(GbShell::GameGear),
            _ => None,
        }
    }

    /// Whether the cart is drawn on the GBA cart's canvas instead of the Game Boy pak's.
    pub fn wide(self) -> bool {
        matches!(self, GbShell::Snes | GbShell::Genesis)
    }

    pub fn size(self) -> (u32, u32) {
        match self.wide() {
            true => (CART_W, CART_H),
            false => (GB_CART_W, GB_CART_H),
        }
    }
}

/// Whether a platform's carts are drawn on the GBA cart's canvas instead of the Game Boy pak's.
pub fn wide_cart(platform: Platform) -> bool {
    match GbShell::added(platform) {
        Some(shell) => shell.wide(),
        None => !matches!(platform, Platform::Gb | Platform::Gbc),
    }
}

pub fn silhouette(w: u32, h: u32) -> Vec<u8> {
    alpha(bitmaps::gba_cart(), w, h)
}

pub fn gb_silhouette(shell: GbShell, w: u32, h: u32) -> Vec<u8> {
    alpha(bitmaps::pak_cart(shell), w, h)
}

fn alpha(rgba: &[u8], w: u32, h: u32) -> Vec<u8> {
    debug_assert_eq!(rgba.len(), (w * h * 4) as usize);
    rgba.iter().skip(3).step_by(4).copied().collect()
}

pub(crate) fn cart_mask() -> &'static [u8] {
    static MASK: OnceLock<Vec<u8>> = OnceLock::new();
    MASK.get_or_init(|| silhouette(CART_W, CART_H))
}

pub(crate) fn gb_cart_mask(shell: GbShell) -> &'static [u8] {
    static MASKS: [OnceLock<Vec<u8>>; GbShell::COUNT] = [const { OnceLock::new() }; GbShell::COUNT];
    let (w, h) = shell.size();
    MASKS[shell as usize].get_or_init(|| gb_silhouette(shell, w, h))
}
