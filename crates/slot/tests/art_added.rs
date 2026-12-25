//! Art for the systems Cart adds, from the table built into the program.

use std::collections::HashMap;
use std::sync::Mutex;

use slot::art::index::ArtIndex;
use slot::art::jobs::{fetch_missing_with, ArtEvent};
use slot::art::make::{box_label, Kind};
use slot::art::rom::rom_crc;
use slot::update::UpdateFail;
use slot_store::Platform;

const ADDED: [(Platform, &str, &str); 4] = [
    (Platform::Nes, "nes", "Kirby's Adventure"),
    (Platform::Snes, "sfc", "Super Mario World"),
    (Platform::Genesis, "md", "Streets of Rage 2"),
    (Platform::GameGear, "gg", "Columns"),
];

fn encode(w: u32, h: u32, at: impl Fn(u32, u32) -> [u8; 4]) -> Vec<u8> {
    let rgba: Vec<u8> = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .flat_map(|(x, y)| at(x, y))
        .collect();
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, w, h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().unwrap().write_image_data(&rgba).unwrap();
    out
}

/// A tall box with a red title across its top fifth.
fn boxart() -> Vec<u8> {
    encode(350, 500, |_, y| match y < 100 {
        true => [220, 0, 0, 255],
        false => [0, 0, 220, 255],
    })
}

/// The same on a wide box, which is what American Super Nintendo games came in.
fn wide_boxart() -> Vec<u8> {
    encode(500, 350, |_, y| match y < 70 {
        true => [220, 0, 0, 255],
        false => [0, 0, 220, 255],
    })
}

fn green_logo() -> Vec<u8> {
    encode(200, 60, |_, _| [0, 255, 0, 255])
}

fn pixels(png: &[u8]) -> (Vec<u8>, u32, u32) {
    slot_ui::decode_png_bytes(png).unwrap()
}

fn share(png: &[u8], is: impl Fn(&[u8]) -> bool) -> f32 {
    let (px, w, h) = pixels(png);
    px.chunks_exact(4).filter(|p| is(p)).count() as f32 / (w * h) as f32
}

#[test]
fn every_added_system_gets_a_label_its_own_size() {
    for (platform, ext, name) in ADDED {
        let d = tempfile::tempdir().unwrap();
        let games = slot_store::games_dir(d.path(), platform);
        std::fs::create_dir_all(&games).unwrap();
        std::fs::write(games.join(format!("{name}.{ext}")), name).unwrap();
        let asked = Mutex::new(Vec::new());
        let fetch = |url: &str| {
            asked.lock().unwrap().push(url.to_string());
            match () {
                _ if url.contains("/Named_Boxarts/") => Ok(boxart()),
                _ if url.contains("/Named_Logos/") => Ok(green_logo()),
                _ => Err(UpdateFail::Download),
            }
        };
        let mut done = None;
        fetch_missing_with(
            d.path(),
            Kind::Real,
            &ArtIndex::default(),
            &fetch,
            &|| false,
            &mut |e| {
                if let ArtEvent::Done { landed, .. } = e {
                    done = Some(landed);
                }
            },
        );
        let asked = asked.into_inner().unwrap();
        assert_eq!(done, Some(1), "{platform:?} {asked:?}");
        assert!(
            asked.iter().all(|u| [
                "https://raw.githubusercontent.com/libretro-thumbnails/",
                "https://raw.githubusercontent.com/Mikasway/floppy-art/",
            ]
            .iter()
            .any(|host| u.starts_with(host))),
            "{asked:?}"
        );
        let label = std::fs::read(
            d.path()
                .join("Labels")
                .join(platform.dir_name())
                .join(format!("{name}.png")),
        )
        .unwrap();
        let (_, w, h) = pixels(&label);
        assert_eq!((w, h), slot_ui::house_label::size(platform));
    }
}

