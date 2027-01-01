# weird-machines

A game about mechanical machines that do more than their makers intended.

A machine is made of wheels, hoppers, chutes and linkages, and obeys four laws:

1. **Wheels wrap.** A wheel has a fixed number of positions; going past either
   end comes back round.
2. **Notches are local.** A pawl senses one position of one wheel. It cannot
   compare, and it cannot sense a range.
3. **Linkages are conditional nudges.** When something happens, and no pawl
   objects, wheels are nudged. Nudges cascade.
4. **Chutes are blind.** A chute keeps its tokens in the order they came and
   lets the first one go without knowing what it is. A linkage can feel what it
   was only once it has left.

There are four machines so far. Each comes with an operator's manual, which is
true, and with orders: things the manual says cannot be done.

1. **Gumball Vendor No. 10.** One wheel, one pawl.
2. **Gumball Vendor No. 11.** No. 10 with both its faults mended, by a second
   pawl and a tens wheel to take the carry. The two mends do not agree.
3. **Gumball Vendor No. 12.** A vendor that serves itself: one pull sets a crank
   turning, and a cam steps it through its jobs. The cam shares a shaft with the
   credit wheels, so what one pull does is decided by where the wheels were
   left. The inputs that leave them there are a program, and its orders are
   outputs to write programs for.
4. **Gumball Vendor No. 13.** A vendor that gives your money back. Coins and
   slugs wait in an escrow until the knob is turned, and a flap under it is
   meant to throw the slugs out. The flap learns what a token is after the
   token has fallen, so it throws out whatever came next. What waits in the
   escrow is a program, run a token at a time, and the till cannot tell the
   slugs it was fed from coins.

## Layout

- `kernel/` (`wm-kernel`): every rule of the game, in plain Rust with no browser
  dependencies.
- `web/` (`wm-web`): compiles to WebAssembly and plays the kernel's events back
  through WebGL and WebAudio.

## Building

You need a rustup-managed stable toolchain with the `wasm32-unknown-unknown`
target, and [Trunk](https://trunkrs.dev):

```sh
rustup target add wasm32-unknown-unknown
cargo install --locked trunk
```

Then, from the repository root:

```sh
cargo test --workspace   # run the kernel's tests natively
trunk serve              # dev server with rebuild on change
trunk build --release    # release build in dist/
```

Notes for coding agents are in [AGENTS.md](AGENTS.md).
