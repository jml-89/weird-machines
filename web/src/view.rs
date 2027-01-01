//! A machine as the player sees it. The kernel has already decided what
//! happened; this plays its events back at a pace the eye and ear can follow,
//! and draws whatever has been played so far.
//!
//! Nothing here is particular to one machine. Dials, pawls and controls are
//! laid out from the machine's own table; the only thing taken on trust is an
//! input's name, which picks how its control is drawn, unless the table shows
//! it to be a slot.

use std::collections::VecDeque;
use std::f32::consts::TAU;

use wm_kernel::{
    Cost, Dest, Effect, Event, Goal, HopperId, InputId, Level, Notch, Session, Trigger, Verdict,
};

use crate::audio::{Audio, Sound};
use crate::font::ADVANCE;
use crate::gfx::{alpha, rgb, Gfx, Rgba, Xf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Input(InputId),
    Reset,
    /// Put this machine, counted from 0, on the stage.
    Level(usize),
}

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
const HINT: Rgba = rgb(0x8a8170);
const STEEL: Rgba = rgb(0x47474a);
const STEEL_DARK: Rgba = rgb(0x242426);
const GLASS: Rgba = rgb(0x2b3536);
const GLASS_RIM: Rgba = rgb(0x4b585a);
const ALARM: Rgba = rgb(0xd8452f);
const GOOD: Rgba = rgb(0x3f7d4f);
const WHITE: Rgba = [1.0, 1.0, 1.0, 1.0];
const JAW: Rgba = rgb(0xf4efe2);
const SLUG: Rgba = rgb(0x9aa0a6);
const SLUG_DARK: Rgba = rgb(0x5d6166);
const BALLS: [Rgba; 6] = [
    rgb(0xe0483e),
    rgb(0xf2b632),
    rgb(0x3fa7d6),
    rgb(0x59b96a),
    rgb(0xf07fb0),
    rgb(0xf28c28),
];

// Where things are on the stage.
const MACHINE_X: f32 = 310.0;
const GLOBE: (f32, f32, f32) = (MACHINE_X, 160.0, 118.0);
/// The strip of the body the dials share, left edge and width.
const DIALS: (f32, f32) = (125.0, 370.0);
const DIAL_Y: f32 = 424.0;
const DIAL_MAX_R: f32 = 76.0;
/// How far outside the rim a pawl's pivot sits.
const PAWL_REACH: f32 = 40.0;
/// A wheel of this many places or fewer is drawn small, in a row of its own
/// above the others, which then sit lower and are capped smaller.
const SMALL_PLACES: u8 = 5;
const SMALL_Y: f32 = 340.0;
const SMALL_R: f32 = 22.0;
const SMALL_REACH: f32 = 12.0;
const LOW_DIAL_Y: f32 = 462.0;
const LOW_DIAL_MAX_R: f32 = 44.0;
/// With a chute on the body, the dials keep to the strip on its right.
const BESIDE_CHUTE: (f32, f32) = (252.0, 256.0);
/// The least room a small dial needs along its row, and how far apart the
/// rows are when there is more than one.
const SMALL_ROOM: f32 = 126.0;
const SMALL_PITCH: f32 = 82.0;
/// A chute's tube: its middle, its top, and how far apart tokens rest in it.
const TUBE: (f32, f32) = (142.0, 330.0);
const TUBE_PITCH: f32 = 24.0;
const CHIP_R: f32 = 10.0;
/// The box beside the tube's foot, for a hopper the chute feeds.
const TILL_BOX: (f32, f32, f32, f32) = (176.0, 442.0, 64.0, 46.0);
const KEEP_SECS: f32 = 0.3;
const CONTROL_Y: f32 = 552.0;
/// Where the slot is, if there is one; each one more moves them all left by
/// `SLOT_SHIFT` and stands `SLOT_STEP` to the right of the last.
const SLOT_X: f32 = 178.0;
const SLOT_SHIFT: f32 = 10.0;
const SLOT_STEP: f32 = 66.0;
const KNOB_X: f32 = 410.0;
const LEVER_X: f32 = 478.0;
const KNOB_R: f32 = 30.0;
const CHUTE: (f32, f32) = (MACHINE_X, 556.0);
const TRAY: (f32, f32, f32, f32) = (100.0, 636.0, 420.0, 50.0);
const TRAY_R: f32 = 15.0;
/// How many small tokens one row of the tray has places for.
const TRAY_ROW: u32 = 20;

/// How wide the line of keys under the machine may be.
const KEYS_ROOM: f32 = 2.0 * MACHINE_X - 40.0;

const PAPER: (f32, f32, f32, f32) = (590.0, 36.0, 654.0, 648.0);
const PAPER_PAD: f32 = 26.0;
const PAPER_X: f32 = PAPER.0 + PAPER_PAD;
const PAPER_INNER: f32 = PAPER.2 - 2.0 * PAPER_PAD;
/// The paper's text is set at the first of these sizes that fits: scale,
/// columns, line height.
const FACES: [(f32, usize, f32); 2] = [(2.0, 50, 20.0), (1.5, 66, 15.0)];
const PAPER_COLS: usize = FACES[0].1;
const LINE: f32 = FACES[0].2;
/// The ledger: a rule, one row of figures, two lines of tape.
const LEDGER_H: f32 = 84.0;
const TAPE_LINES: usize = 2;
/// The bottom row of the paper: reset on the left, the stamp beside it.
const FOOT_Y: f32 = PAPER.1 + 598.0;
const RESET: (f32, f32, f32, f32) = (PAPER_X, FOOT_Y, 132.0, 34.0);
const STAMP: (f32, f32, f32, f32) = (PAPER_X + 148.0, FOOT_Y, PAPER_INNER - 148.0, 34.0);
const TAB: (f32, f32) = (34.0, 30.0);

const FALL_SECS: f32 = 0.45;

fn tab_rect(i: usize, count: usize) -> (f32, f32, f32, f32) {
    let right = PAPER_X + PAPER_INNER;
    let x = right - (count - i) as f32 * (TAB.0 + 10.0) + 10.0;
    (x, PAPER.1 + PAPER_PAD - 6.0, TAB.0, TAB.1)
}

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
    /// What a slot takes: the place of its kind of token among the machine's.
    chip: usize,
    /// A knob's angle, eased towards `goal`. A lever's pull, and a coin's way
    /// into its slot, both fading from 1 to 0.
    at: f32,
    goal: f32,
    /// Fades from 1 to 0 after a pawl refuses this control.
    shake: f32,
}

impl Control {
    fn hit(&self, x: f32, y: f32) -> bool {
        let inside = |hw: f32, hh: f32| (x - self.x).abs() <= hw && (y - CONTROL_Y).abs() <= hh;
        match self.kind {
            Kind::Slot => inside(32.0, 36.0),
            Kind::Knob => (x - self.x).hypot(y - CONTROL_Y) <= KNOB_R + 12.0,
            Kind::Lever => inside(22.0, 46.0),
        }
    }
}

struct Dial {
    name: &'static str,
    size: u8,
    cx: f32,
    cy: f32,
    r: f32,
    /// How far outside the rim its pawls' pivots sit.
    reach: f32,
    /// The wheel's position counted in clicks without wrapping, so the drawn
    /// wheel turns the way the mechanism did.
    goal: f32,
    at: f32,
    /// Fades from 1 to 0 after the wheel wraps.
    glow: f32,
}

struct Pawl {
    notch: Notch,
    /// The initial of the input it locks.
    owner: char,
    /// Fades from 1 to 0 after it stops a linkage.
    flash: f32,
}

/// Something that came out of the machine, as it is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Tok {
    /// A token out of a hopper, and how many that hopper held once it had
    /// gone.
    Ball(HopperId, u32),
    /// A token of this kind, counted among the machine's kinds, that has
    /// been through a chute.
    Chip(usize),
}

