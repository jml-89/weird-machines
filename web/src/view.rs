//! A machine as the player sees it. The kernel has already decided what
//! happened; this plays its events back at a pace the eye and ear can follow,
//! and draws whatever has been played so far.
//!
//! The machine is drawn cut away, so that what it is made of can be read off
//! it: a chute as a tube, a wheel as a dial, and every linkage as a rod from
//! what works it to what it moves. A linkage that moves several things is a
//! run of rods through them, in the order it moves them. A rod lights when
//! its linkage works. Wheels that carry one to the next are the drums of one
//! counter, the highest place on the left.
//!
//! The coin's way is down the left: the slot, the tube under it, and a shaft
//! from the tube's foot straight down to the tray. A hopper the tube feeds
//! is a box to one side of the shaft, with a lift from it back up to the
//! tube's mouth. The controls stand beside the tube with a rod each to its
//! foot. The globe's pipe is down the right, and the bookkeeping is between.
//!
//! No machine is named here. Parts are found and laid out from the machine's
//! own table; the only thing taken on trust is an input's name, which picks
//! how its control is drawn, unless the table shows it to be a slot. But the
//! cabinet has room for one slot, one chute with one hopper beside its
//! shaft, one dial or one counter, and one feeler in the globe's pipe for
//! whatever answers its giving nothing, which is as much as any machine
//! there is needs. The tests fail a machine that needs more.
//!
//! A level whose tape is worked from several starts is shown from one of
//! them at a time. Which one is the session's to say; this draws the machine
//! it is handed, and the sheet has a box to pick each start by.

use std::collections::VecDeque;
use std::f32::consts::TAU;

use wm_kernel::{
    Dest, Dir, Effect, Event, Goal, HopperId, InputId, Level, Machine, Notch, Session, Trigger,
    Verdict,
};

use crate::audio::{Audio, Sound};
use crate::font::Font;
use crate::gfx::{alpha, rgb, Gfx, Rgba, Xf};
use crate::paper::{clip, Mark, Paper, Sheet, Skin, Tasks, TURN_KEY};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Input(InputId),
    Reset,
    /// Turn the sheet over.
    Turn,
    /// Look at the tape worked from this start.
    Watch(usize),
    /// Look at it worked from the start after the one looked at now.
    WatchNext,
}

/// The key that moves on to the next start. No control may take it.
pub const WATCH_KEY: char = 'F';

/// The faces: a part's name, and a box's; a figure on a drum or in a box, a
/// figure on a dial, and the two lines under the tray.
const LABEL: Font = Font::bold(15.0);
const BOX_LABEL: Font = Font::bold(13.0);
const FIGURE: Font = Font::bold(20.0);
const DIGIT: Font = Font::bold(14.5);
const NOTE: Font = Font::text(15.0);
const TAPE: Font = Font::bold(19.0);
const TAPE_LABEL: &str = "Tape";

const BACKDROP: Rgba = rgb(0x1f1c15);
const SHELF: Rgba = rgb(0x3b2c1c);
const RED: Rgba = rgb(0xb23a2e);
const RED_DARK: Rgba = rgb(0x862a21);
const BRASS: Rgba = rgb(0xc9a24a);
const BRASS_DARK: Rgba = rgb(0x8f6f2c);
const CREAM: Rgba = rgb(0xece2c6);
const WHEEL: Rgba = rgb(0xd9cfb2);
const INK: Rgba = rgb(0x2a2620);
const INK_SOFT: Rgba = rgb(0x6b6353);
const HINT: Rgba = rgb(0xa89f8b);
const STEEL: Rgba = rgb(0x47474a);
const STEEL_DARK: Rgba = rgb(0x242426);
const GLASS: Rgba = rgb(0x2b3536);
const GLASS_RIM: Rgba = rgb(0x4b585a);
const ALARM: Rgba = rgb(0xd8452f);
const WHITE: Rgba = [1.0, 1.0, 1.0, 1.0];
const JAW: Rgba = rgb(0xf4efe2);
/// The inside of the cabinet, and a rod at rest and at work.
const WORKS: Rgba = rgb(0x191713);
const ROD: Rgba = rgb(0x66522a);
const ROD_LIT: Rgba = rgb(0xffdc7a);
const BALLS: [Rgba; 6] = [
    rgb(0xe0483e),
    rgb(0xf2b632),
    rgb(0x3fa7d6),
    rgb(0x59b96a),
    rgb(0xf07fb0),
    rgb(0xf28c28),
];

// Where things are on the stage. The machine has the left of it.
const GLOBE: (f32, f32, f32) = (470.0, 104.0, 86.0);
const CABINET: (f32, f32, f32, f32) = (30.0, 214.0, 540.0, 400.0);
/// The opening in the cabinet's front that the works are seen through.
const WINDOW: (f32, f32, f32, f32) = (44.0, 228.0, 512.0, 372.0);
/// Where the globe's gate is, and the door its tokens come out of. A pipe
/// runs from one to the other.
const GATE: (f32, f32) = (GLOBE.0, 238.0);
const DOOR: (f32, f32) = (GLOBE.0, 568.0);
const PIPE_HALF: f32 = 15.0;
/// Where the rod that opens the gate takes hold of it.
const GATE_PIN: (f32, f32) = (GATE.0 - PIPE_HALF - 9.0, GATE.1);

/// The slot. It stands over the tube's mouth.
const SLOT: (f32, f32) = (110.0, 262.0);
const SLOT_HALF: f32 = 26.0;
/// The chute's tube ends here, however much it holds, and its tokens rest
/// `TUBE_PITCH` apart. Its mouth can be no higher than `MOUTH_Y`.
const FOOT: (f32, f32) = (SLOT.0, 362.0);
#[cfg(test)]
const MOUTH_Y: f32 = SLOT.1 + SLOT_HALF + 18.0;
const TUBE_PITCH: f32 = 22.0;
const CHIP_R: f32 = 9.5;
/// Where the rods that let the tube's first token go take hold of it.
const FOOT_PIN: (f32, f32) = (FOOT.0 + 16.0, FOOT.1 - TUBE_PITCH / 2.0);
/// Where the shaft under the tube forks: straight on to the tray, or aside
/// into the box.
const FORK: (f32, f32) = (FOOT.0, 440.0);
const SHAFT_HALF: f32 = 12.0;
/// The box beside the shaft, for a hopper the chute feeds.
const TILL_BOX: (f32, f32, f32, f32) = (134.0, 500.0, 58.0, 42.0);
/// The pipe a box passes its tokens back up to the tube's mouth by.
const LIFT_X: f32 = 58.0;
/// The feeler that tells when the globe was asked for a token and had none.
/// It is level with the box, and the rod from it runs straight across.
const EMPTY_PIN: (f32, f32) = (GATE.0 - PIPE_HALF - 14.0, TILL_BOX.1 + TILL_BOX.3 / 2.0);
/// Where the bookkeeping is mounted: one wheel as a dial, or several that
/// carry as the drums of a counter.
const DIAL: (f32, f32) = (355.0, 455.0);
const DIAL_R: f32 = 28.0;
/// How far outside the rim a pawl's pivot sits.
const PAWL_REACH: f32 = 11.0;
/// How far apart a counter's drums are, and half the height of its case.
const DRUM_PITCH: f32 = 36.0;
const CASE_HALF: f32 = 25.0;
/// How far a drum's figures are apart on it.
const FIGURE_PITCH: f32 = 22.0;
/// How far outside its case a counter's pins are: the one it is sent on by,
/// the one a run of rods goes on from, and those its carries turn on.
const LUG: f32 = 8.0;
const KNOB: (f32, f32) = (260.0, 300.0);
const KNOB_R: f32 = 28.0;
const LEVER: (f32, f32) = (260.0, 410.0);

const TRAY: (f32, f32, f32, f32) = (70.0, 620.0, 440.0, 50.0);
const TRAY_R: f32 = 15.0;
/// How many tokens one row of the tray has places for. It has two rows, and
/// is cleared a row at a time: a machine can hand back more than it ever held.
const TRAY_ROW: u32 = 20;
const TRAY_ROOM: u32 = 2 * TRAY_ROW;
/// The two lines under the tray: how to begin again, and the tape.
const LEDGER: (f32, f32) = (30.0, 677.0);
const LEDGER_W: f32 = 540.0;

const FALL_SECS: f32 = 0.45;
const KEEP_SECS: f32 = 0.3;
const LIFT_SECS: f32 = 0.34;
/// How long a rod stays lit after its linkage has worked.
const GLOW_SECS: f32 = 0.55;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Slot,
    Knob,
    Lever,
}

/// One of the machine's inputs, as something to press.
struct Control {
    input: InputId,
    name: &'static str,
    kind: Kind,
    x: f32,
    y: f32,
    /// A knob's angle, eased towards `goal`. A lever's pull, and a coin's way
    /// into its slot, both fading from 1 to 0.
    at: f32,
    goal: f32,
    /// Fades from 1 to 0 after a pawl refuses this control.
    shake: f32,
    /// A slot's coin coming straight back out of it: fades from 1 to 0.
    back: f32,
}

impl Control {
    fn hit(&self, x: f32, y: f32) -> bool {
        let inside = |hw: f32, hh: f32| (x - self.x).abs() <= hw && (y - self.y).abs() <= hh;
        match self.kind {
            Kind::Slot => inside(SLOT_HALF + 4.0, SLOT_HALF + 8.0),
            Kind::Knob => (x - self.x).hypot(y - self.y) <= KNOB_R + 12.0,
            Kind::Lever => inside(22.0, 46.0),
        }
    }
}

struct Dial {
    name: &'static str,
    size: u8,
    /// The wheel's position counted in clicks without wrapping, so the drawn
    /// wheel turns the way the mechanism did.
    goal: f32,
    at: f32,
    /// Fades from 1 to 0 after the wheel wraps.
    glow: f32,
}

struct Pawl {
    notch: Notch,
    /// Fades from 1 to 0 after it stops a linkage.
    flash: f32,
}

/// A linkage, or several that run the same way, as it is drawn: a rod from
/// what works it to what it moves.
struct Rod {
    from: (f32, f32),
    to: (f32, f32),
    /// The places in the machine's table of the linkages it stands for.
    linkages: Vec<usize>,
    /// Fades from 1 to 0 after one of them works.
    glow: f32,
}

/// Something that came out of the machine, as it is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Tok {
    /// A token out of a hopper, and how many that hopper held once it had
    /// gone.
    Ball(HopperId, u32),
    /// A coin that has been through the chute, or out of the till.
    Coin,
}

