//! The sheet that stands beside a machine. Its front says what the machine
//! is for and what that promises; turned over, it has a row to tick for each
//! thing to be done against it. A thing to be done from several starts has a
//! box for each start under its row, which shows how the tape so far does
//! from there and can be picked to watch it. It is the same sheet whatever
//! the machine is made of; only its wording and its colours are the
//! scenario's.

use crate::font::ADVANCE;
use crate::gfx::{alpha, rgb, Gfx, Rgba};

pub const PAPER: (f32, f32, f32, f32) = (600.0, 20.0, 650.0, 680.0);
const PAD: f32 = 24.0;
pub const PAPER_X: f32 = PAPER.0 + PAD;
pub const PAPER_INNER: f32 = PAPER.2 - 2.0 * PAD;
/// The text is set at the first of these sizes that fits: scale, columns,
/// line height.
const FACES: [(f32, usize, f32); 2] = [(2.0, 50, 20.0), (1.5, 66, 15.0)];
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
    /// What kind of sheet it is: a manual, a spec.
    pub heading: &'a str,
    pub title: &'a str,
    /// What the machine says it does, a paragraph at a time.
    pub text: &'a [&'a str],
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
    scale: f32,
    colour: Rgba,
    text: String,
}

/// Where one claim or task sits on the sheet.
struct Row {
    /// Its first line and its last.
    first_y: f32,
    y: f32,
    scale: f32,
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
        let side = |set: fn(&Sheet, Skin, (f32, usize, f32)) -> Face| {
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
            g.text(line.x, line.y, line.scale, line.colour, &line.text);
        }

        // Each row has a box to tick, and beside it the shortest program
        // found for it so far.
        for (row, mark) in side.rows.iter().zip(marks) {
            let side = 4.0 * row.scale;
            let (bx, by) = (x, row.first_y + 1.5 * row.scale);
            g.rect(bx, by, side, side, ink);
            let fill = if mark.done { accent } else { ground };
            g.rect(bx + 1.0, by + 1.0, side - 2.0, side - 2.0, fill);
            if let Some(proof) = &mark.proof {
                let room = ((x + inner - row.end) / (ADVANCE * row.scale)) as usize;
                let text = clip(proof, room.max(3) - 2);
                let left = x + inner - Gfx::text_width(&text, row.scale);
                g.text(left, row.y, row.scale, accent, &text);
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
                let top = cy + (ch - 7.0 * row.scale) / 2.0;
                g.text_centred(cx + cw / 2.0, top, row.scale, pen, says);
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
            let text = format!("{done} OF {} DONE", marks.len());
            g.text_centred(sx + sw / 2.0, sy + 10.0, 2.0, ground, &text);
        }

        let (rx, ry, rw, rh) = RESET;
        g.rrect(rx, ry, rw, rh, 6.0, ink);
        g.text_centred(rx + rw / 2.0, ry + 10.0, 2.0, ground, "RESET (R)");
        let (tx, ty, tw, th) = TURN;
        g.rrect(tx, ty, tw, th, 6.0, ink);
        g.text_centred(tx + tw / 2.0, ty + 10.0, 2.0, ground, TURN_LABEL);
    }
}

const TURN_LABEL: &str = "TURN OVER (T)";
/// How many columns at the end of a row are kept clear for its program.
const PROOF_COLS: usize = 14;
/// What stands before a row's boxes, how many columns wide a box is, and the
/// space between two.
const CASES_LABEL: &str = "FROM";
const CASE_COLS: usize = 3;
const CASE_GAP: f32 = 6.0;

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
        face.put(PAPER_X, 3.0, skin.ink, sheet.heading);
        face.end += 32.0;
        face.put(PAPER_X, 2.0, skin.soft, sheet.title);
        face.end += 24.0;
        face
    }

    /// Whether the text stops short of the bottom row.
    fn fits(&self) -> bool {
        self.end <= FOOT_Y - 10.0
    }

    /// Set `text` where the side ends so far, without moving on.
    fn put(&mut self, x: f32, scale: f32, colour: Rgba, text: &str) {
        self.lines.push(Line {
            x,
            y: self.end,
            scale,
            colour,
            text: text.to_string(),
        });
    }

    /// Set `text` from `x`, wrapped to `cols`, a line at a time. Says where
    /// its last line ends.
    fn run(
        &mut self,
        x: f32,
        cols: usize,
        (scale, line): (f32, f32),
        ink: Rgba,
        text: &str,
    ) -> f32 {
        let mut end = x;
        for text in wrap(text, cols) {
            end = x + Gfx::text_width(&text, scale);
            self.put(x, scale, ink, &text);
            self.end += line;
        }
        end
    }
}

