//! Chips, the wires between them, and the one function that runs them.
//!
//! A device is a handful of chips. Each chip owns registers and stores and a
//! few rules; chips reach each other only over a queue of words or a signal
//! line. A rule can test one value of one register, and nothing else.

use std::collections::VecDeque;

/// Ticks, reads and signals one press may set off before the device is
/// declared hung. A rule table can describe a cascade that never settles;
/// this bounds it.
pub const STEP_LIMIT: u32 = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ChipId(pub usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RegId(pub usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct StoreId(pub usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ButtonId(pub usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct QueueId(pub usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct LineId(pub usize);

/// What a word is: its place among the device's `tags`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Tag(pub usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Dir {
    Up,
    Down,
}

/// A counter of `modulus` values on one chip, resting at `value`. Arithmetic
/// wraps.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Reg {
    pub name: &'static str,
    pub chip: ChipId,
    pub modulus: u8,
    pub value: u8,
}

/// A bank of indistinguishable words on one chip. Words are kept in it one at
/// a time and released from it, out of the device, one at a time.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Store {
    pub name: &'static str,
    pub chip: ChipId,
    pub count: u32,
}

/// A FIFO between chips. It keeps its words in the order they arrived, has
/// room for `cap` of them and refuses any more. Only the front can be read,
/// and reading it takes it off.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Queue {
    pub name: &'static str,
    pub cap: usize,
    /// What waits in it, the first in at the front.
    pub words: VecDeque<Tag>,
}

/// One value of one register: all a guard can test.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Cond {
    pub reg: RegId,
    pub is: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Trigger {
    /// The operator pressed this button.
    Press(ButtonId),
    /// This register wrapped past its end going this way.
    Wrap { reg: RegId, dir: Dir },
    /// This line was signalled.
    Signal(LineId),
    /// A word of this tag was read off the front of this queue.
    Read { queue: QueueId, tag: Tag },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Op {
    Add {
        reg: RegId,
        dir: Dir,
        by: u8,
    },
    /// Put a word of this tag in at the back of the queue, if it has room.
    Push {
        queue: QueueId,
        tag: Tag,
    },
    /// Read the queue's front word, taking it off.
    Read {
        queue: QueueId,
    },
    Signal(LineId),
    /// Keep one more word in the store.
    Keep {
        store: StoreId,
    },
    /// Release one word from the store, out of the device.
    Release {
        store: StoreId,
    },
    /// Send a word of this tag out of the device, to whoever is working it.
    Echo {
        tag: Tag,
    },
}

/// A rule of `chip`: when `on` happens, and no condition in `unless` holds,
/// apply `ops` in order.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Rule {
    pub chip: ChipId,
    pub on: Trigger,
    pub unless: Vec<Cond>,
    pub ops: Vec<Op>,
}

/// What happened, in the order it happened. The device's only output.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Press {
        button: ButtonId,
    },
    /// This rule's trigger came and no condition blocked it. What it did
    /// follows. `rule` is its place in the device's table.
    Fired {
        rule: usize,
    },
    /// A condition held and stopped this rule.
    Blocked {
        rule: usize,
        by: Cond,
    },
    Tick {
        reg: RegId,
        dir: Dir,
        from: u8,
        to: u8,
    },
    Wrap {
        reg: RegId,
        dir: Dir,
    },
    /// A word went into this queue.
    Push {
        queue: QueueId,
        tag: Tag,
    },
    /// The queue was full, and the word was lost.
    Full {
        queue: QueueId,
        tag: Tag,
    },
    /// The queue's front word was read off it.
    Read {
        queue: QueueId,
        tag: Tag,
    },
    /// A word was called for, and the queue had none.
    Empty {
        queue: QueueId,
    },
    Signal {
        line: LineId,
    },
    /// The store kept another word, and now holds `count`.
    Kept {
        store: StoreId,
        count: u32,
    },
    /// A word was released from this store, out of the device.
    Released {
        store: StoreId,
        remaining: u32,
    },
    /// A release was called for, and the store had nothing to give.
    Starved {
        store: StoreId,
    },
    /// A word of this tag was sent out of the device.
    Echo {
        tag: Tag,
    },
    /// The cascade did not settle within [`STEP_LIMIT`] steps and was stopped.
    Hung,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Device {
    pub chips: Vec<&'static str>,
    pub regs: Vec<Reg>,
    pub stores: Vec<Store>,
    pub queues: Vec<Queue>,
    /// The name of each signal line.
    pub lines: Vec<&'static str>,
    /// The name of each tag a word can carry.
    pub tags: Vec<&'static str>,
    pub buttons: Vec<&'static str>,
    pub rules: Vec<Rule>,
}

