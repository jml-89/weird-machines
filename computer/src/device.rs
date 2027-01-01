//! Registers, queues, stores and rules, and the one function that runs them.
//!
//! This is the weird-machines engine wearing plain computer clothes. It is the
//! same kind of device as the kernel's clockwork — a ring counter is a wheel, a
//! blind queue is a chute, an untyped store is a hopper, a guarded rule is a
//! linkage — but named as the thing it has been all along.

use std::collections::VecDeque;

/// Ticks and pops one press may set off before the device is declared hung. A
/// rule table can describe a cascade that never settles; this bounds it.
pub const STEP_LIMIT: u32 = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RegId(pub usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct StoreId(pub usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ButtonId(pub usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct QueueId(pub usize);

/// What a word is: its place among the device's `tags`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Tag(pub usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Dir {
    Up,
    Down,
}

/// A counter of `modulus` values, resting at `value`. Arithmetic wraps.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Reg {
    pub name: &'static str,
    pub modulus: u8,
    pub value: u8,
}

/// A bank of indistinguishable words, released one at a time. A word that
/// falls into one is from then on like every other in it: its tag is lost.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Store {
    pub name: &'static str,
    pub count: u32,
}

/// A FIFO that keeps its words, and each one's tag, in the order they arrived.
/// Only the front may leave. The queue lets it go without reading it: a rule
/// can feel its tag only once it has left.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Queue {
    pub name: &'static str,
    /// How many words it has room for.
    pub cap: usize,
    /// What waits in it, the first in at the front.
    pub words: VecDeque<Tag>,
}

/// Where a word that leaves a queue goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Dest {
    Store(StoreId),
    /// Out of the device, to whoever is working it.
    Out,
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
    /// A word of this tag left this queue.
    Popped { queue: QueueId, tag: Tag },
    /// A word out of a queue arrived here. Its tag cannot be felt.
    Arrived { at: Dest },
    /// This queue was asked for a word and had none.
    Empty { queue: QueueId },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Op {
    Add {
        reg: RegId,
        dir: Dir,
        by: u8,
    },
    /// Release one word from the store straight out of the device.
    Dispense {
        store: StoreId,
    },
    /// Put a word of this tag in at the back of the queue.
    Push {
        queue: QueueId,
        tag: Tag,
    },
    /// Let the queue's front word leave, to `to`.
    Pop {
        queue: QueueId,
        to: Dest,
    },
    /// Take a word out of the store and put it in at the back of the queue.
    /// The store cannot say what it was, so it goes in as `tag`.
    Move {
        store: StoreId,
        queue: QueueId,
        tag: Tag,
    },
}

