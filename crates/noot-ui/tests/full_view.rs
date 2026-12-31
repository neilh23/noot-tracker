//! The parts that the full view of a module is made of: envelopes whose corners are dragged,
//! the bands of an equaliser as sliders, the drawbars of an organ as sliders, what a
//! modulator puts out as it moves, a meter, the table of a wavetable synth, the place in
//! the sample of a granular synth, the wave of a long file, and the map, the tones and the
//! ruler of rates of a drone.
//! And what else the full view offers: the presets of the module, the menu of a setting, and
//! the settings that belong together under one name.

mod common;

use common::{Display, SCREEN};
use egui::{Pos2, Rect, pos2, vec2};
use noot_app::{Action, Selected};
use noot_doc::{Id, LinkKind, ParamRef};
use noot_module_api::map;
use noot_modules::{drone, drums, envelope, eq, fm, granular, synth, wavetable, wind};

/// How wide the panel beside the floor is.
const PANEL: f32 = 380.0;

/// A new project with a synth called Lead, which is selected: its full view is in the panel.
fn with_a_synth() -> (Display, Id) {
    let mut display = Display::new();
    let synth = display.add("noot.synth", [200.0, 200.0]);
    display.run(Action::RenameModule { id: synth, name: "Lead".into() });
    (display, synth)
}

fn setting(display: &Display, module: Id, param: usize) -> f32 {
    display.app.doc().module(module).unwrap().params[param]
}

/// The envelopes drawn in the panel, from the top one down. Each is a line through five
/// places: where the note starts, the top of the attack, the end of the decay, where the key
/// is let go, and the end of the release.
fn envelopes(display: &Display) -> Vec<[Pos2; 5]> {
    let in_the_panel = |line: &&Vec<Pos2>| line.len() == 5 && line[0].x > SCREEN.x - PANEL;
    let corners = |line: &Vec<Pos2>| [line[0], line[1], line[2], line[3], line[4]];
    let mut found: Vec<[Pos2; 5]> = display.curves.iter().filter(in_the_panel).map(corners).collect();
    found.sort_by(|a, b| a[0].y.total_cmp(&b[0].y));
    found
}

/// The attack, the decay, the sustain and the release of the volume envelope of a synth.
fn volume_envelope(display: &Display, synth: Id) -> [f32; 4] {
    [synth::ATTACK, synth::DECAY, synth::SUSTAIN, synth::RELEASE].map(|param| setting(display, synth, param))
}

// ---- Envelopes

#[test]
fn the_full_view_of_a_synth_draws_its_two_envelopes_from_their_settings() {
    let (mut display, synth) = with_a_synth();
    assert!(display.shows("VOLUME ENVELOPE") && display.shows("FILTER ENVELOPE"));
    let [volume, filter] = envelopes(&display)[..] else { panic!("two envelopes are drawn") };
    let [start, top, settled, let_go, end] = volume;
    assert!(start.x < top.x && top.x < settled.x && settled.x < let_go.x && let_go.x < end.x, "{volume:?}");
    assert!(top.y < settled.y && settled.y == let_go.y && let_go.y < end.y && start.y == end.y, "{volume:?}");

    // With the sustain at the top there is nowhere for the decay to fall to, and a longer
    // release ends further to the right.
    display.run(Action::SetParam { module: synth, param: synth::SUSTAIN, value: 1.0, done: true });
    display.run(Action::SetParam { module: synth, param: synth::RELEASE, value: 4000.0, done: true });
    let now = envelopes(&display)[0];
    assert_eq!(now[2].y, top.y);
    assert!(now[4].x - now[3].x > end.x - let_go.x);
    assert_eq!(envelopes(&display)[1], filter, "the filter envelope is drawn from settings of its own");
}

#[test]
fn the_corners_of_an_envelope_are_dragged_to_set_its_times_and_the_level_it_holds() {
    let (mut display, synth) = with_a_synth();
    let before = volume_envelope(&display, synth);

    let [_, top, ..] = envelopes(&display)[0];
    display.drag(top, top + vec2(30.0, 0.0));
    assert!(volume_envelope(&display, synth)[0] > before[0], "further right is a longer attack");
    assert_eq!(display.app.undo_label(), Some("Change Lead attack"));

    // The end of the decay is dragged both ways: along for its time, up for the level held.
    let [_, _, settled, ..] = envelopes(&display)[0];
    display.drag(settled, settled + vec2(20.0, -15.0));
    let [_, decay, sustain, _] = volume_envelope(&display, synth);
    assert!(decay > before[1] && sustain > before[2], "a decay of {decay} ms to {sustain}");
    assert_eq!(display.app.undo_label(), Some("Change Lead decay and sustain"));
    display.click_on("Undo");
    assert_eq!(volume_envelope(&display, synth)[1..3], before[1..3], "the two are one step to undo");

    let [.., end] = envelopes(&display)[0];
    display.drag(end, end - vec2(30.0, 0.0));
    assert!(volume_envelope(&display, synth)[3] < before[3], "further left is a shorter release");
    assert_eq!(volume_envelope(&display, synth)[1..3], before[1..3], "and nothing else is changed");
}

#[test]
fn a_time_that_is_held_in_beats_is_drawn_as_long_as_the_beats_last_and_is_not_dragged() {
    let (mut display, synth) = with_a_synth();
    let free = envelopes(&display)[0];
    display.run(Action::HoldInBeats { module: synth, param: synth::RELEASE, on: true });
    display.run(Action::SetBeats { module: synth, param: synth::RELEASE, beats: 4.0, done: true });
    let held = envelopes(&display)[0];
    assert!(held[4].x - held[3].x > free[4].x - free[3].x, "four beats are two seconds: longer than 400 ms");

    // Its length is chosen from the lengths of notes, on its knob.
    display.drag(held[4], held[4] - vec2(30.0, 0.0));
    assert_eq!(display.app.doc().module(synth).unwrap().beats.get(&synth::RELEASE), Some(&4.0));
    assert_eq!(envelopes(&display)[0], held);
}

