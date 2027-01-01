//! A program is a device, the spec sheet that describes it, and challenges:
//! things the spec says cannot be done, for the operator to do. A session is
//! one sitting at the device.

use crate::device::{ButtonId, Dest, Device, Event, StoreId, Tag};

/// One thing that came out of the device.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    /// A word released from this store.
    Store(StoreId),
    /// A word of this tag, let back out of a queue.
    Word(Tag),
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
            Event::Dispensed { store, .. } => Item::Store(store),
            Event::Pop {
                tag, to: Dest::Out, ..
            } => Item::Word(tag),
            _ => continue,
        };
        match runs.last_mut() {
            Some(run) if run.item == item => run.count += 1,
            _ => runs.push(Run { item, count: 1 }),
        }
    }
    runs
}

/// What has been done to a device since it was fresh, as far as any goal
/// cares.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Tally {
    /// How many words each store has released.
    released: Vec<u32>,
    /// For each tag, how many more words of it have been fed into a queue at a
    /// button than a queue has let back out.
    held: Vec<i64>,
}

impl Tally {
    pub fn new(device: &Device) -> Self {
        Tally {
            released: vec![0; device.stores.len()],
            held: vec![0; device.tags.len()],
        }
    }

    fn note(&mut self, events: &[Event]) {
        for event in events {
            match *event {
                Event::Dispensed { store, .. } => self.released[store.0] += 1,
                Event::Push { tag, .. } => self.held[tag.0] += 1,
                Event::Pop {
                    tag, to: Dest::Out, ..
                } => self.held[tag.0] -= 1,
                _ => {}
            }
        }
    }

    /// How many words this store has released.
    pub fn released(&self, store: StoreId) -> u32 {
        self.released[store.0]
    }

    /// How many more words of this tag have been fed in than have come back.
    /// Less than nothing when the device has returned more than it was given.
    pub fn held(&self, tag: Tag) -> i64 {
        self.held[tag.0]
    }
}

/// Something the spec sheet says cannot be done. Every goal reckons in the
/// program's `conserved` tag, and by how many of those words are held: what
/// has been fed in less what has come back. Words still waiting in a queue are
/// not back yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Goal {
    /// The spec says each word out of `store` costs `each` conserved words.
    /// Get more out than you are holding in for.
    Cost { store: StoreId, each: u32 },
    /// The spec says the conserved words are conserved: you never get back
    /// more than you fed in. Get back more.
    Gain,
    /// Make one press of `button` emit exactly `runs`, holding no conserved
    /// words when it has.
    Burst { button: ButtonId, runs: Vec<Run> },
}

