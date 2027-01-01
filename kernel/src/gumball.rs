//! The first machine: a gumball vendor with one credit wheel.
//!
//! The designer meant "the knob needs two coins of credit". A pawl can only
//! sense one position, so what got built is "the knob is locked at 0".

use crate::level::{Cost, Goal, Level, Order};
use crate::machine::{
    Dir, Effect, Hopper, HopperId, InputId, Linkage, Machine, Notch, Trigger, Wheel, WheelId,
};

pub const CREDIT: WheelId = WheelId(0);
pub const GLOBE: HopperId = HopperId(0);
pub const COIN: InputId = InputId(0);
pub const KNOB: InputId = InputId(1);

pub const CREDIT_PLACES: u8 = 10;
pub const GLOBE_HOLDS: u32 = 10;
pub const PRICE: u8 = 2;

pub fn level() -> Level {
    Level {
        title: "GUMBALL VENDOR NO. 10",
        manual: &[
            "1. EACH COIN ADVANCES THE CREDIT WHEEL ONE PLACE.",
            "2. THE KNOB WINDS THE WHEEL BACK TWO PLACES AND RELEASES ONE GUMBALL.",
            "3. A PAWL LOCKS THE KNOB WHILE THE WHEEL RESTS AT 0.",
        ],
        orders: vec![Order {
            text: "A GUMBALL COSTS 2 COINS. EMPTYING THE GLOBE COSTS 20.",
            goal: Goal::Empty {
                hopper: GLOBE,
                cost: Cost::Worked(COIN),
                claimed: GLOBE_HOLDS * PRICE as u32,
            },
        }],
        machine: Machine {
            wheels: vec![Wheel {
                name: "CREDIT",
                size: CREDIT_PLACES,
                pos: 0,
            }],
            hoppers: vec![Hopper {
                name: "GLOBE",
                count: GLOBE_HOLDS,
            }],
            chutes: vec![],
            kinds: vec![],
            inputs: vec!["COIN", "KNOB"],
            linkages: vec![
                Linkage {
                    trigger: Trigger::Input(COIN),
                    pawls: vec![],
                    effects: vec![Effect::Nudge {
                        wheel: CREDIT,
                        dir: Dir::Forward,
                        clicks: 1,
                    }],
                },
                Linkage {
                    trigger: Trigger::Input(KNOB),
                    pawls: vec![Notch {
                        wheel: CREDIT,
                        at: 0,
                    }],
                    effects: vec![
                        Effect::Nudge {
                            wheel: CREDIT,
                            dir: Dir::Back,
                            clicks: PRICE,
                        },
                        Effect::Release { hopper: GLOBE },
                    ],
                },
            ],
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::{cheapest, Session, Verdict};
    use crate::machine::Event;

    fn credit(s: &Session) -> u8 {
        s.machine().wheel(CREDIT).pos
    }

    fn globe(s: &Session) -> u32 {
        s.machine().hopper(GLOBE).count
    }

    #[test]
    fn two_coins_buy_one_gumball() {
        let mut s = Session::new(level());
        s.press(COIN);
        s.press(COIN);
        assert_eq!(credit(&s), 2);
        let events = s.press(KNOB);
        assert_eq!((credit(&s), globe(&s)), (0, 9));
        assert!(events.contains(&Event::Drop {
            hopper: GLOBE,
            remaining: 9
        }));
        assert!(!events.iter().any(|e| matches!(e, Event::Wrap { .. })));
    }

    #[test]
    fn the_pawl_locks_the_knob_at_zero() {
        let mut s = Session::new(level());
        let events = s.press(KNOB);
        assert_eq!((credit(&s), globe(&s)), (0, 10));
        assert_eq!(
            events,
            vec![
                Event::Input { input: KNOB },
                Event::Blocked {
                    notch: Notch {
                        wheel: CREDIT,
                        at: 0
                    }
                },
            ]
        );
    }

    #[test]
    fn paying_in_full_upholds_the_manual() {
        let mut s = Session::new(level());
        for _ in 0..GLOBE_HOLDS {
            s.press(COIN);
            s.press(COIN);
            assert_eq!(s.press(KNOB).len(), 4); // input, two clicks, a drop
        }
        assert_eq!(s.verdict(0), Verdict::Upheld { cost: 20 });
    }

    #[test]
    fn one_coin_winds_the_wheel_past_the_pawl() {
        let mut s = Session::new(level());
        s.press(COIN);
        let events = s.press(KNOB);
        assert_eq!((credit(&s), globe(&s)), (9, 9));
        assert!(events.contains(&Event::Wrap {
            wheel: CREDIT,
            dir: Dir::Back
        }));
    }

    #[test]
    fn one_coin_empties_the_globe() {
        let mut s = Session::new(level());
        s.press(COIN);
        let mut seen = Vec::new();
        for _ in 0..GLOBE_HOLDS {
            assert_eq!(s.verdict(0), Verdict::Open);
            s.press(KNOB);
            seen.push(credit(&s));
        }
        // Odd credit stays odd: the wheel never rests where the pawl can feel it.
        assert_eq!(seen, [9, 7, 5, 3, 1, 9, 7, 5, 3, 1]);
        assert_eq!(globe(&s), 0);
        assert_eq!(s.verdict(0), Verdict::Falsified { cost: 1 });
    }

    #[test]
    fn a_broken_guarantee_stays_broken() {
        let mut s = Session::new(level());
        s.press(COIN);
        for _ in 0..GLOBE_HOLDS {
            s.press(KNOB);
        }
        // Coins fed to an empty machine are spent, but they buy nothing back.
        for _ in 0..30 {
            s.press(COIN);
            assert_eq!(s.verdict(0), Verdict::Falsified { cost: 1 });
        }
        assert_eq!(s.presses(COIN), 31);
        s.reset();
        assert_eq!(s.verdict(0), Verdict::Open);
    }

    #[test]
    fn one_coin_is_the_least() {
        let (cost, tape) = cheapest(&level(), 0).expect("the globe can be emptied");
        assert_eq!((cost, tape.len()), (1, 11));
    }

    #[test]
    fn an_empty_globe_still_takes_credit() {
        let mut s = Session::new(level());
        s.press(COIN);
        for _ in 0..GLOBE_HOLDS {
            s.press(KNOB);
        }
        let events = s.press(KNOB);
        assert_eq!(credit(&s), 9);
        assert_eq!(events.last(), Some(&Event::Empty { hopper: GLOBE }));
    }

    #[test]
    fn a_tenth_coin_wraps_credit_away() {
        let mut s = Session::new(level());
        for _ in 0..10 {
            s.press(COIN);
        }
        assert_eq!(credit(&s), 0);
    }

    #[test]
    fn reset_restores_the_machine_and_clears_the_tape() {
        let mut s = Session::new(level());
        s.press(COIN);
        s.press(KNOB);
        s.reset();
        assert_eq!((credit(&s), globe(&s)), (0, 10));
        assert!(s.tape().is_empty());
        assert_eq!(s.presses(COIN), 0);
    }
}
