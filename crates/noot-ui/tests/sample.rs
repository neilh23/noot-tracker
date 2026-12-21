//! The sample editor, worked with the mouse and the keys.

mod common;

use common::{CTRL, Display};
use egui::{Event, Modifiers, Pos2, pos2, vec2};
use noot_app::Action;

/// As many frames as the wave of the sample editor is pixels wide on the test screen: each
/// frame is then one pixel across.
const FRAMES: usize = 1896;

/// A sample player called Kit, selected, with `ramp.wav` in its first slot: 1896 frames at
/// 48 kHz, each a thousandth of a full level higher than the one before.
fn with_a_sample() -> (Display, u64) {
    let mut display = Display::new();
    let kit = display.add("noot.sampler", [200.0, 200.0]);
    display.run(Action::RenameModule { id: kit, name: "Kit".into() });
    let path = display.folder.join("ramp.wav");
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 48_000,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let mut wav = hound::WavWriter::create(&path, spec).unwrap();
    (0..FRAMES).for_each(|i| wav.write_sample(i as f32 / 4000.0).unwrap());
    wav.finalize().unwrap();
    display.run(Action::LoadSample { module: kit, slot: 0, path });
    display.app.wait();
    display.settle();
    (display, kit)
}

/// The same, with the sample open in the sample editor and snapping to zero crossings off.
fn in_the_editor() -> Display {
    let (mut display, kit) = with_a_sample();
    display.run(Action::EditSample { module: kit, slot: 0 });
    display.run(Action::SetSampleSnap(false));
    display
}

/// Where a frame of the sample is on the screen while all of the sample is in view.
fn at(frame: usize) -> Pos2 {
    pos2(12.0 + frame as f32, 600.0)
}

fn selection(display: &Display) -> (usize, usize) {
    display.app.view.sample.as_ref().unwrap().selection
}

fn frames(display: &Display) -> usize {
    display.app.sample_in_editor().unwrap().1.frames()
}

#[test]
fn a_sample_is_opened_from_its_slot_in_the_panel_of_its_module_and_closed_again() {
    let (mut display, _) = with_a_sample();
    assert!(display.shows("ramp.wav") && !display.shows("Sample editor"));
    display.click_on("Edit");
    assert!(display.shows("Sample editor") && display.shows("ramp.wav - slot 1 of Kit"));
    for fact in ["48 kHz", "32 bit float", "mono", "0.040 s", "No loop: all of it goes round"] {
        assert!(display.shows(fact), "{fact}");
    }
    assert!(!display.shows("Module editor"));

    display.click_on("Close");
    assert!(display.shows("Module editor") && !display.shows("Sample editor"));
}

#[test]
fn an_empty_slot_has_no_edit_button() {
    let mut display = Display::new();
    display.add("noot.sampler", [200.0, 200.0]);
    assert!(display.shows("SAMPLES") && !display.shows("Edit"));
}

#[test]
fn a_drag_across_the_wave_selects_and_a_click_puts_the_place_for_a_paste() {
    let mut display = in_the_editor();
    display.drag(at(480), at(960));
    assert_eq!(selection(&display), (480, 960));
    assert!(display.shows("Selection: 0.010 s to 0.020 s, 0.010 s"));

    display.drag(at(1200), at(240));
    assert_eq!(selection(&display), (240, 1200), "from right to left is the same selection");

    display.click(at(720));
    assert_eq!(selection(&display), (720, 720));
    assert!(display.shows("Nothing selected, a paste goes in at 0.015 s"));
}

#[test]
fn the_buttons_above_the_wave_edit_the_selection() {
    let mut display = in_the_editor();
    display.drag(at(400), at(800));
    display.click_on("Trim");
    assert_eq!(frames(&display), 400);
    assert_eq!(display.app.undo_label(), Some("Trim sample"));

    display.click_on("Reverse");
    let wave = display.app.sample_in_editor().unwrap().1.data.clone();
    assert_eq!((wave[0], wave[399]), (799.0 / 4000.0, 400.0 / 4000.0), "what was last is first");

    display.press_with(Modifiers::CTRL, egui::Key::Z);
    display.press_with(Modifiers::CTRL, egui::Key::Z);
    assert_eq!(frames(&display), FRAMES, "both are undone, back to the sample as it was loaded");
}

