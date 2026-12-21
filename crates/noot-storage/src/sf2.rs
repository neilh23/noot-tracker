//! Reading SoundFont 2 files (.sf2): the instruments in a file by name, and the sound of
//! one of them as one sample with the zones that say how its parts are played.
//!
//! A SoundFont file has presets, which are what a player lists as instruments. A preset
//! plays one or more layers (the file calls them instruments), and a layer has zones: each
//! plays one sample for some notes and velocities. What a zone does is written as
//! generators: a number that says which setting, and an amount.

use noot_core::Sample;
use noot_module_api::zone;
use std::io::{Read, Seek, SeekFrom};
use std::ops::Range;

/// An instrument of a SoundFont file, as a player lists it.
#[derive(Clone, Debug, PartialEq)]
pub struct Instrument {
    pub name: String,
    pub bank: u16,
    pub number: u16,
}

/// The tables of a SoundFont file. The sound itself stays in the file until an instrument
/// is read.
pub struct SoundFont {
    /// Where the sound starts in the file, and how many frames of it there are.
    sound: (u64, u64),
    /// Each instrument with its bags, in the order of bank and number.
    presets: Vec<(Instrument, Range<usize>)>,
    preset_bags: Vec<usize>,
    preset_generators: Vec<Generator>,
    /// The bags of each layer.
    layers: Vec<Range<usize>>,
    layer_bags: Vec<usize>,
    layer_generators: Vec<Generator>,
    headers: Vec<Header>,
}

/// What the file says of one sample: where it is in the sound of the file, in frames, where
/// it goes round, and the note it was recorded at.
struct Header {
    start: u32,
    end: u32,
    loop_start: u32,
    loop_end: u32,
    rate: u32,
    pitch: u8,
    /// In cents.
    correction: i8,
    kind: u16,
}

/// A generator: its number, and its amount as the two bytes of the file.
type Generator = (u16, [u8; 2]);
/// The amount of each generator that a zone sets, by the number of the generator.
type Set = [Option<[u8; 2]>; GENERATORS];
const GENERATORS: usize = 59;

/// The numbers of the generators that are read.
mod generator {
    pub const START: usize = 0;
    pub const END: usize = 1;
    pub const LOOP_START: usize = 2;
    pub const LOOP_END: usize = 3;
    pub const START_COARSE: usize = 4;
    pub const LFO_TO_PITCH: usize = 5;
    pub const VIBRATO_TO_PITCH: usize = 6;
    pub const SWEEP_TO_PITCH: usize = 7;
    pub const CUTOFF: usize = 8;
    pub const RESONANCE: usize = 9;
    pub const LFO_TO_CUTOFF: usize = 10;
    pub const SWEEP_TO_CUTOFF: usize = 11;
    pub const END_COARSE: usize = 12;
    pub const LFO_TO_VOLUME: usize = 13;
    pub const PAN: usize = 17;
    pub const LFO_DELAY: usize = 21;
    pub const LFO_RATE: usize = 22;
    pub const VIBRATO_DELAY: usize = 23;
    pub const VIBRATO_RATE: usize = 24;
    /// The six times of the second envelope, which sweeps the pitch and the filter, and
    /// then how the key changes its hold and its decay.
    pub const SWEEP: usize = 25;
    /// The same eight for the envelope of the volume.
    pub const VOLUME: usize = 33;
    pub const LAYER: usize = 41;
    pub const KEY_RANGE: usize = 43;
    pub const VELOCITY_RANGE: usize = 44;
    pub const LOOP_START_COARSE: usize = 45;
    pub const KEY: usize = 46;
    pub const VELOCITY: usize = 47;
    pub const ATTENUATION: usize = 48;
    pub const LOOP_END_COARSE: usize = 50;
    pub const COARSE_TUNE: usize = 51;
    pub const FINE_TUNE: usize = 52;
    pub const SAMPLE: usize = 53;
    pub const SAMPLE_MODES: usize = 54;
    pub const SCALE_TUNING: usize = 56;
    pub const EXCLUSIVE: usize = 57;
    pub const ROOT_KEY: usize = 58;

