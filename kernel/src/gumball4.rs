//! Gumball Vendor No. 4: No. 3 with room for two coins, and a loop.
//!
//! It is the vendor of `gumball3.rs` with an escrow that holds two coins and
//! a knob that need be turned only once for both: each coin that lands in
//! the till calls the next one down. While there is a gumball for every
//! coin that waits, that is two coins and two gumballs at one turn.
//!
//! Sold out, the globe has the till put the coin back in the escrow, as it
//! always has, and a coin put back is a coin that waits. With one coin in,
//! nothing comes of it: the next is called for before the first is back, and
//! the knob is one more on TAKINGS, as it is on No. 3. With two, the second
//! is still falling when the first comes back, and is called down in its
//! turn by the first that follows it. The two go round after each other and
//! TAKINGS counts every landing.
//!
//! What ends it is the safeguard. When TAKINGS comes round to 0 the till
//! keeps a coin, the one behind it finds nobody waiting, and the machine
//! comes to rest reading 1 with one coin in the escrow. So one turn of the
//! knob runs as many steps as it takes, and TAKINGS says when to stop. The
//! player still says what is to be done; the machine has taken over doing it
//! again.

use alloc::vec;
use alloc::vec::Vec;

use crate::gumball2::{audit, machine, GUMBALLS, PARTS, TAKINGS, TILL};
use crate::gumball3::SAFEGUARD;
use crate::level::{Goal, Level, Order, Start};
use crate::machine::{Dest, Effect, Linkage, Machine, Trigger};

pub use crate::gumball2::{A_COIN, COIN, ESCROW, KNOB, LEVER};
pub use crate::gumball3::{PLACES, SET, STOCK};

/// How many coins the escrow has room for.
pub const ROOM: usize = 2;

/// The place in the table of the linkage that calls the next coin down.
#[cfg(test)]
pub(crate) const NEXT: usize = 5;

/// This vendor as it stands when its globe was filled with `stock` and
/// TAKINGS reads `taken`.
fn vendor(stock: u32, taken: u8) -> Machine {
    let mut m = machine(&[PLACES], true, stock, u32::from(taken));
    m.chutes[ESCROW.0].room = ROOM;
    // It comes after the counting in the table: the coin is counted and the
    // globe asked before the next is let go.
    m.linkages.push(Linkage {
        trigger: Trigger::Lands {
            at: Dest::Hopper(TILL),
        },
        pawls: Vec::new(),
        effects: vec![Effect::Fall {
            chute: ESCROW,
            to: Dest::Hopper(TILL),
        }],
    });
    m
}

