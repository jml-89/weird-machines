# weird-machines

A game about machines that do more than their makers intended.

Nothing in them is broken. Each comes with a sheet that says what every part
is for, and every part does exactly that. The sheet also carries a guarantee,
which is what the maker concluded from the parts, and the guarantee is wrong:
two honest parts meet in a way neither was made for. The game is to show it,
and then to find the computer that is in the machine by accident.

There are three so far.

**Gumball Vendor No. 2** is where to begin. A coin waits in an escrow, the
knob drops it in the till and the globe gives a gumball, and a wheel for the
owner counts what lands in the till. When the globe is empty the till passes
the coin back up, as the sheet says it will. Nothing can feel a coin leave the
till, so the wheel has counted it all the same, and counts it again at every
turn of the knob. Sold out, the vendor is a register: it holds a number you
chose.

**Gumball Vendor No. 3** is that vendor with a safeguard: the till hands
nothing back while the wheel reads 0, since a till that has taken nothing has
nothing to hand back. The turn that brings the wheel round to 0 therefore
keeps the coin. The machine now does one of two things, and what it holds says
which: a branch. One tape can then leave the wheel where you want it whatever
it read when you began.

**ACC-13** is two chips and a bus. The keyer puts what you key on the bus and
the core reads it. Orders to the core go down the same bus as data, marked by
an escape, and the keyer doubles every escape you key so that you cannot give
one. But the bus holds six words, and a pair that meets a full bus is cut in
half. From then on the two chips disagree about where a pair begins, and what
you key as data the core reads as orders.

The vendors and ACC-13 are different kinds of machine, and for now each has
an engine of its own: `wm-kernel` is wheels, hoppers, chutes and linkages,
`wm-computer` is chips, registers, queues and signal lines. Neither engine has
yet been asked to carry many. Earlier vendors that worked only because a part
did not do what its sheet said were built and taken out again.

What each engine has in common with the other is small: state is a few wrapping
counters, a rule can test one position of one counter and nothing else, and a
queue keeps its order and gives up only its front.

## Layout

- `kernel/` (`wm-kernel`): the clockwork engine and the vendors, in plain Rust
  with no browser dependencies.
- `computer/` (`wm-computer`): the chip engine and ACC-13, likewise.
- `web/` (`wm-web`): compiles to WebAssembly and plays either engine's events
  back through WebGL and WebAudio. It opens on a menu of the two.

It is a desktop game: it wants a keyboard and a wide window.

## Building

You need a rustup-managed stable toolchain with the `wasm32-unknown-unknown`
target, and [Trunk](https://trunkrs.dev):

```sh
rustup target add wasm32-unknown-unknown
cargo install --locked trunk
```

Then, from the repository root:

```sh
cargo test --workspace   # run every crate's tests natively
trunk serve              # dev server with rebuild on change
trunk build --release    # release build in dist/
```

Notes for coding agents are in [AGENTS.md](AGENTS.md).
