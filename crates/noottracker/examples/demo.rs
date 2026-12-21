//! Writes a small project to open or to measure with: a kit of three samples, a bass and a
//! lead, each looping a pattern of its own.
//!
//!   cargo run -p noottracker --example demo -- FILE [quiet]
//!
//! With `quiet` the main output is turned right down, for a run that only reads the dropouts.

use noot_app::{Action, App, Cursor, LiveInput, Offline, Selected, Tab};
use std::f32::consts::TAU;
use std::path::Path;
use std::sync::Arc;

const RATE: f32 = 48_000.0;

/// A drum of a kind, as a wav file: a tone that falls from one pitch to another, and noise.
fn drum(path: &Path, seconds: f32, from: f32, to: f32, noise: f32) {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: RATE as u32,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut wav = hound::WavWriter::create(path, spec).unwrap();
    let (frames, mut phase, mut random) = ((seconds * RATE) as usize, 0.0f32, 1u32);
    for i in 0..frames {
        let t = i as f32 / frames as f32;
        phase += (to + (from - to) * (-t * 12.0).exp()) / RATE;
        random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let hiss = (random >> 16) as f32 / 32_768.0 - 1.0;
        let level = (1.0 - t).powi(3);
        let sample = ((TAU * phase).sin() * (1.0 - noise) + hiss * noise) * level;
        wav.write_sample((sample * 28_000.0) as i16).unwrap();
    }
    wav.finalize().unwrap();
}

/// Types notes into the pattern in the editor. Each is (row, track, semitones above the Z key).
fn notes(app: &mut App, notes: &[(u32, usize, u32)]) {
    for (row, track, key) in notes {
        app.run(Action::SetCursor { cursor: Cursor { row: *row, track: *track, part: 0 }, select: false });
        app.run(Action::EnterNote(*key));
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (file, quiet) = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [file] => (Path::new(file).to_owned(), false),
        [file, "quiet"] => (Path::new(file).to_owned(), true),
        _ => return eprintln!("usage: demo FILE [quiet]"),
    };
    let work = std::env::temp_dir().join(format!("noot-demo-{}", std::process::id()));
    std::fs::create_dir_all(&work).unwrap();
    let live = Arc::new(LiveInput::default());
    let mut app = App::new(noot_modules::MODULES.to_vec(), Box::new(Offline::default()), work.join("config"), live);
    let out = app.doc().modules[0].id;
    let add = |app: &mut App, kind: &str, name: &str, at: [f32; 2]| {
        app.run(Action::AddModule { kind: kind.into(), pos: at });
        let Selected::Module(id) = app.view.selected else { panic!("{}", app.status) };
        app.run(Action::RenameModule { id, name: name.into() });
        app.run(Action::AddLink { from: id, to: out });
        app.run(Action::AddPattern(id));
        id
    };
    app.run(Action::ShowTab(Tab::Pattern));

    let kit = add(&mut app, "noot.sampler", "Kit", [120.0, 40.0]);
    for (slot, (name, seconds, from, to, noise)) in
        [("kick", 0.25, 160.0, 45.0, 0.02), ("snare", 0.18, 240.0, 180.0, 0.7), ("hat", 0.05, 8000.0, 8000.0, 1.0)]
            .into_iter()
            .enumerate()
    {
        let path = work.join(format!("{name}.wav"));
        drum(&path, seconds, from, to, noise);
        app.run(Action::LoadSample { module: kit, slot, path });
    }
    app.wait();
    app.run(Action::SetRows(16));
    // A kit plays the sample of slot 1 for C, slot 2 for C sharp and so on.
    let kicks = [0, 6, 8].map(|row| (row, 0, 0));
    let snares = [4, 12].map(|row| (row, 1, 1));
    let hats: Vec<_> = (0..16).step_by(2).map(|row| (row, 2, 2)).collect();
    notes(&mut app, &[&kicks[..], &snares[..], &hats[..]].concat());

    add(&mut app, "noot.synth", "Bass", [120.0, 220.0]);
    app.run(Action::ChangeOctave(-2));
    app.run(Action::SetRows(32));
    notes(&mut app, &[(0, 0, 9), (6, 0, 9), (8, 0, 5), (14, 0, 5), (16, 0, 0), (22, 0, 0), (24, 0, 7), (30, 0, 7)]);

    add(&mut app, "noot.synth", "Lead", [120.0, 400.0]);
    app.run(Action::ChangeOctave(2));
    app.run(Action::SetRows(64));
    let chords = [[9, 12, 16], [5, 9, 12], [0, 4, 7], [7, 11, 14]];
    let lead: Vec<_> = (0..32).map(|i| (i * 2, 0, chords[(i / 8) as usize][[0, 1, 2, 1][(i % 4) as usize]])).collect();
    notes(&mut app, &lead);

    // Five voices at once would go over full level with the main output wide open.
    let level = if quiet { -60.0 } else { -6.0 };
    app.run(Action::SetParam { module: out, param: 0, value: level, done: true });
    app.run(Action::SaveAs(file.clone()));
    app.wait();
    let _ = std::fs::remove_dir_all(&work);
    match app.file() {
        Some(saved) => println!("wrote {}", saved.display()),
        None => eprintln!("{} was not written: {}", file.display(), app.status),
    }
}
