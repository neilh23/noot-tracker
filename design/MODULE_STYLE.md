# How a module is made: the style guide

The rules that every module keeps, so that a person who knows one module knows them all. They come from the review of all modules of 2026-12-24 (`MODULE_REVIEW.md`). Read this before a module is added or changed. The rules for versions of a module are in `CLAUDE.md` and `MODULE_VERSIONS.md`.

Where a test holds a rule for every module, the rule names the test. A rule with no test is kept by reading this file.

## 1. The names of settings

1. A name is in small letters: "cutoff", "vibrato rate". The panel writes it in capitals by itself.
2. One thing has one name in every module. Before a setting is named, look for the thing in the table below and in `docs/REFERENCE.md`.
3. One name means one thing within a module, and no two settings of a module have the same name.
4. A name is one to three words. The first word is what the setting belongs to, where it belongs to something: "kick pitch", "filter decay", "duck amount". This lets a group show the rest of the name alone (section 4).
5. A name does not say its unit or its kind: "pitch", not "semitones". "release", not "release time".

| The thing | Its name | Unit and range |
|---|---|---|
| How loud what comes out of the module is | volume | dB. A source: -60 to 6. An effect: as far as it needs |
| How loud one part inside the module is | level, or "kick level" | a share (no unit) |
| How much of the changed sound is in what comes out | mix | a share. At 0 the sound is as it came in |
| The pitch of the whole module | pitch | semitones |
| The same, finer | fine | cents |
| The pitch of the second oscillator against the first | pitch 2, fine 2 | semitones, cents |
| The note that plays a sample as it was recorded | root note | note |
| Where a filter is | cutoff | Hz, exponential |
| How much a filter rings | resonance | a share |
| A filter that takes the low end away, in a module that is not a filter | low cut | Hz |
| A filter that takes the high end away, in such a module | high cut | Hz |
| The positions of a filter switch | low pass, band pass, high pass | |
| How loud a sound must be before something happens | threshold | dB |
| The gain of a band | low gain, high gain. Many bands are numbered from low to high: band 4 gain | dB |
| The four times of an envelope | attack, decay, sustain, release | ms, ms, a share, ms |
| How fast something turns or swings | rate, or "vibrato rate" | Hz |
| How far it swings | depth, or the name of the thing: "vibrato" | |
| How long a note takes to get to the pitch of the next | glide | ms |
| Which of several the module is | type | a switch |
| Which wave an oscillator makes | wave | a switch |
| Which input something listens to | listen to (in the Delay: "duck listens to") | a switch: in, key |

A setting that is renamed keeps its place in the list (section 3). Its old name goes into `ONCE_CALLED` in `crates/noot-app/src/lib.rs`, so that saved presets and saved MIDI setups still find it.

Tests: `the_settings_of_every_module_are_named_and_explained_as_the_style_guide_says`, `a_setting_that_got_a_new_name_is_known_by_it_and_no_setting_has_its_old_name`.

## 2. Units and switches

1. The unit of a setting is one of these, written like this: "dB", "Hz", "ms", "beats", "semitones", "cents", "octaves", "note", "x" (so many times), or a word for what is counted ("pieces", "of 8").
2. A setting with no unit and a range from 0 (or from -1) is a share, and is shown in percent. A setting with no unit whose range starts at 1 or more is a count.
3. A unit is written out. Not "st", not "oct".
4. A time is in ms. The program shows it in seconds from one second up, and the panel offers beats in its place. `HELD_IN_BEATS` names the times that a new module holds in beats from the start.
5. A frequency that the ear hears as a pitch is exponential: `.exponential()`.
6. The positions of a switch are in small letters: "off", "on", "low pass". Only a proper name has a capital: "French horn", "Hz".
7. A switch of two that turns something on has "off" first and "on" second.
8. The first position of a switch is not always what a new module does. The start value says that.
9. A switch of up to four short positions shows them side by side. With more, or with positions that do not fit beside the name, the panel shows one position with a button to each side. A module does nothing for this.

How a value is written is in `show_value` (`crates/noot-app/src/lib.rs`). A new unit needs no code there: it is written after the number.

## 3. The order of settings, and what a project keeps

