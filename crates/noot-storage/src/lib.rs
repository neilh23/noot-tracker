//! The project file: one SQLite database, with the document in it as JSON text.
//! The `meta` table has the same shape in every format, so any version can say what a file needs.

pub mod midi_file;
pub mod sf2;
pub mod tracker;
pub mod utau;
pub mod zip;

use noot_core::Sample;
use rusqlite::{Connection, OpenFlags};
use serde_json::{Map, Value};
use std::fmt;
use std::path::{Component, Path, PathBuf};

/// The save format this version writes. It goes up only when older versions could not read the result.
pub const FORMAT: u32 = 49;
/// The oldest NootTracker that reads `FORMAT`.
const NEEDS: &str = "0.0.8";
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// `UPGRADES[n]` turns a format n document into a format n + 1 document.
const UPGRADES: [fn(&mut Value); FORMAT as usize] = [
    tempo_was_called_bpm,
    a_project_gained_its_parts,
    the_history_joined_the_file,
    a_project_gained_its_song,
    a_time_can_be_held_in_beats,
    a_link_does_more_than_set_a_volume,
    a_module_has_a_fader,
    a_cell_has_more_columns,
    a_sample_has_a_loop,
    a_setting_can_be_moved,
    a_pattern_has_lines,
    a_project_has_controllers,
    a_view_has_scenes,
    a_view_has_recorded_moves,
    midi_controls_are_learned,
    a_song_has_a_chord_track,
    chord_progressions_are_kept,
    patterns_follow_chords,
    patterns_have_variations,
    cells_have_a_chance_and_a_condition,
    modules_have_groups,
    samples_have_slices,
    samples_know_what_they_were,
    the_random_modulator_became_a_shape,
    the_reverb_has_types,
    a_group_is_one_box_unless_selected,
    a_sample_can_be_an_instrument,
    a_group_can_play_its_sources_together,
    a_module_can_sing_words,
    a_slot_can_be_sung_a_syllable_for_each_note,
    the_drum_synth_has_more_drums,
    a_synth_can_play_a_table_of_wave_shapes,
    a_module_can_play_a_long_file_from_the_disk,
    a_pattern_can_be_fitted_to_other_beats_of_the_song,
    there_are_more_modulators_and_a_chord_generator,
    a_module_can_play_the_part_of_another,
    a_looper_keeps_its_takes,
    a_clip_keeps_to_the_tempo,
    a_group_has_a_fader_and_a_track_one_player,
    two_modules_have_other_names,
    a_plugin_keeps_a_state,
    a_singer_takes_breaths,
    a_row_has_more_than_one_effect,
    a_group_has_an_output,
    the_output_of_a_group_is_a_connector,
    the_timpani_are_a_type_of_tuned_percussion,
    letters_move_settings_and_a_volume_goes_to_ff,
    a_module_keeps_slots_of_saved_settings,
    the_beat_slicer_has_slots,
];

fn tempo_was_called_bpm(document: &mut Value) {
    if let Some(bpm) = document.as_object_mut().and_then(|o| o.remove("bpm")) {
        document["tempo"] = bpm;
    }
}

/// Format 1 held a tempo and nothing else. Format 2 is the first with modules, links and patterns.
fn a_project_gained_its_parts(document: &mut Value) {
    let Some(project) = document.as_object_mut() else { return };
    let parts = [("name", "Untitled".into()), ("modules", Value::Array(Vec::new())), ("next_id", 1.into())];
    for (part, empty) in parts {
        project.entry(part).or_insert(empty);
    }
    for list in ["links", "patterns"] {
        project.entry(list).or_insert(Value::Array(Vec::new()));
    }
}

/// Format 3 keeps the history in a table of its own. The document did not change.
fn the_history_joined_the_file(_: &mut Value) {}

/// Format 4 is the first with a song: lanes of blocks, a loop, markers, a time signature and
/// changes of tempo and time signature. A project from before has a song with nothing in it,
/// which is what the document reads when these are not there.
fn a_project_gained_its_song(_: &mut Value) {}

/// Format 5 is the first where a module's time settings can be held in beats. In a project
/// from before, none is.
fn a_time_can_be_held_in_beats(_: &mut Value) {}

/// Format 6 is the first where a link has a pan, a mute, a gate and a limiter or compressor.
/// In a project from before, a link is in the middle, is heard, and has neither of the two.
fn a_link_does_more_than_set_a_volume(_: &mut Value) {}

/// Format 7 is the first where a module has a volume and a pan of its own, for the mixer
/// view. In a project from before, every module is at 0 dB and in the middle.
fn a_module_has_a_fader(_: &mut Value) {}

/// Format 8 is the first where a cell has a pan, a delay and a fine tune, and where a pattern
/// and the song have a swing. In a project from before, no cell has any of the three, and
/// everything is in straight time.
fn a_cell_has_more_columns(_: &mut Value) {}

/// Format 9 is the first where the sample in a slot can have loop points. In a project from
/// before, a sample that is looped goes round from its start to its end.
fn a_sample_has_a_loop(_: &mut Value) {}

/// Format 10 is the first where a link can go from an output to a setting and move it, and
/// where a pattern has columns that set a setting row by row. In a project from before,
/// nothing moves a setting but its knob.
fn a_setting_can_be_moved(_: &mut Value) {}

/// Format 11 is the first where a pattern has lines drawn in it, that the settings of its
/// module follow while it plays. In a project from before, no pattern has a line.
fn a_pattern_has_lines(_: &mut Value) {}

/// Format 12 is the first where settings are tagged for the controller editor, and where a
/// project has views of controllers. A project from before has no tags and no views.
fn a_project_has_controllers(_: &mut Value) {}

/// Format 13 is the first where a view of the controller editor has scenes: buttons that
/// take its controllers back to where they stood. A project from before has none.
fn a_view_has_scenes(_: &mut Value) {}

/// Format 14 is the first where a view of the controller editor has a lane in the song, with
/// the patterns of moves recorded on it: a lane and a pattern can belong to a view, and a
/// parameter column to a controller. A project from before has none.
fn a_view_has_recorded_moves(_: &mut Value) {}

/// Format 15 added the controls of MIDI hardware that were learned. A project from before
/// has none.
fn midi_controls_are_learned(_: &mut Value) {}

/// Format 16 is the first where the song has a key, a chord track and changes of key. A
/// project from before has no key and no chords.
fn a_song_has_a_chord_track(_: &mut Value) {}

/// Format 17 is the first where chord progressions are kept with the project. A project from
/// before has none.
fn chord_progressions_are_kept(_: &mut Value) {}

/// Format 18 is the first where a pattern says how it follows the chords of the song, and a
/// note may be pinned. A pattern from before follows no chords and has no pinned notes.
fn patterns_follow_chords(_: &mut Value) {}

/// Format 19 is the first where a pattern may be a variation of another, saved with only what
/// it has of its own, and a block may play variations in turn. A project from before has
/// neither.
fn patterns_have_variations(_: &mut Value) {}

/// Format 20 is the first where a cell may have a chance and a condition. A cell from before
/// has neither: it always plays.
fn cells_have_a_chance_and_a_condition(_: &mut Value) {}

/// Format 21 is the first with groups of modules. A project from before has none: every
/// module is on the floor of the module editor and has a lane of its own.
fn modules_have_groups(_: &mut Value) {}

