//! The built-in modules. They reach the engine through the same table as a drop-in module.

use noot_module_api::{ModuleTable, table};
pub mod acid;
pub mod arp;
pub mod autonoot;
pub mod bars;
pub mod bounce;
pub mod bowed;
pub mod chip;
mod choir;
pub mod chord;
pub mod chorus;
pub mod clip;
pub mod compressor;
pub mod crusher;
pub mod curve;
pub mod delay;
pub mod distortion;
pub mod drone;
pub mod drums;
pub mod edm_bass;
pub mod effects_loop;
pub mod electronic_drum;
pub mod envelope;
pub mod eq;
pub mod feedbacker;
pub mod file;
pub mod filter;
pub mod flanger;
pub mod fm;
pub mod fm_drum;
pub mod follower;
pub mod fuzz;
pub mod gate;
pub mod glitch;
pub mod granular;
pub mod group_out;
pub mod kick;
pub mod level_gate;
pub mod lfo;
pub mod limiter;
pub mod looper;
pub mod maths;
pub mod matrix;
pub mod metal;
pub mod midi_cc;
pub mod midi_out;
pub mod mixer;
pub mod multiband;
pub mod noise;
pub mod note_value;
pub mod organ;
pub mod out;
pub mod overdrive;
pub mod phaser;
pub mod piano;
mod pieces;
pub mod pitch;
pub mod plucked;
pub mod rave;
pub mod repeat;
pub mod reverb;
pub mod ring;
pub mod sample_recorder;
mod sample_voices;
pub mod sampler;
pub mod sf2;
pub mod sine;
pub mod slicer;
pub mod sound_in;
pub mod splitter;
pub mod steps;
pub mod synth;
pub mod tape_stop;
pub mod uta;
pub mod vocal;
pub mod wavetable;
pub mod width;
pub mod wind;
pub use acid::Acid;
pub use arp::Arp;
pub use autonoot::AutoNoot;
pub use bars::Bars;
pub use bounce::Bounce;
pub use bowed::Bowed;
pub use chip::Chip;
pub use chord::Chord;
pub use chorus::Chorus;
pub use clip::Clip;
pub use compressor::Compressor;
pub use crusher::Crusher;
pub use curve::Curve;
pub use delay::Delay;
pub use distortion::Distortion;
pub use drone::Drone;
pub use drums::Drums;
pub use edm_bass::EdmBass;
pub use effects_loop::EffectsLoop;
pub use electronic_drum::ElectronicDrum;
pub use envelope::Envelope;
pub use eq::Eq;
pub use feedbacker::Feedbacker;
pub use file::LongFile;
pub use filter::Filter;
pub use flanger::Flanger;
pub use fm::Fm;
pub use fm_drum::FmDrum;
pub use follower::Follower;
pub use fuzz::Fuzz;
pub use gate::Gate;
pub use glitch::Glitch;
pub use granular::Granular;
pub use group_out::GroupOut;
pub use kick::Kick;
pub use level_gate::LevelGate;
pub use lfo::Lfo;
pub use limiter::Limiter;
pub use looper::Looper;
pub use maths::Maths;
pub use matrix::Matrix;
pub use metal::MetalDrums;
pub use midi_cc::MidiCc;
pub use midi_out::MidiOut;
pub use mixer::Mixer;
pub use multiband::Multiband;
pub use noise::Noise;
pub use note_value::NoteValue;
pub use organ::Organ;
pub use out::Out;
pub use overdrive::Overdrive;
pub use phaser::Phaser;
pub use piano::Piano;
pub use pitch::Pitch;
pub use plucked::Plucked;
pub use rave::Rave;
pub use repeat::Repeat;
pub use reverb::Reverb;
pub use ring::Ring;
pub use sample_recorder::SampleRecorder;
pub use sampler::Sampler;
pub use sf2::Sf2;
pub use sine::Sine;
pub use slicer::Slicer;
pub use sound_in::SoundIn;
pub use splitter::Splitter;
pub use steps::Steps;
pub use synth::Synth;
pub use tape_stop::TapeStop;
pub use uta::Uta;
pub use vocal::Vocal;
pub use wavetable::Wavetable;
pub use width::Width;
pub use wind::{Brass, Woodwind};

pub static MODULES: &[&ModuleTable] = &[
    table::<Out>(),
    table::<GroupOut>(),
    table::<SoundIn>(),
    table::<Synth>(),
    table::<Drums>(),
    table::<Sampler>(),
    table::<Slicer>(),
    table::<Clip>(),
    table::<Sf2>(),
    table::<LongFile>(),
    table::<Looper>(),
    table::<Plucked>(),
    table::<Bars>(),
    table::<Piano>(),
    table::<piano::v1::Piano>(),
    table::<Bowed>(),
    table::<Woodwind>(),
    table::<Brass>(),
    table::<Acid>(),
    table::<Fm>(),
    table::<Vocal>(),
    table::<AutoNoot>(),
    table::<Uta>(),
    table::<Wavetable>(),
    table::<Granular>(),
    table::<Organ>(),
    table::<Chip>(),
    table::<Noise>(),
    table::<Drone>(),
    table::<Rave>(),
    table::<EdmBass>(),
    table::<MetalDrums>(),
    table::<FmDrum>(),
    table::<ElectronicDrum>(),
    table::<Kick>(),
    table::<Sine>(),
    table::<MidiOut>(),
    table::<SampleRecorder>(),
    table::<Delay>(),
    table::<Reverb>(),
    table::<Filter>(),
    table::<Distortion>(),
    table::<Fuzz>(),
    table::<Overdrive>(),
    table::<Feedbacker>(),
    table::<Eq>(),
    table::<Compressor>(),
    table::<Multiband>(),
    table::<Limiter>(),
    table::<Chorus>(),
    table::<Flanger>(),
    table::<Phaser>(),
    table::<Ring>(),
    table::<Pitch>(),
    table::<Crusher>(),
    table::<Width>(),
    table::<Repeat>(),
    table::<TapeStop>(),
    table::<Glitch>(),
    table::<EffectsLoop>(),
    table::<Arp>(),
    table::<Bounce>(),
    table::<Chord>(),
    table::<Gate>(),
    table::<Mixer>(),
    table::<Splitter>(),
    table::<Matrix>(),
    table::<Lfo>(),
    table::<Envelope>(),
    table::<Steps>(),
    table::<Curve>(),
    table::<Follower>(),
    table::<LevelGate>(),
    table::<NoteValue>(),
    table::<MidiCc>(),
    table::<Maths>(),
];
