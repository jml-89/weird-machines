//! The weird-machines kernel: the clockwork engine and the machine built on
//! it, and nothing about how either is shown or heard.
//!
//! A machine is made of wheels, hoppers, chutes and linkages. These five
//! things are true of the engine as it stands. They were arrived at with the
//! machines there are, and the next may well need more:
//!
//! 1. **Wheels wrap.** A wheel has a fixed number of positions; going past
//!    either end comes back round.
//! 2. **Notches are local.** A pawl senses one position of one wheel. It cannot
//!    compare, and it cannot sense a range.
//! 3. **Linkages are conditional nudges.** When something happens, and no pawl
//!    objects, wheels are nudged. Nudges cascade.
//! 4. **Chutes are blind.** A chute keeps its tokens in the order they came
//!    and lets the first one go without knowing what it is. A linkage can
//!    feel what it was only once it has left.
//! 5. **Hoppers are blinder.** Nothing can feel what a hopper holds, or that
//!    a token has left it. A linkage can feel only that one was asked for a
//!    token and had none.

pub mod gumball1;
pub mod gumball13;
pub mod gumball2;
pub mod gumball3;
pub mod level;
pub mod machine;

pub use level::{runs, Goal, Item, Level, Order, Run, Session, Start, Tally, Verdict};
pub use machine::{
    Chute, ChuteId, Dest, Dir, Effect, Event, Hopper, HopperId, InputId, Kind, Linkage, Machine,
    Notch, Trigger, Wheel, WheelId,
};

