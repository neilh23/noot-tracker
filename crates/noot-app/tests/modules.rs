//! The module editor's commands: adding, wiring, settings, and undo.

mod common;

use common::*;
use noot_app::{ADD_PAGES, Action, AudioSettings, Flag, Selected, Tab, from_knob, show_value, to_knob};
use noot_module_api::Param;

#[test]
fn a_new_project_has_a_way_out_to_the_sound_card_and_nothing_else() {
    let studio = Studio::new();
    let doc = studio.app.doc();
    assert_eq!(doc.modules.len(), 1);
    assert_eq!((doc.modules[0].kind.as_str(), doc.modules[0].name.as_str()), ("noot.out", "Main out"));
    assert_eq!((studio.app.name(), studio.app.dirty()), ("Untitled".to_string(), false));
}

#[test]
fn a_module_is_added_with_its_usual_settings_and_a_name_of_its_own() {
    let mut studio = Studio::new();
    let (first, second) = (studio.add("noot.synth"), studio.add("noot.synth"));
    let doc = studio.app.doc();
    let names = [first, second].map(|id| doc.module(id).unwrap().name.clone());
    assert_eq!(names, ["Simple synth", "Simple synth 2"]);

    let synth = doc.module(first).unwrap();
    let knobs = studio.app.descriptor("noot.synth").unwrap().params.as_slice();
    assert_eq!(synth.params.len(), knobs.len());
    assert_eq!(synth.params[5], 2000.0, "the cutoff starts where the module says");
    let on_the_box: Vec<&str> = synth.small.iter().map(|p| knobs[*p].name.as_str()).collect();
    assert_eq!(on_the_box, ["cutoff", "resonance", "volume"]);
    assert_eq!(studio.app.view.selected, Selected::Module(second), "the new module is selected");
}

#[test]
fn a_synth_wired_to_the_output_is_played_from_the_note_keys() {
    let mut studio = Studio::new();
    studio.add_wired("noot.synth");
    studio.settle();
    assert_eq!(peak(&studio.sound(4800)), 0.0);

    studio.live.key(0, true);
    assert!(peak(&studio.sound(4800)) > 0.05, "the Z key is down");
    studio.live.key(0, false);
    studio.sound(RATE);
    assert_eq!(peak(&studio.sound(4800)), 0.0, "and up again");
}

#[test]
fn the_sources_worked_out_from_models_are_played_from_the_note_keys() {
    let sources = [("noot.plucked", "Plucked string"), ("noot.bars", "Tuned percussion"), ("noot.piano", "Piano")];
    for (kind, name) in sources.into_iter().chain([("noot.bowed", "Bowed strings")]) {
        let mut studio = Studio::new();
        let source = studio.add_wired(kind);
        assert_eq!(studio.app.doc().module(source).unwrap().name, name);
        studio.settle();
        assert_eq!(peak(&studio.sound(4800)), 0.0);

        studio.live.key(0, true);
        assert!(peak(&studio.sound(4800)) > 0.02, "{name}: the Z key is down");
        // A string is damped when the key goes up. A bar rings on, and dies away by itself.
        studio.live.key(0, false);
        studio.sound(4 * RATE);
        assert!(peak(&studio.sound(4800)) < 0.000_01, "{name}: and up again");
    }
}

#[test]
fn the_box_of_a_piano_has_the_knobs_for_its_felt_its_overtones_its_lid_and_its_volume() {
    let mut studio = Studio::new();
    let piano = studio.add_wired("noot.piano");
    let knobs = studio.app.descriptor("noot.piano").unwrap().params.as_slice();
    let module = studio.app.doc().module(piano).unwrap().clone();
    let on_the_box: Vec<&str> = module.small.iter().map(|p| knobs[*p].name.as_str()).collect();
    assert_eq!(on_the_box, ["hardness", "sing", "lid", "volume"]);
}

#[test]
fn the_box_of_a_new_effect_has_the_three_knobs_that_are_named_for_its_kind() {
    let on_the_box = |kind: &str| -> Vec<String> {
        let mut studio = Studio::new();
        let effect = studio.add(kind);
        let knobs = studio.app.descriptor(kind).unwrap().params.as_slice();
        let module = studio.app.doc().module(effect).unwrap();
        module.small.iter().map(|p| knobs[*p].name.as_str().to_string()).collect()
    };
    assert_eq!(on_the_box("noot.gate"), ["threshold", "hold", "release"]);
    assert_eq!(on_the_box("noot.eq"), ["low gain", "high mid gain", "high gain"]);
    assert_eq!(on_the_box("noot.reverb"), ["decay", "damping", "mix"]);
}

