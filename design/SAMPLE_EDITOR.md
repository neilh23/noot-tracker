# The editor "Sample", with stems

Research and design. The mockups are H01 to H05 in [mockups/index.html](mockups/index.html). The user approved them on 2026-12-30 and answered the questions of section 10. The editor is built in the steps of section 9: the plan (`design/IMPLEMENTATION_PLAN.md`) says how far it is.

Asked for on 2026-12-30:

> Create a new editor - "Sample". This will be accessible by any module that can load a sample, and is able to assign samples to any of these from the editor. It will look like a traditional sample editor, able to cut, paste, normalise, reverse and split samples - when splitting, the parts can be assigned to a new or existing slot in any sample-based module. Please do some research on any other features that would be useful. The last feature of the sample editor, I'd like you to spend some time researching - that is stem separator, this would allow you to load a full song, separate the sounds, and cut them up to be loaded into slots of modules. Look at existing art, see if there are existing projects with compatible licenses we could use within noot instead of re-inventing, think about features that would be useful, for example it should detect the BPM of the input sample and allow you to set the BPM of the song, and I'd like a 'snap' feature that detects beats within the track, and 'snaps' cut points to those parts when editing, potentially have a "detect bars" feature that allows you to automatically split based on 'bars' in the music (simply count the number of beats and partition). [...] Tell me if you don't think the stem separator feature would be acheivable in a useful way, as I am aware it's a complex task.

## 1. The short answer

**The editor.** It can be built, and most of its edits exist. The present sample editor has trim, cut, copy, paste, fades, reverse, normalise, gain, loop points, slice markers and "Extract". The new parts are a tab of its own, a place for a sample that is in no slot (a whole song), a way to send slices to any module, and a grid of beats and bars.

**Tempo, beats, bars.** They can be built without a model. The tempo that such a method finds is right for about two songs in three. For most of the others it is half or double the true tempo. So the editor shows the tempo it found and gives buttons for half and double, a field to type it, and "bar 1 is here". Bars are not detected. They are counted from bar 1, as asked.

**The stem separator.** Three statements:

1. A separator as good as those of Ableton Live, FL Studio or Logic, inside the program with nothing to install: **no**. The reason is the licence of the trained models, not the code. The code of the good separators is free (MIT). Their trained models are not: the author of Demucs says that its model is for research only. A model is also 80 to 300 MB, and the whole program is 40 MB.
2. Stems that are useful for sampling, with files that the user gets once: **probably yes, and it needs a test first**. One older model (Spleeter, four stems) has a licence that its authors state as MIT. Its sound is good enough for chops that sit in a mix. It is not as clean as the separators above, and it has no sound above 11 kHz. The test is whether a runtime written in Rust loads the model and how fast it is. Nobody has published that.
3. Everything around the separation, which is most of what was asked for: **yes, with no risk**. That is: load a whole song, see its stems as lanes, find the tempo, snap to beats, split by bars, send the slices to slots. The stems come from files that another program made, until the test of statement 2 is done.

My advice is section 9: build in four steps, and decide on the model after the test.

## 2. What exists now

- The sample editor opens from a slot of a module, inside the module editor. It edits the sample of that slot and no other.
- Its edits: trim, cut, copy, paste, delete, fade in, fade out (with a length), reverse, normalise, gain, sample rate, bits, reset, loop points with a crossfade.
- It snaps to zero crossings.
- Slice markers: by hand, found from the drum hits with a sensitivity, or evenly. Slices can be picked, and an edit then works on each picked slice by itself.
- "Extract" makes a new slot of the same module for each picked slice.
- Each edit makes a new version of the sample, so every edit can be undone.
- The program loads WAV files only.
- These modules load a sample: sample player (16 slots), beat slicer (16), clip player (8), looper (8), granular synth (1), wavetable synth (1), AutoNoot (1). The long file player plays a file from the disk and holds no sample.

## 3. The design

### 3.1 A tab of its own

- "Sample" is a tab beside Modules, Pattern, Song, Letters, Controllers and Settings.
- The button that opens the present editor from a slot opens the tab with that slot. There is one sample editor, not two.
- The tab keeps what it showed when the user comes back to it.

### 3.2 The list at the left: the bench and the modules

- **The bench** is the place for samples that are in no slot. A whole song is loaded to the bench. A sample on the bench makes no sound in the song.
- Under the bench, the list has every module of the project that loads a sample, with its slots. A free slot is shown as free.
- A click on a row opens that sample in the editor.
- The list is also a target. A drag of the selection from the wave to a slot sends it there.
- A sample on the bench is kept in temporary files, and in the project only if the user says so (see 3.10).

### 3.3 The wave

- The wave of each channel, a ruler, and a strip above it with the whole sample. The strip shows which part is in view. A drag of the strip scrolls, and a drag of its ends zooms.
- The wheel zooms round the pointer. "Fit" shows all. "To selection" shows the selection.
- The ruler is in seconds, or in bars and beats when the sample has a tempo.
- A drag selects. Shift and a click moves the nearer end. A double click selects the slice under the pointer.
- Space plays the selection, or from the cursor when nothing is selected. A switch loops it.
- A line under the wave says the format, the length, the selection in seconds and in bars, and the tempo.

### 3.4 The edits

The edits are those of the present editor: trim, cut, copy, paste, delete, silence, fade in, fade out, reverse, normalise, gain, rate, bits, reset. Two are new:

- **Silence** makes the selection silent and keeps its length.
- **Normalise** also takes away a steady offset of the wave.

They work on the selection, or on each picked slice by itself, as now.

### 3.5 Slice markers and slices

The names stay: a slice marker cuts the sample, and a slice is the stretch between two markers.

