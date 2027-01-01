//! A level is a machine, the manual that stands beside it, and orders for the
//! player to fill. The manual says what the machine is for, not how it works:
//! what each part is meant to do, and a guarantee it is meant to uphold. The
//! first orders are that guarantee, and it does not hold: each can be broken.
//! The rest are things to make it do: a payout to get from one working, a
//! wheel to leave at a reading or to bring round, or one tape that leaves it
//! there wherever it began. A session is one sitting at it.

use crate::machine::{Dest, Dir, Event, HopperId, InputId, Kind, Machine, WheelId};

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
    /// Where each wheel rests.
    reads: Vec<u8>,
    /// For each hopper, how many more tokens it holds than it did.
    gained: Vec<i64>,
    /// The hopper whose tokens are money, and the kind they are.
    till: Option<(HopperId, Kind)>,
}

impl Tally {
    /// Nothing done yet to `machine`, which is one of `level`'s.
    pub fn new(level: &Level, machine: &Machine) -> Self {
        Tally {
            dropped: vec![0; machine.hoppers.len()],
            pocket: vec![0; machine.kinds.len()],
            took: vec![vec![false; machine.kinds.len()]; machine.hoppers.len()],
            reads: machine.wheels.iter().map(|w| w.pos).collect(),
            gained: vec![0; machine.hoppers.len()],
            till: level.till.map(|till| (till, level.money)),
        }
    }

    fn note(&mut self, events: &[Event]) {
        for event in events {
            match *event {
                Event::Drop { hopper, .. } => {
                    self.dropped[hopper.0] += 1;
                    self.gained[hopper.0] -= 1;
                    if let Some((_, money)) = self.till.filter(|&(till, _)| till == hopper) {
                        self.pocket[money.0] -= 1;
                    }
                }
                Event::Click { wheel, to, .. } => self.reads[wheel.0] = to,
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
                } => {
                    self.took[hopper.0][kind.0] = true;
                    self.gained[hopper.0] += 1;
                }
                Event::Pass { hopper, .. } => self.gained[hopper.0] -= 1,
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

    /// Where this wheel rests.
    pub fn reads(&self, wheel: WheelId) -> u8 {
        self.reads[wheel.0]
    }

    /// How many more tokens this hopper holds than it did when fresh. Less
    /// than nothing when it has given more than it got.
    pub fn gained(&self, hopper: HopperId) -> i64 {
        self.gained[hopper.0]
    }

    /// How many more tokens of this kind have been put in than have come
    /// back. Less than nothing when the machine has given more than it got.
    pub fn out_of_pocket(&self, kind: Kind) -> i64 {
        self.pocket[kind.0]
    }
}

/// What an order asks for. `Price`, `Profit`, `Only`, `Audit` and `Earned`
/// are things the manual says cannot be done. The rest are things to make the
/// machine do: a `Pull` is a payout to be got, a `Hold` a reading to leave a
/// wheel at, and a `Program` one tape that leaves it there from every one of
/// the level's starts. Those reckon in the level's money, and by what the
/// player is out of pocket: what they have put in less what has come back.
/// Money still waiting in a chute is not back yet.
///
/// A `Read`, a `Round` and an `Always` are asked of a wheel that is the
/// machine's own bookkeeping, which no control is meant to set. They reckon
/// no money: what the wheel reads is all that is asked.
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
    /// The manual says `wheel` reads how many tokens `hopper` has gained
    /// since the machine was built. Have it read anything else.
    Audit { wheel: WheelId, hopper: HopperId },
    /// The manual says `till` keeps `each` tokens for every one out of
    /// `sold`, and no more. Have it keep more.
    Earned {
        till: HopperId,
        sold: HopperId,
        each: u32,
    },
    /// Make one working of `input` pay out exactly `runs`, and be nothing
    /// out of pocket when it has.
    Pull { input: InputId, runs: Vec<Run> },
    /// Leave `wheel` resting at `at`, and be nothing out of pocket.
    Hold { wheel: WheelId, at: u8 },
    /// The same, by one tape, from every start the level has: the tape is
    /// worked on each of them, and has to leave every one of them so.
    Program { wheel: WheelId, at: u8 },
    /// Leave `wheel` resting at `at`.
    Read { wheel: WheelId, at: u8 },
    /// Bring `wheel` forward past its last figure and round to its first.
    Round { wheel: WheelId },
    /// Leave `wheel` resting at `at` by one tape, from every start the level
    /// has.
    Always { wheel: WheelId, at: u8 },
}

impl Goal {
    /// Whether this is part of the guarantee: a thing the manual says cannot
    /// be done.
    pub fn is_claim(&self) -> bool {
        matches!(
            self,
            Goal::Price { .. }
                | Goal::Profit
                | Goal::Only { .. }
                | Goal::Audit { .. }
                | Goal::Earned { .. }
        )
    }

