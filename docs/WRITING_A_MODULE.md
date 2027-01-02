# How to write a module

A module is a box on the floor of NootTracker: a source of sound, an effect, a modulator, a note effect or a visualizer. This guide tells you how to write one, step by step. It also gives the rules that every module keeps, so that a person who knows one module knows them all.

The guide is for a person and for a language model (an LLM). You need no other file of the source to write a module: the interface, the sound library and two whole examples are here. Tests hold the guide to the code (`crates/noot-modules/tests/guide.rs`), and part 4 names the test that holds each rule.

A module is not a plugin. A plugin (VST3, VST2, CLAP, LV2, LADSPA) is made by other people, and the program hosts it. This guide is about modules only.

Read this guide before you add a module or change one. The rules for versions of a module are in `CLAUDE.md` and `design/MODULE_VERSIONS.md`. The reviews that the rules came from are in `design/MODULE_REVIEW.md`.

## Contents

1. [What you decide first](#1-what-you-decide-first)
2. [The steps for a module inside the program](#2-the-steps-for-a-module-inside-the-program)
3. [The steps for a module in a file of its own](#3-the-steps-for-a-module-in-a-file-of-its-own)
4. [The rules](#4-the-rules)
5. [The interface](#5-the-interface)
6. [The sound library](#6-the-sound-library)
7. [Example: an effect](#7-example-an-effect)
8. [Example: a source](#8-example-a-source)
9. [Tests](#9-tests)
10. [The checklist](#10-the-checklist)
11. [When something goes wrong](#11-when-something-goes-wrong)

## 1. What you decide first

### 1.1 Where the module lives

| Where | For what | The steps |
|---|---|---|
| Inside the program: `crates/noot-modules` | A module that comes with NootTracker | Part 2 |
| In a file of its own, which the program loads when it starts | A module of your own | Part 3 |

The code of the module is the same in both places. Only where the code goes and how it is tested are different.

### 1.2 What kind of module it is

| Kind | Inputs | Outputs | `group::` in its listing | What `process` does |
|---|---|---|---|---|
| Source | none | `Port::stereo("out")` | `SYNTH`, `DRUMS`, `SAMPLE_BASED`, `VOICE` or `SOURCE` | It plays the notes in `p.events` (4.7) |
| Effect | `Port::stereo("in")` | `Port::stereo("out")` | `DYNAMICS`, `EQ_AND_FILTER`, `DELAY_AND_REVERB`, `DRIVE`, `MODULATION`, `LIVE` or `UTILITY` | It changes the sound of its input |
| Modulator | none, or "in" where it follows a sound | one port "out" with one channel | `MODULATOR`, or `NOTE_MODULATOR` where notes play it | It writes one value for each frame. Control links send the values to settings of other modules |
| Note effect | none | none | `NOTES` | It reads notes from `p.events` and sends notes with `p.sent.send` |
| Visualizer | `Port::stereo("in")` | `Port::stereo("out")` | `VISUALIZER` | It copies its input to its output. The program draws the picture (4.6, rule 5) |

A modulator writes values from -1 to 1, or from 0 to 1 where it can only push a setting one way. Its output is `Port { name: Str::new("out"), channels: 1 }`.

The group is also the heading that the module stands under in the "+ Add module" list:

| `group::` | Heading |
|---|---|
| `SYNTH` | Synths: sources that work their sound out |
| `DRUMS` | Drums |
| `SAMPLE_BASED` | Sample-Based: sources that play samples that they load |
| `SOURCE` | Other Input |
| `VOICE` | Voice Manipulation |
| `DYNAMICS` | Dynamics |
| `EQ_AND_FILTER` | EQ and filter |
| `DELAY_AND_REVERB` | Delay and reverb |
| `DRIVE` | Drive |
| `MODULATION` | Modulation effects |
| `LIVE` | Live effects: effects to play with on stage |
| `NOTES` | Note effects |
| `UTILITY` | Utility |
| `MODULATOR`, `NOTE_MODULATOR` | Modulators |
| `OUTPUT` | Outputs |
| `VISUALIZER` | Visualizers |

Where two groups fit, take the group that a player looks in first for a module with that name. Then look at `docs/REFERENCE.md`, which lists the modules by group: put the module where the module most like it is.

### 1.3 Its id and its name

- The id is what a project remembers the module by. It never changes after a project can hold the module.
- A module inside the program has the id `noot.<folder>`: `noot.tape_stop`. The folder name is in small letters with `_` between words.
- A module in a file of its own has an id that starts with a name of your own: your name, or the name of your project. It must not start with `noot.`. `example.` is for the examples of this repository.
- An example that is copied has the id of the example. Change it.
- The name is what the screen shows. It starts with a capital letter: "Tape stop".

### 1.4 Its settings

Write the list of settings before you write code: for each setting its name, unit, range and start value. Take the name and the unit from the table in 4.1. Then decide which control each setting gets (4.3) and how the panel groups them (4.5).

Keep the list short. A setting that nobody turns is a setting too many.

## 2. The steps for a module inside the program

In these steps the module is called `wobble`, its type is `Wobble` and its name on the screen is "Wobble". Do the steps in order.

1. **Make the folder and the file.** Make `crates/noot-modules/src/wobble/v1/mod.rs`. Copy into it the example that is nearest to your module: the effect in part 7 or the source in part 8. Change the id to `noot.wobble` (1.3), the name and the type. Leave the last line (`noot_module_api::export!`) out: it is for a file of its own only. Steps 4 to 7 say what the file holds. Write the whole file before you build: the lines of step 3 do not build until the type is there.
2. **Name the version.** Make `crates/noot-modules/src/wobble/mod.rs` with this text:

   ```rust
   //! The versions of this module, each in a folder of its own (`design/MODULE_VERSIONS.md`).
   //! The newest is given under the names that the rest of the code uses.

   pub mod v1;
   pub use v1::*;
   ```

3. **List the module.** In `crates/noot-modules/src/lib.rs`, add three lines, each in its place in the alphabet or at the end of its list:
   - `pub mod wobble;` among the modules.
   - `pub use wobble::Wobble;` among the types.
   - `table::<Wobble>(),` in `MODULES`. `MODULES` is not sorted, and it does not say the group of a line. The "+ Add module" list shows the modules of one group in the order that they have in `MODULES`. `docs/REFERENCE.md` has the modules of each group in that order. Put the line after the line of the module that yours comes after in its group.
4. **Give the settings numbers with names.** At the top of the module, write one `pub const` for each setting, in the order of the list. Write one for each position of a switch that the code or a test names. Tests and presets use these names.
5. **Write the help.** `const HELP` says what the module is for, and has one line for each setting (4.9).
6. **Write `process`.** Use the sound library (part 6) before you write a sum by hand. Keep the rules of the audio thread (5.1).
7. **Group the panel.** Write `const PARTS` (4.5). A module needs it where it has more than twelve settings, an envelope, a button, a pad, sliders or a meter. Every other module needs none.
8. **Choose the knobs of the box.** Where the module has more than three knobs, add a line to `SMALL_VIEWS` in `crates/noot-app/src/lib.rs` with up to four names. The order of the lines does not matter: add it at the end. Then make the number in the type of `SMALL_VIEWS` one greater. With no line, the box shows the first three settings that are not switches.

   ```rust
   ("noot.wobble", &["rate", "depth", "mix", "volume"]),
   ```

   A name that the module does not have fails a test of `crates/noot-app/tests/modules.rs`. Step 11 runs it.
9. **Add presets** where the module is a source that makes its sound from many settings (4.9).
10. **Write the tests** in `crates/noot-modules/tests/modules.rs` (9.1): one for each setting that shows what the setting does to the sound, and one that plays each preset. Add them at the end of the file, under a comment line with the name of the module. The file holds the tests of every module, so put the name of the module into the name of every test and every helper that you add.
11. **Run the tests of the rules.** They find the module by itself, because they go through `MODULES`. The first line runs the tests of that name in `noot-modules` and in `noot-app`:

    ```sh
    cargo test --workspace --test modules
    cargo test --workspace --test guide
    ```

12. **Write the reference again.** `docs/REFERENCE.md` is written by the program:

    ```sh
    WRITE_REFERENCE=1 cargo test -p noot-app --test reference
    ```

13. **Look at the panel.** Draw it and look at the picture, in light and in dark. No text lies over other text or under a control.

    ```sh
    cargo run --release -p noot-ui --example toolkit-check -- shots /tmp/shots noot.wobble 1280 2200
    ```

14. **Tell the user about it.** Add the module to the tour of the modules in `docs/MANUAL.md`, in the section of its group, and to the list of modules in `README.md`.
15. **Run the whole check:** `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`.
16. Go through the checklist (part 10).

## 3. The steps for a module in a file of its own

In these steps the crate is called `my-wobble`.

1. **Copy an example.** Copy `crates/dropin-tremolo` (an effect, part 7) or `crates/dropin-beep` (a source, part 8) to a folder of its own in `crates`. Then change the names, or the copy does not build:
   - the `name` in its `Cargo.toml`: `my-wobble`. The file that is built has this name, with `_` for `-`: `libmy_wobble.so`.
   - the name of the test file, and its `use` line: `use my_wobble::*;`.
   - the type, in `src/lib.rs`, in the tests and in `export!`.

   A folder in `crates` is a part of the workspace by itself, and cargo adds the package to `Cargo.lock`. The crate needs these lines:

   ```toml
   [lib]
   crate-type = ["cdylib", "rlib"]

   [dependencies]
   noot-module-api.workspace = true
   noot-dsp.workspace = true
   ```

   `noot-dsp` is the sound library (part 6). Leave it out where the module does not use it.
2. **Change the id** in `Descriptor::new` to one of your own (1.3).
3. **List the inputs, the outputs and the settings, and write `process`**, as in steps 4 to 7 and 9 of part 2.
4. **Keep the last line**: `noot_module_api::export!(MyWobble);`. It makes the crate a module file. A file can hold several modules: `export!(MySynth, MyEffect);`.
5. **Write the tests** in `tests/` of the crate with `noot_module_api::host::play` (9.2).
6. **Check it and build it:**

   ```sh
   cargo fmt -p my-wobble
   cargo clippy -p my-wobble --all-targets -- -D warnings
   cargo test -p my-wobble
   cargo build --release -p my-wobble
   ```

7. **Try the file** without the folder. This starts the program with the modules of the file in the "+ Add module" list. If `target/release/noottracker` is not there, build the program first: `cargo build --release -p noottracker`.

   ```sh
   target/release/noottracker --module target/release/libmy_wobble.so
   ```

   Add the module and look at its panel, in light and in dark. The tool that draws a panel to a picture (part 2, step 13) draws the modules inside the program only.

8. **Copy the file into the modules folder.** This is `modules` in the folder for settings. The Settings tab shows the folder and what is in it.

   ```sh
   mkdir -p ~/.config/noot/modules
   cp target/release/libmy_wobble.so ~/.config/noot/modules/
   ```

9. Start the program, or press "Read it again" under MODULES FOLDER on the Settings tab. `noottracker --list-modules` lists the files of the folder. For each file it says which modules are in it, or why the file is not used.
10. Go through the checklist (part 10).

The file is `libmy_wobble.so` on Linux, `my_wobble.dll` on Windows and `libmy_wobble.dylib` on macOS.

A module in a file of its own has no line in `SMALL_VIEWS`: its box shows its first three settings that are not switches. So where the order allows it, put the knobs that a player turns most first in the list of settings. It has no line in the manual and the reference.

The tests of the rules (part 4) go through the modules inside the program. They do not run on a module file. So for a module file the rules are kept by reading: go through part 4 and the checklist with care, and write tests of your own for what matters (9.2). The program checks a file only for what it refuses (5.2, 5.6).

`crates/dropin-sine` is not an example. It is the Sine of the program built as a file, for the tests of the loader.

## 4. The rules

Every module keeps these rules. Where a test holds a rule for every module, the rule names the test. The tests are in `crates/noot-modules/tests/modules.rs`, unless another file is named. A rule with no test is kept by reading this guide.

### 4.1 The names of settings

1. A name is in small letters: "cutoff", "vibrato rate". The panel writes it in capitals by itself.
2. One thing has one name in every module. Before you name a setting, look for the thing in the table below and in `docs/REFERENCE.md`.
3. These names have one unit in every module, also as the last word of a longer name ("kick level" is a level, "filter decay" is a decay):
   - in dB: volume, gain, threshold.
   - a share: level, mix, resonance, drive, tone, sustain.
   - in Hz: cutoff, cut, rate.
   - in ms: attack, decay, release, glide.
   - fine is in cents, a note is a "note", and a pitch is in semitones, or in Hz for a drum that is worked out.
4. One name means one thing within a module, and no two settings of a module have the same name.
5. A name is one to three words. Where a setting belongs to a part of the module, the part is the first word: "kick pitch", "filter decay", "vibrato rate". This lets a group show the rest of the name alone (4.5). A module that is one such part has the plain names: the Phaser has "rate" and "depth", not "sweep rate".
6. A name does not say its unit or its kind: "pitch", not "semitones". "release", not "release time".
7. Several of one thing are numbered from 1: "volume 1", "wave 2", "band 4 gain".

| The thing | Its name | Unit and range |
|---|---|---|
| How loud what comes out of the module is | volume | dB. A source: -60 to 6. An effect: -24 to 12 and a start at 0, or as far as it needs |
| How loud one of several sounds is that a mixer or a looper handles | volume 1, volume 2 | dB |
| How loud one part inside the module is | level, or "kick level" | a share |
| How much of the changed sound is in what comes out | mix | a share. At 0 the sound is as it came in |
| How hard the sound is pushed into a shape that bends it | drive | a share. At 0 nothing is bent |
| From dark to bright, by one knob | tone | a share |
| A filter that takes the high end away, in a module that is not a filter | high cut | Hz, exponential |
| A filter that takes the low end away, in such a module | low cut | Hz, exponential |
| Where a filter is | cutoff, or "hat cutoff" | Hz, exponential |
| How much a filter rings | resonance | a share |
| How far the filter envelope moves the cutoff | filter env | octaves, below 0 for down |
| The positions of a filter switch | low pass, band pass, high pass | |
| The pitch of the whole module | pitch | semitones |
| The same, finer | fine | cents |
| The pitch of the second oscillator against the first | pitch 2, fine 2 | semitones, cents |
| The pitch of one piece of a drum kit that is worked out | kick pitch | Hz, exponential |
| The note that plays a sample as it was recorded | root note | note |
| How long a note takes to get to its pitch from the pitch of the note before | glide | ms. In a synth every note glides: 0 to 2000, not exponential, with a start at 0, which is no glide. In an instrument only a slurred note glides (a switch "legato" or "slur", or the effect `G`): 5 to 1000, exponential |
| A pitch that starts away from its note and comes to it | bend, bend time | semitones, ms |
| How deep the vibrato is, how fast, and how long after the start of the note it comes | vibrato, vibrato rate, vibrato delay | a share, Hz, ms |
| How fast something inside an effect or a source turns or swings | rate, or "wobble rate" | Hz. Exponential where the range is wide (4.2, rule 5) |
| How long one turn of a modulator takes | cycle | ms. A player can hold it in beats (4.2, rule 4) |
| How far something swings, or how much it takes away | depth | the unit of what swings, or a share. A frequency swings in octaves: that far above its middle and that far below |
| Which wave an oscillator makes | wave, or "wobble wave" | a switch. The waves of a sound are in the order of the sound library: saw, square, triangle, sine. A slow wave that moves a setting starts with sine: sine, triangle, then the others, as the LFO has them |
| What holds the sound or the movement as it is now, while it is on | freeze | a switch: off, on. A button where the player holds it for a moment (4.3) |
| Which of several the module is | type | a switch |
| How many copies of a voice play at once | copies | a switch with numbers |
| How far out of tune the copies are | detune | cents |
| How far apart something is between left and right | spread, or "width" for the width of the whole sound | a share |
| How loud a sound must be before something happens | threshold | dB |
| How much a compressor turns down | ratio | "to 1" |
| The pitch of one oscillator as so many times the pitch of another | fm ratio | "x" |
| The gain of a band | low gain, high gain. Many bands are numbered from low to high: band 4 gain | dB |
| The four times of an envelope | attack, decay, sustain, release | ms, ms, a share, ms |
| How long a modulator takes to get to a new value | smooth | ms. In a modulator that goes in steps: a share of the step |
| What letting go of a key does to a note that rings | key up | a switch: rings on, damps |
| Which input something listens to | listen to (in the Delay: "duck listens to") | a switch: in, key |

The table gives a range where every module has the same one. For every other range and start value, take those of the module in `docs/REFERENCE.md` that is most like yours. The Simple synth has a cutoff from 20 Hz to 20 kHz and a "filter env" from -5 to 5 octaves. Its attack is from 0.5 ms to 5 s, and its release from 1 ms to 10 s.

A setting that is renamed keeps its place in the list (4.4). Its old name goes into `ONCE_CALLED` in `crates/noot-app/src/lib.rs`, so that saved presets and saved MIDI setups still find it.

Tests: `the_settings_of_every_module_are_named_and_explained_as_the_style_guide_says`, `one_name_has_one_unit_in_every_module`, and in `crates/noot-app/tests/modules.rs`: `a_setting_that_got_a_new_name_is_known_by_it_and_no_setting_has_its_old_name`.

### 4.2 Units and switches

1. The unit of a setting is one of the units in this table, written as the table writes it. A unit is written out: not "st", not "oct".

| Unit | For what | How the screen writes a value |
|---|---|---|
| "dB" | loudness | `+3.0 dB`. At -60 and below: `-inf dB` |
| "Hz" | a frequency, a rate | `440 Hz`, `1.20 kHz`, `0.250 Hz` |
| "ms" | a time | `12 ms`, `1.50 s` |
| "beats" | a time that is always counted in beats | `4.0 beats` |
| "bpm" | a tempo | `120.0 bpm` |
| "semitones" | a pitch | `+7 semitones` |
| "cents" | a fine pitch | `+12 cents` |
| "octaves" | a wide pitch, the width of a band | `1.5 octaves` |
| "note" | a key | the name of the note: `C-5` |
| "x" | so many times something | `2.0 x` |
| "to 1" | a ratio | `4.0 to 1` |
| "of 8" | one of a fixed number of steps | `3.0 of 8` |
| "pieces" | a count of what the word says. A new word of this kind is allowed | `12.0 pieces` |
| "%" | the levels of the Routing matrix only (4.10). A new module does not use it | `40.0 %` |

2. A setting with no unit (`""`) whose range starts at 0 or at -1 is a share. The module works with 0 to 1, and the screen writes it in percent. Do not give a share the range 0 to 100.
3. A setting with no unit whose range starts at 1 or more is a count. The screen writes it as a whole number.
4. A time is in ms. The screen writes it in seconds from one second up, and the panel offers beats in its place. `HELD_IN_BEATS` in `crates/noot-app/src/lib.rs` names the times that a new module holds in beats from the start.
5. A frequency that the ear hears as a pitch is exponential: `.exponential()`. So is a rate or a time whose greatest value is many times its least: the rate of the Phaser, from 0.02 to 10 Hz. A narrow range is not: a vibrato rate from 3 to 9 Hz. The range of an exponential setting starts above 0. So a time that must get to 0, because 0 turns the thing off, is not exponential: the "glide" of a synth.
6. The positions of a switch are in small letters: "off", "on", "low pass". Only a proper name has a capital: "French horn", "Hz".
7. A switch of two that turns something on has "off" first and "on" second.
8. Two switches that choose among the same things have them in the same order: "key up" is "rings on, damps" in both modules that have it. A switch for the waves of a sound has the order of the library: "saw, square, triangle, sine" (6.2). A switch for a slow wave that moves a setting starts with "sine, triangle".
9. The first position of a switch is not always what a new module does. The start value says that.
10. A switch of up to four short positions shows them side by side. With more, or with positions that do not fit beside the name, the panel shows one position with a button to each side. A module does nothing for this.
11. The code reads a switch as `p.params[X].round() as usize`. The program gives a switch whole numbers only.

How a value is written is in `show_value` (`crates/noot-app/src/lib.rs`). A new unit needs no code there: it is written after the number.

Test: `every_unit_is_one_of_the_units_of_the_guide_and_a_switch_that_turns_something_on_starts_with_off`. In `crates/noot-modules/tests/guide.rs`: `the_guide_names_every_unit_that_a_setting_of_a_module_has`.

### 4.3 Which control for which job

Every control moves a setting. So a pattern, a modulator, a letter and a MIDI controller can move everything that the mouse can. A button and a pad are other ways to move settings: they add nothing that is not a setting.

| Control | How it is made | Use it for | Modules that have one |
|---|---|---|---|
| Knob | `Param::new` | A value in a range. This is the usual control | All |
| Switch | `Param::switch` | A choice among named things, or something that is on or off and stays so | Filter "type", Delay "tape" |
| Button | A switch "off, on", and `Part::hold` with it | What a player does for a moment while the music plays. It is on while it is pressed. A click with Shift leaves it on | Beat repeat "repeat", Tape stop "stop", Feedbacker "swell", Effects loop "cut/fx" |
| Pad | Two knobs, and `Part::pad` with them | Two settings that a player moves as one gesture. A dot is dragged in a square | Rave synth "filter and bend", EDM Bass "how fast and how far", Feedbacker "input and feedback", VocalNoot "mouth", Effects loop |
| Envelope | Four knobs, and `Part::envelope` with them | Attack, decay, sustain and release. It is drawn as a shape whose corners are dragged | Simple synth |
| Sliders | Knobs, and `Part::sliders` with them | Several settings of one kind side by side, where the shape of them all is what the player reads | Organ "drawbars" |
| Bands | Knobs, and `Part::bands` with them | The bands of an equaliser | Equaliser |
| Meter | `Part::meter`, and a value that `process` writes | A value that the module reads out while it works. It is not a setting | Compressor "turned down" |
| Wave | `Part::wave` | A modulator shows what it puts out | LFO |
| Group | `Part::group` | A name over settings that belong together (4.5) | Simple synth "filter" |

How to choose:

1. A setting is a knob, unless a rule below makes it something else.
2. A choice among named things is a switch. A count of a few whole numbers is a switch too, with the numbers as its positions: "copies" from 1 to 7.
3. Ask of a thing that is on or off: does the player hold it for a moment, or leave it? What is held is a button. What is left is a switch. The repeat of the Beat repeat is held. The tape of the Delay is left.
4. The switch of a button has the name of what the button does ("repeat", "stop") and the positions "off" and "on". The button itself says how to use it: `Part::hold("hold to repeat", &[REPEAT as u32])`. One name can be a switch in one module and a button in another: the name says the job, and the control says how the player uses it. "freeze" is left on in the Vocoder, so it is a switch there.
5. A pad is for two knobs that make one gesture: where a filter is and how far the pitch is bent, how fast a wobble is and how deep. Do not make a pad of two settings that a player sets once and leaves.
6. A module has one pad at the most. The name of the pad says what the two settings are: "filter and bend". It need not say them in the order of the directions. The first setting goes across and the second goes up: `Part::pad("filter and bend", &[BEND as u32, CUTOFF as u32])`. Where one of the two is a frequency or a level, it is the one that goes up.
7. The two settings of a pad are knobs too, in a group under the pad with the name of the pad. There a player reads their values and links a modulator to them. The group can hold more settings that belong to the two: the resonance beside the cutoff.
8. A pad that is the main way to play the module is the first of its parts.
9. Make no control for what the program does for every module: the delay, the cut and the retrigger of a note, where a note is between left and right (5.6), and the bypass of a module.

### 4.4 The order of settings, and what a project keeps

1. A project keeps the settings of a module by their place in the list, not by their names. So a new setting goes at the end of the list, and a setting is never taken out or moved.
2. The start value of a new setting gives the sound as it was before the setting was there.
3. The order in the list is not the order on the screen. The parts say that (4.5).
4. Until version 1.0.0 is tagged, a module changes in place. A change of a unit, a range or the order of a switch then changes what a saved value means. From 1.0.0 on, such a change makes a new version of the module (`CLAUDE.md`).
5. Four tables of the program find a setting by its name. A module that renames a setting changes them too: `SMALL_VIEWS` (the knobs on a new box), `HELD_IN_BEATS`, `ONCE_CALLED`, and the template of the loop station (`crates/noot-app/src/start.rs`). VocalNoot and UtaNoot are found by name in `crates/noot-app/src/sung.rs`.

Test, in `crates/noot-app/tests/modules.rs`: `every_setting_that_the_app_finds_by_its_name_is_a_setting_of_its_kind_of_module`.

### 4.5 The panel

The panel of a module shows its parts first, in the order the module gives them (`const PARTS`). Then it shows every setting that no part shows, under "SETTINGS": the switches, then the knobs, four to a row.

1. **The volume is last.** The panel puts the setting "volume" after every other knob. It is in no group.
2. **A module with more than twelve settings has groups.** A group (`Part::group(name, &[settings])`) is a name over settings that belong together: one drum of a kit, one band, one operator, "oscillators", "filter". A group is small enough to take in at one look: two to twelve settings. A setting is in one group at the most. No more than twelve settings are in no group.
3. **Under the name of a group a knob does not say the name again.** The panel leaves out the words that both names start with: under "kick", "kick pitch" is "PITCH". A setting that is left with no word in this way keeps its whole name: "cutoff" under "cutoff and resonance" is "CUTOFF". So name the settings of a group with the name of the group first (4.1, rule 5).
4. **The knobs of a drawn part are under it.** After `Part::envelope("volume envelope", ...)` comes `Part::group("volume envelope", ...)` with the same four settings. A group with the name of the part before it has no name of its own. The same holds for a pad, for sliders, and for a meter and the knobs of what it measures.
5. **A switch and the knobs that go with it are one group.** These are the knobs that only work while it is on ("tape" in the Delay), or the knobs of what it chooses. Give the group the name of the switch and put the switch first: the row of the switch is then the name of the group.
6. **A knob that waits for a switch is grey.** Take a group whose first setting is a switch with the name of the group. While that switch stands at a position called "off", the panel draws the knobs of the group grey. A grey knob says which switch it waits for when the mouse is over it. So put a knob in such a group only if it does nothing while the switch is off.
7. **The most used settings are in the first group.** A group comes before the settings in no group, so a module with groups puts its main settings in a group too.
8. A part that is drawn comes before the group of its knobs. A button stands where a player finds it first: before the groups, or after the pad. The switch of a button is shown as the button only: it is not under "SETTINGS" too.
9. No text lies over other text or under a control, in light and in dark, at any width of the panel.

Tests: `a_setting_is_in_one_group_at_the_most_and_the_volume_of_a_module_is_in_none`, `the_knobs_of_an_envelope_are_a_group_under_its_shape`, `every_part_shows_settings_that_its_module_has`, `a_module_with_many_settings_shows_them_in_groups`. In `crates/noot-ui/tests`: `no_text_in_the_panel_of_any_kind_of_module_lies_partly_under_a_control` (`text_fit.rs`) and the tests of the groups in `full_view.rs`.

### 4.6 The box on the floor

1. A new box has up to four knobs: the ones a player turns most. A module with more than three knobs names them in `SMALL_VIEWS`. The volume is the last of them where a source has room for it.
2. The first input is "in" and the first output is "out". Inputs that do the same job are numbered: "in 1", "in 2". The floor draws them in a row from the top.
3. An input that does another job has a name that says the job, and the name does not start with "in": "key", "carrier". The floor writes that name beside the port. The help text of the module says what to link to it, and calls it by that name.
4. A module that needs more than this (the Effects loop with its way out and its way back) gets marks of its own on the box: letters and arrows. A name that shows only when the mouse is over a port is not enough.
5. A visualizer has a picture on its box and no knobs. `Part::picture` is the first of its `PARTS`, then one group with its settings, and its list in `SMALL_VIEWS` is empty. It has one input "in" and one output "out", and copies the one to the other. Its settings change the picture only, never the sound. It has no volume knob and no presets. The program draws the picture: the numbers of the settings are in `noot_module_api::picture`, and the drawing is in `crates/noot-ui/src/visual.rs`. A new visualizer is the one kind of module that needs code outside the module.
6. A module that has no use for patterns says so in its listing: `Listing::new(group).no_patterns()`. The list of the pattern editor and the lanes of the song editor then leave it out, until it has a pattern. Every visualizer says so. A module that plays notes, or that has an effect letter of its own, must not. An effect does not say so either: a column of a pattern can move its settings.

Tests, in `crates/noot-ui/tests`: `an_input_with_a_job_of_its_own_has_its_name_on_the_floor_and_a_numbered_input_has_none` (`links.rs`), `a_visualizer_has_no_row_in_the_list_of_patterns_until_it_has_a_pattern` (`pattern.rs`), `a_visualizer_has_no_lane_until_it_has_a_pattern` (`song.rs`).

### 4.7 What a source does with notes

Every module that is played by notes does all of this, also a module that plays one note at a time. The example in part 8 does all of it in 60 lines.

1. It is silent until its first note. The first note of a new module is not faded in.
2. `NOTE_ON`: the velocity is how hard the note is played, from 0 to 1. A new note starts in the middle between the sides. A note that slides from the note before keeps the place of that note.
3. `NOTE_OFF`: the note dies away as the module says (its release, its damper).
4. `NOTE_CUT`: the note is silent in a few milliseconds, with no click, whatever the release is. Use `noot_dsp::CUT_MS` (4 ms).
5. `NOTE_PAN`: the note moves to its place between the sides in about 5 ms. Use `noot_dsp::Place` and `noot_dsp::PAN_MS`. -1 is the left only and 1 the right only. An effect inside the module that all notes share (the speaker of the Organ) keeps the place of its notes.
6. `NOTE_VOLUME`: the note becomes as loud as a note played that hard, smoothly.
7. `ALL_NOTES_OFF`: every note stops, whatever its number. Nothing sounds two seconds later, however long the release.
8. An event is for the note with its number (`e.note`). The notes of one track of a pattern all have the same number (5.4). So `NOTE_OFF`, `NOTE_VOLUME` and `NOTE_PAN` are for the voice of that number whose key is down, and `NOTE_CUT` is for every voice of that number, also one that dies away. A module with one voice acts only if the number is that of the note that sounds. A new note takes its one voice, whatever still sounds.
9. The setting "volume" glides when it is turned (about 20 ms).
10. The pitch of a note is `e.pitch`, in Hz. The program works it out from the tuning of the project. Do not work the pitch out from `e.step`.

Test: `every_source_takes_a_cut_a_pan_a_volume_and_a_stop_for_all_its_notes`. It plays every source that needs no sample. A source that needs a sample or words has these tests of its own.

### 4.8 Times and loudness

1. A time is how long the change takes: after an attack of 10 ms the sound is all but there (99 %). Use `noot_dsp::approach(ms, rate)` for a level that goes toward a goal. Do not use `1 - exp(-1 / (ms * rate))`: that is 4.6 times slower than it says.
2. One note at full strength in a new source has a peak between 0.2 and 0.5. Four notes then do not clip. Set the start value of "volume" to get there. The test plays the A below middle C (key 57, 220 Hz), also on a bass. The rule is for a new module: a setting that is turned up (a resonance) can make a note louder.
3. A new effect gives a sound back about as loud as it came in. An effect that makes a sound louder by its nature (a drive) has a "volume" to bring it back.
4. An effect with "mix" at 0 gives the sound back as it came in.
5. No output is ever not a number, at any sample rate from 44.1 to 96 kHz, with every setting at either end.
6. A setting that clicks when it jumps glides to its new value. These are the settings that the sound is multiplied by: a volume, a level, a mix. The glide takes about 20 ms (`approach(20.0, rate)`). A switch does not glide. The cutoff of a `Filter` needs no glide.
7. A new effect is heard as soon as it is linked. Where the effect takes the place of the sound (a filter, a drive), "mix" starts at 1. Where it adds to the sound (a delay, a reverb, a chorus), "mix" starts at a half or less.

Tests: `one_note_of_a_new_source_is_loud_enough_to_hear_and_four_of_them_do_not_clip`, `every_module_plays_at_every_sample_rate_with_its_settings_at_either_end`. No test holds rules 3, 4, 6 and 7 for every module: write a test of your own for each that your module has.

### 4.9 Help, presets and the list of modules

1. A module says what it is for (`Help::new(about, ...)`) and has one line for each setting, in the order of the settings. The line says what the setting does to the sound, not what it is called.
2. Help is in plain English: short sentences, simple tenses, one name for one thing, the condition before the command, no idioms. It calls a setting, a port and a switch position by the name on the screen.
   - The line of a share calls its ends 0 and 1, and its middle "a half": "1 is only the bent sound".
   - The line of the switch of a button says what happens while the button is held: "On while the button is held: the sound slows down and stops. Off: it starts again." The text of the module says that the button is there.
   - The line of a setting of a pad says its direction: "In the pad this is bottom to top."
   - The text of a module with an effect letter says what the letter does: "In the effect column of a pattern, G makes a note slide".
   - The text of an effect letter has no full stop at its end.
3. A preset has a name with a capital first letter ("Electric piano"). It sets only what it needs. Every preset of a source has a test that plays it at a key that the preset is for: it is heard, and it does not clip.
4. A source that makes its sound from many settings comes with presets. An effect needs none.
5. `Listing::new(group::...)` says where the module is in the "+ Add module" list (1.2).
6. A pattern effect of the module uses the shared letter and the shared name where one exists (5.6).

### 4.10 What is left as it is

These modules do not keep a rule, each for a reason. Do not copy them, and do not "fix" them without a reason of your own. `design/MODULE_REVIEW.md` has the whole list.

| Where | What | Why |
|---|---|---|
| Sine | Its loudness is "level", a share, where every other source has "volume" in dB | The tests of the whole program use this setting: 136 tests in 23 files |
| Routing matrix | Its levels are in "%" from 0 to 100 | Its grid shows them as numbers, and saved grids hold them |
| Drone | Its times are in beats, and it has a "slide" | Its changes are slow by design, and the user chose its names |
| FM synth | "fine 1" is a share of one step of the ratio, not cents | It is a part of the ratio |
| Acid synth | "envelope" is a share, where other synths have "filter env" in octaves | It is the one knob of the machine that it is a model of |
| AutoNoot | "speed" in ms | The usual word for it: the retune speed |
| Equaliser | "freq" in the names of its bands | Twelve labels must fit in one row |
| Clip player | The switch "fit" has "off" last | A new order changes what every saved clip does |
| Lo-fi | "hiss" and "hum" are in dB beside "crackle", a share | Each is what it is measured in |
| Rave synth, EDM Bass | "sub octave" has other positions in each | Each has the octaves that its sound needs |
| Plucked string, Tuned percussion, Piano | "ring" is in ms in the first and in "x" in the others | Each is what the model of that instrument has |
| Chip synth | "vibrato" is in semitones, not a share | A chip has an exact depth |
| Notch filter | "spread" is in semitones | It spreads the pitch of the notches between the sides |
| Ring modulator | Its waves start with "sine", though they are the waves of a sound | A new order changes every saved module |

## 5. The interface

A module is a type that has the trait `Module` of the crate `noot-module-api`. Start the file with `use noot_module_api::*;`. The whole interface is in `crates/noot-module-api/src/lib.rs`. This part has all of it that a module of the usual kinds needs.

### 5.1 The trait

```rust
pub trait Module: Send + Sized + 'static {
    const DESCRIPTOR: Descriptor;
    const HELP: Help = Help::NONE;
    const LISTING: Listing = Listing::NONE;
    const PARTS: &'static [Part] = &[];
    const PRESETS: &'static [Preset] = &[];

    fn new() -> Self;
    fn activate(&mut self, sample_rate: f64, max_frames: usize);
    fn process(&mut self, p: &mut Process);
    fn latency(&self) -> usize { 0 }
}
```

- `new` makes a module with nothing playing.
- `activate` comes before the first `process`. It says the sample rate, and the most frames that one `process` is given. Take all the memory that the module needs here or in `new`: a `DelayLine::new`, a `Vec`.
- `process` makes `p.frames` frames of sound. The number can change from one call to the next. The program of today gives up to 64.
- `latency` says how many frames late the output is, for a module that looks ahead. The program asks once, after `activate`, and holds every other path back by as much.

`process` runs on the audio thread. These rules keep the music from a stop:

1. It does not ask for memory: no `Vec::new`, no `push` beyond what was reserved, no `String`, no `Box`.
2. It does not wait for a lock, read a file, print or call the system.
3. It does not panic. A module that panics is turned off, and its box says "Stopped: it failed".
4. It never puts out a number that is not a number. Keep every divisor away from 0 and every logarithm away from 0.
5. What does not change from frame to frame is worked out once for a chunk, before the loop over the frames: a `Shape`, a gain from dB, the coefficients of a filter.

Inside the program, clippy holds rules 1 and 2 for the whole crate. `crates/noot-modules/clippy.toml` lists what real-time code must not use: `vec!`, `format!`, `println!`, `Vec::push`, `Vec::with_capacity`, `Box::new`, `to_string`, a `Mutex` and more. Code that sets the module up, in `new` or in `activate`, says so with an attribute on its function:

```rust
#[allow(clippy::disallowed_macros)]
fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
    self.rate = sample_rate as f32;
    self.kept = vec![0.0; 2 * sample_rate as usize];
}
```

The attribute for a method of the list is `#[allow(clippy::disallowed_methods)]`.

### 5.2 The descriptor: ports and settings

```rust
const DESCRIPTOR: Descriptor = Descriptor::new("noot.wobble", "Wobble")
    .inputs(&[Port::stereo("in")])
    .outputs(&[Port::stereo("out")])
    .params(&[
        Param::new("rate", "Hz", 0.1, 20.0, 5.0).exponential(),
        Param::switch("wave", &WAVES, 0),
        Param::new("depth", "", 0.0, 1.0, 0.5),
    ])
    .sample_slots(0);
```

| Call | What it gives |
|---|---|
| `Descriptor::new(id, name)` | A module with no ports and no settings |
| `.inputs(&[Port])`, `.outputs(&[Port])` | Its ports. Leave the call out for none |
| `.params(&[Param])` | Its settings, in the order that a project keeps |
| `.sample_slots(n)` | How many samples it can load. Leave the call out for none |
| `Port::stereo(name)` | A port with two channels |
| `Port { name: Str::new("out"), channels: 1 }` | A port with one channel: the output of a modulator |
| `Param::new(name, unit, min, max, default)` | A knob |
| `.exponential()` | The knob covers equal ratios in equal turns. `min` is above 0 |
| `Param::switch(name, &LABELS, default)` | A switch. `LABELS` is a `[Str; N]`, and `default` is a `usize`: the number of a position, from 0. Its value is 0 to N - 1 |
| `Str::new("text")` | A text for the interface |

Write the labels of a switch as a constant, with a constant for each position that the code or a test names:

```rust
pub const SAW: f32 = 0.0;
pub const SQUARE: f32 = 1.0;
const WAVES: [Str; 2] = [Str::new("saw"), Str::new("square")];
```

A test reads these tables by their fields. A list is read with `.as_slice()` and a text with `.as_str()`: `Wobble::DESCRIPTOR.params.as_slice()[RATE].default`.

| Type | Fields |
|---|---|
| `Descriptor` | `id`, `name`, `inputs`, `outputs`, `params`, `sample_slots` |
| `Param` | `name`, `unit`, `min`, `max`, `default`, `labels` (empty for a knob) |
| `Help` | `about`, `params` (the lines of the settings) |
| `Listing` | `group`, `effects` |
| `Effect` | `letter` (a `u32`: compare it with `effect::SLIDE as u32`), `name`, `about` |
| `Preset`, `Set` | `name`, `sets`. `param` (a `u32`), `value` |

The program refuses a module file with a setting that breaks one of these rules:

- The least value is not above the greatest.
- Every value is a number.
- An exponential setting starts above 0.

### 5.3 What `process` is given

| Field of `p` | Type | What it is |
|---|---|---|
| `p.frames` | `usize` | How many frames to make |
| `p.inputs.port(i)` | `&[f32]` | The sound at input `i`: `frames` of the left side, then `frames` of the right. Silence where nothing is linked |
| `p.outputs.port(i)` | `&mut [f32]` | Where the sound of output `i` goes, in the same layout. Write every frame: what is there at the start is the sound of an earlier chunk |
| `p.events` | `&[Event]` | The notes and other events of this chunk, in the order of their frames (5.4) |
| `p.params` | `&[f32]` | The value of each setting, in the order of the descriptor, held for the chunk |
| `p.samples.slot(i)` | `Option<Sample>` | The sample in slot `i`, or `None` for an empty slot (5.8) |
| `p.meters` | `&mut [f32]` | One value for each meter among the parts, for the module to write (5.7) |
| `p.sent.send(event)` | `bool` | Sends a note on to the modules that a note link leads to. For a note effect |
| `p.song` | `Song` | Where the song is at the first frame: `tempo` (beats a minute), `beat` (beats from the start), `bar`, `bar_length`, `playing` (1 or 0) |
| `p.scale` | `Scale` | The notes of the key of the song. `p.scale.nearest(step)` gives the nearest note of the key |
| `p.sound_in` | `&[f32]` | What comes in from the sound card. Empty where nothing does |
| `p.linked` | `u32` | Which inputs a link leads to: bit 0 is the first input |
| `p.text`, `p.voice`, `p.pieces`, `p.asked`, `p.late`, `p.behind` | | For modules that sing, play a voice bank, record, or send sound out and take it back. The comments in the interface file say how |

The two sides of a stereo port are split like this:

```rust
let frames = p.frames;
let (left, right) = p.outputs.port(0).split_at_mut(frames);
```

### 5.4 Events

```rust
pub struct Event {
    pub offset: u32,   // the frame inside the chunk
    pub kind: u32,
    pub note: u32,     // pairs every later event of a note with its note on
    pub step: i32,     // the key: 69 is the A above middle C
    pub pitch: f64,    // in Hz, worked out by the tuning of the project
    pub velocity: f32, // how hard, from 0 to 1
}
```

| `kind` | What it means | What a module does |
|---|---|---|
| `NOTE_ON` | A note starts. `pitch` and `velocity` say how | Starts a voice (4.7) |
| `NOTE_OFF` | The note with this number is let go | Lets it die away |
| `NOTE_CUT` | The note with this number stops at once | Silences it in `CUT_MS` |
| `ALL_NOTES_OFF` | Every note stops, whatever its number | Silences every voice |
| `NOTE_VOLUME` | A note that sounds takes a new `velocity` | Goes to it smoothly |
| `NOTE_PAN` | A note that sounds moves between the sides. `velocity` is the place: -1 the left, 0 the middle, 1 the right | `place.move_to(e.velocity)` |
| `NOTE_EFFECT` | An effect command of the pattern for the note that starts at the same frame. It comes just before that note. The letter is in `step`, and the value, 0 to 255, in `velocity` | Acts on the letters it lists, and lets the others go by (5.6) |
| `ROW_EFFECT` | An effect command in a row that starts no note. The numbers are as in `NOTE_EFFECT` | The same |
| `SONG_AT` | The song has started to play, or has jumped. `pitch` is the place in beats, and `velocity` the tempo | A module that keeps time with the song sets itself by it |
| `TEMPO_AT` | The song plays on at another tempo from here. The numbers are as in `SONG_AT` | A module that counts in beats goes by it |
| `NOTE_SLOT`, `PATTERN_TOP`, `PATTERN_AT` | For modules that sing words or play a recording along with a pattern | The comments in the interface file say how |

A module takes the events it knows and ignores the others: end every `match e.kind` with `_ => {}`.

The number of a note says which note an event is for. It is not a count of the notes:

- The notes of one track of a pattern all have the same number. A track sounds one note at a time.
- A note that is played by hand has a number of its own for its key.
- A note that a note effect sends has a number of its own, which the program makes from the number that the note effect gave it.

When a track starts a new note, the module is sent all of this at the same frame, in this order:

1. `NOTE_OFF` for the number of the track. It lets the note before go. It comes also when no note sounds.
2. The `NOTE_EFFECT` events of the row. Their `note` is the number of the track. Do not read their `pitch`.
3. `NOTE_ON`, with the same number.
4. `NOTE_PAN`, where the row has a place between the sides.

So at a `NOTE_ON` a voice with the same number can still be dying away, and a module that slides (5.6) must remember that the note before was only just let go. A row with a volume and no note sends `NOTE_VOLUME`.

To start a note on its own frame, make the sound up to each event before you take the event. The source in part 8 shows the loop.

### 5.5 The listing

```rust
const LISTING: Listing = Listing::new(group::DRIVE);
```

| Call | What it says |
|---|---|
| `Listing::new(group::X)` | Where the module is in the "+ Add module" list (1.2) |
| `.effects(&[Effect])` | The effect letters of its own for the effect column of a pattern (5.6) |
| `.no_patterns()` | The module has no use for patterns (4.6, rule 6) |

### 5.6 Effect letters of a pattern

The program does four effects itself, for the notes of every module. No module is sent them, and no module lists their letters:

| Letter | Name | What the program does |
|---|---|---|
| `Q` | Delay | Plays the row late |
| `C` | Cut | Cuts the note after a part of its row: the module is sent `NOTE_CUT` |
| `S` | Retrigger | Plays the note several times in its row |
| `X` | Set panning | Puts the note between left and right: the module is sent `NOTE_PAN` |

Three effects have the same letter and the same name in every module that has them. A module lists one with `effect::shared` and says what it does there:

| Constant | Letter | Name | For |
|---|---|---|---|
| `effect::SLIDE` | `G` | Slide | Any source: the pitch slides to the note from the note before |
| `effect::OFFSET` | `O` | Offset | A module with sample slots only: the sound starts from another place in it |
| `effect::REVERSE` | `R` | Reverse | A module with sample slots only: the sound is played backwards |

A module adds an effect of its own with `Effect::new(letter, name, about)`. Take a capital letter that is none of the seven above.

```rust
pub const ACCENTED: char = 'A';

const LISTING: Listing = Listing::new(group::SYNTH).effects(&[
    effect::shared(effect::SLIDE, "The pitch glides to this note from the note before. The number is not used"),
    Effect::new(ACCENTED, "Accent", "The note is louder. The number is not used"),
]);

// In the loop over the events. The effect of a note comes just before its note.
NOTE_EFFECT => {
    let letter = char::from_u32(e.step as u32);
    if letter == Some(effect::SLIDE) {
        self.slides = true;
    } else if letter == Some(ACCENTED) {
        self.accents = true;
    }
}
```

The flag is for the next `NOTE_ON` only. That `NOTE_ON` acts on it and clears it:

```rust
NOTE_ON => {
    let slides = std::mem::take(&mut self.slides);
    // With `slides`, and a note that sounds: go to the new pitch and leave the envelope alone.
    // Otherwise start the note as any other.
}
```

The `NOTE_OFF` of the note before comes at the same frame, before the effect (5.4). A module with one voice that slides must not let the envelope go for that `NOTE_OFF`. The simplest way: on `NOTE_OFF`, only remember that the key came up. Tell the envelope after the events of that frame are done, if no note took the voice over.

The text of an effect says what it does and what its number means. A module file that lists a letter of the program, or a shared effect that does not fit it, is not used, and the program says why.

### 5.7 Parts: what the panel shows

`const PARTS` lists the parts of the panel in the order that the panel shows them. A setting is named by its number: `CUTOFF as u32`.

| Part | What it is |
|---|---|
| `Part::group(name, &[settings])` | A name over settings that belong together. Its switches are shown first, then its knobs, each in the order given (4.5) |
| `Part::envelope(name, &[attack, decay, sustain, release])` | An envelope as a shape whose corners are dragged |
| `Part::hold(name, &[switch])` | A button that is on while it is pressed. The switch has two positions, "off" and "on" |
| `Part::pad(name, &[across, up])` | A square in which a dot is dragged, for two settings at once |
| `Part::sliders(name, &[settings])` | Upright sliders side by side, one for each setting |
| `Part::bands(name, &[level, frequency, width, ...])` | The sliders of an equaliser. Three settings for each band, in order of frequency. `part::NONE` stands for a width that a band does not have |
| `Part::meter(name, unit, full)` | A bar for a value that the module writes. `full` is the value at which the bar is full |
| `Part::wave(name)` | The output of a modulator, drawn as it moves |
| `Part::picture(name)` | The picture of a visualizer (4.6, rule 5) |
| `Part::slots(name, &[switch, settings...])` | Numbered slots, each of which keeps a saved copy of the settings named. The program does the saving |
| `Part::arrangement`, `text`, `overtones`, `table`, `file`, `loops`, `grid`, `place`, `voice`, `bank`, `recorder`, `map`, `tones`, `rates` | Parts of single modules: the FM synth, the voices, the Wavetable synth, the Long file player, the Looper, the Routing matrix, the Granular synth, the Sample recorder and the Drone. The comments in the interface file say how each works |

Two groups have no name of their own on the screen:

- A group with the name of the part before it stands under that part: the knobs of an envelope under its shape.
- A group whose first setting is a switch with the name of the group: the row of that switch is the name.

```rust
const PARTS: &'static [Part] = &[
    Part::pad("filter and bend", &[BEND as u32, CUTOFF as u32]),
    Part::group("filter and bend", &[BEND as u32, CUTOFF as u32, RESONANCE as u32]),
    Part::hold("hold to stop", &[STOP as u32]),
    Part::envelope("volume envelope", &[ATTACK as u32, DECAY as u32, SUSTAIN as u32, RELEASE as u32]),
    Part::group("volume envelope", &[ATTACK as u32, DECAY as u32, SUSTAIN as u32, RELEASE as u32]),
    Part::group("tape", &[TAPE as u32, WOW as u32, FLUTTER as u32]),
    Part::meter("turned down", "dB", 24.0),
];
```

A meter is written in every chunk. The meters are in `p.meters` in the order of the parts:

```rust
if let Some(meter) = p.meters.first_mut() {
    *meter = turned_down_db;
}
```

### 5.8 Samples

A module with `.sample_slots(n)` is handed what is in each slot. The user loads the samples: the module does nothing for it.

```rust
if let Some(sample) = p.samples.slot(0) {
    let left = sample.channel(0);                       // `sample.frames` long
    let right = sample.channel(sample.channels.min(2) - 1);
    let speed = sample.rate / self.rate as f64;         // frames of the sample for each frame of the engine
    let (from, to) = sample.loop_points;                // the part that goes round
    let turns = sample.back_and_forth;                  // the loop turns round at its two ends
    let cuts: &[u32] = sample.slices;                   // where each slice after the first starts
}
```

A loop with `back_and_forth` plays from `from` to `to`, then backwards to `from`, and so on. The user sets this in the sample editor, and the samples of tracker files can come with it. A module that plays loops must do it: `crates/noot-modules/src/sample_voices.rs` shows how. A module that takes the loop only as a part of the sample needs nothing for it. The field is there since version 0.41 of the interface. A module file that was built for an earlier version sees such a sample with no loop points.

What is in a slot can change from one chunk to the next. So a voice keeps the number of its slot and its place in the sample, never a slice of the sample. To play a sample at another speed, read between its frames with `noot_dsp::between`.

### 5.9 Help and presets

```rust
const HELP: Help = Help::new(
    "What the module is for, in one or two sentences.",
    &[Str::new("What the first setting does to the sound."), Str::new("What the second does.")],
);

const PRESETS: &'static [Preset] = &[
    Preset::new("Pluck", &[Set::new(DECAY, 150.0), Set::new(SUSTAIN, 0.0)]),
];
```

`Help` has one line for each setting, in the order of the settings. Its fields are `about` and `params`. A preset names only the settings that it changes: every other setting is as in a new module.

### 5.10 A note effect

A note effect has no ports. It reads notes and sends notes: the player draws a note link from it to the module that it plays. Every note that it sends has a number of its own, which the module counts up. The module remembers which number it sent for which note that came in, so that it can send the end of the note too.

This one sends every note an octave higher:

```rust
/// A note that is held, and the number of the note that was sent for it.
#[derive(Clone, Copy, Default)]
struct Key {
    note: u32,
    sent: u32,
}

pub struct Octave {
    keys: [Key; 32],
    count: usize,
    /// Counts the notes that are sent, so that each has a number of its own.
    sent: u32,
}

fn process(&mut self, p: &mut Process) {
    for e in p.events {
        match e.kind {
            NOTE_ON if self.count < self.keys.len() => {
                self.sent = self.sent.wrapping_add(1);
                self.keys[self.count] = Key { note: e.note, sent: self.sent };
                self.count += 1;
                p.sent.send(Event { note: self.sent, step: e.step + 12, pitch: e.pitch * 2.0, ..*e });
            }
            // What is done to a note that is held is done to the note that was sent for it.
            NOTE_OFF | NOTE_CUT | NOTE_VOLUME | NOTE_PAN => {
                let Some(at) = self.keys[..self.count].iter().position(|key| key.note == e.note) else { continue };
                p.sent.send(Event { note: self.keys[at].sent, ..*e });
                if e.kind == NOTE_OFF || e.kind == NOTE_CUT {
                    self.keys.copy_within(at + 1..self.count, at);
                    self.count -= 1;
                }
            }
            ALL_NOTES_OFF => {
                for key in &self.keys[..self.count] {
                    p.sent.send(Event { kind: NOTE_OFF, note: key.sent, ..*e });
                }
                self.count = 0;
            }
            _ => {}
        }
    }
}
```

Events are sent in the order of their frames. `send` gives `false` where there is no room left for the event.

## 6. The sound library

The crate `noot-dsp` has the small parts that modules are built from. All of it is made for the audio thread, but for the calls marked "allocates". Use it before you write a sum by hand: a second copy of a sum is a second place for a fault.

### 6.1 Rules

1. A gain from dB is `db_to_gain`. It is 0 at -60 dB and below, so a volume knob at its bottom is silent.
2. A value that goes toward a goal uses `approach(ms, rate)`: `now += (goal - now) * approach(ms, rate)`.
3. A cut takes `CUT_MS` and a pan takes `PAN_MS`. A module with a reason for another time has a constant of its own, with the reason in a comment.
4. A number of semitones becomes a ratio with `semitones(n)`. The number of a key becomes Hz with `found::hz_of(note)`. Do not write `2f32.powf(n / 12.0)` again.
5. A voice between left and right is a `Place`.
6. An oscillator that is heard is an `Osc`, so that its edges make no false tones. A slow wave that only moves a setting can be a plain `sin`.
7. A shape that bends the sound (a drive, a fold) runs through an `Oversampler` or a `SoftClip`. The overtones that it adds then do not fold back down as false tones.
8. A dB value that a module works with inside, and that is not a volume knob, can use `10f32.powf(db / 20.0)`: `db_to_gain` is silent at -60 dB, and a threshold at -60 dB is not.
9. Code that two modules need goes into `noot-dsp`, with a test. Code that one module needs stays in the module.

### 6.2 What is in it

The names are in the crate `noot_dsp`: `use noot_dsp::{Filter, LOW, approach};`. A number that a call takes is an `f32`, unless the table says another type.

| Name | What it does |
|---|---|
| `SILENT_DB: f32 = -60.0` | The bottom of a volume control. This and anything below it is silence |
| `db_to_gain(db: f32) -> f32` | A gain for a volume in dB. 0 at `SILENT_DB` and below |
| `CUT_MS: f32 = 4.0` | How long a note that is cut takes to fall silent |
| `PAN_MS: f32 = 5.0` | How long a note takes to move to a new place between the sides |
| `approach(ms: f32, rate: f32) -> f32` | The share of the distance that is left, to cover in one frame, to be all but there after `ms`. It is safe at 0 ms: the level is then there in one frame |
| `semitones(n: f32) -> f32` | The ratio of two pitches that are `n` semitones apart |
| `found::hz_of(note: f32) -> f64` | The frequency of a key: 69 is 440 Hz |
| `found::note_of(hz: f64) -> f32` | The key of a frequency |
| `Place` | Where a voice is between left and right. `Place::default()` is the middle. `move_to(pan)` sets where it goes: -1 to 1. `next(glide) -> [f32; 2]` gives the level of each side for the next frame, where `glide` is `approach(PAN_MS, rate)` |
| `Wave` | `Saw`, `Square`, `Triangle`, `Sine`. `Wave::from_switch(position)` gives the wave of a switch with the positions in this order |
| `Osc` | An oscillator with rounded edges. `next(wave, step) -> f32` gives the next sample, from -1 to 1. `step` is the frequency divided by the sample rate |
| `edge(t, step) -> f32` | The correction that rounds a jump from -1 to 1 at phase 0, for an oscillator that a module writes itself |
| `Shape::new(attack_ms, decay_ms, sustain, release_ms, rate)` | The times of an envelope. Work it out once for a chunk |
| `Envelope` | Attack, decay, sustain, release. `on()` starts the attack from the level that the envelope is at, so a note that is played again does not click. `off()` lets it go, `next(&shape) -> f32` gives the next level from 0 to 1, and `idle()` is true when it has died away. `Envelope::default()` is idle. The attack is a straight line that is there after its time. The decay and the release are curves that are all but there after theirs, and `idle()` turns true after about twice the release time |
| `Filter` | A filter of 12 dB for each octave that stays steady while its cutoff moves. `set(cutoff_hz, resonance, rate)`, with a resonance from 0 to 1. `next(x) -> [f32; 3]` gives the low, the band and the high part at once: index it with `LOW`, `BAND` or `HIGH`. `narrow(cutoff_hz, wide_hz, rate)` makes a narrow band. One `Filter` is one channel: a stereo effect has two. `set` keeps the cutoff under half the sample rate and the resonance in its range, so a module need not. At full resonance a tone at the cutoff is 20 dB louder, and the filter does not ring by itself |
| `Ladder` | A low pass of 24 dB for each octave, which rings by itself at full resonance, and which bends a loud sound a little. `set(cutoff_hz, resonance, rate)` keeps the cutoff in range, `next(x) -> f32`. Take it for the sound of an analog synth, and the `Filter` for everything else |
| `Band` | One band of an equaliser. `low_shelf(hz, db, rate)`, `high_shelf(hz, db, rate)`, `bell(hz, db, octaves, rate)`, `next(x) -> f32`. `lifts(hz, rate)` is for drawing its curve |
| `DelayLine` | The last stretch of a sound. `DelayLine::new(frames)` allocates. `write(x)`, `tap(ago: usize)` where 1 is the newest, `read(ago: f32)` for a place between two frames, `clear()` |
| `Shifter` | Plays a sound back at another pitch as it comes in. `Shifter::new(frames)` allocates. `next(x, ratio) -> f32` |
| `Oversampler` | Runs a shape that bends the sound at four times the sample rate. `Oversampler::new()` allocates. `next(x, \|fast\| shape(fast)) -> f32`. The sound comes out `Oversampler::LATE` frames late: say so in `latency` |
| `SoftClip` | A soft clip that makes few false tones. `next(x, lean) -> f32`, where `lean` makes the two halves of the wave uneven |
| `between(y: [f32; 4], t: f32) -> f32` | The value between `y[1]` and `y[2]`, `t` of the way along, on a smooth curve. For a sample that plays at another speed |
| `Strongest` | Finds the strongest tone in the last tenth of a second of a sound. `Strongest::new(rate)` allocates |
| `PluckedString`, `Bar`, `bowed`, `wind`, `piano`, `voice`, `sing`, `stretch`, `wavetable` | The models of the instruments and the voices. Each belongs to the module with its name |

`Place`, `Osc`, `Envelope`, `Filter`, `Ladder`, `Band` and `SoftClip` are `Copy` and have a `Default`. So a voice can hold them, and an array of voices is made with `[Voice::default(); 8]`.

A filter whose cutoff moves with an envelope does not need new coefficients in every frame. Every 16 frames is enough. Count the frames in the struct, not with the number of the frame in the loop: the loop starts again at every event.

```rust
if self.wait == 0 {
    self.filter.set(cutoff, resonance, self.rate);
}
self.wait = (self.wait + 1) % 16;
```

## 7. Example: an effect

A tremolo: it turns a sound up and down. This is the whole of `crates/dropin-tremolo/src/lib.rs`.

```rust
//! An example of an effect of your own: a tremolo. See docs/WRITING_A_MODULE.md.

use noot_module_api::*;

// The settings, in the order they are listed below. A project keeps them by these numbers.
pub const RATE: usize = 0;
pub const DEPTH: usize = 1;

pub struct Tremolo {
    sample_rate: f32,
    /// How far round it is, from 0 to 1.
    turn: f32,
}

impl Module for Tremolo {
    // The id is what a project remembers the module by. It never changes, and is like no other.
    const DESCRIPTOR: Descriptor = Descriptor::new("example.tremolo", "Tremolo")
        .inputs(&[Port::stereo("in")])
        .outputs(&[Port::stereo("out")])
        .params(&[Param::new("rate", "Hz", 0.1, 20.0, 5.0).exponential(), Param::new("depth", "", 0.0, 1.0, 0.5)]);
    const HELP: Help = Help::new(
        "Turns a sound up and down, over and over.",
        &[Str::new("How many times a second."), Str::new("How far down it goes. All the way up, it goes silent.")],
    );
    const LISTING: Listing = Listing::new(group::MODULATION);

    fn new() -> Self {
        Self { sample_rate: 48_000.0, turn: 0.0 }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.sample_rate = sample_rate as f32;
    }

    // The audio thread runs this. It must not wait for anything, nor ask for memory.
    fn process(&mut self, p: &mut Process) {
        let (input, output) = (p.inputs.port(0), p.outputs.port(0));
        for i in 0..p.frames {
            let down = 0.5 - 0.5 * (self.turn * std::f32::consts::TAU).cos();
            let gain = 1.0 - down * p.params[DEPTH];
            // All of the left side comes first, and then all of the right.
            output[i] = input[i] * gain;
            output[p.frames + i] = input[p.frames + i] * gain;
            self.turn = (self.turn + p.params[RATE] / self.sample_rate).fract();
        }
    }
}

noot_module_api::export!(Tremolo);
```

What to take from it:

- The settings are named by the rules: "rate" in Hz and exponential, "depth" as a share.
- `process` reads the input and writes the output in the layout of a port: all of the left side, then all of the right.
- The state of the module (`turn`) is in the struct, and `process` takes no memory.
- The tremolo has two settings, so it needs no `PARTS` and no line in `SMALL_VIEWS`.

Its tests, the whole of `crates/dropin-tremolo/tests/tremolo.rs`:

```rust
//! What the example effect does, told as tests. Each test plays the module by itself with
//! `noot_module_api::host::play` and looks at the sound.

use noot_module_api::host::play;
use noot_module_api::table;
use noot_tremolo::{DEPTH, RATE, Tremolo};

const SAMPLE_RATE: usize = 48_000;

/// A second of a steady tone through the tremolo, 4 times a second, at this depth: the loudest
/// sample of each hundredth of a second.
fn loudness(depth: f32) -> Vec<f32> {
    let wave = |i: usize| 0.5 * (i as f32 * 1000.0 * std::f32::consts::TAU / SAMPLE_RATE as f32).sin();
    let tone: Vec<f32> = (0..SAMPLE_RATE).map(wave).collect();
    let mut settings = [0.0; 2];
    (settings[RATE], settings[DEPTH]) = (4.0, depth);
    let (left, right) = play(table::<Tremolo>(), SAMPLE_RATE as f64, &settings, &[], &tone, SAMPLE_RATE);
    assert_eq!(left, right, "both sides go up and down together");
    left.chunks(SAMPLE_RATE / 100).map(|part| part.iter().fold(0.0, |top: f32, x| top.max(x.abs()))).collect()
}

#[test]
fn it_turns_the_sound_down_to_nothing_and_up_again_at_full_depth() {
    let loud = loudness(1.0);
    let (least, most) = loud.iter().fold((1.0f32, 0.0f32), |(least, most), x| (least.min(*x), most.max(*x)));
    assert!(least < 0.05 * most, "from {least} to {most}");
    assert!((most - 0.5).abs() < 0.01, "at the top the sound is as loud as it came in: {most}");
}

#[test]
fn it_goes_down_as_many_times_a_second_as_its_rate() {
    let quiet: Vec<bool> = loudness(1.0).iter().map(|x| *x < 0.1).collect();
    let dips = quiet.windows(2).filter(|pair| !pair[0] && pair[1]).count();
    assert_eq!(dips, 4);
}

#[test]
fn it_leaves_the_sound_alone_at_no_depth() {
    let loud = loudness(0.0);
    assert!(loud.iter().all(|x| (x - 0.5).abs() < 0.01), "{loud:?}");
}
```

## 8. Example: a source

A small synth with eight voices. It does everything that a module that is played by notes must do (4.7). This is the whole of `crates/dropin-beep/src/lib.rs`.

```rust
//! An example of a source of your own: a small synth with eight voices. It does everything
//! that a module that is played by notes must do. See docs/WRITING_A_MODULE.md.

use noot_dsp::{CUT_MS, Envelope, Osc, PAN_MS, Place, Shape, Wave, approach, db_to_gain};
use noot_module_api::*;

// The settings, in the order they are listed below. A project keeps them by these numbers.
pub const WAVE: usize = 0;
pub const ATTACK: usize = 1;
pub const DECAY: usize = 2;
pub const SUSTAIN: usize = 3;
pub const RELEASE: usize = 4;
pub const VOLUME: usize = 5;

// The positions of the switch, in the order of `noot_dsp::Wave::from_switch`.
pub const SAW: f32 = 0.0;
pub const SQUARE: f32 = 1.0;
pub const TRIANGLE: f32 = 2.0;
pub const SINE: f32 = 3.0;
const WAVES: [Str; 4] = [Str::new("saw"), Str::new("square"), Str::new("triangle"), Str::new("sine")];

const VOICES: usize = 8;
/// How loud one note at full strength is before the volume. With the volume as it starts,
/// the note peaks at 0.25, so that four notes do not clip.
const LEVEL: f32 = 0.5;
/// How long the volume and the velocity of a note take to get to a new value, in ms, so that
/// a change does not click.
const VOLUME_MS: f32 = 20.0;

#[derive(Clone, Copy, Default)]
struct Voice {
    /// The number of its note. The later events of the note have the same number.
    note: u32,
    /// Its key is down.
    held: bool,
    /// The count of notes when it started: the voice with the lowest count is the oldest.
    started: u64,
    osc: Osc,
    /// The frequency divided by the sample rate.
    step: f32,
    envelope: Envelope,
    /// How hard the note is played now, and where that is going.
    velocity: f32,
    to_velocity: f32,
    /// A cut takes this from 1 down to 0.
    fade: f32,
    cut: bool,
    place: Place,
}

pub struct Beep {
    rate: f32,
    voices: [Voice; VOICES],
    notes: u64,
    /// The volume as it is now. None until the first chunk, so that the first note is not faded in.
    gain: Option<f32>,
}

impl Module for Beep {
    // The id is what a project remembers the module by. It never changes, and is like no other.
    const DESCRIPTOR: Descriptor = Descriptor::new("example.beep", "Beep").outputs(&[Port::stereo("out")]).params(&[
        Param::switch("wave", &WAVES, 0),
        Param::new("attack", "ms", 0.1, 5000.0, 2.0).exponential(),
        Param::new("decay", "ms", 1.0, 10_000.0, 200.0).exponential(),
        Param::new("sustain", "", 0.0, 1.0, 0.7),
        Param::new("release", "ms", 1.0, 10_000.0, 150.0).exponential(),
        Param::new("volume", "dB", -60.0, 6.0, -6.0),
    ]);
    // What the module is for, and one line for each setting, in the order of the settings.
    const HELP: Help = Help::new(
        "A small synth: one wave for each note, with an envelope for its volume. It plays up to eight notes at once.",
        &[
            Str::new("The wave of each note. Saw is bright, square is hollow, triangle is soft and sine is pure."),
            Str::new("How long a note takes to reach full level."),
            Str::new("How long a note takes to fall to its sustain level."),
            Str::new("The level a note holds at while its key is down."),
            Str::new("How long a note takes to die away after its key is let go."),
            Str::new("How loud it is."),
        ],
    );
    const LISTING: Listing = Listing::new(group::SYNTH);
    // The envelope is drawn as a shape, and its four knobs stand under the shape.
    const PARTS: &'static [Part] = &[
        Part::envelope("volume envelope", &[ATTACK as u32, DECAY as u32, SUSTAIN as u32, RELEASE as u32]),
        Part::group("volume envelope", &[ATTACK as u32, DECAY as u32, SUSTAIN as u32, RELEASE as u32]),
    ];
    // A preset sets only what it needs.
    const PRESETS: &'static [Preset] = &[
        Preset::new("Pluck", &[Set::new(DECAY, 150.0), Set::new(SUSTAIN, 0.0), Set::new(RELEASE, 150.0)]),
        Preset::new("Soft pad", &[Set::new(WAVE, TRIANGLE), Set::new(ATTACK, 400.0), Set::new(RELEASE, 800.0)]),
    ];

    fn new() -> Self {
        Self { rate: 48_000.0, voices: [Voice::default(); VOICES], notes: 0, gain: None }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate as f32;
    }

    // The audio thread runs this. It must not wait for anything, nor ask for memory.
    fn process(&mut self, p: &mut Process) {
        let frames = p.frames;
        // All of the left side comes first, and then all of the right.
        let (left, right) = p.outputs.port(0).split_at_mut(frames);
        left.fill(0.0);
        right.fill(0.0);
        // The sound up to an event is made before the event is taken, so that a note starts
        // on its own frame.
        let mut from = 0;
        for e in p.events {
            let to = (e.offset as usize).min(frames);
            self.render(&mut left[from..to], &mut right[from..to], p.params);
            self.event(e);
            from = to;
        }
        self.render(&mut left[from..], &mut right[from..], p.params);

        // The volume glides to where its knob is turned.
        let volume = db_to_gain(p.params[VOLUME]);
        let glide = approach(VOLUME_MS, self.rate);
        let mut gain = self.gain.unwrap_or(volume);
        for (l, r) in left.iter_mut().zip(right) {
            gain += (volume - gain) * glide;
            *l *= gain;
            *r *= gain;
        }
        self.gain = Some(gain);
    }
}

impl Beep {
    fn event(&mut self, e: &Event) {
        // An event is for the note with its number.
        let held = |v: &&mut Voice| v.held && v.note == e.note;
        match e.kind {
            NOTE_ON => {
                self.notes += 1;
                // A free voice, or else the one that has sounded longest.
                let oldest = |v: &&mut Voice| if v.envelope.idle() { 0 } else { v.started };
                let voice = self.voices.iter_mut().min_by_key(oldest).unwrap();
                (voice.note, voice.held, voice.started) = (e.note, true, self.notes);
                // The pitch is in Hz: the program has worked it out from the tuning of the project.
                voice.step = e.pitch as f32 / self.rate;
                (voice.velocity, voice.to_velocity) = (e.velocity, e.velocity);
                (voice.fade, voice.cut) = (1.0, false);
                // A new note starts in the middle between the sides.
                voice.place = Place::default();
                voice.envelope.on();
            }
            NOTE_OFF => self.voices.iter_mut().filter(held).for_each(|v| {
                v.held = false;
                v.envelope.off();
            }),
            // A cut stops the note in a few milliseconds, whatever its release.
            NOTE_CUT => self.voices.iter_mut().filter(|v| v.note == e.note).for_each(|v| v.cut = true),
            NOTE_VOLUME => self.voices.iter_mut().filter(held).for_each(|v| v.to_velocity = e.velocity),
            // -1 is the left only, 0 the middle and 1 the right only.
            NOTE_PAN => self.voices.iter_mut().filter(held).for_each(|v| v.place.move_to(e.velocity)),
            // Every note stops, whatever its number, and nothing rings on for seconds.
            ALL_NOTES_OFF => self.voices.iter_mut().for_each(|v| v.cut = true),
            _ => {}
        }
    }

    /// Adds every sounding voice to the two sides.
    fn render(&mut self, left: &mut [f32], right: &mut [f32], params: &[f32]) {
        let rate = self.rate;
        let wave = Wave::from_switch(params[WAVE]);
        // What does not change from frame to frame is worked out once, before the frames.
        let shape = Shape::new(params[ATTACK], params[DECAY], params[SUSTAIN], params[RELEASE], rate);
        let (cut, pan, swell) = (1.0 / (CUT_MS * 0.001 * rate), approach(PAN_MS, rate), approach(VOLUME_MS, rate));
        for voice in self.voices.iter_mut().filter(|v| !v.envelope.idle()) {
            for (left, right) in left.iter_mut().zip(right.iter_mut()) {
                if voice.cut {
                    voice.fade -= cut;
                }
                if voice.fade <= 0.0 {
                    // A voice that has faded out is free again.
                    (voice.envelope, voice.held) = (Envelope::default(), false);
                    break;
                }
                voice.velocity += (voice.to_velocity - voice.velocity) * swell;
                let level = voice.envelope.next(&shape) * voice.velocity * voice.fade * LEVEL;
                let sound = voice.osc.next(wave, voice.step) * level;
                let sides = voice.place.next(pan);
                *left += sound * sides[0];
                *right += sound * sides[1];
            }
        }
    }
}

noot_module_api::export!(Beep);
```

What to take from it:

- One `pub const` for each setting and for each position of a switch. Tests and presets use them.
- `process` makes the sound up to each event before it takes the event, so a note starts on its own frame.
- A voice is found by the number of its note (`e.note`), never by its pitch.
- The `Shape` and the three `approach` values are worked out once for a chunk, not once for a frame.
- A voice that has died away is skipped (`envelope.idle()`), so a silent synth costs next to nothing.
- `LEVEL` and the start value of "volume" put the peak of one note at 0.25 (4.8, rule 2).
- The volume glides, and it starts at its knob (`gain: None`), so the first note is not faded in.
- The envelope is a drawn part with the group of its knobs under it (4.5, rule 4).

A source with one voice is the same with one `Voice` in place of the array. It acts on an event only if `e.note` is the number of the note that sounds, and a new note takes the voice.

`NOTE_OFF`, `NOTE_VOLUME` and `NOTE_PAN` look for a voice that is `held`, and `NOTE_CUT` does not. The reason is in 5.4: the next note of a track has the number of the note before, which can still be dying away. A cut silences both.

The two examples have a comment on nearly every step, because they teach. A module of the program has comments only where the logic is unclear (`CLAUDE.md`).

Its tests, the whole of `crates/dropin-beep/tests/beep.rs`:

```rust
//! What the example source does, told as tests. Each test plays the module by itself with
//! `noot_module_api::host::play` and looks at the sound.

use noot_beep::*;
use noot_module_api::host::play;
use noot_module_api::*;

const RATE: usize = 48_000;
/// The key that every test plays: the A of 440 Hz.
const KEY: i32 = 69;

/// The settings of a new module, with some of them set to other values.
fn settings(changed: &[(usize, f32)]) -> Vec<f32> {
    let mut settings: Vec<f32> = Beep::DESCRIPTOR.params.as_slice().iter().map(|param| param.default).collect();
    changed.iter().for_each(|(setting, value)| settings[*setting] = *value);
    settings
}

/// An event for the note of a key. The note has the number of its key.
fn event(kind: u32, key: i32, velocity: f32) -> Event {
    let pitch = 440.0 * 2f64.powf((key - 69) as f64 / 12.0);
    Event { offset: 0, kind, note: key as u32, step: key, pitch, velocity }
}

/// The two sides of a second of sound: the key goes down at the start, and `then` comes at 0.2 s.
fn note(changed: &[(usize, f32)], then: &[Event]) -> (Vec<f32>, Vec<f32>) {
    let mut events = vec![(0, event(NOTE_ON, KEY, 1.0))];
    events.extend(then.iter().map(|event| (RATE / 5, *event)));
    play(table::<Beep>(), RATE as f64, &settings(changed), &events, &[], RATE)
}

fn peak(sound: &[f32]) -> f32 {
    sound.iter().fold(0.0, |peak, x| peak.max(x.abs()))
}

#[test]
fn it_is_silent_until_a_note_and_one_note_of_a_new_module_peaks_at_a_quarter() {
    let silence = play(table::<Beep>(), RATE as f64, &settings(&[]), &[], &[], RATE / 10);
    assert_eq!(peak(&silence.0), 0.0);
    // Between 0.2 and 0.5: loud enough to hear, and four notes do not clip.
    let (left, right) = note(&[], &[]);
    assert!((0.2..=0.3).contains(&peak(&left)), "{}", peak(&left));
    assert_eq!(left, right, "a new note is in the middle");
}

#[test]
fn a_held_note_falls_to_its_sustain_level() {
    let full = peak(&note(&[(SUSTAIN, 1.0)], &[]).0[RATE / 2..]);
    let half = peak(&note(&[(SUSTAIN, 0.5)], &[]).0[RATE / 2..]);
    assert!((half / full - 0.5).abs() < 0.02, "{half} of {full}");
}

#[test]
fn a_note_that_is_let_go_is_gone_after_its_release_time() {
    let let_go = [event(NOTE_OFF, KEY, 0.0)];
    let (short, long) = (note(&[(RELEASE, 50.0)], &let_go).0, note(&[(RELEASE, 500.0)], &let_go).0);
    // The key comes up at 0.2 s. At 0.3 s the short release is over and the long one is not.
    assert!(peak(&short[3 * RATE / 10..]) < 0.01 * peak(&short), "{}", peak(&short[3 * RATE / 10..]));
    assert!(peak(&long[3 * RATE / 10..]) > 0.1 * peak(&long), "{}", peak(&long[3 * RATE / 10..]));
}

#[test]
fn a_slow_attack_brings_the_note_in_over_its_time() {
    let slow = note(&[(ATTACK, 400.0)], &[]).0;
    let (early, late) = (peak(&slow[..RATE / 20]), peak(&slow[RATE / 2..]));
    assert!(early < 0.5 * late, "{early} at the start, {late} later");
}

#[test]
fn the_saw_has_an_edge_and_the_sine_has_none() {
    // The biggest step from one frame to the next.
    let edge = |wave: f32| {
        let sound = note(&[(WAVE, wave), (SUSTAIN, 1.0)], &[]).0;
        sound.windows(2).map(|pair| (pair[1] - pair[0]).abs()).fold(0.0, f32::max)
    };
    assert!(edge(SAW) > 5.0 * edge(SINE), "{} {}", edge(SAW), edge(SINE));
}

#[test]
fn the_volume_is_in_db() {
    let (at_0, at_minus_20) = (peak(&note(&[(VOLUME, 0.0)], &[]).0), peak(&note(&[(VOLUME, -20.0)], &[]).0));
    assert!((at_minus_20 / at_0 - 0.1).abs() < 0.005, "20 dB down is a tenth: {at_minus_20} of {at_0}");
}

// ---- What every source does with notes

#[test]
fn a_cut_silences_the_note_in_a_few_milliseconds_whatever_its_release() {
    let cut = note(&[(RELEASE, 5000.0)], &[event(NOTE_CUT, KEY, 0.0)]).0;
    // The cut comes at 0.2 s. There is no click: the sound falls, it does not jump.
    assert!(peak(&cut[RATE / 5 + RATE / 100..]) < 0.001, "{}", peak(&cut[RATE / 5 + RATE / 100..]));
}

#[test]
fn a_pan_moves_the_note_between_the_sides() {
    let (left, right) = note(&[], &[event(NOTE_PAN, KEY, 1.0)]);
    let late = RATE / 2..;
    assert!(peak(&left[late.clone()]) < 0.01 * peak(&right[late.clone()]), "all the way to the right");
}

#[test]
fn a_new_volume_for_a_note_makes_it_as_loud_as_a_note_played_that_hard() {
    let (full, quarter) = (note(&[], &[]).0, note(&[], &[event(NOTE_VOLUME, KEY, 0.25)]).0);
    let late = RATE / 2..;
    assert!((peak(&quarter[late.clone()]) / peak(&full[late.clone()]) - 0.25).abs() < 0.01);
}

#[test]
fn a_stop_for_all_notes_stops_a_note_with_any_number() {
    let stopped = note(&[(RELEASE, 10_000.0)], &[event(ALL_NOTES_OFF, 0, 0.0)]).0;
    assert!(peak(&stopped[RATE / 2..]) < 0.001, "{}", peak(&stopped[RATE / 2..]));
}

#[test]
fn an_event_for_another_note_changes_nothing() {
    let other = [event(NOTE_OFF, KEY + 1, 0.0), event(NOTE_CUT, KEY + 1, 0.0), event(NOTE_PAN, KEY + 1, 1.0)];
    assert_eq!(note(&[], &other), note(&[], &[]));
}

#[test]
fn it_plays_eight_notes_at_once_and_a_ninth_takes_the_voice_of_the_oldest() {
    // The first key stays down. More keys go down after it, and all of those come up at 0.2 s.
    // What still sounds at the end is the first note.
    let the_first_note_at_the_end = |more_keys: i32| {
        let later = KEY + 1..=KEY + more_keys;
        let mut events = vec![(0, event(NOTE_ON, KEY, 1.0))];
        events.extend(later.clone().map(|key| ((key - KEY) as usize * 100, event(NOTE_ON, key, 1.0))));
        events.extend(later.map(|key| (RATE / 5, event(NOTE_OFF, key, 0.0))));
        let sound = play(table::<Beep>(), RATE as f64, &settings(&[(RELEASE, 10.0)]), &events, &[], RATE).0;
        peak(&sound[RATE / 2..])
    };
    assert!(the_first_note_at_the_end(7) > 0.1, "eight notes: the first still sounds");
    assert!(the_first_note_at_the_end(8) < 0.001, "nine notes: the ninth took the voice of the first");
}

#[test]
fn every_preset_is_heard_and_does_not_clip() {
    for preset in Beep::PRESETS {
        let changed: Vec<(usize, f32)> =
            preset.sets.as_slice().iter().map(|set| (set.param as usize, set.value)).collect();
        let loudest = peak(&note(&changed, &[]).0);
        assert!((0.05..1.0).contains(&loudest), "{}: {loudest}", preset.name.as_str());
    }
}
```

## 9. Tests

A test plays the module by itself and looks at the sound. It says in its name what the module does, so that a reader learns the module from its tests. Every setting has a test that shows what it does to the sound. Real sound files are never part of a test: a test makes the sound it needs.

### 9.1 A module inside the program

The tests of all modules are in `crates/noot-modules/tests/modules.rs`. Add the module and its type to the `use` lines at the top: `use noot_modules::{Wobble, wobble};`. The file has a rig, `Play`, and helpers. The sample rate of the rig is 48 000, and the key 69 is the A of 440 Hz. The rig gives the module chunks of 64 frames. A sound is a `Vec<f32>` or a `&[f32]`.

| Call | What it does |
|---|---|
| `Play::new(table::<Wobble>())` | The module as it is when it is new |
| `.set(wobble::RATE, 4.0)` | A setting at another value |
| `.turn(frame, wobble::RATE, 8.0)` | Turns a setting to a new value from the chunk that holds this frame. It can be called several times |
| `.at(frame, event)` | Sends an event at a frame. Give the events in the order of their frames |
| `Play { input: &sound, ..Play::new(table) }` | A sound at both sides of the first input. `right: Some(&sound)` is the right side where it differs. `key: &sound` is the second input |
| `.run(table::<Wobble>(), frames)` | Plays, and gives `(left, right)` of the first output, each a `Vec<f32>` |
| `on(key)`, `off(key)` | A note on at full strength, and its note off. The note has the number of its key |
| `event(kind, note, key, velocity)` | Any other event: `event(NOTE_CUT, 57, 57, 0.0)` |
| `pan(key, to)` | A `NOTE_PAN` for the note of a key |
| `peak(&sound)` | The greatest value, without its sign |
| `loudness(&sound)` | The RMS level |
| `level_at(&sound, hz)` | How loud the part of the sound is that is a steady tone of `hz` |
| `biggest_step(&sound)` | The biggest step from one frame to the next: a click is a big step |
| `tone(hz, level)`, `tone_for(seconds, hz, level)` | A pure tone to put into an effect. `tone` is 0.2 seconds long |
| `passes(table, &play, hz)` | How loud an effect leaves a full-level tone of `hz`: 1 is unchanged. It plays 0.2 seconds with the settings of `play`, and gives the peak of the second half |
| `play.meter.get()` | The most that the first meter read |
| `play.sent.borrow()` | The notes that a note effect sent, each with its frame |

```rust
#[test]
fn the_wobble_turns_the_sound_down_and_up_as_many_times_a_second_as_its_rate() {
    let input = tone_for(1.0, 440.0, 0.5);
    let play = Play { input: &input, ..Play::new(table::<Wobble>()) }.set(wobble::RATE, 4.0).set(wobble::DEPTH, 1.0);
    let (left, _) = play.run(table::<Wobble>(), 48_000);
    let quiet: Vec<bool> = left.chunks(480).map(|part| peak(part) < 0.05).collect();
    assert_eq!(quiet.windows(2).filter(|pair| !pair[0] && pair[1]).count(), 4);
}
```

The tests of the rules find a new module by themselves (part 4). A source that needs no sample is played by `every_source_takes_a_cut_a_pan_a_volume_and_a_stop_for_all_its_notes` and measured by `one_note_of_a_new_source_is_loud_enough_to_hear_and_four_of_them_do_not_clip`. Every module is run by `every_module_plays_at_every_sample_rate_with_its_settings_at_either_end`.

A helper that gives a rig back has the type `Play<'static>`.

Run the tests of the modules with `cargo test --workspace --test modules`.

### 9.2 A module in a file of its own

The tests are in `tests/` of the crate. They play the module with one call:

```rust
pub fn play(
    table: &'static ModuleTable,
    sample_rate: f64,
    params: &[f32],              // a value for each setting
    events: &[(usize, Event)],   // each event with its frame, in the order of the frames
    input: &[f32],               // a sound for both sides of the first input, or &[]
    frames: usize,
) -> (Vec<f32>, Vec<f32>)        // the left and the right side of the first output
```

It is `noot_module_api::host::play`, and the table of a module is `table::<MyModule>()`. The other inputs of the module are silent, its sample slots are empty, and the song is stopped. The tests in parts 7 and 8 use it. It gives the module chunks of 64 frames, and the events of one frame in one chunk, in the order given.

For a source, copy the tests under "What every source does with notes" in part 8. They hold rules 3 to 8 of 4.7. Write tests of your own for the others: a first note that is not faded in, a softer note that is quieter, and a pitch that comes from `e.pitch`. The tests of Beep play it as it is when it is new, because it has no filter. For a synth with a filter, open the filter in every test that measures something else.

What `play` cannot do:

- It holds the settings still for the whole run. So it cannot show that a volume glides when it is turned.
- It has no helpers. Write the few you need in the test file: `peak` in part 8 is one line.
- It does not run the tests of the rules (part 3, the last paragraphs).

Run them with `cargo test -p my-wobble`.

## 10. The checklist

Go through this list before you say that a module is done.

1. The id is new, and it starts with `noot.` only for a module inside the program (1.3).
2. Every setting has a name and a unit from 4.1 and 4.2. A share has the range 0 to 1 and no unit.
3. Every setting has the right control (4.3). A thing that a player holds for a moment is a button.
4. New settings are at the end of the list of a module that a project can hold (4.4).
5. A module with more than twelve settings has groups. The knobs of an envelope are under its shape. The volume is in no group (4.5).
6. A module with more than three knobs inside the program has a line in `SMALL_VIEWS`, and every name in the line is a setting of the module (4.6).
7. A source does all of 4.7, and one note of it peaks between 0.2 and 0.5.
8. An effect with "mix" at 0 gives the sound back as it came in. A new effect is about as loud as what came in.
9. `process` takes no memory, waits for nothing, and never puts out a number that is not a number (5.1).
10. The sound library is used where it has what the module needs (6.1).
11. The help says what the module is for, and has one line for each setting, in plain English (4.9).
12. Every setting has a test that shows what it does to the sound. Every preset has a test that plays it.
13. For a module inside the program: `docs/REFERENCE.md` was written again, the manual and the README name the module, and the panel was drawn and looked at.
14. For a module inside the program: `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace` pass. For a module file: the same three with `-p my-wobble` in place of `--all` and `--workspace`.

## 11. When something goes wrong

- A module that panics is turned off. Its box says "Stopped: it failed", and the music goes on.
- A file that crashes or hangs when it is loaded is not used. Each file is first loaded by another run of the program, so it cannot bring down yours.
- A module that writes to memory that is not its own can bring the program down at any time. Nothing can prevent this, so use only files from people you trust.
- A file made for a later version of the module interface is not used, and neither is one with another major version. Files made for an earlier minor version go on working.
- A file is not used if a setting of it breaks the rules of 5.2, or an effect letter of it breaks the rules of 5.6. The program says why.
- While the program runs, do not copy a new build over a file that it has loaded: this can crash the program. Delete the old file first, and then copy the new one. The new one is used from the next start of the program.
- A test that fails with "a value for each setting" gave `play` a list of another length than the list of settings.
