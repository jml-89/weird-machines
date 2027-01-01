//! The sheet that stands beside a machine. Its front says what the machine
//! is for and what that promises; turned over, it has a row to tick for each
//! thing to be done against it. A thing to be done from several starts has a
//! box for each start under its row, which shows how the tape so far does
//! from there and can be picked to watch it. It knows no machine: its wording
//! and its colours are handed to it.

use crate::font::Font;
use crate::gfx::{alpha, rgb, Gfx, Rgba};

pub const PAPER: (f32, f32, f32, f32) = (600.0, 20.0, 650.0, 680.0);
const PAD: f32 = 24.0;
pub const PAPER_X: f32 = PAPER.0 + PAD;
pub const PAPER_INNER: f32 = PAPER.2 - 2.0 * PAD;
/// The text is set at the first of these sizes that fits: the size of the
/// face, and the height of a line.
const FACES: [(f32, f32); 2] = [(18.0, 25.0), (16.0, 22.0)];
/// What the sheet is headed with, and the machine's name under it.
const HEADING: Font = Font::bold(27.0);
const TITLE: Font = Font::text(18.0);
/// What the buttons at the foot say, and the stamp.
const BUTTON: Font = Font::bold(16.0);
/// The bottom row: reset on the left, then the button that turns the sheet
/// over, then the stamp.
pub const FOOT_Y: f32 = PAPER.1 + PAPER.3 - PAD - 34.0;
pub const RESET: (f32, f32, f32, f32) = (PAPER_X, FOOT_Y, 132.0, 34.0);
pub const TURN: (f32, f32, f32, f32) = (PAPER_X + 148.0, FOOT_Y, 176.0, 34.0);
const STAMP: (f32, f32, f32, f32) = (PAPER_X + 340.0, FOOT_Y, PAPER_INNER - 340.0, 34.0);
/// The key that turns the sheet over. No control of any machine may take it.
pub const TURN_KEY: char = 'T';

/// What a sheet says.
pub struct Sheet<'a> {
    /// What kind of sheet it is: a manual.
    pub heading: &'a str,
    pub title: &'a str,
    /// Its parts, and what each is for: a name and a sentence or two.
    pub parts: &'a [(&'a str, &'a str)],
    /// What that promises. They are numbered on the front, and each has a
    /// row on the back.
    pub claims: Vec<&'a str>,
    /// Things the machine is to be made to do, a kind at a time. Each has a
    /// row on the back, after the claims'.
    pub tasks: Vec<Tasks<'a>>,
}

/// Things to be done that are alike, and what stands over them.
pub struct Tasks<'a> {
    pub brief: String,
    pub rows: Vec<&'a str>,
    /// What each of them is to be done from, if that is more than one
    /// thing: a name for each start.
    pub cases: Vec<&'a str>,
}

/// A sheet's colours.
#[derive(Clone, Copy)]
pub struct Skin {
    pub ground: Rgba,
    pub ink: Rgba,
    pub soft: Rgba,
    /// Headings, ticks and the programs that earned them.
    pub accent: Rgba,
}

/// One line of the sheet's fixed text.
struct Line {
    x: f32,
    y: f32,
    font: Font,
    colour: Rgba,
    text: String,
}

/// Where one claim or task sits on the sheet.
struct Row {
    /// Its first line and its last.
    first_y: f32,
    y: f32,
    /// The size its text is set at.
    size: f32,
    /// Where its text ends on that line.
    end: f32,
    /// A box for each start it is to be done from: where it is and what it
    /// says.
    cases: Vec<((f32, f32, f32, f32), String)>,
}

/// How one row stands: whether it has been done in this attempt, and the
/// shortest program known for it.
pub struct Mark {
    pub done: bool,
    pub proof: Option<String>,
    /// For a row with a box for each start: whether the tape so far does it
    /// from that one.
    pub cases: Vec<bool>,
}

/// One side of the sheet.
struct Face {
    lines: Vec<Line>,
    rows: Vec<Row>,
    /// Where the text ends.
    end: f32,
}

pub struct Paper {
    skin: Skin,
    /// The front, which has no rows, and the back, which has them all.
    sides: [Face; 2],
    /// Whether the back is the side showing.
    turned: bool,
}