#[test]
fn every_setting_that_the_app_finds_by_its_name_is_a_setting_of_its_kind_of_module() {
    let studio = Studio::new();
    let on_the_boxes =
        noot_app::SMALL_VIEWS.iter().flat_map(|(kind, names)| names.iter().map(move |name| (*kind, *name)));
    let in_beats = noot_app::HELD_IN_BEATS.iter().map(|(kind, name, _)| (*kind, *name));
    for (kind, name) in on_the_boxes.chain(in_beats) {
        let settings = studio.app.descriptor(kind).unwrap_or_else(|| panic!("{kind}")).params.as_slice();
        assert!(settings.iter().any(|setting| setting.name.as_str() == name), "{kind} has no setting \"{name}\"");
    }
}

#[test]
fn a_setting_that_got_a_new_name_is_known_by_it_and_no_setting_has_its_old_name() {
    let studio = Studio::new();
    for (kind, old, now) in noot_app::ONCE_CALLED {
        let settings = studio.app.descriptor(kind).unwrap_or_else(|| panic!("{kind}")).params.as_slice();
        let names: Vec<&str> = settings.iter().map(|setting| setting.name.as_str()).collect();
        assert!(names.contains(&now) && !names.contains(&old), "{kind}: {old} is {now} now");
    }
}

#[test]
fn the_box_of_the_bowed_strings_has_the_knobs_for_the_bow_the_vibrato_and_the_volume() {
    let mut studio = Studio::new();
    let strings = studio.add_wired("noot.bowed");
    let knobs = studio.app.descriptor("noot.bowed").unwrap().params.as_slice();
    let module = studio.app.doc().module(strings).unwrap().clone();
    let on_the_box: Vec<&str> = module.small.iter().map(|p| knobs[*p].name.as_str()).collect();
    assert_eq!(on_the_box, ["pressure", "position", "vibrato", "volume"]);
}

#[test]
fn an_fm_synth_is_played_from_the_note_keys_and_its_box_has_three_of_its_many_knobs() {
    let mut studio = Studio::new();
    let synth = studio.add_wired("noot.fm");
    let knobs = studio.app.descriptor("noot.fm").unwrap().params.as_slice();
    let module = studio.app.doc().module(synth).unwrap().clone();
    let on_the_box: Vec<&str> = module.small.iter().map(|p| knobs[*p].name.as_str()).collect();
    assert_eq!((module.name.as_str(), on_the_box), ("FM synth", vec!["feedback", "level 2", "volume"]));

    studio.settle();
    studio.live.key(0, true);
    assert!(peak(&studio.sound(4800)) > 0.05, "the Z key is down");
    studio.live.key(0, false);
    studio.sound(RATE);
    assert_eq!(peak(&studio.sound(4800)), 0.0, "and up again");
}

#[test]
fn the_note_keys_play_an_octave_higher_after_octave_up() {
    let mut studio = Studio::new();
    studio.add_wired("noot.sine");
    studio.settle();
    let cycles = |sound: &[f32]| sound.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count();
    // The H key is the A above the Z key's C.
    studio.live.key(9, true);
    let a4 = cycles(&studio.sound(RATE));
    studio.live.key(9, false);
    studio.keys(&["]"]);
    studio.live.key(9, true);
    let a5 = cycles(&studio.sound(RATE));
    assert!(a4.abs_diff(440) <= 2 && a5.abs_diff(880) <= 2, "{a4} then {a5} cycles in a second");
}

#[test]
fn a_key_let_go_after_the_selection_changed_still_ends_its_note() {
    let mut studio = Studio::new();
    let (sine, other) = (studio.add_wired("noot.sine"), studio.add("noot.sine"));
    studio.run(Action::Select(Selected::Module(sine)));
    studio.settle();
    studio.live.key(0, true);
    assert!(peak(&studio.sound(4800)) > 0.05);

    studio.run(Action::Select(Selected::Module(other)));
    studio.live.key(0, false);
    studio.sound(2 * RATE);
    assert_eq!(peak(&studio.sound(4800)), 0.0, "the note on the first module was let go");
}

#[test]
fn note_keys_play_nothing_while_text_is_being_typed() {
    let mut studio = Studio::new();
    studio.add_wired("noot.sine");
    studio.settle();
    studio.live.set_enabled(false);
    studio.live.key(0, true);
    assert_eq!(peak(&studio.sound(4800)), 0.0);
}

