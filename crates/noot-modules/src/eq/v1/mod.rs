use noot_dsp::{Band, approach, db_to_gain};
use noot_module_api::*;

pub const LOW: usize = 0;
pub const LOW_FREQ: usize = 1;
pub const BAND_4: usize = 2;
pub const BAND_4_FREQ: usize = 3;
pub const BAND_4_WIDTH: usize = 4;
pub const BAND_8: usize = 5;
pub const BAND_8_FREQ: usize = 6;
pub const BAND_8_WIDTH: usize = 7;
pub const HIGH: usize = 8;
pub const HIGH_FREQ: usize = 9;
pub const VOLUME: usize = 10;
pub const BAND_6: usize = 11;
pub const BAND_6_FREQ: usize = 12;
pub const BAND_6_WIDTH: usize = 13;
pub const BAND_10: usize = 14;
pub const BAND_10_FREQ: usize = 15;
pub const BAND_10_WIDTH: usize = 16;
pub const BAND_2: usize = 17;
pub const BAND_2_FREQ: usize = 18;
pub const BAND_2_WIDTH: usize = 19;
pub const BAND_3: usize = 20;
pub const BAND_3_FREQ: usize = 21;
pub const BAND_3_WIDTH: usize = 22;
pub const BAND_5: usize = 23;
pub const BAND_5_FREQ: usize = 24;
pub const BAND_5_WIDTH: usize = 25;
pub const BAND_7: usize = 26;
pub const BAND_7_FREQ: usize = 27;
pub const BAND_7_WIDTH: usize = 28;
pub const BAND_9: usize = 29;
pub const BAND_9_FREQ: usize = 30;
pub const BAND_9_WIDTH: usize = 31;
pub const BAND_11: usize = 32;
pub const BAND_11_FREQ: usize = 33;
pub const BAND_11_WIDTH: usize = 34;

/// The ten bells, from low to high: the settings of the gain, the frequency and the width
/// of each.
const BELLS: [[usize; 3]; 10] = [
    [BAND_2, BAND_2_FREQ, BAND_2_WIDTH],
    [BAND_3, BAND_3_FREQ, BAND_3_WIDTH],
    [BAND_4, BAND_4_FREQ, BAND_4_WIDTH],
    [BAND_5, BAND_5_FREQ, BAND_5_WIDTH],
    [BAND_6, BAND_6_FREQ, BAND_6_WIDTH],
    [BAND_7, BAND_7_FREQ, BAND_7_WIDTH],
    [BAND_8, BAND_8_FREQ, BAND_8_WIDTH],
    [BAND_9, BAND_9_FREQ, BAND_9_WIDTH],
    [BAND_10, BAND_10_FREQ, BAND_10_WIDTH],
    [BAND_11, BAND_11_FREQ, BAND_11_WIDTH],
];

/// Twelve bands, numbered from low to high: the lows, ten bells that can be put anywhere in
/// the middle, and the highs. The bands came at three times, so their settings are not in
/// the order of the bands: a project keeps a setting by its place in the list.
pub struct Eq {
    rate: f32,
    sides: [[Band; 12]; 2],
    gain: f32,
    glide: f32,
}

