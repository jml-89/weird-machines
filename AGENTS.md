# weird-machines

Instructions for any coding agent working in this repo. Keep this file short and
current: update it in the same change that makes it wrong.

## Shape of the project

- A Rust **kernel core** holds all the logic, in crates that are **pure**: they
  do no IO. Each is `no_std` (with `alloc`), has no `unsafe`, and depends on
  nothing but another kernel crate, so there is no file, clock, socket or
  browser for it to reach. It builds and tests natively with plain
  `cargo test`; only tests are built with `std`.
- A Rust **web crate** compiles to WebAssembly and presents the kernel through
  WebGL (video) and WebAudio (sound). Browser bindings live here and only here.
- **TypeScript is minimal**: enough to load the wasm module, hand it a canvas and
  an audio context, and nothing else. If logic is growing in TypeScript, it
  belongs in Rust.

Dependencies point one way: web crate → kernel. Never the reverse.

Layout: `kernel/engine/` is the engine (`wm-engine`), which knows of no level;
`kernel/` is the rest of the kernel (`wm-kernel`): levels, sessions and the
machines built, with the engine re-exported as `wm_kernel::machine`. `web/` is
the web crate (`wm-web`) with its `index.html`; it depends on `wm-kernel` alone. `Trunk.toml` at the root points Trunk at it,
so run `trunk`
from the root. There is no TypeScript yet: Trunk loads the module and the wasm
entry point finds the canvas and opens the audio context itself.

In the kernel, a machine is wheels, hoppers, chutes and a table of linkages
(`wm-engine`); pressing an input returns the list of events that followed, which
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
3. a **loop**: one press runs many steps (No. 4);
4. a **stored program**: what it holds is run as instructions;
5. a **program as data**: the running program writes the store it runs from.

Four and on are not built. Build the next rung as the last machine with one
honest part more; do not add mechanism that no rung needs, and take out what
no level uses. A level that works only because a part falls short of its own
line in the manual is a broken machine, not a weird one, and has no place in
the game. Nor does a level ask the player to get money or goods out of a
machine, or to beat a price. What is asked is computation. Vendors No. 1 and
No. 13 and the ACC-13 (a second engine, of chips and a bus) were built before
this was settled and were taken out.

A level (`level.rs`) is a machine, its manual, and its orders, each with a
`Goal` the kernel can judge. The manual is
a table of parts: a name and a short, firm statement of what the part is for.
Write it, and everything else the player reads, as plain active sentences in
sentence case; a part's name is in capitals, as it is on the machine.
It states what the machine is meant to uphold, never how it goes about it;
the mechanism is for the player to find out from the cutaway. Do not put a
wheel's workings in it. The first orders are its guarantee, which is false:
things it says cannot be done: an `Audit` (a wheel reads what a hopper has
gained) and an `Earned` (a till keeps no more than the price of what was
sold). The rest are things to make it do, which the manual says nothing about.
They reckon no money and are asked of the machine's bookkeeping: a wheel, or
several read together as the figures of one number, the highest place first.
A `Read` is a reading to leave it at, a `Round` is to send its highest wheel
on from its last figure, a `Run` is to have one input send a wheel on by so
many figures, and an `Always` is a `Read` by one tape from every
one of the level's `starts`. A session works the tape on the machine from every
start at once; the player looks at one of them, and every order but an
`Always` is judged on the first, the machine as built. Nothing reckons money:
nobody is asked what they paid or what they got back.

Each level has a module of its own and a place in `wm_kernel::levels()`.
There are three. Gumball Vendor No. 2 (`gumball2.rs`) is the register: a coin
waits in an escrow with room for one (a second comes straight back), the knob
drops it in the till, a counter for the owner counts what lands there, and an
empty globe has the till pass the coin back up. The counter is two wheels of
ten with a carry, and the player comes to the machine late: 89 of its ninety
gumballs sold, 89 in the till, 89 on the counter. Sold out, the knob is one
more on the counter with the same coin: the machine is a clicker. No. 3
(`gumball3.rs`) is that machine, built by the same function, with one small
wheel for a counter, one gumball, and a safeguard: the till passes nothing up
while the wheel reads 0. The
turn that brings the wheel round keeps the coin, and that is the branch. No. 4
(`gumball4.rs`) is No. 3 with an escrow that has room for two and one linkage
more: a coin landing in the till calls the next one down, so one turn spends
both. Sold out, a coin the till puts back is a coin that waits. One coin is
back too late to be called and the knob is a step, as on No. 3; two go round
after each other, counted at every landing, until the wheel comes round and
the safeguard has the till keep one. It rests at 1 with one coin waiting:
that is the loop, and the branch is what ends it. Mended, its two coins go
round for ever, so `level::shortest` counts a tape that jams as doing
nothing. Give a new
level a test that pins a shortest program for every order with
`level::shortest`, one that shows its guarantee holds when it is used as
intended, and one that mends it and shows no order can then be done. On
the ladder the mend is the bookkeeping made whole, and there is a test that
the part the rung turns on is what does it. A session keeps the shortest tape
that has done each order; those outlast a reset.

