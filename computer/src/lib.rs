//! weird-machines, told as a general computer.
//!
//! This is the same game as the kernel next door, in a plainer dress. There
//! the machine is clockwork — wheels, hoppers, chutes and pawls. Here it is a
//! computer: registers, stores, queues and rules. The parts are the same parts
//! and obey the same four laws:
//!
//! 1. **Registers wrap.** A register holds one of a fixed number of values;
//!    counting past either end comes back round.
//! 2. **Conditions are local.** A guard tests one value of one register. It
//!    cannot compare, and it cannot sense a range.
//! 3. **Rules are guarded updates.** When something happens, and no guard
//!    objects, the device is updated. Updates cascade.
//! 4. **Queues are blind.** A queue keeps its words in the order they came and
//!    lets the first go without reading it. A rule can feel a word's tag only
//!    once it has left.
//!
//! A program is a device, the spec sheet that describes it, the tag it is
//! built to conserve, and challenges: things the spec says cannot be done.
//! There is one so far, [`acc13`].

pub mod acc13;
pub mod device;
pub mod program;

pub use device::{
    ButtonId, Cond, Dest, Device, Dir, Event, Op, Queue, QueueId, Reg, RegId, Rule, Store, StoreId,
    Tag, Trigger,
};
pub use program::{runs, Challenge, Goal, Item, Program, Run, Session, Tally, Verdict};

/// Every program in the computer, in the order the operator meets them.
pub fn programs() -> Vec<Program> {
    vec![acc13::program()]
}

/// What must be true of every device, whichever it is. A new program that
/// breaks one of these fails here, before anyone runs it.
#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn every_device_is_well_formed() {
        for program in programs() {
            let (d, t) = (&program.device, program.title);
            let reg = |id: RegId| d.regs.get(id.0).unwrap_or_else(|| panic!("{t}: {id:?}"));
            for r in &d.regs {
                assert!(
                    r.modulus >= 2 && r.value < r.modulus,
                    "{t}: register {}",
                    r.name
                );
            }
            let store = |s: StoreId| assert!(s.0 < d.stores.len(), "{t}: {s:?}");
            let queue = |q: QueueId| assert!(q.0 < d.queues.len(), "{t}: {q:?}");
            let tag = |k: Tag| assert!(k.0 < d.tags.len(), "{t}: {k:?}");
            let dest = |x: Dest| match x {
                Dest::Store(s) => store(s),
                Dest::Out => {}
            };
            for q in &d.queues {
                assert!(q.words.len() <= q.cap, "{t}: {} is overfull", q.name);
                q.words.iter().for_each(|&k| tag(k));
            }
            assert!(!program.challenges.is_empty(), "{t}: nothing to do");
            tag(program.conserved);
            for challenge in &program.challenges {
                let c = challenge.text;
                match &challenge.goal {
                    Goal::Cost { store: s, .. } => store(*s),
                    Goal::Gain => {}
                    Goal::Burst { button, runs } => {
                        assert!(button.0 < d.buttons.len(), "{t}: {c}");
                        assert!(runs.iter().all(|r| r.count > 0), "{t}: {c}");
                        for run in runs {
                            match run.item {
                                Item::Store(s) => store(s),
                                Item::Word(k) => tag(k),
                            }
                        }
                    }
                }
            }
            for r in &d.rules {
                match r.on {
                    Trigger::Press(b) => assert!(b.0 < d.buttons.len(), "{t}: {b:?}"),
                    Trigger::Wrap { reg: x, .. } => {
                        reg(x);
                    }
                    Trigger::Popped { queue: q, tag: k } => {
                        queue(q);
                        tag(k);
                    }
                    Trigger::Arrived { at } => dest(at),
                    Trigger::Empty { queue: q } => queue(q),
                }
                for c in &r.unless {
                    assert!(c.is < reg(c.reg).modulus, "{t}: {c:?} is off its register");
                }
                for op in &r.ops {
                    match *op {
                        Op::Add { reg: x, .. } => {
                            reg(x);
                        }
                        Op::Dispense { store: s } => store(s),
                        Op::Push { queue: q, tag: k } => {
                            queue(q);
                            tag(k);
                        }
                        Op::Pop { queue: q, to } => {
                            queue(q);
                            dest(to);
                        }
                        Op::Move {
                            store: s,
                            queue: q,
                            tag: k,
                        } => {
                            store(s);
                            queue(q);
                            tag(k);
                        }
                    }
                }
            }
            for i in 0..d.buttons.len() {
                let pressed = Trigger::Press(ButtonId(i));
                assert!(
                    d.rules.iter().any(|r| r.on == pressed),
                    "{t}: {} is connected to nothing",
                    d.buttons[i]
                );
            }
        }
    }

    /// Nothing the operator can do, from anywhere they can get to, hangs one.
    /// A store matters to a cascade only through what it can still give, so
    /// two devices are told apart by their registers, their queues and what
    /// each store holds up to `PLENTY`. A cascade may run once for each word a
    /// store gives up, so this says nothing of stores holding hundreds.
    #[test]
    fn no_device_can_hang() {
        const PLENTY: u32 = 24;
        for program in programs() {
            let key = |d: &Device| {
                let regs: Vec<u8> = d.regs.iter().map(|r| r.value).collect();
                let queues: Vec<_> = d.queues.iter().map(|q| q.words.clone()).collect();
                let stores: Vec<u32> = d.stores.iter().map(|s| s.count.min(PLENTY)).collect();
                (regs, queues, stores)
            };
            let mut seen = HashSet::new();
            let mut todo = vec![program.device.clone()];
            while let Some(device) = todo.pop() {
                if !seen.insert(key(&device)) {
                    continue;
                }
                for button in (0..device.buttons.len()).map(ButtonId) {
                    let mut next = device.clone();
                    let events = next.press(button);
                    assert!(!events.contains(&Event::Hung), "{}", program.title);
                    todo.push(next);
                }
            }
        }
    }

    /// Every challenge can be met against the spec: that is the game.
    #[test]
    fn every_challenge_can_be_broken() {
        for p in programs() {
            for (i, challenge) in p.challenges.iter().enumerate() {
                let tape = program::shortest(&p, i)
                    .unwrap_or_else(|| panic!("{}: {}", p.title, challenge.text));
                let mut s = Session::new(p.clone());
                for button in tape {
                    s.press(button);
                }
                assert_eq!(
                    s.verdict(i),
                    Verdict::Broken,
                    "{}: {}",
                    p.title,
                    challenge.text
                );
            }
        }
    }
}
