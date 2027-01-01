//! Gumball Vendor No. 13: a vendor that gives your money back.
//!
//! Nothing is counted at the slot. What goes in waits in the escrow, in the
//! order it went in, until the knob is turned; then the feeder runs the
//! escrow out, a flap under its foot throws the slugs into the tray, and the
//! coins are counted as they leave for the till. A token turned away voids
//! the count, and the till hands the odd coin back the only way out there
//! is: up into the escrow and out by the flap. Used as intended, that is all
//! it does.
//!
//! But a chute is blind. The flap cannot be told what a token is until the
//! token has left, and by then it has fallen the way the flap stood. So the
//! slug goes into the till, and the flap it swung catches whatever was behind
//! it. What waits in the escrow is no longer money. It is a program, run a
//! token at a time:
//!
//! - flap shut, a coin: kept and counted.
//! - flap shut, a slug: kept, and the flap opens.
//! - flap open, a slug: back to you. The flap shuts.
//! - flap open, a coin: counted, and back to you. The flap shuts. If that
//!   was the odd coin, the count is voided: the till passes a coin up to the
//!   back of the escrow, and the flap opens again to let it out.
//!
//! The last of those writes to the program while it runs. The coin passed up
//! is counted on its way out like any other. With nothing ahead of it, it is
//! the odd coin in its turn and the till passes up another: a loop, which
//! runs until the till is empty. With something ahead of it, that is what the
//! open flap catches, and the coin falls back into the till it came from.
//! And the till is a hopper. A slug that falls into it is a coin from then on.

use std::collections::VecDeque;

use crate::level::{Goal, Item, Level, Order, Run};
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

fn turn_of_the_knob(text: &'static str, runs: &[(Item, u32)]) -> Order {
    Order {
        text,
        goal: Goal::Pull {
            input: KNOB,
            runs: runs
                .iter()
                .map(|&(item, count)| Run { item, count })
                .collect(),
        },
    }
}

const GUMBALL: Item = Item::Hopper(GUMBALLS);
const COIN_BACK: Item = Item::Token(A_COIN);
const SLUG_BACK: Item = Item::Token(A_SLUG);

