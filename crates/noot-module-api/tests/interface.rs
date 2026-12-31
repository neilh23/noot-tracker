use noot_module_api::host::{self, Instance, LoadError};
use noot_module_api::*;

/// Stereo in, stereo out: the input times the "gain" parameter.
struct Gain;

impl Module for Gain {
    const DESCRIPTOR: Descriptor = Descriptor::new("test.gain", "Gain")
        .inputs(&[Port::stereo("in")])
        .outputs(&[Port::stereo("out")])
        .params(&[Param::new("gain", "", 0.0, 2.0, 1.0)]);
    const HELP: Help = Help::new("Makes the sound louder or quieter.", &[Str::new("How many times louder.")]);

    fn new() -> Self {
        Gain
    }

    fn activate(&mut self, _sample_rate: f64, _max_frames: usize) {}

    fn process(&mut self, p: &mut Process) {
        for (out, x) in p.outputs.port(0).iter_mut().zip(p.inputs.port(0)) {
            *out = x * p.params[0];
        }
    }
}

/// Mono out: the velocity of each note on, at the frame it falls on.
struct Clicks;

impl Module for Clicks {
    const DESCRIPTOR: Descriptor =
        Descriptor::new("test.clicks", "Clicks").outputs(&[Port { name: Str::new("out"), channels: 1 }]);

    fn new() -> Self {
        Clicks
    }

    fn activate(&mut self, _sample_rate: f64, _max_frames: usize) {}

    fn process(&mut self, p: &mut Process) {
        let out = p.outputs.port(0);
        out.fill(0.0);
        for e in p.events.iter().filter(|e| e.kind == NOTE_ON) {
            out[e.offset as usize] = e.velocity;
        }
    }
}

struct PanicsInProcess;

impl Module for PanicsInProcess {
    const DESCRIPTOR: Descriptor = Descriptor::new("test.panics", "Panics");

    fn new() -> Self {
        PanicsInProcess
    }

    fn activate(&mut self, _sample_rate: f64, _max_frames: usize) {}

    fn process(&mut self, _p: &mut Process) {
        panic!("a bug in a module");
    }
}

struct PanicsWhenMade;

impl Module for PanicsWhenMade {
    const DESCRIPTOR: Descriptor = PanicsInProcess::DESCRIPTOR;

    fn new() -> Self {
        panic!("a bug in a module");
    }

    fn activate(&mut self, _sample_rate: f64, _max_frames: usize) {}

    fn process(&mut self, _p: &mut Process) {}
}

export!(Gain, Clicks);

fn raw(frames: u32, inputs: &[*const f32], outputs: &[*mut f32], events: &[Event], params: &[f32]) -> RawProcess {
    RawProcess {
        frames,
        n_events: events.len() as u32,
        inputs: inputs.as_ptr(),
        outputs: outputs.as_ptr(),
        events: events.as_ptr(),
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
    }
}

#[test]
fn no_two_events_have_the_same_number() {
    let all = [
        NOTE_ON,
        NOTE_OFF,
        NOTE_CUT,
        ALL_NOTES_OFF,
        NOTE_VOLUME,
        NOTE_PAN,
        SONG_AT,
        NOTE_EFFECT,
        NOTE_SLOT,
        PATTERN_TOP,
        TEMPO_AT,
    ];
    assert_eq!(all, [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]);
}

/// Mono out: slot 0 played from its start, then silence.
struct Player;

impl Module for Player {
    const DESCRIPTOR: Descriptor = Descriptor::new("test.player", "Player")
        .outputs(&[Port { name: Str::new("out"), channels: 1 }])
        .sample_slots(2);

    fn new() -> Self {
        Player
    }

    fn activate(&mut self, _sample_rate: f64, _max_frames: usize) {}

    fn process(&mut self, p: &mut Process) {
        let out = p.outputs.port(0);
        out.fill(0.0);
        if let Some(sample) = p.samples.slot(0) {
            assert!(p.samples.slot(1).is_none(), "the second slot was left empty");
            let n = sample.frames.min(out.len());
            out[..n].copy_from_slice(&sample.channel(sample.channels - 1)[..n]);
        }
    }
}

#[test]
fn a_module_is_handed_the_samples_in_its_slots() {
    let mut player = Instance::new(table::<Player>(), 48_000.0, 64).unwrap();
    // 2 frames of stereo: left channel first, then right.
    let data = [0.1, 0.2, 0.7, 0.8];
    let slots = [RawSample { data: data.as_ptr(), frames: 2, channels: 2, rate: 44_100.0 }, RawSample::EMPTY];
    let mut output = [9.0; 4];
    let outputs = [output.as_mut_ptr()];
    let chunk = RawProcess { samples: slots.as_ptr(), ..raw(4, &[], &outputs, &[], &[]) };
    assert!(player.process(&chunk));
    assert_eq!(output, [0.7, 0.8, 0.0, 0.0], "the right channel, then nothing");
}

/// Mono out: for each zone of the sample in its slot, the frame at which the zone starts.
/// After the last zone, -1.
struct Zoned;

impl Module for Zoned {
    const DESCRIPTOR: Descriptor =
        Descriptor::new("test.zoned", "Zoned").outputs(&[Port { name: Str::new("out"), channels: 1 }]).sample_slots(1);

