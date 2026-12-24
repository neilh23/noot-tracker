# noot

<img src="assets/logo.svg" alt="The logo of noot: a penguin that wears headphones" width="160">

A modular music studio with a tracker at its heart. Modules (synths, samplers, effects, modulators) are linked together on a floor, played from tracker patterns, and arranged on a song timeline with a chord track.

![The module editor: modules linked together on the floor. The dashed lines are an LFO that moves three knobs](docs/images/lfo.png)

The project name is NootTracker. The program calls itself noot. It is written in Rust, for Linux, with a first build for Windows.

**This is version 0.0.3.** New since version 0.0.2: record in the song view, the Rave synth, the bouncing ball, "play on" for the beat slicer, a held button that stays down (and with Shift stays down after the click), and timpani that are an octave lower and less like metal. A project with timpani plays them an octave lower in this version. The source is newer than version 0.0.3: it has the EDM Bass (a bass synth for wobbles, bass drops and the donk) and the Metal drums (a kit of twelve pieces of metal that are hit), its list of effects shows what each effect does in full, and its browser does not look through a folder that holds the source code of noot. The two downloads are version 0.0.3 and have none of these. Version 0.0.3 opens the projects of versions 0.0.1 and 0.0.2. Version 0.0.1 does not open a project that a later version saved. Until release 1.0.0, we cannot promise that the modules stay as they are. A module can change from one version to the next, and such a change can break a song that was made with an older version: it can sound different, or not play as it did. From 1.0.0 on, a module that changes in such a way is to keep its older version beside the new one. The way to do that is built: [design/MODULE_VERSIONS.md](design/MODULE_VERSIONS.md).

| To read | What it is |
|---|---|
| [docs/MANUAL.md](docs/MANUAL.md) | The manual: how to use the program, by subject, with pictures |
| [docs/TOUR.md](docs/TOUR.md) | A tour of everything, step by step |
| [docs/REFERENCE.md](docs/REFERENCE.md) | Every module with its settings, every effect, every command and key. Written by the program |
| [REQUIREMENTS.md](REQUIREMENTS.md) | What the program must do |
| [design/](design/README.md) | How it is built, and the screen mockups |
| [design/IMPLEMENTATION_PLAN.md](design/IMPLEMENTATION_PLAN.md) | What is built so far, package by package, with the limits of each |

## What it looks like

**Patterns.** A tracker grid for each module: notes, volume, up to four effects on a note, columns that move any knob, variations that follow their original, and chords that patterns follow.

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

