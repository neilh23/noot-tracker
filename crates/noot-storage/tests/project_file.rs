use noot_storage::{Error, FORMAT, Parts, StoredSnapshot, backup_path, open, save};
use rusqlite::Connection;
use serde_json::json;
use std::path::{Path, PathBuf};

/// One file for every save format there has ever been. `format-N.noot` was saved by a version
/// that wrote format N, and is never saved again. The file for a new format is made by
/// `add_this_format_to_the_corpus` in the tests of `noot-app`, which saves a real project.
fn corpus(format: u32) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/corpus/format-{format}.noot"))
}

/// A fresh place for one test to write its file.
fn scratch(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder.join("song.noot")
}

fn copy_of_corpus(format: u32, name: &str) -> PathBuf {
    let path = scratch(name);
    std::fs::copy(corpus(format), &path).unwrap();
    path
}

/// A file as a later version of NootTracker would write it.
fn from_the_future(name: &str) -> PathBuf {
    let path = scratch(name);
    save(&path, &json!({"shape": "not known yet"})).unwrap();
    let db = Connection::open(&path).unwrap();
    db.execute("UPDATE meta SET value = ?1 WHERE key = 'format'", [(FORMAT + 1).to_string()]).unwrap();
    db.execute("UPDATE meta SET value = '0.9' WHERE key = 'needs'", []).unwrap();
    path
}

#[test]
fn a_saved_project_opens_as_it_was_saved() {
    let path = scratch("round-trip");
    let document = json!({"tempo": 133.7, "title": "Low Tide"});

    save(&path, &document).unwrap();
    let project = open(&path).unwrap();

    assert_eq!(project.document, document);
    assert_eq!(project.format, FORMAT);
}

#[test]
fn saving_again_replaces_the_document() {
    let path = scratch("save-twice");
    save(&path, &json!({"tempo": 100.0})).unwrap();
    save(&path, &json!({"tempo": 140.0})).unwrap();
    assert_eq!(open(&path).unwrap().document, json!({"tempo": 140.0}));
}

#[test]
fn the_file_is_a_database_that_any_sqlite_tool_can_read() {
    let path = scratch("readable");
    save(&path, &json!({"tempo": 110.0})).unwrap();

    let db = Connection::open(&path).unwrap();
    let mut rows = db.prepare("SELECT key, value FROM meta ORDER BY key").unwrap();
    let meta: Vec<(String, String)> = rows.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().flatten().collect();
    let json: String = db.query_row("SELECT json FROM document", [], |r| r.get(0)).unwrap();

    let text = |a: &str, b: &str| (a.to_string(), b.to_string());
    assert_eq!(meta, [text("format", "49"), text("needs", "0.0.8"), text("written_by", "0.0.11")]);
    assert_eq!(json, r#"{"tempo":110.0}"#);
}

#[test]
fn every_past_format_still_opens() {
    for format in 0..=FORMAT {
        let project = open(&corpus(format)).unwrap_or_else(|e| panic!("format {format}: {e}"));
        assert_eq!(project.format, format);
        assert_eq!(project.document["tempo"], 110.0, "format {format}");
    }
}

#[test]
fn opening_an_older_format_does_not_change_the_file() {
    let path = copy_of_corpus(0, "open-older");
    let before = std::fs::read(&path).unwrap();

    assert_eq!(open(&path).unwrap().format, 0);

    assert_eq!(std::fs::read(&path).unwrap(), before);
}

#[test]
fn the_first_save_of_an_older_project_keeps_the_old_file_as_a_backup() {
    let path = copy_of_corpus(0, "backup");
    let old_file = std::fs::read(&path).unwrap();
    let project = open(&path).unwrap();

    save(&path, &project.document).unwrap();

    let backup = backup_path(&path, 0);
    assert_eq!(backup.file_name().unwrap(), "song.format-0.backup");
    assert_eq!(std::fs::read(&backup).unwrap(), old_file);
    assert_eq!(open(&path).unwrap().format, FORMAT);
}

#[test]
fn a_project_whose_save_was_cut_short_opens_as_it_was_before_that_save() {
    let path = scratch("cut-short");
    let document = json!({"title": "Low Tide"});
    save(&path, &document).unwrap();

    // A save that has written part of the file and has not ended: the pages it changed are in
    // the journal. The file and its journal are copied as they are then, as after a power cut.
    let db = Connection::open(&path).unwrap();
    db.execute_batch("PRAGMA cache_size = 1; BEGIN IMMEDIATE;").unwrap();
    db.execute("UPDATE document SET json = ?1", ["x".repeat(4_000_000)]).unwrap();
    let cut = path.with_file_name("cut.noot");
    std::fs::copy(&path, &cut).unwrap();
    std::fs::copy(path.with_file_name("song.noot-journal"), path.with_file_name("cut.noot-journal")).unwrap();

    assert_eq!(open(&cut).unwrap().document, document);
}

#[test]
fn a_newer_format_is_refused_with_the_version_it_needs() {
    let path = from_the_future("newer");
    let before = std::fs::read(&path).unwrap();

    let refused = open(&path).unwrap_err();

    let newer = FORMAT + 1;
    assert_eq!(refused, Error::Newer { format: newer, needs: "0.9".into() });
    assert_eq!(
        refused.to_string(),
        format!("saved in format {newer}, and noot 0.0.11 reads up to format {FORMAT}. It needs noot 0.9 or later")
    );
    assert_eq!(std::fs::read(&path).unwrap(), before);
}

#[test]
fn a_newer_format_from_a_build_with_the_same_version_number_asks_for_a_newer_build() {
    let newer = FORMAT + 1;
    let refused = Error::Newer { format: newer, needs: env!("CARGO_PKG_VERSION").into() };
    assert_eq!(
        refused.to_string(),
        format!("saved in format {newer}, and noot 0.0.11 reads up to format {FORMAT}. It needs a newer build of noot")
    );
}

#[test]
fn a_newer_project_is_never_saved_over() {
    let path = from_the_future("save-over-newer");
    let before = std::fs::read(&path).unwrap();

    let refused = save(&path, &json!({"tempo": 110.0})).unwrap_err();

    assert_eq!(refused, Error::Newer { format: FORMAT + 1, needs: "0.9".into() });
    assert_eq!(std::fs::read(&path).unwrap(), before);
}

#[test]
fn a_file_that_is_not_a_project_is_refused_and_left_alone() {
    let path = scratch("not-a-project");
    std::fs::write(&path, "just some text").unwrap();

    assert_eq!(open(&path).unwrap_err(), Error::NotAProject);
    assert_eq!(save(&path, &json!({})).unwrap_err(), Error::NotAProject);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "just some text");
}

#[test]
fn a_project_from_before_there_were_modules_opens_as_an_empty_one_at_its_tempo() {
    let document = open(&corpus(1)).unwrap().document;
    let expected =
        json!({"tempo": 110.0, "name": "Untitled", "modules": [], "links": [], "patterns": [], "next_id": 1});
    assert_eq!(document, expected);
}

/// One second of a 1 Hz ramp would be dull to listen to, but it is easy to check.
fn wav(channels: u16, bits: u16, frames: &[[f32; 2]]) -> Vec<u8> {
    let float = bits == 32;
    let sample_format = if float { hound::SampleFormat::Float } else { hound::SampleFormat::Int };
    let spec = hound::WavSpec { channels, sample_rate: 44_100, bits_per_sample: bits, sample_format };
    let mut bytes = std::io::Cursor::new(Vec::new());
    let mut writer = hound::WavWriter::new(&mut bytes, spec).unwrap();
    for frame in frames {
        for value in &frame[..channels as usize] {
            match float {
                true => writer.write_sample(*value).unwrap(),
                false => writer.write_sample((value * 32768.0) as i16).unwrap(),
            }
        }
    }
    writer.finalize().unwrap();
    bytes.into_inner()
}