/// `text`, or as much of its end as fits in `cols` after a mark that some
/// was left off.
pub fn clip(text: &str, cols: usize) -> String {
    if text.len() <= cols {
        text.to_string()
    } else {
        format!("..{}", &text[text.len() - cols.saturating_sub(2)..])
    }
}

/// The front at one size: what the machine is for, and what that promises.
fn front(sheet: &Sheet, skin: Skin, (scale, cols, line): (f32, usize, f32)) -> Face {
    let mut face = Face::headed(sheet, skin);
    let x = PAPER_X;
    let gap = line * 0.4;
    let wide = |chars: usize| chars as f32 * ADVANCE * scale;
    for paragraph in sheet.text {
        face.end += gap;
        face.run(x, cols, (scale, line), skin.ink, paragraph);
    }

    // Each part's name stands in a column of its own, and what it is for
    // hangs beside it.
    let names = sheet.parts.iter().map(|(name, _)| name.len());
    let column = names.max().unwrap_or(0) + 2;
    for (name, says) in sheet.parts {
        face.end += gap;
        face.put(x, scale, skin.accent, name);
        face.run(
            x + wide(column),
            cols - column,
            (scale, line),
            skin.ink,
            says,
        );
    }

    if !sheet.claims.is_empty() {
        face.end += gap * 2.5;
        face.put(x, scale, skin.accent, "GUARANTEE");
        face.end += line + 2.0;
        for (i, claim) in sheet.claims.iter().enumerate() {
            face.put(x, scale, skin.ink, &format!("{}.", i + 1));
            face.run(x + wide(3), cols - 3, (scale, line), skin.ink, claim);
        }
    }
    face
}

/// The back at one size: a row for each promise to be broken, then one for
/// each thing a working of the machine is to be made to do.
fn back(sheet: &Sheet, skin: Skin, (scale, cols, line): (f32, usize, f32)) -> Face {
    let mut face = Face::headed(sheet, skin);
    let x = PAPER_X;
    let gap = line * 0.4;
    let indent = 7.0 * scale;
    let row_cols = cols - (indent / (ADVANCE * scale)).ceil() as usize;
    // A row stops short of the edge, so that the program that did it can
    // stand at the end of its last line.
    let wide = |chars: usize| chars as f32 * ADVANCE * scale;
    let row = |face: &mut Face, text: &str, cases: &[&str]| {
        let first_y = face.end;
        let cols = row_cols - PROOF_COLS;
        let end = face.run(x + indent, cols, (scale, line), skin.ink, text);
        let y = face.end - line;
        // The boxes stand in a line of their own under the text.
        let mut boxes = Vec::new();
        if !cases.is_empty() {
            face.end += 3.0;
            let (height, step) = (line + 2.0, wide(CASE_COLS) + CASE_GAP);
            face.put(x + indent, scale, skin.soft, CASES_LABEL);
            let left = x + indent + wide(CASES_LABEL.len() + 1);
            for (i, says) in cases.iter().enumerate() {
                let at = (
                    left + i as f32 * step,
                    face.end - 4.0,
                    wide(CASE_COLS),
                    height,
                );
                boxes.push((at, says.to_string()));
            }
            face.end += height + 8.0;
        }
        face.rows.push(Row {
            first_y,
            y,
            scale,
            end,
            cases: boxes,
        });
    };

    face.end += gap;
    if !sheet.claims.is_empty() {
        face.put(x, scale, skin.accent, "GUARANTEE");
        face.end += line + 2.0;
        for claim in &sheet.claims {
            row(&mut face, claim, &[]);
        }
        face.end += gap * 0.75;
        face.put(x, scale, skin.accent, "PROVE IT WRONG.");
        face.end += line;
    }
    for tasks in &sheet.tasks {
        face.end += gap * 1.5;
        face.run(x, cols, (scale, line), skin.accent, &tasks.brief);
        face.end += 2.0;
        for task in &tasks.rows {
            row(&mut face, task, &tasks.cases);
        }
    }
    face
}

