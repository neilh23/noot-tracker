# noot - the manual

noot is a modular music studio with a tracker at its heart. You link modules together on a floor, play them from tracker patterns, and arrange the patterns on a song timeline with a chord track.

This manual tells how to use it. Two pages go with it:

- [REFERENCE.md](REFERENCE.md): every module with all its settings, every effect, and every command with its key. The program writes that page itself.
- [The README](../README.md): how to build and start the program, and what is not done yet.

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

- **The top bar.** The name of the project (a dot after it means there are changes that are not saved), then New, Open, Save, Save as, Render, Undo, Redo, History and Browser. In the middle are the tabs of the four editors and the settings. At the right is the choice of a light or a dark look.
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

The tabs have keys too: F2 modules, F3 pattern, F4 song, F5 settings, F9 controllers.

A knob is turned by a drag up or down. Hold Shift to turn it finely. A double click puts it back to the value it starts with. A right click on a knob opens its menu: "Add an LFO here", "MIDI learn" and "Tag for the controller editor". Values are shown in real units: Hz, ms, dB, semitones.

---

## 3. The module editor

The floor holds the modules as boxes. Sound runs through the links from left to right, and must reach "Main out" to be heard.

### Adding and linking

- **Tab**, or "+ Add module", opens the list of modules. Click a module to add it. Esc shuts the list.
  - The list has five pages: Favourites, Inputs, Effects, Modulators and Plugins. It opens at the favourites each time.
  - **Tab** shows the next page, and after the last page comes the first. **Shift+Tab** shows the page before. The buttons at the top of the list show a page with one click.
  - The Effects page also has the utility modules and the outputs.
  - **The star** beside a module makes it a favourite. One more click on the star takes it away again. The first page lists the favourites under the name of the page that each is on. They are the same favourites as in the browser.
  - To find a module by its name, use the command search (Ctrl+K).

  ![The list of modules](images/add-module.png)

- **To link two modules,** drag from the port on the right edge of a module onto another module. A module with more than one input or output shows a port for each. An input that does another job than the first has its name beside it: "KEY" on a gate, a compressor and a delay, "CARRIER" on a ring modulator.
- **Click a module** to select it. Its panel at the right has its name, its colour, its presets and its main settings. **F**, or a double click on the box, shows every setting it has ("full view").
- Settings that belong together are under one name in the panel: the knobs of one drum, of one band of an equaliser, of one oscillator. The knobs of an envelope are under its shape. A knob under such a name does not say the name again: under "KICK", the pitch of the kick is "PITCH". The volume of a module is its last knob.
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
| Synths | Simple synth, drum synth, metal drums, plucked string, tuned percussion, piano, bowed strings, woodwind, brass, drone, rave synth, EDM Bass, acid synth, FM synth, wavetable synth, organ, chip synth, noise source, sine |
| Sample-Based | Sample player, beat slicer, clip player, SF2 player, long file player, granular synth |
| Other Input | Sound card in, looper, MIDI out |
| Voice Manipulation | VocalNoot, AutoNoot, UtaNoot (section 8) |
| Dynamics | Compressor, multi-band compressor, limiter, gate |
| EQ and filter | Filter, equaliser |
| Delay and reverb | Delay, reverb |
| Drive | Distortion, fuzz, overdrive, feedbacker, bit crusher |
| Modulation effects | Chorus, flanger, phaser, ring modulator, pitch shifter |
| Live effects | Beat repeat, tape stop, glitch, effects loop |
| Note effects | Arpeggiator, chord generator, bouncing ball |
| Utility | Stereo width, mixer, splitter, routing matrix |
| Modulators | LFO, ADSR envelope, step sequencer, drawn curve, follower, level gate, note to value, MIDI CC, maths |
| Outputs | Sound card out, sample recorder |

Some things that are not plain from the knobs:

- **Beat repeat.** Its panel has a button, "Repeat", and not a switch. The repeats run for as long as the button is held, and stop when it is let go. Hold Shift and click the button to keep it down: it stays down when you let the mouse go, and the next click lets it go. Every button that is held does this: "Cut/fx" on the effects loop, "Swell" on the Feedbacker, and a "hold" button of the controller editor. A right click on the button opens the menu of a knob: with "MIDI learn", a pad of the hardware holds it. A button of the controller editor and a column of a pattern can hold it too.
- **Drum synth.** In any octave, C is the kick, C sharp the rimshot, D the snare and D sharp the clap. F, G and A are the three toms. F sharp and A sharp are the closed and the open hat, and G sharp is the cowbell. Five kits come with it: Plain kit, Boom, Punch, Tight and Deep.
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
- **Timpani.** They are the last type of the tuned percussion. Add "Tuned percussion" and set "type" to "timpani", or choose one of its four presets, such as "Timpani, felt mallets". Each note is a kettledrum that is tuned to it. A kettledrum sounds an octave under its key: the keys D-3 to A-4 play the notes that the drums of an orchestra have. "strike at" is where the mallet meets the skin: about three quarters of the way out is usual, and the middle gives a dull thump. "tube" is the sub-bass, a tone an octave under the note: turn it up for a drum with more weight, and to 0 for none. For a roll, put the same note on every row, or on every second row: each stroke adds to the ring of the drum. With "key up" set to "damps", the end of a note stops the skin as a hand does. A project from before, with a Timpani module, opens with tuned percussion of this type.
- **Sample player.** 16 slots. Each note of a pattern says which slot it plays.
- **Beat slicer.** Load a drum loop, cut it into slices in the sample editor (section 7), and each note from C-4 up plays one slice. A slice stops at the next marker. With "play on" on, it does not: it plays on through the loop until another note starts, or to the end of the sample, so there is no silence between the notes.
- **Clip player.** Plays loops in time with the song: a slot shows how many beats its loop lasts. "Make pattern" writes a pattern that plays it. "fit" set to "tape" lets the pitch move with the tempo.
- **Granular synth.** Holds one moment of a sound for as long as the key is down. Drag in the wave to choose the moment. "travel" moves it through the sound.
- **Long file player.** Plays a long wav file from the disk in its place in the song: a whole take or a backing track. The file is not copied into the project.
- **SF2 player.** Drag a SoundFont file (`.sf2`) from the browser onto the floor. The panel lists every instrument of the file.
- **Bouncing ball.** A note effect, used as the arpeggiator is: link its note port to the module it is to play, and give it notes from its own pattern or from the keys. Each note is played again and again as a ball bounces. "first gap" is the time from the first hit to the second, held in beats. "bounce" is how much of each gap the next one is: at 0.75 a fall lasts four times the first gap, so one beat gives one bar. "shortest gap" is the limit, where the ball rests. With "loop" on, the ball goes back from the limit to the first gap and comes down again, until the key is let go or an OFF comes in the pattern. "fade" makes the hits quieter as the gaps get shorter.
- **Drone.** See below.
- **Rave synth.** The synth sounds of rave records: stabs, hoovers and the basses beside them. One key plays a whole chord ("chord"), as a sampled chord does, so every chord has the same shape. Each note of the chord is a saw, a pulse and a sub. "saw shape" at "chopped" is the saw of the hoover, and "width move" gives it its movement. "bend from" starts each note under its pitch (or over it), and "fall" lets the pitch drop after the key is let go. Drag the dot in the pad: up and down is the filter, and across bends the pitch of the notes that sound, with the middle in tune. With "sampled" on, the chord is a recording that was made at middle C: a lower key plays it slower, so its envelopes are longer and its filter is lower, and "sample rate" and "bits" give it the rough edge of an early sampler. "keys" at "one" plays one note at a time, for leads and basses. Start from a preset: Hoover, Dominator, Mentasm, Minor stab, Sampled 7th, Lo-fi major, Reese, Fifths.
- **EDM Bass.** A bass synth for dance music: the wobbles of dubstep, bass drops, and the bounce basses of hard dance records. It plays one note at a time, two octaves under its key, so the keys in the middle are bass notes. Its sound is two saws, two squares ("detune" moves them apart) and an FM tone: a sine that a second sine bends, by "fm", at "fm ratio" times the note. They go through a filter and a drive. The sub is a clean sine that goes round both. "wobble" opens the filter from its cutoff, and "wobble rate" is how many beats one turn takes: 1/2 beat is a turn for each eighth note. The wobble starts again with each note. Drag the dot in the pad: across is the rate, and up and down is how far the wobble goes. To change the rate from note to note, give the rate a column in the pattern or an automation track. "filter" at "vowel" is a mouth: a low cutoff is oo and a high one is ee, so the wobble talks. "wobble fm" lets the wobble bend the FM tone too, which is a growl. "bend from" starts a note over its pitch: a short "bend time" is the punch of a kick, and a long one is a bass drop. "fm env" bends the FM tone more at the start of a note: this is the knock of a donk. "punch" makes the first moment of a note louder than the rest of it. "drive place" puts the drive after the filter or before it. Start from a preset: Wobble, FM wobble, Growl, Talking, Warp, Sub drop, 808, Donk, Hardbass, Organ bass, Reverse bass, Hard kick. Play the donk, the hardbass and the reverse bass on the offbeat, between the kicks.
- **Looper.** Section 9.
- **Sample recorder.** Section 9.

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
- "travel" is how long the sound takes to get there when you change tension, light, unrest, grit or the far place while a note sounds. So a value in a parameter column of a pattern, or one turn of a knob, is a slow move and not a jump. With no note sounding a change is there at once.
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