#[test]
fn a_wav_file_is_decoded_a_channel_at_a_time() {
    let stereo = noot_storage::decode(&wav(2, 32, &[[0.1, -0.1], [0.2, -0.2], [0.3, -0.3]])).unwrap();
    assert_eq!((stereo.channels, stereo.rate, stereo.frames()), (2, 44_100.0, 3));
    assert_eq!(stereo.data, [0.1, 0.2, 0.3, -0.1, -0.2, -0.3], "all of the left, then all of the right");

    let sixteen_bit = noot_storage::decode(&wav(1, 16, &[[0.5, 0.0], [-1.0, 0.0]])).unwrap();
    assert_eq!(sixteen_bit.data, [0.5, -1.0], "whole numbers are scaled so that full level is 1");
}

#[test]
fn what_a_plugin_keeps_is_stored_among_the_samples_and_reads_back_byte_for_byte() {
    let sixteen_bit = noot_storage::decode(&wav(1, 16, &[[0.5, 0.0]])).unwrap();
    let state = (0..=255).collect();
    let kept = noot_core::Sample { channels: 0, rate: 0.0, bits: 8, data: Vec::new(), state };
    let written = noot_storage::encode(&kept);
    assert_eq!(noot_storage::decode(&written).unwrap(), kept);
    assert!(sixteen_bit.state.is_empty(), "a sound has none");
}

#[test]
fn a_sample_written_as_a_wav_file_reads_back_as_the_same_sound_in_the_same_bits() {
    let sixteen_bit = noot_storage::decode(&wav(2, 16, &[[0.5, -0.25], [-1.0, 0.125]])).unwrap();
    assert_eq!(sixteen_bit.bits, 16);
    let written = noot_storage::encode(&sixteen_bit);
    assert_eq!(noot_storage::decode(&written).unwrap(), sixteen_bit);
    assert_eq!(noot_storage::encode(&noot_storage::decode(&written).unwrap()), written, "and the same file again");

    let float = noot_storage::decode(&wav(1, 32, &[[0.1, 0.0], [0.123_456_7, 0.0]])).unwrap();
    assert_eq!(float.bits, 32);
    assert_eq!(noot_storage::decode(&noot_storage::encode(&float)).unwrap(), float, "floating point loses nothing");
}

#[test]
fn a_sample_written_in_fewer_bits_is_rounded_to_the_steps_those_bits_have() {
    let float = noot_storage::decode(&wav(1, 32, &[[0.3, 0.0], [-0.7, 0.0]])).unwrap();
    let eight_bit = noot_core::Sample { bits: 8, ..float };
    let read = noot_storage::decode(&noot_storage::encode(&eight_bit)).unwrap();
    assert_eq!(read.bits, 8);
    assert_eq!(read.data, [38.0 / 128.0, -90.0 / 128.0], "the nearest of the 256 steps");
}

#[test]
fn a_file_that_is_not_sound_is_refused_with_a_reason() {
    let refused = noot_storage::decode(b"just some text").unwrap_err();
    assert!(refused.starts_with("not a wav file it can read"), "{refused}");
}

fn stored(name: &str, bytes: &[u8]) -> noot_storage::StoredSample {
    noot_storage::StoredSample { hash: noot_storage::hash(bytes), name: name.into(), bytes: bytes.to_vec() }
}

#[test]
fn samples_are_stored_once_each_under_a_hash_of_their_contents() {
    use noot_storage::{Samples, save_with};
    let path = scratch("samples.noot");
    let (kick, hat) = (stored("kick.wav", b"kick"), stored("hat.wav", b"hat"));
    assert_eq!(kick.hash.len(), 64);
    assert_ne!(kick.hash, hat.hash);

    save_with(
        &path,
        &json!({}),
        Parts { samples: Some(Samples { new: &[&kick, &hat], beside: false }), ..Default::default() },
    )
    .unwrap();
    // The same sound under another name, saved again: still one copy.
    save_with(
        &path,
        &json!({}),
        Parts {
            samples: Some(Samples { new: &[&stored("kick copy.wav", b"kick")], beside: false }),
            ..Default::default()
        },
    )
    .unwrap();

    let (mut found, gone) = noot_storage::samples(&path).unwrap();
    found.sort_by(|a, b| a.name.cmp(&b.name));
    assert_eq!(found, [hat, kick], "byte for byte as they went in");
    assert!(gone.is_empty());
}

#[test]
fn a_plain_save_leaves_the_samples_alone() {
    use noot_storage::{Samples, save_with};
    let path = scratch("plain.noot");
    save_with(
        &path,
        &json!({}),
        Parts { samples: Some(Samples { new: &[&stored("kick.wav", b"kick")], beside: false }), ..Default::default() },
    )
    .unwrap();
    save(&path, &json!({"tempo": 99.0})).unwrap();
    assert_eq!(noot_storage::samples(&path).unwrap().0.len(), 1);
}

#[test]
fn samples_can_be_kept_in_a_folder_beside_the_project_and_moved_back_in() {
    use noot_storage::{Samples, samples_folder, save_with};
    let path = scratch("beside.noot");
    let _ = std::fs::remove_dir_all(samples_folder(&path));
    let kick = stored("kick.wav", b"kick");
    save_with(
        &path,
        &json!({}),
        Parts { samples: Some(Samples { new: &[&kick], beside: false }), ..Default::default() },
    )
    .unwrap();
    let inside = std::fs::metadata(&path).unwrap().len();

    save_with(&path, &json!({}), Parts { samples: Some(Samples { new: &[], beside: true }), ..Default::default() })
        .unwrap();
    let file = samples_folder(&path).join(format!("{}-kick.wav", &kick.hash[..8]));
    assert_eq!(std::fs::read(&file).unwrap(), b"kick", "the sample is now a file of its own");
    assert_eq!(noot_storage::samples(&path).unwrap(), (vec![kick.clone()], vec![]), "and opens as before");

    std::fs::remove_file(&file).unwrap();
    assert_eq!(noot_storage::samples(&path).unwrap(), (vec![], vec!["kick.wav".to_string()]), "a lost file is named");

    std::fs::write(&file, b"kick").unwrap();
    save_with(&path, &json!({}), Parts { samples: Some(Samples { new: &[], beside: false }), ..Default::default() })
        .unwrap();
    std::fs::remove_dir_all(samples_folder(&path)).unwrap();
    assert_eq!(noot_storage::samples(&path).unwrap().0, [kick], "back inside the project file");
    assert!(inside > 0);
}

#[test]
fn the_history_is_saved_a_step_to_a_row_and_only_what_changed_is_written_again() {
    use noot_storage::{Steps, history, save_with};
    let path = scratch("history");
    let steps = |texts: &[&str]| texts.iter().map(|t| t.to_string()).collect::<Vec<_>>();
    save_with(
        &path,
        &json!({}),
        Parts { history: Some(Steps { kept: 0, new: &steps(&["one", "two", "three"]) }), ..Default::default() },
    )
    .unwrap();
    assert_eq!(history(&path), ["one", "two", "three"]);

    // Two steps were undone and another made in their place: the first is not written again.
    save_with(
        &path,
        &json!({}),
        Parts { history: Some(Steps { kept: 1, new: &steps(&["other"]) }), ..Default::default() },
    )
    .unwrap();
    assert_eq!(history(&path), ["one", "other"]);

    save(&path, &json!({})).unwrap();
    assert_eq!(history(&path), ["one", "other"], "a plain save leaves the history alone");
}

