# How a sample is loaded

Date: 2027-01-02. Asked for: "Can you review the UX on loading samples - you should be able to hear samples before loading, preferably using the standard play keys to play at different pitches. You should also be able to bookmark directories, and quickly load recently-used samples. It should also be able to load samples from within module files (.mod, .s3m, .it, .xm, .mptm) - consider some of the advances features (for example, setting loop points in a sample), and implement in noot if possible. In implementing the code to load these files, be aware we are likely to want to try and load actual songs into noot at some point, but not yet."

A word first. In noot a "module" is a box that makes or changes sound, and a "module file" is a module that is a file of its own. So the song files of other trackers need another name here. This design calls them **tracker files**.

## 1. The short answer

- The plain file list that opens for a sample becomes the **sample loader**: a list of places at the left, the files in the middle, and the chosen sample at the right with its wave.
- A click chooses a file and plays it. The note keys play the chosen sample at other pitches. A double click, or Enter, loads it.
- The loader has **bookmarks** for folders and a list of the **samples that were loaded last**.
- A **tracker file** (.mod, .s3m, .xm, .it, .mptm) opens as a folder, as a zip file does. Its samples are the files in it. A sample comes with its pitch and its loop.
- One thing is new in noot for this: a loop can go **back and forth**. Tracker files have such loops, and noot had only the loop that starts again.

## 2. The review: how a sample is loaded now

There are four ways into a project for a sample file.

| Way | What happens |
|---|---|
| "Load" beside a slot, in the full view of a module | A plain list of one folder opens. A click on a file loads it at once |
| "Load a file" in the sample editor | The same list. The file goes to the bench |
| "Add a stem file" in the dialog "Stems" | The same list |
| The browser panel | It lists every sound file below one folder. A click plays a file. A double click, a drag, or the button loads it |

What is wrong with them:

1. **The list that most people use cannot play a file.** A sample is heard only after it is loaded. A wrong one must be loaded over, again and again.
2. **A click loads.** There is no way to look at a file first: how long it is, what its wave is.
3. **The list knows one folder.** It opens where the last sample came from. Every other folder is reached by "Up" and clicks, each time. No folder can be kept.
4. **A sample that was used before must be found again** by the same walk through the folders.
5. **The list has no keys.** A folder of 200 kicks is gone through with the mouse, one click and one load for each.
6. **A sample is heard at one pitch only**, in the browser too. How a sample sounds two octaves down is known only after it is loaded.
7. **The samples of a tracker file cannot be reached.** The file must be opened in a tracker, and each sample saved from there.
8. The browser lists what is below the folder that the last sample came from. So what it lists changes with every load from another folder. This stays as it is: see section 6.

## 3. The design

### 3.1 The sample loader

It opens wherever the plain list opened for a sample: for a slot of a module, for the bench, and for a stem file. The lists for projects, renders, presets and MIDI files stay as they are.

```
+-------------------------------------------------------------------------------------------+
| Load a sample into slot 3 of Sample player                                                |
| [Up]  /home/you/samples/kits/808                                             [Bookmark]   |
+------------------+-----------------------------------+------------------------------------+
| LOADED LATELY    | claps/                            | kick 01.wav                        |
|   kick 01.wav    | drums.zip/                        | 0.42 s   44100 Hz   2 channels     |
|   03 bass        | tune.xm/                          | +--------------------------------+ |
|   amen.flac      | kick 01.wav                       | |  the wave, with the loop       | |
| BOOKMARKS        | kick 02.wav                       | +--------------------------------+ |
|   808            | snare.flac                        | Loop: 0.10 s to 0.38 s,            |
|   breaks         |                                   | back and forth                     |
| PLACES           |                                   | [Play]  [Play when chosen]         |
|   Home           |                                   | [In time with the song]            |
|   Folder of the  |                                   | The note keys play it.             |
|   project        |                                   | Z is its own pitch.                |
+------------------+-----------------------------------+------------------------------------+
|                                                                    [Load]   [Cancel]      |
+-------------------------------------------------------------------------------------------+
```

- **The middle** is one folder: its folders first, then its files. A zip file and a tracker file are folders. Only what the slot can take is listed.
- **A click on a folder** opens it. **A click on a file** chooses it. **A double click on a file** loads it.
- **The right** is the chosen file: its name, how long it is, its rate and channels, its wave, and its loop if it has one. While it plays, a line moves over the wave.
- **Load** loads the chosen file. Nothing is loaded by one click any more. This is one click more than before for a file that is known. It is the price of looking first.
- The loader of an SF2 player, of a voice bank and of the Long file player has the places and the list. It plays a file only where the file is a sound file.

### 3.2 To hear a sample