impl Paper {
    pub fn new(sheet: &Sheet, skin: Skin) -> Paper {
        // Each side is set at the first size that fits it.
        let side = |set: fn(&Sheet, Skin, (f32, f32)) -> Face| {
            let mut faces = FACES.iter().map(|&face| set(sheet, skin, face));
            let mut face = faces.next().expect("there is always a first face");
            while !face.fits() {
                match faces.next() {
                    Some(smaller) => face = smaller,
                    None => break,
                }
            }
            face
        };
        Paper {
            skin,
            sides: [side(front), side(back)],
            turned: false,
        }
    }

    /// Every line of the sheet's fixed text, on both sides.
    #[cfg(test)]
    pub fn text(&self) -> impl Iterator<Item = &str> {
        let lines = self.sides.iter().flat_map(|s| &s.lines);
        let rows = self.sides.iter().flat_map(|s| &s.rows);
        let cases = rows.flat_map(|r| &r.cases).map(|(_, says)| says.as_str());
        lines.map(|l| l.text.as_str()).chain(cases)
    }

    /// Which start's box, if any, is at this point of the stage. The boxes
    /// are on the back.
    pub fn case_at(&self, x: f32, y: f32) -> Option<usize> {
        let rows = self.sides[1].rows.iter().filter(|_| self.turned);
        let mut cases = rows.flat_map(|r| r.cases.iter().enumerate());
        cases.find_map(|(i, &(at, _))| inside(x, y, at).then_some(i))
    }

    /// Whether this point of the stage is on the reset button.
    pub fn resets(x: f32, y: f32) -> bool {
        inside(x, y, RESET)
    }

    /// Whether this point of the stage is on the button that turns the
    /// sheet over.
    pub fn turns(x: f32, y: f32) -> bool {
        inside(x, y, TURN)
    }

    /// Whether the back is the side showing.
    pub fn turned(&self) -> bool {
        self.turned
    }

    /// Show the back, or the front.
    pub fn show(&mut self, turned: bool) {
        self.turned = turned;
    }

    /// Draw the side that is showing. There is a mark for each row, and the
    /// rows are on the back. `watched` is the start being looked at.
    pub fn draw(&self, g: &mut Gfx, marks: &[Mark], watched: usize) {
        let side = &self.sides[usize::from(self.turned)];
        let (px, py, pw, ph) = PAPER;
        let (x, inner) = (PAPER_X, PAPER_INNER);
        let Skin {
            ground,
            ink,
            soft,
            accent,
        } = self.skin;

        g.rrect(px + 6.0, py + 8.0, pw, ph, 10.0, alpha(rgb(0x000000), 0.35));
        g.rrect(px, py, pw, ph, 10.0, ground);
        for line in &side.lines {
            g.text(line.x, line.y, line.font, line.colour, &line.text);
        }

        // Each row has a box to tick, and beside it the shortest program
        // found for it so far.
        for (row, mark) in side.rows.iter().zip(marks) {
            let bold = Font::bold(row.size);
            let side = bold.cap();
            let (bx, by) = (x, row.first_y);
            g.rect(bx, by, side, side, ink);
            let fill = if mark.done { accent } else { ground };
            g.rect(bx + 1.5, by + 1.5, side - 3.0, side - 3.0, fill);
            if let Some(proof) = &mark.proof {
                let room = x + inner - row.end - PROOF_GAP * row.size;
                let text = clip(proof, bold, room);
                g.text_right(x + inner, row.y, bold, accent, &text);
            }
            // A box for each start: filled when the tape so far does the
            // row from there, and underlined when it is the one looked at.
            for (i, ((cx, cy, cw, ch), says)) in row.cases.iter().enumerate() {
                let does = mark.cases.get(i).copied().unwrap_or(false);
                let (fill, pen) = if does {
                    (accent, ground)
                } else {
                    (ground, ink)
                };
                g.rect(*cx, *cy, *cw, *ch, ink);
                g.rect(cx + 1.0, cy + 1.0, cw - 2.0, ch - 2.0, fill);
                let top = cy + (ch - bold.cap()) / 2.0;
                g.text_centred(cx + cw / 2.0, top, bold, pen, says);
                if i == watched {
                    g.rect(*cx, cy + ch + 2.0, *cw, 3.0, ink);
                }
            }
        }

        let done = marks.iter().filter(|m| m.proof.is_some()).count();
        if done > 0 {
            let colour = if done == marks.len() { accent } else { soft };
            let (sx, sy, sw, sh) = STAMP;
            g.rrect(sx, sy, sw, sh, 6.0, colour);
            let text = stamp(done, marks.len());
            let top = sy + (sh - BUTTON.cap()) / 2.0;
            g.text_centred(sx + sw / 2.0, top, BUTTON, ground, &text);
        }

        for ((bx, by, bw, bh), label) in [(RESET, RESET_LABEL), (TURN, TURN_LABEL)] {
            g.rrect(bx, by, bw, bh, 6.0, ink);
            let top = by + (bh - BUTTON.cap()) / 2.0;
            g.text_centred(bx + bw / 2.0, top, BUTTON, ground, label);
        }
    }
}

