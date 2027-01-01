---
name: write-noot-module
description: Write or change a module of NootTracker (noot) - a synth, a drum, an instrument, an effect, a modulator, a note effect or a visualizer - inside the program or as a drop-in module file. Use when asked to add, write, create, port, change, rename or review a module, its settings, its panel, its presets, its help text or its tests. It gives the steps, the naming and layout rules, the module interface and the sound library, so that the source code of the program need not be read.
---

# Write a NootTracker module

The whole guide is one file at the root of the repository: `docs/WRITING_A_MODULE.md`. It has the steps, the rules that every module keeps, the interface (`noot-module-api`), the sound library (`noot-dsp`), two whole example modules with their tests, and a checklist. Tests hold it to the code.

## What to do

1. Read `docs/WRITING_A_MODULE.md` from start to end before you write code. Do not learn the interface from the source of other modules: the guide has it, and the other modules have exceptions that the guide names (its part 4.10).
2. If the request does not say where the module lives, ask, or take this rule: a module that is to come with the program goes into `crates/noot-modules` (part 2 of the guide). A module of the user's own is a crate of its own that builds a module file (part 3).
3. Write the list of settings first: for each its name, unit, range and start value, from the tables in parts 4.1 and 4.2. Then decide the control of each (part 4.3) and the groups of the panel (part 4.5).
4. Start from the example that is nearest: the effect in part 7 (`crates/dropin-tremolo`) or the source in part 8 (`crates/dropin-beep`).
5. Follow the numbered steps of part 2 or part 3 in order. Do not skip the steps after the code: the tests, the reference, the picture of the panel, the manual.
6. Go through the checklist in part 10 before you say that the module is done. Say which steps you did not do, and why.

## The rules that are broken most often

- A share has no unit and the range 0 to 1. The screen writes it in percent. Never use the range 0 to 100.
- "volume" is in dB and is the loudness of what comes out. "level" is a share and is one part inside. "mix" at 0 gives the sound back as it came in.
- A time is in ms and is how long the change takes: use `noot_dsp::approach(ms, rate)`.
- A frequency that is heard as a pitch is `.exponential()`.
- Names are in small letters, one to three words, with no unit in them.
- A new setting goes at the end of the list. A project keeps settings by their place.
- What a player holds for a moment is a button (`Part::hold`). What is left on is a switch. Two knobs that make one gesture can have a pad (`Part::pad`).
- A source does all of these: note on, note off, cut (4 ms), pan, note volume, all notes off. One note peaks between 0.2 and 0.5.
- `process` runs on the audio thread: no memory, no locks, no files, no prints, no panic, and never a number that is not a number.
- The notes of one track of a pattern all have the same number. A new note comes after a note off for that number, at the same frame (part 5.4).
- Use `noot-dsp` before you write a sum by hand: `db_to_gain`, `approach`, `semitones`, `Osc`, `Envelope`, `Filter`, `Place`, `DelayLine`, `Oversampler`.
- Help text and comments are in plain English: short sentences, simple tenses, one name for one thing. No em dashes and no smart quotes.

## The checks

For a module inside the program:

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --test modules
cargo test --workspace --test guide
WRITE_REFERENCE=1 cargo test -p noot-app --test reference
cargo test --workspace
```

For a module in a file of its own (`my-wobble` is the name of its crate):

```sh
cargo fmt -p my-wobble
cargo clippy -p my-wobble --all-targets -- -D warnings
cargo test -p my-wobble
cargo build --release -p my-wobble
target/release/noottracker --module target/release/libmy_wobble.so
```

The tests of the rules do not run on a module file. Keep the rules of part 4 by reading them.

## Other rules of the project

`CLAUDE.md` at the root has the rules for all work in this repository, and the rules for versions of a module. Until version 1.0.0 is tagged, a module changes in place and no new version is made.
