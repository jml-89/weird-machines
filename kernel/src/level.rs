//! A level is a machine, the manual that describes it, and orders: things the
//! manual says cannot be done, for the player to do. A session is one sitting
//! at it.

use crate::machine::{Dest, Event, HopperId, InputId, Kind, Machine};

/// One thing that came out of the machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    /// A token released from this hopper.
    Hopper(HopperId),
    /// A token of this kind, let back out of a chute.
    Token(Kind),
}

/// So many of one thing in a row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run {
    pub item: Item,
    pub count: u32,
}

/// What came out, in the order it came, as runs.
pub fn runs(events: &[Event]) -> Vec<Run> {
    let mut runs: Vec<Run> = Vec::new();
    for event in events {
        let item = match *event {
            Event::Drop { hopper, .. } => Item::Hopper(hopper),
            Event::Fall {
                kind,
                to: Dest::Out,
                ..
            } => Item::Token(kind),
            _ => continue,
        };
        match runs.last_mut() {
            Some(run) if run.item == item => run.count += 1,
            _ => runs.push(Run { item, count: 1 }),
        }
    }
    runs
}

/// What a goal counts as the price of doing it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cost {
    /// Workings of this input.
    Worked(InputId),
    /// Tokens of this kind that have fallen into this hopper.
    Kept { kind: Kind, hopper: HopperId },
}

/// What has been done to a machine since it was fresh, as far as any goal
/// cares.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Tally {
    /// How often each input has been worked.
    worked: Vec<u32>,
    /// How many tokens each hopper has released.
    dropped: Vec<u32>,
    /// For each hopper, how many tokens of each kind have fallen into it.
    kept: Vec<Vec<u32>>,
}

impl Tally {
    pub fn new(machine: &Machine) -> Self {
        Tally {
            worked: vec![0; machine.inputs.len()],
            dropped: vec![0; machine.hoppers.len()],
            kept: vec![vec![0; machine.kinds.len()]; machine.hoppers.len()],
        }
    }

    fn note(&mut self, events: &[Event]) {
        for event in events {
            match *event {
                Event::Input { input } => self.worked[input.0] += 1,
                Event::Drop { hopper, .. } => self.dropped[hopper.0] += 1,
                Event::Fall {
                    kind,
                    to: Dest::Hopper(hopper),
                    ..
                } => self.kept[hopper.0][kind.0] += 1,
                _ => {}
            }
        }
    }

    pub fn spent(&self, cost: Cost) -> u32 {
        match cost {
            Cost::Worked(input) => self.worked[input.0],
            Cost::Kept { kind, hopper } => self.kept[hopper.0][kind.0],
        }
    }

