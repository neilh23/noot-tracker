# Review of all modules (2026-12-24)

Asked for on 2026-12-24: "can you do a full UX review across modules - look for inconsistencies and ways to improve the experience, as well as bugs. Fix anything that you have a medium or above confidence in; then use the review to write a module style guide that can be linked from the CLAUDE.md for future work."

This file is the review: what was looked at, what was found, what was fixed and what was left. The rules that came out of it are in `MODULE_STYLE.md`.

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
