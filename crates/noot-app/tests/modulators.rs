//! The second set of modulators and the chord generator, as they are used in a project. An
//! envelope and note to value hear notes along a note link. Maths makes one value out of
//! two. A drawn curve follows the line of its pattern. A MIDI CC module follows a control
//! of the hardware. A step sequencer keeps time with the song. A chord generator plays a
//! chord for each note.

mod common;

use common::*;
use noot_app::{Action, Selected, Tab};
use noot_doc::{Id, MidiTarget, ParamRef};
use noot_modules::{chord, curve, envelope, filter, maths, midi_cc, sine, steps};

fn set(studio: &mut Studio, module: Id, param: usize, value: f32) {
    studio.run(Action::SetParam { module, param, value, done: true });
}

/// A sine that is heard, a modulator of the given kind that hears the notes of the sine
/// along a note link, and a filter whose resonance the modulator moves. The note keys play
/// the sine. Returns (studio, modulator, filter).
fn hearing_the_notes_of_a_sine(kind: &str) -> (Studio, Id, Id) {
    let mut studio = Studio::new();
    let sine = studio.add_wired("noot.sine");
    let (listener, filter) = (studio.add(kind), studio.add("noot.filter"));
    studio.run(Action::AddNoteLink { from: sine, to: listener });
    studio.run(Action::AddControl { from: listener, to: filter, param: filter::RESONANCE });
    studio.run(Action::Select(Selected::Module(sine)));
    studio.settle();
    (studio, listener, filter)
}

/// Where the resonance of the filter is now. Its knob is set to 0.2, and its top is 1.
fn resonance(studio: &Studio, filter: Id) -> f32 {
    studio.app.moved(filter, filter::RESONANCE).unwrap()
}

#[test]
fn an_envelope_moves_a_setting_when_a_note_starts_and_lets_it_back_when_the_note_is_let_go() {
    let (mut studio, _, filter) = hearing_the_notes_of_a_sine("noot.envelope");
    assert_eq!(resonance(&studio, filter), 0.2, "where the knob is set, until a note is played");

    studio.live.key(0, true);
    studio.sound(RATE / 50);
    assert!(resonance(&studio, filter) > 0.8, "near the top after the attack: {}", resonance(&studio, filter));
    studio.sound(RATE);
    let held = resonance(&studio, filter);
    assert!((held - 0.6).abs() < 0.02, "half of the way up while the note is held, as the sustain is a half: {held}");

    studio.live.key(0, false);
    studio.sound(2 * RATE);
    assert!(resonance(&studio, filter) < 0.21, "and back after the release: {}", resonance(&studio, filter));
}

#[test]
fn note_to_value_puts_a_setting_higher_for_a_higher_note() {
    let (mut studio, _, filter) = hearing_the_notes_of_a_sine("noot.note_value");
    // The Z key is the note 60, which is 24 of the 60 notes from its low note to its high note.
    studio.live.key(0, true);
    studio.sound(RATE / 10);
    let middle_c = resonance(&studio, filter);
    assert!((middle_c - (0.2 + 0.4 * 0.8)).abs() < 0.01, "{middle_c}");
    // The key an octave up.
    studio.live.key(0, false);
    studio.live.key(12, true);
    studio.sound(RATE / 10);
    let octave_up = resonance(&studio, filter);
    assert!((octave_up - (0.2 + 0.6 * 0.8)).abs() < 0.01, "{octave_up}");

    studio.live.key(12, false);
    studio.sound(RATE / 10);
    assert_eq!(resonance(&studio, filter), octave_up, "it stays where the last note put it");
}

#[test]
fn an_envelope_set_to_inverse_ducks_the_drums_under_the_notes_of_a_synth() {
    let mut studio = Studio::new();
    let (synth, drums) = (studio.add("noot.synth"), studio.add("noot.drums"));
    let (low_pass, duck) = (studio.add("noot.filter"), studio.add("noot.envelope"));
    studio.run(Action::AddLink { from: drums, to: low_pass });
    studio.run(Action::AddNoteLink { from: synth, to: duck });
    studio.run(Action::AddControl { from: duck, to: low_pass, param: filter::CUTOFF });
    set(&mut studio, low_pass, filter::CUTOFF, 10_000.0);
    set(&mut studio, duck, envelope::INVERSE, 1.0);
    studio.run(Action::Select(Selected::Module(synth)));
    studio.settle();
    let cutoff = |studio: &Studio| studio.app.moved(low_pass, filter::CUTOFF).unwrap();
    let open = cutoff(&studio);
    assert!((open - 10_000.0).abs() < 1.0, "open until the synth is played: {open}");

    studio.live.key(0, true);
    studio.sound(RATE);
    assert!(cutoff(&studio) < 1000.0, "closed down while a note is held: {}", cutoff(&studio));
    studio.live.key(0, false);
    studio.sound(2 * RATE);
    assert!(cutoff(&studio) > 9500.0, "and open again after it: {}", cutoff(&studio));
}