/// One token waiting in a tube.
#[derive(Clone, Copy)]
struct Held {
    /// How far above its resting place it still is.
    above: f32,
    /// Fades from 1 to 0 while it is still on its way up the lift.
    hidden: f32,
}

/// A chute as it is drawn: a tube, with what has been shown going into it.
struct Tube {
    name: &'static str,
    room: usize,
    /// What waits, the first in first.
    holds: VecDeque<Held>,
}

impl Tube {
    fn top(&self) -> f32 {
        FOOT.1 - self.room as f32 * TUBE_PITCH
    }

    /// Where the first token in rests, and where one leaves from.
    fn foot(&self) -> (f32, f32) {
        (FOOT.0, FOOT.1 - TUBE_PITCH / 2.0)
    }

    /// A token comes in at the top and falls to the top of the pile.
    fn take(&mut self, hidden: f32) {
        let above = self.room.saturating_sub(self.holds.len() + 1) as f32 * TUBE_PITCH;
        self.holds.push_back(Held { above, hidden });
    }
}

pub struct View {
    dials: Vec<Dial>,
    pawls: Vec<Pawl>,
    rods: Vec<Rod>,
    controls: Vec<Control>,
    /// The control whose press is being played back.
    current: Option<usize>,
    /// What each hopper held to begin with, and its name.
    holds: Vec<u32>,
    hoppers: Vec<&'static str>,
    /// Whether a chute feeds each hopper. One that is fed is a till: it has a
    /// box under the tube, and what it gives is drawn as a coin.
    fed: Vec<bool>,
    /// Whether any hopper passes tokens back up into the chute.
    lifts: bool,
    /// Whether anything feels a hopper no chute feeds give nothing.
    feels_empty: bool,
    /// The machine's chute, if it has one.
    tube: Option<Tube>,
    paper: Paper,

    queue: VecDeque<Event>,
    /// Seconds until the next queued event is played.
    wait: f32,
    /// What each hopper still holds, as far as has been played back.
    in_globe: Vec<u32>,
    /// What has landed, oldest first.
    in_tray: Vec<Tok>,
    /// Each token on its way to the tray: its progress from 0 to 1, what it
    /// is and where it set out from.
    falling: VecDeque<(f32, Tok, (f32, f32))>,
    /// Each token on its way from the chute's foot into a hopper's box: its
    /// progress from 0 to 1.
    keeping: Vec<f32>,
    /// Each token on its way from the box up the lift: its progress from 0
    /// to 1.
    lifting: Vec<f32>,
    /// Each order's verdict, as far as has been played back.
    verdicts: Vec<Verdict>,
    /// For each order that is to be done from every start, which starts the
    /// tape does it from, as far as has been played back.
    cases: Vec<Vec<bool>>,
    /// How many starts the level has.
    starts: usize,
    /// Whether the control being played back has moved anything yet.
    worked: bool,
    /// Counts clicks, so that a fast cascade need not sound every one.
    ticks: u32,
    pace: f32,
    clock: f32,
}

impl View {
    /// The level's machine as built.
    pub fn new(level: &Level) -> View {
        View::of(level, &level.machine)
    }

    /// One of the level's machines, as it stands before anything is done to
    /// it.
    pub fn of(level: &Level, machine: &Machine) -> View {
        let dials: Vec<Dial> = machine
            .wheels
            .iter()
            .map(|w| Dial {
                name: w.name,
                size: w.size,
                goal: w.pos as f32,
                at: w.pos as f32,
                glow: 0.0,
            })
            .collect();

        let mut pawls: Vec<Pawl> = Vec::new();
        for &notch in machine.linkages.iter().flat_map(|k| &k.pawls) {
            if pawls.iter().all(|p| p.notch != notch) {
                pawls.push(Pawl { notch, flash: 0.0 });
            }
        }

        // An input that puts a token in a chute is a slot, whatever it is
        // called.
        let takes = |input: usize| {
            let worked = Trigger::Input(InputId(input));
            let mine = machine.linkages.iter().filter(|k| k.trigger == worked);
            let mut effects = mine.flat_map(|k| &k.effects);
            effects.any(|e| matches!(e, Effect::Insert { .. }))
        };
        let kind = |i: usize, name: &str| match name {
            _ if takes(i) => Kind::Slot,
            "COIN" => Kind::Slot,
            "KNOB" => Kind::Knob,
            _ => Kind::Lever,
        };
        let controls: Vec<Control> = machine
            .inputs
            .iter()
            .enumerate()
            .map(|(i, &name)| {
                let kind = kind(i, name);
                let (x, y) = match kind {
                    Kind::Slot => SLOT,
                    Kind::Knob => KNOB,
                    Kind::Lever => LEVER,
                };
                Control {
                    input: InputId(i),
                    name,
                    kind,
                    x,
                    y,
                    at: 0.0,
                    goal: 0.0,
                    shake: 0.0,
                    back: 0.0,
                }
            })
            .collect();

        let effects = || machine.linkages.iter().flat_map(|k| &k.effects);
        let feeds = |h: usize| {
            let into = Dest::Hopper(HopperId(h));
            effects().any(|e| matches!(*e, Effect::Fall { to, .. } if to == into))
        };
        let fed: Vec<bool> = (0..machine.hoppers.len()).map(feeds).collect();
        // A wheel that is sent on by another's coming round is the next
        // drum of its counter.
        let carried = |trigger: Trigger| match trigger {
            Trigger::Wrap { wheel, .. } => Some(wheel.0),
            _ => None,
        };
        let drums = dials.len();
        let drum = |wheel: usize| drum_pin(drums, wheel);
        // A run of rods from whatever works each linkage through each thing
        // it moves, in order. A slot stands over the tube's mouth and needs
        // none. Nothing any machine has yet is worked by what leaves the
        // tube or lands in the tray, or by the tube running dry: there is
        // nowhere here to draw a rod from for those.
        let from = |trigger: Trigger| match trigger {
            Trigger::Input(i) => Some((controls[i.0].x, controls[i.0].y)),
            Trigger::Lands {
                at: Dest::Hopper(_),
            } => Some(trip()),
            Trigger::Empty { hopper } if fed[hopper.0] => Some(trip()),
            Trigger::Empty { .. } => Some(EMPTY_PIN),
            Trigger::Wrap { wheel, .. } => Some(drum(wheel.0)),
            _ => None,
        };
        // Where the rod to what this moves ends, and where the next of its
        // run goes on from.
        let ends = |trigger: Trigger, effect: Effect| match effect {
            Effect::Nudge { wheel, .. } if carried(trigger).is_some() => {
                Some((drum(wheel.0), drum(wheel.0)))
            }
            Effect::Nudge { .. } => Some(count_pins(drums)),
            Effect::Release { hopper } if fed[hopper.0] => Some((trip(), trip())),
            Effect::Release { .. } => Some((GATE_PIN, GATE_PIN)),
            Effect::Pass { .. } => Some((pusher(), pusher())),
            Effect::Fall { .. } => Some((FOOT_PIN, FOOT_PIN)),
            Effect::Insert { .. } => None,
        };
        let feels_empty = machine
            .linkages
            .iter()
            .any(|k| matches!(k.trigger, Trigger::Empty { hopper } if !fed[hopper.0]));
        let mut rods: Vec<Rod> = Vec::new();
        for (i, linkage) in machine.linkages.iter().enumerate() {
            let Some(mut from) = from(linkage.trigger) else {
                continue;
            };
            for &effect in &linkage.effects {
                let Some((to, on)) = ends(linkage.trigger, effect) else {
                    continue;
                };
                let leg = (from, to);
                from = on;
                if leg.0 == leg.1 {
                    continue;
                }
                match rods.iter_mut().find(|r| (r.from, r.to) == leg) {
                    Some(rod) if rod.linkages.contains(&i) => {}
                    Some(rod) => rod.linkages.push(i),
                    None => rods.push(Rod {
                        from: leg.0,
                        to: leg.1,
                        linkages: vec![i],
                        glow: 0.0,
                    }),
                }
            }
        }

        let tube = machine.chutes.first().map(|c| Tube {
            name: c.name,
            room: c.room,
            holds: c
                .holds
                .iter()
                .map(|_| Held {
                    above: 0.0,
                    hidden: 0.0,
                })
                .collect(),
        });
        let holds: Vec<u32> = machine.hoppers.iter().map(|h| h.count).collect();
        View {
            dials,
            pawls,
            rods,
            controls,
            current: None,
            in_globe: holds.clone(),
            holds,
            hoppers: machine.hoppers.iter().map(|h| h.name).collect(),
            fed,
            lifts: effects().any(|e| matches!(e, Effect::Pass { .. })),
            feels_empty,
            tube,
            keeping: Vec::new(),
            lifting: Vec::new(),
            paper: Paper::new(&sheet(level), SKIN),
            queue: VecDeque::new(),
            wait: 0.0,
            in_tray: Vec::new(),
            falling: VecDeque::new(),
            verdicts: vec![Verdict::Open; level.orders.len()],
            cases: level
                .orders
                .iter()
                .map(|o| match o.goal {
                    ref goal if goal.from_every_start() => vec![false; level.begins()],
                    _ => Vec::new(),
                })
                .collect(),
            starts: level.begins(),
            worked: false,
            ticks: 0,
            pace: 1.0,
            clock: 0.0,
        }
    }

    pub fn enqueue(&mut self, events: Vec<Event>) {
        self.queue.extend(events);
    }

    /// Which control, if any, is at this point of the stage.
    pub fn hit(&self, x: f32, y: f32) -> Option<Action> {
        if let Some(c) = self.controls.iter().find(|c| c.hit(x, y)) {
            Some(Action::Input(c.input))
        } else if let Some(start) = self.paper.case_at(x, y) {
            Some(Action::Watch(start))
        } else {
            sheet_hit(x, y)
        }
    }

    /// Turn the sheet over.
    pub fn turn(&mut self) {
        self.paper.show(!self.paper.turned());
    }

    /// Whether the sheet's back is showing.
    pub fn turned(&self) -> bool {
        self.paper.turned()
    }

    /// Show the sheet's back, or its front.
    pub fn show(&mut self, turned: bool) {
        self.paper.show(turned);
    }

