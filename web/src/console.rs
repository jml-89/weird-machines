//! A device as the operator sees it: a front panel. The computer crate has
//! already decided what happened; this plays its events back at a pace the
//! eye and ear can follow, and shows whatever has been played so far.
//!
//! Each chip is a box: its name, a row of lamps for each of its registers,
//! its rules written out, and a counter for each of its stores. Between the
//! first chip and the next lie the wires: the bus as a line of cells with its
//! front at the right, and a lamp for each signal line. Under the chips is
//! what the last press put out. A rule lights when it fires, and shows red
//! when a guard stops it, with the lamp that stopped it.
//!
//! No device is named here. The panel is laid out from the device's own
//! table, and a button's key is its name's first character. But it has room
//! for two chips and one queue, which is the one device there is. The tests
//! fail a device that needs more.

use std::collections::VecDeque;

use wm_computer::{
    ButtonId, Challenge, Device, Dir, Event, Goal, Op, Program, Rule, Session, Trigger, Verdict,
};

use crate::audio::{Audio, Sound};
use crate::font::ADVANCE;
use crate::gfx::{alpha, rgb, Gfx, Rgba, STAGE_H, STAGE_W};
use crate::paper::{clip, Mark, Paper, Sheet, Skin, Tasks, TURN_KEY};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Press(ButtonId),
    Reset,
    /// Turn the sheet over.
    Turn,
}

const BACKDROP: Rgba = rgb(0x0d1117);
const PANEL: Rgba = rgb(0x161d26);
const EDGE: Rgba = rgb(0x2a3644);
const PHOSPHOR: Rgba = rgb(0x6fe39a);
const DIM: Rgba = rgb(0x2c5540);
const TEXT: Rgba = rgb(0x93ad9f);
const HINT: Rgba = rgb(0x5f7686);
const AMBER: Rgba = rgb(0xffc857);
const RED: Rgba = rgb(0xff5a4a);
const DARK: Rgba = rgb(0x0a0e13);
/// A word's colour, by its tag.
const TAGS: [Rgba; 4] = [rgb(0xffc857), rgb(0x7fa6c9), rgb(0xd98ad6), rgb(0x8fd6c2)];

/// The panel's left edge and its width. The spec sheet stands to its right.
const LEFT: f32 = 30.0;
const WIDTH: f32 = 540.0;
const GAP: f32 = 10.0;
/// The device's name, clear of the way back to the menu.
const TITLE: (f32, f32) = (150.0, 26.0);
/// Where the first chip's box starts, and the gap between one thing and the
/// next below it.
const CHIPS_Y: f32 = 62.0;
const GAP_Y: f32 = 12.0;
/// How far a chip's contents are set in from the edge of its box.
const INSET: f32 = 10.0;
/// A chip's top row: its name, and its registers' lamps.
const HEAD_H: f32 = 32.0;
/// A register's lamps: their size, and the distance from one to the next.
const LAMP: (f32, f32) = (16.0, 20.0);
const LAMP_STEP: f32 = 19.0;
const RULE_SCALE: f32 = 1.5;
const RULE_STEP: f32 = 17.0;
/// How far the second line of a rule is set in, in characters.
const RULE_INDENT: usize = 5;
/// A chip's stores stand in a row under its rules.
const STORE_H: f32 = 44.0;
/// The wires between the first chip and the next: the bus on the left, the
/// signal lines from `LINES_X` to the panel's right edge.
const BAND_H: f32 = 62.0;
const CELL: f32 = 30.0;
const CELL_STEP: f32 = 34.0;
const LINES_X: f32 = 300.0;
const CHIP: f32 = 18.0;
const CHIP_STEP: f32 = 22.0;
const OUT_X: f32 = 80.0;
const KEYS_Y: f32 = 618.0;
const KEY_H: f32 = 40.0;
const LEDGER_Y: f32 = 672.0;

/// The spec sheet's colours: phosphor on a dark screen.
const SKIN: Skin = Skin {
    ground: rgb(0x13211b),
    ink: rgb(0x8fe8b0),
    soft: rgb(0x4f9a72),
    accent: AMBER,
};

struct Key {
    button: ButtonId,
    name: &'static str,
    x: f32,
    w: f32,
    /// 1 as it is pressed, fading to 0.
    flash: f32,
}

/// One chip's box.
struct Case {
    name: String,
    y: f32,
    h: f32,
}

struct Lamps {
    name: &'static str,
    modulus: u8,
    /// Its value, as far as has been played back.
    value: u8,
    /// Where its name starts, in its chip's top row.
    x: f32,
    y: f32,
    glow: f32,
    /// The value a guard last found it at, and how lately.
    guard: u8,
    stopped: f32,
}

struct Bank {
    name: &'static str,
    /// What it holds, as far as has been played back.
    count: u32,
    x: f32,
    y: f32,
    w: f32,
    /// A word came in, a word went out, a word was asked for in vain.
    gained: f32,
    gave: f32,
    refused: f32,
}

struct Line {
    name: &'static str,
    cap: usize,
    /// The tags of what waits, the front first, as far as has been played.
    words: VecDeque<usize>,
    moved: f32,
    refused: f32,
}

/// One signal line.
struct Wire {
    name: &'static str,
    x: f32,
    lit: f32,
}

/// One rule of the table, as it is written on the panel.
struct Row {
    lines: Vec<String>,
    y: f32,
    fired: f32,
    stopped: f32,
}

/// One thing that came out of the device.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Chip {
    /// A word of this tag, echoed back.
    Word(usize),
    /// A word released from a store.
    Stored,
}