/// Format 22 is the first in which a sample can be cut into slices. A sample from before
/// has no slice markers: it is all one slice.
fn samples_have_slices(_: &mut Value) {}

/// Format 23 is the first in which an edited sample knows the sound it was loaded as, so
/// that it can be put back. A sample from before does not: it is taken to be as it was loaded.
fn samples_know_what_they_were(_: &mut Value) {}

/// Format 24 is the first with no Random modulator: it is the random shape of the LFO, which
/// gained a width and a smooth setting, and whose cycle can be as short as that of the Random
/// modulator was. A Random modulator from before becomes an LFO that is set the same, and
/// whatever named its settings by their numbers names the settings of the LFO. The same is
/// done to a saved group from before.
pub fn the_random_modulator_became_a_shape(document: &mut Value) {
    let mut modulators = Modulators::default();
    modulators.find(document);
    modulators.bring_up_to_date(document);
}

/// Format 25 is the first in which the reverb has types of space, with a size, a low cut, a
/// movement and a character. A reverb from before had five settings. It becomes a hall of
/// the usual size with no low cut, no movement and no first reflections, which is the sound
/// it had. The same is done to a saved group from before.
pub fn the_reverb_has_types(document: &mut Value) {
    const HALL: f64 = 2.0;
    // Decay, damp, pre-delay, width and mix, as a reverb that was never touched had them.
    const WERE: [f64; 5] = [1800.0, 0.4, 10.0, 1.0, 0.25];
    match document {
        Value::Array(items) => items.iter_mut().for_each(the_reverb_has_types),
        Value::Object(object) => {
            if object.get("kind").and_then(Value::as_str) == Some("noot.reverb")
                && let Some(Value::Array(params)) = object.get_mut("params")
                && params.len() <= WERE.len()
            {
                params.extend(WERE[params.len()..].iter().map(|was| Value::from(*was)));
                // The type, the size, the low cut, the movement and the character.
                params.extend([HALL, 0.5, 20.0, 0.0, 0.0].map(Value::from));
            }
            object.values_mut().for_each(the_reverb_has_types);
        }
        _ => {}
    }
}

/// Format 26 is the first in which a group is one box in the module editor unless it, or
/// something in it, is selected. A group says whether it is kept open (`kept_open`), where
/// before it said whether it was open (`open`). What a group from before said is not read:
/// it is not kept open. So there is nothing to change in a document from before.
fn a_group_is_one_box_unless_selected(_: &mut Value) {}

/// Format 27 is the first with the SF2 player. The sample in its slot is an instrument out
/// of a SoundFont file: many sounds in a row, with zones that say which keys play each
/// (`zones`), and the file it came out of (`file`). A sample from before has neither, and
/// is read as it is. So there is nothing to change in a document from before.
fn a_sample_can_be_an_instrument(_: &mut Value) {}

/// Format 28 is the first in which a group can play its sources all together (`together`):
/// the patterns of its first source play every source in it. A group from before does not
/// say, and plays each source by its own patterns, as it did. So there is nothing to change
/// in a document from before.
fn a_group_can_play_its_sources_together(_: &mut Value) {}

/// Format 29 is the first in which a module can sing: it has the lines of words in its text
/// slots (`text`) and the slot each track sings (`sings`), and the project has the words
/// that were put right (`said`). A project from before has no module that sings, so there
/// is nothing to change in it.
fn a_module_can_sing_words(_: &mut Value) {}

/// Format 30 is the first in which a text slot can be sung one syllable for each note
/// (`by_note`). A slot of a project from before is sung as a line, which is what a slot
/// that is not listed there is.
fn a_slot_can_be_sung_a_syllable_for_each_note(_: &mut Value) {}

/// Format 32 is the first with the wavetable synth. Nothing of a project from before changes.
fn a_synth_can_play_a_table_of_wave_shapes(_: &mut Value) {}

/// Format 33 is the first with the long file player, whose slot names a file that stays on
/// the disk: the project keeps its path and not its sound. Nothing of a project from before
/// changes.
fn a_module_can_play_a_long_file_from_the_disk(_: &mut Value) {}

/// Format 34 is the first in which a pattern can be fitted to other beats of the song
/// (`fit`), and a block can start its pattern again on the bar (`restart`). A pattern of a
/// project from before is not fitted, and a block goes round at the length of its pattern.
fn a_pattern_can_be_fitted_to_other_beats_of_the_song(_: &mut Value) {}

/// Format 35 is the first with the envelope, the step sequencer, the drawn curve, MIDI CC,
/// maths, note to value and the chord generator, and the first in which a follower can read
/// more than peaks. A follower of a project from before has no values for its new settings:
/// it is given the usual ones, with which it does what it did.
fn there_are_more_modulators_and_a_chord_generator(_: &mut Value) {}

/// The modules that made sound of their own, or sent notes out to the hardware, before format 36.
const SOURCES: [&str; 17] = [
    "noot.acid",
    "noot.bars",
    "noot.chip",
    "noot.drums",
    "noot.file",
    "noot.fm",
    "noot.midi_out",
    "noot.noise",
    "noot.organ",
    "noot.plucked",
    "noot.sampler",
    "noot.sf2",
    "noot.sine",
    "noot.slicer",
    "noot.synth",
    "noot.vocal",
    "noot.wavetable",
];

/// Format 37 is the first with loopers, and a module keeps the loops that were recorded into
/// its slots (`takes`). No project from before has any.
fn a_looper_keeps_its_takes(_: &mut Value) {}

/// Format 38 is the first with the clip player and the granular synth, and the first in which
/// a module can be frozen (`frozen`). Nothing of a project from before changes.
fn a_clip_keeps_to_the_tempo(_: &mut Value) {}

/// Format 39 is the first where a group has a volume, a pan, a mute, a solo and a bypass of its
/// own, where one module of a part can play a track alone, and where the compressor of a link has
/// a makeup gain. In a project from before, a group does nothing to its sound, every track is
/// played by all, and nothing is made up. The pan of a module and the pan of a link it goes out
/// by are added now: where both were set, the project sounds a little different. It is also the
/// first with AutoNoot, whose module keeps what was done to the notes of its recording by hand.
fn a_group_has_a_fader_and_a_track_one_player(_: &mut Value) {}

/// Before format 40 the kind of module that is called AutoNoot now was called VocalNoot, and
/// the one that is called VocalNoot now was called Vocal synth. A module that still has the name
/// it was added with is given the new one. The same is done to a saved group from before.
pub fn two_modules_have_other_names(document: &mut Value) {
    match document {
        Value::Array(items) => items.iter_mut().for_each(two_modules_have_other_names),
        Value::Object(object) => {
            let names = match object.get("kind").and_then(Value::as_str) {
                Some("noot.vocalnoot") => Some(("VocalNoot", "AutoNoot")),
                Some("noot.vocal") => Some(("Vocal synth", "VocalNoot")),
                _ => None,
            };
            if let Some((was, is)) = names
                && let Some(name) = object.get("name").and_then(Value::as_str)
                && let Some(number) = name.strip_prefix(was)
                && (number.is_empty() || number.strip_prefix(' ').is_some_and(|n| n.parse::<u32>().is_ok()))
            {
                let name = format!("{is}{number}");
                object.insert("name".into(), name.into());
            }
            object.values_mut().for_each(two_modules_have_other_names);
        }
        _ => {}
    }
}

/// Format 41 can hold what a plugin keeps beside its settings. An older project has no plugins.
fn a_plugin_keeps_a_state(_: &mut Value) {}