- **Play when chosen** is on at first. A file plays when it is chosen: by a click, or by the arrow keys.
- **Space** plays the chosen file, or stops it. So does the button "Play".
- **The note keys** play the chosen file at the pitch of the key. These are the keys that play a module everywhere else: Z S X D C and so on, and Q 2 W for the octave above. The key that gives note C-4 plays the sample at its own pitch. That is the root note of a new Sample player, so a key sounds in the loader as it will sound in the module. The octave is that of the pattern editor.
- A sample with no loop plays to its end after one press. A sample with a loop goes round for as long as the key is down, and stops when the key goes up.
- **In time with the song** is the switch of the browser. With it, a file that is chosen waits for the next beat of a song that plays. A note key never waits.
- One sound plays at a time. The next one takes its place.

### 3.3 Bookmarks

- **Bookmark** keeps the folder that is shown. The button is lit in a folder that is kept, and a second click takes the bookmark away.
- A bookmark is listed at the left by the name of its folder. A click goes there. The whole path shows when the mouse is over it.
- A folder of a zip file can be kept, and a tracker file too.
- Bookmarks are kept in the settings of the program, not in a project.

### 3.4 The samples that were loaded last

- The last 12 files that were loaded into a slot or to the bench are listed at the left, the newest first. A file from a zip file or a tracker file is one of them. A file is put on the list when it has loaded, not when it is chosen or heard.
- A click chooses one and plays it. A double click loads it. So a sample that was used a moment ago is two clicks away, from any folder.
- The list shows only what the slot can take. A file that is gone is not shown.
- A sample that is loaded from the browser panel is put on the list too.

### 3.5 Keys

| Key | What it does |
|---|---|
| Up, Down | Choose the file before or after. It plays, if "Play when chosen" is on |
| Enter | Open the chosen folder, or load the chosen file |
| Backspace | Go up one folder |
| Space | Play the chosen file, or stop it |
| The note keys | Play the chosen file at that pitch |
| Esc | Close the loader. Nothing is loaded |

### 3.6 Tracker files

A tracker file is a song of another tracker, with its samples inside. The loader shows it as a folder. In it is one file for each sample that has a sound: "01 kick", "02 bass", "07 (no name)". The number is the number of the sample in the tracker.

| Kind | What is read |
|---|---|
| .mod | The samples of a file with 31 samples and a known mark (M.K. and the like): 8 bits, one channel |
| .s3m | Samples of 8 or 16 bits, one or two channels |
| .xm | The samples of every instrument, of 8 or 16 bits, one or two channels |
| .it | Samples of 8 or 16 bits, one or two channels, packed (IT 2.14 and 2.15) or not |
| .mptm | As .it |

What comes with a sample:

- **Its pitch.** A tracker keeps how fast a sample plays for its middle C (the "C-5 speed", or a fine tune and a note to add). That becomes the rate of the sample in noot. So the sample is in tune at the root note.
- **Its loop.** The start and the end become the loop points of the sample, and a loop that goes back and forth stays one (3.7). A sample of an .it file can have two loops: one for while the key is down (the sustain loop), and one for after. noot has one loop, for while the key is down. So the sustain loop is taken when there is one, and else the other loop.
- **Its name**, with the number before it.

What does not come with it, and why:

- **How loud it is in its song, and where it sits from left to right.** These are settings of the song more than of the sound.
- **The instrument it belongs to** in an .xm or .it file: the envelopes, and which sample plays for which note. noot has envelopes in its modules.
- **A vibrato of its own.**
- **A sample that is not a recording**, as the AdLib instruments of an .s3m file, is not listed.
- **A sample that is packed in another way** (ADPCM, Ogg or MP3 inside a tracker file) is listed, and the loader says that it cannot be read.

A sample is turned into a wav file of the same sound when it is loaded, as a FLAC file is. The project keeps that.

### 3.7 A loop that goes back and forth

Today a sample has loop points, and the Sample player has the switch "loop". At the end of the loop the sound starts again at the start of the loop.

New: a loop can go **back and forth**. At the end of the loop the sound turns round and plays backwards to the start of the loop, and turns round again. Such a loop has no jump in it, so it seldom clicks. Trackers call it a ping-pong loop.

- The sample editor gets the switch "Back and forth" beside "Set loop" and "Clear loop". It is for any sample, not only for one from a tracker file.
- The Sample player plays it. So does the loader, when a note key is held.
- The Clip player and the Granular synth use the loop points as a part of the sample, and do not go round them in this way. Nothing changes for them.
- A module file sees it as `sample.back_and_forth`. A module file that was built before sees a sample with no loop points: for it, the whole sample goes round.

The Sample player goes round a loop only when its switch "loop" is on. The switch belongs to the module, not to a slot. So the loader does not turn it. When a sample with a loop is loaded, the status line says that the sample has a loop and that the switch "loop" plays it.

## 4. How it is built

