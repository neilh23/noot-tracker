//! Stems from the Spleeter model: the files of the model, the fetch of them, and the stems.
//! And stems from Demucs, a program that the user has installed.
//!
//! The tests have no model and no Demucs, and fetch nothing. A stand-in net does one sum,
//! a stand-in for curl copies files of this computer, and a stand-in for Demucs gives back
//! what it is given.

mod common;

use common::*;
use noot_app::{Action, MODEL_PAGE, MODEL_STEMS, ModelFile, ModelSource, Purpose, SnapTo, StemWay};
use std::f32::consts::TAU;
use std::path::{Path, PathBuf};

/// A whole number as a model file holds it.
fn varint(mut number: u64) -> Vec<u8> {
    let mut bytes = Vec::new();
    while number >= 128 {
        bytes.push(number as u8 | 128);
        number >>= 7;
    }
    bytes.push(number as u8);
    bytes
}

/// A field of a model file that holds text, or fields of its own.
fn field(number: u8, inside: &[u8]) -> Vec<u8> {
    [vec![number << 3 | 2], varint(inside.len() as u64), inside.to_vec()].concat()
}

/// A field of a model file that holds a whole number.
fn whole(number: u8, value: u64) -> Vec<u8> {
    [vec![number << 3], varint(value)].concat()
}

/// A model file in the ONNX format whose net does one thing to the strengths that it is
/// shown. "Identity" gives them back. "Sqrt" gives their roots. "Mul" gives their squares.
/// What goes in and comes out has the sizes of a file of the Spleeter model.
fn net_file(does: &str) -> Vec<u8> {
    let sizes = [whole(1, 2), field(2, b"num_splits"), whole(1, 512), field(2, b"bins")];
    let shape: Vec<u8> = sizes.iter().flat_map(|size| field(1, size)).collect();
    let numbers_of_32_bits = [whole(1, 1), field(2, &shape)].concat();
    let value = |name: &str| [field(1, name.as_bytes()), field(2, &field(1, &numbers_of_32_bits))].concat();
    let shown: &[&str] = if does == "Mul" { &["x", "x"] } else { &["x"] };
    let takes: Vec<u8> = shown.iter().flat_map(|name| field(1, name.as_bytes())).collect();
    let node = [takes, field(2, b"y"), field(4, does.as_bytes())].concat();
    let graph = [field(1, &node), field(2, b"net"), field(11, &value("x")), field(12, &value("y"))].concat();
    [whole(1, 8), field(7, &graph), field(8, &whole(2, 13))].concat()
}

/// Makes these files the model that the program knows, under the names of the stems.
fn know(studio: &mut Studio, files: &[Vec<u8>]) {
    let file = |(stem, bytes): (&&str, &Vec<u8>)| ModelFile {
        name: format!("{stem}.onnx"),
        bytes: bytes.len() as u64,
        hash: noot_storage::hash(bytes),
    };
    studio.app.model_source.files = MODEL_STEMS.iter().zip(files).map(file).collect();
}

/// Writes the files of a model into a folder, under the names of the stems.
fn write_model(folder: &Path, files: &[Vec<u8>]) {
    std::fs::create_dir_all(folder).unwrap();
    for (stem, bytes) in MODEL_STEMS.iter().zip(files) {
        std::fs::write(folder.join(format!("{stem}.onnx")), bytes).unwrap();
    }
}

/// A sound on the bench, in the sample editor, and a model on the computer whose four nets
/// do these things.
fn with_model(rate: u32, channels: &[&[f32]], nets: [&str; 4]) -> Studio {
    let mut studio = Studio::new();
    let files: Vec<Vec<u8>> = nets.iter().map(|does| net_file(does)).collect();
    know(&mut studio, &files);
    write_model(&studio.app.model_folder(), &files);

    let path = studio.folder.join("song.wav");
    let spec = hound::WavSpec {
        channels: channels.len() as u16,
        sample_rate: rate,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let mut wav = hound::WavWriter::create(&path, spec).unwrap();
    for frame in 0..channels[0].len() {
        channels.iter().for_each(|side| wav.write_sample(side[frame]).unwrap());
    }
    wav.finalize().unwrap();
    studio.run(Action::LoadToBench(path));
    studio.app.wait();
    studio.run(Action::SetSampleSnap(SnapTo::Off));
    studio
}

fn make_stems(studio: &mut Studio, whole: bool) {
    studio.run(Action::ShowStems(true));
    studio.run(Action::SetStemsWhole(whole));
    studio.run(Action::MakeStems);
    studio.app.wait();
}

/// The names of the stems of the sample in the editor, and the sound of each: the left
/// channel, then the right.
fn stems(studio: &Studio) -> Vec<(String, Vec<f32>)> {
    studio.app.stem_sounds().into_iter().map(|(name, sound)| (name.to_string(), sound.data.clone())).collect()
}

fn wave(studio: &Studio) -> Vec<f32> {
    studio.app.sample_in_editor().unwrap().1.data.clone()
}

fn tone(rate: u32, hz: f32, level: f32, frames: usize) -> Vec<f32> {
    (0..frames).map(|i| level * (TAU * hz * i as f32 / rate as f32).sin()).collect()
}

/// How strong a tone of this pitch is in a sound: the level of a sine wave.
fn level_of(sound: &[f32], rate: u32, hz: f32) -> f32 {
    let turn = |i: usize| TAU * hz * i as f32 / rate as f32;
    let (with_sine, with_cosine) = sound.iter().enumerate().fold((0.0, 0.0), |(sine, cosine), (i, value)| {
        (sine + (value * turn(i).sin()) as f64, cosine + (value * turn(i).cos()) as f64)
    });
    (2.0 * with_sine.hypot(with_cosine) / sound.len() as f64) as f32
}

/// The biggest difference between two sounds.
fn apart(a: &[f32], b: &[f32]) -> f32 {
    assert_eq!(a.len(), b.len());
    a.iter().zip(b).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max)
}

