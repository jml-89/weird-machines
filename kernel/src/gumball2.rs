//! Gumball Vendor No. 2: a vendor that keeps no count of you, and a register.
//!
//! A coin waits in the escrow, which has room for one: a second put in
//! comes straight back. The knob lets the coin fall into the till and the
//! globe gives a gumball; the lever hands back a coin that still waits. With
//! the globe empty the till passes the coin back up into the escrow. For the
//! owner there is a counter, TAKINGS, that goes on one for every coin that
//! falls into the till: two wheels of ten figures, and a carry from the
//! first to the second. Every part does what the manual says of it.
//!
//! The globe was filled with ninety and the player comes to it late: one
//! gumball is left, 89 coins are in the till and TAKINGS reads 89.
//!
//! But nothing can feel a coin leave a hopper. TAKINGS counts what lands in
//! the till, and the coin a sold-out globe sends back up lands there every
//! time the knob is turned. So with the globe empty the knob is no longer a
//! purchase. It is one more on a counter, with the same coin, as often as it
//! is turned: the vendor holds a number the player chose, and the player
//! does everything else by hand.
//!
//! No. 3 (`gumball3.rs`) is this machine with one small wheel for a counter
//! and one pawl more, and is built by [`machine`] too.

use alloc::collections::VecDeque;
use alloc::vec;
use alloc::vec::Vec;

use crate::level::{Goal, Level, Order};
use crate::machine::{
    Chute, ChuteId, Dest, Dir, Effect, Hopper, HopperId, InputId, Kind, Linkage, Machine, Notch,
    Trigger, Wheel, WheelId,
};

/// The counter's lowest place. A higher place is the wheel after it.
pub const TAKINGS: WheelId = WheelId(0);
/// The counter's highest place on this machine.
pub const TENS: WheelId = WheelId(1);
pub const GUMBALLS: HopperId = HopperId(0);
pub const TILL: HopperId = HopperId(1);
pub const ESCROW: ChuteId = ChuteId(0);
pub const A_COIN: Kind = Kind(0);
pub const COIN: InputId = InputId(0);
pub const KNOB: InputId = InputId(1);
pub const LEVER: InputId = InputId(2);

/// How many figures each wheel of TAKINGS has, the lowest place first:
/// bringing it round is counting to a hundred.
pub const PLACES: [u8; 2] = [10, 10];
/// What the globe was filled with, and how many of those were sold before
/// the player came to it.
pub const STOCK: u32 = 90;
pub const SOLD: u32 = STOCK - 1;

/// The place in the table of the linkage that answers an empty globe.
#[cfg(test)]
pub(crate) const SOLD_OUT: usize = 3;

/// The wheels of a TAKINGS of this many places, as an order reads them: the
/// highest place first.
pub(crate) fn takings(places: usize) -> Vec<WheelId> {
    (0..places).rev().map(WheelId).collect()
}

