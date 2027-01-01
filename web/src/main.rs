//! The browser side of weird-machines: a canvas, a sound context, and the glue
//! that passes the player's inputs to the kernel and shows what came of them.

mod audio;
mod font;
mod gfx;
mod menu;
mod paper;
mod scenario;
mod view;

use std::cell::RefCell;
use std::rc::Rc;

use wasm_bindgen::prelude::*;
use web_sys::{HtmlCanvasElement, KeyboardEvent, MouseEvent, Window};

use audio::Audio;
use gfx::{Fit, Gfx};
use scenario::Scenario;

type FrameFn = Closure<dyn FnMut(f64)>;

struct App {
    window: Window,
    canvas: HtmlCanvasElement,
    gfx: Gfx,
    audio: Audio,
    scenarios: Vec<Scenario>,
    /// Which of them is on the stage. None is: the menu is.
    at: Option<usize>,
    last_frame: Option<f64>,
    /// How long the menu has been on the stage, in seconds.
    menu_for: f32,
}

impl App {
    /// Put this scenario on the stage, as it was built.
    fn open(&mut self, index: usize) {
        self.scenarios[index].restart();
        self.at = Some(index);
    }

    /// Back to the menu, which opens afresh.
    fn leave(&mut self) {
        self.at = None;
        self.menu_for = 0.0;
    }

    fn click(&mut self, x: f32, y: f32) {
        self.audio.wake();
        let fit = Fit::new(
            self.canvas.client_width() as f32,
            self.canvas.client_height() as f32,
        );
        let (x, y) = fit.to_stage(x, y);
        match self.at {
            None => {
                if let Some(index) = menu::hit(x, y, self.scenarios.len()) {
                    self.open(index);
                }
            }
            Some(_) if menu::back_hit(x, y) => self.leave(),
            Some(index) => self.scenarios[index].click(x, y),
        }
    }

    fn key(&mut self, key: &str) {
        self.audio.wake();
        match self.at {
            None => {
                if let Some(index) = menu::key(key, self.scenarios.len()) {
                    self.open(index);
                }
            }
            Some(_) if menu::leaves(key) => self.leave(),
            Some(index) => self.scenarios[index].key(key),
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

        match self.at {
            None => {
                let cards: Vec<_> = self.scenarios.iter().map(Scenario::card).collect();
                self.gfx.begin(w, h, menu::GROUND);
                self.menu_for += dt;
                menu::draw(&mut self.gfx, &cards, self.menu_for);
            }
            Some(index) => {
                let scenario = &mut self.scenarios[index];
                scenario.update(dt, &self.audio);
                self.gfx.begin(w, h, menu::GROUND);
                scenario.draw(&mut self.gfx);
                menu::draw_back(&mut self.gfx);
            }
        }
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

    let app = Rc::new(RefCell::new(App {
        gfx: Gfx::new(&canvas)?,
        window: window.clone(),
        canvas: canvas.clone(),
        audio: Audio::default(),
        scenarios: Scenario::all(),
        at: None,
        last_frame: None,
        menu_for: 0.0,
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
