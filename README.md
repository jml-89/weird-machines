# weird-machines

A game about machines that do more than their makers intended.

There are two so far. Each comes with a sheet that says truly what every part
of it does, and a guarantee, which is what its maker concluded from that. The
guarantee is wrong. The game is to show it: each line of it is a thing to do
that it says cannot be done, and under those are outputs to get out of a single
working of the machine, which take knowing why.

**Gumball Vendor No. 13** is clockwork: a vendor that gives your money back.
Coins and slugs wait in an escrow until the knob is turned, and a flap under it
is meant to throw the slugs out. The flap learns what a token is after the token
has fallen, so it throws out whatever came next. A coin thrown out has already
been counted, and a token turned away voids the count: the till passes a coin
back up into the escrow to be let out. That coin is counted on its way out in
its turn. So what waits in the escrow is a program, run a token at a time, and
one of its instructions writes to the end of it while it runs: a loop, with the
till for its counter. And the till cannot tell the slugs it was fed from coins.

**ACC-13** is two chips and a bus. The keyer puts what you key on the bus and
the core reads it. Orders to the core go down the same bus as data, marked by
an escape, and the keyer doubles every escape you key so that you cannot give
one. But the bus holds six words, and a pair that meets a full bus is cut in
half. From then on the two chips disagree about where a pair begins, and what
you key as data the core reads as orders.

The two are different machines with different flaws, and for now each has an
engine of its own: `wm-kernel` is wheels, hoppers, chutes and linkages,
`wm-computer` is chips, registers, queues and signal lines. Neither engine has
yet been asked to carry a second machine. Two earlier vendors were built and
taken out again.

What each engine has in common with the other is small: state is a few wrapping
counters, a rule can test one position of one counter and nothing else, and a
queue keeps its order and gives up only its front.

## Layout

- `kernel/` (`wm-kernel`): the clockwork engine and the vendor, in plain Rust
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
