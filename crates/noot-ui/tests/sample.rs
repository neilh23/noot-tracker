//! The sample editor, worked with the mouse and the keys.

mod common;
#[path = "../../noot-storage/tests/common/zip_file.rs"]
mod zip_file;

use common::{CTRL, Display};
use egui::{Event, Key, Modifiers, Pos2, pos2, vec2};
use noot_app::{Action, Place, SampleEdit, SnapTo};

/// How many frames the sample of these tests has. The wave of the sample editor is 1416
/// pixels wide on the test screen, between the list of samples and the list of slices.
const FRAMES: usize = 1896;

/// Writes a wav file into the folder of the session: 1896 frames at 48 kHz, each a
/// thousandth of a quarter of full level higher than the one before.
fn ramp_file(display: &Display, name: &str) -> std::path::PathBuf {
    let path = display.folder.join(name);
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 48_000,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let mut wav = hound::WavWriter::create(&path, spec).unwrap();
    (0..FRAMES).for_each(|i| wav.write_sample(i as f32 / 4000.0).unwrap());
    wav.finalize().unwrap();
    path
}

/// A sample player called Kit, selected, with `ramp.wav` in its first slot: 1896 frames at
/// 48 kHz, each a thousandth of a full level higher than the one before.
fn with_a_sample() -> (Display, u64) {
    let mut display = Display::new();
    let kit = display.add("noot.sampler", [200.0, 200.0]);
    display.run(Action::RenameModule { id: kit, name: "Kit".into() });
    let path = ramp_file(&display, "ramp.wav");
    display.run(Action::LoadSample { module: kit, slot: 0, path });
    display.app.wait();
    display.settle();
    (display, kit)
}

/// The same, with the sample open in the sample editor and snapping to zero crossings off.
fn in_the_editor() -> Display {
    let (mut display, kit) = with_a_sample();
    display.run(Action::EditSample { module: kit, slot: 0 });
    display.run(Action::SetSampleSnap(SnapTo::Off));
    display
}

/// Where a frame of the sample is on the screen while all of the sample is in view.
fn at(frame: usize) -> Pos2 {
    pos2(262.0 + frame as f32 * 1416.0 / FRAMES as f32, 600.0)
}

fn selection(display: &Display) -> (usize, usize) {
    display.app.view.sample.as_ref().unwrap().selection
}

fn frames(display: &Display) -> usize {
    display.app.sample_in_editor().unwrap().1.frames()
}

#[test]
fn a_sample_is_opened_from_its_slot_in_the_panel_of_its_module_in_the_tab_sample() {
    let (mut display, _) = with_a_sample();
    assert!(display.shows("ramp.wav") && !display.shows("Sample editor"));
    display.click_on("Edit");
    assert!(display.shows("Sample editor") && display.shows("ramp.wav - slot 1 of Kit"));
    for fact in ["48 kHz", "32 bit float", "mono", "0.040 s", "No loop: all of it goes round"] {
        assert!(display.shows(fact), "{fact}");
    }
    assert!(!display.shows("Module editor"));

    display.click_on("Modules");
    assert!(display.shows("Module editor") && !display.shows("Sample editor"));
    display.click_on("Sample");
    assert!(display.shows("ramp.wav - slot 1 of Kit"), "the tab keeps the sample that it showed");
}

#[test]
fn the_list_shows_the_bench_and_the_modules_and_a_click_opens_a_sample() {
    let mut display = in_the_editor();
    assert!(display.shows("BENCH") && display.shows("IN MODULES") && display.shows("15 of 16 free"));
    assert!(display.shows("Load a file here: a song to split into stems, or a loop to cut up."), "the bench is empty");
    display.click_on("Load a file");
    assert!(display.shows("Load a sample to the bench"), "the file list opens for the bench");
    display.run(Action::ClosePicker);

    let path = ramp_file(&display, "song.wav");
    display.run(Action::LoadToBench(path));
    display.app.wait();
    display.settle();
    assert!(
        display.shows("song.wav - on the bench")
            && !display.shows("Load a file here: a song to split into stems, or a loop to cut up.")
    );

    // The sample of the module, and back to the one on the bench.
    display.click_on("ramp.wav");
    assert!(display.shows("ramp.wav - slot 1 of Kit") && !display.shows("Take off the bench"));
    display.click_on("song.wav");
    assert!(display.shows("song.wav - on the bench"));

    display.click_on("Keep in the project");
    assert!(display.app.doc().bench[0].keep && display.shows("kept  0.04 s"), "the list says that it is kept");
    display.click_on("Take off the bench");
    assert!(display.app.doc().bench.is_empty());
    assert!(display.shows("Click a sample in the list, or load a file to the bench."), "the editor shows nothing");
}

