//! The way in: a card for each scenario, and, once one is on the stage, the
//! way back. It knows no scenario by name; each hands it a card.
//!
//! The game's name stands over the cards on the drums of a counter, a letter
//! to a drum. They are not much of a sign: now and then one slips on a
//! letter, and has to go all the way round to come back to its own.

use crate::font::Font;
use crate::gfx::{alpha, rgb, Gfx, Rgba, STAGE_H, STAGE_W};

pub const GROUND: Rgba = rgb(0x17150f);
const CARD: Rgba = rgb(0x262219);
const CARD_EDGE: Rgba = rgb(0x4a4130);
const CREAM: Rgba = rgb(0xece2c6);
const SOFT: Rgba = rgb(0xa89f8b);
const BRASS: Rgba = rgb(0xc9a24a);
const BRASS_DARK: Rgba = rgb(0x8f6f2c);
const ALARM: Rgba = rgb(0xe8573f);
const INK: Rgba = rgb(0x17150f);
const DRUM: Rgba = rgb(0xe4dabd);
const DRUM_INK: Rgba = rgb(0x2a2620);
const CASE: Rgba = rgb(0x0e0d0a);
const LIT: Rgba = rgb(0xffdc7a);
const BLACK: Rgba = rgb(0x000000);

const NAME: &str = "WEIRD MACHINES";
const TAGLINE: &str = "Every machine has a guarantee. Prove it wrong.";
const HOW: &str = "Click a machine, or press its number.";

/// The faces: the drums' letters, the two lines under them, and a card's
/// number, name, blurb and count.
const LETTER: Font = Font::title(76.0);
const TAG: Font = Font::text(22.0);
const HINT: Font = Font::text(16.0);
const NUMBER: Font = Font::bold(34.0);
const TITLE: Font = Font::bold(24.0);
const BLURB: Font = Font::text(16.0);
const COUNT: Font = Font::bold(15.0);
const BACK_LABEL: Font = Font::bold(14.0);
const BACK_SAYS: &str = "< Menu (M)";

/// A drum's window, how far one drum is from the next, how much wider the
/// step between two words is, and where the windows' top is.
const DRUM_W: f32 = 72.0;
const DRUM_H: f32 = 88.0;
const DRUM_PITCH: f32 = 76.0;
const WORD_GAP: f32 = 36.0;
const DRUMS_Y: f32 = 42.0;
/// How much of the case shows round the windows.
const CASE_RIM: f32 = 14.0;
/// Where the two lines under the drums are.
const TAG_Y: f32 = 166.0;
const HOW_Y: f32 = 200.0;
/// A drum has the alphabet on it.
const LETTERS: u32 = 26;

/// A card's width and height, the gap between two, and where the first one's
/// top is.
const CARD_W: f32 = 820.0;
const CARD_H: f32 = 80.0;
const CARD_GAP: f32 = 12.0;
const CARDS_Y: f32 = 236.0;
/// Where a card's text starts, to the right of its number, and how far
/// short of the card's right edge it stops.
const TEXT_X: f32 = 92.0;
const CARD_PAD: f32 = 22.0;

/// The way back to the menu, at the top left of every scenario's stage.
pub const BACK: (f32, f32, f32, f32) = (30.0, 22.0, 104.0, 30.0);

/// What the menu says of one scenario.
pub struct Card<'a> {
    pub title: &'a str,
    pub blurb: &'a str,
    /// How many of the things to be done against it have been, and how
    /// many there are.
    pub done: usize,
    pub of: usize,
}

fn inside(x: f32, y: f32, (rx, ry, rw, rh): (f32, f32, f32, f32)) -> bool {
    x >= rx && x <= rx + rw && y >= ry && y <= ry + rh
}

/// Where card `i` is.
fn card_rect(i: usize) -> (f32, f32, f32, f32) {
    let y = CARDS_Y + i as f32 * (CARD_H + CARD_GAP);
    ((STAGE_W - CARD_W) / 2.0, y, CARD_W, CARD_H)
}

/// Which of `count` cards, if any, is at this point of the stage.
pub fn hit(x: f32, y: f32, count: usize) -> Option<usize> {
    (0..count).find(|&i| inside(x, y, card_rect(i)))
}

/// Which of `count` cards this key picks: its number, counted from 1.
pub fn key(key: &str, count: usize) -> Option<usize> {
    let mut chars = key.chars();
    let (Some(c), None) = (chars.next(), chars.next()) else {
        return None;
    };
    let n = c.to_digit(10)? as usize;
    (1..=count).contains(&n).then(|| n - 1)
}

