//! ACC-13: an accumulator unit that makes the bits it was built to conserve.
//!
//! Nothing is counted at the keys. A loaded bit waits in the queue, in the
//! order it was loaded, until GO is pressed; then the clock runs the queue
//! out, a gate at its mouth sends the zero-bits back to you, and the one-bits
//! are counted as they leave for ACC. A bit turned back voids the count, and
//! ACC hands the odd one-bit back the only way out there is: up into the queue
//! and out by the gate. Used as intended, that is all it does.
//!
//! But a queue is blind. The gate cannot be told what a bit is until the bit
//! has left, and by then it has gone the way the gate stood. So the zero-bit
//! leaves for ACC, and the gate it swung catches whatever was behind it. What
//! waits in the queue is no longer data. It is a program, run a bit at a time:
//!
//! - gate at 0, a one-bit: kept and counted.
//! - gate at 0, a zero-bit: kept, and the gate opens.
//! - gate at 1, a zero-bit: back to you. The gate shuts.
//! - gate at 1, a one-bit: counted, and back to you. The gate shuts. If that
//!   was the odd one-bit, the count is voided: ACC gives a one-bit up to the
//!   back of the queue, and the gate opens again to let it out.
//!
//! The last of those writes to the program while it runs. The bit given up is
//! counted on its way out like any other. With nothing ahead of it, it is the
//! odd one-bit in its turn and ACC gives up another: a loop, which runs until
//! ACC is empty. With something ahead of it, that is what the open gate
//! catches, and the bit falls back into the ACC it came from. And ACC is a
//! store. A zero-bit that falls into it is a one-bit from then on.

use std::collections::VecDeque;

use crate::device::{
    ButtonId, Cond, Dest, Device, Dir, Op, Queue, QueueId, Reg, RegId, Rule, Store, StoreId, Tag,
    Trigger,
};
use crate::program::{Challenge, Goal, Item, Program, Run};

pub const GATE: RegId = RegId(0);
pub const COUNT: RegId = RegId(1);
pub const RUN: RegId = RegId(2);
pub const CLOCK: RegId = RegId(3);
pub const OUTPUT: StoreId = StoreId(0);
pub const ACC: StoreId = StoreId(1);
pub const QUEUE: QueueId = QueueId(0);
pub const A_ONE: Tag = Tag(0);
pub const A_ZERO: Tag = Tag(1);
pub const ONE: ButtonId = ButtonId(0);
pub const ZERO: ButtonId = ButtonId(1);
pub const GO: ButtonId = ButtonId(2);
pub const STEP: ButtonId = ButtonId(3);

/// Where the gate sends a bit: on to ACC, or back out to you.
pub const KEEP: u8 = 0;
pub const BACK: u8 = 1;
/// A word out of OUTPUT is released for as many one-bits as COUNT has values.
pub const PRICE: u8 = 2;
pub const CAP: usize = 6;
pub const STOCK: u32 = 12;

fn cond(reg: RegId, is: u8) -> Cond {
    Cond { reg, is }
}

fn add(reg: RegId, dir: Dir, by: u8) -> Op {
    Op::Add { reg, dir, by }
}

/// Bring a register of two values to `to`, if it is not there already.
fn set(reg: RegId, to: u8) -> (Cond, Op) {
    let dir = if to == 1 { Dir::Up } else { Dir::Down };
    (cond(reg, to), add(reg, dir, 1))
}

/// One tick of the clock. Its coming round is what lets a bit leave.
fn tick() -> Op {
    add(CLOCK, Dir::Up, 2)
}

