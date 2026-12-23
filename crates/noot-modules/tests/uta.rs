//! UtaNoot, played on its own through the table the engine uses, with a small bank that is
//! made here: tones stand for its vowels and bursts of noise for its consonants.
// Tests are not real-time code.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

use noot_dsp::found;
use noot_module_api::host::Instance;
use noot_module_api::*;
use noot_modules::{Uta, uta};
use noot_sung::bank::Names;
use std::collections::BTreeMap;

const RATE: f64 = 48_000.0;
const CHUNK: usize = 64;
/// The bank was recorded at this rate, at the A below middle C.
const RECORDED: f64 = 44_100.0;
const A3: i32 = 57;
const A3_HZ: f64 = 220.0;
/// A step of the lines is an eighth of a second.
const STEP: usize = 6000;

fn table() -> &'static ModuleTable {
    noot_module_api::table::<Uta>()
}

/// So many ms as frames of the bank.
fn ms(ms: f64) -> usize {
    (ms * 0.001 * RECORDED) as usize
}

/// A vowel of the bank: a tone with one overtone that is strong. "a" has the third and "i"
/// has the sixth, so that the two can be told apart at the pitch they were recorded at.
fn vowel(name: char, hz: f64, frames: usize) -> Vec<f32> {
    let strong = if name == 'a' { 3.0 } else { 6.0 };
    let wave = |n: usize, times: f64| (std::f64::consts::TAU * hz * times * n as f64 / RECORDED).sin();
    (0..frames).map(|n| (0.3 * wave(n, 1.0) + 0.2 * wave(n, strong)) as f32).collect()
}

/// A consonant of the bank: noise with no pitch.
fn noise(frames: usize) -> Vec<f32> {
    let mut luck = 12345u32;
    let mut next = || {
        luck = luck.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (luck >> 8) as f32 / 8_388_608.0 - 1.0
    };
    (0..frames).map(|_| 0.3 * next()).collect()
}

/// A bank as the module is handed it.
#[derive(Default)]
struct Bank {
    data: Vec<f32>,
    numbers: Vec<f64>,
    marks: Vec<f64>,
    /// The name of each thing it can sing, with the number of the first of its pieces.
    names: Vec<(&'static str, f64)>,
    breath: u32,
}

impl Bank {
    /// Adds a piece. It starts `from` ms into its recording. From there, `fixed` ms of it are
    /// sung as recorded and the rest is held, `on_the_note` ms of it come before the note, and
    /// `fade` ms are faded in. `keys` are the notes it is sung for, and `more` says how many
    /// pieces after it are the same thing for other notes.
    fn piece(
        &mut self,
        sound: Vec<f32>,
        [from, fixed, on_the_note, fade]: [f64; 4],
        keys: (u8, u8),
        more: usize,
    ) -> f64 {
        let (number, recording) = (self.numbers.len() / piece::FIELDS, self.data.len());
        let start = recording + ms(from);
        let mut numbers = [0.0; piece::FIELDS];
        numbers[piece::START] = start as f64;
        numbers[piece::END] = (recording + sound.len()) as f64;
        numbers[piece::HELD_FROM] = (start + ms(fixed)) as f64;
        numbers[piece::ON_THE_NOTE] = (start + ms(on_the_note)) as f64;
        numbers[piece::FADE] = ms(fade) as f64;
        (numbers[piece::KEY_LOW], numbers[piece::KEY_HIGH]) = (keys.0 as f64, keys.1 as f64);
        numbers[piece::MORE] = more as f64;
        self.numbers.extend(numbers);
        self.marks.extend(found::find(&sound, RECORDED).marks.iter().map(|mark| recording as f64 + mark));
        self.data.extend(sound);
        self.data.extend(vec![0.0; ms(50.0)]);
        number as f64
    }