/// Format 42 is the first in which the singer of a VocalNoot takes breaths, as loud as a new
/// setting says: at a comma in a line, and where a pattern has the effect for it. Before, a
/// comma was a silent step. A VocalNoot from before has its breaths at nothing, so that it
/// sings as it did. The same is done to a saved group from before.
pub fn a_singer_takes_breaths(document: &mut Value) {
    // The twenty-four settings as a VocalNoot that was never touched had them.
    const WERE: [f64; 24] = [
        0.0, 60.0, 60.0, 125.0, 0.5, 0.5, 0.1, 0.0, 0.3, 5.5, 0.3, 60.0, 0.5, 0.5, 0.5, 0.0, 0.0, 8.0, 80.0, 300.0,
        0.8, 4.0, -6.0, 0.0,
    ];
    match document {
        Value::Array(items) => items.iter_mut().for_each(a_singer_takes_breaths),
        Value::Object(object) => {
            if object.get("kind").and_then(Value::as_str) == Some("noot.vocal")
                && let Some(Value::Array(params)) = object.get_mut("params")
                && params.len() <= WERE.len()
            {
                params.extend(WERE[params.len()..].iter().map(|was| Value::from(*was)));
                params.push(Value::from(0.0));
            }
            object.values_mut().for_each(a_singer_takes_breaths);
        }
        _ => {}
    }
}

/// Format 43 can hold more than one effect in a row of a track, how many effect columns a
/// pattern has, and the sample slot that a module records into. An older project has one
/// effect in a row and no module that records into a slot, and is as it was.
fn a_row_has_more_than_one_effect(_: &mut Value) {}

/// In format 44 every group has an output of its own (a module of the kind `noot.group-out`),
/// and no sound link leaves a group but from that. Nothing is done to an older project here:
/// the program puts it right when it opens it, in a step that can be undone, because that
/// takes the rules of the links.
fn a_group_has_an_output(_: &mut Value) {}

/// Format 45 can hold automation tracks: a line across the whole song for one setting. An
/// older project has none. In format 45 the output of a group is a connector on the frame of
/// the group, with no buttons. An output that was muted or soloed gives that to its group,
/// so that the project sounds as it did. An output that was bypassed let its sound through,
/// and does that still.
fn the_output_of_a_group_is_a_connector(document: &mut Value) {
    let Some(project) = document.as_object_mut() else { return };
    let mut switched: Vec<(u64, &str)> = Vec::new();
    for module in project.get_mut("modules").and_then(Value::as_array_mut).into_iter().flatten() {
        let Some(module) = module.as_object_mut().filter(|m| m.get("kind") == Some(&"noot.group-out".into())) else {
            continue;
        };
        for switch in ["mute", "solo", "bypass"] {
            let on = module.insert(switch.into(), false.into()) == Some(true.into());
            if let Some(group) = number(module, "group").filter(|_| on && switch != "bypass") {
                switched.push((group, switch));
            }
        }
    }
    for group in project.get_mut("groups").and_then(Value::as_array_mut).into_iter().flatten() {
        let Some(group) = group.as_object_mut() else { continue };
        let id = number(group, "id");
        for (_, switch) in switched.iter().filter(|(of, _)| Some(*of) == id) {
            group.insert((*switch).into(), true.into());
        }
    }
}

/// Format 36 is the first in which a group can have patterns, and in which a module says
/// whose patterns it plays (`plays`). Before, a group could say that the patterns of its first
/// source play every source in it (`together`). In such a group each other source plays the
/// part of the first now, and the group has one lane, as it had. The same is done to a saved
/// group from before.
pub fn a_module_can_play_the_part_of_another(document: &mut Value) {
    let Some(project) = document.as_object_mut() else { return };
    let groups = project.get("groups").and_then(Value::as_array).cloned().unwrap_or_default();
    let group = |id: u64| groups.iter().filter_map(Value::as_object).find(|group| number(group, "id") == Some(id));
    // The outermost group around a module that plays its sources all together.
    let together = |mut at: Option<u64>| {
        let mut found = None;
        for _ in &groups {
            let Some(around) = at.and_then(group) else { break };
            if around.get("together").and_then(Value::as_bool) == Some(true) {
                found = at;
            }
            at = number(around, "parent");
        }
        found
    };
    let mut firsts: Vec<(u64, u64)> = Vec::new();
    for module in project.get_mut("modules").and_then(Value::as_array_mut).into_iter().flatten() {
        let Some(module) = module.as_object_mut() else { continue };
        let source = module.get("kind").and_then(Value::as_str).is_some_and(|kind| SOURCES.contains(&kind));
        let (Some(id), Some(of)) = (number(module, "id"), together(number(module, "group"))) else { continue };
        match firsts.iter().find(|(group, _)| *group == of) {
            _ if !source => {}
            Some((_, first)) => drop(module.insert("plays".into(), serde_json::json!({ "Part": first }))),
            None => firsts.push((of, id)),
        }
    }
    for group in project.get_mut("groups").and_then(Value::as_array_mut).into_iter().flatten() {
        if let Some(group) = group.as_object_mut()
            && group.remove("together") == Some(Value::Bool(true))
        {
            group.insert("split".into(), false.into());
        }
    }
}

/// Has the modules in a step of the history play the parts that they play in the project, so
/// that taking back the turn of a knob does not change who plays what.
fn plays_as_in_the_project(step: &mut Value, project: &Value) {
    match step {
        Value::Array(items) => items.iter_mut().for_each(|item| plays_as_in_the_project(item, project)),
        Value::Object(object) => {
            let id = object.get("kind").and(number(object, "id"));
            let mut modules = project.get("modules").and_then(Value::as_array).into_iter().flatten();
            let now = modules.find(|module| id.is_some() && module["id"].as_u64() == id);
            if let Some(plays) = now.and_then(|module| module.get("plays")) {
                object.insert("plays".into(), plays.clone());
            }
            object.values_mut().for_each(|inner| plays_as_in_the_project(inner, project));
        }
        _ => {}
    }
}

/// Format 31 is the first with the organ, the chip synth and the noise source, and the first
/// in which the drum synth has ten drums: a clap, three toms, a rimshot and a cowbell joined
/// the kick, the snare and the two hats, each on a note of its own. Before, a note between
/// two of the four drums played the drum below it. A drum synth from before had thirteen
/// settings. It becomes a kit of four drums, which plays every note as it did. The same is
/// done to a saved group from before.
pub fn the_drum_synth_has_more_drums(document: &mut Value) {
    // The thirteen settings as a drum synth that was never touched had them.
    const WERE: [f64; 13] = [50.0, 2.5, 350.0, 0.9, 185.0, 0.6, 180.0, 0.7, 7000.0, 50.0, 400.0, 0.5, -6.0];
    // The ten settings of the new drums as they start, and a kit of four drums.
    const NEW: [f64; 11] = [250.0, 0.6, 100.0, 300.0, 0.7, 500.0, 0.6, 540.0, 250.0, 0.5, 0.0];
    match document {
        Value::Array(items) => items.iter_mut().for_each(the_drum_synth_has_more_drums),
        Value::Object(object) => {
            if object.get("kind").and_then(Value::as_str) == Some("noot.drums")
                && let Some(Value::Array(params)) = object.get_mut("params")
                && params.len() <= WERE.len()
            {
                params.extend(WERE[params.len()..].iter().map(|was| Value::from(*was)));
                params.extend(NEW.map(Value::from));
            }
            object.values_mut().for_each(the_drum_synth_has_more_drums);
        }
        _ => {}
    }
}

