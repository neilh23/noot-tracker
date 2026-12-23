mod modules;

use noot_app::{Action, App, LiveInput, MidiPorts, ModuleFile, Offline, Range, RenderOptions, SoundCard};
use noot_module_api::ModuleTable;
use noot_plugins::scan::PluginFile;
use noot_ui::window::{self, WindowSpec};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant};

// Debug builds stop with "memory allocation failed" if the audio callback allocates.
#[cfg(debug_assertions)]
#[global_allocator]
static ALLOC: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

/// What git calls the source that this was built from: see `build.rs`.
const VERSION: &str = env!("NOOT_VERSION");

const USAGE: &str = "\
A modular music studio with a tracker at its heart.

  noottracker [PROJECT] [options]

Opens PROJECT. With none, the start screen offers the projects opened lately and a new one.

  --help           show this and stop
  --version        show the version of the program and stop
  --list-devices   list the sound card outputs and stop
  --list-modules   list the files of the modules folder with their modules, and stop
  --list-plugins   look for plugins, list the files with their plugins, and stop
  --config DIR     where settings are kept (default: noot in the user's configuration folder),
                   with the modules folder in it
  --module FILE    also offer the modules of a drop-in module file
  --seconds S      stop after S seconds
  --no-window      play PROJECT with no window until Enter is pressed, then say how it went
  --render FILE    write the song of PROJECT to a .wav, .flac or .ogg file instead of playing it
  --stems          with --render: a file for each module that makes a sound, or for each group, in a folder
";

#[derive(Default)]
struct Options {
    project: Option<PathBuf>,
    list_devices: bool,
    list_modules: bool,
    /// Not in the help: see `modules`.
    try_module: Option<PathBuf>,
    try_plugin: Option<PathBuf>,
    host_plugin: Option<(PathBuf, String)>,
    list_plugins: bool,
    config: Option<PathBuf>,
    module: Option<PathBuf>,
    seconds: Option<f64>,
    no_window: bool,
    render: Option<PathBuf>,
    stems: bool,
}

fn options() -> Result<Options, String> {
    let mut o = Options::default();
    // The name of a file need not be text, so an argument is taken as the system gives it.
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        let name = arg.to_string_lossy().into_owned();
        let mut value = || args.next().ok_or(format!("{name} needs a value"));
        let text = |value: OsString| value.into_string().map_err(|_| format!("{name}: its value is not text"));
        match name.as_str() {
            "--help" => {
                print!("{USAGE}");
                std::process::exit(0);
            }
            "--version" => {
                println!("noottracker {VERSION}");
                std::process::exit(0);
            }
            "--list-devices" => o.list_devices = true,
            "--list-modules" => o.list_modules = true,
            "--list-plugins" => o.list_plugins = true,
            "--try-module" => o.try_module = Some(value()?.into()),
            "--try-plugin" => o.try_plugin = Some(value()?.into()),
            noot_plugins::bridge::OPTION => o.host_plugin = Some((value()?.into(), text(value()?)?)),
            "--config" => o.config = Some(value()?.into()),
            "--module" => o.module = Some(value()?.into()),
            "--seconds" => {
                let text = text(value()?)?;
                o.seconds = Some(text.parse().map_err(|_| format!("--seconds: {text} is not a number it can use"))?);
            }
            "--no-window" => o.no_window = true,
            "--render" => o.render = Some(value()?.into()),
            "--stems" => o.stems = true,
            _ if name.starts_with("--") => return Err(format!("unknown option {name}\n\n{USAGE}")),
            _ if o.project.is_some() => return Err(format!("one project at a time: {name} is one too many")),
            _ => o.project = Some(arg.into()),
        }
    }
    Ok(o)
}

/// `$XDG_CONFIG_HOME/noot`, or `.config/noot` in the home folder.
fn config_folder() -> PathBuf {
    let var = |name| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    var("XDG_CONFIG_HOME").or(var("HOME").map(|home| home.join(".config"))).unwrap_or_default().join("noot")
}

/// Opens the project and waits for its samples. With no window there is nobody to answer a
/// question, so one is an error.
fn open(app: &mut App, project: &Path) -> Result<(), String> {
    app.run(Action::Open(project.into()));
    app.wait();
    match &app.dialog {
        Some(dialog) => Err(format!("{}: {}", dialog.title, dialog.text)),
        None => {
            for kind in app.missing_kinds() {
                eprintln!("there is no module of the kind {kind}: the project plays without it");
            }
            for sample in app.ready().missing {
                eprintln!("the sample {sample} was not found: the project plays without it");
            }
            Ok(())
        }
    }
}

/// Renders the song as the render dialog would with nothing in it changed, to a file of the
/// type its name ends in, or in stems to a folder named after that file.
fn render(
    kinds: Vec<&'static ModuleTable>,
    config: PathBuf,
    project: &Path,
    to: &Path,
    stems: bool,
) -> Result<(), String> {
    let format =
        noot_app::format_of(to).ok_or(format!("{}: the name must end in .wav, .flac or .ogg", to.display()))?;
    let mut app = App::new(kinds, Box::new(Offline::default()), config, Arc::new(LiveInput::default()));
    open(&mut app, project)?;
    if app.range_seconds(Range::Song).is_none() {
        return Err(format!("{} has no song to render", project.display()));
    }
    app.run(Action::SetRender(Box::new(RenderOptions { format, file: Some(to.into()), stems, ..Default::default() })));
    app.run(Action::Render);
    // Where there is nothing to render, no render starts, and the status says why.
    if app.render_progress().is_none() {
        return Err(app.status.clone());
    }
    app.wait();
    match &app.dialog {
        Some(dialog) => Err(format!("{}: {}", dialog.title, dialog.text)),
        None => {
            println!("{}", app.status);
            Ok(())
        }
    }
}