impl Goal {
    /// Whether `button` did this. `events` are what `button` caused and
    /// `tally` is everything done since the device was fresh, `button`
    /// included.
    fn done(
        &self,
        conserved: Tag,
        button: Option<ButtonId>,
        events: &[Event],
        tally: &Tally,
    ) -> bool {
        let held = tally.held(conserved);
        match self {
            Goal::Cost { store, each } => {
                let out = i64::from(tally.released(*store));
                out > 0 && out * i64::from(*each) > held
            }
            Goal::Gain => held < 0,
            Goal::Burst {
                button: pressed,
                runs: wanted,
            } => button == Some(*pressed) && held <= 0 && runs(events) == *wanted,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Challenge {
    pub text: &'static str,
    pub goal: Goal,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program {
    pub title: &'static str,
    /// What the device says it does, a paragraph at a time.
    pub spec: &'static [&'static str],
    pub challenges: Vec<Challenge>,
    /// The tag the spec promises to conserve. The rest are worth nothing.
    pub conserved: Tag,
    pub device: Device,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Not done yet.
    Open,
    /// Done: the spec is broken.
    Broken,
}

#[derive(Clone, Debug)]
pub struct Session {
    program: Program,
    device: Device,
    tape: Vec<ButtonId>,
    tally: Tally,
    /// One for each challenge, for this attempt. Once settled a verdict stands
    /// until the reset: nothing done afterwards changes it.
    verdicts: Vec<Verdict>,
    /// The shortest tape yet that did each challenge. These outlast a reset:
    /// they are what the operator has learnt the device can be told to do.
    proofs: Vec<Option<Vec<ButtonId>>>,
}

impl Session {
    pub fn new(program: Program) -> Self {
        let device = program.device.clone();
        let challenges = program.challenges.len();
        let mut session = Session {
            tally: Tally::new(&device),
            program,
            device,
            tape: Vec::new(),
            verdicts: vec![Verdict::Open; challenges],
            proofs: vec![None; challenges],
        };
        session.settle(None, &[]);
        session
    }

    pub fn program(&self) -> &Program {
        &self.program
    }

    pub fn device(&self) -> &Device {
        &self.device
    }

    /// Every button pressed so far, in order. This is the operator's program.
    pub fn tape(&self) -> &[ButtonId] {
        &self.tape
    }

    pub fn press(&mut self, button: ButtonId) -> Vec<Event> {
        self.tape.push(button);
        let events = self.device.press(button);
        self.tally.note(&events);
        self.settle(Some(button), &events);
        events
    }

    /// Start the device afresh. What has been proved stays proved.
    pub fn reset(&mut self) {
        self.device = self.program.device.clone();
        self.tape.clear();
        self.tally = Tally::new(&self.device);
        self.verdicts.fill(Verdict::Open);
        self.settle(None, &[]);
    }

    fn settle(&mut self, button: Option<ButtonId>, events: &[Event]) {
        for (i, challenge) in self.program.challenges.iter().enumerate() {
            if self.verdicts[i] != Verdict::Open {
                continue;
            }
            if !challenge
                .goal
                .done(self.program.conserved, button, events, &self.tally)
            {
                continue;
            }
            self.verdicts[i] = Verdict::Broken;
            let shorter = |old: &Vec<ButtonId>| self.tape.len() < old.len();
            if self.proofs[i].as_ref().is_none_or(shorter) {
                self.proofs[i] = Some(self.tape.clone());
            }
        }
    }

    /// How many conserved words this attempt has fed in and not had back.
    /// Less than nothing when the device has returned more than it was given.
    pub fn held(&self) -> i64 {
        self.tally.held(self.program.conserved)
    }

    /// How challenge number `challenge` stands in this attempt.
    pub fn verdict(&self, challenge: usize) -> Verdict {
        self.verdicts[challenge]
    }

    pub fn verdicts(&self) -> &[Verdict] {
        &self.verdicts
    }

    /// The shortest tape that has done challenge number `challenge`, in this
    /// sitting.
    pub fn proof(&self, challenge: usize) -> Option<&[ButtonId]> {
        self.proofs[challenge].as_deref()
    }
}

/// How long a tape [`shortest`] will try before giving a challenge up.
#[cfg(test)]
pub(crate) const SEARCH_DEPTH: usize = 16;

/// A shortest tape that does challenge number `challenge` from a fresh device.
/// `None` if nothing of [`SEARCH_DEPTH`] presses or fewer does.
#[cfg(test)]
pub(crate) fn shortest(program: &Program, challenge: usize) -> Option<Vec<ButtonId>> {
    use std::collections::{HashSet, VecDeque};

    let goal = &program.challenges[challenge].goal;
    let start = Tally::new(&program.device);
    if goal.done(program.conserved, None, &[], &start) {
        return Some(Vec::new());
    }
    // Two tapes that leave the registers, stores, queues and tally alike can
    // do the same from there on, and the first one found is no longer than the
    // other. Only that much of a device is kept for each.
    type Rest = (Vec<u8>, Vec<u32>, Vec<VecDeque<Tag>>);
    let rest = |d: &Device| -> Rest {
        (
            d.regs.iter().map(|r| r.value).collect(),
            d.stores.iter().map(|s| s.count).collect(),
            d.queues.iter().map(|q| q.words.clone()).collect(),
        )
    };
    let mut device = program.device.clone();
    let mut seen = HashSet::from([(rest(&device), start.clone())]);
    let mut todo = VecDeque::from([(rest(&device), start, Vec::new())]);
    while let Some(((regs, stores, queues), tally, tape)) = todo.pop_front() {
        for button in (0..device.buttons.len()).map(ButtonId) {
            for (reg, &value) in device.regs.iter_mut().zip(&regs) {
                reg.value = value;
            }
            for (store, &count) in device.stores.iter_mut().zip(&stores) {
                store.count = count;
            }
            for (queue, words) in device.queues.iter_mut().zip(&queues) {
                queue.words.clone_from(words);
            }
            let mut tally = tally.clone();
            let events = device.press(button);
            tally.note(&events);
            let mut tape = tape.clone();
            tape.push(button);
            if goal.done(program.conserved, Some(button), &events, &tally) {
                return Some(tape);
            }
            if tape.len() < SEARCH_DEPTH && seen.insert((rest(&device), tally.clone())) {
                todo.push_back((rest(&device), tally, tape));
            }
        }
    }
    None
}
