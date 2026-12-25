//! Which games are ROM hacks, and so were only ever sold on a cart by somebody's cousin.

use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use crate::{header_index, label_tags, Cart, Platform};

/// How a hack's cart is made up.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Bootleg {
    /// Plastic in a colour the game never came in.
    Shell,
    /// A real Super Mario World cart with the hack's name on masking tape.
    Tape,
}

/// Words that say what is in a folder, or in the brackets of a file's name.
const HACK_WORDS: &[&str] = &[
    "hack", "hacks", "hacked", "romhack", "romhacks", "bootleg", "bootlegs", "kaizo",
];

/// Whether this game is a hack, by its folder, its name, and the game inside it: a Pokémon or
/// Super Mario World game that goes by some other name. What needs the file read is only known once
/// `read_for_bootleg` has seen it, so this is quick enough to ask on every frame.
pub fn bootleg(cart: &Cart) -> Option<Bootleg> {
    #[cfg(feature = "nds")]
    if cart.platform == Platform::Nds {
        return None;
    }
    let world = cart.platform == Platform::Snes
        && peek_world(&cart.rom).is_some_and(|w| w.game && w.expanded);
    let kaizo = has_word(&cart.stem, &["kaizo"]) || folders(cart).any(|d| has_word(d, &["kaizo"]));
    if world || (kaizo && cart.platform == Platform::Snes) {
        return Some(Bootleg::Tape);
    }
    (kaizo || named_a_hack(cart) || renamed_pokemon(cart)).then_some(Bootleg::Shell)
}

/// Reads what `bootleg` has to know from the game's file, the first time.
pub fn read_for_bootleg(cart: &Cart) {
    match cart.platform {
        Platform::Snes => world(&cart.rom),
        Platform::Gba => drop(header_index::gba_code(&cart.rom)),
        Platform::Gb | Platform::Gbc => drop(header_index::gb_header(&cart.rom)),
        _ => {}
    }
}

/// Whether deaths in this game can be counted by watching its memory. See `World::counts`.
pub fn counts_deaths(cart: &Cart) -> bool {
    read_for_bootleg(cart);
    bootleg(cart) == Some(Bootleg::Tape) && peek_world(&cart.rom).is_some_and(|w| w.counts)
}

fn words(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
}

fn has_word(text: &str, list: &[&str]) -> bool {
    words(text).any(|w| list.contains(&w.as_str()))
}

fn named_a_hack(cart: &Cart) -> bool {
    label_tags(&cart.stem)
        .iter()
        .any(|t| has_word(t, HACK_WORDS))
        || folders(cart).any(|dir| has_word(dir, HACK_WORDS))
}

/// The folders a game is in, up to `Games`.
fn folders(cart: &Cart) -> impl Iterator<Item = &str> {
    let dirs = cart.rom.parent().into_iter().flat_map(Path::iter).rev();
    dirs.filter_map(|dir| dir.to_str())
        .take_while(|dir| !dir.eq_ignore_ascii_case("Games"))
}

const POKEMON_GBA: &[&str] = &["BPR", "BPG", "BPE", "AXV", "AXP"];
const POKEMON_GB: &[&str] = &["POKEMON", "PM_CRYSTAL", "POCKETMON"];

/// The words in the names the Pokémon games were sold under, here and abroad.
const POKEMON_NAMES: &[&str] = &[
    "pokemon",
    "pokémon",
    "pocket",
    "monsters",
    "version",
    "versión",
    "versione",
    "edition",
    "edicion",
    "edición",
    "the",
    "special",
    "pikachu",
    "red",
    "blue",
    "green",
    "yellow",
    "gold",
    "silver",
    "crystal",
    "ruby",
    "sapphire",
    "emerald",
    "fire",
    "leaf",
    "firered",
    "leafgreen",
    "rote",
    "blaue",
    "gelbe",
    "goldene",
    "silberne",
    "kristall",
    "rubin",
    "saphir",
    "smaragd",
    "feuerrote",
    "blattgrüne",
    "blattgruene",
    "rouge",
    "bleue",
    "jaune",
    "or",
    "argent",
    "cristal",
    "rubis",
    "emeraude",
    "émeraude",
    "feu",
    "vert",
    "feuille",
    "roja",
    "rojo",
    "rossa",
    "rosso",
    "azul",
    "blu",
    "amarilla",
    "gialla",
    "oro",
    "plata",
    "argento",
    "cristallo",
    "rubi",
    "rubí",
    "rubino",
    "zafiro",
    "zaffiro",
    "esmeralda",
    "smeraldo",
    "fuego",
    "fuoco",
    "hoja",
    "foglia",
    "verde",
    "aka",
    "ao",
    "midori",
    "kin",
    "gin",
    "rev",
];

