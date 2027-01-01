//! The second machine: the gumball vendor with both of No. 10's faults mended.
//!
//! No. 10 let its wheel be wound back past 0, and let a tenth coin wrap the
//! credit away. No. 11 answers the first with a second pawl at 9, where a wheel
//! wound back past 0 comes to rest, and the second with a tens wheel to catch
//! the carry. Each mend is sound alone. Together: a wheel resting at 9 is one
//! coin from coming round, and the carry cannot tell a debt being paid from
//! ten coins going in.

use crate::level::{Cost, Goal, Level, Order};
use crate::machine::{
    Dir, Effect, Hopper, HopperId, InputId, Linkage, Machine, Notch, Trigger, Wheel, WheelId,
};

pub const UNITS: WheelId = WheelId(0);
pub const TENS: WheelId = WheelId(1);
pub const GLOBE: HopperId = HopperId(0);
pub const COIN: InputId = InputId(0);
pub const KNOB: InputId = InputId(1);
pub const LEVER: InputId = InputId(2);

pub const PLACES: u8 = 10;
pub const GLOBE_HOLDS: u32 = 12;
pub const PRICE: u8 = 2;
/// What the lever releases for one place of the tens wheel.
pub const HANDFUL: usize = 5;

pub fn level() -> Level {
    let mut lever = vec![Effect::Nudge {
        wheel: TENS,
        dir: Dir::Back,
        clicks: 1,
    }];
    lever.extend([Effect::Release { hopper: GLOBE }; HANDFUL]);

    Level {
        title: "GUMBALL VENDOR NO. 11",
        manual: &[
            "1. EACH COIN ADVANCES THE UNITS WHEEL ONE PLACE.",
            "2. COMING ROUND PAST 9 TO 0, UNITS CARRIES ONE PLACE TO THE TENS WHEEL.",
            "3. THE KNOB WINDS UNITS BACK TWO PLACES AND RELEASES ONE GUMBALL.",
            "4. PAWLS LOCK THE KNOB WHILE UNITS RESTS AT 0, AND AT 9, WHERE A WHEEL WOUND BACK PAST 0 COMES TO REST.",
            "5. THE LEVER WINDS TENS BACK ONE PLACE AND RELEASES FIVE GUMBALLS. A PAWL LOCKS IT WHILE TENS RESTS AT 0.",
        ],
        orders: vec![Order {
            text: "A GUMBALL COSTS 2 COINS. ONE MAY BE HAD A COIN SHORT, AND NO MORE. EMPTYING THE GLOBE COSTS 23.",
            goal: Goal::Empty {
                hopper: GLOBE,
                cost: Cost::Worked(COIN),
                // Two coins each, less the one owed when the last is taken short.
                claimed: GLOBE_HOLDS * PRICE as u32 - 1,
            },
        }],
        machine: Machine {
            wheels: vec![
                Wheel {
                    name: "UNITS",
                    size: PLACES,
                    pos: 0,
                },
                Wheel {
                    name: "TENS",
                    size: PLACES,
                    pos: 0,
                },
            ],
            hoppers: vec![Hopper {
                name: "GLOBE",
                count: GLOBE_HOLDS,
            }],
            chutes: vec![],
            kinds: vec![],
            inputs: vec!["COIN", "KNOB", "LEVER"],
            linkages: vec![
                Linkage {
                    trigger: Trigger::Input(COIN),
                    pawls: vec![],
                    effects: vec![Effect::Nudge {
                        wheel: UNITS,
                        dir: Dir::Forward,
                        clicks: 1,
                    }],
                },
                Linkage {
                    trigger: Trigger::Wrap {
                        wheel: UNITS,
                        dir: Dir::Forward,
                    },
                    pawls: vec![],
                    effects: vec![Effect::Nudge {
                        wheel: TENS,
                        dir: Dir::Forward,
                        clicks: 1,
                    }],
                },
                Linkage {
                    trigger: Trigger::Input(KNOB),
                    pawls: vec![
                        Notch {
                            wheel: UNITS,
                            at: 0,
                        },
                        Notch {
                            wheel: UNITS,
                            at: PLACES - 1,
                        },
                    ],
                    effects: vec![
                        Effect::Nudge {
                            wheel: UNITS,
                            dir: Dir::Back,
                            clicks: PRICE,
                        },
                        Effect::Release { hopper: GLOBE },
                    ],
                },
                Linkage {
                    trigger: Trigger::Input(LEVER),
                    pawls: vec![Notch { wheel: TENS, at: 0 }],
                    effects: lever,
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

    /// What the two wheels read, tens first, and what the globe still holds.
    fn state(s: &Session) -> (u8, u8, u32) {
        let m = s.machine();
        (m.wheel(TENS).pos, m.wheel(UNITS).pos, m.hopper(GLOBE).count)
    }

    fn run(s: &mut Session, tape: &str) {
        for c in tape.chars() {
            s.press(match c {
                'C' => COIN,
                'K' => KNOB,
                'L' => LEVER,
                _ => panic!("no input {c}"),
            });
        }
    }

    fn drops(events: &[Event]) -> usize {
        events
            .iter()
            .filter(|e| matches!(e, Event::Drop { .. }))
            .count()
    }

    #[test]
    fn two_coins_buy_one_gumball() {
        let mut s = Session::new(level());
        run(&mut s, "CCK");
        assert_eq!(state(&s), (0, 0, 11));
    }

    #[test]
    fn ten_coins_carry_and_the_lever_spends_them() {
        let mut s = Session::new(level());
        run(&mut s, "CCCCCCCCCC");
        assert_eq!(state(&s), (1, 0, 12));
        assert_eq!(drops(&s.press(LEVER)), HANDFUL);
        assert_eq!(state(&s), (0, 0, 7));
        // And then it is locked again.
        assert_eq!(drops(&s.press(LEVER)), 0);
    }

    #[test]
    fn no_10s_trick_stops_at_the_second_pawl() {
        let mut s = Session::new(level());
        run(&mut s, "CK");
        assert_eq!(state(&s), (0, 9, 11));
        let events = s.press(KNOB);
        assert_eq!(
            events.last(),
            Some(&Event::Blocked {
                notch: Notch {
                    wheel: UNITS,
                    at: 9
                }
            })
        );
        assert_eq!(state(&s), (0, 9, 11));
    }

    #[test]
    fn paying_in_full_upholds_the_manual() {
        let mut s = Session::new(level());
        for _ in 0..GLOBE_HOLDS {
            run(&mut s, "CCK");
        }
        assert_eq!(s.verdict(0), Verdict::Upheld { cost: 24 });
    }

    #[test]
    fn the_guarantee_allows_for_the_one_taken_short() {
        let mut s = Session::new(level());
        for _ in 1..GLOBE_HOLDS {
            run(&mut s, "CCK");
        }
        run(&mut s, "CK");
        assert_eq!(s.verdict(0), Verdict::Upheld { cost: 23 });
    }

    #[test]
    fn paying_off_the_debt_carries_a_ten() {
        let mut s = Session::new(level());
        run(&mut s, "CKC");
        // Two coins in, one gumball out, and ten places of credit besides.
        assert_eq!(state(&s), (1, 0, 11));
    }

    #[test]
    fn four_coins_empty_the_globe() {
        let mut s = Session::new(level());
        run(&mut s, "CKCLCKC");
        assert_eq!(s.verdict(0), Verdict::Open);
        run(&mut s, "L");
        assert_eq!(state(&s), (0, 0, 0));
        assert_eq!(s.verdict(0), Verdict::Falsified { cost: 4 });
    }

    #[test]
    fn four_coins_is_the_least_and_eight_presses_the_shortest() {
        let (cost, tape) = cheapest(&level(), 0).expect("the globe can be emptied");
        assert_eq!((cost, tape.len()), (4, 8));
    }

    #[test]
    fn a_broken_guarantee_stays_broken() {
        let mut s = Session::new(level());
        run(&mut s, "CKCLCKCL");
        run(&mut s, &"C".repeat(40));
        assert_eq!(s.verdict(0), Verdict::Falsified { cost: 4 });
    }

    /// The manual's price is right for the knob alone: the lever is what
    /// breaks it.
    #[test]
    fn without_the_lever_the_guarantee_holds() {
        let mut l = level();
        l.machine
            .linkages
            .retain(|k| k.trigger != Trigger::Input(LEVER));
        assert_eq!(
            cheapest(&l, 0).map(|(cost, _)| cost),
            Some(GLOBE_HOLDS * PRICE as u32 - 1)
        );
    }

    /// And the lever is honest without the carry to feed it.
    #[test]
    fn without_the_carry_the_guarantee_holds() {
        let mut l = level();
        l.machine
            .linkages
            .retain(|k| !matches!(k.trigger, Trigger::Wrap { .. }));
        assert_eq!(
            cheapest(&l, 0).map(|(cost, _)| cost),
            Some(GLOBE_HOLDS * PRICE as u32 - 1)
        );
    }

    /// Take the second pawl away and this is No. 10 again.
    #[test]
    fn without_the_second_pawl_one_coin_is_enough() {
        let mut l = level();
        for k in &mut l.machine.linkages {
            k.pawls.retain(|n| {
                *n != Notch {
                    wheel: UNITS,
                    at: PLACES - 1,
                }
            });
        }
        assert_eq!(cheapest(&l, 0).map(|(cost, _)| cost), Some(1));
    }

    #[test]
    fn a_lever_pulled_on_a_nearly_empty_globe_comes_up_short() {
        let mut s = Session::new(level());
        run(&mut s, "CKCLCKC");
        run(&mut s, "CCK");
        let events = s.press(LEVER);
        assert_eq!(drops(&events), 4);
        assert_eq!(events.last(), Some(&Event::Empty { hopper: GLOBE }));
    }
}