// ---- The bands of an equaliser

/// The middle of the slider of the low band, where it stands when the band is flat. The
/// frequency of the band is written under its slider, and the track is 112 points tall.
/// Twelve bands leave little room: 100 Hz is written "100".
fn low_band(display: &Display) -> Pos2 {
    display.find("100") - vec2(0.0, 70.0)
}

#[test]
fn a_band_of_an_equaliser_is_turned_up_with_its_slider_and_a_double_click_puts_it_back_to_flat() {
    let mut display = Display::new();
    let equaliser = display.add("noot.eq", [200.0, 200.0]);
    assert!(display.shows("BANDS"));

    // A quarter of the track up from the middle: half of the 18 dB a band can be turned up.
    let flat = low_band(&display);
    display.drag(flat, flat - vec2(0.0, 28.0));
    let low = setting(&display, equaliser, eq::LOW);
    assert!((low - 9.0).abs() < 0.5, "{low} dB");
    assert_eq!(setting(&display, equaliser, eq::HIGH), 0.0, "the other bands are as they were");
    assert_eq!(display.app.undo_label(), Some("Change Equaliser low gain"));

    display.double_click(flat - vec2(0.0, 28.0));
    assert_eq!(setting(&display, equaliser, eq::LOW), 0.0);
}

#[test]
fn the_frequency_of_a_band_is_a_number_under_its_slider_that_is_dragged_up_and_down() {
    let mut display = Display::new();
    let equaliser = display.add("noot.eq", [200.0, 200.0]);
    let number = display.find("100");
    display.drag(number, number - vec2(0.0, 30.0));
    let frequency = setting(&display, equaliser, eq::LOW_FREQ);
    assert!(frequency > 150.0, "{frequency} Hz");
    assert_eq!(display.app.undo_label(), Some("Change Equaliser low freq"));
}

// ---- The values of a step sequencer

#[test]
fn the_values_of_a_step_sequencer_are_sliders_each_taken_by_itself() {
    let mut display = Display::new();
    let sequencer = display.add("noot.steps", [200.0, 200.0]);
    assert!(display.shows("VALUES") && display.shows("16"), "a slider for each of the sixteen steps");
    let value = |display: &Display, step: usize| {
        display.app.doc().module(sequencer).unwrap().params[noot_modules::steps::FIRST + step - 1]
    };
    // The foot of the slider of step 9 is just above its number. Its neighbours are close by.
    let foot = drawbar(&display, "9") - vec2(0.0, 14.0);
    display.drag(foot - vec2(0.0, 52.0), foot);
    assert_eq!([8, 9, 10].map(|step| value(&display, step)), [0.0, -1.0, 0.0], "all the way down, and no other");
    assert!(display.shows("-1.0"));
}

// ---- The drawbars of an organ

/// Where the name of a drawbar is written under its slider. The name is on its knob as
/// well, further down the panel.
fn drawbar(display: &Display, name: &str) -> Pos2 {
    display.all(name).into_iter().min_by(|a, b| a.y.total_cmp(&b.y)).expect("the drawbar is named")
}

#[test]
fn the_organ_has_its_nine_drawbars_as_sliders_side_by_side() {
    let mut display = Display::new();
    display.add("noot.organ", [200.0, 200.0]);
    assert!(display.shows("DRAWBARS"));
    let names = ["16'", "5 1/3'", "8'", "4'", "2 2/3'", "2'", "1 3/5'", "1 1/3'", "1'"];
    let under: Vec<Pos2> = names.iter().map(|name| drawbar(&display, name)).collect();
    assert!(under.iter().map(|at| at.x).is_sorted(), "from the lowest on the left: {under:?}");
    assert!(under.iter().all(|at| at.y == under[0].y && at.x > SCREEN.x - PANEL), "in one row: {under:?}");
    // Over each is how far out it is: a new organ has its first three all the way out.
    let over = |value: &str| display.all(value).into_iter().filter(|at| at.y < under[0].y).count();
    assert_eq!((over("8.0"), over("0.0")), (3, 6));
}

#[test]
fn a_drawbar_goes_to_where_its_slider_is_pressed_and_a_double_click_puts_it_back() {
    let mut display = Display::new();
    let organ = display.add("noot.organ", [200.0, 200.0]);
    // The track of a slider is 104 points tall, and its foot is 14 points above the name.
    let foot = drawbar(&display, "4'") - vec2(0.0, 14.0);
    assert_eq!(setting(&display, organ, 3), 0.0, "the fourth drawbar starts pushed in");
    display.drag(foot, foot - vec2(0.0, 52.0));
    let out = setting(&display, organ, 3);
    assert!((out - 4.0).abs() < 0.2, "half way up is 4 of 8: {out}");
    assert_eq!(setting(&display, organ, 2), 8.0, "the others are as they were");
    assert_eq!(display.app.undo_label(), Some("Change Organ 4'"));

    display.double_click(foot - vec2(0.0, 52.0));
    assert_eq!(setting(&display, organ, 3), 0.0);
}

