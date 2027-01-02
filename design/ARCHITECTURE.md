# NootTracker - Architecture

How NootTracker is put together so that it meets REQUIREMENTS.md, stays fast (low latency, no dropouts) and stays easy to extend. The order of work is in [IMPLEMENTATION_PLAN.md](IMPLEMENTATION_PLAN.md). Screens are in [mockups/index.html](mockups/index.html) and are referred to by number (A01 to C08). Section numbers in brackets, like (req 17), point at REQUIREMENTS.md.

**Status:** written against the requirements as reviewed five times. The open choices were confirmed on 2026-12-04 (section 15). The first code exists: see the progress note for Stage 0 in the plan.

Diagrams are in `diagrams/`. They are built by `node diagrams/build.js`.

---

## 1. What the architecture has to deliver

| The requirements say | So the architecture must |
|---|---|
| It must not stop the music during a live show (req 1, 17) | Keep the sound on its own real-time thread, and make sure nothing that thread needs can be held up by the screen, the disk or the memory allocator |
| Anything can be done while playing, without clicks, gaps or pop-ups (req 1, 5, 17) | Turn every edit into a finished "plan" built in the background and swapped in between two chunks of sound, with short fades |
| Hands-on, for playing live (req 1, 11) | Add no delay of its own. Get a key press or MIDI note to the engine without waiting for a screen frame |
| Anything can be wired to anything; built-in modules, user modules and plugins look the same (req 5, 14) | Have one module interface, used by all of them |
| Undo for everything, saved in the project, with snapshots (req 15) | Treat the project as a value that is never changed in place, plus a list of small operations |
| Four things must be right from Stage 1 (req 18) | Put the song clock, tuning steps, the module interface and the save format version into the very first code |
| Linux first, Windows and macOS later (req 14) | Keep everything that talks to the system in one crate |
| Big projects stay smooth; more than one core is used (req 17) | Compile the graph into levels that can run side by side, and draw only what is on screen |

### Targets

These are checked by the benchmarks in the plan, not hoped for.

| What | Target |
|---|---|
| Delay added by the engine | 0 blocks. Only the sound card block, plus look-ahead where a module asks for it |
| Smallest block that must hold up for a Loop station sized project | 64 frames at 48 kHz (1.3 ms) on a 4-core laptop |
| Note key or MIDI note to the engine | under 1 ms, never tied to the screen frame |
| Memory allocation, locks or system calls on the audio thread | none, enforced in debug builds and CI |
| Swapping in a new plan on the audio thread | one pointer exchange |
| An edit heard after | under 50 ms for ordinary edits (compile time, off the audio thread) |
| Screen | 60 frames a second with 300 modules or 500 blocks in view |

---

## 2. The shape

![Layers and crates](diagrams/01-layers.svg)

One Cargo workspace. Each crate has one job. Dependencies only point downwards. The one call that goes upwards, from the sound card to the engine, goes through a callback trait that `noot-io` defines and the engine fills in.

| Crate | Job | Real-time code |
|---|---|---|
| `noot-core` | Small shared types: ids, ticks, tuning steps, parameter values, events. Used by every crate (not drawn above) | yes |
| `noot-dsp` | Filters, oscillators, envelopes, delay lines, resampling, smoothing | yes |
| `noot-module-api` | The module interface: a fixed C ABI and a safe Rust layer on top | yes |
| `noot-modules` | The built-in modules, written against `noot-module-api` and nothing else | yes |
| `noot-music` | Scales, keys, chord names, numerals, shift and smart transpose. Pure functions | no |
| `noot-sung` | Reads a line of words as it will be sung: words to sounds (a dictionary, then spelling rules), syllables, marks. A pure function | no |
| `noot-doc` | The project document, its operations and the history | no |
| `noot-engine` | Two halves. Compiler: document to plan. Real-time: song clock, sequencer, graph, links, meters | half |
| `noot-io` | Audio backend, MIDI, sync, file locations, fonts, plugin windows, thread priority | callback glue |
| `noot-plugins` | CLAP, VST3, VST2, LV2 and LADSPA adapters, the scanner, the bridge process, the host for Windows plugins under Wine | adapters |
| `noot-storage` | Project file, format versions and upgrades, sample store, autosave | no |
| `noot-render` | Song to file: passes, finishing steps, encoders | no |
| `noot-app` | Commands and keys, the session (document, history, where the user has got to, settings), engine controller, background jobs. No drawing | no |
| `noot-ui` | Windows, drawing, input | no |
| `noottracker` | The program: wires the crates together | no |

Two rules keep this honest:

- `noot-ui` decides nothing. It draws the document and the session as `noot-app` holds them, and turns input into actions for `noot-app` to carry out. It changes nothing itself. So the whole program can be driven and tested without a window. (Stage 0 drew from view models, a second copy of the state made for the screen. Stage 1 dropped them: the document is a value that cannot change under the screen, so the screen reads it directly.)
- Real-time crates may not use the allocator, locks or the system. That is checked by tooling (section 3), not by trust.

---

## 3. Threads and the real-time boundary

![Threads and the queues between them](diagrams/02-threads.svg)

| Thread | Priority | Job | May it wait? |
|---|---|---|---|
| Audio thread | real-time | Runs the callback: everything that makes sound | never |
| Real-time workers (optional) | real-time | Run independent modules of one graph level side by side | only for the audio thread |
| Window event thread | normal | Receives keys and mouse. Note keys go straight to the engine. The rest is passed to the UI thread | yes |
| UI thread | normal | Draws, runs commands, edits the document | yes |
| Engine controller | normal | Compiles plans, prepares new modules, loads samples | yes |
| Collector | low | Frees what the audio thread has finished with | yes |
| Background jobs | low | Decode, analyse, waveform peaks, autosave, render, plugin scan | yes |
| MIDI in / MIDI out | high | Stamp incoming messages with the time; send outgoing ones on time | briefly |
| Disk reader / disk writer | normal | Read long files ahead of the play position; write recordings | yes |
| Analysis | low | Spectrum, loudness and scope from a tap of the output | yes |

### Rules for real-time code

1. No memory allocation or freeing.
2. No locks, no channels that can block, no waiting.
3. No system calls: no files, no logging, no clock calls that enter the kernel.
4. No loop without a fixed upper limit.
5. Floating-point "denormal" slow-downs are switched off on these threads.

How the rules are kept:

- Debug builds install an allocator that traps any allocation made on a real-time thread. The checks (`check.sh`) run the engine tests under it.
- A lint list forbids the usual offenders (`Mutex`, `Vec::push`, `Box::new`, `println!`) in the real-time crates: `clippy.toml` in `noot-engine` and `noot-modules`. Set-up code in those crates is marked as such, one function at a time.
- Everything that crosses the border is one of four things:

| Thing | Used for | If it is full |
|---|---|---|
| Ring with one writer and one reader, fixed size | commands, plans, MIDI, events, audio to and from disk | the writer outside real-time tries again; the audio thread drops and counts |
| Atomic value | meters, play position, CPU time, gate states, current parameter values | cannot fill |
| Shared pointer whose last drop is handed to the collector | plans, module instances, samples, link state | cannot fill |
| Page pool | empty audio pages for recorders, refilled by a job | recording stops cleanly and says so |

- Memory is always taken on a normal thread before the audio thread sees it, and given back on the collector after the audio thread has let go.

---

## 4. How audio flows

### 4.1 One callback

![Inside one audio callback](diagrams/03-audio-callback.svg)

The sound card asks for one block (say 256 frames). The engine fills it inside that one call. Nothing is queued between the engine and the card, so the engine adds no delay.

### 4.2 Chunks

Inside the callback the block is cut into chunks of at most 64 frames (about 1.3 ms; 128 at 96 kHz). A cut is also made at every loop point and tempo change, so those always fall between two chunks.

| Why chunks | What it buys |
|---|---|
| Control values are worked out once per chunk | Modulators and controllers act within 1.3 ms whatever the block size |
| The project sounds the same at any block size | A render matches what was heard live |
| The shortest feedback loop is one chunk, not one block | Feedback through a delay module works at 1024 frames as well as at 64 |
| Loop points and tempo changes land between chunks | Modules never see a jump in the song clock in the middle of their work |

Notes do not wait for a chunk edge. Every event carries a sample offset inside the chunk, so timing is exact to the sample.

### 4.3 The plan

The audio thread never looks at the project. It runs a **plan**: a finished, unchanging description of the graph, built by the compiler.

```rust
pub struct Plan {
    nodes: Box<[Node]>,          // modules, in run order
    levels: Box<[Range<u32>]>,   // runs of nodes that do not depend on each other
    links: Box<[Link]>,          // grouped by the input they feed
    slots: Box<[ParamSlot]>,     // one per parameter of every module and link
    seq: Shared<SeqData>,        // compiled song, patterns, chord regions, pitch maps
    control: Shared<ControlMap>, // controllers, MIDI learn, keyboard splits
    telemetry: Shared<Telemetry>,// atomics the screen reads
}
pub struct Node { module: Shared<ModuleCell>, inputs: Range<u32>, outputs: Range<u32>, latency: u32 }
pub struct Link { from: BufferId, to: BufferId, state: Shared<LinkCell> }
```

- A module instance belongs to no single plan. Two plans in a row point at the same instance, so its sound carries on across a swap.
- Every port has its own small buffer (a chunk of mono or stereo `f32`). With 64-frame chunks even 300 modules need well under 1 MB, so buffers are not shared or recycled. Simple wins here.
- Each buffer has a "silent" flag. A module whose inputs are silent, and whose own tail has ended, is skipped. In a large project most modules are silent most of the time.
- Groups do not exist in the plan. The compiler flattens them. A frozen module is replaced by a plain player of its recording.

### 4.4 Through the graph

![Audio through the graph](diagrams/04-graph.svg)

For each node, in order: clear its input buffers, run each incoming link and add the result in, gather its events, work out its parameter ramps, call `process`, read the meters.

**Links.** The stages on an audio link always run in the order the requirements fix (req 6): gate, limiter or compressor, volume and pan. A stage that is off is not in the compiled link at all. Volume, pan, mute and gate level are parameter slots like any other, so they can be tagged, modulated and recorded. A change to any of them is ramped across the chunk.

As built in Stage 2: the stages are fields of the compiled link (`Stages` in `noot-engine`), and one that is off holds the settings that leave the sound alone, so a link with none takes a quick path that only applies the level of each side. What a link has got to (the level of each side, how far open the gate is, how far the sound is turned down) lives in a cell that outlives the plan, keyed by the link, so an edit elsewhere never makes a link start again. Link settings are plain values of the plan for now, not parameter slots.

As built in Stage 6 (S6.12): the makeup gain of a compressor is a part of `Dynamics::Compressor`. The engine applies it right after the compressor and before the volume of the link.

**Lining up timing.** A module reports how late its output is (a look-ahead limiter, most plugins). The compiler works out the delay on every path into every module and adds a small delay line to the links on the shorter paths. The total is reported at each output (the "made up" figure on Main out in A12) and is taken off recordings.

As built in Stage 2: `latency` is an entry of the module table (since interface 0.3), read once when the module is started. In run order, a module's sound arrives as late as the latest of its audio links, and leaves later by the module's own figure. Each link is held back by the difference, in a delay line that belongs to the link's cell. How far a link is held back is part of the key of that cell, so a link whose delay changes is a new link to the audio thread: the old one fades out, and the new one waits for its sound to get through and then fades in. The way from each output to the sound card is a link like any other and is lined up the same. A late module keeps its first input in a delay line of its own, for when it is bypassed.

**Feedback.** A loop is refused (the status message in A12) unless it passes through an input that a module has declared as "delayed". The engine feeds such an input through its own 64-frame delay line, so the order of the nodes is still well defined, and tells the module, which takes those 64 frames off its own delay time. Control links may form a ring: one link in the ring is read one chunk late.

As built in Stage 6 (S6.54, interface 0.34), the effects loop is the one module with such an input. The engine knows it by its kind (`LOOP` in `compile.rs`, "noot.effects_loop"), as it knows the outputs and the looper, and no module declares anything.

- **The run order.** The loop has two sides in the order (`with_far_sides`). The near side takes the two inputs and gives the send. The far side takes the return and gives the main output, and comes after the near side. So send, effects, return is no ring, and the main output back to the return is one: the sort finds it, and the message names the loop. The module runs once, at the place of its near side. A far side has no node, and `near` takes the far sides out of the order.
- **What comes back.** A link to the return is marked (`Link::back`). Its delay line gives the frames of `MAX_CHUNK` (64) frames ago before the module runs (`Line::earlier`), and takes the frames of this chunk in at the end of the chunk, when the effects have run (`Line::keep`). So chunks of any length give the same sound.
- **The times.** The lateness of every module is worked out before the nodes are built, along the order with the far sides. What the loop sends is as late as what came into it. Its output is later: by the latest of what comes back and its own dry sound, and then by its latency, which is one chunk. A link that comes back sooner than the latest is held longer, as any way in is.
- **The dry sound.** The module holds its dry sound back itself, by its latency and by `RawProcess::behind`: how many frames what comes back is behind because an effect on the way is late. The engine works that out from the times.
- A loop inside the loop of another works the same way: each adds one chunk.
- **On the screen.** The graph knows the kind too. It puts the send and the return under the bottom edge of the box, marks them, and draws their links downwards. The app sends a link that would go round by another input of the loop to its return: it asks the engine for the run order of the document with that link in it.
- **Two ways round** (interface 0.37). The loop has a second send and a second return, for effects on its dry sound (`LOOP_SENDS`, `LOOP_RETURNS`: the main way first). The engine treats the two alike: a link from either send leaves the near side, and a link to either return comes to the far side. So the two ways come back at the same time, the later of the two, and one number (`behind`) still says how long the module holds its own sound back. The module must know whether its dry return has a link: with none, its dry sound is what came in. `RawProcess::linked` says which inputs of a module a link leads to. The app sends a link that goes round to the dry return where it brings back only what left by the dry send, and else to the main return.
- **Past a bypassed group.** `past` walks back from each way out of the group to the ways in that lead to it. At an effects loop it keeps the two sides apart: from the send, only the two inputs lead on. From the main output, the return leads on too.

As built in Stage 3 (S3.1): audio links and control links both order the modules. When the order cannot go on, a control link that is on a ring is left out of the ordering (the module it goes to reads what the modulator put out in the chunk before), and the order is tried again. A ring with no control link in it is refused as before. A module can move a setting of its own in this way.

