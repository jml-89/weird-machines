//! Wheels, hoppers, chutes and linkages, and the one function that moves them.
//!
//! These five things are true of the engine as it stands. They were arrived
//! at with the machines there are, and the next may well need more:
//!
//! 1. **Wheels wrap.** A wheel has a fixed number of positions; going past
//!    either end comes back round.
//! 2. **Notches are local.** A pawl senses one position of one wheel. It cannot
//!    compare, and it cannot sense a range.
//! 3. **Linkages are conditional nudges.** When something happens, and no pawl
//!    objects, wheels are nudged. Nudges cascade.
//! 4. **Chutes are blind.** A chute keeps its tokens in the order they came
//!    and lets the first one go without knowing what it is. A linkage can
//!    feel what it was only once it has left.
//! 5. **Hoppers are blinder.** Nothing can feel what a hopper holds, or that
//!    a token has left it. A linkage can feel only that one was asked for a
//!    token and had none.
//!
//! The crate is pure: `no_std`, no `unsafe`, no dependencies. Its tests are
//! built with `std`; nothing else is.

#![cfg_attr(not(test), no_std)]

extern crate alloc;

use alloc::collections::VecDeque;
use alloc::vec;
use alloc::vec::Vec;

/// Clicks, falls and askings of an empty hopper one input may cause before
/// the mechanism is declared jammed. A linkage table can describe a cascade that never settles; this
/// bounds it.
pub const JAM_LIMIT: u32 = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WheelId(pub usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct HopperId(pub usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct InputId(pub usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ChuteId(pub usize);

/// What a token is: its place among the machine's `kinds`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Kind(pub usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Dir {
    Forward,
    Back,
}

/// A ring of `size` positions, resting at `pos`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Wheel {
    pub name: &'static str,
    pub size: u8,
    pub pos: u8,
}

/// A store of identical tokens that can only be released one at a time. A
/// token that falls into one is from then on like every other in it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Hopper {
    pub name: &'static str,
    pub count: u32,
}

/// A tube that keeps its tokens, and what each one is, in the order they came.
/// Only the first in can leave. The chute lets it go without knowing what it
/// is: a linkage can feel that only once it has left.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Chute {
    pub name: &'static str,
    /// How many tokens it has room for.
    pub room: usize,
    /// What waits in it, the first in at the front.
    pub holds: VecDeque<Kind>,
}

/// Where a token that leaves a chute lands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Dest {
    Hopper(HopperId),
    /// Out of the machine, and back to whoever is standing at it.
    Out,
}

/// One position of one wheel: all a pawl can sense.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Notch {
    pub wheel: WheelId,
    pub at: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Trigger {
    /// The player worked this input.
    Input(InputId),
    /// This wheel passed its end going this way.
    Wrap { wheel: WheelId, dir: Dir },
    /// A token of this kind left this chute.
    Leaves { chute: ChuteId, kind: Kind },
    /// A token out of a chute landed here. What it was cannot be felt.
    Lands { at: Dest },
    /// This chute was asked for a token and had none.
    Dry { chute: ChuteId },
    /// This hopper was asked for a token and had none. Nothing can feel what
    /// a hopper holds; only that it has just failed to give.
    Empty { hopper: HopperId },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Effect {
    Nudge {
        wheel: WheelId,
        dir: Dir,
        clicks: u8,
    },
    Release {
        hopper: HopperId,
    },
    /// Put a token of this kind in at the back of the chute.
    Insert {
        chute: ChuteId,
        kind: Kind,
    },
    /// Let the chute's first token fall to `to`.
    Fall {
        chute: ChuteId,
        to: Dest,
    },
    /// Take a token out of the hopper and put it in at the back of the chute.
    /// The hopper cannot say what it was, so it goes in as `kind`.
    Pass {
        hopper: HopperId,
        chute: ChuteId,
        kind: Kind,
    },
}

/// When `trigger` happens, and no pawl in `pawls` sits in its notch, apply
/// `effects` in order.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Linkage {
    pub trigger: Trigger,
    pub pawls: Vec<Notch>,
    pub effects: Vec<Effect>,
}

