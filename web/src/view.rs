//! A machine as the player sees it. The kernel has already decided what
//! happened; this plays its events back at a pace the eye and ear can follow,
//! and draws whatever has been played so far.
//!
//! The machine is drawn cut away, so that what it is made of can be read off
//! it: a chute as a tube, the wheel that lets its tokens go as a feeder at
//! its foot, the wheel that chooses where they fall as a flap under that, and
//! every linkage as a rod from what works it to what it moves. A rod lights
//! when its linkage works.
//!
//! No machine is named here. Parts are found and laid out from the machine's
//! own table; the only thing taken on trust is an input's name, which picks
//! how its control is drawn, unless the table shows it to be a slot. But the
//! cabinet has room for two slots, one chute with one hopper under it, three
//! dials, and one feeler in the globe's pipe for whatever answers its giving
//! nothing, which is as much as any machine there is needs. The tests fail a
//! machine that needs more.
//!
//! A level whose tape is worked from several starts is shown from one of
//! them at a time. Which one is the session's to say; this draws the machine
//! it is handed, and the sheet has a box to pick each start by.

use std::collections::VecDeque;
use std::f32::consts::TAU;

use wm_kernel::{
    Dest, Dir, Effect, Event, Goal, HopperId, InputId, Level, Machine, Notch, Session, Trigger,
    Verdict, WheelId,
};

use crate::audio::{Audio, Sound};
use crate::font::ADVANCE;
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
const WHITE: Rgba = [1.0, 1.0, 1.0, 1.0];
const JAW: Rgba = rgb(0xf4efe2);
const SLUG: Rgba = rgb(0x9aa0a6);
const SLUG_DARK: Rgba = rgb(0x5d6166);
/// The inside of the cabinet, and a rod at rest and at work.
const WORKS: Rgba = rgb(0x191713);
const ROD: Rgba = rgb(0x66522a);
/// A rod worked by the player's own hand.
const ROD_HAND: Rgba = rgb(0x3d3d42);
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
const GLOBE: (f32, f32, f32) = (430.0, 104.0, 86.0);
const CABINET: (f32, f32, f32, f32) = (30.0, 214.0, 540.0, 400.0);
/// The opening in the cabinet's front that the works are seen through.
const WINDOW: (f32, f32, f32, f32) = (44.0, 228.0, 512.0, 372.0);
/// Where the globe's gate is, and the door its tokens come out of. A pipe
/// runs from one to the other.
const GATE: (f32, f32) = (GLOBE.0, 238.0);
const DOOR: (f32, f32) = (GLOBE.0, 568.0);
const PIPE_HALF: f32 = 15.0;
/// The feeler that tells when the globe was asked for a token and had none.
const EMPTY_PIN: (f32, f32) = (GATE.0 - PIPE_HALF - 14.0, GATE.1 + 22.0);

/// The first slot; each one more stands `SLOT_STEP` to its right.
const SLOT: (f32, f32) = (98.0, 262.0);
const SLOT_STEP: f32 = 66.0;
const SLOT_HALF: f32 = 26.0;
/// The chute's tube ends here, however much it holds, and its tokens rest
/// `TUBE_PITCH` apart. Its mouth can be no higher than `MOUTH_Y`.
const FOOT: (f32, f32) = (131.0, 438.0);
#[cfg(test)]
const MOUTH_Y: f32 = 298.0;
const TUBE_PITCH: f32 = 22.0;
const CHIP_R: f32 = 9.5;
/// The wheel that lets the tube's tokens go: its middle and its size.
const FEEDER: (f32, f32, f32) = (FOOT.0, 453.0, 12.0);
/// The feelers that tell what has left the tube: how far down they are and
/// how far to each side of the way down.
const FEELER_Y: f32 = 476.0;
const FEELER_DX: f32 = 28.0;
/// The feeler that tells when the tube has nothing to give.
const DRY_PIN: (f32, f32) = (FOOT.0 + 22.0, FOOT.1 - 8.0);
/// The flap: its pivot, how long its blade is and how far it leans.
const PIVOT: (f32, f32) = (FOOT.0, 524.0);
const BLADE: f32 = 34.0;
const LEAN: f32 = 0.62;
/// The box on the keeping side of the flap, for a hopper the chute feeds.
const TILL_BOX: (f32, f32, f32, f32) = (66.0, 550.0, 58.0, 42.0);
/// The pipe a box passes its tokens back up to the tube's mouth by.
const LIFT_X: f32 = 54.0;
/// The way to the tray on the other side of the flap, and the plate in it
/// that feels a token land.
const THROAT: ((f32, f32), (f32, f32)) = ((153.0, 540.0), (214.0, 600.0));
const PLATE: (f32, f32) = (192.0, 578.0);
/// Where wheels that are neither feeder nor flap are mounted.
const RACK: [(f32, f32); 3] = [(300.0, 312.0), (300.0, 426.0), (368.0, 532.0)];
const DIAL_R: f32 = 28.0;
/// How far outside the rim a pawl's pivot sits.
const PAWL_REACH: f32 = 11.0;
const KNOB: (f32, f32) = (505.0, 298.0);
const KNOB_R: f32 = 28.0;
const LEVER: (f32, f32) = (505.0, 498.0);

const TRAY: (f32, f32, f32, f32) = (70.0, 620.0, 440.0, 50.0);
const TRAY_R: f32 = 15.0;
/// How many small tokens one row of the tray has places for.
const TRAY_ROW: u32 = 20;
/// The two lines under the tray: what the player is out of pocket, and the
/// tape.
const LEDGER: (f32, f32) = (30.0, 680.0);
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
        let inside = |hw: f32, hh: f32| (x - self.x).abs() <= hw && (y - self.y).abs() <= hh;
        match self.kind {
            Kind::Slot => inside(SLOT_HALF + 4.0, SLOT_HALF + 8.0),
            Kind::Knob => (x - self.x).hypot(y - self.y) <= KNOB_R + 12.0,
            Kind::Lever => inside(22.0, 46.0),
        }
    }
}

/// What a wheel is to the machine, as far as its table shows, and so how it
/// is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Role {
    /// Its coming round lets a chute's token go.
    Feeder,
    /// Where it rests decides where a chute's token falls. At `keep` the
    /// token goes into the box; anywhere else, to the tray.
    Flap { keep: u8 },
    /// Anything else: a dial with figures on it.
    Dial,
}