**Mute, solo, bypass.** All three are gain ramps worked out by the compiler and the engine, not by modules. Bypass crossfades to the dry signal, delayed to match.

As built in Stage 4 (S4.27): with a solo on, the compiler leaves on the links on a way into a soloed module or out of one, and the control links into every module on such a way, and into the modulators at the start of those links (`heard`). So a filter after a soloed synth is still swept by its LFO. Whether a group is drawn open in the module editor is not in the document: it follows what is selected, which is part of the view (`App::is_open`). The document holds only whether a group is kept open (`Group.kept_open`).

As built in Stage 2: a module also has a volume and a pan of its own (its fader in the mixer view). The engine applies them to every output of the module after the bypass crossfade, as a level for each side that moves towards where it is set, and the module's meter reads each side after them. What the engine writes to the sound card it also pushes into a ring that holds 2 seconds. The program reads that ring on each tick and works the meters out from it (`Analysis` in `noot-app`): there is no analysis thread yet.

As built in Stage 6 (S6.13), the fader of a group: a group is not a node of the plan. Its level, pan, mute, solo and bypass are worked out by the compiler, on the links by which sound leaves the group. The pans of the module, of the link and of the groups that the sound leaves are added, and the sum stops at fully left or right. So a group adds no work to the audio thread. Where the sound leaves a group by an effect, what comes out of the effect is moved over as a whole, and not turned down on one side. A group that is bypassed lets the sound that comes into it go past: the compiler joins the links into the group to the links out of it. The meter of a group is worked out from the meters of the modules in it, so it is an estimate.

As built in Stage 6 (S6.14), tracks with a player: `Track.player` names the one module that plays the track, and none means every module of the part. The compiler leaves the events of a track out of the list of every other module. Putting parts together (`Edit::join_parts` in `noot-doc/src/join.rs`) cuts the song wherever a block of one of the modules starts or ends, and makes one pattern for each set of patterns that play together. Where this cannot be done without a change to what is heard, it is refused, with the reason.

### 4.5 Several cores

The compiler sorts nodes into levels (the columns in the picture). Nodes in one level read only buffers written by earlier levels and write only their own, so they can run at the same time with no locking. Real-time worker threads take nodes from the current level through an atomic counter. The audio thread joins in and moves to the next level when the counter runs out.

As built in Stage 6 (S6.10): `noot-engine/src/crew.rs`. For each level the audio thread first works out the events and the settings of its modules by itself, in order. Then the modules run (`Work::run`: the sound of the links and then the module), on all threads. Then the audio thread hands on what note effects have sent. One atomic number holds the job, how many parts it has and the next free part, so that a late thread cannot take a part of the wrong job. Nothing depends on the helpers: if none of them wakes in time, the audio thread does all the parts. They wait without sleeping while a block is made, and sleep once for every block, because the system ends a program with a real-time thread that does not.

With one core, which is the default, the levels run in order on the audio thread.

### 4.6 Disk

- **Long files** are read by the disk reader into a ring, ahead of the play position. After a jump, the player fades in as soon as data arrives. The sound never waits for the disk. Before a show, "load everything" pulls long files into memory (req 11).

  As built in Stage 4 (S4.10), the long file player (interface 0.17): the ring is `Stream` in `noot-engine` (`stream`), one for each file that a module plays. It holds 2^18 frames of two channels at the rate of the engine, and frame n of the file is at place n modulo 2^18. Three numbers are shared without a lock: what the audio thread asks for (a jump number and a frame), the frame before which nothing is needed any more, and how far the disk reader has read (with the jump number it answers). The disk reader (`disk`, `ReadAhead`) is not real-time code: it opens the wav file, brings it to the rate of the engine, and reads ahead in batches of 2^14 frames while there is room. The engine does not start its thread. The program does (`controller.read_ahead().run()` in `noot-app`), and a render sets the engine to read on the spot. The audio thread finds the frame of the file from the song position (`Plan::frames_at` of the place now, less that of the place where the file starts) and hands the module the sound through its first sample slot, which is the contract of `part::FILE`. The document needs nothing new: the slot is a `SampleRef` whose `file` is the path, as it is for an SF2 player, and no sample is stored for it. What the program knows of a file for drawing (its length, and the lows and highs of each 1024 frames) is `LongFile` in `noot-app`, read once in a background job. "Load everything" is not built.
- **Recording** (file sink, takes, loops, sound card input) writes into fixed-size pages taken from the page pool. Full pages go to the disk writer. The looper plays straight from its pages, so a loop is heard the moment recording stops. A job later copies the take into the project as a normal sample.
  As built in Stage 5 (S5.2), there is no page pool: the recorder (`recorder.rs`) puts the sound of one module in a ring that holds ten seconds, with a mark at each place where the song starts, jumps or stops. The app takes it out many times a second, and a thread writes the file. The marks are all the app needs to place the recording in the song and to cut it into takes. Interface 0.20 hands a module the sound that comes in (`sound_in`), says how late the sound at its first input is (`late`), and lets the program ask a module for a sound it has recorded (`asked`).
  As built in Stage 5 (S5.3), the looper is a module like any other, and keeps its loops in its own memory: room for 60 seconds in each slot, made when the module is made. So a loop plays on from the frame where its recording ended. Each time a slot has something new, it adds one to a counter that the app reads with the other readings of the module (`part::LOOPS`). The app then asks for the sound, a piece in each block, makes a sample of it in a job, and puts the sample in the slot of the module. The looper sees that the sample is its own loop and plays on. From then on a loop is a sample like any other: undo, "use this take" and opening a project all put a sample in a slot, and the looper plays it. `Module::takes` in the document lists the takes of each slot.
- **Samples** are whole in memory and never change. An edit in the sample editor makes a new version that shares the untouched parts. That is what makes sample edits undoable (req 7) and what the history later frees (req 15).

  As built in Stage 2, the preview voice: the engine can play one sample straight into what the sound card is sent, past the plan (`Controller::preview`, `preview.rs` in `noot-engine`). The browser uses it to let a file be heard before it is loaded, and the sample editor to play the selection. The sample is read between its frames when its rate is not the sound card's, a stop fades over 5 ms, and a preview may wait for the next beat of a song that is playing. The audio thread never frees a previewed sample: the controller keeps its own hold on each one it sends, under a number, and lets go only when the audio thread has said it has taken up a later one.

  As built in Stage 2, the metronome: it is made the same way, past the plan (`metronome.rs` in `noot-engine`, switched with `Controller::set_metronome`). The plan carries the time signatures of the song for it. While the patterns play there is no one time signature, so the application tells it which to count: that of the pattern in the editor.

  As built in Stage 2: a sample is stored as the bytes of a wav file under the hash of those bytes, and a slot of a module names a hash (`SampleRef`), with the loop points of that slot beside it. An edit in the sample editor decodes nothing new: it builds the changed sample from the one in memory, writes it as wav bytes at the same bit depth (`noot_storage::encode`), stores those under their own hash, and makes one document edit that points the slot at the new hash. Undo is then the ordinary undo of the document, and every version stays in the project file. Versions do not share their untouched parts yet: each is a whole copy. The loop points reach a module as a list beside its samples (`RawProcess.loops`, interface 0.4), so moving a loop does not make a new version of the sound.

### 4.7 Rendering to a file

![Offline render](diagrams/11-render.svg)

Rendering runs the same engine code with no sound card: a loop that asks for chunk after chunk as fast as it can. Each pass builds fresh modules from the document, so a render never depends on what the live engine was doing.

- **Stems** are separate passes with everything else soloed out, run side by side on spare cores.
- **The same choices in every pass** (req 13): nothing in the engine keeps a running random number. Each random choice is worked out from the render seed, what is asking, and its loop count. So a stem pass makes exactly the choices the full mix made.
  As built in Stage 6 (S6.9): `noot-render/src/stems.rs`. A solo would silence too much: it cuts the key of a compressor. So a stem pass plays the project with a few links taken out: those that bring sound from outside the stem onto its way to the output. An input that is named "key" or "carrier" steers and brings no sound, so a link to it stays. A drop-in module that has such an input names it the same way. The raw passes wait on the disk, so that only those that are running are in memory.
- **Finishing** is a fixed chain on the float files: tails and fade-out, trim silence (one cut point for all stems), normalise, dither, encode.
- **Freeze** is the same thing for one module and its patterns. The result replaces the module in the plan until it is unfrozen.
  As built in Stage 6 (S6.9): `noot-app/src/freeze.rs`. The engine knows nothing of it. The app hands the engine a copy of the project in which a long file player with the recording stands in the place of the frozen module, under the same id, and in which what led only to that module is left out. The project itself has the path of the file (`Module::frozen`) and is otherwise as it was. Every edit goes through one place (`App::commit`), which refuses one that changes what the sound of a frozen module is made of.

---

## 5. Time and the sequencer

![From the song clock to note events](diagrams/06-sequencer.svg)

### Ticks

Musical time is a whole number of **ticks**, 184 504 320 to the beat (720 720 x 256).

- 720 720 divides exactly by every number from 1 to 16, so any rows per beat (req 8) lands on a whole tick: triplets, quintuplets, sevens.
- 256 is the range of the delay column, so a nudged note is exact too.
- A 64-bit count at this size lasts for centuries of music.

The song position itself is kept as a whole number of 2^-32 ticks. Advancing it is then plain addition, so the frame an event lands on does not depend on how the frames were grouped into blocks and chunks.

Sample time only appears at the last moment. For each chunk the song clock advances by `frames x ticks per frame` at the current tempo, and an event's tick is turned into a sample offset inside that chunk. So tap tempo, nudge, a tempo lane, Link, or the first loop setting the tempo need nothing rebuilt.

### Notes are steps

A note is stored as a **step** number in the project tuning, plus a fine-tune in cents. In the normal tuning, step 60 is middle C. The tuning turns a step into a pitch when the event is made, and modules are given both. Nothing inside the program assumes 12 notes to the octave, except the chord features, which the requirements already limit to the 12-note tuning (req 12).

### What is built ahead of time

- **One sorted event list per variation.** The variation's overwrites are merged over the original, then delay, swing, groove and the simple commands are applied, then the fit ratio (N beats in the time of M). The audio thread never merges or sorts.
  As built in Stage 2 (there are no variations yet, so it is one list per pattern): a cell's time is its row, plus the swing if it is the second row of a pair, plus its delay column and its `Q` command, both in 256ths of a row. The swing is the pattern's own or else the song's, so the lists are worked out again when the song's swing changes. The fine tune is kept with the event as a ratio, and multiplies the pitch the tuning gives when the event is handed to the module. A pan is an event of its own (`NOTE_PAN`, with the place in the `velocity` field), sorted after the note on of the same tick, so a module places a note once it has started and a new note is always in the middle until it is placed. A module that puts each note on one side or the other does it itself: the engine has no per-note sound to pan.
  As built in Stage 4 (S4.11), the fit: the fit is a setting of the pattern (`Pattern.fit`, its own beats and the beats of the song that they last), and the pattern itself says when each row starts (`Pattern::row_start`: the row, times the ticks of a beat, times the beats of the song, over the rows to the beat and the beats of its own, in whole numbers from the start of the pattern each time). The event list is made from those times, so the engine has no code for the fit, and the program reads the same functions for everything that is shown. A block that starts its pattern again on the bar (`Block.restart`) is compiled as one song block for each of its runs (`Document::runs`): each run has its start, its end and the place the pattern is counted from, which is put so that the count of times round goes on from the run before.
- **Loops do not drift.** The start of loop number k is worked out from k each time (`start + k x length x M / N`, in 128-bit whole numbers), not by adding the length again and again. A 7/8 riff is still exactly on the grid after an hour.
- **Chord regions and pitch maps.** The chord track and its key changes become a list of regions. For every pattern that follows chords, and every region it can play under, the compiler fills a small table: written step to heard step. The table is filled by the smart transpose function in `noot-music`.

Smart transpose is a pure function: the same written note, reference chord, reference key, chord and key where it is heard always give the same answer. "Keep notes close" picks the octave nearest the written note, not nearest the previous note, so it needs no memory. That is what lets the engine use tables, and it means the "as heard" view of the pattern editor (A08) shows exactly what the engine will play, because both call the same function.

### What happens in each chunk

The nine steps in the picture. Three points:

- **Condition and chance** count the pattern's own loops (req 10). Chance uses the worked-out random number described in 4.7, so a render can repeat it.
- **Chords are read where the note is heard** (req 10): the region is looked up at the event's own tick, so a pattern that crosses a chord change or a key change changes with it, note by note.
- **The launcher** is the same machinery with a different "who is playing": clips started on the next bar instead of blocks under the play position. Follow actions are worked out here too, so they are exact and do not depend on the screen.

  As built in Stage 5 (S5.5): `noot-engine/src/launcher.rs`. The plan holds a lane for each part that has a slot, with the events of every pattern and variation it can play. The state of each lane (what plays, since when, what waits) is the engine's and outlives a new plan. `Command::PlayLauncher` starts the clock of the song with the blocks silent, and `Command::Launch` names a part and a scene, or no scene to stop. The engine answers on a ring with `Launched`: what a lane does from which tick, or will do. The app shows that, and the recording of a performance (S5.6, `noot-app/src/launcher.rs`) is made from the same answers: each stretch becomes a block, in a lane that `Edit::clear_lane` has emptied.

  As built in Stage 5 (S5.5), the headphones: a second engine on the same audio thread. `Sound` in `noot-app/src/audio.rs` holds both engines and lays out the channels of the sound card. After the engine of the song has filled a block, `Engine::follow` brings the second one to the same place, and it then plays the same block. It is given a copy of the project with nothing in it but what is listened to (`noot-app/src/cue.rs`): the modules that play it, what their notes and sound go on to, and what moves any of them. It plays that as the only scene of a launcher. The second engine has no live input and no MIDI out. With headphones set to none it is not run.

### The song, as built in Stage 2

- **Two ways to play.** In pattern mode each module loops its own pattern at the tempo the song starts at. In song mode the engine plays the blocks on each module's lane. A block that is longer than its pattern plays it again, and a block whose start was trimmed begins part of the way into it.
- **Notes do not hang.** Where a block ends and no block follows straight on, the notes its tracks hold are let go. The same happens for the blocks that are left behind when the loop turns or the play position is moved.
- **The song stops at its end**, which is where its last block ends.
- **Tempo changes and the loop fall between two chunks**, on the same frame whatever the block size of the sound card. The clock keeps its place to a fraction of a tick when the tempo changes, so nothing drifts.
- **Places in the song** are ticks. Bars come from the song's time signature and its changes, and a change of time signature starts a new bar.

