# Versions of a module - design

Date: 2026-12-23. Status: the mechanism is built, and one module (the piano) has two versions
to test it. Every module is in a folder `v1` (the piano in `v1` and `v2`). The rules of section
6 start when version 1.0.0 of the program is released, not before. Section 9 has the five
questions that the design left, with the answers of the user.

## 1. What was asked

In the words of the user (2026-12-23):

- "each directory for modules will have directories - one per version e.g. v1, v2, v3".
- "If a change to an already-released (i.e. the current version that's been tagged) is
  enacted that changes any existing controls or significantly alters the sound, then the
  previous version would be kept intact and the new version created with a new version."
- "When saving songs, the version of each module would be recorded in the save file (default
  to the latest version if no version is saved to allow existing save files)."
- "we should not start doing this until version 1.0.0 has been released".
- "Noot should use the latest version of a module, and there should be an indicator if the
  version in use has a newer version".
- "the way to switch to older versions should be hidden at the bottom of the 'full view' for
  the module, as for most uses you would always want the new one".
- A test of the feature, as an Easter egg: the piano of today becomes version 2. A fake
  version 1 plays `noot.wav` at the pitch of each note, with the code of the sample player,
  and has several knobs that are labelled "noot" and do nothing. The sound is in the
  executable, and compressed if that needs little code.
- `CLAUDE.md` gets the rules for when a new version of a module is made.

## 2. What the program had before

| Fact | Where |
|---|---|
| A module of a project has a kind: a text such as `noot.piano`. The project file names the kind of each module. | `noot_doc::Module::kind` |
| The settings of a module are a list of numbers, in the order of the settings of its kind. | `Module::params` |
| What points at a setting holds the number of the setting: a control link, an automation track, a parameter column or a line of a pattern, a tag, a knob on the box of a group, a controller, a control that MIDI hardware learned, a knob on the box of the module, a setting that is held in beats. | `noot-doc` |
| The program has a table of the kinds that it knows. The engine finds the code of a module by its kind. | `noot_modules::MODULES`, module files, plugins |
| A module of a kind that the program does not have stays in the project and is silent. Its box says "Not here:" and the kind. | `App::missing_kinds` |
| A module that was saved before its kind gained a setting gets the default of that setting. So a new setting at the end of the list was safe before this work. | `noot-app`, `noot-engine` |
| The engine makes a new running module when the kind of a module changes. | `noot-engine/src/compile.rs` |

## 3. The design

### 3.1 A version is a kind of its own

Each version of a module is a module with its own kind. The kind of version N of a module
ends in `.vN`: `noot.piano.v1`. The versions of a module are the kinds that are equal without
that ending. They have one name on the screen ("Piano").

A kind that ends in no number is the version that the module had before its versions were
named. The program gives it the number that no other version has: with `noot.piano.v1` there,
`noot.piano` is version 2. This kind never changes. A later version of the piano is
`noot.piano.v3`.

The program works the versions out from the kinds that it has, each time the kinds change
(`noot-app/src/versions.rs`). There is no list to keep. A module file from another maker gets
versions the same way, by the names of its kinds. A plugin has no versions here: its kind is
the name that its maker gave it.

The save file records the version as part of the kind. Nothing else changed: not the save
format, not the interface between the program and a module, not the engine, not the render.

Two ways were compared:

| | A kind for each version (chosen) | A version number beside the kind |
|---|---|---|
| Save file | No change. `"kind": "noot.piano.v1"` | A new field. The format number goes up. |
| Interface of a module | No change | A new field in the descriptor. Every module file must be built again. |
| Finding a module | By kind, as before | By kind and version: about 100 places in the code look a module up by kind |
| An older program reads a newer file | "Not here: noot.piano.v3", the module stays in the project | The older program ignores the number and loads the wrong version with the wrong settings, unless more is built |
| Presets, favourites, help pages | By kind, as before | By kind and version: more places to change |
| What it costs | The kind of the first version of a module that has versions already has no number | See above |

### 3.2 What "no version saved" means