- A marker is put in at the cursor, dragged, or deleted. It has its number on a flag.
- "Split" puts in markers in one step:
  - at the hits, with a sensitivity (as now),
  - in N equal slices (as now),
  - at every beat, or every 2 or 4 beats (new),
  - at every bar, or every 2, 4 or 8 bars (new).
- A split works on the selection. With nothing selected it works on the whole sample.
- A split cuts nothing. It only puts in markers. The sound is copied when slices are sent.
- A marker that the user put in or moved by hand stays when the sensitivity is changed.
- The slices are in a list at the right, with a name, a start and a length. A slice can be picked there too.

### 3.6 Send to slots

"Send" is how a selection or a slice gets into a module. It replaces "Extract".

- **What**: the selection, the picked slices, or all slices.
- **From** (only with stems): which lanes. Each lane that is ticked sends its own copy of each slice.
- **To**: a module of the project that loads a sample, or a new module (sample player, beat slicer, clip player, granular synth).
- **Slots**: the slots of that module are drawn as a row of boxes. A free slot is hollow. A slot with a sample has its name. A slot that the send will overwrite is red. The first slot can be chosen. "Only free slots" skips the slots that have a sample.
- **How**, for a beat slicer: "a slot for each slice", or "one slot, with the slices as its slice markers".
- **Fade the ends** (on at first): each slice gets a fade of 2 ms at each end, so that it does not click.
- If more slices are sent than the module has slots, the dialog says how many do not fit. Nothing is sent until that is changed.
- A module with one slot (granular synth, wavetable synth, AutoNoot) takes one slice.
- The names of the new samples say where they are from: "Night drive - drums - bar 17".
- A send is one step of undo. The sample that was cut stays as it was.
- For a beat slicer, a slice that has a tempo takes its length in beats with it. The dialog offers to set "beats" of the slicer, so that "sync to tempo" is right at once.

### 3.7 Tempo, beats and bars

A sample can have a tempo. The grid is drawn from it.

- **Detect** finds the hits, then the tempo, then where the beats are. It runs in the background and can be stopped.
- The tempo is a field that can be typed in. Beside it: **/2**, **x2** and **Tap**.
- **"The selection is N bars"** sets the tempo from the selection. It needs no detection and cannot be wrong by half or double.
- **"Bar 1 here"** makes the beat at the cursor the first beat of bar 1. The bars are counted from there: every fourth beat in 4/4.
- The time signature can be set. At first it is that of the song.
- **The grid is steady or follows the beats.** A steady grid has one tempo and is exact: it is right for music that a machine played. A grid that follows the beats has a line at each beat that was found: it is right for a band, whose tempo moves. Detect chooses "steady" when every beat it found is within 10 ms of a steady grid. The user can change it.
- In a grid that follows the beats, a beat line can be dragged.
- **"Song to this tempo"** sets the tempo of the song to that of the sample.
- Three things are drawn, and they do not look alike:
  - beat lines over the full height, faint. Bar lines are stronger and have the number of the bar on the ruler,
  - hits as short ticks at the top edge only, brighter for a stronger hit,
  - slice markers over the full height, with a numbered flag.

What the method is: a hit is found where the spectrum changes fast. The tempo is the spacing that the hits repeat at most. The beats are found by a search for the row of beats that fits the hits best at that tempo (Ellis 2007, as in librosa, whose licence is ISC). It needs an FFT: the crate `rustfft` (MIT or Apache-2.0). The spectrum analyzer of the visualizers needs the same crate.

How good it is, from published tests of such methods on 661 dance tracks: the tempo is right within 4 % for 57 to 72 tracks in 100. If half, double and a third count as right, it is 86 to 96 in 100. The first beat of a bar is found by such methods in about 4 tracks in 10, which is why the editor does not try.

### 3.8 Snap

One chooser, and one snap at a time: **off, zero crossing, hits, beats, bars, slice markers**.

- The snap is for the ends of a selection, for a slice marker that is dragged, and for where a paste goes.
- Alt held while dragging turns the snap off for that drag.
- With "beats" or "bars", a cut is at a beat line and can click. "Fade the ends" of the send takes the click away.

### 3.9 Stems

A stem is one part of a mix: the drums, the bass, the voice, or the rest.

- **Lanes.** A sample with stems shows a lane for the mix and a lane for each stem. All lanes have one time line: the selection, the grid and the slice markers go through all of them.
- Each lane has **solo** and **mute** for listening, and a tick for "send".
- An edit of time (trim, cut, delete, paste) works on all lanes, so they stay in step. The other edits work on the lanes that are ticked.
- The stems are saved with the sample on the bench.

Where the stems come from. The dialog "Stems" has these ways:

| Way | What it gives | Needs |
|---|---|---|
| **Stem files** | The stems that another program made from the song (Ultimate Vocal Remover, Demucs, a web service, the stems that a label gives out). Each file is a lane. | The files. They must be as long as the sample |
| **Hits and tones** | Two lanes: the hits (drums, plucks) and the tones (chords, bass, voice). It takes the drums out of a loop with a pad under it. It is not a separation into instruments | Nothing. Built in |
| **Centre and sides** | Two lanes of a stereo mix: what is in the middle (often the voice, the kick and the bass together) and what is at the sides | Nothing. Built in |
| **A model file** | Four lanes: drums, bass, voice, the rest | The Spleeter model. The user loads the file, or the program fetches it when the user agrees (see below). Only after the test of section 9, step 4 |
| **Demucs** | Four lanes, cleaner than those of the model file | Demucs, installed on the computer by the user. The dialog offers it only when the program finds it. The program runs it and reads the files back |
| **Stem Fission** (2027-01-02, section 12) | Four lanes, from a model of 2026 | Stem Fission, installed on the computer by the user. The dialog offers it only when the program finds it, with a choice of its small and its large model |

