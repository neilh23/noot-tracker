//! The checks behind the choice of UI toolkit (ARCHITECTURE section 10), on the real screens.
//!
//!   cargo run --release -p noot-ui --example toolkit-check -- shots DIR    pictures to set beside the mockups
//!   cargo run --release -p noot-ui --example toolkit-check -- time         frame times with no window
//!   cargo run --release -p noot-ui --example toolkit-check -- windows 10   two real windows for 10 seconds
//!   cargo run --release -p noot-ui --example toolkit-check -- fit          the text that does not fit, at a few sizes

use noot_app::{Action, App, Cursor, HelpSize, LiveInput, Offline, Purpose, Selected, Tab};
use noot_core::TICKS_PER_BEAT as BEAT;
use noot_doc::{
    BlockDisplay, Cell, ChangeTo, Document, Edit, Effect, Follow, FollowMode, Id, LinkKind, Note, OwnMapping,
};
use noot_plugins::{About, Format, Setting, scan::PluginFile};
use noot_ui::Screen;
use noot_ui::offscreen::Offscreen;
use noot_ui::window::{self, WindowSpec};
use std::sync::Arc;
use std::time::Duration;

#[path = "../tests/common/fit.rs"]
mod fit;
use fit::misfits;

const SIZE: [u32; 2] = [1920, 1080];

/// Two MIDI inputs for the settings page to list.
struct Keyboards;

impl noot_app::Midi for Keyboards {
    fn inputs(&self) -> Vec<String> {
        vec!["Keys 49".into(), "Pads".into()]
    }

    fn listen(&mut self, _: &[String], _: &Arc<LiveInput>) -> Vec<(String, String)> {
        Vec::new()
    }

    fn outputs(&self) -> Vec<String> {
        vec!["Rack synth".into()]
    }

    fn send_to(&mut self, _: &[String], _: &Arc<LiveInput>) -> Vec<(String, String)> {
        Vec::new()
    }

    fn send_back(&mut self, _: &[String], _: &[[u8; 3]]) {}
}

/// The program with no sound card, and the stand-in for one that runs its engine when asked.
fn app() -> (App, Offline) {
    let config = std::env::temp_dir().join(format!("noot-toolkit-check-{}", std::process::id()));
    let audio = Offline::default();
    let live = Arc::new(LiveInput::default());
    let mut app = App::new(noot_modules::MODULES.to_vec(), Box::new(audio.clone()), config.clone(), live);
    app.keep_bench_files_in(config.join("bench"));
    app.set_midi(Box::new(Keyboards));
    (app, audio)
}

fn add(edit: &mut Edit, kind: &str, name: &str, at: [f32; 2]) -> u64 {
    let d = noot_modules::MODULES.iter().map(|m| m.descriptor).find(|d| d.id.as_str() == kind).unwrap();
    let params = d.params.as_slice().iter().map(|p| p.default).collect();
    let id = edit.add_module(kind, name, params, d.sample_slots as usize, at);
    let knobs = (0..d.params.as_slice().len()).filter(|p| d.params.as_slice()[*p].labels.as_slice().is_empty());
    let small: Vec<usize> = knobs.take(3).collect();
    edit.change_module(id, |m| m.small = small).unwrap();
    id
}

/// Three instruments into the main output, with a pattern for the last and a short song: a
/// project of the size the mockups show.
fn small() -> Document {
    let mut edit = Edit::new(&Document::new("Low Tide"));
    let out = add(&mut edit, "noot.out", "Main out", [1000.0, 180.0]);
    let mut last = 0;
    for (i, (kind, name)) in
        [("noot.sampler", "Drums"), ("noot.synth", "Bass"), ("noot.synth", "Pad")].iter().enumerate()
    {
        last = add(&mut edit, kind, name, [0.0, i as f32 * 200.0]);
        edit.add_link(LinkKind::Audio, (last, 0), (out, 0)).unwrap();
        // Four bars of intro, then verses and a chorus. The bass comes in late.
        let (beat, groove) = (edit.add_pattern(last, "Intro", 64, 4, 4).unwrap(), i as i64 * 16);
        let chorus = edit.add_pattern(last, "Chorus", 64, 4, 4).unwrap();
        edit.add_block(beat, groove * BEAT, (48 - groove) * BEAT).unwrap();
        edit.add_block(chorus, 48 * BEAT, 32 * BEAT).unwrap();
        edit.add_block(beat, 80 * BEAT, 16 * BEAT).unwrap();
    }
    for (bar, name) in [(0, "Intro"), (4, "Verse"), (12, "Chorus"), (20, "Outro")] {
        edit.add_marker(bar * 4 * BEAT, name).unwrap();
    }
    edit.add_change(48 * BEAT, ChangeTo::Tempo(132.0)).unwrap();
    edit.add_change(80 * BEAT, ChangeTo::Signature(3, 4)).unwrap();
    edit.set_loop(Some((16 * BEAT, 48 * BEAT))).unwrap();
    let pattern = edit.add_pattern(last, "Verse", 64, 4, 4).unwrap();
    let chord = [57, 60, 64];
    for (track, step) in chord.iter().enumerate() {
        let cells =
            (0..64).step_by(8).map(|row| (row, Cell { note: Note::On(*step), volume: Some(0x60), ..Cell::default() }));
        edit.set_cells(
            pattern,
            track,
            cells.chain((6..64).step_by(8).map(|row| (row, Cell { note: Note::Off, ..Cell::default() }))).collect(),
        )
        .unwrap();
    }
    edit.change_module(last, |m| m.pattern = Some(pattern)).unwrap();
    edit.finish("").0
}

/// The small project with a VocalNoot called Miku: words in five of its slots, a name
/// that was put right, and a pattern in which each of three tracks sings a slot.
fn with_a_singer() -> Document {
    let mut edit = Edit::new(&small());
    let singer = add(&mut edit, "noot.vocal", "Miku", [520.0, 420.0]);
    let phrase = "He[C4:3]llo[E4:1], my[C4:2] name[G4:2] is[D4:1] [:3]Miku[E4-F4:3]";
    let lines = ["Ooh(Aah)", "La", phrase, "All[E4:2] a[D4:1]round[C4](you)", "/m m/"];
    edit.change_module(singer, |m| m.text = lines.iter().map(|line| line.to_string()).collect()).unwrap();
    // On its box, the knobs a new one has in the program.
    use noot_modules::vocal;
    let on_the_box = vec![vocal::SIZE, vocal::EFFORT, vocal::MORPH, vocal::OVERTONE];
    edit.change_module(singer, |m| m.small = on_the_box).unwrap();
    edit.set_said([("miku".to_string(), "m ee - k oo".to_string())].into()).unwrap();
    let pattern = edit.add_pattern(singer, "Drone", 32, 4, 3).unwrap();
    let note = |step: i32| Cell { note: Note::On(step), ..Cell::default() };
    let slide = |step: i32| Cell { effect: Some(noot_doc::Effect { command: 'G', value: 0 }), ..note(step) };
    let off = Cell { note: Note::Off, ..Cell::default() };
    edit.set_cells(pattern, 0, vec![(0, note(48)), (16, slide(50)), (24, slide(48)), (30, off)]).unwrap();
    edit.set_cells(pattern, 1, vec![(0, note(67)), (2, note(69)), (4, note(72)), (7, off), (28, note(64))]).unwrap();
    // The third track sings the third slot, and then the fourth.
    let words = Cell { effect: Some(noot_doc::Effect { command: 'W', value: 4 }), ..Cell::default() };
    edit.set_cells(pattern, 2, vec![(8, note(60)), (20, words), (22, note(64))]).unwrap();
    edit.change_module(singer, |m| m.pattern = Some(pattern)).unwrap();
    edit.finish("").0
}

/// The small project with three more lanes: a riff in 7/8 over eight bars, congas of three
/// beats that are fitted to four, and a shaker of three beats that starts again at every bar.
fn with_polymeter() -> Document {
    let mut edit = Edit::new(&small());
    let out = small().modules[0].id;
    let note = |step: i32| Cell { note: Note::On(step), ..Cell::default() };
    let riff = add(&mut edit, "noot.synth", "Riff", [520.0, 420.0]);
    let congas = add(&mut edit, "noot.drums", "Congas", [520.0, 560.0]);
    let shaker = add(&mut edit, "noot.drums", "Shaker", [520.0, 700.0]);
    for module in [riff, congas, shaker] {
        edit.add_link(LinkKind::Audio, (module, 0), (out, 0)).unwrap();
    }
    let seven = edit.add_pattern(riff, "Riff", 14, 4, 1).unwrap();
    edit.change_pattern(seven, |p| p.time_signature = (7, 8)).unwrap();
    edit.set_cells(seven, 0, [0, 3, 6, 8, 11].iter().map(|row| (*row, note(57 + (*row as i32 % 5)))).collect())
        .unwrap();
    edit.add_block(seven, 16 * BEAT, 32 * BEAT).unwrap();
    let three = edit.add_pattern(congas, "Conga", 12, 4, 1).unwrap();
    edit.change_pattern(three, |p| p.fit = Some((3, 4))).unwrap();
    edit.set_cells(three, 0, [0, 4, 8, 10].iter().map(|row| (*row, note(48))).collect()).unwrap();
    edit.add_block(three, 16 * BEAT, 32 * BEAT).unwrap();
    let shake = edit.add_pattern(shaker, "Shake", 12, 4, 1).unwrap();
    edit.set_cells(shake, 0, [0, 2, 4, 6, 8, 10].iter().map(|row| (*row, note(54))).collect()).unwrap();
    let block = edit.add_block(shake, 16 * BEAT, 32 * BEAT).unwrap();
    edit.change_block(block, |b| b.restart = 1).unwrap();
    edit.finish("").0
}

/// The small project with a long file player, wired to the output.
fn with_a_long_file_player() -> Document {
    let mut edit = Edit::new(&small());
    let out = small().modules[0].id;
    let player = add(&mut edit, "noot.file", "Vocal take", [520.0, 420.0]);
    edit.add_link(LinkKind::Audio, (player, 0), (out, 0)).unwrap();
    edit.finish("").0
}

/// The small project with a granular synth, wired to the output.
fn with_a_granular_synth() -> Document {
    let mut edit = Edit::new(&small());
    let out = small().modules[0].id;
    let synth = add(&mut edit, "noot.granular", "Cloud", [520.0, 420.0]);
    edit.add_link(LinkKind::Audio, (synth, 0), (out, 0)).unwrap();
    edit.finish("").0
}

/// The small project with a sample recorder that hears the bass and records into the third
/// slot of the drums.
fn with_a_sample_recorder() -> Document {
    let mut edit = Edit::new(&small());
    let (drums, bass) = (small().modules[1].id, small().modules[2].id);
    let recorder = add(&mut edit, "noot.sample_recorder", "Sample recorder", [520.0, 420.0]);
    edit.add_link(LinkKind::Audio, (bass, 0), (recorder, 0)).unwrap();
    edit.change_module(recorder, |m| m.records_into = Some((drums, 2))).unwrap();
    edit.finish("").0
}

/// The small project with a drone that holds two notes, two octaves apart. Its sound wanders
/// on its map, and comes in fast, so that a picture shows its tones.
fn with_a_drone() -> Document {
    use noot_modules::drone;
    let mut edit = Edit::new(&small());
    let out = small().modules[0].id;
    let undertow = add(&mut edit, "noot.drone", "Undertow", [520.0, 420.0]);
    edit.add_link(LinkKind::Audio, (undertow, 0), (out, 0)).unwrap();
    let pattern = edit.add_pattern(undertow, "Deep", 64, 4, 2).unwrap();
    for (track, step) in [36, 60].into_iter().enumerate() {
        edit.set_cells(pattern, track, vec![(0, Cell { note: Note::On(step), ..Cell::default() })]).unwrap();
    }
    let sets = [
        (drone::TENSION, 0.3),
        (drone::LIGHT, 0.55),
        (drone::UNREST, 0.5),
        (drone::REACH, 0.2),
        (drone::CYCLE, 8.0),
        (drone::FADE_IN, 0.5),
    ];
    edit.change_module(undertow, |m| {
        m.pattern = Some(pattern);
        sets.iter().for_each(|(param, value)| m.params[*param] = *value);
    })
    .unwrap();
    edit.finish("").0
}