    fn new() -> Self {
        Zoned
    }

    fn activate(&mut self, _sample_rate: f64, _max_frames: usize) {}

    fn process(&mut self, p: &mut Process) {
        let out = p.outputs.port(0);
        out.fill(-1.0);
        let Some(sample) = p.samples.slot(0) else { return };
        for (frame, zone) in out.iter_mut().zip(sample.zones()) {
            *frame = zone[zone::START] as f32;
        }
        assert_eq!(sample.zone(1).map(|zone| zone[zone::END]), sample.zones().nth(1).map(|zone| zone[zone::END]));
    }
}

#[test]
fn a_module_is_handed_the_zones_of_the_sample_in_a_slot() {
    let mut zoned = Instance::new(table::<Zoned>(), 48_000.0, 64).unwrap();
    let data = [0.0; 300];
    let slots = [RawSample { data: data.as_ptr(), frames: 300, channels: 1, rate: 44_100.0 }];
    // Two zones: the first 100 frames of the sample, and the rest of it.
    let mut numbers = vec![0.0; 2 * zone::FIELDS];
    (numbers[zone::START], numbers[zone::END]) = (0.0, 100.0);
    (numbers[zone::FIELDS + zone::START], numbers[zone::FIELDS + zone::END]) = (100.0, 300.0);
    let zones = [RawZones { numbers: numbers.as_ptr(), count: 2 }];
    let mut output = [9.0; 4];
    let outputs = [output.as_mut_ptr()];
    let chunk = RawProcess { samples: slots.as_ptr(), zones: zones.as_ptr(), ..raw(4, &[], &outputs, &[], &[]) };
    assert!(zoned.process(&chunk));
    assert_eq!(output, [0.0, 100.0, -1.0, -1.0], "where each of the two zones starts");

    // A program that gives no zones: the sample has none.
    let chunk = RawProcess { samples: slots.as_ptr(), ..raw(4, &[], &outputs, &[], &[]) };
    assert!(zoned.process(&chunk));
    assert_eq!(output, [-1.0; 4]);
}

/// Has two text slots. Mono out, three frames for each slot: how many notes the line in it
/// has, how many of them come before the key is let go, and the vowel of its first note.
struct Reads;

impl Module for Reads {
    const DESCRIPTOR: Descriptor =
        Descriptor::new("test.reads", "Reads").outputs(&[Port { name: Str::new("out"), channels: 1 }]);
    const PARTS: &'static [Part] = &[Part::text("words", &[2])];

    fn new() -> Self {
        Reads
    }

    fn activate(&mut self, _sample_rate: f64, _max_frames: usize) {}

    fn process(&mut self, p: &mut Process) {
        let out = p.outputs.port(0);
        out.fill(-1.0);
        for (slot, frames) in out.chunks_mut(3).enumerate() {
            let Some(line) = p.text.slot(slot) else { continue };
            (frames[0], frames[1]) = (line.len() as f32, line.before as f32);
            if let Some(note) = line.note(0) {
                frames[2] = note[sung::FIRST + note[sung::VOWEL] as usize] as f32;
            }
        }
    }
}

#[test]
fn a_module_with_text_slots_is_handed_the_notes_the_program_read_from_each_line() {
    assert_eq!(text_slots(table::<Reads>().parts.as_slice()), 2);
    assert_eq!(text_slots(table::<Gain>().parts.as_slice()), 0, "most modules have none");

    let mut reads = Instance::new(table::<Reads>(), 48_000.0, 64).unwrap();
    let sound = |name: &str| sung::NAMES.iter().position(|sound| *sound == name).unwrap() as f64;
    // The first slot holds two notes, and one of them is sung before the key is let go.
    // The first note is "m ee": its vowel is the second of its sounds.
    let mut numbers = vec![0.0; 2 * sung::FIELDS];
    (numbers[sung::SOUNDS], numbers[sung::VOWEL]) = (2.0, 1.0);
    (numbers[sung::FIRST], numbers[sung::FIRST + 1]) = (sound("m"), sound("ee"));
    // The second slot has no words in it.
    let lines = [RawSung { numbers: numbers.as_ptr(), count: 2, before: 1 }, RawSung::NONE];
    let mut output = [9.0; 6];
    let outputs = [output.as_mut_ptr()];
    let chunk = RawProcess { text: lines.as_ptr(), ..raw(6, &[], &outputs, &[], &[]) };
    assert!(reads.process(&chunk));
    assert_eq!(output, [2.0, 1.0, sound("ee") as f32, 0.0, 0.0, -1.0]);

    // A program that reads no text: there are no lines.
    assert!(reads.process(&raw(6, &[], &outputs, &[], &[])));
    assert_eq!(output, [-1.0; 6]);
}

#[test]
fn the_sounds_of_speech_are_the_vowels_first_and_then_the_consonants() {
    assert_eq!(sung::NAMES.len(), 39);
    assert_eq!((sung::NAMES[0], sung::NAMES[sung::VOWELS - 1], sung::NAMES[sung::VOWELS]), ("ee", "oh", "p"));
    // A note has room for its length, its two pitches and its sounds.
    assert_eq!(sung::FIELDS, sung::FIRST + sung::MOST);
}

/// Sends each note it is played on again, an octave up and a frame late.
struct OctaveUp;