Few machines have been built. Expect a new one to need new parts, in the
engine and in its view, and say so in the change that adds them rather than
describing either as general.

The view (`web/src/view.rs`) draws a machine cut away, from its table. It
knows no level by name, but it has room for only one shape of machine: one
slot, one chute with a shaft under it to the tray, one hopper fed by it in a
box beside the shaft with a lift back up (and a rod from the box to the
chute's foot where a token landing there lets the next one go), one dial or one counter of two
drums (wheels that carry are a counter), a knob, a lever, and one feeler in
the globe's pipe for what answers its giving nothing. Its tests fail a
machine that needs more. Every linkage that moves something is a rod from
what works it to what it moves, or a run of rods through all it moves in
order, and lights when the kernel says it worked. No rod crosses another:
keep that test passing when a part is moved. A coin the chute has no room
for is shown coming back out of the slot. An input that puts a token in a chute is drawn as a
slot; otherwise only its name (`COIN`, `KNOB`, anything else is a lever) picks
how its control is drawn, and its name's first letter is its key. It draws the
machine it is handed, which for a level with several starts is the one the
session says is being looked at.

The engine (`wm-engine`) can do more than any level asks of it or the view
can show: a linkage worked by what leaves a chute or lands in the tray, or by
a chute running dry, and tokens of more than one kind. Of a wheel coming
round the view can show only a carry to the next drum. Expect the next rung to need new parts in the view, and say so in the
change that adds them.

Text is Noto Sans (`web/src/font/`): regular for what is read, bold for
names, figures and buttons, none of it under 13 units of the 720 the stage is
high. The glyphs are a distance field in `atlas.bin` and their measures are in
`metrics.rs`, so a test measures text as the browser draws it. Both files are
made by `web/tools/bake_font.py` (Python with Pillow, and the fonts) and
checked in: the build needs neither. Do not edit them by hand. The faces are
under the SIL Open Font License, which is beside them.

The web crate opens on a menu (`menu.rs`) with a card for every level, under
the game's name on the drums of a counter, a letter to a drum, one of which
now and then slips a letter and goes round to come back;
`scenario.rs` is a sitting at one, the session and its view. M or Escape leads
back, so no control may take the key M or sit under `menu::BACK`. The view
puts a sheet beside the machine (`paper.rs`). Its front says what the machine
is for: a table of parts, and the guarantee, numbered. Turned
over (T, or its button; `paper::TURN_KEY` is no control's key either) it has a
row to tick for each promise and each thing to do, those of a kind together
under a brief. A row that is to be done from every start has a box for each
under it: filled when the tape so far does it from there, and picked (or F,
`view::WATCH_KEY`, which no control may take) to watch the tape played again
from that start. A reset leaves the sheet the way up it was and the start
where it was.

## Purity

Three things hold the kernel's crates to doing no IO, and CI runs all three:

- `cargo pure` (an alias in `.cargo/config.toml`) builds them for
  `wasm32v1-none`, a target with no `std`. Anything that reaches for the
  operating system, in them or under them, does not build.
- `unsafe_code = "forbid"` in `[workspace.lints]`, which each kernel crate
  inherits, so none can declare a foreign function to do it instead.
- `cargo tree` shows they depend on nothing outside the kernel (the step is in
  `ci.yml`). Ask before giving one a dependency.

A new kernel crate goes under `kernel/`, starts with
`#![cfg_attr(not(test), no_std)]`, inherits the workspace lints, and is added
to the alias and to the `cargo tree` step. Do not loosen any of these to get
something in: what needs IO belongs in the web crate.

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
  --check`, clippy with warnings as errors, the tests, the kernel's purity, and
  a release `trunk build`.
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

- Use a rustup-managed stable toolchain with the `wasm32-unknown-unknown` target,
  and `wasm32v1-none` for `cargo pure`.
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
- `cargo pure` succeeds.
- `trunk build` succeeds.
- Report what was and was not verified; do not claim a browser check you did not run.