    /// What this key does: an input's initial works it, R resets, T turns
    /// the sheet over, F moves on to the next start where there is more than
    /// one, and the space bar turns the knob.
    pub fn key(&self, key: &str) -> Option<Action> {
        let mut chars = key.chars();
        let (Some(c), None) = (chars.next(), chars.next()) else {
            return None;
        };
        let c = c.to_ascii_uppercase();
        let knob = |k: &&Control| c == ' ' && k.kind == Kind::Knob;
        if let Some(control) = self
            .controls
            .iter()
            .find(|k| initial(k.name) == c || knob(k))
        {
            Some(Action::Input(control.input))
        } else if c == TURN_KEY {
            Some(Action::Turn)
        } else if c == WATCH_KEY && self.starts > 1 {
            Some(Action::WatchNext)
        } else {
            (c == 'R').then_some(Action::Reset)
        }
    }

    /// Whether everything the player has done has been shown.
    fn settled(&self) -> bool {
        let moving = self.falling.len() + self.keeping.len() + self.lifting.len();
        self.queue.is_empty() && moving == 0
    }

    pub fn update(&mut self, dt: f32, audio: &Audio, session: &Session) {
        self.clock += dt;

        // Catch up faster when the player is ahead of the playback.
        // A long cascade is watched for its shape, not click by click.
        let pace = match self.queue.len() {
            0..=8 => 1.0,
            9..=20 => 1.8,
            21..=60 => 3.5,
            61..=160 => 7.0,
            _ => 12.0,
        };
        self.pace = pace;
        self.wait -= dt * pace;
        while self.wait <= 0.0 {
            match self.queue.pop_front() {
                Some(event) => self.wait += self.play(event, audio),
                None => {
                    self.wait = 0.0;
                    break;
                }
            }
        }

        let ease = |rate: f32| 1.0 - (-dt * rate).exp();
        let fade = |v: &mut f32, secs: f32| *v = (*v - dt / secs).max(0.0);
        for d in &mut self.dials {
            d.at += (d.goal - d.at) * ease(26.0);
            fade(&mut d.glow, 0.9);
        }
        for p in &mut self.pawls {
            fade(&mut p.flash, 0.4);
        }
        for r in &mut self.rods {
            fade(&mut r.glow, GLOW_SECS);
        }
        for c in &mut self.controls {
            fade(&mut c.shake, 0.3);
            fade(&mut c.back, 0.4);
            match c.kind {
                Kind::Slot => fade(&mut c.at, 0.18),
                Kind::Knob => c.at += (c.goal - c.at) * ease(14.0),
                Kind::Lever => fade(&mut c.at, 0.5),
            }
        }
        for (t, ..) in &mut self.falling {
            *t += dt * pace / FALL_SECS;
        }
        while let Some(&(t, tok, _)) = self.falling.front() {
            if t < 1.0 {
                break;
            }
            self.falling.pop_front();
            self.in_tray.push(tok);
            // More came out at once than the tray has places for.
            if self.in_tray.len() > TRAY_ROOM as usize {
                self.in_tray.drain(..TRAY_ROW as usize);
            }
        }
        for t in &mut self.keeping {
            *t += dt * pace / KEEP_SECS;
        }
        self.keeping.retain(|&t| t < 1.0);
        for t in &mut self.lifting {
            *t += dt * pace / LIFT_SECS;
        }
        self.lifting.retain(|&t| t < 1.0);
        if let Some(tube) = &mut self.tube {
            for held in &mut tube.holds {
                if held.hidden > 0.0 {
                    held.hidden = (held.hidden - dt * pace / LIFT_SECS).max(0.0);
                } else {
                    held.above -= held.above * ease(18.0);
                }
            }
        }

        // Only pass judgement once everything the player did has been shown.
        if self.settled() && self.verdicts != session.verdicts() {
            audio.play(Sound::Falsified);
            self.verdicts = session.verdicts().to_vec();
        }
        if self.settled() {
            for (order, cases) in self.cases.iter_mut().enumerate() {
                *cases = session.cases(order);
            }
        }
    }

    /// Show and sound one event; returns how long to dwell on it, in seconds.
    fn play(&mut self, event: Event, audio: &Audio) -> f32 {
        match event {
            Event::Input { input } => {
                self.worked = false;
                self.current = self.controls.iter().position(|c| c.input == input);
                // All but the last row is cleared when a control is worked.
                let over = self.in_tray.len().saturating_sub(TRAY_ROW as usize);
                self.in_tray.drain(..over);
                // A coin the tube has no room for never goes in: it is
                // shown coming back when the kernel says it did.
                let mine = self.queue.iter();
                let mut mine = mine.take_while(|e| !matches!(e, Event::Input { .. }));
                let refused = mine.any(|e| matches!(e, Event::Refused { .. }));
                match self.current.map(|i| &mut self.controls[i]) {
                    Some(c) if c.kind == Kind::Slot && !refused => {
                        c.at = 1.0;
                        audio.play(Sound::Coin);
                        0.16
                    }
                    _ => 0.0,
                }
            }
            Event::Worked { linkage } => {
                for rod in &mut self.rods {
                    if rod.linkages.contains(&linkage) {
                        rod.glow = 1.0;
                    }
                }
                0.0
            }
            Event::Insert { .. } => {
                self.worked = true;
                if let Some(tube) = &mut self.tube {
                    tube.take(0.0);
                }
                0.0
            }
            Event::Pass {
                hopper, remaining, ..
            } => {
                self.worked = true;
                if let Some(held) = self.in_globe.get_mut(hopper.0) {
                    *held = remaining;
                }
                // It is in the tube as far as the kernel goes, and is shown
                // there once it has been seen up the lift.
                if let Some(tube) = &mut self.tube {
                    tube.take(1.0);
                }
                self.lifting.push(0.0);
                audio.play(Sound::Lift);
                LIFT_SECS
            }
            Event::Refused { .. } => {
                if let Some(i) = self.current {
                    self.controls[i].shake = 1.0;
                    self.controls[i].back = 1.0;
                }
                audio.play(Sound::Blocked);
                0.25
            }
            Event::Fall { to, .. } => {
                // A control that lets a token go with its own hand is seen
                // to move, as one that turns a wheel is.
                if !self.worked {
                    self.work();
                }
                let Some(tube) = &mut self.tube else {
                    return 0.0;
                };
                tube.holds.pop_front();
                for held in &mut tube.holds {
                    held.above += TUBE_PITCH;
                }
                match to {
                    Dest::Out => {
                        let foot = tube.foot();
                        self.falling.push_back((0.0, Tok::Coin, foot));
                        audio.play(Sound::Drop);
                    }
                    Dest::Hopper(hopper) => {
                        if let Some(held) = self.in_globe.get_mut(hopper.0) {
                            *held += 1;
                        }
                        self.keeping.push(0.0);
                        audio.play(Sound::Keep);
                    }
                }
                0.28
            }
            // A control that found nothing in the chute to work on has been
            // refused.
            Event::Dry { .. } => {
                if self.worked {
                    return 0.0;
                }
                if let Some(i) = self.current {
                    self.controls[i].shake = 1.0;
                }
                audio.play(Sound::Blocked);
                0.25
            }
            Event::Click { wheel, dir, .. } => {
                if let Some(d) = self.dials.get_mut(wheel.0) {
                    d.goal += match dir {
                        Dir::Forward => 1.0,
                        Dir::Back => -1.0,
                    };
                }
                self.work();
                // Every click is shown; a hurried cascade sounds one in a few.
                self.ticks += 1;
                let every = (self.pace / 2.0).max(1.0) as u32;
                if self.ticks.is_multiple_of(every) {
                    audio.play(Sound::Tick(dir));
                }
                0.11
            }
            Event::Wrap { wheel, .. } => {
                if let Some(d) = self.dials.get_mut(wheel.0) {
                    d.glow = 1.0;
                    audio.play(Sound::Wrap);
                }
                0.0
            }
            Event::Drop { hopper, remaining } => {
                self.worked = true;
                if let Some(held) = self.in_globe.get_mut(hopper.0) {
                    *held = remaining;
                    // A till gives from its box; the globe, down the pipe.
                    let (tok, from) = if self.fed[hopper.0] {
                        (Tok::Coin, box_mouth())
                    } else {
                        (Tok::Ball(hopper, remaining), DOOR)
                    };
                    self.falling.push_back((0.0, tok, from));
                }
                audio.play(Sound::Drop);
                0.28
            }
            Event::Empty { .. } => {
                audio.play(Sound::Hollow);
                0.2
            }
            Event::Blocked { notch, .. } => {
                for p in self.pawls.iter_mut().filter(|p| p.notch == notch) {
                    p.flash = 1.0;
                }
                // A pawl that stops a linkage deep in a cascade is the
                // mechanism choosing its way. Only one that stops the control
                // itself is a refusal.
                if self.worked {
                    return 0.0;
                }
                if let Some(i) = self.current {
                    self.controls[i].shake = 1.0;
                }
                audio.play(Sound::Blocked);
                0.25
            }
            Event::Jam => {
                audio.play(Sound::Jam);
                0.4
            }
        }
    }

    /// The control being played back moved a wheel: show it doing so.
    fn work(&mut self) {
        if let Some(c) = self.current.map(|i| &mut self.controls[i]) {
            match c.kind {
                // A quarter turn for each press, however long the cascade.
                Kind::Knob if !self.worked => c.goal += TAU / 4.0,
                Kind::Lever => c.at = 1.0,
                _ => {}
            }
        }
        self.worked = true;
    }

    pub fn draw(&self, g: &mut Gfx, session: &Session) {
        g.rect(0.0, 0.0, crate::gfx::STAGE_W, crate::gfx::STAGE_H, BACKDROP);
        g.rect(20.0, 672.0, 560.0, 4.0, SHELF);

        self.draw_globe(g);
        self.draw_cabinet(g);
        self.draw_rods(g);
        self.draw_tube(g);
        match &self.dials[..] {
            [] => {}
            [dial] => self.draw_dial(g, 0, dial),
            _ => self.draw_counter(g),
        }
        self.draw_pins(g);
        for control in &self.controls {
            self.draw_control(g, control);
        }
        self.draw_tray(g);
        self.draw_ledger(g, session);
        self.draw_paper(g, session);
    }

