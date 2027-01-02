//! Each built-in module played on its own, through the same table the engine uses.
// Tests are not real-time code.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

use noot_module_api::host::Instance;
use noot_module_api::*;
use noot_modules::{Acid, Arp, Chip, Fm, Noise, Organ, Vocal, acid, arp, chip, fm, noise, organ, vocal};
use noot_modules::{Bars, Bowed, Piano, Plucked, bars, bowed, piano, plucked};
use noot_modules::{Bounce, bounce};
use noot_modules::{Brass, Woodwind, wind};
use noot_modules::{Chord, Curve, Envelope, Maths, MidiCc, NoteValue, Steps};
use noot_modules::{Chorus, Crusher, Flanger, Gate, Phaser, Width, chorus, crusher, flanger, gate, phaser, width};
use noot_modules::{Compressor, Delay, Distortion, Drums, Eq, Filter, Lfo, Limiter, Out, Reverb, Sampler, Synth};
use noot_modules::{Drone, drone};
use noot_modules::{DrumMachine, drum_machine};
use noot_modules::{EdmBass, edm_bass};
use noot_modules::{ElectronicDrum, FmDrum, Kick, electronic_drum, fm_drum, kick};
use noot_modules::{Follower, LevelGate, follower, level_gate};
use noot_modules::{Fuzz, Overdrive, Pitch, Ring, fuzz, overdrive, pitch, ring};
use noot_modules::{Glitch, Repeat, TapeStop, glitch, repeat, tape_stop};
use noot_modules::{Lofi, lofi};
use noot_modules::{LongFile, Wavetable, file, wavetable};
use noot_modules::{Matrix, matrix};
use noot_modules::{MetalDrums, metal};
use noot_modules::{Mixer, Multiband, Sf2, Slicer, Splitter, mixer, multiband, sf2, slicer, splitter};
use noot_modules::{Notch, notch};
use noot_modules::{Rave, rave};
use noot_modules::{Spread, spread};
use noot_modules::{Vocoder, vocoder};
use noot_modules::{Waveshaper, waveshaper};
use noot_modules::{chord, curve, envelope, maths, midi_cc, note_value, steps};
use noot_modules::{compressor, delay, distortion, drums, eq, filter, lfo, limiter, reverb, sampler, synth};

const RATE: f64 = 48_000.0;
const CHUNK: usize = 64;

fn defaults(table: &ModuleTable) -> Vec<f32> {
    table.descriptor.params.as_slice().iter().map(|p| p.default).collect()
}

/// A place for each number that the parts of a module show.
fn room_for_readings(table: &ModuleTable) -> Vec<f32> {
    vec![0.0; table.parts.as_slice().iter().map(|part| part.readings()).sum::<usize>().max(1)]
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

/// What one module is given to play.
struct Play<'a> {
    params: Vec<f32>,
    /// The frame each event falls on.
    events: Vec<(usize, Event)>,
    input: &'a [f32],
    /// What goes to the right channel of the first input, where it is not the same as the left.
    right: Option<&'a [f32]>,
    /// What goes to both channels of the second input.
    key: &'a [f32],
    samples: Vec<RawSample>,
    /// The loop of the sample in each slot. Empty for none.
    loops: Vec<RawLoop>,
    /// Where the sample in the first slot is cut into slices.
    slices: Vec<u32>,
    /// The zones of the sample in the first slot: `zone::FIELDS` numbers for each.
    zones: Vec<f64>,
    /// The most the first meter of the module read while it ran.
    meter: std::cell::Cell<f32>,
    /// Settings that are turned while it plays: the frame, the setting and its new value.
    turns: Vec<(usize, usize, f32)>,
    /// The notes the module sent out while it ran, each with the frame it falls on.
    sent: std::cell::RefCell<Vec<(usize, Event)>>,
    /// The line of words in each text slot.
    words: Vec<String>,
    /// The tempo of the song, in beats a minute.
    tempo: f64,
    /// What the parts of the module read after each chunk of `CHUNK` frames.
    read: std::cell::RefCell<Vec<Vec<f32>>>,
    /// The song is playing, and not stopped.
    playing: bool,
    /// From this frame on, the song has this tempo.
    tempo_from: Option<(usize, f64)>,
    /// The inputs that something is linked to: bit 0 is for the first input.
    linked: u32,
    /// The sample rate the module runs at.
    rate: f64,
}

impl Play<'_> {
    fn new(table: &ModuleTable) -> Self {
        let params = defaults(table);
        Self {
            params,
            events: Vec::new(),
            input: &[],
            right: None,
            key: &[],
            samples: Vec::new(),
            loops: Vec::new(),
            slices: Vec::new(),
            zones: Vec::new(),
            meter: Default::default(),
            turns: Vec::new(),
            sent: Default::default(),
            words: Vec::new(),
            tempo: 120.0,
            read: Default::default(),
            playing: false,
            tempo_from: None,
            linked: 0,
            rate: RATE,
        }
    }

    /// Puts a line of words in a text slot.
    fn words(mut self, slot: usize, text: &str) -> Self {
        self.words.resize(self.words.len().max(slot + 1), String::new());
        self.words[slot] = text.into();
        self
    }

    /// Turns a setting to a new value once this frame has been reached.
    fn turn(mut self, frame: usize, param: usize, value: f32) -> Self {
        self.turns.push((frame, param, value));
        self
    }

    fn set(mut self, param: usize, value: f32) -> Self {
        self.params[param] = value;
        self
    }

    fn at(mut self, frame: usize, event: Event) -> Self {
        self.events.push((frame, event));
        self
    }

    /// The left and right channels of the first output over `frames`. A mono `input`, if
    /// given, goes to both channels of the first input, unless there is a `right`.
    fn run(&self, table: &'static ModuleTable, frames: usize) -> (Vec<f32>, Vec<f32>) {
        let mut module = Instance::new(table, self.rate, CHUNK).unwrap();
        self.read.borrow_mut().clear();
        let slots = table.descriptor.sample_slots as usize;
        let mut samples = self.samples.clone();
        samples.resize(slots, RawSample::EMPTY);
        let mut slices = vec![RawSlices::NONE; slots];
        if let Some(first) = slices.first_mut() {
            *first = RawSlices { starts: self.slices.as_ptr(), count: self.slices.len() as u32 };
        }
        let mut zones = vec![RawZones::NONE; slots];
        if let Some(first) = zones.first_mut() {
            *first = RawZones { numbers: self.zones.as_ptr(), count: (self.zones.len() / zone::FIELDS) as u32 };
        }
        // The program reads the words, and the module is handed the notes to sing.
        let read = |slot: usize| noot_sung::read(self.words.get(slot).map_or("", String::as_str), &Default::default());
        let lines: Vec<(Vec<f64>, u32)> = (0..text_slots(table.parts.as_slice()))
            .map(|slot| (read(slot).numbers(), read(slot).before as u32))
            .collect();
        let line = |(numbers, before): &(Vec<f64>, u32)| RawSung {
            numbers: numbers.as_ptr(),
            count: (numbers.len() / sung::FIELDS) as u32,
            before: *before,
        };
        let text: Vec<RawSung> = lines.iter().map(line).collect();
        let (mut left, mut right) = (Vec::new(), Vec::new());
        let mut params = self.params.clone();
        for start in (0..frames).step_by(CHUNK) {
            let n = CHUNK.min(frames - start);
            let tempo = self.tempo_from.filter(|(frame, _)| *frame <= start).map_or(self.tempo, |(_, tempo)| tempo);
            let song = Song { tempo, playing: self.playing as u32, ..Song::STOPPED };
            for (_, param, value) in self.turns.iter().filter(|(frame, ..)| (start..start + n).contains(frame)) {
                params[*param] = *value;
            }
            let events: Vec<Event> = self
                .events
                .iter()
                .filter(|(frame, _)| (start..start + n).contains(frame))
                .map(|(frame, e)| Event { offset: (frame - start) as u32, ..*e })
                .collect();
            let (mut input, mut key) = (vec![0.0; 2 * n], vec![0.0; 2 * n]);
            for (i, x) in self.input.iter().skip(start).take(n).enumerate() {
                (input[i], input[n + i]) = (*x, *x);
            }
            for (i, x) in self.right.unwrap_or(&[]).iter().skip(start).take(n).enumerate() {
                input[n + i] = *x;
            }
            for (i, x) in self.key.iter().skip(start).take(n).enumerate() {
                (key[i], key[n + i]) = (*x, *x);
            }
            let mut output = vec![0.0; 2 * n];
            // Silence goes into every other input, and what leaves every other output is not kept.
            let silence = vec![0.0; 2 * n];
            let mut unheard = vec![0.0; 2 * n];
            let mut inputs = vec![silence.as_ptr(); table.descriptor.inputs.as_slice().len().max(2)];
            inputs[..2].copy_from_slice(&[input.as_ptr(), key.as_ptr()]);
            let mut outputs = vec![unheard.as_mut_ptr(); table.descriptor.outputs.as_slice().len().max(1)];
            outputs[0] = output.as_mut_ptr();
            let mut meters = room_for_readings(table);
            let mut room = [on(0); 64];
            let mut sent = RawNotes { events: room.as_mut_ptr(), room: 64, count: 0 };
            let chunk = RawProcess {
                frames: n as u32,
                n_events: events.len() as u32,
                inputs: inputs.as_ptr(),
                outputs: outputs.as_ptr(),
                events: events.as_ptr(),
                params: params.as_ptr(),
                samples: samples.as_ptr(),
                loops: if self.loops.is_empty() { std::ptr::null() } else { self.loops.as_ptr() },
                slices: slices.as_ptr(),
                meters: meters.as_mut_ptr(),
                zones: zones.as_ptr(),
                sent: &mut sent,
                text: if text.is_empty() { std::ptr::null() } else { text.as_ptr() },
                sound_in: std::ptr::null(),
                late: 0,
                asked: std::ptr::null_mut(),
                song: &song,
                voice: std::ptr::null(),
                scale: std::ptr::null(),
                pieces: std::ptr::null(),
                behind: 0,
                linked: self.linked,
            };
            assert!(module.process(&chunk));
            let mut all = self.sent.borrow_mut();
            all.extend(room[..sent.count as usize].iter().map(|e| (start + e.offset as usize, *e)));
            self.meter.set(self.meter.get().max(meters[0]));
            self.read.borrow_mut().push(meters);
            left.extend_from_slice(&output[..n]);
            right.extend_from_slice(&output[n..]);
        }
        (left, right)
    }
}

fn peak(sound: &[f32]) -> f32 {
    sound.iter().fold(0.0, |peak, s| peak.max(s.abs()))
}

/// How many times the sound rises through zero.
fn cycles(sound: &[f32]) -> usize {
    sound.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count()
}

// ---- Sound card out

#[test]
fn the_output_passes_sound_through_at_its_volume() {
    let input = vec![0.5; 9600];
    let (left, right) = Play { input: &input, ..Play::new(table::<Out>()) }.run(table::<Out>(), 9600);
    assert_eq!((left[9599], right[9599]), (0.5, 0.5), "0 dB changes nothing");

    let quiet = Play { input: &input, ..Play::new(table::<Out>()) }.set(noot_modules::out::VOLUME, -6.0);
    assert!((quiet.run(table::<Out>(), 9600).0[9599] - 0.25).abs() < 0.002, "-6 dB is half");

    let silent = Play { input: &input, ..Play::new(table::<Out>()) }.set(noot_modules::out::VOLUME, -60.0);
    assert!(silent.run(table::<Out>(), 9600).0[9599].abs() < 1e-4, "the bottom of the knob is silence");
}

// ---- Simple synth

/// A plain sine at full level that starts and stops quickly, so that it can be measured.
fn plain_synth() -> Play<'static> {
    Play::new(table::<Synth>())
        .set(synth::WAVE_1, 3.0)
        .set(synth::MIX, 0.0)
        .set(synth::CUTOFF, 20_000.0)
        .set(synth::FILTER_ENV, 0.0)
        .set(synth::SUSTAIN, 1.0)
        .set(synth::VOLUME, 0.0)
}

#[test]
fn the_synth_is_silent_until_a_note_and_plays_at_the_pitch_of_the_note() {
    let (left, right) = plain_synth().at(4800, on(69)).run(table::<Synth>(), 4800 + 48_000);
    assert_eq!(peak(&left[..4800]), 0.0);
    assert!(cycles(&left[4800..]).abs_diff(440) <= 1, "A above middle C is 440 Hz");
    assert_eq!(left, right);
}

#[test]
fn a_note_starts_on_the_exact_frame_of_its_event() {
    let (left, _) = plain_synth().at(1000, on(69)).run(table::<Synth>(), 2000);
    assert_eq!(left.iter().position(|s| *s != 0.0), Some(1001), "the wave leaves zero one frame after it starts");
}

#[test]
fn a_note_that_is_let_go_dies_away_over_the_release_time() {
    let synth = plain_synth().set(synth::RELEASE, 100.0).at(0, on(60)).at(24_000, off(60));
    let (left, _) = synth.run(table::<Synth>(), 48_000);
    assert!(peak(&left[23_000..24_000]) > 0.9);
    assert!(peak(&left[25_000..26_000]) > 0.05, "still dying away 20 ms later");
    assert!(peak(&left[24_000 + 9600..]) < 0.001, "gone after twice the release time");
}

#[test]
fn a_note_that_is_cut_stops_within_a_few_milliseconds_without_a_click() {
    let synth = plain_synth().set(synth::RELEASE, 5000.0).at(0, on(60)).at(24_000, event(NOTE_CUT, 60, 60, 0.0));
    let (left, _) = synth.run(table::<Synth>(), 48_000);
    assert_eq!(peak(&left[24_000 + 240..]), 0.0, "silent 5 ms after the cut");
    let biggest_jump = left.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
    assert!(biggest_jump < 0.05, "no step in the wave: {biggest_jump}");
}

#[test]
fn several_notes_sound_at_once_and_each_is_let_go_by_its_own_number() {
    let chord = plain_synth().at(0, on(60)).at(0, on(64)).at(0, on(67));
    let one = plain_synth().at(0, on(60));
    assert!(peak(&chord.run(table::<Synth>(), 9600).0) > 1.5 * peak(&one.run(table::<Synth>(), 9600).0));

    let let_go_two = plain_synth().set(synth::RELEASE, 5.0).at(0, on(60)).at(0, on(69)).at(4800, off(60));
    let (left, _) = let_go_two.run(table::<Synth>(), 4800 + 48_000);
    assert!(cycles(&left[9600..]).abs_diff(440 * 43_200 / 48_000) <= 1, "only the A is left");
}

#[test]
fn letting_every_note_go_at_once_silences_the_synth() {
    let synth =
        plain_synth().set(synth::RELEASE, 5.0).at(0, on(60)).at(0, on(64)).at(4800, event(ALL_NOTES_OFF, 0, 0, 0.0));
    assert_eq!(peak(&synth.run(table::<Synth>(), 9600).0[7200..]), 0.0);
}

#[test]
fn a_ninth_note_takes_the_voice_of_the_oldest() {
    let mut synth = plain_synth().set(synth::RELEASE, 5.0);
    for (i, step) in (60..69).enumerate() {
        synth = synth.at(i * 100, on(step));
    }
    // Let go of every note but the first. If the first still had a voice, it would go on sounding.
    for step in 61..69 {
        synth = synth.at(4800, off(step));
    }
    assert_eq!(peak(&synth.run(table::<Synth>(), 9600).0[7200..]), 0.0);
}

#[test]
fn the_filter_takes_the_edge_off_a_saw() {
    let saw = |cutoff: f32| {
        let synth = plain_synth().set(synth::WAVE_1, 0.0).set(synth::CUTOFF, cutoff).at(0, on(45));
        synth.run(table::<Synth>(), 24_000).0
    };
    let edge = |sound: &[f32]| sound.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
    assert!(edge(&saw(200.0)) < 0.1 * edge(&saw(20_000.0)));
}

#[test]
fn glide_slides_from_the_last_note_to_the_new_one() {
    let synth = plain_synth().set(synth::GLIDE, 200.0).set(synth::RELEASE, 5.0);
    let synth = synth.at(0, on(57)).at(4800, off(57)).at(9600, on(69));
    let (left, _) = synth.run(table::<Synth>(), 9600 + 48_000);
    let early = cycles(&left[9600..9600 + 2400]) * 20;
    let late = cycles(&left[9600 + 24_000..]) * 2;
    assert!((230..400).contains(&early), "just after the new note it is still near the old 220 Hz: {early}");
    assert!(late.abs_diff(440) <= 2, "then it arrives: {late}");
}

// ---- Sample player

/// A mono sample that counts up, so every frame can be told from the next: 0.001, 0.002 ...
fn ramp(frames: usize) -> Vec<f32> {
    (1..=frames).map(|i| i as f32 * 0.001).collect()
}

fn slot(data: &[f32], channels: u32, rate: f64) -> RawSample {
    RawSample { data: data.as_ptr(), frames: data.len() as u32 / channels, channels, rate }
}

/// A sample player at full volume with samples in its first slots.
fn player(samples: &[RawSample]) -> Play<'static> {
    let play = Play::new(table::<Sampler>()).set(sampler::VOLUME, 0.0).set(sampler::ATTACK, 0.1);
    Play { samples: samples.to_vec(), ..play }
}

#[test]
fn a_kit_plays_each_slot_from_its_own_note_at_the_pitch_it_was_recorded() {
    let (kick, snare) = (ramp(100), vec![-0.5; 100]);
    let kit = player(&[slot(&kick, 1, RATE), slot(&snare, 1, RATE)]);
    let (left, right) = kit.at(10, on(60)).at(500, on(61)).run(table::<Sampler>(), 1000);

    assert_eq!(peak(&left[..10]), 0.0);
    assert!((left[10 + 50] - 0.051).abs() < 1e-4, "frame 50 of the first slot, 50 frames after its note");
    assert_eq!(peak(&left[110..500]), 0.0, "silent once the sample has ended");
    assert!((left[550] + 0.5).abs() < 1e-4, "the second slot from the next note up");
    assert_eq!(left, right, "a mono sample goes to both sides");
}

#[test]
fn a_kit_sample_plays_to_its_end_whatever_the_key_does() {
    let kick = ramp(1000);
    let (left, _) = player(&[slot(&kick, 1, RATE)]).at(0, on(60)).at(100, off(60)).run(table::<Sampler>(), 1000);
    assert!((left[900] - 0.901).abs() < 1e-4);
}

#[test]
fn a_kit_sample_that_goes_round_stops_when_its_key_goes_up() {
    let cycle = vec![0.5; 100];
    let kit = player(&[slot(&cycle, 1, RATE)]).set(sampler::LOOP, 1.0).set(sampler::RELEASE, 10.0);
    let (left, _) = kit.at(0, on(60)).at(4800, off(60)).run(table::<Sampler>(), 9600);
    assert!(peak(&left[4000..4800]) > 0.4, "it goes round while the key is down");
    assert_eq!(peak(&left[4800 + 2400..]), 0.0, "and has died away soon after the key went up");
}

#[test]
fn a_cut_stops_a_sample_at_once() {
    let long = vec![0.5; 48_000];
    let kit = player(&[slot(&long, 1, RATE)]).at(0, on(60)).at(4800, event(NOTE_CUT, 60, 60, 0.0));
    assert_eq!(peak(&kit.run(table::<Sampler>(), 9600).0[4800 + 240..]), 0.0);
}

#[test]
fn a_stereo_sample_keeps_its_two_sides() {
    // 100 frames of left, then 100 of right.
    let stereo: Vec<f32> = [vec![0.25; 100], vec![-0.75; 100]].concat();
    let (left, right) = player(&[slot(&stereo, 2, RATE)]).at(0, on(60)).run(table::<Sampler>(), 100);
    assert!((left[50] - 0.25).abs() < 1e-4 && (right[50] + 0.75).abs() < 1e-4);
}

#[test]
fn a_sample_recorded_at_another_rate_still_plays_at_its_own_pitch() {
    let recorded_at_24k = ramp(100);
    let (left, _) = player(&[slot(&recorded_at_24k, 1, 24_000.0)]).at(0, on(60)).run(table::<Sampler>(), 400);
    assert!((left[100] - 0.051).abs() < 1e-4, "each frame of the sample lasts two frames of the output");
    assert_eq!(peak(&left[200..]), 0.0);
}

#[test]
fn as_keys_one_slot_follows_the_pitch_of_the_note() {
    let sample = ramp(1000);
    let keys = || {
        player(&[RawSample::EMPTY, slot(&sample, 1, RATE)]).set(sampler::MODE, sampler::KEYS).set(sampler::SLOT, 1.0)
    };
    let at_root = keys().at(0, on(60)).run(table::<Sampler>(), 1000).0;
    let octave_up = keys().at(0, on(72)).run(table::<Sampler>(), 1000).0;

    assert!((at_root[300] - 0.301).abs() < 1e-4, "the root note plays it as recorded");
    assert!((octave_up[300] - 0.601).abs() < 1e-3, "an octave up plays it twice as fast");
    assert_eq!(peak(&octave_up[500..]), 0.0, "so it ends in half the time");
}

#[test]
fn as_keys_a_note_dies_away_when_the_key_goes_up() {
    let long = vec![0.5; 48_000];
    let keys = player(&[slot(&long, 1, RATE)]).set(sampler::MODE, sampler::KEYS).set(sampler::RELEASE, 10.0);
    let (left, _) = keys.at(0, on(60)).at(4800, off(60)).run(table::<Sampler>(), 9600);
    assert!(left[4700] > 0.49);
    assert_eq!(peak(&left[4800 + 2400..]), 0.0);
}

#[test]
fn a_looped_sample_goes_round_for_as_long_as_the_note_lasts() {
    let cycle = ramp(100);
    let looped = player(&[slot(&cycle, 1, RATE)]).set(sampler::LOOP, 1.0).at(0, on(60));
    let (left, _) = looped.run(table::<Sampler>(), 1000);
    assert!((left[950] - 0.051).abs() < 1e-4, "frame 50, the tenth time round");
}

#[test]
fn a_sample_with_loop_points_plays_up_to_the_end_of_its_loop_and_goes_round_from_its_start() {
    let sound = ramp(100);
    let mut loops = vec![RawLoop::default(); sampler::SLOTS];
    loops[0] = RawLoop { start: 40, end: 60 };
    let looped = Play { loops, ..player(&[slot(&sound, 1, RATE)]).set(sampler::LOOP, 1.0).at(0, on(60)) };
    let (left, _) = looped.run(table::<Sampler>(), 200);
    assert!((left[30] - 0.031).abs() < 1e-4, "the part before the loop is played once");
    assert!((left[59] - 0.060).abs() < 1e-4, "up to the last frame of the loop");
    assert!((left[60] - 0.041).abs() < 1e-4, "then its first frame again");
    assert!((left[195] - 0.056).abs() < 1e-4, "and round and round: {}", left[195]);
}

#[test]
fn a_loop_that_goes_back_and_forth_turns_round_at_each_of_its_ends() {
    let sound = ramp(100);
    let mut loops = vec![RawLoop::default(); sampler::SLOTS];
    // Such a loop has its two ends in the other order.
    loops[0] = RawLoop { start: 60, end: 40 };
    let looped =
        Play { loops: loops.clone(), ..player(&[slot(&sound, 1, RATE)]).set(sampler::LOOP, 1.0).at(0, on(60)) };
    let (left, _) = looped.run(table::<Sampler>(), 200);
    assert!((left[59] - 0.060).abs() < 1e-4, "up to the last frame of the loop");
    assert!((left[60] - 0.060).abs() < 1e-4, "then that frame again, on the way back");
    assert!((left[70] - 0.050).abs() < 1e-4, "backwards: {}", left[70]);
    assert!((left[79] - 0.041).abs() < 1e-4, "down to the first frame of the loop");
    assert!((left[80] - 0.041).abs() < 1e-4, "and forwards from there");
    assert!((left[190] - 0.050).abs() < 1e-4, "and back and forth: {}", left[190]);
    // With the switch off, the sample plays to its end, once.
    let once = Play { loops, ..player(&[slot(&sound, 1, RATE)]).at(0, on(60)) };
    let (left, _) = once.run(table::<Sampler>(), 200);
    assert!((left[80] - 0.081).abs() < 1e-4 && peak(&left[100..]) == 0.0);
}

#[test]
fn loop_points_change_nothing_while_the_loop_switch_is_off() {
    let sound = ramp(100);
    let mut loops = vec![RawLoop::default(); sampler::SLOTS];
    loops[0] = RawLoop { start: 40, end: 60 };
    let once = Play { loops, ..player(&[slot(&sound, 1, RATE)]).at(0, on(60)) };
    let (left, _) = once.run(table::<Sampler>(), 200);
    assert!((left[80] - 0.081).abs() < 1e-4 && peak(&left[100..]) == 0.0, "to its end, once");
}

#[test]
fn a_note_for_an_empty_slot_plays_nothing() {
    let (left, _) = player(&[]).at(0, on(60)).at(10, on(200)).run(table::<Sampler>(), 500);
    assert_eq!(peak(&left), 0.0);
}

// ---- Drum synth

/// The drum synth at full volume. Kicks are at C, snares at D, closed hats at F sharp and
/// open hats at A sharp.
fn kit() -> Play<'static> {
    Play::new(table::<Drums>()).set(drums::VOLUME, 0.0)
}

/// The drum synth as it was when it had four drums.
fn kit_of_four() -> Play<'static> {
    kit().set(drums::KIT, drums::FOUR_DRUMS)
}

const RIMSHOT: i32 = 37;
const CLAP: i32 = 39;
const LOW_TOM: i32 = 41;
const MID_TOM: i32 = 43;
const COWBELL: i32 = 44;
const HIGH_TOM: i32 = 45;

const KICK: i32 = 36;
const SNARE: i32 = 38;
const CLOSED_HAT: i32 = 42;
const OPEN_HAT: i32 = 46;

/// The left side of what the kit plays in half a second.
fn hit(play: Play) -> Vec<f32> {
    play.run(table::<Drums>(), 24_000).0
}

#[test]
fn the_kick_is_low_the_hat_is_high_and_the_snare_is_between_them() {
    let [kick, snare, hat] = [KICK, SNARE, CLOSED_HAT].map(|note| cycles(&hit(kit().at(0, on(note)))[..2400]));
    assert!(kick < 12, "a thump: {kick} cycles in 50 ms");
    assert!(hat > 300, "a hiss: {hat} cycles in 50 ms");
    assert!(kick < snare && snare < hat, "{kick}, {snare}, {hat}");
}

#[test]
fn in_a_kit_of_four_drums_the_notes_between_two_drums_play_the_drum_below() {
    let four = |note: i32| hit(kit_of_four().at(0, on(note)));
    let kick = four(KICK);
    assert_eq!(four(KICK + 24), kick, "any C is the kick");
    assert_eq!(four(KICK + 1), kick, "and so is C sharp");
    let snare = four(SNARE);
    assert_eq!(four(SNARE + 3), snare, "F is still the snare");
    assert_ne!(snare, kick);
    assert_eq!(four(CLOSED_HAT + 3), four(CLOSED_HAT), "A is still the closed hat");
    assert_eq!(four(OPEN_HAT + 1), four(OPEN_HAT), "and B the open hat");
    // The four drums are the same in both kits.
    for drum in [KICK, SNARE, CLOSED_HAT, OPEN_HAT] {
        assert_eq!(four(drum), hit(kit().at(0, on(drum))));
    }
}

#[test]
fn each_of_the_ten_drums_has_a_note_of_its_own_in_any_octave() {
    let ten = |note: i32| hit(kit().at(0, on(note)));
    let drums = [KICK, RIMSHOT, SNARE, CLAP, LOW_TOM, CLOSED_HAT, MID_TOM, COWBELL, HIGH_TOM, OPEN_HAT];
    let sounds = drums.map(ten);
    for (at, sound) in sounds.iter().enumerate() {
        assert!(peak(sound) > 0.1, "the drum at note {} is heard: {}", drums[at], peak(sound));
        assert!(sounds[..at].iter().all(|other| other != sound), "the drum at note {} is one of its own", drums[at]);
        assert_eq!(&ten(drums[at] + 24), sound, "it is the same two octaves up");
    }
    assert_eq!(ten(CLAP + 1), ten(CLAP), "E has no drum of its own: it plays the clap below it");
    assert_eq!(ten(OPEN_HAT + 1), ten(OPEN_HAT), "and B plays the open hat");
}

#[test]
fn every_kit_that_comes_with_the_drum_synth_plays_all_ten_drums() {
    let presets = table::<Drums>().presets.as_slice();
    let names: Vec<&str> = presets.iter().map(|preset| preset.name.as_str()).collect();
    assert_eq!(names, ["Plain kit", "Boom", "Punch", "Tight", "Deep"]);
    assert!(presets[0].sets.as_slice().is_empty(), "the first is a new module");
    let plays = |name: &str, drum: i32| hit(preset_of(table::<Drums>(), name).at(0, on(drum)));
    for name in &names {
        for drum in [KICK, RIMSHOT, SNARE, CLAP, LOW_TOM, CLOSED_HAT, MID_TOM, COWBELL, HIGH_TOM, OPEN_HAT] {
            let loud = peak(&plays(name, drum));
            assert!((0.15..0.6).contains(&loud), "{name}, the drum at note {drum}: {loud}");
        }
    }
    // The kick of each kit: how much of it is left from 0.2 s to 0.4 s, and how low it is.
    let rings = |name: &str| loudness(&plays(name, KICK)[9600..19_200]);
    assert!(rings("Boom") > 5.0 * rings("Plain kit") && rings("Plain kit") > 2.0 * rings("Punch"));
    assert_eq!(rings("Tight"), 0.0);
    let turns = |name: &str| cycles(&plays(name, KICK)[2400..7200]);
    assert!(turns("Deep") < turns("Plain kit"), "{} {}", turns("Deep"), turns("Plain kit"));
}

#[test]
fn the_clap_is_three_quick_claps_and_then_one_that_rings_for_its_decay() {
    let clap = |decay: f32| hit(kit().set(drums::CLAP_DECAY, decay).at(0, on(CLAP)));
    let sound = clap(250.0);
    // Each quick clap is loud at its start and has died down before the next, 10 ms later.
    for start in [0, 480, 960, 1440] {
        let (loud, quiet) = (peak(&sound[start + 24..start + 144]), peak(&sound[start + 360..start + 470]));
        assert!(loud > 2.0 * quiet || start == 1440, "the clap at frame {start}: {loud} then {quiet}");
    }
    let ring = |sound: &[f32]| loudness(&sound[4800..9600]);
    assert!(ring(&clap(1000.0)) > 3.0 * ring(&clap(100.0)), "{} {}", ring(&clap(1000.0)), ring(&clap(100.0)));
    assert_eq!(peak(&hit(kit().set(drums::CLAP_LEVEL, 0.0).at(0, on(CLAP)))), 0.0);
}

#[test]
fn the_three_toms_are_one_drum_at_three_pitches_a_fifth_and_an_octave_apart() {
    // What each tom has settled on a tenth of a second in: cycles in the next tenth.
    let pitch_of = |play: Play, tom: i32| cycles(&hit(play.set(drums::TOM_DECAY, 2000.0).at(0, on(tom)))[4800..9600]);
    let [low, mid, high] = [LOW_TOM, MID_TOM, HIGH_TOM].map(|tom| pitch_of(kit(), tom));
    assert_eq!([low, mid, high], [10, 15, 20], "100 Hz, 150 Hz and 200 Hz");
    assert_eq!(pitch_of(kit().set(drums::TOM_PITCH, 200.0), LOW_TOM), 20, "the pitch setting moves all three");

    // It starts above its pitch and comes down: the high tom at 600 Hz, 20 ms at a time.
    let sound = hit(kit().set(drums::TOM_DECAY, 2000.0).set(drums::TOM_PITCH, 300.0).at(0, on(HIGH_TOM)));
    let (first, later) = (cycles(&sound[..960]), cycles(&sound[9600..10_560]));
    assert!(first > later && later == 12, "{first} {later}");

    // One tom does not stop another: a fill rings on.
    let fill = hit(kit().at(0, on(LOW_TOM)).at(2400, on(HIGH_TOM)));
    let (low, high) = (hit(kit().at(0, on(LOW_TOM))), hit(kit().at(2400, on(HIGH_TOM))));
    assert!((0..24_000).all(|i| (fill[i] - low[i] - high[i]).abs() < 1e-5));
    assert_eq!(peak(&hit(kit().set(drums::TOM_LEVEL, 0.0).at(0, on(MID_TOM)))), 0.0);
}

#[test]
fn the_rimshot_is_short_and_its_pitch_can_be_set() {
    let rim = |pitch: f32| hit(kit().set(drums::RIM_PITCH, pitch).at(0, on(RIMSHOT)));
    let sound = rim(500.0);
    assert!(peak(&sound[..480]) > 0.2, "{}", peak(&sound[..480]));
    assert!(peak(&sound[4800..]) < 0.001, "it is over in a tenth of a second: {}", peak(&sound[4800..]));
    let ring = |sound: &[f32], hz: f32| level_at(&sound[480..2400], hz);
    assert!(ring(&sound, 500.0) > 4.0 * ring(&sound, 1000.0), "it rings at its pitch");
    assert!(ring(&rim(1000.0), 1000.0) > 4.0 * ring(&rim(1000.0), 500.0));
    assert_eq!(peak(&hit(kit().set(drums::RIM_LEVEL, 0.0).at(0, on(RIMSHOT)))), 0.0);
}

#[test]
fn the_cowbell_is_two_tones_that_are_not_in_tune_and_rings_for_its_decay() {
    let bell = |play: Play| hit(play.at(0, on(COWBELL)));
    let sound = bell(kit().set(drums::COWBELL_DECAY, 1000.0));
    let at = |hz: f32| level_at(&sound[2400..12_000], hz);
    // 540 Hz and, a little under a fifth above it, 799 Hz. Nothing between them.
    assert!(at(540.0) > 5.0 * at(660.0) && at(799.2) > 5.0 * at(660.0), "{} {} {}", at(540.0), at(799.2), at(660.0));
    let moved = bell(kit().set(drums::COWBELL_DECAY, 1000.0).set(drums::COWBELL_PITCH, 660.0));
    assert!(level_at(&moved[2400..12_000], 660.0) > 5.0 * level_at(&moved[2400..12_000], 540.0));

    let ring = |decay: f32| loudness(&bell(kit().set(drums::COWBELL_DECAY, decay))[9600..14_400]);
    assert!(ring(1000.0) > 10.0 * ring(100.0), "{} {}", ring(1000.0), ring(100.0));
    assert_eq!(peak(&bell(kit().set(drums::COWBELL_LEVEL, 0.0))), 0.0);
}

#[test]
fn the_ten_drums_are_about_as_loud_as_each_other() {
    let drums = [KICK, RIMSHOT, SNARE, CLAP, LOW_TOM, CLOSED_HAT, MID_TOM, COWBELL, HIGH_TOM, OPEN_HAT];
    let peaks = drums.map(|drum| peak(&hit(kit().at(0, on(drum)))));
    let (quietest, loudest) = (peaks.iter().copied().fold(1.0, f32::min), peaks.iter().copied().fold(0.0, f32::max));
    assert!(loudest < 1.0 && quietest > 0.5 * loudest, "{peaks:?}");
}

#[test]
fn a_cut_and_a_pan_reach_the_newer_drums_too() {
    for drum in [RIMSHOT, CLAP, LOW_TOM, MID_TOM, COWBELL, HIGH_TOM] {
        let long = kit().set(drums::TOM_DECAY, 2000.0).set(drums::CLAP_DECAY, 1000.0).set(drums::COWBELL_DECAY, 1000.0);
        let cut = hit(long.at(0, on(drum)).at(240, event(NOTE_CUT, drum as u32, drum, 0.0)));
        assert!(peak(&cut[960..]) < 0.001, "the drum at note {drum} is cut: {}", peak(&cut[960..]));
        let to_the_left = event(NOTE_PAN, drum as u32, drum, -1.0);
        let (left, right) = kit().at(0, on(drum)).at(0, to_the_left).run(table::<Drums>(), 2400);
        assert!(peak(&left) > 0.1 && peak(&right) < 0.001, "the drum at note {drum} is on the left");
    }
}

#[test]
fn the_kick_starts_high_and_comes_down_to_its_pitch() {
    let sound = hit(kit().set(drums::KICK_DECAY, 2000.0).at(0, on(KICK)));
    assert!(cycles(&sound[..1200]) >= 3, "50 Hz would be one cycle in 25 ms: {}", cycles(&sound[..1200]));
    let settled = cycles(&sound[14_400..24_000]);
    assert!((9..=11).contains(&settled), "50 Hz for 200 ms is 10 cycles: {settled}");
}

#[test]
fn a_drum_rings_for_its_decay_time_whatever_the_key_does() {
    let play = kit().set(drums::KICK_DECAY, 100.0).at(0, on(KICK)).at(240, off(KICK));
    let sound = hit(play);
    assert!(peak(&sound[1200..2400]) > 0.05, "still sounding after the key went up");
    assert!(peak(&sound[4800..]) < 0.002, "60 dB down after 100 ms");
    assert_eq!(peak(&sound[9600..]), 0.0, "and then it is silence, not a very small number");
}

#[test]
fn the_first_hit_is_as_hard_as_the_rest() {
    let sound = kit().at(0, on(SNARE)).at(24_000, on(SNARE)).run(table::<Drums>(), 28_800).0;
    assert_eq!(sound[..4800], sound[24_000..], "every hit of a drum is the same sound");
    assert!(peak(&sound[..48]) > 0.1, "from its first millisecond");
}

#[test]
fn an_open_hat_rings_on_and_a_closed_hat_stops_it() {
    let open = hit(kit().at(0, on(OPEN_HAT)));
    let closed = hit(kit().at(0, on(CLOSED_HAT)));
    assert!(peak(&open[7200..9600]) > 10.0 * peak(&closed[7200..9600]), "after 150 ms the closed hat is over");

    let stopped = hit(kit().at(0, on(OPEN_HAT)).at(2400, on(CLOSED_HAT)));
    assert!(peak(&stopped[7200..9600]) < peak(&open[7200..9600]) / 10.0);
}

#[test]
fn a_harder_hit_is_louder_and_each_drum_has_its_own_level() {
    let soft = hit(kit().at(0, event(NOTE_ON, 1, KICK, 0.25)));
    let hard = hit(kit().at(0, on(KICK)));
    assert!((peak(&hard) / peak(&soft) - 4.0).abs() < 0.01);
    let half = hit(kit().set(drums::KICK_LEVEL, 0.45).at(0, on(KICK)));
    assert!((peak(&hard) / peak(&half) - 2.0).abs() < 0.01);
    assert_eq!(peak(&hit(kit().set(drums::HAT_LEVEL, 0.0).at(0, on(CLOSED_HAT)))), 0.0);
}

#[test]
fn the_noise_of_the_snare_can_be_taken_out_to_leave_its_body() {
    let body = hit(kit().set(drums::SNARE_NOISE, 0.0).at(0, on(SNARE)));
    let wires = hit(kit().set(drums::SNARE_NOISE, 1.0).at(0, on(SNARE)));
    assert!(cycles(&body[..2400]) < 30, "two low notes: {}", cycles(&body[..2400]));
    assert!(cycles(&wires[..2400]) > 100, "hiss: {}", cycles(&wires[..2400]));
}

#[test]
fn a_cut_or_a_stop_fades_a_drum_out_in_a_few_milliseconds_without_a_click() {
    for stop in [event(NOTE_CUT, KICK as u32, KICK, 0.0), event(ALL_NOTES_OFF, 0, 0, 0.0)] {
        let sound = hit(kit().set(drums::KICK_DECAY, 2000.0).at(0, on(KICK)).at(4800, stop));
        assert!(peak(&sound[3840..4800]) > 0.3);
        assert_eq!(peak(&sound[5280..]), 0.0, "silent 10 ms later");
        let biggest_step = sound[4800..].windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
        assert!(biggest_step < 0.05, "{biggest_step}");
    }
}

#[test]
fn a_pan_places_the_drum_of_that_note_and_leaves_the_others_in_the_middle() {
    let to_the_right = event(NOTE_PAN, CLOSED_HAT as u32, CLOSED_HAT, 1.0);
    let play = kit().at(0, on(CLOSED_HAT)).at(0, to_the_right).at(0, on(KICK));
    let (left, right) = play.run(table::<Drums>(), 2400);
    // The kick alone is on the left, and the kick and the hat are on the right.
    let kick = hit(kit().at(0, on(KICK)));
    assert_eq!(left, kick[..2400]);
    assert_ne!(right, left);
}

// ---- Effects

/// A click: one frame at full level, and then silence.
fn click(frames: usize) -> Vec<f32> {
    let mut sound = vec![0.0; frames];
    sound[0] = 1.0;
    sound
}

/// A fifth of a second of a pure tone.
fn tone(hz: f32, level: f32) -> Vec<f32> {
    (0..9600).map(|i| level * (std::f32::consts::TAU * hz * i as f32 / RATE as f32).sin()).collect()
}

/// How loud a module leaves a full-level tone of `hz`, once it has settled. 1 is unchanged.
fn passes(table: &'static ModuleTable, play: &Play, hz: f32) -> f32 {
    let input = tone(hz, 1.0);
    let (left, _) = Play { input: &input, params: play.params.clone(), ..Play::new(table) }.run(table, 9600);
    peak(&left[4800..])
}

/// The same, in dB. 0 is unchanged.
fn lifts(table: &'static ModuleTable, play: &Play, hz: f32) -> f32 {
    20.0 * passes(table, play, hz).log10()
}

// ---- Delay

/// An echo every 100 ms, each half as loud as the last, heard half and half with the sound.
fn echo() -> Play<'static> {
    Play::new(table::<Delay>())
        .set(delay::TIME, 100.0)
        .set(delay::FEEDBACK, 0.5)
        .set(delay::HIGH_CUT, 20_000.0)
        .set(delay::MIX, 0.5)
}

#[test]
fn a_delay_brings_the_sound_back_after_its_time_and_again_quieter_each_time() {
    let input = click(24_000);
    let (left, right) = Play { input: &input, ..echo() }.run(table::<Delay>(), 24_000);
    assert_eq!(left[0], 0.5, "the sound itself");
    assert_eq!(peak(&left[1..4800]), 0.0, "then nothing for 100 ms");
    assert!((left[4800] - 0.5).abs() < 0.001, "the first echo");
    assert!((peak(&left[9590..9610]) - 0.25).abs() < 0.03, "the second, quieter by the feedback");
    assert!((peak(&left[14_390..14_410]) - 0.125).abs() < 0.03, "and the third");
    assert_eq!(left, right);
}

#[test]
fn the_high_cut_of_a_delay_takes_the_top_off_every_echo_after_the_first() {
    let input = click(24_000);
    let dull = Play { input: &input, ..echo() }.set(delay::HIGH_CUT, 500.0).run(table::<Delay>(), 24_000).0;
    assert!((dull[4800] - 0.5).abs() < 0.001, "the first echo is as bright as the sound");
    assert!(peak(&dull[9590..9610]) < 0.03, "a click that has lost its top is spread out and low");
}

#[test]
fn a_ping_pong_delay_throws_its_echoes_from_side_to_side() {
    let input = click(24_000);
    let play = Play { input: &input, ..echo() }.set(delay::PING_PONG, 1.0).set(delay::MIX, 1.0);
    let (left, right) = play.run(table::<Delay>(), 24_000);
    let at = |sound: &[f32], echo: usize| peak(&sound[echo * 4800 - 10..echo * 4800 + 10]);
    assert!(at(&left, 1) > 0.9 && at(&right, 1) == 0.0, "the first on the left");
    assert!(at(&right, 2) > 0.4 && at(&left, 2) == 0.0, "the second on the right");
    assert!(at(&left, 3) > 0.15 && at(&right, 3) == 0.0, "the third on the left again");
}

// ---- Reverb

/// Only the room, with nothing taken off the top of its echoes, starting at once.
fn room(decay_ms: f32) -> Play<'static> {
    Play::new(table::<Reverb>())
        .set(reverb::DECAY, decay_ms)
        .set(reverb::DAMP, 0.0)
        .set(reverb::PRE_DELAY, 0.0)
        .set(reverb::MIX, 1.0)
}

#[test]
fn a_reverb_rings_on_after_a_sound_and_dies_away_over_its_decay_time() {
    let input = click(96_000);
    let (left, right) = Play { input: &input, ..room(1000.0) }.run(table::<Reverb>(), 96_000);
    let over_100_ms_from = |start: usize| peak(&left[start..start + 4800]);
    let (early, a_second_later) = (over_100_ms_from(4800), over_100_ms_from(52_800));
    assert!(early > 0.01);
    let fell = 20.0 * (a_second_later / early).log10();
    assert!((-66.0..-54.0).contains(&fell), "60 dB down after the decay time: it fell {fell} dB");
    assert_ne!(left[4800..9600], right[4800..9600], "the two sides are not the same");
}

#[test]
fn a_longer_decay_rings_for_longer() {
    let input = click(96_000);
    let after_a_second =
        |decay| peak(&Play { input: &input, ..room(decay) }.run(table::<Reverb>(), 96_000).0[48_000..]);
    assert!(after_a_second(4000.0) > 20.0 * after_a_second(1000.0));
}

#[test]
fn damping_makes_the_top_of_a_reverb_die_away_first() {
    let input = click(48_000);
    // How fast the sound still changes from frame to frame, against how loud it is: its brightness.
    let brightness = |damp| {
        let left = Play { input: &input, ..room(2000.0) }.set(reverb::DAMP, damp).run(table::<Reverb>(), 48_000).0;
        let tail = &left[24_000..];
        tail.windows(2).map(|w| (w[1] - w[0]).abs()).sum::<f32>() / tail.iter().map(|x| x.abs()).sum::<f32>()
    };
    assert!(brightness(1.0) < 0.5 * brightness(0.0));
}

#[test]
fn the_pre_delay_holds_the_room_back() {
    let input = click(24_000);
    let starts = |pre_delay| {
        let play = Play { input: &input, ..room(1000.0) }.set(reverb::PRE_DELAY, pre_delay);
        play.run(table::<Reverb>(), 24_000).0.iter().position(|x| *x != 0.0).unwrap()
    };
    assert_eq!(starts(100.0) - starts(0.0), 4800, "100 ms later");
}

#[test]
fn a_steady_sound_comes_out_of_the_room_about_as_loud_as_it_went_in() {
    // Two seconds of hiss: every frequency at once, so that no one echo of the room counts for much.
    let mut seed = 1u32;
    let hiss: Vec<f32> = (0..96_000)
        .map(|_| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) as f32 / (1 << 23) as f32 - 1.0
        })
        .collect();
    let loudness = |sound: &[f32]| (sound.iter().map(|x| x * x).sum::<f32>() / sound.len() as f32).sqrt();
    let (left, _) =
        Play { input: &hiss, ..Play::new(table::<Reverb>()) }.set(reverb::MIX, 1.0).run(table::<Reverb>(), 96_000);
    let lifted = 20.0 * (loudness(&left[48_000..]) / loudness(&hiss)).log10();
    assert!(lifted.abs() < 3.0, "it came out {lifted} dB up");
}

// ---- Filter

#[test]
fn a_filter_lets_through_what_is_below_its_cutoff_above_it_or_around_it() {
    let table = table::<Filter>();
    let kind = |kind: f32| Play::new(table).set(filter::KIND, kind).set(filter::CUTOFF, 1000.0);
    let (low_pass, band_pass, high_pass) = (kind(0.0), kind(1.0), kind(2.0));
    assert!(passes(table, &low_pass, 100.0) > 0.95 && passes(table, &low_pass, 7000.0) < 0.05);
    assert!(passes(table, &high_pass, 100.0) < 0.05 && passes(table, &high_pass, 7000.0) > 0.95);
    assert!(passes(table, &band_pass, 1000.0) > 0.95);
    assert!(passes(table, &band_pass, 100.0) < 0.25 && passes(table, &band_pass, 7000.0) < 0.25);
}

#[test]
fn the_resonance_of_a_filter_lifts_what_is_at_its_cutoff() {
    let table = table::<Filter>();
    let ringing = Play::new(table).set(filter::CUTOFF, 1000.0).set(filter::RESONANCE, 0.9);
    assert!(passes(table, &ringing, 1000.0) > 3.0);
}

// ---- Distortion

/// Where the drive of the distortion and of the waveshaper stands to push the sound by so many
/// dB. The drive is a share, as it is in every module, and the whole of it is 48 dB.
fn drive_of(db: f32) -> f32 {
    assert_eq!(distortion::FULL_DRIVE_DB, waveshaper::FULL_DRIVE_DB);
    db / distortion::FULL_DRIVE_DB
}

#[test]
fn each_kind_of_distortion_bends_a_sound_pushed_past_the_ceiling_in_its_own_way() {
    // A steady level of a half, pushed up 12 dB to twice the ceiling.
    let input = vec![0.5; 9600];
    let bent = |kind: f32| {
        let play = Play { input: &input, ..Play::new(table::<Distortion>()) }
            .set(distortion::DRIVE, drive_of(12.04))
            .set(distortion::KIND, kind)
            .set(distortion::VOLUME, 0.0);
        play.run(table::<Distortion>(), 9600).0[9599]
    };
    assert!((bent(0.0) - 0.964).abs() < 0.005, "soft: it leans towards the ceiling and never reaches it");
    assert!((bent(1.0) - 1.0).abs() < 0.005, "hard: it stops at the ceiling");
    assert!(bent(2.0).abs() < 0.005, "fold: it turns back from the ceiling, all the way to nothing");
}

#[test]
fn distortion_squares_off_a_loud_tone_and_leaves_a_quiet_one_nearly_as_it_was() {
    let table = table::<Distortion>();
    let play = |drive: f32| Play::new(table).set(distortion::DRIVE, drive_of(drive)).set(distortion::VOLUME, 0.0);
    // A pure tone is at 64% of its peak on average, a square wave at 100%.
    let squareness = |sound: &[f32]| sound.iter().map(|x| x.abs()).sum::<f32>() / sound.len() as f32 / peak(sound);

    let quiet = tone(440.0, 0.05);
    let (left, _) = Play { input: &quiet, ..play(0.0) }.run(table, 9600);
    assert!((peak(&left[4800..]) - 0.05).abs() < 0.001);

    let loud = tone(440.0, 1.0);
    let (left, _) = Play { input: &loud, ..play(36.0) }.run(table, 9600);
    assert!(peak(&left) <= 1.0, "nothing gets past the ceiling");
    assert!(squareness(&left[4800..]) > 0.9);
}

#[test]
fn the_mix_of_a_distortion_at_nothing_passes_the_sound_untouched() {
    let table = table::<Distortion>();
    assert!(
        (passes(table, &Play::new(table).set(distortion::DRIVE, 1.0).set(distortion::MIX, 0.0), 440.0) - 1.0).abs()
            < 0.001
    );
}

// ---- Equaliser

#[test]
fn an_equaliser_changes_nothing_until_a_band_is_turned() {
    let table = table::<Eq>();
    for hz in [50.0, 440.0, 3100.0, 15_000.0] {
        assert!(lifts(table, &Play::new(table), hz).abs() < 0.01);
    }
}

#[test]
fn each_band_of_an_equaliser_lifts_or_lowers_its_own_part_of_the_sound() {
    let table = table::<Eq>();
    let lows = Play::new(table).set(eq::LOW, 12.0).set(eq::LOW_FREQ, 200.0);
    assert!((lifts(table, &lows, 50.0) - 12.0).abs() < 0.5 && lifts(table, &lows, 3100.0).abs() < 0.5);

    let highs = Play::new(table).set(eq::HIGH, -12.0).set(eq::HIGH_FREQ, 3000.0);
    assert!((lifts(table, &highs, 15_000.0) + 12.0).abs() < 0.5 && lifts(table, &highs, 110.0).abs() < 0.5);

    let bell = Play::new(table).set(eq::BAND_8, 9.0).set(eq::BAND_8_FREQ, 2000.0).set(eq::BAND_8_WIDTH, 1.0);
    assert!((lifts(table, &bell, 2000.0) - 9.0).abs() < 0.2);
    assert!(lifts(table, &bell, 250.0).abs() < 0.5 && lifts(table, &bell, 15_000.0).abs() < 0.5);
}

#[test]
fn the_bands_of_an_equaliser_add_up() {
    let table = table::<Eq>();
    let both = Play::new(table)
        .set(eq::BAND_4, 6.0)
        .set(eq::BAND_4_FREQ, 1000.0)
        .set(eq::BAND_8, 6.0)
        .set(eq::BAND_8_FREQ, 1000.0)
        .set(eq::VOLUME, -12.0);
    assert!(lifts(table, &both, 1000.0).abs() < 0.2, "6 dB and 6 dB, less the 12 dB of the volume");
}

// ---- Compressor

/// Fast to turn down and slow to let go, with no knee: the gain it settles at is easy to work out.
fn squeeze() -> Play<'static> {
    Play::new(table::<Compressor>())
        .set(compressor::THRESHOLD, -20.0)
        .set(compressor::RATIO, 4.0)
        .set(compressor::ATTACK, 1.0)
        .set(compressor::RELEASE, 1000.0)
        .set(compressor::KNEE, 0.0)
}

#[test]
fn a_compressor_turns_down_what_is_over_its_threshold_by_its_ratio() {
    // A full-level tone is 20 dB over. At 4 to 1 it comes out 5 dB over: at -15 dB.
    let out = lifts(table::<Compressor>(), &squeeze(), 1000.0);
    assert!((out + 15.0).abs() < 0.5, "it came out at {out} dB");
}

#[test]
fn a_compressor_leaves_alone_what_is_under_its_threshold() {
    let input = tone(1000.0, 0.05);
    let (left, right) = Play { input: &input, ..squeeze() }.run(table::<Compressor>(), 9600);
    assert_eq!(left, input, "-26 dB is under -20 dB");
    assert_eq!(right, input);
}

#[test]
fn a_compressor_reads_out_how_far_it_turns_the_sound_down() {
    // A full-level tone is 20 dB over. At 4 to 1 it is turned down by 15 dB.
    let loud = tone(1000.0, 1.0);
    let squeezed = Play { input: &loud, ..squeeze() };
    squeezed.run(table::<Compressor>(), 9600);
    assert!((squeezed.meter.get() - 15.0).abs() < 0.5, "the meter read {} dB", squeezed.meter.get());

    let quiet = tone(1000.0, 0.05);
    let left_alone = Play { input: &quiet, ..squeeze() };
    left_alone.run(table::<Compressor>(), 9600);
    assert_eq!(left_alone.meter.get(), 0.0, "under the threshold, nothing is turned down");
}

#[test]
fn the_gain_of_a_compressor_makes_up_for_what_it_took_off() {
    let out = lifts(table::<Compressor>(), &squeeze().set(compressor::GAIN, 15.0), 1000.0);
    assert!(out.abs() < 0.5, "back at full level: {out} dB");
}

#[test]
fn a_compressor_lets_go_over_its_release_time_once_the_sound_is_quiet_again() {
    // A fifth of a second loud, then quiet.
    let mut input = tone(1000.0, 1.0);
    input.extend(tone(1000.0, 0.01).repeat(3));
    let play = Play { input: &input, ..squeeze() }.set(compressor::RELEASE, 200.0);
    let (left, _) = play.run(table::<Compressor>(), input.len());
    assert!(peak(&left[9600..9840]) < 0.003, "just after, the quiet part is still held down");
    assert!((peak(&left[9600 + 14_400..]) - 0.01).abs() < 0.0005, "300 ms later it is as it went in");
}

#[test]
fn the_knee_of_a_compressor_starts_to_turn_down_before_the_threshold() {
    // A tone 3 dB under the threshold.
    let input = tone(1000.0, 0.0708);
    let out = |knee: f32| {
        peak(
            &Play { input: &input, ..squeeze() }.set(compressor::KNEE, knee).run(table::<Compressor>(), 9600).0[4800..],
        )
    };
    assert!((out(0.0) - 0.0708).abs() < 0.0001, "no knee: untouched");
    assert!(out(12.0) < 0.069, "inside a 12 dB knee: turned down a little");
}

// ---- Multi-band compressor

/// The place of a setting of a band: 0 is the low one, 1 the middle and 2 the high one.
fn of_band(band: usize, param: usize) -> usize {
    multiband::BANDS + band * multiband::OF_A_BAND + param
}

/// Turns each band down from -20 dB on, at 4 to 1, with no knee.
fn squeeze_the_bands() -> Play<'static> {
    let play = Play::new(table::<Multiband>()).set(multiband::ATTACK, 1.0).set(multiband::KNEE, 0.0);
    (0..3).fold(play, |play, band| {
        play.set(of_band(band, multiband::THRESHOLD), -20.0)
            .set(of_band(band, multiband::RATIO), 4.0)
            .set(of_band(band, multiband::RELEASE), 1000.0)
    })
}

/// The same with every band left alone.
fn leave_the_bands_alone() -> Play<'static> {
    (0..3).fold(squeeze_the_bands(), |play, band| play.set(of_band(band, multiband::RATIO), 1.0))
}

/// How much louder a full-level tone of `hz` comes out, in dB, once it has settled. It is
/// measured over many turns: the splits move the phase of a tone, and its peaks may then fall
/// between two frames.
fn lifts_the_whole(play: &Play, hz: f32) -> f32 {
    let input = tone(hz, 1.0);
    let (out, _) = Play { input: &input, params: play.params.clone(), ..Play::new(table::<Multiband>()) }
        .run(table::<Multiband>(), 9600);
    20.0 * (loudness(&out[4800..]) / loudness(&input[4800..])).log10()
}

#[test]
fn the_three_bands_add_up_to_the_sound_that_came_in() {
    // At each split, where the bands meet, and on either side of it.
    for hz in [50.0, 150.0, 200.0, 280.0, 1000.0, 2500.0, 3000.0, 4000.0, 12_000.0] {
        let out = lifts_the_whole(&leave_the_bands_alone(), hz);
        assert!(out.abs() < 0.05, "{hz} Hz came out at {out} dB");
    }
}

#[test]
fn each_band_is_turned_down_by_itself() {
    let table = table::<Multiband>();
    // As in the compressor with one band: 20 dB over comes out 5 dB over, at -15 dB.
    for (hz, band) in [(50.0, 0), (800.0, 1), (9000.0, 2)] {
        let out = lifts_the_whole(&squeeze_the_bands(), hz);
        assert!((out + 15.0).abs() < 0.7, "{hz} Hz came out at {out} dB");
        let others = squeeze_the_bands().set(of_band(band, multiband::RATIO), 1.0);
        let out = lifts_the_whole(&others, hz);
        assert!(out.abs() < 0.5, "with its own band left alone {hz} Hz came out at {out} dB");
    }
    // A loud bass does not pull a quiet cymbal down with it.
    let (bass, cymbal) = (tone(50.0, 0.8), tone(10_000.0, 0.05));
    let both: Vec<f32> = bass.iter().zip(&cymbal).map(|(a, b)| a + b).collect();
    let (out, _) = Play { input: &both, ..squeeze_the_bands() }.run(table, 9600);
    let high = |sound: &[f32]| peak(&sound[4800..].windows(2).map(|w| w[1] - w[0]).collect::<Vec<f32>>());
    assert!((high(&out) / high(&cymbal) - 1.0).abs() < 0.1, "{} of {}", high(&out), high(&cymbal));
}

#[test]
fn the_gain_of_a_band_moves_that_band_only() {
    let play = leave_the_bands_alone().set(of_band(1, multiband::GAIN), 6.0);
    let [low, middle, high] = [40.0, 800.0, 14_000.0].map(|hz| lifts_the_whole(&play, hz));
    assert!(low.abs() < 0.3 && (middle - 6.0).abs() < 0.2 && high.abs() < 0.3, "{low} {middle} {high}");
}

#[test]
fn a_split_is_moved_without_a_click() {
    let input = tone(400.0, 0.5);
    let table = table::<Multiband>();
    let play = || Play { input: &input, ..leave_the_bands_alone() };
    let moved = play().turn(4800, multiband::LOW_SPLIT, 1000.0).run(table, 9600).0;
    let still = play().run(table, 9600).0;
    let step = |sound: &[f32]| sound[2400..].windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
    // The phase of the tone moves with the split, so for a moment its pitch does too.
    assert!(step(&moved) < 1.5 * step(&still), "{} and {}", step(&moved), step(&still));
}

// ---- Limiter

/// How many frames a limiter looks ahead: 5 ms at 48 kHz.
const AHEAD: usize = 240;

/// A quiet tone at a tenth of full level that jumps to full level after a tenth of a second.
fn a_sudden_loud_tone() -> Vec<f32> {
    tone(1000.0, 1.0).iter().enumerate().map(|(i, x)| if i < 4800 { x * 0.1 } else { *x }).collect()
}

#[test]
fn a_limiter_is_late_by_as_long_as_it_looks_ahead_and_says_so() {
    assert_eq!(Instance::new(table::<Limiter>(), RATE, CHUNK).unwrap().latency(), AHEAD);

    let input: Vec<f32> = click(960).iter().map(|x| x * 0.5).collect();
    let (left, right) = Play { input: &input, ..Play::new(table::<Limiter>()) }.run(table::<Limiter>(), 960);
    assert_eq!(left[AHEAD], 0.5, "a click that is under the ceiling comes out as it went in, that much later");
    assert_eq!(left.iter().filter(|x| **x != 0.0).count(), 1);
    assert_eq!(left, right);
}

#[test]
fn a_limiter_leaves_alone_what_is_under_its_ceiling() {
    let input = tone(1000.0, 0.25);
    let (left, _) = Play { input: &input, ..Play::new(table::<Limiter>()) }.run(table::<Limiter>(), 9600);
    assert!(left[AHEAD..] == input[..9600 - AHEAD]);
}

#[test]
fn nothing_gets_past_the_ceiling_of_a_limiter() {
    let input = a_sudden_loud_tone();
    let play = Play { input: &input, ..Play::new(table::<Limiter>()).set(limiter::CEILING, -6.0) };
    let (left, _) = play.run(table::<Limiter>(), 9600);
    let ceiling = 0.5012;
    assert!(peak(&left) <= ceiling, "not even as the loud tone starts: {}", peak(&left));
    assert!(peak(&left[7200..]) > 0.99 * ceiling, "and the loud tone is held right at it");
}

#[test]
fn a_limiter_has_turned_the_sound_down_before_a_peak_arrives_so_the_wave_keeps_its_shape() {
    let input = a_sudden_loud_tone();
    let play = Play { input: &input, ..Play::new(table::<Limiter>()).set(limiter::CEILING, -6.0) };
    let (left, _) = play.run(table::<Limiter>(), 9600);
    // The loud tone starts at frame 4800 and has its first peak 12 frames later. From that
    // peak on, what comes out is what went in at half level. A limiter that only cut the
    // tops off would flatten them.
    for i in 4812..9600 - AHEAD {
        let (was, is) = (input[i], left[i + AHEAD]);
        assert!((is - was * 0.5012).abs() < 0.002, "frame {i}: {was} came out as {is}");
    }
}

#[test]
fn a_limiter_lets_go_again_over_its_release_time() {
    // A loud tone for a tenth of a second, and then the same tone at a tenth of the level.
    let input: Vec<f32> =
        (0..4).flat_map(|_| tone(1000.0, 1.0)).enumerate().map(|(i, x)| if i < 4800 { x } else { x * 0.1 }).collect();
    let play =
        Play { input: &input, ..Play::new(table::<Limiter>()).set(limiter::CEILING, -6.0).set(limiter::RELEASE, 50.0) };
    let (left, _) = play.run(table::<Limiter>(), input.len());
    let soon_after = peak(&left[4800 + AHEAD + 100..4800 + AHEAD + 200]);
    assert!(soon_after < 0.07, "just after the loud part it is still turned down: {soon_after}");
    let later = peak(&left[4800 + AHEAD + 9600..]);
    assert!((later - 0.1).abs() < 0.001, "a fifth of a second on, the quiet tone is back at its own level: {later}");
}

// ---- A note's place between left and right

fn pan(note: i32, to: f32) -> Event {
    event(NOTE_PAN, note as u32, note, to)
}

#[test]
fn the_octave_of_a_synth_moves_every_note_by_whole_octaves() {
    let a_second = |octave: f32| {
        let synth = plain_synth().set(synth::OCTAVE, synth::NO_OCTAVE as f32 + octave);
        synth.at(0, on(69)).run(table::<Synth>(), 48_000).0
    };
    assert!(cycles(&a_second(0.0)).abs_diff(440) <= 1, "the A above middle C, as it is");
    assert!(cycles(&a_second(-1.0)).abs_diff(220) <= 1, "an octave down");
    assert!(cycles(&a_second(2.0)).abs_diff(1760) <= 2, "two octaves up");
}

#[test]
fn a_new_synth_rings_on_for_a_moment_after_its_key_is_let_go() {
    let synth = Play::new(table::<Synth>()).set(synth::SUSTAIN, 1.0);
    let (left, _) = synth.at(0, on(69)).at(24_000, off(69)).run(table::<Synth>(), 72_000);
    let held = peak(&left[19_200..24_000]);
    let a_fifth_of_a_second_on = peak(&left[24_000 + 9600..24_000 + 10_600]) / held;
    assert!((0.05..0.25).contains(&a_fifth_of_a_second_on), "still heard: {a_fifth_of_a_second_on}");
    assert!(peak(&left[24_000 + 36_000..]) < 0.001, "and gone three quarters of a second on");
}

/// A synth set as one of the presets that come with it.
fn preset(name: &str) -> Play<'static> {
    preset_of(table::<Synth>(), name)
}

#[test]
fn a_synth_comes_with_a_bass_a_lead_a_pad_and_a_pluck() {
    let names: Vec<&str> = table::<Synth>().presets.as_slice().iter().map(|preset| preset.name.as_str()).collect();
    assert_eq!(names, ["Bass", "Lead", "Pad", "Pluck"]);

    // The A below middle C, held for a second and then let go.
    let played = |name: &str| preset(name).at(0, on(57)).at(48_000, off(57)).run(table::<Synth>(), 96_000).0;
    let (bass, lead, pad, pluck) = (played("Bass"), played("Lead"), played("Pad"), played("Pluck"));
    for sound in [&bass, &lead, &pad, &pluck] {
        assert!(peak(sound) > 0.05, "each of them is heard");
    }
    let end_of_the_hold = |sound: &[f32]| peak(&sound[43_200..48_000]);
    let after = |sound: &[f32]| peak(&sound[48_000 + 19_200..48_000 + 24_000]);

    assert!(peak(&pad[..2400]) < 0.2 * end_of_the_hold(&pad), "a pad comes in slowly");
    assert!(after(&pad) > 0.1 * end_of_the_hold(&pad), "and rings on for a long time");
    assert!(end_of_the_hold(&pluck) < 0.01 * peak(&pluck[..4800]), "a pluck dies away while the key is held");
    assert!(end_of_the_hold(&lead) > 0.3 * peak(&lead), "a lead holds");
    assert!(end_of_the_hold(&bass) > 0.3 * peak(&bass) && after(&bass) < 0.001, "a bass holds, and stops short");

    // The bass is an octave down: with one plain wave, the A at 220 Hz is heard at 110 Hz.
    let plain = preset("Bass").set(synth::WAVE_1, 3.0).set(synth::MIX, 0.0);
    let plain = plain.set(synth::CUTOFF, 20_000.0).set(synth::FILTER_ENV, 0.0).at(0, on(57));
    assert!(cycles(&plain.run(table::<Synth>(), 48_000).0).abs_diff(110) <= 1);
}

#[test]
fn a_synth_note_placed_as_it_starts_is_on_that_side_from_its_first_frame() {
    let (left, right) = plain_synth().at(0, on(69)).at(0, pan(69, 1.0)).run(table::<Synth>(), 4800);
    assert_eq!(peak(&left), 0.0, "all the way to the right");
    assert!(peak(&right) > 0.5);

    let (left, right) = plain_synth().at(0, on(69)).at(0, pan(69, -0.5)).run(table::<Synth>(), 4800);
    assert!((peak(&right) / peak(&left) - 0.5).abs() < 0.01, "half way to the left, the right is at half");
}

#[test]
fn each_note_of_a_synth_has_its_own_place_and_the_next_note_starts_in_the_middle() {
    // A short release, so that the first two notes have died away before the third starts.
    let play = plain_synth().set(synth::RELEASE, 150.0);
    let play = play.at(0, on(60)).at(0, pan(60, -1.0)).at(0, on(72)).at(0, pan(72, 1.0));
    let (left, right) = play.at(24_000, off(60)).at(24_000, off(72)).at(48_000, on(69)).run(table::<Synth>(), 72_000);
    assert!(cycles(&left[..24_000]).abs_diff(131) <= 1, "only the low note on the left");
    assert!(cycles(&right[..24_000]).abs_diff(262) <= 1, "only the high note on the right");
    assert_eq!(left[60_000..], right[60_000..], "a note that is not placed is in the middle");
}

#[test]
fn a_sounding_synth_note_moves_to_its_new_place_without_a_click() {
    let (left, right) = plain_synth().at(0, on(69)).at(24_000, pan(69, 1.0)).run(table::<Synth>(), 48_000);
    assert_eq!(left[..24_000], right[..24_000]);
    assert!(peak(&left[24_000 + 480..]) < 0.01 && peak(&right[24_000 + 480..]) > 0.5, "there in 10 ms");
    let biggest_step = left.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
    assert!(biggest_step < 0.07, "no more than the wave itself steps: {biggest_step}");
}

#[test]
fn a_sample_is_placed_between_left_and_right_from_its_first_frame() {
    let hit = vec![0.5; 100];
    let kit = player(&[slot(&hit, 1, RATE)]).at(0, on(60)).at(0, pan(60, -1.0));
    let (left, right) = kit.run(table::<Sampler>(), 100);
    assert!((left[50] - 0.5).abs() < 1e-4, "the left in full: {}", left[50]);
    assert_eq!(peak(&right), 0.0, "and nothing on the right, not even as it starts");
}

/// Two seconds of what an LFO with a cycle of one second puts out on its one channel.
fn two_turns(shape: usize) -> Vec<f32> {
    let lfo = Play::new(table::<Lfo>()).set(lfo::CYCLE, 1000.0).set(lfo::WAVE, shape as f32);
    lfo.run(table::<Lfo>(), 2 * RATE as usize).0
}

/// A place in the first turn of a wave that takes a second: 0.25 is a quarter of the way round.
fn at(part: f64) -> usize {
    (part * RATE) as usize
}

#[test]
fn an_lfo_goes_round_once_in_its_cycle_time_from_the_middle_upwards() {
    let wave = two_turns(lfo::SINE);
    assert_eq!(cycles(&wave), 1, "it rises through the middle once more, at the start of its second turn");
    assert_eq!(wave[0], 0.0);
    assert!((wave[at(0.25)] - 1.0).abs() < 1e-6 && (wave[at(0.75)] + 1.0).abs() < 1e-6, "from 1 down to -1");
    assert!((wave[at(1.25)] - 1.0).abs() < 1e-6, "and the same again");
}

#[test]
fn each_shape_of_an_lfo_swings_from_minus_one_to_one() {
    let near = |wave: &[f32], part: f64, value: f32| (wave[at(part)] - value).abs() < 1e-3;

    let triangle = two_turns(lfo::TRIANGLE);
    assert!(near(&triangle, 0.0, 0.0) && near(&triangle, 0.125, 0.5) && near(&triangle, 0.25, 1.0));
    assert!(near(&triangle, 0.5, 0.0) && near(&triangle, 0.75, -1.0), "straight up, and straight down again");

    let saw = two_turns(lfo::SAW);
    assert!(near(&saw, 0.0, 0.0) && near(&saw, 0.25, 0.5) && near(&saw, 0.499, 0.998), "up all the way");
    assert!(near(&saw, 0.501, -0.998) && near(&saw, 0.75, -0.5), "then back to the bottom at once");

    let square = two_turns(lfo::SQUARE);
    assert!(near(&square, 0.0, 1.0) && near(&square, 0.499, 1.0), "at the top for half of the time");
    assert!(near(&square, 0.501, -1.0) && near(&square, 0.999, -1.0), "and at the bottom for the rest");
}

#[test]
fn the_width_of_a_pulse_is_how_much_of_each_turn_it_spends_at_the_top() {
    let pulse = |width: f32| {
        let lfo = Play::new(table::<Lfo>()).set(lfo::CYCLE, 1000.0).set(lfo::WAVE, lfo::PULSE as f32);
        lfo.set(lfo::WIDTH, width).run(table::<Lfo>(), 2 * RATE as usize).0
    };
    let at_the_top = |wave: &[f32]| wave[..RATE as usize].iter().filter(|value| **value == 1.0).count();
    let blip = pulse(0.1);
    assert!(at_the_top(&blip).abs_diff(RATE as usize / 10) <= 1, "a tenth of the turn at the top");
    assert!(blip[at(0.05)] == 1.0 && blip[at(0.15)] == -1.0, "at the start of it, and the rest at the bottom");
    assert_eq!(blip[at(1.05)], 1.0, "and the same in the next turn");
    assert!(at_the_top(&pulse(0.75)).abs_diff(RATE as usize * 3 / 4) <= 1);
    assert_eq!(pulse(0.5), two_turns(lfo::SQUARE), "with the width half way, it is the square");
    let narrow_square = Play::new(table::<Lfo>()).set(lfo::CYCLE, 1000.0).set(lfo::WAVE, lfo::SQUARE as f32);
    let narrow_square = narrow_square.set(lfo::WIDTH, 0.1).run(table::<Lfo>(), 2 * RATE as usize).0;
    assert_eq!(narrow_square, two_turns(lfo::SQUARE), "the width does nothing to the other shapes");
}

#[test]
fn the_depth_of_an_lfo_is_how_far_it_swings() {
    let shallow = Play::new(table::<Lfo>()).set(lfo::CYCLE, 100.0).set(lfo::DEPTH, 0.25);
    assert!((peak(&shallow.run(table::<Lfo>(), RATE as usize).0) - 0.25).abs() < 1e-4);
    let still = Play::new(table::<Lfo>()).set(lfo::DEPTH, 0.0);
    assert_eq!(peak(&still.run(table::<Lfo>(), RATE as usize).0), 0.0);
}

// ---- Modulators that are not waves

/// The song gets to a place: so many beats in, at a tempo of 120.
fn song_at(beats: f64) -> Event {
    Event { offset: 0, kind: SONG_AT, note: 0, step: 0, pitch: beats, velocity: 120.0 }
}

/// A second of what a module that follows the song puts out, from a place in the song.
fn a_second_from(table: &'static ModuleTable, play: Play, beats: f64) -> Vec<f32> {
    play.at(0, song_at(beats)).run(table, RATE as usize).0
}

#[test]
fn an_lfo_is_at_the_same_place_in_its_wave_whenever_the_song_is_at_the_same_place() {
    // A turn takes a second, which is two beats at 120: at beat 2.5 it is a quarter of the way round again.
    let lfo = || Play::new(table::<Lfo>()).set(lfo::CYCLE, 1000.0);
    let from_beat_2_5 = a_second_from(table::<Lfo>(), lfo(), 2.5);
    assert!((from_beat_2_5[0] - 1.0).abs() < 1e-6, "a sine is at its top a quarter of the way round");
    let from_the_start = a_second_from(table::<Lfo>(), lfo(), 0.0);
    assert!((from_the_start[at(0.25)] - from_beat_2_5[0]).abs() < 1e-6, "as it is a quarter of a second in");
}

#[test]
fn a_free_lfo_takes_no_notice_of_where_the_song_is() {
    let free = Play::new(table::<Lfo>()).set(lfo::CYCLE, 1000.0).set(lfo::PHASE, lfo::FREE as f32);
    assert_eq!(a_second_from(table::<Lfo>(), free, 2.5)[0], 0.0, "it starts in the middle, as it always does");
}

/// What an LFO with the random shape puts out when each turn lasts a tenth of a second.
fn chance() -> Play<'static> {
    Play::new(table::<Lfo>()).set(lfo::CYCLE, 100.0).set(lfo::WAVE, lfo::RANDOM as f32)
}

/// The value in the middle of each tenth of a second.
fn tenths(values: &[f32]) -> Vec<f32> {
    values.chunks(RATE as usize / 10).map(|tenth| tenth[tenth.len() / 2]).collect()
}

#[test]
fn the_random_shape_holds_a_value_for_a_turn_and_then_jumps_to_another() {
    let values = chance().run(table::<Lfo>(), RATE as usize).0;
    for tenth in values.chunks(RATE as usize / 10) {
        let held = &tenth[2..tenth.len() - 2];
        assert!(held.iter().all(|value| *value == held[0]), "one value for the whole of its time");
    }
    let mut different = tenths(&values);
    assert!(different.iter().all(|value| value.abs() <= 1.0));
    different.sort_by(f32::total_cmp);
    different.dedup();
    assert_eq!(different.len(), 10, "ten values in a second, no two the same");
    assert!(different[9] - different[0] > 1.0, "spread over the range: {different:?}");
}

#[test]
fn the_random_shape_makes_the_choices_the_random_modulator_made() {
    // What the Random modulator, which the shape took the place of, put out with these settings.
    let before = [0.7666216, 0.13312314, 0.18237947, -0.7730993, -0.13708836];
    assert_eq!(tenths(&chance().run(table::<Lfo>(), RATE as usize).0)[..5], before);
}

#[test]
fn the_random_shape_has_the_same_values_whenever_the_song_is_at_the_same_place() {
    // Beat 8 at 120 is four seconds in.
    let from_the_start = chance().at(0, song_at(0.0)).run(table::<Lfo>(), 5 * RATE as usize).0;
    let from_beat_8 = a_second_from(table::<Lfo>(), chance(), 8.0);
    assert_eq!(tenths(&from_beat_8), tenths(&from_the_start[4 * RATE as usize..]));
    assert_ne!(tenths(&from_beat_8), tenths(&from_the_start[..RATE as usize]), "which are not the first ten");
}

#[test]
fn a_smooth_random_shape_glides_to_each_new_value() {
    let values = chance().set(lfo::SMOOTH, 1.0).run(table::<Lfo>(), RATE as usize).0;
    let biggest_step = values.windows(2).map(|pair| (pair[1] - pair[0]).abs()).fold(0.0, f32::max);
    // From one end of the range to the other in a tenth of a second is the fastest it can go.
    assert!(biggest_step <= 2.0 / (RATE as f32 / 10.0) * 1.01, "no jumps: {biggest_step}");
    let jumping = tenths(&chance().run(table::<Lfo>(), RATE as usize).0);
    let ends: Vec<f32> = values.chunks(RATE as usize / 10).map(|tenth| tenth[tenth.len() - 3]).collect();
    for (end, value) in ends.iter().zip(&jumping) {
        assert!((end - value).abs() < 0.01, "it gets to each value by the end of its time: {end} and {value}");
    }
}

#[test]
fn the_depth_of_the_random_shape_is_how_far_its_values_swing() {
    let full = chance().run(table::<Lfo>(), RATE as usize).0;
    let shallow = chance().set(lfo::DEPTH, 0.25).run(table::<Lfo>(), RATE as usize).0;
    assert!((peak(&shallow) - 0.25 * peak(&full)).abs() < 1e-6);
}

/// Half a second of a tone at a level, then half a second of nothing.
fn a_burst(level: f32) -> Vec<f32> {
    let tone = (0..RATE as usize / 2).map(|i| level * (i as f32 * 0.05).sin());
    tone.chain(std::iter::repeat_n(0.0, RATE as usize / 2)).collect()
}

#[test]
fn a_follower_goes_up_to_the_level_of_the_sound_and_falls_back_when_it_stops() {
    let sound = a_burst(0.5);
    let follower = Play { input: &sound, ..Play::new(table::<Follower>()) };
    let level = follower.run(table::<Follower>(), RATE as usize).0;
    assert_eq!(level[0], 0.0);
    let while_it_sounds = &level[RATE as usize / 4..RATE as usize / 2];
    assert!(while_it_sounds.iter().all(|l| (0.3..=0.5).contains(l)), "near the peaks of the sound, never above");
    assert!(level[RATE as usize - 1] < 0.01, "back down half a second after: {}", level[RATE as usize - 1]);
    assert!(level.iter().all(|l| *l >= 0.0), "a level is never below nothing");
}

#[test]
fn the_gain_of_a_follower_makes_a_quiet_sound_count_for_more_and_its_output_stops_at_one() {
    let sound = a_burst(0.1);
    let follower = |gain: f32| Play { input: &sound, ..Play::new(table::<Follower>()) }.set(follower::GAIN, gain);
    let plain = peak(&follower(0.0).run(table::<Follower>(), RATE as usize).0);
    let louder = peak(&follower(12.0).run(table::<Follower>(), RATE as usize).0);
    assert!((louder / plain - 3.98).abs() < 0.05, "12 dB is four times: {plain} and {louder}");
    assert_eq!(peak(&follower(24.0).run(table::<Follower>(), RATE as usize).0), 1.0, "0.1 times 16 is over the top");
}

#[test]
fn a_slower_release_of_a_follower_takes_longer_to_fall_back() {
    let sound = a_burst(0.5);
    let follower =
        |release: f32| Play { input: &sound, ..Play::new(table::<Follower>()) }.set(follower::RELEASE, release);
    let after = RATE as usize / 2 + RATE as usize / 10;
    let quick = follower(20.0).run(table::<Follower>(), RATE as usize).0[after];
    let slow = follower(2000.0).run(table::<Follower>(), RATE as usize).0[after];
    assert!(quick < 0.01 && slow > 0.3, "a tenth of a second after the sound stops: {quick} and {slow}");
}

/// A second of a sine at a pitch and a level.
fn a_long_tone(hz: f64, level: f32) -> Vec<f32> {
    (0..RATE as usize).map(|i| level * (std::f64::consts::TAU * hz * i as f64 / RATE).sin() as f32).collect()
}

#[test]
fn a_follower_can_read_how_loud_a_sound_is_over_a_moment_in_place_of_its_peaks() {
    // A tone, and one short click in silence. The peaks of both are at a half.
    let (steady, mut click) = (a_long_tone(440.0, 0.5), vec![0.0; RATE as usize]);
    click[24_000..24_010].fill(0.5);
    let most = |sound: &[f32], reads: usize| {
        let follower = Play { input: sound, ..Play::new(table::<Follower>()) }.set(follower::READS, reads as f32);
        peak(&follower.set(follower::ATTACK, 0.1).run(table::<Follower>(), RATE as usize).0)
    };
    assert!(most(&steady, follower::PEAK) > 0.49 && most(&click, follower::PEAK) > 0.49);
    let rms = most(&steady, follower::RMS);
    assert!((rms - 0.5 / 2f32.sqrt()).abs() < 0.01, "0.7 of the peak of a sine: {rms}");
    assert!(most(&click, follower::RMS) < 0.1, "a click is not loud: {}", most(&click, follower::RMS));
}

#[test]
fn a_follower_can_read_how_high_the_strongest_tone_is_between_two_frequencies() {
    // Two tones at once: the louder is at 200 Hz.
    let sound: Vec<f32> = a_long_tone(200.0, 0.5).iter().zip(a_long_tone(1600.0, 0.2)).map(|(a, b)| a + b).collect();
    let hears = |low: f32, high: f32| {
        let follower = Play { input: &sound, ..Play::new(table::<Follower>()) };
        let follower = follower.set(follower::READS, follower::TONE as f32);
        follower.set(follower::LOW, low).set(follower::HIGH, high).run(table::<Follower>(), RATE as usize).0[40_000]
    };
    // 200 is one octave of the four from 100 to 1600.
    assert!((hears(100.0, 1600.0) - 0.25).abs() < 0.01, "{}", hears(100.0, 1600.0));
    // With the louder tone out of the range, the other is heard: two octaves of the three from 400 to 3200.
    assert!((hears(400.0, 3200.0) - 2.0 / 3.0).abs() < 0.01, "{}", hears(400.0, 3200.0));
    assert_eq!(hears(4000.0, 8000.0), 0.0, "there is no tone to hear up there");
}

#[test]
fn a_follower_keeps_the_last_tone_when_the_sound_stops_and_inverse_turns_it_upside_down() {
    let mut sound = a_long_tone(400.0, 0.5);
    sound[24_000..].fill(0.0);
    let follower = Play { input: &sound, ..Play::new(table::<Follower>()) };
    let follower = follower.set(follower::READS, follower::TONE as f32).set(follower::INVERSE, 1.0);
    let follower = follower.set(follower::LOW, 100.0).set(follower::HIGH, 1600.0);
    let out = follower.run(table::<Follower>(), RATE as usize).0;
    assert!((out[20_000] + 0.5).abs() < 0.01, "half way up from 100 to 1600, and down: {}", out[20_000]);
    assert!((out[47_999] + 0.5).abs() < 0.03, "{}", out[47_999]);
}

#[test]
fn a_level_gate_is_on_while_the_sound_is_above_its_level_and_off_soon_after() {
    let sound = a_burst(0.5);
    let gate = Play { input: &sound, ..Play::new(table::<LevelGate>()) };
    let out = gate.run(table::<LevelGate>(), RATE as usize).0;
    assert_eq!(out[0], 0.0, "off until there is sound");
    let while_it_sounds = &out[RATE as usize / 10..RATE as usize / 2];
    assert!(while_it_sounds.iter().all(|on| *on > 0.99), "on all the way through, not once for each turn of the wave");
    assert!(out[RATE as usize / 2 + RATE as usize / 40] > 0.99, "held on for 50 ms after the sound stops");
    assert!(out[RATE as usize / 2 + RATE as usize / 10] < 0.01, "and off after that");
}

#[test]
fn a_sound_below_the_level_of_a_level_gate_leaves_it_off() {
    // 0.01 is 40 dB down, and the gate opens at 30 dB down.
    let sound = a_burst(0.01);
    let gate = Play { input: &sound, ..Play::new(table::<LevelGate>()) };
    assert_eq!(peak(&gate.run(table::<LevelGate>(), RATE as usize).0), 0.0);
    let lower = Play { input: &sound, ..Play::new(table::<LevelGate>()) }.set(level_gate::LEVEL, -50.0);
    assert!(peak(&lower.run(table::<LevelGate>(), RATE as usize).0) > 0.99, "until the level is brought under it");
}

#[test]
fn a_level_gate_goes_on_and_off_over_its_fade_time_and_not_at_once() {
    let sound = a_burst(0.5);
    let gate = Play { input: &sound, ..Play::new(table::<LevelGate>()) }.set(level_gate::SMOOTH, 100.0);
    let out = gate.run(table::<LevelGate>(), RATE as usize).0;
    let biggest_step = out.windows(2).map(|pair| (pair[1] - pair[0]).abs()).fold(0.0, f32::max);
    assert!(biggest_step < 0.002, "{biggest_step}");
    assert!(out[RATE as usize / 4] > 0.99, "it still gets there");
}

// ---- Chorus

/// A second of a pure tone.
fn long_tone(hz: f32, level: f32) -> Vec<f32> {
    (0..RATE as usize).map(|i| level * (std::f32::consts::TAU * hz * i as f32 / RATE as f32).sin()).collect()
}

/// The shortest and the longest wave of a sound, in frames, once it has settled.
fn waves(sound: &[f32]) -> (usize, usize) {
    let rises: Vec<usize> = (4800..sound.len()).filter(|i| sound[i - 1] < 0.0 && sound[*i] >= 0.0).collect();
    let lengths = || rises.windows(2).map(|pair| pair[1] - pair[0]);
    (lengths().min().unwrap(), lengths().max().unwrap())
}

#[test]
fn the_copy_a_chorus_makes_is_late_by_its_delay() {
    let input = click(4800);
    let only_the_copy = Play { input: &input, ..Play::new(table::<Chorus>()) }
        .set(chorus::DELAY, 10.0)
        .set(chorus::DEPTH, 0.0)
        .set(chorus::MIX, 1.0);
    let (left, right) = only_the_copy.run(table::<Chorus>(), 4800);
    let loudest = (0..4800).max_by(|a, b| left[*a].total_cmp(&left[*b])).unwrap();
    assert_eq!((loudest, left[loudest]), (480, 1.0), "10 ms after the click");
    assert_eq!(left, right);
}

#[test]
fn the_drift_of_a_chorus_wavers_the_pitch_of_its_copy() {
    // A wave of 440 Hz is 109 frames long.
    let input = long_tone(440.0, 1.0);
    let copy = || Play { input: &input, ..Play::new(table::<Chorus>()) }.set(chorus::SPREAD, 0.0).set(chorus::MIX, 1.0);
    let still = copy().set(chorus::DEPTH, 0.0).run(table::<Chorus>(), 48_000).0;
    assert!(matches!(waves(&still), (109, 109 | 110)), "with no drift every wave is as it came: {:?}", waves(&still));

    let drifting = copy().set(chorus::DEPTH, 5.0).set(chorus::RATE, 5.0);
    let (shortest, longest) = waves(&drifting.run(table::<Chorus>(), 48_000).0);
    assert!(shortest < 100 && longest > 120, "sharp, then flat: waves from {shortest} to {longest} frames");
}

#[test]
fn the_spread_of_a_chorus_makes_its_two_sides_drift_apart() {
    let input = long_tone(440.0, 1.0);
    let together = Play { input: &input, ..Play::new(table::<Chorus>()) }.set(chorus::SPREAD, 0.0);
    let (left, right) = together.run(table::<Chorus>(), 48_000);
    assert_eq!(left, right);
    let apart = Play { input: &input, ..Play::new(table::<Chorus>()) }.set(chorus::SPREAD, 1.0);
    let (left, right) = apart.run(table::<Chorus>(), 48_000);
    let differ = left.iter().zip(&right).map(|(l, r)| (l - r).abs()).fold(0.0, f32::max);
    assert!(differ > 0.3, "{differ}");
}

#[test]
fn a_chorus_with_no_mix_passes_the_sound_untouched() {
    let input = tone(440.0, 0.5);
    let (left, _) =
        Play { input: &input, ..Play::new(table::<Chorus>()) }.set(chorus::MIX, 0.0).run(table::<Chorus>(), 9600);
    assert_eq!(left, input);
}

// ---- Flanger

/// A flanger that does not sweep: the sound, and a copy of it 1 ms late, half and half.
fn comb() -> Play<'static> {
    Play::new(table::<Flanger>()).set(flanger::DELAY, 1.0).set(flanger::DEPTH, 0.0).set(flanger::FEEDBACK, 0.0)
}

/// The loudest and the quietest hundredth of a second of a sound, once it has settled.
fn quietest_and_loudest(sound: &[f32]) -> (f32, f32) {
    let levels = || sound[4800..].chunks(480).map(peak);
    (levels().fold(f32::MAX, f32::min), levels().fold(0.0, f32::max))
}

#[test]
fn a_flanger_cancels_the_pitch_whose_wave_is_twice_as_long_as_its_delay() {
    // A copy 1 ms late is upside down against a wave of 2 ms, and in step with a wave of 1 ms.
    assert!(passes(table::<Flanger>(), &comb(), 500.0) < 0.01);
    assert!(passes(table::<Flanger>(), &comb(), 1000.0) > 0.99);
}

#[test]
fn the_sweep_of_a_flanger_moves_what_it_cancels_up_and_down() {
    let input = long_tone(500.0, 1.0);
    let still = Play { input: &input, ..comb() }.run(table::<Flanger>(), 48_000).0;
    assert!(quietest_and_loudest(&still).1 < 0.01, "cancelled all the time");

    let sweeping = Play { input: &input, ..comb() }.set(flanger::DEPTH, 1.0).set(flanger::RATE, 2.0);
    let (quietest, loudest) = quietest_and_loudest(&sweeping.run(table::<Flanger>(), 48_000).0);
    assert!(quietest < 0.2 && loudest > 0.9, "cancelled only as the sweep passes: {quietest} to {loudest}");
}

#[test]
fn the_feedback_of_a_flanger_brings_the_copy_back_again_and_again() {
    let input = click(4800);
    let ringing = Play { input: &input, ..comb() }.set(flanger::FEEDBACK, 0.5).set(flanger::MIX, 1.0);
    let left = ringing.run(table::<Flanger>(), 4800).0;
    assert_eq!([left[48], left[96], left[144]], [1.0, 0.5, 0.25], "every millisecond, half as loud each time");
    assert_eq!(peak(&left[49..96]), 0.0);
}

// ---- Phaser

/// A phaser that does not sweep, with its middle at 1 kHz.
fn still_phaser() -> Play<'static> {
    Play::new(table::<Phaser>()).set(phaser::CENTRE, 1000.0).set(phaser::DEPTH, 0.0).set(phaser::FEEDBACK, 0.0)
}

#[test]
fn a_phaser_cuts_two_notches_in_the_sound_one_each_side_of_its_centre() {
    let phaser = table::<Phaser>();
    assert!(passes(phaser, &still_phaser(), 415.0) < 0.02, "the lower notch");
    assert!(passes(phaser, &still_phaser(), 2398.0) < 0.02, "the upper notch");
    assert!(passes(phaser, &still_phaser(), 1000.0) > 0.99, "between them the sound is whole");
    assert!(passes(phaser, &still_phaser(), 60.0) > 0.95, "and so it is far below them");
}

#[test]
fn the_sweep_of_a_phaser_moves_its_notches_up_and_down() {
    let input = long_tone(415.0, 1.0);
    let sweeping = Play { input: &input, ..still_phaser() }.set(phaser::DEPTH, 2.0).set(phaser::RATE, 2.0);
    let (quietest, loudest) = quietest_and_loudest(&sweeping.run(table::<Phaser>(), 48_000).0);
    assert!(quietest < 0.2 && loudest > 0.9, "cut only as a notch passes: {quietest} to {loudest}");
}

#[test]
fn the_feedback_of_a_phaser_lifts_what_is_between_its_notches() {
    let ringing = still_phaser().set(phaser::FEEDBACK, 0.5);
    assert!(passes(table::<Phaser>(), &ringing, 1000.0) > 1.4);
    assert!(passes(table::<Phaser>(), &ringing, 415.0) < 0.4, "the notches are narrower, and still there");
}

// ---- Bit crusher

#[test]
fn a_bit_crusher_at_16_bits_and_the_full_rate_changes_next_to_nothing() {
    let input = tone(440.0, 0.5);
    let left = Play { input: &input, ..Play::new(table::<Crusher>()) }
        .set(crusher::BITS, 16.0)
        .run(table::<Crusher>(), 9600)
        .0;
    let changed = left.iter().zip(&input).map(|(out, x)| (out - x).abs()).fold(0.0, f32::max);
    assert!(changed < 0.00002, "{changed}");
}

#[test]
fn fewer_bits_leave_fewer_steps_of_loudness() {
    let input = tone(440.0, 1.0);
    let steps = |bits: f32| {
        let play = Play { input: &input, ..Play::new(table::<Crusher>()) }.set(crusher::BITS, bits);
        let mut found: Vec<f32> = play.run(table::<Crusher>(), 9600).0;
        found.sort_by(f32::total_cmp);
        found.dedup();
        found
    };
    assert_eq!(steps(2.0), [-1.0, -0.5, 0.0, 0.5, 1.0]);
    assert_eq!(steps(1.0), [-1.0, 0.0, 1.0]);
}

#[test]
fn a_lower_rate_holds_each_reading_of_the_sound_for_several_frames() {
    let input = tone(440.0, 1.0);
    let held =
        Play { input: &input, ..Play::new(table::<Crusher>()) }.set(crusher::BITS, 16.0).set(crusher::RATE, 4800.0);
    let left = held.run(table::<Crusher>(), 9600).0;
    let readings = 1 + left.windows(2).filter(|pair| pair[0] != pair[1]).count();
    assert!((955..=965).contains(&readings), "about one in ten frames: {readings} readings in 9600 frames");
}

#[test]
fn a_bit_crusher_with_no_mix_passes_the_sound_untouched() {
    let input = tone(440.0, 0.5);
    let play = Play { input: &input, ..Play::new(table::<Crusher>()) }.set(crusher::BITS, 2.0).set(crusher::MIX, 0.0);
    assert_eq!(play.run(table::<Crusher>(), 9600).0, input);
}

// ---- Stereo width

/// A tone on the left and nothing on the right.
fn on_the_left(input: &[f32]) -> Play<'_> {
    Play { input, right: Some(&[0.0; 9600]), ..Play::new(table::<Width>()) }
}

#[test]
fn at_a_width_of_1_the_sound_is_left_as_it_is() {
    let input = tone(440.0, 0.5);
    let (left, right) = on_the_left(&input).run(table::<Width>(), 9600);
    assert_eq!((left, peak(&right)), (input, 0.0));
}

#[test]
fn at_no_width_both_sides_are_the_same() {
    let input = tone(440.0, 0.5);
    let (left, right) = on_the_left(&input).set(width::WIDTH, 0.0).run(table::<Width>(), 9600);
    assert_eq!(left, right);
    assert!((peak(&left) - 0.25).abs() < 0.001, "each has half of what was on the left");
}

#[test]
fn above_1_what_differs_between_the_sides_is_made_louder_and_what_they_share_is_not() {
    let (input, upside_down) = (tone(440.0, 0.25), tone(440.0, -0.25));
    let opposite = Play { input: &input, right: Some(&upside_down), ..Play::new(table::<Width>()) };
    let (left, right) = opposite.set(width::WIDTH, 2.0).run(table::<Width>(), 9600);
    assert!((peak(&left) - 0.5).abs() < 0.001 && (peak(&right) - 0.5).abs() < 0.001, "twice as loud");

    let the_same = Play { input: &input, ..Play::new(table::<Width>()) }.set(width::WIDTH, 2.0);
    assert_eq!(the_same.run(table::<Width>(), 9600).0, input);
}

#[test]
fn the_pan_of_the_stereo_width_turns_one_side_down() {
    let input = tone(440.0, 0.5);
    let both = |pan: f32| {
        let (left, right) =
            Play { input: &input, ..Play::new(table::<Width>()) }.set(width::PAN, pan).run(table::<Width>(), 9600);
        (peak(&left), peak(&right))
    };
    assert_eq!(both(-1.0), (0.5, 0.0), "all the way left");
    assert_eq!(both(0.5), (0.25, 0.5), "half way right: the left at half");
}

// ---- Gate

/// Half a second of a loud tone, then half a second of a quiet one: 6 dB and 40 dB down.
fn loud_then_quiet() -> Vec<f32> {
    let (loud, quiet) = (long_tone(440.0, 0.5), long_tone(440.0, 0.01));
    [&loud[..24_000], &quiet[24_000..]].concat()
}

/// A gate that opens at 20 dB down, at once.
fn gate_at_20_down() -> Play<'static> {
    Play::new(table::<Gate>()).set(gate::LEVEL, -20.0).set(gate::ATTACK, 0.1)
}

#[test]
fn a_gate_lets_through_what_is_over_its_level_and_shuts_on_what_is_under_it() {
    let input = loud_then_quiet();
    let out = Play { input: &input, ..gate_at_20_down() }.run(table::<Gate>(), 48_000).0;
    assert!((peak(&out[4800..24_000]) - 0.5).abs() < 0.001, "the loud tone is as it came");
    assert_eq!(peak(&out[43_200..]), 0.0, "the quiet one is gone");
}

#[test]
fn a_gate_stays_open_for_its_hold_time_and_then_shuts_over_its_release_time() {
    let input = loud_then_quiet();
    let play = Play { input: &input, ..gate_at_20_down() }.set(gate::HOLD, 100.0).set(gate::RELEASE, 50.0);
    let out = play.run(table::<Gate>(), 48_000).0;
    let after = |ms: usize| peak(&out[24_000 + ms * 48..24_000 + (ms + 5) * 48]);
    assert!(after(90) > 0.0099, "still open 90 ms after the loud tone ends: {}", after(90));
    assert!((0.0005..0.008).contains(&after(120)), "shutting 20 ms after that: {}", after(120));
    assert!(after(250) < 0.0001, "and shut in the end: {}", after(250));
}

#[test]
fn the_attack_of_a_gate_is_how_quickly_it_opens() {
    let input = long_tone(440.0, 0.5);
    let opening = |attack: f32| {
        let out = Play { input: &input, ..gate_at_20_down() }.set(gate::ATTACK, attack).run(table::<Gate>(), 48_000).0;
        (peak(&out[..480]), peak(&out[24_000..]))
    };
    let (at_first, in_the_end) = opening(0.1);
    assert!(at_first > 0.49 && in_the_end > 0.49, "open within the first wave");
    let (at_first, in_the_end) = opening(100.0);
    assert!(at_first < 0.2 && in_the_end > 0.49, "{at_first}, {in_the_end}");
}

#[test]
fn the_range_of_a_gate_is_how_far_it_turns_the_sound_down_when_it_is_shut() {
    let input = long_tone(440.0, 0.01);
    let shut = Play { input: &input, ..gate_at_20_down() }.set(gate::RANGE, -20.0);
    let out = shut.run(table::<Gate>(), 48_000).0;
    assert!((peak(&out[24_000..]) - 0.001).abs() < 0.00002, "20 dB down, and not gone: {}", peak(&out[24_000..]));
}

#[test]
fn a_gate_that_listens_to_its_key_input_opens_for_that_sound_and_not_for_its_own() {
    let (input, mut key) = (long_tone(440.0, 0.5), long_tone(110.0, 0.5));
    key[..24_000].fill(0.0);
    let keyed = Play { input: &input, key: &key, ..gate_at_20_down() }.set(gate::LISTEN, 1.0);
    let out = keyed.run(table::<Gate>(), 48_000).0;
    assert_eq!(peak(&out[..24_000]), 0.0, "shut until the key sounds, loud as the sound itself is");
    assert!((peak(&out[28_800..]) - 0.5).abs() < 0.001, "then the sound comes through, and not the key");
    assert!((219..=220).contains(&cycles(&out[24_000..])), "440 Hz for half a second");

    let its_own = Play { input: &input, key: &key, ..gate_at_20_down() };
    assert!(peak(&its_own.run(table::<Gate>(), 48_000).0[4800..24_000]) > 0.49, "listening to itself, it is open");
}

// ---- Mixer and splitter

/// What leaves each output of a module, on the left, when each of its inputs is given a
/// sound that stays at one level.
fn through(table: &'static ModuleTable, params: &[f32], levels: &[f32]) -> Vec<f32> {
    let mut module = Instance::new(table, RATE, CHUNK).unwrap();
    let sounds: Vec<Vec<f32>> = levels.iter().map(|level| vec![*level; 2 * CHUNK]).collect();
    let mut outputs = vec![vec![0.0; 2 * CHUNK]; table.descriptor.outputs.as_slice().len()];
    let inputs: Vec<*const f32> = sounds.iter().map(|sound| sound.as_ptr()).collect();
    let to: Vec<*mut f32> = outputs.iter_mut().map(|output| output.as_mut_ptr()).collect();
    let chunk = RawProcess {
        frames: CHUNK as u32,
        n_events: 0,
        inputs: inputs.as_ptr(),
        outputs: to.as_ptr(),
        events: std::ptr::null(),
        params: params.as_ptr(),
        samples: std::ptr::null(),
        loops: std::ptr::null(),
        slices: std::ptr::null(),
        meters: std::ptr::null_mut(),
        zones: std::ptr::null(),
        sent: std::ptr::null_mut(),
        text: std::ptr::null(),
        sound_in: std::ptr::null(),
        late: 0,
        asked: std::ptr::null_mut(),
        song: std::ptr::null(),
        voice: std::ptr::null(),
        scale: std::ptr::null(),
        pieces: std::ptr::null(),
        behind: 0,
        linked: 0,
    };
    assert!(module.process(&chunk));
    outputs.iter().map(|output| output[CHUNK - 1]).collect()
}

#[test]
fn the_mixer_adds_its_four_inputs_together() {
    let out = through(table::<Mixer>(), &defaults(table::<Mixer>()), &[0.1, 0.2, 0.3, 0.0]);
    assert!((out[0] - 0.6).abs() < 1e-6, "{out:?}");
}

#[test]
fn each_input_of_the_mixer_has_a_level_and_the_mix_has_a_volume() {
    let mut params = defaults(table::<Mixer>());
    // The second input 20 dB down, which is a tenth, and the third all the way down.
    (params[mixer::VOLUME_1 + 1], params[mixer::VOLUME_1 + 2]) = (-20.0, -60.0);
    let out = through(table::<Mixer>(), &params, &[0.1, 0.2, 0.3, 0.0]);
    assert!((out[0] - 0.12).abs() < 1e-6, "0.1 and a tenth of 0.2, and none of the third: {out:?}");

    params[mixer::VOLUME] = -20.0;
    let out = through(table::<Mixer>(), &params, &[0.1, 0.2, 0.3, 0.0]);
    assert!((out[0] - 0.012).abs() < 1e-6, "{out:?}");
}

#[test]
fn the_matrix_sends_each_input_to_each_output_at_the_level_of_its_square() {
    // A square for each output in a row for each input. At first each goes to output A.
    let square = |input: usize, output: usize| input * 4 + output;
    let mut params = defaults(table::<Matrix>());
    let sounds = [0.5, 0.25, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
    assert_eq!(through(table::<Matrix>(), &params, &sounds), [0.75, 0.0, 0.0, 0.0]);

    params[square(0, 0)] = 0.0;
    params[square(0, 2)] = 100.0;
    params[square(1, 2)] = 50.0;
    params[square(1, 3)] = 100.0;
    assert_eq!(through(table::<Matrix>(), &params, &sounds), [0.25, 0.0, 0.625, 0.25]);
}

#[test]
fn a_square_of_the_matrix_that_is_switched_fades_for_ten_milliseconds() {
    let sound = [0.5; 4800];
    let mut play = Play::new(table::<Matrix>()).set(matrix::LEVEL, 0.0).turn(1600, matrix::LEVEL, 100.0);
    play.input = &sound;
    let heard = play.run(table::<Matrix>(), 4800).0;
    let step = heard.windows(2).map(|pair| (pair[1] - pair[0]).abs()).fold(0.0, f32::max);
    assert!(step < 0.005, "no step is heard: {step}");
    assert_eq!(heard[1500], 0.0);
    assert!(heard[1600 + 480] > 0.49, "it is there after ten milliseconds: {}", heard[1600 + 480]);
}

#[test]
fn the_splitter_puts_its_sound_out_four_times_each_at_its_own_level() {
    let mut params = defaults(table::<Splitter>());
    let out = through(table::<Splitter>(), &params, &[0.5]);
    assert_eq!(out, [0.5; 4]);

    (params[splitter::VOLUME_1 + 1], params[splitter::VOLUME_1 + 3]) = (-20.0, -60.0);
    let out = through(table::<Splitter>(), &params, &[0.5]);
    assert!((out[1] - 0.05).abs() < 1e-6 && out[3] == 0.0, "{out:?}");
    assert_eq!((out[0], out[2]), (0.5, 0.5), "the others are as they were");
}

// ---- Beat slicer

/// A sound in four steps of a tenth of a second, each a tenth of full level louder than the
/// one before.
fn stairs() -> Vec<f32> {
    (1..=4).flat_map(|step| vec![0.1 * step as f32; 4800]).collect()
}

/// A slicer at full volume, with a sample that is cut every tenth of a second.
fn slicer_of(sample: &[f32]) -> Play<'static> {
    let play = Play::new(table::<Slicer>()).set(slicer::VOLUME, 0.0);
    Play { samples: vec![slot(sample, 1, RATE)], slices: vec![4800, 9600, 14_400], ..play }
}

/// The note that plays a slice: the first slice is on C-4, the note 60.
fn slice(number: i32) -> Event {
    on(59 + number)
}

/// An effect command of the pattern editor for the note that plays a slice.
fn effect(number: i32, command: char, value: u8) -> Event {
    event(NOTE_EFFECT, 59 + number as u32, command as i32, value as f32)
}

#[test]
fn each_note_from_the_first_note_up_plays_one_slice_to_its_end() {
    let stairs = stairs();
    let out = slicer_of(&stairs).at(0, slice(3)).run(table::<Slicer>(), 9600).0;
    assert!((out[2400] - 0.3).abs() < 1e-6, "the third slice is three tenths loud: {}", out[2400]);
    assert_eq!(peak(&out[4800..]), 0.0, "and it plays no further than its end");

    // A note above the last slice, or below the first, plays nothing.
    for note in [slice(5), slice(0)] {
        assert_eq!(peak(&slicer_of(&stairs).at(0, note).run(table::<Slicer>(), 4800).0), 0.0);
    }
    // Another first note moves every slice.
    let from_c3 = slicer_of(&stairs).set(slicer::FIRST_NOTE, 48.0).at(0, on(49));
    assert!((from_c3.run(table::<Slicer>(), 4800).0[2400] - 0.2).abs() < 1e-6);
}

#[test]
fn a_slice_fades_in_and_out_so_that_it_does_not_click() {
    let stairs = stairs();
    let out = slicer_of(&stairs).at(0, slice(4)).run(table::<Slicer>(), 4800).0;
    assert!(out[0].abs() < 0.02 && out[4799].abs() < 0.02, "{} and {}", out[0], out[4799]);
    let steps = out.windows(2).map(|pair| (pair[1] - pair[0]).abs());
    assert!(steps.fold(0.0, f32::max) < 0.02, "no step of the wave is more than a twentieth of its level");
}

#[test]
fn the_pitch_of_the_slicer_plays_every_slice_faster_or_slower() {
    let stairs = stairs();
    let out = slicer_of(&stairs).set(slicer::PITCH, 12.0).at(0, slice(1)).run(table::<Slicer>(), 4800).0;
    assert!((out[1200] - 0.1).abs() < 1e-6);
    assert_eq!(peak(&out[2400..]), 0.0, "an octave up, the slice is over in half the time");
}

#[test]
fn a_new_slice_cuts_the_one_that_is_sounding_unless_cut_is_off() {
    let stairs = stairs();
    let two = |cut: f32| {
        let play = slicer_of(&stairs).set(slicer::CUT, cut).at(0, slice(1)).at(2400, slice(2));
        play.run(table::<Slicer>(), 4800).0[3600]
    };
    assert!((two(1.0) - 0.2).abs() < 1e-6, "only the second slice: {}", two(1.0));
    assert!((two(0.0) - 0.3).abs() < 1e-6, "the two ring over each other: {}", two(0.0));
}

#[test]
fn a_slice_plays_to_its_end_as_one_shot_and_stops_with_its_key_while_held() {
    let stairs = stairs();
    let let_go = |play: f32| {
        let play = slicer_of(&stairs).set(slicer::PLAY, play).at(0, slice(1)).at(1200, off(60));
        play.run(table::<Slicer>(), 4800).0[2400]
    };
    assert!((let_go(slicer::ONE_SHOT) - 0.1).abs() < 1e-6);
    assert_eq!(let_go(slicer::WHILE_HELD), 0.0);
}

#[test]
fn with_play_on_a_slice_plays_past_its_marker_until_a_new_note_or_the_end_of_the_sample() {
    let stairs = stairs();
    let plays_on = || slicer_of(&stairs).set(slicer::PLAY_ON, 1.0);
    // The second slice, and after it the third and the fourth.
    let out = plays_on().at(0, slice(2)).run(table::<Slicer>(), 19_200).0;
    for (tenth, level) in [(0, 0.2), (1, 0.3), (2, 0.4)] {
        assert!((out[tenth * 4800 + 2400] - level).abs() < 1e-6, "{tenth}: {}", out[tenth * 4800 + 2400]);
    }
    assert!((out[4790] - 0.2).abs() < 1e-6, "it does not fade out at the marker: {}", out[4790]);
    assert_eq!(peak(&out[14_400..]), 0.0, "it stops at the end of the sample");

    // A new note stops it, and plays on from its own slice.
    let out = plays_on().at(0, slice(1)).at(7200, slice(4)).run(table::<Slicer>(), 14_400).0;
    assert!((out[6000] - 0.2).abs() < 1e-6, "the first slice has played on into the second");
    assert!((out[9600] - 0.4).abs() < 1e-6, "the fourth slice, from its note");
    assert_eq!(peak(&out[12_000..]), 0.0);

    // While held, the key stops it.
    let held = plays_on().set(slicer::PLAY, slicer::WHILE_HELD).at(0, slice(1)).at(7200, off(60));
    let out = held.run(table::<Slicer>(), 9600).0;
    assert!((out[6000] - 0.2).abs() < 1e-6);
    assert_eq!(peak(&out[7400..]), 0.0);

    // Backwards, it plays on to the start of the sample.
    let back = plays_on().at(0, effect(3, slicer::REVERSE, 0)).at(0, slice(3));
    let out = back.run(table::<Slicer>(), 19_200).0;
    assert!((out[2400] - 0.3).abs() < 1e-6 && (out[7200] - 0.2).abs() < 1e-6 && (out[12_000] - 0.1).abs() < 1e-6);
    assert_eq!(peak(&out[14_400..]), 0.0);

    // With a repeat, the slice plays its times over, and the last time it plays on.
    let twice = plays_on().at(0, effect(1, slicer::REPEAT, 2)).at(0, slice(1));
    let out = twice.run(table::<Slicer>(), 19_200).0;
    assert!((out[2400] - 0.1).abs() < 1e-6 && (out[7200] - 0.1).abs() < 1e-6, "twice");
    assert!((out[12_000] - 0.2).abs() < 1e-6, "and on into the second slice");
}

/// A sample of two slices, each rising evenly from nothing to full level.
fn two_ramps() -> Vec<f32> {
    (0..9600).map(|frame| (frame % 4800) as f32 / 4800.0).collect()
}

#[test]
fn the_reverse_effect_plays_a_slice_backwards() {
    let ramps = two_ramps();
    let forwards = slicer_of(&ramps).at(0, slice(2)).run(table::<Slicer>(), 4800).0;
    assert!(forwards[480] < 0.11 && forwards[4320] > 0.89);
    let backwards = slicer_of(&ramps).at(0, effect(2, slicer::REVERSE, 0)).at(0, slice(2));
    let backwards = backwards.run(table::<Slicer>(), 9600).0;
    assert!(backwards[480] > 0.89 && backwards[4320] < 0.11, "{} then {}", backwards[480], backwards[4320]);
    assert_eq!(peak(&backwards[4800..]), 0.0, "and stops where the slice starts");
}

#[test]
fn the_offset_effect_starts_a_slice_part_of_the_way_in() {
    let ramps = two_ramps();
    // 80 in hexadecimal is half of the 256 parts of a slice.
    let half = slicer_of(&ramps).at(0, effect(1, slicer::OFFSET, 0x80)).at(0, slice(1));
    let out = half.run(table::<Slicer>(), 4800).0;
    assert!((out[240] - 0.55).abs() < 0.001, "{}", out[240]);
    assert_eq!(peak(&out[2400..]), 0.0, "the half that is left is over in half the time");
}

#[test]
fn the_repeat_effect_plays_a_slice_so_many_times_over_and_then_stops() {
    let stairs = stairs();
    let thrice = slicer_of(&stairs).at(0, effect(1, slicer::REPEAT, 3)).at(0, slice(1));
    let out = thrice.run(table::<Slicer>(), 19_200).0;
    for time in 0..3 {
        assert!((out[time * 4800 + 2400] - 0.1).abs() < 1e-6, "time {}", time + 1);
    }
    assert_eq!(peak(&out[14_400..]), 0.0);

    // The effect is for the note of its own row only.
    let then_once = slicer_of(&stairs).at(0, effect(1, slicer::REPEAT, 3)).at(0, slice(1)).at(100, slice(1));
    assert_eq!(peak(&then_once.run(table::<Slicer>(), 9600).0[4900..]), 0.0);
}

/// How many frames a sound lasts: to its last frame that is not silent.
fn lasts(sound: &[f32]) -> usize {
    sound.iter().rposition(|x| *x != 0.0).map_or(0, |last| last + 1)
}

/// The pitch of a tone, from how often it rises through zero. It is right to a wave in the
/// time that is looked at: to 20 Hz in a twentieth of a second.
fn is_at(sound: &[f32], hz: f32) -> bool {
    let a_wave = RATE as f32 / sound.len() as f32;
    (cycles(sound) as f32 * a_wave - hz).abs() <= a_wave
}

#[test]
fn the_slot_setting_says_which_sample_the_notes_play() {
    let (stairs, other) = (stairs(), vec![0.5; 4800]);
    let two = || Play { samples: vec![slot(&stairs, 1, RATE), slot(&other, 1, RATE)], ..slicer_of(&stairs) };
    assert!((two().at(0, slice(2)).run(table::<Slicer>(), 4800).0[2400] - 0.2).abs() < 1e-6);
    let second = two().set(slicer::SLOT, 1.0).at(0, slice(1));
    assert!((second.run(table::<Slicer>(), 4800).0[2400] - 0.5).abs() < 1e-6);
    // A slot with nothing in it plays nothing.
    assert_eq!(peak(&two().set(slicer::SLOT, 2.0).at(0, slice(1)).run(table::<Slicer>(), 4800).0), 0.0);
}

#[test]
fn a_sample_with_no_slice_markers_is_played_higher_or_lower_by_the_note() {
    // The sample in the second slot has no markers: it is one slice. The first note, C-4,
    // plays it as it was recorded: a fifth of a second of 440 Hz.
    let (stairs, a440) = (stairs(), tone(440.0, 0.5));
    let play = |note| {
        let both = Play { samples: vec![slot(&stairs, 1, RATE), slot(&a440, 1, RATE)], ..slicer_of(&stairs) };
        both.set(slicer::SLOT, 1.0).at(0, on(note)).run(table::<Slicer>(), 24_000).0
    };
    let (as_recorded, octave_up, octave_down) = (play(60), play(72), play(48));
    assert!(is_at(&as_recorded[..2400], 440.0) && lasts(&as_recorded) == 9600);
    assert!(is_at(&octave_up[..2400], 880.0) && lasts(&octave_up) == 4800, "an octave up, in half the time");
    assert!(is_at(&octave_down[..2400], 220.0) && lasts(&octave_down) == 19_200, "an octave down");

    // It has no tempo that could be kept to.
    let both = Play { samples: vec![slot(&stairs, 1, RATE), slot(&a440, 1, RATE)], tempo: 75.0, ..slicer_of(&stairs) };
    let synced = both.set(slicer::SLOT, 1.0).set(slicer::SYNC, 1.0).set(slicer::QUANTIZE, 1.0).at(0, on(60));
    assert_eq!(lasts(&synced.run(table::<Slicer>(), 24_000).0), 9600);
}

#[test]
fn in_sync_with_the_tempo_a_slice_lasts_as_many_beats_of_the_song_as_it_has_of_the_loop() {
    // The loop is 0.4 seconds long. That is taken as one beat: 150 beats a minute.
    let stairs = stairs();
    let at_tempo = |tempo: f64| {
        let play = Play { tempo, ..slicer_of(&stairs).set(slicer::SYNC, 1.0) };
        play.at(0, slice(2)).run(table::<Slicer>(), 19_200).0
    };
    assert_eq!(lasts(&at_tempo(150.0)), 4800, "at its own tempo it is as long as it was recorded");
    assert_eq!(lasts(&at_tempo(75.0)), 9600, "at half the tempo it is twice as long");
    assert_eq!(lasts(&at_tempo(300.0)), 2400, "and at twice the tempo half as long");
    assert!((at_tempo(75.0)[7200] - 0.2).abs() < 1e-6);

    // Off, the tempo of the song does nothing.
    let free = Play { tempo: 75.0, ..slicer_of(&stairs) }.at(0, slice(2));
    assert_eq!(lasts(&free.run(table::<Slicer>(), 19_200).0), 4800);
}

#[test]
fn a_change_of_the_tempo_is_heard_in_a_slice_that_is_sounding() {
    // Half of the slice at half its tempo takes 4800 frames. The other half at twice its
    // tempo takes 1200.
    let stairs = stairs();
    let play = Play { tempo: 75.0, tempo_from: Some((4800, 300.0)), ..slicer_of(&stairs).set(slicer::SYNC, 1.0) };
    assert_eq!(lasts(&play.at(0, slice(2)).run(table::<Slicer>(), 19_200).0), 6000);
}

#[test]
fn the_beats_setting_says_what_the_tempo_of_the_loop_is() {
    // Two beats in 0.4 seconds are 300 beats a minute, so 150 is half of its tempo.
    let stairs = stairs();
    let play = Play { tempo: 150.0, ..slicer_of(&stairs).set(slicer::SYNC, 1.0).set(slicer::BEATS, 2.0) };
    assert_eq!(lasts(&play.at(0, slice(2)).run(table::<Slicer>(), 19_200).0), 9600);
}

#[test]
fn in_sync_with_the_tempo_the_slice_effects_and_play_on_keep_to_the_tempo_too() {
    let (stairs, ramps) = (stairs(), two_ramps());
    let half_tempo = |sample| Play { tempo: 75.0, ..slicer_of(sample).set(slicer::SYNC, 1.0) };
    let twice = half_tempo(&stairs).at(0, effect(1, slicer::REPEAT, 2)).at(0, slice(1));
    let out = twice.run(table::<Slicer>(), 28_800).0;
    assert!((out[4800] - 0.1).abs() < 1e-6 && (out[14_400] - 0.1).abs() < 1e-6);
    assert_eq!(lasts(&out), 19_200, "twice, and each time twice as long");

    let on_through = half_tempo(&stairs).set(slicer::PLAY_ON, 1.0).at(0, slice(2));
    let out = on_through.run(table::<Slicer>(), 38_400).0;
    assert!((out[4800] - 0.2).abs() < 1e-6 && (out[14_400] - 0.3).abs() < 1e-6 && (out[24_000] - 0.4).abs() < 1e-6);
    assert_eq!(lasts(&out), 28_800, "the three slices to the end of the loop");

    // The two ramps are a loop of half a beat at 150 beats a minute.
    let backwards = half_tempo(&ramps).at(0, effect(2, slicer::REVERSE, 0)).at(0, slice(2));
    let out = backwards.run(table::<Slicer>(), 19_200).0;
    assert!(out[960] > 0.89 && out[8640] < 0.11, "{} then {}", out[960], out[8640]);
    assert_eq!(lasts(&out), 9600);

    let half_way = half_tempo(&ramps).at(0, effect(1, slicer::OFFSET, 0x80)).at(0, slice(1));
    let out = half_way.run(table::<Slicer>(), 19_200).0;
    assert!((out[480] - 0.55).abs() < 0.001, "{}", out[480]);
    assert_eq!(lasts(&out), 4800);
}

#[test]
fn preserve_pitch_says_whether_a_slice_in_sync_is_stretched_or_played_slower() {
    // A loop of one beat at 150 beats a minute that is a tone of 440 Hz, at half its tempo.
    let a440 = tone_for(0.4, 440.0, 0.5);
    let half_tempo = |preserve: f32| {
        let play = Play { tempo: 75.0, ..slicer_of(&a440).set(slicer::SYNC, 1.0) };
        play.set(slicer::PRESERVE_PITCH, preserve).at(0, slice(2)).run(table::<Slicer>(), 19_200).0
    };
    let (slower, stretched) = (half_tempo(0.0), half_tempo(1.0));
    assert!(is_at(&slower[..9600], 220.0) && lasts(&slower) == 9600, "slower is an octave lower");
    assert!(is_at(&stretched[..9600], 440.0), "{} waves", cycles(&stretched[..9600]));
    assert!((9500..=9600).contains(&lasts(&stretched)), "it lasts as long: {}", lasts(&stretched));
    let steady = stretched[960..9120].chunks(480).map(peak);
    assert!(steady.clone().all(|level| (0.4..0.55).contains(&level)), "{:?}", steady.collect::<Vec<_>>());
    // Where its grains join there is no click: no step from one frame to the next is much
    // bigger than the biggest of the tone itself, which is 0.029.
    let biggest = stretched[..9500].windows(2).map(|pair| (pair[1] - pair[0]).abs()).fold(0.0, f32::max);
    assert!(biggest < 0.04, "{biggest}");
}

#[test]
fn with_preserve_pitch_the_pitch_setting_does_not_change_how_long_a_slice_in_sync_lasts() {
    // A fifth up: 440 Hz are 660 Hz, in two thirds of the time.
    let a440 = tone_for(0.4, 440.0, 0.5);
    let a_fifth_up = |preserve: f32| {
        let play = Play { tempo: 150.0, ..slicer_of(&a440).set(slicer::SYNC, 1.0).set(slicer::PITCH, 7.0) };
        play.set(slicer::PRESERVE_PITCH, preserve).at(0, slice(2)).run(table::<Slicer>(), 19_200).0
    };
    let (faster, stretched) = (a_fifth_up(0.0), a_fifth_up(1.0));
    assert!(is_at(&faster[..2400], 660.0) && (3203..=3205).contains(&lasts(&faster)), "higher and so faster");
    assert!(is_at(&stretched[..4800], 660.0), "{} waves", cycles(&stretched[..4800]));
    assert!((4700..=4800).contains(&lasts(&stretched)), "{}", lasts(&stretched));
}

/// A drum loop of four hits, a tenth of a second from one to the next: a loud click of two
/// milliseconds, and after it a quiet low tone that rings to the next hit.
fn four_hits() -> Vec<f32> {
    let tau = std::f32::consts::TAU;
    let hit = |frame: usize| match frame < 96 {
        true => 0.9 * (tau * 4000.0 * frame as f32 / RATE as f32).sin(),
        false => 0.1 * (tau * 330.0 * frame as f32 / RATE as f32).sin(),
    };
    (0..19_200).map(|frame| hit(frame % 4800)).collect()
}

#[test]
fn stretched_each_hit_of_a_drum_loop_is_heard_once_and_in_its_place() {
    // At half the tempo of the loop, a hit comes every fifth of a second: every 9600 frames.
    let hits = four_hits();
    let play = Play { tempo: 75.0, ..slicer_of(&hits).set(slicer::SYNC, 1.0).set(slicer::PRESERVE_PITCH, 1.0) };
    let out = play.set(slicer::PLAY_ON, 1.0).at(0, slice(1)).run(table::<Slicer>(), 38_400).0;
    for hit in 0..4 {
        assert!(peak(&out[hit * 9600..hit * 9600 + 96]) > 0.8, "hit {}", hit + 1);
    }
    let loud: Vec<usize> = (0..out.len()).filter(|frame| out[*frame].abs() > 0.3).collect();
    assert!(loud.iter().all(|frame| frame % 9600 < 96), "a click is nowhere else: {loud:?}");
    // What rings after a hit is made longer: there is no silence before the next hit.
    let rings = out[960..9120].chunks(480).map(peak);
    assert!(rings.clone().all(|level| level > 0.04), "{:?}", rings.collect::<Vec<_>>());
}

#[test]
fn stretched_a_slice_that_must_be_shorter_plays_as_it_is_and_is_cut_off() {
    let a440 = tone_for(0.4, 440.0, 0.5);
    let play = Play { tempo: 300.0, ..slicer_of(&a440).set(slicer::SYNC, 1.0).set(slicer::PRESERVE_PITCH, 1.0) };
    let out = play.at(0, slice(2)).run(table::<Slicer>(), 19_200).0;
    assert!(is_at(&out[..2400], 440.0) && lasts(&out) == 2400, "{} waves in {}", cycles(&out[..2400]), lasts(&out));
}

#[test]
fn stretched_a_slice_that_is_no_more_than_its_hit_plays_once_and_leaves_silence() {
    // The first slice is 40 milliseconds long. At half the tempo it has 80 to fill.
    let stairs = stairs();
    let play = Play { tempo: 75.0, slices: vec![1920, 9600, 14_400], ..slicer_of(&stairs) };
    let play = play.set(slicer::SYNC, 1.0).set(slicer::PRESERVE_PITCH, 1.0).at(0, slice(1));
    let out = play.run(table::<Slicer>(), 9600).0;
    assert!((out[960] - 0.1).abs() < 1e-6, "{}", out[960]);
    assert_eq!(peak(&out[1920..]), 0.0);
}

/// A loop of 0.4 seconds that is a tone of 440 Hz.
fn a440_loop() -> Vec<f32> {
    tone_for(0.4, 440.0, 0.5)
}

/// A slicer that plays the second slice of a loop, with the "speed" setting at one of its
/// positions. A slice is 4800 frames long.
fn second_slice_at(sample: &[f32], speed: f32) -> Play<'static> {
    slicer_of(sample).set(slicer::SPEED, speed).at(0, slice(2))
}

#[test]
fn by_tape_the_speed_setting_plays_a_slice_at_half_or_at_double_its_speed_and_so_lower_or_higher() {
    let a440 = a440_loop();
    let play = |speed: f32| second_slice_at(&a440, speed).run(table::<Slicer>(), 19_200).0;
    let (normal, half, double) = (play(slicer::NORMAL), play(slicer::HALF_TAPE), play(slicer::DOUBLE_TAPE));
    assert!(is_at(&normal[..2400], 440.0) && lasts(&normal) == 4800);
    assert!(is_at(&half[..2400], 220.0) && lasts(&half) == 9600, "twice as long, and an octave lower");
    assert!(is_at(&double[..2400], 880.0) && lasts(&double) == 2400, "half as long, and an octave higher");
    // A turn of the setting is heard in a slice that is sounding: 1920 frames of the slice
    // at its own speed, and the other 2880 at half that speed, which takes 5760.
    let turned = second_slice_at(&a440, slicer::NORMAL).turn(1920, slicer::SPEED, slicer::HALF_TAPE);
    let turned = turned.run(table::<Slicer>(), 19_200).0;
    assert!(is_at(&turned[..1920], 440.0) && is_at(&turned[1920..4800], 220.0) && lasts(&turned) == 7680);
}

#[test]
fn by_stretch_the_speed_setting_makes_a_slice_longer_or_shorter_and_keeps_its_pitch() {
    let a440 = a440_loop();
    let play = |speed: f32| second_slice_at(&a440, speed).run(table::<Slicer>(), 19_200).0;
    let (half, double) = (play(slicer::HALF_STRETCH), play(slicer::DOUBLE_STRETCH));
    assert!(is_at(&half[..9600], 440.0), "{} waves", cycles(&half[..9600]));
    assert!((9500..=9600).contains(&lasts(&half)), "twice as long: {}", lasts(&half));
    let steady = half[960..9120].chunks(480).map(peak);
    assert!(steady.clone().all(|level| (0.4..0.55).contains(&level)), "{:?}", steady.collect::<Vec<_>>());
    // At double the speed a slice of a loop makes room for the next: it plays as it is, and is cut off.
    assert!(is_at(&double[..2400], 440.0) && lasts(&double) == 2400, "half as long: {}", lasts(&double));
}

#[test]
fn at_half_speed_by_stretch_each_hit_of_a_drum_loop_is_heard_once_and_twice_as_far_from_the_last() {
    let hits = four_hits();
    let play = slicer_of(&hits).set(slicer::SPEED, slicer::HALF_STRETCH).set(slicer::PLAY_ON, 1.0);
    let out = play.at(0, slice(1)).run(table::<Slicer>(), 38_400).0;
    for hit in 0..4 {
        assert!(peak(&out[hit * 9600..hit * 9600 + 96]) > 0.8, "hit {}", hit + 1);
    }
    let loud: Vec<usize> = (0..out.len()).filter(|frame| out[*frame].abs() > 0.3).collect();
    assert!(loud.iter().all(|frame| frame % 9600 < 96), "a click is nowhere else: {loud:?}");
    let rings = out[960..9120].chunks(480).map(peak);
    assert!(
        rings.clone().all(|level| level > 0.04),
        "what rings after a hit fills the time: {:?}",
        rings.collect::<Vec<_>>()
    );
}

#[test]
fn by_stretch_a_sample_with_no_markers_is_made_longer_or_shorter_as_a_whole_at_the_pitch_of_its_note() {
    // A fifth of a second: a tenth at 440 Hz, and then a tenth at 880 Hz.
    let two_tones: Vec<f32> = [tone_for(0.1, 440.0, 0.5), tone_for(0.1, 880.0, 0.5)].concat();
    let play = |speed: f32, note: i32| {
        let whole = Play { slices: vec![], ..slicer_of(&two_tones) };
        whole.set(slicer::SPEED, speed).at(0, on(note)).run(table::<Slicer>(), 38_400).0
    };
    let half = play(slicer::HALF_STRETCH, 60);
    assert!((19_000..=19_200).contains(&lasts(&half)), "twice as long: {}", lasts(&half));
    assert!(is_at(&half[1200..6000], 440.0) && is_at(&half[12_000..18_000], 880.0), "each tone at its own pitch");
    // It has no next slice to make room for, so at double the speed all of it is heard.
    let double = play(slicer::DOUBLE_STRETCH, 60);
    assert!((4700..=4800).contains(&lasts(&double)), "half as long: {}", lasts(&double));
    assert!(is_at(&double[240..1440], 440.0) && is_at(&double[3360..4560], 880.0), "the second tone is heard too");
    // The note an octave up plays it an octave higher and in half the time, and from there it is stretched.
    let octave_up = play(slicer::HALF_STRETCH, 72);
    assert!((9400..=9600).contains(&lasts(&octave_up)), "{}", lasts(&octave_up));
    let (first_tone, as_recorded) = (level_at(&octave_up[600..2400], 880.0), level_at(&octave_up[600..2400], 440.0));
    assert!(first_tone > 0.3 && as_recorded < 0.05, "the first tone is at 880 Hz: {first_tone} and {as_recorded}");
}

#[test]
fn the_speed_setting_is_on_top_of_what_sync_to_tempo_does() {
    // The loop is one beat at 150 beats a minute, and the song has half that tempo. In sync
    // a slice is twice as long and, with "preserve pitch" off, an octave lower.
    let a440 = a440_loop();
    let play = |speed: f32| {
        let synced = Play { tempo: 75.0, ..second_slice_at(&a440, speed).set(slicer::SYNC, 1.0) };
        synced.run(table::<Slicer>(), 38_400).0
    };
    let (normal, half, double) = (play(slicer::NORMAL), play(slicer::HALF_TAPE), play(slicer::DOUBLE_TAPE));
    assert!(is_at(&normal[..4800], 220.0) && lasts(&normal) == 9600);
    assert!(is_at(&half[..4800], 110.0) && lasts(&half) == 19_200, "another octave down");
    assert!(is_at(&double[..4800], 440.0) && lasts(&double) == 4800, "back to what was recorded");
    // By stretch the slice keeps the pitch that the tempo gave it.
    let stretched = play(slicer::HALF_STRETCH);
    assert!(is_at(&stretched[..9600], 220.0), "{} waves", cycles(&stretched[..9600]));
    assert!((19_000..=19_200).contains(&lasts(&stretched)), "{}", lasts(&stretched));
}

/// A loop of one beat with markers that are not on the sixteenths: the first is 300 frames
/// early, and the last 600 frames late. Each slice is a tenth of full level louder.
fn uneven_stairs() -> (Vec<f32>, Vec<u32>) {
    let cuts = vec![4500, 9600, 15_000];
    let level = |frame: u32| 0.1 * (1 + cuts.iter().filter(|cut| **cut <= frame).count()) as f32;
    ((0..19_200).map(level).collect(), cuts)
}

#[test]
fn quantize_makes_each_slice_last_a_whole_number_of_places_of_the_grid() {
    let (stairs, cuts) = uneven_stairs();
    let uneven = || Play { slices: cuts.clone(), ..slicer_of(&stairs) }.set(slicer::PLAY_ON, 1.0);
    // As recorded, the second slice has begun 300 frames before the second sixteenth.
    let out = uneven().at(0, slice(1)).run(table::<Slicer>(), 19_200).0;
    assert!((out[4700] - 0.2).abs() < 1e-6);

    // Quantized, each marker is heard on its sixteenth: 4800 frames from one to the next.
    let out = uneven().set(slicer::QUANTIZE, 1.0).at(0, slice(1)).run(table::<Slicer>(), 24_000).0;
    for (marker, before) in [(4800, 0.1), (9600, 0.2), (14_400, 0.3)] {
        let (early, late) = (out[marker - 100], out[marker + 100]);
        assert!((early - before).abs() < 1e-3 && (late - before - 0.1).abs() < 1e-3, "at {marker}: {early}, {late}");
    }
    assert_eq!(lasts(&out), 19_200);

    // A slice that is played alone is as long as its places of the grid.
    let third = uneven().set(slicer::PLAY_ON, 0.0).set(slicer::QUANTIZE, 1.0).at(0, slice(3));
    assert_eq!(lasts(&third.run(table::<Slicer>(), 19_200).0), 4800, "5400 frames are played in 4800");
}

#[test]
fn the_quantize_grid_says_where_the_markers_can_fall() {
    // The first marker is at 3500 frames. The nearest sixteenth is at 4800, and the nearest
    // thirty-second at 2400.
    let stairs = stairs();
    let first_slice = |grid: f32| {
        let play = Play { slices: vec![3500, 9600, 14_400], ..slicer_of(&stairs) };
        lasts(&play.set(slicer::QUANTIZE, 1.0).set(slicer::GRID, grid).at(0, slice(1)).run(table::<Slicer>(), 19_200).0)
    };
    assert!((4799..=4801).contains(&first_slice(2.0)) && (2399..=2401).contains(&first_slice(3.0)));
    // Two markers that fall on the same place still leave the slice between them one place.
    assert_eq!(first_slice(0.0), 19_200, "on a grid of beats, the slice is a beat long");
}

#[test]
fn quantized_slices_keep_to_the_tempo_of_the_song_with_sync_and_keep_their_pitch_with_preserve_pitch() {
    let (stairs, cuts) = uneven_stairs();
    let quantized = || Play { slices: cuts.clone(), tempo: 75.0, ..slicer_of(&stairs) }.set(slicer::QUANTIZE, 1.0);
    let synced = quantized().set(slicer::SYNC, 1.0).at(0, slice(1));
    assert_eq!(lasts(&synced.run(table::<Slicer>(), 19_200).0), 9600, "a sixteenth at 75 beats a minute");

    // The first slice has 4500 frames for 4800: it is stretched. The third has 5400: it plays
    // as it is, and is cut off.
    let first = quantized().set(slicer::PRESERVE_PITCH, 1.0).at(0, slice(1)).run(table::<Slicer>(), 19_200).0;
    assert!((first[2400] - 0.1).abs() < 0.01 && (4700..=4800).contains(&lasts(&first)), "{}", lasts(&first));
    let third = quantized().set(slicer::PRESERVE_PITCH, 1.0).at(0, slice(3)).run(table::<Slicer>(), 19_200).0;
    assert!((third[2400] - 0.3).abs() < 1e-6 && lasts(&third) == 4800, "{}", lasts(&third));
}

// ---- What the tests of the newer effects measure with

/// How loud the part of a sound is that is a steady tone of `hz`.
fn level_at(sound: &[f32], hz: f32) -> f32 {
    let turn = |i: usize| std::f32::consts::TAU * hz * i as f32 / RATE as f32;
    let (mut sin, mut cos) = (0.0, 0.0);
    for (i, x) in sound.iter().enumerate() {
        sin += x * turn(i).sin();
        cos += x * turn(i).cos();
    }
    2.0 * (sin * sin + cos * cos).sqrt() / sound.len() as f32
}

/// Hiss: every frequency at once.
fn hiss(frames: usize) -> Vec<f32> {
    let mut seed = 1u32;
    let mut next = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as f32 / (1 << 23) as f32 - 1.0
    };
    (0..frames).map(|_| next()).collect()
}

fn loudness(sound: &[f32]) -> f32 {
    (sound.iter().map(|x| x * x).sum::<f32>() / sound.len() as f32).sqrt()
}

/// How fast a sound changes from frame to frame, against how loud it is.
fn brightness(sound: &[f32]) -> f32 {
    sound.windows(2).map(|w| (w[1] - w[0]).abs()).sum::<f32>() / sound.iter().map(|x| x.abs()).sum::<f32>()
}

/// The biggest step a sound takes from one frame to the next.
fn biggest_step(sound: &[f32]) -> f32 {
    sound.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max)
}

/// `seconds` of a pure tone.
fn tone_for(seconds: f32, hz: f32, level: f32) -> Vec<f32> {
    let frames = (seconds * RATE as f32) as usize;
    (0..frames).map(|i| level * (std::f32::consts::TAU * hz * i as f32 / RATE as f32).sin()).collect()
}

/// What is left of a sound when the part of it that is a steady tone of `hz` is counted
/// out: how loud each of the tones of `others` is, against that one.
fn against(sound: &[f32], hz: f32, others: &[f32]) -> Vec<f32> {
    others.iter().map(|other| level_at(sound, *other) / level_at(sound, hz)).collect()
}

// ---- The key input of the compressor

#[test]
fn a_compressor_that_listens_to_its_key_input_is_turned_down_by_that_sound_and_not_by_its_own() {
    let table = table::<Compressor>();
    // A bass that is under the threshold, and a kick drum at full level on the key input.
    let (bass, kick) = (tone(110.0, 0.05), tone(55.0, 1.0));
    let to_the_key = || Play { input: &bass, ..squeeze() }.set(compressor::LISTEN, 1.0);

    let ducked = Play { key: &kick, ..to_the_key() };
    let (left, _) = ducked.run(table, 9600);
    // The kick is 20 dB over the threshold. At 4 to 1 that turns the bass down by 15 dB.
    let down = 20.0 * (peak(&left[4800..]) / 0.05).log10();
    assert!((down + 15.0).abs() < 1.0, "the bass came out {down} dB down");
    assert!((ducked.meter.get() - 15.0).abs() < 1.0, "and the meter says so");

    let (left, _) = to_the_key().run(table, 9600);
    assert_eq!(left, bass, "with nothing at the key input, the bass is left alone");

    let (loud, quiet) = (tone(110.0, 1.0), tone(55.0, 0.01));
    let (left, _) = Play { input: &loud, key: &quiet, ..squeeze() }.set(compressor::LISTEN, 1.0).run(table, 9600);
    assert_eq!(left, loud, "and its own sound, however loud, does not turn it down");
}

// ---- The twelve bands of the equaliser

#[test]
fn the_equaliser_has_twelve_bands_in_the_order_of_their_frequencies() {
    let table = table::<Eq>();
    let (settings, bands) = (table.descriptor.params.as_slice(), table.parts.as_slice()[0].params.as_slice());
    let bands: Vec<&[u32]> = bands.chunks(3).collect();
    let names: Vec<&str> = bands.iter().map(|band| settings[band[0] as usize].name.as_str()).collect();
    // The bands are numbered from the left: the lows are the first and the highs the twelfth.
    let numbered: Vec<String> = (2..=11).map(|band| format!("band {band} gain")).collect();
    assert_eq!(names[0], "low gain");
    assert_eq!(names[1..11], numbered);
    assert_eq!(names[11], "high gain");

    let frequencies: Vec<f32> = bands.iter().map(|band| settings[band[1] as usize].default).collect();
    let from_low_to_high = [100.0, 160.0, 250.0, 400.0, 630.0, 1000.0, 1600.0, 2500.0, 3500.0, 5000.0, 6300.0, 8000.0];
    assert_eq!(frequencies, from_low_to_high, "where the bands of a new equaliser are");
    let bells = bands.iter().filter(|band| band[2] != part::NONE).count();
    assert_eq!(bells, 10, "the ten in the middle have a width");
    assert!(bands[0][2] == part::NONE && bands[11][2] == part::NONE, "the lows and the highs have none");
}

#[test]
fn the_six_bells_that_came_last_are_flat_until_they_are_turned() {
    let table = table::<Eq>();
    // The equaliser of an older project has the 17 settings that it had then, and the
    // start values of the settings that came later. Those leave the sound as it was.
    let later = &table.descriptor.params.as_slice()[17..];
    let gains: Vec<f32> = later.iter().filter(|s| s.unit.as_str() == "dB").map(|s| s.default).collect();
    assert_eq!(gains, [0.0; 6]);
    let sound = hiss(9600);
    let (out, _) = Play { input: &sound, ..Play::new(table) }.run(table, 9600);
    let changed = out.iter().zip(&sound).map(|(out, input)| (out - input).abs()).fold(0.0, f32::max);
    assert!(changed < 1e-4, "{changed}");
}

#[test]
fn every_bell_of_the_equaliser_lifts_its_own_part_of_the_sound() {
    let table = table::<Eq>();
    let settings = table.descriptor.params.as_slice();
    for band in table.parts.as_slice()[0].params.as_slice().chunks(3).filter(|band| band[2] != part::NONE) {
        let (gain, hz, name) = (band[0] as usize, settings[band[1] as usize].default, settings[band[0] as usize].name);
        // The bell at its own frequency, an octave wide, turned up by 9 dB.
        let bell = Play::new(table).set(gain, 9.0).set(band[2] as usize, 1.0);
        let (at, far) = (lifts(table, &bell, hz), lifts(table, &bell, if hz < 1000.0 { 8.0 * hz } else { hz / 8.0 }));
        assert!((at - 9.0).abs() < 0.3, "{}: {at} dB at {hz} Hz", name.as_str());
        assert!(far.abs() < 0.5, "{}: {far} dB three octaves away", name.as_str());
    }
}

#[test]
fn the_mid_and_the_presence_bells_lift_or_lower_their_own_parts_of_the_sound() {
    let table = table::<Eq>();
    let mid = Play::new(table).set(eq::BAND_6, 9.0).set(eq::BAND_6_FREQ, 1000.0).set(eq::BAND_6_WIDTH, 1.0);
    assert!((lifts(table, &mid, 1000.0) - 9.0).abs() < 0.2);
    assert!(lifts(table, &mid, 110.0).abs() < 0.5 && lifts(table, &mid, 9000.0).abs() < 0.5);

    let presence = Play::new(table).set(eq::BAND_10, -12.0).set(eq::BAND_10_FREQ, 5000.0).set(eq::BAND_10_WIDTH, 0.5);
    assert!((lifts(table, &presence, 5000.0) + 12.0).abs() < 0.2);
    let (below, above) = (lifts(table, &presence, 2000.0), lifts(table, &presence, 12_000.0));
    assert!(below.abs() < 0.6 && above.abs() < 0.6, "{below} {above}");
}

// ---- Fuzz

/// What a fuzz or an overdrive makes of a full-level tone of 7 kHz: how loud the tones at
/// 1 kHz and 13 kHz are against the tone itself. The sound has nothing of its own there:
/// those are where plain clipping folds its overtones back to (aliasing).
fn false_tones(table: &'static ModuleTable, play: Play) -> Vec<f32> {
    let input = tone_for(1.0, 7000.0, 1.0);
    let (left, _) = Play { input: &input, ..play }.run(table, 48_000);
    against(&left[4800..], 7000.0, &[1000.0, 13_000.0])
}

#[test]
fn plain_clipping_adds_false_tones_and_the_fuzz_and_the_overdrive_do_not() {
    let hard = Play::new(table::<Distortion>()).set(distortion::DRIVE, drive_of(30.0));
    let plain = false_tones(table::<Distortion>(), hard);
    assert!(plain.iter().all(|level| *level > 0.05), "the distortion folds overtones back: {plain:?}");

    let fuzz = false_tones(table::<Fuzz>(), Play::new(table::<Fuzz>()).set(fuzz::SUSTAIN, 1.0).set(fuzz::TONE, 1.0));
    assert!(fuzz.iter().all(|level| *level < 0.01), "the fuzz at its thickest: {fuzz:?}");

    let driven = Play::new(table::<Overdrive>()).set(overdrive::DRIVE, 1.0).set(overdrive::HIGH_CUT, 16_000.0);
    let overdrive = false_tones(table::<Overdrive>(), driven);
    assert!(overdrive.iter().all(|level| *level < 0.01), "the overdrive right up: {overdrive:?}");
}

#[test]
fn a_fuzz_holds_a_sound_up_as_it_dies_away() {
    let table = table::<Fuzz>();
    let out = |level: f32, sustain: f32| {
        let input = tone(220.0, level);
        loudness(&Play { input: &input, ..Play::new(table) }.set(fuzz::SUSTAIN, sustain).run(table, 9600).0[4800..])
    };
    let fell = |sustain: f32| 20.0 * (out(0.02, sustain) / out(1.0, sustain)).log10();
    // The quiet tone went in 34 dB under the loud one.
    assert!(fell(1.0) > -3.0, "with the sustain right up they come out all but as loud: {} dB", fell(1.0));
    assert!(fell(0.0) < -15.0, "with it right down the quiet one stays quiet: {} dB", fell(0.0));
}

#[test]
fn a_fuzz_makes_a_tone_all_but_square() {
    let table = table::<Fuzz>();
    let input = tone(220.0, 1.0);
    // With the tone right down only the low end is left: the square is easiest to see there.
    let (left, _) = Play { input: &input, ..Play::new(table) }.set(fuzz::TONE, 1.0).run(table, 9600);
    // A square wave has the overtones 3, 5 and 7 at a third, a fifth and a seventh.
    let overtones = against(&left[4800..], 220.0, &[440.0, 660.0, 1100.0]);
    assert!(overtones[0] < 0.02, "no even overtone: the wave is the same above and below ({})", overtones[0]);
    assert!(overtones[1] > 0.3 && overtones[2] > 0.3, "strong odd ones: {overtones:?}");
}

#[test]
fn the_tone_of_a_fuzz_goes_from_dark_to_bright_with_the_middle_scooped_out_between() {
    let table = table::<Fuzz>();
    // Quiet tones with the sustain right down, so that the fuzz adds next to nothing of its own.
    let passed = |tone_at: f32, hz: f32| {
        let input = tone(hz, 0.01);
        let play = Play { input: &input, ..Play::new(table) }.set(fuzz::SUSTAIN, 0.0).set(fuzz::TONE, tone_at);
        level_at(&play.run(table, 9600).0[4800..], hz)
    };
    assert!(passed(0.0, 100.0) > 8.0 * passed(0.0, 8000.0), "dark: the low end and little of the high");
    assert!(passed(1.0, 8000.0) > 8.0 * passed(1.0, 100.0), "bright: the high end and little of the low");
    let (low, middle, high) = (passed(0.5, 100.0), passed(0.5, 1000.0), passed(0.5, 5000.0));
    assert!(
        middle < 0.6 * low && middle < 0.6 * high,
        "between: both ends, and less of the middle: {low} {middle} {high}"
    );
}

#[test]
fn a_fuzz_and_an_overdrive_are_late_by_what_keeping_false_tones_out_costs_and_say_so() {
    assert_eq!(Instance::new(table::<Fuzz>(), RATE, CHUNK).unwrap().latency(), 24);
    assert_eq!(Instance::new(table::<Overdrive>(), RATE, CHUNK).unwrap().latency(), 24);

    // A quiet tone through an overdrive that is turned right down comes out as it went in, that much later.
    let table = table::<Overdrive>();
    let input = tone(441.0, 0.001);
    let clean = Play { input: &input, ..Play::new(table) }
        .set(overdrive::DRIVE, 0.0)
        .set(overdrive::HIGH_CUT, 16_000.0)
        .set(overdrive::LEVEL, -3.0);
    let (left, _) = clean.run(table, 9600);
    let off = |late: usize| (4800..9600).map(|i| (left[i] - input[i - late]).abs()).fold(0.0, f32::max);
    assert!(off(24) < 0.00005, "it was off by {}", off(24));
    let nearest = (20..29).min_by(|a, b| off(*a).total_cmp(&off(*b))).unwrap();
    assert_eq!(nearest, 24, "a frame sooner or later is further off");
}

// ---- Overdrive

#[test]
fn an_overdrive_leaves_a_quiet_sound_nearly_clean_and_drives_a_loud_one() {
    let table = table::<Overdrive>();
    let overtones = |level: f32| {
        let input = tone(441.0, level);
        let (left, _) = Play { input: &input, ..Play::new(table) }.set(overdrive::HIGH_CUT, 16_000.0).run(table, 9600);
        let found = against(&left[4800..], 441.0, &[882.0, 1323.0]);
        found[0] + found[1]
    };
    assert!(overtones(0.01) < 0.02, "played softly: {}", overtones(0.01));
    assert!(overtones(1.0) > 0.2, "played hard: {}", overtones(1.0));
}

#[test]
fn the_clipping_of_an_overdrive_is_uneven_as_that_of_a_valve_is() {
    let table = table::<Overdrive>();
    let input = tone(441.0, 1.0);
    let (left, _) = Play { input: &input, ..Play::new(table) }.set(overdrive::HIGH_CUT, 16_000.0).run(table, 9600);
    // A wave that is rounded more on one side than the other has even overtones.
    let even = against(&left[4800..], 441.0, &[882.0])[0];
    assert!(even > 0.03, "the overtone an octave up was at {even}");
    let steady = left[4800..].iter().sum::<f32>() / 4800.0;
    assert!(steady.abs() < 0.01, "and it does not leave the sound pushed to one side: {steady}");
}

#[test]
fn turned_up_an_overdrive_keeps_the_bass_out_of_the_clipping() {
    let table = table::<Overdrive>();
    // How strong the overtone at three times a quiet tone is: how hard the tone was driven.
    let driven = |drive: f32, hz: f32| {
        let input = tone(hz, 0.03);
        let play = Play { input: &input, ..Play::new(table) }.set(overdrive::DRIVE, drive);
        against(&play.set(overdrive::HIGH_CUT, 16_000.0).run(table, 9600).0[4800..], hz, &[3.0 * hz])[0]
    };
    let (middle, bass) = (driven(1.0, 1500.0), driven(1.0, 80.0));
    assert!(middle > 0.15, "right up, a tone in the middle is driven hard: {middle}");
    assert!(bass < 0.3 * middle, "and a bass note far less: {bass}");
    let (middle, bass) = (driven(0.0, 1500.0), driven(0.0, 80.0));
    assert!(bass > 0.5 * middle, "right down, the bass is driven with the rest: {bass} against {middle}");
}

#[test]
fn the_tone_of_an_overdrive_takes_the_top_off_and_its_level_sets_how_loud_it_is() {
    let table = table::<Overdrive>();
    let input = tone(441.0, 1.0);
    let out = |tone_at: f32, level: f32| {
        let play = Play { input: &input, ..Play::new(table) }.set(overdrive::HIGH_CUT, tone_at);
        play.set(overdrive::LEVEL, level).run(table, 9600).0[4800..].to_vec()
    };
    // How strong the seventh overtone of the driven tone is.
    let top = |sound: &[f32]| against(sound, 441.0, &[3087.0])[0];
    let (dull, bright) = (top(&out(500.0, -6.0)), top(&out(16_000.0, -6.0)));
    assert!(bright > 0.01 && dull < 0.4 * bright, "{dull} against {bright}");
    let quieter = 20.0 * (loudness(&out(4000.0, -18.0)) / loudness(&out(4000.0, -6.0))).log10();
    assert!((quieter + 12.0).abs() < 0.1);
}

// ---- Ring modulator

/// Only the multiplied sound, with a carrier of 300 Hz.
fn ringing() -> Play<'static> {
    Play::new(table::<Ring>()).set(ring::FREQUENCY, 300.0)
}

#[test]
fn a_ring_modulator_gives_the_sum_and_the_difference_of_the_sound_and_its_carrier() {
    let input = tone_for(1.0, 1000.0, 1.0);
    let (left, right) = Play { input: &input, ..ringing() }.run(table::<Ring>(), 48_000);
    let sound = &left[4800..];
    assert!((level_at(sound, 700.0) - 0.5).abs() < 0.01 && (level_at(sound, 1300.0) - 0.5).abs() < 0.01);
    assert!(level_at(sound, 1000.0) < 0.01 && level_at(sound, 300.0) < 0.01, "and neither of the two themselves");
    assert_eq!(left, right);
}

#[test]
fn the_carrier_of_a_ring_modulator_is_set_in_hz_or_as_a_note() {
    let input = tone_for(1.0, 1000.0, 1.0);
    // A-4 is 440 Hz.
    let as_a_note = Play { input: &input, ..ringing() }.set(ring::SET_BY, 1.0).set(ring::NOTE, 69.0);
    let (left, _) = as_a_note.run(table::<Ring>(), 48_000);
    assert!(
        (level_at(&left[4800..], 560.0) - 0.5).abs() < 0.01 && (level_at(&left[4800..], 1440.0) - 0.5).abs() < 0.01
    );
}

#[test]
fn the_wave_of_the_carrier_can_be_a_sine_a_triangle_or_a_square() {
    let input = vec![1.0; 9600];
    let carrier = |wave: f32| {
        Play { input: &input, ..ringing() }.set(ring::WAVE, wave).run(table::<Ring>(), 9600).0[4800..].to_vec()
    };
    // A steady level comes out as the carrier itself. On average a sine is at 64% of its
    // peak, a triangle at 50% and a square at 100%.
    let fullness = |sound: &[f32]| sound.iter().map(|x| x.abs()).sum::<f32>() / sound.len() as f32;
    let (sine, triangle, square) = (fullness(&carrier(0.0)), fullness(&carrier(1.0)), fullness(&carrier(2.0)));
    assert!((sine - 0.637).abs() < 0.01 && (triangle - 0.5).abs() < 0.01 && square > 0.95);
    assert_eq!(cycles(&carrier(1.0)), 30, "300 Hz for a tenth of a second");
}

#[test]
fn a_slow_carrier_makes_a_tremolo() {
    let input = tone_for(1.0, 1000.0, 1.0);
    let (left, _) = Play { input: &input, ..ringing() }.set(ring::FREQUENCY, 2.0).run(table::<Ring>(), 48_000);
    // The carrier goes round twice a second: the sound is loudest an eighth of a second in, and gone at a quarter.
    assert!(peak(&left[5500..6500]) > 0.95 && peak(&left[11_950..12_050]) < 0.05);
    assert!(peak(&left[17_500..18_500]) > 0.95 && peak(&left[23_950..24_050]) < 0.05);
}

#[test]
fn the_carrier_can_be_the_sound_at_the_carrier_input_of_a_ring_modulator() {
    let (input, carrier) = (tone_for(1.0, 1000.0, 1.0), tone_for(1.0, 150.0, 1.0));
    let play = Play { input: &input, key: &carrier, ..ringing() }.set(ring::CARRIER_FROM, 1.0);
    let (left, _) = play.run(table::<Ring>(), 48_000);
    let sound = &left[4800..];
    assert!((level_at(sound, 850.0) - 0.5).abs() < 0.01 && (level_at(sound, 1150.0) - 0.5).abs() < 0.01);
    assert!(level_at(sound, 700.0) < 0.01, "the wave inside is not heard");
}

#[test]
fn the_mix_of_a_ring_modulator_at_nothing_passes_the_sound_untouched() {
    let input = tone(1000.0, 1.0);
    let (left, _) = Play { input: &input, ..ringing() }.set(ring::MIX, 0.0).run(table::<Ring>(), 9600);
    assert_eq!(left, input);
}

// ---- Vocoder

/// With bands as a new vocoder has them, these are the middles of four of them, in Hz.
const BAND_6: f32 = 520.0;
const BAND_7: f32 = 693.0;
const BAND_8: f32 = 924.0;
const BAND_12: f32 = 2921.0;

/// A vocoder that listens to the voice as it is, and has no hiss of its own.
fn vocoder() -> Play<'static> {
    Play::new(table::<Vocoder>()).set(vocoder::EMPHASIS, 0.0).set(vocoder::SIBILANCE, 0.0)
}

/// What a vocoder gives on the left with a sound linked to each of its two inputs, from a
/// tenth of a second on.
fn spoken(play: Play, voice: &[f32], carrier: &[f32]) -> Vec<f32> {
    let frames = voice.len().max(carrier.len());
    let play = Play { input: voice, key: carrier, linked: 0b11, ..play };
    play.run(table::<Vocoder>(), frames).0[4800..].to_vec()
}

/// What a vocoder gives with a voice and with nothing linked to its carrier input.
fn spoken_by_the_wave_inside(play: Play, voice: &[f32]) -> Vec<f32> {
    let play = Play { input: voice, linked: 0b01, ..play };
    play.run(table::<Vocoder>(), voice.len()).0[4800..].to_vec()
}

/// A second of a tone at half strength.
fn half(hz: f32) -> Vec<f32> {
    tone_for(1.0, hz, 0.5)
}

/// A second of two tones at once, each at a quarter strength.
fn two_tones(hz: f32, other: f32) -> Vec<f32> {
    tone_for(1.0, hz, 0.25).iter().zip(tone_for(1.0, other, 0.25)).map(|(a, b)| a + b).collect()
}

/// A second of a buzz with all its overtones, as a voice or a saw has them.
fn buzz(hz: f32, level: f32) -> Vec<f32> {
    let overtones = (8000.0 / hz) as usize;
    let at = |i: usize, n: usize| (std::f32::consts::TAU * hz * (n * i) as f32 / RATE as f32).sin() / n as f32;
    (0..RATE as usize).map(|i| level * (1..=overtones).map(|n| at(i, n)).sum::<f32>()).collect()
}

/// Silence for a tenth of a second, a tone for two tenths, and silence again to the end of a second.
fn a_word(hz: f32) -> Vec<f32> {
    let mut word = vec![0.0; 4800];
    word.extend(tone_for(0.2, hz, 0.5));
    word.resize(RATE as usize, 0.0);
    word
}

#[test]
fn a_vocoder_opens_each_band_of_the_carrier_as_far_as_the_voice_is_loud_in_that_band() {
    // The carrier has a low tone and a high tone, the two as loud as each other.
    let carrier = two_tones(BAND_6, BAND_12);
    let low_voice = spoken(vocoder(), &half(BAND_6), &carrier);
    let high_voice = spoken(vocoder(), &half(BAND_12), &carrier);
    assert!(level_at(&low_voice, BAND_6) > 50.0 * level_at(&low_voice, BAND_12));
    assert!(level_at(&high_voice, BAND_12) > 50.0 * level_at(&high_voice, BAND_6));
}

#[test]
fn the_carrier_keeps_its_own_notes_and_the_voice_itself_is_not_heard() {
    // The voice is at 500 Hz and the carrier at 540 Hz, which are in the same band.
    let out = spoken(vocoder(), &half(500.0), &half(540.0));
    assert!(level_at(&out, 540.0) > 0.1, "{}", level_at(&out, 540.0));
    assert!(level_at(&out, 500.0) < 0.01 * level_at(&out, 540.0));
}

#[test]
fn with_no_voice_or_with_no_carrier_a_vocoder_is_silent() {
    let silence = vec![0.0; RATE as usize];
    assert_eq!(peak(&spoken(vocoder(), &silence, &half(BAND_6))), 0.0);
    assert_eq!(peak(&spoken(vocoder(), &half(BAND_6), &silence)), 0.0);
}

#[test]
fn a_new_vocoder_is_about_as_loud_as_the_voice_that_goes_in() {
    // A voice at 150 Hz that peaks near 0.5, and one note of a saw as a source gives it.
    let (voice, carrier) = (buzz(150.0, 0.3), buzz(110.0, 0.2));
    let out = spoken(Play::new(table::<Vocoder>()), &voice, &carrier);
    let louder = loudness(&out) / loudness(&voice);
    assert!((0.5..2.0).contains(&louder), "{louder}");
    assert!(peak(&out) < 1.0, "{}", peak(&out));
}

#[test]
fn with_nothing_linked_to_the_carrier_input_the_wave_inside_is_the_carrier() {
    // A new vocoder has a saw at C-3, which is 130.8 Hz. The voice opens the band that
    // holds the fourth overtone of it.
    let saw = spoken_by_the_wave_inside(vocoder(), &half(BAND_6));
    assert!(level_at(&saw, 4.0 * 130.81) > 0.05, "{}", level_at(&saw, 4.0 * 130.81));
    // "carrier note" is the note of the wave: A-2 is 110 Hz.
    let lower = spoken_by_the_wave_inside(vocoder().set(vocoder::CARRIER_NOTE, 45.0), &half(BAND_6));
    assert!(level_at(&lower, 550.0) > 0.05 && level_at(&lower, 4.0 * 130.81) < 0.05 * level_at(&lower, 550.0));

    // A square has no fourth overtone, and noise has no note at all.
    let wave = |wave: f32| {
        let play = vocoder().set(vocoder::CARRIER_WAVE, wave).set(vocoder::CARRIER_NOTE, 45.0);
        spoken_by_the_wave_inside(play, &half(440.0))
    };
    let (saw, square, noise) = (wave(vocoder::SAW), wave(vocoder::SQUARE), wave(vocoder::NOISE));
    assert!(level_at(&saw, 440.0) > 0.05 && level_at(&square, 440.0) < 0.1 * level_at(&saw, 440.0));
    assert!(loudness(&noise) > 0.02 && level_at(&noise, 440.0) < 0.2 * loudness(&noise));

    // A sound that is linked to the carrier input takes the place of the wave, also a silent one.
    assert_eq!(peak(&spoken(vocoder(), &half(BAND_6), &vec![0.0; RATE as usize])), 0.0);
}

#[test]
fn more_bands_tell_two_tones_apart_that_few_bands_take_for_one() {
    // The voice is at 520 Hz. The carrier has that tone and one at 700 Hz.
    let beside = |bands: f32| {
        let out = spoken(vocoder().set(vocoder::BANDS, bands), &half(520.0), &two_tones(520.0, 700.0));
        level_at(&out, 700.0) / level_at(&out, 520.0)
    };
    assert!(beside(4.0) > 0.5, "with 4 bands the two tones are in one band: {}", beside(4.0));
    assert!(beside(40.0) < 0.1, "with 40 bands they are three bands apart: {}", beside(40.0));
}

#[test]
fn the_bands_start_at_bands_low_and_end_at_bands_high() {
    let heard = |play: Play, hz: f32| level_at(&spoken(play, &half(hz), &half(hz)), hz);
    // A new vocoder has bands from 80 Hz to 8000 Hz.
    assert!(heard(vocoder(), 100.0) > 0.1 && heard(vocoder(), 6000.0) > 0.1);
    assert!(heard(vocoder().set(vocoder::LOW, 400.0), 100.0) < 0.001);
    assert!(heard(vocoder().set(vocoder::HIGH, 2000.0), 6000.0) < 0.001);
    // What is between the two ends is still heard.
    assert!(heard(vocoder().set(vocoder::LOW, 400.0).set(vocoder::HIGH, 2000.0), 1000.0) > 0.1);
}

#[test]
fn narrow_bands_keep_a_voice_out_of_the_band_beside_its_own() {
    // The voice is in the middle of one band, and the carrier in the middle of the next.
    let beside = |width: f32| {
        let out = spoken(vocoder().set(vocoder::WIDTH, width), &half(BAND_6), &half(BAND_7));
        level_at(&out, BAND_7)
    };
    let (narrow, as_new, wide) = (beside(0.25), beside(1.0), beside(2.0));
    assert!(narrow < 0.1 * as_new && as_new < 0.7 * wide, "{narrow} {as_new} {wide}");
}

#[test]
fn formant_moves_the_bands_of_the_voice_against_those_of_the_carrier() {
    // The voice is at 520 Hz. The carrier has that tone, and one an octave over it.
    let up = |formant: f32| {
        let out = spoken(vocoder().set(vocoder::FORMANT, formant), &half(520.0), &two_tones(520.0, 1040.0));
        level_at(&out, 1040.0) / level_at(&out, 520.0)
    };
    assert!(up(0.0) < 0.1 && up(12.0) > 10.0, "{} {}", up(0.0), up(12.0));
    // And one an octave under it.
    let down = |formant: f32| {
        let out = spoken(vocoder().set(vocoder::FORMANT, formant), &half(520.0), &two_tones(520.0, 260.0));
        level_at(&out, 260.0) / level_at(&out, 520.0)
    };
    assert!(down(0.0) < 0.1 && down(-12.0) > 10.0, "{} {}", down(0.0), down(-12.0));
}

#[test]
fn spread_puts_every_second_band_to_the_left_and_the_others_to_the_right() {
    let sides = |spread: f32, hz: f32| {
        let tone = half(hz);
        let play = Play { input: &tone, key: &tone, linked: 0b11, ..vocoder() }.set(vocoder::SPREAD, spread);
        let (left, right) = play.run(table::<Vocoder>(), RATE as usize);
        (level_at(&left[4800..], hz), level_at(&right[4800..], hz))
    };
    let (left, right) = sides(0.0, BAND_6);
    assert_eq!(left, right);
    let (left, right) = sides(1.0, BAND_6);
    assert!(left > 5.0 * right, "{left} {right}");
    let (left, right) = sides(1.0, BAND_7);
    assert!(right > 5.0 * left, "{left} {right}");
}

#[test]
fn attack_is_how_fast_a_band_opens_and_release_is_how_fast_it_closes() {
    // The voice says one short word. The carrier is a steady tone.
    let (word, carrier) = (a_word(BAND_8), half(BAND_8));
    let out = |play: Play| Play { input: &word, key: &carrier, linked: 0b11, ..play }.run(table::<Vocoder>(), 48_000).0;
    let (quick, slow_to_open) = (out(vocoder()), out(vocoder().set(vocoder::ATTACK, 200.0)));
    let open = peak(&quick[12_000..14_400]);
    assert!(open > 0.1, "{open}");
    // 20 ms into the word.
    assert!(peak(&quick[5760..5900]) > 0.9 * open && peak(&slow_to_open[5760..5900]) < 0.5 * open);

    // A tenth of a second after the word.
    let slow_to_close = out(vocoder().set(vocoder::RELEASE, 5000.0));
    assert!(peak(&quick[19_200..19_400]) < 0.001 * open && peak(&slow_to_close[19_200..19_400]) > 0.7 * open);
}

#[test]
fn a_low_band_does_not_follow_each_turn_of_its_own_wave() {
    // With the shortest times, a band at 100 Hz that followed each turn would put tones 200 Hz
    // over and under the carrier.
    let play = vocoder().set(vocoder::ATTACK, 0.5).set(vocoder::RELEASE, 5.0);
    let out = spoken(play, &half(100.0), &half(100.0));
    assert!(level_at(&out, 300.0) < 0.1 * level_at(&out, 100.0), "{}", level_at(&out, 300.0) / level_at(&out, 100.0));
}

#[test]
fn threshold_keeps_a_quiet_voice_from_opening_the_bands() {
    // A breath at -54 dB, and a word at -6 dB.
    let (breath, word, carrier) = (tone_for(1.0, BAND_6, 0.002), half(BAND_6), half(BAND_6));
    let gated = || vocoder().set(vocoder::THRESHOLD, -30.0);
    assert!(peak(&spoken(vocoder(), &breath, &carrier)) > 0.0005);
    assert_eq!(peak(&spoken(gated(), &breath, &carrier)), 0.0);
    let louder = peak(&spoken(gated(), &word, &carrier)) / peak(&spoken(vocoder(), &word, &carrier));
    assert!((louder - 1.0).abs() < 0.01, "{louder}");
}

#[test]
fn freeze_holds_every_band_as_open_as_it_is() {
    // The voice says a word in a low band, and after it one in a high band. The carrier has both tones.
    let mut voice = a_word(BAND_6);
    voice.splice(24_000..33_600, tone_for(0.2, BAND_12, 0.5));
    let carrier = two_tones(BAND_6, BAND_12);
    let frozen = Play { input: &voice, key: &carrier, linked: 0b11, ..vocoder() }.turn(9600, vocoder::FREEZE, 1.0);
    let (left, _) = frozen.run(table::<Vocoder>(), RATE as usize);
    let (during, long_after) = (&left[9600..14_400], &left[38_400..48_000]);
    // The low band is still as open as in the word, and the second word opened nothing.
    let held = level_at(long_after, BAND_6) / level_at(during, BAND_6);
    assert!((held - 1.0).abs() < 0.05, "{held}");
    assert!(level_at(&left[24_000..33_600], BAND_12) < 0.02 * level_at(during, BAND_6));
}

#[test]
fn emphasis_lifts_the_highs_of_the_voice_so_that_the_high_bands_open_further() {
    let out = |emphasis: f32, hz: f32| {
        level_at(&spoken(vocoder().set(vocoder::EMPHASIS, emphasis), &tone_for(1.0, hz, 0.1), &half(hz)), hz)
    };
    let lifted = db_over(out(12.0, 6000.0), out(0.0, 6000.0));
    assert!((lifted - 12.0).abs() < 1.0, "{lifted}");
    assert!(db_over(out(12.0, 200.0), out(0.0, 200.0)).abs() < 0.5, "the lows stay as they are");
    // What the voice itself gives to the output is not lifted: only what the bands listen to.
    let through = |emphasis: f32| {
        let play = vocoder().set(vocoder::EMPHASIS, emphasis).set(vocoder::HIGHS, 1.0);
        level_at(&spoken(play, &half(12_000.0), &half(110.0)), 12_000.0)
    };
    assert!((through(12.0) / through(0.0) - 1.0).abs() < 0.01);
}

#[test]
fn sibilance_puts_a_hiss_where_the_voice_has_highs_and_the_carrier_has_none() {
    // The carrier is one low tone. The voice says "s", and then "oo".
    let (s, oo, carrier) = (half(6000.0), half(200.0), half(110.0));
    let hiss = |voice: &[f32], sibilance: f32| spoken(vocoder().set(vocoder::SIBILANCE, sibilance), voice, &carrier);
    assert!(loudness(&hiss(&s, 0.0)) < 0.001, "{}", loudness(&hiss(&s, 0.0)));
    assert!(loudness(&hiss(&s, 1.0)) > 0.03, "{}", loudness(&hiss(&s, 1.0)));
    let more = loudness(&hiss(&oo, 1.0)) / loudness(&hiss(&oo, 0.0));
    assert!((more - 1.0).abs() < 0.01, "the hiss is only in the high bands: {more}");
}

#[test]
fn highs_lets_through_what_the_voice_has_above_the_highest_band() {
    let carrier = half(110.0);
    let out = |highs: f32, hz: f32| spoken(vocoder().set(vocoder::HIGHS, highs), &half(hz), &carrier);
    // A new vocoder has bands up to 8000 Hz.
    assert!(loudness(&out(0.0, 12_000.0)) < 0.001);
    let through = level_at(&out(1.0, 12_000.0), 12_000.0);
    assert!((0.35..0.55).contains(&through), "{through}");
    assert!(level_at(&out(1.0, 1000.0), 1000.0) < 0.02, "under the highest band the voice stays out");
}

#[test]
fn the_mix_of_a_vocoder_at_nothing_gives_the_voice_back_as_it_came_in() {
    let (voice, carrier) = (buzz(150.0, 0.3), half(BAND_6));
    let play = Play { input: &voice, key: &carrier, linked: 0b11, ..vocoder() }.set(vocoder::MIX, 0.0);
    assert_eq!(play.run(table::<Vocoder>(), voice.len()).0, voice);
    // At 1 nothing of the voice itself is left.
    let silence = vec![0.0; RATE as usize];
    assert_eq!(peak(&spoken(vocoder().set(vocoder::MIX, 1.0), &voice, &silence)), 0.0);
}

#[test]
fn the_volume_of_a_vocoder_is_in_db() {
    let out = |volume: f32| loudness(&spoken(vocoder().set(vocoder::VOLUME, volume), &half(BAND_6), &half(BAND_6)));
    assert!((db_over(out(6.0), out(0.0)) - 6.0).abs() < 0.01 && (db_over(out(-12.0), out(0.0)) + 12.0).abs() < 0.01);
}

#[test]
fn every_preset_of_the_vocoder_speaks_and_does_not_clip() {
    let presets = table::<Vocoder>().presets.as_slice();
    let names: Vec<&str> = presets.iter().map(|preset| preset.name.as_str()).collect();
    assert_eq!(names, ["Classic", "Robot", "Whisper", "Smooth", "Pad"]);
    assert!(presets[0].sets.as_slice().is_empty(), "the first is a new module");
    let voice = buzz(150.0, 0.3);
    for name in names {
        let out = spoken_by_the_wave_inside(preset_of(table::<Vocoder>(), name), &voice);
        assert!((0.1..0.4).contains(&loudness(&out)) && peak(&out) < 1.0, "{name}: {} {}", loudness(&out), peak(&out));
    }
}

// ---- Pitch shifter

fn shifted_by(semitones: f32, cents: f32) -> Vec<f32> {
    let input = tone_for(1.0, 440.0, 1.0);
    let play = Play { input: &input, ..Play::new(table::<Pitch>()) }.set(pitch::SEMITONES, semitones);
    play.set(pitch::CENTS, cents).run(table::<Pitch>(), 48_000).0[24_000..].to_vec()
}

/// The pitch of a tone, from how many times it rises through zero in half a second.
fn pitch_of(half_a_second: &[f32]) -> f32 {
    2.0 * cycles(half_a_second) as f32
}

#[test]
fn a_pitch_shifter_moves_a_tone_up_or_down_by_semitones_and_cents() {
    assert!((pitch_of(&shifted_by(12.0, 0.0)) - 880.0).abs() < 12.0, "an octave up");
    assert!((pitch_of(&shifted_by(-12.0, 0.0)) - 220.0).abs() < 6.0, "an octave down");
    assert!((pitch_of(&shifted_by(7.0, 0.0)) - 659.3).abs() < 10.0, "a fifth up");
    assert!((pitch_of(&shifted_by(24.0, 0.0)) - 1760.0).abs() < 30.0, "two octaves up");
    assert!((pitch_of(&shifted_by(0.0, 100.0)) - 466.2).abs() < 8.0, "100 cents are a semitone");
}

#[test]
fn a_pitch_shifter_that_moves_nothing_gives_the_sound_back_a_little_late() {
    let input = tone_for(1.0, 440.0, 1.0);
    let (left, _) = Play { input: &input, ..Play::new(table::<Pitch>()) }.run(table::<Pitch>(), 48_000);
    // Late by half the stretch of sound it works on: 25 ms.
    assert!((40_000..41_000).all(|i| (left[i] - input[i - 1200]).abs() < 0.001));
}

#[test]
fn the_mix_of_a_pitch_shifter_puts_the_moved_sound_beside_the_sound_as_it_came_in() {
    let input = tone_for(1.0, 440.0, 1.0);
    let harmony = Play { input: &input, ..Play::new(table::<Pitch>()) }.set(pitch::SEMITONES, 7.0).set(pitch::MIX, 0.5);
    let (left, _) = harmony.run(table::<Pitch>(), 48_000);
    assert!((level_at(&left[24_000..], 440.0) - 0.5).abs() < 0.02, "the note");
    assert!(level_at(&left[24_000..], 659.26) > 0.3, "and the fifth above it");
}

#[test]
fn the_pitch_can_be_swept_while_the_sound_plays_with_no_click() {
    let input = tone_for(2.0, 220.0, 1.0);
    let mut sweep = Play { input: &input, ..Play::new(table::<Pitch>()) };
    // Up an octave and back down again, a step every 10 ms.
    for step in 0..=100 {
        sweep = sweep.turn(24_000 + step * 480, pitch::SEMITONES, 12.0 - (step as f32 - 50.0).abs() * 0.24);
    }
    let (left, _) = sweep.run(table::<Pitch>(), 96_000);
    // A tone of 440 Hz at full level moves by 0.058 from one frame to the next.
    assert!(biggest_step(&left) < 0.12, "the biggest step from one frame to the next was {}", biggest_step(&left));
    assert!((pitch_of(&left[46_000..50_000]) * 6.0 - 440.0).abs() < 40.0, "at the top of the sweep it is an octave up");
}

// ---- Live effects

/// A sound in which each frame is its own number, so that what comes out says which frame
/// of it is heard.
fn numbered(frames: usize) -> Vec<f32> {
    (0..frames).map(|frame| frame as f32).collect()
}

/// A tenth of a second, which is a fifth of a beat at 120.
const TENTH: usize = 4800;
/// A join is faded over this many frames, so what is heard there is not one frame.
const JOIN: usize = 48;

/// The stretches of a numbered sound that are heard one after the other, each as (the frame
/// it is heard from, the frame that is heard there, to the nearest). A join starts one.
fn stretches(heard: &[f32]) -> Vec<(usize, usize)> {
    let mut found: Vec<(usize, usize)> = Vec::new();
    for (at, _) in heard.windows(2).enumerate().filter(|(_, pair)| (pair[1] - pair[0] - 1.0).abs() > 0.01) {
        // The frames of a join belong to the stretch that it starts.
        if found.last().is_none_or(|(from, _)| at > from + JOIN) {
            let after = (at + 1 + JOIN).min(heard.len() - 1);
            found.push((at + 1, heard[after] as usize - (after - at - 1)));
        }
    }
    found
}

/// A beat repeat with pieces of a tenth of a second, switched on between two frames.
fn repeating(input: &[f32], on: usize, off: usize) -> Play<'_> {
    let play = Play { input, ..Play::new(table::<Repeat>()) }.set(repeat::PIECE, 100.0);
    play.turn(on, repeat::REPEAT, 1.0).turn(off, repeat::REPEAT, 0.0)
}

#[test]
fn a_beat_repeat_plays_the_piece_it_was_switched_on_in_again_and_again() {
    let input = numbered(6 * TENTH);
    // On in the middle of the second piece, and off in the middle of the fifth.
    let play = repeating(&input, TENTH + 2000, 4 * TENTH + 2048);
    let (heard, _) = play.run(table::<Repeat>(), 6 * TENTH);
    // The piece plays to its end, then twice more and a part, and the sound goes on.
    let piece = TENTH;
    let off = (4 * TENTH + 2048) / CHUNK * CHUNK;
    assert_eq!(stretches(&heard), [(2 * TENTH, piece), (3 * TENTH, piece), (4 * TENTH, piece), (off, off)]);
    assert_eq!(heard[..2 * TENTH], input[..2 * TENTH]);
    assert_eq!(heard[off + JOIN + 1..], input[off + JOIN + 1..]);
}

#[test]
fn the_pieces_of_a_beat_repeat_are_cut_by_the_clock_of_the_song() {
    let input = numbered(4 * TENTH);
    // The song starts half way through a piece, so the next one starts in half a piece's time.
    let play = repeating(&input, 1000, 4 * TENTH).at(0, song_at(0.1));
    let (heard, _) = play.run(table::<Repeat>(), 4 * TENTH);
    // The start of the piece it was switched on in was never heard, so it is the next that is held.
    let half = TENTH / 2;
    assert_eq!(stretches(&heard), [(half + TENTH, half), (half + 2 * TENTH, half), (half + 3 * TENTH, half)]);
}

#[test]
fn a_beat_repeat_rolls_faster_when_its_piece_is_made_shorter_and_stays_on_the_beat() {
    let input = numbered(6 * TENTH);
    let play = repeating(&input, TENTH, 6 * TENTH).turn(3 * TENTH + 1000, repeat::PIECE, 50.0);
    let heard = stretches(&play.run(table::<Repeat>(), 6 * TENTH).0);
    let from: Vec<usize> = heard.iter().map(|(from, _)| *from).collect();
    let half = TENTH / 2;
    assert_eq!(from, [4, 6, 7, 8, 9, 10, 11].map(|halves| halves * half));
    assert!(heard.iter().all(|(_, frame)| *frame == TENTH), "each from the start of the piece: {heard:?}");
}

#[test]
fn the_pieces_stay_on_the_beat_where_the_tempo_changes() {
    let input = numbered(5 * TENTH);
    // A piece is a fifth of a beat. From this frame on the song is twice as fast.
    let turn = 12_032;
    let faster = Event { pitch: turn as f64 / 24_000.0, velocity: 240.0, ..song_at(0.0) };
    let play = repeating(&input, TENTH, 5 * TENTH).turn(turn, repeat::PIECE, 50.0);
    let play = play.at(0, song_at(0.0)).at(turn, Event { kind: TEMPO_AT, ..faster });
    let from: Vec<usize> = stretches(&play.run(table::<Repeat>(), 5 * TENTH).0).iter().map(|(from, _)| *from).collect();
    // Beat 0.4 at the first tempo, then beats 0.6, 0.8 and so on at the second. Where the
    // tempo turns, it goes to the place in the shorter piece that is as far along.
    let fast = |beat: f64| turn + ((beat - turn as f64 / 24_000.0) * 12_000.0).round() as usize;
    assert_eq!(from[..5], [2 * TENTH, turn, fast(0.6), fast(0.8), fast(1.0)]);
}

#[test]
fn each_repeat_is_quieter_by_the_fade() {
    let input = vec![1.0; 6 * TENTH];
    let (heard, _) = repeating(&input, 0, 6 * TENTH).set(repeat::FADE, 0.5).run(table::<Repeat>(), 6 * TENTH);
    let levels: Vec<f32> = heard.chunks(TENTH).map(|piece| piece[TENTH / 2]).collect();
    assert_eq!(levels, [1.0, 0.5, 0.25, 0.125, 0.0625, 0.03125]);
}

#[test]
fn a_beat_repeat_holds_its_piece_however_long_it_is_on() {
    // Ten seconds, which is longer than the sound that it keeps.
    let input = numbered(101 * TENTH);
    let play = repeating(&input, TENTH, 99 * TENTH + 2000).turn(100 * TENTH + 1000, repeat::REPEAT, 1.0);
    let heard = stretches(&play.run(table::<Repeat>(), 101 * TENTH).0);
    assert_eq!(heard.len(), 99, "98 repeats and the way back");
    assert!(heard[..98].iter().all(|(_, frame)| *frame == TENTH));
    assert_eq!(heard[98].0, heard[98].1, "and then the sound as it comes in");
}

#[test]
fn a_glitch_with_no_chance_passes_the_sound_untouched() {
    let input = hiss(5 * TENTH);
    let play = Play { input: &input, ..Play::new(table::<Glitch>()) }.set(glitch::CHANCE, 0.0);
    assert_eq!(play.run(table::<Glitch>(), 5 * TENTH).0, input);
}

/// A glitch with pieces of a tenth of a second, and room for five of them.
fn glitching(input: &[f32], chance: f32) -> Play<'_> {
    let play = Play { input, ..Play::new(table::<Glitch>()) };
    play.set(glitch::PIECE, 100.0).set(glitch::BUFFER, 500.0).set(glitch::CHANCE, chance)
}

/// How many pieces back each piece of a numbered sound is that comes out of a glitch.
fn pieces_back(heard: &[f32]) -> Vec<f32> {
    let back = |(n, piece): (usize, &[f32])| {
        let backs: Vec<f32> = piece.iter().enumerate().map(|(i, frame)| (n * TENTH + i) as f32 - frame).collect();
        assert!(backs[JOIN + 1..].iter().all(|back| *back == backs[TENTH / 2]), "the whole of a piece is moved as one");
        backs[TENTH / 2] / TENTH as f32
    };
    heard.chunks(TENTH).enumerate().map(back).collect()
}

#[test]
fn after_the_song_starts_or_jumps_a_glitch_plays_nothing_from_before_then() {
    // The song is started again three seconds in, which is beat 6 at 120 beats a minute.
    let input = numbered(40 * TENTH);
    let starts = Event { offset: 0, kind: SONG_AT, note: 0, step: 0, pitch: 6.0, velocity: 120.0 };
    let back = pieces_back(&glitching(&input, 1.0).at(30 * TENTH, starts).run(table::<Glitch>(), 40 * TENTH).0);
    assert!(back[25..30].iter().all(|back| *back >= 1.0), "before, every piece is an earlier one: {back:?}");
    assert_eq!(back[30..32], [0.0, 1.0], "then there is nothing before the first piece, and one before the second");
    let since = |n: usize| (n - 30) as f32;
    assert!((32..40).all(|n| (1.0..=since(n)).contains(&back[n])), "and none is from before the start: {back:?}");
}

#[test]
fn a_glitch_that_is_certain_plays_an_earlier_piece_in_place_of_every_piece() {
    let input = numbered(60 * TENTH);
    let back = pieces_back(&glitching(&input, 1.0).run(table::<Glitch>(), 60 * TENTH).0);
    assert_eq!(back[..2], [0.0, 1.0], "there is nothing before the first piece, and one before the second");
    for pieces in 1..=5 {
        assert!(back[5..].contains(&(pieces as f32)), "{pieces} pieces back is chosen now and then: {back:?}");
    }
    assert!(back[1..].iter().all(|back| (1.0..=5.0).contains(back)), "never further than the buffer: {back:?}");
}

#[test]
fn the_chance_of_a_glitch_is_how_many_of_the_pieces_are_moved() {
    let input = numbered(400 * TENTH);
    let back = pieces_back(&glitching(&input, 0.25).run(table::<Glitch>(), 400 * TENTH).0);
    let moved = back.iter().filter(|back| **back > 0.0).count();
    assert!((70..130).contains(&moved), "about 100 of 400: {moved}");
}

#[test]
fn a_glitch_makes_the_same_choices_whenever_the_song_is_at_the_same_place() {
    let input = numbered(40 * TENTH);
    let from =
        |beat: f64| pieces_back(&glitching(&input, 0.5).at(0, song_at(beat)).run(table::<Glitch>(), 40 * TENTH).0);
    // Beat 2 is ten pieces in. After the first five pieces there are as many to choose from.
    assert_eq!(from(0.0)[15..], from(2.0)[5..30]);
    assert_ne!(from(0.0)[5..30], from(2.0)[5..30]);
}

/// A tape stop that takes half a second, switched on between two frames.
fn stopping(input: &[f32], on: usize, off: usize) -> Play<'_> {
    let play = Play { input, ..Play::new(table::<TapeStop>()) }.set(tape_stop::SLOW_DOWN, 500.0);
    play.turn(on, tape_stop::STOP, 1.0).turn(off, tape_stop::STOP, 0.0)
}

#[test]
fn a_tape_stop_slows_the_sound_down_to_a_stop_and_lets_it_go_on() {
    let input = numbered(48_000);
    let (heard, _) = stopping(&input, 6400, 38_400).run(table::<TapeStop>(), 48_000);
    assert_eq!(heard[..6400], input[..6400], "until it is switched on, the sound is untouched");
    // It slows down evenly, so half way through the time it runs at half speed, and it has
    // played three quarters of what came in.
    let half_way = 6400 + 12_000;
    assert!((heard[half_way] - (6400.0 + 9000.0)).abs() < 2.0, "{}", heard[half_way]);
    assert!((heard[half_way + 1] - heard[half_way] - 0.5).abs() < 0.01);
    assert!(heard[6400 + 24_100..38_400].iter().all(|x| *x == 0.0), "stopped");
    assert_eq!(heard[38_400 + 100..], input[38_400 + 100..], "and back at once");
}

#[test]
fn a_tape_stop_can_take_its_time_to_start_again() {
    let input = numbered(72_000);
    let play = stopping(&input, 0, 38_400).set(tape_stop::START_UP, 500.0);
    let (heard, _) = play.run(table::<TapeStop>(), 72_000);
    // From the sound of now, at half speed half way through.
    let half_way = 38_400 + 12_000;
    assert!((heard[half_way] - (38_400.0 + 3000.0)).abs() < 2.0, "{}", heard[half_way]);
    assert!((heard[half_way + 1] - heard[half_way] - 0.5).abs() < 0.01);
    let there = 38_400 + 24_000 + 100;
    assert_eq!(heard[there..], input[there..], "up to speed, it jumps to where the sound has got to");
}

#[test]
fn the_live_effects_never_click() {
    let input = tone_for(2.0, 110.0, 1.0);
    let on = |play: Play<'static>, switch: usize| play.turn(20_000, switch, 1.0).turn(60_000, switch, 0.0);
    let of = |table: &'static ModuleTable, play: Play<'static>| Play { input: &input, ..play }.run(table, 96_000).0;
    let sounds = [
        of(table::<Repeat>(), on(Play::new(table::<Repeat>()).set(repeat::PIECE, 37.0), repeat::REPEAT)),
        of(table::<Glitch>(), Play::new(table::<Glitch>()).set(glitch::PIECE, 37.0).set(glitch::CHANCE, 1.0)),
        of(table::<TapeStop>(), on(Play::new(table::<TapeStop>()), tape_stop::STOP)),
    ];
    // The tone itself moves by 0.015 from one frame to the next, and a join by as much as a
    // 48th of the way from its top to its bottom.
    for sound in sounds {
        assert!(biggest_step(&sound) < 0.075, "{}", biggest_step(&sound));
    }
}

// ---- The characters of the delay

/// A short burst of hiss, and then silence.
fn a_burst_of_hiss(frames: usize) -> Vec<f32> {
    let mut sound = hiss(960);
    sound.resize(frames, 0.0);
    sound
}

/// The stretch of a sound where echo number `n` of `echo()` is: 100 ms from where it starts.
fn echo_at(sound: &[f32], n: usize) -> &[f32] {
    &sound[n * 4800..(n + 1) * 4800]
}

#[test]
fn the_tape_character_wears_each_echo_more_than_the_last() {
    let input = a_burst_of_hiss(24_000);
    let heard = |tape: f32| Play { input: &input, ..echo() }.set(delay::TAPE, tape).set(delay::WEAR, 1.0);
    let (plain, _) = heard(0.0).set(delay::WOBBLE, 0.0).run(table::<Delay>(), 24_000);
    let (worn, _) = heard(1.0).set(delay::WOBBLE, 0.0).run(table::<Delay>(), 24_000);
    let dullness = |sound: &[f32], n: usize| brightness(echo_at(sound, n)) / brightness(echo_at(&input, 0));
    assert!(
        dullness(&plain, 1) > 0.99 && dullness(&plain, 3) > 0.9,
        "with no character an echo is all but as it went in"
    );
    assert!(dullness(&worn, 1) < 0.5, "the first echo has lost its top: {}", dullness(&worn, 1));
    assert!(dullness(&worn, 3) < 0.7 * dullness(&worn, 1), "and the third has lost more");
}

#[test]
fn tape_wear_squashes_the_loud_parts_of_an_echo_and_leaves_the_quiet_ones() {
    let echoed = |level: f32| {
        let mut input = tone(441.0, level);
        input.resize(24_000, 0.0);
        let play = Play { input: &input, ..echo() }.set(delay::TIME, 250.0).set(delay::TAPE, 1.0).set(delay::MIX, 1.0);
        peak(&play.set(delay::WOBBLE, 0.0).run(table::<Delay>(), 24_000).0[12_000..21_600]) / level
    };
    assert!(echoed(0.01) > 0.95, "a quiet sound comes back as loud as it went in: {}", echoed(0.01));
    assert!(echoed(1.0) < 0.5, "a loud one is held down: {}", echoed(1.0));
}

#[test]
fn the_wobble_of_the_tape_character_bends_the_pitch_of_the_echoes() {
    let input = tone_for(2.0, 1000.0, 1.0);
    let lengths = |wobble: f32| {
        let play = Play { input: &input, ..echo() }.set(delay::TAPE, 1.0).set(delay::WEAR, 0.0).set(delay::MIX, 1.0);
        waves(&play.set(delay::FEEDBACK, 0.0).set(delay::WOBBLE, wobble).run(table::<Delay>(), 96_000).0)
    };
    // A tone of 1000 Hz has waves of 48 frames.
    assert_eq!(lengths(0.0), (48, 48), "with no wobble the pitch is steady");
    let (shortest, longest) = lengths(1.0);
    assert!(shortest < 48 && longest > 48, "with it the waves get shorter and longer: {shortest} to {longest}");
}

#[test]
fn the_digital_character_breaks_each_echo_up_more_than_the_last() {
    // A second of a tone, echoed every second.
    let mut input = tone_for(1.0, 441.0, 0.8);
    input.resize(192_000, 0.0);
    let play =
        || Play { input: &input, ..echo() }.set(delay::TIME, 1000.0).set(delay::FEEDBACK, 0.9).set(delay::MIX, 1.0);
    let (plain, _) = play().run(table::<Delay>(), 192_000);
    let (broken, _) = play().set(delay::DIGITAL, 1.0).set(delay::GLITCH, 0.3).run(table::<Delay>(), 192_000);
    let echo = |sound: &[f32], n: usize| sound[n * 48_000..(n + 1) * 48_000].to_vec();

    // A lower rate: each reading of the sound is held for more frames than one.
    let held = |sound: &[f32]| sound.windows(2).filter(|w| w[0] == w[1] && w[0] != 0.0).count();
    assert_eq!(held(&echo(&plain, 1)), 0);
    assert!(
        held(&echo(&broken, 1)) > 20_000,
        "{} frames of the first echo repeat the one before",
        held(&echo(&broken, 1))
    );
    // Fewer bits: fewer steps of loudness.
    let steps = |sound: &[f32]| sound.iter().map(|x| x.to_bits()).collect::<std::collections::HashSet<_>>().len();
    assert!(steps(&echo(&broken, 1)) < steps(&echo(&plain, 1)) / 4);
    // How far an echo is from the sound as it went in, scaled to match.
    let off = |sound: &[f32], n: usize| {
        let (was, echo) = (&input[..48_000], echo(sound, n));
        let scale = echo.iter().zip(was).map(|(e, w)| e * w).sum::<f32>() / was.iter().map(|w| w * w).sum::<f32>();
        loudness(&echo.iter().zip(was).map(|(e, w)| e - scale * w).collect::<Vec<_>>()) / loudness(&echo).max(1e-9)
    };
    assert!(off(&plain, 3) < 0.05, "with no character the third echo is the sound, only quieter: {}", off(&plain, 3));
    let (first, third) = (off(&broken, 1), off(&broken, 3));
    assert!(
        first > 0.05 && third > 1.3 * first,
        "broken up, the third is further from it than the first: {first}, {third}"
    );
}

#[test]
fn an_echo_with_the_digital_character_wears_away_to_nothing_however_much_is_fed_back() {
    // A short tone, echoed 50 times a second with as much fed back as there can be.
    let mut input = tone_for(0.2, 441.0, 0.8);
    input.resize(480_000, 0.0);
    let play =
        || Play { input: &input, ..echo() }.set(delay::TIME, 20.0).set(delay::FEEDBACK, 0.95).set(delay::MIX, 1.0);
    for glitch in [0.0, 0.4, 1.0] {
        let (left, _) = play().set(delay::DIGITAL, 1.0).set(delay::GLITCH, glitch).run(table::<Delay>(), 480_000);
        assert!(peak(&left[..96_000]) > 0.1, "glitch {glitch}: there are echoes");
        assert_eq!(peak(&left[432_000..]), 0.0, "glitch {glitch}: 9 seconds on, nothing is left");
    }
}

#[test]
fn with_every_character_on_and_all_that_can_be_fed_back_a_delay_still_dies_away() {
    let mut input = hiss(24_000);
    input.resize(480_000, 0.0);
    let mut play = Play { input: &input, ..echo() }.set(delay::TIME, 20.0).set(delay::FEEDBACK, 0.95);
    for character in [delay::TAPE, delay::DIGITAL, delay::DUB, delay::DUCK, delay::REVERSE] {
        play = play.set(character, 1.0);
    }
    for (wear, glitch, duller, wetter) in [(0.0, 0.0, 0.0, 1.0), (1.0, 1.0, 1.0, 1.0), (0.0, 1.0, 0.0, 0.0)] {
        let turned = [(delay::WEAR, wear), (delay::GLITCH, glitch), (delay::DULLER, duller), (delay::WETTER, wetter)];
        let mut play = Play { input: &input, params: play.params.clone(), ..echo() }.set(delay::MIX, 1.0);
        for (param, value) in turned {
            play = play.set(param, value);
        }
        let (left, right) = play.run(table::<Delay>(), 480_000);
        let loudest = peak(&left).max(peak(&right));
        assert!(loudest <= 1.0, "{turned:?}: no echo is louder than the sound was: {loudest}");
        assert!(peak(&left[432_000..]) < 1e-3, "{turned:?}: 9 seconds on it has died away");
    }
}

#[test]
fn at_its_worst_the_digital_character_drops_pieces_out_and_plays_others_twice() {
    let input = tone_for(2.0, 441.0, 0.8);
    let play = Play { input: &input, ..echo() }.set(delay::FEEDBACK, 0.0).set(delay::MIX, 1.0);
    let (left, _) = play.set(delay::DIGITAL, 1.0).set(delay::GLITCH, 1.0).run(table::<Delay>(), 96_000);
    // Pieces are 60 ms long. Half of them are not played as they came: about a third of those are left out.
    // The first echo starts 100 ms in, and a piece starts there too.
    let pieces: Vec<f32> = left[4800..].as_chunks::<2880>().0.iter().map(|piece| loudness(&piece[480..2400])).collect();
    let dropped = pieces.iter().filter(|level| **level < 0.01).count();
    assert!((2..12).contains(&dropped), "{dropped} of {} pieces were left out", pieces.len());
    assert!(pieces.iter().filter(|level| **level > 0.4).count() > pieces.len() / 2, "and most of the rest is there");
}

#[test]
fn the_dub_character_makes_each_echo_duller_and_wetter_than_the_last() {
    let input = click(24_000);
    let dub = |duller: f32, wetter: f32| {
        let play = Play { input: &input, ..echo() }.set(delay::DUB, 1.0).set(delay::MIX, 1.0);
        play.set(delay::DULLER, duller).set(delay::WETTER, wetter).run(table::<Delay>(), 24_000).0
    };
    // Duller: a click that has lost its top is spread out and low.
    let duller = dub(1.0, 0.0);
    assert!(peak(echo_at(&duller, 1)) < 0.2, "the first echo: {}", peak(echo_at(&duller, 1)));
    assert!(peak(echo_at(&duller, 2)) < 0.3 * peak(echo_at(&duller, 1)), "the second is duller still");
    // Wetter: a click is smeared out over the tens of milliseconds after it.
    let after = |sound: &[f32], n: usize| loudness(&echo_at(sound, n)[240..]) / loudness(echo_at(sound, n));
    let wetter = dub(0.0, 0.4);
    assert_eq!(after(&dub(0.0, 0.0), 1), 0.0, "with neither, the echo of a click is a click");
    assert!(after(&wetter, 1) > 0.2, "the first echo has a smear after it: {}", after(&wetter, 1));
    assert!(
        after(&wetter, 2) > 1.2 * after(&wetter, 1),
        "and the second has more of it: {} then {}",
        after(&wetter, 1),
        after(&wetter, 2)
    );
}

#[test]
fn the_duck_character_turns_the_echoes_down_while_there_is_sound_and_lets_them_up_in_the_gaps() {
    // A second of sound, and then a second of nothing.
    let mut input = tone_for(1.0, 441.0, 0.5);
    input.resize(96_000, 0.0);
    let play = |duck: f32| {
        let play = Play { input: &input, ..echo() }.set(delay::FEEDBACK, 0.8).set(delay::MIX, 1.0);
        play.set(delay::DUCK, duck).set(delay::DUCK_AMOUNT, 1.0).set(delay::DUCK_RELEASE, 100.0)
    };
    let (plain, _) = play(0.0).run(table::<Delay>(), 96_000);
    let (ducked, _) = play(1.0).run(table::<Delay>(), 96_000);
    assert!(peak(&plain[24_000..48_000]) > 0.5);
    assert!(peak(&ducked[24_000..48_000]) < 0.01, "while the sound goes in, its echoes are held down");
    let (plain, ducked) = (peak(&plain[57_600..62_400]), peak(&ducked[57_600..62_400]));
    assert!(ducked > 0.9 * plain, "200 ms after it stops, they are up again: {ducked} against {plain}");
}

#[test]
fn the_amount_of_the_duck_character_is_how_far_the_echoes_are_turned_down() {
    let input = tone_for(1.0, 441.0, 0.5);
    let echoes = |amount: f32| {
        let play = Play { input: &input, ..echo() }.set(delay::FEEDBACK, 0.0).set(delay::MIX, 1.0);
        peak(&play.set(delay::DUCK, 1.0).set(delay::DUCK_AMOUNT, amount).run(table::<Delay>(), 48_000).0[24_000..])
    };
    assert!((echoes(0.5) - 0.25).abs() < 0.01 && (echoes(0.0) - 0.5).abs() < 0.01);
}

#[test]
fn the_duck_character_can_listen_to_the_key_input_of_the_delay() {
    let (input, voice) = (click(48_000), tone_for(1.0, 220.0, 0.5));
    let play =
        || Play { input: &input, ..echo() }.set(delay::MIX, 1.0).set(delay::DUCK, 1.0).set(delay::DUCK_AMOUNT, 1.0);
    let to_the_key = Play { key: &voice, ..play() }.set(delay::DUCK_TO, 1.0);
    assert!(peak(&to_the_key.run(table::<Delay>(), 48_000).0) < 0.01, "the echoes of the click duck under the voice");
    let to_itself = Play { key: &voice, ..play() };
    assert!(peak(&to_itself.run(table::<Delay>(), 48_000).0) > 0.9, "set to its own input, the click is all it hears");
}

/// A tenth of a second of a tone that swells from nothing to full level.
fn a_swell() -> Vec<f32> {
    tone(441.0, 1.0).iter().take(4800).enumerate().map(|(i, x)| x * i as f32 / 4800.0).collect()
}

#[test]
fn the_reverse_character_plays_each_echo_backwards() {
    let mut input = a_swell();
    input.resize(24_000, 0.0);
    let play = |reverse: f32| {
        let play = Play { input: &input, ..echo() }.set(delay::FEEDBACK, 0.0).set(delay::MIX, 1.0);
        play.set(delay::REVERSE, reverse).run(table::<Delay>(), 24_000).0
    };
    let starts_and_ends = |sound: &[f32]| (peak(&sound[5280..6240]), peak(&sound[8160..9120]));
    let (start, end) = starts_and_ends(&play(0.0));
    assert!(start < 0.35 && end > 0.65, "forwards, the echo swells as the sound did");
    let (start, end) = starts_and_ends(&play(1.0));
    assert!(start > 0.65 && end < 0.35, "backwards, it starts loud and dies away: {start} to {end}");
}

#[test]
fn the_reverse_amount_fades_between_the_echo_forwards_and_backwards() {
    // A click a quarter of the way into the first 100 ms comes back at the same place in
    // the next 100 ms forwards, and three quarters of the way in backwards.
    let mut input = vec![0.0; 24_000];
    input[1200] = 1.0;
    let play = |amount: f32| {
        let play = Play { input: &input, ..echo() }.set(delay::FEEDBACK, 0.0).set(delay::MIX, 1.0);
        play.set(delay::REVERSE, 1.0).set(delay::BACKWARDS, amount).run(table::<Delay>(), 24_000).0
    };
    let (forwards, backwards) = (6000, 8399);
    let only_backwards = play(1.0);
    assert!(only_backwards[forwards] == 0.0 && (only_backwards[backwards] - 1.0).abs() < 0.001);
    let both = play(0.5);
    assert!((both[forwards] - 0.5).abs() < 0.001 && (both[backwards] - 0.5).abs() < 0.001, "both at once");
}

#[test]
fn switching_a_character_of_the_delay_on_or_off_while_sound_plays_does_not_click() {
    // A tone of 220 Hz at full level moves by 0.029 from one frame to the next.
    let input = tone_for(2.0, 220.0, 1.0);
    for character in [delay::TAPE, delay::DUB, delay::DUCK, delay::REVERSE] {
        let play = Play { input: &input, ..echo() }.set(delay::MIX, 1.0).set(delay::FEEDBACK, 0.3);
        let (left, _) = play.turn(33_333, character, 1.0).turn(66_666, character, 0.0).run(table::<Delay>(), 96_000);
        let step = biggest_step(&left[24_000..]);
        assert!(step < 0.08, "character {character}: the biggest step from one frame to the next was {step}");
    }
}

// ---- The types of the reverb

const TYPES: [(usize, &str); 10] = [
    (reverb::ROOM, "room"),
    (reverb::CHAMBER, "chamber"),
    (reverb::HALL, "hall"),
    (reverb::PLATE, "plate"),
    (reverb::SPRING, "spring"),
    (reverb::CLOUD, "cloud"),
    (reverb::SHIMMER, "shimmer"),
    (reverb::BLOOM, "bloom"),
    (reverb::DUNGEON, "dungeon"),
    (reverb::CAVERN, "cavern"),
];

/// Only the space of one type, with nothing that belongs to the type turned up.
fn space(kind: usize) -> Play<'static> {
    room(1000.0).set(reverb::TYPE, kind as f32).set(reverb::CHARACTER, 0.0)
}

/// What a space makes of a click.
fn answer(play: Play, frames: usize) -> Vec<f32> {
    let input = click(frames);
    Play { input: &input, ..play }.run(table::<Reverb>(), frames).0
}

/// The frame at which a space first answers a click.
fn answers_at(play: Play) -> usize {
    answer(play, 24_000).iter().position(|x| x.abs() > 1e-6).unwrap()
}

#[test]
fn the_reverb_has_ten_types_and_a_new_one_is_a_hall() {
    let about = &table::<Reverb>().descriptor.params.as_slice()[reverb::TYPE];
    let names: Vec<&str> = about.labels.as_slice().iter().map(|label| label.as_str()).collect();
    assert_eq!(names, TYPES.map(|(_, name)| name));
    assert_eq!(about.default as usize, reverb::HALL);
}

#[test]
fn the_plain_types_of_reverb_die_away_over_the_decay_time() {
    for (kind, name) in &TYPES[..5] {
        let left = answer(space(*kind), 96_000);
        let over_100_ms_from = |start: usize| loudness(&left[start..start + 4800]);
        let fell = 20.0 * (over_100_ms_from(57_600) / over_100_ms_from(9600)).log10();
        assert!((-68.0..-52.0).contains(&fell), "{name}: 60 dB down a second later, and it fell {fell} dB");
    }
}

#[test]
fn every_type_of_reverb_gives_a_steady_sound_back_about_as_loud_as_it_went_in() {
    let input = hiss(144_000);
    for (kind, name) in TYPES {
        let play = Play { input: &input, ..Play::new(table::<Reverb>()) }.set(reverb::TYPE, kind as f32);
        let (left, _) = play.set(reverb::MIX, 1.0).run(table::<Reverb>(), 144_000);
        let lifted = 20.0 * (loudness(&left[96_000..]) / loudness(&input)).log10();
        assert!(lifted.abs() < 5.0, "{name}: it came out {lifted} dB up");
    }
}

#[test]
fn each_type_of_space_has_its_own_size_and_the_size_setting_makes_it_smaller_or_bigger() {
    // With no first reflections, a space first answers after its shortest echo.
    let room = answers_at(space(reverb::ROOM));
    let hall = answers_at(space(reverb::HALL));
    assert_eq!(hall, 1214, "the hall: 25 ms");
    assert!(room < hall / 2, "a room is much smaller: {room}");
    assert_eq!(answers_at(space(reverb::HALL).set(reverb::SIZE, 1.0)), 2 * hall + 1, "at its biggest, twice as far");
    assert_eq!(answers_at(space(reverb::HALL).set(reverb::SIZE, 0.0)), hall / 2, "at its smallest, half");
}

#[test]
fn the_character_of_a_room_a_chamber_a_hall_and_a_plate_is_how_strong_the_first_reflections_are() {
    for (kind, first_ms) in [(reverb::ROOM, 3.1), (reverb::CHAMBER, 5.3), (reverb::HALL, 13.1), (reverb::PLATE, 1.1)] {
        let at = (first_ms * 48.0) as usize;
        let reflection = |character: f32| {
            let left = answer(space(kind).set(reverb::CHARACTER, character), 4800);
            peak(&left[at - 2..at + 3])
        };
        assert_eq!(reflection(0.0), 0.0, "type {kind}: with none, nothing comes back that soon");
        assert!(reflection(1.0) > 0.2, "type {kind}: the first one comes {first_ms} ms after the sound");
        assert!((reflection(0.5) / reflection(1.0) - 0.5).abs() < 0.01, "type {kind}: half way, half as strong");
    }
}

#[test]
fn a_room_has_stronger_first_reflections_than_a_hall_and_they_come_sooner() {
    let first = |kind: usize| {
        let left = answer(space(kind).set(reverb::CHARACTER, 1.0), 4800);
        let at = left.iter().position(|x| x.abs() > 1e-6).unwrap();
        (at, left[at].abs())
    };
    let ((room_at, room), (hall_at, hall)) = (first(reverb::ROOM), first(reverb::HALL));
    assert!(room_at < hall_at / 3 && room > 2.0 * hall);
}

/// How much of the 50 ms after a space first answers a click has an echo in it: sound that
/// is louder than a tenth of the loudest. The low end of the click comes back later and
/// slowly, and it is far quieter than that.
fn filled(kind: usize) -> f32 {
    let left = answer(space(kind), 9600);
    let from = left.iter().position(|x| x.abs() > 1e-6).unwrap();
    let most = peak(&left[from..from + 2400]);
    left[from..from + 2400].iter().filter(|x| x.abs() > 0.1 * most).count() as f32 / 2400.0
}

#[test]
fn a_plate_and_a_chamber_are_dense_from_the_start_and_a_hall_is_slow_to_build() {
    let (hall, chamber, plate) = (filled(reverb::HALL), filled(reverb::CHAMBER), filled(reverb::PLATE));
    assert!(hall < 0.3, "a hall starts as a few echoes that are far apart: {hall}");
    assert!(chamber > 2.0 * hall && plate > 2.0 * hall, "hall {hall}, chamber {chamber}, plate {plate}");
}

/// How bright the tail of a space is, half a second after half a second of hiss.
fn tone_of(play: Play) -> f32 {
    let mut input = hiss(24_000);
    input.resize(72_000, 0.0);
    brightness(&Play { input: &input, ..play }.run(table::<Reverb>(), 72_000).0[48_000..])
}

#[test]
fn a_plate_is_bright_a_chamber_is_warm_and_a_spring_is_narrow_in_tone() {
    let of = |kind: usize| tone_of(space(kind).set(reverb::DAMP, 0.4));
    let (chamber, hall, plate) = (of(reverb::CHAMBER), of(reverb::HALL), of(reverb::PLATE));
    assert!(plate > 1.15 * hall, "plate {plate} against hall {hall}");
    assert!(chamber < 0.9 * hall, "chamber {chamber} against hall {hall}");

    // A spring has no top: what it makes of hiss is dull from the start.
    let steady = |kind: usize| {
        let input = hiss(48_000);
        brightness(&Play { input: &input, ..space(kind) }.run(table::<Reverb>(), 48_000).0[24_000..])
    };
    let (spring, hall) = (steady(reverb::SPRING), steady(reverb::HALL));
    assert!(spring < 0.5 * hall, "spring {spring} against hall {hall}");

    // And a spring has no bottom: a low tone that rings on in a hall is all but gone in a spring.
    let low = |kind: usize| {
        let input = tone_for(1.0, 50.0, 1.0);
        peak(&Play { input: &input, ..space(kind) }.run(table::<Reverb>(), 48_000).0[24_000..])
    };
    assert!(low(reverb::SPRING) < 0.4 * low(reverb::HALL));
}

#[test]
fn the_character_of_a_spring_is_how_much_it_drips() {
    // The drip of a spring spreads a sound out in time: the low end comes first, and the
    // part near 4 kHz tens of milliseconds after it.
    let answers = |character: f32| answer(space(reverb::SPRING).set(reverb::CHARACTER, character), 9600);
    // The middle, in frames, of where the part of a sound around 3.5 kHz is.
    let high_part_is_at = |sound: &[f32]| {
        let mut around = noot_dsp::Filter::default();
        around.set(3500.0, 0.8, RATE as f32);
        let high: Vec<f32> = sound.iter().map(|x| around.next(*x)[noot_dsp::BAND].powi(2)).collect();
        high.iter().enumerate().map(|(i, x)| i as f32 * x).sum::<f32>() / high.iter().sum::<f32>()
    };
    let (dry, dripping) = (answers(0.0), answers(1.0));
    let later = high_part_is_at(&dripping) - high_part_is_at(&dry);
    assert!(later > 480.0, "the high part comes more than 10 ms later: {later} frames");
}

/// How much the level of a steady tone wavers once the space has settled: its lowest
/// against its highest over tenths of a second.
fn wavers(play: Play) -> f32 {
    let input = tone_for(4.0, 1000.0, 0.5);
    let left = Play { input: &input, ..play }.set(reverb::DECAY, 400.0).run(table::<Reverb>(), 192_000).0;
    let levels: Vec<f32> = left[96_000..].chunks(4800).map(peak).collect();
    1.0 - levels.iter().copied().fold(f32::MAX, f32::min) / levels.iter().copied().fold(0.0, f32::max)
}

#[test]
fn movement_keeps_a_space_from_standing_still_and_a_cloud_moves_by_itself() {
    assert!(wavers(space(reverb::HALL)) < 0.002, "a hall with no movement is the same from one moment to the next");
    assert!(wavers(space(reverb::HALL).set(reverb::MOVEMENT, 1.0)) > 0.05);
    assert!(wavers(space(reverb::CLOUD)) > 0.05, "a cloud moves with none set");
}

#[test]
fn a_cloud_is_a_huge_space_and_its_character_is_how_smeared_it_is() {
    assert!(answers_at(space(reverb::CLOUD)) > answers_at(space(reverb::HALL)));
    // How loud the loudest frame of what comes back is against all of it: a smeared sound has no spikes.
    let spiky = |character: f32| {
        let left = answer(space(reverb::CLOUD).set(reverb::CHARACTER, character), 24_000);
        peak(&left) / loudness(&left)
    };
    assert!(spiky(1.0) < 0.6 * spiky(0.0), "{} against {}", spiky(1.0), spiky(0.0));
}

#[test]
fn the_tail_of_a_shimmer_climbs_an_octave_as_it_rings() {
    // A short note of 440 Hz that fades in and out, and then what is an octave above it in
    // the tail a second later.
    let mut input: Vec<f32> = tone_for(0.3, 440.0, 1.0);
    for (i, x) in input.iter_mut().enumerate() {
        *x *= (i.min(14_400 - i) as f32 / 2400.0).min(1.0);
    }
    input.resize(96_000, 0.0);
    let octave_up = |kind: usize, character: f32| {
        let play = Play { input: &input, ..space(kind) }.set(reverb::DECAY, 6000.0).set(reverb::CHARACTER, character);
        let left = play.run(table::<Reverb>(), 96_000).0;
        // A space rings at the pitches of its own echoes that are nearest to the note.
        let around = |hz: usize| (hz - 20..=hz + 20).map(|hz| level_at(&left[48_000..], hz as f32)).fold(0.0, f32::max);
        around(880) / around(440)
    };
    let (hall, none) = (octave_up(reverb::HALL, 1.0), octave_up(reverb::SHIMMER, 0.0));
    assert!(hall < 0.01, "a hall rings at the pitch of the note and nowhere else: {hall}");
    assert!(none < 0.01, "and so does a shimmer with nothing fed back: {none}");
    let (some, all) = (octave_up(reverb::SHIMMER, 0.5), octave_up(reverb::SHIMMER, 1.0));
    assert!(some > 0.03 && all > 1.5 * some, "the more is fed back, the more of the octave: {some} and {all}");
}

#[test]
fn a_shimmer_with_everything_fed_back_and_the_longest_decay_does_not_run_away() {
    let mut input = hiss(96_000);
    input.resize(480_000, 0.0);
    let play =
        Play { input: &input, ..space(reverb::SHIMMER) }.set(reverb::DECAY, 20_000.0).set(reverb::CHARACTER, 1.0);
    let left = play.run(table::<Reverb>(), 480_000).0;
    assert!(left.iter().all(|x| x.is_finite()));
    let (while_it_plays, at_the_end) = (loudness(&left[48_000..96_000]), loudness(&left[432_000..]));
    assert!(at_the_end < while_it_plays, "8 seconds on it is dying away: {at_the_end} against {while_it_plays}");
}

/// The tenth of a second in which what a space makes of a click is loudest.
fn loudest_at(play: Play) -> usize {
    let left = answer(play.set(reverb::DECAY, 3000.0), 144_000);
    let levels: Vec<f32> = left.chunks(4800).map(loudness).collect();
    (0..levels.len()).max_by(|a, b| levels[*a].total_cmp(&levels[*b])).unwrap()
}

#[test]
fn a_bloom_swells_up_after_the_note_for_as_long_as_its_character_says() {
    assert!(loudest_at(space(reverb::HALL)) <= 1, "a hall is loudest at once");
    // Half way the swell takes 320 ms, and right up it takes 2 seconds.
    let (short, long) = (
        loudest_at(space(reverb::BLOOM).set(reverb::CHARACTER, 0.5)),
        loudest_at(space(reverb::BLOOM).set(reverb::CHARACTER, 1.0)),
    );
    assert!((2..=5).contains(&short), "it was loudest {short} tenths of a second in");
    assert!((15..=24).contains(&long), "it was loudest {long} tenths of a second in");
}

#[test]
fn the_low_cut_of_a_reverb_keeps_the_low_end_out_of_the_space() {
    let low = |low_cut: f32| {
        let input = tone_for(1.0, 60.0, 1.0);
        let play = Play { input: &input, ..space(reverb::HALL) }.set(reverb::LOW_CUT, low_cut);
        peak(&play.run(table::<Reverb>(), 48_000).0[24_000..])
    };
    assert!(low(600.0) < 0.15 * low(20.0), "{} against {}", low(600.0), low(20.0));
}

#[test]
fn changing_the_type_of_a_reverb_fades_from_one_space_to_the_other() {
    // A note that stops after half a second, in a hall that rings for ten. A second in, the type is changed.
    let mut input = tone_for(0.5, 220.0, 1.0);
    input.resize(96_000, 0.0);
    let play = Play { input: &input, ..space(reverb::HALL) }.set(reverb::DECAY, 10_000.0);
    let (left, _) = play.turn(48_000, reverb::TYPE, reverb::PLATE as f32).run(table::<Reverb>(), 96_000);

    let before = peak(&left[43_200..48_000]);
    assert!(before > 0.1, "the hall is still ringing");
    assert!(peak(&left[48_064..49_000]) > 0.8 * before, "just after the change it is all but as loud");
    let fading = peak(&left[52_800..57_600]);
    assert!(fading < 0.8 * before && fading > 0.02 * before, "then it fades: {fading} against {before}");
    assert!(
        peak(&left[67_200..]) < 0.001 * before,
        "and is gone, though the hall would have rung on: nothing went into the plate"
    );
    let (steps_before, steps_after) = (biggest_step(&left[40_000..48_000]), biggest_step(&left[48_000..]));
    assert!(
        steps_after < 1.05 * steps_before,
        "with no click: no bigger a step from one frame to the next than before"
    );
}

#[test]
fn a_new_type_of_reverb_takes_up_the_sound_that_is_playing() {
    let input = tone_for(2.0, 220.0, 0.5);
    let play = Play { input: &input, ..space(reverb::HALL) };
    let (left, _) = play.turn(48_000, reverb::TYPE, reverb::ROOM as f32).run(table::<Reverb>(), 96_000);
    assert!(peak(&left[86_400..]) > 0.05, "a second after the change the room is answering");
    assert!(biggest_step(&left) < 0.08, "with no click: {}", biggest_step(&left));
}

#[test]
fn a_hall_with_no_first_reflections_no_movement_and_no_low_cut_is_the_reverb_as_it_was() {
    // What the reverb was before it had types: eight echoes a side, of these lengths at
    // 48 kHz, and nothing before the shortest of them.
    let left = answer(space(reverb::HALL), 2000);
    let echoes: Vec<usize> = (0..2000).filter(|i| left[*i] != 0.0).collect();
    assert_eq!(echoes[0], 1214);
    assert!(left[..1214].iter().all(|x| *x == 0.0));
}

// ---- The low end of the reverb

/// A low note of half a second in a space, and nothing else to hear but the space.
fn low_note_in(kind: usize, hz: f32) -> Vec<f32> {
    let mut note = tone_for(0.5, hz, 0.5);
    let frames = note.len();
    for (i, x) in note.iter_mut().enumerate() {
        *x *= (i.min(frames - i) as f32 / 480.0).min(1.0);
    }
    note.resize(120_000, 0.0);
    let play = Play::new(table::<Reverb>()).set(reverb::TYPE, kind as f32).set(reverb::MIX, 1.0);
    Play { input: &note, ..play }.run(table::<Reverb>(), 120_000).0
}

/// How far from the note, in cents, the pitch is at which the space rings loudest after
/// the note: from a quarter of a second after it, for a second and a half. It looks from
/// an octave below the note to an octave above, in steps of 10 cents.
fn rings_off_the_note(kind: usize, hz: f32) -> f32 {
    let tail = &low_note_in(kind, hz)[36_000..108_000];
    let cents = |step: i32| step as f32 * 10.0;
    let loudest = (-120..=120).max_by(|a, b| {
        let level = |step: &i32| level_at(tail, hz * 2f32.powf(cents(*step) / 1200.0));
        level(a).total_cmp(&level(b))
    });
    cents(loudest.unwrap())
}

#[test]
fn a_low_note_rings_on_in_a_space_at_its_own_pitch() {
    // The echoes of a space ring only at the pitches that fit their lengths. The echoes of
    // a room are 11 to 17 ms long, so the lowest pitch that any of them rings at is 60 Hz.
    // A bass note below that rang on up to an octave too high, as a struck piece of metal
    // does. Now the low end goes round long echoes of its own, and stays where it was.
    let bass_notes = [32.7, 41.2, 49.0, 55.0, 65.4];
    for (kind, name) in [TYPES[reverb::ROOM], TYPES[reverb::CHAMBER], TYPES[reverb::HALL], TYPES[reverb::PLATE]] {
        for hz in bass_notes {
            let off = rings_off_the_note(kind, hz);
            assert!(off.abs() <= 100.0, "{name}: a note of {hz} Hz rings on {off} cents away");
        }
    }
}

#[test]
fn no_low_note_comes_back_from_a_space_much_louder_than_the_next() {
    // 24 notes a quarter tone apart, an octave from 41.2 Hz up, and how loud the tail of
    // each is. In the room it ran over 24 dB before the low end had echoes of its own.
    for (kind, name) in [TYPES[reverb::ROOM], TYPES[reverb::HALL]] {
        let tails = (0..24).map(|note| loudness(&low_note_in(kind, 41.2 * 2f32.powf(note as f32 / 24.0))[36_000..]));
        let in_db: Vec<f32> = tails.map(|level| 20.0 * level.log10()).collect();
        let quietest = in_db.iter().copied().fold(f32::MAX, f32::min);
        let loudest = in_db.iter().copied().fold(f32::MIN, f32::max);
        assert!(loudest - quietest < 15.0, "{name}: from {quietest} dB to {loudest} dB");
    }
}

/// Eighty tones at once between two frequencies, each at a place of its own in its turn.
fn band_of_tones(from: f32, to: f32, frames: usize) -> Vec<f32> {
    let mut seed = 5u32;
    let mut next = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as f32 / (1 << 24) as f32
    };
    let tones: Vec<(f32, f32)> = (0..80).map(|_| (from * (to / from).powf(next()), next())).collect();
    let at = |i: usize, hz: f32, turn: f32| (std::f32::consts::TAU * (hz * i as f32 / RATE as f32 + turn)).sin();
    (0..frames).map(|i| 0.03 * tones.iter().map(|(hz, turn)| at(i, *hz, *turn)).sum::<f32>()).collect()
}

#[test]
fn the_low_end_comes_out_of_a_space_about_as_loud_as_the_middle_does() {
    for (kind, name) in [TYPES[reverb::ROOM], TYPES[reverb::CHAMBER], TYPES[reverb::HALL], TYPES[reverb::PLATE]] {
        let lifted = |from: f32, to: f32| {
            let input = band_of_tones(from, to, 144_000);
            let play = Play::new(table::<Reverb>()).set(reverb::TYPE, kind as f32).set(reverb::MIX, 1.0);
            let left = Play { input: &input, ..play }.run(table::<Reverb>(), 144_000).0;
            20.0 * (loudness(&left[96_000..]) / loudness(&input)).log10()
        };
        let (low, middle) = (lifted(30.0, 110.0), lifted(300.0, 1000.0));
        assert!((low - middle).abs() < 3.0, "{name}: the low end {low} dB, the middle {middle} dB");
    }
}

#[test]
fn the_steps_of_a_bloom_give_the_sound_no_pitch_of_their_own() {
    // Half way, a bloom swells for 316 ms, in twelve steps. With even steps, one came every
    // 26.35 ms. A frequency that fits that time a whole number of times (a multiple of
    // 37.95 Hz) came back 20 dB louder than one that fits it a whole number of times and a
    // half: the bloom rang at 37.95 Hz. The steps are uneven now. This takes ninety of each,
    // because a space is by itself louder at some frequencies than at others.
    let input = hiss(240_000);
    let play = Play::new(table::<Reverb>()).set(reverb::TYPE, reverb::BLOOM as f32).set(reverb::MIX, 1.0);
    let left = Play { input: &input, ..play }.run(table::<Reverb>(), 240_000).0;
    let power_at =
        |fits: f32| level_at(&left[48_000..], 37.95 * fits).powi(2) / level_at(&input[48_000..], 37.95 * fits).powi(2);
    let whole: f32 = (10..100).map(|times| power_at(times as f32)).sum();
    let and_a_half: f32 = (10..100).map(|times| power_at(times as f32 + 0.5)).sum();
    let louder = 10.0 * (whole / and_a_half).log10();
    assert!(louder.abs() < 6.0, "the ones that fit a whole number of times are {louder} dB louder");
}

// ---- Dungeon and cavern

/// How loud the tail of a quarter of a second of hiss is between two frequencies, in dB,
/// in the quarter of a second from `seconds` on. The decay time is one second. The
/// character is at 0, so that no rumble swells under the tail.
fn tail_level(play: Play, (from, to): (f32, f32), seconds: f32) -> f32 {
    let mut burst = hiss(12_000);
    burst.resize(120_000, 0.0);
    let play = Play { input: &burst, ..play }.set(reverb::DECAY, 1000.0).set(reverb::CHARACTER, 0.0);
    let left = play.run(table::<Reverb>(), 120_000).0;
    let start = (seconds * RATE as f32) as usize;
    10.0 * power_between(&left[start..start + 12_000], from, to).log10()
}

const LOW_END: (f32, f32) = (100.0, 200.0);
const TOP: (f32, f32) = (1600.0, 3200.0);

/// A space of one type with nothing else to hear, and the settings as a new reverb has them.
fn only(kind: usize) -> Play<'static> {
    Play::new(table::<Reverb>()).set(reverb::TYPE, kind as f32).set(reverb::MIX, 1.0)
}

#[test]
fn in_a_dungeon_the_level_hardly_falls_and_the_top_dies_away() {
    // In a hall the low end falls 60 dB in the decay time, which is one second here.
    let fell_in_a_second = |kind: usize| tail_level(only(kind), LOW_END, 0.5) - tail_level(only(kind), LOW_END, 1.5);
    let (hall, dungeon) = (fell_in_a_second(reverb::HALL), fell_in_a_second(reverb::DUNGEON));
    assert!((52.0..68.0).contains(&hall), "the low end of a hall: {hall} dB in a second");
    assert!((10.0..20.0).contains(&dungeon), "that of a dungeon, a quarter of that: {dungeon} dB");

    // What takes a dungeon away is a low pass that closes as the tail rings: the top is
    // further below the low end the longer it rings. In a hall the two fall together.
    let top_is_below =
        |kind: usize, seconds: f32| tail_level(only(kind), LOW_END, seconds) - tail_level(only(kind), TOP, seconds);
    let (soon, later) = (top_is_below(reverb::DUNGEON, 0.5), top_is_below(reverb::DUNGEON, 1.0));
    assert!(soon > 15.0 && later > soon + 10.0, "{soon} dB after half a second, {later} dB after one");
    let hall = top_is_below(reverb::HALL, 1.0);
    assert!(hall < 8.0, "a hall: {hall} dB after a second");
}

#[test]
fn the_damping_of_a_dungeon_is_how_far_down_its_top_dies_away_in_the_decay_time() {
    // With no damping the top is what is above 4 kHz, and with all of it what is above 250 Hz.
    let middle = (400.0, 800.0);
    let after_the_decay_time = |damping: f32| tail_level(only(reverb::DUNGEON).set(reverb::DAMP, damping), middle, 1.0);
    let (none, all) = (after_the_decay_time(0.0), after_the_decay_time(1.0));
    assert!(none - all > 20.0, "the middle is still there with none ({none} dB) and gone with all ({all} dB)");
}

/// A note of 0.3 seconds, and silence after it to the end of two seconds. The note fades
/// in and out, so that it has no click with a low end of its own.
fn short_note(hz: f32) -> Vec<f32> {
    let mut note = tone_for(0.3, hz, 0.5);
    for (i, x) in note.iter_mut().enumerate() {
        *x *= (i.min(14_400 - i) as f32 / 1440.0).min(1.0);
    }
    note.resize(96_000, 0.0);
    note
}

/// How many dB the tail of a short note is louder from 1 second to 1.6 seconds than it was
/// just after the note, from 0.3 seconds to 0.5 seconds.
fn rises(kind: usize, character: f32, hz: f32) -> f32 {
    let note = short_note(hz);
    let left = Play { input: &note, ..only(kind) }.set(reverb::CHARACTER, character).run(table::<Reverb>(), 96_000).0;
    20.0 * (loudness(&left[48_000..76_800]) / loudness(&left[14_400..24_000])).log10()
}

#[test]
fn the_sub_bass_of_a_dungeon_swells_a_little_after_the_sound_and_that_of_a_cavern_a_lot() {
    // With the character at 0 there is no swell, and with it right up there is all of it.
    let swell_of = |kind: usize, hz: f32| rises(kind, 1.0, hz) - rises(kind, 0.0, hz);
    let (dungeon, cavern) = (swell_of(reverb::DUNGEON, 50.0), swell_of(reverb::CAVERN, 50.0));
    assert!((3.0..10.0).contains(&dungeon), "a dungeon: {dungeon} dB");
    assert!(cavern > 20.0, "a cavern: {cavern} dB");
    assert!(rises(reverb::CAVERN, 1.0, 50.0) > 6.0, "in a cavern the sub-bass is loudest a second after the note");
}

/// What the character of a dungeon or a cavern adds to a sound: the left side with the
/// character right up less the left side with none of it. For a sound with no low end,
/// what the character adds is the rumble.
fn rumble_at(rate: f64, kind: usize, sound: &[f32]) -> Vec<f32> {
    let space = |character: f32| {
        let play = Play { input: sound, rate, ..only(kind) }.set(reverb::CHARACTER, character);
        play.run(table::<Reverb>(), sound.len()).0
    };
    space(1.0).iter().zip(space(0.0)).map(|(with, without)| with - without).collect()
}

#[test]
fn a_sound_with_no_low_end_brings_a_rumble_that_swells_after_it() {
    // A note of 440 Hz has nothing below 80 Hz.
    let note = short_note(440.0);
    for (kind, name) in [(reverb::DUNGEON, "dungeon"), (reverb::CAVERN, "cavern")] {
        let rumble = rumble_at(RATE, kind, &note);
        let (sub_bass, middle) = (power_between(&rumble, 25.0, 80.0), power_between(&rumble, 160.0, 640.0));
        let lower = 10.0 * (sub_bass / middle).log10();
        assert!(lower > 30.0, "{name}: the rumble is {lower} dB stronger below 80 Hz than above 160 Hz");
        let rises = 20.0 * (loudness(&rumble[48_000..76_800]) / loudness(&rumble[..14_400])).log10();
        assert!(rises > 6.0, "{name}: it is {rises} dB louder a second after the note than during it");
    }
}

#[test]
fn the_rumble_of_a_dungeon_is_quieter_than_the_sound_and_that_of_a_cavern_is_louder() {
    // Four seconds of hiss, with the character right up. The rumble of the last two seconds
    // is measured against the hiss.
    let sound = hiss(192_000);
    let over_the_sound =
        |kind: usize| 20.0 * (loudness(&rumble_at(RATE, kind, &sound)[96_000..]) / loudness(&sound)).log10();
    let (dungeon, cavern) = (over_the_sound(reverb::DUNGEON), over_the_sound(reverb::CAVERN));
    assert!((-7.0..-1.0).contains(&dungeon), "a dungeon: {dungeon} dB");
    assert!((2.0..8.0).contains(&cavern), "a cavern: {cavern} dB");
}

#[test]
fn the_rumble_is_as_loud_at_a_higher_sample_rate() {
    // Eight seconds of a steady tone of 1 kHz. The rumble is measured from two seconds on.
    let loud_at = |rate: f64| {
        let turn = std::f32::consts::TAU * 1000.0 / rate as f32;
        let tone: Vec<f32> = (0..8 * rate as usize).map(|i| 0.5 * (turn * i as f32).sin()).collect();
        20.0 * loudness(&rumble_at(rate, reverb::CAVERN, &tone)[2 * rate as usize..]).log10()
    };
    let (usual, high) = (loud_at(48_000.0), loud_at(96_000.0));
    assert!((usual - high).abs() < 1.5, "{usual} dB at 48 kHz and {high} dB at 96 kHz");
}

#[test]
fn a_cavern_is_twice_as_big_as_the_biggest_hall() {
    let biggest_hall = answers_at(space(reverb::HALL).set(reverb::SIZE, 1.0));
    let cavern = answers_at(space(reverb::CAVERN));
    assert_eq!((biggest_hall, cavern), (2429, 4862), "the first echo comes back after 51 ms, and after 101 ms");
}

/// How far the left side of a steady tone in a space is above the right, in dB, for each
/// quarter of a second of ten seconds. The character is at 0: the rumble that it brings
/// in a cavern stays in the middle.
fn balance(play: Play) -> Vec<f32> {
    let input = tone_for(12.0, 440.0, 0.5);
    let play = Play { input: &input, ..play }.set(reverb::DECAY, 400.0).set(reverb::CHARACTER, 0.0);
    let (left, right) = play.run(table::<Reverb>(), 576_000);
    let sides = left[96_000..].chunks(12_000).zip(right[96_000..].chunks(12_000));
    sides.map(|(left, right)| 20.0 * (loudness(left) / loudness(right)).log10()).collect()
}

#[test]
fn the_echoes_of_a_cavern_wander_from_side_to_side() {
    let swings = |balance: &[f32]| {
        balance.iter().copied().fold(f32::MIN, f32::max) - balance.iter().copied().fold(f32::MAX, f32::min)
    };
    let hall = swings(&balance(only(reverb::HALL)));
    assert!(hall < 0.5, "in a hall a steady tone stays where it is: {hall} dB");
    let cavern = balance(only(reverb::CAVERN));
    assert!(swings(&cavern) > 12.0, "in a cavern it goes from one side to the other: {} dB", swings(&cavern));

    // With no movement set, an echo goes there and back in 5 seconds: the tone changes
    // sides four times in ten seconds. With the movement right up it takes 1.5 seconds.
    let changes_sides = |balance: &[f32]| balance.windows(2).filter(|pair| pair[0] * pair[1] < 0.0).count();
    let fast = balance(only(reverb::CAVERN).set(reverb::MOVEMENT, 1.0));
    assert!((3..=6).contains(&changes_sides(&cavern)), "{}", changes_sides(&cavern));
    assert!(changes_sides(&fast) > 2 * changes_sides(&cavern), "{}", changes_sides(&fast));
}

// ---- SF2 player

/// The sound of an instrument for the tests: a wave of 100 frames to the cycle for 2200
/// frames, and then a wave of 50 frames to the cycle for 4400 frames. Both at half level.
fn two_waves() -> Vec<f32> {
    let wave = |frames: usize, cycle: usize| {
        (0..frames).map(move |i| 0.5 * (std::f32::consts::TAU * i as f32 / cycle as f32).sin())
    };
    wave(2200, 100).chain(wave(4400, 50)).collect()
}

/// A zone as a SoundFont file leaves it when it sets nothing. It plays these frames of the
/// sample for every key and velocity, at full level, comes straight up and goes round for
/// as long as the key is held. The sound was recorded at `rate`, of the note `root`.
fn zone_of(frames: std::ops::Range<usize>, rate: f64, root: f64) -> Vec<f64> {
    let mut z = vec![0.0; zone::FIELDS];
    (z[zone::KEY_HIGH], z[zone::VELOCITY_HIGH]) = (127.0, 127.0);
    (z[zone::START], z[zone::END]) = (frames.start as f64, frames.end as f64);
    (z[zone::LOOP_START], z[zone::LOOP_END], z[zone::LOOP]) = (frames.start as f64, frames.end as f64, zone::LOOPS);
    (z[zone::RATE], z[zone::ROOT], z[zone::SCALE]) = (rate, root, 100.0);
    (z[zone::FIXED_KEY], z[zone::FIXED_VELOCITY], z[zone::GAIN]) = (-1.0, -1.0, 1.0);
    for envelope in [zone::VOLUME, zone::SWEEP] {
        (z[envelope + zone::ATTACK], z[envelope + zone::DECAY], z[envelope + zone::RELEASE]) = (0.001, 0.001, 0.001);
        z[envelope + zone::SUSTAIN] = 1.0;
    }
    z[zone::CUTOFF] = 13_500.0;
    (z[zone::VIBRATO_RATE], z[zone::LFO_RATE]) = (8.176, 8.176);
    z
}

/// The low wave of `two_waves`: the A below middle C (note 57, 220 Hz), recorded at 22 kHz.
fn low() -> Vec<f64> {
    zone_of(0..2200, 22_000.0, 57.0)
}

/// The high wave of `two_waves`: the A two octaves up (note 81, 880 Hz), recorded at 44 kHz.
fn high() -> Vec<f64> {
    zone_of(2200..6600, 44_000.0, 81.0)
}

/// A zone with some of its numbers changed: each is a field and its new value.
fn with(mut zone: Vec<f64>, changes: &[(usize, f64)]) -> Vec<f64> {
    changes.iter().for_each(|(field, value)| zone[*field] = *value);
    zone
}

/// An SF2 player at full volume with an instrument: its sound, and its zones.
fn instrument(sound: &[f32], zones: &[Vec<f64>]) -> Play<'static> {
    let play = Play::new(table::<Sf2>()).set(sf2::VOLUME, 0.0);
    Play { samples: vec![slot(sound, 1, 44_100.0)], zones: zones.concat(), ..play }
}

/// The left side of what an instrument plays in a second.
fn second_of(play: Play) -> Vec<f32> {
    play.run(table::<Sf2>(), 48_000).0
}

/// A zone in the middle gives each side this much of its level.
const MIDDLE: f32 = std::f32::consts::FRAC_1_SQRT_2;

#[test]
fn the_sf2_player_plays_the_zone_of_the_key_at_the_pitch_of_the_note() {
    let sound = two_waves();
    let zones = [with(low(), &[(zone::KEY_HIGH, 69.0)]), with(high(), &[(zone::KEY_LOW, 70.0)])];
    let hz = |step: i32| cycles(&second_of(instrument(&sound, &zones).at(0, on(step))));
    assert!(hz(57).abs_diff(220) <= 1, "the low wave as it was recorded: {}", hz(57));
    assert!(hz(69).abs_diff(440) <= 1, "the low wave an octave up: {}", hz(69));
    assert!(hz(81).abs_diff(880) <= 1, "the high wave as it was recorded: {}", hz(81));
    assert!(hz(70).abs_diff(466) <= 1, "the high wave a long way down, at B flat: {}", hz(70));

    // The pitch of a note is that of the tuning of the project: here a quarter tone up.
    let sharp = Event { pitch: 220.0 * 2f64.powf(50.0 / 1200.0), ..on(57) };
    let heard = cycles(&second_of(instrument(&sound, &zones).at(0, sharp)));
    assert!(heard.abs_diff(226) <= 1, "{heard}");
}

#[test]
fn the_sf2_player_is_silent_with_no_instrument_and_for_a_key_that_no_zone_plays() {
    let sound = two_waves();
    let nothing = Play::new(table::<Sf2>()).at(0, on(57));
    assert_eq!(peak(&second_of(nothing)), 0.0, "an empty slot");
    let only_low_keys = instrument(&sound, &[with(low(), &[(zone::KEY_HIGH, 69.0)])]).at(0, on(70));
    assert_eq!(peak(&second_of(only_low_keys)), 0.0);
    // A zone that says more than the sample holds is left out.
    let too_long = instrument(&sound, &[with(low(), &[(zone::END, 1e9)])]).at(0, on(57));
    assert_eq!(peak(&second_of(too_long)), 0.0);
}

#[test]
fn a_zone_is_placed_between_left_and_right_and_two_zones_make_a_sound_in_stereo() {
    let sound = two_waves();
    let sides = |zones: &[Vec<f64>]| {
        let (left, right) = instrument(&sound, zones).at(0, on(57)).run(table::<Sf2>(), 9600);
        (peak(&left[4800..]), peak(&right[4800..]))
    };
    let (left, right) = sides(&[low()]);
    assert!((left - 0.5 * MIDDLE).abs() < 0.005 && left == right, "in the middle: {left} and {right}");
    let (left, right) = sides(&[with(low(), &[(zone::PAN, -1.0)])]);
    assert!((left - 0.5).abs() < 0.005 && right < 1e-6, "all of it on the left: {left} and {right}");

    // One zone for each side, and both play for the one key.
    let (left, right) =
        sides(&[with(low(), &[(zone::PAN, -1.0)]), with(low(), &[(zone::PAN, 1.0), (zone::GAIN, 0.5)])]);
    assert!((left - 0.5).abs() < 0.005 && (right - 0.25).abs() < 0.005, "{left} and {right}");
}

#[test]
fn a_soft_note_is_quieter_and_plays_the_zone_for_its_velocity() {
    let sound = two_waves();
    let soft = event(NOTE_ON, 57, 57, 0.5);
    let level = |note: Event| peak(&second_of(instrument(&sound, &[low()]).at(0, note))[24_000..]);
    let ratio = level(soft) / level(on(57));
    assert!((ratio - 0.25).abs() < 0.01, "at half the velocity, a quarter of the level: {ratio}");

    // The low wave for a soft note. For a loud one the high wave, which plays an octave
    // higher at this key.
    let loud_plays = with(high(), &[(zone::VELOCITY_LOW, 64.0), (zone::ROOT, 69.0)]);
    let zones = [with(low(), &[(zone::VELOCITY_HIGH, 63.0)]), loud_plays];
    let hz = |note: Event| cycles(&second_of(instrument(&sound, &zones).at(0, note)));
    assert!(hz(event(NOTE_ON, 57, 57, 0.4)).abs_diff(220) <= 1);
    assert!(hz(event(NOTE_ON, 57, 57, 0.9)).abs_diff(440) <= 1);

    // A zone can play as one velocity whatever the key is hit with.
    let always_full = [with(low(), &[(zone::FIXED_VELOCITY, 127.0)])];
    let heard = peak(&second_of(instrument(&sound, &always_full).at(0, soft))[24_000..]);
    assert!((heard - 0.5 * MIDDLE).abs() < 0.005, "{heard}");
}

#[test]
fn a_zone_goes_round_while_the_key_is_held_or_plays_once_to_its_end() {
    let sound = two_waves();
    // The low wave is a tenth of a second long: 4800 frames at the rate of the tests.
    let round = second_of(instrument(&sound, &[low()]).at(0, on(57)));
    assert!(peak(&round[43_200..]) > 0.3, "still there after nine tenths of a second");

    let once = second_of(instrument(&sound, &[with(low(), &[(zone::LOOP, zone::PLAYS_ONCE)])]).at(0, on(57)));
    assert!(peak(&once[4000..4700]) > 0.3 && peak(&once[4900..]) == 0.0, "it stops at its end");

    // Round while the key is held, and then on to the end. It takes a long time to die
    // away, so that is not what stops it.
    let while_held = [(zone::LOOP, zone::LOOPS_WHILE_HELD), (zone::VOLUME + zone::RELEASE, 10.0)];
    // The key is let go a fifth of the way through the sample.
    let held = second_of(instrument(&sound, &[with(low(), &while_held)]).at(0, on(57)).at(25_000, off(57)));
    assert!(peak(&held[19_200..25_000]) > 0.3, "round and round while the key is down");
    assert!(peak(&held[25_000..25_480]) > 0.3, "it plays on when the key is let go");
    assert!(peak(&held[28_000..28_700]) > 0.3, "to the end of the sample");
    assert_eq!(peak(&held[28_900..]), 0.0, "where it stops");
}

#[test]
fn the_volume_of_a_zone_waits_comes_up_is_held_falls_and_dies_away_as_its_envelope_says() {
    let sound = two_waves();
    // It waits a tenth of a second, comes up in a tenth and stays up for a tenth. Then it
    // falls at 100 dB a second to a tenth of its level (20 dB down), where it is held. Let
    // go, it dies away at 200 dB a second.
    let shaped = [
        (zone::VOLUME + zone::DELAY, 0.1),
        (zone::VOLUME + zone::ATTACK, 0.1),
        (zone::VOLUME + zone::HOLD, 0.1),
        (zone::VOLUME + zone::DECAY, 1.0),
        (zone::VOLUME + zone::SUSTAIN, 0.1),
        (zone::VOLUME + zone::RELEASE, 0.5),
    ];
    let play = instrument(&sound, &[with(low(), &shaped)]).at(0, on(57)).at(48_000, off(57));
    let (heard, _) = play.run(table::<Sf2>(), 96_000);
    let full = 0.5 * MIDDLE;
    // The level around a time, in seconds, as a share of the full level.
    let around = |seconds: f32| {
        let at = (seconds * 48_000.0) as usize;
        peak(&heard[at - 240..at + 240]) / full
    };
    assert_eq!(peak(&heard[..4700]), 0.0, "nothing while it waits");
    assert!((around(0.15) - 0.5).abs() < 0.06, "half way up: {}", around(0.15));
    assert!((around(0.25) - 1.0).abs() < 0.02, "held at the top: {}", around(0.25));
    assert!((around(0.4) - 0.316).abs() < 0.03, "10 dB down a tenth of a second into the fall: {}", around(0.4));
    assert!((around(0.9) - 0.1).abs() < 0.01, "held 20 dB down: {}", around(0.9));
    assert!(
        (around(1.1) - 0.01).abs() < 0.003,
        "20 dB further down a tenth of a second after the key: {}",
        around(1.1)
    );
    assert_eq!(peak(&heard[72_000..]), 0.0, "gone once it has fallen 100 dB");
}

#[test]
fn a_zone_with_no_delay_sounds_from_the_first_frames_of_its_note() {
    let sound = two_waves();
    let heard = second_of(instrument(&sound, &[low()]).at(0, on(57)));
    assert!(peak(&heard[..32]) > 0.01, "{}", peak(&heard[..32]));
}

#[test]
fn the_hold_and_the_fall_of_a_zone_can_be_shorter_for_a_higher_key() {
    let sound = two_waves();
    // The fall takes a second at the middle key, and half as long for each octave above it.
    let falls = [
        (zone::VOLUME + zone::DECAY, 1.0),
        (zone::VOLUME + zone::SUSTAIN, 0.0),
        (zone::VOLUME + zone::KEY_TO_DECAY, 100.0),
    ];
    let left_after_a_tenth = |step: i32| {
        let heard = second_of(instrument(&sound, &[with(low(), &falls)]).at(0, on(step)));
        peak(&heard[4700..4900]) / (0.5 * MIDDLE)
    };
    assert!((left_after_a_tenth(60) - 0.316).abs() < 0.03, "10 dB down: {}", left_after_a_tenth(60));
    assert!((left_after_a_tenth(72) - 0.1).abs() < 0.015, "20 dB down an octave up: {}", left_after_a_tenth(72));
}

#[test]
fn a_note_of_a_zone_in_a_class_cuts_off_the_other_notes_of_that_class() {
    let sound = two_waves();
    // The second note comes while the first is held: A and then the B above it.
    let after_the_second = |class: f64| {
        let zones = [with(low(), &[(zone::EXCLUSIVE, class)])];
        let heard = second_of(instrument(&sound, &zones).at(0, on(57)).at(24_000, on(59)));
        (level_at(&heard[24_480..], 220.0), level_at(&heard[24_480..], 246.94))
    };
    let (first, second) = after_the_second(0.0);
    assert!(first > 0.3 && second > 0.3, "in no class, both sound: {first} and {second}");
    let (first, second) = after_the_second(1.0);
    assert!(first < 0.02 && second > 0.3, "in a class, the first is gone: {first} and {second}");
}

#[test]
fn the_zones_of_one_note_that_are_in_one_class_all_sound() {
    let sound = two_waves();
    // As the two sides of a hi-hat in stereo: two zones for the same key, both in class 1.
    // The second one always plays as the A two octaves up, so that each can be heard.
    let class = (zone::EXCLUSIVE, 1.0);
    let zones = [with(low(), &[class]), with(high(), &[class, (zone::FIXED_KEY, 81.0)])];
    let heard = second_of(instrument(&sound, &zones).at(0, on(57)));
    let (first, second) = (level_at(&heard[480..], 220.0), level_at(&heard[480..], 880.0));
    assert!(first > 0.3 && second > 0.3, "{first} and {second}");
}

#[test]
fn a_zone_can_keep_its_pitch_whatever_the_key_and_can_be_tuned() {
    let sound = two_waves();
    let hz = |changes: &[(usize, f64)], step: i32| {
        cycles(&second_of(instrument(&sound, &[with(low(), changes)]).at(0, on(step))))
    };
    assert!(hz(&[(zone::FIXED_KEY, 57.0)], 81).abs_diff(220) <= 1, "it always plays as note 57");
    assert!(hz(&[(zone::SCALE, 0.0)], 81).abs_diff(220) <= 1, "no key moves its pitch");
    assert!(hz(&[(zone::SCALE, 50.0)], 81).abs_diff(440) <= 1, "a quarter tone to the key: 24 keys are an octave");
    assert!(hz(&[(zone::TUNE, 1200.0)], 57).abs_diff(440) <= 1, "tuned an octave up");
    assert!(hz(&[(zone::ROOT, 45.0)], 57).abs_diff(440) <= 1, "recorded an octave lower than the key");
}

#[test]
fn the_filter_of_a_zone_takes_the_highs_off_and_a_soft_note_is_duller_still() {
    let sound = two_waves();
    // The high wave, at 880 Hz. A cutoff is in cents above 8.176 Hz: 6900 is 440 Hz.
    let level = |changes: &[(usize, f64)], velocity: f32| {
        let play = instrument(&sound, &[with(high(), changes)]).at(0, event(NOTE_ON, 81, 81, velocity));
        peak(&second_of(play)[24_000..]) / (0.5 * MIDDLE)
    };
    assert!((level(&[], 1.0) - 1.0).abs() < 0.01, "open, the filter does nothing");
    let an_octave_under = level(&[(zone::CUTOFF, 6900.0)], 1.0);
    assert!((0.15..0.35).contains(&an_octave_under), "about 12 dB down an octave over the cutoff: {an_octave_under}");

    // With the cutoff an octave over the note, a loud note passes. A note at half the
    // velocity has an octave taken off the cutoff, and loses some of its level to that.
    let (loud, soft) = (level(&[(zone::CUTOFF, 9300.0)], 1.0), level(&[(zone::CUTOFF, 9300.0)], 0.5));
    assert!(loud > 0.9, "{loud}");
    assert!((0.14..0.21).contains(&(soft / loud)), "less than the quarter that the velocity leaves: {}", soft / loud);

    // A filter that lifts the sound at its cutoff by 12 dB, with the cutoff on the note.
    let lifted = level(&[(zone::CUTOFF, 8100.0), (zone::RESONANCE, 12.0)], 1.0);
    assert!((2.0..3.5).contains(&lifted), "{lifted}");
}

/// The shortest and the longest cycle of a sound, in frames.
fn cycle_lengths(sound: &[f32]) -> (usize, usize) {
    let rises: Vec<usize> = (1..sound.len()).filter(|i| sound[i - 1] < 0.0 && sound[*i] >= 0.0).collect();
    let lengths = rises.windows(2).map(|pair| pair[1] - pair[0]);
    (lengths.clone().min().unwrap(), lengths.max().unwrap())
}

#[test]
fn the_sweep_of_a_zone_bends_its_pitch_and_its_slow_waves_make_it_waver() {
    let sound = two_waves();
    let heard = |changes: &[(usize, f64)]| second_of(instrument(&sound, &[with(low(), changes)]).at(0, on(57)));
    // The sweep comes straight up and stays up: the note is an octave higher.
    assert!(cycles(&heard(&[(zone::SWEEP_TO_PITCH, 1200.0)])).abs_diff(440) <= 2);
    // A sweep that falls away in half a second: the note starts high and comes down.
    let falls =
        heard(&[(zone::SWEEP_TO_PITCH, 1200.0), (zone::SWEEP + zone::DECAY, 0.5), (zone::SWEEP + zone::SUSTAIN, 0.0)]);
    assert!(cycles(&falls[..2400]) >= 20, "over 400 Hz in the first twentieth of a second");
    assert!(cycles(&falls[36_000..]).abs_diff(55) <= 1, "220 Hz in the last quarter");

    // Vibrato of a semitone each way, five times a second, that starts after half a second.
    // A cycle of 220 Hz is 218 frames long.
    let wavers = heard(&[(zone::VIBRATO_TO_PITCH, 100.0), (zone::VIBRATO_RATE, 5.0), (zone::VIBRATO_DELAY, 0.5)]);
    let (shortest, longest) = cycle_lengths(&wavers[..23_000]);
    assert!(longest - shortest <= 1, "steady at first: {shortest} to {longest}");
    let (shortest, longest) = cycle_lengths(&wavers[24_000..]);
    assert!(shortest <= 208 && longest >= 229, "then a semitone each way: {shortest} to {longest}");

    // The other slow wave can move the volume: here 6 dB each way.
    let swells = heard(&[(zone::LFO_TO_VOLUME, 6.0), (zone::LFO_RATE, 5.0)]);
    let levels: Vec<f32> = swells[9600..].chunks(480).map(peak).collect();
    let (least, most) = (levels.iter().copied().fold(1.0, f32::min), levels.iter().copied().fold(0.0, f32::max));
    assert!((3.0..4.2).contains(&(most / least)), "from half to twice the level: {least} to {most}");
}

#[test]
fn the_settings_of_the_sf2_player_move_every_note_up_or_down_and_set_how_loud_it_is() {
    let sound = two_waves();
    let play = || instrument(&sound, &[low()]).at(0, on(57));
    assert!(cycles(&second_of(play().set(sf2::TRANSPOSE, 12.0))).abs_diff(440) <= 1, "an octave up");
    assert!(cycles(&second_of(play().set(sf2::TUNE, 100.0))).abs_diff(233) <= 1, "a semitone up, in cents");
    let quiet = peak(&second_of(play().set(sf2::VOLUME, -6.0))[24_000..]);
    assert!((quiet - 0.25 * MIDDLE).abs() < 0.005, "-6 dB is half: {quiet}");
}

#[test]
fn a_note_of_the_sf2_player_that_is_cut_stops_at_once_without_a_click() {
    let sound = two_waves();
    let slow_to_die = [with(low(), &[(zone::VOLUME + zone::RELEASE, 10.0)])];
    let play = instrument(&sound, &slow_to_die).at(0, on(57)).at(24_000, event(NOTE_CUT, 57, 57, 0.0));
    let heard = second_of(play);
    assert_eq!(peak(&heard[24_000 + 240..]), 0.0, "silent 5 ms after the cut");
    let biggest_jump = heard.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
    assert!(biggest_jump < 0.03, "no step in the wave: {biggest_jump}");

    // Every note is let go at once, and dies away as its zone says.
    let all_off = event(ALL_NOTES_OFF, 0, 0, 0.0);
    let heard = second_of(instrument(&sound, &[low()]).at(0, on(57)).at(0, on(64)).at(24_000, all_off));
    assert!(peak(&heard[..24_000]) > 0.4 && peak(&heard[24_480..]) == 0.0);
}

#[test]
fn more_notes_than_the_sf2_player_has_voices_take_the_place_of_the_oldest() {
    let sound = two_waves();
    let mut play = instrument(&sound, &[low()]);
    for step in 20..100 {
        play = play.at(step as usize * 100, on(step));
    }
    let heard = second_of(play);
    assert!(heard.iter().all(|x| x.is_finite()) && peak(&heard[24_000..]) > 0.5);
}

// ---- Plucked string

/// A string at full volume with no box, so that the string is heard by itself.
fn string() -> Play<'static> {
    Play::new(table::<Plucked>()).set(plucked::VOLUME, 0.0).set(plucked::BODY, 0.0)
}

fn plucked_for(play: Play, frames: usize) -> Vec<f32> {
    play.run(table::<Plucked>(), frames).0
}

/// A tenth of a second of a sound, from `seconds` in.
fn tenth(sound: &[f32], seconds: f32) -> &[f32] {
    let from = (seconds * RATE as f32) as usize;
    &sound[from..from + 4800]
}

/// How many dB louder one level is than another.
fn db_over(level: f32, other: f32) -> f32 {
    20.0 * (level / other).log10()
}

/// How loud the tone is in a sound that is so many times the pitch of a note, next to the
/// note itself. The more there is of the high ones, the brighter the sound.
fn overtone(sound: &[f32], hz: f32, times: f32) -> f32 {
    level_at(sound, hz * times) / level_at(sound, hz)
}

/// A module set as one of the presets that come with it.
fn preset_of(table: &'static ModuleTable, name: &str) -> Play<'static> {
    let preset = table.presets.as_slice().iter().find(|preset| preset.name.as_str() == name).unwrap();
    preset.sets.as_slice().iter().fold(Play::new(table), |play, set| play.set(set.param as usize, set.value))
}

#[test]
fn the_plucked_string_is_silent_until_a_note_and_plays_at_the_pitch_of_the_note() {
    // The A above middle C is 440 Hz.
    let (left, right) = string().at(4800, on(69)).run(table::<Plucked>(), 14_400);
    assert_eq!(peak(&left[..4800]), 0.0);
    let note = level_at(&left[4800..], 440.0);
    assert!(note > 0.1, "{note}");
    assert!(level_at(&left[4800..], 415.3) < 0.05 * note && level_at(&left[4800..], 466.16) < 0.05 * note);
    assert_eq!(left, right, "a note starts in the middle");

    // The pitch is the one the note is given, which is that of the tuning of the project.
    let tuned = plucked_for(string().at(0, Event { pitch: 432.0, ..on(69) }), 48_000);
    assert!(level_at(&tuned, 432.0) > 10.0 * level_at(&tuned, 440.0));
}

#[test]
fn a_string_rings_for_the_time_it_is_set_to_and_a_higher_one_for_less() {
    // How many dB a note falls in a second. The A below middle C is 220 Hz.
    let falls = |ring_ms: f32, key: i32, hz: f32| {
        let sound = plucked_for(string().set(plucked::RING, ring_ms).at(0, on(key)), 60_000);
        db_over(level_at(tenth(&sound, 0.1), hz), level_at(tenth(&sound, 1.1), hz))
    };
    let (short, long) = (falls(2000.0, 57, 220.0), falls(4000.0, 57, 220.0));
    assert!((25.0..31.0).contains(&short), "about two seconds to fall by 60 dB: {short} dB in one");
    assert!((short / long - 2.0).abs() < 0.1, "twice as long: {short} and {long}");
    assert!(falls(2000.0, 69, 440.0) > 1.3 * short, "an octave up");
}

#[test]
fn letting_go_of_the_key_damps_a_string_unless_it_is_set_to_ring_on() {
    let let_go = event(NOTE_OFF, 57, 57, 0.0);
    let played = |key_up: f32, stop: Event| {
        plucked_for(string().set(plucked::KEY_UP, key_up).at(0, on(57)).at(24_000, stop), 48_000)
    };
    let damped = played(plucked::DAMPS, let_go);
    assert!(peak(tenth(&damped, 0.4)) > 0.1, "it rings while the key is held");
    assert!(peak(tenth(&damped, 0.8)) < 0.000_001, "and has stopped a third of a second after it is let go");
    assert!(biggest_step(&damped[24_000..]) <= biggest_step(&damped[..24_000]), "without a click");

    let rings_on = played(plucked::RINGS_ON, let_go);
    assert!(peak(tenth(&rings_on, 0.8)) > 0.3 * peak(tenth(&rings_on, 0.4)));
    // When every note is told to stop, as when the song stops, a hand is put on the string.
    let stopped = played(plucked::RINGS_ON, event(ALL_NOTES_OFF, 0, 0, 0.0));
    assert!(peak(tenth(&stopped, 0.8)) < 0.000_001);
}

#[test]
fn a_string_that_is_played_harder_is_brighter_as_well_as_louder() {
    // The A below middle C is 220 Hz.
    let played = |velocity: f32| plucked_for(string().at(0, event(NOTE_ON, 57, 57, velocity)), 9600);
    let (soft, hard) = (played(0.3), played(1.0));
    assert!(peak(&hard) > 2.0 * peak(&soft));
    let (dull, bright) = (overtone(&soft, 220.0, 12.0), overtone(&hard, 220.0, 12.0));
    assert!(bright > 1.5 * dull, "{bright} and {dull}");
}

#[test]
fn what_plucks_a_string_and_where_and_its_damping_and_stiffness_set_its_sound() {
    // The A two octaves below middle C is 110 Hz.
    let start = |play: Play| plucked_for(play.at(0, on(45)), 9600);
    let ninth = |play: Play| overtone(&start(play), 110.0, 9.0);
    let (pad, pick) = (ninth(string().set(plucked::PICK, 0.0)), ninth(string().set(plucked::PICK, 1.0)));
    assert!(pick > 3.0 * pad, "a hard pick is brighter than the pad of a finger: {pick} and {pad}");
    let (end, middle) = (ninth(string().set(plucked::AT, 0.05)), ninth(string().set(plucked::AT, 0.5)));
    assert!(end > 3.0 * middle, "plucked by its end it is brighter than in its middle: {end} and {middle}");
    let second = |at: f32| overtone(&start(string().set(plucked::AT, at)), 110.0, 2.0);
    assert!(second(0.5) < 0.02 && second(0.2) > 0.3, "plucked in its middle it has no even overtones");

    // The more it is damped, the sooner the brightness has gone.
    let later = |damping: f32| {
        let sound = plucked_for(string().set(plucked::DAMPING, damping).at(0, on(45)), 48_000);
        overtone(&sound[24_000..], 110.0, 6.0)
    };
    assert!(later(0.1) > 10.0 * later(0.9), "{} and {}", later(0.1), later(0.9));

    // The overtones of a stiff string are sharp: the eighth is not at 880 Hz any more.
    let eighth = |stiffness: f32| {
        let string = string().set(plucked::DAMPING, 0.1).set(plucked::STIFFNESS, stiffness);
        level_at(&start(string)[..4800], 880.0)
    };
    assert!(eighth(0.4) < 0.3 * eighth(0.0), "{} and {}", eighth(0.4), eighth(0.0));
}

#[test]
fn the_box_of_a_string_lifts_the_tones_it_rings_at() {
    let level = |body: f32, key: i32, hz: f32| {
        let play = Play::new(table::<Plucked>()).set(plucked::VOLUME, 0.0).set(plucked::BODY, body);
        level_at(tenth(&plucked_for(play.at(0, on(key)), 9600), 0.05), hz)
    };
    // The largest box rings at 110 Hz, which is the A two octaves below middle C.
    assert!(level(1.0, 45, 110.0) > 1.6 * level(0.0, 45, 110.0));
    // A note far above what the box rings at is a little quieter, to make up for it.
    assert!(level(1.0, 93, 1760.0) < 0.8 * level(0.0, 93, 1760.0));
    // A smaller box rings higher: half way up, at 220 Hz.
    assert!(level(0.5, 57, 220.0) > 1.6 * level(0.0, 57, 220.0));
    assert!(level(0.5, 45, 110.0) < level(0.0, 45, 110.0));
}

#[test]
fn several_strings_ring_at_once_and_a_thirteenth_note_takes_the_place_of_the_oldest() {
    // The low A at 110 Hz, and then so many more notes from the A at 440 Hz up. How loud
    // the low A is after that.
    let low_a_after = |more: i32| {
        let play = string().set(plucked::KEY_UP, plucked::RINGS_ON).at(0, on(45));
        let play = (0..more).fold(play, |play, i| play.at(100 + 100 * i as usize, on(69 + i)));
        level_at(&plucked_for(play, 28_800)[4800..], 110.0)
    };
    assert!(low_a_after(11) > 0.05, "twelve notes ring at once: {}", low_a_after(11));
    assert!(low_a_after(12) < 0.1 * low_a_after(11), "{} and {}", low_a_after(12), low_a_after(11));
}

#[test]
fn a_string_that_is_cut_stops_at_once_and_a_pan_places_it() {
    let play = string().at(0, on(57)).at(0, pan(57, -1.0)).at(4800, event(NOTE_CUT, 57, 57, 0.0));
    let (left, right) = play.run(table::<Plucked>(), 9600);
    assert!(peak(&left[..4800]) > 0.1 && peak(&right) == 0.0, "all the way to the left");
    assert_eq!(peak(&left[4800 + 240..]), 0.0, "silent 5 ms after the cut");
    assert!(biggest_step(&left[4800..]) <= biggest_step(&left[..4800]), "without a click");
}

#[test]
fn the_plucked_string_comes_with_six_presets() {
    let names: Vec<&str> = table::<Plucked>().presets.as_slice().iter().map(|preset| preset.name.as_str()).collect();
    assert_eq!(names, ["Nylon guitar", "Steel guitar", "Harp", "Bass guitar", "Harpsichord", "Koto"]);

    // The A below middle C, held for half a second and then let go.
    let played =
        |name: &str| plucked_for(preset_of(table::<Plucked>(), name).at(0, on(57)).at(24_000, off(57)), 48_000);
    for name in names {
        let sound = played(name);
        assert!((0.03..1.0).contains(&peak(&sound)), "{name} is heard, and is not too loud: {}", peak(&sound));
    }
    let (nylon, steel, harp) = (played("Nylon guitar"), played("Steel guitar"), played("Harp"));
    assert!(brightness(&steel[..9600]) > 1.5 * brightness(&nylon[..9600]), "steel strings are brighter than nylon");
    assert!(brightness(&played("Harpsichord")[..9600]) > 1.5 * brightness(&nylon[..9600]));
    assert!(peak(tenth(&nylon, 0.85)) < 0.001, "a guitar string is damped when the key goes up");
    assert!(peak(tenth(&harp, 0.85)) > 0.02, "a harp rings on");
}

// ---- Piano

/// A piano at full volume with no ring of the board and no knock of the hammers, so that the
/// strings are heard by themselves.
fn grand() -> Play<'static> {
    Play::new(table::<Piano>()).set(piano::VOLUME, 0.0).set(piano::BODY_OF, 0.0).set(piano::KNOCK_OF, 0.0)
}

fn piano_for(play: Play, frames: usize) -> Vec<f32> {
    play.run(table::<Piano>(), frames).0
}

/// A key that is struck as hard as `velocity` says.
fn key_struck(step: i32, velocity: f32) -> Event {
    event(NOTE_ON, step as u32, step, velocity)
}

#[test]
fn the_piano_is_silent_until_a_note_and_plays_at_the_pitch_of_the_note() {
    // The A above middle C is 440 Hz.
    let (left, right) = grand().set(piano::WIDTH, 0.0).at(4800, on(69)).run(table::<Piano>(), 14_400);
    assert_eq!(peak(&left[..4800]), 0.0);
    let note = level_at(&left[4800..], 440.0);
    assert!(note > 0.05, "{note}");
    assert!(level_at(&left[4800..], 415.3) < 0.05 * note && level_at(&left[4800..], 466.16) < 0.05 * note);
    assert_eq!(left, right, "with no width every key is in the middle");

    // The pitch is the one the note is given, which is that of the tuning of the project.
    let tuned = piano_for(grand().at(0, Event { pitch: 432.0, ..on(69) }), 48_000);
    // A tone that dies away as fast as this one is heard a little at the pitches beside it.
    assert!(level_at(&tuned, 432.0) > 5.0 * level_at(&tuned, 440.0));
}

#[test]
fn a_piano_key_that_is_struck_harder_is_louder_and_brighter() {
    let played = |velocity: f32| piano_for(grand().at(0, key_struck(60, velocity)), 24_000);
    let (soft, medium, hard) = (played(0.2), played(0.6), played(1.0));
    assert!(db_over(peak(&medium), peak(&soft)) > 6.0, "{}", db_over(peak(&medium), peak(&soft)));
    assert!(db_over(peak(&hard), peak(&medium)) > 6.0, "{}", db_over(peak(&hard), peak(&medium)));
    assert!((0.2..0.9).contains(&peak(&hard)), "the hardest blow is loud, and not too loud: {}", peak(&hard));
    let (dull, bright) = (brightness(&soft[..9600]), brightness(&hard[..9600]));
    assert!(bright > 1.3 * dull, "{bright} {dull}");
}

/// The most that two sounds differ, as a share of the loudest of the second.
fn apart(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max) / peak(b)
}

#[test]
fn a_piano_key_that_was_cut_off_is_struck_again_on_strings_that_are_still() {
    let strings = || grand().set(piano::RESONANCE_OF, 0.0);
    // Each of the 32 voices of the piano plays this key, and is cut off while it rings.
    let mut all = strings();
    for n in 0..32 {
        all = all.at(n * 4800, on(57)).at(n * 4800 + 2400, event(NOTE_CUT, 57, 57, 0.0));
    }
    // The next strike has the first of them again.
    let then = 32 * 4800;
    let again = piano_for(all.at(then, on(57)), then + 24_000);
    let first = piano_for(strings().at(then, on(57)), then + 24_000);
    assert!(apart(&again[then..], &first[then..]) < 0.01, "it sounds as a key that is struck for the first time");
}

#[test]
fn the_volume_of_a_piano_note_can_be_moved_while_it_rings() {
    let strings = || grand().set(piano::RESONANCE_OF, 0.0);
    let held = piano_for(strings().at(0, on(57)), 24_000);
    // A key struck as hard as can be, and a quarter of a second later the volume of a key
    // struck half as hard.
    let turned = piano_for(strings().at(0, on(57)).at(12_000, event(NOTE_VOLUME, 57, 57, 0.5)), 24_000);
    assert_eq!(turned[..12_000], held[..12_000]);
    let left = loudness(&turned[16_800..]) / loudness(&held[16_800..]);
    assert!((0.15..0.35).contains(&left), "about a fifth as loud, as a key struck that hard is: {left}");
    assert!(biggest_step(&turned[12_000..]) <= biggest_step(&turned[..12_000]), "without a click");

    // The key struck again is as loud as it is struck.
    let again =
        piano_for(strings().at(0, on(57)).at(12_000, event(NOTE_VOLUME, 57, 57, 0.5)).at(24_000, on(57)), 48_000);
    let once = piano_for(strings().at(24_000, on(57)), 48_000);
    assert!(peak(&again[24_000..]) > 0.8 * peak(&once[24_000..]));
}

#[test]
fn a_setting_of_the_strings_that_was_turned_counts_for_a_key_that_still_rings() {
    let strings = || grand().set(piano::RESONANCE_OF, 0.0);
    let turned = strings().at(0, on(57)).turn(12_000, piano::UNISON, 6.0).at(24_000, on(57));
    let set = strings().set(piano::UNISON, 6.0).at(24_000, on(57));
    let (turned, set) = (piano_for(turned, 48_000), piano_for(set, 48_000));
    // The strings are set up anew, and ring from there. With the old setting, and the old
    // ring still in them, the two differ by a third.
    let differ = apart(&turned[24_000..], &set[24_000..]);
    assert!(differ < 0.1, "{differ}");
}

#[test]
fn letting_go_of_a_piano_key_damps_its_strings_unless_the_pedal_is_down() {
    // The A below middle C, held for half a second and then let go. No other string sings along.
    let a = || grand().set(piano::RESONANCE_OF, 0.0).at(0, on(57));
    let let_go = |pedal: f32| piano_for(a().set(piano::PEDAL, pedal).at(24_000, off(57)), 48_000);
    let (up, down) = (let_go(piano::UP), let_go(piano::DOWN));
    assert!(peak(tenth(&up, 0.4)) > 0.01, "it rings while the key is held");
    assert!(peak(tenth(&up, 0.85)) < 0.001, "and is damped when the key goes up");
    assert_eq!(down, piano_for(a().set(piano::PEDAL, piano::DOWN), 48_000), "with the pedal down it rings on");

    // When the pedal comes up, the dampers fall on the strings of the keys that are not held.
    let play = a().set(piano::PEDAL, piano::DOWN).at(12_000, off(57)).turn(36_000, piano::PEDAL, piano::UP);
    let later = piano_for(play, 60_000);
    assert!(peak(tenth(&later, 0.6)) > 0.005 && peak(tenth(&later, 1.1)) < 0.001);

    // The top keys have no damper: three octaves above middle C, a note rings on.
    let top = |play: Play| piano_for(play, 24_000);
    assert_eq!(top(grand().at(0, on(96)).at(4800, off(96))), top(grand().at(0, on(96))));
}

#[test]
fn with_the_pedal_down_the_other_strings_of_the_piano_sing_along() {
    let played = |pedal: f32, resonance: f32| {
        piano_for(grand().set(piano::PEDAL, pedal).set(piano::RESONANCE_OF, resonance).at(0, on(60)), 48_000)
    };
    let (alone, with) = (played(piano::DOWN, 0.0), played(piano::DOWN, 1.0));
    let more = db_over(loudness(tenth(&with, 0.8)), loudness(tenth(&alone, 0.8)));
    assert!((3.0..15.0).contains(&more), "{more} dB");
    assert_eq!(played(piano::UP, 1.0), played(piano::UP, 0.0), "with the pedal up no other string is free");

    // They stop soon after the pedal comes up.
    let play = grand().set(piano::PEDAL, piano::DOWN).set(piano::RESONANCE_OF, 1.0);
    let sound = piano_for(play.at(0, on(60)).at(4800, off(60)).turn(24_000, piano::PEDAL, piano::UP), 60_000);
    assert!(peak(tenth(&sound, 0.4)) > 0.005 && peak(tenth(&sound, 1.1)) < 0.0005, "{}", peak(tenth(&sound, 1.1)));
}

#[test]
fn the_low_keys_of_the_piano_are_to_the_left_and_the_high_keys_to_the_right() {
    let sides = |step: i32, width: f32| {
        let (left, right) = grand().set(piano::WIDTH, width).at(0, on(step)).run(table::<Piano>(), 9600);
        (peak(&left), peak(&right))
    };
    let (left, right) = sides(33, 1.0);
    assert!(left > 1.3 * right && right > 0.0, "a low key: {left} {right}");
    let (left, right) = sides(96, 1.0);
    assert!(right > 1.3 * left && left > 0.0, "a high key: {left} {right}");
    let (left, right) = sides(33, 0.0);
    assert_eq!(left, right, "with no width");

    // A track can still place a note, and a note that is cut stops at once.
    let play = grand().at(0, on(57)).at(0, pan(57, -1.0)).at(4800, event(NOTE_CUT, 57, 57, 0.0));
    let (left, right) = play.run(table::<Piano>(), 9600);
    assert!(peak(&left[..4800]) > 0.05 && peak(&right) == 0.0, "all the way to the left");
    assert!(peak(&left[4800 + 480..]) < 0.0005, "silent 10 ms after the cut: {}", peak(&left[4800 + 480..]));
    assert!(biggest_step(&left[4800..]) <= biggest_step(&left[..4800]), "without a click");
}

#[test]
fn the_knock_of_a_piano_hammer_is_heard_under_a_high_note_and_the_board_rings_with_the_strings() {
    // Three octaves above middle C the strings sound at 2093 Hz and above. What is heard
    // far below that in the first tenth of a second is the knock of the hammer.
    let below = |knock: f32| {
        let play = Play::new(table::<Piano>()).set(piano::VOLUME, 0.0).set(piano::BODY_OF, 0.0);
        let sound = piano_for(play.set(piano::KNOCK_OF, knock).at(0, on(96)), 4800);
        [150.0, 250.0, 350.0, 450.0, 550.0].iter().map(|hz| level_at(&sound, *hz)).sum::<f32>()
    };
    let (none, some, most) = (below(0.0), below(0.5), below(1.0));
    assert!(some > 10.0 * none && most > 1.8 * some, "{none} {some} {most}");

    // A note is cut after a tenth of a second. The strings stop at once, and the board
    // rings on for a moment.
    let after_the_cut = |body: f32| {
        let play = grand().set(piano::BODY_OF, body).at(0, on(60)).at(4800, event(NOTE_CUT, 60, 60, 0.0));
        peak(&piano_for(play, 9600)[4800 + 960..4800 + 1920])
    };
    assert!(after_the_cut(0.0) < 0.0005, "{}", after_the_cut(0.0));
    assert!(after_the_cut(1.0) > 0.005, "{}", after_the_cut(1.0));
}

#[test]
fn a_piano_key_that_is_struck_again_is_struck_on_the_same_strings() {
    // Middle C is struck hard, and again softly while it rings, as another note of a track.
    // When that second note ends, the dampers fall on the strings: nothing is left of the
    // first blow either.
    let again = Event { note: 1, ..key_struck(60, 0.1) };
    let play = grand().at(0, on(60)).at(4800, again).at(9600, Event { note: 1, ..off(60) });
    let sound = piano_for(play, 33_600);
    assert!(peak(tenth(&sound, 0.1)) > 0.02, "the first blow rings on under the second");
    assert!(peak(tenth(&sound, 0.6)) < 0.001, "{}", peak(tenth(&sound, 0.6)));
}

#[test]
fn the_piano_plays_many_notes_at_once_and_all_of_them_stop_when_told() {
    // 40 keys, which is more than there are voices, with the pedal down, the top keys among them.
    let play = Play::new(table::<Piano>()).set(piano::PEDAL, piano::DOWN);
    let play = (0..40).fold(play, |play, i| play.at(100 * i as usize, key_struck(40 + 2 * i, 0.9)));
    let sound =
        piano_for(play.at(24_000, event(ALL_NOTES_OFF, 0, 0, 0.0)).turn(24_000, piano::PEDAL, piano::UP), 96_000);
    assert!(sound.iter().all(|x| x.is_finite()));
    assert!((0.1..4.0).contains(&peak(&sound[..24_000])), "{}", peak(&sound[..24_000]));
    assert!(peak(&sound[72_000..]) < 0.0005, "all is quiet a second later: {}", peak(&sound[72_000..]));
}

#[test]
fn the_felt_the_unison_the_stretch_and_the_ring_of_the_piano_can_be_set() {
    let middle_c = |param: usize, value: f32, frames: usize| piano_for(grand().set(param, value).at(0, on(60)), frames);
    let (soft, hard) = (middle_c(piano::HARDNESS, 0.0, 9600), middle_c(piano::HARDNESS, 1.0, 9600));
    assert!(brightness(&hard) > 1.1 * brightness(&soft), "{} {}", brightness(&hard), brightness(&soft));

    // Strings that are tuned alike give all they have to the bridge at once.
    let left_after_3_s = |unison: f32| loudness(tenth(&middle_c(piano::UNISON, unison, 150_000), 3.0));
    assert!(left_after_3_s(1.0) > 3.0 * left_after_3_s(0.0), "{} {}", left_after_3_s(1.0), left_after_3_s(0.0));

    let left_after_1_s = |ring: f32| loudness(tenth(&middle_c(piano::RING, ring, 57_600), 1.0));
    assert!(left_after_1_s(2.0) > 2.0 * left_after_1_s(0.5), "{} {}", left_after_1_s(2.0), left_after_1_s(0.5));

    // Three octaves above middle C a piano is tuned 13 cents high: 2109 Hz and not 2093.
    let top = |stretch: f32| piano_for(grand().set(piano::STRETCH, stretch).at(0, on(96)), 24_000);
    let (stretched, equal) = (top(1.0), top(0.0));
    assert!(level_at(&stretched, 2108.8) > 2.0 * level_at(&stretched, 2093.0));
    assert!(level_at(&equal, 2093.0) > 2.0 * level_at(&equal, 2108.8));
}

#[test]
fn the_overtones_of_the_piano_ring_for_as_long_as_it_is_set_to_sing_and_its_lid_sets_how_bright_it_is() {
    // Middle C, on strings that are tuned alike, so that no tone of them beats.
    let middle_c =
        |param: usize, value: f32| piano_for(grand().set(piano::UNISON, 0.0).set(param, value).at(0, on(60)), 38_400);
    // Its fourth tone is two octaves up, and a little sharp as on any piano: 1049 Hz. This
    // is how far it falls in half a second.
    let fourth_fell = |sing: f32| {
        let sound = middle_c(piano::SING, sing);
        db_over(level_at(&sound[..9600], 1049.0), level_at(&sound[24_000..33_600], 1049.0))
    };
    let (short, as_measured, long) = (fourth_fell(0.0), fourth_fell(0.5), fourth_fell(1.0));
    assert!(short > as_measured + 6.0 && as_measured > long + 1.0, "{short} {as_measured} {long}");

    let (shut, open) = (middle_c(piano::LID, 0.0), middle_c(piano::LID, 1.0));
    let (dull, bright) = (brightness(&shut[..9600]), brightness(&open[..9600]));
    assert!(bright > 1.5 * dull, "{bright} {dull}");
    let first_tone = db_over(level_at(&open[..9600], 261.63), level_at(&shut[..9600], 261.63));
    assert!(first_tone.abs() < 1.0, "the first tone is as loud under any lid: {first_tone} dB");
}

#[test]
fn the_piano_comes_with_five_presets() {
    let names: Vec<&str> = table::<Piano>().presets.as_slice().iter().map(|preset| preset.name.as_str()).collect();
    assert_eq!(names, ["Concert grand", "Soft felt", "Bright", "Bar room", "With other instruments"]);

    // The A below middle C, held for half a second and then let go.
    let played = |name: &str| piano_for(preset_of(table::<Piano>(), name).at(0, on(57)).at(24_000, off(57)), 48_000);
    for name in names {
        let sound = played(name);
        assert!((0.03..1.0).contains(&peak(&sound)), "{name} is heard, and is not too loud: {}", peak(&sound));
        assert!(peak(tenth(&sound, 0.85)) < 0.002, "{name} is damped when the key goes up");
    }
    let (bright, soft) = (brightness(&played("Bright")[..9600]), brightness(&played("Soft felt")[..9600]));
    assert!(bright > 1.2 * soft, "{bright} {soft}");
}

// ---- The first piano, and the versions of a module

#[test]
fn the_two_versions_of_the_piano_have_one_name_and_the_kind_of_the_first_ends_in_its_number() {
    let (first, second) = (first_piano().descriptor, table::<Piano>().descriptor);
    assert_eq!((first.id.as_str(), second.id.as_str()), ("noot.piano.v1", "noot.piano"));
    assert_eq!(first.name.as_str(), second.name.as_str());
    let kinds = || noot_modules::MODULES.iter().map(|table| table.descriptor.id.as_str());
    assert!(kinds().any(|kind| kind == "noot.piano.v1") && kinds().any(|kind| kind == "noot.piano"));
}

fn first_piano() -> &'static ModuleTable {
    table::<piano::v1::Piano>()
}

/// The sound of `noot.wav` at the top of the project, with its two sides put together.
fn noot_wav() -> Vec<f32> {
    let wav = include_bytes!("../../../noot.wav");
    let data = wav.windows(4).position(|name| name == b"data").unwrap() + 8;
    let frames = u32::from_le_bytes([wav[data - 4], wav[data - 3], wav[data - 2], wav[data - 1]]) as usize / 4;
    let side = |frame: usize, side: usize| {
        let at = data + 4 * frame + 2 * side;
        i16::from_le_bytes([wav[at], wav[at + 1]]) as f32 / 32768.0
    };
    (0..frames).map(|frame| (side(frame, 0) + side(frame, 1)) / 2.0).collect()
}

#[test]
fn the_first_piano_plays_the_sound_of_noot_wav() {
    // The sound has 44100 frames a second, and its own pitch is taken as 600 Hz. So a note of
    // this pitch plays one frame of it for each frame of 48 kHz.
    let own_speed = Event { pitch: 600.0 * 48_000.0 / 44_100.0, ..on(74) };
    let (played, wav) = (Play::new(first_piano()).at(0, own_speed).run(first_piano(), 16_000).0, noot_wav());
    assert_eq!(wav.len(), 15_948);
    // How alike the two are, from -1 to 1. The sound is packed into four bits a frame, so
    // what is played is close to the file, and not the same.
    let dot = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f32>();
    let (played, wav) = (&played[100..15_900], &wav[100..15_900]);
    let alike = dot(played, wav) / (dot(played, played) * dot(wav, wav)).sqrt();
    assert!(alike > 0.99, "{alike}");
    // It is played 6 dB under the file, so that a chord has room.
    let louder = (dot(wav, wav) / dot(played, played)).sqrt();
    assert!((louder - 2.0).abs() < 0.05, "{louder}");
}

#[test]
fn the_first_piano_plays_its_sound_at_the_pitch_of_the_note() {
    // An octave down, the sound is played at half the speed: every second frame of the low
    // note is a frame of the high note.
    let played = |step: i32| Play::new(first_piano()).at(0, on(step)).run(first_piano(), 20_000).0;
    let (high, low) = (played(74), played(62));
    assert!(peak(&high[4000..8000]) > 0.1);
    for frame in 100..8000 {
        assert!((low[2 * frame] - high[frame]).abs() < 1e-5, "frame {frame}: {} and {}", low[2 * frame], high[frame]);
    }
    // At the D above the middle C it is a little under its own speed: 15948 frames last 0.37 s.
    assert_eq!(peak(&high[17_800..]), 0.0, "it has ended");
    assert_eq!(played(62), low, "and it plays the same each time");
}

#[test]
fn the_knobs_of_the_first_piano_do_nothing() {
    let played = |knobs: f32| {
        let play = (0..piano::v1::KNOBS).fold(Play::new(first_piano()), |play, knob| play.set(knob, knobs));
        play.at(0, on(60)).at(4800, on(67)).run(first_piano(), 12_000)
    };
    assert_eq!(first_piano().descriptor.params.as_slice().len(), piano::v1::KNOBS);
    assert!(first_piano().descriptor.params.as_slice().iter().all(|knob| knob.name.as_str() == "noot"));
    assert!(peak(&played(0.0).0) > 0.1);
    assert_eq!(played(0.0), played(1.0));
}

#[test]
fn a_note_of_the_first_piano_stops_soon_after_its_key_goes_up() {
    let held = Play::new(first_piano()).at(0, on(50)).run(first_piano(), 24_000).0;
    let let_go = Play::new(first_piano()).at(0, on(50)).at(4800, off(50)).run(first_piano(), 24_000).0;
    assert_eq!(held[..4800], let_go[..4800]);
    assert!(peak(&held[14_400..]) > 0.1, "a low note is long: {}", peak(&held[14_400..]));
    assert!(peak(&let_go[14_400..]) < 0.001, "{}", peak(&let_go[14_400..]));
}

// ---- Bowed strings

/// One of the four instruments at full volume, with a smooth bow, a still finger and no
/// player to make it uneven, so that the note is heard by itself.
fn strings(kind: f32) -> Play<'static> {
    Play::new(table::<Bowed>())
        .set(bowed::VOLUME, 0.0)
        .set(bowed::INSTRUMENT, kind)
        .set(bowed::NOISE, 0.0)
        .set(bowed::VIBRATO, 0.0)
        .set(bowed::PLAYER, 0.0)
}

fn bowed_for(play: Play, frames: usize) -> Vec<f32> {
    play.run(table::<Bowed>(), frames).0
}

/// A note of a pitch that is given in Hz and not as a key.
fn note_of(hz: f64, velocity: f32) -> Event {
    Event { pitch: hz, ..event(NOTE_ON, 1, 60, velocity) }
}

/// How far the tone in a second of sound that is near `hz` is from `hz`, in cents. It is found
/// as the pitch near `hz` at which there is most.
fn cents_from(sound: &[f32], hz: f32) -> f32 {
    let at = |cents: i32| level_at(sound, hz * 2f32.powf(cents as f32 / 1200.0));
    (-40..=40).max_by(|a, b| at(*a).total_cmp(&at(*b))).unwrap() as f32
}

#[test]
fn the_bowed_strings_are_silent_until_a_note_and_play_at_the_pitch_of_the_note() {
    // The A above middle C is 440 Hz.
    let (left, right) = strings(bowed::VIOLIN).at(4800, on(69)).run(table::<Bowed>(), 62_400);
    assert_eq!(peak(&left[..4800]), 0.0);
    let steady = &left[14_400..62_400];
    assert!(level_at(steady, 440.0) > 0.02, "{}", level_at(steady, 440.0));
    assert!(cents_from(steady, 440.0).abs() <= 4.0, "{} cents", cents_from(steady, 440.0));
    assert_eq!(left, right, "a note is in the middle until it is placed");

    // The pitch is the one the note is given, which is that of the tuning of the project.
    let tuned = bowed_for(strings(bowed::VIOLIN).at(0, Event { pitch: 432.0, ..on(69) }), 57_600);
    assert!(level_at(&tuned[9600..], 432.0) > 10.0 * level_at(&tuned[9600..], 440.0));
}

#[test]
fn each_of_the_four_instruments_plays_in_tune_over_its_range_and_about_as_loud_as_the_others() {
    // The lowest string of each, and then up by fifths over three octaves.
    for (kind, lowest) in
        [(bowed::VIOLIN, 196.0), (bowed::VIOLA, 130.81), (bowed::CELLO, 65.41), (bowed::DOUBLE_BASS, 41.2)]
    {
        let mut levels = Vec::new();
        for fifths in 0..6 {
            let hz = lowest * 1.5f64.powi(fifths);
            let sound = bowed_for(strings(kind).at(0, note_of(hz, 0.8)), 62_400);
            let steady = &sound[14_400..];
            let off = cents_from(steady, hz as f32);
            assert!(off.abs() <= 5.0, "{hz} Hz is {off} cents off");
            levels.push(loudness(steady));
        }
        levels.sort_by(f32::total_cmp);
        let middle = levels[levels.len() / 2];
        assert!((0.03..0.3).contains(&middle), "instrument {kind}: {middle}");
    }
}

#[test]
fn the_four_instruments_do_not_sound_alike_on_the_same_note() {
    // The G below middle C can be played on all four. Each body gives its own share of the
    // tones of the string: here the second to the tenth, next to the first.
    let shares: Vec<Vec<f32>> = [bowed::VIOLIN, bowed::VIOLA, bowed::CELLO, bowed::DOUBLE_BASS]
        .iter()
        .map(|kind| {
            let sound = bowed_for(strings(*kind).at(0, note_of(196.0, 0.8)), 48_000);
            let steady = tenth(&sound, 0.5);
            (2..=10).map(|times| db_over(level_at(steady, 196.0 * times as f32), level_at(steady, 196.0))).collect()
        })
        .collect();
    for (at, one) in shares.iter().enumerate() {
        for other in &shares[at + 1..] {
            let apart = one.iter().zip(other).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
            assert!(apart > 3.0, "{one:?} and {other:?}");
        }
    }
}

/// How much of a sound is in its highest tones: how fast its slope changes from frame to
/// frame, against how loud it is.
fn edge(sound: &[f32]) -> f32 {
    let slope: Vec<f32> = sound.windows(2).map(|w| w[1] - w[0]).collect();
    let bends: Vec<f32> = slope.windows(2).map(|w| w[1] - w[0]).collect();
    loudness(&bends) / loudness(sound)
}

#[test]
fn a_note_that_is_bowed_harder_is_louder_and_brighter() {
    let played = |velocity: f32| bowed_for(strings(bowed::CELLO).at(0, key_struck(48, velocity)), 48_000);
    let (soft, medium, hard) = (played(0.1), played(0.5), played(1.0));
    let loud = |sound: &[f32]| loudness(&sound[24_000..]);
    assert!(db_over(loud(&medium), loud(&soft)) > 6.0, "{}", db_over(loud(&medium), loud(&soft)));
    assert!(db_over(loud(&hard), loud(&medium)) > 6.0, "{}", db_over(loud(&hard), loud(&medium)));
    assert!((0.05..0.9).contains(&peak(&hard)), "the hardest stroke is loud, and not too loud: {}", peak(&hard));
    // A soft stroke is rounder: it has less of its high tones.
    let (round, bright) = (edge(&soft[24_000..]), edge(&hard[24_000..]));
    assert!(bright > 1.3 * round, "{bright} {round}");
}

#[test]
fn a_bowed_note_swells_over_its_attack_and_is_held_for_as_long_as_the_key() {
    let swell = |attack: f32| bowed_for(strings(bowed::VIOLA).set(bowed::ATTACK, attack).at(0, on(60)), 48_000);
    let (fast, slow) = (swell(10.0), swell(500.0));
    // In its first tenth of a second the fast one is nearly there, and the slow one is not half way.
    assert!(loudness(tenth(&fast, 0.0)) > 0.8 * loudness(tenth(&fast, 0.8)));
    assert!(loudness(tenth(&slow, 0.0)) < 0.5 * loudness(tenth(&slow, 0.8)));
    // It does not die away while the key is down.
    let held = bowed_for(strings(bowed::VIOLA).at(0, on(60)), 144_000);
    assert!(db_over(loudness(tenth(&held, 2.8)), loudness(tenth(&held, 0.5))).abs() < 1.0);
}

#[test]
fn when_the_key_goes_up_the_bow_stops_and_the_string_rings_for_a_moment() {
    let sound = bowed_for(strings(bowed::CELLO).at(0, on(48)).at(24_000, off(48)), 96_000);
    let held = loudness(tenth(&sound, 0.35));
    assert!(loudness(tenth(&sound, 0.55)) > 0.02 * held, "it is still heard a moment later");
    assert!(loudness(tenth(&sound, 0.55)) < 0.5 * held, "and is dying away");
    assert!(peak(&sound[72_000..]) < 0.0005, "it is gone a second later: {}", peak(&sound[72_000..]));
}

#[test]
fn a_plucked_note_starts_at_once_and_dies_away_by_itself() {
    let play = strings(bowed::CELLO).set(bowed::PLAY, bowed::PLUCKED).at(0, on(48));
    let sound = bowed_for(play, 144_000);
    assert!(peak(&sound[..2400]) > 0.5 * peak(&sound), "it is loudest at the start");
    assert!(cents_from(&sound[..24_000], 130.81).abs() <= 3.0);
    assert!(loudness(tenth(&sound, 1.0)) < 0.1 * loudness(tenth(&sound, 0.0)));
    assert!(peak(&sound[120_000..]) < 0.001 * peak(&sound));
    // A harder pluck is louder.
    let pluck = |velocity: f32| {
        bowed_for(strings(bowed::CELLO).set(bowed::PLAY, bowed::PLUCKED).at(0, key_struck(48, velocity)), 4800)
    };
    assert!(db_over(peak(&pluck(1.0)), peak(&pluck(0.3))) > 6.0);
    // At its peak a plucked note is a little under a bowed one that is played as hard.
    let bowed = bowed_for(strings(bowed::CELLO).at(0, on(48)), 24_000);
    let under = db_over(peak(&pluck(1.0)), peak(&bowed));
    assert!((-12.0..0.0).contains(&under), "{under} dB");
}

#[test]
fn the_finger_shakes_the_pitch_after_a_delay_and_not_on_the_open_string() {
    // The pitch of a stretch of a twentieth of a second, in cents from the note.
    let pitch = |sound: &[f32], seconds: f32, hz: f32| {
        let from = (seconds * RATE as f32) as usize;
        cents_from(&sound[from..from + 2400], hz)
    };
    // How far the pitch moves over the stretches of a quarter of a second from `seconds` on.
    let moves = |sound: &[f32], seconds: f32, hz: f32| {
        let pitches: Vec<f32> = (0..5).map(|i| pitch(sound, seconds + 0.05 * i as f32, hz)).collect();
        pitches.iter().fold(f32::MIN, |m, p| m.max(*p)) - pitches.iter().fold(f32::MAX, |m, p| m.min(*p))
    };
    let shaken = |hz: f64| {
        let play = strings(bowed::VIOLIN).set(bowed::VIBRATO, 1.0).set(bowed::VIBRATO_DELAY, 500.0);
        bowed_for(play.at(0, note_of(hz, 0.8)), 96_000)
    };
    // The C above middle C, with a finger on the A string.
    let fingered = shaken(523.25);
    assert!(moves(&fingered, 0.15, 523.25) < 6.0, "still at first: {}", moves(&fingered, 0.15, 523.25));
    assert!(moves(&fingered, 1.4, 523.25) > 30.0, "and then it shakes: {}", moves(&fingered, 1.4, 523.25));
    // The lowest string has no finger on it: nothing shakes it.
    let open = bowed_for(strings(bowed::VIOLIN).at(0, note_of(196.0, 0.8)), 96_000);
    assert!(shaken(196.0) == open, "the open string is the same with the vibrato and without");
}

#[test]
fn a_player_does_not_keep_a_held_note_still_and_a_machine_does() {
    // The A above middle C on a violin, held for five seconds.
    let held = |player: f32| bowed_for(strings(bowed::VIOLIN).set(bowed::PLAYER, player).at(0, on(69)), 240_000);
    // How far its level moves from the first second on, in dB, from one tenth of a second to
    // another.
    let moves = |sound: &[f32]| {
        let levels: Vec<f32> = sound[48_000..].chunks(4800).map(loudness).collect();
        let (most, least) = levels.iter().fold((0.0f32, 1.0f32), |(most, least), l| (most.max(*l), least.min(*l)));
        db_over(most, least)
    };
    let (machine, player, poor) = (moves(&held(0.0)), moves(&held(0.5)), moves(&held(1.0)));
    assert!(machine < 0.1, "a machine keeps the bow still: {machine} dB");
    assert!((0.5..4.0).contains(&player), "a player moves it a little, as in recordings: {player} dB");
    assert!(poor > 1.5 * player, "and the more the further the setting is turned: {poor} dB");

    // The note is still the note, and the same each time the song is played.
    let sound = held(0.5);
    assert!(cents_from(&sound[48_000..], 440.0).abs() <= 4.0, "{} cents", cents_from(&sound[48_000..], 440.0));
    assert!(sound == held(0.5));
}

#[test]
fn no_two_strokes_of_a_player_are_the_same_and_those_of_a_machine_are() {
    // Seven strokes of the same note, each held for half a second, a second and a half apart.
    // The volume of the module comes up under the very first one, so that one is left out.
    let strokes = |play: Play<'static>, player: f32| {
        let play = play.set(bowed::PLAYER, player);
        let all =
            (0..7).fold(play, |play, stroke| play.at(stroke * 72_000, on(69)).at(stroke * 72_000 + 24_000, off(69)));
        let sound = bowed_for(all, 7 * 72_000);
        (1..7).map(|stroke| sound[stroke * 72_000..][..24_000].to_vec()).collect::<Vec<_>>()
    };
    let (machine, player) = (strokes(strings(bowed::VIOLIN), 0.0), strokes(strings(bowed::VIOLIN), 0.5));
    assert!(apart(&machine[0], &machine[5]) < 0.01, "{}", apart(&machine[0], &machine[5]));
    assert!(apart(&player[0], &player[5]) > 0.2, "{}", apart(&player[0], &player[5]));

    // A finger that plucks has no bow to wander with. It pulls a little harder or softer each
    // time: the loudest of six plucks next to the softest.
    let plucked = || strings(bowed::VIOLIN).set(bowed::PLAY, bowed::PLUCKED);
    let spread = |strokes: &[Vec<f32>]| {
        let (most, least) = strokes
            .iter()
            .map(|stroke| peak(stroke))
            .fold((0.0f32, 1.0f32), |(most, least), p| (most.max(p), least.min(p)));
        most / least
    };
    let (machine, player) = (spread(&strokes(plucked(), 0.0)), spread(&strokes(plucked(), 1.0)));
    assert!(machine < 1.001, "{machine}");
    assert!((1.03..1.3).contains(&player), "{player}");
}

fn slide_to(step: i32) -> [Event; 2] {
    [event(NOTE_EFFECT, step as u32, bowed::SLIDE as i32, 0.0), on(step)]
}

#[test]
fn the_effect_g_slides_to_a_note_on_the_same_string_with_no_new_stroke() {
    // The A below middle C, and half a second later the C above it, on a cello.
    let [effect, to] = slide_to(60);
    let play = strings(bowed::CELLO).set(bowed::GLIDE, 100.0).set(bowed::ATTACK, 200.0);
    let slid = bowed_for(play.at(0, on(57)).at(24_000, effect).at(24_000, to), 72_000);
    assert!(level_at(tenth(&slid, 0.3), 220.0) > 5.0 * level_at(tenth(&slid, 0.3), 261.63));
    assert!(level_at(tenth(&slid, 1.2), 261.63) > 5.0 * level_at(tenth(&slid, 1.2), 220.0));
    // The bow goes on: the sound does not start again from nothing, as a new note would.
    let quietest = slid[24_000..36_000].chunks(2400).map(loudness).fold(f32::MAX, f32::min);
    assert!(quietest > 0.9 * loudness(tenth(&slid, 1.2)), "{quietest} {}", loudness(tenth(&slid, 1.2)));
    // On its way the pitch is between the two notes.
    let between = &slid[24_480..25_920];
    assert!(
        level_at(between, 233.08) + level_at(between, 246.94) > level_at(between, 220.0).max(level_at(between, 261.63))
    );

    // Without the effect the second note is on a string of its own, and the first one rings
    // on for a moment beside it.
    let apart = bowed_for(strings(bowed::CELLO).at(0, on(57)).at(24_000, off(57)).at(24_000, on(60)), 72_000);
    assert!(level_at(tenth(&apart, 0.52), 220.0) > 5.0 * level_at(tenth(&slid, 0.52), 220.0));

    // A note that is slid to is about as loud as one of that pitch that is bowed on the same
    // string. Here it is an octave up the top string of a double bass.
    let [effect, to] = slide_to(56);
    let up = bowed_for(strings(bowed::DOUBLE_BASS).at(0, on(44)).at(24_000, effect).at(24_000, to), 96_000);
    let bowed_there = bowed_for(strings(bowed::DOUBLE_BASS).at(0, on(56)), 48_000);
    let louder = db_over(loudness(tenth(&up, 1.8)), loudness(tenth(&bowed_there, 0.8)));
    assert!(louder.abs() < 1.0, "{louder} dB");
}

#[test]
fn with_legato_a_note_that_starts_while_another_is_held_takes_over_its_string() {
    let legato = || strings(bowed::CELLO).set(bowed::LEGATO, bowed::ON).set(bowed::GLIDE, 30.0);
    // The first key is still down when the second goes down: one string, which moves.
    let tied = bowed_for(legato().at(0, on(57)).at(24_000, on(60)), 72_000);
    assert!(level_at(tenth(&tied, 1.2), 220.0) < 0.05 * level_at(tenth(&tied, 1.2), 261.63));
    // The first key went up before: two notes, and the first rings on for a moment.
    let apart = bowed_for(legato().at(0, on(57)).at(23_000, off(57)).at(24_000, on(60)), 72_000);
    assert!(level_at(&apart[24_000..28_800], 220.0) > 3.0 * level_at(&tied[24_000..28_800], 220.0));
    // With legato off both sound together.
    let both = bowed_for(strings(bowed::CELLO).at(0, on(57)).at(24_000, on(60)), 72_000);
    assert!(level_at(tenth(&both, 1.2), 220.0) > 0.3 * level_at(tenth(&both, 1.2), 261.63));
}

#[test]
fn the_bow_can_be_moved_and_pressed_and_its_hair_made_rough() {
    let a = |param: usize, value: f32| bowed_for(strings(bowed::VIOLIN).set(param, value).at(0, on(64)), 48_000);
    let steady = |sound: &[f32]| sound[24_000..].to_vec();
    // Close to the bridge it is louder and harder than over the fingerboard, where it is round.
    let (far, near) = (steady(&a(bowed::POSITION, 0.0)), steady(&a(bowed::POSITION, 1.0)));
    assert!(db_over(loudness(&near), loudness(&far)) > 3.0, "{}", db_over(loudness(&near), loudness(&far)));
    assert!(edge(&near) > 1.5 * edge(&far), "{} {}", edge(&near), edge(&far));
    // A bow that presses harder is brighter.
    let (light, heavy) = (steady(&a(bowed::PRESSURE, 0.0)), steady(&a(bowed::PRESSURE, 0.8)));
    assert!(edge(&heavy) > 1.5 * edge(&light), "{} {}", edge(&heavy), edge(&light));
    // The noise is between the tones of the note: 329.63 Hz is the E above middle C.
    let between = |sound: &[f32]| level_at(sound, 329.63 * 2.5) / level_at(sound, 329.63);
    let (smooth, rough) = (steady(&a(bowed::NOISE, 0.0)), steady(&a(bowed::NOISE, 1.0)));
    assert!(between(&rough) > 20.0 * between(&smooth), "{} {}", between(&rough), between(&smooth));
}

#[test]
fn the_volume_of_a_bowed_note_can_be_moved_while_it_sounds_and_a_cut_stops_it() {
    let play = strings(bowed::VIOLA).at(0, key_struck(60, 0.9)).at(24_000, event(NOTE_VOLUME, 60, 60, 0.3));
    let sound = bowed_for(play, 72_000);
    let fell = db_over(loudness(tenth(&sound, 1.2)), loudness(tenth(&sound, 0.35)));
    assert!((-18.0..-10.0).contains(&fell), "{fell} dB");
    assert!(biggest_step(&sound[23_900..26_000]) < 1.5 * biggest_step(&sound[12_000..23_900]), "with no click");

    let cut = bowed_for(strings(bowed::VIOLA).at(0, on(60)).at(24_000, event(NOTE_CUT, 60, 60, 0.0)), 36_000);
    // The string stops in a few milliseconds. The body rings for a moment longer.
    assert!(peak(&cut[24_000 + 480..]) < 0.3 * peak(&cut[..24_000]), "{}", peak(&cut[24_000 + 480..]));
    assert!(peak(&cut[24_000 + 7200..]) < 0.001, "{}", peak(&cut[24_000 + 7200..]));
    assert!(biggest_step(&cut[23_900..]) < 1.5 * biggest_step(&cut[12_000..23_900]), "with no click");
}

#[test]
fn a_bowed_note_can_be_placed_between_left_and_right() {
    let play = strings(bowed::VIOLIN).at(0, on(69)).at(0, pan(69, 1.0));
    let (left, right) = play.run(table::<Bowed>(), 48_000);
    assert!(loudness(&right[24_000..]) > 10.0 * loudness(&left[24_000..]));
}

#[test]
fn the_bowed_strings_play_many_notes_at_once_and_all_of_them_stop_when_told() {
    // 12 notes, which is more than there are voices.
    let play = (0..12).fold(strings(bowed::VIOLA), |play, i| play.at(400 * i as usize, key_struck(48 + 3 * i, 0.9)));
    let sound = bowed_for(play.at(24_000, event(ALL_NOTES_OFF, 0, 0, 0.0)), 96_000);
    assert!(sound.iter().all(|x| x.is_finite()));
    assert!((0.1..4.0).contains(&peak(&sound[..24_000])), "{}", peak(&sound[..24_000]));
    assert!(peak(&sound[72_000..]) < 0.0005, "all is quiet a second later: {}", peak(&sound[72_000..]));
}

#[test]
fn another_instrument_can_be_chosen_while_the_module_plays() {
    let play = strings(bowed::VIOLIN).at(0, on(60)).turn(24_000, bowed::INSTRUMENT, bowed::CELLO).at(48_000, on(48));
    let sound = bowed_for(play, 96_000);
    assert!(sound.iter().all(|x| x.is_finite()));
    assert!(peak(&sound[28_800..48_000]) < 0.001, "what sounded of the violin has stopped");
    assert!(level_at(tenth(&sound, 1.8), 130.81) > 0.01, "and the cello plays");
}

#[test]
fn the_bowed_strings_come_with_nine_presets() {
    let names: Vec<&str> = table::<Bowed>().presets.as_slice().iter().map(|preset| preset.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "Violin",
            "Viola",
            "Cello",
            "Double bass",
            "Plucked violin",
            "Plucked double bass",
            "Legato cello",
            "At the bridge",
            "Over the fingerboard"
        ]
    );
    // The G below middle C, held for half a second and then let go.
    for name in names {
        let sound = bowed_for(preset_of(table::<Bowed>(), name).at(0, on(55)).at(24_000, off(55)), 120_000);
        assert!((0.02..1.0).contains(&peak(&sound)), "{name} is heard, and is not too loud: {}", peak(&sound));
        assert!(peak(&sound[96_000..]) < 0.002, "{name} has died away two seconds later");
    }
}

// ---- Tuned percussion

/// One of the instruments at full volume.
fn bars(kind: f32) -> Play<'static> {
    Play::new(table::<Bars>()).set(bars::VOLUME, 0.0).set(bars::TYPE, kind)
}

fn struck_for(play: Play, frames: usize) -> Vec<f32> {
    play.run(table::<Bars>(), frames).0
}

const EVERY_TYPE: [f32; 7] = [
    bars::MARIMBA,
    bars::XYLOPHONE,
    bars::VIBRAPHONE,
    bars::GLOCKENSPIEL,
    bars::CELESTA,
    bars::TUBULAR_BELLS,
    bars::STEELPAN,
];

#[test]
fn tuned_percussion_is_silent_until_a_note_and_plays_at_the_pitch_of_the_note() {
    for kind in EVERY_TYPE {
        // The A above middle C is 440 Hz.
        let (left, right) = bars(kind).set(bars::RING, 4.0).at(4800, on(69)).run(table::<Bars>(), 14_400);
        assert_eq!(peak(&left[..4800]), 0.0);
        let note = level_at(&left[4800..], 440.0);
        assert!(note > 0.02, "type {kind}: {note}");
        assert!(level_at(&left[4800..], 415.3) < 0.2 * note && level_at(&left[4800..], 466.16) < 0.2 * note);
        assert_eq!(left, right, "a note starts in the middle");
    }
    // The pitch is the one the note is given, which is that of the tuning of the project.
    let tuned = struck_for(bars(bars::VIBRAPHONE).at(0, Event { pitch: 432.0, ..on(69) }), 48_000);
    assert!(level_at(&tuned, 432.0) > 10.0 * level_at(&tuned, 440.0));
}

#[test]
fn each_type_of_tuned_percussion_has_its_own_overtones() {
    // The start of the A below middle C, which is 220 Hz, struck with a hard mallet near
    // the end of the bar: how loud the tone is that is so many times the note, next to
    // the note itself.
    let overtone = |kind: f32, times: f32| {
        let play = bars(kind).set(bars::MALLET, 1.0).set(bars::AT, 1.0).set(bars::TUBE, 0.0);
        overtone(&struck_for(play.at(0, on(57)), 4800), 220.0, times)
    };
    assert!(overtone(bars::MARIMBA, 4.0) > 0.1, "a marimba has its first overtone two octaves up");
    assert!(overtone(bars::MARIMBA, 3.0) < 0.02);
    assert!(overtone(bars::XYLOPHONE, 3.0) > 0.1, "a xylophone has it a twelfth up");
    assert!(overtone(bars::XYLOPHONE, 4.0) < 0.02);
    assert!(overtone(bars::VIBRAPHONE, 4.0) > 0.1 && overtone(bars::VIBRAPHONE, 3.0) < 0.02);
    assert!(overtone(bars::GLOCKENSPIEL, 2.756) > 0.2, "a plain bar of steel has it at 2.756 times the note");
    assert!(
        overtone(bars::CELESTA, 2.756) > 0.03 && overtone(bars::CELESTA, 2.756) < overtone(bars::GLOCKENSPIEL, 2.756)
    );
    assert!(overtone(bars::TUBULAR_BELLS, 2.0) > 2.0, "a tube is loudest an octave above the note that is heard");
}

#[test]
fn each_type_rings_for_its_own_time_and_the_ring_setting_makes_that_longer_or_shorter() {
    // How many dB the A above middle C falls in a third of a second.
    let falls = |play: Play| {
        let sound = struck_for(play.set(bars::TUBE, 0.0).at(0, on(69)), 24_000);
        db_over(level_at(tenth(&sound, 0.05), 440.0), level_at(tenth(&sound, 0.05 + 1.0 / 3.0), 440.0))
    };
    let (marimba, xylophone) = (falls(bars(bars::MARIMBA)), falls(bars(bars::XYLOPHONE)));
    let (vibraphone, bells) = (falls(bars(bars::VIBRAPHONE).set(bars::MOTOR, 0.0)), falls(bars(bars::TUBULAR_BELLS)));
    assert!(xylophone > 1.5 * marimba, "a xylophone is short: {xylophone} and {marimba}");
    assert!(marimba > 3.0 * vibraphone, "a vibraphone rings for a long time: {marimba} and {vibraphone}");
    assert!(bells < vibraphone, "and tubular bells for longer still: {bells} and {vibraphone}");

    let twice = falls(bars(bars::MARIMBA).set(bars::RING, 2.0));
    assert!((marimba / twice - 2.0).abs() < 0.1, "twice as long: {marimba} and {twice}");
}

#[test]
fn a_harder_mallet_and_a_harder_hit_are_brighter_and_the_tube_makes_the_note_fuller() {
    // The note starts a tenth of a second in, when the volume of the module has settled.
    let start =
        |play: Play, velocity: f32| struck_for(play.at(4800, event(NOTE_ON, 57, 57, velocity)), 9600)[4800..].to_vec();
    let vibes = || bars(bars::VIBRAPHONE).set(bars::MOTOR, 0.0);
    // The first overtone of a vibraphone is two octaves above the note, which is at 220 Hz.
    let bright = |sound: &[f32]| overtone(sound, 220.0, 4.0);
    let (soft, hard) = (start(vibes().set(bars::MALLET, 0.0), 1.0), start(vibes().set(bars::MALLET, 1.0), 1.0));
    assert!(bright(&hard) > 5.0 * bright(&soft), "{} and {}", bright(&hard), bright(&soft));
    assert!(peak(&hard[..4]) > 0.05 && peak(&soft[..4]) < 0.005, "a hard mallet has a click at the start");

    let (gently, firmly) = (start(vibes(), 0.3), start(vibes(), 1.0));
    assert!(peak(&firmly) > 2.0 * peak(&gently));
    assert!(bright(&firmly) > 1.5 * bright(&gently), "{} and {}", bright(&firmly), bright(&gently));

    let note = |tube: f32| level_at(&start(vibes().set(bars::TUBE, tube), 1.0), 220.0);
    assert!(note(1.0) > 2.5 * note(0.0), "{} and {}", note(1.0), note(0.0));
}

#[test]
fn a_celesta_and_tubular_bells_are_darker_when_they_are_played_less_hard() {
    // The A below middle C, which is 220 Hz, played at full strength and at half of it. How
    // many dB the tone that is `times` the note loses by that, next to the loudest tone of
    // the instrument, which is `loudest` times the note.
    let darker = |kind: f32, times: f32, loudest: f32| {
        let start = |velocity: f32| struck_for(bars(kind).at(4800, blown_at(57, velocity)), 14_400)[4800..].to_vec();
        let share = |sound: &[f32]| db_over(level_at(sound, 220.0 * times), level_at(sound, 220.0 * loudest));
        share(&start(1.0)) - share(&start(0.5))
    };
    // The overtone of a celesta is 2.756 times the note. A glockenspiel has the same one, and
    // loses less of it: there the softer mallet of a softer stroke is all that takes it away.
    let (celesta, glockenspiel) = (darker(bars::CELESTA, 2.756, 1.0), darker(bars::GLOCKENSPIEL, 2.756, 1.0));
    assert!((3.5..4.5).contains(&celesta), "{celesta} dB");
    assert!((1.0..2.0).contains(&glockenspiel), "{glockenspiel} dB");
    // Tubular bells are loudest an octave above the note that is heard. What is above that
    // falls, and the more the higher it is.
    let (low, high) = (darker(bars::TUBULAR_BELLS, 2.99, 2.0), darker(bars::TUBULAR_BELLS, 5.56, 2.0));
    assert!((1.3..2.0).contains(&low) && (7.7..9.5).contains(&high), "{low} dB and {high} dB");
}

// ---- The roll of the tuned percussion

/// A xylophone whose notes are short, with the roll on: a stroke every fifth of a second,
/// which is 9600 frames. The roll is at full strength from its first stroke, and stays there.
fn rolling() -> Play<'static> {
    let roll = bars(bars::XYLOPHONE).set(bars::RING, 0.25).set(bars::ROLL, 1.0).set(bars::ROLL_STEP, 200.0);
    let at_once = roll.set(bars::ROLL_ATTACK, 1.0).set(bars::ROLL_DECAY, 1.0);
    at_once.set(bars::ROLL_SUSTAIN, 1.0).set(bars::ROLL_RELEASE, 1.0)
}

/// The A an octave above the A above middle C. On `rolling` it has died away after a tenth
/// of a second.
const HIGH_A: i32 = 81;
/// The notes of these tests start a tenth of a second in, when the volume of the module
/// has settled.
const ROLL_FROM: usize = 4800;

/// How loud each stroke of `rolling` is, for so many seconds from the start of the note:
/// the first tenth of a second of each fifth of a second.
fn strokes(play: Play, seconds: usize) -> Vec<f32> {
    let sound = struck_for(play.at(ROLL_FROM, on(HIGH_A)), ROLL_FROM + 48_000 * seconds);
    sound[ROLL_FROM..].as_chunks::<9600>().0.iter().map(|step| loudness(&step[..4800])).collect()
}

#[test]
fn with_the_roll_on_a_note_is_struck_again_and_again_while_its_key_is_down() {
    let (once, rolled) = (strokes(rolling().set(bars::ROLL, 0.0), 2), strokes(rolling(), 2));
    assert!(once[0] > 0.02 && once[1..].iter().all(|later| *later < 0.001 * once[0]), "one stroke: {once:?}");
    // Ten strokes in two seconds, each as loud as the first.
    assert!(rolled.iter().all(|stroke| (stroke / once[0] - 1.0).abs() < 0.1), "{rolled:?} and {}", once[0]);

    // Between two strokes there is no other: the second tenth of each fifth is silent.
    let sound = struck_for(rolling().at(ROLL_FROM, on(HIGH_A)), ROLL_FROM + 96_000);
    let between =
        sound[ROLL_FROM..].as_chunks::<9600>().0.iter().map(|step| loudness(&step[4800..])).fold(0.0, f32::max);
    assert!(between < 0.01 * once[0], "{between}");

    // A shorter step is more strokes: twenty in the same time.
    let faster = struck_for(rolling().set(bars::ROLL_STEP, 100.0).at(ROLL_FROM, on(HIGH_A)), ROLL_FROM + 96_000);
    let twenty: Vec<f32> =
        faster[ROLL_FROM..].as_chunks::<4800>().0.iter().map(|step| loudness(&step[..2400])).collect();
    assert!(twenty.iter().all(|stroke| *stroke > 0.7 * once[0]), "{twenty:?}");
}

#[test]
fn a_roll_comes_in_over_its_attack_and_its_weak_strokes_are_softer_as_well_as_quieter() {
    // The attack is two seconds, so the stroke after one second is half as strong.
    let slow = || rolling().set(bars::ROLL_ATTACK, 2000.0);
    let loud = strokes(slow(), 3);
    assert!(loud[1] < 0.2 * loud[0], "the note itself is struck in full, and the roll starts weak: {loud:?}");
    assert!(loud.windows(2).skip(1).take(9).all(|pair| pair[1] > pair[0]), "each stroke is stronger: {loud:?}");
    assert!((0.35..0.6).contains(&(loud[5] / loud[10])), "half way it is about half as strong: {loud:?}");
    assert!((loud[10] / loud[0] - 1.0).abs() < 0.1, "after the attack it is as strong as the note: {loud:?}");
    assert!((loud[11] / loud[10] - 1.0).abs() < 0.1, "and it stays so: {loud:?}");

    // A weak stroke is struck with a softer mallet, as a note is that is played less hard:
    // it has less of its overtone, a twelfth above the note, which is at 880 Hz.
    let sound = struck_for(slow().at(ROLL_FROM, on(HIGH_A)), ROLL_FROM + 115_200);
    let bright = |stroke: usize| overtone(&sound[ROLL_FROM + 9600 * stroke..][..4800], 880.0, 3.0);
    assert!(bright(10) > 1.5 * bright(3), "{} and {}", bright(10), bright(3));
}

#[test]
fn a_roll_falls_to_its_sustain_over_its_decay_and_fades_over_its_release_once_the_key_is_up() {
    // The decay is one second and the sustain is a half. The key goes up after two seconds,
    // and the release is one second.
    let play = rolling().set(bars::ROLL_DECAY, 1000.0).set(bars::ROLL_SUSTAIN, 0.5).set(bars::ROLL_RELEASE, 1000.0);
    let loud = strokes(play.at(ROLL_FROM + 96_000, off(HIGH_A)), 4);
    let against_the_first = |stroke: usize| loud[stroke] / loud[0];
    assert!((0.65..0.9).contains(&against_the_first(2)), "it is falling 0.4 seconds in: {loud:?}");
    assert!((0.35..0.6).contains(&against_the_first(5)), "after the decay it is at the sustain: {loud:?}");
    assert!((0.35..0.6).contains(&against_the_first(9)), "and it stays there while the key is down: {loud:?}");
    // The key is up: after 0.4 seconds of the release the roll is at 0.6 of the sustain.
    assert!((0.15..0.4).contains(&against_the_first(12)), "{loud:?}");
    assert!(loud[12] > loud[13] && loud[13] > loud[14], "each stroke is weaker: {loud:?}");
    assert!(loud[15..].iter().all(|stroke| *stroke < 0.001 * loud[0]), "after the release there are none: {loud:?}");
}

#[test]
fn the_strokes_of_a_roll_add_to_what_still_rings_and_about_as_much_on_one_bar_as_on_another() {
    // A vibraphone rings for a long time. The roll has a stroke every tenth of a second.
    let vibes = || bars(bars::VIBRAPHONE).set(bars::MOTOR, 0.0).set(bars::ROLL_STEP, 100.0).set(bars::ROLL_ATTACK, 1.0);
    let vibes = || vibes().set(bars::ROLL_DECAY, 1.0).set(bars::ROLL_SUSTAIN, 1.0);
    let third_second =
        |play: Play, hz: f64| loudness(&struck_for(play.at(0, Event { pitch: hz, ..on(69) }), 144_000)[96_000..]);
    let (once, rolled) = (third_second(vibes(), 440.0), third_second(vibes().set(bars::ROLL, 1.0), 440.0));
    assert!(rolled > 2.0 * once, "{rolled} and {once}");

    // Strokes that fell just at the step would all meet a bar of 440 Hz at the same place
    // in its turn and push it on, and on a bar of 445 Hz each would stop what the last one
    // started. Each stroke is a moment late, by chance, as on a kettledrum.
    let loud = |hz: f64| db_over(third_second(vibes().set(bars::ROLL, 1.0), hz), 1.0);
    let (low, middle, high) = (loud(440.0), loud(445.0), loud(450.0));
    assert!((middle - low).abs() < 3.0 && (middle - high).abs() < 3.0, "{low} dB, {middle} dB and {high} dB");
}

#[test]
fn a_kettledrum_and_a_steelpan_roll_too() {
    for kind in [bars::TIMPANI, bars::STEELPAN] {
        // The roll comes in over half a second. The last half of the second second is heard.
        let play = || bars(kind).set(bars::ROLL_STEP, 100.0).set(bars::ROLL_ATTACK, 500.0).set(bars::ROLL_SUSTAIN, 1.0);
        let end = |play: Play| loudness(&struck_for(play.at(0, on(57)), 96_000)[72_000..]);
        let (once, rolled) = (end(play()), end(play().set(bars::ROLL, 1.0)));
        assert!(rolled > 2.0 * once, "type {kind}: {rolled} and {once}");
    }
}

#[test]
fn a_cut_a_stop_for_all_notes_and_the_switch_end_a_roll_at_once() {
    // The release is ten seconds. One second into the note, the roll is stopped.
    let play = || rolling().set(bars::ROLL_RELEASE, 10_000.0);
    let stop = ROLL_FROM + 48_000;
    let after = |play: Play| strokes(play, 3)[6..].iter().copied().fold(0.0, f32::max);
    let heard = strokes(play(), 3)[0];
    assert!(after(play()) > 0.9 * heard, "left alone, it goes on");
    assert!(after(play().at(stop, off(HIGH_A))) > 0.5 * heard, "with the key up, it fades for ten seconds");
    assert!(after(play().at(stop, event(NOTE_CUT, HIGH_A as u32, HIGH_A, 0.0))) < 0.001 * heard, "a cut");
    assert!(after(play().at(stop, event(ALL_NOTES_OFF, 0, 0, 0.0))) < 0.001 * heard, "a stop for all notes");
    assert!(after(play().turn(stop, bars::ROLL, 0.0)) < 0.001 * heard, "the switch");
}

#[test]
fn a_bar_that_damps_when_its_key_goes_up_is_damped_when_its_roll_has_ended() {
    // A vibraphone that damps. The key goes up after half a second, and the roll fades
    // for half a second more.
    let vibes = bars(bars::VIBRAPHONE).set(bars::MOTOR, 0.0).set(bars::KEY_UP, bars::DAMPS);
    let roll = vibes.set(bars::ROLL, 1.0).set(bars::ROLL_STEP, 100.0).set(bars::ROLL_RELEASE, 500.0);
    let sound = struck_for(roll.at(0, on(69)).at(24_000, off(69)), 96_000);
    let (rolling, fading, ended) = (loudness(tenth(&sound, 0.4)), loudness(tenth(&sound, 0.7)), peak(&sound[72_000..]));
    assert!(fading > 0.3 * rolling, "the bar is free while the roll fades: {fading} and {rolling}");
    assert!(ended < 0.01 * rolling, "half a second after the roll has ended, the bar is still: {ended}");
}

#[test]
fn a_new_volume_for_a_note_sets_how_hard_the_strokes_of_its_roll_are_from_then_on() {
    for kind in [bars::XYLOPHONE, bars::TIMPANI] {
        // One second in, the note is turned down to a quarter.
        let play = rolling().set(bars::TYPE, kind).at(0, on(HIGH_A));
        let quieter = play.at(48_000, event(NOTE_VOLUME, HIGH_A as u32, HIGH_A, 0.25));
        let sound = struck_for(quieter, 96_000);
        let (before, after) = (loudness(&sound[28_800..48_000]), loudness(&sound[76_800..]));
        assert!((0.1..0.4).contains(&(after / before)), "type {kind}: {after} and {before}");
    }
}

#[test]
fn where_a_bar_is_struck_sets_which_overtones_it_has() {
    let first_overtone = |at: f32| {
        let play = bars(bars::MARIMBA).set(bars::MALLET, 1.0).set(bars::AT, at);
        level_at(&struck_for(play.at(0, on(57)), 4800), 880.0)
    };
    let (middle, off_middle) = (first_overtone(0.0), first_overtone(0.5));
    assert!(off_middle > 0.05, "{off_middle}");
    assert!(middle < 0.05 * off_middle, "that overtone does not move in the middle of the bar: {middle}");
}

#[test]
fn the_motor_of_the_vibraphone_makes_the_note_wobble_and_the_other_types_have_none() {
    // How loud the A above middle C is in each twentieth of a second of its first second.
    // The discs turn five times a second.
    let levels = |kind: f32, motor: f32| {
        let play = bars(kind).set(bars::MOTOR, motor).set(bars::MOTOR_RATE, 5.0).set(bars::RING, 4.0);
        let sound = struck_for(play.at(0, on(69)), 50_400);
        sound[2400..].as_chunks::<2400>().0.iter().map(|piece| level_at(piece, 440.0)).collect::<Vec<f32>>()
    };
    let rises = |levels: Vec<f32>| levels.windows(2).filter(|pair| pair[1] > pair[0]).count();
    assert_eq!(rises(levels(bars::VIBRAPHONE, 0.0)), 0, "with the motor off the note only dies away");
    let wobbles = rises(levels(bars::VIBRAPHONE, 1.0));
    assert!((4..=10).contains(&wobbles), "it comes back up five times in the second: {wobbles}");
    assert_eq!(rises(levels(bars::MARIMBA, 1.0)), 0, "a marimba has no motor");
}

#[test]
fn letting_go_of_the_key_lets_a_bar_ring_on_unless_it_is_set_to_damp() {
    let played = |key_up: f32, stop: Event| {
        let play = bars(bars::VIBRAPHONE).set(bars::MOTOR, 0.0).set(bars::KEY_UP, key_up);
        struck_for(play.at(0, on(57)).at(12_000, stop), 36_000)
    };
    let let_go = event(NOTE_OFF, 57, 57, 0.0);
    let rings_on = played(bars::RINGS_ON, let_go);
    assert!(peak(tenth(&rings_on, 0.6)) > 0.5 * peak(tenth(&rings_on, 0.1)));
    let damped = played(bars::DAMPS, let_go);
    assert!(peak(tenth(&damped, 0.1)) > 0.1, "it rings while the key is held");
    assert!(peak(tenth(&damped, 0.6)) < 0.0001, "and has stopped a third of a second after it is let go");
    assert!(biggest_step(&damped[12_000..]) <= biggest_step(&damped[..12_000]), "without a click");
    // When every note is told to stop, as when the song stops, the bars are damped.
    let stopped = played(bars::RINGS_ON, event(ALL_NOTES_OFF, 0, 0, 0.0));
    assert!(peak(tenth(&stopped, 0.6)) < 0.0001);
}

#[test]
fn several_bars_ring_at_once_and_a_seventeenth_note_takes_the_place_of_the_oldest() {
    // The low A at 110 Hz, and then so many more notes from the A at 440 Hz up. How loud
    // the low A is after that.
    let low_a_after = |more: i32| {
        let play = bars(bars::VIBRAPHONE).set(bars::MOTOR, 0.0).at(0, on(45));
        let play = (0..more).fold(play, |play, i| play.at(100 + 100 * i as usize, on(69 + i)));
        level_at(&struck_for(play, 28_800)[4800..], 110.0)
    };
    assert!(low_a_after(15) > 0.05, "sixteen notes ring at once: {}", low_a_after(15));
    assert!(low_a_after(16) < 0.1 * low_a_after(15), "{} and {}", low_a_after(16), low_a_after(15));
}

#[test]
fn a_bar_that_is_cut_stops_at_once_and_a_pan_places_it() {
    let play = bars(bars::VIBRAPHONE).at(0, on(57)).at(0, pan(57, -1.0)).at(4800, event(NOTE_CUT, 57, 57, 0.0));
    let (left, right) = play.run(table::<Bars>(), 9600);
    assert!(peak(&left[..4800]) > 0.1 && peak(&right) == 0.0, "all the way to the left");
    assert_eq!(peak(&left[4800 + 240..]), 0.0, "silent 5 ms after the cut");
    assert!(biggest_step(&left[4800..]) <= biggest_step(&left[..4800]), "without a click");
}

// ---- Acid synth

/// An acid synth at full volume. The filter is half open, so that the note itself gets
/// through whatever the envelope does.
fn acid() -> Play<'static> {
    Play::new(table::<Acid>()).set(acid::VOLUME, 0.0).set(acid::CUTOFF, 2000.0)
}

fn acid_for(play: Play, frames: usize) -> Vec<f32> {
    play.run(table::<Acid>(), frames).0
}

#[test]
fn the_acid_synth_comes_with_five_sounds() {
    let presets = table::<Acid>().presets.as_slice();
    let names: Vec<&str> = presets.iter().map(|preset| preset.name.as_str()).collect();
    assert_eq!(names, ["Classic", "Rubber", "Scream", "Deep", "Pluck"]);
    assert!(presets[0].sets.as_slice().is_empty(), "the first is a new module");
    let played = |name: &str| acid_for(preset_of(table::<Acid>(), name).at(0, on(45)).at(24_000, off(45)), 48_000);
    for name in &names {
        assert!((0.03..1.0).contains(&peak(&played(name))), "{name} is heard, and is not too loud");
    }
    // The A at 110 Hz, for a fifth of a second: Deep plays it an octave down.
    let turns = |name: &str| cycles(&played(name)[2400..12_000]);
    assert_eq!((turns("Rubber"), turns("Deep")), (22, 11));
    // How bright each is in its first 10 ms, and from 0.1 s to 0.2 s.
    let bright = |name: &str| (sharpness(&played(name)[48..480]), sharpness(&played(name)[4800..9600]));
    let (pluck, scream, classic) = (bright("Pluck"), bright("Scream"), bright("Classic"));
    assert!(pluck.0 > 2.5 * pluck.1 && pluck.1 < 0.6 * classic.1, "the filter of the pluck has shut: {pluck:?}");
    assert!(scream.1 > 2.0 * classic.1 && scream.1 > 4.0 * pluck.1, "that of the scream is open: {scream:?}");
}

/// How much of a sound is in its high end: how big its steps from frame to frame are, next
/// to how big the sound is. A wave with sharp edges has far more than a round one.
fn sharpness(sound: &[f32]) -> f32 {
    let steps: f32 = sound.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum();
    (steps / sound.iter().map(|x| x * x).sum::<f32>()).sqrt()
}

/// The effect of the acid synth that comes just before a note: its letter and its number.
fn marked(command: char, value: u8) -> Event {
    event(NOTE_EFFECT, 0, command as i32, value as f32)
}

#[test]
fn the_acid_synth_is_silent_until_a_note_and_plays_at_the_pitch_of_the_note() {
    // The A above middle C is 440 Hz.
    let (left, right) = acid().at(4800, on(69)).run(table::<Acid>(), 14_400);
    assert_eq!(peak(&left[..4800]), 0.0);
    let note = level_at(&left[4800..], 440.0);
    assert!(note > 0.05, "{note}");
    assert!(level_at(&left[4800..], 415.3) < 0.2 * note && level_at(&left[4800..], 466.16) < 0.2 * note);
    assert_eq!(left, right, "a note starts in the middle");

    let up_an_octave = acid_for(acid().set(acid::TUNING, 12.0).at(0, on(57)), 9600);
    assert!(level_at(&up_an_octave, 440.0) > 10.0 * level_at(&up_an_octave, 220.0), "tuned 12 semitones up");
}

#[test]
fn the_acid_synth_plays_one_note_at_a_time() {
    // The low A is not let go, and the A above it starts all the same.
    let sound = acid_for(acid().at(0, on(57)).at(9600, on(69)), 24_000);
    assert!(level_at(&sound[..9600], 220.0) > 0.05);
    let second = &sound[14_400..];
    assert!(level_at(second, 440.0) > 0.05 && level_at(second, 220.0) < 0.05 * level_at(second, 440.0));
}

#[test]
fn a_saw_has_every_overtone_and_a_square_only_the_odd_ones() {
    let second = |wave: f32| {
        let play = acid().set(acid::WAVE, wave).set(acid::CUTOFF, 8000.0).set(acid::RESONANCE, 0.0);
        overtone(&acid_for(play.at(0, on(57)), 9600)[4800..], 220.0, 2.0)
    };
    assert!(
        second(acid::SAW) > 0.3 && second(acid::SQUARE) < 0.02,
        "{} and {}",
        second(acid::SAW),
        second(acid::SQUARE)
    );
}

#[test]
fn the_envelope_opens_the_filter_at_the_start_of_a_note_and_the_decay_is_how_long_it_takes_to_shut() {
    // The low A at 110 Hz, a tenth of a second in. How much there is of its tenth overtone
    // in a tenth of a second from just after its start, and from half a second on.
    let tenth = |play: Play| {
        let sound = acid_for(play.set(acid::CUTOFF, 200.0).set(acid::RESONANCE, 0.0).at(4800, on(45)), 33_600);
        (overtone(&sound[5280..10_080], 110.0, 10.0), overtone(&sound[28_800..33_600], 110.0, 10.0))
    };
    let (start, later) = tenth(acid().set(acid::ENVELOPE, 1.0).set(acid::DECAY, 600.0));
    assert!(start > 10.0 * later, "open and then shut: {start} and {later}");
    let (shut, _) = tenth(acid().set(acid::ENVELOPE, 0.0));
    assert!(start > 10.0 * shut, "with no envelope it does not open: {start} and {shut}");
    let (_, still_open) = tenth(acid().set(acid::ENVELOPE, 1.0).set(acid::DECAY, 3000.0));
    assert!(still_open > 10.0 * later, "a long decay: {still_open} and {later}");
}

#[test]
fn the_resonance_of_the_acid_synth_lifts_what_is_at_its_cutoff() {
    // The filter stays at 880 Hz, which is the fourth overtone of the A at 220 Hz.
    let fourth = |resonance: f32| {
        let play = acid().set(acid::CUTOFF, 880.0).set(acid::ENVELOPE, 0.0).set(acid::RESONANCE, resonance);
        overtone(&acid_for(play.at(0, on(57)), 14_400)[4800..], 220.0, 4.0)
    };
    assert!(fourth(0.9) > 3.0 * fourth(0.0), "{} and {}", fourth(0.9), fourth(0.0));
}

#[test]
fn a_note_marked_to_slide_glides_from_the_note_before_and_is_not_struck_again() {
    // The A at 220 Hz for half a second, and then the A at 440 Hz with the mark or without.
    let to_the_next = |mark: Option<Event>| {
        let play = acid().set(acid::CUTOFF, 200.0).set(acid::ENVELOPE, 1.0).set(acid::DECAY, 200.0).at(0, on(57));
        let play = mark.into_iter().fold(play, |play, mark| play.at(24_000, mark));
        acid_for(play.at(24_000, on(69)).at(24_000, off(57)), 48_000)[24_000..].to_vec()
    };
    let (struck, slid) = (to_the_next(None), to_the_next(Some(marked(acid::SLIDE, 0))));

    // How many times the wave goes round in the first hundredth of a second: 4.4 at 440 Hz.
    assert!(cycles(&struck[..480]) >= 4, "a note that is struck is at its pitch at once");
    assert!(cycles(&slid[..480]) <= 3, "a note that slides starts from the pitch of the note before");
    assert!(cycles(&slid[9600..14_400]).abs_diff(44) <= 1, "and is at its own pitch a fifth of a second on");

    // The envelope opens the filter again for a note that is struck, and not for one that slides.
    let (open, shut) = (sharpness(&struck[..2400]), sharpness(&slid[..2400]));
    assert!(open > 2.0 * shut, "{open} and {shut}");
    assert!(peak(&slid) > 0.05, "it goes on sounding: the note before was let go as it started");

    // With nothing sounding, there is nothing to slide from.
    let alone = acid_for(acid().at(0, marked(acid::SLIDE, 0)).at(0, on(69)), 4800);
    assert!(cycles(&alone[..480]) >= 4);
}

#[test]
fn an_accented_note_is_louder_and_opens_the_filter_further_and_shuts_it_faster() {
    // The low A at 110 Hz, a tenth of a second in. What is given is the sound from there.
    let played = |play: Play, mark: Option<Event>| {
        let play = play.set(acid::CUTOFF, 300.0).set(acid::RESONANCE, 0.3).set(acid::DECAY, 1000.0);
        let play = mark.into_iter().fold(play, |play, mark| play.at(4800, mark));
        acid_for(play.at(4800, on(45)), 28_800)[4800..].to_vec()
    };
    let accent = || Some(marked(acid::ACCENTED, 0));
    let (plain, accented) = (played(acid(), None), played(acid(), accent()));
    assert!(peak(&accented) > 1.3 * peak(&plain), "louder: {} and {}", peak(&accented), peak(&plain));
    // The tenth overtone of the note, in a tenth of a second of a sound.
    let tenth = |sound: &[f32], from: usize| level_at(&sound[from..from + 4800], 1100.0);
    // With no envelope, only the accent opens the filter: just after the start of the note.
    let none = || acid().set(acid::ENVELOPE, 0.0);
    let (shut, opened) = (tenth(&played(none(), None), 480), tenth(&played(none(), accent()), 480));
    assert!(opened > 3.0 * shut, "the filter opens further: {opened} and {shut}");
    // With all of the envelope, and a decay of a second: two tenths of a second in.
    let all = || acid().set(acid::ENVELOPE, 1.0);
    let (slowly, fast) = (tenth(&played(all(), None), 9600), tenth(&played(all(), accent()), 9600));
    assert!(fast < 0.5 * slowly, "and has shut again sooner: {fast} and {slowly}");

    // With the accent all the way down, an accented note is louder by nothing.
    let none = played(acid().set(acid::ACCENT, 0.0), accent());
    assert!((peak(&none[..2400]) / peak(&plain[..2400]) - 1.0).abs() < 0.05);
}

#[test]
fn accents_that_come_close_together_build_on_each_other() {
    // Accented notes a sixteenth of a second long, so far apart, from a tenth of a second
    // in: how loud each is at its loudest.
    let loudest = |notes: usize, apart: usize| -> Vec<f32> {
        let at = |i: usize| 4800 + i * apart;
        let play = (0..notes).fold(acid().set(acid::CUTOFF, 300.0), |play, i| {
            play.at(at(i), marked(acid::ACCENTED, 0)).at(at(i), on(45)).at(at(i) + 3000, off(45))
        });
        let sound = acid_for(play, at(notes));
        (0..notes).map(|i| peak(&sound[at(i)..at(i + 1)])).collect()
    };
    // An eighth of a second apart.
    let close = loudest(4, 6000);
    assert!(close[1] > 1.05 * close[0] && close[2] > close[1], "{close:?}");
    // Five seconds apart, the second is as loud as the first.
    let far = loudest(2, 240_000);
    assert!((far[1] / far[0] - 1.0).abs() < 0.02 && (far[0] / close[0] - 1.0).abs() < 0.02, "{far:?}");
}

#[test]
fn a_note_can_slide_and_be_accented_at_once() {
    let to_the_next = |mark: Event| {
        let play = acid().set(acid::CUTOFF, 300.0).at(0, on(57)).at(24_000, mark);
        acid_for(play.at(24_000, on(69)).at(24_000, off(57)), 36_000)[24_000..].to_vec()
    };
    let slid = to_the_next(marked(acid::SLIDE, 0));
    // Either mark with a number that is not 00 is both.
    for both in [to_the_next(marked(acid::SLIDE, 1)), to_the_next(marked(acid::ACCENTED, 1))] {
        assert!(cycles(&both[..480]) <= 3, "it slides");
        assert!(peak(&both[..9600]) > 1.2 * peak(&slid[..9600]), "and is accented");
    }
}

#[test]
fn an_acid_note_stops_soon_after_its_key_is_let_go_and_a_cut_stops_it_at_once() {
    let held = acid_for(acid().at(0, on(57)), 48_000);
    assert!(peak(&held[43_200..]) > 0.15 * peak(&held[4800..9600]), "a held note goes on, and fades slowly");

    let let_go = acid_for(acid().at(0, on(57)).at(9600, off(57)), 19_200);
    assert_eq!(peak(&let_go[9600 + 4800..]), 0.0, "gone a tenth of a second after the key went up");
    assert!(biggest_step(&let_go[9600..]) <= biggest_step(&let_go[..9600]), "without a click");

    let cut = acid_for(acid().at(0, on(57)).at(9600, event(NOTE_CUT, 57, 57, 0.0)), 19_200);
    assert_eq!(peak(&cut[9600 + 240..]), 0.0, "silent 5 ms after the cut");
    let stopped = acid_for(acid().at(0, on(57)).at(9600, event(ALL_NOTES_OFF, 0, 0, 0.0)), 19_200);
    assert_eq!(peak(&stopped[9600 + 4800..]), 0.0);
}

// ---- Arpeggiator

/// An arpeggiator with a step of an eighth of a second, which is 6000 frames.
fn arp() -> Play<'static> {
    Play::new(table::<Arp>()).set(arp::STEP, 125.0)
}

const STEP: usize = 6000;

/// The notes an arpeggiator sends out in so many frames: the frame each falls on, and the
/// event.
fn sent_in(play: Play, frames: usize) -> Vec<(usize, Event)> {
    play.run(table::<Arp>(), frames);
    play.sent.borrow().clone()
}

/// The notes it starts: the frame, and the key.
fn starts(sent: &[(usize, Event)]) -> Vec<(usize, i32)> {
    sent.iter().filter(|(_, e)| e.kind == NOTE_ON).map(|(frame, e)| (*frame, e.step)).collect()
}

/// The keys of the notes it starts in a second, in order.
fn run_of(play: Play) -> Vec<i32> {
    starts(&sent_in(play, 48_000)).into_iter().map(|(_, key)| key).collect()
}

/// The chord of C, played all at once a tenth of a second in: C, E and G above middle C.
fn chord(play: Play) -> Play {
    play.at(4800, on(64)).at(4800, on(60)).at(4800, on(67))
}

#[test]
fn the_arpeggiator_plays_the_held_notes_one_after_another_a_step_apart() {
    let sent = sent_in(chord(arp()), 4800 + 4 * STEP);
    assert_eq!(starts(&sent), [(4800, 60), (4800 + STEP, 64), (4800 + 2 * STEP, 67), (4800 + 3 * STEP, 60)]);
    // Each note is let go before the next starts: with the length at a half, half a step in.
    let ends: Vec<usize> = sent.iter().filter(|(_, e)| e.kind == NOTE_OFF).map(|(frame, _)| *frame).collect();
    assert_eq!(ends[..3], [4800 + STEP / 2, 4800 + STEP + STEP / 2, 4800 + 2 * STEP + STEP / 2]);
    // An end names the note it ends, and a note has the pitch and the volume of its key.
    let (first, its_end) = (sent[0].1, sent[1].1);
    assert_eq!(first.note, its_end.note);
    assert!((first.pitch - 261.63).abs() < 0.01 && first.velocity == 1.0);
    assert_ne!(sent[2].1.note, first.note, "each note has a number of its own");
}

#[test]
fn it_makes_no_sound_and_sends_nothing_until_a_key_is_held() {
    let play = arp().at(24_000, on(60));
    let (left, _) = play.run(table::<Arp>(), 31_000);
    assert_eq!(peak(&left), 0.0);
    assert_eq!(starts(&play.sent.borrow()), [(24_000, 60), (24_000 + STEP, 60)]);
}

#[test]
fn the_order_switch_sets_which_way_the_run_goes() {
    assert_eq!(run_of(chord(arp().set(arp::ORDER, arp::UP)))[..6], [60, 64, 67, 60, 64, 67]);
    assert_eq!(run_of(chord(arp().set(arp::ORDER, arp::DOWN)))[..6], [67, 64, 60, 67, 64, 60]);
    // Up and down again does not play the top or the bottom twice.
    assert_eq!(run_of(chord(arp().set(arp::ORDER, arp::UP_AND_DOWN)))[..7], [60, 64, 67, 64, 60, 64, 67]);
    // The chord is played E, C, G.
    assert_eq!(run_of(chord(arp().set(arp::ORDER, arp::AS_PLAYED)))[..6], [64, 60, 67, 64, 60, 67]);
}

#[test]
fn the_random_order_plays_the_held_notes_and_makes_the_same_choices_every_time() {
    let run = run_of(chord(arp().set(arp::ORDER, arp::RANDOM).set(arp::STEP, 20.0)));
    assert!(run.len() > 40 && run.iter().all(|key| [60, 64, 67].contains(key)));
    for key in [60, 64, 67] {
        assert!(run.contains(&key), "{key} is played");
    }
    assert!(run.windows(4).any(|keys| keys != [60, 64, 67, 60]) && run[..3] != [60, 64, 67], "not just up: {run:?}");
    assert_eq!(run, run_of(chord(arp().set(arp::ORDER, arp::RANDOM).set(arp::STEP, 20.0))));
}

#[test]
fn the_run_goes_over_as_many_octaves_as_it_is_set_to() {
    let sent = sent_in(chord(arp().set(arp::OCTAVES, 2.0)), 48_000);
    let keys: Vec<i32> = starts(&sent).into_iter().map(|(_, key)| key).collect();
    assert_eq!(keys[..7], [60, 64, 67, 72, 76, 79, 60]);
    let pitches: Vec<f64> = sent.iter().filter(|(_, e)| e.kind == NOTE_ON).map(|(_, e)| e.pitch).collect();
    assert!((pitches[3] / pitches[0] - 2.0).abs() < 1e-9, "an octave up is twice the pitch");
    assert_eq!(run_of(chord(arp().set(arp::OCTAVES, 2.0).set(arp::ORDER, arp::DOWN)))[..4], [79, 76, 72, 67]);
}

#[test]
fn the_step_and_the_length_set_how_fast_the_run_is_and_how_long_each_note_lasts() {
    let sent = sent_in(chord(arp().set(arp::STEP, 250.0).set(arp::LENGTH, 0.25)), 4800 + 30_000);
    assert_eq!(starts(&sent), [(4800, 60), (4800 + 2 * STEP, 64), (4800 + 4 * STEP, 67)]);
    let first_end = sent.iter().find(|(_, e)| e.kind == NOTE_OFF).unwrap().0;
    assert_eq!(first_end, 4800 + STEP / 2, "a quarter of the step");

    // At full length a note lasts until the next one starts: it is let go just before that.
    let sent = sent_in(chord(arp().set(arp::LENGTH, 1.0)), 4800 + 2 * STEP);
    let kinds: Vec<(usize, u32)> = sent.iter().map(|(frame, e)| (*frame, e.kind)).collect();
    assert_eq!(kinds, [(4800, NOTE_ON), (4800 + STEP, NOTE_OFF), (4800 + STEP, NOTE_ON)]);
}

#[test]
fn a_step_that_gets_longer_part_way_through_has_as_much_of_itself_left_as_before() {
    // As when the tempo halves: the step is 125 ms, and 250 ms from about half way through
    // the second step on, where a chunk of sound starts. What is left of that step then takes
    // twice as long.
    let turned = 216 * CHUNK;
    let left = 4800 + 2 * STEP - turned;
    let sent = sent_in(chord(arp()).turn(turned, arp::STEP, 250.0), 4800 + 6 * STEP);
    let third = turned + 2 * left;
    assert_eq!(starts(&sent), [(4800, 60), (4800 + STEP, 64), (third, 67), (third + 2 * STEP, 60)]);
}

#[test]
fn the_run_stops_when_the_keys_are_let_go_and_a_key_that_goes_down_later_joins_it() {
    // The chord is let go a little after its third note has started.
    let let_go = 4800 + 2 * STEP + 1000;
    let play = chord(arp()).at(let_go, off(60)).at(let_go, off(64)).at(let_go, off(67));
    let sent = sent_in(play, 48_000);
    assert_eq!(starts(&sent).len(), 3, "no more notes start");
    let last = sent.last().unwrap();
    assert_eq!((last.0, last.1.kind), (let_go, NOTE_OFF), "and the one that sounds is let go at once");

    // One key of the three goes up: the run goes on with the other two, from where it was.
    let run = run_of(chord(arp()).at(4800 + 3 * STEP - 100, off(64)));
    assert_eq!(run[..7], [60, 64, 67, 67, 60, 67, 60]);
    // A fourth key goes down after the first three notes: it is part of the run from then on.
    let run = run_of(chord(arp()).at(4800 + 3 * STEP - 100, on(72)));
    assert_eq!(run[..7], [60, 64, 67, 72, 60, 64, 67]);
}

#[test]
fn hold_keeps_the_run_going_after_the_keys_are_let_go() {
    let let_go = 4800 + STEP + 1000;
    // The chord with hold on, let go soon after its second note.
    let held = || chord(arp().set(arp::HOLD, 1.0)).at(let_go, off(60)).at(let_go, off(64)).at(let_go, off(67));
    assert_eq!(run_of(held())[..6], [60, 64, 67, 60, 64, 67]);

    // New keys after every key went up take the place of the old ones, in time with the run.
    let sent = sent_in(held().at(4800 + 3 * STEP + 50, on(62)).at(4800 + 3 * STEP + 50, on(65)), 48_000);
    assert_eq!(
        starts(&sent)[..6],
        [
            (4800, 60),
            (4800 + STEP, 64),
            (4800 + 2 * STEP, 67),
            (4800 + 3 * STEP, 60),
            (4800 + 4 * STEP, 62),
            (4800 + 5 * STEP, 65)
        ]
    );

    // When every note is told to stop, as when the song stops, the run stops.
    let sent = sent_in(held().at(4800 + 3 * STEP + 50, event(ALL_NOTES_OFF, 0, 0, 0.0)), 48_000);
    assert_eq!(starts(&sent).len(), 4);
    assert_eq!(sent.last().unwrap().1.kind, NOTE_OFF);
    // And so it does when hold is switched off.
    let sent = sent_in(held().turn(4800 + 3 * STEP + 50, arp::HOLD, 0.0), 48_000);
    assert_eq!(starts(&sent).len(), 4);
    assert_eq!(sent.last().unwrap().1.kind, NOTE_OFF);
}

// ---- FM synth

/// An FM synth at full volume, where only the first operator makes sound: a plain sine. A
/// note starts at once and holds its level, and a soft note is only quieter.
fn fm() -> Play<'static> {
    let play = Play::new(table::<Fm>()).set(fm::VOLUME, 0.0).set(fm::VELOCITY, 0.0).set(fm::of(2, fm::LEVEL), 0.0);
    (1..=4).fold(play, |play, operator| {
        play.set(fm::of(operator, fm::ATTACK), 0.5).set(fm::of(operator, fm::SUSTAIN), 1.0)
    })
}

/// A second of what is played, after a fifth of a second for the note to settle.
fn fm_for(play: Play) -> Vec<f32> {
    play.run(table::<Fm>(), 57_600).0[9600..].to_vec()
}

/// How loud an operator that is heard is at full level.
const ONE_OPERATOR: f32 = 0.3;

#[test]
fn the_fm_synth_is_silent_until_a_note_and_one_operator_alone_is_a_plain_sine() {
    // The A above middle C is 440 Hz.
    let (left, right) = fm().at(4800, on(69)).run(table::<Fm>(), 24_000);
    assert_eq!(peak(&left[..4800]), 0.0);
    let note = &left[14_400..];
    assert!((level_at(note, 440.0) - ONE_OPERATOR).abs() < 0.003, "{}", level_at(note, 440.0));
    assert!(overtone(note, 440.0, 2.0) < 0.001 && overtone(note, 440.0, 3.0) < 0.001, "no overtones");
    assert_eq!(left, right, "a note starts in the middle");
}

#[test]
fn the_fm_synth_plays_eight_notes_at_once_and_the_ninth_takes_the_place_of_the_oldest() {
    let chord = fm_for(fm().at(0, on(57)).at(0, on(64)).at(0, on(69)));
    for hz in [220.0, 329.63, 440.0] {
        assert!((level_at(&chord, hz) - ONE_OPERATOR).abs() < 0.01, "{hz} Hz: {}", level_at(&chord, hz));
    }

    // Nine notes a whole tone apart, from the A at 110 Hz up. Each is a multiple of 10 Hz
    // or near one, so the first eight are told apart in a second of sound.
    let nine = (0..9).fold(fm(), |play, n| play.at(n * 100, on(45 + 2 * n as i32)));
    let sound = fm_for(nine);
    assert!(level_at(&sound, 110.0) < 0.01, "the first note is gone: {}", level_at(&sound, 110.0));
    assert!(level_at(&sound, 123.47) > 0.2 && level_at(&sound, 277.18) > 0.2, "the second and the ninth sound");
}

/// The first two operators in a chain: the second bends the first, at this level.
fn bent(level: f32) -> Play<'static> {
    fm().set(fm::ARRANGEMENT, fm::CHAIN).set(fm::of(2, fm::LEVEL), level)
}

/// How loud the overtones of a note of 220 Hz are, from the sixth to the twelfth.
fn high_overtones(sound: &[f32]) -> f32 {
    (6..=12).map(|times| level_at(sound, 220.0 * times as f32)).sum()
}

#[test]
fn an_operator_that_bends_another_gives_it_overtones_and_more_of_them_the_higher_its_level() {
    let (none, some, most) =
        (fm_for(bent(0.0).at(0, on(57))), fm_for(bent(0.5).at(0, on(57))), fm_for(bent(1.0).at(0, on(57))));
    assert!(overtone(&none, 220.0, 2.0) < 0.001);
    assert!(overtone(&some, 220.0, 2.0) > 0.3, "{}", overtone(&some, 220.0, 2.0));
    assert!(high_overtones(&some) < 0.05 && high_overtones(&most) > 0.3, "the tone gets wider");
    // It is not heard itself: the sound is no louder for it.
    assert!(peak(&most) < ONE_OPERATOR * 1.01);
}

#[test]
fn the_ratio_of_the_operator_that_bends_sets_which_overtones_there_are() {
    // At twice the pitch of the note, only the odd ones: a hollow tone, like a square wave.
    let hollow = fm_for(bent(0.5).set(fm::of(2, fm::RATIO), 2.0).at(0, on(57)));
    assert!(overtone(&hollow, 220.0, 3.0) > 0.2 && overtone(&hollow, 220.0, 5.0) > 0.05);
    assert!(overtone(&hollow, 220.0, 2.0) < 0.001 && overtone(&hollow, 220.0, 4.0) < 0.001);
    // At a ratio that is not a whole number, tones that are not overtones of the note: a bell.
    let bell = fm_for(bent(0.5).set(fm::of(2, fm::RATIO), 3.0).set(fm::of(2, fm::FINE), 0.5).at(0, on(57)));
    assert!(level_at(&bell, 220.0 + 3.5 * 220.0) > 0.05, "the note and 3.5 times the note, added");
    assert!(overtone(&bell, 220.0, 2.0) < 0.001 && overtone(&bell, 220.0, 3.0) < 0.001);
}

#[test]
fn an_operator_plays_at_its_ratio_times_the_pitch_of_the_note_and_fine_moves_it_up_from_there() {
    // All four are heard. The note is the A at 220 Hz.
    let play = fm().set(fm::ARRANGEMENT, fm::SIDE_BY_SIDE);
    let play = play.set(fm::of(2, fm::LEVEL), 1.0).set(fm::of(2, fm::RATIO), 3.0);
    let play = play.set(fm::of(3, fm::LEVEL), 1.0).set(fm::of(3, fm::RATIO), fm::HALF);
    let play = play.set(fm::of(4, fm::LEVEL), 1.0).set(fm::of(4, fm::RATIO), 2.0).set(fm::of(4, fm::FINE), 0.25);
    let sound = fm_for(play.at(0, on(57)));
    for (operator, hz) in [(1, 220.0), (2, 660.0), (3, 110.0), (4, 495.0)] {
        let level = level_at(&sound, hz);
        assert!((level - ONE_OPERATOR).abs() < 0.003, "operator {operator} at {hz} Hz: {level}");
    }
    assert!(level_at(&sound, 440.0) < 0.001, "and nothing at twice the note");
}

#[test]
fn an_operator_set_to_fixed_plays_its_fixed_pitch_whatever_the_note() {
    let play = || {
        let play = fm().set(fm::ARRANGEMENT, fm::SIDE_BY_SIDE).set(fm::of(2, fm::LEVEL), 1.0);
        play.set(fm::of(2, fm::RATIO), fm::FIXED_PITCH).set(fm::of(2, fm::FIXED), 1000.0)
    };
    for (key, hz) in [(57, 220.0), (69, 440.0)] {
        let sound = fm_for(play().at(0, on(key)));
        assert!((level_at(&sound, 1000.0) - ONE_OPERATOR).abs() < 0.003, "the second operator stays at 1000 Hz");
        assert!((level_at(&sound, hz) - ONE_OPERATOR).abs() < 0.003, "the first follows the note");
    }
}

/// The pitch each operator is fixed at where the arrangements are told apart: no two of
/// them, and no two sums of them, are the same.
const OWN: [f32; 4] = [300.0, 520.0, 870.0, 1410.0];

/// A second of an arrangement in which every operator has a pitch of its own, and a level
/// low enough that it bends what it feeds only a little.
fn arranged(arrangement: f32) -> Vec<f32> {
    let play = (1..=4).fold(fm().set(fm::ARRANGEMENT, arrangement), |play, operator| {
        let play = play.set(fm::of(operator, fm::RATIO), fm::FIXED_PITCH).set(fm::of(operator, fm::LEVEL), 0.2);
        play.set(fm::of(operator, fm::FIXED), OWN[operator - 1])
    });
    fm_for(play.at(0, on(57)))
}

/// The names of the arrangements, in the order of the switch.
const ARRANGEMENTS: [&str; 8] = [
    "chain of four",
    "two into a chain",
    "a chain and one",
    "three into one",
    "two pairs",
    "one into three",
    "a pair and two",
    "side by side",
];

#[test]
fn each_arrangement_has_its_own_operators_heard() {
    let heard: [&[usize]; 8] = [&[1], &[1], &[1], &[1], &[1, 3], &[1, 2, 3], &[1, 3, 4], &[1, 2, 3, 4]];
    let labels = table::<Fm>().descriptor.params.as_slice()[fm::ARRANGEMENT].labels.as_slice();
    for (at, name) in ARRANGEMENTS.into_iter().enumerate() {
        assert_eq!(labels[at].as_str(), name);
        let sound = arranged(at as f32);
        // An operator that is heard is a tone at its own pitch. One that is not is no tone.
        let found: Vec<usize> = (1..=4).filter(|operator| level_at(&sound, OWN[operator - 1]) > 0.005).collect();
        assert_eq!(found, heard[at], "{name}");
        for operator in (1..=4).filter(|operator| !heard[at].contains(operator)) {
            let level = level_at(&sound, OWN[operator - 1]);
            assert!(level < 0.0002, "{name}: operator {operator} is not heard: {level}");
        }
    }
}

#[test]
fn each_arrangement_has_its_own_operators_bend_each_other() {
    // Which operator bends which, as (the one that bends, the one that is bent, and the
    // operators the bend goes on through until one is heard).
    let bends: [&[(usize, usize, &[usize])]; 8] = [
        &[(4, 3, &[2, 1]), (3, 2, &[1]), (2, 1, &[])],
        &[(4, 2, &[1]), (3, 2, &[1]), (2, 1, &[])],
        &[(4, 3, &[1]), (3, 1, &[]), (2, 1, &[])],
        &[(4, 1, &[]), (3, 1, &[]), (2, 1, &[])],
        &[(4, 3, &[]), (2, 1, &[])],
        &[(4, 1, &[]), (4, 2, &[]), (4, 3, &[])],
        &[(2, 1, &[])],
        &[],
    ];
    for (at, name) in ARRANGEMENTS.into_iter().enumerate() {
        let sound = arranged(at as f32);
        // A tone that is bent by another gains a tone at the sum of the two pitches. Where
        // that goes on through other operators, their pitches are added as well.
        for (bends, bent, through) in bends[at] {
            let sum: f32 = [*bends, *bent].iter().chain(through.iter()).map(|operator| OWN[operator - 1]).sum();
            let level = level_at(&sound, sum);
            assert!(level > 0.000_05, "{name}: {bends} bends {bent}: {level} at {sum} Hz");
        }
        // No other pair has a tone at the sum of its pitches that is more than a trace.
        for (from, to) in [(2, 1), (3, 1), (4, 1), (3, 2), (4, 2), (4, 3)] {
            if !bends[at].iter().any(|(a, b, _)| (*a, *b) == (from, to)) {
                let level = level_at(&sound, OWN[from - 1] + OWN[to - 1]);
                assert!(level < 0.0003, "{name}: {from} does not bend {to}: {level}");
            }
        }
    }
}

#[test]
fn feedback_has_the_fourth_operator_bend_itself_which_gives_it_overtones() {
    // Only the fourth operator is heard.
    let alone = |feedback: f32| {
        let play = fm().set(fm::ARRANGEMENT, fm::SIDE_BY_SIDE).set(fm::of(1, fm::LEVEL), 0.0);
        fm_for(play.set(fm::of(4, fm::LEVEL), 1.0).set(fm::FEEDBACK, feedback).at(0, on(57)))
    };
    let (plain, harsh, most) = (alone(0.0), alone(0.5), alone(1.0));
    assert!(overtone(&plain, 220.0, 2.0) < 0.001);
    assert!(overtone(&harsh, 220.0, 2.0) > 0.1 && overtone(&harsh, 220.0, 3.0) > 0.03, "every overtone, like a saw");
    assert!(peak(&most) < ONE_OPERATOR * 1.01 && sharpness(&most) > sharpness(&harsh), "harsher, and no louder");
}

#[test]
fn velocity_sets_how_much_brighter_a_note_is_that_is_played_harder() {
    let played = |velocity: f32, by: f32| {
        let note = Event { velocity, ..on(57) };
        fm_for(bent(0.7).set(fm::VELOCITY, by).at(0, note))
    };
    // At 0, a soft note is the same tone at a quarter of the level.
    let (hard, soft) = (played(1.0, 0.0), played(0.25, 0.0));
    assert!((peak(&soft) / peak(&hard) - 0.25).abs() < 0.005);
    assert!((sharpness(&soft) / sharpness(&hard) - 1.0).abs() < 0.01);
    // All the way up, it is far duller as well.
    let (hard, soft) = (played(1.0, 1.0), played(0.25, 1.0));
    assert!(sharpness(&hard) > 2.0 * sharpness(&soft), "{} and {}", sharpness(&hard), sharpness(&soft));
}

#[test]
fn each_operator_has_an_envelope_of_its_own() {
    // The second operator bends the first, and dies away in a tenth of a second while the
    // key is held: the note starts bright and is a plain sine after that.
    let play = bent(0.7).set(fm::of(2, fm::DECAY), 100.0).set(fm::of(2, fm::SUSTAIN), 0.0);
    let sound = play.at(0, on(57)).run(table::<Fm>(), 48_000).0;
    let (bright, plain) = (sharpness(&sound[96..960]), sharpness(&sound[24_000..]));
    assert!(bright > 2.0 * plain, "bright, then plain: {bright} and {plain}");
    assert!(overtone(&sound[24_000..], 220.0, 2.0) < 0.001);
    assert!(peak(&sound[24_000..]) > 0.9 * ONE_OPERATOR, "the first operator is still at its level");

    // The first operator is the one that is heard: its envelope is the volume of the note.
    let play = fm().set(fm::of(1, fm::DECAY), 100.0).set(fm::of(1, fm::SUSTAIN), 0.5).set(fm::of(1, fm::RELEASE), 50.0);
    let sound = play.at(0, on(57)).at(24_000, off(57)).run(table::<Fm>(), 48_000).0;
    assert!((peak(&sound[19_200..24_000]) / ONE_OPERATOR - 0.5).abs() < 0.01, "it falls to its sustain");
    assert_eq!(peak(&sound[24_000 + 9600..]), 0.0, "and dies away when the key is let go");
}

#[test]
fn an_fm_note_is_cut_placed_and_stopped_like_the_notes_of_other_sources() {
    let cut = fm().at(0, on(57)).at(9600, event(NOTE_CUT, 57, 57, 0.0)).run(table::<Fm>(), 19_200).0;
    assert!(peak(&cut[..9600]) > 0.2 && peak(&cut[9600 + 240..]) == 0.0, "silent 5 ms after the cut");
    assert!(biggest_step(&cut[9600..]) <= biggest_step(&cut[..9600]), "without a click");

    let (left, right) = fm().at(0, on(57)).at(0, pan(57, 1.0)).run(table::<Fm>(), 9600);
    assert!(peak(&left) == 0.0 && peak(&right) > 0.2, "all the way to the right");

    let play = fm().set(fm::of(1, fm::RELEASE), 50.0).at(0, on(57)).at(0, on(64));
    let stopped = play.at(9600, event(ALL_NOTES_OFF, 0, 0, 0.0)).run(table::<Fm>(), 24_000).0;
    assert_eq!(peak(&stopped[9600 + 9600..]), 0.0, "every note is let go");
}

#[test]
fn the_fm_synth_comes_with_five_presets() {
    let names: Vec<&str> = table::<Fm>().presets.as_slice().iter().map(|preset| preset.name.as_str()).collect();
    assert_eq!(names, ["Electric piano", "Bell", "FM bass", "Brass", "Organ"]);

    // The A below middle C, held for a second and then let go.
    let played =
        |name: &str| preset_of(table::<Fm>(), name).at(0, on(57)).at(48_000, off(57)).run(table::<Fm>(), 96_000).0;
    for name in names {
        let sound = played(name);
        assert!((0.03..1.0).contains(&peak(&sound)), "{name} is heard, and is not too loud: {}", peak(&sound));
    }
    let (piano, bell, organ, brass) = (played("Electric piano"), played("Bell"), played("Organ"), played("Brass"));
    // A piano dies away while the key is held, and an organ does not.
    assert!(peak(&piano[43_200..48_000]) < 0.5 * peak(&piano[2400..7200]));
    assert!(peak(&organ[43_200..48_000]) > 0.9 * peak(&organ[2400..7200]));
    // A bell rings on after the key is let go, and an organ stops.
    assert!(peak(&bell[72_000..76_800]) > 0.01 && peak(&organ[72_000..76_800]) == 0.0);
    // A bell has tones that are not overtones of its note.
    let overtones: f32 = (1..=8).map(|times| level_at(&bell[4800..24_000], 220.0 * times as f32)).sum();
    assert!(level_at(&bell[4800..24_000], 220.0 + 3.5 * 220.0) > 0.1 * overtones);
    // The brightness of the brass comes up after the note has started.
    let (later, at_first) = (sharpness(&brass[9600..12_000]), sharpness(&brass[480..1440]));
    assert!(later > 1.3 * at_first, "{later} and {at_first}");
}

// ---- VocalNoot

/// A VocalNoot at full volume that sings dead straight: no wobble, no drift and no breath.
fn voice() -> Play<'static> {
    Play::new(table::<Vocal>())
        .set(vocal::VOLUME, 0.0)
        .set(vocal::VIBRATO, 0.0)
        .set(vocal::DRIFT, 0.0)
        .set(vocal::BREATH, 0.0)
}

fn sung(play: Play, frames: usize) -> Vec<f32> {
    play.run(table::<Vocal>(), frames).0
}

/// A note of the first track of a pattern: every note of a track has the number of the track.
fn in_track(track: u32, step: i32) -> Event {
    event(NOTE_ON, track, step, 1.0)
}

/// The slot the note that follows sings, counted from 0.
fn sings(slot: i32) -> Event {
    event(NOTE_SLOT, 0, slot, 0.0)
}

/// How loud the overtones of a note of `hz` are together, between two frequencies.
fn overtones(sound: &[f32], hz: f32, from: f32, to: f32) -> f32 {
    (1..200).map(|n| n as f32 * hz).filter(|at| (from..to).contains(at)).map(|at| level_at(sound, at)).sum()
}

/// The loudest overtone of a note of `hz` between two frequencies, in Hz.
fn loudest_overtone(sound: &[f32], hz: f32, from: f32, to: f32) -> f32 {
    let all = (1..200).map(|n| n as f32 * hz).filter(|at| (from..to).contains(at));
    all.max_by(|a, b| level_at(sound, *a).total_cmp(&level_at(sound, *b))).unwrap()
}

/// The note a voice sings, as the number of the note with what is over: from how long its
/// wave takes to come round again.
fn note_sung(sound: &[f32]) -> f32 {
    let alike = |lag: usize| sound.iter().zip(&sound[lag..]).map(|(a, b)| a * b).sum::<f32>();
    // From 1000 Hz down to 60 Hz. Twice the time of one turn is as good a fit as one turn,
    // so the shortest time that fits well is the one.
    let fits: Vec<f32> = (48..800).map(alike).collect();
    let best = fits.iter().fold(0.0, |best: f32, fit| best.max(*fit));
    let mut at = fits.iter().position(|fit| *fit > 0.9 * best).unwrap();
    while fits[at + 1] > fits[at] {
        at += 1;
    }
    69.0 + 12.0 * (RATE as f32 / (48 + at) as f32 / 440.0).log2()
}

fn sings_the_note(sound: &[f32], note: i32) -> bool {
    (note_sung(sound) - note as f32).abs() < 0.25
}

#[test]
fn vocalnoot_is_silent_until_a_note_and_sings_at_the_pitch_of_the_note() {
    // A line with no pitches in it is sung at the note that is played.
    let sound = sung(voice().words(0, "Ooh").at(4800, on(57)), 28_800);
    assert_eq!(peak(&sound[..4800]), 0.0);
    assert!(peak(&sound[9600..]) > 0.1);
    assert!(sings_the_note(&sound[9600..], 57));
}

#[test]
fn a_slot_with_no_words_sings_ah_for_as_long_as_the_key_is_held() {
    let held = |play: Play| sung(play.at(0, on(57)).at(24_000, off(57)), 48_000);
    let (no_words, ah) = (held(voice()), held(voice().words(0, "Aah")));
    assert_eq!(no_words, ah);
    assert!(peak(&ah[19_200..24_000]) > 0.1, "it lasts as long as the key is down");
}

#[test]
fn a_held_note_dies_away_over_the_release_time_once_the_key_is_let_go() {
    // What is left a fifth of a second after the key goes up, next to what there was.
    let left = |release: f32| {
        let sound = sung(voice().set(vocal::RELEASE, release).at(0, on(57)).at(24_000, off(57)), 38_400);
        peak(&sound[33_600..]) / peak(&sound[19_200..24_000])
    };
    assert!(left(50.0) < 0.001, "a short release is over by then");
    assert!(left(2000.0) > 0.4, "and a long one has hardly begun");
}

/// A line of two syllables, each two steps long: middle C and the E above it. A step is an
/// eighth of a second as the module comes, which is 6000 frames.
const TWO_NOTES: &str = "Ooh[C4:2] ooh[E4:2]";

#[test]
fn a_line_with_lengths_is_sung_step_by_step_whatever_the_key_does() {
    // The root note is middle C: that key sings a line as it is written.
    let line = || voice().words(0, TWO_NOTES).set(vocal::GLIDE, 5.0).at(0, on(60));
    let sound = sung(line(), 72_000);
    assert!(sings_the_note(&sound[2400..10_800], 60), "two steps of C");
    assert!(sings_the_note(&sound[14_400..22_800], 64), "and two of E");
    assert!(peak(&sound[60_000..]) < 0.001, "then the line is over, with the key still down");
    assert_eq!(sung(line().at(1200, off(60)), 72_000), sound, "letting the key go early changes nothing");
}

#[test]
fn the_step_setting_is_how_long_a_step_of_a_line_lasts() {
    // Twice as long: the second syllable starts at 24,000 frames, not at 12,000.
    let sound = sung(voice().words(0, TWO_NOTES).set(vocal::GLIDE, 5.0).set(vocal::STEP, 250.0).at(0, on(60)), 48_000);
    assert!(sings_the_note(&sound[14_400..22_800], 60));
    assert!(sings_the_note(&sound[26_400..45_600], 64));
}

#[test]
fn pitched_the_key_says_how_far_from_the_root_note_the_whole_line_is_sung() {
    let line = |play: Play, key: i32| sung(play.words(0, TWO_NOTES).set(vocal::GLIDE, 5.0).at(0, on(key)), 24_000);
    // The G above the root note moves the line up a fifth: G and then B.
    let up = line(voice(), 67);
    assert!(sings_the_note(&up[2400..10_800], 67) && sings_the_note(&up[14_400..22_800], 71));
    // With the root note at that G, the same key sings the line as it is written.
    let as_written = line(voice().set(vocal::ROOT, 67.0), 67);
    assert!(sings_the_note(&as_written[2400..10_800], 60) && sings_the_note(&as_written[14_400..22_800], 64));
}

#[test]
fn pitched_a_note_sings_the_slot_it_is_told_to() {
    let two_slots = || voice().words(0, "Ooh[C4]").words(1, "Ooh[G4]");
    let first = sung(two_slots().at(0, sings(0)).at(0, on(60)), 14_400);
    let second = sung(two_slots().at(0, sings(1)).at(0, on(60)), 14_400);
    assert!(sings_the_note(&first[4800..], 60));
    assert!(sings_the_note(&second[4800..], 67));
}

#[test]
fn fixed_each_slot_has_a_key_of_its_own_and_is_sung_at_the_pitches_written_in_it() {
    let keys = || {
        let fixed = voice().set(vocal::PLAYED, vocal::FIXED).set(vocal::FIRST_KEY, 36.0);
        fixed.words(0, "Ooh[C4]").words(1, "Ooh[G4]")
    };
    let played = |key: i32| sung(keys().at(0, on(key)), 14_400);
    assert!(sings_the_note(&played(36)[4800..], 60), "the first key sings slot 1");
    assert!(sings_the_note(&played(37)[4800..], 67), "and the key after it slot 2");
    assert_eq!(peak(&played(35)), 0.0, "there is no slot for the key below the first");
    assert_eq!(peak(&played(36 + vocal::SLOTS as i32)), 0.0, "nor for the key after the last");
}

/// How open a vowel is: how loud the overtones of a low A from 500 to 1000 Hz are next to
/// the ones below them. "Oo" is a shut vowel and "ah" an open one.
fn openness(sound: &[f32]) -> f32 {
    overtones(sound, 110.0, 500.0, 1000.0) / overtones(sound, 110.0, 150.0, 500.0)
}

#[test]
fn what_is_in_round_brackets_is_sung_once_the_key_is_let_go() {
    let line = voice().words(0, "Ooh(Aah)").set(vocal::MORPH, 20.0).set(vocal::RELEASE, 1000.0);
    let sound = sung(line.at(0, on(45)).at(24_000, off(45)), 96_000);
    assert!(openness(&sound[9600..24_000]) < 0.5, "oo while the key is down");
    assert!(openness(&sound[28_800..38_400]) > 2.0, "and ah when it goes up");
    assert!(peak(&sound[86_400..]) < 0.1 * peak(&sound[28_800..38_400]), "which dies away over the release time");
}

#[test]
fn a_pause_before_the_round_brackets_lasts_until_the_key_is_let_go() {
    let line = voice().words(0, "Ooh[:2]. (Aah)").set(vocal::MORPH, 20.0).set(vocal::RELEASE, 300.0);
    let sound = sung(line.at(0, on(45)).at(48_000, off(45)), 72_000);
    let (oo, pause, ah) = (&sound[2400..9600], &sound[28_800..45_600], &sound[50_400..57_600]);
    assert!(openness(oo) < 0.5, "oo for its two steps");
    assert!(peak(pause) < 0.05 * peak(oo), "then nothing while the key is still down: {}", peak(pause));
    assert!(peak(ah) > 0.3 * peak(oo) && openness(ah) > 2.0, "and ah when it goes up: {}", peak(ah));
}

#[test]
fn a_note_with_the_slide_effect_glides_to_its_pitch_and_the_line_carries_on() {
    let line = || voice().words(0, "Ooh").set(vocal::GLIDE, 200.0).at(0, in_track(0, 57));
    let slid = sung(line().at(24_000, marked(vocal::SLIDE, 0)).at(24_000, in_track(0, 69)), 48_000);
    let on_the_way = note_sung(&slid[25_200..27_600]);
    assert!(on_the_way > 58.0 && on_the_way < 68.0, "{on_the_way}");
    assert!(sings_the_note(&slid[40_800..], 69));
    assert!(peak(&slid[24_000..25_200]) > 0.7 * peak(&slid[19_200..24_000]), "the voice does not start again");

    // With no effect, the track starts the line again at the new note.
    let again = sung(line().at(24_000, in_track(0, 69)), 48_000);
    assert!(sings_the_note(&again[25_200..27_600], 69));
}

#[test]
fn a_new_note_in_a_track_stops_what_the_track_was_singing_and_the_other_tracks_sing_on() {
    // An A, and half a second later the E above it: 220 Hz and 329.63 Hz.
    let line = || voice().words(0, "Ooh").at(0, in_track(0, 57));
    let the_a_next_to_the_e = |play: Play| {
        let sound = sung(play, 48_000);
        level_at(&sound[28_800..], 220.0) / level_at(&sound[28_800..], 329.63)
    };
    assert!(the_a_next_to_the_e(line().at(24_000, in_track(0, 64))) < 0.01, "in the same track");
    assert!(the_a_next_to_the_e(line().at(24_000, in_track(1, 64))) > 0.3, "in another track");
}

#[test]
fn a_cut_or_a_stop_silences_a_line_within_a_few_milliseconds() {
    let line = || voice().words(0, "Ooh[C4:8] ooh[E4:8]").at(0, on(60));
    let a_moment_after = |play: Play| peak(&sung(play, 19_200)[12_000..]);
    assert!(a_moment_after(line()) > 0.1);
    assert!(a_moment_after(line().at(9600, event(NOTE_CUT, 60, 60, 0.0))) < 0.001);
    // Letting every key go would not stop a line that sings on by itself, so this cuts it.
    assert!(a_moment_after(line().at(9600, event(ALL_NOTES_OFF, 0, 0, 0.0))) < 0.001);
}

#[test]
fn no_more_notes_sing_at_once_than_the_voices_setting_and_the_oldest_gives_way() {
    // An A, a C sharp and an E, a tenth of a second apart: 220 Hz, 277.18 Hz and 329.63 Hz.
    let three = voice().words(0, "Ooh").set(vocal::SINGERS, 2.0);
    let three = three.at(0, in_track(0, 57)).at(4800, in_track(1, 61)).at(9600, in_track(2, 64));
    let sound = sung(three, 33_600);
    let level = |hz: f32| level_at(&sound[14_400..], hz);
    assert!(level(220.0) < 0.01 * level(277.18), "the first note has gone");
    assert!(level(329.63) > 0.3 * level(277.18), "and the other two sing");
}

#[test]
fn with_the_consonants_at_nothing_only_the_vowels_are_left() {
    // "See" starts with a hiss, which is all in the high end.
    let start = |consonants: f32| {
        let sound = sung(voice().words(0, "See").set(vocal::CONSONANTS, consonants).at(0, on(57)), 9600);
        sharpness(&sound[..3600])
    };
    assert!(start(1.0) > 4.0 * start(0.0), "{} {}", start(1.0), start(0.0));
}

#[test]
fn a_t_is_a_silence_and_then_a_burst_that_dies_away() {
    // "Ah" for four steps, and then "tah". The mouth is shut for 55 ms and the burst lasts
    // 30 ms, just before 24,000 frames.
    let words = voice().words(0, "Ah[C4:4] tah[C4:4]").set(vocal::CONSONANTS, 0.8);
    let sound = sung(words.at(0, in_track(0, 60)), 28_000);
    let (vowel, open) = (loudness(&sound[12_000..16_000]), 24_000 - 1440);
    let shut = loudness(&sound[open - 960..open]);
    assert!(shut < 0.03 * vowel, "the voice does not go on through it: {shut} beside {vowel}");
    let (burst, end) = (loudness(&sound[open..open + 480]), loudness(&sound[open + 960..open + 1440]));
    assert!(burst > 0.1 * vowel && end < 0.4 * burst, "{burst}, and then {end}");
}

#[test]
fn the_hiss_of_an_s_swells_in_and_keeps_to_its_band() {
    // It lasts for 100 ms before the vowel at 24,000 frames.
    let words = voice().words(0, "Ah[C4:4] sah[C4:4]").at(0, in_track(0, 60));
    let sound = sung(words, 28_000);
    let hiss = &sound[24_000 - 4800..24_000];
    let between = |sound: &[f32], from: i32, to: i32| -> f32 {
        (from..to).step_by(50).map(|hz| level_at(sound, hz as f32)).sum()
    };
    let (start, middle) = (between(&hiss[..240], 5500, 7500), between(&hiss[2400..2640], 5500, 7500));
    assert!(start < 0.6 * middle, "{start}, and then {middle}");
    let [below, band, above] = [1500, 5500, 14_000].map(|from| between(&hiss[2400..], from, from + 2000));
    assert!(band > 5.0 * below && band > 5.0 * above, "{below} {band} {above}");
}

#[test]
fn the_vowel_of_a_syllable_starts_on_its_step_and_its_consonants_come_before() {
    // "Ah" for four steps and then "sah": the hiss is just before 24,000 frames.
    let sound = sung(voice().words(0, "Ah[C4:4] sah[C4:4]").at(0, on(60)), 36_000);
    let (vowel, hiss, next_vowel) = (&sound[12_000..14_400], &sound[21_600..24_000], &sound[25_200..27_600]);
    assert!(sharpness(hiss) > 3.0 * sharpness(vowel), "{} {}", sharpness(hiss), sharpness(vowel));
    assert!(sharpness(next_vowel) < 1.3 * sharpness(vowel), "{} {}", sharpness(next_vowel), sharpness(vowel));
}

#[test]
fn a_larger_throat_has_lower_resonances() {
    // The second resonance of "ee", which a man has at about 2300 Hz.
    let second_resonance = |size: f32| {
        let sound = sung(voice().words(0, "E").set(vocal::SIZE, size).at(0, on(45)), 28_800);
        loudest_overtone(&sound[9600..], 110.0, 1400.0, 4000.0)
    };
    let [child, woman, man, giant] = [0.25, 0.5, 0.68, 1.0].map(second_resonance);
    assert!(child > woman && woman > man && man > giant, "{child} {woman} {man} {giant}");
    assert!((man - 2300.0).abs() < 120.0, "{man}");
}

#[test]
fn effort_is_how_hard_the_voice_is_pushed_which_makes_it_louder_and_brighter() {
    let pushed =
        |effort: f32| sung(voice().words(0, "Aah").set(vocal::EFFORT, effort).at(0, on(45)), 28_800)[9600..].to_vec();
    // How loud the overtones above 2500 Hz are next to the ones below 1000 Hz.
    let top = |sound: &[f32]| overtones(sound, 110.0, 2500.0, 7000.0) / overtones(sound, 110.0, 100.0, 1000.0);
    let (soft, plain, hard) = (pushed(0.1), pushed(0.5), pushed(1.0));
    assert!(loudness(&soft) < loudness(&plain) && loudness(&plain) < loudness(&hard));
    let (soft, plain, hard) = (top(&soft), top(&plain), top(&hard));
    assert!(plain > 1.3 * soft && hard > 1.3 * plain, "{soft} {plain} {hard}");
}

#[test]
fn breath_is_air_in_the_voice_and_with_no_effort_it_is_a_whisper_with_no_pitch() {
    // How loud the sound is half way between the overtones of the note, where there is only
    // air, next to how loud the overtones are.
    let air = |play: Play| {
        let sound = sung(play.words(0, "Aah").at(0, on(45)), 28_800);
        let voice = overtones(&sound[9600..], 110.0, 100.0, 4000.0);
        (overtones(&sound[9600..], 55.0, 100.0, 4000.0) - voice) / voice
    };
    let (plain, airy) = (air(voice()), air(voice().set(vocal::BREATH, 1.0)));
    let whisper = air(voice().set(vocal::BREATH, 1.0).set(vocal::EFFORT, 0.0));
    assert!(plain < 0.01 && airy > 0.1 && whisper > 0.5, "{plain} {airy} {whisper}");
}

#[test]
fn growl_adds_a_rough_voice_an_octave_below_the_note() {
    // The A below middle C is 220 Hz: the octave below it is 110 Hz.
    let below = |growl: f32| {
        let sound = sung(voice().words(0, "Aah").set(vocal::GROWL, growl).at(0, on(57)), 28_800);
        level_at(&sound[9600..], 110.0) / level_at(&sound[9600..], 220.0)
    };
    assert!(below(0.0) < 0.01 && below(1.0) > 0.3, "{} {}", below(0.0), below(1.0));
}

#[test]
fn all_the_way_through_the_nose_the_voice_is_a_hum() {
    let top = |nasal: f32| {
        let sound = sung(voice().words(0, "Aah").set(vocal::NASAL, nasal).at(0, on(45)), 28_800);
        overtones(&sound[9600..], 110.0, 500.0, 4000.0) / overtones(&sound[9600..], 110.0, 100.0, 500.0)
    };
    assert!(top(1.0) < 0.1 * top(0.0), "{} {}", top(1.0), top(0.0));
}

#[test]
fn the_overtone_setting_picks_out_one_overtone_as_a_whistle_and_the_harmonic_setting_says_which() {
    let drone = || voice().words(0, "Ooh").set(vocal::OVERTONE, 1.0).at(0, on(45));
    let whistle = |sound: &[f32]| (loudest_overtone(sound, 110.0, 300.0, 3000.0) / 110.0).round();
    for harmonic in [6.0, 8.0, 12.0] {
        assert_eq!(whistle(&sung(drone().set(vocal::HARMONIC, harmonic), 28_800)[9600..]), harmonic);
    }
    // Moving the harmonic setting plays a tune of whistles over a note that stays.
    let moved = sung(drone().set(vocal::HARMONIC, 8.0).turn(24_000, vocal::HARMONIC, 10.0), 48_000);
    assert_eq!((whistle(&moved[9600..24_000]), whistle(&moved[33_600..])), (8.0, 10.0));
    let note = |sound: &[f32]| level_at(sound, 110.0);
    assert!((note(&moved[33_600..]) / note(&moved[9600..24_000]) - 1.0).abs() < 0.1);

    // With the overtone setting at nothing there is no whistle.
    let plain = sung(drone().set(vocal::OVERTONE, 0.0), 28_800);
    let stands_out = |sound: &[f32]| level_at(sound, 880.0) / level_at(sound, 770.0);
    assert!(stands_out(&moved[9600..24_000]) > 4.0 * stands_out(&plain[9600..]));
}

#[test]
fn vibrato_wobbles_the_pitch_a_moment_after_a_note_starts() {
    let held = |vibrato: f32| sung(voice().words(0, "Ooh").set(vocal::VIBRATO, vibrato).at(0, on(69)), 72_000);
    let (straight, wobbled) = (held(0.0), held(1.0));
    assert_eq!(straight[..9600], wobbled[..9600], "the first fifth of a second is the same");
    // Later the pitch moves, so less of the sound is at the pitch of the note itself.
    let on_the_note = |sound: &[f32]| level_at(&sound[24_000..], 440.0);
    assert!(on_the_note(&wobbled) < 0.6 * on_the_note(&straight));
}

#[test]
fn drift_keeps_a_held_note_from_being_dead_straight() {
    // How far apart the loudest and the quietest quarter of a second of a held note are.
    let uneven = |drift: f32| {
        let sound = sung(voice().words(0, "Ooh").set(vocal::DRIFT, drift).at(0, on(69)), 120_000);
        let levels: Vec<f32> = sound[24_000..].chunks(12_000).map(loudness).collect();
        levels.iter().fold(0.0, |most: f32, level| most.max(*level))
            / levels.iter().fold(1.0, |least: f32, level| least.min(*level))
    };
    assert!(uneven(0.0) < 1.01 && uneven(1.0) > 1.05, "{} {}", uneven(0.0), uneven(1.0));
}

#[test]
fn the_jaw_the_tongue_and_the_lips_move_the_resonances_of_every_vowel() {
    // "Uh" sits in the middle of the mouth.
    let resonance = |param: usize, value: f32, from: f32, to: f32| {
        let sound = sung(voice().words(0, "/uh/").set(vocal::SIZE, 0.68).set(param, value).at(0, on(45)), 28_800);
        loudest_overtone(&sound[9600..], 110.0, from, to)
    };
    let first = |open: f32| resonance(vocal::OPEN, open, 200.0, 1000.0);
    assert!(first(0.0) < first(0.5) && first(0.5) < first(1.0), "an open jaw lifts the first resonance");
    let second = |front: f32| resonance(vocal::FRONT, front, 1000.0, 2400.0);
    assert!(second(0.0) < second(1.0), "the tongue forward lifts the second: {} {}", second(0.0), second(1.0));
    let rounded = |round: f32| resonance(vocal::ROUND, round, 1000.0, 2400.0);
    assert!(rounded(1.0) < rounded(0.0), "and rounded lips lower it: {} {}", rounded(1.0), rounded(0.0));
}

#[test]
fn the_morph_time_is_how_long_the_mouth_takes_to_move_from_one_vowel_to_the_next() {
    // "Ee" has a strong resonance high up, which "oo" has not. This is how much of it is
    // left a twentieth of a second into the "oo".
    let high = |morph: f32| {
        let sound = sung(voice().words(0, "E[C3:4] ooh[C3:4]").set(vocal::MORPH, morph).at(0, on(60)), 36_000);
        overtones(&sound[26_400..31_200], 130.81, 1800.0, 3500.0)
    };
    assert!(high(1000.0) > 5.0 * high(10.0), "{} {}", high(1000.0), high(10.0));
}

#[test]
fn a_volume_or_a_pan_for_a_track_changes_the_line_it_is_singing() {
    let line = || voice().words(0, "Ooh").at(0, in_track(0, 57));
    let (left, _) = line().at(9600, event(NOTE_VOLUME, 0, 57, 0.5)).run(table::<Vocal>(), 24_000);
    let now = peak(&left[19_200..]) / peak(&left[4800..9600]);
    assert!((now - 0.5).abs() < 0.05, "{now}");

    let (left, right) = line().at(9600, event(NOTE_PAN, 0, 57, -1.0)).run(table::<Vocal>(), 24_000);
    assert!(peak(&left[19_200..]) > 0.1 && peak(&right[19_200..]) < 0.001);
}

#[test]
fn vocalnoot_comes_with_voices_of_three_sizes_a_whisper_a_robot_a_choir_and_throat_singing() {
    let names: Vec<&str> = table::<Vocal>().presets.as_slice().iter().map(|preset| preset.name.as_str()).collect();
    let throat_singing = ["Whistled throat singing", "Deep throat singing", "Low drone"];
    assert_eq!(names, [&["Man", "Woman", "Child", "Whisper", "Robot", "Soft choir"][..], &throat_singing].concat());
    for name in names {
        let play = preset_of(table::<Vocal>(), name).set(vocal::VOLUME, 0.0).words(0, "Hello world").at(0, on(48));
        let sound = sung(play, 48_000);
        assert!(peak(&sound) > 0.03 && peak(&sound) < 0.9, "{name}: {}", peak(&sound));
    }
}

#[test]
fn one_voice_is_about_as_loud_as_a_note_of_the_other_synths_and_eight_stay_in_range() {
    let one = sung(voice().at(0, on(57)), 24_000);
    assert!((0.2..0.5).contains(&peak(&one)), "{}", peak(&one));
    // Eight notes at the volume the module comes with.
    let eight = Play::new(table::<Vocal>()).set(vocal::SINGERS, 8.0);
    let eight = [48, 52, 55, 59, 62, 64, 67, 71].iter().fold(eight, |play, key| play.at(0, on(*key)));
    assert!(peak(&sung(eight, 48_000)) < 1.0);
}

// ---- VocalNoot: a note for each syllable

/// A note of a track that is told, just before it, to sing one syllable of the first slot.
fn syllable(play: Play<'static>, frame: usize, track: u32, step: i32) -> Play<'static> {
    play.at(frame, event(NOTE_SLOT, track, 0, 1.0)).at(frame, in_track(track, step))
}

/// A track lets go of its note, as the program has it do before the next note.
fn let_go(track: u32) -> Event {
    event(NOTE_OFF, track, 0, 0.0)
}

#[test]
fn each_note_of_a_track_sings_the_next_syllable_at_its_own_pitch_for_as_long_as_it_is_held() {
    // The marks in the line do not count: the pattern has the tune. A step is 6000 frames,
    // and each "la" is held well past one.
    let line = voice().words(0, "La[C5:1] la[C5:1] la").set(vocal::GLIDE, 5.0);
    let tune = [57, 60, 64].iter().enumerate().fold(line, |play, (n, key)| syllable(play, n * 24_000, 0, *key));
    let sound = sung(tune, 72_000);
    for (n, key) in [57, 60, 64].iter().enumerate() {
        let held = &sound[n * 24_000 + 9600..(n + 1) * 24_000];
        assert!(sings_the_note(held, *key), "note {n}: {}", note_sung(held));
    }
}

#[test]
fn the_syllables_come_one_after_another_and_after_the_last_the_line_starts_again() {
    // "Oo" is a shut vowel and "ah" an open one. Three notes on a low A.
    let line = voice().words(0, "Ooh aah").set(vocal::MORPH, 20.0);
    let sound = sung((0..3).fold(line, |play, n| syllable(play, n * 24_000, 0, 45)), 72_000);
    let open = |n: usize| openness(&sound[n * 24_000 + 9600..(n + 1) * 24_000]);
    assert!(open(0) < 0.5 && open(1) > 2.0 && open(2) < 0.5, "{} {} {}", open(0), open(1), open(2));
}

#[test]
fn set_to_stop_a_track_sings_nothing_after_the_last_syllable_until_its_pattern_is_at_its_top_again() {
    let line = voice().words(0, "Ooh aah").set(vocal::AFTER, vocal::STOP).set(vocal::RELEASE, 20.0);
    // Three notes, each let go as the next comes. Then the top of the pattern, and one more.
    let notes = (0..3).fold(line, |play, n| syllable(play.at(n * 24_000, let_go(0)), n * 24_000, 0, 45));
    let again = syllable(notes.at(72_000, let_go(0)).at(72_000, event(PATTERN_TOP, 0, 0, 0.0)), 72_000, 0, 45);
    let sound = sung(again, 96_000);
    assert!(peak(&sound[33_600..48_000]) > 0.1, "the second note sings the last syllable");
    assert!(peak(&sound[57_600..72_000]) < 0.001, "the third has none to sing");
    assert!(openness(&sound[81_600..]) < 0.5, "and from the top it is the first syllable again");
}

#[test]
fn a_note_that_slides_keeps_the_syllable_of_the_note_before() {
    let line = voice().words(0, "Ooh aah").set(vocal::MORPH, 20.0).set(vocal::GLIDE, 5.0);
    // The second note slides: it is the same "oo", an octave up. The third sings "ah".
    let slid = syllable(syllable(line, 0, 0, 45).at(24_000, marked(vocal::SLIDE, 0)), 24_000, 0, 57);
    let sound = sung(syllable(slid, 48_000, 0, 45), 72_000);
    assert!(sings_the_note(&sound[33_600..48_000], 57));
    assert!(openness(&sound[57_600..]) > 2.0, "{}", openness(&sound[57_600..]));
}

#[test]
fn the_syllable_effect_goes_to_a_syllable_by_its_number_and_the_track_carries_on_from_there() {
    let line = voice().words(0, "Ooh ooh aah ooh").set(vocal::MORPH, 20.0);
    // The first note goes to the third syllable, so the second note sings the fourth.
    let first = syllable(line.at(0, marked(vocal::SYLLABLE, 3)), 0, 0, 45);
    let sound = sung(syllable(first, 24_000, 0, 45), 48_000);
    assert!(openness(&sound[9600..24_000]) > 2.0 && openness(&sound[33_600..]) < 0.5);
}

#[test]
fn the_effect_that_changes_the_slot_starts_the_words_from_the_first_syllable() {
    for kind in [NOTE_EFFECT, ROW_EFFECT] {
        let line = voice().words(0, "Ooh aah").set(vocal::MORPH, 20.0).set(vocal::RELEASE, 20.0);
        let first = syllable(line, 0, 0, 45).at(12_000, let_go(0));
        let words = first.at(24_000, Event { kind, ..marked(vocal::WORDS, 1) });
        let sound = sung(syllable(words, 24_000, 0, 45), 48_000);
        assert!(openness(&sound[33_600..]) < 0.5, "its first syllable again, after event {kind}");
    }
}

#[test]
fn each_track_keeps_its_own_place_in_the_words() {
    let line = voice().words(0, "Ooh aah").set(vocal::MORPH, 20.0).set(vocal::RELEASE, 20.0);
    // The first track sings a syllable and lets go. Then the second track starts the line.
    let first = syllable(line, 0, 0, 45).at(12_000, let_go(0));
    let sound = sung(syllable(first, 24_000, 1, 45), 48_000);
    assert!(openness(&sound[33_600..]) < 0.5, "its first syllable, not the second of the line");
}

#[test]
fn a_silent_pause_in_the_line_is_not_a_syllable() {
    // The full stop is a pause in the line. The second note sings "ah".
    let line = voice().words(0, "Ooh. aah").set(vocal::MORPH, 20.0);
    let sound = sung(syllable(syllable(line, 0, 0, 45), 24_000, 0, 45), 48_000);
    let second = &sound[33_600..43_200];
    assert!(openness(second) > 2.0 && air_in(second) < 0.02, "{} {}", openness(second), air_in(second));
}

#[test]
fn the_consonants_that_end_a_syllable_are_let_out_as_the_next_note_starts() {
    // "Ice" ends in a hiss, which is all in the high end. "Eye" is the same with no hiss.
    // The vowel is two in one: its second half comes first, and then the hiss, at its loudest.
    let after = |words: &str| {
        let line = voice().words(0, words).set(vocal::HISSING, 1.0);
        let sound = sung(syllable(syllable(line, 0, 0, 45), 24_000, 0, 45), 48_000);
        sharpness(&sound[27_600..31_200])
    };
    assert!(after("Ice ah") > 3.0 * after("Eye ah"), "{} {}", after("Ice ah"), after("Eye ah"));
}

#[test]
fn the_song_starting_or_stopping_puts_every_track_back_at_the_first_syllable() {
    for told in [SONG_AT, ALL_NOTES_OFF] {
        let line = voice().words(0, "Ooh aah").set(vocal::MORPH, 20.0).set(vocal::RELEASE, 20.0);
        let first = syllable(line, 0, 0, 45).at(12_000, let_go(0)).at(18_000, event(told, 0, 0, 0.0));
        let sound = sung(syllable(first, 24_000, 0, 45), 48_000);
        assert!(openness(&sound[33_600..]) < 0.5, "after event {told}");
    }
}

#[test]
fn notes_played_by_hand_share_one_place_in_the_words_and_always_start_again() {
    let line = voice().words(0, "Ooh aah").set(vocal::AFTER, vocal::STOP).set(vocal::MORPH, 20.0);
    // A note played by hand has a number far past those of the tracks: here one for each key.
    let by_hand = |play: Play<'static>, n: usize| {
        let key = 1 << 31 | n as u32;
        syllable(play, n * 24_000, key, 45).at(n * 24_000 + 12_000, let_go(key))
    };
    let sound = sung((0..3).fold(line.set(vocal::RELEASE, 20.0), by_hand), 72_000);
    let open = |n: usize| openness(&sound[n * 24_000 + 4800..n * 24_000 + 12_000]);
    assert!(open(0) < 0.5 && open(1) > 2.0 && open(2) < 0.5, "{} {} {}", open(0), open(1), open(2));
}

#[test]
fn a_key_played_by_hand_takes_up_a_line_at_a_syllable_and_any_other_note_starts_the_line() {
    // Is the first thing that is sung "aah", the third syllable? The comma is not counted.
    let starts_open = |line: Play<'static>, track: u32, told: bool| {
        let line = line.at(0, marked(vocal::SYLLABLE, 3));
        let line = if told { line.at(0, event(NOTE_SLOT, track, 0, 0.0)) } else { line };
        openness(&sung(line.at(0, in_track(track, 45)), 12_000)[4800..]) > 1.0
    };
    let line = || voice().words(0, "Ooh[A2:2], ooh[A2:2] aah[A2:2]").set(vocal::ROOT, 45.0).set(vocal::MORPH, 20.0);
    let by_hand = 1 << 31;
    assert!(starts_open(line(), by_hand, true));
    assert!(!starts_open(line(), 0, true), "a note of a pattern");
    assert!(!starts_open(line(), 1 << 30, false), "a note that came along a note link");
    // Fixed, the key does not say which slot: it takes up the line that is sung.
    let fixed = line().set(vocal::PLAYED, vocal::FIXED).set(vocal::FIRST_KEY, 45.0);
    assert!(starts_open(fixed, by_hand, true));
}

#[test]
fn fixed_a_key_sings_the_line_of_its_slot_however_the_slot_is_to_be_sung() {
    let line = voice().set(vocal::PLAYED, vocal::FIXED).words(0, TWO_NOTES).set(vocal::GLIDE, 5.0);
    let sound = sung(syllable(line, 0, 0, 60), 24_000);
    assert!(sings_the_note(&sound[2400..10_800], 60) && sings_the_note(&sound[14_400..22_800], 64));
}

// ---- VocalNoot: breaths

/// How much of a sound is air and not a note: how loud it is half way between the overtones
/// of a low A, next to how loud it is at them. A sung A is near 0, and noise is near 1. The
/// sound is to be a whole number of fifths of a second long: 9600 frames.
fn air_in(sound: &[f32]) -> f32 {
    let note = overtones(sound, 110.0, 100.0, 4000.0);
    (overtones(sound, 55.0, 100.0, 4000.0) - note) / note
}

/// A low A for four steps, a pause of four steps, and the A again. A step is 6000 frames, so
/// the pause is from 24,000 frames to 48,000. `mark` is what the pause is written with.
fn paused(mark: &str, breaths: f32) -> Vec<f32> {
    let line = format!("Aah[A2:4]{mark}[:4] aah[A2:4]");
    sung(voice().words(0, &line).set(vocal::BREATHS, breaths).at(0, on(60)), 60_000)
}

/// An effect in a row of a track that has no note.
fn in_a_row(command: char, track: u32) -> Event {
    Event { kind: ROW_EFFECT, note: track, ..marked(command, 0) }
}

#[test]
fn the_singer_takes_a_breath_in_at_the_end_of_the_pause_of_a_comma() {
    // A breath in lasts 200 ms, which is 9600 frames: it starts at 38,400.
    let sound = paused(",", 0.5);
    let (vowel, quiet) = (loudness(&sound[9600..19_200]), loudness(&sound[28_800..38_400]));
    let (early, late) = (loudness(&sound[38_880..41_280]), loudness(&sound[45_600..48_000]));
    assert!(quiet < 0.005 * vowel, "the pause is quiet first: {quiet} beside {vowel}");
    assert!(late > 0.1 * vowel && late < 0.5 * vowel, "the breath is heard, under the voice: {late} beside {vowel}");
    assert!(early < 0.6 * late, "it swells: {early}, and then {late}");
    let (breath, sung) = (air_in(&sound[38_400..48_000]), air_in(&sound[9600..19_200]));
    assert!(breath > 0.5 && sung < 0.01, "it is air and not a note: {breath} beside {sung}");
    assert!(sings_the_note(&sound[50_400..57_600], 45), "and the next note starts on its step");
}

#[test]
fn with_the_breaths_at_nothing_a_comma_is_silent_and_a_full_stop_always_is() {
    let silent = |sound: &[f32]| loudness(&sound[28_800..48_000]) < 1e-4 * loudness(&sound[9600..19_200]);
    assert!(silent(&paused(",", 0.0)), "a comma with no breaths");
    assert!(silent(&paused(".", 1.0)), "a full stop");
    assert!(!silent(&paused(",", 1.0)));
    assert_eq!(paused(",", 0.0), paused(".", 1.0), "they are the same pause");
}

#[test]
fn the_breaths_setting_says_how_loud_a_breath_is() {
    let breath = |breaths: f32| loudness(&paused(",", breaths)[44_400..48_000]);
    assert!(breath(1.0) > 1.8 * breath(0.5) && breath(0.5) > 1.8 * breath(0.25));
}

#[test]
fn a_vowel_before_a_breath_ends_with_a_little_breath_out() {
    // From 30 ms to 60 ms into the pause, next to the vowel.
    let after = |mark: &str| {
        let sound = paused(mark, 0.5);
        loudness(&sound[25_440..26_880]) / loudness(&sound[9600..19_200])
    };
    let (breath, none) = (after(","), after("."));
    assert!(breath > 10.0 * none && breath < 0.1, "{breath} beside {none}");
}

#[test]
fn a_pause_shorter_than_a_breath_has_the_end_of_the_breath() {
    // A comma of one step: from 24,000 frames to 30,000.
    let line = voice().words(0, "Aah[A2:4], aah[A2:4]").set(vocal::BREATHS, 1.0).at(0, on(60));
    let sound = sung(line, 42_000);
    assert!(loudness(&sound[27_600..30_000]) > 0.1 * loudness(&sound[9600..19_200]), "the breath is there");
    let next = &sound[31_200..40_800];
    assert!(sings_the_note(next, 45) && air_in(next) < 0.02, "and it is over as the note starts: {}", air_in(next));
}

#[test]
fn the_breath_effect_is_a_breath_in_that_ends_what_its_track_sings_and_uses_up_no_syllable() {
    // Each note sings a syllable. "Ooh" is held on a low A. Half a second in comes a breath,
    // which lasts 200 ms, to 33,600 frames. The next note is a second in.
    let line = || syllable(voice().words(0, "Ooh aah").set(vocal::MORPH, 20.0), 0, 0, 45);
    let sound = sung(syllable(line().at(24_000, in_a_row(vocal::BREATHE, 0)), 48_000, 0, 45), 72_000);
    let (held, breath) = (&sound[9600..24_000], &sound[26_400..36_000]);
    assert!(air_in(breath) > 0.5, "the note stops, and air is heard: {}", air_in(breath));
    assert!(loudness(breath) > 0.03 * loudness(held), "{} beside {}", loudness(breath), loudness(held));
    assert!(loudness(&sound[36_000..48_000]) < 0.01 * loudness(breath), "then the breath is over");
    assert!(openness(&sound[57_600..72_000]) > 2.0, "and the next note sings the second syllable");

    // With the breaths at nothing the effect does nothing: the note is held on.
    let none = || line().set(vocal::BREATHS, 0.0);
    assert_eq!(sung(none().at(24_000, in_a_row(vocal::BREATHE, 0)), 48_000), sung(none(), 48_000));
    // In a row with a note, the note is sung and there is no breath.
    let with_a_note = syllable(line().at(24_000, marked(vocal::BREATHE, 0)), 24_000, 0, 45);
    assert_eq!(sung(with_a_note, 48_000), sung(syllable(line(), 24_000, 0, 45), 48_000));
}

#[test]
fn the_breath_effect_stops_a_line_that_its_track_sings() {
    // The slot is sung as a line: "ooh" while the key is down, and when it is let go an "aah"
    // that takes two seconds to die away. The breath does not let the key go. It stops the line.
    let line = voice().words(0, "Ooh(Aah)").set(vocal::RELEASE, 2000.0).at(0, sings(0)).at(0, in_track(0, 45));
    let sound = sung(line.at(24_000, in_a_row(vocal::BREATHE, 0)), 48_000);
    let breath = &sound[26_400..36_000];
    assert!(air_in(breath) > 0.5, "there is no \"aah\" under the breath: {}", air_in(breath));
}

#[test]
fn the_next_note_of_a_track_ends_its_breath() {
    // The breath starts at 24,000 frames and would last to 33,600. The next note is at 26,400,
    // and its vowel is sung by 28,800.
    let breath = syllable(voice().words(0, "Ooh aah"), 0, 0, 45).at(24_000, in_a_row(vocal::BREATHE, 0));
    let sound = sung(syllable(breath, 26_400, 0, 45), 48_000);
    assert!(air_in(&sound[28_800..38_400]) < 0.02, "{}", air_in(&sound[28_800..38_400]));
}

#[test]
fn a_note_that_slides_where_the_note_before_is_dying_away_is_a_new_note() {
    // The first note is let go a tenth of a second before the next, and takes longer to die away.
    let line = voice().words(0, "Ooh").at(0, in_track(0, 57)).at(19_200, event(NOTE_OFF, 0, 57, 0.0));
    let sound = sung(line.at(24_000, marked(vocal::SLIDE, 0)).at(24_000, in_track(0, 57)), 48_000);
    let (first, next) = (&sound[9600..19_200], &sound[36_000..45_600]);
    assert!(loudness(next) > 0.7 * loudness(first), "it is sung: {} beside {}", loudness(next), loudness(first));
}

#[test]
fn a_note_that_slides_after_a_breath_is_a_new_note_and_sings_the_next_syllable() {
    // A tenth of a second after the breath started, there is no note left to slide from.
    let breath = syllable(voice().words(0, "Ooh aah"), 0, 0, 45).at(24_000, in_a_row(vocal::BREATHE, 0));
    let sound = sung(syllable(breath.at(28_800, marked(vocal::SLIDE, 0)), 28_800, 0, 45), 48_000);
    let (first, next) = (&sound[9600..24_000], &sound[38_400..48_000]);
    assert!(loudness(next) > 0.5 * loudness(first), "it is sung: {} beside {}", loudness(next), loudness(first));
    assert!(openness(next) > 2.0 && air_in(next) < 0.02, "{} {}", openness(next), air_in(next));
}

#[test]
fn where_each_note_sings_a_syllable_a_comma_is_a_syllable_and_its_note_takes_the_breath() {
    // Three notes on a low A, half a second apart: "ooh", the breath, and "aah". The breath
    // starts with its note and lasts 200 ms, to 33,600 frames: the length that the comma has in
    // the line does not count, as no length in the line does.
    let line = voice().words(0, "Ooh,[:4] aah").set(vocal::MORPH, 20.0);
    let sound = sung((0..3).fold(line, |play, n| syllable(play, n * 24_000, 0, 45)), 72_000);
    let (first, breath, third) = (&sound[9600..19_200], &sound[26_400..36_000], &sound[57_600..67_200]);
    assert!(openness(first) < 0.5 && air_in(first) < 0.02, "the first note sings \"ooh\"");
    assert!(air_in(breath) > 0.5, "the second stops it and takes the breath: {}", air_in(breath));
    assert!(loudness(breath) > 0.03 * loudness(first), "{} beside {}", loudness(breath), loudness(first));
    assert!(loudness(&sound[36_000..48_000]) < 0.01 * loudness(breath), "then it is quiet");
    assert!(openness(third) > 2.0 && air_in(third) < 0.02, "and the third sings \"aah\"");
}

#[test]
fn a_breath_has_a_number_as_the_other_syllables_have() {
    // "Ooh" is syllable 1, the breath is 2 and "aah" is 3.
    let goes_to = |number: u8| {
        let line = voice().words(0, "Ooh, aah").set(vocal::MORPH, 20.0).at(0, marked(vocal::SYLLABLE, number));
        sung(syllable(line, 0, 0, 45), 24_000)
    };
    let (second, third) = (goes_to(2), goes_to(3));
    assert!(air_in(&second[..9600]) > 0.5, "a note that goes to 2 takes the breath: {}", air_in(&second[..9600]));
    let sung = &third[9600..19_200];
    assert!(openness(sung) > 2.0 && air_in(sung) < 0.02, "and one that goes to 3 sings \"aah\"");
}

#[test]
fn with_the_breaths_at_nothing_a_comma_is_no_syllable_where_each_note_sings_one() {
    // The second note sings "aah", as it did before a singer took breaths.
    let two_notes = |words: &str| {
        let line = voice().words(0, words).set(vocal::BREATHS, 0.0);
        sung(syllable(syllable(line, 0, 0, 45), 24_000, 0, 45), 48_000)
    };
    assert_eq!(two_notes("Ooh, aah"), two_notes("Ooh aah"));
}

/// How loud a sound is between two pitches, in Hz.
fn between(sound: &[f32], from: i32, to: i32) -> f32 {
    (from..to).step_by(50).map(|hz| level_at(sound, hz as f32)).sum()
}

#[test]
fn an_s_after_a_breath_swells_in_from_nothing() {
    // The "s" of "see" starts 100 ms before its vowel, at 43,200 frames, where the breath is
    // at its loudest. Its hiss is round 6500 Hz. The first 5 ms of it, and 5 ms from its middle.
    let line = voice().words(0, "Aah[A2:4],[:4] see[A2:4]").set(vocal::BREATHS, 1.0).at(0, on(60));
    let sound = sung(line, 60_000);
    let (start, middle) = (between(&sound[43_200..43_440], 5500, 7500), between(&sound[45_600..45_840], 5500, 7500));
    assert!(start < 0.6 * middle, "{start}, and then {middle}");
}

#[test]
fn the_hiss_setting_turns_down_an_s_and_a_ch_and_leaves_a_t_as_it_was() {
    // "Ah" for four steps, and then the word: its consonants end at 24,000 frames. The hiss of
    // an "s" is round 6500 Hz, and that of a "ch" round 3000 Hz.
    let said = |word: &str, hiss: f32| {
        let words = format!("Ah[C4:4] {word}[C4:4]");
        sung(voice().words(0, &words).set(vocal::HISSING, hiss).at(0, in_track(0, 60)), 28_000)
    };
    for (word, from) in [("sah", 5500), ("chah", 2000)] {
        let hiss = |setting: f32| between(&said(word, setting)[24_000 - 2400..24_000 - 480], from, from + 2000);
        let (full, half, none) = (hiss(1.0), hiss(0.5), hiss(0.0));
        assert!(half > 0.4 * full && half < 0.6 * full, "{word}: {half} beside {full}");
        assert!(none < 0.05 * full, "{word}: {none} beside {full}");
    }
    assert_eq!(said("tah", 1.0), said("tah", 0.0), "the burst of a \"t\" is no hiss");
}

// ---- The long file player

/// A long file player that is handed, in each chunk, a chunk of sound that is 0.5 on the
/// left side and 0.25 on the right: what the program reads for it from the disk.
fn handed_a_chunk(play: Play) -> (Vec<f32>, Vec<f32>) {
    let sound: Vec<f32> = [vec![0.5; CHUNK], vec![0.25; CHUNK]].concat();
    Play { samples: vec![slot(&sound, 2, RATE)], ..play }.run(table::<LongFile>(), 4 * CHUNK)
}

#[test]
fn the_long_file_player_passes_on_the_sound_it_is_handed_for_each_chunk() {
    let (left, right) = handed_a_chunk(Play::new(table::<LongFile>()));
    assert!(left.iter().all(|x| *x == 0.5) && right.iter().all(|x| *x == 0.25));
    // With nothing handed to it, it is silent.
    let (left, right) = Play::new(table::<LongFile>()).run(table::<LongFile>(), 4 * CHUNK);
    assert_eq!((peak(&left), peak(&right)), (0.0, 0.0));
}

#[test]
fn the_long_file_player_has_a_volume_and_a_pan_that_turns_one_side_down() {
    let quiet = handed_a_chunk(Play::new(table::<LongFile>()).set(file::VOLUME, -20.0));
    assert!((quiet.0[100] - 0.05).abs() < 1e-4 && (quiet.1[100] - 0.025).abs() < 1e-4);
    let to_the_left = handed_a_chunk(Play::new(table::<LongFile>()).set(file::PAN, -1.0));
    assert_eq!((to_the_left.0[100], to_the_left.1[100]), (0.5, 0.0));
    let half_right = handed_a_chunk(Play::new(table::<LongFile>()).set(file::PAN, 0.5));
    assert_eq!((half_right.0[100], half_right.1[100]), (0.25, 0.25));
}

// ---- The wavetable synth

/// A wavetable synth at full volume, with its filter wide open, that holds a note at full
/// level and stops soon after it is let go.
fn tabled() -> Play<'static> {
    let open = Play::new(table::<Wavetable>()).set(wavetable::VOLUME, 0.0).set(wavetable::CUTOFF, 20_000.0);
    open.set(wavetable::RESONANCE, 0.0).set(wavetable::SUSTAIN, 1.0).set(wavetable::RELEASE, 5.0)
}

/// The left side of a second of a note of 480 Hz, and how much of an overtone of that note
/// there is in it once it has settled.
fn a_second_of(play: Play) -> Vec<f32> {
    play.at(0, tone_on(1, 480.0)).run(table::<Wavetable>(), 48_000).0
}

fn overtone_of(sound: &[f32], number: usize) -> f32 {
    level_at(&sound[4800..], 480.0 * number as f32)
}

/// The numbers of the tables that come with the program, on the table switch.
const BASIC_SHAPES: f32 = 0.0;
const OVERTONES: f32 = 2.0;

#[test]
fn the_table_switch_of_the_wavetable_synth_names_the_tables_that_come_with_the_program_and_then_the_sample() {
    let switch = &table::<Wavetable>().descriptor.params.as_slice()[wavetable::TABLE];
    let names: Vec<&str> = switch.labels.as_slice().iter().map(|label| label.as_str()).collect();
    let (with_the_program, last) = names.split_at(noot_dsp::wavetable::NAMES.len());
    assert_eq!(with_the_program, noot_dsp::wavetable::NAMES);
    assert_eq!((last, wavetable::FROM_SAMPLE), (&["sample"][..], 6));
}

#[test]
fn the_position_moves_through_the_shapes_of_the_table() {
    // The basic shapes: a sine, a triangle, a saw, a square and a narrow pulse.
    let at =
        |position: f32| a_second_of(tabled().set(wavetable::TABLE, BASIC_SHAPES).set(wavetable::POSITION, position));
    let sine = at(0.0);
    assert!(
        (overtone_of(&sine, 1) - 1.0).abs() < 0.02 && overtone_of(&sine, 2) < 0.002 && overtone_of(&sine, 3) < 0.002
    );
    let saw = at(0.5);
    assert!(
        (overtone_of(&saw, 2) / overtone_of(&saw, 1) - 0.5).abs() < 0.02,
        "each overtone of a saw is 1 over its number"
    );
    let square = at(0.75);
    assert!(
        overtone_of(&square, 2) < 0.002 && (overtone_of(&square, 3) / overtone_of(&square, 1) - 1.0 / 3.0).abs() < 0.02
    );
    // Half way from the saw to the square it is half of each: the second overtone is half
    // of what the saw has.
    let between = at(0.625);
    let (half, whole) = (overtone_of(&between, 2), overtone_of(&saw, 2));
    assert!(half > 0.3 * whole && half < 0.7 * whole, "{half} {whole}");
}

#[test]
fn the_position_envelope_moves_through_the_table_as_a_note_plays() {
    // The table with one overtone in each of its sixteen shapes. The envelope takes the
    // position from the first shape to the last in two seconds, and holds it there.
    let moving = tabled().set(wavetable::TABLE, OVERTONES).set(wavetable::POSITION, 0.0);
    let moving = moving.set(wavetable::POSITION_ENV, 1.0).set(wavetable::POSITION_ATTACK, 2000.0);
    let play = moving.set(wavetable::POSITION_SUSTAIN, 1.0).at(0, tone_on(1, 100.0));
    let sound = play.run(table::<Wavetable>(), 120_000).0;
    let overtone = |from: usize, number: usize| level_at(&sound[from..from + 2400], 100.0 * number as f32);
    assert!(overtone(0, 1) > 0.5 && overtone(0, 16) < 0.01, "it starts on the first overtone");
    // Half way there it is between the eighth shape and the ninth.
    assert!(overtone(46_800, 8) > 0.3 && overtone(46_800, 9) > 0.3 && overtone(46_800, 1) < 0.01);
    assert!(overtone(108_000, 16) > 0.9 && overtone(108_000, 8) < 0.01, "and it ends on the sixteenth");
    assert!((play.meter.get() - 1.0).abs() < 0.01, "the module says where in the table it is: {}", play.meter.get());

    // Turned the other way, the envelope moves the position back.
    let back = tabled().set(wavetable::TABLE, OVERTONES).set(wavetable::POSITION, 1.0);
    let back = back.set(wavetable::POSITION_ENV, -1.0).set(wavetable::POSITION_ATTACK, 500.0);
    let sound = back.set(wavetable::POSITION_SUSTAIN, 1.0).at(0, tone_on(1, 100.0)).run(table::<Wavetable>(), 48_000).0;
    assert!(level_at(&sound[36_000..], 100.0) > 0.9);
}

#[test]
fn where_the_wavetable_synth_is_in_its_table_follows_the_position_setting() {
    let still = tabled().set(wavetable::POSITION, 0.3);
    still.run(table::<Wavetable>(), 4800);
    assert!((still.meter.get() - 0.3).abs() < 1e-6, "with no note it is where the setting is");
    let held =
        tabled().set(wavetable::POSITION, 0.2).set(wavetable::POSITION_ENV, 0.5).set(wavetable::POSITION_SUSTAIN, 1.0);
    let held = held.at(0, tone_on(1, 480.0));
    held.run(table::<Wavetable>(), 48_000);
    assert!((held.meter.get() - 0.7).abs() < 0.01, "{}", held.meter.get());
}

#[test]
fn copies_of_the_tone_play_out_of_tune_with_each_other_and_are_spread_between_the_sides() {
    // Three copies of a sine wave, a semitone apart: 453 Hz on the left, 480 Hz in the
    // middle and 508.5 Hz on the right.
    let three = tabled().set(wavetable::POSITION, 0.0).set(wavetable::COPIES_PLAYED, 2.0);
    let three = three.set(wavetable::DETUNE, 100.0).set(wavetable::SPREAD, 1.0).at(0, tone_on(1, 480.0));
    let (left, right) = three.run(table::<Wavetable>(), 96_000);
    let (low, high) = (480.0 / 2f32.powf(1.0 / 12.0), 480.0 * 2f32.powf(1.0 / 12.0));
    let heard = |side: &[f32], hz: f32| level_at(&side[4800..], hz);
    assert!(heard(&left, low) > 0.5 && heard(&left, 480.0) > 0.5 && heard(&left, high) < 0.01);
    assert!(heard(&right, high) > 0.5 && heard(&right, 480.0) > 0.5 && heard(&right, low) < 0.01);

    // With no spread every copy is on both sides, and seven copies are about as loud as one.
    let copies = |copies: f32| {
        let play = tabled().set(wavetable::POSITION, 0.0).set(wavetable::COPIES_PLAYED, copies - 1.0);
        let (left, right) =
            play.set(wavetable::SPREAD, 0.0).at(0, tone_on(1, 480.0)).run(table::<Wavetable>(), 192_000);
        assert_eq!(left, right);
        loudness(&left[4800..])
    };
    let (one, seven) = (copies(1.0), copies(7.0));
    assert!((0.8..1.25).contains(&(seven / one)), "{one} {seven}");
}

#[test]
fn a_high_note_of_the_wavetable_synth_has_no_false_tones() {
    // A saw at 5000 Hz. Its sixth overtone, at 30 000 Hz, would fold back to 18 000 Hz, and
    // its tenth to 2000 Hz.
    let saw = tabled().set(wavetable::POSITION, 0.5).at(0, tone_on(1, 5000.0));
    let sound = saw.run(table::<Wavetable>(), 48_000).0;
    let at = |hz: f32| level_at(&sound[4800..], hz);
    assert!(at(5000.0) > 0.3 && at(10_000.0) > 0.1, "{} {}", at(5000.0), at(10_000.0));
    assert!(at(18_000.0) < 0.003 && at(2000.0) < 0.003, "{} {}", at(18_000.0), at(2000.0));
}

#[test]
fn the_filter_of_the_wavetable_synth_takes_the_high_end_away_and_its_envelope_opens_it() {
    let saw = || tabled().set(wavetable::POSITION, 0.5);
    let open = a_second_of(saw());
    let shut = a_second_of(saw().set(wavetable::CUTOFF, 300.0));
    let fifth = |sound: &[f32]| overtone_of(sound, 5) / overtone_of(sound, 1);
    assert!(fifth(&shut) < 0.1 * fifth(&open), "{} {}", fifth(&shut), fifth(&open));
    // The envelope lifts the cutoff by four octaves while the note is held.
    let lifted =
        saw().set(wavetable::CUTOFF, 300.0).set(wavetable::FILTER_ENV, 4.0).set(wavetable::FILTER_SUSTAIN, 1.0);
    assert!(fifth(&a_second_of(lifted)) > 5.0 * fifth(&shut));
}

#[test]
fn the_volume_envelope_of_the_wavetable_synth_shapes_each_note() {
    let shaped = tabled().set(wavetable::ATTACK, 100.0).set(wavetable::DECAY, 100.0).set(wavetable::SUSTAIN, 0.5);
    let shaped = shaped.set(wavetable::RELEASE, 200.0).set(wavetable::POSITION, 0.0);
    let sound = shaped.at(0, tone_on(1, 480.0)).at(28_800, off(1)).run(table::<Wavetable>(), 48_000).0;
    let at = |from: usize| peak(&sound[from..from + 480]);
    assert!(at(960) < 0.4, "coming in: {}", at(960));
    assert!(at(4800) > 0.9, "at the top after its attack: {}", at(4800));
    assert!((at(24_000) - 0.5).abs() < 0.03, "held at its sustain: {}", at(24_000));
    assert!(at(31_200) < 0.3 && at(31_200) > 0.02, "dying away: {}", at(31_200));
    assert_eq!(at(47_000), 0.0, "and then silent");
}

/// A table of two shapes as the program hands it to the module: a sine wave, and a sine
/// wave three times as high, with every copy of the two for high notes.
fn two_shapes() -> Vec<f32> {
    use noot_dsp::wavetable::{SHAPE, levels};
    let wave = |turns: usize| {
        (0..SHAPE).map(move |frame| (std::f32::consts::TAU * (turns * frame) as f32 / SHAPE as f32).sin())
    };
    levels(&wave(1).chain(wave(3)).collect::<Vec<f32>>()).into_vec()
}

#[test]
fn a_table_cut_from_the_sample_is_played_when_the_table_switch_says_so() {
    let table = two_shapes();
    let from_the_sample = |position: f32| {
        let play = tabled().set(wavetable::TABLE, wavetable::FROM_SAMPLE as f32).set(wavetable::POSITION, position);
        a_second_of(Play { samples: vec![slot(&table, 1, RATE)], ..play })
    };
    let (first, last) = (from_the_sample(0.0), from_the_sample(1.0));
    assert!(overtone_of(&first, 1) > 0.9 && overtone_of(&first, 3) < 0.002);
    assert!(overtone_of(&last, 3) > 0.9 && overtone_of(&last, 1) < 0.002);
    // With no sample in the slot there is nothing to play.
    let empty = tabled().set(wavetable::TABLE, wavetable::FROM_SAMPLE as f32);
    assert_eq!(peak(&a_second_of(empty)), 0.0);
    // And a table that comes with the program takes no notice of the sample.
    let own = tabled().set(wavetable::POSITION, 0.0);
    assert!(overtone_of(&a_second_of(Play { samples: vec![slot(&table, 1, RATE)], ..own }), 3) < 0.002);
}

#[test]
fn a_note_of_the_wavetable_synth_has_a_volume_and_a_place_and_can_be_cut() {
    let sine = || tabled().set(wavetable::POSITION, 0.0).at(0, tone_on(1, 480.0));
    let level = |play: Play| level_at(&play.run(table::<Wavetable>(), 14_400).0[4800..], 480.0);
    assert!((level(sine().at(2400, event(NOTE_VOLUME, 1, 60, 0.5))) - 0.5).abs() < 0.02);
    assert!((level(sine().set(wavetable::VOLUME, -20.0)) - 0.1).abs() < 0.005);
    let (left, right) = sine().at(0, event(NOTE_PAN, 1, 60, -1.0)).run(table::<Wavetable>(), 14_400);
    assert!(peak(&left[4800..]) > 0.9 && peak(&right[4800..]) < 0.001);
    let long = || sine().set(wavetable::RELEASE, 5000.0);
    let cut = long().at(4800, event(NOTE_CUT, 1, 60, 0.0)).run(table::<Wavetable>(), 9600).0;
    assert!(peak(&cut[4320..4800]) > 0.9 && peak(&cut[5280..]) == 0.0);
    let stopped = sine().at(4800, event(ALL_NOTES_OFF, 0, 0, 0.0)).run(table::<Wavetable>(), 14_400).0;
    assert_eq!(peak(&stopped[9600..]), 0.0);
}

#[test]
fn the_wavetable_synth_plays_eight_notes_at_once() {
    let chord = (0..8u32)
        .fold(tabled().set(wavetable::POSITION, 0.0), |play, key| play.at(0, tone_on(key, 300.0 + 100.0 * key as f64)));
    let sound = chord.run(table::<Wavetable>(), 48_000).0;
    for key in 0..8 {
        let hz = 300.0 + 100.0 * key as f32;
        assert!((level_at(&sound[4800..], hz) - 1.0).abs() < 0.05, "{hz} Hz: {}", level_at(&sound[4800..], hz));
    }
}

// ---- The organ

/// An organ at full volume with every drawbar pushed in, no click, no percussion and no
/// speaker: it is silent until a drawbar is pulled out.
fn organ_of() -> Play<'static> {
    let plain = Play::new(table::<Organ>()).set(organ::VOLUME, 0.0).set(organ::CLICK, 0.0);
    (0..organ::DRAWBARS).fold(plain.set(organ::SPEAKER, organ::OFF), |organ, bar| organ.set(bar, 0.0))
}

fn organ_plays(play: Play, frames: usize) -> Vec<f32> {
    play.run(table::<Organ>(), frames).0
}

/// The drawbar of the note itself.
const EIGHT_FOOT: usize = 2;

#[test]
fn each_drawbar_of_the_organ_is_a_plain_tone_at_a_pitch_of_its_own() {
    // For a note of 400 Hz: an octave below, a fifth above, the note, and so on up.
    let pitches = [200.0, 600.0, 400.0, 800.0, 1200.0, 1600.0, 2000.0, 2400.0, 3200.0];
    for (bar, hz) in pitches.into_iter().enumerate() {
        let sound = organ_plays(organ_of().set(bar, 8.0).at(0, tone_on(1, 400.0)), 28_800);
        let heard = &sound[4800..];
        assert!((level_at(heard, hz) - 0.25).abs() < 0.005, "drawbar {bar} is {hz} Hz: {}", level_at(heard, hz));
        let others: f32 = pitches.into_iter().filter(|other| *other != hz).map(|other| level_at(heard, other)).sum();
        assert!(others < 0.005, "and nothing else: {others}");
        assert!((loudness(heard) - 0.25 / 2f32.sqrt()).abs() < 0.003, "a plain tone has no overtones");
    }
    assert_eq!(peak(&organ_plays(organ_of().at(0, tone_on(1, 400.0)), 9600)), 0.0, "with none out there is silence");
}

#[test]
fn a_drawbar_is_quieter_by_3_db_for_each_step_it_is_pushed_in() {
    let level = |out: f32| {
        let sound = organ_plays(organ_of().set(EIGHT_FOOT, out).at(0, tone_on(1, 400.0)), 28_800);
        level_at(&sound[4800..], 400.0)
    };
    let full = level(8.0);
    for (out, db) in [(7.0, -3.0), (4.0, -12.0), (1.0, -21.0)] {
        let quieter = 20.0 * (level(out) / full).log10();
        assert!((quieter - db).abs() < 0.1, "at {out}: {quieter} dB");
    }
    assert_eq!(level(0.0), 0.0);
}

#[test]
fn every_key_that_is_held_on_the_organ_sounds_and_as_loud_at_the_end_as_at_the_start() {
    // Twelve keys at once, 100 Hz apart.
    let chord = (0..12u32)
        .fold(organ_of().set(EIGHT_FOOT, 8.0), |organ, key| organ.at(0, tone_on(key, 300.0 + 100.0 * key as f64)));
    let sound = organ_plays(chord, 96_000);
    for key in 0..12 {
        let hz = 300.0 + 100.0 * key as f32;
        let (early, late) = (level_at(&sound[4800..14_400], hz), level_at(&sound[86_400..], hz));
        assert!((early - 0.25).abs() < 0.01 && (late - 0.25).abs() < 0.01, "{hz} Hz: {early} then {late}");
    }
    // A key that is let go is silent soon after, and the others stay.
    let two = organ_of().set(EIGHT_FOOT, 8.0).at(0, tone_on(1, 400.0)).at(0, tone_on(2, 600.0)).at(9600, off(1));
    let sound = organ_plays(two, 28_800);
    assert!(level_at(&sound[14_400..], 400.0) < 0.001 && (level_at(&sound[14_400..], 600.0) - 0.25).abs() < 0.01);
}

#[test]
fn a_drawbar_too_high_to_be_played_is_left_out_of_a_very_high_note() {
    // The top drawbar of a note of 4000 Hz would be at 32 000 Hz, which 48 000 frames a
    // second cannot hold: it would come out as a false tone at 16 000 Hz.
    let high = organ_of().set(8, 8.0).at(0, tone_on(1, 4000.0));
    assert_eq!(peak(&organ_plays(high, 9600)), 0.0);
    let lower = organ_of().set(8, 8.0).at(0, tone_on(1, 2000.0));
    assert!(level_at(&organ_plays(lower, 9600)[4800..], 16_000.0) > 0.2);
}

#[test]
fn the_click_of_the_organ_is_a_moment_of_noise_as_a_key_goes_down() {
    let start = |click: f32| {
        let play = organ_of().set(EIGHT_FOOT, 8.0).set(organ::CLICK, click).at(4800, tone_on(1, 400.0));
        organ_plays(play, 14_400)
    };
    let (plain, clicked) = (start(0.0), start(1.0));
    // What the click adds: it is there in the first 4 ms and gone 20 ms later.
    let added: Vec<f32> = clicked.iter().zip(&plain).map(|(with, without)| with - without).collect();
    assert_eq!(peak(&added[..4800]), 0.0);
    assert!(peak(&added[4800..4992]) > 0.05, "{}", peak(&added[4800..4992]));
    assert_eq!(peak(&added[5760..]), 0.0);
    assert!(
        peak(&added[4800..4992]) > 1.5 * peak(&start(0.5).iter().zip(&plain).map(|(a, b)| a - b).collect::<Vec<_>>())
    );
}

/// An organ with only its percussion to be heard, dying away over a tenth of a second.
fn struck() -> Play<'static> {
    organ_of().set(organ::PERCUSSION, 1.0).set(organ::PERCUSSION_DECAY, 100.0)
}

#[test]
fn the_percussion_of_the_organ_is_a_tone_that_is_struck_and_dies_away() {
    let sound = organ_plays(struck().at(0, tone_on(1, 400.0)), 9600);
    // The second overtone: an octave above the note.
    assert!(level_at(&sound[..960], 800.0) > 0.2, "{}", level_at(&sound[..960], 800.0));
    assert!(level_at(&sound[..960], 800.0) > 10.0 * level_at(&sound[..960], 1200.0));
    assert!(peak(&sound[4800..]) < 0.001, "it is gone after its decay: {}", peak(&sound[4800..]));
    let third = organ_plays(struck().set(organ::PERCUSSION_PITCH, organ::THIRD).at(0, tone_on(1, 400.0)), 9600);
    assert!(level_at(&third[..960], 1200.0) > 10.0 * level_at(&third[..960], 800.0), "or an octave and a fifth");
    let long = organ_plays(struck().set(organ::PERCUSSION_DECAY, 2000.0).at(0, tone_on(1, 400.0)), 9600);
    assert!(peak(&long[4800..]) > 0.2);
}

#[test]
fn the_percussion_sounds_only_on_the_first_key_of_a_run() {
    let heard = |play: Play| peak(&organ_plays(play, 19_200)[9600..10_560]);
    // A second key while the first is held: no percussion.
    assert!(heard(struck().at(0, tone_on(1, 400.0)).at(9600, tone_on(2, 600.0))) < 0.001);
    // Once every key is let go, the next key is struck again.
    let again = struck().at(0, tone_on(1, 400.0)).at(4800, off(1)).at(9600, tone_on(2, 600.0));
    assert!(heard(again) > 0.2);
    // In a pattern a note ends as the next begins, at the same frame: that is a new run.
    let line = struck().at(0, tone_on(1, 400.0)).at(9600, off(1)).at(9600, tone_on(2, 600.0));
    assert!(heard(line) > 0.2);
    // And so is a chord that takes the place of another, one track after the other.
    let chords = struck().at(0, tone_on(1, 400.0)).at(0, tone_on(2, 500.0));
    let chords = chords.at(9600, off(1)).at(9600, tone_on(3, 600.0)).at(9600, off(2)).at(9600, tone_on(4, 700.0));
    let sound = organ_plays(chords, 19_200);
    let both = |hz: f32| level_at(&sound[9600..10_560], hz);
    assert!(both(1200.0) > 0.1 && both(1400.0) > 0.1, "both keys of the new chord are struck");
}

/// How much the level of a sound goes up and down: its loudest tenth of a second against
/// its quietest.
fn swell(sound: &[f32]) -> f32 {
    let levels: Vec<f32> = sound.chunks(4800).map(loudness).collect();
    levels.iter().copied().fold(0.0, f32::max) / levels.iter().copied().fold(f32::MAX, f32::min)
}

/// How many times in a second the level of one side of a sound comes round: from well
/// below its mean to well above it.
fn swells_a_second(sound: &[f32]) -> f32 {
    let levels: Vec<f32> = sound.chunks(480).map(loudness).collect();
    let mean = levels.iter().sum::<f32>() / levels.len() as f32;
    let (mut low, mut rises) = (false, 0);
    for level in levels {
        if level < 0.9 * mean {
            low = true;
        } else if level > 1.1 * mean && low {
            (low, rises) = (false, rises + 1);
        }
    }
    rises as f32 * 48_000.0 / sound.len() as f32
}

/// An organ that plays one high tone, of 6400 Hz, so that all but a little of it is in the
/// horn of the speaker.
fn high_tone(speaker: f32) -> Play<'static> {
    organ_of().set(8, 8.0).set(organ::SPEAKER, speaker).at(0, tone_on(1, 800.0))
}

#[test]
fn the_turning_speaker_makes_the_sound_come_and_go_slowly_or_fast() {
    // Ten seconds, measured once it is up to speed.
    let turning = |speed: f32| high_tone(speed).run(table::<Organ>(), 480_000);
    let (left, right) = turning(organ::OFF);
    assert!(swell(&left[48_000..]) < 1.01 && left == right, "off, the sound stays where it is");
    let (slow, _) = turning(organ::SLOW);
    assert!(swell(&slow[240_000..]) > 1.5, "{}", swell(&slow[240_000..]));
    assert!((swells_a_second(&slow[240_000..]) - 0.8).abs() < 0.11, "{}", swells_a_second(&slow[240_000..]));
    let (fast, other_side) = turning(organ::FAST);
    assert!((swells_a_second(&fast[240_000..]) - 6.7).abs() < 0.3, "{}", swells_a_second(&fast[240_000..]));
    // The two sides hear it a quarter turn apart: they are not the same.
    let apart: Vec<f32> = fast.iter().zip(&other_side).map(|(l, r)| l - r).collect();
    assert!(loudness(&apart[240_000..]) > 0.3 * loudness(&fast[240_000..]));
    // It is as loud on the whole as with the speaker off.
    let (on, off) = (loudness(&fast[240_000..]), loudness(&left[240_000..]));
    assert!((0.8..1.25).contains(&(on / off)), "{on} {off}");
}

#[test]
fn the_low_part_of_the_sound_turns_at_a_speed_of_its_own_and_takes_a_moment_to_speed_up() {
    // A low tone, of 100 Hz, is in the drum of the speaker, which turns a little slower than
    // the horn. It is heavy: from rest it takes some seconds to come up to speed.
    let low = organ_of().set(0, 8.0).set(organ::SPEAKER, organ::FAST).at(0, tone_on(1, 200.0));
    let (sound, _) = low.run(table::<Organ>(), 960_000);
    let (first, later) = (swells_a_second(&sound[..96_000]), swells_a_second(&sound[480_000..]));
    assert!((later - 5.7).abs() < 0.3, "{later}");
    assert!(first < 0.7 * later, "{first} then {later}");
}

#[test]
fn the_turning_speaker_bends_the_pitch_as_it_turns() {
    let (sound, _) = high_tone(organ::FAST).run(table::<Organ>(), 240_000);
    // The turns of the wave in each 10 ms: 64 where the pitch is true.
    let turns: Vec<usize> = sound[192_000..].chunks(480).map(cycles).collect();
    let (fewest, most) = (turns.iter().min().unwrap(), turns.iter().max().unwrap());
    assert!(fewest < most && (63..=65).contains(fewest) && (63..=65).contains(most), "{fewest} {most}");
    let steady = organ_plays(high_tone(organ::OFF), 48_000);
    assert!(steady[24_000..].chunks(480).all(|chunk| cycles(chunk) == 64));
}

#[test]
fn a_note_of_the_organ_has_a_volume_and_a_place_and_can_be_cut() {
    let organ = || organ_of().set(EIGHT_FOOT, 8.0).at(0, tone_on(1, 400.0));
    let level = |play: Play| level_at(&organ_plays(play, 14_400)[4800..], 400.0);
    assert!((level(organ().at(2400, event(NOTE_VOLUME, 1, 60, 0.5))) - 0.125).abs() < 0.005);
    assert!((level(organ().set(organ::VOLUME, -20.0)) - 0.025).abs() < 0.001);
    let (left, right) = organ().at(0, event(NOTE_PAN, 1, 60, -1.0)).run(table::<Organ>(), 14_400);
    assert!(peak(&left[4800..]) > 0.2 && peak(&right[4800..]) < 0.001);
    // The speaker is one box for every note. While it turns, it is heard where its notes are:
    // at the left, half way to the left, or in the middle as it always was.
    let turning = |pan: f32| {
        let note = organ().set(organ::SPEAKER, organ::SLOW).at(0, event(NOTE_PAN, 1, 60, pan));
        let (left, right) = note.run(table::<Organ>(), 96_000);
        (loudness(&left[48_000..]), loudness(&right[48_000..]))
    };
    let ((left, right), (to_the_left, less), middle) = (turning(-1.0), turning(-0.5), turning(0.0));
    assert!(left > 0.05 && right < 0.001, "{left} {right}");
    assert!(
        (to_the_left / middle.0 - 1.0).abs() < 0.001 && (less / middle.1 - 0.5).abs() < 0.001,
        "{to_the_left} {less} {middle:?}"
    );
    let cut = organ_plays(organ().at(4800, event(NOTE_CUT, 1, 60, 0.0)), 9600);
    assert!(peak(&cut[5760..]) < 0.001);
    let stopped = organ_plays(organ().at(4800, event(ALL_NOTES_OFF, 0, 0, 0.0)), 14_400);
    assert_eq!(peak(&stopped[9600..]), 0.0);
}

// ---- The chip synth

/// A chip synth at full volume that holds a note at full level and stops at once.
fn chip_of() -> Play<'static> {
    let held = Play::new(table::<Chip>()).set(chip::VOLUME, 0.0).set(chip::SUSTAIN, 1.0);
    held.set(chip::ATTACK, 0.1).set(chip::RELEASE, 1.0)
}

fn chip_plays(play: Play, frames: usize) -> Vec<f32> {
    play.run(table::<Chip>(), frames).0
}

/// A note of `hz` that goes down at frame 0. It is not a real key: its pitch is what is asked for.
fn tone_on(note: u32, hz: f64) -> Event {
    Event { pitch: hz, ..event(NOTE_ON, note, 60, 1.0) }
}

#[test]
fn the_pulse_of_the_chip_synth_is_up_for_its_width_of_each_turn() {
    // Rough, so that it is only ever up or down.
    let pulse = |width: f32| {
        let play = chip_of().set(chip::ROUGH, chip::ROUGHLY).set(chip::WIDTH, width).at(0, tone_on(1, 440.0));
        chip_plays(play, 48_000)
    };
    let up = |sound: &[f32]| sound[4800..].iter().filter(|x| **x > 0.0).count() as f32 / 43_200.0;
    assert!((up(&pulse(0.5)) - 0.5).abs() < 0.01, "{}", up(&pulse(0.5)));
    assert!((up(&pulse(0.25)) - 0.25).abs() < 0.01, "{}", up(&pulse(0.25)));
    assert!((up(&pulse(0.125)) - 0.125).abs() < 0.01, "{}", up(&pulse(0.125)));
    // A square wave has no second overtone, and a narrow pulse has.
    let second = |sound: &[f32]| level_at(&sound[4800..], 880.0) / level_at(&sound[4800..], 440.0);
    assert!(second(&pulse(0.5)) < 0.02 && second(&pulse(0.25)) > 0.5);
    // Whatever its width, it is as much above the middle as below it.
    let mean = pulse(0.125)[4800..].iter().sum::<f32>() / 43_200.0;
    assert!(mean.abs() < 0.01, "{mean}");
}

#[test]
fn the_width_of_the_pulse_is_swept_as_a_note_plays() {
    let swept = chip_of().set(chip::ROUGH, chip::ROUGHLY).set(chip::WIDTH, 0.5);
    let play = swept.set(chip::SWEEP, -0.4).set(chip::SWEEP_TIME, 500.0).at(0, tone_on(1, 480.0));
    let sound = chip_plays(play, 48_000);
    let up = |from: usize| sound[from..from + 2400].iter().filter(|x| **x > 0.0).count() as f32 / 2400.0;
    // From 50 to 10 in half a second, and then it stays there.
    assert!((up(0) - 0.48).abs() < 0.02, "{}", up(0));
    assert!((up(10_800) - 0.30).abs() < 0.02, "{}", up(10_800));
    assert!((up(24_000) - 0.10).abs() < 0.02 && (up(43_200) - 0.10).abs() < 0.02, "{} {}", up(24_000), up(43_200));
}

#[test]
fn the_triangle_is_smooth_until_it_is_rough_and_then_it_has_sixteen_steps() {
    let triangle = |rough: f32| {
        let play = chip_of().set(chip::WAVE, chip::TRIANGLE).set(chip::ROUGH, rough).at(0, tone_on(1, 120.0));
        chip_plays(play, 9600)
    };
    let levels = |sound: &[f32]| {
        let mut levels: Vec<i32> = sound[4800..].iter().map(|x| (x * 1000.0).round() as i32).collect();
        levels.sort();
        levels.dedup();
        levels.len()
    };
    assert_eq!(levels(&triangle(chip::ROUGHLY)), 16);
    assert!(levels(&triangle(chip::SMOOTH)) > 150, "{}", levels(&triangle(chip::SMOOTH)));
    for sound in [triangle(chip::SMOOTH), triangle(chip::ROUGHLY)] {
        assert!((peak(&sound[4800..]) - 1.0).abs() < 0.01 && cycles(&sound[4800..]) == 12);
    }
}

#[test]
fn the_noise_of_the_chip_synth_is_finer_for_a_higher_note() {
    let hiss = |hz: f64| chip_plays(chip_of().set(chip::WAVE, chip::NOISE).at(0, tone_on(1, hz)), 24_000);
    let (low, high) = (hiss(55.0), hiss(880.0));
    assert!(low[48..].iter().all(|x| x.abs() == 1.0), "it is only ever up or down");
    // How often it changes sides in half a second: about half of its 32 values in a turn do.
    let changes = |sound: &[f32]| sound.windows(2).filter(|pair| pair[0] != pair[1]).count();
    assert!((300..600).contains(&changes(&low)), "{}", changes(&low));
    assert!(changes(&high) > 10 * changes(&low), "{} {}", changes(&high), changes(&low));
    assert_eq!(hiss(55.0), low, "every note starts its noise from the same place");
}

#[test]
fn notes_held_together_on_the_chip_synth_take_turns_at_the_speed_of_the_arpeggio() {
    // Three notes at 50 turns a second: 960 frames each, the lowest first.
    let chord = chip_of().at(0, tone_on(3, 800.0)).at(0, tone_on(1, 400.0)).at(0, tone_on(2, 600.0));
    let sound = chip_plays(chord, 9600);
    let heard = |turn: usize, hz: f32| level_at(&sound[turn * 960 + 120..(turn + 1) * 960], hz);
    for (turn, hz) in [400.0, 600.0, 800.0, 400.0, 600.0, 800.0].into_iter().enumerate() {
        let others: f32 = [400.0, 600.0, 800.0].into_iter().filter(|other| *other != hz).map(|o| heard(turn, o)).sum();
        assert!(heard(turn, hz) > 1.0 && others < 0.3, "turn {turn} is {hz} Hz: {} {others}", heard(turn, hz));
    }
    // At 25 turns a second each note has twice as long.
    let slow = chip_of().set(chip::ARPEGGIO, 25.0).at(0, tone_on(1, 400.0)).at(0, tone_on(2, 600.0));
    let sound = chip_plays(slow, 9600);
    assert!(level_at(&sound[1080..1920], 400.0) > 1.0 && level_at(&sound[2040..3840], 600.0) > 1.0);
}

#[test]
fn a_key_that_is_let_go_leaves_the_turns_and_the_last_notes_ring_on_together() {
    let chord = chip_of().set(chip::RELEASE, 2000.0).at(0, tone_on(1, 400.0)).at(0, tone_on(2, 600.0));
    // The higher key is let go after a fifth of a second: only the lower is left.
    let sound = chip_plays(chord.at(9600, off(2)).at(19_200, off(1)), 28_800);
    assert!(level_at(&sound[9600..19_200], 600.0) < 0.05 && level_at(&sound[9600..19_200], 400.0) > 1.0);
    assert!(loudness(&sound[24_000..]) > 0.3, "the last key rings on for its release");

    // Let go together, both go on taking turns while they die away.
    let chord = chip_of().set(chip::RELEASE, 2000.0).at(0, tone_on(1, 400.0)).at(0, tone_on(2, 600.0));
    let sound = chip_plays(chord.at(9600, off(1)).at(9600, off(2)), 19_200);
    assert!(level_at(&sound[9600..], 400.0) > 0.1 && level_at(&sound[9600..], 600.0) > 0.1);
    // And a new note does not take turns with them.
    let chord = chip_of().set(chip::RELEASE, 2000.0).at(0, tone_on(1, 400.0)).at(9600, off(1));
    let sound = chip_plays(chord.at(9600, tone_on(2, 600.0)), 19_200);
    assert!(level_at(&sound[9600..], 400.0) < 0.05 && level_at(&sound[9600..], 600.0) > 1.0);
}

#[test]
fn a_note_of_the_chip_synth_can_start_away_from_its_pitch_and_slide_to_it() {
    // An octave up, coming down in a fifth of a second: a laser.
    let laser = chip_of().set(chip::BEND, 12.0).set(chip::BEND_TIME, 200.0).at(0, tone_on(1, 480.0));
    let sound = chip_plays(laser, 19_200);
    let [start, middle, end] = [0, 4320, 14_400].map(|from| cycles(&sound[from..from + 960]));
    assert_eq!(end, 10, "480 Hz once it has landed: 10 turns in 20 ms");
    assert!(start >= 18 && start > middle && middle > end, "{start} {middle} {end}");
    // And from below.
    let up = chip_of().set(chip::BEND, -12.0).set(chip::BEND_TIME, 200.0).at(0, tone_on(1, 480.0));
    assert!(cycles(&chip_plays(up, 960)) <= 6);
}

#[test]
fn the_vibrato_of_the_chip_synth_wavers_the_pitch_at_its_speed() {
    let wavering = chip_of().set(chip::VIBRATO, 1.0).set(chip::VIBRATO_SPEED, 5.0).at(0, tone_on(1, 1000.0));
    let sound = chip_plays(wavering, 48_000);
    // A turn of the vibrato is 9600 frames: a quarter of the way in the pitch is at its
    // highest, a semitone up, and three quarters in at its lowest.
    let turns = |middle: usize| cycles(&sound[middle - 480..middle + 480]);
    let (high, low) = (turns(2400), turns(7200));
    assert!((20..=22).contains(&high) && (18..=19).contains(&low), "{high} {low}");
    assert_eq!((turns(2400 + 9600), turns(7200 + 9600)), (high, low), "and round again");
    let steady = chip_plays(chip_of().at(0, tone_on(1, 1000.0)), 48_000);
    assert_eq!(cycles(&steady[1920..2880]), 20);
}

#[test]
fn the_envelope_of_the_chip_synth_shapes_each_note() {
    let shaped = chip_of().set(chip::ATTACK, 100.0).set(chip::DECAY, 100.0).set(chip::SUSTAIN, 0.5);
    let sound = chip_plays(shaped.set(chip::RELEASE, 200.0).at(0, tone_on(1, 480.0)).at(28_800, off(1)), 48_000);
    let at = |from: usize| peak(&sound[from..from + 480]);
    assert!(at(960) < 0.4, "coming in: {}", at(960));
    assert!(at(4800) > 0.9, "at the top after its attack: {}", at(4800));
    assert!((at(24_000) - 0.5).abs() < 0.03, "held at its sustain: {}", at(24_000));
    assert!(at(31_200) < 0.3 && at(31_200) > 0.02, "dying away: {}", at(31_200));
    assert_eq!(at(47_000), 0.0, "and then silent");
}

#[test]
fn rough_moves_the_volume_in_sixteen_steps_and_rounds_no_edge() {
    let fading = |rough: f32| {
        let chip = chip_of().set(chip::ROUGH, rough).set(chip::DECAY, 1000.0).set(chip::SUSTAIN, 0.0);
        chip_plays(chip.at(0, tone_on(1, 480.0)), 96_000)
    };
    // The level of each turn of the wave as it dies away, to the nearest thousandth.
    let levels = |sound: &[f32]| {
        let mut levels: Vec<i32> = sound.chunks(100).map(|turn| (peak(turn) * 1000.0).round() as i32).collect();
        levels.dedup();
        levels
    };
    let rough = levels(&fading(chip::ROUGHLY));
    let steps: Vec<i32> = (0..16).rev().map(|step| (step as f32 / 15.0 * 1000.0).round() as i32).collect();
    assert_eq!(rough, steps, "fifteen fifteenths down to nothing");
    assert!(levels(&fading(chip::SMOOTH)).len() > 200);

    // A rough pulse jumps from one side to the other in one frame. A smooth one does not.
    let jump = |rough: f32| {
        let sound = chip_plays(chip_of().set(chip::ROUGH, rough).at(0, tone_on(1, 2000.0)), 4800);
        sound[2400..].windows(2).map(|pair| (pair[1] - pair[0]).abs()).fold(0.0, f32::max)
    };
    assert_eq!(jump(chip::ROUGHLY), 2.0);
    assert!(jump(chip::SMOOTH) < 1.9, "{}", jump(chip::SMOOTH));
}

#[test]
fn a_note_of_the_chip_synth_has_a_volume_and_a_place_and_can_be_cut() {
    let level = |play: Play| peak(&chip_plays(play.at(0, tone_on(1, 480.0)), 9600)[4800..]);
    assert!((level(chip_of().at(2400, event(NOTE_VOLUME, 1, 60, 0.5))) - 0.5).abs() < 0.02);
    assert!((level(chip_of().set(chip::VOLUME, -20.0)) - 0.1).abs() < 0.01);

    let panned = chip_of().at(0, tone_on(1, 480.0)).at(0, event(NOTE_PAN, 1, 60, 1.0));
    let (left, right) = panned.run(table::<Chip>(), 9600);
    assert!(peak(&right[4800..]) > 0.9 && peak(&left[4800..]) < 0.001);

    let cut = chip_of().set(chip::RELEASE, 5000.0).at(0, tone_on(1, 480.0)).at(4800, event(NOTE_CUT, 1, 60, 0.0));
    let sound = chip_plays(cut, 9600);
    assert!(peak(&sound[4320..4800]) > 0.9 && peak(&sound[5280..]) == 0.0);
    let stopped = chip_of().set(chip::RELEASE, 50.0).at(0, tone_on(1, 480.0)).at(4800, event(ALL_NOTES_OFF, 0, 0, 0.0));
    assert_eq!(peak(&chip_plays(stopped, 24_000)[19_200..]), 0.0);
}

// ---- The noise source

/// A noise source at full volume that comes in and goes out at once.
fn hiss_of() -> Play<'static> {
    Play::new(table::<Noise>()).set(noise::VOLUME, 0.0).set(noise::ATTACK, 0.1).set(noise::RELEASE, 1.0)
}

fn noise_from(play: Play, frames: usize) -> Vec<f32> {
    play.run(table::<Noise>(), frames).0
}

/// How strong a sound is between two frequencies, for each Hz: the mean over forty
/// frequencies spread evenly through the octaves between them.
fn power_between(sound: &[f32], from: f32, to: f32) -> f32 {
    let at = |n: usize| from * (to / from).powf(n as f32 / 39.0);
    (0..40).map(|n| level_at(sound, at(n)).powi(2)).sum::<f32>() / 40.0
}

/// How many times stronger a sound is around 300 Hz than around 4800 Hz, four octaves up.
fn darkness(sound: &[f32]) -> f32 {
    power_between(sound, 200.0, 400.0) / power_between(sound, 3200.0, 6400.0)
}

#[test]
fn the_noise_source_sounds_while_a_note_is_held_and_every_note_is_the_same() {
    let held = |key: i32| noise_from(hiss_of().at(4800, on(key)).at(28_800, off(key)), 48_000);
    let sound = held(60);
    assert_eq!(peak(&sound[..4800]), 0.0, "nothing before the key goes down");
    assert!(loudness(&sound[9600..28_800]) > 0.3, "{}", loudness(&sound[9600..28_800]));
    assert!(peak(&sound[33_600..]) < 0.001, "and nothing once it is let go");
    assert_eq!(held(72), sound, "noise has no pitch");
}

#[test]
fn the_noise_comes_in_over_its_attack_and_dies_away_over_its_release() {
    let slow = hiss_of().set(noise::ATTACK, 500.0).set(noise::RELEASE, 500.0);
    let sound = noise_from(slow.at(0, on(60)).at(48_000, off(60)), 96_000);
    let (early, full) = (loudness(&sound[..4800]), loudness(&sound[38_400..48_000]));
    assert!(early < 0.5 * full, "a tenth of a second in it is still coming in: {early} {full}");
    let (dying, gone) = (loudness(&sound[52_800..57_600]), loudness(&sound[91_200..]));
    assert!(dying > 0.2 * full && gone < 0.01 * full, "{dying} {gone} {full}");
}

#[test]
fn set_to_sound_all_the_time_the_noise_needs_no_note() {
    let sound = noise_from(hiss_of().set(noise::SOUNDS, noise::ALWAYS), 24_000);
    assert!(loudness(&sound[..2400]) > 0.3 && loudness(&sound[21_600..]) > 0.3);
    // Letting go of a key does not stop it.
    let played = hiss_of().set(noise::SOUNDS, noise::ALWAYS).at(0, on(60)).at(4800, off(60));
    assert!(loudness(&noise_from(played, 24_000)[19_200..]) > 0.3);
}

#[test]
fn white_noise_is_as_strong_at_every_pitch_and_pink_noise_in_every_octave() {
    let of_kind = |kind: f32| noise_from(hiss_of().set(noise::KIND, kind).at(0, on(60)), 96_000);
    let (white, pink) = (darkness(&of_kind(noise::WHITE)), darkness(&of_kind(noise::PINK)));
    assert!((0.5..2.0).contains(&white), "{white}");
    // Four octaves up there are sixteen times as many pitches to share the same strength.
    assert!((8.0..32.0).contains(&pink), "{pink}");
    let (white, pink) = (loudness(&of_kind(noise::WHITE)), loudness(&of_kind(noise::PINK)));
    assert!((0.5..2.0).contains(&(pink / white)), "pink is about as loud as white: {pink} {white}");
}

#[test]
fn crackle_is_single_clicks_and_its_density_goes_from_a_few_to_a_steady_hiss() {
    let crackle = |density: f32| {
        let play = hiss_of().set(noise::KIND, noise::CRACKLE).set(noise::DENSITY, density).at(0, on(60));
        noise_from(play, 96_000)
    };
    // The frames that have something in them, out of two seconds.
    let busy = |sound: &[f32]| sound.iter().filter(|x| x.abs() > 0.01).count();
    let (few, more, hiss) = (crackle(0.0), crackle(0.5), crackle(1.0));
    assert!(peak(&few) > 0.05 && busy(&few) < 200, "a few clicks: {} frames", busy(&few));
    assert!(busy(&more) > 10 * busy(&few) && busy(&more) < 48_000, "{}", busy(&more));
    assert!(busy(&hiss) > 90_000, "every frame: {}", busy(&hiss));
    assert_eq!(hiss, noise_from(hiss_of().at(0, on(60)), 96_000), "which is white noise");
}

#[test]
fn the_filter_of_the_noise_source_lets_through_what_is_below_around_or_above_its_cutoff() {
    let through = |filter: f32, cutoff: f32| {
        let play = hiss_of().set(noise::FILTER, filter).set(noise::CUTOFF, cutoff).at(0, on(60));
        darkness(&noise_from(play, 96_000))
    };
    assert!(through(0.0, 600.0) > 50.0, "low pass: {}", through(0.0, 600.0));
    assert!(through(2.0, 2400.0) < 0.02, "high pass: {}", through(2.0, 2400.0));
    // A band around 300 Hz that rings: the highs are far below it.
    let band = hiss_of().set(noise::FILTER, 1.0).set(noise::CUTOFF, 300.0).set(noise::RESONANCE, 0.8);
    assert!(darkness(&noise_from(band.at(0, on(60)), 96_000)) > 100.0);
}

#[test]
fn a_note_of_the_noise_source_has_a_volume_and_a_place_and_a_cut_stops_it_at_once() {
    let level = |play: Play| loudness(&noise_from(play.at(0, on(60)), 24_000)[4800..]);
    let half = level(hiss_of().at(2400, event(NOTE_VOLUME, 60, 60, 0.5))) / level(hiss_of());
    assert!((half - 0.5).abs() < 0.05, "{half}");
    let down = level(hiss_of().set(noise::VOLUME, -20.0)) / level(hiss_of());
    assert!((down - 0.1).abs() < 0.01, "{down}");

    let (left, right) = hiss_of().at(0, on(60)).at(0, event(NOTE_PAN, 60, 60, -1.0)).run(table::<Noise>(), 24_000);
    assert!(peak(&left[4800..]) > 0.3 && peak(&right[4800..]) < 0.001);

    // With a long release, a cut is still over in a moment.
    let cut = hiss_of().set(noise::RELEASE, 5000.0).at(0, on(60)).at(4800, event(NOTE_CUT, 60, 60, 0.0));
    assert!(peak(&noise_from(cut, 9600)[6000..]) < 0.001);
}

// ---- Modulators, second set: the envelope

/// An envelope with an attack of 10 ms, a decay of 100 ms to a half, and a release of 100 ms.
fn shape() -> Play<'static> {
    let play = Play::new(table::<Envelope>()).set(envelope::ATTACK, 10.0).set(envelope::DECAY, 100.0);
    play.set(envelope::SUSTAIN, 0.5).set(envelope::RELEASE, 100.0)
}

#[test]
fn an_envelope_rises_when_a_note_starts_falls_to_its_sustain_and_dies_away_when_the_note_is_let_go() {
    let play = shape().at(4800, on(60)).at(24_000, off(60));
    let (out, _) = play.run(table::<Envelope>(), 48_000);
    assert_eq!(peak(&out[..4800]), 0.0, "nothing until a note");
    assert!((out[4800 + 480] - 1.0).abs() < 0.01, "at the top after the attack: {}", out[4800 + 480]);
    assert!((out[23_999] - 0.5).abs() < 0.01, "at the sustain level while the note is held");
    assert!(out[24_000 + 4800] < 0.01 && out[47_999] == 0.0, "gone a release time after the note is let go");
    assert!(out.iter().all(|x| (0.0..=1.0).contains(x)));
}

#[test]
fn an_envelope_stays_up_until_the_last_of_several_notes_is_let_go_and_each_new_note_starts_it_again() {
    let play = shape().at(0, on(60)).at(12_000, on(64)).at(24_000, off(60)).at(36_000, off(64));
    let (out, _) = play.run(table::<Envelope>(), 48_000);
    assert!((out[11_999] - 0.5).abs() < 0.01);
    assert!(peak(&out[12_000..13_000]) > 0.99, "the second note takes it to the top again");
    assert!((out[35_999] - 0.5).abs() < 0.01, "one note is still held");
    assert!(out[36_000 + 9600] < 0.01, "and it dies away when that one is let go");
}

#[test]
fn the_depth_of_an_envelope_sets_how_far_it_goes_and_letting_every_note_go_ends_it() {
    let every_note_off = event(ALL_NOTES_OFF, 0, 0, 0.0);
    let play = shape().set(envelope::DEPTH, 0.25).at(0, on(60)).at(0, on(64)).at(24_000, every_note_off);
    let (out, _) = play.run(table::<Envelope>(), 48_000);
    assert!((peak(&out) - 0.25).abs() < 0.005);
    assert!(out[24_000 + 9600] < 0.003);
}

#[test]
fn an_envelope_set_to_inverse_goes_down_with_each_note_to_duck_what_it_moves() {
    let notes = |play: Play<'static>| play.at(4800, on(60)).at(24_000, off(60)).run(table::<Envelope>(), 48_000).0;
    let (up, down) = (notes(shape()), notes(shape().set(envelope::INVERSE, 1.0)));
    assert!(down.iter().all(|x| (-1.0..=0.0).contains(x)) && down[4800 + 480] < -0.99);
    assert!(up.iter().zip(&down).all(|(up, down)| *up == -*down), "the same shape, upside down");
}

/// The same envelope with a fixed release: each note is let go so many ms after it starts.
fn let_go_after(ms: f32) -> Play<'static> {
    shape().set(envelope::FIXED_RELEASE, 1.0).set(envelope::RELEASE_AFTER, ms)
}

#[test]
fn an_envelope_with_a_fixed_release_dies_away_a_set_time_after_a_note_starts_however_long_it_is_held() {
    // A note that is held for half a second, and let go by the clock after 50 ms.
    let (long, _) = let_go_after(50.0).at(4800, on(60)).at(28_800, off(60)).run(table::<Envelope>(), 48_000);
    assert!((long[4800 + 480] - 1.0).abs() < 0.01, "it rises as it does without: {}", long[4800 + 480]);
    let let_go = 4800 + 2400;
    assert!(long[let_go - 1] > 0.5, "on its way down to the sustain level when the 50 ms are over");
    assert!(long[let_go + 4800] < 0.01, "and gone a release time later, with the note still held");

    // A note that is let go at once has the same shape: the end of the note is not what ends it.
    let (short, _) = let_go_after(50.0).at(4800, on(60)).at(4900, off(60)).run(table::<Envelope>(), 48_000);
    assert!(short == long);

    // With the switch off the knob does nothing: the shape stays up until the note is let go.
    let off_and_set = shape().set(envelope::RELEASE_AFTER, 50.0).at(4800, on(60)).at(28_800, off(60));
    let (held, _) = off_and_set.run(table::<Envelope>(), 48_000);
    assert!((held[28_799] - 0.5).abs() < 0.01 && held[28_800 + 4800] < 0.01);
}

#[test]
fn the_clock_of_a_fixed_release_starts_again_with_each_note_and_a_stop_of_all_notes_does_not_wait_for_it() {
    // Two notes a quarter of a second apart. Neither is ever let go.
    let (out, _) = let_go_after(50.0).at(0, on(60)).at(12_000, on(64)).run(table::<Envelope>(), 24_000);
    assert!(out[11_999] < 0.01, "the first note has died away before the second starts");
    assert!(peak(&out[12_000..13_000]) > 0.99 && out[12_000 + 2400 + 4800] < 0.01, "the second does the same");

    // 5 ms is half of the attack: the shape gets half of the way up. At 0 ms it does not start.
    let top = |ms: f32| peak(&let_go_after(ms).at(0, on(60)).run(table::<Envelope>(), 24_000).0);
    assert!((top(5.0) - 0.5).abs() < 0.01, "{}", top(5.0));
    assert_eq!(top(0.0), 0.0);

    // A stop of all notes ends a note that the clock still holds.
    let stopped = let_go_after(1000.0).at(0, on(60)).at(4800, event(ALL_NOTES_OFF, 0, 0, 0.0));
    let (out, _) = stopped.run(table::<Envelope>(), 24_000);
    assert!((out[4799] - 0.5).abs() < 0.02 && out[4800 + 9600] < 0.003);
}

// ---- Modulators, second set: the step sequencer

/// A step sequencer of four steps of a tenth of a second each: 0.5, -0.5, 1 and 0.
fn four_steps() -> Play<'static> {
    let play = Play::new(table::<Steps>()).set(steps::STEP, 100.0).set(steps::STEPS, 4.0);
    [0.5, -0.5, 1.0, 0.0].iter().enumerate().fold(play, |play, (n, value)| play.set(steps::FIRST + n, *value))
}

#[test]
fn a_step_sequencer_puts_out_each_of_its_values_in_turn_and_goes_round() {
    let (out, _) = four_steps().run(table::<Steps>(), 48_000);
    // The middle of each step of 4800 frames.
    let heard: Vec<f32> = (0..6).map(|n| out[n * 4800 + 2400]).collect();
    assert_eq!(heard, [0.5, -0.5, 1.0, 0.0, 0.5, -0.5]);
    // With one more step, it goes on to the fifth value.
    let longer = four_steps().set(steps::FIRST + 4, -1.0).set(steps::STEPS, 5.0);
    assert_eq!(longer.run(table::<Steps>(), 48_000).0[4 * 4800 + 2400], -1.0);
}

#[test]
fn smooth_makes_a_step_sequencer_glide_to_each_value_over_a_part_of_the_step() {
    let (out, _) = four_steps().set(steps::SMOOTH, 0.5).run(table::<Steps>(), 48_000);
    // From 0.5 to -0.5 over the first half of the second step.
    assert!(out[4800 + 1200].abs() < 0.01, "half way through the glide: {}", out[6000]);
    assert!((out[4800 + 3600] + 0.5).abs() < 1e-6, "and then it stays");
}

#[test]
fn the_depth_of_a_step_sequencer_scales_its_values() {
    let (out, _) = four_steps().set(steps::DEPTH, 0.5).run(table::<Steps>(), 4800);
    assert_eq!(out[2400], 0.25);
}

#[test]
fn a_step_sequencer_is_on_the_same_step_whenever_the_song_is_at_the_same_place() {
    // At 120 a beat is half a second, which is five steps. Beat 1.5 is half way through the
    // eighth step: the fourth value, with the first to come.
    let with_the_song = a_second_from(table::<Steps>(), four_steps(), 1.5);
    assert_eq!((with_the_song[0], with_the_song[4800]), (0.0, 0.5));
    // Free of the song, it runs on from where it was.
    let free = a_second_from(table::<Steps>(), four_steps().set(steps::PHASE, steps::FREE as f32), 1.5);
    assert_eq!((free[0], free[4800 + 2400]), (0.5, -0.5));
}

// ---- Modulators, second set: the drawn curve and MIDI CC

#[test]
fn a_drawn_curve_puts_out_its_value_and_glides_to_a_new_one_over_its_smooth_time() {
    let play = Play::new(table::<Curve>()).set(curve::VALUE, -0.5).set(curve::SMOOTH, 10.0);
    let (out, _) = play.turn(24_000, curve::VALUE, 1.0).run(table::<Curve>(), 48_000);
    assert!((out[23_999] + 0.5).abs() < 1e-3);
    assert!(out[24_000 + 100] < 0.5, "it does not jump");
    assert!((out[24_000 + 960] - 1.0).abs() < 0.02, "it is there soon after its smooth time");
}

#[test]
fn a_midi_cc_module_puts_out_where_its_value_is_and_takes_out_the_steps_of_the_device() {
    let play = Play::new(table::<MidiCc>()).set(midi_cc::SMOOTH, 20.0).turn(4800, midi_cc::VALUE, 1.0);
    let (out, _) = play.run(table::<MidiCc>(), 48_000);
    assert_eq!(peak(&out[..4800]), 0.0);
    assert!((out[47_999] - 1.0).abs() < 1e-3);
    let biggest_step = out.windows(2).map(|pair| (pair[1] - pair[0]).abs()).fold(0.0, f32::max);
    assert!(biggest_step < 0.01, "{biggest_step}");
}

// ---- Modulators, second set: maths and note to value

#[test]
fn maths_adds_or_multiplies_its_two_values_or_puts_out_the_smallest_or_the_largest() {
    let out = |does: f32, a: f32, b: f32| {
        let play = Play::new(table::<Maths>()).set(maths::A, a).set(maths::B, b).set(maths::DOES, does);
        play.run(table::<Maths>(), 64).0[0]
    };
    assert_eq!(out(maths::ADD, 0.25, 0.5), 0.75);
    assert_eq!(out(maths::ADD, 0.75, 0.5), 1.0, "what they add up to stops at the top");
    assert_eq!(out(maths::ADD, -0.75, -0.5), -1.0, "and at the bottom");
    assert_eq!(out(maths::MULTIPLY, 0.5, -0.5), -0.25);
    assert_eq!(out(maths::SMALLEST, 0.5, -0.5), -0.5);
    assert_eq!(out(maths::LARGEST, 0.5, -0.5), 0.5);
}

#[test]
fn note_to_value_puts_out_how_high_the_last_note_is_between_its_low_note_and_its_high_note() {
    let play = Play::new(table::<NoteValue>()).set(note_value::LOW, 48.0).set(note_value::HIGH, 72.0);
    let play = play.at(0, on(60)).at(12_000, off(60)).at(24_000, on(72)).at(30_000, on(36)).at(36_000, on(100));
    let (out, _) = play.run(table::<NoteValue>(), 48_000);
    assert!((out[11_999] - 0.5).abs() < 1e-3, "middle C is half way from 48 to 72");
    assert!((out[23_999] - 0.5).abs() < 1e-3, "it stays there when the note ends");
    assert!((out[29_999] - 1.0).abs() < 1e-3);
    assert!(out[35_999].abs() < 1e-3, "a note below the low note is at the bottom");
    assert!((out[47_999] - 1.0).abs() < 1e-3, "and one above the high note is at the top");
}

#[test]
fn note_to_value_can_read_how_hard_a_note_is_played_and_glide_to_it() {
    let play = Play::new(table::<NoteValue>()).set(note_value::READS, note_value::VELOCITY);
    let play = play.set(note_value::GLIDE, 100.0).at(0, on(60)).at(24_000, event(NOTE_ON, 1, 60, 0.25));
    let (out, _) = play.run(table::<NoteValue>(), 48_000);
    assert!((out[23_999] - 1.0).abs() < 1e-3, "a note at full is at the top");
    assert!(out[24_000 + 480] > 0.5, "it takes its glide time to get to the next");
    assert!((out[47_999] - 0.25).abs() < 1e-3);
}

// ---- The chord generator

#[test]
fn a_chord_generator_sends_the_notes_of_a_chord_for_each_note_it_is_played() {
    let play = Play::new(table::<Chord>()).at(100, on(60));
    let (left, _) = play.run(table::<Chord>(), 4800);
    assert_eq!(peak(&left), 0.0, "it makes no sound");
    let sent = play.sent.borrow().clone();
    let keys: Vec<(usize, i32)> = sent.iter().map(|(frame, e)| (*frame, e.step)).collect();
    assert_eq!(keys, [(100, 60), (100, 64), (100, 67)], "a major chord on middle C, on the frame of the note");
    assert!(sent.iter().all(|(_, e)| e.kind == NOTE_ON && e.velocity == 1.0));
    // Each has the pitch of its key, and a number of its own.
    assert!((sent[1].1.pitch - 329.63).abs() < 0.01 && (sent[2].1.pitch - 392.0).abs() < 0.01);
    assert!(sent[0].1.note != sent[1].1.note && sent[1].1.note != sent[2].1.note);
}

#[test]
fn letting_a_note_go_lets_go_of_its_chord_and_of_no_other() {
    let cut = event(NOTE_CUT, 65, 65, 0.0);
    let play = Play::new(table::<Chord>()).at(0, on(60)).at(0, on(65)).at(1000, off(60)).at(2000, cut);
    play.run(table::<Chord>(), 4800);
    let sent = play.sent.borrow().clone();
    let started = |key: i32| sent.iter().find(|(_, e)| e.kind == NOTE_ON && e.step == key).unwrap().1.note;
    let ended: Vec<(usize, u32, u32)> =
        sent.iter().filter(|(_, e)| e.kind != NOTE_ON).map(|(frame, e)| (*frame, e.kind, e.note)).collect();
    let chord_of_c = [60, 64, 67].map(|key| (1000, NOTE_OFF, started(key)));
    let chord_of_f = [65, 69, 72].map(|key| (2000, NOTE_CUT, started(key)));
    assert_eq!(ended, [chord_of_c, chord_of_f].concat());
}

#[test]
fn the_chord_switch_sets_which_chord_and_the_inversion_which_of_its_notes_is_the_lowest() {
    let keys = |chord: f32, inversion: f32| -> Vec<i32> {
        let play = Play::new(table::<Chord>()).set(chord::CHORD, chord).set(chord::INVERSION, inversion);
        let play = play.at(0, on(60));
        play.run(table::<Chord>(), 64);
        let mut keys: Vec<i32> = play.sent.borrow().iter().map(|(_, e)| e.step).collect();
        keys.sort();
        keys
    };
    assert_eq!(keys(chord::MINOR, 0.0), [60, 63, 67]);
    assert_eq!(keys(chord::SEVENTH, 0.0), [60, 64, 67, 70]);
    assert_eq!(keys(chord::FIFTH, 0.0), [60, 67]);
    assert_eq!(keys(chord::MAJOR, 1.0), [64, 67, 72], "the first inversion: the root goes up an octave");
    assert_eq!(keys(chord::MAJOR, 2.0), [67, 72, 76]);
    assert_eq!(keys(chord::SEVENTH, 3.0), [70, 72, 76, 79]);
    assert_eq!(keys(chord::FIFTH, 2.0), [60, 67], "a chord of two notes is back at its root");
}

#[test]
fn a_new_volume_of_a_held_note_goes_to_each_note_of_its_chord_and_all_notes_off_ends_them_all() {
    let (quieter, every_note_off) = (event(NOTE_VOLUME, 60, 60, 0.5), event(ALL_NOTES_OFF, 0, 0, 0.0));
    let play = Play::new(table::<Chord>()).at(0, on(60)).at(500, quieter).at(1000, every_note_off);
    play.run(table::<Chord>(), 4800);
    let sent = play.sent.borrow().clone();
    let numbers: Vec<u32> = sent[..3].iter().map(|(_, e)| e.note).collect();
    let of = |kind: u32| -> Vec<(usize, u32, f32)> {
        sent.iter().filter(|(_, e)| e.kind == kind).map(|(frame, e)| (*frame, e.note, e.velocity)).collect()
    };
    assert_eq!(of(NOTE_VOLUME), numbers.iter().map(|note| (500, *note, 0.5)).collect::<Vec<_>>());
    assert_eq!(of(NOTE_OFF), numbers.iter().map(|note| (1000, *note, 0.0)).collect::<Vec<_>>());
}

// ---- The parts of a full view

#[test]
fn the_modules_name_the_ready_made_parts_of_their_full_views() {
    // What is drawn, and the names over the groups of knobs.
    let parts = |table: &ModuleTable| -> Vec<(u32, &str)> {
        let drawn = table.parts.as_slice().iter().filter(|part| part.kind != part::GROUP);
        drawn.map(|part| (part.kind, part.name.as_str())).collect()
    };
    let groups = |table: &ModuleTable| -> Vec<&str> {
        let groups = table.parts.as_slice().iter().filter(|part| part.kind == part::GROUP);
        groups.map(|part| part.name.as_str()).collect()
    };
    let envelopes = [(part::ENVELOPE, "volume envelope"), (part::ENVELOPE, "filter envelope")];
    assert_eq!(parts(table::<Synth>()), envelopes, "the two envelopes of the synth are drawn as shapes");
    assert_eq!(groups(table::<Synth>()), ["oscillators", "volume envelope", "filter", "filter envelope"]);
    assert_eq!(parts(table::<Eq>()), [(part::BANDS, "bands")], "the bands of the equaliser are sliders");
    let bands = ["low", "band 2", "band 3", "band 4", "band 5", "band 6"];
    let bands = [bands, ["band 7", "band 8", "band 9", "band 10", "band 11", "high"]].concat();
    assert_eq!(groups(table::<Eq>()), bands, "a group for each");
    assert_eq!(groups(table::<Drums>()), ["kit", "kick", "snare", "hat", "clap", "tom", "rimshot", "cowbell"]);
    assert_eq!(parts(table::<Compressor>()), [(part::METER, "turned down")]);
    assert_eq!(parts(table::<Lfo>()), [(part::WAVE, "wave")], "a modulator shows what it puts out");
    assert_eq!(parts(table::<Follower>()), [(part::WAVE, "level")]);
    assert_eq!(parts(table::<LevelGate>()), [(part::WAVE, "gate")]);
    assert!(parts(table::<Delay>()).is_empty(), "nothing of a delay is drawn");
    assert_eq!(groups(table::<Delay>()), ["repeats", "tape", "digital", "dub", "duck", "reverse"]);
    assert!(parts(table::<Gate>()).is_empty() && groups(table::<Gate>()).is_empty(), "a module that names no parts");
    // The knobs of each band of the multiband compressor are under the meter of the band.
    let bands = ["low turned down", "mid turned down", "high turned down"];
    assert_eq!(parts(table::<Multiband>()), bands.map(|band| (part::METER, band)));
    assert_eq!(groups(table::<Multiband>()), bands);
}

#[test]
fn the_settings_of_every_module_are_named_and_explained_as_the_style_guide_says() {
    // `docs/WRITING_A_MODULE.md`, part 4. The first version of the piano is a joke: its knobs are all "noot".
    let proper_names = ["French horn", "English", "Japanese", "Hz", "RMS", "Haas"];
    for table in noot_modules::MODULES.iter().filter(|table| table.descriptor.id.as_str() != "noot.piano.v1") {
        let (kind, settings) = (table.descriptor.id.as_str(), table.descriptor.params.as_slice());
        assert!(!table.help.about.as_str().is_empty(), "{kind} says what it is for");
        assert_eq!(table.help.params.as_slice().len(), settings.len(), "{kind} has a line of help for each setting");
        for (at, setting) in settings.iter().enumerate() {
            let name = setting.name.as_str();
            assert!(!table.help.params.as_slice()[at].as_str().is_empty(), "{kind}, {name}: what it does");
            assert!(!name.starts_with(char::is_uppercase), "{kind}, {name}: small letters");
            assert_eq!(settings.iter().filter(|other| other.name.as_str() == name).count(), 1, "{kind}, {name}: once");
            for position in setting.labels.as_slice().iter().map(|label| label.as_str()) {
                let small = !position.starts_with(char::is_uppercase) || proper_names.contains(&position);
                assert!(small, "{kind}, {name}: the position \"{position}\" in small letters");
            }
            if name == "volume" {
                assert_eq!(setting.unit.as_str(), "dB", "{kind}: the volume of a module is in dB");
            }
        }
    }
}

#[test]
fn one_name_has_one_unit_in_every_module() {
    // `docs/WRITING_A_MODULE.md`, the table of names. A name is looked at by its last word, so
    // that "kick level" and "filter decay" are held to the rule of "level" and of "decay".
    let share = &[""][..];
    let rules: [(&str, &[&str]); 19] = [
        ("volume", &["dB"]),
        ("gain", &["dB"]),
        ("threshold", &["dB"]),
        ("level", share),
        ("mix", share),
        ("resonance", share),
        ("drive", share),
        ("tone", share),
        ("sustain", share),
        ("cutoff", &["Hz"]),
        ("cut", &["Hz"]),
        ("attack", &["ms"]),
        ("decay", &["ms"]),
        ("release", &["ms"]),
        ("glide", &["ms"]),
        ("rate", &["Hz"]),
        ("fine", &["cents"]),
        ("note", &["note"]),
        // A drum that is worked out has its pitch in Hz. Every other pitch is in semitones.
        ("pitch", &["semitones", "Hz"]),
    ];
    // What is left as it is, each with its reason in the guide: the times of the drone are in
    // beats, the volumes of the slots of a looper and of the ways of a mixer are numbered, and
    // the fine tuning of an FM operator is a part of its ratio.
    let left_as_they_are = [("noot.drone", "glide"), ("noot.fm", "fine")];
    for table in noot_modules::MODULES.iter().filter(|table| table.descriptor.id.as_str() != "noot.piano.v1") {
        let kind = table.descriptor.id.as_str();
        let knobs = table.descriptor.params.as_slice().iter().filter(|setting| setting.labels.as_slice().is_empty());
        for setting in knobs {
            let (name, unit) = (setting.name.as_str(), setting.unit.as_str());
            // "volume 1" and "level 2" are the volume and the level of one of several.
            let words: Vec<&str> = name.split(' ').filter(|word| word.parse::<u32>().is_err()).collect();
            let rule = rules.iter().find(|(last, _)| words.last() == Some(last));
            let Some((last, units)) = rule.filter(|(last, _)| !left_as_they_are.contains(&(kind, last))) else {
                continue;
            };
            assert!(units.contains(&unit), "{kind}, {name}: a {last} is in {units:?}, not in \"{unit}\"");
            if *last == "cutoff" {
                assert_eq!(setting.curve, EXPONENTIAL, "{kind}, {name}: a frequency that is heard as a pitch");
            }
        }
    }
}

#[test]
fn every_unit_is_one_of_the_units_of_the_guide_and_a_switch_that_turns_something_on_starts_with_off() {
    let units = ["", "dB", "Hz", "ms", "beats", "bpm", "semitones", "cents", "octaves", "note", "x", "to 1", "of 8"];
    let counted = ["pieces"];
    for table in noot_modules::MODULES {
        let kind = table.descriptor.id.as_str();
        for setting in table.descriptor.params.as_slice() {
            let (name, unit) = (setting.name.as_str(), setting.unit.as_str());
            // The routing matrix alone holds its levels in percent: its grid shows them as numbers.
            let known = units.contains(&unit) || counted.contains(&unit) || (kind == "noot.matrix" && unit == "%");
            assert!(known, "{kind}, {name}: the unit \"{unit}\"");
            let positions: Vec<&str> = setting.labels.as_slice().iter().map(|label| label.as_str()).collect();
            if positions.len() == 2 && positions.contains(&"off") {
                assert_eq!(positions, ["off", "on"], "{kind}, {name}");
            }
        }
    }
}

#[test]
fn a_module_with_many_settings_shows_them_in_groups() {
    // No more than twelve settings stand under "SETTINGS" with no group. The clip player and the
    // looper show the settings of their slots in lists of their own.
    for table in noot_modules::MODULES {
        let kind = table.descriptor.id.as_str();
        let in_a_part = |setting: &u32| {
            let shown = |part: &&Part| part.kind != part::ARRANGEMENT && part.params.as_slice().contains(setting);
            table.parts.as_slice().iter().any(|part| shown(&part))
        };
        let loose = (0..table.descriptor.params.as_slice().len() as u32).filter(|setting| !in_a_part(setting)).count();
        assert!(loose <= 12 || ["noot.clip", "noot.looper"].contains(&kind), "{kind}: {loose} settings in no group");
    }
}

#[test]
fn the_effects_that_each_module_lists_fit_the_ones_that_are_written_down_once() {
    // No letter of the program, no letter twice, a shared letter under its shared name, and
    // where a sound starts or which way it runs only for a module that plays samples.
    for table in noot_modules::MODULES {
        let (name, plays_samples) = (table.descriptor.name.as_str(), table.descriptor.sample_slots > 0);
        assert_eq!(effect::check(table.listing.effects.as_slice(), plays_samples), Ok(()), "{name}");
    }
    let named = |table: &ModuleTable, letter: char| {
        let effects = table.listing.effects.as_slice();
        effects.iter().find(|effect| effect.letter == letter as u32).map(|effect| effect.name.as_str())
    };
    for slides in [table::<Acid>(), table::<Bowed>(), table::<Vocal>(), table::<noot_modules::AutoNoot>()] {
        assert_eq!(named(slides, effect::SLIDE), Some("Slide"), "{}", slides.descriptor.name.as_str());
    }
}

#[test]
fn the_first_note_of_a_new_synth_is_not_faded_in() {
    for table in [table::<Synth>(), table::<Fm>(), table::<Wavetable>()] {
        // The first hundredth of a second of a note that is the first thing a new module
        // plays, and of the same note in a module that was silent for a second before it.
        let new = Play::new(table).at(0, on(60)).run(table, 480).0;
        let later = Play::new(table).at(48_000, on(60)).run(table, 48_480).0;
        let (new, later) = (peak(&new), peak(&later[48_000..]));
        let name = table.descriptor.name.as_str();
        assert!(later > 0.001 && (new / later - 1.0).abs() < 0.02, "{name}: {new} against {later}");
    }
}

#[test]
fn the_volume_of_a_synth_glides_to_where_it_is_turned() {
    use noot_modules::synth;
    for (table, volume) in
        [(table::<Synth>(), synth::VOLUME), (table::<Fm>(), fm::VOLUME), (table::<Wavetable>(), wavetable::VOLUME)]
    {
        // A held note, and the same note with the volume turned right down after a fifth of
        // a second. How much of the note is left is looked at over 2 ms.
        let held = Play::new(table).at(0, on(60)).run(table, 14_496).0;
        let turned = Play::new(table).at(0, on(60)).turn(9600, volume, -60.0).run(table, 14_496).0;
        let left = |from: usize| peak(&turned[from..from + 96]) / peak(&held[from..from + 96]);
        let name = table.descriptor.name.as_str();
        assert!(left(9600) > 0.5, "{name}: no step down at once, which would click: {}", left(9600));
        assert!(left(14_400) < 0.01, "{name}: down after a tenth of a second: {}", left(14_400));
    }
}

#[test]
fn the_knobs_of_an_envelope_are_a_group_under_its_shape() {
    for table in noot_modules::MODULES {
        let (name, parts) = (table.descriptor.name.as_str(), table.parts.as_slice());
        for (n, envelope) in parts.iter().enumerate().filter(|(_, part)| part.kind == part::ENVELOPE) {
            // A group with the name of the part before it has no name of its own in the panel.
            let under = parts.get(n + 1).map(|part| (part.kind, part.name.as_str(), part.params.as_slice()));
            let expected = (part::GROUP, envelope.name.as_str(), envelope.params.as_slice());
            assert_eq!(under, Some(expected), "{name}");
        }
    }
}

#[test]
fn a_setting_is_in_one_group_at_the_most_and_the_volume_of_a_module_is_in_none() {
    for table in noot_modules::MODULES {
        let (name, settings) = (table.descriptor.name.as_str(), table.descriptor.params.as_slice());
        let groups = table.parts.as_slice().iter().filter(|part| part.kind == part::GROUP);
        let mut grouped: Vec<u32> = groups.flat_map(|group| group.params.as_slice()).copied().collect();
        let all = grouped.len();
        grouped.sort();
        grouped.dedup();
        assert_eq!(grouped.len(), all, "{name}: a setting is in two groups");
        // The volume is the last knob of the panel, under every group.
        let volume = |param: &u32| settings[*param as usize].name.as_str() == "volume";
        assert!(!grouped.iter().any(volume), "{name}");
    }
}

#[test]
fn every_part_shows_settings_that_its_module_has() {
    for table in noot_modules::MODULES {
        let (name, settings) = (table.descriptor.name.as_str(), table.descriptor.params.as_slice().len() as u32);
        for part in table.parts.as_slice() {
            let params = part.params.as_slice();
            match part.kind {
                part::ENVELOPE => assert_eq!(params.len(), 4, "{name}: attack, decay, sustain and release"),
                part::BANDS => assert_eq!(params.len() % 3, 0, "{name}: three for each band"),
                part::ARRANGEMENT => {
                    // The switch, how many boxes, and what feeds each box in each position.
                    let switch = &table.descriptor.params.as_slice()[params[0] as usize];
                    let (boxes, positions) = (params[1] as usize, switch.labels.as_slice().len());
                    assert_eq!(params.len(), 2 + boxes * positions, "{name}: a number for each box in each position");
                    assert!(params[2..].iter().all(|number| number & !part::HEARD < 1 << boxes), "{name}");
                    continue;
                }
                part::TEXT => {
                    assert!(params.len() == 1 && params[0] > 0, "{name}: how many text slots");
                    continue;
                }
                part::PAD => {
                    // The two settings, and then a sound and a place in the square for each mark.
                    assert!(params[0] < settings && params[1] < settings && params.len() % 3 == 2, "{name}");
                    let mark =
                        |mark: &[u32]| (mark[0] as usize) < sung::NAMES.len() && mark[1] <= 100 && mark[2] <= 100;
                    assert!(params[2..].chunks(3).all(mark), "{name}");
                    continue;
                }
                part::OVERTONES => assert_eq!(params.len(), 3, "{name}: which, how strongly, and of which note"),
                part::SLIDERS => assert!(!params.is_empty(), "{name}: a setting for each slider"),
                part::FILE => {
                    assert!(params.is_empty(), "{name}: a long file has no settings of its own");
                    assert!(table.descriptor.sample_slots >= 1, "{name}: a slot for the file");
                }
                part::TABLE => {
                    assert_eq!(params.len(), 2, "{name}: the table switch and the position");
                    assert!(table.descriptor.sample_slots >= 1, "{name}: a slot for a table cut from a sample");
                }
                part::PLACE => {
                    assert_eq!(params.len(), 2, "{name}: the place, and how far around it");
                    assert!(table.descriptor.sample_slots >= 1, "{name}: a slot for the sample");
                }
                part::VOICE => {
                    assert_eq!(params.len(), 11, "{name}: see Part::voice");
                    assert!(table.descriptor.sample_slots >= 1, "{name}: a slot for the recording");
                }
                part::LOOPS => {
                    // Beside the volumes there are three more settings for each slot.
                    assert_eq!(params.len(), table.descriptor.sample_slots as usize, "{name}: a volume for each slot");
                    assert!(params[0] + 4 * params.len() as u32 <= settings, "{name}");
                }
                part::GRID => {
                    let squares = table.descriptor.inputs.as_slice().len() * part.full as usize;
                    assert_eq!(params.len(), squares, "{name}: a level for each square");
                }
                part::BANK => {
                    assert_eq!(params.len(), 2, "{name}: the switches for the voice of the bank and the language");
                    assert!(table.descriptor.sample_slots >= 1, "{name}: a slot that names the bank");
                }
                part::RECORDER => {
                    assert_eq!(params.len(), 1, "{name}: the switch that is on while it records");
                    let switch = &table.descriptor.params.as_slice()[params[0] as usize];
                    assert_eq!(switch.labels.as_slice().len(), 2, "{name}: off and on");
                    assert!(!table.descriptor.inputs.as_slice().is_empty(), "{name}: an input to record from");
                }
                part::HOLD => {
                    assert_eq!(params.len(), 1, "{name}: the switch that is on while the button is held");
                    let switch = &table.descriptor.params.as_slice()[params[0] as usize];
                    assert_eq!(switch.labels.as_slice().len(), 2, "{name}: off and on");
                }
                part::GROUP => assert!(!params.is_empty(), "{name}: a group of {} has settings", part.name.as_str()),
                part::SLOTS => {
                    assert!(params.len() >= 2, "{name}: the switch that selects a slot, then what a slot keeps");
                    let switch = &table.descriptor.params.as_slice()[params[0] as usize];
                    assert!(switch.labels.as_slice().len() >= 2, "{name}: a position for no slot, then one for each");
                    assert_eq!(switch.default, 0.0, "{name}: no slot plays in a new module");
                    assert!(!params[1..].contains(&params[0]), "{name}: a slot does not keep its own switch");
                }
                part::MAP => {
                    assert_eq!(params.len(), 7, "{name}: see Part::map");
                    let path = &table.descriptor.params.as_slice()[params[5] as usize];
                    assert_eq!(path.labels.as_slice().len(), 4, "{name}: still, circle, wander and between");
                    let on_the_map =
                        params[..4].iter().map(|param| &table.descriptor.params.as_slice()[*param as usize]);
                    assert!(on_the_map.clone().all(|param| (param.min, param.max) == (0.0, 1.0)), "{name}");
                }
                part::RATES => {
                    assert!(params.len() >= 2, "{name}: the two rates that are spread, then any others");
                    let units =
                        params.iter().map(|param| table.descriptor.params.as_slice()[*param as usize].unit.as_str());
                    assert!(units.clone().all(|unit| unit == "Hz" || unit == "beats"), "{name}");
                    assert!(units.take(2).all(|unit| unit == "Hz"), "{name}: the module writes its rates in Hz");
                }
                _ => assert!(params.is_empty(), "{name}"),
            }
            assert!(params.iter().all(|param| *param < settings || *param == part::NONE), "{name}");
        }
        for preset in table.presets.as_slice() {
            for set in preset.sets.as_slice() {
                let about = &table.descriptor.params.as_slice()[set.param as usize];
                let preset = preset.name.as_str();
                assert!((about.min..=about.max).contains(&set.value), "{name}, {preset}: {}", about.name.as_str());
            }
        }
    }
}

// ---- Every module

/// Plays a module for half a second at a sample rate, with hiss at every input and a note
/// held, and gives back every frame of every output.
fn played_at(table: &'static ModuleTable, rate: f64, params: &[f32]) -> Vec<f32> {
    let mut module = Instance::new(table, rate, CHUNK).unwrap();
    let frames = rate as usize / 2;
    let slots = table.descriptor.sample_slots as usize;
    let (samples, slices) = (vec![RawSample::EMPTY; slots], vec![RawSlices::NONE; slots]);
    let sound = hiss(2 * frames);
    let mut all = Vec::new();
    for start in (0..frames).step_by(CHUNK) {
        let n = CHUNK.min(frames - start);
        let sounds = vec![sound[start..start + 2 * n].to_vec(); table.descriptor.inputs.as_slice().len()];
        let mut outputs = vec![vec![0.0; 2 * n]; table.descriptor.outputs.as_slice().len()];
        let inputs: Vec<*const f32> = sounds.iter().map(|sound| sound.as_ptr()).collect();
        let to: Vec<*mut f32> = outputs.iter_mut().map(|output| output.as_mut_ptr()).collect();
        let events = if start == 0 { vec![on(60)] } else { Vec::new() };
        let mut meters = room_for_readings(table);
        let chunk = RawProcess {
            frames: n as u32,
            n_events: events.len() as u32,
            inputs: inputs.as_ptr(),
            outputs: to.as_ptr(),
            events: events.as_ptr(),
            params: params.as_ptr(),
            samples: samples.as_ptr(),
            loops: std::ptr::null(),
            slices: slices.as_ptr(),
            meters: meters.as_mut_ptr(),
            zones: std::ptr::null(),
            sent: std::ptr::null_mut(),
            text: std::ptr::null(),
            sound_in: std::ptr::null(),
            late: 0,
            asked: std::ptr::null_mut(),
            song: std::ptr::null(),
            voice: std::ptr::null(),
            scale: std::ptr::null(),
            pieces: std::ptr::null(),
            behind: 0,
            linked: 0,
        };
        assert!(module.process(&chunk), "{} stopped at {rate} Hz", table.descriptor.name.as_str());
        outputs.iter().for_each(|output| all.extend_from_slice(output));
    }
    all
}

#[test]
fn every_module_plays_at_every_sample_rate_with_its_settings_at_either_end() {
    for table in noot_modules::MODULES {
        let params = table.descriptor.params.as_slice();
        let all_the_way_up: Vec<f32> = params.iter().map(|p| p.max).collect();
        let mut settings = vec![
            ("as it starts".to_string(), params.iter().map(|p| p.default).collect()),
            ("all the way down".to_string(), params.iter().map(|p| p.min).collect()),
            ("all the way up".to_string(), all_the_way_up.clone()),
        ];
        // Each position of a switch with more than two, such as the type of a reverb.
        for (at, switch) in params.iter().enumerate().filter(|(_, p)| p.labels.as_slice().len() > 2) {
            for (position, label) in switch.labels.as_slice().iter().enumerate() {
                let mut set = all_the_way_up.clone();
                set[at] = position as f32;
                settings.push((format!("all the way up, {} {}", switch.name.as_str(), label.as_str()), set));
            }
        }
        for rate in [44_100.0, 48_000.0, 88_200.0, 96_000.0] {
            for (which, set) in &settings {
                let out = played_at(table, rate, set);
                let name = table.descriptor.name.as_str();
                assert!(out.iter().all(|x| x.is_finite()), "{name} at {rate} Hz, {which}: not a number");
                // Past this a module has run away. The twelve bands of an equaliser all turned
                // right up are 216 dB, and its volume is 12 dB more.
                let limit = if name == "Equaliser" { 1e12 } else { 1e5 };
                assert!(peak(&out) < limit, "{name} at {rate} Hz, {which}: as loud as {}", peak(&out));
            }
        }
    }
}

/// Every source that plays a note as it is added: it needs no sample and no words.
fn sources_that_play_as_they_are() -> Vec<&'static ModuleTable> {
    use noot_module_api::group::{DRUMS, SAMPLE_BASED, SOURCE, SYNTH, VOICE};
    let by_itself = |table: &&&'static ModuleTable| {
        [SYNTH, DRUMS, SOURCE, SAMPLE_BASED, VOICE].contains(&table.listing.group)
            && peak(&Play::new(table).at(0, on(57)).run(table, 24_000).0) > 0.001
    };
    noot_modules::MODULES.iter().filter(by_itself).copied().collect()
}

#[test]
fn every_source_takes_a_cut_a_pan_a_volume_and_a_stop_for_all_its_notes() {
    let sources = sources_that_play_as_they_are();
    assert!(sources.len() >= 18, "the synths, the drums and the instruments: {}", sources.len());
    for table in sources {
        let name = table.descriptor.name.as_str();
        let note = || Play::new(table).at(0, on(57));
        assert_eq!(peak(&Play::new(table).run(table, 4800).0), 0.0, "{name} is silent until a note");
        let held = note().run(table, 24_000).0;

        // A cut: all but gone 50 ms later. The body of a piano rings a little longer than its strings.
        let cut = note().at(9600, event(NOTE_CUT, 57, 57, 0.0)).run(table, 24_000).0;
        let (rings, left_of_it) = (loudness(&held[12_000..16_800]), loudness(&cut[12_000..16_800]));
        assert!(left_of_it <= 0.06 * rings, "{name}, 50 ms after a cut: {left_of_it} of {rings}");
        assert!(peak(&cut[23_520..]) < 0.001, "{name}, 0.3 s after a cut: {}", peak(&cut[23_520..]));

        // A pan all the way to the right: the left side has next to nothing.
        let (left, right) = note().at(0, pan(57, 1.0)).run(table, 24_000);
        assert!(loudness(&left) < 0.125 * loudness(&right), "{name}: {} {}", loudness(&left), loudness(&right));

        // A volume for the note while it sounds: a quarter is less than half as loud.
        let quieter = note().at(4800, event(NOTE_VOLUME, 57, 57, 0.25)).run(table, 24_000).0;
        let (full, quarter) = (loudness(&held[9600..]), loudness(&quieter[9600..]));
        assert!(quarter < 0.5 * full, "{name}, turned down: {quarter} of {full}");

        // Every note is told to stop: silent two seconds later, however long its release.
        let stopped = note().at(9600, event(ALL_NOTES_OFF, 0, 0, 0.0)).run(table, 9600 + 96_000 + 4800).0;
        assert!(peak(&stopped[9600 + 96_000..]) < 0.001, "{name}, stopped: {}", peak(&stopped[9600 + 96_000..]));
    }
}

#[test]
fn one_note_of_a_new_source_is_loud_enough_to_hear_and_four_of_them_do_not_clip() {
    // `docs/WRITING_A_MODULE.md`: one note at full strength, in a module as it is when it is
    // new, has a peak between 0.2 and 0.5.
    for table in sources_that_play_as_they_are() {
        let (left, right) = Play::new(table).at(0, on(57)).run(table, 24_000);
        let (name, loudest) = (table.descriptor.name.as_str(), peak(&left).max(peak(&right)));
        assert!((0.2..=0.5).contains(&loudest), "{name}: one note at full strength peaks at {loudest}");
    }
}

// ---- Woodwind and brass

/// One instrument of the woodwind or of the brass at full volume, with no vibrato and no
/// player to make it uneven, so that the note is heard by itself.
fn blown(table: &'static ModuleTable, instrument: f32) -> Play<'static> {
    Play::new(table)
        .set(wind::VOLUME, 0.0)
        .set(wind::INSTRUMENT, instrument)
        .set(wind::VIBRATO, 0.0)
        .set(wind::PLAYER, 0.0)
}

fn woodwind(instrument: f32) -> Play<'static> {
    blown(table::<Woodwind>(), instrument)
}

fn brass(instrument: f32) -> Play<'static> {
    blown(table::<Brass>(), instrument)
}

/// Every instrument of the two modules, with a key in the middle of its range.
fn every_wind() -> Vec<(&'static ModuleTable, f32, i32)> {
    let woodwind = [
        (wind::FLUTE, 72),
        (wind::PICCOLO, 84),
        (wind::OBOE, 69),
        (wind::COR_ANGLAIS, 64),
        (wind::CLARINET, 62),
        (wind::BASS_CLARINET, 45),
        (wind::BASSOON, 48),
    ];
    let brass = [(wind::TRUMPET, 65), (wind::FRENCH_HORN, 53), (wind::TROMBONE, 46), (wind::TUBA, 34)];
    let of = |table: &'static ModuleTable, all: &[(f32, i32)]| -> Vec<_> {
        all.iter().map(|(instrument, key)| (table, *instrument, *key)).collect()
    };
    [of(table::<Woodwind>(), &woodwind), of(table::<Brass>(), &brass)].concat()
}

/// The pitch of a key, where 69 is the A above middle C.
fn hz_of(key: i32) -> f32 {
    440.0 * 2f32.powf((key - 69) as f32 / 12.0)
}

/// A key that is struck this hard.
fn blown_at(key: i32, velocity: f32) -> Event {
    event(NOTE_ON, key as u32, key, velocity)
}

/// The second of sound that follows the first second of a note that is held.
fn held(play: Play, table: &'static ModuleTable, key: i32, velocity: f32) -> Vec<f32> {
    play.at(0, blown_at(key, velocity)).run(table, 96_000).0[48_000..].to_vec()
}

/// How many dB louder than the note itself the overtone is that is so many times its pitch.
fn overtone_db(sound: &[f32], hz: f32, times: usize) -> f32 {
    db_over(level_at(sound, hz * times as f32), level_at(sound, hz))
}

/// How many milliseconds a sound takes to come to nine tenths of how loud it is `after` frames in.
fn starts_in(sound: &[f32], after: usize) -> usize {
    let steady = loudness(&sound[after..after + 4800]);
    sound.chunks(48).position(|ms| loudness(ms) > 0.9 * steady).unwrap()
}

#[test]
fn every_wind_instrument_is_silent_until_a_note_and_plays_at_the_pitch_of_the_note() {
    for (table, instrument, key) in every_wind() {
        let (left, right) = blown(table, instrument).at(4800, on(key)).run(table, 62_400);
        assert_eq!(peak(&left[..4800]), 0.0);
        let steady = &left[14_400..62_400];
        assert!(level_at(steady, hz_of(key)) > 0.02, "instrument {instrument}");
        assert_eq!(cents_from(steady, hz_of(key)), 0.0, "instrument {instrument}");
        assert_eq!(left, right, "a note starts in the middle");
    }
    // The pitch is the one the note is given, which is that of the tuning of the project.
    let tuned = held(woodwind(wind::OBOE), table::<Woodwind>(), 69, 1.0);
    assert!(level_at(&tuned, 440.0) > 10.0 * level_at(&tuned, 432.0));
    let tuned = woodwind(wind::OBOE).at(0, Event { pitch: 432.0, ..on(69) }).run(table::<Woodwind>(), 96_000).0;
    assert!(level_at(&tuned[48_000..], 432.0) > 10.0 * level_at(&tuned[48_000..], 440.0));
}

#[test]
fn the_overtones_of_a_blown_note_are_exact_multiples_of_its_pitch() {
    // A tube that is blown is kept in step by the lips or the reed: nothing in it is out of
    // tune. A note of 100 Hz, so that a second of it holds whole turns of each overtone.
    let note = Event { pitch: 100.0, ..on(46) };
    let sound = brass(wind::TROMBONE).set(wind::AIR, 0.0).at(0, note).run(table::<Brass>(), 96_000).0;
    let steady = &sound[48_000..];
    for times in [2.0, 5.0, 9.0, 16.0] {
        assert!(level_at(steady, times * 100.0) > 0.01, "overtone {times}");
        assert_eq!(cents_from(steady, times * 100.0), 0.0, "overtone {times}");
    }
    // Between two overtones there is nothing.
    assert!(level_at(steady, 450.0) < 1e-4, "{}", level_at(steady, 450.0));
}

#[test]
fn a_note_that_is_blown_harder_is_louder_and_brighter() {
    for (table, instrument, key) in every_wind() {
        let (soft, hard) =
            (held(blown(table, instrument), table, key, 0.25), held(blown(table, instrument), table, key, 1.0));
        let louder = db_over(loudness(&hard), loudness(&soft));
        assert!((14.0..36.0).contains(&louder), "instrument {instrument}: {louder} dB");
        let brighter = overtone_db(&hard, hz_of(key), 5) - overtone_db(&soft, hz_of(key), 5);
        assert!(brighter > 5.0, "instrument {instrument}: {brighter} dB");
    }
    // A flute has a small range of loudness, and a clarinet and the brass have a large one.
    let range = |table, instrument: f32, key| {
        let (soft, hard) =
            (held(blown(table, instrument), table, key, 0.25), held(blown(table, instrument), table, key, 1.0));
        db_over(loudness(&hard), loudness(&soft))
    };
    let flute = range(table::<Woodwind>(), wind::FLUTE, 72);
    let clarinet = range(table::<Woodwind>(), wind::CLARINET, 62);
    let trumpet = range(table::<Brass>(), wind::TRUMPET, 65);
    assert!((flute - 18.0).abs() < 1.0 && (clarinet - 30.0).abs() < 1.0 && (trumpet - 32.0).abs() < 1.0);
}

#[test]
fn a_soft_brass_note_is_round_and_a_loud_one_has_the_edge_of_brass() {
    for (instrument, key) in [(wind::TRUMPET, 65), (wind::FRENCH_HORN, 53), (wind::TROMBONE, 46), (wind::TUBA, 34)] {
        let hz = hz_of(key);
        let soft = held(brass(instrument), table::<Brass>(), key, 0.25);
        let over: Vec<f32> = (2..=8).map(|times| overtone_db(&soft, hz, times)).collect();
        assert!(over.iter().all(|db| *db < 0.0), "the note itself is the loudest: {over:?}");
        assert!(over.windows(2).all(|pair| pair[1] < pair[0]), "and each overtone is under the one before: {over:?}");

        let loud = held(brass(instrument), table::<Brass>(), key, 1.0);
        assert!(overtone_db(&loud, hz, 2) > 3.0, "instrument {instrument}: the overtones are over the note itself");
        let edge = overtone_db(&loud, hz, 8) - overtone_db(&soft, hz, 8);
        assert!(edge > 20.0, "instrument {instrument}: {edge} dB more of the eighth overtone");
    }
}

#[test]
fn the_brightness_setting_turns_the_tone_and_leaves_the_level() {
    let with = |bright: f32| held(brass(wind::TRUMPET).set(wind::BRIGHT, bright), table::<Brass>(), 65, 1.0);
    let (dark, middle, bright) = (with(0.0), with(0.5), with(1.0));
    let twelfth = |sound: &[f32]| overtone_db(sound, hz_of(65), 12);
    assert!(twelfth(&dark) + 5.0 < twelfth(&middle), "{} and {}", twelfth(&dark), twelfth(&middle));
    assert!(twelfth(&middle) + 5.0 < twelfth(&bright), "{} and {}", twelfth(&middle), twelfth(&bright));
    assert!(db_over(loudness(&bright), loudness(&dark)).abs() < 0.5);
}

#[test]
fn a_clarinet_has_weak_even_overtones_low_down_and_the_other_instruments_do_not() {
    // The E below middle C. A tube that is closed at one end sounds its odd overtones.
    let low = held(woodwind(wind::CLARINET), table::<Woodwind>(), 52, 1.0);
    let hz = hz_of(52);
    assert!(overtone_db(&low, hz, 2) + 20.0 < overtone_db(&low, hz, 3));
    assert!(overtone_db(&low, hz, 4) + 15.0 < overtone_db(&low, hz, 5));
    let bass = held(woodwind(wind::BASS_CLARINET), table::<Woodwind>(), 40, 1.0);
    assert!(overtone_db(&bass, hz_of(40), 2) + 20.0 < overtone_db(&bass, hz_of(40), 3));
    let oboe = held(woodwind(wind::OBOE), table::<Woodwind>(), 58, 1.0);
    assert!(overtone_db(&oboe, hz_of(58), 2) > overtone_db(&oboe, hz_of(58), 3) - 6.0);

    // Two octaves higher the second overtone is above where the finger holes send the sound
    // back, and there the even ones are as strong as the odd ones.
    let high = held(woodwind(wind::CLARINET), table::<Woodwind>(), 88, 1.0);
    assert!(overtone_db(&high, hz_of(88), 2) > overtone_db(&high, hz_of(88), 3));
}

#[test]
fn each_reed_instrument_has_its_loudest_overtones_in_one_place_whatever_the_note() {
    let loudest = |instrument: f32, key: i32| {
        loudest_overtone(&held(woodwind(instrument), table::<Woodwind>(), key, 1.0), hz_of(key), 50.0, 8000.0)
    };
    // The oboe around 1.1 kHz, the cor anglais a little lower, and the bassoon around 500 Hz.
    for key in [58, 62, 65, 69] {
        assert!((850.0..1450.0).contains(&loudest(wind::OBOE, key)), "oboe {key}: {}", loudest(wind::OBOE, key));
    }
    for key in [52, 57, 62] {
        let at = loudest(wind::COR_ANGLAIS, key);
        assert!((700.0..1200.0).contains(&at), "cor anglais {key}: {at}");
    }
    for key in [34, 41, 45, 50] {
        assert!(
            (350.0..650.0).contains(&loudest(wind::BASSOON, key)),
            "bassoon {key}: {}",
            loudest(wind::BASSOON, key)
        );
    }
    // The oboe has a second place, near 2.9 kHz: its sixth and seventh overtones stand out
    // over the fifth for the A above middle C.
    let oboe = held(woodwind(wind::OBOE), table::<Woodwind>(), 69, 1.0);
    assert!(overtone_db(&oboe, 440.0, 7) > overtone_db(&oboe, 440.0, 5) - 6.0);
    let cor = held(woodwind(wind::COR_ANGLAIS), table::<Woodwind>(), 69, 1.0);
    assert!(overtone_db(&cor, 440.0, 7) < overtone_db(&cor, 440.0, 5) - 3.0, "the cor anglais has its own lower down");
}

#[test]
fn a_harder_tongue_starts_a_note_sooner_and_with_a_push() {
    let started = |play: Play<'static>, table, key| starts_in(&play.at(0, on(key)).run(table, 48_000).0, 24_000);
    for (table, instrument, key) in every_wind() {
        let soft = started(blown(table, instrument).set(wind::TONGUE, 0.0), table, key);
        let hard = started(blown(table, instrument).set(wind::TONGUE, 1.0), table, key);
        assert!(hard >= 5 && hard < soft && soft < 200, "instrument {instrument}: {hard} ms and {soft} ms");
    }
    // An oboe speaks at once and a flute takes its time.
    let oboe = started(woodwind(wind::OBOE), table::<Woodwind>(), 69);
    let flute = started(woodwind(wind::FLUTE), table::<Woodwind>(), 72);
    assert!(oboe < 25 && flute > 40, "{oboe} ms and {flute} ms");

    // The push: with the hardest tongue the note is louder for a moment than it is held.
    let pushed = brass(wind::TRUMPET).set(wind::TONGUE, 1.0).at(0, on(65)).run(table::<Brass>(), 48_000).0;
    let swelled = brass(wind::TRUMPET).set(wind::TONGUE, 0.0).at(0, on(65)).run(table::<Brass>(), 48_000).0;
    let over = |sound: &[f32]| db_over(loudness(&sound[1440..3840]), loudness(&sound[24_000..]));
    assert!(over(&pushed) > 1.0 && over(&swelled) < 0.2, "{} dB and {} dB", over(&pushed), over(&swelled));
}

#[test]
fn a_flute_starts_a_little_under_its_note_and_comes_up_to_it_with_the_breath() {
    let sound = woodwind(wind::FLUTE).set(wind::TONGUE, 0.0).at(0, on(72)).run(table::<Woodwind>(), 96_000).0;
    let start = cents_from(&sound[960..2880], hz_of(72));
    assert!((-18.0..=-4.0).contains(&start), "{start} cents from 20 to 60 ms in");
    assert_eq!(cents_from(&sound[48_000..], hz_of(72)), 0.0);
    // A reed goes the other way, and by less.
    let sound = woodwind(wind::CLARINET).set(wind::TONGUE, 0.0).at(0, on(72)).run(table::<Woodwind>(), 96_000).0;
    let start = cents_from(&sound[960..2880], hz_of(72));
    assert!((1.0..=4.0).contains(&start), "{start} cents");
}

#[test]
fn a_blown_note_that_ends_dies_away_in_a_moment_without_a_click() {
    for (table, instrument, key) in every_wind() {
        let sound = blown(table, instrument).at(0, on(key)).at(24_000, off(key)).run(table, 48_000).0;
        let held = loudness(&sound[19_200..24_000]);
        assert!(loudness(&sound[26_400..28_800]) > 0.01 * held, "instrument {instrument}: not at once");
        assert!(
            loudness(&sound[33_600..36_000]) < 0.002 * held,
            "instrument {instrument}: gone a fifth of a second on"
        );
        assert_eq!(peak(&sound[43_200..]), 0.0, "and then the voice is free");
        assert!(biggest_step(&sound[24_000..]) <= biggest_step(&sound[19_200..24_000]), "instrument {instrument}");
    }
}

#[test]
fn the_air_of_a_flute_is_heard_and_the_setting_takes_it_out() {
    // What the air adds, as so many dB under the note.
    let air_under = |table, instrument: f32, key, setting: f32| {
        let without = held(blown(table, instrument).set(wind::AIR, 0.0), table, key, 1.0);
        let with = held(blown(table, instrument).set(wind::AIR, setting), table, key, 1.0);
        let air: Vec<f32> = with.iter().zip(&without).map(|(with, without)| with - without).collect();
        db_over(loudness(&without), loudness(&air))
    };
    let flute = air_under(table::<Woodwind>(), wind::FLUTE, 72, 0.5);
    let oboe = air_under(table::<Woodwind>(), wind::OBOE, 69, 0.5);
    let trumpet = air_under(table::<Brass>(), wind::TRUMPET, 65, 0.5);
    assert!((flute - 28.0).abs() < 2.0, "{flute} dB");
    assert!((oboe - 45.0).abs() < 2.0 && (trumpet - 50.0).abs() < 2.0, "{oboe} dB and {trumpet} dB");
    let more = air_under(table::<Woodwind>(), wind::FLUTE, 72, 1.0);
    assert!((flute - more - 6.0).abs() < 1.0, "all of the air is twice as much as half of it: {more} dB");

    // A hard tongue lets a puff of air out as the note starts.
    let start = |tongue: f32, air: f32| {
        woodwind(wind::FLUTE)
            .set(wind::TONGUE, tongue)
            .set(wind::AIR, air)
            .at(0, on(72))
            .run(table::<Woodwind>(), 2400)
            .0
    };
    let puff = |tongue: f32| {
        let (with, without) = (start(tongue, 0.5), start(tongue, 0.0));
        loudness(&with.iter().zip(&without).map(|(with, without)| with - without).collect::<Vec<f32>>()[..960])
    };
    assert!(puff(1.0) > 2.0 * puff(0.0));
}

#[test]
fn the_vibrato_of_a_wind_instrument_shakes_the_pitch_and_the_breath_after_its_delay() {
    let flute = || woodwind(wind::FLUTE).set(wind::VIBRATO_DELAY, 200.0).set(wind::AIR, 0.0);
    let still = flute().at(0, on(72)).run(table::<Woodwind>(), 96_000).0;
    let shaken = flute().set(wind::VIBRATO, 1.0).at(0, on(72)).run(table::<Woodwind>(), 96_000).0;
    assert_eq!(shaken[..9600], still[..9600], "nothing shakes for the first 200 ms");
    // A shaken pitch is not all at the pitch of the note.
    let (hz, steady) = (hz_of(72), 48_000..96_000);
    assert!(level_at(&shaken[steady.clone()], hz) < 0.8 * level_at(&still[steady.clone()], hz));
    // The level goes up and down with it, as many times a second as the rate says.
    let levels: Vec<f32> = shaken[steady].chunks(480).map(loudness).collect();
    let (most, least) = (levels.iter().copied().fold(0.0, f32::max), levels.iter().copied().fold(1.0, f32::min));
    assert!(db_over(most, least) > 1.5, "{} dB", db_over(most, least));
    let middle = (most + least) / 2.0;
    let swells = levels.windows(2).filter(|pair| pair[0] < middle && pair[1] >= middle).count();
    assert!((5..=6).contains(&swells), "{swells} swells in a second at 5.5 Hz");
}

#[test]
fn with_the_slur_a_note_takes_over_from_the_note_before_with_no_new_start() {
    // Middle C, and then the G above it half a second later. The key of the C goes up at `first_ends`.
    let two = |slur: f32, first_ends: usize| {
        let play = woodwind(wind::CLARINET).set(wind::SLUR, slur).at(0, on(60)).at(first_ends, off(60));
        play.at(24_000, on(67)).run(table::<Woodwind>(), 72_000).0
    };
    let c = |sound: &[f32]| level_at(sound, hz_of(60));

    // Without the slur the G is a second note beside the C, which sounds until its key goes up.
    let tongued = two(wind::OFF, 30_000);
    assert!(c(&tongued[26_400..30_000]) > 0.7 * c(&tongued[19_200..24_000]));

    // With it the C becomes the G: the breath goes on and the pitch moves.
    let slurred = two(wind::ON, 30_000);
    assert!(c(&slurred[26_400..30_000]) < 0.1 * c(&slurred[19_200..24_000]), "the C is gone");
    assert!(loudness(&slurred[24_000..26_400]) > 0.7 * loudness(&slurred[19_200..24_000]), "with no new start");
    assert_eq!(cents_from(&slurred[48_000..], hz_of(67)), 0.0, "and the pitch gets to the new note");

    // A note that starts after the one before has ended starts anew: from nothing, and at
    // its own pitch, however long the slide is.
    let play = woodwind(wind::CLARINET).set(wind::SLUR, wind::ON).set(wind::GLIDE, 1000.0);
    let apart = play.at(0, on(60)).at(20_000, off(60)).at(24_000, on(67)).run(table::<Woodwind>(), 72_000).0;
    assert!(loudness(&apart[24_000..24_480]) < 0.2 * loudness(&apart[14_400..19_200]));
    let g = |sound: &[f32]| level_at(sound, hz_of(67));
    assert!(g(&apart[28_800..33_600]) > 0.7 * g(&apart[62_400..67_200]), "{}", g(&apart[28_800..33_600]));
}

#[test]
fn the_slide_effect_moves_the_pitch_to_the_new_note_over_the_slide_time() {
    let slide = event(NOTE_EFFECT, 0, wind::SLIDE as i32, 0.0);
    let play = brass(wind::TRUMPET).set(wind::GLIDE, 400.0).at(0, blown_at(65, 0.5)).at(24_000, off(65));
    let sound = play.at(24_000, slide).at(24_000, blown_at(72, 0.5)).run(table::<Brass>(), 96_000).0;
    let (from, to) = (hz_of(65), hz_of(72));
    // From 20 to 80 ms in, the pitch is between the two notes: neither is there.
    let on_the_way = &sound[24_960..27_840];
    let steady = level_at(&sound[14_400..19_200], from);
    assert!(level_at(on_the_way, from) < 0.3 * steady, "{} of {steady}", level_at(on_the_way, from));
    assert!(level_at(on_the_way, to) < 0.3 * steady, "{} of {steady}", level_at(on_the_way, to));
    assert_eq!(cents_from(&sound[72_000..], to), 0.0, "then it is at the new note");
    assert!(loudness(&sound[24_000..28_800]) > 0.7 * loudness(&sound[19_200..24_000]), "with no new start");
}

#[test]
fn the_volume_of_a_blown_note_changes_while_it_sounds_and_its_tone_with_it() {
    let softer = event(NOTE_VOLUME, 65, 65, 0.25);
    let sound = brass(wind::TRUMPET).at(0, on(65)).at(48_000, softer).run(table::<Brass>(), 96_000).0;
    let (loud, soft) = (&sound[24_000..48_000], &sound[72_000..96_000]);
    assert!((db_over(loudness(loud), loudness(soft)) - 32.0).abs() < 1.0);
    assert!(
        overtone_db(loud, hz_of(65), 6) > overtone_db(soft, hz_of(65), 6) + 20.0,
        "it is rounder as well as softer"
    );
    assert!(biggest_step(&sound[48_000..52_800]) <= biggest_step(loud), "and it gets there without a click");
}

#[test]
fn with_no_player_every_note_is_the_same_and_with_one_the_pitch_and_the_breath_wander() {
    let twice = |player: f32| {
        let play = woodwind(wind::OBOE).set(wind::PLAYER, player).set(wind::AIR, 0.0);
        let play = play.at(4800, on(69)).at(28_800, off(69)).at(52_800, on(69));
        let sound = play.run(table::<Woodwind>(), 96_000).0;
        (sound[4800..28_800].to_vec(), sound[52_800..76_800].to_vec())
    };
    let (first, second) = twice(0.0);
    assert!(first == second);
    let (first, second) = twice(1.0);
    assert!(first != second);

    // Over ten seconds the pitch stays within a few cents of the note, and the level moves a little.
    let play = woodwind(wind::OBOE).set(wind::PLAYER, 1.0).set(wind::AIR, 0.0);
    let long = play.at(0, on(69)).run(table::<Woodwind>(), 480_000).0;
    let seconds: Vec<&[f32]> = long[48_000..].chunks(48_000).collect();
    let cents: Vec<f32> = seconds.iter().map(|second| cents_from(second, 440.0)).collect();
    assert!(cents.iter().all(|cents| cents.abs() <= 15.0), "{cents:?}");
    assert!(cents.iter().any(|other| *other != cents[0]), "{cents:?}");
    let levels: Vec<f32> = long[48_000..].chunks(4800).map(loudness).collect();
    let (most, least) = (levels.iter().copied().fold(0.0, f32::max), levels.iter().copied().fold(1.0, f32::min));
    assert!((0.3..6.0).contains(&db_over(most, least)), "{} dB", db_over(most, least));
}

#[test]
fn a_ninth_blown_note_takes_the_voice_of_the_oldest_without_a_click() {
    let mut play = woodwind(wind::FLUTE).set(wind::AIR, 0.0);
    for key in 0..9 {
        play = play.at(4800 * key as usize, blown_at(60 + 2 * key, 0.5));
    }
    // The ninth starts at 38 400 frames.
    let sound = play.run(table::<Woodwind>(), 96_000).0;
    let (before, after) = (&sound[28_800..38_400], &sound[48_000..]);
    let first = level_at(before, hz_of(60));
    assert!(first > 0.05, "eight notes sound at once: {first}");
    assert!(level_at(after, hz_of(60)) < 0.1 * first, "the ninth took the first: {}", level_at(after, hz_of(60)));
    assert!(level_at(after, hz_of(76)) > 0.5 * first, "{}", level_at(after, hz_of(76)));
    assert!(biggest_step(&sound[38_400..43_200]) < 2.0 * biggest_step(before));
}

#[test]
fn a_cut_and_a_pan_reach_a_blown_note() {
    let cut = event(NOTE_CUT, 65, 65, 0.0);
    let sound = brass(wind::TRUMPET).at(0, on(65)).at(24_000, cut).run(table::<Brass>(), 48_000).0;
    assert!(peak(&sound[19_200..24_000]) > 0.3);
    assert_eq!(peak(&sound[24_480..]), 0.0, "silent 10 ms later");
    assert!(biggest_step(&sound[24_000..]) <= biggest_step(&sound[19_200..24_000]));

    let to_the_right = event(NOTE_PAN, 65, 65, 1.0);
    let (left, right) = brass(wind::TRUMPET).at(0, on(65)).at(0, to_the_right).run(table::<Brass>(), 24_000);
    assert!(peak(&left) == 0.0 && peak(&right) > 0.3);
}

#[test]
fn the_wind_instruments_are_as_loud_as_each_other_at_their_loudest() {
    for (table, instrument, key) in every_wind() {
        let level = db_over(loudness(&held(blown(table, instrument).set(wind::AIR, 0.0), table, key, 1.0)), 1.0);
        assert!((level + 3.0).abs() < 0.3, "instrument {instrument}: {level} dB");
    }
}

#[test]
fn every_preset_of_the_woodwind_and_of_the_brass_plays_a_note() {
    for table in [table::<Woodwind>(), table::<Brass>()] {
        for preset in table.presets.as_slice() {
            let sound = preset_of(table, preset.name.as_str()).at(0, on(60)).run(table, 24_000).0;
            assert!(loudness(&sound[12_000..]) > 0.02, "{}", preset.name.as_str());
        }
    }
    let names = |table: &'static ModuleTable| -> Vec<&str> {
        table.presets.as_slice().iter().map(|p| p.name.as_str()).collect()
    };
    assert!(
        ["Flute", "Piccolo", "Oboe", "Cor anglais", "Clarinet", "Bass clarinet", "Bassoon"]
            .iter()
            .all(|name| names(table::<Woodwind>()).contains(name))
    );
    assert!(["Trumpet", "French horn", "Trombone", "Tuba"].iter().all(|name| names(table::<Brass>()).contains(name)));
}

// ---- Timpani: the kettledrums of the tuned percussion

/// Kettledrums at full volume, with felt mallets, struck where a player strikes them. They
/// have no sub-bass here: what is measured is the skin.
fn drums_of_the_orchestra() -> Play<'static> {
    let play = bars(bars::TIMPANI).set(bars::MALLET, 0.4).set(bars::AT, 0.75);
    play.set(bars::TUBE, 0.0)
}

fn kettle_for(play: Play, frames: usize) -> Vec<f32> {
    play.run(table::<Bars>(), frames).0
}

/// The D below the C below middle C, and the A above it, which is 110 Hz.
const LOW_D: i32 = 38;
const LOW_A: i32 = 45;
/// A kettledrum sounds an octave under its key. These keys play that D, a low note of the
/// largest drum, and that A.
const DRUM_D: i32 = LOW_D + 12;
const DRUM_A: i32 = LOW_A + 12;

/// The pitch of the kettledrum that a key plays.
fn drum_hz(key: i32) -> f32 {
    0.5 * hz_of(key)
}

#[test]
fn a_kettledrum_is_silent_until_a_note_and_sounds_at_the_pitch_of_the_note() {
    let (left, right) = drums_of_the_orchestra().at(4800, on(DRUM_A)).run(table::<Bars>(), 52_800);
    assert_eq!(peak(&left[..4800]), 0.0);
    let ring = &left[4800..];
    assert!(level_at(ring, 110.0) > 0.02, "{}", level_at(ring, 110.0));
    assert!(cents_from(ring, 110.0).abs() <= 1.0);
    assert_eq!(left, right, "a note starts in the middle");
    let tuned = kettle_for(drums_of_the_orchestra().at(0, Event { pitch: 216.0, ..on(DRUM_A) }), 48_000);
    assert!(level_at(&tuned, 108.0) > 5.0 * level_at(&tuned, 112.0));
}

#[test]
fn a_kettledrum_sounds_an_octave_under_its_key_and_a_bar_sounds_at_its_key() {
    // The key of the A that is 220 Hz.
    let drum = kettle_for(drums_of_the_orchestra().at(0, on(57)), 48_000);
    assert!(level_at(&drum, 110.0) > 0.02 && cents_from(&drum, 110.0).abs() <= 1.0, "the note of the drum is 110 Hz");
    // A drum has no tone at twice its key. What it has near its key is its own octave, which is fainter.
    assert!(level_at(&drum, 440.0) < 0.001 * level_at(&drum, 110.0));
    assert!(level_at(&drum, 110.0) > 2.0 * level_at(&drum, 220.0));
    let bar = struck_for(bars(bars::MARIMBA).at(0, on(57)), 48_000);
    assert!(level_at(&bar, 220.0) > 20.0 * level_at(&bar, 110.0), "the note of the bar is 220 Hz");
}

#[test]
fn a_kettledrum_has_a_fifth_an_octave_and_a_tenth_over_its_note_and_that_gives_it_a_pitch() {
    let sound = kettle_for(drums_of_the_orchestra().at(0, on(DRUM_A)), 48_000);
    let over =
        |times: f32| db_over(level_at(&sound[2400..26_400], 110.0 * times), level_at(&sound[2400..26_400], 110.0));
    // The skin with two, three and four lines across it that stay still. Each is fainter
    // than the one under it.
    let (fifth, octave, tenth) = (over(1.51), over(1.99), over(2.44));
    assert!((-10.0..-4.0).contains(&fifth), "{fifth} dB");
    assert!((-17.0..-10.0).contains(&octave), "{octave} dB");
    assert!((-32.0..-18.0).contains(&tenth), "{tenth} dB");
    // Nothing is where a string or a tube has its overtones.
    assert!(over(3.0) < -30.0 && over(1.25) < -30.0, "{} and {}", over(3.0), over(1.25));
}

#[test]
fn the_overtones_of_a_kettledrum_die_away_before_its_note_so_that_it_does_not_ring_as_metal_does() {
    let sound = kettle_for(drums_of_the_orchestra().at(0, on(DRUM_A)), 144_000);
    // How many dB a tone falls from the start to one second on.
    let falls = |times: f32| {
        let at = |from: usize| level_at(&sound[from..from + 24_000], 110.0 * times);
        db_over(at(2400), at(48_000))
    };
    let (note, fifth, octave) = (falls(1.0), falls(1.51), falls(1.99));
    assert!(fifth > note + 5.0 && octave > fifth + 5.0, "{note} dB, {fifth} dB and {octave} dB");
    // From one second on, what is left is the note: the fifth is far under it, and the rest is gone.
    let left =
        |times: f32| db_over(level_at(&sound[48_000..72_000], 110.0 * times), level_at(&sound[48_000..72_000], 110.0));
    assert!(left(1.51) < -12.0 && left(1.99) < -25.0, "{} dB and {} dB", left(1.51), left(1.99));
    assert!(left(2.44) < -40.0 && left(2.89) < -40.0, "{} dB and {} dB", left(2.44), left(2.89));
}

#[test]
fn a_lower_kettledrum_rings_for_longer_and_the_ring_setting_makes_it_longer_still() {
    let left = |play: Play, hz: f32| {
        let sound = kettle_for(play, 144_000);
        db_over(level_at(&sound[96_000..120_000], hz), level_at(&sound[2400..26_400], hz))
    };
    let low = left(drums_of_the_orchestra().at(0, on(DRUM_D)), drum_hz(DRUM_D));
    let high = left(drums_of_the_orchestra().at(0, on(69)), drum_hz(69));
    assert!(low > high + 10.0, "{low} dB and {high} dB are left two seconds on");
    let long = left(drums_of_the_orchestra().set(bars::RING, 2.0).at(0, on(69)), drum_hz(69));
    assert!(long > high + 10.0, "{long} dB");
}

#[test]
fn struck_in_its_middle_a_kettledrum_gives_a_thump_with_almost_no_note() {
    let at = |place: f32| kettle_for(drums_of_the_orchestra().set(bars::AT, place).at(0, on(DRUM_A)), 96_000);
    let (middle, usual) = (at(0.0), at(0.75));
    // The thump is under the note, at 0.85 times its pitch. It is all there is, and it is gone at once.
    let thump = |from: usize| level_at(&middle[from..from + 4800], 110.0 * 0.85);
    assert!(thump(0) > 0.05 && thump(24_000) < 0.01 * thump(0), "{} then {}", thump(0), thump(24_000));
    let note = |sound: &[f32]| level_at(&sound[24_000..48_000], 110.0);
    assert!(note(&middle) < 0.01 * note(&usual), "{} and {}", note(&middle), note(&usual));
    assert!(loudness(&middle[24_000..48_000]) < 0.05 * loudness(&usual[24_000..48_000]), "nothing rings");

    // Close to the edge the note is thin: there is less of it, and more of what is high.
    let edge = at(1.0);
    let twelfth = |sound: &[f32]| db_over(level_at(&sound[..24_000], 110.0 * 2.89), level_at(&sound[..24_000], 110.0));
    assert!(loudness(&edge[..24_000]) < 0.5 * loudness(&usual[..24_000]));
    assert!(twelfth(&edge) > twelfth(&usual) + 3.0, "{} dB and {} dB", twelfth(&edge), twelfth(&usual));
}

#[test]
fn a_harder_mallet_and_a_harder_stroke_make_a_kettledrum_brighter() {
    let twelfth = |sound: &[f32]| db_over(level_at(&sound[..24_000], 110.0 * 2.89), level_at(&sound[..24_000], 110.0));
    let with = |mallet: f32| kettle_for(drums_of_the_orchestra().set(bars::MALLET, mallet).at(0, on(DRUM_A)), 24_000);
    let (soft, hard) = (with(0.0), with(0.9));
    assert!(twelfth(&hard) > twelfth(&soft) + 6.0, "{} dB and {} dB", twelfth(&hard), twelfth(&soft));

    let struck = |velocity: f32| kettle_for(drums_of_the_orchestra().at(0, blown_at(DRUM_A, velocity)), 24_000);
    let (soft, hard) = (struck(0.25), struck(1.0));
    let louder = db_over(loudness(&hard), loudness(&soft));
    assert!((louder - 12.0).abs() < 3.0, "four times as hard is about four times as loud: {louder} dB");
    // The softer stroke is darker: it loses more of an overtone the higher that is.
    let fifth = |sound: &[f32]| db_over(level_at(&sound[..24_000], 110.0 * 1.51), level_at(&sound[..24_000], 110.0));
    let (of_fifth, of_twelfth) = (fifth(&hard) - fifth(&soft), twelfth(&hard) - twelfth(&soft));
    assert!((4.0..8.0).contains(&of_fifth), "{of_fifth} dB less of the fifth");
    assert!((15.0..23.0).contains(&of_twelfth), "{of_twelfth} dB less of the twelfth");
}

/// A roll on a drum that is tuned to `hz`: so many strokes, one every fifteenth of a second.
fn roll(hz: f64, strokes: usize, frames: usize) -> Vec<f32> {
    let stroke = Event { pitch: 2.0 * hz, ..blown_at(DRUM_D, 0.5) };
    let play = (0..strokes).fold(drums_of_the_orchestra(), |play, number| play.at(3200 * number, stroke));
    kettle_for(play, frames)
}

#[test]
fn a_second_stroke_on_a_kettledrum_that_rings_adds_to_its_ring_as_in_a_roll() {
    // The half second of ring that is left after the last of so many strokes.
    let left = |hz: f64, strokes: usize| {
        let last = 3200 * (strokes - 1);
        loudness(&roll(hz, strokes, last + 26_400)[last + 2400..])
    };
    // On eight drums, a tone apart. On the whole a roll of 30 strokes leaves more than one stroke does.
    let more: Vec<f32> =
        (0..8).map(|drum| 70.0 * 2f64.powf(drum as f64 / 6.0)).map(|hz| left(hz, 30) / left(hz, 1)).collect();
    let mean = more.iter().sum::<f32>() / 8.0;
    assert!((1.3..3.0).contains(&mean), "{mean} times: {more:?}");

    // The strokes of a roll all go to one skin. Another drum that rang before the roll
    // rings through it: a ninth stroke does not take its voice.
    let play = drums_of_the_orchestra().at(0, on(DRUM_A));
    let play = (1..=12).fold(play, |play, stroke| play.at(2000 * stroke, on(DRUM_D)));
    let sound = kettle_for(play, 48_000);
    let alone = kettle_for(drums_of_the_orchestra().at(0, on(DRUM_A)), 48_000);
    let a = |sound: &[f32]| level_at(&sound[26_000..48_000], 110.0 * 1.51);
    assert!((db_over(a(&sound), a(&alone))).abs() < 3.0, "{} dB", db_over(a(&sound), a(&alone)));
}

#[test]
fn a_roll_is_about_as_loud_on_one_drum_as_on_another() {
    // Strokes that fell just as the song places them would all meet the skin at the same
    // place in its turn. With one every fifteenth of a second they would all push a skin
    // of 75 Hz on, and stop one of 70 Hz or of 80 Hz. The hands of a player are not that
    // even, and neither are these: a stroke on a skin that rings is a moment late, by chance.
    let loud = |hz: f64| db_over(loudness(&roll(hz, 63, 201_600)[48_000..]), 1.0);
    let (low, middle, high) = (loud(70.0), loud(75.0), loud(80.0));
    assert!((middle - low).abs() < 3.0 && (middle - high).abs() < 3.0, "{low} dB, {middle} dB and {high} dB");

    // The first stroke on a drum is not late.
    let first = roll(75.0, 1, 480);
    assert!(peak(&first[..48]) > 0.0);
}

#[test]
fn letting_go_of_the_key_lets_a_kettledrum_ring_or_stops_it_with_a_hand() {
    let let_go = |key_up: f32| {
        let play = drums_of_the_orchestra().set(bars::KEY_UP, key_up).at(0, on(DRUM_D)).at(12_000, off(DRUM_D));
        kettle_for(play, 48_000)
    };
    let (rings, damped) = (let_go(bars::RINGS_ON), let_go(bars::DAMPS));
    assert_eq!(rings[..12_000], damped[..12_000]);
    assert!(loudness(&rings[24_000..36_000]) > 0.2 * loudness(&rings[..12_000]));
    assert!(loudness(&damped[24_000..36_000]) < 0.001 * loudness(&damped[..12_000]));
    assert!(biggest_step(&damped[12_000..]) <= biggest_step(&damped[6000..12_000]), "without a click");

    // Every note is stopped when the song stops, whatever the switch says.
    let stopped =
        kettle_for(drums_of_the_orchestra().at(0, on(DRUM_D)).at(12_000, event(ALL_NOTES_OFF, 0, 0, 0.0)), 48_000);
    assert!(loudness(&stopped[24_000..36_000]) < 0.001 * loudness(&stopped[..12_000]));
}

#[test]
fn a_cut_and_a_pan_reach_a_kettledrum() {
    let cut = event(NOTE_CUT, DRUM_D as u32, DRUM_D, 0.0);
    let sound = kettle_for(drums_of_the_orchestra().at(0, on(DRUM_D)).at(12_000, cut), 24_000);
    assert!(peak(&sound[9600..12_000]) > 0.1);
    assert_eq!(peak(&sound[12_480..]), 0.0, "silent 10 ms later");
    assert!(biggest_step(&sound[12_000..]) <= biggest_step(&sound[9600..12_000]));

    // A second stroke waits a moment before it meets the skin. One that still waits when the
    // drum is cut never meets it.
    let cut = event(NOTE_CUT, 69, 69, 0.0);
    let only_cut = kettle_for(drums_of_the_orchestra().at(0, on(69)).at(4800, cut), 9600);
    let struck_and_cut = drums_of_the_orchestra().at(0, on(69)).at(4800, on(69)).at(4800, cut);
    assert_eq!(kettle_for(struck_and_cut, 9600), only_cut);

    let to_the_left = event(NOTE_PAN, DRUM_D as u32, DRUM_D, -1.0);
    let (left, right) = drums_of_the_orchestra().at(0, on(DRUM_D)).at(0, to_the_left).run(table::<Bars>(), 24_000);
    assert!(peak(&left) > 0.3 && peak(&right) == 0.0);

    // How hard a skin was struck is in what it does. A new volume for a drum that rings
    // changes nothing: the next stroke has it.
    let rings = kettle_for(drums_of_the_orchestra().at(0, on(DRUM_D)), 24_000);
    let softer = event(NOTE_VOLUME, DRUM_D as u32, DRUM_D, 0.25);
    assert_eq!(kettle_for(drums_of_the_orchestra().at(0, on(DRUM_D)).at(12_000, softer), 24_000), rings);
}

#[test]
fn the_tube_setting_gives_a_kettledrum_a_sub_bass_an_octave_under_its_note() {
    let with = |sub: f32, at: f32| {
        kettle_for(drums_of_the_orchestra().set(bars::TUBE, sub).set(bars::AT, at).at(0, on(DRUM_A)), 48_000)
    };
    let level = |sound: &[f32], times: f32| level_at(&sound[2400..26_400], 110.0 * times);
    // How many dB the tone an octave under the note is under the note itself.
    let under = |sound: &[f32]| db_over(level(sound, 0.5), level(sound, 1.0));
    let (none, usual, most) = (with(0.0, 0.75), with(0.5, 0.75), with(1.0, 0.75));
    assert!(under(&none) < -30.0, "with the setting at 0 there is none: {} dB", under(&none));
    assert!((-8.5..-6.0).contains(&under(&usual)), "a new module has some: {} dB", under(&usual));
    assert!((under(&most) - under(&usual) - 6.0).abs() < 1.0, "and at 1 twice as much: {} dB", under(&most));
    // It rings as long as the note: a second on, it is as far under the note as it was.
    let later = |sound: &[f32], times: f32| level_at(&sound[36_000..], 110.0 * times);
    let under_later = db_over(later(&most, 0.5), later(&most, 1.0));
    assert!((under_later - under(&most)).abs() < 2.0, "{under_later} dB then, {} dB at first", under(&most));
    // The note and what is over it are as they are without it.
    for times in [1.0, 1.51, 1.99, 2.44] {
        let changed = db_over(level(&most, times), level(&none, times));
        assert!(changed.abs() < 0.5, "{times} times the note: {changed} dB");
    }
    // It goes with the note. In the middle of the skin, where there is no note, there is none of it.
    assert!(level(&with(1.0, 0.0), 0.5) < 0.01 * level(&most, 0.5));
}

#[test]
fn a_bar_that_rings_goes_on_as_it_was_when_a_kettledrum_is_struck_on_its_key() {
    // The bar is on the voice that a kettledrum on the same key had before it, and was cut on.
    let cut = event(NOTE_CUT, 69, 69, 0.0);
    let drum_then_bar = || {
        let drum = bars(bars::TIMPANI).set(bars::AT, 0.75).at(0, on(69)).at(1200, cut);
        drum.turn(2400, bars::TYPE, bars::GLOCKENSPIEL).at(4800, on(69))
    };
    let alone = struck_for(drum_then_bar(), 48_000);
    let both = struck_for(drum_then_bar().turn(7200, bars::TYPE, bars::TIMPANI).at(9600, on(69)), 48_000);
    assert_eq!(both[..9600], alone[..9600]);
    // A glockenspiel has an overtone at 2.756 times its note. A kettledrum has one at 1.51
    // times its own note, which is an octave under the key.
    let of_the_bar = |sound: &[f32]| level_at(&sound[9600..], 440.0 * 2.756);
    let of_the_skin = |sound: &[f32]| level_at(&sound[9600..], 220.0 * 1.51);
    let changed = db_over(of_the_bar(&both), of_the_bar(&alone));
    assert!(changed.abs() < 0.5, "the bar rings on: {changed} dB");
    assert!(of_the_skin(&both) > 0.02 && of_the_skin(&alone) < 0.002, "and a kettledrum is struck beside it");
}

#[test]
fn a_bar_that_is_struck_after_a_kettledrum_was_cut_is_a_bar_again() {
    // A new volume for a note that sounds changes a bar. It does not change a skin.
    let softer = event(NOTE_VOLUME, 69, 69, 0.25);
    let bar = |play: Play<'static>| struck_for(play.at(9600, on(69)).at(14_400, softer), 48_000);
    let alone = bar(bars(bars::MARIMBA));
    let cut = event(NOTE_CUT, DRUM_A as u32, DRUM_A, 0.0);
    let after = bar(bars(bars::TIMPANI).at(0, on(DRUM_A)).at(2400, cut).turn(4800, bars::TYPE, bars::MARIMBA));
    assert_eq!(after[9600..], alone[9600..]);
    assert!(peak(&alone[14_500..]) < 0.3 * peak(&alone[9600..14_400]), "the new volume is heard");
}

#[test]
fn the_presets_of_the_tuned_percussion_are_kettledrums_with_other_mallets_and_one_that_a_hand_damps() {
    let names: Vec<&str> = table::<Bars>().presets.as_slice().iter().map(|preset| preset.name.as_str()).collect();
    let timpani =
        ["felt mallets", "soft mallets", "wooden sticks", "damped by hand"].map(|with| format!("Timpani, {with}"));
    assert_eq!(names, timpani);
    // A key that is held for a tenth of a second.
    let played = |name: &str| {
        let play = preset_of(table::<Bars>(), name).set(bars::VOLUME, 0.0).at(0, on(DRUM_A)).at(4800, off(DRUM_A));
        kettle_for(play, 48_000)
    };
    let [felt, soft, wood, damped] = timpani.each_ref().map(|name| played(name));
    for (name, sound) in names.iter().zip([&felt, &soft, &wood, &damped]) {
        assert!(loudness(&sound[..4800]) > 0.02, "{name}");
        let (note, fifth) = (level_at(&sound[..4800], 110.0), level_at(&sound[..4800], 110.0 * 1.51));
        assert!(fifth > 0.25 * note, "{name}: a skin has an overtone a fifth over its note");
    }
    // A harder mallet brings out more of the highest overtone, a twelfth over the note.
    let twelfth = |sound: &[f32]| db_over(level_at(&sound[..24_000], 110.0 * 2.89), level_at(&sound[..24_000], 110.0));
    let high = [&soft, &felt, &wood].map(|sound| twelfth(sound));
    assert!(high[0] + 3.0 < high[1] && high[1] + 0.5 < high[2], "soft, felt and wood: {high:?} dB");
    assert_eq!(damped[..4800], felt[..4800]);
    assert!(loudness(&damped[24_000..]) < 0.01 * loudness(&felt[24_000..]), "the hand stops the skin");
}

// ---- Steelpan: the last type of the tuned percussion

/// A steelpan at full volume. Its note is 480 Hz, so that a wave of it is 100 frames long:
/// a stretch of whole waves then says how loud the note and each overtone are in it.
fn pan_note(play: Play<'static>, velocity: f32) -> Vec<f32> {
    let note = Event { pitch: 480.0, ..event(NOTE_ON, 69, 69, velocity) };
    struck_for(play.at(0, note), 24_000)
}

fn steelpan() -> Play<'static> {
    bars(bars::STEELPAN)
}

#[test]
fn a_steelpan_is_silent_until_a_note_and_has_the_octave_and_the_twelfth_of_the_note_in_tune() {
    let (left, right) = steelpan().at(4800, Event { pitch: 480.0, ..on(69) }).run(table::<Bars>(), 28_800);
    assert_eq!(peak(&left[..4800]), 0.0);
    assert_eq!(left, right, "a note starts in the middle");
    let (sound, note) = (&left[4800..], level_at(&left[4800..], 480.0));
    assert!(note > 0.02, "{note}");
    let (octave, twelfth) = (overtone(sound, 480.0, 2.0), overtone(sound, 480.0, 3.0));
    assert!(octave > 0.2 && twelfth > 0.05, "the tuner gives a note its octave and its twelfth: {octave}, {twelfth}");
    // A plain plate of steel, as in a glockenspiel, has its first overtone at 2.756 times the note.
    assert!(overtone(sound, 480.0, 2.756) < 0.02, "it does not clang as a plate does");
    // One note at full strength, at the volume of a new module: four of them do not clip.
    let new = Play::new(table::<Bars>()).set(bars::TYPE, bars::STEELPAN).at(0, on(69)).run(table::<Bars>(), 24_000).0;
    assert!((0.2..0.5).contains(&peak(&new)), "{}", peak(&new));
}

#[test]
fn the_octave_of_a_steelpan_note_grows_for_a_moment_after_the_stroke() {
    // How loud a tone is in the first fiftieth of a second, and around a twentieth of a second in.
    let grows = |sound: &[f32], hz: f32| db_over(level_at(&sound[2000..3000], hz), level_at(&sound[..1000], hz));
    let pan = pan_note(steelpan(), 1.0);
    let (note, octave, twelfth) = (grows(&pan, 480.0), grows(&pan, 960.0), grows(&pan, 1440.0));
    assert!(note < 0.0, "the note itself only dies away: {note} dB");
    assert!(octave > 3.0 && twelfth > 2.0, "the octave and the twelfth bloom: {octave} and {twelfth} dB");
    // The first overtone of a marimba is two octaves up, and it is loudest at the stroke.
    let marimba = pan_note(bars(bars::MARIMBA).set(bars::AT, 1.0), 1.0);
    assert!(grows(&marimba, 1920.0) < -3.0, "{}", grows(&marimba, 1920.0));
    // Half a second later the bloom is over, and the note is what is left.
    assert!(overtone(&pan[20_000..], 480.0, 2.0) < 0.5 * overtone(&pan[2000..3000], 480.0, 2.0));
}

#[test]
fn a_steelpan_that_is_struck_harder_has_more_of_its_octave_and_its_twelfth() {
    // The mallet is as hard as it can be for both strokes: what changes is the steel.
    let pan = |velocity: f32| pan_note(steelpan().set(bars::MALLET, 1.0), velocity)[2000..4000].to_vec();
    let (gently, firmly) = (pan(0.3), pan(1.0));
    let (octave, twelfth) = (|sound: &[f32]| overtone(sound, 480.0, 2.0), |sound: &[f32]| overtone(sound, 480.0, 3.0));
    assert!(octave(&firmly) > 1.4 * octave(&gently), "{} and {}", octave(&firmly), octave(&gently));
    assert!(twelfth(&firmly) > 2.0 * twelfth(&gently), "{} and {}", twelfth(&firmly), twelfth(&gently));
    // A vibraphone that is struck harder with the same mallet is louder, and no brighter.
    let vibes = |velocity: f32| {
        let play = bars(bars::VIBRAPHONE).set(bars::MOTOR, 0.0).set(bars::MALLET, 1.0).set(bars::AT, 1.0);
        overtone(&pan_note(play, velocity)[2000..4000], 480.0, 4.0)
    };
    assert!(vibes(1.0) < 1.3 * vibes(0.3), "{} and {}", vibes(1.0), vibes(0.3));
}

#[test]
fn a_note_of_a_steelpan_is_plain_in_its_middle_and_has_the_most_of_its_overtones_at_its_edge() {
    let struck = |at: f32| pan_note(steelpan().set(bars::AT, at), 1.0)[2000..4000].to_vec();
    let (middle, edge) = (struck(0.0), struck(1.0));
    assert!(level_at(&middle, 480.0) > 1.5 * level_at(&edge, 480.0), "the note itself is loudest in the middle");
    let octave = |sound: &[f32]| overtone(sound, 480.0, 2.0);
    assert!(octave(&edge) > 4.0 * octave(&middle), "{} and {}", octave(&edge), octave(&middle));
}

#[test]
fn the_tube_setting_of_a_steelpan_is_how_much_the_notes_beside_a_note_ring_with_it() {
    // On a pan the notes beside a note are a fourth and a fifth above it: 640.7 and 719.2 Hz here.
    let with = |tube: f32| pan_note(steelpan().set(bars::TUBE, tube), 1.0)[4800..].to_vec();
    let (none, all) = (with(0.0), with(1.0));
    for beside in [640.7, 719.2] {
        let (quiet, rings) = (level_at(&none, beside), level_at(&all, beside));
        assert!(rings > 0.005 && rings > 5.0 * quiet, "{beside} Hz: {quiet} and {rings}");
    }
    // The note itself is as loud as it was: a pan has no tube that sounds it.
    let changed = db_over(level_at(&all, 480.0), level_at(&none, 480.0));
    assert!(changed.abs() < 0.2, "{changed} dB");
}

#[test]
fn a_low_note_of_a_steelpan_rings_for_longer_than_a_high_one_and_a_cut_and_a_damper_stop_it() {
    // How many dB a note falls in a quarter of a second.
    let falls = |key: i32| {
        let sound = struck_for(steelpan().set(bars::TUBE, 0.0).at(0, on(key)), 24_000);
        db_over(level_at(tenth(&sound, 0.02), hz_of(key)), level_at(tenth(&sound, 0.27), hz_of(key)))
    };
    let (low, high) = (falls(57), falls(81));
    assert!(high > 2.0 * low, "the A below middle C falls by {low} dB and the A two octaves over it by {high} dB");

    let rings = struck_for(steelpan().at(0, on(69)).at(4800, off(69)), 24_000);
    let damped = struck_for(steelpan().set(bars::KEY_UP, bars::DAMPS).at(0, on(69)).at(4800, off(69)), 24_000);
    assert!(loudness(&rings[14_400..]) > 0.002 && loudness(&damped[14_400..]) < 0.02 * loudness(&rings[14_400..]));
    let cut = struck_for(steelpan().at(0, on(69)).at(4800, event(NOTE_CUT, 69, 69, 0.0)), 24_000);
    assert_eq!(peak(&cut[5300..]), 0.0, "a cut note is silent in a few thousandths of a second");
}

// ---- Drone

/// A drone where nothing moves by itself, with pure tones that are all there in a moment.
/// Each test turns on the one thing that it measures. The two sines of each tone are 1 Hz
/// apart, so each tone swells once a second. The tests play the low A, which is 110 Hz.
fn plain_drone() -> Play<'static> {
    Play::new(table::<Drone>())
        .set(drone::TENSION, 0.0)
        .set(drone::LIGHT, 0.4)
        .set(drone::UNREST, 0.0)
        .set(drone::GRIT, 0.0)
        .set(drone::PATH, map::STILL)
        .set(drone::BEAT, 1.0)
        .set(drone::FADE_IN, 0.25)
        .set(drone::WIDTH, 0.0)
        .set(drone::VOLUME, 0.0)
}

fn seconds(count: f32) -> usize {
    (count * RATE as f32) as usize
}

/// What a drone gives at the left over a time in seconds.
fn drone_for(play: &Play, time: f32) -> Vec<f32> {
    play.run(table::<Drone>(), seconds(time)).0
}

/// What the parts of a drone read at a time in seconds.
fn read_at(play: &Play, time: f32) -> Vec<f32> {
    play.read.borrow()[seconds(time) / CHUNK].clone()
}

/// Where the sound was on the map at a time: how far across, which is its tension, and how
/// far up, which is its light.
fn on_the_map(play: &Play, time: f32) -> [f32; 2] {
    [read_at(play, time)[0], read_at(play, time)[1]]
}

/// The pitch, in Hz, and the level of each of the eight tones of the note in a voice.
fn tones_of(play: &Play, voice: usize, time: f32) -> Vec<[f32; 2]> {
    let from = map::READINGS + voice * tones::FOR_A_NOTE;
    read_at(play, time)[from..from + 2 * drone::TONES].as_chunks::<2>().0.to_vec()
}

/// How loud a tone of a drone is: its two sines are `gap` Hz apart, round `hz`.
fn pair_at(sound: &[f32], hz: f32, gap: f32) -> f32 {
    level_at(sound, hz - gap / 2.0) + level_at(sound, hz + gap / 2.0)
}

#[test]
fn a_drone_is_silent_until_a_note_and_then_sounds_pure_tones_at_octaves_of_the_note() {
    let sound = drone_for(&plain_drone().at(seconds(0.5), on(LOW_A)), 3.5);
    assert_eq!(peak(&sound[..seconds(0.5)]), 0.0);
    let steady = &sound[seconds(1.5)..];
    for times in [0.5, 1.0, 2.0, 4.0, 8.0] {
        assert!(pair_at(steady, 110.0 * times, 1.0) > 0.003, "{times}: {}", pair_at(steady, 110.0 * times, 1.0));
    }
    // Pure tones have no overtones, and nothing is between them.
    for times in [1.5, 3.0, 5.0, 6.0] {
        assert!(pair_at(steady, 110.0 * times, 1.0) < 0.001 * pair_at(steady, 110.0, 1.0), "{times}");
    }
}

#[test]
fn each_tone_of_a_drone_is_two_sines_that_swell_together_as_often_as_they_are_hz_apart() {
    // A note of 160 Hz, so that a twentieth of a second holds whole turns of every tone.
    // The highest tone of the note is alone at its pitch, 1280 Hz. Its level is taken in
    // each twentieth of a second. This gives how many twentieths there are from one time
    // it falls through half of its top level to the next.
    let apart = |beat: f32| -> Vec<usize> {
        let sound = drone_for(&plain_drone().set(drone::BEAT, beat).at(0, note_of(160.0, 1.0)), 9.0);
        let levels: Vec<f32> = sound[seconds(1.0)..].chunks(2400).map(|piece| level_at(piece, 1280.0)).collect();
        let half = levels.iter().copied().fold(0.0, f32::max) / 2.0;
        let falls: Vec<usize> = (1..levels.len()).filter(|&at| levels[at - 1] >= half && levels[at] < half).collect();
        falls.windows(2).map(|pair| pair[1] - pair[0]).collect()
    };
    // Half a Hz apart: it swells once in two seconds.
    let slow = apart(0.5);
    assert!(slow.len() >= 3 && slow.iter().all(|twentieths| (39..=41).contains(twentieths)), "{slow:?}");
    // 2 Hz apart: twice a second.
    let fast = apart(2.0);
    assert!(fast.len() >= 14 && fast.iter().all(|twentieths| *twentieths == 10), "{fast:?}");
}

#[test]
fn with_no_unrest_and_the_traveller_still_a_drone_is_the_same_half_a_minute_on() {
    let play = plain_drone().at(0, on(LOW_A));
    let sound = drone_for(&play, 32.0);
    // The tones swell once a second, so each second holds one swell of each.
    let (early, late) = (&sound[seconds(1.0)..seconds(2.0)], &sound[seconds(31.0)..]);
    assert!((loudness(late) / loudness(early) - 1.0).abs() < 0.001, "{} {}", loudness(late), loudness(early));
    let moved = early.iter().zip(late).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
    assert!(moved < 0.001 * peak(early), "the same wave: {moved}");
    for (then, now) in tones_of(&play, 0, 1.0).iter().zip(tones_of(&play, 0, 31.0)) {
        assert!((now[0] / then[0] - 1.0).abs() < 1e-5 && (now[1] / then[1] - 1.0).abs() < 1e-4, "{then:?} {now:?}");
    }
}

#[test]
fn unrest_makes_the_pitch_of_each_tone_drift_and_its_level_swell_and_more_of_it_makes_more() {
    // How far the highest tone gets from its pitch in ten seconds, in cents, and its lowest
    // level against its highest. The drift is fast here: two new aims a second.
    let moves = |unrest: f32| -> (f32, f32) {
        let play = plain_drone().set(drone::UNREST, unrest).set(drone::MOTION, 2.0).at(0, on(LOW_A));
        drone_for(&play, 10.0);
        let tone: Vec<[f32; 2]> = (10..100).map(|tenth| tones_of(&play, 0, tenth as f32 / 10.0)[7]).collect();
        let cents = tone.iter().map(|tone| (1200.0 * (tone[0] / 880.0).log2()).abs()).fold(0.0, f32::max);
        let levels = tone.iter().map(|tone| tone[1]);
        (cents, levels.clone().fold(f32::INFINITY, f32::min) / levels.fold(0.0, f32::max))
    };
    let (none, some, most) = (moves(0.0), moves(0.5), moves(1.0));
    assert!(none.0 < 0.01 && none.1 > 0.999, "{none:?}");
    // The most is half a semitone to each side, and a slow line can go a quarter over its aim.
    assert!(some.0 > 8.0 && some.0 < 32.0, "{some:?}");
    assert!(most.0 > 1.5 * some.0 && most.0 < 63.0, "{most:?}");
    assert!(some.1 < 0.85 && most.1 < 0.7 * some.1, "{some:?} {most:?}");
}

#[test]
fn tension_spreads_the_swells_of_the_eight_tones_and_unrest_the_rates_of_their_drift() {
    // What the ruler of rates reads: the gap of each pair, then the rate of each drift.
    let rates = |tension: f32, unrest: f32| -> (Vec<f32>, Vec<f32>) {
        let play = plain_drone().set(drone::TENSION, tension).set(drone::UNREST, unrest).set(drone::MOTION, 0.1);
        drone_for(&play, 0.1);
        let read = read_at(&play, 0.05);
        let from = map::READINGS + tones::READINGS;
        (read[from..from + rates::SPREAD].to_vec(), read[from + rates::SPREAD..from + rates::READINGS].to_vec())
    };
    let span = |rates: &[f32]| {
        [rates.iter().copied().fold(f32::INFINITY, f32::min), rates.iter().copied().fold(0.0, f32::max)]
    };
    let (gaps, drifts) = rates(0.0, 0.0);
    assert_eq!((span(&gaps), span(&drifts)), ([1.0, 1.0], [0.1, 0.1]), "all eight at the rate that is set");
    let (gaps, drifts) = rates(1.0, 1.0);
    let ([slow, fast], [slower, faster]) = (span(&gaps), span(&drifts));
    assert!((slow - 0.25).abs() < 0.001 && (fast - 4.0).abs() < 0.01, "from a quarter of it to four times it");
    assert!((slower - 0.025).abs() < 0.0001 && (faster - 0.4).abs() < 0.001);
}

/// How wide the band is in which the ear takes two tones as one sound, round a pitch, in Hz.
/// Tones a quarter of this apart grate the most.
fn critical_band(hz: f32) -> f32 {
    25.0 + 75.0 * (1.0 + 1.4 * (hz / 1000.0).powi(2)).powf(0.69)
}

/// The pitch of each of the eight tones of a drone on the low A, with the tension at one of
/// its seven places.
fn stack_at(place: usize) -> Vec<f32> {
    let play = plain_drone().set(drone::TENSION, place as f32 / 6.0).at(0, on(LOW_A));
    drone_for(&play, 0.2);
    tones_of(&play, 0, 0.1).iter().map(|tone| tone[0]).collect()
}

#[test]
fn each_step_of_tension_up_to_the_swarm_brings_more_tones_close_enough_to_grate() {
    // How many pairs of tones are at two pitches less than a quarter of a critical band apart.
    let grate = |place: usize| -> usize {
        let pitches = stack_at(place);
        let pairs = (0..8).flat_map(|low| (low + 1..8).map(move |high| (low, high)));
        let close = |low: f32, high: f32| high - low > 0.5 && high - low < critical_band((low + high) / 2.0) / 4.0;
        pairs.filter(|(low, high)| close(pitches[*low], pitches[*high])).count()
    };
    // One note in octaves, fifths, overtones, a minor chord, a tritone chord and the swarm.
    let pairs: Vec<usize> = (0..6).map(grate).collect();
    assert_eq!(pairs, [0, 0, 0, 1, 3, 28]);
}

#[test]
fn the_places_of_tension_are_fifths_overtones_a_minor_chord_a_tritone_chord_and_a_swarm() {
    // Each tone as so many times the pitch of the note.
    let times = |place: usize| -> Vec<f32> { stack_at(place).iter().map(|hz| hz / 110.0).collect() };
    let are = |place: usize, wanted: [f32; 8]| {
        let near = times(place).iter().zip(wanted).all(|(tone, wanted)| (tone / wanted - 1.0).abs() < 0.001);
        assert!(near, "{:?}", times(place));
    };
    // Octaves and fifths.
    are(1, [0.5, 1.0, 1.5, 2.0, 3.0, 4.0, 6.0, 8.0]);
    // The first eight overtones of the note.
    are(2, [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0]);
    // A minor third and a fifth over the note, and the same over its octaves.
    let third = 6.0 / 5.0;
    are(3, [1.0, third, 1.5, 2.0, 2.0 * third, 3.0, 4.0, 4.0 * third]);
    // A minor second and a tritone over the note, with a fifth and the octaves.
    let (second, tritone) = (16.0 / 15.0, 45.0 / 32.0);
    are(4, [1.0, second, tritone, 1.5, 2.0, 2.0 * second, 2.0 * tritone, 4.0]);
    // Eight tones a quarter of a tone apart.
    let swarm = times(5);
    assert!(swarm.windows(2).all(|pair| (pair[1] / pair[0] - 2f32.powf(1.0 / 24.0)).abs() < 0.002), "{swarm:?}");
}

#[test]
fn at_the_most_tension_the_tones_are_those_of_a_metal_bar_and_no_overtones_of_one_note() {
    let times: Vec<f32> = stack_at(6).iter().map(|hz| hz / 110.0).collect();
    for (tone, bar) in times.iter().zip([1.0, 1.378, 2.233, 2.702, 2.756, 4.467, 5.404, 8.933]) {
        assert!((tone - bar).abs() < 0.001, "{times:?}");
    }
}

#[test]
fn more_light_makes_a_drone_brighter_and_takes_its_low_tone_down() {
    // The tension is at the overtones of the note. The low tone is then alone at half the
    // pitch of the note, and it has no pair, so it does not swell.
    let lit = |light: f32| -> Vec<f32> {
        let play = plain_drone().set(drone::TENSION, 1.0 / 3.0).set(drone::LIGHT, light).at(0, on(LOW_A));
        drone_for(&play, 3.0)[seconds(1.0)..].to_vec()
    };
    let (dark, grey, bright) = (lit(0.0), lit(0.35), lit(1.0));
    let brighter = [brightness(&grey) / brightness(&dark), brightness(&bright) / brightness(&grey)];
    assert!(brighter[0] > 1.5 && brighter[1] > 1.5, "{brighter:?}");
    let falls = level_at(&bright, 55.0) / level_at(&dark, 55.0);
    assert!((20.0 * falls.log10() + 24.0).abs() < 1.5, "24 dB lower: {falls}");
}

#[test]
fn from_40_percent_of_light_up_a_noise_of_air_comes_in_at_the_pitches_of_the_tones() {
    // The tones come round again every two seconds. What is not the same in two pieces of
    // two seconds is the noise.
    let noise = |light: f32| -> (Vec<f32>, f32) {
        let sound = drone_for(&plain_drone().set(drone::LIGHT, light).at(0, on(LOW_A)), 5.0);
        let (one, other) = (&sound[seconds(1.0)..seconds(3.0)], &sound[seconds(3.0)..]);
        (one.iter().zip(other).map(|(a, b)| a - b).collect(), loudness(one))
    };
    let (none, tones) = noise(0.4);
    assert!(loudness(&none) < 0.001 * tones, "{} {tones}", loudness(&none));
    let (air, tones) = noise(1.0);
    assert!(loudness(&air) > 0.1 * tones, "{} {tones}", loudness(&air));
    // There is a tone at 440 Hz and none between 220 and 440 Hz.
    let around = |hz: f32| (-4..=4).map(|step| level_at(&air, hz + step as f32)).sum::<f32>();
    assert!(around(440.0) > 5.0 * around(311.0), "{} {}", around(440.0), around(311.0));
}

#[test]
fn grit_adds_overtones_to_tones_that_are_pure_without_it() {
    // 330 Hz is three times the pitch of the note. No pure tone of the drone is there.
    let third = |grit: f32| -> f32 {
        let sound = drone_for(&plain_drone().set(drone::GRIT, grit).at(0, on(LOW_A)), 3.0);
        let steady = &sound[seconds(1.0)..];
        (-3..=3).map(|step| level_at(steady, 330.0 + 0.5 * step as f32)).sum::<f32>() / pair_at(steady, 110.0, 1.0)
    };
    let (clean, some, most) = (third(0.0), third(0.5), third(1.0));
    assert!(clean < 0.001, "{clean}");
    assert!(some > 0.05 && most > 0.05, "{some} {most}");
}

#[test]
fn a_change_of_home_while_a_note_sounds_takes_the_beats_of_the_travel_setting_at_any_tempo() {
    // Four beats are two seconds at 120 beats a minute, and four seconds at 60.
    for (tempo, takes) in [(120.0, 2.0), (60.0, 4.0)] {
        let play = plain_drone().set(drone::TRAVEL, 4.0).at(0, on(LOW_A)).turn(seconds(1.0), drone::TENSION, 0.8);
        let play = Play { tempo, ..play };
        drone_for(&play, 1.5 + takes);
        let tension = |time: f32| on_the_map(&play, time)[0];
        assert_eq!(tension(0.9), 0.0);
        assert!((tension(1.0 + takes / 2.0) - 0.4).abs() < 0.01, "half way: {}", tension(1.0 + takes / 2.0));
        assert!(tension(0.9 + takes) < 0.79, "not there before: {}", tension(0.9 + takes));
        assert!((tension(1.05 + takes) - 0.8).abs() < 1e-4, "there: {}", tension(1.05 + takes));
    }
    // With no note sounding there is nothing to move slowly: the next note starts there.
    let play = plain_drone().set(drone::TRAVEL, 4.0).turn(seconds(1.0), drone::TENSION, 0.8);
    drone_for(&play, 1.2);
    assert_eq!(on_the_map(&play, 1.1)[0], 0.8);
}

#[test]
fn a_note_comes_in_over_the_beats_of_its_fade_in_and_goes_over_those_of_its_fade_out() {
    // Four beats are two seconds. The note is let go after six seconds.
    let play = plain_drone().set(drone::FADE_IN, 4.0).set(drone::FADE_OUT, 4.0);
    let play = play.at(0, on(LOW_A)).at(seconds(6.0), off(LOW_A));
    let sound = drone_for(&play, 9.0);
    let level = |time: f32| tones_of(&play, 0, time)[1][1];
    let full = level(5.9);
    assert!((level(1.0) / full - 0.25).abs() < 0.03, "half way in: {}", level(1.0) / full);
    assert!(level(1.9) < 0.95 * full, "not all there before: {}", level(1.9) / full);
    assert!((level(2.2) / full - 1.0).abs() < 0.001, "all there: {}", level(2.2) / full);
    assert!((level(7.0) / full - 0.25).abs() < 0.03, "half way out: {}", level(7.0) / full);
    // What is heard comes round every two seconds, with the low tone under the note.
    let heard = |from: f32| loudness(&sound[seconds(from)..seconds(from + 2.0)]);
    assert!(heard(0.0) < 0.5 * heard(4.0), "{}", heard(0.0) / heard(4.0));
    assert!((heard(2.2) / heard(4.0) - 1.0).abs() < 0.01, "{}", heard(2.2) / heard(4.0));
    // Once it has faded out there is nothing left of it, and nothing more to work out.
    assert_eq!(peak(&sound[seconds(8.3)..]), 0.0);
    assert_eq!(tones_of(&play, 0, 8.5)[1], [0.0, 0.0]);
}

#[test]
fn the_slide_effect_takes_a_sounding_drone_to_the_new_note_over_the_beats_of_its_glide() {
    // An octave up, over four beats, which are two seconds.
    let slide = event(NOTE_EFFECT, 57, drone::SLIDE as i32, 0.0);
    let play = plain_drone().set(drone::GLIDE, 4.0).at(0, on(LOW_A));
    let slid = play.at(seconds(1.0), slide).at(seconds(1.0), on(57));
    drone_for(&slid, 3.5);
    let pitch = |time: f32| tones_of(&slid, 0, time)[1][0];
    assert!((pitch(0.9) - 110.0).abs() < 0.01);
    assert!((pitch(2.0) / 110.0 - 2f32.sqrt()).abs() < 0.01, "half an octave up half way: {}", pitch(2.0));
    assert!((pitch(3.1) - 220.0).abs() < 0.01);
    assert_eq!(tones_of(&slid, 1, 3.1)[1][1], 0.0, "it is still one note");

    // With no slide effect the new note is a second note.
    let two = plain_drone().at(0, on(LOW_A)).at(seconds(1.0), on(57));
    drone_for(&two, 1.5);
    assert!((tones_of(&two, 0, 1.4)[1][0] - 110.0).abs() < 0.01 && (tones_of(&two, 1, 1.4)[1][0] - 220.0).abs() < 0.01);
}

#[test]
fn the_endless_slide_takes_every_tone_down_an_octave_in_its_beats_and_brings_it_back_at_the_top() {
    // An octave in four beats, which are two seconds.
    let play = plain_drone().set(drone::SLIDES, drone::DOWN).set(drone::SLIDE_TIME, 4.0).at(0, on(LOW_A));
    let sound = drone_for(&play, 11.0);
    for time in [1.0, 2.5, 4.0] {
        for (now, later) in tones_of(&play, 0, time).iter().zip(tones_of(&play, 0, time + 1.0)) {
            // Half an octave down a second later. A tone that left at the bottom is four
            // octaves over that.
            let octaves = (later[0] / now[0]).log2();
            assert!((octaves + 0.5).abs() < 0.01 || (octaves - 3.5).abs() < 0.01, "{octaves}");
        }
    }
    // The tones are kept from half the pitch of the note to eight times it, and a tone is
    // silent where it leaves and where it comes back.
    for tenth in 10..100 {
        let tones = tones_of(&play, 0, tenth as f32 / 10.0);
        let loudest = tones.iter().map(|tone| tone[1]).fold(0.0, f32::max);
        assert!(tones.iter().all(|tone| (54.9..880.1).contains(&tone[0])), "{tones:?}");
        let at_an_end = tones.iter().filter(|tone| tone[0] < 56.0 || tone[0] > 865.0);
        assert!(at_an_end.clone().all(|tone| tone[1] < 0.1 * loudest), "{tones:?}");
    }
    // It never arrives: it is as loud and as bright in every second, three octaves on too.
    let heard: Vec<&[f32]> = sound[seconds(2.0)..seconds(10.0)].chunks(seconds(1.0)).collect();
    for second in &heard {
        assert!(
            (loudness(second) / loudness(heard[0]) - 1.0).abs() < 0.15,
            "{}",
            loudness(second) / loudness(heard[0])
        );
        let brighter = brightness(second) / brightness(heard[0]);
        assert!((0.7..1.4).contains(&brighter), "{brighter}");
    }
}

/// A drone with no note, whose path on the map takes two seconds for a turn, and how far
/// from its home in the middle of the map it is at each tenth of a second for half a minute.
fn path_from_home(path: f32, reach: f32) -> Vec<f32> {
    let play = plain_drone().set(drone::TENSION, 0.5).set(drone::LIGHT, 0.5).set(drone::PATH, path);
    let play = play.set(drone::REACH, reach).set(drone::CYCLE, 4.0);
    drone_for(&play, 30.1);
    let from_home = |[across, up]: [f32; 2]| (across - 0.5).hypot(up - 0.5);
    (1..300).map(|tenth| from_home(on_the_map(&play, tenth as f32 / 10.0))).collect()
}

#[test]
fn the_traveller_stays_at_home_or_goes_round_it_at_its_reach_or_wanders_no_further_than_that() {
    assert!(path_from_home(map::STILL, 0.2).iter().all(|far| *far == 0.0));
    assert!(path_from_home(map::CIRCLE, 0.2).iter().all(|far| (far - 0.2).abs() < 0.001));
    let wanders = path_from_home(map::WANDER, 0.2);
    let furthest = wanders.iter().copied().fold(0.0, f32::max);
    assert!(furthest <= 0.2001 && furthest > 0.15, "it goes most of the way, and no further: {furthest}");
    let nearest = wanders.iter().copied().fold(1.0, f32::min);
    assert!(nearest < 0.05, "and it comes back near home: {nearest}");
    let wider = path_from_home(map::WANDER, 0.4).iter().copied().fold(0.0, f32::max);
    assert!((wider / furthest - 2.0).abs() < 0.01, "twice the reach is twice as far: {wider}");
}

#[test]
fn a_circle_comes_back_to_the_same_place_after_the_beats_of_its_cycle() {
    // Four beats are two seconds.
    let play = plain_drone().set(drone::PATH, map::CIRCLE).set(drone::REACH, 0.2).set(drone::CYCLE, 4.0);
    let play = play.set(drone::TENSION, 0.5).set(drone::LIGHT, 0.5);
    drone_for(&play, 6.0);
    let ([across, up], [far_across, far_up], [again, again_up]) =
        (on_the_map(&play, 1.3), on_the_map(&play, 2.3), on_the_map(&play, 3.3));
    assert!((across - again).abs() < 0.001 && (up - again_up).abs() < 0.001);
    // Half a cycle on it is at the far side of home.
    assert!((across + far_across - 1.0).abs() < 0.001 && (up + far_up - 1.0).abs() < 0.001);
}

#[test]
fn a_new_drone_takes_192_beats_for_one_turn_of_its_path_so_that_its_tones_slide_slowly() {
    // Only the path is chosen: a circle shows where one turn ends. At 120 beats a minute,
    // 192 beats are 96 seconds.
    let play = Play::new(table::<Drone>()).set(drone::PATH, map::CIRCLE);
    drone_for(&play, 98.0);
    let ([across, up], [far_across, far_up], [again, again_up]) =
        (on_the_map(&play, 1.0), on_the_map(&play, 49.0), on_the_map(&play, 97.0));
    assert!((across - again).abs() < 0.001 && (up - again_up).abs() < 0.001, "it is back after one turn");
    // Half a turn on it is at the far side of home, which is at a tension of 0.15 and a
    // light of 0.3.
    assert!((across + far_across - 0.3).abs() < 0.001 && (up + far_up - 0.6).abs() < 0.001);
}

#[test]
fn between_starts_at_home_and_stays_near_home_or_near_the_far_place_most_of_the_time() {
    let play = plain_drone().set(drone::TENSION, 0.2).set(drone::LIGHT, 0.3).set(drone::PATH, map::BETWEEN);
    let play =
        play.set(drone::FAR_TENSION, 0.8).set(drone::FAR_LIGHT, 0.6).set(drone::REACH, 0.0).set(drone::CYCLE, 4.0);
    drone_for(&play, 120.1);
    // How far along the way from home to the far place it is, at each tenth of a second.
    let along: Vec<f32> = (0..1200).map(|tenth| (on_the_map(&play, tenth as f32 / 10.0)[0] - 0.2) / 0.6).collect();
    assert!(along[0] < 0.01, "{}", along[0]);
    let share = |near: f32| along.iter().filter(|at| (*at - near).abs() < 0.2).count() as f32 / along.len() as f32;
    assert!(share(0.0) > 0.25 && share(1.0) > 0.25, "it goes to both: {} {}", share(0.0), share(1.0));
    assert!(share(0.0) + share(1.0) > 0.75, "{}", share(0.0) + share(1.0));
    // The light goes the same share of its own way.
    let [across, up] = on_the_map(&play, 60.0);
    assert!(((across - 0.2) / 0.6 - (up - 0.3) / 0.3).abs() < 0.001);
}

#[test]
fn four_notes_sound_at_once_two_octaves_apart_and_a_fifth_takes_the_voice_of_the_oldest() {
    let keys = [36, 43, 52, 60];
    let four = keys.iter().enumerate().fold(plain_drone(), |play, (nth, key)| play.at(nth * 4800, on(*key)));
    let play = four.at(seconds(3.0), on(65));
    let (left, right) = play.run(table::<Drone>(), seconds(4.0));
    // The pitch of the note of each voice that sounds, from the lowest.
    let notes = |time: f32| -> Vec<f32> {
        let mut notes: Vec<f32> = (0..4).map(|voice| tones_of(&play, voice, time)[1]).map(|tone| tone[0]).collect();
        notes.sort_by(f32::total_cmp);
        notes
    };
    let near =
        |notes: Vec<f32>, keys: [i32; 4]| notes.iter().zip(keys).all(|(hz, key)| (hz / hz_of(key) - 1.0).abs() < 1e-4);
    assert!(near(notes(2.9), keys), "{:?}", notes(2.9));
    // Half the pitch of the lowest note and eight times the pitch of the highest are heard.
    let steady = &left[seconds(1.0)..seconds(3.0)];
    assert!(pair_at(steady, hz_of(36) / 2.0, 1.0) > 0.01 && pair_at(steady, hz_of(60) * 8.0, 1.0) > 0.002);
    assert!(peak(&left) < 1.0 && peak(&right) < 1.0);
    assert!(near(notes(3.5), [43, 52, 60, 65]), "{:?}", notes(3.5));
}

#[test]
fn no_corner_of_the_map_clips_or_goes_silent_with_four_notes_at_full_level() {
    for corner in 0..16 {
        let [tension, light, unrest, grit] = [0, 1, 2, 3].map(|bit| (corner >> bit & 1) as f32);
        let play = plain_drone().set(drone::TENSION, tension).set(drone::LIGHT, light).set(drone::WIDTH, 1.0);
        let play = play.set(drone::UNREST, unrest).set(drone::GRIT, grit).set(drone::MOTION, 2.0);
        let play = [36, 43, 52, 60].iter().fold(play, |play, key| play.at(0, on(*key)));
        let (left, right) = play.run(table::<Drone>(), seconds(1.5));
        let says = format!("tension {tension} light {light} unrest {unrest} grit {grit}");
        assert!(peak(&left) < 1.0 && peak(&right) < 1.0, "{says}");
        assert!(loudness(&left[seconds(0.5)..]) > 0.05 && loudness(&right[seconds(0.5)..]) > 0.05, "{says}");
    }
}

#[test]
fn a_drone_sounds_the_same_each_time_the_song_is_played_from_the_same_place() {
    // All that moves by itself is on, and moves fast. `before` is how many frames the
    // module has run before the song starts at its place, in beats.
    let heard = |before: usize, beats: f64| -> Vec<f32> {
        let play = Play::new(table::<Drone>()).set(drone::UNREST, 1.0).set(drone::MOTION, 1.0).set(drone::LIGHT, 0.8);
        let play = play.set(drone::CYCLE, 4.0).set(drone::REACH, 0.3).set(drone::FADE_IN, 0.25);
        let play = play.set(drone::SLIDES, drone::UP).set(drone::SLIDE_TIME, 8.0);
        let play = play.at(before, song_at(beats)).at(before, on(LOW_A));
        play.run(table::<Drone>(), before + seconds(3.0)).0[before..].to_vec()
    };
    let (once, again) = (heard(48_000, 64.0), heard(100_010, 64.0));
    assert!(peak(&once) > 0.01);
    assert!(once == again, "the same to the last bit");
    let elsewhere = heard(48_000, 96.0);
    let apart = once.iter().zip(&elsewhere).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
    assert!(apart > 0.1 * peak(&once), "another place in the song is another sound: {apart}");
}

#[test]
fn a_song_that_loops_while_it_plays_does_not_set_a_drone_back() {
    // The path is a circle that takes 16 beats, which are 8 seconds. The song plays from
    // beat 64. `back_at` is when it jumps back to there, as a pattern that loops does.
    let after_four_seconds = |back_at: Option<f32>| {
        let mut play = plain_drone().set(drone::PATH, map::CIRCLE).set(drone::REACH, 0.2).set(drone::CYCLE, 16.0);
        play.playing = true;
        let play = play.set(drone::TENSION, 0.5).set(drone::LIGHT, 0.5).at(0, song_at(64.0));
        let play = back_at.into_iter().fold(play, |play, time| play.at(seconds(time), song_at(64.0)));
        drone_for(&play, 4.1);
        on_the_map(&play, 4.0)
    };
    let [across, up] = after_four_seconds(None);
    assert!((across - 0.3).abs() < 0.001 && (up - 0.5).abs() < 0.001, "half a turn on: {across} {up}");
    assert_eq!(after_four_seconds(Some(2.0)), [across, up], "the loop changes nothing");
}

#[test]
fn a_note_at_the_pitch_of_one_that_fades_out_takes_it_over_with_no_gap() {
    // How many notes sound: each has its tones in the readings.
    let notes =
        |play: &Play, time: f32| (0..tones::NOTES).filter(|note| tones_of(play, *note, time)[1][0] > 0.0).count();
    // A pattern that loops ends its note and starts it again in the same moment.
    let looped = plain_drone().at(0, on(LOW_A)).at(seconds(2.0), off(LOW_A)).at(seconds(2.0), on(LOW_A));
    let sound = drone_for(&looped, 4.0);
    assert_eq!(notes(&looped, 3.0), 1);
    assert!(sound == drone_for(&plain_drone().at(0, on(LOW_A)), 4.0), "the same as a note that is held");

    // A note at another pitch is a second note, while the first fades out.
    let other = plain_drone().at(0, on(LOW_A)).at(seconds(2.0), off(LOW_A)).at(seconds(2.0), on(LOW_A + 7));
    drone_for(&other, 4.0);
    assert_eq!(notes(&other, 3.0), 2);

    // And so is a note at the pitch of a note that is still held, as from a second track.
    let second_track = event(NOTE_ON, 1000, LOW_A, 1.0);
    let both = plain_drone().at(0, on(LOW_A)).at(seconds(2.0), second_track);
    drone_for(&both, 4.0);
    assert_eq!(notes(&both, 3.0), 2);
}

#[test]
fn a_drone_is_as_loud_on_one_note_as_on_another() {
    // With no tension two tones of a note are at one pitch, three times over. Where each
    // wave starts is different for each note. The swells of two such tones start a quarter
    // of a turn apart, so the two together are as loud whatever their waves do. Each tone
    // swells once a second, and four seconds are measured.
    let loud: Vec<f32> = (LOW_A..LOW_A + 8)
        .map(|key| loudness(&drone_for(&plain_drone().at(0, on(key)), 5.0)[seconds(1.0)..]))
        .collect();
    let (least, most) = (loud.iter().copied().fold(f32::INFINITY, f32::min), loud.iter().copied().fold(0.0, f32::max));
    assert!(most / least < 1.03, "{loud:?}");
}

#[test]
fn a_cut_a_pan_and_a_new_volume_reach_a_sounding_drone() {
    let cut = event(NOTE_CUT, LOW_A as u32, LOW_A, 0.0);
    let sound = drone_for(&plain_drone().at(0, on(LOW_A)).at(seconds(1.0), cut), 1.5);
    assert!(peak(&sound[seconds(0.5)..seconds(1.0)]) > 0.05);
    assert_eq!(peak(&sound[seconds(1.2)..]), 0.0, "silent a fifth of a second later");
    assert!(biggest_step(&sound[seconds(1.0)..]) <= biggest_step(&sound[seconds(0.5)..seconds(1.0)]), "no click");

    let to_the_left = event(NOTE_PAN, LOW_A as u32, LOW_A, -1.0);
    let (left, right) = plain_drone().at(0, on(LOW_A)).at(0, to_the_left).run(table::<Drone>(), seconds(1.0));
    assert!(peak(&left) > 0.05 && peak(&right) == 0.0);

    let softer = event(NOTE_VOLUME, LOW_A as u32, LOW_A, 0.5);
    let sound = drone_for(&plain_drone().at(0, on(LOW_A)).at(seconds(2.0), softer), 4.0);
    let halves = loudness(&sound[seconds(3.0)..]) / loudness(&sound[seconds(1.0)..seconds(2.0)]);
    assert!((halves - 0.5).abs() < 0.01, "{halves}");
}

#[test]
fn the_width_of_a_drone_spreads_its_tones_between_left_and_right() {
    let (left, right) = plain_drone().at(0, on(LOW_A)).run(table::<Drone>(), seconds(3.0));
    assert!(left == right, "with no width every tone is in the middle");
    let (left, right) = plain_drone().set(drone::WIDTH, 1.0).at(0, on(LOW_A)).run(table::<Drone>(), seconds(3.0));
    // The highest tone is far to the right, and the low tone under the note is in the middle.
    let (left, right) = (&left[seconds(1.0)..], &right[seconds(1.0)..]);
    assert!(pair_at(right, 880.0, 1.0) > 5.0 * pair_at(left, 880.0, 1.0));
    let both = plain_drone().set(drone::WIDTH, 1.0).set(drone::TENSION, 1.0 / 3.0).at(0, on(LOW_A));
    let (left, right) = both.run(table::<Drone>(), seconds(3.0));
    assert!((level_at(&left[seconds(1.0)..], 55.0) / level_at(&right[seconds(1.0)..], 55.0) - 1.0).abs() < 0.001);
}

#[test]
fn every_preset_of_the_drone_plays_a_note_that_does_not_clip() {
    for preset in table::<Drone>().presets.as_slice() {
        let play = preset_of(table::<Drone>(), preset.name.as_str()).set(drone::VOLUME, 0.0).at(0, on(36));
        let (left, right) = play.run(table::<Drone>(), seconds(5.0));
        // A preset fades in over eight beats, which are four seconds.
        assert!(
            loudness(&left[seconds(4.0)..]) > 0.03,
            "{}: {}",
            preset.name.as_str(),
            loudness(&left[seconds(4.0)..])
        );
        assert!(peak(&left) < 1.0 && peak(&right) < 1.0, "{}", preset.name.as_str());
    }
}

// ---- Rave: stabs and hoovers

/// A rave synth that plays one plain saw for a key: a single note with one voice, no sub
/// and no chorus, the filter open and still, and a note that holds at full level.
fn plain_rave() -> Play<'static> {
    let play = Play::new(table::<Rave>()).set(rave::CHORD, rave::SINGLE_NOTE).set(rave::COPIES, 0.0);
    let play = play.set(rave::SUB, 0.0).set(rave::CHORUS, 0.0).set(rave::CUTOFF, 20_000.0);
    play.set(rave::FILTER_ENV, 0.0).set(rave::SUSTAIN, 1.0).set(rave::VOLUME, 0.0)
}

/// What a rave synth gives at the left over a time in seconds.
fn rave_for(play: Play, time: f32) -> Vec<f32> {
    play.run(table::<Rave>(), seconds(time)).0
}

/// The pitch of a note that is so many semitones from the A below middle C, which is 220 Hz.
fn from_a(semitones: f32) -> f32 {
    220.0 * 2f32.powf(semitones / 12.0)
}

#[test]
fn a_rave_synth_is_silent_until_a_note_and_plays_at_the_pitch_of_the_note() {
    // The A above middle C is 440 Hz.
    let (left, right) = plain_rave().at(4800, on(69)).run(table::<Rave>(), 52_800);
    assert_eq!(peak(&left[..4800]), 0.0);
    let ring = &left[4800..];
    assert!(level_at(ring, 440.0) > 0.2, "{}", level_at(ring, 440.0));
    assert!(cents_from(ring, 440.0).abs() <= 1.0);
    assert_eq!(left, right, "with no chorus the two sides are the same");
    // The tuning of the project gives the pitch, and not the number of the note.
    let tuned = rave_for(plain_rave().at(0, Event { pitch: 432.0, ..on(69) }), 1.0);
    assert!(level_at(&tuned, 432.0) > 5.0 * level_at(&tuned, 440.0));
}

#[test]
fn one_key_of_a_rave_synth_plays_the_notes_of_the_chord_and_no_others() {
    let chords: [(f32, &[f32]); 8] = [
        (rave::SINGLE_NOTE, &[0.0]),
        (rave::OCTAVES, &[-12.0, 0.0, 12.0]),
        (rave::FIFTH, &[0.0, 7.0]),
        (rave::MINOR, &[-12.0, 0.0, 3.0, 7.0]),
        (rave::MAJOR, &[0.0, 4.0, 7.0]),
        (rave::MINOR_7TH, &[0.0, 3.0, 7.0, 10.0]),
        (rave::MINOR_9TH, &[0.0, 3.0, 7.0, 10.0, 14.0]),
        (rave::SUS4, &[0.0, 5.0, 7.0]),
    ];
    for (chord, notes) in chords {
        let sound = rave_for(plain_rave().set(rave::CHORD, chord).at(0, on(57)), 1.0);
        let quietest = notes.iter().map(|note| level_at(&sound, from_a(*note))).fold(f32::MAX, f32::min);
        assert!(quietest > 0.05, "chord {chord}: {quietest}");
        // A saw has overtones an octave, an octave and a fifth, and two octaves over each of
        // its notes. A note that is none of those and is not of the chord is not heard.
        let of_the_chord = |other: f32| notes.iter().any(|note| [0.0, 12.0, 19.0, 24.0].contains(&(other - note)));
        for other in [-12.0, 0.0, 3.0, 4.0, 5.0, 6.0, 7.0, 10.0, 12.0, 14.0] {
            if !of_the_chord(other) {
                let level = level_at(&sound, from_a(other));
                assert!(level < 0.05 * quietest, "chord {chord}, {other} semitones: {level}");
            }
        }
    }
}

/// How loud the overtone that is `times` the pitch of the A at 220 Hz is, against the note.
fn overtone_of_a(sound: &[f32], times: f32) -> f32 {
    level_at(sound, times * 220.0) / level_at(sound, 220.0)
}

#[test]
fn the_chopped_saw_has_a_stronger_octave_than_the_plain_saw_and_the_width_changes_its_tone() {
    let plain = rave_for(plain_rave().at(0, on(57)), 1.0);
    assert!((overtone_of_a(&plain, 2.0) - 0.5).abs() < 0.05, "a saw: {}", overtone_of_a(&plain, 2.0));
    let chopped = |width: f32| plain_rave().set(rave::SAW_SHAPE, rave::CHOPPED).set(rave::WIDTH, width);
    let half = rave_for(chopped(0.5).at(0, on(57)), 1.0);
    assert!(overtone_of_a(&half, 2.0) > 1.0, "{}", overtone_of_a(&half, 2.0));
    let narrow = rave_for(chopped(0.2).at(0, on(57)), 1.0);
    assert!((overtone_of_a(&narrow, 3.0) / overtone_of_a(&half, 3.0) - 1.0).abs() > 0.2);
}

#[test]
fn the_pulse_of_a_rave_synth_is_a_square_at_half_width_and_a_slow_wave_can_move_its_width() {
    let pulse = |width: f32| plain_rave().set(rave::SAW, 0.0).set(rave::PULSE, 1.0).set(rave::WIDTH, width);
    let square = rave_for(pulse(0.5).at(0, on(57)), 1.0);
    assert!(overtone_of_a(&square, 2.0) < 0.01, "a square has no octave");
    assert!((overtone_of_a(&square, 3.0) - 1.0 / 3.0).abs() < 0.02);
    let narrow = rave_for(pulse(0.25).at(0, on(57)), 1.0);
    assert!(overtone_of_a(&narrow, 2.0) > 0.5, "a narrow pulse has");

    // The width goes round twice a second: the octave comes and goes that often.
    let moved = pulse(0.5).set(rave::WIDTH_MOVES, 1.0).set(rave::WIDTH_RATE, 2.0).at(0, on(57));
    let moved = rave_for(moved, 1.0);
    let octave: Vec<f32> = moved.chunks(2400).map(|part| level_at(part, 440.0)).collect();
    let (least, most) = (octave.iter().copied().fold(f32::MAX, f32::min), octave.iter().copied().fold(0.0, f32::max));
    assert!(most > 0.3 && least < 0.2 * most, "{least} {most}");
    assert!((cycles(&octave.iter().map(|level| level - 0.5 * most).collect::<Vec<f32>>()) as i32 - 4).abs() <= 1);
}

#[test]
fn the_sub_of_a_rave_synth_is_one_octave_or_two_under_the_note() {
    let sub = plain_rave().set(rave::SAW, 0.0).set(rave::SUB, 1.0);
    let one = rave_for(Play { params: sub.params.clone(), ..plain_rave() }.at(0, on(57)), 1.0);
    assert!(level_at(&one, 110.0) > 0.5 && level_at(&one, 55.0) < 0.01);
    let two = rave_for(sub.set(rave::SUB_OCTAVE, rave::TWO_DOWN).at(0, on(57)), 1.0);
    assert!(level_at(&two, 55.0) > 0.5, "{}", level_at(&two, 55.0));
}

#[test]
fn voices_that_are_out_of_tune_are_each_side_of_the_note_and_voices_in_tune_are_on_it() {
    // Two voices, 10 cents each side of the A at 440 Hz: 437.5 Hz and 442.5 Hz.
    let two = plain_rave().set(rave::COPIES, 1.0);
    let apart =
        rave_for(Play { params: two.params.clone(), ..plain_rave() }.set(rave::DETUNE, 10.0).at(0, on(69)), 2.0);
    let (under, over) = (440.0 * 2f32.powf(-10.0 / 1200.0), 440.0 * 2f32.powf(10.0 / 1200.0));
    assert!(level_at(&apart, under) > 0.1 && level_at(&apart, over) > 0.1);
    assert!(level_at(&apart, 440.0) < 0.2 * level_at(&apart, under));
    let together = rave_for(two.set(rave::DETUNE, 0.0).at(0, on(69)), 2.0);
    assert!(level_at(&together, 440.0) > 5.0 * level_at(&together, under));
}

#[test]
fn a_note_starts_where_its_bend_says_and_comes_to_its_pitch_over_the_bend_time() {
    // An octave under, and two seconds to come up. A note at 440 Hz has 44 cycles in a tenth of a second.
    let play = plain_rave().set(rave::BEND_FROM, -12.0).set(rave::BEND_TIME, 2000.0).at(0, on(69));
    let sound = rave_for(play, 3.5);
    let start = cycles(&sound[..seconds(0.1)]);
    assert!((22..=26).contains(&start), "it starts near 220 Hz: {start}");
    let half_way = cycles(&sound[seconds(0.5)..seconds(0.6)]);
    assert!((34..=40).contains(&half_way), "it rises fast at first: {half_way}");
    assert!(cents_from(&sound[seconds(2.5)..], 440.0).abs() <= 2.0, "and is at its pitch after the time");
}

#[test]
fn the_pitch_of_a_note_falls_after_its_key_is_let_go() {
    let play = plain_rave().set(rave::FALL, -12.0).set(rave::RELEASE, 1000.0);
    let sound = rave_for(play.at(0, on(69)).at(seconds(1.0), off(69)), 1.5);
    assert_eq!(cycles(&sound[seconds(0.8)..seconds(0.9)]), 44, "held, it is at 440 Hz");
    let falling = cycles(&sound[seconds(1.2)..seconds(1.3)]);
    assert!((24..=32).contains(&falling), "{falling}");
}

#[test]
fn the_bend_of_a_rave_synth_moves_the_notes_that_sound() {
    let play = plain_rave().at(0, on(69)).turn(seconds(1.0), rave::BEND, 12.0);
    let sound = rave_for(play, 2.0);
    assert!(cents_from(&sound[..seconds(1.0)], 440.0).abs() <= 1.0, "in the middle it is in tune");
    assert!(cents_from(&sound[seconds(1.2)..], 880.0).abs() <= 1.0, "right over it is an octave up");
    let down = rave_for(plain_rave().set(rave::BEND, -12.0).at(0, on(69)), 1.0);
    assert!(cents_from(&down, 220.0).abs() <= 1.0);
}

#[test]
fn a_new_rave_synth_is_a_stab_that_is_bright_at_its_start_and_dull_a_moment_later() {
    let sound = rave_for(Play::new(table::<Rave>()).at(0, on(57)), 1.0);
    let (start, later) = (&sound[..seconds(0.05)], &sound[seconds(0.5)..seconds(0.55)]);
    assert!(brightness(start) > 4.0 * brightness(later), "{} {}", brightness(start), brightness(later));
    assert!(loudness(later) > 0.1 * loudness(start), "it still sounds while the key is held");
    // With no filter envelope it is dull from the start.
    let still = rave_for(Play::new(table::<Rave>()).set(rave::FILTER_ENV, 0.0).at(0, on(57)), 1.0);
    assert!(brightness(&still[..seconds(0.05)]) < 0.5 * brightness(start));
}

/// How long a sound takes to fall to a fifth of the level it has at its start, in ms.
fn falls_in(sound: &[f32]) -> usize {
    let levels: Vec<f32> = sound.chunks(480).map(peak).collect();
    10 * levels.iter().position(|level| *level < 0.2 * levels[0]).expect("it dies away")
}

#[test]
fn a_sampled_stab_is_a_recording_at_middle_c_that_other_keys_play_faster_or_slower() {
    // A note that dies away while the key is held.
    let dies = plain_rave().set(rave::SUSTAIN, 0.0).set(rave::DECAY, 400.0);
    let dies = dies.set(rave::SAMPLE_RATE, 48_000.0).set(rave::BITS, 16.0);
    let key = |sampled: f32, key: i32| {
        rave_for(Play { params: dies.params.clone(), ..plain_rave() }.set(rave::SAMPLED, sampled).at(0, on(key)), 2.0)
    };
    let itself = falls_in(&key(0.0, 60));
    assert!((130..=150).contains(&itself), "{itself}");
    assert_eq!(falls_in(&key(rave::ON, 60)), itself, "at middle C a recording is as long as the sound itself");
    let low = falls_in(&key(0.0, 48));
    assert!((itself - 10..=itself + 10).contains(&low), "the synth has the same times for every key: {low}");
    let slow = falls_in(&key(rave::ON, 48));
    assert!((2 * itself - 20..=2 * itself + 20).contains(&slow), "an octave down it takes twice as long: {slow}");
    let fast = falls_in(&key(rave::ON, 72));
    assert!((itself / 2 - 10..=itself / 2 + 10).contains(&fast), "an octave up, half as long: {fast}");
    // The filter moves with the key too: the low key is no brighter than the key in the middle.
    let shut = |key: i32| {
        let play = Play { params: dies.params.clone(), ..plain_rave() }.set(rave::CUTOFF, 1000.0);
        rave_for(play.set(rave::SAMPLED, rave::ON).at(0, on(key)), 0.2)
    };
    let (low, middle) = (shut(48), shut(60));
    let fifth_overtone = |sound: &[f32], hz: f32| level_at(sound, 5.0 * hz) / level_at(sound, hz);
    let (low, middle) = (fifth_overtone(&low, hz_of(48)), fifth_overtone(&middle, hz_of(60)));
    assert!((low / middle - 1.0).abs() < 0.2, "{low} {middle}");
}

#[test]
fn fewer_bits_make_a_recording_rougher_and_a_lower_rate_gives_it_tones_of_its_own() {
    // A dull sound at middle C: little of it is above 1 kHz.
    let dull = plain_rave().set(rave::CUTOFF, 300.0);
    let sampled = |rate: f32, bits: f32| {
        let play = Play { params: dull.params.clone(), ..plain_rave() }.set(rave::SAMPLED, rave::ON);
        rave_for(play.set(rave::SAMPLE_RATE, rate).set(rave::BITS, bits).at(0, on(60)), 1.0)
    };
    let clean = rave_for(Play { params: dull.params.clone(), ..plain_rave() }.at(0, on(60)), 1.0);
    let off_by = |sound: &[f32]| loudness(&sound.iter().zip(&clean).map(|(a, b)| a - b).collect::<Vec<f32>>());
    let (twelve, eight, four) =
        (off_by(&sampled(48_000.0, 12.0)), off_by(&sampled(48_000.0, 8.0)), off_by(&sampled(48_000.0, 4.0)));
    assert!(off_by(&sampled(48_000.0, 16.0)) < 0.0001, "at the rate of the program and 16 bits it is the sound itself");
    // Each bit less doubles how far the recording is from the sound: 4 bits are 16 times.
    assert!((10.0..24.0).contains(&(eight / twelve)), "{}", eight / twelve);
    assert!((10.0..24.0).contains(&(four / eight)), "{}", four / eight);

    // At 6 kHz the note at 261.6 Hz comes back just under 6 kHz, where the sound has nothing.
    let (low, note) = (sampled(6000.0, 16.0), hz_of(60));
    assert!(level_at(&low, 6000.0 - note) > 0.02 * level_at(&low, note), "{}", level_at(&low, 6000.0 - note));
    assert!(level_at(&clean, 6000.0 - note) < 0.0005 * level_at(&clean, note));
    // An octave up the recording is played at twice its rate, so that tone is just under 12 kHz.
    let play = Play { params: dull.params.clone(), ..plain_rave() }.set(rave::SAMPLED, rave::ON);
    let high = rave_for(play.set(rave::SAMPLE_RATE, 6000.0).set(rave::BITS, 16.0).at(0, on(72)), 1.0);
    assert!(level_at(&high, 12_000.0 - hz_of(72)) > 0.02 * level_at(&high, hz_of(72)));
}

#[test]
fn with_one_key_at_a_time_a_new_note_takes_the_sound_of_the_old_one_over() {
    let two_keys = |keys: f32| {
        let play = plain_rave().set(rave::KEYS_AT_ONCE, keys).at(0, on(57)).at(seconds(0.5), on(64));
        rave_for(play, 1.5)[seconds(0.6)..].to_vec()
    };
    let (many, one) = (two_keys(0.0), two_keys(rave::ONE_KEY));
    assert!(level_at(&many, hz_of(57)) > 0.2 && level_at(&many, hz_of(64)) > 0.2, "many: both keys sound");
    assert!(level_at(&one, hz_of(64)) > 0.2 && level_at(&one, hz_of(57)) < 0.01, "one: the new key alone");
    // With a glide the one voice slides to the new note: a moment after it, it is between the two.
    let slides = plain_rave().set(rave::KEYS_AT_ONCE, rave::ONE_KEY).set(rave::GLIDE, 400.0);
    let sound = rave_for(slides.at(0, on(57)).at(seconds(0.5), on(69)), 1.5);
    let soon = cycles(&sound[seconds(0.55)..seconds(0.65)]);
    assert!((25..=40).contains(&soon), "between 220 Hz and 440 Hz: {soon}");
    assert!(cents_from(&sound[seconds(1.0)..], 440.0).abs() <= 2.0);
}

#[test]
fn the_chorus_of_a_rave_synth_makes_the_two_sides_differ() {
    let (left, right) = plain_rave().set(rave::CHORUS, 1.0).at(0, on(57)).run(table::<Rave>(), seconds(2.0));
    let apart: Vec<f32> = left.iter().zip(&right).map(|(l, r)| l - r).collect();
    assert!(loudness(&apart) > 0.2 * loudness(&left), "{} {}", loudness(&apart), loudness(&left));
}

#[test]
fn a_seventh_key_takes_the_voice_of_the_oldest_and_a_cut_stops_a_note_without_a_click() {
    let mut play = plain_rave();
    for (i, key) in [48, 50, 52, 53, 55, 57, 59].into_iter().enumerate() {
        play = play.at(i * 4800, on(key));
    }
    let sound = rave_for(play, 1.5)[seconds(1.0)..].to_vec();
    assert!(
        level_at(&sound, hz_of(48)) < 0.01 && level_at(&sound, hz_of(50)) > 0.1 && level_at(&sound, hz_of(59)) > 0.1
    );

    let cut = plain_rave().at(0, on(57)).at(24_000, event(NOTE_CUT, 57, 57, 0.0));
    let cut = rave_for(cut, 1.0);
    assert_eq!(peak(&cut[24_000 + 480..]), 0.0, "silent within 10 ms");
    assert!(biggest_step(&cut[24_000..]) <= biggest_step(&cut[..24_000]));
}

#[test]
fn a_rave_synth_comes_with_hoovers_stabs_a_bass_and_a_lead() {
    let names: Vec<&str> = table::<Rave>().presets.as_slice().iter().map(|preset| preset.name.as_str()).collect();
    assert_eq!(
        names,
        ["Hoover", "Dominator", "Mentasm", "Minor stab", "Sampled 7th", "Lo-fi major", "Reese", "Fifths"]
    );
    for name in &names {
        // Three keys for half a second. A preset for one key at a time plays the last of them.
        let play = preset_of(table::<Rave>(), name).at(0, on(45)).at(0, on(52)).at(0, on(57));
        let (left, right) =
            play.at(24_000, off(45)).at(24_000, off(52)).at(24_000, off(57)).run(table::<Rave>(), seconds(1.5));
        // The presets are about as loud as each other.
        let loud = loudness(&left[..24_000]);
        assert!((0.05..0.2).contains(&loud), "{name}: {loud}");
        assert!(peak(&left) < 0.8 && peak(&right) < 0.8, "{name}: {}", peak(&left));
        assert!(loudness(&left[seconds(1.4)..]) < 0.002, "{name} has died away a second after its keys");
    }
    // A new module is the minor stab.
    let new = rave_for(Play::new(table::<Rave>()).at(0, on(57)), 0.5);
    assert_eq!(rave_for(preset_of(table::<Rave>(), "Minor stab").at(0, on(57)), 0.5), new);

    // The hoover rises to its note: its sub, two octaves under the A at 440 Hz, starts low.
    let hoover = preset_of(table::<Rave>(), "Hoover").set(rave::CHORUS, 0.0).set(rave::WIDTH_MOVES, 0.0);
    let hoover = rave_for(hoover.at(0, on(69)), 2.0);
    assert!(cents_from(&hoover[seconds(1.5)..], 110.0).abs() <= 3.0, "the sub is at its pitch in the end");
    let start = &hoover[..seconds(0.1)];
    assert!(
        level_at(start, 110.0) < 0.3 * level_at(&hoover[seconds(1.5)..seconds(1.6)], 110.0),
        "and not at the start"
    );
}

// ---- Bouncing ball: a note effect

/// A ball with a first gap of 400 ms, which is four tenths of a second, and a shortest gap of 100 ms. With the bounce at a
/// half, its gaps are 400 ms, 200 ms and 100 ms. Every hit is as hard as the key.
fn ball() -> Play<'static> {
    let play = Play::new(table::<Bounce>()).set(bounce::FIRST_GAP, 400.0).set(bounce::BOUNCE, 0.5);
    play.set(bounce::SHORTEST_GAP, 100.0).set(bounce::FADE, 0.0)
}

/// The notes a ball sends over a time, with their frames.
fn bounced(play: Play, frames: usize) -> Vec<(usize, Event)> {
    play.run(table::<Bounce>(), frames);
    play.sent.take()
}

/// When each note starts, in tenths of a second.
fn hits(sent: &[(usize, Event)]) -> Vec<f32> {
    starts(sent).into_iter().map(|(frame, _)| (frame as f32 / TENTH as f32 * 100.0).round() / 100.0).collect()
}

#[test]
fn a_key_drops_a_ball_that_plays_its_note_again_after_gaps_that_get_shorter_and_then_rests() {
    let play = ball().at(TENTH, on(60));
    let (left, _) = play.run(table::<Bounce>(), 30 * TENTH);
    assert_eq!(peak(&left), 0.0, "it makes no sound");
    let sent = play.sent.take();
    // The key goes down a tenth of a second in. The gaps are 4, 2 and 1 tenths: a gap of
    // half a tenth would be under the shortest gap, so the ball rests.
    assert_eq!(hits(&sent), [1.0, 5.0, 7.0]);
    assert!(starts(&sent).iter().all(|(_, key)| *key == 60));
    // A note has the pitch of its key, and each has a number of its own, which its end names.
    let (first, its_end, second) = (sent[0].1, sent[1].1, sent[2].1);
    assert!((first.pitch - 261.63).abs() < 0.01 && first.velocity == 1.0);
    assert_eq!((its_end.kind, its_end.note), (NOTE_OFF, first.note));
    assert_ne!(second.note, first.note);
}

#[test]
fn the_bounce_is_how_much_of_each_gap_the_next_one_is() {
    // Three quarters: 400 ms, 300 ms, 225 ms, 168.75 ms, 126.56 ms. The next would be 94.9 ms.
    let sent = bounced(ball().set(bounce::BOUNCE, 0.75).at(0, on(60)), 30 * TENTH);
    assert_eq!(hits(&sent), [0.0, 4.0, 7.0, 9.25, 10.94]);
    // A new ball: gaps of 500 ms and three quarters, down to 30 ms. That is ten hits.
    let new = bounced(Play::new(table::<Bounce>()).at(0, on(60)), 60 * TENTH);
    assert_eq!(hits(&new).len(), 10);
    assert_eq!(hits(&new)[..4], [0.0, 5.0, 8.75, 11.56]);
}

#[test]
fn with_the_loop_on_the_ball_goes_back_at_the_limit_and_comes_down_again_until_the_key_is_let_go() {
    let play = ball().set(bounce::LOOP, 1.0).at(0, on(60)).at(40 * TENTH, off(60));
    let sent = bounced(play, 60 * TENTH);
    // Gaps of 4, 2, 1, then back: 2, 4, and down again: 2, 1, 2, 4...
    assert_eq!(
        hits(&sent),
        [0.0, 4.0, 6.0, 7.0, 9.0, 13.0, 15.0, 16.0, 18.0, 22.0, 24.0, 25.0, 27.0, 31.0, 33.0, 34.0, 36.0]
    );
    // The key is let go 4 seconds in: no note comes after that, and the last one is let go.
    let ends = sent.iter().filter(|(_, e)| e.kind == NOTE_OFF).count();
    assert_eq!(ends, hits(&sent).len());
    assert!(sent.iter().all(|(frame, _)| *frame <= 40 * TENTH));
}

#[test]
fn a_key_that_is_let_go_stops_its_ball_and_the_note_that_sounds() {
    // The key goes up in the middle of the second note, which would last a tenth of a second.
    let sent = bounced(ball().at(0, on(60)).at(4 * TENTH + 2400, off(60)), 30 * TENTH);
    assert_eq!(hits(&sent), [0.0, 4.0]);
    let (frame, last) = *sent.last().unwrap();
    assert_eq!((frame, last.kind, last.note), (4 * TENTH + 2400, NOTE_OFF, sent[2].1.note));
    // An end of every note stops every ball.
    let stopped = ball().set(bounce::LOOP, 1.0).at(0, on(60)).at(0, on(64));
    let sent = bounced(stopped.at(TENTH, event(ALL_NOTES_OFF, 0, 0, 0.0)), 30 * TENTH);
    assert_eq!(hits(&sent), [0.0, 0.0]);
}

/// How hard each note is hit, in hundredths.
fn hardness(sent: &[(usize, Event)]) -> Vec<i32> {
    sent.iter().filter(|(_, e)| e.kind == NOTE_ON).map(|(_, e)| (e.velocity * 100.0).round() as i32).collect()
}

#[test]
fn the_hits_get_quieter_as_the_gaps_get_shorter_and_louder_again_on_the_way_back() {
    let looped = |fade: f32| ball().set(bounce::LOOP, 1.0).set(bounce::FADE, fade).at(0, on(60));
    // With the fade right up, a hit is as much quieter as its gap is shorter.
    assert_eq!(hardness(&bounced(looped(1.0), 13 * TENTH)), [100, 50, 25, 50, 100]);
    assert_eq!(hardness(&bounced(looped(0.5), 13 * TENTH)), [100, 71, 50, 71, 100]);
    assert_eq!(hardness(&bounced(looped(0.0), 13 * TENTH)), [100, 100, 100, 100, 100]);
    // A key that is played softer drops a softer ball.
    let soft = ball().set(bounce::FADE, 1.0).at(0, event(NOTE_ON, 60, 60, 0.5));
    assert_eq!(hardness(&bounced(soft, 14 * TENTH)), [50, 25, 13]);
}

#[test]
fn the_length_of_a_note_of_a_ball_is_a_part_of_its_gap() {
    let ends = |length: f32| {
        let sent = bounced(ball().set(bounce::LENGTH, length).at(0, on(60)), 30 * TENTH);
        let ends = sent.iter().filter(|(_, e)| e.kind == NOTE_OFF);
        ends.map(|(frame, _)| (*frame as f32 / TENTH as f32 * 100.0).round() / 100.0).collect::<Vec<f32>>()
    };
    // Half of gaps of 4, 2 and 1 tenths, after hits at 0, 4 and 6 tenths.
    assert_eq!(ends(0.5), [2.0, 5.0, 6.5]);
    // The whole gap: a note ends where the next one starts.
    assert_eq!(ends(1.0), [4.0, 6.0, 7.0]);
}

#[test]
fn each_key_has_a_ball_of_its_own_from_the_moment_it_goes_down() {
    let sent = bounced(ball().at(0, on(60)).at(TENTH, on(67)), 30 * TENTH);
    assert_eq!(starts(&sent).iter().map(|(_, key)| *key).collect::<Vec<i32>>(), [60, 67, 60, 67, 60, 67]);
    assert_eq!(hits(&sent), [0.0, 1.0, 4.0, 5.0, 6.0, 7.0]);
    // A key that goes down again drops its ball again.
    let again = bounced(ball().at(0, on(60)).at(5 * TENTH, on(60)), 30 * TENTH);
    assert_eq!(hits(&again), [0.0, 4.0, 5.0, 9.0, 11.0]);
    // The ninth key at once is not taken.
    let mut many = ball();
    for key in 60..69 {
        many = many.at(0, on(key));
    }
    assert_eq!(starts(&bounced(many, TENTH)).len(), 8);
}

#[test]
fn a_change_of_the_first_gap_keeps_as_much_of_the_gap_as_was_left() {
    // Half way through the first gap, the first gap is made half as long: as at twice the
    // tempo. Half of the gap is left, which is a tenth now. The next gap is a tenth too, and
    // the one after it is half a tenth.
    let play = ball().set(bounce::SHORTEST_GAP, 50.0).at(0, on(60)).turn(2 * TENTH, bounce::FIRST_GAP, 200.0);
    assert_eq!(hits(&bounced(play, 30 * TENTH)), [0.0, 3.0, 4.0]);
}

// ---- EDM Bass: wobbles, drops and the donk

/// An EDM bass that plays its FM tone alone, as a plain sine: no saw, no square and no sub,
/// no FM, the filter open and still, no drive, and a note that holds at full level.
fn plain_bass() -> Play<'static> {
    let play = Play::new(table::<EdmBass>()).set(edm_bass::SAW, 0.0).set(edm_bass::SQUARE, 0.0);
    let play = play.set(edm_bass::FM_TONE, 1.0).set(edm_bass::FM, 0.0).set(edm_bass::SUB, 0.0);
    let play = play.set(edm_bass::CUTOFF, 18_000.0).set(edm_bass::RESONANCE, 0.0).set(edm_bass::WOBBLE, 0.0);
    play.set(edm_bass::DRIVE, 0.0).set(edm_bass::VOLUME, 0.0)
}

/// An EDM bass that plays one saw through its filter: no square, no sub and no drive. A
/// new one wobbles: the wobble opens the filter by four octaves from 150 Hz.
fn saw_bass() -> Play<'static> {
    let play = Play::new(table::<EdmBass>()).set(edm_bass::SQUARE, 0.0).set(edm_bass::DETUNE, 0.0);
    play.set(edm_bass::SUB, 0.0).set(edm_bass::RESONANCE, 0.0).set(edm_bass::DRIVE, 0.0).set(edm_bass::VOLUME, 0.0)
}

/// What an EDM bass gives at the left over a time in seconds.
fn bass_for(play: Play, time: f32) -> Vec<f32> {
    play.run(table::<EdmBass>(), seconds(time)).0
}

/// How much of a sound is in its high end: how loud the turns that it takes from frame to
/// frame are, against how loud it is. An overtone counts by the square of its pitch.
fn high_end(sound: &[f32]) -> f32 {
    let turns: Vec<f32> = sound.windows(3).map(|w| w[2] - 2.0 * w[1] + w[0]).collect();
    loudness(&turns) / loudness(sound)
}

/// How loud the overtone that is `times` the pitch of the A at 110 Hz is, against the note.
fn overtone_of_low_a(sound: &[f32], times: f32) -> f32 {
    level_at(sound, times * 110.0) / level_at(sound, 110.0)
}

#[test]
fn an_edm_bass_is_silent_until_a_note_and_plays_two_octaves_under_its_key() {
    // The A above middle C is 440 Hz. The bass plays the A two octaves under it, at 110 Hz, so
    // that the keys in the middle of the keyboard are bass notes.
    let (left, right) = plain_bass().at(4800, on(69)).run(table::<EdmBass>(), 52_800);
    assert_eq!(peak(&left[..4800]), 0.0);
    let ring = &left[4800..];
    assert!(level_at(ring, 110.0) > 0.3, "{}", level_at(ring, 110.0));
    assert!(cents_from(ring, 110.0).abs() <= 1.0);
    assert_eq!(left, right, "the two sides are the same");
    // The tuning of the project gives the pitch, and not the number of the note.
    let tuned = bass_for(plain_bass().at(0, Event { pitch: 432.0, ..on(69) }), 1.0);
    assert!(level_at(&tuned, 108.0) > 5.0 * level_at(&tuned, 110.0));
}

#[test]
fn an_edm_bass_plays_one_note_at_a_time_and_a_glide_slides_to_the_new_one() {
    // The A at 110 Hz, and half a second later the E over it, at 164.8 Hz.
    let two =
        |glide: f32| bass_for(plain_bass().set(edm_bass::GLIDE, glide).at(0, on(69)).at(seconds(0.5), on(76)), 1.5);
    let jumps = two(0.0);
    let after = &jumps[seconds(0.6)..];
    assert!(level_at(after, 110.0) < 0.02 * level_at(after, from_a(-5.0)), "the first note is gone");
    assert!(cents_from(&jumps[seconds(0.52)..seconds(0.72)], from_a(-5.0)).abs() <= 2.0, "with no glide it jumps");

    // With a glide the pitch is on its way for a while: 110 Hz has 11 cycles in a tenth of a
    // second, and 164.8 Hz has 16.
    let slides = two(400.0);
    let on_the_way = cycles(&slides[seconds(0.55)..seconds(0.65)]);
    assert!((13..=15).contains(&on_the_way), "{on_the_way}");
    assert!(cents_from(&slides[seconds(1.2)..], from_a(-5.0)).abs() <= 3.0, "and then it is there");

    // There is nothing to slide from once the note before has died away.
    let play = plain_bass().set(edm_bass::GLIDE, 400.0).set(edm_bass::RELEASE, 10.0);
    let apart = bass_for(play.at(0, on(69)).at(seconds(0.2), off(69)).at(seconds(0.5), on(76)), 0.7);
    assert!(cents_from(&apart[seconds(0.52)..], from_a(-5.0)).abs() <= 2.0);
}

#[test]
fn every_note_of_an_edm_bass_starts_the_same_way() {
    // A new module, with its saws, its squares, its sub, its wobble and its drive.
    let play = Play::new(table::<EdmBass>()).at(0, on(57)).at(seconds(0.2), off(57)).at(seconds(1.0), on(57));
    let sound = bass_for(play, 1.2);
    assert_eq!(peak(&sound[seconds(0.9)..seconds(1.0)]), 0.0, "the first note has died away");
    assert!(sound[..seconds(0.2)] == sound[seconds(1.0)..], "the second note is the first one again");

    // A note that takes the place of one that still sounds starts as a first note does. The
    // sub alone shows it: 110 Hz has 27 and a half cycles in a quarter of a second.
    let sub = plain_bass().set(edm_bass::FM_TONE, 0.0).set(edm_bass::SUB, 1.0);
    let sub = bass_for(sub.at(0, on(69)).at(seconds(0.25), on(69)), 0.5);
    // The old note has faded out after a hundredth of a second.
    let (first, second) = (&sub[480..4800], &sub[seconds(0.25) + 480..seconds(0.25) + 4800]);
    let apart = first.iter().zip(second).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
    assert!(apart < 0.001, "{apart}");
}

#[test]
fn the_saws_and_the_squares_of_an_edm_bass_add_and_detune_makes_them_beat() {
    let waves = |saw: f32, square: f32| {
        let play = plain_bass().set(edm_bass::FM_TONE, 0.0).set(edm_bass::DETUNE, 0.0);
        play.set(edm_bass::SAW, saw).set(edm_bass::SQUARE, square)
    };
    // A saw has every overtone, the second at half the level of the note. A square has the
    // odd ones only, the third at a third of the level of the note.
    let saw = bass_for(waves(0.5, 0.0).at(0, on(69)), 1.0);
    assert!((overtone_of_low_a(&saw, 2.0) - 0.5).abs() < 0.05, "{}", overtone_of_low_a(&saw, 2.0));
    let square = bass_for(waves(0.0, 0.5).at(0, on(69)), 1.0);
    assert!(overtone_of_low_a(&square, 2.0) < 0.01, "{}", overtone_of_low_a(&square, 2.0));
    assert!((overtone_of_low_a(&square, 3.0) - 1.0 / 3.0).abs() < 0.04, "{}", overtone_of_low_a(&square, 3.0));
    // Together they add at the note: neither takes from the other.
    let both = bass_for(waves(0.5, 0.5).at(0, on(69)), 1.0);
    let apart = level_at(&saw, 110.0) + level_at(&square, 110.0);
    assert!(level_at(&both, 110.0) > 0.9 * apart, "{} {apart}", level_at(&both, 110.0));

    // With no detune the two saws are one, and the level of the note is steady. Detuned, they
    // drift against each other, and it rises and falls.
    let levels = |detune: f32| {
        let sound = bass_for(waves(1.0, 0.0).set(edm_bass::DETUNE, detune).at(0, on(69)), 1.0);
        let levels: Vec<f32> = sound[4800..].chunks(2400).map(|chunk| level_at(chunk, 110.0)).collect();
        (levels.iter().copied().fold(f32::MAX, f32::min), levels.iter().copied().fold(0.0, f32::max))
    };
    let (least, most) = levels(0.0);
    assert!(least > 0.95 * most, "{least} {most}");
    let (least, most) = levels(20.0);
    assert!(least < 0.3 * most, "{least} {most}");
}

#[test]
fn the_fm_of_an_edm_bass_bends_its_tone_and_the_ratio_says_which_overtones_it_gets() {
    let plain = bass_for(plain_bass().at(0, on(69)), 1.0);
    assert!(overtone_of_low_a(&plain, 2.0) < 0.01 && overtone_of_low_a(&plain, 3.0) < 0.04, "with no FM: a sine");
    // A second sine at twice the note gives the odd overtones: a hollow tone.
    let bent = |ratio: f32| {
        let play = plain_bass().set(edm_bass::FM, 0.15).set(edm_bass::FM_RATIO, ratio);
        bass_for(play.at(0, on(69)), 1.0)
    };
    let hollow = bent(2.0);
    assert!(overtone_of_low_a(&hollow, 3.0) > 0.2, "{}", overtone_of_low_a(&hollow, 3.0));
    assert!(overtone_of_low_a(&hollow, 2.0) < 0.01, "{}", overtone_of_low_a(&hollow, 2.0));
    // At the note itself it gives the even ones too.
    assert!(overtone_of_low_a(&bent(1.0), 2.0) > 0.3, "{}", overtone_of_low_a(&bent(1.0), 2.0));
    // At seven times the note it gives the tones six and eight times the note.
    let organ = bent(7.0);
    assert!(overtone_of_low_a(&organ, 6.0) > 0.2 && overtone_of_low_a(&organ, 8.0) > 0.2);
    assert!(overtone_of_low_a(&organ, 2.0) < 0.01 && overtone_of_low_a(&organ, 7.0) < 0.01);

    // The envelope bends the tone more at the start of a note, and takes that away again.
    let knock = plain_bass().set(edm_bass::FM_RATIO, 2.0).set(edm_bass::FM_ENV, 0.5).set(edm_bass::ENV_DECAY, 100.0);
    let knock = bass_for(knock.at(0, on(69)), 1.0);
    let (start, later) = (high_end(&knock[..seconds(0.03)]), high_end(&knock[seconds(0.5)..seconds(0.53)]));
    assert!(start > 3.0 * later, "{start} {later}");
}

#[test]
fn the_sub_of_an_edm_bass_goes_round_the_filter_and_the_drive_and_stays_clean() {
    // The sub alone, with the filter all but shut and a hard drive all the way up.
    let sub = plain_bass().set(edm_bass::FM_TONE, 0.0).set(edm_bass::SUB, 1.0).set(edm_bass::CUTOFF, 20.0);
    let sub = sub.set(edm_bass::DRIVE, 1.0).set(edm_bass::DRIVE_TYPE, edm_bass::HARD);
    let at_note = bass_for(Play { params: sub.params.clone(), ..plain_bass() }.at(0, on(69)), 1.0);
    let whole = &at_note[4800..];
    assert!(
        (level_at(whole, 110.0) - 1.0).abs() < 0.01,
        "the filter takes nothing from it: {}",
        level_at(whole, 110.0)
    );
    for times in [2.0, 3.0, 5.0] {
        assert!(overtone_of_low_a(whole, times) < 0.001, "the drive adds nothing to it: overtone {times}");
    }
    let under = bass_for(sub.set(edm_bass::SUB_OCTAVE, edm_bass::ONE_DOWN).at(0, on(69)), 1.0);
    assert!(level_at(&under[4800..], 55.0) > 0.98 && level_at(&under[4800..], 110.0) < 0.01, "an octave under");

    // The drive takes a moment. The sub waits for it, so the two are in step: at a high
    // note, where that moment is nearly half a cycle, they still add.
    let high = |tone: f32, sub: f32| {
        let play = plain_bass().set(edm_bass::FM_TONE, tone).set(edm_bass::SUB, sub).at(0, on(105));
        level_at(&bass_for(play, 0.5)[4800..], 880.0)
    };
    let (tone, sub, both) = (high(1.0, 0.0), high(0.0, 1.0), high(1.0, 1.0));
    assert!(both > 0.97 * (tone + sub), "{tone} {sub} {both}");
    assert_eq!(table::<EdmBass>().descriptor.id.as_str(), "noot.edm_bass");
}

#[test]
fn a_note_of_an_edm_bass_starts_where_its_bend_says_and_falls_to_its_pitch_over_the_bend_time() {
    // An octave over, and two seconds to come down. A note at 110 Hz has 11 cycles in a tenth of a second.
    let play = plain_bass().set(edm_bass::BEND_FROM, 12.0).set(edm_bass::BEND_TIME, 2000.0).at(0, on(69));
    let sound = bass_for(play, 3.5);
    // The count starts a hundredth of a second in: the drive rings a little as a note starts.
    let start = cycles(&sound[480..seconds(0.1)]);
    assert!((17..=20).contains(&start), "it starts near 220 Hz: {start}");
    let half_way = cycles(&sound[seconds(0.5)..seconds(0.6)]);
    assert!((13..=15).contains(&half_way), "it falls fast at first: {half_way}");
    assert!(cents_from(&sound[seconds(2.5)..], 110.0).abs() <= 3.0, "and is at its pitch after the time");
    // With no bend it is at its pitch from the start.
    let straight = bass_for(plain_bass().set(edm_bass::BEND_TIME, 2000.0).at(0, on(69)), 0.5);
    assert_eq!(cycles(&straight[480..480 + seconds(0.1)]), 11);
}

/// How much of a sound is in its high end around a time in seconds, over a stretch that is
/// `long` seconds.
fn bright_around(sound: &[f32], at: f32, long: f32) -> f32 {
    high_end(&sound[seconds(at - long / 2.0)..seconds(at + long / 2.0)])
}

#[test]
fn the_wobble_opens_and_shuts_the_filter_in_time_with_the_song() {
    // The song is at 120 beats a minute, so a beat is half a second. The wobble starts shut
    // with its note, is open half way through each turn, and is shut again at the end of it.
    for (rate, beats) in edm_bass::BEATS.into_iter().enumerate() {
        let turn = 0.5 * beats;
        let sound = bass_for(saw_bass().set(edm_bass::WOBBLE_RATE, rate as f32).at(0, on(81)), 2.2 * turn);
        let (open, shut) =
            (bright_around(&sound, 1.5 * turn, turn / 4.0), bright_around(&sound, 2.0 * turn, turn / 4.0));
        assert!(open > 2.0 * shut, "a turn of {beats} beats: {open} {shut}");
    }
    let rates = table::<EdmBass>().descriptor.params.as_slice()[edm_bass::WOBBLE_RATE].labels.as_slice();
    let names: Vec<&str> = rates.iter().map(|rate| rate.as_str()).collect();
    assert_eq!(names[..5], ["4 beats", "2 beats", "1 beat", "3/4 beat", "2/3 beat"]);
    assert_eq!(names[5..], ["1/2 beat", "1/3 beat", "1/4 beat", "1/6 beat", "1/8 beat"]);

    // At half the tempo a turn takes twice as long.
    let one_beat = saw_bass().set(edm_bass::WOBBLE_RATE, edm_bass::ONE_BEAT).at(0, on(81));
    let slow = bass_for(Play { tempo: 60.0, ..one_beat }, 2.2);
    assert!(bright_around(&slow, 1.5, 0.1) > 2.0 * bright_around(&slow, 1.0, 0.1), "open, where it was shut");
    assert!(bright_around(&slow, 1.5, 0.1) > 2.0 * bright_around(&slow, 2.0, 0.1));

    // It starts again with each note: a note that comes three tenths of a second into the
    // song is shut half a second after it.
    let late = saw_bass().set(edm_bass::WOBBLE_RATE, edm_bass::ONE_BEAT).at(0, on(81)).at(seconds(0.3), on(81));
    let late = bass_for(late, 1.0);
    assert!(bright_around(&late, 0.55, 0.1) > 2.0 * bright_around(&late, 0.8, 0.1));

    // With no wobble the filter is still.
    let still = bass_for(saw_bass().set(edm_bass::WOBBLE, 0.0).at(0, on(81)), 1.0);
    let (one, other) = (bright_around(&still, 0.25, 0.1), bright_around(&still, 0.5, 0.1));
    assert!((one / other - 1.0).abs() < 0.02, "{one} {other}");
}

#[test]
fn the_wave_of_the_wobble_says_where_a_note_starts_and_how_the_filter_moves() {
    // One turn for each beat: half a second.
    let shaped = |shape: f32| {
        let play = saw_bass().set(edm_bass::WOBBLE_RATE, edm_bass::ONE_BEAT).set(edm_bass::WOBBLE_WAVE, shape);
        bass_for(play.at(0, on(81)), 1.1)
    };
    let around = |shape: f32, at: f32| bright_around(&shaped(shape), at, 0.04);
    // Sine and triangle are shut at the start of a turn and open in the middle of it.
    for shape in [edm_bass::SINE, edm_bass::TRIANGLE] {
        assert!(around(shape, 0.75) > 2.0 * around(shape, 0.53), "shape {shape}");
        assert!(around(shape, 0.75) > 2.0 * around(shape, 0.97), "shape {shape}");
    }
    // A ramp up opens all through the turn and then shuts at once.
    assert!(around(edm_bass::RAMP_UP, 0.97) > 2.0 * around(edm_bass::RAMP_UP, 0.53));
    assert!(around(edm_bass::RAMP_UP, 0.97) > 1.2 * around(edm_bass::RAMP_UP, 0.75));
    // A ramp down is open at once and shuts all through the turn.
    assert!(around(edm_bass::RAMP_DOWN, 0.53) > 2.0 * around(edm_bass::RAMP_DOWN, 0.97));
    assert!(around(edm_bass::RAMP_DOWN, 0.03) > 2.0 * around(edm_bass::SINE, 0.03), "also at the start of a note");
    // A square is open for the first half of the turn and shut for the second.
    assert!(around(edm_bass::STEPS, 0.6) > 2.0 * around(edm_bass::STEPS, 0.9));
    assert!((around(edm_bass::STEPS, 0.6) / around(edm_bass::STEPS, 0.7) - 1.0).abs() < 0.1);
}

#[test]
fn the_filter_of_an_edm_bass_is_a_low_pass_a_band_pass_or_a_mouth() {
    // A saw at 55 Hz, which has an overtone at every 55 Hz, through a filter that is still.
    let through = |kind: f32, cutoff: f32| {
        let play = saw_bass().set(edm_bass::WOBBLE, 0.0).set(edm_bass::FILTER, kind).set(edm_bass::CUTOFF, cutoff);
        bass_for(play.set(edm_bass::RESONANCE, 0.5).at(0, on(57)), 1.0)
    };
    // How loud the note is against its overtone at 1100 Hz. In a saw it is 20 times as loud.
    let note_to_high = |sound: &[f32]| level_at(sound, 55.0) / level_at(sound, 1100.0);
    let open = note_to_high(&through(edm_bass::LOW_PASS, 18_000.0));
    assert!((15.0..25.0).contains(&open), "{open}");
    let low = note_to_high(&through(edm_bass::LOW_PASS, 300.0));
    assert!(low > 20.0 * open, "a low-pass takes the high end away: {low}");
    let band = note_to_high(&through(edm_bass::BAND_PASS, 1100.0));
    assert!(band < 0.2 * open, "a band-pass takes the note away and keeps what is at its cutoff: {band}");

    // The vowel filter is a mouth. A low cutoff is oo, with tones at 350 and 600 Hz. A high
    // cutoff is ee, with tones at 250 and 1750 Hz. The saw has overtones at 605 and 1760 Hz.
    let (oo, ee) = (through(edm_bass::VOWEL, 100.0), through(edm_bass::VOWEL, 6400.0));
    assert!(level_at(&oo, 605.0) > 3.0 * level_at(&ee, 605.0));
    assert!(level_at(&ee, 1760.0) > 3.0 * level_at(&oo, 1760.0));
    let near =
        |tones: [f32; 3], vowel: [f32; 3]| tones.iter().zip(vowel).all(|(tone, of)| (tone / of - 1.0).abs() < 0.001);
    assert!(
        near(edm_bass::vowel_at(100.0), edm_bass::VOWELS[0]) && near(edm_bass::vowel_at(20.0), edm_bass::VOWELS[0])
    );
    assert!(near(edm_bass::vowel_at(6400.0), edm_bass::VOWELS[4]));
    // A cutoff of 800 Hz is three octaves up: ah, the vowel in the middle.
    assert!(near(edm_bass::vowel_at(800.0), edm_bass::VOWELS[2]));
    // Between two vowels the tones are between theirs: oo and oh have 600 and 750 Hz.
    let between = edm_bass::vowel_at(100.0 * 2f32.powf(0.75))[1];
    assert!((between - (600.0f32 * 750.0).sqrt()).abs() < 1.0, "{between}");
    // More resonance makes the vowel clearer: its tones stand further out of the rest.
    let clear = |resonance: f32| {
        let play = saw_bass().set(edm_bass::WOBBLE, 0.0).set(edm_bass::FILTER, edm_bass::VOWEL);
        let sound = bass_for(play.set(edm_bass::CUTOFF, 800.0).set(edm_bass::RESONANCE, resonance).at(0, on(57)), 1.0);
        level_at(&sound, 605.0) / level_at(&sound, 825.0)
    };
    assert!(clear(1.0) > 2.0 * clear(0.0), "{} {}", clear(1.0), clear(0.0));
}

#[test]
fn the_envelope_of_an_edm_bass_opens_its_filter_at_the_start_of_a_note() {
    let play = saw_bass().set(edm_bass::WOBBLE, 0.0).set(edm_bass::FILTER_ENV, 4.0).set(edm_bass::ENV_DECAY, 200.0);
    let sound = bass_for(Play { params: play.params.clone(), ..saw_bass() }.at(0, on(69)), 1.0);
    let (start, later) = (high_end(&sound[..seconds(0.05)]), high_end(&sound[seconds(0.5)..seconds(0.55)]));
    assert!(start > 3.0 * later, "{start} {later}");
    // It settles where its sustain says: at 1 the filter stays where the note started.
    let stays = bass_for(play.set(edm_bass::ENV_SUSTAIN, 1.0).at(0, on(69)), 1.0);
    let (start, later) = (high_end(&stays[..seconds(0.05)]), high_end(&stays[seconds(0.5)..seconds(0.55)]));
    assert!((start / later - 1.0).abs() < 0.1, "{start} {later}");
}

/// The share of a sound that is at its top or its bottom, to within a fiftieth.
fn share_at_the_peaks(sound: &[f32]) -> f32 {
    let top = 0.98 * peak(sound);
    sound.iter().filter(|x| x.abs() > top).count() as f32 / sound.len() as f32
}

#[test]
fn the_drive_of_an_edm_bass_adds_overtones_and_each_type_has_its_own_shape() {
    let driven = |amount: f32, kind: f32| {
        let play = plain_bass().set(edm_bass::DRIVE, amount).set(edm_bass::DRIVE_TYPE, kind);
        bass_for(play.at(0, on(69)), 1.1)[4800..].to_vec()
    };
    assert!(overtone_of_low_a(&driven(0.0, edm_bass::SOFT), 3.0) < 0.04, "with no drive the sine is all but clean");
    // A quarter of the way up, the sine is pushed to one and a half times what the drive takes.
    let (soft, hard) = (driven(0.25, edm_bass::SOFT), driven(0.25, edm_bass::HARD));
    assert!(overtone_of_low_a(&soft, 3.0) > 0.08, "{}", overtone_of_low_a(&soft, 3.0));
    // Soft rounds the peaks off, and hard cuts them off flat: more of the wave is at its top.
    assert!(share_at_the_peaks(&soft) < 0.3, "{}", share_at_the_peaks(&soft));
    assert!(share_at_the_peaks(&hard) > 0.45, "{}", share_at_the_peaks(&hard));
    assert!(peak(&hard) < 1.1 && peak(&soft) < 1.0);
    // Fold turns the peaks back: the wave goes through the middle more often than its note
    // does, which is 110 times a second.
    let fold = driven(0.5, edm_bass::FOLD);
    assert!(cycles(&fold) > 300, "{}", cycles(&fold));
    assert_eq!(cycles(&driven(0.5, edm_bass::HARD)), 110);
    assert!(peak(&fold) < 1.1);
}

#[test]
fn the_drive_can_come_after_the_filter_or_before_it() {
    // A saw at 55 Hz, a low-pass at 300 Hz and a hard drive.
    let placed = |place: f32| {
        let play = saw_bass().set(edm_bass::WOBBLE, 0.0).set(edm_bass::CUTOFF, 300.0).set(edm_bass::DRIVE, 0.6);
        let play = play.set(edm_bass::DRIVE_TYPE, edm_bass::HARD).set(edm_bass::DRIVE_PLACE, place);
        bass_for(play.at(0, on(57)), 1.0)[4800..].to_vec()
    };
    let (after, before) = (placed(edm_bass::AFTER_FILTER), placed(edm_bass::BEFORE_FILTER));
    // After the filter, the drive makes new overtones that nothing takes away. Before the
    // filter, the filter smooths what the drive made.
    assert!(high_end(&after) > 3.0 * high_end(&before), "{} {}", high_end(&after), high_end(&before));
}

#[test]
fn the_wobble_can_bend_the_fm_tone_which_is_a_growl() {
    // The filter is open and still. One turn for each beat: half a second.
    let play = plain_bass().set(edm_bass::WOBBLE_FM, 0.5).set(edm_bass::WOBBLE_RATE, edm_bass::ONE_BEAT);
    let sound = bass_for(play.at(0, on(69)), 1.1);
    let (open, shut) = (bright_around(&sound, 0.75, 0.05), bright_around(&sound, 1.0, 0.05));
    assert!(open > 3.0 * shut, "{open} {shut}");
    assert!(overtone_of_low_a(&sound[seconds(0.975)..seconds(1.025)], 3.0) < 0.1, "at the bottom it is a sine");
}

#[test]
fn the_envelope_of_the_level_shapes_a_note_and_a_cut_stops_it_at_once() {
    // A slow attack is a reverse bass: the note comes up over a tenth of a second.
    let rises = bass_for(plain_bass().set(edm_bass::ATTACK, 100.0).at(0, on(69)), 0.3);
    let (start, risen) = (loudness(&rises[..seconds(0.02)]), loudness(&rises[seconds(0.12)..seconds(0.14)]));
    assert!(risen > 5.0 * start, "{start} {risen}");
    // It falls to its sustain level, and dies away after the key is let go.
    let play = plain_bass().set(edm_bass::DECAY, 100.0).set(edm_bass::SUSTAIN, 0.25).set(edm_bass::RELEASE, 100.0);
    let sound = bass_for(play.at(0, on(69)).at(seconds(0.5), off(69)), 1.0);
    let (top, held) = (peak(&sound[..seconds(0.02)]), peak(&sound[seconds(0.4)..seconds(0.5)]));
    assert!((held / top - 0.25).abs() < 0.02, "{top} {held}");
    assert_eq!(peak(&sound[seconds(0.8)..]), 0.0);
    // The key of another note does not stop it.
    let other = bass_for(plain_bass().at(0, on(69)).at(seconds(0.2), off(76)), 0.5);
    assert!(loudness(&other[seconds(0.4)..]) > 0.3);
    // A cut stops it in a few thousandths of a second, with no click.
    let cut = bass_for(plain_bass().at(0, on(69)).at(seconds(0.2), event(NOTE_CUT, 69, 69, 0.0)), 0.5);
    assert!(loudness(&cut[seconds(0.19)..seconds(0.2)]) > 0.3);
    assert_eq!(peak(&cut[seconds(0.21)..]), 0.0);
    assert!(biggest_step(&cut) < 0.02, "{}", biggest_step(&cut));
    // A louder key is a louder note, and a note moved to one side leaves the other.
    let soft = bass_for(plain_bass().at(0, event(NOTE_ON, 69, 69, 0.5)), 0.3);
    assert!((peak(&soft) / peak(&other) - 0.5).abs() < 0.01);
    let (left, right) = plain_bass().at(0, on(69)).at(0, event(NOTE_PAN, 69, 69, 1.0)).run(table::<EdmBass>(), 9600);
    assert!(peak(&left[4800..]) < 0.001 && peak(&right[4800..]) > 0.3);
}

#[test]
fn the_punch_of_an_edm_bass_makes_the_start_of_a_note_louder_and_leaves_the_rest() {
    // Two notes of a plain sine at 110 Hz, a quarter of a second apart. The first has died
    // away when the second starts.
    let hit = |punch: f32| {
        let play = plain_bass().set(edm_bass::RELEASE, 10.0).set(edm_bass::PUNCH, punch);
        bass_for(play.at(0, on(69)).at(seconds(0.2), off(69)).at(seconds(0.25), on(69)), 0.5)
    };
    let (plain, half, full) = (hit(0.0), hit(0.5), hit(1.0));
    // All the way up, a note starts four times as loud. The first peak of the sine comes a
    // few thousandths of a second in, when the hit has fallen a little.
    let start = |sound: &[f32], from: f32| peak(&sound[seconds(from)..seconds(from + 0.01)]);
    let (by_half, by_all) = (start(&half, 0.0) / start(&plain, 0.0), start(&full, 0.0) / start(&plain, 0.0));
    assert!((3.0..4.0).contains(&by_all), "{by_all}");
    assert!((1.9..2.5).contains(&by_half), "{by_half}");
    // A tenth of a second in, the hit is over: the note is as loud as it is with no punch.
    let rest = |sound: &[f32]| loudness(&sound[seconds(0.1)..seconds(0.2)]);
    assert!((rest(&full) / rest(&plain) - 1.0).abs() < 0.01, "{} {}", rest(&full), rest(&plain));
    // Every note has its hit.
    let again = start(&full, 0.25) / start(&plain, 0.25);
    assert!((3.0..4.0).contains(&again), "{again}");
    // So has a note that takes the place of one that still sounds.
    let over = |punch: f32| {
        let play = plain_bass().set(edm_bass::PUNCH, punch);
        bass_for(play.at(0, on(69)).at(seconds(0.25), on(76)), 0.5)
    };
    let taken = start(&over(1.0), 0.25) / start(&over(0.0), 0.25);
    assert!((2.8..4.0).contains(&taken), "{taken}");
}

#[test]
fn an_edm_bass_comes_with_wobbles_drops_and_the_basses_of_bounce_records() {
    let names: Vec<&str> = table::<EdmBass>().presets.as_slice().iter().map(|preset| preset.name.as_str()).collect();
    let wobbles = ["Wobble", "FM wobble", "Growl", "Talking", "Warp"];
    let others = ["Sub drop", "808", "Donk", "Hardbass", "Organ bass", "Reverse bass", "Hard kick"];
    assert_eq!(names, [&wobbles[..], &others[..]].concat());
    // The low A at 55 Hz for a second, in a song at 140 beats a minute.
    let played = |name: &str| {
        let play = Play { tempo: 140.0, ..preset_of(table::<EdmBass>(), name) };
        play.at(0, on(57)).at(seconds(1.0), off(57)).run(table::<EdmBass>(), seconds(4.0)).0
    };
    for name in &names {
        let sound = played(name);
        // The presets are about as loud as each other at their loudest.
        let most = sound.chunks(4800).map(loudness).fold(0.0, f32::max);
        assert!((0.15..0.27).contains(&most), "{name}: {most}");
        assert!(peak(&sound) < 0.6, "{name}: {}", peak(&sound));
        assert!(loudness(&sound[seconds(3.9)..]) < 0.002, "{name} has died away three seconds after its key");
    }
    // A new module is the wobble.
    let new = bass_for(Play::new(table::<EdmBass>()).at(0, on(57)), 0.5);
    assert_eq!(bass_for(preset_of(table::<EdmBass>(), "Wobble").at(0, on(57)), 0.5), new);

    // The donk is short and hollow: it has the third overtone of its note and not the
    // second, and it is all but gone after half a second with its key still down.
    let donk = played("Donk");
    let ring = &donk[seconds(0.1)..seconds(0.3)];
    assert!(level_at(ring, 165.0) > 5.0 * level_at(ring, 110.0), "{} {}", level_at(ring, 165.0), level_at(ring, 110.0));
    assert!(loudness(&donk[seconds(0.5)..seconds(0.6)]) < 0.1 * loudness(&donk[..seconds(0.1)]));
    // It has a knock: it is brighter in its first hundredths of a second than a moment later.
    assert!(high_end(&donk[..seconds(0.03)]) > 2.0 * high_end(&donk[seconds(0.2)..seconds(0.23)]));
    // The donk and the hardbass have punch: the hit at the start of the note is much louder
    // than the note is a tenth of a second in.
    for name in ["Donk", "Hardbass"] {
        let sound = played(name);
        let (hit, body) = (peak(&sound[..seconds(0.02)]), peak(&sound[seconds(0.1)..seconds(0.14)]));
        assert!(hit > 2.5 * body, "{name}: {hit} {body}");
    }

    // The sub drop falls: it starts two octaves over its note, and ends at it. 55 Hz has 11
    // cycles in a fifth of a second, and 220 Hz has 44.
    let drop = preset_of(table::<EdmBass>(), "Sub drop").at(0, on(57)).run(table::<EdmBass>(), seconds(4.0)).0;
    let start = cycles(&drop[480..480 + seconds(0.05)]);
    assert!((9..=11).contains(&start), "near 220 Hz at first: {start} cycles in a twentieth of a second");
    assert_eq!(cycles(&drop[seconds(3.0)..seconds(3.2)]), 11);
    // The hard kick starts high too, and is at its note after a quarter of a second.
    let kick = played("Hard kick");
    // At 55 Hz there are under three cycles in a twentieth of a second.
    let start = cycles(&kick[480..480 + seconds(0.05)]);
    assert!(start >= 5, "{start}");
    assert!(cents_from(&kick[seconds(0.4)..seconds(0.9)], 55.0).abs() <= 5.0);
    // The reverse bass comes up: it is louder after a tenth of a second than at its start.
    let reverse = played("Reverse bass");
    assert!(loudness(&reverse[seconds(0.1)..seconds(0.13)]) > 3.0 * loudness(&reverse[..seconds(0.03)]));
    // The wobble of a new module turns once for each half beat: at 140 beats a minute, that
    // is 14 times in three seconds.
    let wobble = Play { tempo: 140.0, ..Play::new(table::<EdmBass>()) }.at(0, on(81));
    let wobble = bass_for(wobble, 3.0);
    let bright: Vec<f32> = wobble.chunks(960).map(high_end).collect();
    let middle = bright.iter().sum::<f32>() / bright.len() as f32;
    let (mut opens, mut shut) = (0, true);
    for level in bright {
        if shut && level > 1.3 * middle {
            (opens, shut) = (opens + 1, false);
        } else if level < 0.7 * middle {
            shut = true;
        }
    }
    assert_eq!(opens, 14);
}

// ---- Metal drums: pieces of metal that are hit

/// A kit of metal at full volume.
fn metal_kit() -> Play<'static> {
    Play::new(table::<MetalDrums>()).set(metal::VOLUME, 0.0)
}

/// Two seconds of the left side of what a kit of metal plays.
fn clang(play: Play) -> Vec<f32> {
    play.run(table::<MetalDrums>(), 96_000).0
}

/// The key of a piece of metal, in the octave of middle C.
fn key_of(piece: i32) -> i32 {
    60 + piece
}

/// A hit on a piece of metal with all force.
fn hit_on(piece: i32) -> Event {
    on(key_of(piece))
}

/// A hit on a piece of metal with a share of all force.
fn hit_with(force: f32, piece: i32) -> Event {
    event(NOTE_ON, key_of(piece) as u32, key_of(piece), force)
}

/// How loud a tone of `hz` is in the 50 ms of a sound from `from`.
fn tone_in(sound: &[f32], from: usize, hz: f32) -> f32 {
    level_at(&sound[from..from + 2400], hz)
}

#[test]
fn the_metal_drums_are_silent_until_a_hit_and_each_note_plays_its_piece_in_any_octave() {
    let (left, right) = metal_kit().at(4800, hit_on(metal::BAR)).run(table::<MetalDrums>(), 14_400);
    assert_eq!(peak(&left[..4800]), 0.0);
    assert!(peak(&left[4800..]) > 0.2, "{}", peak(&left[4800..]));
    assert_eq!(left, right, "a hit is in the middle");

    let pieces: Vec<Vec<f32>> = (0..12).map(|piece| clang(metal_kit().at(0, hit_on(piece)))).collect();
    for (piece, sound) in pieces.iter().enumerate() {
        assert!(peak(sound) > 0.2, "the piece at note {piece}: {}", peak(sound));
        let three_octaves_down = on(24 + piece as i32);
        assert_eq!(*sound, clang(metal_kit().at(0, three_octaves_down)), "the piece at note {piece}");
        assert!(pieces[..piece].iter().all(|other| other != sound), "no two notes play the same: {piece}");
    }
}

#[test]
fn a_piece_of_metal_sounds_at_its_pitch_with_overtones_that_do_not_fit_it() {
    // A bar that rings for long, hit with a steel hammer.
    let bar = |pitch: f32| {
        let play = metal_kit().set(metal::BAR_PITCH, pitch).set(metal::BAR_RING, 4000.0).set(metal::BEATER, 1.0);
        clang(play.at(0, hit_on(metal::BAR)))[..9600].to_vec()
    };
    let sound = bar(1000.0);
    let lowest = level_at(&sound, 1000.0);
    assert!(lowest > 0.05, "{lowest}");
    // The overtones of a bar that is free at both ends are not whole numbers of times its pitch.
    for times in [2.757, 5.404] {
        let overtone = level_at(&sound, 1000.0 * times) / lowest;
        assert!(overtone > 0.2, "the overtone at {times}: {overtone}");
    }
    for times in [2.0, 3.0, 4.0, 5.0] {
        let overtone = level_at(&sound, 1000.0 * times) / lowest;
        assert!(overtone < 0.02, "a string would have an overtone at {times}: {overtone}");
    }
    // The pitch setting moves all of them.
    let moved = bar(1500.0);
    assert!(level_at(&moved, 1500.0) > 0.8 * lowest && level_at(&moved, 1000.0) < 0.02 * lowest);
    assert!(level_at(&moved, 1500.0 * 2.757) > 0.2 * lowest);
}

#[test]
fn the_three_pipes_are_a_fifth_and_an_octave_apart() {
    let kit = || metal_kit().set(metal::PIPE_PITCH, 200.0).set(metal::PIPE_RING, 4000.0);
    for (pipe, hz) in [(metal::LOW_PIPE, 200.0), (metal::MID_PIPE, 300.0), (metal::HIGH_PIPE, 400.0)] {
        let sound = clang(kit().at(0, hit_on(pipe)))[..9600].to_vec();
        let lowest = level_at(&sound, hz);
        assert!(lowest > 0.05, "the pipe at {hz} Hz: {lowest}");
        for other in [200.0, 300.0, 400.0].into_iter().filter(|other| *other != hz) {
            assert!(level_at(&sound, other) < 0.05 * lowest, "the pipe at {hz} Hz has nothing at {other} Hz");
        }
        // The second tone of a tube is 2.71 times its lowest.
        assert!(level_at(&sound, 2.71 * hz) > 0.2 * lowest, "the pipe at {hz} Hz");
    }
}

#[test]
fn a_piece_rings_for_the_time_of_its_ring_and_its_high_tones_die_sooner() {
    let bar = |ring: f32, dull: f32| {
        let play = metal_kit().set(metal::BAR_PITCH, 1000.0).set(metal::BAR_RING, ring).set(metal::BEATER, 1.0);
        clang(play.set(metal::DULL, dull).at(0, hit_on(metal::BAR)))
    };
    // After the time of its ring, the lowest tone is a thousandth of what it was. After half
    // of that time it is a thirty-second.
    let clean = bar(1000.0, 0.0);
    let after_half = tone_in(&clean, 24_000, 1000.0) / tone_in(&clean, 0, 1000.0);
    assert!((0.028..0.036).contains(&after_half), "{after_half}");
    assert!(peak(&clean[48_000..]) < 0.002 * peak(&clean), "60 dB down after its ring");
    assert_eq!(peak(&clean[72_000..]), 0.0, "and then it is silence, not a very small number");
    let long = bar(4000.0, 0.0);
    let after_an_eighth = tone_in(&long, 24_000, 1000.0) / tone_in(&long, 0, 1000.0);
    assert!((0.39..0.46).contains(&after_an_eighth), "{after_an_eighth}");

    // How much of a tone is left after a tenth of a second.
    let left_of = |sound: &[f32], hz: f32| tone_in(sound, 4800, hz) / tone_in(sound, 0, hz);
    let (low, high) = (left_of(&clean, 1000.0), left_of(&clean, 2757.0));
    assert!((0.45..0.55).contains(&low), "{low}");
    assert!((0.3..0.4).contains(&high), "in clean steel the high tone dies a little sooner: {high}");
    // In dull metal it dies far sooner, and the lowest tone rings as before.
    let dull = bar(1000.0, 1.0);
    assert!(left_of(&dull, 2757.0) < 0.05 * high, "{}", left_of(&dull, 2757.0));
    assert!((left_of(&dull, 1000.0) / low - 1.0).abs() < 0.02);
}

#[test]
fn a_harder_beater_and_a_harder_hit_give_a_piece_more_of_its_high_tones() {
    let lid = |beater: f32, force: f32| {
        let play = metal_kit().set(metal::RATTLE, 0.0).set(metal::BEND, 0.0).set(metal::BEATER, beater);
        clang(play.at(0, hit_with(force, metal::LID)))[..2400].to_vec()
    };
    let (mallet, stick, hammer) = (lid(0.0, 1.0), lid(0.5, 1.0), lid(1.0, 1.0));
    assert!(brightness(&stick) > 1.5 * brightness(&mallet), "{} {}", brightness(&stick), brightness(&mallet));
    assert!(brightness(&hammer) > 1.2 * brightness(&stick), "{} {}", brightness(&hammer), brightness(&stick));
    // The lowest tone of the lid, at 260 Hz, is there with every beater.
    for sound in [&mallet, &stick, &hammer] {
        assert!(level_at(sound, 260.0) > 0.05, "{}", level_at(sound, 260.0));
    }
    // A key that is hit half as hard is softer, and it is a softer beater.
    let gentle = lid(0.5, 0.5);
    assert!(peak(&gentle) < 0.5 * peak(&stick), "{} {}", peak(&gentle), peak(&stick));
    assert!(brightness(&gentle) < 0.9 * brightness(&stick), "{} {}", brightness(&gentle), brightness(&stick));
}

#[test]
fn a_second_hit_adds_to_a_piece_that_still_rings() {
    // A pipe at 100 Hz that rings for long: one turn of its tone is 480 frames. A soft mallet
    // gives little but that tone.
    let pipe = || {
        let kit = metal_kit().set(metal::PIPE_PITCH, 100.0).set(metal::PIPE_RING, 8000.0).set(metal::BEATER, 0.0);
        kit.at(0, hit_on(metal::LOW_PIPE))
    };
    let tone = |play: Play| level_at(&clang(play)[9600..19_200], 100.0);
    let once = tone(pipe());
    // A hit ten whole turns later pushes the pipe the way it moves: the two add.
    let in_step = tone(pipe().at(4800, hit_on(metal::LOW_PIPE))) / once;
    assert!((1.9..2.2).contains(&in_step), "{in_step}");
    // A hit half a turn after that pushes against it, and all but stops it.
    let against = tone(pipe().at(4800 + 240, hit_on(metal::LOW_PIPE))) / once;
    assert!(against < 0.15, "{against}");
}

#[test]
fn every_hit_on_a_piece_that_is_silent_is_the_same_sound() {
    for piece in [metal::LID, metal::CHAIN, metal::SHEET] {
        let kit = metal_kit().set(metal::SHEET_RING, 500.0).set(metal::RATTLE, 1.0);
        let sound = kit.at(0, hit_on(piece)).at(96_000, hit_on(piece)).run(table::<MetalDrums>(), 144_000).0;
        assert!(peak(&sound[..48]) > 0.01, "the piece at note {piece} sounds from its first millisecond");
        assert_eq!(sound[..48_000], sound[96_000..], "the piece at note {piece}");
    }
}

#[test]
fn the_tick_is_the_plate_held_and_it_stops_a_plate_that_rings() {
    let plate = clang(metal_kit().at(0, hit_on(metal::PLATE)));
    let tick = clang(metal_kit().at(0, hit_on(metal::TICK)));
    // It is the same piece, hit the same way.
    let alike = peak(&tick[..96]) / peak(&plate[..96]);
    assert!((0.8..1.25).contains(&alike), "{alike}");
    let later = |sound: &[f32]| loudness(&sound[9600..14_400]);
    assert!(later(&plate) > 0.005, "{}", later(&plate));
    assert!(later(&tick) < 0.01 * later(&plate), "after 200 ms the tick is over: {}", later(&tick));

    let stopped = clang(metal_kit().at(0, hit_on(metal::PLATE)).at(2400, hit_on(metal::TICK)));
    assert!(later(&stopped) < 0.05 * later(&plate), "{}", later(&stopped));
    // It stops no other piece.
    let anvil = clang(metal_kit().at(0, hit_on(metal::ANVIL)));
    let with_a_tick = clang(metal_kit().at(0, hit_on(metal::ANVIL)).at(2400, hit_on(metal::TICK)));
    assert!(later(&with_a_tick) > 0.95 * later(&anvil));
}

#[test]
fn a_hard_hit_bends_a_thin_piece_up_and_it_falls_back() {
    // A lid at 500 Hz that rings for long, hit with a soft mallet, which gives little but its
    // lowest tone: 50 turns in a tenth of a second.
    let lid = |bend: f32, force: f32| {
        let kit = metal_kit().set(metal::LID_PITCH, 500.0).set(metal::LID_RING, 2000.0).set(metal::BEATER, 0.0);
        clang(kit.set(metal::RATTLE, 0.0).set(metal::BEND, bend).at(0, hit_with(force, metal::LID)))
    };
    let turns = |sound: &[f32], from: usize| cycles(&sound[from..from + 4800]);
    let flat = lid(0.0, 1.0);
    assert!((49..=51).contains(&turns(&flat, 0)), "{}", turns(&flat, 0));
    // With three semitones of bend it starts near 595 Hz and comes down.
    let bent = lid(3.0, 1.0);
    assert!((55..=58).contains(&turns(&bent, 0)), "{}", turns(&bent, 0));
    assert!((49..=51).contains(&turns(&bent, 48_000)), "{}", turns(&bent, 48_000));
    // A softer hit bends it less.
    let gentle = turns(&lid(3.0, 0.5), 0);
    assert!((51..55).contains(&gentle), "{gentle}");

    // A bar is stiff: the setting does nothing to it.
    let bar = |bend: f32| clang(metal_kit().set(metal::BEND, bend).at(0, hit_on(metal::BAR)));
    assert_eq!(bar(0.0), bar(3.0));
}

#[test]
fn the_loose_parts_of_a_piece_rattle_while_it_moves_far_enough_and_then_stop_at_once() {
    let lid = |rattle: f32, force: f32| {
        let kit = metal_kit().set(metal::LID_RING, 1000.0).set(metal::BEND, 0.0).set(metal::RATTLE, rattle);
        clang(kit.at(0, hit_with(force, metal::LID)))
    };
    let plain = lid(0.0, 1.0);
    let rattle: Vec<f32> = lid(1.0, 1.0).iter().zip(&plain).map(|(with, without)| with - without).collect();
    assert!(loudness(&rattle[..2400]) > 0.03, "{}", loudness(&rattle[..2400]));
    assert!(high_end(&rattle[..2400]) > 5.0 * high_end(&plain[..2400]), "it is a noise high over the lid");
    // The lowest tone of the lid falls to the share at which its loose parts lie still after
    // about 0.27 of its ring. From then on there is no rattle at all, and the lid rings on.
    let last = rattle.iter().rposition(|x| x.abs() > 1e-5).unwrap();
    assert!((0.2 * RATE as f32..0.3 * RATE as f32).contains(&(last as f32)), "{last}");
    assert!(loudness(&rattle[last - 2400..last]) > 0.0003, "it does not fade to nothing first");
    assert!(loudness(&plain[last..last + 4800]) > 0.01, "{}", loudness(&plain[last..last + 4800]));
    // Half of the setting is half of the rattle.
    let half: Vec<f32> = lid(0.5, 1.0).iter().zip(&plain).map(|(with, without)| with - without).collect();
    assert!((loudness(&half[..2400]) / loudness(&rattle[..2400]) - 0.5).abs() < 0.01);
    // A hit that is too soft to lift the loose parts has none.
    assert_eq!(lid(1.0, 0.1), lid(0.0, 0.1));
    // A pipe has no loose parts.
    let pipe = |rattle: f32| clang(metal_kit().set(metal::RATTLE, rattle).at(0, hit_on(metal::LOW_PIPE)));
    assert_eq!(pipe(1.0), pipe(0.0));
}

/// The frames at which the links of a chain fall: where 5 ms of its sound are more than
/// twice as loud as the 5 ms before.
fn links_in(sound: &[f32]) -> Vec<usize> {
    let loud: Vec<f32> = sound.chunks(240).map(loudness).collect();
    (1..loud.len()).filter(|at| loud[*at] > 2.0 * loud[at - 1] && loud[*at] > 1e-4).map(|at| at * 240).collect()
}

#[test]
fn the_chain_is_many_small_hits_that_come_more_and_more_slowly_for_its_length() {
    let chain = |length: f32| clang(metal_kit().set(metal::CHAIN_LENGTH, length).at(0, hit_on(metal::CHAIN)));
    let long = chain(1000.0);
    // One link rings for 70 ms. The chain is still there long after that.
    assert!(loudness(&long[14_400..19_200]) > 0.2 * loudness(&long[..4800]), "{}", loudness(&long[14_400..19_200]));
    assert!(peak(&long[38_400..48_000]) > 0.001, "a link falls in its last fifth: {}", peak(&long[38_400..48_000]));
    assert_eq!(peak(&long[57_600..]), 0.0, "0.2 s after its length it is over");
    // A short chain is over when the long one is still falling.
    let short = chain(100.0);
    assert!(peak(&short[..4800]) > 0.1);
    assert_eq!(peak(&short[14_400..]), 0.0);

    // At first the links fall too fast to tell apart. From 0.3 s on they can be counted, and
    // the later ones are further apart.
    let links: Vec<usize> = links_in(&long).into_iter().filter(|at| *at >= 14_400).collect();
    assert!(links.len() >= 6, "{links:?}");
    let gaps: Vec<usize> = links.windows(2).map(|pair| pair[1] - pair[0]).collect();
    let (early, late) = gaps.split_at(gaps.len() / 2);
    let mean = |gaps: &[usize]| gaps.iter().sum::<usize>() as f32 / gaps.len() as f32;
    assert!(mean(late) > 1.3 * mean(early), "{gaps:?}");
    // In the first 0.3 s more links fall than in all the time after.
    let turns = |from: usize, to: usize| cycles(&long[from..to]) as f32 / (to - from) as f32;
    assert!(turns(0, 4800) > 0.02, "the links are high tones, from 1 kHz up: {}", turns(0, 4800));
}

#[test]
fn the_shimmer_of_the_sheet_comes_up_after_the_hit_and_dies_with_the_sheet() {
    // The tones of the sheet are under 1100 Hz. Its shimmer is a noise far over them: what
    // is counted here is how loud the turns are that the sound takes from frame to frame.
    let shimmer_of = |sound: &[f32], from: usize| {
        let turns: Vec<f32> = sound[from..from + 2400].windows(3).map(|w| w[2] - 2.0 * w[1] + w[0]).collect();
        loudness(&turns)
    };
    let sheet = |force: f32| clang(metal_kit().set(metal::RATTLE, 0.0).at(0, hit_with(force, metal::SHEET)));
    let sound = sheet(1.0);
    let (at_the_hit, later, at_the_end) = (shimmer_of(&sound, 0), shimmer_of(&sound, 9600), shimmer_of(&sound, 91_200));
    assert!(later > 1.5 * at_the_hit, "{later} {at_the_hit}");
    assert!(at_the_end < 0.05 * later, "{at_the_end} {later}");
    // A hit half as hard has a quarter of the shimmer.
    let gentle = shimmer_of(&sheet(0.5), 9600) / later;
    assert!((0.2..0.3).contains(&gentle), "{gentle}");
    // A bar has none.
    let bar = clang(metal_kit().at(0, hit_on(metal::BAR)));
    assert!(shimmer_of(&bar, 9600) < 0.2 * later);
}

#[test]
fn a_piece_of_metal_rings_on_when_its_key_is_let_go_and_stops_when_it_is_cut() {
    let key = key_of(metal::ANVIL);
    let anvil = || metal_kit().at(0, hit_on(metal::ANVIL));
    let rings = clang(anvil());
    assert_eq!(clang(anvil().at(2400, off(key))), rings, "letting the key go does nothing");

    let cut = clang(anvil().at(2400, event(NOTE_CUT, key as u32, key, 0.0)));
    assert_eq!(cut[..2400], rings[..2400]);
    assert!(peak(&cut[2400..2520]) > 0.01, "it fades out");
    assert_eq!(peak(&cut[2880..]), 0.0, "and is silent 10 ms after the cut");
    assert!(biggest_step(&cut) <= 1.05 * biggest_step(&rings), "it does not click");
    // The cut of another note does not stop it.
    let other = key_of(metal::BAR);
    assert_eq!(clang(anvil().at(2400, event(NOTE_CUT, other as u32, other, 0.0))), rings);

    // "All notes off" stops every piece, and the chain falls no further.
    let all = [metal::BARREL, metal::LOW_PIPE, metal::PLATE, metal::SHEET, metal::CHAIN];
    let kit = all.iter().fold(metal_kit().set(metal::CHAIN_LENGTH, 1000.0), |kit, piece| kit.at(0, hit_on(*piece)));
    let stopped = clang(kit.at(2400, event(ALL_NOTES_OFF, 0, 0, 0.0)));
    assert!(peak(&stopped[..2400]) > 0.5);
    assert_eq!(peak(&stopped[2880..]), 0.0);
}

#[test]
fn a_hit_on_metal_can_be_made_softer_and_put_to_one_side_while_it_rings() {
    let key = key_of(metal::LOW_PIPE);
    let pipe = || metal_kit().set(metal::PIPE_RING, 4000.0).at(0, hit_on(metal::LOW_PIPE));
    let (left, right) = pipe().run(table::<MetalDrums>(), 14_400);
    assert_eq!(left, right);
    let later = |sound: &[f32]| loudness(&sound[9600..]);

    let softer = pipe().at(2400, event(NOTE_VOLUME, key as u32, key, 0.5)).run(table::<MetalDrums>(), 14_400).0;
    assert!((later(&softer) / later(&left) - 0.5).abs() < 0.01, "{}", later(&softer) / later(&left));

    let to_the_left = event(NOTE_PAN, key as u32, key, -1.0);
    let (on_the_left, on_the_right) = pipe().at(2400, to_the_left).run(table::<MetalDrums>(), 14_400);
    assert!(later(&on_the_left) > 0.05 && later(&on_the_right) < 0.001 * later(&on_the_left));
    assert!(biggest_step(&on_the_right) <= 1.05 * biggest_step(&right), "it moves there with no click");
    // The next hit is in the middle again.
    let (left, right) = pipe().at(0, to_the_left).at(4800, hit_on(metal::LOW_PIPE)).run(table::<MetalDrums>(), 14_400);
    assert!((later(&right) / later(&left) - 1.0).abs() < 0.01);
}

#[test]
fn each_piece_of_metal_has_its_level_and_the_tick_has_that_of_the_plate() {
    let levels: [(usize, &[i32]); 9] = [
        (metal::BARREL_LEVEL, &[metal::BARREL]),
        (metal::BAR_LEVEL, &[metal::BAR]),
        (metal::LID_LEVEL, &[metal::LID]),
        (metal::CHAIN_LEVEL, &[metal::CHAIN]),
        (metal::CAN_LEVEL, &[metal::CAN]),
        (metal::PIPE_LEVEL, &[metal::LOW_PIPE, metal::MID_PIPE, metal::HIGH_PIPE]),
        (metal::PLATE_LEVEL, &[metal::TICK, metal::PLATE]),
        (metal::ANVIL_LEVEL, &[metal::ANVIL]),
        (metal::SHEET_LEVEL, &[metal::SHEET]),
    ];
    for (level, its_pieces) in levels {
        for piece in 0..12 {
            let sound = metal_kit().set(level, 0.0).at(0, hit_on(piece)).run(table::<MetalDrums>(), 4800).0;
            assert_eq!(peak(&sound) == 0.0, its_pieces.contains(&piece), "setting {level}, the piece at note {piece}");
        }
    }
    // Half the level is half as loud, and so is 6 dB less of the volume of the kit.
    let anvil = |level: f32, volume: f32| {
        let kit = Play::new(table::<MetalDrums>()).set(metal::ANVIL_LEVEL, level).set(metal::VOLUME, volume);
        peak(&kit.at(0, hit_on(metal::ANVIL)).run(table::<MetalDrums>(), 4800).0)
    };
    assert!((anvil(0.5, 0.0) / anvil(1.0, 0.0) - 0.5).abs() < 0.001);
    assert!((anvil(1.0, -6.0) / anvil(1.0, 0.0) - 0.501).abs() < 0.001);
}

#[test]
fn the_pieces_of_a_new_kit_of_metal_are_about_as_loud_as_each_other() {
    let peaks: Vec<f32> = (0..12).map(|piece| peak(&clang(metal_kit().at(0, hit_on(piece))))).collect();
    let (quietest, loudest) = (peaks.iter().copied().fold(1.0, f32::min), peaks.iter().copied().fold(0.0, f32::max));
    assert!(loudest < 1.0 && quietest > 0.4 * loudest, "{peaks:?}");
}

#[test]
fn every_kit_of_metal_that_comes_with_the_module_plays_all_its_pieces() {
    let presets = table::<MetalDrums>().presets.as_slice();
    let names: Vec<&str> = presets.iter().map(|preset| preset.name.as_str()).collect();
    assert_eq!(names, ["Scrapyard", "Workshop", "Shipyard", "Tin cans", "Bells", "Soft mallets"]);
    assert!(presets[0].sets.as_slice().is_empty(), "the first is a new module");
    for name in names {
        for piece in 0..12 {
            // A kit is at 6 dB under full volume. The soft mallets are at 3 dB under it.
            let sound =
                preset_of(table::<MetalDrums>(), name).at(0, hit_on(piece)).run(table::<MetalDrums>(), 48_000).0;
            assert!((0.08..0.6).contains(&peak(&sound)), "{name}, the piece at note {piece}: {}", peak(&sound));
        }
    }
    // The kits differ in how long they ring: half a second after a hit on the anvil.
    let rings = |name: &str| {
        let sound =
            preset_of(table::<MetalDrums>(), name).at(0, hit_on(metal::ANVIL)).run(table::<MetalDrums>(), 28_800).0;
        loudness(&sound[24_000..])
    };
    assert!(rings("Bells") > 3.0 * rings("Scrapyard") && rings("Scrapyard") > 3.0 * rings("Tin cans"));
}

// ---- Sine: one plain wave

#[test]
fn a_sine_note_that_is_cut_is_silent_in_a_few_milliseconds_without_a_click() {
    use noot_modules::{Sine, sine};
    let held = || Play::new(table::<Sine>()).set(sine::RELEASE, 2000.0).at(0, on(57));
    let cut = held().at(9600, event(NOTE_CUT, 57, 57, 0.0)).run(table::<Sine>(), 19_200).0;
    assert!(peak(&cut[..9600]) > 0.4 && peak(&cut[9600 + 480..]) == 0.0, "silent 10 ms after the cut");
    assert!(biggest_step(&cut[9600..]) <= biggest_step(&cut[..9600]), "without a click");

    // A key that is let go dies away over the release, and a new note after a cut has its release again.
    let let_go = held().at(9600, off(57)).run(table::<Sine>(), 19_200).0;
    assert!(peak(&let_go[9600 + 4800..]) > 0.1, "still dying away a tenth of a second later");
    let again = held().at(9600, event(NOTE_CUT, 57, 57, 0.0)).at(12_000, on(57)).at(14_400, off(57));
    assert!(peak(&again.run(table::<Sine>(), 19_200).0[14_400 + 2400..]) > 0.1);
}

#[test]
fn the_pan_of_a_sine_note_places_it_and_the_next_note_is_in_the_middle_again() {
    use noot_modules::{Sine, sine};
    let (left, right) = Play::new(table::<Sine>()).at(0, on(57)).at(0, pan(57, 1.0)).run(table::<Sine>(), 9600);
    assert!(peak(&left) == 0.0 && peak(&right) > 0.4, "all the way to the right");

    // Moved while it sounds, it goes over smoothly. The note after it starts in the middle.
    let short = Play::new(table::<Sine>()).set(sine::RELEASE, 5.0);
    let moved = short.at(0, on(57)).at(4800, pan(57, -1.0)).at(9600, off(57)).at(48_000, on(57));
    let (left, right) = moved.run(table::<Sine>(), 57_600);
    assert!(peak(&right[4800 + 480..9600]) < 0.001 && peak(&left[4800..9600]) > 0.4, "to the left");
    assert!(biggest_step(&right[4800..9600]) <= biggest_step(&right[..4800]), "without a click");
    assert!(left[48_000..] == right[48_000..] && peak(&left[52_800..]) > 0.4);
}

// ---- Kick: a kick drum whose tail is a note

/// A kick at full volume with no click and no drive, so that its wave is heard by itself.
fn plain_kick() -> Play<'static> {
    Play::new(table::<Kick>()).set(kick::VOLUME, 0.0).set(kick::CLICK_LEVEL, 0.0).set(kick::DRIVE, 0.0)
}

/// A plain kick with no bend, whose tail stays as it is while the note is held.
fn steady_kick() -> Play<'static> {
    plain_kick().set(kick::BEND, 0.0).set(kick::SUSTAIN, 1.0)
}

/// A second of the left side of what a kick plays.
fn thump(play: Play) -> Vec<f32> {
    play.run(table::<Kick>(), 48_000).0
}

#[test]
fn the_kick_is_silent_until_a_note_and_comes_down_to_two_octaves_under_the_note() {
    let (left, right) = plain_kick().set(kick::SUSTAIN, 1.0).at(4800, on(60)).run(table::<Kick>(), 52_800);
    assert_eq!(peak(&left[..4800]), 0.0);
    assert_eq!(left, right, "a kick is in the middle");
    // Middle C is 261.6 Hz, so the tail is at 65.4 Hz.
    let tail = &left[28_800..52_800];
    assert!(level_at(tail, 65.41) > 0.9, "{}", level_at(tail, 65.41));
    // It starts high: its first 25 ms turn more often than 25 ms of its tail do.
    let (start, later) = (cycles(&left[4800..6000]), cycles(&left[28_800..30_000]));
    assert!(start >= later + 3, "{start} {later}");
}

#[test]
fn the_pitch_of_a_kick_and_the_note_that_plays_it_say_how_high_its_tail_is() {
    let tail = |play: Play| thump(play)[24_000..].to_vec();
    // An octave under the note, and two octaves under the note an octave higher: both 130.8 Hz.
    let by_the_setting = tail(steady_kick().set(kick::PITCH, -12.0).at(0, on(60)));
    let by_the_note = tail(steady_kick().at(0, on(72)));
    for sound in [by_the_setting, by_the_note] {
        assert!(level_at(&sound, 130.81) > 0.9 && level_at(&sound, 65.41) < 0.01, "{}", level_at(&sound, 130.81));
    }
}

#[test]
fn the_bend_of_a_kick_is_how_high_it_starts_and_the_bend_time_how_long_it_takes_to_come_down() {
    let turns = |bend: f32, time: f32, frames: std::ops::Range<usize>| {
        let play = plain_kick().set(kick::SUSTAIN, 1.0).set(kick::BEND, bend).set(kick::BEND_TIME, time);
        cycles(&thump(play.at(0, on(60)))[frames])
    };
    // The first 25 ms. With no bend the kick is at its tail from the start: 65.4 Hz.
    let start = |bend: f32| turns(bend, 60.0, 0..1200);
    assert!(start(0.0) <= 2 && start(24.0) > start(0.0) + 1 && start(48.0) > start(24.0) + 3);
    assert!(start(48.0) > start(24.0), "{} {}", start(48.0), start(24.0));
    // From 50 ms to 100 ms a fast bend is over, and a slow one is still on its way down.
    let (fast, slow) = (turns(36.0, 20.0, 2400..4800), turns(36.0, 400.0, 2400..4800));
    assert!(fast <= 4 && slow >= 2 * fast, "{fast} {slow}");
}

#[test]
fn the_tail_of_a_kick_dies_by_itself_over_its_decay_whatever_the_key_does() {
    let kick = |decay: f32| plain_kick().set(kick::BEND, 0.0).set(kick::DECAY, decay).at(0, on(60));
    let (short, long) = (thump(kick(200.0)), thump(kick(2000.0)));
    assert!(peak(&short[..2400]) > 0.7, "{}", peak(&short[..2400]));
    assert!(peak(&short[9600..]) < 0.02, "all but gone after its decay: {}", peak(&short[9600..]));
    assert_eq!(peak(&short[24_000..]), 0.0, "and then silent");
    assert!(peak(&long[9600..14_400]) > 0.4, "{}", peak(&long[9600..14_400]));
    assert_eq!(thump(kick(2000.0).at(2400, off(60))), long, "letting go of the key does nothing");
}

#[test]
fn with_sustain_the_tail_of_a_kick_lasts_as_long_as_the_note_and_then_dies_over_its_release() {
    let held = || plain_kick().set(kick::BEND, 0.0).set(kick::DECAY, 100.0).set(kick::SUSTAIN, 0.5).at(0, on(60));
    let whole = thump(held());
    let stays = peak(&whole[38_400..]);
    assert!((0.45..0.55).contains(&stays), "half as loud as its start, for as long as the note: {stays}");

    // Let go after a quarter of a second: a tenth of a second later.
    let let_go = |release: f32| thump(held().set(kick::RELEASE, release).at(12_000, off(60)));
    assert!(peak(&let_go(50.0)[16_800..]) < 0.001, "{}", peak(&let_go(50.0)[16_800..]));
    assert!(peak(&let_go(1000.0)[16_800..21_600]) > 0.2, "{}", peak(&let_go(1000.0)[16_800..21_600]));
    // A key of another note that goes up is not the key of this kick.
    assert_eq!(thump(held().at(12_000, off(62))), whole);
}

#[test]
fn the_click_of_a_kick_is_a_short_high_tick_at_its_very_start() {
    let kick = |click: f32| thump(plain_kick().set(kick::CLICK_LEVEL, click).at(0, on(60)));
    let (without, with) = (kick(0.0), kick(1.0));
    // The click is a tone of 3 kHz. In the first 5 ms the kick has next to nothing that high.
    let (tick, none) = (level_at(&with[..240], 3000.0), level_at(&without[..240], 3000.0));
    assert!(tick > 0.1 && none < 0.2 * tick, "{tick} {none}");
    // 20 ms later nothing of the click is left.
    assert!(apart(&with[960..], &without[960..]) < 0.001, "{}", apart(&with[960..], &without[960..]));
}

#[test]
fn the_drive_of_a_kick_squares_its_wave_and_holds_its_tail_up_and_the_cutoff_takes_the_buzz_away() {
    let kick = |drive: f32, cutoff: f32| {
        let play = Play::new(table::<Kick>()).set(kick::VOLUME, 0.0).set(kick::CLICK_LEVEL, 0.0).set(kick::BEND, 0.0);
        thump(play.set(kick::DRIVE, drive).set(kick::CUTOFF, cutoff).at(0, on(60)))
    };
    let (clean, driven, dull) = (kick(0.0, 20_000.0), kick(1.0, 20_000.0), kick(1.0, 150.0));
    // The third overtone of the tail of 65.4 Hz, in the first tenth of a second.
    let third = |sound: &[f32]| level_at(&sound[..4800], 3.0 * 65.41) / level_at(&sound[..4800], 65.41);
    assert!(third(&clean) < 0.03, "a kick with no drive is a plain wave: {}", third(&clean));
    assert!(third(&driven) > 0.2, "{}", third(&driven));
    assert!(third(&dull) < 0.5 * third(&driven), "{} {}", third(&dull), third(&driven));
    // The drive makes the kick no louder at its start, and holds its tail up: from 0.2 s to 0.3 s.
    assert!((0.9..1.1).contains(&peak(&driven)) && (0.9..1.1).contains(&peak(&clean)));
    let (tail, driven_tail) = (loudness(&clean[9600..14_400]), loudness(&driven[9600..14_400]));
    assert!(driven_tail > 4.0 * tail, "{driven_tail} {tail}");
}

#[test]
fn a_kick_that_is_played_harder_is_louder_and_a_new_kick_is_loud_enough_and_does_not_clip() {
    let played = |velocity: f32| peak(&thump(plain_kick().at(0, event(NOTE_ON, 60, 60, velocity))));
    assert!((played(0.5) / played(1.0) - 0.5).abs() < 0.02, "{} {}", played(0.5), played(1.0));
    let new = peak(&thump(Play::new(table::<Kick>()).at(0, on(60))));
    assert!((0.2..0.5).contains(&new), "{new}");
    let quieter = peak(&thump(Play::new(table::<Kick>()).set(kick::VOLUME, -15.0).at(0, on(60))));
    assert!((quieter / new - 0.5).abs() < 0.02, "6 dB down is half: {quieter} {new}");
}

#[test]
fn a_new_kick_takes_over_from_the_one_before_without_a_click() {
    // A tail that is held, and a second kick a tenth of a second and a little more after the first.
    let one = thump(steady_kick().at(0, on(60)));
    for second_at in [4800, 5000, 5200] {
        let two = thump(steady_kick().at(0, on(60)).at(second_at, on(60)));
        assert_ne!(two[second_at..], one[second_at..]);
        assert!(biggest_step(&two[second_at..]) <= 3.0 * biggest_step(&one), "{}", biggest_step(&two[second_at..]));
        // 10 ms later only the new one is heard.
        assert!(apart(&two[second_at + 480..], &one[480..48_000 - second_at]) < 0.001);
    }
}

#[test]
fn every_preset_of_the_kick_plays_a_kick_that_does_not_clip() {
    let presets = table::<Kick>().presets.as_slice();
    let names: Vec<&str> = presets.iter().map(|preset| preset.name.as_str()).collect();
    assert_eq!(names, ["Round", "Hard", "Long", "Tight", "Gabber"]);
    assert!(presets[0].sets.as_slice().is_empty(), "the first is a new module");
    let kick = |name: &str| thump(preset_of(table::<Kick>(), name).at(0, on(60)).at(24_000, off(60)));
    for name in &names {
        assert!((0.2..0.6).contains(&peak(&kick(name))), "{name}: {}", peak(&kick(name)));
    }
    // From 0.3 s to 0.5 s of a note that is held for half a second: the hard kicks are a bass
    // note, the long one still rings, and the tight one is gone.
    let rings = |name: &str| loudness(&kick(name)[14_400..24_000]);
    assert!(rings("Hard") > 0.15 && rings("Gabber") > 0.15, "{} {}", rings("Hard"), rings("Gabber"));
    assert!(rings("Long") > 4.0 * rings("Round"), "{} {}", rings("Long"), rings("Round"));
    assert_eq!(rings("Tight"), 0.0);
}

// ---- Electronic drum: a tone that bends, a noise and a click

/// An electronic drum at full volume: its tone alone, with no bend.
fn plain_tone() -> Play<'static> {
    let table = table::<ElectronicDrum>();
    let play = Play::new(table).set(electronic_drum::VOLUME, 0.0).set(electronic_drum::TONE_LEVEL, 1.0);
    let quiet = play.set(electronic_drum::NOISE_LEVEL, 0.0).set(electronic_drum::CLICK_LEVEL, 0.0);
    quiet.set(electronic_drum::BEND, 0.0)
}

/// An electronic drum at full volume: its noise alone, with no bend.
fn plain_noise() -> Play<'static> {
    plain_tone().set(electronic_drum::TONE_LEVEL, 0.0).set(electronic_drum::NOISE_LEVEL, 1.0)
}

/// A second of the left side of what an electronic drum plays.
fn drum(play: Play) -> Vec<f32> {
    play.run(table::<ElectronicDrum>(), 48_000).0
}

#[test]
fn the_electronic_drum_is_silent_until_a_hit_and_its_tone_is_an_octave_under_the_note() {
    let ringing = || plain_tone().set(electronic_drum::TONE_DECAY, 4000.0);
    let (left, right) = ringing().at(4800, on(60)).run(table::<ElectronicDrum>(), 14_400);
    assert_eq!(peak(&left[..4800]), 0.0);
    assert_eq!(left, right, "a hit is in the middle");
    // Middle C is 261.6 Hz. The tone is a triangle: it has a little of its third overtone and none of its second.
    let tone = level_at(&left[4800..], 130.81);
    assert!(tone > 0.5, "{tone}");
    let (second, third) = (level_at(&left[4800..], 261.63) / tone, level_at(&left[4800..], 392.44) / tone);
    assert!(second < 0.02 && (0.05..0.2).contains(&third), "{second} {third}");

    // One module is a row of toms: a note a fifth higher, and the pitch a fifth higher.
    let a_fifth_up = |play: Play| level_at(&drum(play)[..9600], 196.0);
    assert!(a_fifth_up(ringing().at(0, on(67))) > 0.5);
    assert!(a_fifth_up(ringing().set(electronic_drum::PITCH, -5.0).at(0, on(60))) > 0.5);
    assert!(a_fifth_up(ringing().at(0, on(60))) < 0.05);
}

#[test]
fn the_bend_of_an_electronic_drum_starts_it_high_or_low_and_the_bend_time_brings_it_to_its_pitch() {
    let turns = |bend: f32, time: f32, frames: std::ops::Range<usize>| {
        let play = plain_tone().set(electronic_drum::TONE_DECAY, 4000.0);
        let play = play.set(electronic_drum::BEND, bend).set(electronic_drum::BEND_TIME, time);
        cycles(&drum(play.at(0, on(60)))[frames])
    };
    // The first 50 ms of a tone of 130.8 Hz: 6 turns with no bend.
    let start = |bend: f32| turns(bend, 150.0, 0..2400);
    assert!((6..=7).contains(&start(0.0)), "{}", start(0.0));
    assert!(start(24.0) > start(12.0) && start(12.0) > start(0.0) + 2, "{} {}", start(24.0), start(12.0));
    assert!(start(-24.0) < start(0.0) - 2, "under 0 it comes up from below: {}", start(-24.0));
    // From 0.1 s to 0.2 s a fast bend is over: 13 turns. A slow one is still on its way down.
    let (fast, slow) = (turns(24.0, 20.0, 4800..9600), turns(24.0, 1000.0, 4800..9600));
    assert!((12..=14).contains(&fast) && slow >= fast + 10, "{fast} {slow}");
}

#[test]
fn the_tone_of_an_electronic_drum_rings_for_its_decay_whatever_the_key_does() {
    let tone = |decay: f32| plain_tone().set(electronic_drum::TONE_DECAY, decay).at(0, on(60));
    let (short, long) = (drum(tone(100.0)), drum(tone(2000.0)));
    assert!(peak(&short[..2400]) > 0.7 && peak(&short[4800..]) < 0.02, "{}", peak(&short[4800..]));
    assert_eq!(peak(&short[14_400..]), 0.0, "and then silent");
    assert!(peak(&long[9600..14_400]) > 0.4, "{}", peak(&long[9600..14_400]));
    assert_eq!(drum(tone(2000.0).at(2400, off(60))), long, "letting go of the key does nothing");
    // The level of the tone: at half, half as loud.
    let half = drum(tone(2000.0).set(electronic_drum::TONE_LEVEL, 0.5));
    assert!((peak(&half) / peak(&long) - 0.5).abs() < 0.01);
}

#[test]
fn the_noise_of_an_electronic_drum_has_a_level_a_decay_and_a_filter_that_the_bend_moves_too() {
    let noise = |decay: f32, cutoff: f32| {
        let play = plain_noise().set(electronic_drum::NOISE_DECAY, decay).set(electronic_drum::NOISE_CUTOFF, cutoff);
        drum(play.at(0, on(60)))
    };
    let (short, long) = (noise(100.0, 4000.0), noise(2000.0, 4000.0));
    assert!(loudness(&short[..960]) > 0.2, "{}", loudness(&short[..960]));
    assert!(peak(&short[4800..]) < 0.02 && loudness(&long[9600..14_400]) > 0.1);
    // It is a noise and no tone: it does not turn at an even pace.
    let (shortest, longest) = cycle_lengths(&long[..9600]);
    assert!(longest > 3 * shortest, "{shortest} {longest}");
    // A lower cutoff is a duller noise, and a quieter one.
    let (dull, bright) = (noise(2000.0, 500.0), noise(2000.0, 12_000.0));
    assert!(brightness(&bright[..9600]) > 3.0 * brightness(&dull[..9600]));
    // With a bend the filter starts high and comes down: the noise is brighter at its start than later.
    let bent = || plain_noise().set(electronic_drum::NOISE_DECAY, 4000.0).set(electronic_drum::NOISE_CUTOFF, 500.0);
    let falls = drum(bent().set(electronic_drum::BEND, 48.0).set(electronic_drum::BEND_TIME, 400.0).at(0, on(60)));
    assert!(brightness(&falls[..2400]) > 2.0 * brightness(&falls[24_000..26_400]));
    // The level of the noise: at half, half as loud.
    let half = drum(bent().set(electronic_drum::NOISE_LEVEL, 0.5).at(0, on(60)));
    let full = drum(bent().at(0, on(60)));
    assert!((loudness(&half) / loudness(&full) - 0.5).abs() < 0.01);
}

#[test]
fn the_click_of_an_electronic_drum_is_a_short_high_tick_at_its_very_start() {
    let hit = |click: f32| drum(plain_tone().set(electronic_drum::CLICK_LEVEL, click).at(0, on(60)));
    let (without, with) = (hit(0.0), hit(1.0));
    // The click is a tone of 3 kHz. In the first 5 ms the drum has next to nothing that high.
    let (tick, none) = (level_at(&with[..240], 3000.0), level_at(&without[..240], 3000.0));
    assert!(tick > 0.1 && none < 0.2 * tick, "{tick} {none}");
    assert!(apart(&with[960..], &without[960..]) < 0.001, "20 ms later nothing of it is left");
}

#[test]
fn an_electronic_drum_that_is_hit_harder_is_louder_and_a_new_one_is_loud_enough_and_does_not_clip() {
    let table = table::<ElectronicDrum>();
    let hit = |velocity: f32| peak(&drum(plain_tone().at(0, event(NOTE_ON, 60, 60, velocity))));
    assert!((hit(0.5) / hit(1.0) - 0.5).abs() < 0.02, "{} {}", hit(0.5), hit(1.0));
    let new = peak(&drum(Play::new(table).at(0, on(60))));
    assert!((0.2..0.5).contains(&new), "{new}");
    let quieter = peak(&drum(Play::new(table).set(electronic_drum::VOLUME, -15.0).at(0, on(60))));
    assert!((quieter / new - 0.5).abs() < 0.02, "6 dB down is half: {quieter} {new}");
}

#[test]
fn a_new_hit_on_an_electronic_drum_takes_over_from_the_one_before_without_a_click() {
    let ringing = || plain_tone().set(electronic_drum::TONE_DECAY, 4000.0);
    let one = drum(ringing().at(0, on(60)));
    for second_at in [4800, 4900, 5000] {
        let two = drum(ringing().at(0, on(60)).at(second_at, on(60)));
        assert_ne!(two[second_at..], one[second_at..]);
        assert!(biggest_step(&two[second_at..]) <= 3.0 * biggest_step(&one), "{}", biggest_step(&two[second_at..]));
        // 10 ms later only the new one is heard.
        assert!(apart(&two[second_at + 480..], &one[480..48_000 - second_at]) < 0.001);
    }
}

#[test]
fn every_preset_of_the_electronic_drum_plays_a_drum_that_does_not_clip() {
    let table = table::<ElectronicDrum>();
    let names: Vec<&str> = table.presets.as_slice().iter().map(|preset| preset.name.as_str()).collect();
    assert_eq!(names, ["Tom", "Low tom", "Snare", "Kick", "Zap", "Rim"]);
    assert!(table.presets.as_slice()[0].sets.as_slice().is_empty(), "the first is a new module");
    let hit = |name: &str| drum(preset_of(table, name).at(0, on(60)));
    for name in &names {
        assert!((0.15..0.6).contains(&peak(&hit(name))), "{name}: {}", peak(&hit(name)));
    }
    // The snare is the brightest and the kick the lowest. The rim is over the soonest.
    let bright = |name: &str| brightness(&hit(name)[480..4800]);
    assert!(names.iter().all(|name| *name == "Snare" || bright(name) < bright("Snare")));
    let turns = |name: &str| cycles(&hit(name)[4800..9600]);
    assert!(names.iter().all(|name| ["Kick", "Rim"].contains(name) || turns(name) > turns("Kick")));
    assert!(peak(&hit("Rim")[4800..]) < 0.01 && peak(&hit("Low tom")[4800..]) > 0.1);
}

// ---- FM drum: a wave that is bent by a second wave

/// An FM drum at full volume that rings for long: its first wave alone, with no bend.
fn plain_wave() -> Play<'static> {
    let play = Play::new(table::<FmDrum>()).set(fm_drum::VOLUME, 0.0).set(fm_drum::DECAY, 4000.0);
    play.set(fm_drum::BEND, 0.0).set(fm_drum::FM, 0.0)
}

/// A second of the left side of what an FM drum plays.
fn fm_hit(play: Play) -> Vec<f32> {
    play.run(table::<FmDrum>(), 48_000).0
}

/// How loud a tone of so many times 65.4 Hz is in the first fifth of a second of a sound,
/// against the tone of 65.4 Hz itself.
fn over_low_c(sound: &[f32], times: f32) -> f32 {
    level_at(&sound[..9600], times * 65.41) / level_at(&sound[..9600], 65.41)
}

#[test]
fn the_fm_drum_is_silent_until_a_hit_and_its_wave_is_two_octaves_under_the_note() {
    let (left, right) = plain_wave().at(4800, on(60)).run(table::<FmDrum>(), 14_400);
    assert_eq!(peak(&left[..4800]), 0.0);
    assert_eq!(left, right, "a hit is in the middle");
    // Middle C is 261.6 Hz. With no FM the drum is one plain wave.
    assert!(level_at(&left[4800..], 65.41) > 0.8, "{}", level_at(&left[4800..], 65.41));
    let sound = fm_hit(plain_wave().at(0, on(60)));
    assert!([2.0, 3.0, 4.0, 5.0].iter().all(|times| over_low_c(&sound, *times) < 0.02));

    // The pitch moves it, and so does the note: an octave up by each.
    let an_octave_up = |play: Play| level_at(&fm_hit(play)[..9600], 130.81);
    assert!(an_octave_up(plain_wave().set(fm_drum::PITCH, -12.0).at(0, on(60))) > 0.8);
    assert!(an_octave_up(plain_wave().at(0, on(72))) > 0.8);
    assert!(an_octave_up(plain_wave().at(0, on(60))) < 0.02);
}

#[test]
fn the_bend_of_an_fm_drum_starts_it_high_or_low_and_the_bend_time_brings_it_to_its_pitch() {
    let turns = |bend: f32, time: f32, frames: std::ops::Range<usize>| {
        let play = plain_wave().set(fm_drum::BEND, bend).set(fm_drum::BEND_TIME, time);
        cycles(&fm_hit(play.at(0, on(72)))[frames])
    };
    // The first 50 ms of a wave of 130.8 Hz: 6 turns with no bend.
    let start = |bend: f32| turns(bend, 150.0, 0..2400);
    assert!((6..=7).contains(&start(0.0)), "{}", start(0.0));
    assert!(start(24.0) > start(12.0) && start(12.0) > start(0.0) + 2, "{} {}", start(24.0), start(12.0));
    assert!(start(-24.0) < start(0.0) - 2, "under 0 it comes up from below: {}", start(-24.0));
    // From 0.1 s to 0.2 s a fast bend is over: 13 turns. A slow one is still on its way down.
    let (fast, slow) = (turns(24.0, 20.0, 4800..9600), turns(24.0, 1000.0, 4800..9600));
    assert!((12..=14).contains(&fast) && slow >= fast + 10, "{fast} {slow}");
}

#[test]
fn an_fm_drum_rings_for_its_decay_whatever_the_key_does() {
    let hit = |decay: f32| plain_wave().set(fm_drum::DECAY, decay).at(0, on(60));
    let (short, long) = (fm_hit(hit(100.0)), fm_hit(hit(2000.0)));
    assert!(peak(&short[..2400]) > 0.7 && peak(&short[4800..]) < 0.02, "{}", peak(&short[4800..]));
    assert_eq!(peak(&short[14_400..]), 0.0, "and then silent");
    assert!(peak(&long[9600..14_400]) > 0.4, "{}", peak(&long[9600..14_400]));
    assert_eq!(fm_hit(hit(2000.0).at(2400, off(60))), long, "letting go of the key does nothing");
}

#[test]
fn the_second_wave_of_an_fm_drum_gives_it_overtones_that_fit_at_a_whole_ratio_and_do_not_fit_between() {
    let bent = |ratio: f32| {
        let play = plain_wave().set(fm_drum::FM, 0.3).set(fm_drum::FM_RATIO, ratio).set(fm_drum::FM_DECAY, 4000.0);
        fm_hit(play.at(0, on(60)))
    };
    // A second wave at twice the pitch: tones at three and at five times the pitch.
    let fits = bent(2.0);
    assert!(over_low_c(&fits, 3.0) > 0.2 && over_low_c(&fits, 5.0) > 0.05, "{}", over_low_c(&fits, 3.0));
    assert!(over_low_c(&fits, 2.5) < 0.05, "{}", over_low_c(&fits, 2.5));
    // At one and a half times the pitch: a tone at two and a half times, which is no overtone of the drum.
    let metal = bent(1.5);
    assert!(over_low_c(&metal, 2.5) > 0.2 && over_low_c(&metal, 3.0) < 0.05, "{}", over_low_c(&metal, 2.5));

    // More FM is more of them, and the FM decay is how long they last: from 0.5 s on.
    let amount = |fm: f32, decay: f32, from: usize| {
        let play = plain_wave().set(fm_drum::FM, fm).set(fm_drum::FM_RATIO, 2.0).set(fm_drum::FM_DECAY, decay);
        let sound = fm_hit(play.at(0, on(60)));
        level_at(&sound[from..from + 9600], 3.0 * 65.41) / level_at(&sound[from..from + 9600], 65.41)
    };
    assert!(amount(0.6, 4000.0, 0) > 1.5 * amount(0.2, 4000.0, 0), "{}", amount(0.6, 4000.0, 0));
    assert!(amount(0.3, 100.0, 24_000) < 0.02 && amount(0.3, 4000.0, 24_000) > 0.05);
}

#[test]
fn the_feedback_of_an_fm_drum_turns_its_second_wave_into_a_noise_with_a_pitch() {
    let hit = |feedback: f32| {
        let play = plain_wave().set(fm_drum::FM, 0.5).set(fm_drum::FM_DECAY, 4000.0);
        fm_hit(play.set(fm_drum::FM_FEEDBACK, feedback).at(0, on(84)))
    };
    let (clean, rough) = (hit(0.0), hit(1.0));
    assert!(brightness(&rough[..9600]) > 1.5 * brightness(&clean[..9600]));
    // The clean one turns at an even pace. The rough one does not.
    let even = |sound: &[f32]| {
        let (shortest, longest) = cycle_lengths(&sound[..9600]);
        longest as f32 / shortest as f32
    };
    assert!(even(&rough) > 2.0 * even(&clean), "{} {}", even(&rough), even(&clean));
    assert!(peak(&rough) <= 1.0);
}

#[test]
fn the_noise_of_an_fm_drum_has_a_level_and_a_decay_of_its_own() {
    // A drum that is over at once, so that its noise is heard by itself.
    let noise = |level: f32, decay: f32| {
        let play = plain_wave().set(fm_drum::DECAY, 10.0);
        fm_hit(play.set(fm_drum::NOISE_LEVEL, level).set(fm_drum::NOISE_DECAY, decay).at(0, on(60)))
    };
    assert_eq!(peak(&noise(0.0, 2000.0)[2400..]), 0.0, "no noise in a new drum");
    let (short, long) = (noise(1.0, 100.0), noise(1.0, 2000.0));
    assert!(peak(&short[4800..]) < 0.02 && loudness(&long[9600..14_400]) > 0.1);
    assert!(brightness(&long[2400..9600]) > 1.0, "every frequency at once: {}", brightness(&long[2400..9600]));
    let half = noise(0.5, 2000.0);
    assert!((loudness(&half[2400..]) / loudness(&long[2400..]) - 0.5).abs() < 0.01);
}

#[test]
fn an_fm_drum_that_is_hit_harder_is_louder_and_a_new_one_is_loud_enough_and_does_not_clip() {
    let hit = |velocity: f32| peak(&fm_hit(plain_wave().at(0, event(NOTE_ON, 60, 60, velocity))));
    assert!((hit(0.5) / hit(1.0) - 0.5).abs() < 0.02, "{} {}", hit(0.5), hit(1.0));
    let new = peak(&fm_hit(Play::new(table::<FmDrum>()).at(0, on(60))));
    assert!((0.2..0.5).contains(&new), "{new}");
    let quieter = peak(&fm_hit(Play::new(table::<FmDrum>()).set(fm_drum::VOLUME, -15.0).at(0, on(60))));
    assert!((quieter / new - 0.5).abs() < 0.02, "6 dB down is half: {quieter} {new}");
}

#[test]
fn a_new_hit_on_an_fm_drum_takes_over_from_the_one_before_without_a_click() {
    let one = fm_hit(plain_wave().at(0, on(72)));
    for second_at in [4800, 4900, 5000] {
        let two = fm_hit(plain_wave().at(0, on(72)).at(second_at, on(72)));
        assert_ne!(two[second_at..], one[second_at..]);
        assert!(biggest_step(&two[second_at..]) <= 3.0 * biggest_step(&one), "{}", biggest_step(&two[second_at..]));
        // 10 ms later only the new one is heard.
        assert!(apart(&two[second_at + 480..], &one[480..48_000 - second_at]) < 0.001);
    }
}

#[test]
fn every_preset_of_the_fm_drum_plays_a_drum_that_does_not_clip() {
    let table = table::<FmDrum>();
    let names: Vec<&str> = table.presets.as_slice().iter().map(|preset| preset.name.as_str()).collect();
    assert_eq!(names, ["Kick", "Snare", "Hat", "Tom", "Cowbell", "Zap"]);
    assert!(table.presets.as_slice()[0].sets.as_slice().is_empty(), "the first is a new module");
    let hit = |name: &str| fm_hit(preset_of(table, name).at(0, on(60)));
    for name in &names {
        assert!((0.2..0.6).contains(&peak(&hit(name))), "{name}: {}", peak(&hit(name)));
    }
    // The hat is the brightest and the shortest. The kick is the lowest.
    let bright = |name: &str| brightness(&hit(name)[..2400]);
    assert!(names.iter().all(|name| *name == "Hat" || bright(name) < bright("Hat")));
    assert!(peak(&hit("Hat")[4800..]) < 0.01 && peak(&hit("Cowbell")[4800..]) > 0.03);
    let turns = |name: &str| cycles(&hit(name)[4800..9600]);
    assert!(names.iter().all(|name| ["Kick", "Hat"].contains(name) || turns(name) > turns("Kick")));
}

// ---- Drum machine: five kits of recorded drums

/// The drum machine at full volume, with its first kit: "analog 1980".
fn machine() -> Play<'static> {
    Play::new(table::<DrumMachine>()).set(drum_machine::VOLUME, 0.0)
}

/// The drum machine at full volume with one of its kits.
fn machine_with(kit: f32) -> Play<'static> {
    machine().set(drum_machine::KIT, kit)
}

/// Two seconds of the left side of what the drum machine plays.
fn drummed(play: Play) -> Vec<f32> {
    play.run(table::<DrumMachine>(), 96_000).0
}

/// The notes of the drum synth that the tests above do not name, and the two more notes of
/// the drum machine.
const PERCUSSION: i32 = 40;
const CYMBAL: i32 = 47;
/// From C-5 up, a note plays the second set of a kit. This is how far that is above the
/// notes of the first set that the tests use.
const TO_THE_SECOND_SET: i32 = 36;
const ALL_KITS: [f32; 5] = [
    drum_machine::ANALOG_1980,
    drum_machine::ANALOG_1981,
    drum_machine::RHYTHM_BOX_1978,
    drum_machine::MODERN_ANALOG,
    drum_machine::ACOUSTIC,
];
const TWELVE_NOTES: [i32; 12] =
    [KICK, RIMSHOT, SNARE, CLAP, PERCUSSION, LOW_TOM, CLOSED_HAT, MID_TOM, COWBELL, HIGH_TOM, OPEN_HAT, CYMBAL];

#[test]
fn the_drum_machine_is_silent_until_a_hit_and_each_of_its_twelve_notes_plays_a_drum_of_its_own() {
    assert_eq!(peak(&drummed(machine())), 0.0);
    let sounds = TWELVE_NOTES.map(|note| drummed(machine().at(0, on(note))));
    for (at, sound) in sounds.iter().enumerate() {
        assert!(peak(sound) > 0.3, "the drum at note {} is heard: {}", TWELVE_NOTES[at], peak(sound));
        assert!(sounds[..at].iter().all(|other| other != sound), "the drum at note {} is one of its own", at);
        assert_eq!(&drummed(machine().at(0, on(TWELVE_NOTES[at] + 12))), sound, "it is the same an octave up");
    }
}

#[test]
fn the_drums_of_the_drum_synth_are_on_the_same_notes_of_the_drum_machine() {
    // A kick is low, a hat is hiss, and a snare is between them: as in the test of the drum synth.
    let turns = |note: i32| cycles(&drummed(machine().at(0, on(note)))[..2400]);
    let [kick, snare, hat] = [KICK, SNARE, CLOSED_HAT].map(turns);
    assert!(kick < 12 && hat > 300 && kick < snare && snare < hat, "{kick}, {snare}, {hat}");
    // The toms go up from F to G to A.
    let [low, mid, high] = [LOW_TOM, MID_TOM, HIGH_TOM].map(|note| cycles(&drummed(machine().at(0, on(note)))[..9600]));
    assert!(low < mid && mid < high, "{low}, {mid}, {high}");
    // The open hat on A sharp rings for longer than the closed hat on F sharp.
    let rings = |note: i32| peak(&drummed(machine().at(0, on(note)))[9600..14_400]);
    assert!(rings(OPEN_HAT) > 10.0 * rings(CLOSED_HAT));
}

#[test]
fn a_drum_plays_at_the_pitch_and_the_length_that_it_was_recorded_at() {
    // The files have 44100 frames a second and the tests play at 48000.
    let cowbell = drummed(machine().at(0, on(COWBELL)));
    let turns = cycles(&cowbell[4800..14_400]);
    assert!((161..=165).contains(&turns), "815 Hz for 200 ms is 163 turns: {turns}");
    let kick = drummed(machine().at(0, on(KICK)));
    assert!(peak(&kick[52_800..55_200]) > 0.001, "the kick is 1.19 s long: it still rings after 1.1 s");
    assert_eq!(peak(&kick[60_000..]), 0.0, "and it is over after 1.25 s");
}

#[test]
fn the_notes_from_c_5_up_play_the_second_set_of_a_kit_where_it_has_one() {
    let first = |note: i32| drummed(machine().at(0, on(note)));
    let second = |note: i32| drummed(machine().at(0, on(note + TO_THE_SECOND_SET)));
    // The kit "analog 1980" has maracas for its clave and three congas for its three toms.
    for note in [PERCUSSION, LOW_TOM, MID_TOM, HIGH_TOM] {
        assert!(peak(&second(note)) > 0.3);
        assert_ne!(second(note), first(note), "note {note} has a drum of its own in the second set");
    }
    let turns = |sound: &[f32]| cycles(&sound[..9600]);
    assert!(turns(&second(LOW_TOM)) > turns(&first(HIGH_TOM)), "the low conga is higher than the high tom");
    // It has one kick and one snare: these notes play the same in both sets.
    for note in [KICK, SNARE, CLAP, CLOSED_HAT, CYMBAL] {
        assert_eq!(second(note), first(note), "note {note}");
    }
    assert_eq!(second(PERCUSSION + 12), second(PERCUSSION), "the second set goes on in the octaves above");
}

#[test]
fn every_kit_has_drums_of_its_own_and_its_kick_leaves_room_for_three_more() {
    let kicks = ALL_KITS.map(|kit| Play::new(table::<DrumMachine>()).set(drum_machine::KIT, kit).at(0, on(KICK)));
    let kicks = kicks.map(drummed);
    for (at, kick) in kicks.iter().enumerate() {
        // The style guide: one note of a new source has a peak between 0.2 and 0.5.
        assert!(peak(kick) > 0.2 && peak(kick) < 0.5, "the kick of kit {at}: {}", peak(kick));
        assert!(kicks[..at].iter().all(|other| other != kick), "the kick of kit {at} is one of its own");
    }
}

#[test]
fn every_drum_of_every_kit_is_heard_and_starts_at_once() {
    let has_none: [&[i32]; 5] = [&[], &[RIMSHOT, COWBELL], &[CLAP, COWBELL], &[COWBELL], &[RIMSHOT, CLAP]];
    for (kit, none) in ALL_KITS.into_iter().zip(has_none) {
        for set in [0, TO_THE_SECOND_SET] {
            for note in TWELVE_NOTES {
                let sound = drummed(machine_with(kit).at(0, on(note + set)));
                // The second set of "modern analog" has a tambourine where the cowbell would be.
                let silent = none.contains(&note) && !(kit == drum_machine::MODERN_ANALOG && set > 0);
                if silent {
                    assert_eq!(peak(&sound), 0.0, "kit {kit} has no drum for note {note}");
                    continue;
                }
                assert!(peak(&sound) > 0.3 && peak(&sound) < 1.0, "kit {kit}, note {}: {}", note + set, peak(&sound));
                // A cymbal that was recorded backwards grows slowly: it is the one drum with no hit.
                let backwards = kit == drum_machine::MODERN_ANALOG && note + set == CYMBAL + TO_THE_SECOND_SET;
                if !backwards {
                    assert!(peak(&sound[..480]) > 0.03, "kit {kit}, note {}: heard in its first 10 ms", note + set);
                }
            }
        }
    }
}

#[test]
fn a_kit_with_two_toms_plays_its_low_tom_higher_for_the_middle_tom() {
    for kit in [drum_machine::ANALOG_1981, drum_machine::MODERN_ANALOG] {
        let tom =
            |pitch: f32, note: i32| drummed(machine_with(kit).set(drum_machine::TOM_PITCH, pitch).at(0, on(note)));
        let (low, mid, high) = (tom(0.0, LOW_TOM), tom(0.0, MID_TOM), tom(0.0, HIGH_TOM));
        assert!(mid != low && mid != high, "kit {kit}: the middle tom is a sound of its own");
        assert_eq!(mid, tom(4.0, LOW_TOM), "kit {kit}: it is the low tom, four semitones up");
    }
}

#[test]
fn in_a_kit_with_nothing_for_e_the_note_plays_the_clap_as_it_does_in_the_drum_synth() {
    let kit = || machine_with(drum_machine::ANALOG_1981);
    let clap = drummed(kit().at(0, on(CLAP)));
    assert!(peak(&clap) > 0.3);
    // The level of the clap is 0.7 and that of the piece on E is 0.6.
    let on_e = drummed(kit().set(drum_machine::PERCUSSION_LEVEL, 0.7).at(0, on(PERCUSSION)));
    assert_eq!(on_e, clap);
}

#[test]
fn the_pitch_of_a_piece_plays_its_recording_faster_or_slower() {
    let kick = |pitch: f32| drummed(machine().set(drum_machine::KICK_PITCH, pitch).at(0, on(KICK)));
    let turns = |sound: &[f32]| cycles(&sound[4800..24_000]) as f32;
    let (down, as_recorded, up) = (kick(-12.0), kick(0.0), kick(12.0));
    assert!((turns(&as_recorded) - 19.0).abs() <= 1.0, "47 Hz for 400 ms: {}", turns(&as_recorded));
    assert!((turns(&up) / turns(&as_recorded) - 2.0).abs() < 0.15, "an octave up: {}", turns(&up));
    assert!((turns(&down) / turns(&as_recorded) - 0.5).abs() < 0.1, "an octave down: {}", turns(&down));
    assert_eq!(peak(&up[31_200..]), 0.0, "an octave up it is over in half the time: 0.6 s");
    assert!(peak(&down[72_000..]) > 0.001, "an octave down it rings for twice as long");
    // The pitch of one piece leaves the others where they were.
    let snare = |play: Play| drummed(play.at(0, on(SNARE)));
    assert_eq!(snare(machine().set(drum_machine::KICK_PITCH, 12.0)), snare(machine()));
}

#[test]
fn each_group_of_the_drum_machine_has_a_pitch_for_its_pieces() {
    use drum_machine::*;
    let groups = [
        (KICK_PITCH, vec![36]),
        (RIM_PITCH, vec![37]),
        (SNARE_PITCH, vec![38]),
        (CLAP_PITCH, vec![39]),
        (PERCUSSION_PITCH, vec![40, 40 + 36]),
        (TOM_PITCH, vec![41, 43, 45, 41 + 36, 43 + 36, 45 + 36]),
        (HAT_PITCH, vec![42, 46]),
        (COWBELL_PITCH, vec![44]),
        (CYMBAL_PITCH, vec![47]),
    ];
    for (pitch, notes) in &groups {
        for note in 36..48 {
            let lower = drummed(machine().set(*pitch, -7.0).at(0, on(note)));
            let moved = lower != drummed(machine().at(0, on(note)));
            assert_eq!(moved, notes.contains(&note), "setting {pitch} and note {note}");
        }
        // The congas of the second set go with the toms, and the maracas with the clave.
        for note in notes.iter().filter(|note| **note >= 72) {
            assert_ne!(drummed(machine().set(*pitch, -7.0).at(0, on(*note))), drummed(machine().at(0, on(*note))));
        }
    }
}

#[test]
fn the_decay_of_a_piece_is_how_long_it_rings_and_at_the_top_it_rings_as_it_was_recorded() {
    let kick = |decay: f32| drummed(machine().set(drum_machine::KICK_DECAY, decay).at(0, on(KICK)));
    let (short, long, as_recorded) = (kick(100.0), kick(1000.0), kick(4000.0));
    assert!((peak(&short[..480]) / peak(&as_recorded[..480]) - 1.0).abs() < 0.2, "the hit is as it was");
    assert!(peak(&short[4800..]) < 0.002, "60 dB down after 100 ms: {}", peak(&short[4800..]));
    assert!(peak(&long[4800..9600]) > 0.1, "with a decay of a second it still rings after 100 ms");
    assert!(peak(&long[24_000..]) < 0.5 * peak(&as_recorded[24_000..]), "and it is over sooner than the recording");
    // At the top of its range the decay changes nothing: the recording is all there is.
    let as_new = Play::new(table::<DrumMachine>()).params[drum_machine::KICK_DECAY];
    assert_eq!(as_new, 4000.0, "a new drum machine rings as it was recorded");
    assert!(peak(&as_recorded[24_000..28_800]) > 0.01, "the kick of 1980 still rings after half a second");
}

#[test]
fn each_group_of_the_drum_machine_has_a_decay_and_the_open_hat_has_one_of_its_own() {
    use drum_machine::*;
    let groups = [
        (KICK_DECAY, vec![36]),
        (RIM_DECAY, vec![37]),
        (SNARE_DECAY, vec![38]),
        (CLAP_DECAY, vec![39]),
        (PERCUSSION_DECAY, vec![40]),
        (TOM_DECAY, vec![41, 43, 45]),
        (HAT_DECAY, vec![42]),
        (OPEN_HAT_DECAY, vec![46]),
        (COWBELL_DECAY, vec![44]),
        (CYMBAL_DECAY, vec![47]),
    ];
    for (decay, notes) in &groups {
        for note in 36..48 {
            let short = drummed(machine().set(*decay, 10.0).at(0, on(note)));
            let as_recorded = drummed(machine().at(0, on(note)));
            assert_eq!(short != as_recorded, notes.contains(&note), "setting {decay} and note {note}");
            if notes.contains(&note) {
                assert!(peak(&short[960..]) < 0.01 * peak(&as_recorded), "gone after 20 ms: note {note}");
            }
        }
    }
}

#[test]
fn each_group_of_the_drum_machine_has_a_level_and_a_harder_hit_is_louder() {
    use drum_machine::*;
    let groups = [
        (KICK_LEVEL, vec![36]),
        (RIM_LEVEL, vec![37]),
        (SNARE_LEVEL, vec![38]),
        (CLAP_LEVEL, vec![39]),
        (PERCUSSION_LEVEL, vec![40]),
        (TOM_LEVEL, vec![41, 43, 45]),
        (HAT_LEVEL, vec![42, 46]),
        (COWBELL_LEVEL, vec![44]),
        (CYMBAL_LEVEL, vec![47]),
    ];
    for (level, notes) in &groups {
        for note in 36..48 {
            let silent = peak(&drummed(machine().set(*level, 0.0).at(0, on(note)))) == 0.0;
            assert_eq!(silent, notes.contains(&note), "setting {level} and note {note}");
        }
    }
    let hard = drummed(machine().at(0, on(KICK)));
    let half = drummed(machine().set(KICK_LEVEL, 0.45).at(0, on(KICK)));
    assert!((peak(&hard) / peak(&half) - 2.0).abs() < 0.01, "the level of the kick starts at 0.9");
    let soft = drummed(machine().at(0, event(NOTE_ON, 1, KICK, 0.25)));
    assert!((peak(&hard) / peak(&soft) - 4.0).abs() < 0.01);
}

#[test]
fn the_volume_of_the_drum_machine_is_how_loud_the_whole_kit_is() {
    let kit = |volume: f32| Play::new(table::<DrumMachine>()).set(drum_machine::VOLUME, volume);
    let loud = |volume: f32, note: i32| peak(&drummed(kit(volume).at(0, on(note))));
    for note in [KICK, CYMBAL] {
        assert!((loud(0.0, note) / loud(-6.0, note) - 2.0).abs() < 0.02, "6 dB is twice as loud");
    }
    assert!((loud(-6.0, KICK) - peak(&drummed(Play::new(table::<DrumMachine>()).at(0, on(KICK))))).abs() < 1e-6);
}

#[test]
fn a_hit_on_a_hat_stops_a_hat_that_rings_and_a_hit_on_another_drum_does_not() {
    let open = drummed(machine().at(0, on(OPEN_HAT)));
    assert!(peak(&open[9600..14_400]) > 0.02, "the open hat rings: {}", peak(&open[9600..14_400]));
    let stopped = drummed(machine().set(drum_machine::HAT_LEVEL, 1.0).at(0, on(OPEN_HAT)).at(4800, on(CLOSED_HAT)));
    assert!(peak(&stopped[14_400..]) < 0.001, "the closed hat stopped it: {}", peak(&stopped[14_400..]));
    let with_a_snare = drummed(machine().at(0, on(OPEN_HAT)).at(4800, on(SNARE)));
    let snare = drummed(machine().at(4800, on(SNARE)));
    let rest: Vec<f32> = with_a_snare.iter().zip(&snare).map(|(both, snare)| both - snare).collect();
    assert!(rest.iter().zip(&open).all(|(rest, open)| (rest - open).abs() < 1e-6), "the snare left the hat alone");
    // In the kit of real drums, E is the hat closed with the foot: it stops the open hat too.
    let acoustic = || machine_with(drum_machine::ACOUSTIC).at(0, on(OPEN_HAT));
    let ringing = drummed(acoustic());
    let closed = drummed(acoustic().at(4800, on(PERCUSSION)));
    assert!(peak(&ringing[38_400..43_200]) > 0.005);
    assert!(peak(&closed[38_400..43_200]) < 0.1 * peak(&ringing[38_400..43_200]));
}

#[test]
fn a_drum_that_is_hit_again_starts_again_and_does_not_pile_up() {
    let once = drummed(machine().at(0, on(CYMBAL)));
    let twice = drummed(machine().at(0, on(CYMBAL)).at(24_000, on(CYMBAL)));
    assert_eq!(twice[..24_000], once[..24_000]);
    // Ten milliseconds after the second hit, only the second hit is left.
    assert_eq!(twice[24_480..96_000], once[480..72_000]);
    assert!(biggest_step(&twice[23_900..24_480]) < 2.0 * biggest_step(&once), "the first one fades: no click");
}

#[test]
fn the_first_hit_of_the_drum_machine_is_as_hard_as_the_rest() {
    let sound = machine().at(0, on(SNARE)).at(48_000, on(SNARE)).run(table::<DrumMachine>(), 52_800).0;
    assert_eq!(sound[..4800], sound[48_000..], "every hit of a drum is the same sound");
    assert!(peak(&sound[..96]) > 0.1, "from its first two milliseconds");
}

#[test]
fn a_soft_hit_on_the_kit_of_real_drums_plays_a_drum_that_was_hit_softly() {
    let hit = |kit: f32, force: f32| drummed(machine_with(kit).at(0, event(NOTE_ON, 1, SNARE, force)));
    // Brought to one loudness, a soft and a hard hit of a drum machine of 1980 are one sound.
    let scaled = |sound: &[f32]| sound.iter().map(|x| x / peak(sound)).collect::<Vec<f32>>();
    let apart = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
    let (soft, hard) = (hit(drum_machine::ANALOG_1980, 0.4), hit(drum_machine::ANALOG_1980, 1.0));
    assert!(apart(&scaled(&soft), &scaled(&hard)) < 0.001);
    // Those of the real snare are two recordings.
    let (soft, hard) = (hit(drum_machine::ACOUSTIC, 0.4), hit(drum_machine::ACOUSTIC, 1.0));
    assert!(apart(&scaled(&soft), &scaled(&hard)) > 0.3, "{}", apart(&scaled(&soft), &scaled(&hard)));
    assert!(peak(&soft) < 0.5 * peak(&hard), "and the soft hit is softer: {} and {}", peak(&soft), peak(&hard));
    // From half force up, it is the recording of the hard hit.
    let half = hit(drum_machine::ACOUSTIC, 0.5);
    assert!(apart(&scaled(&half), &scaled(&hard)) < 0.001);
}

#[test]
fn letting_go_of_the_key_does_nothing_to_a_drum_of_the_drum_machine() {
    let held = drummed(machine().at(0, on(KICK)));
    let let_go = drummed(machine().at(0, on(KICK)).at(240, off(KICK)));
    assert_eq!(let_go, held);
}

#[test]
fn a_cut_or_a_stop_fades_a_drum_of_the_drum_machine_out_in_a_few_milliseconds() {
    for stop in [event(NOTE_CUT, KICK as u32, KICK, 0.0), event(ALL_NOTES_OFF, 0, 0, 0.0)] {
        let sound = drummed(machine().at(0, on(KICK)).at(4800, stop));
        assert!(peak(&sound[3840..4800]) > 0.3);
        assert_eq!(peak(&sound[5280..]), 0.0, "silent 10 ms later");
        assert!(biggest_step(&sound[4800..]) < 0.05, "{}", biggest_step(&sound[4800..]));
    }
    // A cut is for the drum of its note.
    let cut_the_snare = event(NOTE_CUT, SNARE as u32, SNARE, 0.0);
    assert_eq!(drummed(machine().at(0, on(KICK)).at(4800, cut_the_snare)), drummed(machine().at(0, on(KICK))));
}

#[test]
fn a_pan_and_a_volume_are_for_the_drum_of_their_note() {
    let to_the_right = event(NOTE_PAN, CYMBAL as u32, CYMBAL, 1.0);
    let play = machine().at(0, on(CYMBAL)).at(0, to_the_right).at(0, on(KICK));
    let (left, right) = play.run(table::<DrumMachine>(), 9600);
    // The kick alone is on the left, and the kick and the cymbal are on the right.
    assert_eq!(left, drummed(machine().at(0, on(KICK)))[..9600]);
    assert_ne!(right, left);

    let softer = event(NOTE_VOLUME, CYMBAL as u32, CYMBAL, 0.5);
    let sound = drummed(machine().at(0, on(CYMBAL)).at(4800, softer));
    let as_played = drummed(machine().at(0, on(CYMBAL)));
    assert_eq!(sound[..4800], as_played[..4800]);
    let ratio = loudness(&sound[9600..19_200]) / loudness(&as_played[9600..19_200]);
    assert!((ratio - 0.5).abs() < 0.01, "half as loud from there on: {ratio}");
    assert!(biggest_step(&sound[4700..5300]) <= biggest_step(&as_played[4700..5300]), "with no jump");
}

// ---- Stereo spread: a difference between the sides that the sound did not have

/// A stereo spread with a sound that is the same on both sides.
fn spread_of(input: &[f32]) -> Play<'_> {
    Play { input, ..Play::new(table::<Spread>()) }
}

/// What the two sides share, and what differs between them.
fn middle_and_side((left, right): (Vec<f32>, Vec<f32>)) -> (Vec<f32>, Vec<f32>) {
    left.iter().zip(&right).map(|(l, r)| ((l + r) * 0.5, (l - r) * 0.5)).unzip()
}

/// The frame at which a sound is at its loudest.
fn loudest_frame(sound: &[f32]) -> usize {
    (0..sound.len()).max_by(|a, b| sound[*a].abs().total_cmp(&sound[*b].abs())).unwrap()
}

#[test]
fn a_stereo_spread_gives_a_sound_that_is_the_same_on_both_sides_a_difference_between_them() {
    let input = hiss(48_000);
    let how_much_differs = |spread: f32| {
        let play = spread_of(&input).set(spread::SPREAD, spread);
        let (middle, side) = middle_and_side(play.run(table::<Spread>(), 48_000));
        loudness(&side) / loudness(&middle)
    };
    assert_eq!(how_much_differs(0.0), 0.0, "no spread: the sides stay the same");
    let (half, full) = (how_much_differs(0.5), how_much_differs(1.0));
    assert!((half - 0.5).abs() < 0.05, "at half spread the difference is half as loud as the middle: {half}");
    assert!((full - 1.0).abs() < 0.05, "at full spread it is as loud as the middle: {full}");
}

#[test]
fn a_new_stereo_spread_gives_the_sound_back_about_as_loud_as_it_came_in() {
    let input = hiss(48_000);
    let (left, right) = spread_of(&input).run(table::<Spread>(), 48_000);
    for side in [left, right] {
        let louder = 20.0 * (loudness(&side) / loudness(&input)).log10();
        assert!(louder.abs() < 1.0, "{louder} dB");
    }
}

#[test]
fn the_sides_of_a_stereo_spread_added_to_one_give_the_sound_as_it_was_with_every_type_but_haas() {
    let input = hiss(24_000);
    // At full spread the sound is turned down by 3 dB, so that it stays as loud as it was.
    let turned_down = std::f32::consts::FRAC_1_SQRT_2;
    let how_far_from_the_sound = |kind: f32, turned_down: f32| {
        let play = spread_of(&input).set(spread::KIND, kind).set(spread::SPREAD, 1.0);
        let (middle, _) = middle_and_side(play.run(table::<Spread>(), 24_000));
        middle.iter().zip(&input).map(|(m, x)| (m - x * turned_down).abs()).fold(0.0, f32::max)
    };
    for kind in [spread::DIFFUSE, spread::DELAYED, spread::DETUNED] {
        assert!(how_far_from_the_sound(kind, turned_down) < 1e-5, "type {kind}");
    }
    assert!(how_far_from_the_sound(spread::HAAS, 1.0) > 0.3, "with Haas the late right side is in the sum");
}

#[test]
fn the_width_of_a_stereo_spread_is_for_the_difference_that_the_sound_came_in_with() {
    // A tone that is upside down on the right: all of it is difference.
    let (input, upside_down) = (tone(440.0, 0.25), tone(440.0, -0.25));
    let left_at = |width: f32| {
        let play = Play { input: &input, right: Some(&upside_down), ..Play::new(table::<Spread>()) };
        let play = play.set(spread::SPREAD, 0.0).set(spread::MONO_BELOW, 20.0).set(spread::WIDTH, width);
        peak(&play.run(table::<Spread>(), 9600).0[4800..])
    };
    assert_eq!(left_at(0.0), 0.0, "mono: nothing is left of it");
    assert!((left_at(1.0) - 0.25).abs() < 0.005, "as it came in: {}", left_at(1.0));
    assert!((left_at(2.0) - 0.5).abs() < 0.01, "twice as loud: {}", left_at(2.0));
}

#[test]
fn the_type_delay_makes_the_difference_from_a_copy_that_is_late_by_the_delay() {
    let input = click(4800);
    let the_side_is_loudest_at = |ms: f32| {
        let play = spread_of(&input).set(spread::KIND, spread::DELAYED).set(spread::DELAY, ms);
        loudest_frame(&middle_and_side(play.run(table::<Spread>(), 4800)).1)
    };
    assert_eq!(the_side_is_loudest_at(10.0), 480, "10 ms after the click");
    assert_eq!(the_side_is_loudest_at(30.0), 1440, "30 ms after the click");
}

#[test]
fn the_type_diffuse_smears_the_copy_so_that_a_click_is_not_heard_twice() {
    let input = click(4800);
    let side_of = |kind: f32| {
        let play = spread_of(&input).set(spread::KIND, kind).set(spread::SPREAD, 1.0).set(spread::MONO_BELOW, 20.0);
        middle_and_side(play.run(table::<Spread>(), 4800)).1
    };
    let (smeared, late) = (side_of(spread::DIFFUSE), side_of(spread::DELAYED));
    assert!(peak(&smeared) < 0.5 * peak(&late), "{} against {}", peak(&smeared), peak(&late));
    let ratio = loudness(&smeared) / loudness(&late);
    assert!((ratio - 1.0).abs() < 0.05, "all of the click is there, spread over time: {ratio}");
}

#[test]
fn the_type_detune_makes_the_difference_from_a_copy_at_a_higher_pitch() {
    let input = tone_for(2.0, 1000.0, 0.5);
    let side_at = |cents: f32| {
        let play = spread_of(&input).set(spread::KIND, spread::DETUNED).set(spread::DETUNE, cents);
        middle_and_side(play.run(table::<Spread>(), 96_000)).1[48_000..].to_vec()
    };
    // 25 cents above 1000 Hz is 1014.5 Hz.
    let (same_pitch, higher) = (side_at(0.0), side_at(25.0));
    assert!(level_at(&same_pitch, 1000.0) > 10.0 * level_at(&same_pitch, 1014.5));
    assert!(level_at(&higher, 1014.5) > 3.0 * level_at(&higher, 1000.0));
}

#[test]
fn with_the_type_haas_the_right_side_is_late_by_the_delay() {
    let input = click(4800);
    let play = spread_of(&input).set(spread::KIND, spread::HAAS).set(spread::SPREAD, 1.0).set(spread::DELAY, 10.0);
    let (left, right) = play.set(spread::MONO_BELOW, 20.0).run(table::<Spread>(), 4800);
    assert_eq!((loudest_frame(&left), loudest_frame(&right)), (0, 480));
}

#[test]
fn below_the_mono_frequency_of_a_stereo_spread_the_two_sides_stay_the_same() {
    let bass = tone_for(1.0, 60.0, 0.5);
    let how_much_differs = |mono_below: f32| {
        let play = spread_of(&bass).set(spread::KIND, spread::DELAYED).set(spread::SPREAD, 1.0);
        let (_, side) = middle_and_side(play.set(spread::MONO_BELOW, mono_below).run(table::<Spread>(), 48_000));
        loudness(&side[24_000..])
    };
    assert!(how_much_differs(20.0) > 0.1, "{}", how_much_differs(20.0));
    assert!(how_much_differs(500.0) < 0.05 * how_much_differs(20.0), "a bass of 60 Hz stays in the middle");
}

#[test]
fn the_side_high_gain_of_a_stereo_spread_makes_the_highs_of_the_difference_louder_or_quieter() {
    let input = hiss(48_000);
    let highs_of_the_side = |db: f32| {
        let (middle, side) =
            middle_and_side(spread_of(&input).set(spread::SIDE_HIGH_GAIN, db).run(table::<Spread>(), 48_000));
        (power_between(&side, 6000.0, 12_000.0), power_between(&middle, 6000.0, 12_000.0))
    };
    let ((quieter, middle_before), (as_it_is, _), (louder, middle_after)) =
        (highs_of_the_side(-12.0), highs_of_the_side(0.0), highs_of_the_side(12.0));
    assert!(louder > 10.0 * as_it_is && quieter < 0.1 * as_it_is, "{quieter}, {as_it_is}, {louder}");
    assert!((middle_after / middle_before - 1.0).abs() < 1e-4, "the middle is left alone");
}

// ---- Waveshaper: the wave of a sound bent along a curve

/// A waveshaper of one type, with no drive and its volume as it is: what comes out is
/// what the curve makes of the sound.
fn shaper(kind: usize) -> Play<'static> {
    let table = table::<Waveshaper>();
    Play::new(table).set(waveshaper::KIND, kind as f32).set(waveshaper::DRIVE, 0.0).set(waveshaper::VOLUME, 0.0)
}

/// What a waveshaper makes of a tone of 440 Hz, once it has settled.
fn shaped(play: Play, level: f32) -> Vec<f32> {
    let input = tone_for(0.5, 440.0, level);
    Play { input: &input, ..play }.run(table::<Waveshaper>(), 24_000).0[12_000..].to_vec()
}

/// How loud the overtones of a tone of 440 Hz are in a sound: the tone itself first, then
/// the second, and so on up to the eighth.
fn up_to_the_eighth(sound: &[f32]) -> Vec<f32> {
    (1..=8).map(|times| level_at(sound, 440.0 * times as f32)).collect()
}

#[test]
fn the_soft_curve_leaves_a_quiet_sound_as_it_is_and_holds_a_loud_one_under_the_ceiling() {
    let quiet = shaped(shaper(waveshaper::SOFT), 0.05);
    assert!((peak(&quiet) - 0.05).abs() < 0.001, "{}", peak(&quiet));
    let loud = shaped(shaper(waveshaper::SOFT).set(waveshaper::DRIVE, drive_of(36.0)), 1.0);
    assert!(peak(&loud) > 0.9 && peak(&loud) < 1.1, "{}", peak(&loud));
    // A wave that is held under a ceiling on both sides alike has the odd overtones only.
    let found = up_to_the_eighth(&loud);
    assert!(found[2] > 0.2 * found[0] && found[1] < 0.01 * found[0], "{found:?}");
}

#[test]
fn the_shape_of_the_soft_curve_is_how_sharp_its_bend_is() {
    // A tone at half the ceiling. A round bend has turned it down already, and a sharp one
    // has not reached it.
    let at_half = |shape: f32| peak(&shaped(shaper(waveshaper::SOFT).set(waveshaper::SHAPE, shape), 0.5));
    assert!((at_half(0.0) - 0.333).abs() < 0.01, "round: a third, and not a half ({})", at_half(0.0));
    assert!((at_half(1.0) - 0.5).abs() < 0.01, "sharp: as it came in ({})", at_half(1.0));
}

#[test]
fn the_fold_curve_turns_a_wave_back_from_the_ceiling() {
    // A tone that is pushed to three times the ceiling goes up to it, back down to the
    // floor, and up again, in each half of its wave: it crosses the middle three times as often.
    let folded = shaped(shaper(waveshaper::FOLD).set(waveshaper::DRIVE, drive_of(9.54)), 1.0);
    assert!(peak(&folded) < 1.1, "{}", peak(&folded));
    let plain = shaped(shaper(waveshaper::FOLD), 0.5);
    assert_eq!(cycles(&folded), 3 * cycles(&plain));

    // Sharp turns give overtones all the way up. Round turns give none above the tenth or so.
    let from_the_15th_up = |shape: f32| {
        let play = shaper(waveshaper::FOLD).set(waveshaper::DRIVE, drive_of(9.54)).set(waveshaper::SHAPE, shape);
        let sound = shaped(play, 1.0);
        (15..=25).map(|times| level_at(&sound, 440.0 * times as f32)).sum::<f32>()
    };
    let (sharp, round) = (from_the_15th_up(0.0), from_the_15th_up(1.0));
    assert!(sharp > 0.02 && round < 0.1 * sharp, "sharp {sharp}, round {round}");
}

#[test]
fn the_rectify_curve_takes_the_lower_half_of_the_wave_away_or_turns_it_up() {
    let made_of =
        |shape: f32| up_to_the_eighth(&shaped(shaper(waveshaper::RECTIFY).set(waveshaper::SHAPE, shape), 0.25));
    let (as_it_is, half_gone, turned_up) = (made_of(0.0), made_of(0.5), made_of(1.0));
    assert!(as_it_is[1] < 0.01 * as_it_is[0], "at 0 the tone is as it came in: {as_it_is:?}");
    assert!(half_gone[1] > 0.3 * half_gone[0], "half way, the tone and its octave: {half_gone:?}");
    assert!(turned_up[0] < 0.01 * turned_up[1], "right up, the octave and no more of the tone: {turned_up:?}");
}

#[test]
fn the_harmonic_curve_turns_a_full_level_tone_into_one_of_its_overtones() {
    for (shape, overtone) in [(0.0, 2), (0.5, 5), (1.0, 8)] {
        let found = up_to_the_eighth(&shaped(shaper(waveshaper::HARMONIC).set(waveshaper::SHAPE, shape), 1.0));
        for (at, level) in found.iter().enumerate() {
            if at + 1 == overtone {
                assert!(*level > 0.9, "shape {shape}: overtone {overtone} at full level: {found:?}");
            } else {
                assert!(*level < 0.02, "shape {shape}: and nothing at overtone {}: {found:?}", at + 1);
            }
        }
    }
}

#[test]
fn the_dead_zone_curve_lets_nothing_through_that_is_quieter_than_its_zone() {
    // Half way, the zone is 0.45 wide.
    let zone = || shaper(waveshaper::DEAD_ZONE).set(waveshaper::SHAPE, 0.5);
    assert!(peak(&shaped(zone(), 0.4)) < 0.001, "{}", peak(&shaped(zone(), 0.4)));
    let tips = peak(&shaped(zone(), 0.9));
    assert!((tips - 0.82).abs() < 0.05, "of a tone of 0.9 the tips come through, at full size: {tips}");
}

#[test]
fn the_bias_of_a_waveshaper_bends_the_two_halves_of_the_wave_unevenly() {
    let even = |bias: f32| {
        let play = shaper(waveshaper::SOFT).set(waveshaper::DRIVE, drive_of(12.0)).set(waveshaper::BIAS, bias);
        let found = up_to_the_eighth(&shaped(play, 0.5));
        found[1] / found[0]
    };
    assert!(even(0.0) < 0.001, "with none there is no even overtone: {}", even(0.0));
    assert!(even(0.5) > 0.1, "with some, the octave is there: {}", even(0.5));

    // Silence stays silence, wherever the bias puts it on the curve.
    let silence = vec![0.0; 4800];
    for kind in [waveshaper::SOFT, waveshaper::HARMONIC, waveshaper::DEAD_ZONE] {
        let play = Play { input: &silence, ..shaper(kind) }.set(waveshaper::BIAS, 1.0);
        assert_eq!(peak(&play.run(table::<Waveshaper>(), 4800).0), 0.0, "type {kind}");
    }
}

#[test]
fn a_waveshaper_adds_few_false_tones_and_its_high_cut_takes_the_top_off() {
    // The curve is run at four times the sample rate. With a flat cut and a lot of drive,
    // what folds back is a quarter of what plain clipping leaves (see the test of the fuzz).
    let hard = Play::new(table::<Waveshaper>()).set(waveshaper::DRIVE, drive_of(30.0)).set(waveshaper::SHAPE, 1.0);
    let found = false_tones(table::<Waveshaper>(), hard);
    assert!(found.iter().all(|level| *level < 0.02), "{found:?}");

    // A tone of 440 Hz that is all but a square wave, and its seventh overtone at 3080 Hz.
    let seventh = |high_cut: f32| {
        let play = shaper(waveshaper::SOFT).set(waveshaper::DRIVE, drive_of(36.0)).set(waveshaper::HIGH_CUT, high_cut);
        let found = up_to_the_eighth(&shaped(play, 1.0));
        found[6] / found[0]
    };
    assert!(seventh(1000.0) < 0.5 * seventh(20_000.0), "{} against {}", seventh(1000.0), seventh(20_000.0));
}

#[test]
fn the_mix_and_the_volume_of_a_waveshaper() {
    // With no mix the sound comes out as it went in, 24 frames late: the time the bending takes.
    let input = tone(440.0, 0.5);
    let play = Play { input: &input, ..Play::new(table::<Waveshaper>()) }.set(waveshaper::DRIVE, 1.0);
    let (left, _) = play.set(waveshaper::MIX, 0.0).run(table::<Waveshaper>(), 9600);
    assert_eq!(left[24..], input[..9576]);

    let at = |volume: f32| peak(&shaped(shaper(waveshaper::SOFT).set(waveshaper::VOLUME, volume), 0.05));
    assert!((at(-6.02) / at(0.0) - 0.5).abs() < 0.01, "6 dB down is half as loud");
}

#[test]
fn a_new_waveshaper_gives_a_sound_back_about_as_loud_as_it_came_in() {
    let input = tone_for(0.5, 440.0, 0.5);
    let (left, _) = Play { input: &input, ..Play::new(table::<Waveshaper>()) }.run(table::<Waveshaper>(), 24_000);
    let louder = 20.0 * (loudness(&left[12_000..]) / loudness(&input)).log10();
    assert!(louder.abs() < 3.0, "{louder} dB");
}

// ---- Notch filter: a narrow band taken out of a sound

/// How loud a notch filter leaves a full-level tone of `hz` on each side, in dB. 0 is as it came in.
fn through_the_notch(play: &Play, hz: f32) -> (f32, f32) {
    let input = tone_for(0.5, hz, 1.0);
    let (left, right) = Play { input: &input, params: play.params.clone(), ..Play::new(table::<Notch>()) }
        .run(table::<Notch>(), 24_000);
    (20.0 * peak(&left[12_000..]).log10(), 20.0 * peak(&right[12_000..]).log10())
}

/// A notch at 1000 Hz, as a new notch filter has it.
fn notch_at_1000() -> Play<'static> {
    Play::new(table::<Notch>())
}

#[test]
fn a_notch_takes_its_frequency_out_of_a_sound_and_leaves_the_rest() {
    let (at_the_notch, _) = through_the_notch(&notch_at_1000(), 1000.0);
    assert!(at_the_notch < -50.0, "{at_the_notch} dB");
    for hz in [100.0, 250.0, 4000.0, 10_000.0] {
        let (far_from_it, _) = through_the_notch(&notch_at_1000(), hz);
        assert!(far_from_it.abs() < 0.5, "a tone of {hz} Hz: {far_from_it} dB");
    }
    let moved = notch_at_1000().set(notch::FREQUENCY, 250.0);
    assert!(through_the_notch(&moved, 250.0).0 < -50.0 && through_the_notch(&moved, 1000.0).0.abs() < 0.5);
}

#[test]
fn the_width_of_a_notch_is_how_far_to_each_side_of_its_frequency_it_reaches() {
    // A notch of one octave is 3 dB down half an octave above its frequency, at 1414 Hz.
    let half_an_octave_up = |width: f32| through_the_notch(&notch_at_1000().set(notch::WIDTH, width), 1414.2).0;
    assert!((half_an_octave_up(1.0) + 3.0).abs() < 0.3, "{} dB", half_an_octave_up(1.0));
    assert!(half_an_octave_up(0.1).abs() < 0.1, "a narrow notch does not reach it: {} dB", half_an_octave_up(0.1));
    assert!(half_an_octave_up(4.0) < -12.0, "a wide one takes most of it: {} dB", half_an_octave_up(4.0));
}

#[test]
fn the_cut_of_a_notch_is_how_many_db_it_takes_off_at_its_frequency() {
    for cut in [0.0, 6.0, 12.0, 30.0] {
        let (left, _) = through_the_notch(&notch_at_1000().set(notch::DEPTH, cut), 1000.0);
        assert!((left + cut).abs() < 0.2, "a cut of {cut} dB took off {} dB", -left);
    }
}

#[test]
fn more_notches_are_at_the_overtones_of_the_first() {
    let four = notch_at_1000().set(notch::NOTCHES, 4.0).set(notch::WIDTH, 0.1);
    for hz in [1000.0, 2000.0, 3000.0, 4000.0] {
        assert!(through_the_notch(&four, hz).0 < -40.0, "{hz} Hz: {} dB", through_the_notch(&four, hz).0);
    }
    for hz in [1500.0, 2500.0, 5000.0] {
        assert!(through_the_notch(&four, hz).0.abs() < 1.0, "{hz} Hz: {} dB", through_the_notch(&four, hz).0);
    }
    let one = notch_at_1000().set(notch::WIDTH, 0.1);
    assert!(through_the_notch(&one, 2000.0).0.abs() < 0.1, "with one notch the octave is left alone");
}

#[test]
fn the_spread_of_a_notch_puts_the_notch_of_the_right_side_higher_than_that_of_the_left() {
    let an_octave_apart = notch_at_1000().set(notch::SPREAD, 12.0);
    let (left, right) = through_the_notch(&an_octave_apart, 1000.0);
    assert!(left < -50.0 && right.abs() < 1.5, "at 1000 Hz: left {left} dB, right {right} dB");
    let (left, right) = through_the_notch(&an_octave_apart, 2000.0);
    assert!(right < -50.0 && left.abs() < 1.5, "at 2000 Hz: left {left} dB, right {right} dB");
}

#[test]
fn a_notch_filter_with_no_mix_passes_the_sound_untouched() {
    let input = tone(1000.0, 0.5);
    let play = Play { input: &input, ..notch_at_1000() }.set(notch::MIX, 0.0);
    assert_eq!(play.run(table::<Notch>(), 9600).0, input);
}

#[test]
fn a_notch_that_is_moved_slides_to_its_new_frequency_with_no_click() {
    let input = tone_for(1.0, 440.0, 0.5);
    let play = Play { input: &input, ..notch_at_1000() }.turn(24_000, notch::FREQUENCY, 4000.0);
    let (left, _) = play.run(table::<Notch>(), 48_000);
    let (before, after) = (biggest_step(&left[12_000..24_000]), biggest_step(&left[24_000..]));
    assert!(after < 1.05 * before, "no bigger a step from one frame to the next: {after} against {before}");
}

// ---- Lo-fi: a sound made worse in the ways that old machines do

/// A lo-fi effect with every part of it turned off. Each test turns one part on.
fn lofi_off() -> Play<'static> {
    [lofi::WOW, lofi::FLUTTER, lofi::DRIVE, lofi::HEAD_BUMP, lofi::DROPOUTS, lofi::STEREO]
        .iter()
        .fold(Play::new(table::<Lofi>()), |play, setting| play.set(*setting, 0.0))
        .set(lofi::LOW_CUT, 20.0)
        .set(lofi::HIGH_CUT, 20_000.0)
        .set(lofi::HISS, -60.0)
}

/// The left side of what a lo-fi effect makes of a pure tone.
fn worse(play: Play, hz: f32, level: f32, seconds: f32) -> Vec<f32> {
    let input = tone_for(seconds, hz, level);
    Play { input: &input, ..play }.run(table::<Lofi>(), input.len()).0
}

/// How many dB louder a lo-fi effect makes a tone of `hz`. 0 is as it came in.
fn lifted_by_lofi(play: Play, hz: f32) -> f32 {
    20.0 * (level_at(&worse(play, hz, 0.25, 1.0)[24_000..], hz) / 0.25).log10()
}

/// The pitch of a tone that was sent in at `hz`, in each stretch of `frames` of it: how
/// many cents it is above that. It is read from the places where the wave rises through zero.
fn cents_off(sound: &[f32], frames: usize, hz: f32) -> Vec<f32> {
    let pitch = |stretch: &[f32]| {
        let rises: Vec<f32> = (1..stretch.len())
            .filter(|i| stretch[i - 1] < 0.0 && stretch[*i] >= 0.0)
            .map(|i| i as f32 - stretch[i] / (stretch[i] - stretch[i - 1]))
            .collect();
        (rises.len() - 1) as f32 * RATE as f32 / (rises[rises.len() - 1] - rises[0])
    };
    sound.chunks_exact(frames).map(|stretch| 1200.0 * (pitch(stretch) / hz).log2()).collect()
}

/// How many times a pitch goes from below the pitch that was sent in to above it.
fn turns(cents: &[f32]) -> usize {
    cents.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count()
}

fn highest(values: &[f32]) -> f32 {
    values.iter().copied().fold(f32::MIN, f32::max)
}

fn lowest(values: &[f32]) -> f32 {
    values.iter().copied().fold(f32::MAX, f32::min)
}

#[test]
fn with_every_part_off_a_lo_fi_gives_a_tone_back_as_loud_and_as_pure_as_it_came() {
    let out = worse(lofi_off(), 1000.0, 0.5, 1.0);
    assert!((level_at(&out[24_000..], 1000.0) - 0.5).abs() < 0.002, "{}", level_at(&out[24_000..], 1000.0));
    assert!(level_at(&out[24_000..], 3000.0) < 0.0005, "no overtone: {}", level_at(&out[24_000..], 3000.0));
    assert_eq!(cycles(&out), cycles(&tone_for(1.0, 1000.0, 0.5)), "and at its pitch");
}

#[test]
fn the_wow_moves_the_pitch_up_and_down_by_as_many_cents_as_it_is_set_to() {
    // The pitch of a tone of 1000 Hz, in each 20 ms of 3 seconds. The first tenth of a
    // second is left out: the tone starts there.
    let pitch = |wow: f32| {
        let play = lofi_off().set(lofi::WOW, wow).set(lofi::WOW_RATE, 2.0).set(lofi::RANDOM, 0.0);
        cents_off(&worse(play, 1000.0, 0.5, 3.1)[4800..], 960, 1000.0)
    };
    let moved = pitch(30.0);
    assert!((highest(&moved) - 30.0).abs() < 1.5 && (lowest(&moved) + 30.0).abs() < 1.5, "{moved:?}");
    let steady = pitch(0.0);
    assert!(highest(&steady) < 0.1 && lowest(&steady) > -0.1, "with none the pitch is steady: {steady:?}");
}

#[test]
fn the_wow_rate_is_how_many_times_in_a_second_the_pitch_goes_round() {
    let rounds = |rate: f32| {
        let play = lofi_off().set(lofi::WOW, 30.0).set(lofi::WOW_RATE, rate).set(lofi::RANDOM, 0.0);
        turns(&cents_off(&worse(play, 1000.0, 0.5, 4.0), 960, 1000.0))
    };
    assert_eq!((rounds(0.5), rounds(2.0)), (2, 8), "in four seconds");
}

#[test]
fn the_flutter_moves_the_pitch_a_little_and_fast() {
    // The pitch of a tone of 4000 Hz, in each 5 ms of a second, after the tenth of a second
    // that the tone starts in.
    let pitch = |flutter: f32, rate: f32| {
        let play = lofi_off().set(lofi::FLUTTER, flutter).set(lofi::FLUTTER_RATE, rate).set(lofi::RANDOM, 0.0);
        cents_off(&worse(play, 4000.0, 0.5, 1.1)[4800..], 240, 4000.0)
    };
    let moved = pitch(20.0, 10.0);
    assert!((highest(&moved) - 20.0).abs() < 1.5 && (lowest(&moved) + 20.0).abs() < 1.5, "{moved:?}");
    assert_eq!((turns(&moved), turns(&pitch(20.0, 25.0))), (10, 25), "the flutter rate is the rounds in a second");
    let steady = pitch(0.0, 10.0);
    assert!(highest(&steady) < 0.1 && lowest(&steady) > -0.1, "with none the pitch is steady: {steady:?}");
}

#[test]
fn with_no_random_the_wow_goes_round_evenly_and_with_all_of_it_the_wow_wanders() {
    // Each round of a wow of 2 Hz is 25 stretches of 20 ms long. The first round is left
    // out: the tone starts there.
    let rounds = |random: f32| {
        let play = lofi_off().set(lofi::WOW, 30.0).set(lofi::WOW_RATE, 2.0).set(lofi::RANDOM, random);
        cents_off(&worse(play, 1000.0, 0.5, 6.0)[24_000..], 960, 1000.0)
    };
    // How far the pitch is from where it was one round before, at the most.
    let changes =
        |pitch: &[f32]| highest(&(25..pitch.len()).map(|i| (pitch[i] - pitch[i - 25]).abs()).collect::<Vec<_>>());
    let (even, wanders) = (rounds(0.0), rounds(1.0));
    assert!(changes(&even) < 0.5, "even: every round is as the last ({} cents)", changes(&even));
    assert!(changes(&wanders) > 10.0, "random: no round is as the last ({} cents)", changes(&wanders));
    assert!(highest(&wanders) < 31.0 && lowest(&wanders) > -31.0, "and it goes no further than the wow says");
}

#[test]
fn the_drive_of_a_lo_fi_rounds_the_peaks_off_and_keeps_a_sound_at_half_level_about_as_loud() {
    let driven = |drive: f32| worse(lofi_off().set(lofi::DRIVE, drive), 220.0, 0.5, 0.5)[12_000..].to_vec();
    for drive in [0.0, 0.5, 1.0] {
        assert!((peak(&driven(drive)) - 0.5).abs() < 0.1, "drive {drive}: {}", peak(&driven(drive)));
    }
    // Peaks that are rounded off on both sides alike are the odd overtones.
    let third = |drive: f32| against(&driven(drive), 220.0, &[660.0])[0];
    assert!(
        third(0.0) < 0.001 && third(0.5) > 0.05 && third(1.0) > 0.25,
        "{} {} {}",
        third(0.0),
        third(0.5),
        third(1.0)
    );
}

#[test]
fn a_tape_that_is_driven_bends_the_high_end_first() {
    let out = |hz: f32| lifted_by_lofi(lofi_off().set(lofi::DRIVE, 0.5), hz);
    assert!(out(8000.0) < out(200.0) - 2.0, "8 kHz {} dB, 200 Hz {} dB", out(8000.0), out(200.0));
}

#[test]
fn the_head_bump_lifts_the_low_end_around_80_hz() {
    let bump = || lofi_off().set(lofi::HEAD_BUMP, 6.0);
    assert!((lifted_by_lofi(bump(), 80.0) - 6.0).abs() < 0.3, "{} dB", lifted_by_lofi(bump(), 80.0));
    assert!(lifted_by_lofi(bump(), 1000.0).abs() < 0.2, "{} dB", lifted_by_lofi(bump(), 1000.0));
}

#[test]
fn the_low_cut_and_the_high_cut_of_a_lo_fi_take_the_ends_off() {
    // A telephone: what is two octaves outside it is 24 dB down.
    let telephone = || lofi_off().set(lofi::LOW_CUT, 300.0).set(lofi::HIGH_CUT, 3400.0);
    assert!(lifted_by_lofi(telephone(), 75.0) < -22.0, "{} dB", lifted_by_lofi(telephone(), 75.0));
    assert!(lifted_by_lofi(telephone(), 13_600.0) < -22.0, "{} dB", lifted_by_lofi(telephone(), 13_600.0));
    assert!(lifted_by_lofi(telephone(), 1000.0).abs() < 1.0, "{} dB", lifted_by_lofi(telephone(), 1000.0));
}

/// How loud a steady tone comes out of a lo-fi effect in each 10 ms of 5 seconds, against
/// how loud it is most of the time.
fn levels_through(play: Play, hz: f32) -> Vec<f32> {
    let out = worse(play, hz, 0.5, 5.0);
    let mut levels: Vec<f32> = out[4800..].as_chunks::<480>().0.iter().map(|stretch| loudness(stretch)).collect();
    let usual = {
        let mut sorted = levels.clone();
        sorted.sort_by(f32::total_cmp);
        sorted[sorted.len() / 2]
    };
    levels.iter_mut().for_each(|level| *level /= usual);
    levels
}

#[test]
fn in_a_dropout_the_sound_dips_for_a_moment_and_its_high_end_dips_more() {
    let dropouts = |amount: f32, hz: f32| levels_through(lofi_off().set(lofi::DROPOUTS, amount), hz);
    assert!(lowest(&dropouts(0.0, 200.0)) > 0.99, "with none the level is steady");

    let low = dropouts(1.0, 200.0);
    // A dip is where the level falls under two thirds of the usual.
    let dips = low.windows(2).filter(|w| w[0] >= 0.67 && w[1] < 0.67).count();
    assert!((4..=12).contains(&dips), "right up there are about two in a second: {dips} in five seconds");
    assert!(lowest(&low) < 0.25 && lowest(&low) > 0.08, "of up to 20 dB: {}", lowest(&low));
    let high = dropouts(1.0, 6000.0);
    assert!(lowest(&high) < 0.3 * lowest(&low), "6 kHz {} against 200 Hz {}", lowest(&high), lowest(&low));
}

/// What a setting of a lo-fi effect adds to a low tone: what comes out with it, less what
/// comes out without it.
fn added_by(setting: usize, value: f32, play: impl Fn() -> Play<'static>) -> Vec<f32> {
    let (with, without) = (worse(play().set(setting, value), 100.0, 0.25, 2.0), worse(play(), 100.0, 0.25, 2.0));
    with.iter().zip(&without).map(|(with, without)| with - without).skip(48_000).collect()
}

#[test]
fn the_hiss_is_as_loud_as_it_is_set_to_and_has_little_low_end() {
    for db in [-50.0, -30.0] {
        let hiss = added_by(lofi::HISS, db, lofi_off);
        assert!(
            (20.0 * loudness(&hiss).log10() - db).abs() < 1.5,
            "{db} dB gave {} dB",
            20.0 * loudness(&hiss).log10()
        );
    }
    let hiss = added_by(lofi::HISS, -40.0, lofi_off);
    assert!(power_between(&hiss, 100.0, 200.0) < 0.1 * power_between(&hiss, 4000.0, 8000.0));
}

#[test]
fn the_crackle_is_single_clicks_and_there_are_more_of_them_as_it_goes_up() {
    assert_eq!(peak(&added_by(lofi::CRACKLE, 0.0, lofi_off)), 0.0);
    let (few, many) = (added_by(lofi::CRACKLE, 0.3, lofi_off), added_by(lofi::CRACKLE, 1.0, lofi_off));
    // A click: the sound goes over a twentieth of full level after 5 ms under it.
    let clicks = |sound: &[f32]| sound.windows(241).filter(|w| peak(&w[..240]) < 0.05 && w[240].abs() >= 0.05).count();
    assert!((1..=8).contains(&clicks(&few)), "a few in a second: {}", clicks(&few));
    assert!(clicks(&many) > 3 * clicks(&few), "many: {} against {}", clicks(&many), clicks(&few));
    let silent = few.iter().filter(|x| x.abs() < 0.001).count() as f32 / few.len() as f32;
    assert!(silent > 0.8, "there is silence between them: {silent}");
}

#[test]
fn the_hum_is_a_low_tone_with_overtones_at_the_pitch_of_the_mains() {
    let hum = added_by(lofi::HUM, -40.0, lofi_off);
    assert!((20.0 * loudness(&hum).log10() + 40.0).abs() < 1.0, "{} dB", 20.0 * loudness(&hum).log10());
    let overtones = against(&hum, 50.0, &[100.0, 150.0, 60.0]);
    assert!((overtones[0] - 0.5).abs() < 0.05 && (overtones[1] - 0.25).abs() < 0.05, "{overtones:?}");
    assert!(overtones[2] < 0.05, "and nothing at 60 Hz: {overtones:?}");

    let american = added_by(lofi::HUM, -40.0, || lofi_off().set(lofi::MAINS, 1.0));
    assert!(against(&american, 60.0, &[50.0])[0] < 0.05, "with the mains at 60 Hz it is there");
}

#[test]
fn the_noises_of_a_lo_fi_stop_when_no_sound_comes_in() {
    let noisy = || lofi_off().set(lofi::HISS, -30.0).set(lofi::CRACKLE, 1.0).set(lofi::HUM, -30.0);
    let silence = vec![0.0; 48_000];
    assert_eq!(peak(&Play { input: &silence, ..noisy() }.run(table::<Lofi>(), 48_000).0), 0.0, "silence gives silence");

    // Half a second of a tone, and then silence.
    let mut input = tone_for(0.5, 440.0, 0.5);
    input.resize(3 * 48_000, 0.0);
    let (left, _) = Play { input: &input, ..noisy() }.run(table::<Lofi>(), input.len());
    assert!(peak(&left[36_000..43_000]) > 0.02, "the noises go on for half a second after the tone");
    assert!(peak(&left[2 * 48_000..]) < 0.0001, "and then they fade: {}", peak(&left[2 * 48_000..]));
}

#[test]
fn the_bits_of_a_lo_fi_are_how_many_steps_of_loudness_there_are() {
    let steps = |bits: f32| {
        // A tone at full level, once it is steady.
        let out = worse(lofi_off().set(lofi::BITS, bits), 220.0, 1.0, 0.5);
        let mut values: Vec<i32> = out[12_000..].iter().map(|x| (x * 32_768.0).round() as i32).collect();
        values.sort();
        values.dedup();
        values.len()
    };
    assert_eq!(steps(4.0), 17, "4 bits: 8 steps on each side of silence, and silence");
    assert!(steps(16.0) > 1000, "16 bits: more than the ear can tell apart ({})", steps(16.0));
}

#[test]
fn the_sample_rate_of_a_lo_fi_is_how_many_times_in_a_second_the_sound_changes() {
    let changes = |rate: f32| {
        let out = worse(lofi_off().set(lofi::SAMPLE_RATE, rate), 220.0, 1.0, 1.0);
        out.windows(2).filter(|w| w[0] != w[1]).count()
    };
    assert!((5900..=6000).contains(&changes(6000.0)), "{}", changes(6000.0));
    assert!(changes(48_000.0) > 47_000, "{}", changes(48_000.0));
}

#[test]
fn the_stereo_of_a_lo_fi_is_how_different_its_two_sides_are() {
    // A new one, with its wow, flutter, dropouts and hiss.
    let sides = |stereo: f32| {
        let input = tone_for(2.0, 440.0, 0.5);
        Play { input: &input, ..Play::new(table::<Lofi>()) }.set(lofi::STEREO, stereo).run(table::<Lofi>(), 96_000)
    };
    let (left, right) = sides(0.0);
    assert_eq!(left, right, "at 0 a sound with both sides the same stays so");
    let (left, right) = sides(1.0);
    let apart: Vec<f32> = left.iter().zip(&right).map(|(left, right)| left - right).collect();
    assert!(loudness(&apart) > 0.1 * loudness(&left), "{} against {}", loudness(&apart), loudness(&left));
    assert!((loudness(&right) / loudness(&left) - 1.0).abs() < 0.1, "and both sides are as loud");
}

#[test]
fn a_lo_fi_with_no_mix_passes_the_sound_untouched() {
    let input = tone_for(1.0, 440.0, 0.5);
    let play = Play { input: &input, ..Play::new(table::<Lofi>()) }.set(lofi::MIX, 0.0).set(lofi::CRACKLE, 1.0);
    assert_eq!(play.run(table::<Lofi>(), 48_000).0, input);
}

#[test]
fn every_preset_of_the_lo_fi_gives_a_sound_back_about_as_loud_as_it_came_and_does_not_clip() {
    let presets = table::<Lofi>().presets.as_slice();
    let names: Vec<&str> = presets.iter().map(|preset| preset.name.as_str()).collect();
    assert_eq!(
        names,
        ["Cassette", "Studio tape", "Worn cassette", "Broken deck", "Old record", "Old sampler", "Telephone", "Radio"]
    );
    assert!(presets[0].sets.as_slice().is_empty(), "the first is a new module");
    for name in names {
        let out = worse(preset_of(table::<Lofi>(), name), 440.0, 0.4, 2.0);
        let louder = 20.0 * (loudness(&out[48_000..]) / (0.4 * std::f32::consts::FRAC_1_SQRT_2)).log10();
        assert!(louder.abs() < 3.0 && peak(&out) < 1.0, "{name}: {louder} dB, peak {}", peak(&out));
    }
}