const RESET_LABEL: &str = "Reset (R)";
const TURN_LABEL: &str = "Turn over (T)";
/// The end of a row is kept clear for a program as long as this, after a
/// gap of this many ems.
const PROOF_ROOM: &str = "CKCKKKKKKCKKKK";
const PROOF_GAP: f32 = 0.8;
/// What stands before a row's boxes, how many ems wide a box is, and the
/// space between two.
const CASES_LABEL: &str = "From";
const CASE_EMS: f32 = 1.9;
const CASE_GAP: f32 = 6.0;

/// What the stamp says when `done` of the sheet's rows have been.
fn stamp(done: usize, of: usize) -> String {
    format!("{done} of {of} done")
}

fn inside(x: f32, y: f32, (rx, ry, rw, rh): (f32, f32, f32, f32)) -> bool {
    x >= rx && x <= rx + rw && y >= ry && y <= ry + rh
}

impl Face {
    /// A side with the sheet's name at its head.
    fn headed(sheet: &Sheet, skin: Skin) -> Face {
        let mut face = Face {
            lines: Vec::new(),
            rows: Vec::new(),
            end: PAPER.1 + PAD,
        };
        face.put(PAPER_X, HEADING, skin.ink, sheet.heading);
        face.end += 32.0;
        face.put(PAPER_X, TITLE, skin.soft, sheet.title);
        face.end += 26.0;
        face
    }

    /// Whether the text stops short of the bottom row.
    fn fits(&self) -> bool {
        self.end <= FOOT_Y - 10.0
    }

    /// Set `text` where the side ends so far, without moving on.
    fn put(&mut self, x: f32, font: Font, colour: Rgba, text: &str) {
        self.lines.push(Line {
            x,
            y: self.end,
            font,
            colour,
            text: text.to_string(),
        });
    }

    /// Set `text` from `x`, wrapped to `width`, a line at a time. Says
    /// where its last line ends.
    fn run(&mut self, x: f32, width: f32, (font, line): (Font, f32), ink: Rgba, text: &str) -> f32 {
        let mut end = x;
        for text in wrap(text, font, width) {
            end = x + font.width(&text);
            self.put(x, font, ink, &text);
            self.end += line;
        }
        end
    }
}

/// `text`, or as much of its end as fits in `width` after a mark that some
/// was left off.
pub fn clip(text: &str, font: Font, width: f32) -> String {
    const MARK: &str = "..";
    if font.width(text) <= width {
        return text.to_string();
    }
    let mut room = width - font.width(MARK);
    let mut kept = text.len();
    for (at, c) in text.char_indices().rev() {
        room -= font.advance(c);
        if room < 0.0 {
            break;
        }
        kept = at;
    }
    format!("{MARK}{}", &text[kept..])
}

/// The front at one size: what the machine is for, and what that promises.
fn front(sheet: &Sheet, skin: Skin, (size, line): (f32, f32)) -> Face {
    let mut face = Face::headed(sheet, skin);
    let x = PAPER_X;
    let gap = line * 0.4;
    let (text, bold) = (Font::text(size), Font::bold(size));

    // Each part's name stands in a column of its own, and what it is for
    // hangs beside it.
    let names = sheet.parts.iter().map(|(name, _)| bold.width(name));
    let column = names.fold(0.0, f32::max) + size;
    for (name, says) in sheet.parts {
        face.end += gap;
        face.put(x, bold, skin.accent, name);
        face.run(
            x + column,
            PAPER_INNER - column,
            (text, line),
            skin.ink,
            says,
        );
    }

    if !sheet.claims.is_empty() {
        face.end += gap * 2.5;
        face.put(x, bold, skin.accent, GUARANTEE);
        face.end += line + 2.0;
        let indent = 1.5 * size;
        for (i, claim) in sheet.claims.iter().enumerate() {
            face.put(x, bold, skin.ink, &format!("{}.", i + 1));
            let width = PAPER_INNER - indent;
            face.run(x + indent, width, (text, line), skin.ink, claim);
        }
    }
    face
}

const GUARANTEE: &str = "Guarantee";
const DARE: &str = "Prove it wrong.";