pub struct Console {
    title: &'static str,
    paper: Paper,
    keys: Vec<Key>,
    cases: Vec<Case>,
    regs: Vec<Lamps>,
    stores: Vec<Bank>,
    /// The device's queue, if it has one.
    line: Option<Line>,
    wires: Vec<Wire>,
    /// Where the wires lie, and where what came out is shown.
    band_y: f32,
    out_y: f32,
    rows: Vec<Row>,
    tags: Vec<&'static str>,
    /// What the press being played back has put out, oldest first.
    out: Vec<Chip>,

    queue: VecDeque<Event>,
    /// Seconds until the next queued event is played.
    wait: f32,
    /// Each challenge's verdict, as far as has been played back.
    verdicts: Vec<Verdict>,
    /// Counts ticks, so that a fast cascade need not sound every one.
    ticks: u32,
    pace: f32,
}

fn initial(name: &str) -> char {
    name.chars().next().unwrap_or('?')
}

/// A row of `n` boxes across `width` from `left`: where box `i` starts, and
/// how wide each is.
fn spread(i: usize, n: usize, left: f32, width: f32) -> (f32, f32) {
    let w = (width - GAP * (n.max(1) - 1) as f32) / n.max(1) as f32;
    (left + i as f32 * (w + GAP), w)
}

/// How many characters of a rule go on one line.
fn rule_cols() -> usize {
    ((WIDTH - 2.0 * INSET) / (ADVANCE * RULE_SCALE)) as usize
}

/// How many things the OUT strip has places for.
fn out_room() -> usize {
    ((LEFT + WIDTH - OUT_X) / CHIP_STEP) as usize
}

/// How wide a register's name and lamps are together.
fn lamps_width(name: &str, modulus: u8) -> f32 {
    Gfx::text_width(name, RULE_SCALE) + 6.0 + f32::from(modulus) * LAMP_STEP
}

/// A rule as the panel writes it: when it answers and what stops it, then
/// what it does.
fn describe(d: &Device, rule: &Rule) -> (String, String) {
    let reg = |r: wm_computer::RegId| d.regs[r.0].name;
    let mut when = match rule.on {
        Trigger::Press(b) => format!("KEY {}", d.buttons[b.0]),
        Trigger::Wrap { reg: r, dir } => {
            let way = if dir == Dir::Up { "WRAPS" } else { "BORROWS" };
            format!("{} {way}", reg(r))
        }
        Trigger::Signal(line) => d.lines[line.0].to_string(),
        Trigger::Read { tag, .. } => format!("{} READ", d.tags[tag.0]),
    };
    for (i, c) in rule.unless.iter().enumerate() {
        when += if i == 0 { " UNLESS " } else { " OR " };
        when += &format!("{}={}", reg(c.reg), c.is);
    }
    let ops: Vec<String> = rule
        .ops
        .iter()
        .map(|op| match *op {
            Op::Add { reg: r, dir, by } => {
                let sign = if dir == Dir::Up { '+' } else { '-' };
                format!("{}{sign}{by}", reg(r))
            }
            Op::Push { tag, .. } => format!("PUSH {}", d.tags[tag.0]),
            Op::Read { queue } => format!("READ {}", d.queues[queue.0].name),
            Op::Signal(line) => format!("SIGNAL {}", d.lines[line.0]),
            Op::Keep { store } => format!("{}+1", d.stores[store.0].name),
            Op::Release { store } => format!("RELEASE {}", d.stores[store.0].name),
            Op::Echo { tag } => format!("ECHO {}", d.tags[tag.0]),
        })
        .collect();
    (when, ops.join(", "))
}

/// The spec sheet. On its front, what the device says it does and what that
/// promises; on its back, a row for each promise and for each thing one press
/// is to be made to put out.
fn sheet(program: &Program) -> Sheet<'_> {
    let is_burst = |c: &&Challenge| matches!(c.goal, Goal::Burst { .. });
    let challenges = &program.challenges;
    let claims = challenges.iter().take_while(|c| !is_burst(c)).count();
    let (d, price) = (&program.device, program.price);
    let brief = match challenges.get(claims).map(|c| &c.goal) {
        Some(Goal::Burst { button, .. }) => format!(
            "CHALLENGES. ONE PRESS OF {} TO PUT OUT EACH, WITH FEWER THAN {} {}S KEYED FOR EVERY WORD {} HAS RELEASED:",
            d.buttons[button.0],
            price.each,
            d.buttons[price.button.0],
            d.stores[price.store.0].name
        ),
        _ => String::new(),
    };
    let text = |c: &Challenge| c.text;
    let tasks = Tasks {
        brief,
        rows: challenges[claims..].iter().map(text).collect(),
        cases: Vec::new(),
    };
    Sheet {
        heading: "SPEC SHEET",
        title: program.title,
        text: program.spec,
        parts: &[],
        claims: challenges[..claims].iter().map(text).collect(),
        tasks: if tasks.rows.is_empty() {
            Vec::new()
        } else {
            vec![tasks]
        },
    }
}

