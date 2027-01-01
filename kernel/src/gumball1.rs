//! Gumball Vendor No. 1: a vendor that keeps count of what you have paid.
//!
//! A coin goes to the till and the credit dial goes on one. The knob spends
//! two credits on a gumball; the lever hands one back as a coin. The slot
//! takes no coin when the dial is full, and the knob and the lever do nothing
//! when it reads 0. Used as intended, that is all it does.
//!
//! But a pawl feels one place of one wheel. The knob is stopped at 0 and
//! nowhere else, so at 1 it takes its two credits all the same, and a wheel
//! that is turned back past 0 comes round to its highest figure. One coin has
//! then bought a gumball and a dial full of credit, and the lever will pay
//! that credit out of the till.
//!
//! From there the dial is the player's to set. The three controls are three
//! instructions: the coin is one more, the lever is one fewer and stops at
//! nothing, and the knob is two fewer, or at 1 the way round. The lever
//! stopping at nothing is the only test the machine makes for them, and it is
//! enough: worked as many times as the dial has figures to lose, it leaves
//! every reading at 0, and whatever follows begins from there.

use std::collections::VecDeque;

use crate::level::{Goal, Level, Order, Start};
use crate::machine::{
    Chute, ChuteId, Dest, Dir, Effect, Hopper, HopperId, InputId, Kind, Linkage, Machine, Notch,
    Trigger, Wheel, WheelId,
};

pub const CREDIT: WheelId = WheelId(0);
pub const GUMBALLS: HopperId = HopperId(0);
pub const TILL: HopperId = HopperId(1);
pub const CHUTE: ChuteId = ChuteId(0);
pub const A_COIN: Kind = Kind(0);
pub const COIN: InputId = InputId(0);
pub const KNOB: InputId = InputId(1);
pub const LEVER: InputId = InputId(2);

/// How many figures the credit dial has, and the highest of them.
pub const PLACES: u8 = 6;
pub const FULL: u8 = PLACES - 1;
/// A gumball costs this many credits.
pub const PRICE: u8 = 2;
pub const GUMBALLS_HELD: u32 = 8;
/// What the till holds before anybody has paid.
pub const FLOAT: u32 = 6;
/// The reading the last order wants left, whatever the dial read before.
pub const SET: u8 = 4;

/// The machine with this much credit on it, honestly paid for.
fn machine(credit: u8) -> Machine {
    let at = |at| Notch { wheel: CREDIT, at };
    let back = |clicks| Effect::Nudge {
        wheel: CREDIT,
        dir: Dir::Back,
        clicks,
    };
    let on = |trigger, pawls: &[Notch], effects: &[Effect]| Linkage {
        trigger,
        pawls: pawls.to_vec(),
        effects: effects.to_vec(),
    };
    let into_the_till = Effect::Fall {
        chute: CHUTE,
        to: Dest::Hopper(TILL),
    };
    let one_more = Effect::Nudge {
        wheel: CREDIT,
        dir: Dir::Forward,
        clicks: 1,
    };
    Machine {
        wheels: vec![Wheel {
            name: "CREDIT",
            size: PLACES,
            pos: credit,
        }],
        hoppers: vec![
            Hopper {
                name: "GUMBALLS",
                count: GUMBALLS_HELD,
            },
            Hopper {
                name: "TILL",
                count: FLOAT + u32::from(credit),
            },
        ],
        chutes: vec![Chute {
            name: "CHUTE",
            room: 1,
            holds: VecDeque::new(),
        }],
        kinds: vec!["COIN"],
        inputs: vec!["COIN", "KNOB", "LEVER"],
        linkages: vec![
            on(
                Trigger::Input(COIN),
                &[at(FULL)],
                &[
                    Effect::Insert {
                        chute: CHUTE,
                        kind: A_COIN,
                    },
                    into_the_till,
                ],
            ),
            on(
                Trigger::Lands {
                    at: Dest::Hopper(TILL),
                },
                &[],
                &[one_more],
            ),
            // Stopped when there is no credit. Not when there is too little.
            on(
                Trigger::Input(KNOB),
                &[at(0)],
                &[back(PRICE), Effect::Release { hopper: GUMBALLS }],
            ),
            on(
                Trigger::Input(LEVER),
                &[at(0)],
                &[back(1), Effect::Release { hopper: TILL }],
            ),
        ],
    }
}

