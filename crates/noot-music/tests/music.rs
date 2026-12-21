//! Keys, chords and their names, and how a note follows a chord.

use noot_music::{Chord, FAMILIES, Job, KINDS, Key, SCALES, Smart, fit, read_note, scale_named, shift};

fn chord(name: &str) -> Chord {
    name.parse().unwrap()
}

fn key(name: &str) -> Key {
    name.parse().unwrap()
}

const TRACKER: [&str; 12] = ["C-", "C#", "D-", "D#", "E-", "F-", "F#", "G-", "G#", "A-", "A#", "B-"];

/// A note as a tracker writes it: "C-4" is middle C, step 60.
fn step(name: &str) -> i32 {
    let name = name.replace('-', "");
    let (note, octave) = read_note(&name).unwrap();
    note as i32 + 12 * (octave.parse::<i32>().unwrap() + 1)
}

/// What is heard for each of these notes, written as a tracker writes them.
fn heard(smart: Smart, notes: &str) -> String {
    let name = |step: i32| format!("{}{}", TRACKER[step.rem_euclid(12) as usize], step.div_euclid(12) - 1);
    notes.split(' ').map(|note| name(smart.heard(step(note)))).collect::<Vec<_>>().join(" ")
}

/// A pattern written against one chord and heard under another, both in the key of A minor,
/// with each note kept close to where it was written.
fn from_to(from: &str, to: &str) -> Smart {
    Smart { from: chord(from), from_key: key("A minor"), to: chord(to), to_key: key("A minor"), close: true }
}

/// The pad of the mockups (A06, A08): written against A minor.
fn under(to: &str) -> Smart {
    from_to("Am", to)
}

fn every_chord() -> Vec<Chord> {
    let on = |root: &str| KINDS.iter().map(|kind| chord(&format!("{root}{}", kind.symbol))).collect::<Vec<_>>();
    ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"].iter().flat_map(|root| on(root)).collect()
}

fn every_key() -> Vec<Key> {
    (0..12).flat_map(|home| (0..SCALES.len()).map(move |scale| Key { home, scale })).collect()
}

#[test]
fn there_are_21_scales_in_three_families_of_seven() {
    assert_eq!(SCALES.len(), 21);
    for (family, name) in FAMILIES.iter().enumerate() {
        assert_eq!(SCALES.iter().filter(|scale| scale.family == family).count(), 7, "{name}");
    }
    for scale in &SCALES {
        assert_eq!(scale.notes[0], 0, "{} starts on its home note", scale.name);
        assert!(scale.notes.is_sorted_by(|a, b| a < b) && scale.notes[6] < 12, "{} goes up", scale.name);
    }
    let notes = |name: &str| SCALES[scale_named(name).unwrap()].notes;
    assert_eq!(notes("Major"), [0, 2, 4, 5, 7, 9, 11]);
    assert_eq!(notes("Minor"), [0, 2, 3, 5, 7, 8, 10]);
    assert_eq!(notes("Harmonic minor"), [0, 2, 3, 5, 7, 8, 11]);
    assert_eq!(notes("Phrygian dominant"), [0, 1, 4, 5, 7, 8, 10]);
    assert_eq!(notes("Melodic minor"), [0, 2, 3, 5, 7, 9, 11], "the same going up and coming down");
    assert_eq!(notes("Altered"), [0, 1, 3, 4, 6, 8, 10]);
}

#[test]
fn the_scales_of_a_family_are_the_same_notes_begun_on_another_of_them() {
    let sorted = |name: &str| {
        let mut notes = key(name).notes();
        notes.sort();
        notes
    };
    assert_eq!(sorted("D Dorian"), sorted("C major"));
    assert_eq!(sorted("A minor"), sorted("C major"));
    assert_eq!(sorted("E Phrygian dominant"), sorted("A harmonic minor"));
    assert_eq!(sorted("G# altered"), sorted("A melodic minor"));
}

#[test]
fn a_scale_is_found_by_any_of_its_names() {
    assert_eq!(scale_named("Aeolian"), scale_named("Minor"));
    assert_eq!(scale_named("natural minor"), scale_named("minor"));
    assert_eq!(scale_named("Blues"), None);
    let found = |typed: &str| SCALES.iter().filter(|scale| scale.matches(typed)).map(|s| s.name).collect::<Vec<_>>();
    assert_eq!(found("aeolian dom"), ["Mixolydian b6"]);
    assert_eq!(found("super locrian"), ["Altered diminished", "Altered"]);
    assert_eq!(found("ukrainian"), ["Dorian #4"]);
}

