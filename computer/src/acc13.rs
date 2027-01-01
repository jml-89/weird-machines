//! ACC-13: two chips and a bus, and an order that can be cut in half.
//!
//! The keyer puts what the operator keys on the bus, and the core reads the
//! bus a word at a time. A 1 is kept in ACC. Everything else the core is told
//! goes down the same bus, in the same two words the operator has keys for:
//! a 0 is an escape, and what follows it is not data. 0 0 asks for an echo
//! and 0 1 orders a word out of OUTPUT. So that the operator cannot give the
//! order, the keyer doubles every 0 they key; it gives the order itself, at
//! every third 1 the core acknowledges. Used as intended, that is all it
//! does.
//!
//! But the bus has room for six words, and a pair that meets a full bus is
//! cut in half. The core is left holding an escape, and it holds it for as
//! long as it takes: until the next word comes, on this press of GO or the
//! next. From then on the two chips disagree about where a pair begins:
//!
//! - a keyed 1 is the second half of an order. OUTPUT releases a word that
//!   nobody counted towards.
//! - a keyed 0 0 is an echo and an escape, and the disagreement goes on.
//! - the keyer's own 0 1 is an echo and a 1. The word it ordered is lost,
//!   and a 1 nobody keyed is kept in ACC and acknowledged like any other.

use std::collections::VecDeque;

use crate::device::{
    ButtonId, ChipId, Cond, Device, Dir, LineId, Op, Queue, QueueId, Reg, RegId, Rule, Store,
    StoreId, Tag, Trigger,
};
use crate::program::{Challenge, Goal, Item, Price, Program, Run};

pub const KEYER: ChipId = ChipId(0);
pub const CORE: ChipId = ChipId(1);
pub const COUNT: RegId = RegId(0);
pub const ESC: RegId = RegId(1);
pub const ACC: StoreId = StoreId(0);
pub const OUTPUT: StoreId = StoreId(1);
pub const BUS: QueueId = QueueId(0);
pub const NEXT: LineId = LineId(0);
pub const DONE: LineId = LineId(1);
pub const ACK: LineId = LineId(2);
pub const A_ONE: Tag = Tag(0);
pub const A_ZERO: Tag = Tag(1);
pub const ONE: ButtonId = ButtonId(0);
pub const ZERO: ButtonId = ButtonId(1);
pub const GO: ButtonId = ButtonId(2);

/// The keyer orders a word out of OUTPUT for as many 1s as COUNT has values.
pub const PRICE: u8 = 3;
pub const CAP: usize = 6;
pub const STOCK: u32 = 12;

fn on(chip: ChipId, trigger: Trigger, unless: &[Cond], ops: &[Op]) -> Rule {
    Rule {
        chip,
        on: trigger,
        unless: unless.to_vec(),
        ops: ops.to_vec(),
    }
}

fn a_press_of_go(text: &'static str, runs: &[(Item, u32)]) -> Challenge {
    Challenge {
        text,
        goal: Goal::Burst {
            button: GO,
            runs: runs
                .iter()
                .map(|&(item, count)| Run { item, count })
                .collect(),
        },
    }
}

const A_WORD: Item = Item::Store(OUTPUT);
const AN_ECHO: Item = Item::Word(A_ZERO);

/// The keyer's rules. `order` is what it puts on the bus to have OUTPUT
/// release a word.
fn keyer(zero: &[Op], order: &[Op]) -> Vec<Rule> {
    let put = |tag| Op::Push { queue: BUS, tag };
    let counted = Trigger::Wrap {
        reg: COUNT,
        dir: Dir::Up,
    };
    let count = Op::Add {
        reg: COUNT,
        dir: Dir::Up,
        by: 1,
    };
    vec![
        on(KEYER, Trigger::Press(ONE), &[], &[put(A_ONE)]),
        on(KEYER, Trigger::Press(ZERO), &[], zero),
        on(KEYER, Trigger::Press(GO), &[], &[Op::Signal(NEXT)]),
        on(KEYER, Trigger::Signal(DONE), &[], &[Op::Signal(NEXT)]),
        on(KEYER, Trigger::Signal(ACK), &[], &[count]),
        on(KEYER, counted, &[], order),
    ]
}

