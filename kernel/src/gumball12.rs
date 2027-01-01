//! The third machine: a vendor that serves itself.
//!
//! One pull of the lever sets a crank turning, and a cam steps it through
//! three jobs: jawbreakers for the tens, gumballs for the units, change for
//! what is left. Used as intended, that is all it does.
//!
//! But the cam rides the same shaft as the two credit wheels, and takes their
//! carry and their borrow as any wheel would. A gumball taken a coin short
//! winds UNITS back past 0; the borrow runs up the shaft, through TENS, and
//! into the cam. What the crank then does is decided by where the wheels were
//! left, so the wheels are no longer a tally. They are a program, and the
//! inputs that set them are how it is written:
//!
//! - UNITS even: jawbreakers for TENS, then gumballs. Nothing more.
//! - UNITS at 9: the gumball gate is locked. Jawbreakers, then nine coins back.
//! - UNITS odd: the last gumball is taken short, in the middle of the cycle.
//!   The borrow knocks the cam past rest and the crank goes round a second
//!   time, with both wheels now reading 9.

use crate::level::{Cost, Goal, Item, Level, Order, Run};
use crate::machine::{
    Dir, Effect, Hopper, HopperId, InputId, Linkage, Machine, Notch, Trigger, Wheel, WheelId,
};

pub const UNITS: WheelId = WheelId(0);
pub const TENS: WheelId = WheelId(1);
pub const CAM: WheelId = WheelId(2);
pub const CRANK: WheelId = WheelId(3);
pub const GUMBALLS: HopperId = HopperId(0);
pub const JAWBREAKERS: HopperId = HopperId(1);
pub const TILL: HopperId = HopperId(2);
pub const COIN: InputId = InputId(0);
pub const KNOB: InputId = InputId(1);
pub const LEVER: InputId = InputId(2);

pub const PLACES: u8 = 10;
/// Where the cam rests, and the three places where a turn of the crank works.
pub const REST: u8 = 0;
pub const CHANGE: u8 = 1;
pub const SELL_GUMBALLS: u8 = 2;
pub const SELL_JAWBREAKERS: u8 = 3;
/// Where the lever leaves the cam. No work is done here; it only gives the
/// cam room to be held at the place below.
pub const WOUND: u8 = 4;
pub const CAM_PLACES: u8 = 5;
pub const CRANK_PLACES: u8 = 2;

pub const GUMBALLS_HELD: u32 = 12;
pub const JAWBREAKERS_HELD: u32 = 18;
pub const TILL_HOLDS: u32 = 10;
/// What every order must come in under.
pub const BUDGET: u32 = 10;

fn nudge(wheel: WheelId, dir: Dir, clicks: u8) -> Effect {
    Effect::Nudge { wheel, dir, clicks }
}

/// One full turn of the crank. It always comes round once, and its coming
/// round is what works the cam's linkages.
fn turn() -> Effect {
    nudge(CRANK, Dir::Forward, CRANK_PLACES)
}

fn pawl(wheel: WheelId, at: u8) -> Notch {
    Notch { wheel, at }
}

/// A linkage worked by a turn of the crank, but only while the cam rests at
/// `place`: a pawl at each of the cam's other places keeps it out. One that
/// does its work ends by holding the cam up a place, against the place every
/// turn lets it down.
fn job(place: u8, guards: &[Notch], work: &[Effect]) -> Linkage {
    let mut pawls: Vec<Notch> = (0..CAM_PLACES)
        .filter(|&at| at != place)
        .map(|at| pawl(CAM, at))
        .collect();
    pawls.extend_from_slice(guards);
    let mut effects = work.to_vec();
    effects.push(nudge(CAM, Dir::Forward, 1));
    Linkage {
        trigger: Trigger::Wrap {
            wheel: CRANK,
            dir: Dir::Forward,
        },
        pawls,
        effects,
    }
}