/// What happened, in the order it happened. The kernel's only output.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Input {
        input: InputId,
    },
    /// This linkage's trigger came and no pawl objected. What it did
    /// follows. `linkage` is its place in the machine's table.
    Worked {
        linkage: usize,
    },
    /// A pawl sat in this notch and stopped this linkage.
    Blocked {
        linkage: usize,
        notch: Notch,
    },
    Click {
        wheel: WheelId,
        dir: Dir,
        from: u8,
        to: u8,
    },
    Wrap {
        wheel: WheelId,
        dir: Dir,
    },
    Drop {
        hopper: HopperId,
        remaining: u32,
    },
    /// A release was called for, and the hopper had nothing to give.
    Empty {
        hopper: HopperId,
    },
    /// A token went into this chute.
    Insert {
        chute: ChuteId,
        kind: Kind,
    },
    /// The chute was full, and the token came straight back.
    Refused {
        chute: ChuteId,
        kind: Kind,
    },
    /// The chute's first token left it and landed at `to`.
    Fall {
        chute: ChuteId,
        kind: Kind,
        to: Dest,
    },
    /// A token was called for, and the chute had none.
    Dry {
        chute: ChuteId,
    },
    /// The hopper gave a token up into the chute, as one of this kind.
    Pass {
        hopper: HopperId,
        chute: ChuteId,
        kind: Kind,
        remaining: u32,
    },
    /// The cascade did not settle within [`JAM_LIMIT`] moves and was stopped.
    Jam,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Machine {
    pub wheels: Vec<Wheel>,
    pub hoppers: Vec<Hopper>,
    pub chutes: Vec<Chute>,
    /// The name of each kind of token a chute can hold.
    pub kinds: Vec<&'static str>,
    pub inputs: Vec<&'static str>,
    pub linkages: Vec<Linkage>,
}

impl Machine {
    pub fn wheel(&self, id: WheelId) -> &Wheel {
        &self.wheels[id.0]
    }

    pub fn hopper(&self, id: HopperId) -> &Hopper {
        &self.hoppers[id.0]
    }

    pub fn chute(&self, id: ChuteId) -> &Chute {
        &self.chutes[id.0]
    }

    /// Work one input and let the mechanism settle.
    pub fn press(&mut self, input: InputId) -> Vec<Event> {
        let mut events = vec![Event::Input { input }];
        let mut pending = VecDeque::from([Trigger::Input(input)]);
        // Clicks, falls and askings of an empty hopper so far: everything
        // that could go on for ever.
        let mut moves = 0u32;

        while let Some(trigger) = pending.pop_front() {
            for i in 0..self.linkages.len() {
                if self.linkages[i].trigger != trigger {
                    continue;
                }
                if let Some(notch) = self.blocking_pawl(i) {
                    events.push(Event::Blocked { linkage: i, notch });
                    continue;
                }
                events.push(Event::Worked { linkage: i });
                for e in 0..self.linkages[i].effects.len() {
                    match self.linkages[i].effects[e] {
                        Effect::Nudge {
                            wheel,
                            dir,
                            clicks: n,
                        } => {
                            for _ in 0..n {
                                if moves == JAM_LIMIT {
                                    events.push(Event::Jam);
                                    return events;
                                }
                                moves += 1;
                                self.click(wheel, dir, &mut events, &mut pending);
                            }
                        }
                        Effect::Release { hopper } => {
                            let h = &mut self.hoppers[hopper.0];
                            if h.count == 0 {
                                if moves == JAM_LIMIT {
                                    events.push(Event::Jam);
                                    return events;
                                }
                                moves += 1;
                                events.push(Event::Empty { hopper });
                                pending.push_back(Trigger::Empty { hopper });
                            } else {
                                h.count -= 1;
                                events.push(Event::Drop {
                                    hopper,
                                    remaining: h.count,
                                });
                            }
                        }
                        Effect::Insert { chute, kind } => {
                            let c = &mut self.chutes[chute.0];
                            if c.holds.len() == c.room {
                                events.push(Event::Refused { chute, kind });
                            } else {
                                c.holds.push_back(kind);
                                events.push(Event::Insert { chute, kind });
                            }
                        }
                        Effect::Fall { chute, to } => {
                            if moves == JAM_LIMIT {
                                events.push(Event::Jam);
                                return events;
                            }
                            moves += 1;
                            match self.chutes[chute.0].holds.pop_front() {
                                Some(kind) => {
                                    if let Dest::Hopper(hopper) = to {
                                        self.hoppers[hopper.0].count += 1;
                                    }
                                    events.push(Event::Fall { chute, kind, to });
                                    pending.push_back(Trigger::Leaves { chute, kind });
                                    pending.push_back(Trigger::Lands { at: to });
                                }
                                None => {
                                    events.push(Event::Dry { chute });
                                    pending.push_back(Trigger::Dry { chute });
                                }
                            }
                        }
                        Effect::Pass {
                            hopper,
                            chute,
                            kind,
                        } => {
                            let h = &mut self.hoppers[hopper.0];
                            let c = &mut self.chutes[chute.0];
                            if h.count == 0 {
                                if moves == JAM_LIMIT {
                                    events.push(Event::Jam);
                                    return events;
                                }
                                moves += 1;
                                events.push(Event::Empty { hopper });
                                pending.push_back(Trigger::Empty { hopper });
                            } else if c.holds.len() == c.room {
                                events.push(Event::Refused { chute, kind });
                            } else {
                                h.count -= 1;
                                c.holds.push_back(kind);
                                events.push(Event::Pass {
                                    hopper,
                                    chute,
                                    kind,
                                    remaining: h.count,
                                });
                            }
                        }
                    }
                }
            }
        }
        events
    }