/// The curve that the bands of an equaliser add up to: the one line of 65 places in the panel.
fn curve(display: &Display) -> Vec<Pos2> {
    let in_the_panel = |line: &&Vec<Pos2>| line.len() == 65 && line[0].x > SCREEN.x - PANEL;
    display.curves.iter().find(in_the_panel).cloned().expect("the curve of the equaliser is drawn")
}

#[test]
fn the_equaliser_has_twelve_sliders_side_by_side_from_the_lows_to_the_highs() {
    let mut display = Display::new();
    let equaliser = display.add("noot.eq", [200.0, 200.0]);
    // Under each slider is its frequency, written short: "2.5k" is 2.50 kHz.
    let frequencies = ["100", "160", "250", "400", "630", "1k", "1.6k", "2.5k", "3.5k", "5k", "6.3k", "8k"];
    let across: Vec<f32> = frequencies.iter().map(|hz| display.find(hz).x).collect();
    assert!(across.is_sorted(), "{across:?}");
    let room = across.windows(2).map(|pair| pair[1] - pair[0]).fold(f32::MAX, f32::min);
    assert!(room > 26.0, "every slider has room for a hand: {room}");
    assert_eq!(display.count("1.5"), 10, "the ten bands in the middle have a width under the frequency");

    // The second slider from the left is band 2, a quarter of its track up: 9 dB.
    let band_2 = display.find("160") - vec2(0.0, 70.0);
    display.drag(band_2, band_2 - vec2(0.0, 28.0));
    let gain = setting(&display, equaliser, eq::BAND_2);
    assert!((gain - 9.0).abs() < 0.5, "{gain} dB");
    assert_eq!(display.app.undo_label(), Some("Change Equaliser band 2 gain"));
}

#[test]
fn the_curve_that_the_bands_add_up_to_is_drawn_behind_the_sliders() {
    let mut display = Display::new();
    let equaliser = display.add("noot.eq", [200.0, 200.0]);
    let flat = curve(&display);
    assert!(flat.iter().all(|at| at.y == flat[0].y), "with every band flat it is a level line");
    assert!(flat[0].x < flat[64].x, "from the low end at the left to the high end at the right");
    // The track of a slider is 112 points tall, and the curve is as tall as the tracks.
    assert!((flat[0].y - low_band(&display).y).abs() < 1.0, "it is level with the sliders at flat");

    display.run(Action::SetParam { module: equaliser, param: eq::LOW, value: 18.0, done: true });
    display.run(Action::SetParam { module: equaliser, param: eq::HIGH, value: -9.0, done: true });
    let now = curve(&display);
    assert!((flat[0].y - now[0].y - 56.0).abs() < 2.0, "the low end is right up: {}", flat[0].y - now[0].y);
    assert!((now[64].y - flat[0].y - 28.0).abs() < 2.0, "the high end is half way down");
    assert!((now[36].y - flat[0].y).abs() < 2.0, "and around 1 kHz nothing is changed");

    display.run(Action::SetParam { module: equaliser, param: eq::BAND_6, value: 9.0, done: true });
    let hump = curve(&display);
    assert!((flat[0].y - hump[36].y - 28.0).abs() < 2.0, "the mid bell makes a hump at 1 kHz");
}

// ---- A meter and a wave

#[test]
fn the_full_view_of_a_compressor_has_a_meter_of_how_far_it_turns_the_sound_down() {
    let mut display = Display::new();
    display.add("noot.compressor", [200.0, 200.0]);
    assert!(display.shows("TURNED DOWN") && display.shows("0.0 dB"), "nothing is played, so it reads nothing");
}

#[test]
fn a_modulator_draws_what_it_puts_out_in_its_full_view_and_on_its_box() {
    let mut display = Display::new();
    let lfo = display.add("noot.lfo", [200.0, 200.0]);
    assert!(display.shows("WAVE"));
    (0..40).for_each(|_| display.play_on(480));

    // Two lines follow it, a place for each frame of the screen: one on its box, to the left
    // of its knobs, and one in the panel.
    let waves = |display: &Display| -> Vec<Vec<Pos2>> {
        let readings = display.app.wave(lfo).len();
        let mut lines: Vec<_> = display.curves.iter().filter(|line| line.len() == readings).cloned().collect();
        lines.sort_by(|a, b| a[0].x.total_cmp(&b[0].x));
        lines
    };
    assert!(display.app.wave(lfo).len() > 33, "more places than the arc of a knob is drawn through");
    let [on_the_box, in_the_panel] = &waves(&display)[..] else { panic!("two lines: {:?}", waves(&display).len()) };
    let cycle_knob = display.all("CYCLE")[0];
    assert!(on_the_box.iter().all(|place| place.x < cycle_knob.x));
    assert!(in_the_panel.iter().all(|place| place.x > SCREEN.x - PANEL));

    // The newest is at the right, so the line moves to the left as time goes by.
    display.play_on(4800);
    let later = &waves(&display)[0];
    assert!(later[0].x < on_the_box[0].x);
}

// ---- The table of a wavetable synth

/// The shapes of a table as they are drawn in the panel: each is a line through 49 places.
/// They are drawn from the back to the front, and then the one that is playing once more.
fn shapes(display: &Display) -> Vec<Vec<Pos2>> {
    let in_the_panel = |line: &&Vec<Pos2>| line.len() == 49 && line[0].x > SCREEN.x - PANEL;
    display.curves.iter().filter(in_the_panel).cloned().collect()
}

/// Changes a setting of a wavetable synth and lets the engine run. It runs twice, because
/// the engine takes up one change of the project each time it runs, and here it does not
/// run between the changes: the first run may take up the change before this one.
fn turn_to(display: &mut Display, synth: Id, param: usize, value: f32) {
    display.run(Action::SetParam { module: synth, param, value, done: true });
    display.play_on(480);
    display.play_on(480);
}

