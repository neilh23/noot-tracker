use noot_dsp::{Band, approach, db_to_gain};
use noot_module_api::*;

pub const LOW: usize = 0;
pub const LOW_FREQ: usize = 1;
pub const LOW_MID: usize = 2;
pub const LOW_MID_FREQ: usize = 3;
pub const LOW_MID_WIDTH: usize = 4;
pub const HIGH_MID: usize = 5;
pub const HIGH_MID_FREQ: usize = 6;
pub const HIGH_MID_WIDTH: usize = 7;
pub const HIGH: usize = 8;
pub const HIGH_FREQ: usize = 9;
pub const VOLUME: usize = 10;
pub const MID: usize = 11;
pub const MID_FREQ: usize = 12;
pub const MID_WIDTH: usize = 13;
pub const PRESENCE: usize = 14;
pub const PRESENCE_FREQ: usize = 15;
pub const PRESENCE_WIDTH: usize = 16;

/// Six bands: the lows, four bells that can be put anywhere in the middle, and the highs.
/// The mid and the presence bells came later than the rest, so their settings are the last.
pub struct Eq {
    rate: f32,
    sides: [[Band; 6]; 2],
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
            Param::new("low mid gain", "dB", -18.0, 18.0, 0.0),
            Param::new("low mid freq", "Hz", 80.0, 3000.0, 400.0).exponential(),
            Param::new("low mid width", "octaves", 0.2, 4.0, 1.5),
            Param::new("high mid gain", "dB", -18.0, 18.0, 0.0),
            Param::new("high mid freq", "Hz", 500.0, 12_000.0, 2500.0).exponential(),
            Param::new("high mid width", "octaves", 0.2, 4.0, 1.5),
            Param::new("high gain", "dB", -18.0, 18.0, 0.0),
            Param::new("high freq", "Hz", 1500.0, 18_000.0, 8000.0).exponential(),
            Param::new("volume", "dB", -24.0, 12.0, 0.0),
            Param::new("mid gain", "dB", -18.0, 18.0, 0.0),
            Param::new("mid freq", "Hz", 200.0, 6000.0, 1000.0).exponential(),
            Param::new("mid width", "octaves", 0.2, 4.0, 1.5),
            Param::new("presence gain", "dB", -18.0, 18.0, 0.0),
            Param::new("presence freq", "Hz", 1000.0, 16_000.0, 5000.0).exponential(),
            Param::new("presence width", "octaves", 0.2, 4.0, 1.5),
        ]);
    const HELP: Help = Help::new(
        "Six bands that make parts of the sound louder or quieter: the lows, four bells that can be put anywhere \
         in the middle (low mid, mid, high mid and presence), and the highs.",
        &[
            Str::new("How much louder or quieter everything below the low frequency is."),
            Str::new("Where the lows end."),
            Str::new("How much louder or quieter the low mid bell is."),
            Str::new("The middle of the low mid bell."),
            Str::new("How wide the low mid bell is, in octaves."),
            Str::new("How much louder or quieter the high mid bell is."),
            Str::new("The middle of the high mid bell."),
            Str::new("How wide the high mid bell is, in octaves."),
            Str::new("How much louder or quieter everything above the high frequency is."),
            Str::new("Where the highs start."),
            Str::new("Makes up for what the bands added or took away."),
            Str::new("How much louder or quieter the mid bell is."),
            Str::new("The middle of the mid bell."),
            Str::new("How wide the mid bell is, in octaves."),
            Str::new("How much louder or quieter the presence bell is."),
            Str::new("The middle of the presence bell."),
            Str::new("How wide the presence bell is, in octaves."),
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
                LOW_MID as u32,
                LOW_MID_FREQ as u32,
                LOW_MID_WIDTH as u32,
                MID as u32,
                MID_FREQ as u32,
                MID_WIDTH as u32,
                HIGH_MID as u32,
                HIGH_MID_FREQ as u32,
                HIGH_MID_WIDTH as u32,
                PRESENCE as u32,
                PRESENCE_FREQ as u32,
                PRESENCE_WIDTH as u32,
                HIGH as u32,
                HIGH_FREQ as u32,
                part::NONE,
            ],
        ),
        Part::group("low", &[LOW as u32, LOW_FREQ as u32]),
        Part::group("low mid", &[LOW_MID as u32, LOW_MID_FREQ as u32, LOW_MID_WIDTH as u32]),
        Part::group("mid", &[MID as u32, MID_FREQ as u32, MID_WIDTH as u32]),
        Part::group("high mid", &[HIGH_MID as u32, HIGH_MID_FREQ as u32, HIGH_MID_WIDTH as u32]),
        Part::group("presence", &[PRESENCE as u32, PRESENCE_FREQ as u32, PRESENCE_WIDTH as u32]),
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
        for [low, low_mid, mid, high_mid, presence, high] in &mut self.sides {
            low.low_shelf(set[LOW_FREQ], set[LOW], rate);
            low_mid.bell(set[LOW_MID_FREQ], set[LOW_MID], set[LOW_MID_WIDTH], rate);
            mid.bell(set[MID_FREQ], set[MID], set[MID_WIDTH], rate);
            high_mid.bell(set[HIGH_MID_FREQ], set[HIGH_MID], set[HIGH_MID_WIDTH], rate);
            presence.bell(set[PRESENCE_FREQ], set[PRESENCE], set[PRESENCE_WIDTH], rate);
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
