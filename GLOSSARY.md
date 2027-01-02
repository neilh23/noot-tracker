# Glossary

Short meanings of the words that noot uses for its parts. The words are in groups, by the part of the program. To find a word, search this page.

- The [manual](docs/MANUAL.md) tells how each part is used.
- The [reference](docs/REFERENCE.md) lists every module, setting, effect and key.
- Some words have more than one meaning. They are listed [at the end](#words-with-more-than-one-meaning).

## The window

| Word | Meaning |
|---|---|
| Top bar | The row at the top of the window. It has the name of the project, the file buttons, Undo and Redo, and the tabs. |
| Tab | One of the pages of the window: Modules, Pattern, Song, Sample, Letters, Controllers, Settings. |
| Editor | The part in the middle of the window. Each tab has its editor: the module editor, the pattern editor, the song editor, the controller editor. |
| Transport | The row with play, stop and record. Its display shows the bar, the beat, the row, the time, the tempo, the time signature, the key and the chord. |
| Pattern mode, Song mode | What Play plays. In Pattern mode each module plays its own pattern round and round. In Song mode the song plays. |
| Panel | The part at the right of an editor. It shows what is selected and its settings. |
| Help area | The part at the bottom that lists the keys that work where you are. |
| Status line | The last line of the window. It says what the last step did, what Undo takes back, and how the sound card is doing. |
| Command search | A list of everything that can be done, found by name (Ctrl+K). |
| Note keys | The letter keys of the keyboard when they play notes: Z to M is one octave, Q to I is the next. |
| "KEYS PLAY" | The place in the transport that names the module that the note keys play. |
| Split | The keyboard divided between modules, so that each part of it plays another module. |
| Start screen | The first screen. It lists the templates and the projects that were opened last. |
| Template | A project to start from: Empty, Starter kit, Tracker classic, Loop station. |
| Full-screen editing | The editor fills the whole window (F11). |

## Modules

| Word | Meaning |
|---|---|
| Module | One building block of the sound. A module makes sound, changes sound, moves settings, or sends sound out. |
| Module editor | The editor where modules are added and linked (the Modules tab). |
| Floor | The area of the module editor that holds the modules. |
| Box | A module as it is drawn on the floor. Its foot shows its level and how much of the processor it takes. |
| Input module | A module that makes sound: a synth, a drum module, a sample-based module, a voice, the sound card input. The code calls it a source. |
| Drum machine | The input module that plays recorded drums. It has five kits inside it. The drum synth, the metal drums and the three drums of one voice work their sounds out. |
| Kit | The drums that one drum module plays together. In the drum machine it is also the name of the switch that chooses which recorded drums play. |
| Effect | A module that changes the sound that goes through it: a delay, a filter, a compressor. |
| Note effect | A module that takes notes and sends on notes of its own: the arpeggiator, the chord generator, the bouncing ball. |
| Utility | A module that leads sound and does not change its character: stereo width, mixer, splitter, routing matrix. |
| Modulator | A module that moves settings of other modules and makes no sound: an LFO, an ADSR envelope, a step sequencer. |
| Output | A module that sound leaves the project through: the sound card output, the sample recorder. |
| Visualizer | A module that draws the sound that goes through it, and passes the sound on as it came in. Its box has a picture in the place of knobs, and its corner is dragged to make it larger. |
| Main out | The sound card output of the project. Sound must reach it to be heard. |
| Port | A small circle on the edge of a box where a link starts or ends. Inputs are on the left, outputs on the right. |
| Note port | The small green port of a module, lower on the side of its box. A note link starts there. |
| Link | A line from an output of one module to an input of another. Sound runs through it. A link has a volume, a pan, a mute, a gate and a limiter or compressor. |
| Note link | A link that passes notes and no sound. Each note that plays the first module also plays the second. |
| Modulator link | A dashed link from a modulator to a knob. It says how far the knob is moved, and with what shape. The code calls it a control link. |
| Setting | One value of a module that can be changed: a cutoff, a volume, a type. The code calls it a parameter. |
| Knob | A setting with a range, drawn as a dial. It is turned by a drag up or down. |
| Switch | A setting with named positions: off and on, or the type of a reverb. |
| Button | A switch that is on only while it is held. Shift and a click keeps it down. |
| Pad | A square in the panel of a module, in which a dot is dragged. It moves two settings at once: one goes across and one goes up. Other programs call it an XY pad or a 2D panel. The Rave synth, the EDM Bass, the Feedbacker, VocalNoot and the effects loop have one. |
| Ring | The mark round a knob that moves while a modulator moves the knob. |
| Group of settings | Settings that belong together under one name in the panel: the knobs of one drum, of one oscillator, of a switch. |
| Full view | The panel with every setting of the module, and not only the main ones (F). |
| Preset | A set of values for the settings of one module, kept under a name. |
| Version of a module | A module as it was before a change that alters how a song sounds. A project keeps the version of each module, so an old song plays as before. |
| Mute, solo, bypass | The buttons M, S and B of a box. Mute makes the module silent. Solo leaves only it to be heard. Bypass passes sound through it unchanged. |
| Group | Two or more modules that are one box. A group has a level, pan, mute, solo and bypass of its own. |
| Connector | The round port on the right side of a group. It is the one way out of the group. |
| Saved group | A group that is kept as a file, to use in other projects. |
| Mixer view | The module editor with every module as a strip with a fader. |
| Plugin | A module that is made by someone else, in the CLAP, LV2, VST2, VST3 or LADSPA format. On Linux, a VST3 or VST2 plugin for Windows is a plugin too, if Wine is installed. |
| Wine prefix | The folder in which Wine keeps its files of Windows. Plugins for Windows are installed there, and looked for there. |
| Module of your own | A module that is built as a file of its own and put into the modules folder. The code calls it a drop-in module. |
| Freeze | A recording of a module plays in the place of the module, to spare the processor. |
| Notch filter | An effect that takes a narrow band out of a sound and leaves the rest. It can have more notches, at the overtones of the first. |
| Lo-fi | An effect that makes a sound worse in the ways that old machines do: a tape, a record, a telephone, an old sampler. |
| Wow and flutter | The changes in the speed of a tape, which move the pitch: wow is the slow one, flutter the fast one. |
| Dropout | A moment in which a tape loses the sound: the sound dips and goes dull. |
| Waveshaper | An effect that bends the wave of a sound along a curve, which adds overtones. |
| Stereo spread | An effect that makes a sound wider: it adds a difference between the left and the right that the sound did not have. |
| Oscilloscope | The visualizer that draws the wave of a sound over a short time. |
| Trigger | The setting of an oscilloscope that starts each picture where the wave goes through one level, so that a steady tone stands still. |
| Spectrum | The visualizer that draws how loud each frequency of a sound is, from low at the left to high at the right. |
| Spectrogram | The visualizer that draws the frequencies of a sound over time: the newest at the right, and a loud frequency bright. |
| Stereo scope | The visualizer that draws a dot for each moment of a sound, where it is between left and right. |
| Vocoder | An effect that makes one sound speak with the voice of another. It has two inputs: the voice and the carrier. |
| Carrier | The sound that an effect shapes with another sound. In the vocoder it is the sound that is made to speak. In the ring modulator it is the wave that the sound is multiplied by. |
| Voice (of the vocoder) | The sound that speaks: the first input of the vocoder. Other vocoders call it the modulator. |

## Patterns

| Word | Meaning |
|---|---|
| Pattern | A grid of notes for one module, or for a group that is played as one. Time runs down it. |
| Pattern editor | The editor where a pattern is written (the Pattern tab). |
| Row | One step of time in a pattern. |
| Rows to the beat | How many rows of a pattern last one beat. |
| Track | One series of notes in a pattern. A track holds one note at a time, so a chord goes across tracks. |
| Column | One kind of value in a track: NOTE, VOL, FX, pan, delay, tune, chance, condition. |
| Cell | The place where one column meets one row. |
| Note-off, note cut | A note-off lets a note go, so that it dies away. A note cut stops it at once. |
| Effect (in a pattern) | A letter and a two-digit number in an FX column. It changes how the note of its row plays: a slide, a retrigger, a sample offset. |
| Letter | One of 26 project-wide names, A to Z, that moves settings of modules from the rows of a pattern. |
| Letter column | A column of a pattern for one letter. Its cells hold values from 00 to FF. |
| Owner | A module or a group whose pattern has a column of a letter. The order of owners says whose cells count when two such patterns play. |
| Line | A shape that is drawn in a pattern. It says how a setting moves while the pattern plays. |
| Variation | A pattern that follows another pattern and keeps only what was changed in it. |
| Ghost note | A dim note in a variation. It is a note of the pattern that the variation follows. |
| Edit step | How many rows the cursor goes down after a note is typed. |
| Swing | The rows of a pattern are in pairs, and the second row of each pair starts late. The song has a swing, and a pattern can have its own. |
| As written, as heard | Two ways to show a pattern: the notes that were typed, or the notes as they sound under the chords of the song. |
| Chord helper | Shows the notes of the chord and of the key on the note keys. |
| Scale lock | Only notes of the key can be typed into a pattern. |
| Count-in | The bar that the program counts before a recording of notes starts. |
| Capture | Makes a pattern of what was just played, though nothing was recording. |

## The song

| Word | Meaning |
|---|---|
| Song | The whole piece: which pattern each module plays at each time, with the tempo, the key and the chords. |
| Song editor | The editor where the song is put together (the Song tab). It has two views: the timeline and the launcher. |
| Timeline | The view of the song editor with time from left to right. |
| Lane (of the timeline) | The row of one module, or one group, in the timeline. |
| Block | A piece of a lane that plays one pattern for as long as the block is. If the block is longer than the pattern, the pattern plays round and round. |
| Linked copy | A second block that plays the same pattern. A change to the pattern is heard in both. |
| Song cursor | The place in the song that play starts from, and that new things go to. |
| Loop | A part of the song that plays round and round. It is set by a drag on the bar numbers. |
| Snap | The grid that things in the timeline are put on: a bar, a beat, or none. |
| Marker | A name at a place in the song: "Verse", "Chorus". The markers are in the row SECTIONS. |
| Change | A place in the song where the tempo, the time signature or the key becomes another. |
| Automation track | A line across the whole song for one setting. While the song plays, the setting follows the line. |
| Corner | A point of an automation track, or of a line in a pattern. The line is straight from corner to corner. |
| Polymeter | A pattern with a time signature of its own, played against the time signature of the song. |
| Fit | A pattern that is stretched or squeezed to last another number of beats: "fit 3:4". |
| Launcher | The view of the song editor in which patterns are started and stopped by hand, on the bar. |
| Scene (in the launcher) | A row of slots. Its button starts the whole row. |
| Slot (in the launcher) | The place of one lane in a scene. It holds a pattern to start. |

## Chords and keys

| Word | Meaning |
|---|---|
| Key | The home note and the scale of the song: "A minor", "D Dorian". |
| Key change | A place in the song from which another key is in force. |
| Chord track | The row of the timeline that holds the key and the chords of the song. |
| Chord | A named set of notes for a time in the song: "Am", "Fmaj7", "G/B". |
| Numeral | The place of a chord in the key, as a Roman number: i, IV, V7. |
| Follow chords | How a pattern follows the chords of the song: Off, Lock, Shift or Smart. |
| Chord progression | A series of chords, each with a length, that is at no place in the song yet. |
| Chord progression editor | The part under the song where a progression is written, heard, saved and put on the chord track. Its button is "Chord editor". |
| Card | One chord of the progression in the editor, with its name, its numeral, its length and its notes. |
| Common progression | A progression that comes with the program: "Four chords", "12-bar blues". |
| Circle of fifths | The wheel of the twelve major chords and their minor chords. A click on it gives a chord. |

## Samples and voices

| Word | Meaning |
|---|---|
| Sample | A recorded sound that a module plays. |
| Sample slot | A place in a module that holds one sample. A sample player has 16. |
| Browser | The list of samples, SoundFont files, presets, saved groups, modules and projects (Ctrl+B). |
| Sample loader | The list that opens where a sample is loaded. It has the places at the left, one folder in the middle, and the chosen file at the right. A click chooses and plays a file. A double click loads it. |
| Bookmark | A folder that the sample loader keeps in its list of places. The program keeps the bookmarks in its settings. |
| Loaded lately | The last 12 files that were loaded as samples. The sample loader lists them, the newest first. |
| Tracker file | A song of another tracker with its samples inside: a .mod, .s3m, .xm, .it or .mptm file. In the sample loader it is a folder of its samples. Its song is not read. |
| Favourite | A thing in the browser, or a module in the list of modules, that is marked with the star. |
| Tag (in the browser) | A word that is given to things in the browser, to find them by. |
| Sample editor | The tab "Sample", where a sample is cut, faded, reversed, looped and sliced. It lists every sample of the project. |
| Bench | The place in the sample editor for samples that are in no slot of a module: a song, or a loop that is to be cut up. |
| Keep in the project | The switch of a bench sample that saves it with the project. A bench sample that is not kept is in a temporary file, and is gone when the program closes. |
| Slice | One part of a sample between two markers. In the beat slicer each note plays one slice. A sample with no markers is one slice. |
| Grid (of a sample) | The beat lines and bar lines of a sample that has a tempo. It is steady, with one tempo, or it follows the beats, with a line at each beat that was found. |
| Hit | A place in a sample where a sound starts suddenly: a drum, a pluck. "Detect" and the snap to hits find them. A hit has a tick at the top edge of the wave. |
| Detect | Finds the hits, the tempo and the beats of the sample in the sample editor. |
| Snap | What an end of the selection and a dragged slice marker go to in the sample editor: a zero crossing, a hit, a beat, a bar or a slice marker. |
| Send (to slots) | To put a copy of the selection of a sample, or of its slices, into slots of a module. The sample that is cut stays as it is. |
| Stem (of a sample) | One part of the mix that a sample on the bench is: the drums, the bass, the voice, or the rest. It is a sound as long as the sample. |
| Lane (of a sample) | The row of a sample, or of one of its stems, in the sample editor. The lane "Mix" is the sample itself. A lane has the switches S and M for listening, and a tick. |
| Tick (of a lane) | The mark that the edits which keep the length work on a lane, and that "Send" takes its pieces from it. |
| Hits and tones | Two stems that the program makes by itself: what starts suddenly, and what sounds on. |
| Model (for stems) | The Spleeter model of Deezer: four files with which the program takes a mix apart into vocals, drums, bass and other. It is not in the program. The user fetches it, or tells the program to fetch it. |
| Demucs | A program of other makers that takes a mix apart into stems. When it is installed on the computer, NootTracker can run it and read its files back. |
| Stem Fission | Another such program, of 2026, with a small and a large model. NootTracker runs it in the same way when it is installed. |
| Centre and sides | Two stems that the program makes of a stereo sample by itself: what the two sides have in common, and what is left of each side. |
| Sync to tempo | The switch of the beat slicer that keeps its slices to the tempo of the song. |
| Preserve pitch | The switch of the beat slicer that fits a slice by a stretch that keeps its pitch, and not by a change of speed. |
| Speed (of the beat slicer) | The switch that plays every slice at half or at double its speed: as a tape does, with the pitch an octave lower or higher, or by a stretch that keeps the pitch. |
| Quantize (slices) | The switch of the beat slicer that makes each slice last a whole number of places of a grid, so that each marker is on the grid. |
| Loop (of a sample) | The part of a sample that plays round and round. |
| Back and forth (of a loop) | A loop of a sample that turns round at its end and plays backwards to its start, and turns round again. Trackers call it a ping-pong loop. |
| SoundFont | A file of sampled instruments (`.sf2`). The SF2 player plays it. |
| Long file | A long wav file that is played from the disk and is not copied into the project. |
| Clip | A loop in a slot of the clip player. It plays in time with the song. |
| VocalNoot | The module that sings words with a voice that is worked out. |
| UtaNoot | The module that sings words with the recorded voice of a UTAU voice bank. |
| AutoNoot | The module that tunes a recording of one voice. Each note is moved to the nearest note of the key. |
| Voice bank | A folder or zip file of recorded pieces of a voice, in the UTAU format. |
| Slot (of words) | One line of words in VocalNoot or UtaNoot. There are 16. |
| Syllable | One sung part of a word. With "a note for each syllable", each new note sings the next syllable. |

## Recording and loops

| Word | Meaning |
|---|---|
| Sound card in | The module that brings the input of the sound card into the project. |
| Take | One of several recordings of the same part. With a loop set, each time round is a take. Each loop of the looper is kept as a take too. |
| Sample recorder | An output module that records what comes into it and writes the recording into a sample slot of another module. |
| Looper | The module that records loops on the beat into its slots and plays them round and round. |
| Slot (of the looper) | The place of one loop in the looper. There are eight. |
| Layer | Sound that is recorded on top of a loop that plays. |
| Loop station | The template with a looper, three chains of effects and a view to play them from. |
| Routing matrix | The module that sends each of eight sounds to any of four places, each at its own level. |
| Grid, square | The grid of the routing matrix has a row for each sound and a column for each place. A square holds the level of one sound at one place. |
| Slot (of the routing matrix) | One of eight numbered places that keep a whole grid. The knob "slot" selects the slot that plays. |
| Effects loop | The module that sends sound out to other effects and takes it back. Its pad blends the sound as it came in with the sound that came back. |
| Send, return | An output of an effects loop that sound leaves by, and the input that it comes back by. An effects loop has two pairs: the main send and the main return, and the dry send and the dry return. |
| Main way, dry way | The two ways round of an effects loop. The effects on the main way ("MAIN FX") are what the pad fades in. The effects on the dry way ("DRY FX") change the dry sound itself. |

## Controllers and the stage

| Word | Meaning |
|---|---|
| Controller editor | The editor where controllers are laid out and played (the Controllers tab). |
| Tag (for the controller editor) | A mark on a setting. A tagged setting is listed in the controller editor, to make a controller for it. |
| Controller | A knob, slider, button or other control on a view. It moves one or more settings. |
| View | One page of controllers. A project can have several. The code calls it a desk. |
| Cross-fader | A controller with a setting at each end. |
| Viewport | A controller with a dot in a square. The dot blends the values of the four corners. |
| Scene (of controllers) | A button that takes the controllers of a view back to where they stood when it was made. |
| MIDI learn | The next control that is moved on the hardware is tied to a setting or a controller. |
| Hardware setup | The learned MIDI controls of a project, kept for other projects. |
| Performance mode | A view fills the whole window, with large controllers (F12). |
| Lock | The controllers play, and nothing else can be changed. |
| Panic | Stops every note that sounds, here and on the MIDI hardware. |

## Projects and files

| Word | Meaning |
|---|---|
| Project | Everything of one piece of music: the modules, the patterns, the song, the samples and the history. |
| `.noot` file | The file of a project. |
| Save format | The number of the layout of the project file. A newer program opens every older format. An older program refuses a newer one. |
| History | Every step since the project was made. A click on a step goes back to it. |
| Step | One change to the project that Undo takes back. |
| Snapshot | A named place in the history. |
| Settings folder | The folder that holds the settings, the presets, the saved groups and the modules of your own. |
| Render | Writes the song to a sound file: wav, flac or ogg. |
| Stems (of a render) | A render with one file for each module that makes sound, or for each group. |
| Tail | Time that a render adds at the end, so that reverbs ring out. |

## Time and sound

| Word | Meaning |
|---|---|
| Tempo | The speed of the song, in beats per minute. |
| Beat, bar | The beat is the pulse of the music. A bar is a group of beats, as the time signature says. |
| Time signature | How many beats a bar has, and which note is one beat: 4/4, 7/8. |
| Metronome | The click on each beat. Its button is "Click". |
| Tap | Sets the tempo from the taps on a button. |
| Nudge | Makes the tempo a little faster or slower while a key is held. |
| Sample rate | How many frames of sound there are in a second. |
| Frame | One moment of sound: one value for each channel. |
| Block size | How many frames the sound card takes at a time. A larger block is later and safer. |
| Dropout | A moment in which the sound was not ready in time, and a click may be heard. |

## Words of the code

These words are in the source code and in the documents of the folder `design`.

| Word | Meaning |
|---|---|
| Crate | One package of the source code. The README lists them under "Layout". |
| Document | The project in memory. It does not change: an edit makes a new document, and the old one stays for Undo. |
| Edit | A set of changes to a document that is one step of undo. |
| Action | One thing that the program is told to do. The screen and the keys send actions, and the tests do too. |
| App | The state of the program with no screen (`noot-app`). It takes actions and holds the document. |
| Engine | The part that plays the sound in real time (`noot-engine`). |
| Plan | What the engine plays. It is compiled from the document after each change. |
| Node | One module in the plan. |
| Chunk | A short run of frames that the engine works out in one go. |
| Tick | The unit of time of the song. A beat has 184,504,320 ticks. So a beat divides exactly into any number of rows from 1 to 16, and a row into the 256 steps of the delay column. |
| Module interface | What every module is written against (`noot-module-api`). Its version is a pair of numbers, for example 0.36. |
| Kind | The name that the code knows a module by: `noot.matrix`, `noot.piano.v2`. |
| Descriptor | What a module says of itself: its name, its ports, its settings and its sample slots. |
| Part | A piece of the panel of a module that draws several settings as one thing: the shape of an envelope, a grid, a group. |
| Picture (of a module) | The part of a visualizer that draws its sound (`part::PICTURE`). The engine keeps the newest sound that left such a module, and the program draws the picture from it. |
| Upgrade | The step that changes a project file from one save format to the next. |
| Corpus | One project file of every save format, kept for the tests. |

## Words with more than one meaning

| Word | Meanings |
|---|---|
| Block | A piece of a lane in the song. Also the block size of the sound card. |
| Effect | A module that changes sound. Also a letter and a number in the FX column of a pattern. |
| Freeze | A recording that plays in the place of a module. Also the switch of the vocoder that holds its bands as they are. |
| Group | Modules that are one box. Also settings under one name in a panel. |
| Key | The home note and scale of the song. Also a key of the keyboard. |
| Letter | One of the 26 letters that move settings. Also the letter of an effect in the FX column, which is another thing. |
| Line | A shape that is drawn in a pattern. Also a line of words in a voice module. |
| Link | Sound from module to module. Also a note link, and the link of a modulator to a knob. |
| Loop | A part of the song that repeats. Also a recording in the looper, a clip in the clip player, and the part of a sample that repeats. |
| Marker | A name at a place in the song. Also the start of a slice in the sample editor. |
| Scene | A row of slots in the launcher. Also a button of the controller editor. |
| Slot | A place for a sample in a module. Also a line of words in a voice module, a loop of the looper, a saved grid of the routing matrix, and a pattern in a scene of the launcher. |
| Tag | A word on a thing in the browser. Also the mark on a setting for the controller editor. |
| Track | A series of notes in a pattern. Also an automation track, and the chord track of the song. |
| View | A page of controllers. Also a way to show an editor: the mixer view, the full view, the launcher. |
| Voice | A module that sings words (VocalNoot, UtaNoot). Also one note of a module that can sound several at once, and the first input of the vocoder. |