![An effects loop: drums and bass go in, its send goes through an echo and comes back](images/effects-loop.png)

It has three inputs and two outputs. Each is a small ring on the edge of its box:

- **A** and **B** (left edge): the two sounds it fades between. One of them is enough.
- **The ring on the right edge** is its output: the mix. Link it to "Main out" or to the next module.
- **FX** (under the box) has two rings. The ring at the arrow that points down, away from the box, is the **send**: the effects out. The ring at the arrow that points up, to the box, is the **return**: the effects in.

To set it up:

1. Add an "Effects loop" (it is under "Live effects"). Drag a link from a source onto it.
2. Add an effect, for example a "Delay". Set its "mix" all the way up, so that it puts out only its echoes. The space under the effects loop is a good place for it.
3. Drag from the send ring of the effects loop onto the delay.
4. Drag from the output of the delay onto the effects loop. You can let go anywhere on its box: the link goes to the return, because that is the only input that can take it.
5. Link the output of the effects loop to "Main out".

More effects than one can be in the loop, one after another. The program refuses a link that brings the main output of an effects loop back to it: only what leaves by the send can come back. So if a link back to the effects loop is refused, look where the effect gets its sound from. It must be the send ring under the box, and not the ring on the right edge.

Its panel has a pad and a button:

- **Across the pad** the sound fades from input A (left) to input B (right). With one input linked, this is its volume: input A is at full volume at the left, and input B at the right.
- **Up the pad** the output fades from the dry sound (bottom) to what comes back (top).
- Each of the two also has a **knob** under the pad. A right click on the knob has "MIDI learn" and "Automation track in the song".
- **Cut/fx** is a button that is held. While it is held, nothing new is sent to the effects, and the output is only what comes back: the echoes ring out alone. Let it go, and the sound is again as the pad says. The button does not move the dot. Move the dot while the button is held, and you hear that when you let go.

A new effects loop has its dot at the bottom left: input A, dry. What is sent out does not change with the fade from dry to wet: only the output does.

What comes back is 64 frames late (1.3 ms at 48 kHz). The effects loop holds its dry sound back by the same time, so the two are in step, and the program lines every other sound up with its output. You do not hear this, and you do not have to set anything.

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
| level | How loud the output is. |
| wakes at | How loud the input must be for feedback to start. Under this level the input feeds nothing, and what rings starts to die away. |

Things to know:

- **For ever.** With "damping" at 0 % and "feedback" over 50 %, the feedback tone goes on after the input has stopped. It stops when a new sound comes in, when you turn "damping" up, or when you bring "feedback" under 50 %. The preset "For ever" is set like this.
- **The input goes through the tube stage too**, together with the feedback tone. With "drive" and "warmth" at 0 %, a quiet input comes through as it was.
- **Where to put it.** It works best straight after the source, and before a delay or a reverb. An echo of an old note is a tone too, and the feedback follows it.
- **Chords.** With "tones" at 1, one note of a chord rings: the one that was caught first.
- **Noise.** A long hiss can start a tone near "voice". A short noise does not.
- **It is 24 frames late** (half a millisecond at 48 kHz), because its tube stage works at four times the sample rate. The program lines every other sound up with it. You do not have to set anything.
- **Its cost** is about 5 % of one core of the processor while a sound goes through it, and a third of that in silence.
- It comes with nine presets: "Warm stack", "Singing", "Octave bloom", "Scream", "Squeal", "Hollow body", "Edge of feedback", "Chord glow" and "For ever".

---

## 5. The pattern editor

![The pattern editor](images/pattern.png)

A pattern belongs to a module (or to a group that is played as one). The list at the left has every module with its patterns: the **+** beside a module makes a new one. The triangle marks the pattern that the module plays in pattern mode.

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
| Ctrl+I | Fills the volumes or the effect values between the first and the last selected row |
| Ctrl+E, Ctrl+Shift+E | Stretch and squash: the selection is made twice as long, or half as long |
| Ctrl+H | Humanise: changes the volume and the timing of the selected notes a little, by chance |
| Space, Shift+Space | Play or stop, play from the cursor |

**With the mouse:** a drag that starts on a note selects, and scrolls at the edges. A drag up or down that starts on the number of a volume or of an effect turns that number up or down.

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

### Parameter columns and lines

- **Parameter columns.** The + beside "PARAMETER COLUMNS" in the panel adds a column that sets a knob of a module from the rows: the cutoff of a filter, the switch of a sample recorder. The value is typed as two digits, 00 to FF, across the range of the knob.

  ![A pattern with parameter columns](images/pattern-columns.png)

- **Lines.** A line draws how a setting moves while the pattern plays, as corners that are dragged. The + beside "LINES" adds one.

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

A recording makes automation tracks of the knobs you turn: see the next two parts.

### Recording into the song

The red record button (F10) in the timeline starts the song and records what you do into it. The song stays as it is, and the recording is put into it.

1. Put the cursor where the recording starts. To record one part of the song round and round, set the loop first: drag on the bar numbers.
2. Press record. The song starts at the cursor. If a loop is set and the cursor is not in it, the song starts at the start of the loop. If the song plays already, it plays on, and the recording starts at that moment.
3. To start at the start of the loop, hold Shift and click record (Shift+F10). With no loop, the song starts at its own start. This starts the song again if it plays already.
4. Play: turn knobs in any view, play notes, move controllers.
5. Press stop, or record again. After record again the song plays on. Record is off after both. Undo takes the whole recording back in one step.

What the recording keeps:

- **The knobs you turn** become automation tracks at once. A knob that you let go of stays where you put it: until the next move that was recorded, or to the end of the loop, or to the place where you stop. A setting that had a track already keeps its line before your first move and after that place.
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

1. Press record. If the song holds blocks or automation tracks, the program asks first: "Clear the song and record a new one?". The question says how many blocks and tracks go. The patterns, the scenes, the modules, the chords, the changes of tempo and the markers stay. Undo brings the old song back.
2. Start a slot. The song is written from bar 1.
3. Play: start and stop slots, turn knobs, play notes.
4. Press stop, or record again. The recording is in the timeline, and record is off. Undo takes the whole recording back in one step.

What the recording keeps:

- **The slots you start** become blocks.
- **The knobs you turn** become automation tracks. This goes for a knob in any view (go to the module editor and turn it there), and for a control of the MIDI hardware that has learned a setting. The value from before you touched the knob is at the start of the song, so the song starts as it sounded.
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

### The sample editor

![The sample editor, with slices](images/sample-editor.png)

"Edit" beside a slot in the panel of a module opens the sample editor.