impl Module for Eq {
    const DESCRIPTOR: Descriptor = Descriptor::new("noot.eq", "Equaliser")
        .inputs(&[Port::stereo("in")])
        .outputs(&[Port::stereo("out")])
        .params(&[
            Param::new("low gain", "dB", -18.0, 18.0, 0.0),
            Param::new("low freq", "Hz", 30.0, 600.0, 100.0).exponential(),
            Param::new("band 4 gain", "dB", -18.0, 18.0, 0.0),
            Param::new("band 4 freq", "Hz", 80.0, 3000.0, 400.0).exponential(),
            Param::new("band 4 width", "octaves", 0.2, 4.0, 1.5),
            Param::new("band 8 gain", "dB", -18.0, 18.0, 0.0),
            Param::new("band 8 freq", "Hz", 500.0, 12_000.0, 2500.0).exponential(),
            Param::new("band 8 width", "octaves", 0.2, 4.0, 1.5),
            Param::new("high gain", "dB", -18.0, 18.0, 0.0),
            Param::new("high freq", "Hz", 1500.0, 18_000.0, 8000.0).exponential(),
            Param::new("volume", "dB", -24.0, 12.0, 0.0),
            Param::new("band 6 gain", "dB", -18.0, 18.0, 0.0),
            Param::new("band 6 freq", "Hz", 200.0, 6000.0, 1000.0).exponential(),
            Param::new("band 6 width", "octaves", 0.2, 4.0, 1.5),
            Param::new("band 10 gain", "dB", -18.0, 18.0, 0.0),
            Param::new("band 10 freq", "Hz", 1000.0, 16_000.0, 5000.0).exponential(),
            Param::new("band 10 width", "octaves", 0.2, 4.0, 1.5),
            Param::new("band 2 gain", "dB", -18.0, 18.0, 0.0),
            Param::new("band 2 freq", "Hz", 32.0, 1200.0, 160.0).exponential(),
            Param::new("band 2 width", "octaves", 0.2, 4.0, 1.5),
            Param::new("band 3 gain", "dB", -18.0, 18.0, 0.0),
            Param::new("band 3 freq", "Hz", 50.0, 2000.0, 250.0).exponential(),
            Param::new("band 3 width", "octaves", 0.2, 4.0, 1.5),
            Param::new("band 5 gain", "dB", -18.0, 18.0, 0.0),
            Param::new("band 5 freq", "Hz", 125.0, 4500.0, 630.0).exponential(),
            Param::new("band 5 width", "octaves", 0.2, 4.0, 1.5),
            Param::new("band 7 gain", "dB", -18.0, 18.0, 0.0),
            Param::new("band 7 freq", "Hz", 320.0, 9000.0, 1600.0).exponential(),
            Param::new("band 7 width", "octaves", 0.2, 4.0, 1.5),
            Param::new("band 9 gain", "dB", -18.0, 18.0, 0.0),
            Param::new("band 9 freq", "Hz", 700.0, 14_000.0, 3500.0).exponential(),
            Param::new("band 9 width", "octaves", 0.2, 4.0, 1.5),
            Param::new("band 11 gain", "dB", -18.0, 18.0, 0.0),
            Param::new("band 11 freq", "Hz", 1250.0, 18_000.0, 6300.0).exponential(),
            Param::new("band 11 width", "octaves", 0.2, 4.0, 1.5),
        ]);
    const HELP: Help = Help::new(
        "Twelve bands that make parts of the sound louder or quieter. The panel has a slider for each, from low \
         to high, and the bands are numbered from the left. The first is the lows and the twelfth is the highs. \
         The ten between them, band 2 to band 11, are bells that can be put anywhere in the middle.",
        &[
            Str::new("How much louder or quieter everything below the low frequency is."),
            Str::new("Where the lows end."),
            Str::new("How much louder or quieter the bell of band 4 is."),
            Str::new("The middle of the bell of band 4."),
            Str::new("How wide the bell of band 4 is, in octaves."),
            Str::new("How much louder or quieter the bell of band 8 is."),
            Str::new("The middle of the bell of band 8."),
            Str::new("How wide the bell of band 8 is, in octaves."),
            Str::new("How much louder or quieter everything above the high frequency is."),
            Str::new("Where the highs start."),
            Str::new("Makes up for what the bands added or took away."),
            Str::new("How much louder or quieter the bell of band 6 is."),
            Str::new("The middle of the bell of band 6."),
            Str::new("How wide the bell of band 6 is, in octaves."),
            Str::new("How much louder or quieter the bell of band 10 is."),
            Str::new("The middle of the bell of band 10."),
            Str::new("How wide the bell of band 10 is, in octaves."),
            Str::new("How much louder or quieter the bell of band 2 is."),
            Str::new("The middle of the bell of band 2."),
            Str::new("How wide the bell of band 2 is, in octaves."),
            Str::new("How much louder or quieter the bell of band 3 is."),
            Str::new("The middle of the bell of band 3."),
            Str::new("How wide the bell of band 3 is, in octaves."),
            Str::new("How much louder or quieter the bell of band 5 is."),
            Str::new("The middle of the bell of band 5."),
            Str::new("How wide the bell of band 5 is, in octaves."),
            Str::new("How much louder or quieter the bell of band 7 is."),
            Str::new("The middle of the bell of band 7."),
            Str::new("How wide the bell of band 7 is, in octaves."),
            Str::new("How much louder or quieter the bell of band 9 is."),
            Str::new("The middle of the bell of band 9."),
            Str::new("How wide the bell of band 9 is, in octaves."),
            Str::new("How much louder or quieter the bell of band 11 is."),
            Str::new("The middle of the bell of band 11."),
            Str::new("How wide the bell of band 11 is, in octaves."),
        ],
    );