/// Format 46 is the first with no Timpani module: kettledrums are a type of the tuned
/// percussion, whose "tube" setting is their sub-bass. A Timpani module from before becomes a
/// tuned percussion module of that type, set as it was and with the sub-bass of a new one.
/// Whatever named its settings by their numbers names the settings of the tuned percussion.
/// The same is done to a step of the history and to a saved group from before.
pub fn the_timpani_are_a_type_of_tuned_percussion(document: &mut Value) {
    let mut timpani = Timpani::default();
    timpani.find(document);
    timpani.bring_up_to_date(document);
}

/// The type of the tuned percussion that is kettledrums.
const KETTLEDRUMS: f64 = 6.0;
/// Where the five settings of a Timpani module are among those of the tuned percussion: the
/// mallet, the place of the stroke, the ring, what letting go of the key does, and the volume.
const OF_A_TIMPANI: [u64; 5] = [1, 2, 3, 7, 8];

/// Before format 47 the volume of a cell went from 0 to 127. It goes to 255 now, so each is
/// made that much greater: 127 becomes 255 and 64 becomes 129. This is for a document and
/// for a step of the history. The cells of a track are kept by row, and those of a step as
/// pairs of a row and a cell.
fn a_volume_goes_to_ff(value: &mut Value) {
    let object = match value {
        Value::Array(items) => return items.iter_mut().for_each(a_volume_goes_to_ff),
        Value::Object(object) => object,
        _ => return,
    };
    let cells: Vec<&mut Value> = match object.get_mut("cells") {
        Some(Value::Object(by_row)) => by_row.values_mut().collect(),
        Some(Value::Array(pairs)) => pairs.iter_mut().filter_map(|pair| pair.get_mut(1)).collect(),
        _ => Vec::new(),
    };
    for cell in cells.into_iter().filter_map(Value::as_object_mut) {
        if let Some(volume) = number(cell, "volume") {
            cell.insert("volume".into(), ((volume.min(127) * 255 + 63) / 127).into());
        }
    }
    object.values_mut().for_each(a_volume_goes_to_ff);
}

/// In format 47 a pattern sets the settings of modules from letter columns: a letter of the
/// project, A to Z, has the settings that it moves, and a pattern has a column of cells for
/// a letter. Before that a pattern had a parameter column for each setting. Each such
/// setting gets a letter that moves it across the whole travel of its knob, so that every
/// cell does what it did, and the column becomes the column of that letter. The settings
/// get their letters in the order of the patterns, and of the columns in each. A project
/// with more than 26 such settings keeps the columns of the others. The columns of recorded
/// moves are for controllers, and stay. The owners of a letter are in the order of the
/// lanes of the song.
fn letters_move_settings_and_a_volume_goes_to_ff(document: &mut Value) {
    a_volume_goes_to_ff(document);
    let Some(project) = document.as_object_mut() else { return };
    let ids = |list: &str, key: &str| -> Vec<u64> {
        let items = project.get(list).and_then(Value::as_array).into_iter().flatten();
        items.filter_map(|item| item.get(key)?.as_u64()).collect()
    };
    let (modules, lanes) = (ids("modules", "id"), ids("lanes", "module"));
    // The setting of each letter, from A on, and the owners of the patterns with its column.
    let mut letters: Vec<((u64, u64), Vec<u64>)> = Vec::new();
    for pattern in project.get_mut("patterns").and_then(Value::as_array_mut).into_iter().flatten() {
        let Some(pattern) = pattern.as_object_mut() else { continue };
        let owner = number(pattern, "module");
        let Some(Value::Array(columns)) = pattern.remove("columns") else { continue };
        let (mut kept, mut cells) = (Vec::new(), Map::new());
        for column in columns {
            let setting = column.as_object().and_then(|c| Some((number(c, "module")?, number(c, "param")?)));
            let place = setting.filter(|(module, _)| modules.contains(module)).and_then(|setting| {
                let had = letters.iter().position(|(of, _)| *of == setting);
                had.or_else(|| {
                    (letters.len() < 26).then(|| {
                        letters.push((setting, Vec::new()));
                        letters.len() - 1
                    })
                })
            });
            let Some(place) = place else {
                kept.push(column);
                continue;
            };
            let owners = &mut letters[place].1;
            if let Some(owner) = owner.filter(|owner| !owners.contains(owner)) {
                owners.push(owner);
            }
            let of_column = column.get("cells").cloned().unwrap_or_else(|| Map::new().into());
            cells.insert(char::from(b'A' + place as u8).into(), of_column);
        }
        pattern.insert("columns".into(), kept.into());
        if !cells.is_empty() {
            pattern.insert("letters".into(), cells.into());
        }
    }
    let mut all = Map::new();
    for (place, ((module, param), mut owners)) in letters.into_iter().enumerate() {
        owners.sort_by_key(|owner| lanes.iter().position(|lane| lane == owner).unwrap_or(usize::MAX));
        let how = serde_json::json!({ "Range": { "min": 0.0, "max": 1.0, "curve": "Linear", "inverse": false } });
        let moves = serde_json::json!([{ "target": { "module": module, "param": param }, "how": how }]);
        all.insert(char::from(b'A' + place as u8).into(), serde_json::json!({ "moves": moves, "order": owners }));
    }
    if !all.is_empty() {
        project.insert("letters".into(), all.into());
    }
}

/// Format 48 is the first in which a module keeps slots of saved settings (`saved`): a
/// routing matrix has eight, and a setting that selects the one that plays. A matrix from
/// before has nothing saved, and plays its grid as it did.
fn a_module_keeps_slots_of_saved_settings(_: &mut Value) {}

/// Format 49 is the first in which a beat slicer has sixteen sample slots, and a setting
/// that says which of them the notes play. A beat slicer from before had one slot. It gets
/// fifteen empty slots after that one, and plays the first, as it did. The same is done to a
/// saved group from before. In the same format an effects loop has a second way round: one
/// from before has no link to it, and sounds as it did.
pub fn the_beat_slicer_has_slots(document: &mut Value) {
    const SLOTS: usize = 16;
    match document {
        Value::Array(items) => items.iter_mut().for_each(the_beat_slicer_has_slots),
        Value::Object(object) => {
            if object.get("kind").and_then(Value::as_str) == Some("noot.slicer")
                && let Some(Value::Array(samples)) = object.get_mut("samples")
                && samples.len() < SLOTS
            {
                samples.resize(SLOTS, Value::Null);
            }
            object.values_mut().for_each(the_beat_slicer_has_slots);
        }
        _ => {}
    }
}

/// The ids of the Timpani modules of a project from before format 46.
#[derive(Default)]
struct Timpani(Vec<u64>);

impl Timpani {
    /// Takes note of every Timpani module in a document, or in a step of the history.
    fn find(&mut self, value: &Value) {
        match value {
            Value::Array(items) => items.iter().for_each(|item| self.find(item)),
            Value::Object(object) => {
                if let (Some("noot.timpani"), Some(id)) =
                    (object.get("kind").and_then(Value::as_str), number(object, "id"))
                {
                    self.0.push(id);
                }
                object.values().for_each(|inner| self.find(inner));
            }
            _ => {}
        }
    }