/// The small project with the drums and the bass through an effects loop: what the loop
/// sends out by its main way goes through an echo and comes back, and its dry sound goes
/// through a filter.
fn with_an_effects_loop() -> Document {
    use noot_modules::effects_loop::{A_B, DRY_RETURN, DRY_SEND, DRY_WET, IN_B, RETURN, SEND};
    let mut edit = Edit::new(&small());
    let [out, drums, bass] = [0, 1, 2].map(|at| small().modules[at].id);
    for link in small().links.iter().filter(|link| link.from == drums || link.from == bass) {
        edit.remove_link(link.id).unwrap();
    }
    let echo = add(&mut edit, "noot.delay", "Echo", [470.0, 480.0]);
    let tone = add(&mut edit, "noot.filter", "Dry tone", [250.0, 480.0]);
    let around = add(&mut edit, "noot.effects_loop", "Dub send", [360.0, 120.0]);
    edit.add_link(LinkKind::Audio, (drums, 0), (around, 0)).unwrap();
    edit.add_link(LinkKind::Audio, (bass, 0), (around, IN_B)).unwrap();
    edit.add_link(LinkKind::Audio, (around, SEND), (echo, 0)).unwrap();
    edit.add_link(LinkKind::Audio, (echo, 0), (around, RETURN)).unwrap();
    edit.add_link(LinkKind::Audio, (around, DRY_SEND), (tone, 0)).unwrap();
    edit.add_link(LinkKind::Audio, (tone, 0), (around, DRY_RETURN)).unwrap();
    edit.add_link(LinkKind::Audio, (around, 0), (out, 0)).unwrap();
    edit.change_module(around, |m| (m.params[A_B], m.params[DRY_WET]) = (0.3, 0.6)).unwrap();
    edit.finish("").0
}

/// The bass through a Feedbacker, with its dot moved towards the feedback.
fn with_a_feedbacker() -> Document {
    use noot_modules::feedbacker::{FEEDBACK, RIDE};
    let mut edit = Edit::new(&small());
    let [out, bass] = [0, 2].map(|at| small().modules[at].id);
    for link in small().links.iter().filter(|link| link.from == bass) {
        edit.remove_link(link.id).unwrap();
    }
    let amp = add(&mut edit, "noot.feedbacker", "Amp feedback", [360.0, 450.0]);
    edit.add_link(LinkKind::Audio, (bass, 0), (amp, 0)).unwrap();
    edit.add_link(LinkKind::Audio, (amp, 0), (out, 0)).unwrap();
    edit.change_module(amp, |m| (m.params[RIDE], m.params[FEEDBACK]) = (0.65, 0.7)).unwrap();
    edit.finish("").0
}

/// The render dialog with stems asked for.
fn stems() -> Action {
    Action::SetRender(Box::new(noot_app::RenderOptions { stems: true, ..Default::default() }))
}

fn freeze() -> Action {
    Action::Freeze(small().modules[2].id)
}

fn with_a_clip_player() -> Document {
    let mut edit = Edit::new(&small());
    let out = small().modules[0].id;
    let player = add(&mut edit, "noot.clip", "Loops", [520.0, 420.0]);
    edit.add_link(LinkKind::Audio, (player, 0), (out, 0)).unwrap();
    edit.finish("").0
}