    /// A preset adds to what a layer sets. These are set by a layer alone.
    pub const OF_A_LAYER_ALONE: [usize; 13] = [
        START,
        END,
        LOOP_START,
        LOOP_END,
        START_COARSE,
        END_COARSE,
        LOOP_START_COARSE,
        LOOP_END_COARSE,
        KEY,
        VELOCITY,
        SAMPLE_MODES,
        EXCLUSIVE,
        ROOT_KEY,
    ];

    /// The amount of a generator that no zone sets.
    pub fn unset(generator: usize) -> i32 {
        match generator {
            CUTOFF => 13_500,
            // The shortest time there is: about a thousandth of a second.
            LFO_DELAY | VIBRATO_DELAY => -12_000,
            25..=28 | 30 | 33..=36 | 38 => -12_000,
            KEY | VELOCITY | ROOT_KEY => -1,
            SCALE_TUNING => 100,
            _ => 0,
        }
    }
}

/// A sample that is in the hardware of a sound card, and not in the file.
const IN_ROM: u16 = 0x8000;
/// The most sound one instrument can have, in frames: about 38 minutes.
const MOST_FRAMES: usize = 100_000_000;
const NOT_ONE: &str = "not a SoundFont file that can be read";

fn bytes<R: Read>(file: &mut R, count: usize) -> Result<Vec<u8>, String> {
    let mut read = Vec::new();
    file.take(count as u64).read_to_end(&mut read).map_err(|e| e.to_string())?;
    if read.len() < count { Err(NOT_ONE.into()) } else { Ok(read) }
}

fn number(bytes: &[u8], at: usize) -> usize {
    u16::from_le_bytes([bytes[at], bytes[at + 1]]) as usize
}

fn long(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

/// The name at the start of a record: up to 20 letters, and then zeros.
fn name(record: &[u8]) -> String {
    let end = record[..20].iter().position(|byte| *byte == 0).unwrap_or(20);
    String::from_utf8_lossy(&record[..end]).trim().to_string()
}

/// The records of one table of a list: the table is a name of four letters, a length, and
/// then its records, each of the same length.
fn table<'a>(list: &'a [u8], named: &[u8; 4], record: usize) -> Vec<&'a [u8]> {
    let mut at = 0;
    while at + 8 <= list.len() {
        let size = long(list, at + 4) as usize;
        let end = (at + 8 + size).min(list.len());
        if &list[at..at + 4] == named {
            return list[at + 8..end].chunks_exact(record).collect();
        }
        // A table of an odd length has one more byte after it.
        at = end + size % 2;
    }
    Vec::new()
}

/// What each of these bags sets. A bag is a zone: its generators run from the number the
/// bag holds up to the number the next bag holds.
fn sets(bags: &[usize], generators: &[Generator], which: Range<usize>) -> Vec<Set> {
    let set = |bag: usize| {
        let mut set: Set = [None; GENERATORS];
        for (generator, amount) in generators.get(*bags.get(bag)?..*bags.get(bag + 1)?)? {
            if let Some(place) = set.get_mut(*generator as usize) {
                *place = Some(*amount);
            }
        }
        Some(set)
    };
    which.filter_map(set).collect()
}

/// A zone with what holds for every zone beside it: its own amounts come first.
fn over(every: &Set, own: &Set) -> Set {
    std::array::from_fn(|generator| own[generator].or(every[generator]))
}

/// The lowest and the highest of a range of keys or velocities: all of them, if none is set.
fn span(amount: Option<[u8; 2]>) -> (u8, u8) {
    amount.map_or((0, 127), |[low, high]| (low, high.min(127)))
}

fn signed(amount: [u8; 2]) -> i32 {
    i16::from_le_bytes(amount) as i32
}

/// One zone of an instrument, worked out: the keys and velocities it plays for, the header
/// of its sample, and the amount of each generator.
struct Zone {
    key: (u8, u8),
    velocity: (u8, u8),
    header: usize,
    amounts: [i32; GENERATORS],
}

