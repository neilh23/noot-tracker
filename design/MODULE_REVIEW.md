# The reviews of all modules

There were two reviews. Part 1 is the review of 2026-12-24. Part 2 is the review of 2027-01-01. The rules that came out of both are part 4 of `docs/WRITING_A_MODULE.md`.

# Part 1: the review of 2026-12-24

Asked for on 2026-12-24: "can you do a full UX review across modules - look for inconsistencies and ways to improve the experience, as well as bugs. Fix anything that you have a medium or above confidence in; then use the review to write a module style guide that can be linked from the CLAUDE.md for future work."

This part is the review: what was looked at, what was found, what was fixed and what was left. The rules that came out of it were `MODULE_STYLE.md` then. They are part 4 of `docs/WRITING_A_MODULE.md` now.

## 1. What was looked at

The program has 73 kinds of module with 742 settings between them. Four things were done for all of them.

1. **Pictures.** The panel of every kind was drawn in a window 1280 wide and as tall as the panel needs, and every picture was looked at.
2. **A list of every setting.** Its name, unit, range, start value, switch positions and help text. The list was searched for one thing under two names, for one name with two meanings, for capital letters and for missing help.
3. **What every source does when it is played.** A note, a note that is cut, a note with a pan, a note with a new volume, and a stop for all notes. For every effect: how loud it gives a sound back, how long it rings, and whether "mix" at nothing leaves the sound alone.
4. **The box on the floor.** Which ports it has and how they are told apart.

Nobody listened. Every finding here is from a picture, a list or a figure.

## 2. What was found and fixed

"Sure" is how sure the finding is a fault: high, medium or low. Only findings of medium and above were fixed.

### The panel

| # | Where | What | Sure | The fix |
|---|---|---|---|---|
| 1 | Brass | The name of the switch "instrument" was under the switch. Its four positions have long names. Side by side they covered the name | high | A switch whose positions do not fit beside its name shows one position with a button to each side |
| 2 | Drum synth, Piano, Bowed strings, FM synth, EDM Bass, SF2 player | The volume was a knob in the middle of the others. In every other module it is the last | high | The volume is the last knob of every panel, wherever it is in the list of settings |
| 3 | FM synth, Drum synth, Metal drums, Equaliser, EDM Bass, Rave synth, Simple synth, Wavetable synth | One grid of 20 to 60 knobs. A knob was found by reading every name | high | Settings that belong together are under one name (a "group"): one drum, one band, one operator, the oscillators, the filter. Under the name, a knob does not say the name again |
| 4 | Every module with an envelope | The four knobs of an envelope were in the grid, far from the shape that shows them | medium | The knobs of an envelope are under its shape |
| 5 | Delay | Tape, digital, dub, duck and reverse each have a switch and knobs. All switches were in one block and all knobs in another | high | Each has its switch and its knobs together. The row of the switch is the name of the group |
| 6 | Multi-band compressor | The twelve knobs of the three bands were in one grid, and the meters of the bands were over them | medium | The knobs of each band are under the meter of the band |
| 7 | Organ | The nine knobs of the drawbars were among the other settings | medium | They are under the drawbars |
| 8 | Sound card in, LFO, Step sequencer, Sample recorder | Switch positions with capital letters ("Both", "Sine", "Off") where every other switch has small letters | high | Small letters |
| 9 | EDM Bass | "fm ratio" showed "200 %". It is how many times the pitch of the note | high | The unit is "x": "2.0 x" |
| 10 | SF2 player, Feedbacker, Phaser | The units "st" and "oct" where other modules write "semitones" and "octaves" | high | Written out |
| 11 | Multi-band compressor | The meter of the middle band said "middle" and its knobs said "mid" | high | "mid" |
| 12 | Rave synth | The chord "sus4" where the Chord module writes "sus 4" | medium | "sus 4" |

### One name for one thing

The same thing had several names. Each now has one. A project keeps its settings by their place in the list, so a project is not changed by a new name. A saved preset and a saved MIDI setup find a setting by its name: they know the old names (the table `ONCE_CALLED` in `crates/noot-app/src/lib.rs`).

