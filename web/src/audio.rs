//! Every sound the machine makes, synthesised from oscillators on the spot.

use web_sys::{AudioContext, OscillatorType};
use wm_kernel::Dir;

#[derive(Clone, Copy)]
pub enum Sound {
    Coin,
    /// Something that is not a coin going into the slot.
    Slug,
    /// A token falling into a box inside the machine.
    Keep,
    /// A token going back up out of a box into the chute.
    Lift,
    Tick(Dir),
    /// A wheel went past its end. Deliberately the one sound that is off-key.
    Wrap,
    Drop,
    Blocked,
    Hollow,
    Jam,
    Falsified,
}

/// One enveloped oscillator: glide from `from` Hz to `to` Hz over `dur`
/// seconds, starting `delay` seconds from now, fading from `vol` to silence.
struct Tone {
    shape: OscillatorType,
    from: f32,
    to: f32,
    delay: f64,
    dur: f64,
    vol: f32,
}

fn tone(shape: OscillatorType, from: f32, to: f32, delay: f64, dur: f64, vol: f32) -> Tone {
    Tone {
        shape,
        from,
        to,
        delay,
        dur,
        vol,
    }
}

#[derive(Default)]
pub struct Audio {
    ctx: Option<AudioContext>,
}

impl Audio {
    /// Browsers only let sound start from a user gesture, so call this from
    /// inside one.
    pub fn wake(&mut self) {
        if self.ctx.is_none() {
            self.ctx = AudioContext::new().ok();
        }
        if let Some(ctx) = &self.ctx {
            let _ = ctx.resume();
        }
    }

    pub fn play(&self, sound: Sound) {
        use OscillatorType::{Sawtooth, Sine, Square, Triangle};
        let tones = match sound {
            Sound::Coin => vec![
                tone(Sine, 2637.0, 2637.0, 0.0, 0.18, 0.14),
                tone(Sine, 3951.0, 3951.0, 0.03, 0.24, 0.09),
            ],
            Sound::Slug => vec![tone(Triangle, 880.0, 620.0, 0.0, 0.12, 0.14)],
            Sound::Keep => vec![
                tone(Sine, 1760.0, 1320.0, 0.0, 0.08, 0.08),
                tone(Sine, 140.0, 90.0, 0.06, 0.1, 0.2),
            ],
            Sound::Lift => vec![
                tone(Sine, 90.0, 140.0, 0.0, 0.08, 0.16),
                tone(Sine, 660.0, 1320.0, 0.04, 0.16, 0.08),
            ],
            Sound::Tick(Dir::Forward) => vec![tone(Square, 1500.0, 700.0, 0.0, 0.035, 0.07)],
            Sound::Tick(Dir::Back) => vec![tone(Square, 950.0, 420.0, 0.0, 0.04, 0.07)],
            // A tritone over a low buzz.
            Sound::Wrap => vec![
                tone(Sine, 233.08, 233.08, 0.0, 0.7, 0.16),
                tone(Sine, 329.63, 329.63, 0.0, 0.7, 0.14),
                tone(Square, 116.54, 110.0, 0.0, 0.25, 0.04),
            ],
            Sound::Drop => vec![
                tone(Sine, 620.0, 160.0, 0.0, 0.22, 0.16),
                tone(Sine, 95.0, 60.0, 0.2, 0.12, 0.3),
            ],
            Sound::Blocked => vec![
                tone(Square, 140.0, 110.0, 0.0, 0.09, 0.09),
                tone(Square, 130.0, 100.0, 0.1, 0.09, 0.07),
            ],
            Sound::Hollow => vec![tone(Sine, 300.0, 190.0, 0.0, 0.16, 0.16)],
            Sound::Jam => vec![tone(Sawtooth, 90.0, 70.0, 0.0, 0.5, 0.12)],
            Sound::Falsified => [523.25, 659.25, 783.99, 1046.5]
                .into_iter()
                .enumerate()
                .map(|(i, f)| tone(Triangle, f, f, i as f64 * 0.09, 0.35, 0.14))
                .collect(),
        };
        if let Some(ctx) = &self.ctx {
            for t in tones {
                // A sound that fails to start is not worth stopping the game for.
                let _ = start(ctx, &t);
            }
        }
    }
}

fn start(ctx: &AudioContext, t: &Tone) -> Result<(), wasm_bindgen::JsValue> {
    let at = ctx.current_time() + t.delay;
    let end = at + t.dur;

    let osc = ctx.create_oscillator()?;
    osc.set_type(t.shape);
    osc.frequency().set_value_at_time(t.from, at)?;
    osc.frequency()
        .exponential_ramp_to_value_at_time(t.to, end)?;

    let gain = ctx.create_gain()?;
    gain.gain().set_value_at_time(t.vol, at)?;
    gain.gain().exponential_ramp_to_value_at_time(0.0001, end)?;

    osc.connect_with_audio_node(&gain)?;
    gain.connect_with_audio_node(&ctx.destination())?;
    osc.start_with_when(at)?;
    osc.stop_with_when(end)?;
    Ok(())
}