The user asked: "default to the latest version if no version is saved". The design differs
in one point, which the user accepted (question 2 of section 9).

A file from before the versions names `noot.piano`. It loads the version that this kind is:
the version that the file was made with. Today that is the newest version of every module.
When a module later gets a newer version, an old file still loads the version that it was
made with, and the box of the module shows that a newer one is there. That is the purpose of
the versions: the settings in the file are laid out for the old version, and the song was
made with its sound. If an old file loaded the newest version instead, the song would change,
which is the thing that the versions are there to stop.

### 3.3 Where the versions are in the source

```
crates/noot-modules/src/delay/mod.rs      names the versions, and gives the newest under the
                                          names that the rest of the code uses
crates/noot-modules/src/delay/v1/mod.rs   version 1 (the file that was delay.rs, unchanged)

crates/noot-modules/src/piano/mod.rs
crates/noot-modules/src/piano/v1/mod.rs   version 1, the test
crates/noot-modules/src/piano/v2/mod.rs   version 2 (the file that was piano.rs, unchanged)
```

Every module has such a folder, since the answer to question 3: "May as well move everything
into a v1 folder now so the structure is in place". The files moved with `git mv`, so their
history is kept, and no line of them changed. The move costs nothing at run time. The piano
is the only module with two versions.

Three files stay beside the folders, because more than one module uses them and they are not
modules: `choir.rs`, `pieces.rs` and `sample_voices.rs`. The folder `wind` holds two modules,
the woodwind and the brass, with the player that both use.

### 3.4 What the user sees

- **Only the newest version is offered.** The list of modules to add, the command search
  ("Add module", "Help page"), the browser with its presets, and the reference of the manual
  have the newest version of each module and no other.
- **An older version is marked.** The foot of its box says "Piano v1 of 2" in the accent
  colour, in the place of "Piano". The top of its full view says "Piano, version 1 of 2". The
  newest version has no mark.
- **The way to another version is hidden.** The last row of the full view of a module that
  has more than one version is a small button "Versions". A click opens it: one button for
  each version ("Version 1", "Version 2 (newest)"), with the one in use lit. A module that has
  one version has no such row.
- **A click on a version** makes the module that version. It is one step of the history, so
  one undo takes it back.

### 3.5 What a change of version keeps

| Kept | How |
|---|---|
| The name, the colour, the place, the group, mute, solo, level and pan, the patterns with their notes and effects | Untouched |
| A setting that both versions have | A setting is the same in both when its name, unit, range, curve and switch positions are equal. It keeps its value. |
| What points at such a setting | Control links, automation tracks, parameter columns and lines, tags, knobs on the box of a group and of the module, controllers, learned MIDI controls: each points at the new place of the setting. |
| A link of sound or of notes | By the number of the port, where the other version has a port of that number |
| A sample in a slot | By the number of the slot |

| Not kept | What happens |
|---|---|
| A setting that the other version does not have | The settings of the other version that are not matched start as in a new module. |
| What points at a setting that is gone | It is removed: the link, the track, the column, the line, the tag, the knob. A controller that set other settings too keeps those. |
| A link to a port that is gone, a sample in a slot that is gone | Removed. A sample recorder that recorded into such a slot records into none. |
| The sound that was ringing | The engine starts a new module. |

A frozen module refuses the change, as it refuses every change of its sound: "Unfreeze it
first".

`Edit::use_kind` in `noot-doc` does the work on the project. `App::use_version` in `noot-app`
matches the settings and calls it.

## 4. What follows from keeping old versions

These are the costs. Most of them start at 1.0.0.

1. **Shared code must not change what an old version does.** A version is "intact" only if
   everything that it calls is. The modules share the filters and the other parts of
   `noot-dsp`, the voices of the sample player (`sample_voices.rs`), `pieces.rs`, and the way
   the engine hands notes and settings to a module. From 1.0.0 on, a change of sound in shared
   code needs a new function beside the old one, and the old versions keep the old function.
   This is the largest cost, and a review cannot see it in the diff of one module.