impl SoundFont {
    /// Reads the tables of a SoundFont file.
    pub fn read<R: Read + Seek>(file: &mut R) -> Result<Self, String> {
        let failed = |e: std::io::Error| e.to_string();
        let start = bytes(file, 12)?;
        if &start[..4] != b"RIFF" || &start[8..] != b"sfbk" {
            return Err(NOT_ONE.into());
        }
        // The file is a row of lists. The sound is in the list "sdta", in its part "smpl",
        // and is left where it is. The tables are the list "pdta".
        let (mut sound, mut tables) = ((0, 0), Vec::new());
        while let Ok(head) = bytes(file, 8) {
            let size = long(&head, 4) as u64;
            let from = file.stream_position().map_err(failed)?;
            if &head[..4] == b"LIST" && size >= 4 {
                let kind = bytes(file, 4)?;
                if kind == b"pdta" && size < 1 << 28 {
                    tables = bytes(file, size as usize - 4)?;
                }
                let mut at = from + 4;
                while kind == b"sdta" && at + 8 <= from + size {
                    file.seek(SeekFrom::Start(at)).map_err(failed)?;
                    let part = bytes(file, 8)?;
                    let length = long(&part, 4) as u64;
                    if &part[..4] == b"smpl" {
                        sound = (at + 8, length / 2);
                    }
                    at += 8 + length + length % 2;
                }
            }
            file.seek(SeekFrom::Start(from + size + size % 2)).map_err(failed)?;
        }

        let bags = |named| table(&tables, named, 4).iter().map(|bag| number(bag, 0)).collect::<Vec<usize>>();
        let generators = |named| -> Vec<Generator> {
            table(&tables, named, 4).iter().map(|g| (number(g, 0) as u16, [g[2], g[3]])).collect()
        };
        // The last record of a table only says where the bags of the one before it end.
        let mut presets: Vec<(Instrument, Range<usize>)> = table(&tables, b"phdr", 38)
            .windows(2)
            .map(|pair| {
                let (number, bank) = (number(pair[0], 20) as u16, number(pair[0], 22) as u16);
                (Instrument { name: name(pair[0]), bank, number }, self::number(pair[0], 24)..self::number(pair[1], 24))
            })
            .collect();
        presets.sort_by_key(|(instrument, _)| (instrument.bank, instrument.number));
        let layers: Vec<Range<usize>> =
            table(&tables, b"inst", 22).windows(2).map(|pair| number(pair[0], 20)..number(pair[1], 20)).collect();
        let headers = table(&tables, b"shdr", 46).into_iter().map(|record| Header {
            start: long(record, 20),
            end: long(record, 24),
            loop_start: long(record, 28),
            loop_end: long(record, 32),
            rate: long(record, 36),
            pitch: record[40],
            correction: record[41] as i8,
            kind: number(record, 44) as u16,
        });
        if presets.is_empty() || sound.1 == 0 {
            return Err(NOT_ONE.into());
        }
        Ok(Self {
            sound,
            presets,
            preset_bags: bags(b"pbag"),
            preset_generators: generators(b"pgen"),
            layers,
            layer_bags: bags(b"ibag"),
            layer_generators: generators(b"igen"),
            headers: headers.collect(),
        })
    }

    /// The instruments of the file, in the order of bank and number.
    pub fn instruments(&self) -> impl Iterator<Item = &Instrument> {
        self.presets.iter().map(|(instrument, _)| instrument)
    }

    /// The zones of an instrument. A zone of the preset names a layer, and adds to what
    /// each zone of that layer sets. The first zone of a preset, if it names no layer, holds
    /// for every zone of the preset, and the same goes for the first zone of a layer that
    /// names no sample.
    fn zones(&self, instrument: usize) -> Vec<Zone> {
        let Some((_, bags)) = self.presets.get(instrument) else { return Vec::new() };
        let (mut zones, mut every_outer) = (Vec::new(), [None; GENERATORS]);
        let outers = sets(&self.preset_bags, &self.preset_generators, bags.clone());
        for (n, outer) in outers.iter().enumerate() {
            let Some(layer) = outer[generator::LAYER].map(|amount| u16::from_le_bytes(amount) as usize) else {
                if n == 0 {
                    every_outer = *outer;
                }
                continue;
            };
            let outer = over(&every_outer, outer);
            let Some(bags) = self.layers.get(layer) else { continue };
            let mut every_inner = [None; GENERATORS];
            let inners = sets(&self.layer_bags, &self.layer_generators, bags.clone());
            for (m, inner) in inners.iter().enumerate() {
                let Some(header) = inner[generator::SAMPLE].map(|amount| u16::from_le_bytes(amount) as usize) else {
                    if m == 0 {
                        every_inner = *inner;
                    }
                    continue;
                };
                let inner = over(&every_inner, inner);
                let both = |range: usize| {
                    let (inner, outer) = (span(inner[range]), span(outer[range]));
                    (inner.0.max(outer.0), inner.1.min(outer.1))
                };
                let (key, velocity) = (both(generator::KEY_RANGE), both(generator::VELOCITY_RANGE));
                if key.0 > key.1 || velocity.0 > velocity.1 {
                    continue;
                }
                let amounts = std::array::from_fn(|g| {
                    let added = outer[g].filter(|_| !generator::OF_A_LAYER_ALONE.contains(&g)).map_or(0, signed);
                    inner[g].map_or(generator::unset(g), signed) + added
                });
                zones.push(Zone { key, velocity, header, amounts });
            }
        }
        zones
    }