/// A chute as it is drawn: a tube, with what has been shown going into it.
struct Tube {
    name: &'static str,
    room: usize,
    /// What waits, the first in first: its kind, and how far above its
    /// resting place it still is.
    holds: VecDeque<(usize, f32)>,
}

impl Tube {
    fn bottom(&self) -> f32 {
        TUBE.1 + self.room as f32 * TUBE_PITCH
    }

    /// Where the first token in rests, and where one leaves from.
    fn foot(&self) -> (f32, f32) {
        (TUBE.0, self.bottom() - TUBE_PITCH / 2.0)
    }
}

/// One line of the paper's fixed text.
struct Line {
    x: f32,
    y: f32,
    scale: f32,
    colour: Rgba,
    text: String,
}

pub struct View {
    index: usize,
    count: usize,
    dials: Vec<Dial>,
    pawls: Vec<Pawl>,
    controls: Vec<Control>,
    /// The control whose press is being played back.
    current: Option<usize>,
    /// What each hopper held to begin with, and its name.
    holds: Vec<u32>,
    hoppers: Vec<&'static str>,
    /// Whether a chute feeds each hopper. One that is fed is a till: it has a
    /// box beside the chute, and what it releases is drawn as the first kind
    /// of token.
    fed: Vec<bool>,
    /// The machine's chute, if it has one.
    tube: Option<Tube>,
    /// How many tokens the tray has places for, and, where more than that
    /// could come out, how many are left in it when a control is next worked.
    tray_room: u32,
    tray_keeps: Option<usize>,
    paper: Vec<Line>,
    /// Where each order's last line is, and the size it is set at.
    rows: Vec<Row>,
    ledger_y: f32,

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
    /// progress from 0 to 1 and its kind.
    keeping: Vec<(f32, usize)>,
    /// Each order's verdict, as far as has been played back.
    verdicts: Vec<Verdict>,
    /// Whether the control being played back has moved anything yet.
    worked: bool,
    /// Counts clicks, so that a fast cascade need not sound every one.
    ticks: u32,
    pace: f32,
    clock: f32,
}

/// Where one order sits on the paper.
struct Row {
    /// Its first line and its last.
    first_y: f32,
    y: f32,
    scale: f32,
    /// Where its text ends on that line.
    end: f32,
}