#[test]
fn only_sound_outputs_can_be_wired_to_sound_inputs() {
    let mut studio = Studio::new();
    let (synth, other, out) = (studio.add("noot.synth"), studio.add("noot.synth"), studio.main_out());
    let links = |studio: &Studio| studio.app.doc().links.len();

    studio.run(Action::AddLink { from: synth, to: other });
    assert_eq!((links(&studio), studio.app.status.as_str()), (0, "Simple synth 2 has no input"));
    studio.run(Action::AddLink { from: synth, to: synth });
    assert_eq!((links(&studio), studio.app.status.as_str()), (0, "A module cannot be linked to itself"));

    studio.run(Action::AddLink { from: synth, to: out });
    assert_eq!((links(&studio), studio.app.status.as_str()), (1, "Link Simple synth to Main out"));
    studio.run(Action::AddLink { from: synth, to: out });
    assert_eq!((links(&studio), studio.app.status.as_str()), (1, "these two are already linked"));
}

#[test]
fn a_link_can_go_to_an_input_after_the_first_such_as_the_key_input_of_a_gate() {
    let mut studio = Studio::new();
    let (kick, gate) = (studio.add("noot.sine"), studio.add("noot.gate"));
    studio.run(Action::AddLinkTo { from: kick, to: gate, input: 1 });
    let link = studio.app.doc().links.last().unwrap();
    assert_eq!((link.from, link.to, link.to_port), (kick, gate, 1));
    assert_eq!(studio.app.status, "Link Sine to the key input of Gate");

    // The same sound can go through the gate as well.
    studio.run(Action::AddLink { from: kick, to: gate });
    assert_eq!((studio.app.doc().links.len(), studio.app.status.as_str()), (2, "Link Sine to Gate"));
}

#[test]
fn a_link_can_leave_an_output_after_the_first_such_as_those_of_a_splitter() {
    let mut studio = Studio::new();
    let (sine, splitter, out) = (studio.add("noot.sine"), studio.add("noot.splitter"), studio.main_out());
    studio.run(Action::AddLink { from: sine, to: splitter });
    studio.run(Action::AddLinkFrom { from: splitter, output: 1, to: out, input: 0 });
    let link = studio.app.doc().links.last().unwrap();
    assert_eq!((link.from, link.from_port, link.to), (splitter, 1, out));
    assert_eq!(studio.app.status, "Link the out 2 output of Splitter to Main out");

    // The sine is heard through the second output, at the level of that output.
    studio.run(Action::Select(Selected::Module(sine)));
    studio.settle();
    studio.live.key(0, true);
    assert!(peak(&studio.sound(4800)) > 0.05);
    const LEVEL_2: usize = 1;
    studio.run(Action::SetParam { module: splitter, param: LEVEL_2, value: -60.0, done: true });
    studio.sound(RATE);
    assert_eq!(peak(&studio.sound(4800)), 0.0, "all the way down is silent");
}

#[test]
fn a_mixer_takes_a_sound_at_each_of_its_inputs() {
    let mut studio = Studio::new();
    let (sine, mixer) = (studio.add("noot.sine"), studio.add_wired("noot.mixer"));
    studio.run(Action::AddLinkTo { from: sine, to: mixer, input: 2 });
    assert_eq!(studio.app.status, "Link Sine to the in 3 input of Mixer");

    studio.run(Action::Select(Selected::Module(sine)));
    studio.settle();
    studio.live.key(0, true);
    let loud = peak(&studio.sound(4800));
    assert!(loud > 0.05);
    // The level of the third input turns it down, and that of the first does not.
    const LEVEL_1: usize = 0;
    const LEVEL_3: usize = 2;
    studio.run(Action::SetParam { module: mixer, param: LEVEL_1, value: -60.0, done: true });
    studio.sound(RATE);
    assert!((peak(&studio.sound(4800)) - loud).abs() < 0.001);
    studio.run(Action::SetParam { module: mixer, param: LEVEL_3, value: -20.0, done: true });
    studio.sound(RATE);
    assert!((peak(&studio.sound(4800)) - loud / 10.0).abs() < 0.001, "20 dB down is a tenth");
}

#[test]
fn a_link_that_would_make_a_loop_is_refused() {
    let mut studio = Studio::new();
    let (out, second) = (studio.main_out(), studio.add("noot.out"));
    studio.run(Action::AddLink { from: out, to: second });
    studio.run(Action::AddLink { from: second, to: out });
    assert_eq!(studio.app.doc().links.len(), 1);
    assert!(studio.app.status.starts_with("the links make a loop through"), "{}", studio.app.status);
    assert_eq!(
        studio.app.undo_label(),
        Some("Link Main out to Sound card out"),
        "the refused link is not in the history"
    );
}

