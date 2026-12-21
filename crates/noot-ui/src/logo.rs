//! The logo. It is the picture in `assets/logo.svg`. The program cannot draw that file itself,
//! so `logo.rgba` beside this file is that picture as a square of dots, made from it by the
//! ignored test `make_the_picture_of_the_logo`. Nothing here writes to `assets/logo.svg`.

use egui::{Color32, ColorImage, Painter, Rect, TextureHandle, TextureOptions, pos2};

/// How many dots wide and high the picture is.
const SIZE: usize = 128;
/// The start of the file says which `assets/logo.svg` it was made from: this many letters.
const FROM: usize = 64;
/// Then the dots: red, green, blue and how solid, a byte each.
const PICTURE: &[u8] = include_bytes!("logo.rgba");

/// The picture, halved in width and height so many times.
fn picture(halvings: usize) -> ColorImage {
    let whole = ColorImage::from_rgba_unmultiplied([SIZE, SIZE], &PICTURE[FROM..]);
    (0..halvings).fold(whole, |image, _| {
        let [wide, high] = [image.resolution()[0] / 2, image.resolution()[1] / 2];
        let dot = |x: usize, y: usize| image.pixels()[y * image.resolution()[0] + x].to_array();
        let pixels = (0..wide * high).map(|at| {
            let (x, y) = (2 * (at % wide), 2 * (at / wide));
            let four = [dot(x, y), dot(x + 1, y), dot(x, y + 1), dot(x + 1, y + 1)];
            let mean = |part: usize| ((four.iter().map(|dot| dot[part] as u16).sum::<u16>() + 2) / 4) as u8;
            Color32::from_rgba_premultiplied(mean(0), mean(1), mean(2), mean(3))
        });
        ColorImage::new([wide, high], pixels.collect())
    })
}

/// Draws the logo to fill a square.
pub fn paint(painter: &Painter, square: Rect) {
    let ctx = painter.ctx();
    // A picture that is drawn at less than half its size turns rough: it is halved first.
    let dots = square.width() * ctx.pixels_per_point();
    let halvings = (SIZE as f32 / dots.max(1.0)).log2().clamp(0.0, 5.0) as usize;
    let id = egui::Id::unique(("logo", halvings));
    let kept = ctx.data(|data| data.get_temp::<TextureHandle>(id));
    let texture = kept.unwrap_or_else(|| {
        let texture = ctx.load_texture("logo", picture(halvings), TextureOptions::LINEAR);
        ctx.data_mut(|data| data.insert_temp(id, texture.clone()));
        texture
    });
    let all = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    painter.image(texture.id(), square, all, Color32::WHITE);
}

#[cfg(test)]
mod tests {
    use super::{FROM, PICTURE, SIZE, picture};

    const FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/logo.svg");
    const MADE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/src/logo.rgba");

    #[test]
    fn the_picture_of_the_logo_was_made_from_the_logo_file() {
        let file = std::fs::read(FILE).expect("assets/logo.svg is there");
        assert_eq!(
            std::str::from_utf8(&PICTURE[..FROM]).unwrap(),
            noot_storage::hash(&file),
            "assets/logo.svg has changed: run the ignored test make_the_picture_of_the_logo"
        );
        assert_eq!(PICTURE.len(), FROM + SIZE * SIZE * 4);
    }

    #[test]
    fn the_picture_is_halved_for_a_small_logo_and_keeps_its_see_through_corners() {
        let (whole, small) = (picture(0), picture(2));
        assert_eq!((whole.resolution(), small.resolution()), ([SIZE, SIZE], [SIZE / 4, SIZE / 4]));
        for image in [whole, small] {
            let wide = image.resolution()[0];
            assert_eq!(image.pixels()[0].a(), 0, "the logo is round: its corner shows what is behind it");
            assert_eq!(image.pixels()[wide / 2 * wide + wide / 2].a(), 255, "and its middle does not");
        }
    }

    #[test]
    #[ignore = "makes src/logo.rgba from assets/logo.svg: it needs inkscape"]
    fn make_the_picture_of_the_logo() {
        let png = std::env::temp_dir().join("noot-logo.png");
        let size = SIZE.to_string();
        let mut inkscape = std::process::Command::new("inkscape");
        let drawn = inkscape.args([FILE, "-w", &size, "-h", &size, "-o"]).arg(&png).status();
        assert!(drawn.expect("inkscape is there").success());
        let file = std::io::BufReader::new(std::fs::File::open(&png).unwrap());
        let mut reader = png::Decoder::new(file).read_info().unwrap();
        let mut dots = vec![0; reader.output_buffer_size().unwrap()];
        let read = reader.next_frame(&mut dots).unwrap();
        assert_eq!((read.color_type, read.bit_depth), (png::ColorType::Rgba, png::BitDepth::Eight));
        let mut made = noot_storage::hash(&std::fs::read(FILE).unwrap()).into_bytes();
        made.extend(&dots[..SIZE * SIZE * 4]);
        std::fs::write(MADE, made).unwrap();
    }
}