    fn named(mut self, name: &'static str, first: f64) -> Self {
        self.names.push((name, first));
        self
    }
}

/// A consonant and then a vowel: 40 ms of noise, and the vowel for 300 ms.
fn syllable(name: char, hz: f64) -> Vec<f32> {
    noise(ms(40.0)).into_iter().chain(vowel(name, hz, ms(300.0))).collect()
}

/// The bank of the tests: the syllables "ka" and "ki", the vowels "a" and "i" from silence,
/// the join from "a" to "i", an "a" that ends, and a breath. "ki" was recorded twice: at A3
/// for the notes up to E4, and an octave higher for the notes above.
fn bank() -> Bank {
    let mut bank = Bank { breath: piece::NONE, ..Bank::default() };
    let all = (0, 127);
    let ka = bank.piece(syllable('a', A3_HZ), [0.0, 100.0, 40.0, 10.0], all, 0);
    let ki = bank.piece(syllable('i', A3_HZ), [0.0, 100.0, 40.0, 10.0], (0, 64), 1);
    bank.piece(syllable('i', 2.0 * A3_HZ), [0.0, 100.0, 40.0, 10.0], (65, 127), 0);
    let a = bank.piece(vowel('a', A3_HZ, ms(300.0)), [0.0, 60.0, 0.0, 0.0], all, 0);
    let i = bank.piece(vowel('i', A3_HZ, ms(300.0)), [0.0, 60.0, 0.0, 0.0], all, 0);
    // The first 200 ms of the recording are "a", and the rest is "i". The piece starts 50 ms
    // in, as a join of two vowels does in a bank: the first vowel is sounding already.
    let a_to_i: Vec<f32> = vowel('a', A3_HZ, ms(200.0)).into_iter().chain(vowel('i', A3_HZ, ms(250.0))).collect();
    let a_i = bank.piece(a_to_i, [50.0, 200.0, 150.0, 60.0], all, 0);
    // An "a" that dies away over 100 ms.
    let ending: Vec<f32> =
        vowel('a', A3_HZ, ms(100.0)).iter().enumerate().map(|(n, x)| x * (1.0 - n as f32 / ms(100.0) as f32)).collect();
    let a_end = bank.piece(ending, [0.0, 100.0, 0.0, 30.0], all, 0);
    bank.named("ka", ka).named("ki", ki).named("- a", a).named("- i", i).named("a i", a_i).named("a -", a_end)
}

/// A bank with the vowels "a" and "i" by themselves, and nothing that joins them.
fn plain() -> Bank {
    let mut bank = Bank { breath: piece::NONE, ..Bank::default() };
    let a = bank.piece(vowel('a', A3_HZ, ms(300.0)), [0.0, 60.0, 0.0, 0.0], (0, 127), 0);
    let i = bank.piece(vowel('i', A3_HZ, ms(300.0)), [0.0, 60.0, 0.0, 0.0], (0, 127), 0);
    bank.named("a", a).named("i", i)
}

/// A bank of English sounds: the "a" of "at" after a silence, the join from it to a "t", and
/// "ta". A "t" is a silence and then a short burst, as it is in a voice: the join ends in
/// the silence, and "ta" starts with the burst. The other vowels are there by name only, so
/// that the names are read as English.
fn english() -> Bank {
    let mut bank = Bank { breath: piece::NONE, ..Bank::default() };
    let all = (0, 127);
    let a = bank.piece(vowel('a', A3_HZ, ms(300.0)), [0.0, 60.0, 0.0, 0.0], all, 0);
    // 150 ms of the vowel, which joins it to a vowel before it, and then 60 ms of silence.
    let a_to_t: Vec<f32> = vowel('a', A3_HZ, ms(150.0)).into_iter().chain(vec![0.0; ms(60.0)]).collect();
    let a_t = bank.piece(a_to_t, [0.0, 190.0, 150.0, 60.0], all, 0);
    // 10 ms of burst, 20 ms more of silence, and the vowel.
    let burst = noise(ms(10.0)).into_iter().chain(vec![0.0; ms(20.0)]);
    let ta: Vec<f32> = burst.chain(vowel('a', A3_HZ, ms(300.0))).collect();
    let ta = bank.piece(ta, [0.0, 90.0, 30.0, 10.0], all, 0);
    let bank = bank.named("- {", a).named("{ t", a_t).named("t{", ta);
    let by_name_only = ["- i", "- I", "- E", "- A", "- O", "- U", "- u", "- V"];
    by_name_only.into_iter().fold(bank, |bank, name| bank.named(name, piece::NONE as f64))
}

/// The bank, with an "a" that takes 400 ms to die away. Half of that comes after the end of
/// its note.
fn with_a_long_end(mut bank: Bank) -> Bank {
    let dies = |(n, x): (usize, &f32)| x * (1.0 - n as f32 / ms(400.0) as f32);
    let ending: Vec<f32> = vowel('a', A3_HZ, ms(400.0)).iter().enumerate().map(dies).collect();
    let end = bank.piece(ending, [0.0, 400.0, 200.0, 100.0], (0, 127), 0);
    bank.names.retain(|(name, _)| *name != "a -");
    bank.named("a -", end)
}

/// The bank, with the syllable "su": 40 ms of noise and then a vowel.
fn with_su(mut bank: Bank) -> Bank {
    let su = bank.piece(syllable('i', A3_HZ), [0.0, 100.0, 40.0, 10.0], (0, 127), 0);
    bank.named("su", su)
}

fn with_a_breath(mut bank: Bank) -> Bank {
    bank.breath = bank.piece(noise(ms(200.0)), [0.0, 200.0, 0.0, 0.0], (0, 127), 0) as u32;
    bank
}

fn event(kind: u32, note: u32, step: i32, velocity: f32) -> Event {
    let pitch = 440.0 * 2f64.powf((step - 69) as f64 / 12.0);
    Event { offset: 0, kind, note, step, pitch, velocity }
}

fn on(step: i32) -> Event {
    event(NOTE_ON, step as u32, step, 1.0)
}

fn off(step: i32) -> Event {
    event(NOTE_OFF, step as u32, step, 0.0)
}

/// What the module is given to play.
struct Play {
    bank: Option<Bank>,
    params: Vec<f32>,
    events: Vec<(usize, Event)>,
    /// The line of words in each slot, and the slots that are sung one syllable for each note.
    words: Vec<String>,
    by_note: Vec<usize>,
}

impl Play {
    fn new(bank: Bank) -> Self {
        let params = table().descriptor.params.as_slice().iter().map(|p| p.default).collect();
        Self { bank: Some(bank), params, events: Vec::new(), words: Vec::new(), by_note: Vec::new() }
    }