#[test]
fn turning_a_knob_is_one_step_to_undo_however_far_it_was_dragged() {
    let mut studio = Studio::new();
    let synth = studio.add("noot.synth");
    let cutoff = |studio: &Studio| studio.app.doc().module(synth).unwrap().params[5];
    for (value, done) in [(1500.0, false), (900.0, false), (400.0, true)] {
        studio.run(Action::SetParam { module: synth, param: 5, value, done });
    }
    for (value, done) in [(300.0, false), (200.0, true)] {
        studio.run(Action::SetParam { module: synth, param: 5, value, done });
    }
    assert_eq!(cutoff(&studio), 200.0);
    studio.keys(&["Ctrl+Z"]);
    assert_eq!(cutoff(&studio), 400.0, "the second drag is taken back whole");
    studio.keys(&["Ctrl+Z"]);
    assert_eq!(cutoff(&studio), 2000.0, "and then the first");
    assert_eq!(studio.app.status, "Undid: Change Simple synth cutoff");
}

#[test]
fn a_setting_is_kept_inside_what_the_module_allows() {
    let mut studio = Studio::new();
    let synth = studio.add("noot.synth");
    let param = |studio: &Studio, p: usize| studio.app.doc().module(synth).unwrap().params[p];
    studio.run(Action::SetParam { module: synth, param: 5, value: 99_999.0, done: true });
    assert_eq!(param(&studio, 5), 20_000.0, "the cutoff stops at its top");
    studio.run(Action::SetParam { module: synth, param: 0, value: 1.4, done: true });
    assert_eq!(param(&studio, 0), 1.0, "a switch sits on one of its positions");
}

#[test]
fn a_knob_turns_evenly_through_a_range_of_frequencies() {
    let cutoff = Param::new("cutoff", "Hz", 20.0, 20_000.0, 2000.0).exponential();
    assert!((from_knob(&cutoff, 0.0) - 20.0).abs() < 0.01 && (from_knob(&cutoff, 1.0) - 20_000.0).abs() < 1.0);
    assert!(
        (from_knob(&cutoff, 1.0 / 3.0) - 200.0).abs() < 0.1,
        "a third of the way is a tenth of the range, three times"
    );
    assert!((to_knob(&cutoff, 2000.0) - 2.0 / 3.0).abs() < 1e-5);

    let mix = Param::new("mix", "", 0.0, 1.0, 0.5);
    assert_eq!((to_knob(&mix, 0.25), from_knob(&mix, 0.25)), (0.25, 0.25));
}

#[test]
fn values_are_shown_in_the_units_a_musician_reads() {
    let shown =
        |unit: &'static str, min: f32, max: f32, value: f32| show_value(&Param::new("x", unit, min, max, min), value);
    assert_eq!(shown("Hz", 20.0, 20_000.0, 320.4), "320 Hz");
    assert_eq!(shown("Hz", 20.0, 20_000.0, 2400.0), "2.40 kHz");
    assert_eq!(shown("Hz", 0.001, 20.0, 0.021), "0.021 Hz", "a slow rate is told to the thousandth of a Hz");
    assert_eq!(shown("Hz", 0.001, 20.0, 6.5), "6.50 Hz");
    assert_eq!(shown("Hz", 3.0, 9.0, 6.0), "6 Hz", "a rate that cannot be slow is told in whole Hz");
    let beats = |value: f32| shown("beats", 0.25, 256.0, value);
    assert_eq!([beats(0.25), beats(4.0), beats(96.0)], ["0.25 beats", "4.0 beats", "96 beats"]);
    assert_eq!(shown("dB", -60.0, 6.0, -4.5), "-4.5 dB");
    assert_eq!(shown("dB", -60.0, 6.0, -60.0), "-inf dB");
    assert_eq!(shown("ms", 1.0, 5000.0, 2.5), "2.5 ms");
    assert_eq!(shown("ms", 1.0, 5000.0, 1500.0), "1.50 s");
    assert_eq!(shown("", 0.0, 1.0, 0.32), "32 %");
    assert_eq!(shown("", 1.0, 16.0, 8.0), "8", "a count, such as how many steps, is not a share");
    assert_eq!(shown("note", 0.0, 127.0, 60.0), "C-4");
    assert_eq!(shown("semitones", -24.0, 24.0, 7.0), "+7 semitones");
    assert_eq!(shown("octaves", 0.2, 4.0, 1.5), "1.5 octaves", "no sign on what cannot go below nothing");
    assert_eq!(shown("to 1", 1.0, 20.0, 4.0), "4.0 to 1");
    const WAVES: [noot_module_api::Str; 2] = [noot_module_api::Str::new("Saw"), noot_module_api::Str::new("Square")];
    assert_eq!(show_value(&Param::switch("wave", &WAVES, 0), 1.0), "Square");
}