fn sum_of(stems: &[(String, Vec<f32>)]) -> Vec<f32> {
    (0..stems[0].1.len()).map(|i| stems.iter().map(|(_, sound)| sound[i]).sum()).collect()
}

#[test]
fn the_model_makes_four_stems_that_add_up_to_the_sample() {
    // Each net says that all of the sound is its stem. So each stem gets a fourth of it.
    let (left, right) = (tone(44_100, 440.0, 0.5, 20_000), tone(44_100, 660.0, 0.25, 20_000));
    let mut studio = with_model(44_100, &[&left, &right], ["Identity"; 4]);
    assert_eq!(studio.app.view.stems, None);
    make_stems(&mut studio, true);

    let made = stems(&studio);
    let names: Vec<&str> = made.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["vocals", "drums", "bass", "other"]);
    let fourth: Vec<f32> = wave(&studio).iter().map(|value| value / 4.0).collect();
    for (name, stem) in &made {
        assert!(apart(stem, &fourth) < 1e-4, "{name} is {} from a fourth of the sample", apart(stem, &fourth));
    }
    assert!(apart(&sum_of(&made), &wave(&studio)) < 1e-6, "the stems add up to the sample");

    assert_eq!(studio.app.status, "song.wav has 4 stems now, each a lane under it");
    assert_eq!(studio.app.undo_label(), Some("Make stems: Spleeter model"));
    assert!(studio.app.view.stems.is_none(), "the dialog closes");
}

#[test]
fn each_net_says_how_much_of_each_pitch_is_its_stem() {
    // The net of the vocals says the square of what it is shown, and the other nets say the
    // root. So what is strong goes to the vocals, and what is weak goes to the three others
    // in equal parts.
    let (strong, weak) = (tone(44_100, 1000.0, 0.5, 30_000), tone(44_100, 5000.0, 0.0001, 30_000));
    let both: Vec<f32> = strong.iter().zip(&weak).map(|(strong, weak)| strong + weak).collect();
    let mut studio = with_model(44_100, &[&both, &both], ["Mul", "Sqrt", "Sqrt", "Sqrt"]);
    make_stems(&mut studio, true);

    let made = stems(&studio);
    // Half a second from the middle of the left channel: each tone has whole turns in it.
    let middle = |stem: usize| &made[stem].1[4000..26_050];
    let (vocals, drums, other) = (middle(0), middle(1), middle(3));
    assert!((level_of(vocals, 44_100, 1000.0) - 0.5).abs() < 0.001, "{}", level_of(vocals, 44_100, 1000.0));
    assert!(level_of(vocals, 44_100, 5000.0) < 0.000_001, "{}", level_of(vocals, 44_100, 5000.0));
    for rest in [drums, other] {
        assert!(level_of(rest, 44_100, 1000.0) < 0.001, "{}", level_of(rest, 44_100, 1000.0));
        let third = level_of(rest, 44_100, 5000.0) / 0.0001;
        assert!((third - 1.0 / 3.0).abs() < 0.01, "{third}");
    }
}

#[test]
fn stems_have_the_rate_the_channels_and_the_length_of_the_sample() {
    // One channel at 48 kHz. The nets want two channels at 44.1 kHz.
    let mut studio = with_model(48_000, &[&tone(48_000, 440.0, 0.5, 10_001)], ["Identity"; 4]);
    make_stems(&mut studio, true);
    let made = stems(&studio);
    assert_eq!(made.len(), 4);
    for (name, sound) in studio.app.stem_sounds() {
        assert_eq!((sound.rate, sound.channels, sound.frames()), (48_000.0, 1, 10_001), "{name}");
    }
    // The first three stems went to the other rate and back, so they are near a fourth. The
    // last one is the rest: the four add up to the sample.
    let fourth: Vec<f32> = wave(&studio).iter().map(|value| value / 4.0).collect();
    assert!(apart(&made[0].1[100..9900], &fourth[100..9900]) < 0.001);
    assert!(apart(&sum_of(&made), &wave(&studio)) < 1e-6);
}