/// When `on` happens, and no condition in `unless` holds, apply `ops` in order.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Rule {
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
    /// A word was released from this store, out of the device.
    Dispensed {
        store: StoreId,
        remaining: u32,
    },
    /// A release was called for, and the store had nothing to give.
    Starved {
        store: StoreId,
    },
    /// A word went into this queue.
    Push {
        queue: QueueId,
        tag: Tag,
    },
    /// The queue was full, and the word came straight back.
    Full {
        queue: QueueId,
        tag: Tag,
    },
    /// The queue's front word left it and arrived at `to`.
    Pop {
        queue: QueueId,
        tag: Tag,
        to: Dest,
    },
    /// A word was called for, and the queue had none.
    Empty {
        queue: QueueId,
    },
    /// The store gave a word up into the queue, as one of this tag.
    Move {
        store: StoreId,
        queue: QueueId,
        tag: Tag,
        remaining: u32,
    },
    /// The cascade did not settle within [`STEP_LIMIT`] steps and was stopped.
    Hung,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Device {
    pub regs: Vec<Reg>,
    pub stores: Vec<Store>,
    pub queues: Vec<Queue>,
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
        // Ticks and pops so far: everything that could go on for ever.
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
                    match self.rules[i].ops[e] {
                        Op::Add { reg, dir, by: n } => {
                            for _ in 0..n {
                                if steps == STEP_LIMIT {
                                    events.push(Event::Hung);
                                    return events;
                                }
                                steps += 1;
                                self.tick(reg, dir, &mut events, &mut pending);
                            }
                        }
                        Op::Dispense { store } => {
                            let s = &mut self.stores[store.0];
                            if s.count == 0 {
                                events.push(Event::Starved { store });
                            } else {
                                s.count -= 1;
                                events.push(Event::Dispensed {
                                    store,
                                    remaining: s.count,
                                });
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
                        Op::Pop { queue, to } => {
                            if steps == STEP_LIMIT {
                                events.push(Event::Hung);
                                return events;
                            }
                            steps += 1;
                            match self.queues[queue.0].words.pop_front() {
                                Some(tag) => {
                                    if let Dest::Store(store) = to {
                                        self.stores[store.0].count += 1;
                                    }
                                    events.push(Event::Pop { queue, tag, to });
                                    pending.push_back(Trigger::Popped { queue, tag });
                                    pending.push_back(Trigger::Arrived { at: to });
                                }
                                None => {
                                    events.push(Event::Empty { queue });
                                    pending.push_back(Trigger::Empty { queue });
                                }
                            }
                        }
                        Op::Move { store, queue, tag } => {
                            let s = &mut self.stores[store.0];
                            let q = &mut self.queues[queue.0];
                            if s.count == 0 {
                                events.push(Event::Starved { store });
                            } else if q.words.len() == q.cap {
                                events.push(Event::Full { queue, tag });
                            } else {
                                s.count -= 1;
                                q.words.push_back(tag);
                                events.push(Event::Move {
                                    store,
                                    queue,
                                    tag,
                                    remaining: s.count,
                                });
                            }
                        }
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

    fn reg(name: &'static str, modulus: u8, value: u8) -> Reg {
        Reg {
            name,
            modulus,
            value,
        }
    }

    /// Two registers and a carry: the low register wrapping steps the high one.
    fn counter(low: u8, high: u8) -> Device {
        Device {
            regs: vec![reg("low", 10, low), reg("high", 10, high)],
            stores: vec![],
            queues: vec![],
            tags: vec![],
            buttons: vec!["count"],
            rules: vec![
                Rule {
                    on: Trigger::Press(ButtonId(0)),
                    unless: vec![],
                    ops: vec![Op::Add {
                        reg: RegId(0),
                        dir: Dir::Up,
                        by: 1,
                    }],
                },
                Rule {
                    on: Trigger::Wrap {
                        reg: RegId(0),
                        dir: Dir::Up,
                    },
                    unless: vec![],
                    ops: vec![Op::Add {
                        reg: RegId(1),
                        dir: Dir::Up,
                        by: 1,
                    }],
                },
            ],
        }
    }

    #[test]
    fn a_wrap_carries_into_the_next_register() {
        let mut d = counter(9, 3);
        let events = d.press(ButtonId(0));
        assert_eq!((d.regs[0].value, d.regs[1].value), (0, 4));
        assert_eq!(
            events,
            vec![
                Event::Press {
                    button: ButtonId(0)
                },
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
    fn no_wrap_no_carry() {
        let mut d = counter(4, 3);
        d.press(ButtonId(0));
        assert_eq!((d.regs[0].value, d.regs[1].value), (5, 3));
    }

    /// A wrap is answered only after the rule that caused it has finished, and
    /// its conditions feel where the registers rest then, not where they were
    /// as the register came round.
    #[test]
    fn a_wrap_waits_for_the_rule_that_caused_it() {
        let (a, b) = (RegId(0), RegId(1));
        let up = |reg| Op::Add {
            reg,
            dir: Dir::Up,
            by: 1,
        };
        let guard = Cond { reg: b, is: 1 };
        let mut d = Device {
            regs: vec![reg("a", 2, 1), reg("b", 10, 0)],
            stores: vec![],
            queues: vec![],
            tags: vec![],
            buttons: vec!["go"],
            rules: vec![
                Rule {
                    on: Trigger::Press(ButtonId(0)),
                    unless: vec![],
                    ops: vec![up(a), up(b)],
                },
                Rule {
                    on: Trigger::Wrap {
                        reg: a,
                        dir: Dir::Up,
                    },
                    unless: vec![guard],
                    ops: vec![up(b)],
                },
            ],
        };
        let events = d.press(ButtonId(0));
        // Had the wrap been answered at once, b would have been at 0, the
        // guard clear, and b stepped twice.
        assert_eq!(d.regs[1].value, 1);
        let blocked = Event::Blocked { rule: 1, by: guard };
        assert_eq!(events.last(), Some(&blocked));
    }

    #[test]
    fn a_cascade_that_never_settles_hangs() {
        // A two-value register whose wrap winds it round again, for ever.
        let mut d = Device {
            regs: vec![reg("r", 2, 0)],
            stores: vec![],
            queues: vec![],
            tags: vec![],
            buttons: vec!["go"],
            rules: vec![
                Rule {
                    on: Trigger::Press(ButtonId(0)),
                    unless: vec![],
                    ops: vec![Op::Add {
                        reg: RegId(0),
                        dir: Dir::Up,
                        by: 2,
                    }],
                },
                Rule {
                    on: Trigger::Wrap {
                        reg: RegId(0),
                        dir: Dir::Up,
                    },
                    unless: vec![],
                    ops: vec![Op::Add {
                        reg: RegId(0),
                        dir: Dir::Up,
                        by: 2,
                    }],
                },
            ],
        };
        let events = d.press(ButtonId(0));
        assert_eq!(events.last(), Some(&Event::Hung));
        let ticks = events
            .iter()
            .filter(|e| matches!(e, Event::Tick { .. }))
            .count();
        assert_eq!(ticks as u32, STEP_LIMIT);
    }

    const LINE: QueueId = QueueId(0);
    const BIN: StoreId = StoreId(0);
    const PLAIN: Tag = Tag(0);
    const ODD: Tag = Tag(1);

    /// A queue with room for two, a store under it, and a register that an odd
    /// word leaving the queue steps. Buttons 0 and 1 load a plain word and an
    /// odd one, 2 lets one fall into the store and 3 lets one out.
    fn line() -> Device {
        let on = |button, op| Rule {
            on: Trigger::Press(ButtonId(button)),
            unless: vec![],
            ops: vec![op],
        };
        let put = |tag| Op::Push { queue: LINE, tag };
        let pop = |to| Op::Pop { queue: LINE, to };
        let count = |reg| Op::Add {
            reg: RegId(reg),
            dir: Dir::Up,
            by: 1,
        };
        let then = |trigger, reg| Rule {
            on: trigger,
            unless: vec![],
            ops: vec![count(reg)],
        };
        Device {
            regs: vec![reg("odd", 10, 0), reg("out", 10, 0), reg("dry", 10, 0)],
            stores: vec![Store {
                name: "bin",
                count: 0,
            }],
            queues: vec![Queue {
                name: "line",
                cap: 2,
                words: VecDeque::new(),
            }],
            tags: vec!["plain", "odd"],
            buttons: vec!["plain", "odd", "keep", "back"],
            rules: vec![
                on(0, put(PLAIN)),
                on(1, put(ODD)),
                on(2, pop(Dest::Store(BIN))),
                on(3, pop(Dest::Out)),
                then(
                    Trigger::Popped {
                        queue: LINE,
                        tag: ODD,
                    },
                    0,
                ),
                then(Trigger::Arrived { at: Dest::Out }, 1),
                then(Trigger::Empty { queue: LINE }, 2),
            ],
        }
    }

    #[test]
    fn a_queue_gives_up_its_words_in_the_order_they_came() {
        let mut d = line();
        d.press(ButtonId(1));
        d.press(ButtonId(0));
        let popped = |tag, to| Event::Pop {
            queue: LINE,
            tag,
            to,
        };
        assert!(d
            .press(ButtonId(2))
            .contains(&popped(ODD, Dest::Store(BIN))));
        assert!(d.press(ButtonId(3)).contains(&popped(PLAIN, Dest::Out)));
        // The store has the odd word now, and cannot say it was odd.
        assert_eq!(d.stores[0].count, 1);
        // Felt as it left: one odd word. Felt arriving outside: one word.
        assert_eq!((d.regs[0].value, d.regs[1].value), (1, 1));
    }

    #[test]
    fn a_full_queue_refuses_and_an_empty_one_runs_dry() {
        let mut d = line();
        d.press(ButtonId(0));
        d.press(ButtonId(0));
        let full = Event::Full {
            queue: LINE,
            tag: ODD,
        };
        assert_eq!(d.press(ButtonId(1)).last(), Some(&full));
        assert_eq!(d.queues[0].words, [PLAIN, PLAIN]);
        d.press(ButtonId(3));
        d.press(ButtonId(3));
        assert_eq!(d.regs[2].value, 0);
        assert!(d.press(ButtonId(3)).contains(&Event::Empty { queue: LINE }));
        assert_eq!(d.regs[2].value, 1);
    }

    /// What falls into the store comes back up the queue as a plain word,
    /// whatever it was, and goes in behind what already waits.
    #[test]
    fn a_store_gives_up_what_it_cannot_tell_apart() {
        let mut d = line();
        d.buttons.push("up");
        d.rules.push(Rule {
            on: Trigger::Press(ButtonId(4)),
            unless: vec![],
            ops: vec![Op::Move {
                store: BIN,
                queue: LINE,
                tag: PLAIN,
            }],
        });
        assert_eq!(
            d.press(ButtonId(4)).last(),
            Some(&Event::Starved { store: BIN })
        );
        d.press(ButtonId(1));
        d.press(ButtonId(2));
        d.press(ButtonId(1));
        let moved = Event::Move {
            store: BIN,
            queue: LINE,
            tag: PLAIN,
            remaining: 0,
        };
        assert_eq!(d.press(ButtonId(4)).last(), Some(&moved));
        assert_eq!(d.queues[0].words, [ODD, PLAIN]);
        // With the queue full the word stays where it was.
        d.stores[0].count = 1;
        let full = Event::Full {
            queue: LINE,
            tag: PLAIN,
        };
        assert_eq!(d.press(ButtonId(4)).last(), Some(&full));
        assert_eq!(d.stores[0].count, 1);
    }

    #[test]
    fn a_queue_that_is_asked_for_ever_hangs() {
        // Running dry asks again.
        let mut d = line();
        d.rules.push(Rule {
            on: Trigger::Empty { queue: LINE },
            unless: vec![],
            ops: vec![Op::Pop {
                queue: LINE,
                to: Dest::Out,
            }],
        });
        d.regs.truncate(2);
        d.rules.retain(|r| {
            r.ops
                != [Op::Add {
                    reg: RegId(2),
                    dir: Dir::Up,
                    by: 1,
                }]
        });
        assert_eq!(d.press(ButtonId(3)).last(), Some(&Event::Hung));
    }
}