#[test]
fn mute_solo_and_bypass_have_keys_that_act_on_the_selected_module() {
    let mut studio = Studio::new();
    let synth = studio.add("noot.synth");
    let flags = |studio: &Studio| {
        let m = studio.app.doc().module(synth).unwrap();
        (m.mute, m.solo, m.bypass)
    };
    studio.keys(&["Alt+M"]);
    assert_eq!(flags(&studio), (true, false, false));
    studio.keys(&["Alt+M", "Alt+S", "Alt+B"]);
    assert_eq!(flags(&studio), (false, true, true));
    studio.run(Action::Toggle(synth, Flag::Solo));
    assert_eq!(flags(&studio), (false, false, true));
    assert_eq!(studio.app.status, "Solo Simple synth off");
}

#[test]
fn a_muted_module_is_silent_and_is_heard_again_when_the_mute_is_undone() {
    let mut studio = Studio::new();
    studio.add_wired("noot.sine");
    studio.settle();
    studio.live.key(0, true);
    assert!(peak(&studio.sound(4800)) > 0.05);
    studio.keys(&["Alt+M"]);
    studio.settle();
    assert_eq!(peak(&studio.sound(4800)), 0.0);
    studio.keys(&["Ctrl+Z"]);
    studio.settle();
    assert!(peak(&studio.sound(4800)) > 0.05);
}

#[test]
fn deleting_a_module_takes_its_links_and_patterns_with_it_and_undo_brings_all_back() {
    let mut studio = Studio::new();
    let synth = studio.add_wired("noot.synth");
    studio.run(Action::AddPattern(synth));
    let before = studio.app.doc().clone();

    studio.keys(&["Delete"]);
    let doc = studio.app.doc();
    assert_eq!((doc.modules.len(), doc.links.len(), doc.patterns.len()), (1, 0, 0));
    assert_eq!((studio.app.view.selected, studio.app.view.pattern), (Selected::Nothing, None));

    studio.keys(&["Ctrl+Z"]);
    assert_eq!(studio.app.doc(), &before);
}

#[test]
fn a_selected_link_can_be_turned_down_and_deleted() {
    let mut studio = Studio::new();
    let sine = studio.add("noot.sine");
    studio.run(Action::AddLink { from: sine, to: studio.main_out() });
    let Selected::Link(link) = studio.app.view.selected else { panic!("the new link is selected") };

    studio.run(Action::SetLinkVolume { id: link, volume: -12.0, done: true });
    assert_eq!(studio.app.doc().link(link).unwrap().volume, -12.0);
    studio.run(Action::SetLinkVolume { id: link, volume: -200.0, done: true });
    assert_eq!(studio.app.doc().link(link).unwrap().volume, -60.0, "which is silence");

    studio.keys(&["Delete"]);
    assert!(studio.app.doc().links.is_empty());
}

#[test]
fn every_edit_can_be_undone_back_to_the_empty_project_and_redone() {
    let mut studio = Studio::new();
    let empty = studio.app.doc().clone();
    let synth = studio.add("noot.synth");
    studio.run(Action::MoveModule { id: synth, pos: [100.0, 50.0], done: true });
    studio.run(Action::RenameModule { id: synth, name: "Bass".into() });
    studio.run(Action::RecolourModule { id: synth, colour: 0x112233 });
    studio.run(Action::SetParam { module: synth, param: 5, value: 500.0, done: true });
    studio.run(Action::ToggleSmall { module: synth, param: 0 });
    studio.run(Action::Toggle(synth, Flag::Mute));
    studio.run(Action::AddLink { from: synth, to: studio.main_out() });
    studio.run(Action::SetTempo { tempo: 140.0, done: true });
    studio.run(Action::SetSamplesBeside(true));
    studio.run(Action::AddPattern(synth));
    studio.run(Action::ShowTab(Tab::Pattern));
    studio.run(Action::EnterNote(0));
    studio.run(Action::SetRows(32));
    studio.run(Action::SetTracks(2));
    let full = studio.app.doc().clone();
    assert_eq!(full.module(synth).unwrap().name, "Bass");

    let mut steps = 0;
    while studio.app.undo_label().is_some() {
        studio.keys(&["Ctrl+Z"]);
        steps += 1;
    }
    assert_eq!(steps, 14, "one step for each edit");
    // Ids are never used twice, so the count of them is not wound back.
    assert_eq!(noot_doc::Document { next_id: empty.next_id, ..studio.app.doc().clone() }, empty);
    assert_eq!(studio.app.status, "Undid: Add Simple synth");

    for _ in 0..steps {
        studio.keys(&["Ctrl+Shift+Z"]);
    }
    assert_eq!(studio.app.doc(), &full);
    studio.keys(&["Ctrl+Shift+Z"]);
    assert_eq!(studio.app.status, "Nothing to redo");
}