    fn words(mut self, slot: usize, text: &str) -> Self {
        self.words.resize(self.words.len().max(slot + 1), String::new());
        self.words[slot] = text.into();
        self
    }

    fn set(mut self, param: usize, value: f32) -> Self {
        self.params[param] = value;
        self
    }

    /// With no wobble and no drift of the pitch, so that an overtone stays where it is.
    fn steady(self) -> Self {
        self.set(uta::VIBRATO, 0.0).set(uta::DRIFT, 0.0)
    }

    fn at(mut self, frame: usize, event: Event) -> Self {
        self.events.push((frame, event));
        self
    }

    /// The left side of what it sings over `frames`.
    fn run(&self, frames: usize) -> Vec<f32> {
        let table = table();
        let mut module = Instance::new(table, RATE, CHUNK).unwrap();
        let none = Bank::default();
        let bank = self.bank.as_ref().unwrap_or(&none);
        // The program reads the words for the bank, and the module is handed the notes to sing.
        let named: Vec<(&str, usize)> = bank.names.iter().map(|(name, _)| (*name, 0)).collect();
        let names = Names::new(&named);
        let line = |slot: usize| {
            let text = self.words.get(slot).map_or("", String::as_str);
            let alone = self.by_note.contains(&slot);
            let language = noot_sung::Language::of(self.params[uta::LANGUAGE]);
            let sung = noot_sung::bank::read(text, &BTreeMap::new(), &names, 0, alone, language);
            (sung.numbers(|group| bank.names[group as usize].1), sung.reading.before as u32)
        };
        let lines: Vec<(Vec<f64>, u32)> = (0..text_slots(table.parts.as_slice())).map(line).collect();
        let raw = |(numbers, before): &(Vec<f64>, u32)| RawSung {
            numbers: numbers.as_ptr(),
            count: (numbers.len() / sung::FIELDS) as u32,
            before: *before,
        };
        let text: Vec<RawSung> = lines.iter().map(raw).collect();
        let samples =
            [RawSample { data: bank.data.as_ptr(), frames: bank.data.len() as u32, channels: 1, rate: RECORDED }];
        let pieces = RawPieces {
            numbers: bank.numbers.as_ptr(),
            count: (bank.numbers.len() / piece::FIELDS) as u32,
            marks: bank.marks.as_ptr(),
            n_marks: bank.marks.len() as u32,
            breath: bank.breath,
        };
        let mut left = Vec::new();
        for start in (0..frames).step_by(CHUNK) {
            let n = CHUNK.min(frames - start);
            let events: Vec<Event> = self
                .events
                .iter()
                .filter(|(frame, _)| (start..start + n).contains(frame))
                .map(|(frame, e)| Event { offset: (frame - start) as u32, ..*e })
                .collect();
            let mut output = vec![0.0; 2 * n];
            let outputs = [output.as_mut_ptr()];
            let mut meters = [0.0f32; 1];
            let chunk = RawProcess {
                frames: n as u32,
                n_events: events.len() as u32,
                inputs: std::ptr::null(),
                outputs: outputs.as_ptr(),
                events: events.as_ptr(),
                params: self.params.as_ptr(),
                samples: samples.as_ptr(),
                loops: std::ptr::null(),
                slices: std::ptr::null(),
                meters: meters.as_mut_ptr(),
                zones: std::ptr::null(),
                sent: std::ptr::null_mut(),
                text: text.as_ptr(),
                sound_in: std::ptr::null(),
                late: 0,
                asked: std::ptr::null_mut(),
                song: std::ptr::null(),
                voice: std::ptr::null(),
                scale: std::ptr::null(),
                pieces: if self.bank.is_some() { &pieces } else { std::ptr::null() },
                behind: 0,
            };
            assert!(module.process(&chunk));
            left.extend_from_slice(&output[..n]);
        }
        left
    }
}

/// How strong a tone of this pitch is in a sound.
fn tone(sound: &[f32], hz: f64) -> f32 {
    let turn = |n: usize| std::f64::consts::TAU * hz * n as f64 / RATE;
    let sum = |wave: fn(f64) -> f64| sound.iter().enumerate().map(|(n, x)| *x as f64 * wave(turn(n))).sum::<f64>();
    (2.0 * sum(f64::sin).hypot(sum(f64::cos)) / sound.len() as f64) as f32
}

fn peak(sound: &[f32]) -> f32 {
    sound.iter().fold(0.0, |most, x| most.max(x.abs()))
}

/// The sharpest corner in a sound. A click has one that the sound around it does not.
fn sharpest(sound: &[f32]) -> f32 {
    sound.windows(3).map(|w| (w[2] - 2.0 * w[1] + w[0]).abs()).fold(0.0, f32::max)
}

fn hz_of(note: i32) -> f64 {
    440.0 * 2f64.powf((note - 69) as f64 / 12.0)
}

/// The note a sound is sung at, as the program's own listener hears it.
fn sung_at(sound: &[f32]) -> f32 {
    let mut pitches: Vec<f32> = found::find(sound, RATE).pitch.into_iter().filter(|pitch| *pitch > 0.0).collect();
    pitches.sort_by(f32::total_cmp);
    pitches.get(pitches.len() / 2).copied().unwrap_or(0.0)
}

/// How strong the overtone of "a" and that of "i" are in a sound that is sung at A3.
fn a_and_i(sound: &[f32]) -> (f32, f32) {
    (tone(sound, 3.0 * A3_HZ), tone(sound, 6.0 * A3_HZ))
}

#[test]
fn a_note_sings_its_piece_at_the_pitch_of_the_note_and_not_at_the_one_it_was_recorded_at() {
    for note in [48, A3, 60, 67] {
        let sound = Play::new(bank()).words(0, "a").at(0, on(note)).run(24_000);
        assert!(
            (sung_at(&sound[4800..]) - note as f32).abs() < 0.3,
            "note {note}: sung at {}",
            sung_at(&sound[4800..])
        );
    }
}

#[test]
fn the_held_part_of_a_piece_is_made_as_long_as_the_key_is_held() {
    // The piece is 300 ms long. The key is held for two seconds.
    let sound = Play::new(bank()).words(0, "a").at(0, on(A3)).at(96_000, off(A3)).run(144_000);
    let while_held: Vec<f32> = (1..10).map(|tenth| peak(&sound[tenth * 9600..][..4800])).collect();
    assert!(while_held.iter().all(|level| *level > 0.05), "it sounds for as long as the key is held: {while_held:?}");
    assert!((sung_at(&sound[48_000..96_000]) - A3 as f32).abs() < 0.2);
    assert!(peak(&sound[139_200..]) < 0.01, "and has died away 900 ms after the key was let go");
}

#[test]
fn the_consonant_of_a_piece_is_sung_as_it_was_recorded_before_its_vowel() {
    let sound = Play::new(bank()).words(0, "ka").at(0, on(A3)).run(24_000);
    // The noise of the "k" is 40 ms long: 1920 frames here.
    let (k, a) = (&sound[240..1680], &sound[4800..14_400]);
    assert!(peak(k) > 0.02, "the consonant sounds: {}", peak(k));
    assert!(tone(k, A3_HZ) < 0.2 * peak(k), "and it has no pitch");
    assert!(tone(a, A3_HZ) > 0.03 && tone(a, 3.0 * A3_HZ) > 0.02, "the vowel comes after it");
}

#[test]
fn the_consonants_setting_turns_the_parts_with_no_pitch_up_and_down() {
    let k = |consonants: f32| {
        let play = Play::new(bank()).words(0, "ka").set(uta::CONSONANTS, consonants).at(0, on(A3));
        let sound = play.run(24_000);
        (peak(&sound[240..1680]), tone(&sound[4800..14_400], A3_HZ))
    };
    let (as_recorded, quiet) = (k(0.8), k(0.4));
    assert!((quiet.0 / as_recorded.0 - 0.5).abs() < 0.1, "the consonant is half as loud: {quiet:?} {as_recorded:?}");
    assert!((quiet.1 / as_recorded.1 - 1.0).abs() < 0.05, "and the vowel is as it was");
    assert!(k(0.0).0 < 0.002, "at nothing only the vowel is left");
}

#[test]
fn a_line_sings_each_syllable_so_that_its_vowel_lands_on_its_step() {
    // "ka" for four steps and then "ki": the "i" is due half a second after the "a".
    let sound = Play::new(bank()).words(0, "ka[:4]ki[:4]").at(0, on(A3)).run(60_000);
    // The first vowel comes after its consonant, 40 ms late, and the steps are counted from the key.
    let due = 4 * STEP;
    let (a_before, i_before) = a_and_i(&sound[due - 9600..due - 4800]);
    assert!(a_before > 4.0 * i_before, "before it, the first syllable is held: {a_before} {i_before}");
    let k = &sound[due - 1680..due - 240];
    assert!(tone(k, A3_HZ) < 0.3 * peak(k) && peak(k) > 0.02, "the consonant of the second comes just before its step");
    let (a_after, i_after) = a_and_i(&sound[due + 2400..due + 9600]);
    assert!(i_after > 4.0 * a_after, "and its vowel is there from the step on: {a_after} {i_after}");
}

#[test]
fn a_piece_is_faded_into_the_one_before_it_so_the_voice_does_not_stop_between_them() {
    // "a" and then "i", joined by the piece of the bank that goes from one to the other. Each
    // length of a step puts the join at another place in the turn of the wave. The piece that
    // comes in is lined up with the one that goes out, or at some of them the two would cancel.
    for step in [125.0, 126.0, 127.0, 128.0, 129.0] {
        let play = Play::new(bank()).steady().set(uta::STEP, step).words(0, "a[:4]i[:4]").at(0, on(A3));
        let sound = play.run(60_000);
        let due = (4.0 * step * 48.0) as usize;
        let around: Vec<f32> = (0..18).map(|n| peak(&sound[due - 9600 + n * 480..][..480])).collect();
        let quietest = around.iter().fold(1.0f32, |a, b| a.min(*b));
        let loudest = around.iter().fold(0.0f32, |a, b| a.max(*b));
        assert!(quietest > 0.85 * loudest, "a step of {step} ms: no dip at the join: {quietest} {loudest}");
        let (a, i) = a_and_i(&sound[due + 4800..due + 14_400]);
        assert!(i > 4.0 * a, "and the second vowel is the one that is held after it: {a} {i}");
    }
}

#[test]
fn the_start_of_a_piece_is_sung_over_the_note_before_it_at_the_pitch_of_that_note() {
    // The join from "a" to "i" starts 150 ms before the "i" is due. The pitch does not go
    // to the second note until then.
    let sound = Play::new(bank()).steady().words(0, "a[A3:4]i[E4:4]").at(0, on(60)).run(60_000);
    let due = 4 * STEP;
    let (a3, e4) = (hz_of(57), hz_of(64));
    let before = &sound[due - 6000..due - 3360];
    assert!(tone(before, a3) > 4.0 * tone(before, e4), "{} {}", tone(before, a3), tone(before, e4));
    let after = &sound[due + 2400..due + 9600];
    assert!(tone(after, e4) > 4.0 * tone(after, a3), "{} {}", tone(after, e4), tone(after, a3));
}

#[test]
fn consonants_at_the_end_of_a_short_note_do_not_make_the_next_note_late() {
    // "at" three times, a step each: an eighth of a second. The join from the vowel to the
    // "t" is 190 ms long as it was recorded, which is longer than the note. The start of it
    // is left out, so that the "t" is over when the next vowel is due. The "ta" that comes
    // after it starts where the join is due, with all of its burst.
    let sound = Play::new(english()).steady().words(0, "at[:1] at[:1] at[:4]").at(0, on(A3)).run(36_000);
    for due in [STEP, 2 * STEP] {
        // The burst is from 30 ms to 20 ms before the step, and the silence after it.
        let (burst, silence) = (&sound[due - 1440..due - 960], &sound[due - 840..due - 120]);
        assert!(peak(burst) > 0.05, "the burst of the \"t\" before the step at {due}: {}", peak(burst));
        assert!(peak(silence) < 0.2 * peak(burst), "and its silence: {}", peak(silence));
        let vowel = &sound[due + 480..due + 2880];
        assert!(tone(vowel, A3_HZ) > 0.03, "and the vowel is there from the step on: {}", tone(vowel, A3_HZ));
    }
}

#[test]
fn a_long_end_of_a_note_before_a_pause_does_not_make_the_next_note_late() {
    // The "a" is two steps long and the pause is one. The end of the "a" would ring for
    // 200 ms more, which is longer than the pause: the "ki" cuts it off.
    let sound = Play::new(with_a_long_end(bank())).steady().words(0, "a[:2]. ki[:4]").at(0, on(A3)).run(40_000);
    let due = 3 * STEP;
    let (k, i) = (&sound[due - 1800..due - 240], &sound[due + 1200..due + 6000]);
    assert!(peak(k) > 0.02 && tone(k, A3_HZ) < 0.3 * peak(k), "the \"k\" comes just before the step");
    let (a_left, i_sung) = a_and_i(i);
    assert!(i_sung > 0.02 && i_sung > 4.0 * a_left, "and the \"i\" is sung from the step on: {a_left} {i_sung}");
}

#[test]
fn what_comes_after_the_held_sound_of_a_note_is_over_where_the_note_ends_before_a_pause() {
    // In English, "ice" is sung by this bank as "a", the join from "a" to "i", and "su", in
    // one note that is held on the "a". The note is four steps long and a pause of one step
    // follows. The "s" comes just before the end of the note, as it does before another
    // note. Sung after the note, it would run into the pause and make the next word late.
    let play = Play::new(with_su(bank())).steady().set(uta::LANGUAGE, 1.0).words(0, "ice[:4]. ki[:4]");
    let sound = play.at(0, on(A3)).run(60_000);
    let (a, i) = a_and_i(&sound[STEP..2 * STEP]);
    assert!(a > 4.0 * i, "the note is held on its \"a\": {a} {i}");
    let over = 4 * STEP;
    let s = &sound[over - 1680..over - 240];
    assert!(peak(s) > 0.02 && tone(s, A3_HZ) < 0.3 * peak(s), "the \"s\" comes just before the note ends");
    let due = 5 * STEP;
    let (k, i) = (&sound[due - 1800..due - 240], &sound[due + 1200..due + 6000]);
    assert!(peak(k) > 0.02 && tone(k, A3_HZ) < 0.3 * peak(k), "the \"k\" of the next word comes just before its step");
    let (a_left, i_sung) = a_and_i(i);
    assert!(i_sung > 0.02 && i_sung > 4.0 * a_left, "and its \"i\" is sung from the step on: {a_left} {i_sung}");
}

#[test]
fn a_piece_that_comes_in_fast_over_another_does_not_click() {
    // An "i" straight after an "a". The bank has no join of the two, so the "i" comes in
    // over the "a" in 5 ms: that is shorter than one turn of the voice.
    let sound = Play::new(plain()).steady().words(0, "a[:2]i[:2]").at(0, on(A3)).run(30_000);
    let due = 2 * STEP;
    let (a, i) = (&sound[due - 4800..due - 2400], &sound[due + 2400..due + 4800]);
    assert!(a_and_i(a).0 > 0.02 && a_and_i(i).1 > 0.02, "\"a\" and then \"i\": {:?} {:?}", a_and_i(a), a_and_i(i));
    let join = sharpest(&sound[due - 2400..due + 2400]);
    assert!(join < 1.5 * sharpest(a).max(sharpest(i)), "{join} against {} and {}", sharpest(a), sharpest(i));
}

#[test]
fn the_last_piece_of_a_line_is_sung_to_its_end_and_then_the_voice_stops() {
    // "a" for two steps, and then the piece of the bank in which an "a" ends: 100 ms.
    let sound = Play::new(bank()).words(0, "a[:2]").at(0, on(A3)).run(48_000);
    assert!(peak(&sound[2 * STEP - 4800..2 * STEP]) > 0.05, "the vowel is held up to its end");
    assert!(
        peak(&sound[2 * STEP + 9600..]) < 0.005,
        "and 200 ms later nothing sounds: {}",
        peak(&sound[2 * STEP + 9600..])
    );
}

#[test]
fn a_piece_that_was_recorded_for_several_notes_is_sung_with_the_recording_for_the_note() {
    // "ki" was recorded at A3 and an octave higher. A recording that is sung at the pitch it
    // was recorded at keeps its strong sixth overtone. One that is moved an octave does not.
    let sixth = |note: i32| {
        let sound = Play::new(bank()).steady().words(0, "ki").at(0, on(note)).run(24_000);
        let held = &sound[7200..21_600];
        tone(held, 6.0 * hz_of(note)) / tone(held, hz_of(note))
    };
    assert!(sixth(A3) > 0.4, "A3 is sung with the recording at A3: {}", sixth(A3));
    assert!(sixth(A3 + 12) > 0.4, "A4 is sung with the recording at A4: {}", sixth(A3 + 12));
}

#[test]
fn the_size_moves_the_overtones_of_the_voice_and_leaves_its_pitch() {
    let sung = |size: f32| Play::new(bank()).steady().words(0, "a").set(uta::SIZE, size).at(0, on(A3)).run(24_000);
    let (as_recorded, smaller) = (sung(0.5), sung(0.2));
    assert!((sung_at(&smaller[4800..]) - A3 as f32).abs() < 0.3, "the pitch stays");
    // The strong overtone of "a" is the third. With a smaller throat it is higher up.
    let above = |sound: &[f32]| tone(&sound[4800..], 4.0 * A3_HZ) / tone(&sound[4800..], 3.0 * A3_HZ);
    assert!(above(&smaller) > 3.0 * above(&as_recorded), "{} {}", above(&smaller), above(&as_recorded));
}

#[test]
fn where_each_note_sings_a_syllable_the_notes_of_a_track_go_through_the_line() {
    let told =
        |frame: usize, play: Play| play.at(frame, event(NOTE_SLOT, 1, 0, 1.0)).at(frame, event(NOTE_ON, 1, A3, 1.0));
    let mut play = Play::new(bank()).words(0, "a i");
    play.by_note = vec![0];
    let sound = told(24_000, told(0, play)).run(48_000);
    let (first, second) = (a_and_i(&sound[4800..19_200]), a_and_i(&sound[28_800..43_200]));
    assert!(first.0 > 4.0 * first.1, "the first note sings \"a\": {first:?}");
    assert!(second.1 > 4.0 * second.0, "and the second sings \"i\": {second:?}");
}

#[test]
fn a_comma_takes_the_breath_that_the_bank_has() {
    let pause = |bank: Bank, breaths: f32| {
        let play = Play::new(bank).words(0, "a[:2],[:4]a[:2]").set(uta::BREATHS, breaths).at(0, on(A3));
        // The pause is from step 2 to step 6. The breath of the bank is 200 ms long, at its end.
        play.run(60_000)[6 * STEP - 7200..6 * STEP - 1200].to_vec()
    };
    let breath = pause(with_a_breath(bank()), 0.5);
    assert!(peak(&breath) > 0.03, "the breath sounds: {}", peak(&breath));
    assert!(tone(&breath, A3_HZ) < 0.2 * peak(&breath), "and it has no pitch");
    assert!(
        (peak(&pause(with_a_breath(bank()), 1.0)) / peak(&breath) - 2.0).abs() < 0.3,
        "the setting says how loud it is"
    );
    assert!(peak(&pause(with_a_breath(bank()), 0.0)) < 0.002, "at nothing there is none");
}

#[test]
fn a_bank_with_no_breath_has_one_made_for_it() {
    let pause = |breaths: f32| {
        let play = Play::new(bank()).words(0, "a[:2],[:4]a[:2]").set(uta::BREATHS, breaths).at(0, on(A3));
        play.run(60_000)[6 * STEP - 7200..6 * STEP - 1200].to_vec()
    };
    assert!(peak(&pause(0.5)) > 0.001, "the breath sounds: {}", peak(&pause(0.5)));
    assert!(peak(&pause(0.0)) < 0.0005, "at nothing there is none: {}", peak(&pause(0.0)));
}

#[test]
fn a_full_stop_is_a_silent_pause() {
    let sound = Play::new(with_a_breath(bank())).words(0, "a[:2].[:4]a[:2]").at(0, on(A3)).run(60_000);
    assert!(peak(&sound[6 * STEP - 7200..6 * STEP - 1200]) < 0.002);
    assert!(peak(&sound[6 * STEP + 2400..6 * STEP + 7200]) > 0.05, "and the line goes on after it");
}

#[test]
fn a_pause_before_the_round_brackets_lasts_until_the_key_is_let_go() {
    let play = Play::new(bank()).steady().words(0, "a[:2]. (i)").at(0, on(A3)).at(48_000, off(A3));
    let sound = play.run(72_000);
    let (a, pause, i) = (&sound[2400..9600], &sound[28_800..45_600], &sound[50_400..57_600]);
    assert!(a_and_i(a).0 > 0.02, "\"a\" for its two steps");
    assert!(peak(pause) < 0.05 * peak(a), "then nothing while the key is still down: {}", peak(pause));
    // It dies away from its start, so it is quieter than the "a" was.
    let (a_left, i_sung) = a_and_i(i);
    assert!(i_sung > 0.005 && i_sung > 4.0 * a_left, "and \"i\" when it goes up: {a_left} {i_sung}");
}

#[test]
fn with_no_bank_it_is_silent() {
    let mut play = Play::new(bank()).words(0, "a").at(0, on(A3));
    play.bank = None;
    assert_eq!(peak(&play.run(24_000)), 0.0);
}

#[test]
fn a_slot_for_which_no_line_was_read_sings_nothing() {
    let sound = Play::new(bank()).words(0, "").at(0, on(A3)).run(24_000);
    assert_eq!(peak(&sound), 0.0);
}
