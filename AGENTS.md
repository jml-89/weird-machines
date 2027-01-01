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

- A second browser-free crate, `wm-computer`, holds a second, separate engine:
  chips that own registers and stores and a few rules each, and reach each
  other only over queues and signal lines (`device.rs`). It has its own
  programs (`wm_computer::programs()`; one so far, ACC-13 in `acc13.rs`) and
  the same kinds of test of them as the kernel has of levels. It shares no code
  with the kernel and is not a retelling of it: do not mirror a change from one
  into the other.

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
Nothing can feel what a hopper holds, or a token leaving it: only that it was
asked for one and had none (`Trigger::Empty`).

The game has one objective: **find the computer in a machine that was not
built to be one**. No part of the machine is broken. Each does what the manual
says of it, and only what the manual promises of the whole is false, because
two honest parts meet in a way neither was made for. The ladder is how much of
a computer is in the machine and how much is still in the player's hand:

1. a **register**: it holds a number the player chose (No. 2);
2. a **branch**: it does one of two things, and what it holds says which (No. 3);
3. a **loop**: one press runs many steps;
4. a **stored program**: what it holds is run as instructions;
5. a **program as data**: the running program writes the store it runs from.

Three and on are not built. Build the next rung as the last machine with one
honest part more; do not add mechanism that no rung needs. A level that works
only because a part falls short of its own line in the manual is a broken
machine, not a weird one, and has no place in the game: Vendors No. 1 and
No. 13 were such and were taken out. Nor does a level ask the player to get
money or goods out of a machine. What is asked is computation.

A level (`level.rs`) is a machine, its manual, the kind of token that is its
money, and its orders, each with a `Goal` the kernel can judge. The manual is
a table of parts: a name and a short, firm statement of what the part is for.
It states what the machine is meant to uphold, never how it goes about it;
the mechanism is for the player to find out from the cutaway. Do not put a
wheel's workings in it. The first orders are its guarantee, which is false:
things it says cannot be done: an `Audit` (a wheel reads what a hopper has
gained) and an `Earned` (a till keeps no more than the price of what was
sold). The rest are things to make it do, which the manual says nothing about.
They reckon no money and are asked of a wheel that is the machine's
bookkeeping: a `Read` is a reading to leave it at, a `Round` is to send it on
from its last figure, and an `Always` is a `Read` by one tape from every one
of the level's `starts`. A session works the tape on the machine from every
start at once; the player looks at one of them, and every order but an
`Always` is judged on the first, the machine as built. It also keeps what the
player is out of pocket, money put in at a slot less money that has come back
out of a chute, which the view shows and no goal reckons.

Each level has a module of its own and a place in `wm_kernel::levels()`.
There are two. Gumball Vendor No. 2 (`gumball2.rs`) is the register: a coin
waits in an escrow, the knob drops it in the till, a wheel for the owner counts
what lands there, and an empty globe has the till pass the coin back up. Sold
out, the knob is one more on the wheel with the same coin. No. 3
(`gumball3.rs`) is that machine, built by the same function, with a smaller
wheel and a safeguard: the till passes nothing up while the wheel reads 0. The
turn that brings the wheel round keeps the coin, and that is the branch. Give a new
level a test that pins a shortest program for every order with
`level::shortest`, one that shows its guarantee holds when it is used as
intended, and one that mends it and shows no order can then be done. On
the ladder the mend is the bookkeeping made whole, and there is a test that
the part the rung turns on is what does it. A session keeps the shortest tape
that has done each order; those outlast a reset.

A program (`computer/src/program.rs`) is the same for a device: its spec sheet,
the price the spec names, and challenges, the first of them its guarantee. ACC-13
is a keyer and a core on a six-word bus; its flaw is that orders travel in-band
as pairs of words and a full bus cuts a pair in half. Its tests pin a shortest
tape for every challenge, show the guarantee holds while no word is lost to a
full bus, and show a mended unit that nothing breaks.

Few machines have been built on either engine. Expect a new one to need new
parts, in the engine and in its view, and say so in the change that adds them
rather than describing either as general. Work goes into the kernel's levels
first: `wm-computer` is parked until the ladder has been climbed there.

The view (`web/src/view.rs`) draws a machine cut away, from its table. It
knows no level by name, but it has room for only one shape of machine, given
at the end of this paragraph. The wheel whose coming round lets a chute's token fall
is drawn as a feeder at the tube's foot, the wheel whose pawls choose where it
falls as a flap under that, and any other as a dial on a rack. What answers the globe giving
nothing is a feeler in its pipe. Every linkage
that moves something is a rod from what works it to what it moves, and lights
when the kernel says it worked. An input that puts a token in a chute is drawn
as a slot; otherwise only its name (`COIN`, `KNOB`, anything else is a lever)
picks how its control is drawn, and its name's first letter is its key. The view has room for two slots, one chute with
one hopper fed by it, three dials and that one feeler; its tests fail a machine
that needs more.
It draws the machine it is handed, which for a level with several starts is
the one the session says is being looked at. No level yet has a second slot, a
feeder, a flap or more than one dial: the view's tests of those are run on
`web/src/fixture.rs`, a machine that is in no level and is compiled only for
tests. Take a part from there when a rung needs it; do not make a level of it.

The web crate opens on a menu (`menu.rs`) with a card for every level and every
program; `scenario.rs` is the one place that knows there are two kinds. M or
Escape leads back from either, so no control may take the key M or sit under
`menu::BACK`. A program is shown by `console.rs` as a front panel: a box for
each chip with lamps for its registers, its rules written out and a counter for
each of its stores; between the first chip and the second the bus's cells and a
lamp for each signal line; and under them what the last press put out. A rule
lights when it fires and shows red when a guard stops it. The panel has room
for two chips and one queue; its tests fail a device that needs more. Both
views put the same sheet beside the machine (`paper.rs`). Its front says what
the machine is for: text, a table of parts, and the guarantee, numbered. Turned
over (T, or its button; `paper::TURN_KEY` is no control's key either) it has a
row to tick for each promise and each thing to do, those of a kind together
under a brief. A row that is to be done from every start has a box for each
under it: filled when the tape so far does it from there, and picked (or F,
`view::WATCH_KEY`, which no control may take) to watch the tape played again
from that start. A reset leaves the sheet the way up it was and the start
where it was.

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