### Recording comes back the other way

Notes played live are heard at once and also sent, with their tick, to the UI thread through the events ring. The UI writes them into the document as ordinary, undoable edits. The pattern is recompiled long before the loop comes round. Capture (B05) is the same data, kept in a rolling buffer whether or not record is on.

---

## 6. Parameters, modulators and controllers

![Who moves a parameter](diagrams/07-parameters.svg)

Every parameter is one **slot** in the engine. That includes link volume, pan, mute and gate level. One mechanism then gives every parameter everything the requirements ask for (req 5, 6, 7, 9): typed values in real units, smoothing, tagging, modulation, MIDI learn, pattern columns, recording.

- **Value.** A slot holds a base value, set by whoever wrote last. Modulation is added on top and does not change the base.
- **Units and time.** The descriptor gives each parameter a unit, range and curve. A time-based parameter may be held in beats; the engine converts it each chunk from the song clock, or from a pattern's own beat when asked (req 10). As built in Stage 2: any parameter whose unit is milliseconds can be held in beats. The document keeps the number of beats beside the module's other values, and the engine works out the milliseconds for each chunk from the tempo of that moment, kept within the parameter's range. The module itself only ever sees milliseconds.
- **Control links.** A modulator is a module with a control output. Each control link has its own base, range, multiplier and curve (req 7).

  As built in Stage 3 (S3.1): the module interface has no control ports, and did not change (0.5). A control link goes from an output of any module to a setting of any module, and what it carries for a chunk is the first frame of the first channel of that output, from -1 to 1. A module whose first output has one channel is treated as a modulator on screen (the LFO is the first). The slots are the settings of modules: each has a base value and a value given to the module, kept in the module's cell so that they outlive a new plan. In each chunk the engine works in three steps. A value in the project that differs from the one the slot last took from the project becomes the base, which is how the knob takes a setting back. The parameter columns of the patterns that play in the chunk then write bases. Last, each module is given its values: the base, a time held in beats worked out in milliseconds, and the control links added on top. A link moves the setting along the travel of its knob, not along its value, so a frequency sweeps by ratio: above the base towards the TO of the link when the modulator is above 0, below it towards FROM when it is below, shaped by the curve, times the multiplier (-1 to 1). The link's base is the setting's own knob. The value of every slot is published as an atomic after each chunk. The settings of links (volume, pan, gate) are not slots yet.

  As built in Stage 3 (S3.2), lines: a pattern has `lines`, each for one setting of the module that plays the pattern: a list of corners in order of time, a tick in the pattern and a place on the knob from 0 to 1. `Line::at` gives the place at a tick, straight between two corners and level before the first and after the last. The compiled events of a pattern carry its lines, and in each chunk in which the pattern plays, the engine writes the base of the slot from the line, in the same step as the parameter columns. It reads the line at the middle of the chunk: a chunk starts half a frame before its first frame, so its start can fall just before the start of the pattern. On screen a pattern has lines to draw in place of cells when its module is a modulator.
- **Controllers live in the engine.** The controller views, MIDI learn map, soft takeover, and the blending done by a cross-fader, viewport or switch are compiled into a control map that the audio thread runs. A hardware knob therefore moves a sound without going near the UI thread, and keeps working when the screen is busy.

  As built in Stage 3 (S3.3), before the control map: the views are part of the document. `Document::tagged` lists the settings tagged for the controller editor (`ParamRef`: a module and the number of a setting), and `Document::desks` the views, each a `Desk` with its `Controller`s: a name, a place and a size on the desk, and a `ControllerKind`. A knob, a slider and a button have a `Way` (a setting, a from and a to inside its range, a curve); a cross-fader has a way at each end; a viewport has `Corners` for each setting (its value at the four corners) and a curve for each axis; a switch has named positions, each a list of settings and values; a meter names a module; a label has nothing. Where a controller stands (`at`) is kept in it only for the kinds that have no single setting to read it back from: the cross-fader, the viewport and the switch. A knob, a slider and a button are drawn from the value of their setting, with the curve followed backwards (`Curve::unshape`). `App::controller_sets` works out what a controller writes at a place: along its way for a knob, the left end at one less the place for a cross-fader, and for a viewport the blend of the four corners after each axis has been through its curve. Playing a controller is an edit of the document made on the UI thread (`Action::PlayController`), a drag merged into one step of undo, so it reaches the engine as any turn of a knob does. Nothing runs on the audio thread yet: the control map, MIDI and soft takeover are S3.4 and later. Removing a module removes its tags, and its part in every controller (`ControllerKind::without`): a knob, a slider, a button or a meter of the module goes with it, and a cross-fader, a viewport or a switch stays without the settings it had of that module.

  As built in Stage 3 (S3.4), the control map: a plan has `controls`, one `Control` for each controller of the project: its id, its `ControllerKind` as the project has it, and a `ControlCell` that outlives the plan (kept by id, as the cells of modules are). Two commands reach the audio thread: take a controller to a place in a number of frames, and (since S3.5) the user has taken hold of a controller and put it at a place, which ends its journey and sets what it sets there at once. A new plan is taken up before the commands of a block are read, where nothing has to fade out first, so a command that follows an edit sees it. In each chunk, after the values the project has changed have been taken as bases and before the patterns write, `control::step` takes each controller that is on its way a chunk further and writes what it sets there into the bases of the slots. `controller_sets` is the one place where that is worked out, for the audio thread and for the program alike: it calls back for each setting and allocates nothing. A knob, a slider and a button keep no place of their own, so they set out from where their setting is in the chunk in which they start (`along`); a cross-fader, a viewport and a switch set out from the place the cell has, which follows the project whenever the project changes it. A switch and a button go over at once. A scene is a command for a controller of the kind `Scene`: the audio thread starts every controller the scene has a place for, with the frames of the scene's fade. The cell says, in atomics, where the controller is and whether it is at rest, on its way, or has arrived and not yet been asked about. `Controller::moving` and `Controller::landed` read that; the program asks on its tick (`App::follow_controllers`), shows what is on its way from the places the audio thread gives, and when controllers have arrived writes their places and what they set into the document as one step (`place_controllers`), which is the "coalesced edit" of the table in section 7. The values agree with what the audio thread wrote, so nothing jumps when the plan made from that edit is taken up. A move by the mouse does not go this way yet: it is an edit, and where the audio thread had the controller (on its way, or where a pattern put it) it is told as well where the hand has put it. Performance mode is a way of drawing the same view: one layer of the screen with a transform that fits the used part of the desk into the window.
  As built in Stage 3 (S3.5), recording: nothing was added to the document. A lane and a pattern can belong to a view of the controller editor (`Lane.module` and `Pattern.module` hold the id of the view), and a `ParamColumn` can be for a controller (`module` holds the id of the controller, and `param` is the axis: 1 for the way down of a viewport). A cell is the place of the controller from 00 to FF, and for a switch the number of a position. Ids are unique across the document, so what an id belongs to is found by looking: `Document::module`, `Document::desk`, `Document::controller`. The compiler puts the blocks of the lanes of views in `Plan::views`, with the same `Events` as any pattern, and the audio thread writes them when it plays the song. A write whose owner is no node goes to `control::drive`, which puts the controller there at once and writes what it sets into the bases of the slots, as `control::step` does for a controller on its way. The cell is then marked as driven, which `Controller::driven` reads for the screen; it stops being driven when the user takes hold of it or the project gives it another place. The moves do not come back through the events ring as section 6 planned: the mouse plays a controller through the program, so the program already has every move. `App::recorded` works out what a take does at one moment (`noot-app/src/record.rs`): which old moves go, by the mode and by how far the song has got since it last looked (it looks on every tick, and half a beat ahead), and where the controllers that were just put somewhere are written: the row of the pattern that the lane plays at the place the song has reached, in a pattern that is made, or made a bar longer, where the lane has none. That is written in the same edit as the move itself, and every edit of a take has one label, so a take is one step. MIDI moves (S3.7) will reach the program by the events ring and can be recorded the same way, with their own time in place of the place of the song at the tick.
- **Seeing it.** The current value of a watched slot is published as an atomic. That is the moving ring round a knob (req 3).
- **Recording it.** Moves made by hand go back through the events ring and become a pattern on the lane of that controller view (req 9).

---

## 7. From an edit to a sound

![From an edit to a sound](diagrams/05-edit-to-sound.svg)

### The document

The project is one value, the **document**: modules, links, groups, patterns, the song, the chord track, controller views, sample references. It is never changed in place. An edit makes a new document that shares everything it did not touch, so:

- a background save, a compile or a render can be handed "the document as it is now" as a single pointer, with no copying and no locking;
- comparing two documents is cheap: parts that are the same pointer are unchanged;
- undo cannot corrupt anything, because the old document is still there, whole.

Everything in it has an id that is never reused.

### Operations, transactions, history

- All edits are built from a small set of **primitive operations**: set a field, insert or remove an item in a collection, set a block of pattern cells, replace part of a sample. Each one records its own inverse as it runs.
- A **command** (what a key or menu runs) does its work inside a **transaction**, which is just the list of primitive operations it used. "Add a key change and move the chords too" is one command, one transaction, one undo step.
- A **history step** is a saved transaction: label, time, operations, inverses. Undo applies the inverses. A drag on a knob becomes one step when the mouse is released.

Because new features are written with the same few operations, they get undo, the history list (C06) and saving for free, and old history has only a few shapes to upgrade when the format changes.

### Document state and live state

Not everything belongs in the document. The engine owns a small, named set of live state, and each item has a defined moment when it is written back:

| Live state (engine) | Written into the document |
|---|---|
| Play position, loop state | never (remembered as a view setting) |
| Tempo while tapping, nudging or following Link | when it settles, as one edit |
| Launcher: what is playing and queued | only when "record the performance" is on (B10) |
| Looper contents | each finished take, as a sample |
| Controller positions | as coalesced edits; as a pattern when recording |
| Notes being played | when recording, or on Capture |

### Compile, prepare, swap

1. **Compare** the new document with the last one compiled, by pointer.
2. **Compile** only what changed: the graph plan, the event lists of edited patterns, pitch maps, the control map. Rapid edits are merged: only the newest document is compiled.
3. **Prepare**: create new modules and warm them up, load samples, size delay lines. All memory is taken here.
4. **Fade out** anything being removed (a few milliseconds).
5. **Swap**: the audio thread takes the new plan between two chunks.
6. **Fade in** anything new.
7. **Retire**: the old plan, and modules nothing points at any more, go to the collector.

Lock mode (req 11) needs nothing from the engine. As built in Stage 5 (S5.10), it is not the command layer that refuses an edit, because a drag or a typed value is not a command: `App::commit`, which every change of the project goes through, refuses it while the lock is on. The moves of controllers pass it (`App::as_played`).

As built in Stage 5 (S5.10), soft takeover is worked out on the audio thread, where the control map is: each learned control has a cell that says whether it has hold of its value (`LearnCell`). The app tells the cell to let go when something else has moved the value. The tempo nudge is a factor on the tempo of the song clock, so a module sees it as a change of tempo.

---

## 8. Module interface and plugins

![One module interface for everything](diagrams/08-module-interface.svg)

### The interface

Rust has no fixed binary interface between separately built pieces of code (req 14), so `noot-module-api` defines one:

- **A C ABI at the bottom.** Plain structs and function pointers. No Rust types cross it, and no panic crosses it.
- **A version number**, major.minor. Minor versions only add. The loader refuses a major version it does not know, with a message, never a crash.
- **Extensions asked for by name.** The core (describe, activate, process, save, load) stays small and fixed. Everything else is an optional extension: sample slots (which also brings the sample editor), data for a custom view, the pattern beat. New abilities are new extensions, so old modules keep working, and a module can ask for something an older NootTracker does not have and cope without it.
- **A safe Rust layer on top.** A module author writes one trait and one line:

```rust
pub trait Module: Send {
    fn descriptor() -> &'static Descriptor where Self: Sized;
    fn new(host: &HostInfo) -> Self where Self: Sized;
    fn activate(&mut self, sample_rate: f64, max_frames: u32);
    fn process(&mut self, p: &mut Process);                 // real-time
    fn save(&self, out: &mut StateWriter);                  // module version + bytes
    fn load(&mut self, version: u32, data: &[u8]) -> Result<(), StateError>;
    fn extension(&mut self, _id: ExtensionId) -> Option<ExtensionRef> { None }
}
noot_module::export!(Glitch, BeatRepeat);                   // builds the C ABI table
```

Built-in modules are written exactly like this and reach the engine through the same table. The only difference is that they are compiled in instead of loaded from a file. That is the Stage 1 promise in the requirements (req 18), and it means the interface is exercised by some fifty modules before the first user module is ever written.

### The descriptor does the screen work

A module declares its ports (audio and note; a control output is an audio output of one channel, see section 6), its parameters (name, unit, range, curve, default, whether it can be in beats), its own effect commands and its help text. From that alone the program builds the small view, the full view (A05), the help page, tagging, modulation targets, MIDI learn, pattern parameter columns, presets and undo. A module contains no screen code. The few that want a picture of their own (the pieces display of the glitch effect in C08, an envelope graph) send plain data through the custom view extension and the program draws it.

As built in Stage 2, the help text: it is not in the descriptor. `Help` is a table of its own, the last entry of the module table (interface 0.5): a line about the module, and a line for each parameter in the order of the descriptor. A module written against `Module` gives it as `const HELP`, and one that gives none says nothing. A table from a module file built for 0.3 or 0.4 ends at `latency`, so the loader copies it into a table of today with an empty help, in the same way as it does for a table from before 0.3. The program builds the page from the two together (`App::help_page`): each parameter with its range, written as its values are written on the knobs, and its line.

As built in Stage 3 (S3.2), keeping time with the song (interface 0.6): the event `SONG_AT` is sent to every module in the first chunk after the song starts to play, after a jump, and each time the loop goes back. Its `pitch` is the place in beats from the start of the song and its `velocity` the tempo there. A module that should be at the same place whenever the song is (the LFO with its phase set to Song) sets itself by it, and runs on by itself between two of them. A change of tempo in the middle of the song sends none.

