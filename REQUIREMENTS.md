# NootTracker - Rough Requirements

This is a plain-English plan of what NootTracker should do. It is not a technical design. It is meant to be easy to read, argue about and change.

**Status:** reviewed five times. This document describes the agreed position. The decisions behind it are listed in section 19. There are no open questions.

---

## 1. What is NootTracker?

NootTracker is an experimental music-making program (a DAW) written in Rust.

- It is loosely based on **Buzz** (Jeskola Buzz): you build your sound by wiring small boxes ("modules") together, and each module can have its own patterns.
- It borrows ideas from **Renoise** and other modern trackers: a fast, keyboard-driven tracker-style note editor, sample tools and built-in effects.
- It adds ideas of its own: a chord track that patterns can lock to, and a controller editor for performing and recording live tweaks.
- It is for **writing music and for playing live**. It should feel "hands-on": quick to grab a sound, loop it, twist it and move it around while the music keeps playing.

### Main goals

1. **Clean and uncluttered.** Show a simple set of controls first. Let people "drill down" to see more detail only when they want it.
2. **Fast to use from the keyboard**, but still friendly with a mouse and with hardware MIDI controllers.
3. **Modular.** Anything that makes sound can be wired to anything that uses sound.
4. **Helpful.** Help should always be close by, without getting in the way.
5. **Stable.** It must not lose people's work, and it must not stop the music during a live show.
6. **Live-ready.** Anything you can do while writing, you should be able to do while the music is playing, without clicks, gaps or pop-up boxes.

---

## 2. Key words used in this document

| Word | Meaning |
|---|---|
| **Module** | A box in the module editor. It makes sound, changes sound, outputs sound, or changes other modules' settings. |
| **Native module** | A module written in Rust for NootTracker itself (rather than a VST3, CLAP or LV2 plugin). Built-in modules and user-made drop-in modules are both native modules. |
| **Link** | A wire between two modules that carries sound (or data) from one to the other. |
| **Parameter** | Any value on a module that can be changed, e.g. volume, filter cutoff, delay time. |
| **Pattern** | A short block of notes and commands for one module (or a group of modules), usually a few bars long. |
| **Part** | The patterns of one module or of one group, with their lane in the song. A module plays its own part, or that of another module or group. |
| **Variation** | A version of a pattern that follows the original and stores only what has been changed on top of it. |
| **Ghost note** | In a variation, a note that comes from the original pattern and has not been overwritten. Shown dimmed. |
| **Song** | The full arrangement: which patterns play, when, and over which chords. |
| **Block** | A pattern placed on a lane in the song editor. The same pattern can be used in many blocks. |
| **Song clock** | The one shared beat count for the whole song, at the song tempo. Everything lines up against it. |
| **Key** | The home note and scale of the music, e.g. A minor or D Dorian. It can change during the song. |
| **Chord track** | A line in the song editor that shows which chord is playing at each point, and the key. |
| **Reference chord** | The chord a pattern was written against. Used to work out how to change the pattern when it plays under a different chord. |
| **Modulator** | A module that moves other modules' parameters automatically, e.g. an LFO. |
| **Controller** | A knob, slider, switch etc. in the controller editor that a person moves by hand (on screen or with MIDI hardware). |
| **Played module** | The module that the note keys and a MIDI keyboard play: the last module selected that takes notes. If it plays the part of another module or of a group, every module that plays that part is played. |
| **Key input** | A second sound input on some effects (side-chain). The effect is worked by the sound on it, not by its own input. Nothing to do with the key of the music. |
| **Workspace** | One of the main screens of the program (song editor, module editor, etc). |
| **Project** | Everything saved together: the song, modules, links, patterns, samples and settings. |
| **Snapshot** | A named point in a project's history that can be gone back to. |
| **Looper** | A module that records incoming sound into loops while the music plays. |
| **Launcher** | A grid view of the song editor for starting and stopping patterns live. |
| **Scene** | A row in the launcher: a set of patterns that start together. |
| **Take** | One recorded pass. Several takes can be kept and the best one chosen. |
| **Polymeter** | Patterns that share the same beat but have different lengths, so they drift apart and line up again later (e.g. a 7/8 riff over 4/4 drums). |
| **Polyrhythm** | Patterns that fit different numbers of beats into the same space of time (e.g. 3 against 4). |
| **Tuning** | Which pitch each note plays. Normally the standard 12 notes per octave, but other tunings can be used. |

---

## 3. Look and feel

- **Version (asked for on 2026-12-23: "add a about/version somewhere, which should be calculated from the git tag").** The program says which version it is in three places: on the start screen, in "About noot" (a click on the name of the program in the top bar, and a command in the search), and with `--version` on the command line. The version is what git calls the source that the program was built from: the tag, as "0.0.1", or the tag with the number of commits after it and the name of the commit, as "0.0.1-3-g1a2b3c4". Changes that are not committed do not show in it. Source that is not in git has the version of the package. "About noot" also says that a module can change from one version to the next until version 1.0.0.
- **Name on screen:** wherever the program shows its own name (the top bar, window titles, the start screen, messages), it is written simply as **noot**, with a small "n". "NootTracker" stays as the name of the project and of this document.
- Light **brushed-metal** look, rounded edges, small hints of 3D. Avoid heavy gradients.
- Simple first, detail on demand. Complex things (like a group of modules) show a small set of controls, with a way to open up the full detail.
- Everything should be resizable and scale well on large and high-DPI screens.
- Support for a dark version of the theme, and a way to change colours. Also useful for people with poor eyesight.
- Modules, patterns and tracks can be given a colour so they are easy to match up across workspaces.
- Tooltips on everything, which can be turned off.
- Parameter values show real units (Hz, ms, dB, semitones, beats) and can be typed in exactly, as well as dragged.
- When a parameter is being moved by a modulator or a recording, its knob or slider shows the movement (e.g. a moving ring around the knob), so you can see what is changing it.
- A control with fixed positions (a switch, an on/off toggle, a row of choices) always shows which position it is in, by more than colour alone: where it sits, plus a light or a label. It must never be mistaken for a slider.
- **Text fits its place.** No text is drawn over other text, and no text is squashed. A name that the program gives (a setting, a button, a kind of module) is shown whole: in smaller type or in two lines where the place is narrow. A name that the user gives can be any length: where it is too long it is cut off at a letter, before whatever is beside it. In a narrow window a row of tools leaves out the words it can do without before it loses a button. This is checked at 1920 by 1080 and at 1366 by 768, and with long names.

### Fonts

- **Montserrat Light (300)** is the font across the whole program.
- **Inconsolata Regular (400)** is used for display boxes that need fixed-width (monospace) text, where characters must line up in columns or a number must not jiggle as it changes: the pattern editor grid, the transport display (position, time, tempo), value read-outs, key names in the help area and file paths.
- Both fonts are free to include (SIL Open Font Licence). They are built into the program and never fetched from the internet, so it looks the same on every machine and works with no network on stage.
- Montserrat is a wide font and the Light weight is thin. Text must stay easy to read at the smallest sizes used, in the light and the dark theme, and labels must not be cut off.
- A heavier weight of Montserrat is allowed for emphasis: headings, the selected tab, module names. Light stays the weight for everything else.
- A setting swaps Light for a heavier weight across the program, for people who find thin text hard to read.
- Names typed in a script these fonts do not cover fall back to a system font.

### Context help

- A small, unobtrusive help area that changes depending on what you are pointing at or working in.
- It lists the keys that work right now, and short tips.
- It can be hidden, shown, or made bigger.
- A "command search" box (press one key, type what you want, e.g. "add reverb") that shows every action and its key.
- Each module has a short help page that explains each of its parameters.
- In the pattern editor, the help area lists the effect commands and what they do: the ones that work with every module, and the ones the module of the track adds.
- A few example projects and a short first-run tour.

### Keyboard

- Every action can have a key. All keys can be changed in settings.
- Keys should be consistent across workspaces where possible (e.g. copy, paste, play, stop always the same).
- **The note keys** (the two piano-style rows of the computer keyboard) and a MIDI keyboard play the **played module**: the last module selected that takes notes. Selecting an effect, a modulator, a link or nothing does not change it, so a sound can still be played while its effects are being set up. In the pattern editor they play the module of the track at the cursor.
- The top bar says which module the note keys play, and in which octave. Two keys move the octave down and up, in every workspace.
- The note keys make a sound only where a note could be meant. They are silent while the cursor is somewhere that letters and numbers are typed (section 8).
- No other action is put on a note key in a place where the note keys play.

---

## 4. Workspaces

The program has five main screens (workspaces) that you can switch between quickly (one key each, plus tabs at the top).

1. **Song editor** - arrange patterns and chords into a full song. Has two views: **timeline** and **launcher** (see section 11).
2. **Module editor** - wire modules together. Also has a **mixer view**: a traditional row of channel faders showing every module's output level, mute and solo. This is another way of looking at the same modules, not a separate system.
3. **Pattern editor** - write notes and commands in tracker style.
4. **Controller editor** - build a control desk to perform and record live changes.
5. **Settings** - general program settings.

Two more tools are not workspaces of their own:

- **Browser** - a side panel that can be shown or hidden on any workspace, for finding samples, presets, plugins, modules and more (see section 15).
- **Sample editor** - opens from inside any module that uses samples (see section 7).

Some workspaces can be shown side by side (e.g. the pattern editor under the module editor), and a workspace can be put on a second monitor.

Switching workspace never stops or interrupts playback.

### Full-screen editing

- One key makes the main editing area fill the whole screen. The same key (or Esc) goes back.
- It works in the song editor (timeline and launcher), the pattern editor (tracker and piano roll), the module editor (graph and mixer view), the controller editor and the sample editor.
- The side panels, browser, help area, toolbars and status area are hidden. Things that are part of the editing area stay: the bar ruler, lane names, chord track and track headings.
- The transport bar is hidden as well. Play, stop, panic and the rest still work from their keys, and command search still opens.
- Warnings that would have gone to the status area appear as a small strip at the edge of the screen and go away by themselves.
- It is the same key in every workspace, and it stays on when switching workspace until it is turned off.
- It is not the same as performance mode (section 9), which makes the controllers bigger and is for playing, not editing. Each has its own key: F11 for full-screen editing, F12 for performance mode. Like any key, both can be changed in settings.

---

## 5. Module editor

The main window. This is where you build your sound.

### Basics

- Modules are shown as boxes. You drag wires (links) between them.
- Any module with an output can be linked to **many** other modules.
- Double-clicking a module opens its full view. Double-clicking a group keeps it open, or lets it shut again (see "Grouping").
- Shift and a double click on a module, or Enter, opens its pattern in the pattern editor.
- Each module has a small view (a few key controls) and a full view (every parameter).
- A full view can be laid out to suit the module, where a row of knobs is not the clearest way to show it: the envelopes of the synth as shapes that are dragged, the bands of the equaliser as sliders, the wave of an LFO, how hard a compressor is working. Every parameter is still there as a value that can be typed, tagged and linked to a modulator.
- These layouts are made from a set of ready-made parts (an envelope shape, a row of band sliders, a wave display, a meter). A user-made module (section 14) can use the same parts.
- Zoom and pan around the module view. A small "map" in the corner for big projects.
- Rename and recolour any module.
- Each module shows a small level meter so you can see where sound is flowing.
- Show how much CPU each module is using.
- Modules and links can be added, removed and rewired while the music is playing, without clicks or gaps.

### Grouping

- Several modules can be grouped into a single module.
- A group is drawn as **one box**. The box shows only the controls you choose to show on the outside. (A new group is selected, so it is open until something else is selected.)
- While a group is selected, or anything inside it is selected, it is drawn **open**: the modules inside stand on the floor with a frame around them, so that they can be worked on. When something else is selected, or nothing, it shuts into its box again.
- A group can be **kept open**, so that it stays open whatever is selected: a double click on it, or the switch in its panel. This is for work that goes between the inside and the outside, such as dragging a link from a module outside to one inside.
- A group **moves as one thing**. Dragging its box, or the strip with its name when it is open, moves everything in it together. A module inside an open group can still be dragged by itself, to lay out the inside.
- What is hidden in a shut group cannot be hit by mistake: a link that is let go over the floor where a hidden module stands does not go to that module.
- Opening the pattern editor for a group shows all the patterns of the modules inside it together, side by side, lined up by time.
- In the song editor, a group has **one lane with one combined pattern** by default. There is an option to **split out** a group so each module inside gets its own lane and its own patterns.
- Groups can be saved and reused in other projects (like a "rack" or "chain" preset).
- Groups can be nested (a group inside a group).
- **A group has one output of its own (asked for on 2026-12-21).** It is made with the group and goes with the group. It cannot be deleted by itself or taken out of its group.
  - **The output is drawn as a connector on the right side of the frame of the group (asked for on 2026-12-22: "just represented as a connector node at the side of the group").** It is not a box. It has no name, no buttons and no meter of its own: the group has those. It is in the middle of the right side of the frame, and the frame goes around the modules of the group only.
  - A link is dropped on the connector to send a sound to the output. A link is dragged from the connector to a module outside. A click on the connector selects the group.
  - A project in which the box of an output was muted or soloed (save format 44) is opened with the group muted or soloed in its place. The sound is the same.
  - **Nothing in a group is linked to the outside by itself.** The sound of a module in a group goes only to another module in the same group, or to the output of the group. The output of the group is what is linked to modules outside. A link from inside to outside is refused, and the status line says to use the output of the group.
  - The same goes for a link of notes and a link that moves a knob: a module in a group plays and moves only what is in the group with it.
  - What comes **into** a group is free: a module outside can be linked to a module inside.
  - Only what is in the group can be linked to its output.
  - For a group inside a group, the output of the inner group is linked to a module of the outer group or to its output.
  - **Making a group** of modules that are linked to the outside keeps the sound: each such link goes to the output of the new group, with its volume and pan as they were, and the output is linked to where the link went. If the modules went to different places, all of them now go to all those places, and the status line says so. A module that had two links to the outside keeps what was set on the second (its volume, pan, gate and compressor) on the way from the output to that place. A link of notes or of a knob that leaves the new group is kept as it is.
  - **Taking a group apart** links each module that went to the output straight to where the output went, as loud and as far to a side as the two links together.
  - A module that is put into a group, or taken out of one, has its links put right in the same way. A module that the output went to, and that is put into the group, is fed by the modules of the group from then on.
  - **A project from before this** (save format 43 or older) is put right when it is opened: every group gets its output, and the sound links that left the group go through it. This is a step in the history, "Give each group its output", that can be undone. A link of notes or of a knob that left a group in such a project is kept as it is. A saved group from before gets its outputs when it is added: each module in it that sent its sound nowhere inside the group is linked to the output.
  - A shut group shows the output as the output port of its box, as before.
  - The output of a group has no strip in the mixer, no lane in the song and no place in the lists of the pattern editor: the group has those. It is not counted as a module of the group.
  - The meter of a group is the meter of its output, as loud as the group is set.
- A group is played as one module, by patterns of its own, unless its modules are set to play patterns of their own: see "Parts" below. The volume, pan and effects of a note go to every module that plays it. Each acts on the effects it understands.

### Level, pan, mute, solo and bypass of a group

A group has these for the group as a whole, as any module does. They are in its panel, on its box and in the mixer view. They come on top of those of the modules inside, which keep their own.

- **Level and pan** act where the sound leaves the group. The level acts on every link from the output of the group. The pan acts where a module is linked to the output of the group, so that it can be added to the pan of that module (see "How pans stack"). So they act once, however many modules the sound has gone through inside. With groups inside groups, those of each group that the sound leaves are used.
- **Mute** silences what leaves the group.
- **Solo** leaves on everything in the group, every module its sound goes through on the way to an output, and whatever feeds it.
- **Bypass** lets the sound that comes into the group through unchanged, as if the group were one effect.
- Changes fade over a few milliseconds, so they never click.

**How pans stack.** The pan of the module, the pan of the link it leaves by and the pans of the groups it leaves are **added**. All of them are added first, and the sum is then held between hard left and hard right. Example: a module that is hard left (100 % left), in a group that is 50 % right, is heard 50 % left.

| Module | Group | Heard |
|---|---|---|
| Middle | 50 % right | 50 % right |
| Hard left | 50 % right | 50 % left |
| 50 % left | 50 % right | Middle |
| 50 % right | 50 % right | Hard right |
| Hard right | 50 % right | Hard right |
| Hard left | Hard right | Middle |
| Hard left | 50 % right, inside another group that is 50 % right | Middle |
| 50 % left | Hard left, inside another group that is hard right | 50 % left |

- Turning the pan of a group moves everything in it by the same amount, and the distances between the modules stay as they are, until a module gets to the side. It stays there, so modules can end up in the same place. When the pan of the group is turned back, they are where they were.
- A group that is hard right does not put everything on the right: a module that is hard left comes to the middle.
- Two other ways were looked at. Working one after the other, as the pans of a module and a link did at first, would leave the hard left module hard left and only make it quieter. Squeezing everything into the room that is left on that side would put it in the middle.
- **A sound that goes through an effect inside the group** is already mixed when it leaves, so the pan of the group cannot be added to the pans of the modules before the effect. There the pan of the group **moves** the sound: that share of the side it turns away from is moved over to the other side, so nothing is lost. Example: module A is hard left and goes through a filter in the same group. It is in the middle when the group is 50 % right, and hard right when the group is hard right.

### Parts

A group should feel like one module as much as possible. For this, patterns can belong to a group as well as to a module. Example: a pad made of a synth, a plucked string and a voice that play the same notes. (Mockup E03 shows this.)

- A **part** is a set of patterns, with the lane in the song that they are placed on. Every module that is played notes can have a part, and so can every group.
- Each module that is played notes has a setting **plays the part of**: itself, the group it is in, or any other module or group. This goes for sources, for note effects, and for modulators that are played notes, such as the ADSR envelope.
- A module that plays the part of another has no patterns to show. It is not in the list of the pattern editor, and it has no lane in the song.
- **When a group is made**, the modules in it play the part of the group:
  - If none of them has patterns, the part of the group starts empty.
  - If exactly one of them has patterns, those patterns become the part of the group, with their blocks in the song.
  - A module that a note link from another module of the group leads to plays no part: it is played what comes along the link. Example: a synth behind an arpeggiator.
  - If two or more have patterns, each keeps its own part, and the program offers to **put them together** into one part for the group, with their tracks side by side. It is never done without asking, and one undo puts it back. The panel of the group has the same offer for later, and a way to have all the modules play the part of the group.
- A track can be **played by** every module that plays the part, which is how a new track starts, or by one of them only. When parts are put together, each track starts out played by the module it came from, so that it sounds the same as before. Example: a kick and a snare in one part, where the kick does not play the notes of the snare.
- A module that is put into a group later, and has no patterns, plays the part of the group.
- A pattern can be **copied or moved to another part**. A pattern that is moved takes its blocks in the song with it.
- The note keys, a MIDI keyboard and recording go to the part: to play one module of a part is to play them all.
- When a group is taken apart, its patterns are not lost: they go to the first module that plays them, and the others go on playing the part of that module.
- This takes the place of the switch between "each on its own tracks" and "all together" from the notes of 2026-12-10. All together is a group in which every module plays the part of the group. Each on its own tracks, such as a drum kit made of a kick, a snare and a hat, is a group in which every module plays its own part.

### Module types

There are four kinds of module:

| Type | What it does | Example |
|---|---|---|
| **Source** | Makes sound | Sample player, synth, sound card input, looper |
| **Effect** | Takes sound in, changes it, sends it out | Reverb, echo, EQ |
| **Sink** | Takes sound in and sends it somewhere outside | Speakers, file, visualiser |
| **Modulator** | Moves other modules' parameters automatically | LFO, envelope follower, step sequencer |

Built-in modules, user-made native modules (section 14) and plugins (VST3, CLAP, LV2) all appear in the same way.

### Things every module has

- Mute, solo and bypass.
- **Solo** leaves on the soloed module, every module its sound goes through on the way to an output, and whatever feeds it. Everything else is silenced. The modulators that move a setting of any module that is left on are left on too.
- The mute, solo and bypass keys are the same wherever a module can be pointed at: the module editor, the mixer view, and the pattern editor (section 8).
- Presets: save and load settings for a single module.
- Undo for changes to its settings.
- A way to "tag" any parameter so it can be used in the controller editor (see section 9).
- Right-click any parameter to: link it to a modulator, add it to the controller editor, or "MIDI learn" it.
- Parameter changes are smoothed so that jumps in value (from patterns, modulators or controllers) do not cause clicks.
- Any time-based parameter (delay time, LFO speed, envelope times) can be set in beats or notes, so it follows the tempo, as well as in milliseconds or Hz.
- **One way of doing things across the modules (asked for on 2026-12-24).** "Can you do a full UX review across modules - look for inconsistencies and ways to improve the experience, as well as bugs. Fix anything that you have a medium or above confidence in; then use the review to write a module style guide that can be linked from the CLAUDE.md for future work." The review is `design/MODULE_REVIEW.md`. The style guide was `design/MODULE_STYLE.md`. Since 2027-01-01 it is part 4 of `docs/WRITING_A_MODULE.md`, and `CLAUDE.md` names that.
- **Versions of a module (asked for on 2026-12-23; design: `design/MODULE_VERSIONS.md`).** A song must go on playing as it did when a module is changed later.
  - "If a change to an already-released (i.e. the current version that's been tagged) is enacted that changes any existing controls or significantly alters the sound, then the previous version would be kept intact and the new version created with a new version." The source of a module has a folder for each version: "v1, v2, v3, etc".
  - "we should not start doing this until version 1.0.0 has been released." Until then a module changes in place. `CLAUDE.md` has the rules for when a new version is made.
  - "When saving songs, the version of each module would be recorded in the save file (default to the latest version if no version is saved to allow existing save files)." The version is part of the kind that the file names for a module. A file from before the versions loads the version that it was made with, which is the newest of every module today. The user accepted this reading ("2. Yes", 2026-12-23).
  - "Noot should use the latest version of a module": the list of modules to add, the browser and the command search offer the newest version only.
  - "there should be an indicator if the version in use has a newer version": the foot of the box of such a module says which version it is ("Piano v1 of 2"), and so does the top of its full view.
  - "the way to switch to older versions should be hidden at the bottom of the 'full view' for the module, as for most uses you would always want the new one": the last row of the full view is "Versions", closed. It opens to a button for each version.
  - At a change of version, a setting that both versions have keeps its value and whatever moves it. The change is one step of the history. A frozen module refuses it.
  - **The answers of the user to the five questions of the design (2026-12-23).** The version as part of the kind: "Yes". A file with no version loads the version that it was made with: "Yes". The folders: "May as well move everything into a v1 folder now so the structure is in place", so every module is in a folder `v1` now. The rules: "Yes, that's correct - the only changes to existing versions should be new settings whose default gives the old sound needs no new version, and bug fixes." `noot.wav` in the public repository: "Yes, it's public domain".
  - **The test of the feature.** "move the current 'piano' module to v2, and create a fake v1 which instead of playing a piano sound, plays 'noot.wav' from the root project directory (pitched by note, basically just re-use the code from the sample player - try and move as much into a shared space so as not to duplicate code) - embed this in the executable, if it does not bring in a lot of extra code, see if you can compress it somehow so it doesn't add too much bloat, have several knobs on the fake piano that are just labelled 'noot' and do nothing." This is an Easter egg: the manual and the README do not name it.

---

## 6. Links (wires)

- Each link has its own **volume** control.
- Each link has a **pan** (left/right) control. It is added to the pan of the module the link comes from (section 5, "How pans stack"). So a module that is hard left is in the middle through a link that is hard right, and not silent.
- Each link can have an optional **simple gate**: the link goes silent when the sound drops below a set level, and opens again when the sound comes back. It has a level and a release time, nothing more. This is available on every link but is **off by default**, to save CPU.
- Each link can have an optional **limiter or compressor**. This is available on every link but is **off by default**, to save CPU.
- The compressor on a link has a **makeup gain**, to bring the sound back up after its loud parts were turned down. It goes from 0 to 24 dB, as on the compressor module, and starts at 0.
- The order on a link is fixed: gate, then limiter or compressor (with its makeup gain), then volume and pan. So turning the link volume up or down does not change the point where the gate or the compressor starts to work.
- Volume, pan, gate and limiter/compressor are for audio links only.
- The link gate is kept simple on purpose. For more control (attack, hold, a side-chain input) use the Gate effect module (section 7).
- A link shows small marks for the options that are switched on, and is drawn dimmed while its gate is shut, so it is easy to see why no sound is getting through. The mixer view shows the same marks.
- A link's volume, pan, mute and gate level count as parameters: they can be tagged for the controller editor and moved by a modulator, like any module parameter. So a send level can be played and recorded live.
- A link can be muted without deleting it.
- Links can carry different kinds of things, shown in different colours:
  - Audio - mono or stereo only. Surround and multi-channel sound are not supported for now.
  - MIDI / note data (so one module can play another, e.g. an arpeggiator into a synth)
  - Control data (from a modulator to a parameter)
- "Side-chain" inputs: some effects (like a compressor) can have a second input so another module's sound can control them. Classic example: the kick drum makes the bass duck.
- That second input has the same name, **key**, on every module that has one (the gate, the compressor, the ducking of the delay). A switch on the module says whether it listens to its own input or to the key input.
- The program stops or warns about loops that would cause feedback, or allows them only through a module that adds a delay.
- **The effects loop (section 7) is that module.** Links can go round from its send output, through other modules, to its return input. The program refuses every other loop of links. It also refuses a link that brings the main output of an effects loop back to its own return, because that sound goes round for ever.
- The program automatically lines up timing when some modules add delay (latency compensation), so everything stays in time.
- Changing a link's volume, muting it or moving it fades over a few milliseconds, so it never clicks. The gate opens and shuts with a short fade for the same reason.

---

## 7. Sources, effects, sinks and modulators

### Sources (sound makers)

- **Sample player** - like a classic tracker. Samples are organised into banks, by default 8 banks of 16 slots. This is a way of organising, not a hard limit, and can change if a different number makes more sense.
- **Long file player** - plays a long recording straight from disk (not loaded fully into memory). It stays in sync with the song position, so you can jump around the song and it plays from the right place.
- **Beat slicer** - loads a drum loop and chops it into slices. Each slice can be played like a note. Supports tracker-style per-note effects: stutter, repeat, reverse, etc.
- **SF2 player** - plays SoundFont (.sf2) files.
- **Granular synth** - builds sound from many tiny pieces of a sample.
- **Sound card input** - live audio in (microphone, guitar, etc.).
- **Simple synth** - a basic built-in synth (a few oscillators, filter, envelopes) so people can make sound with no plugins at all.
- **Drum synth** - a small synth made for kicks, snares and hats, with a clap, toms, a rimshot and a cowbell beside them.
- **Drum machine** - recorded drums in five kits that are inside the program, on the notes of the drum synth (asked for on 2026-12-30: item 4 of the block of that day).
- **Plucked string** - a string that is plucked. The sound is worked out from a model of the string as it plays, not from a recording. For guitars, harps, basses and the sounds in between.
- **Piano** (see "Piano and bowed strings details") - a piano, worked out from a model of its strings and hammers, that sounds as real as it can.
- **Bowed strings** (see "Piano and bowed strings details") - a violin, a viola, a cello or a double bass, worked out from a model of a string under a bow, that sounds as real as it can.
- **Tuned percussion** - bars, plates, tubes, kettledrums and steelpans hit with a mallet, worked out from a model in the same way: marimba, xylophone, vibraphone, glockenspiel, celesta, tubular bells, timpani (see "Woodwind, brass and timpani details") and steelpan.
- **Woodwind** (see "Woodwind, brass and timpani details") - a flute, a piccolo, an oboe, a cor anglais, a clarinet, a bass clarinet or a bassoon.
- **Brass** (see "Woodwind, brass and timpani details") - a trumpet, a French horn, a trombone or a tuba.
- **Rave synth** (asked for on 2026-12-24, after research and a plan: `design/RAVE.md`) - the synth sounds of rave records. "This should be aimed at generating "rave stabs" and other similar sounds (hoover?) - don't try and emulate any rave piano effects, just the synth ones, create a plan with what parameters would be tweakable."
  - **The answers of the user to the questions of the plan (2026-12-24).** A chord from one key: "Yes, a chord setting". The sound of a sampler: "Built into the module". The pad: "Filter and pitch bend". After the plan: "Build it in this session".
- **EDM Bass** (asked for on 2026-12-24, after research and a plan: `design/EDM_BASS.md`) - a bass synth for dance music. "Can you do some research on creating an EDM bass module - for creating earth-shattering bass drops, dubstep wobbles and the signature "bounce" bass of EDM styles like hardstyle, hardbass and UK bounce (in particular, it should have a 'donk' preset). If you are happy with your research, proceed otherwise raise an alert and I can answer any questions. Just call the module "EDM Bass" for now - we may need to rename some modules for consistency later."
  - It plays one note at a time. Its sound is two saws, two squares and an FM tone, through a filter and a drive, with a clean sub that goes round both.
  - **Wobbles:** a slow wave opens the filter from its cutoff. One turn takes a number of beats of the song, from 4 beats to 1/8 beat, and it starts again with each note. The rate is a switch, so that a pattern, an automation track and the pad can change it from note to note. The filter is a low-pass, a band-pass or a vowel filter. The wobble can bend the FM tone as well.
  - **Bass drops:** a note starts up to four octaves over its pitch and falls to it over up to 8 seconds. The time can be held in beats.
  - **Bounce basses:** the FM tone with an envelope that bends it more at the start of a note. There is a "Donk" preset, and presets for hardbass, for the organ bass of bounce records, and for the reverse bass and the kick of hardstyle.
  - Twelve presets: Wobble, FM wobble, Growl, Talking, Warp, Sub drop, 808, Donk, Hardbass, Organ bass, Reverse bass, Hard kick.
  - The name is "EDM Bass" for now. The user may rename modules later, so that their names fit each other.
  - **Two octaves under its key (asked for on 2026-12-24, after the user tried it).** "Can you set the EDM Bass module so that C-5 is two octaves below what it is currently?" A key plays the note two octaves under it, so the keys in the middle are bass notes.
  - **More punch for the donk and the hardbass (asked for on 2026-12-24).** "The Donk and hardbass are close, but need to have a punchier sound, if you're able to achieve that?" The two presets start with a hit: a sharp knock of FM, a short fall of the pitch, and a first moment that is louder than the rest of the note. The setting "punch" says how much louder.
  - One key plays a stack: the notes of a chord (single note, octaves, fifth, minor, major, minor 7th, minor 9th, sus4), each as one to four voices that can be out of tune. All the notes of a chord move together. The whole stack goes through one filter and one envelope, as a sampled chord does.
  - Each voice is a saw, a pulse and a sub from one phase. The saw is plain or chopped: the chopped saw is that of the hoover, with two holes in each cycle. A slow wave can move the width of the pulse and of the holes. There is a hiss.
  - A note can start away from its pitch and come to it over a time. After the key is let go the pitch can fall. A glide slides from the note before. With one key at a time, a new note takes the sound of the old one over.
  - A low-pass filter of 24 dB an octave with an envelope that has no attack, and a high-pass filter.
  - **Sampled:** a switch. With it on, the stack is a recording at middle C that other keys play faster or slower. Every time in it changes with the key, and so does its filter. It has the sample rate and the bits that are set, with nothing between the samples.
  - A chorus with a copy for each side that drift opposite ways.
  - **The pad:** up and down is the cutoff. Across is the bend of every note that sounds, with the middle in tune. Both are settings, so they can be automated.
  - It has 34 settings and eight presets: Hoover, Dominator, Mentasm, Minor stab (a new module), Sampled 7th, Lo-fi major, Reese, Fifths. The table of the settings is in the plan.
  - Not built: the piano of rave records, samples of records (an orchestra hit, a choir), a root key other than middle C, time stretch.