/// The back at one size: a row for each promise to be broken, then one for
/// each thing a working of the machine is to be made to do.
fn back(sheet: &Sheet, skin: Skin, (size, line): (f32, f32)) -> Face {
    let mut face = Face::headed(sheet, skin);
    let x = PAPER_X;
    let gap = line * 0.4;
    let (text, bold) = (Font::text(size), Font::bold(size));
    let indent = 1.45 * size;
    // A row stops short of the edge, so that the program that did it can
    // stand at the end of its last line.
    let row_width = PAPER_INNER - indent - bold.width(PROOF_ROOM) - PROOF_GAP * size;
    let row = |face: &mut Face, says: &str, cases: &[&str]| {
        let first_y = face.end;
        let end = face.run(x + indent, row_width, (text, line), skin.ink, says);
        let y = face.end - line;
        // The boxes stand in a line of their own under the text.
        let mut boxes = Vec::new();
        if !cases.is_empty() {
            face.end += 5.0;
            let (wide, height) = (CASE_EMS * size, line + 2.0);
            face.put(x + indent, text, skin.soft, CASES_LABEL);
            let left = x + indent + text.width(CASES_LABEL) + 0.6 * size;
            for (i, says) in cases.iter().enumerate() {
                let at = (
                    left + i as f32 * (wide + CASE_GAP),
                    face.end - (height - text.cap()) / 2.0,
                    wide,
                    height,
                );
                boxes.push((at, says.to_string()));
            }
            face.end += height + 8.0;
        }
        face.rows.push(Row {
            first_y,
            y,
            size,
            end,
            cases: boxes,
        });
    };

    face.end += gap;
    if !sheet.claims.is_empty() {
        face.put(x, bold, skin.accent, GUARANTEE);
        face.end += line + 2.0;
        for claim in &sheet.claims {
            row(&mut face, claim, &[]);
        }
        face.end += gap * 0.75;
        face.put(x, bold, skin.accent, DARE);
        face.end += line;
    }
    for tasks in &sheet.tasks {
        face.end += gap * 1.5;
        face.run(x, PAPER_INNER, (text, line), skin.accent, &tasks.brief);
        face.end += 2.0;
        for task in &tasks.rows {
            row(&mut face, task, &tasks.cases);
        }
    }
    face
}

