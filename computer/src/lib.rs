//! weird-machines, the computer: chips that talk over a bus.
//!
//! A device is a few chips. Each owns registers, which wrap, and stores, and a
//! short table of rules; a rule answers a button, a register wrapping, a
//! signal line or a word read off a queue, and its guards can each test one
//! value of one register. Chips reach each other only over queues and signal
//! lines. Every chip does what its own rules say. What the device does is what
//! they do together.
//!
//! A program is a device, the spec sheet that describes it, the price it
//! names, and challenges: its guarantee, to be broken, and outputs to be got
//! out of one press. There is one so far, [`acc13`], and the engine has been
//! asked to carry nothing else.

pub mod acc13;
pub mod device;
pub mod program;

pub use device::{
    ButtonId, ChipId, Cond, Device, Dir, Event, LineId, Op, Queue, QueueId, Reg, RegId, Rule,
    Store, StoreId, Tag, Trigger,
};
pub use program::{runs, Challenge, Goal, Item, Price, Program, Run, Session, Tally, Verdict};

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
            let chip = |c: ChipId| assert!(c.0 < d.chips.len(), "{t}: {c:?}");
            let reg = |id: RegId| d.regs.get(id.0).unwrap_or_else(|| panic!("{t}: {id:?}"));
            for r in &d.regs {
                chip(r.chip);
                assert!(
                    r.modulus >= 2 && r.value < r.modulus,
                    "{t}: register {}",
                    r.name
                );
            }
            d.stores.iter().for_each(|s| chip(s.chip));
            let store = |s: StoreId| assert!(s.0 < d.stores.len(), "{t}: {s:?}");
            let queue = |q: QueueId| assert!(q.0 < d.queues.len(), "{t}: {q:?}");
            let line = |l: LineId| assert!(l.0 < d.lines.len(), "{t}: {l:?}");
            let tag = |k: Tag| assert!(k.0 < d.tags.len(), "{t}: {k:?}");
            let button = |b: ButtonId| assert!(b.0 < d.buttons.len(), "{t}: {b:?}");
            for q in &d.queues {
                assert!(q.words.len() <= q.cap, "{t}: {} is overfull", q.name);
                q.words.iter().for_each(|&k| tag(k));
            }
            assert!(!program.challenges.is_empty(), "{t}: nothing to do");
            store(program.price.store);
            button(program.price.button);
            assert!(program.price.each > 0, "{t}: its price");
            for challenge in &program.challenges {
                let c = challenge.text;
                match &challenge.goal {
                    Goal::Underpay => {}
                    Goal::Surplus {
                        store: s,
                        button: b,
                    } => {
                        store(*s);
                        button(*b);
                    }
                    Goal::Unasked { tag: k, button: b } => {
                        tag(*k);
                        button(*b);
                    }
                    Goal::Burst { button: b, runs } => {
                        button(*b);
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
                chip(r.chip);
                match r.on {
                    Trigger::Press(b) => button(b),
                    Trigger::Wrap { reg: x, .. } => {
                        reg(x);
                    }
                    Trigger::Signal(l) => line(l),
                    Trigger::Read { queue: q, tag: k } => {
                        queue(q);
                        tag(k);
                    }
                }
                for c in &r.unless {
                    assert!(c.is < reg(c.reg).modulus, "{t}: {c:?} is off its register");
                }
                for op in &r.ops {
                    match *op {
                        Op::Add { reg: x, .. } => {
                            reg(x);
                        }
                        Op::Push { queue: q, tag: k } => {
                            queue(q);
                            tag(k);
                        }
                        Op::Read { queue: q } => queue(q),
                        Op::Signal(l) => line(l),
                        Op::Keep { store: s } | Op::Release { store: s } => store(s),
                        Op::Echo { tag: k } => tag(k),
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
            // A line nobody signals, or nobody answers, is not a wire.
            for i in 0..d.lines.len() {
                let l = LineId(i);
                let signals = |r: &Rule| r.ops.contains(&Op::Signal(l));
                assert!(d.rules.iter().any(signals), "{t}: {} is dead", d.lines[i]);
                let answers = |r: &Rule| r.on == Trigger::Signal(l);
                assert!(d.rules.iter().any(answers), "{t}: {} is deaf", d.lines[i]);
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
