//! The sheet that stands beside a machine: what it says it does, what that
//! promises, and a row to tick for each thing to be done against it. It is
//! the same sheet whatever the machine is made of; only its wording and its
//! colours are the scenario's.

use crate::font::ADVANCE;
use crate::gfx::{alpha, rgb, Gfx, Rgba};

pub const PAPER: (f32, f32, f32, f32) = (600.0, 20.0, 650.0, 680.0);
const PAD: f32 = 24.0;
pub const PAPER_X: f32 = PAPER.0 + PAD;
pub const PAPER_INNER: f32 = PAPER.2 - 2.0 * PAD;
/// The text is set at the first of these sizes that fits: scale, columns,
/// line height.
const FACES: [(f32, usize, f32); 2] = [(2.0, 50, 20.0), (1.5, 66, 15.0)];
/// The bottom row: reset on the left, the stamp beside it.
pub const FOOT_Y: f32 = PAPER.1 + PAPER.3 - PAD - 34.0;
pub const RESET: (f32, f32, f32, f32) = (PAPER_X, FOOT_Y, 132.0, 34.0);
const STAMP: (f32, f32, f32, f32) = (PAPER_X + 148.0, FOOT_Y, PAPER_INNER - 148.0, 34.0);

/// What a sheet says.
pub struct Sheet<'a> {
    /// What kind of sheet it is: a manual, a spec.
    pub heading: &'a str,
    pub title: &'a str,
    /// What the machine says it does, a paragraph at a time.
    pub text: &'a [&'a str],
    /// What that promises. Each has a row.
    pub claims: Vec<&'a str>,
    /// What stands over the tasks.
    pub brief: String,
    /// Things one working of the machine is to be made to do. Each has a
    /// row, after the claims'.
    pub tasks: Vec<&'a str>,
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
}

/// How one row stands: whether it has been done in this attempt, and the
/// shortest program known for it.
pub struct Mark {
    pub done: bool,
    pub proof: Option<String>,
}

pub struct Paper {
    skin: Skin,
    lines: Vec<Line>,
    rows: Vec<Row>,
    /// Where the text ends.
    end: f32,
}

impl Paper {
    pub fn new(sheet: &Sheet, skin: Skin) -> Paper {
        let last = FACES.len() - 1;
        for (i, &face) in FACES.iter().enumerate() {
            let paper = set(sheet, skin, face);
            if i == last || paper.fits() {
                return paper;
            }
        }
        unreachable!("there is always a last face")
    }

    /// Whether the text stops short of the bottom row.
    fn fits(&self) -> bool {
        self.end <= FOOT_Y - 10.0
    }

    /// Every line of the sheet's fixed text.
    #[cfg(test)]
    pub fn text(&self) -> impl Iterator<Item = &str> {
        self.lines.iter().map(|l| l.text.as_str())
    }

    /// Whether this point of the stage is on the reset button.
    pub fn resets(x: f32, y: f32) -> bool {
        let (rx, ry, rw, rh) = RESET;
        x >= rx && x <= rx + rw && y >= ry && y <= ry + rh
    }

    /// Draw the sheet with a mark for each row.
    pub fn draw(&self, g: &mut Gfx, marks: &[Mark]) {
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
        for line in &self.lines {
            g.text(line.x, line.y, line.scale, line.colour, &line.text);
        }

        // Each row has a box to tick, and beside it the shortest program
        // found for it so far.
        for (row, mark) in self.rows.iter().zip(marks) {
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

/// The sheet set at one size.
fn set(sheet: &Sheet, skin: Skin, (scale, cols, line): (f32, usize, f32)) -> Paper {
    let mut lines = Vec::new();
    let mut rows = Vec::new();
    let mut y = PAPER.1 + PAD;
    let x = PAPER_X;
    let gap = line * 0.4;
    let mut put = |x: f32, y: f32, scale: f32, colour: Rgba, text: &str| {
        lines.push(Line {
            x,
            y,
            scale,
            colour,
            text: text.to_string(),
        });
    };

    put(x, y, 3.0, skin.ink, sheet.heading);
    y += 32.0;
    put(x, y, 2.0, skin.soft, sheet.title);
    y += 24.0;
    for paragraph in sheet.text {
        y += gap;
        for text in wrap(paragraph, cols) {
            put(x, y, scale, skin.ink, &text);
            y += line;
        }
    }
    y += gap * 1.5;

    let indent = 7.0 * scale;
    let row_cols = cols - (indent / (ADVANCE * scale)).ceil() as usize;
    let mut row = |put: &mut dyn FnMut(f32, f32, f32, Rgba, &str), y: &mut f32, text: &str| {
        let first_y = *y;
        let mut end = x + indent;
        for text in wrap(text, row_cols) {
            end = x + indent + Gfx::text_width(&text, scale);
            put(x + indent, *y, scale, skin.ink, &text);
            *y += line;
        }
        rows.push(Row {
            first_y,
            y: *y - line,
            scale,
            end,
        });
    };

    // What the sheet promises comes first, then what one working of the
    // machine is to be made to do.
    if !sheet.claims.is_empty() {
        put(x, y, scale, skin.accent, "GUARANTEE");
        y += line + 2.0;
        for claim in &sheet.claims {
            row(&mut put, &mut y, claim);
        }
        y += gap * 0.75;
        put(x, y, scale, skin.accent, "PROVE IT WRONG.");
        y += line;
    }
    if !sheet.tasks.is_empty() {
        y += gap * 1.5;
        for text in wrap(&sheet.brief, row_cols) {
            put(x, y, scale, skin.accent, &text);
            y += line;
        }
        y += 2.0;
        for task in &sheet.tasks {
            row(&mut put, &mut y, task);
        }
    }
    Paper {
        skin,
        lines,
        rows,
        end: y,
    }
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

    /// What every scenario's sheet must pass: its text fits the paper and
    /// stops short of the bottom row, there is a row for each of `rows`
    /// things, and each row leaves room for a program as long as `program`.
    pub fn check(paper: &Paper, title: &str, rows: usize, program: &str) {
        for line in &paper.lines {
            let width = Gfx::text_width(&line.text, line.scale);
            assert!(width <= PAPER_INNER, "{title}: {}", line.text);
        }
        assert!(paper.fits(), "{title}: {} past the foot", paper.end);
        assert_eq!(paper.rows.len(), rows, "{title}");
        for (i, row) in paper.rows.iter().enumerate() {
            assert!(row.first_y <= row.y, "{title}: row {i}");
            let room = PAPER_X + PAPER_INNER - row.end;
            let program = Gfx::text_width(&format!("  {program}"), row.scale);
            assert!(room >= program, "{title}: row {i}");
        }
    }
}
