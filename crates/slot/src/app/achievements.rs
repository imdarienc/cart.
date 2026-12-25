//! Signing in to RetroAchievements, hearing what was earned, and turning a cart over to see it.

use std::sync::mpsc::{channel, Receiver};

use slot_input::Action;
use slot_ui::{draw_empty_slot, ease, shelf_cart_shaped, Draw, Spot, TexId, Toast};

use super::{
    App, Btn, KeyboardFor, NetNotice, Phase, QuickRow, UpdateState, SLOT_NAME_ALPHA, TURN_DIM,
};
use crate::cart_turn::CartTurn;
use crate::cheevos::account::Account;
use crate::cheevos::record::Record;
use crate::cheevos::site::{self, SignInFail};
use crate::cheevos::watch::News;

pub(super) const SITE: &str = "RetroAchievements";

impl App {
    pub(super) fn open_sign_in(&mut self) {
        if !self.wifi_up() {
            self.set_update(Some(UpdateState::Notice(NetNotice::NoNetwork)));
            return;
        }
        self.open_keyboard(
            "Username",
            Some(SITE),
            KeyboardFor::AchievementsUser,
            slot_ui::Layout::General,
            "",
        );
    }

    pub(super) fn sign_in(&mut self, user: String, password: String) {
        self.keyboard = None;
        let (tell, heard) = channel();
        let spawned = std::thread::Builder::new()
            .name("slot-sign-in".into())
            .spawn(move || {
                let _ = tell.send(site::sign_in(crate::cheevos::host(), &user, &password));
            });
        if spawned.is_ok() {
            self.signing_in = Some(heard);
            self.set_update(Some(UpdateState::Notice(NetNotice::SigningIn)));
        }
    }

    pub(super) fn sign_out(&mut self) {
        if let Some(root) = &self.root {
            Account::forget(root);
        }
        self.account = None;
        self.first_account_row();
    }

    fn first_account_row(&mut self) {
        if let Phase::QuickMenu { row } = self.phase {
            if row.page() == QuickRow::ACHIEVEMENTS {
                let hidden = self.hidden_rows();
                self.phase = Phase::QuickMenu {
                    row: QuickRow::ACHIEVEMENTS[0].shown(&hidden)[0],
                };
            }
        }
    }

    pub fn account(&self) -> Option<&Account> {
        self.account.as_ref()
    }

    pub fn set_quick_account_faces(&mut self, faces: Option<[(TexId, u32, u32); 2]>) {
        self.quick_account_faces = faces;
    }

    /// What the game that was just started has to say, for as long as it runs.
    pub fn set_achievement_news(&mut self, news: Option<Receiver<News>>) {
        self.achievement_news = news;
    }

    pub(super) fn hear_achievements(&mut self) {
        self.hear_sign_in();
        let news = self.achievement_news.as_ref();
        let news: Vec<News> = news.map_or_else(Vec::new, |n| n.try_iter().collect());
        for one in news {
            match one {
                News::Unlocked(sticker) => self.say_achievement(sticker.title),
                News::Beaten => self.beat_seated(),
                News::SignedOut => {
                    self.sign_out();
                    self.say_achievement(format!("Sign in to {SITE} again"));
                }
            }
        }
    }

    fn hear_sign_in(&mut self) {
        let Some(answer) = self.signing_in.as_ref().and_then(|h| h.try_recv().ok()) else {
            return;
        };
        self.signing_in = None;
        let waiting = matches!(self.update, Some(UpdateState::Notice(NetNotice::SigningIn)));
        let notice = match answer {
            Ok(account) => {
                if let Some(root) = &self.root {
                    let written = account.save(root);
                    if let Err(e) = &written {
                        eprintln!("slot: achievements.conf: {e}");
                    }
                    self.card_writes.wrote("achievements.conf", &written);
                }
                self.account = Some(account);
                self.first_account_row();
                None
            }
            Err(SignInFail::Refused) => Some(NetNotice::SignInRefused),
            Err(SignInFail::Offline) => Some(NetNotice::SignInUnreached),
        };
        // Closed while it was asking, there is nobody to tell.
        if waiting {
            self.set_update(notice.map(UpdateState::Notice));
        }
    }

    fn say_achievement(&mut self, text: String) {
        let generation = self.achievement_said.as_ref().map_or(0, |(g, _)| *g) + 1;
        let now = self.now();
        self.hud.toast_saying(Toast::Achievement, &text, now);
        self.achievement_said = Some((generation, text));
    }

    pub fn achievement_said(&self) -> Option<(u64, &str)> {
        let said = self.achievement_said.as_ref();
        said.map(|(g, text)| (*g, text.as_str()))
    }