#[test]
fn stems_of_the_selection_are_silent_outside_it() {
    let sound = tone(44_100, 440.0, 0.5, 9000);
    let mut studio = with_model(44_100, &[&sound, &sound], ["Identity"; 4]);
    studio.run(Action::SelectInSample { from: 3000, to: 6000 });
    make_stems(&mut studio, false);
    let made = stems(&studio);
    for (name, stem) in &made {
        let (before, inside, after) = (&stem[..3000], &stem[3000..6000], &stem[6000..9000]);
        assert!(before.iter().chain(after).all(|value| *value == 0.0), "{name}");
        assert!(apart(inside, &sound[3000..6000].iter().map(|v| v / 4.0).collect::<Vec<f32>>()) < 1e-4, "{name}");
    }
}

#[test]
fn a_sound_longer_than_one_piece_for_the_nets_is_whole_in_its_stems() {
    // A net is shown 512 looks at a time, which is 12 seconds. This sound has 13.
    let sound = tone(44_100, 220.0, 0.5, 13 * 44_100);
    let mut studio = with_model(44_100, &[&sound, &sound], ["Identity"; 4]);
    make_stems(&mut studio, true);
    let made = stems(&studio);
    let fourth: Vec<f32> = wave(&studio).iter().map(|value| value / 4.0).collect();
    assert!(apart(&made[0].1, &fourth) < 1e-4, "{}", apart(&made[0].1, &fourth));
    assert!(apart(&made[2].1, &fourth) < 1e-4);
}

#[test]
fn with_no_model_on_the_computer_no_stems_are_made() {
    let sound = tone(44_100, 440.0, 0.5, 9000);
    let mut studio = with_model(44_100, &[&sound, &sound], ["Identity"; 4]);
    std::fs::remove_file(studio.app.model_folder().join("bass.onnx")).unwrap();
    assert!(!studio.app.model_is_here());
    make_stems(&mut studio, true);
    assert_eq!(studio.app.status, "The model is not on this computer: get it first");
    assert!(studio.app.stems_in_editor().is_empty() && studio.app.view.stems.is_some(), "the dialog stays");
}

#[test]
fn a_file_that_is_not_the_one_the_program_knows_is_not_used() {
    let sound = tone(44_100, 440.0, 0.5, 9000);
    let mut studio = with_model(44_100, &[&sound, &sound], ["Identity"; 4]);
    // A net of the same size that does another thing.
    let other = net_file("Identity").iter().map(|byte| if *byte == b'I' { b'i' } else { *byte }).collect::<Vec<u8>>();
    std::fs::write(studio.app.model_folder().join("drums.onnx"), other).unwrap();
    assert!(studio.app.model_is_here(), "the file has the size of the right one");
    make_stems(&mut studio, true);
    let wanted = "No stem was made: drums.onnx is not the file that this version of the program knows";
    assert_eq!(studio.app.status, wanted);
    assert!(studio.app.stems_in_editor().is_empty());
}

#[test]
fn the_model_that_the_program_knows_is_four_files_at_an_https_address() {
    let source = ModelSource::default();
    assert!(source.address.starts_with("https://"));
    assert!(source.address.starts_with(&format!("{MODEL_PAGE}/")), "the page that the user is shown is the page");
    let names: Vec<&str> = source.files.iter().map(|file| file.name.as_str()).collect();
    assert_eq!(names, ["vocals.wide.fp16.onnx", "drums.wide.fp16.onnx", "bass.wide.fp16.onnx", "other.wide.fp16.onnx"]);
    assert_eq!(source.bytes(), 78_724_252);
    assert!(source.files.iter().all(|file| file.hash.len() == 64));
}

#[test]
fn the_model_can_be_taken_from_files_that_are_on_the_computer() {
    let mut studio = Studio::new();
    let files: Vec<Vec<u8>> = ["Identity", "Sqrt", "Mul", "Identity"].map(net_file).to_vec();
    know(&mut studio, &files);
    let downloads = studio.folder.join("downloads");
    write_model(&downloads, &files);
    assert!(!studio.app.model_is_here());

    // The user chooses one of the files in the file list. The others are taken from its folder.
    studio.run(Action::Browse(Purpose::Model));
    studio.run(Action::PickerGo(downloads.clone()));
    let listed: Vec<&str> = studio.app.picker.as_ref().unwrap().entries.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(listed, ["bass.onnx", "drums.onnx", "other.onnx", "vocals.onnx"]);
    studio.run(Action::PickerChoose(downloads.join("bass.onnx")));
    assert!(studio.app.model_is_here(), "{}", studio.app.status);
    let folder = studio.app.model_folder();
    assert_eq!(studio.app.status, format!("The model is on this computer now, in {}", folder.display()));
    assert!(folder.starts_with(studio.folder.join("config")), "the model is with the settings, not in a project");
}