#[test]
fn a_project_with_no_history_or_one_that_cannot_be_read_still_opens() {
    use noot_storage::history;
    assert!(history(&corpus(2)).is_empty(), "format 2 had no history");

    let path = scratch("damaged-history");
    save(&path, &json!({"tempo": 90.0})).unwrap();
    let db = Connection::open(&path).unwrap();
    db.execute_batch("DROP TABLE history; CREATE TABLE history (something TEXT, quite TEXT, different TEXT);").unwrap();
    drop(db);
    assert!(history(&path).is_empty());
    assert_eq!(open(&path).unwrap().document, json!({"tempo": 90.0}));
}

/// A project saved by the last version that had a Random modulator (format 23). Its synth,
/// Lead, has its cutoff moved by a Random modulator called Wobble, which chose every 200 ms,
/// to a depth of 0.8, and glided for a quarter of the time between. The smooth of Wobble is
/// tagged, has a line in a pattern of Wobble and a column in the pattern of Lead; its "every"
/// has a line that falls from 200 ms to 100 ms. A second Random modulator is as it was made,
/// but for its "every", which is held in beats. An LFO has a line for its cycle, at 1 second.
fn with_a_random_modulator() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus/format-23-random.noot")
}

fn named<'a>(document: &'a serde_json::Value, list: &str, name: &str) -> &'a serde_json::Value {
    let found = document[list].as_array().unwrap().iter().find(|one| one["name"] == name);
    found.unwrap_or_else(|| panic!("no {name} in {list}"))
}

/// The length of a cycle that a place on the line for the cycle of an LFO stands for, in ms:
/// the knob runs from 1 ms to a minute, each step along it a like share longer.
fn cycle_at(point: &serde_json::Value) -> f64 {
    60_000f64.powf(point[1].as_f64().unwrap())
}

const SMOOTH: u64 = 5;
const RANDOM_SHAPE: f64 = 5.0;

#[test]
fn a_random_modulator_in_an_older_project_opens_as_an_lfo_with_the_random_shape() {
    let document = open(&with_a_random_modulator()).unwrap().document;
    let wobble = named(&document, "modules", "Wobble");
    assert_eq!(wobble["kind"], "noot.lfo");
    // Cycle, shape, depth, phase, width and smooth.
    assert_eq!(wobble["params"], json!([200.0, RANDOM_SHAPE, 0.8f32, 0.0, 0.5, 0.25]));
    assert_eq!(wobble["small"], json!([0, SMOOTH, 2]), "the knobs on its box are the ones that were there");

    let second = named(&document, "modules", "Random");
    assert_eq!((&second["kind"], &second["params"][1]), (&json!("noot.lfo"), &json!(RANDOM_SHAPE)));
    assert_eq!(second["beats"], json!({"0": 0.5}), "its time is still held in beats");
}

#[test]
fn what_moved_or_was_moved_by_a_random_modulator_goes_on_as_it_did() {
    let document = open(&with_a_random_modulator()).unwrap().document;
    let (wobble, lead) = (&named(&document, "modules", "Wobble")["id"], &named(&document, "modules", "Lead")["id"]);

    let link = document["links"].as_array().unwrap().iter().find(|link| link["kind"] == "Control").unwrap();
    assert_eq!((&link["from"], &link["to"]), (wobble, lead));
    assert_eq!(link["control"], json!({"min": 500.0, "max": 4000.0, "multiplier": 1.0, "curve": "Linear"}));

    // Its smooth was its second setting, and is the sixth of an LFO.
    assert_eq!(document["tagged"], json!([{"module": wobble, "param": SMOOTH}]));
    let patterns = document["patterns"].as_array().unwrap();
    let pattern_of = |module| patterns.iter().find(|pattern| &pattern["module"] == module).unwrap();
    // The parameter column for the smooth is the column of a letter that moves the smooth.
    assert_eq!(document["letters"]["A"]["moves"][0]["target"], json!({"module": wobble, "param": SMOOTH}));
    assert_eq!(pattern_of(lead)["letters"], json!({"A": {"0": 64}}));
    let lines = pattern_of(wobble)["lines"].as_array().unwrap();
    assert_eq!(lines[0], json!({"param": SMOOTH, "points": [[0, 0.25], [369_008_640, 0.5]]}));

    // A line is drawn in places of the knob, and the knob for the cycle of an LFO runs from
    // 1 ms to a minute where "every" ran to 10 seconds. The line still means what it meant.
    let every = lines[1]["points"].as_array().unwrap();
    assert_eq!(lines[1]["param"], 0);
    assert!((cycle_at(&every[0]) - 200.0).abs() < 0.001, "{}", cycle_at(&every[0]));
    assert!((cycle_at(&every[1]) - 100.0).abs() < 0.001, "{}", cycle_at(&every[1]));
}

/// A project saved by the last version that had a Timpani module (format 45). Its Timpani,
/// Kettle, has wooden sticks, is struck 0.6 of the way out, rings twice as long, is damped
/// when the key goes up and is at -6 dB. Its "key up" is a fourth knob on its box. Its mallet
/// has a line in its pattern and a knob in the controller editor, its "strike at" has a column
/// in the pattern of a synth called Lead, its ring is tagged and has an automation track, and
/// an LFO called Swell moves its volume. Swell moves the mix of Lead too, which is its fifth
/// setting, and the second pitch of Lead, its third setting, is tagged. A second Timpani,
/// Gone, had its volume tagged and was deleted then: it is only in the history.
fn with_a_timpani() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus/format-45-timpani.noot")
}

/// The settings of the tuned percussion that a Timpani module had too, and its timpani type.
const KETTLEDRUMS: f64 = 6.0;
const MALLET: u64 = 1;
const STRIKE_AT: u64 = 2;
const RING: u64 = 3;
const KEY_UP: u64 = 7;
const VOLUME: u64 = 8;

#[test]
fn a_timpani_module_in_an_older_project_opens_as_tuned_percussion_of_the_timpani_type() {
    let document = open(&with_a_timpani()).unwrap().document;
    let kettle = named(&document, "modules", "Kettle");
    assert_eq!(kettle["kind"], "noot.bars");
    // The type, then the mallet, "strike at" and the ring as they were. The tube, which is
    // the sub-bass, and the two settings of the motor as a new module has them. "Key up" and
    // the volume as they were.
    let (tube, motor_speed, motor) = (0.5, 5.0, 0.5);
    let now = json!([KETTLEDRUMS, 0.9f32, 0.6f32, 2.0, tube, motor_speed, motor, 1.0, -6.0]);
    assert_eq!(kettle["params"], now);
    assert_eq!(kettle["small"], json!([MALLET, STRIKE_AT, RING, KEY_UP]), "the same knobs are on its box");
}