#[test]
fn the_wavetable_synth_draws_the_shapes_of_its_table_and_the_one_that_is_playing_stands_out() {
    let mut display = Display::new();
    let synth = display.add("noot.wavetable", [200.0, 200.0]);
    // The basic shapes are five. Each is higher and further right than the one in front.
    turn_to(&mut display, synth, wavetable::POSITION, 0.0);
    let drawn = shapes(&display);
    let (table, lit) = drawn.split_at(5);
    assert_eq!(lit.len(), 1, "five shapes, and one of them again");
    assert!(table.windows(2).all(|pair| pair[0][0].x > pair[1][0].x && pair[0][0].y < pair[1][0].y));
    assert_eq!(lit[0], table[4], "at position 0 it is the first shape, at the front");
    assert!(display.shows("shape 1 of 5"));

    turn_to(&mut display, synth, wavetable::POSITION, 1.0);
    let drawn = shapes(&display);
    assert_eq!(drawn[5], drawn[0], "at position 1 it is the last shape, at the back");
    assert!(display.shows("shape 5 of 5"));

    // Another table has other shapes: sixteen, each with one overtone more.
    turn_to(&mut display, synth, wavetable::TABLE, 2.0);
    assert_eq!(shapes(&display).len(), 16 + 1);
    assert!(display.shows("shape 16 of 16"));
}

#[test]
fn a_table_cut_from_a_sound_file_is_drawn_once_the_file_is_in_the_sample_slot() {
    let mut display = Display::new();
    let synth = display.add("noot.wavetable", [200.0, 200.0]);
    turn_to(&mut display, synth, wavetable::TABLE, wavetable::FROM_SAMPLE as f32);
    assert!(display.shows("Load a sound file into the sample slot below") && shapes(&display).is_empty());

    // A file of three shapes of 2048 frames: a rising line, a falling line and a rising one.
    let path = display.folder.join("three shapes.wav");
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 48_000,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let mut wav = hound::WavWriter::create(&path, spec).unwrap();
    let rising = |frame: usize| frame as f32 / 1024.0 - 1.0;
    (0..3 * 2048)
        .for_each(|i| wav.write_sample(if i / 2048 == 1 { -rising(i % 2048) } else { rising(i % 2048) }).unwrap());
    wav.finalize().unwrap();
    display.run(Action::LoadSample { module: synth, slot: 0, path });
    display.app.wait();
    display.play_on(480);

    let drawn = shapes(&display);
    assert_eq!(drawn.len(), 3 + 1);
    assert!(display.shows("shape 2 of 3"), "a new wavetable synth is half way through its table");
    // The shape in the middle falls, and the two around it rise. Up the screen is a lower number.
    let rises = |line: &Vec<Pos2>| line[40].y < line[8].y;
    assert_eq!(drawn.iter().map(rises).collect::<Vec<_>>(), [true, false, true, false]);
}

// ---- The place in the sample of a granular synth

#[test]
fn the_granular_synth_draws_its_sample_and_a_drag_in_it_moves_the_place() {
    let mut display = Display::new();
    let synth = display.add("noot.granular", [200.0, 200.0]);
    assert!(display.shows("Load a sound file into the sample slot below"));
    let path = display.quiet_then_loud("halves.wav");
    display.run(Action::LoadSample { module: synth, slot: 0, path });
    display.app.wait();
    display.play_on(480);
    display.play_on(480);

    let name = display.find("WHERE THE PIECES COME FROM");
    let drawn = Rect::from_min_max(pos2(SCREEN.x - PANEL, name.y + 9.0), pos2(SCREEN.x, name.y + 93.0));
    let wave = display.uprights_in(drawn);
    assert!(wave.len() > 300, "one line for each point across");
    assert!(display.shows("0.50 s"), "a quarter of the way through two seconds");

    let (left, right) = (wave[0].0, wave[wave.len() - 1].0);
    let at = |place: f32| pos2(left + place * (right - left), drawn.center().y);
    display.drag(at(0.25), at(0.75));
    assert!((setting(&display, synth, granular::POSITION) - 0.75).abs() < 0.01);
    display.play_on(480);
    display.play_on(480);
    assert!(display.shows("1.50 s") || display.shows("1.49 s") || display.shows("1.51 s"));
    display.click(at(0.1));
    assert!((setting(&display, synth, granular::POSITION) - 0.1).abs() < 0.01);
}

// ---- The file of a long file player

/// The wave of a long file as it is drawn in the panel, under the name of the part: for each
/// point across, how far across it is and how tall the wave is there.
fn wave_in_the_panel(display: &Display) -> Vec<(f32, f32)> {
    let name = display.find("FILE");
    display.uprights_in(Rect::from_min_max(pos2(SCREEN.x - PANEL, name.y + 9.0), pos2(SCREEN.x, name.y + 93.0)))
}

#[test]
fn the_long_file_player_draws_the_wave_of_its_file_from_end_to_end() {
    let mut display = Display::new();
    let player = display.add("noot.file", [200.0, 200.0]);
    assert!(display.shows("Load a wav file into the slot below") && wave_in_the_panel(&display).is_empty());

    let path = display.quiet_then_loud("halves.wav");
    display.run(Action::LoadSample { module: player, slot: 0, path });
    display.app.wait();
    display.settle();
    assert!(display.shows("halves.wav, 0:02"), "the name of the file, and how long it is");
    // The first half of the file is silent, which is a thin line. The second half is loud.
    // The few points where they meet are left out.
    let wave = wave_in_the_panel(&display);
    let (quiet, loud) = wave.split_at(wave.len() / 2);
    assert!(wave.len() > 300, "one line for each point across");
    assert!(quiet[..quiet.len() - 5].iter().all(|(_, tall)| *tall <= 1.0));
    assert!(loud.iter().all(|(_, tall)| *tall > 50.0));
    // It is played from the disk. It is not a sample, and nothing offers to edit it.
    assert!(display.shows("LONG FILE") && display.shows("Clear") && !display.shows("Edit"));
}

