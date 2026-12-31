//! Wheels, hoppers and linkages, and the one function that moves them.

use std::collections::VecDeque;

/// Clicks one input may cause before the mechanism is declared jammed. A
/// linkage table can describe a cascade that never settles; this bounds it.
pub const JAM_LIMIT: u32 = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WheelId(pub usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct HopperId(pub usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct InputId(pub usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Forward,
    Back,
}

/// A ring of `size` positions, resting at `pos`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wheel {
    pub name: &'static str,
    pub size: u8,
    pub pos: u8,
}

/// A store of identical tokens that can only be released one at a time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hopper {
    pub name: &'static str,
    pub count: u32,
}

/// One position of one wheel: all a pawl can sense.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Notch {
    pub wheel: WheelId,
    pub at: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trigger {
    /// The player worked this input.
    Input(InputId),
    /// This wheel passed its end going this way.
    Wrap { wheel: WheelId, dir: Dir },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Nudge {
        wheel: WheelId,
        dir: Dir,
        clicks: u8,
    },
    Release {
        hopper: HopperId,
    },
}

/// When `trigger` happens, and no pawl in `pawls` sits in its notch, apply
/// `effects` in order.
#[derive(Clone, Debug, PartialEq, Eq)]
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
    /// A pawl sat in this notch and stopped a linkage.
    Blocked {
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
    /// The cascade did not settle within [`JAM_LIMIT`] clicks and was stopped.
    Jam,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Machine {
    pub wheels: Vec<Wheel>,
    pub hoppers: Vec<Hopper>,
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

    /// Work one input and let the mechanism settle.
    pub fn press(&mut self, input: InputId) -> Vec<Event> {
        let mut events = vec![Event::Input { input }];
        let mut pending = VecDeque::from([Trigger::Input(input)]);
        let mut clicks = 0u32;

        while let Some(trigger) = pending.pop_front() {
            for i in 0..self.linkages.len() {
                if self.linkages[i].trigger != trigger {
                    continue;
                }
                if let Some(notch) = self.blocking_pawl(i) {
                    events.push(Event::Blocked { notch });
                    continue;
                }
                for e in 0..self.linkages[i].effects.len() {
                    match self.linkages[i].effects[e] {
                        Effect::Nudge {
                            wheel,
                            dir,
                            clicks: n,
                        } => {
                            for _ in 0..n {
                                if clicks == JAM_LIMIT {
                                    events.push(Event::Jam);
                                    return events;
                                }
                                clicks += 1;
                                self.click(wheel, dir, &mut events, &mut pending);
                            }
                        }
                        Effect::Release { hopper } => {
                            let h = &mut self.hoppers[hopper.0];
                            if h.count == 0 {
                                events.push(Event::Empty { hopper });
                            } else {
                                h.count -= 1;
                                events.push(Event::Drop {
                                    hopper,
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
        assert_eq!(events.last(), Some(&Event::Blocked { notch: guard }));
    }

    #[test]
    fn a_cascade_that_never_settles_jams() {
        // A two-place wheel whose wrap winds it round again, for ever.
        let mut m = Machine {
            wheels: vec![wheel("w", 2, 0)],
            hoppers: vec![],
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
}