    /// The sound of one instrument: the samples it plays, one after another in one sample,
    /// and its zones, `zone::FIELDS` numbers each.
    pub fn instrument<R: Read + Seek>(&self, file: &mut R, instrument: usize) -> Result<(Sample, Vec<f64>), String> {
        let (mut data, mut zones) = (Vec::new(), Vec::new());
        // The header of each sample that has been read, and where its sound starts in `data`.
        let mut placed: Vec<(usize, usize)> = Vec::new();
        for found in self.zones(instrument) {
            let Some(header) = self.headers.get(found.header) else { continue };
            let in_the_file = header.start < header.end && header.end as u64 <= self.sound.1;
            if !in_the_file || header.kind & IN_ROM != 0 {
                continue;
            }
            let at = match placed.iter().find(|(read, _)| *read == found.header) {
                Some((_, at)) => *at,
                None => {
                    let frames = (header.end - header.start) as usize;
                    if data.len() + frames > MOST_FRAMES {
                        return Err("the instrument has more sound than can be loaded".into());
                    }
                    file.seek(SeekFrom::Start(self.sound.0 + 2 * header.start as u64)).map_err(|e| e.to_string())?;
                    let read = bytes(file, 2 * frames)?;
                    placed.push((found.header, data.len()));
                    data.extend(read.as_chunks::<2>().0.iter().map(|b| i16::from_le_bytes(*b) as f32 / 32768.0));
                    data.len() - frames
                }
            };
            zones.extend(numbers(&found, header, at));
        }
        if zones.is_empty() {
            return Err("the instrument plays no sound that is in the file".into());
        }
        Ok((Sample { channels: 1, rate: 44_100.0, bits: 16, data, state: Vec::new() }, zones))
    }
}