    fn bring_up_to_date(&self, value: &mut Value) {
        let object = match value {
            Value::Array(items) => return items.iter_mut().for_each(|item| self.bring_up_to_date(item)),
            Value::Object(object) => object,
            _ => return,
        };
        // The number that a setting of a Timpani module has now.
        let now = |setting: u64| OF_A_TIMPANI.get(setting as usize).copied();
        let renumber = |holder: &mut Map<String, Value>, key: &str| {
            if let Some(setting) = number(holder, key).and_then(now) {
                holder.insert(key.into(), setting.into());
            }
        };
        // The module itself, with the knobs on its box.
        if object.get("kind").and_then(Value::as_str) == Some("noot.timpani") {
            object.insert("kind".into(), "noot.bars".into());
            if let Some(Value::Array(params)) = object.get_mut("params") {
                let was = |setting: usize, usual: f64| params.get(setting).cloned().unwrap_or(usual.into());
                let (tube, motor_speed, motor) = (0.5, 5.0, 0.5);
                *params = vec![
                    KETTLEDRUMS.into(),
                    was(0, 0.4),
                    was(1, 0.75),
                    was(2, 1.0),
                    tube.into(),
                    motor_speed.into(),
                    motor.into(),
                    was(3, 0.0),
                    was(4, -12.0),
                ];
            }
            if let Some(Value::Array(small)) = object.get_mut("small") {
                for knob in small {
                    if let Some(setting) = knob.as_u64().and_then(now) {
                        *knob = setting.into();
                    }
                }
            }
        }
        // A control link that moves one of its settings.
        let of_one = |id: Option<u64>| id.is_some_and(|id| self.0.contains(&id));
        if object.get("kind").and_then(Value::as_str) == Some("Control") && of_one(number(object, "to")) {
            renumber(object, "to_port");
        }
        if of_one(number(object, "module")) {
            // A setting that is named by its module and its number: a tag, what a controller
            // or a MIDI control moves, a knob on the box of a group, or a column of a pattern.
            renumber(object, "param");
            // The line of an automation track, and the lines drawn in a pattern of the module.
            if let Some(line) = object.get_mut("line").and_then(Value::as_object_mut) {
                renumber(line, "param");
            }
            let lines = object.get_mut("lines").and_then(Value::as_array_mut);
            for line in lines.into_iter().flatten().filter_map(Value::as_object_mut) {
                renumber(line, "param");
            }
        }
        object.values_mut().for_each(|inner| self.bring_up_to_date(inner));
    }
}

/// The LFO as format 24 has it: the numbers of its shape and smooth settings, the random
/// shape, and the longest cycle.
const LFO_SMOOTH: u64 = 5;
const LFO_RANDOM: f64 = 5.0;
const LFO_LONGEST: f64 = 60_000.0;
/// The smooth setting of the Random modulator.
const RANDOM_SMOOTH: u64 = 1;

/// The ids of the Random modulators and of the LFOs of a project from before format 24.
#[derive(Default)]
struct Modulators {
    randoms: Vec<u64>,
    lfos: Vec<u64>,
}

fn number(object: &Map<String, Value>, key: &str) -> Option<u64> {
    object.get(key).and_then(Value::as_u64)
}

impl Modulators {
    /// Takes note of every Random modulator and LFO in a document, or in a step of the history.
    fn find(&mut self, value: &Value) {
        match value {
            Value::Array(items) => items.iter().for_each(|item| self.find(item)),
            Value::Object(object) => {
                match (object.get("kind").and_then(Value::as_str), number(object, "id")) {
                    (Some("noot.random"), Some(id)) => self.randoms.push(id),
                    (Some("noot.lfo"), Some(id)) => self.lfos.push(id),
                    _ => {}
                }
                object.values().for_each(|inner| self.find(inner));
            }
            _ => {}
        }
    }

    /// The shortest and the longest time the first setting of a module could be, in
    /// milliseconds, where that is the cycle of an LFO or the "every" of a Random modulator.
    fn cycle_was(&self, module: Option<u64>) -> Option<(f64, f64)> {
        let id = module?;
        let random = self.randoms.contains(&id).then_some((1.0, 10_000.0));
        random.or(self.lfos.contains(&id).then_some((10.0, LFO_LONGEST)))
    }

    fn is_random(&self, module: Option<u64>) -> bool {
        module.is_some_and(|id| self.randoms.contains(&id))
    }

    fn bring_up_to_date(&self, value: &mut Value) {
        let object = match value {
            Value::Array(items) => return items.iter_mut().for_each(|item| self.bring_up_to_date(item)),
            Value::Object(object) => object,
            _ => return,
        };
        // The module itself: every, smooth and depth become cycle, shape, depth, phase with
        // the song, width and smooth.
        if object.get("kind").and_then(Value::as_str) == Some("noot.random") {
            object.insert("kind".into(), "noot.lfo".into());
            if let Some(Value::Array(params)) = object.get_mut("params") {
                let was = |setting: usize, usual: f64| params.get(setting).cloned().unwrap_or(usual.into());
                *params = vec![was(0, 250.0), LFO_RANDOM.into(), was(2, 1.0), 0.0.into(), 0.5.into(), was(1, 0.0)];
            }
            if let Some(Value::Array(small)) = object.get_mut("small") {
                let smooth = small.iter_mut().filter(|knob| knob.as_u64() == Some(RANDOM_SMOOTH));
                smooth.for_each(|knob| *knob = LFO_SMOOTH.into());
            }
        }
        // A control link that moves the smooth setting.
        let to_smooth = object.get("kind").and_then(Value::as_str) == Some("Control")
            && self.is_random(number(object, "to"))
            && number(object, "to_port") == Some(RANDOM_SMOOTH);
        if to_smooth {
            object.insert("to_port".into(), LFO_SMOOTH.into());
        }
        let module = number(object, "module");
        // A setting that is named by its module and its number: a tag, what a controller or a
        // MIDI control moves, a knob on the box of a group, or a column of a pattern.
        match (number(object, "param"), self.cycle_was(module)) {
            (Some(RANDOM_SMOOTH), _) if self.is_random(module) => {
                object.insert("param".into(), LFO_SMOOTH.into());
            }
            (Some(0), Some(was)) => {
                // A cell of a column says where the knob is: the knob of the cycle now
                // covers other times.
                let cells = object.get_mut("cells").and_then(Value::as_object_mut);
                for cell in cells.into_iter().flat_map(|cells| cells.values_mut()) {
                    let knob = cell.as_f64().unwrap_or_default() / 255.0;
                    *cell = ((cycle_knob(knob, was) * 255.0).round() as u64).into();
                }
            }
            _ => {}
        }
        // The lines drawn in a pattern of the module.
        let lines = object.get_mut("lines").and_then(Value::as_array_mut);
        for line in lines.into_iter().flatten().filter_map(Value::as_object_mut) {
            match (number(line, "param"), self.cycle_was(module)) {
                (Some(RANDOM_SMOOTH), _) if self.is_random(module) => {
                    line.insert("param".into(), LFO_SMOOTH.into());
                }
                (Some(0), Some(was)) => {
                    let points = line.get_mut("points").and_then(Value::as_array_mut);
                    // A point is a place and where the knob is there. One that is not, in a
                    // damaged file, is left as it is.
                    for knob in points.into_iter().flatten().filter_map(|point| point.get_mut(1)) {
                        *knob = cycle_knob(knob.as_f64().unwrap_or_default(), was).into();
                    }
                }
                _ => {}
            }
        }
        object.values_mut().for_each(|inner| self.bring_up_to_date(inner));
    }
}