fn renamed_pokemon(cart: &Cart) -> bool {
    let pokemon = match cart.platform {
        Platform::Gba => {
            let code = match cart.code.is_empty() {
                false => Some(cart.code.clone()),
                true => header_index::peek_gba_code(&cart.rom),
            };
            code.is_some_and(|c| POKEMON_GBA.iter().any(|p| c.starts_with(p)))
        }
        Platform::Gb | Platform::Gbc => header_index::peek_gb_header(&cart.rom)
            .flatten()
            .is_some_and(|h| POKEMON_GB.iter().any(|p| h.title.starts_with(p))),
        _ => false,
    };
    // A version number says nothing, but a bare number is part of a name.
    let numbered = |w: &str| {
        w.trim_start_matches(['v', 'V'])
            .chars()
            .all(|c| c.is_ascii_digit() || c == '.')
            && (w.starts_with(['v', 'V']) || w.contains('.'))
    };
    let name = crate::clean_label(&cart.stem);
    pokemon
        && name
            .split_whitespace()
            .filter(|w| !numbered(w))
            .flat_map(words)
            .any(|w| !POKEMON_NAMES.contains(&w.as_str()))
}

/// What a Super Nintendo game's file says about it being Super Mario World.
#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
struct World {
    game: bool,
    /// Bigger than the game was sold. Every level editor makes it so.
    expanded: bool,
    /// The game's own death routine is there, still marks a death the same way, and does so in the
    /// console's work RAM. A hack for the SA-1 chip keeps it in the chip's own, which cannot be read.
    counts: bool,
}

const COPIER_HEADER: u64 = 512;
const SOLD_BYTES: u64 = 512 * 1024;
const TITLE: usize = 0x7fc0;
const MAP_MODE: usize = 0x7fd5;
const SA1_MAP: u8 = 0x23;
/// `LDA #$09 : STA $71 : STZ $140D` at $00F614, in the routine that kills Mario. The `STZ` goes to
/// another address in a hack for the SA-1.
const KILL_AT: usize = 0x7614;
const KILL: [u8; 7] = [0xa9, 0x09, 0x85, 0x71, 0x9c, 0x0d, 0x14];

fn read_world(rom: &Path) -> Option<World> {
    let mut file = std::fs::File::open(rom).ok()?;
    let len = file.metadata().ok()?.len();
    let copied = if len % 1024 == COPIER_HEADER {
        COPIER_HEADER
    } else {
        0
    };
    file.seek(SeekFrom::Start(copied)).ok()?;
    let mut bank = vec![0; 0x8000];
    file.read_exact(&mut bank).ok()?;
    let kills = bank[KILL_AT..].starts_with(&KILL);
    Some(World {
        game: kills || bank[TITLE..].starts_with(b"SUPER MARIOWORLD"),
        expanded: len - copied > SOLD_BYTES,
        counts: kills && bank[MAP_MODE] != SA1_MAP,
    })
}

fn worlds() -> &'static Mutex<HashMap<PathBuf, World>> {
    static WORLDS: OnceLock<Mutex<HashMap<PathBuf, World>>> = OnceLock::new();
    WORLDS.get_or_init(Mutex::default)
}

fn peek_world(rom: &Path) -> Option<World> {
    let worlds = worlds().lock().unwrap_or_else(|e| e.into_inner());
    worlds.get(rom).copied()
}

fn world(rom: &Path) {
    if peek_world(rom).is_some() {
        return;
    }
    let read = read_world(rom).unwrap_or_default();
    let mut worlds = worlds().lock().unwrap_or_else(|e| e.into_inner());
    worlds.insert(rom.to_path_buf(), read);
}
