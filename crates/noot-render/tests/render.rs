//! A song rendered to memory and to files.

use noot_core::TICKS_PER_BEAT as BEAT;
use noot_doc::{Cell, ChangeTo, Document, Edit, Id, LinkKind, Note};
use noot_module_api::*;
use noot_render::{Depth, Error, Format, Settings, Tail, finish, frames_between, pass, render};
use std::path::PathBuf;

const RATE: u32 = 48_000;
/// How many frames a beat lasts at the 120 beats a minute of a new project.
const BEAT_FRAMES: usize = 24_000;

/// A click one frame long for each note, on both sides.
struct Clicks;

impl Module for Clicks {
    const DESCRIPTOR: Descriptor = Descriptor::new("test.clicks", "Clicks").outputs(&[Port::stereo("out")]);

    fn new() -> Self {
        Clicks
    }

    fn activate(&mut self, _sample_rate: f64, _max_frames: usize) {}

    fn process(&mut self, p: &mut Process) {
        let frames = p.frames;
        let out = p.outputs.port(0);
        out.fill(0.0);
        for e in p.events.iter().filter(|e| e.kind == NOTE_ON) {
            (out[e.offset as usize], out[frames + e.offset as usize]) = (0.5, 0.5);
        }
    }
}

/// What comes in, 100 frames late, as a module that looks ahead is.
struct Late {
    kept: Vec<[f32; 2]>,
    at: usize,
}

impl Module for Late {
    const DESCRIPTOR: Descriptor =
        Descriptor::new("test.late", "Late").inputs(&[Port::stereo("in")]).outputs(&[Port::stereo("out")]);

    fn new() -> Self {
        Late { kept: vec![[0.0; 2]; 100], at: 0 }
    }

    fn activate(&mut self, _sample_rate: f64, _max_frames: usize) {}

    fn process(&mut self, p: &mut Process) {
        let (input, output) = (p.inputs.port(0), p.outputs.port(0));
        for i in 0..p.frames {
            let was = std::mem::replace(&mut self.kept[self.at], [input[i], input[p.frames + i]]);
            (output[i], output[p.frames + i]) = (was[0], was[1]);
            self.at = (self.at + 1) % 100;
        }
    }

    fn latency(&self) -> usize {
        100
    }
}

fn modules() -> Vec<&'static ModuleTable> {
    let mut modules = noot_modules::MODULES.to_vec();
    modules.extend([table::<Clicks>(), table::<Late>()]);
    modules
}

fn add(edit: &mut Edit, table: &'static ModuleTable) -> Id {
    let d = table.descriptor;
    edit.add_module(
        d.id.as_str(),
        d.name.as_str(),
        d.params.as_slice().iter().map(|p| p.default).collect(),
        0,
        [0.0; 2],
    )
}

/// A song of four beats with a click on each. With `echo`, each click is heard again a
/// beat and a half later, at half its level: the last echo comes after the end of the song.
fn song(echo: bool) -> Document {
    let mut edit = Edit::new(&Document::new("Test"));
    let out = add(&mut edit, table::<noot_modules::Out>());
    let clicks = add(&mut edit, table::<Clicks>());
    edit.add_link(LinkKind::Audio, (clicks, 0), (out, 0)).unwrap();
    let pattern = edit.add_pattern(clicks, "Clicks", 4, 1, 1).unwrap();
    let note = Cell { note: Note::On(60), ..Cell::default() };
    edit.set_cells(pattern, 0, (0..4).map(|row| (row, note)).collect()).unwrap();
    edit.add_block(pattern, 0, 4 * BEAT).unwrap();
    if echo {
        let delay = add(&mut edit, table::<noot_modules::Delay>());
        let into = edit.add_link(LinkKind::Audio, (clicks, 0), (delay, 0)).unwrap();
        edit.add_link(LinkKind::Audio, (delay, 0), (out, 0)).unwrap();
        let set = |m: &mut noot_doc::Module| {
            use noot_modules::delay::*;
            (m.params[TIME], m.params[FEEDBACK], m.params[MIX]) = (750.0, 0.0, 1.0);
            m.params[HIGH_CUT] = 20_000.0;
        };
        edit.change_module(delay, set).unwrap();
        // The delay gives the echo only, and the link to it is turned down by half.
        edit.set_link_volume(into, -6.0206).unwrap();
    }
    edit.finish("").0
}