#[test]
fn what_named_a_setting_of_a_timpani_module_names_that_setting_of_the_tuned_percussion() {
    let document = open(&with_a_timpani()).unwrap().document;
    let id = |name: &str| &named(&document, "modules", name)["id"];
    let (kettle, swell, lead) = (id("Kettle"), id("Swell"), id("Lead"));

    let links = document["links"].as_array().unwrap().iter().filter(|link| link["kind"] == "Control");
    let moved: Vec<_> = links.map(|link| (&link["from"], &link["to"], link["to_port"].as_u64().unwrap())).collect();
    assert_eq!(moved, [(swell, kettle, VOLUME), (swell, lead, 4)], "the fifth setting of Lead is still its fifth");
    assert_eq!(document["tagged"], json!([{"module": kettle, "param": RING}, {"module": lead, "param": 2}]));
    let knob = &document["desks"][0]["controllers"][0]["kind"]["Knob"];
    assert_eq!(knob["target"], json!({"module": kettle, "param": MALLET}));

    let patterns = document["patterns"].as_array().unwrap();
    let pattern_of = |module| patterns.iter().find(|pattern| &pattern["module"] == module).unwrap();
    assert_eq!(pattern_of(kettle)["lines"], json!([{"param": MALLET, "points": [[0, 0.9f32], [1_476_034_560, 0.25]]}]));
    // The parameter column for "strike at" is the column of a letter that moves "strike at".
    assert_eq!(document["letters"]["A"]["moves"][0]["target"], json!({"module": kettle, "param": STRIKE_AT}));
    assert_eq!(pattern_of(lead)["letters"], json!({"A": {"0": 128}}));
    let track = &document["automation"][0];
    let up_the_ring = json!({"param": RING, "points": [[0, 0.0], [2_952_069_120u64, 0.5]]});
    assert_eq!((&track["module"], &track["line"]), (kettle, &up_the_ring));

    // The settings of the other modules have the numbers they had.
    assert_eq!(named(&document, "modules", "Swell")["small"], json!([0, 2]));
    assert_eq!(named(&document, "modules", "Lead")["small"], json!([5, 6, 17]));
}

#[test]
fn the_history_of_an_older_project_has_its_timpani_as_tuned_percussion_too() {
    let steps = noot_storage::history(&with_a_timpani());
    assert_eq!(steps.len(), 37);
    assert!(steps.iter().all(|step| !step.contains("noot.timpani")));

    let step = |label: &str| -> serde_json::Value {
        let mut read = steps.iter().map(|step| serde_json::from_str::<serde_json::Value>(step).unwrap());
        read.rfind(|step| step["label"] == label).unwrap()
    };
    // A Timpani module as it was made, with its three knobs on its box.
    let added = &step("Add Timpani")["ops"][1]["PutModule"]["module"];
    assert_eq!(added["kind"], "noot.bars");
    assert_eq!(added["params"], json!([KETTLEDRUMS, 0.4, 0.75, 1.0, 0.5, 5.0, 0.5, 0.0, -12.0]));
    assert_eq!(added["small"], json!([MALLET, STRIKE_AT, RING]));

    // What a step did to one of its settings, it does to that setting now. So does what undoes it.
    let linked = step("Link Swell to Kettle volume");
    assert_eq!(linked["ops"][1]["PutLink"]["link"]["to_port"], VOLUME);
    assert_eq!(linked["inverses"][1]["PutLink"]["link"]["to_port"], VOLUME);
    // The tags, when there were most of them: the ring of Kettle, the volume of the Timpani
    // that is not in the project any more, and the second pitch of Lead.
    let tags = step("Tag Lead pitch 2 for the controller editor")["ops"][0]["SetTagged"].clone();
    let tagged: Vec<u64> = tags.as_array().unwrap().iter().map(|tag| tag["param"].as_u64().unwrap()).collect();
    assert_eq!(tagged, [RING, VOLUME, 2]);
    assert_eq!(step("Link Swell to Lead mix")["ops"][1]["PutLink"]["link"]["to_port"], 4);
    let controller = &step("Add the controller Kettle mallet")["ops"][1]["PutDesk"]["desk"]["controllers"][0];
    assert_eq!(controller["kind"]["Knob"]["target"]["param"], MALLET);
    assert_eq!(step("Draw the line for Kettle mallet")["ops"][0]["PutPattern"]["pattern"]["lines"][0]["param"], MALLET);
    let column = &step("Enter Kettle strike at")["ops"][0]["PutPattern"]["pattern"]["columns"][0];
    assert_eq!(column["param"], STRIKE_AT);
    let drawn = step("Draw the automation track of Kettle ring");
    assert_eq!(drawn["ops"][0]["PutAutomation"]["track"]["line"]["param"], RING);
    assert_eq!(drawn["inverses"][0]["PutAutomation"]["track"]["line"]["param"], RING);

    // The synth of the project has the settings and the knobs it had.
    let synth = &step("Rename Simple synth to Lead")["ops"][0]["PutModule"]["module"];
    assert_eq!((&synth["kind"], &synth["small"]), (&json!("noot.synth"), &json!([5, 6, 17])));
}

#[test]
fn a_line_for_the_cycle_of_an_lfo_in_an_older_project_still_means_the_same_times() {
    // The cycle of an LFO went no shorter than 10 ms before format 24, and goes down to 1 ms now.
    let document = open(&with_a_random_modulator()).unwrap().document;
    let lfo = named(&document, "modules", "LFO");
    let pattern = document["patterns"].as_array().unwrap().iter().find(|p| p["module"] == lfo["id"]).unwrap();
    let cycle = pattern["lines"][0]["points"].as_array().unwrap();
    assert!((cycle_at(&cycle[0]) - 1000.0).abs() < 0.001, "{}", cycle_at(&cycle[0]));
    assert_eq!(lfo["params"][0], 1000.0, "the setting itself is in ms, and stays as it is");
}

#[test]
fn a_damaged_point_on_a_line_of_an_older_project_does_not_stop_it_from_opening() {
    // The first point of the line for the cycle of the LFO has lost where its knob is.
    let path = scratch("damaged-line");
    std::fs::copy(with_a_random_modulator(), &path).unwrap();
    let db = Connection::open(&path).unwrap();
    let saved: String = db.query_row("SELECT json FROM document", [], |row| row.get(0)).unwrap();
    let mut document: serde_json::Value = serde_json::from_str(&saved).unwrap();
    let lfo = named(&document, "modules", "LFO")["id"].clone();
    let of_the_lfo = |document: &serde_json::Value| {
        document["patterns"].as_array().unwrap().iter().position(|pattern| pattern["module"] == lfo).unwrap()
    };
    let pattern = of_the_lfo(&document);
    document["patterns"][pattern]["lines"][0]["points"][0] = json!([0]);
    db.execute("UPDATE document SET json = ?1", [document.to_string()]).unwrap();
    drop(db);

    let document = open(&path).unwrap().document;
    assert_eq!(document["patterns"][of_the_lfo(&document)]["lines"][0]["points"][0], json!([0]), "left as it is");
}

#[test]
fn the_history_of_an_older_project_has_its_random_modulators_as_lfos_too() {
    // Each step holds the whole of what it changed, to put back on undo or redo.
    let steps = noot_storage::history(&with_a_random_modulator());
    assert_eq!(steps.len(), 29);
    assert!(steps.iter().all(|step| !step.contains("noot.random")));

    let step = |label: &str| -> serde_json::Value {
        let mut read = steps.iter().map(|step| serde_json::from_str::<serde_json::Value>(step).unwrap());
        read.rfind(|step| step["label"] == label).unwrap()
    };
    let added = &step("Add Random")["ops"][0]["PutModule"]["module"];
    assert_eq!(
        (&added["kind"], &added["params"]),
        (&json!("noot.lfo"), &json!([250.0, RANDOM_SHAPE, 1.0, 0.0, 0.5, 0.0]))
    );
    let tagged = &step("Tag Wobble smooth for the controller editor")["ops"][0]["SetTagged"];
    assert_eq!(tagged[0]["param"], SMOOTH);
    let drawn = &step("Draw the line for Wobble every")["ops"][0]["PutPattern"]["pattern"]["lines"][1]["points"];
    assert!((cycle_at(&drawn[0]) - 200.0).abs() < 0.001, "{}", cycle_at(&drawn[0]));
}