    fn draw_globe(&self, g: &mut Gfx) {
        let (cx, cy, r) = GLOBE;
        g.rrect(cx - 26.0, cy - r - 12.0, 52.0, 20.0, 7.0, RED_DARK);
        g.circle(cx, cy, r + 4.0, GLASS_RIM);
        g.circle(cx, cy, r, GLASS);
        // Each hopper that is not a till has a block of the pile to itself,
        // the first at the bottom, and gives from the top of its own block.
        let stock = |h: &usize| !self.fed[*h];
        let (pile, ball_r) = pile(
            (0..self.holds.len())
                .filter(stock)
                .map(|h| self.holds[h])
                .sum(),
            r,
        );
        let mut spots = pile.iter();
        for h in (0..self.holds.len()).filter(stock) {
            for (i, (dx, dy)) in spots.by_ref().take(self.holds[h] as usize).enumerate() {
                if (i as u32) < self.in_globe[h] {
                    ball(g, cx + dx, cy + dy, ball_r, token(HopperId(h), i as u32));
                }
            }
        }
        // A little shine on the glass.
        g.circle(cx - 38.0, cy - 44.0, 19.0, alpha(WHITE, 0.07));
        g.circle(cx - 43.0, cy - 50.0, 8.0, alpha(WHITE, 0.12));
        // The collar the globe sits in.
        g.rrect(cx - 60.0, cy + r - 6.0, 120.0, 34.0, 8.0, BRASS_DARK);
        g.rrect(cx - 54.0, cy + r - 2.0, 108.0, 10.0, 5.0, BRASS);
    }

    /// The cabinet, the window in its front, and the fixed plumbing seen
    /// through it: the pipe from the globe, and its door.
    fn draw_cabinet(&self, g: &mut Gfx) {
        let (x, y, w, h) = CABINET;
        g.rrect(x, y, w, h, 22.0, RED);
        g.rrect(x + 6.0, y + 6.0, w - 12.0, h - 12.0, 18.0, RED_DARK);
        let (wx, wy, ww, wh) = WINDOW;
        g.rrect(wx, wy, ww, wh, 12.0, WORKS);
        g.rrect(x - 14.0, y + h - 6.0, w + 28.0, 14.0, 5.0, STEEL);

        let (px, top) = GATE;
        let (_, bottom) = DOOR;
        g.rect(
            px - PIPE_HALF - 3.0,
            wy,
            2.0 * PIPE_HALF + 6.0,
            bottom - wy,
            STEEL,
        );
        g.rect(px - PIPE_HALF, wy, 2.0 * PIPE_HALF, bottom - wy, GLASS);
        g.rrect(px - 22.0, top - 7.0, 44.0, 12.0, 4.0, BRASS_DARK);
        g.rrect(px - 26.0, bottom - 12.0, 52.0, 40.0, 7.0, STEEL_DARK);
        g.rect(px - 20.0, bottom - 6.0, 40.0, 3.0, STEEL);
        // The arm the gate is opened by.
        let (ax, ay) = GATE_PIN;
        g.rect(ax, ay - 2.0, px - 22.0 - ax, 4.0, BRASS_DARK);
        // What feels the globe give nothing: a finger into the pipe.
        if self.feels_empty {
            let (ex, ey) = EMPTY_PIN;
            g.rect(ex, ey - 2.0, px - PIPE_HALF + 8.0 - ex, 4.0, STEEL);
        }
    }

    /// Every rod, dim at rest and bright for a moment after it has worked,
    /// with a bead running along it the way the push went.
    fn draw_rods(&self, g: &mut Gfx) {
        for rod in &self.rods {
            g.line(rod.from, rod.to, 3.0, ROD);
        }
        for rod in self.rods.iter().filter(|r| r.glow > 0.0) {
            let lit = alpha(ROD_LIT, rod.glow.sqrt());
            g.line(rod.from, rod.to, 3.0, lit);
            let t = (1.0 - rod.glow) * 1.6;
            if t < 1.0 {
                let x = rod.from.0 + (rod.to.0 - rod.from.0) * t;
                let y = rod.from.1 + (rod.to.1 - rod.from.1) * t;
                g.circle(x, y, 5.0, ROD_LIT);
            }
        }
    }

    /// The pins the rods turn on, drawn over everything they are fixed to.
    fn draw_pins(&self, g: &mut Gfx) {
        for rod in &self.rods {
            for (x, y) in [rod.from, rod.to] {
                let colour = mix(BRASS_DARK, ROD_LIT, rod.glow);
                g.circle(x, y, 4.0, INK);
                g.circle(x, y, 2.5, colour);
            }
        }
    }

    /// The chute and everything on the way down from it: the neck under the
    /// slot, the tube and what waits in it, the shaft to the tray, and the
    /// box of any hopper it feeds with the lift back up from it.
    fn draw_tube(&self, g: &mut Gfx) {
        let Some(tube) = &self.tube else {
            return;
        };
        let (x, bottom) = FOOT;
        let top = tube.top();
        let fed = (0..self.fed.len()).find(|&h| self.fed[h]);
        let (bx, by, bw, bh) = TILL_BOX;

        // The lift, behind the rest, and what is on its way up it.
        if self.lifts {
            let way = lift_way(top);
            for (pipe, bore) in [(14.0, STEEL), (8.0, STEEL_DARK)] {
                for leg in way.windows(2) {
                    g.line(leg[0], leg[1], pipe, bore);
                }
                for &(ex, ey) in &way[1..way.len() - 1] {
                    g.rect(ex - pipe / 2.0, ey - pipe / 2.0, pipe, pipe, bore);
                }
            }
            for &t in &self.lifting {
                let (cx, cy) = along(&way, t);
                coin(g, cx, cy, 6.5);
            }
        }

        // The neck from the slot to the mouth.
        for c in self.controls.iter().filter(|c| c.kind == Kind::Slot) {
            g.line((c.x, c.y + SLOT_HALF - 4.0), (x, top - 4.0), 12.0, STEEL);
        }

        // The shaft from the foot to the tray, and the way aside to the box.
        let floor = WINDOW.1 + WINDOW.3;
        for (half, colour) in [(SHAFT_HALF + 3.0, STEEL_DARK), (SHAFT_HALF - 1.0, GLASS)] {
            g.rect(x - half, bottom, 2.0 * half, floor - bottom, colour);
            if fed.is_some() {
                g.line(FORK, box_mouth(), 2.0 * half, colour);
            }
        }

        g.rrect(
            x - 16.0,
            top - 6.0,
            32.0,
            bottom - top + 10.0,
            7.0,
            BRASS_DARK,
        );
        g.rect(x - 12.0, top - 2.0, 24.0, bottom - top + 6.0, GLASS);
        for (i, held) in tube.holds.iter().enumerate() {
            if held.hidden > 0.0 {
                continue;
            }
            let y = bottom - TUBE_PITCH * (i as f32 + 0.5) - held.above;
            coin(g, x, y, CHIP_R);
        }
        let (nx, ny) = tube_name();
        g.text(nx, ny, LABEL, HINT, tube.name);

        if let Some(h) = fed {
            let centre = bx + bw / 2.0;
            // What pushes a token out of the box and into the lift.
            if self.lifts {
                let (px, py) = pusher();
                g.rect(bx + bw - 2.0, py - 3.0, px - bx - bw + 2.0, 6.0, STEEL);
            }
            g.rrect(bx, by, bw, bh, 6.0, STEEL_DARK);
            g.rect(bx + 6.0, by + 5.0, bw - 12.0, 3.0, STEEL);
            g.text_centred(centre, by + 9.0, BOX_LABEL, HINT, self.hoppers[h]);
            let held = self.in_globe[h].to_string();
            g.text_centred(centre, by + 23.0, FIGURE, CREAM, &held);
        }
        let way = [tube.foot(), FORK, box_mouth()];
        for &t in &self.keeping {
            let (cx, cy) = along(&way, t * t * (3.0 - 2.0 * t));
            coin(g, cx, cy, CHIP_R * (1.0 - 0.3 * t));
        }
    }

    /// Wheels that carry, as the drums of one counter behind a case: the
    /// highest place on the left, and a window on each drum's figure.
    fn draw_counter(&self, g: &mut Gfx) {
        let (cx, cy) = DIAL;
        let drums = self.dials.len();
        let half = case_half_width(drums);
        let (inn, out) = count_pins(drums);
        g.rect(inn.0, inn.1 - 2.0, cx - inn.0, 4.0, BRASS_DARK);
        g.rect(cx, out.1 - 2.0, out.0 - cx, 4.0, BRASS_DARK);
        for wheel in 0..drums {
            let (x, y) = drum_pin(drums, wheel);
            g.rect(x - 1.5, y, 3.0, cy - y, BRASS_DARK);
        }
        let name = self.dials[0].name;
        g.text_centred(cx, cy - CASE_HALF - 28.0, LABEL, CREAM, name);
        g.rrect(
            cx - half,
            cy - CASE_HALF,
            2.0 * half,
            2.0 * CASE_HALF,
            7.0,
            BRASS_DARK,
        );
        let inner = CASE_HALF - 3.0;
        g.rrect(
            cx - half + 3.0,
            cy - inner,
            2.0 * half - 6.0,
            2.0 * inner,
            5.0,
            STEEL_DARK,
        );
        for (wheel, dial) in self.dials.iter().enumerate() {
            let (x, _) = drum_pin(drums, wheel);
            g.rect(x - 13.0, cy - 13.0, 26.0, 26.0, WHEEL);
            // A drum comes round as a matter of course: it is only lit.
            if dial.glow > 0.0 {
                g.rect(x - 13.0, cy - 13.0, 26.0, 26.0, alpha(ROD_LIT, dial.glow));
            }
            // The figure coming into the window and the one leaving it.
            let under = dial.at.floor();
            for figure in [under, under + 1.0] {
                let off = (figure - dial.at) * FIGURE_PITCH;
                let shown = figure.rem_euclid(dial.size as f32) as u32;
                let ink = alpha(INK, 1.0 - off.abs() / FIGURE_PITCH);
                let top = cy + off - FIGURE.cap() / 2.0;
                g.text_centred(x, top, FIGURE, ink, &shown.to_string());
            }
            // The case hides all of a drum but what is at its window.
            for y in [cy - inner, cy + 13.0] {
                g.rect(x - 13.0, y, 26.0, inner - 13.0, STEEL_DARK);
            }
        }
    }