    /// Whether this is one tape to be worked from every start the level has.
    pub fn from_every_start(&self) -> bool {
        matches!(self, Goal::Program { .. } | Goal::Always { .. })
    }

    /// For a goal that is a reading to leave a wheel at: whether the machine
    /// this tally is of has been left so.
    fn left(&self, money: Kind, tally: &Tally) -> bool {
        match *self {
            Goal::Hold { wheel, at } | Goal::Program { wheel, at } => {
                tally.reads(wheel) == at && tally.out_of_pocket(money) <= 0
            }
            Goal::Read { wheel, at } | Goal::Always { wheel, at } => tally.reads(wheel) == at,
            _ => false,
        }
    }

    /// Whether `input` did this. There is a tally for each of the level's
    /// starts, of everything done since that machine was fresh, `input`
    /// included. The first is of the machine as built, and `events` are what
    /// `input` caused on that one.
    fn done(&self, money: Kind, input: Option<InputId>, events: &[Event], all: &[Tally]) -> bool {
        let tally = &all[0];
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
            Goal::Audit { wheel, hopper } => {
                i64::from(tally.reads(*wheel)) != tally.gained(*hopper)
            }
            Goal::Earned { till, sold, each } => {
                let due = i64::from(tally.dropped(*sold)) * i64::from(*each);
                tally.gained(*till) > due
            }
            Goal::Round { wheel } => {
                let round = Event::Wrap {
                    wheel: *wheel,
                    dir: Dir::Forward,
                };
                events.contains(&round)
            }
            Goal::Hold { .. } | Goal::Read { .. } => self.left(money, tally),
            Goal::Program { .. } | Goal::Always { .. } => {
                all.iter().all(|tally| self.left(money, tally))
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Order {
    pub text: &'static str,
    pub goal: Goal,
}

/// A state a machine may be found in when the player comes to it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Start {
    /// What tells it from the others: a figure or a word.
    pub name: &'static str,
    pub machine: Machine,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Level {
    pub title: &'static str,
    /// A line for its card on the menu.
    pub blurb: &'static str,
    /// The manual: each part the player needs a word for, and what it is
    /// meant to do. It states intent, and leaves how the machine goes about
    /// it, and where it falls short, to be found out.
    pub parts: &'static [(&'static str, &'static str)],
    pub orders: Vec<Order>,
    /// The kind of token that is money. The rest are worth nothing.
    pub money: Kind,
    /// A hopper whose tokens are money, if there is one: what it releases
    /// comes back to the player.
    pub till: Option<HopperId>,
    pub machine: Machine,
    /// Every state a `Program` has to work from, the machine as built first.
    /// Empty if the level has no such order.
    pub starts: Vec<Start>,
}

impl Level {
    /// How many states a tape is worked from: one, unless there are starts.
    pub fn begins(&self) -> usize {
        self.starts.len().max(1)
    }

    /// The machine as it stands before anything is done to it, from this
    /// start. The first is the machine as built.
    pub fn begin(&self, start: usize) -> &Machine {
        self.starts.get(start).map_or(&self.machine, |s| &s.machine)
    }

    fn fresh(&self) -> Vec<(Machine, Tally)> {
        let fresh = |start| {
            let machine = self.begin(start).clone();
            let tally = Tally::new(self, &machine);
            (machine, tally)
        };
        (0..self.begins()).map(fresh).collect()
    }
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
    /// The tape so far worked from each of the level's starts: the machine
    /// it has left and the tally of what it did there. The first is the
    /// machine as built, which every order but a `Program` is judged on.
    runs: Vec<(Machine, Tally)>,
    /// Which of them the player is looking at.
    watched: usize,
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
        let orders = level.orders.len();
        let mut session = Session {
            runs: level.fresh(),
            level,
            watched: 0,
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

    /// The machine the player is looking at, as the tape has left it.
    pub fn machine(&self) -> &Machine {
        &self.runs[self.watched].0
    }

    /// Every input worked so far, in order. This is the player's program.
    pub fn tape(&self) -> &[InputId] {
        &self.tape
    }

    /// Work `input` on the machine from every start, and say what came of it
    /// on the one the player is looking at.
    pub fn press(&mut self, input: InputId) -> Vec<Event> {
        self.tape.push(input);
        let mut seen = Vec::new();
        let mut built = Vec::new();
        for (start, (machine, tally)) in self.runs.iter_mut().enumerate() {
            let events = machine.press(input);
            tally.note(&events);
            if start == self.watched {
                seen.clone_from(&events);
            }
            if start == 0 {
                built = events;
            }
        }
        self.settle(Some(input), &built);
        seen
    }

    /// Start afresh, looking at the same start as before. What has been
    /// proved stays proved.
    pub fn reset(&mut self) {
        self.runs = self.level.fresh();
        self.tape.clear();
        self.verdicts.fill(Verdict::Open);
        self.settle(None, &[]);
    }

    /// Which of the level's starts the player is looking at.
    pub fn watched(&self) -> usize {
        self.watched
    }

    /// Look at the tape being worked from another start. Nothing is done to
    /// any machine: the tape has been worked on all of them all along.
    pub fn watch(&mut self, start: usize) {
        self.watched = start.min(self.level.begins() - 1);
    }

    /// The machine the player is looking at, as it was before the tape.
    pub fn begun(&self) -> &Machine {
        self.level.begin(self.watched)
    }

    /// Everything the tape so far did to the machine the player is looking
    /// at, from its start.
    pub fn replay(&self) -> Vec<Event> {
        let mut machine = self.begun().clone();
        let press = |&input| machine.press(input);
        self.tape.iter().flat_map(press).collect()
    }

    fn settle(&mut self, input: Option<InputId>, events: &[Event]) {
        let tallies: Vec<Tally> = self.runs.iter().map(|(_, tally)| tally.clone()).collect();
        for (i, order) in self.level.orders.iter().enumerate() {
            if self.verdicts[i] != Verdict::Open {
                continue;
            }
            if !order.goal.done(self.level.money, input, events, &tallies) {
                continue;
            }
            self.verdicts[i] = Verdict::Falsified;
            let shorter = |old: &Vec<InputId>| self.tape.len() < old.len();
            if self.proofs[i].as_ref().is_none_or(shorter) {
                self.proofs[i] = Some(self.tape.clone());
            }
        }
    }

    /// How much money this attempt has put in and not had back, at the
    /// machine the player is looking at. Less than nothing when the machine
    /// has given more than it got.
    pub fn out_of_pocket(&self) -> i64 {
        self.runs[self.watched].1.out_of_pocket(self.level.money)
    }

    /// For an order that is one tape to be worked from every start: which of
    /// them the tape so far leaves as the order wants. Empty for any other.
    pub fn cases(&self, order: usize) -> Vec<bool> {
        let goal = &self.level.orders[order].goal;
        if !goal.from_every_start() {
            return Vec::new();
        }
        let left = |(_, tally): &(Machine, Tally)| goal.left(self.level.money, tally);
        self.runs.iter().map(left).collect()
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

/// A shortest tape that does order number `order`, worked from every start
/// the level has. `None` if nothing of [`SEARCH_DEPTH`] inputs or fewer does.
#[cfg(test)]
pub(crate) fn shortest(level: &Level, order: usize) -> Option<Vec<InputId>> {
    use std::collections::{HashSet, VecDeque};

    let goal = &level.orders[order].goal;
    // Two tapes that leave the wheels, hoppers, chutes and tally alike, from
    // every start, can do the same from there on, and the first one found is
    // no longer than the other. Only that much of a machine is kept for each.
    type Rest = (Vec<u8>, Vec<u32>, Vec<VecDeque<Kind>>);
    let rest = |m: &Machine| -> Rest {
        (
            m.wheels.iter().map(|w| w.pos).collect(),
            m.hoppers.iter().map(|h| h.count).collect(),
            m.chutes.iter().map(|c| c.holds.clone()).collect(),
        )
    };
    let fresh = level.fresh();
    let tallies = |all: &[(Rest, Tally)]| -> Vec<Tally> {
        all.iter().map(|(_, tally)| tally.clone()).collect()
    };
    let start: Vec<(Rest, Tally)> = fresh.iter().map(|(m, t)| (rest(m), t.clone())).collect();
    if goal.done(level.money, None, &[], &tallies(&start)) {
        return Some(Vec::new());
    }
    let mut machine = level.machine.clone();
    let mut seen = HashSet::from([start.clone()]);
    let mut todo = VecDeque::from([(start, Vec::new())]);
    while let Some((all, tape)) = todo.pop_front() {
        for input in (0..machine.inputs.len()).map(InputId) {
            let mut next = Vec::with_capacity(all.len());
            let mut built = Vec::new();
            for (i, ((wheels, hoppers, chutes), tally)) in all.iter().enumerate() {
                for (wheel, &pos) in machine.wheels.iter_mut().zip(wheels) {
                    wheel.pos = pos;
                }
                for (hopper, &count) in machine.hoppers.iter_mut().zip(hoppers) {
                    hopper.count = count;
                }
                for (chute, holds) in machine.chutes.iter_mut().zip(chutes) {
                    chute.holds.clone_from(holds);
                }
                let mut tally = tally.clone();
                let events = machine.press(input);
                tally.note(&events);
                next.push((rest(&machine), tally));
                if i == 0 {
                    built = events;
                }
            }
            let mut tape = tape.clone();
            tape.push(input);
            if goal.done(level.money, Some(input), &built, &tallies(&next)) {
                return Some(tape);
            }
            if tape.len() < SEARCH_DEPTH && seen.insert(next.clone()) {
                todo.push_back((next, tape));
            }
        }
    }
    None
}
