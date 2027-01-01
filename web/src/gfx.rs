//! A triangle batch over WebGL: enough to draw shapes and text on a
//! fixed-size stage that is scaled to fit the canvas. A shape is one flat
//! colour, or runs from one to another. Text is quads cut from the faces'
//! atlas, a distance field, so one texture serves every size.

use std::f32::consts::TAU;

use wasm_bindgen::prelude::*;
use web_sys::{HtmlCanvasElement, WebGlBuffer, WebGlProgram, WebGlRenderingContext as Gl};
use web_sys::{WebGlShader, WebGlUniformLocation};

use crate::font::{self, Font};

/// The stage: every drawing coordinate is in these units, y down.
pub const STAGE_W: f32 = 1280.0;
pub const STAGE_H: f32 = 720.0;

pub type Rgba = [f32; 4];

pub const fn rgb(hex: u32) -> Rgba {
    [
        ((hex >> 16) & 0xff) as f32 / 255.0,
        ((hex >> 8) & 0xff) as f32 / 255.0,
        (hex & 0xff) as f32 / 255.0,
        1.0,
    ]
}

pub fn alpha(c: Rgba, a: f32) -> Rgba {
    [c[0], c[1], c[2], c[3] * a]
}

/// How the stage sits inside a `w` by `h` surface: scaled to fit, centred.
#[derive(Clone, Copy)]
pub struct Fit {
    pub scale: f32,
    pub ox: f32,
    pub oy: f32,
}

impl Fit {
    pub fn new(w: f32, h: f32) -> Fit {
        let scale = (w / STAGE_W).min(h / STAGE_H);
        Fit {
            scale,
            ox: (w - STAGE_W * scale) / 2.0,
            oy: (h - STAGE_H * scale) / 2.0,
        }
    }

    pub fn to_stage(self, x: f32, y: f32) -> (f32, f32) {
        ((x - self.ox) / self.scale, (y - self.oy) / self.scale)
    }
}

/// A turn about a pivot: local (0, 0) lands on the pivot, and a positive angle
/// turns clockwise on screen.
#[derive(Clone, Copy)]
pub struct Xf {
    cos: f32,
    sin: f32,
    tx: f32,
    ty: f32,
}

impl Xf {
    pub const IDENTITY: Xf = Xf {
        cos: 1.0,
        sin: 0.0,
        tx: 0.0,
        ty: 0.0,
    };

    pub fn pivot(x: f32, y: f32, angle: f32) -> Xf {
        Xf {
            cos: angle.cos(),
            sin: angle.sin(),
            tx: x,
            ty: y,
        }
    }

    fn apply(self, x: f32, y: f32) -> (f32, f32) {
        (
            self.tx + x * self.cos - y * self.sin,
            self.ty + x * self.sin + y * self.cos,
        )
    }
}

const VERT: &str = "
attribute vec2 a_pos;
attribute vec4 a_col;
attribute vec3 a_tex;
uniform vec2 u_scale;
uniform vec2 u_offset;
uniform vec2 u_atlas_size;
varying vec4 v_col;
varying vec3 v_tex;
void main() {
    v_col = a_col;
    v_tex = vec3(a_tex.xy / u_atlas_size, a_tex.z);
    gl_Position = vec4(a_pos * u_scale + u_offset, 0.0, 1.0);
}";

const FRAG: &str = "
precision mediump float;
varying vec4 v_col;
varying vec3 v_tex;
uniform sampler2D u_atlas;
void main() {
    // A shape has no third coordinate. For a glyph it is how many pixels of
    // the surface the field's whole range is spread over.
    float cover = 1.0;
    if (v_tex.z > 0.0) {
        float field = texture2D(u_atlas, v_tex.xy).a;
        cover = clamp((field - 0.5) * v_tex.z + 0.5, 0.0, 1.0);
    }
    gl_FragColor = vec4(v_col.rgb, v_col.a * cover);
}";