#[test]
fn cut_copy_and_paste_work_from_the_keyboard() {
    let mut display = in_the_editor();
    display.drag(at(100), at(300));
    display.frame(vec![Event::Cut], Modifiers::NONE);
    display.settle();
    assert_eq!(frames(&display), FRAMES - 200);
    display.frame(vec![Event::Paste(String::new())], Modifiers::NONE);
    display.settle();
    assert_eq!(frames(&display), FRAMES);
    assert_eq!(selection(&display), (100, 300), "what was pasted is selected");
}

#[test]
fn the_loop_is_set_to_the_selection_and_marked_on_the_wave() {
    let mut display = in_the_editor();
    display.drag(at(480), at(960));
    display.click_on("Set loop");
    assert_eq!(display.app.sample_in_editor().unwrap().0.loop_points, Some((480, 960)));
    assert!(display.shows("LOOP START") && display.shows("LOOP END"));
    assert!(display.shows("Loop: 0.010 s to 0.020 s"));
    let (start, end) = (display.find("LOOP START"), display.find("LOOP END"));
    assert!(start.x > at(480).x && end.x < at(960).x, "each flag is on the inside of its end of the loop");

    display.click_on("Clear loop");
    assert!(!display.shows("LOOP START") && display.shows("No loop: all of it goes round"));
}

#[test]
fn the_rate_and_the_bits_of_a_sample_are_stepped_up_and_down() {
    let mut display = in_the_editor();
    display.click(display.beside("Rate", "-"));
    assert!(display.shows("44.1 kHz"), "the next rate down from 48 kHz");
    assert_eq!(frames(&display), 1742, "the same 0.04 seconds");
    display.click(display.beside("Bits", "-"));
    assert!(display.shows("24 bit"));
    assert_eq!(display.app.undo_label(), Some("Change sample to 24 bit"));
}

#[test]
fn gain_goes_up_or_down_a_decibel_at_a_click() {
    let mut display = in_the_editor();
    display.click(display.beside("Gain", "-"));
    assert_eq!(display.app.undo_label(), Some("Change sample gain by -1.0 dB"));
    let quieter = display.app.sample_in_editor().unwrap().1.data[1000];
    assert!((quieter - 0.25 * 0.891).abs() < 1e-4, "{quieter}");
}

#[test]
fn a_copy_of_the_sample_as_it_is_in_the_editor_is_saved_under_a_name_typed_into_the_file_list() {
    let mut display = in_the_editor();
    display.drag(at(0), at(948));
    display.click_on("Trim");
    display.click_on("Save a copy");
    assert!(display.shows("Save a copy of the sample as"));
    display.run(Action::PickerGo(display.folder.clone()));

    display.click(display.find("Name") + vec2(80.0, 0.0));
    display.type_text("half");
    display.click(display.beside("Name", "Save"));

    let copy = hound::WavReader::open(display.folder.join("half.wav")).unwrap();
    assert_eq!(copy.duration(), 948, "the half that was kept");
    assert!(display.app.picker.is_none());
    assert!(display.shows(&format!("Saved a copy of the sample as {}", display.folder.join("half.wav").display())));
    let loaded_from = hound::WavReader::open(display.folder.join("ramp.wav")).unwrap();
    assert_eq!(loaded_from.duration() as usize, FRAMES, "the file the sample came from is as it was");
}

#[test]
fn the_play_button_lets_the_selection_be_heard_and_becomes_a_stop_button_while_it_is() {
    let mut display = in_the_editor();
    display.drag(at(480), at(1440));
    display.click_on("Play");
    assert_eq!(display.app.auditioning().map(|(_, frame)| frame), Some(480));
    assert!(display.shows("Stop") && !display.shows("Play"));

    display.click_on("Stop");
    assert_eq!(display.app.auditioning(), None);
    assert!(display.shows("Play"));
}

#[test]
fn snap_is_switched_with_its_button() {
    let mut display = in_the_editor();
    display.click_on("Snap");
    assert!(display.app.view.sample.as_ref().unwrap().snap);
    display.click_on("Snap");
    assert!(!display.app.view.sample.as_ref().unwrap().snap);
}