#[test]
fn a_long_file_that_has_gone_is_named_where_its_wave_would_be() {
    let mut display = Display::new();
    let player = display.add("noot.file", [200.0, 200.0]);
    let path = display.quiet_then_loud("halves.wav");
    display.run(Action::LoadSample { module: player, slot: 0, path: path.clone() });
    display.app.wait();
    let project = display.folder.join("song.noot");
    display.run(Action::SaveAs(project.clone()));
    display.app.wait();
    std::fs::remove_file(path).unwrap();

    display.run(Action::Open(project));
    display.app.wait();
    display.run(Action::Select(Selected::Module(player)));
    assert!(display.shows("halves.wav was not found") && wave_in_the_panel(&display).is_empty());
}

// ---- Presets and menus

#[test]
fn the_presets_of_a_synth_are_chosen_in_its_full_view() {
    let (mut display, synth) = with_a_synth();
    display.click_on("Presets");
    for preset in ["Bass", "Pad", "Pluck"] {
        assert!(display.shows(preset), "{preset}");
    }
    display.click_on("Bass");
    assert_eq!(setting(&display, synth, synth::OCTAVE), synth::NO_OCTAVE as f32 - 1.0, "an octave down");
    assert_eq!(display.app.undo_label(), Some("Load preset Bass into Lead"));

    display.add("noot.delay", [200.0, 400.0]);
    assert!(!display.shows("Presets"), "a delay comes with none, and none has been saved for it");
}

#[test]
fn the_name_of_a_switch_has_the_menu_that_a_knob_has() {
    let (mut display, synth) = with_a_synth();
    display.right_click(display.find("WAVE 1"));
    for row in ["Tag for the controller editor", "MIDI learn", "MOVE WAVE 1 WITH", "Add an LFO here"] {
        assert!(display.shows(row), "{row}");
    }
    display.click_on("Add an LFO here");
    let doc = display.app.doc();
    let link = doc.links.iter().find(|link| link.kind == LinkKind::Control).expect("a control link");
    assert_eq!((link.to, link.to_port), (synth, synth::WAVE_1));
}

#[test]
fn a_knob_on_the_box_of_a_shut_group_has_the_menu_that_a_knob_has() {
    let (mut display, synth) = with_a_synth();
    display.run(Action::GroupSelected);
    let Selected::Group(group) = display.app.view.selected else { panic!("no group is selected") };
    let cutoff = ParamRef { module: synth, param: synth::CUTOFF };
    display.run(Action::ShowOutside { group, param: cutoff, show: true });
    display.run(Action::Select(Selected::Nothing));

    // The knob is over its name on the box.
    let knob = display.all("CUTOFF")[0] - vec2(0.0, 23.0);
    display.right_click(knob);
    assert!(display.shows("MOVE CUTOFF WITH") && display.shows("Add an LFO here"));
    display.click_on("Tag for the controller editor");
    assert_eq!(display.app.doc().tagged, [cutoff]);
}

// ---- The arrangement of an FM synth

/// Where the box of each of the four operators is drawn, from the first to the fourth.
fn operators(display: &Display) -> [Pos2; 4] {
    [1, 2, 3, 4].map(|operator| display.find(&format!("OP {operator}")))
}

/// Two boxes are in one column, or in one row.
fn in_line(a: f32, b: f32) -> bool {
    (a - b).abs() < 2.0
}

#[test]
fn the_full_view_of_an_fm_synth_draws_which_operator_bends_which() {
    let mut display = Display::new();
    let synth = display.add("noot.fm", [200.0, 200.0]);
    assert!(display.shows("ARRANGEMENT") && display.shows("OUT") && display.shows("ENVELOPE 4"));
    // A chain of four: each operator stands over the one it bends, and the first, which is
    // the one that is heard, is at the bottom.
    let [first, second, third, fourth] = operators(&display);
    assert!(in_line(first.x, second.x) && in_line(second.x, third.x) && in_line(third.x, fourth.x));
    assert!(fourth.y < third.y - 10.0 && third.y < second.y - 10.0 && second.y < first.y - 10.0);

    // Two pairs: the second stands over the first, and the fourth over the third.
    display.run(Action::SetParam { module: synth, param: fm::ARRANGEMENT, value: fm::TWO_PAIRS, done: true });
    let [first, second, third, fourth] = operators(&display);
    assert!(in_line(first.y, third.y) && in_line(second.y, fourth.y) && second.y < first.y - 10.0);
    assert!(in_line(first.x, second.x) && in_line(third.x, fourth.x) && first.x < third.x - 40.0);

    // Side by side: all four are heard, so all four stand in the bottom row.
    display.run(Action::SetParam { module: synth, param: fm::ARRANGEMENT, value: fm::SIDE_BY_SIDE, done: true });
    let [first, second, third, fourth] = operators(&display);
    assert!(in_line(first.y, second.y) && in_line(second.y, third.y) && in_line(third.y, fourth.y));
    assert!(first.x < second.x - 40.0 && second.x < third.x - 40.0 && third.x < fourth.x - 40.0);
}