| The thing | It was | It is |
|---|---|---|
| The pitch of the whole module in semitones | "transpose" (SF2 player), "tuning" (Acid synth), "semitones" (Pitch shifter) | "pitch" |
| The same in cents | "tune" (SF2 player), "cents" (Pitch shifter) | "fine" |
| The note that plays a sample as it was recorded | "root" (Sample player, Granular synth) | "root note", as in VocalNoot |
| How fast the vibrato is | "vibrato speed" (Chip synth, VocalNoot, UtaNoot) | "vibrato rate", as every other rate |
| Which of several a module is | "kind" (Filter, Distortion) | "type", as in the Reverb, the Noise source and the Tuned percussion |
| The filter that takes the low end away | "high-pass" (Rave synth) | "low cut", as in the Reverb. Its partner is "high cut" |
| How much the high end is damped | "damp" (Reverb) | "damping" |
| How loud what comes out is, in dB | "level" (Overdrive, Feedbacker) | "volume" |
| How loud a sound must be to open a gate | "level" (Gate, Level gate, the gate of a link) | "threshold", as in the compressors |
| The gain of a band | "low", "low mid" and so on (Equaliser) | "low gain", "low mid gain" and so on, as in the Multi-band compressor |
| A filter that lets the low end through | "low-pass" (EDM Bass) | "low pass", as in the Filter and the Noise source |

### What a module does when it is played

| # | Where | What | Sure | The fix |
|---|---|---|---|---|
| 13 | Sine | A note that was cut died away over the release time: about a second with the release as it starts. A cut note of every other source is silent in a few milliseconds | high | Silent in 4 ms |
| 14 | Sine | The pan of a note did nothing | high | A note has a place between the sides. The next note starts in the middle |
| 15 | Sine | The help text said "a plain sine wave for each note that is held". It plays one note at a time | high | The help text says so |
| 16 | Piano | A new volume for a note that sounds did nothing | high | The note becomes as loud as a key that is struck that hard. It gets there in 20 ms |
| 17 | Organ | The pan of a note did nothing while the speaker turned, and the speaker turns in a new organ. The speaker was given all notes as one sound in the middle | high | The speaker is given every note in full, and is heard where its notes are. With no pan the sound is the same as before, sample for sample (compared for a chord with the speaker slow and fast) |
| 18 | Gate, Compressor, Delay, Ring modulator | The help text said that the key input is "the lower port on the left". It is the upper one, and the smaller | high | "The small port on the left, marked KEY" |
| 19 | Gate, Level gate | The help text of "hold" said "below the level" | high | "Below the threshold" |

### The box on the floor

| # | Where | What | Sure | The fix |
|---|---|---|---|---|
| 20 | Gate, Compressor, Delay, Ring modulator | The second input does another job than the first. It was a small ring with no name. The name came only when the mouse was over it | medium | Its name is beside it: "KEY", "CARRIER". The inputs of a mixer and of a matrix do the same job and are counted from the top: they have no names |

### Tests that now hold these for every module

- `every_source_takes_a_cut_a_pan_a_volume_and_a_stop_for_all_its_notes` (`crates/noot-modules/tests/modules.rs`): every source that plays without a sample. Findings 13, 14, 16 and 17 were not seen before because each module had tests of its own and these four had none, or had them with the speaker off.
- `no_text_in_the_panel_of_any_kind_of_module_lies_partly_under_a_control` (`crates/noot-ui/tests/text_fit.rs`): the check of text that does not fit now finds text that lies partly under something drawn later. Finding 1 was not seen before because the check looked for text over text only.
- `a_setting_is_in_one_group_at_the_most_and_the_volume_of_a_module_is_in_none`, `the_knobs_of_an_envelope_are_a_group_under_its_shape`.
- `every_setting_that_the_app_finds_by_its_name_is_a_setting_of_its_kind_of_module` and `a_setting_that_got_a_new_name_is_known_by_it_and_no_setting_has_its_old_name` (`crates/noot-app/tests/modules.rs`).
- `a_preset_saved_when_a_setting_had_another_name_still_sets_it` and `a_setup_saved_when_a_setting_had_another_name_still_finds_it`.