fn on(trigger: Trigger, unless: &[Cond], ops: &[Op]) -> Rule {
    Rule {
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

const OUT_WORD: Item = Item::Store(OUTPUT);
const ONE_BACK: Item = Item::Word(A_ONE);
const ZERO_BACK: Item = Item::Word(A_ZERO);

pub fn program() -> Program {
    let put = |tag| Op::Push { queue: QUEUE, tag };
    let popped = |tag| Trigger::Popped { queue: QUEUE, tag };
    let ticked = Trigger::Wrap {
        reg: CLOCK,
        dir: Dir::Up,
    };
    let counted = Trigger::Wrap {
        reg: COUNT,
        dir: Dir::Up,
    };
    let out_port = Trigger::Arrived { at: Dest::Out };
    let dry = Trigger::Empty { queue: QUEUE };
    let pop = |to| Op::Pop { queue: QUEUE, to };
    let (gate_back, back) = set(GATE, BACK);
    let (gate_keep, keep) = set(GATE, KEEP);
    let (running, run) = set(RUN, 1);
    let (stopped, stop) = set(RUN, 0);
    let nothing_counted = cond(COUNT, 0);
    // Voiding the count: it goes back one and ACC gives a one-bit up into the
    // queue. The gate is at 0 whenever this is done, and is swung to 1 to let
    // the bit out.
    let void = [
        add(COUNT, Dir::Down, 1),
        Op::Move {
            store: ACC,
            queue: QUEUE,
            tag: A_ONE,
        },
        add(GATE, Dir::Up, 1),
    ];
    let void_and_tick = [void[0], void[1], void[2], tick()];

    let rules = vec![
        on(Trigger::Press(ONE), &[], &[put(A_ONE)]),
        on(Trigger::Press(ZERO), &[], &[put(A_ZERO)]),
        on(Trigger::Press(GO), &[running], &[run, tick()]),
        // The clock is ticked first and answered afterwards, so the gate is
        // at 1 by the time the bit leaves.
        on(Trigger::Press(STEP), &[], &[tick()]),
        on(Trigger::Press(STEP), &[gate_back], &[back]),
        on(ticked, &[cond(GATE, BACK)], &[pop(Dest::Store(ACC))]),
        on(ticked, &[cond(GATE, KEEP)], &[pop(Dest::Out)]),
        on(popped(A_ZERO), &[gate_back], &[back]),
        on(popped(A_ONE), &[stopped], &[add(COUNT, Dir::Up, 1)]),
        on(popped(A_ONE), &[stopped], &[tick()]),
        on(popped(A_ZERO), &[stopped], &[tick()]),
        on(out_port, &[gate_keep], &[keep]),
        on(out_port, &[stopped, nothing_counted], &void),
        on(counted, &[], &[Op::Dispense { store: OUTPUT }]),
        // STEP found nothing waiting.
        on(dry, &[running, gate_keep], &[keep]),
        on(dry, &[running, nothing_counted], &void_and_tick),
        on(dry, &[stopped], &[stop]),
    ];

    Program {
        title: "ACC-13",
        spec: &[
            "1. THE ONE AND ZERO KEYS LOAD BITS ALIKE. THEY WAIT IN THE QUEUE, SIX AT MOST, AND LEAVE IT IN THE ORDER THEY WERE LOADED.",
            "2. A TICK OF CLOCK LETS ONE LEAVE: ON TO ACC WHILE GATE RESTS AT 0, OUT AND BACK TO YOU WHILE IT RESTS AT 1.",
            "3. A ZERO-BIT LEAVING THE QUEUE SETS GATE TO 1. ANY BIT LEAVING BY THE OUT PORT SETS IT BACK TO 0.",
            "4. GO SETS RUN TO 1 AND TICKS CLOCK. WHILE RUN RESTS AT 1, EVERY BIT LEAVING THE QUEUE TICKS CLOCK AGAIN AND EVERY ONE-BIT LEAVING IT STEPS COUNT. THE QUEUE RUNNING DRY SETS RUN TO 0.",
            "5. COUNT COMING ROUND RELEASES A WORD FROM OUTPUT.",
            "6. A BIT TURNED BACK VOIDS THE COUNT. IF ONE LEAVES BY THE OUT PORT WHILE RUN AND COUNT BOTH REST AT 1, COUNT GOES BACK TO 0, ACC GIVES A ONE-BIT UP INTO THE QUEUE, AND GATE IS SET TO 1 TO LET IT OUT.",
            "7. STEP SETS GATE TO 1 AND TICKS CLOCK. IF IT FINDS THE QUEUE DRY, GATE GOES BACK TO 0. IF COUNT THEN RESTS AT 1, THE COUNT IS VOIDED AS IN 6 AND CLOCK TICKS AGAIN.",
        ],
        challenges: vec![
            Challenge {
                text: "EACH WORD OUT OF OUTPUT COSTS TWO ONE-BITS.",
                goal: Goal::Cost {
                    store: OUTPUT,
                    each: PRICE as u32,
                },
            },
            Challenge {
                text: "YOU NEVER GET BACK MORE ONE-BITS THAN YOU FED IN.",
                goal: Goal::Gain,
            },
            a_press_of_go("ONE ZERO-BIT BACK.", &[(ZERO_BACK, 1)]),
            a_press_of_go("ONE ONE-BIT BACK, AND NO MORE.", &[(ONE_BACK, 1)]),
            a_press_of_go("A ONE-BIT BACK, THEN A WORD FROM OUTPUT.", &[(ONE_BACK, 1), (OUT_WORD, 1)]),
            a_press_of_go(
                "2 ONE-BITS BACK, A ZERO-BIT BACK, THEN A WORD FROM OUTPUT.",
                &[(ONE_BACK, 2), (ZERO_BACK, 1), (OUT_WORD, 1)],
            ),
            a_press_of_go("A WORD FROM OUTPUT, AND NOTHING ELSE.", &[(OUT_WORD, 1)]),
            a_press_of_go("8 ONE-BITS BACK: MORE THAN THE QUEUE HOLDS.", &[(ONE_BACK, 8)]),
        ],
        conserved: A_ONE,
        device: Device {
            regs: vec![
                Reg {
                    name: "GATE",
                    modulus: 2,
                    value: KEEP,
                },
                Reg {
                    name: "COUNT",
                    modulus: PRICE,
                    value: 0,
                },
                Reg {
                    name: "RUN",
                    modulus: 2,
                    value: 0,
                },
                Reg {
                    name: "CLOCK",
                    modulus: 2,
                    value: 0,
                },
            ],
            stores: vec![
                Store {
                    name: "OUTPUT",
                    count: STOCK,
                },
                Store {
                    name: "ACC",
                    count: 0,
                },
            ],
            queues: vec![Queue {
                name: "QUEUE",
                cap: CAP,
                words: VecDeque::new(),
            }],
            tags: vec!["ONE", "ZERO"],
            buttons: vec!["ONE", "ZERO", "GO", "STEP"],
            rules,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::{Device, Event};
    use crate::program::{runs, shortest, Session, Verdict};
    use std::collections::HashSet;

    fn button(c: char) -> ButtonId {
        match c {
            '1' => ONE,
            '0' => ZERO,
            'G' => GO,
            'T' => STEP,
            _ => panic!("no button {c}"),
        }
    }

    fn letters(tape: &[ButtonId]) -> String {
        tape.iter().map(|b| ['1', '0', 'G', 'T'][b.0]).collect()
    }

    /// What came out, a letter for each thing: `1` and `0` for a one-bit and a
    /// zero-bit let back out of the queue, `W` for a word out of OUTPUT.
    fn out(events: &[Event]) -> String {
        runs(events)
            .iter()
            .map(|r| {
                let letter = match r.item {
                    ONE_BACK => "1",
                    ZERO_BACK => "0",
                    _ => "W",
                };
                letter.repeat(r.count as usize)
            })
            .collect()
    }

    /// Work `tape` and say what its last press let out.
    fn run(s: &mut Session, tape: &str) -> String {
        let mut last = Vec::new();
        for c in tape.chars() {
            last = s.press(button(c));
        }
        out(&last)
    }

    /// What the registers read: gate, count.
    fn reads(d: &Device) -> (u8, u8) {
        (d.reg(GATE).value, d.reg(COUNT).value)
    }

    fn acc(s: &Session) -> u32 {
        s.device().store(ACC).count
    }

    fn queued(d: &Device) -> String {
        let letter = |t: &Tag| if *t == A_ONE { '1' } else { '0' };
        d.queue(QUEUE).words.iter().map(letter).collect()
    }

    #[test]
    fn two_one_bits_release_a_word_and_acc_keeps_them() {
        let mut s = Session::new(program());
        assert_eq!(run(&mut s, "11G"), "W");
        assert_eq!(run(&mut s, "1111G"), "WW");
        assert_eq!((acc(&s), s.held()), (6, 6));
        assert_eq!(reads(s.device()), (KEEP, 0));
        assert!(s.verdicts().iter().all(|&v| v == Verdict::Open));
    }

    #[test]
    fn step_gives_back_what_waits_a_bit_at_a_time() {
        let mut s = Session::new(program());
        assert_eq!(run(&mut s, "101T"), "1");
        assert_eq!(queued(s.device()), "01");
        assert_eq!(run(&mut s, "T"), "0");
        assert_eq!(run(&mut s, "T"), "1");
        // Nothing was counted, nothing kept, and the gate is at 0 again.
        assert_eq!(reads(s.device()), (KEEP, 0));
        assert_eq!((acc(&s), s.held()), (0, 0));
        // Finding nothing, it leaves the gate as it found it.
        assert_eq!(run(&mut s, "T"), "");
        assert_eq!(reads(s.device()), (KEEP, 0));
        assert_eq!(run(&mut s, "11G"), "W");
    }

    #[test]
    fn the_odd_one_bit_is_kept_until_step_asks_for_it() {
        let mut s = Session::new(program());
        assert_eq!(run(&mut s, "1G"), "");
        assert_eq!(reads(s.device()), (KEEP, 1));
        // With a bit waiting STEP gives that one back, not the odd one.
        assert_eq!(run(&mut s, "1T"), "1");
        assert_eq!((reads(s.device()), acc(&s)), ((KEEP, 1), 1));
        // The odd one goes up into the queue and out by the gate.
        let events = s.press(STEP);
        let moved = Event::Move {
            store: ACC,
            queue: QUEUE,
            tag: A_ONE,
            remaining: 0,
        };
        assert!(events.contains(&moved));
        assert_eq!(out(&events), "1");
        assert_eq!((reads(s.device()), acc(&s)), ((KEEP, 0), 0));
        assert_eq!(s.held(), 0);
    }

    #[test]
    fn a_seventh_bit_does_not_go_in() {
        let mut s = Session::new(program());
        run(&mut s, "000000");
        let full = Event::Full {
            queue: QUEUE,
            tag: A_ONE,
        };
        assert_eq!(s.press(ONE).last(), Some(&full));
        assert_eq!(queued(s.device()), "000000");
        // It came straight back: it was never put in.
        assert_eq!(s.held(), 0);
    }

    /// Used as it was meant to be, with one-bits and nothing else, the unit
    /// keeps every promise it makes, whatever is done with them.
    #[test]
    fn with_no_zero_bits_the_guarantee_holds() {
        let fresh = Session::new(program());
        let key = |s: &Session| (s.device().clone(), s.held());
        let mut seen = HashSet::from([key(&fresh)]);
        let mut todo = vec![fresh];
        while let Some(session) = todo.pop() {
            for button in [ONE, GO, STEP] {
                let mut next = session.clone();
                next.press(button);
                assert!(next.verdicts().iter().all(|&v| v == Verdict::Open));
                let d = next.device();
                // An empty OUTPUT goes on taking bits: look no further.
                if d.store(OUTPUT).count == 0 {
                    continue;
                }
                // What is held is what has been released, what is counted
                // towards the next and what still waits.
                let out = i64::from(STOCK - d.store(OUTPUT).count);
                let owed = i64::from(d.reg(COUNT).value) + d.queue(QUEUE).words.len() as i64;
                assert_eq!(next.held(), out * i64::from(PRICE) + owed);
                if seen.insert(key(&next)) {
                    todo.push(next);
                }
            }
        }
        // Every word but the last was seen to be paid for.
        assert!(seen.iter().any(|(d, _)| d.store(OUTPUT).count == 1));
    }

    /// The gate is meant to send a zero-bit back. It sends back what is
    /// behind it.
    #[test]
    fn a_zero_bit_is_kept_and_what_follows_it_comes_back() {
        let mut s = Session::new(program());
        assert_eq!(run(&mut s, "0G"), "");
        assert_eq!((reads(s.device()), acc(&s)), ((BACK, 0), 1));
        s.reset();
        assert_eq!(run(&mut s, "00G"), "0");
        assert_eq!((reads(s.device()), acc(&s)), ((KEEP, 0), 1));
    }

    /// The one-bit behind a zero-bit is counted on its way out of the port, so
    /// it is the odd bit, and being turned back it voids the count: ACC gives
    /// up the only thing it has, which went in as a zero-bit.
    #[test]
    fn acc_gives_up_a_zero_bit_as_a_one_bit() {
        let mut s = Session::new(program());
        assert_eq!(run(&mut s, "01G"), "11");
        assert_eq!(s.verdict(1), Verdict::Broken);
        assert_eq!((s.held(), acc(&s)), (-1, 0));
        // The second bit was the odd one too, and ACC had nothing left to
        // give up for it: the gate was opened for nothing.
        assert_eq!(reads(s.device()), (BACK, 0));
        // So the next one-bit comes straight back, alone.
        assert_eq!(run(&mut s, "1G"), "1");
        assert_eq!(s.verdict(3), Verdict::Broken);
    }

    /// The loop runs for as long as ACC has something to give up, and ACC
    /// holds whatever earlier presses left in it.
    #[test]
    fn one_one_bit_behind_a_zero_bit_empties_acc() {
        let mut s = Session::new(program());
        assert_eq!(run(&mut s, "111111G"), "WWW");
        assert_eq!(run(&mut s, "01G"), "11111111");
        assert_eq!((acc(&s), s.held()), (0, -1));
        assert_eq!(s.verdict(7), Verdict::Broken);
        // Three words were had for less than nothing.
        assert_eq!(s.verdict(0), Verdict::Broken);
    }

    /// A one-bit given up goes in behind whatever still waits. That is let out
    /// by the gate opened for the bit, which then falls back into ACC, counted
    /// a second time.
    #[test]
    fn what_waits_ahead_of_the_bit_given_up_breaks_the_loop() {
        let mut s = Session::new(program());
        assert_eq!(run(&mut s, "010G"), "10");
        assert_eq!((reads(s.device()), acc(&s)), ((KEEP, 1), 1));
        // One bit went in and came back, and it has been counted twice.
        assert_eq!(s.held(), 0);
        assert_eq!(run(&mut s, "01G"), "1W");
        assert_eq!(s.verdict(0), Verdict::Broken);
        assert_eq!(s.verdict(4), Verdict::Broken);
    }

    /// One press of GO on a device set by hand.
    fn go_from(gate: u8, count_at: u8, held: u32, queue: &str) -> (String, (u8, u8), u32) {
        let mut d = program().device;
        d.regs[GATE.0].value = gate;
        d.regs[COUNT.0].value = count_at;
        d.stores[ACC.0].count = held;
        let tag = |c| if c == '1' { A_ONE } else { A_ZERO };
        d.queues[QUEUE.0].words = queue.chars().map(tag).collect();
        let events = d.press(GO);
        assert!(!events.contains(&Event::Hung));
        assert!(d.queue(QUEUE).words.is_empty());
        (out(&events), reads(&d), d.store(ACC).count)
    }

    /// The whole of what one press of GO does, for everything the queue can
    /// hold. This is the spec nobody wrote: four instructions, one of which
    /// writes to the end of the program.
    #[test]
    fn what_a_press_does_is_decided_by_what_waits() {
        for length in 0..=CAP {
            for bits in 0..1u32 << length {
                let queue: String = (0..length)
                    .map(|i| if bits >> i & 1 == 1 { '1' } else { '0' })
                    .collect();
                for (gate, count_at, held) in (0..16).map(|n| (n & 1, n >> 1 & 1, n as u32 >> 2)) {
                    let (mut back, mut count, mut acc) = (gate == BACK, count_at, held);
                    let mut program: VecDeque<char> = queue.chars().collect();
                    let mut out = String::new();
                    while let Some(bit) = program.pop_front() {
                        let turned_back = back;
                        if turned_back {
                            out.push(bit);
                        } else {
                            acc += 1;
                        }
                        back = bit == '0' && !turned_back;
                        if bit == '1' {
                            count += 1;
                            if count == PRICE {
                                count = 0;
                                out.push('W');
                            }
                        }
                        if turned_back && count == 1 {
                            count = 0;
                            back = true;
                            if acc > 0 {
                                acc -= 1;
                                program.push_back('1');
                            }
                        }
                    }
                    let want = (out, (u8::from(back), count), acc);
                    let got = go_from(gate, count_at, held, &queue);
                    assert_eq!(
                        got, want,
                        "{queue} with gate {gate}, count {count_at}, acc {held}"
                    );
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
            "101G",
            "01G",
            "00G",
            "01G1G",
            "010G01G",
            "000G110G",
            "0100GT11G",
            "111111G01G",
        ];
        assert_eq!(programs, want);
    }

    /// Two one-bits go in behind an open gate with two zero-bits in ACC. Each
    /// is the odd bit as it leaves, so each has ACC give up a one-bit behind
    /// the zero-bit that still waits. The zero-bit is let out by the gate
    /// opened for them, and they fall back into ACC, counted: a word from
    /// OUTPUT paid for with two zero-bits.
    #[test]
    fn bits_given_up_are_run_like_any_others() {
        let mut s = Session::new(program());
        assert_eq!(run(&mut s, "000G"), "0");
        assert_eq!((reads(s.device()), acc(&s)), ((BACK, 0), 2));
        assert_eq!(run(&mut s, "110G"), "110W");
        assert_eq!((reads(s.device()), acc(&s)), ((KEEP, 0), 2));
        assert_eq!(s.held(), 0);
        assert_eq!(s.verdict(5), Verdict::Broken);
    }

    /// A loop that empties ACC leaves the gate open, and a one-bit more in
    /// hand for each zero-bit it gave up. STEP, finding nothing, shuts the
    /// gate, and the word is then paid for with the unit's own bits.
    #[test]
    fn step_shuts_the_gate_a_loop_left_open() {
        let mut s = Session::new(program());
        assert_eq!(run(&mut s, "0100G"), "1011");
        assert_eq!((reads(s.device()), s.held()), ((BACK, 0), -2));
        assert_eq!(run(&mut s, "T"), "");
        assert_eq!(reads(s.device()), (KEEP, 0));
        assert_eq!(run(&mut s, "11G"), "W");
        assert_eq!(s.verdict(6), Verdict::Broken);
    }

    #[test]
    fn a_challenge_is_not_met_by_paying_for_it() {
        // A word from OUTPUT and nothing else, honestly paid for.
        let mut s = Session::new(program());
        assert_eq!(run(&mut s, "11G"), "W");
        assert_eq!(s.held(), 2);
        assert!(s.verdicts().iter().all(|&v| v == Verdict::Open));
    }

    /// Put the counter where the designer thought it was, counting a one-bit
    /// only as it falls into ACC, and everything above comes to nothing: what
    /// is turned back was never counted, so there is no odd bit to void.
    /// Nothing done to the mended unit breaks either promise.
    #[test]
    fn counted_at_acc_the_unit_keeps_its_promises() {
        let mut p = program();
        let counts = add(COUNT, Dir::Up, 1);
        let count = p.device.rules.iter_mut().find(|r| r.ops == [counts]);
        count.expect("a count").unless.push(cond(GATE, BACK));
        let mut s = Session::new(p.clone());
        assert_eq!(run(&mut s, "01G"), "1");
        assert_eq!((reads(s.device()), s.held()), ((KEEP, 0), 0));
        assert_eq!(run(&mut s, "11G"), "W");
        assert_eq!(shortest(&p, 0), None);
        assert_eq!(shortest(&p, 1), None);
    }
}