/// Whether a scenario must leave this key alone, because it leads back here.
pub fn takes(c: char) -> bool {
    c == 'M'
}

/// Whether this key leads back to the menu from a scenario.
pub fn leaves(key: &str) -> bool {
    let mut chars = key.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) => takes(c.to_ascii_uppercase()),
        _ => key == "Escape",
    }
}

/// Whether this point of a scenario's stage is on the way back.
pub fn back_hit(x: f32, y: f32) -> bool {
    inside(x, y, BACK)
}

/// Draw the way back over a scenario.
pub fn draw_back(g: &mut Gfx) {
    let (x, y, w, h) = BACK;
    g.rrect(x, y, w, h, 6.0, CARD_EDGE);
    g.rrect(x + 1.5, y + 1.5, w - 3.0, h - 3.0, 5.0, CARD);
    let top = y + (h - BACK_LABEL.cap()) / 2.0;
    g.text_centred(x + w / 2.0, top, BACK_LABEL, CREAM, BACK_SAYS);
}

fn progress(card: &Card) -> String {
    format!("{} of {} done", card.done, card.of)
}

/// Where the left edge of the window of the name's `i`th character is.
fn drum_x(i: usize) -> f32 {
    let gaps = |upto: usize| NAME.chars().take(upto).filter(|&c| c == ' ').count() as f32;
    let step = |upto: usize| (upto as f32 - gaps(upto)) * DRUM_PITCH + gaps(upto) * WORD_GAP;
    let width = step(NAME.len()) - (DRUM_PITCH - DRUM_W);
    (STAGE_W - width) / 2.0 + step(i)
}

/// A number from 0 up to 1 that is the same whenever it is asked for with
/// the same `n`, and tells nothing of the one for the next.
fn chance(n: u32) -> f32 {
    let mut x = n.wrapping_mul(0x9e37_79b9) ^ 0x85eb_ca6b;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2c1b_3c6d);
    x ^= x >> 12;
    (x % 4096) as f32 / 4096.0
}

fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How long after the menu opens the first slip is, how long there is from
/// one to the next, and how a slip goes: on a letter, a wait, and then the
/// rest of the way round.
const SLIP_FIRST: f32 = 4.0;
const SLIP_EVERY: f32 = 6.0;
const SLIP_ON: f32 = 0.18;
const SLIP_WAIT: f32 = 1.3;
const SLIP_ROUND: f32 = 1.5;

/// Where the `i`th of the name's drums is at `t` seconds, in letters on
/// from its own, and how brightly it is lit for having just come home.
fn drum(i: usize, t: f32) -> (f32, f32) {
    let lit = |since: f32| (1.0 - since / 0.4).clamp(0.0, 1.0);
    // They are all turning when the menu opens, and come to rest one after
    // another from the left.
    let home = 0.5 + 0.08 * i as f32;
    if t < home {
        let u = 1.0 - t / home;
        return (-(5.0 + i as f32) * u * u * u, 0.0);
    }
    let mut glow = lit(t - home);
    let mut at = 0.0;
    if t >= SLIP_FIRST {
        let turn = ((t - SLIP_FIRST) / SLIP_EVERY) as u32;
        let u = t - SLIP_FIRST - turn as f32 * SLIP_EVERY;
        let drums = NAME.len() as f32;
        if i == (chance(turn) * drums) as usize {
            let round = u - SLIP_ON - SLIP_WAIT;
            at = if round < 0.0 {
                ease(u / SLIP_ON)
            } else {
                1.0 + (LETTERS - 1) as f32 * ease(round / SLIP_ROUND)
            };
            glow = glow.max(lit(round - SLIP_ROUND) * f32::from(round >= SLIP_ROUND));
        }
    }
    (at, glow)
}