/// Where the knob of the cycle of an LFO stands now, from 0 to 1, for the time it stood for
/// when its travel was from the first to the second of `was`, in milliseconds.
fn cycle_knob(knob: f64, was: (f64, f64)) -> f64 {
    let ms = was.0 * (was.1 / was.0).powf(knob);
    (ms.ln() / LFO_LONGEST.ln()).clamp(0.0, 1.0)
}

#[derive(Debug, PartialEq)]
pub enum Error {
    NotAProject,
    Newer { format: u32, needs: String },
    Failed(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAProject => write!(f, "not a noot project"),
            Self::Newer { format, needs } => {
                write!(f, "saved in format {format}, and noot {VERSION} reads up to format {FORMAT}. ")?;
                // A newer build can have the same version number as this one.
                match needs.as_str() {
                    VERSION => write!(f, "It needs a newer build of noot"),
                    _ => write!(f, "It needs noot {needs} or later"),
                }
            }
            Self::Failed(e) => write!(f, "{e}"),
        }
    }
}

fn failed(e: impl fmt::Display) -> Error {
    Error::Failed(e.to_string())
}

#[derive(Debug)]
pub struct Project {
    /// In the current format, whatever format the file is in.
    pub document: Value,
    /// The format the file was saved in.
    pub format: u32,
}

/// Opening never changes the file.
/// Opens a project file to read it. A save that was cut short, by a crash or a power cut,
/// leaves its journal beside the file. SQLite puts the file right from the journal only for
/// a reader that may also write, so that is done first.
fn reader(path: &Path) -> rusqlite::Result<Connection> {
    let mut journal = path.as_os_str().to_owned();
    journal.push("-journal");
    if Path::new(&journal).exists()
        && let Ok(db) = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE)
    {
        let _ = db.query_row("SELECT count(*) FROM sqlite_master", [], |row| row.get::<_, i64>(0));
    }
    Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
}

pub fn open(path: &Path) -> Result<Project, Error> {
    let db = reader(path).map_err(failed)?;
    let format = format(&db)?;
    let json: String = db.query_row("SELECT json FROM document", [], |row| row.get(0)).map_err(failed)?;
    let mut document = serde_json::from_str(&json).map_err(failed)?;
    for upgrade in &UPGRADES[format as usize..] {
        upgrade(&mut document);
    }
    Ok(Project { document, format })
}

/// A sample as the project keeps it: the file it came from, byte for byte.
#[derive(Clone, Debug, PartialEq)]
pub struct StoredSample {
    /// `hash` of `bytes`.
    pub hash: String,
    pub name: String,
    pub bytes: Vec<u8>,
}

/// What `save_with` does with samples.
pub struct Samples<'a> {
    /// Added to the project. One that is already there is left alone.
    pub new: &'a [&'a StoredSample],
    /// Keep every sample as a file in the folder beside the project (`samples_folder`),
    /// not inside the project file. Samples kept the other way are moved over.
    pub beside: bool,
}

/// What `save_with` does with the history.
pub struct Steps<'a> {
    /// How many steps, from the oldest on, are in the file already and have not changed.
    pub kept: usize,
    /// The steps after those, oldest first, as JSON text. They take the place of any the file
    /// has after the ones kept.
    pub new: &'a [String],
}

/// A snapshot as the project keeps it: a whole document, with the name it was given.
#[derive(Clone, Debug, PartialEq)]
pub struct StoredSnapshot {
    pub id: u64,
    pub name: String,
    /// When it was taken, in seconds since the start of 1970.
    pub at: u64,
    /// How many steps of the history had been done when it was taken.
    pub step: usize,
    /// The document, as JSON text.
    pub json: String,
}

/// What `save_with` writes besides the document. What is None is left as it is in the file.
#[derive(Default)]
pub struct Parts<'a> {
    pub samples: Option<Samples<'a>>,
    pub history: Option<Steps<'a>>,
    /// Every snapshot the project has. They take the place of the ones in the file.
    pub snapshots: Option<&'a [StoredSnapshot]>,
    /// Takes out every sample that the document, the history and the snapshots no longer
    /// mention, and gives the room they took back to the disk.
    pub sweep: bool,
}

/// The snapshots of a project, each with its document in the current format. One that cannot
/// be read is left out, and none at all is an empty list: they never stop a project opening.
pub fn snapshots(path: &Path) -> Vec<StoredSnapshot> {
    let read = || -> Option<Vec<StoredSnapshot>> {
        let db = reader(path).ok()?;
        let format = format(&db).ok()?;
        let mut rows = db.prepare("SELECT id, name, at, step, json FROM snapshots ORDER BY id").ok()?;
        let rows = rows.query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?)));
        let upgraded = |(id, name, at, step, json): (i64, String, i64, i64, String)| {
            let mut document = serde_json::from_str(&json).ok()?;
            for upgrade in &UPGRADES[format as usize..] {
                upgrade(&mut document);
            }
            Some(StoredSnapshot { id: id as u64, name, at: at as u64, step: step as usize, json: document.to_string() })
        };
        Some(rows.ok()?.flatten().filter_map(upgraded).collect())
    };
    read().unwrap_or_default()
}

/// The steps of the history, oldest first. They are as they were saved, but for what a step
/// from an older format says of a module that has changed since: a Random modulator or the
/// cycle of an LFO from before format 24, a reverb from before format 25, a drum synth from
/// before format 31, whose part a module plays from before format 36, and the names of two
/// kinds of module from before format 40, a Timpani module from before format 46, the
/// volume of a cell from before format 47, and a beat slicer from before format 49. Those are
/// brought up to date. A history that cannot be read is an empty one: it never stops a
/// project opening.
pub fn history(path: &Path) -> Vec<String> {
    let read = || -> rusqlite::Result<(Vec<String>, u32, String)> {
        let db = reader(path)?;
        let mut rows = db.prepare("SELECT json FROM history ORDER BY n")?;
        let steps = rows.query_map([], |row| row.get(0))?.collect::<rusqlite::Result<_>>()?;
        let document = db.query_row("SELECT json FROM document", [], |row| row.get(0))?;
        Ok((steps, format(&db).unwrap_or(FORMAT), document))
    };
    let (steps, format, document) = read().unwrap_or_default();
    if format >= FORMAT || steps.is_empty() {
        return steps;
    }
    let read: Vec<Option<Value>> = steps.iter().map(|step| serde_json::from_str(step).ok()).collect();
    let mut project: Value = serde_json::from_str(&document).unwrap_or_default();
    UPGRADES[format as usize..].iter().for_each(|upgrade| upgrade(&mut project));
    // A module that is no longer in the project is still in the steps that made it.
    let as_saved: Option<Value> = serde_json::from_str(&document).ok();
    let places = || as_saved.iter().chain(read.iter().flatten());
    let (mut modulators, mut timpani) = (Modulators::default(), Timpani::default());
    if format < 24 {
        places().for_each(|place| modulators.find(place));
    }
    places().for_each(|place| timpani.find(place));
    let up_to_date = |(step, text): (Option<Value>, String)| match step {
        Some(mut step) => {
            if format < 24 {
                modulators.bring_up_to_date(&mut step);
            }
            the_reverb_has_types(&mut step);
            the_drum_synth_has_more_drums(&mut step);
            plays_as_in_the_project(&mut step, &project);
            two_modules_have_other_names(&mut step);
            a_singer_takes_breaths(&mut step);
            the_beat_slicer_has_slots(&mut step);
            timpani.bring_up_to_date(&mut step);
            if format < 47 {
                a_volume_goes_to_ff(&mut step);
            }
            step.to_string()
        }
        None => text,
    };
    read.into_iter().zip(steps).map(up_to_date).collect()
}