As built in Stage 4 (S4.16), the full view (interface 0.9): the module still contains no screen code, but it names the ready-made parts that its full view is made of, and the program draws them above the knobs. `parts` and `presets` are the last two entries of the module table. A part is one of four kinds: an envelope (the four parameters that are its attack, decay, sustain and release), the bands of an equaliser (the level, frequency and width of each), a wave (what the first output puts out, as it moves) and a meter (a name, a unit and the value at which it is full). A module written against `Module` gives them as `const PARTS`. What a meter reads is the one thing a part needs from the audio thread that a parameter does not give: the module writes it into `Process::meters` in each chunk, and the engine keeps the most it has been since the screen last asked. The wave needs nothing from the module: the engine keeps the lowest and the highest of the output for the same length of time. A preset that comes with a module (`const PRESETS`) is a name and the parameters it changes from their defaults. A table from a module file built before 0.9 is copied into a table of today with no parts and no presets.

As built in Stage 4 (S4.17), effects that bend the sound: a shape that clips adds overtones, and those above half the sample rate fold back down as false tones. The fuzz and the overdrive keep them out in two ways at once (`noot-dsp`: `Oversampler`, `SoftClip`). The shape runs at four times the sample rate, between a low-pass on the way up and one on the way down, and it is worked out from the area under its curve between two frames, not from one point. The filters make the sound 24 frames late, which the module reports as its latency, so the engine holds the other paths back. A second sound input that works an effect (the key of the gate, the compressor and the delay, the carrier of the ring modulator) is an input port like any other, and a switch on the module says whether it is used: a module is not told what is linked to its ports.

As built in Stage 4 (S4.18), instruments out of SoundFont files (interface 0.10): a module does not read files, so the program reads the SoundFont file (`noot_storage::sf2`) and hands the module what it needs through a sample slot. The sounds that one instrument plays are put one after another into one sample, which is stored in the project like any other sample. Beside it the slot holds the zones of the instrument (`SampleRef.zones`): a flat list of numbers, 46 for each zone (`zone` in `noot-module-api` names them), that say which keys and velocities play which part of the sample, and with what tuning, level, envelopes, filter and slow waves. The engine passes the zones on as a list beside the samples (`RawProcess.zones`), as it does the loop points and the slices. The layers of the SoundFont format are worked out when the instrument is read, so the module does not know the format. The slot also keeps the path of the file (`SampleRef.file`), which is used only to list the other instruments of the file and to read another one: the project plays without the file.

As built in Stage 4 (S4.19), groups that play their sources all together: the audio thread still knows nothing of groups. The compile step reads the switch of each group (`Group.together`) and finds its sources (`played_together`). The first source keeps its patterns and blocks. Each other source is given none, and is put after the first in the run order, and the first passes what it is played on to it, as a note link does. So a group that is played as one costs nothing more on the audio thread than the note links it stands for. The program asks the same function which source leads (`App::leader`), so that the note keys, the pattern list and the song editor agree with what is played.

As built in Stage 4 (S4.28), parts: this takes the place of S4.19 above. A pattern and a lane always had the id of what they belong to. That can be the id of a group now, as it could be the id of a view of the controller editor. Each module says whose part it plays (`Module.plays`: its own, that of a module or a group, or none), and `Document::part_of` follows that to the end. The compile step (`parts` in `compile.rs`) lists the modules that play each part, in the order they run. The first is given the patterns and the blocks of the part, and the notes played by hand, and hands them to the others at the start of each chunk (`Node.with`). It hands on only what the part plays, and not what reaches it along a note link. The first to run is used, and not the first in the project, so that an envelope can play the same part as the synth whose knob it moves. `Group.together` is gone.

As built in Stage 4 (S4.20), sources worked out from models: the model of a plucked string (`PluckedString`) and of a struck bar (`Bar`) are parts in `noot-dsp`, tested there by themselves for pitch, ring time and tone. The modules `noot.plucked` and `noot.bars` are voices of those parts with the things every source has: notes, volume, pan, cut. A string holds a line of sound as long as one turn of its lowest note, which is made when the module is set up and never on the audio thread.

As built in Stage 6 (S6.26), the piano: the strings of one key with their hammer (`PianoNote`) and a ringing board (`Board`) are parts in `noot-dsp` (`piano.rs`), tested there by themselves. A string is a loop of sound that is cut where the hammer strikes it: a short side to the near end and a long side to the bridge. The long side holds a filter that takes a little of the high tones each time round, up to twelve all-pass filters that make the overtones sharp as a stiff string does, and one that tunes it. The short side has an all-pass filter of its own, so that the hammer is at the right place in the top keys, where the short side is one or two frames long. The hammer is a weight on a felt that gets harder as it is pressed (`F = K u^p`), solved against the string in every frame. The strings of a key meet at a bridge that gives way to them, and what is heard is the movement of the bridge. Strings that move together lose their sound to the bridge fast, and strings that do not, slowly: that gives the loud start and the long end of a note. The last string of a key pulls less on the bridge and stands for the movement from side to side. `Key::of` reads what a key is like from tables: how stiff its strings are, the weight and felt of its hammer, its losses and its level. The tables were set by figures against recordings of a real grand piano. The filters for stiffness are fitted for every key when the module is set up (`Stiffness::new`), never on the audio thread. The module `noot.piano` has 32 voices of `PianoNote`, one board for the ring of the wood and the knock of the hammers, and a second board with longer delays for all the other strings, which is fed only while the pedal is down. The pedal is a switch setting: there is no pedal event in the interface.

As built in Stage 6 (S6.32, interface 0.29), the language of the words of UtaNoot: the bank part of a module (`part::BANK`) has a second setting, a switch with the places "of the bank", "English" and "Japanese". The engine and the program read it where they read a line for a bank, and hand it to `noot_sung::bank::read` as a `Language`. A part with one setting, from before 0.29, is read in the language of its bank. For a bank of Japanese syllables and English words, the word is read with the dictionary as for any English text, so the reading (notes, syllables, what can be put right) is the same as on VocalNoot, and only the last step differs: `Names::sounds_of` hands the sounds of a syllable to `japanese::nearest`, which gives Japanese syllables and says which one is held. It asks the bank whether it has a consonant before a vowel, and so a bank with "ti" or "fa" sings those and a plain bank sings "chi" and "ha". The pieces are then found as for Japanese words, with the joins of the bank. The module is not changed: it already sings a note with several pieces and holds one of them, and the pieces before the held one sound for their consonants only, so the vowels that are put in ("su to" in "street") are short. For a bank of English sounds and Japanese syllables, the syllables are turned into the sounds of `sung::NAMES` and found in the bank as the sounds of a word are. The names of a Japanese bank are now read with more care: a syllable in Latin letters that is another way to write one that the bank also has ("di" beside "ji", "la" beside "ra") is read as it is written (`written_apart`), since such a bank has recorded two sounds. Before, both names were one sound and the first in the list of the bank was sung for both. In the module, the pieces after the held sound of a note are now timed in one way before a note and before a silence: the last of them is due where the note ends.

As built in Stage 6 (S6.36, save format 43), more effects in a row: a cell of a pattern holds the effect of the first effect column as before (`Cell.effect`) and up to three more (`Cell.more`), and a pattern says how many of those columns its tracks show (`Pattern.more_effects`). `Cell::effects` gives them in the order of the columns, and the compile step sends each of them: nothing in the engine or in a module knows which column an effect was in. The upgrade step to format 43 changes nothing, as the new fields are left out when they are empty.

As built in Stage 6 (S6.37, interface 0.30, save format 43), the sample recorder: a module that records says so with a part (`part::RECORDER`, whose one setting is its switch). It writes two readings, the seconds of the recording that is being made and a count of the recordings that are over, and it keeps a finished recording until it is asked for it, in the way a looper is asked for a loop (`Asked::answer`). The program watches the count (`follow_loops` in `loops.rs`), asks, and puts what comes back into the sample slot that the document names for the module (`Module.records_into`: a module and a slot). The module holds two buffers that it makes when it is set up, so nothing is allocated on the audio thread and a recording can start while the one before is still being fetched. The engine keeps the highest value of a reading between two reads for a level meter only (`part::METER`): every other reading is the value as it is.

As built in Stage 6 (S6.41, interface 0.31), the effects in one place: `noot_module_api::effect` names the effects that the program does itself for every module (`PROGRAM`: Delay `Q`, Cut `C`, Retrigger `S`, Set panning `X`) and those that more than one module has (`SHARED`: Slide `G`, Offset `O`, Reverse `R`, with whether each only makes sense for a module that plays samples). A module lists a shared effect with `effect::shared(letter, about)`, which gives it the one name. When a module is loaded, `host::check` refuses one that lists a letter of the program, or a shared effect for samples where it has no sample slot (`LoadError::Effects`). The engine does the four of the program where it turns the rows of a pattern into events: a delay moves the note, the note off or the cut of its row; a retrigger makes the note again evenly through its row, each time with the other effects of the row and with the volume that `effect::retrigger` gives; set panning is sent as `NOTE_PAN`. The program refuses a typed letter that the module of the pattern does not list, and the grid strikes through one that is there all the same.

As built in Stage 6 (S6.44), LADSPA: a fourth adapter in `noot-plugins` (`ladspa.rs`) beside those for CLAP, LV2 and VST3, behind the same `Plugin` trait. A LADSPA plugin is made with the frames a second, so it is made in `start` and not before. Its control inputs are numbers that the adapter keeps and the plugin reads. Its sound ports are led straight to the buffers of the engine: two that are a left and a right to the two halves of a stereo port, and one alone to a mix of both sides, or, where the plugin has no such pair and takes sound, to one side each of two copies of the plugin. The scanner takes a `.so` file for a LADSPA file when it has the text `ladspa_descriptor` in it.

As built in Stage 6 (S6.46, save format 44), the output of a group: it is a module like any other, of the kind `noot.group-out` (`noot_doc::GROUP_OUT`), that is in its group. It passes on what comes into it. So the engine, the links, the meters, the bypass and the solo work with it as with any module, and nothing in them knows of it but the pans. The rules are in the document: `Document::link_refused` says why a link may not be (a module in a group feeds only what is in the group with it and the output of the group, the output takes only the sound of what is in its group and sends it only outside), and `Edit::add_link` asks it. `Edit::close_groups` puts a document right: it gives every group its output, and leads each sound link that breaks the rule through the outputs, one group further out at each step. Making a group, moving a module between groups, going back to a snapshot and opening a project all call it. A project from before is put right as an edit of its own, so the step is in the history and can be undone, and the steps of the history from before still fit. `Document::members` leaves the outputs out, and `Document::inside` has them.

The pan of a group cannot act on the links from its output: what comes out of the output is mixed already, and the rule that pans are added (requirements, "How pans stack") needs the pan of each module. So `pans_of_groups` in the engine has the pan of a group act where a module is linked to the output of the group. Where the output of a group goes to the output of the group around it and nowhere else, the pan of the outer group acts there too. The level and the mute of a group act on the links from its output.

As built in Stage 6 (S6.52, save format 45), the output of a group on the screen: it is still that module, and only the module editor knows that it is drawn as a connector. `rect_of` in `crates/noot-ui/src/graph.rs` gives the module the small place of the connector on the frame of its group, so the code that draws links, finds what a link is dropped on and starts a link works with it unchanged. `frame_of` and `group_box` leave it out.

As built in Stage 6 (S6.52), automation tracks: `Document::automation` is a list of `Automation { id, module, line }`, and `line` is the same `Line` that a pattern of a modulator draws, with its places counted from the start of the song. The compiler gives the plan a list of (node, line). In `Engine::chunk`, after the controllers, each line writes `slots.base` of its setting, the slot that the knob of the document writes, with the value in the middle of the chunk. This is done only where the song or the launcher plays. A pattern that sets the same setting writes after it and wins. Modulators add to `base` as before. Nothing is smoothed beyond what a module does for a knob.

A recording from the launcher (`Performance` in `crates/noot-app/src/launcher.rs`) writes nothing while it runs but its start. It keeps in memory what was started (as before), each turn of a knob by hand with the place of the song (`Turned` in `automation.rs`), and each key that was played. `end_performance` writes all of it with one label, so it is one step of the history. The notes are written by `write_notes` of the note recording, with a take that does not go round.

As built in Stage 6 (S6.53, interface 0.33), a button that is held: a module that has a switch to be held names it in a part (`part::HOLD`, `Part::hold`). The screens draw the part as a button, and leave the switch out of the list of settings. The button sets the switch to 1 when the left button of the mouse goes down on it and to 0 when it is let go, as one drag, so one hold is one step of the history. The setting is an ordinary switch for everything else: patterns, controllers, the MIDI hardware and automation tracks. The beat repeat is the one module that has it.

As built in Stage 6 (S6.98, interface 0.39), the visualizers: a module whose sound is drawn says so with a part (`part::PICTURE`, `Part::picture`) and is listed in `group::VISUALIZER`. The module itself only copies its input to its output. The engine gives such a module a ring of 65,536 frames (`Seen`). At the end of each run of the module it writes the left and the right of the first output into the ring, after the volume and with the pan of the module. Each frame is two atomic numbers and the count of frames is a third, so the audio thread never waits. The program reads the new frames once for each tick (`follow_pictures` in `crates/noot-app/src/visual.rs`). It keeps for each module the last 2 seconds and what its picture needs: the levels of a spectrum as they fall back, the lines of a spectrogram. The screen only draws (`crates/noot-ui/src/visual.rs`). The settings of a picture are read as the engine last gave them to the module, so a modulator moves them. Their numbers are in the module interface (`picture`), because the program does not depend on `noot-modules`. The size of a box is `Module::size` in the document. 0 by 0 is the size of a new box of its kind, and the field is left out of the file then, so the save format did not change.

As built in Stage 6 (S6.102, interface 0.40), a module with no use for patterns: the listing of a kind has a last entry `no_patterns` (`Listing::no_patterns()`). The six visualizers set it. The program asks `App::listed_for_patterns`, and the list of the pattern editor leaves such a module out until it has a pattern. So do the lanes of the song editor (`lanes` in `timeline.rs`, S6.105). The launcher has a lane only for what has a pattern, whatever its kind. A listing from a module file made before 0.40 ends at `effects`: `host::tables` copies it into a listing of today with `no_patterns` 0 (`listing_of_today`), so the program never reads past the end of an older listing.

As built in Stage 6 (S6.112, interface 0.41), a loop of a sample that goes back and forth: a sample place has `back_and_forth` (`SampleRef` in `noot-doc`, saved only when it is set). The engine hands the loop of a slot to a module as a `RawLoop`. For a loop that goes back and forth it gives the two ends in the other order, the end first. `Samples::slot` of the interface turns that into `loop_points` in the usual order and `back_and_forth`. A module file that was built before sees a loop whose end is before its start, which it has always read as no loop. The voices of the Sample player (`sample_voices.rs`) count the place in such a loop along the way there and the way back as one line, twice the loop long, and fold it. The preview voice of the engine (`preview.rs`) does the same for a note key in the sample loader, at the speed of the key.