- The two built-in ways are named for what they do. They are not called stem separation.
- A separation works on the selection, or on the whole sample. The selection is the usual case: 16 bars take seconds, a whole song can take minutes.
- It runs in the background, with how far it is, how long it will take, and "Stop". The editor can be used while it runs.
- The dialog says plainly that stems bleed: a little of the other instruments is heard in each.

Fetching the model file (answer 4 of section 10):

- The program fetches a model file only after the user presses "Get the model" and agrees to what the dialog then shows: the address, the size of the file, who serves it, and the licence that its makers state.
- The address must start with "https". The program refuses any other.
- Nothing is fetched when the program starts, in the background, or as a step of something else.
- The file goes to the folder of the program's own data, not into a project. "Stop" ends a fetch, and a file that is not whole is deleted.
- The user can also choose a file that is on the computer already.

### 3.10 Files, size, undo

- **File types.** WAV as now. FLAC and Ogg Vorbis with the crates that the program has (`claxon`, `vorbis_rs`). MP3 with a new crate, if its licence passes the licence check (answer 6).
- **Size in memory.** A song of 4 minutes in stereo is 92 MB in memory at 48 kHz. Each stem is as much again: 460 MB with four stems. The sound of a bench sample is in memory only while the sample is open in the editor.
- **Where a bench sample is kept (answer 2).** In temporary files: a folder of the program in the temporary folder of the system. The project does not hold it, so a project stays small.
- **"Keep in the project".** Each bench sample has this switch. It is off at first. When a project is saved and the bench has samples that are not kept, the program asks: keep them in the project, or save without them. A sample that is kept is saved with the project as FLAC, which loses nothing: about 25 MB for a song of 4 minutes, and as much for each stem. The list shows the size.
- A bench sample that is not kept is gone when the program closes. The question at the save says so.
- "Take off the bench" deletes a sample from the bench, and from the project at the next save.
- **Undo.** Each edit of a sample makes a new version, as now. For a long sample that is too much memory. So an edit of a sample longer than one minute keeps only what it changed: the frames that a cut took out, the selection that a reverse turned round.
- Markers, the tempo, bar 1 and the lanes are data beside the sound. A change of them copies no sound.
- A send copies sound once, into the slots.

## 4. What the research found: other sample editors

Read: the manuals of Renoise, OpenMPT, MilkyTracker, Edison and Slicex (FL Studio), Ableton Live, Bitwig, ReCycle, the Akai MPC, the Roland SP-404 MKII, the Elektron Octatrack, Koala Sampler, Serato Sample, Audacity, and threads of their users.

**Every editor has**: selection, zoom, a strip with the whole sample, play the selection, cut, copy, paste, trim, normalise, reverse, fades, silence, gain, undo. The program has these but the silence.

**Most have**: snap to zero crossings, slice markers by hand, by hits with a sensitivity and in equal parts, slices by a beat grid, slices on the keys, send slices to pads or slots, loop points.

**What their users praise**: slices that can be played the moment the markers are there. One command that makes samples of the slices. A target screen that shows which pads are free and which will be overwritten (SP-404). A tempo that is set by "this is N bars" (ReCycle, Octatrack, Koala).

**What their users complain of**, and what the design does about it:

| Complaint | In this design |
|---|---|
| A detected tempo that cannot be corrected (Serato Sample at first) | A typed tempo, /2, x2, tap, "the selection is N bars" |
| A wrong first beat after detection (Ableton Live) | "Bar 1 here" |
| Hit detection that surprises, and markers that are lost when the sensitivity changes | A marker is added or deleted in one action. Hand-made markers stay |
| A sensitivity that needs a second click to take effect (Renoise) | The markers move as the slider moves, as now |
| A long job with no sign of progress, and a frozen program (Serato, FL Studio) | A separation runs in the background with progress and "Stop" |
| An undo that is too short, so that only a reload brings a sample back | A history for each sample, and "Reset" |
| Low limits on slices (16 on some hardware) | No limit on markers. The limit is the slots of the target, and the dialog shows it |

**Left out**, because the modules do them or because they are another program: a spectral view, drawing the wave with a pencil, noise removal, EQ and reverb in the editor, time stretch in the editor (the beat slicer does it as it plays), key detection, loudness normalise, warp markers for a tempo that moves.

**For a later step**: a pattern that plays the slices in their order, markers dropped by a key while the sample plays, paste that mixes, trim of silence, slices saved as files.

## 5. What the research found: stem separation

### 5.1 The models

The code of nearly every separator is free. The trained model is the problem. Nearly all models are trained on MUSDB18, whose page says that its tracks are for academic purposes only, or on data that the maker does not say.

| Model | Code | Licence of the trained model | Stems | Size | Quality (SDR) | Time for 4 minutes on a CPU |
|---|---|---|---|---|---|---|
| Demucs v4 (htdemucs) | MIT | Not MIT. Its author says: for scientific purposes only | 4 | 84 MB, 166 to 316 MB as ONNX | 9.0 dB | 1.5 to 6 minutes, 1 to 4 GB of memory |
| Spleeter, 4 stems | MIT | MIT, said in the paper of its authors. Their README speaks of the code only, and a question about it has had no answer since 2024 | 4 | 79 to 158 MB as ONNX | 5.9 dB. No sound above 11 kHz (a 16 kHz model exists) | About 13 seconds |
| Open-Unmix (umxhq) | MIT | MIT on its page, but trained on the academic-only data | 4 | 142 MB | 5.4 dB | Fast |
| Open-Unmix (umxl) | MIT | Non-commercial | 4 | 452 MB | 6.3 dB | - |
| BS-RoFormer, Mel-RoFormer, MDX, SCNet (community models) | MIT | No statement, which means no licence | 2 or 4 | 42 to 913 MB | 9 to 11 dB | Too heavy for a laptop, or not stated |

