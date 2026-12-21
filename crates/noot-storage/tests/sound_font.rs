//! Reading SoundFont files: the instruments in a file, and the sound and the zones of one.

mod common;

use common::sound_font::{ATTENUATION, LAYER, Made, SAMPLE, tiny, wave};
use noot_module_api::zone;
use noot_storage::sf2::{Instrument, SoundFont};
use std::io::Cursor;

fn read(bytes: Vec<u8>) -> (SoundFont, Cursor<Vec<u8>>) {
    let mut file = Cursor::new(bytes);
    (SoundFont::read(&mut file).unwrap(), file)
}

/// The sound of an instrument of the file the tests use, by its name, and its zones.
fn instrument(name: &str) -> (noot_core::Sample, Vec<Vec<f64>>) {
    let (font, mut file) = read(tiny().bytes());
    let number = font.instruments().position(|instrument| instrument.name == name).unwrap();
    let (sound, zones) = font.instrument(&mut file, number).unwrap();
    (sound, zones.chunks(zone::FIELDS).map(|zone| zone.to_vec()).collect())
}

#[test]
fn the_instruments_of_a_file_are_listed_by_name_in_the_order_of_bank_and_number() {
    let (font, _) = read(tiny().bytes());
    let listed: Vec<(u16, u16, &str)> = font.instruments().map(|i| (i.bank, i.number, i.name.as_str())).collect();
    assert_eq!(listed, [(0, 0, "Tone"), (0, 1, "Quiet tone"), (0, 2, "Soft and loud"), (128, 0, "Kit")]);
    assert_eq!(font.instruments().next(), Some(&Instrument { name: "Tone".into(), bank: 0, number: 0 }));
}

#[test]
fn an_instrument_is_read_as_one_sample_with_a_zone_for_each_part_of_it() {
    let (sound, zones) = instrument("Tone");
    // Low and then High, one after the other, as numbers from -1 to 1.
    assert_eq!((sound.channels, sound.bits, sound.frames()), (1, 16, 2200 + 4400));
    let as_written: Vec<f32> = wave(2200, 100).iter().chain(&wave(4400, 50)).map(|x| *x as f32 / 32768.0).collect();
    assert_eq!(sound.data, as_written);

    let part = |zone: &[f64], fields: &[usize]| fields.iter().map(|field| zone[*field]).collect::<Vec<f64>>();
    let (low, high) = (&zones[0], &zones[1]);
    assert_eq!(zones.len(), 2);
    assert_eq!(part(low, &[zone::KEY_LOW, zone::KEY_HIGH]), [0.0, 69.0]);
    assert_eq!(part(high, &[zone::KEY_LOW, zone::KEY_HIGH]), [70.0, 127.0]);
    // Where each is in the sound of the instrument, and the part of it that goes round.
    let places = [zone::START, zone::END, zone::LOOP_START, zone::LOOP_END];
    assert_eq!(part(low, &places), [0.0, 2200.0, 200.0, 2200.0]);
    assert_eq!(part(high, &places), [2200.0, 6600.0, 2600.0, 6600.0]);
    assert_eq!((low[zone::LOOP], high[zone::LOOP]), (zone::LOOPS, zone::LOOPS));
    // The rate and the note each was recorded at.
    assert_eq!(part(low, &[zone::RATE, zone::ROOT]), [22_000.0, 57.0]);
    assert_eq!(part(high, &[zone::RATE, zone::ROOT]), [44_000.0, 81.0]);
    // The first zone of the layer names no sample: what it sets holds for both.
    let release = zone::VOLUME + zone::RELEASE;
    assert_eq!((low[release], high[release]), (0.25, 0.25), "1200 cents of time less is half as long");
}