    fn draw_dial(&self, g: &mut Gfx, index: usize, dial: &Dial) {
        let ((cx, cy), r) = (DIAL, DIAL_R);
        let places = dial.size as f32;
        let turn = -dial.at * TAU / places;

        g.text_centred(cx, cy - r - 30.0, LABEL, CREAM, dial.name);
        g.circle(cx, cy, r + 5.0, RED_DARK);
        if dial.glow > 0.0 {
            g.circle(cx, cy, r + 5.0, alpha(ALARM, dial.glow));
        }
        g.circle(cx, cy, r + 3.0, BRASS_DARK);
        g.circle(cx, cy, r, WHEEL);

        // The wheel's one notch. It sits a quarter turn on from the 0, so it
        // is at three o'clock exactly when 0 is under the pointer.
        g.xf = Xf::pivot(cx, cy, turn + TAU / 4.0);
        g.rect(-4.0, -r - 1.0, 8.0, 7.0, INK);
        for d in 0..dial.size {
            g.xf = Xf::pivot(cx, cy, turn + d as f32 * TAU / places);
            g.text_centred(0.0, -r + 5.0, DIGIT, INK, &d.to_string());
        }
        g.xf = Xf::IDENTITY;

        g.circle(cx, cy, r * 0.22, BRASS_DARK);
        g.tri(
            (cx - 6.0, cy - r - 11.0),
            (cx + 6.0, cy - r - 11.0),
            (cx, cy - r + 2.0),
            CREAM,
        );

        // A pawl for position k waits where the notch comes to rest at k, and
        // drops into it whenever the wheel rests there.
        let nearest = dial.at.round();
        let resting = ((dial.at - nearest).abs() < 0.2).then(|| nearest.rem_euclid(places));
        for pawl in self.pawls.iter().filter(|p| p.notch.wheel.0 == index) {
            let angle = TAU / 4.0 - pawl.notch.at as f32 * TAU / places;
            let seated = resting == Some(pawl.notch.at as f32);
            let colour = mix(BRASS, ALARM, pawl.flash);
            let pivot = r + PAWL_REACH;
            let tip = if seated { r - 5.0 } else { r + 3.0 };
            g.xf = Xf::pivot(cx, cy, angle);
            g.rect(-2.5, -pivot, 5.0, pivot - tip, colour);
            g.circle(0.0, -pivot, 4.5, BRASS_DARK);
            g.xf = Xf::IDENTITY;
        }
    }

    fn draw_control(&self, g: &mut Gfx, c: &Control) {
        let y = c.y;
        let wobble = (self.clock * 60.0).sin() * c.shake;
        // The name, with the key that works it underlined.
        let label = |g: &mut Gfx, x: f32, y: f32| {
            let left = x - LABEL.width(c.name) / 2.0;
            g.text(left, y, LABEL, CREAM, c.name);
            let key = LABEL.advance(initial(c.name)) - 1.0;
            g.rect(left, y + LABEL.cap() + 2.5, key, 1.5, CREAM);
        };
        match c.kind {
            Kind::Slot => {
                let (x, half) = (c.x + wobble * 3.0, SLOT_HALF);
                g.rrect(x - half, y - half, 2.0 * half, 2.0 * half, 8.0, BRASS_DARK);
                let inner = half - 4.0;
                g.rrect(x - inner, y - inner, 2.0 * inner, 2.0 * inner, 6.0, BRASS);
                g.rect(x - 4.0, y - half + 9.0, 8.0, 2.0 * half - 18.0, STEEL_DARK);
                label(g, c.x, y - half - 16.0);
                if c.at > 0.0 {
                    let t = 1.0 - c.at;
                    let coin_y = y - half - 30.0 + t * 52.0;
                    g.circle(x, coin_y, 12.0, alpha(BRASS_DARK, 1.0 - t * t));
                    g.circle(x, coin_y, 9.0, alpha(BRASS, 1.0 - t * t));
                }
                // One the tube had no room for: down to the slot and back.
                if c.back > 0.0 {
                    let t = 1.0 - c.back;
                    let coin_y = y - half - 30.0 + (t * TAU / 2.0).sin() * 24.0;
                    g.circle(x, coin_y, 12.0, alpha(BRASS_DARK, 1.0 - t * t));
                    g.circle(x, coin_y, 9.0, alpha(BRASS, 1.0 - t * t));
                }
            }
            Kind::Knob => {
                let (x, r) = (c.x, KNOB_R);
                g.circle(x, y, r + 3.0, BRASS_DARK);
                g.circle(x, y, r - 1.0, BRASS);
                g.xf = Xf::pivot(x, y, c.at + wobble * 0.18);
                g.rrect(-7.0, -r - 3.0, 14.0, 2.0 * r + 6.0, 6.0, STEEL_DARK);
                g.xf = Xf::IDENTITY;
                label(g, x, y + r + 8.0);
            }
            Kind::Lever => {
                let x = c.x;
                g.rrect(x - 9.0, y - 38.0, 18.0, 70.0, 9.0, STEEL_DARK);
                // Pulled down smartly, let back up slowly.
                let pull = c.at * c.at * (3.0 - 2.0 * c.at);
                let handle = y - 27.0 + pull * 48.0 + wobble * 3.0;
                g.rect(x - 3.0, y - 27.0, 6.0, handle - (y - 27.0), STEEL);
                g.circle(x, handle, 14.0, BRASS_DARK);
                g.circle(x, handle, 11.0, BRASS);
                label(g, x, y + 38.0);
            }
        }
    }

    /// Where the `i`th token to land rests in the tray, and how big it is
    /// drawn.
    fn tray_slot(i: u32) -> (f32, f32, f32) {
        let (x, y, _, h) = TRAY;
        let r = TRAY_R * 2.0 / 3.0;
        let (col, row) = (i % TRAY_ROW, (i / TRAY_ROW).min(1));
        let by = y + 4.0 + r + row as f32 * (h - 8.0 - 2.0 * r);
        (x + 8.0 + r + col as f32 * 2.0 * r, by, r)
    }

    fn draw_tray(&self, g: &mut Gfx) {
        let (x, y, w, h) = TRAY;
        g.rrect(x, y, w, h, 12.0, STEEL_DARK);
        // A token keeps the colour it had in the pile.
        let draw = |g: &mut Gfx, tok: Tok, x: f32, y: f32, r: f32| match tok {
            Tok::Ball(hopper, left) => ball(g, x, y, r, token(hopper, left)),
            Tok::Coin => coin(g, x, y, r),
        };
        for (n, &tok) in self.in_tray.iter().enumerate() {
            let (bx, by, r) = Self::tray_slot(n as u32);
            draw(g, tok, bx, by, r);
        }
        for (k, &(t, tok, (cx, cy))) in self.falling.iter().enumerate() {
            let n = (self.in_tray.len() + k) as u32;
            let (tx, ty, r) = Self::tray_slot(n);
            // Straight down to the tray, and then along it.
            let drop = (t / 0.6).min(1.0);
            let slide = ((t - 0.6) / 0.4).max(0.0);
            let bx = cx + (tx - cx) * slide * (2.0 - slide);
            let by = cy + (ty - cy) * drop * drop;
            draw(g, tok, bx, by, r);
        }
    }

    /// Under the tray: how to begin again, and every input worked so far.
    fn draw_ledger(&self, g: &mut Gfx, session: &Session) {
        let (x, y) = LEDGER;
        let machine = session.machine();
        let reset = match session.level().starts.get(session.watched()) {
            Some(start) => ledger_note(Some(start.name)),
            None => ledger_note(None),
        };
        g.text(x, y + 2.0, NOTE, HINT, &reset);

        let name = |i: &InputId| initial(machine.inputs[i.0]);
        let tape: String = session.tape().iter().map(name).collect();
        let indent = NOTE.width(TAPE_LABEL) + 12.0;
        let top = y + 21.0;
        g.text(x, top + TAPE.cap() - NOTE.cap(), NOTE, HINT, TAPE_LABEL);
        let shown = clip(&tape, TAPE, LEDGER_W - indent);
        g.text(x + indent, top, TAPE, CREAM, &shown);
    }

    fn draw_paper(&self, g: &mut Gfx, session: &Session) {
        // A program proved on an earlier attempt is shown at once; one
        // proved on this attempt, when the machine has been seen to do it.
        let name = |i: &InputId| initial(session.machine().inputs[i.0]);
        let marks: Vec<Mark> = (0..self.verdicts.len())
            .map(|i| {
                let seen = self.verdicts[i] == session.verdict(i);
                let proof = session.proof(i).filter(|_| seen);
                Mark {
                    done: self.verdicts[i] == Verdict::Falsified,
                    proof: proof.map(|tape| tape.iter().map(name).collect()),
                    cases: self.cases[i].clone(),
                }
            })
            .collect();
        self.paper.draw(g, &marks, session.watched());
    }
}

/// Where a token goes into the box.
fn box_mouth() -> (f32, f32) {
    (TILL_BOX.0 + 20.0, TILL_BOX.1)
}

/// What a token strikes as it lands in the box: where the rods it works
/// start from.
fn trip() -> (f32, f32) {
    (TILL_BOX.0 + TILL_BOX.2 - 6.0, TILL_BOX.1)
}

/// Where the rod that has the box pass a token to the lift takes hold.
fn pusher() -> (f32, f32) {
    let (x, y, w, h) = TILL_BOX;
    (x + w + 12.0, y + h / 2.0)
}

/// The way a token goes from the box to the mouth of a tube whose top is at
/// `top`: under the shaft, up the lift, and across.
fn lift_way(top: f32) -> [(f32, f32); 4] {
    let foot = TILL_BOX.1 + TILL_BOX.3 / 2.0;
    let head = top - 11.0;
    [
        (TILL_BOX.0, foot),
        (LIFT_X, foot),
        (LIFT_X, head),
        (FOOT.0, head),
    ]
}

/// Where the tube's name is written: under the rods to its foot.
fn tube_name() -> (f32, f32) {
    (FOOT.0 + SHAFT_HALF + 8.0, FOOT.1 + 28.0)
}

/// Half the width of the case of a counter of this many drums.
fn case_half_width(drums: usize) -> f32 {
    drums as f32 * DRUM_PITCH / 2.0 + 7.0
}

/// The pin over this wheel's drum, in a counter of this many: what its
/// carry turns on. The lowest place is on the right.
fn drum_pin(drums: usize, wheel: usize) -> (f32, f32) {
    let place = (drums - 1) as f32 / 2.0 - wheel as f32;
    (DIAL.0 + place * DRUM_PITCH, DIAL.1 - CASE_HALF - LUG)
}

/// Where the rod that sends the bookkeeping on ends, and where a run of
/// rods goes on from it. A lone wheel has both at its middle; a counter has
/// a pin at each end of its case.
fn count_pins(drums: usize) -> ((f32, f32), (f32, f32)) {
    if drums < 2 {
        return (DIAL, DIAL);
    }
    let reach = case_half_width(drums) + LUG;
    (
        (DIAL.0 - reach, DIAL.1 + 12.0),
        (DIAL.0 + reach, DIAL.1 - 12.0),
    )
}