#[test]
fn a_key_names_its_notes_each_on_a_letter_of_its_own() {
    assert_eq!(key("B minor").note_names().join(" "), "B C# D E F# G A");
    assert_eq!(key("F minor").note_names().join(" "), "F G Ab Bb C Db Eb");
    assert_eq!(key("A harmonic minor").note_names().join(" "), "A B C D E F G#");
    assert_eq!(key("C altered diminished").note_names().join(" "), "C Db Eb Fb Gb Ab Bbb");
    // A home note between two letters has the name that gives the key fewer sharps and flats.
    assert_eq!(Key { home: 10, scale: scale_named("Minor").unwrap() }.name(), "Bb minor");
    assert_eq!(Key { home: 1, scale: scale_named("Minor").unwrap() }.name(), "C# minor");
    assert_eq!(Key { home: 1, scale: scale_named("Major").unwrap() }.name(), "Db major");
    // A note that is not in the key is a sharp, or a flat in a key with flats.
    assert_eq!(key("A minor").note_name(step("G#4")), "G#");
    assert_eq!(key("F minor").note_name(step("F#4")), "Gb");
}

#[test]
fn a_key_has_a_full_name_and_a_short_one_for_small_places() {
    for (name, short) in [("A minor", "A min"), ("D Dorian", "D dor"), ("E Phrygian dominant", "E phr dom")] {
        assert_eq!(key(name).name(), name);
        assert_eq!(key(name).short_name(), short);
    }
    assert_eq!(key("A Aeolian"), key("A minor"), "read by any name of its scale");
    assert!("H minor".parse::<Key>().is_err() && "A blues".parse::<Key>().is_err());
    for key in every_key() {
        assert_eq!(key.name().parse(), Ok(key), "{} is read back from its name", key.name());
    }
}

#[test]
fn a_key_moves_its_home_note_and_keeps_its_scale() {
    assert_eq!(key("A minor").moved(2), key("B minor"));
    assert_eq!(key("D Dorian").moved(-3), key("B Dorian"));
}

#[test]
fn a_chord_is_read_from_its_short_name_or_from_words() {
    assert_eq!(chord("E major"), chord("E"));
    assert_eq!(chord("C minor 7"), chord("Cm7"));
    assert_eq!(chord("F add6"), chord("F6"));
    assert_eq!(chord("CM7"), chord("Cmaj7"));
    assert_eq!(chord("am"), chord("Am"));
    assert_eq!(chord("Bb minor seventh"), chord("A#m7"));
    assert_eq!(chord("G/B").bass, Some(11));
    assert_eq!(chord("G/G").bass, None, "the root is the lowest note anyway");
    for not_a_chord in ["", "H", "Cfoo", "G/x"] {
        assert!(not_a_chord.parse::<Chord>().is_err(), "{not_a_chord}");
    }
    for chord in every_chord() {
        assert_eq!(chord.to_string().parse(), Ok(chord), "{chord} is read back from its name");
    }
}

#[test]
fn a_chord_has_a_job_for_each_of_its_notes() {
    let am7 = chord("Am7");
    let jobs: Vec<Option<Job>> =
        ["A-3", "C-4", "E-4", "G-4", "D-4"].iter().map(|note| am7.job_of(step(note))).collect();
    assert_eq!(jobs, [Some(Job::Root), Some(Job::Third), Some(Job::Fifth), Some(Job::Seventh), None]);
    assert_eq!(Job::Third.name(), "third");
    assert_eq!(chord("Am").words(None), "A minor triad");
}

#[test]
fn a_chord_names_its_notes_by_their_jobs() {
    let notes = |name: &str| chord(name).note_names(None).join(" ");
    assert_eq!(notes("Fm7"), "F Ab C Eb");
    assert_eq!(notes("E"), "E G# B");
    assert_eq!(notes("Bdim7"), "B D F Ab");
    assert_eq!(notes("Csus4"), "C F G");
    // A root between two letters has the name that gives the chord fewer sharps and flats.
    assert_eq!(chord("C#").to_string(), "Db");
    assert_eq!(chord("Dbm").to_string(), "C#m");
    assert_eq!(chord("A#/D").to_string(), "Bb/D");
    // In a key that has the root, the root is named as the key names it.
    assert_eq!(chord("D#").name(Some(key("B major"))), "D#");
    assert_eq!(chord("D#").name(Some(key("Bb major"))), "Eb");
}

#[test]
fn a_chord_moves_its_root_and_keeps_its_kind() {
    assert_eq!(chord("E").moved(2), chord("F#"));
    assert_eq!(chord("Am7/G").moved(-2), chord("Gm7/F"));
}