/// The whole song as a 32 bit wav file at 48 kHz, with nothing done to it afterwards.
fn plain(doc: &Document) -> Settings {
    Settings {
        range: (0, doc.song_end()),
        rate: RATE,
        tail: None,
        trim: false,
        seamless: false,
        normalise: false,
        format: Format::Wav,
        depth: Depth::Float32,
        dither: false,
    }
}

/// The left side of the song as the settings render it, after the finishing steps.
fn rendered(doc: &Document, settings: &Settings) -> Vec<f32> {
    let (mut sound, body) = pass(doc, &modules(), &|_| None, settings, &mut |_| true).unwrap();
    finish(&mut sound, body, settings);
    sound.chunks(2).map(|frame| frame[0]).collect()
}

/// The frames that are not silent, in beats.
fn heard(sound: &[f32]) -> Vec<f64> {
    let loud = sound.iter().enumerate().filter(|(_, sample)| sample.abs() > 0.001);
    loud.map(|(frame, _)| frame as f64 / BEAT_FRAMES as f64).collect()
}

fn file(name: &str) -> PathBuf {
    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("noot-render-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    folder.join(name)
}

#[test]
fn the_whole_song_is_rendered_from_its_first_frame_to_the_end_of_its_last_block() {
    let doc = song(false);
    let sound = rendered(&doc, &plain(&doc));
    assert_eq!(sound.len(), 4 * BEAT_FRAMES);
    assert_eq!(heard(&sound), [0.0, 1.0, 2.0, 3.0], "a click on each beat");
    assert_eq!(sound[0], 0.5, "at the level the project plays it");
}

#[test]
fn a_part_of_the_song_is_rendered_from_where_it_starts() {
    let doc = song(false);
    let sound = rendered(&doc, &Settings { range: (BEAT, 3 * BEAT), ..plain(&doc) });
    assert_eq!(sound.len(), 2 * BEAT_FRAMES);
    assert_eq!(heard(&sound), [0.0, 1.0], "beats 2 and 3 of the song");
}

#[test]
fn a_render_follows_the_changes_of_tempo_in_the_song() {
    let mut edit = Edit::new(&song(false));
    edit.add_change(2 * BEAT, ChangeTo::Tempo(240.0)).unwrap();
    let doc = edit.finish("").0;
    assert_eq!(frames_between(&doc, (0, 4 * BEAT), RATE as f64), 3 * BEAT_FRAMES, "the second half takes half as long");
    assert_eq!(heard(&rendered(&doc, &plain(&doc))), [0.0, 1.0, 2.0, 2.5]);
}

#[test]
fn the_loop_of_the_song_does_not_make_a_render_go_round() {
    let mut edit = Edit::new(&song(false));
    edit.set_loop(Some((0, 2 * BEAT))).unwrap();
    let doc = edit.finish("").0;
    assert_eq!(heard(&rendered(&doc, &plain(&doc))), [0.0, 1.0, 2.0, 3.0]);
}

#[test]
fn a_render_at_another_rate_has_that_many_frames_a_second() {
    let doc = song(false);
    let sound = rendered(&doc, &Settings { rate: 44_100, ..plain(&doc) });
    assert_eq!(sound.len(), 2 * 44_100, "four beats at 120 beats a minute last two seconds");
    assert_eq!(heard(&sound), [0.0, 22_050.0 / 24_000.0, 44_100.0 / 24_000.0, 66_150.0 / 24_000.0]);
}

#[test]
fn without_a_tail_the_render_stops_dead_at_the_end_and_with_one_the_echoes_ring_out() {
    let doc = song(true);
    let echoes = |sound: &[f32]| heard(sound).into_iter().filter(|beat| beat.fract() == 0.5).collect::<Vec<_>>();
    let cut = rendered(&doc, &plain(&doc));
    assert_eq!(cut.len(), 4 * BEAT_FRAMES);
    assert_eq!(echoes(&cut), [1.5, 2.5, 3.5], "the echo of the last click is lost");

    let tail = Some(Tail { seconds: 2.0, fade: false });
    let rung_out = rendered(&doc, &Settings { tail, ..plain(&doc) });
    assert_eq!(rung_out.len(), 8 * BEAT_FRAMES, "the song and two seconds more");
    assert_eq!(echoes(&rung_out), [1.5, 2.5, 3.5, 4.5]);
    assert!((rung_out[4 * BEAT_FRAMES + BEAT_FRAMES / 2] - 0.25).abs() < 0.001, "at its own level");
}

#[test]
fn a_fade_out_takes_the_tail_from_full_at_the_end_of_the_song_to_silence_at_the_limit() {
    let doc = song(true);
    let tail = Some(Tail { seconds: 1.0, fade: true });
    let sound = rendered(&doc, &Settings { tail, ..plain(&doc) });
    assert_eq!(sound[3 * BEAT_FRAMES], 0.5, "the song itself is not faded");
    let echo = sound[4 * BEAT_FRAMES + BEAT_FRAMES / 2];
    assert!((echo - 0.25 * 0.854).abs() < 0.001, "a quarter of the way down the fade the echo is at 85%: {echo}");

    // An echo that falls exactly on the limit would be cut off. The fade has brought it to nothing.
    let tail = Some(Tail { seconds: 0.25, fade: true });
    let sound = rendered(&doc, &Settings { tail, ..plain(&doc) });
    assert_eq!(sound.len(), 4 * BEAT_FRAMES + BEAT_FRAMES / 2);
    assert!(sound[sound.len() - 1].abs() < 0.0001);
}

#[test]
fn trimming_ends_the_file_where_the_sound_ends_with_a_fade_too_short_to_hear() {
    let doc = song(true);
    let tail = Some(Tail { seconds: 2.0, fade: false });
    let sound = rendered(&doc, &Settings { tail, trim: true, ..plain(&doc) });
    let last_echo = 4 * BEAT_FRAMES + BEAT_FRAMES / 2;
    assert_eq!(sound.len(), last_echo + 1 + 240, "the last echo, and 5 ms for the fade");
    assert!((sound[last_echo] - 0.25).abs() < 0.001, "the echo itself is whole");

    let nothing = rendered(&Document::new("Empty"), &Settings { range: (0, 4 * BEAT), trim: true, ..plain(&doc) });
    assert!(nothing.is_empty(), "silence trims away to nothing");
}

#[test]
fn a_seamless_loop_is_exactly_as_long_as_its_range_with_the_tail_mixed_into_its_start() {
    let doc = song(true);
    let tail = Some(Tail { seconds: 2.0, fade: true });
    let sound = rendered(&doc, &Settings { tail, seamless: true, trim: true, ..plain(&doc) });
    assert_eq!(sound.len(), 4 * BEAT_FRAMES, "never trimmed");
    assert_eq!(heard(&sound), [0.0, 0.5, 1.0, 1.5, 2.0, 2.5, 3.0, 3.5], "the echo of the last click is at beat 0.5");
    assert!((sound[BEAT_FRAMES / 2] - 0.25).abs() < 0.001, "and never faded");
}

#[test]
fn normalising_makes_the_loudest_sample_full_level() {
    let doc = song(true);
    let sound = rendered(&doc, &Settings { normalise: true, ..plain(&doc) });
    assert_eq!(sound[0], 1.0, "the clicks were at a half");
    assert!((sound[BEAT_FRAMES + BEAT_FRAMES / 2] - 0.5).abs() < 0.002, "and the echoes at a quarter");
}

#[test]
fn a_render_tells_how_far_it_has_got_and_stops_when_it_is_told_to() {
    let doc = song(false);
    let mut told = Vec::new();
    pass(&doc, &modules(), &|_| None, &plain(&doc), &mut |done| {
        told.push(done);
        true
    })
    .unwrap();
    assert!(told.is_sorted() && told.len() > 50);
    assert_eq!(told.last(), Some(&1.0));

    let stopped = pass(&doc, &modules(), &|_| None, &plain(&doc), &mut |done| done < 0.5);
    assert_eq!(stopped.unwrap_err(), Error::Stopped);
}

/// The left side of a wav file as numbers from -1 to 1, with its rate and bit depth.
fn read_wav(path: &std::path::Path) -> (Vec<f32>, u32, u16) {
    let mut wav = hound::WavReader::open(path).unwrap();
    let spec = wav.spec();
    let samples: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => wav.samples::<f32>().map(Result::unwrap).collect(),
        hound::SampleFormat::Int => {
            let top = (1i64 << (spec.bits_per_sample - 1)) as f32 - 1.0;
            wav.samples::<i32>().map(|sample| sample.unwrap() as f32 / top).collect()
        }
    };
    (samples.chunks(2).map(|frame| frame[0]).collect(), spec.sample_rate, spec.bits_per_sample)
}

