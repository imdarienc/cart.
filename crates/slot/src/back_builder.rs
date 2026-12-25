use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use slot_store::{Cart, Platform};
use slot_ui::{cart_back, decode_png, CartBack, StickerArt};

use crate::cheevos::record::badge_path;

/// The cart whose back is wanted, and the badges stuck on it, in order.
pub struct BackAsk {
    pub root: Option<PathBuf>,
    pub cart: Cart,
    pub badges: Vec<String>,
    pub seed: u32,
}

pub struct BuiltBack {
    pub platform: Platform,
    pub stem: String,
    pub back: CartBack,
    pub badges: Vec<Option<StickerArt>>,
}

/// Draws the backs of carts away from the thread that draws the screen.
pub struct BackBuilder {
    asks: Sender<BackAsk>,
    built: Receiver<BuiltBack>,
}

impl Default for BackBuilder {
    fn default() -> Self {
        let (asks, inbox) = mpsc::channel::<BackAsk>();
        let (outbox, built) = mpsc::channel();
        let spawned = thread::Builder::new()
            .name("slot-backs".into())
            .spawn(move || {
                while let Ok(ask) = inbox.recv() {
                    if outbox.send(build(ask)).is_err() {
                        return;
                    }
                }
            });
        if let Err(e) = spawned {
            eprintln!("slot: backs: worker thread failed to start: {e}");
        }
        BackBuilder { asks, built }
    }
}

impl BackBuilder {
    pub fn request(&self, ask: BackAsk) {
        let _ = self.asks.send(ask);
    }

    pub fn take(&self) -> Option<BuiltBack> {
        self.built.try_iter().last()
    }
}

fn build(ask: BackAsk) -> BuiltBack {
    let picture = |badge: &String| decode_png(&badge_path(ask.root.as_deref()?, badge)?);
    let badges: Vec<Option<StickerArt>> = ask
        .badges
        .iter()
        .map(|b| picture(b).filter(|(_, w, h)| *w > 0 && *h > 0))
        .collect();
    BuiltBack {
        back: cart_back(&ask.cart, &badges, ask.seed),
        platform: ask.cart.platform,
        stem: ask.cart.stem,
        badges,
    }
}