As built in Stage 6 (S6.112), tracker files: `noot_storage::tracker` reads the samples of .mod, .s3m, .xm, .it and .mptm files. A path goes through a tracker file as it goes through a zip file (`tracker::through`), so every place that reads a sample by its path reads one of a tracker file. Each reader walks the header of the whole song to reach the samples: past the orders, the patterns and the instruments. It keeps the title and the samples only. A loader of songs will start from the same walk.

As built in Stage 6 (S6.53), the version: the build script of the program (`crates/noottracker/build.rs`) asks git what it calls the source (`git describe --tags --always`) and gives that to the program as `NOOT_VERSION`. It runs again when a commit or a tag is made, because it watches `HEAD`, `packed-refs`, `refs/heads` and `refs/tags` of the git folder. Only the program knows this version: it sets `App::version`, which the start screen and "About" show. The script is in the top package so that a commit builds only that package again. The other packages know the version of the workspace in `Cargo.toml`: the project file writes it as `written_by`, and tests and the tool that makes the pictures show it, so a picture does not change with each commit.

As built in Stage 6 (S6.33), text that fits: one line of text that may be too long for its place is drawn with `theme::text_within`, which leaves out what does not fit, at a letter. The name of a knob on a box is drawn with `theme::name_within`: whole, in two lines or in smaller type. `theme::button` cuts a label that is wider than the button. The tools of the pattern editor keep, from one frame to the next, how much they had to leave out (`TIGHT` in `tracker.rs`). What does not fit is found by `tests/common/fit.rs` from the shapes of a frame: the texts with the part of the screen each is seen in, and the filled shapes that hide what was drawn before them. The tests of the screens and the check tool both use it.

As built in Stage 6 (S6.31), the lyrics notepad: the part of the full view that lists the text slots (`parts.rs`, `words`) has a button that opens a modal window with a text field of many lines. The text is kept in the temporary data of the user interface while the window is open, and "Done" sends it as one action (`SetLyrics`), which splits it into lines and sets every slot in one step to undo. Nothing new is saved: the slots are the text of the module as before.

As built in Stage 6 (S6.30, interface 0.28), three groups of inputs: a source says in its listing that it is a synth (`group::SYNTH`) or that it plays samples that it loads (`group::SAMPLE_BASED`). `group::SOURCE` stays for the rest and for modules made for an older interface, and is listed as "Other Input". The program has the three headings in `MODULE_GROUPS`; the list for adding a module gives the synths a column of their own. Since interface 0.38 (S6.86) there is a fourth: `group::DRUMS`, for the drum machine and the drum synths, listed as "Drums" in a column of its own. A program from before 0.38 lists a module of that group under "Utility", as it does every group that it does not know.

As built in Stage 6 (S6.29), the piano made less like a plucked string: in the first build the bridge took every tone above 300 Hz from the strings as fast, so the overtones of a note were gone long before its first tone, as those of a plucked string are. Now the strings feel the movement of the bridge through a low-pass filter (`SING_HZ`, set by `Blow::sing`), so the bridge takes less and less of the tones above about 400 Hz and they ring on, as measured. What the bridge gives way is scaled so that the first tone of every key is lost and heard as before at any setting, and the loop of each string is tuned for what the filter holds it back. What is heard is the movement of the bridge through a second low-pass filter (`LID_HZ`, 1.5 kHz as measured, set by `Blow::lid_hz`), for the high tones that the board and the lid do not give to the air; the level of a key is raised by what the filter takes from its first tone. The strings of a key are tuned 0.4 times as far apart as before.

As built in Stage 6 (S6.49), the woodwind, the brass and the timpani. A blown note is not a model of a tube. It is a sum of overtones (`Blown` in `noot-dsp`, `wind.rs`), each an exact multiple of the pitch, worked out from one sine and one cosine a frame by a recurrence. How loud each overtone is comes from a curve over frequency for the instrument (`Tube`): a peak that stays where it is whatever the note, a rise to it and a fall after it that both depend on how hard the note is blown, a second peak for the double reeds, and weak even overtones under the peak for the clarinets. The levels are worked out anew every 64 frames and move evenly in between, and the overtones together are always as loud as the breath says, so the tone and the level can be set apart. `Winds` in `noot-modules` (`wind/v1/mod.rs`) is the player for both modules: for each voice a breath that follows the note with the time of the tongue, a pitch that follows the breath, vibrato, slurs and what a player does not keep still. `Woodwind` and `Brass` are two thin modules around it, each with its table of instruments. The timpani are the bar of the tuned percussion with other figures: eight ways a skin moves (`MODES` in `bars/v1/mod.rs`), weighted by a Bessel function for the place of the stroke. Since S6.59 (save format 46) they are the seventh type of the tuned percussion (`noot.bars`) and not a module of their own, and they have a ninth tone, `SUB`, an octave under the note: the sub-bass, whose level the "tube" setting gives. A voice of that module is a bar or a skin (`Voice::skin`). `the_timpani_are_a_type_of_tuned_percussion` in `noot-storage` makes a `noot.timpani` module of an older file a `noot.bars` module and gives whatever named one of its five settings the number that the setting has there. The same is done to the steps of the history and to a saved group. `Bar::strike_again` strikes a bar that keeps moving, so that a roll adds to the ring: `Bar::strike` forgets, as before. A stroke on a skin that rings waits for up to one turn of the note, by chance (`Voice::waits`), so that the strokes of a roll that a song places evenly do not all add or all cancel.

As built in Stage 6 (S6.51, interface 0.32), the Drone (`noot-modules`, `drone/v1/mod.rs`). The design is in `DRONE.md`. A voice is eight tones, a low tone and one noise. A tone is one sine times a slow cosine, which is the same sound as two sines that are a little apart, and half the work. The phase of the sine is a 64-bit number, so a rate of 0.001 Hz does not get lost. Grit adds the last value of the next tone and of the tone itself to the phase, and folds the wave through a sine. The noise goes through one band-pass filter for each tone, at its pitch. Each voice has its own low-pass filter, and the sum of the voices is bent over softly above half of full level. Everything slow is worked out anew every 32 frames (`tick`), and what a frame needs moves evenly in between. What moves by itself is not chance: `wander(seed, at)` is a smooth curve through numbers that are worked out from the seed and the place along the line. It is read at clocks that add up (`round` for the path on the map, `slid` for the endless slide, `lines` for each tone). When a stopped song starts, the clocks are set from the place in the song (`SONG_AT`), so a song sounds the same each time it is played from a place, and the same in a render. A song that loops or jumps while it plays leaves the clocks. The module knows that from `Process::song.playing` of the chunk before. The four directions are six numbers (`now`) that move in a straight line to the settings over the beats of Travel. Three new parts of a panel carry the screen: `part::MAP` (seven settings: home, far, reach, path, and the ring that is drawn for unrest. Two readings: the place of the sound now), `part::TONES` (no settings. For each of four notes the pitch and the level of nine tones, the filter and the noise) and `part::RATES` (settings in Hz or in beats as flags on a ruler, and 16 readings: the rates of the eight tones round the first two flags). The screen for each is in `noot-ui` (`parts.rs`: `the_map`, `tones_now`, `ruler`). They are not made for the Drone only: any module can name them. A knob whose rate is under 1 Hz shows three places, and one whose range starts under 1 Hz shows two up to 100 Hz (`show_value` in `noot-app`).

As built in Stage 6 (S6.27), the bowed strings: one string under a bow (`BowedString`), the body of an instrument (`Body`) and what each of the four instruments is like (`Instrument`) are parts in `noot-dsp` (`bowed.rs`), tested there by themselves. A string is two delay lines that meet where the bow is: a short one to the bridge and a long one to the finger. In every frame the bow and the string are solved together. The friction of the bow falls as the string slides faster under it, so the string is either held by the bow or slides, and which of the two depends on what it did the frame before (`grip`). That gives the movement of a real bowed string: held for most of a turn, and flying back once. The force of the bow is given as a share of the most that the string can take at that speed and place (`force_for`). Three things keep the sound clean. A string whose turn is shorter than 400 frames runs at four times the rate of the sound card and is brought down with `Oversampler::down`, because the sharp fly-back would fold back into the sound. The moment at which the string breaks away from the bow is placed between two frames, because a break that waits for the next frame makes false tones under high notes. And a note starts with the string already in that movement at the full speed of the bow (`start`), and swells by its level: a bow that speeds up from nothing settled slowly on low notes and broke to the octave at fast speeds. A plucked note is the same string with no bow: a finger pulls it aside and lets it slip. What is heard is the force on the bridge, passed through the body: a low cut under the lowest string and a chain of up to 40 bells (`Band`), fitted for each instrument to recordings of real ones. The module `noot.bowed` has 8 voices of `BowedString` and one body for each side. It turns the velocity of a note into the speed and the pressure of the bow, moves the pitch for vibrato and slides with `bend`, and takes over a sounding voice for a note that slides (the effect G, or legato).

As built in Stage 4 (S4.21), notes out of a module (interface 0.11): until now a note link passed on only the notes a module was played. A note effect, such as the arpeggiator, makes notes of its own. So `RawProcess` has a last field, `sent`, that points at room for events and a count, and the module writes the notes it sends there. The engine gives that room to the modules listed as note effects (`group::NOTES`), and after such a module has run it copies what was sent into the event list of each module its note links lead to. Those modules run later in the same chunk, so a sent note sounds at the frame the note effect chose, with no delay. The room is made with the module's cell, on a normal thread: nothing is allocated on the audio thread. The notes a note effect is played are not passed on, unless it is bypassed. A setting that is a length of time can be held in beats (S2.3), and a new arpeggiator holds its step that way from the start, so the app, not the module, keeps the run in time with the tempo.

As built in Stage 4 (S4.22), the FM synth and the arrangement part (interface 0.12): the eight arrangements of the four operators are one table in the module, read by the sound code and turned at compile time into the numbers of a `Part::arrangement`, so what is drawn cannot differ from what is heard. The part is generic: the user interface knows boxes, what feeds each, and which are heard, and works out the rows from that. It knows nothing of FM.

As built in Stage 4 (S4.23), words for a module to sing (interface 0.13): a module does not read text, as it does not read files. It says how many lines of words it holds (`Part::text`), and the document keeps the lines (`Module.text`). When the plan is compiled, on a normal thread, `noot-sung` reads each line into notes: a syllable with its sounds, its vowel, its length in steps and the pitch it starts and ends at. The engine hands the module the notes of each slot as a flat list of numbers, 13 for each note (`sung` in `noot-module-api` names them), through `RawProcess.text`, as it hands over the zones of a sample. So the audio thread never sees text, and the sounds of speech are numbers that the module and the reading share (`sung::NAMES`). Which slot a note sings is not part of the note: the event `NOTE_SLOT` comes just before each note on, with the slot of the track (`Module.sings`, or the number of the track), or the slot the note keys are to sing. A change of the words is a new plan, as a change of a pattern is. The words that were put right (`Document.said`) belong to the project and not to a module, so one fix is heard wherever the word is sung. What the pattern editor shows as sung is worked out in `noot-app` from the same reading, not asked of the engine. The dictionary is data built into `noot-sung` (`include_bytes!`), looked up by a search through its sorted lines: nothing is unpacked when the program starts.

As built in Stage 4 (S4.24), a note for each syllable (interface 0.14): how a slot is sung is kept in the document (`Module.by_note`), and the engine passes it on with the slot, in the `velocity` of `NOTE_SLOT`. The module, not the engine, walks through the words: it keeps a place for each track, and each note on moves it on. So that every time round a pattern starts at the first syllable, the compiler puts one more event at the first tick of each pattern of a module with text slots, `PATTERN_TOP`. It is played like any other event of the pattern, in pattern mode and in the blocks of the song, so the audio thread needs no new code for it. The Sung column is worked out in `noot-app` by the same rules as the module uses, from the cells of the pattern. The two can differ only where the pattern is not played from its top.

As built in Stage 4 (S4.25), the small sources (interface 0.15): the organ, the chip synth and the noise source are three more modules of `noot-modules`, and the drum synth has six more drums. None of them needed anything new from the engine. The organ works out its nine tones from one angle for each key: the pitch of every drawbar is a whole multiple of the lowest, so the sine of each is worked out from the two before it, and one sine and one cosine are enough for a key. Its percussion has one level for the whole organ, which is how "only the first key of a run" is kept: the level is set when keys go down while none from before is held, which the module decides at the first frame after the events of that moment, so that a chord of a pattern counts as one first key. The interface has one new ready-made part, `part::SLIDERS`: upright sliders side by side for the settings it lists. The chip synth and the organ use what `noot-dsp` already had. The one thing made public there is `edge`, which rounds the jump of a pulse of any width. The drum synth keeps old projects as they were with a setting and not with a change to their notes: a setting can be right for every way notes reach a module (a pattern, a group, a note link, the keys), and a change to the notes of patterns cannot.

As built in Stage 4 (S4.26), the wavetable synth (interface 0.16): the code for tables is in `noot-dsp` (`wavetable`), because three places need it. The module reads a table, the engine makes one from a sample, and the screen draws one. A table is kept as ten copies of all its shapes, one copy after another, each with half the overtones of the one before. A note is read from the first copy whose overtones all stay below 0.6 of the sample rate. The copies are made with a Fourier transform of each shape. That is too much work for the audio thread, so none of it is done there. The tables that come with the program are made once, when the first wavetable synth is made, and every wavetable synth shares them. A table from a sample is made by the compiler of the engine, on the thread of the program: a module whose parts include `part::TABLE` is handed, in its first sample slot, the ten copies of the table that was cut from its sample, and not the sample. The compiler keeps each table beside the sample it was cut from, and makes it again only when the sample is another one. So the module does not need to know where a table came from: it reads ten copies either way. `part::TABLE` is also the second kind of part that reads a value from the module (`part::reads`): a meter and a table each have one value in `Process::meters`, in the order of the parts. For a table the engine keeps the newest value and not the highest, and the program shows it as it is.

As built in Stage 4 (S4.12), the modulators that are played notes (interface 0.18): the group of a module in its listing says what it is for, and until now a modulator was never played notes. The new group `NOTE_MODULATOR` is for one that is, such as the ADSR envelope. The program lists it under "Modulators" and treats it as a modulator everywhere but in three places: the note keys play it, a note link from it or to it is offered as for a source, and its pattern has cells for notes and not lines to draw. Nothing in the engine is new: a note link could already go to any module, and the output of a modulator is a port with one channel, read at the start of each chunk by its control links. The follower finds the strongest tone with `Strongest` in `noot-dsp`, which uses the transform that the wavetables already had. It keeps its last window of sound and works on it four times in the length of the window, so the cost does not depend on the size of the chunk.