Version 0.0.3. Work in progress, and usable: a song can be written, recorded and rendered with the modules that come with the program. Stages 0 to 5 of the [plan](design/IMPLEMENTATION_PLAN.md) are done, and most of Stage 6. What is not done, and the limits of what is, are under [What is still to do](#what-is-still-to-do).

Three things to know before you start:

- Much of the sound was set by measuring, and nobody listened to some of it yet: the Drone with its slower default, the effects loop, the Feedbacker, the woodwind, the brass, the timpani since they got their sub-bass, the bowed strings since the setting "player" was added, UtaNoot with a Japanese bank, and the sample recorder.
- It hosts CLAP, LV2, VST3 and LADSPA plugins on Linux. The real plugins that were tried were run without a sound card, and nobody listened to them: see the limits below.
- The program for Windows was tried under Wine only, never on a Windows machine, and it hosts no plugins.

## Download

The program, already built, as one file for each system:

| System | File | Size |
|---|---|---|
| Linux, x86-64 | [noot-linux-x86_64.tar.xz](downloads/noot-linux-x86_64.tar.xz?raw=true) | 7.9 MB |
| Windows, x86-64 | [noot-windows-x86_64.zip](downloads/noot-windows-x86_64.zip?raw=true) | 9.1 MB |

Unpack the file and start the program that is in it. Nothing is installed. Beside the program are a short note, the licence, and the licences of what is inside the program from others.

- **Linux:** `tar xf noot-linux-x86_64.tar.xz`, then `noot-linux-x86_64/noottracker`. The program needs glibc 2.35 or newer (Ubuntu 22.04, Debian 12 and later), the ALSA library, and a graphics card with a Vulkan or OpenGL driver.
- **Windows:** unpack the zip file and start `noottracker.exe`. The program was tried under Wine only, never on a Windows machine, and it hosts no plugins. With no folder named, it keeps its settings in a folder `noot` in the folder it is started from.
- Both were built on 2026-12-24 from the source with the tag `0.0.3`, and each says `0.0.3` with `--version`. A later change to the source is not in them until they are made again: see [Passing it on](#passing-it-on).
- The two files were unpacked and tried on the machine that built them. Each prints its version and its help, renders a test song to the same file as the release build, and opens its window. Each renders a project with a Rave synth, a bouncing ball and timpani, and opens its window with it. The Linux program renders that project to the same file as the release build. The render of the Windows program differs from it in 21 samples of 795,472, each by the last bit of 24: too little to hear. The cause was not looked for. The Windows program was tried under Wine. Nobody tried them on another machine yet.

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
- Presets that come with a module, chosen in its full view.
- Versions of a module. A module can be kept as it was beside a newer version of itself, so that an old song plays as before. The lists offer the newest version. A project keeps the version of each module, the box of an older version says so, and "Versions" at the bottom of the full view changes the version.
- A help page for each module.
- The list for adding a module, and the browser, show the modules in groups by what they do.

### Modules

The [reference](docs/REFERENCE.md#modules) has every module with all its settings.

| Group | Modules |
|---|---|
| Synths | Simple synth. Drum synth (kick, snare, two hats, clap, three toms, rimshot and cowbell, with five kits). Metal drums (a kit of twelve pieces of metal that are hit, each worked out from a model of how it rings: a barrel, a bar, a lid, a chain, a can, three pipes, a plate with its tick, an anvil and a sheet, with a beater from a soft mallet to a steel hammer, a bend of the pitch after a hard hit, and loose parts that rattle). Plucked string and tuned percussion (both worked out from models, not recordings: the tuned percussion is a marimba, a xylophone, a vibraphone, a glockenspiel, a celesta, tubular bells or timpani, which are kettledrums from a model of the skin, with rolls and a sub-bass). Piano (a grand piano worked out from a model: hammers, two or three strings to a key, a board, dampers and a pedal). Bowed strings (a violin, a viola, a cello or a double bass, worked out from a model: a bow that grips a string and lets it slip, the body of each instrument, vibrato, slides and plucked notes). Woodwind (a flute, a piccolo, an oboe, a cor anglais, a clarinet, a bass clarinet or a bassoon) and brass (a trumpet, a French horn, a trombone or a tuba): both from the overtones that were measured for each instrument at each loudness, with a tongue, air, vibrato and slurs. Drone (a sound that is held and changes slowly: eight tones to a note, each two sines a little apart, steered by a place on a map of tension and light, with unrest and grit, times in beats and rates from 0.001 Hz). Rave synth (the stabs and hoovers of rave records: one key plays a chord of saws, pulses and subs, a switch makes the chord a recording that other keys play faster or slower with the rate and the bits of an early sampler, and a pad has the filter and the pitch bend). EDM Bass (one bass note at a time, two octaves under its key, for the wobbles of dubstep, bass drops and the bounce basses of hard dance records: saws, squares and an FM tone through a low-pass, a band-pass or a vowel filter that a wobble opens in time with the song, a drive, a clean sub that goes round both, a pitch that falls to its note, and presets from a wobble to a donk). Acid synth (a bass synth with slide and accent on a note). FM synth (four operators in eight arrangements). Wavetable synth (a tone read from a table of wave shapes, with a position that moves through the table). Organ (nine drawbars, a click, percussion and a turning speaker). Chip synth (pulse, triangle and noise, with a fast arpeggio). Noise source (white, pink and crackle, through a filter). Sine |
| Sample-Based | Sample player. Beat slicer (each note plays one slice of a loop, to the next marker or, with "play on", on through the loop until the next note). Clip player (eight loops that keep to the tempo, with their pitch kept or not). SF2 player (instruments out of SoundFont files). Long file player (a long wav file played from the disk, placed in the song by its blocks). Granular synth (clouds of small pieces of a sample) |
| Other Input | Sound card in. Looper (eight slots, with layers, half and double speed, and backwards). MIDI out |
| Voice Manipulation | VocalNoot (sings the words typed into its slots, as lines with their own tune or one syllable for each note of a track, with a breath at each comma, and with a mouth that can be moved while a note is held). UtaNoot (sings typed words with a recorded voice from a UTAU voice bank, Japanese or English, and is used like VocalNoot). AutoNoot (a recording of a voice with its notes put on new pitches, by hand or by a pattern, in layers, with jumps to places in it) |
| Dynamics | Compressor (with a key input for side-chain). Multi-band compressor. Limiter. Gate |
| EQ and filter | Filter. Six-band EQ |
| Delay and reverb | Delay (with characters that are switched on: tape, digital, dub, duck, reverse). Reverb (room, chamber, hall, plate, spring, cloud, shimmer, bloom) |
| Drive | Distortion. Fuzz. Overdrive. Feedbacker (the feedback of a loud guitar amplifier, with no real sound fed back: tones ring at overtones of the notes that come in, a pad rides the input against the feedback, a button that is held makes it swell, and both go through a tube stage). Bit crusher |
| Modulation effects | Chorus. Flanger. Phaser. Ring modulator. Pitch shifter |
| Live effects | Beat repeat, with a button that is held. Glitch and tape stop, each with a switch or a chance to play. Effects loop (sends a sound out through other modules and mixes what comes back with it: a pad fades between two inputs and from dry to wet, and a button that is held leaves the effects to ring out alone) |
| Note effects | Arpeggiator, chord generator and bouncing ball. They turn held notes into a run, each note into a chord, or each note into hits that come faster and faster as a ball bounces, and play any source along a note link |
| Utility | Stereo width. Mixer. Splitter. Routing matrix (eight sounds to four places, in a grid) |
| Modulators | LFO (sine, triangle, saw, square, pulse, random). ADSR envelope (started by notes, with an inverse switch for ducking). Step sequencer. Drawn curve. Envelope follower (peaks, RMS or the strongest tone). Level gate. Note to value. MIDI CC. Maths |
| Outputs | Sound card out. Sample recorder (records what comes into it into a sample slot of another module, by a switch that a pattern can flick) |

### Pattern editor

- A tracker grid with note, volume, effect, pan, delay, fine tune, chance and condition columns.
- One to four effect columns for each track, so a note can have several effects. "+ Track" after the last track adds a track.
- Effects for every module: delay, cut, retrigger and set panning. A list shows the effects that can be typed, with what each number means.
- An effect letter that the module does not have is not taken. One that is there all the same is drawn struck through.
- Parameter columns, and a lines view.
- Variations with ghost notes.
- "As written" and "as heard". Chord helper and scale lock.
- Copy, paste, transpose, fill, stretch and humanise.
- A selection is dragged with the mouse. The pattern is held still, and scrolls slowly at its edges.
- A drag up or down on the number of a volume or an effect turns the number.
- The numbers of the panel can be typed. The rows to the beat are halved and doubled.
- Notes are recorded as they are played, with their timing.
- A Sung column in the tracks of a VocalNoot shows the syllable that is sung on each row.
- Beside the pattern of an AutoNoot: the pitch that was recorded and the pitch that is heard.
- A track can be played by one module of a group only.
- Right click a pattern in the list to copy or move it to another module or group.
- Mute, solo and bypass for the module of the pattern.

### Song editor

- Lanes of blocks, sections, tempo changes, a loop, time signatures, and a choice of how blocks are drawn.
- A chord track, keys and key changes, and a chord progression editor with the circle of fifths.
- Patterns that follow the chords.
- One lane for a group.
- The blocks of a long file player draw the wave of the file.
- Polymeter: a block shows where its pattern starts again, and after how many bars it lines up with the song. A block can start its pattern again on the bar.
- Fit: a pattern can be fitted to other beats of the song (three against four).
- Automation tracks: a line across the whole song for one setting, drawn with the mouse in a row under the lane of its module. Right click a knob and choose "Automation track in the song".

### Samples

- A sample editor: trim, cut, paste, fades with a length, reverse, normalise, gain, rate, bits, and a loop with crossfade.
- Slice markers found with a sensitivity slider. Slices are selected and edited one by one.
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
- Record in the song editor starts the song at the cursor and records into it: the knobs you turn (in any view) become automation tracks, and the notes you play become variations of the patterns. With a loop set, the song goes round the loop, and each time round plays what the times before recorded. Shift and a click starts at the start of the loop, or of the song.
- With a sample recorder, while the song plays: into a sample slot of a sample player, clip player, beat slicer, granular synth, wavetable synth or AutoNoot.

### Loops

- Loops are recorded on the beat into the slots of a looper. The first loop can set the tempo.
- Every loop is kept in the project as a take, and goes on from there as a sample.
- The Loop station template has all of it linked, with a view to play it from.

### Launcher

- The second view of the song editor: patterns started and stopped by hand, on the bar, in slots and in scenes.
- What happens after a set number of times round can be chosen: the next slot, a random one, another variation, or stop.
- Record in the launcher clears the song and writes a new one from what you do: the slots you start become blocks, the knobs you turn (in any view) become automation tracks, and the notes you play become variations of the patterns. The program asks before it clears the old song.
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

- CLAP, LV2, VST3 and LADSPA plugins are modules. Those of the first three kinds have their own windows.
- A LADSPA effect with one channel is run once for each side, so a stereo sound stays stereo.
- Plugins are looked for in the usual folders and in folders of your own, when the program starts.
- What a plugin keeps is in the project, in undo and in presets.
- A plugin that crashes is turned off, and can be started again from its panel. From then on it runs in a process of its own, where it cannot harm the program. Any plugin can be put there with "In its own process" in its panel.

### Projects and render

- Project files with the full undo history inside, snapshots, and upgrade from every older save format.
- Render to wav, flac or ogg, as one file or in stems, with dither, normalise, tail, fade and trim.
- Freeze: a recording of a module is played in its place, to spare the processor.
- Import and export of MIDI files.

## Requirements

- Linux. Sound goes out and comes in through ALSA (PipeWire and PulseAudio are reached through their ALSA devices).
- A graphics card with a Vulkan or OpenGL driver.
- Rust, installed with [rustup](https://rustup.rs). The toolchain is pinned in `rust-toolchain.toml` (1.100.1 with rustfmt and clippy), and rustup fetches it on the first build.
- A C compiler, `pkg-config` and the ALSA development files. On Debian or Ubuntu:

  ```sh
  sudo apt install build-essential pkg-config libasound2-dev
  ```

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

A program for Windows can be built on Linux. It was tried under Wine only, never on a Windows machine, and it hosts no plugins: see the limits below. It needs the Rust target for Windows and the MinGW compiler:

```sh
rustup target add x86_64-pc-windows-gnu
sudo apt install gcc-mingw-w64-x86-64-posix
cargo build --release --target x86_64-pc-windows-gnu -p noottracker
```

The program is then `target/x86_64-pc-windows-gnu/release/noottracker.exe`. It needs no other file beside it. On Windows, start it with `--config` and a folder for its settings: with no folder named, it keeps them in a folder `noot` in the folder it is started from.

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

**The version.** The program takes its version from git when it is built: `git describe --tags --always`. Built from the commit that has the tag `0.0.3`, it is version 0.0.3. Three commits later it is `0.0.3-3-g1a2b3c4`, which names the commit. The start screen, "About noot" (a click on the name of the program in the top bar) and `--version` show it. Changes that are not committed do not show in it. Source that is not in git has the version in `Cargo.toml`. For a new version: set `version` in `Cargo.toml`, commit, give the commit a tag with the same number, and make the two downloads from that commit.

The two files under [Download](#download) are made by one script, from the top folder of the project:

```sh
sh downloads/make.sh
```

It builds both programs with the profile `dist`, and packs each with `downloads/README.txt`, the licence, the notice and a file `THIRD-PARTY.txt`: the licences of the fonts, of the word list and of the Rust libraries (collected by `downloads/third-party.py` from the packages on the build machine). The script keeps the names of the folders of the build machine out of the programs. A plain build holds several hundred of them, with the name of the user in each, in the messages for a crash. The script stops if it finds one.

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
| Space | Play or stop |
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

- A project is one `.noot` file (SQLite inside). It holds the song, its samples (unless the project keeps them in a folder beside it) and the whole undo history. The save format has a version number, now 44. Recordings are wav files in a folder beside the project. A file in any older format is upgraded when it is opened. A file from a newer version of the program is refused, with a message that says which version it needs.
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
| `noot-plugins` | Hosts CLAP, LV2, VST3 and LADSPA plugins, with a guard against a crash and a process of its own for a plugin |
| `noot-ui` | The screens (egui) |
| `noottracker` | The program: window, sound card, command line |
| `dropin-tremolo` | An example of a module of your own, built as a file of its own |
| `dropin-sine` | The built-in sine as a file of its own, for the tests |
| `test-plugin` | A plugin in each of the four formats, for the tests |

Beside the crates: `docs` holds the manual, the tour, the reference and their pictures, `design` holds how the program is built, `assets` holds the logo, and `downloads` holds the two packed programs and the script that makes them.

A module in a file of its own goes into the modules folder: `modules` in the folder for settings. The Settings tab shows the folder and what is in it. [design/MODULES.md](design/MODULES.md) tells how to write one. To try a file without the folder:

```sh
cargo build --release -p noot-tremolo
target/release/noottracker --module target/release/libnoot_tremolo.so
```

## What is still to do

The [plan](design/IMPLEMENTATION_PLAN.md) has every package with its size, its details and its limits. Stages 0 to 5 are done. What is left of Stage 6 is listed [below](#stage-6---open-it-up), after the limits of what is done.

### Limits of what is done that a tester will notice

Each package in the plan lists its limits. The ones most likely to be met:

- The SF2 player does not read the modulators of a SoundFont file, and the pitch wheel and the sustain pedal do nothing to it. It has no chorus or reverb of its own: link it to those effects. Its sound was not compared by ear with another player.
- The list of instruments marks the one that is loaded by its name. On another machine, load the SoundFont file again before choosing another instrument.
- A beat slicer has no pads view and no settings for each slice, does not stretch slices to the tempo, and has no "Pattern from slices".
- A beat slicer in a project saved before today keeps its first slice on C-3: set "first note" to 60 for C-4. A slice lights up in the sample editor while its key is held, not for as long as it sounds.
- A group is put into another group, and taken out, by a button in its panel and not by dragging.
- All the sound of a group leaves by its one output. Modules that went to different places before they were put into a group all go to all of those places afterwards: to keep them apart, leave one of them outside the group. In a project from before groups had outputs this is done when it is opened, so such a project can sound different: undo takes the step back, and the group can then be taken apart.
- A link of notes or of a knob from inside a group to the outside is refused. One that is in a project from before is kept, and drawn as it was.
- A module with a pan whose link has a pan too sounds a little different from before: the two are added now.
- Patterns are put together only where that does not change what is heard. Where it changes what is heard (a different swing, lines drawn in a pattern, variations played in turn), they are not put together, and the status line says why.
- AutoNoot was tested by its numbers on a few words of a real speaker, and was tried by ear once. Its jumps and the layers beside its own notes were not heard yet. All layers are at the same place in the recording. It is for one voice at a time: chords in a recording are not taken apart. In a song with changes of key, its page with the notes shows them in the key of the first block that plays it (in pattern mode: in the key that the song starts in). Cutting the recording in the sample editor does not move what was done to its notes by hand.
- The plucked string and the tuned percussion read most of their settings when a note starts. Turning a knob changes the next note, not the ones that are ringing. The ring time and the box of the string, and the motor of the vibraphone, are heard at once.
- The notes for an arpeggiator go in a pattern of the arpeggiator, or are played to it from the keys. The patterns its source already has still play the source as before. The run starts when the first key goes down, not on the bar line, and it does not follow swing.
- A slide or an accent cannot be put on a note of an arpeggiator's run: the arpeggiator does not pass on the effect of a note. The bouncing ball does not either.
- The EDM Bass is new (S6.61). The user listened to it on 2026-12-24: the donk and the hardbass were "close, but need to have a punchier sound". Their punch was then set by figures (S6.62), and nobody listened to them again, or to the other ten presets. It is set by the figures of published patches where there are any, and by choice where there are none. No source says which preset of the Yamaha TX81Z the donk was, so the donk is a published FM recipe with amounts that are a choice. No source gives a recipe for hardbass: that preset is a harsher donk by choice. The reverse bass and the hard kick go by pages with no author that do not agree. The vowels of the vowel filter are those of a bass singer. Its wobble starts again with each note and does not keep its place in the song. It plays one note at a time. The reasons are in [design/EDM_BASS.md](design/EDM_BASS.md).
- Every module was reviewed on 2026-12-24 (S6.64): [what was found](design/MODULE_REVIEW.md), and the [style guide](design/MODULE_STYLE.md) that came from it. Some settings have new names, so that one thing has one name in every module: "transpose" and "tuning" are "pitch", the "level" of a gate is its "threshold", the "level" of the Overdrive and the Feedbacker is "volume". A project is not changed by this, and a preset or a MIDI setup that was saved with an old name still finds its setting. The panels with groups are taller: the panel of the Simple synth needs a scroll in a window 1080 high.
- What the review changed in the sound was not listened to: a cut and a pan for a note of the Sine, a new volume for a piano note that sounds, and the pan of an organ note while the speaker turns. The organ with no pan sounds as before, sample for sample.
- The review left some things as they are, each with its reason in [the review](design/MODULE_REVIEW.md): the attack and the release of the Sine take about four times as long as they say, one note of a new module is not equally loud in every source (the Brass is the loudest, the Acid synth the quietest), and "tone", "drive" and "ring" do not have the same unit in every module.
- The Metal drums are new (S6.63). Nobody listened to them: they were set by figures and by pictures of their sound. The overtones of the bar, the pipes, the barrel, the plate and the sheet are those of theory or of measurements. Those of the lid and the can are the values of one source each, and those of the anvil are a choice: no measured anvil was found. The pitches, the ring times, the pairs of tones that beat, the rattle and the shimmer of the sheet are choices. A piece has at most 14 overtones, where real scrap metal has hundreds, so a piece can sound cleaner than scrap. The reasons are in [design/DRUM_SYNTHS.md](design/DRUM_SYNTHS.md), which also suggests three more drum synths that are not built: an FM drum, an electronic drum of a tone, a noise and a click, and a kick.
- The Rave synth is new (S6.60). The user listened to it on 2026-12-24 and found it good. It is set by the figures of published copies of the hoover patch where there are any, and by choice where there are none: no source gives the times of the hoover in seconds, the range of its pitch bend, or the rate of the wave that moves its pulse width. The sampler setting holds samples and cuts bits, and makes a higher note shorter and brighter. It is not a model of one machine. The reasons are in [design/RAVE.md](design/RAVE.md).
- A beat slicer with "play on" on (S6.60) plays on from a slice through the rest of the sample as it is. It does not go round at the end of the sample, and nobody listened to it.
- The bouncing ball is new (S6.60). The user listened to it on 2026-12-24 and found it good. No source gives the ratio of the track that it is named after: 0.75 is a guess that makes a fall last one bar.
- On the acid synth, a note that slides and is accented is G01 or A01: a number that is not 00 on either effect means both. The synth has no presets, and was not compared by ear with the original.
- The FM synth is as bright at the top of the keyboard as at the bottom. A hard bend on a high note gives rough tones that are not in tune with it. Its presets were not tuned by ear.
- VocalNoot sings English only, and its voice was not tuned by ear: how well the words can be made out is the first thing to test. A word the dictionary does not have is read by its spelling, which often guesses names wrong: put it right in the full view.
- The breaths of VocalNoot were listened to once, and then made brighter and shorter. That second version and the "hiss" knob were not listened to: how loud they are and how they sound was set by figures. A project from before has "breaths" at nothing, so its commas are silent as they were and are no syllables: turn the knob up to have breaths. A breath by a note or by `B` is always about a fifth of a second long, unless the next note of the track ends it. On a high note with a shut vowel ("see" on C5) an "s" is still louder than its vowel: turn "hiss" down further there.
- On VocalNoot the effect for a slide is `G`, not the `L` of mockup D03. A word that is put right is heard once its field is left. The dot of the mouth pad does not move with the vowel that the voice sings. The Sung column does not follow the delay of a note or swing, and does not show a line that runs on from the pattern before. There is no "Hear it" button: the note keys sing the slot that the full view shows.
- Where a slot of VocalNoot is sung a note for each syllable, the Sung column shows what is heard when the pattern is played from its top. Played from a row part of the way down, the first note that is heard sings the first syllable. What a track does after the last syllable is one switch for the whole module. A note key pressed in the pattern editor sings the syllable that a note in the row of the cursor sings. Where that note slides, the key sings the syllable that is held there, from its start, and a line goes on from it. While notes are recorded, and outside the pattern editor, the keys sing the syllables in turn.
- The piano sounded too much like a plucked string when it was first listened to. What was changed for that (S6.29) was found and set by figures against recordings of single notes of one real grand piano. Listened to again on 2026-12-21, it "sounds very good". If it is too much like a plucked string for you, turn "sing" up, "lid" down or "hardness" down, and "knock" up for more of the blow. Known from the figures: from middle C to the C above it, the overtones start 4 to 8 dB stronger next to the first tone than on the real piano, so these keys stay a little brighter. Soft and medium notes are brighter than the real ones between 3 and 6 kHz. The low and middle keys still die away a little sooner than the real ones in their first half second (the C below middle C by 10 dB, the real one by 5), and the first tone of the low keys is stronger.
- The piano has no pedal that is half down, no soft pedal and no middle pedal. The strings that sing along with the pedal down are one ring for the whole piano, not a string for each key: a key that is held down without the pedal does not sing along with other notes.
- The piano reads the felt, the unison, the stretch, the ring, the width, "sing" and "lid" when a key is struck. Turning those knobs changes the next note. The pedal, the resonance, the body, the knock and the volume are heard at once.
- The sustain pedal of a MIDI keyboard does not move the pedal of the piano by itself: it has to learn it once ("MIDI learn" on the name of the switch). No pattern column moves the pedal.
- The bowed strings were listened to once (2026-12-21, see the next line), and not since they were changed. Their strings, bodies and levels were set by figures against recordings of single notes of real instruments, all played loud (bowed: 95 notes of a cello, 53 of a double bass, 39 of a viola and 37 of a violin. Plucked: 97 of a cello and two or three of each of the others). How they sound is the first thing to try. Known from the figures: pitch is within about 5 cents over the range of each instrument, and up to 8 cents flat with the bow at the bridge and pressed hard. A few of the highest notes of the violin (above about 1200 Hz) have a faint false tone under them (29 to 34 dB under the note) when the vibrato is off.
- The bowed strings sounded "a little synthetic" when they were listened to (2026-12-21). The setting "player" was added for that, and set by figures against the recordings: in a real held note the level moves by about 0.4 dB over a second or so and by 0.3 dB a few times a second, and the pitch by about a cent. Before, the model moved by 0.02 dB and 0.2 cents. With "player" in the middle it moves as the recordings do (0.4 dB, 0.3 dB, 0.6 to 0.9 cents), a vibrato is 6 % uneven in speed and 13 % in depth, and no two strokes swell or land alike. Nobody listened to it after that. At 0 the module sounds as it did.
- A bowed note starts in the clean movement of a string that is already bowed, and swells from nothing. With a player the hair scratches a little more as a stroke starts, but there is no bite, and the bow does not change direction in a long note. A plucked note dies away at one rate: a real one falls fast at first and then slowly, so the end of a plucked note is too short. The recordings have no soft notes. So how the tone changes from soft to loud, and with the place and the pressure of the bow, was set by judgement and not by figures.
- The bowed strings read the place of the bow and "play" when a note starts. Another instrument that is chosen stops the notes that sound. Only a note at the pitch of the lowest string is played on an open string: every other note has a finger on it. No more than 8 notes sound at once, and nothing is done to make a chord sound like several players.
- The woodwind and the brass are new (S6.49), and nobody listened to them. Their figures, and those of the timpani, come from published measurements of the instruments, not from recordings that the modules were held against. The timpani were listened to twice. On 2026-12-23 they were "a little bit too metallic", and got a sub-bass (S6.59). On 2026-12-24 they were still too metallic: they are an octave lower since then, with overtones that die away sooner and more sub-bass (S6.60), and nobody listened to them as they are now.
- A note of the woodwind or the brass is a sum of overtones. How loud each one is follows a curve for the instrument and for how hard it is blown. That gives the tone of each instrument, a loud note that is brighter than a soft one, and the weak even overtones of a low clarinet. It is not a model of a tube: nothing happens that the curve does not say. The start of a note has a puff of air and no other noise of its own (no lips, no keys). There are no mutes, no flutter tongue and no notes that crack. A trombone slides as the others do: over the slide time, and from any note to any note. No more than 8 notes sound at once in each module, and nothing is done to make several notes sound like several players.
- The woodwind and the brass read the tongue when a note starts. The instrument, the brightness, the air and the vibrato are heard at once, on the notes that sound too.
- The timpani are a type of the tuned percussion (S6.59). A project or a saved group with a Timpani module from before opens with tuned percussion of that type, set as it was. It has the sub-bass of a new module, so it sounds a little fuller than it did. The timpani are eight ways the skin moves, with the pitches of one set of published measurements, and a ninth tone that a kettledrum does not have: the sub-bass, an octave under the note. The "tube" knob sets how much of it there is: none at 0, 7 dB under the note where a new module has the knob, and 1 dB under it at 1. It rings as long as the note. Since S6.60 a kettledrum sounds an octave under its key: the keys D-3 to A-4 play the notes that the drums of an orchestra have. Since S6.60 the levels and the times of the overtones are no longer those of the measurements, because the drum was heard as metal with them: each overtone now dies away sooner than the one under it. On a drum of 110 Hz, from a second after the stroke, the fifth is 16 dB under the note and the octave 32 dB under it (they were 3 to 4 dB over it). A project from before sounds an octave lower and darker than it did. The pedal that changes the pitch of a drum while it rings is not there: a note does not slide. A stroke on a drum that still rings is up to one turn of the note late, by chance (at most 14 thousandths of a second on a low D), so that the strokes of a roll do not all meet the skin the same way. The level of a roll moves up and down a little because of that, as it does on a drum. The first stroke on a drum is not late. No more than 16 drums ring at once.
- The Drone is new (S6.51), and nobody listened to it. What a place on its map sounds like is set by numbers that were measured, not chosen by ear: which tones each step of tension has, how dark the bottom of the map is, how far unrest moves a tone, how hard grit tears. They are starting values.
- The Drone has no reverb of its own, as was decided: link a reverb after it. It has no input, so it does not treat another sound. Its tones are sines: it plays no samples, and there is no bowed or blown tone in it.
- A short press of a note key gives almost no sound from the Drone, because a note takes beats to come in ("fade in", 8 beats as it comes). Hold the key, or write the note in a pattern. A note also takes beats to go ("fade out", 32 beats as it comes): a stop of the song does not silence it at once.
- The Drone sounds the same each time a song is played from the same place, and the same in a render. A loop or a jump while the song plays does not set it back, so the second time round a loop is not the same as the first.
- The Drone plays four notes at once. A fifth note takes the voice of the note that was let go longest ago, or of the oldest note. Each note has eight tones, a low tone and noise. Four notes with the noise and full grit took about 4 % of one core of the machine it was built on (a Ryzen 7 6800H), and one note under 1 %.
- Not there for an orchestra: percussion that has no pitch (cymbals, bass drum, tam-tam, triangle and snare drum: the drum synth has a kick, a snare and hats of the other kind), and a section of many string players as one module.
- The program for Windows has never run on a Windows machine. Under Wine on Linux it starts and draws its window, lists the sound card outputs, and renders a song to the same file as the Linux program, or nearly the same: see S6.28 in the plan. Not tried at all: sound that is heard, sound in, MIDI, drop-in module files, and anything that is done with the mouse or the keys. It hosts no plugins: a plugin file is listed with the reason. It does not ask Windows for a higher priority for the audio thread. It does not know the folders of Windows: the settings are in a folder `noot` in the folder it is started from unless `--config` names one, and the file lists start at the top of the drive.
- UtaNoot was listened to with its English settings (2026-12-21): it "sounds good so far". With a Japanese bank nobody listened to it. It was checked by figures with two banks, "Meaty-chan CV+VV" (Japanese) and "Teto English": each note of a test line is at its pitch and on its step, the levels are even and there are no clicks. How clear the words are and how the joins between pieces sound is still the thing to test.
- UtaNoot holds a long note by going forwards and back through the held part of the recording at half speed. That part is a quarter to half a second long in most banks, so a note that is much longer can be heard to waver.
- UtaNoot on an English bank builds each word from the pieces the bank has. Where a join was not recorded it uses the nearest pieces, and a consonant can come out weak or twice. A line of fast notes leaves out the start of some pieces. A piece can always be named by hand between slashes.
- UtaNoot reads Japanese (kana and Latin letters, no kanji) and English. A bank whose names are in neither is sung by the names of its pieces only. A bank with names in ARPAbet (Arpasing) is read by the same code as the English bank that was tried, but no such bank was tried.
- English words on a Japanese bank (UtaNoot, language "English") are rough, and nobody listened to them. Japanese has five vowels, so "cat", "cut" and "cart" are all sung with "a". A consonant with no vowel after it gets a short vowel of its own: "street" is "su to ri to". "th" is sung as "s" or "z", and "l" as "r" unless the bank has an "l". An "r" after a vowel is not sung. A bank with more syllables ("ti", "fa", "she", "kyu", "vu") gives nearer words than a plain one. Japanese syllables on an English bank (language "Japanese") are sung with the English sounds that are nearest, and were only read with one bank, not listened to.
- In the words of a line, "di", "ti", "tu", "du" and "la" in Latin letters are the Japanese syllables "ji", "chi", "tsu", "zu" and "ra". The other sounds that some banks have under those names are sung when they are typed in kana ("でぃ") or by name between slashes (`/di/`), and English words use them where they fit.
- A voice bank is not kept in the project or in a saved group: the project names its folder or zip file, and a module from a saved group must be given its bank again. If the bank is moved, the module is silent and the Settings tab says that it is missing.
- In about a tenth of the pieces of the bank that was sung at three pitches, the pitch finder reads the recording an octave low. The note that is sung is still right, as measured, but such a piece can sound a little rougher than the others.
- A drum synth in a project that was saved before S4.25 opens as a kit of four drums, so that its notes play as they did: then C sharp is still a kick. Set its "kit" to "ten drums" for the clap, the toms, the rimshot and the cowbell.
- The organ, the chip synth, the noise source and the six new drums were not tuned by ear. The chip synth has one voice: for a tune over a chord, use two. With the speaker of the organ on, the pan of a note does nothing. The drawbars take any value, not only whole steps.
- The wavetable synth, its tables and its presets were not tuned by ear. A sound file that is used as a table is always cut into pieces of 2048 frames, and a table cannot be drawn in the program. Its full view lights the shape of the newest note only.
- The long file player plays wav files only, and only while the song plays: not in pattern mode, and not from the note keys. The file plays at its own speed, whatever the tempo is. The project keeps the path of the file as it was given, so on another machine the file is loaded into the slot again. After a jump to a far place in the song there is about a hundredth of a second of silence before the file comes in. It was tested by its numbers, and not yet by ear.
- A fit is a setting of the pattern: every block of the pattern is fitted alike, and a fit that is typed leaves the blocks at the length they had. Lines drawn in the pattern are stretched with it. An LFO or a delay that keeps time with the tempo follows the beat of the song, not the beat of a fitted pattern. So do the metronome and the count-in. The fit and "Start again on the bar" cannot be set for the block of a group. Polymeter and fit were tested by their numbers, and not yet by ear.
- The strongest tone that the envelope follower reads is the loudest one, which is not always the note that is heard. The reading is about a twelfth of a second late. The chord generator plays the chord it is set to, and does not follow the key of the song. The new modulators were tested by their numbers, and not yet by ear.
- The effects loop (S6.54) was tested by its numbers. Its box in the graph got its marks ("A", "B", and "FX" with two arrows) after a first try by hand. Its sound and the feel of its pad were not yet judged by ear and by hand. Its output is 64 frames late (1.3 ms at 48 kHz), and the program lines the other sounds up with it. Bypassed, it passes input A on and sends nothing out: where an effect in its loop is late itself, input A then comes that much too early. An effect that is more than a second late is not made up for in full.
- The Feedbacker (S6.56) was set by measuring, and nobody listened to it yet. Whether it sounds like an amplifier, whether its tail is pleasant and whether its nine presets are right can only be judged by ear. Its feedback tone follows a note with vibrato to within a few hundredths of a semitone, and a pure tone with no overtones less closely. With "tones" at 1, the note of a chord that rings is the one that was caught first, which is not always the loudest. A long hiss can start a tone near "voice". Its output can go a little over full level where a loud input is pushed hard into its tube stage with "level" at 0 dB or more. It takes about 5 % of one core of the processor, and its output is 24 frames late.
- The versions of a module (S6.57) are built before they are needed: no module gets a new version until 1.0.0 is released. Every module is in a folder `v1` already (S6.59). The piano has two versions to test the way, and nobody changed a version by hand yet. At a change of version, ports and sample slots are matched by their number, and a setting by its name, unit, range, curve and positions. A favourite is kept for one version. Nothing checks yet that a kept version still sounds as it did: [design/MODULE_VERSIONS.md](design/MODULE_VERSIONS.md) lists what is left for 1.0.0.
- The small faults that were put right on 2026-12-23 (S6.58) were tested by their numbers and on a screen that is drawn in memory. Three of them change what is heard, a little: the first note of a new synth is not faded in, a note of the SF2 player with no delay starts 32 frames sooner, and a switch that is automated goes to whole positions. Nobody listened to them or held a key down by hand yet.
- The list of modules to add has pages since S6.55: favourites, inputs, effects, modulators and plugins. Its tests click and press keys on a screen that is drawn in memory. Nobody turned the pages by hand yet. A page with many plugins scrolls, and has no search of its own: the command search and the browser find a plugin by its name.
- The live effects were tested by their numbers, and not yet by ear. Two glitches with the same length of piece make the same choices at the same place in the song.
- Sound in, recording, the looper and the routing matrix were tested by their numbers, over a virtual sound card and without one. No instrument or microphone was recorded, and nobody listened to them: how loops line up with a real player is the first thing to test.
- A loop is 60 seconds at most. It follows a change of tempo by playing faster or slower, so its pitch changes too: to keep the pitch, put the loop in a clip player (the menu of the slot). Where the song jumps to a place inside a bar, the loops play on as they were. The echo of one square of the routing matrix cannot be cut off: it rings out.
- In the launcher a long audio file or a loop of the looper cannot be a slot, and the loop of the song is not used: after the last chord of the chord track there are no chords. The launcher was tested by its numbers, and not yet by ear.
- A recording does not keep mute and solo, the faders of the mixer, or the tempo. The recording of knobs and of notes, from the launcher and into the song, was tested by its numbers, and nobody played it by hand yet.
- In a recording into the song, a key that is down when the song goes round is let go on the last row of the loop. A change that is made by hand in the middle of a recording, such as a block that is added, splits the recording into more steps of undo than one.
- A setting with an automation track goes back to its track when you turn its knob while the song plays with record off. To set it by hand, record the knob, delete the track or draw the line. While patterns play alone, the track does nothing and the knob has the setting.
- The song ends at the end of its last block. What an automation track does after that is not played. With record on, the song plays on past its end.
- A time that is held in beats has no automation track.
- If record was switched on in the timeline and a knob with an automation track is turned in a recording from the launcher, undo takes the recording back in two steps.
- The delay of the sound card input can be one block more after some starts. Measure it again on the Settings tab if recordings lie late.
- On the headphones a slot, a scene or a pattern can be listened to. A loop of the looper, a long audio file and the preview of the browser cannot. "Outputs 3 and 4" needs a sound card that offers exactly four outputs. No such card was tried: the headphones were tested by their numbers.
- Stems add up to the song, but for an effect on the whole mix that bends or squeezes the sound (distortion, compressor, limiter): it works on each file by itself.
- A frozen module is heard in the song only: not in pattern mode, the launcher, or from the note keys. Nothing that changes its sound can be changed until it is unfrozen, and that includes the tempo. The recordings stay in the folder of the project when a module is unfrozen.
- Several processor cores are off until you choose them on the Settings tab. They were tried for seconds at a time on one machine, and not through a long set. A render uses one core for each file.
- Plugins were tested with small plugins made for the tests. Real ones were run in the engine on 2026-12-21, with a sine or a note going in and no sound card: all 109 LADSPA plugins of the SWH set, 105 LV2 plugins of the x42 set (44 more give no sound and were not run), the seven ZynAddSubFX effects and its synth, one CLAP effect and one VST3 effect. All started, and none gave a number that is not one. Their windows were not opened this time, and none was heard yet: that is the first thing to test. Save your project before you try a new plugin.
- ZynAddSubFX gets ready in a thread of its own after it starts. A render that starts at once after the project is opened can miss its first notes: played from the sound card there is time enough.
- A LADSPA plugin with one channel is run twice, once for each side. A plugin that cannot run twice at once is wrong on one side: of the 109 that were tried, the impulse convolver of the SWH set. LADSPA has no word for what a setting is measured in, so a setting shows the bare number. The exception is a frequency that a plugin gives as a share of the frames a second: it is shown in Hz.
- A module that is bypassed still runs, so that its echo or reverb holds nothing old when the bypass ends. It still uses processor time: freeze a module to spare the processor.
- A plugin that is not in a process of its own can still end the program. This happens if it crashes in a thread of its own, or spoils the memory of the program. One that hangs stops the program. In a process of its own, it stops the sound for two seconds and is then turned off.
- The windows of LV2 plugins are shown if they are made for X11 or open by themselves, and not if they are made with GTK or Qt. MIDI controllers and the presets that come with a plugin are not passed on.
- A drop-in module that writes to memory that is not its own can bring the program down: only loading a file is tried in a separate process. A new build of a file is used from the next start of the program. Only the modules of this project were tried as files.
- The MIDI clock was tested with made-up pulses and through the MIDI of the system, and not yet with a real machine. The clock of every MIDI input that is listened to is followed, so only one of them must send a clock. A file that is played from the disk keeps its own speed. When the tempo of the clock leads the song half a second away from the file, the file jumps back to its place.
- Of a MIDI file only the notes, the tempos, the time signatures and the names of the tracks are read and written. Every track that is imported is played by a simple synth, or by a drum synth for channel 10: choose another module for it by hand. No file of another program was tried yet.
- The multi-band compressor has three bands and no key input. It was tested by its numbers, and not yet by ear.
- The granular synth plays one sample, with eight notes of up to 16 pieces each. It was tested by its numbers, and its presets were not tuned by ear.
- The clip player works out the beats of a clip as 1, 2, 4, 8 and so on: set any other number by hand. A hit can be moved by up to a hundredth of a second when a clip is stretched, and a big stretch smears drums. It was tested by its numbers, and not yet by ear.
- The parts of a combined pattern beside the one in the editor are read only.
- A saved group takes its samples with it, but not its patterns, its loops or its long files.
- The types of the reverb and the characters of the delay were built to what can be measured, and were not tuned by ear yet. Cloud, shimmer and bloom are best guesses.
- In the full view of a delay the switches of the characters come first and all the knobs after them: the knobs of a character are not beside its switch.
- The ducking of the delay and the carrier of the ring modulator use their second input when their switch says so, not by themselves when something is linked to it.
- The pitch shifter gives the sound back 25 ms late, and a low note that is moved a long way wavers a little.
- Recording notes in pattern mode goes into one pattern (with the keys split, use Capture). In pattern mode and in song mode it takes the tempo of the project and straight rows: with swing, or with a tempo that changes, notes are written a little off. A sound card that holds sound back for longer than one of its blocks records a little late: the snap window on the Settings tab covers some of that.
- An effect is chosen from the list of effects with the mouse, and the help area does not list them.
- Which module the note keys play is not saved with the project: after a load, select the module again.
- There is no piano roll: "as heard" is shown in the tracker.
- A pattern has four effect columns at the most, and the number is for all its tracks. Two effects of the same kind in one row both act, and which of them wins is not defined.
- A sample recorder holds two minutes at the most. The recording arrives a moment after the switch goes off: about an eighth of its length. The switch flicked by hand is a block of the sound card late, and from a pattern column it is exact. Nobody listened to it yet.
- A module of a project from before 2026-12-19 keeps the way its slots were sung: press "All slots" on a VocalNoot or a UtaNoot to have every slot sing a note for each syllable.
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

- Plugins: listened to, and their windows tried again (the rest of S6.3).
- Sync: left out for now, as asked on 2026-12-18: the JACK backend, JACK transport and Ableton Link.
- The piano listened to again, after it was made less like a plucked string by figures (S6.29), and its sound put right by ear.
- The bowed strings (S6.27, and the "player" of S6.43) listened to again, and their sound put right by ear.
- The woodwind and the brass (S6.49) listened to, and their sound put right by ear. The timpani listened to with their sub-bass (S6.59).
- The Drone (S6.51) listened to again with its slower default (S6.53), and the numbers of its map put right by ear.
- The recording from the launcher (S6.52) and the recording into the song (S6.60) played by hand: knobs turned and notes played while it records, also round a loop.
- What is new in S6.60 listened to: the timpani an octave lower, and the beat slicer with "play on". Their numbers put right by ear. (The user listened to the Rave synth and the bouncing ball on 2026-12-24.)
- The EDM Bass (S6.61) and its twelve presets listened to, the donk first, and their numbers put right by ear.
- The Metal drums (S6.63) and their six presets listened to, and their numbers put right by ear.
- The five kits of the Drum synth and the five sounds of the Acid synth (S6.65) listened to. Their figures are choices.
- Two questions of the review of the modules (S6.64) answered by ear: whether the attack and the release of the Sine are made true, which changes the projects that use it, and how loud one note of each new source is to be.
- The effects loop (S6.54) played by hand and listened to: the feel of its pad and of its button, and its two fades.
- The Feedbacker (S6.56) listened to, with a guitar or a synth before it: its tone, its tail, the feel of its pad and of its button, and the numbers of its presets put right by ear.
- The pages of the list of modules (S6.55) tried by hand: Tab and Shift+Tab, the buttons, and the stars.
- The small faults of S6.58 tried by hand: a key that is held down, Esc in a text field, "-" after "Fit" on a long song, and the first note of a synth listened to.
- The versions of a module (S6.57) tried by hand: the row "Versions" at the bottom of the full view of a piano. Before 1.0.0: a check that a kept version still sounds as it did, and favourites kept for a module and not for one version. A fix of a fault that can be heard in an older project is decided each time: into the old version, or a new version ([design/MODULE_VERSIONS.md](design/MODULE_VERSIONS.md), section 6).
- The program for Windows (S6.28) tried on a Windows machine, and made to use the folders of Windows. Plugins on Windows: the hosts, the guard against a crash and the windows of plugins are written for Linux only.
- The language choice of UtaNoot (S6.32) listened to: English lyrics on a Japanese bank, and how clear the words are.

### Later

Piano roll view, touch screens, import of old tracker files, macOS, MPE, other tunings, other scales as keys, percussion of the orchestra that has no pitch, a section of many string players.

## Licence

Copyright 2026 Neil Duff-Howie.

NootTracker's own code is under the Apache License, version 2.0. The full text is in the file `LICENSE`, and the copyright line is in the file `NOTICE`. In short: you can use it, change it and pass it on, also in a product of your own. You must keep the licence and its notices with it, and say what you changed. It comes with no warranty.

What comes with it from others:

- The fonts Montserrat and Inconsolata, under the SIL Open Font License. Their notices are in `crates/noot-ui/fonts`.
- The list of English words that VocalNoot and UtaNoot sing from, made from the CMU Pronouncing Dictionary. Its notice is in `crates/noot-sung/data/LICENSE`.
- The Rust libraries it is built from. Each has one of the licences that `deny.toml` allows (MIT, Apache 2.0, BSD, ISC, Zlib, Unicode), and `cargo deny check licenses` checks that. All of them can be passed on with a program under Apache 2.0.
- The plugin formats. What the program knows of CLAP and VST3 comes from two of those Rust libraries (`clap-sys` and `vst3`, both under MIT or Apache 2.0). The hosts of LV2 and LADSPA plugins were written from the descriptions of the formats, and have no code of their header files.

No sample, SoundFont file, plugin or voice bank comes with the program.