#[test]
fn modules_and_links_come_and_go_while_the_music_plays_without_a_click() {
    let mut studio = Studio::new();
    let sine = studio.add_wired("noot.sine");
    studio.settle();
    studio.live.key(9, true);
    studio.sound(RATE / 10);
    // A sine of 440 Hz at half level moves by at most this much from one frame to the next.
    let smooth = 0.5 * std::f32::consts::TAU * 440.0 / RATE as f32 * 1.05;

    let second = studio.add_wired("noot.synth");
    assert!(biggest_step(&studio.sound(4800)) <= smooth, "adding a module");
    studio.run(Action::Select(Selected::Module(second)));
    studio.keys(&["Delete"]);
    assert!(biggest_step(&studio.sound(4800)) <= smooth, "taking it away again");

    studio.run(Action::Select(Selected::Module(sine)));
    studio.keys(&["Delete"]);
    let fading = studio.sound(4800);
    assert!(biggest_step(&fading) <= smooth, "taking away the module that is sounding");
    assert_eq!(peak(&fading[2400..]), 0.0);
}

#[test]
fn the_keys_a_command_has_are_its_own_wherever_it_works() {
    use noot_app::{COMMANDS, Context};
    // One key is taken from a command that works anywhere, on purpose: in the sample editor
    // Space plays the sample, and not the song.
    let on_purpose = [("play.toggle", "sample.play")];
    for (i, a) in COMMANDS.iter().enumerate() {
        for b in &COMMANDS[i + 1..] {
            assert!(a.id != b.id, "{} is listed twice", a.id);
            let together = a.context == b.context || a.context == Context::Anywhere || b.context == Context::Anywhere;
            let together = together && !on_purpose.contains(&(a.id, b.id));
            // A command may have no key at all: it is found by the command search.
            assert!(!(together && a.key == b.key && !a.key.is_empty()), "{} and {} both have {}", a.id, b.id, a.key);
        }
    }
}

#[test]
fn the_list_of_modules_opens_at_its_favourites_and_its_pages_go_round() {
    let mut studio = Studio::new();
    assert!(studio.app.key("Shift+Tab"));
    assert!(studio.app.view.adding);
    assert_eq!(ADD_PAGES[studio.app.view.add_page], "Favourites", "it opens at the favourites with either key");

    let mut turn = |key: &str, times: usize| -> Vec<&str> {
        let page = |_| {
            studio.app.key(key);
            ADD_PAGES[studio.app.view.add_page]
        };
        (0..times).map(page).collect()
    };
    assert_eq!(turn("Tab", 7), ["Inputs", "Effects", "Modulators", "Visualizers", "Plugins", "Favourites", "Inputs"]);
    assert_eq!(turn("Shift+Tab", 3), ["Favourites", "Plugins", "Visualizers"]);

    studio.app.run(Action::ShowAdd(false));
    assert!(!studio.app.view.adding);
    studio.app.run(Action::ShowAdd(true));
    assert_eq!(ADD_PAGES[studio.app.view.add_page], "Favourites", "and not at the page it was shut on");
}

#[test]
fn the_commands_on_offer_depend_on_where_the_user_is() {
    let mut studio = Studio::new();
    let named = |studio: &Studio, key: &str| studio.app.commands().find(|c| c.key == key).map(|c| c.name);
    assert_eq!(named(&studio, "Tab"), Some("Add module"));
    assert_eq!(named(&studio, "Ctrl+Z"), Some("Undo"));
    assert_eq!(named(&studio, "1"), None);

    studio.keys(&["F3"]);
    assert_eq!(studio.app.view.tab, Tab::Pattern);
    assert_eq!(named(&studio, "Tab"), Some("Next track"));
    assert_eq!(named(&studio, "1"), Some("Note off"));
    assert!(!studio.app.key("K"), "a key with no command here does nothing");
}

// ---- Time settings held in beats

const DELAY_TIME: usize = 0;
const DELAY_FEEDBACK: usize = 1;

#[test]
fn a_time_setting_is_held_in_beats_at_the_length_nearest_to_what_it_was() {
    let mut studio = Studio::new();
    let delay = studio.add("noot.delay");
    let held = |studio: &Studio| studio.app.doc().module(delay).unwrap().beats.get(&DELAY_TIME).copied();
    assert_eq!(studio.app.doc().module(delay).unwrap().params[DELAY_TIME], 375.0);
    assert_eq!(held(&studio), None, "a new delay keeps its time in milliseconds");

    studio.run(Action::HoldInBeats { module: delay, param: DELAY_TIME, on: true });
    assert_eq!(held(&studio), Some(0.75), "375 ms is three quarters of a beat at 120 beats a minute");
    assert_eq!(studio.app.undo_label(), Some("Hold Delay time in beats"));

    studio.run(Action::HoldInBeats { module: delay, param: DELAY_TIME, on: false });
    studio.run(Action::SetParam { module: delay, param: DELAY_TIME, value: 130.0, done: true });
    studio.run(Action::HoldInBeats { module: delay, param: DELAY_TIME, on: true });
    assert_eq!(held(&studio), Some(0.25), "130 ms is nearest to a quarter of a beat, which is 125 ms");
}