/// Every machine in the game, in the order the player meets them.
pub fn levels() -> Vec<Level> {
    vec![
        gumball1::level(),
        gumball2::level(),
        gumball3::level(),
        gumball13::level(),
    ]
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
            let hopper = |h: HopperId| assert!(h.0 < m.hoppers.len(), "{t}: {h:?}");
            let chute = |c: ChuteId| assert!(c.0 < m.chutes.len(), "{t}: {c:?}");
            let kind = |k: Kind| assert!(k.0 < m.kinds.len(), "{t}: {k:?}");
            let dest = |d: Dest| match d {
                Dest::Hopper(h) => hopper(h),
                Dest::Out => {}
            };
            for c in &m.chutes {
                assert!(c.holds.len() <= c.room, "{t}: {} is overfull", c.name);
                c.holds.iter().for_each(|&k| kind(k));
            }
            assert!(!level.orders.is_empty(), "{t}: nothing to do");
            kind(level.money);
            if let Some(till) = level.till {
                hopper(till);
            }
            // The guarantee comes first, and every start is the machine as
            // built with its wheels, hoppers and chutes left otherwise.
            let claims = level.orders.iter().take_while(|o| o.goal.is_claim());
            let rest = level.orders.iter().skip(claims.count());
            assert!(
                rest.clone().all(|o| !o.goal.is_claim()),
                "{t}: a late claim"
            );
            let programs = rest.filter(|o| o.goal.from_every_start());
            assert_eq!(programs.count() > 0, !level.starts.is_empty(), "{t}");
            if let Some(first) = level.starts.first() {
                assert_eq!(first.machine, *m, "{t}: the first start is as built");
            }
            for (i, start) in level.starts.iter().enumerate() {
                let (s, n) = (&start.machine, start.name);
                assert_eq!((&s.kinds, &s.inputs), (&m.kinds, &m.inputs), "{t}: {n}");
                assert_eq!(s.linkages, m.linkages, "{t}: {n}");
                let sizes = |m: &Machine| m.wheels.iter().map(|w| w.size).collect::<Vec<_>>();
                assert_eq!(sizes(s), sizes(m), "{t}: {n}");
                assert!(s.wheels.iter().all(|w| w.pos < w.size), "{t}: {n}");
                assert_eq!(s.hoppers.len(), m.hoppers.len(), "{t}: {n}");
                assert_eq!(s.chutes.len(), m.chutes.len(), "{t}: {n}");
                let named = |o: &Start| o.name == n || o.machine == *s;
                assert!(!level.starts[..i].iter().any(named), "{t}: {n} twice");
            }
            for order in &level.orders {
                let o = order.text;
                match &order.goal {
                    Goal::Price { hopper: h, .. } | Goal::Only { hopper: h } => hopper(*h),
                    Goal::Profit => {}
                    Goal::Audit {
                        wheel: w,
                        hopper: h,
                    } => {
                        wheel(*w);
                        hopper(*h);
                    }
                    Goal::Earned { till, sold, .. } => {
                        hopper(*till);
                        hopper(*sold);
                    }
                    Goal::Round { wheel: w } => {
                        wheel(*w);
                    }
                    Goal::Hold { wheel: w, at }
                    | Goal::Program { wheel: w, at }
                    | Goal::Read { wheel: w, at }
                    | Goal::Always { wheel: w, at } => {
                        assert!(*at < wheel(*w).size, "{t}: {o}");
                    }
                    Goal::Pull { input, runs } => {
                        assert!(input.0 < m.inputs.len(), "{t}: {o}");
                        assert!(runs.iter().all(|r| r.count > 0), "{t}: {o}");
                        for run in runs {
                            match run.item {
                                Item::Hopper(h) => hopper(h),
                                Item::Token(k) => kind(k),
                            }
                        }
                    }
                }
            }
            for k in &m.linkages {
                match k.trigger {
                    Trigger::Input(i) => assert!(i.0 < m.inputs.len(), "{t}: {i:?}"),
                    Trigger::Wrap { wheel: w, .. } => {
                        wheel(w);
                    }
                    Trigger::Leaves { chute: c, kind: k } => {
                        chute(c);
                        kind(k);
                    }
                    Trigger::Lands { at } => dest(at),
                    Trigger::Dry { chute: c } => chute(c),
                    Trigger::Empty { hopper: h } => hopper(h),
                }
                for n in &k.pawls {
                    assert!(n.at < wheel(n.wheel).size, "{t}: {n:?} is off its wheel");
                }
                for e in &k.effects {
                    match *e {
                        Effect::Nudge { wheel: w, .. } => {
                            wheel(w);
                        }
                        Effect::Release { hopper: h } => hopper(h),
                        Effect::Insert { chute: c, kind: k } => {
                            chute(c);
                            kind(k);
                        }
                        Effect::Fall { chute: c, to } => {
                            chute(c);
                            dest(to);
                        }
                        Effect::Pass {
                            hopper: h,
                            chute: c,
                            kind: k,
                        } => {
                            hopper(h);
                            chute(c);
                            kind(k);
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

    /// Nothing the player can do, from anywhere they can get to from any
    /// start, jams one.
    /// A hopper matters to a cascade only through what it can still give, so
    /// two machines are told apart by their wheels, their chutes and what
    /// each hopper holds up to `PLENTY`. A cascade may run once for each token
    /// a hopper gives up, so this says nothing of hoppers holding hundreds.
    #[test]
    fn no_machine_can_be_jammed() {
        const PLENTY: u32 = 24;
        for level in levels() {
            let key = |m: &Machine| {
                let wheels: Vec<u8> = m.wheels.iter().map(|w| w.pos).collect();
                let chutes: Vec<_> = m.chutes.iter().map(|c| c.holds.clone()).collect();
                let hoppers: Vec<u32> = m.hoppers.iter().map(|h| h.count.min(PLENTY)).collect();
                (wheels, chutes, hoppers)
            };
            let mut seen = HashSet::new();
            let begins = (0..level.begins()).map(|start| level.begin(start).clone());
            let mut todo: Vec<Machine> = begins.collect();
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

    /// Every order can be done against the manual: that is the game.
    #[test]
    fn every_order_can_be_done() {
        for l in levels() {
            for (i, order) in l.orders.iter().enumerate() {
                let tape =
                    level::shortest(&l, i).unwrap_or_else(|| panic!("{}: {}", l.title, order.text));
                let mut s = Session::new(l.clone());
                for input in tape {
                    s.press(input);
                }
                assert_eq!(
                    s.verdict(i),
                    Verdict::Falsified,
                    "{}: {}",
                    l.title,
                    order.text
                );
            }
        }
    }
}
