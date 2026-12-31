# weird-machines

A game about mechanical machines that do more than their makers intended.

A machine is made of wheels, hoppers and linkages, and obeys three laws:

1. **Wheels wrap.** A wheel has a fixed number of positions; going past either
   end comes back round.
2. **Notches are local.** A pawl senses one position of one wheel. It cannot
   compare, and it cannot sense a range.
3. **Linkages are conditional nudges.** When something happens, and no pawl
   objects, wheels are nudged. Nudges cascade.

There are two machines so far, and each comes with an operator's manual and a
guarantee to prove wrong:

1. **Gumball Vendor No. 10.** One wheel, one pawl.
2. **Gumball Vendor No. 11.** No. 10 with both its faults mended, by a second
   pawl and a tens wheel to take the carry. The two mends do not agree.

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