- `crates/noot-storage/src/tracker/` reads tracker files. One file for each kind (`mod_file.rs`, `s3m.rs`, `xm.rs`, `it.rs`), and `mod.rs` with what they share. `.mptm` is read by `it.rs`.
- A reader takes the bytes of a file. It walks the headers of the whole song first: the title, the counts, and where the instruments, the samples and the patterns are. Then it lists the samples. The sound of a sample is unpacked only when that sample is asked for. To list a tracker file is fast.
- **For songs, later.** Nothing of a song is kept today but its title. Each reader already walks past the orders, the patterns and the instruments on its way to the samples, and its comments say where each is. A loader of songs will read them on the same walk, and will use the same code for the samples. The code for a song does not belong in the crate for storage alone: what a pattern of a tracker means in noot is for `noot-app` to say.
- A path goes through a tracker file as it goes through a zip file: `songs/tune.xm/03 bass` is sample 3 of `songs/tune.xm`. A tracker file can be in a zip file.
- The file list (`Picker`) stays. For a sample it gets a chosen file, and the loader is a new way to draw it (`crates/noot-ui/src/loader.rs`). The actions that tests use stay: `PickerGo`, `PickerChoose`.
- The preview voice of the engine gets a speed and a loop.
- The settings get `bookmarks` and `recent_samples`.
- A sample place (`SampleRef`) gets `back_and_forth`. The loop of a slot reaches a module as before. A loop that goes back and forth is sent with its two ends in the other order. The interface of modules goes from 0.40 to 0.41.

## 5. Decided in this design without asking

1. The loader takes the place of the plain list for samples. There is no setting to have the old list back.
2. A click chooses, and does not load.
3. The name "tracker file", because "module file" is taken.
4. 12 files in the list of samples that were loaded last.
5. Of two loops of an .it sample, the sustain loop is taken.
6. How loud a sample is in its song is not taken.
7. A loop that goes back and forth is a real thing in noot, not a longer sample with the loop written out twice. A written-out loop would sound wrong with the switch "loop" off.

Decided while it was built:

8. A file is put on the list of samples that were loaded last only when it has loaded. A SoundFont, a long file and a voice bank are put there too, and are shown only for a slot that takes them.
9. The loader does not turn the switch "loop" of the Sample player. The status line says that the sample has a loop, and where to turn it on.
10. "Back and forth" is a group of its own in the tools of the sample editor. Beside "Set loop" and "Clear loop" it made the tools one row higher in a narrow window.
11. A long name of a sample in a slot row of the module panel is cut off before the buttons of the row, and the whole name shows when the mouse is over it. Before, such a name lay under the buttons. The names of samples from tracker files showed this fault.

## 6. What is left as it is

- **The browser panel.** It plays a sample at its own pitch only: the note keys play the selected module there. It does not look into zip files and tracker files. It does not look through the bookmarks.
- **A file dragged from the desktop** onto the window does nothing, as before.
- **Bookmarks in the other file lists** (projects, MIDI files). They were asked for to load samples.
- **A .mod file with 15 samples** and no mark. Such a file cannot be told from other data with certainty.
- **The song of a tracker file.**

## 7. The order of work

1. The readers of tracker files, with tests on files that the tests write themselves.
2. The loop that goes back and forth: the project, the interface, the Sample player, the sample editor.
3. The preview voice: speed and loop.
4. The loader in the program: the chosen file, bookmarks, the list of samples that were loaded last.
5. The loader on the screen, with its keys.
6. The manual, the glossary, the README.

## 8. As it was built (2027-01-02)

Where it is:

| What | Where |
|---|---|
| The readers of tracker files | `crates/noot-storage/src/tracker/` |
| The chosen file, the keys, bookmarks, the list of samples loaded last | `crates/noot-app/src/loader.rs`, and `files.rs` for the list of a folder |
| What is heard: once, or as a note | `crates/noot-app/src/browser.rs`, and the preview voice in `crates/noot-engine/src/preview.rs` |
| The loader on the screen | `crates/noot-ui/src/loader.rs` |
| The loop that goes back and forth | `SampleRef.back_and_forth` in `noot-doc`, `Sample.back_and_forth` in the interface of modules (0.41), `crates/noot-modules/src/sample_voices.rs` |

How it was checked:

- The tests write their own tracker files: `crates/noot-storage/tests/tracker.rs`, with the builders in `tests/common/tracker.rs`. No file of another maker is in the tests.
- By hand, with files of other makers: the test files of OpenMPT for each kind, and two .it files with 91 samples. Every sample of the two .it files was played by libopenmpt, alone in a small file, and compared with what noot read. The 58 packed samples are the same to 0.00001 of full level. The 33 plain samples are the same to the last bit. A packed 16-bit stereo sample of an .mptm file is the same, byte for byte, as the plain one of the .s3m file of the same song.
- The loader in the program: `crates/noot-app/tests/loader.rs`. The loader on the screen: `crates/noot-ui/tests/loader.rs`. The picture `sample-loader` of `toolkit-check`.
- Nobody has listened to it. The tests measure the pitch of a note and the turn of a loop in numbers.
