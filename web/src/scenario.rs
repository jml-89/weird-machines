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
                    blurb: "A VENDOR THAT GIVES YOUR MONEY BACK. PUT COINS IN. GET MORE OUT.",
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
    /// proved.
    pub fn restart(&mut self) {
        match self {
            Scenario::Clockwork { session, view } => {
                session.reset();
                *view = View::new(session.level());
            }
            Scenario::Computer { session, view } => {
                session.reset();
                *view = Console::new(session.program());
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
            _ => self.restart(),
        }
    }

    fn computer(&mut self, action: console::Action) {
        match (action, &mut *self) {
            (console::Action::Press(button), Scenario::Computer { session, view }) => {
                view.enqueue(session.press(button));
            }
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

    /// What was proved at a machine is still on its card after a restart.
    #[test]
    fn a_restart_clears_the_tape_and_keeps_what_was_proved() {
        for (i, keys) in [(0, "SCK"), (1, "11100G")] {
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
