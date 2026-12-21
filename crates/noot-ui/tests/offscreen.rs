use egui::Color32;
use noot_ui::offscreen::Offscreen;

/// Needs a graphics card, or the software one that most systems have.
#[test]
fn a_frame_is_drawn_into_memory_with_no_window() {
    let Ok(mut offscreen) = Offscreen::new([300, 200]) else {
        eprintln!("no graphics adapter here: not checked");
        return;
    };
    offscreen.frame(|ui| {
        ui.painter().rect_filled(ui.max_rect(), 0.0, Color32::from_rgb(200, 100, 50));
    });
    let pixels = offscreen.pixels();
    assert_eq!(pixels.len(), 300 * 200 * 4, "red, green, blue and alpha for every pixel");
    // Colours are dithered to hide banding in gradients, so each value may be one off.
    let close = |pixel: &[u8]| pixel.iter().zip([200, 100, 50, 255]).all(|(got, wanted)| got.abs_diff(wanted) <= 1);
    assert!(pixels.chunks(4).all(close));
}
