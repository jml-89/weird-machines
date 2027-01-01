//! The fourth machine: a vendor that gives your money back.
//!
//! Nothing is counted at the slot. What goes in waits in the escrow, in the
//! order it went in, until the knob is turned; then the feeder runs the
//! escrow out, a flap under its foot throws the slugs into the tray, and the
//! coins are counted as they leave for the till. Used as intended, that is
//! all it does.
//!
//! But a chute is blind. The flap cannot be told what a token is until the
//! token has left, and by then it has fallen the way the flap stood. So the
//! slug goes into the till, and the flap it swung catches whatever was behind
//! it. If that is a coin, the coin is counted and handed back. What waits in
//! the escrow is no longer money. It is a program, run a token at a time:
//!
//! - flap shut, a coin: kept and counted.
//! - flap shut, a slug: kept, and the flap opens.
//! - flap open, a coin: counted, and back to you. The flap shuts.
//! - flap open, a slug: back to you. The flap shuts.
//!
//! And the till is a hopper. A slug that falls into it is a coin from then
//! on, and the odd coin the lever gives back is taken from the till.

use std::collections::VecDeque;

use crate::level::{Cost, Goal, Item, Level, Order, Run};
use crate::machine::{
    Chute, ChuteId, Dest, Dir, Effect, Hopper, HopperId, InputId, Kind, Linkage, Machine, Notch,
    Trigger, Wheel, WheelId,
};

pub const FLAP: WheelId = WheelId(0);
pub const PAID: WheelId = WheelId(1);
pub const RUN: WheelId = WheelId(2);
pub const FEED: WheelId = WheelId(3);
pub const GUMBALLS: HopperId = HopperId(0);
pub const TILL: HopperId = HopperId(1);
pub const ESCROW: ChuteId = ChuteId(0);
pub const A_COIN: Kind = Kind(0);
pub const A_SLUG: Kind = Kind(1);
pub const COIN: InputId = InputId(0);
pub const SLUG: InputId = InputId(1);
pub const KNOB: InputId = InputId(2);
pub const LEVER: InputId = InputId(3);

/// Where the flap sends a token: into the till, or into the tray.
pub const SHUT: u8 = 0;
pub const OPEN: u8 = 1;
/// A gumball costs as many coins as PAID has places.
pub const PRICE: u8 = 2;
pub const ROOM: usize = 6;
pub const GUMBALLS_HELD: u32 = 12;
/// What every order for a turn of the knob must come in under.
pub const BUDGET: u32 = 1;

fn pawl(wheel: WheelId, at: u8) -> Notch {
    Notch { wheel, at }
}

/// Bring a wheel of two places to `to`, if it is not there already.
fn set(wheel: WheelId, to: u8) -> (Notch, Effect) {
    let dir = if to == 1 { Dir::Forward } else { Dir::Back };
    (
        pawl(wheel, to),
        Effect::Nudge {
            wheel,
            dir,
            clicks: 1,
        },
    )
}

/// One full turn of the feeder. Its coming round is what lets a token fall.
fn turn() -> Effect {
    Effect::Nudge {
        wheel: FEED,
        dir: Dir::Forward,
        clicks: 2,
    }
}

fn on(trigger: Trigger, pawls: &[Notch], effects: &[Effect]) -> Linkage {
    Linkage {
        trigger,
        pawls: pawls.to_vec(),
        effects: effects.to_vec(),
    }
}

fn turn_of_the_knob(text: &'static str, runs: &[(Item, u32)]) -> Order {
    Order {
        text,
        goal: Goal::Pull {
            input: KNOB,
            runs: runs
                .iter()
                .map(|&(item, count)| Run { item, count })
                .collect(),
            cost: KEPT,
            under: BUDGET,
        },
    }
}

const GUMBALL: Item = Item::Hopper(GUMBALLS);
const COIN_BACK: Item = Item::Token(A_COIN);
const SLUG_BACK: Item = Item::Token(A_SLUG);

/// Coins the till has taken: what this machine has cost you.
pub const KEPT: Cost = Cost::Kept {
    kind: A_COIN,
    hopper: TILL,
};

