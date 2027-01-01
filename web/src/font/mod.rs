//! The faces text is set in: Noto Sans, regular and bold, and the capitals
//! of its condensed black for the title. None of it is drawn here. The
//! glyphs are in `atlas.bin` as a distance field, one byte a texel, and
//! `metrics.rs` says where each is and how far the pen moves on after it.
//! Both are made by `web/tools/bake_font.py`, so that text measures the same
//! in a test as it does in a browser.

mod metrics;

pub use metrics::{ATLAS_H, ATLAS_W};

pub static ATLAS: &[u8] = include_bytes!("atlas.bin");

const FIRST: u32 = 32;
const GLYPHS: usize = 95;

/// One glyph. Lengths are in texels of the atlas, but for the advance, which
/// is in ems.
pub struct Glyph {
    pub advance: f32,
    /// Its corner in the atlas, and its size there.
    pub at: (u16, u16),
    pub size: (u16, u16),
    /// From the pen, on the baseline, to that corner.
    pub offset: (i16, i16),
}

pub struct Metrics {
    /// Texels to the em.
    pub em: f32,
    /// The height of a capital, in ems.
    pub cap: f32,
    /// How far from an outline the field reaches, in texels. A texel's byte
    /// runs its whole range over twice this.
    pub spread: f32,
    glyphs: [Glyph; GLYPHS],
}

impl Metrics {
    /// The glyph for `c`, if the face has it.
    pub fn glyph(&self, c: char) -> Option<&Glyph> {
        let index = (c as u32).checked_sub(FIRST)? as usize;
        self.glyphs.get(index).filter(|g| g.advance > 0.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face {
    /// For anything that is read.
    Text,
    /// For names, figures and what is pressed.
    Bold,
    /// Capitals only.
    Title,
}

/// How far the pen moves on, in ems, after a character the face lacks. It
/// is drawn as a solid block, so it gets noticed.
pub const MISSING: f32 = 0.6;

/// A face at a size: the size is that of its em, in units of the stage.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Font {
    pub face: Face,
    pub size: f32,
}

impl Font {
    pub const fn text(size: f32) -> Font {
        let face = Face::Text;
        Font { face, size }
    }

    pub const fn bold(size: f32) -> Font {
        let face = Face::Bold;
        Font { face, size }
    }

    pub const fn title(size: f32) -> Font {
        let face = Face::Title;
        Font { face, size }
    }

    pub fn metrics(self) -> &'static Metrics {
        match self.face {
            Face::Text => &metrics::TEXT,
            Face::Bold => &metrics::BOLD,
            Face::Title => &metrics::TITLE,
        }
    }

    /// The height of a capital. Text is placed by the top of its capitals.
    pub fn cap(self) -> f32 {
        self.metrics().cap * self.size
    }

    #[cfg(test)]
    pub fn has(self, c: char) -> bool {
        self.metrics().glyph(c).is_some()
    }

    /// How far the pen moves on after `c`.
    pub fn advance(self, c: char) -> f32 {
        self.metrics().glyph(c).map_or(MISSING, |g| g.advance) * self.size
    }

    pub fn width(self, text: &str) -> f32 {
        text.chars().map(|c| self.advance(c)).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_atlas_is_as_big_as_the_metrics_say() {
        assert_eq!(ATLAS.len(), (ATLAS_W * ATLAS_H) as usize);
        for face in [Face::Text, Face::Bold, Face::Title] {
            let font = Font { face, size: 1.0 };
            for g in font.metrics().glyphs.iter() {
                assert!(u32::from(g.at.0 + g.size.0) <= ATLAS_W);
                assert!(u32::from(g.at.1 + g.size.1) <= ATLAS_H);
            }
        }
    }

    #[test]
    fn text_is_measured_by_its_glyphs() {
        let font = Font::text(20.0);
        assert!(font.width("i") < font.width("m"));
        assert_eq!(font.width("mi"), font.width("m") + font.width("i"));
        assert_eq!(font.width(""), 0.0);
        assert!(font.cap() > 12.0 && font.cap() < 16.0);
        // A space has no shape and is a glyph all the same.
        assert!(font.has(' ') && font.has('~') && !font.has('\u{e9}'));
        assert_eq!(font.advance('\u{e9}'), MISSING * 20.0);
        // The title's face has capitals and nothing else.
        assert!(Font::title(1.0).has('W') && !Font::title(1.0).has('w'));
        assert!(Font::bold(20.0).width("Reset") > font.width("Reset"));
    }
}