#[test]
fn a_key_has_a_chord_on_each_of_its_notes_with_a_numeral() {
    let chords = |name: &str| {
        let key = key(name);
        let named = key.chords().map(|chord| format!("{} {}", chord.name(Some(key)), key.numeral(chord)));
        named.join(", ")
    };
    assert_eq!(chords("A minor"), "Am i, Bdim ii°, C III, Dm iv, Em v, F VI, G VII");
    assert_eq!(chords("C major"), "C I, Dm ii, Em iii, F IV, G V, Am vi, Bdim vii°");
    assert_eq!(chords("B minor"), "Bm i, C#dim ii°, D III, Em iv, F#m v, G VI, A VII");
    assert_eq!(chords("A harmonic minor"), "Am i, Bdim ii°, Caug III+, Dm iv, E V, F VI, G#dim vii°");
    for key in every_key() {
        for (degree, chord) in key.chords().into_iter().enumerate() {
            assert!(key.holds_chord(chord), "{chord} is made of notes of {key}");
            assert_eq!(chord.root, key.notes()[degree]);
            assert!(["", "m", "dim", "aug"].contains(&chord.kind().symbol), "{chord} in {key} is a triad");
        }
    }
}

#[test]
fn any_chord_has_a_numeral_in_a_key() {
    let numeral = |key_name: &str, name: &str| key(key_name).numeral(chord(name));
    assert_eq!(numeral("C major", "Dm7"), "ii7");
    assert_eq!(numeral("C major", "G7"), "V7");
    assert_eq!(numeral("C major", "Cmaj7"), "Imaj7");
    assert_eq!(numeral("A minor", "E"), "V", "a major chord where the key has a minor one");
    assert_eq!(numeral("A minor", "Bb"), "bII", "the flat of the note of the key above it");
    assert_eq!(numeral("A harmonic minor", "G"), "bVII");
    assert_eq!(numeral("A harmonic minor", "F#dim"), "#vi°", "the sharp of the note of the key below it");
}

#[test]
fn a_chord_with_a_note_that_the_key_has_not_is_outside_the_key() {
    assert!(key("A minor").holds_chord(chord("F")));
    assert!(!key("A minor").holds_chord(chord("E")), "G# is not in A minor");
    assert!(key("A harmonic minor").holds_chord(chord("E")));
}

#[test]
fn a_chord_outside_the_key_is_played_in_the_nearest_key_that_holds_it() {
    assert_eq!(fit(chord("F"), key("A minor")), key("A minor"));
    assert_eq!(fit(chord("E"), key("A minor")), key("A harmonic minor"));
    assert_eq!(fit(chord("F#"), key("B minor")), key("B harmonic minor"));
    assert_eq!(fit(chord("Bb"), key("A minor")), key("A Phrygian"));
    assert_eq!(fit(chord("F#"), key("A minor")), key("A altered diminished"));
    // No scale on A has both A# and B: the home note gives way.
    let far = fit(chord("Bmaj7"), key("A minor"));
    assert!(far.holds_chord(chord("Bmaj7")) && far.home != key("A minor").home, "{far}");
    for chord in every_chord() {
        assert!(fit(chord, key("A minor")).holds_chord(chord), "{chord}");
    }
}

#[test]
fn shift_is_the_shorter_way_from_one_root_to_the_other() {
    let am = chord("Am");
    assert_eq!(shift(am, chord("F")), -4);
    assert_eq!(shift(am, chord("C")), 3);
    assert_eq!(shift(am, chord("G")), -2);
    assert_eq!(shift(am, chord("A7")), 0);
    assert_eq!(shift(am, chord("D#")), 6, "half an octave is up");
}

#[test]
fn a_note_of_the_chord_keeps_its_job_under_another_chord() {
    // Root, third and fifth of A minor, as in bar 9 of the pad.
    assert_eq!(heard(under("F"), "A-3 C-4 E-4"), "F-3 A-3 C-4");
    assert_eq!(heard(under("C"), "A-3 C-4 E-4"), "C-4 E-4 G-4");
    assert_eq!(heard(under("G"), "A-3 C-4 E-4"), "G-3 B-3 D-4");
}