#[test]
fn files_that_are_not_the_model_are_not_taken() {
    let mut studio = Studio::new();
    let files: Vec<Vec<u8>> = ["Identity", "Sqrt", "Mul", "Identity"].map(net_file).to_vec();
    know(&mut studio, &files);
    let downloads = studio.folder.join("downloads");
    write_model(&downloads, &files);

    std::fs::write(downloads.join("bass.onnx"), b"something else").unwrap();
    studio.run(Action::LoadModelFiles(downloads.join("vocals.onnx")));
    let wanted = "The model was not taken: bass.onnx is not the file that this version of the program knows";
    assert_eq!(studio.app.status, wanted);
    assert!(!studio.app.model_is_here());

    std::fs::remove_file(downloads.join("bass.onnx")).unwrap();
    studio.run(Action::LoadModelFiles(downloads.join("vocals.onnx")));
    let wanted = "The model was not taken: bass.onnx is not in that folder. The model is these files: vocals.onnx, \
                  drums.onnx, bass.onnx, other.onnx";
    assert_eq!(studio.app.status, wanted);
}

/// A stand-in for curl. It writes down what it was told, and then runs these lines of
/// shell. `$out` is the file that it is to write, and `$name` the name of the file that the
/// address ends in.
#[cfg(unix)]
fn fetcher(studio: &mut Studio, lines: &str) -> PathBuf {
    let (program, told) = (studio.folder.join("curl"), studio.folder.join("told"));
    let script = format!(
        "#!/bin/sh\necho \"$@\" >> '{}'\nwhile [ $# -gt 1 ]; do [ \"$1\" = --output ] && out=\"$2\"; shift; done\n\
         name=\"${{1##*/}}\"\n{lines}\n",
        told.display()
    );
    common::script(&program, &script);
    studio.app.model_source.fetchers = vec![program];
    studio.app.model_source.address = "https://models.example/spleeter".into();
    told
}

/// A studio that knows a model of four small files, and the folder of a server that has them.
#[cfg(unix)]
fn with_a_server() -> (Studio, PathBuf) {
    let mut studio = Studio::new();
    let files: Vec<Vec<u8>> = ["Identity", "Sqrt", "Mul", "Identity"].map(net_file).to_vec();
    know(&mut studio, &files);
    let server = studio.folder.join("server");
    write_model(&server, &files);
    (studio, server)
}

#[cfg(unix)]
#[test]
fn the_model_is_fetched_when_the_user_says_so_and_not_before() {
    let (mut studio, server) = with_a_server();
    let told = fetcher(&mut studio, &format!("cp '{}'/\"$name\" \"$out\"", server.display()));

    // To open the dialog, and to ask what a fetch brings, fetches nothing.
    studio.run(Action::ShowStems(true));
    studio.run(Action::AskForModel(true));
    studio.app.wait();
    assert!(!told.exists() && !studio.app.model_is_here());

    studio.run(Action::FetchModel);
    assert_eq!(studio.app.status, "Fetching the model from https://models.example/spleeter");
    studio.app.wait();
    assert!(studio.app.model_is_here(), "{}", studio.app.status);
    let folder = studio.app.model_folder();
    assert_eq!(studio.app.status, format!("The model is on this computer now, in {}", folder.display()));
    assert_eq!(studio.app.model_fetch_at_work(), None);

    // The program that fetched was told to speak https only, once for each file.
    let told = std::fs::read_to_string(told).unwrap();
    let lines: Vec<&str> = told.lines().collect();
    assert_eq!(lines.len(), 4);
    assert!(lines.iter().all(|line| line.contains("--proto =https --proto-redir =https")), "{told}");
    assert!(lines[0].ends_with("https://models.example/spleeter/vocals.onnx"), "{told}");
    let left: Vec<String> =
        std::fs::read_dir(&folder).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    assert!(left.iter().all(|name| name.ends_with(".onnx")) && left.len() == 4, "{left:?}");
}

#[cfg(unix)]
#[test]
fn an_address_that_is_not_https_is_not_fetched_from() {
    let (mut studio, server) = with_a_server();
    let told = fetcher(&mut studio, &format!("cp '{}'/\"$name\" \"$out\"", server.display()));
    studio.app.model_source.address = "http://models.example/spleeter".into();
    studio.run(Action::FetchModel);
    studio.app.wait();
    assert_eq!(studio.app.status, "The model was not fetched: the address does not start with https://");
    assert!(!told.exists(), "no program was run");
    assert!(!studio.app.model_is_here());
}