SDR is how clean a stem is, in dB. Higher is better. Ableton, FL Studio and Logic are in the class of 9 dB.

What this means for a program under Apache-2.0 that people make music with, also music that is sold:

- No model of the 9 dB class can come with the program. A download of it by the program at the click of the user is not clean either: the stated purpose is research.
- Spleeter is the one model that can be used with a small risk. Its sound is that of 2019.
- Other programs use Demucs anyway (Ultimate Vocal Remover, StemRoller, a plugin of Intel for Audacity). That is their decision. It does not make the licence clear.

### 5.2 To run a model from Rust, with no Python

| Way | State |
|---|---|
| ONNX Runtime, linked in | Adds 20 to 35 MB. It has no build for the Windows target that the program is built for (MinGW). Not advised |
| ONNX Runtime as a file beside the program, loaded when it is there | A file of 21 MB that the user gets. The build needs nothing new. Works by its documentation, not tested |
| `rten` or `tract` (runtimes in Rust, MIT or Apache-2.0) | A few MB. Nobody has published that they run Spleeter or Demucs. `rten` runs a beat tracking model of 20 million parameters as fast as ONNX Runtime. **This is the test of step 4** |
| A port by hand (the crates `demucs-rs`, `stem-splitter-core`) | Need a GPU stack or the ONNX Runtime binaries. Not for the Windows build |

One more catch: the makers of the models do not serve a file that these runtimes read. Each ONNX file of Spleeter or Demucs is on the account of a third person. So "the user loads a model file" is honest, and "the program downloads the model" would point at a stranger's file.

### 5.3 With no model

| Method | Gives | Honest quality |
|---|---|---|
| Hits and tones (median filter on the spectrum, Fitzgerald 2010) | The hits and the tones | Traces of drums stay in the tones. The attack of a guitar goes to the hits. Fast, about 250 lines |
| Centre and sides | The middle of a stereo mix and its sides | Crude. The voice, the kick and the bass are all in the middle |
| By pan position, by repetition (REPET), by factorisation (NMF) | A voice against a background, or unnamed parts | Watery, with bleed. A test of such methods in 2018 found them far behind the models |

None of these gives what a musician calls a stem. Two of them are useful tools for sampling all the same, and the design has them under their own names.

### 5.4 Other products

- Ableton Live 12.3: the models are in the installer. It separates a time selection too. The result is a group of tracks, and the source is muted. It can take several minutes.
- FL Studio: the model is downloaded at the first use. The program does not answer while it works: the standing complaint.
- Koala Sampler: one tap, each stem to a free pad. The models are a few hundred MB.
- Serato Sample 2: four buttons that mute stems, in real time.
- No tracker has stem separation.
- What they agree on, and what the design takes: separate the selection and not always the whole song. Let the user pick the stems. Put the stems under the source. Keep the result. No product hides that stems bleed.

## 6. Decided in this design without asking

- The names "bench", "lane" and "send". "Slice" and "slice marker" stay.
- The editor is a tab, and the present editor in the module editor goes: the first sentence of the request asks for a new editor that every sample module reaches.
- "Send" replaces "Extract".
- The editor does not stretch a sample. The beat slicer stretches as it plays ("sync to tempo", "speed").
- Bars are counted from "bar 1 here", as asked ("simply count the number of beats and partition").
- "Allow you to set the BPM of the song" is read in both ways: the tempo of the loaded song can be typed, and "Song to this tempo" sets the tempo of the project.
- The beat tracker is written in the program (about 300 lines on `rustfft`). The crate `stratum-dsp` does the same but is young and changed its interface between two versions.
- The built-in splits are not called stems.

## 7. The mockups

| Mockup | Shows |
|---|---|
| H01 | The tab with the sample of a slot: the list, the tools, the wave with a selection and slice markers, the slices |
| H02 | Send: the slices of a loop to the slots of another module, with free slots and slots that will be overwritten |
| H03 | A song on the bench: the tempo that was found, the grid of beats and bars, the hits, snap to bars, split by bars |
| H04 | The stems of the song as lanes, in the dark look: solo, the lanes that are ticked for the send |
| H05 | The dialog "Stems": the ways to get stems, a model file at work, and what each way can and cannot do |

## 8. What is not known

- Whether `rten` or `tract` loads the Spleeter model, and how fast it is in the Windows build. No page says.
- How Spleeter sounds on the music that the user samples. The figures are from tests on pop and rock.
- How well the beat tracker does on music with no drums.
- The size of the history of a long sample in practice.
- Which MP3 crate passes the licence check.
- Quotes and figures in sections 4 and 5 are from pages that were read through a tool on 2026-12-30. Check a figure on its page before it is printed elsewhere.

## 9. The order of work

| Step | What | Size | Risk |
|---|---|---|---|
| 1 | The tab, the list with the bench and the modules, silence, send to any module, FLAC and Ogg files | Large: about the size of the letters | None |
| 2 | Tempo, hits, beats and bars: detect, the grid, snap, split by beats and bars, "bar 1 here", the undo of a long sample | Medium | The beat tracker on music with no drums |
| 3 | Lanes, stems from files, "hits and tones", "centre and sides" | Medium | None |
| 4 | A test of half a day: does `rten` or `tract` run the Spleeter model, how fast, and how does it sound. Then a decision | Small | This is the unknown |
| 5 | If the test is good: "a model file" in the dialog, and the fetch of the model with the consent of the user | Large | Depends on step 4. The fetch needs network code, which the program has none of today: a new crate, whose licence must pass |
| 6 | "Demucs" in the dialog, when the program finds it on the computer | Medium | How Demucs is installed differs from computer to computer |
| - | MP3 files, in step 1 if a crate passes the licence check | Small | The licence |