#[test]
fn a_setting_held_in_beats_is_given_one_of_the_lengths_a_beat_divides_into() {
    let mut studio = Studio::new();
    let delay = studio.add("noot.delay");
    let held = |studio: &Studio| studio.app.doc().module(delay).unwrap().beats.get(&DELAY_TIME).copied();
    studio.run(Action::SetBeats { module: delay, param: DELAY_TIME, beats: 2.0, done: true });
    assert_eq!(held(&studio), None, "it is not held in beats yet, so there is nothing to set");

    studio.run(Action::HoldInBeats { module: delay, param: DELAY_TIME, on: true });
    for (beats, done) in [(1.0, false), (1.4, false), (2.2, true)] {
        studio.run(Action::SetBeats { module: delay, param: DELAY_TIME, beats, done });
    }
    assert_eq!(held(&studio), Some(2.0), "the nearest length to 2.2 beats");
    studio.keys(&["Ctrl+Z"]);
    assert_eq!(held(&studio), Some(0.75), "the whole turn of the knob is one step");
    assert_eq!(studio.app.status, "Undid: Change Delay time");
}

#[test]
fn a_setting_goes_back_to_milliseconds_at_the_length_it_had_in_beats() {
    let mut studio = Studio::new();
    let delay = studio.add("noot.delay");
    studio.run(Action::HoldInBeats { module: delay, param: DELAY_TIME, on: true });
    studio.run(Action::SetBeats { module: delay, param: DELAY_TIME, beats: 1.5, done: true });
    studio.run(Action::HoldInBeats { module: delay, param: DELAY_TIME, on: false });
    let module = studio.app.doc().module(delay).unwrap();
    assert_eq!(module.params[DELAY_TIME], 750.0, "a beat and a half at 120 beats a minute");
    assert!(module.beats.is_empty());
}

#[test]
fn only_a_length_of_time_can_be_held_in_beats() {
    let mut studio = Studio::new();
    let delay = studio.add("noot.delay");
    studio.run(Action::HoldInBeats { module: delay, param: DELAY_FEEDBACK, on: true });
    assert!(studio.app.doc().module(delay).unwrap().beats.is_empty());
    assert_eq!(studio.app.status, "feedback is not a length of time, so it cannot be held in beats");
}

#[test]
fn an_echo_held_in_beats_is_heard_a_beat_after_the_sound_at_any_tempo() {
    let mut studio = Studio::new();
    let (synth, delay) = (studio.add("noot.synth"), studio.add_wired("noot.delay"));
    studio.run(Action::AddLink { from: synth, to: delay });
    for (param, value) in [(DELAY_FEEDBACK, 0.0), (4, 1.0)] {
        studio.run(Action::SetParam { module: delay, param, value, done: true });
    }
    studio.run(Action::HoldInBeats { module: delay, param: DELAY_TIME, on: true });
    studio.run(Action::SetBeats { module: delay, param: DELAY_TIME, beats: 1.0, done: true });
    studio.run(Action::SetTempo { tempo: 100.0, done: true });
    studio.settle();

    // A note on the synth, heard only as its echo.
    studio.run(Action::Select(Selected::Module(synth)));
    studio.live.key(0, true);
    let sound = studio.sound(48_000);
    let first = sound.iter().position(|x| x.abs() > 0.001).unwrap();
    assert!(first.abs_diff(28_800) < 600, "a beat at 100 beats a minute is 600 ms: it started at frame {first}");
}

// ---- What the parts of a full view show

#[test]
fn the_meter_of_a_compressor_reads_how_far_the_sound_is_turned_down_and_falls_back_slowly() {
    use noot_modules::compressor::THRESHOLD;
    let mut studio = Studio::new();
    let (synth, compressor) = (studio.add("noot.synth"), studio.add_wired("noot.compressor"));
    studio.run(Action::AddLink { from: synth, to: compressor });
    studio.run(Action::SetParam { module: compressor, param: THRESHOLD, value: -40.0, done: true });
    studio.run(Action::Select(Selected::Module(synth)));
    studio.settle();
    assert_eq!(studio.app.reading(compressor, 0), 0.0, "nothing is played, so nothing is turned down");

    studio.live.key(0, true);
    studio.sound(RATE / 2);
    studio.sound(RATE / 2);
    let loud = studio.app.reading(compressor, 0);
    assert!(loud > 3.0, "the note is turned down by {loud} dB");

    // The note is let go and dies away. The meter is read once for each frame of the screen.
    studio.live.key(0, false);
    (0..3).for_each(|_| drop(studio.sound(RATE)));
    let just_after = studio.app.reading(compressor, 0);
    assert!(just_after > 0.0 && just_after < loud, "{just_after} dB, on its way back from {loud} dB");
    (0..60).for_each(|_| drop(studio.sound(480)));
    assert!(studio.app.reading(compressor, 0) < 0.01);
}