- **Drone** (see "Drone details") - a sound that is held for a long time and changes slowly, steered by a place on a map. For dark ambient music and for film music that is to make the listener uneasy.
- **Acid synth** - a bass synth that plays one note at a time through a squelchy filter, loosely after the Roland TB-303 and the ReBirth program that copied it.
- **FM synth** - makes its tone by having one wave bend the pitch of another, very fast (FM synthesis). For electric pianos, bells, hard basses and metallic sounds.
- **AutoNoot** (see "AutoNoot details") - plays a recording of a voice with its notes put on new pitches.
- **VocalNoot** - sings words. The voice is worked out as it plays, as a buzz shaped by a model of the mouth, and is not played from recordings. So the mouth can be moved by hand while a note is held: from throat singing to sung lines of words.
- **UtaNoot** (see "UtaNoot details") - sings words with a recorded voice, from a voice bank made for the UTAU program. It is used in the same way as VocalNoot.
- **Organ** - nine drawbars, a key click and a turning speaker.
- **Chip synth** - the pulse, triangle and noise voices of old computers and games consoles.
- **Noise source** - white noise, pink noise and crackle, with a filter. For sweeps, risers, wind, and for feeding effects.
- **Wavetable synth** - a tone that moves through a table of wave shapes.
- **MIDI out** - sends notes to an external hardware synth (technically a sink for notes, but it behaves like a source in the pattern editor).
- **ZynAddSubFX** - a well-known free synth. It is used through LV2 plugin support, not built in.
- **Looper** - records loops from any sound input while the music plays. See section 11.
- **Clip player** - plays recorded loops and audio clips in time with the song, stretching them to fit the tempo if needed. This is a separate module from the sample player.

Simple synth details:

- Two envelopes, one for the volume and one for the filter, each with attack, decay, sustain and release. In the full view each is drawn as a shape, and the shape is changed by dragging its points. The four knobs of each stay, for typing exact values and for linking to modulators.
- An **octave** setting moves the whole synth up or down by whole octaves.
- A new synth rings on for a moment after a key is let go (a release of about 400 ms), not cut short.
- It comes with a few presets: bass, lead, pad and pluck.
- The drum synth keeps its knobs. It has no drawn envelopes for now.

Plucked string details:

- What can be set: where along the string it is plucked, what plucks it (from the soft pad of a finger to a hard pick), how long it rings, how quickly the brightness dies away, and how stiff the string is. A stiff string sounds more like a piano wire or a metal bar.
- A **body** setting adds the ring of the box the string is fixed to, from none to a large one.
- Letting go of the key damps the string, as a hand would. A switch lets it ring on to its end instead.
- A note that is played harder (the volume column, or how hard a MIDI key is hit) is brighter as well as louder.
- Several notes can ring at once.
- Presets: nylon guitar, steel guitar, harp, bass guitar, harpsichord and koto.

Tuned percussion details:

- A **type** switch chooses the instrument: marimba, xylophone, vibraphone, glockenspiel, celesta, tubular bells, timpani or steelpan. Each type is the set of overtones and the ring time of that instrument. More types can be added later.
- What can be set, for every type: how hard the mallet is (a soft one is dark and round, a hard one is bright and has a click), where the bar is struck, how long it rings, and how much is heard of the tube under the bar.
- The vibraphone has its **motor**: the slow wobble that its turning discs give, with a speed and an amount.
- A switch says what letting go of the key does: the note rings on, or it is damped (the pedal of a vibraphone).
- A note that is played harder is brighter as well as louder.
- A **roll** switch, for every type: each note is struck again and again after its own stroke, at a step that is held in beats. The roll has an envelope of its own (attack, decay, sustain and release, with times of up to 30 seconds): it comes in over the attack, and fades over the release after the end of the note. (Asked for on 2026-12-31: section 19.)

Acid synth details:

- One oscillator, saw or square, into a low-pass filter with a strong resonance. It has the knobs of the original: tuning, cutoff, resonance, envelope amount, decay and accent.
- It plays one note at a time.
- A note in the pattern can be marked to **slide**: the pitch glides to it from the note before, and the note is not struck again.
- A note can be **accented**: it is louder, and the filter opens further and shuts faster. Accents that come close together build on each other, as they do on the original.
- A note can slide and be accented at once.
- Running lines from held chords come from the arpeggiator (see "Arpeggiator details"). It is a module of its own that plays any source. It is not a part of this synth.

FM synth details:

- **Four operators.** Each one is a sine wave with its own pitch (a ratio of the note that is played, or a fixed pitch), its own level and its own envelope. An operator is either heard, or it bends the pitch of another operator.
- An **arrangement** setting chooses how the four are joined, from a list: one chain of four, two pairs, three that bend one, all four heard side by side, and the ones in between. The full view draws the arrangement as boxes and arrows.
- One operator can be fed back into itself, for harsher tones.
- How hard a note is played can change how strongly the operators bend each other, so that harder notes are brighter.
- Several notes can play at once.
- Presets: electric piano, bell, bass, brass and organ.

AutoNoot details (mockups E01 and E02 show it, under the name it had in the draft, "Voice tuner"):

- It plays a longer recording of one voice, or of one instrument that plays one note at a time, with its notes put on new pitches. The file itself is never changed. Chords in a recording are not taken apart.
- **The notes are found.** When a recording is loaded, the module listens through it and finds each note: where it starts and ends, its pitch, and how the pitch moves inside it. Breath and sounds with no pitch (s, t, k) are found too, and are never tuned. A slider says how readily a long sound is split into notes.
- There are two ways to tune it, chosen with a switch:
  - **The notes drawn.** The notes are shapes on a grid of pitch and time, with the pitch line of each drawn through it, and a dashed shape where it was sung. A note is dragged up or down for its pitch and by its ends for its timing. It can be cut in two, joined to the next, silenced, or put back as it was sung.
  - **A pattern.** The recording plays, and each note of the pattern says which pitch the voice has from there on. The words and their timing stay those of the recording. Each track is a voice of its own, so a second track sings the same recording in harmony. The note keys and a MIDI keyboard do the same by hand.
- **Layers.** Whichever way it is tuned, each track after the first adds a layer: the same recording, from the same place, at the pitch of the notes of that track. Keys that are held together do the same. With the notes drawn, the first track has no say, and the layers are added to the voice as it is drawn.
- **Places.** A place can be marked in the recording, at the start of any note. It has a number, which is shown on a flag at the place. The flag can be dragged.
- **Jumps.** An effect of the pattern has the recording go on from a place that was marked, and another from a bar of it. So a phrase can be sung again, left out, or sung in another order. The effect needs no note in its row. All layers go along. Playing from a row after a jump plays what is heard there. A jump keeps its place if another place is marked before it.
- **Where the recording starts**, when a pattern tunes it, is a switch. As it comes, it starts with the pattern, so that playing from any row plays the right place in it. The other way, the first note after a note-off starts it from the top.
- **Where the pattern holds no note**, the voice goes to the nearest note of the key that is in force there. If no key is set, it goes to the nearest note of all twelve. A switch can have it heard as it was sung, or be silent, instead.
- **Put right by itself.** It can move every note towards the nearest note of the key of the song, or the nearest of all twelve if no key is set, by a share from 0 to 100 %.
- How much of the **vibrato**, the slow **drift** and the **slides** between notes is kept can be set for the whole recording, and for one note by itself. With none kept, and no time taken to get to a note, it gives the hard, stepped sound that autotune is known for.
- **Size** makes the throat of the voice smaller or larger, as on VocalNoot. Changing the pitch does not change it, so a voice that is moved up does not sound like a cartoon.
- It follows the tempo of the song, from the tempo the recording was sung at. A switch turns this off.
- A pattern can be made from the notes that were found, to have a synth play along with the voice.

VocalNoot details:

The full design, with its reasons and the brief it started from, is in `VOCAL_SYNTH.md`. Mockups D01 to D04 show it.

- **Slots and text.** The module has 16 slots. Each slot holds a line of text of any length.
- **Lyrics.** "Lyrics" opens a notepad that shows "Slots and words" as one slot to a line. Lyrics are typed or pasted into it, and each line becomes a slot. UtaNoot has the same.
- **Reading.** A slot is read as a sentence first: each word is turned into sounds (phonemes) from a built-in dictionary, or by spelling rules if the dictionary does not have it. So "hello" is read as a word, and its "he" is not said like the word "he". The sounds are put into syllables, each with one vowel, and it is the vowel that is held for the length of a note.
- **The reading is shown** under the text: the syllables, the sounds in each, and the pitch and length each will have.
- Sounds are shown and typed in plain letters ("ee", "oo", "ah", "sh", "ng"), not in a phonetic alphabet. Sounds can be written directly between slashes, `/m ee - k oo/`, for sounds that are not words and for other languages.
- A word that was read wrongly can be **put right**: its sounds are typed, and can be heard. The fix is kept with the project and used wherever the word is written.
- **Marks** give pitch and length to the letters before them, in square brackets: `He[C4:3]llo[E4:1]`. The forms are `[C4:3]` (pitch and length), `[C4]` (pitch), `[:3]` (length) and `[E4-F4:3]` (a slide from one pitch to the other).
- Lengths are in **steps**. The length of a step is a setting of the module, a quarter of a beat as it comes, so slots follow the tempo.
- A piece with no mark has the pitch of the piece before it, and one step for each syllable. A space between words is no gap. A comma or a full stop is a pause of one step. A mark after a space, `[:3]`, makes it a silence of that length, and a mark after a comma or a full stop gives that pause its length.
- **Breaths.** At a comma the singer takes a breath: the pause ends with a breath in, which stops as the next syllable starts. A breath in lasts about a fifth of a second, or as long as the pause if that is shorter. A vowel just before the pause ends with a short breath out. A full stop is a silent pause. In a slot where each note sings a syllable, a comma is a syllable of its own: the note that gets it takes the breath, which starts with the note, and the next note of the track ends it. A breath is shown as `(breath)` and not as a comma: in the Sung column of a pattern, in the numbered syllables of the slot, and in the picture of a line. In a pattern, an effect on a row with no note is also a breath in at that row, and it uses up no syllable. What the track was singing ends at a breath. The setting **Breaths** says how loud all of this is. At nothing there are no breaths: a comma is as silent as a full stop, and is no syllable.
- A mark is meant to cover one syllable. A piece with more syllables shares its length between them. A syllable with more than one mark is sung across those notes.
- **Round brackets** hold what is sung when the key is let go: `Ooh(Aah)` holds "oo" for as long as the key is down, then moves to "ah" and dies away.
- The last piece of a slot is held for as long as the key is, if it has no length or if round brackets follow it. A slot in which every piece has a length plays to its end by itself.
- **Pitched or fixed**, by a switch on the module:
  - **Pitched:** a track of the pattern sings one slot, and the heading of the track shows its text. To start with, track 1 has slot 1 and so on. A track can be given any slot, so two tracks can sing the same slot in harmony. One track can sing several slots: an effect gives it another slot from its row on, until the next such effect or the end of the pattern. A note at the **root note** sings the slot as written. Any other note moves all of it up or down. A slot with no marks is sung at the note that is played.
  - **Fixed:** each slot has a key of its own, from C-4 up (the first key can be changed), and is sung at the pitches written in it. Any track can play any slot.
- A note marked to **slide** carries on with the sound that is held and glides to the new pitch. This is how a held "ooh" is given a tune.
- **A note for each syllable.** A slot can be set so that the pattern has the tune and the slot has only the words: each new note in the track sings the next syllable at the pitch of the note. A note that slides keeps the syllable. A comma is a syllable of its own, for a breath (see "Breaths"). After the last syllable the line starts again or stops, by a switch. A new module starts with every slot set like this, and a button sets all the slots of a module at once. An effect of a note goes to a syllable by its number. A note key pressed in the pattern editor sings the syllable that the Sung column shows for that note. In a slot that is sung as a line, a key pressed where a note slides takes up the line at the syllable that is sung there.
- **The voice** is set by parameters like any other. Each can be turned, typed, written in a pattern, moved by a modulator and put on a controller:

| Group | Settings |
|---|---|
| Who is singing | **Size** (the length of the throat: child to giant), **Effort** (soft and airy, plain, or pressed and buzzy), **Breath** (air in the voice itself), **Breaths** (how loud the breaths between phrases are), **Growl** (a rough second buzz an octave below), **Vibrato** and its speed, **Drift** (keeps a held note from being dead straight), **Glide** |
| The mouth | **Open** (the jaw), **Front** (the tongue), **Round** (the lips), **Nasal**. Each adds to whatever is being sung |
| Overtone | **Overtone** (how strongly the mouth picks out one overtone of the note as a whistle, as in throat singing) and **Harmonic** (which overtone, from the 4th to the 16th) |
| Timing | **Morph** (how long the mouth takes to move from one vowel to the next), **Release** (how long the sound takes to die away when the key is let go), **Consonants** (how strong they are), **Hiss** (how loud the sounds that hiss are, such as "s", "sh" and "ch": it is turned down when they are too sharp), **Step**, **Voices** |

- The full view has a **mouth pad** for Open and Front together: the vowels are marked where they sit, a dot shows where the mouth is now, and the dot can be dragged.
- Harmonic lands on whole overtones and glides from one to the next. The full view draws the overtones of the note with the one that is picked out, and names its note.
- Morph, Release and the root note belong to the module, not to each slot.
- Presets are voices: man, woman, child, whisper, robot, soft choir, and two throat-singing voices (the whistled style and the deep, growled one). The text of the slots is not part of a preset.
- It is a synthetic voice. It can be understood, but it is not meant to pass for a recording of a person.
- English only, to start with.

UtaNoot details:

- It is VocalNoot with a recorded voice in the place of the worked-out one. It shares as much of the code and of the way it is used as it can: the slots and their text, the marks, round brackets, pitched and fixed slots, a note for each syllable, the effects, the Sung column and the reading shown under the text. The aim is that it is simple to use and just works. It does not need every feature that UTAU has.
- **The voice bank.** A voice bank is a folder of short recordings of one singer, with a list that names each piece and says where its consonant ends and its vowel is held. The module is given a bank as a folder or as a zip file, and reads a zip without unpacking it. The file names and the text in a bank can be in Japanese encodings, and are read as they are.
- **The project only names the bank.** Nothing of the bank is copied into the project file, as many banks do not allow their recordings to be passed on. If the bank is not there when the project is opened, the module says so and is silent, and the project opens.
- **The kind of bank is worked out** from the names of its pieces, and the user only types words:
  - A bank of Japanese syllables: kana or Latin letters are typed ("ka ze ga"). Kanji is not read.
  - A bank of English sounds: English words are typed, and are read with the dictionary that VocalNoot has. Each word is built from the pieces that this bank has, whatever alphabet the bank writes its names in. Where a join was not recorded, the nearest pieces are used.
  - Any other bank: the names of its own pieces are typed, with a list to pick from.
- **Singing a note.** The consonant of a piece is played as it was recorded, just before its note, and the vowel is held for as long as the note lasts, at the pitch of the note. Pieces are faded into each other. Size changes the throat without the pitch, as on AutoNoot.
- **Timing.** The vowel of a note lands on its step. The pieces before it start early enough for that, and each starts where the piece before it is due. The pieces after the held sound of a note are over where the note ends, before another note and before a pause, so that the last consonants of a word do not make the next word late. The pitch stays on a note until the next note is due, also while the first pieces of the next note sound. Where a note is too short for all of its pieces, the first part of a piece is left out, and the next note is not made late.
- **Level.** The recordings of one bank can differ ten times in level, and so can two banks. Each piece is brought to one level. A piece with no vowel in it (consonants, a breath) is a quarter as loud as one with a vowel. A setting, "consonants", turns the parts with no pitch up and down.
- **A piece by its name.** A name of the bank between slashes in a line (`/- ka/`) sings that piece, in any kind of bank. The panel lists the names, with a field to find one, and a click puts one into the line.
- A bank with the same pieces sung at several pitches uses the one nearest to each note. A further set in a bank, a soft voice for example, is chosen with a switch.
- **Breaths** work as on VocalNoot. A bank's own recorded breaths are used where it has them, and its breathy endings of vowels for the breath out. For a bank with none, the breath is made, as on VocalNoot.
- The settings of VocalNoot that shape its worked-out voice (the mouth, effort, growl and overtone) have no meaning here and are left out. The others are the same.
- It must work with these two banks, which are free to download: "Teto English" (English sounds) and "Meaty-chan CV+VV" (Japanese syllables, sung at three pitches, with a soft set and breaths).
- **The language of the words.** The panel has a choice of two languages for the Latin letters of the lines, English and Japanese, and no more. It starts as the language of the bank.
  - English with a bank of Japanese syllables: each word is read with the dictionary, as for an English bank, and each of its syllables is one note. The note is sung with the Japanese syllables that are nearest to its sounds, and is held on the one with its vowel: "street" is "su to ri to", held on "ri". A vowel that glides is two vowels ("my" is "ma i"). A consonant with no vowel after it gets one ("u", "o" after "t" and "d", "i" after "ch" and "j"), "n" and "ng" are the "n" by itself, and a sound that Japanese does not have is the nearest that the bank has ("l" is "r", "th" is "s", "v" is "b" where the bank has no "vu"). The syllables are shown under the line. The result is rough: it is English as it is said with the sounds of Japanese.
  - Japanese with a bank of English sounds: syllables are typed in Latin letters ("ka ze ga"), and each is sung with the English sounds that are nearest to it.
  - Kana is always read as Japanese, and a piece by its name between slashes is always that piece.
- A bank that has two names for one Japanese syllable ("ji" and "di", "ra" and "la") has recorded two sounds. Each name is then its own sound: Japanese words use the Japanese one, and English words use the other where it fits.
- A voice bank is not opened in the sample editor, and a saved group does not carry the bank of a module in it: the bank is named again after the group is loaded.

Piano and bowed strings details (asked for on 2026-12-18; both are built):

- Both are worked out as they play, like the plucked string, and are not played from recordings. Both are to **sound as real as possible**. How near they are is measured against recordings of real instruments, by figures, and then by listening.
- **Piano:** strings that a hammer strikes, two or three to a note and a little apart in pitch, a soundboard, dampers, and a pedal that lets all the strings ring. How hard a key is struck changes the tone and not only the loudness.
  - It is a grand piano with 88 keys. A note above or below them is played by the nearest kind of key.
  - What can be set: how hard the felt of the hammers is, how far apart the strings of a key are tuned (**unison**), how far the tuning is stretched (0 is equal temperament, 1 is as a piano is tuned), how long the strings ring, the **pedal** (up or down), how much the other strings sing along while the pedal is down (**resonance**), how much the board rings with the strings (**body**), how loud the knock of the hammers is, how far the low keys are to the left and the high keys to the right (**width**), the volume, how long the overtones of a note ring on after the blow (**sing**: lower is more like a plucked string), and how much of the high tones comes out of the piano (**lid**).
  - The first build of the piano was listened to on 2026-12-18 and sounded too much like a plucked string. A note of a piano does not go dull a moment after the blow: its overtones ring on. "sing" and "lid" were added when that was put right.
  - The pedal is a switch. It is moved like any setting: by a control of the MIDI hardware that has learned it, such as the sustain pedal of a keyboard, or by moves recorded in the controller editor.
  - A key that is struck again while its strings ring is struck on the same strings. The highest keys have no dampers, as on a real piano: they ring on when the key goes up.
  - Up to 32 keys ring at once.
  - It comes with a few presets: concert grand, soft felt, bright, bar room (out of tune), and one for playing with other instruments (no stretch, narrow).
- **Bowed strings:** one module for the violin, the viola, the cello and the double bass, with a switch. Each has its own strings, body and range. A string that a bow grips and lets slip, vibrato, the start of a stroke, slides between notes, and plucked notes.
  - Each instrument has its four strings, tuned as on the real one, its own body and its own level. A note is played on the highest string that is below it. Only a note at the pitch of the lowest string is played on the open string.
  - A note is **bowed** or **plucked** (pizzicato). A bowed note sounds for as long as its key is held, and swells at its start. When the key goes up, the bow stops and the string rings for a moment. A plucked note dies away by itself.
  - A note that is played harder is bowed faster and pressed harder: it is louder and brighter. A value in the volume column for a note that sounds moves its loudness with no new stroke.
  - The finger shakes the pitch (**vibrato**) once a note has sounded for a moment. An open string does not shake.
  - **Slides:** the effect G on a note makes the pitch slide to it from the note before, on the same string and with no new stroke of the bow. With **legato** on, a note that starts while another is held does the same.
  - What can be set: the instrument, bowed or plucked, how hard the bow presses (**pressure**), where it is between the fingerboard and the bridge (**position**), how long a note takes to swell (**attack**), how far and how fast the finger shakes and after how long it starts, legato, how long a slide takes, how uneven the hair of the bow is (**noise**), and the volume.
  - Up to 8 notes sound at once.
  - It comes with a few presets: violin, viola, cello, double bass, plucked violin, plucked double bass, legato cello, at the bridge, and over the fingerboard.
  - **Less even (asked for on 2026-12-21, after it was listened to: it sounded a little synthetic).** A player cannot keep anything quite still, and that is what is heard as real. The speed and the weight of the bow wander a little all the time, the finger does not shake at one fixed speed and depth, the pitch is never dead on, the rosin is heard where the string slips, and no two strokes start the same way. A setting says how much of this there is (**player**): at nothing the module sounds as it did.

Woodwind, brass and timpani details (asked for on 2026-12-21: "a range that would cover a regular orchestra - I'm thinking brass, timpani and woodwind at least"; all three are built):

- With the plucked string (the harp), the tuned percussion, the piano and the bowed strings, they give the instruments of a regular orchestra. All three are worked out as they play, and are not played from recordings.
- **Woodwind** and **brass** are two modules that work the same way. A note is the set of overtones that were measured for the instrument at each loudness. Each instrument has a curve over frequency that stays where it is whatever the note: that is what makes an oboe an oboe at any pitch.
  - Woodwind: flute, piccolo, oboe, cor anglais, clarinet, bass clarinet and bassoon. Brass: trumpet, French horn, trombone and tuba.
  - A note that is played harder is brighter as well as louder. A soft brass note is round and close to a pure tone, and a loud one has the hard edge of brass. A flute has a small range of loudness. A clarinet and the brass have a large one.
  - A clarinet has weak even overtones in its low notes, and not in its high ones.
  - A note sounds for as long as its key is held. A value in the volume column for a note that sounds moves its loudness and its tone with no new start, so a note can swell.
  - The **tongue** starts a note: softly, so that the note swells in, or hard, so that it starts at once with a small push and a puff of air. Each instrument has its own times: an oboe speaks at once and a flute takes longer.
  - The pitch follows the breath a little as a note starts and ends, as it does on the instrument.
  - The noise of the **air** is heard, most of all in a flute.
  - **Vibrato** shakes the pitch and the breath once a note has sounded for a moment.
  - **Slur:** with the slur on, a note that starts while another is held takes it over: the pitch moves to the new note with no new start. The effect G on a note does the same from the note before.
  - **Player**, as for the bowed strings: how much the pitch and the breath wander, and how much each note is different from the last.
  - What can be set: the instrument, the tongue, the brightness, the air, how far and how fast the vibrato shakes and after how long it starts, the slur, how long a slide takes, the player, and the volume.
  - Up to 8 notes sound at once.
  - Each module comes with a preset for each of its instruments, and a few more.
- **Timpani:** a type of the tuned percussion, and not a module of their own (asked for on 2026-12-23: "fold the "timpani" module into the tuned percussion module, it's too similar and should just be a mode on tuned percussion. It's still a little bit too metallic, can you add a bit of sub-bass to the sound?"). A project or a saved group with a Timpani module opens with tuned percussion of the timpani type, set as it was. The "tube" setting is the sub-bass of a kettledrum: a tone an octave under the note, none of it at 0. The four presets of the tuned percussion are the timpani with felt mallets, soft mallets and wooden sticks, and damped by hand. What a kettledrum is: the eight ways the skin of a kettledrum moves that are heard most, each with its own pitch, level and time to die away. The kettle tunes them so that the drum has a pitch: a fifth, an octave and a tenth above the note. Asked for on 2026-12-24: "Try and make the timpani less metallic, also can you bring the sound down an octave and boost the subbass a little more?" So a kettledrum sounds an octave under its key, its overtones die away sooner than its note, and it has more of the sub-bass.
  - Each note is a drum that is tuned to it. A lower drum rings for longer.
  - Where the skin is struck sets how much of each way of moving there is. A player strikes about three quarters of the way out. In the middle there is a dull thump with almost no note.
  - A soft mallet gives a dark sound and a hard one a bright sound. A note that is played harder is brighter as well as louder.
  - A second stroke on a drum that still rings adds to its ring, so notes that follow each other fast make a **roll**. Such a stroke meets the skin a few thousandths of a second late, by chance, as the hands of a player do. Without that, the strokes of a roll would all push the skin on at one pitch and speed, and all stop it at another.
  - When the key goes up, the drum rings on, or a hand stops the skin: a setting chooses.
  - What can be set: the mallet, where the skin is struck, how long it rings, what the key going up does, and the volume.
  - Up to 8 drums ring at once.
- Nobody listened to the three modules yet. Their sound was set by figures from published measurements of the instruments.
- **Not built**, and noted here for later: the percussion of an orchestra that has no pitch (cymbals, bass drum, tam-tam, triangle, snare drum), a section of many string players as one module, and an electric piano of its own (the FM synth plays one).

Drone details (asked for on 2026-12-22: "a drone machine, this should be able to create an interesting, evolving, deep shifting drone sound - the sort of sound typical of dark ambient music or horror film soundtracks. Look at ways of modelling frequency and amplitude modulation, and ways of controlling that beyond just having a row of LFOs with knobs for each thing - suggest some sort of dimensional control. Changes to the drone should be deliberately slow, I'd suggest measuring changes to the sound in beats, and allowing fractional Hz for the LFOs"; built):

- The research, the design and three mockups (F01 to F03) are in `design/DRONE.md`. The user chose on 2026-12-22: "Lets go for F01 with the displays of F03. 2. Agree with those names 3. Up to 4 notes - allow up to 2 octaves variance between the notes 4. Don't need to have specific reverb in the module", and "Please just call it "Drone"".
- **The sound.** A note is eight tones. Each tone is two sines a little apart, so it swells and fades by itself, as often in a second as the two are Hz apart. Under the tones is a low tone, one octave under the note. Over them is a noise of air at the pitches of the tones. Each note has its own filter.
- **The map.** The sound is steered by a place on a map, not by a knob for each moving thing. The map has two directions, and two more are knobs:
  - **Tension**, across the map: which tones a note is made of. From one note in octaves, through fifths, the overtones of the note, a minor chord, a chord with a tritone and a tight swarm, to the tones of a metal bar. More tension also spreads how fast the eight tones swell.
  - **Light**, up the map: from only the low tones behind a closed filter, to all the tones, an open filter and the noise of air.
  - **Unrest**: how much the tones move by themselves. At 0 nothing moves, and the sound is the same a minute later. Higher, the pitch of each tone drifts, its level swells and it moves between left and right, each tone at its own rate.
  - **Grit**: how torn the sound is. The tones bend each other and themselves, and the wave is folded.
- **Home, far and the path.** Home is the place on the map that the user sets. The sound moves by itself round home on a path: still, a circle, a wander with no pattern, or between home and a second place, far. Reach is how far from home it goes. Cycle is how many beats one turn takes.
  - A new Drone has a cycle of 192 beats (asked for on 2026-12-23: "reduce the rate the frequency changes by about half - the default creates a nauseous feeling, it should be more subtle"). It was 96 beats. The tones change pitch when the sound moves across the map, so twice the beats for a turn is half the rate. Measured over eight minutes with the settings of a new Drone at 120 beats a minute: the tones slid by 15 cents a second as a mean and 119 at the most, and now slide by 6 and 51. A Drone that is in a project already keeps the cycle it has.
- **Slow on purpose.** Every time is in beats: the cycle, how long a note takes to come in and to fade out, how long a slide to a new note takes, and Travel. Travel is how many beats the sound takes to get there when a direction is changed while a note sounds. So a step in a pattern or one turn of a knob is a slow move, with no jump.
- **Rates in parts of one Hz.** The two rates are in Hz, from 0.001 Hz: how far apart the two sines of a tone are, and how fast the unrest moves. A knob shows such a rate with three places (0.025 Hz).
- **The endless slide.** With a switch, all the tones slide down or up with no end. A tone that leaves at one end comes back at the other, and it is silent there. The time for one octave is in beats.
- **The same each time.** What moves by itself is worked out from the place in the song where it starts to play, not from chance. A song that is played from the same place sounds the same each time, and the same in a render.
- **A loop holds the drone.** A pattern or a part of the song that loops does not set the sound back: it goes on changing. A note that starts at the pitch of a note that fades out takes it over, so a note that is written once in a pattern that loops is held, with no gap and no second note.
- **Notes.** Up to 4 notes sound at once, and they can be two octaves apart or more: each has its own filter, which follows its pitch. A fifth note takes the voice that was let go longest ago. The effect G on a note slides the pitch from the note before.
- **In the full view:** the map, with home and far to drag, the reach, and the place of the sound now with its trail. The eight tones of each note as they are now: pitch across, level up. A ruler of rates from 0.001 Hz to 100 Hz with the beats at the tempo of the song under it, on which the beat, the motion and the cycle are flags to drag.
- No reverb is in the module: the reverb module is linked after it.
- It comes with 8 presets.
- Nobody listened to it yet. The numbers that say what a place on the map sounds like are starting values. They were set by measurement, not by ear.

Organ details:

- **Nine drawbars**, each a plain tone at its own fixed pitch above or below the note, as on a tonewheel organ. In the full view they are nine sliders side by side.
- A **key click**, and a **percussion** tone that sounds only on the first key of a run.
- A **turning speaker** with a slow and a fast speed, which takes a moment to speed up and slow down. It can be switched off.
- Every key that is held sounds.

Chip synth details:

- A **wave** switch: pulse, triangle or noise. The pulse has a width that can be set, and swept as a note plays.
- **Fast arpeggio:** notes held together are played one after the other, so fast that they are heard as a chord. The speed can be set.
- A pitch slide at the start of a note (for drums and laser sounds), a vibrato, and a simple envelope.
- A switch makes it rough: the volume moves in sixteen coarse steps and nothing is smoothed, as on the machines it copies.

Noise source details:

- A **type** switch: white, pink or crackle. Crackle has a density, from a few clicks to a steady hiss.
- A filter (low, band or high pass, with resonance) and a volume.
- It sounds all the time, or only while a note is held, by a switch. Held, it has an attack and a release.

