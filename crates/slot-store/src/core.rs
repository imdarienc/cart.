use std::collections::HashMap;
use std::path::Path;

use crate::Platform;

pub const SELECTED_CORE_FILE: &str = "Config/selected_core.txt";

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Core {
    #[default]
    Mgba,
    Gpsp,
    Gambatte,
    Fceumm,
    Snes9x,
    GenesisPlusGx,
    Nestopia,
    Supafaust,
    PicoDrive,
    Gearsystem,
    #[cfg(feature = "nds")]
    Dsperate,
}

impl Core {
    #[cfg(not(feature = "nds"))]
    pub const ALL: [Core; 10] = [
        Core::Mgba,
        Core::Gpsp,
        Core::Gambatte,
        Core::Fceumm,
        Core::Snes9x,
        Core::GenesisPlusGx,
        Core::Nestopia,
        Core::Supafaust,
        Core::PicoDrive,
        Core::Gearsystem,
    ];
    #[cfg(feature = "nds")]
    pub const ALL: [Core; 11] = [
        Core::Mgba,
        Core::Gpsp,
        Core::Gambatte,
        Core::Fceumm,
        Core::Snes9x,
        Core::GenesisPlusGx,
        Core::Nestopia,
        Core::Supafaust,
        Core::PicoDrive,
        Core::Gearsystem,
        Core::Dsperate,
    ];

    pub fn as_str(&self) -> &'static str {
        match self {
            Core::Mgba => "mgba",
            Core::Gpsp => "gpsp",
            Core::Gambatte => "gambatte",
            Core::Fceumm => "fceumm",
            Core::Snes9x => "snes9x",
            Core::GenesisPlusGx => "genesis_plus_gx",
            Core::Nestopia => "nestopia",
            Core::Supafaust => "supafaust",
            Core::PicoDrive => "picodrive",
            Core::Gearsystem => "gearsystem",
            #[cfg(feature = "nds")]
            Core::Dsperate => "dsperate",
        }
    }

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn text(self) -> &'static str {
        match self {
            Core::Mgba => "mGBA",
            Core::Gpsp => "gpSP",
            Core::Gambatte => "Gambatte",
            Core::Fceumm => "FCEUmm",
            Core::Snes9x => "Snes9x",
            Core::GenesisPlusGx => "Genesis Plus GX",
            Core::Nestopia => "Nestopia",
            Core::Supafaust => "Supafaust",
            Core::PicoDrive => "PicoDrive",
            Core::Gearsystem => "Gearsystem",
            #[cfg(feature = "nds")]
            Core::Dsperate => "DSperate",
        }
    }

    pub fn parse(s: &str) -> Option<Core> {
        match s.trim().to_ascii_lowercase().as_str() {
            "mgba" => Some(Core::Mgba),
            "gpsp" => Some(Core::Gpsp),
            "gambatte" => Some(Core::Gambatte),
            "fceumm" => Some(Core::Fceumm),
            "snes9x" => Some(Core::Snes9x),
            "genesis_plus_gx" => Some(Core::GenesisPlusGx),
            "nestopia" => Some(Core::Nestopia),
            "supafaust" => Some(Core::Supafaust),
            "picodrive" => Some(Core::PicoDrive),
            "gearsystem" => Some(Core::Gearsystem),
            #[cfg(feature = "nds")]
            "dsperate" => Some(Core::Dsperate),
            _ => None,
        }
    }

    pub fn runs(self, platform: Platform) -> bool {
        match self {
            #[cfg(feature = "nds")]
            _ if platform == Platform::Nds => self == Core::Dsperate,
            Core::Mgba => !platform.added(),
            Core::Gpsp => platform.hardware() == Platform::Gba,
            Core::Gambatte => matches!(platform, Platform::Gb | Platform::Gbc),
            _ => platform.added() && Core::pair(platform).contains(&self),
        }
    }

    /// The two cores that play a system. The first is the one a game uses until it is given the
    /// other.
    pub fn pair(platform: Platform) -> [Core; 2] {
        match platform {
            Platform::Gba | Platform::Gbav => [Core::Mgba, Core::Gpsp],
            Platform::Gb | Platform::Gbc => [Core::Mgba, Core::Gambatte],
            Platform::Nes => [Core::Fceumm, Core::Nestopia],
            Platform::Snes => [Core::Snes9x, Core::Supafaust],
            Platform::Genesis => [Core::GenesisPlusGx, Core::PicoDrive],
            Platform::GameGear => [Core::GenesisPlusGx, Core::Gearsystem],
            #[cfg(feature = "nds")]
            Platform::Nds => [Core::Dsperate, Core::Dsperate],
        }
    }
}

pub fn read_selected_cores(root: &Path) -> HashMap<String, Core> {
    crate::ini::read(root, SELECTED_CORE_FILE)
        .into_iter()
        .filter_map(|(stem, name)| Core::parse(&name).map(|core| (stem, core)))
        .collect()
}

pub fn core_for_platform(root: &Path, stem: &str, platform: Platform, gb_core: Core) -> Core {
    let mut lines = crate::ini::read(root, SELECTED_CORE_FILE);
    lines
        .remove(&core_key(platform, stem))
        .or_else(|| lines.remove(stem))
        .as_deref()
        .and_then(Core::parse)
        .filter(|core| core.runs(platform))
        .unwrap_or_else(|| match platform {
            Platform::Gb | Platform::Gbc if gb_core.runs(platform) => gb_core,
            _ => Core::pair(platform)[0],
        })
}

pub fn write_selected_core(
    root: &Path,
    platform: Platform,
    stem: &str,
    core: Core,
) -> std::io::Result<()> {
    crate::ini::edit(root, SELECTED_CORE_FILE, |text| {
        let bare = crate::ini::set(&text, stem, None)?;
        crate::ini::set(&bare, &core_key(platform, stem), Some(core.as_str()))
    })
}

fn core_key(platform: Platform, stem: &str) -> String {
    format!("{}/{stem}", platform.dir_name())
}
