//! A small SoundFont file that is made here, for tests: the bytes of a file with a few
//! samples, layers and instruments. Tests in other crates take this file in by its path.
#![allow(dead_code)]

/// The numbers of the generators that the made files use.
pub const RELEASE: u16 = 38;
pub const LAYER: u16 = 41;
pub const KEY_RANGE: u16 = 43;
pub const VELOCITY_RANGE: u16 = 44;
pub const ATTENUATION: u16 = 48;
pub const SAMPLE: u16 = 53;
pub const SAMPLE_MODES: u16 = 54;
pub const EXCLUSIVE: u16 = 57;

/// What a zone sets: each generator with its amount, in the order they are written.
pub type Zone = Vec<(u16, i16)>;

/// The amount of a generator that is a range: of keys, or of velocities.
pub fn range(low: u8, high: u8) -> i16 {
    i16::from_le_bytes([low, high])
}

pub struct Recorded {
    pub name: &'static str,
    pub rate: u32,
    /// The note it was recorded at.
    pub root: u8,
    pub sound: Vec<i16>,
    /// The part that goes round, in frames from its start.
    pub round: (u32, u32),
}

#[derive(Default)]
pub struct Made {
    pub samples: Vec<Recorded>,
    /// Each layer by name. A zone ends with the sample it plays. A first zone that names
    /// no sample holds for the others.
    pub layers: Vec<(&'static str, Vec<Zone>)>,
    /// Each instrument by name, bank and number. A zone ends with the layer it plays.
    pub instruments: Vec<(&'static str, u16, u16, Vec<Zone>)>,
}

fn chunk(name: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut bytes = [&name[..], &(body.len() as u32).to_le_bytes()[..], body].concat();
    bytes.resize(bytes.len() + body.len() % 2, 0);
    bytes
}

fn list(name: &[u8; 4], chunks: &[Vec<u8>]) -> Vec<u8> {
    chunk(b"LIST", &[&name[..], &chunks.concat()[..]].concat())
}

/// A name as a record holds it: 20 bytes, with zeros after the letters.
fn name(name: &str) -> Vec<u8> {
    let mut bytes = name.as_bytes().to_vec();
    bytes.resize(20, 0);
    bytes
}

/// The two tables of some zones: a bag for each zone, which says where its generators
/// start, and the generators. Each table ends with a record that only marks its end.
fn bags_and_generators<'a>(zones: impl Iterator<Item = &'a Zone>) -> (Vec<u8>, Vec<u8>) {
    let (mut bags, mut generators, mut count) = (Vec::new(), Vec::new(), 0u16);
    for zone in zones {
        bags.extend([count.to_le_bytes(), [0, 0]].concat());
        for (generator, amount) in zone {
            generators.extend([generator.to_le_bytes(), amount.to_le_bytes()].concat());
            count += 1;
        }
    }
    bags.extend([count.to_le_bytes(), [0, 0]].concat());
    generators.extend([0; 4]);
    (bags, generators)
}

impl Made {
    pub fn bytes(&self) -> Vec<u8> {
        // The sound of every sample in one run, with 46 frames of silence after each, as
        // the format asks, and a header for each that says where it is.
        let (mut sound, mut headers) = (Vec::new(), Vec::new());
        for sample in &self.samples {
            let start = (sound.len() / 2) as u32;
            sound.extend(sample.sound.iter().flat_map(|frame| frame.to_le_bytes()));
            sound.extend([0; 92]);
            let places = [start, start + sample.sound.len() as u32, start + sample.round.0, start + sample.round.1];
            headers.extend(name(sample.name));
            headers.extend(places.iter().chain([&sample.rate]).flat_map(|place| place.to_le_bytes()));
            // The note, no correction, no sample that goes with it, and the kind: mono.
            headers.extend([sample.root, 0, 0, 0, 1, 0]);
        }
        headers.extend([name("EOS"), vec![0; 26]].concat());

        // A record for each layer and each instrument says which bag is its first.
        let (mut layers, mut first) = (Vec::new(), 0u16);
        for (layer, zones) in &self.layers {
            layers.extend([name(layer), first.to_le_bytes().to_vec()].concat());
            first += zones.len() as u16;
        }
        layers.extend([name("EOI"), first.to_le_bytes().to_vec()].concat());
        let (mut presets, mut first) = (Vec::new(), 0u16);
        for (instrument, bank, number, zones) in &self.instruments {
            presets.extend([name(instrument), number.to_le_bytes().to_vec(), bank.to_le_bytes().to_vec()].concat());
            presets.extend([first.to_le_bytes().to_vec(), vec![0; 12]].concat());
            first += zones.len() as u16;
        }
        presets.extend([name("EOP"), vec![0; 4], first.to_le_bytes().to_vec(), vec![0; 12]].concat());

        let (layer_bags, layer_generators) = bags_and_generators(self.layers.iter().flat_map(|(_, zones)| zones));
        let (preset_bags, preset_generators) =
            bags_and_generators(self.instruments.iter().flat_map(|(.., zones)| zones));
        let about = [chunk(b"ifil", &[2, 0, 1, 0]), chunk(b"isng", b"EMU8000\0"), chunk(b"INAM", b"Made\0\0")];
        let tables = [
            chunk(b"phdr", &presets),
            chunk(b"pbag", &preset_bags),
            chunk(b"pmod", &[0; 10]),
            chunk(b"pgen", &preset_generators),
            chunk(b"inst", &layers),
            chunk(b"ibag", &layer_bags),
            chunk(b"imod", &[0; 10]),
            chunk(b"igen", &layer_generators),
            chunk(b"shdr", &headers),
        ];
        let lists = [list(b"INFO", &about), list(b"sdta", &[chunk(b"smpl", &sound)]), list(b"pdta", &tables)];
        chunk(b"RIFF", &[&b"sfbk"[..], &lists.concat()[..]].concat())
    }
}

/// A wave of so many frames to the cycle, at three quarters of full level.
pub fn wave(frames: usize, cycle: usize) -> Vec<i16> {
    let level = |frame: usize| (std::f64::consts::TAU * frame as f64 / cycle as f64).sin() * 24_576.0;
    (0..frames).map(|frame| level(frame).round() as i16).collect()
}

/// The file the tests use. Its samples: "Low", the A below middle C (note 57, 220 Hz), and
/// "High", the A two octaves above it (note 81, 880 Hz), which both go round, and "Click",
/// a short sound that dies away. Its instruments, by bank and number:
///
/// - 0:0 "Tone": Low for the notes up to 69 and High from 70 up. A note takes a quarter
///   of a second to die away after its key is let go.
/// - 0:1 "Quiet tone": the same, 10 dB down.
/// - 0:2 "Soft and loud": Low for a velocity up to 63, and High above that.
/// - 128:0 "Kit": Click, played once, in a class whose notes cut each other off.
pub fn tiny() -> Made {
    let dies_away = |(frame, level): (usize, &i16)| (*level as i32 * (2200 - frame as i32) / 2200) as i16;
    let click: Vec<i16> = wave(2200, 44).iter().enumerate().map(dies_away).collect();
    let samples = vec![
        Recorded { name: "Low", rate: 22_000, root: 57, sound: wave(2200, 100), round: (200, 2200) },
        Recorded { name: "High", rate: 44_000, root: 81, sound: wave(4400, 50), round: (400, 4400) },
        Recorded { name: "Click", rate: 44_000, root: 60, sound: click, round: (0, 0) },
    ];
    let round = (SAMPLE_MODES, 1);
    let layers = vec![
        (
            "Tone",
            vec![
                vec![(RELEASE, -2400)],
                vec![(KEY_RANGE, range(0, 69)), round, (SAMPLE, 0)],
                vec![(KEY_RANGE, range(70, 127)), round, (SAMPLE, 1)],
            ],
        ),
        ("Hit", vec![vec![(EXCLUSIVE, 1), (SAMPLE, 2)]]),
        (
            "Two",
            vec![
                vec![(VELOCITY_RANGE, range(0, 63)), round, (SAMPLE, 0)],
                vec![(VELOCITY_RANGE, range(64, 127)), round, (SAMPLE, 1)],
            ],
        ),
    ];
    // Not in the order of bank and number: a player puts them in that order.
    let instruments = vec![
        ("Kit", 128, 0, vec![vec![(LAYER, 1)]]),
        ("Soft and loud", 0, 2, vec![vec![(LAYER, 2)]]),
        ("Tone", 0, 0, vec![vec![(LAYER, 0)]]),
        ("Quiet tone", 0, 1, vec![vec![(ATTENUATION, 250)], vec![(LAYER, 0)]]),
    ];
    Made { samples, layers, instruments }
}
