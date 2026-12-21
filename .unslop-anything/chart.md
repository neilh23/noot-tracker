# Chart

Written by the review of 2026-12-21 from the code and the requirements. The owner did not answer the chart's questions yet: correct any line that is wrong.

Stack: Rust, egui 0.38 with winit and wgpu. Every control is painted by the program (`crates/noot-ui`).
Platforms: desktop only: Linux and Windows. No phone, no tablet, no web.
Visits: on

## Top tasks
1. Start a project from a template (the start screen).
2. Enter notes in a pattern with the note keys (the Pattern tab).
3. Arrange patterns into a song, or play them from the launcher (the Song tab).
4. Add modules and link them (the Modules tab).
5. Save the project and render it to a sound file.

## Users and context
People who make music at a desk with a keyboard and a mouse, often with a MIDI keyboard. Some play it on stage (the Controllers tab in performance mode).

## Brand
- Color: orange #e0661a for what is switched on, blue #2a76c6 for what is selected, amber #ffbb6e on near-black for the transport display (`crates/noot-ui/src/theme.rs`).
- Type: Montserrat for words (weight 300), Inconsolata where columns must line up, small spaced capitals for section labels.
- Keep: the look of the mockups A01 to D04, which the owner approved on 2026-12-17: brushed metal bars, the amber display, the penguin logo (`assets/logo.svg` is the owner's own file).
- Style: none

## Accepted
- Sizes for phones and tablets are not reviewed: the program is for the desktop only (from the requirements).

## Off limits
- `assets/logo.svg`: the owner's file.