As built in Stage 5 (S5.8), a module that counts in beats (interface 0.19): `SONG_AT` tells a module where the song is when it starts or jumps, and the new event `TEMPO_AT` tells it where the song goes on at another tempo, with the same numbers. From the two a module knows the beat of every frame. The beat repeat and the glitch cut the time of the song into pieces with it (`pieces.rs`): a piece that is held in beats starts on the beat after any change of tempo, and after its length is changed while the song plays. The new group `LIVE` lists the live effects.

As built in Stage 5 (S5.3, S5.4), the looper and the routing matrix (interface 0.20): `Process::song` tells a module in each chunk the tempo, the beat, where the bar started and how long it is, and whether the song plays. The looper is told the buttons of its slots as notes, so the panel, the controllers, a pattern and a MIDI pedal all press them in one way: the octave is the button and the note is the slot. Two new parts draw them: `part::LOOPS` and `part::GRID`. A module is kept from one plan to the next by its number, and the numbers of two projects can be the same: `Controller::forget` is called when a project is opened, so that no module of the one before is kept.

The slots of the routing matrix (S6.77, interface 0.36): a new part, `part::SLOTS`, names a switch and the settings that a slot keeps. The module itself keeps nothing. The program holds what was saved in the project (`Module::saved`), and the engine puts the values of the selected slot in the place of the settings in each chunk, after all that moves the switch. So a letter, an automation track or a modulator on the switch changes all the kept settings in one step, and any module can have slots with no code but the part.

As built in Stage 6 (S6.7), the granular synth (interface 0.21): one new part, `part::PLACE`, draws the sample in the first slot with the place it is played from. The module writes where the newest note has got to, as it would for a meter, and a drag in the wave sets the position. Each note has random numbers of its own, which start from the count of the note, so a render makes the same choices each time, however its blocks are cut.

As built in Stage 6 (S6.15 to S6.17), AutoNoot (interface 0.22): the work is split as for wavetables. Finding the notes is too much for the audio thread, so the program does it when a recording is loaded, on the thread that loads it (`noot_engine::find_notes`, with the work itself in `noot_dsp::found`). What was found is kept for as long as the recording is in use. The pitch of the voice is written down 200 times a second: one such piece is a hop, and the marks of the notes are counted in hops. The compiler splits the recording into notes, adds what the user did to them by hand (`Module.by_hand` and `Module.cuts` in the document), and hands the module all of it in each chunk (`Process::voice`): the pitch, the drift and the slides as lines, a mark for each turn of the wave, the numbers of each note, and where the ends of the notes are heard. The key that is in force comes the same way (`Process::scale`).

As built in S6.18 (interface 0.23), places and layers: the places of a recording are its slice markers (`Sample::slices`), so nothing new is saved. The effects that go to one (`voice::PLACE`) or to a bar (`voice::BAR`) are known to the interface, because three sides need them: the module moves its place, the program draws the stretches of the pattern that they make (`App::stretches`), and the engine looks back for the last one where a pattern starts part of the way in. An effect in a row with no note is an event of its own, `ROW_EFFECT`, so that modules which keep an effect for the next note are not sent one that has none.

As built in S6.19 (interface 0.24): the group `VOICE` lists the modules that sing or that change a recording of a voice. They count as sources. The id of AutoNoot is `noot.vocalnoot`, after its first name, and that of VocalNoot is `noot.vocal`.

As built in S6.20, several text slots in one track: the effect `sung::WORDS` is known to the interface, as the engine, the module and the program all need it. The engine keeps no count of it. For each note of a pattern that has such an effect, `gather` looks back in the pattern for the last one in the same track that plays, and puts an event of its own (`OTHER_SLOT`) before the note. So a pattern that is started part of the way in, or that goes round, needs nothing more. Each module that plays the pattern turns it into the `NOTE_SLOT` it is sent. `PATTERN_TOP` is in every pattern now, and is passed to each module that plays the pattern, but only modules with text slots are sent it. The program works out the same slot for the screen (`App::slot_at`).

The module says which pitch the voice has at each moment, and `noot_dsp::sing` sings it: the recording is taken apart at the marks into the turns of its wave, and these are put down again closer together or further apart. Each turn keeps its own sound, so the throat stays the same size. A new event, `PATTERN_AT`, tells the module which beat of its pattern is playing, so that playing from any row plays the right place in the recording. What is done by hand is kept by a time inside the note, and the moved end of a note by how far it was moved. So both stay with the note when the recording is split in another way. `part::VOICE` draws the recording. The page with the notes is drawn by the program (`noot-ui/src/voice.rs`), and it uses a copy of the rules of the module for the line of the pitch (`App::tuned`). A test compares that line with the pitch in the sound.

### Drop-in modules and crashes

A drop-in module is one shared library file in the modules folder. The scanner (a separate process) loads each file, checks the version, reads the descriptor and writes a cache, so a file that crashes on loading only blocks itself.

A panic inside a module is caught at the border. The module is turned off and marked, its output goes silent with a short fade, and the music carries on (req 14). A hard crash (a bad pointer) inside the process cannot be caught reliably. That is the reason for the trust warning in the requirements, and for the bridge below.

As built in Stage 6 (S6.6): the scanner is the program itself, run once for each file with `--try-module` (`noottracker/src/modules.rs`). There is no cache: the files are tried all at once, and loading one takes a few milliseconds. The app is given what was found and a way to look again (`App::set_module_files`), and starts the engine afresh when there is something new. The engine leaves a module of an unknown kind out of the plan, with its links and patterns, so the rest of the project plays.

### Plugins

CLAP, VST3 and LV2 are each an adapter that makes a plugin look like a module. To the rest of the program there is nothing special about a plugin.

- CLAP comes first: its design is closest to this interface and it has a tuning extension (req 12).
- Plugin formats insist that some calls come from one "main" thread. The UI thread is that thread, and the "prepare" step of section 7 sends those calls there.
- Plugin windows are opened by `noot-io` as separate floating windows.
- **Bridge process.** A plugin can be run in a separate process, with its audio passed through shared memory. It costs a little time per chunk, so it is a choice per plugin, and the default for one that has crashed before. This is the "separate process" option in the requirements (req 14).

As built in S6.21 (interface 0.26), breaths: the reading marks a pause that was written as a comma (`Note::breath`), and hands it to the module as a silence with `sung::BREATH` in the place of its number of sounds. So the four places that read a line did not change, and a module that knows no breaths sings a silence. What a breath sounds like is the business of the module. VocalNoot makes it from air through its mouth and a soft hiss, described beside its sounds of speech (`voice::BREATH_IN`). The breath of the effect `B` is a voice of its own that sings one such pause, with a slot number that no slot has. Where each note sings a syllable, VocalNoot counts such a pause as a syllable and gives its note to that same voice. The program counts in the same way for the Sung column and for the numbers of the syllables, and asks the "breaths" setting of the module whether breaths are taken at all (`App::takes_breaths`). What is shown for a breath is `noot_sung::BREATH`. UtaNoot is to take the same mark and the same effect, and play the breaths of its bank where it has them.

As built in S6.22 to S6.25 (interface 0.27), UtaNoot and voice banks:

- **Zip files** are read by `noot-storage` (`zip`), and never unpacked to the disk. A path can go through a zip file as through a folder: the file list for a sample and the reader of a sample file (`wav_bytes` in the app) take such a path.
- **Reading a bank** is in `noot-storage` (`utau::Bank`): a folder or a zip file, the list of pieces of each of its folders, the map of pitches, and text in UTF-8, Shift-JIS or UTF-16. It opens a recording only when asked for its sound.
- **The engine opens the bank**, not the program: `noot_engine::bank::open(path)`. So `noot-engine` depends on `noot-storage`. An open bank is kept for as long as the program runs, by its path and the time it was last changed. This is done where the engine takes a project (`Controller::update`), on the thread that edits, and never on the audio thread. A piece is read from the disk the first time a line needs it.
- **The project names the bank** in the first sample slot of the module: the path is in `SampleRef::file`, and nothing is in the sample store.
- **The reading for a bank** is in `noot-sung` (`bank::Names`, `bank::read`). The kind of bank is worked out from the names of its pieces. A line is read into notes as for VocalNoot, and each run of notes is then covered with pieces of the bank at the least cost. The engine and the program both call it, so what is shown is what is sung.
- **What the module is handed** (`part::BANK`, `Process::pieces`): one sample with every piece that its lines need, one after another with silence between, and for each piece eight numbers (`piece::START`, `END`, `HELD_FROM`, `ON_THE_NOTE`, `FADE`, `KEY_LOW`, `KEY_HIGH`, `MORE`), the turns of the wave in the whole sample, and the number of the breath. The notes of a line name pieces by these numbers. When the words change, a new sample is made and swapped in.
- **Made ready by the engine** (`bank::Open::piece`): the turns of the wave are found (`found::find`), the pitch of the held part is taken from them, and the piece is brought to one level. Its loudest 20 ms are set to 0.2, or to 0.05 for a piece whose name has no vowel, for the breath, and for a piece in which no pitch was found.
- **The module** is `noot-modules/src/uta/v1/mod.rs`. What it shares with VocalNoot is in `choir.rs`: the voices, which line and which note a key sings, the effects, the written pitch of a note, and vibrato and drift. A voice has two decks that play pieces through `noot_dsp::sing::Singing`, and one fades into the other. A piece that fades in over another with a pitch is first lined up with it, by comparing one turn of each.
- **When a piece starts** (`Singer::enter`): each piece has a frame that is due at a time, and what is before that frame is its lead. The held piece is due on the note. A piece starts where the piece before it is due. The pieces after the held one are placed so that the last of them is due where the next note starts. A lead that there is no time for loses its first part.

As built in Stage 6 (S6.1 to S6.5, interface 0.25): a plugin is a `ModuleTable` with one field more, `hosted`, which can save and load a state of any length. The table is made from what the scanner wrote down (`About` in `noot-plugins`), so the plugin itself is not loaded for it. The id of such a module is the format and the id of the plugin: `clap:`, `lv2:` or `vst3:`. Each format implements one trait, `Plugin`, and `Live` does what is the same for all: it hands on only the settings that have changed, and tells those that the plugin moves by itself from those of the project.

- **The main thread** of the plugins is the thread that draws. It calls `noot_plugins::idle()` as often as it draws. A job on another thread, such as a render, hands it the calls that belong to it (`Main::follow`), and waits.
- **The state** of a plugin is kept beside the samples, under its hash (save format 41). It is fetched when the plugin has been quiet for half a second after it said that something changed, and before the project is written or rendered.
- **Windows** are X11 windows of their own. On Wayland, Xwayland shows them.
- **The guard.** Each call into a plugin is made through `guard::run`. The handler of the signals that a crash sends jumps back to there, and the plugin is never called again. This is the "at least catch the crash" of the requirements.
- **A process of its own.** `Bridged` is one more kind of `Plugin`. It starts the program again with `--host-plugin`, and that run hosts the one plugin. The sound, the notes, and the settings that are set or moved are in memory that both see (`bridge/room.rs`). For each chunk the audio thread wakes the other one with a futex and sleeps until it is done. The main thread asks its questions through a socket. If the other process ends, or does not answer in time, the plugin counts as crashed.
- **A plugin for Windows, on Linux (S6.110).** The same `Bridged`, with another host: the bin `host-plugin` built for Windows, which Wine runs (`wine.rs`). A program for Windows can be handed no socket and no memory, so both sides open named pipes and a file in `/dev/shm` by their names. The two hosts, for 64 and for 32 bits, are inside the Linux program. [WINDOWS_PLUGINS_ON_LINUX.md](WINDOWS_PLUGINS_ON_LINUX.md), section 9, has the whole of it.
- **The event loop** of a VST3 plugin: some plugins ask for it once for the whole file, others for each plugin. So both hosts are looked after in `idle`.

---

## 9. Projects on disk

![Project file, history and format versions](diagrams/09-project-file.svg)

### One file, a database

A project is one SQLite database file. Samples are inside it, or beside it in a project folder with relative paths (req 14, 15).

| Requirement | How SQLite meets it |
|---|---|
| Never lose work; recover after a crash | Every save is one all-or-nothing transaction |
| Saving stays quick however long the history is | A save writes only what changed and adds the new history steps. Nothing is rewritten |
| History and snapshots in the file, with sizes shown | Tables, and sums over them |
| A damaged history must not stop the project opening | The current document is stored whole, on its own. The history is read separately |
| Readable | The document is stored as JSON text. Any SQLite tool can open the file |
| Works the same on Linux, Windows and macOS | One library, built in |

Samples are stored once each, under a hash of their contents. What was imported is kept byte for byte. What is recorded or edited is stored without loss.

As built in Stage 1: the hash is BLAKE3 of the file as it was imported. The `samples` table has a row for each sample: hash, name, and either the bytes or the name of a file. A project that keeps its samples beside it has them in a folder named after the project file (`song.samples` beside `song.noot`), each as its hash's first eight characters and its name. Changing between the two moves the samples at the next save. Saving under a new name takes the samples along.

### History in the file

- A history step is one row. Steps are only ever added.
- A snapshot is a full document. It shares samples with everything else through the hashes.
- **Dropping history** deletes the steps before a snapshot, then deletes every sample that the current document, the kept snapshots and the remaining steps no longer mention, then compacts the file. The sizes in C06 are read before anything is touched.
- **Save a copy without history** writes a new file with only what the document and the chosen snapshots use.

As built in Stage 2: the `history` table has a row for each step that can be undone, numbered in order. A save writes only the rows that are new or have changed, and deletes the rows of steps that were undone and then replaced. On opening, each step is checked against the document by applying its inverse to a copy, newest first. A step that cannot be read or does not fit ends the history there, the user is told, and the project opens. Steps that were undone and could be redone are not kept.

