use noot_io::AudioDevice;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, atomic::AtomicBool};
use std::time::Duration;

/// "alsa:null" is ALSA's own output that throws the sound away, so nothing is heard.
#[test]
fn the_callback_is_asked_for_stereo_blocks_and_timed() {
    let device = AudioDevice::open(Some("alsa:null"), 48_000, 256, 2).unwrap();
    assert_eq!((device.id.as_str(), device.sample_rate), ("alsa:null", 48_000));

    let samples = Arc::new(AtomicUsize::new(0));
    let odd = Arc::new(AtomicBool::new(false));
    let (count, saw_odd) = (samples.clone(), odd.clone());
    let out = device
        .start(None, move |_: &[f32], block: &mut [f32]| {
            block.fill(0.0);
            count.fetch_add(block.len(), Relaxed);
            saw_odd.fetch_or(block.len() % 2 == 1, Relaxed);
        })
        .unwrap();
    std::thread::sleep(Duration::from_millis(100));

    let callbacks = out.stats.callbacks.load(Relaxed) as usize;
    assert!(callbacks > 0);
    assert!(!odd.load(Relaxed), "every block holds whole left and right pairs");
    assert_eq!(out.stats.largest_block.load(Relaxed), 256);
    assert!(samples.load(Relaxed) >= callbacks * 2, "each callback asked for sound");
}

#[test]
fn an_output_can_have_four_channels_for_headphones_of_their_own() {
    let device = AudioDevice::open(Some("alsa:null"), 48_000, 256, 4).unwrap();
    let shortest = Arc::new(AtomicUsize::new(usize::MAX));
    let seen = shortest.clone();
    let out = device
        .start(None, move |_: &[f32], block: &mut [f32]| {
            block.fill(0.0);
            seen.fetch_min(block.len(), Relaxed);
        })
        .unwrap();
    std::thread::sleep(Duration::from_millis(100));
    assert!(out.stats.callbacks.load(Relaxed) > 0);
    assert_eq!(shortest.load(Relaxed) % 4, 0, "every block holds whole frames");
    assert_eq!(out.stats.largest_block.load(Relaxed), 256, "in frames, and not in samples");
}

#[test]
fn an_output_that_does_not_exist_is_refused() {
    assert!(AudioDevice::open(Some("alsa:no-such-card"), 48_000, 256, 2).is_err());
}