impl Module for OctaveUp {
    const DESCRIPTOR: Descriptor = Descriptor::new("test.octave_up", "Octave up");
    const LISTING: Listing = Listing::new(group::NOTES);

    fn new() -> Self {
        Self
    }

    fn activate(&mut self, _sample_rate: f64, _max_frames: usize) {}

    fn process(&mut self, p: &mut Process) {
        for e in p.events {
            p.sent.send(Event { offset: e.offset + 1, step: e.step + 12, pitch: e.pitch * 2.0, ..*e });
        }
    }
}

#[test]
fn a_module_that_changes_notes_sends_notes_out() {
    let mut up = Instance::new(table::<OctaveUp>(), 48_000.0, 64).unwrap();
    let note = |offset, note| Event { offset, kind: NOTE_ON, note, step: 60, pitch: 261.6, velocity: 0.5 };
    let played = [note(0, 1), note(2, 2), note(5, 3)];
    // There is room for two.
    let mut room = [note(0, 0); 2];
    let mut sent = RawNotes { events: room.as_mut_ptr(), room: 2, count: 0 };
    assert!(up.process(&RawProcess { sent: &mut sent, ..raw(8, &[], &[], &played, &[]) }));
    assert_eq!(sent.count, 2, "the third is lost");
    assert_eq!((room[0].offset, room[0].note, room[0].step, room[0].pitch), (1, 1, 72, 523.2));
    assert_eq!((room[1].offset, room[1].note), (3, 2));

    // A program that takes no notes from the module: nothing is sent, and nothing goes wrong.
    assert!(up.process(&raw(8, &[], &[], &played, &[])));
}

#[test]
fn a_switch_parameter_names_its_positions() {
    static WAVES: [Str; 3] = [Str::new("saw"), Str::new("square"), Str::new("sine")];
    let wave = Param::switch("wave", &WAVES, 1);
    assert_eq!((wave.min, wave.max, wave.default), (0.0, 2.0, 1.0));
    assert_eq!(wave.labels.as_slice()[2].as_str(), "sine");
    let cutoff = Param::new("cutoff", "Hz", 20.0, 20_000.0, 2000.0).exponential();
    assert_eq!(cutoff.curve, EXPONENTIAL);
    assert!(cutoff.labels.as_slice().is_empty());
}

#[test]
fn the_descriptor_is_read_through_the_table() {
    let d = table::<Gain>().descriptor;
    assert_eq!(d.id.as_str(), "test.gain");
    assert_eq!(d.name.as_str(), "Gain");
    assert_eq!(d.inputs.as_slice()[0].channels, 2);
    assert_eq!(d.outputs.as_slice()[0].name.as_str(), "out");
    let gain = &d.params.as_slice()[0];
    assert_eq!((gain.name.as_str(), gain.min, gain.max, gain.default), ("gain", 0.0, 2.0, 1.0));
}

#[test]
fn process_reads_inputs_and_parameters_and_writes_outputs() {
    let mut gain = Instance::new(table::<Gain>(), 48_000.0, 64).unwrap();
    // 3 frames of stereo: left channel first, then right.
    let input = [1.0, 2.0, 3.0, 10.0, 20.0, 30.0];
    let mut output = [0.0; 6];
    assert!(gain.process(&raw(3, &[input.as_ptr()], &[output.as_mut_ptr()], &[], &[0.5])));
    assert_eq!(output, [0.5, 1.0, 1.5, 5.0, 10.0, 15.0]);
}

#[test]
fn events_reach_the_module_with_their_frame() {
    let mut clicks = Instance::new(table::<Clicks>(), 48_000.0, 64).unwrap();
    let note = |offset, kind, velocity| Event { offset, kind, note: 0, step: 60, pitch: 261.6, velocity };
    let events = [note(1, NOTE_ON, 0.25), note(3, NOTE_OFF, 0.0), note(4, NOTE_ON, 0.75)];
    let mut output = [9.0; 6];
    assert!(clicks.process(&raw(6, &[], &[output.as_mut_ptr()], &events, &[])));
    assert_eq!(output, [0.0, 0.25, 0.0, 0.0, 0.75, 0.0]);
}

#[test]
fn a_panic_in_process_stops_at_the_border() {
    let mut module = Instance::new(table::<PanicsInProcess>(), 48_000.0, 64).unwrap();
    assert!(!module.process(&raw(64, &[], &[], &[], &[])));
}

#[test]
fn a_module_that_cannot_be_made_gives_no_instance() {
    assert!(Instance::new(table::<PanicsWhenMade>(), 48_000.0, 64).is_none());
}

#[test]
fn export_lists_the_modules_with_the_interface_version() {
    let entry = unsafe { &*noot_entry() };
    assert_eq!((entry.abi_major, entry.abi_minor), (ABI_MAJOR, ABI_MINOR));
    let ids: Vec<_> = host::check(entry).unwrap().iter().map(|t| t.descriptor.id.as_str()).collect();
    assert_eq!(ids, ["test.gain", "test.clicks"]);
}