As built in Stage 2, snapshots and dropping: a snapshot is a row of the `snapshots` table: an id, a name, the time, how many steps were done when it was taken (its place in the list) and the document as JSON text. The app keeps them beside the history and writes them all at each save. Going back to one is the operation `SetDocument`, whose inverse is the document it replaced, with the id counter kept at the larger of the two so that an id is never used twice. When steps that were undone are replaced by a new one, a snapshot that was among them moves to where the history forked. A save takes its parts as `noot_storage::Parts` (samples, history, snapshots, sweep). The sweep is what dropping history asks for: after the rows are written, every sample whose hash is in neither the document, a history row nor a snapshot is deleted, with its file if it was kept beside the project, and the file is compacted with `VACUUM`. The app works the sizes out itself while the history screen is open (`App::history_sizes`): the text of each step, cached, the text of each snapshot, and the samples that the document, the steps that stay and the snapshots that stay mention, each counted as the wav file it would make. A copy without history is a new file written to one side and moved into place, with no history rows. None of this needed a new save format: the tables are found by name, and a file with no `snapshots` table has no snapshots.

### Format versions

- The `meta` table has the same shape in every version, for ever. It holds the save format version, the NootTracker version that wrote the file, and the oldest NootTracker version that can read it. That last value is how an older program can say "this needs 0.9 or later" about a file it cannot understand (C01).
- Opening an older file runs a chain of small upgrades in memory: format 3 to 4, 4 to 5, and so on. The file on disk is not touched. The first save keeps the old file as a backup.
- Snapshots are documents, so the same chain upgrades them. History steps are upgraded where the operation still exists. Where one cannot be, the history starts from there and the user is told before saving.
- Each module's saved settings carry that module's own version, and the module upgrades them itself in `load`.
- Presets, saved groups, chord progressions, templates, hardware setups and settings are small files with the same kind of header.

  As built in Stage 2: a preset is a JSON file ending in `.nootpreset`: a `format` number (1), the kind of module it is for, the value of each setting under the name of the setting, and the time settings held in beats. Reading by name means a preset still loads when a module gains or loses a setting; a preset with a later format number is refused. Presets are kept in `presets/<kind of module>/` in the settings folder.

  As built in Stage 2: the templates are not files yet. The four that ship (Empty, Starter kit, Tracker classic, Loop station) are a list in the program (`TEMPLATES` in `noot-app`): a name, a tempo, and the kind and name of each module. A project is made from one by adding the modules to the left of the sound card output, wiring each to it, and giving each an empty pattern of four bars. The program itself starts from the Empty one, so there is one way a new project is made. The Loop station (S5.11) is a chain with groups and a view of the controller editor, and is put together by a function of its own.
- A folder of test files, one or more for every past format, is opened by the tests on every build.

### Autosave

Autosave is an ordinary save to a side file, on a background thread, from a document pointer. It cannot disturb the sound or the screen. A side file found at start means the last session ended badly, and recovery is offered with the history intact.

As built in Stage 1: the side file is the project's name with `.autosave` added, or `untitled.autosave` in the settings folder for a project that has no name yet. It is written whole under another name and then moved into place, so a crash while autosaving leaves the last good one. It is written a minute after a change, and removed by a save and by leaving properly. Since S2.12 the history is in it.

---

## 10. The user interface

### Toolkit

**egui drawn with wgpu, on our own winit event loop.** Decided on 2026-12-04 by the Stage 0 check.

- Immediate mode suits this program. Every frame is drawn from the current document and the current meters. There is no second copy of the state to keep in step.
- The big views (tracker, timeline, graph, mixer, sample editor, controller desks) are custom drawing in any toolkit. egui gets out of the way for those and supplies the ordinary parts (settings pages, dialogs, lists).
- It runs on Linux, Windows and macOS, and has accessibility support.

The check built the tracker grid and the module graph in the mockup look (`noot-ui`). It ran on integrated graphics (AMD Radeon 680M through Vulkan) at 1920 x 1080 and 100% scale. To repeat it: `cargo run --release -p noot-ui --example toolkit-check -- shots DIR | time | windows`.

| Check | Pass | Found |
|---|---|---|
| Montserrat Light is clear at the smallest sizes at 100% scale, light and dark | judged against A06 | Clear from 9 px up in both themes. The font's weight axis is used directly, so Light is the true 300 weight |
| The brushed-metal look with soft shadows is reachable | judged against A03 | Yes. The metal and the dotted floor are small tiling textures, caps and wells are gradient meshes, and the shadows are egui's own |
| Frame time with a full tracker and a 300-module graph | under 8 ms on integrated graphics | Full tracker (12 tracks, 256 rows): 1.9 ms in a window. 300 modules all in view: 4.4 ms in a window, 7.0 ms at worst. Counting the time the graphics card takes to finish as well: 1.3 ms and about 7 ms, with single frames of 9 to 10 ms |
| A second window on another monitor | works | Works: two windows on two monitors, each at about 58 frames a second (the timer asks for 60). Under Wayland the desktop places the windows, not the program |

The graph passes with little to spare. What the check taught, and the design now follows:

- **Each window has its own egui context**, and all windows share one graphics device. Two windows on one context throw away each other's laid-out text on every frame: 6.6 ms a frame where 0.5 ms was expected.
- **Far-away modules are drawn as a box and a name.** Below 60% zoom the dials and small print cannot be read, and building their shapes was most of the frame: 20 ms for 300 modules before, 4.4 ms after. The next step, when more room is needed, is to keep each module's shapes from one frame to the next.
- **Shapes are built on one thread.** egui can spread that work over several cores. It helped the heaviest frame, slowed the ordinary ones, and woke many threads on every frame beside the audio thread.
- **Frames are paced by a timer**, not by waiting for the monitor inside the draw call, so a slow monitor cannot hold another window back.
- egui 0.38 needs Rust 1.95 or later. `rust-toolchain.toml` names the version the project is built with.

