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
}

impl Session {
    pub fn new(level: Level) -> Self {
        let machine = level.machine.clone();
        Session {
            level,
            machine,
            tape: Vec::new(),
        }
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
        self.machine.press(input)
    }

    pub fn reset(&mut self) {
        self.machine = self.level.machine.clone();
        self.tape.clear();
    }

    pub fn presses(&self, input: InputId) -> u32 {
        self.tape.iter().filter(|&&i| i == input).count() as u32
    }

    pub fn verdict(&self) -> Verdict {
        let claim = &self.level.claim;
        if self.machine.hopper(claim.hopper).count > 0 {
            return Verdict::Open;
        }
        let cost = self.presses(claim.cost);
        if cost < claim.claimed {
            Verdict::Falsified { cost }
        } else {
            Verdict::Upheld { cost }
        }
    }
}