Wavetable synth details:

- The tone is one turn of a wave, taken from a **table** of wave shapes. A **position** setting moves through the table, and the wave changes smoothly from one shape to the next.
- The position has an envelope of its own, and like any parameter can be moved by a modulator, a pattern or a controller.
- It comes with a set of tables. A table can also be loaded from a sound file that is cut into equal pieces.
- Up to seven copies of the tone can be played slightly out of tune with each other, for width.
- The same filter and the same two envelopes as the simple synth.
- The full view draws the table, with the shape that is playing lit.

- **More drum synths (asked for on 2026-12-24).** "Can you research and suggest other drum synths, there's only one option at the moment, although most drums are likely to be sample-based. I'd be interested in a 'metallic' drum kit, designed to sound like metal being hit. Can you build anything that is obvious." The research and the suggestions are in `design/DRUM_SYNTHS.md`.
  - **Metal drums** is the kit that was built: twelve pieces of metal that are hit, each worked out from a model of how it rings. Its name follows "Drum synth" and may change when the modules are renamed.
  - Which piece a note plays goes by the name of the note, in any octave, as in the drum synth. Each piece stands where the drum stands that does the same work, so a pattern for one kit plays on the other: C the barrel (kick), C sharp the bar (rimshot), D the lid (snare), D sharp the chain (clap), E the can, F, G and A the three pipes (toms), F sharp the tick and A sharp the plate (hats), G sharp the anvil (cowbell), B the sheet.
  - A piece is a set of tones that do not fit each other, each of which rings and dies by itself. Its high tones die sooner than its low ones. A round piece has pairs of tones that beat.
  - Each piece has a pitch, a ring time and a level. The three pipes share theirs, and are a fifth and an octave apart. The tick is the plate held: it has a ring time of its own, and a tick stops a plate that rings.
  - Four settings are for the whole kit: the beater (from a soft mallet to a steel hammer), how dull the metal is, how far a hard hit bends the pitch of a thin piece, and how much the loose parts rattle. The rattle stops at once when a piece moves too little.
  - The chain is many small hits that come more and more slowly. The sheet has a shimmer that comes up after the hit.
  - A hit on a piece that still rings adds to it. A key that is hit harder is louder and brighter. Letting a key go does nothing. A cut, a volume and a pan of a note work as in the drum synth.
  - Six presets: Scrapyard (a new module), Workshop, Shipyard, Tin cans, Bells, Soft mallets.
  - **The three other suggestions (asked for on 2026-12-25).** "build the three suggested drum synths before doing the build/release". Each is a module of its own with one voice: one module is one drum. The note that plays it says how high it is, so one module also plays a row of toms or a bass line. A kit is several of them, each on a track of its own.
    - All three have "pitch" (how far the drum is from the note, in semitones), "bend" (how far over its pitch it starts) and "bend time".
    - **FM drum**: a wave whose pitch falls, a second wave that bends it ("fm", "fm ratio", "fm decay", "fm feedback"), a noise with a level and a decay, and a decay. Six presets: Kick (a new module), Snare, Hat, Tom, Cowbell, Zap.
    - **Electronic drum**: a triangle tone with a level and a decay, a noise through a low-pass filter with a level, a decay and a cutoff, and a click. The bend moves the tone and the filter of the noise together. Six presets: Tom (a new module), Low tom, Snare, Kick, Zap, Rim.
    - **Kick**: a sine that comes down to its tail, which is a note two octaves under the key in a new module. "Decay", "sustain" and "release" shape the tail: with sustain it lasts as long as the note, which makes a bass line of kicks. A click, a drive into a soft ceiling, and a low-pass filter after the drive. Five presets: Round (a new module), Hard, Long, Tight, Gabber.
    - The FM drum and the electronic drum ring for their decay whatever the key does. So does the kick with its sustain at nothing. With sustain up, the part of its tail that the sustain holds ends when its key goes up.
    - A new hit takes over from the one before, which fades out in 4 ms. A cut, a volume and a pan of a note work as in the drum synth.

Drum synth details:

- The clap, the toms (low, middle and high), the rimshot and the cowbell each have a note of their own and a few knobs, like the kick, the snare and the hats.

Beat slicer details:

- The first slice is on C-4, which is the bottom-left note key until the octave is changed. So the note keys play the slices straight away, in the pattern editor and in the sample editor. The note of the first slice can be changed.
- **Play on** (asked for on 2026-12-24) - "I'd like a setting that the sample continues to play after a slice until a new note is pressed, to reduce the amount of silence, unless that's already present and I've missed it, in which case can you review the UX and make it more obvious?" No such setting was there: a slice always stopped at the next marker.
  - The switch "play on" is off in a new beat slicer and in every project saved before it, so they sound as before.
  - With it on, a slice does not stop at the next marker. It plays on through the sample until another note starts, or to the end of the sample.
  - What stops it is what stops a slice already: a new note when "cut" is on, the key when "play" is "while held", and an OFF in the pattern in that case.
  - A slice that is played backwards plays on to the start of the sample. A slice with a repeat plays its times over, and the last time it plays on.

SF2 player details:

- The instruments in a SoundFont file are listed by name, and one is chosen for the module.
- SoundFont files show in the browser, and can be dragged onto the module editor or onto an SF2 player.

Sample player details:

- Loop points, envelopes for volume/pitch/filter, choose which sample plays by note range or velocity, time-stretch and pitch-shift.
- Choke groups: one sample cuts off another (e.g. a closed hi-hat stops an open hi-hat).
- Set how many notes can play at once (voices), and what happens when the limit is reached.
- Guess the root note of a sample, and the tempo of a loop, when it is loaded.

### Sample editor

The sample editor is not a separate workspace. It opens from inside any module that uses samples: the sample player, beat slicer, granular synth, clip player, looper, and user-made native modules that hold samples. It is the same editor everywhere, so it works the same way whichever module opened it.

- Trim, cut, copy, paste, fade in/out, reverse, normalise, change volume.
- A fade has a **length** that can be set: from a few milliseconds, to take the click off the start or the end, up to the whole of what is selected.
- Set loop points, snapping to points where the wave crosses zero (to avoid clicks), with an optional crossfade at the loop.
- Add slice markers (for the beat slicer), placed by hand or found automatically from the drum hits.
- A **sensitivity** slider sets how many hits are found, from only the loudest to every small one. The markers move as it is dragged.
- **Slices can be selected.** A click on a slice (the stretch between two markers) selects it. Shift and a click selects a run of slices. Ctrl and a click adds one or takes one away.
- With slices selected, fade in, fade out, reverse, normalise and change volume work on **each selected slice by itself**: every slice gets its own fade, is turned round in its own place, and is brought up to full level on its own. The markers stay where they are.
- In the sample editor of a beat slicer, the note keys play the slices just as a pattern would. The flag of each marker shows the note that plays its slice as well as its number, and a slice lights up while it plays.
- Record straight into a sample slot.
- Change sample rate or bit depth.
- **Reset** puts the sound of a sample back as it was when it was loaded, in one step that can be undone. Slice markers and loop points are kept, so a loop does not have to be sliced again.
- Every edit can be undone. The original file on disk is never changed unless you choose to save over it.

### Effects

- Echo / delay, with characters that can be switched on (see "Delay details")
- Reverb, with a choice of types (see "Reverb details")
- Distortion
- **Lo-fi** (asked for on 2026-12-30: "a lo-fi degradation effect module, this will simulate tape degragation, but investigate other settings that might be applied, it should be fairly tunable") - makes a sound worse as old machines do. 18 settings in four groups (tape speed, tape, noise, digital), and 8 presets.
- **Waveshaper** (asked for on 2026-12-30) - bends the wave of a sound along a curve. Five curves: soft, fold, rectify, harmonic, dead zone. Drive, type, shape (the thing that belongs to the type), bias, high cut, mix and volume.
- **Fuzz** - a thick, sustaining fuzz, loosely after guitar pedals such as the Big Muff. Sustain, tone (with the scooped middle such pedals have) and volume. A module of its own, not a setting of the distortion.
- **Overdrive** - the soft, uneven clipping of a valve amplifier pushed hard, which answers to how hard it is played. Turned up, it moves towards the sound of a Tube Screamer: less bass going in, a bump in the middle. Drive, tone and level. A module of its own as well.
- **Feedbacker** (asked for on 2026-12-23, after research and a design: `design/FEEDBACK.md`) - the feedback of a guitar amplifier that is turned up loud. "This won't literally feed the sound back, but will be designed to mimic feedback from an amp".
  - It does not feed its output back. It listens for the strongest tones of what comes in. A tone of its own rings at an overtone of each: the feedback tone. That tone is made from the input, so it moves when the note moves: vibrato and bends are in it.
  - **The answers of the user to the five questions of the design (2026-12-23).** The name is "Feedbacker". "Likely, this will get a complex signal as input, not a single line": so up to three tones ring at once, and a chord gives a chord of feedback. It has no note input. The input goes through the tube stage too ("Have it go through the tube stage"). "There should be a dampening setting that is set half-way by the default, which if set to zero would cause it to go on forever."
  - **The warmer sound of a tube amp.** The input and the feedback tone go through one tube stage together. A setting **drive** pushes them into it. A setting **warmth** makes its curve lean (this adds the octave of a tone), lets it give way under a loud sound and come back (sag), takes the top off the sound and lifts its body. The stage adds no harsh, fizzy overtones (see below).
  - **A pleasant tail.** When the input has stopped, the feedback tone dies away evenly, by the same number of dB in each second. A setting **damping** says how fast: at 50 %, where a new Feedbacker has it, it is gone in about three seconds, and at 100 % in a third of a second. At 0 % it does not die away: the tone goes on for ever, until a new sound comes in or a setting is changed.
  - **A limit.** The feedback tone holds at one level, however loud or quiet the input is. Each tone has a soft limit of its own in its loop, so one tone does not push the others out.
  - **Riding.** A **pad** has a dot for two settings. Across the pad is **ride**: from the input alone (left) to the feedback tone alone (right), as loud in the middle as at the ends. Up the pad is **feedback**: how strong the feedback is. Under 50 % a tone is only held for longer. Over 50 % the feedback tone holds itself. Each of the two also has a knob, so the MIDI hardware can learn it, a modulator can move it and it can have an automation track. The feedback goes on ringing while "ride" keeps it out of what is heard.
  - A button **Swell** is held. While it is held, the feedback is strong whatever "feedback" says, and it does not die away. It is a setting of its own and does not move the pad.
  - **The frequencies that are most prominent.** A setting **voice** is the frequency that the feedback likes best, and **width** says how far from there a tone still rings. A setting **overtone** says which overtone of a tone rings: "auto" (the one nearest to the voice), the note, its octave, the octave and a fifth, two octaves, or two octaves and a third. It comes with presets that are mostly a voice: nine of them.
  - A setting **onset** says how long the feedback takes to come. A short noise starts nothing. A setting **wakes at** says how loud the input must be for feedback to start. A setting **tones** says how many tones ring at once: 1, 2 or 3.
  - A meter shows how loud the feedback tone is, also while it is not heard.
- Multi-band EQ / compressor (see "Equaliser and compressor details")
- **Ring modulator** - multiplies the sound by a second wave (the carrier), for bell-like and metallic tones, or a tremolo when the carrier is slow. The carrier is a wave inside the module (sine, triangle or square, set in Hz or as a note), or whatever is linked to its **carrier** input. Has a mix control.
- **Vocoder** - makes one sound speak with the voice of another. It has two inputs, **voice** and **carrier**, each with its name on the box, and one output. It cuts both sounds into bands (4 to 40) and lets each band of the carrier through as loud as the voice is in that band. It has a formant shift, a freeze, a gate, a hiss for the s and the t of the voice, and a wave inside that is the carrier while nothing is linked to the carrier input. Design: `design/VOCODER.md`.
- Filter (low/high/band pass) with resonance
- **Notch filter** (asked for on 2026-12-30) - takes a narrow band out of a sound. Frequency, width in octaves, cut in dB, up to 8 notches at the overtones of the first, a spread between the two sides, and mix.
- Chorus / flanger / phaser
- **Stereo spread** - makes a sound wider, also a sound that is the same on both sides (asked for on 2026-12-30: item 1 of the second block of that day). "spread" adds a difference between the sides that is made from the sound: a smeared copy ("diffuse"), a late copy ("delay"), a late copy at a higher pitch ("detune"), or a late right side ("Haas"). "width" is for the difference that the sound has already. "mono below" keeps the bass in the middle, and "side high gain" lifts the highs of the difference.
- Gate (the full version, with more controls than the simple gate found on every link, section 6)
- Limiter
- Bit crusher
- Stereo width / pan
- **Pitch shifter** - moves the pitch of what comes in, up or down by as much as two octaves, in semitones and cents. The amount can be swept smoothly while sound is playing (by hand, from a pattern, by a modulator or a controller) with no clicks. Has a mix control, so the shifted sound can sit beside the original as a harmony.
- Arpeggiator and chord generator (note effects: they change notes, not sound)
- Simple mixer / splitter (combine or split signals inside groups)
- **Routing matrix** - several inputs, several outputs, and a grid of levels in between. Used to send any sound to any effect chain on the fly. See section 11.
- **Beat repeat / stutter** - grabs a short piece of the incoming sound and repeats it in time with the beat. A classic live effect.
  - **It has a button that is held, not a switch (asked for on 2026-12-23: "when it's pressed the repeats happen, then when it's depressed the repeats stop").** The repeats run for as long as the button in its panel is pressed, and stop when it is let go. A right-click on the button has the menu of a knob, so the MIDI hardware can learn it. The setting behind the button is still off or on: a button of the controller editor, a pad of the hardware, a column of a pattern and an automation track set it as before.
  - **Every button that is held stays on for as long as it is pressed, and a click with Shift keeps it down (asked for on 2026-12-24: "The "Cut/fx" button on the effects loop releases after a few seconds even when pressed, it should stay as long as it's been pressed, can you also add a shift-click option that will just keep it down even after the mouse is released, apply that to the button concept as a whole, it should be something that other modules can use").** The fault: the button let go after 0.8 seconds, or when the mouse moved a little. A button is now on until the button of the mouse is let go, wherever the pointer is then. A click with Shift leaves it on, and the next click lets it go. This is one piece of code for every button that is held: the button of the beat repeat, "cut/fx" of the effects loop, "swell" of the Feedbacker, and a button of the controller editor that is set to hold. A module gets it by giving a setting the part "hold". Keeping a button down is one step to undo, and letting it go is the next.
- **Tape stop / slow down** - the sound slows to a stop, like turning off a turntable.
- **Glitch** - keeps the last few beats of incoming sound in a buffer and, at random, plays small pieces of it back in the wrong order in place of the live sound.
- **Effects loop** (asked for on 2026-12-23) - sends a sound out through other modules and mixes what comes back with it. It is a tool for the stage, as the effects sends of a DJ mixer are.
  - It has three inputs: **in a**, **in b** and **return**. It has two outputs: **out** and **send**. A link from **send** goes to the first effect, and a link from the last effect comes back to **return**.
  - **Its box in the graph says which port is which** (asked for on 2026-12-23, after the first try: "I'm finding it hard to work out which input/output is which"). The letters "A" and "B" are beside its two inputs on the left edge. The send and the return are next to each other under the bottom edge, with "FX" between them and two arrows: the arrow at the send points away from the box, and the arrow at the return points to it. The links of the two go downwards from the box.
  - **A link from an effect of the loop goes to the return** wherever on the box of the loop it is let go: on the box, on input A or on input B. Nothing else can take it. A link from any other module goes to the input it is let go on.
  - A **pad** has a dot for two settings. Across the pad, the sound fades from input A (left) to input B (right). With only one input linked, this is the volume of that input: input A is at full volume at the left. Up the pad, the output fades from the dry sound (bottom) to what comes back at the return (top).
  - Each of the two settings also has a **knob**, so the MIDI hardware can learn it, a modulator can move it, and it can have an automation track.
  - A button **Cut/fx** is held. While it is held, the input is cut: nothing new goes to the send, and the output is only what comes back. So an echo or a reverb rings out alone. When the button is let go, the sound is again as the pad says.
  - The button is a setting of its own. It does not move the two settings of the pad. The pad can be moved while the button is held, and that is heard when the button is let go.
  - A new effects loop passes input A through dry: the dot is at the bottom left.
  - What is sent out is the mix of the two inputs. The fade from dry to wet does not change it.
  - The two inputs are as loud together in the middle of the pad as one of them is at its end (each is 3 dB down there). The fade from dry to wet is a straight one, as the mix of the reverb and of the delay is.
  - The sound that comes back is one chunk of 64 frames late (1.3 ms at 48 kHz). The module holds its dry sound back by the same time, and by more where an effect in the loop is late itself, so the dry sound and the sound of the effects are in step. The program lines every other sound up with the output, as it does for any late module (section 6).
  - A move of the pad and a press of the button fade over a few milliseconds, so they do not click.

Fuzz, overdrive and the tube stage of the Feedbacker must not add the harsh, fizzy overtones that simple digital clipping gives (aliasing).

Arpeggiator details:

- The arpeggiator and the chord generator are **note effects**: modules that take notes in and send other notes out along a note link (section 6). So one arpeggiator can play any source, a plugin or a hardware synth, and more than one at once.
- The arpeggiator turns the notes that are held into a run of single notes. What can be set: the order (up, down, up and down, as played, random), the speed (in notes, in time with the song), how many octaves it runs over, how long each note lasts, and **hold**, which keeps it running after the keys are let go.
- A right click on a source offers "Add an arpeggiator". It makes a new arpeggiator that is already linked to play that source.
- **Bouncing ball** (asked for on 2026-12-24, after research and a plan: `design/BOUNCING_BALL.md`) - a third note effect. "This will repeat the note with a bouncing ball rythm, loosely based on the effect made famous by the Aphex Twin track "Bucephalus Bouncing Ball", it should include a loop mode, whereby after reaching a certain limit, the effect is reversed until an OFF is received." The answer of the user after the plan: "Build it in this session".
  - A key that goes down plays its note at once, and again after each gap. Each gap is the one before, times the setting "bounce" (0.3 to 0.98, 0.75 in a new one). The first gap is a setting, and a new module holds it in beats: one beat.
  - **The limit** is the setting "shortest gap". A gap that would be shorter is not played, and the ball rests.
  - **The loop** is a switch. With it on, the ball goes back at the limit: each gap is longer than the one before, as far as the first gap. Then the gaps get shorter again. This goes on until the key is let go, or an OFF comes in the pattern.
  - "fade" makes the hits quieter as the gaps get shorter, and louder again on the way back. "length" is how long each note lasts, as a part of its gap.
  - Each key has a ball of its own. Eight balls can bounce at once. A key that is let go stops its ball and the note that sounds.
  - Not built: a change of pitch with each hit, a roll at the shortest gap, chance.
- The random order makes the same choices in every pass of a render (section 13).

Reverb details:

- One reverb module with a **type** switch. Each type is its own kind of space:

| Type | What it sounds like |
|---|---|
| **Room** | A small space. Short, with strong first reflections |
| **Chamber** | A medium space. Dense and warm, quick to build |
| **Hall** | A large space. Slow to build, long to die away |
| **Plate** | A metal plate. Dense at once, bright and smooth, with no first reflections |
| **Spring** | A spring tank. Narrow in tone, with the "drip" of a spring |
| **Cloud** | A huge, slow, smeared wash with a lot of movement in it |
| **Shimmer** | The tail is fed back an octave higher, so it climbs as it rings |
| **Bloom** | The tail swells up after the note, then dies away |
| **Dungeon** | A dark space. The level hardly falls: the top of the tail dies away, lower and lower. The sub-bass swells a little after the sound |
| **Cavern** | Twice as big as the biggest hall. Its echoes wander from side to side. The sub-bass swells a lot after the sound |

- Every type has the same main controls: size, decay time, pre-delay, damping of the highs, low cut, movement, width and mix.
- One more control, **character**, does the thing that belongs to the type: the drip of the spring, how much of the shimmer is fed back, how long the bloom takes to swell, how smeared the cloud is, how much the sub-bass of the dungeon and of the cavern swells, and for the others how strong the first reflections are.
- Changing the type while sound is playing fades from one to the other, with no click.
- Room, chamber, hall, plate and spring are well-known designs. Cloud, shimmer and bloom follow modern ambient reverb pedals, whose workings are not published: they start as best guesses and are tuned by ear.

Delay details:

- One delay module. On top of the plain echo (time, feedback, high cut, ping-pong, mix) it has **characters** that are switched on one by one. More than one can be on at once: a ducked tape delay, a reversed dub delay.
- **Tape** - wears the sound the way tape does: the highs go dull, loud parts are squashed, and the pitch wobbles a little. An amount of wear for each echo, and an amount of wobble.
- **Digital** - breaks the sound up the way a failing digital machine does: fewer bits, a lower sample rate, and small pieces that stutter, drop out or swap places. An amount of glitch for each echo.
- **Dub** - each echo is duller than the last (a low-pass filter that closes a little further each time) and wetter (a little more reverb each time). An amount for each of the two.
- Tape, digital and dub work inside the loop of the echo, so they add up: the second echo has more of it than the first, the third more again, until the sound has worn away.
- **Duck** - turns the echoes down while sound is going in, and lets them come up in the gaps. It listens to the delay's own input, or to the **key** input when something is linked to it (section 6). Amount and release time.
- **Reverse** - plays each echo backwards. A slider fades between forwards and backwards, so both can be heard at once.
- Switching a character on or off while sound is playing never clicks.

Equaliser and compressor details:

- The equaliser has **twelve bands**: a low shelf, ten bands in between, and a high shelf. (It had six until 2026-12-31: section 19.)
- In its full view each band is an upright slider for its boost or cut, side by side in order of frequency, like a graphic equaliser. Under each slider is the frequency of the band, which can be changed, and for the ten middle bands how wide the band is.
- The curve that the bands add up to is drawn behind the sliders. A double click on a slider puts its band back to flat.
- The compressor has a **key** input for side-chain compression (section 6): with its switch set to the key input, it is the sound there that turns the compressor's own sound down.
- The compressor shows how much it is turning the sound down at each moment.

Glitch details:

- **Buffer length** can be set: how far back it can reach for pieces.
- **Piece size** can be set: how long each moved piece is.
- **Chance** can be set: how likely each piece is to be glitched. At 0% the sound passes through untouched. At 100% every piece is moved.
- Buffer length and piece size can be in beats or in milliseconds, like any time-based parameter (section 5). In beats, the pieces line up with the song clock, so the glitches stay in time.
- Each join has a very short fade, so it never clicks.
- Chance, like any parameter, can be tagged for the controller editor, moved by a modulator or written in a pattern, so the glitching can be brought in and out live.
- It is different from beat repeat: beat repeat plays the newest piece again and again in time, glitch moves pieces around at random.

### Sinks (outputs)

- **Sound card output.** Each sound card has its own output sink that can be added. A sound card with several outputs can be used for a separate headphone mix.
- **Output to file** (.wav, .flac, .ogg) - for recording live sessions. Can be started and stopped while playing.
- **Visualisers** - level meter, waveform (scope), spectrum, loudness meter (how loud the final mix is, for matching streaming services), clip warning, stereo/phase view.
- **Visualizers as modules** (asked for on 2026-12-30: "Create a new class of modules (with tab in "add module") - visualizers [...] These modules will essentially be pass-through effects with a window displaying the visualizer instead of the usual knobs - you should be able to scale the size of these by dragging.")
  - A visualizer draws the sound that goes through it, and passes the sound on as it came in.
  - Six of them. Four are tools: oscilloscope, spectrum, spectrogram, stereo scope. Two are pictures to look at: sunburst and ridges.
  - The box of a visualizer has its picture in the place of knobs. The bottom right corner of the box is dragged to make it larger or smaller. The project keeps the size.
  - The list "Add module" has a page "Visualizers".
  - The level meter and the loudness meter of the line above are in the mixer view, and are no modules.
- **Sample recorder** - records what comes into it straight into a sample slot of another module.
  - It has one switch, off and on, and a sample slot that it is told to record into: any slot of the sample player, the clip player, the beat slicer, the granular synth, the wavetable synth or AutoNoot. The long file player, the SoundFont player and UtaNoot do not take recordings: what they play is a file. The looper does not either: it fills its slots itself.
  - When the switch goes on it starts to record its input. When the switch goes off, the sample in the slot is replaced by what was recorded, in one step that can be undone. Each recording replaces the last.
  - The switch is a setting like any other: it can be flicked by hand on the box or in the panel, written in a pattern column, moved by a modulator or put on a controller. From a pattern column it is exact to the row.
  - A recording is at most 2 minutes long. One that reaches that length is kept as if the switch had gone off.
  - It works with the stage lock on.
- Send audio to other programs (through JACK / PipeWire, see section 14).

Note: "render the whole song to a file" is a separate feature (see section 13). The file sink is for recording what you hear live.

### Modulators (things that move parameters automatically)

- A modulator can be linked to **any** parameter on any module.
- One modulator can move many parameters at once. They all move together.
- Each link from a modulator to a parameter has its own **base value, range (min/max), multiplier and curve**, so the same LFO can move one thing a lot and another thing a little.
- A modulator's own settings (e.g. LFO speed) can be drawn by hand as a line in its pattern, like automation in other DAWs. These **modulator patterns live on the modulator's own lane** in the song editor.
- A link from a modulator works **from the moment it is made**. The parameter starts to move at once, whether the song is playing or stopped, and whatever else is soloed. The project never has to be stopped, saved or opened again for a link to take effect.

How a modulator is linked must be easy to find without reading anything:

- A modulator that moves nothing yet says so on its box, and says what to do: drag from its port onto a knob.
- While a link is being dragged from a modulator, every knob it can be dropped on lights up. Holding it over a module shows a list of all that module's parameters, so one that has no knob on the small view can be chosen as well.
- A right click on any parameter lists the modulators in the project, and also offers "add an LFO here", which makes a new LFO already linked to that parameter.
- The side panel of a modulator lists everything it moves, with the range of each, and has a way to add another. Choosing a line shows the parameter it moves.
- The box of an LFO shows its wave moving, so it is clear at a glance what it is doing and how fast.
- Pointing at a parameter that is being moved says which modulator is moving it.

Types of modulator:

- **LFO** - repeating wave (sine, triangle, saw, square, pulse, random), can sync to the song tempo. The pulse has a **width**: how much of each turn it spends at the top, from a short blip to nearly all of the turn. The **random** shape is a new value by chance each turn. A **smooth** setting says how much of each turn is spent gliding to the new value: at nothing, it jumps.
- **Envelope follower** - follows the sound of another module. It can read the sound in three ways: its **peaks**, its **RMS** (how loud it is over a moment), or its **strongest tone** (the loudest frequency between a low and a high limit that can be set: low tones put the value at the bottom, high tones at the top). An **inverse** switch turns it upside down.
- **Gate** - on/off depending on whether another module is louder than a set level.
- **ADSR envelope** - a shape (attack, decay, sustain, release) started by notes. The notes are those of another module, of a group, or of a pattern of its own. An **inverse** switch turns it upside down, so that a knob stays where it is set and goes down with each note. Example: the notes of a synth start an inverse envelope, which moves the cutoff of a low-pass filter on the drums. The drums then duck under the synth. A switch **fixed release** gives every note the same length: with it on, the envelope takes no note-off, and its release starts a set time after the start of each note. A knob beside the switch sets that time, from 0 to 1000 ms. The knob is grey while the switch is off.
- **Step sequencer** - a row of values that steps along with the beat.
- **Drawn curve** - just a line you draw, looped or across the song.
- **MIDI CC** - turns a knob on a MIDI device into a value that can be wired up in the module editor. (MIDI learn on a controller does the same thing from the controller editor.)
- **Maths** - combine two modulator values (add, multiply, smallest, largest).
- **Note to value** - turns the pitch or velocity of incoming notes into a value (e.g. higher notes open the filter more).

There is no Random modulator of its own: it is the random shape of the LFO. A project that has a Random modulator from before is opened with an LFO in its place, set the same and with its links kept.

---

## 8. Pattern editor

Tracker-style view: time runs from top to bottom, and each column is a note or command.

### Basics

- Edit one pattern at a time.
- Default length is 4 bars, but can be made longer.
- Each pattern has its own **time signature**. It defaults to the last one used on that module, or the last one used anywhere if the module has none yet.
- **Rows per beat** (the detail, or "fidelity") is set per pattern, and is the same for every track in the pattern.
  - It can go from very coarse (e.g. one row per 4 beats, handy for writing long chords) up to 16 rows per beat.
  - Any whole number is allowed, not just 1, 2, 4, 8 and 16. For example 3 for triplets, 5 for quintuplets, 6, 7 or 12.
  - Making it finer: notes keep their timing and empty rows appear between them.
  - Making it coarser: if any notes would be lost or moved, show a warning first.
  - To play two different rhythms at once (e.g. 3 against 4), put each rhythm in its own pattern (see section 10, "Polyrhythm").
  - In the panel of the pattern, the two buttons beside this number **halve** it and **double** it (`/2` and `*2`). Those are the changes that keep every note on a row, where one more or one less does not for a pattern with notes in it. Any other number is typed.
- **Every number in the panel of the pattern can be typed.** A click on the number makes it a field. The buttons beside each number take the step that is wanted most often:
  - the length goes to the next whole bar, and inside the first bar to the next whole beat (with Shift, by a row),
  - the rows to the beat are halved and doubled,
  - the beats in a bar, the tracks and the effect columns go by one,
  - the note that a beat is goes through 1, 2, 4, 8 and 16,
  - the swing goes by 4 %, which lands on the 66 % of triplets (with Shift, by 1 %).
- A pattern can have a speed ratio, so it fits a different number of beats into the same time (see section 10, "Polyrhythm").

### Columns

Each track in a pattern can show:

- Note (several note columns per track, for chords)
- Note-off and note-cut, to end a note at an exact row
- Instrument / sample number
- Volume, as two digits from 00 to FF (to 7F before 2026-12-27)
- Pan
- Delay (nudge a note slightly late)
- Fine tune (in cents), to bend a single note slightly without changing the tuning (see section 12, "Tuning")
- One to four effect / command columns (e.g. slide, vibrato, retrigger, cut). A pattern starts with one. "FX columns" in the panel of the pattern adds one and takes one away, for all its tracks, and there is always at least one. Each column of a row holds one effect, so one note can have several effects at once. The effects in a column that is taken away are lost (the step can be undone).
- **Letter columns** for any module setting, so that it is automated from the pattern (asked for on 2026-12-27: section 19 has the words). They take the place of the parameter columns, which a pattern had before:
  - The project has 26 letters, A to Z. A letter moves any number of settings of any modules. A pattern has a column for a letter or not. The columns stand after the tracks, in the order of the alphabet. A cell holds two digits, 00 to FF.
  - Each setting of a letter has a minimum (where 00 puts it), a maximum (where FF puts it), a curve and an inverse switch (00 then gives the maximum). A setting with positions (a switch, a button, the type of a reverb) has a table that gives each position its values, and one position is the default for every value that the table does not hold.
  - A setting is given to a letter in the menu of its knob. A click with Shift clears the letter first. A letter is edited on the tab "Letters": its name, its settings, a slider to try it, and its order of owners.
  - Each letter has an order of the owners of patterns. While two patterns with a column of the letter play, the owner that is higher has the letter. The column of the other is grey and names the higher owner.
  - An automation track of the song always has its setting before a letter (section 10). In Song mode a column is grey where automation tracks have all the settings of its letter.
  - When play starts or jumps, the settings that letters moved go back to their knobs, and each playing pattern gives its last value above that place.
  - A project from before the letters gets a letter for each setting that had a parameter column. With more than 26 such settings, the other columns stay as they were.
  - The design, the corner cases and what the build decided are in [design/LETTERS.md](design/LETTERS.md).