#[cfg(unix)]
#[test]
fn a_fetched_file_that_is_not_the_one_the_program_knows_does_not_stay() {
    let (mut studio, server) = with_a_server();
    std::fs::write(server.join("drums.onnx"), b"something else").unwrap();
    fetcher(&mut studio, &format!("cp '{}'/\"$name\" \"$out\"", server.display()));
    studio.run(Action::FetchModel);
    studio.app.wait();
    let wanted = "The model was not fetched: drums.onnx is not the file that this version of the program knows";
    assert_eq!(studio.app.status, wanted);
    let left: Vec<String> = std::fs::read_dir(studio.app.model_folder())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(left, ["vocals.onnx"], "the file that is right stays, and nothing of the other");
}

#[cfg(unix)]
#[test]
fn a_fetch_that_fails_says_what_the_program_said() {
    let (mut studio, _) = with_a_server();
    let program = fetcher(&mut studio, "echo 'curl: (6) Could not resolve host' >&2; exit 6").with_file_name("curl");
    studio.run(Action::FetchModel);
    studio.app.wait();
    let wanted = format!(
        "The model was not fetched: {} did not get vocals.onnx: curl: (6) Could not resolve host",
        program.display()
    );
    assert_eq!(studio.app.status, wanted);
}

#[cfg(unix)]
#[test]
fn a_fetch_can_be_stopped_and_leaves_no_file_that_is_not_whole() {
    let (mut studio, _) = with_a_server();
    fetcher(&mut studio, "echo half > \"$out\"; exec sleep 30");
    studio.run(Action::FetchModel);
    let part = studio.app.model_folder().join("vocals.onnx.part");
    let start = std::time::Instant::now();
    while !part.exists() && start.elapsed().as_secs() < 10 {
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(part.exists());
    studio.run(Action::StopModelFetch);
    studio.app.wait();
    assert!(start.elapsed().as_secs() < 10, "the program that fetched was stopped");
    assert_eq!(studio.app.status, "The model was not fetched: it was stopped");
    assert!(!part.exists() && !studio.app.model_is_here());
}

#[test]
fn with_no_program_to_fetch_with_the_user_is_told_another_way() {
    let mut studio = Studio::new();
    studio.app.model_source.fetchers = vec![studio.folder.join("no-such-program")];
    studio.run(Action::FetchModel);
    studio.app.wait();
    let wanted = "The model was not fetched: this computer has neither curl nor wget to fetch a file with. Get the \
                  files with a browser, and use \"Model files on this computer\"";
    assert_eq!(studio.app.status, wanted);
}

// ---- Stems from Demucs. A stand-in program stands for it: the tests have no Demucs.

/// A stand-in for Demucs. It writes down what it was told, and then runs these lines of
/// shell. `$out` is the folder that it is to write into, and `$given` the file that it is
/// to take apart.
#[cfg(unix)]
fn demucs(studio: &mut Studio, lines: &str) -> PathBuf {
    let (program, told) = (studio.folder.join("demucs"), studio.folder.join("told-demucs"));
    let script = format!(
        "#!/bin/sh\necho \"$@\" >> '{}'\nwhile [ $# -gt 1 ]; do [ \"$1\" = -o ] && out=\"$2\"; shift; done\n\
         given=\"$1\"\n{lines}\n",
        told.display()
    );
    common::script(&program, &script);
    studio.app.demucs_program = program;
    told
}

/// What Demucs does, with the sound that it is given as each of its four stems.
#[cfg(unix)]
const AS_DEMUCS: &str = "mkdir -p \"$out/htdemucs/in\"\nprintf ' 50%%|#####     | 5.0/10.0\\r' >&2\n\
                         for stem in bass drums other vocals; do cp \"$given\" \"$out/htdemucs/in/$stem.wav\"; done";

#[cfg(unix)]
fn make_with_demucs(studio: &mut Studio, whole: bool) {
    studio.run(Action::ShowStems(true));
    studio.run(Action::SetStemWay(StemWay::Demucs));
    studio.run(Action::SetStemsWhole(whole));
    studio.run(Action::MakeStems);
    studio.app.wait();
}

#[cfg(unix)]
#[test]
fn demucs_is_run_on_the_sample_and_the_files_that_it_writes_become_the_stems() {
    let (left, right) = (tone(48_000, 440.0, 0.5, 9000), tone(48_000, 660.0, 0.25, 9000));
    let mut studio = with_model(48_000, &[&left, &right], ["Identity"; 4]);
    let told = demucs(&mut studio, AS_DEMUCS);
    studio.run(Action::ShowStems(true));
    assert_eq!(studio.app.view.stems.as_ref().unwrap().demucs, Some(studio.folder.join("demucs")));
    assert!(!told.exists(), "to open the dialog does not run Demucs");
    make_with_demucs(&mut studio, true);

    // The stems come in the order of the lanes of the model, each as the stand-in wrote it.
    let made = stems(&studio);
    let names: Vec<&str> = made.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["vocals", "drums", "bass", "other"]);
    assert!(made.iter().all(|(_, stem)| *stem == wave(&studio)));
    assert_eq!(studio.app.status, "song.wav has 4 stems now, each a lane under it");
    assert_eq!(studio.app.undo_label(), Some("Make stems: Demucs"));

    // Demucs was told where to write, and to write the stems as they are.
    let told = std::fs::read_to_string(told).unwrap();
    assert!(
        told.starts_with("-o ") && told.contains("/out --float32 --clip-mode none ") && told.ends_with("/in.wav\n")
    );
    // What was written for Demucs, and what it wrote, is gone.
    let left: Vec<String> = std::fs::read_dir(studio.folder.join("bench"))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    assert!(left.iter().all(|name| !name.starts_with("demucs")), "{left:?}");
}

