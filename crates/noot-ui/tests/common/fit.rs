//! What does not fit on a screen that was drawn: text over other text, text that lies partly
//! under something drawn later, text that is cut off and text that was shortened. The tests of the screens use it, and so does the check tool
//! (`examples/toolkit-check.rs`, `fit`).

/// A text of a frame: its words, where they are drawn, and the part of the screen that they
/// can be seen in.
struct Words {
    text: String,
    rect: egui::Rect,
    seen: egui::Rect,
    shortened: bool,
    /// Which of the shapes of the frame it is.
    order: usize,
}

/// The texts of a frame, and the filled shapes that hide what was drawn before them.
fn words_of(
    shape: &egui::Shape,
    clip: egui::Rect,
    order: &mut usize,
    words: &mut Vec<Words>,
    covers: &mut Vec<(usize, egui::Rect)>,
) {
    *order += 1;
    match shape {
        egui::Shape::Vec(shapes) => shapes.iter().for_each(|shape| words_of(shape, clip, order, words, covers)),
        egui::Shape::Text(text) if !text.galley.text().trim().is_empty() => {
            let rect = text.visual_bounding_rect();
            words.push(Words {
                text: text.galley.text().to_owned(),
                rect,
                seen: rect.intersect(clip),
                shortened: text.galley.elided,
                order: *order,
            });
        }
        egui::Shape::Rect(rect) if rect.fill.a() == 255 => covers.push((*order, rect.rect.intersect(clip))),
        egui::Shape::Mesh(mesh) if mesh.vertices.iter().all(|vertex| vertex.color.a() == 255) => {
            covers.push((*order, mesh.calc_bounds().intersect(clip)));
        }
        _ => {}
    }
}

/// What does not fit in a frame, a line for each: text that is cut off at a side, text that
/// lies over other text, text that lies partly under a filled shape drawn after it, text that
/// was shortened to fit, and text that is off the screen.
pub fn misfits(shapes: &[egui::epaint::ClippedShape], screen: egui::Rect) -> Vec<String> {
    let (mut words, mut covers, mut order) = (Vec::new(), Vec::new(), 0);
    for clipped in shapes {
        words_of(&clipped.shape, clipped.clip_rect, &mut order, &mut words, &mut covers);
    }
    let hidden = |after: usize, part: egui::Rect| {
        covers.iter().any(|(order, cover)| *order > after && cover.expand(1.0).contains_rect(part))
    };
    let seen: Vec<&Words> = words.iter().filter(|w| w.seen.is_positive() && !hidden(w.order, w.seen)).collect();
    let place = |w: &Words| format!("\"{}\" at {:.0},{:.0}", w.text.replace('\n', " / "), w.rect.left(), w.rect.top());
    let mut found = Vec::new();
    for w in &seen {
        if w.rect.left() < w.seen.left() - 1.0 || w.rect.right() > w.seen.right() + 1.0 {
            found.push(format!(
                "cut off at a side: {} ({:.0} of {:.0} wide)",
                place(w),
                w.seen.width(),
                w.rect.width()
            ));
        }
        if w.shortened {
            found.push(format!("shortened: {}", place(w)));
        }
        if !screen.expand(1.0).contains_rect(w.seen) {
            found.push(format!("off the screen: {}", place(w)));
        }
        let over = |cover: &egui::Rect| cover.intersect(w.seen).width() > 2.0 && cover.intersect(w.seen).height() > 3.0;
        if covers.iter().any(|(order, cover)| *order > w.order && over(cover)) {
            found.push(format!("partly covered: {}", place(w)));
        }
    }
    for (n, first) in seen.iter().enumerate() {
        for second in &seen[n + 1..] {
            let shared = first.seen.intersect(second.seen);
            let same = first.text == second.text && first.rect.center().distance(second.rect.center()) < 1.0;
            if shared.width() > 2.0 && shared.height() > 3.0 && !same && !hidden(first.order, shared) {
                found.push(format!("over each other: {} and {}", place(first), place(second)));
            }
        }
    }
    found
}
