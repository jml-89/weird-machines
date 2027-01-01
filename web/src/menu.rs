//! The way in: a card for each scenario, and, once one is on the stage, the
//! way back. It knows no scenario by name; each hands it a card.

use crate::gfx::{rgb, Gfx, Rgba, STAGE_H, STAGE_W};

pub const GROUND: Rgba = rgb(0x17150f);
const CARD: Rgba = rgb(0x262219);
const CARD_EDGE: Rgba = rgb(0x4a4130);
const CREAM: Rgba = rgb(0xece2c6);
const SOFT: Rgba = rgb(0x8a8170);
const BRASS: Rgba = rgb(0xc9a24a);
const ALARM: Rgba = rgb(0xd8452f);
const INK: Rgba = rgb(0x17150f);

const TAGLINE: &str = "EVERY MACHINE HERE KEEPS ITS PROMISES. PROVE IT WRONG.";
const HOW: &str = "CLICK A MACHINE, OR PRESS ITS NUMBER.";

/// A card's width and height, the gap between two, and where the first one's
/// top is.
const CARD_W: f32 = 820.0;
const CARD_H: f32 = 96.0;
const CARD_GAP: f32 = 16.0;
const CARDS_Y: f32 = 236.0;
/// Where a card's text starts, to the right of its number.
const TEXT_X: f32 = 92.0;

/// The way back to the menu, at the top left of every scenario's stage.
pub const BACK: (f32, f32, f32, f32) = (30.0, 22.0, 104.0, 30.0);

/// What the menu says of one scenario.
pub struct Card<'a> {
    pub title: &'a str,
    /// What it is made of, in a word.
    pub kind: &'a str,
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
    g.text_centred(x + w / 2.0, y + 10.0, 1.5, CREAM, "< MENU (M)");
}

fn progress(card: &Card) -> String {
    format!("{} OF {} DONE", card.done, card.of)
}

pub fn draw(g: &mut Gfx, cards: &[Card]) {
    g.rect(0.0, 0.0, STAGE_W, STAGE_H, GROUND);
    let cx = STAGE_W / 2.0;
    g.text_centred(cx, 64.0, 7.0, CREAM, "WEIRD MACHINES");
    g.rect(cx - 150.0, 130.0, 300.0, 3.0, BRASS);
    g.text_centred(cx, 152.0, 2.0, BRASS, TAGLINE);
    g.text_centred(cx, 190.0, 1.5, SOFT, HOW);

    for (i, card) in cards.iter().enumerate() {
        let (x, y, w, h) = card_rect(i);
        g.rrect(x, y, w, h, 10.0, CARD_EDGE);
        g.rrect(x + 2.0, y + 2.0, w - 4.0, h - 4.0, 8.0, CARD);
        // Its number is its key.
        g.rrect(x + 18.0, y + 20.0, 56.0, 56.0, 8.0, BRASS);
        g.text_centred(x + 46.0, y + 30.0, 5.0, INK, &(i + 1).to_string());

        g.text(x + TEXT_X, y + 16.0, 3.0, CREAM, card.title);
        let kind_w = Gfx::text_width(card.kind, 2.0);
        g.text(x + w - 20.0 - kind_w, y + 20.0, 2.0, BRASS, card.kind);
        g.text(x + TEXT_X, y + 48.0, 1.5, SOFT, card.blurb);
        let all = card.done == card.of;
        let colour = match card.done {
            0 => SOFT,
            _ if all => ALARM,
            _ => CREAM,
        };
        g.text(x + TEXT_X, y + 70.0, 1.5, colour, &progress(card));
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
        assert!(Gfx::text_width("< MENU (M)", 1.5) <= w - 8.0);
    }

    #[test]
    fn the_heading_fits_the_stage() {
        assert!(Gfx::text_width("WEIRD MACHINES", 7.0) <= STAGE_W - 40.0);
        assert!(Gfx::text_width(TAGLINE, 2.0) <= STAGE_W - 40.0);
        const { assert!(190.0 + 11.0 <= CARDS_Y - 10.0) };
    }

    /// What every scenario's card must pass: it is on the stage, its text
    /// stays inside it, and the face has every character of it.
    pub fn check(cards: &[Card]) {
        let block = crate::font::glyph('\u{1}');
        for (i, card) in cards.iter().enumerate() {
            let t = card.title;
            let (_, y, w, h) = card_rect(i);
            assert!(y + h <= STAGE_H - 20.0, "{t}: off the stage");
            let kind = Gfx::text_width(card.kind, 2.0);
            let title = Gfx::text_width(t, 3.0);
            assert!(TEXT_X + title + 20.0 <= w - 20.0 - kind, "{t}: its name");
            let blurb = Gfx::text_width(card.blurb, 1.5);
            assert!(TEXT_X + blurb <= w - 20.0, "{t}: {}", card.blurb);
            assert!(card.of > 0 && card.done <= card.of, "{t}");
            let text = [t, card.kind, card.blurb, &progress(card)];
            for c in text.iter().flat_map(|s| s.chars()) {
                assert!(c == ' ' || crate::font::glyph(c) != block, "{t}: no {c:?}");
            }
        }
    }
}
