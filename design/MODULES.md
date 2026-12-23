# Writing a module

A module is a source of sound, an effect or a modulator. You can write one in Rust and put it
in a file of its own. The program loads the file when it starts, and the module is then like
any other: it has a box, a panel with its settings, a help page, presets and patterns.

`crates/dropin-tremolo` is a whole module in one page of code. Copy it and change it.

## The steps

1. Copy `crates/dropin-tremolo` to a folder of its own in `crates`, and change the `name` in
   its `Cargo.toml`.
2. Change the id in `Descriptor::new`. A project remembers the module by its id, so do not
   change it later. Start it with a name of your own, as in `example.tremolo`.
3. List the inputs, the outputs and the settings, and write `process`.
4. Build it:

   ```sh
   cargo build --release -p noot-tremolo
   ```

5. Copy the file into the modules folder. This is `modules` in the folder for settings:

   ```sh
   mkdir -p ~/.config/noot/modules
   cp target/release/libnoot_tremolo.so ~/.config/noot/modules/
   ```

6. Start the program, or press "Read it again" under MODULES FOLDER on the settings page.

`noottracker --list-modules` lists the files in the folder. For each it says which modules are
in it, or why it is not used. To try a file without the folder, use
`noottracker --module FILE`.

## The rules

- `process` runs on the audio thread. It must not ask for memory, wait for a lock, read a file
  or print. Take all the memory you need in `new` or `activate`.
- The sound of a port is one side after the other: all of the left side, then all of the right.
- `process` is called with up to 64 frames at a time, and the number can change from one call
  to the next.
- `p.params` has the settings in the order of the descriptor. They can change with each call.
  Let a setting that would click glide to its new value.
- The least value of a setting is not above its greatest, and both are numbers. An exponential
  setting starts above 0. A file with a setting that breaks one of these is not used, and the
  program says why.
- A switch is given whole numbers only: a pattern or a modulator that puts it between two
  positions gives it the nearest one.
- A source plays the notes in `p.events`. `crates/noot-modules/src/sine/v1/mod.rs` is a short example.
- Add new settings at the end of the list. A project keeps the settings by their place.
- A module can list effects of its own for the effect column of a pattern, in its `LISTING`
  (`Listing::new(group).effects(&[...])`). The letters `Q`, `C`, `S` and `X` belong to the
  program: it does delay, cut, retrigger and set panning itself, for every module. Slide (`G`),
  offset (`O`) and reverse (`R`) have the same letter and name in every module that has them:
  list them with `effect::shared(effect::SLIDE, "what it does in your module")`. Offset and
  reverse are for modules that play samples. A file that lists a letter of the program, or a
  shared effect that does not fit it, is not used, and the program says why.

## When something goes wrong

- A module that panics is turned off. Its box says "Stopped: it failed", and the music goes on.
- A file that crashes or hangs when it is loaded is not used. Each file is first loaded by
  another run of the program, so it cannot bring down yours.
- A module that writes to memory that is not its own can bring the program down at any time.
  Nothing can prevent this, so use only files from people you trust.
- A file made for a later version of the module interface is not used, and neither is one with
  another major version. Files made for an earlier minor version go on working.
- While the program runs, do not copy a new build over a file that it has loaded: this can
  crash the program. Delete the old file first, and then copy the new one. The new one is used
  from the next start of the program.

The whole interface is in `crates/noot-module-api/src/lib.rs`.