#[test]
fn a_module_made_for_a_later_minor_version_is_refused_and_an_earlier_one_is_not() {
    let later = Entry { abi_major: ABI_MAJOR, abi_minor: ABI_MINOR + 1, modules: Slice::new(&[]) };
    assert!(matches!(host::check(&later), Err(LoadError::Version { .. })), "it may read what is not there");
    let earlier = Entry { abi_major: ABI_MAJOR, abi_minor: ABI_MINOR - 1, modules: Slice::new(&[]) };
    assert!(host::check(&earlier).is_ok());
}

/// Makes no sound. It lists an effect under the letter that is the delay of the program.
struct TakesALetter;

impl Module for TakesALetter {
    const DESCRIPTOR: Descriptor = Descriptor::new("test.letter", "Takes a letter").outputs(&[Port::stereo("out")]);
    const LISTING: Listing = Listing::new(group::UNSAID).effects(&[Effect::new('Q', "Quiet", "")]);

    fn new() -> Self {
        TakesALetter
    }

    fn activate(&mut self, _sample_rate: f64, _max_frames: usize) {}

    fn process(&mut self, _: &mut Process) {}
}

#[test]
fn the_effects_that_a_module_lists_must_fit_the_ones_that_are_written_down_once() {
    use effect::{OFFSET, SLIDE, check, shared};
    let wrong = |effects: &[Effect], plays_samples: bool| check(effects, plays_samples).unwrap_err();
    // A shared effect with what it does here, and one of the module's own.
    assert_eq!(check(&[shared(SLIDE, "Slides to the note"), Effect::new('Z', "Zap", "")], false), Ok(()));
    // The letters of the program are the same in every module.
    assert_eq!(
        wrong(&[Effect::new('Q', "Quiet", "")], false),
        "the letter Q of the effect Quiet is Delay in every module"
    );
    assert_eq!(
        wrong(&[Effect::new('G', "Growl", "")], false),
        "the letter G of the effect Growl is Slide in every module that has it"
    );
    assert_eq!(
        wrong(&[Effect::new('Z', "Zap", ""), Effect::new('Z', "Zip", "")], false),
        "the letter Z is the letter of two effects"
    );
    assert_eq!(wrong(&[Effect::new('z', "Zap", "")], false), "the letter of the effect Zap is not one of A to Z");
    // Where a sound starts is only for a module that plays samples.
    assert_eq!(check(&[shared(OFFSET, "")], true), Ok(()));
    assert_eq!(wrong(&[shared(OFFSET, "")], false), "the effect Offset is for a module that plays samples");
}

#[test]
fn a_module_file_whose_effects_do_not_fit_is_refused_and_the_message_names_the_module() {
    static TABLES: [&ModuleTable; 1] = [table::<TakesALetter>()];
    let error = host::check(&Entry::new(&TABLES)).err().unwrap();
    assert_eq!(error.to_string(), "Takes a letter: the letter Q of the effect Quiet is Delay in every module");
}

/// A module that makes no sound and has one setting, which is the thing that a test looks at.
macro_rules! with_the_setting {
    ($module:ident, $name:literal, $setting:expr) => {
        struct $module;

        impl Module for $module {
            const DESCRIPTOR: Descriptor = Descriptor::new("test.setting", $name).params(&[$setting]);

            fn new() -> Self {
                $module
            }

            fn activate(&mut self, _sample_rate: f64, _max_frames: usize) {}

            fn process(&mut self, _: &mut Process) {}
        }
    };
}

with_the_setting!(BackToFront, "Back to front", Param::new("level", "", 1.0, 0.0, 0.5));
with_the_setting!(NoEnd, "No end", Param::new("level", "", 0.0, f32::INFINITY, 0.5));
with_the_setting!(FromNothing, "From nothing", Param::new("time", "ms", 0.0, 100.0, 10.0).exponential());
with_the_setting!(Plain, "Plain", Param::new("time", "ms", 0.0, 100.0, 10.0));

#[test]
fn a_module_file_that_says_of_a_setting_what_cannot_be_is_refused_and_the_message_names_the_setting() {
    fn said(tables: &'static [&'static ModuleTable]) -> String {
        host::check(&Entry::new(tables)).map_or_else(|error| error.to_string(), |_| "taken".into())
    }
    static BACK: [&ModuleTable; 1] = [table::<BackToFront>()];
    assert_eq!(said(&BACK), "Back to front: the setting level goes from 1 to 0");
    static ENDLESS: [&ModuleTable; 1] = [table::<NoEnd>()];
    assert_eq!(said(&ENDLESS), "No end: the setting level goes from 0 to inf");
    // The place of an exponential knob is worked out with a logarithm, and 0 has none.
    static NOTHING: [&ModuleTable; 1] = [table::<FromNothing>()];
    assert_eq!(said(&NOTHING), "From nothing: the setting time is exponential from 0: it must start above 0");
    static PLAIN: [&ModuleTable; 1] = [table::<Plain>()];
    assert_eq!(said(&PLAIN), "taken", "a plain knob can start at 0");
}

#[test]
fn a_text_part_that_does_not_say_how_many_slots_it_has_has_none() {
    let part =
        Part { kind: part::TEXT, name: Str::new("Words"), params: Slice::new(&[]), unit: Str::new(""), full: 0.0 };
    assert_eq!(text_slots(&[part]), 0);
}

/// Makes no sound. It holds a sound whose right side is shorter than its left side.
struct Lopsided;

impl Module for Lopsided {
    const DESCRIPTOR: Descriptor = Descriptor::new("test.lopsided", "Lopsided");