#[test]
fn the_view_is_zoomed_in_on_the_selection_moved_along_the_overview_and_fitted_again() {
    let mut display = in_the_editor();
    let shown = |display: &Display| display.app.view.sample.as_ref().unwrap().shown;
    display.drag(at(900), at(1000));
    // The zoom buttons are at the right of the line the loop buttons are on.
    display.click(display.beside("Crossfade loop", "+"));
    assert_eq!(shown(&display), (476, 1424), "half as much, around the middle of the selection");

    // The overview is the strip above the times, with all of the sample across it.
    let in_the_overview = pos2(at(474).x, display.find("0.010").y - 30.0);
    display.click(in_the_overview);
    assert_eq!(shown(&display), (0, 948), "centred on the click as far as the start of the sample allows");

    display.click_on("Fit");
    assert_eq!(shown(&display), (0, FRAMES));
}

// ---- Slice markers

fn slices(display: &Display) -> Vec<u32> {
    display.app.sample_in_editor().unwrap().0.slices.clone()
}

/// The flag of a slice marker, at the foot of the wave: the copy of its text that is lowest
/// on the screen.
fn flag(display: &Display, text: &str) -> Pos2 {
    display.all(text).into_iter().max_by(|a, b| a.y.total_cmp(&b.y)).unwrap()
}

#[test]
fn a_slice_marker_is_added_where_the_wave_was_clicked_and_its_flag_is_dragged_and_double_clicked() {
    let mut display = in_the_editor();
    display.click(at(600));
    display.click_on("Add slice");
    assert_eq!(slices(&display), [600]);
    assert!(display.shows("2 slices"));

    // The flag has the number of the slice that starts at the marker, and is beside its line.
    let on_flag = flag(&display, "2");
    assert!((0.0..20.0).contains(&(on_flag.x - at(600).x)), "the flag is at {on_flag:?}");
    display.drag(on_flag, on_flag + vec2(300.0, 0.0));
    let moved = slices(&display)[0] as f32;
    assert!((moved - 900.0).abs() < 20.0, "the marker is where the flag was let go: {moved}");
    assert_eq!(display.app.undo_label(), Some("Move slice marker"));

    display.double_click(flag(&display, "2"));
    assert!(slices(&display).is_empty() && !display.shows("2 slices"));
}

#[test]
fn a_sample_is_cut_evenly_from_the_stepper_and_its_markers_are_cleared_with_a_button() {
    let mut display = in_the_editor();
    display.click(display.beside("Slice evenly", "+"));
    assert_eq!(slices(&display), [948]);
    display.click(display.beside("Slice evenly", "+"));
    assert_eq!(slices(&display), [474, 948, 1422]);
    display.click(display.beside("Slice evenly", "-"));
    assert_eq!(slices(&display), [948]);

    display.click_on("Clear slices");
    assert!(slices(&display).is_empty());
}

// ---- What testing asked for

/// A beat slicer called Break with a loop of half a second in its slot, open in the sample
/// editor: a loud hit, a very quiet one, a loud one and a middling one, 6000 frames apart.
fn slicing_hits() -> Display {
    let mut display = Display::new();
    let slicer = display.add("noot.slicer", [200.0, 200.0]);
    display.run(Action::RenameModule { id: slicer, name: "Break".into() });
    let path = display.folder.join("hits.wav");
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 48_000,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let mut wav = hound::WavWriter::create(&path, spec).unwrap();
    for frame in 0..24_000 {
        let (level, into) = ([0.8, 0.03, 0.8, 0.3][frame / 6000], (frame % 6000) as f32);
        wav.write_sample(level * (into / 35.0).sin() * (-into / 360.0).exp()).unwrap();
    }
    wav.finalize().unwrap();
    display.run(Action::LoadSample { module: slicer, slot: 0, path });
    display.app.wait();
    display.run(Action::EditSample { module: slicer, slot: 0 });
    display.run(Action::SetSampleSnap(false));
    display
}

/// The number of the hit each marker is at.
fn marked_hits(display: &Display) -> Vec<u32> {
    slices(display).iter().map(|at| at / 6000 + 1).collect()
}