impl Console {
    pub fn new(program: &Program) -> Console {
        let d = &program.device;

        let keys = (0..d.buttons.len())
            .map(|i| {
                let (x, w) = spread(i, d.buttons.len(), LEFT, WIDTH);
                Key {
                    button: ButtonId(i),
                    name: d.buttons[i],
                    x,
                    w,
                    flash: 0.0,
                }
            })
            .collect();

        // The chips stand one under another, each as tall as what it holds,
        // with the wires between the first and the second.
        let blank = |name| Lamps {
            name,
            modulus: 2,
            value: 0,
            x: 0.0,
            y: 0.0,
            glow: 0.0,
            guard: 0,
            stopped: 0.0,
        };
        let mut regs: Vec<Lamps> = d.regs.iter().map(|r| blank(r.name)).collect();
        let mut stores: Vec<Bank> = d
            .stores
            .iter()
            .map(|s| Bank {
                name: s.name,
                count: s.count,
                x: 0.0,
                y: 0.0,
                w: 0.0,
                gained: 0.0,
                gave: 0.0,
                refused: 0.0,
            })
            .collect();
        let mut rows: Vec<Row> = d
            .rules
            .iter()
            .map(|_| Row {
                lines: Vec::new(),
                y: 0.0,
                fired: 0.0,
                stopped: 0.0,
            })
            .collect();
        let mut cases = Vec::new();
        let cols = rule_cols();
        let (mut y, mut band_y) = (CHIPS_Y, CHIPS_Y);
        for (c, name) in d.chips.iter().enumerate() {
            let top = y;
            // Its registers, from the right of its top row.
            let mut right = LEFT + WIDTH - INSET;
            for (i, reg) in d.regs.iter().enumerate().rev() {
                if reg.chip.0 != c {
                    continue;
                }
                right -= lamps_width(reg.name, reg.modulus);
                regs[i] = Lamps {
                    modulus: reg.modulus,
                    value: reg.value,
                    x: right,
                    y: top + 6.0,
                    ..blank(reg.name)
                };
                right -= 14.0;
            }
            y += HEAD_H;
            for (i, rule) in d.rules.iter().enumerate() {
                if rule.chip.0 != c {
                    continue;
                }
                let (when, ops) = describe(d, rule);
                let whole = format!("{i:02} {when}: {ops}");
                let lines = if whole.len() <= cols {
                    vec![whole]
                } else {
                    let indent = " ".repeat(RULE_INDENT);
                    vec![format!("{i:02} {when}:"), format!("{indent}{ops}")]
                };
                rows[i].y = y;
                y += lines.len() as f32 * RULE_STEP;
                rows[i].lines = lines;
            }
            let own: Vec<usize> = (0..d.stores.len())
                .filter(|&i| d.stores[i].chip.0 == c)
                .collect();
            if !own.is_empty() {
                y += 4.0;
                for (n, &i) in own.iter().enumerate() {
                    let (x, w) = spread(n, own.len(), LEFT + INSET, WIDTH - 2.0 * INSET);
                    (stores[i].x, stores[i].y, stores[i].w) = (x, y, w);
                }
                y += STORE_H;
            }
            y += INSET;
            let letter = (b'A' + c as u8) as char;
            cases.push(Case {
                name: format!("CHIP {letter}: {name}"),
                y: top,
                h: y - top,
            });
            y += GAP_Y;
            if c == 0 {
                band_y = y;
                y += BAND_H + GAP_Y;
            }
        }

        // A device with more queues than the panel has room for fails the
        // tests; it is not worth a panic on the stage.
        let line = d.queues.first().map(|q| Line {
            name: q.name,
            cap: q.cap,
            words: q.words.iter().map(|t| t.0).collect(),
            moved: 0.0,
            refused: 0.0,
        });
        let wires = (0..d.lines.len())
            .map(|i| Wire {
                name: d.lines[i],
                x: spread(i, d.lines.len(), LINES_X, LEFT + WIDTH - LINES_X).0,
                lit: 0.0,
            })
            .collect();

        Console {
            title: program.title,
            paper: Paper::new(&sheet(program), SKIN),
            keys,
            cases,
            regs,
            stores,
            line,
            wires,
            band_y,
            out_y: y,
            rows,
            tags: d.tags.clone(),
            out: Vec::new(),
            queue: VecDeque::new(),
            wait: 0.0,
            verdicts: vec![Verdict::Open; program.challenges.len()],
            ticks: 0,
            pace: 1.0,
        }
    }

    pub fn enqueue(&mut self, events: Vec<Event>) {
        self.queue.extend(events);
    }