- Drag in the wave to select. Trim, cut, copy and paste work on the selection.
- "Fade in" and "Fade out" (with a length in ms), "Reverse", "Normalise" and "Gain".
- "Rate" and "Bits" change the sample rate and the number of bits of the sample.
- "Set loop" makes the selection the loop. "Crossfade loop" smooths the join.
- "Reset" puts the sound back as it was loaded.

**Slices**, for the beat slicer:

- "Find slices" puts a marker at each hit. The sensitivity slider finds more or fewer.
- "Slice evenly" cuts the sample into equal parts. **K** adds a marker where the selection starts.
- A click on a slice selects it, Shift a run of them, Ctrl one more. Fades, reverse, normalise and gain then work on each selected slice by itself.
- Each note from C-4 up plays one slice. The flag of a slice shows its note.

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

The switch is a setting like any other. By hand it is the "Record" button on the box, or "off | on" in the panel. In a pattern, give the pattern a parameter column for "record": `FF` in a row switches it on and `00` switches it off, exact to the row. A controller or a modulator can flick it too. It works with the stage lock on.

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

- **Plugins.** CLAP, LV2, VST3 and LADSPA plugins are modules like any other. Those of the first three kinds have their own windows. On Linux such a window asks to float: a window manager that tiles its windows shows it at its own size and does not fill the screen with it. If yours does not, give it a rule for the class `noot-plugin` (on Wayland that is the app id): in Umbriel, a `[[window_rule]]` with `match.app_id = "^noot-plugin$"` and `default_floating = true`. They are looked for in the usual folders and in folders of your own (Settings tab) when the program starts. What a plugin keeps is saved in the project. A plugin that crashes is turned off, and can be started again from its panel. A plugin whose file changed after it was found, so that it has other ports or settings now, is not started: "Look again" on the Settings tab finds it as it is. On Windows only VST3 plugins are hosted, and a plugin that crashes there ends the program: save your project before you try a new one. On Windows the window of a plugin opens inside the window of noot: drag it by its title bar. "Undock its window", beside "Close its window" in the panel of the module, makes it a window of its own, and "Dock its window" puts it back. While noot asks you something or shows a list, a window inside it is out of sight. It comes back when you are done.
- **LADSPA plugins** are effects with sound in, sound out and numbers to set: no notes, no window, and nothing to save but their settings. They are looked for in `LADSPA_PATH`, in `~/.ladspa` and in `/usr/lib/ladspa`. Each number that a plugin takes is a setting of the module. Two ports that are a left and a right (by their names) are one port of the module. A plugin with one channel only is run twice, once for each side, so that a stereo sound stays stereo.
- **Modules of your own.** A module can be built as a file of its own and put into the modules folder. [design/MODULES.md](../design/MODULES.md) tells how to write one, and `crates/dropin-tremolo` is an example.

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
| Space | Play or stop |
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
- A recording does not keep mute and solo, the faders of the mixer, or the tempo.
- In a recording into the song, a key that is down when the song goes round is let go on the last row of the loop.

- Linux is the platform that is tested. The program for Windows is a first attempt: it was tried under Wine only, and of the plugins it hosts VST3 only.
- A module that is bypassed still runs, so that an echo or a reverb holds nothing old when the bypass ends. It still uses processor time: freeze a module to spare the processor.
- A LADSPA plugin with one channel is run twice, once for each side. A plugin that cannot run twice at once is wrong on one side: of those tried, the impulse convolver of the SWH set.
- Some plugins get ready in a thread of their own after they start (ZynAddSubFX does). Such a plugin can miss the first notes of a render that starts at once after the project is opened.
- There is no piano roll: "as heard" is shown in the tracker.
- Which module the note keys play is not saved with the project: after a load, select the module again.
- Recording notes in pattern mode goes into one pattern.
- A beat slicer does not stretch its slices to the tempo. Use the clip player for loops that follow the tempo.
- The SF2 player does not read the modulators of a SoundFont file, and has no chorus or reverb of its own.
- A sample recorder holds two minutes at the most.
- UtaNoot reads banks of Japanese syllables and of English sounds (arpasing). Other kinds of bank can load and sing the wrong pieces.
- JACK and Ableton Link are not there.