#[test]
fn a_wav_file_is_written_at_the_depth_asked_for() {
    let doc = song(false);
    for (depth, bits) in [(Depth::Bits16, 16), (Depth::Bits24, 24), (Depth::Float32, 32)] {
        let path = file(&format!("depth-{bits}.wav"));
        let written =
            render(&doc, &modules(), &|_| None, &Settings { depth, ..plain(&doc) }, &path, &mut |_| true).unwrap();
        assert_eq!((written.frames, written.peak), (4 * BEAT_FRAMES, 0.5));

        let (sound, rate, depth) = read_wav(&path);
        assert_eq!((sound.len(), rate, depth), (4 * BEAT_FRAMES, RATE, bits));
        assert_eq!(heard(&sound), [0.0, 1.0, 2.0, 3.0]);
        assert!((sound[0] - 0.5).abs() < 0.0001, "{bits} bit");
    }
}

#[test]
fn dither_is_a_noise_of_one_step_either_way_and_only_for_whole_numbers() {
    let doc = song(false);
    let step = 1.0 / 32_767.0;
    let written = |depth, dither, name: &str| {
        let path = file(name);
        render(&doc, &modules(), &|_| None, &Settings { depth, dither, ..plain(&doc) }, &path, &mut |_| true).unwrap();
        read_wav(&path).0
    };
    let silence = |sound: &[f32]| sound[100..BEAT_FRAMES].to_vec();

    let dithered = silence(&written(Depth::Bits16, true, "dithered.wav"));
    assert!(dithered.iter().all(|sample| sample.abs() <= step * 1.001), "never more than one step");
    let moved = dithered.iter().filter(|sample| **sample != 0.0).count() as f32 / dithered.len() as f32;
    assert!((0.2..0.3).contains(&moved), "a quarter of the silent frames are a step up or down: {moved}");

    assert!(silence(&written(Depth::Bits16, false, "plain.wav")).iter().all(|sample| *sample == 0.0));
    assert!(silence(&written(Depth::Float32, true, "float.wav")).iter().all(|sample| *sample == 0.0));
}