#[test]
fn a_passing_note_keeps_its_distance_in_notes_of_the_key_from_the_chord_note_below_it() {
    // The top line: the fifth, a passing note one step above the third, the third, the root.
    let top_line = "E-5 D-5 C-5 A-4";
    assert_eq!(heard(under("Am"), top_line), top_line);
    assert_eq!(heard(under("F"), top_line), "C-5 B-4 A-4 F-4");
    assert_eq!(heard(under("C"), top_line), "G-5 F-5 E-5 C-5");
    assert_eq!(heard(under("G"), top_line), "D-5 C-5 B-4 G-4");
    // A note that is not in the key either keeps what it is above the note of the key below it.
    assert_eq!(heard(under("C"), "D#5"), "F#5");
}

#[test]
fn a_note_is_put_in_the_octave_nearest_to_where_it_was_written() {
    assert_eq!(heard(under("F"), "E-5"), "C-5", "4 semitones down, not 8 up");
    // Without it a note goes the way the root goes. The seventh of Am7 becomes the root of
    // D, which is above it, and the root went up.
    let close = from_to("Am7", "D");
    assert_eq!(heard(close, "G-4"), "D-4");
    assert_eq!(heard(Smart { close: false, ..close }, "G-4"), "D-5");
}

#[test]
fn a_job_the_new_chord_has_not_goes_to_its_nearest_note() {
    assert_eq!(heard(from_to("Am7", "F"), "G-4"), "F-4", "the seventh, to the root above where it would be");
    assert_eq!(heard(from_to("Asus4", "C"), "D-4"), "E-4", "the fourth, to the third");
    assert_eq!(heard(from_to("Am6", "G"), "F#4"), "D-4", "the sixth, to the fifth");
}

#[test]
fn under_a_chord_outside_the_key_passing_notes_use_the_key_that_fits_the_chord() {
    // E major is outside A minor: its notes are those of A harmonic minor, which has G#.
    assert_eq!(heard(under("E"), "E-5 D-5 C-5 A-4"), "B-4 A-4 G#4 E-4");
    // Two notes of the key above the root. In A minor that would be G.
    assert_eq!(heard(from_to("A5", "E"), "C-4"), "G#3");
    assert_eq!(heard(from_to("A5", "E5"), "C-4"), "G-3", "E with no third is inside A minor");
}

#[test]
fn under_the_chord_and_key_it_was_written_in_every_note_is_heard_as_written() {
    let keys = ["A minor", "C major", "F# Lydian dominant", "Eb harmonic minor"].map(key);
    for chord in every_chord() {
        for key in keys {
            for close in [true, false] {
                let same = Smart { from: chord, from_key: key, to: chord, to_key: key, close };
                for step in 48..72 {
                    assert_eq!(same.heard(step), step, "{chord} in {key}");
                }
            }
        }
    }
}

#[test]
fn a_note_of_the_chord_is_always_heard_as_a_note_of_the_new_chord() {
    let a_minor = key("A minor");
    for from in every_chord() {
        for to in every_chord() {
            let smart = Smart { from, from_key: a_minor, to, to_key: a_minor, close: true };
            for step in 60..72 {
                let Some(job) = from.job_of(step) else { continue };
                let heard = smart.heard(step);
                assert!(to.job_of(heard).is_some(), "{from} to {to}: {step} is heard as {heard}");
                if to.kind().note(job).is_some() {
                    assert_eq!(to.job_of(heard), Some(job), "{from} to {to}: the {} stays", job.name());
                }
                assert!((-5..=6).contains(&(heard - step)), "{from} to {to}: {step} jumps to {heard}");
            }
        }
    }
}

#[test]
fn a_passing_note_stays_above_the_chord_note_it_was_written_above() {
    let a_minor = key("A minor");
    for to in every_chord() {
        for close in [true, false] {
            let smart = Smart { from: chord("Am"), from_key: a_minor, to, to_key: a_minor, close };
            for (below, passing) in [("A-3", "B-3"), ("C-4", "D-4"), ("E-4", "F-4"), ("E-4", "G-4"), ("E-4", "G#4")] {
                assert!(smart.heard(step(passing)) > smart.heard(step(below)), "{passing} under {to}");
            }
        }
    }
}

#[test]
fn chords_and_keys_are_saved_as_their_names() {
    assert_eq!(serde_json::to_string(&chord("F#m7")).unwrap(), "\"F#m7\"");
    assert_eq!(serde_json::to_string(&key("A minor")).unwrap(), "\"A minor\"");
    assert_eq!(serde_json::from_str::<Chord>("\"Am7/G\"").unwrap(), chord("Am7/G"));
    assert_eq!(serde_json::from_str::<Key>("\"E Phrygian dominant\"").unwrap(), key("E Phrygian dominant"));
    assert!(serde_json::from_str::<Chord>("\"Xm\"").is_err());
}
