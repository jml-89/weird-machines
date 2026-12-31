//! A machine as the player sees it. The kernel has already decided what
//! happened; this plays its events back at a pace the eye and ear can follow,
//! and draws whatever has been played so far.
//!
//! Nothing here is particular to one machine. Dials, pawls and controls are
//! laid out from the machine's own table; the only thing taken on trust is an
//! input's name, which picks how its control is drawn.

use std::collections::VecDeque;
use std::f32::consts::TAU;

use wm_kernel::{Event, HopperId, InputId, Level, Notch, Session, Trigger, Verdict};

use crate::audio::{Audio, Sound};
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
const CONTROL_Y: f32 = 552.0;
const SLOT_X: f32 = 178.0;
const KNOB_X: f32 = 410.0;
const LEVER_X: f32 = 478.0;
const KNOB_R: f32 = 30.0;
const CHUTE: (f32, f32) = (MACHINE_X, 556.0);
const TRAY: (f32, f32, f32, f32) = (100.0, 636.0, 420.0, 50.0);
const TRAY_R: f32 = 15.0;

const PAPER: (f32, f32, f32, f32) = (590.0, 36.0, 654.0, 648.0);
const PAPER_PAD: f32 = 26.0;
const PAPER_X: f32 = PAPER.0 + PAPER_PAD;
const PAPER_INNER: f32 = PAPER.2 - 2.0 * PAPER_PAD;
const PAPER_COLS: usize = 50;
const LINE: f32 = 20.0;
/// The ledger: a rule, one row of figures, two lines of tape.
#[cfg(test)]
const LEDGER_H: f32 = 84.0;
const TAPE_LINES: usize = 2;
/// The bottom row of the paper: reset on the left, the stamp beside it.
const FOOT_Y: f32 = PAPER.1 + 598.0;
const RESET: (f32, f32, f32, f32) = (PAPER_X, FOOT_Y, 132.0, 34.0);
const STAMP: (f32, f32, f32, f32) = (PAPER_X + 148.0, FOOT_Y, PAPER_INNER - 148.0, 34.0);
const TAB: (f32, f32) = (124.0, 30.0);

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
    /// A knob's angle, eased towards `goal`. A lever's pull, and a coin's way
    /// into its slot, both fading from 1 to 0.
    at: f32,
    goal: f32,
    /// Fades from 1 to 0 after a pawl refuses this control.
    shake: f32,
}

impl Control {
    fn hit(&self, x: f32, y: f32) -> bool {
        let inside =
            |cx: f32, hw: f32, hh: f32| (x - cx).abs() <= hw && (y - CONTROL_Y).abs() <= hh;
        match self.kind {
            Kind::Slot => inside(SLOT_X, 36.0, 36.0),
            Kind::Knob => (x - KNOB_X).hypot(y - CONTROL_Y) <= KNOB_R + 12.0,
            Kind::Lever => inside(LEVER_X, 22.0, 46.0),
        }
    }
}

struct Dial {
    name: &'static str,
    size: u8,
    cx: f32,
    r: f32,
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

/// One line of the paper's fixed text.
struct Line {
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
    hopper: HopperId,
    holds: u32,
    paper: Vec<Line>,
    ledger_y: f32,

