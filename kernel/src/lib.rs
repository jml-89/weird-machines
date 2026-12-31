//! The weird-machines kernel: every rule of the game, and nothing about how it
//! is shown or heard.
//!
//! A machine is made of wheels and linkages and obeys three laws:
//!
//! 1. **Wheels wrap.** A wheel has a fixed number of positions; going past
//!    either end comes back round.
//! 2. **Notches are local.** A pawl senses one position of one wheel. It cannot
//!    compare, and it cannot sense a range.
//! 3. **Linkages are conditional nudges.** When something happens, and no pawl
//!    objects, wheels are nudged. Nudges cascade.

pub mod gumball;
pub mod level;
pub mod machine;

pub use level::{Level, Session, Verdict};
pub use machine::{
    Dir, Effect, Event, Hopper, HopperId, InputId, Linkage, Machine, Notch, Trigger, Wheel, WheelId,
};