Not checked yet: screen readers (nothing uses egui's accessibility support so far), touch screens, macOS, and Windows but for a trial under Wine (see below).

As built in Stage 6 (S6.28), a program for Windows: it is built on Linux for the target `x86_64-pc-windows-gnu` with the MinGW compiler, which also builds the C code of SQLite and of the Ogg Vorbis writer. Three things in the code are for Linux only, and each has a stand-in for other systems that is chosen when the program is built (`cfg(target_os = "linux")`). In `noot-io`, `rt.rs` asks for real-time scheduling for the audio thread: elsewhere it asks for nothing and says that it got nothing. In `noot-plugins`, the hosts of the three formats, the guard against a crash (signals, in C) and the bridge to a process of its own (shared memory, a futex, a Unix socket) are left out: elsewhere a plugin file is found and listed, and trying it or loading it gives the reason, "plugins are hosted on Linux only so far". The windows of plugins in `noot-io` are X11 windows, which builds for Windows and is never reached there. One thing was changed for every system: the surface that a window is drawn on is now made on the thread that made the window (`Drawing::painters`, called from `resumed`), and is then handed to the thread that draws. On Windows a window gives its handle to no other thread, so the program stopped at its start with "the underlying handle is not available". The test plugin of the tests is not built for Windows, so `cargo check --workspace` fails for that target in that one package.

As built in S6.68, the program for Windows hosts VST3 plugins, and what the paragraph above says of plugins and of the test plugin is true of the other three formats only. The VST3 host (`vst3.rs`, `vst3/host.rs`) is one piece of code for both systems. Four things differ, each chosen when the program is built. The library of a plugin is `Contents/x86_64-win/<name>.vst3` in its folder, or the plugin is that one file, and it is told that it is loaded with `InitDll` and not with `ModuleEntry`. The 16 bytes that name a class are kept by Windows with the first eight in another order: `in_one_order` turns them, so that a plugin has one name in a project on every system. The window that a plugin draws in is a Win32 window (`window_win.rs` in `noot-io`, with the same functions as the X11 one), and the plugin is handed its `HWND`. A plugin on Windows gets its timers and its own messages from Windows, and Windows gives them only to a thread that fetches them: `noot_plugins::idle`, which the thread that draws calls every frame, fetches them (`noot_io::pump`), for at most 8 ms at a time. That thread is not the thread of the window of the program, so it fetches nothing that is meant for that window. The run loop that the host offers a plugin (`IRunLoop`, timers and files) is a thing of Linux: on Windows it is still there, and its timers ring, but no plugin asks for it. There is no guard against a crash and no bridge on Windows. A file is still tried in another run of the program when it is found, and that run is now started by the path of the program where there is no `/proc/self/exe`.

As built in S6.71, the window of a plugin on Windows is a child of the window of the program: `WS_CHILD` with a caption, a system menu and a frame to size it by, in the middle of its parent. `noot_ui` hands `noot_io` the handle of the first window (`set_main_window`). The parent belongs to the thread of winit, and the child to the thread that draws, which makes it and fetches its messages: Windows allows a child whose parent is of another thread. `dock` changes the style and the parent of the same window, so the plugin keeps the `HWND` that it was handed and is told nothing. A click in a child takes the keys, so a click in the window of the program gives them back to it (`keys_to_main_window`). Nothing that egui draws can be over a child window. While the program asks a question, shows the list of modules or has a popup open, `noot_ui` says so each frame (`hide_docked_windows`), and each window that is inside moves itself far out of its parent the next time its events are asked for, and back after that.

Because `noot-ui` decides nothing, changing toolkit would still mean rewriting drawing code, not the program.

### Two threads for input and drawing

The window event thread receives every key and mouse event the moment it arrives. If the key is a note key in the current mode, it is sent to the engine at once. Everything is then passed on to the UI thread, which draws. So the delay from key to sound does not include waiting for a frame. MIDI never touches either thread on its way to the sound.

As built in Stage 1:

- The application (`noot_app::App`) is made on the drawing thread and lives there. The event thread holds only `LiveInput`, the way from a note key to the engine's ring. The drawing thread switches it off while a text field or a question has the keyboard, and a key with Ctrl, Alt or Shift held is a command, not a note. A key going up always gets through, so no note is left sounding.
- **The keyboard belongs to the commands.** egui would use Tab and the arrow keys to move from one control to the next, and Space to press the one it is on. So while no text field is being typed in, a control that is nowhere on the screen holds egui's keyboard focus and keeps those keys.
- **The screens are tested with no window and no graphics card.** A test display feeds mouse and key events to the real application and the real drawing code, and reads back every piece of text that was drawn and where. The tests click, drag, wire and type as a user does (`noot-ui/tests`).

Frame times of the real screens, measured as in the table above (1920 x 1080, no window): the pattern editor 0.8 ms, a full tracker (12 tracks, 256 rows) 2.1 ms, the module editor with a few modules 0.8 ms, 300 modules all in view 4.1 ms and 7.5 ms at worst. In a window on the demo project a frame took 1.1 ms.

### Commands

Every action is an entry in the command registry: id, name, default key, the context it works in, a line of help, and whether it is an "edit" or a "play" action. One registry feeds the key map and key settings, the menus, command search (A03), the help area, tooltips, lock mode, and MIDI bindings for actions. Adding a command adds it to all of those.

As built in Stage 2: the registry is a list in the program (`COMMANDS` in `noot-app`) and holds the key each command comes with. The settings hold a key only for a command whose key the user changed (`Settings::keys`, by the id of the command, empty for no key), and `App::key_of` gives the key in force. Pressing a key, the help area, tooltips, the key list on the settings page and command search all ask it, so a changed key shows everywhere at once. Command search (`App::search`) goes over the registry and adds a line to add each kind of module and a line for its help page. What is found carries the action it would run and whether it works where the user is. Full-screen editing is a flag of the view (`View::full_screen`), not a setting: the screen leaves out its bars and the editors leave out their side panels while it is set. Text weight and size are settings. The size is the zoom of the whole screen, so every measurement in the editors stays in points, and the weight is the weight the body font is built at.

### Drawing big projects

- Only what is in view is laid out and drawn.
- What a block shows (rhythm strip, hit grid, contour and the rest, req 10) is drawn once into a cached picture, keyed by the pattern's version, the display and the size. Scrolling a long song is then copying pictures.

  As built in Stage 2: the choice is part of the document, `Document::block_display` for the project and `Lane::display` for a lane that has its own, so both are saved and undone like any edit. The display for new projects is a setting. `Pattern::notes` in `noot-doc` gives the notes of a pattern as a picture needs them: the start in rows (the delay column included), the length (until the next note, note off or cut of the track), the pitch and the volume. The song editor keeps these, with the list of different pitches, for each pattern it has drawn, and works them out again only when the pattern is another `Arc` than the one it was made for: an edit makes a new one, so nothing has to be told. What is cached is the notes, not a picture: the shapes are drawn again each frame, once for each time the pattern plays through in a block and only for the turns that are in view. No picture is copied yet; frame times with these displays have not been measured on a big song. Which display a block gets when there is not the room for the one chosen is one rule in one place (`display_that_fits` in `noot-app`), from the room under the name of the block, the width of a row of the pattern, and how many different notes it plays.
- Waveforms are drawn from ready-made peak tables at several zoom levels, built by a background job.

  As built in Stage 2: there is one peak table for a sample, the lowest and highest value of each run of 256 frames of each channel (`Peaks` in `noot-app`). It is made on the UI thread the first time the sample is drawn, kept under the hash of the sample, and not stored in the project. A pixel that covers fewer than two runs is read from the sample itself, and when there are fewer frames than pixels the wave is drawn frame by frame.
- Theme, colours, text weight and scale (C07) are data. Widgets never hold a colour or a size of their own.
- The rule that a setting is shown "by more than colour alone" (req 3) is built into the shared widgets (switch, toggle, segmented choice), so no screen can get it wrong.

---

## 11. Where the delay comes from

![Where the delay comes from](diagrams/10-latency.svg)

What the design does to stay inside these figures:

- The engine runs in the sound card's own callback and fills the block it is given.
- The audio thread, and the workers, are given real-time priority by `noot-io`. So is the sound server's own thread inside the program, where there is one (see below).
- Nothing they need is behind a lock, the allocator or the disk (section 3).
- Note keys skip the frame. MIDI is stamped with the time as it arrives. Two modes: "at once" (lowest delay, the default for playing) and "even" (every note delayed by exactly one block, for tight recording).

  As built in Stage 3 (S3.6): `noot_io::midi` lists the inputs, opens one by name and calls back with each note and the time it arrived (`now()`, nanoseconds on one clock for the whole program). The callback runs on the input's own thread and pushes a `LiveNote` with that time (`at`) into the same ring as the note keys, through `LiveInput::midi`; nothing waits for the screen. The sound card's callback calls `Engine::process_at(block, now())`. At the start of a block the engine takes the notes out of the ring into a list of fixed size (256), each with the frame of the block it is heard at: frame 0, or in even mode (`Command::Even`) the time of the note less the time the block before began, in frames. Each chunk then gives a module its notes whose frame falls in that chunk, in the order they were played, before the events of the pattern at the same frame. A note of the computer keyboard has no time and is always at frame 0. In `noot-app` the inputs are behind the `Midi` trait (`MidiPorts` for the system, `NoMidi` for tests and for runs with no window), given with `App::set_midi`.

  As built in Stage 3 (S3.7), MIDI learn: the learned controls are `Document::midi`, a list of `MidiLink` (channel, number of the controller, and a `MidiTarget`: a controller with the way it goes, or a `ParamRef`). The plan carries them (`Plan::learned`), each with a small cell that outlives the plan: how many times the control has been moved, and how far along its travel it is. A controller message goes from the thread of the MIDI input into a second ring (`LiveIn::controls`) through `LiveInput::control`, which also keeps the last control moved for learn to pick up. At the start of a block the engine takes the messages out and `control::hear` acts on each: a controller is put where the control is, as `take` does for a hand, and a setting has the base value of its slot written. Nothing waits for the screen. The app follows on its tick (`App::follow_hardware`): while the count of a cell is not the one it last wrote for, the controller is shown where the cell says, and when the count has stood still for 6 ticks the place is written into the project. Writing it only when the control rests keeps the project from sending a stale place back to the audio thread while the hand is still turning. A hardware setup is a JSON file with a `format` number (1) and each control by the names of what it moves, since ids are a project's own.

  As built in Stage 3 (S3.8), note links: a note link is a `Link` of `LinkKind::Note` between two modules, which the document has had since Stage 1. Modules do not declare note ports: any module can be played, so any module but the sound card output can be at either end. `run_order` counts a note link as it does a sound link, so the module that passes notes on runs first and a ring is refused. Each node of the plan has the nodes its note links lead to (`notes_to`). In a chunk, once a node has gathered its events (what was passed to it, its patterns, the notes played by hand, put in the order of their frames), the note events among them are copied into the event list of each node it leads to, before the node runs. The number of a note that is passed on is made from the id of the module that passes it and the note's own number (`passed_on`, with a bit that no other note has), so a note off still finds its note on after the plan has changed, and notes from different places never share a number. When a new plan no longer has a note link of the old one, the module it led to is sent "all notes off".

  As built in Stage 3 (S3.8), MIDI out: the module `noot.midi_out` is a module like any other to the document and the pattern editor, with no ports and a `process` that does nothing. The engine knows its kind (`MIDI_OUT`, as it knows `OUT`): for such a node it turns the note events of each chunk into MIDI messages (`midi::Sounding`, kept in the node's cell so that it outlives the plan: the notes that sound on the hardware, each with the channel and key it was sent on) and pushes each as a `MidiMessage { at, bytes }` into a ring of 1024 that `start` returns the other end of. `at` is on the clock of `noot_io::midi::now`: the time the block was asked for (`process_at`), plus the length of one block, plus the place of the frame in the block; 0 where blocks have no time. `noot-app` keeps the end of the ring in `LiveInput` (`sent()` empties it), and the `Midi` trait has `outputs` and `send_to`. `MidiPorts` starts one thread, "midi out", which every millisecond takes what `sent()` has, keeps it in the order of its times (`midi_due`) and sends what is due to each open `noot_io::midi::MidiOut`. Nothing on the audio thread waits for it. A `MidiOut` that is dropped sends "all notes off" (controller 123) on each channel.

  As built in Stage 3 (S3.9), inputs after the first: the gate (`noot.gate`) is the first module with two inputs, "in" and "key". The document and the engine have carried the input of a link (`Link::to_port`) since Stage 1, and each input has its own buffer that the links to it are mixed into, so nothing changed there. `Action::AddLinkTo { from, to, input }` makes a link to an input by its number, and the module editor draws each input after the first as a smaller port on the left edge of the box.
- Samples and buffers are touched once when they are loaded, so the first note does not pay for it.
- Silent modules are skipped, and each module's CPU time is shown, so the heavy one is easy to find and freeze.
- The time the callback takes is measured every block. The worst recent figure, as a share of the block time, is the "dropout risk" meter in the transport. Dropouts are counted and shown, never hidden.
- Recordings and loops are shifted by the measured in + out delay, so they land on the beat.

### Measured in Stage 0

On the development machine: a 16-thread laptop, Debian's stock kernel (6.12, "voluntary" preemption), sound through PipeWire to a USB sound card. The test tune was played in silence through `cpal` on ALSA: `noottracker --frames N --seconds 3600 --volume 0 --no-window`. Late blocks were read from the sound server with `pw-top` (the ERR column).

| Block | Longest callback, as a share of the block | Late blocks counted by the sound server | Underruns reported to the program |
|---|---|---|---|
| 64 frames (1.3 ms) | 15.3% | 902 in an hour | 13 |
| 128 frames (2.7 ms) | 11.0% | 10 in an hour | 0 |
| 256 frames (5.3 ms) | 2.0% | 0 in a minute (not run for an hour) | 0 |

What this showed:

- **The program's own side holds.** The callback never came near the length of a block at any size.
- **Through ALSA the program does not see every dropout.** On a PipeWire desktop, ALSA output is handed on by a PipeWire thread inside the program. When that thread is late the sound server does not wait for it. It counts a late block, and the program is not told: in the hour in which the sound server counted 902, the program heard of 13 underruns. So the count in the transport is a lower limit on this route.
- **That PipeWire thread was not real-time.** PipeWire asks the desktop portal for the priority. The portal on this desktop refuses, and PipeWire does not notice. With every core busy the sound server counted 2087 late blocks in 36 seconds. `noot-io` now asks RealtimeKit for that thread as well: 16 in the same test.
- **64 frames is at the edge of what this kernel does.** With no sound involved, a real-time thread that asked to be woken every 1.33 ms was woken up to 1.2 ms late within a minute. A 64-frame block leaves 1.33 ms in all for the sound server's thread, PipeWire's thread in the program and the audio thread, and each has to be woken. That is the likely cause of the late blocks that remain: about 1 in 3000 at 64 frames, and 1 in 135 000 at 128. It is not proved: the usual remedy, a kernel set for low delay (full preemption, or a real-time kernel), was not tried here.

What follows from it:

- **Input (Stage 5) comes through JACK.** `cpal` has no stream that carries in and out together, and on ALSA they would be two threads with a ring each on top of the one above. JACK gives one callback for both, runs on PipeWire as well as on a JACK server, and tells the program about every late block. So the JACK backend moves from Stage 6 to S5.1, and the backend trait arrives with it. JACK transport stays in Stage 6. `cpal` on ALSA stays as the route that needs nothing installed.
- **As built in Stage 5 (S5.1), the input does not come through JACK yet.** There is no JACK server on the machine the program is built on, so it could not have been tested. The input is a `cpal` stream of its own (`AudioIn`), and a ring (`Ears`) hands its sound to the callback of the output, so the engine still works on both in one go (`Engine::process_with`). On PipeWire both run on one clock. A sound takes four blocks to go out and come back, where one callback for both would take two or three. The user can measure it, and recordings are moved back by it. JACK comes with S6.8.
- The settings page for the audio system (S1.7) should say which block sizes are safe on the machine, from a measurement like this one, not offer 64 frames as if it always worked. On this machine no size has yet been shown clean for an hour. As built in Stage 1 the page does less than that: it offers every size, counts the dropouts at the one in use, and says so when there have been any. It does not measure ahead of time.

---

## 12. Sync with the outside

The song clock has one master at a time: its own tempo, MIDI clock in, Ableton Link, or JACK transport (req 12). An outside clock is followed by steering the tempo gently, chunk by chunk, toward the position the outside clock implies. Because ticks become samples only at the last moment (section 5), nothing else in the engine knows or cares where the tempo came from. MIDI clock out and Link are fed from the same clock.

As built in Stage 6 (S6.8), for the MIDI clock only: `noot-engine/src/outside.rs`. The thread of a MIDI input puts each message and the time it came into a ring (`LiveIn::clocks`). At the start of a block the engine takes them out. `Follower` lays a line through the last pulses and gives a `Pace`: the tempo of the clock, which the modules are told, and the speed to run the song clock at, which is a little more or less while the song is led to its place. A song that is more than a quarter of a beat out jumps. The place aimed for is that of the moment the block is heard. `Sender` makes the messages that go out, which are timed as the notes of a MIDI out module are and go through the same ring and the same thread. The engine counts the starts and stops that came from outside (`Telemetry::clock_turns`), and the app goes along with them at its next tick.

---

## 13. How to extend it

| To add | Touch | Nothing else changes because |
|---|---|---|
| A built-in module | one file in `noot-modules`, in the folder of the module and of its version | screens, presets, undo, columns and help come from the descriptor |
| A user module | one file in the modules folder | it is the same interface |
| A plugin format | one adapter in `noot-plugins` | an adapter makes a plugin a module |
| A new ability for modules | one extension in `noot-module-api` | extensions are optional and asked for by name |
| A stage on links | the link pipeline in `noot-engine`, two fields in `noot-doc` | link settings are parameter slots already |
| A scale or a family of scales | a data table in `noot-music` | numerals, chord lists, scale lock and transpose read the table |
| A way to draw a block | one implementation of the block display trait in `noot-ui` | settings, toolbar and lane menus list what is registered |
| A controller type | one widget in `noot-ui`, one blend rule in the control map | tagging, learn, takeover and recording work on slots |
| An action | one entry in the command registry | keys, menus, search, help and lock mode read the registry |
| An edit that can be undone | compose the primitive operations | history and saving work on operations |
| A file to import or export | one reader or writer in `noot-storage` or `noot-render` | they produce or consume documents and float audio |
| A sound system or an operating system | one backend in `noot-io` | nothing above it holds a system detail |
| A change to the save format | one upgrade step and one test file | old files run the chain |

---

## 14. Libraries

Candidates, to be confirmed (maintenance, licence) when the stage that needs each one starts.

| Need | Candidate |
|---|---|
| Audio in and out | `cpal` (ALSA) for output and for input, as two streams with a ring between them (section 11). A JACK backend through `jack` may come with S6.8 |
| MIDI | `midir` |
| Rings, deferred drop, allocation trap | `rtrb` and `assert_no_alloc` (in use); `basedrop` when the collector is built |
| Real-time priority | a direct `pthread_setschedparam` call through `libc`; RealtimeKit, reached with `zbus`, when a desktop refuses that (`audio_thread_priority` is MPL-2.0, so it is left out) |
| Decoding audio files | `hound` for wav (in use). `symphonia` is MPL-2.0, so it is left out (decision 5 below): decoders for FLAC, Ogg Vorbis and MP3 are chosen in Stage 2 from permissive ones |
| Encoding | `hound` (wav); FLAC and Ogg Vorbis encoders chosen in Stage 2 |
| Sample hashes | `blake3` (in use) |
| Resampling, FFT, loudness | `rubato`, `rustfft`, `ebur128` |
| Project file, settings | `rusqlite` with SQLite built in; `serde` and `serde_json` (all in use) |
| Shared, unchanging collections | `Arc` and `Vec` from the standard library so far: an edit copies a list of pointers. `im` if a project grows large enough to need it |
| Screen | `winit`, `wgpu`, `egui` with `egui-wgpu` and `egui-winit`; `pollster` to wait for the graphics device |
| Running the model for stems | `rten` and `rten-tensor` (in use): they run the ONNX files of the Spleeter model, which the user fetches. The fetch itself is done by the `curl` or the `wget` of the computer, so the program has no network code |
| Loading drop-in modules | `libloading` |
| Plugins | `clap-sys` (CLAP) and `vst3` (VST3), which are bindings only; our own structs for LV2, with `oxttl` to read its text files; `x11rb` for their windows; `cc` for the few lines of C in the guard |
| Link | `rusty_link` |
| Time-stretch for the clip player and the beat slicer | our own code, `noot-dsp/src/stretch.rs`. For the slices of a drum loop it starts again at each marker (`Stretch::jump`), and keeps its grains off the hit at the start of a slice and off the next slice (`Stretch::next_within`) |
| Tests and measurement | `proptest`, `criterion`, `cargo-fuzz`; `png` for pictures of the screen; `cargo-deny` for the licence check |

---

## 15. Decisions

### Made here

| Decision | Why | What was turned down |
|---|---|---|
| The audio thread runs a compiled plan and never sees the document | Edits cannot disturb the sound; swapping is one pointer | Locking a shared graph: any lock on the audio thread can cause a dropout |
| The document is a value that is never changed in place | Free snapshots for save, compile and render; safe undo | Editing in place with hand-written undo for each action |
| History is a list of a few primitive operations | It can be saved, shown and upgraded | Saving whole copies per step (too big); one bespoke undo record per command (too many shapes to upgrade) |
| Chunks of at most 64 frames inside the block | Same sound at any block size; fast control; short feedback | One pass per block: behaviour would change with the buffer setting |
| Time in whole ticks, 184 504 320 to the beat | Every rows-per-beat and every nudge is exact | Floating-point beats: rounding at loop points |
| Randomness worked out from a seed and a count, with no running state | Stems add up; a render can be repeated | A running generator: results depend on what else is playing |
| Controllers and MIDI learn run in the engine | Hardware control does not depend on the screen | Mapping on the UI thread: adds a frame of delay and stalls when the screen is busy |
| One module interface with a C ABI and optional extensions | Drop-in files work; old modules keep working | Passing Rust types between separately built code: breaks with every compiler |
| Engine and screen in one process | Simple, and the fastest path between them | Two processes: safer against a UI crash, but everything in section 3 would have to cross a process border |

### Confirmed on 2026-12-04

1. **The project file is a SQLite database**, with the document stored as JSON text inside it. "Readable" means "can be opened and understood with common tools".
2. **UI toolkit:** egui is the first choice, decided for good by the Stage 0 check. The check passed (section 10), so egui it is.
3. **Control links may form a ring** (one link read a chunk late). Audio loops still need a delay module, as the requirements say.
4. **Smart transpose "keep notes close" means close to the written note**, not to the note played before. This is what makes the pitch tables and the "as heard" view exact.
5. **Licences: as permissive as possible.** Libraries are chosen from MIT, Apache-2.0, BSD, ISC and the like. Weak or strong copyleft libraries (MPL, LGPL, GPL) are left out where there is a choice. So Ableton Link needs its separate licence or is dropped (the time-stretch of Stage 5 is our own code and needs no library). The system's own ALSA library is LGPL and is only linked at run time, which cannot be avoided on Linux. The licence of NootTracker itself is still to be named (MIT or Apache-2.0 is the usual permissive pair for Rust).
