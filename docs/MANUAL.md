# noot - the manual

noot is a modular music studio with a tracker at its heart. You link modules together on a floor, play them from tracker patterns, and arrange the patterns on a song timeline with a chord track.

This manual tells how to use it. Three pages go with it:

- [REFERENCE.md](REFERENCE.md): every module with all its settings, every effect, and every command with its key. The program writes that page itself.
- [The README](../README.md): how to build and start the program, and what is not done yet.
- [The glossary](../GLOSSARY.md): short meanings of the words that noot uses for its parts.

Contents:

1. [Start](#1-start)
2. [The window](#2-the-window)
3. [The module editor](#3-the-module-editor)
4. [The modules](#4-the-modules)
5. [The pattern editor](#5-the-pattern-editor)
6. [The song editor](#6-the-song-editor)
7. [Samples](#7-samples)
8. [Voices: VocalNoot, UtaNoot and AutoNoot](#8-voices-vocalnoot-utanoot-and-autonoot)
9. [Recording](#9-recording)
10. [Controllers, MIDI and the stage](#10-controllers-midi-and-the-stage)
11. [Render, stems and freeze](#11-render-stems-and-freeze)
12. [Plugins and modules of your own](#12-plugins-and-modules-of-your-own)
13. [Projects, history and files](#13-projects-history-and-files)
14. [Settings](#14-settings)
15. [Keys worth knowing](#15-keys-worth-knowing)
16. [Limits worth knowing](#16-limits-worth-knowing)

---

## 1. Start

Build the program as the [README](../README.md#building) says, then start it:

```sh
target/release/noottracker              # the start screen
target/release/noottracker song.noot    # opens a project
```

![The start screen](images/start.png)

The start screen lists the templates and the projects that you opened last.

| Template | What it gives you |
|---|---|
| Empty | A sound card output and nothing else. You add and link every module yourself |
| Starter kit | A drum synth, a bass and a lead synth, linked to the output, with an empty pattern of four bars for each |
| Tracker classic | Eight sample players, as in an old tracker, each with an empty pattern. Each needs a sample |
| Loop station | The sound card input, a looper with eight slots, three chains of effects and a view to play it all from (section 9) |

Pick a template, type a name and press Enter.

**To hear something in a minute:**

1. Choose "Starter kit".
2. On the Modules tab, click "Synth". The note keys (the letter keys of the keyboard) now play it: Z to M is one octave, Q to I the next. `[` and `]` change the octave.
3. Press F3 for the pattern editor. The list at the left has a pattern for each module: click the one under "Synth". Type notes with the same keys.
4. Press Space to play the pattern.
5. Press F4 for the song editor. A double click on the lane of the synth puts a block of the pattern there. F6, then Space, plays the song.

Sound goes out through ALSA. Choose the sound card, the block size and the sample rate on the Settings tab (F5).

---

## 2. The window

![The module editor, with the parts of the window](images/modules.png)

From the top:

- **The top bar.** The name of the project (a dot after it means there are changes that are not saved), then New, Open, Save, Save as, Render, Undo, Redo, History and Browser. In the middle are the tabs of the editors, the letters and the settings. At the right is the choice of a light or a dark look. In a narrow window that choice is on the Settings tab only.
- **The version.** A click on the name "noot" at the left of the top bar opens "About noot". It says which version of the program this is. The start screen says it too.
- **The transport.** Play, stop and record. "Pattern" or "Song" says what Play plays: each module's own pattern round and round, or the song. The dark display shows the bar, beat and row, the time, the tempo, the time signature, the key, and the chord that sounds now. Then come the tempo buttons, "Tap", "Click" (the metronome) and "Capture". "KEYS PLAY" names the module that the note keys play, with the octave: click it to split the keys between modules. At the right are "Lock" and "Panic" for the stage, the load of the processor and the level of the main output. In a narrow window the things at the right are left out one by one, as in the picture: "KEYS PLAY", "Lock" and "Panic" (which keep their keys), then the load.
- **The editor** fills the middle. Most editors have a panel at the right for whatever is selected.
- **The help area** at the bottom lists the keys that work where you are. F1 makes it bigger, hides it, or shows it again.
- **The status line** says what the last step did, what Undo takes back, whether the project is saved, and how the sound card is doing.

Four things work everywhere:

| Key | What it does |
|---|---|
| Ctrl+K | Command search: finds anything that can be done, by its name. It also finds a module to add and the help page of a module |
| Ctrl+Z, Ctrl+Shift+Z | Undo and redo. Every change to the project can be undone, back to when it was made |
| F1 | The help area: bigger, hidden, or as it was |
| F11 | The editor fills the whole window, or goes back |

![Command search](images/search.png)

The tabs have keys too: F2 modules, F3 pattern, F4 song, F5 settings, F9 controllers. The Sample tab and the Letters tab have no key: click the tab, or find "Sample" or "Letters" with Ctrl+K.

A knob is turned by a drag up or down. Hold Shift to turn it finely. A double click puts it back to the value it starts with. A right click on a knob opens its menu: "Tag for the controller editor", "MIDI learn", "Automation track in the song", the letters, and "Add an LFO here". Values are shown in real units: Hz, ms, dB, semitones.

---

## 3. The module editor

The floor holds the modules as boxes. Sound runs through the links from left to right, and must reach "Main out" to be heard.

### Adding and linking

- **Tab**, or "+ Add module", opens the list of modules. Click a module to add it. Esc shuts the list.
  - The list has six pages: Favourites, Inputs, Effects, Modulators, Visualizers and Plugins. It opens at the favourites each time.
  - **Tab** shows the next page, and after the last page comes the first. **Shift+Tab** shows the page before. The buttons at the top of the list show a page with one click.
  - The Effects page also has the utility modules and the outputs.
  - **The star** beside a module makes it a favourite. One more click on the star takes it away again. The first page lists the favourites under the name of the page that each is on. They are the same favourites as in the browser.
  - **Filter by name:** click the field under the page buttons and type a name or any part of one, in any case. The list shows the modules and plugins of every page that have it in their name. A click on a page button, or shutting the list, clears the field.
  - The command search (Ctrl+K) also finds a module by its name.

  ![The list of modules](images/add-module.png)

- **To link two modules,** drag from the port on the right edge of a module onto another module. A module with more than one input or output shows a port for each. An input that does another job than the first has its name beside it: "KEY" on a gate, a compressor and a delay, "CARRIER" on a ring modulator. Both inputs of a vocoder have their names: "VOICE" and "CARRIER".
- **Click a module** to select it. Its panel at the right has its name, its colour, its presets and its main settings. **F**, or a double click on the box, shows every setting it has ("full view").
- Settings that belong together are under one name in the panel: the knobs of one drum, of one band of an equaliser, of one oscillator. The knobs of an envelope are under its shape. A knob under such a name does not say the name again: under "KICK", the pitch of the kick is "PITCH". The volume of a module is its last knob. A knob that only works while a switch is on stands under that switch, and is grey while the switch is off: the knob "release after" of the ADSR envelope under "fixed release".
- **Delete** removes what is selected: a module, a link or a group.
- **Shift+F1** opens the help page of the selected module: what it is for, and what each setting does.
- The box of a module has three small buttons: **M** mutes it, **S** leaves only it to be heard, **B** passes sound through it unchanged. Alt+M, Alt+S and Alt+B do the same for what is selected.
- The foot of a box shows the level of the module and how much of the processor it takes.

### Playing a module

Select a module that takes notes and play it with the note keys or a MIDI keyboard. The keys go on playing the last such module you selected, whatever you select after it. "KEYS PLAY" in the transport says which that is. A click there splits the keyboard between modules, or has several play at once.

### Links

Click a link to select it. Its panel has:

- the **volume** and the **pan** of the link, and a mute
- a **gate**, which shuts the link while the sound is quiet
- a **limiter** or a **compressor** (with makeup gain) on the link

So a simple mix needs no mixer modules: the links are the faders.

Links cannot go round in a loop: the program refuses a link that closes one, and says so in the status line. The one module that sound can leave and come back to is the effects loop (section 4).

A **note link** passes notes, not sound: every note that plays the module at its start also plays the module at its end. A note effect (the arpeggiator, the chord generator, the bouncing ball) sends on notes of its own. Drag from the note port of a module (the small green port, lower on the side of its box) onto another module. A right click on a module that takes notes offers "Add an arpeggiator".

### Modulators: knobs that move by themselves

![An LFO that moves three knobs: the dashed lines are its links, and the panel is that of the link that is selected](images/lfo.png)

- Right click a knob, on the box or in the panel, and choose **"Add an LFO here"**. The new LFO stands under the module, and its panel shows the link: how far the knob is moved, and with what shape.
- Or add a modulator from the list (LFO, ADSR envelope, step sequencer, drawn curve, follower, level gate, note to value, MIDI CC, maths) and drag from its port onto a knob. The knobs it can go on light up. Let go beside the knobs of a module for a list of all its settings.
- "Move another setting" in the panel of a modulator links it to one more.
- A knob that a modulator moves shows a ring that moves. Point at the knob to see what moves it.
- To change one setting over the whole song, use an **automation track**: right click the knob and choose "Automation track in the song". See [the song editor](#automation-tracks). A drawn curve modulator is for a shape that repeats, or that moves more than one knob.
- To set a setting from the rows of a pattern, give it to a **letter**: right click the knob and click a letter. See [Letters](#letters-settings-that-a-pattern-moves).

### Groups

![Two groups on the floor](images/groups.png)

Pick two or more modules (a click, then Shift and a click) and press **Ctrl+G**. The group is one box unless it is selected or kept open. Its panel has:

- the level, pan, mute, solo and bypass of the group as a whole
- "KNOBS ON THE OUTSIDE": which settings of the modules inside show as knobs on the box of the group
- "WHO PLAYS WHAT": a group of sources is played as one sound by the patterns of the group, or each module by patterns of its own
- "Save", which keeps the group as a file to use in other projects (it is then in the browser)

Ctrl+Shift+G takes a group apart.

**The output of a group.** A group has one way out: the connector, a round port in the middle of the right side of its frame. Drag a link from a module of the group onto the connector. Drag from the connector to what is outside the group, for example the main output. A click on the connector selects the group. The level, pan and mute of the group act on what leaves by it.

- A module in a group cannot be linked to a module outside the group by itself. The status line then says to use the output of the group. This goes for links of notes and of knobs too: what is in a group plays and moves only what is in the group.
- A module outside can be linked to a module inside: what comes into a group is free.
- When you make a group of modules that are linked already, their links are led through the output, and it sounds as before. If the modules went to different places, all of them go to all of those places from then on, and the status line says so.
- Taking the group apart links its modules straight to where the output went.
- The output is not deleted by itself. It goes when the group is deleted or taken apart.
- The connector has no buttons. To mute or solo what leaves the group, mute or solo the group. A project in which the output was a box that was muted or soloed opens with the group muted or soloed.
- A project from before groups had outputs is put right when it is opened. This is a step in the history, "Give each group its output", and it can be undone.

### The mixer view

"Mixer" at the top of the module editor shows every module as a strip, with its level, its small knobs and its links as send rows. The cursor keys move between strips and turn the fader.

![The mixer view](images/mixer.png)

### Presets

"Presets" in the panel of a module lists the presets that come with it and your own. "Save preset" keeps the settings as they are now. Presets are in the browser too.

"Random" in the panel sets the settings by chance, to come upon new sounds. Settings for volume, gain and level, those held in beats, and bypass stay as they are. Undo takes it back. A random sound can be loud.

### Versions of a module

A module can have more than one version. When a module changes in a way that changes how a song sounds, the module as it was is kept as an older version, and a song that was made with it plays as before.

- The list of modules, the browser and the command search offer the newest version only.
- A project keeps the version of each module. A module of an older version says so at the foot of its box, for example "Piano v1 of 2", and at the top of its panel.
- To change the version of a module, scroll to the bottom of its panel and click "Versions". Then click the version that you want. Most modules have one version and have no such row.
- A setting that both versions have keeps its value, and so does what moves it: a modulator, an automation track, a controller. The other settings start as in a new module, and what pointed at a setting that is gone is removed. Undo takes the change back.
- A frozen module does not change its version. Unfreeze it first.

---

## 4. The modules

The [reference](REFERENCE.md#modules) lists every module with all its settings. This is the short tour, by the groups of the "Add module" list.

| Group | Modules |
|---|---|
| Synths | Simple synth, plucked string, tuned percussion, piano, bowed strings, woodwind, brass, drone, rave synth, EDM Bass, acid synth, FM synth, wavetable synth, organ, chip synth, noise source, sine |
| Drums | Drum machine, drum synth, metal drums, FM drum, electronic drum, kick |
| Sample-Based | Sample player, beat slicer, clip player, SF2 player, long file player, granular synth |
| Other Input | Sound card in, looper, MIDI out |
| Voice Manipulation | VocalNoot, AutoNoot, UtaNoot (section 8) |
| Dynamics | Compressor, multi-band compressor, limiter, gate |
| EQ and filter | Filter, equaliser, notch filter |
| Delay and reverb | Delay, reverb |
| Drive | Distortion, fuzz, overdrive, waveshaper, lo-fi, feedbacker, bit crusher |
| Modulation effects | Chorus, flanger, phaser, ring modulator, vocoder, pitch shifter, stereo spread |
| Live effects | Beat repeat, tape stop, glitch, effects loop |
| Note effects | Arpeggiator, chord generator, bouncing ball |
| Utility | Stereo width, mixer, splitter, routing matrix |
| Modulators | LFO, ADSR envelope, step sequencer, drawn curve, follower, level gate, note to value, MIDI CC, maths |
| Outputs | Sound card out, sample recorder |
| Visualizers | Oscilloscope, spectrum, spectrogram, stereo scope, sunburst, ridges |

Some things that are not plain from the knobs:

- **Beat repeat.** Its panel has a button, "Repeat", and not a switch. The repeats run for as long as the button is held, and stop when it is let go. Hold Shift and click the button to keep it down: it stays down when you let the mouse go, and the next click lets it go. Every button that is held does this: "Stop" on the tape stop, "Cut/fx" on the effects loop, "Swell" on the Feedbacker, and a "hold" button of the controller editor. A right click on the button opens the menu of a knob: with "MIDI learn", a pad of the hardware holds it. A button of the controller editor and a column of a pattern can hold it too.
- **Drum synth.** In any octave, C is the kick, C sharp the rimshot, D the snare and D sharp the clap. F, G and A are the three toms. F sharp and A sharp are the closed and the open hat, and G sharp is the cowbell. Five kits come with it: Plain kit, Boom, Punch, Tight and Deep.
- **Drum machine.** Recorded drums, in five kits. The switch "kit" chooses one. The drums are on the notes of the drum synth, so a pattern for one plays on the other. E has one more piece of percussion and B the cymbal. The notes below C-5 play the first set of a kit. The notes from C-5 up play its second set, where the kit has one: more drums on the same notes. A note that the kit has no drum for is silent. Each group of the panel has a "pitch" (the recording plays faster or slower), a "decay" (how long the piece rings: at the top of its range, as long as it was recorded) and a "level". A hit on a hat stops a hat that rings. All the sounds are in the public domain. The file `crates/noot-modules/kits/README.md` of the source code says where each sound is from, and so does the file `THIRD-PARTY.txt` of a download.

  | Note | analog 1980 | analog 1981 | rhythm box 1978 | modern analog | acoustic |
  |---|---|---|---|---|---|
  | C | kick | kick | kick | kick. Second set: a second kick | kick. Second set: a heavy kick |
  | C sharp | rimshot | - | rimshot | rimshot | - |
  | D | snare | snare | snare | snare. Second set: a second snare | snare |
  | D sharp | clap | clap | - | clap. Second set: a second clap | - |
  | E | clave. Second set: maracas | the clap again | clave. Second set: maracas | maracas. Second set: a tambourine | the hat, closed with the foot |
  | F | low tom. Second set: low conga | low tom | low conga | low tom. Second set: low conga | low tom |
  | F sharp | closed hat | closed hat | hat | closed hat. Second set: a second one | closed hat |
  | G | middle tom. Second set: middle conga | the low tom, played higher | low bongo | the low tom, played higher. Second set: high conga | middle tom |
  | G sharp | cowbell | - | - | Second set only: a tambourine that rings | cowbell |
  | A | high tom. Second set: high conga | high tom | high bongo | high tom. Second set: a zap | high tom |
  | A sharp | open hat | open hat | the hat again | open hat. Second set: a second one | open hat |
  | B | cymbal | cymbal | cymbal | cymbal. Second set: a cymbal played backwards | cymbal. Second set: a splash cymbal |

  "analog 1980", "analog 1981" and "modern analog" are recordings of drum machines that work their sounds out. "rhythm box 1978" is an early drum machine. "acoustic" is a kit of real drums: a note that is played at less than half its force plays a recording of a soft hit, for the kick, the snare, the toms and the cymbals.
- **Acid synth.** One note at a time, a filter that opens at each note, and two pattern effects: a slide to the note, and an accent. Five sounds come with it: Classic, Rubber, Scream, Deep and Pluck.
- **Metal drums.** A kit of twelve pieces of metal that are hit. Each piece stands where the drum of the drum synth stands that does the same work, so a pattern for one kit plays on the other. In any octave, C is the barrel (the kick), C sharp the bar, D the lid (the snare), D sharp the chain and E the can. F, G and A are the three pipes. F sharp is the tick and A sharp the plate (the two hats: a tick stops a plate that rings). G sharp is the anvil and B the sheet. Each piece has a pitch, a ring time and a level. Four knobs are for the whole kit. "Beater" goes from a soft mallet to a steel hammer. "Dull" makes the high tones of a piece die sooner. "Bend" is how far a hard hit lifts the pitch of a thin piece. "Rattle" is the loose parts. A piece that still rings is not started again by the next hit: the hit adds to it. A key that is hit harder is louder and brighter.
- **FM drum, Electronic drum and Kick.** Three drums of one voice each. A module is one drum, and the note says how high it is, so one module also plays a row of toms or a bass line. Give each drum a track of its own for a kit. All three have "pitch" (how far the drum is from its note), "bend" (how far over its pitch it starts) and "bend time" (how long it takes to come down).
  - **FM drum.** A wave whose pitch falls, and a second wave that bends the first. "Fm" is how far, "fm ratio" how many times as high the second wave is, "fm decay" how long it lasts, and "fm feedback" turns the second wave into a noise. A ratio of 1, 2 or 3 gives overtones that fit the drum. Between whole numbers the drum sounds like metal. It also has a noise. Six sounds come with it: Kick, Snare, Hat, Tom, Cowbell and Zap.
  - **Electronic drum.** A tone, a noise through a filter and a click, as the first electronic kits had them. The bend moves the tone and the filter of the noise together. Six sounds come with it: Tom, Low tom, Snare, Kick, Zap and Rim.
  - **Kick.** A kick whose tail is a note: the kick of the hard dance styles. With "sustain" at nothing the tail dies by itself. Turn "sustain" up, and the tail lasts as long as the note, so a row of notes is a bass line of kicks. "Drive" squares the wave and "cutoff" takes the buzz away. Five sounds come with it: Round, Hard, Long, Tight and Gabber.
- **Organ.** Nine drawbars as sliders. The speaker switch (off, slow, fast) takes a moment to change speed. With "percussion" up, only the first key of a run is struck.
- **Chip synth.** Two or three keys held together take turns as a fast chord.
- **Wavetable synth.** "position" moves the wave through the shapes of its table, and the panel draws the table. "position env" moves it as each note plays. For a table of your own, load a sound file into the sample slot and set the table to "sample".

  ![The full view of the wavetable synth](images/wavetable.png)

- **Piano.** On a MIDI keyboard, a key that is struck harder is brighter, not only louder. "pedal" holds the notes. To use the sustain pedal of a keyboard, right click the name "PEDAL", choose "MIDI learn" and press the pedal.
- **Bowed strings.** "instrument" chooses a violin, a viola, a cello or a double bass. "play" chooses the bow or a plucking finger. In a pattern, `G` in the effect column of a note slides to it from the note before. A value in the volume column of a row with no note makes the note that sounds swell or fall with no new stroke. "player" is how far the player is from a machine: the bow and the pitch wander a little, the finger does not shake at one fixed speed, and no two strokes start the same way. At 0 every note is played exactly alike.
- **Woodwind and brass.** "instrument" chooses a flute, a piccolo, an oboe, a cor anglais, a clarinet, a bass clarinet or a bassoon in the one, and a trumpet, a French horn, a trombone or a tuba in the other. A note sounds for as long as its key is held. A note that is played harder is brighter, not only louder. "tongue" is how a note starts: low for a note that swells in, high for one that starts at once. For two notes in one breath, set "slur" to "on" and let the notes overlap, or put `G` in the effect column of the second note. A value in the volume column of a row with no note makes the note that sounds swell or fall. "player" is as for the bowed strings.
- **Timpani.** They are a type of the tuned percussion. Add "Tuned percussion" and set "type" to "timpani", or choose one of its four presets, such as "Timpani, felt mallets". Each note is a kettledrum that is tuned to it. A kettledrum sounds an octave under its key: the keys D-3 to A-4 play the notes that the drums of an orchestra have. "strike at" is where the mallet meets the skin: about three quarters of the way out is usual, and the middle gives a dull thump. "tube" is the sub-bass, a tone an octave under the note: turn it up for a drum with more weight, and to 0 for none. A stroke that is played less hard is darker as well as quieter: it has less of the fifth and of the octave over the note. For a roll, set "roll" to "on" (see "Roll" below), or put the same note on every row or on every second row: each stroke adds to the ring of the drum. With "key up" set to "damps", the end of a note stops the skin as a hand does. A project from before, with a Timpani module, opens with tuned percussion of this type.
- **Steelpan.** It is the last type of the tuned percussion. Add "Tuned percussion" and set "type" to "steelpan". A note has its octave and its twelfth in it, and they grow for a moment after the stroke: play a note hard and it blooms and is bright, play it gently and it is round. "strike at" is where the stick meets the note: its middle gives the plain note, and its edge more of the overtones. "tube" is how much the notes beside a note on the pan ring with it. A high note is short and a low note rings for long, as on the pans of a steel band, from the bass to the tenor.
- **Roll.** A switch of the tuned percussion, for every type. With "roll" set to "on", each note is a roll: after its own stroke, the note is struck again and again while its key is held.
  - "roll step" is the time from one stroke to the next. A new module holds it in beats, at 1/8 of a beat, so that the roll keeps to the tempo.
  - The roll has an envelope of its own, with times of up to 30 seconds. The first stroke of a note is as hard as the note is played. The strokes after it start with no strength, and get as strong as the note over "roll attack". Then they fall to "roll sustain" over "roll decay".
  - After the end of the note, the strokes get weaker over "roll release". Then the roll stops.
  - A weaker stroke is softer as well as quieter, as a note is that is played less hard.
  - Each stroke adds to what still rings. It comes a moment late, by chance: at most one turn of the wave of the note. So the strokes do not all meet the bar the same way.
  - With "key up" set to "damps", the note is damped when the roll has ended. A cut stops the roll at once.
  - A value in the volume column of a row with no note sets how hard the strokes are from that row on.
- **Sample player.** 16 slots. Each note of a pattern says which slot it plays.
- **Beat slicer.** Load a drum loop, cut it into slices in the sample editor (section 7), and each note from C-4 up plays one slice. A slice stops at the next marker. With "play on" on, it does not: it plays on through the loop until another note starts, or to the end of the sample, so there is no silence between the notes.
  - It has sixteen sample slots. "Slot" says which of them the notes play. A letter (see [Letters](#letters-settings-that-a-pattern-moves)) can move "slot", so that a pattern plays one slot on one row and another on the next.
  - **Sync to tempo** keeps the slices to the tempo of the song: a slice lasts as many beats of the song as it has beats of the loop. A change of the tempo is heard at once, also in a slice that is sounding. "Beats" says how many beats the loop is long. At 0 the program works that out from its length: 1, 2, 4, 8 beats and so on, whichever makes its tempo nearest to 120.
  - **Preserve pitch** says how a slice is made to fit. Off, it is played slower or faster, and so lower or higher, as a tape is. On, it is stretched and keeps its pitch: each hit is played once as it was recorded, and what rings after it is made longer. A slice that must be shorter is cut off where the next begins. With it on, "pitch" changes the pitch of a slice and not how long it lasts.
  - **Quantize** puts every slice marker on a grid of the tempo of the loop: a slice lasts a whole number of places of the grid, the nearest to what it has. "Grid" is the length of a place: 1/16 is four places in a beat. This takes out the small differences in time of a loop that was played by hand. With "sync to tempo" on too, the grid is that of the tempo of the song.
  - **Speed** plays every slice at half or at double its speed, on top of what the other settings do. It has five positions. "normal" changes nothing. "half (tape)" is as a tape at half its speed: a slice lasts twice as long and is an octave lower. "double (tape)" lasts half as long and is an octave higher. "half (stretch)" lasts twice as long and keeps its pitch: each hit is played once, and what rings after it is made longer. "double (stretch)" lasts half as long and keeps its pitch: a slice of a loop is cut off where the next begins, and a sample with no slice markers is made shorter as a whole.
  - A sample with no slice markers is one slice. The notes play it as a sample player does: C-4 ("first note") plays it as it was recorded, and other notes play it higher or lower. "Send" in the sample editor makes such samples from the slices of a loop. "Sync to tempo" and "quantize" do nothing to them. "Speed" does.
- **Clip player.** Plays loops in time with the song: a slot shows how many beats its loop lasts. "Make pattern" writes a pattern that plays it. "fit" set to "tape" lets the pitch move with the tempo.
- **Granular synth.** Holds one moment of a sound for as long as the key is down. Drag in the wave to choose the moment. "travel" moves it through the sound.
- **Long file player.** Plays a long wav file from the disk in its place in the song: a whole take or a backing track. The file is not copied into the project.
- **SF2 player.** Drag a SoundFont file (`.sf2`) from the browser onto the floor. The panel lists every instrument of the file.
- **Bouncing ball.** A note effect, used as the arpeggiator is: link its note port to the module it is to play, and give it notes from its own pattern or from the keys. Each note is played again and again as a ball bounces. "first gap" is the time from the first hit to the second, held in beats. "bounce" is how much of each gap the next one is: at 0.75 a fall lasts four times the first gap, so one beat gives one bar. "shortest gap" is the limit, where the ball rests. With "loop" on, the ball goes back from the limit to the first gap and comes down again, until the key is let go or an OFF comes in the pattern. "fade" makes the hits quieter as the gaps get shorter.
- **Reverb.** Puts the sound in a space. "type" is the kind of space, and "character" is the thing that belongs to the type.
  - Room, chamber, hall, plate: the character is how strong the first reflections are. Spring: how much it drips. Cloud: how smeared it is. Shimmer: how much is fed back an octave higher. Bloom: how long the tail takes to swell.
  - **Dungeon.** A dark space. Its level hardly falls: the top of the tail dies away, lower and lower, until a rumble is left. "decay" is how long the top takes to die away, and the low end rings four times as long. "damping" is how far down the top has died away in that time: from 4 kHz up with none, from 250 Hz up with all of it.
  - **Cavern.** Twice as big as the biggest hall. Its echoes wander from one side to the other and back, in 5 seconds. "movement" makes them wander faster, down to 1.5 seconds.
  - In a dungeon and in a cavern, the character is how much the sub-bass swells after the sound: a little in a dungeon, over 0.6 seconds, and a lot in a cavern, over 1.5 seconds. Two things swell. One is the part of the sound below 80 Hz. The other is a rumble: noise around 40 Hz with no pitch, which follows the level of the whole sound. So a sound with no low end swells too. With the character right up, the rumble of a steady sound is about 4 dB quieter than the sound in a dungeon, and about 5 dB louder in a cavern. The rumble of a short sound is loudest about a second after the start of the sound in a dungeon, and about two seconds after it in a cavern. "low cut" does not take the rumble away: for less of it, turn the character down.
  - The low end of every type goes round long echoes of its own, so that a bass note rings on at its own pitch. "low cut" keeps the low end out of the space.
- **Equaliser.** Twelve bands, each with a slider in the panel, from the lows at the left to the highs at the right. Drag a slider up or down to make its band louder or quieter, by up to 18 dB. A double click puts it back to flat. The line behind the sliders is what the twelve bands add up to.
  - The bands are numbered from the left. The first is "low": all that is below its frequency. The twelfth is "high": all that is above its frequency. Band 2 to band 11 are bells: each has a frequency in its middle and a width in octaves.
  - The two numbers under a slider are the frequency and the width of its band, written short: "2.5k" is 2.5 kHz and "1.5" is 1.5 octaves. Drag a number up or down to change it. The knobs under the sliders set the same things, and show them in full.
  - A new equaliser has its bands at 100, 160, 250, 400 and 630 Hz, and at 1, 1.6, 2.5, 3.5, 5, 6.3 and 8 kHz.
  - An equaliser of an older project had six bands. They are "low", band 4, band 6, band 8, band 10 and "high" now, set as they were. The six new bands are flat, so the sound is as it was.
- **Notch filter.** Takes a narrow band out of a sound and leaves the rest as it was.
  - "frequency" is where the notch is. "width" is how wide it is, in octaves. "depth" is how many dB it takes off at its frequency.
  - To take out a hum: set "frequency" to 50 Hz or 60 Hz, "width" right down, and "notches" to 4 or more. The other notches are at twice the frequency, three times, and so on, where the overtones of a hum are.
  - To take out a tone that rings: turn "width" down, sweep "frequency" until the tone is gone, then turn "depth" down as far as the tone stays away.
  - As an effect: link a modulator to "frequency". The hole then moves through the sound. With "notches" up it is a comb that moves, as a phaser gives. "spread" puts the notches of the right side higher or lower than those of the left, which makes the sound wide.
- **Waveshaper.** Bends the wave of a sound along a curve, which adds overtones. "drive" pushes the sound into the curve, and "volume" brings the level back.
  - "type" is the curve, and "shape" is the thing that belongs to the type.
  - **soft** leans towards a ceiling. The shape is how sharp the bend is: round at 0, a flat cut at 100 %.
  - **fold** turns back from the ceiling, and again from the floor: the more drive, the more turns. The shape is how round the turns are. Round turns sound smoother.
  - **rectify** works on the lower half of the wave. At 0 the wave is as it came. Half way the lower half is gone. At 100 % it is turned up, and the sound is an octave higher.
  - **harmonic** turns a tone at full level into one of its overtones. The shape chooses which: the second at 0, the fifth half way, the eighth at 100 %. A quieter tone gives a mix of the tone and its overtones, so the sound changes as a note dies away. Give it one note at a time.
  - **dead zone** lets nothing through that is quiet. The shape is how wide the zone is. Only the tips of a loud wave come through: thin and broken, as a pedal whose battery is flat.
  - "bias" moves the sound up or down the curve, so that the two halves of the wave are bent unevenly. That adds the even overtones (the octave first), which most of the curves do not give by themselves.
  - The module "Distortion" is the plain tool, with three curves. The waveshaper runs its curve at four times the sample rate, so it leaves far fewer false tones in a high sound. It is 24 frames late for that, and the program makes up for it.
- **Lo-fi.** Makes a sound worse in the ways that old machines do. A new one is a cassette in fair condition. "Presets" has seven more machines: a studio tape, a worn cassette, a broken deck, an old record, an old sampler, a telephone and a radio.
  - **Tape speed.** "wow" is the slow change of the speed, and "flutter" is the fast one. Each says how many cents it moves the pitch up and down, and each has a rate. "random" is how uneven they are: at 0 they go round evenly, and right up they wander.
  - **Tape.** "drive" pushes the sound onto the tape, which rounds the peaks off, the high end first. "head bump" lifts the low end around 80 Hz. "low cut" and "high cut" take the ends off: 300 Hz and 3.4 kHz give a telephone. "dropouts" is how often the tape loses the sound for a moment, and how much of it.
  - **Noise.** "hiss" is the hiss of the tape and "hum" is the hum of the mains, each in dB: right down there is none. "mains" is the pitch of the hum, 50 Hz or 60 Hz. "crackle" is the crackles and pops of a record.
  - **Digital.** "bits" and "sample rate" are those of an old sampler: 12 bits and 26 kHz are a classic one. At 16 bits and 48 kHz this part does nothing.
  - "stereo" is how different the two sides are. At 0 a sound with both sides the same stays so.
  - To use one part alone, turn the others off: "wow", "flutter", "drive", "head bump", "dropouts" and "crackle" to 0, "hiss" and "hum" right down, "low cut" right down and "high cut" right up, "bits" and "sample rate" right up.
  - The noises are heard only while a sound comes in, and for half a second after it. So a song that is stopped is silent.
  - With "mix" between the ends, the wow sweeps against the clean sound, as a flanger does. Keep "mix" at 100 % if that is not wanted.
- **Stereo spread.** Makes a sound wider. It adds a difference between the left and the right that the sound did not have, so it also widens a sound that is the same on both sides.
  - "spread" is how much of that difference is added. "width" is for the difference that the sound came in with: 0 is mono, 100 % leaves it, 200 % doubles it.
  - "type" is what the difference is made from. "diffuse" is a copy of the sound that is smeared in time: the most natural. "delay" is a late copy: more hollow. "detune" is a late copy at a pitch a little higher ("detune", in cents): it moves. "Haas" makes the right side late: the widest.
  - With the first three types, the two sides added to one (mono) give the sound as it was. With "Haas" they do not: listen to the song in mono before that type is kept.
  - "mono below" keeps the bass in the middle: below that frequency the two sides are the same. "side high gain" makes the highs of the difference louder, which sounds more open.
  - The module "Stereo width" is the plain tool: it only makes the difference louder or quieter that a sound has, and pans.
- **Vocoder.** Makes one sound speak with the voice of another. It has two inputs, and each has its name beside its port on the box.
  - Link the sound that speaks to "VOICE": a voice, or a drum loop. A link that is let go anywhere on the box goes there.
  - Link the sound that is to speak to "CARRIER", the small port at the top left: a chord of a synth, a pad, a noise. A carrier with many overtones speaks most clearly: a saw, not a sine.
  - With nothing linked to "CARRIER", a wave inside the module is the carrier: a saw, a square or noise, at the note of "carrier note". So the module can be tried with only a voice.
  - "Bands" is how many bands the sound is cut into. Few are coarse, as a robot of an old film. Many are smooth. "Formant" makes the voice that of a smaller or of a larger mouth, and the notes stay. "Release" is how fast a band closes: long, and the words run into each other as a pad. "Freeze" holds the vowel of the moment.
  - For clearer words: "emphasis" lifts the highs of the voice before it is measured, "sibilance" puts a hiss where the voice has an s or a t, and "highs" lets the top of the voice itself through.
  - Other vocoders call the voice the modulator. In this program a modulator is a module that moves knobs, so the input has another name.
- **Drone.** See below.
- **Rave synth.** The synth sounds of rave records: stabs, hoovers and the basses beside them. One key plays a whole chord ("chord"), as a sampled chord does, so every chord has the same shape. Each note of the chord is a saw, a pulse and a sub. "saw shape" at "chopped" is the saw of the hoover, and "width move" gives it its movement. "bend from" starts each note under its pitch (or over it), and "fall" lets the pitch drop after the key is let go. Drag the dot in the pad: up and down is the filter, and across bends the pitch of the notes that sound, with the middle in tune. With "sampled" on, the chord is a recording that was made at middle C: a lower key plays it slower, so its envelopes are longer and its filter is lower, and "sample rate" and "bits" give it the rough edge of an early sampler. "keys" at "one" plays one note at a time, for leads and basses. Start from a preset: Hoover, Dominator, Mentasm, Minor stab, Sampled 7th, Lo-fi major, Reese, Fifths.
- **EDM Bass.** A bass synth for dance music: the wobbles of dubstep, bass drops, and the bounce basses of hard dance records. It plays one note at a time, two octaves under its key, so the keys in the middle are bass notes. Its sound is two saws, two squares ("detune" moves them apart) and an FM tone: a sine that a second sine bends, by "fm", at "fm ratio" times the note. They go through a filter and a drive. The sub is a clean sine that goes round both. "wobble" opens the filter from its cutoff, and "wobble rate" is how many beats one turn takes: 1/2 beat is a turn for each eighth note. The wobble starts again with each note. Drag the dot in the pad: across is the rate, and up and down is how far the wobble goes. To change the rate from note to note, give the rate a column in the pattern or an automation track. "filter" at "vowel" is a mouth: a low cutoff is oo and a high one is ee, so the wobble talks. "wobble fm" lets the wobble bend the FM tone too, which is a growl. "bend from" starts a note over its pitch: a short "bend time" is the punch of a kick, and a long one is a bass drop. "fm env" bends the FM tone more at the start of a note: this is the knock of a donk. "punch" makes the first moment of a note louder than the rest of it. "drive place" puts the drive after the filter or before it. Start from a preset: Wobble, FM wobble, Growl, Talking, Warp, Sub drop, 808, Donk, Hardbass, Organ bass, Reverse bass, Hard kick. Play the donk, the hardbass and the reverse bass on the offbeat, between the kicks.
- **Looper.** Section 9.
- **Sample recorder.** Section 9.
- **Visualizers.** See below.

### The Drone: a slow sound that is steered on a map

The Drone holds a deep sound for a long time and changes it slowly. It is for dark ambient music and for film music that is to make the listener uneasy. Add a "Drone" and link it to "Main out". Then hold a note key down. A note takes a few beats to come in, so a short press gives almost nothing. Low notes suit it.

![The Drone: its map, its tones as they sound, and its ruler of rates](images/drone.png)

A note is eight tones. Each tone is two sines a little apart, so it swells and fades by itself. Under the tones is a low tone, and over them is a noise of air at their pitches. Four settings steer all of it:

| Setting | What more of it does |
|---|---|
| tension | Chooses the tones of a note: from one note in octaves, through fifths, the overtones of the note, a minor chord, a chord with a tritone and a tight swarm, to the tones of a metal bar. |
| light | Opens the sound: from only the low tones behind a closed filter, to all the tones, an open filter and the noise of air. |
| unrest | Makes the tones move by themselves: the pitch of each drifts, its level swells, and it moves between left and right. At 0 nothing moves. |
| grit | Tears the sound: the tones bend each other, and the wave is folded. |

**The map.** Tension goes across the map and light goes up it. The ring "HOME" is where you put the sound: drag it, or click in the map. The dot is where the sound is now, and the line behind it is where it was. "now" over the map says the same in numbers. The knobs of the four settings are under the map. Under them is the switch "path", with the knobs that go with it.

The sound does not stay at home. "path" chooses how it moves by itself:

- **still:** it stays at home.
- **circle:** it goes round home.
- **wander:** it moves round home with no pattern.
- **between:** it stays near home for a while, then near the second place, "FAR", and back. With this path the diamond "FAR" can be dragged too.

"reach" is how far from home it goes, and the map draws that as a ring round home. "cycle" is how many beats one turn takes. A new Drone takes 192 beats. The tones change pitch as the sound moves across the map: if they slide too fast for you, make the cycle longer or the reach smaller.

**Slow on purpose.** Every time of the Drone is in beats, so it follows the tempo of the song:

- "fade in" and "fade out" are how long a note takes to come and to go.
- "travel" is how long the sound takes to get there when you change tension, light, unrest, grit or the far place while a note sounds. So a value in a letter column of a pattern, or one turn of a knob, is a slow move and not a jump. With no note sounding a change is there at once.
- "glide" is how long the pitch takes in a slide: `G` in the effect column of a note slides to it from the note before.

**The ruler.** "HOW FAST THINGS MOVE" is a ruler of rates from 0.001 Hz to 100 Hz. Under it are the beats that one turn takes at the tempo of the song. Three settings are flags on it, and a flag is dragged along the ruler:

- "beat" is how far apart the two sines of a tone are, in Hz. That is how many times a second the tone swells. Under 1 Hz it is a slow swell, a few Hz is a tremor, and over 15 Hz it is rough.
- "motion" is how fast unrest moves the tones.
- "cycle" is the turn of the path.

The ruler names its parts: a tide is slower than 0.05 Hz, a swell is up to 2 Hz, a tremor is up to 15 Hz, and faster than that is rough.

The small marks under "beat" and "motion" are the eight tones: each has a rate of its own round the setting. More tension spreads the beats, and more unrest spreads the motions. The values of the knobs show a slow rate with three places, as in "0.025 Hz".

**The tones.** "THE TONES NOW" shows the tones of each note that sounds: the pitch across, and the level up. A square is the low tone, the line "FILTER" is where the filter of a note closes, and a ring round a dot is the noise of air.

**The endless slide.** Set "slide direction" to "down" or "up", and all the tones slide with no end, at one octave in the beats of "slide". A tone that leaves at one end comes back at the other, and it is silent there. So the sound always falls, or always rises, and never arrives.

Things to know:

- Up to four notes sound at once, and they can be octaves apart: each note has a filter of its own. A fifth note takes the voice of the note that was let go longest ago.
- In a pattern that loops, write the note once. When the pattern comes round, the note goes on with no gap, and the sound goes on changing.
- A song that is played from the same place sounds the same each time, and the same in a render. Nothing in the Drone is left to chance.
- There is no reverb in the Drone. Link a "Reverb" after it for a room.
- It comes with eight presets ("Presets" in its panel): Black water, Cathedral, Swarm, Iron, Wind, Endless fall, Two rooms and Torn.

### The effects loop: sound that goes out and comes back

The effects loop sends a sound out through other modules and mixes what comes back with it. It is for the stage: one hand on its pad fades effects in and out, and one button leaves the effects to ring out alone.

![An effects loop: drums and bass go in, its main send goes through an echo and comes back, and its dry sound goes through a filter](images/effects-loop.png)

It has two ways round. The **main way** is for the effects that the pad fades in: an echo, a reverb. The **dry way** is for effects on the dry sound itself, so that the dry sound is not heard bare: a filter, a compressor.

It has four inputs and three outputs. Each is a small ring on the edge of its box:

- **A** and **B** (left edge): the two sounds it fades between. One of them is enough.
- **The ring on the right edge** is its output: the mix. Link it to "Main out" or to the next module.
- **MAIN FX** (under the box, at the right) has two rings. The ring at the arrow that points down, away from the box, is the **main send**: the way out to the effects. The ring at the arrow that points up, to the box, is the **main return**: the way back.
- **DRY FX** (under the box, at the left) has two rings of the same kind: the **dry send** and the **dry return**.

To set up the main way:

1. Add an "Effects loop" (it is under "Live effects"). Drag a link from a source onto it.
2. Add an effect, for example a "Delay". Set its "mix" all the way up, so that it puts out only its echoes. The space under the effects loop is a good place for it.
3. Drag from the main send ring of the effects loop onto the delay.
4. Drag from the output of the delay onto the effects loop. You can let go anywhere on its box: the link goes to the main return, because that is the input that can take it.
5. Link the output of the effects loop to "Main out".

To put effects on the dry sound, do the same with the rings at "DRY FX": drag from the dry send ring onto the first effect, and from the last effect onto the effects loop. That link goes to the dry return. The dry sound is then what comes back there. With no link to the dry return, the dry sound is the sound as it came in.

More effects than one can be on a way, one after another. The program refuses a link that brings the main output of an effects loop back to it: only what leaves by a send can come back. So if a link back to the effects loop is refused, look where the effect gets its sound from. It must be a send ring under the box, and not the ring on the right edge.

Its panel has a pad and a button:

- **Across the pad** the sound fades from input A (left) to input B (right). With one input linked, this is its volume: input A is at full volume at the left, and input B at the right.
- **Up the pad** the output fades from the dry sound (bottom) to what comes back from the main effects (top). The dry sound is the sound as it came in or, with effects on the dry way, what comes back from them.
- Each of the two also has a **knob** under the pad. A right click on the knob has "MIDI learn" and "Automation track in the song".
- **Cut/fx** is a button that is held. While it is held, nothing new is sent to the main effects, and the output is only what comes back from them: the echoes ring out alone. The dry sound still goes out by the dry send, so the effects on the dry way go on as they were. Let the button go, and the sound is again as the pad says. The button does not move the dot. Move the dot while the button is held, and you hear that when you let go.

A new effects loop has its dot at the bottom left: input A, dry. What is sent out does not change with the fade from dry to wet: only the output does.

What comes back is 64 frames late (1.3 ms at 48 kHz). The effects loop holds its dry sound back by the same time, so the two are in step, and the program lines every other sound up with its output. Where the effects of one way are later than those of the other, the program holds the other way back by as much. You do not hear this, and you do not have to set anything.

### The Feedbacker: the feedback of a loud amplifier

The Feedbacker makes the sound of a guitar in front of an amplifier that is turned up loud: a note that is held starts to sing by itself, often at a higher pitch. It does not feed its output back. It listens for the strongest tones of what comes in, and a tone of its own starts to ring at an overtone of each. This is the feedback tone.

![A Feedbacker after a bass: its pad, its button and its meter](images/feedbacker.png)

To try it:

1. Add a "Feedbacker" (it is under "Drive"). Link a source to it, and link it to "Main out".
2. Play a note and hold it. After about half a second the feedback tone comes in.
3. Drag the dot in the pad to the right. The note fades and the feedback tone stays.
4. Stop the note. The feedback tone dies away in about three seconds.

How the feedback tone behaves:

- It **comes** in the time that "onset" says, once a tone was heard for a moment. A short noise starts nothing.
- It **holds** at one level, however loud or quiet the input is. Only "feedback" sets how loud it is.
- It **moves with the note**. The vibrato and the bends of the note are in the feedback tone too.
- It **dies away** when the input has stopped, as fast as "damping" says.
- With a new note, the tone of the old note dies away and a new tone comes in.

Its panel has a pad, a button and a meter:

- **Across the pad** is "ride": what you hear. At the left you hear the input alone. At the right you hear the feedback tone alone. The feedback goes on ringing while you do not hear it, so you can bring it in and take it out with one hand.
- **Up the pad** is "feedback": how strong the feedback is. Under 50 % a tone of the input is only held for longer. Over 50 % the feedback tone holds itself for as long as the input goes on. Further up it is louder and has more edge.
- Each of the two also has a **knob** under the pad. A right click on the knob has "MIDI learn" and "Automation track in the song".
- **Swell** is a button that is held. While it is held, the feedback is strong whatever "feedback" says, and it does not die away. Let it go, and the feedback is again as its settings say. The button does not move the dot.
- The meter **Feedback tone** shows how loud the feedback tone is. It also shows this while "ride" keeps the tone out of what you hear.

The other settings:

| Setting | What it does |
|---|---|
| onset | How long the feedback takes to come: 20 ms to 8 seconds. |
| damping | How fast the feedback dies away once the input has stopped. A new Feedbacker has it at 50 %: about three seconds. At 100 % it is a third of a second. At 25 % it is about ten seconds. At 0 % the feedback does not die away. |
| overtone | Which overtone of a tone rings: "auto", the note itself, its octave, the octave and a fifth, two octaves, or two octaves and a third. "Auto" takes the overtone that is nearest to "voice". A low note then rings on an overtone, and a high note on itself. |
| voice | The frequency that the feedback likes best: 150 Hz to 4 kHz. A tone rings strongest here. |
| width | How wide the voice is: half an octave to four octaves. With a narrow voice, only tones close to "voice" ring. |
| tones | How many tones of the input can ring at once: 1, 2 or 3. With 2 or 3, a chord gives a chord of feedback. |
| warmth | How warm the tube stage is. More warmth adds the octave of each tone, lets the stage give way under a loud sound, takes the top off the sound and lifts its body. |
| drive | How hard the sound is pushed into the tube stage: up to 30 dB. At 0 % a quiet sound comes through as it was. |
| volume | How loud the output is. |
| threshold | How loud the input must be for feedback to start. Under this level the input feeds nothing, and what rings starts to die away. |

Things to know:

- **For ever.** With "damping" at 0 % and "feedback" over 50 %, the feedback tone goes on after the input has stopped. It stops when a new sound comes in, when you turn "damping" up, or when you bring "feedback" under 50 %. The preset "For ever" is set like this.
- **The input goes through the tube stage too**, together with the feedback tone. With "drive" and "warmth" at 0 %, a quiet input comes through as it was.
- **Where to put it.** It works best straight after the source, and before a delay or a reverb. An echo of an old note is a tone too, and the feedback follows it.
- **Chords.** With "tones" at 1, one note of a chord rings: the one that was caught first.
- **Noise.** A long hiss can start a tone near "voice". A short noise does not.
- **It is 24 frames late** (half a millisecond at 48 kHz), because its tube stage works at four times the sample rate. The program lines every other sound up with it. You do not have to set anything.
- **Its cost** is about 5 % of one core of the processor while a sound goes through it, and a third of that in silence.
- It comes with nine presets: "Warm stack", "Singing", "Octave bloom", "Scream", "Squeal", "Hollow body", "Edge of feedback", "Chord glow" and "For ever".

### Visualizers: a picture of the sound

A visualizer draws the sound that goes through it. It passes the sound on as it came in, so it can go anywhere in a chain of modules. Its box on the floor has the picture in the place of knobs.

![The six visualizers: the sound goes through each row from left to right](images/visualizers.png)

- **To see a sound,** link a module to the visualizer. Link the visualizer on to the next module, as an effect is linked. A visualizer at the end of a chain needs no link from its output: it draws the sound all the same.
- **To make the picture larger or smaller,** drag the bottom right corner of the box. The size is kept in the project, and Undo takes a change back.
- **The settings** are in the panel, under the picture: click the box, or press F for the full view. A modulator, a letter and a controller move them as they move any knob.
- The picture shows the sound after the volume and the pan of the visualizer. M on its box mutes the sound that goes through it, as on an effect.
- The picture is drawn at any zoom of the floor.
- A visualizer has no row in the list of the pattern editor, no lane in the song editor and no lane in the launcher, because it plays no notes. An automation track of one of its settings is shown after the lanes of the song.

Four of them are tools:

- **Oscilloscope.** The wave of the sound, a line for each side or one for both. "time" is how much time the picture shows. With "trigger" at "rising" or "falling", the picture starts where the wave goes up or down through "trigger level", so that a steady tone stands still. "zoom" makes a quiet wave taller. The word "CLIPS" comes up when the wave is at full level.
- **Spectrum.** How loud each frequency is, from 20 Hz at the left to 20 kHz at the right. Point at the picture to read a frequency, its note and its level. "tilt" lifts the highs in the picture, so that music is about level across it: at 0 the picture shows the true levels. "peaks" keeps a line at the highest level that each frequency had. "detail" at "high" tells low notes apart, and follows fast changes less well.
- **Spectrogram.** The frequencies over time: the newest sound at the right, low frequencies at the bottom, and a loud frequency bright. It shows a sweep, the tail of a reverb, or a hum. "time" is how much time the picture shows.
- **Stereo scope.** A dot for each moment of the sound: where it is between left and right. A mono sound is one upright line, and a wide sound is a cloud. A line that lies flat is a sound that goes silent when the two sides are added to one. The upper bar says how alike the two sides are: +1 is the same on both, and under 0 the sides work against each other. The lower bar says which side is louder.

"freeze" on each of the four holds the picture as it is.

Two are pictures to look at:

- **Sunburst.** Rays round a ring, one for each band of frequencies, as long as the band is loud. The ring gets larger with each low hit ("pulse") and turns slowly ("rate").
- **Ridges.** Lines one behind the other, like a row of hills. The newest is in front. "show" chooses what a line is: the spectrum of its moment, or the wave.

The spectrogram, the sunburst and the ridges have four sets of colours: fire, ice, rainbow and grey.

---

## 5. The pattern editor

![The pattern editor](images/pattern.png)

A pattern belongs to a module (or to a group that is played as one). The list at the left has every module with its patterns: the **+** beside a module makes a new one. A module that has no use for patterns is not in the list. The visualizers are such modules: they only draw the sound that goes through them. One that has a pattern from an older project stays in the list. The triangle marks the pattern that the module plays in pattern mode.

### The grid

Time runs down. Each **track** holds one note at a time, so a chord goes across tracks. "+ Track" after the last track adds one.

| Column | What is typed there |
|---|---|
| NOTE | A note, with the note keys. `1` is a note-off, Shift+1 a note cut |
| VOL | The volume of the note, 00 to FF |
| FX | An effect: a letter and two digits (see below) |
| Pan, Delay, Tune, Chance, Cond | Shown with the "Columns" buttons in the tools. Delay is in 256ths of a row. Tune is in cents. Chance is how often the note plays. Cond is a condition: every second time round, only the first time, only with Fill held |

Moving and editing:

| Key | What it does |
|---|---|
| Cursor keys, Tab, Shift+Tab | Move. Tab goes to the next track |
| `.` | Empties the cell |
| Insert, Delete | Puts a row in, takes a row out |
| Shift and the cursor keys | Selects |
| Ctrl+C, Ctrl+X, Ctrl+V, Ctrl+M | Copy, cut, paste, paste mixed in with what is there |
| Ctrl+Up, Ctrl+Down | Transpose by a semitone. With Shift: by an octave |
| Ctrl+I | Fills the volumes, the effect values or the values of a letter column between the first and the last selected row |
| Ctrl+E, Ctrl+Shift+E | Stretch and squash: the selection is made twice as long, or half as long |
| Ctrl+H | Humanise: changes the volume and the timing of the selected notes a little, by chance |
| Space, Shift+Space | Play or stop, play from the cursor |

**With the mouse:** a drag that starts on a note selects, and scrolls at the edges. A drag up or down that starts on the number of a volume, of an effect or of a letter column turns that number up or down.

In a window that is too low for the whole panel, the panel scrolls with the mouse wheel.

"Edit step" in the tools is how many rows the cursor goes down after a note. The panel at the right sets the length of the pattern, the rows to the beat, the time signature, the number of tracks, the swing, and the number of effect columns. Click a number there to type it. The buttons beside "Rows to the beat" are `/2` and `*2`: half and twice keep every note on a row, so they work on a pattern that has notes in it.

### Effects

An effect is a letter and a number of two hexadecimal digits. Four work with every module:

| Effect | What it does |
|---|---|
| `Q` | Delay: plays the row late by this many 256ths of a row. `Q80` is half a row. A note off or a cut in that row is late too |
| `C` | Cut: cuts the note off this many 256ths of a row after its row starts |
| `S` | Retrigger: plays the note again and again, evenly through its row, each time with the other effects of the row. The second digit is how many times it sounds: `S04` is four times. The first digit changes the volume each time: `S74` is four times, each half as loud as the one before |
| `X` | Set panning: puts the note between left and right. `X00` is left, `X80` the middle, `XFF` right |

Each module adds its own: slide and accent on the acid synth, repeat, reverse and offset on the beat slicer, the slot and the syllable on VocalNoot, and so on. An effect that several modules have has the same letter and name in all of them: `G` is Slide, `O` is Offset and `R` is Reverse. **A right click on an effect column, or Alt+E, lists the effects that can be typed there**, with what the number means. The [reference](REFERENCE.md#modules) lists them for each module.

A letter that means nothing to the module of the pattern is not taken when it is typed: the status line says so. An effect that got into a pattern another way (for example, pasted from the pattern of another module) is drawn struck through, and does nothing.

**More than one effect on a note.** A pattern starts with one effect column for each track. "FX columns" in the panel of the pattern adds a second, third and fourth (FX2 to FX4), and takes them away again. There is always one. The effects in a column that is taken away are lost: undo brings them back.

### Letters: settings that a pattern moves

A **letter** moves settings of modules from the rows of a pattern: the cutoff of a filter opens over a bar, a reverb changes its type on a beat. The project has 26 letters, A to Z. A letter is the same letter in every pattern.

![A pattern with three letter columns](images/pattern-columns.png)

**1. Give a setting to a letter.** Right click the knob of the setting, on the box of the module or in its panel. The menu has the 26 letters under "LETTER".

![The menu of a knob, with the letters](images/knob-letters.png)

- A click on a letter gives the setting to that letter. A second click takes it out again.
- Shift and a click clears the letter first: the letter then moves this setting and no other.
- The first letter that is free has a line under it. A letter that moves something has a coloured edge. A letter that moves this setting is filled.
- A letter can move any number of settings, of any modules. A setting can be in more than one letter.
- A knob that a letter moves has the letter beside it.
- A time that is held in beats joins no letter.

**2. Give the pattern a column of the letter.** The panel of the pattern has the 26 letters under "LETTERS". A click on a letter adds its column to the pattern. A second click takes the column away, with its cells. Undo brings them back.

- The letter columns stand after the tracks, in the order of the alphabet.
- The heading of a column is the letter and its name. A letter with no name shows its first setting.
- A variation has the letter columns of its pattern, and the same cells.
- The pattern of a modulator that is drawn as lines has no letter columns. A pattern of recorded moves has none.

**3. Type values.** A cell holds two digits, 00 to FF. The status line says what the value does: "A is 80: Bass cutoff 900 Hz".

- The setting stays where a cell put it until the next cell of the letter.
- `.` empties a cell. Copy, cut, paste, stretch and squash work as in a track.
- Ctrl+I fills the rows between the first and the last selected row: a sweep.
- A drag up or down on a value turns it up or down.
- The knob in the project is not turned. Point at the knob: it says "Moved by the letter A".
- While the cursor is in a letter column, the panel shows "AT THE CURSOR": what the letter moves, who has it, and its value now.

#### The Letters tab

![The Letters tab](images/letters.png)

The Letters tab lists the 26 letters. "Edit letter" in the panel of a pattern goes there too. For the letter that is chosen:

- **NAME** is the heading of its columns.
- **TRY** is a slider that moves the settings of the letter now, so that a range can be set by ear. Nothing is saved. The next cell of the letter takes the settings back.
- **What the letter moves** lists its settings. "+ Setting" adds one from a list of every setting of every module. The **x** takes a setting out. "Clear the letter" takes every setting out, and the name. The columns of the letter stay in their patterns and move nothing.
- A setting with a knob has a range. **MIN** is where 00 puts the setting, and **MAX** is where FF puts it. Turn the two dials: the values are beside them. A double click puts a dial back. MIN can be above MAX.
- The **curve** is the way from MIN to MAX: Linear, Exp (slow at first), Log (fast at first) or S.
- **Inverse** swaps the two ends: 00 gives MAX, and FF gives MIN.
- A setting with positions (a switch, the type of a reverb) has a table. Each position has the values that choose it, typed as "00, 02, 40-7F". One position is the default: every value that chooses no other position chooses that one. A value chooses one position: if you give it to a second position, it leaves the first.
- At first a switch with two positions takes 00 as the first position and every other value as the second. A setting with more positions takes 00, 01, 02 and so on, and every other value chooses the first.

The panel at the right says who has the letter, which patterns have a column of it ("Open" shows the pattern with the cursor in the column), and what the letter does now.

#### When two things want the same setting

Two patterns that play at the same time can both have a column of one letter. Then one of them has the letter:

- A letter has an **order of owners**. An owner is a module or a group whose pattern has a column of the letter. A new owner goes to the end of the order.
- While both patterns play, the cells of the owner that is higher in the order count. The cells of the other do nothing for that time, and its column is grey with the name of the higher owner in its heading.
- "WHO HAS" on the Letters tab shows the order. "up" and "down" change it.

More than one thing can set a setting. The highest of these has it:

| | Who | When |
|---|---|---|
| 1 | The automation track of the setting | While the song plays (Song mode) |
| 2 | A line that is drawn in a pattern | While that pattern plays |
| 3 | The letters | From each cell until the next thing that sets the setting |
| 4 | Your hand on the knob, a controller, MIDI hardware | Until the next cell |

- A modulator is not in this list. What it gives is added to the setting, whoever has it.
- If two letters move the same setting, the cell that is played last has it. In the same row, the letter nearer to A has it.

A column shows when its cells do nothing:

| What you see | Why |
|---|---|
| The column is grey, with "SONG" in its heading | Song mode is on, and every setting of the letter has an automation track |
| A half mark in the heading | Some settings of the letter have an automation track. The panel says which |
| The column is grey, with the name of an owner | A pattern of a higher owner plays now |
| The letter is struck through | The letter moves nothing yet |

**Start and stop.** When play starts or jumps, each setting that a letter moved goes back to where its knob stands. Then each pattern that plays gives the last value above the place where play starts. So a song sounds the same each time from its start, and the same as a render. Stop changes nothing.

**Older projects.** Before version 0.0.6 a pattern had a parameter column for each setting. When such a project is opened, each of those settings gets a letter, from A on, and each parameter column becomes the column of its letter. Every cell does what it did. If the project has parameter columns for more than 26 settings, the others stay as they were, under "OLD PARAMETER COLUMNS" in the panel: they play, they can be typed into and they can be taken away. A new one cannot be made.

### Lines

A line draws how a setting moves while the pattern plays, as corners that are dragged. The + beside "LINES" adds one. Lines are for the pattern of a modulator.

![Lines in a pattern](images/lines.png)

### Variations

Alt+V makes a variation of the pattern. It follows the pattern and keeps only what you change in it: the rest shows as ghost notes. When you change the original, every variation changes with it. "Make unique" (Alt+U) makes the variation a pattern of its own.

![A variation: the dim notes are those of the pattern it follows](images/variation.png)

### As written and as heard

"As heard" (Ctrl+Shift+W) shows the notes as they are heard under the chords of the song (section 6). "As written" shows what you typed.

### Chord helper and scale lock

- **Chord helper** (Alt+C) shows the notes of the chord and of the key on the note keys.
- **Scale lock** (Alt+L): only the notes of the key can be typed into a pattern.

### Recording notes

Put the cursor in a track and press the red record button (or F10) in pattern mode. After a bar of count-in the pattern plays round and round, and what you play is written into the track. Its timing goes into the delay column, with a note-off where you let go. A chord goes across the tracks. Record again, or stop, ends it. One undo takes it all out.

**Capture** (Ctrl+Shift+F10) makes a pattern of what you just played, though nothing was recording.

---

## 6. The song editor

![The song editor](images/song.png)

Each module, or group, has a **lane**. A **block** in a lane plays one pattern of that module for as long as the block is.

| To do this | Do this |
|---|---|
| Put a block in | Double click on a lane |
| Move a block | Drag it |
| Make it longer or shorter | Drag its end. The pattern plays round and round |
| Take away its start | Drag its start. What is left plays as it did before: the pattern goes on from where it was, as after a cut |
| Put a linked copy of a block after it | Ctrl+D |
| Give a block a pattern of its own | Ctrl+U |
| Set the loop | Drag on the bar numbers |
| Play the song | F6, then Space. F7 goes back to playing patterns |

The panel at the right is for what is selected: the pattern of a block, which variation it plays, how it is drawn. With nothing selected it has buttons to add a marker, a change of tempo, a change of time signature and a change of key.

### Chords and keys

The rows at the top of the song hold the **key** and the **chords**. Patterns can follow them: a pattern written over one chord is moved to fit each chord of the song.

![The chord progression editor](images/chords.png)

- "Chord editor" opens the progression editor at the bottom. Build a progression from the chords of the key, from the circle of fifths, or by typing names ("C minor 7", "F add6", "G/B"). "Put in the song at bar N" writes it into the chord track.
- To change a chord of the progression, work on its card. The chord keeps its place and its length.
  - **Type another chord:** click the name on the card, type the new name and press Enter. Escape leaves the chord as it was.
  - **Pick another chord:** click the card to select it. Then click a chord of the key or of the circle of fifths: it goes in the place of the chord of the card. The card stays selected, so you can try one chord after another. Click the card again to let it go.
  - **Move a chord:** drag its card to another card. A line shows the side of that card that it will be on.
- To change a chord of the song, double-click it in the chord track, type the new name and press Enter. The panel on the right has the same name field for the selected chord.
- How a pattern follows the chords is chosen in its panel, under "FOLLOW CHORDS":

  | Choice | What happens | Good for |
  |---|---|---|
  | Off | The pattern never moves and never changes pitch | Drums, sound effects |
  | Lock | It moves in time with the chords when they are moved, and never changes pitch | Drum fills that belong to a chord change |
  | Shift | The whole pattern moves up or down with the root of the chord | Simple bass lines and riffs |
  | Smart | Each note keeps its job in the chord: the root stays the root, the third stays the third | Arpeggios, pads, melodies |

### Polymeter and fit

A pattern can have a time signature of its own. A block of a 7/8 pattern under four bars of 4/4 draws a line where the pattern starts again, and says when the two line up. "Start again on the bar" in the panel of the block stops the drift.

Hold **Alt** and drag the end of a block to **fit** the pattern to the new length: three beats can last four beats of the song ("fit 3:4").

### Automation tracks

An automation track is a line across the whole song for one setting: for example the cutoff of a bass that opens slowly through a verse. While the song plays, the setting follows the line. In the picture at the top of this chapter, the row "Bass cutoff" is an automation track.

- To make one, right click the knob of the setting (on the box of the module or in its panel) and choose **"Automation track in the song"**. The track starts level, at where the knob is. A setting has one track.
- The track is a row under the lane of its module. If the module is in a group that has one lane, the row is under the lane of the group. A folded lane hides its tracks.
- Click in the row to make a corner. Drag a corner to move it. A right click on a corner takes it out. The line is straight from corner to corner, and level before the first and after the last.
- A corner goes to the snap of the song (a bar or a beat). Hold Shift for any place.
- The **x** at the left of the row deletes the track.
- Time that is put into the song or taken out moves the corners, as it moves the blocks.
- While the song plays, the track has the setting. If you turn the knob, it goes back. Point at the knob: it says "Moved by its automation track in the song". While patterns play alone (F7), the track does nothing.
- A time that is held in beats has no automation track.
- If a letter moves the setting too, the letter is shown at the left of the row. While the song plays, the track has the setting, and the letter does not move it. A letter column whose settings all have tracks is grey in Song mode.

With "Knobs to automation tracks" on, a recording makes automation tracks of the knobs you turn: see the next two parts.

### Recording into the song

The red record button (F10) in the timeline starts the song and records what you do into it. The song stays as it is, and the recording is put into it.

1. Put the cursor where the recording starts. To record one part of the song round and round, set the loop first: drag on the bar numbers.
2. Press record. The song starts at the cursor. If a loop is set and the cursor is not in it, the song starts at the start of the loop. If the song plays already, it plays on, and the recording starts at that moment.
3. To start at the start of the loop, hold Shift and click record (Shift+F10). With no loop, the song starts at its own start. This starts the song again if it plays already.
4. Play: turn knobs in any view, play notes, move controllers.
5. Press stop, or record again. After record again the song plays on. Record is off after both. Undo takes the whole recording back in one step.

**"Knobs to automation tracks"** is a switch in the tools of the song editor, in the timeline and in the launcher. It is off at first, and it is kept with the project.

- **Off:** a knob that you turn during a recording is turned, and nothing of the turn is kept. A setting that has an automation track stays with its track.
- **On:** a knob that you turn during a recording becomes an automation track of its setting.
- The reason for the switch: an automation track has its setting for the whole song, and takes it from every letter. So a track is not made by accident.

What the recording keeps:

- **The knobs you turn**, with the switch on, become automation tracks at once. A knob that you let go of stays where you put it: until the next move that was recorded, or to the end of the loop, or to the place where you stop. A setting that had a track already keeps its line before your first move and after that place.
- **With a loop**, each time round plays what the times before recorded. A knob that you hold takes the place of the earlier moves that the song comes to. A knob that you turn and let go of leaves the later moves in. The moves of other knobs stay.
- **The notes you play** go into a new variation of the pattern of the block that you play over, in a track of their own. That part of the block plays the variation, and the pattern itself is not changed. The next time round adds to the same variation. Where the lane has no block, the notes go into a new pattern called "Played", in whole bars.
- The moves of controllers and the sound of a module are recorded as before (see [Recording](#9-recording)).

While record is on, the song does not stop at the end of its last block.

### The launcher

![The launcher](images/launcher.png)

"Launcher" (Shift+F6) is the second view of the song editor: patterns are started and stopped by hand, on the bar.

- "+ Add scene" adds a row of slots. A scene takes the next pattern of each lane.
- Click a slot to start it. It comes in on the next bar. The button of a scene starts its whole row.
- A right click chooses a slot without starting it. Its panel sets the pattern, and what happens after a set number of times round: the next slot, a random one, another variation, or stop.
- With headphones set on the Settings tab, **H** plays the chosen slot for you alone before you start it.

**Recording a performance.** The red record button (F10) in the launcher clears the song and writes a new one from what you do.

1. Press record. If the song holds something that the recording clears, the program asks first: "Clear the song and record a new one?". The blocks go. The automation tracks go only with "Knobs to automation tracks" on: with the switch off they stay, and the question says so. The patterns, the scenes, the modules, the chords, the changes of tempo and the markers stay. Undo brings the old song back.
2. Start a slot. The song is written from bar 1.
3. Play: start and stop slots, turn knobs, play notes.
4. Press stop, or record again. The recording is in the timeline, and record is off. Undo takes the whole recording back in one step.

What the recording keeps:

- **The slots you start** become blocks.
- **The knobs you turn**, with "Knobs to automation tracks" on, become automation tracks. This goes for a knob in any view (go to the module editor and turn it there), and for a control of the MIDI hardware that has learned a setting. The value from before you touched the knob is at the start of the song, so the song starts as it sounded.
- **The notes you play** on the keys go into a new variation of the pattern that the lane plays, for that time round only, in a track of their own. The pattern itself is not changed, and the other times round play it as it was. Where the lane plays nothing, the notes go into a new pattern called "Played", in whole bars.
- The moves of controllers and the sound of a module are recorded as before (see [Recording](#9-recording)).

Not recorded: mute and solo, the faders of the mixer, and the tempo.

If record was switched on in the timeline before the launcher was opened, nothing is cleared: the recording takes the place of the blocks of the lanes it played, for the time it lasted.

---

## 7. Samples

### The browser

![The browser](images/browser.png)

**Ctrl+B** opens the browser. It lists samples, SoundFont files, presets, saved groups, modules and projects, with search, favourites and tags, and it plays a sample before you use it. Drag a sample onto the floor (a new sample player), onto a module, or onto a slot.

The samples it lists are those of the folder that you last loaded a sample from, with the folders inside it. So load one sample by hand first: click an empty slot in the panel of a sample player and choose a file.

The projects it lists are those of the folder that you last opened or saved a project in, with the folders inside it. A folder that holds the source code of noot is not looked through: the projects and samples in it are test files.

### The sample loader

![The sample loader](images/sample-loader.png)

The sample loader opens where a sample is loaded: "Load" beside a slot in the panel of a module, "Load a file" in the sample editor, and "Add a stem file..." in the dialog "Stems". With it you hear a file before you load it.

**The three parts**

- The left has the places: the samples that were loaded lately, the bookmarks, and your home folder. When the project has a file, the folder of the project is there too.
- The middle has one folder: its folders first, then its files. It lists only what the slot can take.
- The right has the chosen file: its name, its length, its rate and channels, its wave, and its loop if it has one.

**To choose and to load**

- A click on a folder opens it. "Up" goes up one folder.
- A click on a file chooses it, and plays it. One click loads nothing.
- A double click on a file loads it. So does "Load", for the chosen file.
- "Cancel" closes the loader. Nothing is loaded.

**To hear a file**

- "Play when chosen" is on at first. With it off, a chosen file is shown and is silent.
- "Play" plays the chosen file, or stops it. While a file plays, a line moves over its wave.
- The note keys play the chosen file at the pitch of the key. These are the keys that play a module: Z, S, X, D, C and on, and Q, 2, W for the octave above. The key for C-4 plays the file at its own pitch. That is how a new Sample player plays it too. The octave is that of the pattern editor.
- A file with a loop goes round its loop for as long as the note key is down. A file with no loop plays to its end.
- "In time with the song": a file that is chosen waits for the next beat of a song that plays. A note key never waits.
- One sound plays at a time.

**Keys**

| Key | What it does |
|---|---|
| Up, Down | Choose the file before or after |
| Enter | Open the chosen folder, or load the chosen file |
| Backspace | Go up one folder |
| Space | Play the chosen file, or stop it |
| The note keys | Play the chosen file at that pitch |
| Esc | Close the loader |

**Bookmarks.** "Bookmark" keeps the folder that is shown. The folder is then listed at the left under "BOOKMARKS", by its name. A click goes there. The button is lit in a folder that is kept: click it again to let the folder go. The program keeps the bookmarks in its settings, for every project.

**Loaded lately.** The left lists the last 12 files that were loaded, the newest first. A click chooses one, a double click loads it. The list shows only what the slot can take, and leaves out a file that is gone.

**Zip files.** A zip file is a folder: its name has the mark of a folder, as in "pack.zip/". Nothing is unpacked to the disk, and the zip file is not changed. The project keeps the sound, so the zip file can go away afterwards.

**Tracker files.** A tracker file is a song of another tracker, with its samples inside: a .mod, .s3m, .xm, .it or .mptm file. It is a folder too. In it is one file for each sample: "01 kick", "02 bass". The number is the number of the sample in the tracker.

- A sample comes with its pitch. It is in tune at the root note of a Sample player.
- A sample comes with its loop. The line under the wave says where the loop is. The Sample player goes round a loop when its switch "loop" is on.
- A sample of an .it file can have two loops. The one for while the key is down is taken.
- How loud a sample is in its song, its place from left to right, its vibrato and its instrument do not come with it.
- A sample that is packed as ADPCM, Ogg or MP3 is listed, and the loader says that it cannot be read. An AdLib instrument is not listed.
- A .mod file with 15 samples is not read.
- The song of a tracker file is not read: NootTracker loads its samples only.

### The sample editor

![The sample editor, with slices](images/sample-editor.png)

The tab "Sample" is the sample editor. "Edit" beside a slot in the panel of a module opens the tab with the sample of that slot. The tab keeps its sample while you work in another tab.

**The list of samples** is at the left.

- "IN MODULES" has each module that loads a sample, with the slots that have one. A click on a sample opens it.
- "BENCH" has the samples that are in no slot: a song, or a loop that is to be cut up. "Load a file" loads a file to the bench. A sample on the bench makes no sound in the song.
- The program reads WAV, FLAC, Ogg Vorbis and MP3 files, into a slot and onto the bench.
- A sample can come out of a zip file, a sample pack for example, or out of a tracker file. The sample loader shows each as a folder: see "The sample loader" before this part.
- Drag the selection from the wave to a module in the list. A copy of it goes to the first free slot of that module. On a slot in the list, the copy replaces the sample of that slot.

**The bench and the project file.** The sound of a bench sample is in a temporary file, so that the project file stays small.

- "Keep in the project" saves the sample with the project.
- When you save and the bench has samples that are not kept, the program asks once: keep them in the project, or save without them.
- A bench sample that is not kept is gone when the program closes. After a crash, the autosaved copy finds it again.
- "Take off the bench" takes the sample off the bench.

**To hear the sample.** "Play" over the wave plays the selected part of the sample. With no selection, it plays from the place where a paste goes, to the end. The sample is heard as it is, and not through its module.

- Space does the same in this tab. While the sample plays, Space stops it.
- In this tab, Shift+Space plays or stops the song. In the other tabs, Space does that.

**To see more of the sample, or less.** The strip above the wave has all of the sample, and the part that is in view is marked on it. A click or a drag on the strip moves the view.

- The mouse wheel over the wave zooms. What is under the pointer stays under it. Two notches of the wheel show half as much of the sample, or twice as much.
- The keys = and + zoom in, and the key - zooms out. The buttons "+" and "-" do the same. They zoom around the selection when it is in view, and else around the middle.
- The key F and the button "Fit" show all of the sample.

**The edits**

- Drag in the wave to select. Trim, cut, copy and paste work on the selection.
- "Fade in" and "Fade out" (with a length in ms), "Silence", "Reverse", "Normalise" and "Gain". "Silence" needs a selection or picked slices. "Normalise" also takes away a steady offset of the wave.
- "Rate" and "Bits" change the sample rate and the number of bits of the sample.
- "Set loop" makes the selection the loop. "Crossfade loop" smooths the join.
- "Back and forth" is for a sample with a loop. With it, the sound turns round at the end of the loop, plays backwards to the start of the loop, and turns round again. Such a loop has no jump in it, so it seldom clicks. Trackers call it a ping-pong loop. The Sample player plays it with its switch "loop" on. The Clip player and the Granular synth take the loop as a part of the sample, and do not turn round.
- "Reset" puts the sound back as it was loaded. The tempo of the sample stays.
- In a narrow window the tools are in more rows.

**Snap.** "Snap" says what an end of the selection goes to, and what a slice marker goes to when you drag it.

- "Off": nothing. "Zero crossing": the nearest place where the wave goes through zero, so that a cut does not click.
- "Hits": the nearest hit. The program looks for the hits of the sample when you choose this.
- "Beats" and "Bars": the nearest beat line or bar line. The sample needs a tempo for these.
- "Markers": the nearest slice marker.
- The two ends of the sample are places to snap to, with every choice.
- Hold Alt, and the snap is off for as long as you hold it.

**Tempo, beats and bars.** A sample can have a tempo. The wave then has a faint line at each beat and a stronger line at each bar, and the ruler counts the bars.

![A drum loop with its tempo found: the grid, the hits and a slice for each bar](images/sample-tempo.png)

- Type the tempo in "Tempo". An empty field takes the tempo off. "/2" and "x2" halve and double it. "Tap" takes it from your taps on the beat.
- "Detect" finds the hits, the tempo and the beats of the sample. It runs in the background. While it runs, the button says "Stop".
  - With a selection, it looks for the beats in the selection only. The first beat that it finds there is the first beat of bar 1. Use this for a song that starts with no beat, or whose tempo changes.
  - With one stem ticked and nothing else, it looks for the beats in that stem. In a song with stems, tick the drums.
  - The ticks of the hits are always those of the whole sample.
- A tempo that is found can be half or double the true one. If the grid has too many or too few beat lines, press "/2" or "x2".
- Select a number of bars, set "The selection is" to that number, and press "Set the tempo". The tempo is worked out from the length of the selection, and a bar line goes to its start. This way cannot be wrong by half or double.
- "Bar 1 here" puts the first beat of bar 1 where the selection starts. The program does not find where bar 1 is: a bar is counted from the place that you give.
- "Beats in a bar" is that of the song at first.
- "Grid" is "Steady" or "Follows the beats". A steady grid has one tempo: it is right for music that a machine played. A grid that follows the beats has a line at each beat that was found: it is right for a band, whose tempo moves. Detect chooses "Steady" when four beats in five are in one steady row. Before the first beat that was found, and after the last, the lines go on at the tempo.
- In a grid that follows the beats, each beat that was found has a grip at the foot of the ruler. Drag the grip to move the beat.
- "Song to this tempo" sets the tempo of the song to that of the sample.
- Each hit that was found has a short tick at the top edge of the wave. A stronger hit has a longer tick.
- The head of the list at the right says the tempo, how many beats and bars the sample has, where bar 1 is, and how many hits were found.

**Slices**

- "Find slices" puts a marker at each hit. The sensitivity slider finds more or fewer.
- "Slice evenly" cuts the sample into equal parts. **K** adds a marker where the selection starts.
- "Slice by grid" puts a marker at each beat or bar of a sample that has a tempo: every 1 or 2 beats, or every 1, 2, 4, 8 or 16 bars. A step of its stepper slices again.
- With a selection, "Slice by grid" puts its markers into the selection, counted from its start, and at its two ends. The markers outside the selection stay.
- The list at the right has each slice, with where it starts and how long it is. In a sample with a tempo, a slice that starts and ends on a beat is said in bars: "17" is the first beat of bar 17, and "17.3" is its third beat.
- A click on a slice picks it, in the wave or in the list. Shift picks a run of them, Ctrl one more. The fades, "Silence", "Reverse", "Normalise" and "Gain" then work on each picked slice by itself.
- In a beat slicer, each note from C-4 up plays one slice. The flag of a slice and the list show its note.

**Send to slots.** "Send" puts copies of sound into the slots of a module. The sample that is cut stays as it is.

- What is sent: the selection, the picked slices, or all slices. A sample with no slice markers is sent whole.
- Where it goes: a module that loads a sample (a sample player, a beat slicer, a clip player, a granular synth), or a new module of one of these kinds. A new module is put below the others, and has no links yet.
- "First slot" is the slot of the first piece. With "Only free slots", the pieces pass over the slots that have a sample. Without it, they replace what is there. The dialog shows each slot, and says what is replaced.
- For a beat slicer, the pieces can also go into one slot, with a slice marker between them.
- "Fade the ends" fades each piece in and out over 2 ms, so that it does not click.
- Each new sample is named after the sample it is from, with the number of its slice. In a sample with a tempo, a piece that starts on a beat is named by its bar: "Night drive - bar 17".
- A piece of a sample with a tempo keeps the tempo, when it has two beats or more in it. Opened in the editor, it has its grid. A clip player is told how many beats each clip lasts. A beat slicer is told too (its setting "beats"), when every piece that was sent lasts as long. So a loop that is cut from a song keeps to the tempo of your song.
- One undo takes the whole send back.
- In a beat slicer, set "slot" to a slot with one piece, and the notes play that piece higher or lower.

**Stems and lanes.** A stem is one part of a mix: the drums, the bass, the voice, or the rest. A sample on the bench can have stems. Each stem is a lane under the sample. The sample itself is the lane "Mix".

![A drum loop with its hits and its tones as two stems, each a lane under the sample](images/sample-stems.png)

- "Split into stems" opens the dialog "Stems". The button is at the head of the right column, under "STEMS", while a sample on the bench is in the editor. For a sample in a slot of a module, the column says to load the song to the bench. The dialog has these ways to get stems.

![The dialog "Stems", on a computer that does not have the model yet](images/sample-stems-dialog.png)

- "Spleeter model": four lanes: vocals, drums, bass and other, which is the rest. The model is that of Deezer, from 2019. Each stem has some of the other sounds in it, and can sound thin or watery. It is good enough to sample from.
- The program has no model in it. The model is 4 files, 78.7 MB together. "Get the model..." shows where the files come from, how large they are, who serves them and which licence they have. The program fetches them only when you then press "Fetch 78.7 MB". "Stop the fetch" ends a fetch.
- The program fetches over https only, with the `curl` or the `wget` of the computer. It uses a file only when it is the file that this version of the program knows.
- The other way to get the model: fetch the four files with a browser, from the page that the dialog shows. Then press "Model files on this computer..." and choose one of them. The files are `vocals.wide.fp16.onnx`, `drums.wide.fp16.onnx`, `bass.wide.fp16.onnx` and `other.wide.fp16.onnx`.
- The files go into the folder `models/spleeter-4stems` of the settings folder. They are not part of a project. To take the model off the computer, delete that folder.
- The model takes about 17 seconds for four minutes of stereo sound, on a computer with 16 threads. It needs about 1.5 GB of memory in that time.
- "Demucs": four lanes, cleaner than those of the Spleeter model. Demucs is a program of its own: see https://github.com/adefossez/demucs. The dialog offers it only when the program `demucs` is in a folder of PATH.
- NootTracker runs Demucs on the sample, or on the selection, and reads its files back. This can take minutes. The first time, Demucs fetches its own model from the internet. Its makers say that the licence of that model is not clear: it was trained on music that was for research only.
- "Stem Fission": four lanes, from a model of 2026. Stem Fission is a program of its own: see https://github.com/facebookresearch/stem-fission. Its makers install it with `uv tool install --python 3.12 git+https://github.com/facebookresearch/stem-fission`. The dialog offers it only when the program `stem-fission` is in a folder of PATH. If a terminal finds `stem-fission` and the dialog does not, start NootTracker from that terminal. When it is offered, it is the way that is chosen when the dialog opens.
- Under "THE MODEL OF STEM FISSION", choose its small model (1.8 GB) or its large one (4.1 GB). The small one is faster and is for a computer at home. The large one is the best that it has, and is about 40 times slower.
- Stem Fission fetches a model from the internet by itself, the first time that it runs with it. So with a model that is not on the computer, "Make the stems" first says what it will fetch, from where and to where. Nothing runs until you press "Make the stems, and let it fetch 1.8 GB". NootTracker fetches nothing.
- Its makers say that it needs a graphics card to be fast. With no graphics card, the small model took about five times the length of the sound, on a computer with 16 threads: 165 seconds for 32 seconds. It needs about 3.5 GB of memory in that time.
- Stem Fission does not say how far it is. The dialog shows the time so far. "Stop" ends it.
- "Stem files": the files that another program or a web service made from the song. "Add a stem file..." reads one file as one lane, with the name of the file. The dialog stays open for the next file.
- A stem file must be as long as the sample, to a tenth of a second. So add the stem files before you trim or cut the sample. A file with the name of a lane that is there replaces the sound of that lane.
- "Hits and tones": two lanes, built in. The hits are what starts suddenly: drums, plucks. The tones are what sounds on: chords, bass, voice. It takes the drums out of a loop. It does not tell instruments apart.
- "Centre and sides": two lanes of a stereo sample, built in. The centre is what the two sides have in common: often the voice, the kick and the bass together. The sides are what is left.
- In a window less than 860 points high, the dialog shows the text of the chosen way only, so that its buttons stay in the window.
- Each way but "Stem files" works on the selection or on the whole sample. Stems of the selection are silent outside it. They take the place of the stems that the sample had.
- The stems of the Spleeter model and of the two built-in ways add up to the sample. The stems of Demucs and of Stem Fission nearly do.
- The work runs in the background. The dialog and the right column say how far it is, and each has "Stop". "Hits and tones" takes about 11 seconds for four minutes of stereo sound. You can use the editor in that time. If the sound of the sample changes in that time, the sample does not get the stems.
- The selection, the grid and the slice markers go through all lanes.
- "S" on the head of a lane: only the lanes with S are heard. "M": the lane is not heard. With an M on a stem, the other stems are heard together, and "Mix" is not. A lane that is not heard is faint. S and M are for listening only.
- The tick on the head of a lane: the fades, "Silence", "Reverse", "Normalise", "Gain" and "Crossfade loop" work on the ticked lanes. At first only "Mix" is ticked.
- Trim, cut, delete, paste, "Rate" and "Bits" work on all lanes, so that the lanes stay in step. What is copied from a lane is pasted into the lane of the same name. A paste from a sample with no stems puts silence into the stems.
- "Send" takes each piece from each ticked lane. The name of a piece of a stem says the stem: "Night drive - drums - bar 17". In one slot of a beat slicer, each ticked lane becomes one sample. A drag of the selection to the list does the same, from the slot that it is dropped on.
- "Reset" takes the stems off when they are not as long as the sample was when it was loaded.
- In the dialog, "Take off" beside a stem takes that stem off, and "Take all stems off" takes all of them off.
- The stems are kept where the sample is kept: in temporary files, or in the project file when the sample has "Keep in the project". Each stem is as large as the sample.
- A sample in a slot of a module has no stems.

In a pattern of a beat slicer, `E03` plays the slice three times over, `R00` plays it backwards and `O80` starts it half way in.

---

## 8. Voices: VocalNoot, UtaNoot and AutoNoot

All three are under "Voice Manipulation" on the Inputs page of the list of modules.

### VocalNoot: a voice that is worked out

VocalNoot sings words that you type. Nothing is recorded: the voice is made from a model of the throat and the mouth.

![VocalNoot, with its words and how they will be sung](images/vocal.png)

1. Add a "VocalNoot" and link it to "Main out". The note keys sing "ah".
2. Its panel lists 16 **slots**. Click the first, type a line of words and press Enter.
3. Under the list is how the line will be sung, word by word, with the sounds of each word. A word with a question mark was not in the dictionary: click it and type its sounds (`m ee - k oo`).
4. **"Lyrics"** opens a notepad for the words of a whole song: each line of it is one slot.

**A note for each syllable** (how a new VocalNoot starts). The pattern has the tune and the slot has only the words: each new note in the track sings the next syllable at the pitch of the note.

![A pattern that sings, with the Sung column](images/pattern-vocal.png)

| In the pattern | What it does |
|---|---|
| A note | Sings the next syllable at that pitch |
| `G00` on a note | Keeps the syllable and slides to the new pitch: one syllable over several notes |
| `Y06` | Goes to the sixth syllable of the line |
| `W03` | Goes to slot 3, from its first word. The notes after it stay there until the next `W` or the end of the pattern. `W00` goes back to the slot of the track. It needs no note in its row |
| `B00` in a row with no note | A breath that uses up no syllable |
| A comma in the words | A syllable of its own: the note that gets it takes a breath. The Sung column shows `(breath)` |

The **Sung** column of the track shows, dimmed, what is sung on each row. The heading of the track shows the slot at the cursor.

To start with, track 1 sings slot 1, track 2 sings slot 2, and so on. The panel of the pattern can give a track another slot, and `W` changes the slot part way through.

The way of singing is set for each slot, under "How slot N will be sung". **"All slots"** beside it gives every slot the way of the slot that is shown. If `W` goes to a slot that is sung by its marks, and you wanted a note for each syllable, press this button.

**Marks in the text** (the other way). The line holds its own tune:

| In the text | What it does |
|---|---|
| `He[C4:3]llo[E4:1]` | "he" on C4 for three steps, "llo" on E4 for one |
| `[E4-F4:3]` | A slide from E4 to F4 over three steps |
| `[:2]` | A silence of two steps |
| `Ooh(Aah)` | Holds "oo" while the key is down, and sings "ah" when it is let go. A pause just before the round brackets lasts until the key is let go |
| `,` | A pause of one step, with a breath. `,[:4]` makes it four steps |
| `.` | A silent pause |

A note at the root note (C-4) sings the line as written. Any other note moves all of it up or down.

The knobs of the voice are in the panel under what they belong to. Under the slots: how a slot is played. Under the mouth: open, front, round, nasal and morph. Under the overtones: which one is picked out, and how strongly. Then "voice" (size, effort, breath, growl), "pitch" (vibrato, its rate, drift, glide) and "consonants and breaths". "breaths" says how loud the breaths are. "hiss" says how loud the sounds that hiss are ("s", "sh", "ch"): turn it down if they are too sharp. For throat singing, try the presets "Whistled throat singing" and "Deep throat singing".

### UtaNoot: a recorded voice from a UTAU voice bank

UtaNoot is used like VocalNoot and sings with the recorded voice of a UTAU voice bank. You need a voice bank: the program comes with none. Read the terms of the bank that you use, and keep to them.

1. Add a "UtaNoot" and link it to "Main out".
2. Click its slot "BANK FOLDER OR ZIP FILE" and choose the bank: its zip file as it was downloaded, or its folder. The bank stays where it is, and the project keeps its path.
3. The panel says what kind of bank it is and how to type for it. For a bank of Japanese syllables, type kana or Latin letters (`ka ze ga fu i te`). For a bank of English sounds, type English words.
4. **"Words in"** at the top of the bank is the language of the words: English or Japanese. Choose "English" with a Japanese bank to type English lyrics: each word is sung with the Japanese syllables that are nearest to it, so `street light` is sung as "su to ri to, ra i to".

Everything else is as on VocalNoot: slots, "Lyrics", a note for each syllable, the marks, a comma for a breath (the recorded breath of the bank, where it has one), and `W`, `G`, `Y` and `B` in a pattern. "Find a piece" lists the names of the pieces of the bank: a click puts one into the line between slashes (`/- ka/`), which sings that piece whatever the words say.

### AutoNoot: tuning a recorded voice

1. Add an "AutoNoot" and load a recording of one voice into its slot: singing, with nothing else in it.
2. Its notes are found. A double click on the module shows them.
3. Set the key of the song at the top of the Song tab, turn "correct" up, and play: each note is moved to the nearest note of the key. For the hard, stepped sound, turn "vibrato", "drift" and "slides" to 0.

![The notes that were found in a recording](images/voice-notes.png)

"Edit notes" opens the notes over the whole floor. Drag a note up or down for its pitch, or by an end for its timing. Cut, join or silence it. Two clicks put it back. "Make a pattern" writes a pattern of the notes, so that you can change the tune there. Each track of that pattern sings the same recording at its own pitch, for harmonies. "Mark a place" on a note gives an effect such as `P02`: typed in a pattern, the recording goes on from that place, to sing a phrase again.

---

## 9. Recording

### Sound

1. Add "Sound card in". This switches the input on, and chooses it as what is recorded: a red ring on its box shows that.
2. Link it to an effect or to "Main out" to hear yourself. Use headphones with a microphone.
3. On the Settings tab, "Measure with a click" finds out how late the input is.
4. On the Song tab press F6, then the red button. The song starts, and the input is recorded. A new lane holds the recording when you stop. With a loop set, each time round is a take.

Any module that makes a sound can be recorded in its place: right click its box and choose "Record it with the song".

"Rec" on an empty slot of a sample player records into that slot.

**Ctrl+F10** records everything that goes to the sound card into a wav file beside the project, until it is pressed again.

### The sample recorder

![The sample recorder and its panel](images/sample-recorder.png)

The sample recorder (under "Outputs") records what comes into it straight into a sample slot of another module. It is made to be flicked from a pattern: resample a phrase while the song plays, and play the result a bar later.

1. Add a "Sample recorder" and link a sound to it.
2. In its panel, click the button under "RECORDS INTO" and choose a slot: any slot of a sample player, a clip player, a beat slicer, a granular synth, a wavetable synth or an AutoNoot.
3. Flick the switch **on**: it records. Flick it **off**: the sample in the slot is replaced by the recording. One undo puts the old sample back.

The switch is a setting like any other. By hand it is the "Record" button on the box, or "off | on" in the panel. In a pattern, give "record" to a letter and give the pattern a column of that letter: `FF` in a row switches it on and `00` switches it off, exact to the row. A controller or a modulator can flick it too. It works with the stage lock on.

A recording can be two minutes long. It arrives a moment after the switch goes off, a longer one a little later.

### Loops

![The loop station, played from its view](images/loops.png)

The **looper** records loops on the beat into its slots, and plays them round and round.

1. On the start screen choose "Loop station". Press F9 and then F12 for its view over the whole window.
2. Click pad 1, play something for a bar or two, and click it again. The loop plays, and the first loop sets the tempo.
3. Click pad 2 for the next loop, which starts and ends on the bar.
4. A click on a pad that plays adds a layer. Another click ends the layer.
5. The grid sends each loop to the echo, the filter and the crusher, or past them. Esc goes back.

Every loop is kept in the project as a take. The panel of the looper has the speed, the direction, the volume and the takes of each slot.

#### The slots of the routing matrix

![The routing matrix in the panel, with two slots saved](images/matrix-slots.png)

The grid of a routing matrix can be saved to eight numbered slots. The knob "slot" then selects the slot that plays, and so changes where every sound goes in one step.

1. Select the routing matrix in the module editor. Its panel has the grid, and "SLOTS" under it.
2. Set the grid. Click an empty slot: the grid is saved there, and that slot plays.
3. Change a square. The change is in the grid, and the slot stays as it was saved. The knob "slot" goes to "off", which means that the grid plays.
4. Click another empty slot to save the new grid there.
5. Click a saved slot to play it. The grid shows what the slot holds.

- **Save over a slot:** hold Shift and click it. A right click on a slot offers "Save to slot" and "Clear slot".
- **What is saved** is what the grid shows. So while a slot plays, Shift and a click on another slot copies it.
- **An empty slot** changes nothing: while "slot" stands at it, the grid plays.
- **While a slot plays**, the slot has every square. A modulator, a letter or an automation track that moves a square is not heard until "slot" is at "off" again.
- **If a letter, an automation track or a modulator selects the slot**, your hand cannot put "slot" to "off". A square that you change then changes in the grid, and the slot plays on. The status line says so.
- **From a pattern:** give "slot" to a letter (a right click on the knob). In the letter column the value is the number of the slot: 03 plays the third slot, and 00 plays the grid.
- **From a controller:** "slot" is a knob like any other. It takes a control of your hardware, a place on a view of the controller editor, an automation track and a modulator. The dot beside it puts it on the box of the module.

---

## 10. Controllers, MIDI and the stage

![The controller editor](images/controllers.png)

The controller editor (F9) is a desk of your own to play the song from. It scrolls when its controllers reach past the window.

1. **Tag a setting:** right click a knob anywhere and choose "Tag for the controller editor". Tagged settings are listed at the left of the desk.
2. **Drag a tagged setting onto the desk** to make a controller for it. It can look like a knob, a slider or a button. "+ Controller" adds the other kinds:

   | Controller | What it does |
   |---|---|
   | Cross-fader | Two settings, one at each end |
   | Viewport | A dot that is moved in a square and blends its four corners. Each corner has values for several settings |
   | Switch | Two or three positions. Each sets several settings at once: "Verse", "Break", "Chorus" |
   | Scene | A button that takes the controllers of the view back to where they stood when it was made, at once or over a time |
   | Tempo | Tap, faster and slower |
   | Label | A name and a rule, to put the desk in order |
   | Of a module | The slots of a looper as buttons, the squares of a routing matrix, the scenes and slots of the launcher |

3. **MIDI learn:** select a controller, press L, then move a control on your hardware. It moves the controller from then on. A learned knob can catch up with the value before it moves it (Settings tab).
4. **Record moves:** press "Record" in the tools (or R) and play the song. The moves of the controllers are kept in the song and play back with it. Stop switches record off. "Overwrite", "Add" and "Touch" say what happens to moves that are there already.
5. "Edit layout" (E) goes between laying the controllers out and playing them. A project can have several views of controllers: the buttons at the left of the tools.

**Performance mode** (F12) gives the whole window to a view, with large controllers.

![Performance mode](images/performance.png)

On the stage:

| Key | What it does |
|---|---|
| Ctrl+Shift+L | **Lock:** the controllers play, and nothing else can be changed |
| Ctrl+Shift+P | **Panic:** stops every note that sounds, here and on the MIDI hardware |
| Alt+Left, Alt+Right | Nudge the tempo while held, to line up with other players by ear |
| Ctrl+T | Tap tempo |

MIDI inputs and outputs are chosen on the Settings tab. A MIDI keyboard plays the module that the note keys play. The program can send MIDI clock, and "MIDI out" modules send notes to hardware.

---

## 11. Render, stems and freeze

![The render window](images/render.png)

**Render** (Ctrl+R) writes the song to a sound file: wav, flac or ogg.

- The whole song, the loop, or a selection.
- "Stems": a file for each module that makes a sound, or for each group.
- Dither for 16 and 24 bit, normalise, a tail so that reverbs ring out, a fade, and trimming of silence.
- "Render into a sample slot" puts the result into a slot of a sample player.

Ctrl+Shift+R renders again with the settings of the last time.

**Freeze** (the F button in the panel of a module) plays a recording of the module in its place, to spare the processor. Press it again for the module itself.

From the command line:

```sh
target/release/noottracker song.noot --render song.flac
target/release/noottracker song.noot --render song.wav --stems    # into the folder "song stems"
```

A module or a sample that the project uses and the program does not find is named, and the render is made without it. If there is nothing to render, the program says why and ends with an error.

---

## 12. Plugins and modules of your own

- **Plugins.** CLAP, LV2, VST3 and LADSPA plugins are modules like any other. Those of the first three kinds have their own windows. On Linux such a window asks to float: a window manager that tiles its windows shows it at its own size and does not fill the screen with it. If yours does not, give it a rule for the class `noot-plugin` (on Wayland that is the app id): in Umbriel, a `[[window_rule]]` with `match.app_id = "^noot-plugin$"` and `default_floating = true`. They are looked for in the usual folders and in folders of your own (Settings tab) when the program starts. What a plugin keeps is saved in the project. A plugin that crashes is turned off, and can be started again from its panel. A plugin whose file changed after it was found, so that it has other ports or settings now, is not started: "Look again" on the Settings tab finds it as it is. On Windows only VST3 and VST2 plugins are hosted, and a plugin that crashes there ends the program: save your project before you try a new one. On Windows the window of a plugin opens inside the window of noot: drag it by its title bar. "Undock its window", beside "Close its window" in the panel of the module, makes it a window of its own, and "Dock its window" puts it back. While noot asks you something or shows a list, a window inside it is out of sight. It comes back when you are done.
- **Plugins for Windows, on Linux.** With Wine on the computer, VST3 and VST2 plugins for Windows are modules too, 64-bit and 32-bit. Install the plugin with Wine first, as Wine tells you to: noot runs no installer. Or put its `.vst3` or `.dll` file into a plugin folder of the Wine prefix, such as `drive_c/Program Files/Common Files/VST3` or `drive_c/Program Files/VstPlugins`. Then press "Look again" on the Settings tab. The plugin is in the list under "PLUGINS", and on the page "Plugins" of the list of modules. Under "PLUGINS" are two fields. "Wine prefix" shows the prefix that is looked through: `~/.wine`, or the one that `WINEPREFIX` names, until you type another. "Wine program, for plugins for Windows" is `wine` until you type another. To go back to the usual one, empty the field. A plugin for Windows runs in a program of its own that Wine runs, so its panel says "Runs under Wine, in its own process". The first one that you add after the computer started takes some seconds, because Wine starts. Its window is a window of Wine. Wine marks it as a dialog, so it floats with no rule where the window manager tiles. If you want a rule for it: its class is `noot-plugin-host-64.exe`, or `noot-plugin-host-32.exe` for a 32-bit plugin. With no Wine on the computer, such a file is listed as "not used", with the reason. A plugin that is there for Linux and for Windows is used as the one for Linux.
- **LADSPA plugins** are effects with sound in, sound out and numbers to set: no notes, no window, and nothing to save but their settings. They are looked for in `LADSPA_PATH`, in `~/.ladspa` and in `/usr/lib/ladspa`. Each number that a plugin takes is a setting of the module. Two ports that are a left and a right (by their names) are one port of the module. A plugin with one channel only is run twice, once for each side, so that a stereo sound stays stereo.
- **Modules of your own.** A module can be built as a file of its own and put into the modules folder. [WRITING_A_MODULE.md](WRITING_A_MODULE.md) tells how to write one, step by step. `crates/dropin-tremolo` is an example of an effect, and `crates/dropin-beep` of a source.

```sh
target/release/noottracker --list-plugins    # what was found, or why a plugin is not used
target/release/noottracker --list-modules
```

---

## 13. Projects, history and files

- A project is one **`.noot` file**. It holds the song, its samples and the whole undo history. Recordings are wav files in a folder beside the project. Long files and voice banks stay where they are: the project keeps their paths.
- A project from an older version of the program is upgraded when it is opened. A project from a newer version is refused, with a message that says which version it needs.
- While you work, a copy of what is not saved yet is kept beside the project. If the program did not end in the usual way, the copy is offered when the project is opened again: "Recover" takes it, and "Not now" leaves it where it is, to be offered the next time.
- **History** (Ctrl+Shift+H) shows every step since the project was made. Click a step to go back to it. A **snapshot** is a named place in the history. Old history can be dropped to make the file smaller.

  ![The project history](images/history.png)

- **Presets** (`.nootpreset`) and **saved groups** (`.nootgroup`) are in the settings folder: `~/.config/noot` unless `--config` names another.
- **MIDI files** can be put into the song and written from it (Ctrl+K, "Import a MIDI file" and "Export a MIDI file").

---

## 14. Settings

![The Settings tab](images/settings.png)

| Part | What is there |
|---|---|
| Sound card | The output and the input, the headphones for listening ahead, the sample rate, the block size, the processor cores that are used, and how late the input is ("Measure with a click"). Dropouts are counted here |
| MIDI in, MIDI out | Which ports are used. The tempo can be that of a MIDI clock that comes in, and a clock can be sent |
| Hardware setups | A setup keeps the MIDI controls that were learned in a project, for other projects |
| Modules folder | Modules of your own |
| Plugins | A folder that is searched as well as the usual ones, and what was found. A plugin can be blocked |
| Project | Whether samples are kept in the project file or in a folder beside it |
| Look | Light or dark, the weight of the text, the size of everything (90 % to 150 %), and how blocks are drawn in new projects |
| Recording notes | The count-in, whether the timing is kept in the delay column or snapped to the rows, what each time round does (adds, replaces, or is a take of its own), and how far back Capture goes |
| Live | Whether a learned control moves its value at once or catches up first, values sent back to the hardware, what performance mode does to the lock, and the tempo nudge |
| Help | The help area: one line, bigger, or hidden |
| Keys | Every command with its key. Click a key and press another to change it |

---

## 15. Keys worth knowing

The [reference](REFERENCE.md#commands-and-keys) has all of them.

| Key | What it does |
|---|---|
| Space | Play or stop. In the sample editor: play or stop the selected part of the sample (Shift+Space is for the song there) |
| F6 / F7 | Play the song / play patterns |
| Shift+Space | Play from the cursor |
| F2, F3, F4, F5, F9 | Modules, pattern, song, settings, controllers |
| F12 | Performance mode |
| F8 | Metronome |
| F10 | Record: notes into the pattern (pattern mode), into the song from the cursor (song mode) |
| Shift+F10 | Record from the start of the loop, or of the song |
| Ctrl+F10 | Record all that is heard to a file |
| Ctrl+Shift+F10 | Capture: a pattern of what was just played |
| Ctrl+Z / Ctrl+Shift+Z | Undo / redo |
| Ctrl+K | Command search |
| Ctrl+B | Browser |
| Up / Down, Enter, Space, the note keys | Sample loader: choose a file, load it, play it, play it at the pitch of the key |
| = or +, -, F | Sample editor: zoom in, zoom out, show all of the sample. The mouse wheel over the wave zooms too |
| F1 / F11 | The help area / the editor fills the window |
| Tab / Shift+Tab | Module editor: the list of modules, and then its next page / the page before. Pattern editor: next track / the track before |
| Alt+M / Alt+S / Alt+B | Mute, solo, bypass |
| Enter | Module editor: open the pattern of the selected module |
| Insert / Delete / `.` | Pattern editor: put a row in / take a row out / empty the cell |
| Alt+E | Pattern editor: the list of effects |
| Alt+V | New variation of the pattern |
| Alt+C / Alt+L | Chord helper / scale lock |
| Ctrl+G / Ctrl+Shift+G | Group / ungroup |
| Ctrl+D / Ctrl+U | Song editor: a linked copy of a block / make it unique |
| Shift+F6 | The launcher, or back to the timeline |
| `[` / `]` | The note keys play an octave lower / higher |

A key that is held down goes on if it moves something, takes something away, undoes or types: the arrows, Page Up, Page Down, Home, End, Tab, Backspace, Delete, Insert, `.`, `[`, `]`, Z and 1. The command of any other key runs once for each press.

---

## 16. Limits worth knowing

The [README](../README.md#what-is-still-to-do) lists what is not done. The ones you are most likely to meet:

- Until version 1.0.0, a module can change from one version of the program to the next. A song that was made with an older version can then sound different, or not play as it did. From 1.0.0 on, a module that changes in such a way is to keep its older version: see [Versions of a module](#versions-of-a-module).

- An effects loop that is bypassed passes input A on and sends nothing out. Where an effect in its loop is late itself, input A then comes that much too early against the other sounds.

- A setting with an automation track goes back to its track when you turn its knob while the song plays with record off. The song ends at the end of its last block: what an automation track does after that is not played.
- A recording does not keep mute and solo, the faders of the mixer, or the tempo. It keeps the knobs you turn only with "Knobs to automation tracks" on.
- When play starts in the middle of the song, a letter column gives its last value above that place only in the patterns that play there. A value that an earlier pattern set is not there: start further back to hear it.
- Record in pattern mode writes notes. It does not write a knob into the column of its letter.
- The cells of a letter column are the same in a pattern and in all its variations.
- In a recording into the song, a key that is down when the song goes round is let go on the last row of the loop.

- Linux is the platform that is tested most. The program for Windows is a first attempt: of the plugins it hosts VST3 and VST2 only.
- A module that is bypassed still runs, so that an echo or a reverb holds nothing old when the bypass ends. It still uses processor time: freeze a module to spare the processor.
- A LADSPA plugin with one channel is run twice, once for each side. A plugin that cannot run twice at once is wrong on one side: of those tried, the impulse convolver of the SWH set.
- Some plugins get ready in a thread of their own after they start (ZynAddSubFX does). Such a plugin can miss the first notes of a render that starts at once after the project is opened.
- There is no piano roll: "as heard" is shown in the tracker.
- Which module the note keys play is not saved with the project: after a load, select the module again.
- Recording notes in pattern mode goes into one pattern.
- A beat slicer keeps a sample with no slice markers at its own speed: "sync to tempo" is for slices. Use the clip player for a whole loop that follows the tempo.
- A stretched slice ("preserve pitch") sounds clean while the song is not much slower than the loop. At less than about half the tempo of the loop, what rings after a hit starts to flutter. A slice of less than about 60 ms is not stretched: it plays once, and then there is silence to the next slice.
- "Beats" of a beat slicer is one setting for all sixteen slots.
- A turn of "speed" of a beat slicer to a stretch is heard from the next note on. A slice that is sounding as a tape plays goes on like that.
- The SF2 player does not read the modulators of a SoundFont file, and has no chorus or reverb of its own.
- A sample recorder holds two minutes at the most.
- UtaNoot reads banks of Japanese syllables and of English sounds (arpasing). Other kinds of bank can load and sing the wrong pieces.
- JACK and Ableton Link are not there.
