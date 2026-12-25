use std::sync::OnceLock;

use slot_store::{region, Cart, Platform, Region};

use crate::bitmaps;
use crate::cart::{CART_H, CART_W, GB_CART_H, GB_CART_W};

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum GbShell {
    Notched,
    Rounded,
    Nes,
    Famicom,
    Snes,
    SuperFamicom,
    Genesis,
    MegaDrive,
    GameGear,
}

impl GbShell {
    pub const COUNT: usize = 9;

    pub const ALL: [GbShell; GbShell::COUNT] = [
        GbShell::Notched,
        GbShell::Rounded,
        GbShell::Nes,
        GbShell::Famicom,
        GbShell::Snes,
        GbShell::SuperFamicom,
        GbShell::Genesis,
        GbShell::MegaDrive,
        GbShell::GameGear,
    ];

    /// The shell of an added system's games in one part of the world. Europe had Japan's Super
    /// Nintendo cartridge and America's of the other two.
    pub fn added(platform: Platform, region: Region) -> Option<GbShell> {
        Some(match (platform, region) {
            (Platform::Nes, Region::Japan) => GbShell::Famicom,
            (Platform::Nes, _) => GbShell::Nes,
            (Platform::Snes, Region::America) => GbShell::Snes,
            (Platform::Snes, _) => GbShell::SuperFamicom,
            (Platform::Genesis, Region::Japan) => GbShell::MegaDrive,
            (Platform::Genesis, _) => GbShell::Genesis,
            (Platform::GameGear, _) => GbShell::GameGear,
            _ => return None,
        })
    }

    /// The shell of one of an added system's games.
    pub fn added_for(cart: &Cart) -> Option<GbShell> {
        cart.platform.added().then_some(())?;
        GbShell::added(cart.platform, region(cart.platform, &cart.stem, &cart.rom))
    }

    /// Whether the cart is drawn on the GBA cart's canvas instead of the Game Boy pak's.
    pub fn wide(self) -> bool {
        !matches!(
            self,
            GbShell::Notched | GbShell::Rounded | GbShell::Nes | GbShell::GameGear
        )
    }

    pub fn size(self) -> (u32, u32) {
        match self.wide() {
            true => (CART_W, CART_H),
            false => (GB_CART_W, GB_CART_H),
        }
    }
}

/// What decides how much room a cart takes: its system, and its shell on the systems whose carts
/// differ from region to region. A system alone stands for its American carts.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct CartKind {
    pub platform: Platform,
    pub shell: Option<GbShell>,
}

impl From<Platform> for CartKind {
    fn from(platform: Platform) -> CartKind {
        CartKind {
            platform,
            shell: GbShell::added(platform, Region::America),
        }
    }
}

impl From<&Cart> for CartKind {
    fn from(cart: &Cart) -> CartKind {
        CartKind {
            platform: cart.platform,
            shell: GbShell::added_for(cart),
        }
    }
}

impl CartKind {
    /// Whether it is drawn on the GBA cart's canvas instead of the Game Boy pak's.
    pub fn wide(self) -> bool {
        match self.shell {
            Some(shell) => shell.wide(),
            None => !matches!(self.platform, Platform::Gb | Platform::Gbc),
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn game(platform: Platform, stem: &str) -> Cart {
        Cart {
            folder: None,
            platform,
            stem: stem.to_string(),
            rom: std::path::PathBuf::new(),
            label: None,
            title: String::new(),
            code: String::new(),
            shell: None,
            tags: Vec::new(),
            marks: Default::default(),
        }
    }

    #[test]
    fn a_game_gets_the_cartridge_of_the_place_it_is_from() {
        for (platform, stem, want) in [
            (Platform::Nes, "Contra (USA)", GbShell::Nes),
            (Platform::Nes, "Contra (Japan)", GbShell::Famicom),
            (Platform::Nes, "Probotector (Europe)", GbShell::Nes),
            (Platform::Snes, "Super Metroid (Japan, USA)", GbShell::Snes),
            (Platform::Snes, "Mario Kart (Japan)", GbShell::SuperFamicom),
            (Platform::Snes, "Mario Kart (Europe)", GbShell::SuperFamicom),
            (
                Platform::Genesis,
                "Bare Knuckle (Japan)",
                GbShell::MegaDrive,
            ),
            (Platform::Genesis, "Sonic (Europe)", GbShell::Genesis),
            (Platform::Genesis, "Sonic", GbShell::Genesis),
            (Platform::GameGear, "Columns (Japan)", GbShell::GameGear),
        ] {
            let cart = game(platform, stem);
            assert_eq!(crate::cart::gb_shell_of(&cart), Some(want), "{stem}");
        }
    }

    #[test]
    fn every_label_is_on_solid_plastic() {
        for shell in GbShell::ALL {
            let (w, h) = shell.size();
            let mask = gb_silhouette(shell, w, h);
            let (lx, ly, lw, lh) = crate::cart::pak_label(shell);
            for y in ly..ly + lh {
                let row = (y * w + lx) as usize..(y * w + lx + lw) as usize;
                assert!(mask[row].iter().all(|a| *a >= 128), "{shell:?} at {y}");
            }
        }
    }

    #[test]
    fn a_label_mask_only_cuts_corners() {
        let mask = bitmaps::round_label_mask(40, 30, (0, 8));
        assert_eq!((mask[0], mask[39]), (255, 255));
        assert_eq!(mask[29 * 40], 0);
        assert_eq!(mask[29 * 40 + 20], 255);
    }
}