/// The point this far, from 0 to 1, along a way of straight legs.
fn along(way: &[(f32, f32)], t: f32) -> (f32, f32) {
    let length = |leg: &[(f32, f32)]| (leg[1].0 - leg[0].0).hypot(leg[1].1 - leg[0].1);
    let mut left = t.clamp(0.0, 1.0) * way.windows(2).map(length).sum::<f32>();
    for leg in way.windows(2) {
        let here = length(leg);
        if left <= here && here > 0.0 {
            let part = left / here;
            return (
                leg[0].0 + (leg[1].0 - leg[0].0) * part,
                leg[0].1 + (leg[1].1 - leg[0].1) * part,
            );
        }
        left -= here;
    }
    way[way.len() - 1]
}

/// The colour of a token: which hopper it is from, and how many that hopper
/// held under it. The first hopper's come in every colour.
fn token(hopper: HopperId, under: u32) -> Rgba {
    match hopper.0 {
        0 => BALLS[under as usize % BALLS.len()],
        1 => JAW,
        _ => BRASS,
    }
}

/// A coin.
fn coin(g: &mut Gfx, x: f32, y: f32, r: f32) {
    g.circle(x, y, r, BRASS_DARK);
    g.circle(x, y, r * 0.76, BRASS);
    g.circle(x - r * 0.28, y - r * 0.3, r * 0.2, alpha(WHITE, 0.4));
}

/// The manual's colours: ink on cream.
const SKIN: Skin = Skin {
    ground: CREAM,
    ink: INK,
    soft: INK_SOFT,
    accent: ALARM,
};

/// Which of the sheet's buttons, if either, is at this point of the stage.
fn sheet_hit(x: f32, y: f32) -> Option<Action> {
    if Paper::turns(x, y) {
        Some(Action::Turn)
    } else {
        Paper::resets(x, y).then_some(Action::Reset)
    }
}

/// What this level's manual says. On its front, what each part is for and
/// what that promises; on its back, a row for each promise and then for each
/// thing the machine is to be made to do, a kind at a time.
fn sheet(level: &Level) -> Sheet<'_> {
    let claims = level.orders.iter().filter(|o| o.goal.is_claim()).count();
    let brief = |goal: &Goal| match *goal {
        Goal::Read { ref wheels, .. } => {
            let wheel = level.machine.wheels[wheels[0].0].name;
            format!("Set it. No control sets {wheel}. Leave {wheel} reading:")
        }
        Goal::Round { wheel } => {
            let wheel = level.machine.wheels[wheel.0].name;
            format!("Count with it. Send {wheel} on from its last figure:")
        }
        Goal::Run { wheel, .. } => {
            let wheel = level.machine.wheels[wheel.0].name;
            format!("Let it run. Work one control once. Make that send {wheel} on:")
        }
        Goal::Always { ref wheels, .. } => {
            let wheel = level.machine.wheels[wheels[0].0].name;
            format!(
                "Program it. The machine works your one tape from every start below at once. Pick a start, or press {WATCH_KEY}, to watch the tape from there. Leave {wheel} reading:"
            )
        }
        _ => String::new(),
    };
    // Orders that ask the same kind of thing stand together under one brief.
    let mut tasks: Vec<Tasks> = Vec::new();
    let mut last = None;
    for order in &level.orders[claims..] {
        let kind = std::mem::discriminant(&order.goal);
        if last != Some(kind) {
            let starts = level.starts.iter().map(|s| s.name);
            let several = order.goal.from_every_start();
            tasks.push(Tasks {
                brief: brief(&order.goal),
                rows: Vec::new(),
                cases: starts.filter(|_| several).collect(),
            });
            last = Some(kind);
        }
        if let Some(tasks) = tasks.last_mut() {
            tasks.rows.push(order.text);
        }
    }
    let text = |o: &wm_kernel::Order| o.text;
    Sheet {
        heading: "Operator's Manual",
        title: level.title,
        parts: level.parts,
        claims: level.orders[..claims].iter().map(text).collect(),
        tasks,
    }
}

/// Where each of `n` gumballs rests in a globe of radius `globe_r`, relative
/// to its centre, and how big they are. Bottom row first: the last one listed
/// is the first to go.
fn pile(n: u32, globe_r: f32) -> (Vec<(f32, f32)>, f32) {
    // The smallest triangle of rows that holds them all.
    let mut base = 1;
    while base * (base + 1) / 2 < n {
        base += 1;
    }
    let r = (globe_r * 0.8 / base as f32).min(21.0);
    let reach = globe_r - r - 2.0;
    let half = (base - 1) as f32 * r;
    let bottom = (reach * reach - half * half).sqrt();

    let mut spots = Vec::with_capacity(n as usize);
    let mut left = n;
    for row in 0..base {
        let here = (base - row).min(left);
        for i in 0..here {
            let dx = (2.0 * i as f32 - (here - 1) as f32) * r;
            spots.push((dx, bottom - row as f32 * r * 3f32.sqrt()));
        }
        left -= here;
    }
    (spots, r)
}

fn ball(g: &mut Gfx, x: f32, y: f32, r: f32, colour: Rgba) {
    g.circle(x, y, r, colour);
    g.circle(x - r * 0.32, y - r * 0.34, r * 0.24, alpha(WHITE, 0.45));
}