/// The game's name, a letter to a drum, `t` seconds after the menu opened.
fn draw_name(g: &mut Gfx, t: f32) {
    let (left, right) = (drum_x(0), drum_x(NAME.len() - 1) + DRUM_W);
    let (top, rim) = (DRUMS_Y, CASE_RIM);
    g.rrect(
        left - rim - 3.0,
        top - rim - 3.0,
        right - left + 2.0 * rim + 6.0,
        DRUM_H + 2.0 * rim + 6.0,
        12.0,
        BRASS_DARK,
    );
    g.rrect(
        left - rim,
        top - rim,
        right - left + 2.0 * rim,
        DRUM_H + 2.0 * rim,
        9.0,
        CASE,
    );
    for (i, own) in NAME.chars().enumerate() {
        let x = drum_x(i);
        if own == ' ' {
            // Nothing is mounted between the words but a rivet.
            let cx = x + (WORD_GAP - (DRUM_PITCH - DRUM_W)) / 2.0;
            g.circle(cx, top + DRUM_H / 2.0, 5.0, BRASS_DARK);
            g.circle(cx - 1.0, top + DRUM_H / 2.0 - 1.0, 2.5, BRASS);
            continue;
        }
        let (at, glow) = drum(i, t);
        g.rect(x, top, DRUM_W, DRUM_H, DRUM);
        if glow > 0.0 {
            g.rect(x, top, DRUM_W, DRUM_H, alpha(LIT, 0.6 * glow));
        }
        // No drum sits quite square in its window.
        let skew = (chance(i as u32 + 977) - 0.5) * 5.0;
        let middle = top + (DRUM_H - LETTER.cap()) / 2.0 + skew;
        // The letter leaving the window and the one coming into it.
        let under = at.floor();
        for place in [under, under + 1.0] {
            let letter = (own as u32 - 'A' as u32 + place.rem_euclid(26.0) as u32) % LETTERS;
            let letter = char::from_u32('A' as u32 + letter).unwrap_or(own);
            let off = (place - at) * DRUM_H;
            let ink = if place.rem_euclid(26.0) == 0.0 {
                DRUM_INK
            } else {
                ALARM
            };
            let lx = x + (DRUM_W - LETTER.width(letter.encode_utf8(&mut [0; 4]))) / 2.0;
            g.text_between(
                (top, top + DRUM_H),
                lx,
                middle + off,
                LETTER,
                ink,
                letter.encode_utf8(&mut [0; 4]),
            );
        }
        // A drum is round: it falls away into the dark above and below.
        let band = DRUM_H * 0.32;
        let (dark, clear) = (alpha(BLACK, 0.55), alpha(BLACK, 0.0));
        g.shade(x, top, DRUM_W, band, dark, clear);
        g.shade(x, top + DRUM_H - band, DRUM_W, band, clear, dark);
    }
    for (x, y) in [
        (left, top),
        (right, top),
        (left, top + DRUM_H),
        (right, top + DRUM_H),
    ] {
        let (cx, cy) = (
            x + (x - STAGE_W / 2.0).signum() * (rim / 2.0 + 1.0),
            y + (y - top - 1.0).signum() * (rim / 2.0 + 1.0),
        );
        g.circle(cx, cy, 3.0, BRASS);
    }
}