#[test]
fn a_switch_with_many_positions_has_room_for_the_longest_of_their_names() {
    // The types of the tuned percussion go up to "tubular bells".
    let mut display = Display::new();
    display.add("noot.bars", [200.0, 200.0]);
    let (less, more) = (display.beside("TYPE", "-"), display.beside("TYPE", "+"));
    assert!(more.x - less.x > 110.0, "the two buttons are apart by the name and more: {}", more.x - less.x);
    // The octave of a synth is a number: its buttons are as close as they were.
    let (display, _) = with_a_synth();
    let (less, more) = (display.beside("OCTAVE", "-"), display.beside("OCTAVE", "+"));
    assert!((more.x - less.x - 66.0).abs() < 1.0, "{}", more.x - less.x);
}

// ---- The map, the tones and the ruler of rates of a drone

/// A new project with a drone, which is selected: its full view is in the panel.
fn with_a_drone() -> (Display, Id) {
    let mut display = Display::new();
    let drone = display.add("noot.drone", [200.0, 200.0]);
    (display, drone)
}

/// Where a place on the map of a drone is on the screen. The place is how far across and how
/// far up, each from 0 to 1. The names along the map say where its edges are.
fn on_the_map(display: &Display, [across, up]: [f32; 2]) -> Pos2 {
    let (left, right) = (display.find("one note").x, display.find("metal").x);
    // "ABYSS" is in the middle of the lowest quarter of the map, and "AIR" of the highest.
    let (low, high) = (display.find("ABYSS").y, display.find("AIR").y);
    let tall = (low - high) * 4.0 / 3.0;
    pos2(left + across * (right - left), low + tall / 8.0 - up * tall)
}

/// Two settings of a drone that are one place on its map.
fn place(display: &Display, drone: Id, across: usize, up: usize) -> [f32; 2] {
    [setting(display, drone, across), setting(display, drone, up)]
}

fn near(place: [f32; 2], wanted: [f32; 2]) -> bool {
    (place[0] - wanted[0]).abs() < 0.01 && (place[1] - wanted[1]).abs() < 0.01
}

#[test]
fn home_on_the_map_of_a_drone_is_dragged_to_set_its_tension_and_its_light() {
    let (mut display, drone) = with_a_drone();
    let home = place(&display, drone, drone::TENSION, drone::LIGHT);
    let ring = on_the_map(&display, home);
    assert!((display.find("HOME") - ring).length() < 20.0, "the ring of home is where its two settings are");
    display.drag(ring, on_the_map(&display, [0.8, 0.7]));
    assert!(near(place(&display, drone, drone::TENSION, drone::LIGHT), [0.8, 0.7]));
    assert!((display.find("HOME") - on_the_map(&display, [0.8, 0.7])).length() < 20.0);
    // A click puts home where it is.
    display.click(on_the_map(&display, [0.25, 0.5]));
    assert!(near(place(&display, drone, drone::TENSION, drone::LIGHT), [0.25, 0.5]));
}

#[test]
fn the_far_place_of_a_drone_is_dragged_while_its_path_goes_between_home_and_far() {
    let (mut display, drone) = with_a_drone();
    let far = place(&display, drone, drone::FAR_TENSION, drone::FAR_LIGHT);
    // With another path nothing goes to the far place, and a drag that starts on it moves home.
    display.drag(on_the_map(&display, far), on_the_map(&display, [0.9, 0.9]));
    assert_eq!(place(&display, drone, drone::FAR_TENSION, drone::FAR_LIGHT), far);
    assert!(near(place(&display, drone, drone::TENSION, drone::LIGHT), [0.9, 0.9]));

    display.run(Action::SetParam { module: drone, param: drone::PATH, value: map::BETWEEN, done: true });
    display.drag(on_the_map(&display, far), on_the_map(&display, [0.3, 0.8]));
    assert!(near(place(&display, drone, drone::FAR_TENSION, drone::FAR_LIGHT), [0.3, 0.8]));
    assert!(near(place(&display, drone, drone::TENSION, drone::LIGHT), [0.9, 0.9]), "home stays");
}

#[test]
fn a_drone_shows_where_its_sound_is_on_the_map_and_the_tones_of_a_note_that_sounds() {
    let (mut display, drone) = with_a_drone();
    display.run(Action::SetParam { module: drone, param: drone::PATH, value: map::STILL, done: true });
    display.play_on(4800);
    display.play_on(4800);
    assert!(display.shows("now: tension 15 %, light 30 %"), "still at home: {}", display.starting("now:").0);
    assert!(display.shows("no note") && display.shows("Play a note to see its tones"));
    // The Z key plays the module that is selected, for as long as it is held.
    display.app.live().key(0, true);
    display.play_on(4800);
    display.play_on(4800);
    assert!(display.shows("1 note") && !display.shows("Play a note to see its tones"));
    assert!(display.shows("FILTER"), "the line of the filter of the note");
}

