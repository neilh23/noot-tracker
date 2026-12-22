# NootTracker - design

Everything that describes how NootTracker will look and how it will be built. What it must do is in [../REQUIREMENTS.md](../REQUIREMENTS.md).

| File | What it is |
|---|---|
| [ARCHITECTURE.md](ARCHITECTURE.md) | How the program is put together: crates, threads, how audio flows, the module interface, the project file, and the choices that still want a yes or no (section 15) |
| [IMPLEMENTATION_PLAN.md](IMPLEMENTATION_PLAN.md) | What to build and in what order: Stage 0 to Stage 6 as work packages, with tests, performance checks and risks |
| [MODULES.md](MODULES.md) | How to write a module of your own, and how to put it in the modules folder |
| [diagrams/](diagrams/) | The 12 diagrams used by the two documents, as SVG |
| [DRONE.md](DRONE.md) | Research and design for the Drone module, with three ways to steer it. The user chose the map (A) with the displays of the field (C). It is built as S6.51, and section 3.9 says how |
| [mockups/index.html](mockups/index.html) | The 43 screen mockups (A01 to F03), with screenshots in `mockups/screenshots/`. D01 to D04 are VocalNoot ("Vocal synth" in the screenshots), whose design is in [../VOCAL_SYNTH.md](../VOCAL_SYNTH.md). F01 to F03 are the drafts of the drone module |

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