#[cfg(unix)]
#[test]
fn demucs_is_given_the_selection_only() {
    let sound = tone(48_000, 440.0, 0.5, 9000);
    let mut studio = with_model(48_000, &[&sound, &sound], ["Identity"; 4]);
    demucs(&mut studio, AS_DEMUCS);
    studio.run(Action::SelectInSample { from: 3000, to: 6000 });
    make_with_demucs(&mut studio, false);
    let made = stems(&studio);
    let (before, inside, after) = (&made[0].1[..3000], &made[0].1[3000..6000], &made[0].1[6000..9000]);
    assert!(before.iter().chain(after).all(|value| *value == 0.0));
    assert_eq!(inside, &sound[3000..6000]);
}

#[cfg(unix)]
#[test]
fn a_demucs_that_fails_says_why_and_one_that_writes_nothing_too() {
    let sound = tone(48_000, 440.0, 0.5, 9000);
    let mut studio = with_model(48_000, &[&sound, &sound], ["Identity"; 4]);
    demucs(&mut studio, "printf ' 10%%|#\\r' >&2; echo 'RuntimeError: not enough memory' >&2; exit 1");
    make_with_demucs(&mut studio, true);
    assert_eq!(studio.app.status, "No stem was made: Demucs failed: RuntimeError: not enough memory");
    assert!(studio.app.stems_in_editor().is_empty());

    demucs(&mut studio, "echo 'File in.wav could not be read' >&2");
    make_with_demucs(&mut studio, true);
    assert_eq!(studio.app.status, "No stem was made: Demucs wrote no files: File in.wav could not be read");
}

#[cfg(unix)]
#[test]
fn demucs_is_stopped_with_the_making_of_the_stems() {
    let sound = tone(48_000, 440.0, 0.5, 9000);
    let mut studio = with_model(48_000, &[&sound, &sound], ["Identity"; 4]);
    demucs(&mut studio, "printf ' 30%%|###\\r' >&2; exec sleep 30");
    studio.run(Action::ShowStems(true));
    studio.run(Action::SetStemWay(StemWay::Demucs));
    studio.run(Action::MakeStems);
    // What Demucs says of how far it is, is how far the work is.
    let start = std::time::Instant::now();
    while studio.app.stems_at_work().unwrap().1 == 0.0 && start.elapsed().as_secs() < 10 {
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let (doing, done, _) = studio.app.stems_at_work().unwrap();
    assert_eq!((doing, done), ("Making the stems of song.wav with Demucs", 0.9 * 0.3));
    studio.run(Action::StopStems);
    studio.app.wait();
    assert!(start.elapsed().as_secs() < 10, "Demucs was stopped");
    assert_eq!(studio.app.status, "Stopped: Making the stems of song.wav with Demucs");
    assert!(studio.app.stems_in_editor().is_empty());
}

// ---- Stems from Stem Fission. A stand-in program stands for it: the tests have no Stem Fission.

/// A stand-in for Stem Fission. It writes down what it was told, and then runs these lines
/// of shell. `$given` is the file that it is to take apart, and `$out` the folder that it
/// is to write into.
#[cfg(unix)]
fn stem_fission(studio: &mut Studio, lines: &str) -> PathBuf {
    let (program, told) = (studio.folder.join("stem-fission"), studio.folder.join("told-stem-fission"));
    let script = format!(
        "#!/bin/sh\necho \"$@\" >> '{}'\ngiven=\"$1\"\n\
         while [ $# -gt 1 ]; do [ \"$1\" = --output-dir ] && out=\"$2\"; shift; done\n{lines}\n",
        told.display()
    );
    common::script(&program, &script);
    studio.app.fission_program = program;
    studio.app.fission_models = studio.folder.join("checkpoints");
    told
}

/// What Stem Fission does: a folder with the name of the song, and in it a file for each
/// stem. Here each is the sound that it was given.
#[cfg(unix)]
const AS_STEM_FISSION: &str = "mkdir -p \"$out/in\"\necho 'Using cpu (no CUDA device found)' >&2\n\
                               for stem in vocals drums bass other; do cp \"$given\" \"$out/in/$stem.wav\"; done";

/// Puts files into the folder of the models, as Stem Fission names what it has fetched.
#[cfg(unix)]
fn fetched(studio: &Studio, names: &[&str]) {
    std::fs::create_dir_all(&studio.app.fission_models).unwrap();
    for name in names {
        std::fs::write(studio.app.fission_models.join(name), b"a model").unwrap();
    }
}

#[cfg(unix)]
const SMALL_MODEL: [&str; 2] =
    ["stem-fission-v1-Small-encoder-da2aaa09.pt", "stem-fission-v1-Small-separator-967e9642.pt"];

#[cfg(unix)]
#[test]
fn stem_fission_is_run_on_the_sample_with_its_small_model_and_its_files_become_the_stems() {
    let (left, right) = (tone(48_000, 440.0, 0.5, 9000), tone(48_000, 660.0, 0.25, 9000));
    let mut studio = with_model(48_000, &[&left, &right], ["Identity"; 4]);
    let told = stem_fission(&mut studio, AS_STEM_FISSION);
    fetched(&studio, &SMALL_MODEL);
    studio.run(Action::ShowStems(true));
    let dialog = studio.app.view.stems.clone().unwrap();
    assert_eq!((dialog.fission, dialog.large), (Some(studio.folder.join("stem-fission")), false));
    assert_eq!(dialog.way, StemWay::Fission, "Stem Fission is on the computer: it is the way that is chosen");
    studio.run(Action::MakeStems);
    studio.app.wait();

    let made = stems(&studio);
    let names: Vec<&str> = made.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["vocals", "drums", "bass", "other"]);
    assert!(made.iter().all(|(_, stem)| *stem == wave(&studio)));
    assert_eq!(studio.app.undo_label(), Some("Make stems: Stem Fission"));

    // It was told the file, the model, and where to write.
    let told = std::fs::read_to_string(told).unwrap();
    let (file, rest) = told.trim_end().split_once(' ').unwrap();
    assert!(file.ends_with("/in.wav") && rest.starts_with("--model v1-Small --output-dir ") && rest.ends_with("/out"));
    // What was written for it, and what it wrote, is gone.
    let left = std::fs::read_dir(studio.folder.join("bench")).unwrap().map(|e| e.unwrap().file_name());
    assert!(left.into_iter().all(|name| !name.to_string_lossy().starts_with("stems")));
}