#[test]
fn an_envelope_can_have_a_pattern_of_notes_of_its_own_and_be_played_by_the_note_keys() {
    let mut studio = Studio::new();
    let sine = studio.add_wired("noot.sine");
    let envelope = studio.add("noot.envelope");
    studio.run(Action::AddControl { from: envelope, to: sine, param: sine::LEVEL });
    studio.run(Action::Select(Selected::Module(envelope)));
    assert!(studio.app.takes_notes(envelope));
    let group = noot_app::group_of(noot_module_api::table::<noot_modules::Envelope>());
    assert_eq!(noot_app::MODULE_GROUPS[group].1, "Modulators", "it is listed with the modulators");

    studio.run(Action::AddPattern(envelope));
    studio.run(Action::ShowTab(Tab::Pattern));
    assert!(!studio.app.draws_lines(), "its pattern has cells to write notes in");
    studio.run(Action::EnterNote(0));
    studio.settle();
    let level = |studio: &Studio| studio.app.moved(sine, sine::LEVEL).unwrap();
    assert_eq!(level(&studio), 0.5);
    studio.run(Action::Play);
    studio.sound(RATE / 50);
    assert!(level(&studio) > 0.9, "the note of the pattern starts it: {}", level(&studio));
}

/// The least and the most a setting is over a second.
fn swing(studio: &mut Studio, module: Id, param: usize) -> (f32, f32) {
    studio.settle();
    let mut values = Vec::new();
    for _ in 0..100 {
        studio.sound(RATE / 100);
        values.push(studio.app.moved(module, param).unwrap());
    }
    (values.iter().copied().fold(f32::MAX, f32::min), values.iter().copied().fold(f32::MIN, f32::max))
}

#[test]
fn maths_multiplies_what_one_modulator_puts_out_by_its_other_value() {
    let mut studio = Studio::new();
    let sine = studio.add_wired("noot.sine");
    // An LFO whose wave takes a second to go round.
    let (lfo, maths) = (studio.add("noot.lfo"), studio.add("noot.maths"));
    studio.run(Action::AddControl { from: lfo, to: maths, param: maths::A });
    studio.run(Action::AddControl { from: maths, to: sine, param: sine::LEVEL });
    set(&mut studio, maths, maths::DOES, maths::MULTIPLY);

    // By itself the LFO would swing the level of the sine, which is set to a half, from the
    // bottom to the top. Times a half, it goes half as far.
    set(&mut studio, maths, maths::B, 0.5);
    let (least, most) = swing(&mut studio, sine, sine::LEVEL);
    assert!((least - 0.25).abs() < 0.02 && (most - 0.75).abs() < 0.02, "{least} to {most}");

    set(&mut studio, maths, maths::B, 0.0);
    let (least, most) = swing(&mut studio, sine, sine::LEVEL);
    assert_eq!((least, most), (0.5, 0.5), "times nothing, it moves nothing");
}

#[test]
fn a_drawn_curve_follows_the_line_of_its_pattern_and_moves_what_it_is_linked_to() {
    let mut studio = Studio::new();
    let sine = studio.add_wired("noot.sine");
    let curve = studio.add("noot.curve");
    studio.run(Action::AddControl { from: curve, to: sine, param: sine::LEVEL });
    studio.run(Action::AddPattern(curve));
    studio.run(Action::ShowTab(Tab::Pattern));
    assert!(studio.app.draws_lines(), "the pattern of a drawn curve has lines, not cells");
    // A line for its value, from the top of the knob at the start to the bottom two beats in.
    studio.run(Action::AddLine(curve::VALUE));
    let corner = |point, beats: i64, knob| Action::SetLinePoint {
        param: curve::VALUE,
        point,
        tick: beats * noot_core::TICKS_PER_BEAT,
        knob,
        done: true,
    };
    studio.run(corner(Some(0), 0, 1.0));
    studio.run(corner(None, 2, 0.0));
    studio.settle();

    // The level of the sine is set to a half: the curve takes it from the top to the bottom.
    let level = |studio: &Studio| studio.app.moved(sine, sine::LEVEL).unwrap();
    studio.run(Action::Play);
    studio.sound(BEAT / 10);
    assert!((level(&studio) - 0.95).abs() < 0.03, "near the top just after the start: {}", level(&studio));
    studio.sound(BEAT - BEAT / 10);
    assert!((level(&studio) - 0.5).abs() < 0.03, "where the knob is set, half way down the line: {}", level(&studio));
    studio.sound(BEAT - BEAT / 10);
    assert!((level(&studio) - 0.05).abs() < 0.03, "near the bottom at the end of the line: {}", level(&studio));
}

/// A quarter of a second goes by, as the screen is drawn and sound is made.
fn a_moment(studio: &mut Studio) {
    (0..50).for_each(|_| drop(studio.sound(256)));
}