/// Break `text` at spaces into lines no wider than `width`.
pub fn wrap(text: &str, font: Font, width: f32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let longer = format!("{line} {word}");
        if line.is_empty() {
            line.push_str(word);
        } else if font.width(&longer) > width {
            lines.push(std::mem::replace(&mut line, word.to_string()));
        } else {
            line = longer;
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

#[cfg(test)]
pub mod tests {
    use super::*;

    #[test]
    fn wrap_breaks_at_spaces_and_keeps_every_word() {
        let font = Font::text(18.0);
        let says = "Each coin advances the credit wheel one place.";
        let width = font.width("Each coin advances the credit wheel");
        let lines = wrap(says, font, width - 1.0);
        assert_eq!(lines, ["Each coin advances the credit", "wheel one place."]);
        assert_eq!(wrap(says, font, width), [&says[..35], "one place."]);
        // A word wider than the line has a line to itself.
        assert_eq!(wrap("a incomprehensible b", font, 30.0).len(), 3);
    }

    #[test]
    fn clip_keeps_the_end() {
        let font = Font::bold(18.0);
        assert_eq!(clip("CKKL", font, font.width("CKKL") + 0.5), "CKKL");
        let room = font.width("..KKKKLL");
        assert_eq!(clip("CKKKKKKKKKLL", font, room + 0.5), "..KKKKLL");
        assert_eq!(clip("CKKKKKKKKKLL", font, room - 0.5), "..KKKLL");
    }

    /// What every scenario's sheet must pass: the text of each side fits
    /// the paper and stops short of the bottom row, the back has a row for
    /// each of `rows` things and the front none, and each row leaves room
    /// for a program as long as `program`.
    pub fn check(paper: &Paper, title: &str, rows: usize, program: &str) {
        for side in &paper.sides {
            for line in &side.lines {
                let end = line.x + line.font.width(&line.text);
                assert!(end <= PAPER_X + PAPER_INNER, "{title}: {}", line.text);
            }
            assert!(side.fits(), "{title}: {} past the foot", side.end);
        }
        let [front, back] = &paper.sides;
        assert!(front.rows.is_empty(), "{title}");
        assert_eq!(back.rows.len(), rows, "{title}");
        for (i, row) in back.rows.iter().enumerate() {
            assert!(row.first_y <= row.y, "{title}: row {i}");
            let bold = Font::bold(row.size);
            let room = PAPER_X + PAPER_INNER - row.end - PROOF_GAP * row.size;
            assert!(room >= bold.width(program), "{title}: row {i}");
            // Its boxes are on the paper, clear of the foot and each other,
            // and each holds what it says.
            for (k, ((x, y, w, h), says)) in row.cases.iter().enumerate() {
                assert!(*x >= PAPER_X && x + w <= PAPER_X + PAPER_INNER, "{title}");
                assert!(*y > row.y && y + h + 5.0 <= FOOT_Y, "{title}: row {i}");
                assert!(bold.width(says) + 4.0 <= *w, "{title}: {says}");
                if let Some(((px, _, pw, _), _)) = k.checked_sub(1).map(|p| &row.cases[p]) {
                    assert!(px + pw < *x, "{title}: row {i}");
                }
            }
            if let Some(next) = back.rows.get(i + 1) {
                let foot = row.cases.iter().map(|((_, y, _, h), _)| y + h + 5.0);
                assert!(foot.fold(0.0, f32::max) <= next.first_y, "{title}: row {i}");
            }
        }
    }

    #[test]
    fn the_foot_has_room_for_its_buttons() {
        assert!(RESET.0 + RESET.2 < TURN.0 && TURN.0 + TURN.2 < STAMP.0);
        assert!(BUTTON.width(TURN_LABEL) + 12.0 <= TURN.2);
        assert!(BUTTON.width(RESET_LABEL) + 12.0 <= RESET.2);
        assert!(TURN_LABEL.contains(TURN_KEY));
        assert!(BUTTON.width(&stamp(88, 88)) + 12.0 <= STAMP.2);
        assert!(Paper::turns(TURN.0 + 1.0, TURN.1 + 1.0));
        assert!(!Paper::resets(TURN.0 + 1.0, TURN.1 + 1.0));
    }

    /// What is promised is on both sides: stated on the front, and with a
    /// row to tick on the back. The parts are on the front alone.
    #[test]
    fn the_front_states_and_the_back_asks() {
        let sheet = Sheet {
            heading: "Manual",
            title: "A Machine",
            parts: &[("COIN", "Money."), ("LEVER", "Refund.")],
            claims: vec!["It never loses."],
            tasks: vec![
                Tasks {
                    brief: "Orders:".to_string(),
                    rows: vec!["A coin back."],
                    cases: vec![],
                },
                Tasks {
                    brief: "From anywhere:".to_string(),
                    rows: vec!["The dial at 3."],
                    cases: vec!["0", "1", "2"],
                },
            ],
        };
        let skin = Skin {
            ground: rgb(0xffffff),
            ink: rgb(0x000000),
            soft: rgb(0x888888),
            accent: rgb(0xff0000),
        };
        let mut paper = Paper::new(&sheet, skin);
        check(&paper, "A Machine", 3, "CCK");
        let has = |side: &Face, text: &str| side.lines.iter().any(|l| l.text == text);
        let [front, back] = &paper.sides;
        for text in ["COIN", "Refund.", "1.", "It never loses."] {
            assert!(has(front, text), "{text}");
        }
        assert!(!has(front, "A coin back.") && !has(back, "Refund."));
        assert!(has(back, "It never loses.") && has(back, "A coin back."));
        // What a part is for starts clear of the longest name.
        let says = front.lines.iter().find(|l| l.text == "Money.").unwrap();
        let name = Font::bold(says.font.size).width("LEVER ");
        assert!(says.x >= PAPER_X + name);
        assert!(has(back, "Orders:") && has(back, "From anywhere:"));
        // The last row has a box for each start, which can be picked once
        // the sheet is turned over, and no other row has any.
        let boxes: Vec<usize> = back.rows.iter().map(|r| r.cases.len()).collect();
        assert_eq!(boxes, [0, 0, 3]);
        let ((x, y, w, h), _) = back.rows[2].cases[1];
        let middle = (x + w / 2.0, y + h / 2.0);
        assert!(!paper.turned());
        assert_eq!(paper.case_at(middle.0, middle.1), None);
        paper.show(true);
        assert!(paper.turned());
        assert_eq!(paper.case_at(middle.0, middle.1), Some(1));
        assert_eq!(paper.case_at(x - 4.0, middle.1), None);
        assert!(paper.text().any(|t| t == "2"));
    }
}