impl Device {
    pub fn reg(&self, id: RegId) -> &Reg {
        &self.regs[id.0]
    }

    pub fn store(&self, id: StoreId) -> &Store {
        &self.stores[id.0]
    }

    pub fn queue(&self, id: QueueId) -> &Queue {
        &self.queues[id.0]
    }

    /// Press one button and let the device settle.
    pub fn press(&mut self, button: ButtonId) -> Vec<Event> {
        let mut events = vec![Event::Press { button }];
        let mut pending = VecDeque::from([Trigger::Press(button)]);
        // Ticks, reads and signals so far: everything that could go on for
        // ever.
        let mut steps = 0u32;

        while let Some(trigger) = pending.pop_front() {
            for i in 0..self.rules.len() {
                if self.rules[i].on != trigger {
                    continue;
                }
                if let Some(by) = self.blocking_cond(i) {
                    events.push(Event::Blocked { rule: i, by });
                    continue;
                }
                events.push(Event::Fired { rule: i });
                for e in 0..self.rules[i].ops.len() {
                    let op = self.rules[i].ops[e];
                    let costs = match op {
                        Op::Add { by, .. } => u32::from(by),
                        Op::Read { .. } | Op::Signal(_) => 1,
                        _ => 0,
                    };
                    if steps + costs > STEP_LIMIT {
                        events.push(Event::Hung);
                        return events;
                    }
                    steps += costs;
                    match op {
                        Op::Add { reg, dir, by } => {
                            for _ in 0..by {
                                self.tick(reg, dir, &mut events, &mut pending);
                            }
                        }
                        Op::Push { queue, tag } => {
                            let q = &mut self.queues[queue.0];
                            if q.words.len() == q.cap {
                                events.push(Event::Full { queue, tag });
                            } else {
                                q.words.push_back(tag);
                                events.push(Event::Push { queue, tag });
                            }
                        }
                        Op::Read { queue } => match self.queues[queue.0].words.pop_front() {
                            Some(tag) => {
                                events.push(Event::Read { queue, tag });
                                pending.push_back(Trigger::Read { queue, tag });
                            }
                            None => events.push(Event::Empty { queue }),
                        },
                        Op::Signal(line) => {
                            events.push(Event::Signal { line });
                            pending.push_back(Trigger::Signal(line));
                        }
                        Op::Keep { store } => {
                            let s = &mut self.stores[store.0];
                            s.count += 1;
                            events.push(Event::Kept {
                                store,
                                count: s.count,
                            });
                        }
                        Op::Release { store } => {
                            let s = &mut self.stores[store.0];
                            if s.count == 0 {
                                events.push(Event::Starved { store });
                            } else {
                                s.count -= 1;
                                events.push(Event::Released {
                                    store,
                                    remaining: s.count,
                                });
                            }
                        }
                        Op::Echo { tag } => events.push(Event::Echo { tag }),
                    }
                }
            }
        }
        events
    }

    fn blocking_cond(&self, rule: usize) -> Option<Cond> {
        self.rules[rule]
            .unless
            .iter()
            .copied()
            .find(|c| self.regs[c.reg.0].value == c.is)
    }