/// A scan of the cartridge's own label is the label, and takes the place of an old crop of the box.
#[test]
fn a_scan_of_the_real_label_comes_before_the_box() {
    let d = tempfile::tempdir().unwrap();
    let games = slot_store::games_dir(d.path(), Platform::Snes);
    std::fs::create_dir_all(&games).unwrap();
    std::fs::write(games.join("Super Mario World.sfc"), "rom").unwrap();
    let (w, h) = slot_ui::house_label::size(Platform::Snes);
    let scan = encode(w / 2, h / 2, |_, _| [250, 250, 0, 255]);
    let fetch = |url: &str| match url.contains("/floppy-art/") {
        true => Ok(scan.clone()),
        false => Ok(boxart()),
    };
    fetch_missing_with(
        d.path(),
        Kind::Real,
        &ArtIndex::default(),
        &fetch,
        &|| false,
        &mut |_| (),
    );
    let label = std::fs::read(d.path().join("Labels/SNES/Super Mario World.png")).unwrap();
    assert!(share(&label, |p| p[0] > 200 && p[1] > 200 && p[2] < 40) > 0.99);
}

#[test]
fn a_crop_of_a_box_keeps_the_title() {
    for (platform, art, aspect) in [
        (Platform::Nes, boxart(), 0.7),
        (Platform::Snes, wide_boxart(), 500.0 / 350.0),
        (Platform::Genesis, boxart(), 0.7),
    ] {
        let label = box_label(&art, Some(&green_logo()), platform).unwrap();
        let title = share(&label, |p| p[0] > 200 && p[2] < 20);
        let (_, w, h) = pixels(&label);
        // A label taller than the box loses its sides, and the title keeps its share.
        let whole = 0.2 * ((w as f32 / h as f32) / aspect).max(1.0);
        assert!((title - whole).abs() < 0.02, "{platform:?} {title} {whole}");
        assert_eq!(
            share(&label, |p| p[1] > 100),
            0.0,
            "{platform:?} has a logo"
        );
    }
}

#[test]
fn a_game_gear_label_shows_the_logo_or_else_the_whole_box() {
    let with = box_label(&boxart(), Some(&green_logo()), Platform::GameGear).unwrap();
    assert!(share(&with, |p| p[1] > 200) > 0.1, "no logo");
    let without = box_label(&boxart(), None, Platform::GameGear).unwrap();
    let (red, blue) = (
        share(&without, |p| p[0] > 200 && p[2] < 20),
        share(&without, |p| p[2] > 200 && p[0] < 20),
    );
    assert!((blue / red - 4.0).abs() < 0.2, "part of the box is cut off");
}

#[test]
fn a_dump_with_a_copier_header_has_the_games_own_checksum() {
    let d = tempfile::tempdir().unwrap();
    let game: Vec<u8> = (0..64 * 1024u32).map(|i| ((i * 7) >> 3) as u8).collect();
    let want = crc32fast::hash(&game);
    let write = |name: &str, bytes: &[u8]| {
        let p = d.path().join(name);
        std::fs::write(&p, bytes).unwrap();
        rom_crc(&p).unwrap()
    };
    let headed = [vec![0xAA; 512], game.clone()].concat();
    assert_eq!(write("a.sfc", &game), want);
    assert_eq!(write("b.smc", &headed), want);
    assert_ne!(write("c.gba", &headed), want, "only SNES dumps have one");

    let mut smd = vec![0xAA; 512];
    for block in game.chunks(16 * 1024) {
        smd.extend(block.iter().skip(1).step_by(2));
        smd.extend(block.iter().step_by(2));
    }
    assert_eq!(write("d.smd", &smd), want);
}

#[test]
fn the_added_systems_do_not_change_where_game_boy_art_comes_from() {
    let game = vec![1u8; 512];
    let crc = crc32fast::hash(&game);
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(d.path().join("Games/GBA")).unwrap();
    std::fs::write(d.path().join("Games/GBA/A.gba"), &game).unwrap();
    let index =
        ArtIndex::parse(&format!(r#"{{"{crc:08X}":{{"wheel":"GBA/wheel/a.png"}}}}"#)).unwrap();
    let served = HashMap::from([(
        "https://art.slot-cfw.fyi/GBA/wheel/a.png".to_string(),
        green_logo(),
    )]);
    let mut landed = 0;
    fetch_missing_with(
        d.path(),
        Kind::Logo,
        &index,
        &|url| served.get(url).cloned().ok_or(UpdateFail::Download),
        &|| false,
        &mut |e| landed += matches!(e, ArtEvent::Landed { .. }) as usize,
    );
    assert_eq!(landed, 1);
}
