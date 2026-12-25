#![cfg(any(target_os = "macos", target_os = "linux"))]

//! The systems Cart adds, played through the whole app on their real cores. The games are not in
//! the repository: point `CART_TEST_GAMES` at a folder holding `NES/`, `SNES/`, `GENESIS/` and
//! `GG/` with one or more games each. Without it, or without the cores in `vendor/`, these skip.

mod common;

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use common::{clocked, core_lock, repo_root};
use slot::app::Phase;
use slot::frontend::Frontend;
use slot_gfx::{Compositor, HeadlessSurface, OUT_H, OUT_W};
use slot_input::{Btn, InputSource, Millis, RawEvent};
use slot_power::SimPlatform;
use slot_store::{Core, Platform};

struct Script(VecDeque<Vec<RawEvent>>);

impl InputSource for Script {
    fn poll(&mut self, _now: Millis) -> Vec<RawEvent> {
        self.0.pop_front().unwrap_or_default()
    }
}

fn write_png(name: &str, rgba: &[u8]) {
    let Ok(dir) = std::env::var("SCRATCH_PNG_DIR") else {
        return;
    };
    let file = std::fs::File::create(format!("{dir}/{name}.png")).expect("create png");
    let mut e = png::Encoder::new(std::io::BufWriter::new(file), OUT_W, OUT_H);
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    e.write_header()
        .expect("png header")
        .write_image_data(rgba)
        .expect("png data");
}

/// Below the toast line, so a message over a black picture does not count as a picture.
fn lit(px: &[u8], xs: std::ops::Range<usize>) -> usize {
    (48..OUT_H as usize)
        .flat_map(|y| xs.clone().map(move |x| (y * OUT_W as usize + x) * 4))
        .filter(|o| px[*o..*o + 3].iter().any(|c| *c > 8))
        .count()
}

fn games(platform: Platform) -> Vec<PathBuf> {
    let Some(dir) = std::env::var_os("CART_TEST_GAMES") else {
        return Vec::new();
    };
    let mut found: Vec<PathBuf> = std::fs::read_dir(Path::new(&dir).join(platform.dir_name()))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| platform.accepts(p))
        .collect();
    found.sort();
    found
}

struct Rig {
    front: Frontend,
    input: Script,
}