    const LISTING: noot_module_api::Listing = noot_module_api::Listing::new(noot_module_api::group::EQ_AND_FILTER);
    const PARTS: &'static [Part] = &[
        Part::bands(
            "bands",
            &[
                LOW as u32,
                LOW_FREQ as u32,
                part::NONE,
                BAND_2 as u32,
                BAND_2_FREQ as u32,
                BAND_2_WIDTH as u32,
                BAND_3 as u32,
                BAND_3_FREQ as u32,
                BAND_3_WIDTH as u32,
                BAND_4 as u32,
                BAND_4_FREQ as u32,
                BAND_4_WIDTH as u32,
                BAND_5 as u32,
                BAND_5_FREQ as u32,
                BAND_5_WIDTH as u32,
                BAND_6 as u32,
                BAND_6_FREQ as u32,
                BAND_6_WIDTH as u32,
                BAND_7 as u32,
                BAND_7_FREQ as u32,
                BAND_7_WIDTH as u32,
                BAND_8 as u32,
                BAND_8_FREQ as u32,
                BAND_8_WIDTH as u32,
                BAND_9 as u32,
                BAND_9_FREQ as u32,
                BAND_9_WIDTH as u32,
                BAND_10 as u32,
                BAND_10_FREQ as u32,
                BAND_10_WIDTH as u32,
                BAND_11 as u32,
                BAND_11_FREQ as u32,
                BAND_11_WIDTH as u32,
                HIGH as u32,
                HIGH_FREQ as u32,
                part::NONE,
            ],
        ),
        Part::group("low", &[LOW as u32, LOW_FREQ as u32]),
        Part::group("band 2", &[BAND_2 as u32, BAND_2_FREQ as u32, BAND_2_WIDTH as u32]),
        Part::group("band 3", &[BAND_3 as u32, BAND_3_FREQ as u32, BAND_3_WIDTH as u32]),
        Part::group("band 4", &[BAND_4 as u32, BAND_4_FREQ as u32, BAND_4_WIDTH as u32]),
        Part::group("band 5", &[BAND_5 as u32, BAND_5_FREQ as u32, BAND_5_WIDTH as u32]),
        Part::group("band 6", &[BAND_6 as u32, BAND_6_FREQ as u32, BAND_6_WIDTH as u32]),
        Part::group("band 7", &[BAND_7 as u32, BAND_7_FREQ as u32, BAND_7_WIDTH as u32]),
        Part::group("band 8", &[BAND_8 as u32, BAND_8_FREQ as u32, BAND_8_WIDTH as u32]),
        Part::group("band 9", &[BAND_9 as u32, BAND_9_FREQ as u32, BAND_9_WIDTH as u32]),
        Part::group("band 10", &[BAND_10 as u32, BAND_10_FREQ as u32, BAND_10_WIDTH as u32]),
        Part::group("band 11", &[BAND_11 as u32, BAND_11_FREQ as u32, BAND_11_WIDTH as u32]),
        Part::group("high", &[HIGH as u32, HIGH_FREQ as u32]),
    ];

    fn new() -> Self {
        Self { rate: 0.0, sides: Default::default(), gain: 1.0, glide: 0.0 }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate as f32;
        self.glide = approach(20.0, self.rate);
    }

    fn process(&mut self, p: &mut Process) {
        let (set, rate) = (p.params, self.rate);
        for [low, bells @ .., high] in &mut self.sides {
            low.low_shelf(set[LOW_FREQ], set[LOW], rate);
            for (bell, [gain, freq, width]) in bells.iter_mut().zip(BELLS) {
                bell.bell(set[freq], set[gain], set[width], rate);
            }
            high.high_shelf(set[HIGH_FREQ], set[HIGH], rate);
        }
        let gain = db_to_gain(set[VOLUME]);
        let (input, output) = (p.inputs.port(0), p.outputs.port(0));
        for i in 0..p.frames {
            self.gain += (gain - self.gain) * self.glide;
            for (side, bands) in self.sides.iter_mut().enumerate() {
                let through = bands.iter_mut().fold(input[side * p.frames + i], |x, band| band.next(x));
                output[side * p.frames + i] = through * self.gain;
            }
        }
    }
}
