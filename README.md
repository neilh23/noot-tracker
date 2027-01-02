# noot

<img src="assets/logo.svg" alt="The logo of noot: a penguin that wears headphones" width="160">

A modular music studio with a tracker at its heart. Modules (synths, samplers, effects, modulators) are linked together on a floor, played from tracker patterns, and arranged on a song timeline with a chord track.

![The module editor: modules linked together on the floor. The dashed lines are an LFO that moves three knobs](docs/images/lfo.png)

The project name is NootTracker. The program calls itself noot. It is written in Rust, for Linux, with a first build for Windows.

**To write a module of your own** (a synth, a drum, an effect, a modulator), read [docs/WRITING_A_MODULE.md](docs/WRITING_A_MODULE.md). It is a step-by-step guide with the rules that every module keeps, the module interface, the sound library and two whole examples. It is written for a person and for a coding agent (an LLM): an agent needs no other file of the source to write a module. An agent that is pointed at this repository finds the guide by itself, through [AGENTS.md](AGENTS.md) and through the skill `write-noot-module` in `.claude/skills`.

**This is version 0.0.10.** New since version 0.0.9:

- VST2 plugins are hosted, on Linux and on Windows (pull request 4). The download for Windows hosts 64-bit VST2 plugins. A 32-bit plugin runs in a bridge program, `vst2-bridge32.exe`, which only a build on Windows with the MSVC compiler makes: the two downloads do not have it.
- The filter of the list of modules takes what is typed as soon as the list opens. The note keys play in the program while a plugin window has the keys.
- A visualizer has no lane in the song editor, as it has no row in the list of the pattern editor.
- A kettledrum, a celesta and tubular bells that are played less hard are darker, and not only quieter. A song that has quiet notes on them sounds different from version 0.0.9.

**In the source after version 0.0.10, and not in the two downloads yet:**