fn snapshot(id: u64, name: &str, document: serde_json::Value) -> StoredSnapshot {
    StoredSnapshot { id, name: name.into(), at: 1_700_000_000 + id, step: id as usize, json: document.to_string() }
}

#[test]
fn snapshots_are_saved_whole_and_a_save_that_does_not_name_them_leaves_them_alone() {
    use noot_storage::{save_with, snapshots};
    let path = scratch("snapshots");
    let rough = snapshot(1, "Rough mix", json!({"tempo": 90.0}));
    let chorus = snapshot(2, "Before I changed the chorus", json!({"tempo": 120.0}));
    let both = [rough.clone(), chorus.clone()];
    save_with(&path, &json!({}), Parts { snapshots: Some(&both), ..Default::default() }).unwrap();
    assert_eq!(snapshots(&path), both);

    save(&path, &json!({"tempo": 99.0})).unwrap();
    assert_eq!(snapshots(&path), both, "a plain save leaves the snapshots alone");

    // The list that is saved takes the place of the one in the file.
    save_with(&path, &json!({}), Parts { snapshots: Some(std::slice::from_ref(&chorus)), ..Default::default() })
        .unwrap();
    assert_eq!(snapshots(&path), [chorus]);
}

#[test]
fn a_snapshot_in_an_older_project_is_brought_up_to_date_as_the_project_is() {
    use noot_storage::snapshots;
    // Format 0 called the tempo bpm. It had no snapshots, so one is put in by hand.
    let path = copy_of_corpus(0, "old-snapshot");
    let db = Connection::open(&path).unwrap();
    db.execute_batch(
        "CREATE TABLE snapshots (id INTEGER PRIMARY KEY, name TEXT NOT NULL, at INTEGER NOT NULL,
             step INTEGER NOT NULL, json TEXT NOT NULL);
         INSERT INTO snapshots VALUES (1, 'Old', 5, 0, '{\"bpm\": 87.0}');",
    )
    .unwrap();
    drop(db);
    let found = snapshots(&path);
    assert_eq!(found.len(), 1);
    let document: serde_json::Value = serde_json::from_str(&found[0].json).unwrap();
    assert_eq!((document.get("tempo"), document.get("bpm")), (Some(&json!(87.0)), None));
}

#[test]
fn a_project_with_no_snapshots_or_one_that_cannot_be_read_still_opens() {
    use noot_storage::{save_with, snapshots};
    assert!(snapshots(&corpus(9)).is_empty(), "a file from before there were snapshots");

    let path = scratch("damaged-snapshots");
    let good = [snapshot(1, "Good", json!({}))];
    save_with(&path, &json!({"tempo": 90.0}), Parts { snapshots: Some(&good), ..Default::default() }).unwrap();
    let db = Connection::open(&path).unwrap();
    db.execute("INSERT INTO snapshots VALUES (2, 'Torn', 0, 0, 'not a document')", []).unwrap();
    drop(db);
    assert_eq!(snapshots(&path), good, "the one that can be read");
    assert_eq!(open(&path).unwrap().document, json!({"tempo": 90.0}));
}

/// The names of the samples in a project, in order.
fn sample_names(path: &Path) -> Vec<String> {
    let mut names: Vec<String> = noot_storage::samples(path).unwrap().0.into_iter().map(|s| s.name).collect();
    names.sort();
    names
}

#[test]
fn a_sweep_takes_out_the_samples_that_nothing_mentions_any_more_and_the_file_shrinks() {
    use noot_storage::{Samples, Steps, save_with};
    let path = scratch("sweep");
    let big = |name: &str, fill: u8| stored(name, &vec![fill; 200_000]);
    let [now, undone, kept, gone] = [big("now.wav", 1), big("undone.wav", 2), big("kept.wav", 3), big("gone.wav", 4)];
    let document = json!({"slot": now.hash});
    let steps = [json!({"to undo it": undone.hash}).to_string()];
    let snapshots = [snapshot(1, "Rough mix", json!({"slot": kept.hash}))];
    let everything = Parts {
        samples: Some(Samples { new: &[&now, &undone, &kept, &gone], beside: false }),
        history: Some(Steps { kept: 0, new: &steps }),
        snapshots: Some(&snapshots),
        sweep: false,
    };
    save_with(&path, &document, everything).unwrap();
    let before = std::fs::metadata(&path).unwrap().len();
    assert_eq!(sample_names(&path).len(), 4);

    save_with(&path, &document, Parts { sweep: true, ..Default::default() }).unwrap();
    let after = std::fs::metadata(&path).unwrap().len();
    assert_eq!(
        sample_names(&path),
        ["kept.wav", "now.wav", "undone.wav"],
        "what the document, a step or a snapshot mentions stays"
    );
    assert!(before - after > 150_000, "the room of the one that went is given back: {before} to {after} bytes");

    // With the history dropped as well, what only the history needed goes too.
    let no_steps = Parts { history: Some(Steps { kept: 0, new: &[] }), sweep: true, ..Default::default() };
    save_with(&path, &document, no_steps).unwrap();
    assert_eq!(sample_names(&path), ["kept.wav", "now.wav"]);
}

#[test]
fn a_sample_whose_name_no_file_can_have_is_kept_beside_the_project_under_a_name_that_one_can() {
    use noot_storage::{Samples, samples_folder, save_with};
    let path = scratch("odd-names");
    let piano = stored("Piano w/ Strings: 2", b"piano");
    let beside = Parts { samples: Some(Samples { new: &[&piano], beside: true }), ..Default::default() };
    save_with(&path, &json!({}), beside).unwrap();
    let file = samples_folder(&path).join(format!("{}-Piano w_ Strings_ 2", &piano.hash[..8]));
    assert_eq!(std::fs::read(file).unwrap(), b"piano");
    assert_eq!(noot_storage::samples(&path).unwrap(), (vec![piano], vec![]), "and it opens under its own name");
}

#[test]
fn a_project_file_cannot_name_a_file_outside_its_folder_as_one_of_its_samples() {
    use noot_storage::{Samples, samples_folder, save_with};
    let path = scratch("outside");
    let kick = stored("kick.wav", b"kick");
    let beside = Parts { samples: Some(Samples { new: &[&kick], beside: true }), ..Default::default() };
    save_with(&path, &json!({}), beside).unwrap();
    // A file that is not the project's, and a project file that was changed by hand to name it.
    let private = path.with_file_name("private.txt");
    std::fs::write(&private, "not a sample").unwrap();
    let name_it = |file: &str| {
        let db = Connection::open(&path).unwrap();
        db.execute("UPDATE samples SET file = ?1", [file]).unwrap();
    };
    for file in ["../private.txt", private.to_str().unwrap()] {
        name_it(file);
        assert_eq!(noot_storage::samples(&path).unwrap(), (vec![], vec!["kick.wav".to_string()]), "{file} is not read");
        // Moving the samples into the project file does not take it in, and a sweep does not delete it.
        let inside = Parts { samples: Some(Samples { new: &[], beside: false }), sweep: true, ..Default::default() };
        save_with(&path, &json!({}), inside).unwrap();
        assert_eq!(std::fs::read_to_string(&private).unwrap(), "not a sample");
        assert!(noot_storage::samples(&path).unwrap().0.is_empty());
        let _ = std::fs::remove_dir_all(samples_folder(&path));
        save_with(
            &path,
            &json!({}),
            Parts { samples: Some(Samples { new: &[&kick], beside: true }), ..Default::default() },
        )
        .unwrap();
    }
}