## 3. What was found and left

| # | Where | What | Why it was left |
|---|---|---|---|
| A | Sine | Its attack and its release are not the time the sound takes. A release of 200 ms is all but silent after about 0.9 s. In every other module a time is how long the change takes | To make it as the others changes the sound of every project that uses a Sine. The user decides: leave it, or make the times true |
| B | All sources | One note at full strength in a new module is not equally loud. Its peak is 0.12 in the Acid synth, 0.25 in the Simple synth, the Piano and the Rave synth, 0.45 in the Drum synth and the Woodwind, and 0.70 in the Brass | Which is right is heard, not measured. The start value of a volume can change without harm to a project, so this can be done at any time |
| C | Distortion, Overdrive, Fuzz | "tone" is a frequency in Hz in the first two and a share in % in the Fuzz | A new unit changes what a saved value means |
| D | Distortion, Overdrive, Feedbacker, EDM Bass | "drive" is in dB in the Distortion and a share in the others | The same |
| E | Plucked string, Tuned percussion, Piano | "ring" is in ms, in times, and a share | Each is what the model of that instrument has |
| F | Plucked string, Tuned percussion | The switch "key up" has its positions in another order: "damps, rings on" and "rings on, damps" | The first position is what a new module does, and that differs. A new order changes what a saved value means |
| G | Sine | Its loudness is "level" in %, where every other source has "volume" in dB | The same. It is also the module that many tests use |
| H | Simple synth, FM synth | "fine 2" is in cents in the one and a share of the ratio in the other | Two things. A better name for the second was not found |
| I | Organ | The nine knobs under the nine drawbars say the same values twice | The knobs are where a modulator, MIDI learn and the mark for the box are found. The sliders have no menu yet |
| J | Piano, Plucked string, Bowed strings | After a cut the body rings for up to 0.2 s (the piano is 29 dB down after 50 ms) | The strings stop at once. The body is what it is |
| K | Distortion | With "mix" at nothing, the first 20 ms of a new module are not the sound as it came in | Low: 20 ms, once |
| L | Simple synth and the other panels with groups | A panel with groups is taller. The panel of the Simple synth no longer fits a window 1080 high without a scroll | The price of finding a knob by its group. The full view (F) has the room |
| M | Sine, every effect | No presets | Presets are sounds to choose by ear. The Drum synth and the Acid synth had none either, and got five each after the review (S6.65 of the plan) |
| N | Drone, Step sequencer | No groups | Left at the review: their own parts (the map, the steps) show the settings that matter most, and the user chose the names and the order of the Drone. The two voices had 17 and 26 settings in one grid: they got groups after the review, under their own parts (S6.65 of the plan). The Drone and the step sequencer got groups on 2026-12-25, when the user asked for them (S6.72). No setting was renamed or moved in the list of settings |

Part 2 put right A, B, C, D, F and a part of N. G was tried and left: see part 2, section 4.

# Part 2: the review of 2027-01-01

Asked for on 2027-01-01: "Can you do a full review of all modules, and write a style guide for new modules based on best practices within the modules - things like consistent naming, controller placement and order, when to use switches, buttons, 2D panel (is that the right name? I can't see it in the glossary), etc; as well as use of library code from Noot. Once that is written, re-review the modules against the style guide, and make any improvements necessary."

Before the work the user was asked: can the review change a setting where the fix changes what a saved value means? The answer: "Yes, no conversion". So the findings that part 1 left for that reason were put right.

## 1. What was looked at

The program has 88 kinds of module with 923 settings between them.

