use noot_app::{Action, App, Flag, LiveInput, Offline, Selected, Tab};
use noot_module_api::{ModuleTable, table};
use std::env::consts::{DLL_PREFIX, DLL_SUFFIX};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

/// A folder of its own for each test.
fn folder(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

/// Runs the program with its settings in `folder`, and plugins in the folder `plugins` there.
/// Those of the user of this machine are not looked at.
fn noottracker(folder: &Path, args: &[&str]) -> std::process::Output {
    let mut program = Command::new(env!("CARGO_BIN_EXE_noottracker"));
    program.args(args).arg("--config").arg(folder.join("config"));
    program.env("CLAP_PATH", folder.join("plugins")).env("VST3_PATH", folder.join("plugins"));
    // Where Linux and Windows have the plugins of the user and of the machine. With no
    // WINEPREFIX, the Wine prefix is the one under HOME, and there is none there.
    program.env("HOME", folder).env("LOCALAPPDATA", folder).env("CommonProgramFiles", folder);
    program.env_remove("WINEPREFIX").output().unwrap()
}

/// Saves a project in which a synth plays one note over and over. Its song is one block of
/// that pattern: 16 beats, which is 8 seconds.
fn project(folder: &Path) -> PathBuf {
    project_through(folder, None)
}

/// As `project`, with the synth linked to the output through an effect.
fn project_through(folder: &Path, effect: Option<&'static ModuleTable>) -> PathBuf {
    let config = folder.join("made-with");
    let kinds = noot_modules::MODULES.iter().copied().chain(effect).collect();
    let mut app = App::new(kinds, Box::new(Offline::default()), config, Arc::new(LiveInput::default()));
    let mut to = app.doc().modules[0].id;
    for kind in effect.map(|effect| effect.descriptor.id.as_str()).into_iter().chain(["noot.synth"]) {
        app.run(Action::AddModule { kind: kind.into(), pos: [0.0, 0.0] });
        let Selected::Module(added) = app.view.selected else { panic!("{}", app.status) };
        app.run(Action::AddLink { from: added, to });
        to = added;
    }
    let synth = to;
    app.run(Action::AddPattern(synth));
    app.run(Action::ShowTab(Tab::Pattern));
    app.run(Action::EnterNote(0));
    app.run(Action::AddBlockOn { module: synth, start: 0 });
    let file = folder.join("song.noot");
    app.run(Action::SaveAs(file.clone()));
    app.wait();
    assert_eq!(app.file(), Some(file.as_path()), "{}", app.status);
    file
}

/// The program with no window and no sound card, to make a project with. Its settings are
/// not those that `noottracker` is given.
fn an_app(folder: &Path) -> App {
    let (config, live) = (folder.join("made-with"), Arc::new(LiveInput::default()));
    App::new(noot_modules::MODULES.to_vec(), Box::new(Offline::default()), config, live)
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn version_prints_what_git_calls_the_source_and_the_version_of_the_package_where_there_is_no_git() {
    let printed = text(&noottracker(&folder("version"), &["--version"]).stdout);
    // At a tag this is the tag, as "0.0.1". After it, it is as "0.0.1-3-g1a2b3c4".
    let mut git = Command::new("git");
    git.args(["describe", "--tags", "--always"]).current_dir(env!("CARGO_MANIFEST_DIR"));
    let wanted = match git.output() {
        Ok(said) if said.status.success() => text(&said.stdout).trim().to_string(),
        _ => env!("CARGO_PKG_VERSION").to_string(),
    };
    assert_eq!(printed, format!("noottracker {wanted}\n"));
}

#[test]
fn render_writes_the_song_of_a_project_as_a_stereo_wav_file() {
    let folder = folder("render");
    let (song, wav) = (project(&folder), folder.join("song.wav"));
    let output = noottracker(&folder, &[song.to_str().unwrap(), "--render", wav.to_str().unwrap()]);
    assert!(output.status.success(), "{}", text(&output.stderr));
    assert!(text(&output.stdout).starts_with("Rendered song.wav: 0:"), "{}", text(&output.stdout));

    let mut wav = hound::WavReader::open(&wav).unwrap();
    let spec = wav.spec();
    assert_eq!((spec.channels, spec.sample_rate, spec.bits_per_sample), (2, 48_000, 24));
    let seconds = wav.duration() as f64 / 48_000.0;
    assert!((8.0..16.0).contains(&seconds), "the 8 seconds of the song and the end of its last note: {seconds}");
    let loudest = wav.samples::<i32>().map(Result::unwrap).fold(0, |max, s| max.max(s.abs()));
    assert!(loudest > 1 << 16, "the note is heard: the loudest sample is {loudest} of {}", 1 << 23);
}

#[test]
fn render_with_stems_writes_a_file_for_each_module_that_makes_a_sound() {
    let folder = folder("render-stems");
    let (song, wav) = (project(&folder), folder.join("song.wav"));
    let output = noottracker(&folder, &[song.to_str().unwrap(), "--render", wav.to_str().unwrap(), "--stems"]);
    assert!(text(&output.stdout).starts_with("Rendered 1 file into song stems: 0:"), "{}", text(&output.stderr));
    assert!(folder.join("song stems/Simple synth.wav").exists() && !wav.exists());
}

#[test]
fn the_ending_of_the_name_chooses_the_file_type() {
    let folder = folder("render-types");
    let song = project(&folder);
    for (name, starts_with) in [("song.flac", "fLaC"), ("song.ogg", "OggS")] {
        let file = folder.join(name);
        let output = noottracker(&folder, &[song.to_str().unwrap(), "--render", file.to_str().unwrap()]);
        assert!(output.status.success(), "{}", text(&output.stderr));
        assert_eq!(&std::fs::read(&file).unwrap()[..4], starts_with.as_bytes(), "{name}");
    }
    let output = noottracker(&folder, &[song.to_str().unwrap(), "--render", "song.mp3"]);
    assert_eq!(text(&output.stderr), "noottracker: song.mp3: the name must end in .wav, .flac or .ogg\n");
}

#[test]
fn a_project_with_an_empty_song_is_not_rendered() {
    let folder = folder("render-empty");
    let config = folder.join("made-with");
    let mut app =
        App::new(noot_modules::MODULES.to_vec(), Box::new(Offline::default()), config, Arc::new(LiveInput::default()));
    app.run(Action::SaveAs(folder.join("empty.noot")));
    app.wait();

    let (empty, wav) = (folder.join("empty.noot"), folder.join("empty.wav"));
    let output = noottracker(&folder, &[empty.to_str().unwrap(), "--render", wav.to_str().unwrap()]);
    assert_eq!(text(&output.stderr), format!("noottracker: {} has no song to render\n", empty.display()));
    assert!(!wav.exists());
}

#[test]
fn stems_of_a_song_in_which_no_module_is_heard_are_an_error() {
    let folder = folder("render-no-stems");
    let song = project(&folder);
    // The same song with its synth muted.
    let mut app = an_app(&folder);
    app.run(Action::Open(song.clone()));
    app.wait();
    let synth = app.doc().modules.iter().find(|module| module.kind == "noot.synth").unwrap().id;
    app.run(Action::Toggle(synth, Flag::Mute));
    app.run(Action::Save);
    app.wait();

    let wav = folder.join("song.wav");
    let output = noottracker(&folder, &[song.to_str().unwrap(), "--render", wav.to_str().unwrap(), "--stems"]);
    assert_eq!(text(&output.stderr), "noottracker: No module that makes a sound is heard: there are no stems\n");
    assert!(!output.status.success() && !folder.join("song stems").exists());
}

#[test]
fn a_sound_file_of_the_project_that_has_gone_is_named_and_the_rest_is_rendered() {
    let folder = folder("render-gone");
    let song = project(&folder);
    // The same song with a long file player, whose file is then taken away.
    let take = folder.join("take.wav");
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 48_000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(&take, spec).unwrap();
    (0..4800).for_each(|_| writer.write_sample(1000i16).unwrap());
    writer.finalize().unwrap();
    let mut app = an_app(&folder);
    app.run(Action::Open(song.clone()));
    app.wait();
    app.run(Action::AddModule { kind: "noot.file".into(), pos: [0.0, 0.0] });
    let Selected::Module(player) = app.view.selected else { panic!("{}", app.status) };
    app.run(Action::LoadSample { module: player, slot: 0, path: take.clone() });
    app.wait();
    app.run(Action::Save);
    app.wait();
    std::fs::remove_file(&take).unwrap();

    let wav = folder.join("song.wav");
    let output = noottracker(&folder, &[song.to_str().unwrap(), "--render", wav.to_str().unwrap()]);
    assert_eq!(text(&output.stderr).trim(), "the sample take.wav was not found: the project plays without it");
    assert!(output.status.success() && wav.exists());
}

#[cfg(unix)]
#[test]
fn an_argument_that_is_not_text_is_an_error_with_a_message() {
    use std::os::unix::ffi::OsStrExt;
    let folder = folder("not-text");
    let run = |args: &[&std::ffi::OsStr]| {
        let mut program = Command::new(env!("CARGO_BIN_EXE_noottracker"));
        program.args(args).arg("--config").arg(folder.join("config"));
        program.env("HOME", &folder).env_remove("WINEPREFIX").current_dir(&folder).output().unwrap()
    };
    let (not_text, render, wav) =
        (std::ffi::OsStr::from_bytes(b"caf\xe9.noot"), "--render".as_ref(), "never.wav".as_ref());
    // The name of a project is a path, and a path need not be text.
    let output = run(&[not_text, render, wav]);
    assert_eq!(output.status.code(), Some(1), "{}", text(&output.stderr));
    assert!(text(&output.stderr).starts_with("noottracker: caf"), "{}", text(&output.stderr));
    assert!(text(&output.stderr).contains("was not opened"), "{}", text(&output.stderr));
    // A number is text.
    let output = run(&["--seconds".as_ref(), not_text]);
    assert_eq!(text(&output.stderr), "noottracker: --seconds: its value is not text\n");
}

#[test]
fn a_project_that_cannot_be_opened_is_an_error_that_names_it() {
    let folder = folder("missing");
    let output = noottracker(&folder, &["nowhere.noot", "--render", "never-written.wav"]);
    assert!(!output.status.success());
    assert!(text(&output.stderr).starts_with("noottracker: nowhere.noot was not opened"), "{}", text(&output.stderr));
    assert!(!Path::new("never-written.wav").exists());
}

#[test]
fn render_needs_a_project() {
    let output = noottracker(&folder("render-needs"), &["--render", "never-written.wav"]);
    assert_eq!(text(&output.stderr), "noottracker: --render needs a project\n");
}

#[test]
fn help_lists_the_options() {
    let output = noottracker(&folder("help"), &["--help"]);
    assert!(output.status.success());
    assert!(text(&output.stdout).contains("--render FILE"));
}

#[test]
fn an_unknown_option_is_refused_with_the_usage() {
    let output = noottracker(&folder("unknown"), &["--loud"]);
    assert!(!output.status.success());
    let message = text(&output.stderr);
    assert!(message.starts_with("noottracker: unknown option --loud"), "{message}");
    assert!(message.contains("--list-devices"));
}

#[test]
fn a_second_project_on_the_command_line_is_refused() {
    let output = noottracker(&folder("two"), &["one.noot", "two.noot"]);
    assert_eq!(text(&output.stderr), "noottracker: one project at a time: two.noot is one too many\n");
}

// ---- The modules folder

/// The module file of this crate, which cargo builds before this test: the newest of those in
/// the folders it has built the crate in.
fn module_file(name: &str) -> PathBuf {
    let test_program = std::env::current_exe().unwrap();
    let builds = test_program.ancestors().nth(4).unwrap().join(name);
    let file = format!("out/{DLL_PREFIX}{}{DLL_SUFFIX}", name.replace('-', "_"));
    let built = std::fs::read_dir(builds).unwrap().map(|build| build.unwrap().path().join(&file));
    built.filter(|file| file.exists()).max_by_key(|file| file.metadata().unwrap().modified().unwrap()).unwrap()
}

/// The name of a module file on this system: `a-sine.so` on Linux.
fn module(name: &str) -> String {
    format!("{name}{DLL_SUFFIX}")
}

/// A library that does this as soon as it is loaded, as a badly written module file may.
fn library(file: &Path, when_loaded: &str) {
    let source = file.with_extension("c");
    let code =
        format!("#include <unistd.h>\n__attribute__((constructor)) static void start(void) {{ {when_loaded} }}\n");
    std::fs::write(&source, code).unwrap();
    assert!(Command::new("cc").arg("-shared").arg("-o").arg(file).arg(&source).status().unwrap().success());
}

#[test]
fn the_files_of_the_modules_folder_are_listed_and_one_that_crashes_harms_nothing_but_itself() {
    let folder = folder("modules");
    let modules = folder.join("config/modules");
    std::fs::create_dir_all(&modules).unwrap();
    std::fs::copy(module_file("noot-sine"), modules.join(module("a-sine"))).unwrap();
    library(&modules.join(module("b-crashes")), "*(volatile int *)0 = 1;");
    library(&modules.join(module("c-hangs")), "sleep(60);");
    std::fs::write(modules.join(module("d-text")), "not a library").unwrap();
    std::fs::write(modules.join("e-notes.txt"), "not for the program").unwrap();

    let output = noottracker(&folder, &["--list-modules"]);
    assert!(output.status.success(), "{}", text(&output.stderr));
    let listed = text(&output.stdout);
    let about = |name: &str| listed.lines().skip_while(|line| !line.ends_with(name)).nth(1).unwrap_or_default().trim();
    assert_eq!(about(&module("a-sine")), "Sine");
    assert_eq!(about(&module("b-crashes")), "not used: it crashes when it is loaded");
    assert_eq!(about(&module("c-hangs")), "not used: it did not load in 5 seconds");
    assert!(about(&module("d-text")).starts_with("not used: not a module file:"), "{listed}");
    assert!(!listed.contains("e-notes"));

    // The program itself still works.
    let (song, wav) = (project(&folder), folder.join("song.wav"));
    let output = noottracker(&folder, &[song.to_str().unwrap(), "--render", wav.to_str().unwrap()]);
    assert!(output.status.success(), "{}", text(&output.stderr));
}

#[test]
fn a_project_with_a_module_from_the_folder_is_opened_and_rendered_and_plays_without_the_module_if_it_has_gone() {
    let folder = folder("with-module");
    let modules = folder.join("config/modules");
    std::fs::create_dir_all(&modules).unwrap();
    let song = project_through(&folder, Some(table::<noot_tremolo::Tremolo>()));
    let render = |name: &str| {
        let wav = folder.join(name);
        let output = noottracker(&folder, &[song.to_str().unwrap(), "--render", wav.to_str().unwrap()]);
        assert!(output.status.success(), "{}", text(&output.stderr));
        let samples = hound::WavReader::open(&wav).unwrap().into_samples::<i32>();
        (samples.map(Result::unwrap).any(|sample| sample != 0), text(&output.stderr))
    };
    // The synth is heard through the tremolo alone.
    let missing = "there is no module of the kind example.tremolo: the project plays without it";
    let (heard, said) = render("without.wav");
    assert!(!heard && said.trim() == missing, "{said}");

    std::fs::copy(module_file("noot-tremolo"), modules.join(module("tremolo"))).unwrap();
    let (heard, said) = render("with.wav");
    assert!(heard && said.is_empty(), "{said}");
}

#[test]
fn there_need_not_be_a_modules_folder() {
    let output = noottracker(&folder("no-modules"), &["--list-modules"]);
    assert!(output.status.success() && output.stdout.is_empty(), "{}", text(&output.stderr));
}

/// What `--list-plugins` says about a file: the lines under its name.
#[cfg(target_os = "linux")]
fn about<'a>(listed: &'a str, name: &str) -> Vec<&'a str> {
    let after = listed.lines().skip_while(|line| !line.ends_with(name)).skip(1);
    after.take_while(|line| line.starts_with(' ')).map(str::trim).collect()
}

