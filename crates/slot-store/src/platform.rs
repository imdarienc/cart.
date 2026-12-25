use std::path::Path;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Platform {
    #[default]
    Gba,
    Gb,
    Gbc,
    Gbav,
    Nes,
    Snes,
    Genesis,
    GameGear,
    #[cfg(feature = "nds")]
    Nds,
}

impl Platform {
    #[cfg(not(feature = "nds"))]
    pub const ALL: [Platform; 8] = [
        Platform::Gba,
        Platform::Gbav,
        Platform::Gbc,
        Platform::Gb,
        Platform::Snes,
        Platform::Nes,
        Platform::Genesis,
        Platform::GameGear,
    ];
    #[cfg(feature = "nds")]
    pub const ALL: [Platform; 9] = [
        Platform::Nds,
        Platform::Gba,
        Platform::Gbav,
        Platform::Gbc,
        Platform::Gb,
        Platform::Snes,
        Platform::Nes,
        Platform::Genesis,
        Platform::GameGear,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Platform::Gba => "Game Boy Advance",
            Platform::Gb => "Game Boy",
            Platform::Gbc => "Game Boy Color",
            Platform::Gbav => "Game Boy Advance Video",
            Platform::Nes => "Nintendo",
            Platform::Snes => "Super Nintendo",
            Platform::Genesis => "Sega Genesis",
            Platform::GameGear => "Sega Game Gear",
            #[cfg(feature = "nds")]
            Platform::Nds => "Nintendo DS",
        }
    }

    pub fn dir_name(self) -> &'static str {
        match self {
            Platform::Gba => "GBA",
            Platform::Gb => "GB",
            Platform::Gbc => "GBC",
            Platform::Gbav => "GBAV",
            Platform::Nes => "NES",
            Platform::Snes => "SNES",
            Platform::Genesis => "GENESIS",
            Platform::GameGear => "GG",
            #[cfg(feature = "nds")]
            Platform::Nds => "NDS",
        }
    }

    pub fn hardware(self) -> Platform {
        match self {
            Platform::Gbav => Platform::Gba,
            p => p,
        }
    }

    pub fn extensions(self) -> &'static [&'static str] {
        match self {
            Platform::Gba | Platform::Gbav => &["gba"],
            Platform::Gb | Platform::Gbc => &["gb", "gbc"],
            Platform::Nes => &["nes", "unf", "unif"],
            Platform::Snes => &["sfc", "smc"],
            Platform::Genesis => &["md", "gen", "smd", "bin"],
            Platform::GameGear => &["gg"],
            #[cfg(feature = "nds")]
            Platform::Nds => &["nds"],
        }
    }

    /// The system a file outside the systems' own folders is for, going by its extension. Other
    /// systems use `.bin` too, so one of those has to say that it is Sega's.
    pub fn of_file(path: &Path) -> Option<Platform> {
        let ext = path.extension()?.to_str()?.to_ascii_lowercase();
        match ext.as_str() {
            "gb" => Some(Platform::Gb),
            "bin" => sega(path).then_some(Platform::Genesis),
            _ => Platform::ALL.into_iter().find(|p| p.accepts(path)),
        }
    }

    pub fn picture(self) -> (u32, u32) {
        match self {
            Platform::Gba | Platform::Gbav => (240, 160),
            Platform::Gb | Platform::Gbc | Platform::GameGear => (160, 144),
            Platform::Nes | Platform::Snes => (256, 224),
            Platform::Genesis => (320, 224),
            #[cfg(feature = "nds")]
            Platform::Nds => (256, 192),
        }
    }

    /// The systems Cart adds to slot. One fixed core plays each of them, their picture arrives at
    /// its own size, and it is shown at the shape of the screen it was made for.
    pub fn added(self) -> bool {
        matches!(
            self,
            Platform::Nes | Platform::Snes | Platform::Genesis | Platform::GameGear
        )
    }

    /// Whether the console's cartridges had a different shape in different parts of the world.
    pub fn regional(self) -> bool {
        self.added() && self != Platform::GameGear
    }

    /// Whether the console was played on a television rather than its own LCD.
    pub fn on_tv(self) -> bool {
        self.added() && self != Platform::GameGear
    }

    /// Whether the console's own pad has L and R, so the game gets them instead of slot.
    pub fn has_shoulders(self) -> bool {
        !matches!(
            self,
            Platform::Gb | Platform::Gbc | Platform::Nes | Platform::GameGear
        )
    }

    /// Whether the game reads X and Y itself. On the others they are turbo A and B.
    pub fn has_xy(self) -> bool {
        matches!(self, Platform::Snes | Platform::Genesis)
    }

    pub fn accepts(self, path: &Path) -> bool {
        path.extension()
            .and_then(|e| e.to_str())
            .is_some_and(|ext| {
                self.extensions()
                    .iter()
                    .any(|k| ext.eq_ignore_ascii_case(k))
            })
    }
}

fn sega(path: &Path) -> bool {
    use std::io::{Read, Seek, SeekFrom};
    let mut mark = [0; 4];
    std::fs::File::open(path)
        .and_then(|mut f| {
            f.seek(SeekFrom::Start(0x100))?;
            f.read_exact(&mut mark)
        })
        .is_ok_and(|()| &mark == b"SEGA")
}