    fn new() -> Self {
        Lopsided
    }

    fn activate(&mut self, _sample_rate: f64, _max_frames: usize) {}

    fn process(&mut self, p: &mut Process) {
        if let Some(asked) = p.asked.as_mut() {
            asked.answer(&[0.1, 0.2, 0.3, 0.4], &[0.5, 0.6]);
        }
    }
}

#[test]
fn a_sound_that_a_module_hands_over_is_as_long_as_the_shorter_of_its_sides() {
    let mut module = Instance::new(table::<Lopsided>(), 48_000.0, 64).unwrap();
    let (mut left, mut right) = ([9.0f32; 4], [9.0f32; 4]);
    let (to_left, to_right) = (left.as_mut_ptr(), right.as_mut_ptr());
    let mut asked = RawAsked { slot: 0, from: 0, room: 4, left: to_left, right: to_right, count: 0, length: 0 };
    let chunk = RawProcess { asked: &mut asked, ..raw(4, &[], &[], &[], &[]) };
    assert!(module.process(&chunk));
    assert_eq!((asked.count, asked.length), (2, 2));
    assert_eq!(left, [0.1, 0.2, 9.0, 9.0]);
    assert_eq!(right, [0.5, 0.6, 9.0, 9.0], "nothing past the end of the right side is read");
}

#[test]
fn a_retrigger_says_how_many_times_and_how_much_louder_or_softer_each_time() {
    use effect::{retrigger, times};
    assert_eq!([0x02, 0x0F, 0x00, 0x74].map(times), [2, 15, 16, 4]);
    // From three quarters: nothing, softer by 1 and by 16 of 64, two thirds, half.
    assert_eq!(
        [0x04, 0x84, 0x14, 0x54, 0x64, 0x74].map(|s| retrigger(s, 0.75)),
        [0.75, 0.75, 0.734375, 0.5, 0.5, 0.375]
    );
    // From a quarter: louder by 1 and by 16 of 64, one and a half times, twice.
    assert_eq!([0x94, 0xD4, 0xE4, 0xF4].map(|s| retrigger(s, 0.25)), [0.265625, 0.5, 0.375, 0.5]);
    // Never below nothing or above full.
    assert_eq!((retrigger(0x54, 0.1), retrigger(0xF4, 0.6)), (0.0, 1.0));
}

#[test]
fn another_major_version_is_refused_with_a_message() {
    let newer = Entry { abi_major: ABI_MAJOR + 1, abi_minor: 4, modules: Slice::new(&[]) };
    let error = host::check(&newer).err().unwrap();
    assert!(matches!(error, LoadError::Version { minor: 4, .. }));
    assert_eq!(
        error.to_string(),
        format!("made for module interface {}.4, and this program has {ABI_MAJOR}.{ABI_MINOR}", ABI_MAJOR + 1)
    );
}

/// A module that looks 64 frames ahead, so what it puts out is 64 frames late.
struct LooksAhead;

impl Module for LooksAhead {
    const DESCRIPTOR: Descriptor = Descriptor::new("test.looks_ahead", "Looks ahead");

    fn new() -> Self {
        LooksAhead
    }

    fn activate(&mut self, _sample_rate: f64, _max_frames: usize) {}

    fn process(&mut self, _p: &mut Process) {}

    fn latency(&self) -> usize {
        64
    }
}

#[test]
fn a_module_says_how_late_its_output_is_and_most_are_not_late_at_all() {
    assert_eq!(Instance::new(table::<LooksAhead>(), 48_000.0, 64).unwrap().latency(), 64);
    assert_eq!(Instance::new(table::<Gain>(), 48_000.0, 64).unwrap().latency(), 0);
}

#[test]
fn a_module_file_from_before_lateness_could_be_said_still_loads_and_is_not_late() {
    // The table of interface 0.2 ended after `destroy`. What follows it in the file's memory
    // is not the program's to read: here it is a number that cannot be called.
    #[repr(C)]
    struct Table02 {
        descriptor: &'static Descriptor,
        create: unsafe extern "C" fn() -> *mut std::ffi::c_void,
        activate: unsafe extern "C" fn(*mut std::ffi::c_void, f64, u32) -> i32,
        process: unsafe extern "C" fn(*mut std::ffi::c_void, *const RawProcess) -> i32,
        destroy: unsafe extern "C" fn(*mut std::ffi::c_void),
        not_part_of_it: usize,
    }
    let now = table::<Gain>();
    let old: &'static Table02 = Box::leak(Box::new(Table02 {
        descriptor: now.descriptor,
        create: now.create,
        activate: now.activate,
        process: now.process,
        destroy: now.destroy,
        not_part_of_it: 1,
    }));
    let tables: &'static [&'static ModuleTable] =
        Vec::leak(vec![unsafe { std::mem::transmute::<&'static Table02, &'static ModuleTable>(old) }]);
    let entry = Entry { abi_major: ABI_MAJOR, abi_minor: 2, modules: Slice::new(tables) };

    let loaded = host::check(&entry).unwrap();
    assert_eq!(loaded[0].descriptor.id.as_str(), "test.gain");
    let mut gain = Instance::new(loaded[0], 48_000.0, 64).unwrap();
    assert_eq!(gain.latency(), 0);
    let (input, mut output) = ([0.5f32; 8], [0.0f32; 8]);
    let (inputs, outputs) = ([input.as_ptr()], [output.as_mut_ptr()]);
    assert!(gain.process(&raw(4, &inputs, &outputs, &[], &[2.0])));
    assert_eq!(output, [1.0; 8], "and it works as it did");
}