/// Loads two loops into a clip player: the second lasts as many beats as was said.
fn two_clips(module: u64) -> Vec<Action> {
    let folder = std::env::temp_dir().join(format!("noot-toolkit-check-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 44_100,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut actions = vec![Action::Select(Selected::Module(module))];
    for (slot, (name, seconds)) in [("Dusty break 93", 5.16), ("Rhodes in three", 4.5)].into_iter().enumerate() {
        let path = folder.join(format!("{name}.wav"));
        let mut wav = hound::WavWriter::create(&path, spec).unwrap();
        (0..(seconds * 44_100.0) as usize).for_each(|n| wav.write_sample((n % 200) as i16 * 40).unwrap());
        wav.finalize().unwrap();
        actions.push(Action::LoadSample { module, slot, path });
    }
    let param = noot_module_api::clip::BEATS + 1;
    actions.push(Action::SetParam { module, param, value: 6.0, done: true });
    actions
}

/// Writes a wav file of 40 seconds, phrases with gaps between them, loads it into a long
/// file player, and puts a block for it at bar 5.
fn a_long_file(module: u64) -> Vec<Action> {
    let folder = std::env::temp_dir().join(format!("noot-toolkit-check-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("Vocal take 3.wav");
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 44_100,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut wav = hound::WavWriter::create(&path, spec).unwrap();
    for i in 0..40 * 44_100 {
        let t = i as f32 / 44_100.0;
        // A phrase every four seconds, which swells and dies away, and is louder each time.
        let phrase = (t / 4.0).fract();
        let swell = if phrase < 0.7 { (std::f32::consts::PI * phrase / 0.7).sin().powf(0.6) } else { 0.0 };
        let tone = (std::f32::consts::TAU * 220.0 * t).sin() * (0.6 + 0.4 * (std::f32::consts::TAU * 5.0 * t).sin());
        wav.write_sample((tone * swell * (0.3 + 0.015 * t) * 30_000.0) as i16).unwrap();
    }
    wav.finalize().unwrap();
    vec![
        Action::LoadSample { module, slot: 0, path },
        Action::AddBlockOn { module, start: 16 * BEAT },
        Action::Select(Selected::Module(module)),
    ]
}

/// The small project in A minor with an AutoNoot in it.
fn with_a_voice() -> Document {
    let mut edit = Edit::new(&small());
    let out = small().modules[0].id;
    let voice = add(&mut edit, "noot.vocalnoot", "Verse voice", [520.0, 420.0]);
    edit.add_link(LinkKind::Audio, (voice, 0), (out, 0)).unwrap();
    edit.set_key(Some(noot_music::Key { home: 9, scale: noot_music::scale_named("Minor").unwrap() }), false).unwrap();
    edit.finish("").0
}

/// Writes a wav file of a tune that is sung a little off, with slides and vibrato, and loads it.
fn a_tune(module: u64) -> Vec<Action> {
    let folder = std::env::temp_dir().join(format!("noot-toolkit-check-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("Verse, take 2.wav");
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 44_100,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut wav = hound::WavWriter::create(&path, spec).unwrap();
    // Where each note starts and ends, in seconds, and its pitch.
    let notes =
        [(0.0, 0.48, 57.3), (0.5, 0.97, 59.7), (1.0, 1.95, 64.3), (2.2, 2.7, 62.2), (2.7, 3.2, 60.3), (3.2, 3.9, 56.8)];
    let mut turn = 0.0f32;
    for i in 0..4 * 44_100 {
        let t = i as f32 / 44_100.0;
        let note = notes.iter().find(|(from, to, _)| (*from..*to).contains(&t));
        turn = turn.fract();
        let sung = note.map_or(0.0, |(from, to, pitch)| {
            let (since, left) = (t - from, to - t);
            let wobble = 0.3 * (std::f32::consts::TAU * 5.5 * t).sin() * (since * 3.0).min(1.0);
            turn += 440.0 * 2f32.powf((pitch - 69.0 + wobble - (-since * 25.0).exp()) / 12.0) / 44_100.0;
            let level = (since * 30.0).min(left * 30.0).min(1.0);
            (1..=9).map(|over| (std::f32::consts::TAU * turn * over as f32).sin() / over as f32).sum::<f32>() * level
        });
        wav.write_sample((sung * 9_000.0) as i16).unwrap();
    }
    wav.finalize().unwrap();
    vec![Action::LoadSample { module, slot: 0, path }, Action::Select(Selected::Module(module))]
}

/// The small project in A minor with a chord to the bar, and the last chorus up a tone.
fn with_chords() -> Document {
    let mut edit = Edit::new(&small());
    edit.set_key(Some("A minor".parse().unwrap()), false).unwrap();
    for (bar, name) in
        ["Am", "F", "C", "G", "Am", "F", "C", "E", "F", "G", "Am", "E"].iter().cycle().take(24).enumerate()
    {
        edit.add_chord(bar as i64 * 4 * BEAT, 4 * BEAT, name.parse().unwrap()).unwrap();
    }
    edit.add_key_change(12 * 4 * BEAT, "B minor".parse().unwrap(), true).unwrap();
    edit.finish("").0
}

/// The song with chords, and an automation track that opens the filter of the bass through
/// the verses, holds it open in the chorus, and shuts it again at the end.
fn with_automation() -> Document {
    let mut edit = Edit::new(&with_chords());
    let bass = edit.doc().modules.iter().find(|m| m.name == "Bass").unwrap().id;
    let line = vec![(16 * BEAT, 0.3), (48 * BEAT, 0.85), (80 * BEAT, 0.85), (96 * BEAT, 0.35)];
    edit.add_automation(bass, noot_modules::synth::CUTOFF, line).unwrap();
    edit.finish("").0
}

/// The song with chords, and a line on the pad that was written against A minor and follows
/// them: one note of it is pinned and one has a mapping of its own. It plays in the first
/// eight bars, the last of them under a chord that is outside the key.
fn with_follow() -> Document {
    let mut edit = Edit::new(&with_chords());
    let pad = edit.doc().modules.iter().find(|m| m.name == "Pad").unwrap().id;
    let line = edit.add_pattern(pad, "Top line", 16, 4, 1).unwrap();
    let note = |step: i32, pin: bool| Cell { note: Note::On(step), volume: Some(0x60), pin, ..Cell::default() };
    let cells = [(0, note(76, false)), (4, note(74, false)), (8, note(72, false)), (12, note(69, true))];
    edit.set_cells(line, 0, cells.to_vec()).unwrap();
    let key: noot_music::Key = "A minor".parse().unwrap();
    edit.change_pattern(line, |p| {
        p.follow = Follow {
            mode: FollowMode::Smart,
            reference: Some(("Am".parse().unwrap(), key)),
            own: vec![OwnMapping { under: "G".parse().unwrap(), from: 4, to: 5 }],
            ..Follow::default()
        }
    })
    .unwrap();
    for bar in [0, 4] {
        edit.add_block(line, bar * 4 * BEAT, 16 * BEAT).unwrap();
    }
    edit.finish("").0
}

/// The pad has a pattern called Hook of two bars, a variation of it with a fill at the end,
/// and a block of eight bars that plays the variation every fourth time round.
fn with_variation() -> Document {
    let mut edit = Edit::new(&with_chords());
    let pad = edit.doc().modules.iter().find(|m| m.name == "Pad").unwrap().id;
    let verse = edit.add_pattern(pad, "Hook", 32, 4, 2).unwrap();
    let note = |step: i32, volume: u8| Cell { note: Note::On(step), volume: Some(volume), ..Cell::default() };
    let chords = [(0, 57), (8, 57), (16, 57), (24, 60), (28, 57)].map(|(row, step)| (row, note(step, 0x60)));
    let top = [(0, 76), (3, 74), (4, 72), (6, 69), (16, 76), (19, 74), (20, 72), (24, 67), (29, 74)];
    edit.set_cells(verse, 0, chords.to_vec()).unwrap();
    edit.set_cells(verse, 1, top.map(|(row, step)| (row, note(step, 0x50))).to_vec()).unwrap();
    let fill = edit.add_variation(verse).unwrap();
    // A louder note, another note, a new note, and two notes of the original left out.
    edit.set_cells(fill, 1, vec![(20, note(72, 0x5a)), (24, note(69, 0x50)), (27, note(74, 0x44))]).unwrap();
    edit.set_cells(fill, 0, vec![(28, Cell::default())]).unwrap();
    edit.set_cells(fill, 1, vec![(29, Cell::default())]).unwrap();
    let block = edit.add_block(verse, 0, 32 * BEAT).unwrap();
    edit.change_block(block, |b| b.order[..4].copy_from_slice(&[1, 1, 1, 2])).unwrap();
    edit.add_block(fill, 96 * BEAT, 8 * BEAT).unwrap();
    edit.finish("").0
}

/// The drums and the bass in a group that is kept open and shows a knob of each on the
/// outside, and the pad in a group that is one box.
fn with_groups() -> Document {
    let mut edit = Edit::new(&small());
    let id = |edit: &Edit, name: &str| edit.doc().modules.iter().find(|m| m.name == name).unwrap().id;
    let (drums, bass, pad) = (id(&edit, "Drums"), id(&edit, "Bass"), id(&edit, "Pad"));
    let knob = |module: Id, param: usize| noot_doc::ParamRef { module, param };
    let rhythm = edit.add_group("Rhythm", &[drums, bass]).unwrap();
    let shown = vec![knob(drums, 0), knob(bass, 1)];
    edit.change_group(rhythm, |group| (group.kept_open, group.shown) = (true, shown)).unwrap();
    let space = edit.add_group("Space", &[pad]).unwrap();
    edit.change_group(space, |group| group.shown = vec![knob(pad, 0), knob(pad, 2)]).unwrap();
    edit.finish("").0
}

/// The drums go through a splitter, and two of its copies and the bass into a mixer.
fn with_ports() -> Document {
    let mut edit = Edit::new(&small());
    let id = |edit: &Edit, name: &str| edit.doc().modules.iter().find(|m| m.name == name).unwrap().id;
    let (drums, bass) = (id(&edit, "Drums"), id(&edit, "Bass"));
    let splitter = edit.add_module("noot.splitter", "Splitter", vec![0.0; 4], 0, [300.0, 520.0]);
    let mixer = edit.add_module("noot.mixer", "Mixer", vec![0.0; 5], 0, [620.0, 560.0]);
    let audio = noot_doc::LinkKind::Audio;
    edit.add_link(audio, (drums, 0), (splitter, 0)).unwrap();
    edit.add_link(audio, (splitter, 0), (mixer, 0)).unwrap();
    edit.add_link(audio, (splitter, 2), (mixer, 3)).unwrap();
    edit.add_link(audio, (bass, 0), (mixer, 1)).unwrap();
    edit.finish("").0
}

/// The drums and the bass of the group Rhythm each have a part of a combined pattern called
/// Beat: four rows to the beat for the drums, two for the bass, three for the pad that is
/// put into the group with them.
fn with_group_patterns() -> Document {
    let mut edit = Edit::new(&with_groups());
    let id = |edit: &Edit, name: &str| edit.doc().modules.iter().find(|m| m.name == name).unwrap().id;
    let (drums, bass, pad) = (id(&edit, "Drums"), id(&edit, "Bass"), id(&edit, "Pad"));
    let rhythm = edit.doc().groups[0].id;
    edit.move_to_group(pad, Some(rhythm)).unwrap();
    let hit = |step: i32, volume: u8| Cell { note: Note::On(step), volume: Some(volume), ..Cell::default() };
    let beat = edit.add_pattern(drums, "Beat", 32, 4, 2).unwrap();
    edit.set_cells(beat, 0, (0..32).step_by(4).map(|row| (row, hit(36, 0x70))).collect()).unwrap();
    edit.set_cells(beat, 1, (2..32).step_by(4).map(|row| (row, hit(42, 0x40))).collect()).unwrap();
    let line = edit.add_pattern(bass, "Beat", 16, 2, 1).unwrap();
    edit.set_cells(line, 0, [0, 3, 4, 7, 8, 11, 12, 14].map(|row| (row, hit(33 + row as i32 % 5, 0x60))).to_vec())
        .unwrap();
    let chords = edit.add_pattern(pad, "Beat", 24, 3, 1).unwrap();
    edit.set_cells(chords, 0, [0, 6, 12, 18].map(|row| (row, hit(57 + row as i32 / 6, 0x50))).to_vec()).unwrap();
    edit.finish("").0
}

/// The drums have a pattern called Hats in which some hits play only some of the time: by
/// chance, on some of the times round, or while fill is held.
fn with_chances() -> Document {
    let mut edit = Edit::new(&small());
    let drums = edit.doc().modules.iter().find(|m| m.name == "Drums").unwrap().id;
    let hats = edit.add_pattern(drums, "Hats", 16, 4, 2).unwrap();
    let hit = |step: i32, volume: u8| Cell { note: Note::On(step), volume: Some(volume), ..Cell::default() };
    let steady = (0..16).step_by(2).map(|row| (row, hit(42, if row % 4 == 0 { 0x60 } else { 0x38 })));
    edit.set_cells(hats, 0, steady.collect()).unwrap();
    let every = |turn, of| Some(noot_doc::Condition::Every { turn, of });
    let extra = vec![
        (3, Cell { chance: Some(75), ..hit(42, 0x30) }),
        (7, Cell { chance: Some(50), ..hit(42, 0x30) }),
        (9, Cell { condition: Some(noot_doc::Condition::First), ..hit(46, 0x50) }),
        (11, Cell { condition: every(2, 2), ..hit(46, 0x48) }),
        (13, Cell { chance: Some(25), condition: every(3, 4), ..hit(42, 0x40) }),
        (14, Cell { condition: Some(noot_doc::Condition::Fill), ..hit(38, 0x60) }),
        (15, Cell { condition: Some(noot_doc::Condition::Fill), ..hit(38, 0x70) }),
    ];
    edit.set_cells(hats, 1, extra).unwrap();
    edit.finish("").0
}

/// A song in which each lane draws its blocks in another way, with notes for them to draw.
fn with_block_displays() -> Document {
    let mut edit = Edit::new(&Document::new("Low Tide"));
    let out = add(&mut edit, "noot.out", "Main out", [1000.0, 180.0]);
    let note = |step: i32, volume: u8| Cell { note: Note::On(step), volume: Some(volume), ..Cell::default() };
    let off = Cell { note: Note::Off, ..Cell::default() };
    // What each lane plays, a track at a time: (row, cell).
    let drums = vec![
        (0..64).step_by(4).map(|row| (row, note(36, 0x7f))).collect::<Vec<_>>(),
        (4..64).step_by(8).map(|row| (row, note(38, 0x70))).collect(),
        (0..64).step_by(2).map(|row| (row, note(42, if row % 4 == 2 { 0x60 } else { 0x30 }))).collect(),
        vec![(14, note(46, 0x60)), (46, note(46, 0x60)), (62, note(46, 0x50))],
    ];
    let line = [36, 36, 39, 41, 36, 34, 31, 34];
    let bass = vec![(0..8).flat_map(|i| [(i * 8, note(line[i as usize], 0x70)), (i * 8 + 6, off)]).collect::<Vec<_>>()];
    let chords = [[57, 60, 64], [55, 59, 62], [53, 57, 60], [55, 59, 64]];
    let pad: Vec<Vec<(u32, Cell)>> =
        (0..3).map(|voice| (0..4).map(|bar| (bar * 16, note(chords[bar as usize][voice], 0x50))).collect()).collect();
    let riff = [(0, 0x7f), (3, 0x40), (6, 0x70), (8, 0x30), (11, 0x60), (14, 0x7f), (16, 0x50), (19, 0x7f)];
    let lead = vec![
        (0..2)
            .flat_map(|half| riff.map(|(row, volume)| (half * 32 + row, note(72 + (row % 5) as i32, volume))))
            .collect(),
    ];
    let chop = vec![
        (0..64).filter(|row| row % 16 < 6 || row % 16 == 10 || *row > 52).map(|row| (row, note(60, 0x60))).collect(),
    ];
    let keys = vec![vec![(0, note(60, 0x60)), (32, note(64, 0x60))]];
    let lanes = [
        ("noot.drums", "Drums", Some(BlockDisplay::Hits), drums),
        ("noot.synth", "Bass", Some(BlockDisplay::Contour), bass),
        ("noot.synth", "Pad", Some(BlockDisplay::Roll), pad),
        ("noot.synth", "Lead", Some(BlockDisplay::Rhythm), lead),
        ("noot.sampler", "Break", Some(BlockDisplay::Activity), chop),
        ("noot.synth", "Keys", None, keys),
    ];
    for (i, (kind, name, display, tracks)) in lanes.into_iter().enumerate() {
        let module = add(&mut edit, kind, name, [(i / 3) as f32 * 220.0, (i % 3) as f32 * 200.0]);
        edit.add_link(LinkKind::Audio, (module, 0), (out, 0)).unwrap();
        let pattern = edit.add_pattern(module, &format!("{name} 1"), 64, 4, 4).unwrap();
        for (track, cells) in tracks.into_iter().enumerate() {
            edit.set_cells(pattern, track, cells).unwrap();
        }
        // The pattern twice through, a gap, and once more.
        edit.add_block(pattern, 0, 32 * BEAT).unwrap();
        edit.add_block(pattern, 40 * BEAT, 16 * BEAT).unwrap();
        edit.set_lane_display(module, display).unwrap();
    }
    edit.finish("").0
}

/// The small project with the pad played through a delay, whose time is held in beats, and
/// then a reverb.
fn with_effects() -> Document {
    let doc = small();
    let (pad, out) = (doc.modules[3].id, doc.modules[0].id);
    let mut edit = Edit::new(&doc);
    let delay = add(&mut edit, "noot.delay", "Delay", [330.0, 420.0]);
    let reverb = add(&mut edit, "noot.reverb", "Reverb", [660.0, 420.0]);
    for (from, to) in [(pad, delay), (delay, reverb), (reverb, out)] {
        edit.add_link(LinkKind::Audio, (from, 0), (to, 0)).unwrap();
    }
    let hold = |m: &mut noot_doc::Module| {
        m.beats.insert(0, 0.75);
    };
    edit.change_module(delay, hold).unwrap();
    edit.finish("").0
}

/// `with_effects`, with an LFO that moves four settings, each by its own amount. The last of
/// them has no knob on its module's box.
fn with_an_lfo() -> Document {
    let doc = with_effects();
    let (pad, delay, reverb) = (doc.modules[3].id, doc.modules[4].id, doc.modules[5].id);
    let mut edit = Edit::new(&doc);
    let lfo = add(&mut edit, "noot.lfo", "LFO 1", [0.0, 640.0]);
    let first_knob = doc.module(pad).unwrap().small[0];
    let moved = [(pad, first_knob, 0.75), (delay, noot_modules::delay::FEEDBACK, 0.5), (reverb, 0, 0.3)];
    for (module, param, multiplier) in moved.into_iter().chain([(delay, noot_modules::delay::MIX, 1.0)]) {
        let link = edit.add_link(LinkKind::Control, (lfo, 0), (module, param)).unwrap();
        let kind = &edit.doc().module(module).unwrap().kind;
        let about = noot_modules::MODULES.iter().map(|m| m.descriptor).find(|d| d.id.as_str() == kind).unwrap();
        let control = noot_doc::Control { multiplier, ..noot_app::whole_range(&about.params.as_slice()[param]) };
        edit.change_link(link, |link| link.control = Some(control)).unwrap();
    }
    edit.finish("").0
}

/// The small project with an equaliser that has its lows cut, a hump in the middle and its
/// highs lifted.
fn with_bands_turned() -> Document {
    use noot_modules::eq;
    let mut edit = Edit::new(&small());
    let equaliser = add(&mut edit, "noot.eq", "Equaliser", [520.0, 420.0]);
    for (param, value) in
        [(eq::LOW, -9.0), (eq::BAND_6, 7.0), (eq::BAND_6_WIDTH, 0.8), (eq::BAND_10, -4.0), (eq::HIGH, 6.0)]
    {
        edit.change_module(equaliser, |module| module.params[param] = value).unwrap();
    }
    edit.finish("").0
}

/// Chooses the controller with this name on the first view.
fn select_controller(doc: &Document, name: &str) -> Vec<Action> {
    let controller = doc.desks[0].controllers.iter().find(|controller| controller.name == name).unwrap();
    vec![Action::Select(Selected::Controller(controller.id))]
}

/// The same in edit layout.
fn layout_of(doc: &Document, name: &str) -> Vec<Action> {
    [select_controller(doc, name), vec![Action::ToggleLayout]].concat()
}

/// `with_effects`, with a view of the controller editor that has one of each controller.
fn with_a_desk() -> Document {
    use noot_doc::{ControllerKind as Kind, Corners, Curve, ParamRef, Position, Way};
    use noot_modules::{delay, reverb, synth};
    let doc = with_effects();
    let ids: Vec<Id> = doc.modules.iter().map(|m| m.id).collect();
    let (out, bass, pad, echo, space) = (ids[0], ids[2], ids[3], ids[4], ids[5]);
    let of = |module, param| ParamRef { module, param };
    let way = |target, from, to| Way { target, from, to, curve: Curve::Linear };
    let levels = [of(bass, synth::VOLUME), of(pad, synth::VOLUME)];
    let (cutoff, feedback, mix) = (of(pad, synth::CUTOFF), of(echo, delay::FEEDBACK), of(space, reverb::MIX));
    let mut edit = Edit::new(&doc);
    edit.set_tagged(vec![levels[0], cutoff, levels[1], feedback, of(echo, delay::MIX), mix]).unwrap();
    let desk = edit.add_desk("Mix");
    let corners = |target, values| Corners { target, values };
    let position = |name: &str, sets: Vec<(ParamRef, f32)>| Position { name: name.into(), sets };
    let controllers = [
        ("Levels", [20.0, 14.0, 300.0, 24.0], Kind::Label),
        ("Bass", [20.0, 44.0, 86.0, 330.0], Kind::Slider(way(levels[0], -60.0, 6.0))),
        ("Pad", [114.0, 44.0, 86.0, 330.0], Kind::Slider(way(levels[1], -60.0, 6.0))),
        ("Main out", [208.0, 44.0, 96.0, 330.0], Kind::Meter(out)),
        ("Pad cutoff", [330.0, 44.0, 112.0, 161.0], Kind::Knob(way(cutoff, 200.0, 8000.0))),
        ("Echo fback", [450.0, 44.0, 112.0, 161.0], Kind::Knob(way(feedback, 0.0, 0.9))),
        ("Fill", [330.0, 213.0, 112.0, 161.0], Kind::Button { way: way(feedback, 0.2, 0.85), toggle: false }),
        ("Wash", [450.0, 213.0, 112.0, 161.0], Kind::Button { way: way(mix, 0.1, 0.8), toggle: true }),
        (
            "Space",
            [590.0, 44.0, 368.0, 330.0],
            Kind::Viewport {
                sets: vec![corners(mix, [0.6, 0.6, 0.05, 0.05]), corners(feedback, [0.0, 0.85, 0.0, 0.85])],
                curves: [Curve::Linear, Curve::Exp],
                at: [0.62, 0.44],
            },
        ),
        (
            "Bass <-> Pad",
            [20.0, 400.0, 420.0, 132.0],
            Kind::CrossFader { ends: [Some(way(levels[0], -60.0, 0.0)), Some(way(levels[1], -60.0, 0.0))], at: 0.36 },
        ),
        (
            "Song section",
            [460.0, 400.0, 300.0, 250.0],
            Kind::Switch {
                positions: vec![
                    position("Verse", vec![(levels[1], -12.0), (feedback, 0.3)]),
                    position("Break", vec![(mix, 0.45)]),
                    position("Chorus", vec![(levels[1], 0.0), (feedback, 0.55), (mix, 0.25)]),
                ],
                at: 2,
            },
        ),
    ];
    for (name, [x, y, wide, high], kind) in controllers {
        edit.add_controller(desk, name, [x, y], [wide, high], kind).unwrap();
    }
    // Two scenes: one that is gone to at once, and one that fades.
    let placed = |c: &&noot_doc::Controller| c.kind.place().is_some() || !c.kind.targets().is_empty();
    let on_the_desk = edit.doc().desks[0].controllers.iter().filter(placed);
    let places: Vec<(Id, [f32; 2])> = on_the_desk.map(|c| (c.id, [0.5, 0.5])).collect();
    for (name, down, fade) in [("Verse", 400.0, 0.0), ("Drop", 490.0, 2.0)] {
        let scene = Kind::Scene { places: places.clone(), fade };
        edit.add_controller(desk, name, [780.0, down], [112.0, 80.0], scene).unwrap();
    }
    // Controls of MIDI hardware were learned for the two faders and for each way of the viewport.
    let learned = |name: &str, axis, control| {
        let id = edit.doc().desks[0].controllers.iter().find(|c| c.name == name).unwrap().id;
        noot_doc::MidiLink { channel: 0, control, target: noot_doc::MidiTarget::Controller { id, axis } }
    };
    let links = vec![learned("Bass", 0, 0), learned("Pad", 0, 1), learned("Space", 0, 20), learned("Space", 1, 21)];
    edit.set_midi(links).unwrap();
    edit.add_desk("Build-up");
    edit.finish("").0
}

/// `with_an_lfo`, with a pattern for the LFO that has a line for its depth and one for its
/// cycle, played twice in the song.
fn with_lines() -> Document {
    let doc = with_an_lfo();
    let lfo = doc.modules.last().unwrap().id;
    let mut edit = Edit::new(&doc);
    let sweep = edit.add_pattern(lfo, "Slow sweep", 64, 4, 4).unwrap();
    let depth = [(0, 0.1), (4 * BEAT, 0.3), (8 * BEAT, 0.9), (12 * BEAT, 0.9), (16 * BEAT, 0.2)];
    let cycle = [(0, 0.8), (6 * BEAT, 0.8), (8 * BEAT, 0.35), (14 * BEAT, 0.5)];
    edit.change_pattern(sweep, |p| {
        p.lines.push(noot_doc::Line { param: noot_modules::lfo::DEPTH, points: depth.into() });
        p.lines.push(noot_doc::Line { param: noot_modules::lfo::CYCLE, points: cycle.into() });
    })
    .unwrap();
    edit.change_module(lfo, |m| m.pattern = Some(sweep)).unwrap();
    edit.add_block(sweep, 0, 32 * BEAT).unwrap();
    edit.add_block(sweep, 48 * BEAT, 16 * BEAT).unwrap();
    edit.finish("").0
}

/// `with_effects`, with a limiter before the output. A limiter is late, so the rest is lined
/// up with it.
fn with_a_limiter() -> Document {
    let doc = with_effects();
    let (reverb, out) = (doc.modules.last().unwrap().id, doc.modules[0].id);
    let mut edit = Edit::new(&doc);
    let limiter = add(&mut edit, "noot.limiter", "Limiter", [900.0, 420.0]);
    edit.add_link(LinkKind::Audio, (reverb, 0), (limiter, 0)).unwrap();
    edit.add_link(LinkKind::Audio, (limiter, 0), (out, 0)).unwrap();
    edit.finish("").0
}

/// `with_effects`, with every option of a link in use on one link or another.
fn with_link_options() -> Document {
    let doc = with_effects();
    let links: Vec<u64> = doc.links.iter().rev().take(3).map(|link| link.id).collect();
    let mut edit = Edit::new(&doc);
    let squeezed = |link: &mut noot_doc::Link| {
        link.pan = -0.3;
        link.gate = Some(noot_doc::Gate { level: -40.0, release: 100.0 });
        link.dynamics = Some(noot_doc::Dynamics::Compressor { threshold: -18.0, ratio: 4.0, makeup: 0.0 });
    };
    edit.change_link(links[0], squeezed).unwrap();
    edit.change_link(links[1], |link| link.muted = true).unwrap();
    edit.change_link(links[2], |link| link.dynamics = Some(noot_doc::Dynamics::Limiter { ceiling: -1.0 })).unwrap();
    edit.finish("").0
}

/// `small`, with a MIDI out module that is played the notes of the bass along a note link.
fn with_a_note_link() -> Document {
    let doc = small();
    let bass = doc.modules.iter().find(|module| module.name == "Bass").unwrap().id;
    let mut edit = Edit::new(&doc);
    let rack = add(&mut edit, "noot.midi_out", "Rack synth", [420.0, 330.0]);
    edit.add_link(LinkKind::Note, (bass, 0), (rack, 0)).unwrap();
    edit.finish("").0
}

/// `small`, with the pad sent through a gate that the drums open: they are linked to its key input.
fn with_a_keyed_gate() -> Document {
    let doc = small();
    let id = |name: &str| doc.modules.iter().find(|module| module.name == name).unwrap().id;
    let mut edit = Edit::new(&doc);
    let gate = add(&mut edit, "noot.gate", "Chop", [420.0, 330.0]);
    edit.add_link(LinkKind::Audio, (id("Pad"), 0), (gate, 0)).unwrap();
    edit.add_link(LinkKind::Audio, (gate, 0), (id("Main out"), 0)).unwrap();
    edit.add_link(LinkKind::Audio, (id("Drums"), 0), (gate, 1)).unwrap();
    edit.finish("").0
}

/// The largest project the requirements ask to stay smooth: 300 modules, and a pattern of
/// twelve tracks with every cell filled.
fn big() -> Document {
    let mut edit = Edit::new(&Document::new("Big"));
    let mut first = 0;
    for row in 0..15 {
        let out = add(&mut edit, "noot.out", &format!("Bus {}", row + 1), [19.0 * 230.0, row as f32 * 150.0]);
        for column in 0..19 {
            let name = format!("Module {}", row * 19 + column + 1);
            let synth = add(&mut edit, "noot.synth", &name, [column as f32 * 230.0, row as f32 * 150.0]);
            edit.add_link(LinkKind::Audio, (synth, 0), (out, 0)).unwrap();
            first = if first == 0 { synth } else { first };
        }
    }
    let pattern = edit.add_pattern(first, "Full", 256, 4, 12).unwrap();
    for track in 0..12 {
        let cell = |row: u32| Cell {
            note: Note::On(48 + ((row as usize * 5 + track * 7) % 24) as i32),
            volume: Some(((row * 7 + track as u32 * 13) % 128) as u8),
            effect: Some(Effect { command: 'Q', value: (row * 5) as u8 }),
            ..Cell::default()
        };
        edit.set_cells(pattern, track, (0..256).map(|row| (row, cell(row))).collect()).unwrap();
    }
    edit.change_module(first, |m| m.pattern = Some(pattern)).unwrap();
    edit.finish("").0
}

/// The same, with moves recorded on the view: the two faders and the cutoff of the pad.
fn with_moves() -> Document {
    let doc = with_a_desk();
    let view = doc.desks[0].clone();
    let controller = |name: &str| view.controllers.iter().find(|c| c.name == name).unwrap().id;
    // A move on every row from one place to another.
    let ramp = |rows: std::ops::Range<i32>, from: i32, to: i32| {
        let cell = |row: i32| (row as u32, (from + (to - from) * (row - rows.start) / rows.len() as i32) as u8);
        rows.clone().map(cell).collect::<std::collections::BTreeMap<u32, u8>>()
    };
    let column = |name: &str, cells| noot_doc::ParamColumn { module: controller(name), param: 0, cells };
    let columns = vec![
        column("Bass", ramp(0..64, 40, 220)),
        column("Pad", ramp(32..128, 200, 60)),
        column("Pad cutoff", ramp(16..112, 0, 255)),
        column("Echo fback", [(0, 0x20), (48, 0xC0), (96, 0x50)].into_iter().collect()),
    ];
    let mut edit = Edit::new(&doc);
    let pattern = edit.add_pattern(view.id, "Moves 1", 128, 16, 0).unwrap();
    edit.change_pattern(pattern, |pattern| (pattern.columns, pattern.swing) = (columns, Some(0))).unwrap();
    edit.add_block(pattern, 0, 8 * BEAT).unwrap();
    edit.add_block(pattern, 16 * BEAT, 8 * BEAT).unwrap();
    edit.finish("").0
}

/// The keys split between the bass and the pad, with the second half of them layered.
fn with_a_split() -> Document {
    let mut edit = Edit::new(&small());
    let of = |edit: &Edit, name: &str| edit.doc().modules.iter().find(|m| m.name == name).unwrap().id;
    let (bass, pad) = (of(&edit, "Bass"), of(&edit, "Pad"));
    let zones = [(bass, 0, 59, 12), (pad, 60, 127, 0)];
    let zone = |(plays, low, high, up)| noot_doc::KeyZone { plays, low, high, up };
    edit.set_keyboard(zones.map(zone).to_vec()).unwrap();
    edit.finish("").0
}

/// The project with a view, its moves and a variation, and four scenes made of them.
fn with_scenes() -> Document {
    let mut edit = Edit::new(&with_moves());
    let of = |edit: &Edit, name: &str| edit.doc().modules.iter().find(|m| m.name == name).unwrap().id;
    let first = |edit: &Edit, part: u64| edit.doc().first_pattern(part).unwrap();
    let (drums, bass, pad) = (of(&edit, "Drums"), of(&edit, "Bass"), of(&edit, "Pad"));
    for (n, (part, every, colour)) in
        [(drums, 4, 0xc8683a), (bass, 6, 0x3f7fc4), (pad, 16, 0x8a5fc0)].into_iter().enumerate()
    {
        let notes = |row: u32| Cell {
            note: Note::On(48 + (row * 5 % 12) as i32),
            volume: Some(127 - row as u8 % 64),
            ..Cell::default()
        };
        let cells = (0..64).step_by(every).map(|row| (row, notes(row))).collect();
        edit.set_cells(first(&edit, part), 0, cells).unwrap();
        edit.change_module(part, |module| module.colour = colour).unwrap();
        let name = ["Beat", "Bass riff", "Pad wash"][n];
        edit.change_pattern(first(&edit, part), |pattern| pattern.name = name.into()).unwrap();
    }
    let view = edit.doc().desks[0].id;
    let fill = edit.add_variation(first(&edit, drums)).unwrap();
    edit.set_cells(fill, 0, vec![(14, Cell { note: Note::On(60), ..Cell::default() })]).unwrap();
    let rows: [(&str, &[u64], Option<u64>); 4] = [
        ("Intro", &[pad], None),
        ("Groove", &[drums, bass, pad, view], None),
        ("Lift", &[bass, pad], Some(fill)),
        ("Outro", &[drums], None),
    ];
    for (name, parts, own) in rows {
        let scene = edit.add_scene(name);
        for pattern in parts.iter().map(|part| first(&edit, *part)).chain(own).collect::<Vec<_>>() {
            let follow = (name == "Groove" && edit.doc().pattern(pattern).unwrap().module == drums)
                .then_some(noot_doc::FollowOn { after: 4, to: noot_doc::FollowTo::NextVariation });
            edit.put_in_slot(scene, noot_doc::Slot { pattern, follow }).unwrap();
        }
    }
    let scenes: Vec<u64> = edit.doc().launcher.scenes.iter().map(|scene| scene.id).collect();
    for (n, scene) in scenes.iter().enumerate() {
        let kind = noot_doc::ControllerKind::Launch { scene: *scene, part: (n == 2).then_some(drums) };
        let name = edit.doc().launcher.scenes[n].name.clone();
        edit.add_controller(view, &name, [20.0 + 160.0 * n as f32, 700.0], [148.0, 92.0], kind).unwrap();
    }
    edit.finish("").0
}

/// Starts the second scene, plays on for a while, and has a slot of the third wait.
fn launch(app: &mut App, audio: &Offline) {
    let scenes: Vec<u64> = app.doc().launcher.scenes.iter().map(|scene| scene.id).collect();
    app.run(Action::LaunchScene(scenes[1]));
    for _ in 0..120 {
        audio.render(1024);
        app.tick();
    }
    let lane = app.launch_lanes()[0];
    app.run(Action::Launch { scene: scenes[2], part: lane });
    app.run(Action::ChooseSlot(Some((scenes[1], lane))));
}

fn save_png(path: &std::path::Path, size: [u32; 2], pixels: &[u8]) {
    let file = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
    let mut encoder = png::Encoder::new(file, size[0], size[1]);
    encoder.set_color(png::ColorType::Rgba);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(pixels).unwrap();
}

/// The cases that are drawn: a name, the project, the tab, and what to do first.
fn cases() -> Vec<(&'static str, Document, Tab, Vec<Action>)> {
    let cursor = Action::SetCursor { cursor: Cursor { row: 20, track: 1, part: 0 }, select: false };
    let select_first = |doc: &Document| Action::Select(Selected::Module(doc.modules[2].id));
    let select_last_but_one = |doc: &Document| Action::Select(Selected::Module(doc.modules[doc.modules.len() - 2].id));
    let select_block = |doc: &Document| Action::Select(Selected::Block(doc.lanes[1].blocks[1].id));
    vec![
        ("pattern", small(), Tab::Pattern, vec![cursor.clone()]),
        ("modules", small(), Tab::Modules, vec![select_first(&small())]),
        ("effects", with_effects(), Tab::Modules, vec![select_last_but_one(&with_effects())]),
        (
            "link",
            with_link_options(),
            Tab::Modules,
            vec![Action::Select(Selected::Link(with_link_options().links.last().unwrap().id))],
        ),
        (
            "note-link",
            with_a_note_link(),
            Tab::Modules,
            vec![Action::Select(Selected::Link(with_a_note_link().links.last().unwrap().id))],
        ),
        (
            "key-input",
            with_a_keyed_gate(),
            Tab::Modules,
            vec![Action::Select(Selected::Link(with_a_keyed_gate().links.last().unwrap().id))],
        ),
        ("late", with_a_limiter(), Tab::Modules, vec![]),
        // See `plugin_files`.
        (
            "plugin",
            small(),
            Tab::Modules,
            vec![Action::AddModule { kind: "clap:example.big".into(), pos: [520.0, 420.0] }],
        ),
        (
            "modulators",
            with_an_lfo(),
            Tab::Modules,
            vec![Action::Select(Selected::Link(with_an_lfo().links[with_an_lfo().links.len() - 3].id))],
        ),
        // Both with a few loops recorded: see `record_loops`.
        ("loops-modules", small(), Tab::Modules, loop_station()),
        ("loops-view", small(), Tab::Controllers, loop_station()),
        ("loops-perform", small(), Tab::Controllers, loop_station()),
        // The matrix of the loop station in the panel, with two slots saved: see `save_slots`.
        ("loops-slots", small(), Tab::Modules, loop_station()),
        ("settings", small(), Tab::Settings, vec![Action::SetMidiInput { name: "Keys 49".into(), on: true }]),
        ("song", small(), Tab::Song, vec![select_block(&small()), Action::SetSongCursor(8 * 4 * BEAT)]),
        ("song-nothing-selected", small(), Tab::Song, vec![]),
        ("render", small(), Tab::Song, vec![select_block(&small()), Action::ShowRender]),
        ("stems", small(), Tab::Song, vec![Action::ShowRender, stems()]),
        ("freeze", small(), Tab::Modules, vec![Action::Select(Selected::Module(small().modules[2].id)), freeze()]),
        ("pattern-full", big(), Tab::Pattern, vec![cursor]),
        ("pattern-columns", small(), Tab::Pattern, every_column()),
        ("pattern-letters", small(), Tab::Pattern, letter_columns(&small())),
        ("letters", small(), Tab::Letters, letters_tab(&small())),
        // The menu of a knob, with the letters in it.
        ("knob-letters", small(), Tab::Modules, [vec![select_first(&small())], letter_columns(&small())].concat()),
        // The list of effects, open on the effect of a note.
        (
            "pattern-effects",
            small(),
            Tab::Pattern,
            vec![
                Action::SetCursor { cursor: Cursor { row: 4, track: 1, part: 3 }, select: false },
                Action::ShowEffects(true),
            ],
        ),
        ("lines", with_lines(), Tab::Pattern, vec![Action::SelectPattern(with_lines().patterns.last().unwrap().id)]),
        ("song-lines", with_lines(), Tab::Song, vec![]),
        ("controllers", with_a_desk(), Tab::Controllers, select_controller(&with_a_desk(), "Space")),
        ("controllers-layout", with_a_desk(), Tab::Controllers, layout_of(&with_a_desk(), "Song section")),
        ("controllers-scene", with_a_desk(), Tab::Controllers, select_controller(&with_a_desk(), "Drop")),
        ("performance", with_a_desk(), Tab::Controllers, vec![Action::TogglePerformance]),
        ("controllers-record", with_a_desk(), Tab::Controllers, vec![Action::ToggleRecord]),
        ("song-moves", with_moves(), Tab::Song, vec![]),
        // With scenes that play: see `launch`.
        ("launcher-phones", with_scenes(), Tab::Song, vec![Action::ShowLauncher(true)]),
        ("launcher", with_scenes(), Tab::Song, vec![Action::ShowLauncher(true)]),
        ("launch-buttons", with_scenes(), Tab::Controllers, select_controller(&with_scenes(), "Lift")),
        ("keys-split", with_a_split(), Tab::Modules, vec![]),
        ("clip-player", with_a_clip_player(), Tab::Modules, two_clips(with_a_clip_player().modules.last().unwrap().id)),
        ("launcher-empty", small(), Tab::Song, vec![Action::ShowLauncher(true)]),
        (
            "pattern-moves",
            with_moves(),
            Tab::Pattern,
            vec![Action::SelectPattern(with_moves().patterns.last().unwrap().id)],
        ),
        ("sample", small(), Tab::Sample, a_sample_in_the_editor(small().modules[1].id)),
        (
            "sample-slices",
            small(),
            Tab::Sample,
            [
                a_sample_in_the_editor(small().modules[1].id),
                vec![
                    Action::SliceEvenly(8),
                    Action::SelectSlice { slice: 2, how: noot_app::Pick::Only },
                    Action::SelectSlice { slice: 5, how: noot_app::Pick::Toggle },
                ],
            ]
            .concat(),
        ),
        // A sample with a tempo: the bars on the ruler, the grid, and a selection of a bar.
        ("sample-tempo", small(), Tab::Sample, a_loop_on_the_bench()),
        // The same loop with a grid that follows its beats: each beat has a grip on the ruler.
        (
            "sample-follows",
            small(),
            Tab::Sample,
            [a_loop_on_the_bench(), vec![Action::SetSampleGridSteady(false)]].concat(),
        ),
        // The loop with its hits and its tones as lanes: the hits are heard alone, and both
        // stems are ticked.
        ("sample-stems", small(), Tab::Sample, [a_loop_on_the_bench(), hits_and_tones(), lanes_set()].concat()),
        // The dialog "Stems" over it.
        (
            "sample-stems-dialog",
            small(),
            Tab::Sample,
            [a_loop_on_the_bench(), hits_and_tones(), vec![Action::ShowStems(true)]].concat(),
        ),
        // The dialog asks before it fetches the model: what, from where, and under which licence.
        (
            "sample-stems-model",
            small(),
            Tab::Sample,
            [a_loop_on_the_bench(), vec![Action::ShowStems(true), Action::AskForModel(true)]].concat(),
        ),
        // The dialog on a computer that has Demucs.
        (
            "sample-stems-demucs",
            small(),
            Tab::Sample,
            [a_loop_on_the_bench(), vec![Action::ShowStems(true), Action::SetStemWay(noot_app::StemWay::Demucs)]]
                .concat(),
        ),
        // The dialog on a computer that has Stem Fission, with the question before its first fetch.
        (
            "sample-stems-fission",
            small(),
            Tab::Sample,
            [
                a_loop_on_the_bench(),
                vec![Action::ShowStems(true), Action::SetStemWay(noot_app::StemWay::Fission), Action::MakeStems],
            ]
            .concat(),
        ),
        // A sound through each of the modules that draw it.
        ("visualizers", with_visualizers(), Tab::Modules, vec![]),
        // A sample on the bench of S6.94, with the samples of the modules in the list.
        (
            "sample-bench",
            small(),
            Tab::Sample,
            [a_sample_in_the_editor(small().modules[1].id), on_the_bench()].concat(),
        ),
        // The question that a save asks about a bench sample that is not kept in the project.
        (
            "sample-keep",
            small(),
            Tab::Sample,
            [on_the_bench(), vec![Action::SaveAs(std::env::temp_dir().join("noot-toolkit-check-keep.noot"))]].concat(),
        ),
        // The dialog "Send to slots" of S6.94, for two picked slices.
        (
            "sample-send",
            small(),
            Tab::Sample,
            [
                a_sample_in_the_editor(small().modules[1].id),
                vec![
                    Action::SliceEvenly(8),
                    Action::SelectSlice { slice: 2, how: noot_app::Pick::Only },
                    Action::SelectSlice { slice: 5, how: noot_app::Pick::Toggle },
                    Action::ShowSend(true),
                ],
            ]
            .concat(),
        ),
        // The list opens at its favourites: one turn more is the page of inputs.
        ("add-module", small(), Tab::Modules, vec![Action::TurnAddPage(1), Action::TurnAddPage(1)]),
        ("add-plugin", small(), Tab::Modules, vec![Action::TurnAddPage(1), Action::TurnAddPage(-1)]),
        ("record", small(), Tab::Pattern, vec![Action::Record]),
        ("lfo-new", small(), Tab::Modules, vec![Action::AddModule { kind: "noot.lfo".into(), pos: [520.0, 420.0] }]),
        // The ready-made parts of a full view: the bands of an equaliser as sliders, and a meter.
        // The envelopes of a synth are in "modules", and the wave of an LFO in "lfo-moves".
        (
            "full-view-eq",
            small(),
            Tab::Modules,
            vec![Action::AddModule { kind: "noot.eq".into(), pos: [520.0, 420.0] }],
        ),
        (
            "full-view-compressor",
            small(),
            Tab::Modules,
            vec![Action::AddModule { kind: "noot.compressor".into(), pos: [520.0, 420.0] }],
        ),
        (
            "full-view-multiband",
            small(),
            Tab::Modules,
            vec![Action::AddModule { kind: "noot.multiband".into(), pos: [520.0, 420.0] }],
        ),
        // The effects of S4.17: an equaliser with bands turned, and the full views of the
        // delay with its characters and of the reverb with its types.
        (
            "full-view-eq-turned",
            with_bands_turned(),
            Tab::Modules,
            vec![Action::Select(Selected::Module(
                with_bands_turned().modules.iter().find(|module| module.kind == "noot.eq").unwrap().id,
            ))],
        ),
        (
            "full-view-delay",
            small(),
            Tab::Modules,
            vec![Action::AddModule { kind: "noot.delay".into(), pos: [520.0, 420.0] }],
        ),
        (
            "full-view-reverb",
            small(),
            Tab::Modules,
            vec![Action::AddModule { kind: "noot.reverb".into(), pos: [520.0, 420.0] }],
        ),
        (
            "full-view-ring",
            small(),
            Tab::Modules,
            vec![Action::AddModule { kind: "noot.ring".into(), pos: [520.0, 420.0] }],
        ),
        // The FM synth of S4.22: its arrangement drawn as boxes and arrows.
        (
            "full-view-fm",
            small(),
            Tab::Modules,
            vec![Action::AddModule { kind: "noot.fm".into(), pos: [520.0, 420.0] }],
        ),
        // The small sources of S4.25: the drawbars of the organ as sliders, and the chip synth.
        (
            "full-view-organ",
            small(),
            Tab::Modules,
            vec![Action::AddModule { kind: "noot.organ".into(), pos: [520.0, 420.0] }],
        ),
        // The modulators of S4.12: the shape of an envelope, and the values of a step sequencer.
        (
            "full-view-envelope",
            small(),
            Tab::Modules,
            vec![Action::AddModule { kind: "noot.envelope".into(), pos: [520.0, 420.0] }],
        ),
        (
            "full-view-steps",
            small(),
            Tab::Modules,
            vec![Action::AddModule { kind: "noot.steps".into(), pos: [520.0, 420.0] }],
        ),
        (
            "full-view-chip",
            small(),
            Tab::Modules,
            vec![Action::AddModule { kind: "noot.chip".into(), pos: [520.0, 420.0] }],
        ),
        // The wavetable synth of S4.26: its table drawn, with the shape that is playing lit.
        (
            "full-view-wavetable",
            small(),
            Tab::Modules,
            vec![Action::AddModule { kind: "noot.wavetable".into(), pos: [520.0, 420.0] }],
        ),
        // Polymeter and fit (S4.11): a riff in 7/8 that drifts against the bars, congas that
        // play three against four, and a block that starts its pattern again at every bar.
        // The song is playing.
        (
            "song-polymeter",
            with_polymeter(),
            Tab::Song,
            vec![
                Action::Select(Selected::Block(with_polymeter().lanes[3].blocks[0].id)),
                Action::SetSongCursor(9 * 4 * BEAT + 2 * BEAT),
                // The song plays, so that each block shows how far through its pattern it is.
                Action::PlayFromCursor,
            ],
        ),
        // The long file player of S4.10: the wave of its file in the panel and in its block.
        (
            "full-view-long-file",
            with_a_long_file_player(),
            Tab::Modules,
            a_long_file(with_a_long_file_player().modules.last().unwrap().id),
        ),
        (
            "song-long-file",
            with_a_long_file_player(),
            Tab::Song,
            a_long_file(with_a_long_file_player().modules.last().unwrap().id),
        ),
        // The granular synth of S6.7: its sample, with the place that the pieces come from.
        (
            "full-view-granular",
            with_a_granular_synth(),
            Tab::Modules,
            a_long_file(with_a_granular_synth().modules.last().unwrap().id),
        ),
        // The sample recorder of S6.37: its switch, and the slot it records into.
        (
            "full-view-sample-recorder",
            with_a_sample_recorder(),
            Tab::Modules,
            vec![Action::Select(Selected::Module(with_a_sample_recorder().modules.last().unwrap().id))],
        ),
        // The effects loop of S6.54: its pad, its button, and the links that go round.
        (
            "full-view-effects-loop",
            with_an_effects_loop(),
            Tab::Modules,
            vec![Action::Select(Selected::Module(with_an_effects_loop().modules.last().unwrap().id))],
        ),
        // The Feedbacker of S6.56: its pad, its button and its meter.
        (
            "full-view-feedbacker",
            with_a_feedbacker(),
            Tab::Modules,
            vec![Action::Select(Selected::Module(with_a_feedbacker().modules.last().unwrap().id))],
        ),
        // The Drone of S6.51: its map, its tones as they sound and its ruler of rates.
        (
            "full-view-drone",
            with_a_drone(),
            Tab::Modules,
            vec![
                Action::Select(Selected::Module(with_a_drone().modules.last().unwrap().id)),
                Action::SetSongMode(false),
                Action::Play,
            ],
        ),
        // VocalNoot of S4.23: its slots and their reading, its mouth pad and its overtones.
        (
            "full-view-vocal",
            with_a_singer(),
            Tab::Modules,
            vec![Action::Select(Selected::Module(with_a_singer().modules.last().unwrap().id)), Action::SelectSlot(2)],
        ),
        // A slot of it that is sung one syllable for each note (S4.24).
        (
            "full-view-vocal-by-note",
            with_a_singer(),
            Tab::Modules,
            vec![
                Action::Select(Selected::Module(with_a_singer().modules.last().unwrap().id)),
                Action::SelectSlot(2),
                Action::SingByNote { module: with_a_singer().modules.last().unwrap().id, slot: 2, on: true },
            ],
        ),
        // And its pattern: the slot of each track in its heading, and the Sung column.
        (
            "pattern-vocal",
            with_a_singer(),
            Tab::Pattern,
            vec![Action::SelectPattern(with_a_singer().patterns.last().unwrap().id)],
        ),
        ("add-effect", small(), Tab::Modules, vec![Action::ShowAdd(true), Action::TurnAddPage(2)]),
        (
            "lfo-moves",
            with_an_lfo(),
            Tab::Modules,
            vec![Action::Select(Selected::Module(
                with_an_lfo().modules.iter().find(|module| module.kind == "noot.lfo").unwrap().id,
            ))],
        ),
        (
            "effects",
            small(),
            Tab::Pattern,
            vec![
                Action::SetCursor { cursor: Cursor { row: 4, track: 0, part: 3 }, select: false },
                Action::ShowEffects(true),
            ],
        ),
        ("browser", small(), Tab::Modules, the_browser(small().modules[1].id, small().modules[2].id)),
        ("sample-loader", small(), Tab::Modules, the_loader(small().modules[1].id)),
        ("start", small(), Tab::Modules, vec![Action::New]),
        ("history", small(), Tab::Modules, a_history(small().modules[1].id)),
        ("search", small(), Tab::Modules, vec![Action::ShowSearch(true)]),
        ("module-help", small(), Tab::Modules, vec![Action::ShowHelpPage(Some("noot.synth".into()))]),
        ("block-displays", with_block_displays(), Tab::Song, vec![]),
        (
            "song-chords",
            with_automation(),
            Tab::Song,
            vec![Action::Select(Selected::Chord(with_chords().chords[7].id)), Action::SetSongCursor(7 * 4 * BEAT)],
        ),
        (
            "key-picker",
            with_chords(),
            Tab::Song,
            vec![Action::ShowKeyPicker(noot_app::KeyFor::Change(with_chords().key_changes[0].id))],
        ),
        (
            "chord-editor",
            with_chords(),
            Tab::Song,
            vec![
                Action::ToggleChordEditor,
                Action::LoadCommon(3),
                Action::SaveProgression,
                Action::TypeChord("Fmaj7".into()),
                // The second card is selected: a chord that is clicked goes in its place.
                Action::SelectProgressionChord(Some(1)),
                Action::SetSongCursor(8 * 4 * BEAT),
            ],
        ),
        (
            "as-heard",
            with_follow(),
            Tab::Pattern,
            vec![
                Action::SelectPattern(with_follow().patterns.last().unwrap().id),
                Action::ShowAsHeard(true),
                Action::HearUnder(3 * 4 * BEAT),
            ],
        ),
        (
            "chord-helper",
            with_follow(),
            Tab::Pattern,
            vec![
                Action::SelectPattern(with_follow().patterns.last().unwrap().id),
                Action::ToggleChordHelper,
                Action::HearUnder(4 * BEAT),
                Action::SetCursor { cursor: Cursor { row: 8, track: 0, part: 0 }, select: false },
            ],
        ),
        (
            "follow-blocks",
            with_follow(),
            Tab::Song,
            vec![Action::Select(Selected::Block(with_follow().lanes[2].blocks[1].id))],
        ),
        (
            "variation",
            with_variation(),
            Tab::Pattern,
            vec![
                Action::SelectPattern(with_variation().patterns.last().unwrap().id),
                Action::SetCursor { cursor: Cursor { row: 27, track: 1, part: 0 }, select: false },
            ],
        ),
        (
            "variation-blocks",
            with_variation(),
            Tab::Song,
            vec![Action::Select(Selected::Block(
                with_variation().lanes.iter().flat_map(|lane| &lane.blocks).find(|b| !b.order().is_empty()).unwrap().id,
            ))],
        ),
        (
            "chance",
            with_chances(),
            Tab::Pattern,
            vec![
                Action::SelectPattern(with_chances().patterns.last().unwrap().id),
                Action::SetCursor { cursor: Cursor { row: 11, track: 1, part: 14 }, select: false },
                Action::SetFill(true),
            ],
        ),
        ("groups", with_groups(), Tab::Modules, vec![Action::Select(Selected::Group(with_groups().groups[0].id))]),
        (
            "group-mixer",
            with_groups(),
            Tab::Modules,
            vec![Action::ShowMixer(true), Action::Select(Selected::Group(with_groups().groups[0].id))],
        ),
        ("parts-joined", with_groups(), Tab::Pattern, vec![Action::JoinParts(with_groups().groups[0].id)]),
        (
            "group-as-one",
            with_groups(),
            Tab::Modules,
            vec![
                Action::Select(Selected::Group(with_groups().groups[0].id)),
                Action::AllPlayGroup(with_groups().groups[0].id),
            ],
        ),
        (
            "group-as-one-pattern",
            with_groups(),
            Tab::Pattern,
            vec![Action::AllPlayGroup(with_groups().groups[0].id), Action::AddGroupPattern(with_groups().groups[0].id)],
        ),
        ("group-lane", with_groups(), Tab::Song, vec![]),
        ("voice", with_a_voice(), Tab::Modules, a_tune(with_a_voice().modules.last().unwrap().id)),
        ("voice-notes", with_a_voice(), Tab::Modules, {
            let module = with_a_voice().modules.last().unwrap().id;
            let correct = Action::SetParam { module, param: noot_modules::autonoot::CORRECT, value: 1.0, done: true };
            let up = Action::PutNoteOn { note: 4, pitch: 57.0, done: true };
            let more = [
                correct,
                Action::EditVoice(module),
                up,
                Action::SelectVoiceNote(Some((4, 580.0))),
                Action::SilenceNote(1),
                Action::MoveNoteEnd { note: 3, which: 0, to: 400.0, done: true },
                Action::SelectVoiceNote(Some((2, 300.0))),
                Action::MarkPlace,
                Action::SelectVoiceNote(Some((4, 580.0))),
                Action::MarkPlace,
            ];
            a_tune(module).into_iter().chain(more).collect()
        }),
        ("voice-pattern", with_a_voice(), Tab::Modules, {
            let module = with_a_voice().modules.last().unwrap().id;
            // Its third note is marked, and is sung again in place of the fourth. A second track
            // sings along.
            let start = [
                Action::EditVoice(module),
                Action::SelectVoiceNote(Some((2, 300.0))),
                Action::MarkPlace,
                Action::PatternOfVoice(module),
                Action::ShowTab(Tab::Pattern),
                Action::SetTracks(2),
                Action::SetCursor { cursor: Cursor { row: 18, track: 0, part: 3 }, select: false },
            ];
            let typed = ['P', '0', '2'].map(Action::Type).into_iter().chain([Action::FillFromVoice]);
            let along = [(0, 7), (8, 12), (18, 12)].into_iter().flat_map(|(row, note)| {
                let cursor = Cursor { row, track: 1, part: 0 };
                [Action::SetCursor { cursor, select: false }, Action::EnterNote(note)]
            });
            a_tune(module).into_iter().chain(start).chain(typed).chain(along).collect()
        }),
        ("ports", with_ports(), Tab::Modules, vec![]),
        (
            "group-patterns",
            with_group_patterns(),
            Tab::Pattern,
            vec![
                Action::SelectPattern(with_group_patterns().patterns.iter().rfind(|p| p.tracks.len() == 2).unwrap().id),
                Action::SetCursor { cursor: Cursor { row: 6, track: 1, part: 0 }, select: false },
            ],
        ),
        ("block-preview", with_block_displays(), Tab::Song, vec![]),
        ("help-bigger", small(), Tab::Pattern, vec![Action::SetHelp(HelpSize::Panel)]),
        ("full-screen", small(), Tab::Song, vec![Action::ToggleFullScreen]),
        ("look-regular-125", small(), Tab::Modules, vec![Action::SetHeavierText(true), Action::SetScale(125)]),
        ("modules-300", big(), Tab::Modules, vec![]),
        (
            "mixer",
            with_link_options(),
            Tab::Modules,
            vec![Action::ShowMixer(true), Action::SetSongMode(false), Action::Play],
        ),
    ]
}

/// Some steps with two snapshots among them, the last step undone, and the history screen
/// open on the newer snapshot.
fn a_history(module: u64) -> Vec<Action> {
    vec![
        Action::SetTempo { tempo: 118.0, done: true },
        Action::TakeSnapshot("First arrangement".into()),
        Action::RenameModule { id: module, name: "Lead".into() },
        Action::SetTempo { tempo: 122.0, done: true },
        Action::TakeSnapshot("Rough mix".into()),
        Action::SetTempo { tempo: 124.0, done: true },
        Action::RenameModule { id: module, name: "Lead 2".into() },
        Action::Undo,
        Action::ShowHistory(true),
    ]
}

/// Loads a stereo drum hit into the first slot of a sample player and opens it in the sample
/// editor, with a selection, a loop and slice markers.
/// A longer sound on the bench of the sample editor, cut at its hits.
fn on_the_bench() -> Vec<Action> {
    let folder = std::env::temp_dir().join(format!("noot-toolkit-check-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("Night drive.wav");
    drum_hit(&path, 55.0);
    vec![Action::LoadToBench(path), Action::SliceEvenly(8), Action::SelectSlice { slice: 3, how: noot_app::Pick::Only }]
}

/// A drum loop of four bars at 100 beats a minute on the bench, with its tempo and its beats
/// found, and a bar of it selected.
fn a_loop_on_the_bench() -> Vec<Action> {
    let folder = std::env::temp_dir().join(format!("noot-toolkit-check-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("Break.wav");
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: 44_100,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut wav = hound::WavWriter::create(&path, spec).unwrap();
    let (beat, mut seed) = (26_460, 3u32);
    for i in 0..16 * beat {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let noise = (seed >> 8) as f32 / (1 << 23) as f32 - 1.0;
        // A kick on each beat, a snare on each second beat, and a hat between the beats.
        let since = |every: usize, from: usize| ((i + every - from) % every) as f32 / 44_100.0;
        let kick = (std::f32::consts::TAU * (50.0 + 70.0 * (-30.0 * since(beat, 0)).exp()) * since(beat, 0)).sin()
            * (-9.0 * since(beat, 0)).exp();
        let snare = noise * (-22.0 * since(2 * beat, beat)).exp() * if i >= beat { 0.5 } else { 0.0 };
        let hat = noise * (-90.0 * since(beat, beat / 2)).exp() * if i >= beat / 2 { 0.2 } else { 0.0 };
        // A held chord under it, which changes at each bar.
        let chord = [[110.0, 164.8, 220.0], [98.0, 146.8, 196.0]][(i / (4 * beat)) % 2];
        let pad = chord.iter().map(|hz| (std::f32::consts::TAU * hz * i as f32 / 44_100.0).sin()).sum::<f32>() * 0.07;
        for side in [0.7 * kick + snare + hat + pad, 0.7 * kick + 0.8 * snare + 0.7 * hat + pad] {
            wav.write_sample((side.clamp(-1.0, 1.0) * 28_000.0) as i16).unwrap();
        }
    }
    wav.finalize().unwrap();
    vec![
        Action::LoadToBench(path),
        Action::DetectBeats,
        Action::SliceByGrid { every: 1, bars: true },
        Action::SetSampleSnap(noot_app::SnapTo::Bars),
        Action::SelectInSample { from: 4 * beat + 900, to: 8 * beat - 700 },
    ]
}

/// Makes the two built-in stems of the sample in the editor.
fn hits_and_tones() -> Vec<Action> {
    let way = Action::SetStemWay(noot_app::StemWay::HitsAndTones);
    vec![Action::ShowStems(true), way, Action::SetStemsWhole(true), Action::MakeStems]
}

/// The hits are heard alone, and the two stems are ticked in place of the sample itself.
fn lanes_set() -> Vec<Action> {
    use noot_app::LaneSwitch::{Solo, Tick};
    [(1, Solo), (0, Tick), (1, Tick), (2, Tick)].map(|(lane, switch)| Action::SwitchLane { lane, switch }).to_vec()
}

fn a_sample_in_the_editor(module: u64) -> Vec<Action> {
    let folder = std::env::temp_dir().join(format!("noot-toolkit-check-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("Dusty tom.wav");
    drum_hit(&path, 90.0);
    vec![
        Action::LoadSample { module, slot: 0, path },
        Action::EditSample { module, slot: 0 },
        Action::SelectInSample { from: 9000, to: 18_000 },
        Action::SetSampleLoop(true),
        Action::SliceEvenly(4),
        Action::SelectInSample { from: 3000, to: 6500 },
    ]
}

/// A folder of drum hits, one of them loaded through the file list so that its folder is the
/// one samples are looked for in, a preset saved from the bass, and the browser open.
fn the_browser(drums: u64, bass: u64) -> Vec<Action> {
    let config = std::env::temp_dir().join(format!("noot-toolkit-check-{}", std::process::id()));
    let hits =
        [("Dusty tom.wav", 90.0), ("Kick 808.wav", 45.0), ("toms/Floor tom.wav", 70.0), ("toms/Rack tom.wav", 140.0)];
    std::fs::create_dir_all(config.join("samples/toms")).unwrap();
    // Each look starts without the preset, so that saving it asks nothing.
    let _ = std::fs::remove_file(config.join("presets/noot.synth/Round bass.nootpreset"));
    hits.iter().for_each(|(name, hz)| drum_hit(&config.join("samples").join(name), *hz));
    vec![
        Action::Browse(Purpose::Sample { module: drums, slot: 0 }),
        Action::PickerChoose(config.join("samples/Kick 808.wav")),
        Action::Browse(Purpose::Preset { module: bass }),
        Action::PickerChoose(config.join("presets/noot.synth/Round bass")),
        Action::ShowBrowser(true),
    ]
}

/// The sample loader, open in a folder of drum hits after one of them was loaded. The folder
/// has the same name at each run, because the loader shows its path. The zip file and the
/// tracker file are there by name only: the loader lists each as a folder.
fn the_loader(drums: u64) -> Vec<Action> {
    let folder = std::env::temp_dir().join("noot-pictures").join("Drum hits");
    let hits = [("Dusty tom.wav", 90.0), ("Kick 808.wav", 45.0), ("Rim click.wav", 400.0), ("Snare tight.wav", 180.0)];
    std::fs::create_dir_all(folder.join("toms")).unwrap();
    hits.iter().for_each(|(name, hz)| drum_hit(&folder.join(name), *hz));
    for name in ["Breaks pack.zip", "Night drive.xm"] {
        std::fs::write(folder.join(name), "").unwrap();
    }
    vec![
        Action::Browse(Purpose::Sample { module: drums, slot: 0 }),
        Action::PickerChoose(folder.join("Kick 808.wav")),
        Action::Browse(Purpose::Sample { module: drums, slot: 1 }),
    ]
}

/// With the sample loader open, its folder is a bookmark and one of the drum hits is chosen,
/// so that the right part of the loader is drawn too.
fn choose_in_the_loader(app: &mut App) {
    let Some(folder) = app.picker.as_ref().filter(|picker| picker.loads_a_sample()).map(|p| p.folder.clone()) else {
        return;
    };
    if !app.settings().bookmarks.contains(&folder) {
        app.run(Action::ToggleBookmark);
    }
    app.run(Action::SetPlayWhenChosen(false));
    app.run(Action::LoaderChoose(folder.join("Dusty tom.wav")));
    app.wait();
}

/// With the browser open, one of the drum hits is marked, tagged and chosen, so that the
/// lower part of the panel is drawn too.
fn choose_in_the_browser(app: &mut App) {
    let hit = app.browser.items.iter().find(|item| item.name == "Dusty tom.wav").cloned();
    if let Some(item) = hit.filter(|_| app.browser.shown) {
        app.run(Action::SetFavourite { key: item.key(), on: true });
        app.run(Action::SetTags { key: item.key(), tags: "drum, lo-fi".into() });
        app.run(Action::ChooseItem(Box::new(item)));
        app.wait();
    }
}

/// Writes a stereo drum hit that starts at about this pitch.
fn drum_hit(path: &std::path::Path, hz: f32) {
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: 44_100,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut wav = hound::WavWriter::create(path, spec).unwrap();
    let mut seed = 3u32;
    for i in 0..30_000 {
        let t = i as f32 / 44_100.0;
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let noise = ((seed >> 8) as f32 / (1 << 23) as f32 - 1.0) * (-40.0 * t).exp();
        let tone = (std::f32::consts::TAU * (hz + 60.0 * (-12.0 * t).exp()) * t).sin() * (-5.0 * t).exp();
        for side in [0.8 * tone + 0.3 * noise, 0.7 * tone - 0.3 * noise] {
            wav.write_sample((side * 30_000.0) as i16).unwrap();
        }
    }
    wav.finalize().unwrap();
}

/// Shows the pan, delay and fine-tune columns, and types something into each.
fn every_column() -> Vec<Action> {
    let mut actions: Vec<Action> = (0..3).map(|column| Action::ShowColumn { column, show: true }).collect();
    for (row, part, typed) in [(16, 6, "60"), (17, 8, "40"), (18, 10, "-12"), (20, 6, "1")] {
        actions.push(Action::SetCursor { cursor: Cursor { row, track: 1, part }, select: false });
        actions.extend(typed.chars().map(Action::Type));
    }
    actions.push(Action::SetSwing(Some(16)));
    actions
}

/// The letters A and B for two settings of the pad and C for one of the bass, each with a
/// column in the pattern, and a sweep filled in between two of the rows.
fn letter_columns(doc: &Document) -> Vec<Action> {
    let (bass, pad) = (&doc.modules[2], &doc.modules[3]);
    let mut actions = Vec::new();
    for (letter, module, knob) in [('A', pad, 0), ('B', pad, 1), ('C', bass, 0)] {
        let target = noot_doc::ParamRef { module: module.id, param: module.small[knob] };
        actions.extend([Action::AssignLetter { letter, target, alone: false }, Action::LetterColumn(letter)]);
    }
    actions.push(Action::NameLetter { letter: 'A', name: "Sweep".into() });
    let at =
        |row: u32, track: usize, select: bool| Action::SetCursor { cursor: Cursor { row, track, part: 1 }, select };
    for (row, track, typed) in [(0, 4, "40"), (0, 5, "20"), (8, 4, "50"), (16, 4, "60"), (24, 4, "70"), (4, 6, "C0")] {
        actions.push(at(row, track, false));
        actions.extend(typed.chars().map(Action::Type));
    }
    actions.extend([at(16, 4, false), at(24, 4, true), Action::Interpolate]);
    actions
}

/// The Letters tab on the letter A of `letter_columns`, which also moves a switch.
fn letters_tab(doc: &Document) -> Vec<Action> {
    let mut actions = letter_columns(doc);
    let switch = doc.modules.iter().find_map(|module| {
        let about = noot_modules::MODULES.iter().map(|m| m.descriptor).find(|d| d.id.as_str() == module.kind)?;
        let params = about.params.as_slice();
        let param = params.iter().position(|param| param.labels.as_slice().len() > 2)?;
        Some(noot_doc::ParamRef { module: module.id, param })
    });
    actions.extend(switch.map(|target| Action::AssignLetter { letter: 'A', target, alone: false }));
    actions.extend([Action::ShowLetter('A'), Action::ShowTab(Tab::Letters)]);
    // The columns go into the pattern that the pattern editor shows.
    actions.insert(0, Action::ShowTab(Tab::Pattern));
    actions
}

fn set_up(app: &mut App, audio: &Offline, doc: Document, tab: Tab, first: Vec<Action>, dark: bool) {
    // Nothing that the case before asked is still open.
    app.run(Action::CloseRender);
    app.run(Action::CloseDialog);
    app.run(Action::ClosePicker);
    app.run(Action::CloseKeyPicker);
    app.run(Action::CloseStart);
    app.run(Action::ShowHistory(false));
    app.run(Action::ShowSearch(false));
    app.run(Action::ShowHelpPage(None));
    if app.view.full_screen {
        app.run(Action::ToggleFullScreen);
    }
    app.run(Action::SetHelp(HelpSize::Strip));
    app.run(Action::SetHeavierText(false));
    app.run(Action::SetScale(100));
    app.run(Action::ShowMixer(false));
    app.view.sample = None;
    app.run(Action::ShowBrowser(false));
    (0..3).for_each(|column| app.run(Action::ShowColumn { column, show: false }));
    app.run(Action::Stop);
    app.run(Action::ShowLauncher(false));
    // A case that locks the project does not lock the cases after it.
    if app.locked() {
        app.run(Action::ToggleLock);
    }
    app.new_from(doc);
    // The engine takes the project in before anything is asked of it.
    audio.render(1024);
    app.run(Action::SetDark(dark));
    app.run(Action::ShowTab(tab));
    // Asking for the module editor while it is shown goes to its other view.
    app.run(Action::ShowMixer(false));
    for action in first {
        app.run(action);
        // A sample that is being loaded is there before the next step.
        app.wait();
        audio.render(1024);
        app.tick();
    }
    choose_in_the_browser(app);
    choose_in_the_loader(app);
}

/// The loop station template.
fn loop_station() -> Vec<Action> {
    let template = noot_app::TEMPLATES.iter().position(|template| !template.chain.is_empty()).unwrap();
    vec![Action::CreateProject { template, name: "Friday set".into(), beside: false }]
}

/// Saves the grid of the routing matrix to its first slot, sends the first two loops to the
/// effects and saves that to the second slot. The second slot plays, and the matrix is selected.
fn save_slots(app: &mut App) {
    let matrix = app.doc().modules.iter().find(|m| m.kind == "noot.matrix").unwrap().id;
    app.run(Action::SaveSlot { module: matrix, slot: 0 });
    for (param, value) in [(0, 100.0), (3, 0.0), (5, 60.0)] {
        app.run(Action::SetParam { module: matrix, param, value, done: true });
    }
    app.run(Action::SaveSlot { module: matrix, slot: 1 });
    app.run(Action::Select(noot_app::Selected::Module(matrix)));
}

/// Plays two loops into the looper, adds a layer to the second, and records a third.
fn record_loops(app: &mut App, audio: &Offline) {
    use noot_module_api::looper::{OVERDUB, PLAY, RECORD};
    let looper = app.doc().modules.iter().find(|m| m.kind == "noot.looper").unwrap().id;
    let hit = |n: usize, every: usize| (n as f32 * 0.05).sin() * 0.8 * (-((n % every) as f32) / 3000.0).exp();
    let play = |app: &mut App, presses: &[(usize, i32)], every: usize, blocks: usize| {
        presses.iter().for_each(|(slot, button)| {
            app.run(Action::PressLoop { module: looper, slot: *slot, button: *button });
        });
        for block in 0..blocks {
            let sound: Vec<f32> = (0..1024).flat_map(|n| [hit(block * 1024 + n, every); 2]).collect();
            audio.with(&sound);
            app.tick();
        }
        app.wait();
        app.tick();
    };
    play(app, &[(0, RECORD)], 24_000, 94);
    play(app, &[(0, PLAY), (1, RECORD)], 12_000, 110);
    play(app, &[(1, PLAY)], 9_000, 100);
    play(app, &[(1, OVERDUB), (2, RECORD)], 9_000, 120);
    app.run(Action::Select(noot_app::Selected::Module(looper)));
}

/// Plugin files that are not there, for pictures: one of a synth with many settings and an
/// effect, and one that crashed when it was tried.
fn plugin_files() -> Vec<PluginFile> {
    let setting = |name: String| Setting { name, min: 0.0, max: 1.0, default: 0.5, positions: Vec::new() };
    let about = |id: &str, name: &str, group, inputs: &[&str], settings| About {
        format: Format::Clap,
        id: id.into(),
        name: name.into(),
        maker: "Example Audio".into(),
        group,
        inputs: inputs.iter().map(|name| name.to_string()).collect(),
        outputs: vec!["Main".into()],
        settings,
    };
    let names = ["Attack", "Decay", "Sustain", "Release", "Level", "Pitch", "Shape", "Cutoff"];
    let many = (1..=12).flat_map(|n| names.map(|name| setting(format!("Osc {n} {name}")))).collect();
    let few = ["Amount", "Mix"].map(|name| setting(name.into())).to_vec();
    use noot_module_api::group::{DRIVE, SOURCE};
    let plugins = vec![
        about("example.big", "Big synth", SOURCE, &[], many),
        about("example.warm", "Warm tape", DRIVE, &["Main"], few),
    ];
    let file = |name: &str, plugins| PluginFile {
        path: format!("/usr/lib/clap/{name}.clap").into(),
        size: 0,
        changed: 0,
        plugins,
    };
    vec![file("Example", Ok(plugins)), file("Broken", Err("it crashes when it is loaded".into()))]
}

/// The sound that comes in from the sound card, a picture of each kind of it, and the output.
fn with_visualizers() -> Document {
    use noot_app::visual::{OSCILLOSCOPE, RIDGES, SPECTROGRAM, SPECTRUM, STEREO_SCOPE, SUNBURST};
    let mut edit = Edit::new(&Document::new("Pictures"));
    let out = add(&mut edit, "noot.out", "Main out", [1380.0, 300.0]);
    let sound = add(&mut edit, "noot.in", "Sound in", [0.0, 300.0]);
    let pictures = [
        (OSCILLOSCOPE, "Oscilloscope"),
        (SPECTRUM, "Spectrum"),
        (SPECTROGRAM, "Spectrogram"),
        (STEREO_SCOPE, "Stereo scope"),
        (SUNBURST, "Sunburst"),
        (RIDGES, "Ridges"),
    ];
    // Two rows of three. The sound goes through each row from left to right.
    let mut before = sound;
    for (i, (kind, name)) in pictures.into_iter().enumerate() {
        let picture = add(&mut edit, kind, name, [260.0 + (i % 3) as f32 * 370.0, (i / 3) as f32 * 330.0]);
        edit.change_module(picture, |m| m.small = Vec::new()).unwrap();
        edit.add_link(LinkKind::Audio, (if i % 3 == 0 { sound } else { before }, 0), (picture, 0)).unwrap();
        if i % 3 == 2 {
            edit.add_link(LinkKind::Audio, (picture, 0), (out, 0)).unwrap();
        }
        before = picture;
    }
    edit.finish("").0
}

/// One block of a sound for the pictures: a low saw, a chord with two notes to each side, a
/// kick twice a second and a short noise between the kicks, to the right.
fn music(block: usize) -> Vec<f32> {
    let frame = |n: usize| {
        let seconds = n as f32 / 48_000.0;
        let turn = |hz: f32| (seconds * hz * std::f32::consts::TAU).sin();
        let saw = (seconds * 55.0).fract() * 2.0 - 1.0;
        let beat = (n % 24_000) as f32 / 48_000.0;
        let kick =
            (std::f32::consts::TAU * (45.0 * beat + 6.0 * (1.0 - (-beat * 30.0).exp()))).sin() * (-beat * 9.0).exp();
        let off = ((n + 12_000) % 24_000) as f32 / 48_000.0;
        let noise = ((n as u32).wrapping_mul(2_654_435_761) >> 8) as f32 / 8_388_608.0 - 1.0;
        let hat = noise * (-off * 60.0).exp();
        let both = 0.18 * saw + 0.5 * kick;
        [both + 0.1 * (turn(220.0) + turn(329.63)) + 0.05 * hat, both + 0.1 * (turn(277.18) + turn(440.0)) + 0.2 * hat]
    };
    (0..1024).flat_map(|n| frame(block * 1024 + n)).collect()
}

/// Every case, and after them the small project with a module of each kind, selected.
fn cases_and_kinds() -> Vec<(&'static str, Document, Tab, Vec<Action>)> {
    let of_kinds = noot_modules::MODULES.iter().map(|m| m.descriptor.id.as_str());
    cases().into_iter().chain(of_kinds.map(|kind| (kind, with_one(kind).0, Tab::Modules, with_one(kind).1))).collect()
}

/// A picture of every case in both looks, or of the one case that is named: a case, or a
/// kind of module. `size` is how big the window is.
/// Gives every module and group of the project, and the pattern that is shown, a long name.
fn long_names(app: &mut App) {
    let doc = app.doc().clone();
    let longer = |name: &str| format!("{name} with a much longer name than most");
    for module in &doc.modules {
        app.run(Action::RenameModule { id: module.id, name: longer(&module.name) });
    }
    for group in &doc.groups {
        app.run(Action::RenameGroup { id: group.id, name: longer(&group.name) });
    }
    if let Some(pattern) = app.pattern() {
        app.run(Action::RenamePattern(longer(&pattern.name.clone())));
    }
}

fn shots(folder: &std::path::Path, only: Option<&str>, size: [u32; 2]) {
    std::fs::create_dir_all(folder).unwrap();
    let (mut app, audio) = app();
    let all = if only.is_some() { cases_and_kinds() } else { cases() };
    for (look, dark) in [("light", false), ("dark", true)] {
        for (name, doc, tab, first) in all.clone().into_iter().filter(|case| only.is_none_or(|only| only == case.0)) {
            let files = if name.contains("plugin") || name == "settings" { plugin_files() } else { Vec::new() };
            app.set_plugins(files.clone(), Arc::new(move |_, _| files.clone()));
            app.wait();
            // A picture does not show the Demucs that this computer can have. In one picture,
            // this program stands for it.
            app.demucs_program = match name {
                "sample-stems-demucs" => std::env::current_exe().unwrap(),
                _ => "no-demucs-in-pictures".into(),
            };
            // So it is with Stem Fission, and with the models that it has fetched.
            app.fission_program = match name {
                "sample-stems-fission" => std::env::current_exe().unwrap(),
                _ => "no-stem-fission-in-pictures".into(),
            };
            app.fission_models = "no-models-in-pictures".into();
            set_up(&mut app, &audio, doc, tab, first, dark);
            // With LONG_NAMES set, the pictures show how long names are drawn.
            if std::env::var_os("LONG_NAMES").is_some() {
                long_names(&mut app);
            }
            // The settings are a long page: it is shown down to the keys.
            let size = if name == "settings" { [size[0], 2400] } else { size };
            let (mut offscreen, mut screen) = (Offscreen::new(size).unwrap(), Screen::default());
            if name.starts_with("loops-") {
                audio.render(1024);
                record_loops(&mut app, &audio);
                app.view.performing = name == "loops-perform";
            }
            if name == "loops-slots" {
                save_slots(&mut app);
            }
            if name.starts_with("launch") && name != "launcher-empty" {
                launch(&mut app, &audio);
            }
            // The scene that plays next is listened to on the headphones.
            if name == "launcher-phones" {
                let audio = app.settings().audio.clone();
                app.run(Action::SetAudio(noot_app::AudioSettings {
                    headphones: noot_app::Headphones::Outputs,
                    ..audio
                }));
                let scenes: Vec<u64> = app.doc().launcher.scenes.iter().map(|scene| scene.id).collect();
                app.run(Action::Listen(Some(noot_app::Cue::Scene(scenes[1]))));
            }
            // The pointer rests on a block of the pad, until the bigger picture of it shows.
            let pointing = name == "block-preview";
            let moved = pointing.then_some(egui::Event::PointerMoved(egui::pos2(700.0, 330.0)));
            offscreen.events.extend(moved);
            // A menu is open: the one under "Keys play", or the one of the knob for the mix
            // in the panel. A click needs a frame to have been drawn.
            let click = match name {
                "keys-split" => Some((egui::pos2(1060.0, 66.0), egui::PointerButton::Primary)),
                "knob-letters" => Some((egui::pos2(1133.0, 442.0), egui::PointerButton::Secondary)),
                _ => None,
            };
            if click.is_some() {
                offscreen.frame(|ui| screen.draw(ui, &mut app));
            }
            for (pressed, (pos, button)) in [true, false].into_iter().zip(click.into_iter().cycle()) {
                let modifiers = Default::default();
                offscreen.events.push(egui::Event::PointerMoved(pos));
                offscreen.events.push(egui::Event::PointerButton { pos, button, pressed, modifiers });
                audio.render(1024);
                app.tick();
                offscreen.frame(|ui| screen.draw(ui, &mut app));
            }
            // Enough frames for a dialog to have faded in, and for a drone to have moved on
            // its map, and for the pictures of a sound to have filled.
            let frames = match name {
                "full-view-drone" => 600,
                "visualizers" => 420,
                _ => 30,
            };
            for frame in 0..if pointing { 90 } else { frames } {
                // The engine is run on, so that what it reports is of the project shown.
                match name {
                    "visualizers" => _ = audio.with(&music(frame)),
                    _ => _ = audio.render(1024),
                }
                app.tick();
                offscreen.frame(|ui| screen.draw(ui, &mut app));
            }
            let path = folder.join(format!("{name}-{look}.png"));
            save_png(&path, size, &offscreen.pixels());
            println!("{}", path.display());
        }
    }
}

/// The small project with one more module of a kind, which is selected: its box on the floor
/// and its panel.
fn with_one(kind: &str) -> (Document, Vec<Action>) {
    // The program adds it, so that its box has the knobs that the box of a new module has.
    (small(), vec![Action::AddModule { kind: kind.into(), pos: [520.0, 420.0] }])
}

/// Draws every case, and a module of every kind, at a few sizes of the window, and lists the
/// text that does not fit.
fn fit(only: Option<&str>) {
    let (mut app, audio) = app();
    let all: Vec<_> = cases_and_kinds().into_iter().filter(|case| only.is_none_or(|only| only == case.0)).collect();
    // The last time round, every module, group and pattern has a long name.
    for (size, long) in [([1920.0, 1080.0], false), ([1366.0, 768.0], false), ([1920.0, 1080.0], true)] {
        for (name, doc, tab, first) in all.clone() {
            let files = if name.contains("plugin") || name == "settings" { plugin_files() } else { Vec::new() };
            app.set_plugins(files.clone(), Arc::new(move |_, _| files.clone()));
            app.wait();
            set_up(&mut app, &audio, doc, tab, first, false);
            if long {
                long_names(&mut app);
            }
            let ctx = egui::Context::default();
            noot_ui::theme::install_fonts(&ctx);
            let screen_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, size.into());
            let (mut screen, mut shapes) = (Screen::default(), Vec::new());
            for frame in 0..30 {
                audio.render(1024);
                app.tick();
                let time = Some(frame as f64 / 60.0);
                let input = egui::RawInput { screen_rect: Some(screen_rect), time, ..Default::default() };
                shapes = ctx.run_ui(input, |ui| screen.draw(ui, &mut app)).shapes;
            }
            for line in misfits(&shapes, screen_rect) {
                println!("{}x{}{} {name}: {line}", size[0], size[1], if long { " long names" } else { "" });
            }
        }
    }
}

fn time() {
    let mut offscreen = Offscreen::new(SIZE).unwrap();
    println!("{} x {} at 100%, drawn by {}", SIZE[0], SIZE[1], offscreen.adapter());
    let (mut app, audio) = app();
    for (name, doc, tab, first) in cases() {
        set_up(&mut app, &audio, doc, tab, first, false);
        app.run(Action::Play);
        let mut screen = Screen::default();
        let mut frame = || {
            app.tick();
            offscreen.frame(|ui| screen.draw(ui, &mut app))
        };
        let frames: Vec<Duration> = (0..310).map(|_| frame()).collect();
        let settled = &frames[10..];
        let mean = settled.iter().sum::<Duration>() / settled.len() as u32;
        let worst = settled.iter().max().unwrap();
        println!("{name:16} mean {:5.2} ms   worst {:5.2} ms", mean.as_secs_f64() * 1e3, worst.as_secs_f64() * 1e3);
    }
}

fn windows(seconds: Option<f64>) {
    let specs = vec![WindowSpec { fill_monitor: Some(0) }, WindowSpec { fill_monitor: Some(1) }];
    let live = Arc::new(LiveInput::default());
    let for_app = live.clone();
    let start = move || {
        let config = std::env::temp_dir().join(format!("noot-toolkit-check-{}", std::process::id()));
        let mut app = App::new(noot_modules::MODULES.to_vec(), Box::new(Offline::default()), config, for_app);
        app.new_from(big());
        app
    };
    let report = window::run(specs, start, live, seconds).unwrap();
    println!("drawn by {}", report.adapter);
    for w in report.windows {
        let [width, height] = w.size;
        println!(
            "{:8} {width} x {height}   {} frames   mean {:.2} ms   worst {:.2} ms",
            w.monitor, w.frames, w.mean_ms, w.worst_ms
        );
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["shots", folder] => shots(folder.as_ref(), None, SIZE),
        ["shots", folder, only] => shots(folder.as_ref(), Some(only), SIZE),
        ["shots", folder, only, wide, high] => {
            let size = [wide, high].map(|pixels| pixels.parse().expect("a number of pixels"));
            shots(folder.as_ref(), Some(only), size)
        }
        ["fit"] => fit(None),
        ["fit", only] => fit(Some(only)),
        ["time"] => time(),
        ["windows"] => windows(None),
        ["windows", seconds] => windows(Some(seconds.parse().expect("a number of seconds"))),
        _ => eprintln!("usage: toolkit-check shots DIR [CASE [WIDE HIGH]] | fit [CASE] | time | windows [SECONDS]"),
    }
    // The settings and the made-up sound files of this run.
    let _ = std::fs::remove_dir_all(std::env::temp_dir().join(format!("noot-toolkit-check-{}", std::process::id())));
}