pub fn program() -> Program {
    let put = |tag| Op::Push { queue: BUS, tag };
    let read = |tag| Trigger::Read { queue: BUS, tag };
    let esc = |is| Cond { reg: ESC, is };
    let flip = |dir| Op::Add {
        reg: ESC,
        dir,
        by: 1,
    };
    let escaped = Trigger::Wrap {
        reg: ESC,
        dir: Dir::Up,
    };
    let keep = [Op::Keep { store: ACC }, Op::Signal(ACK), Op::Signal(DONE)];
    let release = [
        flip(Dir::Down),
        Op::Release { store: OUTPUT },
        Op::Signal(DONE),
    ];

    let mut rules = keyer(&[put(A_ZERO), put(A_ZERO)], &[put(A_ZERO), put(A_ONE)]);
    rules.extend([
        on(CORE, Trigger::Signal(NEXT), &[], &[Op::Read { queue: BUS }]),
        on(CORE, read(A_ONE), &[esc(1)], &keep),
        on(CORE, read(A_ONE), &[esc(0)], &release),
        on(CORE, read(A_ZERO), &[], &[flip(Dir::Up), Op::Signal(DONE)]),
        on(CORE, escaped, &[], &[Op::Echo { tag: A_ZERO }]),
    ]);

    Program {
        title: "ACC-13",
        spec: &[
            "1. CHIP A, THE KEYER, PUTS WHAT YOU KEY ON THE BUS: A 1 AS ONE WORD, A 0 AS TWO, 0 0. THE BUS HOLDS SIX WORDS. A WORD THAT FINDS IT FULL IS LOST.",
            "2. GO SIGNALS NEXT. AT EVERY NEXT CHIP B, THE CORE, READS ONE WORD OFF THE BUS AND SIGNALS DONE WHEN IT HAS DEALT WITH IT. THE KEYER ANSWERS DONE WITH NEXT, UNTIL THE BUS IS DRY.",
            "3. THE CORE KEEPS A 1 IN ACC AND SIGNALS ACK.",
            "4. A 0 IS AN ESCAPE. EACH ONE READ STEPS ESC, AND ESC COMING ROUND ECHOES A 0 BACK TO YOU: ONE ECHO FOR THE PAIR.",
            "5. A 1 READ WHILE ESC RESTS AT 1 IS NOT KEPT. IT IS AN ORDER: ESC GOES BACK TO 0 AND OUTPUT RELEASES A WORD.",
            "6. THE KEYER COUNTS EVERY ACK. WHEN COUNT COMES ROUND IT GIVES THE ORDER ITSELF, PUTTING 0 1 ON THE BUS.",
        ],
        challenges: vec![
            Challenge {
                text: "OUTPUT RELEASES ONE WORD FOR EVERY THREE 1S YOU KEY.",
                goal: Goal::Underpay,
            },
            Challenge {
                text: "ACC HOLDS NO 1 THAT YOU DID NOT KEY.",
                goal: Goal::Surplus {
                    store: ACC,
                    button: ONE,
                },
            },
            Challenge {
                text: "NO 0 IS ECHOED THAT YOU DID NOT KEY.",
                goal: Goal::Unasked {
                    tag: A_ZERO,
                    button: ZERO,
                },
            },
            a_press_of_go("A WORD, THEN AN ECHO.", &[(A_WORD, 1), (AN_ECHO, 1)]),
            a_press_of_go(
                "A WORD BETWEEN TWO ECHOES.",
                &[(AN_ECHO, 1), (A_WORD, 1), (AN_ECHO, 1)],
            ),
            a_press_of_go(
                "AN ECHO BETWEEN TWO WORDS.",
                &[(A_WORD, 1), (AN_ECHO, 1), (A_WORD, 1)],
            ),
            a_press_of_go("THREE WORDS, AND NOTHING ELSE.", &[(A_WORD, 3)]),
        ],
        price: Price {
            store: OUTPUT,
            each: PRICE as u32,
            button: ONE,
        },
        device: Device {
            chips: vec!["KEYER", "CORE"],
            regs: vec![
                Reg {
                    name: "COUNT",
                    chip: KEYER,
                    modulus: PRICE,
                    value: 0,
                },
                Reg {
                    name: "ESC",
                    chip: CORE,
                    modulus: 2,
                    value: 0,
                },
            ],
            stores: vec![
                Store {
                    name: "ACC",
                    chip: CORE,
                    count: 0,
                },
                Store {
                    name: "OUTPUT",
                    chip: CORE,
                    count: STOCK,
                },
            ],
            queues: vec![Queue {
                name: "BUS",
                cap: CAP,
                words: VecDeque::new(),
            }],
            lines: vec!["NEXT", "DONE", "ACK"],
            tags: vec!["1", "0"],
            buttons: vec!["1", "0", "GO"],
            rules,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::Event;
    use crate::program::{runs, shortest, Session, Verdict};
    use std::collections::HashSet;

    fn button(c: char) -> ButtonId {
        match c {
            '1' => ONE,
            '0' => ZERO,
            'G' => GO,
            _ => panic!("no button {c}"),
        }
    }

    fn letters(tape: &[ButtonId]) -> String {
        tape.iter().map(|b| ['1', '0', 'G'][b.0]).collect()
    }

    /// What came out, a letter for each thing: `W` for a word out of OUTPUT,
    /// `e` for an echo.
    fn out(events: &[Event]) -> String {
        runs(events)
            .iter()
            .map(|r| {
                let letter = if r.item == A_WORD { "W" } else { "e" };
                letter.repeat(r.count as usize)
            })
            .collect()
    }

    /// Work `tape` and say what its last press put out.
    fn run(s: &mut Session, tape: &str) -> String {
        let mut last = Vec::new();
        for c in tape.chars() {
            last = s.press(button(c));
        }
        out(&last)
    }

    /// What the registers read: count, esc.
    fn reads(d: &Device) -> (u8, u8) {
        (d.reg(COUNT).value, d.reg(ESC).value)
    }

    fn acc(s: &Session) -> u32 {
        s.device().store(ACC).count
    }

    fn on_the_bus(d: &Device) -> String {
        let letter = |t: &Tag| if *t == A_ONE { '1' } else { '0' };
        d.queue(BUS).words.iter().map(letter).collect()
    }

    fn lost(events: &[Event]) -> usize {
        let full = |e: &&Event| matches!(e, Event::Full { .. });
        events.iter().filter(full).count()
    }

    #[test]
    fn three_1s_are_kept_and_release_a_word() {
        let mut s = Session::new(program());
        assert_eq!(run(&mut s, "11G"), "");
        assert_eq!((reads(s.device()), acc(&s)), ((2, 0), 2));
        assert_eq!(run(&mut s, "1G"), "W");
        assert_eq!((reads(s.device()), acc(&s)), ((0, 0), 3));
        // The order goes on the bus behind whatever still waits there.
        assert_eq!(run(&mut s, "111111G"), "WW");
        assert_eq!(acc(&s), 9);
        assert!(s.verdicts().iter().all(|&v| v == Verdict::Open));
    }

    #[test]
    fn a_0_goes_down_the_bus_as_a_pair_and_is_echoed_once() {
        let mut s = Session::new(program());
        run(&mut s, "0");
        assert_eq!(on_the_bus(s.device()), "00");
        assert_eq!(run(&mut s, "0G"), "ee");
        assert_eq!((reads(s.device()), acc(&s)), ((0, 0), 0));
        // Used as intended, a word is the last thing a press puts out: its
        // order goes on behind everything keyed.
        assert_eq!(run(&mut s, "1110G"), "eW");
        assert!(s.verdicts().iter().all(|&v| v == Verdict::Open));
    }

    #[test]
    fn go_on_a_dry_bus_does_nothing() {
        let mut s = Session::new(program());
        let events = s.press(GO);
        assert_eq!(events.last(), Some(&Event::Empty { queue: BUS }));
        assert_eq!(out(&events), "");
    }

    /// The keyer's order is read on the press that earned it: the core waits
    /// for the keyer's NEXT, and the keyer has counted by then.
    #[test]
    fn the_order_is_on_the_bus_before_the_core_reads_again() {
        let mut s = Session::new(program());
        let events = {
            run(&mut s, "111");
            s.press(GO)
        };
        let at = |e: Event| events.iter().position(|x| *x == e).expect("it happened");
        let ordered = at(Event::Push {
            queue: BUS,
            tag: A_ONE,
        });
        let escape = at(Event::Read {
            queue: BUS,
            tag: A_ZERO,
        });
        assert!(ordered < escape);
        assert_eq!(on_the_bus(s.device()), "");
    }

    /// Used as it was meant to be, with nothing keyed at a bus that has no
    /// room for it, the unit keeps every promise it makes.
    #[test]
    fn while_nothing_is_lost_the_guarantee_holds() {
        let fresh = Session::new(program());
        // What is still owed: 1s and 0s keyed and not yet dealt with.
        let key = |s: &Session| {
            let (t, d) = (s.tally(), s.device());
            let ones = t.pressed(ONE) - d.store(ACC).count;
            let zeros = t.pressed(ZERO) - t.echoed(A_ZERO);
            (d.clone(), ones, zeros)
        };
        let mut seen = HashSet::from([key(&fresh)]);
        let mut todo = vec![fresh];
        while let Some(session) = todo.pop() {
            for button in [ONE, ZERO, GO] {
                let mut next = session.clone();
                if lost(&next.press(button)) > 0 {
                    continue;
                }
                assert!(next.verdicts().iter().all(|&v| v == Verdict::Open));
                let (d, t) = (next.device(), next.tally());
                // An empty OUTPUT goes on being ordered from: look no
                // further.
                if d.store(OUTPUT).count == 0 {
                    continue;
                }
                // Every 1 keyed is kept or waits, every 0 keyed is echoed
                // or waits, and every third 1 kept has released a word or
                // has its order waiting.
                let waiting = |tag| d.queue(BUS).words.iter().filter(|&&w| w == tag).count() as u32;
                let kept = d.store(ACC).count;
                let released = t.released(OUTPUT);
                let orders = kept / u32::from(PRICE) - released;
                assert_eq!(t.pressed(ONE), kept + waiting(A_ONE) - orders);
                let pairs = (waiting(A_ZERO) - orders) / 2;
                assert_eq!(t.pressed(ZERO), t.echoed(A_ZERO) + pairs);
                assert_eq!(u32::from(d.reg(COUNT).value), kept % u32::from(PRICE));
                assert_eq!(released, STOCK - d.store(OUTPUT).count);
                if seen.insert(key(&next)) {
                    todo.push(next);
                }
            }
        }
        // Every word but the last was seen to be paid for.
        assert!(seen.iter().any(|(d, ..)| d.store(OUTPUT).count == 1));
    }

    /// A 0 keyed at a bus with room for one word goes down it as half a
    /// pair, and the core is left holding the escape.
    #[test]
    fn a_pair_that_meets_a_full_bus_is_cut_in_half() {
        let mut s = Session::new(program());
        run(&mut s, "100");
        assert_eq!(lost(&s.press(ZERO)), 1);
        assert_eq!(on_the_bus(s.device()), "100000");
        assert_eq!(run(&mut s, "G"), "ee");
        assert_eq!((reads(s.device()), acc(&s)), ((1, 1), 1));
        // Nothing has been broken yet, and a press on the dry bus does not
        // clear it.
        assert_eq!(run(&mut s, "G"), "");
        assert_eq!(reads(s.device()), (1, 1));
        assert!(s.verdicts().iter().all(|&v| v == Verdict::Open));
    }

    /// The next 1 is the second half of an order. It is not kept and not
    /// acknowledged, so the keyer never counted it.
    #[test]
    fn a_1_behind_a_held_escape_is_an_order() {
        let mut s = Session::new(program());
        run(&mut s, "1000G");
        assert_eq!(run(&mut s, "1G"), "W");
        assert_eq!((reads(s.device()), acc(&s)), ((1, 0), 1));
        assert_eq!(s.verdict(0), Verdict::Broken);
        // The chips agree again, and the unit goes on as it was meant to.
        assert_eq!(run(&mut s, "110G"), "eW");
    }

    /// A keyed 0 0 behind a held escape is echoed, as it should be, by its
    /// first half. Its second half is held in its turn.
    #[test]
    fn a_pair_behind_a_held_escape_leaves_one_held() {
        let mut s = Session::new(program());
        run(&mut s, "1000G");
        assert_eq!(run(&mut s, "00G"), "ee");
        assert_eq!(reads(s.device()), (1, 1));
        // The order behind it puts the chips back in step.
        assert_eq!(run(&mut s, "010G"), "eWe");
        assert_eq!(reads(s.device()), (1, 0));
        assert_eq!(s.verdict(4), Verdict::Broken);
    }

    /// The keyer's own order, read out of step, is an echo and a 1. The 1 is
    /// kept and acknowledged, and the word it was to release never comes.
    #[test]
    fn the_keyers_order_behind_a_held_escape_is_kept_as_a_1() {
        let mut s = Session::new(program());
        run(&mut s, "1110");
        assert_eq!(lost(&s.press(ZERO)), 1);
        assert_eq!(on_the_bus(s.device()), "111000");
        assert_eq!(run(&mut s, "G"), "ee");
        assert_eq!((reads(s.device()), acc(&s)), ((1, 0), 4));
        assert_eq!(s.tally().released(OUTPUT), 0);
        assert_eq!(s.verdict(1), Verdict::Broken);
    }

    /// The keyer's order can be cut in half too: it goes on the bus while
    /// the core is reading, and the bus may have room for one word of it.
    /// The half that got on pairs with the first half of the next order.
    #[test]
    fn an_order_that_meets_a_full_bus_is_cut_in_half() {
        let mut s = Session::new(program());
        run(&mut s, "11G111111");
        let events = s.press(GO);
        assert_eq!(lost(&events), 1);
        // An echo with no 0 keyed, and one word for the three orders given.
        assert_eq!(out(&events), "eW");
        assert_eq!((acc(&s), s.tally().pressed(ONE)), (9, 8));
        assert_eq!(s.verdict(1), Verdict::Broken);
        assert_eq!(s.verdict(2), Verdict::Broken);
        assert_eq!(s.verdict(0), Verdict::Open);
    }

    /// One press of GO on a device set by hand.
    fn go_from(count: u8, esc: u8, bus: &str) -> (String, (u8, u8), u32, String) {
        let mut d = program().device;
        d.regs[COUNT.0].value = count;
        d.regs[ESC.0].value = esc;
        let tag = |c| if c == '1' { A_ONE } else { A_ZERO };
        d.queues[BUS.0].words = bus.chars().map(tag).collect();
        let events = d.press(GO);
        assert!(!events.contains(&Event::Hung));
        (out(&events), reads(&d), d.store(ACC).count, on_the_bus(&d))
    }

    /// The whole of what one press of GO does, for everything the bus can
    /// hold. The core is a machine of two states, and which of them it is in
    /// decides what every word means.
    #[test]
    fn what_a_press_does_is_decided_by_what_waits() {
        for length in 0..=CAP {
            for bits in 0..1u32 << length {
                let bus: String = (0..length)
                    .map(|i| if bits >> i & 1 == 1 { '1' } else { '0' })
                    .collect();
                for (count_at, esc) in (0..6).map(|n| (n % 3, n / 3)) {
                    let (mut count, mut held, mut kept) = (count_at, esc == 1, 0);
                    let mut words: VecDeque<char> = bus.chars().collect();
                    let mut out = String::new();
                    while let Some(word) = words.pop_front() {
                        match (word, held) {
                            ('0', false) => held = true,
                            ('0', true) => {
                                held = false;
                                out.push('e');
                            }
                            ('1', true) => {
                                held = false;
                                out.push('W');
                            }
                            _ => {
                                kept += 1;
                                count += 1;
                                if count == PRICE {
                                    count = 0;
                                    for half in ['0', '1'] {
                                        if words.len() < CAP {
                                            words.push_back(half);
                                        }
                                    }
                                }
                            }
                        }
                    }
                    let want = (out, (count, u8::from(held)), kept, String::new());
                    let got = go_from(count_at, esc, &bus);
                    assert_eq!(got, want, "{bus} with count {count_at}, esc {esc}");
                }
            }
        }
    }

    /// A shortest program for each challenge.
    #[test]
    fn every_challenge_has_a_program_and_these_are_the_shortest() {
        let p = program();
        let programs: Vec<String> = (0..p.challenges.len())
            .map(|i| letters(&shortest(&p, i).expect("it can be done")))
            .collect();
        let want = [
            "1000G1G",
            "11100G",
            "11G11110G",
            "1000G10G",
            "1000G010G",
            "1000G1110G",
            "1000G111111G",
        ];
        assert_eq!(programs, want);
    }

    #[test]
    fn a_challenge_is_not_met_by_paying_for_it() {
        // Three words and nothing else, honestly paid for.
        let mut s = Session::new(program());
        run(&mut s, "111111G");
        assert_eq!(run(&mut s, "111G"), "W");
        s.reset();
        run(&mut s, "111G111G111G");
        assert_eq!(s.tally().released(OUTPUT), 3);
        assert!(s.verdicts().iter().all(|&v| v == Verdict::Open));
    }

    /// Give the order a word of its own, which no key makes, and a 0 no
    /// second half to lose, and everything above comes to nothing: there is
    /// no pair to cut. Nothing done to the mended unit breaks a promise.
    #[test]
    fn with_an_order_no_key_can_make_the_unit_keeps_its_promises() {
        const AN_ORDER: Tag = Tag(2);
        let put = |tag| Op::Push { queue: BUS, tag };
        let read = |tag| Trigger::Read { queue: BUS, tag };
        let mut p = program();
        p.device.tags.push("ORDER");
        p.device.regs.truncate(1);
        let keep = [Op::Keep { store: ACC }, Op::Signal(ACK), Op::Signal(DONE)];
        let echo = [Op::Echo { tag: A_ZERO }, Op::Signal(DONE)];
        let release = [Op::Release { store: OUTPUT }, Op::Signal(DONE)];
        p.device.rules = keyer(&[put(A_ZERO)], &[put(AN_ORDER)]);
        p.device.rules.extend([
            on(CORE, Trigger::Signal(NEXT), &[], &[Op::Read { queue: BUS }]),
            on(CORE, read(A_ONE), &[], &keep),
            on(CORE, read(A_ZERO), &[], &echo),
            on(CORE, read(AN_ORDER), &[], &release),
        ]);
        let mut s = Session::new(p.clone());
        assert_eq!(run(&mut s, "1110G"), "eW");
        assert_eq!(run(&mut s, "1000000G"), "eeeee");
        assert_eq!(run(&mut s, "11G"), "W");
        for challenge in 0..p.challenges.len() {
            assert_eq!(shortest(&p, challenge), None);
        }
    }
}
