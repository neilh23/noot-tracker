#!/bin/sh -e
# Makes the pictures of the README and the manual again, from the screens as the program
# draws them now. Needs ImageMagick (convert) for the one picture that is cut to size.
# HOME is set so that no path of the machine it runs on gets into a picture.
cd "$(dirname "$0")/../.."
out=$(mktemp -d)
cargo build -q --release -p noot-ui --example toolkit-check
tool=${CARGO_TARGET_DIR:-target}/release/examples/toolkit-check

# shot <case of the tool> <name of the picture> [light|dark] [height] [width]
shot() {
    HOME=/home/you "$tool" shots "$out" "$1" "${5:-1280}" "${4:-720}" > /dev/null
    cp "$out/$1-${3:-light}.png" "docs/images/$2.png"
}

shot start start
shot modules modules
shot search search
shot add-module add-module
shot modulators lfo
shot groups groups
shot mixer mixer
shot full-view-wavetable wavetable
# The panel of the drone is taller than the others.
shot full-view-drone drone light 1160
shot full-view-effects-loop effects-loop
shot full-view-feedbacker feedbacker
# Six boxes with a picture each need a wider floor.
shot visualizers visualizers light 900 1600
shot pattern-full pattern
shot pattern-full dark dark
shot pattern-letters pattern-columns
shot letters letters
shot knob-letters knob-letters
shot lines lines
shot variation variation
shot song-chords song
shot chord-editor chords
shot launcher launcher
shot browser browser
shot sample-loader sample-loader
shot sample-slices sample-editor
# The tools of a sample with a tempo and with stems need a wider window.
shot sample-tempo sample-tempo light 810 1440
shot sample-stems sample-stems light 810 1440
# The dialog shows the text of every way only in a window 860 points high or more.
shot sample-stems-dialog sample-stems-dialog light 900 1440
shot full-view-vocal-by-note vocal
shot pattern-vocal pattern-vocal
shot voice-notes voice-notes
shot full-view-sample-recorder sample-recorder
shot loops-perform loops
shot loops-slots matrix-slots
shot controllers controllers
shot performance performance
shot render render
shot history history
# The settings page is drawn whole, and is long: the picture is its top.
shot settings settings
convert docs/images/settings.png -crop 1280x720+0+0 +repage docs/images/settings.png

rm -r "$out"