#[test]
fn a_file_that_cannot_be_written_is_a_failure_that_names_it() {
    let doc = song(false);
    let path = file("no such folder").join("song.wav");
    let failed = render(&doc, &modules(), &|_| None, &plain(&doc), &path, &mut |_| true).unwrap_err();
    assert!(matches!(failed, Error::Failed(why) if why.contains("no such folder")));
}

/// The left side of a flac file as numbers from -1 to 1, with its rate and bit depth.
fn read_flac(path: &std::path::Path) -> (Vec<f32>, u32, u32) {
    let mut flac = claxon::FlacReader::open(path).unwrap();
    let info = flac.streaminfo();
    let top = (1i64 << (info.bits_per_sample - 1)) as f32 - 1.0;
    let samples: Vec<f32> = flac.samples().map(|sample| sample.unwrap() as f32 / top).collect();
    (samples.chunks(2).map(|frame| frame[0]).collect(), info.sample_rate, info.bits_per_sample)
}

#[test]
fn a_flac_file_holds_the_same_numbers_as_a_wav_file_of_its_depth() {
    let doc = song(true);
    for (depth, bits) in [(Depth::Bits16, 16), (Depth::Bits24, 24)] {
        let settings = |format| Settings { format, depth, dither: true, ..plain(&doc) };
        let (flac, wav) = (file(&format!("same-{bits}.flac")), file(&format!("same-{bits}.wav")));
        render(&doc, &modules(), &|_| None, &settings(Format::Flac), &flac, &mut |_| true).unwrap();
        render(&doc, &modules(), &|_| None, &settings(Format::Wav), &wav, &mut |_| true).unwrap();

        let (sound, rate, depth) = read_flac(&flac);
        assert_eq!((rate, depth), (RATE, bits));
        assert!(sound == read_wav(&wav).0, "{bits} bit: nothing is lost in a flac file");
        let (size, wav_size) = (flac.metadata().unwrap().len(), wav.metadata().unwrap().len());
        assert!(size < wav_size / 2, "and it is smaller: {size} bytes for {wav_size}");
    }
}

#[test]
fn a_flac_file_asked_for_in_32_bit_is_written_in_24_which_is_the_most_it_holds() {
    let doc = song(false);
    let path = file("float.flac");
    render(&doc, &modules(), &|_| None, &Settings { format: Format::Flac, ..plain(&doc) }, &path, &mut |_| true)
        .unwrap();
    assert_eq!(read_flac(&path).2, 24);
}

/// Two seconds of one steady note.
fn steady_note() -> Document {
    let mut edit = Edit::new(&Document::new("Test"));
    let out = add(&mut edit, table::<noot_modules::Out>());
    let sine = add(&mut edit, table::<noot_modules::Sine>());
    edit.add_link(LinkKind::Audio, (sine, 0), (out, 0)).unwrap();
    let pattern = edit.add_pattern(sine, "Note", 4, 1, 1).unwrap();
    edit.set_cells(pattern, 0, vec![(0, Cell { note: Note::On(69), ..Cell::default() })]).unwrap();
    edit.add_block(pattern, 0, 4 * BEAT).unwrap();
    edit.finish("").0
}