- **Chance** column: the note only plays some of the time (e.g. 50%). Good for drums that never sound quite the same twice.
- **Condition** column: the note only plays on some loops (e.g. every 2nd time round, only the first time, only when a "fill" button is held). Very useful live.
- **Sung** column, in a track of a VocalNoot (section 7): shows, dimmed, the syllable that is sung on each row. It is filled in by the program and is not typed.

Columns can be hidden to keep things simple, and shown when needed.

A button beside the heading of the last track adds one more track. It is always in view.

Choosing an effect:

- A right click on an effect column, or a key, opens a list of the effects that can go there: first the ones that work with every module (such as delay, cut and stutter), then the ones the module of the track adds (for the beat slicer: repeat, reverse and offset).
  - **What an effect does is readable in the list (asked for on 2026-12-24).** "Can you look at the usage wording on the Retrigger effect, as it wraps round and is unreadable." What is said about an effect goes beside its name if it fits there. If it does not fit, it goes under the name, over as many lines as it takes, inside the box of the list.
- Each line says what the effect does and what its number means. Choosing one writes its letter and leaves the cursor on the number.
- Every module, built in or user-made, lists the effects it understands. This list and the help area (section 3) are both made from that.

### Effects

(Reworked on 2026-12-21, see section 19.)

- **One place says what the effects are.** An effect that more than one module has is written down once, in the module interface: its letter, its name, what its number means, and what a module must have for it to make sense. A module names the ones it understands and adds its own. So a letter means the same thing wherever it works: `G` is a slide on every module that slides.
- **The program does four of them itself, for every module:**
  - **Delay** (`Q`): the row is played late, by so many 256ths of a row. This is for a note, and for a **note-off** or a note-cut as well: the note before ends that much later.
  - **Cut** (`C`): the note is cut so many 256ths of a row after its row starts.
  - **Retrigger** (`S`, which was called stutter): the note is played again and again, evenly through its row. The second digit says how many times it sounds in the row (2 to F, and 0 for 16). The first digit says what happens to its volume each time, as in Impulse Tracker: 0 and 8 nothing, 1 to 5 softer by 1, 2, 4, 8 and 16 of 64, 6 two thirds, 7 half, 9 to D louder by 1, 2, 4, 8 and 16 of 64, E one and a half times, F twice. **Each time the note is played again, the other effects of its row are sent again with it**, so a slide, an accent or a slot goes with every one of them.
  - **Set panning** (`X`): the note is put between left and right, from 00 (left) through 80 (the middle) to FF (right). It does what the pan column does, with the numbers of Impulse Tracker.
- **Checks:**
  - The list of a track offers only what the module of the track understands, and a letter that it does not understand is not taken when it is typed: the status line says so.
  - An effect that is in a cell and means nothing there (it was pasted from another module, or the module was changed) is drawn struck through, and does nothing.
  - An effect that works on samples, such as the offset, is only in the list of a module that plays samples.
  - A test holds every module to this: no letter twice in one module, no letter of a module that is one of the program's four, and a shared letter only with its shared meaning.
- **Against the effect commands of Impulse Tracker** (the "IT Effect Commands" of the OpenMPT manual). Not all of them are wanted. This is what was decided for each:

| Impulse Tracker | Here |
|---|---|
| `Qxy` retrigger | **Now:** retrigger (`S`), with the same changes of volume. A row has no ticks here, so the second digit counts the times in the row. |
| `Xxx` set panning, `S8x` | **Now:** set panning (`X`). |
| `SDx` note delay | There: delay (`Q`) and the delay column, in 256ths of a row. |
| `SCx` note cut | There: cut (`C`), in 256ths of a row. |
| `Gxx` tone portamento | There: slide (`G`) on the acid synth, the bowed strings, the woodwind, the brass, the Drone, VocalNoot, UtaNoot and AutoNoot. **Earmarked** for the other synths. |
| `Oxx` sample offset | There on the beat slicer and the clip player (`O`, as a share of the sound: 80 is half way). **Earmarked** for the sample player. Only for modules that play samples. |
| `S9F` play backward | There on the beat slicer: reverse (`R`). **Earmarked** for the sample player. |
| `Dxy` volume slide | **Earmarked:** the program can do it for every module that takes the volume of a note that sounds. |
| `Pxy` panning slide | **Earmarked**, with the volume slide. |
| `Exx`, `Fxx` portamento down and up | **Earmarked** for the synths. A module has to bend a note that sounds. |
| `Hxy` vibrato, `Uxy` fine vibrato | **Earmarked** for the synths. The voices, the bowed strings, the woodwind and the brass have a vibrato of their own. |
| `Rxy` tremolo | **Earmarked**, after the volume slide. |
| `Ixy` tremor | Not wanted: retrigger and cut do it. |
| `Jxy` arpeggio | Not wanted: the arpeggiator module does it. |
| `Kxy`, `Lxy` two effects in one | Not wanted: a row has up to four effect columns. |
| `Axx` speed, `Txx` tempo | Not wanted: the tempo and its changes are in the song editor, and the rows to the beat belong to the pattern. |
| `Bxx`, `Cxx`, `SBx` jumps, breaks and loops of patterns | Not wanted: the song editor and the launcher place the patterns. |
| `S6x`, `SEx` pattern delay | Not wanted: a row has no ticks. |
| `Mxx`, `Nxy`, `Vxx`, `Wxy` channel and global volume | Not wanted: a letter column moves the volume of a module or of the output. |
| `Yxy` panbrello, `S3x` to `S5x` wave shapes | Not wanted for now. |
| `S1x`, `S2x`, `S7x`, `S9x` (but for `S9F`), `SAx` | Not wanted: they are about how Impulse Tracker plays samples. |
| `SFx`, `Zxx`, `\xx` MIDI macros | Not wanted: letter columns do this. |

### Editing

- Play notes from the computer keyboard (piano-style layout) and from a MIDI keyboard.
- The note keys make a sound only while the cursor is on a note. In a column that is typed into with letters and numbers (volume, pan, delay, effect, chance, condition, parameter columns) they type and are silent.
- Record notes live while the pattern plays (see "Recording notes" below, and section 11 for takes and capture).
- **Insert** puts an empty row into the track at the cursor, and what is below moves down. **Delete** is its pair: it takes the row at the cursor out, and what is below moves up.
- The **full stop** key (`.`) empties the cell at the cursor and moves nothing. With cells selected, the full stop and Delete both empty the selection.
- The mute, solo and bypass keys of the module editor work here on the module of the track at the cursor. The heading of the track shows when its module is muted or soloed.
- Select, copy, cut, paste, and "paste mix" (paste without overwriting).
- **A drag up or down on a number changes the number.** This is for the volume of a cell and for the number of an effect that is in a cell: the pointer is pressed on it and moved up for more and down for less, and the whole drag is one step to undo. A volume cell with a note and no volume starts from full. A drag that starts on a note, or anywhere else, selects as before.
- While a selection is dragged with the mouse, the pattern stays still under the pointer, so that a few rows can be picked exactly. It scrolls only when the pointer is held at the top or the bottom edge of the view, and then slowly: a few rows a second at the edge, and faster the further past the edge the pointer is.
- Transpose a selection up or down.
- Fill / interpolate values between two rows (e.g. a volume fade).
- Change the speed of a selection (stretch or squash).
- Humanise (small random changes to timing and volume).
- Swing / groove settings, per pattern or for the whole song.
- "Follow" mode: the view scrolls with the playback.
- "Edit step": after typing a note, the cursor jumps down a set number of rows (classic tracker feature), and a current octave setting.
- Name each pattern. Each module keeps a list of its patterns, with each pattern's variations listed under it (see "Variations" below).
- Scale lock: only allow notes in the key (optional, normal 12-note tuning only). The key is the one in force at that point in the song, or the pattern's reference key if the pattern follows chords (section 10).

### Recording notes

- A red **record** button sits beside play in the top bar. It has a key of its own.
- In pattern mode, record starts the pattern playing round and round. Notes played on the note keys or on a MIDI keyboard are written into the track at the cursor as they are played.
- A **count-in** of one bar on the metronome comes first. It can be turned off.
- **Each time round adds** to what is there. An option makes each time round **replace** what was there instead. (Keeping each time round as a take of its own comes with section 11.)
- **Timing is kept.** A note goes on the row it was played in, and how far into the row it came goes in the delay column, so the feel is not lost.
- **A note played a little early is snapped.** A note that comes within the **snap window** before a row goes exactly on that row. Without this, a note hit a touch early would land on the row before with a long delay. The window is a few milliseconds and can be set. Set to nothing, it is off.
- An option snaps every note fully to the nearest row.
- **Lengths are kept.** Letting go of a key writes a note-off.
- How hard a key of a MIDI keyboard was hit goes in the volume column.
- A chord goes across the note columns of the track, from the one the cursor is in. A column is added when a chord needs one more.
- While recording, the note keys do not type at the cursor. They are recorded where the music is.
- Record again, or stop, ends the recording. One recording is one step of undo.
- In song mode the record button records the moves of controllers, and the sound of the module that is chosen for that (section 13).

### Chord helper

Only available with the normal 12-note tuning (see section 12, "Tuning").

- When typing a note, a small strip shows the notes of the chord playing at that point in the song (strong colour) and the notes of the key (lighter colour). The key is the one in force at that point in the song, so the strip follows key changes.
- If the pattern is set to follow chords with the **smart** option (section 10), the strip shows the pattern's **reference chord** and reference key instead, because that is what you are writing against.
- A toggle switches the view between "as written" (the notes you typed) and "as heard" (the notes after they have been changed to fit a chosen chord in the song). Editing is only done in "as written".

### Other views

- A **piano roll** view of the same pattern, for people who prefer it. Same data, just drawn differently.
- When a group is opened, all the patterns of the modules inside appear side by side. If they have different rows per beat, they are lined up by time, so a pattern with fewer rows per beat has taller rows.
- A group set to play all its sources together (section 5) has one pattern, and it is shown as one.

### Variations

A variation is a version of a pattern that keeps the original and stores only what is different. Example: "Beat" plays three times, then "Beat #2" plays once - the same beat with a fill in the last bar. If the kick in "Beat" is changed later, the kick in "Beat #2" changes with it.