#[test]
fn a_sweep_removes_the_files_of_samples_that_are_kept_beside_the_project() {
    use noot_storage::{Samples, samples_folder, save_with};
    let path = scratch("sweep-beside");
    let (used, unused) = (stored("used.wav", b"used"), stored("unused.wav", b"unused"));
    let document = json!({"slot": used.hash});
    let beside = Parts { samples: Some(Samples { new: &[&used, &unused], beside: true }), ..Default::default() };
    save_with(&path, &document, beside).unwrap();
    let file = |sample: &noot_storage::StoredSample| {
        samples_folder(&path).join(format!("{}-{}", &sample.hash[..8], sample.name))
    };
    assert!(file(&used).exists() && file(&unused).exists());

    save_with(&path, &document, Parts { sweep: true, ..Default::default() }).unwrap();
    assert!(file(&used).exists() && !file(&unused).exists());
    assert_eq!(sample_names(&path), ["used.wav"]);
}

/// A project as format 24 saved it, from before the reverb had types: a reverb called Room
/// with its five settings, the decay turned up to 3 seconds, and the one step of the history
/// that added it.
fn with_a_reverb_from_before_it_had_types(name: &str) -> PathBuf {
    use noot_storage::{Steps, save_with};
    let reverb = json!({"id": 7, "kind": "noot.reverb", "name": "Room", "params": [3000.0, 0.4, 10.0, 1.0, 0.25]});
    let document = json!({"tempo": 120.0, "modules": [{"id": 1, "kind": "noot.out", "params": [0.0]}, reverb]});
    let step = json!({"label": "Add Reverb", "modules": [[7, null, reverb]]}).to_string();
    let path = scratch(name);
    let history = Some(Steps { kept: 0, new: &[step] });
    save_with(&path, &document, Parts { history, ..Default::default() }).unwrap();
    let db = Connection::open(&path).unwrap();
    db.execute("UPDATE meta SET value = '24' WHERE key = 'format'", []).unwrap();
    path
}

/// The type, the size, the low cut, the movement and the character of a reverb that sounds
/// as the reverb did before it had them: a hall of the usual size, with nothing cut, nothing
/// moving and no first reflections.
const AS_IT_WAS: [f64; 5] = [2.0, 0.5, 20.0, 0.0, 0.0];

#[test]
fn a_reverb_in_an_older_project_opens_as_a_hall_that_sounds_as_it_did() {
    let project = open(&with_a_reverb_from_before_it_had_types("old-reverb")).unwrap();
    assert_eq!(project.format, 24);
    let room = named(&project.document, "modules", "Room");
    assert_eq!(room["params"].as_array().unwrap()[..5], json!([3000.0, 0.4, 10.0, 1.0, 0.25]).as_array().unwrap()[..]);
    assert_eq!(room["params"].as_array().unwrap()[5..], json!(AS_IT_WAS).as_array().unwrap()[..]);
    assert_eq!(project.document["modules"][0]["params"], json!([0.0]), "no other module is touched");
}

#[test]
fn the_history_of_an_older_project_has_its_reverbs_as_halls_too() {
    let steps = noot_storage::history(&with_a_reverb_from_before_it_had_types("old-reverb-history"));
    let step: serde_json::Value = serde_json::from_str(&steps[0]).unwrap();
    assert_eq!(step["modules"][0][2]["params"].as_array().unwrap()[5..], json!(AS_IT_WAS).as_array().unwrap()[..]);
}

/// A project as format 30 saved it, from before the drum synth had ten drums: a drum synth
/// called Kit with its thirteen settings, the kick tuned down to 40 Hz, and the one step of
/// the history that added it.
fn with_a_drum_synth_from_before_it_had_ten_drums(name: &str) -> PathBuf {
    use noot_storage::{Steps, save_with};
    let settings = [40.0, 2.5, 350.0, 0.9, 185.0, 0.6, 180.0, 0.7, 7000.0, 50.0, 400.0, 0.5, -6.0];
    let kit = json!({"id": 7, "kind": "noot.drums", "name": "Kit", "params": settings});
    let document = json!({"tempo": 120.0, "modules": [{"id": 1, "kind": "noot.out", "params": [0.0]}, kit]});
    let step = json!({"label": "Add Drum synth", "modules": [[7, null, kit]]}).to_string();
    let path = scratch(name);
    let history = Some(Steps { kept: 0, new: &[step] });
    save_with(&path, &document, Parts { history, ..Default::default() }).unwrap();
    let db = Connection::open(&path).unwrap();
    db.execute("UPDATE meta SET value = '30' WHERE key = 'format'", []).unwrap();
    path
}

/// The settings of the clap, the toms, the rimshot and the cowbell as they start, and then
/// the kit: 0 is the kit of four drums, in which a note between two drums plays the drum
/// below it, as every note of a drum synth did before.
const FOUR_DRUMS: [f64; 11] = [250.0, 0.6, 100.0, 300.0, 0.7, 500.0, 0.6, 540.0, 250.0, 0.5, 0.0];

#[test]
fn a_drum_synth_in_an_older_project_opens_as_a_kit_of_four_drums_that_plays_as_it_did() {
    let project = open(&with_a_drum_synth_from_before_it_had_ten_drums("old-drums")).unwrap();
    assert_eq!(project.format, 30);
    let kit = named(&project.document, "modules", "Kit");
    let settings = kit["params"].as_array().unwrap();
    assert_eq!(settings[0], json!(40.0), "its own settings are as they were");
    assert_eq!(settings[13..], json!(FOUR_DRUMS).as_array().unwrap()[..]);
    assert_eq!(project.document["modules"][0]["params"], json!([0.0]), "no other module is touched");
}

#[test]
fn the_history_of_an_older_project_has_its_drum_synths_as_kits_of_four_drums_too() {
    let steps = noot_storage::history(&with_a_drum_synth_from_before_it_had_ten_drums("old-drums-history"));
    let step: serde_json::Value = serde_json::from_str(&steps[0]).unwrap();
    assert_eq!(step["modules"][0][2]["params"].as_array().unwrap()[13..], json!(FOUR_DRUMS).as_array().unwrap()[..]);
}

#[test]
fn two_kinds_of_module_in_an_older_project_have_the_names_that_they_are_called_by_now() {
    use noot_storage::{Steps, save_with};
    let of = |id: u64, kind: &str, name: &str| json!({"id": id, "kind": kind, "name": name});
    let was = [
        of(1, "noot.vocalnoot", "VocalNoot"),
        of(2, "noot.vocalnoot", "VocalNoot 2"),
        of(3, "noot.vocal", "Vocal synth"),
        of(4, "noot.vocal", "Vocal synth 12"),
        // Names that were typed, and a module of another kind.
        of(5, "noot.vocalnoot", "VocalNoot low"),
        of(6, "noot.vocal", "Miku"),
        of(7, "noot.synth", "VocalNoot"),
    ];
    let step = json!({"label": "Add VocalNoot", "modules": [[1, null, was[0]]]}).to_string();
    let path = scratch("two-names");
    let history = Some(Steps { kept: 0, new: &[step] });
    save_with(&path, &json!({"modules": was}), Parts { history, ..Default::default() }).unwrap();
    Connection::open(&path).unwrap().execute("UPDATE meta SET value = '39' WHERE key = 'format'", []).unwrap();

    let document = open(&path).unwrap().document;
    let names: Vec<&str> =
        document["modules"].as_array().unwrap().iter().map(|m| m["name"].as_str().unwrap()).collect();
    let now = ["AutoNoot", "AutoNoot 2", "VocalNoot", "VocalNoot 12", "VocalNoot low", "Miku", "VocalNoot"];
    assert_eq!(names, now);
    let step: serde_json::Value = serde_json::from_str(&noot_storage::history(&path)[0]).unwrap();
    assert_eq!(step["modules"][0][2]["name"], "AutoNoot", "and it does not go back to the old name by undo");
}