    queue: VecDeque<Event>,
    /// Seconds until the next queued event is played.
    wait: f32,
    in_globe: u32,
    in_tray: u32,
    /// Progress, 0 to 1, of each gumball on its way to the tray, oldest first.
    falling: VecDeque<f32>,
    verdict: Verdict,
    clock: f32,
}

impl View {
    /// A view of `level`, which is number `index` of `count`.
    pub fn new(level: &Level, index: usize, count: usize) -> View {
        let machine = &level.machine;

        let n = machine.wheels.len() as f32;
        let room = DIALS.1 / n;
        let r = (room / 2.0 - 36.0).min(DIAL_MAX_R);
        // A dial and the pawls on its right, centred together in their room.
        let spare = room - (2.0 * r + 9.0 + PAWL_REACH + 9.0);
        let dials = machine
            .wheels
            .iter()
            .enumerate()
            .map(|(i, w)| Dial {
                name: w.name,
                size: w.size,
                cx: DIALS.0 + room * i as f32 + spare / 2.0 + 9.0 + r,
                r,
                goal: w.pos as f32,
                at: w.pos as f32,
                glow: 0.0,
            })
            .collect();

        let mut pawls = Vec::new();
        for linkage in &machine.linkages {
            let owner = match linkage.trigger {
                Trigger::Input(input) => initial(machine.inputs[input.0]),
                Trigger::Wrap { .. } => ' ',
            };
            pawls.extend(linkage.pawls.iter().map(|&notch| Pawl {
                notch,
                owner,
                flash: 0.0,
            }));
        }

        let controls = machine
            .inputs
            .iter()
            .enumerate()
            .map(|(i, &name)| Control {
                input: InputId(i),
                name,
                kind: match name {
                    "COIN" => Kind::Slot,
                    "KNOB" => Kind::Knob,
                    _ => Kind::Lever,
                },
                at: 0.0,
                goal: 0.0,
                shake: 0.0,
            })
            .collect();

        let hopper = level.claim.hopper;
        let holds = machine.hopper(hopper).count;
        let (paper, ledger_y) = paper(level);
        View {
            index,
            count,
            dials,
            pawls,
            controls,
            current: None,
            hopper,
            holds,
            paper,
            ledger_y,
            queue: VecDeque::new(),
            wait: 0.0,
            in_globe: holds,
            in_tray: 0,
            falling: VecDeque::new(),
            verdict: Verdict::Open,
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
        let pace = match self.queue.len() {
            0..=6 => 1.0,
            7..=14 => 1.8,
            _ => 3.5,
        };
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
        for t in &mut self.falling {
            *t += dt * pace / FALL_SECS;
        }
        while self.falling.front().is_some_and(|&t| t >= 1.0) {
            self.falling.pop_front();
            self.in_tray += 1;
        }

        // Only pass judgement once everything the player did has been shown.
        if self.queue.is_empty() && self.falling.is_empty() {
            let verdict = session.verdict();
            if verdict != self.verdict {
                self.verdict = verdict;
                match verdict {
                    Verdict::Falsified { .. } => audio.play(Sound::Falsified),
                    Verdict::Upheld { .. } => audio.play(Sound::Upheld),
                    Verdict::Open => {}
                }
            }
        }
    }

    /// Show and sound one event; returns how long to dwell on it, in seconds.
    fn play(&mut self, event: Event, audio: &Audio) -> f32 {
        match event {
            Event::Input { input } => {
                self.current = self.controls.iter().position(|c| c.input == input);
                match self.current.map(|i| &mut self.controls[i]) {
                    Some(c) if c.kind == Kind::Slot => {
                        c.at = 1.0;
                        audio.play(Sound::Coin);
                        0.16
                    }
                    _ => 0.0,
                }
            }
            Event::Click { wheel, dir, .. } => {
                if let Some(d) = self.dials.get_mut(wheel.0) {
                    d.goal += match dir {
                        wm_kernel::Dir::Forward => 1.0,
                        wm_kernel::Dir::Back => -1.0,
                    };
                }
                self.work();
                audio.play(Sound::Tick(dir));
                0.11
            }
            Event::Wrap { wheel, .. } => {
                if let Some(d) = self.dials.get_mut(wheel.0) {
                    d.glow = 1.0;
                }
                audio.play(Sound::Wrap);
                0.0
            }
            Event::Drop { hopper, remaining } => {
                if hopper == self.hopper {
                    self.in_globe = remaining;
                    self.falling.push_back(0.0);
                }
                audio.play(Sound::Drop);
                0.28
            }
            Event::Empty { .. } => {
                audio.play(Sound::Hollow);
                0.2
            }
            Event::Blocked { notch } => {
                if let Some(i) = self.current {
                    self.controls[i].shake = 1.0;
                }
                for p in self.pawls.iter_mut().filter(|p| p.notch == notch) {
                    p.flash = 1.0;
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
        g.text_centred(MACHINE_X, 702.0, 2.0, HINT, &keys.join("    "));

        self.draw_globe(g);
        self.draw_body(g);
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
        let (pile, ball_r) = pile(self.holds, r);
        for (i, (dx, dy)) in pile.iter().enumerate().take(self.in_globe as usize) {
            ball(g, cx + dx, cy + dy, ball_r, BALLS[i % BALLS.len()]);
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

    fn draw_dial(&self, g: &mut Gfx, index: usize, dial: &Dial) {
        let (cx, cy, r) = (dial.cx, DIAL_Y, dial.r);
        let places = dial.size as f32;
        let turn = -dial.at * TAU / places;
        let big = r > 66.0;

        g.text_centred(cx, 310.0, 2.0, CREAM, dial.name);
        g.circle(cx, cy, r + 9.0, RED_DARK);
        if dial.glow > 0.0 {
            g.circle(cx, cy, r + 9.0, alpha(ALARM, dial.glow));
        }
        g.circle(cx, cy, r + 5.0, BRASS_DARK);
        g.circle(cx, cy, r, WHEEL);

        // The wheel's one notch. It sits a quarter turn on from the 0, so it
        // is at three o'clock exactly when 0 is under the pointer.
        g.xf = Xf::pivot(cx, cy, turn + TAU / 4.0);
        g.rect(-8.0, -r - 1.0, 16.0, 13.0, INK);
        let (digit_scale, digit_in, tick_in) = if big {
            (3.0, 16.0, 44.0)
        } else {
            (2.0, 15.0, 36.0)
        };
        for d in 0..dial.size {
            g.xf = Xf::pivot(cx, cy, turn + d as f32 * TAU / places);
            g.text_centred(0.0, -r + digit_in, digit_scale, INK, &d.to_string());
            g.rect(-1.0, -r + tick_in, 2.0, 7.0, INK_SOFT);
        }
        g.xf = Xf::IDENTITY;

        g.circle(cx, cy, r * 0.2, BRASS_DARK);
        g.circle(cx, cy, r * 0.08, INK);
        g.tri(
            (cx - 11.0, cy - r - 18.0),
            (cx + 11.0, cy - r - 18.0),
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
            let tip = if seated { r - 10.0 } else { r + 6.0 };
            g.xf = Xf::pivot(cx, cy, angle);
            g.rect(-5.0, -pivot, 10.0, pivot - tip, colour);
            g.circle(0.0, -pivot, 9.0, BRASS_DARK);
            g.xf = Xf::IDENTITY;
            let (px, py) = (cx + pivot * angle.sin(), cy - pivot * angle.cos());
            g.text_centred(px, py - 5.0, 1.5, CREAM, &pawl.owner.to_string());
        }
    }

    fn draw_control(&self, g: &mut Gfx, c: &Control) {
        let y = CONTROL_Y;
        let wobble = (self.clock * 60.0).sin() * c.shake;
        match c.kind {
            Kind::Slot => {
                let (x, half) = (SLOT_X + wobble * 3.0, 28.0);
                g.rrect(x - half, y - half, 56.0, 56.0, 8.0, BRASS_DARK);
                g.rrect(x - half + 4.0, y - half + 4.0, 48.0, 48.0, 6.0, BRASS);
                g.rect(x - 4.0, y - half + 10.0, 8.0, 36.0, STEEL_DARK);
                g.text_centred(SLOT_X, y + half + 4.0, 1.5, CREAM, c.name);
                if c.at > 0.0 {
                    let t = 1.0 - c.at;
                    let coin_y = y - half - 34.0 + t * 58.0;
                    g.circle(x, coin_y, 13.0, alpha(BRASS_DARK, 1.0 - t * t));
                    g.circle(x, coin_y, 10.0, alpha(BRASS, 1.0 - t * t));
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

    fn tray_slot(&self, i: u32) -> (f32, f32) {
        let (x, y, w, h) = TRAY;
        let step = ((w - 2.0 * TRAY_R - 16.0) / (self.holds.max(2) - 1) as f32).min(40.0);
        (x + 8.0 + TRAY_R + i as f32 * step, y + h / 2.0 + 1.0)
    }

    fn draw_tray(&self, g: &mut Gfx) {
        let (x, y, w, h) = TRAY;
        g.rrect(x, y, w, h, 12.0, STEEL_DARK);
        // Gumballs leave the pile from the top, so the tray fills in that order.
        let colour = |n: u32| BALLS[(self.holds - 1 - n) as usize % BALLS.len()];
        for n in 0..self.in_tray {
            let (bx, by) = self.tray_slot(n);
            ball(g, bx, by, TRAY_R, colour(n));
        }
        for (k, &t) in self.falling.iter().enumerate() {
            let n = self.in_tray + k as u32;
            let (tx, ty) = self.tray_slot(n);
            let (cx, cy) = CHUTE;
            let drop = (t * 1.5).min(1.0);
            let bx = cx + (tx - cx) * t;
            let by = cy + (ty - cy) * drop * drop;
            ball(g, bx, by, TRAY_R, colour(n));
        }
    }

    fn draw_paper(&self, g: &mut Gfx, session: &Session) {
        let (px, py, pw, ph) = PAPER;
        let (x, inner) = (PAPER_X, PAPER_INNER);

        g.rrect(px + 6.0, py + 8.0, pw, ph, 10.0, alpha(rgb(0x000000), 0.35));
        g.rrect(px, py, pw, ph, 10.0, CREAM);
        for line in &self.paper {
            g.text(x, line.y, line.scale, line.colour, &line.text);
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
            let label = format!("MACHINE {}", i + 1);
            g.text_centred(tx + tw / 2.0, ty + 8.0, 2.0, ink, &label);
        }

        // The ledger: what this attempt has cost so far.
        let mut y = self.ledger_y;
        g.rect(x, y, inner, 2.0, INK_SOFT);
        y += 14.0;
        let cost = session.level().claim.cost;
        let spent = format!(
            "{}S SPENT  {}",
            session.machine().inputs[cost.0],
            session.presses(cost)
        );
        g.text(x, y, 2.0, INK, &spent);
        let out = format!(
            "GUMBALLS OUT  {} / {}",
            self.holds - self.in_globe,
            self.holds
        );
        g.text(x + inner - Gfx::text_width(&out, 2.0), y, 2.0, INK, &out);
        y += 26.0;
        let tape: Vec<char> = "TAPE "
            .chars()
            .chain(
                session
                    .tape()
                    .iter()
                    .map(|i| initial(session.machine().inputs[i.0])),
            )
            .collect();
        // Keep the newest lines.
        let lines: Vec<&[char]> = tape.chunks(PAPER_COLS).collect();
        for line in lines.iter().skip(lines.len().saturating_sub(TAPE_LINES)) {
            let text: String = line.iter().collect();
            g.text(x, y, 2.0, INK, &text);
            y += LINE;
        }

        let stamp = match self.verdict {
            Verdict::Open => None,
            Verdict::Falsified { cost } => Some((
                ALARM,
                format!("BROKEN: {} GUMBALLS FOR {}", self.holds, coin_count(cost)),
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

/// The paper's fixed text for this level, and where the ledger starts under it.
fn paper(level: &Level) -> (Vec<Line>, f32) {
    let mut lines = Vec::new();
    let mut y = PAPER.1 + PAPER_PAD;
    let mut put = |y: f32, scale: f32, colour: Rgba, text: &str| {
        lines.push(Line {
            y,
            scale,
            colour,
            text: text.to_string(),
        })
    };

    put(y, 3.0, INK, "OPERATOR'S MANUAL");
    y += 32.0;
    put(y, 2.0, INK_SOFT, level.title);
    y += 24.0;
    for paragraph in level.manual {
        y += 8.0;
        for line in wrap(paragraph, PAPER_COLS) {
            put(y, 2.0, INK, &line);
            y += LINE;
        }
    }
    y += 12.0;
    put(y, 2.0, ALARM, "GUARANTEE");
    y += 22.0;
    for line in wrap(level.claim.text, PAPER_COLS) {
        put(y, 2.0, INK, &line);
        y += LINE;
    }
    y += 6.0;
    put(y, 2.0, ALARM, "PROVE IT WRONG.");
    y += LINE + 16.0;
    (lines, y)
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
            assert!(view.ledger_y + LEDGER_H <= room, "{}", level.title);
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
        for view in views() {
            let mut right = MACHINE_X - 200.0;
            for dial in &view.dials {
                assert!(dial.cx - dial.r - 9.0 >= right, "{} overlaps", dial.name);
                right = dial.cx + dial.r + PAWL_REACH + 9.0;
            }
            assert!(right <= MACHINE_X + 200.0);
        }
    }

    #[test]
    fn every_gumball_rests_inside_the_globe() {
        for n in [1, 10, 12, 15] {
            let (spots, r) = pile(n, GLOBE.2);
            assert_eq!(spots.len(), n as usize);
            for (dx, dy) in spots {
                assert!(dx.hypot(dy) + r <= GLOBE.2, "{n} gumballs");
            }
        }
    }

    #[test]
    fn controls_are_where_they_are_drawn() {
        let [first, second] = &views()[..] else {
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
        let (x, y, ..) = tab_rect(1, 2);
        assert_eq!(first.hit(x + 10.0, y + 10.0), Some(Action::Level(1)));
        assert_eq!(first.hit(GLOBE.0, GLOBE.1), None);
    }

    /// The view puts each kind of control in one fixed place, works inputs by
    /// their initials and shows one hopper. A machine that needs more than
    /// that fails here rather than on the stage.
    #[test]
    fn every_control_can_be_reached_and_no_two_collide() {
        for (view, level) in views().iter().zip(levels()) {
            let t = level.title;
            assert_eq!(level.machine.hoppers.len(), 1, "{t}: one hopper is drawn");
            for c in &view.controls {
                let x = match c.kind {
                    Kind::Slot => SLOT_X,
                    Kind::Knob => KNOB_X,
                    Kind::Lever => LEVER_X,
                };
                let own = Some(Action::Input(c.input));
                assert_eq!(view.hit(x, CONTROL_Y), own, "{t}: {} is covered", c.name);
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
                let ticks_end = if dial.r > 66.0 {
                    44.0 + 7.0
                } else {
                    36.0 + 7.0
                };
                assert!(
                    dial.r - ticks_end > dial.r * 0.2,
                    "{} is too small",
                    dial.name
                );
            }
        }
    }

    #[test]
    fn keys_follow_the_machine() {
        let [first, second] = &views()[..] else {
            panic!("two machines")
        };
        assert_eq!(first.key("c"), Some(Action::Input(gumball::COIN)));
        assert_eq!(first.key(" "), Some(Action::Input(gumball::KNOB)));
        assert_eq!(first.key("l"), None);
        assert_eq!(second.key("L"), Some(Action::Input(gumball11::LEVER)));
        assert_eq!(second.key("r"), Some(Action::Reset));
        assert_eq!(second.key("1"), Some(Action::Level(0)));
        assert_eq!(second.key("3"), None);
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
        assert_eq!((view.in_globe, view.in_tray), (6, 6));
        assert_eq!(view.dials[1].goal, 0.0);
    }
}