#[test]
fn a_midi_cc_module_follows_a_control_of_the_hardware_and_moves_what_it_is_linked_to() {
    let mut studio = Studio::new();
    let sine = studio.add_wired("noot.sine");
    let cc = studio.add("noot.midi_cc");
    studio.run(Action::AddControl { from: cc, to: sine, param: sine::LEVEL });
    // MIDI learn on its value, and then the control of the hardware is moved.
    let value = MidiTarget::Param(ParamRef { module: cc, param: midi_cc::VALUE });
    studio.run(Action::LearnMidi(value));
    assert_eq!(studio.app.status, "Move a control of the MIDI hardware: it will move MIDI CC value");
    studio.app.live().control(0, 21, 64);
    a_moment(&mut studio);
    assert_eq!(studio.app.learned(value).map(|link| link.control), Some(21));

    // The level of the sine is set to a half. The control all the way up takes it to the top.
    let level = |studio: &Studio| studio.app.moved(sine, sine::LEVEL).unwrap();
    studio.app.live().control(0, 21, 127);
    a_moment(&mut studio);
    assert!(level(&studio) > 0.99, "{}", level(&studio));
    studio.app.live().control(0, 21, 0);
    a_moment(&mut studio);
    assert!((level(&studio) - 0.5).abs() < 0.01, "all the way down, it moves nothing: {}", level(&studio));
}

#[test]
fn a_new_step_sequencer_holds_its_step_in_beats_and_goes_through_its_values_in_time_with_the_song() {
    let mut studio = Studio::new();
    let sine = studio.add_wired("noot.sine");
    let sequencer = studio.add("noot.steps");
    let held = &studio.app.doc().module(sequencer).unwrap().beats;
    assert_eq!(held.get(&steps::STEP), Some(&0.25), "a quarter of a beat: a sixteenth note");

    // Two steps: all the way up, and all the way down. The level of the sine is set to a half.
    studio.run(Action::AddControl { from: sequencer, to: sine, param: sine::LEVEL });
    set(&mut studio, sequencer, steps::STEPS, 2.0);
    set(&mut studio, sequencer, steps::FIRST, 1.0);
    set(&mut studio, sequencer, steps::FIRST + 1, -1.0);
    studio.settle();
    studio.run(Action::Play);
    // The middle of each of the first four rows: a row is a quarter of a beat.
    studio.sound(ROW / 2);
    let mut levels = vec![studio.app.moved(sine, sine::LEVEL).unwrap()];
    for _ in 0..3 {
        studio.sound(ROW);
        levels.push(studio.app.moved(sine, sine::LEVEL).unwrap());
    }
    assert_eq!(levels, [1.0, 0.0, 1.0, 0.0]);
}

/// How much of a tone of this pitch there is in a sound.
fn tone(sound: &[f32], hz: f32) -> f32 {
    let turn = |i: usize| std::f32::consts::TAU * hz * i as f32 / RATE as f32;
    let sin: f32 = sound.iter().enumerate().map(|(i, x)| x * turn(i).sin()).sum();
    let cos: f32 = sound.iter().enumerate().map(|(i, x)| x * turn(i).cos()).sum();
    (sin * sin + cos * cos).sqrt() / sound.len() as f32
}

#[test]
fn a_chord_generator_plays_the_module_it_is_linked_to_a_chord_for_each_note() {
    let mut studio = Studio::new();
    let synth = studio.add_wired("noot.synth");
    let chords = studio.add("noot.chord");
    studio.run(Action::AddNoteLink { from: chords, to: synth });
    // The note keys play the chord generator.
    studio.run(Action::Select(Selected::Module(chords)));
    studio.settle();
    assert!(studio.app.takes_notes(chords) && studio.app.is_note_effect(chords));

    // The Z key is middle C. A major chord has the E above it, and a minor chord the E flat.
    let (c, e_flat, e, g) = (261.63, 311.13, 329.63, 392.0);
    studio.live.key(0, true);
    let major = studio.sound(RATE / 2);
    let heard = &major[RATE / 4..];
    assert!(tone(heard, c) > 0.01 && tone(heard, g) > 0.01, "{} {}", tone(heard, c), tone(heard, g));
    assert!(tone(heard, e) > 4.0 * tone(heard, e_flat), "{} {}", tone(heard, e), tone(heard, e_flat));

    studio.live.key(0, false);
    studio.sound(3 * RATE);
    assert!(peak(&studio.sound(RATE / 10)) < 0.001, "letting the key go lets go of the whole chord");

    set(&mut studio, chords, chord::CHORD, chord::MINOR);
    studio.live.key(0, true);
    let minor = studio.sound(RATE / 2);
    let heard = &minor[RATE / 4..];
    assert!(tone(heard, e_flat) > 4.0 * tone(heard, e), "{} {}", tone(heard, e_flat), tone(heard, e));
}