/// The name a sample is stored under: a hash of its contents.
pub fn hash(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}

/// What the bytes start with that a plugin keeps.
const STATE: &[u8] = b"noot plugin state\n";

/// Reads the sound out of a wav file, or what a plugin keeps as `encode` wrote it.
pub fn decode(bytes: &[u8]) -> Result<Sample, String> {
    if let Some(state) = bytes.strip_prefix(STATE) {
        return Ok(Sample { channels: 0, rate: 0.0, bits: 8, data: Vec::new(), state: state.into() });
    }
    let mut wav = hound::WavReader::new(bytes).map_err(|e| format!("not a wav file it can read ({e})"))?;
    let spec = wav.spec();
    let together: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => wav.samples::<f32>().collect::<Result<_, _>>(),
        hound::SampleFormat::Int => {
            let full = (1i64 << (spec.bits_per_sample - 1)) as f32;
            wav.samples::<i32>().map(|s| s.map(|s| s as f32 / full)).collect()
        }
    }
    .map_err(|e| e.to_string())?;
    // A wav file holds a frame at a time. A `Sample` holds a channel at a time.
    let channels = spec.channels as usize;
    let frames = together.len() / channels;
    let data = (0..channels).flat_map(|c| (0..frames).map(move |f| (c, f))).map(|(c, f)| together[f * channels + c]);
    let bits = match spec.sample_format {
        hound::SampleFormat::Int if spec.bits_per_sample <= 24 => spec.bits_per_sample as u32,
        _ => 32,
    };
    Ok(Sample {
        channels: spec.channels as u32,
        rate: spec.sample_rate as f64,
        bits,
        data: data.collect(),
        state: Vec::new(),
    })
}

/// The endings of the sound files that `import` reads.
pub const IMPORTS: [&str; 3] = ["flac", "ogg", "mp3"];

/// Reads the sound out of a FLAC, an Ogg Vorbis or an MP3 file. `ending` is the ending of
/// the name of the file, in small letters. Ogg Vorbis and MP3 keep no bits: their sound is
/// taken to be in 16.
pub fn import(bytes: &[u8], ending: &str) -> Result<Sample, String> {
    // A file holds a frame at a time. A `Sample` holds a channel at a time.
    let by_channel = |together: &[f32], channels: usize| -> Vec<f32> {
        (0..channels).flat_map(|c| together.iter().skip(c).step_by(channels).copied()).collect()
    };
    let sample = |channels: usize, rate: u32, bits: u32, data: Vec<f32>| {
        Ok(Sample { channels: channels as u32, rate: rate as f64, bits, data, state: Vec::new() })
    };
    match ending {
        "flac" => {
            let mut flac = claxon::FlacReader::new(bytes).map_err(|e| format!("not a FLAC file it can read ({e})"))?;
            let info = flac.streaminfo();
            let full = (1i64 << (info.bits_per_sample - 1)) as f32;
            let whole: Result<Vec<f32>, _> = flac.samples().map(|s| s.map(|s| s as f32 / full)).collect();
            let together = whole.map_err(|e| e.to_string())?;
            let bits = match info.bits_per_sample {
                0..=8 => 8,
                9..=16 => 16,
                17..=24 => 24,
                _ => 32,
            };
            sample(info.channels as usize, info.sample_rate, bits, by_channel(&together, info.channels as usize))
        }
        "ogg" => {
            let not_read = |e: vorbis_rs::VorbisError| format!("not an Ogg Vorbis file it can read ({e})");
            let mut ogg = vorbis_rs::VorbisDecoder::<&[u8]>::new(bytes).map_err(not_read)?;
            let (rate, channels) = (ogg.sampling_frequency().get(), ogg.channels().get() as usize);
            let mut sides = vec![Vec::new(); channels];
            while let Some(block) = ogg.decode_audio_block().map_err(not_read)? {
                sides.iter_mut().zip(block.samples()).for_each(|(side, more)| side.extend_from_slice(more));
            }
            sample(channels, rate, 16, sides.concat())
        }
        "mp3" => {
            let mp3 = nanomp3::decode_all::<f32>(bytes);
            let Some(channels) =
                mp3.channels.map(|channels| channels.num() as usize).filter(|_| !mp3.samples.is_empty())
            else {
                return Err("not an MP3 file it can read".into());
            };
            sample(channels, mp3.sample_rate, 16, by_channel(&mp3.samples, channels))
        }
        _ => Err(format!("a .{ending} file is not a sound file it can read")),
    }
}

/// The sound as a wav file, in the bits of the sample. `decode` gives the same sound back,
/// exactly, when the sound came from a file of that many bits or fewer.
pub fn encode(sample: &Sample) -> Vec<u8> {
    if !sample.state.is_empty() {
        return [STATE, &sample.state].concat();
    }
    let float = sample.bits >= 32;
    let spec = hound::WavSpec {
        channels: sample.channels as u16,
        sample_rate: sample.rate as u32,
        bits_per_sample: if float { 32 } else { sample.bits as u16 },
        sample_format: if float { hound::SampleFormat::Float } else { hound::SampleFormat::Int },
    };
    let full = (1i64 << (spec.bits_per_sample - 1)) as f32;
    let mut bytes = std::io::Cursor::new(Vec::new());
    let mut wav = hound::WavWriter::new(&mut bytes, spec).expect("memory can always be written to");
    let (frames, channels) = (sample.frames(), sample.channels as usize);
    // A wav file holds a frame at a time. A `Sample` holds a channel at a time.
    for value in (0..frames).flat_map(|f| (0..channels).map(move |c| sample.data[c * frames + f])) {
        if float {
            wav.write_sample(value).unwrap();
        } else {
            wav.write_sample((value * full).round().clamp(-full, full - 1.0) as i32).unwrap();
        }
    }
    wav.finalize().unwrap();
    bytes.into_inner()
}

/// Where the samples of a project go when they are kept beside it: `Low Tide.samples`.
pub fn samples_folder(path: &Path) -> PathBuf {
    path.with_extension("samples")
}

/// The file of a sample in the folder beside its project. A project file can come from
/// anyone: a name in it that leads out of that folder is not a file of the project, and
/// neither is a link to somewhere else.
fn beside(folder: &Path, file: &str) -> Option<PathBuf> {
    let mut parts = Path::new(file).components();
    matches!((parts.next(), parts.next()), (Some(Component::Normal(_)), None)).then(|| folder.join(file))
}

/// Reads such a file, if it is there.
fn read_beside(folder: &Path, file: &str) -> Option<Vec<u8>> {
    let path = beside(folder, file)?;
    std::fs::symlink_metadata(&path).ok().filter(|about| about.is_file())?;
    std::fs::read(path).ok()
}