#[test]
fn a_zone_starts_from_the_values_the_format_gives_for_what_the_file_leaves_out() {
    let (_, zones) = instrument("Tone");
    let low = &zones[0];
    assert_eq!((low[zone::VELOCITY_LOW], low[zone::VELOCITY_HIGH]), (0.0, 127.0), "every velocity");
    assert_eq!((low[zone::TUNE], low[zone::SCALE]), (0.0, 100.0), "in tune, a semitone to the key");
    assert_eq!((low[zone::FIXED_KEY], low[zone::FIXED_VELOCITY]), (-1.0, -1.0));
    assert_eq!((low[zone::GAIN], low[zone::PAN], low[zone::EXCLUSIVE]), (1.0, 0.0, 0.0));
    // The volume comes straight up, in a thousandth of a second, and is held at full level.
    let volume = |field: usize| low[zone::VOLUME + field];
    assert_eq!((volume(zone::DELAY), volume(zone::HOLD), volume(zone::SUSTAIN)), (0.0, 0.0, 1.0));
    assert!((volume(zone::ATTACK) - 0.001).abs() < 0.0001 && (volume(zone::DECAY) - 0.001).abs() < 0.0001);
    // The filter is open, and nothing moves the pitch.
    assert_eq!((low[zone::CUTOFF], low[zone::RESONANCE]), (13_500.0, 0.0));
    assert_eq!((low[zone::VIBRATO_TO_PITCH], low[zone::LFO_TO_PITCH], low[zone::SWEEP_TO_PITCH]), (0.0, 0.0, 0.0));
    assert!((low[zone::VIBRATO_RATE] - 8.176).abs() < 0.001, "the slow waves go round 8 times a second");
}

#[test]
fn what_an_instrument_sets_is_added_to_what_its_layer_sets() {
    let (_, zones) = instrument("Quiet tone");
    // 250 tenths of a decibel, of which the format takes four tenths: 10 dB down.
    let ten_db_down = 10f64.powf(-10.0 / 20.0);
    assert!(zones.iter().all(|zone| (zone[zone::GAIN] - ten_db_down).abs() < 1e-9), "{:?}", zones[0][zone::GAIN]);
    assert_eq!(zones.len(), 2, "and the two zones of the layer are still there");
}

#[test]
fn zones_can_be_split_by_velocity_and_can_be_in_a_class_that_cuts() {
    let (_, zones) = instrument("Soft and loud");
    let velocities: Vec<(f64, f64)> = zones.iter().map(|z| (z[zone::VELOCITY_LOW], z[zone::VELOCITY_HIGH])).collect();
    assert_eq!(velocities, [(0.0, 63.0), (64.0, 127.0)]);

    let (sound, zones) = instrument("Kit");
    assert_eq!(sound.frames(), 2200, "only the sample the instrument plays is read");
    assert_eq!((zones[0][zone::EXCLUSIVE], zones[0][zone::LOOP]), (1.0, zone::PLAYS_ONCE));
}

#[test]
fn a_sample_that_two_zones_play_is_read_once() {
    let mut made = tiny();
    made.layers[0].1.push(vec![(SAMPLE, 0)]);
    let (font, mut file) = read(made.bytes());
    let (sound, zones) = font.instrument(&mut file, 0).unwrap();
    assert_eq!((sound.frames(), zones.len() / zone::FIELDS), (2200 + 4400, 3));
    assert_eq!(zones[2 * zone::FIELDS + zone::START], 0.0, "the third zone plays the sound the first one plays");
}

#[test]
fn a_file_that_is_not_a_soundfont_is_refused_and_so_is_one_that_is_cut_short() {
    let refused = |bytes: Vec<u8>| SoundFont::read(&mut Cursor::new(bytes)).err();
    let not_one = Some("not a SoundFont file that can be read".to_string());
    assert_eq!(refused(Vec::new()), not_one);
    assert_eq!(refused(b"RIFF\x24\0\0\0WAVEfmt ".to_vec()), not_one);
    let whole = tiny().bytes();
    assert_eq!(refused(whole[..whole.len() / 2].to_vec()), not_one, "the tables are at the end of the file");

    // An instrument whose layer is not in the file plays nothing.
    let mut made = tiny();
    made.instruments.push(("Lost", 0, 9, vec![vec![(LAYER, 40)]]));
    let (font, mut file) = read(made.bytes());
    let lost = font.instruments().position(|instrument| instrument.name == "Lost").unwrap();
    assert_eq!(
        font.instrument(&mut file, lost).err(),
        Some("the instrument plays no sound that is in the file".into())
    );
    assert!(font.instrument(&mut file, 99).is_err(), "and there is no instrument 99");
}

#[test]
fn an_empty_file_of_the_right_kind_has_no_instruments_to_list() {
    let nothing = Made::default().bytes();
    assert!(SoundFont::read(&mut Cursor::new(nothing)).is_err());
    let _ = ATTENUATION;
}
