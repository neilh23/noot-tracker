//! The effects loop: it fades between two inputs, sends the sound out, and mixes what comes
//! back with it.
// Tests are not real-time code.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

use noot_module_api::host::Instance;
use noot_module_api::*;
use noot_modules::EffectsLoop;
use noot_modules::effects_loop::{A_B, CUT, DRY_WET};

const RATE: f64 = 48_000.0;
const CHUNK: usize = 64;

/// The sound at input A at a frame: a different one for each, so that an output says when
/// it came in.
fn a(frame: usize) -> f32 {
    0.5 + frame as f32 / 1e5
}

/// The steady sounds at input B and at the return.
const B: f32 = 0.25;
const BACK: f32 = -0.125;

struct Stage {
    module: Instance,
    /// Across the pad, up the pad, and the button.
    params: [f32; 3],
    /// How late the effects are themselves.
    behind: u32,
    frame: usize,
}

impl Stage {
    fn new() -> Self {
        let module = Instance::new(table::<EffectsLoop>(), RATE, CHUNK).unwrap();
        Self { module, params: [0.0; 3], behind: 0, frame: 0 }
    }

    /// The next `frames` of what leaves by the output, and of what leaves by the send.
    fn run(&mut self, frames: usize) -> (Vec<f32>, Vec<f32>) {
        let (mut out, mut sent) = (Vec::new(), Vec::new());
        for start in (self.frame..self.frame + frames).step_by(CHUNK) {
            let both = |sound: &dyn Fn(usize) -> f32| -> Vec<f32> {
                (0..2 * CHUNK).map(|i| sound(start + i % CHUNK)).collect()
            };
            let (in_a, in_b, back) = (both(&a), both(&|_| B), both(&|_| BACK));
            let (mut output, mut send) = (vec![0.0; 2 * CHUNK], vec![0.0; 2 * CHUNK]);
            let inputs = [in_a.as_ptr(), in_b.as_ptr(), back.as_ptr()];
            let outputs = [output.as_mut_ptr(), send.as_mut_ptr()];
            let chunk = RawProcess {
                frames: CHUNK as u32,
                n_events: 0,
                inputs: inputs.as_ptr(),
                outputs: outputs.as_ptr(),
                events: std::ptr::null(),
                params: self.params.as_ptr(),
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
                behind: self.behind,
            };
            assert!(self.module.process(&chunk));
            assert_eq!(output[..CHUNK], output[CHUNK..], "both sides are treated alike");
            out.extend(&output[..CHUNK]);
            sent.extend(&send[..CHUNK]);
        }
        self.frame += frames;
        (out, sent)
    }

    /// What leaves by the output and by the send once a move of a setting has been heard in
    /// full, and the frame that this is.
    fn settled(&mut self) -> (f32, f32, usize) {
        let (out, sent) = self.run(100 * CHUNK);
        (out[out.len() - 1], sent[sent.len() - 1], self.frame - 1)
    }
}

fn near(left: f32, right: f32) -> bool {
    (left - right).abs() < 1e-5
}

#[test]
fn a_new_effects_loop_passes_input_a_through_one_chunk_late_and_sends_it_out_at_once() {
    let mut stage = Stage::new();
    assert_eq!(stage.module.latency(), CHUNK);
    let (out, sent) = stage.run(4 * CHUNK);
    assert_eq!(out[..CHUNK], [0.0; CHUNK], "nothing is held yet");
    assert_eq!(out[CHUNK..], (0..3 * CHUNK).map(a).collect::<Vec<_>>(), "the dry sound, held for a chunk");
    assert_eq!(sent, (0..4 * CHUNK).map(a).collect::<Vec<_>>(), "what is sent out is not held");
}

#[test]
fn across_the_pad_the_sound_fades_from_input_a_to_input_b() {
    let mut stage = Stage::new();
    stage.params[A_B] = 1.0;
    let (out, sent, _) = stage.settled();
    assert!(near(out, B) && near(sent, B), "input B alone: {out} and {sent}");

    // Half way, each is 3 dB down: two sounds that are not alike are then as loud as one.
    stage.params[A_B] = 0.5;
    let (_, sent, frame) = stage.settled();
    assert!(near(sent, (a(frame) + B) * 0.5f32.sqrt()), "{sent}");
}

#[test]
fn up_the_pad_the_output_fades_from_the_dry_sound_to_what_comes_back() {
    let mut stage = Stage::new();
    stage.params[DRY_WET] = 1.0;
    let (out, sent, frame) = stage.settled();
    assert!(near(out, BACK), "only what comes back: {out}");
    assert_eq!(sent, a(frame), "what is sent out stays as it was");

    stage.params[DRY_WET] = 0.25;
    let (out, _, frame) = stage.settled();
    assert!(near(out, 0.75 * a(frame - CHUNK) + 0.25 * BACK), "{out}");
}

#[test]
fn while_the_button_is_held_nothing_is_sent_out_and_only_what_comes_back_is_heard() {
    let mut stage = Stage::new();
    stage.run(4 * CHUNK);
    stage.params[CUT] = 1.0;
    let (out, sent) = stage.run(100 * CHUNK);
    let step = |sound: &[f32]| sound.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
    assert!(step(&out) < 0.02 && step(&sent) < 0.02, "it fades, and does not click");
    assert!(near(out[out.len() - 1], BACK) && sent[sent.len() - 1].abs() < 1e-6);

    // The pad is moved while the button is held. That is heard when the button is let go.
    stage.params[A_B] = 1.0;
    let (out, sent, _) = stage.settled();
    assert!(near(out, BACK) && sent.abs() < 1e-6, "the button still holds: {out} and {sent}");
    stage.params[CUT] = 0.0;
    let (out, sent, _) = stage.settled();
    assert!(near(out, B) && near(sent, B), "input B, dry: {out} and {sent}");
}

#[test]
fn the_dry_sound_is_held_back_by_what_the_effects_are_late_as_well() {
    let mut stage = Stage::new();
    stage.behind = 100;
    let (out, _) = stage.run(8 * CHUNK);
    assert_eq!(out[CHUNK + 100..], (0..7 * CHUNK - 100).map(a).collect::<Vec<_>>());
}