#[test]
fn an_ogg_file_is_much_smaller_and_as_long_and_as_loud_as_what_was_rendered() {
    let doc = steady_note();
    let (ogg, wav) = (file("note.ogg"), file("note.wav"));
    let settings = |format| Settings { format, depth: Depth::Bits16, ..plain(&doc) };
    render(&doc, &modules(), &|_| None, &settings(Format::Ogg), &ogg, &mut |_| true).unwrap();
    render(&doc, &modules(), &|_| None, &settings(Format::Wav), &wav, &mut |_| true).unwrap();

    let mut decoder = vorbis_rs::VorbisDecoder::<std::fs::File>::new(std::fs::File::open(&ogg).unwrap()).unwrap();
    assert_eq!((decoder.sampling_frequency().get(), decoder.channels().get()), (RATE, 2));
    let mut sound = Vec::new();
    while let Some(block) = decoder.decode_audio_block().unwrap() {
        sound.extend_from_slice(block.samples()[0]);
    }
    let loudness = |sound: &[f32]| (sound.iter().map(|x| x * x).sum::<f32>() / sound.len() as f32).sqrt();
    let original = read_wav(&wav).0;
    assert_eq!(sound.len(), original.len());
    assert!((loudness(&sound) / loudness(&original) - 1.0).abs() < 0.02);
    let (size, wav_size) = (ogg.metadata().unwrap().len(), wav.metadata().unwrap().len());
    assert!(size < wav_size / 5, "{size} bytes for {wav_size}");
}

#[test]
fn a_file_starts_where_the_song_starts_even_when_a_module_in_it_is_late() {
    // The clicks reach the output through a module that puts them out 100 frames late.
    let mut edit = Edit::new(&song(false));
    let (out, clicks) = (edit.doc().modules[0].id, edit.doc().modules[1].id);
    let late = add(&mut edit, table::<Late>());
    let straight = edit.doc().links[0].id;
    edit.remove_link(straight).unwrap();
    edit.add_link(LinkKind::Audio, (clicks, 0), (late, 0)).unwrap();
    edit.add_link(LinkKind::Audio, (late, 0), (out, 0)).unwrap();
    let doc = edit.finish("").0;

    let sound = rendered(&doc, &plain(&doc));
    assert_eq!(heard(&sound), [0.0, 1.0, 2.0, 3.0], "each click is on its beat, not 100 frames after it");
    assert_eq!(sound.len(), 4 * BEAT_FRAMES);
}

#[test]
fn a_long_file_is_in_the_render_where_its_block_puts_it() {
    // A file of two beats in which each frame holds its number, in millionths.
    let path = file("counting.wav");
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: RATE,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let mut wav = hound::WavWriter::create(&path, spec).unwrap();
    (0..2 * BEAT_FRAMES).for_each(|frame| wav.write_sample(frame as f32 / 1e6).unwrap());
    wav.finalize().unwrap();

    // A long file player plays it from the disk, in a block that starts at beat 1.
    let mut edit = Edit::new(&Document::new("Test"));
    let out = add(&mut edit, table::<noot_modules::Out>());
    let player = edit.add_module("noot.file", "Long file player", vec![0.0, 0.0], 1, [0.0; 2]);
    edit.add_link(LinkKind::Audio, (player, 0), (out, 0)).unwrap();
    let file = path.to_string_lossy().into_owned();
    let slot = noot_doc::SampleRef { hash: "counting".into(), name: "counting.wav".into(), file, ..Default::default() };
    edit.change_module(player, |m| m.samples[0] = Some(slot)).unwrap();
    let pattern = edit.add_pattern(player, "Pattern 1", 4, 1, 1).unwrap();
    edit.add_block(pattern, BEAT, 2 * BEAT).unwrap();
    let doc = edit.finish("").0;

    // A render does not go on before the disk has been read: every frame of the file is there.
    let sound = rendered(&doc, &plain(&doc));
    assert_eq!(sound.len(), 3 * BEAT_FRAMES);
    assert!(sound[..BEAT_FRAMES].iter().all(|heard| *heard == 0.0), "nothing before the block");
    let in_the_block = sound[BEAT_FRAMES..].iter().enumerate();
    assert!(in_the_block.clone().all(|(frame, heard)| (heard - frame as f32 / 1e6).abs() < 1e-7));
}
