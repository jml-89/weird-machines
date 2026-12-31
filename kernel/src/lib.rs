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
pub mod gumball11;
pub mod level;
pub mod machine;

pub use level::{Level, Session, Verdict};
pub use machine::{
    Dir, Effect, Event, Hopper, HopperId, InputId, Linkage, Machine, Notch, Trigger, Wheel, WheelId,
};

/// Every machine in the game, in the order the player meets them.
pub fn levels() -> Vec<Level> {
    vec![gumball::level(), gumball11::level()]
}

/// What must be true of every machine, whichever it is. A new level that
/// breaks one of these fails here, before anyone plays it.
#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn every_machine_is_well_formed() {
        for level in levels() {
            let (m, t) = (&level.machine, level.title);
            let wheel = |id: WheelId| m.wheels.get(id.0).unwrap_or_else(|| panic!("{t}: {id:?}"));
            for w in &m.wheels {
                assert!(w.size >= 2 && w.pos < w.size, "{t}: wheel {}", w.name);
            }
            assert!(level.claim.hopper.0 < m.hoppers.len(), "{t}: claim hopper");
            assert!(level.claim.cost.0 < m.inputs.len(), "{t}: claim input");
            for k in &m.linkages {
                match k.trigger {
                    Trigger::Input(i) => assert!(i.0 < m.inputs.len(), "{t}: {i:?}"),
                    Trigger::Wrap { wheel: w, .. } => {
                        wheel(w);
                    }
                }
                for n in &k.pawls {
                    assert!(n.at < wheel(n.wheel).size, "{t}: {n:?} is off its wheel");
                }
                for e in &k.effects {
                    match *e {
                        Effect::Nudge { wheel: w, .. } => {
                            wheel(w);
                        }
                        Effect::Release { hopper } => {
                            assert!(hopper.0 < m.hoppers.len(), "{t}: {hopper:?}")
                        }
                    }
                }
            }
            for i in 0..m.inputs.len() {
                let worked = Trigger::Input(InputId(i));
                assert!(
                    m.linkages.iter().any(|k| k.trigger == worked),
                    "{t}: {} is connected to nothing",
                    m.inputs[i]
                );
            }
        }
    }

    /// Nothing the player can do, from anywhere they can get to, jams one.
    #[test]
    fn no_machine_can_be_jammed() {
        for level in levels() {
            let key = |m: &Machine| -> (Vec<u8>, Vec<u32>) {
                (
                    m.wheels.iter().map(|w| w.pos).collect(),
                    m.hoppers.iter().map(|h| h.count).collect(),
                )
            };
            let mut seen = HashSet::new();
            let mut todo = vec![level.machine.clone()];
            while let Some(machine) = todo.pop() {
                if !seen.insert(key(&machine)) {
                    continue;
                }
                for input in (0..machine.inputs.len()).map(InputId) {
                    let mut next = machine.clone();
                    let events = next.press(input);
                    assert!(!events.contains(&Event::Jam), "{}", level.title);
                    todo.push(next);
                }
            }
        }
    }

    /// Every guarantee can be proved wrong: that is the game.
    #[test]
    fn every_guarantee_is_false() {
        for l in levels() {
            let (cost, _) = level::cheapest(&l).unwrap_or_else(|| panic!("{}", l.title));
            assert!(cost < l.claim.claimed, "{}", l.title);
        }
    }
}
