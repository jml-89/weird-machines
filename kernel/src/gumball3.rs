//! Gumball Vendor No. 3: No. 2 with a safeguard, and a branch.
//!
//! It is the vendor of `gumball2.rs` with one small wheel for a counter, one
//! gumball in its globe and one pawl more.
//! The makers reasoned that a till which has taken nothing has nothing to
//! hand back, so the linkage that passes a coin up from the till is stopped
//! while TAKINGS reads 0. While there is a gumball to sell the pawl is never
//! felt: a coin is counted as it lands, before the globe is asked, so
//! TAKINGS reads at least 1 whenever the till is called on.
//!
//! Sold out, the knob is one more on TAKINGS, as it is on No. 2, and a wheel
//! that is sent on from its highest figure comes round to 0. That once, the
//! pawl sits in its notch: the till keeps the coin and the escrow is left
//! empty. The knob then does nothing until another coin is put in.
//!
//! So the machine does one of two things at a turn of the knob, and TAKINGS
//! says which. Turned as many times as the wheel has figures, it stops at 0
//! from wherever it began, and whatever follows begins from there. The
//! player still works every step; the machine has taken over the deciding.

use alloc::vec;

use crate::gumball2::{audit, machine, GUMBALLS, PARTS, TAKINGS, TILL};
use crate::level::{Goal, Level, Order, Start};
use crate::machine::Machine;

pub use crate::gumball2::{A_COIN, COIN, ESCROW, KNOB, LEVER};

/// How many figures TAKINGS has.
pub const PLACES: u8 = 6;
/// What the globe holds when the machine is built.
pub const STOCK: u32 = 1;
/// The reading the last order wants left, whatever TAKINGS read before.
pub const SET: u32 = 3;

/// What the manual says of the part this vendor has and No. 2 has not.
pub(crate) const SAFEGUARD: (&str, &str) = (
    "SAFEGUARD",
    "THE TILL HANDS BACK NO COIN WHEN IT HAS TAKEN NONE.",
);

/// This vendor as it stands when its globe was filled with `stock` and
/// TAKINGS reads `taken`.
fn vendor(stock: u32, taken: u8) -> Machine {
    machine(&[PLACES], true, stock, u32::from(taken))
}

