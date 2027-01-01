//! A level is a machine, the manual that stands beside it, and orders for the
//! player to fill. The manual says what the machine is for, not how it works:
//! what each part is meant to do, and a guarantee it is meant to uphold. The
//! first orders are that guarantee, and it does not hold: each can be broken.
//! The rest name what one working of the machine is to be made to pay. A
//! session is one sitting at it.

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

/// What has been done to a machine since it was fresh, as far as any goal
/// cares.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Tally {
    /// How many tokens each hopper has released.
    dropped: Vec<u32>,
    /// For each kind of token, how many more have gone in at a slot than a
    /// chute has let back out.
    pocket: Vec<i64>,
    /// For each hopper, each kind of token a chute has let fall into it.
    /// Whether, not how many: a hopper cannot say afterwards.
    took: Vec<Vec<bool>>,
}

impl Tally {
    pub fn new(machine: &Machine) -> Self {
        Tally {
            dropped: vec![0; machine.hoppers.len()],
            pocket: vec![0; machine.kinds.len()],
            took: vec![vec![false; machine.kinds.len()]; machine.hoppers.len()],
        }
    }

    fn note(&mut self, events: &[Event]) {
        for event in events {
            match *event {
                Event::Drop { hopper, .. } => self.dropped[hopper.0] += 1,
                Event::Insert { kind, .. } => self.pocket[kind.0] += 1,
                Event::Fall {
                    kind,
                    to: Dest::Out,
                    ..
                } => self.pocket[kind.0] -= 1,
                Event::Fall {
                    kind,
                    to: Dest::Hopper(hopper),
                    ..
                } => self.took[hopper.0][kind.0] = true,
                _ => {}
            }
        }
    }

    /// How many tokens this hopper has released.
    pub fn dropped(&self, hopper: HopperId) -> u32 {
        self.dropped[hopper.0]
    }

    /// Whether a chute has let a token of this kind fall into this hopper.
    pub fn took(&self, hopper: HopperId, kind: Kind) -> bool {
        self.took[hopper.0][kind.0]
    }

    /// How many more tokens of this kind have been put in than have come
    /// back. Less than nothing when the machine has given more than it got.
    pub fn out_of_pocket(&self, kind: Kind) -> i64 {
        self.pocket[kind.0]
    }
}

/// What an order asks for. `Price`, `Profit` and `Only` are things the manual
/// says cannot be done; a `Pull` is a payout to be got. Every goal reckons in the
/// level's money, and by what the player is out of pocket: what they have put
/// in less what has come back. Money still waiting in a chute is not back yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Goal {
    /// The manual says each token out of `hopper` costs `each`. Have more out
    /// than you are out of pocket for.
    Price { hopper: HopperId, each: u32 },
    /// The manual says nobody leaves with more money than they came with.
    /// Do.
    Profit,
    /// The manual says nothing but money reaches `hopper`. Have a token of
    /// another kind fall into it.
    Only { hopper: HopperId },
    /// Make one working of `input` pay out exactly `runs`, and be nothing
    /// out of pocket when it has.
    Pull { input: InputId, runs: Vec<Run> },
}

impl Goal {
    /// Whether `input` did this. `events` are what `input` caused and `tally`
    /// is everything done since the machine was fresh, `input` included.
    fn done(&self, money: Kind, input: Option<InputId>, events: &[Event], tally: &Tally) -> bool {
        let pocket = tally.out_of_pocket(money);
        match self {
            Goal::Price { hopper, each } => {
                let out = i64::from(tally.dropped(*hopper));
                out > 0 && out * i64::from(*each) > pocket
            }
            Goal::Profit => pocket < 0,
            Goal::Only { hopper } => {
                let kinds = 0..tally.pocket.len();
                kinds
                    .map(Kind)
                    .any(|k| k != money && tally.took(*hopper, k))
            }
            Goal::Pull {
                input: pulled,
                runs: wanted,
            } => input == Some(*pulled) && pocket <= 0 && runs(events) == *wanted,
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
    /// The manual: each part the player needs a word for, and what it is
    /// meant to do. It states intent, and leaves how the machine goes about
    /// it, and where it falls short, to be found out.
    pub parts: &'static [(&'static str, &'static str)],
    pub orders: Vec<Order>,
    /// The kind of token that is money. The rest are worth nothing.
    pub money: Kind,
    pub machine: Machine,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Not done yet.
    Open,
    /// Done, against what the manual says.
    Falsified,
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
            if !order
                .goal
                .done(self.level.money, input, events, &self.tally)
            {
                continue;
            }
            self.verdicts[i] = Verdict::Falsified;
            let shorter = |old: &Vec<InputId>| self.tape.len() < old.len();
            if self.proofs[i].as_ref().is_none_or(shorter) {
                self.proofs[i] = Some(self.tape.clone());
            }
        }
    }

    /// How much money this attempt has put in and not had back. Less than
    /// nothing when the machine has given more than it got.
    pub fn out_of_pocket(&self) -> i64 {
        self.tally.out_of_pocket(self.level.money)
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

/// How long a tape [`shortest`] will try before giving an order up.
#[cfg(test)]
pub(crate) const SEARCH_DEPTH: usize = 16;

/// A shortest tape that does order number `order` from a fresh machine.
/// `None` if nothing of [`SEARCH_DEPTH`] inputs or fewer does.
#[cfg(test)]
pub(crate) fn shortest(level: &Level, order: usize) -> Option<Vec<InputId>> {
    use std::collections::{HashSet, VecDeque};

    let goal = &level.orders[order].goal;
    let start = Tally::new(&level.machine);
    if goal.done(level.money, None, &[], &start) {
        return Some(Vec::new());
    }
    // Two tapes that leave the wheels, hoppers, chutes and tally alike can
    // do the same from there on, and the first one found is no longer than
    // the other. Only that much of a machine is kept for each.
    type Rest = (Vec<u8>, Vec<u32>, Vec<VecDeque<Kind>>);
    let rest = |m: &Machine| -> Rest {
        (
            m.wheels.iter().map(|w| w.pos).collect(),
            m.hoppers.iter().map(|h| h.count).collect(),
            m.chutes.iter().map(|c| c.holds.clone()).collect(),
        )
    };
    let mut machine = level.machine.clone();
    let mut seen = HashSet::from([(rest(&machine), start.clone())]);
    let mut todo = VecDeque::from([(rest(&machine), start, Vec::new())]);
    while let Some(((wheels, hoppers, chutes), tally, tape)) = todo.pop_front() {
        for input in (0..machine.inputs.len()).map(InputId) {
            for (wheel, &pos) in machine.wheels.iter_mut().zip(&wheels) {
                wheel.pos = pos;
            }
            for (hopper, &count) in machine.hoppers.iter_mut().zip(&hoppers) {
                hopper.count = count;
            }
            for (chute, holds) in machine.chutes.iter_mut().zip(&chutes) {
                chute.holds.clone_from(holds);
            }
            let mut tally = tally.clone();
            let events = machine.press(input);
            tally.note(&events);
            let mut tape = tape.clone();
            tape.push(input);
            if goal.done(level.money, Some(input), &events, &tally) {
                return Some(tape);
            }
            if tape.len() < SEARCH_DEPTH && seen.insert((rest(&machine), tally.clone())) {
                todo.push_back((rest(&machine), tally, tape));
            }
        }
    }
    None
}