/// A wav file as Stem Fission writes it: numbers with a point, a format part of 18 bytes,
/// and a part "fact" before the sound.
#[cfg(unix)]
fn as_stem_fission_writes(rate: u32, channels: &[&[f32]]) -> Vec<u8> {
    let (frames, frame_size) = (channels[0].len(), 4 * channels.len() as u32);
    let data: Vec<u8> = (0..frames).flat_map(|f| channels.iter().flat_map(move |c| c[f].to_le_bytes())).collect();
    let format = [
        &3u16.to_le_bytes()[..],
        &(channels.len() as u16).to_le_bytes(),
        &rate.to_le_bytes(),
        &(frame_size * rate).to_le_bytes(),
        &(frame_size as u16).to_le_bytes(),
        &32u16.to_le_bytes(),
        &0u16.to_le_bytes(),
    ]
    .concat();
    let mut body = b"WAVE".to_vec();
    for (name, part) in [("fmt ", &format[..]), ("fact", &(frames as u32).to_le_bytes()), ("data", &data)] {
        body.extend([name.as_bytes(), &(part.len() as u32).to_le_bytes(), part].concat());
    }
    [&b"RIFF"[..], &(body.len() as u32).to_le_bytes(), &body].concat()
}

#[cfg(unix)]
#[test]
fn the_files_of_stem_fission_are_read_as_it_writes_them() {
    let (left, right) = (tone(48_000, 440.0, 0.5, 9000), tone(48_000, 660.0, 0.25, 9000));
    let mut studio = with_model(48_000, &[&left, &right], ["Identity"; 4]);
    let written = studio.folder.join("written.wav");
    std::fs::write(&written, as_stem_fission_writes(48_000, &[&right, &left])).unwrap();
    let lines = format!(
        "mkdir -p \"$out/in\"\nfor stem in vocals drums; do cp '{}' \"$out/in/$stem.wav\"; done",
        written.display()
    );
    stem_fission(&mut studio, &lines);
    fetched(&studio, &SMALL_MODEL);
    studio.run(Action::ShowStems(true));
    studio.run(Action::SetStemWay(StemWay::Fission));
    studio.run(Action::MakeStems);
    studio.app.wait();
    let made = stems(&studio);
    assert_eq!(made.len(), 2, "{}", studio.app.status);
    assert_eq!(made[0].1, [right, left].concat());
}

