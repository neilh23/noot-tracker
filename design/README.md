# NootTracker - design

Everything that describes how NootTracker will look and how it will be built. What it must do is in [../REQUIREMENTS.md](../REQUIREMENTS.md).

| File | What it is |
|---|---|
| [ARCHITECTURE.md](ARCHITECTURE.md) | How the program is put together: crates, threads, how audio flows, the module interface, the project file, and the choices that still want a yes or no (section 15) |
| [IMPLEMENTATION_PLAN.md](IMPLEMENTATION_PLAN.md) | What to build and in what order: Stage 0 to Stage 6 as work packages, with tests, performance checks and risks |
| [../docs/WRITING_A_MODULE.md](../docs/WRITING_A_MODULE.md) | How to write a module, step by step: inside the program or as a file of its own. It has the rules that every module keeps, the interface, the sound library and two examples |
| [MODULE_REVIEW.md](MODULE_REVIEW.md) | The two reviews of all modules that the rules came from: what was found, what was fixed, what was left and why |
| [MODULE_VERSIONS.md](MODULE_VERSIONS.md) | How the versions of a module are kept |
| [diagrams/](diagrams/) | The 12 diagrams used by the two documents, as SVG |
| [DRONE.md](DRONE.md) | Research and design for the Drone module, with three ways to steer it. The user chose the map (A) with the displays of the field (C). It is built as S6.51, and section 3.9 says how |
| [VOCODER.md](VOCODER.md) | Research and design for the vocoder: the names of its two inputs, what other vocoders have, the settings, how it works. Built as S6.85 |
| [LETTERS.md](LETTERS.md) | A design for automation from the rows of a pattern: a letter, A to Z, moves settings of modules from a column of hex values. It has the corner cases, the order of work, what was decided and how the build differs. Built in version 0.0.6 |
| [SAMPLE_LOADING.md](SAMPLE_LOADING.md) | A review of how a sample is loaded, and the design of the sample loader: a file is heard before it is loaded, also at the pitch of a note key. Bookmarks, the samples that were loaded last, the samples of tracker files (.mod, .s3m, .xm, .it, .mptm), and a loop that goes back and forth. Built on 2027-01-02 |
| [SAMPLE_EDITOR.md](SAMPLE_EDITOR.md) | Research and design for the editor "Sample": a tab of its own, the bench, send to the slots of any module, tempo, beats and bars, and stems. It says what of a stem separator can be promised. Not built: it waits for the answers to its section 10 |
| [WINDOWS_PLUGINS_ON_LINUX.md](WINDOWS_PLUGINS_ON_LINUX.md) | How Windows plugins are loaded on Linux through Wine. The study: what was there, two trials, three ways and what each needs. Then what was chosen (way C) and how it is built: section 9. Built as S6.110 |
| [PLUGINS_TO_TRY.md](PLUGINS_TO_TRY.md) | The 20 most popular free VST plugins, to try with noot by hand: how the list was made, where each plugin is, what is known of it under Wine, and a table for what is found |
| [mockups/index.html](mockups/index.html) | The 53 screen mockups (A01 to H05), with screenshots in `mockups/screenshots/`. D01 to D04 are VocalNoot ("Vocal synth" in the screenshots), whose design is in [../VOCAL_SYNTH.md](../VOCAL_SYNTH.md). F01 to F03 are the drafts of the drone module. G01 to G05 are the letters of [LETTERS.md](LETTERS.md). H01 to H05 are the editor of [SAMPLE_EDITOR.md](SAMPLE_EDITOR.md) |

## Diagrams

| Diagram | Shows |
|---|---|
| [01-layers](diagrams/01-layers.svg) | Crates and which may use which |
| [02-threads](diagrams/02-threads.svg) | Threads, and the queues that cross the real-time border |
| [03-audio-callback](diagrams/03-audio-callback.svg) | Dataflow inside one audio callback |
| [04-graph](diagrams/04-graph.svg) | Audio through the module graph, and inside one link |
| [05-edit-to-sound](diagrams/05-edit-to-sound.svg) | An edit becoming a plan and being swapped in |
| [06-sequencer](diagrams/06-sequencer.svg) | Song clock to note events |
| [07-parameters](diagrams/07-parameters.svg) | Who moves a parameter: patterns, controllers, modulators |
| [08-module-interface](diagrams/08-module-interface.svg) | One interface for built-in modules, drop-in modules and plugins |
| [09-project-file](diagrams/09-project-file.svg) | Project file, history and format versions |
| [10-latency](diagrams/10-latency.svg) | Where the delay comes from |
| [11-render](diagrams/11-render.svg) | Offline render: song to file |
| [12-stages](diagrams/12-stages.svg) | Order of work |

## Rebuilding

```sh
node diagrams/build.js    # writes the SVG files next to it; needs only node
mockups/render.sh         # re-renders the mockup screenshots; needs google-chrome
```

The diagrams are drawn by `diagrams/build.js`. Edit that file, not the SVG files.