- The sample editor has the way to stems at the head of its right column: a filled button "Split into stems" for a sample on the bench. The plain button "Stems" in the rows of tools is gone.
- A sample is loaded out of a zip file. In the file list for a sample, a zip file is a folder that can be clicked into.
- The file list for a sample is the **sample loader** now. A click chooses a file and plays it, and the note keys play it at other pitches. A double click, Enter or "Load" loads it: one click does not load any more. It has bookmarks for folders, and a list of the 12 samples that were loaded last. The design is [design/SAMPLE_LOADING.md](design/SAMPLE_LOADING.md).
- The samples of a **tracker file** (.mod, .s3m, .xm, .it, .mptm) can be loaded. In the sample loader such a file is a folder of its samples. A sample comes with its pitch and its loop. The song of the file is not read.
- The loop of a sample can go **back and forth**: the button "Back and forth" in the sample editor. The Sample player plays it. Module files see it as `sample.back_and_forth`, and the interface of modules is 0.41.
- The dialog "Stems" offers **Stem Fission** when that program is installed, with a choice of its small and its large model. It is then the way that is chosen when the dialog opens.
- The sample editor zooms with the mouse wheel over the wave, and with the keys = (or +), - and F. The keys = and + have a new name in the settings: a command that was given one of them in an older version must be given its key again.
- On Linux, VST3 and VST2 plugins for Windows are modules, 64-bit and 32-bit, if Wine is installed: see [Plugins](#plugins). A build from the source has them only if it is built with the two host programs: see [Plugins for Windows on Linux](#plugins-for-windows-on-linux).
- All modules were reviewed a second time, and their settings were made alike. The rules are in the [guide to write a module](docs/WRITING_A_MODULE.md), and the review is in [design/MODULE_REVIEW.md](design/MODULE_REVIEW.md).
  - New names: "tone" in Hz is "high cut" (Distortion, Overdrive) and "hat cutoff" (Drum synth). "level 1" to "level 4" are "volume 1" to "volume 4" (Mixer, Splitter). "slide" is "glide" (Bowed strings, Woodwind, Brass). "shape" is "wave" (LFO, and the wobble of the EDM Bass). "env decay" and "env sustain" are "filter decay" and "filter sustain" (EDM Bass). "cut" is "depth" (Notch filter). "wakes at" is "threshold" (Feedbacker). "unison" is "copies" (Rave synth). "slide" and "slide time" are "bend" and "bend time" (Chip synth). "motor speed" is "motor rate" (Tuned percussion). "fade" is "smooth" (Level gate). A project is not changed by a new name, and a saved preset or MIDI setup still finds its setting.
  - The Tape stop has a button that is held, as the Beat repeat has. Shift and a click keeps it down.
  - More panels have groups: Bowed strings, Woodwind, Brass, Chip synth, Feedbacker, Organ, Granular synth, and the kit of the Drum synth. More boxes show four chosen knobs.
  - One note of a new module is about equally loud in every source. A new Acid synth, FM synth and Plucked string is louder than it was, and a new Woodwind and Brass is quieter. A module in a saved project keeps its volume.
  - **These changes alter what a saved value means.** A project from version 0.0.10 or before that uses one of these settings sounds different until the setting is set again:
    - Distortion and Waveshaper: "drive" is a share, from 0 to 100 %, where it was 0 to 48 dB. 100 % is 48 dB. A saved drive of 1 dB or more plays as full drive.
    - Chip synth: "width" and "sweep" are shares. A saved width plays as the widest pulse, and a saved sweep above nothing as the longest.
    - Plucked string: the switch "key up" has its positions in the order of the Tuned percussion, "rings on" and then "damps". A saved string that damped rings on, and one that rang on damps.
    - Sine: the attack and the release are the times that they say. They were about 4.6 times longer. A new Sine sounds as before: its attack and its release start at 18 ms and 552 ms.

Version 0.0.10 opens the projects of versions 0.0.1 to 0.0.9. The save format did not change. Version 0.0.9 opens a project that version 0.0.10 saved. It plays a quiet note of a kettledrum, a celesta or tubular bells as bright as it did. It leaves a VST2 plugin out, with the sound that goes through it, and says so. Until release 1.0.0, we cannot promise that the modules stay as they are. A module can change from one version to the next, and such a change can break a song that was made with an older version: it can sound different, or not play as it did. From 1.0.0 on, a module that changes in such a way is to keep its older version beside the new one. The way to do that is built: [design/MODULE_VERSIONS.md](design/MODULE_VERSIONS.md).

| To read | What it is |
|---|---|
| [docs/MANUAL.md](docs/MANUAL.md) | The manual: how to use the program, by subject, with pictures |
| [docs/TOUR.md](docs/TOUR.md) | A tour of everything, step by step |
| [docs/REFERENCE.md](docs/REFERENCE.md) | Every module with its settings, every effect, every command and key. Written by the program |
| [GLOSSARY.md](GLOSSARY.md) | Short meanings of the words that noot uses for its parts: module, track, lane, block, slot and the rest |
| [docs/WRITING_A_MODULE.md](docs/WRITING_A_MODULE.md) | How to write a module, step by step, with the rules that every module keeps. For a person and for a coding agent |
| [REQUIREMENTS.md](REQUIREMENTS.md) | What the program must do |
| [design/](design/README.md) | How it is built, and the screen mockups |
| [design/IMPLEMENTATION_PLAN.md](design/IMPLEMENTATION_PLAN.md) | What is built so far, package by package, with the limits of each |

## What it looks like

**Patterns.** A tracker grid for each module: notes, volume, up to four effects on a note, letter columns that move any setting, variations that follow their original, and chords that patterns follow.

![The pattern editor](docs/images/pattern.png)

**The song.** Lanes of blocks, with a chord track and keys. A block can play a pattern in another metre than the song, or fitted to another length. An automation track moves one setting along the whole song.

![The song editor](docs/images/song.png)

**Voices.** VocalNoot sings the words you type, with a voice that is worked out and not recorded. UtaNoot sings with a UTAU voice bank. AutoNoot tunes a recording of a voice.

![VocalNoot, with the words of a slot and how they will be sung](docs/images/vocal.png)

**Playing live.** A desk of controllers of your own, MIDI learn, a launcher for patterns, a looper, and a lock for the stage.

![The controller editor](docs/images/controllers.png)

**Samples.** A browser, a sample editor with slices, a beat slicer, a granular synth, a clip player that keeps loops in time, and a recorder that puts what it hears into a sample slot.

![The sample editor](docs/images/sample-editor.png)

**Drones.** A drone that is held for a long time and changes slowly, for dark ambient music and uneasy film music. It is steered by a place on a map, and it moves about in the map by itself. Its times are in beats, and its rates go down to a thousandth of one Hz.

![The Drone: its map, its tones as they sound, and its ruler of rates](docs/images/drone.png)

There is a dark look too.

![The pattern editor in the dark look](docs/images/dark.png)

## Status

Version 0.0.10. Work in progress, and usable: a song can be written, recorded and rendered with the modules that come with the program. Stages 0 to 5 of the [plan](design/IMPLEMENTATION_PLAN.md) are done, and most of Stage 6. What is not done, and the limits of what is, are under [What is still to do](#what-is-still-to-do).

Two things to know before you start:

- It hosts CLAP, LV2, VST2, VST3 and LADSPA plugins on Linux. With Wine it also hosts VST3 and VST2 plugins for Windows there. Few real plugins were tried: see the limits below.
- Of the plugins, the program for Windows hosts VST3 and VST2.
- The program for Windows hosts a 32-bit VST2 plugin through `vst2-bridge32.exe`, which a build on Windows with the MSVC compiler puts beside the program: keep them together. Such a plugin has a window of its own, which cannot be docked. The program for Linux does not use that bridge. Wine runs every plugin for Windows there, 32-bit or 64-bit.

## Download

The program, already built, as one file for each system:

| System | File | Size |
|---|---|---|
| Linux, x86-64 | [noot-linux-x86_64.tar.xz](downloads/noot-linux-x86_64.tar.xz?raw=true) | 9.8 MB |
| Windows, x86-64 | [noot-windows-x86_64.zip](downloads/noot-windows-x86_64.zip?raw=true) | 11.5 MB |

Unpack the file and start the program that is in it. Nothing is installed. Beside the program are a short note, the licence, and the licences of what is inside the program from others.

- **Linux:** `tar xf noot-linux-x86_64.tar.xz`, then `noot-linux-x86_64/noottracker`. The program needs glibc 2.35 or newer (Ubuntu 22.04, Debian 12 and later), the ALSA library, and a graphics card with a Vulkan or OpenGL driver.
- **Windows:** unpack the zip file and start `noottracker.exe`. Of the plugins it hosts VST3 and 64-bit VST2. With no folder named, it keeps its settings in a folder `noot` in the folder it is started from.
- Both were built on 2026-12-31 from the source with the tag `0.0.10`, and each says `0.0.10` with `--version`. A later change to the source is not in them until they are made again: see [Passing it on](#passing-it-on).
- The two files were unpacked and tried on the machine that built them. Each prints its version and its help, and opens its window for four seconds with no error. Each renders fourteen songs.
  - Two songs are new with this version: one note of a kettledrum at full volume, and the same note at a quarter of it. The loud note renders to the same file as with version 0.0.9. The quiet note is darker: next to the note itself, it has 6.1 dB less of the fifth than the loud note has, 10.8 dB less of the octave and 18.1 dB less of the twelfth. With version 0.0.9 it had 0.8 dB, 1.9 dB and 5.3 dB less.
  - Twelve are the songs of the trials of versions 0.0.9 and 0.0.8: an equaliser, a roll, a reverb with an oscilloscope, an effects loop and a beat slicer. The release build of version 0.0.10 renders them to the same files as version 0.0.9.
  - The Linux program renders all fourteen to the same files as the release build. The Windows program renders twelve to the same files. Its two stretched renders differ from those in 2 samples of 192,440, each by 1 step of 24 bits (138 dB under full level): too little to hear. The cause was not looked for.
  - VST2: each program lists the VST2 plugin of the tests of this project, a gain that is built for its system, and renders a song in which a synth plays through it. The Linux render is the same file as that of the release build. The Windows render differs from it in 1 sample of 832,626, by 1 step of 24 bits. No other plugin was tried with these two files, and no 32-bit plugin.
  - Nobody listened to the renders: they were measured. The Windows program of this version was tried under Wine. Version 0.0.5 was also tried on a Windows machine. Nobody tried the Linux file on another machine yet.

## What works

### Module editor

- Add, link, mute, solo and bypass modules.
- A link has a volume, a pan, a gate, and a limiter or a compressor (with makeup gain).
- A note link lets one module play another.
- A control link goes from a modulator to any knob. Drag from the port of a modulator onto a knob, or right click a knob and choose "Add an LFO here". The panel of a modulator lists what it moves.
- Right click a source and choose "Add an arpeggiator".
- Modules can be put into groups, and groups into other groups. A group can be saved for other projects.
- A group is one box unless it or something in it is selected. It can be kept open (double click), and it moves as one thing.
- A group is played as one module. It has patterns of its own, and its panel says whose patterns each module in it plays. Any module can play the patterns of another. The patterns of the modules in a group can be put together into patterns of the group.
- A group has level, pan, mute, solo and bypass, like a module.
- A group has one output of its own: a connector on the right side of its frame. The modules in it are linked to each other and to that connector. Only the connector is linked to what is outside.
- A mixer view.
- A full view of a module (double click), with the parts that suit the module:
  - envelopes with corners that are dragged
  - the bands of an equaliser as sliders, with the curve they add up to
  - what a modulator puts out as it moves
  - a meter
  - the arrangement of an FM synth
  - the lines of words of a VocalNoot with how each will be sung, its mouth as a dot that is dragged, and its overtones
- Settings that belong together are under one name in the panel of a module: the knobs of one drum, of one band, of one operator, and the knobs of an envelope under its shape. The volume of a module is its last knob.
- An input of a module that does another job than the first has its name beside it on the box: "KEY", "CARRIER".
- The box of a visualizer has a picture of its sound in the place of knobs. Its bottom right corner is dragged to make it larger or smaller, and the project keeps the size.
- Presets that come with a module, chosen in its full view.
- Versions of a module. A module can be kept as it was beside a newer version of itself, so that an old song plays as before. The lists offer the newest version. A project keeps the version of each module, the box of an older version says so, and "Versions" at the bottom of the full view changes the version.
- A help page for each module.
- The list for adding a module, and the browser, show the modules in groups by what they do.

### Modules

The [reference](docs/REFERENCE.md#modules) has every module with all its settings.

| Group | Modules |
|---|---|
| Synths | Simple synth. Plucked string and tuned percussion (both worked out from models, not recordings: the tuned percussion is a marimba, a xylophone, a vibraphone, a glockenspiel, a celesta, tubular bells, timpani, which are kettledrums from a model of the skin, with a sub-bass, or a steelpan, whose notes bloom after the stroke. With "roll" on, each note of any type is a roll, with an envelope of its own). Piano (a grand piano worked out from a model: hammers, two or three strings to a key, a board, dampers and a pedal). Bowed strings (a violin, a viola, a cello or a double bass, worked out from a model: a bow that grips a string and lets it slip, the body of each instrument, vibrato, slides and plucked notes). Woodwind (a flute, a piccolo, an oboe, a cor anglais, a clarinet, a bass clarinet or a bassoon) and brass (a trumpet, a French horn, a trombone or a tuba): both from the overtones that were measured for each instrument at each loudness, with a tongue, air, vibrato and slurs. Drone (a sound that is held and changes slowly: eight tones to a note, each two sines a little apart, steered by a place on a map of tension and light, with unrest and grit, times in beats and rates from 0.001 Hz). Rave synth (the stabs and hoovers of rave records: one key plays a chord of saws, pulses and subs, a switch makes the chord a recording that other keys play faster or slower with the rate and the bits of an early sampler, and a pad has the filter and the pitch bend). EDM Bass (one bass note at a time, two octaves under its key, for the wobbles of dubstep, bass drops and the bounce basses of hard dance records: saws, squares and an FM tone through a low-pass, a band-pass or a vowel filter that a wobble opens in time with the song, a drive, a clean sub that goes round both, a pitch that falls to its note, and presets from a wobble to a donk). Acid synth (a bass synth with slide and accent on a note). FM synth (four operators in eight arrangements). Wavetable synth (a tone read from a table of wave shapes, with a position that moves through the table). Organ (nine drawbars, a click, percussion and a turning speaker). Chip synth (pulse, triangle and noise, with a fast arpeggio). Noise source (white, pink and crackle, through a filter). Sine |
| Drums | Drum machine (five kits of recorded drums on the notes of the drum synth: three drum machines that work their sounds out, an early rhythm box and a kit of real drums with soft and hard hits. Every sound is in the public domain. Each piece has a pitch, a decay and a level, and the notes from C-5 up play the second set of a kit). Drum synth (kick, snare, two hats, clap, three toms, rimshot and cowbell, with five kits). Metal drums (a kit of twelve pieces of metal that are hit, each worked out from a model of how it rings: a barrel, a bar, a lid, a chain, a can, three pipes, a plate with its tick, an anvil and a sheet, with a beater from a soft mallet to a steel hammer, a bend of the pitch after a hard hit, and loose parts that rattle). FM drum, Electronic drum and Kick (three drums of one voice each, where the note says how high the drum is: a wave that a second wave bends, with feedback and a noise. A tone, a noise through a filter and a click. A kick whose tail is a note that lasts as long as its key, with a drive, for a bass line of kicks). |
| Sample-Based | Sample player. Beat slicer (each note plays one slice of a loop, to the next marker or, with "play on", on through the loop until the next note. The slices keep to the tempo of the song with "sync to tempo", by tape speed or by a stretch that keeps the pitch and plays each hit once, and "quantize" puts the markers on a grid. "Speed" plays the slices at half or at double their speed, as a tape does or by a stretch that keeps the pitch. Sixteen slots: "Extract" in the sample editor puts slices into slots of their own, and a slot with one slice is played higher or lower by the note). Clip player (eight loops that keep to the tempo, with their pitch kept or not). SF2 player (instruments out of SoundFont files). Long file player (a long wav file played from the disk, placed in the song by its blocks). Granular synth (clouds of small pieces of a sample) |
| Other Input | Sound card in. Looper (eight slots, with layers, half and double speed, and backwards). MIDI out |
| Voice Manipulation | VocalNoot (sings the words typed into its slots, as lines with their own tune or one syllable for each note of a track, with a breath at each comma, and with a mouth that can be moved while a note is held). UtaNoot (sings typed words with a recorded voice from a UTAU voice bank, Japanese or English, and is used like VocalNoot). AutoNoot (a recording of a voice with its notes put on new pitches, by hand or by a pattern, in layers, with jumps to places in it) |
| Dynamics | Compressor (with a key input for side-chain). Multi-band compressor. Limiter. Gate |
| EQ and filter | Filter. Twelve-band EQ (the lows, ten bells and the highs, each with a slider). Notch filter (takes a narrow band out: a hum with its overtones, a tone that rings, or a hole that a modulator moves through the sound) |
| Delay and reverb | Delay (with characters that are switched on: tape, digital, dub, duck, reverse). Reverb (room, chamber, hall, plate, spring, cloud, shimmer, bloom, dungeon, cavern) |
| Drive | Distortion. Fuzz. Overdrive. Waveshaper (bends the wave along one of five curves: soft, fold, rectify, harmonic, dead zone. With a bias that makes the two halves of the wave uneven). Feedbacker (the feedback of a loud guitar amplifier, with no real sound fed back: tones ring at overtones of the notes that come in, a pad rides the input against the feedback, a button that is held makes it swell, and both go through a tube stage). Bit crusher. Lo-fi (makes a sound worse as old machines do: the wow and flutter of a tape, its drive, dull top, dropouts and hiss, the crackle of a record, the hum of the mains, and the few bits and low sample rate of an old sampler. With 8 presets) |
| Modulation effects | Chorus. Flanger. Phaser. Ring modulator. Vocoder (4 to 40 bands, with formant shift, freeze, a hiss for the s and the t of the voice, and a carrier wave inside for when nothing is linked to its carrier input). Pitch shifter. Stereo spread (makes a sound wider, also one that is the same on both sides, in four ways: diffuse, delay, detune and Haas. The bass stays in the middle) |
| Live effects | Beat repeat and tape stop, each with a button that is held. Glitch, with a chance to play. Effects loop (sends a sound out through other modules and mixes what comes back with it: a pad fades between two inputs and from dry to wet, a button that is held leaves the effects to ring out alone, and a second way round puts effects on the dry sound) |
| Note effects | Arpeggiator, chord generator and bouncing ball. They turn held notes into a run, each note into a chord, or each note into hits that come faster and faster as a ball bounces, and play any source along a note link |
| Utility | Stereo width. Mixer. Splitter. Routing matrix (eight sounds to four places, in a grid, with eight slots that keep a grid each and a knob that selects the one that plays) |
| Modulators | LFO (sine, triangle, saw, square, pulse, random). ADSR envelope (started by notes, with an inverse switch for ducking, and a fixed release that gives every note the same length). Step sequencer. Drawn curve. Envelope follower (peaks, RMS or the strongest tone). Level gate. Note to value. MIDI CC. Maths |
| Outputs | Sound card out. Sample recorder (records what comes into it into a sample slot of another module, by a switch that a pattern can flick) |
| Visualizers | Oscilloscope (with a trigger that holds a steady tone still). Spectrum (it reads the frequency, the note and the level under the pointer). Spectrogram. Stereo scope (with a bar for how alike the two sides are, and a bar for which side is louder). Sunburst and ridges (two pictures to look at). Each passes its sound on as it came in |

### Pattern editor

- A tracker grid with note, volume, effect, pan, delay, fine tune, chance and condition columns.
- One to four effect columns for each track, so a note can have several effects. "+ Track" after the last track adds a track.
- Effects for every module: delay, cut, retrigger and set panning. A list shows the effects that can be typed, with what each number means.
- An effect letter that the module does not have is not taken. One that is there all the same is drawn struck through.
- Letters: the project has 26 letters, A to Z, and a letter moves any number of settings of any modules. A pattern gets a column for a letter, with values from 00 to FF. Right click a knob to give its setting to a letter.
- Each setting of a letter has its own range (where 00 and FF put it), a curve and an inverse switch. A setting with positions, such as a switch or the type of a reverb, has a table that says which values choose which position.
- The Letters tab: the name of a letter, its settings, a slider to try it, and the order of its owners. Where two patterns with a column of one letter play at once, the owner that is higher in the order has the letter.
- A letter column is grey while its cells do nothing: in Song mode where automation tracks have all its settings, or while a higher owner plays.
- A lines view for the pattern of a modulator.
- The volume of a note goes from 00 to FF.
- Variations with ghost notes.
- "As written" and "as heard". Chord helper and scale lock.
- Copy, paste, transpose, fill, stretch and humanise.
- A selection is dragged with the mouse. The pattern is held still, and scrolls slowly at its edges.
- A drag up or down on the number of a volume, an effect or a letter column turns the number.
- The numbers of the panel can be typed. The rows to the beat are halved and doubled.
- Notes are recorded as they are played, with their timing.
- A Sung column in the tracks of a VocalNoot shows the syllable that is sung on each row.
- Beside the pattern of an AutoNoot: the pitch that was recorded and the pitch that is heard.
- A track can be played by one module of a group only.
- Right click a pattern in the list to copy or move it to another module or group.
- Mute, solo and bypass for the module of the pattern.

### Song editor

- Lanes of blocks, sections, tempo changes, a loop, time signatures, and a choice of how blocks are drawn.
- A chord track, keys and key changes, and a chord progression editor with the circle of fifths. A chord is changed where it stands: typed again, picked from the key or the circle, or dragged to another place.
- Patterns that follow the chords.
- One lane for a group.
- The blocks of a long file player draw the wave of the file.
- Polymeter: a block shows where its pattern starts again, and after how many bars it lines up with the song. A block can start its pattern again on the bar.
- Fit: a pattern can be fitted to other beats of the song (three against four).
- Automation tracks: a line across the whole song for one setting, drawn with the mouse in a row under the lane of its module. Right click a knob and choose "Automation track in the song".

### Samples

- A sample editor in a tab of its own: trim, cut, paste, fades with a length, silence, reverse, normalise, gain, rate, bits, and a loop with crossfade. The mouse wheel and keys zoom.
- A list of every sample of the project, and a bench for samples that are in no slot. A bench sample is in a temporary file until the user keeps it in the project.
- Slice markers found with a sensitivity slider. Slices are picked and edited one by one, in the wave or in a list.
- A piece that is sent to a slot keeps the tempo of its sample. A clip player and a beat slicer are told how many beats it lasts.
- The tempo of a sample: typed, tapped, set from a selection of some bars, or found by "Detect" (in the whole sample, in the selection, or in one stem). A grid of beats and bars, steady or with a line at each beat that was found, and a tick at each hit.
- A snap to zero crossings, hits, beats, bars or slice markers. Slice markers at every beat or every few bars.
- "Send to slots": copies of the selection or of slices go to the slots of any module that loads a sample, or to a new module. The selection can also be dragged to a slot.
- Stems of a bench sample, each a lane under it: from the Spleeter model, from an installed Demucs or Stem Fission, from the stem files of another program, or from the built-in "Hits and tones" and "Centre and sides". Solo and mute for listening. The edits and "Send" work on the lanes that are ticked.
- WAV, FLAC, Ogg Vorbis and MP3 files, each also out of a zip file: in the sample loader, a zip file is a folder.
- A sample loader: the chosen file is shown with its wave and is heard before it is loaded, at its own pitch or at the pitch of a note key. Bookmarks for folders, and the samples that were loaded last.
- The samples of tracker files (.mod, .s3m, .xm, .it, .mptm), each with its pitch and its loop.
- A loop of a sample that starts again, or that goes back and forth.
- Reset to the sound as it was loaded.
- A browser with search, favourites, tags, preview, presets and saved groups.

### Recording

- Notes, round and round, with a pattern for each take if wanted.
- Capture: what was just played becomes a pattern, though nothing was recording.
- The keys can be split between modules, or play several modules at once.
- Sound from the sound card, or from any module, recorded with the song. Each recording is a long file player with a block in its place, moved back by the measured delay of the input.
- Each time round a loop is a take. Punch keeps only what is inside the loop.
- Straight into a slot of a sample player.
- All that is heard, to a file.
- Record in the song editor starts the song at the cursor and records into it: the notes you play become variations of the patterns. With the switch "Knobs to automation tracks" on, the knobs you turn (in any view) become automation tracks. The switch is off at first and is kept with the project. With a loop set, the song goes round the loop, and each time round plays what the times before recorded. Shift and a click starts at the start of the loop, or of the song.
- With a sample recorder, while the song plays: into a sample slot of a sample player, clip player, beat slicer, granular synth, wavetable synth or AutoNoot.

### Loops

- Loops are recorded on the beat into the slots of a looper. The first loop can set the tempo.
- Every loop is kept in the project as a take, and goes on from there as a sample.
- The Loop station template has all of it linked, with a view to play it from.

### Launcher

- The second view of the song editor: patterns started and stopped by hand, on the bar, in slots and in scenes.
- What happens after a set number of times round can be chosen: the next slot, a random one, another variation, or stop.
- Record in the launcher clears the song and writes a new one from what you do: the slots you start become blocks, and the notes you play become variations of the patterns. With the switch "Knobs to automation tracks" on, the knobs you turn (in any view) become automation tracks. With the switch off, the automation tracks of the song stay. The program asks before it clears the old song.
- A slot, a scene or a pattern can be listened to on headphones first.

### Controllers

- Controller pages, MIDI learn, recorded moves and performance mode.
- As controllers: the slots of a looper, the grid of a routing matrix, the scenes and slots of the launcher, and the tempo.
- A learned knob catches up with its value before it moves it. Values are sent back to the hardware.
- MIDI in and out, and MIDI clock: another machine can set the tempo and start and stop the program, or the other way round.

### On stage

- A lock that stops every change but the moves of controllers.
- A panic button that stops every note.
- A tempo nudge.
- A line on the Settings tab that says whether everything is loaded.

### Plugins

- CLAP, LV2, VST3 and LADSPA plugins are modules. Those of the first three kinds have their own windows. On Linux such a window says that it is a dialog, so a window manager that tiles its windows lets it float at its own size. A rule of your window manager can match it by its class `noot-plugin`. On Windows the window of a plugin opens inside the window of the program. "Undock its window" in the panel of the module makes it a window of its own, and "Dock its window" puts it back.
- A LADSPA effect with one channel is run once for each side, so a stereo sound stays stereo.
- Plugins are looked for in the usual folders and in folders of your own, when the program starts.
- What a plugin keeps is in the project, in undo and in presets.
- A plugin that crashes is turned off, and can be started again from its panel. From then on it runs in a process of its own, where it cannot harm the program. Any plugin can be put there with "In its own process" in its panel.
- On Linux, VST3 and VST2 plugins for Windows are modules too, 64-bit and 32-bit, if Wine is installed. Wine runs a small host program for each plugin. The two host programs are inside noot. The plugins are looked for in the Wine prefix: the one that `WINEPREFIX` names, else `~/.wine`. The Settings tab takes another prefix and another Wine program. Such a plugin always runs in a process of its own, and its panel says so. Its window is a window of Wine, which floats as the window of a Linux plugin does. Install the plugin with Wine yourself: noot runs no installer.

### Projects and render

- Project files with the full undo history inside, snapshots, and upgrade from every older save format.
- Render to wav, flac or ogg, as one file or in stems, with dither, normalise, tail, fade and trim.
- Freeze: a recording of a module is played in its place, to spare the processor.
- Import and export of MIDI files.

## Requirements

- Linux. Sound goes out and comes in through ALSA (PipeWire and PulseAudio are reached through their ALSA devices). For Windows and macOS see [Building](#building).
- A graphics card with a Vulkan or OpenGL driver.
- Rust, installed with [rustup](https://rustup.rs). The toolchain is pinned in `rust-toolchain.toml` (1.100.1 with rustfmt and clippy), and rustup fetches it on the first build.
- A C compiler, `pkg-config` and the ALSA development files. On Debian or Ubuntu:

  ```sh
  sudo apt install build-essential pkg-config libasound2-dev
  ```

- For plugins for Windows on Linux only: Wine. The program starts `wine` from a folder of `PATH`, or the program that the Settings tab names. It was tried with Wine 12.0-rc2.
- For the full check only: `cargo install cargo-deny`.

## Building

```sh
cargo build --release -p noottracker
```

The build packs the sound file `noot.wav`, which is in the root of the project, into the program.

The program is then `target/release/noottracker`. A debug build (`cargo build -p noottracker`) also works, and stops with "memory allocation failed" if the audio callback ever allocates: use the release build for music.

The `target` folder gets large (tens of GB when the tests are built in both profiles), and the tests that write project files are slow on an exFAT disk. To keep it on another disk:

```sh
export CARGO_TARGET_DIR=~/noot-target
```

### For Windows (a first attempt)

A program for Windows can be built on Linux. Of the plugins it hosts VST3 and 64-bit VST2: the MinGW build does not make the bridge for 32-bit VST2 plugins. It needs the Rust target for Windows and the MinGW compiler:

```sh
rustup target add x86_64-pc-windows-gnu
sudo apt install gcc-mingw-w64-x86-64-posix
cargo build --release --target x86_64-pc-windows-gnu -p noottracker
```

The program is then `target/x86_64-pc-windows-gnu/release/noottracker.exe`. It needs no other file beside it. On Windows, start it with `--config` and a folder for its settings: with no folder named, it keeps them in a folder `noot` in the folder it is started from.

The full check (`./check.sh`) runs no code that is for Windows only. The tests of that code are built for Windows and run under Wine, by hand. Give cargo the Wine program as the runner, then name the tests:

```sh
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUNNER=wine
cargo test --target x86_64-pc-windows-gnu --workspace --test vst3 --test scan --test window_win --test window_docked_win --test window_dialog_win
cargo test --target x86_64-pc-windows-gnu --workspace --test cli a_project_with_a_vst3
```

`window_win` (the window of a plugin), `window_docked_win` (that window inside the window of the program) and `window_dialog_win` (that window as Wine shows it on Linux) need a screen. The other tests of the project are for Linux: many of them do not build or do not pass for Windows.

### Plugins for Windows on Linux

The program for Linux hosts a plugin for Windows through a small program for Windows that Wine runs: `host-plugin`, from the package `noot-plugins`. A 64-bit plugin needs a 64-bit host and a 32-bit plugin a 32-bit host, so there are two. The build of the program for Linux puts them inside the program, if two variables say where they are. So the hosts are built first:

```sh
rustup target add x86_64-pc-windows-gnu i686-pc-windows-gnu
sudo apt install gcc-mingw-w64-x86-64-posix gcc-mingw-w64-i686-posix
cargo build --release --target x86_64-pc-windows-gnu -p noot-plugins --bin host-plugin
cargo build --release --target i686-pc-windows-gnu -p noot-plugins --bin host-plugin
export NOOT_WINE_HOST_64=$PWD/target/x86_64-pc-windows-gnu/release/host-plugin.exe
export NOOT_WINE_HOST_32=$PWD/target/i686-pc-windows-gnu/release/host-plugin.exe
cargo build --release -p noottracker
```

`downloads/make.sh` does the same for the download. At its first plugin for Windows the program writes the host into `~/.cache/noot/hosts` (or `$XDG_CACHE_HOME/noot/hosts`), and Wine runs it from there.

A build without the two variables has no hosts inside. It lists a plugin for Windows as "not used", with the reason that this build cannot host those. Such a build can still take the hosts from a folder: name the folder in `NOOT_WINE_HOSTS`, and call the two files `noot-plugin-host-64.exe` and `noot-plugin-host-32.exe`.

`./check.sh` starts no Wine. It tests the way from the program to a host with a host for Linux, and it tests which files are plugins for Windows. The tests with Wine are run by hand. They use the test plugin of this project, built for Windows:

```sh
cargo build --release --target x86_64-pc-windows-gnu -p noot-test-plugin
cargo build --release --target i686-pc-windows-gnu -p noot-test-plugin
mkdir /tmp/hosts /tmp/test-plugins
cp target/x86_64-pc-windows-gnu/release/host-plugin.exe /tmp/hosts/noot-plugin-host-64.exe
cp target/i686-pc-windows-gnu/release/host-plugin.exe /tmp/hosts/noot-plugin-host-32.exe
cp target/x86_64-pc-windows-gnu/release/noot_test_plugin.dll /tmp/test-plugins/test-64.dll
cp target/i686-pc-windows-gnu/release/noot_test_plugin.dll /tmp/test-plugins/test-32.dll
export NOOT_WINE_HOSTS=/tmp/hosts NOOT_WINDOWS_TEST_PLUGINS=/tmp/test-plugins
cargo test --workspace --test wine -- --ignored
```

Wine works in the prefix that `WINEPREFIX` names, or in `~/.wine`. The tests need no screen.

### For macOS (not built yet)

Nobody has built or started the program on a Mac yet. This machine has no tools from Apple, so it cannot build the program for macOS. What it can do is check the Rust code for macOS:

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
./check-macos.sh
```

The check passes for Apple processors and for Intel processors, with the tests. It checks types and lints only. It links nothing and builds none of the C code (SQLite, Vorbis), so it does not show that the program builds, starts or plays.

On a Mac the build needs the command line tools of Xcode (the C compiler and the linker) and Rust from rustup:

```sh
xcode-select --install
cargo build --release -p noottracker
target/release/noottracker --version
target/release/noottracker --list-devices
target/release/noottracker --config ~/noot-trial
```

What to try, and what to tell when a step fails:

1. The build. If it stops, the first error.
2. The window: it opens, it draws, and it follows the mouse and the keys. A new project with a synth plays notes from the keys Z to M.
3. The sound: the Settings tab says which sound card plays, how many dropouts there were, and "Real-time priority: yes".
4. Leaving: after a change that is not saved, the red button of the window and Cmd+Q both ask before the program ends.
5. The tests, with all the failures in one file:

   ```sh
   cargo test --workspace --no-fail-fast 2>&1 | tee mac-tests.txt
   grep -E "FAILED|failed|panicked|^error" mac-tests.txt
   ```

What was done for macOS without a Mac to try it on:

- The thread of the sound card treats very small numbers as zero on Apple processors too, as it does on Intel processors.
- The thread of the sound card is taken as real-time: the sound system of macOS makes it so.
- The window library makes a menu on macOS whose Cmd+Q ends a program at once. The program asks for no such menu, and takes Cmd+Q as the close button of the window. So the program has no menu of its own, with no "Hide" and no "About".
- The tests that host a plugin, and the test of the window of a plugin, are for Linux and are not built on a Mac. The tests of module files name the files as the system does.

What the code did for macOS before this:

- A key that the program names with Ctrl works with Cmd too.
- A module file of your own ends in `.dylib` on macOS.
- The windows and what draws into them are made on the main thread, as macOS asks.

What a program for macOS does not have. None of this was seen on a Mac: it follows from the code, and from how macOS treats a program.

- No plugins are hosted. The program looks in the folders that Linux uses. A plugin that it finds there or in a folder of your own is listed as not used.
- The setting "Processor cores" has no effect: the helper threads are not real-time, so the sound is made on one core. The MIDI out thread is not real-time either.
- The settings are in `~/.config/noot`, not in a folder of macOS.
- The program is a bare program file, not an application: it has no icon of its own in the Dock, and macOS asks the terminal, not the program, for leave to use the microphone.
- There is no download. A program that comes from the web must be signed and checked by Apple, or the user must allow it by hand. A program that is built on the same Mac needs neither.

### Passing it on

The program is one file for each system. Everything it needs is inside it: the modules, the presets, the word list of VocalNoot, the help. There is no installer, and no folder has to be beside it.

The build profile `dist` makes a smaller file for handing to others:

```sh
cargo build --profile dist -p noottracker
cargo build --profile dist --target x86_64-pc-windows-gnu -p noottracker
```

The programs are then `target/dist/noottracker` and `target/x86_64-pc-windows-gnu/dist/noottracker.exe`. Measured on 2026-12-21:

| | Release build | `dist` build | `dist`, packed |
|---|---|---|---|
| Linux | 40.2 MB | 25.8 MB | 7.8 MB (xz), 10.3 MB (gzip) |
| Windows | 46.6 MB | 22.3 MB | 8.9 MB (zip), 6.8 MB (xz) |

The release build for Windows was measured before the woodwind, the brass and the timpani were added. The other figures are with them.

The programs grew since then. Version 0.0.10, measured on 2026-12-31: the release build for Linux is 49.6 MB. The `dist` builds are 31.7 MB for Linux and 28.0 MB for Windows. Packed they are 9.8 MB (xz) and 11.5 MB (zip). The two hosts for plugins for Windows came after version 0.0.10. They are 0.6 MB each, so the next program for Linux is about 1.3 MB larger before it is packed.

**The version.** The program takes its version from git when it is built: `git describe --tags --always`. Built from the commit that has the tag `0.0.10`, it is version 0.0.10. Three commits later it is `0.0.10-3-g1a2b3c4`, which names the commit. The start screen, "About noot" (a click on the name of the program in the top bar) and `--version` show it. Changes that are not committed do not show in it. Source that is not in git has the version in `Cargo.toml`. For a new version: set `version` in `Cargo.toml`, commit, give the commit a tag with the same number, and make the two downloads from that commit.

The two files under [Download](#download) are made by one script, from the top folder of the project:

```sh
sh downloads/make.sh
```

It builds both programs with the profile `dist`, and packs each with `downloads/README.txt`, the licence, the notice and a file `THIRD-PARTY.txt`: the licences of the fonts, of the word list and of the Rust libraries, and where the drum sounds are from (collected by `downloads/third-party.py` from the packages on the build machine). The script keeps the names of the folders of the build machine out of the programs. A plain build holds several hundred of them, with the name of the user in each, in the messages for a crash. The script stops if it finds one.

- What makes it smaller: the names for debugging are taken out. All the code is joined before it is made small (link time optimisation). What does not run on the audio thread is built for size and not for speed. The code that makes sound is built for speed as before.
- It does the same: a render of a test song gives the same file, byte for byte, as the release build, and takes no longer (22 to 26 seconds against 24 to 29). A render of that song with the Windows `dist` program under Wine gives the same file as the Linux program. A render of a project with a Drone does not: the two files differ by at most -119 dB, because the two systems do not work out every function of mathematics to the last bit in the same way.
- The build takes longer: two to three minutes on this machine, against one and a half.
- The Linux program needs glibc 2.35 or newer (Ubuntu 22.04, Debian 12 and later) and the ALSA library (`libasound.so.2`), which a desktop has. It asks for nothing else. (It names two functions of glibc 2.39 as well, but only weakly: it starts without them.) This holds for a build that is made on Debian 13, as here: a build that is made on a newer system can need a newer glibc.
- The Windows program asks only for libraries that are part of Windows.
- One file that runs on both systems was looked at and is not done. Linux and Windows start a program from different kinds of file. The tools that join two programs into one file make a file that virus scanners and some systems refuse, and that file is twice the size.
- Packing the program so that it unpacks itself when it starts (UPX) was looked at and is not done: virus scanners on Windows often take such a file for a threat, and it starts slower. Pack the download instead (xz, zip).
- A crash of a module is caught and the module is turned off. A build setting that makes the file a little smaller (`panic = "abort"`) takes that away, so it is not used.

## Running

```sh
target/release/noottracker                 # the start screen: a new project or a recent one
target/release/noottracker song.noot       # opens a project
target/release/noottracker --help
```

| Option | What it does |
|---|---|
| `--version` | Says which version of the program this is, and stops |
| `--list-devices` | Lists the sound card outputs and stops |
| `--list-modules` | Lists the files of the modules folder with their modules, and stops |
| `--list-plugins` | Lists the plugin files with their plugins, or why they are not used, and stops |
| `--config DIR` | Where settings, presets and saved groups are kept. The default is `noot` in the user's configuration folder (`~/.config/noot`). Use another folder to try things without touching your settings |
| `--module FILE` | Also offers the modules of a drop-in module file |
| `--seconds S` | Stops after S seconds |
| `--no-window` | Plays the project with no window until Enter is pressed, then says how it went |
| `--render FILE` | Writes the song of the project to a .wav, .flac or .ogg file instead of playing it |
| `--stems` | With `--render`: a file for each module that makes a sound, or for each group, in a folder |

The sound card output and input, the block size, the sample rate and the MIDI ports are chosen on the Settings tab.

## First steps

1. Start the program. On the start screen pick "Starter kit", type a name and press Enter.
2. **Modules tab (F2).** Click "Synth" and play it with the note keys (the letter keys of the keyboard): Z to M and Q to I are two octaves, and `[` and `]` change the octave. Tab opens the list of modules at your favourites, and Tab again shows its next page: inputs, effects, modulators, plugins. Drag from the port on the right edge of a module onto another module to link them: a source needs a path to "Main out" to be heard.
3. **Pattern tab (F3).** Click a pattern in the list at the left and type notes with the same keys. Space plays it. A right click on an effect column (or Alt+E) lists the effects that can be typed there.
4. **Song tab (F4).** A double click on a lane puts a block of the module's pattern there. F6, then Space, plays the song.
5. **Save and render.** Save writes a `.noot` file. Render writes the song to a wav, flac or ogg file.

From here, the [manual](docs/MANUAL.md) goes through each part of the program, and the [tour](docs/TOUR.md) tries everything once.

Two things to know everywhere:

- **Ctrl+K** searches every command by name.
- The help area at the bottom of the window lists the keys that work where you are. F1 makes it bigger or hides it.

### Keys worth knowing

| Key | What it does |
|---|---|
| Space | Play or stop. In the sample editor: play or stop the selected part of the sample (Shift+Space is for the song there) |
| F6 / F7 | Play the song / play patterns |
| Shift+Space | Play from the cursor |
| Shift+F6 | Song editor: the launcher, or back to the timeline |
| Enter / Shift+Enter / S | Launcher: start the slot / start its scene / stop its lane |
| H | Launcher: listen to the slot on the headphones, or stop listening |
| F8 | Metronome |
| F10 | Record: notes into the pattern in the editor (pattern mode), into the song from the cursor (song mode) |
| Shift+F10 | Record from the start of the loop, or of the song |
| Ctrl+F10 | Record all that is heard to a file |
| Ctrl+Shift+F10 | Capture: a pattern of what was just played on the keys |
| Ctrl+Z / Ctrl+Shift+Z | Undo / redo |
| Ctrl+K | Command search |
| Ctrl+B | Browser |
| F9 / F12 | Controllers / performance mode |
| F11 | The editor fills the window |
| Tab / Shift+Tab | Module editor: the list of modules, and then its next page / the page before. Pattern editor: next track / the track before |
| Alt+M / Alt+S / Alt+B | Mute, solo, bypass the selected module. Pattern editor: the module of the pattern |
| Enter | Module editor: open the pattern of the selected module |
| Insert / Delete / `.` | Pattern editor: put a row in / take a row out / empty the cell |
| Alt+E | Pattern editor: the list of effects, with the cursor on an effect |
| Ctrl+G / Ctrl+Shift+G | Group what is picked (Shift and a click picks one more) / ungroup |
| Alt+V | New variation of the pattern |
| Alt+C / Alt+L | Chord helper / scale lock |
| Ctrl+D / Ctrl+U | Song editor: duplicate a block / make it unique |
| Alt and a drag of the end of a block | Song editor: fit the pattern to the new length of the block |

## Files

- A project is one `.noot` file (SQLite inside). It holds the song, its samples (unless the project keeps them in a folder beside it) and the whole undo history. The save format has a version number, now 49. Recordings are wav files in a folder beside the project. A file in any older format is upgraded when it is opened. A file from a newer version of the program is refused, with a message that says which version it needs.
- Presets (`.nootpreset`) and saved groups (`.nootgroup`) are kept in the `presets` and `groups` folders of the settings folder. The presets that come with a module are not files.
- Earlier versions had groups with no output of their own. A project from then gets an output for each group when it is opened, and the sound links that left a group are led through it (a step in the history that can be undone). A saved group from then gets its outputs when it is added.
- Earlier versions had a Random modulator. A project, a preset or a saved group that holds one opens with an LFO of the random shape in its place, set to do the same.
- Earlier versions had a reverb with no types. A reverb in an older project, preset or saved group opens as a hall with its character at 0, which is the sound it had. A new reverb is a hall with its character half way up, so it has first reflections that the old one did not.
- The file a sample was loaded from is never changed.

VocalNoot has a list of English words and how they are said built in. It was made from the CMU Pronouncing Dictionary (Copyright 1995-2014 Carnegie Mellon University, Copyright 2014-2015 Alpha Cephei Inc.), which can be passed on under a two-clause BSD licence. Its notice is in [crates/noot-sung/data/LICENSE](crates/noot-sung/data/LICENSE), and has to go with any copy of the program that is passed on.

## Tests and checks

```sh
./check.sh
```

runs everything a change has to pass: format check, clippy with warnings as errors (and the list of what real-time code must not use), the tests in debug and in release, and the licence check. It takes 25 to 40 minutes when `target` is on a slow disk. In the debug profile, the libraries of others and the three crates that make the sound are optimised (`Cargo.toml`), which takes the debug tests from 277 seconds to 86 on a disk in memory. The trap for memory that is taken on the audio thread is still on.

One test file at a time (the name is that of a file in a `tests` folder):

```sh
cargo test --workspace --test slicer
```

Screens are tested without a window: the tests in `crates/noot-ui/tests` draw the real screens off screen, and click and type on them. To look at a screen as a picture:

```sh
cargo run --release -p noot-ui --example toolkit-check -- shots /tmp/shots sample
cargo run --release -p noot-ui --example toolkit-check -- shots /tmp/shots sample 1280 720
```

writes `sample-light.png` and `sample-dark.png`, at 1920 by 1080 or at the size that is named. The names of the cases are in `crates/noot-ui/examples/toolkit-check.rs`. The pictures of the manual are made like this: `docs/images/make.sh` makes them all again.

To list the text that does not fit its place, on every screen, at two sizes of the window and with long names:

```sh
cargo run --release -p noot-ui --example toolkit-check -- fit
```

`docs/REFERENCE.md` is written by a test from the lists of the program, and the test fails when the page is out of date. To write it again:

```sh
WRITE_REFERENCE=1 cargo test -p noot-app --test reference
```

Every save format ever written has a file in `crates/noot-storage/tests/corpus`, and a test opens each of them.

`./check-macos.sh` checks on Linux that the Rust code is right for macOS: see [For macOS](#for-macos-not-built-yet). It is not a part of `./check.sh`.

## Layout

| Crate | What it is |
|---|---|
| `noot-core` | Ticks, tempo arithmetic, tuning, ids |
| `noot-doc` | The document: an immutable project, changed only by operations that can be undone |
| `noot-music` | Scales, keys, chords, transposing |
| `noot-sung` | Reads a line of words as VocalNoot will sing it: words to sounds, syllables, marks. Reads it for a voice bank too: which pieces of the bank each note is sung with |
| `noot-dsp` | Oscillators, filters, envelopes and other sound building blocks |
| `noot-module-api` | The interface every module is written against, as a C ABI with a safe Rust layer |
| `noot-modules` | The built-in modules |
| `noot-engine` | The real-time engine: compiles a document into a plan and plays it |
| `noot-io` | Sound card, in and out, and MIDI |
| `noot-storage` | The project file, its format versions and upgrades, sample files, UTAU voice banks |
| `noot-render` | Writing a song to a sound file |
| `noot-app` | Everything the program does, as actions on a state, with no screen |
| `noot-plugins` | Hosts CLAP, LV2, VST2, VST3 and LADSPA plugins, with a guard against a crash and a process of its own for a plugin. Hosts plugins for Windows on Linux, through a host that Wine runs |
| `noot-ui` | The screens (egui) |
| `noottracker` | The program: window, sound card, command line |
| `dropin-tremolo` | An example of an effect of your own, built as a file of its own. The guide to write a module shows it whole |
| `dropin-beep` | An example of a source of your own: a small synth with eight voices. The guide shows it whole |
| `dropin-sine` | The built-in sine as a file of its own, for the tests |
| `test-plugin` | A plugin in each of the four formats, for the tests |

Beside the crates: `docs` holds the manual, the tour, the reference and their pictures, `design` holds how the program is built, `assets` holds the logo, and `downloads` holds the two packed programs and the script that makes them.

A module in a file of its own goes into the modules folder: `modules` in the folder for settings. The Settings tab shows the folder and what is in it. [docs/WRITING_A_MODULE.md](docs/WRITING_A_MODULE.md) tells how to write one. To try a file without the folder:

```sh
cargo build --release -p noot-tremolo
target/release/noottracker --module target/release/libnoot_tremolo.so
```

## What is still to do

The [plan](design/IMPLEMENTATION_PLAN.md) has every package with its size, its details and its limits. Stages 0 to 5 are done. What is left of Stage 6 is listed [below](#stage-6---open-it-up), after the limits of what is done.

### Limits of what is done that a tester will notice

Each package in the plan lists its limits. The ones most likely to be met:

**Synths**

- The plucked string and the tuned percussion read most of their settings when a note starts. Turning a knob changes the next note, not the ones that are ringing. The ring time and the box of the string, and the motor of the vibraphone, are heard at once.
- The timpani are a type of the tuned percussion. They are eight ways the skin moves, and a ninth tone that a kettledrum does not have: the sub-bass, an octave under the note. The "tube" knob sets how much of it there is: none at 0, 7 dB under the note where a new module has the knob, and 1 dB under it at 1. A kettledrum sounds an octave under its key: the keys D-3 to A-4 play the notes that the drums of an orchestra have. Each overtone dies away sooner than the one under it. With the times that were measured on real drums, the drum was heard as metal. The pedal that changes the pitch of a drum while it rings is not there: a note does not slide. No more than 16 drums ring at once.
- A stroke on a kettledrum that still rings is up to one turn of the note late, by chance (at most 14 thousandths of a second on a low D), so that the strokes of a roll do not all meet the skin the same way. The level of a roll moves up and down a little because of that, as it does on a drum. The first stroke on a drum is not late.
- A Timpani module in a project or a saved group of version 0.0.1 opens as tuned percussion of that type, set as it was. It sounds an octave lower and darker than it did, and it has a sub-bass.
- The roll of the tuned percussion was measured in tests and was not listened to.
  - A stroke of a roll is up to one turn of the wave of the note late, by chance, as a stroke on a kettledrum that rings is.
  - The roll reads its step and its envelope as it goes, so a knob that is turned is heard at once. The mallet, the place and the ring are those of the start of the note.
  - Two notes of one track that follow each other both roll for a time: the first one for its release, the second one from its start.
- A note of the tuned percussion that is played less hard is softer as well as quieter. How much softer depends on the type. Measured with the volume of a note at a half, which is 6 dB quieter: what is above the loudest tone of the note falls against that tone by 5.0 dB on the tubular bells, by 4.6 dB on the steelpan, by 4.0 dB on the celesta, by 3.6 dB on the marimba and the vibraphone, by 3.5 dB on a kettledrum, by 1.8 dB on the xylophone, and by 1.5 dB on the glockenspiel. Nobody listened to this: it was measured.
- A value in the volume column of a row with no note makes a bar that rings louder or quieter and changes nothing else in its sound: a bar that was struck can only ring.
- The equaliser has twelve bands. The names of four of its settings changed with that: "low mid", "mid", "high mid" and "presence" are band 4, band 6, band 8 and band 10. A preset or a hardware setup that was saved with an old name still finds the setting.
  - With twelve sliders in the panel, the numbers under a slider have no unit.
  - Twelve bands that are all turned right up at one frequency make a sound 216 dB louder. Nothing in the equaliser stops that.
- A visualizer is left out of the list of the pattern editor, of the lanes of the song editor and of the launcher, until it has a pattern. A group that has one lane for its modules keeps that lane when a visualizer is its only module.
- The piano has no pedal that is half down, no soft pedal and no middle pedal. The strings that sing along with the pedal down are one ring for the whole piano, not a string for each key: a key that is held down without the pedal does not sing along with other notes.
- The piano reads the hardness, the unison, the stretch, the ring, the width, "sing" and "lid" when a key is struck. Turning those knobs changes the next note. The pedal, the resonance, the body, the knock and the volume are heard at once.
- The sustain pedal of a MIDI keyboard does not move the pedal of the piano by itself: it has to learn it once ("MIDI learn" on the name of the switch). From a pattern, a letter moves the pedal.
- The piano was set against recordings of single notes of one real grand piano. From middle C to the C above it, its keys are a little brighter than the real ones. Soft and medium notes are brighter between 3 and 6 kHz. The low and middle keys die away a little sooner in their first half second. If the piano is too much like a plucked string for you, turn "sing" up, "lid" down or "hardness" down, and "knock" up for more of the blow.
- The bowed strings were set against recordings of single notes of real instruments. Their pitch is within about 5 cents over the range of each instrument, and up to 8 cents flat with the bow at the bridge and pressed hard. A few of the highest notes of the violin (above about 1200 Hz) have a faint false tone under them (29 to 34 dB under the note) when the vibrato is off.
- The setting "player" of the bowed strings makes a held note uneven, as a real player does. In the middle, the level moves by about 0.4 dB and the pitch by less than a cent, a vibrato is uneven in speed and in depth, and no two strokes swell or land alike. At 0 every stroke is the same.
- A bowed note starts in the clean movement of a string that is already bowed, and swells from nothing. With a player the hair scratches a little more as a stroke starts, but there is no bite, and the bow does not change direction in a long note. A plucked note dies away at one rate: a real one falls fast at first and then slowly, so the end of a plucked note is too short.
- The bowed strings read the place of the bow and "play" when a note starts. Another instrument that is chosen stops the notes that sound. Only a note at the pitch of the lowest string is played on an open string: every other note has a finger on it. No more than 8 notes sound at once, and nothing is done to make a chord sound like several players.
- A note of the woodwind or the brass is a sum of overtones. How loud each one is follows a curve for the instrument and for how hard it is blown. That gives the tone of each instrument, a loud note that is brighter than a soft one, and the weak even overtones of a low clarinet. It is not a model of a tube: nothing happens that the curve does not say. The start of a note has a puff of air and no other noise of its own (no lips, no keys). There are no mutes, no flutter tongue and no notes that crack. A trombone slides as the others do: over the slide time, and from any note to any note. No more than 8 notes sound at once in each module, and nothing is done to make several notes sound like several players.
- The woodwind and the brass read the tongue when a note starts. The instrument, the brightness, the air and the vibrato are heard at once, on the notes that sound too.
- The Drone has no reverb of its own, as was decided: link a reverb after it. It has no input, so it does not treat another sound. Its tones are sines: it plays no samples, and there is no bowed or blown tone in it.
- A short press of a note key gives almost no sound from the Drone, because a note takes beats to come in ("fade in", 8 beats as it comes). Hold the key, or write the note in a pattern. A note also takes beats to go ("fade out", 32 beats as it comes): a stop of the song does not silence it at once.
- The Drone sounds the same each time a song is played from the same place, and the same in a render. A loop or a jump while the song plays does not set it back, so the second time round a loop is not the same as the first.
- The Drone plays four notes at once. A fifth note takes the voice of the note that was let go longest ago, or of the oldest note. Each note has eight tones, a low tone and noise. Four notes with the noise and full grit took about 4 % of one core of the machine it was built on (a Ryzen 7 6800H), and one note under 1 %.
- The EDM Bass plays one note at a time. Its wobble starts again with each note and does not keep its place in the song. The vowels of its vowel filter are those of a bass singer. Its presets go by the figures of published patches where there are any, and by choice where there are none: the donk is a published FM recipe with amounts that are a choice, and the hardbass is a harsher donk. The reasons are in [design/EDM_BASS.md](design/EDM_BASS.md).
- A piece of the Metal drums has at most 14 overtones, where real scrap metal has hundreds, so a piece can sound cleaner than scrap. The overtones of the bar, the pipes, the barrel, the plate and the sheet are those of theory or of measurements. Those of the lid and the can are the values of one source each, and those of the anvil are a choice. The pitches, the ring times, the pairs of tones that beat, the rattle and the shimmer of the sheet are choices. The reasons are in [design/DRUM_SYNTHS.md](design/DRUM_SYNTHS.md), which also suggests three more drum synths that are not built: an FM drum, an electronic drum of a tone, a noise and a click, and a kick.
- The FM drum, the Electronic drum and the Kick play one hit at a time: a new hit takes over from the one before, which fades out in 4 ms. A kit is several modules, each on a track of its own. A high FM drum with much FM has rough tones that do not fit it, because the module does not oversample. The noise of the Electronic drum goes through a low-pass filter only, so it makes no hat: the FM drum has one. The sounds of the three are set by choice and by figures, and nobody has heard them on a sound card yet.
- The Rave synth is set by the figures of published copies of the hoover patch where there are any, and by choice where there are none. Its sampler setting holds samples and cuts bits, and makes a higher note shorter and brighter. It is not a model of one machine. The reasons are in [design/RAVE.md](design/RAVE.md).
- On the acid synth, a note that slides and is accented is G01 or A01: a number that is not 00 on either effect means both.
- The FM synth is as bright at the top of the keyboard as at the bottom. A hard bend on a high note gives rough tones that are not in tune with it.
- The chip synth has one voice: for a tune over a chord, use two. The speaker of the organ is one box for all its notes: while it turns, the organ is heard at one place, between the places of its notes. The drawbars take any value, not only whole steps.
- A sound file that is used as a table of the wavetable synth is always cut into pieces of 2048 frames, and a table cannot be drawn in the program. The full view of the synth lights the shape of the newest note only.
- A few modules do not keep a rule that the others keep. The Sine has a "level", a share, where every other source has a "volume" in dB. "ring" does not have the same unit in the Plucked string as in the Tuned percussion and the Piano. Part 4.10 of the [guide to write a module](docs/WRITING_A_MODULE.md) lists them all, with the reason for each.
- A drum synth in a project from before version 0.0.1 can open as a kit of four drums, so that its notes play as they did: then C sharp is still a kick. Set its "kit" to "ten drums" for the clap, the toms, the rimshot and the cowbell.
- Not there for an orchestra: percussion that has no pitch (cymbals, bass drum, tam-tam, triangle and snare drum: the drum synth has a kick, a snare and hats of the other kind), and a section of many string players as one module.

**Samples**

- The SF2 player does not read the modulators of a SoundFont file, and the pitch wheel and the sustain pedal do nothing to it. It has no chorus or reverb of its own: link it to those effects.
- The list of instruments marks the one that is loaded by its name. On another machine, load the SoundFont file again before choosing another instrument.
- The Spleeter model was scored on one song of 32 seconds that the program made itself: the recorded drums of the drum machine, a synth bass, the piano and a sung voice. The stems were 11.5 dB (drums), 4.9 dB (bass), 3.4 dB (vocals) and 2.6 dB (other) nearer to the true ones than noise is, which is the measure SDR. It was not tried on recorded music, and nothing was listened to.
- The Spleeter model is from 2019. Programs with a newer model give cleaner stems. The ways "Demucs" and "Stem Fission" give such stems, each with a program that the user installs.
- The Spleeter model works at 44.1 kHz. A sample at another rate is changed to that rate and back. What that loses goes to the lane "other".
- Four minutes of stereo sound take the Spleeter model about 17 seconds on a computer with 16 threads, and about 1.5 GB of memory. All threads are used: a song that plays at the same time can drop out.
- The program fetches the model with the `curl` or the `wget` of the computer. Windows 10 and later have `curl`. With neither of them, fetch the four files with a browser and use "Model files on this computer...".
- The files of the model are on the account of a third person at Hugging Face, not of Deezer, who made the model. The program uses only the files whose contents it knows. If the account takes the files away, the fetch fails.
- The licence of the trained model: the paper of Deezer says MIT. The page of Deezer names the licence of the code only. The dialog says so before a fetch.
- The "Demucs" way was tried by hand with Demucs 4.1.0 on Linux, on the song of 32 seconds: it took 22 seconds with no graphics card. Its drums and its bass were cleaner than those of the Spleeter model (17.5 dB and 6.9 dB). It did not take the sung voice of VocalNoot for a voice. It was not tried on Windows.
- The fetch of the model was tried by hand on Linux, with `curl` and with `wget`: 79 MB in 10 seconds. It was not tried on Windows.
- The "Demucs" way looks for a program named `demucs` in the folders of PATH. A Demucs that is installed another way is not found. NootTracker gives Demucs no settings: it uses its default model, and the graphics card when Demucs finds one.
- The makers of Demucs say that the licence of its model is not clear. NootTracker does not fetch that model: Demucs does, the first time it runs.
- The "Stem Fission" way runs the program `stem-fission` of Meta (2026, MIT licence for its code and its models), when it is in a folder of PATH. It cannot run inside NootTracker as the Spleeter model does: its models are files for PyTorch of 1.8 GB and 4.1 GB, and its makers say that it needs a graphics card. The study is section 12 of [design/SAMPLE_EDITOR.md](design/SAMPLE_EDITOR.md).
- The "Stem Fission" way was tried by hand with Stem Fission 1.0.0 on Linux, with its small model and no graphics card, on the song of 32 seconds: it took 165 seconds. Its drums and its bass were the cleanest of the three ways (20.9 dB and 12.8 dB). As Demucs, it did not take the sung voice of VocalNoot for a voice. Its large model, a graphics card, recorded music and Windows were not tried.
- Stem Fission does not say how far it is: the dialog shows the time so far, and no time that is left. The first run with a model fetches 1.8 GB or 4.1 GB. The dialog asks before that, and Stem Fission does the fetch.
- "Hits and tones" and "Centre and sides" were measured in tests and were not listened to. "Hits and tones" was tried on sounds that the tests make: a held note with bursts of noise, and a drum loop over a chord. A hit with a long tail, as a kick drum has, is partly in the tones.
- A stem file must be as long as the sample, to a tenth of a second: add the stem files before the sample is trimmed or cut. A stem file that starts a little early or late is not moved into place.
- Each stem is a whole sound of the size of the sample, in memory and on the disk. An edit of the length of a long sample writes every lane again: a cut in four minutes of stereo sound with two stems took 1.6 seconds, and the program waits in that time.
- Stems of the selection take the place of the stems that the sample had. A lane cannot be renamed or moved. "Find slices" looks at the sample itself, and not at a stem. "Detect" looks at a stem only when that stem is ticked alone.
- The keys of the mockup for the lane under the pointer (S, M and T) are not built: the switches are clicked. In the sample editor, S, M and T are note keys that play the module of the sample.
- "Detect" was tried on sounds that the tests make: drum hits, a drum loop with a bass line, a tempo that gets faster. It was not tried on recorded music. For music with no drums, set the tempo from a selection of some bars.
- A tempo that "Detect" finds can be half or double the true one: a beat faster than about 170 beats a minute is found at half. "/2" and "x2" correct it. "Detect" does not find where bar 1 is: "Bar 1 here" says it.
- "Detect" mixes a stereo sample to one channel first. A sound that is on the two sides in opposite phase is not seen.
- "Detect" on a selection puts bar 1 at the first beat of the selection. "Find slices" has its own way to find hits, which is older: its markers can be a little off the ticks of the hits.
- Before the first beat that was found, and after the last, a grid that follows its beats goes on at its tempo. Those beat lines have no grip on the ruler.
- A piece that is sent keeps the tempo of its sample only when it has two beats or more in it. A beat slicer has one setting "beats" for all its slots: a send sets it only when every piece that was sent lasts as long, and then it holds for the samples that the slicer had before too. Pieces that are joined in one slot keep the tempo only when each starts where the one before it ends.
- A sample that "Send" makes has no tempo of its own. A beat slicer does not take "beats" from the grid of the sample: set it by hand for a loop that is not 1, 2, 4, 8 or 16 beats long.
- The sample editor has many tools. At 1440 points wide they take eight rows, and the wave is low. In a window 1920 points wide they take four.
- A bench sample that is kept is saved in the project as WAV, and not as FLAC: about 40 MB for a song of 4 minutes at 16 bits.
- A zip file is a folder only where a sample is loaded into the project: for a slot, for the bench and for a stem file. It is none for a SoundFont file, for the file of a long file player, for a project or for a preset. The browser at the left does not look into zip files. A zip file in a zip file is not opened. A zip file of 4 GB or more, or with 65,535 files or more, is not read. A file in a zip file is read only when it is stored as it is, or packed in the usual way ("deflate"). A name in a zip file that is not in UTF-8 is read as Japanese text (Shift-JIS), as voice banks need it: such a name with an accented letter from a Western computer shows wrong letters, and the file still loads.
- The sample loader, the readers of tracker files and the loop that goes back and forth were measured in tests, and nobody listened. The tests write their own tracker files. By hand, the readers were tried on the test files of OpenMPT and on two .it files with 91 samples: each sample was the same as what libopenmpt plays.
- Of a tracker file only the samples are read, each with its pitch and its loop. Not read: the song, the loudness and the pan of a sample in its song, its vibrato, and its instrument with its envelopes. A .mod file with 15 samples is not read. A sample that is packed as ADPCM, Ogg or MP3 is listed and cannot be loaded. An AdLib instrument is not listed.
- A sample of an .it file can have two loops. The one for while the key is down is taken, and the other one is dropped.
- The sample loader does not turn the switch "loop" of a Sample player. A sample that comes with a loop plays once until the switch is on. The status line says so.
- Only the Sample player and the sample loader turn round at the ends of a loop that goes back and forth. The Clip player and the Granular synth take the loop as a part of the sample. A module file that was built before interface 0.41 sees such a sample with no loop.
- In the sample loader one click does not load any more: a double click, Enter or "Load" does.
- The sample loader has bookmarks. The file lists for projects, renders, presets and MIDI files have none. The browser at the left plays a sample at its own pitch only, and does not look into tracker files.
- The sound of every bench sample is in memory while the project is open. Each edit of a sample keeps a whole copy of the sound for undo. For a bench sample that is not kept, each copy is also a temporary file. A song of some minutes is too long for many edits.
- A bench sample that was kept and saved, and is then not kept, stays in the project file until the history is dropped. So does every sample that undo can bring back.
- An Ogg Vorbis or an MP3 file is kept as a WAV of 16 bits.
- The edits "Silence" and "Normalise", "Send" and the readers of FLAC, Ogg Vorbis and MP3 files were measured in tests and were not listened to.
- With seven tabs, the top bar of a window narrower than about 1300 points has no choice of a light or a dark look. The choice is on the Settings tab.
- A beat slicer has no pads view and no settings for each slice, and has no "Pattern from slices". It does not stretch a sample that has no slice markers: the clip player does that. A stretched slice starts to flutter at less than about half the tempo of its loop. "Beats" is one setting for all of its slots. A slice lights up in the sample editor while its key is held, not for as long as it sounds.
- A beat slicer with "play on" on plays on from a slice through the rest of the sample as it is. It does not go round at the end of the sample.
- A beat slicer in a project from before version 0.0.1 keeps its first slice on C-3: set "first note" to 60 for C-4.
- The long file player plays wav files only, and only while the song plays: not in pattern mode, and not from the note keys. The file plays at its own speed, whatever the tempo is. The project keeps the path of the file as it was given, so on another machine the file is loaded into the slot again. After a jump to a far place in the song there is about a hundredth of a second of silence before the file comes in.
- The granular synth plays one sample, with eight notes of up to 16 pieces each.
- The clip player works out the beats of a clip as 1, 2, 4, 8 and so on: set any other number by hand. A hit can be moved by up to a hundredth of a second when a clip is stretched, and a big stretch smears drums.
- A sample recorder holds two minutes at the most. The recording arrives a moment after the switch goes off: about an eighth of its length. The switch flicked by hand is a block of the sound card late, and from a letter column it is exact.

**Voices**

- VocalNoot sings English only. A word the dictionary does not have is read by its spelling, which often guesses names wrong: put it right in the full view.
- A breath of VocalNoot by a note or by `B` is always about a fifth of a second long, unless the next note of the track ends it. On a high note with a shut vowel ("see" on C5) an "s" is still louder than its vowel: turn "hiss" down further there.
- On VocalNoot the effect for a slide is `G`, not the `L` of mockup D03. A word that is put right is heard once its field is left. The dot of the mouth pad does not move with the vowel that the voice sings. The Sung column does not follow the delay of a note or swing, and does not show a line that runs on from the pattern before. There is no "Hear it" button: the note keys sing the slot that the full view shows.
- Where a slot of VocalNoot is sung a note for each syllable, the Sung column shows what is heard when the pattern is played from its top. Played from a row part of the way down, the first note that is heard sings the first syllable. What a track does after the last syllable is one switch for the whole module. A note key pressed in the pattern editor sings the syllable that a note in the row of the cursor sings. Where that note slides, the key sings the syllable that is held there, from its start, and a line goes on from it. While notes are recorded, and outside the pattern editor, the keys sing the syllables in turn.
- A VocalNoot or a UtaNoot in a project from before version 0.0.1 keeps the way its slots were sung: press "All slots" to have every slot sing a note for each syllable. Such a VocalNoot has "breaths" at nothing, so its commas are silent as they were and are no syllables: turn the knob up to have breaths.
- UtaNoot was made with two voice banks: "Meaty-chan CV+VV" (Japanese) and "Teto English".
- UtaNoot holds a long note by going forwards and back through the held part of the recording at half speed. That part is a quarter to half a second long in most banks, so a note that is much longer can be heard to waver.
- UtaNoot on an English bank builds each word from the pieces the bank has. Where a join was not recorded it uses the nearest pieces, and a consonant can come out weak or twice. A line of fast notes leaves out the start of some pieces. A piece can always be named by hand between slashes.
- UtaNoot reads Japanese (kana and Latin letters, no kanji) and English. A bank whose names are in neither is sung by the names of its pieces only. A bank with names in ARPAbet (Arpasing) is read by the same code as the English bank that was tried, but no such bank was tried.
- English words on a Japanese bank (UtaNoot, language "English") are rough. Japanese has five vowels, so "cat", "cut" and "cart" are all sung with "a". A consonant with no vowel after it gets a short vowel of its own: "street" is "su to ri to". "th" is sung as "s" or "z", and "l" as "r" unless the bank has an "l". An "r" after a vowel is not sung. A bank with more syllables ("ti", "fa", "she", "kyu", "vu") gives nearer words than a plain one. Japanese syllables on an English bank (language "Japanese") are sung with the English sounds that are nearest.
- In the words of a line, "di", "ti", "tu", "du" and "la" in Latin letters are the Japanese syllables "ji", "chi", "tsu", "zu" and "ra". The other sounds that some banks have under those names are sung when they are typed in kana ("でぃ") or by name between slashes (`/di/`), and English words use them where they fit.
- A voice bank is not kept in the project or in a saved group: the project names its folder or zip file, and a module from a saved group must be given its bank again. If the bank is moved, the module is silent and the Settings tab says that it is missing.
- In about a tenth of the pieces of the bank that was sung at three pitches, the pitch finder reads the recording an octave low. The note that is sung is still right, as measured, but such a piece can sound a little rougher than the others.
- All layers of AutoNoot are at the same place in the recording. It is for one voice at a time: chords in a recording are not taken apart. In a song with changes of key, its page with the notes shows them in the key of the first block that plays it (in pattern mode: in the key that the song starts in). Cutting the recording in the sample editor does not move what was done to its notes by hand.

**Effects, note effects and modulators**

- The notes for an arpeggiator go in a pattern of the arpeggiator, or are played to it from the keys. The patterns its source already has still play the source as before. The run starts when the first key goes down, not on the bar line, and it does not follow swing.
- A slide or an accent cannot be put on a note of an arpeggiator's run: the arpeggiator does not pass on the effect of a note. The bouncing ball does not either.
- No source gives the ratio of the track that the bouncing ball is named after: 0.75 is a guess that makes a fall last one bar.
- The chord generator plays the chord it is set to, and does not follow the key of the song.
- The output of the effects loop is 64 frames late (1.3 ms at 48 kHz), and the program lines the other sounds up with it. Bypassed, it passes input A on and sends nothing out: where an effect in its loop is late itself, input A then comes that much too early. An effect that is more than a second late is not made up for in full.
- The feedback tone of the Feedbacker follows a note with vibrato to within a few hundredths of a semitone, and a pure tone with no overtones less closely. With "tones" at 1, the note of a chord that rings is the one that was caught first, which is not always the loudest. A long hiss can start a tone near "voice". Its output can go a little over full level where a loud input is pushed hard into its tube stage with "volume" at 0 dB or more. It takes about 5 % of one core of the processor, and its output is 24 frames late.
- Two glitches with the same length of piece make the same choices at the same place in the song.
- The ducking of the delay and the carrier of the ring modulator use their second input when their switch says so, not by themselves when something is linked to it.
- The drum machine was measured in tests and was not listened to. The sounds of four of its kits are from the previews of Freesound, which are packed (Ogg Vorbis), and are packed once more in the program. `crates/noot-modules/kits/README.md` says how to make the kit files again from the files as they were uploaded. A note that a kit has no drum for is silent: "analog 1981" has no rimshot and no cowbell, "rhythm box 1978" no clap and no cowbell, "modern analog" no cowbell, and "acoustic" no rimshot and no clap. The decay of a piece is shown as 4.00 s when it is at the top of its range, where the piece rings as it was recorded.
- The visualizers were looked at in pictures of the program with a made test sound, and not with music.
  - A picture shows the sound as the program made it. The ear hears that sound later, by the delay of the sound card.
  - The spectrogram has 256 columns and 128 rows at any size of its box.
  - What a picture costs the processor was not measured. Each spectrum is worked out again for every frame of the screen.
  - While sound goes through a visualizer, its picture takes a new setting in with the next sound. With no sound card running, a changed setting shows only when sound runs again.
  - No visualizer is a level meter, a loudness meter or a tuner. The mixer view has the level and the loudness of the main output.
- The lo-fi effect was measured in tests and was not listened to: how its noises, its dropouts and its presets sound to the ear is not known. Its tape is a soft curve between two filters, and not a model of the magnet. Its noises stop half a second after the sound that comes in, so a tail of a reverb before it ends in silence with no hiss. With "mix" between the ends, the wow sweeps against the clean sound.
- The notch filter was measured in tests and was not listened to. It has up to 8 notches. A notch whose frequency is above 0.45 of the sample rate is left out.
- The waveshaper was measured in tests and was not listened to. It does not draw its curve. With the sharpest bend and a lot of drive, a high tone leaves false tones at about 1 % of its level: a quarter of what the distortion leaves.
- The reverb types "dungeon" and "cavern" were measured in tests and were not listened to. Their sub-bass swell has two parts: the sub-bass that the sound has (what is below 80 Hz), and a rumble of noise around 40 Hz that follows the level of any sound. The rumble has no pitch: it does not follow the note. How loud it is was set by measurement and not by ear.
- The low end of the reverb was changed after a report that very low notes rang with a metallic sound. A bass note now rings on at its own pitch in every type, and the bloom no longer rings at a pitch of its own. This was measured and was not listened to. The middle and the top of each type are as they were.
- The stereo spread was measured in tests and was not listened to. With the type "Haas", the two sides added to one do not give the sound as it was: the other three types do.
- The vocoder was measured in tests and was not listened to. Its wave inside plays one note and takes no notes from a pattern: for a tune or for chords, link a synth to its carrier input. A change of "bands" while sound goes through is heard as a short gap.
- The pitch shifter gives the sound back 25 ms late, and a low note that is moved a long way wavers a little.
- The multi-band compressor has three bands and no key input.
- The strongest tone that the envelope follower reads is the loudest one, which is not always the note that is heard. The reading is about a twelfth of a second late.
- A module that is bypassed still runs, so that its echo or reverb holds nothing old when the bypass ends. It still uses processor time: freeze a module to spare the processor.

**Modules, groups and panels**

- Since version 0.0.4 one thing has one name in every module: "transpose" and "tuning" are "pitch", the "level" of a gate is its "threshold", the "level" of the Overdrive and the Feedbacker is "volume". A project is not changed by this, and a preset or a MIDI setup that was saved with an old name still finds its setting. The rules for a new module are in the [guide to write a module](docs/WRITING_A_MODULE.md).
- The panels with groups are tall: the panel of the Simple synth needs a scroll in a window 1080 high.
- A page of the list of modules with many plugins scrolls, and has no search of its own: the command search and the browser find a plugin by its name.
- A group is put into another group, and taken out, by a button in its panel and not by dragging.
- All the sound of a group leaves by its one output. Modules that went to different places before they were put into a group all go to all of those places afterwards: to keep them apart, leave one of them outside the group. In a project from before groups had outputs this is done when it is opened, so such a project can sound different: undo takes the step back, and the group can then be taken apart.
- A link of notes or of a knob from inside a group to the outside is refused. One that is in a project from before is kept, and drawn as it was.
- The pan of a module and the pan of its link are added. A project from before version 0.0.1 that has both sounds a little different from before.
- A saved group takes its samples with it, but not its patterns, its loops or its long files.
- The versions of a module are built before they are needed: no module gets a new version until 1.0.0 is released. Every module is in a folder `v1` already. The piano has two versions to test the way. At a change of version, ports and sample slots are matched by their number, and a setting by its name, unit, range, curve and positions. A favourite is kept for one version. Nothing checks yet that a kept version still sounds as it did: [design/MODULE_VERSIONS.md](design/MODULE_VERSIONS.md) lists what is left for 1.0.0.

**Patterns and the song**

- Patterns are put together only where that does not change what is heard. Where it changes what is heard (a different swing, lines drawn in a pattern, variations played in turn), they are not put together, and the status line says why.
- The parts of a combined pattern beside the one in the editor are read only.
- A pattern has four effect columns at the most, and the number is for all its tracks. Two effects of the same kind in one row both act, and which of them wins is not defined.
- An effect is chosen from the list of effects with the mouse, and the help area does not list them.
- Which module the note keys play is not saved with the project: after a load, select the module again.
- There is no piano roll: "as heard" is shown in the tracker.
- A fit is a setting of the pattern: every block of the pattern is fitted alike, and a fit that is typed leaves the blocks at the length they had. Lines drawn in the pattern are stretched with it. An LFO or a delay that keeps time with the tempo follows the beat of the song, not the beat of a fitted pattern. So do the metronome and the count-in. The fit and "Start again on the bar" cannot be set for the block of a group.
- When play starts in the middle of the song, a letter column gives its last value above that place only in the patterns that play there. A value that an earlier pattern set, and that held into that place when the song played through, is not there.
- The cells of a letter column are the same in a pattern and in all its variations. A letter column is not drawn inside a block of the song or a slot of the launcher.
- Record in pattern mode writes notes. It does not write a knob into the column of its letter.
- A letter that moves a setting of a frozen module cannot be changed, and the cells of its columns cannot be: unfreeze the module first. The name of the letter can be changed.
- The Letters tab has no keys of its own, and the order of owners is changed with buttons, not by a drag.
- A project of an older version with parameter columns for more than 26 settings keeps the columns of the others. They play and can be typed into, and no new one can be made.
- The history steps of a project of an older version are not changed to letters. Where such a step does not fit the project any more (it changed a parameter column that is now the column of a letter), the history ends there: undo goes back less far, and the status line says so.
- A setting with an automation track goes back to its track when you turn its knob while the song plays with record off. To set it by hand, record the knob, delete the track or draw the line. While patterns play alone, the track does nothing and the knob has the setting.
- The song ends at the end of its last block. What an automation track does after that is not played. With record on, the song plays on past its end.
- A time that is held in beats has no automation track.
- Stems add up to the song, but for an effect on the whole mix that bends or squeezes the sound (distortion, compressor, limiter): it works on each file by itself.
- A frozen module is heard in the song only: not in pattern mode, the launcher, or from the note keys. Nothing that changes its sound can be changed until it is unfrozen, and that includes the tempo. The recordings stay in the folder of the project when a module is unfrozen.

**Recording, loops and the launcher**

- Recording notes in pattern mode goes into one pattern (with the keys split, use Capture). In pattern mode and in song mode it takes the tempo of the project and straight rows: with swing, or with a tempo that changes, notes are written a little off. A sound card that holds sound back for longer than one of its blocks records a little late: the snap window on the Settings tab covers some of that.
- A recording does not keep mute and solo, the faders of the mixer, or the tempo.
- In a recording into the song, a key that is down when the song goes round is let go on the last row of the loop. A change that is made by hand in the middle of a recording, such as a block that is added, splits the recording into more steps of undo than one.
- If record was switched on in the timeline and a knob with an automation track is turned in a recording from the launcher, undo takes the recording back in two steps.
- The delay of the sound card input can be one block more after some starts. Measure it again on the Settings tab if recordings lie late.
- A loop is 60 seconds at most. It follows a change of tempo by playing faster or slower, so its pitch changes too: to keep the pitch, put the loop in a clip player (the menu of the slot). Where the song jumps to a place inside a bar, the loops play on as they were. The echo of one square of the routing matrix cannot be cut off: it rings out.
- In the launcher a long audio file or a loop of the looper cannot be a slot, and the loop of the song is not used: after the last chord of the chord track there are no chords.
- On the headphones a slot, a scene or a pattern can be listened to. A loop of the looper, a long audio file and the preview of the browser cannot. "Outputs 3 and 4" needs a sound card that offers exactly four outputs. No such card was tried.

**Plugins and module files**

- Plugins were tested with small plugins made for the tests. Real ones were run in the engine on 2026-12-21, with a sine or a note going in and no sound card: all 109 LADSPA plugins of the SWH set, 105 LV2 plugins of the x42 set (44 more give no sound and were not run), the seven ZynAddSubFX effects and its synth, one CLAP effect and one VST3 effect. All started, and none gave a number that is not one. Their windows were not opened then. Save your project before you try a new plugin.
- Up to version 0.0.4, a new module of a VST3 or CLAP plugin was set to what the plugin gives as the default of each setting. Some plugins give 0 for every setting: Surge XT does, for 774 of its 775. Such a module started with every setting at zero. A new module is now set as a new plugin is. A module from before keeps its zeros, also in a saved project: add the plugin again. The program looks for plugins once more after this change, because what it kept of them held the wrong values.
- Surge XT (VST3) was tried with this on 2026-12-24, with no sound card and on a screen that nobody sees: a new module plays a note of its start patch, and its window opens and draws that patch. Its 775 settings are all in the panel of the module. They keep the names they had when the plugin was found, such as "FX A1 -": a plugin that gives its settings other names when its patch changes is not followed.
- A plugin can become late while it runs, for a reason that a new start does not keep. Surge XT Effects does: it is 32 frames late from the first block that is not 32 frames long. Such a plugin is started again once and then left to run. Its sound is late by that much, and the program does not make up for it.
- ZynAddSubFX gets ready in a thread of its own after it starts. A render that starts at once after the project is opened can miss its first notes: played from the sound card there is time enough.
- A LADSPA plugin with one channel is run twice, once for each side. A plugin that cannot run twice at once is wrong on one side: of the 109 that were tried, the impulse convolver of the SWH set. LADSPA has no word for what a setting is measured in, so a setting shows the bare number. The exception is a frequency that a plugin gives as a share of the frames a second: it is shown in Hz.
- A plugin that is not in a process of its own can still end the program. This happens if it crashes in a thread of its own, or spoils the memory of the program. One that hangs stops the program. In a process of its own, it stops the sound for two seconds and is then turned off.
- The window of a plugin on Linux is an X11 window beside the window of the program, also on Wayland: a plugin on Linux draws into nothing else, and an X11 window cannot be put inside a Wayland window. That it floats was tried in the Umbriel compositor 1.1.0 with no screen on 2026-12-25, and in no other window manager.
- The windows of LV2 plugins are shown if they are made for X11 or open by themselves, and not if they are made with GTK or Qt. MIDI controllers and the presets that come with a plugin are not passed on.
- On Windows only VST3 and VST2 plugins are hosted. VST2 ones are looked for in your own folders only. For VST3 the program looks in `%LOCALAPPDATA%\Programs\Common\VST3`, in `%CommonProgramFiles%\VST3`, in the folders of `VST3_PATH` and in your own folders. A plugin there is a folder or one file. A plugin has the same name in a project on both systems. There is no guard against a crash and no process of its own for a plugin on Windows: a plugin that crashes ends the program. A file is still tried in another run of the program when it is found, so a plugin that crashes as it loads is only listed with the reason.
- VST3 on Windows was tried under Wine on 2026-12-25. The tests of the VST3 host pass there with the test plugin built for Windows, and the program for Windows renders a project through that plugin. Surge XT 1.3.4 for Windows was tried by hand with no sound card: the program lists it with 774 settings, a new module plays a note of its start patch at the same level as on Linux, and on a screen that nobody sees its window opens inside a window of noot and draws that patch. The program for Windows, with a project that has the test plugin, opens its own window for four seconds and stops with no error.
- On Windows the window of a plugin is a window inside the window of the program, and nothing of the program can be drawn over it. So it is out of sight while the program asks a question, shows the list of modules to add or has a menu open, and it comes back after that. It can be dragged out of the part of the program that you see: "Close its window" and "Open its window" bring it back to the middle. A window that was taken out opens taken out the next time, until the program ends.
- The window inside the program was tried under Wine on 2026-12-25, with Surge XT Effects 1.3.4 for Windows, on a screen that nobody sees and with the mouse and the keys moved by a program. The window opened in the middle and drew the plugin. A drag by its title bar moved it. A drag on a knob of the plugin changed the setting in the plugin and in the project. The list of modules to add and the question about changes that are not saved were not covered, and the window came back after each. After a click in the program the keys went to the program. "Undock its window" made a second window, and the window manager closed it. "Dock its window" was tried in the program with an earlier build of this work, and by the test with this one. Expected, and not looked at under Wine: on a Windows machine the program does not draw while you drag the window of a plugin.
- Plugins for Windows on Linux: only VST3 and VST2 plugins, not CLAP plugins. The program runs no installer: install a plugin with Wine in the prefix that the Settings tab shows, or put its file into a plugin folder of that prefix, then press "Look again". The folders are `Program Files/Common Files/VST3`, `Program Files/Common Files/VST2`, `Program Files/VstPlugins`, `Program Files/Steinberg/VstPlugins` and `Common Files/Steinberg/VST2`, the same under `Program Files (x86)`, and `users/<name>/AppData/Local/Programs/Common/VST3`. Your own folders are looked through too. A plugin that is there for Linux and for Windows is used as the one for Linux.
- A plugin for Windows has a host of its own, which Wine starts when the module is made. The program waits for it: about a third of a second with no screen and two seconds on a desktop for Surge XT, and the screen of the program stands still for that long. The first start of Wine after the computer was started takes longer. In a new prefix, or after Wine was updated, Wine sets the prefix up first, which can take a minute: the program waits up to three minutes for that, once. A file that was not tried because Wine or the host was missing is tried again at the next look.
- The window of a plugin for Windows belongs to Wine. It cannot be put inside the window of the program. Wine gives it the class of the host, `noot-plugin-host-64.exe` or `noot-plugin-host-32.exe`: a rule of your window manager for `noot-plugin` at the start of the class matches these windows and those of the Linux plugins. A program for Windows cannot ask Linux for real-time scheduling, so the program asks for the thread of the host that plays the sound: the system first, then RealtimeKit.
- Plugins for Windows on Linux were tried on 2026-12-31, with Wine 12.0-rc2 on one machine. With the test plugins of this project built for Windows, as VST3 and as VST2, 64-bit and 32-bit: they are found, they have the settings of the Linux plugins, a VST3 sine sounds as the Linux one does (not more than 0.0001 apart) and a VST2 gain gives the same samples, words, moves and kept state come over, and a host that is ended takes only its plugin with it. With Surge XT 1.3.4 for Windows, by hand: it is listed with 774 settings, a note of its start patch plays at the level it has on Linux, its state of 50,247 bytes is kept, and its window opens and draws the patch on a desktop that nobody sees. In the Umbriel compositor 1.1.0 with no screen that window floats. Not tried: a real 32-bit plugin, a plugin that needs an installer, an account or a licence, the mouse and the keys in a window, a sound card, another version of Wine, a Wine whose program `wine` is the host itself (before Wine 10). The list of plugins to try by hand is [design/PLUGINS_TO_TRY.md](design/PLUGINS_TO_TRY.md).
- A drop-in module that writes to memory that is not its own can bring the program down: only loading a file is tried in a separate process. A new build of a file is used from the next start of the program. Only the modules of this project were tried as files.

**MIDI**

- The MIDI clock was tested with made-up pulses and through the MIDI of the system, and not yet with a real machine. The clock of every MIDI input that is listened to is followed, so only one of them must send a clock. A file that is played from the disk keeps its own speed. When the tempo of the clock leads the song half a second away from the file, the file jumps back to its place.
- Of a MIDI file only the notes, the tempos, the time signatures and the names of the tracks are read and written. Every track that is imported is played by a simple synth, or by a drum synth for channel 10: choose another module for it by hand. No file of another program was tried yet.

**The program**

- The program for Windows is built on Linux. Under Wine it starts and draws its window, lists the sound card outputs, and renders a song to the same file as the Linux program, or nearly the same: see S6.28 in the plan. It was also tried on a Windows machine. Not tried under Wine: sound in, MIDI and drop-in module files. Of the plugins it hosts VST3 and 64-bit VST2: see "Plugins and module files" above. It does not ask Windows for a higher priority for the audio thread. It does not know the folders of Windows: the settings are in a folder `noot` in the folder it is started from unless `--config` names one, and the file lists start at the top of the drive.
- Several processor cores are off until you choose them on the Settings tab. They were tried for seconds at a time on one machine, and not through a long set. A render uses one core for each file.
- Text was checked for fit at 1920 by 1080 and at 1366 by 768, at 100 %. In a window under about 1470 points wide the transport leaves out "Lock", "Panic" and "KEYS PLAY" (they keep their keys), and under about 1320 the processor meter. A window under about 1150 points wide loses buttons at the right of the transport and of the tool bars. The top bar keeps its tabs whole there: it leaves out the Light and Dark switch first (the Settings tab has it too), then file buttons from the right. The biggest text (150 %) in a window of 1280 pixels is such a window. A long name that you give is cut off with no mark that it is cut.
- The whole program was reviewed as a user meets it on 2026-12-21: the report is in [`.unslop-anything/visits`](.unslop-anything/visits/). Three of its findings were put right. The others are open. The biggest: the program gives a screen reader nothing, a control with no command (a knob, the choices on the Settings tab) is reached with the pointer only, a failure is shown in the same small line as every other message, and files cannot be dropped onto the window.

### Small faults that the review found and that are not put right yet

The code was reviewed on 2026-12-20 and 21. The faults that matter were put right then, and eighteen of the small ones on 2026-12-23 (S6.58). These are left: each is small, or needs a damaged file or an unusual set-up to be met. The notes of the review, with the place of each in the code and ideas for improvements, are in `design/review`.

Plugins:

- A plugin in a process of its own that hangs while a large state is sent to it can hang the program.
- A plugin whose list of ports and settings is longer than about 128 KiB of text cannot be put in a process of its own.
- If one plugin of a CLAP or VST3 file cannot be made, none of the plugins of that file is listed.
- A plugin in a process of its own that does not answer can leave values that are not numbers in its settings.
- A plugin in a process of its own that crashed keeps a little memory until the program ends.
- Looking for plugins does not end if a plugin starts a program of its own that keeps running.

Samples, files and the command line:

- The readers of voice banks and SoundFont files trust the sizes that a file gives: a damaged file can use a lot of memory.

Modules and sound:

- A plucked string with the longest ring time does not always go fully silent.
- The flanger, the chorus, the sine, the compressor and the multi-band compressor take their settings once a chunk: a setting that is moved fast can be heard to step.
- After a bypass, the pieces of a live effect (glitch, stutter and the like) can be off the beat. A tape stop that is asked for within 2 ms of a restart leaves the dry sound playing.
- A loop that is closed on the beat after less than a quarter of a beat can get no length. This was found by reading the code, and did not happen in a test.
- A sample that is not a number from a module is passed on to the next module: only what comes from plugins is cleaned.

Screens and keys:

- Changing the rows to the beat moves each note to its new row, but leaves delays and the numbers of `Q`, `C` and `S` as they are. They are parts of a row, so their timing changes with the length of a row.
- On a keyboard that is not laid out like a US one, a key with no command can run the command of the key at the same place on a US keyboard: Ctrl+Y on a German keyboard is Undo.
- The tempo field is dragged and stepped from the tempo of the project, not from the tempo it shows after a change of tempo in the song.

### Stage 6 - open it up

- Plugins: real plugins tried with their windows (the rest of S6.3). The names of settings that a plugin changes.
- Windows plugins on Linux, through Wine (S6.110): built, and tried with one real plugin. Left: the free plugins of [design/PLUGINS_TO_TRY.md](design/PLUGINS_TO_TRY.md) tried by hand, CLAP plugins for Windows, and the wait of the screen while a host starts. How it is made is in [design/WINDOWS_PLUGINS_ON_LINUX.md](design/WINDOWS_PLUGINS_ON_LINUX.md). The bridge of pull request 4 for 32-bit VST2 plugins is used by the program for Windows only.
- Sync: left out for now, as asked on 2026-12-18: the JACK backend, JACK transport and Ableton Link.
- The versions of a module (S6.57), before 1.0.0: a check that a kept version still sounds as it did, and favourites kept for a module and not for one version. A fix of a fault that can be heard in an older project is decided each time: into the old version, or a new version ([design/MODULE_VERSIONS.md](design/MODULE_VERSIONS.md), section 6).
- The program for macOS (S6.74) built and tried on a Mac: see [For macOS](#for-macos-not-built-yet). After that: plugins, real-time helper threads, the folders of macOS, an application with an icon, a download.
- The program for Windows (S6.28) made to use the folders of Windows. Plugins on Windows: the other three kinds, the guard against a crash and the process of its own for a plugin.

### Later

Piano roll view, touch screens, import of the songs of old tracker files (their samples can be loaded now), MPE, other tunings, other scales as keys, percussion of the orchestra that has no pitch, a section of many string players.

## Licence

Copyright 2026 Neil Duff-Howie.

NootTracker's own code is under the Apache License, version 2.0. The full text is in the file `LICENSE`, and the copyright line is in the file `NOTICE`. In short: you can use it, change it and pass it on, also in a product of your own. You must keep the licence and its notices with it, and say what you changed. It comes with no warranty.

What comes with it from others:

- The fonts Montserrat and Inconsolata, under the SIL Open Font License. Their notices are in `crates/noot-ui/fonts`.
- The list of English words that VocalNoot and UtaNoot sing from, made from the CMU Pronouncing Dictionary. Its notice is in `crates/noot-sung/data/LICENSE`.
- The drum sounds of the drum machine. All are in the public domain (CC0): recordings that people put on Freesound, and for the kit of real drums the samples of Sonic Pi. `crates/noot-modules/kits/README.md` names each sound, where it is from and who recorded it.
- The Rust libraries it is built from. Each has one of the licences that `deny.toml` allows (MIT, Apache 2.0, BSD, ISC, Zlib, Unicode), and `cargo deny check licenses` checks that. All of them can be passed on with a program under Apache 2.0.
- The plugin formats. What the program knows of CLAP and VST3 comes from two of those Rust libraries (`clap-sys` and `vst3`, both under MIT or Apache 2.0). The hosts of LV2 and LADSPA plugins were written from the descriptions of the formats, and have no code of their header files.

No SoundFont file, plugin or voice bank comes with the program, and no sample but the drum sounds.