    /// How many tokens this hopper has released.
    pub fn dropped(&self, hopper: HopperId) -> u32 {
        self.dropped[hopper.0]
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Goal {
    /// The manual says emptying `hopper` costs `claimed`. Empty it for less.
    Empty {
        hopper: HopperId,
        cost: Cost,
        claimed: u32,
    },
    /// The manual says each token out of `hopper` costs `each`. Have more out
    /// than that has paid for.
    Price {
        hopper: HopperId,
        cost: Cost,
        each: u32,
    },
    /// Make one working of `input` pay out exactly `runs`, having spent less
    /// than `under` since the reset.
    Pull {
        input: InputId,
        runs: Vec<Run>,
        cost: Cost,
        under: u32,
    },
}

impl Goal {
    /// What this goal counts as spent.
    pub fn cost(&self) -> Cost {
        match *self {
            Goal::Empty { cost, .. } | Goal::Price { cost, .. } | Goal::Pull { cost, .. } => cost,
        }
    }

    /// What `input` settled, if anything. `machine` is the machine now,
    /// `events` are what `input` caused and `tally` is everything done since
    /// the machine was fresh, `input` included.
    fn judge(
        &self,
        machine: &Machine,
        input: Option<InputId>,
        events: &[Event],
        tally: &Tally,
    ) -> Verdict {
        let spent = tally.spent(self.cost());
        match self {
            Goal::Empty {
                hopper, claimed, ..
            } => match machine.hopper(*hopper).count {
                0 if spent < *claimed => Verdict::Falsified { cost: spent },
                0 => Verdict::Upheld { cost: spent },
                _ => Verdict::Open,
            },
            Goal::Price { hopper, each, .. } => {
                if tally.dropped(*hopper) * each > spent {
                    Verdict::Falsified { cost: spent }
                } else {
                    Verdict::Open
                }
            }
            Goal::Pull {
                input: pulled,
                runs: wanted,
                under,
                ..
            } => {
                if input == Some(*pulled) && spent < *under && runs(events) == *wanted {
                    Verdict::Falsified { cost: spent }
                } else {
                    Verdict::Open
                }
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Order {
    pub text: &'static str,
    pub goal: Goal,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Level {
    pub title: &'static str,
    /// What the machine says it does, a paragraph at a time.
    pub manual: &'static [&'static str],
    pub orders: Vec<Order>,
    pub machine: Machine,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Not settled yet.
    Open,
    /// Done, against what the manual says, for this much.
    Falsified { cost: u32 },
    /// The hopper was emptied, and the manual was right about the price.
    Upheld { cost: u32 },
}

#[derive(Clone, Debug)]
pub struct Session {
    level: Level,
    machine: Machine,
    tape: Vec<InputId>,
    tally: Tally,
    /// One for each order, for this attempt. Once settled a verdict stands
    /// until the reset: nothing done afterwards changes it.
    verdicts: Vec<Verdict>,
    /// The shortest tape yet that did each order. These outlast a reset: they
    /// are what the player has learnt the machine can be told to do.
    proofs: Vec<Option<Vec<InputId>>>,
}

impl Session {
    pub fn new(level: Level) -> Self {
        let machine = level.machine.clone();
        let orders = level.orders.len();
        let mut session = Session {
            tally: Tally::new(&machine),
            level,
            machine,
            tape: Vec::new(),
            verdicts: vec![Verdict::Open; orders],
            proofs: vec![None; orders],
        };
        session.settle(None, &[]);
        session
    }

    pub fn level(&self) -> &Level {
        &self.level
    }

    pub fn machine(&self) -> &Machine {
        &self.machine
    }

    /// Every input worked so far, in order. This is the player's program.
    pub fn tape(&self) -> &[InputId] {
        &self.tape
    }

    pub fn press(&mut self, input: InputId) -> Vec<Event> {
        self.tape.push(input);
        let events = self.machine.press(input);
        self.tally.note(&events);
        self.settle(Some(input), &events);
        events
    }

    /// Start the machine afresh. What has been proved stays proved.
    pub fn reset(&mut self) {
        self.machine = self.level.machine.clone();
        self.tape.clear();
        self.tally = Tally::new(&self.machine);
        self.verdicts.fill(Verdict::Open);
        self.settle(None, &[]);
    }

    fn settle(&mut self, input: Option<InputId>, events: &[Event]) {
        for (i, order) in self.level.orders.iter().enumerate() {
            if self.verdicts[i] != Verdict::Open {
                continue;
            }
            let verdict = order.goal.judge(&self.machine, input, events, &self.tally);
            self.verdicts[i] = verdict;
            let shorter = |old: &Vec<InputId>| self.tape.len() < old.len();
            if matches!(verdict, Verdict::Falsified { .. })
                && self.proofs[i].as_ref().is_none_or(shorter)
            {
                self.proofs[i] = Some(self.tape.clone());
            }
        }
    }

    pub fn presses(&self, input: InputId) -> u32 {
        self.tape.iter().filter(|&&i| i == input).count() as u32
    }

    /// What this attempt has cost so far, as `cost` counts it.
    pub fn spent(&self, cost: Cost) -> u32 {
        self.tally.spent(cost)
    }

    /// How order number `order` stands in this attempt.
    pub fn verdict(&self, order: usize) -> Verdict {
        self.verdicts[order]
    }

    pub fn verdicts(&self) -> &[Verdict] {
        &self.verdicts
    }

    /// The shortest tape that has done order number `order`, in this sitting.
    pub fn proof(&self, order: usize) -> Option<&[InputId]> {
        self.proofs[order].as_deref()
    }
}

/// The least that settles order number `order`, as its goal counts the cost,
/// and a shortest tape that does it for that much. `None` if nothing does.
#[cfg(test)]
pub(crate) fn cheapest(level: &Level, order: usize) -> Option<(u32, Vec<InputId>)> {
    use std::cmp::Reverse;
    use std::collections::{BinaryHeap, HashMap};

    // Two tapes that leave the wheels, hoppers and chutes alike, with as
    // much released from each hopper, can do the same from there on. Neither
    // way of counting the cost ever goes down, so the dearer one can be
    // dropped.
    type Key = (Vec<u8>, Vec<u32>, Vec<Vec<Kind>>, Vec<u32>);
    let key = |m: &Machine, t: &Tally| -> Key {
        (
            m.wheels.iter().map(|w| w.pos).collect(),
            m.hoppers.iter().map(|h| h.count).collect(),
            m.chutes
                .iter()
                .map(|c| c.holds.iter().copied().collect())
                .collect(),
            t.dropped.clone(),
        )
    };
    let goal = &level.orders[order].goal;
    let fresh = &level.machine;
    let start = Tally::new(fresh);
    let settled = |verdict: Verdict| verdict != Verdict::Open;
    if settled(goal.judge(fresh, None, &[], &start)) {
        return Some((0, Vec::new()));
    }
    // A node is a machine, what has been done to it and the tape that did
    // it; `None` for the machine marks a tape that settled the order.
    let mut best = HashMap::from([(key(fresh, &start), (0u32, 0usize))]);
    let mut nodes = vec![(Some((fresh.clone(), start)), Vec::new())];
    let mut heap = BinaryHeap::from([Reverse((0u32, 0usize, 0usize))]);

    while let Some(Reverse((cost, len, node))) = heap.pop() {
        let (state, tape) = nodes[node].clone();
        let Some((machine, tally)) = state else {
            return Some((cost, tape));
        };
        if best[&key(&machine, &tally)] < (cost, len) {
            continue;
        }
        for input in (0..machine.inputs.len()).map(InputId) {
            let (mut next, mut tally) = (machine.clone(), tally.clone());
            let events = next.press(input);
            tally.note(&events);
            let reached = (tally.spent(goal.cost()), len + 1);
            let mut tape = tape.clone();
            tape.push(input);
            if settled(goal.judge(&next, Some(input), &events, &tally)) {
                nodes.push((None, tape));
                heap.push(Reverse((reached.0, reached.1, nodes.len() - 1)));
                continue;
            }
            // A pull that must come in under a price is not worth chasing past it.
            if matches!(goal, Goal::Pull { under, .. } if reached.0 >= *under) {
                continue;
            }
            let seen = best
                .entry(key(&next, &tally))
                .or_insert((u32::MAX, usize::MAX));
            if reached < *seen {
                *seen = reached;
                nodes.push((Some((next, tally)), tape));
                heap.push(Reverse((reached.0, reached.1, nodes.len() - 1)));
            }
        }
    }
    None
}