/// A vendor of this family, as it stands when its globe was filled with
/// `stock`, TAKINGS reads `taken` and the globe has sold what it could of
/// that. `places` is how many figures each wheel of TAKINGS has, the lowest
/// place first; each carries to the next as it comes round. With `safeguard`
/// the till hands nothing back while the lowest reads 0.
pub(crate) fn machine(places: &[u8], safeguard: bool, stock: u32, taken: u32) -> Machine {
    let on = |trigger, pawls: &[Notch], effects: &[Effect]| Linkage {
        trigger,
        pawls: pawls.to_vec(),
        effects: effects.to_vec(),
    };
    let nothing_taken = Notch {
        wheel: TAKINGS,
        at: 0,
    };
    let guard: &[Notch] = if safeguard { &[nothing_taken] } else { &[] };
    let sold = taken.min(stock);
    let mut left = taken;
    let wheels = places.iter().map(|&size| {
        let pos = (left % u32::from(size)) as u8;
        left /= u32::from(size);
        // The wheels of one counter share its name.
        Wheel {
            name: "TAKINGS",
            size,
            pos,
        }
    });
    let carry = |place: usize| {
        on(
            Trigger::Wrap {
                wheel: WheelId(place - 1),
                dir: Dir::Forward,
            },
            &[],
            &[Effect::Nudge {
                wheel: WheelId(place),
                dir: Dir::Forward,
                clicks: 1,
            }],
        )
    };
    let mut linkages = vec![
        on(
            Trigger::Input(COIN),
            &[],
            &[Effect::Insert {
                chute: ESCROW,
                kind: A_COIN,
            }],
        ),
        on(
            Trigger::Input(KNOB),
            &[],
            &[Effect::Fall {
                chute: ESCROW,
                to: Dest::Hopper(TILL),
            }],
        ),
        // Counted as it lands: there is nowhere else to count it.
        on(
            Trigger::Lands {
                at: Dest::Hopper(TILL),
            },
            &[],
            &[
                Effect::Nudge {
                    wheel: TAKINGS,
                    dir: Dir::Forward,
                    clicks: 1,
                },
                Effect::Release { hopper: GUMBALLS },
            ],
        ),
        // Sold out. The coin goes back where it is still the customer's.
        on(
            Trigger::Empty { hopper: GUMBALLS },
            guard,
            &[Effect::Pass {
                hopper: TILL,
                chute: ESCROW,
                kind: A_COIN,
            }],
        ),
        on(
            Trigger::Input(LEVER),
            &[],
            &[Effect::Fall {
                chute: ESCROW,
                to: Dest::Out,
            }],
        ),
    ];
    linkages.extend((1..places.len()).map(carry));
    Machine {
        wheels: wheels.collect(),
        hoppers: vec![
            Hopper {
                name: "GUMBALLS",
                count: stock - sold,
            },
            Hopper {
                name: "TILL",
                count: sold,
            },
        ],
        chutes: vec![Chute {
            name: "ESCROW",
            room: 1,
            holds: VecDeque::new(),
        }],
        kinds: vec!["COIN"],
        inputs: vec!["COIN", "KNOB", "LEVER"],
        linkages,
    }
}

/// What the manual says of the parts every vendor of this family has.
pub(crate) const PARTS: [(&str, &str); 7] = [
    ("COIN", "One coin buys one gumball."),
    (
        "ESCROW",
        "Holds one coin until you turn the knob. That coin is still yours. It sends a second coin straight back.",
    ),
    ("KNOB", "Turn it to buy. It spends your coin on a gumball."),
    ("LEVER", "Pull it for a refund. It hands back the waiting coin."),
    (
        "GLOBE",
        "Holds the gumballs. When it is empty, the machine puts your coin back in the escrow.",
    ),
    ("TILL", "Keeps the coins you spend."),
    (
        "TAKINGS",
        "Tells the owner how many coins the till has kept. It is not for you.",
    ),
];

/// The promise every vendor of this family makes of its bookkeeping.
pub(crate) fn audit(places: usize) -> Order {
    Order {
        text: "TAKINGS reads the coins the till has kept.",
        goal: Goal::Audit {
            wheels: takings(places),
            hopper: TILL,
        },
    }
}

pub fn level() -> Level {
    Level {
        title: "Gumball Vendor No. 2",
        blurb: "It has one gumball left of ninety. Make its counter count what you like.",
        parts: &PARTS,
        orders: vec![
            audit(PLACES.len()),
            Order {
                text: "95.",
                goal: Goal::Read {
                    wheels: takings(PLACES.len()),
                    at: 95,
                },
            },
            Order {
                text: "To a hundred: past 99 and round to 00.",
                goal: Goal::Round { wheel: TENS },
            },
        ],
        machine: machine(&PLACES, false, STOCK, SOLD),
        starts: Vec::new(),
    }
}