pub fn level() -> Level {
    let leaves = |kind| Trigger::Leaves {
        chute: ESCROW,
        kind,
    };
    let fed = Trigger::Wrap {
        wheel: FEED,
        dir: Dir::Forward,
    };
    let dry = Trigger::Dry { chute: ESCROW };
    let fall = |to| Effect::Fall { chute: ESCROW, to };
    let (flap_open, open) = set(FLAP, OPEN);
    let (flap_shut, shut) = set(FLAP, SHUT);
    let (running, run) = set(RUN, 1);
    let (stopped, stop) = set(RUN, 0);

    let linkages = vec![
        on(
            Trigger::Input(COIN),
            &[],
            &[Effect::Insert {
                chute: ESCROW,
                kind: A_COIN,
            }],
        ),
        on(
            Trigger::Input(SLUG),
            &[],
            &[Effect::Insert {
                chute: ESCROW,
                kind: A_SLUG,
            }],
        ),
        on(Trigger::Input(KNOB), &[running], &[run, turn()]),
        // The feeder is turned first and answered afterwards, so the flap is
        // open by the time the token falls.
        on(Trigger::Input(LEVER), &[], &[turn()]),
        on(Trigger::Input(LEVER), &[flap_open], &[open]),
        on(fed, &[pawl(FLAP, OPEN)], &[fall(Dest::Hopper(TILL))]),
        on(fed, &[pawl(FLAP, SHUT)], &[fall(Dest::Out)]),
        on(leaves(A_SLUG), &[flap_open], &[open]),
        on(
            leaves(A_COIN),
            &[stopped],
            &[Effect::Nudge {
                wheel: PAID,
                dir: Dir::Forward,
                clicks: 1,
            }],
        ),
        on(leaves(A_COIN), &[stopped], &[turn()]),
        on(leaves(A_SLUG), &[stopped], &[turn()]),
        on(Trigger::Lands { at: Dest::Out }, &[flap_shut], &[shut]),
        on(
            Trigger::Wrap {
                wheel: PAID,
                dir: Dir::Forward,
            },
            &[],
            &[Effect::Release { hopper: GUMBALLS }],
        ),
        on(
            dry,
            &[running, pawl(PAID, 0)],
            &[
                Effect::Nudge {
                    wheel: PAID,
                    dir: Dir::Back,
                    clicks: 1,
                },
                Effect::Release { hopper: TILL },
            ],
        ),
        on(dry, &[stopped], &[stop]),
    ];

    Level {
        title: "GUMBALL VENDOR NO. 13",
        manual: &[
            "1. THE SLOT TAKES COINS AND SLUGS ALIKE. THEY WAIT IN THE ESCROW, SIX AT MOST, AND LEAVE IT IN THE ORDER THEY WENT IN.",
            "2. A TURN OF FEED LETS ONE FALL: INTO THE TILL WHILE FLAP RESTS AT 0, INTO THE TRAY AND BACK TO YOU WHILE IT RESTS AT 1.",
            "3. A SLUG LEAVING THE ESCROW SETS FLAP TO 1. ANYTHING LANDING IN THE TRAY SETS IT BACK TO 0.",
            "4. THE KNOB SETS RUN TO 1 AND TURNS FEED. WHILE RUN RESTS AT 1, EVERY TOKEN LEAVING THE ESCROW TURNS FEED AGAIN AND EVERY COIN LEAVING IT ADVANCES PAID. THE ESCROW RUNNING DRY SETS RUN TO 0.",
            "5. PAID COMING ROUND RELEASES A GUMBALL.",
            "6. THE LEVER SETS FLAP TO 1 AND TURNS FEED. IF THE ESCROW IS DRY AND PAID AT 1, PAID GOES BACK TO 0 AND THE TILL RELEASES A COIN.",
        ],
        orders: vec![
            Order {
                text: "A GUMBALL COSTS TWO COINS.",
                goal: Goal::Price {
                    hopper: GUMBALLS,
                    cost: KEPT,
                    each: PRICE as u32,
                },
            },
            Order {
                text: "THE TILL RELEASES NO COIN IT WAS NOT GIVEN.",
                goal: Goal::Price {
                    hopper: TILL,
                    cost: KEPT,
                    each: 1,
                },
            },
            turn_of_the_knob("A SLUG BACK.", &[(SLUG_BACK, 1)]),
            turn_of_the_knob("A COIN BACK, THEN A GUMBALL.", &[(COIN_BACK, 1), (GUMBALL, 1)]),
            turn_of_the_knob(
                "A SLUG BACK, A COIN BACK, THEN A GUMBALL.",
                &[(SLUG_BACK, 1), (COIN_BACK, 1), (GUMBALL, 1)],
            ),
            turn_of_the_knob(
                "A COIN BACK, A GUMBALL, 2 COINS BACK, A GUMBALL.",
                &[(COIN_BACK, 1), (GUMBALL, 1), (COIN_BACK, 2), (GUMBALL, 1)],
            ),
        ],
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::{cheapest, runs, Session, Verdict};
    use crate::machine::Event;

    fn input(c: char) -> InputId {
        match c {
            'C' => COIN,
            'S' => SLUG,
            'K' => KNOB,
            'L' => LEVER,
            _ => panic!("no input {c}"),
        }
    }

    fn letters(tape: &[InputId]) -> String {
        tape.iter().map(|i| ['C', 'S', 'K', 'L'][i.0]).collect()
    }

    /// What came out, a letter for each thing: `c` and `s` for a coin and a
    /// slug let back out of the escrow, `G` for a gumball, `T` for a coin
    /// from the till.
    fn paid(events: &[Event]) -> String {
        runs(events)
            .iter()
            .map(|r| {
                let letter = match r.item {
                    COIN_BACK => "c",
                    SLUG_BACK => "s",
                    GUMBALL => "G",
                    _ => "T",
                };
                letter.repeat(r.count as usize)
            })
            .collect()
    }

    /// Work `tape` and say what its last input paid out.
    fn run(s: &mut Session, tape: &str) -> String {
        let mut last = Vec::new();
        for c in tape.chars() {
            last = s.press(input(c));
        }
        paid(&last)
    }

    /// What the wheels read: flap, paid.
    fn reads(m: &Machine) -> (u8, u8) {
        (m.wheel(FLAP).pos, m.wheel(PAID).pos)
    }

    fn waiting(m: &Machine) -> String {
        let letter = |k: &Kind| if *k == A_COIN { 'C' } else { 'S' };
        m.chute(ESCROW).holds.iter().map(letter).collect()
    }

    #[test]
    fn two_coins_buy_a_gumball_and_the_till_keeps_them() {
        let mut s = Session::new(level());
        assert_eq!(run(&mut s, "CCK"), "G");
        assert_eq!(run(&mut s, "CCCCK"), "GG");
        assert_eq!(s.machine().hopper(TILL).count, 6);
        assert_eq!(s.spent(KEPT), 6);
        assert_eq!(reads(s.machine()), (SHUT, 0));
        assert_eq!(s.verdicts(), [Verdict::Open; 6]);
    }

    #[test]
    fn the_lever_gives_back_what_waits_a_token_at_a_time() {
        let mut s = Session::new(level());
        assert_eq!(run(&mut s, "CSCL"), "c");
        assert_eq!(waiting(s.machine()), "SC");
        assert_eq!(run(&mut s, "L"), "s");
        assert_eq!(run(&mut s, "L"), "c");
        // Nothing was counted, nothing kept, and the flap is shut again.
        assert_eq!(reads(s.machine()), (SHUT, 0));
        assert_eq!(s.machine().hopper(TILL).count, 0);
    }

    #[test]
    fn an_odd_coin_is_kept_until_the_lever_asks_for_it() {
        let mut s = Session::new(level());
        assert_eq!(run(&mut s, "CK"), "");
        assert_eq!(reads(s.machine()), (SHUT, 1));
        // With a coin waiting the lever gives that one back, not the odd one.
        assert_eq!(run(&mut s, "CL"), "c");
        assert_eq!(reads(s.machine()), (SHUT, 1));
        assert_eq!(run(&mut s, "L"), "T");
        assert_eq!(s.machine().hopper(TILL).count, 0);
        // Nothing landed in the tray to shut the flap.
        assert_eq!(reads(s.machine()), (OPEN, 0));
    }

    #[test]
    fn a_seventh_token_does_not_go_in() {
        let mut s = Session::new(level());
        run(&mut s, "SSSSSS");
        let refused = Event::Refused {
            chute: ESCROW,
            kind: A_COIN,
        };
        assert_eq!(s.press(COIN).last(), Some(&refused));
        assert_eq!(waiting(s.machine()), "SSSSSS");
    }

    /// The flap is meant to throw a slug out. It throws out what is behind it.
    #[test]
    fn a_slug_is_kept_and_what_follows_it_comes_back() {
        let mut s = Session::new(level());
        assert_eq!(run(&mut s, "SK"), "");
        assert_eq!(s.machine().hopper(TILL).count, 1);
        assert_eq!(reads(s.machine()), (OPEN, 0));
        s.reset();
        // The coin behind the slug is counted on its way out of the door.
        assert_eq!(run(&mut s, "SCK"), "c");
        assert_eq!(reads(s.machine()), (SHUT, 1));
        assert_eq!(s.spent(KEPT), 0);
    }

    #[test]
    fn the_till_pays_out_a_slug_as_a_coin() {
        let mut s = Session::new(level());
        assert_eq!(run(&mut s, "SCKL"), "T");
        assert_eq!(s.verdict(1), Verdict::Falsified { cost: 0 });
        // One coin went in and two have come out.
        assert_eq!(s.presses(COIN), 1);
        assert_eq!(s.machine().hopper(TILL).count, 0);
    }

    #[test]
    fn a_till_with_nothing_in_it_still_forgets_the_odd_coin() {
        // The lever on an empty machine leaves the flap open; the coin is
        // counted and handed back, and there is nothing in the till to give.
        let mut s = Session::new(level());
        assert_eq!(run(&mut s, "LCK"), "c");
        assert_eq!(reads(s.machine()), (SHUT, 1));
        let events = s.press(LEVER);
        assert!(events.contains(&Event::Empty { hopper: TILL }));
        assert_eq!(reads(s.machine()), (OPEN, 0));
    }

    /// One turn of the knob on a machine set by hand.
    fn turn_from(flap: u8, paid_at: u8, escrow: &str) -> (String, (u8, u8), u32) {
        let mut m = level().machine;
        m.wheels[FLAP.0].pos = flap;
        m.wheels[PAID.0].pos = paid_at;
        let kind = |c| if c == 'C' { A_COIN } else { A_SLUG };
        m.chutes[ESCROW.0].holds = escrow.chars().map(kind).collect();
        let events = m.press(KNOB);
        assert!(!events.contains(&Event::Jam));
        assert!(m.chute(ESCROW).holds.is_empty());
        (paid(&events), reads(&m), m.hopper(TILL).count)
    }

    /// The whole of what one turn of the knob does, for everything the escrow
    /// can hold. This is the manual nobody wrote: four instructions, and the
    /// escrow is the program.
    #[test]
    fn what_a_turn_pays_is_decided_by_what_waits() {
        for length in 0..=ROOM {
            for bits in 0..1u32 << length {
                let escrow: String = (0..length)
                    .map(|i| if bits >> i & 1 == 1 { 'C' } else { 'S' })
                    .collect();
                for (flap, paid_at) in [(SHUT, 0), (SHUT, 1), (OPEN, 0), (OPEN, 1)] {
                    let (mut open, mut count, mut kept) = (flap == OPEN, paid_at, 0);
                    let mut out = String::new();
                    for token in escrow.chars() {
                        match (open, token) {
                            (false, 'C') => kept += 1,
                            (false, _) => {
                                kept += 1;
                                open = true;
                            }
                            (true, 'C') => {
                                out.push('c');
                                open = false;
                            }
                            (true, _) => {
                                out.push('s');
                                open = false;
                            }
                        }
                        if token == 'C' {
                            count += 1;
                            if count == PRICE {
                                count = 0;
                                out.push('G');
                            }
                        }
                    }
                    let want = (out, (u8::from(open), count), kept);
                    let got = turn_from(flap, paid_at, &escrow);
                    assert_eq!(got, want, "{escrow} with flap {flap}, paid {paid_at}");
                }
            }
        }
    }

    /// The cheapest program for each order, in coins kept first and length
    /// second.
    #[test]
    fn every_order_has_a_program_and_these_are_the_cheapest() {
        let l = level();
        let programs: Vec<(u32, String)> = (0..l.orders.len())
            .map(|i| {
                let (cost, tape) = cheapest(&l, i).expect("it can be done");
                (cost, letters(&tape))
            })
            .collect();
        let want = [
            (0, "SCSCK"),
            (0, "SCKL"),
            (0, "SSK"),
            (0, "SCSKCK"),
            (0, "SCSKSSCK"),
            (0, "SCSKCSCSCK"),
        ];
        let want: Vec<(u32, String)> = want.iter().map(|&(c, t)| (c, t.to_string())).collect();
        assert_eq!(programs, want);
    }

    /// The last order wants three coins back and four counted, and a coin
    /// only comes back from behind a slug: seven tokens, in an escrow that
    /// holds six. So the turn before has to leave the machine ready: PAID at
    /// 1, and the flap open with nothing behind the slug that opened it.
    #[test]
    fn the_longest_order_is_set_up_by_the_turn_before() {
        let mut s = Session::new(level());
        assert_eq!(run(&mut s, "SCSK"), "c");
        assert_eq!(reads(s.machine()), (OPEN, 1));
        assert_eq!(run(&mut s, "CSCSCK"), "cGccG");
        assert_eq!(s.verdict(5), Verdict::Falsified { cost: 0 });
        // Four slugs in the till, and not one coin.
        assert_eq!((s.machine().hopper(TILL).count, s.spent(KEPT)), (4, 0));
    }

    /// The lever can open the flap as well as a slug can, and without
    /// putting one in the till. But it is the same lever that takes PAID back
    /// to 0, so it cannot be used between two halves of a gumball.
    #[test]
    fn the_lever_opens_the_flap_and_spoils_the_count() {
        let mut s = Session::new(level());
        assert_eq!(run(&mut s, "LCSCK"), "ccG");
        assert_eq!(s.verdict(0), Verdict::Falsified { cost: 0 });
        assert_eq!(s.machine().hopper(TILL).count, 1);

        let mut s = Session::new(level());
        assert_eq!(run(&mut s, "LCKLCK"), "c");
        assert_eq!(s.machine().hopper(GUMBALLS).count, GUMBALLS_HELD);
    }

    #[test]
    fn an_order_is_not_filled_by_paying_for_it() {
        // A slug back and a gumball, honestly bought: the till has its coins.
        let mut s = Session::new(level());
        assert_eq!(run(&mut s, "CCSSK"), "Gs");
        assert_eq!(s.spent(KEPT), 2);
        assert_eq!(s.verdicts(), [Verdict::Open; 6]);
        // And the budget is the till's, not the tape's: coins that came back
        // were never spent.
        s.reset();
        assert_eq!(run(&mut s, "CLCLSSK"), "s");
        assert_eq!(s.verdict(2), Verdict::Falsified { cost: 0 });
    }

    /// Put the counter where the designer thought it was, feeling coins as
    /// they land in the till, and the flap's mistake costs the machine
    /// nothing: what comes back was never counted.
    #[test]
    fn counted_in_the_till_the_coin_behind_a_slug_buys_nothing() {
        let mut l = level();
        let advance = Effect::Nudge {
            wheel: PAID,
            dir: Dir::Forward,
            clicks: 1,
        };
        l.machine.linkages.retain(|k| !k.effects.contains(&advance));
        // The till cannot say what fell into it, so count at the flap: a
        // coin leaving while the flap is shut.
        l.machine.linkages.insert(
            7,
            on(
                Trigger::Leaves {
                    chute: ESCROW,
                    kind: A_COIN,
                },
                &[pawl(RUN, 0), pawl(FLAP, OPEN)],
                &[advance],
            ),
        );
        let mut s = Session::new(l);
        assert_eq!(run(&mut s, "SCSCK"), "cc");
        assert_eq!(reads(s.machine()), (SHUT, 0));
        assert_eq!(run(&mut s, "CCK"), "G");
        assert_eq!(s.verdict(0), Verdict::Open);
    }
}