fn leave(text: &'static str, at: u8) -> Order {
    let goal = Goal::Hold { wheel: CREDIT, at };
    Order { text, goal }
}

pub fn level() -> Level {
    const FIGURES: [&str; PLACES as usize] = ["0", "1", "2", "3", "4", "5"];
    Level {
        title: "GUMBALL VENDOR NO. 1",
        blurb: "IT KEEPS COUNT OF WHAT YOU HAVE PAID. MAKE IT COUNT WHAT YOU LIKE.",
        parts: &[
            ("COIN", "MONEY. EACH ONE PAID IS ONE CREDIT."),
            (
                "CREDIT",
                "WHAT YOU HAVE PAID AND NOT YET SPENT. FIVE AT MOST.",
            ),
            ("KNOB", "BUY. SPENDS TWO CREDITS ON A GUMBALL."),
            ("LEVER", "REFUND. HANDS ONE CREDIT BACK AS A COIN."),
            ("TILL", "KEEPS THE COINS THAT WERE PAID."),
            ("TRAY", "WHERE THINGS COME BACK TO YOU."),
        ],
        orders: vec![
            Order {
                text: "A GUMBALL COSTS TWO COINS.",
                goal: Goal::Price {
                    hopper: GUMBALLS,
                    each: u32::from(PRICE),
                },
            },
            Order {
                text: "NOBODY LEAVES WITH MORE COINS THAN THEY CAME WITH.",
                goal: Goal::Profit,
            },
            leave("AT 4.", 4),
            leave("AT 5.", 5),
            Order {
                text: "AT 4, WHATEVER IT READ BEFORE.",
                goal: Goal::Program {
                    wheel: CREDIT,
                    at: SET,
                },
            },
        ],
        money: A_COIN,
        till: Some(TILL),
        machine: machine(0),
        starts: (0..PLACES)
            .map(|credit| Start {
                name: FIGURES[usize::from(credit)],
                machine: machine(credit),
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::{shortest, Session, Verdict};
    use crate::machine::Event;
    use std::collections::HashSet;

    fn input(c: char) -> InputId {
        match c {
            'C' => COIN,
            'K' => KNOB,
            'L' => LEVER,
            _ => panic!("no input {c}"),
        }
    }

    fn letters(tape: &[InputId]) -> String {
        tape.iter().map(|i| ['C', 'K', 'L'][i.0]).collect()
    }

    /// Work `tape` and say what its last input caused.
    fn run(s: &mut Session, tape: &str) -> Vec<Event> {
        let mut last = Vec::new();
        for c in tape.chars() {
            last = s.press(input(c));
        }
        last
    }

    /// What the dial reads, what the till and the globe hold, and what the
    /// player is out of pocket.
    fn stands(s: &Session) -> (u8, u32, u32, i64) {
        let m = s.machine();
        let (till, globe) = (m.hopper(TILL).count, m.hopper(GUMBALLS).count);
        (m.wheel(CREDIT).pos, till, globe, s.out_of_pocket())
    }

    fn open(s: &Session) -> bool {
        s.verdicts().iter().all(|&v| v == Verdict::Open)
    }

    #[test]
    fn two_coins_buy_a_gumball_and_the_lever_gives_a_coin_back() {
        let mut s = Session::new(level());
        run(&mut s, "CCC");
        assert_eq!(stands(&s), (3, FLOAT + 3, GUMBALLS_HELD, 3));
        let sold = Event::Drop {
            hopper: GUMBALLS,
            remaining: GUMBALLS_HELD - 1,
        };
        assert!(run(&mut s, "K").contains(&sold));
        assert_eq!(stands(&s), (1, FLOAT + 3, GUMBALLS_HELD - 1, 3));
        run(&mut s, "L");
        assert_eq!(stands(&s), (0, FLOAT + 2, GUMBALLS_HELD - 1, 2));
        assert!(open(&s));
    }

    #[test]
    fn with_no_credit_the_knob_and_the_lever_do_nothing() {
        let mut s = Session::new(level());
        let stopped = |linkage| Event::Blocked {
            linkage,
            notch: Notch {
                wheel: CREDIT,
                at: 0,
            },
        };
        assert_eq!(run(&mut s, "K").last(), Some(&stopped(2)));
        assert_eq!(run(&mut s, "L").last(), Some(&stopped(3)));
        assert_eq!(stands(&s), (0, FLOAT, GUMBALLS_HELD, 0));
    }

    #[test]
    fn a_full_dial_takes_no_more_coins() {
        let mut s = Session::new(level());
        run(&mut s, "CCCCCC");
        // The sixth was never taken.
        assert_eq!(stands(&s), (FULL, FLOAT + 5, GUMBALLS_HELD, 5));
    }

    /// Used as it was meant to be, the knob turned only when there is the
    /// price of a gumball on the dial, the machine keeps both its promises
    /// and the dial reads what the manual says it reads.
    #[test]
    fn with_the_price_paid_the_guarantee_holds() {
        let fresh = Session::new(level());
        let key = |s: &Session| (s.machine().clone(), s.out_of_pocket());
        let mut seen = HashSet::from([key(&fresh)]);
        let mut todo = vec![fresh];
        while let Some(session) = todo.pop() {
            for input in [COIN, KNOB, LEVER] {
                let credit = session.machine().wheel(CREDIT).pos;
                if input == KNOB && (1..PRICE).contains(&credit) {
                    continue;
                }
                let mut next = session.clone();
                next.press(input);
                assert!(open(&next));
                let (credit, till, globe, pocket) = stands(&next);
                // An empty globe goes on taking credit: look no further.
                if globe == 0 {
                    continue;
                }
                let sold = i64::from(GUMBALLS_HELD - globe);
                assert_eq!(pocket, sold * i64::from(PRICE) + i64::from(credit));
                assert_eq!(i64::from(till), i64::from(FLOAT) + pocket);
                if seen.insert(key(&next)) {
                    todo.push(next);
                }
            }
        }
        assert!(seen.iter().any(|(m, _)| m.hopper(GUMBALLS).count == 1));
    }

    /// The knob is stopped at 0 and nowhere else. At 1 it takes two credits,
    /// and the dial comes round to its highest figure.
    #[test]
    fn one_credit_buys_a_gumball_and_a_full_dial() {
        let mut s = Session::new(level());
        let events = run(&mut s, "CK");
        let round = Event::Wrap {
            wheel: CREDIT,
            dir: Dir::Back,
        };
        assert!(events.contains(&round));
        assert_eq!(stands(&s), (FULL, FLOAT + 1, GUMBALLS_HELD - 1, 1));
        assert_eq!(s.verdict(0), Verdict::Falsified);
        // And the lever pays the credit out of the till.
        run(&mut s, "LL");
        assert_eq!(stands(&s), (3, FLOAT - 1, GUMBALLS_HELD - 1, -1));
        assert_eq!(s.verdict(1), Verdict::Falsified);
    }

    /// A shortest program for each order. The last has another of the same
    /// length, which the next test works: the search finds this one first.
    /// Here the knob does the emptying, two at a time, and the lever is
    /// worked once to bring the odd readings in step with the even.
    #[test]
    fn every_order_has_a_program_and_these_are_the_shortest() {
        let l = level();
        let programs: Vec<String> = (0..l.orders.len())
            .map(|i| letters(&shortest(&l, i).expect("it can be done")))
            .collect();
        let want = ["CK", "CKLL", "CKL", "CKKLLK", "KKLKKCKL"];
        assert_eq!(programs, want);
    }

    /// The tape that sets the dial on the machine as built leaves it somewhere
    /// else on every other. With the lever worked first until every reading
    /// has stuck at 0, the same tape sets them all.
    #[test]
    fn the_lever_stopping_at_nothing_is_what_makes_one_tape_do_for_all() {
        let mut s = Session::new(level());
        let program = 4;
        // Before anything is done, only the dial that began there reads 4.
        let only = |start| std::array::from_fn::<bool, 6, _>(|i| i == start);
        assert_eq!(s.cases(program), only(4));
        assert!(s.cases(0).is_empty());
        run(&mut s, "CKL");
        assert_eq!(s.verdict(2), Verdict::Falsified);
        assert_eq!(s.cases(program), only(0));
        assert_eq!(s.verdict(program), Verdict::Open);

        s.reset();
        run(&mut s, "LLLLL");
        for start in 0..usize::from(PLACES) {
            s.watch(start);
            assert_eq!(s.machine().wheel(CREDIT).pos, 0, "from {start}");
            // It was paid out what it read.
            assert_eq!(s.out_of_pocket(), -(start as i64));
        }
        run(&mut s, "CKL");
        assert_eq!(s.cases(program), [true; 6]);
        assert_eq!(s.verdict(program), Verdict::Falsified);
        assert_eq!(s.proof(program).map(letters), Some("LLLLLCKL".into()));
    }

    /// The player may look at any start. The tape is worked on all of them
    /// whichever that is, and orders are judged the same.
    #[test]
    fn looking_at_another_start_changes_nothing_but_what_is_seen() {
        let mut s = Session::new(level());
        s.watch(3);
        assert_eq!((s.watched(), s.begun().wheel(CREDIT).pos), (3, 3));
        assert_eq!(stands(&s), (3, FLOAT + 3, GUMBALLS_HELD, 0));
        let events = run(&mut s, "CK");
        // From 3 that was a coin and an honest sale.
        assert_eq!(stands(&s), (2, FLOAT + 4, GUMBALLS_HELD - 1, 1));
        assert!(!events.iter().any(|e| matches!(e, Event::Wrap { .. })));
        assert_eq!(s.verdict(0), Verdict::Falsified);
        let mut again = s.begun().clone();
        let replayed: Vec<Event> = [COIN, KNOB].iter().flat_map(|&i| again.press(i)).collect();
        assert_eq!(s.replay(), replayed);
        assert_eq!(&again, s.machine());
        s.reset();
        assert_eq!(s.watched(), 3);
        assert_eq!(stands(&s), (3, FLOAT + 3, GUMBALLS_HELD, 0));
        s.watch(99);
        assert_eq!(s.watched(), 5);
    }

    /// Stop the knob at 1 as well as at 0 and the dial reads what was paid,
    /// whatever is done: no order can be filled.
    #[test]
    fn stopped_at_one_too_the_knob_keeps_every_promise() {
        let mut l = level();
        let mend = |m: &mut Machine| {
            let knob = m
                .linkages
                .iter_mut()
                .find(|k| k.trigger == Trigger::Input(KNOB));
            knob.expect("a knob").pawls.push(Notch {
                wheel: CREDIT,
                at: 1,
            });
        };
        mend(&mut l.machine);
        l.starts.iter_mut().for_each(|s| mend(&mut s.machine));
        let mut s = Session::new(l.clone());
        run(&mut s, "CK");
        assert_eq!(stands(&s), (1, FLOAT + 1, GUMBALLS_HELD, 1));
        for order in 0..l.orders.len() {
            assert_eq!(shortest(&l, order), None, "{}", l.orders[order].text);
        }
    }
}
