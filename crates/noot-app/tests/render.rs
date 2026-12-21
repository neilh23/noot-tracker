//! Rendering the song to a file, and into a sample slot.

mod common;

use common::*;
use noot_app::{Action, Depth, Flag, Format, Purpose, Range, RenderOptions, Selected, Tab};
use noot_core::TICKS_PER_BEAT as BEATS;
use noot_doc::Id;
use std::path::Path;

/// A saved project called Tune. Its song is one block of 16 beats, which is 8 seconds, and
/// a sine holds one note all through it. Returns the studio and the pattern of the block.
fn tune() -> (Studio, Id) {
    let mut studio = Studio::new();
    let sine = studio.add_wired("noot.sine");
    studio.run(Action::AddPattern(sine));
    studio.run(Action::EnterNote(0));
    let pattern = studio.app.pattern().unwrap().id;
    studio.run(Action::ShowTab(Tab::Song));
    studio.run(Action::AddBlock { pattern, start: 0 });
    studio.run(Action::SaveAs(studio.folder.join("Tune.noot")));
    studio.app.wait();
    (studio, pattern)
}

/// Changes what the render dialog holds.
fn set(studio: &mut Studio, change: impl FnOnce(&mut RenderOptions)) {
    let mut options = studio.app.render.options.clone();
    change(&mut options);
    studio.run(Action::SetRender(Box::new(options)));
}

/// How long a wav file lasts in seconds, with its rate and bit depth.
fn wav(path: &Path) -> (f64, u32, u16) {
    let wav = hound::WavReader::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    (wav.duration() as f64 / wav.spec().sample_rate as f64, wav.spec().sample_rate, wav.spec().bits_per_sample)
}

#[test]
fn the_whole_song_is_rendered_to_a_wav_file_in_a_folder_beside_the_project() {
    let (mut studio, _) = tune();
    studio.keys(&["Ctrl+R"]);
    assert!(studio.app.render.open, "the dialog is asked for first");
    let file = studio.folder.join("renders/Tune.wav");
    assert_eq!(studio.app.render_file(), file);

    studio.run(Action::Render);
    assert!(!studio.app.render.open);
    assert!(studio.app.render_progress().is_some(), "the render goes on in the background");
    studio.app.wait();
    assert_eq!(studio.app.render_progress(), None);

    let (seconds, rate, bits) = wav(&file);
    assert_eq!((rate, bits), (48_000, 24));
    // The note takes about a second to die away to nothing. The silence after that is trimmed
    // off, so the file is far shorter than the 16 seconds it could have been.
    assert!((9.0..9.5).contains(&seconds), "8 seconds of song and the end of its last note: {seconds}");
    assert_eq!(studio.app.status, "Rendered Tune.wav: 0:09 long, peak -6.0 dB");
}

#[test]
fn the_metronome_is_not_in_a_render() {
    let (mut studio, _) = tune();
    studio.run(Action::ToggleMetronome);
    studio.run(Action::Render);
    studio.app.wait();
    assert_eq!(studio.app.status, "Rendered Tune.wav: 0:09 long, peak -6.0 dB", "as it is with the metronome off");
}

#[test]
fn the_dialog_can_say_the_longest_the_file_could_be_before_it_is_rendered() {
    let (mut studio, _) = tune();
    studio.run(Action::ShowRender);
    let six_bytes_a_frame = 48_000 * 6;
    assert_eq!(studio.app.render_estimate(), Some((16.0, 16 * six_bytes_a_frame)), "8 s of song, 8 s to ring out");

    set(&mut studio, |o| o.tail = false);
    assert_eq!(studio.app.render_estimate(), Some((8.0, 8 * six_bytes_a_frame)));
    set(&mut studio, |o| (o.depth, o.rate) = (Depth::Bits16, 44_100));
    assert_eq!(studio.app.render_estimate(), Some((8.0, 8 * 44_100 * 4)));
    set(&mut studio, |o| o.format = Format::Ogg);
    assert_eq!(studio.app.render_estimate(), Some((8.0, 160_000)), "an ogg file is far smaller");
}