1. **A list of every setting**, written by a throwaway test from the tables of the modules: name, unit, range, start value, curve, switch positions, help text, the parts of the panel, the knobs of the box, the ports, the presets and the effect letters. The list was sorted by name, and every name with more than one unit or more than one meaning was looked at.
2. **The controls.** Which settings are switches, buttons, pads, sliders and shapes, and whether the same job has the same control everywhere.
3. **The panels.** The panel of every kind was drawn 1280 wide, and every picture was looked at.
4. **The loudness of one note** of every source, at five keys, with the module as it is when it is new.
5. **The code.** Every module was searched for a sum that the sound library has: a gain from dB, a ratio from semitones, a frequency from a key, a time constant, a pan, and the times of a cut and of a pan.

Nobody listened. Every finding here is from a list, a picture, a figure or the code.

## 2. What was found and fixed

### One name, one unit

| The thing | It was | It is |
|---|---|---|
| How hard the sound is pushed into a shape | "drive" in dB from 0 to 48 (Distortion, Waveshaper), a share in five other modules | A share everywhere. 100 % is 48 dB |
| From dark to bright | "tone" in Hz (Distortion, Overdrive, and "hat tone" of the Drum synth), a share in the Fuzz | "tone" is a share. The ones in Hz are "high cut" and "hat cutoff" |
| The volume of one of several sounds | "level 1" to "level 4" in dB (Mixer, Splitter), where "level" is a share everywhere else | "volume 1" to "volume 4" |
| From one note to the next | "slide" in ms (Bowed strings, Woodwind, Brass), "glide" in the synths | "glide" |
| The wave of a modulator | "shape" (LFO), "wobble shape" (EDM Bass) | "wave", "wobble wave" |
| The second envelope of the EDM Bass | "env decay", "env sustain" | "filter decay", "filter sustain", as in the Simple synth and the Rave synth |
| How much a notch takes off | "cut" in dB (Notch filter), where "low cut" and "high cut" are frequencies | "depth" |
| How loud the input must be | "wakes at" (Feedbacker) | "threshold" |
| How many copies of a voice play | "unison" (Rave synth), "copies" (EDM Bass) | "copies" |
| A pitch that comes to its note | "slide", "slide time" (Chip synth), "bend", "bend time" in the drums | "bend", "bend time" |
| How fast the motor of the vibraphone turns | "motor speed" | "motor rate", as every other rate |
| How long a gate takes from off to on | "fade" (Level gate) | "smooth", as in the Drawn curve and the MIDI CC |
| A share from 0 to 100 | "width" and "sweep" of the Chip synth, with the unit "%" | Shares from 0 to 1, with no unit |
| So many times | "unison", "stretch" and "ring" of the Piano, with no unit | The unit "x" |
| The order of "key up" | "damps, rings on" in the Plucked string, "rings on, damps" in the Tuned percussion | "rings on, damps" in both. The Tuned percussion was left as it was, because an older project with a Timpani module is read into it |

The old names are in `ONCE_CALLED`, so a saved preset and a saved MIDI setup still find their settings.

### Times and loudness

| # | Where | What | The fix |
|---|---|---|---|
| 1 | Sine | Its attack and its release took 4.6 times as long as they said (part 1, A) | The times are true (`noot_dsp::approach`). The start values are 4.6 times what they were, so a new Sine sounds as before |
| 2 | Acid synth, FM synth, Plucked string | One note of a new module had a peak of 0.12, 0.15 and 0.19: under the rule of 0.2 to 0.5 (part 1, B) | The start volumes are -6, -3 and -10 dB. The peaks are 0.24, 0.21 and 0.23 |
| 3 | Woodwind, Brass | One note of a new module had a peak of 0.50 and 0.78 at the A under middle C | The start volumes are -16 and -20 dB. The peaks are 0.30 and 0.31 |

After the fixes, one note at the A under middle C has a peak from 0.21 to 0.50 in every source. A test holds it: `one_note_of_a_new_source_is_loud_enough_to_hear_and_four_of_them_do_not_clip`.

### Controls

| # | Where | What | The fix |
|---|---|---|---|
| 4 | Tape stop | "stop" was a switch. It is held for a moment while the music plays, as the repeat of the Beat repeat is | A button: `Part::hold("hold to stop", ...)`. The setting is the same switch, so a project is not changed |
| 5 | The example module, `crates/dropin-tremolo` | It broke the rules that it is the example for: "speed" for a rate, and a depth from 0 to 100 | "rate", and a depth that is a share |