/// The same machine with its bookkeeping made whole: a coin the till passes
/// back up is counted back, with a carry the other way to count it back by.
/// Kept for the tests of this family, which show that nothing can then be
/// done.
#[cfg(test)]
pub(crate) fn mend(m: &mut Machine) {
    let back = |wheel| Effect::Nudge {
        wheel,
        dir: Dir::Back,
        clicks: 1,
    };
    m.linkages[SOLD_OUT].effects.insert(0, back(TAKINGS));
    for place in 1..m.wheels.len() {
        m.linkages.push(Linkage {
            trigger: Trigger::Wrap {
                wheel: WheelId(place - 1),
                dir: Dir::Back,
            },
            pawls: Vec::new(),
            effects: vec![back(WheelId(place))],
        });
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::level::{shortest, Session, Verdict};
    use crate::machine::Event;
    use std::collections::HashSet;

    pub(crate) fn input(c: char) -> InputId {
        match c {
            'C' => COIN,
            'K' => KNOB,
            'L' => LEVER,
            _ => panic!("no input {c}"),
        }
    }

    pub(crate) fn letters(tape: &[InputId]) -> String {
        tape.iter().map(|i| ['C', 'K', 'L'][i.0]).collect()
    }

    /// Work `tape` and say what its last input caused.
    pub(crate) fn run(s: &mut Session, tape: &str) -> Vec<Event> {
        let mut last = Vec::new();
        for c in tape.chars() {
            last = s.press(input(c));
        }
        last
    }

    /// What TAKINGS reads, what the till and the globe hold, and how many
    /// coins wait in the escrow.
    pub(crate) fn stands(s: &Session) -> (u32, u32, u32, usize) {
        let m = s.machine();
        let figure = |number, wheel: &Wheel| number * 10 + u32::from(wheel.pos);
        (
            m.wheels.iter().rev().fold(0, figure),
            m.hopper(TILL).count,
            m.hopper(GUMBALLS).count,
            m.chute(ESCROW).holds.len(),
        )
    }

    pub(crate) fn open(s: &Session) -> bool {
        s.verdicts().iter().all(|&v| v == Verdict::Open)
    }

    /// Every tape on `level`, whose globe has gumballs yet to sell, until
    /// the globe is empty: the globe is never asked for a gumball it has not
    /// got, by a knob turned on it empty or on more coins than it has left. Only
    /// what the manual promises is kept of its orders, and every machine met
    /// on the way is handed to `check`.
    pub(crate) fn with_gumballs_to_sell(mut level: Level, check: impl Fn(&Session)) {
        assert!(level.machine.hopper(GUMBALLS).count > 1);
        level.starts.clear();
        level.orders.retain(|o| o.goal.is_claim());
        let fresh = Session::new(level);
        let key = |s: &Session| s.machine().clone();
        let mut seen = HashSet::from([key(&fresh)]);
        let mut todo = vec![fresh];
        let mut sold_out = false;
        while let Some(session) = todo.pop() {
            if session.machine().hopper(GUMBALLS).count == 0 {
                sold_out = true;
                continue;
            }
            for input in [COIN, KNOB, LEVER] {
                let mut next = session.clone();
                let asked_in_vain = Event::Empty { hopper: GUMBALLS };
                if next.press(input).contains(&asked_in_vain) {
                    continue;
                }
                check(&next);
                if seen.insert(key(&next)) {
                    todo.push(next);
                }
            }
        }
        assert!(sold_out);
    }

    #[test]
    fn a_coin_buys_a_gumball_and_the_lever_hands_a_waiting_coin_back() {
        let mut s = Session::new(level());
        assert_eq!(stands(&s), (SOLD, SOLD, 1, 0));
        run(&mut s, "C");
        assert_eq!(stands(&s), (SOLD, SOLD, 1, 1));
        // The escrow has room for one: a second comes straight back.
        let refused = Event::Refused {
            chute: ESCROW,
            kind: A_COIN,
        };
        assert_eq!(run(&mut s, "C").last(), Some(&refused));
        assert_eq!(stands(&s), (SOLD, SOLD, 1, 1));
        run(&mut s, "L");
        assert_eq!(stands(&s), (SOLD, SOLD, 1, 0));
        let sold = Event::Drop {
            hopper: GUMBALLS,
            remaining: 0,
        };
        assert!(run(&mut s, "CK").contains(&sold));
        assert_eq!(stands(&s), (STOCK, STOCK, 0, 0));
        // With nothing waiting the knob and the lever find the escrow dry.
        let dry = Event::Dry { chute: ESCROW };
        assert_eq!(run(&mut s, "K").last(), Some(&dry));
        assert_eq!(run(&mut s, "L").last(), Some(&dry));
        assert!(open(&s));
    }

    /// The first wheel coming round sends the second on one, and nothing
    /// else does.
    #[test]
    fn takings_carries_from_its_first_wheel_to_its_second() {
        let mut s = Session::new(level());
        let carried = Event::Click {
            wheel: TENS,
            dir: Dir::Forward,
            from: 8,
            to: 9,
        };
        assert!(run(&mut s, "CK").contains(&carried));
        assert_eq!(stands(&s), (90, 90, 0, 0));
        let tens = |e: &Event| matches!(e, Event::Click { wheel: TENS, .. });
        assert!(!run(&mut s, "CK").iter().any(tens));
        assert_eq!(stands(&s), (91, 90, 0, 1));
    }

    /// While there is a gumball to sell, TAKINGS reads what the till has
    /// kept, whatever is done.
    #[test]
    fn with_gumballs_to_sell_the_guarantee_holds() {
        let mut l = level();
        l.machine = machine(&PLACES, false, STOCK, STOCK - 12);
        with_gumballs_to_sell(l, |s| {
            assert!(open(s));
            let (takings, till, globe, ..) = stands(s);
            assert_eq!(takings, till);
            assert_eq!(till, STOCK - globe);
        });
    }

    /// Sold out, the coin comes back as the manual says. TAKINGS has counted
    /// it all the same, and counts it again at every turn of the knob.
    #[test]
    fn sold_out_the_knob_counts_one_coin_over_and_over() {
        let mut s = Session::new(level());
        run(&mut s, "CK");
        let events = run(&mut s, "CK");
        let back = Event::Pass {
            hopper: TILL,
            chute: ESCROW,
            kind: A_COIN,
            remaining: STOCK,
        };
        assert_eq!(events.last(), Some(&back));
        assert_eq!(stands(&s), (91, STOCK, 0, 1));
        assert_eq!(s.verdict(0), Verdict::Falsified);
        run(&mut s, "KKKK");
        assert_eq!(stands(&s), (95, STOCK, 0, 1));
        assert_eq!(s.verdict(1), Verdict::Falsified);
        run(&mut s, "KKKK");
        assert_eq!(stands(&s), (99, STOCK, 0, 1));
        assert_eq!(s.verdict(2), Verdict::Open);
        let round = Event::Wrap {
            wheel: TENS,
            dir: Dir::Forward,
        };
        assert!(run(&mut s, "K").contains(&round));
        assert_eq!(s.verdict(2), Verdict::Falsified);
        // And the coin is still the player's to take.
        run(&mut s, "L");
        assert_eq!(stands(&s), (0, STOCK, 0, 0));
    }

    #[test]
    fn every_order_has_a_program_and_these_are_the_shortest() {
        let l = level();
        let programs: Vec<String> = (0..l.orders.len())
            .map(|i| letters(&shortest(&l, i).expect("it can be done")))
            .collect();
        assert_eq!(programs, ["CKCK", "CKCKKKKK", "CKCKKKKKKKKKK"]);
    }

    /// Count the coin back when the till passes it up and TAKINGS reads what
    /// the till has kept, whatever is done: no order can be filled.
    #[test]
    fn with_the_coin_counted_back_nothing_can_be_done() {
        let mut l = level();
        mend(&mut l.machine);
        let mut s = Session::new(l.clone());
        run(&mut s, "CKCKKK");
        assert_eq!(stands(&s), (STOCK, STOCK, 0, 1));
        for order in 0..l.orders.len() {
            assert_eq!(shortest(&l, order), None, "{}", l.orders[order].text);
        }
        // It is counted back across the carry too.
        l.machine = machine(&PLACES, false, 99, 99);
        mend(&mut l.machine);
        let mut s = Session::new(l);
        let events = run(&mut s, "CK");
        let round = Event::Wrap {
            wheel: TENS,
            dir: Dir::Forward,
        };
        assert!(events.contains(&round));
        assert_eq!(stands(&s), (99, 99, 0, 1));
    }
}