### Step 1 as it was built (2026-12-30)

Step 1 is built. It differs from the sections above in these points:

- **The list (3.2).** The list shows the slots that have a sample, and for each module how many of its slots are free. It does not show a row for each free slot. A drag of the selection to the row of a module sends it to the first free slot. A drag to the row of a slot replaces the sample of that slot.
- **The tools (3.3, 3.4).** In a narrow window the tools go into more rows. The strip above the wave scrolls. Its ends are not dragged to zoom: the buttons "-", "Fit" and "+" zoom. Since 2027-01-02 the wheel over the wave zooms round the pointer, and the keys = (or +), - and F do what the three buttons do. There is no "To selection".
- **Normalise (3.4).** The steady offset is the mean of the whole channel, and not of the part. A low note in a short slice is then not taken for an offset.
- **Send (3.6).** A slot that the send replaces is marked with the word "replaced", and a new one with "new". A new sample is named "{name} - {number of the slice}", "{name} - selection" or "{name} - slices". A new module is put below the others and has no links. The names with a lane and a bar come with steps 2 and 3.
- **The bench files (3.10).** The temporary files are in the folder `noot-bench` of the temporary folder of the system, one file for each sound, named by its hash. They are deleted when the program closes. After a crash they stay, and the autosaved copy finds them.
- **The question at the save (3.10).** It is asked once for each sample. The answer "save without" holds until the program closes or a new bench sample comes.
- **Not built in step 1:** FLAC for a kept bench sample (it is saved as WAV). The size in the list. "The sound of a bench sample is in memory only while the sample is open": it is in memory while the project is open. A sample that was kept and saved, and is then not kept, stays in the project file until the history is dropped.
- **No new save format.** The bench is a new part of the document that an older program does not read. An older program opens such a project without its bench, and its history starts after the first step that changes the bench.

### Step 2 as it was built (2026-12-30)

Step 2 is built, but for the undo of a long sample. It differs from the sections above in these points:

- **The method (3.7).** The sound is mixed to one channel and thinned to about 11 kHz. A spectrum is made every 6 ms from 46 ms of sound, with the FFT that the program has: the crate `rustfft` is not used. The spectrum is summed in 26 parts that get wider as the pitch goes up, so that a bass drum counts as much as a cymbal. What each part grew by, on a scale of loudness, is the change at that moment. A hit is a peak of the change that stands out of the half second round it.
- **Where a hit is (3.7).** A spectrum says where a hit is to a few hops only. The hit is placed at the millisecond, in the sound of that spectrum, at which the level goes up the most. A beat that is near a hit is placed on it.
- **The tempo (3.7).** It is the spacing at which the changes fit themselves best, from 50 to 210 beats a minute, with half a second as the most likely beat. A beat faster than about 170 beats a minute is found at half its tempo.
- **Steady or not (3.7).** The grid is steady when four beats in five are in one steady row: a beat on a hit within 10 ms of its place, another beat within 26 ms. "Every beat within 10 ms" would be true of no recording. A steady grid gets the nearest whole tempo when the beats are in that row too.
- **The signature (3.7).** It is "Beats in a bar", from 1 to 16.
- **A beat line that is dragged (3.7).** Each beat of a grid that follows the beats has a grip at the foot of the ruler. A drag in the wave still selects.
- **What was found (H03).** The tempo, "steady" or "follows the beats", the beats, the bars, where bar 1 is and the number of hits are at the head of the list of slices. The key to the lines of the mockup is not built.
- **Split (3.5).** The buttons of step 1 stay: "Find slices", "Slice evenly". "Slice by grid" is new, with a stepper: 1 or 2 beats, or 1, 2, 4, 8 or 16 bars. It works on the selection, counted from its start, or on the whole sample. "Find slices" and "Slice evenly" still work on the whole sample, and "Find slices" has its own, older way to find hits.
- **Names (3.6).** A piece that starts on a beat is named by its bar.
- **Not built in step 2:** the lighter undo of a long sample. The keys "B" and "S" of the mockup. ("Detect" on the selection only, the tempo of a sample that "Send" makes, and the lines of a grid that follows the beats before its first beat and after its last, were built later: see "After step 6".)
- **Not tried:** "Detect" on recorded music. The tests make their sounds: drum hits at twelve tempos, a drum loop with a bass drum that is a tone, a mix with a bass line, and a tempo that gets faster.

### Step 3 as it was built (2026-12-30)

Step 3 is built. It differs from the sections above in these points:

- **Lanes (3.9).** The sample itself is the lane "Mix". Each stem is a lane under it, in a colour of its own, with all its channels drawn over each other. The head of a lane has its name, "S", "M" and a tick. A lane that is not heard is faint.
- **Which edits work on which lanes (3.9).** Trim, cut, delete, paste, "Rate" and "Bits" work on all lanes. Each other edit works on the ticked lanes. At first only "Mix" is ticked.
- **S and M (3.9).** With an S, only the lanes with S are heard. With an M on a stem and no S, the other stems are heard together, and "Mix" is not. A switch that is clicked while the sample plays changes what is heard from there on.
- **Stem files (3.9).** One file at a time, with the file list of the program. The stem has the name of the file. The file is fitted to the channels and the rate of the sample, and can be a tenth of a second shorter or longer.
- **Hits and tones (5.3).** The median filter method, with the FFT that the program has. Looks of 46 ms, one every quarter of that, the middle value over 31 looks and 31 pitches, soft shares that add up to 1. Four minutes of stereo sound take 10.9 seconds in a release build. In a test, a held note with bursts of noise comes apart with 0.1 % of the note missing from the tones and 2 % of the bursts missing from the hits.
- **Centre and sides (5.3).** The centre is half the sum of the two sides, on both sides. The sides are what is left of each side. It takes 1.1 seconds for four minutes.
- **The work (3.9).** One piece of work at a time, on another thread, with how far it is, about how long it will still take, and "Stop". Its result is dropped when the sound of the sample changed in the meantime.
- **Send (3.6).** Each piece is taken from each ticked lane, lane after lane. The name of a piece of a stem says the stem.
- **Storage (3.10).** A stem is kept as the sample is: in a temporary file, or in the project when the sample is kept. The question at a save counts the stems. No new save format.
- **Not built in step 3:** the keys S, M and T: in the sample editor they are note keys, which play the module of the sample. The label that says where the stems came from. The list "Send from the lanes". The time that the work will take, before it starts. A new name or a new place for a lane. "Find slices" on a stem. ("Detect" on a stem was built later: see "After step 6".)
- **Not tried:** "Hits and tones" and "Centre and sides" on recorded music. Nothing was listened to.

### Steps 4 to 6 as they were built (2026-12-30)

**Step 4, the test.** The files are the ONNX files of the Spleeter model with 4 stems, from the page named in section 11. Measured on a computer with 16 threads, with Linux:

| | `rten` 0.28 | `tract` 0.23 |
|---|---|---|
| Reads the files as they are | Yes, also those with numbers of 16 bits | Yes, when the number of pieces is left open |
| One net, 12 seconds of sound | 0.07 to 0.09 s | 1.2 s |
| The numbers | The same as `tract` to six places | The same as `rten` to six places |
| Size of a test program | 7 MB | 36 MB |
| Crates that it brings | 15 | about 130 |
| The build for Windows, under Wine | The same numbers, bit for bit, at the same speed | Not tried |

- The decision: `rten`. Its licence is MIT or Apache-2.0, and the licence check passes with it. It adds about 4.5 MB to the program, which is 38 MB with it.
- Memory: 187 MB for one piece of 12 seconds, 1.5 GB for 20 pieces at once. So the program shows a net one piece at a time.
- How it sounds was not judged by ear. It was scored against true stems, on a song of 32 seconds that the program made: the recorded drums of the drum machine, a synth bass, the piano and a sung voice, each at about the same level. SDR, higher is cleaner: drums 11.5 dB, bass 4.9 dB, vocals 3.4 dB, other 2.6 dB. The mean is 5.6 dB. The paper of the model says 5.9 dB for recorded music. With the band up to 11 kHz in place of 16 kHz the figures are the same to 0.1 dB.
- At 48 kHz the figures are 10.7, 4.5, 3.1 and 2.3 dB: the sample goes to 44.1 kHz and back.
- Time in the program: 2.4 s for the song of 32 seconds, 17.3 s for 256 seconds of stereo sound.

**Step 5, the model in the program.**

- **The files.** The four "wide" files with numbers of 16 bits, 78.7 MB together, from a fixed revision of the page. The program knows the blake3 hash of each file and uses no other.
- **The fetch (3.9).** "Get the model..." shows the address, the size, who serves the files and the licence. "Fetch 78.7 MB" then fetches, with the `curl` or the `wget` of the computer, told to speak https only. An address that does not start with "https://" is refused before a program runs. A file is written under a name that ends in ".part", and gets its name when it is whole and is the file that the program knows. "Stop the fetch" ends it. No crate was added for the network.
- **By hand.** "Model files on this computer..." takes the four files from the folder of a file that the user chooses.
- **The work (5.1).** The sound goes to two channels at 44.1 kHz. Looks of 4096 frames, one every 1024, in pieces of 512 looks. Each net says how strong each pitch is in its stem. The share of a stem is its square against the squares of all four. The first three stems are taken out of the mix with their shares. The fourth is what they leave.
- **Where it is.** `crates/noot-app/src/model.rs`. The tests have no model: a stand-in net does one sum, and a stand-in for curl copies files of the computer.

**Step 6, Demucs.**

- The dialog offers "Demucs" when a program named `demucs` is in a folder of PATH.
- The program writes the sample, or the selection, as a WAV file into a folder of its own, runs `demucs -o OUT --float32 --clip-mode none FILE`, and reads each WAV file that Demucs writes as a lane. What Demucs says of how far it is, is shown. "Stop" stops Demucs. The folder is deleted after.
- NootTracker fetches nothing for Demucs. The dialog says that Demucs fetches its own model, and what its makers say about its licence.
- Where it is: `crates/noot-app/src/separator.rs` (`demucs.rs` until 2027-01-02: it runs Stem Fission too now, see section 12). The tests run a stand-in program.
- Tried by hand with Demucs 4.1.0 on Linux, with no graphics card, on the song of 32 seconds: 22 seconds, of which 14 were its start and the fetch of its own model. SDR: drums 17.5 dB, bass 6.9 dB, vocals 0.0 dB, other 0.3 dB. Demucs did not take the sung voice of VocalNoot for a voice: this song is a poor test of the vocals of any model. The stems of Demucs add up to the sample to -32 dB.
- The fetch of step 5 was tried by hand on Linux through the program, with `curl` and with `wget`: 79 MB in 10 seconds, and stems were made with the files that came.

Steps 1 to 3 give the whole way of working that was asked for: load a song, see its tempo and its bars, cut it by bars, send the cuts to slots, with stems from files. Step 5 puts the separation inside.

### After step 6 (2026-12-30)

Four things that steps 2 and 3 left out were built after step 6.