2. **A check that an old version still sounds the same.** Because of point 1, each released
   version needs a test that plays a fixed phrase and compares the result with numbers that
   are kept in the repository. The numbers need a small tolerance, because two machines do
   not give the same last bit. This is not built. It belongs to the work for 1.0.0.
3. **A change of the interface of a module.** When the interface changes, every old version
   must be changed with it. The cost of each such change grows with each kept version.
4. **The size of the program.** Each kept version is code in the executable, and data if it
   has tables. Section 7 has the measured cost of the first piano.
5. **Presets.** The presets that come with a module belong to a version: each version has
   its own list. A preset that the user saved is listed for the kind that it was saved for.
   Presets hold settings by name, so a preset of an old version can be offered for a newer
   one later. That is not built.
6. **Favourites.** A favourite is kept by kind. When a module gets a newer version, the
   favourite of the user points at the old kind, which the list no longer offers. Before the
   first real new version, favourites must be kept by module and not by kind. Not built.
7. **What names a kind in the code.** The start templates, the list of knobs on a new box
   (`SMALL_VIEWS`), the settings that are held in beats (`HELD_IN_BEATS`), the demo songs and
   many tests name a kind. For each of them somebody must decide which version it means when
   a new version is made.
8. **An older program and a newer file.** The older program does not have the newer version.
   It shows "Not here: noot.piano.v3", plays the rest, and keeps the module in the file when
   it saves. Nothing is lost.
9. **Pattern effects.** A pattern holds the letter of an effect. If a version drops an
   effect of its module, the cells with that letter do nothing. A change of version does not
   remove them.
10. **Tests.** The tests of an old version stay for as long as the version stays.
11. **Ports are matched by number.** A version that puts its ports in another order would
    wire a project wrongly after a change of version. The rules count a new order of ports as
    a reason for a new version, and section 8 lists the matching of ports by name as open.

## 5. What "significantly alters the sound" means

The rule needs a line that a person can apply. The line chosen: a listener can hear the
difference in a project that uses the module with its settings unchanged. A change that only
removes a click or a crash that nobody wants does not count. A fix of a fault that can be
heard is a case of its own, because somebody may have built a song around the fault: section
6 says what is done with it.

## 6. The rules

The same rules are in `CLAUDE.md`, in a shorter form.

**Before 1.0.0 is tagged:** change a module in place. Make no new version. The two versions
of the piano only test the feature.

**From 1.0.0 on,** a version that is in a tagged release changes in these ways only. In the
words of the user: "the only changes to existing versions should be new settings whose
default gives the old sound ..., and bug fixes".

- a new setting at the end of the list whose default gives the old sound,
- a fix of a fault,
- what no project holds and no listener hears: a new preset, a help text, a name on the
  screen that is not the name of a setting, speed.

For every other change, make a new version and leave the old one intact. These are the
changes that:

- remove, rename or reorder a setting, a port or a sample slot,
- change the range, the unit, the curve, the default or the switch positions of a setting,
  or what a value of the setting means,
- remove a pattern effect of the module, or change what its number means,
- significantly alter the sound (section 5).

A default counts as a reason because two things take the default: a file from before the
setting was there, and a preset that does not name the setting.

One case is between the two lists: a fix of a fault that a listener can hear in a project
that uses the module. Section 5 counts it as a change of the sound, and the user counts a fix
as a change that an existing version takes. The rule for it: ask the user which it is. The
user has not been asked about this case as such.

A module or a version that is in no tagged release yet changes in place.

**How a new version is made:**

1. Copy the folder of the newest version to the next number: `src/<module>/v2` from
   `src/<module>/v1`. Change only the copy.
2. The kind of the copy is `noot.<module>.v<N>`. The kind of the old version does not
   change, also when it ends in no number.
3. In `src/<module>/mod.rs`, add `pub mod v<N>;` and give that version under the names that
   the rest of the code uses: `pub use v<N>::*;`.
4. Add the new version to `MODULES` in `crates/noot-modules/src/lib.rs`. The old one stays,
   named by its folder: `table::<piano::v1::Piano>()`.