#[test]
fn a_vocalnoot_in_an_older_project_takes_no_breaths_so_its_commas_are_silent_as_they_were() {
    use noot_storage::{Steps, save_with};
    // The twenty-four settings a VocalNoot had, here with a large throat and a track that
    // stops after the last syllable. "Older" is from before it had the last of them.
    let settings = [
        0.0, 60.0, 60.0, 125.0, 0.8, 0.5, 0.1, 0.0, 0.3, 5.5, 0.3, 60.0, 0.5, 0.5, 0.5, 0.0, 0.0, 8.0, 80.0, 300.0,
        0.8, 4.0, -6.0, 1.0,
    ];
    let choir = json!({"id": 7, "kind": "noot.vocal", "name": "Choir", "params": settings});
    let older = json!({"id": 8, "kind": "noot.vocal", "name": "Older", "params": settings[..23]});
    let lead = json!({"id": 9, "kind": "noot.synth", "name": "Lead", "params": [1.0, 2.0]});
    let step = json!({"label": "Add VocalNoot", "modules": [[7, null, choir]]}).to_string();
    let path = scratch("no-breaths");
    let history = Some(Steps { kept: 0, new: &[step] });
    save_with(&path, &json!({"modules": [choir, older, lead]}), Parts { history, ..Default::default() }).unwrap();
    Connection::open(&path).unwrap().execute("UPDATE meta SET value = '41' WHERE key = 'format'", []).unwrap();

    let document = open(&path).unwrap().document;
    let params = |name: &str| named(&document, "modules", name)["params"].as_array().unwrap().clone();
    assert_eq!(params("Choir")[..24], json!(settings).as_array().unwrap()[..], "its own settings are as they were");
    assert_eq!(params("Choir")[24..], [json!(0.0)], "and the breaths are at nothing");
    assert_eq!(params("Older")[23..], [json!(0.0), json!(0.0)], "it starts again after the last, as it did");
    assert_eq!(params("Lead"), [json!(1.0), json!(2.0)], "no other module is touched");
    let step: serde_json::Value = serde_json::from_str(&noot_storage::history(&path)[0]).unwrap();
    assert_eq!(step["modules"][0][2]["params"][24], json!(0.0), "and undo does not bring breaths in");
}

#[test]
fn a_drum_synth_that_has_its_kit_is_left_as_it_is() {
    let path = scratch("new-drums");
    let settings: Vec<f64> = (0..24).map(|setting| setting as f64).collect();
    let ten = json!({"modules": [{"kind": "noot.drums", "params": settings}]});
    save(&path, &ten).unwrap();
    Connection::open(&path).unwrap().execute("UPDATE meta SET value = '30' WHERE key = 'format'", []).unwrap();
    assert_eq!(open(&path).unwrap().document, ten);
}

#[test]
fn a_reverb_that_has_its_type_is_left_as_it_is() {
    let path = scratch("new-reverb");
    let spring =
        json!({"modules": [{"kind": "noot.reverb", "params": [900.0, 0.2, 0.0, 1.0, 0.5, 4.0, 0.3, 200.0, 0.1, 0.9]}]});
    save(&path, &spring).unwrap();
    Connection::open(&path).unwrap().execute("UPDATE meta SET value = '24' WHERE key = 'format'", []).unwrap();
    assert_eq!(open(&path).unwrap().document, spring);
}

/// A project file of format 35 with two synths and a delay in a group that played its sources
/// all together: it was split out, and is inside another group. One step of the history
/// turned a knob of the second synth.
fn with_a_group_that_played_its_sources_together(name: &str) -> PathBuf {
    use noot_storage::{Steps, save_with};
    let module = |id: u64, kind: &str, group: u64| json!({"id": id, "kind": kind, "name": kind, "group": group});
    let group = |id: u64, parent: Option<u64>, together: bool| json!({"id": id, "name": "Pad", "parent": parent, "split": true, "together": together});
    let document = json!({
        "modules": [module(1, "noot.delay", 9), module(2, "noot.synth", 9), module(3, "noot.fm", 9),
                    module(4, "noot.synth", 8)],
        "groups": [group(8, None, false), group(9, Some(8), true)],
    });
    let knob = module(3, "noot.fm", 9);
    let step = json!({"label": "Change FM synth", "modules": [[3, knob, knob]]}).to_string();
    let path = scratch(name);
    let history = Some(Steps { kept: 0, new: &[step] });
    save_with(&path, &document, Parts { history, ..Default::default() }).unwrap();
    let db = Connection::open(&path).unwrap();
    db.execute("UPDATE meta SET value = '35' WHERE key = 'format'", []).unwrap();
    path
}

#[test]
fn in_a_group_that_played_its_sources_together_the_others_play_the_part_of_the_first() {
    let path = with_a_group_that_played_its_sources_together("old-together");
    let document = open(&path).unwrap().document;
    let plays: Vec<&serde_json::Value> =
        document["modules"].as_array().unwrap().iter().map(|module| &module["plays"]).collect();
    let none = serde_json::Value::Null;
    assert_eq!(plays, [&none, &none, &json!({"Part": 2}), &none], "the delay and the synth outside play as they did");
    let groups = document["groups"].as_array().unwrap();
    assert!(groups.iter().all(|group| group.get("together").is_none()));
    assert_eq!((&groups[0]["split"], &groups[1]["split"]), (&json!(true), &json!(false)), "it had one lane");

    // Taking back the turn of a knob of the second synth leaves it playing that part.
    let step: serde_json::Value = serde_json::from_str(&noot_storage::history(&path)[0]).unwrap();
    assert_eq!(step["modules"][0][1]["plays"], json!({"Part": 2}));
}

#[test]
fn a_muted_or_soloed_output_of_a_group_in_an_older_project_gives_that_to_its_group() {
    // In format 44 the output of a group was a box with buttons. Three groups, whose outputs
    // were muted, soloed and bypassed, and a synth outside them that was muted.
    let out = |name: &str, group: u64, switch: &str| {
        let mut out = json!({"kind": "noot.group-out", "name": name, "group": group});
        out[switch] = json!(true);
        out
    };
    let document = json!({
        "modules": [out("Out of drums", 7, "mute"), out("Out of pads", 8, "solo"), out("Out of keys", 9, "bypass"),
                    {"kind": "noot.synth", "name": "Lead", "mute": true}],
        "groups": [{"id": 7, "name": "Drums"}, {"id": 8, "name": "Pads"}, {"id": 9, "name": "Keys"}],
    });
    let path = scratch("output-switches");
    save(&path, &document).unwrap();
    Connection::open(&path).unwrap().execute("UPDATE meta SET value = '44' WHERE key = 'format'", []).unwrap();

    let document = open(&path).unwrap().document;
    let on = |list: &str, name: &str, switch: &str| named(&document, list, name)[switch] == json!(true);
    // The output is a connector with no buttons now, so the group has the switch.
    assert!(on("groups", "Drums", "mute") && !on("modules", "Out of drums", "mute"));
    assert!(on("groups", "Pads", "solo") && !on("modules", "Out of pads", "solo"));
    assert!(!on("groups", "Drums", "solo") && !on("groups", "Pads", "mute"), "each group has its own");
    // A bypassed output let its sound through, as it does now: the group is not bypassed.
    assert!(!on("groups", "Keys", "bypass") && !on("modules", "Out of keys", "bypass"));
    assert!(on("modules", "Lead", "mute"), "no other module is touched");
}