#[test]
fn the_loop_or_the_selected_block_or_section_can_be_rendered_by_itself() {
    let (mut studio, _) = tune();
    let block = studio.app.view.selected;
    assert_eq!(studio.app.range_seconds(Range::Song), Some(8.0));
    assert_eq!(studio.app.range_seconds(Range::Selection), Some(8.0), "the block is selected");
    assert_eq!(studio.app.range_seconds(Range::Loop), None, "there is no loop yet");

    studio.run(Action::SetLoop { region: Some((4 * BEATS, 8 * BEATS)), done: true });
    assert_eq!(studio.app.range_seconds(Range::Loop), Some(2.0));
    studio.run(Action::AddMarker { tick: 0, name: "Verse".into() });
    studio.run(Action::AddMarker { tick: 10 * BEATS, name: "Chorus".into() });
    let chorus = studio.app.doc().markers[1].id;
    studio.run(Action::Select(Selected::Marker(chorus)));
    assert_eq!(studio.app.range_seconds(Range::Selection), Some(3.0), "from Chorus to the end of the song");
    studio.run(Action::Select(Selected::Nothing));
    assert_eq!(studio.app.range_seconds(Range::Selection), None);

    // With nothing left to ring out or to trim off, the file is exactly as long as the loop.
    studio.run(Action::ShowRender);
    set(&mut studio, |o| (o.range, o.tail, o.trim) = (Range::Loop, false, false));
    studio.run(Action::Render);
    studio.app.wait();
    assert_eq!(wav(&studio.folder.join("renders/Tune.wav")).0, 2.0, "{}", studio.app.status);

    // A range that has gone is not kept: the dialog goes back to the whole song.
    set(&mut studio, |o| o.range = Range::Selection);
    studio.run(Action::ShowRender);
    assert_eq!(studio.app.render.options.range, Range::Song);
    studio.run(Action::Select(block));
}

#[test]
fn the_file_goes_where_it_is_put_and_its_ending_follows_the_file_type() {
    let (mut studio, _) = tune();
    studio.run(Action::ShowRender);
    studio.run(Action::Browse(Purpose::Render));
    let picker = studio.app.picker.clone().unwrap();
    assert_eq!(picker.folder, studio.folder, "the renders folder is not there yet, so the one above it is shown");

    studio.run(Action::PickerChoose(studio.folder.join("takes/first.flac")));
    assert!(studio.app.picker.is_none() && studio.app.render.open, "back in the render dialog");
    assert_eq!(studio.app.render.options.format, Format::Flac, "the ending of the name chose the file type");

    set(&mut studio, |o| o.format = Format::Ogg);
    assert_eq!(studio.app.render_file(), studio.folder.join("takes/first.ogg"));
    set(&mut studio, |o| o.file = Some("/somewhere/Tune v1.2".into()));
    assert_eq!(studio.app.render_file(), Path::new("/somewhere/Tune v1.2.ogg"), "a name can have a full stop");

    let first = studio.folder.join("takes/first");
    set(&mut studio, |o| o.file = Some(first));
    studio.run(Action::Render);
    studio.app.wait();
    assert!(studio.folder.join("takes/first.ogg").exists(), "{}", studio.app.status);
}

#[test]
fn a_flac_file_is_given_24_bits_when_32_bit_float_was_chosen() {
    let (mut studio, _) = tune();
    set(&mut studio, |o| (o.format, o.depth) = (Format::Flac, Depth::Float32));
    assert_eq!(studio.app.render.options.depth, Depth::Bits24);
}

#[test]
fn a_render_can_be_stopped_and_then_no_file_is_made() {
    let (mut studio, pattern) = tune();
    // Long enough that the render cannot be over before it is stopped.
    studio.run(Action::AddBlock { pattern, start: 400 * BEATS });
    studio.run(Action::Render);
    studio.run(Action::StopRender);
    studio.app.wait();
    assert_eq!(studio.app.status, "The render was stopped, so Tune.wav was not made");
    assert!(!studio.folder.join("renders/Tune.wav").exists());
    assert_eq!(studio.app.render_progress(), None);
}

#[test]
fn a_render_that_cannot_be_written_says_why() {
    let (mut studio, _) = tune();
    // The project file is not a folder, so nothing can be put in it.
    let inside = studio.folder.join("Tune.noot/inside.wav");
    set(&mut studio, |o| o.file = Some(inside));
    studio.run(Action::Render);
    studio.app.wait();
    let dialog = studio.app.dialog.clone().expect("a dialog says what went wrong");
    assert_eq!(dialog.title, "inside.wav was not rendered");
    assert!(dialog.text.contains("Tune.noot"), "{}", dialog.text);
}