    fn tick(
        &mut self,
        reg: RegId,
        dir: Dir,
        events: &mut Vec<Event>,
        pending: &mut VecDeque<Trigger>,
    ) {
        let r = &mut self.regs[reg.0];
        let from = r.value;
        let last = r.modulus - 1;
        let (to, wrapped) = match dir {
            Dir::Up if from == last => (0, true),
            Dir::Up => (from + 1, false),
            Dir::Down if from == 0 => (last, true),
            Dir::Down => (from - 1, false),
        };
        r.value = to;
        events.push(Event::Tick { reg, dir, from, to });
        if wrapped {
            events.push(Event::Wrap { reg, dir });
            pending.push_back(Trigger::Wrap { reg, dir });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHIP: ChipId = ChipId(0);
    const BUS: QueueId = QueueId(0);
    const GO: ButtonId = ButtonId(0);

    fn rule(on: Trigger, unless: &[Cond], ops: &[Op]) -> Rule {
        Rule {
            chip: CHIP,
            on,
            unless: unless.to_vec(),
            ops: ops.to_vec(),
        }
    }

    fn reg(name: &'static str, modulus: u8, value: u8) -> Reg {
        Reg {
            name,
            chip: CHIP,
            modulus,
            value,
        }
    }

    fn device(regs: Vec<Reg>, words: &[usize], rules: Vec<Rule>) -> Device {
        Device {
            chips: vec!["chip"],
            regs,
            stores: vec![Store {
                name: "bank",
                chip: CHIP,
                count: 1,
            }],
            queues: vec![Queue {
                name: "bus",
                cap: 3,
                words: words.iter().map(|&t| Tag(t)).collect(),
            }],
            lines: vec!["next"],
            tags: vec!["a", "b"],
            buttons: vec!["go"],
            rules,
        }
    }

    fn add(reg: usize, dir: Dir, by: u8) -> Op {
        Op::Add {
            reg: RegId(reg),
            dir,
            by,
        }
    }

    /// Two registers and a carry: the units wrapping steps the tens.
    #[test]
    fn a_wrap_carries_into_the_next_register() {
        let carry = Trigger::Wrap {
            reg: RegId(0),
            dir: Dir::Up,
        };
        let mut d = device(
            vec![reg("units", 10, 9), reg("tens", 10, 3)],
            &[],
            vec![
                rule(Trigger::Press(GO), &[], &[add(0, Dir::Up, 1)]),
                rule(carry, &[], &[add(1, Dir::Up, 1)]),
            ],
        );
        let events = d.press(GO);
        assert_eq!((d.regs[0].value, d.regs[1].value), (0, 4));
        assert_eq!(
            events,
            vec![
                Event::Press { button: GO },
                Event::Fired { rule: 0 },
                Event::Tick {
                    reg: RegId(0),
                    dir: Dir::Up,
                    from: 9,
                    to: 0
                },
                Event::Wrap {
                    reg: RegId(0),
                    dir: Dir::Up
                },
                Event::Fired { rule: 1 },
                Event::Tick {
                    reg: RegId(1),
                    dir: Dir::Up,
                    from: 3,
                    to: 4
                },
            ]
        );
    }

    #[test]
    fn counting_down_past_nothing_borrows() {
        let mut d = device(
            vec![reg("r", 3, 0)],
            &[],
            vec![rule(Trigger::Press(GO), &[], &[add(0, Dir::Down, 1)])],
        );
        let events = d.press(GO);
        assert_eq!(d.regs[0].value, 2);
        let borrowed = Event::Wrap {
            reg: RegId(0),
            dir: Dir::Down,
        };
        assert!(events.contains(&borrowed));
    }

    #[test]
    fn a_guard_stops_its_rule_and_says_which_value_did() {
        let at_one = Cond {
            reg: RegId(0),
            is: 1,
        };
        let mut d = device(
            vec![reg("r", 2, 0)],
            &[],
            vec![rule(Trigger::Press(GO), &[at_one], &[add(0, Dir::Up, 1)])],
        );
        assert!(d.press(GO).contains(&Event::Fired { rule: 0 }));
        let stopped = Event::Blocked {
            rule: 0,
            by: at_one,
        };
        assert_eq!(d.press(GO), [Event::Press { button: GO }, stopped]);
        assert_eq!(d.regs[0].value, 1);
    }

    /// Rules that answer the same trigger are tried in the order of the
    /// table, and a later one sees what an earlier one did.
    #[test]
    fn a_later_rule_sees_what_an_earlier_one_did() {
        let at_one = Cond {
            reg: RegId(0),
            is: 1,
        };
        let mut d = device(
            vec![reg("r", 2, 0), reg("seen", 2, 0)],
            &[],
            vec![
                rule(Trigger::Press(GO), &[], &[add(0, Dir::Up, 1)]),
                rule(Trigger::Press(GO), &[at_one], &[add(1, Dir::Up, 1)]),
            ],
        );
        d.press(GO);
        assert_eq!(d.regs[1].value, 0);
    }

    #[test]
    fn a_full_queue_loses_the_word() {
        let push = |t| Op::Push {
            queue: BUS,
            tag: Tag(t),
        };
        let mut d = device(
            vec![],
            &[0, 0],
            vec![rule(Trigger::Press(GO), &[], &[push(1), push(0)])],
        );
        let events = d.press(GO);
        let lost = Event::Full {
            queue: BUS,
            tag: Tag(0),
        };
        assert_eq!(events.last(), Some(&lost));
        assert_eq!(d.queues[0].words, [Tag(0), Tag(0), Tag(1)]);
    }

    /// A read takes the front word off, and only then can a rule tell what
    /// it was.
    #[test]
    fn words_are_read_in_the_order_they_came() {
        let read = |t| Trigger::Read {
            queue: BUS,
            tag: Tag(t),
        };
        let next = Op::Signal(LineId(0));
        let mut d = device(
            vec![reg("as", 4, 0), reg("bs", 4, 0)],
            &[1, 0, 1],
            vec![
                rule(Trigger::Press(GO), &[], &[next]),
                rule(Trigger::Signal(LineId(0)), &[], &[Op::Read { queue: BUS }]),
                rule(read(0), &[], &[add(0, Dir::Up, 1), next]),
                rule(read(1), &[], &[add(1, Dir::Up, 1), next]),
            ],
        );
        let events = d.press(GO);
        let tags: Vec<usize> = events
            .iter()
            .filter_map(|e| match e {
                Event::Read { tag, .. } => Some(tag.0),
                _ => None,
            })
            .collect();
        assert_eq!(tags, [1, 0, 1]);
        assert_eq!((d.regs[0].value, d.regs[1].value), (1, 2));
        // The read that found nothing ends it.
        assert_eq!(events.last(), Some(&Event::Empty { queue: BUS }));
    }

    #[test]
    fn a_store_keeps_and_releases_and_runs_out() {
        let bank = StoreId(0);
        let ops = [
            Op::Keep { store: bank },
            Op::Release { store: bank },
            Op::Release { store: bank },
            Op::Release { store: bank },
            Op::Echo { tag: Tag(1) },
        ];
        let mut d = device(vec![], &[], vec![rule(Trigger::Press(GO), &[], &ops)]);
        let events = d.press(GO);
        assert_eq!(
            events[2..],
            [
                Event::Kept {
                    store: bank,
                    count: 2
                },
                Event::Released {
                    store: bank,
                    remaining: 1
                },
                Event::Released {
                    store: bank,
                    remaining: 0
                },
                Event::Starved { store: bank },
                Event::Echo { tag: Tag(1) },
            ]
        );
    }

    /// A line that signals itself never settles; the device stops it.
    #[test]
    fn a_cascade_that_never_settles_is_stopped() {
        let next = Op::Signal(LineId(0));
        let mut d = device(
            vec![],
            &[],
            vec![
                rule(Trigger::Press(GO), &[], &[next]),
                rule(Trigger::Signal(LineId(0)), &[], &[next]),
            ],
        );
        let events = d.press(GO);
        assert_eq!(events.last(), Some(&Event::Hung));
        let signals = events
            .iter()
            .filter(|e| matches!(e, Event::Signal { .. }))
            .count();
        assert_eq!(signals as u32, STEP_LIMIT);
    }
}
