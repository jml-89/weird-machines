//! A device as the operator sees it: a front panel. The computer crate has
//! already decided what happened; this plays its events back at a pace the
//! eye and ear can follow, and shows whatever has been played so far.
//!
//! Where the clockwork is drawn cut away, a computer is read off its panel:
//! a row of lamps for each register, the queue as a line of cells with its
//! front at the right, a counter for each store, what came out of the last
//! press, and the rule table itself. A rule lights when it fires, and shows
//! red when a guard stops it, with the lamp that stopped it.
//!
//! Nothing here is particular to one device. The panel is laid out from the
//! device's own table, and a button's key is its name's first character.

use std::collections::VecDeque;

use wm_computer::{
    ButtonId, Challenge, Dest, Device, Dir, Event, Goal, Op, Program, Rule, Session, Trigger,
    Verdict,
};

use crate::audio::{Audio, Sound};
use crate::font::ADVANCE;
use crate::gfx::{alpha, rgb, Gfx, Rgba, STAGE_H, STAGE_W};
use crate::paper::{clip, Mark, Paper, Sheet, Skin};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Press(ButtonId),
    Reset,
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
const REGS_Y: f32 = 66.0;
const REG_H: f32 = 64.0;
/// A register's lamps: their size, and the distance from one to the next.
const LAMP: (f32, f32) = (16.0, 22.0);
const LAMP_STEP: f32 = 20.0;
const QUEUE_Y: f32 = 144.0;
/// The queue's cells lie in this much of the panel's width.
const QUEUE_W: f32 = 232.0;
const CELL: f32 = 34.0;
/// The stores stand beside the queue, from here to the panel's right edge.
const STORES_X: f32 = 300.0;
const STORE_H: f32 = 60.0;
const OUT_Y: f32 = 214.0;
const OUT_X: f32 = 80.0;
const CHIP: f32 = 18.0;
const CHIP_STEP: f32 = 22.0;
const RULES_Y: f32 = 250.0;
const RULE_SCALE: f32 = 1.5;
const RULE_STEP: f32 = 16.0;
/// How far the second line of a rule is set in, in characters.
const RULE_INDENT: usize = 5;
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

struct Lamps {
    name: &'static str,
    modulus: u8,
    /// Its value, as far as has been played back.
    value: u8,
    x: f32,
    w: f32,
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
    step: f32,
    moved: f32,
    refused: f32,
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
    /// A word of this tag, let out of the queue.
    Word(usize),
    /// A word released from a store.
    Stored,
}

pub struct Console {
    title: &'static str,
    paper: Paper,
    keys: Vec<Key>,
    regs: Vec<Lamps>,
    stores: Vec<Bank>,
    /// The device's queue, if it has one.
    line: Option<Line>,
    rows: Vec<Row>,
    tags: Vec<&'static str>,
    /// What the press being played back has let out, oldest first.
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
    (WIDTH / (ADVANCE * RULE_SCALE)) as usize
}

/// How many things the OUT strip has places for.
fn out_room() -> usize {
    ((LEFT + WIDTH - OUT_X) / CHIP_STEP) as usize
}

/// A rule as the panel writes it: when it answers and what stops it, then
/// what it does.
fn describe(d: &Device, rule: &Rule) -> (String, String) {
    let reg = |r: wm_computer::RegId| d.regs[r.0].name;
    let dest = |to: Dest| match to {
        Dest::Store(s) => d.stores[s.0].name,
        Dest::Out => "OUT",
    };
    let mut when = match rule.on {
        Trigger::Press(b) => format!("KEY {}", d.buttons[b.0]),
        Trigger::Wrap { reg: r, dir } => {
            let way = if dir == Dir::Up { "WRAPS" } else { "BORROWS" };
            format!("{} {way}", reg(r))
        }
        Trigger::Popped { queue, tag } => {
            format!("{} LEAVES {}", d.tags[tag.0], d.queues[queue.0].name)
        }
        Trigger::Arrived { at } => format!("WORD AT {}", dest(at)),
        Trigger::Empty { queue } => format!("{} DRY", d.queues[queue.0].name),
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
            Op::Dispense { store } => format!("EMIT {}", d.stores[store.0].name),
            Op::Push { tag, .. } => format!("PUSH {}", d.tags[tag.0]),
            Op::Pop { to, .. } => format!("POP>{}", dest(to)),
            Op::Move { store, queue, tag } => format!(
                "{}>{} AS {}",
                d.stores[store.0].name, d.queues[queue.0].name, d.tags[tag.0]
            ),
        })
        .collect();
    (when, ops.join(", "))
}