/// A project as format 46 saved it, from before the letters. A lead and a bass, each with a
/// pattern, and the lane of the bass is above the lane of the lead in the song. The pattern
/// of the lead has a parameter column for the cutoff of the lead and one for the level of the
/// bass. The pattern of the bass has a column for the cutoff of the lead too, and a column
/// of recorded moves, which names a controller and no module. One step of the history
/// changed the volume of a note from 40 to 7F.
fn from_before_the_letters(name: &str) -> PathBuf {
    use noot_storage::{Steps, save_with};
    let column =
        |module: u64, param: u64, cells: serde_json::Value| json!({"module": module, "param": param, "cells": cells});
    let notes = json!({"0": {"note": {"On": 60}, "volume": 127}, "4": {"note": {"On": 62}, "volume": 64}, "8": {"note": {"On": 64}}});
    let document = json!({
        "modules": [{"id": 1, "kind": "noot.out"}, {"id": 2, "kind": "noot.synth", "name": "Lead"},
                    {"id": 3, "kind": "noot.synth", "name": "Bass"}],
        "lanes": [{"module": 3}, {"module": 2}],
        "patterns": [
            {"id": 10, "module": 2, "tracks": [{"cells": notes}],
             "columns": [column(2, 5, json!({"0": 128})), column(3, 0, json!({"2": 255}))]},
            {"id": 11, "module": 3, "tracks": [{"cells": {"0": {"volume": 0}}}],
             "columns": [column(2, 5, json!({"4": 16})), column(99, 0, json!({"0": 1}))]},
        ],
    });
    let typed = |volume: u8| json!({"SetCells": {"pattern": 10, "track": 0, "cells": [[4, {"note": {"On": 62}, "volume": volume}]]}});
    let step = json!({"label": "Enter volume", "ops": [typed(127)], "inverses": [typed(64)]}).to_string();
    let path = scratch(name);
    save_with(&path, &document, Parts { history: Some(Steps { kept: 0, new: &[step] }), ..Default::default() })
        .unwrap();
    Connection::open(&path).unwrap().execute("UPDATE meta SET value = '46' WHERE key = 'format'", []).unwrap();
    path
}

#[test]
fn a_parameter_column_in_an_older_project_is_the_column_of_a_letter_that_moves_its_setting() {
    let document = open(&from_before_the_letters("old-columns")).unwrap().document;
    // A letter for each setting, from A on, in the order of the patterns and their columns.
    // It moves the setting across the whole travel of its knob, as a cell of the column did.
    let whole = json!({"Range": {"min": 0.0, "max": 1.0, "curve": "Linear", "inverse": false}});
    let moves = |module: u64, param: u64| json!([{"target": {"module": module, "param": param}, "how": whole}]);
    // Both patterns had a column for the cutoff of the lead: the bass has A first, because
    // its lane is the upper one.
    let letters = json!({"A": {"moves": moves(2, 5), "order": [3, 2]}, "B": {"moves": moves(3, 0), "order": [2]}});
    assert_eq!(document["letters"], letters);

    let patterns = document["patterns"].as_array().unwrap();
    assert_eq!(patterns[0]["letters"], json!({"A": {"0": 128}, "B": {"2": 255}}), "the cells are as they were");
    assert_eq!(patterns[0]["columns"], json!([]));
    assert_eq!(patterns[1]["letters"], json!({"A": {"4": 16}}));
    let recorded = json!([{"module": 99, "param": 0, "cells": {"0": 1}}]);
    assert_eq!(patterns[1]["columns"], recorded, "a column of recorded moves stays a column");
}

#[test]
fn a_volume_in_an_older_project_is_as_loud_on_the_scale_that_goes_to_ff() {
    let path = from_before_the_letters("old-volumes");
    let document = open(&path).unwrap().document;
    let cells = &document["patterns"][0]["tracks"][0]["cells"];
    assert_eq!((&cells["0"]["volume"], &cells["4"]["volume"]), (&json!(255), &json!(129)), "7F is FF, and 40 is 81");
    assert_eq!(cells["8"].get("volume"), None, "a note with no volume has none");
    assert_eq!(document["patterns"][1]["tracks"][0]["cells"]["0"]["volume"], json!(0));

    // The steps of the history too, so that undo puts back the volume that was heard.
    let step: serde_json::Value = serde_json::from_str(&noot_storage::history(&path)[0]).unwrap();
    assert_eq!(step["ops"][0]["SetCells"]["cells"][0][1]["volume"], json!(255));
    assert_eq!(step["inverses"][0]["SetCells"]["cells"][0][1]["volume"], json!(129));
}

#[test]
fn a_project_with_more_than_26_settings_in_parameter_columns_keeps_the_columns_of_the_others() {
    let columns: Vec<_> = (0..28).map(|param| json!({"module": 2, "param": param, "cells": {"0": param}})).collect();
    let document = json!({
        "modules": [{"id": 2, "kind": "noot.synth"}],
        "patterns": [{"id": 10, "module": 2, "tracks": [], "columns": columns}],
    });
    let path = scratch("many-columns");
    save(&path, &document).unwrap();
    Connection::open(&path).unwrap().execute("UPDATE meta SET value = '46' WHERE key = 'format'", []).unwrap();

    let document = open(&path).unwrap().document;
    let letters: Vec<&String> = document["letters"].as_object().unwrap().keys().collect();
    assert_eq!((letters.len(), letters[0].as_str(), letters[25].as_str()), (26, "A", "Z"));
    assert_eq!(document["letters"]["Z"]["moves"][0]["target"], json!({"module": 2, "param": 25}));
    let pattern = &document["patterns"][0];
    assert_eq!(pattern["letters"]["Z"], json!({"0": 25}));
    assert_eq!(pattern["columns"], json!([columns[26], columns[27]]), "the last two are parameter columns still");
}

#[test]
fn a_beat_slicer_in_an_older_project_opens_with_fifteen_empty_slots_after_its_one() {
    use noot_storage::{Steps, save_with};
    let a_loop = json!({"hash": "abc", "name": "loop"});
    let slicer = json!({"id": 2, "kind": "noot.slicer", "samples": [a_loop]});
    let document = json!({"modules": [slicer, {"id": 3, "kind": "noot.wavetable", "samples": [null]}]});
    // One step of the history put the slicer in.
    let put = json!({"label": "Add Beat slicer", "ops": [{"PutModule": {"module": slicer}}], "inverses": []});
    let path = scratch("old-slicer");
    let history = Some(Steps { kept: 0, new: &[put.to_string()] });
    save_with(&path, &document, Parts { history, ..Default::default() }).unwrap();
    Connection::open(&path).unwrap().execute("UPDATE meta SET value = '48' WHERE key = 'format'", []).unwrap();

    let sixteen = |module: &serde_json::Value| {
        let slots = module["samples"].as_array().unwrap();
        slots.len() == 16 && slots[0] == a_loop && slots[1..].iter().all(|slot| slot.is_null())
    };
    let document = open(&path).unwrap().document;
    assert!(sixteen(&document["modules"][0]), "{}", document["modules"][0]);
    assert_eq!(document["modules"][1]["samples"], json!([null]), "no other module gets more slots");
    // The steps of the history too, so that redo puts back a slicer that can be used.
    let step: serde_json::Value = serde_json::from_str(&noot_storage::history(&path)[0]).unwrap();
    assert!(sixteen(&step["ops"][0]["PutModule"]["module"]), "{step}");
}