struct Dial {
    name: &'static str,
    size: u8,
    role: Role,
    cx: f32,
    cy: f32,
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
    /// Whether it is an input that works it, and not the machine itself.
    hand: bool,
    /// Fades from 1 to 0 after one of them works.
    glow: f32,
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

/// One token waiting in a tube.
#[derive(Clone, Copy)]
struct Held {
    kind: usize,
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
    fn take(&mut self, kind: usize, hidden: f32) {
        let above = self.room.saturating_sub(self.holds.len() + 1) as f32 * TUBE_PITCH;
        self.holds.push_back(Held {
            kind,
            above,
            hidden,
        });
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
    /// box under the flap, and what it gives is drawn as the first kind of
    /// token.
    fed: Vec<bool>,
    /// Whether any hopper passes tokens back up into the chute.
    lifts: bool,
    /// The kinds of token the chute's feelers tell apart as one leaves.
    feelers: Vec<usize>,
    /// Whether anything feels the chute run dry, or a token land in the tray.
    feels_dry: bool,
    feels_tray: bool,
    /// Whether anything feels a hopper no chute feeds give nothing.
    feels_empty: bool,
    /// The machine's chute, if it has one.
    tube: Option<Tube>,
    /// How many tokens the tray has places for, and, where more than that
    /// could come out, how many are left in it when a control is next worked.
    tray_room: u32,
    tray_keeps: Option<usize>,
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
    /// progress from 0 to 1 and its kind.
    keeping: Vec<(f32, usize)>,
    /// Each token on its way from the box up the lift: its progress from 0
    /// to 1 and the kind it goes into the chute as.
    lifting: Vec<(f32, usize)>,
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

/// What each wheel is to this machine.
fn roles(machine: &Machine) -> Vec<Role> {
    let falls = |effects: &[Effect]| effects.iter().any(|e| matches!(e, Effect::Fall { .. }));
    let keeps = |effects: &[Effect]| {
        let kept = |e: &Effect| matches!(e, Effect::Fall { to, .. } if *to != Dest::Out);
        effects.iter().any(kept)
    };
    let feeder = machine.linkages.iter().find_map(|k| match k.trigger {
        Trigger::Wrap { wheel, .. } if falls(&k.effects) => Some(wheel),
        _ => None,
    });
    // The flap is the wheel whose pawls stand in the way of a fall. It is
    // set to keep wherever a fall into a box is let through.
    let guards = |wheel: usize| {
        let fall = machine.linkages.iter().filter(|k| falls(&k.effects));
        let mut pawls = fall.flat_map(|k| &k.pawls);
        pawls.any(|n| n.wheel.0 == wheel)
    };
    let keep = |wheel: usize| {
        let kept = machine.linkages.iter().filter(|k| keeps(&k.effects));
        let barred: Vec<u8> = kept
            .flat_map(|k| &k.pawls)
            .filter(|n| n.wheel.0 == wheel)
            .map(|n| n.at)
            .collect();
        (0..2).find(|at| !barred.contains(at)).unwrap_or(0)
    };
    let flap = (0..machine.wheels.len())
        .find(|&w| Some(WheelId(w)) != feeder && machine.wheels[w].size == 2 && guards(w));
    (0..machine.wheels.len())
        .map(|w| {
            if Some(WheelId(w)) == feeder {
                Role::Feeder
            } else if Some(w) == flap {
                Role::Flap { keep: keep(w) }
            } else {
                Role::Dial
            }
        })
        .collect()
}

/// Where the feeler for the `i`th of `n` kinds of token is.
fn feeler(i: usize, n: usize) -> (f32, f32) {
    let across = 2.0 * i as f32 - (n as f32 - 1.0);
    (FOOT.0 + across * FEELER_DX, FEELER_Y)
}

impl View {
    /// The level's machine as built.
    pub fn new(level: &Level) -> View {
        View::of(level, &level.machine)
    }

    /// One of the level's machines, as it stands before anything is done to
    /// it.
    pub fn of(level: &Level, machine: &Machine) -> View {
        let mut rack = RACK.iter();
        let dials: Vec<Dial> = machine
            .wheels
            .iter()
            .zip(roles(machine))
            .map(|(w, role)| {
                let (cx, cy) = match role {
                    Role::Feeder => (FEEDER.0, FEEDER.1),
                    Role::Flap { .. } => PIVOT,
                    // A machine with more dials than the rack has places
                    // fails the tests; it is not worth a panic on the stage.
                    Role::Dial => *rack.next().unwrap_or(&RACK[RACK.len() - 1]),
                };
                Dial {
                    name: w.name,
                    size: w.size,
                    role,
                    cx,
                    cy,
                    goal: w.pos as f32,
                    at: w.pos as f32,
                    glow: 0.0,
                }
            })
            .collect();

        let mut pawls: Vec<Pawl> = Vec::new();
        for &notch in machine.linkages.iter().flat_map(|k| &k.pawls) {
            if pawls.iter().all(|p| p.notch != notch) {
                pawls.push(Pawl { notch, flash: 0.0 });
            }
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
        let mut slot = 0;
        let controls: Vec<Control> = machine
            .inputs
            .iter()
            .enumerate()
            .map(|(i, &name)| {
                let kind = kind(i, name);
                let (x, y) = match kind {
                    Kind::Slot => {
                        slot += 1;
                        (SLOT.0 + SLOT_STEP * (slot - 1) as f32, SLOT.1)
                    }
                    Kind::Knob => KNOB,
                    Kind::Lever => LEVER,
                };
                Control {
                    input: InputId(i),
                    name,
                    kind,
                    x,
                    y,
                    chip: takes(i).unwrap_or(0),
                    at: 0.0,
                    goal: 0.0,
                    shake: 0.0,
                }
            })
            .collect();

        let effects = || machine.linkages.iter().flat_map(|k| &k.effects);
        let feeds = |h: usize| {
            let into = Dest::Hopper(HopperId(h));
            effects().any(|e| matches!(*e, Effect::Fall { to, .. } if to == into))
        };
        let fed: Vec<bool> = (0..machine.hoppers.len()).map(feeds).collect();
        let mut feelers: Vec<usize> = machine
            .linkages
            .iter()
            .filter_map(|k| match k.trigger {
                Trigger::Leaves { kind, .. } => Some(kind.0),
                _ => None,
            })
            .collect();
        feelers.sort_unstable();
        feelers.dedup();
        let triggered =
            |want: fn(&Trigger) -> bool| machine.linkages.iter().any(|k| want(&k.trigger));

        // A rod from whatever works each linkage to each thing it moves. A
        // slot stands over the tube's mouth and a fall needs no rod: what the
        // feeder lets go falls past the flap.
        let centre = |w: WheelId| (dials[w.0].cx, dials[w.0].cy);
        let from = |trigger: Trigger| match trigger {
            Trigger::Input(i) => Some((controls[i.0].x, controls[i.0].y)),
            Trigger::Wrap { wheel, .. } => Some(centre(wheel)),
            Trigger::Leaves { kind, .. } => {
                let i = feelers.iter().position(|&k| k == kind.0)?;
                Some(feeler(i, feelers.len()))
            }
            Trigger::Lands { at: Dest::Out } => Some(PLATE),
            Trigger::Lands { .. } => Some(box_mouth()),
            Trigger::Dry { .. } => Some(DRY_PIN),
            Trigger::Empty { hopper } if fed[hopper.0] => Some(box_mouth()),
            Trigger::Empty { .. } => Some(EMPTY_PIN),
        };
        let to = |effect: Effect| match effect {
            Effect::Nudge { wheel, .. } => Some(centre(wheel)),
            Effect::Release { hopper } if fed[hopper.0] => Some(box_mouth()),
            Effect::Release { .. } => Some(GATE),
            Effect::Pass { .. } => Some(lift_foot()),
            Effect::Insert { .. } | Effect::Fall { .. } => None,
        };
        let feels_empty = machine
            .linkages
            .iter()
            .any(|k| matches!(k.trigger, Trigger::Empty { hopper } if !fed[hopper.0]));
        let mut rods: Vec<Rod> = Vec::new();
        for (i, linkage) in machine.linkages.iter().enumerate() {
            let Some(from) = from(linkage.trigger) else {
                continue;
            };
            for to in linkage.effects.iter().filter_map(|&e| to(e)) {
                if to == from {
                    continue;
                }
                match rods.iter_mut().find(|r| r.from == from && r.to == to) {
                    Some(rod) if rod.linkages.contains(&i) => {}
                    Some(rod) => rod.linkages.push(i),
                    None => rods.push(Rod {
                        from,
                        to,
                        linkages: vec![i],
                        hand: matches!(linkage.trigger, Trigger::Input(_)),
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
                .map(|k| Held {
                    kind: k.0,
                    above: 0.0,
                    hidden: 0.0,
                })
                .collect(),
        });
        let holds: Vec<u32> = machine.hoppers.iter().map(|h| h.count).collect();
        // A machine with a chute can hand back more than it ever held: its
        // tray has two rows of small places and is cleared a row at a time.
        let (tray_room, tray_keeps) = match tube {
            Some(_) => (2 * TRAY_ROW, Some(TRAY_ROW as usize)),
            None => (holds.iter().sum(), None),
        };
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
            feelers,
            feels_dry: triggered(|t| matches!(t, Trigger::Dry { .. })),
            feels_tray: triggered(|t| matches!(t, Trigger::Lands { at: Dest::Out })),
            feels_empty,
            tube,
            tray_room,
            tray_keeps,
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
            if self.in_tray.len() > self.tray_room as usize {
                self.in_tray.drain(..TRAY_ROW as usize);
            }
        }
        for (t, _) in &mut self.keeping {
            *t += dt * pace / KEEP_SECS;
        }
        self.keeping.retain(|&(t, _)| t < 1.0);
        for (t, _) in &mut self.lifting {
            *t += dt * pace / LIFT_SECS;
        }
        self.lifting.retain(|&(t, _)| t < 1.0);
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
            Event::Worked { linkage } => {
                for rod in &mut self.rods {
                    if rod.linkages.contains(&linkage) {
                        rod.glow = 1.0;
                    }
                }
                0.0
            }
            Event::Insert { kind, .. } => {
                self.worked = true;
                if let Some(tube) = &mut self.tube {
                    tube.take(kind.0, 0.0);
                }
                0.0
            }
            Event::Pass {
                hopper,
                kind,
                remaining,
                ..
            } => {
                self.worked = true;
                if let Some(held) = self.in_globe.get_mut(hopper.0) {
                    *held = remaining;
                }
                // It is in the tube as far as the kernel goes, and is shown
                // there once it has been seen up the lift.
                if let Some(tube) = &mut self.tube {
                    tube.take(kind.0, 1.0);
                }
                self.lifting.push((0.0, kind.0));
                audio.play(Sound::Lift);
                LIFT_SECS
            }
            Event::Refused { .. } => {
                if let Some(i) = self.current {
                    self.controls[i].shake = 1.0;
                }
                audio.play(Sound::Blocked);
                0.25
            }
            Event::Fall { kind, to, .. } => {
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
            // A chute run dry is how a run of the feeder ends: not news. But
            // a control that found nothing to work on has been refused.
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
                    // A till gives from its box; the globe, down the pipe.
                    let (tok, from) = if self.fed[hopper.0] {
                        (Tok::Chip(0), box_mouth())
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
        for (i, dial) in self.dials.iter().enumerate() {
            match dial.role {
                Role::Feeder => self.draw_feeder(g, dial),
                Role::Flap { keep } => self.draw_flap(g, dial, keep),
                Role::Dial => self.draw_dial(g, i, dial),
            }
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
        // What feels the globe give nothing: a finger into the pipe.
        if self.feels_empty {
            let (ex, ey) = EMPTY_PIN;
            g.rect(ex, ey - 2.0, px - PIPE_HALF + 8.0 - ex, 4.0, STEEL);
        }
    }

    /// Every rod, dim at rest and bright for a moment after it has worked,
    /// with a bead running along it the way the push went.
    fn draw_rods(&self, g: &mut Gfx) {
        // The player's own rods lie under the machine's.
        for hand in [true, false] {
            for rod in self.rods.iter().filter(|r| r.hand == hand) {
                g.line(rod.from, rod.to, 3.0, if hand { ROD_HAND } else { ROD });
            }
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

    /// The chute and everything on the way down from it: the slots' funnel,
    /// the tube and what waits in it, the feelers, the throat to the tray,
    /// and the box of any hopper it feeds with the lift back up from it.
    fn draw_tube(&self, g: &mut Gfx) {
        let Some(tube) = &self.tube else {
            return;
        };
        let (x, bottom) = FOOT;
        let top = tube.top();

        // The lift, behind the rest.
        let fed = (0..self.fed.len()).find(|&h| self.fed[h]);
        let (bx, by, bw, bh) = TILL_BOX;
        if self.lifts {
            let (lx, ly) = lift_foot();
            g.rect(lx - 7.0, top - 18.0, 14.0, ly - top + 18.0, STEEL);
            g.rect(lx - 4.0, top - 15.0, 8.0, ly - top + 15.0, STEEL_DARK);
            g.rect(lx - 7.0, top - 18.0, x - lx + 7.0, 14.0, STEEL);
            g.rect(lx - 4.0, top - 15.0, x - lx + 4.0, 8.0, STEEL_DARK);
            g.rect(lx - 7.0, ly - 7.0, bx - lx + 9.0, 14.0, STEEL);
        }

        // The funnel from the slots to the mouth.
        for c in self.controls.iter().filter(|c| c.kind == Kind::Slot) {
            g.line((c.x, c.y + SLOT_HALF - 4.0), (x, top - 4.0), 12.0, STEEL);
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
            chip(g, x, y, CHIP_R, held.kind);
        }
        g.text(x + 22.0, top + 2.0, 1.5, HINT, tube.name);

        // What feels the tube run dry.
        if self.feels_dry {
            let (dx, dy) = DRY_PIN;
            g.rect(x + 10.0, dy - 2.0, dx - x - 10.0, 4.0, STEEL);
        }
        // What feels each kind of token as it leaves: a finger into the way
        // down, and a token of the kind it knows.
        for (i, &kind) in self.feelers.iter().enumerate() {
            let (fx, fy) = feeler(i, self.feelers.len());
            let reach = if fx < x { 9.0 } else { -9.0 };
            g.line((fx, fy), (x - reach, fy + 5.0), 3.0, STEEL);
            chip(g, fx, fy, 7.0, kind);
        }

        // The throat to the tray, and the plate in it.
        let (from, to) = THROAT;
        g.line(from, to, 26.0, STEEL_DARK);
        g.line(from, to, 18.0, GLASS);
        if self.feels_tray {
            let (px, py) = PLATE;
            g.line((px - 9.0, py + 9.0), (px + 9.0, py - 9.0), 5.0, BRASS);
        }

        if let Some(h) = fed {
            let centre = bx + bw / 2.0;
            g.rrect(bx, by, bw, bh, 6.0, STEEL_DARK);
            g.rect(bx + 6.0, by + 5.0, bw - 12.0, 3.0, STEEL);
            g.text_centred(centre, by + 11.0, 1.5, HINT, self.hoppers[h]);
            let held = self.in_globe[h].to_string();
            g.text_centred(centre, by + 24.0, 2.0, CREAM, &held);
        }
        let foot = tube.foot();
        let mouth = box_mouth();
        for &(t, kind) in &self.keeping {
            let ease = t * t * (3.0 - 2.0 * t);
            let cx = foot.0 + (mouth.0 - foot.0) * ease;
            let cy = foot.1 + (mouth.1 - foot.1) * ease;
            chip(g, cx, cy, CHIP_R * (1.0 - 0.3 * t), kind);
        }
        // Up the lift, then across to the mouth.
        let (lx, ly) = lift_foot();
        let (rise, across) = (ly - (top - 11.0), x - lx);
        for &(t, kind) in &self.lifting {
            let gone = t * (rise + across);
            let (cx, cy) = if gone < rise {
                (lx, ly - gone)
            } else {
                (lx + gone - rise, top - 11.0)
            };
            chip(g, cx, cy, 6.5, kind);
        }
    }

    /// The wheel at the tube's foot, which lets one token by for each time
    /// it comes round.
    fn draw_feeder(&self, g: &mut Gfx, dial: &Dial) {
        let (cx, cy, r) = FEEDER;
        g.circle(cx, cy, r + 2.0, STEEL_DARK);
        for arm in 0..2 {
            let turn = dial.at * TAU / (2.0 * dial.size as f32) + arm as f32 * TAU / 4.0;
            g.xf = Xf::pivot(cx, cy, turn);
            g.rrect(-r - 3.0, -3.5, 2.0 * r + 6.0, 7.0, 3.0, BRASS);
            g.xf = Xf::IDENTITY;
        }
        g.circle(cx, cy, 4.0, BRASS_DARK);
        let left = cx - r - 12.0 - Gfx::text_width(dial.name, 1.5);
        g.text(left, cy - 5.0, 1.5, CREAM, dial.name);
    }

    /// The flap under the feeder: a blade that leans over the way to the
    /// tray while it keeps, and over the box while it does not. Each place
    /// it can rest has its figure beside it.
    fn draw_flap(&self, g: &mut Gfx, dial: &Dial, keep: u8) {
        let (px, py) = PIVOT;
        // How far it is from where it keeps: 0 there, 1 at the other place.
        let place = dial.at.rem_euclid(2.0);
        let from_zero = 1.0 - (place - 1.0).abs();
        let away = if keep == 0 {
            from_zero
        } else {
            1.0 - from_zero
        };
        let side = |at: u8| if at == keep { 1.0 } else { -1.0 };

        g.rect(px - 3.0, py, 6.0, TILL_BOX.1 - py + 6.0, STEEL);
        g.xf = Xf::pivot(px, py, LEAN * (1.0 - 2.0 * away));
        g.rrect(-4.5, -BLADE, 9.0, BLADE + 4.5, 4.5, BRASS);
        g.xf = Xf::IDENTITY;
        g.circle(px, py, 6.0, BRASS_DARK);

        let resting = (dial.at - dial.at.round()).abs() < 0.2;
        for at in 0..2u8 {
            let here = resting && dial.at.round().rem_euclid(2.0) == at as f32;
            let colour = if here { CREAM } else { INK_SOFT };
            let x = px + side(at) * (BLADE * LEAN.sin() + 14.0);
            g.text_centred(x, py - BLADE - 4.0, 2.0, colour, &at.to_string());
        }
        let left = px - 30.0 - Gfx::text_width(dial.name, 1.5);
        g.text(left, py - 4.0, 1.5, CREAM, dial.name);
    }

    fn draw_dial(&self, g: &mut Gfx, index: usize, dial: &Dial) {
        let (cx, cy, r) = (dial.cx, dial.cy, DIAL_R);
        let places = dial.size as f32;
        let turn = -dial.at * TAU / places;

        g.text_centred(cx, cy - r - 30.0, 1.5, CREAM, dial.name);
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
            g.text_centred(0.0, -r + 5.0, 1.5, INK, &d.to_string());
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
            let left = x - Gfx::text_width(c.name, 1.5) / 2.0;
            g.text(left, y, 1.5, CREAM, c.name);
            g.rect(left, y + 12.0, 7.5, 1.5, CREAM);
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
                    let (rim, face) = chip_colours(c.chip);
                    g.circle(x, coin_y, 12.0, alpha(rim, 1.0 - t * t));
                    g.circle(x, coin_y, 9.0, alpha(face, 1.0 - t * t));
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

    /// Under the tray: how the player stands with the machine, and every
    /// input worked so far.
    fn draw_ledger(&self, g: &mut Gfx, session: &Session) {
        let (x, y) = LEDGER;
        let machine = session.machine();
        let money = machine.kinds[session.level().money.0];
        let pocket = session.out_of_pocket();
        let many = |n: u64| format!("{n} {money}{}", if n == 1 { "" } else { "S" });
        let (colour, standing) = match pocket {
            0 => (HINT, "POCKET: EVEN".to_string()),
            1.. => (
                CREAM,
                format!("POCKET: {} DOWN", many(pocket.unsigned_abs())),
            ),
            _ => (ALARM, format!("POCKET: {} UP", many(pocket.unsigned_abs()))),
        };
        g.text(x, y, 2.0, colour, &standing);
        let reset = match session.level().starts.get(session.watched()) {
            Some(start) => format!("{WATCH_KEY}: FROM {}   R: RESET", start.name),
            None => "R: RESET".to_string(),
        };
        g.text(
            x + LEDGER_W - Gfx::text_width(&reset, 1.5),
            y + 2.0,
            1.5,
            HINT,
            &reset,
        );

        let name = |i: &InputId| initial(machine.inputs[i.0]);
        let tape: String = session.tape().iter().map(name).collect();
        let cols = (LEDGER_W / (ADVANCE * 2.0)) as usize - 5;
        g.text(x, y + 20.0, 2.0, HINT, "TAPE");
        g.text(
            x + 5.0 * ADVANCE * 2.0,
            y + 20.0,
            2.0,
            CREAM,
            &clip(&tape, cols),
        );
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

/// Where a token goes into the box, and comes out of it.
fn box_mouth() -> (f32, f32) {
    (TILL_BOX.0 + TILL_BOX.2 / 2.0, TILL_BOX.1)
}

/// Where the lift takes a token from the box.
fn lift_foot() -> (f32, f32) {
    (LIFT_X, TILL_BOX.1 + TILL_BOX.3 / 2.0)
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
    let money = level.machine.kinds[level.money.0];
    let brief = |goal: &Goal| match *goal {
        Goal::Pull { input, .. } => {
            let input = level.machine.inputs[input.0];
            format!(
                "ORDERS. ONE WORKING OF THE {input} TO PAY EACH, AND NOT A {money} OUT OF POCKET:"
            )
        }
        Goal::Hold { wheel, .. } => {
            let wheel = level.machine.wheels[wheel.0].name;
            format!(
                "SET THE {wheel}. LEAVE IT READING EACH OF THESE, AND NOT A {money} OUT OF POCKET:"
            )
        }
        Goal::Program { wheel, .. } => {
            let wheel = level.machine.wheels[wheel.0].name;
            format!(
                "PROGRAM IT. ONE TAPE, WORKED FROM EVERY START BELOW AT ONCE, TO LEAVE THE {wheel} SO FROM ALL OF THEM, NOT A {money} OUT OF POCKET FROM ANY. PICK A START, OR PRESS {WATCH_KEY}, TO WATCH IT FROM THERE:"
            )
        }
        Goal::Read { wheel, .. } => {
            let wheel = level.machine.wheels[wheel.0].name;
            format!("SET THE {wheel}, WHICH NO CONTROL IS MEANT TO. LEAVE IT READING:")
        }
        Goal::Round { wheel } => {
            let wheel = level.machine.wheels[wheel.0].name;
            format!("COUNT WITH IT. SEND THE {wheel} ON FROM ITS LAST FIGURE:")
        }
        Goal::Always { wheel, .. } => {
            let wheel = level.machine.wheels[wheel.0].name;
            format!(
                "PROGRAM IT. ONE TAPE, WORKED FROM EVERY START BELOW AT ONCE, TO LEAVE THE {wheel} SO FROM ALL OF THEM. PICK A START, OR PRESS {WATCH_KEY}, TO WATCH IT FROM THERE:"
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
        heading: "OPERATOR'S MANUAL",
        title: level.title,
        text: &[],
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

fn initial(name: &str) -> char {
    name.chars().next().unwrap_or('?')
}

#[cfg(test)]
mod tests {
    use super::*;
    use wm_kernel::gumball1 as first;
    use wm_kernel::gumball13 as vendor;
    use wm_kernel::gumball2 as second;
    use wm_kernel::gumball3 as third;
    use wm_kernel::levels;

    fn views() -> Vec<View> {
        levels().iter().map(View::new).collect()
    }

    /// Play `tape` on No. 13 to the end and hand back the view and session.
    fn played(tape: &str) -> (View, Session) {
        played_on(vendor::level(), 0, tape)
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
            crate::paper::tests::check(&view.paper, level.title, rows, "CCCCCCKSCK");
        }
    }

    /// A character the face does not have is drawn as a solid block.
    #[test]
    fn the_face_has_every_character_the_stage_shows() {
        let block = crate::font::glyph('\u{1}');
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
                for c in text.chars().filter(|c| *c != ' ') {
                    assert!(crate::font::glyph(c) != block, "no {c:?} for {text}");
                }
            }
        }
    }

    #[test]
    fn each_wheel_is_drawn_as_what_the_table_makes_it() {
        let view = View::new(&vendor::level());
        let role = |w: WheelId| view.dials[w.0].role;
        assert_eq!(role(vendor::FEED), Role::Feeder);
        assert_eq!(role(vendor::FLAP), Role::Flap { keep: vendor::SHUT });
        assert_eq!(role(vendor::PAID), Role::Dial);
        assert_eq!(role(vendor::RUN), Role::Dial);
        // A machine with no chute has neither feeder nor flap.
        let mut level = vendor::level();
        level.machine.chutes.clear();
        level.machine.linkages.retain(|k| {
            let chute = |e: &Effect| {
                matches!(
                    e,
                    Effect::Fall { .. } | Effect::Insert { .. } | Effect::Pass { .. }
                )
            };
            let felt = matches!(k.trigger, Trigger::Leaves { .. } | Trigger::Dry { .. });
            !felt && !k.effects.iter().any(chute)
        });
        assert!(roles(&level.machine).iter().all(|&r| r == Role::Dial));
    }

    /// The view has a rack of three dials, one chute with a feeder, a flap
    /// and one box under it, two slots, a knob and a lever. A machine that
    /// needs more than that fails here rather than on the stage.
    #[test]
    fn every_machine_fits_the_cabinet() {
        for (view, level) in views().iter().zip(levels()) {
            let t = level.title;
            let m = &level.machine;
            let count =
                |role: fn(&Role) -> bool| view.dials.iter().filter(|d| role(&d.role)).count();
            assert!(count(|r| *r == Role::Dial) <= RACK.len(), "{t}: dials");
            assert!(m.chutes.len() <= 1, "{t}: one chute");
            assert!(
                view.fed.iter().filter(|&&fed| fed).count() <= 1,
                "{t}: one box"
            );
            assert!(view.feelers.len() <= 2, "{t}: two feelers");
            assert!(m.hoppers.len() <= 3, "{t}: three kinds of token");
            let kinds = |kind| view.controls.iter().filter(|c| c.kind == kind).count();
            assert!(kinds(Kind::Slot) <= 2 && kinds(Kind::Knob) <= 1 && kinds(Kind::Lever) <= 1);
            if let Some(tube) = &view.tube {
                // The mouth, and the lift's elbow over it, clear the slots.
                assert!(tube.top() >= MOUTH_Y, "{t}: the chute holds too much");
                assert!(tube.top() - 18.0 >= SLOT.1 + SLOT_HALF);
                let name = FOOT.0 + 22.0 + Gfx::text_width(tube.name, 1.5);
                let dials = view.dials.iter().filter(|d| d.role == Role::Dial);
                let left = dials
                    .map(|d| d.cx - DIAL_R - PAWL_REACH)
                    .fold(f32::MAX, f32::min);
                assert!(name <= left, "{t}: {} runs into a dial", tube.name);
            }
            for h in (0..m.hoppers.len()).filter(|&h| view.fed[h]) {
                let name = Gfx::text_width(m.hoppers[h].name, 1.5);
                assert!(name <= TILL_BOX.2 - 8.0, "{t}: {}", m.hoppers[h].name);
            }
        }
    }

    #[test]
    fn the_works_stay_inside_the_window_and_clear_of_each_other() {
        // Down the chute: foot, feeder, feelers, the flap's blade, the box.
        assert!(FEEDER.1 - FEEDER.2 >= FOOT.1);
        assert!(FEELER_Y - 7.0 >= FEEDER.1 + FEEDER.2);
        assert!(PIVOT.1 - BLADE * LEAN.cos() >= FEELER_Y + 7.0);
        assert!(TILL_BOX.1 >= PIVOT.1 + 6.0);
        assert!(inside(lift_foot(), WINDOW, 7.0));
        let (bx, by, bw, bh) = TILL_BOX;
        assert!(inside((bx, by), WINDOW, 0.0) && inside((bx + bw, by + bh), WINDOW, 0.0));
        // The box is on the keeping side of the flap and the throat on the
        // other, and the blade leans over neither.
        assert!(bx + bw <= PIVOT.0 && THROAT.0 .0 - 13.0 >= PIVOT.0);
        assert!(inside((SLOT.0, SLOT.1), WINDOW, SLOT_HALF));
        assert!(inside((SLOT.0 + SLOT_STEP, SLOT.1), WINDOW, SLOT_HALF));
        const { assert!(SLOT_STEP >= 2.0 * (SLOT_HALF + 4.0)) };

        let pipe = (GATE.0 - PIPE_HALF - 3.0, GATE.0 + PIPE_HALF + 3.0);
        let reach = DIAL_R + PAWL_REACH + 5.0;
        for (i, &(cx, cy)) in RACK.iter().enumerate() {
            assert!(inside((cx, cy), WINDOW, reach), "dial {i}");
            // Its name is over it, inside the window too.
            assert!(cy - DIAL_R - 30.0 >= WINDOW.1 + 4.0, "dial {i}");
            assert!(cx + reach <= pipe.0 || cx - reach >= pipe.1, "dial {i}");
            assert!(cx - reach >= FOOT.0 + FEELER_DX + 12.0, "dial {i}");
            for &(ox, oy) in &RACK[..i] {
                assert!((cx - ox).hypot(cy - oy) >= 2.0 * reach, "dial {i}");
            }
            assert!((cx - KNOB.0).hypot(cy - KNOB.1) >= reach + KNOB_R + 12.0);
            assert!((cx - LEVER.0).abs() >= reach + 22.0);
        }
        assert!(inside(KNOB, WINDOW, KNOB_R + 3.0) && KNOB.0 - KNOB_R - 12.0 >= pipe.1);
        assert!(inside(LEVER, WINDOW, 46.0) && LEVER.0 - 22.0 >= pipe.1);
        assert!(LEVER.1 - 46.0 >= KNOB.1 + KNOB_R + 24.0);
    }

    #[test]
    fn every_linkage_that_moves_something_has_a_rod() {
        for (view, level) in views().iter().zip(levels()) {
            let falls = |e: &Effect| matches!(e, Effect::Fall { .. } | Effect::Insert { .. });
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
            // No two rods lie along each other from the same pin.
            for (i, a) in view.rods.iter().enumerate() {
                for b in &view.rods[..i] {
                    assert!((a.from, a.to) != (b.from, b.to));
                }
            }
        }
    }

    #[test]
    fn a_rod_lights_when_its_linkage_works_and_no_other_does() {
        let level = vendor::level();
        let session = Session::new(level.clone());
        let mut view = View::new(&level);
        let audio = Audio::default();
        // The slug leaving the escrow: the rod from its feeler to the flap.
        let slug = Trigger::Leaves {
            chute: vendor::ESCROW,
            kind: vendor::A_SLUG,
        };
        let opens = |k: &wm_kernel::Linkage| {
            let flap =
                |e: &Effect| matches!(e, Effect::Nudge { wheel, .. } if *wheel == vendor::FLAP);
            k.trigger == slug && k.effects.iter().any(flap)
        };
        let linkage = level
            .machine
            .linkages
            .iter()
            .position(opens)
            .expect("a linkage");
        assert_eq!(view.play(Event::Worked { linkage }, &audio), 0.0);
        let lit: Vec<&Rod> = view.rods.iter().filter(|r| r.glow > 0.0).collect();
        assert_eq!(lit.len(), 1);
        assert_eq!((lit[0].from, lit[0].to), (feeler(1, 2), PIVOT));
        assert!(!lit[0].hand);
        for _ in 0..60 {
            view.update(1.0 / 60.0, &audio, &session);
        }
        assert!(view.rods.iter().all(|r| r.glow == 0.0));
        // The knob's rods are the player's own.
        let knob = view.controls.iter().find(|c| c.kind == Kind::Knob).unwrap();
        let from_knob = |r: &&Rod| r.from == (knob.x, knob.y);
        assert!(view.rods.iter().filter(from_knob).count() == 2);
        assert!(view.rods.iter().filter(from_knob).all(|r| r.hand));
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
        let mut views = views();
        // And a machine with no chute, whose tray holds all it has.
        let mut level = vendor::level();
        level.machine.chutes.clear();
        level.machine.linkages.clear();
        views.push(View::new(&level));
        for view in views {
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
        let view = View::new(&vendor::level());
        assert_eq!(view.key("c"), Some(Action::Input(vendor::COIN)));
        assert_eq!(view.key("S"), Some(Action::Input(vendor::SLUG)));
        assert_eq!(view.key(" "), Some(Action::Input(vendor::KNOB)));
        assert_eq!(view.key("L"), Some(Action::Input(vendor::LEVER)));
        assert_eq!(view.key("r"), Some(Action::Reset));
        assert_eq!(view.key("t"), Some(Action::Turn));
        assert_eq!(view.key("9"), None);
        assert_eq!(view.key("x"), None);
        assert_eq!(view.key("Shift"), None);
        // It has one start, so there is no next one to move on to.
        assert_eq!(view.key("f"), None);
        let view = View::new(&first::level());
        assert_eq!(view.key("f"), Some(Action::WatchNext));
        assert_eq!(view.key("k"), Some(Action::Input(first::KNOB)));
    }

    /// No. 1 is the least the cabinet can show: a slot over a tube that
    /// holds nothing for long, the box under it, and one dial.
    #[test]
    fn the_first_vendor_is_a_slot_a_box_and_a_dial() {
        let view = View::new(&first::level());
        assert!(view.dials.iter().all(|d| d.role == Role::Dial));
        assert_eq!((view.dials.len(), view.fed), (1, vec![false, true]));
        let kinds: Vec<Kind> = view.controls.iter().map(|c| c.kind).collect();
        assert!(kinds == [Kind::Slot, Kind::Knob, Kind::Lever]);
        assert!(!view.lifts && view.feelers.is_empty());
        // The dial has a pawl where the slot is stopped and one where the
        // knob and the lever are, and none at 1.
        let mut pawls: Vec<u8> = view.pawls.iter().map(|p| p.notch.at).collect();
        pawls.sort_unstable();
        assert_eq!(pawls, [0, first::FULL]);
    }

    /// From whichever start it is looked at, what is shown once the tape has
    /// been played is what the kernel holds there.
    #[test]
    fn the_first_vendor_is_shown_as_the_kernel_holds_it_from_every_start() {
        for start in 0..first::level().begins() {
            for tape in ["", "CK", "CKLL", "CCCCCCKKK", "LLLLLCKL", "KKLKKCKL"] {
                let (view, session) = played_on(first::level(), start, tape);
                let at = format!("{tape} from {start}");
                assert!(view.tube.as_ref().unwrap().holds.is_empty(), "{at}");
                for (h, hopper) in session.machine().hoppers.iter().enumerate() {
                    assert_eq!(view.in_globe[h], hopper.count, "{at}: {}", hopper.name);
                }
                let credit = session.machine().wheel(first::CREDIT);
                let shown = view.dials[0].goal.rem_euclid(credit.size as f32);
                assert_eq!(shown, credit.pos as f32, "{at}");
                assert_eq!(view.verdicts, session.verdicts(), "{at}");
                let cases: Vec<_> = (0..view.cases.len()).map(|i| session.cases(i)).collect();
                assert_eq!(view.cases, cases, "{at}");
                // Every coin the lever handed back is in the tray. A coin is
                // turned away at the slot only in the long tape, or when
                // the dial began full.
                let back = view.in_tray.iter().filter(|&&t| t == Tok::Chip(0)).count();
                let paid = tape.chars().filter(|&c| c == 'C').count();
                if paid <= 1 && start < usize::from(first::FULL) {
                    let pocket = paid as i64 - back as i64;
                    assert_eq!(pocket, session.out_of_pocket(), "{at}");
                }
            }
        }
        // The last order is ticked from wherever it is watched.
        let (view, session) = played_on(first::level(), 3, "LLLLLCKL");
        assert_eq!(view.verdicts[4], Verdict::Falsified);
        assert_eq!(view.cases[4], [true; 6]);
        assert_eq!(session.watched(), 3);
    }

    /// No. 2 and No. 3 are the same cabinet: a slot over an escrow that
    /// holds one coin, a box with a lift back up from it, one dial, and a
    /// feeler in the globe's pipe with a rod to the lift.
    #[test]
    fn the_counting_vendors_have_a_feeler_in_the_pipe_and_a_rod_to_the_lift() {
        for level in [second::level(), third::level()] {
            let view = View::new(&level);
            assert!(view.dials.iter().all(|d| d.role == Role::Dial));
            assert_eq!((view.dials.len(), view.fed.clone()), (1, vec![false, true]));
            assert!(view.lifts && view.feels_empty && !view.feels_dry);
            let rod = |r: &&Rod| (r.from, r.to) == (EMPTY_PIN, lift_foot());
            let rods: Vec<&Rod> = view.rods.iter().filter(rod).collect();
            assert_eq!(rods.len(), 1, "{}", level.title);
            assert!(!rods[0].hand);
            assert!(inside(EMPTY_PIN, WINDOW, 4.0));
            // The safeguard is the only pawl either has.
            let pawls: Vec<u8> = view.pawls.iter().map(|p| p.notch.at).collect();
            let safeguard = level.title.ends_with("3");
            assert_eq!(pawls, if safeguard { vec![0] } else { vec![] });
        }
        assert!(!View::new(&first::level()).feels_empty);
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
        ];
        for level in [second::level(), third::level()] {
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
                    let shown = view.dials[0].goal.rem_euclid(m.wheels[0].size as f32);
                    assert_eq!(shown, m.wheels[0].pos as f32, "{at}");
                    assert_eq!(view.verdicts, session.verdicts(), "{at}");
                    let cases: Vec<_> = (0..view.cases.len()).map(|i| session.cases(i)).collect();
                    assert_eq!(view.cases, cases, "{at}");
                }
            }
        }
        let (view, _) = played_on(third::level(), 4, "CKCKKKKKKCKKK");
        assert_eq!(view.cases[2], [true; 6]);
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
        let level = first::level();
        let sheet = sheet(&level);
        assert_eq!(sheet.claims.len(), 2);
        let rows: Vec<usize> = sheet.tasks.iter().map(|t| t.rows.len()).collect();
        assert_eq!(rows, [2, 1]);
        assert!(sheet.tasks[0].cases.is_empty());
        assert_eq!(sheet.tasks[1].cases, ["0", "1", "2", "3", "4", "5"]);
        assert!(sheet.tasks[0].brief.contains("CREDIT") && sheet.tasks[1].brief.contains(" F,"));
        let level = vendor::level();
        let sheet = super::sheet(&level);
        assert_eq!((sheet.claims.len(), sheet.tasks.len()), (3, 1));
        assert_eq!(sheet.tasks[0].rows.len(), 6);
        // The counting vendors reckon no money, and say nothing of any.
        let level = second::level();
        let sheet = super::sheet(&level);
        assert_eq!((sheet.claims.len(), sheet.tasks.len()), (1, 2));
        let level = third::level();
        let sheet = super::sheet(&level);
        assert_eq!((sheet.claims.len(), sheet.tasks.len()), (2, 1));
        assert_eq!(sheet.tasks[0].cases.len(), 6);
        assert!(!sheet.tasks[0].brief.contains("POCKET"));
    }

    #[test]
    fn a_machine_with_a_chute_has_a_slot_for_each_kind_of_token() {
        let (view, _) = played("");
        let at = |input| view.controls.iter().find(|c| c.input == input).unwrap();
        let (coin, slug) = (at(vendor::COIN), at(vendor::SLUG));
        assert!(coin.kind == Kind::Slot && slug.kind == Kind::Slot);
        assert_eq!((coin.chip, slug.chip), (0, 1));
        assert!(coin.x < slug.x && coin.y == slug.y);
        // Both stand over the tube they drop into.
        assert!(coin.x < FOOT.0 && slug.x > FOOT.0 && coin.y < view.tube.as_ref().unwrap().top());
        assert!(at(vendor::KNOB).kind == Kind::Knob && at(vendor::LEVER).kind == Kind::Lever);
    }

    #[test]
    fn what_is_shown_is_what_the_kernel_holds() {
        for tape in [
            "",
            "CSC",
            "CSCL",
            "SCSK",
            "SSSSSSC",
            "CKL",
            "CCCCKSCK",
            "SSSKCCSKCS",
        ] {
            let (view, session) = played(tape);
            let tube = view.tube.as_ref().unwrap();
            let shown: Vec<usize> = tube.holds.iter().map(|t| t.kind).collect();
            let escrow = session.machine().chute(vendor::ESCROW);
            let held: Vec<usize> = escrow.holds.iter().map(|k| k.0).collect();
            assert_eq!(shown, held, "{tape}");
            // Every token has come to rest where it can be seen.
            assert!(tube.holds.iter().all(|t| t.above < 0.5 && t.hidden == 0.0));
            for (h, hopper) in session.machine().hoppers.iter().enumerate() {
                assert_eq!(view.in_globe[h], hopper.count, "{tape}: {}", hopper.name);
            }
            for (dial, wheel) in view.dials.iter().zip(&session.machine().wheels) {
                let shown = dial.goal.rem_euclid(wheel.size as f32);
                assert_eq!(shown, wheel.pos as f32, "{tape}: {}", dial.name);
            }
            assert_eq!(view.verdicts, session.verdicts(), "{tape}");
        }
    }

    #[test]
    fn what_comes_back_lands_in_the_tray_in_order() {
        // Two coins back, a slug back, then a gumball.
        let (view, session) = played("SSSKCCSK");
        let kinds: Vec<Tok> = view
            .in_tray
            .iter()
            .map(|&t| match t {
                Tok::Ball(h, _) => Tok::Ball(h, 0),
                chip => chip,
            })
            .collect();
        let (coin, slug, ball) = (Tok::Chip(0), Tok::Chip(1), Tok::Ball(vendor::GUMBALLS, 0));
        assert_eq!(kinds, [slug, coin, coin, slug, ball]);
        assert_eq!(view.verdicts, session.verdicts());
        assert_eq!(view.verdicts[6], Verdict::Falsified);
    }

    /// A coin the till passes up is in the escrow at once, as far as the
    /// kernel goes. It is shown going up the lift first.
    #[test]
    fn a_coin_passed_up_is_seen_up_the_lift_before_it_is_seen_in_the_tube() {
        let (mut view, mut session) = played("CK");
        let audio = Audio::default();
        view.enqueue(session.press(vendor::LEVER));
        let mut lifted = false;
        for _ in 0..900 {
            view.update(1.0 / 60.0, &audio, &session);
            let tube = view.tube.as_ref().unwrap();
            if !view.lifting.is_empty() {
                lifted = true;
                assert!(tube.holds.iter().all(|t| t.hidden > 0.0));
                assert_eq!(view.in_globe[vendor::TILL.0], 0);
                // Nothing falls while it is on its way.
                assert!(view.falling.is_empty());
            }
        }
        assert!(lifted && view.settled());
        assert_eq!(view.in_tray, [Tok::Chip(0)]);
    }

    /// Six coins in the till and one behind a slug: eight coins back, in
    /// some hundred and forty events. All of them are shown, in a few
    /// seconds, and the order is only ticked when the last has landed.
    #[test]
    fn a_long_loop_is_played_through_briskly() {
        let (mut view, mut session) = played("CCCCCCKSC");
        let audio = Audio::default();
        view.enqueue(session.press(vendor::KNOB));
        let events = view.queue.len();
        assert!(events > 120, "{events}");
        let mut frames = 0;
        while !view.settled() {
            assert_eq!(view.verdicts[8], Verdict::Open);
            view.update(1.0 / 60.0, &audio, &session);
            frames += 1;
            assert!(frames < 12 * 60, "still playing after twelve seconds");
        }
        view.update(1.0 / 60.0, &audio, &session);
        assert_eq!(view.verdicts[8], Verdict::Falsified);
        let coins = view.in_tray.iter().filter(|&&t| t == Tok::Chip(0)).count();
        assert_eq!((coins, view.in_globe[vendor::TILL.0]), (8, 0));
    }

    #[test]
    fn a_tray_that_could_overflow_is_cleared_a_row_at_a_time() {
        // Sixty slugs handed straight back.
        let (view, _) = played(&"SL".repeat(60));
        assert!(view.in_tray.len() <= view.tray_room as usize);
        assert!(view.in_tray.len() >= TRAY_ROW as usize);
        // And fifty coins out of the till at one turn of the knob.
        let (view, _) = played(&format!("{}SCK", "CCCCCCK".repeat(8)));
        assert!(view.in_tray.len() <= view.tray_room as usize);
        assert!(view.in_tray.len() >= TRAY_ROW as usize);
    }

    #[test]
    fn the_ledger_stays_under_the_tray_and_on_the_stage() {
        assert!(LEDGER.1 >= TRAY.1 + TRAY.3 + 6.0);
        assert!(LEDGER.1 + 20.0 + 14.0 <= crate::gfx::STAGE_H);
        assert!(LEDGER.0 + LEDGER_W <= crate::paper::PAPER.0);
        let worst = Gfx::text_width("POCKET: 100 COINS DOWN", 2.0);
        assert!(worst + Gfx::text_width("  F: FROM 5   R: RESET", 1.5) <= LEDGER_W);
    }
}
