//! One scenario: a sitting at a machine, and the view that shows it. There
//! are two kinds, the clockwork and the computer, each with an engine and a
//! view of its own; this is where the rest of the web crate stops caring
//! which it has.

use wm_computer as computer;
use wm_kernel as clockwork;

use crate::audio::Audio;
use crate::console::{self, Console};
use crate::gfx::{rgb, Gfx, Rgba};
use crate::menu::Card;
use crate::view::{self, View};

pub enum Scenario {
    Clockwork {
        session: clockwork::Session,
        view: View,
    },
    Computer {
        session: computer::Session,
        view: Console,
    },
}

impl Scenario {
    /// Every scenario there is, in the order the menu lists them. What has
    /// been proved at one is kept while the player is at another.
    pub fn all() -> Vec<Scenario> {
        let clockwork = clockwork::levels().into_iter().map(|level| {
            let view = View::new(&level);
            let session = clockwork::Session::new(level);
            Scenario::Clockwork { session, view }
        });
        let computer = computer::programs().into_iter().map(|program| {
            let view = Console::new(&program);
            let session = computer::Session::new(program);
            Scenario::Computer { session, view }
        });
        clockwork.chain(computer).collect()
    }

    pub fn card(&self) -> Card<'_> {
        let proved =
            |of: usize, proof: &dyn Fn(usize) -> bool| (0..of).filter(|&i| proof(i)).count();
        match self {
            Scenario::Clockwork { session, .. } => {
                let of = session.level().orders.len();
                Card {
                    title: session.level().title,
                    kind: "CLOCKWORK",
                    blurb: session.level().blurb,
                    done: proved(of, &|i| session.proof(i).is_some()),
                    of,
                }
            }
            Scenario::Computer { session, .. } => {
                let of = session.program().challenges.len();
                Card {
                    title: session.program().title,
                    kind: "COMPUTER",
                    blurb: "TWO CHIPS AND THE BUS BETWEEN THEM. EACH DOES AS ITS RULES SAY.",
                    done: proved(of, &|i| session.proof(i).is_some()),
                    of,
                }
            }
        }
    }

    /// The colour around its stage.
    pub fn ground(&self) -> Rgba {
        match self {
            Scenario::Clockwork { .. } => rgb(0x17150f),
            Scenario::Computer { .. } => rgb(0x0a0e13),
        }
    }

    /// Put the machine back as it was built. What has been proved stays
    /// proved, and the sheet stays the way up it was.
    pub fn restart(&mut self) {
        match self {
            Scenario::Clockwork { session, view } => {
                session.reset();
                let turned = view.turned();
                *view = View::of(session.level(), session.begun());
                view.show(turned);
            }
            Scenario::Computer { session, view } => {
                session.reset();
                let turned = view.turned();
                *view = Console::new(session.program());
                view.show(turned);
            }
        }
    }

    pub fn click(&mut self, x: f32, y: f32) {
        match self {
            Scenario::Clockwork { view, .. } => {
                if let Some(action) = view.hit(x, y) {
                    self.clockwork(action);
                }
            }
            Scenario::Computer { view, .. } => {
                if let Some(action) = view.hit(x, y) {
                    self.computer(action);
                }
            }
        }
    }

    pub fn key(&mut self, key: &str) {
        match self {
            Scenario::Clockwork { view, .. } => {
                if let Some(action) = view.key(key) {
                    self.clockwork(action);
                }
            }
            Scenario::Computer { view, .. } => {
                if let Some(action) = view.key(key) {
                    self.computer(action);
                }
            }
        }
    }

    fn clockwork(&mut self, action: view::Action) {
        match (action, &mut *self) {
            (view::Action::Input(input), Scenario::Clockwork { session, view }) => {
                view.enqueue(session.press(input));
            }
            (view::Action::Turn, Scenario::Clockwork { view, .. }) => view.turn(),
            (view::Action::Watch(start), Scenario::Clockwork { session, view }) => {
                watch(session, view, start);
            }
            (view::Action::WatchNext, Scenario::Clockwork { session, view }) => {
                let next = (session.watched() + 1) % session.level().begins();
                watch(session, view, next);
            }
            _ => self.restart(),
        }
    }

    fn computer(&mut self, action: console::Action) {
        match (action, &mut *self) {
            (console::Action::Press(button), Scenario::Computer { session, view }) => {
                view.enqueue(session.press(button));
            }
            (console::Action::Turn, Scenario::Computer { view, .. }) => view.turn(),
            _ => self.restart(),
        }
    }

    pub fn update(&mut self, dt: f32, audio: &Audio) {
        match self {
            Scenario::Clockwork { session, view } => view.update(dt, audio, session),
            Scenario::Computer { session, view } => view.update(dt, audio, session),
        }
    }

    pub fn draw(&self, g: &mut Gfx) {
        match self {
            Scenario::Clockwork { session, view } => view.draw(g, session),
            Scenario::Computer { session, view } => view.draw(g, session),
        }
    }
}

/// Show the tape so far worked from another of the level's starts: the
/// machine as it was there, and then everything the tape did to it.
fn watch(session: &mut clockwork::Session, view: &mut View, start: usize) {
    session.watch(start);
    let turned = view.turned();
    *view = View::of(session.level(), session.begun());
    view.show(turned);
    view.enqueue(session.replay());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu;

    fn tape(s: &Scenario) -> usize {
        match s {
            Scenario::Clockwork { session, .. } => session.tape().len(),
            Scenario::Computer { session, .. } => session.tape().len(),
        }
    }

    #[test]
    fn there_is_a_card_for_every_machine_of_both_kinds() {
        let all = Scenario::all();
        assert_eq!(
            all.len(),
            clockwork::levels().len() + computer::programs().len()
        );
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
        let turned = |s: &Scenario| match s {
            Scenario::Clockwork { view, .. } => view.turned(),
            Scenario::Computer { view, .. } => view.turned(),
        };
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
        let mut s = Scenario::all().swap_remove(0);
        let watched = |s: &Scenario| match s {
            Scenario::Clockwork { session, .. } => session.watched(),
            Scenario::Computer { .. } => panic!("the first is clockwork"),
        };
        for key in ["c", "k", "f", "f"] {
            s.key(key);
        }
        assert_eq!((watched(&s), tape(&s)), (2, 2));
        let audio = Audio::default();
        for _ in 0..900 {
            s.update(1.0 / 60.0, &audio);
        }
        let Scenario::Clockwork { session, view } = &s else {
            panic!("the first is clockwork")
        };
        // From 2, a coin and a turn of the knob leave 1 and a gumball sold.
        let credit = session.machine().wheels[0].pos;
        assert_eq!((credit, session.out_of_pocket()), (1, 1));
        assert!(!view.turned());
        s.key("t");
        // Find the box for the last start by trying the back of the sheet.
        let (px, py, pw, ph) = crate::paper::PAPER;
        let mut picked = None;
        for y in (py as usize..(py + ph) as usize).step_by(4) {
            for x in (px as usize..(px + pw) as usize).step_by(4) {
                let mut probe = Scenario::all().swap_remove(0);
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
        for (i, keys) in [
            (0, "CK"),
            (1, "CKCK"),
            (2, "CKCK"),
            (3, "SCK"),
            (4, "11100G"),
        ] {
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