1. A project keeps the settings of a module by their place in the list, not by their names. So a new setting goes at the end of the list, and a setting is never taken out or moved. Until version 1.0.0 a module changes in place, and this rule is what keeps the projects of today playing.
2. The start value of a new setting gives the sound as it was before the setting was there.
3. The order in the list is not the order on the screen. The parts say that (section 4).
4. Four tables of the program find a setting by its name. A module that renames a setting changes them too: `SMALL_VIEWS` (the knobs on a new box), `HELD_IN_BEATS`, `ONCE_CALLED`, and the template of the loop station (`crates/noot-app/src/start.rs`). VocalNoot and UtaNoot are found by name in `crates/noot-app/src/sung.rs`.

Test: `every_setting_that_the_app_finds_by_its_name_is_a_setting_of_its_kind_of_module`.

## 4. The panel

The panel of a module shows its parts first, in the order the module gives them (`const PARTS`), and then every setting that no part shows, under "SETTINGS": the switches, then the knobs, four to a row.

1. **The volume is last.** The panel puts the setting "volume" after every other knob. It is in no group.
2. **A module with more than about twelve settings has groups.** A group (`Part::group(name, &[settings])`) is a name over settings that belong together: one drum of a kit, one band, one operator, "oscillators", "filter". A group is small enough to take in at one look: about two to twelve settings. A setting is in one group at the most.
3. **Under the name of a group a knob does not say the name again.** The panel leaves out the words that the name of the setting and the name of the group both start with: under "kick", "kick pitch" is "PITCH". A setting with the very name of its group keeps it. So name the settings of a group with the name of the group first (rule 1.4).
4. **The knobs of an envelope are under its shape.** After `Part::envelope("volume envelope", ...)` comes `Part::group("volume envelope", ...)` with the same four settings. A group with the name of the part before it has no name of its own. The same holds for a meter and the knobs of what it measures, and for a pad, a text or the overtones of a voice and the settings that go with it (the mouth of VocalNoot).
5. **A switch and the knobs that go with it are one group.** These are the knobs that only work while it is on ("tape" in the Delay), or the knobs of what it chooses ("voice" in UtaNoot). Give the group the name of the switch and put the switch first: the row of the switch is then the name of the group. While such a switch is at a position called "off", the panel draws the knobs of its group grey, and a knob says which switch it waits for when the mouse is over it. So put a knob in the group of an off and on switch only if it does nothing while the switch is off.
6. **The most used settings are in the first group.** A group comes before the settings in no group, so a module with groups puts its main settings in a group too ("repeats" in the Delay).
7. A part that is drawn (an envelope, a pad, the bands, a meter) comes before the group of its knobs. A pad that is the main way to play the module comes first of all.
8. No text lies over other text or under a control, in light and in dark, at any width of the panel.

Tests: `a_setting_is_in_one_group_at_the_most_and_the_volume_of_a_module_is_in_none`, `the_knobs_of_an_envelope_are_a_group_under_its_shape`, `every_part_shows_settings_that_its_module_has`, `no_text_in_the_panel_of_any_kind_of_module_lies_partly_under_a_control`, and the tests of the groups in `crates/noot-ui/tests/full_view.rs`.

## 5. The box on the floor

1. A new box has up to four knobs: the ones a player turns most. Name them in `SMALL_VIEWS`. The volume is the last of them where a source has room for it.
2. The first input is "in" and the first output is "out". Inputs that do the same job are numbered: "in 1", "in 2". The floor draws them in a row from the top.
3. An input that does another job has a name that says the job, and the name does not start with "in": "key", "carrier". The floor writes that name beside the port. The help text of the module says what to link to it, and calls it by that name.
4. A module that needs more than this (the effects loop with its way out and its way back) gets marks of its own on the box: letters and arrows. A name that shows only when the mouse is over a port is not enough.
5. A visualizer has a picture on its box and no knobs. `Part::picture` is the first of its `PARTS`, then one group with its settings, and its list in `SMALL_VIEWS` is empty. It has one input "in" and one output "out", and copies the one to the other. Its settings change the picture only, never the sound. It has no volume knob and no presets. The program draws the picture: the numbers of the settings are in `noot_module_api::picture`, and the drawing is in `crates/noot-ui/src/visual.rs`.
6. A module that has no use for patterns says so in its listing: `Listing::new(group).no_patterns()`. The list of the pattern editor and the lanes of the song editor then leave it out, until it has a pattern. Every visualizer says so. A module that plays notes, or that has an effect letter of its own, must not.