    /// Turns the cart in front over to show its stickers.
    pub(super) fn turn_over(&mut self) {
        if self.seated_gift().is_some() {
            return;
        }
        let Some(cart) = self.selected_cart() else {
            return;
        };
        let (platform, stem) = (cart.platform, cart.stem.clone());
        self.find_lock_ons();
        // Sonic & Knuckles also shows what was earned with another cart in its top.
        let pairs = self.lock_ons.iter().map(|l| l.states_stem(&stem));
        let record = self.root.as_ref().and_then(|root| {
            std::iter::once(stem.clone())
                .chain(pairs)
                .filter_map(|name| Record::load(root, platform, &name))
                .reduce(Record::join)
        });
        self.turn = Some(CartTurn::new(platform, stem, record));
        self.shelf_mut().release_hold();
        self.play_held = None;
    }

    /// Whatever moves the shelf or opens the settings puts the cart back first, so that a stray B
    /// is never in the way.
    pub(super) fn turn_aside(&mut self, action: Action) {
        if matches!(
            action,
            Action::PreviousShelf
                | Action::NextShelf
                | Action::PreviousCollection
                | Action::NextCollection
                | Action::GbaDown(Btn::Up | Btn::Down)
                | Action::QuickMenu
        ) {
            self.turn = None;
        }
    }

    pub(super) fn turn_input(&mut self, action: Action) {
        let now = self.now();
        let Some(turn) = &mut self.turn else {
            return;
        };
        match action {
            Action::GbaDown(Btn::A | Btn::B) => turn.turn(now),
            Action::GbaDown(Btn::Left) | Action::ShelfLeft => turn.step(-1, now),
            Action::GbaDown(Btn::Right) | Action::ShelfRight => turn.step(1, now),
            _ => {}
        }
    }

    /// Puts the cart back once it has come round, or when it is no longer the one in front.
    pub(super) fn settle_turn(&mut self) {
        let Some(turn) = &self.turn else {
            return;
        };
        let here = self
            .selected_cart()
            .is_some_and(|c| c.platform == turn.platform && c.stem == turn.stem);
        if turn.finished(self.now()) || !here || !self.on_shelf() {
            self.turn = None;
        }
    }

    /// Whether the cart in front is showing its back, or is on its way there or from there.
    pub fn turned_over(&self) -> bool {
        self.turn.is_some()
    }

    pub fn cart_turn(&self) -> Option<&CartTurn> {
        self.turn.as_ref()
    }

    pub fn set_cart_back(&mut self, tex: TexId, spots: Vec<Spot>) {
        let now = self.now();
        if let Some(turn) = &mut self.turn {
            turn.set_back(tex, spots, now);
        }
    }

    pub fn set_held_sticker(&mut self, index: usize, tex: TexId) {
        if let Some(turn) = &mut self.turn {
            turn.set_held(index, tex);
        }
    }

    pub(super) fn draw_turned(&self, out: &mut Vec<Draw>) {
        let Some(turn) = &self.turn else {
            return;
        };
        let (canvas, now) = (self.canvas(), self.now());
        let open = ease(turn.turned(now));
        let shelf = self.shelf();
        let dim = 1.0 + (TURN_DIM - 1.0) * open;
        shelf.draw_row(canvas, Some(&turn.stem), 0.0, 0.0, dim, out);
        draw_empty_slot(canvas, self.slot_faces, out);
        let (x, scale) = shelf.selected_at(canvas);
        let cart = shelf_cart_shaped(canvas, shelf.selected_shell(), x, scale);
        let pose = turn.pose(now);
        let (w, y) = (cart.w * pose.width, cart.y - pose.lift);
        let x = cart.x + (cart.w - w) / 2.0;
        match turn.back().filter(|_| pose.back) {
            Some(tex) => out.push(Draw::Tex {
                x,
                y,
                w,
                h: cart.h,
                tex,
                alpha: 1.0,
            }),
            None => shelf.draw_cart_at(shelf.index, [x, y, w, cart.h], out),
        }
        if let Some(held) = turn.held(now) {
            // From its place on the cart to a size it can be read at, kept on the screen.
            let zoom = cart.w / slot_ui::cart_box(&shelf.carts[shelf.index]).0 as f32;
            let small = slot_ui::STICKER as f32 / slot_ui::HELD as f32 * zoom;
            let side = (slot_ui::HELD + 2 * slot_ui::HELD_PAD) as f32;
            let side = side * (small + (1.0 - small) * held.up);
            let (cx, cy) = (cart.x + held.spot.x * zoom, cart.y + held.spot.y * zoom);
            out.push(Draw::Tex {
                x: (cx - side / 2.0).clamp(0.0, canvas.w - side),
                y: (cy - side / 2.0).clamp(0.0, slot_ui::slot_name_y(canvas) - side),
                w: side,
                h: side,
                tex: held.tex,
                alpha: 1.0,
            });
        }
        let alpha = SLOT_NAME_ALPHA * open;
        slot_ui::draw_slot_title(canvas, self.shelf_platform, alpha, out);
    }
}