fn play(kinds: Vec<&'static ModuleTable>, config: PathBuf, project: &Path, seconds: Option<f64>) -> Result<(), String> {
    let mut app = App::new(kinds, Box::new(SoundCard::default()), config, Arc::new(LiveInput::default()));
    if let Some(error) = app.audio_error() {
        return Err(format!("no sound: {error}"));
    }
    open(&mut app, project)?;
    app.run(Action::Play);
    let (stop, stopped) = std::sync::mpsc::channel();
    if seconds.is_none() {
        println!("press Enter to stop");
        std::thread::spawn(move || {
            let _ = std::io::stdin().read_line(&mut String::new());
            let _ = stop.send(());
        });
    }
    let started = Instant::now();
    while stopped.try_recv().is_err() && seconds.is_none_or(|s| started.elapsed().as_secs_f64() < s) {
        app.tick();
        std::thread::sleep(Duration::from_millis(10));
    }

    let (audio, settings, telemetry) = (app.audio_state(), app.settings().audio.clone(), app.telemetry());
    println!("played on {} at {} Hz", audio.device, settings.rate);
    println!("block: {} frames ({:.1} ms)", audio.block, audio.block as f64 * 1000.0 / settings.rate as f64);
    println!("longest block: {:.1}% of its time", audio.load * 100.0);
    println!("dropouts: {}", audio.dropouts);
    println!("real-time priority: {}", if audio.realtime { "yes" } else { "refused by the system" });
    println!("modules turned off: {}", telemetry.modules_failed.load(Relaxed));
    println!("events dropped: {}", telemetry.events_dropped.load(Relaxed));
    Ok(())
}

fn run() -> Result<(), String> {
    let o = options()?;
    if let Some(path) = &o.try_module {
        if let Err(why) = modules::try_out(path) {
            eprintln!("{why}");
            std::process::exit(modules::REFUSED);
        }
        return Ok(());
    }
    if let Some(path) = &o.try_plugin {
        match noot_plugins::scan::describe(path) {
            Ok(written) => print!("{written}"),
            Err(why) => {
                eprintln!("{why}");
                std::process::exit(modules::REFUSED);
            }
        }
        return Ok(());
    }
    if let Some((path, about)) = &o.host_plugin {
        return noot_plugins::bridge::host(path, about);
    }
    if o.list_devices {
        for (id, name) in noot_io::output_devices()? {
            println!("{id}\t{name}");
        }
        return Ok(());
    }
    let config = o.config.unwrap_or_else(config_folder);
    let files = modules::read(&noot_app::modules_folder(&config));
    if o.list_modules {
        for ModuleFile { path, modules } in &files {
            println!("{}", path.display());
            match modules {
                Ok(modules) => modules.iter().for_each(|module| println!("  {}", module.descriptor.name.as_str())),
                Err(why) => println!("  not used: {why}"),
            }
        }
        return Ok(());
    }
    if o.list_plugins {
        for file in modules::plugins(&config, &noot_app::plugin_folders(&config), false) {
            println!("{}", file.path.display());
            match &file.plugins {
                Ok(plugins) if plugins.is_empty() => println!("  no plugins"),
                Ok(plugins) => plugins.iter().for_each(|plugin| println!("  {} - {}", plugin.name, plugin.maker)),
                Err(why) => println!("  not used: {why}"),
            }
        }
        return Ok(());
    }
    let mut built_in = noot_modules::MODULES.to_vec();
    if let Some(path) = &o.module {
        let modules = modules::load(path).map_err(|e| format!("{}: {e}", path.display()))?;
        built_in = noot_app::kinds_with(&[ModuleFile { path: path.clone(), modules: Ok(modules) }], &built_in);
    }
    let mut kinds = noot_app::kinds_with(&files, &built_in);

    if o.render.is_some() || o.no_window {
        let plugins = modules::plugins(&config, &noot_app::plugin_folders(&config), false);
        kinds.extend(plugins.iter().flat_map(PluginFile::modules));
    }
    if let Some(to) = &o.render {
        let project = o.project.as_deref().ok_or("--render needs a project")?;
        return render(kinds, config, project, to, o.stems);
    }
    if o.no_window {
        return play(kinds, config, o.project.as_deref().ok_or("--no-window needs a project")?, o.seconds);
    }

    let live = Arc::new(LiveInput::default());
    let (for_app, project) = (live.clone(), o.project);
    // The application lives on the thread that draws. The note keys reach it from the thread
    // that receives them, through `live`.
    let start = move || {
        let mut app = App::new(kinds, Box::new(SoundCard::default()), config.clone(), for_app);
        app.version = VERSION.into();
        app.set_midi(Box::new(MidiPorts::default()));
        app.set_module_files(built_in, files, Arc::new(modules::read));
        let known = noot_plugins::scan::known(&modules::found_before(&config));
        app.set_plugins(known, Arc::new(move |folders, all| modules::plugins(&config, folders, all)));
        match project {
            Some(project) => app.run(Action::Open(project)),
            None if !app.settings().skip_start => app.run(Action::New),
            None => {}
        }
        app
    };
    let report = window::run(vec![WindowSpec::default()], start, live, o.seconds)?;
    let window = &report.windows[0];
    println!("drawn by {}", report.adapter);
    println!("frames: {}, {:.1} ms each, {:.1} ms at worst", window.frames, window.mean_ms, window.worst_ms);
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("noottracker: {e}");
            ExitCode::FAILURE
        }
    }
}