/// Carry and borrow from `from` to the next wheel up the shaft.
fn shaft(from: WheelId, to: WheelId) -> [Linkage; 2] {
    [Dir::Forward, Dir::Back].map(|dir| Linkage {
        trigger: Trigger::Wrap { wheel: from, dir },
        pawls: vec![],
        effects: vec![nudge(to, dir, 1)],
    })
}

fn pull(text: &'static str, runs: &[(HopperId, u32)]) -> Order {
    Order {
        text,
        goal: Goal::Pull {
            input: LEVER,
            runs: runs
                .iter()
                .map(|&(hopper, count)| Run {
                    item: Item::Hopper(hopper),
                    count,
                })
                .collect(),
            cost: Cost::Worked(COIN),
            under: BUDGET,
        },
    }
}

pub fn level() -> Level {
    let crank_comes_round = Trigger::Wrap {
        wheel: CRANK,
        dir: Dir::Forward,
    };
    let mut linkages = vec![
        Linkage {
            trigger: Trigger::Input(COIN),
            pawls: vec![],
            effects: vec![nudge(UNITS, Dir::Forward, 1)],
        },
        Linkage {
            trigger: Trigger::Input(KNOB),
            pawls: vec![pawl(UNITS, 0)],
            effects: vec![
                nudge(UNITS, Dir::Back, 2),
                Effect::Release { hopper: GUMBALLS },
            ],
        },
        Linkage {
            trigger: Trigger::Input(LEVER),
            pawls: vec![],
            effects: vec![nudge(CAM, Dir::Forward, WOUND), turn()],
        },
    ];
    linkages.extend(shaft(UNITS, TENS));
    linkages.extend(shaft(TENS, CAM));
    // The jobs stand in the table from the top of the cam down. A job that
    // works holds the cam up a place, and the job for that place has by then
    // been passed over, so no turn does two jobs.
    linkages.extend([
        job(
            SELL_JAWBREAKERS,
            &[pawl(TENS, 0)],
            &[
                nudge(TENS, Dir::Back, 1),
                Effect::Release {
                    hopper: JAWBREAKERS,
                },
            ],
        ),
        job(
            SELL_GUMBALLS,
            &[pawl(UNITS, 0), pawl(UNITS, PLACES - 1)],
            &[
                nudge(UNITS, Dir::Back, 2),
                Effect::Release { hopper: GUMBALLS },
            ],
        ),
        job(
            CHANGE,
            &[pawl(UNITS, 0)],
            &[nudge(UNITS, Dir::Back, 1), Effect::Release { hopper: TILL }],
        ),
        Linkage {
            trigger: crank_comes_round,
            pawls: vec![],
            effects: vec![nudge(CAM, Dir::Back, 1)],
        },
        Linkage {
            trigger: crank_comes_round,
            pawls: vec![pawl(CAM, REST)],
            effects: vec![turn()],
        },
    ]);

    Level {
        title: "GUMBALL VENDOR NO. 12",
        manual: &[
            "1. A COIN ADVANCES UNITS ONE PLACE. THE KNOB WINDS UNITS BACK TWO AND RELEASES A GUMBALL. A PAWL LOCKS IT WHILE UNITS RESTS AT 0.",
            "2. UNITS, TENS AND THE CAM SHARE ONE SHAFT. A WHEEL COMING ROUND PAST ITS LAST PLACE CARRIES ONE TO THE NEXT. WOUND BACK PAST 0, IT BORROWS ONE.",
            "3. THE LEVER WINDS THE CAM UP FOUR AND TURNS THE CRANK. EACH TURN LETS THE CAM DOWN ONE, THEN TURNS AGAIN UNLESS THE CAM RESTS AT 0.",
            "4. A TURN THAT DOES ONE OF THESE JOBS HOLDS THE CAM WHERE IT IS:",
            "CAM AT 3: A TEN BUYS A JAWBREAKER, UNLESS TENS RESTS AT 0.",
            "CAM AT 2: TWO UNITS BUY A GUMBALL, UNLESS UNITS RESTS AT 0 OR 9.",
            "CAM AT 1: A UNIT BUYS A COIN BACK, UNLESS UNITS RESTS AT 0.",
        ],
        orders: vec![
            Order {
                text: "A JAWBREAKER COSTS TEN COINS.",
                goal: Goal::Price {
                    hopper: JAWBREAKERS,
                    cost: Cost::Worked(COIN),
                    each: PLACES as u32,
                },
            },
            pull(
                "9 JAWBREAKERS, THEN 9 COINS BACK.",
                &[(JAWBREAKERS, 9), (TILL, 9)],
            ),
            pull(
                "9 JAWBREAKERS, THEN 4 GUMBALLS.",
                &[(JAWBREAKERS, 9), (GUMBALLS, 4)],
            ),
            pull("9 JAWBREAKERS AND NOTHING ELSE.", &[(JAWBREAKERS, 9)]),
            pull(
                "8 JAWBREAKERS, THEN 9 COINS BACK.",
                &[(JAWBREAKERS, 8), (TILL, 9)],
            ),
            pull(
                "9 JAWBREAKERS, 4 GUMBALLS, 9 MORE JAWBREAKERS, 9 COINS.",
                &[(JAWBREAKERS, 9), (GUMBALLS, 4), (JAWBREAKERS, 9), (TILL, 9)],
            ),
        ],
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
                Wheel {
                    name: "CAM",
                    size: CAM_PLACES,
                    pos: REST,
                },
                Wheel {
                    name: "CRANK",
                    size: CRANK_PLACES,
                    pos: 0,
                },
            ],
            hoppers: vec![
                Hopper {
                    name: "GUMBALLS",
                    count: GUMBALLS_HELD,
                },
                Hopper {
                    name: "JAWBREAKERS",
                    count: JAWBREAKERS_HELD,
                },
                Hopper {
                    name: "TILL",
                    count: TILL_HOLDS,
                },
            ],
            chutes: vec![],
            kinds: vec![],
            inputs: vec!["COIN", "KNOB", "LEVER"],
            linkages,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::{cheapest, runs, Session, Verdict};
    use crate::machine::Event;

    const G: HopperId = GUMBALLS;
    const J: HopperId = JAWBREAKERS;
    const C: HopperId = TILL;

    fn input(c: char) -> InputId {
        match c {
            'C' => COIN,
            'K' => KNOB,
            'L' => LEVER,
            _ => panic!("no input {c}"),
        }
    }

    /// Work `tape` and say what its last input paid out.
    fn run(s: &mut Session, tape: &str) -> Vec<(HopperId, u32)> {
        let mut last = Vec::new();
        for c in tape.chars() {
            last = s.press(input(c));
        }
        paid(&last)
    }

    fn paid(events: &[Event]) -> Vec<(HopperId, u32)> {
        runs(events)
            .iter()
            .map(|r| match r.item {
                Item::Hopper(hopper) => (hopper, r.count),
                Item::Token(kind) => panic!("no chute to let {kind:?} out of"),
            })
            .collect()
    }

    fn letters(tape: &[InputId]) -> String {
        tape.iter().map(|i| ['C', 'K', 'L'][i.0]).collect()
    }

    /// What the wheels read: units, tens, cam.
    fn reads(m: &Machine) -> (u8, u8, u8) {
        (m.wheel(UNITS).pos, m.wheel(TENS).pos, m.wheel(CAM).pos)
    }

    /// One pull on a machine whose wheels have been set by hand, with hoppers
    /// that cannot run out.
    fn pull_from(units: u8, tens: u8, cam: u8) -> (Vec<(HopperId, u32)>, (u8, u8, u8)) {
        let mut m = level().machine;
        m.wheels[UNITS.0].pos = units;
        m.wheels[TENS.0].pos = tens;
        m.wheels[CAM.0].pos = cam;
        for h in &mut m.hoppers {
            h.count = 1000;
        }
        let events = m.press(LEVER);
        assert!(!events.contains(&Event::Jam));
        (paid(&events), reads(&m))
    }

    #[test]
    fn an_even_number_of_coins_buys_gumballs_and_nothing_else() {
        for pairs in 0..=4u32 {
            let mut s = Session::new(level());
            let tape = "CC".repeat(pairs as usize) + "L";
            let want: Vec<_> = (pairs > 0).then_some((G, pairs)).into_iter().collect();
            assert_eq!(run(&mut s, &tape), want);
            assert_eq!(reads(s.machine()), (0, 0, REST));
        }
    }

    #[test]
    fn the_cycle_serves_tens_then_units() {
        // Twenty-four coins, set on the wheels by hand to spare the counting.
        let (out, rest) = pull_from(4, 2, REST);
        assert_eq!(out, [(J, 2), (G, 2)]);
        assert_eq!(rest, (0, 0, REST));
    }

    #[test]
    fn a_turn_that_works_holds_the_cam_and_an_idle_one_lets_it_down() {
        let mut s = Session::new(level());
        let events = s.press(COIN);
        assert_eq!(events.len(), 2);
        s.press(COIN);
        let cam: Vec<u8> = s
            .press(LEVER)
            .iter()
            .filter_map(|e| match *e {
                Event::Click { wheel, to, .. } if wheel == CAM => Some(to),
                _ => None,
            })
            .collect();
        // Wound up to 4; let down through 3 with no tens to sell; held once
        // at 2 for the one gumball; then down through 1 to rest.
        assert_eq!(cam, [1, 2, 3, 4, 3, 2, 3, 2, 1, 0]);
    }

    #[test]
    fn a_gumball_taken_short_borrows_all_the_way_up_the_shaft() {
        let mut s = Session::new(level());
        assert_eq!(run(&mut s, "CK"), [(G, 1)]);
        // 000 less one is 499 on a shaft whose top wheel has five places.
        assert_eq!(reads(s.machine()), (9, 9, WOUND));
        // And a coin puts every wheel back.
        s.press(COIN);
        assert_eq!(reads(s.machine()), (0, 0, REST));
    }

    #[test]
    fn one_coin_and_one_pull_send_the_cam_round_twice() {
        let mut s = Session::new(level());
        assert_eq!(run(&mut s, "CL"), [(G, 1), (J, 9), (C, 9)]);
        assert_eq!(reads(s.machine()), (0, 0, REST));
        assert_eq!(s.verdict(0), Verdict::Falsified { cost: 1 });
    }

    /// The whole of what one pull can be made to do, by where the wheels are
    /// left. This is the manual nobody wrote.
    #[test]
    fn what_a_pull_pays_is_decided_by_the_wheels() {
        for cam in [REST, WOUND] {
            for tens in 0..PLACES {
                for units in 0..PLACES {
                    let mut want = Vec::new();
                    if tens > 0 {
                        want.push((J, tens as u32));
                    }
                    if units == PLACES - 1 {
                        // The gate is locked at 9: straight on to the change.
                        want.push((C, 9));
                    } else if units % 2 == 0 {
                        if units > 0 {
                            want.push((G, units as u32 / 2));
                        }
                    } else {
                        // The last gumball is taken short, and round it goes.
                        want.extend([(G, units as u32 / 2 + 1), (J, 9), (C, 9)]);
                    }
                    let (out, rest) = pull_from(units, tens, cam);
                    assert_eq!(out, want, "units {units}, tens {tens}, cam {cam}");
                    assert_eq!(rest, (0, 0, REST));
                }
            }
        }
    }

    /// The cheapest program for each order, in coins first and length second.
    #[test]
    fn every_order_has_a_program_and_these_are_the_cheapest() {
        let l = level();
        let programs: Vec<(u32, String)> = (0..l.orders.len())
            .map(|i| {
                let (cost, tape) = cheapest(&l, i).expect("it can be done");
                (cost, letters(&tape))
            })
            .collect();
        // Fifty-one turns of the knob take TENS round past 0 twice, and the
        // cam with it. See the next test.
        let twice_round = "C".to_string() + &"K".repeat(51) + "LL";
        let want = [
            (1, "CL"),
            (1, "CKL"),
            (2, "CKKCL"),
            (1, &twice_round),
            (1, "CKKKKKKL"),
            (1, "CKKL"),
        ];
        let want: Vec<(u32, String)> = want.iter().map(|&(c, t)| (c, t.to_string())).collect();
        assert_eq!(programs, want);
    }

    /// Two programs for "9 jawbreakers and nothing else", and they share no
    /// idea. One pays the debt back with a second coin, so the carry leaves
    /// UNITS at 0. The other borrows from the cam twice: the lever then winds
    /// a cam that starts a place low, the jawbreaker job is passed over, and
    /// the pull pays change alone and leaves the tens for the next.
    #[test]
    fn one_order_two_programs() {
        let mut s = Session::new(level());
        assert_eq!(run(&mut s, "CKKKKKKC"), []);
        assert_eq!(reads(s.machine()), (0, 9, WOUND));
        assert_eq!(run(&mut s, "L"), [(J, 9)]);
        assert_eq!(s.verdict(3), Verdict::Falsified { cost: 2 });

        let mut s = Session::new(level());
        run(&mut s, &("C".to_string() + &"K".repeat(51)));
        assert_eq!(reads(s.machine()), (9, 9, SELL_JAWBREAKERS));
        assert_eq!(run(&mut s, "L"), [(C, 9)]);
        assert_eq!(reads(s.machine()), (0, 9, REST));
        assert_eq!(run(&mut s, "L"), [(J, 9)]);
        assert_eq!(s.verdict(3), Verdict::Falsified { cost: 1 });
    }

    #[test]
    fn a_session_keeps_the_program_that_filled_an_order() {
        let mut s = Session::new(level());
        run(&mut s, "CKKL");
        assert_eq!(s.verdict(5), Verdict::Falsified { cost: 1 });
        assert_eq!(s.verdict(1), Verdict::Open);
        s.reset();
        assert_eq!(s.verdict(5), Verdict::Open);
        assert_eq!(s.proof(5).map(letters).as_deref(), Some("CKKL"));
        assert_eq!(s.proof(1), None);
    }

    #[test]
    fn an_order_is_not_filled_by_paying_its_price() {
        // Ninety coins and a pull pay nine jawbreakers, as they should.
        let mut s = Session::new(level());
        let out = run(&mut s, &("C".repeat(90) + "L"));
        assert_eq!(out, [(J, 9)]);
        assert_eq!(s.verdict(3), Verdict::Open);
        assert_eq!(s.verdict(0), Verdict::Open);
    }

    /// Take the cam off the shaft and No. 12 is only No. 10 with a motor: the
    /// short gumball still leaves 99 on the wheels, but the cycle runs once.
    #[test]
    fn off_the_shaft_the_cam_goes_round_once() {
        let mut l = level();
        l.machine
            .linkages
            .retain(|k| !matches!(k.trigger, Trigger::Wrap { wheel, .. } if wheel == TENS));
        let mut s = Session::new(l);
        assert_eq!(run(&mut s, "CL"), [(G, 1), (C, 9)]);
        assert_eq!(reads(s.machine()), (0, 9, REST));
    }

    /// And without the pawl at 9 the short gumball is not the last: the gate
    /// goes on selling out of the tens it borrows.
    #[test]
    fn the_pawl_at_nine_is_what_ends_the_gumballs() {
        let mut l = level();
        for k in &mut l.machine.linkages {
            k.pawls.retain(|n| *n != pawl(UNITS, PLACES - 1));
        }
        let mut s = Session::new(l);
        let out = run(&mut s, "CL");
        assert!(out[0].0 == G && out[0].1 > 1, "{out:?}");
    }
}