#[test]
fn the_sensitivity_slider_finds_more_hits_or_fewer_as_it_is_dragged() {
    let mut display = slicing_hits();
    display.click_on("Find slices");
    assert_eq!(marked_hits(&display), [3, 4], "the second hit is too quiet to count");

    // The slider is between its name and "Slice evenly". Dragged past its right end, it is
    // at its most sensitive.
    let on_slider = display.find("Slice evenly") - vec2(100.0, 0.0);
    display.drag(on_slider, on_slider + vec2(200.0, 0.0));
    assert_eq!(display.app.view.sample.as_ref().unwrap().sensitivity, 1.0);
    assert_eq!(marked_hits(&display), [2, 3, 4]);
    assert!(display.shows("4 slices"));

    display.drag(on_slider, on_slider - vec2(300.0, 0.0));
    assert_eq!(marked_hits(&display), [3], "only the loudest");
    display.run(Action::Undo);
    display.run(Action::Undo);
    assert_eq!(marked_hits(&display), [3, 4], "each drag was one step");
}

#[test]
fn in_a_beat_slicer_the_flag_of_each_slice_has_the_note_that_plays_it() {
    let mut display = slicing_hits();
    display.click_on("Find slices");
    assert!(display.shows("1 C-4") && display.shows("2 C#4") && display.shows("3 D-4"));

    // In a sample player the slices have no notes.
    let mut display = in_the_editor();
    display.click(display.beside("Slice evenly", "+"));
    assert!(!display.shows("2 C#4"));
    assert!((flag(&display, "2").y - flag(&display, "1").y).abs() < 2.0, "a flag for the first slice as well");
}

fn selected(display: &Display) -> Vec<usize> {
    let mut slices = display.app.view.sample.as_ref().unwrap().slices.clone();
    slices.sort_unstable();
    slices
}

fn wave(display: &Display) -> Vec<f32> {
    display.app.sample_in_editor().unwrap().1.data.clone()
}

#[test]
fn a_click_on_a_slice_selects_it_shift_selects_a_run_and_ctrl_one_more() {
    let mut display = in_the_editor();
    display.run(Action::SliceEvenly(4));
    assert_eq!(slices(&display), [474, 948, 1422]);
    display.click(at(600));
    assert_eq!((selected(&display), selection(&display)), (vec![1], (600, 600)), "the place for a paste as well");
    assert!(display.shows("Slice 2 selected"));

    display.click_with(CTRL, at(1500));
    assert_eq!(selected(&display), [1, 3]);
    assert!(display.shows("2 slices selected"));
    assert_eq!(selection(&display), (600, 600), "the place for a paste stays");
    display.click_with(CTRL, at(600));
    assert_eq!(selected(&display), [3]);
    display.click_with(Modifiers::SHIFT, at(100));
    assert_eq!(selected(&display), [0, 1, 2, 3]);

    // A drag selects a stretch of the wave, and no slices.
    display.drag(at(200), at(300));
    assert!(selected(&display).is_empty() && !display.shows("4 slices selected"));
}

#[test]
fn the_edits_work_on_each_selected_slice_by_itself() {
    let mut display = in_the_editor();
    display.run(Action::SliceEvenly(4));
    display.click(at(600));
    display.click_with(CTRL, at(1500));
    display.click_on("Fade in");
    let faded = wave(&display);
    assert_eq!((faded[474], faded[1422]), (0.0, 0.0), "each of the two starts from nothing");
    assert_eq!((faded[473], faded[1421]), (0.473 / 4.0, 1.421 / 4.0), "and the slices before them are as they were");
}

#[test]
fn a_fade_is_given_a_length_with_the_stepper_between_the_two_fade_buttons() {
    let mut display = in_the_editor();
    assert!(display.shows("Fade, ms") && display.shows("all"));
    display.click(display.beside("Fade, ms", "+"));
    assert_eq!(display.app.view.sample.as_ref().unwrap().fade, 2.0);
    assert!(!display.shows("all"));

    // 2 ms is 96 frames.
    display.click_on("Fade in");
    let faded = wave(&display);
    assert_eq!((faded[0], faded[96], faded[1000]), (0.0, 0.096 / 4.0, 0.25));
    display.click(display.beside("Fade, ms", "-"));
    assert!(display.shows("all"));
}

#[test]
fn reset_puts_the_sound_back_as_it_was_loaded() {
    let mut display = in_the_editor();
    let loaded = wave(&display);
    display.click_on("Reverse");
    display.click(display.beside("Gain", "-"));
    assert_ne!(wave(&display), loaded);

    display.click_on("Reset");
    assert_eq!(wave(&display), loaded);
    assert_eq!(display.app.undo_label(), Some("Reset sample"));
}