const FLOATS_PER_VERTEX: i32 = 9;
const ARC_STEPS: usize = 48;

pub struct Gfx {
    gl: Gl,
    buffer: WebGlBuffer,
    u_scale: WebGlUniformLocation,
    u_offset: WebGlUniformLocation,
    verts: Vec<f32>,
    /// How many pixels of the surface one unit of the stage is, this frame.
    scale: f32,
    /// Applied to everything drawn until it is set back to the identity.
    pub xf: Xf,
}

impl Gfx {
    pub fn new(canvas: &HtmlCanvasElement) -> Result<Gfx, JsValue> {
        let gl: Gl = canvas
            .get_context("webgl")?
            .ok_or("this browser has no WebGL")?
            .dyn_into()?;

        let program = link(&gl)?;
        gl.use_program(Some(&program));
        let buffer = gl.create_buffer().ok_or("no vertex buffer")?;
        gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&buffer));

        let stride = FLOATS_PER_VERTEX * 4;
        let a_pos = gl.get_attrib_location(&program, "a_pos") as u32;
        let a_col = gl.get_attrib_location(&program, "a_col") as u32;
        let a_tex = gl.get_attrib_location(&program, "a_tex") as u32;
        gl.enable_vertex_attrib_array(a_pos);
        gl.enable_vertex_attrib_array(a_col);
        gl.enable_vertex_attrib_array(a_tex);
        gl.vertex_attrib_pointer_with_i32(a_pos, 2, Gl::FLOAT, false, stride, 0);
        gl.vertex_attrib_pointer_with_i32(a_col, 4, Gl::FLOAT, false, stride, 8);
        gl.vertex_attrib_pointer_with_i32(a_tex, 3, Gl::FLOAT, false, stride, 24);

        gl.enable(Gl::BLEND);
        gl.blend_func(Gl::SRC_ALPHA, Gl::ONE_MINUS_SRC_ALPHA);

        let uniform = |name: &str| {
            gl.get_uniform_location(&program, name)
                .ok_or_else(|| JsValue::from(format!("no uniform {name}")))
        };
        // The faces' atlas, one byte a texel. It is the only texture.
        let atlas = gl.create_texture().ok_or("no texture")?;
        gl.bind_texture(Gl::TEXTURE_2D, Some(&atlas));
        gl.pixel_storei(Gl::UNPACK_ALIGNMENT, 1);
        gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_u8_array(
            Gl::TEXTURE_2D,
            0,
            Gl::ALPHA as i32,
            font::ATLAS_W as i32,
            font::ATLAS_H as i32,
            0,
            Gl::ALPHA,
            Gl::UNSIGNED_BYTE,
            Some(font::ATLAS),
        )?;
        for (name, value) in [
            (Gl::TEXTURE_MIN_FILTER, Gl::LINEAR),
            (Gl::TEXTURE_MAG_FILTER, Gl::LINEAR),
            (Gl::TEXTURE_WRAP_S, Gl::CLAMP_TO_EDGE),
            (Gl::TEXTURE_WRAP_T, Gl::CLAMP_TO_EDGE),
        ] {
            gl.tex_parameteri(Gl::TEXTURE_2D, name, value as i32);
        }
        gl.uniform1i(Some(&uniform("u_atlas")?), 0);
        gl.uniform2f(
            Some(&uniform("u_atlas_size")?),
            font::ATLAS_W as f32,
            font::ATLAS_H as f32,
        );

        Ok(Gfx {
            scale: 1.0,
            u_scale: uniform("u_scale")?,
            u_offset: uniform("u_offset")?,
            gl,
            buffer,
            verts: Vec::new(),
            xf: Xf::IDENTITY,
        })
    }

    /// Start a frame on a surface of `w` by `h` device pixels.
    pub fn begin(&mut self, w: u32, h: u32, clear: Rgba) {
        let (wf, hf) = (w.max(1) as f32, h.max(1) as f32);
        let fit = Fit::new(wf, hf);
        let gl = &self.gl;
        gl.viewport(0, 0, w as i32, h as i32);
        gl.clear_color(clear[0], clear[1], clear[2], 1.0);
        gl.clear(Gl::COLOR_BUFFER_BIT);
        gl.uniform2f(
            Some(&self.u_scale),
            2.0 * fit.scale / wf,
            -2.0 * fit.scale / hf,
        );
        gl.uniform2f(
            Some(&self.u_offset),
            2.0 * fit.ox / wf - 1.0,
            1.0 - 2.0 * fit.oy / hf,
        );
        self.verts.clear();
        self.scale = fit.scale;
        self.xf = Xf::IDENTITY;
    }

    pub fn end(&mut self) {
        let gl = &self.gl;
        let data = js_sys::Float32Array::from(self.verts.as_slice());
        gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&self.buffer));
        gl.buffer_data_with_array_buffer_view(Gl::ARRAY_BUFFER, &data, Gl::DYNAMIC_DRAW);
        gl.draw_arrays(
            Gl::TRIANGLES,
            0,
            self.verts.len() as i32 / FLOATS_PER_VERTEX,
        );
    }

    fn vertex(&mut self, at: (f32, f32), c: Rgba) {
        self.vertex_of(at, c, [0.0; 3]);
    }

    fn vertex_of(&mut self, (x, y): (f32, f32), c: Rgba, tex: [f32; 3]) {
        let (x, y) = self.xf.apply(x, y);
        let [u, v, range] = tex;
        self.verts
            .extend_from_slice(&[x, y, c[0], c[1], c[2], c[3], u, v, range]);
    }

    pub fn tri(&mut self, a: (f32, f32), b: (f32, f32), c: (f32, f32), col: Rgba) {
        self.vertex(a, col);
        self.vertex(b, col);
        self.vertex(c, col);
    }

    /// A convex outline, filled.
    pub fn poly(&mut self, points: &[(f32, f32)], col: Rgba) {
        for i in 1..points.len().saturating_sub(1) {
            self.tri(points[0], points[i], points[i + 1], col);
        }
    }

    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, col: Rgba) {
        self.poly(&[(x, y), (x + w, y), (x + w, y + h), (x, y + h)], col);
    }

    /// A rectangle that runs from one colour at its top to another at its
    /// bottom.
    pub fn shade(&mut self, x: f32, y: f32, w: f32, h: f32, top: Rgba, bottom: Rgba) {
        let corners = [
            ((x, y), top),
            ((x + w, y), top),
            ((x + w, y + h), bottom),
            ((x, y + h), bottom),
        ];
        for i in [0, 1, 2, 0, 2, 3] {
            self.vertex(corners[i].0, corners[i].1);
        }
    }

    /// A straight bar of this width from `a` to `b`.
    pub fn line(&mut self, a: (f32, f32), b: (f32, f32), width: f32, col: Rgba) {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let len = dx.hypot(dy);
        if len == 0.0 {
            return;
        }
        let (nx, ny) = (-dy / len * width / 2.0, dx / len * width / 2.0);
        self.poly(
            &[
                (a.0 + nx, a.1 + ny),
                (b.0 + nx, b.1 + ny),
                (b.0 - nx, b.1 - ny),
                (a.0 - nx, a.1 - ny),
            ],
            col,
        );
    }

    pub fn circle(&mut self, cx: f32, cy: f32, r: f32, col: Rgba) {
        let points: Vec<_> = (0..ARC_STEPS)
            .map(|i| {
                let a = i as f32 / ARC_STEPS as f32 * TAU;
                (cx + r * a.cos(), cy + r * a.sin())
            })
            .collect();
        self.poly(&points, col);
    }

    /// A rectangle with corners of radius `r`.
    pub fn rrect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, col: Rgba) {
        const STEPS: usize = 8;
        let corners = [
            (x + w - r, y + h - r),
            (x + r, y + h - r),
            (x + r, y + r),
            (x + w - r, y + r),
        ];
        let mut points = Vec::with_capacity(4 * (STEPS + 1));
        for (q, (cx, cy)) in corners.into_iter().enumerate() {
            for i in 0..=STEPS {
                let a = (q as f32 + i as f32 / STEPS as f32) * TAU / 4.0;
                points.push((cx + r * a.cos(), cy + r * a.sin()));
            }
        }
        self.poly(&points, col);
    }

    /// Text with its left end at `x` and the top of its capitals at `y`.
    pub fn text(&mut self, x: f32, y: f32, font: Font, col: Rgba, text: &str) {
        self.text_between((f32::MIN, f32::MAX), x, y, font, col, text);
    }

    /// Text of which only what lies between two heights is drawn: what is
    /// seen of it through a window.
    pub fn text_between(
        &mut self,
        (above, below): (f32, f32),
        x: f32,
        y: f32,
        font: Font,
        col: Rgba,
        text: &str,
    ) {
        let metrics = font.metrics();
        let unit = font.size / metrics.em;
        let range = 2.0 * metrics.spread * unit * self.scale;
        let base = y + font.cap();
        let mut pen = x;
        for c in text.chars() {
            let Some(glyph) = metrics.glyph(c) else {
                self.rect(pen, y, font::MISSING * font.size * 0.8, font.cap(), col);
                pen += font::MISSING * font.size;
                continue;
            };
            let (u, v) = (f32::from(glyph.at.0), f32::from(glyph.at.1));
            let (w, h) = (f32::from(glyph.size.0), f32::from(glyph.size.1));
            let left = pen + f32::from(glyph.offset.0) * unit;
            let top = base + f32::from(glyph.offset.1) * unit;
            // The glyph's rows that are in the window, in texels.
            let first = ((above - top) / unit).clamp(0.0, h);
            let last = ((below - top) / unit).clamp(first, h);
            let corners = [(0.0, first), (w, first), (w, last), (0.0, last)];
            for i in [0, 1, 2, 0, 2, 3] {
                let (dx, dy) = corners[i];
                let at = (left + dx * unit, top + dy * unit);
                self.vertex_of(at, col, [u + dx, v + dy, range]);
            }
            pen += glyph.advance * font.size;
        }
    }

    /// Text centred on `cx`.
    pub fn text_centred(&mut self, cx: f32, y: f32, font: Font, col: Rgba, text: &str) {
        self.text(cx - font.width(text) / 2.0, y, font, col, text);
    }

    /// Text that ends at `right`.
    pub fn text_right(&mut self, right: f32, y: f32, font: Font, col: Rgba, text: &str) {
        self.text(right - font.width(text), y, font, col, text);
    }
}

fn link(gl: &Gl) -> Result<WebGlProgram, JsValue> {
    let program = gl.create_program().ok_or("no shader program")?;
    gl.attach_shader(&program, &compile(gl, Gl::VERTEX_SHADER, VERT)?);
    gl.attach_shader(&program, &compile(gl, Gl::FRAGMENT_SHADER, FRAG)?);
    gl.link_program(&program);
    if gl
        .get_program_parameter(&program, Gl::LINK_STATUS)
        .is_truthy()
    {
        Ok(program)
    } else {
        Err(gl.get_program_info_log(&program).unwrap_or_default().into())
    }
}

fn compile(gl: &Gl, kind: u32, source: &str) -> Result<WebGlShader, JsValue> {
    let shader = gl.create_shader(kind).ok_or("no shader")?;
    gl.shader_source(&shader, source);
    gl.compile_shader(&shader);
    if gl
        .get_shader_parameter(&shader, Gl::COMPILE_STATUS)
        .is_truthy()
    {
        Ok(shader)
    } else {
        Err(gl.get_shader_info_log(&shader).unwrap_or_default().into())
    }
}