#[test]
fn a_module_says_what_it_is_for_and_what_each_parameter_does() {
    let help = table::<Gain>().help;
    assert_eq!(help.about.as_str(), "Makes the sound louder or quieter.");
    let params: Vec<&str> = help.params.as_slice().iter().map(|line| line.as_str()).collect();
    assert_eq!(params, ["How many times louder."]);

    let silent = table::<LooksAhead>().help;
    assert!(silent.about.as_str().is_empty() && silent.params.as_slice().is_empty(), "one that says nothing");
}

#[test]
fn a_module_file_from_before_help_pages_still_loads_and_says_nothing_about_itself() {
    // The table of interface 0.4 ended after `latency`. What follows it in the file's memory
    // is not the program's to read: here it is a number that is no help page.
    #[repr(C)]
    struct Table04 {
        descriptor: &'static Descriptor,
        create: unsafe extern "C" fn() -> *mut std::ffi::c_void,
        activate: unsafe extern "C" fn(*mut std::ffi::c_void, f64, u32) -> i32,
        process: unsafe extern "C" fn(*mut std::ffi::c_void, *const RawProcess) -> i32,
        destroy: unsafe extern "C" fn(*mut std::ffi::c_void),
        latency: unsafe extern "C" fn(*mut std::ffi::c_void) -> u32,
        not_part_of_it: usize,
    }
    let now = table::<LooksAhead>();
    let old: &'static Table04 = Box::leak(Box::new(Table04 {
        descriptor: now.descriptor,
        create: now.create,
        activate: now.activate,
        process: now.process,
        destroy: now.destroy,
        latency: now.latency,
        not_part_of_it: 1,
    }));
    let tables: &'static [&'static ModuleTable] =
        Vec::leak(vec![unsafe { std::mem::transmute::<&'static Table04, &'static ModuleTable>(old) }]);
    let entry = Entry { abi_major: ABI_MAJOR, abi_minor: 4, modules: Slice::new(tables) };

    let loaded = host::check(&entry).unwrap();
    assert!(loaded[0].help.about.as_str().is_empty() && loaded[0].help.params.as_slice().is_empty());
    let ahead = Instance::new(loaded[0], 48_000.0, 64).unwrap();
    assert_eq!(ahead.latency(), 64, "and it is as late as it says");
}

/// A source that understands one effect of a note.
struct Chopper;

impl Module for Chopper {
    const DESCRIPTOR: Descriptor = Descriptor::new("test.chopper", "Chopper").outputs(&[Port::stereo("out")]);
    const LISTING: Listing =
        Listing::new(group::SOURCE).effects(&[Effect::new('R', "Reverse", "Plays the note backwards")]);

    fn new() -> Self {
        Chopper
    }

    fn activate(&mut self, _sample_rate: f64, _max_frames: usize) {}

    fn process(&mut self, _: &mut Process) {}
}

#[test]
fn a_module_says_which_group_it_is_listed_in_and_which_effects_of_a_note_it_understands() {
    let listing = table::<Chopper>().listing;
    assert_eq!(listing.group, group::SOURCE);
    let effects: Vec<_> =
        listing.effects.as_slice().iter().map(|e| (e.letter, e.name.as_str(), e.about.as_str())).collect();
    assert_eq!(effects, [('R' as u32, "Reverse", "Plays the note backwards")]);

    // A module that says nothing is listed by its ports, and understands no effects.
    let unsaid = table::<Gain>().listing;
    assert_eq!((unsaid.group, unsaid.effects.as_slice().len()), (group::UNSAID, 0));
}

#[test]
fn a_module_file_from_before_listings_still_loads_and_keeps_its_help_page() {
    // The table of interfaces 0.5 to 0.7 ended after `help`. What follows it in the file's
    // memory is not the program's to read: here it is a number that is no listing.
    #[repr(C)]
    struct Table07 {
        descriptor: &'static Descriptor,
        create: unsafe extern "C" fn() -> *mut std::ffi::c_void,
        activate: unsafe extern "C" fn(*mut std::ffi::c_void, f64, u32) -> i32,
        process: unsafe extern "C" fn(*mut std::ffi::c_void, *const RawProcess) -> i32,
        destroy: unsafe extern "C" fn(*mut std::ffi::c_void),
        latency: unsafe extern "C" fn(*mut std::ffi::c_void) -> u32,
        help: &'static Help,
        not_part_of_it: usize,
    }
    let now = table::<Gain>();
    let old: &'static Table07 = Box::leak(Box::new(Table07 {
        descriptor: now.descriptor,
        create: now.create,
        activate: now.activate,
        process: now.process,
        destroy: now.destroy,
        latency: now.latency,
        help: now.help,
        not_part_of_it: 1,
    }));
    let tables: &'static [&'static ModuleTable] =
        Vec::leak(vec![unsafe { std::mem::transmute::<&'static Table07, &'static ModuleTable>(old) }]);
    let entry = Entry { abi_major: ABI_MAJOR, abi_minor: 7, modules: Slice::new(tables) };

    let loaded = host::check(&entry).unwrap();
    assert_eq!(loaded[0].help.about.as_str(), "Makes the sound louder or quieter.");
    assert_eq!((loaded[0].listing.group, loaded[0].listing.effects.as_slice().len()), (group::UNSAID, 0));
}