### Panels and boxes

| # | Where | What | The fix |
|---|---|---|---|
| 6 | Bowed strings, Woodwind, Brass | All their settings in one grid | Groups: "instrument", "bow" or "breath", "vibrato", "from note to note" |
| 7 | Chip synth | Only the envelope had a group | Groups "wave" and "pitch" |
| 8 | Feedbacker | Its settings after the pad were in one grid | Groups "input and feedback" under the pad, and "voice" |
| 9 | Organ | The three knobs of the percussion were among the others | A group "percussion" |
| 10 | Granular synth | The six knobs of the grains were among the others | A group under the wave of the sample |
| 11 | Drum synth | The switch "kit" stood alone under "SETTINGS", after seven groups | A group "kit", first |
| 12 | Ten modules with more than three knobs | The box showed the first three knobs of the list, which were not the ones a player turns most | Lines in `SMALL_VIEWS`: Woodwind, Brass, Plucked string, Tuned percussion, Rave synth, EDM Bass, Metal drums, Feedbacker, Mixer, Splitter |

### The sound library

| # | Where | What | The fix |
|---|---|---|---|
| 13 | 22 modules and the shared code of the sample players | Each had its own constants for the time of a cut (4 ms) and of a pan (5 ms) | `noot_dsp::CUT_MS` and `noot_dsp::PAN_MS`. A module with another time keeps its own: the Organ, the voices, the Chip synth, the Noise source, the Drone |
| 14 | Sample player, SF2 player, Granular synth | `440 * 2^((note - 69) / 12)` written out | `noot_dsp::found::hz_of` |
| 15 | VocalNoot, UtaNoot, the choir | `2^(n / 12)` written out | `noot_dsp::semitones` |

### Tests that now hold these for every module

- `one_name_has_one_unit_in_every_module`: volume, gain and threshold in dB. Level, mix, resonance, drive, tone and sustain as shares. Cutoff, cut and rate in Hz. Attack, decay, release and glide in ms. Fine in cents.
- `every_unit_is_one_of_the_units_of_the_guide_and_a_switch_that_turns_something_on_starts_with_off`.
- `a_module_with_many_settings_shows_them_in_groups`: no more than twelve settings in no group.
- `one_note_of_a_new_source_is_loud_enough_to_hear_and_four_of_them_do_not_clip`.
- `crates/noot-modules/tests/guide.rs`: the guide shows the example modules as they are built, it names every unit that a module has, and every file, test and library name in it exists.

## 3. What changes for a project that was saved before

A project keeps its settings by their place, so a new name changes nothing. Four fixes change what a saved value means. The user chose this, with no conversion:

| Where | What a saved project does now |
|---|---|
| Distortion, Waveshaper | A saved "drive" of 1 dB or more plays as full drive |
| Chip synth | A saved "width" plays as the widest pulse. A saved "sweep" above nothing plays as the longest |
| Plucked string | A string that damped at key up rings on, and one that rang on damps |
| Sine | A saved attack and a saved release are 4.6 times shorter than they sounded |

The README lists these under "In the source after version 0.0.10".

## 4. What was found and left