- **The tempo goes with a piece that is sent (3.6).** A piece that has two beats or more of the grid in it gets a grid of its own. Its tempo and its beats in a bar are those of the sample. Its bar 1 is at the first bar line in it, or at its first beat when it has no bar line. A piece of a grid that follows its beats keeps the beats that are in it. Pieces that are joined in one slot keep the tempo when each starts where the one before it ends.
- **How many beats a piece lasts.** A clip player has a setting for each slot, and a send sets it. A beat slicer has one setting for all its slots. A send sets it when every piece that was sent lasts as long, and the status line says so. The number is counted from the grid, to a hundredth of a beat. Without it, a beat slicer works the beats out from the length alone, which is wrong for a loop of three bars, and for a fast tempo.
- **"Detect" on a part (3.7).** With a selection, the tempo and the beats are those of the selection. With one stem ticked alone, they are those of that stem. The hits are still those of the whole sample, so that the snap has all of them. The status line says where the beats are from.
- **Lines outside the beats that were found.** A grid that follows its beats goes on at its tempo before the first beat that was found and after the last. So the snap, "Slice by grid" and the names of pieces work in an intro with no drums, and outside a selection that "Detect" looked at. Only a beat that was found has a grip on the ruler.

## 10. Questions, and the answers of the user (2026-12-30)

1. Is the tab "Sample" to replace the present editor in the module editor, as designed? Or are both to stay?
    ANSWER: replace
2. Is a song on the bench to be saved inside the project (about 25 MB for 4 minutes, and as much for each stem)? The other way is to save only where the file is.
    ANSWER: Save in temporary files, with the option to make permanent in the project when saving.
3. Stems, the model file: is the test of step 4 wanted? If it is good, the program reads a Spleeter file that the user gets. It never has a model inside.
    ANSWER: yes, please test
4. Is the program ever to download a model itself? My advice is no: the program has no network code today, and the files are on accounts of third persons.
    ANSWER: Yes, but issue a warning and require https, never automatically download without user's consent.
5. Is "a command" wanted: the program runs a separator that the user has installed (Demucs, for the best sound) and reads the files back? It is a few days of work and carries no model.
    ANSWER: Both - default to spleeter with user-driven download, but detect if demucs is installed, and offer both if found.
    (How this is read: the program runs Demucs as the user would. It does not fetch the model of Demucs. Demucs fetches its own model the first time it runs.)
6. MP3 files need a new crate. Is that wanted, if its licence passes?
    ANSWER: Yes
7. Is the order of section 9 right, and is step 1 to start?
    ANSWER: Yes

## 11. Sources

Models and licences:
- https://github.com/facebookresearch/demucs and its issue 327 (the licence of the model)
- https://github.com/deezer/spleeter , its paper (paper.md) and its issue 898
- https://sigsep.github.io/datasets/musdb.html
- https://github.com/sigsep/open-unmix-pytorch
- https://github.com/ZFTurbo/Music-Source-Separation-Training (docs/pretrained_models.md)
- https://huggingface.co/Best-Practice/spleeter-4stems-onnx (sizes and speed of an ONNX file of Spleeter)

Runtimes:
- https://github.com/pykeio/ort (the list of builds, dist.tsv)
- https://github.com/robertknight/rten
- https://github.com/sonos/tract
- https://docs.rs/crate/beat-this/0.3.0

Without a model:
- https://www.audiolabs-erlangen.com/resources/aps-w23/papers/2010_FitzGerald_HarmonicPercussiveSep_DAFx.pdf
- https://librosa.org/doc/0.11.0/generated/librosa.decompose.hpss.html
- https://arxiv.org/pdf/1804.06267 (the test of 2018)

Tempo and beats:
- https://librosa.org/doc/0.11.0/generated/librosa.beat.beat_track.html
- https://tempoeval.github.io/tempo_eval_report/giantsteps_tempo.html
- https://docs.rs/crate/stratum-dsp/latest/source/README.md
- https://github.com/CPJKU/beat_this

Products and editors:
- https://www.ableton.com/en/live-manual/12/stem-separation/
- https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/playlist_stemseparation.htm
- https://musicradar.com/news/koala-sampler-split-stems-ios-android
- https://tutorials.renoise.com/sampler-waveform/
- https://wiki.openmpt.org/Manual:_Samples
- https://docs.reasonstudios.com/recycle/setting-slices-and-loops
- https://static.roland.com/manuals/sp-404mk2_reference_v300/eng/62589784.html
- https://www.ableton.com/en/manual/audio-clips-tempo-and-warping/
- https://www.soundonsound.com/techniques/sample-slicing-beatmaking-hardware

Stem Fission (section 12):
- https://github.com/facebookresearch/stem-fission (its README, `pyproject.toml`, and the files `cli.py`, `models.py`, `pipeline.py` and `audio.py`, read on 2027-01-02 at version 1.0.0)
- https://huggingface.co/facebook/stem-fission (the files of the models)

## 12. Stem Fission (2027-01-02)

Asked for on 2027-01-02:

> can you look at Stem Fission (https://github.com/facebookresearch/stem-fission), and how we could you that for splitting stems in the sample editor - would it be possible to use like we are using spleeter at the moment, allowing the user to download a model (choose between large and small)? If not, then we should detect it being installed, and offer as a choice when splitting stems.

### 12.1 What it is

Stem Fission is a separator of Meta, released on 2026-12-23 as version 1.0.0. It makes the four stems vocals, drums, bass and other. What its makers say:

| | Small (`v1-Small`) | Large (`v1-Large`) |
|---|---|---|
| Size of the net | 444 million numbers | 1034 million numbers |
| Files to fetch | 2 files, 1.8 GB | 4 files, 4.1 GB |
| Memory of the graphics card | 4 GB | 7 GB |
| Speed | About 40 times faster than the large one | The best sound that it has |

- Licence: MIT, for the code and for the models. This is new. Section 5.1 found no model of this class with a clear licence.
- It needs Python 3.11 or later and PyTorch 2.11 or later. Its makers say: "A GPU is strongly recommended."
- It is installed with `uv tool install --python 3.12 git+https://github.com/facebookresearch/stem-fission`. That gives a program `stem-fission`.
- `stem-fission song.wav --model v1-Small --output-dir DIR` writes `DIR/song/vocals.wav`, `drums.wav`, `bass.wav` and `other.wav`: 32-bit files, two channels, as long as the song and at its rate. It reads a WAV file with no other program.
- It fetches a model from Hugging Face the first time that it runs with it. PyTorch keeps the files in `~/.cache/torch/hub/checkpoints`.
- It writes no line that says how far the work is. While it fetches, it writes how far the fetch is.

### 12.2 Can it be used as the Spleeter model is? No

The Spleeter model runs inside NootTracker: four files of 20 MB each, which the runtime `rten` reads. The program fetches them when the user says so. For Stem Fission that does not work, for three reasons.

1. **There is no file that a runtime in Rust reads.** The models are files of numbers for PyTorch (`.pt`). They hold the numbers of the net and not the net: the net is the Python code of the project. Its makers give no ONNX file. To run it inside NootTracker, somebody must write the net again in Rust, or turn it into an ONNX file that `rten` can run. Neither is known to work, and each is weeks of work with an unknown end.
2. **It is too heavy for the processor.** The Spleeter model takes about 17 seconds for four minutes of sound. The small model of Stem Fission took 165 seconds for 32 seconds of sound on this computer, with 16 threads and no graphics card (12.4). That is about 20 minutes for a song of four minutes. The large one is about 40 times slower by the word of its makers: hours.
3. **A graphics card needs far more than one file.** To use the card, NootTracker would need the libraries of PyTorch or the like for each kind of card. They are some GB. The program is 30 MB.

So the second way of the request was built: find the installed program, and offer it.

### 12.3 What was built

- The dialog "Stems" offers "Stem Fission" when a program named `stem-fission` is in a folder of PATH. It is looked for when the dialog opens.
- When it is found, it is the way that is chosen when the dialog opens, as the user asked after the first trial: "if stem-fission is installed, that is the selected option when splitting stems". Else the Spleeter model is chosen.
- Under it is the choice of the model: "Small: 1.8 GB" or "Large: 4.1 GB". The dialog starts on the small one. For most computers it is the only one that ends in a useful time.
- The dialog says whether the model is on the computer: it looks for the files of the model in the folder where PyTorch keeps them (`TORCH_HOME`, or `~/.cache/torch`).
- **Before a fetch, the dialog asks.** With a model that is not there, "Make the stems" first shows what Stem Fission will fetch, from where and to where, and its licence. Nothing runs until "Make the stems, and let it fetch 1.8 GB" is pressed. "Not now" leaves it. This keeps the answer to question 4 of section 10: never a download without the consent of the user. NootTracker itself fetches nothing.
- The program writes the sample, or the selection, as a 32-bit WAV file into a folder of its own, runs `stem-fission FILE --model MODEL --output-dir OUT`, and reads each WAV file that it writes as a lane. The folder is deleted after.
- Stem Fission does not say how far it is. The bar shows the time so far. "Stop" stops the program.
- When it fails, the status line has its last line, for example that the graphics card has too little memory.
- Where it is: `crates/noot-app/src/separator.rs`, which runs Demucs too. The choice of the model and the question are in `stems.rs`, the dialog in `crates/noot-ui/src/dialogs.rs`. The tests run a stand-in program: `crates/noot-app/tests/model.rs`.

### 12.4 Tried by hand with the real program

Stem Fission 1.0.0 with PyTorch 2.16, the build for the processor only, installed by `uv` into a throwaway folder. The song is that of section 9: 32 seconds, whose true stems are known.

- The first run fetched the small model: 1.77 GB in about 3.5 minutes. The two files got the names that the dialog looks for.
- The same run through the code of NootTracker, with the model there: 165 seconds, four stems, each as long as the sample. Stem Fission used about 3.5 GB of memory.
- With the large model chosen and not there, the program asked and ran nothing.
- "Stop" after 20 seconds ended Stem Fission, and its folder was gone.

| SDR on this song | drums | bass | vocals | other |
|---|---|---|---|---|
| Spleeter model | 11.5 dB | 4.9 dB | 3.4 dB | 2.6 dB |
| Demucs 4.1.0 | 17.5 dB | 6.9 dB | 0.0 dB | 0.3 dB |
| Stem Fission, small model | 20.9 dB | 12.8 dB | 0.0 dB | 0.8 dB |

- Its drums and its bass are the cleanest of the three. As Demucs, it did not take the sung voice of VocalNoot for a voice, and left it in "other". This song is a poor test of the vocals of any model.
- Its four stems add up to the sample to -41 dB.

Not tried:

- **The large model.** 4.1 GB to fetch, and hours on the processor.
- **A graphics card.** The trial had the PyTorch for the processor only. The card of this computer has 4 GB, which is what the makers name for the small model.
- **Recorded music.** Nobody listened to the stems.
- **Windows.** There `stem-fission.exe` is a small program that starts Python. Whether "Stop" ends Python too was not tried.

### 12.5 Decided without asking

1. The small model is the first choice, though the makers start on the large one.
2. NootTracker gives Stem Fission no setting but the model. It takes its own quality for each model, and the graphics card when it finds one.
3. The model for less reverb in a voice (`dereverb-v1-Large`) is not offered. It is not a stem separator.
4. The dialog does not install Stem Fission. The manual names the command of its makers.