#[test]
fn the_stems_are_files_in_a_folder_named_after_the_song() {
    let (mut studio, _) = tune();
    let low = studio.add_wired("noot.sine");
    studio.run(Action::RenameModule { id: low, name: "Low".into() });
    studio.run(Action::AddPattern(low));
    studio.run(Action::SetRows(16));
    studio.run(Action::EnterNote(0));
    let pattern = studio.app.pattern().unwrap().id;
    studio.run(Action::AddBlock { pattern, start: 0 });
    set(&mut studio, |o| o.stems = true);
    assert_eq!(studio.app.stems(), ["Sine", "Low"]);
    let folder = studio.folder.join("renders/Tune stems");
    assert_eq!(studio.app.stems_folder(), folder);
    studio.run(Action::Render);
    studio.app.wait();
    let status = studio.app.status.clone();
    assert!(status.starts_with("Rendered 2 files into Tune stems: 0:09 long, peak -6.0 dB"), "{status}");
    let (long, short) = (wav(&folder.join("Sine.wav")), wav(&folder.join("Low.wav")));
    assert_eq!(long, short, "the short one is as long as the other, so that they line up");
    assert!(!studio.folder.join("renders/Tune.wav").exists());

    let sines: Vec<Id> = studio.app.doc().modules.iter().filter(|m| m.kind == "noot.sine").map(|m| m.id).collect();
    sines.into_iter().for_each(|sine| studio.run(Action::Toggle(sine, Flag::Mute)));
    assert!(studio.app.stems().is_empty(), "{:?}", studio.app.stems());
    studio.run(Action::Render);
    assert_eq!(studio.app.status, "No module that makes a sound is heard: there are no stems");
}

#[test]
fn a_song_with_nothing_in_it_is_not_rendered() {
    let mut studio = Studio::new();
    studio.run(Action::Render);
    assert_eq!(studio.app.status, "There is nothing in that part of the song to render");
    assert_eq!(studio.app.render_progress(), None);
}

#[test]
fn the_selected_block_is_rendered_into_the_first_slot_of_a_new_sample_player() {
    let (mut studio, _) = tune();
    set(&mut studio, |o| (o.range, o.tail, o.trim) = (Range::Selection, false, false));
    studio.run(Action::RenderToSlot);
    studio.app.wait();

    let Selected::Module(player) = studio.app.view.selected else { panic!("{}", studio.app.status) };
    let module = studio.app.doc().module(player).unwrap().clone();
    assert_eq!((module.kind.as_str(), module.name.as_str()), ("noot.sampler", "Sample player"));
    assert_eq!(module.samples[0].as_ref().unwrap().name, "Tune Pattern 1", "named after the project and the block");
    assert_eq!(studio.app.undo_label(), Some("Render Tune Pattern 1 into Sample player"));

    // The sample is saved with the project, and is exactly as long as the block.
    studio.run(Action::Save);
    studio.app.wait();
    let (stored, _) = noot_storage::samples(&studio.folder.join("Tune.noot")).unwrap();
    let sample = noot_storage::decode(&stored[0].bytes).unwrap();
    assert_eq!((sample.channels, sample.rate, sample.data.len()), (2, 48_000.0, 2 * 8 * 48_000));

    studio.keys(&["Ctrl+Z"]);
    assert!(studio.app.doc().module(player).is_none(), "the module and its sample are one step");
}

/// The left side of a wav file of numbers with a point.
fn left_side(path: &Path) -> Vec<f32> {
    let mut wav = hound::WavReader::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let channels = wav.spec().channels as usize;
    wav.samples::<f32>().map(Result::unwrap).step_by(channels).collect()
}

#[test]
fn a_render_holds_the_sound_that_playing_the_song_makes() {
    let (mut studio, _) = tune();
    let file = studio.folder.join("heard.wav");
    set(&mut studio, |options| {
        // Nothing done to the sound on its way into the file.
        (options.depth, options.dither, options.tail, options.trim) = (Depth::Float32, false, false, false);
        options.file = Some(file.clone());
    });
    studio.run(Action::Render);
    studio.app.wait();
    let rendered = left_side(&file);

    studio.settle();
    studio.keys(&["Space"]);
    let heard = studio.sound(48_000);
    assert!(peak(&heard) > 0.3 && rendered.len() >= heard.len(), "the song is heard, and the file is as long");
    let apart = heard.iter().zip(&rendered).map(|(heard, rendered)| (heard - rendered).abs()).fold(0.0, f32::max);
    assert!(apart < 1e-5, "its first second is in the file, sample for sample: {apart} apart at the most");
}