/// Turns the sound down by half, and has a full view of its own: an envelope, a meter for
/// how loud its input is, and two presets.
struct Shaper;

impl Module for Shaper {
    const DESCRIPTOR: Descriptor = Descriptor::new("test.shaper", "Shaper")
        .inputs(&[Port::stereo("in")])
        .outputs(&[Port::stereo("out")])
        .params(&[
            Param::new("attack", "ms", 1.0, 1000.0, 10.0),
            Param::new("decay", "ms", 1.0, 1000.0, 100.0),
            Param::new("sustain", "", 0.0, 1.0, 0.5),
            Param::new("release", "ms", 1.0, 1000.0, 200.0),
        ]);
    // The last part is two boxes that change places with a switch, if setting 2 were one:
    // in its first position the second box feeds the first, which is heard.
    const PARTS: &'static [Part] = &[
        Part::envelope("shape", &[0, 1, 2, 3]),
        Part::meter("input", "dB", 60.0),
        Part::arrangement("joined", &[2, 2, 0b10 | part::HEARD, 0, 0, 0b01 | part::HEARD]),
    ];
    const PRESETS: &'static [Preset] =
        &[Preset::new("Short", &[Set::new(1, 20.0), Set::new(3, 30.0)]), Preset::new("Long", &[Set::new(3, 900.0)])];

    fn new() -> Self {
        Shaper
    }

    fn activate(&mut self, _sample_rate: f64, _max_frames: usize) {}

    fn process(&mut self, p: &mut Process) {
        let loudest = p.inputs.port(0).iter().fold(0f32, |loudest, sample| loudest.max(sample.abs()));
        // Where the program shows no meters, there is none to write.
        if let Some(meter) = p.meters.first_mut() {
            *meter = loudest;
        }
        for (out, sample) in p.outputs.port(0).iter_mut().zip(p.inputs.port(0)) {
            *out = sample * 0.5;
        }
    }
}

#[test]
fn a_module_names_the_ready_made_parts_of_its_full_view() {
    let parts = table::<Shaper>().parts.as_slice();
    assert_eq!(
        (parts[0].kind, parts[0].name.as_str(), parts[0].params.as_slice()),
        (part::ENVELOPE, "shape", &[0, 1, 2, 3][..])
    );
    assert_eq!((parts[1].kind, parts[1].name.as_str()), (part::METER, "input"));
    assert_eq!((parts[1].unit.as_str(), parts[1].full), ("dB", 60.0));
    assert_eq!((parts[2].kind, parts[2].params.as_slice().len()), (part::ARRANGEMENT, 2 + 2 * 2));
    assert!(table::<Gain>().parts.as_slice().is_empty(), "a module that names none has its knobs and nothing else");
}

#[test]
fn a_module_comes_with_presets_that_name_the_settings_they_change() {
    let presets = table::<Shaper>().presets.as_slice();
    let names: Vec<&str> = presets.iter().map(|preset| preset.name.as_str()).collect();
    assert_eq!(names, ["Short", "Long"]);
    let short: Vec<(u32, f32)> = presets[0].sets.as_slice().iter().map(|set| (set.param, set.value)).collect();
    assert_eq!(short, [(1, 20.0), (3, 30.0)]);
    assert!(table::<Gain>().presets.as_slice().is_empty());
}

#[test]
fn a_module_writes_what_its_meter_reads_where_the_program_shows_meters() {
    let mut shaper = Instance::new(table::<Shaper>(), 48_000.0, 64).unwrap();
    let (input, mut output) = ([0.25, -0.75, 0.5, 0.5], [0.0; 4]);
    let (inputs, outputs) = ([input.as_ptr()], [output.as_mut_ptr()]);
    let mut meters = [0.0];
    let chunk =
        RawProcess { meters: meters.as_mut_ptr(), ..raw(2, &inputs, &outputs, &[], &[10.0, 100.0, 0.5, 200.0]) };
    assert!(shaper.process(&chunk));
    assert_eq!(meters, [0.75], "the loudest sample of the chunk");

    // A program that shows no meters hands over none, and the module still works.
    assert!(shaper.process(&raw(2, &inputs, &outputs, &[], &[10.0, 100.0, 0.5, 200.0])));
    assert_eq!(output, [0.125, -0.375, 0.25, 0.25]);
}