impl View {
    /// A view of `level`, which is number `index` of `count`.
    pub fn new(level: &Level, index: usize, count: usize) -> View {
        let machine = &level.machine;

        let strip = if machine.chutes.is_empty() {
            DIALS
        } else {
            BESIDE_CHUTE
        };
        let small = |size: u8| size <= SMALL_PLACES;
        let smalls = machine.wheels.iter().filter(|w| small(w.size)).count();
        let larges = machine.wheels.len() - smalls;
        // Small dials share one row above the large ones. With no large ones
        // they may have as many rows as they need.
        let per_row = if larges > 0 {
            smalls.max(1)
        } else {
            ((strip.1 / SMALL_ROOM) as usize).max(1)
        };
        let (cy, max_r) = if smalls == 0 {
            (DIAL_Y, DIAL_MAX_R)
        } else {
            (LOW_DIAL_Y, LOW_DIAL_MAX_R)
        };
        let room = strip.1 / larges.max(1) as f32;
        let r = (room / 2.0 - 36.0).min(max_r);
        // A dial and the pawls on its right, centred together in their room.
        let spare = room - (2.0 * r + 9.0 + PAWL_REACH + 9.0);
        let (mut large, mut little) = (0, 0);
        let dials = machine
            .wheels
            .iter()
            .map(|w| {
                let (cx, cy, r, reach) = if small(w.size) {
                    let (row, col) = (little / per_row, little % per_row);
                    little += 1;
                    let in_row = per_row.min(smalls - row * per_row);
                    let small_room = strip.1 / in_row as f32;
                    let cx = strip.0 + small_room * (col as f32 + 0.5) + 20.0;
                    let cy = SMALL_Y + row as f32 * SMALL_PITCH;
                    (cx, cy, SMALL_R, SMALL_REACH)
                } else {
                    large += 1;
                    let cx = strip.0 + room * (large - 1) as f32 + spare / 2.0 + 9.0 + r;
                    (cx, cy, r, PAWL_REACH)
                };
                Dial {
                    name: w.name,
                    size: w.size,
                    cx,
                    cy,
                    r,
                    reach,
                    goal: w.pos as f32,
                    at: w.pos as f32,
                    glow: 0.0,
                }
            })
            .collect();

        let mut pawls = Vec::new();
        for linkage in &machine.linkages {
            let owner = match linkage.trigger {
                Trigger::Input(input) => initial(machine.inputs[input.0]),
                _ => ' ',
            };
            pawls.extend(linkage.pawls.iter().map(|&notch| Pawl {
                notch,
                owner,
                flash: 0.0,
            }));
        }

        // An input that puts a token in a chute is a slot for that kind of
        // token, whatever it is called.
        let takes = |input: usize| {
            let worked = Trigger::Input(InputId(input));
            let mine = machine.linkages.iter().filter(|k| k.trigger == worked);
            mine.flat_map(|k| &k.effects).find_map(|e| match *e {
                Effect::Insert { kind, .. } => Some(kind.0),
                _ => None,
            })
        };
        let kind = |i: usize, name: &str| match name {
            _ if takes(i).is_some() => Kind::Slot,
            "COIN" => Kind::Slot,
            "KNOB" => Kind::Knob,
            _ => Kind::Lever,
        };
        let names = machine.inputs.iter().enumerate();
        let slots = names.clone().filter(|&(i, n)| kind(i, n) == Kind::Slot);
        let shift = SLOT_SHIFT * slots.count().saturating_sub(1) as f32;
        let mut slot = 0;
        let controls = names
            .map(|(i, &name)| {
                let kind = kind(i, name);
                let x = match kind {
                    Kind::Slot => {
                        slot += 1;
                        SLOT_X - shift + SLOT_STEP * (slot - 1) as f32
                    }
                    Kind::Knob => KNOB_X,
                    Kind::Lever => LEVER_X,
                };
                Control {
                    input: InputId(i),
                    name,
                    kind,
                    x,
                    chip: takes(i).unwrap_or(0),
                    at: 0.0,
                    goal: 0.0,
                    shake: 0.0,
                }
            })
            .collect();

        let feeds = |h: usize| {
            let into = Dest::Hopper(HopperId(h));
            let mut effects = machine.linkages.iter().flat_map(|k| &k.effects);
            effects.any(|e| matches!(*e, Effect::Fall { to, .. } if to == into))
        };
        let tube = machine.chutes.first().map(|c| Tube {
            name: c.name,
            room: c.room,
            holds: c.holds.iter().map(|k| (k.0, 0.0)).collect(),
        });
        let holds: Vec<u32> = machine.hoppers.iter().map(|h| h.count).collect();
        // A machine with a chute can hand back more than it ever held: its
        // tray has two rows of small places and is cleared a row at a time.
        let (tray_room, tray_keeps) = match tube {
            Some(_) => (2 * TRAY_ROW, Some(TRAY_ROW as usize)),
            None => (holds.iter().sum(), None),
        };
        let (paper, rows, ledger_y) = paper(level);
        View {
            index,
            count,
            dials,
            pawls,
            controls,
            current: None,
            in_globe: holds.clone(),
            holds,
            hoppers: machine.hoppers.iter().map(|h| h.name).collect(),
            fed: (0..machine.hoppers.len()).map(feeds).collect(),
            tube,
            tray_room,
            tray_keeps,
            keeping: Vec::new(),
            paper,
            rows,
            ledger_y,
            queue: VecDeque::new(),
            wait: 0.0,
            in_tray: Vec::new(),
            falling: VecDeque::new(),
            verdicts: vec![Verdict::Open; level.orders.len()],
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
        let inside = |(rx, ry, rw, rh): (f32, f32, f32, f32)| {
            x >= rx && x <= rx + rw && y >= ry && y <= ry + rh
        };
        if let Some(c) = self.controls.iter().find(|c| c.hit(x, y)) {
            Some(Action::Input(c.input))
        } else if inside(RESET) {
            Some(Action::Reset)
        } else {
            (0..self.count)
                .find(|&i| inside(tab_rect(i, self.count)))
                .map(Action::Level)
        }
    }

    /// What this key does: an input's initial works it, R resets, a digit
    /// picks a machine, and the space bar turns the knob.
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
        } else if c == 'R' {
            Some(Action::Reset)
        } else {
            let n = c.to_digit(10)? as usize;
            (1..=self.count).contains(&n).then(|| Action::Level(n - 1))
        }
    }

    pub fn update(&mut self, dt: f32, audio: &Audio, session: &Session) {
        self.clock += dt;

        // Catch up faster when the player is ahead of the playback.
        // A long cascade is watched for its shape, not click by click.
        let pace = match self.queue.len() {
            0..=6 => 1.0,
            7..=14 => 1.8,
            15..=40 => 3.5,
            41..=120 => 7.0,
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
        for c in &mut self.controls {
            fade(&mut c.shake, 0.3);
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
        }
        for (t, _) in &mut self.keeping {
            *t += dt * pace / KEEP_SECS;
        }
        self.keeping.retain(|&(t, _)| t < 1.0);
        if let Some(tube) = &mut self.tube {
            for (_, above) in &mut tube.holds {
                *above -= *above * ease(18.0);
            }
        }

        // Only pass judgement once everything the player did has been shown.
        let shown = self.queue.is_empty() && self.falling.is_empty() && self.keeping.is_empty();
        if shown && self.verdicts != session.verdicts() {
            let news = |want: fn(&Verdict) -> bool| {
                let fresh = self.verdicts.iter().zip(session.verdicts());
                fresh.filter(|(old, new)| old != new && want(new)).count() > 0
            };
            if news(|v| matches!(v, Verdict::Falsified { .. })) {
                audio.play(Sound::Falsified);
            } else if news(|v| matches!(v, Verdict::Upheld { .. })) {
                audio.play(Sound::Upheld);
            }
            self.verdicts = session.verdicts().to_vec();
        }
    }

    /// Show and sound one event; returns how long to dwell on it, in seconds.
    fn play(&mut self, event: Event, audio: &Audio) -> f32 {
        match event {
            Event::Input { input } => {
                self.worked = false;
                self.current = self.controls.iter().position(|c| c.input == input);
                if let Some(keeps) = self.tray_keeps {
                    let over = self.in_tray.len().saturating_sub(keeps);
                    self.in_tray.drain(..over);
                }
                match self.current.map(|i| &mut self.controls[i]) {
                    Some(c) if c.kind == Kind::Slot => {
                        c.at = 1.0;
                        audio.play(if c.chip == 0 {
                            Sound::Coin
                        } else {
                            Sound::Slug
                        });
                        0.16
                    }
                    _ => 0.0,
                }
            }
            Event::Insert { kind, .. } => {
                self.worked = true;
                if let Some(tube) = &mut self.tube {
                    // It comes in at the top and falls to the top of the pile.
                    let above = tube.room.saturating_sub(tube.holds.len() + 1);
                    tube.holds.push_back((kind.0, above as f32 * TUBE_PITCH));
                }
                0.0
            }
            Event::Refused { .. } => {
                if let Some(i) = self.current {
                    self.controls[i].shake = 1.0;
                }
                audio.play(Sound::Blocked);
                0.25
            }
            Event::Fall { kind, to, .. } => {
                self.worked = true;
                let Some(tube) = &mut self.tube else {
                    return 0.0;
                };
                tube.holds.pop_front();
                for (_, above) in &mut tube.holds {
                    *above += TUBE_PITCH;
                }
                match to {
                    Dest::Out => {
                        let foot = tube.foot();
                        self.falling.push_back((0.0, Tok::Chip(kind.0), foot));
                        audio.play(Sound::Drop);
                    }
                    Dest::Hopper(hopper) => {
                        if let Some(held) = self.in_globe.get_mut(hopper.0) {
                            *held += 1;
                        }
                        self.keeping.push((0.0, kind.0));
                        audio.play(Sound::Keep);
                    }
                }
                0.28
            }
            // A chute run dry is how a run of the feeder ends: not news.
            Event::Dry { .. } => 0.0,
            Event::Click { wheel, dir, .. } => {
                if let Some(d) = self.dials.get_mut(wheel.0) {
                    d.goal += match dir {
                        wm_kernel::Dir::Forward => 1.0,
                        wm_kernel::Dir::Back => -1.0,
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
                // A wheel of two places comes round at every full turn: that
                // is a crank doing its work, and no cause for alarm.
                if let Some(d) = self.dials.get_mut(wheel.0).filter(|d| d.size > 2) {
                    d.glow = 1.0;
                    audio.play(Sound::Wrap);
                }
                0.0
            }
            Event::Drop { hopper, remaining } => {
                self.worked = true;
                if let Some(held) = self.in_globe.get_mut(hopper.0) {
                    *held = remaining;
                    // A till gives from its box; the globe, down the chute.
                    let (tok, from) = if self.fed[hopper.0] {
                        let (x, y, w, h) = TILL_BOX;
                        (Tok::Chip(0), (x + w / 2.0, y + h / 2.0))
                    } else {
                        (Tok::Ball(hopper, remaining), CHUTE)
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
            Event::Blocked { notch } => {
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
        self.worked = true;
        if let Some(c) = self.current.map(|i| &mut self.controls[i]) {
            match c.kind {
                Kind::Knob => c.goal += TAU / 4.0,
                Kind::Lever => c.at = 1.0,
                Kind::Slot => {}
            }
        }
    }

    pub fn draw(&self, g: &mut Gfx, session: &Session) {
        g.rect(0.0, 0.0, crate::gfx::STAGE_W, crate::gfx::STAGE_H, BACKDROP);
        g.rect(60.0, 690.0, 500.0, 6.0, SHELF);
        let mut keys: Vec<String> = self
            .controls
            .iter()
            .map(|c| format!("{}: {}", initial(c.name), c.name))
            .collect();
        keys.push("R: RESET".to_string());
        g.text_centred(MACHINE_X, 702.0, 2.0, HINT, &key_line(&keys));

        self.draw_globe(g);
        self.draw_body(g);
        self.draw_tube(g);
        for (i, dial) in self.dials.iter().enumerate() {
            self.draw_dial(g, i, dial);
        }
        for control in &self.controls {
            self.draw_control(g, control);
        }
        self.draw_tray(g);
        self.draw_paper(g, session);
    }

    fn draw_globe(&self, g: &mut Gfx) {
        let (cx, cy, r) = GLOBE;
        g.rrect(cx - 30.0, cy - r - 14.0, 60.0, 22.0, 7.0, RED_DARK);
        g.circle(cx, cy, r + 4.0, GLASS_RIM);
        g.circle(cx, cy, r, GLASS);
        // Each hopper has a block of the pile to itself, the first at the
        // bottom, and gives from the top of its own block.
        let (pile, ball_r) = pile(self.holds.iter().sum(), r);
        let mut spots = pile.iter();
        for (h, &held) in self.holds.iter().enumerate() {
            for (i, (dx, dy)) in spots.by_ref().take(held as usize).enumerate() {
                if (i as u32) < self.in_globe[h] {
                    ball(g, cx + dx, cy + dy, ball_r, token(HopperId(h), i as u32));
                }
            }
        }
        // A little shine on the glass.
        g.circle(cx - 50.0, cy - 58.0, 25.0, alpha(WHITE, 0.07));
        g.circle(cx - 57.0, cy - 66.0, 10.0, alpha(WHITE, 0.12));
    }

    fn draw_body(&self, g: &mut Gfx) {
        g.rrect(MACHINE_X - 80.0, 274.0, 160.0, 32.0, 8.0, BRASS_DARK);
        g.rrect(MACHINE_X - 74.0, 278.0, 148.0, 10.0, 5.0, BRASS);
        g.rrect(MACHINE_X - 200.0, 298.0, 400.0, 302.0, 24.0, RED);
        g.rrect(MACHINE_X - 235.0, 596.0, 470.0, 24.0, 6.0, STEEL);

        let (cx, cy) = CHUTE;
        g.rrect(cx - 28.0, cy - 28.0, 56.0, 52.0, 8.0, STEEL_DARK);
        g.rect(cx - 22.0, cy - 22.0, 44.0, 3.0, STEEL);
    }

    /// The chute, what waits in it, and the box of any hopper it feeds.
    fn draw_tube(&self, g: &mut Gfx) {
        let Some(tube) = &self.tube else {
            return;
        };
        let (x, top) = TUBE;
        let bottom = tube.bottom();
        g.text_centred(x, top - 24.0, 1.5, CREAM, tube.name);
        g.rrect(
            x - 17.0,
            top - 6.0,
            34.0,
            bottom - top + 12.0,
            8.0,
            BRASS_DARK,
        );
        g.rect(x - 13.0, top - 2.0, 26.0, bottom - top + 4.0, GLASS);
        for (i, &(kind, above)) in tube.holds.iter().enumerate() {
            let y = bottom - TUBE_PITCH * (i as f32 + 0.5) - above;
            chip(g, x, y, CHIP_R, kind);
        }
        // The way out, under the foot.
        g.rect(x - 13.0, bottom + 6.0, 26.0, 8.0, STEEL_DARK);

        let (bx, by, bw, bh) = TILL_BOX;
        let centre = (bx + bw / 2.0, by + bh / 2.0);
        for h in (0..self.fed.len()).filter(|&h| self.fed[h]) {
            g.rrect(bx, by, bw, bh, 6.0, STEEL_DARK);
            g.rect(bx + 6.0, by + 5.0, bw - 12.0, 3.0, STEEL);
            g.text_centred(centre.0, by + 12.0, 1.5, HINT, self.hoppers[h]);
            let held = self.in_globe[h].to_string();
            g.text_centred(centre.0, by + 26.0, 2.0, CREAM, &held);
        }
        let foot = tube.foot();
        for &(t, kind) in &self.keeping {
            let ease = t * t * (3.0 - 2.0 * t);
            let cx = foot.0 + (centre.0 - foot.0) * ease;
            let cy = foot.1 + (by - 2.0 - foot.1) * ease;
            chip(g, cx, cy, CHIP_R * (1.0 - 0.4 * t), kind);
        }
    }

    fn draw_dial(&self, g: &mut Gfx, index: usize, dial: &Dial) {
        let (cx, cy, r) = (dial.cx, dial.cy, dial.r);
        let places = dial.size as f32;
        let turn = -dial.at * TAU / places;
        let face = Face::of(r);
        // How much smaller than a full-sized dial's the fittings are.
        let k = if face.small { 0.5 } else { 1.0 };

        if face.small {
            // No room above, with pawls all round: the name goes to the left.
            let left = cx - r - dial.reach - 12.0 - Gfx::text_width(dial.name, 1.5);
            g.text(left, cy - 5.0, 1.5, CREAM, dial.name);
        } else {
            g.text_centred(cx, cy - r - 38.0, 2.0, CREAM, dial.name);
        }
        g.circle(cx, cy, r + 9.0 * k, RED_DARK);
        if dial.glow > 0.0 {
            g.circle(cx, cy, r + 9.0 * k, alpha(ALARM, dial.glow));
        }
        g.circle(cx, cy, r + 5.0 * k, BRASS_DARK);
        g.circle(cx, cy, r, WHEEL);

        // The wheel's one notch. It sits a quarter turn on from the 0, so it
        // is at three o'clock exactly when 0 is under the pointer.
        g.xf = Xf::pivot(cx, cy, turn + TAU / 4.0);
        g.rect(-8.0 * k, -r - 1.0, 16.0 * k, 13.0 * k, INK);
        for d in 0..dial.size {
            g.xf = Xf::pivot(cx, cy, turn + d as f32 * TAU / places);
            g.text_centred(
                0.0,
                -r + face.digit_in,
                face.digit_scale,
                INK,
                &d.to_string(),
            );
            if let Some((tick_in, tick)) = face.tick {
                g.rect(-1.0, -r + tick_in, 2.0, tick, INK_SOFT);
            }
        }
        g.xf = Xf::IDENTITY;

        g.circle(cx, cy, r * 0.2, BRASS_DARK);
        g.circle(cx, cy, r * 0.08, INK);
        g.tri(
            (cx - 11.0 * k, cy - r - 18.0 * k),
            (cx + 11.0 * k, cy - r - 18.0 * k),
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
            let pivot = r + dial.reach;
            let tip = if seated { r - 10.0 * k } else { r + 6.0 * k };
            g.xf = Xf::pivot(cx, cy, angle);
            g.rect(-5.0 * k, -pivot, 10.0 * k, pivot - tip, colour);
            g.circle(0.0, -pivot, 9.0 * k, BRASS_DARK);
            g.xf = Xf::IDENTITY;
            if !face.small {
                let (px, py) = (cx + pivot * angle.sin(), cy - pivot * angle.cos());
                g.text_centred(px, py - 5.0, 1.5, CREAM, &pawl.owner.to_string());
            }
        }
    }

    fn draw_control(&self, g: &mut Gfx, c: &Control) {
        let y = CONTROL_Y;
        let wobble = (self.clock * 60.0).sin() * c.shake;
        match c.kind {
            Kind::Slot => {
                let (x, half) = (c.x + wobble * 3.0, 28.0);
                g.rrect(x - half, y - half, 56.0, 56.0, 8.0, BRASS_DARK);
                g.rrect(x - half + 4.0, y - half + 4.0, 48.0, 48.0, 6.0, BRASS);
                g.rect(x - 4.0, y - half + 10.0, 8.0, 36.0, STEEL_DARK);
                g.text_centred(c.x, y + half + 4.0, 1.5, CREAM, c.name);
                if c.at > 0.0 {
                    let t = 1.0 - c.at;
                    let coin_y = y - half - 34.0 + t * 58.0;
                    let (rim, face) = chip_colours(c.chip);
                    g.circle(x, coin_y, 13.0, alpha(rim, 1.0 - t * t));
                    g.circle(x, coin_y, 10.0, alpha(face, 1.0 - t * t));
                }
            }
            Kind::Knob => {
                let (x, r) = (KNOB_X, KNOB_R);
                g.circle(x, y, r + 3.0, BRASS_DARK);
                g.circle(x, y, r - 1.0, BRASS);
                g.xf = Xf::pivot(x, y, c.at + wobble * 0.18);
                g.rrect(-7.0, -r - 3.0, 14.0, 2.0 * r + 6.0, 6.0, STEEL_DARK);
                g.xf = Xf::IDENTITY;
                g.text_centred(x, y + r + 6.0, 1.5, CREAM, c.name);
            }
            Kind::Lever => {
                let x = LEVER_X;
                g.rrect(x - 9.0, y - 38.0, 18.0, 70.0, 9.0, STEEL_DARK);
                // Pulled down smartly, let back up slowly.
                let pull = c.at * c.at * (3.0 - 2.0 * c.at);
                let handle = y - 27.0 + pull * 48.0 + wobble * 3.0;
                g.rect(x - 3.0, y - 27.0, 6.0, handle - (y - 27.0), STEEL);
                g.circle(x, handle, 14.0, BRASS_DARK);
                g.circle(x, handle, 11.0, BRASS);
                g.text_centred(x, y + 36.0, 1.5, CREAM, c.name);
            }
        }
    }

    /// Where the `i`th token to land rests in the tray, and how big it is
    /// drawn. A machine that holds more than one row's worth gets two rows of
    /// smaller ones, so that what came out can still be read off in order.
    fn tray_slot(&self, i: u32) -> (f32, f32, f32) {
        let (x, y, w, h) = TRAY;
        let all = self.tray_room;
        let step = (w - 2.0 * TRAY_R - 16.0) / (all.max(2) - 1) as f32;
        if step >= 2.0 * TRAY_R {
            let bx = x + 8.0 + TRAY_R + i as f32 * step.min(40.0);
            return (bx, y + h / 2.0 + 1.0, TRAY_R);
        }
        let r = TRAY_R * 2.0 / 3.0;
        let per_row = TRAY_ROW;
        let (col, row) = (i % per_row, (i / per_row).min(1));
        let by = y + 4.0 + r + row as f32 * (h - 8.0 - 2.0 * r);
        (x + 8.0 + r + col as f32 * 2.0 * r, by, r)
    }

    fn draw_tray(&self, g: &mut Gfx) {
        let (x, y, w, h) = TRAY;
        g.rrect(x, y, w, h, 12.0, STEEL_DARK);
        // A token keeps the colour it had in the pile.
        let draw = |g: &mut Gfx, tok: Tok, x: f32, y: f32, r: f32| match tok {
            Tok::Ball(hopper, left) => ball(g, x, y, r, token(hopper, left)),
            Tok::Chip(kind) => chip(g, x, y, r, kind),
        };
        for (n, &tok) in self.in_tray.iter().enumerate() {
            let (bx, by, r) = self.tray_slot(n as u32);
            draw(g, tok, bx, by, r);
        }
        for (k, &(t, tok, (cx, cy))) in self.falling.iter().enumerate() {
            let n = (self.in_tray.len() + k) as u32;
            let (tx, ty, r) = self.tray_slot(n);
            let drop = (t * 1.5).min(1.0);
            let bx = cx + (tx - cx) * t;
            let by = cy + (ty - cy) * drop * drop;
            draw(g, tok, bx, by, r);
        }
    }

    fn draw_paper(&self, g: &mut Gfx, session: &Session) {
        let (px, py, pw, ph) = PAPER;
        let (x, inner) = (PAPER_X, PAPER_INNER);

        g.rrect(px + 6.0, py + 8.0, pw, ph, 10.0, alpha(rgb(0x000000), 0.35));
        g.rrect(px, py, pw, ph, 10.0, CREAM);
        for line in &self.paper {
            g.text(line.x, line.y, line.scale, line.colour, &line.text);
        }

        // One tab for each machine; the one on the stage is inked in.
        for i in 0..self.count {
            let (tx, ty, tw, th) = tab_rect(i, self.count);
            let (fill, ink) = if i == self.index {
                (INK, CREAM)
            } else {
                (WHEEL, INK_SOFT)
            };
            g.rrect(tx, ty, tw, th, 6.0, fill);
            g.text_centred(tx + tw / 2.0, ty + 8.0, 2.0, ink, &(i + 1).to_string());
        }

        // Where there is more than one order, each has a box to tick, and
        // beside it the shortest program found for it so far.
        let name = |i: &InputId| initial(session.machine().inputs[i.0]);
        for (i, row) in self.rows.iter().enumerate() {
            let side = 4.0 * row.scale;
            let (bx, by) = (x, row.first_y + 1.5 * row.scale);
            g.rect(bx, by, side, side, INK);
            let done = matches!(self.verdicts[i], Verdict::Falsified { .. });
            let fill = if done { ALARM } else { CREAM };
            g.rect(bx + 1.0, by + 1.0, side - 2.0, side - 2.0, fill);
            // A program proved on an earlier attempt is shown at once; one
            // proved on this attempt, when the machine has been seen to do it.
            let shown = done || self.verdicts[i] == session.verdict(i);
            if let Some(proof) = session.proof(i).filter(|_| shown) {
                let room = ((x + inner - row.end) / (ADVANCE * row.scale)) as usize;
                let text = clip(&proof.iter().map(name).collect::<String>(), room.max(3) - 2);
                let left = x + inner - Gfx::text_width(&text, row.scale);
                g.text(left, row.y, row.scale, ALARM, &text);
            }
        }

        // The ledger: what this attempt has cost so far.
        let mut y = self.ledger_y;
        g.rect(x, y, inner, 2.0, INK_SOFT);
        y += 14.0;
        let machine = session.machine();
        let cost = session.level().orders[0].goal.cost();
        let spent = match cost {
            Cost::Worked(input) => {
                format!(
                    "{}S SPENT  {}",
                    machine.inputs[input.0],
                    session.spent(cost)
                )
            }
            Cost::Kept { kind, .. } => {
                format!("{}S KEPT  {}", machine.kinds[kind.0], session.spent(cost))
            }
        };
        let out = |h: usize| self.holds[h] - self.in_globe[h];
        let (scale, tally) = match self.holds.len() {
            1 => (2.0, format!("GUMBALLS OUT  {} / {}", out(0), self.holds[0])),
            n => {
                // A hopper that is fed has no stock to run down: say what
                // it holds.
                let each = |h| match self.fed[h] {
                    true => format!("{} {}", self.hoppers[h], self.in_globe[h]),
                    false => format!("{} {}/{}", self.hoppers[h], out(h), self.holds[h]),
                };
                (1.5, (0..n).map(each).collect::<Vec<_>>().join("   "))
            }
        };
        g.text(x, y, scale, INK, &spent);
        g.text(
            x + inner - Gfx::text_width(&tally, scale),
            y,
            scale,
            INK,
            &tally,
        );
        y += 26.0;
        let tape: Vec<char> = "TAPE "
            .chars()
            .chain(session.tape().iter().map(name))
            .collect();
        // Keep the newest lines.
        let lines: Vec<&[char]> = tape.chunks(PAPER_COLS).collect();
        for line in lines.iter().skip(lines.len().saturating_sub(TAPE_LINES)) {
            let text: String = line.iter().collect();
            g.text(x, y, 2.0, INK, &text);
            y += LINE;
        }

        let orders = self.verdicts.len();
        let stamp = match self.verdicts[0] {
            _ if orders > 1 => {
                let done = (0..orders).filter(|&i| session.proof(i).is_some()).count();
                let colour = if done == orders { ALARM } else { INK_SOFT };
                (done > 0).then(|| (colour, format!("{done} OF {orders} DONE")))
            }
            Verdict::Open => None,
            Verdict::Falsified { cost } => Some((
                ALARM,
                format!(
                    "BROKEN: {} GUMBALLS FOR {}",
                    self.holds[0],
                    coin_count(cost)
                ),
            )),
            Verdict::Upheld { cost } => {
                Some((GOOD, format!("HOLDS: {}, AS PROMISED", coin_count(cost))))
            }
        };
        if let Some((colour, text)) = stamp {
            let (sx, sy, sw, sh) = STAMP;
            g.rrect(sx, sy, sw, sh, 6.0, colour);
            g.text_centred(sx + sw / 2.0, sy + 10.0, 2.0, CREAM, &text);
        }

        let (rx, ry, rw, rh) = RESET;
        g.rrect(rx, ry, rw, rh, 6.0, INK);
        g.text_centred(rx + rw / 2.0, ry + 10.0, 2.0, CREAM, "RESET (R)");
    }
}

/// How a dial of radius `r` is figured: how big its digits are and how far in
/// from the rim, and where its ticks run, if it has room for any.
struct Face {
    small: bool,
    digit_scale: f32,
    digit_in: f32,
    /// How far in the ticks start, and how long they are.
    tick: Option<(f32, f32)>,
}

impl Face {
    fn of(r: f32) -> Face {
        let face = |small, digit_scale, digit_in, tick| Face {
            small,
            digit_scale,
            digit_in,
            tick,
        };
        if r > 66.0 {
            face(false, 3.0, 16.0, Some((44.0, 7.0)))
        } else if r > 50.0 {
            face(false, 2.0, 15.0, Some((36.0, 7.0)))
        } else if r > 30.0 {
            face(false, 2.0, 11.0, Some((28.0, 5.0)))
        } else {
            face(true, 1.5, 5.0, None)
        }
    }

    /// How far in from the rim the figures and ticks reach.
    #[cfg(test)]
    fn depth(&self) -> f32 {
        match self.tick {
            Some((tick_in, tick)) => tick_in + tick,
            None => self.digit_in + crate::font::ROWS as f32 * self.digit_scale,
        }
    }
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

/// The rim and the face of a token of this kind: the first kind is a coin,
/// and anything else is a slug.
fn chip_colours(kind: usize) -> (Rgba, Rgba) {
    match kind {
        0 => (BRASS_DARK, BRASS),
        _ => (SLUG_DARK, SLUG),
    }
}

/// A flat token. A slug is a washer: it has a hole in it.
fn chip(g: &mut Gfx, x: f32, y: f32, r: f32, kind: usize) {
    let (rim, face) = chip_colours(kind);
    g.circle(x, y, r, rim);
    g.circle(x, y, r * 0.76, face);
    if kind == 0 {
        g.circle(x - r * 0.28, y - r * 0.3, r * 0.2, alpha(WHITE, 0.4));
    } else {
        g.circle(x, y, r * 0.3, STEEL_DARK);
    }
}

/// `text`, or as much of its end as fits in `cols` after a mark that some
/// was left off.
fn clip(text: &str, cols: usize) -> String {
    if text.len() <= cols {
        text.to_string()
    } else {
        format!("..{}", &text[text.len() - cols.saturating_sub(2)..])
    }
}

/// The paper's fixed text for this level, a row for each order if there is
/// more than one, and where the ledger starts under it all.
fn paper(level: &Level) -> (Vec<Line>, Vec<Row>, f32) {
    let last = FACES.len() - 1;
    for (i, &face) in FACES.iter().enumerate() {
        let (lines, rows, y) = set(level, face);
        if i == last || y + LEDGER_H <= FOOT_Y - 10.0 {
            return (lines, rows, y);
        }
    }
    unreachable!("there is always a last face")
}

fn put(lines: &mut Vec<Line>, x: f32, y: f32, scale: f32, colour: Rgba, text: &str) {
    lines.push(Line {
        x,
        y,
        scale,
        colour,
        text: text.to_string(),
    });
}

/// The paper set at one size.
fn set(level: &Level, (scale, cols, line): (f32, usize, f32)) -> (Vec<Line>, Vec<Row>, f32) {
    let mut lines = Vec::new();
    let mut rows = Vec::new();
    let mut y = PAPER.1 + PAPER_PAD;
    let x = PAPER_X;
    let gap = line * 0.4;

    put(&mut lines, x, y, 3.0, INK, "OPERATOR'S MANUAL");
    y += 32.0;
    put(&mut lines, x, y, 2.0, INK_SOFT, level.title);
    y += 24.0;
    for paragraph in level.manual {
        y += gap;
        for text in wrap(paragraph, cols) {
            put(&mut lines, x, y, scale, INK, &text);
            y += line;
        }
    }
    y += gap * 1.5;

    // With one order there is nothing to tick: the stamp says how it went.
    let many = level.orders.len() > 1;
    let indent = if many { 7.0 * scale } else { 0.0 };
    let cols = cols - (indent / (ADVANCE * scale)).ceil() as usize;
    let order = |lines: &mut Vec<Line>, rows: &mut Vec<Row>, y: &mut f32, text: &str| {
        let first_y = *y;
        let mut end = x + indent;
        for text in wrap(text, cols) {
            end = x + indent + Gfx::text_width(&text, scale);
            put(lines, x + indent, *y, scale, INK, &text);
            *y += line;
        }
        if many {
            rows.push(Row {
                first_y,
                y: *y - line,
                scale,
                end,
            });
        }
    };

    let is_pull = |o: &&wm_kernel::Order| matches!(o.goal, Goal::Pull { .. });
    let claims = level.orders.iter().take_while(|o| !is_pull(o)).count();
    if claims > 0 {
        put(&mut lines, x, y, scale, ALARM, "GUARANTEE");
        y += line + 2.0;
        for o in &level.orders[..claims] {
            order(&mut lines, &mut rows, &mut y, o.text);
        }
        y += gap * 0.75;
        put(&mut lines, x, y, scale, ALARM, "PROVE IT WRONG.");
        y += line;
    }
    if let Some(Goal::Pull {
        input, cost, under, ..
    }) = level.orders.get(claims).map(|o| &o.goal)
    {
        y += gap * 1.5;
        let machine = &level.machine;
        let input = machine.inputs[input.0];
        let heading = match *cost {
            Cost::Worked(cost) => {
                let cost = machine.inputs[cost.0];
                format!("ORDERS. ONE PULL OF THE {input}, UNDER {under} {cost}S FROM A RESET:")
            }
            Cost::Kept { kind, .. } => {
                let kind = machine.kinds[kind.0];
                let few = match under {
                    1 => format!("NO {kind}"),
                    n => format!("UNDER {n} {kind}S"),
                };
                format!("ORDERS. ONE WORKING OF THE {input}, {few} KEPT SINCE A RESET:")
            }
        };
        for text in wrap(&heading, cols) {
            put(&mut lines, x, y, scale, ALARM, &text);
            y += line;
        }
        y += 2.0;
        for o in &level.orders[claims..] {
            order(&mut lines, &mut rows, &mut y, o.text);
        }
    }
    y += 16.0;
    (lines, rows, y)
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

/// The keys, set as far apart as the stage to the left of the paper allows.
fn key_line(keys: &[String]) -> String {
    let fits = |line: &String| Gfx::text_width(line, 2.0) <= KEYS_ROOM;
    let spaced = |gap: usize| keys.join(&" ".repeat(gap));
    (2..=4).rev().map(spaced).find(fits).unwrap_or(spaced(1))
}

fn initial(name: &str) -> char {
    name.chars().next().unwrap_or('?')
}

fn coin_count(n: u32) -> String {
    if n == 1 {
        "1 COIN".to_string()
    } else {
        format!("{n} COINS")
    }
}

/// Break `text` at spaces into lines of at most `cols` characters.
fn wrap(text: &str, cols: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        if !line.is_empty() && line.len() + 1 + word.len() > cols {
            lines.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use wm_kernel::{gumball, gumball11, levels};

    fn views() -> Vec<View> {
        let levels = levels();
        levels
            .iter()
            .enumerate()
            .map(|(i, level)| View::new(level, i, levels.len()))
            .collect()
    }

    #[test]
    fn wrap_breaks_at_spaces_and_keeps_every_word() {
        let lines = wrap("EACH COIN ADVANCES THE CREDIT WHEEL ONE PLACE.", 32);
        assert_eq!(lines, ["EACH COIN ADVANCES THE CREDIT", "WHEEL ONE PLACE."]);
    }

    #[test]
    fn every_manual_fits_its_paper() {
        for (view, level) in views().iter().zip(levels()) {
            for line in &view.paper {
                let width = Gfx::text_width(&line.text, line.scale);
                assert!(width <= PAPER_INNER, "{}: {}", level.title, line.text);
            }
            let room = FOOT_Y - 10.0;
            assert!(
                view.ledger_y + LEDGER_H <= room,
                "{}: {} past {}",
                level.title,
                view.ledger_y + LEDGER_H,
                room
            );
        }
    }

    #[test]
    fn the_title_clears_the_tabs() {
        let count = levels().len();
        let title = PAPER_X + Gfx::text_width("OPERATOR'S MANUAL", 3.0);
        assert!(title < tab_rect(0, count).0);
        let (x, _, w, _) = tab_rect(count - 1, count);
        assert_eq!(x + w, PAPER_X + PAPER_INNER);
    }

    #[test]
    fn dials_and_their_pawls_stay_on_the_body() {
        let right = MACHINE_X + 200.0;
        for view in views() {
            // A chute and the box at its foot have the left of the body.
            let left = match view.tube {
                Some(_) => TILL_BOX.0 + TILL_BOX.2,
                None => MACHINE_X - 200.0,
            };
            let mut rows: Vec<f32> = view.dials.iter().map(|d| d.cy).collect();
            rows.sort_by(f32::total_cmp);
            rows.dedup();
            // Along each row, no dial runs into the one before it.
            for row in rows {
                let mut edge = left;
                for dial in view.dials.iter().filter(|d| d.cy == row) {
                    let small = Face::of(dial.r).small;
                    // A small dial has pawls all round and its name on its
                    // left; a large one has them on its right alone.
                    let (before, after) = if small {
                        let name = Gfx::text_width(dial.name, 1.5) + 12.0;
                        (dial.r + dial.reach + 5.0 + name, dial.r + dial.reach + 5.0)
                    } else {
                        (dial.r + 9.0, dial.r + dial.reach + 9.0)
                    };
                    assert!(dial.cx - before >= edge, "{} overlaps", dial.name);
                    edge = dial.cx + after;
                }
                assert!(edge <= right);
            }
            // And the rows keep clear of each other, the body's top and the
            // controls under them.
            let reach = |d: &Dial| d.r + d.reach + 5.0;
            let smalls = || view.dials.iter().filter(|d| Face::of(d.r).small);
            let larges = || view.dials.iter().filter(|d| !Face::of(d.r).small);
            for d in smalls() {
                assert!(d.cy - reach(d) >= 298.0, "{} is off the top", d.name);
                assert!(d.cy + reach(d) <= CONTROL_Y - KNOB_R - 3.0, "{}", d.name);
                let clear = |o: &Dial| o.cy == d.cy || (o.cy - d.cy).abs() >= reach(o) + reach(d);
                assert!(smalls().all(clear), "{} is under another", d.name);
            }
            for d in larges() {
                let top = d.cy - d.r - 38.0;
                assert!(smalls().all(|s| s.cy + reach(s) <= top), "{}", d.name);
                assert!(d.cy + d.r + 9.0 <= CONTROL_Y - KNOB_R - 3.0, "{}", d.name);
            }
        }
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
        for view in views() {
            let slots: Vec<_> = (0..view.tray_room).map(|i| view.tray_slot(i)).collect();
            let (x, y, w, h) = TRAY;
            for (i, &(bx, by, r)) in slots.iter().enumerate() {
                assert!(bx - r >= x && bx + r <= x + w && by - r >= y && by + r <= y + h);
                for &(ox, oy, _) in &slots[..i] {
                    assert!((bx - ox).hypot(by - oy) >= 2.0 * r - 0.01);
                }
            }
        }
    }

    #[test]
    fn controls_are_where_they_are_drawn() {
        let [first, second, ..] = &views()[..] else {
            panic!("two machines")
        };
        assert_eq!(
            first.hit(SLOT_X, CONTROL_Y),
            Some(Action::Input(gumball::COIN))
        );
        assert_eq!(
            first.hit(KNOB_X, CONTROL_Y),
            Some(Action::Input(gumball::KNOB))
        );
        assert_eq!(first.hit(LEVER_X, CONTROL_Y), None);
        assert_eq!(
            second.hit(LEVER_X, CONTROL_Y),
            Some(Action::Input(gumball11::LEVER))
        );
        assert_eq!(
            first.hit(RESET.0 + 10.0, RESET.1 + 10.0),
            Some(Action::Reset)
        );
        let (x, y, ..) = tab_rect(1, levels().len());
        assert_eq!(first.hit(x + 10.0, y + 10.0), Some(Action::Level(1)));
        assert_eq!(first.hit(GLOBE.0, GLOBE.1), None);
    }

    /// The view has one place for a knob and one for a lever, room for two
    /// slots and one chute with one box at its foot, works inputs by their
    /// initials and has three colours of token. A machine that needs more than
    /// that fails here rather than on the stage.
    #[test]
    fn every_control_can_be_reached_and_no_two_collide() {
        for (view, level) in views().iter().zip(levels()) {
            let t = level.title;
            assert!(
                level.machine.hoppers.len() <= 3,
                "{t}: three kinds of token"
            );
            assert!(level.machine.chutes.len() <= 1, "{t}: one chute");
            let fed = view.fed.iter().filter(|&&fed| fed).count();
            assert!(fed <= 1, "{t}: one box at the chute's foot");
            let count = |kind| view.controls.iter().filter(|c| c.kind == kind).count();
            assert!(count(Kind::Slot) <= 2 && count(Kind::Knob) <= 1 && count(Kind::Lever) <= 1);
            for c in &view.controls {
                let own = Some(Action::Input(c.input));
                // A slot is pressed anywhere on its plate.
                let reach = if c.kind == Kind::Slot { 28.0 } else { 0.0 };
                for dx in [-reach, 0.0, reach] {
                    let hit = view.hit(c.x + dx, CONTROL_Y);
                    assert_eq!(hit, own, "{t}: {} is covered", c.name);
                }
                let key = initial(c.name);
                assert!(
                    key != 'R' && !key.is_ascii_digit(),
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
        }
    }

    /// A dial's figures and ticks are a fixed depth in from the rim, so a dial
    /// squeezed too small runs them into its hub.
    #[test]
    fn every_dial_has_room_for_its_figures() {
        for view in views() {
            for dial in &view.dials {
                let depth = Face::of(dial.r).depth();
                assert!(dial.r - depth > dial.r * 0.2, "{} is too small", dial.name);
            }
        }
    }

    #[test]
    fn the_line_of_keys_stays_on_the_stage() {
        for view in views() {
            let mut keys: Vec<String> = view
                .controls
                .iter()
                .map(|c| format!("{}: {}", initial(c.name), c.name))
                .collect();
            keys.push("R: RESET".to_string());
            let line = key_line(&keys);
            assert!(Gfx::text_width(&line, 2.0) <= KEYS_ROOM, "{line}");
            assert!(keys.iter().all(|k| line.contains(k.as_str())));
        }
    }

    #[test]
    fn keys_follow_the_machine() {
        let [first, second, ..] = &views()[..] else {
            panic!("two machines")
        };
        assert_eq!(first.key("c"), Some(Action::Input(gumball::COIN)));
        assert_eq!(first.key(" "), Some(Action::Input(gumball::KNOB)));
        assert_eq!(first.key("l"), None);
        assert_eq!(second.key("L"), Some(Action::Input(gumball11::LEVER)));
        assert_eq!(second.key("r"), Some(Action::Reset));
        assert_eq!(second.key("1"), Some(Action::Level(0)));
        assert_eq!(second.key("3"), Some(Action::Level(2)));
        assert_eq!(second.key("9"), None);
        assert_eq!(second.key("Shift"), None);
    }

    #[test]
    fn a_handful_falls_one_gumball_at_a_time() {
        let mut session = Session::new(gumball11::level());
        let mut view = View::new(session.level(), 1, 2);
        let audio = Audio::default();
        for c in "CKCL".chars() {
            let Some(Action::Input(input)) = view.key(&c.to_string()) else {
                panic!("an input key")
            };
            view.enqueue(session.press(input));
        }
        let mut most_in_flight = 0;
        for _ in 0..2000 {
            view.update(0.01, &audio, &session);
            most_in_flight = most_in_flight.max(view.falling.len());
        }
        assert!(most_in_flight > 1);
        assert_eq!((view.in_globe[0], view.in_tray.len()), (6, 6));
        assert_eq!(view.dials[1].goal, 0.0);
    }

    /// One coin and one pull on No. 12: some two hundred and forty events. All of
    /// them are shown, in a few seconds, and only the last is judged.
    #[test]
    fn a_long_cascade_is_played_through_briskly() {
        use wm_kernel::gumball12::{self, GUMBALLS, JAWBREAKERS, TILL};
        let mut session = Session::new(gumball12::level());
        let mut view = View::new(session.level(), 2, 3);
        let audio = Audio::default();
        view.enqueue(session.press(gumball12::COIN));
        view.enqueue(session.press(gumball12::LEVER));
        assert!(view.queue.len() > 200);
        let mut frames = 0;
        while !view.queue.is_empty() || !view.falling.is_empty() {
            assert_eq!(view.verdicts[0], Verdict::Open);
            view.update(1.0 / 60.0, &audio, &session);
            frames += 1;
            assert!(frames < 12 * 60, "still playing after twelve seconds");
        }
        view.update(1.0 / 60.0, &audio, &session);
        assert_eq!(view.verdicts[0], Verdict::Falsified { cost: 1 });
        let from = |t: &&Tok, h| matches!(t, Tok::Ball(hopper, _) if *hopper == h);
        let out = |h: HopperId| view.in_tray.iter().filter(|t| from(t, h)).count();
        assert_eq!((out(GUMBALLS), out(JAWBREAKERS), out(TILL)), (1, 9, 9));
        // The wheels are shown where the kernel left them.
        for (dial, wheel) in view.dials.iter().zip(&session.machine().wheels) {
            let shown = dial.goal.rem_euclid(wheel.size as f32);
            assert_eq!(shown, wheel.pos as f32, "{}", dial.name);
        }
    }

    /// Play `tape` on No. 13 to the end and hand back the view and session.
    fn vendor_13(tape: &str) -> (View, Session) {
        use wm_kernel::gumball13;
        let mut session = Session::new(gumball13::level());
        let mut view = View::new(session.level(), 3, 4);
        let audio = Audio::default();
        for c in tape.chars() {
            let Some(Action::Input(input)) = view.key(&c.to_string()) else {
                panic!("an input key")
            };
            view.enqueue(session.press(input));
            for _ in 0..600 {
                view.update(1.0 / 60.0, &audio, &session);
            }
            assert!(view.queue.is_empty() && view.falling.is_empty() && view.keeping.is_empty());
        }
        (view, session)
    }

    #[test]
    fn a_machine_with_a_chute_has_a_slot_for_each_kind_of_token() {
        use wm_kernel::gumball13::{COIN, KNOB, LEVER, SLUG};
        let (view, _) = vendor_13("");
        let at = |input| view.controls.iter().find(|c| c.input == input).unwrap();
        assert!(at(COIN).kind == Kind::Slot && at(SLUG).kind == Kind::Slot);
        assert_eq!((at(COIN).chip, at(SLUG).chip), (0, 1));
        assert!(at(COIN).x < at(SLUG).x);
        // The slots keep clear of each other and of the chute the gumballs
        // come down.
        assert!(at(SLUG).x - at(COIN).x >= 2.0 * 32.0);
        assert!(at(SLUG).x + 28.0 <= CHUTE.0 - 28.0);
        assert!(at(KNOB).kind == Kind::Knob && at(LEVER).kind == Kind::Lever);
        assert_eq!(view.key("s"), Some(Action::Input(SLUG)));
    }

    #[test]
    fn the_tube_and_its_box_stay_on_the_body_and_off_the_dials() {
        let (view, _) = vendor_13("");
        let tube = view.tube.as_ref().expect("a chute");
        let name = Gfx::text_width(tube.name, 1.5) / 2.0;
        assert!(TUBE.0 - name.max(17.0) >= MACHINE_X - 200.0);
        assert!(TUBE.1 - 24.0 >= 298.0);
        // The foot, its way out and the box all end above the slots.
        let slots = CONTROL_Y - 28.0;
        assert!(tube.bottom() + 14.0 <= slots && TILL_BOX.1 + TILL_BOX.3 <= slots);
        assert!(TUBE.0 + 17.0 <= TILL_BOX.0);
        assert!(TILL_BOX.0 + TILL_BOX.2 <= BESIDE_CHUTE.0);
        let name = Gfx::text_width(view.hoppers[1], 1.5);
        assert!(name <= TILL_BOX.2 - 8.0);
    }

    #[test]
    fn what_is_shown_in_the_tube_is_what_the_kernel_holds() {
        use wm_kernel::gumball13::ESCROW;
        for tape in ["", "CSC", "CSCL", "SCSK", "SSSSSSC", "SCSKCSCSCKCS"] {
            let (view, session) = vendor_13(tape);
            let shown: Vec<usize> = view
                .tube
                .as_ref()
                .unwrap()
                .holds
                .iter()
                .map(|t| t.0)
                .collect();
            let held: Vec<usize> = session
                .machine()
                .chute(ESCROW)
                .holds
                .iter()
                .map(|k| k.0)
                .collect();
            assert_eq!(shown, held, "{tape}");
            // Every token has come to rest.
            assert!(view.tube.as_ref().unwrap().holds.iter().all(|t| t.1 < 0.5));
            for (h, hopper) in session.machine().hoppers.iter().enumerate() {
                assert_eq!(view.in_globe[h], hopper.count, "{tape}: {}", hopper.name);
            }
            for (dial, wheel) in view.dials.iter().zip(&session.machine().wheels) {
                let shown = dial.goal.rem_euclid(wheel.size as f32);
                assert_eq!(shown, wheel.pos as f32, "{tape}: {}", dial.name);
            }
        }
    }

    #[test]
    fn what_comes_back_lands_in_the_tray_in_order() {
        use wm_kernel::gumball13::GUMBALLS;
        // A coin back, a gumball, two coins back, a gumball; then the lever
        // has the till pay out a slug as a coin.
        let (view, session) = vendor_13("SCSKCSCSCK");
        let ball = Tok::Ball(GUMBALLS, 0);
        let kinds: Vec<Tok> = view
            .in_tray
            .iter()
            .map(|&t| {
                if let Tok::Ball(h, _) = t {
                    Tok::Ball(h, 0)
                } else {
                    t
                }
            })
            .collect();
        let (coin, _slug) = (Tok::Chip(0), Tok::Chip(1));
        assert_eq!(kinds, [coin, coin, ball, coin, coin, ball]);
        assert_eq!(view.verdicts, session.verdicts());
        assert!(matches!(view.verdicts[5], Verdict::Falsified { cost: 0 }));

        let (view, _) = vendor_13("SCKL");
        assert_eq!(view.in_tray, [coin, coin]);
        assert_eq!(view.in_globe[1], 0);
    }

    #[test]
    fn a_tray_that_could_overflow_is_cleared_a_row_at_a_time() {
        // Sixty slugs handed straight back.
        let (view, _) = vendor_13(&"SL".repeat(60));
        assert!(view.in_tray.len() <= view.tray_room as usize);
        assert!(view.in_tray.len() >= TRAY_ROW as usize);
    }

    #[test]
    fn an_order_keeps_its_row_and_its_program_has_room() {
        let level = wm_kernel::gumball13::level();
        let view = View::new(&level, 3, 4);
        assert_eq!(view.rows.len(), level.orders.len());
        for (row, order) in view.rows.iter().zip(&level.orders) {
            let room = PAPER_X + PAPER_INNER - row.end;
            let program = Gfx::text_width("  SCSKCSCSCK", row.scale);
            assert!(room >= program, "{}", order.text);
        }

        let level = wm_kernel::gumball12::level();
        let view = View::new(&level, 2, 3);
        assert_eq!(view.rows.len(), level.orders.len());
        for (row, order) in view.rows.iter().zip(&level.orders) {
            assert!(row.first_y <= row.y, "{}", order.text);
            // Room beside the text for at least a short program.
            let room = PAPER_X + PAPER_INNER - row.end;
            assert!(
                room >= Gfx::text_width("  CKKKKKKL", row.scale),
                "{}",
                order.text
            );
        }
        assert_eq!(clip("CKKL", 8), "CKKL");
        assert_eq!(clip("CKKKKKKKKKLL", 8), "..KKKKLL");
    }
}