/// A zone as the numbers a module is given: times in seconds, levels as gains, and places
/// in frames from the start of the sound of the instrument, where the sample of this zone
/// starts at `at`.
fn numbers(found: &Zone, header: &Header, at: usize) -> [f64; zone::FIELDS] {
    use generator::*;
    let amount = |generator: usize, low: i32, high: i32| found.amounts[generator].clamp(low, high) as f64;
    // A place in the sample: where the header has it, moved by two generators, a fine one
    // and a coarse one that counts 32768 frames at a time.
    let length = (header.end - header.start) as i64;
    let place = |in_header: u32, fine: usize, coarse: usize| {
        let moved = found.amounts[fine] as i64 + 32_768 * found.amounts[coarse] as i64;
        (at as i64 + (in_header as i64 - header.start as i64 + moved).clamp(0, length)) as f64
    };
    // A time is written in cents: 1200 more is twice as long, and 0 is one second.
    let seconds = |generator: usize, most: i32| 2f64.powf(amount(generator, -12_000, most) / 1200.0);
    // A delay or a hold of the shortest time there is, is none at all.
    let wait = |generator: usize| if found.amounts[generator] <= -12_000 { 0.0 } else { seconds(generator, 5000) };
    // A level is written as how far it is turned down, in tenths of a decibel.
    let gain = |tenths: f64| 10f64.powf(-tenths / 200.0);
    let hz = |generator: usize| 8.176 * 2f64.powf(amount(generator, -16_000, 4500) / 1200.0);
    let if_set =
        |generator: usize| if (0..=127).contains(&found.amounts[generator]) { found.amounts[generator] } else { -1 };

    let mut z = [0.0; zone::FIELDS];
    z[zone::KEY_LOW] = found.key.0 as f64;
    z[zone::KEY_HIGH] = found.key.1 as f64;
    z[zone::VELOCITY_LOW] = found.velocity.0 as f64;
    z[zone::VELOCITY_HIGH] = found.velocity.1 as f64;
    z[zone::START] = place(header.start, START, START_COARSE);
    z[zone::END] = place(header.end, END, END_COARSE);
    z[zone::LOOP_START] = place(header.loop_start, LOOP_START, LOOP_START_COARSE);
    z[zone::LOOP_END] = place(header.loop_end, LOOP_END, LOOP_END_COARSE);
    let goes_round = z[zone::START] <= z[zone::LOOP_START]
        && z[zone::LOOP_START] + 1.0 < z[zone::LOOP_END]
        && z[zone::LOOP_END] <= z[zone::END];
    z[zone::LOOP] = match found.amounts[SAMPLE_MODES] & 3 {
        1 if goes_round => zone::LOOPS,
        3 if goes_round => zone::LOOPS_WHILE_HELD,
        _ => zone::PLAYS_ONCE,
    };
    z[zone::RATE] = if header.rate == 0 { 44_100.0 } else { header.rate as f64 };
    z[zone::ROOT] = match if_set(ROOT_KEY) {
        -1 if header.pitch <= 127 => header.pitch as f64,
        -1 => 60.0,
        key => key as f64,
    };
    z[zone::TUNE] = 100.0 * amount(COARSE_TUNE, -120, 120) + amount(FINE_TUNE, -99, 99) + header.correction as f64;
    z[zone::SCALE] = amount(SCALE_TUNING, 0, 1200);
    z[zone::FIXED_KEY] = if_set(KEY) as f64;
    z[zone::FIXED_VELOCITY] = if_set(VELOCITY) as f64;
    // The hardware the format was made for turned a sound down by four tenths of what the
    // file says, and files are made to sound right with that.
    z[zone::GAIN] = gain(0.4 * amount(ATTENUATION, 0, 1440));
    z[zone::PAN] = amount(PAN, -500, 500) / 500.0;
    z[zone::EXCLUSIVE] = amount(EXCLUSIVE, 0, 127);

    for (first, to) in [(VOLUME, zone::VOLUME), (SWEEP, zone::SWEEP)] {
        z[to + zone::DELAY] = wait(first);
        z[to + zone::ATTACK] = seconds(first + 1, 8000);
        z[to + zone::HOLD] = wait(first + 2);
        z[to + zone::DECAY] = seconds(first + 3, 8000);
        z[to + zone::RELEASE] = seconds(first + 5, 8000);
        z[to + zone::KEY_TO_HOLD] = amount(first + 6, -1200, 1200);
        z[to + zone::KEY_TO_DECAY] = amount(first + 7, -1200, 1200);
    }
    // The volume is held at a level that is so far down. The sweep is held at a share of
    // its top, written as how many thousandths are taken off.
    z[zone::VOLUME + zone::SUSTAIN] = gain(amount(VOLUME + 4, 0, 1440));
    z[zone::SWEEP + zone::SUSTAIN] = 1.0 - amount(SWEEP + 4, 0, 1000) / 1000.0;
    z[zone::SWEEP_TO_PITCH] = amount(SWEEP_TO_PITCH, -12_000, 12_000);
    z[zone::SWEEP_TO_CUTOFF] = amount(SWEEP_TO_CUTOFF, -12_000, 12_000);

    z[zone::CUTOFF] = amount(CUTOFF, 1500, 13_500);
    z[zone::RESONANCE] = amount(RESONANCE, 0, 960) / 10.0;
    z[zone::VIBRATO_DELAY] = wait(VIBRATO_DELAY);
    z[zone::VIBRATO_RATE] = hz(VIBRATO_RATE);
    z[zone::VIBRATO_TO_PITCH] = amount(VIBRATO_TO_PITCH, -12_000, 12_000);
    z[zone::LFO_DELAY] = wait(LFO_DELAY);
    z[zone::LFO_RATE] = hz(LFO_RATE);
    z[zone::LFO_TO_PITCH] = amount(LFO_TO_PITCH, -12_000, 12_000);
    z[zone::LFO_TO_CUTOFF] = amount(LFO_TO_CUTOFF, -12_000, 12_000);
    z[zone::LFO_TO_VOLUME] = amount(LFO_TO_VOLUME, -960, 960) / 10.0;
    z
}