pub fn level() -> Level {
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
        title: "GUMBALL VENDOR NO. 13",
        blurb: "A VENDOR THAT GIVES YOUR MONEY BACK. PUT COINS IN. GET MORE OUT.",
        parts: &[
            ("COIN", "MONEY. TWO BUY A GUMBALL."),
            ("SLUG", "NOT MONEY. IT BUYS NOTHING."),
            (
                "ESCROW",
                "HOLDS WHAT YOU PUT IN, SIX AT MOST, IN THE ORDER IT WENT IN. IT IS STILL YOURS.",
            ),
            (
                "KNOB",
                "BUY. SETTLES ALL THAT WAITS: COINS ARE SPENT, SLUGS ARE HANDED BACK.",
            ),
            (
                "LEVER",
                "REFUND. HANDS BACK ONE THING THAT WAITS. IF NOTHING WAITS, A COIN SPENT THAT HAS BOUGHT NOTHING YET.",
            ),
            ("TILL", "KEEPS THE COINS THAT WERE SPENT."),
            ("TRAY", "WHERE THINGS COME BACK TO YOU."),
        ],
        orders: vec![
            Order {
                text: "A GUMBALL COSTS TWO COINS.",
                goal: Goal::Price {
                    hopper: GUMBALLS,
                    each: PRICE as u32,
                },
            },
            Order {
                text: "NOBODY LEAVES WITH MORE COINS THAN THEY CAME WITH.",
                goal: Goal::Profit,
            },
            Order {
                text: "ONLY COINS REACH THE TILL.",
                goal: Goal::Only { hopper: TILL },
            },
            turn_of_the_knob("A SLUG BACK.", &[(SLUG_BACK, 1)]),
            turn_of_the_knob("ONE COIN BACK, AND NO MORE.", &[(COIN_BACK, 1)]),
            turn_of_the_knob("A COIN BACK, THEN A GUMBALL.", &[(COIN_BACK, 1), (GUMBALL, 1)]),
            turn_of_the_knob(
                "2 COINS BACK, A SLUG BACK, THEN A GUMBALL.",
                &[(COIN_BACK, 2), (SLUG_BACK, 1), (GUMBALL, 1)],
            ),
            turn_of_the_knob("A GUMBALL, AND NOTHING ELSE.", &[(GUMBALL, 1)]),
            turn_of_the_knob("8 COINS BACK: MORE THAN THE ESCROW HOLDS.", &[(COIN_BACK, 8)]),
        ],
        money: A_COIN,
        till: None,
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::{runs, shortest, Session, Verdict};
    use crate::machine::Event;
    use std::collections::HashSet;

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
    /// slug let back out of the escrow, `G` for a gumball.
    fn paid(events: &[Event]) -> String {
        runs(events)
            .iter()
            .map(|r| {
                let letter = match r.item {
                    COIN_BACK => "c",
                    SLUG_BACK => "s",
                    _ => "G",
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

    fn till(s: &Session) -> u32 {
        s.machine().hopper(TILL).count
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
        assert_eq!((till(&s), s.out_of_pocket()), (6, 6));
        assert_eq!(reads(s.machine()), (SHUT, 0));
        assert!(s.verdicts().iter().all(|&v| v == Verdict::Open));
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
        assert_eq!((till(&s), s.out_of_pocket()), (0, 0));
        // Finding nothing, it leaves the flap as it found it.
        assert_eq!(run(&mut s, "L"), "");
        assert_eq!(reads(s.machine()), (SHUT, 0));
        assert_eq!(run(&mut s, "CCK"), "G");
    }

    #[test]
    fn the_odd_coin_is_kept_until_the_lever_asks_for_it() {
        let mut s = Session::new(level());
        assert_eq!(run(&mut s, "CK"), "");
        assert_eq!(reads(s.machine()), (SHUT, 1));
        // With a coin waiting the lever gives that one back, not the odd one.
        assert_eq!(run(&mut s, "CL"), "c");
        assert_eq!((reads(s.machine()), till(&s)), ((SHUT, 1), 1));
        // The odd one goes up into the escrow and out by the flap.
        let events = s.press(LEVER);
        let passed = Event::Pass {
            hopper: TILL,
            chute: ESCROW,
            kind: A_COIN,
            remaining: 0,
        };
        assert!(events.contains(&passed));
        assert_eq!(paid(&events), "c");
        assert_eq!((reads(s.machine()), till(&s)), ((SHUT, 0), 0));
        assert_eq!(s.out_of_pocket(), 0);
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
        // It came straight back: it was never put in.
        assert_eq!(s.out_of_pocket(), 0);
    }

    /// Used as it was meant to be, with coins and nothing else, the machine
    /// keeps every promise it makes, whatever is done with them.
    #[test]
    fn with_no_slugs_the_guarantee_holds() {
        let fresh = Session::new(level());
        let key = |s: &Session| (s.machine().clone(), s.out_of_pocket());
        let mut seen = HashSet::from([key(&fresh)]);
        let mut todo = vec![fresh];
        while let Some(session) = todo.pop() {
            for input in [COIN, KNOB, LEVER] {
                let mut next = session.clone();
                next.press(input);
                assert!(next.verdicts().iter().all(|&v| v == Verdict::Open));
                let m = next.machine();
                // An empty globe goes on taking coins: look no further.
                if m.hopper(GUMBALLS).count == 0 {
                    continue;
                }
                // What they are out of pocket is what they have had, what
                // is counted towards the next and what still waits.
                let sold = i64::from(GUMBALLS_HELD - m.hopper(GUMBALLS).count);
                let owed = i64::from(m.wheel(PAID).pos) + m.chute(ESCROW).holds.len() as i64;
                assert_eq!(next.out_of_pocket(), sold * i64::from(PRICE) + owed);
                if seen.insert(key(&next)) {
                    todo.push(next);
                }
            }
        }
        // Every gumball but the last was seen to be bought.
        assert!(seen.iter().any(|(m, _)| m.hopper(GUMBALLS).count == 1));
    }

    /// The flap is meant to throw a slug out. It throws out what is behind it.
    #[test]
    fn a_slug_is_kept_and_what_follows_it_comes_back() {
        let mut s = Session::new(level());
        assert_eq!(run(&mut s, "SK"), "");
        assert_eq!((reads(s.machine()), till(&s)), ((OPEN, 0), 1));
        assert_eq!(s.verdict(2), Verdict::Falsified);
        s.reset();
        assert_eq!(run(&mut s, "SSK"), "s");
        assert_eq!((reads(s.machine()), till(&s)), ((SHUT, 0), 1));
    }

    /// The coin behind a slug is counted on its way out of the door, so it is
    /// the odd coin, and being turned away it voids the count: the till
    /// passes up the only thing it has, which went in as a slug.
    #[test]
    fn the_till_passes_up_a_slug_as_a_coin() {
        let mut s = Session::new(level());
        assert_eq!(run(&mut s, "SCK"), "cc");
        assert_eq!(s.verdict(1), Verdict::Falsified);
        assert_eq!((s.out_of_pocket(), till(&s)), (-1, 0));
        // The second coin was the odd one too, and the till had nothing
        // left to pass up for it: the flap was opened for nothing.
        assert_eq!(reads(s.machine()), (OPEN, 0));
        // So the next coin comes straight back, alone.
        assert_eq!(run(&mut s, "CK"), "c");
        assert_eq!(s.verdict(4), Verdict::Falsified);
    }

    /// The loop runs for as long as the till has something to pass up, and
    /// the till holds whatever earlier turns left in it.
    #[test]
    fn one_coin_behind_a_slug_empties_the_till() {
        let mut s = Session::new(level());
        assert_eq!(run(&mut s, "CCCCCCK"), "GGG");
        assert_eq!(run(&mut s, "SCK"), "cccccccc");
        assert_eq!((till(&s), s.out_of_pocket()), (0, -1));
        assert_eq!(s.verdict(8), Verdict::Falsified);
        // Three gumballs were had for less than nothing.
        assert_eq!(s.verdict(0), Verdict::Falsified);
    }

    /// A coin passed up goes in behind whatever still waits. That is let out
    /// by the flap opened for the coin, which then falls back into the till,
    /// counted a second time.
    #[test]
    fn what_waits_ahead_of_the_coin_passed_up_breaks_the_loop() {
        let mut s = Session::new(level());
        assert_eq!(run(&mut s, "SCSK"), "cs");
        assert_eq!((reads(s.machine()), till(&s)), ((SHUT, 1), 1));
        // One coin went in and came back, and it has been counted twice.
        assert_eq!(s.out_of_pocket(), 0);
        assert_eq!(run(&mut s, "SCK"), "cG");
        assert_eq!(s.verdict(0), Verdict::Falsified);
        assert_eq!(s.verdict(5), Verdict::Falsified);
    }

    /// One turn of the knob on a machine set by hand.
    fn turn_from(flap: u8, paid_at: u8, held: u32, escrow: &str) -> (String, (u8, u8), u32) {
        let mut m = level().machine;
        m.wheels[FLAP.0].pos = flap;
        m.wheels[PAID.0].pos = paid_at;
        m.hoppers[TILL.0].count = held;
        let kind = |c| if c == 'C' { A_COIN } else { A_SLUG };
        m.chutes[ESCROW.0].holds = escrow.chars().map(kind).collect();
        let events = m.press(KNOB);
        assert!(!events.contains(&Event::Jam));
        assert!(m.chute(ESCROW).holds.is_empty());
        (paid(&events), reads(&m), m.hopper(TILL).count)
    }

    /// The whole of what one turn of the knob does, for everything the escrow
    /// can hold. This is the sheet nobody wrote: four instructions, one of
    /// which writes to the end of the program.
    #[test]
    fn what_a_turn_pays_is_decided_by_what_waits() {
        for length in 0..=ROOM {
            for bits in 0..1u32 << length {
                let escrow: String = (0..length)
                    .map(|i| if bits >> i & 1 == 1 { 'C' } else { 'S' })
                    .collect();
                for (flap, paid_at, held) in (0..16).map(|n| (n & 1, n >> 1 & 1, n as u32 >> 2)) {
                    let (mut open, mut count, mut till) = (flap == OPEN, paid_at, held);
                    let mut program: VecDeque<char> = escrow.chars().collect();
                    let mut out = String::new();
                    while let Some(token) = program.pop_front() {
                        let turned_away = open;
                        if turned_away {
                            out.push(token.to_ascii_lowercase());
                        } else {
                            till += 1;
                        }
                        open = token == 'S' && !turned_away;
                        if token == 'C' {
                            count += 1;
                            if count == PRICE {
                                count = 0;
                                out.push('G');
                            }
                        }
                        if turned_away && count == 1 {
                            count = 0;
                            open = true;
                            if till > 0 {
                                till -= 1;
                                program.push_back('C');
                            }
                        }
                    }
                    let want = (out, (u8::from(open), count), till);
                    let got = turn_from(flap, paid_at, held, &escrow);
                    assert_eq!(
                        got, want,
                        "{escrow} with flap {flap}, paid {paid_at}, till {held}"
                    );
                }
            }
        }
    }

    /// A shortest program for each order.
    #[test]
    fn every_order_has_a_program_and_these_are_the_shortest() {
        let l = level();
        let programs: Vec<String> = (0..l.orders.len())
            .map(|i| letters(&shortest(&l, i).expect("it can be done")))
            .collect();
        let want = [
            "CSCK",
            "SCK",
            "SK",
            "SSK",
            "SCKCK",
            "SCSKSCK",
            "SSSKCCSK",
            "SCSSKLCCK",
            "CCCCCCKSCK",
        ];
        assert_eq!(programs, want);
    }

    /// Two coins go in behind an open flap with two slugs in the till. Each
    /// is the odd coin as it leaves, so each has the till pass up a coin
    /// behind the slug that still waits. The slug is let out by the flap
    /// opened for them, and they fall back into the till, counted: a gumball
    /// paid for with two slugs.
    #[test]
    fn coins_passed_up_are_run_like_any_others() {
        let mut s = Session::new(level());
        assert_eq!(run(&mut s, "SSSK"), "s");
        assert_eq!((reads(s.machine()), till(&s)), ((OPEN, 0), 2));
        assert_eq!(run(&mut s, "CCSK"), "ccsG");
        assert_eq!((reads(s.machine()), till(&s)), ((SHUT, 0), 2));
        assert_eq!(s.out_of_pocket(), 0);
        assert_eq!(s.verdict(6), Verdict::Falsified);
    }

    /// A loop that empties the till leaves the flap open, and a coin more in
    /// hand for each slug it passed up. The lever, finding nothing, shuts
    /// the flap, and the gumball is then bought with the machine's own money.
    #[test]
    fn the_lever_shuts_the_flap_a_loop_left_open() {
        let mut s = Session::new(level());
        assert_eq!(run(&mut s, "SCSSK"), "cscc");
        assert_eq!((reads(s.machine()), s.out_of_pocket()), ((OPEN, 0), -2));
        assert_eq!(run(&mut s, "L"), "");
        assert_eq!(reads(s.machine()), (SHUT, 0));
        assert_eq!(run(&mut s, "CCK"), "G");
        assert_eq!(s.verdict(7), Verdict::Falsified);
    }

    #[test]
    fn an_order_is_not_filled_by_paying_for_it() {
        // A gumball and nothing else, honestly bought.
        let mut s = Session::new(level());
        assert_eq!(run(&mut s, "CCK"), "G");
        assert_eq!(s.out_of_pocket(), 2);
        assert!(s.verdicts().iter().all(|&v| v == Verdict::Open));
    }

    /// Put the counter where the designer thought it was, counting a coin
    /// only as it falls into the till, and everything above comes to nothing:
    /// what is turned away was never counted, so there is no odd coin to
    /// void. Nothing done to the mended machine breaks either promise about
    /// money. A slug still reaches the till: that is the flap's fault, and
    /// without the count's it costs the machine nothing.
    #[test]
    fn counted_at_the_till_the_machine_keeps_its_promises() {
        let mut l = level();
        let counts = nudge(PAID, Dir::Forward, 1);
        let count = l
            .machine
            .linkages
            .iter_mut()
            .find(|k| k.effects == [counts]);
        count.expect("a count").pawls.push(pawl(FLAP, OPEN));
        let mut s = Session::new(l.clone());
        assert_eq!(run(&mut s, "SCK"), "c");
        assert_eq!((reads(s.machine()), s.out_of_pocket()), ((SHUT, 0), 0));
        assert_eq!(run(&mut s, "CCK"), "G");
        assert_eq!(shortest(&l, 0), None);
        assert_eq!(shortest(&l, 1), None);
        assert_eq!(shortest(&l, 2).map(|t| letters(&t)), Some("SK".into()));
    }
}