fn mix(a: Rgba, b: Rgba, t: f32) -> Rgba {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

/// What the ledger says of beginning again: from the start looked at, if
/// the level has several.
fn ledger_note(start: Option<&str>) -> String {
    match start {
        Some(start) => format!("{WATCH_KEY}: from {start}     R: reset"),
        None => "R: reset".to_string(),
    }
}

fn initial(name: &str) -> char {
    name.chars().next().unwrap_or('?')
}

#[cfg(test)]
mod tests {
    use super::*;
    use wm_kernel::gumball2 as second;
    use wm_kernel::gumball3 as third;
    use wm_kernel::gumball4 as fourth;
    use wm_kernel::{levels, WheelId};

    fn views() -> Vec<View> {
        levels().iter().map(View::new).collect()
    }

    /// Play `tape` on this level, looked at from this start, to the end.
    fn played_on(level: Level, start: usize, tape: &str) -> (View, Session) {
        let mut session = Session::new(level);
        session.watch(start);
        let mut view = View::of(session.level(), session.begun());
        let audio = Audio::default();
        for c in tape.chars() {
            let Some(Action::Input(input)) = view.key(&c.to_string()) else {
                panic!("an input key")
            };
            view.enqueue(session.press(input));
            for _ in 0..900 {
                view.update(1.0 / 60.0, &audio, &session);
            }
            assert!(view.settled(), "{tape}: still playing");
        }
        view.update(1.0 / 60.0, &audio, &session);
        (view, session)
    }

    fn inside((x, y): (f32, f32), (rx, ry, rw, rh): (f32, f32, f32, f32), margin: f32) -> bool {
        x - margin >= rx && x + margin <= rx + rw && y - margin >= ry && y + margin <= ry + rh
    }

    #[test]
    fn every_manual_fits_its_paper_on_both_sides() {
        for (view, level) in views().iter().zip(levels()) {
            let rows = level.orders.len();
            crate::paper::tests::check(&view.paper, level.title, rows, "CKCKKKKKKCKKK");
        }
    }

    /// A character the faces do not have is drawn as a solid block.
    #[test]
    fn the_faces_have_every_character_the_stage_shows() {
        for (view, level) in views().iter().zip(levels()) {
            let m = &level.machine;
            let paper = view.paper.text();
            let wheels = m.wheels.iter().map(|w| w.name);
            let hoppers = m.hoppers.iter().map(|h| h.name);
            let chutes = m.chutes.iter().map(|c| c.name);
            let names = wheels.chain(hoppers).chain(chutes);
            let names = names
                .chain(m.inputs.iter().copied())
                .chain(m.kinds.iter().copied());
            for text in paper.chain(names) {
                for c in text.chars() {
                    assert!(LABEL.has(c) && NOTE.has(c), "no {c:?} for {text}");
                }
            }
        }
    }

    /// The view has one dial or one counter of two drums, one chute with
    /// one box beside its shaft, one slot, a knob and a lever. A machine
    /// that needs more than that fails here rather than on the stage.
    #[test]
    fn every_machine_fits_the_cabinet() {
        for (view, level) in views().iter().zip(levels()) {
            let t = level.title;
            let m = &level.machine;
            // Wheels are one counter, each carrying to the next, and a
            // counter's drums have no room for a pawl.
            assert!(view.dials.len() <= 2, "{t}: two drums");
            for wheel in 1..view.dials.len() {
                let round = Trigger::Wrap {
                    wheel: WheelId(wheel - 1),
                    dir: Dir::Forward,
                };
                let carries = |k: &wm_kernel::Linkage| {
                    let on =
                        |e: &Effect| matches!(*e, Effect::Nudge { wheel: w, .. } if w.0 == wheel);
                    k.trigger == round && k.effects.iter().any(on)
                };
                assert!(m.linkages.iter().any(carries), "{t}: no carry to {wheel}");
                assert!(view.pawls.is_empty(), "{t}: a pawl on a drum");
            }
            assert!(m.chutes.len() <= 1, "{t}: one chute");
            assert!(m.kinds.len() <= 1, "{t}: one kind of token");
            assert!(
                view.fed.iter().filter(|&&fed| fed).count() <= 1,
                "{t}: one box"
            );
            assert!(m.hoppers.len() <= 3, "{t}: three hoppers");
            let kinds = |kind| view.controls.iter().filter(|c| c.kind == kind).count();
            assert!(kinds(Kind::Slot) <= 1 && kinds(Kind::Knob) <= 1 && kinds(Kind::Lever) <= 1);
            if let Some(tube) = &view.tube {
                // The mouth, and the lift's elbow over it, clear the slot.
                assert!(tube.top() >= MOUTH_Y, "{t}: the chute holds too much");
                assert!(tube.top() - 18.0 >= SLOT.1 + SLOT_HALF);
                let name = tube_name().0 + LABEL.width(tube.name);
                assert!(name <= LEVER.0 - 22.0, "{t}: {} is too long", tube.name);
            }
            for h in (0..m.hoppers.len()).filter(|&h| view.fed[h]) {
                let name = BOX_LABEL.width(m.hoppers[h].name);
                assert!(name <= TILL_BOX.2 - 8.0, "{t}: {}", m.hoppers[h].name);
            }
        }
    }

    #[test]
    fn the_works_stay_inside_the_window_and_clear_of_each_other() {
        // The coin's way: the slot, the shaft under it down to the tray,
        // the box to one side of the shaft and the lift to the other.
        assert!(inside(SLOT, WINDOW, SLOT_HALF));
        assert!(FORK.1 >= FOOT.1 + 2.0 * CHIP_R && FOOT.0 - SHAFT_HALF >= TRAY.0);
        let (bx, by, bw, bh) = TILL_BOX;
        assert!(inside((bx, by), WINDOW, 0.0) && inside((bx + bw, by + bh), WINDOW, 0.0));
        assert!(bx >= FOOT.0 + SHAFT_HALF + 3.0 && by >= FORK.1 + 2.0 * CHIP_R);
        assert!(LIFT_X + 7.0 <= FOOT.0 - SHAFT_HALF - 3.0);
        assert!(lift_way(MOUTH_Y).iter().all(|&p| inside(p, WINDOW, 7.0)));
        assert!(box_mouth().0 + CHIP_R < trip().0 && trip().0 < bx + bw);

        // The controls stand between the coin's way and the bookkeeping,
        // one over the other, each with a clear run to the tube's foot.
        assert!(inside(KNOB, WINDOW, KNOB_R + 3.0) && inside(LEVER, WINDOW, 46.0));
        assert!(LEVER.1 - 46.0 >= KNOB.1 + KNOB_R + 24.0);
        assert!(KNOB.0 - KNOB_R - 12.0 >= SLOT.0 + SLOT_HALF + 4.0);
        assert!(LEVER.0 - 22.0 >= bx + bw && LEVER.1 + 50.0 <= by);

        // The bookkeeping, whichever way it is drawn, is between the
        // controls and the globe's pipe, and over the rod from the feeler.
        let pipe = (GATE.0 - PIPE_HALF - 3.0, GATE.0 + PIPE_HALF + 3.0);
        let wide = (DIAL_R + PAWL_REACH + 5.0).max(case_half_width(2) + LUG + 4.0);
        let tall = (DIAL_R + PAWL_REACH + 5.0).max(CASE_HALF + LUG + 4.0);
        let (cx, cy) = DIAL;
        assert!(cx + wide <= pipe.0 && cx - wide >= LEVER.0 + 22.0);
        assert!(cy + tall <= EMPTY_PIN.1 - 4.0 && EMPTY_PIN.1 == pusher().1);
        // Its name is over it, clear of the knob.
        assert!(cy - DIAL_R.max(CASE_HALF) - 30.0 >= KNOB.1 + KNOB_R + 24.0);
        assert!(inside(EMPTY_PIN, WINDOW, 4.0) && EMPTY_PIN.1 <= DOOR.1 - 16.0);
        assert!(inside(GATE_PIN, WINDOW, 4.0));
    }

    #[test]
    fn every_linkage_that_moves_something_has_a_rod() {
        for (view, level) in views().iter().zip(levels()) {
            let falls = |e: &Effect| matches!(e, Effect::Insert { .. });
            for (i, linkage) in level.machine.linkages.iter().enumerate() {
                let moves = linkage.effects.iter().filter(|e| !falls(e)).count();
                let rods = view.rods.iter().filter(|r| r.linkages.contains(&i)).count();
                assert!(rods <= moves, "{}: linkage {i}", level.title);
                assert_eq!(rods == 0, moves == 0, "{}: linkage {i}", level.title);
            }
            for rod in &view.rods {
                assert!(inside(rod.from, WINDOW, 4.0) && inside(rod.to, WINDOW, 4.0));
                assert!(rod.from != rod.to);
            }
            // No rod crosses another. Two may meet at a pin.
            let side = |(ax, ay): (f32, f32), (bx, by): (f32, f32), (px, py): (f32, f32)| {
                (bx - ax) * (py - ay) - (by - ay) * (px - ax)
            };
            for (i, a) in view.rods.iter().enumerate() {
                for b in &view.rods[..i] {
                    assert!((a.from, a.to) != (b.from, b.to));
                    let apart = side(a.from, a.to, b.from) * side(a.from, a.to, b.to) >= 0.0
                        || side(b.from, b.to, a.from) * side(b.from, b.to, a.to) >= 0.0;
                    assert!(apart, "{}: rods cross", level.title);
                }
            }
            // And none runs behind a control that is not its own.
            for c in &view.controls {
                let mine = |r: &&Rod| r.from != (c.x, c.y);
                for rod in view.rods.iter().filter(mine) {
                    for step in 0..=40 {
                        let (x, y) = along(&[rod.from, rod.to], step as f32 / 40.0);
                        assert!(!c.hit(x, y), "{}: a rod behind {}", level.title, c.name);
                    }
                }
            }
        }
    }

    #[test]
    fn a_rod_lights_when_its_linkage_works_and_no_other_does() {
        let level = second::level();
        let session = Session::new(level.clone());
        let mut view = View::new(&level);
        let audio = Audio::default();
        // The globe giving nothing: the rod from its feeler to the box.
        let sold_out = |k: &wm_kernel::Linkage| matches!(k.trigger, Trigger::Empty { .. });
        let linkages = &level.machine.linkages;
        let linkage = linkages.iter().position(sold_out).expect("a linkage");
        assert_eq!(view.play(Event::Worked { linkage }, &audio), 0.0);
        let lit: Vec<&Rod> = view.rods.iter().filter(|r| r.glow > 0.0).collect();
        assert_eq!(lit.len(), 1);
        assert_eq!((lit[0].from, lit[0].to), (EMPTY_PIN, pusher()));
        for _ in 0..60 {
            view.update(1.0 / 60.0, &audio, &session);
        }
        assert!(view.rods.iter().all(|r| r.glow == 0.0));
    }

    #[test]
    fn every_gumball_rests_inside_the_globe() {
        for n in [1, 10, 12, 15, 40] {
            let (spots, r) = pile(n, GLOBE.2);
            assert_eq!(spots.len(), n as usize);
            for (dx, dy) in spots {
                assert!(dx.hypot(dy) + r <= GLOBE.2, "{n} gumballs");
            }
        }
    }

    #[test]
    fn every_token_has_a_place_of_its_own_in_the_tray() {
        let slots: Vec<_> = (0..TRAY_ROOM).map(View::tray_slot).collect();
        let (x, y, w, h) = TRAY;
        for (i, &(bx, by, r)) in slots.iter().enumerate() {
            assert!(bx - r >= x && bx + r <= x + w && by - r >= y && by + r <= y + h);
            for &(ox, oy, _) in &slots[..i] {
                assert!((bx - ox).hypot(by - oy) >= 2.0 * r - 0.01);
            }
        }
    }

    #[test]
    fn every_control_can_be_reached_and_no_two_collide() {
        for (view, level) in views().iter().zip(levels()) {
            let t = level.title;
            for c in &view.controls {
                let own = Some(Action::Input(c.input));
                // A slot is pressed anywhere on its plate.
                let reach = if c.kind == Kind::Slot { SLOT_HALF } else { 0.0 };
                for dx in [-reach, 0.0, reach] {
                    let hit = view.hit(c.x + dx, c.y);
                    assert_eq!(hit, own, "{t}: {} is covered", c.name);
                }
                let key = initial(c.name);
                assert!(
                    !['R', TURN_KEY, WATCH_KEY].contains(&key) && !crate::menu::takes(key),
                    "{t}: {} takes a key",
                    c.name
                );
                assert_eq!(
                    view.key(&key.to_string()),
                    own,
                    "{t}: {} shares a key",
                    c.name
                );
            }
            assert_eq!(
                view.hit(crate::paper::RESET.0 + 10.0, crate::paper::RESET.1 + 10.0),
                Some(Action::Reset)
            );
            assert_eq!(
                view.hit(crate::paper::TURN.0 + 10.0, crate::paper::TURN.1 + 10.0),
                Some(Action::Turn)
            );
            assert_eq!(view.hit(GLOBE.0, GLOBE.1), None);
        }
    }

    #[test]
    fn keys_follow_the_machine() {
        let view = View::new(&second::level());
        assert_eq!(view.key("c"), Some(Action::Input(second::COIN)));
        assert_eq!(view.key(" "), Some(Action::Input(second::KNOB)));
        assert_eq!(view.key("L"), Some(Action::Input(second::LEVER)));
        assert_eq!(view.key("r"), Some(Action::Reset));
        assert_eq!(view.key("t"), Some(Action::Turn));
        assert_eq!(view.key("9"), None);
        assert_eq!(view.key("x"), None);
        assert_eq!(view.key("Shift"), None);
        // It has one start, so there is no next one to move on to.
        assert_eq!(view.key("f"), None);
        let view = View::new(&third::level());
        assert_eq!(view.key("f"), Some(Action::WatchNext));
        assert_eq!(view.key("k"), Some(Action::Input(third::KNOB)));
    }

    /// The counting vendors are the same cabinet: a slot over an escrow, a
    /// box with a lift back up from it, and a feeler in the globe's pipe
    /// with a rod to the box. The knob and the lever each have a rod to the
    /// escrow's foot, and a coin landing in the box works a run of two: to
    /// the bookkeeping, and on from it to the globe's gate. On No. 4 it
    /// works one more, back to the escrow's foot, for the next coin.
    #[test]
    fn the_counting_vendors_are_wired_as_their_tables_say() {
        for level in [second::level(), third::level(), fourth::level()] {
            let view = View::new(&level);
            let t = level.title;
            let wheels = level.machine.wheels.len();
            assert_eq!(
                (view.dials.len(), view.fed.clone()),
                (wheels, vec![false, true])
            );
            assert!(view.lifts && view.feels_empty);
            let rods = |from, to| {
                let rod = |r: &&Rod| (r.from, r.to) == (from, to);
                view.rods.iter().filter(rod).count()
            };
            assert_eq!(rods(EMPTY_PIN, pusher()), 1, "{t}");
            assert_eq!(rods(KNOB, FOOT_PIN), 1, "{t}");
            assert_eq!(rods(LEVER, FOOT_PIN), 1, "{t}");
            let (inn, out) = count_pins(wheels);
            assert_eq!((rods(trip(), inn), rods(out, GATE_PIN)), (1, 1), "{t}");
            let next = level.title.ends_with("4");
            assert_eq!(rods(trip(), FOOT_PIN), usize::from(next), "{t}");
            let room = view.tube.as_ref().map(|tube| tube.room);
            assert_eq!(room, Some(if next { fourth::ROOM } else { 1 }), "{t}");
            // The safeguard is the only pawl any of them has.
            let pawls: Vec<u8> = view.pawls.iter().map(|p| p.notch.at).collect();
            let safeguard = !level.title.ends_with("2");
            assert_eq!(pawls, if safeguard { vec![0] } else { vec![] });
        }
    }

    /// No. 2's TAKINGS is two drums, the tens on the left, and the carry is
    /// a rod from the one to the other that lights when the first comes
    /// round.
    #[test]
    fn the_carry_is_a_rod_from_one_drum_to_the_next() {
        let (mut view, mut session) = played_on(second::level(), 0, "C");
        let audio = Audio::default();
        let (ones, tens) = (drum_pin(2, 0), drum_pin(2, 1));
        assert!(tens.0 < ones.0);
        let carry = |view: &View| {
            let rod = |r: &&Rod| (r.from, r.to) == (ones, tens);
            view.rods.iter().find(rod).expect("a carry").glow
        };
        assert_eq!(carry(&view), 0.0);
        // From 89 the knob brings the first drum round.
        view.enqueue(session.press(second::KNOB));
        let mut lit = false;
        for _ in 0..900 {
            view.update(1.0 / 60.0, &audio, &session);
            lit |= carry(&view) > 0.0;
        }
        assert!(lit && view.settled());
        assert_eq!((view.dials[0].goal, view.dials[1].goal), (10.0, 9.0));
    }

    /// A coin put in while one waits never goes in: it is shown coming
    /// straight back, and the escrow holds what it held.
    #[test]
    fn a_second_coin_comes_straight_back_out_of_the_slot() {
        let (mut view, mut session) = played_on(second::level(), 0, "C");
        let audio = Audio::default();
        let slot = view.controls.iter().position(|c| c.kind == Kind::Slot);
        let slot = slot.expect("a slot");
        view.enqueue(session.press(second::COIN));
        let (mut back, mut went_in) = (false, false);
        for _ in 0..900 {
            view.update(1.0 / 60.0, &audio, &session);
            back |= view.controls[slot].back > 0.0;
            went_in |= view.controls[slot].at > 0.0;
        }
        assert!(back && !went_in && view.settled());
        assert_eq!(view.tube.as_ref().map(|t| t.holds.len()), Some(1));
        assert!(view.in_tray.is_empty());
    }

    /// From whichever start it is looked at, what is shown once the tape has
    /// been played is what the kernel holds there.
    #[test]
    fn the_counting_vendors_are_shown_as_the_kernel_holds_them() {
        let tapes = [
            "",
            "CL",
            "CKCK",
            "CKCKKKKL",
            "CKCKKKKKKCKKK",
            "KLCCKKKKKKKKKKK",
            "CKCKKKKKKKKKKKL",
            "CCKCKKK",
            "CCCKLCCKCCKLL",
        ];
        for level in [second::level(), third::level(), fourth::level()] {
            for start in 0..level.begins() {
                for tape in tapes {
                    let (view, session) = played_on(level.clone(), start, tape);
                    let at = format!("{}: {tape} from {start}", level.title);
                    let m = session.machine();
                    let tube = view.tube.as_ref().unwrap();
                    assert_eq!(tube.holds.len(), m.chutes[0].holds.len(), "{at}");
                    assert!(tube.holds.iter().all(|t| t.above < 0.5 && t.hidden == 0.0));
                    for (h, hopper) in m.hoppers.iter().enumerate() {
                        assert_eq!(view.in_globe[h], hopper.count, "{at}: {}", hopper.name);
                    }
                    for (dial, wheel) in view.dials.iter().zip(&m.wheels) {
                        let shown = dial.goal.rem_euclid(wheel.size as f32);
                        assert_eq!(shown, wheel.pos as f32, "{at}");
                    }
                    assert_eq!(view.verdicts, session.verdicts(), "{at}");
                    let cases: Vec<_> = (0..view.cases.len()).map(|i| session.cases(i)).collect();
                    assert_eq!(view.cases, cases, "{at}");
                }
            }
        }
        let (view, _) = played_on(third::level(), 4, "CKCKKKKKKCKKK");
        assert_eq!(view.cases[2], [true; 6]);
        let (view, _) = played_on(fourth::level(), 4, "CCKCKKK");
        assert_eq!(view.cases[3], [true; 6]);
    }

    /// A knob that lets a coin fall is seen to turn, and one that finds the
    /// escrow empty is seen to be refused.
    #[test]
    fn a_control_that_finds_the_escrow_dry_is_refused() {
        let (mut view, mut session) = played_on(second::level(), 0, "C");
        let audio = Audio::default();
        let knob = view.controls.iter().position(|c| c.kind == Kind::Knob);
        let knob = knob.expect("a knob");
        view.enqueue(session.press(second::KNOB));
        view.update(1.0 / 60.0, &audio, &session);
        assert!(view.controls[knob].goal > 0.0 && view.controls[knob].shake == 0.0);
        let turned = view.controls[knob].goal;
        for _ in 0..900 {
            view.update(1.0 / 60.0, &audio, &session);
        }
        view.enqueue(session.press(second::KNOB));
        view.update(1.0 / 60.0, &audio, &session);
        assert!(view.controls[knob].goal == turned && view.controls[knob].shake > 0.0);
    }

    /// The back of the sheet has the guarantee, then each kind of thing to
    /// do under a brief of its own, and a box for each start only where the
    /// tape is worked from them all.
    #[test]
    fn orders_of_a_kind_stand_together_on_the_sheet() {
        let level = second::level();
        let sheet = sheet(&level);
        assert_eq!(sheet.claims.len(), 1);
        let rows: Vec<usize> = sheet.tasks.iter().map(|t| t.rows.len()).collect();
        assert_eq!(rows, [1, 1]);
        assert!(sheet.tasks.iter().all(|t| t.cases.is_empty()));
        assert!(sheet.tasks[0].brief.contains("TAKINGS"));
        let level = third::level();
        let sheet = super::sheet(&level);
        assert_eq!((sheet.claims.len(), sheet.tasks.len()), (2, 1));
        assert_eq!(sheet.tasks[0].cases, ["0", "1", "2", "3", "4", "5"]);
        assert!(sheet.tasks[0].brief.contains(" F,"));
        // No. 4 has a run to make before its program.
        let level = fourth::level();
        let sheet = super::sheet(&level);
        let rows: Vec<usize> = sheet.tasks.iter().map(|t| t.rows.len()).collect();
        assert_eq!((sheet.claims.len(), rows), (2, vec![1, 1]));
        assert!(sheet.tasks[0].brief.contains("once") && sheet.tasks[0].cases.is_empty());
        assert_eq!(sheet.tasks[1].cases.len(), 6);
    }

    /// Two coins on an empty globe go round after each other at one turn of
    /// the knob: the rod from the box to the escrow's foot lights, each coin
    /// is seen up the lift, and the knob turns once.
    #[test]
    fn a_run_is_played_coin_by_coin_at_one_turn_of_the_knob() {
        let (mut view, mut session) = played_on(fourth::level(), 0, "CCKC");
        let audio = Audio::default();
        let knob = view.controls.iter().position(|c| c.kind == Kind::Knob);
        let knob = knob.expect("a knob");
        let turned = view.controls[knob].goal;
        let next = |r: &&Rod| (r.from, r.to) == (trip(), FOOT_PIN);
        view.enqueue(session.press(fourth::KNOB));
        let (mut lit, mut lifts, mut lifting) = (false, 0, false);
        for _ in 0..1800 {
            view.update(1.0 / 60.0, &audio, &session);
            lit |= view.rods.iter().find(next).expect("a rod").glow > 0.0;
            lifts += usize::from(!view.lifting.is_empty() && !lifting);
            lifting = !view.lifting.is_empty();
            let tube = view.tube.as_ref().unwrap();
            assert!(tube.holds.len() <= fourth::ROOM);
        }
        // From 2 the till passes a coin up at 3, 4 and 5, keeps one at 0,
        // and passes the last up at 1.
        assert!(lit && view.settled());
        assert_eq!(lifts, 4);
        assert_eq!(view.controls[knob].goal, turned + TAU / 4.0);
        assert_eq!(view.dials[0].goal, 7.0);
        assert_eq!(view.tube.as_ref().map(|t| t.holds.len()), Some(1));
    }

    #[test]
    fn what_comes_back_lands_in_the_tray_in_order() {
        // A coin refunded, a gumball, then the coin a sold-out globe sent
        // back up, refunded too.
        let (view, session) = played_on(second::level(), 0, "CLCKCKL");
        let kinds: Vec<Tok> = view
            .in_tray
            .iter()
            .map(|&t| match t {
                Tok::Ball(h, _) => Tok::Ball(h, 0),
                coin => coin,
            })
            .collect();
        let ball = Tok::Ball(second::GUMBALLS, 0);
        assert_eq!(kinds, [Tok::Coin, ball, Tok::Coin]);
        assert_eq!(view.verdicts, session.verdicts());
    }

    /// A coin the till passes up is in the escrow at once, as far as the
    /// kernel goes. It is shown going up the lift first.
    #[test]
    fn a_coin_passed_up_is_seen_up_the_lift_before_it_is_seen_in_the_tube() {
        let (mut view, mut session) = played_on(second::level(), 0, "CKC");
        let audio = Audio::default();
        view.enqueue(session.press(second::KNOB));
        let mut lifted = false;
        for _ in 0..900 {
            view.update(1.0 / 60.0, &audio, &session);
            let tube = view.tube.as_ref().unwrap();
            if !view.lifting.is_empty() {
                lifted = true;
                assert!(tube.holds.iter().all(|t| t.hidden > 0.0));
                // Nothing falls while it is on its way.
                assert!(view.falling.is_empty());
            }
        }
        assert!(lifted && view.settled());
        let tube = view.tube.as_ref().unwrap();
        assert!(tube.holds.len() == 1 && tube.holds[0].hidden == 0.0);
    }

    #[test]
    fn a_tray_that_could_overflow_is_cleared_a_row_at_a_time() {
        // Sixty coins handed straight back.
        let (view, _) = played_on(second::level(), 0, &"CL".repeat(60));
        assert!(view.in_tray.len() <= TRAY_ROOM as usize);
        assert!(view.in_tray.len() >= TRAY_ROW as usize);
    }

    #[test]
    fn the_ledger_stays_under_the_tray_and_on_the_stage() {
        assert!(LEDGER.1 >= TRAY.1 + TRAY.3 + 6.0);
        assert!(LEDGER.1 + 21.0 + TAPE.cap() + 4.0 <= crate::gfx::STAGE_H);
        assert!(LEDGER.0 + LEDGER_W <= crate::paper::PAPER.0);
        assert!(NOTE.width(&ledger_note(Some("5"))) <= LEDGER_W);
    }
}