#[test]
fn a_save_asks_what_to_do_with_a_bench_sample_that_is_not_kept() {
    let mut display = in_the_editor();
    let path = ramp_file(&display, "song.wav");
    display.run(Action::LoadToBench(path));
    display.app.wait();
    let file = display.folder.join("Song.noot");
    display.run(Action::SaveAs(file.clone()));
    display.settle();
    assert!(display.shows("song.wav is on the bench, and is not kept in the project"));
    assert_eq!(display.misfits(), Vec::<String>::new(), "the question fits in its window");

    display.click_on("Keep it in the project");
    display.app.wait();
    display.settle();
    assert!(file.exists() && display.shows("kept  0.04 s"), "it is saved, and the list says that the sample is kept");
}

#[test]
fn a_click_in_the_list_of_slices_picks_a_slice_as_a_click_on_the_wave_does() {
    let mut display = in_the_editor();
    display.run(Action::SliceEvenly(4));
    assert!(display.shows("SLICES") && display.shows("Send all to slots"));
    // Each row has where its slice starts. The ruler has the same numbers, further left.
    let row = |display: &Display, start: &str| *display.all(start).last().unwrap();
    display.click(row(&display, "0.020"));
    assert_eq!(display.app.view.sample.as_ref().unwrap().slices, [2], "the third slice starts at 0.020 s");
    assert!(display.shows("1 picked") && display.shows("Send 1 slice to slots"));
    display.click_with(CTRL, row(&display, "0.000"));
    assert!(display.shows("2 picked"));

    display.click_on("Send 2 slices to slots");
    assert!(display.shows("Send to slots") && display.shows("The picked slices: 2"));
}

#[test]
fn the_selection_is_dragged_to_a_module_of_the_list_and_goes_to_its_first_free_slot() {
    let mut display = in_the_editor();
    display.drag(at(480), at(960));
    assert_eq!(selection(&display), (480, 960));

    // From inside the selection to the row of the module: the selection stays, and a copy of it
    // is the sample of slot 2.
    let kit = display.find("15 of 16 free");
    display.drag(at(700), kit);
    assert_eq!(selection(&display), (480, 960), "the drag did not select");
    assert_eq!(display.app.status, "The selection is in slot 2 of Kit");
    assert!(display.shows("ramp - selection") && display.shows("14 of 16 free"));

    // On the row of a slot it takes the place of the sample of that slot.
    display.drag(at(100), at(300));
    display.drag(at(200), display.find("ramp - selection"));
    let kit = display.app.view.sample.as_ref().unwrap().place.module().unwrap();
    let second = display.app.sound_at(Place::Slot { module: kit, slot: 1 }).unwrap();
    assert_eq!(second.frames(), 200, "slot 2 has the new selection, and no third slot was filled");
    assert!(display.shows("14 of 16 free"));

    // A drag that starts outside the selection selects, as before.
    display.drag(at(1200), at(1400));
    assert_eq!(selection(&display), (1200, 1400));
}

/// Four seconds of sound at 48 kHz on the bench, in the editor, with no snap.
fn four_seconds() -> Display {
    on_the_bench(|i| (i % 400) as i16 * 40)
}

/// Four seconds with a drum hit every 0.4 seconds: a loop at 150 beats a minute.
fn a_drum_loop() -> Display {
    let mut noise = 7u32;
    on_the_bench(move |i| {
        noise = noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let level = 24_000.0 * (-((i % 19_200) as f32) / 400.0).exp();
        (level * ((noise >> 8) as f32 / 8_388_608.0 - 1.0)) as i16
    })
}

/// Four seconds of this sound, by its frames.
fn on_the_bench(sound: impl FnMut(usize) -> i16) -> Display {
    let mut display = Display::new();
    let path = display.folder.join("loop.wav");
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 48_000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut wav = hound::WavWriter::create(&path, spec).unwrap();
    (0..192_000).map(sound).for_each(|frame| wav.write_sample(frame).unwrap());
    wav.finalize().unwrap();
    display.run(Action::LoadToBench(path));
    display.app.wait();
    display.run(Action::SetSampleSnap(SnapTo::Off));
    display.settle();
    display
}

/// Where a second of those four is on the wave.
fn at_second(second: f32) -> Pos2 {
    pos2(262.0 + second * 1416.0 / 4.0, 640.0)
}

#[test]
fn the_tempo_of_a_sample_is_typed_and_the_wave_has_a_line_at_each_beat() {
    let mut display = four_seconds();
    let wave = egui::Rect::from_min_max(at_second(0.1) - vec2(0.0, 80.0), at_second(3.9) + vec2(0.0, 80.0));
    let lines = |display: &Display| display.uprights_in(wave).len();
    let before = lines(&display);
    assert!(display.shows("1.00"), "the ruler has the time while the sample has no tempo");

    display.click(display.find("Tempo") + vec2(60.0, 0.0));
    display.type_text("120");
    display.press(egui::Key::Enter);
    display.settle();
    assert_eq!(display.app.sample_grid().unwrap().tempo, 120.0);
    // A beat is half a second: seven beat lines between the two ends of the wave.
    assert_eq!(lines(&display) - before, 7);
    assert!(display.shows("2 bars at 120.00 BPM") && !display.shows("1.00"), "the ruler counts the bars now");

    display.click_on("x2");
    assert_eq!(display.app.sample_grid().unwrap().tempo, 240.0);
    assert!(display.shows("4 bars at 240.00 BPM"));
    assert_eq!(display.misfits(), Vec::<String>::new());
}