/// Every sample of a project, wherever it is kept, and the names of those whose file has gone.
pub fn samples(path: &Path) -> Result<(Vec<StoredSample>, Vec<String>), Error> {
    let db = reader(path).map_err(failed)?;
    format(&db)?;
    let Ok(mut rows) = db.prepare("SELECT hash, name, file, bytes FROM samples") else {
        return Ok((Vec::new(), Vec::new()));
    };
    let rows = rows.query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))).map_err(failed)?;
    let (mut found, mut gone) = (Vec::new(), Vec::new());
    for row in rows {
        let (hash, name, file, bytes): (String, String, Option<String>, Option<Vec<u8>>) = row.map_err(failed)?;
        match bytes.or_else(|| read_beside(&samples_folder(path), &file?)) {
            Some(bytes) => found.push(StoredSample { hash, name, bytes }),
            None => gone.push(name),
        }
    }
    Ok((found, gone))
}

/// Saves the document and leaves the samples, the history and the snapshots as they are.
pub fn save(path: &Path, document: &Value) -> Result<(), Error> {
    save_with(path, document, Parts::default())
}

/// One all-or-nothing write. A file in an older format is first copied to `backup_path`.
pub fn save_with(path: &Path, document: &Value, parts: Parts) -> Result<(), Error> {
    if path.exists() {
        let old = format(&Connection::open(path).map_err(failed)?)?;
        if old < FORMAT {
            std::fs::copy(path, backup_path(path, old)).map_err(failed)?;
        }
    }
    let mut db = Connection::open(path).map_err(failed)?;
    let write = db.transaction().map_err(failed)?;
    write
        .execute_batch(
            "CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS document (id INTEGER PRIMARY KEY CHECK (id = 1), json TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS samples (hash TEXT PRIMARY KEY, name TEXT NOT NULL, file TEXT, bytes BLOB);
             CREATE TABLE IF NOT EXISTS history (n INTEGER PRIMARY KEY, json TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS snapshots (id INTEGER PRIMARY KEY, name TEXT NOT NULL,
                 at INTEGER NOT NULL, step INTEGER NOT NULL, json TEXT NOT NULL);",
        )
        .map_err(failed)?;
    for (key, value) in [("format", FORMAT.to_string()), ("written_by", VERSION.into()), ("needs", NEEDS.into())] {
        write.execute("INSERT OR REPLACE INTO meta VALUES (?1, ?2)", (key, value)).map_err(failed)?;
    }
    write.execute("INSERT OR REPLACE INTO document VALUES (1, ?1)", [document.to_string()]).map_err(failed)?;
    if let Some(samples) = parts.samples {
        for sample in samples.new {
            let add = "INSERT OR IGNORE INTO samples (hash, name, bytes) VALUES (?1, ?2, ?3)";
            write.execute(add, (&sample.hash, &sample.name, &sample.bytes)).map_err(failed)?;
        }
        move_samples(&write, &samples_folder(path), samples.beside)?;
    }
    if let Some(steps) = parts.history {
        // Only the steps that are new or have changed are written, however long the history is.
        write.execute("DELETE FROM history WHERE n >= ?1", [steps.kept as i64]).map_err(failed)?;
        for (n, step) in steps.new.iter().enumerate() {
            write.execute("INSERT INTO history VALUES (?1, ?2)", ((steps.kept + n) as i64, step)).map_err(failed)?;
        }
    }
    if let Some(snapshots) = parts.snapshots {
        write.execute("DELETE FROM snapshots", []).map_err(failed)?;
        for s in snapshots {
            let row = (s.id as i64, &s.name, s.at as i64, s.step as i64, &s.json);
            write.execute("INSERT INTO snapshots VALUES (?1, ?2, ?3, ?4, ?5)", row).map_err(failed)?;
        }
    }
    let swept = if parts.sweep { sweep(&write, document)? } else { Vec::new() };
    write.commit().map_err(failed)?;
    if parts.sweep {
        // A sample that was kept beside the project goes from its folder too.
        for file in swept.iter().filter_map(|file| beside(&samples_folder(path), file)) {
            let _ = std::fs::remove_file(file);
        }
        db.execute_batch("VACUUM").map_err(failed)?;
    }
    Ok(())
}

/// Takes out the samples that nothing mentions any more: not the document, nor a step of the
/// history, nor a snapshot. A sample is mentioned by its hash. Returns the files of those
/// that were kept beside the project.
fn sweep(db: &Connection, document: &Value) -> Result<Vec<String>, Error> {
    let mut texts = vec![document.to_string()];
    for table in ["history", "snapshots"] {
        let mut rows = db.prepare(&format!("SELECT json FROM {table}")).map_err(failed)?;
        let rows = rows.query_map([], |row| row.get::<_, String>(0)).map_err(failed)?;
        texts.extend(rows.flatten());
    }
    let mut rows = db.prepare("SELECT hash, file FROM samples").map_err(failed)?;
    let rows = rows.query_map([], |row| Ok((row.get(0)?, row.get(1)?))).map_err(failed)?;
    let samples: Vec<(String, Option<String>)> = rows.flatten().collect();
    let mut files = Vec::new();
    for (hash, file) in samples {
        if !texts.iter().any(|text| text.contains(&hash)) {
            db.execute("DELETE FROM samples WHERE hash = ?1", [hash]).map_err(failed)?;
            files.extend(file);
        }
    }
    Ok(files)
}

/// Moves every sample that is kept the other way into the folder, or into the project file.
fn move_samples(db: &Connection, folder: &Path, beside: bool) -> Result<(), Error> {
    let kept_the_other_way = if beside { "bytes IS NOT NULL" } else { "file IS NOT NULL" };
    let mut rows = db
        .prepare(&format!("SELECT hash, name, file, bytes FROM samples WHERE {kept_the_other_way}"))
        .map_err(failed)?;
    let rows = rows.query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))).map_err(failed)?;
    for row in rows {
        let (hash, name, file, bytes): (String, String, Option<String>, Option<Vec<u8>>) = row.map_err(failed)?;
        if let Some(bytes) = bytes {
            // The start of the hash keeps two samples with one name apart. A name can have
            // what no file name has: "Piano w/ Strings" is the name of many a SoundFont preset.
            let name = name.replace(|c: char| c.is_control() || "/\\:*?\"<>|".contains(c), "_");
            let file = format!("{}-{name}", hash.get(..8).unwrap_or(&hash));
            std::fs::create_dir_all(folder).map_err(failed)?;
            std::fs::write(folder.join(&file), bytes).map_err(failed)?;
            db.execute("UPDATE samples SET file = ?1, bytes = NULL WHERE hash = ?2", (file, hash)).map_err(failed)?;
        } else if let Some(bytes) = file.and_then(|file| read_beside(folder, &file)) {
            // The file in the folder is left where it is: the user may have other uses for it.
            db.execute("UPDATE samples SET file = NULL, bytes = ?1 WHERE hash = ?2", (bytes, hash)).map_err(failed)?;
        }
    }
    Ok(())
}

/// Where `save` keeps a file that was in an older format: `Low Tide.format-4.backup`.
pub fn backup_path(path: &Path, format: u32) -> PathBuf {
    path.with_extension(format!("format-{format}.backup"))
}

fn format(db: &Connection) -> Result<u32, Error> {
    let meta = |key: &str| {
        db.query_row("SELECT value FROM meta WHERE key = ?1", [key], |row| row.get::<_, String>(0))
            .map_err(|_| Error::NotAProject)
    };
    let format = meta("format")?.parse().map_err(|_| Error::NotAProject)?;
    if format > FORMAT {
        return Err(Error::Newer { format, needs: meta("needs")? });
    }
    Ok(format)
}