#[cfg(unix)]
#[test]
fn before_stem_fission_fetches_a_model_the_dialog_asks() {
    let sound = tone(48_000, 440.0, 0.5, 9000);
    let mut studio = with_model(48_000, &[&sound, &sound], ["Identity"; 4]);
    let told = stem_fission(&mut studio, AS_STEM_FISSION);
    // The small model is here. The large one is four files, and one of them is here.
    fetched(&studio, &SMALL_MODEL);
    fetched(&studio, &["stem-fission-v1-Large-encoder-8045edcd.pt"]);
    assert!(studio.app.fission_model_is_here(false) && !studio.app.fission_model_is_here(true));

    studio.run(Action::ShowStems(true));
    studio.run(Action::SetStemWay(StemWay::Fission));
    studio.run(Action::SetStemsLarge(true));
    studio.run(Action::MakeStems);
    assert!(studio.app.view.stems.as_ref().unwrap().ask, "the dialog says what will be fetched, and asks");
    assert!(studio.app.stems_at_work().is_none() && !told.exists(), "nothing runs yet");

    // "Not now" leaves it there.
    studio.run(Action::AskForModel(false));
    assert!(!studio.app.view.stems.as_ref().unwrap().ask && !told.exists());

    // Yes: Stem Fission runs with the large model, and fetches what it needs itself.
    studio.run(Action::MakeStems);
    studio.run(Action::MakeStems);
    assert!(!studio.app.view.stems.as_ref().unwrap().ask && studio.app.stems_at_work().is_some());
    studio.app.wait();
    assert!(std::fs::read_to_string(told).unwrap().contains(" --model v1-Large "));
    assert_eq!(stems(&studio).len(), 4);
}

#[cfg(unix)]
#[test]
fn a_stem_fission_that_fails_says_why() {
    let sound = tone(48_000, 440.0, 0.5, 9000);
    let mut studio = with_model(48_000, &[&sound, &sound], ["Identity"; 4]);
    // The line of a fetch is no reason, and it is not how far the stems are.
    let lines = "printf ' 40%%|####      | 700M/1.8G\\r' >&2; sleep 0.3\n\
                 echo 'Traceback (most recent call last):' >&2\n\
                 echo 'torch.OutOfMemoryError: CUDA out of memory.' >&2; printf '100.0%%\\r' >&2; exit 1";
    stem_fission(&mut studio, lines);
    fetched(&studio, &SMALL_MODEL);
    studio.run(Action::ShowStems(true));
    studio.run(Action::SetStemWay(StemWay::Fission));
    studio.run(Action::MakeStems);
    std::thread::sleep(std::time::Duration::from_millis(150));
    assert_eq!(studio.app.stems_at_work().map(|(_, done, _)| done), Some(0.0), "it does not say how far it is");
    studio.app.wait();
    let wanted = "No stem was made: Stem Fission failed: torch.OutOfMemoryError: CUDA out of memory.";
    assert_eq!(studio.app.status, wanted);
}

#[cfg(unix)]
#[test]
fn stem_fission_is_stopped_with_the_making_of_the_stems() {
    let sound = tone(48_000, 440.0, 0.5, 9000);
    let mut studio = with_model(48_000, &[&sound, &sound], ["Identity"; 4]);
    stem_fission(&mut studio, "exec sleep 30");
    fetched(&studio, &SMALL_MODEL);
    studio.run(Action::ShowStems(true));
    studio.run(Action::SetStemWay(StemWay::Fission));
    studio.run(Action::MakeStems);
    let start = std::time::Instant::now();
    assert_eq!(studio.app.stems_at_work().unwrap().0, "Making the stems of song.wav with Stem Fission");
    studio.run(Action::StopStems);
    studio.app.wait();
    assert!(start.elapsed().as_secs() < 10, "Stem Fission was stopped");
    assert_eq!(studio.app.status, "Stopped: Making the stems of song.wav with Stem Fission");
}

#[test]
fn stem_fission_is_not_offered_when_it_is_not_on_the_computer() {
    let sound = tone(48_000, 440.0, 0.5, 9000);
    let mut studio = with_model(48_000, &[&sound, &sound], ["Identity"; 4]);
    studio.run(Action::ShowStems(true));
    let dialog = studio.app.view.stems.clone().unwrap();
    assert_eq!((dialog.fission, dialog.way), (None, StemWay::Model), "the Spleeter model is the way that is chosen");
    studio.run(Action::SetStemWay(StemWay::Fission));
    studio.run(Action::MakeStems);
    assert_eq!(studio.app.status, "Stem Fission was not found on this computer");
}

#[test]
fn demucs_is_not_offered_when_it_is_not_on_the_computer() {
    let sound = tone(48_000, 440.0, 0.5, 9000);
    let mut studio = with_model(48_000, &[&sound, &sound], ["Identity"; 4]);
    studio.run(Action::ShowStems(true));
    assert_eq!(studio.app.view.stems.as_ref().unwrap().demucs, None);
    studio.run(Action::SetStemWay(StemWay::Demucs));
    studio.run(Action::MakeStems);
    assert_eq!(studio.app.status, "Demucs was not found on this computer");
}
