//! One scenario: a sitting at a machine, and the view that shows it. This is
//! where what the player does is handed to the kernel, and what the kernel
//! says came of it is handed to the view.

use wm_kernel::{levels, Session};

use crate::audio::Audio;
use crate::gfx::Gfx;
use crate::menu::Card;
use crate::view::{Action, View};

pub struct Scenario {
    session: Session,
    view: View,
}

impl Scenario {
    /// Every scenario there is, in the order the menu lists them. What has
    /// been proved at one is kept while the player is at another.
    pub fn all() -> Vec<Scenario> {
        let scenario = |level| {
            let view = View::new(&level);
            let session = Session::new(level);
            Scenario { session, view }
        };
        levels().into_iter().map(scenario).collect()
    }

    pub fn card(&self) -> Card<'_> {
        let level = self.session.level();
        let of = level.orders.len();
        Card {
            title: level.title,
            blurb: level.blurb,
            done: (0..of).filter(|&i| self.session.proof(i).is_some()).count(),
            of,
        }
    }

    /// Put the machine back as it was built. What has been proved stays
    /// proved, and the sheet stays the way up it was.
    pub fn restart(&mut self) {
        self.session.reset();
        self.look();
    }

    /// Show the machine the session says is being looked at, as it stands
    /// before the tape.
    fn look(&mut self) {
        let turned = self.view.turned();
        self.view = View::of(self.session.level(), self.session.begun());
        self.view.show(turned);
    }

    /// Show the tape so far worked from another of the level's starts: the
    /// machine as it was there, and then everything the tape did to it.
    fn watch(&mut self, start: usize) {
        self.session.watch(start);
        self.look();
        self.view.enqueue(self.session.replay());
    }

    pub fn click(&mut self, x: f32, y: f32) {
        if let Some(action) = self.view.hit(x, y) {
            self.act(action);
        }
    }

    pub fn key(&mut self, key: &str) {
        if let Some(action) = self.view.key(key) {
            self.act(action);
        }
    }

    fn act(&mut self, action: Action) {
        match action {
            Action::Input(input) => self.view.enqueue(self.session.press(input)),
            Action::Turn => self.view.turn(),
            Action::Watch(start) => self.watch(start),
            Action::WatchNext => {
                let next = (self.session.watched() + 1) % self.session.level().begins();
                self.watch(next);
            }
            Action::Reset => self.restart(),
        }
    }

    pub fn update(&mut self, dt: f32, audio: &Audio) {
        self.view.update(dt, audio, &self.session);
    }

    pub fn draw(&self, g: &mut Gfx) {
        self.view.draw(g, &self.session);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu;

    fn tape(s: &Scenario) -> usize {
        s.session.tape().len()
    }

    #[test]
    fn there_is_a_card_for_every_machine() {
        let all = Scenario::all();
        assert_eq!(all.len(), levels().len());
        assert!(all.len() <= 9, "a card is picked by one digit");
        let cards: Vec<Card> = all.iter().map(Scenario::card).collect();
        menu::tests::check(&cards);
        assert!(cards.iter().all(|c| c.done == 0));
    }

    /// The way back to the menu is nobody's control.
    #[test]
    fn no_scenario_has_a_control_under_the_way_back() {
        let (x, y, w, h) = menu::BACK;
        for mut s in Scenario::all() {
            for (dx, dy) in [(1.0, 1.0), (w / 2.0, h / 2.0), (w - 1.0, h - 1.0)] {
                s.click(x + dx, y + dy);
            }
            s.key("m");
            s.key("Escape");
            assert_eq!(tape(&s), 0, "{}", s.card().title);
        }
    }

    /// The sheet is turned over by its key and by its button, it is nobody's
    /// input, and a restart leaves it the way up it was.
    #[test]
    fn the_sheet_turns_over_and_stays_turned() {
        let turned = |s: &Scenario| s.view.turned();
        let (x, y, ..) = crate::paper::TURN;
        for mut s in Scenario::all() {
            assert!(!turned(&s));
            s.key("t");
            assert!(turned(&s));
            s.key("r");
            assert!(turned(&s));
            s.click(x + 5.0, y + 5.0);
            assert!(!turned(&s));
            assert_eq!(tape(&s), 0, "{}", s.card().title);
        }
    }

    /// Picking a start, by its box on the back of the sheet or by the key,
    /// shows the tape so far worked from there. The tape is kept, and so is
    /// the start when the machine is reset.
    #[test]
    fn another_start_is_picked_and_the_tape_is_played_again_from_it() {
        let mut s = Scenario::all().swap_remove(1);
        let watched = |s: &Scenario| s.session.watched();
        for key in ["c", "k", "f", "f"] {
            s.key(key);
        }
        assert_eq!((watched(&s), tape(&s)), (2, 2));
        let audio = Audio::default();
        for _ in 0..900 {
            s.update(1.0 / 60.0, &audio);
        }
        // From 2, sold out, a coin and a turn of the knob leave 3, and the
        // coin back in the escrow.
        let machine = s.session.machine();
        assert_eq!(
            (machine.wheels[0].pos, machine.chutes[0].holds.len()),
            (3, 1)
        );
        assert!(!s.view.turned());
        s.key("t");
        // Find the box for the last start by trying the back of the sheet.
        let (px, py, pw, ph) = crate::paper::PAPER;
        let mut picked = None;
        for y in (py as usize..(py + ph) as usize).step_by(4) {
            for x in (px as usize..(px + pw) as usize).step_by(4) {
                let mut probe = Scenario::all().swap_remove(1);
                probe.key("t");
                probe.click(x as f32, y as f32);
                if watched(&probe) == 5 {
                    picked = Some((x as f32, y as f32));
                }
            }
        }
        let (x, y) = picked.expect("a box for the last start");
        s.click(x, y);
        assert_eq!((watched(&s), tape(&s)), (5, 2));
        s.key("r");
        assert_eq!((watched(&s), tape(&s)), (5, 0));
        s.key("f");
        assert_eq!(watched(&s), 0);
    }

    /// What was proved at a machine is still on its card after a restart.
    #[test]
    fn a_restart_clears_the_tape_and_keeps_what_was_proved() {
        for (i, keys) in [(0, "CKCK"), (1, "CKCK")] {
            let mut s = Scenario::all().swap_remove(i);
            for key in keys.chars() {
                s.key(&key.to_string());
            }
            assert_eq!(tape(&s), keys.len(), "{keys}");
            let done = s.card().done;
            assert!(done > 0, "{keys} proves nothing");
            s.key("r");
            assert_eq!((tape(&s), s.card().done), (0, done), "{keys}");
        }
    }
}
