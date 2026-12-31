# weird-machines

Instructions for any coding agent working in this repo. Keep this file short and
current: update it in the same change that makes it wrong.

## Shape of the project

- A Rust **kernel core** holds all the logic. It knows nothing about the browser:
  no `wasm-bindgen`, `web-sys` or `js-sys` in its dependency tree, and it builds
  and tests natively with plain `cargo test`.
- A Rust **web crate** compiles to WebAssembly and presents the kernel through
  WebGL (video) and WebAudio (sound). Browser bindings live here and only here.
- **TypeScript is minimal**: enough to load the wasm module, hand it a canvas and
  an audio context, and nothing else. If logic is growing in TypeScript, it
  belongs in Rust.

Dependencies point one way: web crate → kernel. Never the reverse.

## Workflow

- `main` is the integration branch. Do not commit to it directly.
- Work on a feature branch (`feature/<short-name>`) and merge to `main`.
- Commit or push only when the human asks.
- Keep changes scoped to the task; no drive-by refactors.

## Dependencies

- Use the conventional Rust-to-wasm stack (`wasm-bindgen`, `web-sys`, `js-sys`).
  Enable only the `web-sys` features actually used.
- Ask before adding anything beyond that, in Rust or in npm.

## Toolchain

- Use a rustup-managed stable toolchain with the `wasm32-unknown-unknown` target.
  A distro-packaged `cargo` usually has no wasm target; if a wasm build fails with
  a missing `core`/`std`, check which `cargo` is first on `PATH`.
- JS glue is generated with `wasm-bindgen-cli` directly (no `wasm-pack`). The CLI
  version must equal the `wasm-bindgen` crate version exactly; currently **0.2.132**.
  Pin the crate with `=` and bump both together.

## Before calling work done

- `cargo fmt --all` and `cargo clippy --workspace --all-targets` are clean.
- `cargo test --workspace` passes.
- The web crate still builds for `wasm32-unknown-unknown`.
- Report what was and was not verified; do not claim a browser check you did not run.