- **Making one:** from the pattern list, or from a block in the song editor. Made from a block, that block uses the new variation and the other blocks keep what they had.
- **Ghost notes:** a new variation looks like a copy of the original, but everything in it is shown dimmed, as ghost notes. Ghost notes are not stored in the variation. They come from the original.
- **Overwriting:** typing over a ghost note, or into an empty cell, makes an overwrite, shown at full strength. **Only the overwrites are saved** in the variation.
- An overwrite covers one cell (one value on one row). So a variation can change just the volume of a note and still follow the original's pitch.
- **Leaving a note out:** a ghost note can be silenced in the variation only. This is stored as an overwrite too and has its own mark, so it is clear that a note from the original is being left out on purpose.
- **Going back:** an overwrite can be cleared, for one cell or a selection, and the ghost note comes back.
- **Changes to the original flow through:** editing the original changes every variation, except in the cells a variation has overwritten.
- Inserting or removing rows in the original moves the overwrites below that point as well, so they stay with the notes they were written against.
- **Names:** a pattern with no variations is shown by its name, e.g. "MyPattern". Once it has a variation, the original is shown as "MyPattern #1" and the variations as "MyPattern #2", "MyPattern #3" and so on. Renaming the pattern renames them all.
- A number stays with its variation: deleting #2 does not turn #3 into #2. When only the original is left, it goes back to the plain name.
- **One level only:** every variation is based on the original (#1). A variation cannot have variations of its own.
- **Shared settings:** length, time signature, rows per beat, speed ratio, swing and the follow-chords settings belong to the pattern and are the same for all its variations.
- **Make unique:** turns a variation into an ordinary pattern of its own, with every ghost note made real. It no longer follows the original.
- **Deleting:** deleting a variation that is used in the song puts the original back in its place. Deleting the original deletes its variations too, after a warning that says how many there are and where they are used.
- **Seeing them:** the tracker and the piano roll both show ghost notes. In the piano roll they must look different from the dashed "as written" outlines of the "as heard" view. A toggle hides the ghost notes to show only the overwrites.
- Recording, capture, paste, transpose and humanise all work in a variation. Whatever they change becomes overwrites.
- A group's combined pattern can have variations. An overwrite can be for any module inside the group.
- Variations are for patterns made of rows and columns: notes, commands, letter columns and recorded controller moves. The cells of a letter column are the same in a pattern and in its variations. Drawn curves on modulator lanes do not have variations for now.

---

## 9. Controller editor

A space to build your own mixing desk or performance panel out of **controllers**.

### Basics

- Any parameter that has been "tagged" can be added here.
- Arrange controllers freely to make a console for controlling the song.
- The editor can have several **views**. Each view has a name and shows only some of the tagged parameters. You can switch between views quickly.
- Each sliding value can have its own min/max and curve (including both axes of the viewport).
- Controllers can be resized.
- **Record button:** moving controllers while the song plays saves those moves into a new pattern, which is added to the song editor. It can be tidied up by hand later.
  - Each controller editor view has **its own lane** in the song editor. The recorded pattern has one column per controller in that view. This keeps a whole performance together and easy to fold away.

### Types of controller

- **Knob.**
- **Slider.**
- **Cross-fader** - linked to two values, one at each end.
- **Viewport (X/Y pad)** - a box with a moveable dot. Each corner can have its own parameters. Moving the dot blends between them. Example: module A volume on top-left, module B volume on bottom-left, so moving up and down fades between A and B.
- **Switch** - two or three positions (top, bottom, optional middle). Each position can set any number of parameters to fixed values. Example: top = A loud, B quiet; bottom = A silent, B loud.
  - It looks and behaves like a toggle switch: a lever that snaps from one position to the next. It never rests in between, and it must not look like a slider.
  - The position it is set to is obvious at a glance: the lever sits against it, and that position is lit and shows its name. The other positions are clearly not selected.
  - Clicking a position jumps straight to it. From hardware: one button per position, or one button that steps through them. Lights on the hardware show the position.
- **Button** - press to jump a value, release to go back (or toggle on/off).
- **Scene / snapshot buttons** - save the position of every controller in a view, and jump back to it (or fade to it over a set time).
- **Meter** - shows the level of a module, for watching while performing.
- **Label / divider** - to tidy up the layout.
- **Looper buttons** - record / play / overdub / stop / clear for a looper slot (section 11).
- **Matrix grid** - a grid of buttons or knobs that shows a routing matrix, for sending loops to effect chains (section 11).
- **Launch buttons** - start or stop a pattern or scene from the launcher (section 11).
- **Tempo controls** - tap, nudge faster/slower, and a tempo knob.

### Behaviour

- **MIDI learn** on every controller, so a hardware controller can move it.
- When recording, choose to **overwrite** old moves, **add** to them, or only record while you are touching a controller ("touch" mode).
- **Soft takeover:** if a hardware knob is in a different position to the value on screen, the value does not jump. It only starts moving when the knob "catches up" with it.
- **Send values back** to hardware that supports it (lights on buttons, motor faders, LED rings), so the hardware always matches the screen.
- **Performance mode:** show a view full screen with large controllers, and hide everything else. This is for playing. For more room while building a desk, use full-screen editing (section 4).
- Touch screen and multi-touch support (later), so several controllers or the viewport can be moved with fingers at once.

---

## 10. Song editor

Where patterns are put in order to make the full song. It has two views: the **timeline** (described here) and the **launcher** (section 11).

### Basic arranging

- One row (lane) per module or group. Patterns are blocks placed on the lane.
- Groups have one combined lane by default, with an option to split them out (see section 5).
- Modulator patterns are shown on the modulator's lane. Recorded controller moves are shown on one lane per controller editor view. All of these can be folded away.
- Move, copy, duplicate, resize and delete blocks.
- Making a block longer than its pattern repeats the pattern. Trimming the start of a block lets it start partway through the pattern.
- **A block that is cut in two, or trimmed at its start, goes on counting.** What is left plays what it played before at every moment: the same turn of its order of variations, the same time round for its conditions, and the same place between two starts for a block that starts its pattern again on the bar. The panel of the block says how far in it starts, which can be more than the length of the pattern.
- "Linked copies": change one copy of a pattern and all its copies change. Or make a copy independent ("make unique"). Or make it a **variation** (section 8), which sits in between:

  | Kind of copy | What it shares with the original |
  |---|---|
  | **Linked copy** | Everything. It is the same pattern. |
  | **Variation** | Everything except what has been overwritten in it. |
  | **Unique copy** | Nothing. It is a separate pattern from then on. |

- A block shows which variation it uses in its name (e.g. "Beat #2"). It can be switched to another variation of the same pattern where it sits. Blocks that use the same variation are linked copies of each other.
- Snap to bars or beats, with snapping that can be turned off.
- Markers and named sections (Intro, Verse, Chorus...).
- Move or copy whole sections, including everything under them.
- Insert or remove time across all lanes at once (e.g. add 4 empty bars before the chorus).
- Loop a region while working on it.
- Tempo and time signature changes during the song (on their own lane).
- Mute, solo, fold and resize each lane.
- Show audio waveforms for long-file and recorded audio blocks.

### Automation tracks

(Asked for on 2026-12-22: "these should be recorded as automation tracks on the song, similar to the Drawn Curve modulator".)

- An **automation track** is a line across the whole song for one setting of one module. While the song plays, the setting is where the line is. Before the first corner of the line and after the last, the line is level.
- A setting has one track at the most. A track moves one setting. The **Drawn curve** modulator stays as it is: one curve can move many settings at once, and a track cannot.
- A track is a row of the song editor, under the lane of its module. A track of a module that is in a group with one lane is under the lane of the group. A track of a module with no lane is after the lanes. The head of the row names the setting. A folded lane hides its tracks.
- The line is edited as a line in a pattern is: drag a corner to move it, drag where there is none to make one, click to make one, right-click a corner to take it out. A corner goes to the snap of the song unless Shift is held. A corner stays between the corners beside it. The status line says the value and the place of a corner as it is set. The line keeps one corner at the least.
- A track is made in two ways: by recording, from the launcher or in the timeline (section 11), or by "Automation track in the song" in the menu of a knob. A track that is made from the menu starts as a level line at the value of the knob.
- The head of the row has a button that deletes the track. A module that is deleted takes its tracks with it. Time that is put into the song or taken out of it moves the corners with it.
- A track works where the song plays: in the timeline, in the launcher and in a render. It does nothing while patterns play by themselves. The song ends at the end of its last block, as before: what a track does after that is not played.
- While the song plays, the track has the setting. A knob that is turned by hand goes back to the line at once. Pointing at the knob says that the track moves it.
- A track has its setting before every letter (section 8). The row of the track shows the letters that move its setting too.
- A setting that is a time held in beats has no track: its knob counts in lengths of notes.

### How blocks are drawn

Every block always shows its name (with its variation number, if it has one), its colour and its marks: linked copy, chord warning, polymeter and fit labels, and the cycle indicator.

What else is drawn inside the block is a choice:

| Display | What it shows | Good for |
|---|---|---|
| **Name** | Just the name, on the block's colour | Long songs, small screens, keeping lanes short |
| **Rhythm strip** | One thin row of ticks, one for each note start, taller for louder notes | Seeing the groove without the pitches |
| **Hit grid** | One row per drum sound (or per module in a group), with a dot for each hit | Drums and groups |
| **Contour** | A single line that follows the tune up and down | Bass lines and melodies |
| **Mini piano roll** | Every note, by pitch and length | Chords and busy parts |
| **Activity bar** | Shading that gets stronger where more is going on | Zoomed a long way out |
| **Waveform** | The sound itself | Audio blocks |
| **Curve** | The line each parameter follows | Modulator and controller blocks |

- **Name is the default for pattern blocks.** It is the cleanest, and it is how Buzz showed a song. The mini piano roll is one of the options, not the default.
- Audio blocks default to the waveform, and modulator and controller blocks to the curve. Both can be set to Name as well.
- The choice is made in three places: a default for the whole program (settings), a quick switch on the song editor toolbar, and per lane (e.g. drums as a hit grid, everything else by name).
- If a lane is too short, or the view is zoomed too far out, to draw the chosen display clearly, the block falls back to a simpler one by itself, down to the name alone.
- Displays that show pitch (contour, mini piano roll) draw the pattern as written. They are not redrawn "as heard" under the chords.
- Whatever the display, pointing at a block shows a bigger preview of what is inside it.
- Launcher slots use the same choice.

### Blocks that play more than one variation

Building multi-pattern blocks from rules was considered. A full rule system is left out as too complex, and much of what it would give is already here:

- The chance and condition columns (section 8) already make a pattern play differently each time round: some of the time, every 2nd loop, only the first time, only while "fill" is held.
- Follow actions in the launcher (section 11) already move from one pattern to another after a number of loops.

One small addition covers the most common case, "three times straight, then a fill":

- **Variation order:** a block that repeats its pattern can be given a short list of variations to play in turn, one per repeat, e.g. "1 1 1 2". The list goes round again for as long as the block lasts.
- The block shows the list, and marks each repeat with the variation it will play.
- In the launcher, follow actions gain "next variation" and "random variation".
- Later, if wanted: an entry in the list that picks a variation at random.

Anything more than this (if/then rules, rules that depend on the section or on other lanes) is left out for now.

### Odd time signatures, polymeter and polyrhythm

Polyrhythms are properly supported. People mean three different things by this:

| Idea | What it means | Example |
|---|---|---|
| **Tuplets** | Notes evenly spaced in a different division inside a beat or bar | Triplets in a 4/4 groove |
| **Polymeter** | Patterns share the same beat but have different lengths, so they drift apart and line up again later | A 7/8 riff over 4/4 drums |
| **Polyrhythm** | Patterns fit different numbers of beats into the same space of time | 3 against 4 |

**The approach: one clock for the whole song, and each pattern says how it relates to that clock.**

1. **One song clock.** The song counts in beats at the song tempo. Bar lines on the timeline come from the song's time signature lane. The chord track, markers, launch timing and recording all use the song clock.
2. **Tuplets: any rows per beat.** Rows per beat can be any whole number, so triplets are just 3 rows per beat, quintuplets 5, and so on.
3. **Polymeter: patterns loop at their own length.**
   - A 7/8 pattern in a 4/4 song simply loops every 7 eighth notes, drifting against the song's bars.
   - The block in the song editor shows faint lines for the pattern's own bars, and a note of when it lines up with the song again (e.g. "lines up every 7 bars").
   - Option: **restart on bar** - force the pattern to start again at every song bar (or every few bars) instead of drifting.
4. **Polyrhythm: pattern speed ratio.**
   - Each pattern has an optional **fit** setting: play N of its own beats in the time of M song beats.
   - Example: a 3-beat pattern set to fit 4 song beats plays "3 against 4".
   - The pattern editor still shows the pattern's own beats and rows, so it is written normally, as if nothing special was going on.
   - The song editor shows the block at its real length, with the pattern's own beats drawn inside it.
   - Set by typing a ratio (e.g. 3:4), or by dragging the end of the block while holding a key.
5. **One rhythm per pattern.** Every track in a pattern shares the same rows per beat. To play two rhythms against each other, put each one in its own pattern (on separate modules, or split out within a group). This keeps the pattern editor simple.
6. **What follows which clock:**
   - Swing and groove work on the pattern's own grid.
   - Chance and condition columns ("every 2nd time round") count the pattern's own loops.
   - Tempo-synced modulators and delays follow the song clock by default, but can be set to follow a pattern's own beat instead (so an LFO can pulse in threes with a 3:4 pattern).
   - Chords are always read from the song clock: a note uses the chord playing at the moment it is actually heard.
   - In the launcher, a pattern starts on the song's bar (launch timing) and then runs at its own length and speed.
   - Notes recorded or captured into a pattern with a speed ratio are converted into the pattern's own time.
7. **Seeing where things are.** A small "cycle" indicator on each looping block (and launcher slot) shows how far through its own loop it is, so you can see when parts will line up again.

### Chords

The chord track and everything that depends on it (keys, chord following, the chord helper and scale lock) only work with the normal 12-note tuning. In a project using a different tuning, the chord track is turned off (see section 12, "Tuning").

- A chord progression editor lets you write a series of chords using normal chord names, e.g. E major, C minor 7, F add6.
- Chord progressions can be dropped into the song editor.
- Patterns that are set to follow chords "lock" to them. Moving a chord moves every pattern locked to it.
- Set the song's key, and show it on the chord track (see "Keys and scales" below).
- The chord progression editor has a **circle-of-fifths wheel** that can be clicked. It is turned so that the home note of the song's key is at the top (C when the song has no key). Clicking a chord on the wheel puts it into the progression.
- **A chord of a progression is changed where it stands.** Its place and its length stay as they are.
  - A click on the name of its card puts a field over the name. The new name is typed there.
  - A click on the card selects it. A chord that is then clicked in the key or on the circle of fifths goes in its place, and does not go on the end.
  - A card is dragged to another place in the progression.
- **A chord of the song is named where it stands**: a double click on it in the chord track puts a field over it, and the new name is typed there.
- Save and load chord progressions, and include some common ones.
- Play a chord progression on its own to hear it (using a simple built-in sound).

### Keys and scales

- The song has a **key**: a home note and a scale, e.g. "A minor", "D Dorian", "E Phrygian dominant".
- Any of the 12 notes can be the home note.
- These scales are all valid keys:

| Family | Scales |
|---|---|
| The major scale and its modes | Major (Ionian), Dorian, Phrygian, Lydian, Mixolydian, Minor (Aeolian, the natural minor), Locrian |
| The harmonic minor and its modes | Harmonic minor, Locrian natural 6, Ionian #5, Dorian #4, Phrygian dominant, Lydian #2, Altered diminished (Super Locrian bb7) |
| The melodic minor and its modes | Melodic minor, Dorian b2, Lydian augmented, Lydian dominant, Mixolydian b6, Locrian #2, Altered (Super Locrian) |

- The melodic minor is the same going up and coming down (the "jazz" form). The classical habit of playing it differently on the way down is not followed.
- Many of these scales have more than one name. Each is listed under its most common name, with the others shown beside it and found by search (e.g. "Aeolian dominant" finds Mixolydian b6).
- The key picker groups the scales by family and shows the notes of the chosen key.
- Where the name has to fit in a small space (the transport display), a short form is used, e.g. "A min", "D dor", "E phr dom". The chord track shows the full name.
- Everything that uses the key follows the chosen scale: the chord numerals on the chord track, the "outside the key" mark, the chord helper, scale lock and smart transpose. Example: E major is outside A minor, but inside A harmonic minor.
- The chord progression editor lists the chords that belong to the key, one on each step of the scale, so a less familiar mode is easy to write in.
- For the standard major and minor keys, each chord in that list is shown with its numeral as well, in the usual notation: "I ii iii IV V vi vii°" in a major key (capitals for major chords, small letters for minor chords, ° for diminished).
- All of these are seven-note scales. Smart transpose counts in "steps of the key", which relies on that.
- Later: other kinds of scale as keys - pentatonic, blues, whole-tone, diminished and user-made scales. They will need extra rules for smart transpose.

### Key changes

The key can change during the song.

- Key changes are placed on the chord track, at any bar or beat. The chord track shows the key from that point on.
- A key change can move the home note (A minor to B minor), change the scale (A minor to A Dorian), or both.
- From a key change onwards, everything that uses the key uses the new one: chord numerals, the "outside the key" mark, the chord helper, scale lock and smart transpose.
- The transport display shows the key at the play position.
- A note uses the key in force at the moment it is heard, the same as for chords.
- A key change does not move any notes by itself. Patterns change pitch only through the chords they follow (Shift or Smart). Drums, and anything else set to Off or Lock only, are never touched.
- **Move the chords too:** when a key change is added, there is an option to move the chords after it by the same distance, up to the next key change or the end of the section. So "last chorus up a tone" is one step: copy the chorus, add the key change, and the patterns that follow chords go with it.
- Moving or copying a section takes its key changes with it.
- Key changes are turned off, with the rest of the chord track, in a project that uses another tuning.

### How patterns follow chords

Each pattern has a "follow chords" setting. When it is turned on, you also choose the pattern's **reference chord**: the point in the chord progression the pattern was written against. The key in force at that point is the pattern's **reference key**.

There are two separate ideas:

- **Lock** - the pattern moves in time when the chords are moved. This is about timing only.
- **Transpose** - the pattern's notes change to fit the chord it is playing under. This is about pitch.

Options for each pattern:

| Option | What happens | Good for |
|---|---|---|
| **Off** | Nothing. The pattern stays where it is and never changes pitch. | Drums, sound effects, vocals |
| **Lock only** | Moves with the chords, but never changes pitch. | Drum fills tied to a chord change |
| **Shift** | Moves with the chords. The whole pattern moves up or down by the distance between the reference chord's root and the new chord's root. | Simple bass lines and riffs |
| **Smart** | Moves with the chords. Each note is changed based on its place in the reference chord (see below). | Arpeggios, pads, melodies |

Drum modules, the beat slicer and one-shot samples default to **Off**.

**Smart transpose, in plain terms:**

1. A note that is part of the reference chord keeps its **job** in the new chord. The root stays the root, the third stays the third, the fifth stays the fifth. If the new chord does not have that job (e.g. a seventh, when the new chord is a plain triad), use the nearest note that is in the new chord.
2. A note that is **not** in the reference chord (a passing note) keeps its distance, in steps of the key, from the chord note just below it. The steps are counted in the pattern's reference key and applied in the key in force where the note is heard.
3. If the new chord is **outside the key** in force, the program has to guess which scale to use for passing notes. It picks, from the valid scales (see "Keys and scales"), the one that best fits the new chord, and marks the block with a small warning so you know to check it by ear.
4. **Keep notes close:** choose the octave of each changed note so the part does not jump around (optional, on by default).
5. If a pattern crosses a chord change or a key change, each note uses the chord and key it starts under.
6. **Advanced:** for any pattern and chord, you can set your own mapping ("under G7, play F instead of E"). You can also pin single notes so they are never changed.

---

## 11. Live performance

NootTracker is meant for live use as well as writing. This section covers how the pieces above fit together on stage.

### Launcher view

A second view of the song editor (not its own workspace), for playing patterns live instead of in a fixed order.

- Each lane becomes a column of **slots**. Each slot holds a pattern.
- Press a slot to start it. It starts at the next bar (or beat, or end of the current pattern - this "launch timing" can be set).
- Press the lane's stop button to stop it at the next bar.
- Each row is a **scene**. Launch a scene to start every pattern in that row at once.
- **Follow actions:** after a pattern has played a number of times, do something else (play the next one, play a random one, stop). Also: play the next variation, or a random variation, of the same pattern (section 10).
- Each variation of a pattern can be put in its own slot.
- **Record the performance:** everything launched and every controller moved can be recorded into the timeline, so a jam can be turned into a finished song and tidied up later.
- **Record in the launcher clears the song and writes a new one (asked for on 2026-12-22: "when pressing record on the launcher, it should clear the current song and overwrite - there should be a warning for this").**
  - **The switch "Knobs to automation tracks" (asked for on 2026-12-27: "a way of switching on recording into song-level automation tracks when recording from the song editor (both timeline and launcher views)").** It stands in the tools of the song editor, in both views. It is off at first, and it is kept with the project. With it off, a recording keeps nothing of a knob that is turned, and a recording from the launcher leaves the automation tracks of the song. What this section says of knobs is with the switch on.
  - The record button, pressed while the launcher is the view of the song, first asks. The question says what goes: every block of the song and every automation track, with how many there are. It says what stays: the patterns, the scenes, the modules, the chords, the key, the changes of tempo and the markers. With nothing to clear, there is no question.
  - After "Clear the song and record", what plays is stopped, the song is cleared in one step that can be undone, and record is on. The first slot that is started is at bar 1.
  - The recording ends when the song is stopped or record is pressed again. Record is then off. To record again is to press record again, and to be asked again.
  - Record that was switched on in the timeline, before the launcher was shown, is as it was: no question, and what is launched takes the place of what its lanes had in that stretch only.
- **What a recording from the launcher keeps (asked for on 2026-12-22: "any changes made during that should be recorded to the song, this will include switching to module view and tweaking knobs"):**
  - **What is started and stopped**, as blocks. As before.
  - **A knob that is turned by hand**, in any view, as an automation track of its setting (section 10). A control of the MIDI hardware that has learned a setting counts as its knob. The value that the setting had before it was first turned is at the start of the song, and stays until the place where it was turned. A turn that comes more than a quarter of a beat after the one before it is a step: the setting holds until then. Corners that are on a straight line between the ones beside them are left out.
  - A setting that already has a track (this can be only where record was switched on in the timeline) keeps the part of its line before the first turn and after the end of the recording. Its track is out of the song while the recording runs, so that the knob stays where the hand puts it. Undo then takes the recording back in two steps.
  - **Notes that are played on the keys.** Where the lane of the played module plays a pattern, the notes go into a new **variation** of that pattern (section 8), and the block plays the variation for that time round only. Each time round that was played in has its own variation. The notes are put in a track of their own, after the tracks that hold notes, so no note of the pattern is lost. A key that is down when the recording ends is let go there. Where the lane plays nothing, the notes go into a new pattern of whole bars, named "Played", and a block plays it. A stretch that is longer than a pattern can be (1024 rows) goes into more than one such pattern. The notes are those played to the module that plays the part of its lane first, as in the recording of notes into a pattern.
  - **The moves of controllers**, on the lane of their view, and **sound in**, on a lane of its own. As before.
  - All that a recording writes at its end is one step to undo.
- **Not recorded, and not built (they could be, if wanted):** mute and solo, the volume and pan of the mixer, and the tempo.
- **Record in the timeline starts the song and records into it (asked for on 2026-12-24: "Look at hitting 'record' in the song mode. It should play from the current cursor, looping and playing only the selected section if available - shift-click should play from the beginning of the section, or song if none. Past that, it should allow switching views and tweaking values, like from the launcher, these should be recorded in a new automation track if available, or a variation of the current one.").**
  - The record button, pressed while the timeline is the view of the song, switches record on and starts the song at the cursor. If the song has a loop and the cursor is not in it, the song starts at the start of the loop. The song goes round the loop, as it does when it is played.
  - A click with Shift on the record button (Shift+F10) starts the song at the start of the loop. With no loop it starts the song at its own start. It does this also when the song plays already.
  - Record pressed while the song plays (the answer of the user: "Record from here"): the song plays on, and the recording starts at that moment.
  - Record again ends the recording, and the song plays on. Stop ends it too. Record is off after both. This is also so for the record of the controller editor: stop switches it off.
  - While record is on, the song does not stop at the end of its last block.
  - **A knob that is turned by hand**, in any view, is an automation track of its setting at once, as from the launcher. The answer of the user on a knob that is turned and let go of: "Until the next move". The setting stays where it was put until the next move that was recorded, or to the end of the loop, or to the place where the song stops. A setting that already has a track keeps its line before the first turn and after that place. With a loop, a setting with no track of its own goes back after the loop to where it was before.
  - **A loop adds to what it has (the answer of the user: "Yes, and I can add to it").** Each time round plays what the times before recorded. A knob that is held takes the place of the earlier moves that the song comes to. A knob that is turned and let go of leaves the later moves in. The moves of other knobs stay.
  - **Notes that are played on the keys (the answer of the user: "Yes, as the launcher").** Over a block, the notes go into a new variation of its pattern, in a track of their own, and that part of the block plays the variation. A later time round over the same place adds to that variation, each time in a track of its own. Where the lane has no block, the notes go into a new pattern of whole bars, named "Played". A key that comes a little early for the start of the loop is of the next time round. A key that is down when the song goes round is let go at the end of the loop.
  - The moves of controllers and sound in are recorded as before.
  - The whole recording is one step to undo: the tracks, the variations, the blocks, and the knobs where they were.
- The chord track still applies. A launched pattern that follows chords fits the chord that is playing now. Key changes apply in the same way.

### Live audio looping

The idea: capture loops from the sound card input (a guitar, a microphone, a drum machine) and send each loop to different effect chains on the fly, while it keeps playing.

This is built from normal modules - a looper and a separate routing matrix - so it stays flexible. A template makes it quick to set up.

```
Sound card input -> Looper -> Routing matrix -> Effect chain A (group) -> Sound card output
                                            -> Effect chain B (group) -> Sound card output
                                            -> Effect chain C (group) -> Sound card output
                                            -> (dry)                  -> Sound card output
```

**1. Looper module** (a source with an audio input):

- Has several loop **slots** (e.g. 8). Each slot has its own output.
- Per slot: record, play, overdub (record on top), stop, clear, undo the last overdub.
- Extras per slot: half speed, double speed, reverse, volume.
- Loop length can be set in bars, or set by the first recording (press to start, press to stop). If the song is empty, that first loop can set the tempo.
- Recording starts and stops exactly on the beat or bar, even if the button is pressed a little early or late.
- The program allows for input delay (latency) automatically, so loops line up with the beat.
- The input can be any module's output, not only the sound card. For example, loop the output of a synth or the whole mix ("resampling").
- One-button mode for foot pedals: press once to record, again to play, again to overdub; double-press to stop; hold to clear. The pattern of presses can be changed.

**2. Routing matrix module** (an effect):

- A grid: inputs down the side (the loops), outputs across the top (the effect chains).
- Each square is a level from off to full. A loop can go to one chain, several chains, or none.
- Changes fade over a short time so they never click.
- Because only the input to an effect chain changes, echoes and reverb tails **keep ringing out** naturally after a loop is moved away. (An option per square can cut them instead.)
- Shown in the controller editor as a grid of buttons (on/off) or knobs (levels), and can be mapped to a hardware pad grid.
- **Slots.** The matrix has eight numbered slots. The grid, as it stands, can be saved to any slot. A setting **slot** selects a saved slot, and that slot then plays in the place of the grid. At "off" the grid plays. An empty slot changes nothing. The setting is a knob like any other: a letter, an automation track, a modulator or a hardware control can move it, and so change where every sound goes in one step.
  - A slot stays as it was saved. If a square is changed while a slot plays, the grid takes what the slot holds, "slot" goes to "off", and the change is made to the grid. To keep the change, the grid is saved to a slot again.
  - The grid shows what plays: the levels of the slot while a slot plays.

**3. Effect chains** are normal groups (section 5), e.g. "Dub echo", "Filter sweep", "Crushed". Their main controls are shown in the controller editor.

**4. A ready-made template**: a "Loop station" project template with all of this already wired up, and a matching controller editor view. You can then change it to suit.

**Keeping loops:**

- Every loop captured is kept in the project as a sample, with older takes kept too.
- A loop can be dragged into a sample player, beat slicer, clip player or onto the song timeline, so live ideas can become part of a written song.

### Live MIDI looping

Capturing notes played on a MIDI keyboard into patterns while the music plays.

- **Loop record:** the pattern plays round and round; notes you play are written in. Choose:
  - **Replace** - each time round replaces what was there.
  - **Overdub** - each time round adds to what is there.
  - **New take** - each time round is kept as a separate take; choose the best one later.
- **Capture:** the program always remembers what you have played recently on MIDI, even when not recording. Press "capture" and the last few bars become a new pattern. The length is guessed from what you played and rounded to whole bars. Nothing is lost just because you forgot to press record.
- **Timing:** as for recording notes in the pattern editor (section 8): a note goes on the row it was played in with the difference kept in the delay column, a note played a little early is snapped to the row it was meant for, and an option snaps notes fully to the rows.
- A captured pattern can go straight into a launcher slot and start looping at the next bar.
- **Choose the target on the fly:** the MIDI keyboard plays the played module (section 3), so one keyboard can play and record many modules during a set. The selection can be changed with a controller or a pedal.
- **Split and layer:** one keyboard can play several modules at once - split by note range (e.g. bass on the left hand, pads on the right) or layered (one key plays two sounds).
- If the captured pattern's module follows chords, the chord playing at the time of capture becomes its reference chord.

### Safety on stage

- **Panic button:** stop all stuck notes at once.
- **Lock mode:** stops accidental edits (moving or deleting modules, changing links). Only controllers, launch buttons and loopers still work.
- **Cue (pre-listen):** hear a pattern or loop on headphones (through a second sound card output) before the audience hears it.
- **Tempo nudge:** speed up or slow down slightly for a moment, to line up with other players by ear.
- Everything needed for the set is loaded into memory before the show. Nothing loads from disk in a way that could cause a gap.
- No pop-up boxes that need a click while the music is playing. Warnings appear in a status area instead.

---

## 12. Timing, tuning, playback and sync

- Play, stop, pause, record, loop, jump to start/end, jump between markers.
- Tempo (BPM) with fine control (e.g. 120.25).
- Metronome (click), with a count-in before recording.
- The record button is red and sits beside play. In pattern mode it records notes into the pattern in the editor (section 8). In song mode it records the moves of controllers, and the sound of the module that is chosen for that (section 13).
- Tap-tempo.
- Play from the cursor position in any workspace.
- Play just the current pattern in a loop (pattern mode) or the whole song (song mode).
- **Sync with other programs or devices:**
  - MIDI clock in and out.
  - Ableton Link (sync over the network with other music apps).
  - JACK transport (once JACK is supported, see section 14).

### Tuning

Other tuning systems are supported.

- **Master tuning** (e.g. A = 440 Hz), for playing along with real instruments.
- Choose a tuning for the whole project, and change it for single modules if needed.
- Load tunings from **Scala files** (.scl and .kbm). This is a common free format with thousands of ready-made tunings: historical tunings, non-Western scales, and octaves split into a different number of equal steps (e.g. 19 or 31 notes per octave).
- In the pattern editor, notes in a non-standard tuning are shown as step numbers (or names from the tuning file) instead of C, D, E.
- A fine-tune column (in cents) for bending single notes slightly, in any tuning.
- Native modules (built-in and user-made) are told the current tuning through the module interface, and follow it fully.
- **Plugins:** use the plugin's own tuning support where it has one (CLAP and MTS-ESP both offer ways to do this). Otherwise, fall back to bending the pitch of each note.
- **Hardware synths:** send standard MIDI tuning messages if the synth supports them, or bend the pitch of each note (MPE style).
- **Chords:** the chord track, chord following, the chord helper and scale lock are turned off when a project uses anything other than the normal 12-note tuning. (Changing the master tuning, e.g. to A = 432 Hz, does not count - that is still the 12-note tuning.)
- Later: tuning changes during the song, on their own lane.

---

## 13. Recording and rendering

### Recording

- Record audio from the sound card input into a new sample or long-file block.
- Record MIDI notes into patterns.
- Record controller moves from the controller editor.
- Record in loops, keeping each pass ("takes"), and pick the best one. Each take is a long file player on a lane of its own, and all but one are muted.
- Punch in / punch out: only record between two set points.
- **Monitoring:** hear the input live, through its effects, while recording. Can be turned off when monitoring through the sound card instead (to avoid hearing it twice or with a delay).
- Live looping and MIDI capture are covered in section 11.

### Rendering (export)

- **Render** the whole song (or a selected part) to a file: .wav, .flac, .ogg.
- Render faster than real time (or real time, for plugins that need it).
- Render each module or group to its own file ("stems").
- **Freeze / bounce:** turn a module and its patterns into a plain audio recording, to save CPU. It can be "unfrozen" later to make changes.
- Choose sample rate and bit depth when rendering.
- Export and import MIDI files.
- Let effect tails ring out at the end of a render instead of cutting off, up to a set time limit.
  - **With fade-out:** a switch that can be turned on when tails are on. The output fades smoothly to silence over the tail time limit: the fade starts where the song ends and reaches silence exactly at the limit. A tail that would still be sounding at the limit (a long reverb, an echo with a lot of feedback) then ends cleanly instead of being cut off.
  - With stems, the same fade is applied to every file, so the stems still add up to the full mix.
- **Silence at the end is trimmed off automatically.** The file ends where the sound ends, not where the song or the tail time limit ends.
  - "Silence" means below a very low level, not only exact zero, so a tail that has died away to nothing counts.
  - The file ends with a very short fade, so the cut never clicks.
  - With stems, every file is cut at the same point - where the last of them falls silent - so the stems stay the same length and still line up.
  - Trimming can be turned off when the exact length matters, e.g. a loop that will be used in another program.
  - Seamless loop renders and freeze/bounce always keep their exact length. They are never trimmed or faded out.
- The finishing steps always run in the same order: tails and fade-out, trim silence, normalise, dither last. (Silence is judged before dither is added, because dither is itself a very quiet noise.)
- The render dialog shows the longest the file could be (the song plus the tail time limit). The real length is only known once the silence has been trimmed.
- Within one render, anything random (the chance column, the random shape of an LFO, the glitch effect) makes the same choices all the way through, so the stems add up to the full mix however many passes the render takes.
- Render a seamless loop (the tail of the end is mixed into the start), for making samples.
- Render a selection straight into a new sample slot ("resample"), as in classic trackers.
- Optional normalise (make as loud as possible without clipping) and dither (for lower bit depths).

---

## 14. Hardware, plugins and other programs

### Native modules

- People can write their own modules for NootTracker in Rust.
- A native module can be any of the four types (source, effect, sink, modulator) and behaves exactly like a built-in one: parameters, presets, patterns, a help page, the sample editor, and use in the controller editor.
- Built-in modules are written the same way, using the same module interface, so anything a built-in module can do, a user-made one can do as well.
- **Drop-in files:** a user-made module is a single file. Put it in the modules folder and NootTracker finds it (when it starts, or with a rescan) and shows it in the browser. There is no need to rebuild NootTracker.
- **A fixed module interface:** Rust has no built-in, fixed way for separately built pieces of code to talk to each other. So NootTracker provides its own fixed "module interface" that every module is built against. This is what makes drop-in files reliable.
- **Versions:** the module interface has a version number. Older modules keep working where possible. A module that cannot work with this version of NootTracker is turned off with a clear message, never a crash.
- **Crashes:** a drop-in module runs inside NootTracker, so a badly written one could crash it. The same protection as plugins applies where possible: a module that crashes is turned off and marked, rather than stopping the music.
- **Trust:** a drop-in module is a program in its own right. Only install modules from people you trust.
- **Platforms:** a module file is built for one system. When Windows and macOS are added, modules will need building for each of them.

### Plugins

- **VST3**, **CLAP** and **LV2**.
- **LADSPA** effects (asked for on 2026-12-21). A LADSPA plugin has sound in, sound out and numbers to set, and nothing else: no notes, no window and nothing to save but its settings. Those that take sound in are listed as effects, with a setting for each of their control inputs, made from what the plugin says about it (its range, its default, on-off, whole numbers). Two ports that are a left and a right by their names are one stereo port. A plugin with one channel only is run once for each side, so that a stereo sound stays stereo. One with a single port on one side only takes both sides together, or is heard on both. One that takes no sound in is listed as a source, and one that gives none is left out. They are looked for in `LADSPA_PATH`, in `~/.ladspa` and in the usual system folders. Built on 2026-12-21 (S6.44).
- Scan for plugins on start (or on demand), and remember them.
- If a plugin crashes, the program keeps running if at all possible (run plugins in a separate process, or at least catch the crash and turn that module off).
- Show the plugin's own window, and also a plain list of its parameters.
- **The program for Windows hosts VST3 plugins** (asked on 2026-12-24: "could you look at implementing Windows VST3?"). A plugin is found in the folders that Windows has for VST3, as a folder or as one file. It has the same name in a project on Linux and on Windows. Its window is a window of the system. The other three kinds of plugin, the guard against a crash and the process of its own for a plugin stay for Linux only for now.
- **The window of a plugin on Linux floats** (asked on 2026-12-25: "is there a way to signify that the window open as a floating window so it doesn't go full screen, otherwise is there a marker you can set in the window's X properties that can be matched by Umbriel to make it float?"). The program itself stays a Wayland program, so the window of a plugin stays a window of its own. It says that it is a dialog, which a window manager that tiles its windows lets float, and it has a class of its own, `noot-plugin`, for a rule.
- **On Windows the window of a plugin is inside the window of the program** (asked on 2026-12-25: "In Windows, make it a window within noot, but can you have a switch to undock/dock the window?"). It opens in the middle of the window of the program, with a title bar to drag it by and a cross to close it. A button in the panel of the module takes it out as a window of its own, and puts it back. A new window opens as the last one was left. While the program asks a question or shows a list over its window, the window of the plugin is out of sight.
- **A new module of a plugin is set as a new plugin is** (found on 2026-12-24: "I tried loading the "Surge XT" VST, and all of the values were set to zero"). What a plugin gives as the default of a setting is not trusted for this: some give 0 for every setting.
- **A plugin that becomes late while it runs does not stop the program** (found on 2026-12-25 with Surge XT Effects, not asked for). A plugin that says it is later than when it started is started again, so that the engine can make up for it. If the new one starts as the old one did and then says the same again, it is left to run.
- Plugin presets can be saved and loaded.

### MIDI

- MIDI keyboards for playing and recording notes.
- MIDI controllers (knobs, faders) for moving parameters, with "MIDI learn".
- MIDI foot pedals and pad grids for loopers and launching (section 11).
- Sending values back to controllers with lights or motor faders (section 9).
- MIDI out to hardware synths.
- MIDI clock in/out.
- MIDI Polyphonic Expression (MPE) support later.

### Audio system

- Start with the normal Linux audio system. **JACK** support comes later: on modern Linux, PipeWire is common and supports JACK programs, so JACK gives low-latency audio and lets NootTracker connect to other music programs.
- Choose sample rate and buffer size in settings. Each sound card has an output sink (and an input source) that can be added in the module editor.
- Audio is mono or stereo only, for now.
- Using two sound cards at the same time (e.g. main output plus a headphone cue output) is hard, because their clocks drift apart. On Linux this is easiest through PipeWire/JACK, which can keep them in step. Otherwise, a sound card with several outputs is the simple answer.
- Show the current latency, and warn when audio drops out (glitches).

### Platforms

- **Linux only** at first.
- Keep it easy to add **Windows and macOS** later:
  - Keep the parts that talk to the system (audio, MIDI, plugin windows, file locations, fonts) separate from the rest of the program.
  - Prefer libraries that already work on all three.
  - Project files must not contain Linux-only details. For example, store sample paths relative to the project folder, not as full Linux paths.

### Old tracker files (optional)

- Maybe: import old tracker files (.mod, .xm, .it, .s3m) and Buzz songs (.bmx), turning them into NootTracker projects as best it can. Nice to have, low priority.
- **The samples of a tracker file can be loaded (asked for on 2027-01-02).** "It should also be able to load samples from within module files (.mod, .s3m, .it, .xm, .mptm) - consider some of the advances features (for example, setting loop points in a sample), and implement in noot if possible. In implementing the code to load these files, be aware we are likely to want to try and load actual songs into noot at some point, but not yet."
  - In noot a "module" is a box that makes or changes sound. So the song file of another tracker is called a **tracker file** here.
  - Where a sample is loaded, a tracker file is a folder. Its samples are the files in it, named by their number and their name.
  - A sample comes with its pitch and with its loop. A loop that goes back and forth stays one: noot has such a loop for this, for any sample.
  - The song of a tracker file is not read yet. Each reader already walks the header of the whole song to reach the samples, so a loader of songs can start from it.
  - The design is `design/SAMPLE_LOADING.md`.

---

## 15. Projects and files

- Save and load projects.
- Choose whether samples are kept inside the project file or as separate files in a project folder. A "collect all files" option gathers everything into one folder so a project can be moved or shared.
- **Autosave** every few minutes, and recover after a crash.
- **Undo and redo** for everything (not just the current workspace), with a long history that is saved in the project (see "History" below).
- Recent projects list.
- Project templates (e.g. a starting setup with a drum machine, bass and a synth already wired up, or the "Loop station" from section 11).
- The modules of a template come with settings that suit their job. The bass of the starting setup is a synth with a bass sound, an octave down.
- Missing files: if a sample, plugin or native module can't be found, tell the user and let them find it, rather than failing to load.
- The project file format is readable and versioned, so old projects still open in new versions (see "Save format version" below).
- Save named snapshots of a project ("before I changed the chorus") and go back to any of them (see "History" below).

### History: undo and snapshots

- **The undo history is saved in the project.** Close a project, open it next week, and undo and redo still work from where they were left.
- **Snapshots** are named points in that history ("before I changed the chorus"). They are saved in the project as well.
- A **history list** shows every step in order, with the time it was made, and the snapshots as named markers along it.
- Going back to a snapshot is itself a step in the history. It can be undone, and nothing made after the snapshot is lost.
- **Dropping old history:** pick a snapshot and drop all the undo information before it. Undo can then step back only as far as that snapshot.
  - Snapshots older than the chosen one are kept by default. Each can still be gone back to as a whole, but the steps between them are gone.
  - Samples and recordings that were only being kept so the dropped steps could be undone (deleted takes, earlier versions of an edited sample) are removed too. Anything a kept snapshot still needs stays. This is where most of the space comes back.
  - Before anything is dropped, the program shows how big the history is, how much each snapshot holds, and how much space the drop will free.
  - This cannot be undone, so it always asks first and says plainly what will go.
- **Deleting a snapshot** is a separate option. It can be used on its own at any time, or ticked for the older snapshots when history is dropped.
- **Save a copy without history** saves a copy with no undo information and leaves the project alone. Snapshots go into the copy unless they are unticked. Useful before sharing a project, because the history holds things that were deleted.
- History is never dropped automatically. The size of the history is shown, so it is clear when it is worth trimming.
- Saving stays quick however long the history is, and never interrupts the music.
- If the history in a file is damaged or cannot be read, the project itself still opens, without its history.
- Autosave and crash recovery keep the history as well.

### Save format version

- Every save file holds the **version number of the save format** it was written in. This is a separate number from the NootTracker version, which is noted in the file too.
- The format version goes up only when a breaking change is made to the format.
- **A file in any older format can still be loaded.** It is brought up to date as it is opened.
- Opening an old-format file does not change it on disk. The first time it is saved in the new format, the old file is kept beside it as a backup.
- Snapshots in an old-format file are brought up to date with it. Undo steps are carried over where possible. Where they cannot be, the program says so before saving, and the backup still has them.
- A file in a **newer** format than the program knows is refused with a clear message that says which version of NootTracker is needed. It is never half-opened and never damaged.
- The same goes for everything else that is saved: presets, saved groups, chord progressions, templates, hardware controller setups and settings.
- Each module's saved settings also hold that module's own version number, so a module (built-in, user-made or a plugin) can change its parameters without breaking old projects.
- A set of test files saved in every past format version is kept, and every release is checked against it, so "old files still load" stays true.

### Browser

A side panel that can be shown or hidden on any workspace.

- Search samples, presets, saved groups, plugins, native modules, chord progressions and projects in one place.
- Preview a sample before loading it, optionally in time with the song.
- **The sample loader (asked for on 2027-01-02).** "Can you review the UX on loading samples - you should be able to hear samples before loading, preferably using the standard play keys to play at different pitches. You should also be able to bookmark directories, and quickly load recently-used samples."
  - The list that opens for a sample is the sample loader: places at the left, the files of one folder in the middle, the chosen file at the right with its wave.
  - A click chooses a file and plays it. A double click, Enter, or "Load" loads it. One click loads nothing.
  - The note keys play the chosen file at the pitch of the key. The key for C-4 is its own pitch. A sample with a loop goes round for as long as the key is down.
  - Up and Down go through the list. Space plays and stops. Backspace goes up one folder.
  - "Bookmark" keeps the folder that is shown. The bookmarks are listed at the left. They are settings of the program, not of a project.
  - The last 12 files that were loaded are listed at the left, the newest first.
  - The design is `design/SAMPLE_LOADING.md`.
- Favourites and tags.
- Drag anything from the browser onto the module editor, a sample slot, a launcher slot or the timeline.
- **The source code of noot is not looked through (asked for on 2026-12-24).** "I notice that under Browser, noot scans for suitable files to load, but it has scanned it's own source directory, and has filled up with "corpus" files - can you add a simple check to not scan if Noot finds its own source code." The browser does not look into a folder that holds the source code of noot: a folder with the file `crates/noot-app/Cargo.toml` in it. This is so for the folder of samples, the folder of projects, and every folder inside them.
- Modules are listed in groups by what they do, not in one long list:
  - The inputs, in four groups: **Synths**, for sounds that are worked out. **Drums**, for the drum machine and the drum synths (asked for on 2026-12-30). **Sample-Based**, for modules that load samples (the SoundFont player is one of them). **Other Input**, for the rest.
  - **Voice Manipulation**: AutoNoot, VocalNoot and UtaNoot
  - **Effects**, in smaller groups: dynamics (compressor, limiter, gate), EQ and filter, delay and reverb, drive (distortion, fuzz, overdrive, waveshaper, lo-fi, bit crusher), modulation effects (chorus, flanger, phaser, ring modulator, vocoder, pitch shifter, stereo spread), note effects, and utility (mixer, splitter, stereo width)
  - **Modulators**
  - **Outputs**
- The list for adding a module in the module editor has the same groups, on pages. Asked for on 2026-12-23: "When you press tab for Add module, it should initially show favourites (grouped by type), then pressing tab again (or use navigation buttons) will show input modules, then effects, then modulators then plugins - this will cycle round, and shift-tab will go backwards."
  - The pages are Favourites, Inputs, Effects, Modulators and Plugins. The list opens at the favourites each time.
  - Tab shows the next page, and after the last page comes the first. Shift+Tab goes the other way. A button for each page is at the top of the list.
  - Inputs has the synths, the sample-based modules, the other inputs and the modules for voices. Effects has every group of effects, and with them the utility modules and the outputs.
  - A star beside each module makes it a favourite. The favourites are the same as in the browser. The first page lists them by type: under the name of the page that each is on.
  - A page with nothing on it says why.
- Every module, built in or user-made, says which group it belongs in.

---

## 16. Settings

- Audio: device, sample rate, buffer size, inputs and outputs.
- MIDI: devices in and out.
- Plugins and modules: folders to scan (including the native modules folder), rescan button, list of blocked plugins and modules.
- Keys: change any key binding.
- Look: theme, colours, size/zoom of the whole program, how blocks are drawn in the song editor (section 10), and a heavier text weight (section 3).
- Defaults: default pattern length, rows per beat, time signature, tempo.
- Recording notes: the count-in, the snap window for notes played a little early, and snapping fully to the rows (section 8).
- Files: where to keep samples, projects and presets; autosave time.
- Help: show or hide context help and tooltips.
- Live: launch timing, looper default length, one-button pedal behaviour, MIDI capture length.
- Hardware controller setups can be saved and reused across projects (so a MIDI controller does not need to be learned again every time).

---

## 17. Performance and reliability

- The sound must never stutter because the screen is busy. Sound work and screen drawing are kept apart.
- Use more than one CPU core for sound where possible (modules that do not depend on each other can run at the same time).
- Show total CPU use and how close the program is to dropping out.
- Big projects (hundreds of modules, long songs) are still smooth to scroll and edit.
- Loading large sample libraries does not freeze the program.
- Changes made while playing (new modules, new links, loading a sample) never cause a gap or click. Slow work is done in the background and swapped in when ready.

---

## 18. Order of work

What to build first. Each stage should give something usable.

Some things must be right from Stage 1, even though the features that use them come later, because they are hard to change afterwards:

- The song clock, and any whole number of rows per beat (for polyrhythm).
- Notes are not tied to the 12-note system inside the program (for other tunings).
- Built-in modules use the same fixed, versioned module interface that drop-in modules will use (so user-made modules work the same way).
- Save files hold a save format version number from the very first version (so every later change to the format can be handled).

**Stage 1 - make a sound**
- Module editor with links.
- Sound card output.
- Sample player and one simple synth.
- Pattern editor (notes, volume, a few commands).
- Play / stop, tempo.
- Save and load, with the save format version number. Undo/redo.

**Stage 2 - make a song**
- Song editor timeline with patterns on lanes. Blocks shown by name first; the other block displays can follow.
- Built-in effects (delay, reverb, filter, distortion, EQ, compressor).
- Link volume, pan, gate and limiter/compressor, and the mixer view.
- Sample editor (slice markers come with the beat slicer in Stage 4).
- Browser side panel.
- Render song to file, with tails, fade-out and trimming of silence.
- Undo history and snapshots saved in the project, and dropping old history.
- Context help, key settings and full-screen editing.

**Stage 3 - make it move**
- Modulators (LFO, random, envelope follower, gate).
- Controller editor with knobs, sliders, cross-fader, switch, viewport.
- Recording controller moves.
- MIDI keyboard and MIDI learn.

**Stage 4 - make it musical**
- Chord track and chord progression editor (with its circle-of-fifths wheel), with all the valid keys and key changes.
- Patterns locking to chords, with Shift transpose. Smart transpose after that.
- Chord helper in the pattern editor.
- Pattern variations, and variation order on blocks.
- Grouping modules.
- Beat slicer.
- What the first week of testing asked for (section 19, "Notes merged on 2026-12-09"), in this order:
  - Fixes to the keys and the editors: the played module, the note keys, Insert and Delete, the list of effects, modules in groups in the browser.
  - Slices: sensitivity, selecting slices, reset, playing slices from the note keys.
  - The record button, for notes in pattern mode.
  - Full views laid out to suit the module, the synth's envelopes, and modulators that are easy to link.
  - The new effects and effect types: side-chain on the compressor, reverb types, delay characters, fuzz, overdrive, ring modulator, pitch shifter, the six-band equaliser.
  - SF2 player.
- The small faults that the notes of 2026-12-11 told of (section 19): a link from a modulator that did not move its parameter, the pattern that scrolled too fast while a selection was dragged, and groups that are one box unless selected. These come before the SF2 player, because they get in the way of testing.
- What the notes of 2026-12-10 asked for (section 19), in this order:
  - The pulse and random shapes of the LFO, with the rest of the work on modulators.
  - Groups that play all their sources together.
  - Plucked string and tuned percussion.
  - Acid synth, and the arpeggiator with it.
  - FM synth.
  - VocalNoot: first slots with marks, then a note for each syllable.
  - Organ, chip synth, noise source and the new drums of the drum synth.
  - Wavetable synth.
- Long file player.
- Polymeter (patterns looping at their own length) and pattern speed ratios.
- Groups with a part of their own, from the notes of 2026-12-13 (section 5, "Parts"). AutoNoot, from the same notes, is in Stage 6.

**Stage 5 - make it live**
- Sound card input.
- Looper and routing matrix, and the "Loop station" template.
- Launcher view and scenes.
- MIDI loop recording with takes, and capture. (Plain loop recording of notes comes in Stage 4.)
- Live effects: beat repeat, tape stop and glitch.
- Soft takeover, lock mode, panic button.

**Stage 6 - open it up**
- CLAP, VST3, LV2 plugins (including checking ZynAddSubFX works well).
- User-made native modules as drop-in files.
- Granular synth. (The SF2 player was moved up to Stage 4.)
- JACK, MIDI clock, Ableton Link.
- Freeze/bounce, stems.
- What the answers of 2026-12-17 asked for (section 19): level, pan, mute, solo and bypass for a group, pans that are added, putting parts together, tracks played by one module, makeup gain on the compressor of a link, and AutoNoot.
- What was asked for on 2026-12-18 (section 19): breaths for VocalNoot, and then UtaNoot. After that a piano, bowed strings, and an attempt at a build for Windows. JACK and Ableton Link are left out for now.
- What was asked for on 2026-12-21 (section 19): the answers to the review, the effects, the numbers of the pattern panel, LADSPA effects, and bowed strings that sound more real.
- What was asked for later on 2026-12-21: the output of a group (section 5), woodwind, brass and timpani (section 7), and the programs for Linux and for Windows as files that can be downloaded from the README.
- What was asked for on 2026-12-22: the Drone (section 7), after research, a design and three mockups.
- What was asked for on 2026-12-23: a slower default for the Drone and a button that is held for the beat repeat (section 7), and the version of the program from the tag in git (section 3).
- What was asked for later on 2026-12-23: the effects loop (sections 6 and 7), and then the marks on its box and the link that finds the return (section 7). After that, the pages of the list for adding a module (section 15). Then the Feedbacker (section 7), after research, a design and five answers. Then the versions of a module (section 5). Then the answers on the versions of a module (section 5), the timpani as a type of the tuned percussion with a sub-bass (section 7), and version 0.0.2 (S6.59). Before those, "up to 4 hours of tidy-up and low-priority fixes on the code": small faults from the list of the review were put right, and no requirement changed (S6.58 in the plan).
- What was asked for later on 2026-12-22: the output of a group as a connector (section 5), automation tracks (section 10), and a recording from the launcher that clears the song and keeps knobs and notes (section 11).
- What was asked for on 2026-12-24: kettledrums that are less like metal, an octave lower and with more sub-bass (section 7), buttons that stay held and can be kept down with Shift (section 7), record in the timeline that starts the song and keeps knobs and notes (section 11), the Rave synth, after research and a plan (section 7, `design/RAVE.md`), and the Bouncing Ball note effect, after research and a plan (section 7, `design/BOUNCING_BALL.md`). Later on that day: a browser that does not look through the source code of noot (section 15), and the EDM Bass, after research and a plan (section 7, `design/EDM_BASS.md`). In the evening of that day, after the user tried the EDM Bass: a list of effects that can be read (section 8), the EDM Bass two octaves lower and with more punch (section 7), more drum synths with a kit of metal that is hit (section 7, `design/DRUM_SYNTHS.md`), a review of all modules with a style guide for them (section 5: the style guide is part 4 of `docs/WRITING_A_MODULE.md` now), small tasks, and a point release on the morning of 2026-12-28.

**Later / maybe**
- Piano roll view.
- Touch screen support.
- Old tracker file import.
- Windows and macOS.
- MPE.
- Other tunings (Scala files, tuning for plugins and hardware). Master tuning can come earlier.
- Other scales as keys: pentatonic, blues, whole-tone, diminished and user-made scales.
- Surround / multi-channel audio.
- A blown pipe, from the same kind of model as the plucked string. (The bow and the hammer were moved up: see the piano and the bowed strings in section 7. The woodwind and the brass of section 7 are made from measured overtones, not from a model of the pipe.)
- Percussion of the orchestra that has no pitch: cymbals, bass drum, tam-tam, triangle and snare drum. A section of many string players as one module.

---

## 19. Decisions made

**First review**

1. **Naming:** "modulators" for modules that move parameters automatically (LFO etc.), "controllers" for knobs and sliders moved by hand.
2. **Groups in the song editor:** one combined lane and pattern by default, with an option to split it out.
3. **Chord following:** a pattern is flagged as following from a known point in the chord progression (its reference chord). The current chord's notes are shown while editing. Smart transposing is based on each note's place in the reference chord, guessing from the song's key where needed, with an advanced option to set mappings by hand.
4. **Changing rows per beat:** notes keep their timing. A warning is shown if making it coarser would lose notes.
5. **Link compressor/limiter:** an option on every link, off by default.
6. **Sample banks:** 8 x 16 is a way of organising, not a hard limit.
7. **Modulator patterns:** live on the modulator's own lane.
8. **LMMS:** nothing specific needed. A ZynAddSubFX module would be nice.
9. **Platforms:** Linux first, but keep Windows and macOS easy to add later.
10. **Live use:** yes, with a hands-on feel, including live audio looping into different effect chains and live MIDI loop capture.

**Second review**

1. **Recorded controller moves:** one lane per controller editor view.
2. **Smart transpose:** the rules in section 10 are agreed.
3. **Mixed time signatures:** polyrhythms should be supported.
4. **ZynAddSubFX:** used as an LV2 plugin, not built in.
5. **Looper and routing matrix:** two separate modules, with a template to set them up quickly.
6. **Launcher:** a view of the song editor, not its own workspace.
7. **Clip player:** a separate module from the sample player.
8. **Tuning:** other tuning systems are wanted.

**Third review**

1. **Polyrhythm:** the "one song clock, each pattern with its own length and an optional speed ratio" approach is agreed.
2. **Per-track rows per beat:** not for now. Keep it simple: each rhythm goes in its own pattern with its own rows per beat.
3. **Chords in other tunings:** the chord track is turned off for custom tunings.
4. **Making your own modules:** add a way to write native NootTracker modules in Rust.
5. **Audio channels:** mono and stereo only, for now.

**Fourth review**

1. **User-made native modules:** drop-in module files in a folder.
2. **Sample editor:** opened from inside the modules that use samples, and the same editor reused in each of them.
3. **Browser:** a side panel.

**Fifth review**

1. **Fonts:** Montserrat Light 300 across the program. Inconsolata Regular 400 for display boxes that need fixed-width text.
2. **Keys:** the modes of the major scale, and the harmonic minor, the melodic minor and their modes, are all valid keys.
3. **Key changes:** the key can change in the middle of a song.
4. **Blocks in the song editor:** how a block is drawn is configurable. The mini piano roll is an option, not the default. Name only is one of the options.
5. **Pattern variations:** a variation keeps the original (shown as ghost notes) and saves only the overwrites, so changes to the original update the variations. Shown as "MyPattern #1", "MyPattern #2" once a pattern has variations.
6. **Switch controller:** a toggle switch with an obvious indicator of what it is set to, not something that looks like a slider.
7. **Link gate:** a simple gate is an option on every link, off by default, like the limiter/compressor.
8. **Render fade-out:** a "with fade-out" switch when effect tails are on, fading out over the tail time.
9. **Render trimming:** silence at the end of a render is trimmed off automatically.
10. **Glitch effect:** a new effect that buffers a set amount of sound and moves small pieces of it around at random, by a set chance.
11. **Full-screen editing:** a key makes the editing area full screen in the song editor, pattern editor, module editor, mixer view and controller editor.
12. **History in save files:** save files include the undo history and snapshots, with a way to drop all undo information before a chosen snapshot.
13. **Save format version:** save files hold a format version number that goes up on breaking changes. Files in older formats can still be loaded.

**Fifth review - details confirmed afterwards**

1. **Rule-based blocks:** no general rule system. Blocks get a "variation order", and the launcher gets "next variation" and "random variation" follow actions.
2. **Block display:** name only is the default. Pitch displays are not redrawn "as heard". Pointing at a block shows a bigger preview.
3. **Key changes:** placed on the chord track, with an option to move the following chords by the same distance.
4. **Other scales:** pentatonic, blues, whole-tone, diminished and user-made scales are wanted later.
5. **Chords in the key:** listed in the chord progression editor, with "I ii iii IV V vi vii°" numerals for the standard keys.
6. **Variation details:** one level only, length and timing settings shared with the original, numbers that do not change, no variations for drawn curves.
7. **Fonts:** "fixed font size" means monospace. A heavier weight of Montserrat is allowed.
8. **Links:** fixed order of gate, limiter or compressor, then volume and pan. Link volume, pan, mute and gate level can be tagged and modulated.
9. **Full-screen editing:** the transport bar is hidden too. F11 for full-screen editing, F12 for performance mode.
10. **Render:** trimming can be turned off, stems are all cut at the same point, and random choices stay the same all the way through a render.
11. **History:** going back to a snapshot can be undone. Older snapshots are kept by default when history is dropped. Deleting snapshots is a separate option. There is a "save a copy without history".
12. **Old-format files:** a backup of the old file on first save, undo steps carried over where possible, and version numbers on presets, groups, setups, settings and each module's saved settings.

**Notes merged on 2026-12-04**

1. **Name on screen:** the program presents itself as "noot", with a small "n" (section 3).
2. **Circle of fifths:** a clickable wheel in the chord progression editor, turned to the home note of the song's key (section 10, "Chords").

**Notes merged on 2026-12-09** (from the first week of testing)

1. **Double click:** a double click on a module opens its full view. Shift and a double click, or Enter, opens its pattern (section 5). This replaces "double-clicking a module opens its pattern".
2. **Played module:** the note keys and a MIDI keyboard keep playing the last module selected that takes notes. The top bar names it and the octave (section 3).
3. **Note keys and typing:** the note keys are silent in columns that are typed into (section 8).
4. **Insert, Delete and full stop:** Delete takes a row out, as the pair of Insert. The full stop empties a cell (section 8).
5. **Record button:** red, beside play. In pattern mode it records notes: adding each time round (replace as an option), timing kept in the delay column, a snap window for notes played a little early, note-offs on letting go, a count-in of one bar. Nothing in song mode yet (section 8).
6. **Effect list:** a right click in an effect column lists the effects, and modules say which effects they understand (section 8).
7. **Solo:** the solo key works in the pattern editor on the module of the track. Solo keeps on every module the soloed sound goes through (sections 5 and 8).
8. **Browser:** modules are listed in groups by what they do (section 15).
9. **Synth:** envelopes drawn as shapes that are dragged, an octave setting, a longer release, presets. The bass of the starting setup is an octave down (sections 7 and 15).
10. **Full views:** a module can have a full view laid out to suit it, made from ready-made parts (section 5).
11. **Slices:** a sensitivity slider for finding hits, slices that can be selected and worked on one by one, a length for fades, and Reset, which keeps the markers. The note keys play the slices in the sample editor, the first slice is on C-4, and K adds a marker (M is a note key) (section 7).
12. **Side-chain:** the compressor gets a key input. Every side-chain input is called "key" (sections 6 and 7).
13. **Reverb:** one module with ten types: room, chamber, hall, plate, spring, cloud, shimmer, bloom, dungeon, cavern (section 7).
14. **Delay:** one module with characters that are switched on and can be combined: tape, digital, dub, duck, reverse. The digital one adds glitch that builds up with each echo (section 7).
15. **New effects:** fuzz and overdrive as modules of their own, a ring modulator, and a pitch shifter that can be swept while playing (section 7).
16. **Equaliser:** six bands, shown in the full view as sliders side by side with their frequencies underneath (section 7).
17. **Modulators:** linking an LFO to a parameter is made easy to find (section 7).
18. **Order of work:** all of this is built before the long file player: fixes to the editors first, then the record button, then the new modules. The SF2 player and the pitch shifter move up from Stage 6 to Stage 4 (section 18).

Already there, so nothing was added: keys to move the octave of the note keys, and the chorus module. Copy and paste in the pattern editor was a fault, not a missing feature.

**Notes merged on 2026-12-10**

1. **LFO:** a pulse shape, with a width (section 7).
2. **Random:** it becomes a shape of the LFO, with a smooth setting. There is no Random modulator of its own any more, and an old project is opened with an LFO in its place (section 7).
3. **New sources:** plucked string, tuned percussion, acid synth and FM synth (section 7).
4. **Arpeggiator:** the acid synth was to have an arpeggio, perhaps as something every source could use. It is the arpeggiator that was already planned: a module of its own that plays any source along a note link, not a section on every source. It is now built with the acid synth, and a source offers "Add an arpeggiator" (section 7).
5. **Groups of sources:** a switch between each source on its own tracks, and all of them played together as one sound. "Each on its own tracks" is what a group already did (section 5).
6. **More sources, from the suggestions that were asked for:** organ, chip synth, noise source, wavetable synth, and a clap, toms, a rimshot and a cowbell for the drum synth (section 7). A bow, a hammer and a blown pipe are for later (section 18).
7. **Order of work:** all of these are built after the SF2 player and before the long file player (section 18).

**VocalNoot**, then called "Vocal synth" (the same notes, designed in `VOCAL_SYNTH.md` and agreed on 2026-12-10)

1. **The kind of voice:** worked out as it plays, a buzz through a model of the mouth, so that it can be bent like a throat singer's. A synthetic singer, not a voice made from recordings.
2. **Languages:** English first. Other languages are written sound by sound.
3. **Steps:** the "ticks" of the brief are steps, whose length is a setting of the module (a quarter of a beat as it comes).
4. **Spaces:** a space is no gap, and a comma or a full stop is one step. This changes the brief, where a space was one tick.
5. **Tracks and keys:** in pitched mode a track can be given any slot, so two tracks can sing one slot in harmony. In fixed mode the first key is C-4, like the beat slicer, not the C3 of the brief, and it can be changed.
6. **A note for each syllable:** added to the brief, and built after slots with marks.
7. **Morph and Release** belong to the module, not to each slot.
8. **Names:** Morph, Release, Size, Effort, Growl, Overtone and Harmonic.

**Notes merged on 2026-12-11** (small things met while testing)

1. **A link from a modulator that did nothing:** an LFO was linked to a knob and the knob did not move until the program was started again. A link from a modulator must work from the moment it is made (section 7). One cause was found: with a module soloed, a modulator did not move the modules that came after the soloed one (section 5, "Things every module has"). The case in the note could not be made to happen again, so the tests now cover every way of making such a link.
2. **Selecting in the pattern editor:** the pattern stays still while a selection is dragged, and scrolls slowly at the top and the bottom edge (section 8). Before, it scrolled so fast that a few rows could not be picked.
3. **Groups:** a group is one box unless it, or something in it, is selected. It can be kept open. It moves as one thing (section 5). This replaces "a double click opens a group or shuts it": the double click now keeps it open or lets it shut.
4. **Order of work:** these are done first, before the SF2 player (section 18).

**Notes merged on 2026-12-13**

1. **Groups feel like one module:** a new group is played by one set of patterns, those of the group. Patterns can be moved and copied between modules and groups, and every module that is played notes can be told whose patterns it plays (section 5, "Parts").
2. **A name for the "pattern owner":** **part**. It is the word for what one player in a band plays. Mockup E03 shows it. Agreed on 2026-12-17.
3. **ADSR envelope:** started by the notes of another module, of a group, or of its own patterns. It has an inverse switch, for ducking (section 7).
4. **Envelope follower:** it can read the peaks, the RMS, or the strongest tone between two limits, and has an inverse switch too (section 7). It already existed for peaks, so it was extended and no second module was added.
5. **Voice tuner:** a source that plays a longer recording with its notes put on new pitches, drawn by hand or taken from a pattern (section 7, "AutoNoot details"). Mockups E01 and E02 were agreed on 2026-12-17, and it is now called AutoNoot.

**Answers of 2026-12-17** (to the questions that came with the notes of 2026-12-13)

1. **Mockups E01, E02 and E03** are agreed.
2. **Part** is the right name.
3. **A group has a level, a pan, mute, solo and bypass** for the group as a whole. Its pan is added to the pans of the modules inside (section 5, "Level, pan, mute, solo and bypass of a group").
4. **Putting parts together:** when two or more modules that go into a new group have patterns, the program offers to put them together into one part, with the tracks side by side (section 5, "Parts").
5. **VocalNoot** is the name of the module that was called "Voice tuner" in the draft. Later on the same day it became **AutoNoot** (see below, and section 7).
6. **AutoNoot, where the recording starts:** with the pattern, or on a note, as a switch. It starts with the pattern unless told otherwise. This is as mockup E02 shows it: the question itself was not answered.
7. **AutoNoot, where no note is held:** the nearest note of the key, or the nearest note if no key is set. The other two choices of mockup E02, as it was sung and silent, stay on the switch.
8. **AutoNoot, tempo:** it follows the tempo of the song, with a switch.
9. **AutoNoot, what it is for:** one voice, or one instrument that plays one note at a time.
10. **The dictionary of VocalNoot:** the CMU Pronouncing Dictionary is built in, and its licence is accepted. Its notice stays with it.
11. **The pan of a group, for a sound that goes through an effect inside it:** it moves the sound over to the other side, and does not only turn one side down (section 5).
12. **The pan of a link** is added to that of the module, like the pan of a group. An older project that uses both pans on the same sound will sound a little different (section 6).
13. **A track can be played by one module only.** Tracks that were put together start out that way (section 5, "Parts").
14. **Makeup gain** on the compressor of a link (section 6).

**Asked for on 2026-12-17, after AutoNoot was tried**

1. **Jumps:** go to a place in the recording, to sing a phrase again (section 7, "AutoNoot details").
2. **Layers:** one more track plays the same recording at another pitch, as two keys that are held together do (section 7, "AutoNoot details").
3. **Adding a track** has a button that is easy to see, beside the heading of the last track (section 8).
4. **Names:** the module that was called "Vocal synth" is **VocalNoot**, and the one that was called "VocalNoot" is **AutoNoot**. Both are in a group of their own, "Voice Manipulation", in the list for adding a module (sections 7 and 15).
5. **VocalNoot, more than one slot in a track:** the slot can be set in the track, so that a track for each slot is not needed (section 7, "VocalNoot details").

**Asked for on 2026-12-18: UtaNoot and breaths**

1. **UtaNoot:** a module based on VocalNoot that loads UTAU voice banks. It shares as much code and as much of the way it is used with VocalNoot as possible. It is to be simple to use, hide as much as it can and just work, and need not have every feature (section 7, "UtaNoot details").
2. **The bank is named, not copied:** the project names the folder or the zip file of the bank and holds nothing of it. Zip files are accepted.
3. **Kinds of bank:** Japanese and English first. The two banks it must work with were looked at before anything was built: all of their pieces can be read, and 99.7 % of the words of the dictionary can be built from the pieces of the English one. That bank does not name its pieces in the way that was expected, so the reading goes by the names a bank has and not by one fixed scheme.
4. **Breaths:** a comma is a pause with a breath in, and a full stop stays silent. A setting says how loud the breaths are, and an effect puts one in a row of a pattern. The same is done on VocalNoot, first (section 7, "VocalNoot details").
5. **The breath, after the first build was listened to:** it sounded a little too low and is to be shorter. It is brighter now, and about a fifth of a second long where it was about a third.
6. **A breath as a syllable:** where each note sings a syllable, the breath is a syllable of its own. It is shown as `(breath)` and not as a comma, in patterns and wherever else syllables are shown.
7. **The hiss of "s":** it sounded distorted. It is turned down, and a setting says how loud the sounds that hiss are.

**Asked for on 2026-12-18, later: two more sources and a Windows build**

1. **Piano**, and **bowed strings** that cover the violin, the viola, the cello and the double bass. Both are to sound as realistic as possible (section 7, "Piano and bowed strings details"). They come after UtaNoot.
2. **A build for Windows** is to be attempted. (Done on 2026-12-18 as far as it goes on a Linux machine: the program is built for Windows and was tried under Wine. On 2026-12-27 the user said that it has now been tested on Windows. Since 2026-12-25 it hosts VST3 plugins there: section 14.)
3. **JACK and Ableton Link** are not to be done for now.

**Asked for on 2026-12-18, in the evening: after the first builds were tried**

1. **The piano** sounds a bit too much like a plucked string. It is to be a little more like a piano ("maybe more percussive"), and what can be a setting is to be one (section 7, "Piano and bowed strings details").
2. **Three groups of inputs:** the list for adding a module has "Synths" for synthesised sounds, "Sample-Based" for inputs that load samples (the SoundFont player is one of them), and "Other Input" for now (section 15).
3. **Lyrics:** VocalNoot and UtaNoot get "Lyrics", which opens a notepad to paste lyrics into. Each line of it is one slot of "Slots and words".
4. **A language for UtaNoot:** English or Japanese, and no more. English sentences are turned into the Japanese sounds that are nearest to them, so that a Japanese voice bank can sing English lyrics roughly (section 7, "UtaNoot details").

**Asked for on 2026-12-19**

1. **Text that is squashed:** every text on the screen is to be checked, so that all of it fits (section 3).
2. **"A note for each syllable"** is how a new VocalNoot and a new UtaNoot start (section 7).
3. **An effect that changes the slot** of VocalNoot and UtaNoot. It was there already: `W` (section 7, "Pitched"). What was missing was item 2: the slot that `W` went to was still sung by its marks.
4. **More effect columns:** every pattern can be given more effect columns and have them taken away again, with one at the least (section 8).
5. **A sample recorder:** an output with an on-off switch that records into a sample slot of a module that plays samples (section 7, "Sinks").
6. **Ready for GitHub:** a full README and a manual, both with pictures of the screen.
7. After that: **a review of all the code**, for faults and for what can be better, and **how the program is given out**: one file to run for Linux and one for Windows, as small as they can be made.

**Asked for on 2026-12-21: answers to the review, and what was found in use**

Answers to what the review left open:

1. **A retrigger (stutter) repeats the effects of its row** with every time it plays the note again (section 8, "Effects").
2. **Trimming the start of a block** works as cutting a block does: the count of the times round goes on (section 10).
3. **Which findings are put right:** those of medium weight and above. The low ones are listed in the README as known limits.
4. **The licence:** an open source licence that is reasonable, one of the GNU ones or Apache. Apache 2.0 was taken: every library the program is built from allows it, and a module that someone else writes for the module interface may carry any licence.
5. **The notes of the review** are kept in the project (`design/review`).
6. **What a release needs on Linux:** glibc 2.35 and ALSA are fine.
7. **Plugins of other makers** may be tried in the program.

What was found in use:

1. **The piano** sounds very good. **The bowed strings** sound a little synthetic and are to sound more real (section 7, "Piano and bowed strings details"). UtaNoot with English words sounds good so far.
2. **LADSPA effects** are to be supported (section 14).
3. **Rows to the beat:** the plus failed on every pattern with notes. It is halved and doubled by its buttons, and the number can be typed. The other numbers of the panel were looked at for the step that is wanted most often, and all of them can be typed (section 8, "Basics").
4. **Vol and FX:** a drag up or down on the number changes the number. A drag on the note still selects and scrolls (section 8, "Editing").
5. **A delay on a row with a note-off** delays the note-off (section 8, "Effects").
6. **The effects were held against those of Impulse Tracker.** Set panning and retrigger are done now, and the others that make sense are earmarked. The effects are written down in one place, so that modules share them, with checks: the offset into a sample, for one, is only for modules that play samples (section 8, "Effects").

**Asked for on 2026-12-24, at night: the README, version 0.0.4, and VST3**

"Can you review the README.md - assume that everything has been heard and accepted. Once it's updated, can you tag and do a build/release. Then can you review how VST3 works - I tried loading the "Surge XT" VST, and all of the values were set to zero. Also, could the VST3 window by contained within the Noot window, instead of opening up a new wm window?" And a little later: "When you're done, or waiting on input, could you look at implementing Windows VST3?"

1. **Everything that was built up to then counts as heard and accepted.** The README no longer says of a sound that nobody listened to it, or that it was set by figures and not by ear, and it no longer lists such a sound as work to do. What a module does not do stays in the README as a limit. What was not tried because the machine for it was not there also stays: a Windows machine, another MIDI machine, a sound card with four outputs. (The Windows machine no longer: see 2026-12-27.)
2. **Version 0.0.4** is tagged, built and given out after that. It was first asked for the morning of 2026-12-28.
3. **VST3** (section 14): the settings of Surge XT all showed zero. The window of a plugin is to be inside the window of the program, if that can be done. VST3 plugins in the program for Windows are to be looked at.

**Asked for on 2026-12-25: the window of a plugin, more drum synths, version 0.0.5, and macOS**

"Keep Noot under wayland, the placement of new windows is awkward with Umbriel, is there a way to signify that the window open as a floating window so it doesn't go full screen, otherwise is there a marker you can set in the window's X properties that can be matched by Umbriel to make it float? In Windows, make it a window within noot, but can you have a switch to undock/dock the window? Commit as two commits, including an up-versioned release build (and local build). After that's pushed, can you investigate a MacOS build? If you cannot build locally, I can have access to a MacOS machine to try the build on, in which case attempt the work even if you cannot build locally." And a little later: "Wait - can you fix the projects folder, add groups to the drone and step sequencer panels, and build the three suggested drum synths before doing the build/release?"

1. **The program stays a Wayland program.** The window of a plugin on Linux stays a window of its own, and it floats (section 14).
2. **On Windows the window of a plugin is inside the window of the program**, with a switch that takes it out and puts it back (section 14).
3. **The Drone and the step sequencer** get groups in their panels, as the other modules have.
4. **The three other drum synths** that were suggested are built: an FM drum, an electronic drum and a kick (section 7).
5. **Version 0.0.5** is built and given out after that, and the program on this machine is built from it.
6. **A program for macOS** is looked at after that. If it cannot be built on this machine, the work is done all the same, and the user tries it on a Mac.
   - It cannot be built on this machine: there are no tools from Apple here, and they may be used on a Mac only.
   - The Rust code is checked for macOS on this machine (types and lints, with the tests), and what the reading of the code showed to be wrong for macOS is put right.
   - The README says how to build on a Mac, what to try there, and what a program for macOS does not have yet: plugins, real-time helper threads, the folders of macOS, an application with an icon, a download.

The folder for projects in the settings of the user pointed at a folder of the tests. It is the home folder again.

**Asked for on 2026-12-27: the wording about Windows, and automation from the rows of a pattern**

"Can you remove the parts that say it's never been ran on Windows, as it has now been tested. Next up to consider is automation tracks that can be added to patterns. Please consider deeply all of the ramifications, as there are going to be a lot of corner cases. Basically, I'd like to have tracks assigned project-wide to each letter of the alphabet, and can be added to any pattern, displayed as volume is currently - hex values from 00 to FF. Volume should be a specially assigned to 'V' (non-removably). Each letter can be associated with any number of controllers, the following will be configurable per association: min value, max value, gradient curve, inverse switch (if set, 00 will trigger max) - switches/buttons and anything with nominal values (e.g. reverb type) will be able to assign values individually (with one being the default for values not assigned). There should be a way of assigning ordered priorities per assigned pattern owner, however song-level automation tracks will always take precedence, and if these are currently playing, the track will be greyed out in the interface. There should be a way of switching on recording into song-level automation tracks when recording from the song editor (both timeline and launcher views). Please spend some time considering how all this would work - would we want another editor window for configuring this? Produce a design with mockups. If there any questions, raise an alert."

1. **The program for Windows has been tested on Windows by the user.** The README, the manual and the text in the downloads no longer say that it never ran there.
2. **Letters.** A design was asked for, not a build. It is in [design/LETTERS.md](design/LETTERS.md), with the mockups G01 to G05. The sections 8, 10 and 11 of this document change when it is built, and not before.
3. **Four answers of the user, given on the same day:**
   - With the switch for song-level automation tracks off, a recording keeps nothing of a knob that is turned.
   - Letters replace the parameter columns of a pattern. An old project is converted when it is opened.
   - Each letter has its own order of pattern owners.
   - The volume goes from 00 to FF. It went to 7F, and old patterns are converted.
4. **Later on the same day, after the first form of the design:** "Can you remove the requirement that 'V' is volume, as it doesn't make sense because volume is per track, but the letters are per-pattern. Keep the change that the maximum volume will be FF, and rename the volume column to 'vol' instead of 'V'. Past that, the defaults on the choices are fine. Can you also add a shift-click option in the assignation in the module editor (mockup G04) that will clear the letter before adding"
   - **The volume is not a letter.** It stays a column of each track, with the heading "VOL", and it goes to FF. V is a letter like the other 25.
   - **The choices that the design left open are decided as it proposed them:** a letter is edited on a tab of its own, "Letters". The words are "letter" and "letter column". The settings that letters moved go back to their knobs at each start of play. "Knobs to automation tracks" is off at first. A start in the song looks at the patterns that play there, and not at earlier ones, in the first build.
   - **A click with Shift on a letter in the menu of a knob clears the letter first.** Its other settings and its name go, and it then moves only that setting. Its columns stay in their patterns.
5. **Then, on the same day, the build:** "Yes - please continue with the implementation until completion, then do a full build/tag and push to github"
   - The letters are built as the design has them, steps 1 to 6 of its order of work, in version 0.0.6. Sections 8, 10 and 11 of this document say what they are. Section 10 of the design says where the build is not as the design first had it.

**Asked for on 2026-12-28: a fixed release, slots in the routing matrix, chords edited in place, a glossary**

"Add a switch to the ADSR envelope "Fixed release", and a knob with millisecond values. If the switch is off, the knob is greyed out; when it's on, then ignore the note-off coming from the input pattern and always trigger the release after the set amount, this should go from 0ms up to 1000ms.  After that, can you look at the routine matrix module - there should be assignable numbered slots, every configuration of the matrix can be saved to a slot, there will also be a knob that selects saved configurations.  After that, can you update the chord editor such that chords can be edited in place.  Continue the work as far as you can without input - alert me if you need an answer to a question."

And a little later: "Once you're free, can you create a file "GLOSSARY.md", and bring together short definitions for all of the technical terms for parts of the tracker (track, module, etc) into one file."

1. **The ADSR envelope has a switch "fixed release" and a knob "release after"** (section 7).
   - The user's answer: the time of the knob counts from the start of the note. A time shorter than the attack cuts the attack short, and at 0 ms the envelope does not start.
   - Each new note starts the time again. A stop of all notes lets the envelope go at once.
   - The knob is grey while the switch is off, and it still turns. This goes for every knob that is in the group of a switch of the same name: the knobs of the tape of the Delay are grey while its tape is off.
2. **The routing matrix has eight slots, and a setting "slot" that selects the one that plays** (section 11, "Live audio looping").
   - The user's answer: a slot stays as it was saved. A change to a square while a slot plays goes into the grid, and "slot" goes to "off", as with a preset.
   - A click on an empty slot saves the grid to it. A click on a saved slot plays it. A click with Shift saves over a slot. The menu of a slot saves to it or clears it.
   - What is saved is what the grid shows. So with a slot playing, a save to another slot copies that slot.
   - In a letter column the value of a cell is the number of the slot: 03 plays the third slot, and 00 plays the grid.
   - While a slot plays, it has every square. What else moves a square is not heard until "slot" is at "off".
   - Where a letter, an automation track or a modulator selects the slot, a change by hand to a square goes into the grid as it is, and the slot plays on. The status line says so.
   - The save format is 48. A project of version 0.0.6 opens with its grid and nothing saved. Version 0.0.6 does not open a project that this version saved.
3. **Chords are edited in place** (section 10, "Chords"). The user chose all four ways that were offered: type a new name on the card, select a card and pick a chord from the key or the circle, drag a card to another place, and type a new name on a chord of the song.
   - A selected card stays selected after a chord is put in its place, so that another chord can be tried there. A click on the selected card lets it go.
   - A chord that is typed in the place for a new chord goes on the end, also while a card is selected.
   - A card that is let go away from the cards stays where it was.
   - What is typed that is not a chord changes nothing, and the status line says how a chord is typed. Escape leaves the chord as it was.
4. **`GLOSSARY.md` has short meanings of the words for the parts of the program.**
   - The words are in groups, by the part of the program: the window, modules, patterns, the song, chords and keys, samples and voices, recording and loops, controllers, projects and files, time and sound.
   - One group has the words of the code and of the design documents.
   - The last group lists the words that have more than one meaning, such as slot, track, loop and scene.
   - A new part of the program that has a name of its own gets a line in the glossary.

**Asked for on 2026-12-29: the button "Put in the song" whole**

"fix the "Put in the song" button being cut off"

1. **The button "Put in the song at bar N" of the chord progression editor is whole in a window 1280 points wide** (section 10, "Chords").
   - Where the row is short of room, the name of the progression is narrower. Where that is not enough, the play button says "Play".

**Asked for on 2026-12-29: a dry way in the effects loop, and a beat slicer that keeps to the tempo**

"Can you update the effects loop such rather than always playing the dry input completely dry, there is a "dry FX" loop which is applied to that - make it obvious that this is the 'dry' FX loop, and the existing FX loop is the main one.  Next up is updating the features in the beat slicer. Want the following features: 1) Add a "sync to BPM" switch which will stretch the sample to fit the BPM of the song, add a "preserve pitch" flag which will switch between slowing down/speeding up the sample, or applying a stretch effect (please do some research on the best way to acheive this, but likely this will involve code reuse from the granular synthesizer. Changing the BPM of the song will re-apply this automatically. 2) When selecting one or more slices in the sample editor, there will be a button "extract", which will create new slots with one slice per slot. When playing with a slot with exactly one slice, the notes will pitch the sample up or down (in the same way as the sample player). 3) Add a "Quantize" switch which stretch/contract slices such that each slice marker falls exactly in place with the BPM of the sample. Can you consider the above requirements, and raise an alert if there are any substantial questions, otherwise proceed with implementing, building a new release, and pushing to github"

No question was substantial. What was decided without asking is written under each item.

1. **The effects loop has a second way round, for effects on its dry sound** (section 11, "Live effects").
   - It has an output "dry send" and an input "dry return". With a link to the dry return, what comes back there is the dry sound. With none, the dry sound is the sound as it came in, as before.
   - On the box the two ways are named: "DRY FX" at the left under the box, and "MAIN FX" at the right. The ports of the main way are called "main send" and "main return".
   - Decided: while the button "Cut/fx" is held, the output is only what comes back from the main effects. The dry sound still goes out by the dry send, so its effects go on as they were for when the button is let go.
   - Decided: a link from an effect back to the loop goes to the dry return where the effect gets only what left by the dry send, and else to the main return.
   - The two ways come back in step, also where the effects of one are later than those of the other.
2. **The beat slicer keeps its slices to the tempo of the song** (section 7, "Beat slicer").
   - A switch "sync to tempo": a slice lasts as many beats of the song as it has beats of the loop. A change of the tempo is heard at once, also in a slice that is sounding.
   - A switch "preserve pitch". Off: a slice is fitted by its speed, and so changes its pitch, as a tape does. On: it is stretched, and keeps its pitch.
   - Decided: the tempo of the loop comes from a setting "beats", as in the clip player. At 0 the program works it out from the length of the loop.
   - Decided: the program says "tempo" and not "BPM" in every other place, so the switch is called "sync to tempo".
   - Decided: with "preserve pitch" on, the setting "pitch" changes the pitch of a slice that is fitted, and not how long it lasts.
   - What the research found (asked for with "please do some research on the best way to acheive this"): a plain stretch of grains, as the granular synth and the clip player make, plays a drum hit twice when it slows a loop down, and loses hits when it speeds one up. The method that ReCycle, the Beats mode of Ableton Live and the slice modes of other programs use fits here, because the slicer knows where the hits are: play each hit once as it was recorded, and make up the time between two hits. So the stretcher of the clip player is used again (`noot_dsp::stretch`), with three additions: it starts again at each marker, no grain after the first starts inside the hit (its first 20 ms), and no grain plays the hit of the next slice. A slice that must be shorter is not squeezed: it is cut off, as those programs do. A phase vocoder was not used: it smears hits, and it needs much more code and processor time.
   - Limits: at less than about half the tempo of the loop, what rings after a hit flutters. A slice of less than about 60 ms is not stretched: it plays once and leaves silence. The sound was measured in tests and was not listened to.
3. **Slices go to slots of their own, and one slice is played by pitch** (sections 7 and 13).
   - The beat slicer has sixteen sample slots, and a setting "slot" that says which of them the notes play. A letter can move it.
   - A button "Extract" in the sample editor puts each selected slice into a slot of its own: the next empty slots of the module, in the order of the slices. It is one undo step. The loop stays as it is.
   - A sample with no slice markers is one slice. The notes play it as a sample player does: the first note plays it as it was recorded, and other notes play it higher or lower.
   - Decided: "sync to tempo" and "quantize" do nothing to a sample with no slice markers. A single hit has no tempo of its own, and the settings are for all slots of the module.
   - Decided: with no slice selected, or with too few empty slots, nothing is done and the status line says why.
4. **A switch "quantize" puts each slice marker on a grid of the tempo of the loop** (section 7).
   - Each slice lasts a whole number of places of the grid: the nearest to what it has, and at least one. A slice that is too short is made longer and one that is too long is made shorter, by tape speed or, with "preserve pitch" on, by the stretch.
   - A setting "quantize grid": 1/4, 1/8, 1/16 or 1/32. It starts at 1/16.
   - With "sync to tempo" on, the grid is that of the tempo of the song.
   - Decided: the markers in the sample editor do not move. The slices are fitted while they play, so the switch can be turned off again.

**Asked for on 2026-12-30: a vocoder, a steelpan, a speed knob for the beat slicer, a drum machine of samples, and the design of a sample editor with a stem separator**

"New tasks: 1) Create a vocoder module. I'd expect it to have two inputs (carrier and modulator, see if there are more snappy standard names?) and an output. Do some research on more advanced features and parameters.  2) Add Steelpan to the instruments in the tuned percussion module  3) Update the beat slicer with a new knob - this will have 5 values: off, "*2", "/2", "*2 (stretch)" and "/2 (stretch)" - see if you can find better consistent names, those are a bit confusing! *2 will pitch down by an octave, /2 up by an octave, "*2 (stretch)" will stretch to double the length without affecting pitch, "/2 (stretch)" will half the length without affecting the pitch.  4) Do some research on public domain sample sets for classic drum machines, or popular drum sounds, if you can find 2 or more, then create a sample-based drum machine that loads these drum sets (embed these in the program, compressing if possible), use a note layout consistent with the existing drum synth (change the drum synth if necessary!), you should also create a new category 'drums' in the 'add module' screen.  5) Create a new editor - "Sample". This will be accessible by any module that can load a sample, and is able to assign samples to any of these from the editor. It will look like a traditional sample editor, able to cut, paste, normalise, reverse and split samples - when splitting, the parts can be assigned to a new or existing slot in any sample-based module. Please do some research on any other features that would be useful. The last feature of the sample editor, I'd like you to spend some time researching - that is stem separator, this would allow you to load a full song, separate the sounds, and cut them up to be loaded into slots of modules. Look at existing art, see if there are existing projects with compatible licenses we could use within noot instead of re-inventing, think about features that would be useful, for example it should detect the BPM of the input sample and allow you to set the BPM of the song, and I'd like a 'snap' feature that detects beats within the track, and 'snaps' cut points to those parts when editing, potentially have a "detect bars" feature that allows you to automatically split based on 'bars' in the music (simply count the number of beats and partition). Please spend extra time researching and coming up with a design/plan. Do the first 4 tasks first, then come up with some mockups of the new sample editor with stem separator features. Keep going until you have mockups, waiting for limit resets if necessary, if there are any blocking questions, then raise an alert. Tell me if you don't think the stem separator feature would be acheivable in a useful way, as I am aware it's a complex task."

One question was asked at the start, how to record the work in git. The answer: one commit for each task on main, pushed when the full check passes, with no tag and no new downloads. What was decided without asking is written under each item.

1. **The tuned percussion has a steelpan** (section 7, "Tuned percussion").
   - It is the last position of the "type" switch.
   - A note has its octave and its twelfth in tune, as the tuner of a pan makes them. The two grow for a moment after the stroke, and more so in a note that is struck hard: that bloom is the sound of a pan.
   - "strike at": the middle of a note gives the most of the note itself, and its edge the most of its overtones.
   - Decided: a pan has no tube, so the setting "tube" is how much the notes beside a note on the pan ring with it. These are the fourth and the fifth above it.
   - Limits: the model is the same as that of the bars, a set of tones that ring and die away. The bloom is made of two tones at one pitch, and not of steel that bends. The sound was measured in tests and was not listened to.
2. **The beat slicer has a setting "speed"** (section 7, "Beat slicer").
   - It has five positions: "normal", "half (tape)", "double (tape)", "half (stretch)" and "double (stretch)". They are the five that were asked for, in that order: off, "*2", "/2", "*2 (stretch)" and "/2 (stretch)".
   - By tape, half the speed is twice as long and an octave lower, and double the speed is half as long and an octave higher. By stretch the pitch stays.
   - Decided, the names: what is halved or doubled is the speed, which every position says in one word. "(tape)" says that the pitch goes with it, as the help of the module says of "preserve pitch": "as a tape is". "(stretch)" was asked for. "*2" was the length, so it is "half".
   - Decided: the setting is on top of "sync to tempo", "quantize" and "pitch". In sync by tape speed, "half (stretch)" keeps the pitch that the tempo gave the slice.
   - Decided: at "double (stretch)" a slice of a loop is cut off where the next begins, as a slice in sync is that must be shorter. A sample with no slice markers has no next slice, so it is made shorter as a whole, and all of it is heard.
   - Decided: the setting also works on a sample with no slice markers, at the pitch of its note.
   - A turn to a tape position is heard at once. A turn to a stretch position is heard from the next note on.
3. **A vocoder** (section 7, "Vocoder"). Its design, with what the research found, is `design/VOCODER.md`.
   - It has two inputs and one output, as asked.
   - The question was whether there are shorter standard names than "carrier" and "modulator". There are none. "Carrier" is the name in almost every vocoder. The other input is called modulator, program, speech, analysis or mic.
   - Decided: the inputs are "voice" and "carrier". In this program a modulator is a module that moves knobs, such as an LFO, so a port with that name would say the wrong thing. The help says that other vocoders call the voice the modulator. The name is one word in the code and is easy to change.
   - Each input has its name beside its port on the box, also the first one.
   - The advanced settings that the research found in other vocoders and that are built: the number of bands, their range and their width, a formant shift, attack and release, a freeze, a gate ("threshold"), "emphasis", a hiss for the s and the t of the voice ("sibilance"), the highs of the voice passed through ("highs"), bands to the left and to the right ("spread"), and a wave inside for the carrier.
   - Decided: with nothing linked to the carrier input, the wave inside is the carrier. No switch is needed for it.
   - Left out: a level for each band, a patch field between the bands, a carrier that follows the pitch of the voice, and a mode by FFT. The design says why.
   - Limits: the wave inside plays one note and takes no notes from a pattern. The module was measured in tests and was not listened to.
4. **A drum machine of recorded drums, and the group "Drums"** (section 7, "Drum machine"). Where each sound is from: `crates/noot-modules/kits/README.md`.
   - The research found four sets of classic drum machines and one of real drums that are in the public domain (CC0): more than the two that were asked for. So the module was built, with five kits.
   - Decided, the kits and their names: "analog 1980" (16 sounds, recorded from a Roland TR-08), "analog 1981" (8, from a Behringer RD-6), "rhythm box 1978" (10, from a Roland CR-78), "modern analog" (21, from an Arturia DrumBrute) and "acoustic" (19, real drums, from the samples of Sonic Pi). The names in the program name no maker and no machine. The credits name them.
   - Left out, because their sounds are copies of the memory of a machine or their source is not clear: the drum machines of 1983 and after that play samples (the TR-909 and TR-707 kind, the LinnDrum, the DMX), and the Simmons drums.
   - The sounds are inside the program, as asked, packed with Ogg Vorbis: 660 KB for all five kits. Decided against the four-bit packing of the first piano: it adds a hiss that is louder than a hat in the low part of the sound.
   - The notes are those of the drum synth, as asked: C kick, C sharp rimshot, D snare, D sharp clap, F, G and A the toms, F sharp the closed hat, G sharp the cowbell, A sharp the open hat. Decided: E is one more piece of percussion and B is the cymbal. The drum synth has no drum of its own there, so a pattern for one plays on the other. The drum synth was not changed.
   - Decided: the notes below C-5 play the first set of a kit, and the notes from C-5 up its second set: the congas, the maracas, a second kick and so on. A note of the second set that the kit has no sound for plays the first set.
   - Decided: a note that the kit has no drum for is silent. Two things are borrowed: a kit with two toms plays its low tom four semitones higher as the middle tom, and in "analog 1981" E plays the clap, as E does in the drum synth.
   - Decided: each group of drums has "pitch", "decay" and "level", as the metal drums have. At the top of its range the decay changes nothing.
   - Decided: in the kit of real drums a note at less than half its force plays the recording of a soft hit.
   - A new group "Drums" in the list for adding a module, as asked, in a column of its own. It has the drum machine, the drum synth, the metal drums, the FM drum, the electronic drum and the kick. "Other Input" and "Voice Manipulation" share the last column.
   - Limits: the sounds of four kits are from the previews of Freesound, which are packed, because the files as they were uploaded need an account. The module was measured in tests and was not listened to.
5. **The editor "Sample", with a stem separator: research, a design and mockups.** Nothing of it is built. The design is `design/SAMPLE_EDITOR.md`, and the mockups are H01 to H05.
   - What was asked for is in the design as asked: an editor of its own that every module with a sample reaches, the usual edits, a split whose parts go to a new or an existing slot of any sample module, a whole song that is loaded and cut up, its tempo found and set, a snap to the beats, and a split by bars that counts the beats.
   - What exists: the present sample editor has the edits, the slice markers and "Extract". The new parts are a tab, the bench, "Send", and the grid of beats and bars.
   - Decided in the design, for the user to confirm: the editor is a tab "Sample", and the editor inside the module editor goes. A sample that is in no slot lies on "the bench". "Send" takes the place of "Extract". A "slice" and a "slice marker" keep their names. The editor does not stretch: the beat slicer does that as it plays.
   - Decided: the tempo that is found is shown and can be corrected: half, double, tap, a typed tempo, "the selection is N bars". Bars are counted from "bar 1 here", as asked. The grid is steady, or it follows the beats that were found.
   - Decided: one snap at a time: off, zero crossing, hits, beats, bars, slice markers.
   - **The stem separator, as asked ("Tell me if you don't think the stem separator feature would be acheivable in a useful way").** A separator as good as those of the large programs, inside this program, is not achievable: the trained models have no licence that lets the program carry or fetch them, and they are 80 to 300 MB. What is achievable: stems as lanes, stems from files that another program made, and two built-in splits that are named for what they do ("hits and tones", "centre and sides"). A model file that the user loads (Spleeter, four stems, older and with no highs above 11 kHz) can be promised only after a test of half a day.
   - The existing projects that were looked at: the code of Demucs, Spleeter and Open-Unmix is free (MIT). The limit is the licence of their trained models. For the tempo, the method of librosa (ISC) is written again in the program on the crate `rustfft`.
   - The seven questions of the design were answered the same day: see "after the review of the mockups" below.

**Asked for on 2026-12-30, later that day: seven more tasks, for after the mockups of the sample editor**

"Can you add the following tasks to the queue to do after the mockups are created, can you do those while waiting for me to review the mockups? 1) Add a "Stereo Spread" effect, which widens the input sound across a stereo range - do research for this, start with this article: https://splice.com/blog/stereo-widening-techniques/  2) Review how the reverb effects work with lower frequencies, they sound great with most sounds, but with very low bass/subass I'm getting a metallic sound (this is particularly audible with the bloom filter). 3) Implement 2 new reverb effects - dungeon and cavern. Dungeon will add a subtle sub-bass swell and dampen with a progressive low pass filter instead of using the volume. Cavern will add a much larger sub-bass swell, but not apply the low pass filter and should aim to maximize the 'room size' with a swirling stereo effect - use the hall reverb with maximum room size as the base, but go much larger. 4) Add a waveshaper effect module 5) Add a notch filter effect module 6) Add a lo-fi degradation effect module, this will simulate tape degragation, but investigate other settings that might be applied, it should be fairly tunable. 7) Create a new class of modules (with tab in "add module") - visualizers, do some research on what to build, and try and build at least 4; an oscilloscope and some sort of spectrum analyzer seem a good start, mostly aim for useful ones, but at least one or two "eyecandy" visualizers would be good. These modules will essentially be pass-through effects with a window displaying the visualizer instead of the usual knobs - you should be able to scale the size of these by dragging. As before, try and go as far as you can before asking questions, as I may not be around until tomorrow. Raise alerts if you need input"

These seven are in the queue behind the five tasks above. The work on them started when the mockups of the sample editor were written. What was decided without asking is written under each item, as it is built.

1. **A stereo spread** (section 7, "Stereo spread"). The research started from the article that was named, which has four ways to widen a sound: the Haas effect, an EQ of the side, panning that moves, and plugins made for it.
   - Built: the Haas effect (the type "Haas"), the EQ of the side ("side high gain"), and what the plugins of the article do: a difference between the sides that is made from the middle (the types "diffuse", "delay" and "detune").
   - Not built: panning that moves. It is another effect, and a modulator on the pan of a link does it now.
   - Decided: the three types that make the difference from the middle leave the middle alone, so the two sides added to one give the sound as it was. The research found that this is what the better wideners do. "Haas" can not do that, and the help says so.
   - Decided: "mono below" (120 Hz at first), so that a new stereo spread does not move the bass to one side.
   - Decided: the sound is turned down a little as "spread" goes up (3 dB at the top), so that it stays as loud as it came in. It has no volume knob.
   - Decided: it is a module of its own beside "Stereo width", which stays the plain tool. It is listed with the modulation effects, as the chorus is.
   - Left out of what the research found: a guard that holds the difference below the middle, a high cut of the made-up side, and a width for each band.
   - Limit: it was measured in tests and was not listened to.
2. **The reverb and low notes** (section 7, "Reverb"). The review found two faults, and both are fixed. It was done by reading the code and by measuring, and not by ear.
   - Fault 1, in every type. A space was made of echoes that go round, 11 to 17 ms long in the room and 25 to 37 ms in the hall. An echo that goes round rings only at the pitches that fit its length. Below about 100 Hz those pitches are few and far apart. So a bass note rang on at the nearest of them and not at its own pitch, as a struck piece of metal does. Measured, with 42 notes from 32.7 Hz to 107 Hz: in the room, half of the notes rang on more than 220 cents away, and some an octave away. In the hall, one note in ten rang on more than 170 cents away. The level of the tail also changed by up to 24 dB from one note to the next.
   - Fix 1. The low end of what goes into a space now goes round eight long echoes of its own (97 to 199 ms in the hall), and what comes out of each goes into all of them. Together they are 1.2 seconds long, so the pitches they ring at are less than 1 Hz apart. The rest of the sound goes round the echoes as before. Where the two part depends on the size of the space: 130 Hz in the hall, 290 Hz in the room, 65 Hz in the cloud.
   - Measured after: in every type, nine notes in ten ring on within 70 cents, which is as near as a note of half a second can be told. The level of the tails changes by 11 to 12 dB. The low end comes out as loud as the middle, within 3 dB.
   - Fault 2, in the bloom. Its swell brought the sound in twelve times, at even steps. Half way, a step is 26 ms. Every frequency that fits a step a whole number of times (the multiples of 38 Hz) came back 20 dB louder than the ones between, so the bloom rang at 38 Hz and its multiples, whatever was played. This is why the bloom was the worst.
   - Fix 2. The twelve steps are uneven now, and some bring the sound in upside down.
   - What changes for the ear: the middle and the top of every type are as they were. The low end of every type is different: it rings at the pitch of the note, and it is no longer louder on some notes. A project that used a reverb on bass will sound different, and this is the fix that was asked for. No new version of the module was made, because 1.0.0 is not tagged.
   - Limit: this was measured and was not listened to.
3. **Two more types of reverb: dungeon and cavern** (section 7, "Reverb"). They are the last two positions of "type", so the positions of the other eight are as they were.
   - Dungeon, as asked ("dampen with a progressive low pass filter instead of using the volume"): the level of its echoes falls four times slower than the decay time says. A low pass in each echo does the rest: it takes more off the top each time round, so the tail gets darker as it rings. "decay" is the time in which the top is 60 dB down. "damping" is where the top starts: 4 kHz with none, 250 Hz with all of it, 1.3 kHz as a new reverb has it.
   - Cavern, as asked ("use the hall reverb with maximum room size as the base, but go much larger", "a swirling stereo effect", "not apply the low pass filter"): its echoes are four times as long as those of the hall, which is twice the biggest hall, and eight times with "size" right up. It is smeared on the way in, so that the long echoes are a wash and not single echoes. Each echo wanders to the other side and back in 5 seconds, each at a place of its own on the way. Its level falls as the decay time says.
   - The sub-bass swell, as asked ("a subtle sub-bass swell", "a much larger sub-bass swell"): what is below 80 Hz comes into the long echoes of the low end again and again, in twelve uneven steps, over 0.6 seconds in the dungeon and 1.5 seconds in the cavern. Measured with a note of 50 Hz and the character right up: a second after the note, the dungeon is 5 dB louder than with no swell, and the cavern 31 dB louder.
   - Decided: "character" is how much the sub-bass swells, because that is the thing that belongs to these two types. At 0 there is no swell. So the two have no first reflections of their own.
   - Decided: the swell is made from the sub-bass that the sound has. A sound with nothing below 80 Hz gets no swell. A swell that makes sub-bass for any sound (an octave below it, or a rumble that follows its level) is another effect, and it was not built. This was a question for the user. It was answered on 2026-12-31 and built: see "Asked for on 2026-12-31" below.
   - Decided: "movement" also sets how fast the echoes of a cavern wander: there and back in 5 seconds with none, in 1.5 seconds with all of it. The low end does not wander: a bass that moves from side to side is hard to listen to.
   - Decided: a dungeon is turned down by 4 dB, because a space whose level falls slowly holds more sound. Hiss then comes out 4 dB quieter than it went in, and a sound from the middle as loud as out of a hall.
   - Limit: both were measured in tests and were not listened to.
4. **A waveshaper** (section 7, "Waveshaper"). The research gave twelve curves and ten settings that such effects have. Five curves and seven settings were built.
   - The five curves are the ones that differ most from each other: "soft" (a ceiling, from a round bend to a flat cut), "fold", "rectify", "harmonic" (a Chebyshev curve: a full-level tone becomes one overtone) and "dead zone".
   - Decided: one knob, "shape", is the thing that belongs to the type, as "character" is in the reverb. So one curve covers what would be two or three: the soft curve with its shape right up is a hard clip, and the fold goes from the fold of a triangle to the fold of a sine.
   - Decided: "bias" in place of curves of their own for a valve and a diode. A soft curve with bias gives the uneven halves that those have.
   - Decided: the curve always runs at four times the sample rate. There is no setting for quality.
   - Decided: silence stays silence. What the curve gives for silence is taken off, also with bias, and a steady push to one side is filtered out.
   - Decided: the settings are named as those of the distortion, but for "high cut", which is the name that the style guide has for it.
   - Not built: a picture of the curve in the panel. The parts that a panel is made of have none that draws a curve. Not built: a curve that the user draws, steps (the bit crusher has them), a level that sets itself.
   - Limit: it was measured in tests and was not listened to.
5. **A notch filter** (section 7, "Notch filter"). A module of its own, and not a fourth type of the filter: the filter has "cutoff" and "resonance", and a notch needs a width and a depth.
   - Decided: the width is in octaves between the two points that are 3 dB down, from 0.02 (a hum) to 4. The research gave "Q", which is the same thing upside down and is harder to read.
   - Decided: "cut" from 0 to 60 dB. At 0 the module does nothing. At 60 the frequency is all but gone.
   - Decided: "notches", 1 to 8, at the overtones of the first, each as wide in Hz as the first. This is for a hum, and with a modulator on "frequency" it is a comb that moves. The research gave up to 16: 8 are enough for a hum of 50 Hz up to 400 Hz, and 16 would cost twice the work.
   - Decided: "spread" in semitones puts the notches of the right side above or below those of the left. At 0 both sides are the same.
   - Decided: the frequency glides to a new value in about 20 ms, so that a turn of the knob or a modulator makes no click.
   - Not built: a mode that follows the notes of a pattern, a sweep of its own (a modulator does that), a setting that turns the notch upside down into a peak.
   - Limit: it was measured in tests and was not listened to.
6. **A lo-fi effect** (section 7, "Lo-fi"). The research looked at what a tape does, and at what else makes a sound old: a record, the mains, an old sampler, a telephone, a lossy file.
   - Built, in the order the sound goes through them:
     - Tape speed: "wow" (0 to 50 cents, 0.1 to 5 Hz) and "flutter" (0 to 20 cents, 4 to 30 Hz), with "random" from an even swing to a path that wanders. The sound is read from a moving place in the last tenth of a second, on a smooth curve through four frames.
     - Tape: "drive" (a soft curve between a lift of the high end and the same cut, so that the high end bends first), "head bump" (0 to 6 dB at 80 Hz), "low cut", "high cut", "dropouts" (up to two in a second, of 20 to 200 ms and up to 20 dB, and the high cut comes down with them).
     - Noise: "hiss" and "hum" (each -60 dB, which is none, to -20 dB), "mains" (50 Hz or 60 Hz: the hum is that tone with two overtones), "crackle" (up to 40 crackles and 3 pops in a second).
     - Digital: "bits" (4 to 16) and "sample rate" (1 to 48 kHz), as the bit crusher has them, with nothing that smooths the steps.
     - "stereo" (the wow and flutter of the right side run behind those of the left by up to half a round, and each side has more noise of its own) and "mix".
   - Decided: 8 presets, though the style guide says that an effect needs none: 18 settings are many, and the presets show what the groups are for. "Cassette" (a new module), "Studio tape", "Worn cassette", "Broken deck", "Old record", "Old sampler", "Telephone", "Radio".
   - Decided: every part can be turned right off, and with all parts off the sound comes out as it went in.
   - Decided: the noises sound only while a sound comes in, and for half a second after it. A hiss that never stops would be heard when the song is stopped, and no rendered file would end in silence.
   - Decided: "drive" is a share and not dB, as in the overdrive: at 0 the tape changes nothing. A sound at half level stays about as loud at any drive, so there is no volume knob.
   - Decided: a new one is mild: 6 cents of wow, 2 of flutter, a high cut at 10 kHz, a hiss at -56 dB, a dropout every 5 seconds of 1 to 2 dB. "stereo" starts at 10 %: with more, the wow moves a sound from side to side, because the sides are then a fraction of a millisecond apart.
   - Not built: a model of the magnet of a tape (the known one is far more work for the processor than the whole rest; a program that has it is under the GPL, and no code was taken from it), the artefacts of a lossy file (they need blocks of sound, so the module would be late), a tape that stops, print-through, the wear of a record that grows with the level.
   - Limit: it was measured in tests and was not listened to. The figures for the crackle and the dropouts are estimates: no source gave them.
7. **Visualizers** (section 7, "Sinks", "Visualizers as modules"). The research looked at what the visualizers of other programs show, and which of them a player uses while a song is made.
   - Built: six modules. Four tools: "Oscilloscope", "Spectrum", "Spectrogram" and "Stereo scope". Two pictures to look at: "Sunburst" (rays round a ring that beats with the low end) and "Ridges" (lines one behind the other, like a row of hills).
   - Decided: the program draws the pictures, and a module only passes its sound on. A module says that its sound is drawn, and the engine keeps the newest 65,536 frames that left it.
   - Decided: the picture is on the box in the place of knobs, at every zoom of the floor. It is in the panel once more, over the settings.
   - Decided: the bottom right corner of the box is dragged. A box is no smaller than the box of another module (164 by 103) and no larger than 1600 by 1200. One drag is one step to undo.
   - Decided: the settings of a picture are settings of the module. So a project keeps them, and a modulator, a letter or a controller can move them. They change the picture only, never the sound.
   - Decided: the picture shows the sound after the volume and the pan of the visualizer, as its meter does.
   - Decided: the name "Spectrum", and not "analyzer" or "analyser". The page of the list is "Visualizers", as the request spells it. It is before "Plugins".
   - Decided: the spectrum adds up the power of the two sides, and not the two sides. So a sound whose sides work against each other still shows.
   - Decided: the spectrum has a tilt of 4.5 dB for each octave at first, as the meters of other programs have, so that music is about level across the picture. At 0 it shows the true levels.
   - Decided: one list of colour sets for the spectrogram, the sunburst and the ridges: fire, ice, rainbow, grey.
   - Decided: small print on a picture is drawn larger when the floor is zoomed out, so that a minus sign is not lost.
   - Not built: a level meter, a loudness meter and a tuner as modules (the mixer view has the meters of the main output). A picture in a window of its own, or one that fills the screen. Pictures that follow the bars and beats of the song.
   - Limit: the pictures were looked at in pictures of the program with a made test sound, and not with music. What a picture costs the processor was not measured.

**Asked for on 2026-12-30, after the review of the mockups: build the sample editor**

"Mockups are approved, and I've reviewed the design for the sample editor and added answers. Can you begin the work on that, continue as far as possible pausing for limit resets."

The answers were written into section 10 of `design/SAMPLE_EDITOR.md`. In the words of the user:

1. The tab "Sample" replaces the present editor, or both stay? "replace"
2. Is a song on the bench saved inside the project? "Save in temporary files, with the option to make permanent in the project when saving."
3. Is the test of a model file wanted? "yes, please test"
4. Is the program ever to download a model itself? "Yes, but issue a warning and require https, never automatically download without user's consent."
5. Is "a command" wanted, which runs a separator that the user has installed? "Both - default to spleeter with user-driven download, but detect if demucs is installed, and offer both if found."
6. MP3 files need a new crate. Is that wanted, if its licence passes? "Yes"
7. Is the order of work right, and is step 1 to start? "Yes"

How the answers are read:

- Answer 2. A sample on the bench is kept as files in a temporary folder, outside the project. It has a switch "keep in the project". When a project is saved and the bench has samples that are not kept, the program asks whether to keep them. A sample that is not kept is gone when the program closes.
- Answer 4. The program can fetch a model file, and only so: the user presses a button, the program shows from where, how large the file is and under which licence, and the user agrees. The address must start with "https". Nothing is fetched at the start of the program or in the background.
- Answer 5. The dialog "Stems" offers the Spleeter model first. If the program finds Demucs on the computer, the dialog offers it too. The program runs Demucs as a command and reads its files back. It never fetches the model of Demucs itself: Demucs does that, as it does when the user runs it by hand.
- The mockups H01 to H05 are approved, so the editor is built to them.
- The visualizers (task 7 of the list above) wait until the sample editor is done: the newer request goes first. They were built after step 6.

Decided without asking while step 1 was built (2026-12-30):

- The tab "Sample" has no key. It keeps its sample while another tab is shown. A sample that the editor plays stops when the tab is left.
- No new save format for the bench. An older program opens such a project without its bench.
- "Normalise" takes the mean of the whole channel as the steady offset, and not the mean of the part.
- "Silence" needs a selection or picked slices.
- "Send" starts with these choices: the selection if there is one, else the picked slices, else all slices. The module of the sample, else the first module that loads a sample, else a new sample player. The first free slot. "Only free slots" on. "Fade the ends" on.
- A piece is named by the sample and the number of its slice: "loop - 3".
- A new module that a send makes has no links, as the module of a rendered sample has none.
- An Ogg Vorbis or an MP3 file is kept as a WAV of 16 bits. The browser lists and previews FLAC, Ogg Vorbis and MP3 files too. MP3 is read with the crate `nanomp3` (MIT or Apache-2.0). The crate `symphonia` was not taken: its licence, MPL-2.0, is not on the list of the licence check.
- The list of samples shows the filled slots, and not a row for each free slot.
- A drag of the selection to a module goes to its first free slot. A drag to a slot replaces the sample of that slot.
- The tools above the wave go into more rows in a narrow window.
- The question at the save is asked once for each bench sample, not at every save.
- The temporary files of the bench are deleted when the program closes. After a crash they stay, so that the autosaved copy has its sounds.
- A kept bench sample is saved as WAV for now. FLAC inside the project is left for later: every reader of a stored sample must then know both kinds.
- With seven tabs, a window narrower than about 1300 points has no choice of a light or a dark look in the top bar. The file buttons stay, and the choice is on the Settings tab.

Decided without asking while step 2 was built (2026-12-30):

- The time signature of a sample is one stepper, "Beats in a bar", from 1 to 16. It is not typed as "4/4".
- A typed tempo and "Tap" make the grid steady, with its first beat line where it was. "/2" and "x2" keep a grid that follows the beats: it loses every second beat, or gets a beat between every two.
- "The selection is N bars" puts a bar line at the start of the selection. When the sample had a tempo, the bars keep their numbers.
- "Bar 1 here" moves a steady grid so that a beat is at the cursor. In a grid that follows the beats, it takes the beat that is nearest to the cursor.
- The snap also takes the two ends of the sample. Alt turns the snap off while it is held.
- The ruler counts bars in place of seconds when the sample has a tempo.
- "Detect" uses the FFT that the program has, and not the crate `rustfft` of the design.
- "Detect" calls a grid steady when four beats in five are in one steady row. The design said "every beat within 10 ms". A beat that is on no hit is known to about 16 ms only, so no recording would pass that test. A beat on a hit must be within 10 ms of its place in the row, and another beat within 26 ms.
- A steady grid gets the nearest whole tempo when the beats are in that row too: a loop at 120 beats a minute is found at 120.00, not at 119.97.
- A hit is placed where its sound starts, to a millisecond: the place in the sound, near where the spectrum changed, at which the level goes up the most.
- The first beat that "Detect" finds is the first beat of bar 1, until "Bar 1 here" says another.
- "Detect" keeps the number of beats in a bar that the sample has.
- The snap to hits looks for the hits by itself, and gives the sample no tempo. After an edit it looks again.
- "Slice by grid" is a button and a stepper: 1 or 2 beats, or 1, 2, 4, 8 or 16 bars. The design also had "every 4 beats", which is "1 bar" in most music. With a selection, the bars are counted from the start of the selection, and the markers outside it stay.
- The list of slices says a start as "17" or "17.3" (bar and beat) and a length as "4 bars" or "2 beats", when the slice starts and ends on a beat. Else it says seconds.
- A piece that is sent is named by its bar when it starts on a beat: "Night drive - bar 17", "Night drive - bar 17 beat 3".
- A beat of a grid that follows its beats is dragged by a grip at the foot of the ruler, and not by its line in the wave: a drag in the wave selects.
- No new save format for the tempo and the grid of a sample. An older program opens such a project and drops them.
- The lighter undo of a long sample (step 2 of the design) is not built. It is a limit in the README.

Decided without asking while step 3 was built (2026-12-30):

- The lane of the sample itself is named "Mix".
- The edits that change the length, the rate or the bits work on all lanes: trim, cut, delete, paste, "Rate" and "Bits". Each other edit works on the ticked lanes, "Crossfade loop" too. The design named only trim, cut, delete and paste.
- At first only "Mix" is ticked. So an edit does what it did before the sample had stems.
- With an S on a lane, only the lanes with S are heard. With an M on a stem and no S, the other stems are heard together and "Mix" is not, because "Mix" has the silent stem in it. With no S and no M, "Mix" is heard.
- A switch that is clicked while the sample plays changes what is heard from where the playing is.
- A copy takes the selection of every lane. A paste puts into each lane what was copied from the lane of the same name. A lane with no such piece gets silence.
- Stem files are added one at a time, with the file list of the program. A stem has the name of its file. A file with the name of a lane replaces the sound of that lane. A file is fitted to the channels and the rate of the sample. It can be a tenth of a second shorter or longer.
- One piece of stem work runs at a time. Its result is dropped when the sound of the sample changed in the meantime.
- The two built-in ways take the place of the stems that the sample had. A stem file is one more stem.
- The dialog closes when the built-in stems are made. It stays open after a stem file, for the next file.
- Stems of the selection are as long as the sample, and silent outside the selection.
- "Hits and tones" is the median filter method (D. Fitzgerald, 2010), with the FFT that the program has. A look at the sound is 46 ms long, and one starts every quarter of that. The middle value is taken over 31 looks and over 31 pitches. The shares of a point add up to 1, so the hits and the tones add up to the sample. All channels are judged as one, so that the place of a sound between the sides stays.
- "Reset" takes the stems off when they do not fit the sample as it was loaded. One undo brings them back.
- "Send" takes the pieces lane after lane. The name of a piece of a stem has the name of the stem before the bar. In one slot of a beat slicer, each ticked lane becomes one sample. With no lane ticked, nothing is sent.
- No new save format. `stems` of a bench sample is left out of the file when it is empty. An older program drops it.
- Not built from the mockups H04 and H05: the keys S, M and T for the lane under the pointer. The label that says where the stems came from. The list "Send from the lanes": the ticks are on the heads, and the send button says how many samples go. The time that the work will take, before it starts. The table "What to expect", which is for the model of step 5.

Decided without asking while steps 4 to 6 were built (2026-12-30):

- The test of step 4 chose the crate `rten`. It reads the files of the model as they are, gives the same numbers as `tract` to six places, is about 20 times as fast, and adds about 4.5 MB to the program. `tract` adds about 30 MB.
- The files of the model are the four "wide" files with numbers of 16 bits, 78.7 MB together. They separate up to 16 kHz. The other files of the same page separate up to 11 kHz only, and are as large.
- The address has the revision of the page in it, so that the files cannot change. The program also knows the blake3 hash of each file, and uses no file with another hash. This holds for files that the user chooses too.
- The program fetches with the `curl` or the `wget` of the computer, and not with a crate. So the program has no network code of its own and no new licence to pass. The design had named a new crate. Each of the two programs is told to speak https only, also when the address sends it on.
- The fetch has two steps, as answer 4 asks: "Get the model..." shows the address, the size, who serves the files and the licence. Only "Fetch 78.7 MB" then fetches. Nothing is fetched at another time.
- The model is kept in the folder `models/spleeter-4stems` of the settings folder, not in a project. There is no button that deletes it.
- The dialog "Stems" starts on "Spleeter model" (answer 5: "default to spleeter").
- The lanes have the names that the files of the model have: vocals, drums, bass, other.
- The lane "other" is what the first three stems leave of the sample. So the four stems add up to the sample at each rate.
- The model is shown 16 kHz of each look. Above that, a stem gets the share that it has in the look on the whole.
- A change of the rate of a sample now works out its weights once for each place between two frames. It gives the same sound, and is about four times as fast from 48 kHz to 44.1 kHz. The edit "Rate" and a paste between two rates use it too.
- Demucs is looked for when the dialog opens, under the name `demucs` in the folders of PATH. It is run with `-o`, `--float32` and `--clip-mode none`, on a WAV file of the sample or of the selection. Each WAV file that it writes becomes a lane with the name of the file. The program gives Demucs no model name and no other setting.
- NootTracker never fetches the model of Demucs. The dialog says that Demucs fetches its own model the first time, and what its makers say about the licence.
- Not built: a choice of the model or of its files, the graphics card for the Spleeter model, a button that deletes the model, a setting for where Demucs is.

Decided without asking after step 6 (2026-12-30), for three things that the steps had left out:

- A piece that is sent keeps the tempo of its sample, when it has two beats or more in it. Its bar 1 is at the first bar line in it.
- A send tells a clip player how many beats each clip lasts. It tells a beat slicer too, when every piece that was sent lasts as long: a beat slicer has one setting "beats" for all its slots. The status line says what "beats" is now.
- "Detect" looks for the beats in the selection, when there is one, and in the stem that is ticked alone, when there is one. The hits stay those of the whole sample. The first beat of a selection is the first beat of bar 1.
- A grid that follows its beats goes on at its tempo before the first beat that was found and after the last.
- The keys S, M and T for the lane under the pointer are not built. In the sample editor they are note keys, which play the module of the sample.

**Asked for on 2026-12-31: a sub-bass swell for any sound**

The question was: "do you want a sub-bass swell in the dungeon and cavern reverbs that works on any sound, and not only on sound that already has content below 80 Hz?" The answer:

"Yes, add the sub-bass swell for any sound"

- The dungeon and the cavern have a rumble now (section 7, "Reverb"). It swells with the sub-bass of the sound, over the same time: 0.6 seconds in the dungeon, 1.5 seconds in the cavern. The sub-bass of the sound swells as before.
- Decided: the rumble is noise around 40 Hz, with nothing above 80 Hz to speak of. It is as strong as the whole sound that goes into the space, so it follows the level of any sound.
- Decided: the rumble has no pitch. A tone some octaves below the sound was the other way to make it. That fails on a chord, on a drum and on hiss, and low tones a semitone apart beat against each other while they ring on.
- Decided: "character" sets the rumble together with the swell of the sub-bass. At 0 there is neither. No new setting was made.
- Decided: how loud. With the character right up, the rumble of steady hiss comes out 4 dB quieter than the hiss in a dungeon ("subtle"), and 5 dB louder in a cavern ("much larger"). With the character in the middle, as a new reverb has it, both are 6 dB less.
- Measured with a note of 440 Hz that lasts 0.3 seconds, and the character right up: the rumble of a dungeon is loudest about a second after the start of the note, 10 dB quieter than the note was. That of a cavern is loudest about two seconds after the start of the note, and as loud as the note was. The tail of the note in the cavern is 40 dB down by then.
- The noise of the rumble starts the same way in each new reverb, as the noise of the noise source does. The rumble is as loud at every sample rate.
- "low cut" does not take the rumble away. It keeps the low end of the sound out of the space, and the rumble is made in the space.
- Limit: this was measured in tests and was not listened to.

**Asked for on 2026-12-31: Space in the sample editor**

"can you look at pressing space in the sample editor? Currently it plays the song rather than the sample from the editor, it should play from the selection."

- In the tab "Sample", Space plays the selected part of the sample. With no selection, it plays from the place where a paste goes, to the end. While the sample plays, Space stops it.
- Decided: in that tab, Shift+Space plays or stops the song. Before, it played the selection there. So the song still has a key in the tab.
- In every other tab, Space plays or stops the song, as before.
- Decided: Space is the one key that two commands have in one place. The rule of the keys stays for all others: a key that works anywhere is not given to a second command.

**Asked for on 2026-12-31: a roll in the tuned percussion**

"can you add "roll" to the tuned percussion - this should apply the note repeatedly at a defined fraction of a beat, there should be an "ADSR" equivelant that applies to the roll (with longer times than a normal ADSR envelope) - the initial note will play, then the roll will fade in based on the attack, and fade out based on the release after note-off."

- The tuned percussion has a switch "roll" (section 7). With it on, each note is struck again and again after its own stroke, for every type: the bars, the kettledrums and the steelpan.
- "roll step" is the time from one stroke to the next, from 10 ms to 2 seconds. A new module holds it in beats, at 1/8 of a beat.
- "roll attack", "roll decay", "roll sustain" and "roll release" are the envelope of the roll. The times go up to 30 seconds. An envelope of a synth goes up to 5 or 10 seconds.
- The first stroke of a note is as hard as the note is played. The strokes of the roll start with no strength. They reach the strength of the note over the attack, and fall to the sustain over the decay. After the end of the note they fade over the release, and then the roll stops.
- Decided: a new module has the roll off, an attack, a decay and a release of 1 second each, and a sustain of 70 %.
- Decided: a weaker stroke is struck with a softer mallet, as a note is that is played less hard. So the roll fades in tone as well as in level.
- Decided: each stroke adds to what still rings, and is up to one turn of the wave of the note late, by chance. With strokes at exact steps, a bar at one pitch would get louder and louder, and a bar a few Hz away would cancel itself.
- Decided: a stroke that is weaker than a hundredth of the note is not played.
- Decided: with "key up" at "damps", the note is damped when the roll has ended, and not when the key goes up. A cut, a stop of all notes and the switch itself end a roll at once.
- Decided: a value in the volume column of a row with no note sets how hard the strokes are from that row on.
- Limit: measured in tests and not listened to.

**Asked on 2026-12-31: does a quiet note of the tuned percussion sound softer?**

"Can you verify that the sound on tuned percussion is altered to play softer with the volume, and not just a reducing of volume?"

- Checked in the code and by measurement. A note with a lower value in the volume column is struck with a softer mallet, for every type. The steelpan also has less of its octave and its twelfth.
- Measured: the volume of a note at a half makes the note 6 dB quieter. Against the note itself, its overtones then fall by this much more: steelpan 4.6 dB, marimba 3.4 dB, vibraphone 3.2 to 3.5 dB, xylophone 1.8 dB, glockenspiel 1.5 dB, tubular bells 1.3 dB, celesta 0.9 to 1.4 dB, kettledrum 0.4 dB. At a quarter: steelpan 8.3 dB, marimba 8.8 to 9.6 dB, vibraphone 7.5 to 9.2 dB, xylophone 4.9 dB, glockenspiel 3.8 dB, tubular bells 2.7 dB, celesta 2.0 to 3.5 dB, kettledrum 0.8 to 1.0 dB.
- So the answer is yes for the bars and the steelpan, and nearly no for a kettledrum: its overtones are close to its note, and a softer mallet takes little of them away.
- A value in the volume column of a row with no note only makes a bar that rings louder or quieter. A bar that was struck can only ring.
- Nothing was changed for this at first. Asked on 2026-12-31: "A kettledrum that is played less hard is nearly only quieter [...] Is a quiet stroke on these to be made darker than it is now?" (the kettledrum, the celesta and the tubular bells). Answered on 2026-12-31: "2. Yes."
- So a stroke that is less hard on one of these three has less of its high overtones, beyond what the softer mallet takes away. An overtone loses the more, the higher it is above the loudest tone of the instrument.
  - Measured in the first fifth of a second, with the volume of a note at a half and at a quarter: what is above the loudest tone falls against that tone by 3.5 dB and 6.9 dB on a kettledrum (before: 0.4 dB and 1.0 dB), and by 4.0 dB and 9.2 dB on the celesta (before: 1.4 dB and 4.0 dB). The marimba has 3.6 dB and 9.9 dB.
  - The tubular bells are loudest an octave above the note that is heard. Against that tone they lost 3.7 dB and 9.9 dB before, which is as much as a marimba. The 1.3 dB of the first measurement were against the faint note itself. They got a small change only: 5.0 dB and 12.3 dB now.
  - A kettledrum at half volume is 6.9 dB quieter now, and not 6.4 dB, because its overtones carry a part of its loudness.
  - The other types did not change.
  - Decided: no setting for this. It changes how the three sound in a song that has quiet notes on them, which the question said.

**Asked for on 2026-12-31: modules that need no rows in the pattern editor**

"can you add a feature that some modules can be flagged as not needing rows in the pattern editor - apply this to the visualizers"

- A kind of module can say that it has no use for patterns. The six visualizers say so.
- The list at the left of the pattern editor leaves such a module out.
- Decided: such a module that has a pattern stays in the list, so that nothing of an older project is hidden.
- Decided: the flag is a part of the module interface (0.40), so a module file of another maker can say it too. A module file from before has a use for patterns.
- The song editor has no lane for such a module either, until it has a pattern. Asked on 2026-12-31: "Is a visualizer to be left out of the song editor and of the launcher too, as it is left out of the list of the pattern editor?" Answered on 2026-12-31: "1. Yes."
  - The launcher needed no change: it has a lane only for a module, a group or a view that has a pattern.
  - Decided: only the lane of the module itself is left out. A group that has one lane for its modules keeps that lane, also when a visualizer is its only module.
  - An automation track of a setting of such a module is shown after the lanes, as for every module with no lane.

**Asked for on 2026-12-31: twelve bands in the equaliser**

"can you increase the number of bars on the equalizer to 12?"

- The equaliser has twelve bands, each with a slider in the panel: the lows, ten bells and the highs (section 7). It had six.
- Decided: the bands are numbered from the left. The first and the twelfth keep their names, "low" and "high". The ten between are "band 2" to "band 11".
- Decided: the six bands that were there keep their settings and their places in the list of settings, so a project sounds as it did. "low mid", "mid", "high mid" and "presence" are called band 4, band 6, band 8 and band 10 now. A preset or a hardware setup that was saved with an old name still finds the setting.
- Decided: the six new bells are at 160 Hz, 250 Hz, 630 Hz, 1.6 kHz, 3.5 kHz and 6.3 kHz in a new equaliser, each 1.5 octaves wide and flat.
- Decided: twelve sliders are side by side in the panel. The numbers under each are written short, with no unit: "2.5k", "1.5". The knobs under the sliders show them in full.

**Asked for on 2026-12-31: stems that are easier to find**

"Can you make the 'Stems' more prominent in the sample editor, as this is a fairly important feature."

- The right column of the sample editor starts with a panel "STEMS" for every sample (section 10).
- For a sample on the bench that has no stems, the panel has a button "Split into stems" as wide as the column. It is the one button of the editor that is filled with the accent colour. It opens the dialog "Stems".
- For a sample with stems, the panel lists them as before, with a plain button "Split into stems" beside its heading.
- For a sample in a slot of a module, the panel says how to get stems: "To split a song into stems, load it to the bench with "Load a file"."
- Decided: the plain button "Stems" in the rows of tools is gone, so that there is one way to the dialog. The rows of tools are for edits of the sound and for slices.
- Decided: the panel has no text about what a stem is. The dialog says it. The panel is low, so that the list of slices under it keeps its room.
- Decided: the panel does not count the stems any more ("2 stems"). It names them.
- The hint of the empty bench names stems too: "Load a file here: a song to split into stems, or a loop to cut up."
- A fault that this showed: in a low window, the list of slices was drawn over the button "Send ... to slots" under it. The list is as low as its room now.

**Asked for on 2026-12-31: samples out of zip files**

"can you add the ability to load samples from .zip files - in the file browser, these should look like folders that can be clicked into."

- In the file list for a sample, a zip file is a folder (section 10): it is listed with the folders, with the mark of a folder, and a click shows what is in it. A folder in it is a folder too. "Up" goes back out.
- A click on a sound in a zip file loads it: into a slot of a module, onto the bench, or as a stem file. Nothing is unpacked to the disk.
- Decided: the file list is the one that the request means, since it has folders. The browser at the left is one list of what was found, with no folders: it does not look into zip files.
- Decided: a path can go through a zip file as through a folder (`packs/drums.zip/kicks/1.wav`). So the list opens in the zip file again the next time, as it does for a folder.
- Decided: a zip file is a folder only where the sound goes into the project. A voice bank can be a zip file itself, so in the list for UtaNoot a zip file stays a file to choose. A SoundFont file and the file of a long file player are read from the disk again later, so a zip file is not opened for them. A list that saves a file starts beside the zip file.
- Decided: the list of a zip file leaves out what the list of a folder leaves out (names that start with a dot, and files that are no sounds), and `__MACOSX`, which a Mac adds.
- Decided: the reader is the one that reads voice banks. It reads files that are stored or packed with "deflate". It reads no zip file of 4 GB or more.
- Not done: a zip file in a zip file.

**Asked for on 2026-12-31: Windows plugins on Linux**

"can you look at the logistics of implementing a way of loading Windows VST files in Linux - presumably, this would require wine to be installed on the machine"

- This asks for a study, and nothing is built. The study is `design/WINDOWS_PLUGINS_ON_LINUX.md`: what the program has, what was tried, three ways, what each needs, and what is recommended.
- Yes: each way needs Wine on the machine.
- Pull request 4 holds a bridge for 32-bit VST2 plugins that the Linux program starts with Wine. Built as a 64-bit program in a trial, it played a 64-bit Windows VST2 plugin on Linux.
- Five questions were asked. The answers are below.

**Asked for on 2026-12-31, after the study: build it, and a list of plugins to try**

"1. C.  2. Yes. 3. Yes 4. that's installed now. 5. n/a  -- After you've done that, can you do some research an compile a list of the 20 most popular free VST plugins, I'd like to manually try these all with noot"

The five answers, to the five questions of the study:

1. Way C: one host program for Windows plugins of every kind. The program for Linux hosts VST3 and VST2 plugins for Windows through it.
2. Yes: the usual Wine prefix is the default (`~/.wine`, or what `WINEPREFIX` names), with a setting for another.
3. Yes: the host program is inside the Linux program, so the download stays one file.
4. The 32-bit compiler `gcc-mingw-w64-i686` is installed on the build machine now. So 32-bit plugins are hosted too.
5. No trial of yabridge.

What follows from the answers:

- On Linux, a VST3 or VST2 plugin for Windows is a module like any other plugin, if Wine is installed. It can be a 64-bit or a 32-bit plugin.
- The plugins are looked for in the plugin folders of the Wine prefix, and in the folders of the user.
- The Settings tab has two fields under "PLUGINS": the Wine program and the Wine prefix. An empty field is the usual one.
- The two hosts (64-bit and 32-bit) are inside the program for Linux. `downloads/make.sh` builds them first.
- A plugin for Windows always runs in a process of its own. Its panel says "Runs under Wine, in its own process", and has no button for that.
- Its window is a window of Wine. It floats where the window manager tiles, as the window of a Linux plugin does.
- With no Wine on the machine, a plugin file for Windows is listed as not used, with the reason. It is tried again at each look.
- The program runs no installer of a plugin.

Decided without asking:

- The host is the small program `host-plugin` of `noot-plugins`, built for Windows. It is the program that the tests run on Linux, so `./check.sh` tests the way to it with no Wine.
- On Linux every plugin for Windows goes through this host, also a 32-bit VST2 plugin. The bridge of pull request 4 stays for the program for Windows only.
- A plugin that is there for Linux and for Windows is used as the one for Linux.
- The program asks the system for real-time scheduling for the sound thread of the host, as a program for Windows cannot ask Linux for it.
- The list of the 20 plugins is `design/PLUGINS_TO_TRY.md`, with a table for what the user finds.

Not done:

- CLAP plugins for Windows.
- The window of a plugin for Windows inside the window of the program.
- The 20 plugins were not tried by the builder, but for Surge XT. The user tries them by hand.

**Asked for on 2027-01-01: a review of all modules, a style guide, and a guide to write a module**

"Can you do a full review of all modules, and write a style guide for new modules based on best practices within the modules - things like consistent naming, controller placement and order, when to use switches, buttons, 2D panel (is that the right name? I can't see it in the glossary), etc; as well as use of library code from Noot. Once that is written, re-review the modules against the style guide, and make any improvements necessary. Finally, can you widen the style guide to be a step-by-step guide to writing a new plugin - write it in such as a way that an LLM can pick it up and easily create a consistent module without having to go through NootTracker's code, refer to this near the top of the README, consider if it should be styled as a 'skill' for LLMs to pick up, and how to do that such that simply pointing at repository will allow LLMs to pick it up."

Two questions were asked before the work, and answered:

- May the review change a setting where the fix changes what a saved value means (a unit, the order of a switch)? "Yes, no conversion": the settings are made the same, and a project saved before can sound different where it uses them.
- What to do with the work when the full check passes? "Commit and push (Recommended)".

What follows:

- The review is `design/MODULE_REVIEW.md`, part 2: what was found, what was fixed, what changes for a saved project, and what was left with the reason for each.
- The 2D control is called a "pad". The glossary has it now. Part 4.3 of the guide says when to use a knob, a switch, a button or a pad.
- The style guide and the guide to write a module are one file: `docs/WRITING_A_MODULE.md`. Part 4 has the rules. The file holds what a writer needs of the interface and of the sound library, and two whole examples, so that the code of the program need not be read. It takes the place of `design/MODULE_STYLE.md` and `design/MODULES.md`.
- Tests hold the rules for every module, and hold the guide to the code.
- The guide is also a skill for coding agents, `.claude/skills/write-noot-module`. `AGENTS.md` at the top of the project points agents to the guide, and so does `CLAUDE.md`. The README names the guide near its top.
- The Sine keeps its "level", a share, where every other source has a "volume" in dB. The change was tried: it broke 136 tests in 23 files, because the tests of the whole program move this setting. The user can ask for it.

**Asked for on 2027-01-02: a review of how a sample is loaded, the samples of tracker files, and Stem Fission**

"Can you review the UX on loading samples - you should be able to hear samples before loading, preferably using the standard play keys to play at different pitches. You should also be able to bookmark directories, and quickly load recently-used samples. It should also be able to load samples from within module files (.mod, .s3m, .it, .xm, .mptm) - consider some of the advances features (for example, setting loop points in a sample), and implement in noot if possible. In implementing the code to load these files, be aware we are likely to want to try and load actual songs into noot at some point, but not yet. Come up with a design for the new sample loading experience, and continue with the implementation if there are no questions - raise an alert otherwise.  After that, can you look at Stem Fission (https://github.com/facebookresearch/stem-fission), and how we could you that for splitting stems in the sample editor - would it be possible to use like we are using spleeter at the moment, allowing the user to download a model (choose between large and small)? If not, then we should detect it being installed, and offer as a choice when splitting stems.  Continue as far as you can on these tasks, raising an alert if more input is required"

No question was asked before the work. What follows:

- The review and the design are `design/SAMPLE_LOADING.md`. The requirements are in section 14 ("Old tracker files") and section 15 ("Browser").
- Decided without asking:
  - The sample loader takes the place of the plain file list for samples. There is no setting to have the old list back.
  - A click chooses a file and plays it. It does not load it. A double click, Enter or "Load" loads.
  - The song files of other trackers are called "tracker files", because "module" is taken in noot.
  - 12 files are in the list of samples that were loaded last. A file is put there when it has loaded.
  - Of the two loops of an .it sample, the sustain loop is taken.
  - The loudness, the pan, the vibrato and the instrument of a sample in its song are not taken.
  - The "advanced feature" that was built into noot is the loop that goes back and forth (ping-pong). It is a setting of any sample, in the sample editor. The interface of modules went to 0.41 for it.
  - The loader does not turn the switch "loop" of a Sample player. The status line says that the sample has a loop.
  - The browser panel stays as it is.
- **Stem Fission cannot be used as the Spleeter model is.** The reasons are in section 12 of `design/SAMPLE_EDITOR.md`: its models are files for PyTorch of 1.8 GB and 4.1 GB with no file that a runtime in Rust reads, and its makers say that it needs a graphics card. So the second way was built, as asked: "we should detect it being installed, and offer as a choice when splitting stems."
  - The dialog "Stems" offers "Stem Fission" when a program named `stem-fission` is in a folder of PATH.
  - The dialog has the choice of the model: small (1.8 GB) or large (4.1 GB). It starts on the small one.
  - Stem Fission fetches a model itself, the first time that it runs with it. Before that, the dialog says what will be fetched, from where and to where, and waits for "Make the stems, and let it fetch". NootTracker fetches nothing.
  - Stem Fission does not say how far it is. The dialog shows the time so far. "Stop" stops it.

**Asked for on 2027-01-02: zoom in the sample editor with the mouse wheel and with keys**

"Can you update the sample editor to allow zooming in and out of sample? The mouse scroll-wheel should allow this as well as keybindings"

No question was asked before the work. The sample editor had the buttons "-", "Fit" and "+" already. What follows:

- The mouse wheel over the wave zooms. What is under the pointer stays under it. Two notches show half as much of the sample, or twice as much.
- Keys: = zooms in, - zooms out, F shows all of the sample. They are commands, so the user can give them other keys.
- Decided without asking:
  - The + key zooms in as the = key does, with Shift or on the number pad.
  - The keys zoom as the buttons do: around the selection when it is in view, and else around the middle.
  - The wheel zooms with no key held. The wheel with Ctrl or Shift does the same.
  - The wheel does not move the view along the sample. The strip above the wave does that.

**Asked for on 2027-01-02: Stem Fission is the chosen way when it is installed, and a release**

"Can you update such that if stem-fission is installed, that is the selected option when splitting stems. Once that's done, can you do a build and release?"

- When the dialog "Stems" opens and the program `stem-fission` is found, "Stem Fission" is the way that is chosen. Else the Spleeter model is chosen, as before.
- The dialog still starts on the small model, and still asks before a run that fetches a model.
- The release is version 0.0.11.

---

## 20. Open questions

**The editor "Sample" (2026-12-30).** The seven questions of `design/SAMPLE_EDITOR.md` were answered on 2026-12-30. The answers are in section 19, under "Asked for on 2026-12-30, after the review of the mockups".

**Windows plugins on Linux (2026-12-31).** The five questions of section 7 of `design/WINDOWS_PLUGINS_ON_LINUX.md` were answered on 2026-12-31. The answers are in section 19, under "Asked for on 2026-12-31, after the study".
