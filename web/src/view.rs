//! The gumball vendor as the player sees it. The kernel has already decided
//! what happened; this plays its events back at a pace the eye and ear can
//! follow, and draws whatever has been played so far.

use std::collections::VecDeque;
use std::f32::consts::TAU;

use wm_kernel::gumball::{COIN, CREDIT_PLACES, GLOBE_HOLDS, KNOB};
use wm_kernel::{Dir, Event, InputId, Session, Verdict};

use crate::audio::{Audio, Sound};
use crate::gfx::{alpha, rgb, Gfx, Rgba, Xf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Input(InputId),
    Reset,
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
const MACHINE_X: f32 = 380.0;
const GLOBE: (f32, f32, f32) = (MACHINE_X, 160.0, 125.0);
const DIAL: (f32, f32, f32) = (MACHINE_X, 424.0, 76.0);
const SLOT: (f32, f32, f32, f32) = (272.0, 524.0, 56.0, 56.0);
const KNOB_AT: (f32, f32, f32) = (460.0, 552.0, 30.0);
const CHUTE: (f32, f32) = (MACHINE_X, 556.0);
const TRAY_Y: f32 = 662.0;
const PAPER: (f32, f32, f32, f32) = (800.0, 36.0, 444.0, 648.0);
const PAPER_PAD: f32 = 26.0;
const PAPER_COLS: usize = 32;
const RESET: (f32, f32, f32, f32) = (826.0, 628.0, 132.0, 34.0);

const FALL_SECS: f32 = 0.45;

/// Where each gumball rests in the globe, bottom row first, relative to the
/// globe's centre. The last one listed is the first to go.
const PILE: [(f32, f32); GLOBE_HOLDS as usize] = [
    (-63.0, 76.0),
    (-21.0, 76.0),
    (21.0, 76.0),
    (63.0, 76.0),
    (-42.0, 39.6),
    (0.0, 39.6),
    (42.0, 39.6),
    (-21.0, 3.2),
    (21.0, 3.2),
    (0.0, -33.2),
];

fn tray_slot(i: u32) -> (f32, f32) {
    (200.0 + i as f32 * 40.0, TRAY_Y)
}

pub struct View {
    queue: VecDeque<Event>,
    /// Seconds until the next queued event is played.
    wait: f32,
    /// The credit wheel's position counted in clicks without wrapping, so the
    /// drawn wheel turns the way the mechanism did.
    credit_goal: f32,
    credit: f32,
    in_globe: u32,
    in_tray: u32,
    /// Progress, 0 to 1, of the gumball on its way to the tray.
    falling: Option<f32>,
    /// Progress, 0 to 1, of the coin going into the slot.
    coin: Option<f32>,
    knob_goal: f32,
    knob: f32,
    /// These three fade from 1 to 0 after the thing they mark.
    knob_shake: f32,
    wrap_glow: f32,
    pawl_flash: f32,
    verdict: Verdict,
    clock: f32,
}

impl View {
    pub fn new() -> View {
        View {
            queue: VecDeque::new(),
            wait: 0.0,
            credit_goal: 0.0,
            credit: 0.0,
            in_globe: GLOBE_HOLDS,
            in_tray: 0,
            falling: None,
            coin: None,
            knob_goal: 0.0,
            knob: 0.0,
            knob_shake: 0.0,
            wrap_glow: 0.0,
            pawl_flash: 0.0,
            verdict: Verdict::Open,
            clock: 0.0,
        }
    }

    pub fn enqueue(&mut self, events: Vec<Event>) {
        self.queue.extend(events);
    }

    /// Which control, if any, is at this point of the stage.
    pub fn hit(&self, x: f32, y: f32) -> Option<Action> {
        let inside = |(rx, ry, rw, rh): (f32, f32, f32, f32), pad: f32| {
            x >= rx - pad && x <= rx + rw + pad && y >= ry - pad && y <= ry + rh + pad
        };
        let (kx, ky, kr) = KNOB_AT;
        if inside(SLOT, 8.0) {
            Some(Action::Input(COIN))
        } else if (x - kx).hypot(y - ky) <= kr + 12.0 {
            Some(Action::Input(KNOB))
        } else if inside(RESET, 0.0) {
            Some(Action::Reset)
        } else {
            None
        }
    }

    pub fn update(&mut self, dt: f32, audio: &Audio, session: &Session) {
        self.clock += dt;

        // Catch up faster when the player is ahead of the playback.
        let pace = match self.queue.len() {
            0..=4 => 1.0,
            5..=12 => 1.8,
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
        self.credit += (self.credit_goal - self.credit) * ease(26.0);
        self.knob += (self.knob_goal - self.knob) * ease(14.0);
        self.knob_shake = (self.knob_shake - dt / 0.3).max(0.0);
        self.wrap_glow = (self.wrap_glow - dt / 0.9).max(0.0);
        self.pawl_flash = (self.pawl_flash - dt / 0.4).max(0.0);
        self.coin = self.coin.map(|t| t + dt / 0.18).filter(|&t| t < 1.0);
        if let Some(t) = self.falling {
            let t = t + dt * pace / FALL_SECS;
            if t < 1.0 {
                self.falling = Some(t);
            } else {
                self.land();
            }
        }

        // Only pass judgement once everything the player did has been shown.
        if self.queue.is_empty() && self.falling.is_none() {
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

    fn land(&mut self) {
        if self.falling.take().is_some() {
            self.in_tray += 1;
        }
    }

    /// Show and sound one event; returns how long to dwell on it, in seconds.
    fn play(&mut self, event: Event, audio: &Audio) -> f32 {
        match event {
            Event::Input { input } if input == COIN => {
                self.coin = Some(0.0);
                audio.play(Sound::Coin);
                0.16
            }
            Event::Input { .. } => 0.0,
            Event::Click { dir, .. } => {
                let step = match dir {
                    Dir::Forward => 1.0,
                    Dir::Back => -1.0,
                };
                self.credit_goal += step;
                // The knob is what winds the wheel back, so it turns with it.
                if dir == Dir::Back {
                    self.knob_goal += TAU / 4.0;
                }
                audio.play(Sound::Tick(dir));
                0.11
            }
            Event::Wrap { .. } => {
                self.wrap_glow = 1.0;
                audio.play(Sound::Wrap);
                0.0
            }
            Event::Drop { remaining, .. } => {
                self.land();
                self.in_globe = remaining;
                self.falling = Some(0.0);
                audio.play(Sound::Drop);
                0.28
            }
            Event::Empty { .. } => {
                audio.play(Sound::Hollow);
                0.2
            }
            Event::Blocked { .. } => {
                self.knob_shake = 1.0;
                self.pawl_flash = 1.0;
                audio.play(Sound::Blocked);
                0.25
            }
            Event::Jam => {
                audio.play(Sound::Jam);
                0.4
            }
        }
    }

    pub fn draw(&self, g: &mut Gfx, session: &Session) {
        g.rect(0.0, 0.0, crate::gfx::STAGE_W, crate::gfx::STAGE_H, BACKDROP);
        g.rect(130.0, 690.0, 500.0, 6.0, SHELF);
        g.text_centred(
            MACHINE_X,
            702.0,
            2.0,
            HINT,
            "C: COIN    K: KNOB    R: RESET",
        );

        self.draw_globe(g);
        self.draw_body(g);
        self.draw_dial(g);
        self.draw_controls(g);
        self.draw_tray(g);
        self.draw_paper(g, session);
    }

    fn draw_globe(&self, g: &mut Gfx) {
        let (cx, cy, r) = GLOBE;
        g.rrect(cx - 30.0, cy - r - 14.0, 60.0, 22.0, 7.0, RED_DARK);
        g.circle(cx, cy, r + 4.0, GLASS_RIM);
        g.circle(cx, cy, r, GLASS);
        for (i, (dx, dy)) in PILE.iter().enumerate().take(self.in_globe as usize) {
            ball(g, cx + dx, cy + dy, 21.0, BALLS[i % BALLS.len()]);
        }
        // A little shine on the glass.
        g.circle(cx - 52.0, cy - 62.0, 26.0, alpha(WHITE, 0.07));
        g.circle(cx - 60.0, cy - 70.0, 10.0, alpha(WHITE, 0.12));
    }

    fn draw_body(&self, g: &mut Gfx) {
        g.rrect(MACHINE_X - 80.0, 274.0, 160.0, 32.0, 8.0, BRASS_DARK);
        g.rrect(MACHINE_X - 74.0, 278.0, 148.0, 10.0, 5.0, BRASS);
        g.rrect(MACHINE_X - 140.0, 298.0, 280.0, 302.0, 24.0, RED);
        g.rrect(MACHINE_X - 175.0, 596.0, 350.0, 24.0, 6.0, STEEL);
    }

    fn draw_dial(&self, g: &mut Gfx) {
        let (cx, cy, r) = DIAL;
        let places = CREDIT_PLACES as f32;
        let turn = -self.credit * TAU / places;

        g.text_centred(cx, 310.0, 2.0, CREAM, "CREDIT");
        g.circle(cx, cy, r + 9.0, RED_DARK);
        if self.wrap_glow > 0.0 {
            g.circle(cx, cy, r + 9.0, alpha(ALARM, self.wrap_glow));
        }
        g.circle(cx, cy, r + 5.0, BRASS_DARK);
        g.circle(cx, cy, r, WHEEL);

        // The wheel's one notch. It sits a quarter turn on from the 0, so it
        // meets the pawl, at three o'clock, exactly when 0 is under the pointer.
        g.xf = Xf::pivot(cx, cy, turn + TAU / 4.0);
        g.rect(-8.0, -r - 1.0, 16.0, 13.0, INK);
        for d in 0..CREDIT_PLACES {
            g.xf = Xf::pivot(cx, cy, turn + d as f32 * TAU / places);
            let digit = char::from(b'0' + d).to_string();
            g.text_centred(0.0, -r + 16.0, 3.0, INK, &digit);
            g.rect(-1.0, -r + 44.0, 2.0, 8.0, INK_SOFT);
        }
        g.xf = Xf::IDENTITY;

        g.circle(cx, cy, 15.0, BRASS_DARK);
        g.circle(cx, cy, 6.0, INK);
        g.tri(
            (cx - 11.0, cy - r - 18.0),
            (cx + 11.0, cy - r - 18.0),
            (cx, cy - r + 2.0),
            CREAM,
        );

        // The pawl drops into the notch whenever the wheel rests at 0.
        let nearest = self.credit.round();
        let seated = (self.credit - nearest).abs() < 0.2 && nearest.rem_euclid(places) == 0.0;
        let tip = if seated { cx + r - 10.0 } else { cx + r + 6.0 };
        let colour = if self.pawl_flash > 0.0 {
            mix(BRASS, ALARM, self.pawl_flash)
        } else {
            BRASS
        };
        g.rect(tip, cy - 5.0, cx + r + 44.0 - tip, 10.0, colour);
        g.circle(cx + r + 44.0, cy, 8.0, BRASS_DARK);
        g.text(cx + r + 14.0, cy + 14.0, 1.5, CREAM, "PAWL");
    }

    fn draw_controls(&self, g: &mut Gfx) {
        let (sx, sy, sw, sh) = SLOT;
        g.rrect(sx, sy, sw, sh, 8.0, BRASS_DARK);
        g.rrect(sx + 4.0, sy + 4.0, sw - 8.0, sh - 8.0, 6.0, BRASS);
        g.rect(sx + sw / 2.0 - 4.0, sy + 10.0, 8.0, sh - 20.0, STEEL_DARK);
        g.text_centred(sx + sw / 2.0, sy + sh + 4.0, 1.5, CREAM, "COIN");
        if let Some(t) = self.coin {
            let y = sy - 34.0 + t * 58.0;
            g.circle(sx + sw / 2.0, y, 13.0, alpha(BRASS_DARK, 1.0 - t * t));
            g.circle(sx + sw / 2.0, y, 10.0, alpha(BRASS, 1.0 - t * t));
        }

        let (cx, cy) = CHUTE;
        g.rrect(cx - 28.0, cy - 28.0, 56.0, 52.0, 8.0, STEEL_DARK);
        g.rect(cx - 22.0, cy - 22.0, 44.0, 3.0, STEEL);

        let (kx, ky, kr) = KNOB_AT;
        let wobble = (self.clock * 60.0).sin() * 0.18 * self.knob_shake;
        g.circle(kx, ky, kr + 3.0, BRASS_DARK);
        g.circle(kx, ky, kr - 1.0, BRASS);
        g.xf = Xf::pivot(kx, ky, self.knob + wobble);
        g.rrect(-7.0, -kr - 3.0, 14.0, 2.0 * kr + 6.0, 6.0, STEEL_DARK);
        g.xf = Xf::IDENTITY;
        g.text_centred(kx, ky + kr + 6.0, 1.5, CREAM, "KNOB");
    }

    fn draw_tray(&self, g: &mut Gfx) {
        g.rrect(170.0, 636.0, 420.0, 50.0, 12.0, STEEL_DARK);
        // Gumballs leave the pile from the top, so the tray fills in that order.
        let colour = |n: u32| BALLS[(GLOBE_HOLDS - 1 - n) as usize % BALLS.len()];
        for n in 0..self.in_tray {
            let (x, y) = tray_slot(n);
            ball(g, x, y, 15.0, colour(n));
        }
        if let Some(t) = self.falling {
            let (tx, ty) = tray_slot(self.in_tray);
            let (cx, cy) = CHUTE;
            let drop = (t * 1.5).min(1.0);
            let x = cx + (tx - cx) * t;
            let y = cy + (ty - cy) * drop * drop;
            ball(g, x, y, 15.0, colour(self.in_tray));
        }
    }

    fn draw_paper(&self, g: &mut Gfx, session: &Session) {
        let level = session.level();
        let (px, py, pw, ph) = PAPER;
        let x = px + PAPER_PAD;
        let inner = pw - 2.0 * PAPER_PAD;
        const LINE: f32 = 20.0;

        g.rrect(px + 6.0, py + 8.0, pw, ph, 10.0, alpha(rgb(0x000000), 0.35));
        g.rrect(px, py, pw, ph, 10.0, CREAM);

        let mut y = py + PAPER_PAD;
        g.text(x, y, 3.0, INK, "OPERATOR'S MANUAL");
        y += 32.0;
        g.text(x, y, 2.0, INK_SOFT, level.title);
        y += 24.0;
        g.rect(x, y, inner, 2.0, INK_SOFT);
        y += 14.0;
        for paragraph in level.manual {
            for line in wrap(paragraph, PAPER_COLS) {
                g.text(x, y, 2.0, INK, &line);
                y += LINE;
            }
            y += 8.0;
        }
        y += 6.0;
        g.text(x, y, 2.0, ALARM, "GUARANTEE");
        y += 22.0;
        for line in wrap(level.claim.text, PAPER_COLS) {
            g.text(x, y, 2.0, INK, &line);
            y += LINE;
        }
        y += 6.0;
        g.text(x, y, 2.0, ALARM, "PROVE IT WRONG.");

        // The ledger: what this attempt has cost so far.
        let mut y = py + 400.0;
        g.rect(x, y, inner, 2.0, INK_SOFT);
        y += 14.0;
        let coins = session.presses(COIN);
        let out = GLOBE_HOLDS - self.in_globe;
        let mut row = |g: &mut Gfx, label: &str, value: String| {
            g.text(x, y, 2.0, INK, label);
            let w = Gfx::text_width(&value, 2.0);
            g.text(x + inner - w, y, 2.0, INK, &value);
            y += 22.0;
        };
        row(g, "COINS SPENT", coins.to_string());
        row(g, "GUMBALLS OUT", format!("{out} / {GLOBE_HOLDS}"));
        y += 6.0;
        g.text(x, y, 2.0, INK_SOFT, "TAPE");
        y += LINE;
        let tape: Vec<char> = session
            .tape()
            .iter()
            .map(|i| initial(session.machine().inputs[i.0]))
            .collect();
        // Keep the newest three lines' worth.
        let lines: Vec<&[char]> = tape.chunks(PAPER_COLS).collect();
        for line in lines.iter().skip(lines.len().saturating_sub(3)) {
            let text: String = line.iter().collect();
            g.text(x, y, 2.0, INK, &text);
            y += LINE;
        }

        let stamp = match self.verdict {
            Verdict::Open => None,
            Verdict::Falsified { cost } => Some((
                ALARM,
                format!("BROKEN: {GLOBE_HOLDS} GUMBALLS FOR {}", coin_count(cost)),
            )),
            Verdict::Upheld { cost } => {
                Some((GOOD, format!("HOLDS: {}, AS PROMISED", coin_count(cost))))
            }
        };
        if let Some((colour, text)) = stamp {
            g.rrect(x - 8.0, py + 548.0, inner + 16.0, 36.0, 6.0, colour);
            g.text_centred(x + inner / 2.0, py + 559.0, 2.0, CREAM, &text);
        }

        let (rx, ry, rw, rh) = RESET;
        g.rrect(rx, ry, rw, rh, 6.0, INK);
        g.text_centred(rx + rw / 2.0, ry + 10.0, 2.0, CREAM, "RESET (R)");
    }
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

    #[test]
    fn wrap_breaks_at_spaces_and_keeps_every_word() {
        let lines = wrap("EACH COIN ADVANCES THE CREDIT WHEEL ONE PLACE.", 32);
        assert_eq!(lines, ["EACH COIN ADVANCES THE CREDIT", "WHEEL ONE PLACE."]);
        assert!(lines.iter().all(|l| l.len() <= 32));
    }

    #[test]
    fn the_manual_fits_the_paper() {
        let level = wm_kernel::gumball::level();
        for text in level.manual.iter().chain([&level.claim.text]) {
            for line in wrap(text, PAPER_COLS) {
                assert!(line.len() <= PAPER_COLS, "{line}");
            }
        }
    }

    #[test]
    fn controls_are_where_they_are_drawn() {
        let view = View::new();
        assert_eq!(view.hit(300.0, 552.0), Some(Action::Input(COIN)));
        assert_eq!(view.hit(460.0, 552.0), Some(Action::Input(KNOB)));
        assert_eq!(view.hit(880.0, 645.0), Some(Action::Reset));
        assert_eq!(view.hit(380.0, 160.0), None);
    }
}