#[test]
fn what_a_modulator_puts_out_is_kept_for_its_wave_to_be_drawn() {
    use noot_modules::lfo::{CYCLE, SHAPE, SINE, SQUARE};
    let mut studio = Studio::new();
    let lfo = studio.add("noot.lfo");
    assert!(studio.app.wave(lfo).is_empty(), "it has not run yet");

    // A square that turns two and a half times in each frame of the screen: all there is to
    // say of a frame is that it went from the bottom to the top.
    studio.run(Action::SetParam { module: lfo, param: SHAPE, value: SQUARE as f32, done: true });
    studio.run(Action::SetParam { module: lfo, param: CYCLE, value: 10.0, done: true });
    studio.settle();
    let kept = studio.app.wave(lfo).len();
    (0..10).for_each(|_| drop(studio.sound(RATE / 40)));
    let wave = studio.app.wave(lfo);
    assert_eq!(wave.len(), kept + 10, "the lowest and the highest it was in each frame of the screen");
    assert!(wave[kept..].iter().all(|swing| *swing == [-1.0, 1.0]), "{:?}", &wave[kept..]);

    // A sine that takes ten seconds to turn hardly moves in a frame.
    studio.run(Action::SetParam { module: lfo, param: SHAPE, value: SINE as f32, done: true });
    studio.run(Action::SetParam { module: lfo, param: CYCLE, value: 10_000.0, done: true });
    (0..10).for_each(|_| drop(studio.sound(RATE / 40)));
    let [low, high] = *studio.app.wave(lfo).last().unwrap();
    assert!(low <= high && high - low < 0.02, "from {low} to {high}");

    (0..300).for_each(|_| drop(studio.sound(64)));
    assert_eq!(studio.app.wave(lfo).len(), noot_app::WAVE_KEPT, "the last four seconds, and no more");
    let synth = studio.add("noot.synth");
    studio.settle();
    assert!(studio.app.wave(synth).is_empty(), "the full view of a synth draws no wave");
}

#[test]
fn a_new_lfo_has_two_knobs_on_its_box_which_leaves_room_for_its_wave() {
    let mut studio = Studio::new();
    let lfo = studio.add("noot.lfo");
    let knobs = studio.app.descriptor("noot.lfo").unwrap().params.as_slice();
    let on_the_box: Vec<&str> =
        studio.app.doc().module(lfo).unwrap().small.iter().map(|p| knobs[*p].name.as_str()).collect();
    assert_eq!(on_the_box, ["cycle", "depth"]);
}

#[test]
fn two_settings_set_at_once_are_one_step_to_undo() {
    // The corner of a drawn envelope where the decay ends is a time and a level.
    use noot_modules::synth::{DECAY, SUSTAIN};
    let mut studio = Studio::new();
    let synth = studio.add("noot.synth");
    let before = studio.app.doc().module(synth).unwrap().params.clone();
    let corner = |decay: f32, sustain: f32, done: bool| Action::SetParams {
        module: synth,
        sets: [(DECAY, decay), (SUSTAIN, sustain)],
        done,
    };
    studio.run(corner(300.0, 0.5, false));
    studio.run(corner(450.0, 7.0, true));
    let after = studio.app.doc().module(synth).unwrap().params.clone();
    assert_eq!((after[DECAY], after[SUSTAIN]), (450.0, 1.0), "the level is no higher than it goes");
    assert_eq!(studio.app.undo_label(), Some("Change Simple synth decay and sustain"));

    studio.run(Action::Undo);
    assert_eq!(studio.app.doc().module(synth).unwrap().params, before, "the whole drag is one step");
}

#[test]
fn several_processor_cores_make_the_same_sound_as_one() {
    let sound = |cores: usize| {
        let mut studio = Studio::new();
        let audio = studio.app.settings().audio.clone();
        studio.run(Action::SetAudio(AudioSettings { cores, ..audio }));
        for _ in 0..8 {
            let synth = studio.add_wired("noot.synth");
            studio.run(Action::AddPattern(synth));
            studio.run(Action::EnterNote(0));
        }
        studio.settle();
        studio.run(Action::Play);
        studio.sound(RATE)
    };
    let one = sound(1);
    assert!(peak(&one) > 0.01);
    assert!(sound(4) == one);
}