/// The spec sheet: what it promises first, then what one press is to be
/// made to emit.
fn sheet(program: &Program) -> Sheet<'_> {
    let is_burst = |c: &&Challenge| matches!(c.goal, Goal::Burst { .. });
    let challenges = &program.challenges;
    let claims = challenges.iter().take_while(|c| !is_burst(c)).count();
    let brief = match challenges.get(claims).map(|c| &c.goal) {
        Some(Goal::Burst { button, .. }) => format!(
            "CHALLENGES. ONE PRESS OF {} TO EMIT EACH, WITH YOUR BALANCE OF {}S EVEN OR UP:",
            program.device.buttons[button.0], program.device.tags[program.conserved.0]
        ),
        _ => String::new(),
    };
    let text = |c: &Challenge| c.text;
    Sheet {
        heading: "SPEC SHEET",
        title: program.title,
        text: program.spec,
        claims: challenges[..claims].iter().map(text).collect(),
        brief,
        tasks: challenges[claims..].iter().map(text).collect(),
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
        let regs = (0..d.regs.len())
            .map(|i| {
                let (x, w) = spread(i, d.regs.len(), LEFT, WIDTH);
                Lamps {
                    name: d.regs[i].name,
                    modulus: d.regs[i].modulus,
                    value: d.regs[i].value,
                    x,
                    w,
                    glow: 0.0,
                    guard: 0,
                    stopped: 0.0,
                }
            })
            .collect();
        let stores = (0..d.stores.len())
            .map(|i| {
                let (x, w) = spread(i, d.stores.len(), STORES_X, LEFT + WIDTH - STORES_X);
                Bank {
                    name: d.stores[i].name,
                    count: d.stores[i].count,
                    x,
                    w,
                    gained: 0.0,
                    gave: 0.0,
                    refused: 0.0,
                }
            })
            .collect();
        // A device with more queues than the panel has room for fails the
        // tests; it is not worth a panic on the stage.
        let line = d.queues.first().map(|q| Line {
            name: q.name,
            cap: q.cap,
            words: q.words.iter().map(|t| t.0).collect(),
            step: (QUEUE_W / q.cap.max(1) as f32).min(CELL + 4.0),
            moved: 0.0,
            refused: 0.0,
        });

        let cols = rule_cols();
        let mut y = RULES_Y + 16.0;
        let rows = d
            .rules
            .iter()
            .enumerate()
            .map(|(i, rule)| {
                let (when, ops) = describe(d, rule);
                let whole = format!("{i:02} {when}: {ops}");
                let lines = if whole.len() <= cols {
                    vec![whole]
                } else {
                    let indent = " ".repeat(RULE_INDENT);
                    vec![format!("{i:02} {when}:"), format!("{indent}{ops}")]
                };
                let row = Row {
                    y,
                    fired: 0.0,
                    stopped: 0.0,
                    lines,
                };
                y += row.lines.len() as f32 * RULE_STEP;
                row
            })
            .collect();

        Console {
            title: program.title,
            paper: Paper::new(&sheet(program), SKIN),
            keys,
            regs,
            stores,
            line,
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
            Paper::resets(x, y).then_some(Action::Reset)
        }
    }

    /// What this key does: the first character of a button's name presses
    /// it, and R resets.
    pub fn key(&self, key: &str) -> Option<Action> {
        let mut chars = key.chars();
        let (Some(c), None) = (chars.next(), chars.next()) else {
            return None;
        };
        let c = c.to_ascii_uppercase();
        if let Some(key) = self.keys.iter().find(|k| initial(k.name) == c) {
            Some(Action::Press(key.button))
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
            fade(&mut line.refused, 0.5);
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
                // is a clock doing its work, and no cause for alarm.
                if self.regs.get(reg.0).is_some_and(|r| r.modulus > 2) {
                    audio.play(Sound::Wrap);
                }
                0.0
            }
            Event::Dispensed { store, remaining } => {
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
                0.25
            }
            Event::Pop { tag, to, .. } => {
                if let Some(line) = &mut self.line {
                    line.words.pop_front();
                    line.moved = 1.0;
                }
                match to {
                    Dest::Store(store) => {
                        if let Some(bank) = self.stores.get_mut(store.0) {
                            bank.count += 1;
                            bank.gained = 1.0;
                        }
                        audio.play(Sound::Keep);
                    }
                    Dest::Out => {
                        self.emit(Chip::Word(tag.0));
                        audio.play(Sound::Drop);
                    }
                }
                0.2
            }
            Event::Empty { .. } => {
                if let Some(line) = &mut self.line {
                    line.refused = 1.0;
                }
                audio.play(Sound::Hollow);
                0.16
            }
            Event::Move {
                store,
                tag,
                remaining,
                ..
            } => {
                if let Some(bank) = self.stores.get_mut(store.0) {
                    bank.count = remaining;
                    bank.gave = 1.0;
                }
                if let Some(line) = &mut self.line {
                    line.words.push_back(tag.0);
                    line.moved = 1.0;
                }
                audio.play(Sound::Lift);
                0.22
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

        for reg in &self.regs {
            self.draw_reg(g, reg);
        }
        if let Some(line) = &self.line {
            self.draw_line(g, line);
        }
        for bank in &self.stores {
            self.draw_bank(g, bank);
        }
        self.draw_out(g);
        self.draw_rules(g);
        for key in &self.keys {
            self.draw_key(g, key);
        }
        self.draw_ledger(g, session);
        self.draw_paper(g, session);
    }

    fn draw_reg(&self, g: &mut Gfx, reg: &Lamps) {
        g.rrect(reg.x, REGS_Y, reg.w, REG_H, 6.0, PANEL);
        g.text(reg.x + 8.0, REGS_Y + 8.0, 2.0, TEXT, reg.name);
        for v in 0..reg.modulus {
            let x = reg.x + 8.0 + f32::from(v) * LAMP_STEP;
            let y = REGS_Y + 32.0;
            if v == reg.guard && reg.stopped > 0.0 {
                let edge = alpha(RED, reg.stopped);
                g.rrect(x - 2.0, y - 2.0, LAMP.0 + 4.0, LAMP.1 + 4.0, 4.0, edge);
            }
            let lit = v == reg.value;
            let fill = if lit {
                mix(PHOSPHOR, rgb(0xffffff), reg.glow * 0.7)
            } else {
                DARK
            };
            g.rrect(x, y, LAMP.0, LAMP.1, 3.0, fill);
            let ink = if lit { DARK } else { DIM };
            g.text_centred(x + LAMP.0 / 2.0, y + 4.0, 2.0, ink, &v.to_string());
        }
    }

    /// Where the cell `i` places back from the queue's front is.
    fn cell(line: &Line, i: usize) -> (f32, f32) {
        let x = LEFT + (line.cap - 1 - i.min(line.cap - 1)) as f32 * line.step;
        (x, QUEUE_Y + 16.0)
    }

    fn draw_line(&self, g: &mut Gfx, line: &Line) {
        let label = mix(TEXT, RED, line.refused);
        g.text(LEFT, QUEUE_Y, 1.5, label, line.name);
        for i in 0..line.cap {
            let (x, y) = Self::cell(line, i);
            g.rrect(x, y, CELL, CELL, 4.0, mix(EDGE, RED, line.refused));
            g.rrect(x + 1.5, y + 1.5, CELL - 3.0, CELL - 3.0, 3.0, PANEL);
            if let Some(&tag) = line.words.get(i) {
                let colour = TAGS[tag % TAGS.len()];
                g.rrect(x + 4.0, y + 4.0, CELL - 8.0, CELL - 8.0, 3.0, colour);
                let name = initial(self.tags[tag]).to_string();
                g.text_centred(x + CELL / 2.0, y + 10.0, 2.0, DARK, &name);
            }
        }
        let (back, y) = Self::cell(line, line.cap - 1);
        let (front, _) = Self::cell(line, 0);
        g.text(back, y + CELL + 3.0, 1.0, HINT, "BACK");
        let w = Gfx::text_width("FRONT", 1.0);
        g.text(front + CELL - w, y + CELL + 3.0, 1.0, HINT, "FRONT");
        // The queue's mouth: lit as a word goes in or out.
        let mouth = mix(HINT, PHOSPHOR, line.moved);
        g.text(front + CELL + 8.0, y + 10.0, 2.0, mouth, ">");
    }

    fn draw_bank(&self, g: &mut Gfx, bank: &Bank) {
        let y = QUEUE_Y + 2.0;
        let edge = mix(mix(EDGE, PHOSPHOR, bank.gained), RED, bank.refused);
        g.rrect(bank.x, y, bank.w, STORE_H, 6.0, mix(edge, AMBER, bank.gave));
        g.rrect(
            bank.x + 2.0,
            y + 2.0,
            bank.w - 4.0,
            STORE_H - 4.0,
            5.0,
            PANEL,
        );
        g.text(bank.x + 8.0, y + 8.0, 1.5, TEXT, bank.name);
        let count = bank.count.to_string();
        let ink = if bank.count == 0 { DIM } else { PHOSPHOR };
        g.text_centred(bank.x + bank.w / 2.0, y + 28.0, 3.0, ink, &count);
    }

    fn draw_out(&self, g: &mut Gfx) {
        g.text(LEFT, OUT_Y + 2.0, 2.0, TEXT, "OUT");
        let width = out_room() as f32 * CHIP_STEP;
        g.rrect(
            OUT_X - 4.0,
            OUT_Y - 4.0,
            width + 4.0,
            CHIP + 8.0,
            4.0,
            PANEL,
        );
        for (i, chip) in self.out.iter().enumerate() {
            let x = OUT_X + i as f32 * CHIP_STEP;
            let (colour, name) = match *chip {
                Chip::Word(tag) => (TAGS[tag % TAGS.len()], initial(self.tags[tag])),
                Chip::Stored => (PHOSPHOR, 'W'),
            };
            g.rrect(x, OUT_Y, CHIP, CHIP, 3.0, colour);
            g.text_centred(x + CHIP / 2.0, OUT_Y + 4.0, 1.5, DARK, &name.to_string());
        }
    }

    fn draw_rules(&self, g: &mut Gfx) {
        g.text(LEFT, RULES_Y, 1.5, HINT, "RULES");
        let key = "LIT: FIRED. RED: STOPPED BY A GUARD.";
        let w = Gfx::text_width(key, 1.0);
        g.text(LEFT + WIDTH - w, RULES_Y + 2.0, 1.0, HINT, key);
        for row in &self.rows {
            let colour = mix(mix(TEXT, RED, row.stopped), AMBER, row.fired);
            let height = row.lines.len() as f32 * RULE_STEP - 3.0;
            let mark = if row.fired >= row.stopped {
                alpha(AMBER, row.fired)
            } else {
                alpha(RED, row.stopped)
            };
            g.rect(LEFT - 7.0, row.y, 3.0, height, mark);
            for (i, line) in row.lines.iter().enumerate() {
                let y = row.y + i as f32 * RULE_STEP;
                g.text(LEFT, y, RULE_SCALE, colour, line);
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

    /// Under the keys: how the operator stands with the device, and every
    /// button pressed so far.
    fn draw_ledger(&self, g: &mut Gfx, session: &Session) {
        let (x, y) = (LEFT, LEDGER_Y);
        let device = session.device();
        let tag = device.tags[session.program().conserved.0];
        let held = session.held();
        let (colour, standing) = match held {
            0 => (HINT, "EVEN".to_string()),
            1.. => (TEXT, format!("{held} DOWN")),
            _ => (AMBER, format!("{} UP", held.unsigned_abs())),
        };
        let balance = format!("BALANCE OF {tag}S: {standing}");
        g.text(x, y, 2.0, colour, &balance);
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
                }
            })
            .collect();
        self.paper.draw(g, &marks);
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
            crate::paper::tests::check(&console.paper, program.title, rows, "111111G01G");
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
            let names = d.regs.iter().map(|r| r.name);
            let names = names.chain(d.stores.iter().map(|s| s.name));
            let names = names.chain(d.queues.iter().map(|q| q.name));
            let names = names.chain(d.buttons.iter().copied());
            let names = names.chain(d.tags.iter().copied());
            for text in console.paper.text().chain(rules).chain(names) {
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
            assert!(d.queues.len() <= 1, "{t}: queues");
            assert!(d.stores.len() <= 2, "{t}: stores");
            assert!(d.tags.len() <= TAGS.len(), "{t}: tags");
            let title = TITLE.0 + Gfx::text_width(t, 3.0);
            assert!(title <= right, "{t}: its name");
            for reg in &console.regs {
                let lamps = f32::from(reg.modulus) * LAMP_STEP;
                assert!(
                    lamps + 12.0 <= reg.w,
                    "{t}: {} has too many values",
                    reg.name
                );
                let name = Gfx::text_width(reg.name, 2.0);
                assert!(name + 16.0 <= reg.w, "{t}: {}", reg.name);
            }
            for bank in &console.stores {
                let name = Gfx::text_width(bank.name, 1.5);
                assert!(name + 16.0 <= bank.w, "{t}: {}", bank.name);
                assert!(bank.x + bank.w <= right, "{t}: {}", bank.name);
            }
            if let Some(line) = &console.line {
                assert!(line.step >= CELL, "{t}: the queue's cells overlap");
                let (front, _) = Console::cell(line, 0);
                // The mouth stands between the queue and the stores.
                assert!(front + CELL + 8.0 + 2.0 * ADVANCE <= STORES_X, "{t}");
            }
            const { assert!(QUEUE_Y + 16.0 + CELL + 10.0 <= OUT_Y - 4.0) };
            const { assert!(OUT_Y + CHIP + 4.0 <= RULES_Y) };
            for key in &console.keys {
                let name = Gfx::text_width(key.name, 2.0);
                assert!(name + 12.0 <= key.w, "{t}: {}", key.name);
            }
        }
        const { assert!(KEYS_Y + KEY_H + 3.0 <= LEDGER_Y - 6.0) };
        const { assert!(LEDGER_Y + 20.0 + 14.0 <= STAGE_H) };
        assert!(right <= crate::paper::PAPER.0);
        let worst = Gfx::text_width("BALANCE OF 1S: 100 DOWN", 2.0);
        assert!(worst + Gfx::text_width("  R: RESET", 1.5) <= WIDTH);
    }

    #[test]
    fn every_rule_is_written_out_and_the_table_clears_the_keys() {
        for (console, program) in consoles() {
            let t = program.title;
            assert_eq!(console.rows.len(), program.device.rules.len(), "{t}");
            let mut floor = RULES_Y + 12.0;
            for row in &console.rows {
                assert!(row.y >= floor, "{t}: {:?} overlaps", row.lines);
                floor = row.y + row.lines.len() as f32 * RULE_STEP;
                for line in &row.lines {
                    assert!(line.len() <= rule_cols(), "{t}: {line}");
                }
            }
            assert!(floor <= KEYS_Y - 6.0, "{t}: the table runs to {floor}");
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
        assert_eq!(lines[0], "KEY 1: PUSH 1");
        assert_eq!(lines[2], "KEY GO UNLESS RUN=1: RUN+1, CLOCK+2");
        assert_eq!(lines[5], "CLOCK WRAPS UNLESS GATE=1: POP>ACC");
        assert_eq!(lines[7], "0 LEAVES QUEUE UNLESS GATE=1: GATE+1");
        assert_eq!(
            lines[12],
            "WORD AT OUT UNLESS RUN=0 OR COUNT=0: COUNT-1, ACC>QUEUE AS 1, GATE+1"
        );
        assert_eq!(lines[13], "COUNT WRAPS: EMIT OUTPUT");
        assert_eq!(lines[16], "QUEUE DRY UNLESS RUN=0: RUN-1");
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
                assert!(c != 'R' && !crate::menu::takes(c), "{t}: {}", key.name);
                assert_eq!(console.key(&c.to_string()), own, "{t}: {}", key.name);
            }
            let (x, y, ..) = crate::paper::RESET;
            assert_eq!(console.hit(x + 10.0, y + 10.0), Some(Action::Reset));
            assert_eq!(console.hit(LEFT + 10.0, RULES_Y + 40.0), None);
        }
    }

    #[test]
    fn keys_follow_the_device() {
        let (console, _) = played("");
        assert_eq!(console.key("1"), Some(Action::Press(acc13::ONE)));
        assert_eq!(console.key("0"), Some(Action::Press(acc13::ZERO)));
        assert_eq!(console.key("g"), Some(Action::Press(acc13::GO)));
        assert_eq!(console.key("S"), Some(Action::Press(acc13::STEP)));
        assert_eq!(console.key("r"), Some(Action::Reset));
        assert_eq!(console.key("x"), None);
        assert_eq!(console.key("Shift"), None);
    }

    #[test]
    fn what_is_shown_is_what_the_device_holds() {
        for tape in [
            "",
            "101",
            "11G",
            "1G1S",
            "01G",
            "010G01G",
            "0100GS11G",
            "000000 1",
        ] {
            let tape: String = tape.chars().filter(|c| *c != ' ').collect();
            let (console, session) = played(&tape);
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
    fn what_the_last_press_let_out_is_on_the_strip_in_order() {
        let one = Chip::Word(acc13::A_ONE.0);
        let zero = Chip::Word(acc13::A_ZERO.0);
        let (console, _) = played("000G110G");
        assert_eq!(console.out, [one, one, zero, Chip::Stored]);
        // The next press clears it.
        let (console, _) = played("000G110G1");
        assert_eq!(console.out, []);
    }

    /// The rule that fired is lit, a rule a guard stopped shows red with the
    /// lamp that stopped it, and nothing else is.
    #[test]
    fn a_rule_lights_when_it_fires_and_shows_what_stopped_it() {
        let (mut console, mut session) = played("1G");
        // RUN came back to 0 and the gate is at 0: STEP's first rule fires
        // and ticks the clock, its second sets the gate.
        let events = session.press(acc13::STEP);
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
        assert!(events.contains(&Event::Fired { rule: 3 }));
    }

    /// Six one-bits in ACC and one behind a zero-bit: eight one-bits back,
    /// in well over a hundred events. All of them are shown, in a few
    /// seconds, and the challenge is only ticked when the last is out.
    #[test]
    fn a_long_loop_is_played_through_briskly() {
        let (mut console, mut session) = played("111111G01");
        let audio = Audio::default();
        console.enqueue(session.press(acc13::GO));
        let events = console.queue.len();
        assert!(events > 100, "{events}");
        let mut frames = 0;
        while !console.settled() {
            assert_eq!(console.verdicts[7], Verdict::Open);
            console.update(1.0 / 60.0, &audio, &session);
            frames += 1;
            assert!(frames < 12 * 60, "still playing after twelve seconds");
        }
        console.update(1.0 / 60.0, &audio, &session);
        assert_eq!(console.verdicts[7], Verdict::Broken);
        assert_eq!(console.out, [Chip::Word(acc13::A_ONE.0); 8]);
        assert_eq!(console.stores[acc13::ACC.0].count, 0);
    }

    #[test]
    fn a_strip_that_could_overflow_makes_way() {
        // Thirty one-bits in ACC, and a loop that gives them all back.
        let (console, _) = played(&format!("{}01G", "111111G".repeat(5)));
        assert!(console.out.len() <= out_room());
        assert!(console.out.len() >= out_room() / 2);
    }
}