#[test]
fn a_module_file_from_before_parts_and_presets_still_loads_and_keeps_its_listing() {
    // The table of interface 0.8 ended after `listing`. What follows it in the file's memory
    // is not the program's to read: here it is a number that is no list of parts.
    #[repr(C)]
    struct Table08 {
        descriptor: &'static Descriptor,
        create: unsafe extern "C" fn() -> *mut std::ffi::c_void,
        activate: unsafe extern "C" fn(*mut std::ffi::c_void, f64, u32) -> i32,
        process: unsafe extern "C" fn(*mut std::ffi::c_void, *const RawProcess) -> i32,
        destroy: unsafe extern "C" fn(*mut std::ffi::c_void),
        latency: unsafe extern "C" fn(*mut std::ffi::c_void) -> u32,
        help: &'static Help,
        listing: &'static Listing,
        not_part_of_it: [usize; 4],
    }
    let now = table::<Chopper>();
    let old: &'static Table08 = Box::leak(Box::new(Table08 {
        descriptor: now.descriptor,
        create: now.create,
        activate: now.activate,
        process: now.process,
        destroy: now.destroy,
        latency: now.latency,
        help: now.help,
        listing: now.listing,
        not_part_of_it: [1, 7, 1, 7],
    }));
    let tables: &'static [&'static ModuleTable] =
        Vec::leak(vec![unsafe { std::mem::transmute::<&'static Table08, &'static ModuleTable>(old) }]);
    let entry = Entry { abi_major: ABI_MAJOR, abi_minor: 8, modules: Slice::new(tables) };

    let loaded = host::check(&entry).unwrap();
    assert_eq!(loaded[0].listing.group, group::SOURCE);
    assert_eq!(loaded[0].listing.effects.as_slice().len(), 1);
    assert_eq!((loaded[0].parts.as_slice().len(), loaded[0].presets.as_slice().len()), (0, 0));
}

#[test]
fn a_module_says_in_its_listing_that_it_has_no_use_for_patterns() {
    assert_eq!(Listing::new(group::SYNTH).no_patterns, 0, "a module has a use for them unless it says so");
    assert_eq!(Listing::new(group::VISUALIZER).no_patterns().no_patterns, 1);
}

#[test]
fn a_module_file_from_before_a_listing_said_more_still_loads_and_has_a_use_for_patterns() {
    // The listing of interface 0.39 ended after `effects`. Here a number that is not 0 follows it.
    #[repr(C)]
    struct Listing39 {
        group: u32,
        effects: Slice<Effect>,
        not_part_of_it: u32,
    }
    let listing: &'static Listing39 =
        Box::leak(Box::new(Listing39 { group: group::SOURCE, effects: Slice::new(&[]), not_part_of_it: 7 }));
    let now = table::<LooksAhead>();
    let old: &'static ModuleTable = Box::leak(Box::new(ModuleTable {
        descriptor: now.descriptor,
        create: now.create,
        activate: now.activate,
        process: now.process,
        destroy: now.destroy,
        latency: now.latency,
        help: now.help,
        listing: unsafe { std::mem::transmute::<&'static Listing39, &'static Listing>(listing) },
        parts: Slice::new(&[]),
        presets: Slice::new(&[]),
        hosted: None,
    }));
    let tables: &'static [&'static ModuleTable] = Vec::leak(vec![old]);
    let entry = Entry { abi_major: ABI_MAJOR, abi_minor: 39, modules: Slice::new(tables) };

    let loaded = host::check(&entry).unwrap();
    assert_eq!((loaded[0].listing.group, loaded[0].listing.no_patterns), (group::SOURCE, 0));
    assert_eq!(Instance::new(loaded[0], 48_000.0, 64).unwrap().latency(), 64, "it is the same module");
    assert!(
        std::ptr::eq(host::check(&entry).unwrap()[0], loaded[0]),
        "what plays goes on when the folder is read again"
    );
}

#[test]
fn a_module_file_from_before_plugins_still_loads_and_has_the_same_modules_when_it_is_read_again() {
    // The table of interface 0.24 ended after `presets`. Here a number follows it.
    #[repr(C)]
    struct Table24 {
        descriptor: &'static Descriptor,
        create: unsafe extern "C" fn() -> *mut std::ffi::c_void,
        activate: unsafe extern "C" fn(*mut std::ffi::c_void, f64, u32) -> i32,
        process: unsafe extern "C" fn(*mut std::ffi::c_void, *const RawProcess) -> i32,
        destroy: unsafe extern "C" fn(*mut std::ffi::c_void),
        latency: unsafe extern "C" fn(*mut std::ffi::c_void) -> u32,
        help: &'static Help,
        listing: &'static Listing,
        parts: Slice<Part>,
        presets: Slice<Preset>,
        not_part_of_it: usize,
    }
    let now = table::<LooksAhead>();
    let old: &'static Table24 = Box::leak(Box::new(Table24 {
        descriptor: now.descriptor,
        create: now.create,
        activate: now.activate,
        process: now.process,
        destroy: now.destroy,
        latency: now.latency,
        help: now.help,
        listing: now.listing,
        parts: Slice::new(&[]),
        presets: Slice::new(&[]),
        not_part_of_it: 1,
    }));
    let tables: &'static [&'static ModuleTable] =
        Vec::leak(vec![unsafe { std::mem::transmute::<&'static Table24, &'static ModuleTable>(old) }]);
    let entry = Entry { abi_major: ABI_MAJOR, abi_minor: 24, modules: Slice::new(tables) };

    let loaded = host::check(&entry).unwrap();
    assert!(loaded[0].hosted.is_none());
    assert_eq!(Instance::new(loaded[0], 48_000.0, 64).unwrap().latency(), 64);
    assert!(
        std::ptr::eq(host::check(&entry).unwrap()[0], loaded[0]),
        "what plays goes on when the folder is read again"
    );
}
