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

- A second browser-free crate, `wm-computer`, is the same engine told as a
  computer: registers, stores, queues and rules for wheels, hoppers, chutes and
  linkages. It has its own programs (`wm_computer::programs()`; one so far,
  ACC-13 in `acc13.rs`) and the same tests of them as the kernel has of levels.

Dependencies point one way: web crate → kernel and computer. Never the reverse.

Layout: `kernel/` is the kernel (`wm-kernel`), `computer/` is `wm-computer`,
`web/` is the web crate (`wm-web`) with its `index.html`. `Trunk.toml` at the root points Trunk at it, so run `trunk`
from the root. There is no TypeScript yet: Trunk loads the module and the wasm
entry point finds the canvas and opens the audio context itself.

In the kernel, a machine is wheels, hoppers, chutes and a table of linkages
(`machine.rs`); pressing an input returns the list of events that followed, which
says of every linkage whether it worked or which pawl stopped it. The web crate
only plays those events back. It never decides what happens. A hopper holds
identical tokens, and can pass one back up into a chute as whatever kind the
linkage says; a chute keeps what each of its tokens is and the order they came
in, and lets the first one go before any linkage can feel what it was.

A level (`level.rs`) is a machine, its manual, the kind of token that is its
money, and its orders: things the manual says cannot be done, each with a `Goal`
the kernel can judge. Every goal reckons by what the player is out of pocket:
money put in at a slot less money a chute has let back out. Each level has a
module of its own and a place in `wm_kernel::levels()`; there is one so far,
Gumball Vendor No. 13 (`gumball13.rs`). Give a new level a test that pins a
shortest program for every order with `level::shortest`, and one that shows its
guarantee holds when it is used as intended. A session keeps the shortest tape
that has done each order; those outlast a reset.

The view (`web/src/view.rs`) draws any machine cut away, from its table, and
knows no level by name. The wheel whose coming round lets a chute's token fall
is drawn as a feeder at the tube's foot, the wheel whose pawls choose where it
falls as a flap under that, and any other as a dial on a rack. Every linkage
that moves something is a rod from what works it to what it moves, and lights
when the kernel says it worked. An input that puts a token in a chute is drawn
as a slot; otherwise only its name (`COIN`, `KNOB`, anything else is a lever)
picks how its control is drawn, and its name's first letter is its key. The view has room for two slots, one chute with
one hopper fed by it, and three dials; its tests fail a machine that needs more.

The web crate opens on a menu (`menu.rs`) with a card for every level and every
program; `scenario.rs` is the one place that knows there are two kinds. M or
Escape leads back from either, so no control may take the key M or sit under
`menu::BACK`. A program is shown by `console.rs` as a front panel: lamps for
each register, the queue's cells, a counter for each store, what the last press
let out, and the rule table written out, a rule lighting when it fires and
showing red when a guard stops it. The panel has room for one queue and two
stores; its tests fail a device that needs more. Both views put the same sheet
beside the machine (`paper.rs`): text, promises, and a row for each thing to do.

## Workflow

- `main` is the integration branch. Do not commit to it directly.
- Work on a feature branch (`feature/<short-name>`). Commit as you go, in
  coherent steps with clear messages; you need not wait to be asked.
- Conclude a piece of work by pushing the branch and opening a pull request to
  `main` with `gh pr create`. Do this when the work stands on its own, not
  mid-change; if the task is plainly exploratory or the human says to hold off,
  leave it unpushed and say so.
- After opening a pull request or pushing to one, watch its checks to the end
  (`gh pr checks --watch`). If one fails, read the log (`gh run view --log-failed`),
  fix it on the branch and push again. The work is not done while a check is red
  or still running. The same goes for a merge conflict with `main`.
- Do not poll the pull request for review comments. Feedback comes through chat.
- The human merges. The agent's token cannot, on purpose: do not get round it by
  pushing to `main`.
- Keep changes scoped to the task; no drive-by refactors.

## CI and deployment

- `.github/workflows/ci.yml` runs on every pull request and on `main`: `cargo fmt
  --check`, clippy with warnings as errors, the tests, and a release `trunk build`.
- On `main` the same run then publishes `dist/` to GitHub Pages
  (<https://jml-89.github.io/weird-machines/>). The site is served from a
  sub-path, so the build uses `--public-url ./`; keep asset paths relative.
- CI installs the Trunk version pinned in the workflow. Bump it there when the
  local one moves.
- Use only GitHub's own `actions/*` actions; ask before adding a third-party one.

## Dependencies

- Use the conventional Rust-to-wasm stack (`wasm-bindgen`, `web-sys`, `js-sys`).
  Enable only the `web-sys` features actually used.
- Ask before adding anything beyond that, in Rust or in npm.

## Toolchain

- Use a rustup-managed stable toolchain with the `wasm32-unknown-unknown` target.
  A distro-packaged `cargo` usually has no wasm target; if a wasm build fails with
  a missing `core`/`std`, check which `cargo` is first on `PATH`.
- The web build goes through [Trunk](https://trunkrs.dev) (`cargo install --locked trunk`):
  `trunk serve` for the dev loop, `trunk build --release` for output in `dist/`.
  Do not hand-roll `wasm-bindgen` invocations or add `wasm-pack`.
- Trunk fetches a `wasm-bindgen` CLI matching the crate version, and `wasm-opt`,
  on its own. Do not pin or install either by hand for the build.
- Trunk has no TypeScript pipeline. If the TypeScript shell needs compiling, wire
  it as a Trunk pre-build hook rather than a separate build step.

## Before calling work done

- `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`
  are clean.
- `cargo test --workspace` passes.
- `trunk build` succeeds.
- Report what was and was not verified; do not claim a browser check you did not run.