pub fn level() -> Level {
    const FIGURES: [&str; PLACES as usize] = ["0", "1", "2", "3", "4", "5"];
    const MANUAL: [(&str, &str); 8] = [
        PARTS[0], PARTS[1], PARTS[2], PARTS[3], PARTS[4], PARTS[5], PARTS[6], SAFEGUARD,
    ];
    Level {
        title: "GUMBALL VENDOR NO. 3",
        blurb: "NO. 2 WITH A SAFEGUARD. MAKE IT READ WHAT YOU LIKE, WHATEVER IT READ BEFORE.",
        parts: &MANUAL,
        orders: vec![
            audit(1),
            Order {
                text: "THE TILL KEEPS NO COIN THAT BOUGHT NOTHING.",
                goal: Goal::Earned {
                    till: TILL,
                    sold: GUMBALLS,
                    each: 1,
                },
            },
            Order {
                text: "AT 3, WHATEVER IT READ BEFORE.",
                goal: Goal::Always {
                    wheels: vec![TAKINGS],
                    at: SET,
                },
            },
        ],
        machine: vendor(STOCK, 0),
        // As an earlier customer might have left it: the one gumball sold,
        // and TAKINGS wherever they stopped turning.
        starts: (0..PLACES)
            .map(|taken| Start {
                name: FIGURES[usize::from(taken)],
                machine: vendor(STOCK, taken),
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gumball2::tests::{letters, open, run, stands, with_gumballs_to_sell};
    use crate::gumball2::{mend, SOLD_OUT};
    use crate::level::{shortest, Session, Verdict};
    use crate::machine::{Event, Notch};

    const AUDIT: usize = 0;
    const EARNED: usize = 1;
    const PROGRAM: usize = 2;

    /// While there is a gumball to sell the safeguard is never felt, and
    /// both promises are kept.
    #[test]
    fn with_gumballs_to_sell_the_guarantee_holds() {
        let stock = u32::from(PLACES) - 1;
        let mut l = level();
        l.machine = vendor(stock, 0);
        with_gumballs_to_sell(l, |s| {
            assert!(open(s));
            let (takings, till, globe, ..) = stands(s);
            assert_eq!(takings, till);
            assert_eq!(till, stock - globe);
        });
    }

    /// Sold out, the coin comes back at every turn but the one that brings
    /// TAKINGS round. That one the till keeps, and the knob has nothing more
    /// to work on.
    #[test]
    fn the_turn_that_brings_takings_round_keeps_the_coin() {
        let mut s = Session::new(level());
        run(&mut s, "CKCKKKK");
        assert_eq!(stands(&s), (5, 1, 0, 1));
        assert_eq!(s.verdict(AUDIT), Verdict::Falsified);
        assert_eq!(s.verdict(EARNED), Verdict::Open);
        let stopped = Event::Blocked {
            linkage: SOLD_OUT,
            notch: Notch {
                wheel: TAKINGS,
                at: 0,
            },
        };
        assert_eq!(run(&mut s, "K").last(), Some(&stopped));
        assert_eq!(stands(&s), (0, 2, 0, 0));
        assert_eq!(s.verdict(EARNED), Verdict::Falsified);
        let dry = Event::Dry { chute: ESCROW };
        assert_eq!(run(&mut s, "KK").last(), Some(&dry));
        assert_eq!(stands(&s), (0, 2, 0, 0));
    }

    #[test]
    fn every_order_has_a_program_and_these_are_the_shortest() {
        let l = level();
        let programs: Vec<String> = (0..l.orders.len())
            .map(|i| letters(&shortest(&l, i).expect("it can be done")))
            .collect();
        assert_eq!(programs, ["CKCK", "CKCKKKKK", "CKCKKKKKKCKKK"]);
    }

    /// A tape that sets TAKINGS on the machine as built leaves it somewhere
    /// else on every other. Turned until every one of them has come round
    /// and stopped, the same ending sets them all.
    #[test]
    fn the_safeguard_is_what_makes_one_tape_do_for_all() {
        let mut s = Session::new(level());
        let only = |start| std::array::from_fn::<bool, 6, _>(|i| i == start);
        assert_eq!(s.cases(PROGRAM), only(3));
        assert!(s.cases(AUDIT).is_empty());
        run(&mut s, "CKCKK");
        assert_eq!(s.cases(PROGRAM), only(0));
        assert_eq!(s.verdict(PROGRAM), Verdict::Open);

        s.reset();
        run(&mut s, "CKCKKKKKK");
        for start in 0..usize::from(PLACES) {
            s.watch(start);
            let (takings, _, globe, escrow) = stands(&s);
            assert_eq!((takings, globe, escrow), (0, 0, 0), "from {start}");
        }
        run(&mut s, "CKKK");
        assert_eq!(s.cases(PROGRAM), [true; 6]);
        assert_eq!(s.verdict(PROGRAM), Verdict::Falsified);
        assert_eq!(s.proof(PROGRAM).map(letters), Some("CKCKKKKKKCKKK".into()));
    }

    /// Take the safeguard away and the knob is one more from every start
    /// alike: no tape brings them together.
    #[test]
    fn without_the_safeguard_no_tape_does_for_all() {
        let mut l = level();
        l.machine.linkages[SOLD_OUT].pawls.clear();
        for start in &mut l.starts {
            start.machine.linkages[SOLD_OUT].pawls.clear();
        }
        assert_eq!(letters(&shortest(&l, AUDIT).unwrap()), "CKCK");
        assert_eq!(shortest(&l, EARNED), None);
        assert_eq!(shortest(&l, PROGRAM), None);
    }

    /// Count the coin back when the till passes it up and the safeguard has
    /// nothing to be wrong about: no order can be filled.
    #[test]
    fn with_the_coin_counted_back_nothing_can_be_done() {
        let mut l = level();
        mend(&mut l.machine);
        l.starts.iter_mut().for_each(|s| mend(&mut s.machine));
        let mut s = Session::new(l.clone());
        run(&mut s, "CKCKKK");
        assert_eq!(stands(&s), (1, 1, 0, 1));
        for order in 0..l.orders.len() {
            assert_eq!(shortest(&l, order), None, "{}", l.orders[order].text);
        }
    }
}
