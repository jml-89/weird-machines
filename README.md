# weird-machines

A game about machines that do more than their makers intended.

Nothing in them is broken. Each comes with a sheet that says what every part
is for, and every part does exactly that. The sheet also carries a guarantee,
which is what the maker concluded from the parts, and the guarantee is wrong:
two honest parts meet in a way neither was made for. The game is to show it,
and then to find the computer that is in the machine by accident.

There are two so far.

**Gumball Vendor No. 2** is where to begin. A coin waits in an escrow, the
knob drops it in the till and the globe gives a gumball, and a two-wheel
counter for the owner counts what lands in the till. You come to it with one
gumball left of ninety and the counter at 89. When the globe is empty the till
passes the coin back up, as the sheet says it will. Nothing can feel a coin
leave the till, so the counter has counted it all the same, and counts it
again at every turn of the knob. Sold out, the vendor is a very complicated
clicker, and a register: it holds a number you chose.

**Gumball Vendor No. 3** is that vendor with a safeguard: the till hands
nothing back while the wheel reads 0, since a till that has taken nothing has
nothing to hand back. The turn that brings the wheel round to 0 therefore
keeps the coin. The machine now does one of two things, and what it holds says
which: a branch. One tape can then leave the wheel where you want it whatever
it read when you began.

The engine, `wm-engine`, is wheels, hoppers, chutes and linkages. It has not
yet been asked to carry many machines. Earlier ones that worked only because
a part did not do what its sheet said, or that asked for a payout and not a
computation, were built and taken out again.

## Layout

- `kernel/engine/` (`wm-engine`): the clockwork engine.
- `kernel/` (`wm-kernel`): the vendors built on it, and what is asked of each.
  Both are pure: `no_std` Rust with no `unsafe` and no dependencies, so they
  do no IO, and CI checks it.
- `web/` (`wm-web`): compiles to WebAssembly and plays the engine's events
  back through WebGL and WebAudio. It opens on a menu of the machines.

It is a desktop game: it wants a keyboard and a wide window.

Text is set in [Noto Sans](https://fonts.google.com/noto), baked into the
build by `web/tools/bake_font.py` and used under the SIL Open Font License
(`web/src/font/OFL.txt`).

## Building

You need a rustup-managed stable toolchain with the `wasm32-unknown-unknown`
target, and [Trunk](https://trunkrs.dev). `wasm32v1-none` is for `cargo pure`:

```sh
rustup target add wasm32-unknown-unknown wasm32v1-none
cargo install --locked trunk
```

Then, from the repository root:

```sh
cargo test --workspace   # run every crate's tests natively
cargo pure               # build the kernel where there is no std to reach
trunk serve              # dev server with rebuild on change
trunk build --release    # release build in dist/
```

Notes for coding agents are in [AGENTS.md](AGENTS.md).