#[test]
fn a_selection_of_four_bars_sets_the_tempo_and_then_snaps_to_bars() {
    let mut display = four_seconds();
    display.drag(at_second(0.0), at_second(4.0));
    display.click_on("Set the tempo");
    assert_eq!(display.app.status, "The sample is at 240.00 beats a minute");

    display.click_on("Bars");
    display.drag(at_second(0.9), at_second(3.1));
    assert_eq!(selection(&display), (48_000, 144_000));
    assert!(display.shows("Selection: bar 2 to bar 4, 2.000 s"));

    // With Alt the place is where the pointer is.
    display.click_with(Modifiers::ALT, at_second(1.25));
    assert_eq!(selection(&display).0, 60_000);
    // The first beat of bar 1 goes there.
    display.click_on("Bar 1 here");
    assert_eq!(display.app.sample_grid().unwrap().first, 60_000);
}

#[test]
fn detect_shows_the_tempo_and_the_beats_and_the_hits_that_it_found() {
    let mut display = a_drum_loop();
    // The top bar has the tempo of the song.
    assert_eq!(display.count("TEMPO"), 1, "the list of slices says nothing about a sample with no tempo");
    display.click_on("Detect");
    display.app.wait();
    display.settle();
    assert_eq!(display.app.status, "Found 150.00 beats a minute and 10 beats: steady");
    assert!(display.count("TEMPO") == 2 && display.shows("steady") && display.shows("150.00"));
    assert!(
        display.shows("10 beats, 2 bars") && display.shows("Bar 1 is at 0.000 s") && display.shows("10 hits found")
    );

    // Each hit has a short tick at the top edge of the wave: the strongest is 13 points long.
    let top = display.find("Mono").y - 12.0;
    let ticks = display.uprights_in(egui::Rect::from_min_max(pos2(262.0, top - 1.0), pos2(1680.0, top + 14.0)));
    assert_eq!(ticks.len(), 10);
    let longest = ticks.iter().map(|(_, long)| *long).fold(0.0, f32::max);
    assert!((longest - 13.0).abs() < 0.01 && ticks.iter().all(|(_, long)| *long > 4.0), "{ticks:?}");
    assert_eq!(display.misfits(), Vec::<String>::new());
}

#[test]
fn the_snap_to_hits_finds_the_hits_and_gives_the_sample_no_tempo() {
    let mut display = a_drum_loop();
    display.click_on("Hits");
    display.app.wait();
    display.settle();
    assert!(display.shows("HITS") && display.shows("10 hits found") && display.count("TEMPO") == 1);
    // A drag ends on the hit that is nearest: the hits are 0.4 seconds apart.
    display.drag(at_second(0.45), at_second(1.9));
    let (from, to) = selection(&display);
    assert!(from.abs_diff(19_200) <= 48 && to.abs_diff(96_000) <= 48, "{from} to {to}");
}

#[test]
fn a_loop_is_sliced_by_its_grid_and_the_list_says_each_slice_in_bars() {
    let mut display = a_drum_loop();
    assert!(display.shows("START, S") && !display.shows("START, BAR"));
    display.click_on("Detect");
    display.app.wait();
    display.settle();
    assert!(display.shows("START, BAR"), "a sample with a tempo has its slices in bars");

    // Ten beats at 150 beats a minute: two bars of four beats, and two beats more.
    display.click_on("Slice by grid");
    assert_eq!(display.app.sample_in_editor().unwrap().0.slices, [76_800, 153_600]);
    assert_eq!(display.count("1 bar"), 3, "two slices, and the stepper");
    assert!(display.shows("2 beats"), "the last slice ends with the sample, on a beat");

    // A step of the stepper slices again: every 2 bars.
    display.click(display.beside("every", "+"));
    assert_eq!(display.app.sample_in_editor().unwrap().0.slices, [153_600]);
    assert!(display.count("2 bars") == 2, "the stepper and the first slice");
    assert_eq!(display.misfits(), Vec::<String>::new());
    // The longest value of the stepper fits in it too.
    (0..3).for_each(|_| display.click(display.beside("every", "+")));
    assert!(display.shows("16 bars"));
    assert_eq!(display.misfits(), Vec::<String>::new());
}

#[test]
fn a_beat_of_a_grid_that_follows_its_beats_is_dragged_by_its_grip_on_the_ruler() {
    let mut display = four_seconds();
    display.run(Action::SetSampleTempo { tempo: 120.0, done: true });
    display.settle();
    display.click_on("Follows the beats");
    let found = |display: &Display| display.app.sample_grid().unwrap().found.clone();
    assert_eq!(found(&display)[..3], [0, 24_000, 48_000]);
    assert!(display.shows("follows the beats"));

    // The grip of the third beat, a second in, is at the foot of the ruler. It goes a quarter
    // of a second to the right.
    let ruler = display.find("Mono").y - 16.0;
    let grip = |second: f32| pos2(at_second(second).x, ruler);
    display.drag(grip(1.0), grip(1.25));
    assert!(found(&display)[2].abs_diff(60_000) <= 200, "{:?}", found(&display));
    assert_eq!(display.app.undo_label(), Some("Move beat of sample"));

    display.click_on("Steady");
    assert!(found(&display).is_empty() && display.shows("steady"));
}