5. For a new version of the woodwind or of the brass, take the other of the two out of the
   copy of the folder `wind`.
6. Search the crates for the old kind, and decide for each place which version it means.
7. The tests of the old version stay. The new version gets its own.

Shared code that an old version uses does not change what that version does.

## 7. The test of the feature: the first piano

The piano of the program is version 2 now. Its kind is still `noot.piano`, so every project
so far loads it as before. Its file moved to `piano/v2/mod.rs` and did not change.

Version 1, `noot.piano.v1`, is the test. It is not listed anywhere. The only way to it is the
row "Versions" at the bottom of the full view of a piano. It plays the sound of `noot.wav`
(in the root of the project) at the pitch of each note, and has eight knobs that are named
"noot" and do nothing. The manual and the README do not name it.

- **Shared code.** The voices of the sample player moved to `sample_voices.rs`, unchanged:
  the start of a note, the events of a note (off, cut, level, pan), and the render with its
  envelope, its loop and its resampling. The sample player and the first piano both use
  them. The tests of the sample player pass as before.
- **The sound in the executable.** `noot.wav` is 63,980 bytes: stereo, 16 bits, 44.1 kHz,
  0.36 seconds. Its two sides differ by at most 6 parts of 32,768, so they are put together.
  `build.rs` of `noot-modules` packs the sound at build time to four bits a frame (IMA ADPCM):
  7,982 bytes with the header. The ratio of signal to noise is 28 dB. The module unpacks the
  sound once, when the first of its kind is made. The code to unpack is 15 lines, and
  `build.rs` uses the same lines to pack. No library was added.
- **The pitch.** The sound has a pitch near 600 Hz. A note of 600 Hz plays the sound at its
  own speed, and every other note plays it faster or slower in proportion.

## 8. What was built, and what is left

Built and checked (2026-12-23):

- The versions, worked out from the kinds: `noot-app/src/versions.rs`.
- The lists that offer only the newest version: the list of modules to add, the command
  search, the browser and its presets, the reference.
- The mark on the box and in the full view, and the row "Versions".
- The change of version, with the settings matched and everything that points at a setting
  moved or removed: `Edit::use_kind`, `App::use_version`.
- The first piano, the shared voices, and the packed sound.
- Tests: `noot-doc/tests/document.rs` (the last five), `noot-app/tests/versions.rs`,
  `noot-ui/tests/versions.rs`, and the section "The first piano" of
  `noot-modules/tests/modules.rs`.

Left for the work on 1.0.0, in the order that I suggest:

1. The check that a released version still sounds the same (point 2 of section 4).
2. Favourites by module (point 6).
3. Ports matched by name at a change of version (point 11).
4. A preset of an older version offered for a newer one (point 5).

The move of every module into a folder `v1` was on this list. It is done (section 3.3).

Small limits of what is built:

- A setting that a new module holds in beats is not held in beats when it is new at a change
  of version. The user can switch it on.
- The words that a singing module sings for each note stay as they are at a change of
  version.

## 9. The questions, and the answers of the user

The user answered on 2026-12-23.

1. **The version is recorded as part of the kind** (`"kind": "noot.piano.v1"`), not as a
   number of its own in the file. Is that acceptable? Answer: "Yes".
2. **A file with no version loads the version that it was made with**, not the newest for
   ever (section 3.2). Is that right? Answer: "Yes".
3. **Only a module that has more than one version has version folders.** Shall every module
   move into a folder `v1` when 1.0.0 is released? Answer: "May as well move everything into
   a v1 folder now so the structure is in place." Done (section 3.3).
4. **The rules of section 6**: are the two lists right? The two points that can be argued
   are "a new setting at the end needs no new version" and "a changed default needs one".
   Answer: "Yes, that's correct - the only changes to existing versions should be new
   settings whose default gives the old sound needs no new version, and bug fixes." Section 6
   and `CLAUDE.md` say so now.
5. **`noot.wav` must be in the repository**, because the build reads it. The repository is
   public. Is the sound yours to publish? Answer: "Yes, it's public domain". The file is in
   the repository.