    fn blocking_pawl(&self, linkage: usize) -> Option<Notch> {
        self.linkages[linkage]
            .pawls
            .iter()
            .copied()
            .find(|n| self.wheels[n.wheel.0].pos == n.at)
    }

    fn click(
        &mut self,
        wheel: WheelId,
        dir: Dir,
        events: &mut Vec<Event>,
        pending: &mut VecDeque<Trigger>,
    ) {
        let w = &mut self.wheels[wheel.0];
        let from = w.pos;
        let last = w.size - 1;
        let (to, wrapped) = match dir {
            Dir::Forward if from == last => (0, true),
            Dir::Forward => (from + 1, false),
            Dir::Back if from == 0 => (last, true),
            Dir::Back => (from - 1, false),
        };
        w.pos = to;
        events.push(Event::Click {
            wheel,
            dir,
            from,
            to,
        });
        if wrapped {
            events.push(Event::Wrap { wheel, dir });
            pending.push_back(Trigger::Wrap { wheel, dir });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wheel(name: &'static str, size: u8, pos: u8) -> Wheel {
        Wheel { name, size, pos }
    }

    /// Two wheels and a carry: the units wheel wrapping nudges the tens wheel.
    fn odometer(units: u8, tens: u8) -> Machine {
        Machine {
            wheels: vec![wheel("units", 10, units), wheel("tens", 10, tens)],
            hoppers: vec![],
            chutes: vec![],
            kinds: vec![],
            inputs: vec!["count"],
            linkages: vec![
                Linkage {
                    trigger: Trigger::Input(InputId(0)),
                    pawls: vec![],
                    effects: vec![Effect::Nudge {
                        wheel: WheelId(0),
                        dir: Dir::Forward,
                        clicks: 1,
                    }],
                },
                Linkage {
                    trigger: Trigger::Wrap {
                        wheel: WheelId(0),
                        dir: Dir::Forward,
                    },
                    pawls: vec![],
                    effects: vec![Effect::Nudge {
                        wheel: WheelId(1),
                        dir: Dir::Forward,
                        clicks: 1,
                    }],
                },
            ],
        }
    }

    #[test]
    fn a_wrap_cascades_into_the_next_wheel() {
        let mut m = odometer(9, 3);
        let events = m.press(InputId(0));
        assert_eq!((m.wheels[0].pos, m.wheels[1].pos), (0, 4));
        assert_eq!(
            events,
            vec![
                Event::Input { input: InputId(0) },
                Event::Worked { linkage: 0 },
                Event::Click {
                    wheel: WheelId(0),
                    dir: Dir::Forward,
                    from: 9,
                    to: 0
                },
                Event::Wrap {
                    wheel: WheelId(0),
                    dir: Dir::Forward
                },
                Event::Worked { linkage: 1 },
                Event::Click {
                    wheel: WheelId(1),
                    dir: Dir::Forward,
                    from: 3,
                    to: 4
                },
            ]
        );
    }

    #[test]
    fn no_wrap_no_carry() {
        let mut m = odometer(4, 3);
        m.press(InputId(0));
        assert_eq!((m.wheels[0].pos, m.wheels[1].pos), (5, 3));
    }

    /// A wrap is answered only after the linkage that caused it has finished,
    /// and its pawls feel where the wheels rest then, not where they were as
    /// the wheel came round.
    #[test]
    fn a_wrap_waits_for_the_linkage_that_caused_it() {
        let (a, b) = (WheelId(0), WheelId(1));
        let forward = |wheel| Effect::Nudge {
            wheel,
            dir: Dir::Forward,
            clicks: 1,
        };
        let guard = Notch { wheel: b, at: 1 };
        let mut m = Machine {
            wheels: vec![wheel("a", 2, 1), wheel("b", 10, 0)],
            hoppers: vec![],
            chutes: vec![],
            kinds: vec![],
            inputs: vec!["go"],
            linkages: vec![
                Linkage {
                    trigger: Trigger::Input(InputId(0)),
                    pawls: vec![],
                    effects: vec![forward(a), forward(b)],
                },
                Linkage {
                    trigger: Trigger::Wrap {
                        wheel: a,
                        dir: Dir::Forward,
                    },
                    pawls: vec![guard],
                    effects: vec![forward(b)],
                },
            ],
        };
        let events = m.press(InputId(0));
        // Had the wrap been answered at once, b would have been at 0, the
        // pawl clear, and b nudged twice.
        assert_eq!(m.wheels[1].pos, 1);
        let blocked = Event::Blocked {
            linkage: 1,
            notch: guard,
        };
        assert_eq!(events.last(), Some(&blocked));
    }

    #[test]
    fn a_cascade_that_never_settles_jams() {
        // A two-place wheel whose wrap winds it round again, for ever.
        let mut m = Machine {
            wheels: vec![wheel("w", 2, 0)],
            hoppers: vec![],
            chutes: vec![],
            kinds: vec![],
            inputs: vec!["go"],
            linkages: vec![
                Linkage {
                    trigger: Trigger::Input(InputId(0)),
                    pawls: vec![],
                    effects: vec![Effect::Nudge {
                        wheel: WheelId(0),
                        dir: Dir::Forward,
                        clicks: 2,
                    }],
                },
                Linkage {
                    trigger: Trigger::Wrap {
                        wheel: WheelId(0),
                        dir: Dir::Forward,
                    },
                    pawls: vec![],
                    effects: vec![Effect::Nudge {
                        wheel: WheelId(0),
                        dir: Dir::Forward,
                        clicks: 2,
                    }],
                },
            ],
        };
        let events = m.press(InputId(0));
        assert_eq!(events.last(), Some(&Event::Jam));
        let clicks = events
            .iter()
            .filter(|e| matches!(e, Event::Click { .. }))
            .count();
        assert_eq!(clicks as u32, JAM_LIMIT);
    }

    const TUBE: ChuteId = ChuteId(0);
    const BOX: HopperId = HopperId(0);
    const PLAIN: Kind = Kind(0);
    const ODD: Kind = Kind(1);

    /// A tube with room for two, a box under it, and a wheel that an odd
    /// token leaving the tube advances. Input 0 and 1 put in a plain token
    /// and an odd one, 2 lets one fall into the box and 3 lets one out.
    fn tube() -> Machine {
        let on = |input, effect| Linkage {
            trigger: Trigger::Input(InputId(input)),
            pawls: vec![],
            effects: vec![effect],
        };
        let put = |kind| Effect::Insert { chute: TUBE, kind };
        let fall = |to| Effect::Fall { chute: TUBE, to };
        let count = |wheel| Effect::Nudge {
            wheel: WheelId(wheel),
            dir: Dir::Forward,
            clicks: 1,
        };
        let then = |trigger, wheel| Linkage {
            trigger,
            pawls: vec![],
            effects: vec![count(wheel)],
        };
        Machine {
            wheels: vec![
                wheel("odd", 10, 0),
                wheel("out", 10, 0),
                wheel("dry", 10, 0),
            ],
            hoppers: vec![Hopper {
                name: "box",
                count: 0,
            }],
            chutes: vec![Chute {
                name: "tube",
                room: 2,
                holds: VecDeque::new(),
            }],
            kinds: vec!["plain", "odd"],
            inputs: vec!["plain", "odd", "keep", "back"],
            linkages: vec![
                on(0, put(PLAIN)),
                on(1, put(ODD)),
                on(2, fall(Dest::Hopper(BOX))),
                on(3, fall(Dest::Out)),
                then(
                    Trigger::Leaves {
                        chute: TUBE,
                        kind: ODD,
                    },
                    0,
                ),
                then(Trigger::Lands { at: Dest::Out }, 1),
                then(Trigger::Dry { chute: TUBE }, 2),
            ],
        }
    }

    #[test]
    fn a_chute_gives_up_its_tokens_in_the_order_they_came() {
        let mut m = tube();
        m.press(InputId(1));
        m.press(InputId(0));
        let fell = |kind, to| Event::Fall {
            chute: TUBE,
            kind,
            to,
        };
        assert!(m.press(InputId(2)).contains(&fell(ODD, Dest::Hopper(BOX))));
        assert!(m.press(InputId(3)).contains(&fell(PLAIN, Dest::Out)));
        // The box has the odd token now, and cannot say it was odd.
        assert_eq!(m.hoppers[0].count, 1);
        // Felt as it left: one odd token. Felt landing outside: one token.
        assert_eq!((m.wheels[0].pos, m.wheels[1].pos), (1, 1));
    }

    #[test]
    fn a_full_chute_refuses_and_an_empty_one_runs_dry() {
        let mut m = tube();
        m.press(InputId(0));
        m.press(InputId(0));
        let refused = Event::Refused {
            chute: TUBE,
            kind: ODD,
        };
        assert_eq!(m.press(InputId(1)).last(), Some(&refused));
        assert_eq!(m.chutes[0].holds, [PLAIN, PLAIN]);
        m.press(InputId(3));
        m.press(InputId(3));
        assert_eq!(m.wheels[2].pos, 0);
        assert!(m.press(InputId(3)).contains(&Event::Dry { chute: TUBE }));
        assert_eq!(m.wheels[2].pos, 1);
    }

    /// What falls into the box comes back up the tube as a plain token,
    /// whatever it was, and goes in behind what already waits.
    #[test]
    fn a_hopper_passes_up_what_it_cannot_tell_apart() {
        let mut m = tube();
        m.inputs.push("up");
        m.linkages.push(Linkage {
            trigger: Trigger::Input(InputId(4)),
            pawls: vec![],
            effects: vec![Effect::Pass {
                hopper: BOX,
                chute: TUBE,
                kind: PLAIN,
            }],
        });
        assert_eq!(
            m.press(InputId(4)).last(),
            Some(&Event::Empty { hopper: BOX })
        );
        m.press(InputId(1));
        m.press(InputId(2));
        m.press(InputId(1));
        let passed = Event::Pass {
            hopper: BOX,
            chute: TUBE,
            kind: PLAIN,
            remaining: 0,
        };
        assert_eq!(m.press(InputId(4)).last(), Some(&passed));
        assert_eq!(m.chutes[0].holds, [ODD, PLAIN]);
        // With the tube full the token stays where it was.
        m.hoppers[0].count = 1;
        let refused = Event::Refused {
            chute: TUBE,
            kind: PLAIN,
        };
        assert_eq!(m.press(InputId(4)).last(), Some(&refused));
        assert_eq!(m.hoppers[0].count, 1);
    }

    /// A hopper says it is empty only when it is asked, and a linkage can
    /// answer that. One that answers by asking again jams.
    #[test]
    fn an_empty_hopper_is_felt_when_it_is_asked() {
        let mut m = tube();
        m.inputs.push("give");
        m.linkages.push(Linkage {
            trigger: Trigger::Input(InputId(4)),
            pawls: vec![],
            effects: vec![Effect::Release { hopper: BOX }],
        });
        m.linkages.push(Linkage {
            trigger: Trigger::Empty { hopper: BOX },
            pawls: vec![],
            effects: vec![Effect::Nudge {
                wheel: WheelId(0),
                dir: Dir::Forward,
                clicks: 1,
            }],
        });
        m.hoppers[0].count = 1;
        m.press(InputId(4));
        assert_eq!((m.hoppers[0].count, m.wheels[0].pos), (0, 0));
        let events = m.press(InputId(4));
        assert!(events.contains(&Event::Empty { hopper: BOX }));
        assert_eq!(m.wheels[0].pos, 1);
        m.linkages.push(Linkage {
            trigger: Trigger::Empty { hopper: BOX },
            pawls: vec![],
            effects: vec![Effect::Release { hopper: BOX }],
        });
        assert_eq!(m.press(InputId(4)).last(), Some(&Event::Jam));
    }

    #[test]
    fn a_chute_that_is_asked_for_ever_jams() {
        // Running dry asks again.
        let mut m = tube();
        m.linkages.push(Linkage {
            trigger: Trigger::Dry { chute: TUBE },
            pawls: vec![],
            effects: vec![Effect::Fall {
                chute: TUBE,
                to: Dest::Out,
            }],
        });
        m.wheels.truncate(2);
        m.linkages.retain(|k| {
            k.effects
                != [Effect::Nudge {
                    wheel: WheelId(2),
                    dir: Dir::Forward,
                    clicks: 1,
                }]
        });
        assert_eq!(m.press(InputId(3)).last(), Some(&Event::Jam));
    }
}