| # | Where | What | Why it was left |
|---|---|---|---|
| a | Sine | Its loudness is "level", a share, where every other source has "volume" in dB (part 1, G) | It was changed in a copy of the source, and 136 tests in 23 files failed: the tests of the whole program move this setting. The Sine stays the one exception. The user can ask for the change |
| b | Routing matrix | Its 32 levels are in "%" from 0 to 100, where every other share is 0 to 1 | Its grid shows them as numbers. As shares, every saved grid and every saved slot plays at full level |
| c | Drone | Its times are in beats, and it has a "slide" and a "glide" in beats | Slow by design. The user chose its names |
| d | FM synth | "fine 1" to "fine 4" are shares of one step of the ratio, not cents (part 1, H) | A part of the ratio. A better name was not found |
| e | Acid synth | "envelope" is a share, where other synths have "filter env" in octaves | The one knob of the machine that it is a model of |
| f | AutoNoot | "speed" in ms | The usual word: the retune speed |
| g | Equaliser | "freq" in the names of its bands | Twelve labels in one row |
| h | Clip player | The switch "fit" has "off" last | A new order puts every saved clip out of time |
| i | Lo-fi | "hiss" and "hum" in dB beside "crackle", a share | Each is what it is measured in |
| j | Rave synth, EDM Bass | "sub octave" has other positions in each | Each has the octaves that its sound needs |
| k | Plucked string, Tuned percussion, Piano | "ring" is in ms in the first and in "x" in the others (part 1, E) | Each is what the model has |
| l | Chip synth | "vibrato" in semitones, where the instruments have a share | A chip has an exact depth |
| m | LFO, Step sequencer | "smooth" is a share of a step, where the Drawn curve, the Level gate and the MIDI CC have it in ms | A step has no fixed length in ms |
| n | Ring modulator | Its waves start with "sine", where the waves of a sound have the order "saw, square, triangle, sine" | A new order changes every saved module. The LFO and the EDM Bass keep a rule of their own: a slow wave that moves a setting starts with "sine, triangle" |
| o | Woodwind, Brass | A low note is louder than a high one: 10 dB over four octaves | The models. The start volume puts the middle of the range in the rule |
| p | Gate, Compressor, Multi-band compressor | They work dB out by hand, not with `db_to_gain` | `db_to_gain` is silent at -60 dB, and a threshold at -60 dB is not |
| q | The sample players | They work the ratio of a pitch out in `f64` by hand | `noot_dsp::semitones` is `f32`: too coarse for the place in a long sample |
| r | Reverb, Piano, AutoNoot | Ten to twelve settings with no group | Under the limit of twelve. No grouping was found that is better than none |
| s | Every existing module | No pad was added | A pad is for two settings that make one gesture. None was found that is missing |
| t | Every module with a share | The screen writes a share in percent, and the help calls its ends 0 and 1 | One habit in all the help texts. The guide states it |

## 5. The trial of the guide

The guide was tried on 2027-01-01. Two agents that had not seen the program each wrote a module in a copy of the project. They were told to read the guide, the reference and the glossary, and no source of a module, of the interface or of the sound library.

| The task | What came out |
|---|---|
| A "Sweep filter" inside the program: a low pass that a slow wave moves, with a button that holds the sweep | The module and 8 tests built and passed at the first try. The 734 tests of the modules, the tests of the guide and the reference passed. No source was read |
| A "Bassline" in a file of its own: a bass synth with one voice, a slide effect, a pad and three presets | The module built at the first try. 33 tests passed, and clippy and the release build were clean. No source was read |

Both modules were thrown away: they were the test, not the product.

The two agents listed 59 places where the guide was wrong, silent or pointed two ways. What they found, and what the guide says now:

- **A fault in the code:** clippy failed on the test file of the guide. Put right.
- **What a note number is.** The notes of one track have the same number, and a new note comes after a `NOTE_OFF` for that number at the same frame. The guide did not say so, and a module with one voice that slides depends on it. Part 5.4 has the order of the events now, and 5.6 has how a slide uses it.
- **Steps that did not work as written:** a copied example did not build until its names were changed, the steps of part 2 could not be done in their order, and the form of a line of `SMALL_VIEWS` was not shown.
- **Rules that pointed two ways:** "rate" or "sweep rate", "rate" or "cycle", the order of the waves of a slow wave, which knobs a box shows, what a group shows for a knob with the first word of the group.
- **What the library does:** that the filter keeps its own cutoff in range, that one filter is one channel, how an envelope starts again, which of the two filters to take.
- **What no test holds for a module file:** the tests of the rules go through the modules inside the program. The guide says so now.

Left undone, and said in the guide: `host::play` cannot turn a setting while it plays, it has no helpers to measure a sound, and no call runs the tests of the rules on a module file.
