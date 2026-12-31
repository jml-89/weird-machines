//! A level is a machine, the manual that describes it, and one claim from that
//! manual for the player to prove wrong. A session is one attempt at it.

use crate::machine::{Event, HopperId, InputId, Machine};

/// "Emptying this hopper takes `claimed` workings of this input."
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Claim {
    pub text: &'static str,
    pub hopper: HopperId,
    pub cost: InputId,
    pub claimed: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Level {
    pub title: &'static str,
    /// What the machine says it does, a paragraph at a time.
    pub manual: &'static [&'static str],
    pub claim: Claim,
    pub machine: Machine,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// The hopper is not empty yet.
    Open,
    /// Emptied for less than the manual said it would take.
    Falsified { cost: u32 },
    /// Emptied, and the manual was right about the price.
    Upheld { cost: u32 },
}

#[derive(Clone, Debug)]
pub struct Session {
    level: Level,
    machine: Machine,
    tape: Vec<InputId>,
    /// What the claim's input had been worked when the hopper ran out. The
    /// price is settled there: nothing done afterwards changes it.
    settled: Option<u32>,
}

impl Session {
    pub fn new(level: Level) -> Self {
        let machine = level.machine.clone();
        let mut session = Session {
            level,
            machine,
            tape: Vec::new(),
            settled: None,
        };
        session.settle();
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
        self.settle();
        events
    }

    pub fn reset(&mut self) {
        self.machine = self.level.machine.clone();
        self.tape.clear();
        self.settled = None;
        self.settle();
    }

    /// Fix the price the first time the claim's hopper is found empty.
    fn settle(&mut self) {
        let claim = &self.level.claim;
        if self.settled.is_none() && self.machine.hopper(claim.hopper).count == 0 {
            self.settled = Some(self.presses(claim.cost));
        }
    }

    pub fn presses(&self, input: InputId) -> u32 {
        self.tape.iter().filter(|&&i| i == input).count() as u32
    }

    pub fn verdict(&self) -> Verdict {
        match self.settled {
            None => Verdict::Open,
            Some(cost) if cost < self.level.claim.claimed => Verdict::Falsified { cost },
            Some(cost) => Verdict::Upheld { cost },
        }
    }
}

/// The fewest workings of the claim's cost input that empty its hopper, and a
/// shortest tape that does it for that many. `None` if nothing empties it.
#[cfg(test)]
pub(crate) fn cheapest(level: &Level) -> Option<(u32, Vec<InputId>)> {
    use std::cmp::Reverse;
    use std::collections::{BinaryHeap, HashMap};

    let key = |m: &Machine| -> (Vec<u8>, Vec<u32>) {
        (
            m.wheels.iter().map(|w| w.pos).collect(),
            m.hoppers.iter().map(|h| h.count).collect(),
        )
    };
    let claim = &level.claim;
    let mut nodes = vec![(level.machine.clone(), Vec::new())];
    let mut best = HashMap::from([(key(&level.machine), (0u32, 0usize))]);
    let mut heap = BinaryHeap::from([Reverse((0u32, 0usize, 0usize))]);

    while let Some(Reverse((cost, len, node))) = heap.pop() {
        let (machine, tape) = nodes[node].clone();
        if machine.hopper(claim.hopper).count == 0 {
            return Some((cost, tape));
        }
        if best[&key(&machine)] < (cost, len) {
            continue;
        }
        for input in (0..machine.inputs.len()).map(InputId) {
            let mut next = machine.clone();
            next.press(input);
            let reached = (cost + u32::from(input == claim.cost), len + 1);
            let seen = best.entry(key(&next)).or_insert((u32::MAX, usize::MAX));
            if reached < *seen {
                *seen = reached;
                let mut tape = tape.clone();
                tape.push(input);
                nodes.push((next, tape));
                heap.push(Reverse((reached.0, reached.1, nodes.len() - 1)));
            }
        }
    }
    None
}