impl Rig {
    fn run(&mut self, secs: f32) {
        let until = Instant::now() + Duration::from_secs_f32(secs);
        while Instant::now() < until {
            self.front.advance(&mut self.input);
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    fn press(&mut self, btns: &[Btn]) {
        self.input
            .0
            .push_back(btns.iter().map(|b| RawEvent::Down(*b)).collect());
        self.run(0.1);
        self.input
            .0
            .push_back(btns.iter().rev().map(|b| RawEvent::Up(*b)).collect());
        self.run(0.1);
    }

    fn shot(&mut self, c: &mut Compositor, name: &str) -> Vec<u8> {
        self.front.compose(c);
        let px = c.read_frame();
        write_png(name, &px);
        px
    }
}

fn play(platform: Platform, core: Core) {
    let _core = core_lock();
    let games = games(platform);
    let file = slot::core::dylib_name(core);
    let dylib = repo_root().join("vendor").join(&file);
    if games.is_empty() || !dylib.exists() {
        eprintln!("no {} game or no {file}, skipping", platform.dir_name());
        return;
    }
    let Ok(surface) = HeadlessSurface::new() else {
        return;
    };
    let Ok(mut c) = Compositor::new(&surface) else {
        return;
    };
    let d = common::tmp_root_with_carts(&[]);
    let name = format!("{}-{}", platform.dir_name().to_lowercase(), core.as_str());
    for game in &games {
        let to = slot_store::games_dir(d.path(), platform).join(game.file_name().unwrap());
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        std::fs::copy(game, &to).expect("copy the game");
        if games.len() == 1 {
            // A card with one game goes straight into it.
            let ext = to.extension().unwrap().to_string_lossy().into_owned();
            std::fs::copy(game, to.with_file_name(format!("Zz.{ext}"))).expect("copy it again");
        }
    }
    std::fs::copy(&dylib, d.path().join("System").join(&file)).expect("plant the core");
    clocked(d.path());

    let mut front = Frontend::boot(Box::new(SimPlatform::at(d.path().to_path_buf())));
    front.upload_faces(&mut c);
    let mut rig = Rig {
        front,
        input: Script(VecDeque::new()),
    };
    for _ in 0..40 {
        rig.run(0.03);
        rig.front.compose(&mut c);
    }
    rig.shot(&mut c, &format!("{name}-shelf"));
    rig.press(&[Btn::Start]);
    assert!(
        rig.front.app().core_picker().is_some(),
        "the cart did not open to change its core"
    );
    for step in 0..12 {
        rig.run(0.05);
        rig.shot(&mut c, &format!("{name}-open{step:02}"));
    }
    if core != Core::pair(platform)[0] {
        rig.press(&[Btn::Right]);
        rig.shot(&mut c, &format!("{name}-hop"));
    }
    rig.run(0.5);
    rig.shot(&mut c, &format!("{name}-picked"));
    rig.press(&[Btn::A]);
    rig.run(1.0);
    assert!(rig.front.app().core_picker().is_none(), "it stayed open");
    rig.press(&[Btn::A]);
    rig.shot(&mut c, &format!("{name}-insert"));
    rig.run(0.35);
    rig.shot(&mut c, &format!("{name}-insert2"));
    rig.run(5.0);
    assert!(matches!(rig.front.app().phase(), Phase::Playing { .. }));
    assert_eq!(rig.front.app().core(), core);
    for _ in 0..3 {
        rig.press(&[Btn::Start]);
        rig.run(1.2);
    }
    let playing = rig.shot(&mut c, &format!("{name}-play"));
    let (w, side) = (OUT_W as usize, (OUT_W as usize - 640) / 2);
    assert!(
        lit(&playing, side..w - side) > 1000,
        "nothing is on the screen"
    );
    assert_eq!(lit(&playing, 0..side), 0, "the left margin is not black");
    assert_eq!(
        lit(&playing, w - side..w),
        0,
        "the right margin is not black"
    );

    rig.press(&[Btn::Select, Btn::R1]);
    rig.run(1.0);
    let states = d.path().join("States").join(platform.dir_name());
    let saved = walk(&states);
    assert!(
        saved
            .iter()
            .any(|p| p.extension().is_some_and(|e| e == "png")),
        "no state was saved: {saved:?}"
    );
    rig.press(&[Btn::Select, Btn::L1]);
    rig.run(0.5);
    let loaded = rig.shot(&mut c, &format!("{name}-loaded"));
    assert!(
        lit(&loaded, side..w - side) > 1000,
        "the picture is gone after loading a state"
    );
    rig.press(&[Btn::Menu]);
    rig.run(0.6);
    rig.shot(&mut c, &format!("{name}-menu"));
}

fn walk(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .flat_map(|e| match e.path().is_dir() {
            true => walk(&e.path()),
            false => vec![e.path()],
        })
        .collect()
}

macro_rules! plays {
    ($($name:ident: $platform:ident on $core:ident;)*) => {
        $(#[test]
        fn $name() {
            play(Platform::$platform, Core::$core);
        })*
    };
}

plays! {
    an_nes_game_plays_from_the_shelf: Nes on Fceumm;
    an_snes_game_plays_from_the_shelf: Snes on Snes9x;
    a_genesis_game_plays_from_the_shelf: Genesis on GenesisPlusGx;
    a_game_gear_game_plays_from_the_shelf: GameGear on GenesisPlusGx;
    an_nes_game_plays_on_its_other_core: Nes on Nestopia;
    an_snes_game_plays_on_its_other_core: Snes on Supafaust;
    a_genesis_game_plays_on_its_other_core: Genesis on PicoDrive;
    a_game_gear_game_plays_on_its_other_core: GameGear on Gearsystem;
}
