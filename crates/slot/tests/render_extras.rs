mod common;

use common::{clocked, tmp_root_with_carts, write_hack_header};
use slot::app::{Dust, Phase};
use slot::frontend::Frontend;
use slot_gfx::{Compositor, HeadlessSurface, OUT_H, OUT_W};
use slot_input::{Action, Btn};
use slot_power::SimPlatform;
use slot_store::{games_dir, read_slot_state, write_slot_state, Platform, Play, Plays};
use tempfile::TempDir;

struct Rig {
    front: Frontend,
    c: Compositor,
    _surface: HeadlessSurface,
    _card: TempDir,
}

/// Three games of each kind on a card, every extra on, and one of them played for months.
fn rig(platform: Platform) -> Option<Rig> {
    let surface = HeadlessSurface::new().ok()?;
    let mut c = Compositor::new(&surface).ok()?;
    let d = tmp_root_with_carts(&[]);
    let old = |deaths| Play {
        seconds: 60 * 3600,
        beaten: true,
        deaths,
    };
    let mut plays = Plays::default();
    match platform {
        Platform::Snes => {
            let kaizo = games_dir(d.path(), platform).join("Kaizo");
            std::fs::create_dir_all(&kaizo).unwrap();
            let mut rom = vec![0u8; 0x10_0000];
            rom[0x7fc0..0x7fd0].copy_from_slice(b"SUPER MARIOWORLD");
            rom[0x7fd5] = 0x20;
            for name in ["Grand Poo World 3", "Invictus", "Quickie World 2"] {
                std::fs::write(kaizo.join(format!("{name}.sfc")), &rom).unwrap();
            }
            *plays.entry(platform, "Grand Poo World 3") = old(1207);
        }
        Platform::Nes => {
            let games = games_dir(d.path(), platform);
            std::fs::create_dir_all(&games).unwrap();
            for name in ["Contra", "Metroid", "Zelda"] {
                std::fs::write(games.join(format!("{name}.nes")), b"NES\x1a\x02\x01").unwrap();
            }
        }
        _ => {
            for name in ["Pokemon Clover", "Pokemon Radical Red", "Pokemon Unbound"] {
                write_hack_header(&d, name, "POKEMON FIRE", "BPRE");
            }
            *plays.entry(platform, "Pokemon Clover") = old(0);
        }
    }
    plays.write(d.path()).unwrap();
    clocked(d.path());
    let mut s = read_slot_state(d.path());
    (s.wear_tear, s.blow_cart) = (true, true);
    write_slot_state(d.path(), &s).unwrap();
    let mut front = Frontend::boot(Box::new(SimPlatform::at(d.path().to_path_buf())));
    front.upload_faces(&mut c);
    let mut r = Rig {
        front,
        c,
        _surface: surface,
        _card: d,
    };
    r.run(1.0);
    Some(r)
}

impl Rig {
    fn run(&mut self, secs: f32) {
        for _ in 0..(secs * 60.0) as usize {
            let app = self.front.app_mut();
            app.update(1.0 / 60.0);
            app.tick_ms(app.now());
        }
        self.front.compose(&mut self.c);
    }

    fn press(&mut self, btn: Btn) {
        self.front.app_mut().apply(Action::GbaDown(btn));
        self.front.app_mut().apply(Action::GbaUp(btn));
    }

    fn shot(&mut self, name: &str) -> Vec<u8> {
        self.front.compose(&mut self.c);
        std::thread::sleep(std::time::Duration::from_millis(60));
        self.front.compose(&mut self.c);
        let px = self.c.read_frame();
        if let Ok(dir) = std::env::var("SCRATCH_PNG_DIR") {
            let file = std::fs::File::create(format!("{dir}/extras-{name}.png")).unwrap();
            let mut e = png::Encoder::new(std::io::BufWriter::new(file), OUT_W, OUT_H);
            e.set_color(png::ColorType::Rgba);
            e.set_depth(png::BitDepth::Eight);
            e.write_header().unwrap().write_image_data(&px).unwrap();
        }
        px
    }
}

fn differing(a: &[u8], b: &[u8]) -> usize {
    let pixels = a.chunks_exact(4).zip(b.chunks_exact(4));
    pixels
        .filter(|(a, b)| a.iter().zip(*b).any(|(a, b)| a.abs_diff(*b) > 24))
        .count()
}

#[test]
fn the_sticker_shows_on_the_cart_as_soon_as_b_is_held_long_enough() {
    for platform in [Platform::Gba, Platform::Snes] {
        let Some(mut r) = rig(platform) else {
            return;
        };
        let name = platform.dir_name().to_lowercase();
        let stuck = r.shot(&format!("{name}-beaten"));
        r.front.app_mut().apply(Action::GbaDown(Btn::B));
        r.run(0.8);
        r.front.app_mut().apply(Action::GbaUp(Btn::B));
        r.run(0.5);
        let peeled = r.shot(&format!("{name}-peeled"));
        assert!(differing(&stuck, &peeled) > 300, "{name}: nothing came off");
    }
}

#[test]
fn a_dusty_cart_garbles_the_screen_and_is_blown_clean() {
    let Some(mut r) = rig(Platform::Nes) else {
        return;
    };
    r.front.app_mut().set_dusty(Some(true));
    r.press(Btn::A);
    r.run(0.3);
    r.shot("nes-going");
    r.run(0.8);
    let garbled = r.shot("nes-stuck");
    let black = garbled
        .chunks_exact(4)
        .filter(|p| p[..3].iter().all(|c| *c < 8))
        .count();
    let all = (OUT_W * OUT_H) as usize;
    assert!((all / 20..all * 3 / 4).contains(&black), "{black} of {all}");
    r.press(Btn::A);
    r.run(1.5);
    let held = r.shot("nes-held");
    r.press(Btn::A);
    r.run(0.12);
    let puff = r.shot("nes-puff");
    assert!(differing(&held, &puff) > 200, "no dust came off");
    assert!(matches!(
        r.front.app().phase(),
        Phase::Dusty {
            step: Dust::Held { puffs: 1 },
            ..
        }
    ));
}

#[test]
fn the_extras_page_draws() {
    let Some(mut r) = rig(Platform::Gba) else {
        return;
    };
    r.front.app_mut().apply(Action::QuickMenu);
    r.run(0.5);
    r.shot("menu");
    r.press(Btn::Down);
    r.press(Btn::A);
    r.run(0.5);
    let first = r.shot("page");
    r.press(Btn::Down);
    r.run(0.5);
    let second = r.shot("page2");
    assert!(differing(&first, &second) > 500);
}