pub fn draw(g: &mut Gfx, cards: &[Card], t: f32) {
    g.rect(0.0, 0.0, STAGE_W, STAGE_H, GROUND);
    let cx = STAGE_W / 2.0;
    draw_name(g, t);
    g.text_centred(cx, TAG_Y, TAG, BRASS, TAGLINE);
    g.text_centred(cx, HOW_Y, HINT, SOFT, HOW);

    for (i, card) in cards.iter().enumerate() {
        let (x, y, w, h) = card_rect(i);
        g.rrect(x, y, w, h, 10.0, CARD_EDGE);
        g.rrect(x + 2.0, y + 2.0, w - 4.0, h - 4.0, 8.0, CARD);
        // Its number is its key.
        g.rrect(x + 18.0, y + 12.0, 56.0, 56.0, 8.0, BRASS);
        let top = y + 12.0 + (56.0 - NUMBER.cap()) / 2.0;
        g.text_centred(x + 46.0, top, NUMBER, INK, &(i + 1).to_string());

        g.text(x + TEXT_X, y + 16.0, TITLE, CREAM, card.title);
        g.text(x + TEXT_X, y + 48.0, BLURB, SOFT, card.blurb);
        let all = card.done == card.of;
        let colour = match card.done {
            0 => SOFT,
            _ if all => ALARM,
            _ => CREAM,
        };
        let right = x + w - CARD_PAD;
        g.text_right(right, y + 20.0, COUNT, colour, &progress(card));
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    #[test]
    fn a_card_is_picked_by_its_place_or_its_number() {
        let (x, y, w, h) = card_rect(1);
        assert_eq!(hit(x + 1.0, y + 1.0, 2), Some(1));
        assert_eq!(hit(x + w - 1.0, y + h - 1.0, 2), Some(1));
        // A card that is not there cannot be picked.
        assert_eq!(hit(x + 1.0, y + 1.0, 1), None);
        assert_eq!(hit(x + 1.0, y - CARD_GAP / 2.0, 2), None);
        assert_eq!(key("1", 2), Some(0));
        assert_eq!(key("2", 2), Some(1));
        assert_eq!(key("3", 2), None);
        assert_eq!(key("0", 2), None);
        assert_eq!(key("Escape", 2), None);
    }

    #[test]
    fn the_way_back_has_its_keys() {
        assert!(leaves("Escape") && leaves("m") && leaves("M"));
        assert!(!leaves("r") && !leaves("1"));
        assert!(takes('M') && !takes('G'));
        let (x, y, w, h) = BACK;
        assert!(back_hit(x + 1.0, y + 1.0) && back_hit(x + w - 1.0, y + h - 1.0));
        assert!(!back_hit(x + w + 1.0, y + 1.0));
        assert!(BACK_LABEL.width(BACK_SAYS) <= w - 8.0);
    }

    #[test]
    fn the_heading_fits_the_stage() {
        let (left, right) = (drum_x(0), drum_x(NAME.len() - 1) + DRUM_W);
        assert!(left - CASE_RIM >= 40.0 && right + CASE_RIM <= STAGE_W - 40.0);
        assert!((left + right - STAGE_W).abs() < 0.01);
        // Every drum is clear of the one before, and holds its letter.
        for (i, c) in NAME.chars().enumerate().skip(1) {
            assert!(drum_x(i) >= drum_x(i - 1) + DRUM_W.min(WORD_GAP), "{c}");
        }
        for c in ('A'..='Z').map(String::from) {
            assert!(LETTER.has(c.chars().next().unwrap()), "no {c}");
            assert!(LETTER.width(&c) <= DRUM_W - 4.0, "{c}");
        }
        assert!(LETTER.cap() <= DRUM_H - 24.0);
        assert!(TAG.width(TAGLINE) <= STAGE_W - 40.0);
        const { assert!(DRUMS_Y - CASE_RIM >= 20.0) };
        const { assert!(TAG_Y >= DRUMS_Y + DRUM_H + CASE_RIM + 12.0) };
        const { assert!(HOW_Y >= TAG_Y + TAG.size && HOW_Y + HINT.size <= CARDS_Y - 10.0) };
    }

    /// The drums come to rest on the name, and stay on it but for the one
    /// that has slipped, which shows the next letter and then goes round.
    #[test]
    fn the_drums_spell_the_name_between_slips() {
        let drums = 0..NAME.len();
        assert!(drums.clone().all(|i| drum(i, 0.0).0 < 0.0));
        assert!(drums
            .clone()
            .all(|i| drum(i, SLIP_FIRST - 0.5) == (0.0, 0.0)));
        for turn in 0..40 {
            let from = SLIP_FIRST + turn as f32 * SLIP_EVERY;
            let at = |dt: f32| drums.clone().map(move |i| drum(i, from + dt).0);
            // A slip that falls on the space between the words shows nothing.
            let slipped = at(SLIP_ON + 0.5).filter(|&p| p == 1.0).count();
            assert!(slipped <= 1 && at(SLIP_ON + 0.5).all(|p| p == 0.0 || p == 1.0));
            let round = SLIP_ON + SLIP_WAIT + SLIP_ROUND;
            assert!(at(round + 0.01).all(|p| p.rem_euclid(26.0) == 0.0));
            assert!(at(SLIP_EVERY - 0.01).all(|p| p.rem_euclid(26.0) == 0.0));
        }
        assert!((0..2000).all(|n| (0.0..1.0).contains(&chance(n))));
    }

    /// What every scenario's card must pass: it is on the stage, its text
    /// stays inside it, and the face has every character of it.
    pub fn check(cards: &[Card]) {
        for (i, card) in cards.iter().enumerate() {
            let t = card.title;
            let (_, y, w, h) = card_rect(i);
            assert!(y + h <= STAGE_H - 20.0, "{t}: off the stage");
            // Its name stops short of the count beside it.
            let count = COUNT.width("88 of 88 done") + CARD_PAD + 16.0;
            assert!(TEXT_X + TITLE.width(t) <= w - count, "{t}: its name");
            let blurb = BLURB.width(card.blurb);
            assert!(TEXT_X + blurb <= w - CARD_PAD, "{t}: {}", card.blurb);
            assert!(card.of > 0 && card.done <= card.of, "{t}");
            let text = [t, card.blurb, &progress(card)];
            for c in text.iter().flat_map(|s| s.chars()) {
                assert!(BLURB.has(c) && TITLE.has(c), "{t}: no {c:?}");
            }
        }
    }
}