#[cfg(target_os = "linux")]
#[test]
fn plugins_are_listed_and_one_that_crashes_is_not_tried_again_until_its_file_changes() {
    let folder = folder("plugins");
    let plugins = folder.join("plugins");
    noot_test_plugin::copy_to(&plugins);
    // It leaves a mark each time that it is loaded, and then it crashes.
    let mark = folder.join("was tried");
    let leaves_a_mark = format!("symlink(\"x\", \"{}\");", mark.display());
    library(&plugins.join("bad.clap"), &(leaves_a_mark + " *(volatile int *)0 = 1;"));
    std::fs::write(plugins.join("text.clap"), "not a library").unwrap();

    let list = || text(&noottracker(&folder, &["--list-plugins"]).stdout);
    let listed = list();
    assert_eq!(about(&listed, "test.clap"), ["Test sine - Noot tests", "Test gain - Noot tests"], "{listed}");
    assert_eq!(about(&listed, "bad.clap"), ["not used: it crashes when it is loaded"]);
    assert!(about(&listed, "text.clap")[0].starts_with("not used: "), "{listed}");

    std::fs::remove_file(&mark).expect("it was tried");
    assert_eq!(list(), listed);
    assert!(std::fs::symlink_metadata(&mark).is_err(), "it was tried again");
}