#[test]
fn only_a_beat_that_was_found_has_a_grip_where_the_grid_goes_on_before_the_first_of_them() {
    let mut display = four_seconds();
    display.run(Action::SetSampleTempo { tempo: 120.0, done: true });
    display.settle();
    display.click_on("Follows the beats");
    // The sample is trimmed to start a quarter of a second in, and a second of sound is
    // pasted in at the start: the first beat that was found is now at 60,000, and the grid
    // has two beat lines before it, at 12,000 and at 36,000.
    display.run(Action::SelectInSample { from: 12_000, to: 192_000 });
    display.run(Action::Sample(SampleEdit::Trim));
    display.run(Action::SelectInSample { from: 0, to: 48_000 });
    display.run(Action::Sample(SampleEdit::Copy));
    display.run(Action::SelectInSample { from: 0, to: 0 });
    display.run(Action::Sample(SampleEdit::Paste));
    display.settle();
    let found = |display: &Display| display.app.sample_grid().unwrap().found.clone();
    assert_eq!(found(&display)[..3], [60_000, 84_000, 108_000]);

    // The grip at 60,000 is that of the first beat that was found. The sample is 228,000
    // frames long now.
    let ruler = display.find("Mono").y - 16.0;
    let grip = |frame: f32| pos2(262.0 + frame / 228_000.0 * 1416.0, ruler);
    display.drag(grip(60_000.0), grip(66_000.0));
    let moved = found(&display);
    assert!(moved[0].abs_diff(66_000) <= 200 && moved[1..3] == [84_000, 108_000], "{moved:?}");
    // The line at 36,000 has no grip: a drag there moves no beat.
    display.drag(grip(36_000.0), grip(40_000.0));
    assert_eq!(found(&display), moved);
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
fn the_button_back_and_forth_turns_the_loop_round_at_its_ends() {
    let mut display = in_the_editor();
    display.click_on("Back and forth");
    assert!(display.containing("Set a loop first").len() == 1, "a sample with no loop has nothing to turn");

    display.drag(at(480), at(960));
    display.click_on("Set loop");
    display.click_on("Back and forth");
    assert!(display.app.sample_in_editor().unwrap().0.back_and_forth);
    assert!(display.shows("Loop: 0.010 s to 0.020 s, back and forth"));
    display.click_on("Back and forth");
    assert!(!display.app.sample_in_editor().unwrap().0.back_and_forth, "a second click turns it off");
    assert!(display.shows("Loop: 0.010 s to 0.020 s"));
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
fn what_the_editor_snaps_to_is_chosen_beside_the_word_snap() {
    let mut display = in_the_editor();
    let snap = |display: &Display| display.app.view.sample.as_ref().unwrap().snap;
    assert_eq!(snap(&display), SnapTo::Off, "the editor of these tests starts with no snap");
    display.click_on("Zero crossing");
    assert_eq!(snap(&display), SnapTo::Zero);

    // With a marker at frame 600 and the snap to markers, a drag that ends near it ends on it.
    display.click_on("Off");
    display.app.run(Action::SelectInSample { from: 600, to: 600 });
    display.click_on("Add slice");
    display.click_on("Markers");
    assert_eq!(snap(&display), SnapTo::Markers);
    display.drag(at(100), at(620));
    assert_eq!(selection(&display), (0, 600), "the start goes to the start of the sample, the end to the marker");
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

#[test]
fn the_wheel_over_the_wave_zooms_and_what_is_under_the_pointer_stays_there() {
    let mut display = in_the_editor();
    let shown = |display: &Display| display.app.view.sample.as_ref().unwrap().shown;
    assert!(display.shows("Wheel") && display.shows("zoom in or out"), "the help strip says what the wheel does");

    // Two notches away from the user, with the pointer a quarter of the way along the wave.
    display.scroll(at(474), -80.0);
    assert_eq!(shown(&display), (237, 1185), "half as much, and frame 474 is still a quarter of the way along");
    // Two notches towards the user.
    display.scroll(at(474), 80.0);
    assert_eq!(shown(&display), (0, FRAMES));

    // The wheel zooms only with the pointer on the wave.
    display.scroll(display.find("Fit"), -80.0);
    assert_eq!(shown(&display), (0, FRAMES));
}

#[test]
fn the_keys_plus_and_minus_zoom_and_the_key_f_shows_all_of_the_sample() {
    let mut display = in_the_editor();
    let shown = |display: &Display| display.app.view.sample.as_ref().unwrap().shown;
    display.press(Key::Equals);
    assert_eq!(shown(&display), (474, 1422), "half as much, around the middle");
    // A + is typed with Shift on most keyboards. The number pad has a + with no Shift.
    display.press_with(Modifiers::SHIFT, Key::Plus);
    assert_eq!(shown(&display), (711, 1185));
    display.press(Key::Plus);
    assert_eq!(shown(&display), (830, 1066));
    display.press(Key::Minus);
    assert_eq!(shown(&display), (712, 1184), "twice as much");
    display.press(Key::F);
    assert_eq!(shown(&display), (0, FRAMES));

    // The zoom buttons say their keys.
    display.rest_on(display.beside("Crossfade loop", "-"));
    assert!(display.shows("Shows twice as much of the sample, so that it is smaller (-)"));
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
    display.drag(on_flag, on_flag + vec2(at(900).x - at(600).x, 0.0));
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
    display.run(Action::SetSampleSnap(SnapTo::Off));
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
fn the_send_button_opens_a_dialog_that_puts_each_picked_slice_into_a_slot() {
    let mut display = in_the_editor();
    display.run(Action::SliceEvenly(4));
    display.click(at(600));
    display.click_with(CTRL, at(1500));
    display.click_on("Send");
    assert!(display.shows("Send to slots") && display.shows("SLOTS OF KIT"));
    assert!(display.shows("The picked slices: 2") && display.shows("All slices: 4"));
    assert!(display.shows("2 slices go to the slots 2 to 3 of Kit. One undo takes it back."));

    display.click_on("Send 2 slices");
    assert!(display.shows("The 2 slices are in slots 2 to 3 of Kit"));
    assert!(!display.shows("Send to slots"), "the dialog closes");
    let module = display.app.view.sample.as_ref().unwrap().place.module().unwrap();
    let name = |slot: usize| display.app.doc().module(module).unwrap().samples[slot].as_ref().map(|s| s.name.clone());
    assert_eq!((name(1).as_deref(), name(2).as_deref()), (Some("ramp - 2"), Some("ramp - 4")));
    assert_eq!(display.app.undo_label(), Some("Send 2 slices to Kit"));
}

#[test]
fn the_send_dialog_says_what_is_replaced_and_what_does_not_fit() {
    let mut display = in_the_editor();
    display.run(Action::SliceEvenly(4));
    display.click_on("Send");
    // Nothing is picked, so all four slices go: to the free slots after the first.
    assert!(display.shows("4 slices go to the slots 2 to 5 of Kit. One undo takes it back."));

    // A click on a slot makes it the first slot. The first slot has the sample itself.
    display.click_on("Only free slots");
    // The name is in the list of samples at the left too: the slot of the dialog is further right.
    let in_the_dialog = *display.all("ramp.wav").last().unwrap();
    display.click(in_the_dialog);
    let replaces =
        "4 slices go to the slots 1 to 4 of Kit. It replaces 1 sample: ramp.wav in slot 1. One undo takes it back.";
    assert!(display.shows(replaces) && display.shows("replaced"));

    // A granular synth has one slot.
    display.click_on("Granular synth");
    assert!(display.shows("SLOTS OF A NEW GRANULAR SYNTH"));
    assert!(display.shows("3 slices have no slot to go to. Choose another first slot, or another module."));
    display.click_on("Send 4 slices");
    assert!(display.shows("Send to slots"), "nothing is sent while a slice has no slot");
    assert_eq!(display.app.undo_label(), Some("Slice into 4"));

    display.click_on("Cancel");
    assert!(!display.shows("Send to slots"));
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

#[test]
fn a_zip_file_looks_like_a_folder_in_the_file_list_and_a_sample_in_it_is_loaded() {
    let mut display = in_the_editor();
    // A sample pack: one sound in a folder of a zip file.
    let file = ramp_file(&display, "tom.wav");
    let pack = display.folder.join("pack.zip");
    std::fs::write(&pack, zip_file::zip(&[(b"Toms/tom.wav".to_vec(), std::fs::read(&file).unwrap())])).unwrap();
    std::fs::remove_file(file).unwrap();

    display.click_on("Load a file");
    display.run(Action::PickerGo(display.folder.clone()));
    assert!(display.shows("pack.zip/"), "with the mark of a folder");
    display.click_on("pack.zip/");
    assert!(display.shows(&pack.display().to_string()) && display.shows("Toms/"));
    display.click_on("Toms/");
    display.double_click(display.find("tom.wav"));
    display.app.wait();
    display.settle();
    assert!(display.shows("tom.wav - on the bench") && !display.shows("Load a sample to the bench"));
    assert_eq!(frames(&display), FRAMES);

    // "Up" leaves the folder of the zip file, and then the zip file.
    display.click_on("Load a file");
    assert!(display.shows(&pack.join("Toms").display().to_string()), "the list opens where the sample came from");
    display.click_on("Up");
    display.click_on("Up");
    assert!(display.shows(&display.folder.display().to_string()) && display.shows("pack.zip/"));
}

// ---- Stems and lanes

/// The drum loop with its hits and its tones as two stems.
fn with_stems() -> Display {
    let mut display = a_drum_loop();
    display.click_on("Split into stems");
    display.click_on("Hits and tones");
    display.click_on("Make the stems");
    display.app.wait();
    display.settle();
    display
}

/// The middle of a switch on the head of the lane with this name: "S" or "M".
fn switch_of(display: &Display, lane: &str, switch: &str) -> Pos2 {
    let name = display.find(lane);
    let under = |at: &Pos2| at.y > name.y && at.y < name.y + 40.0 && (at.x - name.x).abs() < 80.0;
    display.all(switch).into_iter().find(under).unwrap_or_else(|| panic!("no {switch} under {lane}"))
}

/// The middle of the tick on the head of a lane: it is beside the switch M.
fn tick_of(display: &Display, lane: &str) -> Pos2 {
    switch_of(display, lane, "M") + vec2(27.0, 0.0)
}

#[test]
fn the_right_column_offers_to_split_a_sample_on_the_bench_into_stems() {
    let mut display = a_drum_loop();
    assert!(display.shows("STEMS") && display.count("Split into stems") == 1);
    assert_eq!(display.misfits(), Vec::<String>::new());
    display.click_on("Split into stems");
    assert!(display.shows("WHERE THE STEMS COME FROM"));
}

#[test]
fn a_sample_with_stems_can_be_split_again_from_the_right_column() {
    let mut display = with_stems();
    assert!(display.shows("hits, tones") && display.count("Split into stems") == 1);
    assert_eq!(display.misfits(), Vec::<String>::new());
    display.click_on("Split into stems");
    assert!(display.shows("THE STEMS OF LOOP.WAV"));
}

#[test]
fn for_a_sample_in_a_slot_the_right_column_says_that_stems_are_made_on_the_bench() {
    let mut display = in_the_editor();
    assert!(display.shows("To split a song into stems, load it to the bench with \"Load a file\"."));
    assert!(display.shows("STEMS") && !display.shows("Split into stems"));
    assert_eq!(display.misfits(), Vec::<String>::new());
}

#[test]
fn in_a_low_window_no_row_of_the_slice_list_lies_over_the_send_button() {
    let mut display = with_stems();
    display.run(Action::SliceEvenly(8));
    // Every slice is picked, so each row of the list is filled.
    display.run(Action::SelectInSample { from: 0, to: 0 });
    (0..8).for_each(|slice| display.run(Action::SelectSlice { slice, how: noot_app::Pick::Toggle }));
    for high in [500.0, 520.0, 540.0, 560.0] {
        display.size = vec2(1280.0, high);
        display.settle();
        let over_the_button: Vec<String> =
            display.misfits().into_iter().filter(|line| line.contains("to slots")).collect();
        assert_eq!(over_the_button, Vec::<String>::new(), "in a window {high} high");
    }
}

#[test]
fn the_dialog_stems_makes_the_hits_and_the_tones_and_each_is_a_lane_under_the_sample() {
    let mut display = a_drum_loop();
    assert!(display.shows("Mono") && !display.shows("Mix"));
    display.click_on("Split into stems");
    assert!(
        display.shows("WHERE THE STEMS COME FROM") && display.shows("Stem files") && display.shows("Hits and tones")
    );
    assert!(display.shows("Centre and sides") && display.shows("The whole sample: 0:04"));

    // While the work runs, the dialog and the right column say how far it is, each with a way
    // to stop it. The status line says what is done too.
    display.click_on("Hits and tones");
    display.click_on("Make the stems");
    assert_eq!(display.count("Making the hits and the tones of loop.wav"), 3);
    assert_eq!(display.count("Stop"), 2);
    display.app.wait();
    display.settle();
    assert!(!display.shows("WHERE THE STEMS COME FROM"), "the dialog closes when the stems are made");
    assert!(display.shows("Mix") && display.shows("hits") && display.shows("tones") && !display.shows("Mono"));
    assert!(display.shows("STEMS") && display.shows("hits, tones"));
    assert!(display.shows("1 lane ticked"));
    assert_eq!(display.misfits(), Vec::<String>::new());
}

#[test]
fn the_head_of_a_lane_has_the_switches_s_and_m_for_listening_and_a_tick() {
    let mut display = with_stems();
    let lanes = |display: &Display| display.app.view.sample.clone().unwrap().lanes;
    display.click(switch_of(&display, "hits", "S"));
    assert!(lanes(&display)[1].solo && !display.app.lane_heard(0) && display.app.lane_heard(1));
    display.click(switch_of(&display, "hits", "S"));
    display.click(switch_of(&display, "tones", "M"));
    assert!(!lanes(&display)[1].solo && lanes(&display)[2].mute && !display.app.lane_heard(2));

    display.click(tick_of(&display, "hits"));
    assert!(lanes(&display)[1].tick && display.shows("2 lanes ticked"));
    display.click(tick_of(&display, "Mix"));
    assert!(!lanes(&display)[0].tick && display.shows("1 lane ticked"));
}

#[test]
fn the_send_dialog_says_which_lanes_the_pieces_come_from() {
    let mut display = with_stems();
    display.run(Action::SelectInSample { from: 48_000, to: 96_000 });
    assert!(display.shows("Send the selection to slots"));
    display.click(tick_of(&display, "hits"));
    assert!(display.shows("Send 2 samples to slots"), "the selection of each of the two ticked lanes");

    display.click_on("Send 2 samples to slots");
    assert!(display.shows("From the ticked lanes: Mix, hits") && display.shows("Send 2 samples"));
    let (summary, _) = display.starting("The selection goes");
    assert!(summary.starts_with("The selection goes from each of 2 lanes to the slots 1 to 2 of a new "), "{summary}");
    display.click_on("Send 2 samples");
    assert_eq!(display.app.doc().modules.last().unwrap().samples.iter().flatten().count(), 2);
}

#[test]
fn the_dialog_stems_takes_a_stem_off_or_all_of_them() {
    let mut display = with_stems();
    display.click_on("Split into stems");
    assert!(display.shows("THE STEMS OF LOOP.WAV") && display.count("Take off") == 2);
    display.click(display.all("Take off")[0]);
    assert_eq!(display.app.stems_in_editor().len(), 1);
    assert!(display.shows("tones") && display.count("Take off") == 1);
    display.click_on("Take all stems off");
    assert!(display.app.stems_in_editor().is_empty());
    display.click_on("Close");
    assert!(display.shows("Mono") && !display.shows("Mix") && !display.shows("tones"));
}

// ---- Stems from the Spleeter model

/// Files of the size of the model, in the folder of the model. The dialog asks only whether
/// the files are there.
fn a_model_on_the_computer(display: &mut Display) {
    let folder = display.app.model_folder();
    std::fs::create_dir_all(&folder).unwrap();
    for file in &mut display.app.model_source.files {
        file.bytes = 100;
        std::fs::write(folder.join(&file.name), [0; 100]).unwrap();
    }
}

#[test]
fn the_dialog_stems_asks_before_it_fetches_the_model_and_says_what_and_from_where() {
    let mut display = a_drum_loop();
    display.click_on("Split into stems");
    assert!(display.shows("Spleeter model") && display.shows("needs the model: 78.7 MB"));
    let (missing, _) = display.starting("The model is not on this computer.");
    assert!(missing.contains("It is 4 files, 78.7 MB together."), "{missing}");
    assert!(display.shows("Model files on this computer...") && !display.shows("Make the stems"));

    // The question says where the files come from, how large they are, who serves them and
    // under which licence. Nothing is fetched yet.
    display.click_on("Get the model...");
    assert!(display.shows("The program will fetch the model from the internet."));
    assert!(display.shows("https://huggingface.co/Best-Practice/spleeter-4stems-onnx"));
    assert!(display.shows("4 files, 78.7 MB together"));
    let (served, _) = display.starting("Hugging Face, from the account");
    assert!(served.contains("not of Deezer, who made the model, and not of the makers of NootTracker"), "{served}");
    let (licence, _) = display.starting("The files say Apache-2.0.");
    assert!(licence.contains("names the licence of the code only"), "{licence}");
    let (how, _) = display.starting("The program fetches over https only");
    assert!(how.contains("Nothing else is fetched, now or later."), "{how}");
    assert!(display.shows("Fetch 78.7 MB") && !display.shows("Get the model..."));
    assert_eq!(display.app.model_fetch_at_work(), None);
    assert!(!display.app.model_folder().exists());

    display.click_on("Not now");
    assert!(!display.shows("Fetch 78.7 MB") && display.shows("Get the model..."));
    assert_eq!(display.app.model_fetch_at_work(), None);
}

#[cfg(unix)]
#[test]
fn a_fetch_of_the_model_shows_how_far_it_is_and_can_be_stopped() {
    let mut display = a_drum_loop();
    // A stand-in for curl that never ends.
    let program = display.folder.join("curl");
    common::script(&program, "#!/bin/sh\nexec sleep 30\n");
    display.app.model_source.fetchers = vec![program];

    display.click_on("Split into stems");
    display.click_on("Get the model...");
    display.click_on("Fetch 78.7 MB");
    assert!(display.shows("Fetching the model: 0 bytes of 78.7 MB") && !display.shows("Fetch 78.7 MB"));
    display.click_on("Stop the fetch");
    display.app.wait();
    display.settle();
    assert!(display.shows("The model was not fetched: it was stopped") && display.shows("Get the model..."));
}

#[test]
fn with_the_model_on_the_computer_the_dialog_makes_its_stems() {
    let mut display = a_drum_loop();
    a_model_on_the_computer(&mut display);
    display.click_on("Split into stems");
    assert!(display.shows("the model is on this computer") && !display.shows("Get the model..."));
    assert!(display.shows("Make the stems"));
    display.click_on("Make the stems");
    display.app.wait();
    display.settle();
    // These files are no nets. The status line says so, and the dialog stays.
    let (status, _) = display.starting("No stem was made:");
    assert!(status.contains("is not the file that this version of the program knows"), "{status}");
    assert!(display.shows("WHERE THE STEMS COME FROM"));
}

#[test]
fn the_dialog_stems_offers_demucs_only_when_it_is_on_the_computer() {
    let mut display = a_drum_loop();
    display.click_on("Split into stems");
    assert!(display.shows("Spleeter model") && !display.shows("Demucs"));
    display.click_on("Close");

    // A file stands for the program.
    let program = display.folder.join("demucs");
    std::fs::write(&program, "").unwrap();
    display.app.demucs_program = program;
    display.click_on("Split into stems");
    assert!(display.shows("Demucs") && display.shows("found on this computer"));
    let (about, _) = display.starting("Four lanes: vocals, drums, bass and other, cleaner");
    assert!(about.contains("The first time, Demucs fetches its own model from the internet."), "{about}");
    assert!(about.contains("the licence of that model is not clear"), "{about}");
    display.click_on("Demucs");
    assert!(display.shows("Make the stems"));
}

#[test]
fn in_a_low_window_the_buttons_of_the_dialog_stems_stay_in_reach() {
    let mut display = a_drum_loop();
    display.size = vec2(1100.0, 720.0);
    display.settle();
    // Both programs for stems are on the computer: the dialog has all six ways.
    for (name, program) in
        [("demucs", &mut display.app.demucs_program), ("stem-fission", &mut display.app.fission_program)]
    {
        *program = display.folder.join(name);
        std::fs::write(&*program, "").unwrap();
    }
    display.click_on("Split into stems");
    display.click_on("Stem Fission");
    assert!(display.shows("Demucs") && display.shows("Small: 1.8 GB"));
    // Only the chosen way has its text, so that the dialog is not higher than the window.
    assert_eq!(display.containing("Four lanes").len(), 1);
    // The question about the fetch makes the dialog as high as it gets.
    display.click_on("Make the stems");
    assert!(display.shows("Stem Fission will fetch this model from the internet."));
    assert!(display.find("Stems").y > 0.0, "the head of the dialog is in the window");
    for button in ["Make the stems, and let it fetch 1.8 GB", "Not now", "Close"] {
        assert!(display.find(button).y < 720.0, "\"{button}\" is in the window");
    }
    display.click_on("Close");
    assert!(display.app.view.stems.is_none());
}

#[test]
fn work_on_stems_that_gives_no_figure_shows_the_time_so_far() {
    use noot_ui::sample::work_text;
    // Stem Fission does not say how far it is.
    assert_eq!(work_text(0.0, 83.4), "83 s so far");
    assert_eq!(work_text(0.02, 5.0), "2 %");
    assert_eq!(work_text(0.5, 10.0), "50 %, about 10 s left");
}

#[test]
fn the_dialog_stems_offers_stem_fission_when_it_is_on_the_computer_with_a_choice_of_its_model() {
    let mut display = a_drum_loop();
    display.click_on("Split into stems");
    assert!(display.shows("Spleeter model") && !display.shows("Stem Fission"));
    display.click_on("Close");

    // A file stands for the program.
    let program = display.folder.join("stem-fission");
    std::fs::write(&program, "").unwrap();
    display.app.fission_program = program;
    display.click_on("Split into stems");
    assert!(display.shows("Stem Fission") && display.shows("found on this computer"));
    // Stem Fission is the way that is chosen when the dialog opens, with the choice of its model.
    assert!(display.shows("THE MODEL OF STEM FISSION"));
    display.click_on("Spleeter model");
    assert!(!display.shows("THE MODEL OF STEM FISSION"), "the choice of model comes with the way");
    display.click_on("Stem Fission");

    // The small model is chosen. Stem Fission has not fetched it yet.
    assert!(display.shows("Small: 1.8 GB") && display.shows("Large: 4.1 GB"));
    assert!(!display.app.view.stems.as_ref().unwrap().large);
    assert!(display.shows("This model is not on this computer yet. Stem Fission fetches it: 1.8 GB."));
    display.click_on("Large: 4.1 GB");
    assert!(display.app.view.stems.as_ref().unwrap().large);

    // Before it fetches, the dialog says what and from where. Nothing runs until the user says yes.
    display.click_on("Make the stems");
    assert!(display.shows("Stem Fission will fetch this model from the internet."));
    assert!(display.shows("https://huggingface.co/facebook/stem-fission") && display.shows("the large model, 4.1 GB"));
    assert!(display.shows("Make the stems, and let it fetch 4.1 GB") && display.app.stems_at_work().is_none());
    display.click_on("Not now");
    assert!(!display.shows("Stem Fission will fetch this model from the internet."));
    assert!(display.shows("Make the stems"));

    // A model that Stem Fission has fetched needs no question.
    let models = display.folder.join("checkpoints");
    std::fs::create_dir_all(&models).unwrap();
    for part in ["encoder-da2aaa09", "separator-967e9642"] {
        std::fs::write(models.join(format!("stem-fission-v1-Small-{part}.pt")), "").unwrap();
    }
    display.app.fission_models = models;
    display.click_on("Small: 1.8 GB");
    assert!(display.shows("This model is on this computer."));
}