pub fn level() -> Level {
    const FIGURES: [&str; PLACES as usize] = ["0", "1", "2", "3", "4", "5"];
    const MANUAL: [(&str, &str); 8] = [
        PARTS[0],
        (
            "ESCROW",
            "Holds two coins until you turn the knob. Those coins are still yours. It sends a third coin straight back.",
        ),
        (
            "KNOB",
            "Turn it to buy. One turn spends each waiting coin on a gumball, one after another.",
        ),
        ("LEVER", "Pull it for a refund. It hands back a waiting coin."),
        PARTS[4],
        PARTS[5],
        PARTS[6],
        SAFEGUARD,
    ];
    Level {
        title: "Gumball Vendor No. 4",
        blurb: "No. 3 with room for two coins. Turn the knob once and let it do the rest.",
        parts: &MANUAL,
        orders: vec![
            audit(1),
            Order {
                text: "The till keeps no coin that bought nothing.",
                goal: Goal::Earned {
                    till: TILL,
                    sold: GUMBALLS,
                    each: 1,
                },
            },
            Order {
                text: "All the way round: 6 figures at one turn.",
                goal: Goal::Run {
                    wheel: TAKINGS,
                    clicks: u32::from(PLACES),
                },
            },
            Order {
                text: "3, whatever it read before.",
                goal: Goal::Always {
                    wheels: vec![TAKINGS],
                    at: SET,
                },
            },
        ],
        machine: vendor(STOCK, 0),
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
    use crate::machine::{Dir, Event, Notch};

    const AUDIT: usize = 0;
    const EARNED: usize = 1;
    const RUN: usize = 2;
    const PROGRAM: usize = 3;

    /// How many figures TAKINGS was sent on.
    fn clicks(events: &[Event]) -> usize {
        let on = |e: &&Event| {
            matches!(
                e,
                Event::Click {
                    wheel: TAKINGS,
                    dir: Dir::Forward,
                    ..
                }
            )
        };
        events.iter().filter(on).count()
    }

    fn altered(change: impl Fn(&mut Machine)) -> Level {
        let mut l = level();
        change(&mut l.machine);
        l.starts.iter_mut().for_each(|s| change(&mut s.machine));
        l
    }

    /// While the globe has a gumball for every coin it is asked for, both
    /// promises are kept, and two coins are two gumballs at one turn.
    #[test]
    fn with_gumballs_to_sell_the_guarantee_holds() {
        let stock = u32::from(PLACES) - 1;
        let mut l = level();
        l.machine = vendor(stock, 0);
        l.starts.clear();
        let mut s = Session::new(l.clone());
        assert_eq!(clicks(&run(&mut s, "CCK")), 2);
        assert_eq!(stands(&s), (2, 2, stock - 2, 0));
        // A third coin comes straight back, and the lever hands back one.
        run(&mut s, "CCCL");
        assert_eq!(stands(&s), (2, 2, stock - 2, 1));
        assert!(open(&s));
        with_gumballs_to_sell(l, |s| {
            assert!(open(s));
            let (takings, till, globe, ..) = stands(s);
            assert_eq!(takings, till);
            assert_eq!(till, stock - globe);
        });
    }

    /// Sold out, one coin is one more on TAKINGS at a turn, as on No. 3: the
    /// next coin is called for before the first is back.
    #[test]
    fn sold_out_one_coin_is_one_step_at_a_turn() {
        let mut s = Session::new(level());
        // The second coin of these finds the globe empty and is put back.
        run(&mut s, "CCK");
        assert_eq!(stands(&s), (2, 1, 0, 1));
        assert_eq!(s.verdict(AUDIT), Verdict::Falsified);
        let events = run(&mut s, "K");
        assert_eq!(clicks(&events), 1);
        assert!(events.contains(&Event::Dry { chute: ESCROW }));
        assert_eq!(stands(&s), (3, 1, 0, 1));
        assert_eq!(s.verdict(RUN), Verdict::Open);
    }

    /// With two, each is called down by the other landing, until TAKINGS
    /// comes round and the till keeps one. The other is one more, and comes
    /// back to wait alone.
    #[test]
    fn sold_out_two_coins_run_until_takings_comes_round() {
        let mut s = Session::new(level());
        run(&mut s, "CCKC");
        assert_eq!(stands(&s), (2, 1, 0, 2));
        let events = run(&mut s, "K");
        let stopped = Event::Blocked {
            linkage: SOLD_OUT,
            notch: Notch {
                wheel: TAKINGS,
                at: 0,
            },
        };
        assert!(events.contains(&stopped));
        assert_eq!(clicks(&events), 5);
        assert_eq!(stands(&s), (1, 2, 0, 1));
        assert_eq!(s.verdict(EARNED), Verdict::Falsified);
        assert_eq!(s.verdict(RUN), Verdict::Open);
        // From 1 that is every figure the wheel has.
        assert_eq!(clicks(&run(&mut s, "CK")), usize::from(PLACES));
        assert_eq!(stands(&s), (1, 3, 0, 1));
        assert_eq!(s.verdict(RUN), Verdict::Falsified);
    }

    #[test]
    fn every_order_has_a_program_and_these_are_the_shortest() {
        let l = level();
        let programs: Vec<String> = (0..l.orders.len())
            .map(|i| letters(&shortest(&l, i).expect("it can be done")))
            .collect();
        assert_eq!(programs, ["CCK", "CCKCK", "CKCCK", "CCKCKKK"]);
    }

    /// One turn on two coins leaves TAKINGS at 1 from wherever it was, once
    /// the globe is empty from every start; the rest is by hand.
    #[test]
    fn one_run_brings_every_start_together() {
        let mut s = Session::new(level());
        run(&mut s, "CCK");
        assert_eq!(s.cases(PROGRAM), [false; 6]);
        run(&mut s, "CK");
        for start in 0..usize::from(PLACES) {
            s.watch(start);
            let (takings, _, globe, escrow) = stands(&s);
            assert_eq!((takings, globe, escrow), (1, 0, 1), "from {start}");
        }
        run(&mut s, "KK");
        assert_eq!(s.cases(PROGRAM), [true; 6]);
        assert_eq!(s.proof(PROGRAM).map(letters), Some("CCKCKKK".into()));
    }

    /// Take away what calls the next coin down and it is No. 3 with a longer
    /// escrow: every step is a turn of the knob, and nothing runs.
    #[test]
    fn the_coin_that_calls_the_next_is_what_makes_it_run() {
        let l = altered(|m| {
            m.linkages.remove(NEXT);
        });
        assert_eq!(shortest(&l, RUN), None);
        let by_hand = letters(&shortest(&l, PROGRAM).unwrap());
        assert_eq!(by_hand, "CKLCKKKKKKCKKK");
    }

    /// Take away the safeguard and nothing tells the two coins to stop.
    #[test]
    fn the_safeguard_is_what_stops_it() {
        let l = altered(|m| m.linkages[SOLD_OUT].pawls.clear());
        let mut s = Session::new(l);
        assert_ne!(run(&mut s, "CCKC").last(), Some(&Event::Jam));
        assert_eq!(run(&mut s, "K").last(), Some(&Event::Jam));
    }

    /// Count the coin back when the till passes it up, and TAKINGS never
    /// comes round on an empty globe: the two coins go round for ever, and
    /// no tape that leaves the machine at rest does any order.
    #[test]
    fn with_the_coin_counted_back_nothing_can_be_done() {
        let l = altered(mend);
        let mut s = Session::new(l.clone());
        run(&mut s, "CKCKKK");
        assert_eq!(stands(&s), (1, 1, 0, 1));
        assert!(open(&s));
        assert_eq!(run(&mut s, "CK").last(), Some(&Event::Jam));
        for order in 0..l.orders.len() {
            assert_eq!(shortest(&l, order), None, "{}", l.orders[order].text);
        }
    }
}