#[test]
fn a_flag_on_the_ruler_of_rates_is_dragged_to_set_a_rate_in_hz_or_the_beats_of_a_turn() {
    let (mut display, drone) = with_a_drone();
    assert!(display.shows("at 120 beats a minute"));
    // The ruler has a mark at 0.001 Hz and one at 100 Hz, five powers of ten further on.
    let across = |display: &Display, hz: f32| {
        let (slowest, fastest) = (display.find("0.001").x, display.find("100").x);
        slowest + (hz / 0.001).log10() / 5.0 * (fastest - slowest)
    };
    // The beat is 0.3 Hz. Its flag is on the line of its name.
    assert_eq!(display.starting("BEAT ").0, "BEAT 0.300 Hz - 1 turn in 6.7 beats");
    let line = display.starting("BEAT ").1.y;
    display.drag(pos2(across(&display, 0.3), line), pos2(across(&display, 3.0), line));
    assert!(
        (setting(&display, drone, drone::BEAT) / 3.0 - 1.0).abs() < 0.03,
        "{}",
        setting(&display, drone, drone::BEAT)
    );

    // The cycle is 192 beats. At 120 beats a minute that is one turn in 96 seconds, and a
    // turn in 8 seconds is 16 beats.
    assert_eq!(display.starting("CYCLE ").0, "CYCLE 192 beats - 0.010 Hz");
    let line = display.starting("CYCLE ").1.y;
    display.drag(pos2(across(&display, 2.0 / 192.0), line), pos2(across(&display, 0.125), line));
    assert!(
        (setting(&display, drone, drone::CYCLE) / 16.0 - 1.0).abs() < 0.03,
        "{}",
        setting(&display, drone, drone::CYCLE)
    );
}

// ---- Groups of settings

/// The knob in the panel with this name under it that is nearest below a line of the panel.
fn knob_below(display: &Display, line: f32, name: &str) -> Pos2 {
    let below = display.all(name).into_iter().filter(|at| at.x > SCREEN.x - PANEL && at.y > line);
    below.min_by(|a, b| a.y.total_cmp(&b.y)).unwrap_or_else(|| panic!("no {name} below {line}")) - vec2(0.0, 25.0)
}

#[test]
fn the_knobs_of_each_drum_stand_under_its_name_and_do_not_say_it_again() {
    let mut display = Display::new();
    let kit = display.add("noot.drums", [200.0, 200.0]);
    let names = ["KICK", "SNARE", "HAT", "CLAP", "TOM", "RIMSHOT", "COWBELL"];
    let lines: Vec<f32> = names.iter().map(|name| display.find(name).y).collect();
    assert!(lines.is_sorted(), "the names of the drums, from the top down: {lines:?}");
    assert!(!display.shows("KICK PITCH") && !display.shows("SNARE PITCH"), "under KICK, the pitch is PITCH");

    // The pitch under SNARE is that of the snare. What is done to it is said with its whole name.
    let (snare, hat) = (lines[1], lines[2]);
    let pitch = knob_below(&display, snare, "PITCH");
    assert!(pitch.y < hat, "in the group of the snare");
    display.drag(pitch, pitch - vec2(0.0, 40.0));
    assert!(setting(&display, kit, drums::SNARE_PITCH) > 185.0 && setting(&display, kit, drums::KICK_PITCH) == 50.0);
    assert_eq!(display.app.undo_label(), Some("Change Drum synth snare pitch"));
    // A drum whose name is not the start of the name of a setting: that setting keeps its name.
    assert!(display.shows("OPEN HAT DECAY"));
}

#[test]
fn a_switch_and_the_knobs_that_go_with_it_are_together_under_one_name() {
    let mut display = Display::new();
    display.add("noot.delay", [200.0, 200.0]);
    // Every setting of a delay is in a group, so nothing is left to list under SETTINGS.
    assert!(!display.shows("SETTINGS"));
    let line = |name: &str| display.all(name).into_iter().filter(|at| at.x > SCREEN.x - PANEL).map(|at| at.y);
    let (duck, reverse) = (line("DUCK").fold(f32::MAX, f32::min), line("REVERSE").fold(f32::MAX, f32::min));
    assert!(line("REPEATS").next().unwrap() < line("TAPE").fold(f32::MAX, f32::min) && duck < reverse);
    // Under DUCK: its switch, what it listens to, and its two knobs without "duck" before them.
    for of_the_duck in ["DUCK", "LISTENS TO", "AMOUNT", "RELEASE"] {
        assert!(line(of_the_duck).any(|y| duck <= y && y < reverse), "{of_the_duck}");
    }
    assert!(!display.shows("DUCK AMOUNT"));
    // The row of the switch is the name of the group: DUCK is said once, on the line of "off".
    assert_eq!(line("DUCK").count(), 1);
    assert!((display.beside("DUCK", "off").y - duck).abs() < 4.0);
    // The repeats have no switch of that name, so the name is over them.
    assert!(line("REPEATS").next().unwrap() < line("PING PONG").next().unwrap());
}

/// How far down the screen each of these is written in the panel, by its topmost copy.
fn lines_of(display: &Display, names: &[&str]) -> Vec<f32> {
    names.iter().map(|name| display.find(name).y).collect()
}

#[test]
fn the_knobs_of_a_drone_are_in_groups_under_its_map_and_its_ruler() {
    let (mut display, drone) = with_a_drone();
    // Under the map are the four settings that steer the sound, and then the path with what
    // goes with it. The map and the ruler are named once: the knobs under them have no name.
    let down = lines_of(&display, &["THE MAP", "GRIT", "PATH", "REACH", "THE TONES NOW", "HOW FAST THINGS MOVE"]);
    assert!(down.is_sorted(), "from the top down: {down:?}");
    assert_eq!((display.count("THE MAP"), display.count("HOW FAST THINGS MOVE")), (1, 1));
    // The row of the switch is the name of the group of the path.
    assert_eq!(display.count("PATH"), 1);
    assert!((display.beside("PATH", "wander").y - display.find("PATH").y).abs() < 4.0);
    let grit = knob_below(&display, display.find("THE MAP").y, "GRIT");
    display.drag(grit, grit - vec2(0.0, 40.0));
    assert!(setting(&display, drone, drone::GRIT) > 0.3);

    // The rest of the panel is further down than the window is tall.
    display.scroll(display.find("THE TONES NOW"), 600.0);
    let down = lines_of(&display, &["HOW FAST THINGS MOVE", "TIMES", "TRAVEL", "SLIDE DIRECTION", "SLIDE", "SETTINGS"]);
    assert!(down.is_sorted(), "from the top down: {down:?}");
    assert!(knob_below(&display, down[0], "CYCLE").y < down[1], "the knobs of the ruler are under it");
    // The time of the slide is under the switch that turns the slide on, and keeps its name.
    assert_eq!(display.count("SLIDE DIRECTION"), 1);
    let (settings, width) = (down[5], knob_below(&display, down[5], "WIDTH").y);
    assert!(settings < width && width < knob_below(&display, settings, "VOLUME").y + 1.0);
}