Tests: `an_input_with_a_job_of_its_own_has_its_name_on_the_floor_and_a_numbered_input_has_none`, `every_visualizer_is_left_out_of_the_list_of_patterns_until_it_has_one`.

## 6. What a source does with notes

Every module that is played by notes does all of this, also a module that plays one note at a time.

1. It is silent until its first note. The first note of a new module is not faded in.
2. `NOTE_ON`: the velocity is how hard the note is played. A new note starts in the middle between the sides.
3. `NOTE_OFF`: the note dies away as the module says (its release, its damper).
4. `NOTE_CUT`: the note is silent in a few milliseconds, with no click, whatever the release is. The modules use 4 ms (`CUT_MS`).
5. `NOTE_PAN`: the note moves to its place between the sides in about 5 ms (`noot_dsp::Place`, `PAN_MS`). -1 is the left only and 1 the right only. An effect inside the module that all notes share (the speaker of the organ) keeps the place of its notes.
6. `NOTE_VOLUME`: the note becomes as loud as a note played that hard, smoothly.
7. `ALL_NOTES_OFF`: every note is let go. Nothing sounds two seconds later, however long the release.
8. An event is for the note with its number (`e.note`). A module with one voice acts only if the number is that of the note that sounds.
9. The setting "volume" glides when it is turned (about 20 ms).

Test: `every_source_takes_a_cut_a_pan_a_volume_and_a_stop_for_all_its_notes`. It plays every source that needs no sample. A source that needs a sample or words has these tests of its own.

## 7. Times and loudness

1. A time is how long the change takes: after an attack of 10 ms the sound is all but there (99 %). Use `noot_dsp::approach(ms, rate)` for a level that goes toward a goal. Do not use `1 - exp(-1 / (ms * rate))`: that is 4.6 times slower than it says. (The Sine does, and keeps it for the projects that use it: `MODULE_REVIEW.md`, A.)
2. One note at full strength in a new source has a peak between 0.2 and 0.5. Four notes then do not clip. (Not every module of today keeps this: `MODULE_REVIEW.md`, B.)
3. A new effect gives a sound back about as loud as it came in. An effect that makes a sound louder by its nature (a drive) has a "volume" to bring it back.
4. An effect with "mix" at 0 gives the sound back as it came in.
5. No output is ever not a number, at any sample rate from 44.1 to 96 kHz, with every setting at either end (`every_module_plays_at_every_sample_rate_with_its_settings_at_either_end`).

## 8. Help, presets and the list of modules

1. A module says what it is for (`Help::new(about, ...)`) and has one line for each setting, in the order of the settings. The line says what the setting does to the sound, not what it is called.
2. Help is in plain English: short sentences, simple tenses, one name for one thing, the condition before the command, no idioms. It calls a setting, a port and a switch position by the name on the screen.
3. A preset has a name with a capital first letter ("Electric piano"). It sets only what it needs. Every preset of a source has a test that plays it: it is heard, and it does not clip.
4. A source that makes its sound from many settings comes with presets. An effect needs none.
5. `Listing::new(group::...)` says where the module is in the "Add module" list. A pattern effect of the module uses the shared letter and the shared name where one exists (`effect::shared`).

## 9. Before a new module is done

1. The settings are named by section 1 and have units by section 2.
2. The panel was drawn (`toolkit-check shots DIR noot.<kind> 1280 2200`) and looked at, in light and in dark.
3. `SMALL_VIEWS` has its knobs for the box.
4. A source takes the events of section 6. An effect keeps to 7.3 and 7.4.
5. Every setting has a test that shows what it does to the sound, written so that a reader sees what the setting is for.
6. `docs/REFERENCE.md` is written again (`WRITE_REFERENCE=1`), and the manual has the module in its tour.