    /// Which control, if any, is at this point of the stage.
    pub fn hit(&self, x: f32, y: f32) -> Option<Action> {
        let row = (KEYS_Y..=KEYS_Y + KEY_H).contains(&y);
        let on = |k: &&Key| row && (k.x..=k.x + k.w).contains(&x);
        if let Some(key) = self.keys.iter().find(on) {
            Some(Action::Press(key.button))
        } else {
            if Paper::turns(x, y) {
                Some(Action::Turn)
            } else {
                Paper::resets(x, y).then_some(Action::Reset)
            }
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

    /// What this key does: the first character of a button's name presses
    /// it, R resets, and T turns the sheet over.
    pub fn key(&self, key: &str) -> Option<Action> {
        let mut chars = key.chars();
        let (Some(c), None) = (chars.next(), chars.next()) else {
            return None;
        };
        let c = c.to_ascii_uppercase();
        if let Some(key) = self.keys.iter().find(|k| initial(k.name) == c) {
            Some(Action::Press(key.button))
        } else if c == TURN_KEY {
            Some(Action::Turn)
        } else {
            (c == 'R').then_some(Action::Reset)
        }
    }

    /// Whether everything the operator has done has been shown.
    fn settled(&self) -> bool {
        self.queue.is_empty()
    }

    pub fn update(&mut self, dt: f32, audio: &Audio, session: &Session) {
        // Catch up faster when the operator is ahead of the playback. A
        // long cascade is watched for its shape, not rule by rule.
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

        let fade = |v: &mut f32, secs: f32| *v = (*v - dt / secs).max(0.0);
        for k in &mut self.keys {
            fade(&mut k.flash, 0.3);
        }
        for r in &mut self.regs {
            fade(&mut r.glow, 0.5);
            fade(&mut r.stopped, 0.5);
        }
        for s in &mut self.stores {
            fade(&mut s.gained, 0.5);
            fade(&mut s.gave, 0.5);
            fade(&mut s.refused, 0.5);
        }
        if let Some(line) = &mut self.line {
            fade(&mut line.moved, 0.4);
            fade(&mut line.refused, 0.6);
        }
        for wire in &mut self.wires {
            fade(&mut wire.lit, 0.35);
        }
        for row in &mut self.rows {
            fade(&mut row.fired, 0.7);
            fade(&mut row.stopped, 0.5);
        }

        // Only pass judgement once everything the operator did has been
        // shown.
        if self.settled() && self.verdicts != session.verdicts() {
            audio.play(Sound::Falsified);
            self.verdicts = session.verdicts().to_vec();
        }
    }

    /// Show and sound one event; returns how long to dwell on it, in seconds.
    fn play(&mut self, event: Event, audio: &Audio) -> f32 {
        match event {
            Event::Press { button } => {
                self.out.clear();
                if let Some(key) = self.keys.iter_mut().find(|k| k.button == button) {
                    key.flash = 1.0;
                }
                0.05
            }
            Event::Fired { rule } => {
                if let Some(row) = self.rows.get_mut(rule) {
                    row.fired = 1.0;
                }
                0.12
            }
            Event::Blocked { rule, by } => {
                if let Some(row) = self.rows.get_mut(rule) {
                    row.stopped = 1.0;
                }
                if let Some(reg) = self.regs.get_mut(by.reg.0) {
                    reg.guard = by.is;
                    reg.stopped = 1.0;
                }
                0.06
            }
            Event::Tick { reg, dir, to, .. } => {
                if let Some(reg) = self.regs.get_mut(reg.0) {
                    reg.value = to;
                    reg.glow = 1.0;
                }
                // In a fast cascade, sound one tick in three.
                self.ticks += 1;
                if self.pace < 3.0 || self.ticks % 3 == 0 {
                    audio.play(Sound::Tick(match dir {
                        Dir::Up => wm_kernel::Dir::Forward,
                        Dir::Down => wm_kernel::Dir::Back,
                    }));
                }
                0.08
            }
            Event::Wrap { reg, .. } => {
                // A register of two values wraps at every second tick: that
                // is a flag doing its work, and no cause for alarm.
                if self.regs.get(reg.0).is_some_and(|r| r.modulus > 2) {
                    audio.play(Sound::Wrap);
                }
                0.0
            }
            Event::Push { tag, .. } => {
                if let Some(line) = &mut self.line {
                    line.words.push_back(tag.0);
                    line.moved = 1.0;
                }
                audio.play(if tag.0 == 0 { Sound::Coin } else { Sound::Slug });
                0.14
            }
            Event::Full { .. } => {
                if let Some(line) = &mut self.line {
                    line.refused = 1.0;
                }
                audio.play(Sound::Blocked);
                0.3
            }
            Event::Read { .. } => {
                if let Some(line) = &mut self.line {
                    line.words.pop_front();
                    line.moved = 1.0;
                }
                0.14
            }
            // Every press of a button that reads ends on a dry queue.
            Event::Empty { .. } => 0.1,
            Event::Signal { line } => {
                if let Some(wire) = self.wires.get_mut(line.0) {
                    wire.lit = 1.0;
                }
                0.05
            }
            Event::Kept { store, count } => {
                if let Some(bank) = self.stores.get_mut(store.0) {
                    bank.count = count;
                    bank.gained = 1.0;
                }
                audio.play(Sound::Keep);
                0.16
            }
            Event::Released { store, remaining } => {
                if let Some(bank) = self.stores.get_mut(store.0) {
                    bank.count = remaining;
                    bank.gave = 1.0;
                }
                self.emit(Chip::Stored);
                audio.play(Sound::Drop);
                0.24
            }
            Event::Starved { store } => {
                if let Some(bank) = self.stores.get_mut(store.0) {
                    bank.refused = 1.0;
                }
                audio.play(Sound::Hollow);
                0.2
            }
            Event::Echo { tag } => {
                self.emit(Chip::Word(tag.0));
                audio.play(Sound::Lift);
                0.2
            }
            Event::Hung => {
                audio.play(Sound::Jam);
                0.4
            }
        }
    }

    /// Something came out. When the strip is full the oldest half of it
    /// makes way.
    fn emit(&mut self, chip: Chip) {
        if self.out.len() == out_room() {
            self.out.drain(..out_room() / 2);
        }
        self.out.push(chip);
    }

    pub fn draw(&self, g: &mut Gfx, session: &Session) {
        g.rect(0.0, 0.0, STAGE_W, STAGE_H, BACKDROP);
        g.text(TITLE.0, TITLE.1, 3.0, PHOSPHOR, self.title);

        for case in &self.cases {
            g.rrect(LEFT, case.y, WIDTH, case.h, 8.0, EDGE);
            g.rrect(
                LEFT + 1.5,
                case.y + 1.5,
                WIDTH - 3.0,
                case.h - 3.0,
                7.0,
                PANEL,
            );
            g.text(LEFT + INSET, case.y + 9.0, 2.0, PHOSPHOR, &case.name);
        }
        for reg in &self.regs {
            self.draw_reg(g, reg);
        }
        self.draw_rules(g);
        for bank in &self.stores {
            self.draw_bank(g, bank);
        }
        if let Some(line) = &self.line {
            self.draw_line(g, line);
        }
        for wire in &self.wires {
            self.draw_wire(g, wire);
        }
        self.draw_out(g);
        for key in &self.keys {
            self.draw_key(g, key);
        }
        self.draw_ledger(g, session);
        self.draw_paper(g, session);
    }

    fn draw_reg(&self, g: &mut Gfx, reg: &Lamps) {
        g.text(reg.x, reg.y + 5.0, RULE_SCALE, TEXT, reg.name);
        let lamps = reg.x + Gfx::text_width(reg.name, RULE_SCALE) + 6.0;
        for v in 0..reg.modulus {
            let x = lamps + f32::from(v) * LAMP_STEP;
            if v == reg.guard && reg.stopped > 0.0 {
                let edge = alpha(RED, reg.stopped);
                g.rrect(x - 2.0, reg.y - 2.0, LAMP.0 + 4.0, LAMP.1 + 4.0, 4.0, edge);
            }
            let lit = v == reg.value;
            let fill = if lit {
                mix(PHOSPHOR, rgb(0xffffff), reg.glow * 0.7)
            } else {
                DARK
            };
            g.rrect(x, reg.y, LAMP.0, LAMP.1, 3.0, fill);
            let ink = if lit { DARK } else { DIM };
            g.text_centred(x + LAMP.0 / 2.0, reg.y + 3.0, 2.0, ink, &v.to_string());
        }
    }

    /// Where the cell `i` places back from the queue's front is.
    fn cell(&self, line: &Line, i: usize) -> (f32, f32) {
        let x = LEFT + INSET + (line.cap - 1 - i.min(line.cap - 1)) as f32 * CELL_STEP;
        (x, self.band_y + 14.0)
    }

    fn draw_line(&self, g: &mut Gfx, line: &Line) {
        let label = mix(TEXT, RED, line.refused);
        g.text(LEFT + INSET, self.band_y, 1.5, label, line.name);
        if line.refused > 0.0 {
            let x = LEFT + INSET + Gfx::text_width(line.name, 1.5) + 12.0;
            g.text(x, self.band_y, 1.5, alpha(RED, line.refused), "FULL");
        }
        for i in 0..line.cap {
            let (x, y) = self.cell(line, i);
            g.rrect(x, y, CELL, CELL, 4.0, mix(EDGE, RED, line.refused));
            g.rrect(x + 1.5, y + 1.5, CELL - 3.0, CELL - 3.0, 3.0, PANEL);
            if let Some(&tag) = line.words.get(i) {
                let colour = TAGS[tag % TAGS.len()];
                g.rrect(x + 4.0, y + 4.0, CELL - 8.0, CELL - 8.0, 3.0, colour);
                let name = initial(self.tags[tag]).to_string();
                g.text_centred(x + CELL / 2.0, y + 8.0, 2.0, DARK, &name);
            }
        }
        let (back, y) = self.cell(line, line.cap - 1);
        let (front, _) = self.cell(line, 0);
        g.text(back, y + CELL + 3.0, 1.0, HINT, "BACK");
        let w = Gfx::text_width("FRONT", 1.0);
        g.text(front + CELL - w, y + CELL + 3.0, 1.0, HINT, "FRONT");
        // The queue's mouth: lit as a word goes in or out.
        let mouth = mix(HINT, PHOSPHOR, line.moved);
        g.text(front + CELL + 8.0, y + 8.0, 2.0, mouth, ">");
    }

    fn draw_wire(&self, g: &mut Gfx, wire: &Wire) {
        let y = self.band_y + 22.0;
        g.rrect(wire.x, y, 14.0, 14.0, 7.0, mix(DARK, PHOSPHOR, wire.lit));
        let ink = mix(TEXT, PHOSPHOR, wire.lit);
        g.text(wire.x + 20.0, y + 2.0, 1.5, ink, wire.name);
    }

    fn draw_bank(&self, g: &mut Gfx, bank: &Bank) {
        let edge = mix(mix(EDGE, PHOSPHOR, bank.gained), RED, bank.refused);
        g.rrect(
            bank.x,
            bank.y,
            bank.w,
            STORE_H,
            6.0,
            mix(edge, AMBER, bank.gave),
        );
        g.rrect(
            bank.x + 2.0,
            bank.y + 2.0,
            bank.w - 4.0,
            STORE_H - 4.0,
            5.0,
            DARK,
        );
        g.text(bank.x + 10.0, bank.y + 16.0, 1.5, TEXT, bank.name);
        let count = bank.count.to_string();
        let ink = if bank.count == 0 { DIM } else { PHOSPHOR };
        let w = Gfx::text_width(&count, 3.0);
        g.text(bank.x + bank.w - 12.0 - w, bank.y + 11.0, 3.0, ink, &count);
    }

    fn draw_out(&self, g: &mut Gfx) {
        let y = self.out_y + 4.0;
        g.text(LEFT, y + 2.0, 2.0, TEXT, "OUT");
        let width = out_room() as f32 * CHIP_STEP;
        g.rrect(OUT_X - 4.0, y - 4.0, width + 4.0, CHIP + 8.0, 4.0, PANEL);
        for (i, chip) in self.out.iter().enumerate() {
            let x = OUT_X + i as f32 * CHIP_STEP;
            let (colour, name) = match *chip {
                Chip::Word(tag) => (TAGS[tag % TAGS.len()], initial(self.tags[tag])),
                Chip::Stored => (PHOSPHOR, 'W'),
            };
            g.rrect(x, y, CHIP, CHIP, 3.0, colour);
            g.text_centred(x + CHIP / 2.0, y + 4.0, 1.5, DARK, &name.to_string());
        }
    }

    fn draw_rules(&self, g: &mut Gfx) {
        let x = LEFT + INSET;
        for row in &self.rows {
            let colour = mix(mix(TEXT, RED, row.stopped), AMBER, row.fired);
            let height = row.lines.len() as f32 * RULE_STEP - 4.0;
            let mark = if row.fired >= row.stopped {
                alpha(AMBER, row.fired)
            } else {
                alpha(RED, row.stopped)
            };
            g.rect(x - 6.0, row.y, 3.0, height, mark);
            for (i, line) in row.lines.iter().enumerate() {
                let y = row.y + i as f32 * RULE_STEP;
                g.text(x, y, RULE_SCALE, colour, line);
            }
        }
    }

    fn draw_key(&self, g: &mut Gfx, key: &Key) {
        let down = key.flash * 2.0;
        g.rrect(key.x, KEYS_Y + 3.0, key.w, KEY_H, 6.0, DARK);
        let face = mix(EDGE, PHOSPHOR, key.flash);
        g.rrect(key.x, KEYS_Y + down, key.w, KEY_H, 6.0, face);
        let cx = key.x + key.w / 2.0;
        g.text_centred(cx, KEYS_Y + 7.0 + down, 2.0, rgb(0xe6f2ea), key.name);
        let hint = format!("KEY {}", initial(key.name));
        g.text_centred(cx, KEYS_Y + 27.0 + down, 1.0, TEXT, &hint);
    }

    /// Under the keys: what has been keyed against what has been released,
    /// and every button pressed so far.
    fn draw_ledger(&self, g: &mut Gfx, session: &Session) {
        let (x, y) = (LEFT, LEDGER_Y);
        let (device, tally) = (session.device(), session.tally());
        let price = session.program().price;
        let (keyed, out) = (tally.pressed(price.button), tally.released(price.store));
        let standing = format!(
            "{}S KEYED: {keyed}  WORDS OUT: {out}",
            device.buttons[price.button.0]
        );
        let colour = match out {
            0 => HINT,
            _ if out * price.each > keyed => AMBER,
            _ => TEXT,
        };
        g.text(x, y, 2.0, colour, &standing);
        let reset = "R: RESET";
        let w = Gfx::text_width(reset, 1.5);
        g.text(x + WIDTH - w, y + 2.0, 1.5, HINT, reset);

        let name = |b: &ButtonId| initial(device.buttons[b.0]);
        let tape: String = session.tape().iter().map(name).collect();
        let cols = (WIDTH / (ADVANCE * 2.0)) as usize - 5;
        g.text(x, y + 20.0, 2.0, HINT, "TAPE");
        let left = x + 5.0 * ADVANCE * 2.0;
        g.text(left, y + 20.0, 2.0, PHOSPHOR, &clip(&tape, cols));
    }

    fn draw_paper(&self, g: &mut Gfx, session: &Session) {
        // A program proved on an earlier attempt is shown at once; one
        // proved on this attempt, when the device has been seen to do it.
        let name = |b: &ButtonId| initial(session.device().buttons[b.0]);
        let marks: Vec<Mark> = (0..self.verdicts.len())
            .map(|i| {
                let seen = self.verdicts[i] == session.verdict(i);
                let proof = session.proof(i).filter(|_| seen);
                Mark {
                    done: self.verdicts[i] == Verdict::Broken,
                    proof: proof.map(|tape| tape.iter().map(name).collect()),
                    cases: Vec::new(),
                }
            })
            .collect();
        self.paper.draw(g, &marks, 0);
    }
}

fn mix(a: Rgba, b: Rgba, t: f32) -> Rgba {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use wm_computer::{acc13, programs};

    fn consoles() -> Vec<(Console, Program)> {
        let with = |p: Program| (Console::new(&p), p);
        programs().into_iter().map(with).collect()
    }

    /// Play `tape` on ACC-13 to the end and hand back the panel and session.
    fn played(tape: &str) -> (Console, Session) {
        let mut session = Session::new(acc13::program());
        let mut console = Console::new(session.program());
        let audio = Audio::default();
        for c in tape.chars() {
            let Some(Action::Press(button)) = console.key(&c.to_string()) else {
                panic!("a button's key")
            };
            console.enqueue(session.press(button));
            for _ in 0..900 {
                console.update(1.0 / 60.0, &audio, &session);
            }
            assert!(console.settled(), "{tape}: still playing");
        }
        (console, session)
    }

    #[test]
    fn every_spec_fits_its_sheet() {
        for (console, program) in consoles() {
            let rows = program.challenges.len();
            crate::paper::tests::check(&console.paper, program.title, rows, "1000G111111G");
        }
    }

    /// A character the face does not have is drawn as a solid block.
    #[test]
    fn the_face_has_every_character_the_panel_shows() {
        let block = crate::font::glyph('\u{1}');
        for (console, program) in consoles() {
            let d = &program.device;
            let rules = console.rows.iter().flat_map(|r| &r.lines);
            let rules = rules.map(String::as_str);
            let cases = console.cases.iter().map(|c| c.name.as_str());
            let names = d.regs.iter().map(|r| r.name);
            let names = names.chain(d.stores.iter().map(|s| s.name));
            let names = names.chain(d.queues.iter().map(|q| q.name));
            let names = names.chain(d.lines.iter().copied());
            let names = names.chain(d.buttons.iter().copied());
            let names = names.chain(d.tags.iter().copied());
            let shown = console.paper.text().chain(rules).chain(cases);
            for text in shown.chain(names).chain(["FULL", "WORDS OUT:"]) {
                for c in text.chars().filter(|c| *c != ' ') {
                    assert!(crate::font::glyph(c) != block, "no {c:?} for {text}");
                }
            }
        }
    }

    #[test]
    fn every_device_fits_the_panel() {
        let right = LEFT + WIDTH;
        for (console, program) in consoles() {
            let (d, t) = (&program.device, program.title);
            assert!((1..=2).contains(&d.chips.len()), "{t}: chips");
            assert!(d.queues.len() <= 1, "{t}: queues");
            assert!(d.tags.len() <= TAGS.len(), "{t}: tags");
            let title = TITLE.0 + Gfx::text_width(t, 3.0);
            assert!(title <= right, "{t}: its name");

            // The chips stand clear of each other and of the wires.
            let mut floor = CHIPS_Y;
            for (c, case) in console.cases.iter().enumerate() {
                assert!(case.y >= floor, "{t}: {} overlaps", case.name);
                floor = case.y + case.h + GAP_Y;
                if c == 0 {
                    assert_eq!(console.band_y, floor, "{t}: the wires");
                    floor += BAND_H + GAP_Y;
                }
                // A chip's name stops short of its registers' lamps.
                let name = LEFT + INSET + Gfx::text_width(&case.name, 2.0);
                let own = |i: &usize| d.regs[*i].chip.0 == c;
                for i in (0..d.regs.len()).filter(own) {
                    let reg = &console.regs[i];
                    assert!(reg.x >= name + 14.0, "{t}: {}", reg.name);
                    let end = reg.x + lamps_width(reg.name, reg.modulus);
                    assert!(end <= right - INSET + 0.5, "{t}: {}", reg.name);
                    assert!(reg.y + LAMP.1 <= case.y + HEAD_H, "{t}: {}", reg.name);
                }
                let own = |i: &usize| d.stores[*i].chip.0 == c;
                for i in (0..d.stores.len()).filter(own) {
                    let bank = &console.stores[i];
                    let name = Gfx::text_width(bank.name, 1.5);
                    let count = Gfx::text_width("999", 3.0);
                    assert!(name + count + 30.0 <= bank.w, "{t}: {}", bank.name);
                    assert!(bank.x + bank.w <= right - INSET + 0.5, "{t}");
                    assert!(bank.y + STORE_H <= case.y + case.h, "{t}: {}", bank.name);
                }
            }
            assert_eq!(console.out_y, floor, "{t}: the strip");
            assert!(floor + CHIP + 8.0 <= KEYS_Y - 6.0, "{t}: the panel is full");

            if let Some(line) = &console.line {
                let (front, y) = console.cell(line, 0);
                // The mouth stands between the queue and the signal lines.
                assert!(front + CELL + 8.0 + 2.0 * ADVANCE <= LINES_X, "{t}");
                assert!(y + CELL + 10.0 <= console.band_y + BAND_H, "{t}");
                let label = Gfx::text_width(&format!("{} FULL", line.name), 1.5);
                assert!(LEFT + INSET + label + 12.0 <= LINES_X, "{t}");
            }
            for (i, wire) in console.wires.iter().enumerate() {
                let end = wire.x + 20.0 + Gfx::text_width(wire.name, 1.5);
                let next = console.wires.get(i + 1).map_or(right, |w| w.x);
                assert!(end <= next, "{t}: {}", wire.name);
            }
            for key in &console.keys {
                let name = Gfx::text_width(key.name, 2.0);
                assert!(name + 12.0 <= key.w, "{t}: {}", key.name);
            }
        }
        const { assert!(KEYS_Y + KEY_H + 3.0 <= LEDGER_Y - 6.0) };
        const { assert!(LEDGER_Y + 20.0 + 14.0 <= STAGE_H) };
        assert!(right <= crate::paper::PAPER.0);
        let worst = Gfx::text_width("1S KEYED: 999  WORDS OUT: 99", 2.0);
        assert!(worst + Gfx::text_width("  R: RESET", 1.5) <= WIDTH);
    }

    #[test]
    fn every_rule_is_written_out_in_its_own_chip() {
        for (console, program) in consoles() {
            let t = program.title;
            assert_eq!(console.rows.len(), program.device.rules.len(), "{t}");
            let mut floor = 0.0;
            for (row, rule) in console.rows.iter().zip(&program.device.rules) {
                assert!(!row.lines.is_empty(), "{t}: a rule is not written");
                assert!(row.y >= floor, "{t}: {:?} overlaps", row.lines);
                floor = row.y + row.lines.len() as f32 * RULE_STEP;
                let case = &console.cases[rule.chip.0];
                assert!(row.y >= case.y + HEAD_H, "{t}: {:?}", row.lines);
                assert!(floor <= case.y + case.h, "{t}: {:?}", row.lines);
                for line in &row.lines {
                    assert!(line.len() <= rule_cols(), "{t}: {line}");
                }
            }
        }
    }

    #[test]
    fn a_rule_reads_as_its_table_entry() {
        let p = acc13::program();
        let lines: Vec<String> = p
            .device
            .rules
            .iter()
            .map(|r| {
                let (when, ops) = describe(&p.device, r);
                format!("{when}: {ops}")
            })
            .collect();
        assert_eq!(
            lines,
            [
                "KEY 1: PUSH 1",
                "KEY 0: PUSH 0, PUSH 0",
                "KEY GO: SIGNAL NEXT",
                "DONE: SIGNAL NEXT",
                "ACK: COUNT+1",
                "COUNT WRAPS: PUSH 0, PUSH 1",
                "NEXT: READ BUS",
                "1 READ UNLESS ESC=1: ACC+1, SIGNAL ACK, SIGNAL DONE",
                "1 READ UNLESS ESC=0: ESC-1, RELEASE OUTPUT, SIGNAL DONE",
                "0 READ: ESC+1, SIGNAL DONE",
                "ESC WRAPS: ECHO 0",
            ]
        );
    }

    #[test]
    fn every_button_can_be_reached_and_no_two_share_a_key() {
        for (console, program) in consoles() {
            let t = program.title;
            for key in &console.keys {
                let own = Some(Action::Press(key.button));
                for x in [key.x + 1.0, key.x + key.w - 1.0] {
                    assert_eq!(console.hit(x, KEYS_Y + KEY_H / 2.0), own, "{t}");
                }
                let c = initial(key.name);
                let free = c != 'R' && c != TURN_KEY && !crate::menu::takes(c);
                assert!(free, "{t}: {}", key.name);
                assert_eq!(console.key(&c.to_string()), own, "{t}: {}", key.name);
            }
            let (x, y, ..) = crate::paper::RESET;
            assert_eq!(console.hit(x + 10.0, y + 10.0), Some(Action::Reset));
            assert_eq!(console.hit(LEFT + 10.0, CHIPS_Y + 40.0), None);
        }
    }

    #[test]
    fn keys_follow_the_device() {
        let (console, _) = played("");
        assert_eq!(console.key("1"), Some(Action::Press(acc13::ONE)));
        assert_eq!(console.key("0"), Some(Action::Press(acc13::ZERO)));
        assert_eq!(console.key("g"), Some(Action::Press(acc13::GO)));
        assert_eq!(console.key("r"), Some(Action::Reset));
        assert_eq!(console.key("t"), Some(Action::Turn));
        assert_eq!(console.key("x"), None);
        assert_eq!(console.key("Shift"), None);
    }

    #[test]
    fn what_is_shown_is_what_the_device_holds() {
        for tape in [
            "",
            "101",
            "111G",
            "1000",
            "1000G1G",
            "11100G",
            "11G11110G",
            "1000G010G",
            "1000G111111G",
        ] {
            let (console, session) = played(tape);
            let d = session.device();
            for (lamps, reg) in console.regs.iter().zip(&d.regs) {
                assert_eq!(lamps.value, reg.value, "{tape}: {}", reg.name);
            }
            for (bank, store) in console.stores.iter().zip(&d.stores) {
                assert_eq!(bank.count, store.count, "{tape}: {}", store.name);
            }
            let words: Vec<usize> = d.queues[0].words.iter().map(|t| t.0).collect();
            assert_eq!(console.line.as_ref().unwrap().words, words, "{tape}");
            assert_eq!(console.verdicts, session.verdicts(), "{tape}");
        }
    }

    #[test]
    fn what_the_last_press_put_out_is_on_the_strip_in_order() {
        let echo = Chip::Word(acc13::A_ZERO.0);
        let (console, _) = played("1000G010G");
        assert_eq!(console.out, [echo, Chip::Stored, echo]);
        // The next press clears it.
        let (console, _) = played("1000G010G1");
        assert_eq!(console.out, []);
    }

    #[test]
    fn a_strip_that_could_overflow_makes_way() {
        let (mut console, _) = played("");
        for _ in 0..out_room() + 3 {
            console.emit(Chip::Stored);
        }
        assert!(console.out.len() <= out_room());
        assert!(console.out.len() >= out_room() / 2);
    }

    /// The rule that fired is lit, a rule a guard stopped shows red with the
    /// lamp that stopped it, a line that was signalled is lit, and nothing
    /// else is.
    #[test]
    fn a_rule_lights_when_it_fires_and_shows_what_stopped_it() {
        let (mut console, mut session) = played("1");
        let events = session.press(acc13::GO);
        let audio = Audio::default();
        for row in &mut console.rows {
            (row.fired, row.stopped) = (0.0, 0.0);
        }
        for &event in &events {
            console.play(event, &audio);
        }
        for (i, row) in console.rows.iter().enumerate() {
            let fired = events.contains(&Event::Fired { rule: i });
            let stopped = events
                .iter()
                .any(|e| matches!(e, Event::Blocked { rule, .. } if *rule == i));
            assert_eq!(row.fired > 0.0, fired, "rule {i}");
            if !fired {
                assert_eq!(row.stopped > 0.0, stopped, "rule {i}");
            }
        }
        // The 1 was kept, and the rule that takes it for an order was
        // stopped by ESC at 0.
        assert!(console.rows[7].fired > 0.0 && console.rows[8].stopped > 0.0);
        let esc = &console.regs[acc13::ESC.0];
        assert!(esc.stopped > 0.0 && esc.guard == 0);
        for (i, wire) in console.wires.iter().enumerate() {
            let line = wm_computer::LineId(i);
            let signalled = events.contains(&Event::Signal { line });
            assert_eq!(wire.lit > 0.0, signalled, "{}", wire.name);
        }
    }

    /// A full bus is a good hundred events. All of them are shown, in a few
    /// seconds, and a challenge is only ticked when the last is out.
    #[test]
    fn a_full_bus_is_played_through_briskly() {
        let (mut console, mut session) = played("1000G111111");
        let audio = Audio::default();
        console.enqueue(session.press(acc13::GO));
        let events = console.queue.len();
        assert!(events > 100, "{events}");
        let mut frames = 0;
        while !console.settled() {
            assert_eq!(console.verdicts[6], Verdict::Open);
            console.update(1.0 / 60.0, &audio, &session);
            frames += 1;
            assert!(frames < 10 * 60, "still playing after ten seconds");
        }
        console.update(1.0 / 60.0, &audio, &session);
        assert_eq!(console.verdicts[6], Verdict::Broken);
        assert_eq!(console.out, [Chip::Stored; 3]);
        assert_eq!(console.stores[acc13::ACC.0].count, 6);
    }
}
