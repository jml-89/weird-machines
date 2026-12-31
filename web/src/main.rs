//! The browser side of weird-machines: a canvas, a sound context, and the glue
//! that passes the player's inputs to the kernel and shows what came of them.

mod audio;
mod font;
mod gfx;
mod view;

use std::cell::RefCell;
use std::rc::Rc;

use wasm_bindgen::prelude::*;
use web_sys::{HtmlCanvasElement, KeyboardEvent, MouseEvent, Window};
use wm_kernel::Session;

use audio::Audio;
use gfx::{rgb, Fit, Gfx};
use view::{Action, View};

type FrameFn = Closure<dyn FnMut(f64)>;

struct App {
    window: Window,
    canvas: HtmlCanvasElement,
    gfx: Gfx,
    audio: Audio,
    /// One sitting at each machine. What has been proved at one is kept
    /// while the player is at another.
    sessions: Vec<Session>,
    /// Which of them is on the stage.
    index: usize,
    view: View,
    last_frame: Option<f64>,
}

impl App {
    fn act(&mut self, action: Action) {
        self.audio.wake();
        match action {
            Action::Input(input) => {
                let events = self.sessions[self.index].press(input);
                self.view.enqueue(events);
            }
            Action::Reset => self.load(self.index),
            Action::Level(index) => self.load(index),
        }
    }

    /// Put this machine on the stage, as it was built.
    fn load(&mut self, index: usize) {
        self.index = index;
        self.sessions[index].reset();
        self.view = View::new(self.sessions[index].level(), index, self.sessions.len());
    }

    fn click(&mut self, x: f32, y: f32) {
        let fit = Fit::new(
            self.canvas.client_width() as f32,
            self.canvas.client_height() as f32,
        );
        let (x, y) = fit.to_stage(x, y);
        if let Some(action) = self.view.hit(x, y) {
            self.act(action);
        }
    }

    fn key(&mut self, key: &str) {
        if let Some(action) = self.view.key(key) {
            self.act(action);
        }
    }

    fn frame(&mut self, now_ms: f64) {
        let dt = match self.last_frame {
            // A tab left in the background comes back with one enormous step.
            Some(last) => ((now_ms - last) / 1000.0).clamp(0.0, 0.1) as f32,
            None => 0.0,
        };
        self.last_frame = Some(now_ms);

        // Keep the drawing surface at the canvas's size in device pixels.
        let ratio = self.window.device_pixel_ratio();
        let w = (self.canvas.client_width() as f64 * ratio).round() as u32;
        let h = (self.canvas.client_height() as f64 * ratio).round() as u32;
        if self.canvas.width() != w || self.canvas.height() != h {
            self.canvas.set_width(w);
            self.canvas.set_height(h);
        }

        let session = &self.sessions[self.index];
        self.view.update(dt, &self.audio, session);
        self.gfx.begin(w, h, rgb(0x17150f));
        self.view.draw(&mut self.gfx, session);
        self.gfx.end();
    }
}

fn run() -> Result<(), JsValue> {
    let window = web_sys::window().ok_or("no window")?;
    let canvas: HtmlCanvasElement = window
        .document()
        .and_then(|d| d.get_element_by_id("stage"))
        .ok_or("no #stage canvas")?
        .dyn_into()?;

    let levels = wm_kernel::levels();
    let view = View::new(&levels[0], 0, levels.len());
    let app = Rc::new(RefCell::new(App {
        gfx: Gfx::new(&canvas)?,
        window: window.clone(),
        canvas: canvas.clone(),
        audio: Audio::default(),
        view,
        sessions: levels.into_iter().map(Session::new).collect(),
        index: 0,
        last_frame: None,
    }));

    let on_click = {
        let app = app.clone();
        Closure::<dyn FnMut(MouseEvent)>::new(move |e: MouseEvent| {
            app.borrow_mut()
                .click(e.offset_x() as f32, e.offset_y() as f32);
        })
    };
    canvas.add_event_listener_with_callback("pointerdown", on_click.as_ref().unchecked_ref())?;
    on_click.forget();

    let on_key = {
        let app = app.clone();
        Closure::<dyn FnMut(KeyboardEvent)>::new(move |e: KeyboardEvent| {
            // Leave browser shortcuts such as Ctrl+R alone.
            if e.repeat() || e.ctrl_key() || e.meta_key() || e.alt_key() {
                return;
            }
            app.borrow_mut().key(&e.key());
        })
    };
    window.add_event_listener_with_callback("keydown", on_key.as_ref().unchecked_ref())?;
    on_key.forget();

    // The frame callback has to hand itself to the browser again each frame.
    let tick: Rc<RefCell<Option<FrameFn>>> = Rc::new(RefCell::new(None));
    let again = tick.clone();
    let request = move |w: &Window, f: &FrameFn| {
        w.request_animation_frame(f.as_ref().unchecked_ref())
            .map(|_| ())
    };
    *tick.borrow_mut() = Some(Closure::new(move |now_ms: f64| {
        app.borrow_mut().frame(now_ms);
        let window = app.borrow().window.clone();
        if let Some(f) = again.borrow().as_ref() {
            let _ = request(&window, f);
        }
    }));
    if let Some(f) = tick.borrow().as_ref() {
        request(&window, f)?;
    }
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        web_sys::console::error_1(&e);
    }
}