/// Break `text` at spaces into lines of at most `cols` characters.
pub fn wrap(text: &str, cols: usize) -> Vec<String> {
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
pub mod tests {
    use super::*;

    #[test]
    fn wrap_breaks_at_spaces_and_keeps_every_word() {
        let lines = wrap("EACH COIN ADVANCES THE CREDIT WHEEL ONE PLACE.", 32);
        assert_eq!(lines, ["EACH COIN ADVANCES THE CREDIT", "WHEEL ONE PLACE."]);
    }

    #[test]
    fn clip_keeps_the_end() {
        assert_eq!(clip("CKKL", 8), "CKKL");
        assert_eq!(clip("CKKKKKKKKKLL", 8), "..KKKKLL");
    }

    /// What every scenario's sheet must pass: the text of each side fits
    /// the paper and stops short of the bottom row, the back has a row for
    /// each of `rows` things and the front none, and each row leaves room
    /// for a program as long as `program`.
    pub fn check(paper: &Paper, title: &str, rows: usize, program: &str) {
        for side in &paper.sides {
            for line in &side.lines {
                let width = Gfx::text_width(&line.text, line.scale);
                assert!(width <= PAPER_INNER, "{title}: {}", line.text);
            }
            assert!(side.fits(), "{title}: {} past the foot", side.end);
        }
        let [front, back] = &paper.sides;
        assert!(front.rows.is_empty(), "{title}");
        assert_eq!(back.rows.len(), rows, "{title}");
        for (i, row) in back.rows.iter().enumerate() {
            assert!(row.first_y <= row.y, "{title}: row {i}");
            let room = PAPER_X + PAPER_INNER - row.end;
            let program = Gfx::text_width(&format!("  {program}"), row.scale);
            assert!(room >= program, "{title}: row {i}");
            // Its boxes are on the paper, clear of the foot and each other,
            // and each holds what it says.
            for (k, ((x, y, w, h), says)) in row.cases.iter().enumerate() {
                assert!(*x >= PAPER_X && x + w <= PAPER_X + PAPER_INNER, "{title}");
                assert!(*y > row.y && y + h + 5.0 <= FOOT_Y, "{title}: row {i}");
                assert!(
                    Gfx::text_width(says, row.scale) + 4.0 <= *w,
                    "{title}: {says}"
                );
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
        assert!(Gfx::text_width(TURN_LABEL, 2.0) + 12.0 <= TURN.2);
        assert!(TURN_LABEL.contains(TURN_KEY));
        assert!(Gfx::text_width("88 OF 88 DONE", 2.0) + 12.0 <= STAMP.2);
        assert!(Paper::turns(TURN.0 + 1.0, TURN.1 + 1.0));
        assert!(!Paper::resets(TURN.0 + 1.0, TURN.1 + 1.0));
    }

    /// What is promised is on both sides: stated on the front, and with a
    /// row to tick on the back. The parts are on the front alone.
    #[test]
    fn the_front_states_and_the_back_asks() {
        let sheet = Sheet {
            heading: "MANUAL",
            title: "A MACHINE",
            text: &["IT VENDS."],
            parts: &[("COIN", "MONEY."), ("LEVER", "REFUND.")],
            claims: vec!["IT NEVER LOSES."],
            tasks: vec![
                Tasks {
                    brief: "ORDERS:".to_string(),
                    rows: vec!["A COIN BACK."],
                    cases: vec![],
                },
                Tasks {
                    brief: "FROM ANYWHERE:".to_string(),
                    rows: vec!["THE DIAL AT 3."],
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
        check(&paper, "A MACHINE", 3, "CCK");
        let has = |side: &Face, text: &str| side.lines.iter().any(|l| l.text == text);
        let [front, back] = &paper.sides;
        for text in ["IT VENDS.", "COIN", "REFUND.", "1.", "IT NEVER LOSES."] {
            assert!(has(front, text), "{text}");
        }
        assert!(!has(front, "A COIN BACK.") && !has(back, "REFUND."));
        assert!(has(back, "IT NEVER LOSES.") && has(back, "A COIN BACK."));
        // What a part is for starts clear of the longest name.
        let says = front.lines.iter().find(|l| l.text == "MONEY.").unwrap();
        assert!(says.x >= PAPER_X + Gfx::text_width("LEVER ", says.scale));
        assert!(has(back, "ORDERS:") && has(back, "FROM ANYWHERE:"));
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