#[cfg(target_os = "linux")]
#[test]
fn a_project_with_a_plugin_is_rendered_with_it_and_names_it_if_it_has_gone() {
    let folder = folder("with-plugin");
    let file = noot_test_plugin::copy_to(&folder.join("found"));
    let about =
        noot_plugins::scan::look(&[folder.join("found")], &folder.join("cache"), false, &noot_plugins::scan::describe);
    let gain = about[0].modules().find(|module| module.descriptor.id.as_str() == "clap:test.gain").unwrap();
    let song = project_through(&folder, Some(gain));
    let render = |name: &str| {
        let wav = folder.join(name);
        let output = noottracker(&folder, &[song.to_str().unwrap(), "--render", wav.to_str().unwrap()]);
        assert!(output.status.success(), "{}", text(&output.stderr));
        let samples = hound::WavReader::open(&wav).unwrap().into_samples::<i32>();
        (samples.map(Result::unwrap).any(|sample| sample != 0), text(&output.stderr))
    };
    let (heard, said) = render("without.wav");
    assert!(!heard && said.contains("clap:test.gain"), "{said}");

    std::fs::create_dir(folder.join("plugins")).unwrap();
    std::fs::copy(file, folder.join("plugins/test.clap")).unwrap();
    let (heard, said) = render("with.wav");
    assert!(heard && said.is_empty(), "{said}");

    // It sounds the same in a process of its own, which is another run of this program.
    let settings = folder.join("config/settings.json");
    std::fs::write(settings, r#"{ "apart_plugins": ["clap:test.gain"] }"#).unwrap();
    let (_, said) = render("apart.wav");
    assert!(said.is_empty(), "{said}");
    assert!(std::fs::read(folder.join("apart.wav")).unwrap() == std::fs::read(folder.join("with.wav")).unwrap());
}

/// VST3 is the one kind of plugin that the program for Windows hosts too. This test passes
/// there as it does on Linux.
#[cfg(any(target_os = "linux", windows))]
#[test]
fn a_project_with_a_vst3_plugin_is_rendered_with_it() {
    let folder = folder("with-vst3");
    let plugins = folder.join("plugins");
    noot_test_plugin::vst3::copy_to(&plugins);
    let about = noot_plugins::scan::look(&[plugins], &folder.join("cache"), false, &noot_plugins::scan::describe);
    let gain = about[0].modules().find(|module| module.descriptor.name.as_str() == "Test gain").unwrap();
    let song = project_through(&folder, Some(gain));

    let wav = folder.join("with.wav");
    let output = noottracker(&folder, &[song.to_str().unwrap(), "--render", wav.to_str().unwrap()]);
    assert!(output.status.success() && output.stderr.is_empty(), "{}", text(&output.stderr));
    let mut samples = hound::WavReader::open(&wav).unwrap().into_samples::<i32>();
    assert!(samples.any(|sample| sample.unwrap() != 0), "the synth is heard through the plugin");
}