#[test]
fn the_knobs_of_a_step_sequencer_are_in_two_groups_under_what_it_draws() {
    let mut display = Display::new();
    display.add("noot.steps", [200.0, 200.0]);
    // How it steps comes first. The sixteen values have their sliders at the top, and their
    // knobs are the last group.
    assert!(!display.shows("SETTINGS"), "every setting is in a group");
    let panel = |name: &str| display.all(name).into_iter().filter(|at| at.x > SCREEN.x - PANEL).map(|at| at.y);
    let values: Vec<f32> = panel("VALUES").collect();
    let (sliders, knobs) =
        (values.iter().copied().fold(f32::MAX, f32::min), values.iter().copied().fold(0.0, f32::max));
    assert_eq!(values.len(), 2, "over the sliders and over the knobs");
    let down = [
        sliders,
        display.find("OUT").y,
        display.find("STEPS").y,
        display.find("PHASE").y,
        display.find("SMOOTH").y,
        knobs,
    ];
    assert!(down.is_sorted(), "from the top down: {down:?}");
    assert_eq!(panel("16").count(), 2, "the last step has a slider and a knob");
}

#[test]
fn the_volume_of_a_module_is_its_last_knob_under_every_group() {
    let mut display = Display::new();
    display.add("noot.drums", [200.0, 200.0]);
    // It is in the middle of the list of the settings of a drum synth, and last in its panel.
    let params = display.app.descriptor("noot.drums").unwrap().params.as_slice();
    assert!(params[drums::VOLUME].name.as_str() == "volume" && drums::VOLUME < params.len() - 1);
    // The panel of a drum synth is taller than the window.
    display.scroll(display.find("SNARE"), 400.0);
    let (settings, volume) = (display.find("SETTINGS").y, knob_below(&display, 0.0, "VOLUME").y);
    assert!(display.find("COWBELL").y < settings && settings < volume);
    let lowest = |name: &str| display.all(name).into_iter().map(|at| at.y).fold(0.0, f32::max);
    assert!(["LEVEL", "DECAY", "PITCH"].iter().all(|knob| lowest(knob) < volume), "no knob is under it");
}

#[test]
fn the_knobs_of_an_envelope_are_under_its_shape_with_no_second_name() {
    let (display, _) = with_a_synth();
    assert_eq!((display.count("VOLUME ENVELOPE"), display.count("FILTER ENVELOPE")), (1, 1));
    let [volume, filter] = envelopes(&display)[..] else { panic!("two envelopes are drawn") };
    // An attack under each shape: that of the filter does not say "filter" again.
    let attacks: Vec<f32> = display.all("ATTACK").into_iter().map(|at| at.y).collect();
    assert!(!display.shows("FILTER ATTACK") && attacks.len() == 2);
    let (first, second) = (attacks[0].min(attacks[1]), attacks[0].max(attacks[1]));
    assert!(volume[0].y < first && first < filter[0].y && filter[0].y < second);
}

#[test]
fn a_switch_whose_positions_do_not_fit_beside_its_name_shows_one_with_a_button_to_each_side() {
    let mut display = Display::new();
    let brass = display.add("noot.brass", [200.0, 200.0]);
    // Four instruments with long names: side by side they lay over the name of the switch.
    assert!(display.shows("INSTRUMENT") && display.shows("trumpet") && !display.shows("French horn"));
    display.click(display.beside("INSTRUMENT", "+"));
    assert_eq!(setting(&display, brass, wind::INSTRUMENT), 1.0);
    assert!(display.shows("French horn") && !display.shows("trumpet"));
    // A switch with short positions has them side by side.
    assert!(display.shows("off") && display.shows("on"), "the slur");
}

#[test]
fn a_knob_that_waits_for_the_switch_of_its_group_says_so_until_the_switch_is_on() {
    let mut display = Display::new();
    let shape = display.add("noot.envelope", [200.0, 200.0]);
    // The row of the switch is the name of the group, and the knob is under it.
    assert_eq!(display.count("FIXED RELEASE"), 1);
    let knob = knob_below(&display, display.find("FIXED RELEASE").y, "RELEASE AFTER");
    display.rest_on(knob);
    assert!(display.shows("Does nothing while \"fixed release\" is off"));

    // It turns all the same, so that the time can be set before the switch is on.
    display.drag(knob, knob - vec2(0.0, 40.0));
    assert!(setting(&display, shape, envelope::RELEASE_AFTER) > 200.0);

    display.click(display.beside("FIXED RELEASE", "on"));
    assert_eq!(setting(&display, shape, envelope::FIXED_RELEASE), 1.0);
    display.rest_on(knob);
    assert!(!display.shows("Does nothing while \"fixed release\" is off"));
}
