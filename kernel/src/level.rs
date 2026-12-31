//! A level is a machine, the manual that describes it, and orders: things the
//! manual says cannot be done, for the player to do. A session is one sitting
//! at it.

use crate::machine::{Event, HopperId, InputId, Machine};

/// So many tokens in a row out of one hopper.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run {
    pub hopper: HopperId,
    pub count: u32,
}

/// What came out, in the order it came, as runs.
pub fn runs(events: &[Event]) -> Vec<Run> {
    let mut runs: Vec<Run> = Vec::new();
    for event in events {
        if let Event::Drop { hopper, .. } = *event {
            match runs.last_mut() {
                Some(run) if run.hopper == hopper => run.count += 1,
                _ => runs.push(Run { hopper, count: 1 }),
            }
        }
    }
    runs
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Goal {
    /// The manual says emptying `hopper` takes `claimed` workings of `cost`.
    /// Empty it for fewer.
    Empty {
        hopper: HopperId,
        cost: InputId,
        claimed: u32,
    },
    /// The manual says each token out of `hopper` takes `each` workings of
    /// `cost`. Have more out than that has paid for.
    Price {
        hopper: HopperId,
        cost: InputId,
        each: u32,
    },
    /// Make one working of `input` pay out exactly `runs`, with `cost` worked
    /// fewer than `under` times since the reset.
    Pull {
        input: InputId,
        runs: Vec<Run>,
        cost: InputId,
        under: u32,
    },
}

impl Goal {
    /// The input whose workings this goal counts.
    pub fn cost(&self) -> InputId {
        match *self {
            Goal::Empty { cost, .. } | Goal::Price { cost, .. } | Goal::Pull { cost, .. } => cost,
        }
    }

    /// What `input` settled, if anything. `fresh` is the machine as the level
    /// gives it, `machine` is it now, `events` are what `input` caused and
    /// `spent` counts this goal's cost input so far, `input` included.
    fn judge(
        &self,
        fresh: &Machine,
        machine: &Machine,
        input: Option<InputId>,
        events: &[Event],
        spent: u32,
    ) -> Verdict {
        match self {
            Goal::Empty {
                hopper, claimed, ..
            } => match machine.hopper(*hopper).count {
                0 if spent < *claimed => Verdict::Falsified { cost: spent },
                0 => Verdict::Upheld { cost: spent },
                _ => Verdict::Open,
            },
            Goal::Price { hopper, each, .. } => {
                let out = fresh.hopper(*hopper).count - machine.hopper(*hopper).count;
                if out * each > spent {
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
    /// Done, against what the manual says, for this many of the cost input.
    Falsified { cost: u32 },
    /// The hopper was emptied, and the manual was right about the price.
    Upheld { cost: u32 },
}

#[derive(Clone, Debug)]
pub struct Session {
    level: Level,
    machine: Machine,
    tape: Vec<InputId>,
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
        self.settle(Some(input), &events);
        events
    }

    /// Start the machine afresh. What has been proved stays proved.
    pub fn reset(&mut self) {
        self.machine = self.level.machine.clone();
        self.tape.clear();
        self.verdicts.fill(Verdict::Open);
        self.settle(None, &[]);
    }

    fn settle(&mut self, input: Option<InputId>, events: &[Event]) {
        for (i, order) in self.level.orders.iter().enumerate() {
            if self.verdicts[i] != Verdict::Open {
                continue;
            }
            let spent = self.presses(order.goal.cost());
            let verdict =
                order
                    .goal
                    .judge(&self.level.machine, &self.machine, input, events, spent);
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

/// The fewest workings of its cost input that settle order number `order`, and
/// a shortest tape that does it for that many. `None` if nothing does.
#[cfg(test)]
pub(crate) fn cheapest(level: &Level, order: usize) -> Option<(u32, Vec<InputId>)> {
    use std::cmp::Reverse;
    use std::collections::{BinaryHeap, HashMap};

    let key = |m: &Machine| -> (Vec<u8>, Vec<u32>) {
        (
            m.wheels.iter().map(|w| w.pos).collect(),
            m.hoppers.iter().map(|h| h.count).collect(),
        )
    };
    let goal = &level.orders[order].goal;
    let fresh = &level.machine;
    let settled = |verdict: Verdict| verdict != Verdict::Open;
    if settled(goal.judge(fresh, fresh, None, &[], 0)) {
        return Some((0, Vec::new()));
    }
    // A node is a machine and the tape that got it there; `None` for the
    // machine marks a tape that settled the order.
    let mut nodes = vec![(Some(fresh.clone()), Vec::new())];
    let mut best = HashMap::from([(key(fresh), (0u32, 0usize))]);
    let mut heap = BinaryHeap::from([Reverse((0u32, 0usize, 0usize))]);

    while let Some(Reverse((cost, len, node))) = heap.pop() {
        let (machine, tape) = nodes[node].clone();
        let Some(machine) = machine else {
            return Some((cost, tape));
        };
        if best[&key(&machine)] < (cost, len) {
            continue;
        }
        for input in (0..machine.inputs.len()).map(InputId) {
            let mut next = machine.clone();
            let events = next.press(input);
            let reached = (cost + u32::from(input == goal.cost()), len + 1);
            let mut tape = tape.clone();
            tape.push(input);
            if settled(goal.judge(fresh, &next, Some(input), &events, reached.0)) {
                nodes.push((None, tape));
                heap.push(Reverse((reached.0, reached.1, nodes.len() - 1)));
                continue;
            }
            // A pull that must come in under a price is not worth chasing past it.
            if matches!(goal, Goal::Pull { under, .. } if reached.0 >= *under) {
                continue;
            }
            let seen = best.entry(key(&next)).or_insert((u32::MAX, usize::MAX));
            if reached < *seen {
                *seen = reached;
                nodes.push((Some(next), tape));
                heap.push(Reverse((reached.0, reached.1, nodes.len() - 1)));
            }
        }
    }
    None
}
