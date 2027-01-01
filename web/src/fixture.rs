//! A machine for the view's tests, and not a level: nobody is shown it.
//!
//! It is here to fill the cabinet. It has everything the view has room for
//! and that no level yet needs: two slots, an escrow that holds six tokens
//! in order, a feeder at its foot and a flap under that, three dials beside
//! them, and a till that passes coins back up. One turn of its knob can run
//! for well over a hundred events.
//!
//! It was Gumball Vendor No. 13, which was taken out of the game because it
//! did not do what its manual said of its parts. Nothing here says what it
//! is for; the tests ask only that what the view shows of it is what the
//! kernel holds.

use std::collections::VecDeque;

use wm_kernel::{
    Chute, ChuteId, Dest, Dir, Effect, Goal, Hopper, HopperId, InputId, Kind, Level, Linkage,
    Machine, Notch, Order, Trigger, Wheel, WheelId,
};

pub(crate) const FLAP: WheelId = WheelId(0);
pub(crate) const PAID: WheelId = WheelId(1);
pub(crate) const RUN: WheelId = WheelId(2);
pub(crate) const FEED: WheelId = WheelId(3);
pub(crate) const GUMBALLS: HopperId = HopperId(0);
pub(crate) const TILL: HopperId = HopperId(1);
pub(crate) const ESCROW: ChuteId = ChuteId(0);
pub(crate) const A_COIN: Kind = Kind(0);
pub(crate) const A_SLUG: Kind = Kind(1);
pub(crate) const COIN: InputId = InputId(0);
pub(crate) const SLUG: InputId = InputId(1);
pub(crate) const KNOB: InputId = InputId(2);
pub(crate) const LEVER: InputId = InputId(3);

/// Where the flap sends a token: into the till, or into the tray.
pub(crate) const SHUT: u8 = 0;
pub(crate) const OPEN: u8 = 1;
/// A gumball costs as many coins as PAID has places.
pub(crate) const PRICE: u8 = 2;
pub(crate) const ROOM: usize = 6;
pub(crate) const GUMBALLS_HELD: u32 = 12;

fn pawl(wheel: WheelId, at: u8) -> Notch {
    Notch { wheel, at }
}

fn nudge(wheel: WheelId, dir: Dir, clicks: u8) -> Effect {
    Effect::Nudge { wheel, dir, clicks }
}

/// Bring a wheel of two places to `to`, if it is not there already.
fn set(wheel: WheelId, to: u8) -> (Notch, Effect) {
    let dir = if to == 1 { Dir::Forward } else { Dir::Back };
    (pawl(wheel, to), nudge(wheel, dir, 1))
}

/// One full turn of the feeder. Its coming round is what lets a token fall.
fn turn() -> Effect {
    nudge(FEED, Dir::Forward, 2)
}

fn on(trigger: Trigger, pawls: &[Notch], effects: &[Effect]) -> Linkage {
    Linkage {
        trigger,
        pawls: pawls.to_vec(),
        effects: effects.to_vec(),
    }
}

pub(crate) fn level() -> Level {
    let put = |kind| Effect::Insert {
        chute: ESCROW,
        kind,
    };
    let leaves = |kind| Trigger::Leaves {
        chute: ESCROW,
        kind,
    };
    let fed = Trigger::Wrap {
        wheel: FEED,
        dir: Dir::Forward,
    };
    let sold = Trigger::Wrap {
        wheel: PAID,
        dir: Dir::Forward,
    };
    let in_the_tray = Trigger::Lands { at: Dest::Out };
    let dry = Trigger::Dry { chute: ESCROW };
    let fall = |to| Effect::Fall { chute: ESCROW, to };
    let (flap_open, open) = set(FLAP, OPEN);
    let (flap_shut, shut) = set(FLAP, SHUT);
    let (running, run) = set(RUN, 1);
    let (stopped, stop) = set(RUN, 0);
    let nothing_counted = pawl(PAID, 0);
    // Voiding the count: it goes back one and the till passes a coin up into
    // the escrow. The flap is shut whenever this is done, and is swung open
    // to let the coin out.
    let void = [
        nudge(PAID, Dir::Back, 1),
        Effect::Pass {
            hopper: TILL,
            chute: ESCROW,
            kind: A_COIN,
        },
        nudge(FLAP, Dir::Forward, 1),
    ];
    let void_and_turn = [void[0], void[1], void[2], turn()];

    let linkages = vec![
        on(Trigger::Input(COIN), &[], &[put(A_COIN)]),
        on(Trigger::Input(SLUG), &[], &[put(A_SLUG)]),
        on(Trigger::Input(KNOB), &[running], &[run, turn()]),
        // The feeder is turned first and answered afterwards, so the flap is
        // open by the time the token falls.
        on(Trigger::Input(LEVER), &[], &[turn()]),
        on(Trigger::Input(LEVER), &[flap_open], &[open]),
        on(fed, &[pawl(FLAP, OPEN)], &[fall(Dest::Hopper(TILL))]),
        on(fed, &[pawl(FLAP, SHUT)], &[fall(Dest::Out)]),
        on(leaves(A_SLUG), &[flap_open], &[open]),
        on(leaves(A_COIN), &[stopped], &[nudge(PAID, Dir::Forward, 1)]),
        on(leaves(A_COIN), &[stopped], &[turn()]),
        on(leaves(A_SLUG), &[stopped], &[turn()]),
        on(in_the_tray, &[flap_shut], &[shut]),
        on(in_the_tray, &[stopped, nothing_counted], &void),
        on(sold, &[], &[Effect::Release { hopper: GUMBALLS }]),
        // The lever found nothing waiting.
        on(dry, &[running, flap_shut], &[shut]),
        on(dry, &[running, nothing_counted], &void_and_turn),
        on(dry, &[stopped], &[stop]),
    ];

    Level {
        title: "THE FULL CABINET",
        blurb: "A FIXTURE. NOT A LEVEL.",
        parts: &[("COIN", "MONEY."), ("SLUG", "NOT MONEY.")],
        // An order, so that there is a row to tick.
        orders: vec![Order {
            text: "LEAVE THE FLAP OPEN.",
            goal: Goal::Read {
                wheel: FLAP,
                at: OPEN,
            },
        }],
        money: A_COIN,
        starts: Vec::new(),
        machine: Machine {
            wheels: vec![
                Wheel {
                    name: "FLAP",
                    size: 2,
                    pos: SHUT,
                },
                Wheel {
                    name: "PAID",
                    size: PRICE,
                    pos: 0,
                },
                Wheel {
                    name: "RUN",
                    size: 2,
                    pos: 0,
                },
                Wheel {
                    name: "FEED",
                    size: 2,
                    pos: 0,
                },
            ],
            hoppers: vec![
                Hopper {
                    name: "GUMBALLS",
                    count: GUMBALLS_HELD,
                },
                Hopper {
                    name: "TILL",
                    count: 0,
                },
            ],
            chutes: vec![Chute {
                name: "ESCROW",
                room: ROOM,
                holds: VecDeque::new(),
            }],
            kinds: vec!["COIN", "SLUG"],
            inputs: vec!["COIN", "SLUG", "KNOB", "LEVER"],
            linkages,
        },
    }
}
