//! Finds cart art for the systems Cart adds. Slot's own art server only knows Game Boy games, so
//! these are scans of the cartridges' own labels, from ScreenScraper by way of the floppy-art
//! repository, and where there is none, box art from the libretro-thumbnails repositories. Both are
//! found through a table built into the program (`tools/added_art/index.py` writes it).

use std::io::Read;
use std::sync::OnceLock;

use slot_store::Platform;

use super::index::Entry;

const TABLE: &[u8] = include_bytes!("added.tsv.gz");
const HOST: &str = "https://raw.githubusercontent.com/libretro-thumbnails/";

/// Pinned like the rest.
const LABELS: &str =
    "https://raw.githubusercontent.com/Mikasway/floppy-art/478160a5413587ae493a04966f0ce75c679a4371/files/";

/// Pinned, so the names in the table keep naming the same pictures.
fn repo(platform: Platform) -> Option<&'static str> {
    match platform {
        Platform::Nes => Some(
            "Nintendo_-_Nintendo_Entertainment_System/ba2b08d0c78553e54ec3893bea3eee21ce6998e9",
        ),
        Platform::Snes => Some(
            "Nintendo_-_Super_Nintendo_Entertainment_System/587755a2d5f9e7d9302b8c3527a74accd5b1efcc",
        ),
        Platform::Genesis => {
            Some("Sega_-_Mega_Drive_-_Genesis/dccb287734e209218e0af38390088a354857cc00")
        }
        Platform::GameGear => Some("Sega_-_Game_Gear/0bc4523473fc1fd97ebd90349dd1342337c5e111"),
        _ => None,
    }
}

fn table() -> &'static str {
    static TEXT: OnceLock<String> = OnceLock::new();
    TEXT.get_or_init(|| {
        let mut text = String::new();
        let _ = flate2::read::GzDecoder::new(TABLE).read_to_string(&mut text);
        text
    })
}

struct Row<'a> {
    name: &'a str,
    boxed: &'a str,
    logo: &'a str,
    crcs: &'a str,
    label: &'a str,
}

fn rows(platform: Platform) -> impl Iterator<Item = Row<'static>> {
    table().lines().filter_map(move |line| {
        let mut f = line.split('\t');
        (f.next()? == platform.dir_name()).then_some(())?;
        Some(Row {
            name: f.next()?,
            boxed: f.next()?,
            logo: f.next()?,
            crcs: f.next()?,
            label: f.next()?,
        })
    })
}

/// The art for a game: by its checksum, then by its file's exact name, then by its title alone.
pub fn find(platform: Platform, crc: u32, stem: &str) -> Option<Entry> {
    let repo = repo(platform)?;
    let crc = format!("{crc:08x}");
    let title = title(stem);
    let row = rows(platform)
        .find(|r| r.crcs.split(' ').any(|c| c == crc))
        .or_else(|| rows(platform).find(|r| !stem.is_empty() && r.name == stem))
        .or_else(|| {
            rows(platform)
                .filter(|r| !title.is_empty() && self::title(r.name) == title)
                .min_by_key(|r| rank(r))
        })?;
    let url = |folder: &str, picture: &str| {
        let picture = match picture {
            "" => return None,
            "=" => row.name,
            other => other,
        };
        Some(format!("{HOST}{repo}/{folder}/{}.png", escaped(picture)))
    };
    let boxed = url("Named_Boxarts", row.boxed);
    let label =
        (!row.label.is_empty()).then(|| format!("{LABELS}{}/{}.webp", &row.label[..2], row.label));
    Some(Entry {
        real: label.or_else(|| boxed.clone()),
        logo: url("Named_Logos", row.logo),
        boxed,
        look: None,
    })
}

/// Lower is the likelier release: American, finished, and with both pictures.
fn rank(r: &Row) -> (bool, bool, u8, usize) {
    let has = |tag: &str| r.name.contains(tag);
    let region = match () {
        _ if has("USA") => 0,
        _ if has("World") => 1,
        _ if has("Europe") => 2,
        _ => 3,
    };
    let unfinished = ["(Beta", "(Proto", "(Demo", "(Sample", "(Pirate", "(Unl"];
    (
        unfinished.iter().any(|t| has(t)),
        r.boxed.is_empty() || r.logo.is_empty(),
        region,
        r.name.len(),
    )
}

/// A name cut down to what two people would both type: no tags, no article, no punctuation.
fn title(name: &str) -> String {
    let mut plain = String::new();
    let mut depth = 0;
    for c in name.chars() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            _ if depth <= 0 => plain.push(c),
            _ => {}
        }
    }
    let plain = plain.to_lowercase().replace('&', " and ").replace('_', " ");
    // "Legend of Zelda, The - A Link to the Past" and "The Legend of Zelda: A Link to the Past".
    let plain = plain.replace(", the", " ");
    let words = plain
        .split(|c: char| !c.is_alphanumeric() && c != '\'')
        .filter(|w| !w.is_empty());
    let mut out: String = words
        .enumerate()
        .filter(|(i, w)| !(*i == 0 && *w == "the"))
        .map(|(_, w)| w.replace('\'', ""))
        .collect();
    out.shrink_to_fit();
    out
}

fn escaped(name: &str) -> String {
    let mut out = String::new();
    for b in name.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_game_is_found_by_its_checksum_whatever_the_file_is_called() {
        let e = find(Platform::Snes, 0xB19E_D489, "smw").unwrap();
        assert_eq!(
            e.boxed.unwrap(),
            format!(
                "{HOST}Nintendo_-_Super_Nintendo_Entertainment_System/587755a2d5f9e7d9302b8c3527a74accd5b1efcc/Named_Boxarts/Super%20Mario%20World%20%28USA%29.png"
            )
        );
        assert!(e.logo.is_some());
    }

    #[test]
    fn a_game_is_found_by_a_name_people_type() {
        for (platform, stem, want) in [
            (
                Platform::Nes,
                "Super Mario Bros. 3",
                "Super%20Mario%20Bros.%203%20%28USA%29",
            ),
            (
                Platform::Nes,
                "The Legend of Zelda",
                "Legend%20of%20Zelda%2C%20The%20%28USA%29",
            ),
            (Platform::Snes, "Zelda - A Link to the Past", ""),
            (
                Platform::Snes,
                "The Legend of Zelda - A Link to the Past",
                "Legend%20of%20Zelda%2C%20The%20-%20A%20Link%20to%20the%20Past%20%28USA%29",
            ),
            (
                Platform::Genesis,
                "Streets of Rage 2",
                "Streets%20of%20Rage%202%20%28USA%29",
            ),
            (
                Platform::GameGear,
                "columns",
                "Columns%20%28USA%2C%20Europe%2C%20Brazil%29%20%28En%29",
            ),
        ] {
            let found = find(platform, 0, stem)
                .and_then(|e| e.boxed)
                .unwrap_or_default();
            match want {
                "" => assert_eq!(found, "", "{stem}"),
                _ => assert!(found.ends_with(&format!("/{want}.png")), "{stem}: {found}"),
            }
        }
    }

    #[test]
    fn the_wrong_system_and_an_unknown_game_find_nothing() {
        assert!(find(Platform::Gba, 0xB19E_D489, "Super Mario World (USA)").is_none());
        assert!(find(Platform::Genesis, 0, "Super Metroid").is_none());
        assert!(find(Platform::Nes, 0, "").is_none());
        assert!(find(Platform::Nes, 0, "(USA)").is_none());
    }
}
